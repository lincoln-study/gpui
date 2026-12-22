gpui_renderer_wgpu: On Linux machines without a GPU, a window's first GPU
context also stays on the Vulkan-only `wgpu` instance, with its software
adapter. EGL and Mesa's GL driver are no longer loaded there. They could only
offer another software renderer.
