//! Prints which installed font draws each text and whether it is drawn in color.
use gpui::{FontId, FontRun, PlatformTextSystem as _, font, px};
use gpui_renderer_wgpu::CosmicTextSystem;
use std::borrow::Cow;

const LILEX: &[u8] = include_bytes!("../../../assets/fonts/lilex/Lilex-Regular.ttf");

fn family(system: &CosmicTextSystem, font_id: FontId) -> String {
    let font = system.font_data(font_id).unwrap();
    let data: &[u8] = (*font.data).as_ref();
    let font = swash::FontRef::from_index(data, font.index as usize).unwrap();
    let mut names = font.localized_strings();
    names
        .find(|name| name.id() == swash::StringId::Family)
        .unwrap()
        .to_string()
}

fn main() {
    let system = CosmicTextSystem::new("DejaVu Sans");
    system.add_fonts(vec![Cow::Borrowed(LILEX)]).unwrap();
    for name in ["DejaVu Sans", "Lilex"] {
        let font_id = system.font_id(&font(name)).unwrap();
        for text in [
            "\u{2639}\u{fe0f}",
            "\u{2764}\u{fe0f}",
            "\u{1f600}",
            "1\u{fe0f}\u{20e3}",
            "\u{1f469}\u{200d}\u{1f4bb}",
            "\u{1f1ef}\u{1f1f5}",
            "\u{2639}",
            "\u{2764}",
            "\u{2194}",
            "\u{2122}",
            "1",
        ] {
            let run = FontRun {
                len: text.len(),
                font_id,
            };
            let layout = system.layout_line(text, px(16.), &[run]);
            let mut glyphs = Vec::new();
            for run in &layout.runs {
                for glyph in &run.glyphs {
                    let color = if glyph.is_emoji { "in color" } else { "outline" };
                    glyphs.push(format!("{} {color}", family(&system, run.font_id)));
                }
            }
            println!("SUMMARY {name}: {text} => {}", glyphs.join(", "));
        }
    }
}
