gpui: Stop `Window::keystroke_text_for` and `Window::bindings_for_action` from
returning a multi-keystroke binding that can't be typed because a later binding
runs on its first keystrokes.
