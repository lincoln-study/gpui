gpui: Redraw a view and run its observers when it is notified from an
`on_focus`, `on_blur` or other focus listener. These notifications used to be
lost, so a field could keep its unfocused look until the next redraw.
