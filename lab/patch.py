"""patch.py FROM TO: copies the painter and adds counters for what it does."""
import sys

source, target = sys.argv[1:]
text = open(source, encoding="utf-8").read()
for old, new in (
    (
        "/// The most pixels",
        """use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
static WORK: AtomicU64 = AtomicU64::new(0);
static LAYERS: AtomicUsize = AtomicUsize::new(0);
static OUTLINES: AtomicUsize = AtomicUsize::new(0);
static NEGATIVE: AtomicUsize = AtomicUsize::new(0);
static TEXT_COLOR: AtomicUsize = AtomicUsize::new(0);
static UNBOXED: AtomicUsize = AtomicUsize::new(0);
pub fn reset_stats() {
    WORK.store(0, Relaxed);
    LAYERS.store(0, Relaxed);
    OUTLINES.store(0, Relaxed);
}
pub fn stats() -> (u64, usize, usize) {
    (WORK.load(Relaxed), LAYERS.load(Relaxed), OUTLINES.load(Relaxed))
}
pub fn counters() -> String {
    format!(
        "{} gradients with a negative radius, {} uses of the text color, {} glyphs without a clip box",
        NEGATIVE.swap(0, Relaxed),
        TEXT_COLOR.swap(0, Relaxed),
        UNBOXED.swap(0, Relaxed)
    )
}

/// The most pixels""",
    ),
    ("        None => {\n            painter.follow", "        None => {\n            UNBOXED.fetch_add(1, Relaxed);\n            painter.follow"),
    ("        self.layers.push(layer);", "        self.layers.push(layer);\n        LAYERS.fetch_max(self.layers.len(), Relaxed);"),
    ("        self.work_left?;", "        OUTLINES.fetch_add(1, Relaxed);\n        self.work_left?;"),
    ("        self.work_left = self.work_left?.checked_sub(work);", "        WORK.fetch_add(work, Relaxed);\n        self.work_left = self.work_left?.checked_sub(work);"),
    ("            None => Color::BLACK,", "            None => {\n                TEXT_COLOR.fetch_add(1, Relaxed);\n                Color::BLACK\n            }"),
    (
        "        match brush {",
        """        if let Brush::RadialGradient { r0, r1, .. } = &brush
            && (*r0 < 0. || *r1 < 0.)
        {
            NEGATIVE.fetch_add(1, Relaxed);
        }
        match brush {""",
    ),
):
    assert text.count(old) == 1, (old, text.count(old))
    text = text.replace(old, new)
open(target, "w", encoding="utf-8", newline="\n").write(text)
