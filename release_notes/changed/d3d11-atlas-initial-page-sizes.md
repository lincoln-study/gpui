gpui_renderer_d3d11: Start the first packed non-image Direct3D 11 atlas page of
each kind at 512x512 and use 512x1024 pages for the first two aligned image
pages, reducing initial atlas texture memory before growing to 1024x1024.
