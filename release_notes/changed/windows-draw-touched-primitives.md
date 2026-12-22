gpui_renderer_d3d11: Reduce CPU use when part of a window changes on Windows
without a GPU. Only the primitives that touch the changed regions are uploaded
and drawn, instead of the whole scene.
