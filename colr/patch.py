"""Opens the renderer to the lab program and counts what it does. Run in the root of the source."""
import re

root = "crates/gpui_renderer_wgpu/src/"


def change(name, *edits):
    text = open(root + name, encoding="utf-8").read()
    for old, new in edits:
        assert text.count(old) >= 1, (name, old)
        text = text.replace(old, new, 1)
    open(root + name, "w", encoding="utf-8").write(text)


change("gpui_renderer_wgpu.rs", ("mod paint_graph;", "pub mod paint_graph;"))
change(
    "paint_graph.rs",
    ("pub(crate) fn render(", "pub fn render("),
    (
        "/// The most pixels",
        """static WORK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static LAYERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static NEGATIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static TEXT_COLOR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static UNBOXED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
const ORDER: std::sync::atomic::Ordering = std::sync::atomic::Ordering::Relaxed;
pub fn reset_stats() { WORK.store(0, ORDER); LAYERS.store(0, ORDER); }
pub fn stats() -> (u64, usize) { (WORK.load(ORDER), LAYERS.load(ORDER)) }
pub fn counters() -> String {
    format!("{} gradients with a negative radius, {} uses of the text color, {} glyphs without a clip box",
        NEGATIVE.swap(0, ORDER), TEXT_COLOR.swap(0, ORDER), UNBOXED.swap(0, ORDER))
}

/// The most pixels""",
    ),
    ("        None => {\n            glyph.paint", "        None => {\n            UNBOXED.fetch_add(1, ORDER);\n            glyph.paint"),
    ("        self.layers.push(layer);", "        self.layers.push(layer);\n        LAYERS.fetch_max(self.layers.len(), ORDER);"),
    ("        self.work_left = self.work_left?.checked_sub(work);", "        WORK.fetch_add(work, ORDER);\n        self.work_left = self.work_left?.checked_sub(work);"),
    ("            None => Color::BLACK,", "            None => { TEXT_COLOR.fetch_add(1, ORDER); Color::BLACK }"),
    ("        match brush {", "        if let Brush::RadialGradient { r0, r1, .. } = &brush\n            && (*r0 < 0. || *r1 < 0.) { NEGATIVE.fetch_add(1, ORDER); }\n        match brush {"),
)
