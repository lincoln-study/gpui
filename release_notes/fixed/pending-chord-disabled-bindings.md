gpui: Keep a multi-keystroke binding working when an outer context has a `null`
binding for the same keystrokes, and stop waiting for a longer binding that is
disabled in the focused context.
