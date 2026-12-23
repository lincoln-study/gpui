"""mutate.py FILE: breaks each part of the painter by hand. Its unit tests have to notice every time."""
import subprocess, sys

path = sys.argv[1]
original = open(path, encoding="utf-8").read()
changes = {
    "upside down": ("Transform::from_scale(scale, -scale)", "Transform::from_scale(scale, scale)"),
    "clip box only for the layer": (
        "Some(clip_box) => painter.clip_box(clip_box).map(|clip| clip.bounds()),",
        "Some(_) => { painter.follow(&glyph)?; painter.bounds }",
    ),
    "first angle as it is": ("start_angle - 0.001,", "start_angle,"),
    "clockwise": (".pre_scale(1., -1.)", ""),
    "center of the sweep": (".pre_translate(c0.x, c0.y)", ""),
    "circles swapped": ("point(c0),\n                r0,\n                point(c1),\n                r1,", "point(c1),\n                r1,\n                point(c0),\n                r0,"),
    "blend mode": ("CompositeMode::SrcAtop => BlendMode::SourceAtop", "CompositeMode::SrcAtop => BlendMode::SourceOver"),
    "blend mode of a layer": ("self.pop(blend_mode(composite_mode));", "self.pop(BlendMode::SourceOver);"),
    "clip of a layer": (
        "self.fill_path(&clip, pattern, blend_mode)",
        "let clip = PathBuilder::from_rect(self.canvas()?); self.fill_path(&clip, pattern, blend_mode)",
    ),
    "opacity": ("color.apply_opacity(alpha);", "let _ = (&mut color, alpha);"),
    "premultiplied": ("image.take_demultiplied()", "image.take()"),
    "transform": ("self.transforms.push(self.transform_after(transform));", "let _ = transform; self.transforms.push(self.transform());"),
    "work limit": ("const MAX_WORK: u64 = 1 << 28;", "const MAX_WORK: u64 = 1 << 50;"),
    "rows of segments": ("self.spend(WORK_PER_CROSSING * crossings as u64)?;", "let _ = (WORK_PER_CROSSING, crossings);"),
    "segments that cross": ("self.spend(path.len() as u64 * most_in_row as u64)", "Some(())"),
    "nothing to see": ("return Ok(Some(Image::new()));", "return Ok(None);"),
    "stops as work": ("self.spend_on_fill(path, 1 + stops)?;", "let _ = stops; self.spend_on_fill(path, 1)?;"),
    "size limit": ('ensure!(pixels <= MAX_LAYER_PIXELS, "color glyph is too large");', ""),
    "layer limit": ("if self.layers.len() as u64 >= self.max_layers {", "if self.max_layers == u64::MAX {"),
}
for name, (old, new) in changes.items():
    assert original.count(old) == 1, (name, original.count(old))
if "--dry-run" in sys.argv:
    sys.exit(print(len(changes), "changes fit"))
missed = 0
try:
    for name, (old, new) in changes.items():
        open(path, "w", encoding="utf-8").write(original.replace(old, new))
        done = subprocess.run(["cargo", "test"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=300)
        failed = [line.split()[1].rsplit("::", 1)[1] for line in done.stdout.splitlines() if line.startswith("test ") and line.endswith("FAILED")]
        if not failed:
            missed += 1
            # Not in the words cargo uses, because this isn't a failure of the painter's build.
            print(done.stdout[-1500:].replace("could not compile", "couldn't compile"))
        print(f"SUMMARY broken: {name}: {'noticed by ' + ', '.join(failed) if failed else 'NOT NOTICED'}", flush=True)
finally:
    open(path, "w", encoding="utf-8").write(original)
sys.exit(missed)
