//! Scrolls 10,000 distinct 64x64 sprites through a `WgpuAtlas` in windows of 100, five
//! passes, and reports the cost of uploading each frame's new sprites.

use gpui::{
    AtlasKey, DevicePixels, FontId, GlyphId, ImageId, Pixels, PlatformAtlas, Point,
    RenderGlyphParams, RenderImageParams, Size,
};
use gpui_renderer_wgpu::WgpuAtlas;
use std::{borrow::Cow, sync::Arc, time::Instant};

const SPRITES: usize = 10_000;
const WINDOW: usize = 100;
const PASSES: usize = 5;
const SIDE: i32 = 64;

fn main() {
    let (adapter_name, device, queue) = gpui::block_on(async {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .expect("no wgpu adapter");
        let info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("no wgpu device");
        (
            format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type),
            Arc::new(device),
            Arc::new(queue),
        )
    });
    println!("adapter: {adapter_name}");

    // A full window per frame is a fling; eight sprites per frame is a slow scroll.
    for step in [WINDOW, 8] {
        for glyph_interval in [None, Some(8), Some(1)] {
            run(step, glyph_interval, &device, &queue);
        }
    }
}

fn run(
    step: usize,
    glyph_interval: Option<usize>,
    device: &Arc<wgpu::Device>,
    queue: &Arc<wgpu::Queue>,
) {
    let atlas = WgpuAtlas::new(
        device.clone(),
        queue.clone(),
        wgpu::TextureFormat::Bgra8Unorm,
    );
    let size = Size {
        width: DevicePixels(SIDE),
        height: DevicePixels(SIDE),
    };
    let pixels = vec![0x7f; (SIDE * SIDE * 4) as usize];
    let key = |sprite: usize| {
        AtlasKey::Image(RenderImageParams {
            image_id: ImageId(sprite),
            frame_index: 0,
        })
    };
    let glyph_size = gpui::size(DevicePixels(16), DevicePixels(16));
    let mask = [0x80; 16 * 16];
    let glyph_key = |sprite: usize| {
        AtlasKey::Glyph(RenderGlyphParams {
            font_id: FontId(0),
            glyph_id: GlyphId(sprite as u32 + 1),
            font_size: Pixels::from(16.0),
            subpixel_variant: Point::default(),
            scale_factor: 1.0,
            is_emoji: false,
            subpixel_rendering: false,
            dilation: 0,
        })
    };
    let mut wall = Vec::new();
    let mut cpu = Vec::new();

    for _ in 0..PASSES {
        let mut glyph_misses = 0;
        let (mut first, mut end) = (0, 0);
        while end < SPRITES {
            let next_end = if end == 0 { WINDOW } else { end + step }.min(SPRITES);
            let next_first = next_end.saturating_sub(WINDOW);

            let cpu_start = thread_cpu_ns();
            let start = Instant::now();
            for sprite in first..next_first {
                atlas.remove(&key(sprite));
            }
            for sprite in end..next_end {
                atlas
                    .get_or_insert_with(key(sprite), &mut || {
                        Ok(Some((size, Cow::Borrowed(pixels.as_slice()))))
                    })
                    .expect("atlas insert")
                    .expect("atlas tile");
                if glyph_interval.is_some_and(|interval| sprite.is_multiple_of(interval)) {
                    atlas
                        .get_or_insert_with(glyph_key(sprite), &mut || {
                            glyph_misses += 1;
                            Ok(Some((glyph_size, Cow::Borrowed(mask.as_slice()))))
                        })
                        .expect("glyph insert")
                        .expect("glyph tile");
                }
            }
            atlas.before_frame();
            queue.submit([]);
            wall.push(start.elapsed().as_nanos() as u64);
            if let (Some(before), Some(after)) = (cpu_start, thread_cpu_ns()) {
                cpu.push(after - before);
            }
            // Not timed: keeps the GPU from falling behind the producer.
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("device poll");
            (first, end) = (next_first, next_end);
        }
        // Leave the screen, so every pass starts from an empty atlas.
        for sprite in first..end {
            atlas.remove(&key(sprite));
        }
        if let Some(interval) = glyph_interval {
            assert_eq!(glyph_misses, SPRITES.div_ceil(interval));
            for sprite in (0..SPRITES).step_by(interval) {
                atlas.remove(&glyph_key(sprite));
            }
        }
        assert_eq!(atlas.memory_stats().total_bytes(), 0);
    }

    let stats = atlas.memory_stats();
    if let Some(interval) = glyph_interval {
        println!("one new A8 glyph per {interval} images");
    }
    println!("step {step}: {} frames", wall.len());
    report("wall", &mut wall);
    report("thread cpu", &mut cpu);
    println!(
        "  atlas bytes: peak {}, final {}",
        stats.peak_bytes,
        stats.total_bytes()
    );
}

fn report(label: &str, samples: &mut [u64]) {
    if samples.is_empty() {
        return;
    }
    samples.sort_unstable();
    let at = |percent: usize| samples[(samples.len() - 1) * percent / 100] as f64 / 1000.0;
    println!("  {label}: p50 {:.1} us, p95 {:.1} us", at(50), at(95));
}

/// CPU time this thread has consumed. Linux only.
#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> Option<u64> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid `timespec` for the duration of the call.
    let status = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
    (status == 0).then(|| time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> Option<u64> {
    None
}
