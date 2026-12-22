gpui: `Quad`, `Shadow` and `PolychromeSprite` have a `corner_curve`.
`CornerCurve::Continuous` draws rounded corners with the continuous curve of
Core Animation's `kCACornerCurveContinuous`. Code that builds these primitives
itself must set the field; `CornerCurve::Circular` keeps the current corners.
