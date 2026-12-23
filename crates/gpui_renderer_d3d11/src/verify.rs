//! Compares every partly redrawn frame with a full redraw of the same buffer.

use std::sync::{
    OnceLock,
    atomic::{AtomicI64, AtomicU64, Ordering::Relaxed},
};

/// The share of the target that the current frame redraws, per mille.
pub(crate) static REDRAWN: AtomicI64 = AtomicI64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static PARTIAL: AtomicU64 = AtomicU64::new(0);
static UNCHANGED: AtomicU64 = AtomicU64::new(0);
static DIFFERENT: AtomicU64 = AtomicU64::new(0);
static WORST: AtomicU64 = AtomicU64::new(0);
static SHARE: AtomicI64 = AtomicI64::new(0);

pub(crate) fn has(name: &str) -> bool {
    static WORDS: OnceLock<String> = OnceLock::new();
    WORDS
        .get_or_init(|| std::env::var("LAB").unwrap_or_default())
        .split(',')
        .any(|word| word == name)
}

/// Returns whether they are the same.
pub(crate) fn compare(partial: &gpui::BgraImage, full: &gpui::BgraImage, buffers: usize) -> bool {
    let size = full.size();
    let (width, height) = (size.width.0.max(1) as usize, size.height.0.max(1) as usize);
    let frame = FRAMES.fetch_add(1, Relaxed) + 1;
    let share = REDRAWN.load(Relaxed);
    SHARE.fetch_add(share, Relaxed);
    if share == 0 {
        UNCHANGED.fetch_add(1, Relaxed);
    } else if share < 1000 {
        PARTIAL.fetch_add(1, Relaxed);
    }
    let (mut count, mut worst) = (0u64, 0u8);
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    let (partial, full) = (partial.as_bytes(), full.as_bytes());
    if partial != full {
        for (index, (a, b)) in partial
            .chunks_exact(4)
            .zip(full.chunks_exact(4))
            .enumerate()
        {
            let off = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
            if off > 0 {
                count += 1;
                worst = worst.max(off);
                let (x, y) = (index % width, index / width);
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
        DIFFERENT.fetch_add(1, Relaxed);
        WORST.fetch_max(u64::from(worst), Relaxed);
        eprintln!(
            "DIFFERENT frame={frame} pixels={count} worst={worst} box={left},{top},{right},{bottom} redrawn={share}"
        );
    }
    eprintln!(
        "VERIFY frames={frame} partial={} unchanged={} different={} worst={} share={:.1} size={width}x{height} buffers={buffers}",
        PARTIAL.load(Relaxed),
        UNCHANGED.load(Relaxed),
        DIFFERENT.load(Relaxed),
        WORST.load(Relaxed),
        SHARE.load(Relaxed) as f64 / frame as f64 / 10.0,
    );
    count == 0
}
