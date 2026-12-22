gpui_renderer_wgpu: On adapters that draw on the processor, such as llvmpipe,
redraw only the part of a window that changed since its last frame. For this, a
window whose frames change little keeps a copy of the last one, if the copy
takes at most 10 MB and the surface can be copied to. On these adapters, render
pipelines are now created when they are first used.
