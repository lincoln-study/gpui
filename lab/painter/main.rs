//! Runs the painter of color glyphs without the rest of GPUI.
//!
//! all FONT PIXELS_PER_EM: time, work and heap of all color glyphs of a font.
//! none FONT PIXELS_PER_EM: what the painter adds to glyphs that have no paint graph.
//! fuzz SECONDS PIXELS_PER_EM FONT: draws all color glyphs of damaged copies.
use skrifa::{FontRef, MetadataProvider as _, raw::TableProvider as _};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    collections::BTreeMap,
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};
use swash::scale::{Render, ScaleContext, Source, StrikeWith};

mod paint_graph;

struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn count(added: usize, removed: usize) {
    if added > 0 {
        ALLOCATIONS.fetch_add(1, Relaxed);
        PEAK.fetch_max(LIVE.fetch_add(added, Relaxed) + added, Relaxed);
    }
    LIVE.fetch_sub(removed, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size(), 0);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size(), 0);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size, layout.size());
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        count(0, layout.size());
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Logger;
static LOGGED: AtomicUsize = AtomicUsize::new(0);

impl log::Log for Logger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        if LOGGED.fetch_add(1, Relaxed) < 5 {
            println!("SUMMARY   log: {}: {}", record.target(), record.args());
        }
    }
    fn flush(&self) {}
}

fn percentile<T: Copy>(sorted: &[T], share: f64) -> T {
    sorted[((sorted.len() - 1) as f64 * share) as usize]
}

fn color_glyphs(data: &[u8]) -> Vec<u16> {
    let Ok(font) = FontRef::new(data) else {
        return Vec::new();
    };
    let count = font.maxp().map_or(0, |maxp| maxp.num_glyphs());
    let glyphs = font.color_glyphs();
    (0..count)
        .filter(|&glyph| {
            let format = skrifa::color::ColorGlyphFormat::ColrV1;
            glyphs.get_with_format(skrifa::GlyphId::new(glyph.into()), format).is_some()
        })
        .collect()
}

fn all(path: &str, pixels_per_em: f32) {
    let data = std::fs::read(path).unwrap();
    let glyphs = color_glyphs(&data);
    let (mut times, mut works, mut heaps) = (Vec::new(), Vec::new(), Vec::new());
    let mut counts = Vec::new();
    let mut errors = BTreeMap::new();
    let mut empty = 0;
    for &glyph in &glyphs {
        paint_graph::reset_stats();
        let before = LIVE.load(Relaxed);
        PEAK.store(before, Relaxed);
        let start = Instant::now();
        let image = paint_graph::render(&data, 0, &[], glyph, pixels_per_em);
        let time = start.elapsed().as_micros() as u64;
        let heap = PEAK.load(Relaxed) - before;
        let (work, layers, outlines) = paint_graph::stats();
        let result = match image {
            Ok(Some(_)) => "drawn".to_owned(),
            Ok(None) => {
                empty += 1;
                "empty".to_owned()
            }
            Err(error) => {
                *errors.entry(error.to_string()).or_insert(0) += 1;
                error.to_string()
            }
        };
        if glyphs.len() < 60 {
            println!(
                "SUMMARY   glyph {glyph}: {:.1} ms, {work} units of work, {layers} layers, {outlines} outlines, {:.1} MB, {result}",
                time as f64 / 1e3,
                heap as f64 / 1e6
            );
        }
        times.push((time, glyph));
        works.push((work, glyph));
        heaps.push((heap, glyph));
        counts.push((outlines, glyph));
    }
    let total = times.iter().map(|(time, _)| time).sum::<u64>();
    let work = works.iter().map(|(work, _)| work).sum::<u64>().max(1);
    times.sort();
    works.sort();
    heaps.sort();
    counts.sort();
    println!(
        "SUMMARY {path} at {pixels_per_em} px: {} glyphs, {empty} empty, refused {errors:?}; us per glyph: \
         median {}, 99% {}, most {:?}; {:.2} ns per unit of work: median {}, 99% {}, most {:?}; \
         heap: median {} kB, most {:?} bytes; most outlines {:?}; {}; {} log lines",
        glyphs.len(),
        percentile(&times, 0.5).0,
        percentile(&times, 0.99).0,
        times.last().unwrap(),
        total as f64 * 1000. / work as f64,
        percentile(&works, 0.5).0,
        percentile(&works, 0.99).0,
        works.last().unwrap(),
        percentile(&heaps, 0.5).0 / 1000,
        heaps.last().unwrap(),
        counts.last().unwrap(),
        paint_graph::counters(),
        LOGGED.load(Relaxed),
    );
}

