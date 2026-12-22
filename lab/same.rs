//! Asks the old and the new code for every glyph of real emoji fonts, and measures how much of
//! each font file they load.
use std::{fs::File, hint::black_box, time::Instant};

use memmap2::Mmap;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FallbackFontClass {
    Monospace,
    #[default]
    Proportional,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GlyphId(pub u32);

#[allow(dead_code)]
#[path = "old.rs"]
mod old;

#[allow(dead_code)]
#[path = "new.rs"]
mod new;

fn resident_kilobytes(name: &str) -> usize {
    let maps = std::fs::read_to_string("/proc/self/smaps").unwrap();
    let mut ours = false;
    let mut sum = 0;
    for line in maps.lines() {
        let first = line.split_whitespace().next().unwrap_or("");
        if first.contains('-') && !first.ends_with(':') {
            ours = line.ends_with(name);
        } else if ours && first == "Rss:" {
            sum += line.split_whitespace().nth(1).unwrap().parse::<usize>().unwrap();
        }
    }
    sum
}

macro_rules! ask {
    ($code:ident, $path:expr) => {{
        let file = File::open($path).unwrap();
        // The file doesn't change while this runs.
        let data = unsafe { Mmap::map(&file).unwrap() };
        let support = $code::ColorGlyphSupport {
            colr: $code::ColrSupport::Layers,
            bitmaps: $code::ColorBitmapSupport::Drawn,
        };
        let began = Instant::now();
        let info = $code::FontFaceInfo::from_font_data(&data, 0, support);
        let time = began.elapsed();
        let resident = resident_kilobytes($path);
        let color: Vec<bool> = (0..=u16::MAX as u32).map(|id| info.is_color_glyph(GlyphId(id))).collect();
        println!(
            "{:4} {} color glyphs, {} KB of {} KB loaded, {:?}",
            stringify!($code),
            color.iter().filter(|c| **c).count(),
            resident,
            data.len() / 1024,
            time
        );
        black_box(&data);
        color
    }};
}

fn main() {
    for path in std::env::args().skip(1) {
        println!("{path}");
        let old = ask!(old, &path);
        let new = ask!(new, &path);
        assert!(old.contains(&true) || !path.contains("NotoColorEmoji.ttf") && !path.contains("Blobmoji"), "no color glyphs at all");
        assert_eq!(old, new);
        println!("the same answer for every glyph");
    }
}
