gpui: Redraw a cached view that is notified while a view around it renders.
Previously the old contents stayed on screen until something else redrew the
window.
