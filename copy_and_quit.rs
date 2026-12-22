//! Copies a text and quits half a second later.
fn main() {
    gpui_platform::application().run(|cx| {
        let text = "kept after quit".to_owned();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        cx.spawn(async move |cx| {
            let half_a_second = std::time::Duration::from_millis(500);
            cx.background_executor().timer(half_a_second).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
