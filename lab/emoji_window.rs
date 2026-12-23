//! Shows a few lines with emoji until it is stopped.
use gpui::{
    App, AsyncApp, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb,
    size,
};

struct Emoji;

impl Render for Emoji {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let line = |height: f32, text: &'static str| div().text_size(px(height)).child(text);
        div()
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x202020))
            .child(line(16., "Pizza at noon? 🍕 See you there 👋🏽 🎉"))
            .child(line(28., "👩‍💻 🧑‍🚀 👨‍👩‍👧‍👦 🏳️‍🌈 🇯🇵 🇨🇦 1️⃣ ❤️‍🔥 ☕ 🎂"))
            .child(line(56., "😀 😍 🤯 🦊 🌍 🚀"))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(480.), px(200.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let window = cx.open_window(options, |_, cx| cx.new(|_| Emoji));
        cx.spawn(async move |_: &mut AsyncApp| {
            if let Err(error) = window.await {
                eprintln!("no window: {error:#}");
            }
        })
        .detach();
    });
}
