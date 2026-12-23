gpui: Use `PolychromeSprite::with_premultiplied_alpha()` for atlas tiles
with premultiplied BGRA pixels to avoid dark edges when scaling images.
Initialize the reserved `pad` field to zero for straight alpha. A value of
`1` now selects premultiplied input.
