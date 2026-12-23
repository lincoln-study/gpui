//! Draws texts with one font through the text system, or color glyphs directly.
//!
//! sheet FONT LIST PIXELS_PER_EM OUT.ppm [FAMILY]: one line of LIST per cell of 5/4 em, 64 per row.
//!     A line may start with a font weight and a tab. FAMILY is then the family of the text font.
//! time FONT LIST PIXELS_PER_EM: time per glyph through the text system.
//! all FONT PIXELS_PER_EM: time and work of all color glyphs of a font.
//! fuzz SECONDS PIXELS_PER_EM FONT...: draws all color glyphs of damaged copies.
use gpui::{Font, FontId, FontRun, FontWeight, PlatformTextSystem as _, RenderGlyphParams, font, px};
use gpui_renderer_wgpu::{CosmicTextSystem, paint_graph};
use skrifa::{FontRef, MetadataProvider as _, raw::TableProvider as _};
use std::{borrow::Cow, collections::BTreeSet, io::Write as _, time::Instant};

const COLUMNS: usize = 64;
const TEXT_FONT: &[u8] = include_bytes!("../../../assets/fonts/lilex/Lilex-Regular.ttf");

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        LOGGED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if LOGGED.load(std::sync::atomic::Ordering::Relaxed) <= 20 {
            println!("SUMMARY log: {}: {}", record.target(), record.args());
        }
    }
    fn flush(&self) {}
}

static LOGGED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Loads a text font, and the font at `path` as its only fallback.
fn load(path: &str) -> (CosmicTextSystem, FontId) {
    let system = CosmicTextSystem::new_without_system_fonts("Lilex");
    let data = std::fs::read(path).unwrap();
    let fonts = vec![Cow::Borrowed(TEXT_FONT), Cow::Owned(data)];
    system.add_fonts(fonts).unwrap();
    let font_id = system.font_id(&font("Lilex")).unwrap();
    (system, font_id)
}

fn lines(path: &str) -> Vec<String> {
    let list = std::fs::read_to_string(path).unwrap();
    list.lines().map(str::to_owned).collect()
}

fn sheet(args: &[String]) {
    let (system, font_id) = load(&args[0]);
    let lines = lines(&args[1]);
    let em: usize = args[2].parse().unwrap();
    let (mut color, mut plain) = (0, 0);
    let cell = em * 5 / 4;
    let (width, height) = (COLUMNS * cell, lines.len().div_ceil(COLUMNS) * cell);
    let mut sheet = vec![255u8; width * height * 3];
    for (index, text) in lines.iter().enumerate() {
        let (font_id, text) = match text.split_once('\t') {
            Some((weight, text)) => {
                let font = Font {
                    weight: FontWeight(weight.parse().unwrap()),
                    ..font(args[4].clone())
                };
                (system.font_id(&font).unwrap(), text)
            }
            None => (font_id, text.as_str()),
        };
        let left = (index % COLUMNS * cell + em / 10) as i32;
        let baseline = (index / COLUMNS * cell + em) as i32;
        let run = FontRun {
            len: text.len(),
            font_id,
        };
        let layout = system.layout_line(text, px(em as f32), &[run]);
        let glyphs = layout.runs.iter().flat_map(|run| {
            let glyphs = run.glyphs.iter();
            glyphs.map(|glyph| (run.font_id, glyph))
        });
        for (font_id, glyph) in glyphs {
            if glyph.is_emoji {
                color += 1;
            } else {
                plain += 1;
            }
            let params = RenderGlyphParams {
                font_id,
                glyph_id: glyph.id,
                font_size: px(em as f32),
                subpixel_variant: Default::default(),
                scale_factor: 1.,
                is_emoji: true,
                subpixel_rendering: false,
                dilation: 0,
            };
            let bounds = system.glyph_raster_bounds(&params).unwrap();
            if bounds.size.width.0 == 0 || bounds.size.height.0 == 0 {
                continue;
            }
            let (size, pixels) = system.rasterize_glyph(&params, bounds).unwrap();
            let x = left + f32::from(glyph.position.x).round() as i32 + bounds.origin.x.0;
            let y = baseline + bounds.origin.y.0;
            for (offset, pixel) in pixels.chunks_exact(4).enumerate() {
                let x = x + offset as i32 % size.width.0;
                let y = y + offset as i32 / size.width.0;
                if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                    continue;
                }
                let at = (y as usize * width + x as usize) * 3;
                let alpha = pixel[3] as u32;
                for (channel, value) in [pixel[2], pixel[1], pixel[0]].into_iter().enumerate() {
                    let below = sheet[at + channel] as u32;
                    let mixed = value as u32 * alpha + below * (255 - alpha);
                    sheet[at + channel] = ((mixed + 127) / 255) as u8;
                }
            }
        }
    }
    println!("SUMMARY sheet at {em} px: {color} color glyphs, {plain} others");
    let mut out = std::fs::File::create(&args[3]).unwrap();
    write!(out, "P6 {width} {height} 255\n").unwrap();
    out.write_all(&sheet).unwrap();
}

