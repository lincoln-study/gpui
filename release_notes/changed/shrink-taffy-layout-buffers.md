gpui: Compact `TaffyLayoutEngine` node storage and shrink its auxiliary layout
maps and scratch buffers after 64 consecutive frames of low usage, releasing
memory retained after large transient element trees.
