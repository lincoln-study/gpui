gpui: Clip `overflow_hidden` and scrolled content at the inner edge of the
painted border when rounding to device pixels makes the border wider. Content
showed through the innermost pixel of translucent and dashed borders, for
example a 1px border at a scale factor of 1.75.
