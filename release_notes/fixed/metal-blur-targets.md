gpui_renderer_metal: Release the scratch textures of `MetalRenderer::blur()`
after two unused frames, also in windows without a backdrop, where they used
to pile up. A small blur now overwrites and returns its source.
