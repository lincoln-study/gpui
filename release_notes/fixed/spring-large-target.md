gpui: `with_spring` animations with large targets now finish. A spring moving toward a value in the thousands could stop a fraction of a pixel short of it and keep requesting frames forever.
