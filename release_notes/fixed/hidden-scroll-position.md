gpui: A scroll container that is `.hidden()` for a while, such as an inactive tab,
keeps its scroll position, and scroll requests made on its `ScrollHandle` meanwhile
apply when it is shown again.
