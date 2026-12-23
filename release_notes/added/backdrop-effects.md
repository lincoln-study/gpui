gpui: Add `Window::paint_backdrop_effect`, which runs WGSL compute and draw
steps over what was painted below it. The Metal and wgpu renderers draw it.
Direct3D 11 draws nothing for it yet.
