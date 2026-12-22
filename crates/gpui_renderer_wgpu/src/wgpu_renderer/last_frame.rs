use gpui::{
    AtlasChanges, Bounds, DamageRegion, DevicePixels, FrameDamage, FrameTarget, Scene, Size, point,
    size,
};

/// The last frame of a window that is drawn on the processor, where every pixel takes time.
///
/// The textures of a surface lose their content once they are shown. So a frame that differs
/// little from the last one is drawn into a copy of the last one, and copied to the surface.
#[derive(Default)]
pub(super) struct LastFrame {
    frames: usize,
    damage: FrameDamage,
    copy: Option<FrameCopy>,
}

/// The resident memory of the process and its peak, in kilobytes.
fn resident() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let read = |name: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.trim().trim_end_matches(" kB").parse().ok())
            .unwrap_or(0)
    };
    (read("VmRSS:"), read("VmHWM:"))
}

struct FrameCopy {
    view: wgpu::TextureView,
    /// Whether the texture holds the last frame, and not an older one.
    is_current: bool,
}

/// What to draw into the copy of the last frame to turn it into the next one.
pub(super) struct CopyUpdate {
    pub(super) view: wgpu::TextureView,
    /// The part to draw, unless it is everything.
    pub(super) damage: Option<Bounds<DevicePixels>>,
}

impl LastFrame {
    /// Makes the next frame redraw everything, because what the last one shows is unknown.
    pub(super) fn forget(&mut self) {
        self.damage.reset();
        self.copy = None;
    }

    /// Records `scene` as the next frame. Returns `None` when it is best drawn right into the
    /// surface, because most of the window changes.
    pub(super) fn update(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        scene: &Scene,
        atlas: &AtlasChanges,
        size: Size<DevicePixels>,
    ) -> Option<CopyUpdate> {
        let (rss, peak) = resident();
        eprintln!(
            "TRACE frame {}x{} primitives={} customs={} groups={} rss={rss} peak={peak} tiles={}",
            size.width.0,
            size.height.0,
            scene.len(),
            scene.customs.len(),
            scene.composite_groups().len(),
            match atlas {
                AtlasChanges::Tiles(tiles) => tiles.len() as i64,
                AtlasChanges::Everything => -1,
            },
        );
        self.frames += 1;
        if self.frames == 150
            && let Some(report) = device.generate_allocator_report()
        {
            let mut by_name = std::collections::BTreeMap::<String, (usize, u64)>::new();
            for allocation in &report.allocations {
                let entry = by_name.entry(allocation.name.clone()).or_default();
                entry.0 += 1;
                entry.1 += allocation.size;
            }
            for (name, (count, bytes)) in by_name {
                eprintln!("TRACE texture {count} {bytes} {name}");
            }
            eprintln!(
                "TRACE allocated {} reserved {}",
                report.total_allocated_bytes, report.total_reserved_bytes
            );
        }
        // `FrameDamage` can't tell what these change.
        if !scene.customs.is_empty() || !scene.composite_groups().is_empty() {
            eprintln!("TRACE skipped");
            self.damage.reset();
            return self.skip_copy();
        }
        let (width, height) = (size.width.0 as u32, size.height.0 as u32);
        let started = std::time::Instant::now();
        let changed = self.damage.advance(
            scene,
            atlas,
            FrameTarget {
                width,
                height,
                clear_color: [0.0; 4],
            },
            1,
        );
        let took = started.elapsed().as_nanos();
        let regions = changed
            .regions()
            .iter()
            .map(|r| format!("{},{},{},{}", r.left, r.top, r.right, r.bottom))
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!("TRACE changed {took} {regions}");
        let changed = changed.bounds;
        if covers_most(changed, size) {
            return self.skip_copy();
        }

        let copy = match self.copy.take() {
            Some(copy) if copy.fits(width, height) => copy,
            _ => FrameCopy::new(device, format, width, height),
        };
        let update = CopyUpdate {
            view: copy.view.clone(),
            damage: copy.is_current.then(|| damage_bounds(changed)),
        };
        self.copy = Some(FrameCopy {
            is_current: true,
            ..copy
        });
        Some(update)
    }

    /// Leaves the copy as it is, because the next frame goes right into the surface.
    fn skip_copy(&mut self) -> Option<CopyUpdate> {
        if let Some(copy) = &mut self.copy {
            copy.is_current = false;
        }
        None
    }
}

impl FrameCopy {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("last_frame"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            is_current: false,
        }
    }

    fn fits(&self, width: u32, height: u32) -> bool {
        let texture = self.view.texture();
        texture.width() == width && texture.height() == height
    }
}

fn damage_bounds(region: DamageRegion) -> Bounds<DevicePixels> {
    // The renderer takes empty bounds for the whole frame, so draw a pixel instead of nothing.
    let region = if region.is_empty() {
        DamageRegion {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        }
    } else {
        region
    };
    Bounds {
        origin: point(DevicePixels(region.left), DevicePixels(region.top)),
        size: size(
            DevicePixels(region.right - region.left),
            DevicePixels(region.bottom - region.top),
        ),
    }
}

/// Whether `region` is over three quarters of the window. Copying the frame then likely takes
/// longer than drawing the rest of it.
fn covers_most(region: DamageRegion, size: Size<DevicePixels>) -> bool {
    if region.is_empty() {
        return false;
    }
    let area = |width: i32, height: i32| i64::from(width) * i64::from(height);
    let changed = area(region.right - region.left, region.bottom - region.top);
    changed * 4 > area(size.width.0, size.height.0) * 3
}
