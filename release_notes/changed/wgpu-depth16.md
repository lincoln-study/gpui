gpui_renderer_wgpu: Use 16-bit depth buffers when scene ordering depths remain
distinct after unorm quantization, halving depth attachment memory in typical
scenes.
