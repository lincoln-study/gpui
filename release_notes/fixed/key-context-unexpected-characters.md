gpui: Return an error from `KeyContext::parse` for unexpected characters, such
as the comma in `Editor, Pane`, instead of overflowing the stack.
