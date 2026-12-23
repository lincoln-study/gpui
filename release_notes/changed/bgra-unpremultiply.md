gpui: Speed up conversion of translucent pixels in
`BgraImage::from_premultiplied_bgra` by reusing channel values for each alpha.
