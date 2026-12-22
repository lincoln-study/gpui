gpui_platform_linux: Leave the screen alone when a rebuilt scene looks exactly
like the one already on it. A backend can do the same by implementing
`PlatformWindow::draw_if_changed` and returning `DrawOutcome::Unchanged`.
