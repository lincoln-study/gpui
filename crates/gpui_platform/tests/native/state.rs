use crate::{
    test,
    transition::{change_bounds, open_managed_window},
};

use gpui::{AsyncApp, Bounds, EmptyView, Pixels, WindowBounds, WindowHandle};
use libtest_mimic::Completion;

// AppKit requires completion notifications before reversing a transition.
#[cfg(not(target_os = "macos"))]
#[test(window_manager)]
async fn fullscreen_restores_windowed_bounds(cx: &mut AsyncApp) {
    let handle = open_managed_window(cx).await;
    let initial = handle.update(cx, |_, window, _| window.bounds()).unwrap();
    for entering in [true, false] {
        let before = handle.update(cx, |_, window, _| window.bounds()).unwrap();
        change_bounds(
            handle,
            |window| window.toggle_fullscreen(),
            move |window| {
                let frame = window.bounds();
                (window.is_fullscreen() == entering && frame.size != before.size).then_some(())
            },
            cx,
        )
        .await;
        let (fullscreen, frame, saved, inner) = handle
            .update(cx, |_, window, _| {
                (
                    window.is_fullscreen(),
                    window.bounds(),
                    window.window_bounds(),
                    window.inner_window_bounds(),
                )
            })
            .unwrap();
        assert_eq!(fullscreen, entering);
        if entering {
            assert_ne!(frame.size, initial.size);
            // A Wayland configure precedes presentation. Let the compositor
            // receive the fullscreen buffer before reversing the transition.
            crate::transition::wait_for_wayland_presentation(handle, cx).await;
            let WindowBounds::Fullscreen(restore) = saved else {
                panic!("expected fullscreen restore bounds, got {saved:?}");
            };
            assert_eq!(inner, saved);
            // X11 reports current geometry, not the WM's private restore frame.
            if cx.update(|cx| cx.compositor_name() != "X11") {
                assert_eq!(restore.size, initial.size);
                #[cfg(target_os = "windows")]
                assert_eq!(restore.origin, initial.origin);
            }
            handle
                .update(cx, |_, window, _| window.set_bounds(initial, None))
                .unwrap();
            cx.foreground_executor().spawn(async {}).await;
            assert_eq!(
                handle.update(cx, |_, window, _| window.bounds()).unwrap(),
                frame
            );
        } else {
            assert_eq!(frame.size, initial.size);
            #[cfg(target_os = "windows")]
            assert_eq!(frame.origin, initial.origin);
            assert_eq!(saved, WindowBounds::Windowed(frame));
        }
    }
}

async fn maximize(handle: WindowHandle<EmptyView>, cx: &mut AsyncApp) -> Bounds<Pixels> {
    let initial = handle.update(cx, |_, window, _| window.bounds()).unwrap();
    let (frame, saved) = change_bounds(
        handle,
        |window| window.zoom_window(),
        move |window| {
            // X11 may report the WM state before the new geometry.
            (window.is_maximized() && window.bounds().size != initial.size)
                .then(|| (window.bounds(), window.window_bounds()))
        },
        cx,
    )
    .await;
    assert!(frame.size.width > initial.size.width || frame.size.height > initial.size.height);
    cfg_select! {
        target_os = "macos" => assert_eq!(saved, WindowBounds::Windowed(frame)),
        target_os = "windows" => assert_eq!(saved, WindowBounds::Maximized(initial)),
        _ => assert!(matches!(saved, WindowBounds::Maximized(_))),
    }

    initial
}

