"""Breaks each part of the painter by hand. Its unit tests have to notice every time."""
import os, subprocess, sys

path = "crates/gpui_renderer_wgpu/src/paint_graph.rs"
original = open(path, encoding="utf-8").read()
changes = {
    "upside down": ("Transform::from_scale(scale, -scale)", "Transform::from_scale(scale, scale)"),
    "clip box only for the layer": (
        "Some(clip_box) => painter.clip_box(clip_box).map(|clip| clip.bounds()),",
        "Some(_) => { glyph.paint(location, &mut painter)?; painter.bounds }",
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
    "stops as work": ("self.spend_on_fill(path, 1 + stops)?;", "let _ = stops; self.spend_on_fill(path, 1)?;"),
    "size limit": ('ensure!(pixels <= MAX_LAYER_PIXELS, "color glyph is too large");', ""),
    "layer limit": ("if self.layers.len() as u64 >= self.max_layers {", "if self.max_layers == u64::MAX {"),
}
command = ["cargo", "test", "--locked", "-p", "gpui_renderer_wgpu", "--lib", "paint_graph"]
environment = {**os.environ, "CARGO_INCREMENTAL": "1"}
missed = 0
try:
    for name, (old, new) in changes.items():
        assert original.count(old) == 1, (name, original.count(old))
        open(path, "w", encoding="utf-8").write(original.replace(old, new))
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=600, env=environment)
        failed = [line.split()[1].rsplit("::", 1)[1] for line in done.stdout.splitlines() if line.startswith("test ") and line.endswith("FAILED")]
        if not failed:
            missed += 1
            print(done.stdout[-1500:])
        print(f"SUMMARY broken: {name}: {'noticed by ' + ', '.join(failed) if failed else 'NOT NOTICED'}", flush=True)
finally:
    open(path, "w", encoding="utf-8").write(original)
sys.exit(missed)