fn percentile<T: Copy>(sorted: &[T], share: f64) -> T {
    sorted[((sorted.len() - 1) as f64 * share) as usize]
}

fn time(args: &[String]) {
    let (system, font_id) = load(&args[0]);
    let em: f32 = args[2].parse().unwrap();
    let mut seen = BTreeSet::new();
    let mut times = Vec::new();
    for text in lines(&args[1]) {
        let run = FontRun {
            len: text.len(),
            font_id,
        };
        let layout = system.layout_line(&text, px(16.), &[run]);
        for run in &layout.runs {
            for glyph in run.glyphs.iter().filter(|glyph| glyph.is_emoji) {
                if !seen.insert(glyph.id.0) {
                    continue;
                }
                let params = RenderGlyphParams {
                    font_id: run.font_id,
                    glyph_id: glyph.id,
                    font_size: px(em),
                    subpixel_variant: Default::default(),
                    scale_factor: 1.,
                    is_emoji: true,
                    subpixel_rendering: false,
                    dilation: 0,
                };
                let start = Instant::now();
                let bounds = system.glyph_raster_bounds(&params).unwrap();
                if bounds.size.width.0 > 0 {
                    std::hint::black_box(system.rasterize_glyph(&params, bounds).unwrap());
                }
                times.push(start.elapsed().as_micros() as u64);
            }
        }
    }
    times.sort();
    println!(
        "SUMMARY {} at {em} px: {} glyphs, us per glyph: median {}, 99% {}, most {}, together {}",
        args[0],
        times.len(),
        percentile(&times, 0.5),
        percentile(&times, 0.99),
        times.last().unwrap(),
        times.iter().sum::<u64>(),
    );
}

fn all(args: &[String]) {
    let data = std::fs::read(&args[0]).unwrap();
    let glyphs = color_glyphs(&data);
    measure(&data, &glyphs, args[1].parse().unwrap());
}

