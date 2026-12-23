gpui_renderer_metal: Offscreen scenes and blurs share the next frame's command
buffer, which saves almost 2 MB of driver memory for each one in flight.
Replace `take_scene_texture()`, `set_scene_texture()` and `render_scene()` with
`new_scene_texture()` and `encode_offscreen()`.
