gpui_renderer_wgpu: On adapters that draw on the processor, such as llvmpipe,
redraw only the part of a window that changed since its last frame. The window
keeps a copy of that frame, and its depth texture takes half the memory.
