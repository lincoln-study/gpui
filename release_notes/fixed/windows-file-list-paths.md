gpui_platform_windows: Let Explorer copy files that are dragged out of a window
or pasted from the clipboard when their paths start with `\\?\`, such as the
results of `std::fs::canonicalize`.
