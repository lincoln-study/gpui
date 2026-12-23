gpui_renderer_d3d11: Shrink Direct3D 11 structured instance buffers back toward
their initial capacities after 64 consecutive frames at or below a quarter of
capacity, releasing GPU memory retained after transient scene spikes.
