//! emoji_sheet FONT LIST PIXELS_PER_EM OUT.ppm [FAMILY]: draws the lines of LIST with the text system.
//!
//! Each line gets a cell of 5/4 em, 64 per row. A line may start with a font weight and a tab.
//! FAMILY is then the family of the text font.
use gpui::{Font, FontId, FontRun, FontWeight, PlatformTextSystem as _, RenderGlyphParams, font, px};
use gpui_renderer_wgpu::CosmicTextSystem;
use std::{borrow::Cow, io::Write as _};

const COLUMNS: usize = 64;
const TEXT_FONT: &[u8] = include_bytes!("../../../assets/fonts/lilex/Lilex-Regular.ttf");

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

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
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
