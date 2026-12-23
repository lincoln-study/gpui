//! Draws a few emoji with the installed fonts and prints the time and the peak memory it took.
use gpui::{FontRun, PlatformTextSystem as _, RenderGlyphParams, font, px};
use gpui_renderer_wgpu::CosmicTextSystem;
use std::time::Instant;

fn main() {
    let count: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let start = Instant::now();
    let system = CosmicTextSystem::new("DejaVu Sans");
    let font_id = system.font_id(&font("DejaVu Sans")).unwrap();
    let started = start.elapsed();
    let mut bytes = 0;
    for text in ["😀", "🎉", "🚀", "🐍", "🍕", "👍", "🎂", "🌍", "🔥", "🦀"].iter().take(count) {
        let run = FontRun {
            len: text.len(),
            font_id,
        };
        let layout = system.layout_line(text, px(16.), &[run]);
        for run in &layout.runs {
            for glyph in &run.glyphs {
                let params = RenderGlyphParams {
                    font_id: run.font_id,
                    glyph_id: glyph.id,
                    font_size: px(16.),
                    subpixel_variant: Default::default(),
                    scale_factor: 2.,
                    is_emoji: glyph.is_emoji,
                    subpixel_rendering: false,
                    dilation: 0,
                };
                let bounds = system.glyph_raster_bounds(&params).unwrap();
                if bounds.size.width.0 > 0 {
                    let (_, pixels) = system.rasterize_glyph(&params, bounds).unwrap();
                    bytes += pixels.len();
                }
            }
        }
    }
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let value = |name: &str| {
        let line = status.lines().find(|line| line.starts_with(name)).unwrap();
        line.split_whitespace().nth(1).unwrap().to_owned()
    };
    println!(
        "{} {} {} {} {bytes}",
        started.as_micros(),
        start.elapsed().as_micros(),
        value("VmHWM"),
        value("RssAnon"),
    );
}