fn none(path: &str, pixels_per_em: f32) {
    let data = std::fs::read(path).unwrap();
    let count = FontRef::new(&data).unwrap().maxp().unwrap().num_glyphs();
    let allocations = ALLOCATIONS.load(Relaxed);
    let start = Instant::now();
    for glyph in 0..count {
        let image = paint_graph::render(black_box(data.as_slice()), 0, &[], glyph, pixels_per_em);
        assert!(matches!(image, Ok(None)));
    }
    let painter = start.elapsed().as_nanos() as f64 / f64::from(count);
    let allocations = ALLOCATIONS.load(Relaxed) - allocations;
    let font = swash::FontRef::from_index(&data, 0).unwrap();
    let mut context = ScaleContext::new();
    let mut times = Vec::new();
    for glyph in 0..count {
        let start = Instant::now();
        let mut scaler = context.builder(font).size(pixels_per_em).hint(true).build();
        let sources = [
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ];
        if black_box(Render::new(&sources).render(&mut scaler, glyph)).is_some() {
            times.push(start.elapsed().as_micros());
        }
    }
    times.sort();
    println!(
        "SUMMARY {path} at {pixels_per_em} px: the painter adds {painter:.0} ns and {allocations} allocations to \
         {count} glyphs without a paint graph; swash takes {} us (median) for each of the {} it draws",
        percentile(&times, 0.5),
        times.len(),
    );
}

fn fuzz(seconds: u64, pixels_per_em: f32, path: &str) {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let original = std::fs::read(path).unwrap();
    let tables = {
        let font = FontRef::new(&original).unwrap();
        let wanted = [*b"COLR", *b"CPAL", *b"glyf", *b"head", *b"loca", *b"CFF "];
        let records = font.table_directory.table_records().iter();
        let tables = records.filter(|record| wanted.contains(&record.tag().to_be_bytes()));
        let ranges = tables.map(|record| {
            let start = record.offset() as usize;
            start..start + record.length() as usize
        });
        ranges.collect::<Vec<_>>()
    };
    let (mut fonts, mut drawn, mut refused, mut slowest, mut most_heap) = (0u64, 0u64, 0u64, 0u128, 0usize);
    let start = Instant::now();
    while start.elapsed().as_secs() < seconds {
        fonts += 1;
        let mut data = original.clone();
        for _ in 0..1 + random(4) {
            // Most damage goes to the color tables, which are small.
            let range = tables[random(tables.len())].clone();
            let at = range.start + random(range.len().max(1));
            match random(3) {
                0 => data[at] = random(256) as u8,
                1 => data[at] = [0, 1, 0x7f, 0x80, 0xff][random(5)],
                _ => data[at] ^= 1 << random(8),
            }
        }
        for glyph in color_glyphs(&data) {
            let before = LIVE.load(Relaxed);
            PEAK.store(before, Relaxed);
            let started = Instant::now();
            match paint_graph::render(&data, 0, &[], glyph, pixels_per_em) {
                Ok(Some(_)) => drawn += 1,
                _ => refused += 1,
            }
            slowest = slowest.max(started.elapsed().as_millis());
            most_heap = most_heap.max(PEAK.load(Relaxed) - before);
        }
    }
    println!(
        "SUMMARY fuzz {path}: {fonts} damaged fonts, {drawn} glyphs drawn, {refused} refused or empty, \
         slowest {slowest} ms, most heap {:.1} MB, no panic",
        most_heap as f64 / 1e6
    );
}

fn main() {
    log::set_logger(&Logger).unwrap();
    log::set_max_level(log::LevelFilter::Warn);
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let number = |index: usize| args[index].parse::<f32>().unwrap();
    match args[0].as_str() {
        "all" => all(&args[1], number(2)),
        "none" => none(&args[1], number(2)),
        "fuzz" => {
            log::set_max_level(log::LevelFilter::Off);
            fuzz(number(1) as u64, number(2), &args[3]);
        }
        other => panic!("unknown command {other}"),
    }
}
