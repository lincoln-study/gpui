gpui: Ignore OpenType feature values larger than `u32::MAX` when loading
font settings. Previously these could wrap around and toggle a feature.