fn measure(data: &[u8], glyphs: &[u32], pixels_per_em: f32) {
    let mut times = Vec::new();
    let mut works = Vec::new();
    let mut fills = Vec::new();
    let mut layers = Vec::new();
    let mut failed = 0;
    let mut errors = std::collections::BTreeMap::new();
    for &glyph in glyphs {
        paint_graph::reset_stats();
        let start = Instant::now();
        let image = paint_graph::render(data, 0, &[], glyph as u16, pixels_per_em);
        times.push((start.elapsed().as_micros() as u64, glyph));
        let image = image.unwrap_or_else(|error| {
            *errors.entry(error.to_string()).or_insert(0) += 1;
            None
        });
        let (work, most_layers) = paint_graph::stats();
        if glyphs.len() < 60 {
            let time = times.last().unwrap().0;
            println!("SUMMARY   glyph {glyph}: {time} us, {work} units of work, {most_layers} layers");
        }
        works.push((work, glyph));
        layers.push((most_layers, glyph));
        match image {
            Some(image) => {
                let area = (image.placement.width * image.placement.height) as u64;
                fills.push((work / area.max(1), glyph));
            }
            None => failed += 1,
        }
    }
    let total = times.iter().map(|(time, _)| time).sum::<u64>();
    times.sort();
    works.sort();
    fills.sort();
    layers.sort();
    println!(
        "SUMMARY {pixels_per_em} px/em: {} glyphs, {failed} not drawn {errors:?}, {total} us together, \
         {:.2} ns per unit of work; \
         us per glyph: median {}, 99% {}, most {:?}; work: median {}, 99% {}, most {:?}; \
         work per pixel: median {:?}, most {:?}; layers: median {}, most {:?}; {}",
        glyphs.len(),
        total as f64 * 1000. / works.iter().map(|(work, _)| work).sum::<u64>().max(1) as f64,
        percentile(&times, 0.5).0,
        percentile(&times, 0.99).0,
        times.last().unwrap(),
        percentile(&works, 0.5).0,
        percentile(&works, 0.99).0,
        works.last().unwrap(),
        fills.get(fills.len() / 2).map(|(fill, _)| fill),
        fills.last(),
        percentile(&layers, 0.5).0,
        layers.last().unwrap(),
        paint_graph::counters(),
    );
}

fn color_glyphs(data: &[u8]) -> Vec<u32> {
    let Ok(font) = FontRef::new(data) else {
        return Vec::new();
    };
    let count = font.maxp().map_or(0, |maxp| maxp.num_glyphs());
    let glyphs = font.color_glyphs();
    (0..count as u32)
        .filter(|&glyph| {
            let format = skrifa::color::ColorGlyphFormat::ColrV1;
            glyphs.get_with_format(skrifa::GlyphId::new(glyph), format).is_some()
        })
        .collect()
}

fn fuzz(args: &[String]) {
    let seconds: u64 = args[0].parse().unwrap();
    let pixels_per_em: f32 = args[1].parse().unwrap();
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    for path in &args[2..] {
        let original = std::fs::read(path).unwrap();
        let tables = {
            let font = FontRef::new(&original).unwrap();
            let records = font.table_directory.table_records();
            let wanted = [*b"COLR", *b"CPAL", *b"glyf", *b"head", *b"loca", *b"CFF "];
            let tables = records.iter().filter(|record| {
                wanted.contains(&record.tag().to_be_bytes())
            });
            let ranges = tables.map(|record| {
                let start = record.offset() as usize;
                start..start + record.length() as usize
            });
            ranges.collect::<Vec<_>>()
        };
        let (mut drawn, mut refused, mut slowest) = (0u64, 0u64, (0, 0, 0));
        let start = Instant::now();
        let mut rounds = 0;
        while start.elapsed().as_secs() < seconds {
            rounds += 1;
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
                let started = Instant::now();
                match paint_graph::render(&data, 0, &[], glyph as u16, pixels_per_em) {
                    Ok(Some(_)) => drawn += 1,
                    _ => refused += 1,
                }
                slowest = slowest.max((started.elapsed().as_micros(), rounds, glyph));
            }
        }
        println!(
            "SUMMARY fuzz {path}: {rounds} damaged fonts, {drawn} glyphs drawn, {refused} refused, \
             slowest {slowest:?} (us, round, glyph), {:?} together",
            start.elapsed()
        );
    }
}

fn main() {
    log::set_logger(&Logger).unwrap();
    log::set_max_level(log::LevelFilter::Warn);
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args[0].as_str() {
        "sheet" => sheet(&args[1..]),
        "time" => time(&args[1..]),
        "all" => all(&args[1..]),
        "fuzz" => {
            log::set_max_level(log::LevelFilter::Off);
            fuzz(&args[1..]);
        }
        other => panic!("unknown command {other}"),
    }
    let logged = LOGGED.load(std::sync::atomic::Ordering::Relaxed);
    println!("SUMMARY {}: {logged} log lines", args[0]);
}