#[test(window_manager)]
async fn zoom_twice_restores_the_windowed_frame(cx: &mut AsyncApp) -> Completion {
    if std::env::var("GPUI_TEST_COMPOSITOR").as_deref() == Ok("Wayland") {
        return Completion::ignored_with("Sway does not implement xdg_toplevel maximization");
    }

    let handle = open_managed_window(cx).await;
    let initial = maximize(handle, cx).await;
    let restored = change_bounds(
        handle,
        |window| window.zoom_window(),
        move |window| {
            (!window.is_maximized() && window.bounds() == initial).then(|| window.window_bounds())
        },
        cx,
    )
    .await;
    assert_eq!(restored, WindowBounds::Windowed(initial));
    Completion::Completed
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod initial_state {
    use super::{AsyncApp, Bounds, Completion, EmptyView, Pixels, WindowBounds, test};
    use crate::desktop::window_options;
    use futures::channel::oneshot;
    use gpui::{AppContext as _, Window, WindowOptions};

    async fn open_larger_than_requested(
        state: fn(Bounds<Pixels>) -> WindowBounds,
        applied: fn(&Window) -> bool,
        cx: &mut AsyncApp,
    ) {
        let options = window_options();
        let requested = options.window_bounds.unwrap().get_bounds();
        let options = WindowOptions {
            window_bounds: Some(state(requested)),
            ..options
        };
        let (send, grown) = oneshot::channel();
        cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                let mut send = Some(send);
                cx.observe_window_bounds(window, move |_, window, _| {
                    let size = window.bounds().size;
                    if applied(window)
                        && size.width > requested.size.width
                        && size.height > requested.size.height
                        && let Some(send) = send.take()
                    {
                        let _ = send.send(());
                    }
                })
                .detach();
                EmptyView
            })
        })
        .await
        .unwrap();
        grown
            .await
            .expect("window closed before reaching its initial state");
    }

    #[test(window_manager)]
    async fn window_opens_fullscreen(cx: &mut AsyncApp) {
        open_larger_than_requested(WindowBounds::Fullscreen, Window::is_fullscreen, cx).await;
    }

    #[test(window_manager)]
    async fn window_opens_maximized(cx: &mut AsyncApp) -> Completion {
        if cx.update(|cx| cx.compositor_name() == "Wayland") {
            return Completion::ignored_with("Sway does not implement xdg_toplevel maximization");
        }
        open_larger_than_requested(WindowBounds::Maximized, Window::is_maximized, cx).await;
        Completion::Completed
    }
}

#[cfg(not(target_os = "macos"))]
mod minimization {
    use super::{
        AsyncApp, Completion, EmptyView, WindowHandle, maximize, open_managed_window, test,
    };
    use crate::transition::wait_for_visibility;
    use futures::channel::oneshot;
    use gpui::WindowVisibility;
    async fn minimize(handle: WindowHandle<EmptyView>, cx: &mut AsyncApp) {
        handle
            .update(cx, |_, window, _| window.minimize_window())
            .unwrap();
        wait_for_visibility(handle, WindowVisibility::Hidden, cx).await;
    }

    async fn minimize_and_reactivate(handle: WindowHandle<EmptyView>, cx: &mut AsyncApp) {
        let (initial, was_maximized) = handle
            .update(cx, |_, window, _| (window.bounds(), window.is_maximized()))
            .unwrap();
        minimize(handle, cx).await;
        handle
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        // The OS may deny foreground focus. Check presentation, not focus stealing.
        wait_for_visibility(handle, WindowVisibility::Visible, cx).await;
        let (send, frame) = oneshot::channel();
        handle
            .update(cx, |_, window, _| {
                window.on_next_frame(move |window, _| {
                    let _ = send.send((window.bounds(), window.is_maximized()));
                });
            })
            .unwrap();
        let (restored, maximized) = frame.await.unwrap();
        assert_eq!(restored, initial);
        assert_eq!(maximized, was_maximized);
    }

    #[test(window_manager)]
    async fn activation_restores_a_minimized_window_and_resumes_frames(
        cx: &mut AsyncApp,
    ) -> Completion {
        if cx.update(|cx| cx.compositor_name() == "Wayland") {
            return Completion::ignored_with(
                "Wayland has no minimized-state acknowledgement or unminimize request",
            );
        }
        let handle = open_managed_window(cx).await;
        minimize_and_reactivate(handle, cx).await;
        maximize(handle, cx).await;
        minimize_and_reactivate(handle, cx).await;
        Completion::Completed
    }

    #[test(window_manager)]
    async fn closing_a_minimized_window_releases_its_root(cx: &mut AsyncApp) -> Completion {
        if cx.update(|cx| cx.compositor_name() == "Wayland") {
            return Completion::ignored_with("Wayland has no minimized-state acknowledgement");
        }
        let handle = open_managed_window(cx).await;
        minimize(handle, cx).await;
        let root = handle
            .update(cx, |_, window, cx| {
                window.remove_window();
                cx.weak_entity()
            })
            .unwrap();
        assert!(root.upgrade().is_none());
        Completion::Completed
    }
}
