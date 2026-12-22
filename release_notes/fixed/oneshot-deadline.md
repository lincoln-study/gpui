gpui: Finish a one-shot animation when a frame lands exactly on its deadline.
This avoids repeating the final frame and delaying the next animation in a chain.
