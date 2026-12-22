gpui_renderer_wgpu: Upload atlas tiles with one CPU copy instead of two. The
atlas now writes each tile to the wgpu queue when it is inserted.
