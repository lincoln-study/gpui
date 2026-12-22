gpui: `with_animations` now renders the element unchanged when the animation
chain is empty. Previously, an empty chain caused a panic during layout.
