gpui: `PathBuilder::arc_to` and `relative_arc_to` draw the requested arc when the
two radii differ. It could start and end away from the points it joins. Arcs also
end exactly at the requested point, so a stroked circle made of two arcs no longer
sometimes has a small spike where it closes.
