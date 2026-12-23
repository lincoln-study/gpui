//! Posts one system notification with the body from the command line.
use gpui::{App, SystemNotification};
use std::time::Duration;

fn main() {
    let body = std::env::args().nth(1).unwrap();
    gpui_platform::headless().run(move |cx: &mut App| {
        cx.show_system_notification(SystemNotification {
            tag: "test".into(),
            title: "Test".into(),
            body: body.into(),
            actions: Vec::new(),
        });
        cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
