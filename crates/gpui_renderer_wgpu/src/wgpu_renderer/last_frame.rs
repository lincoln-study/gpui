use gpui::{
    AtlasChanges, Bounds, DamageRegion, DevicePixels, FrameDamage, FrameTarget, Scene, Size, point,
    size,
};

/// The most memory a window may take for the copy of its last frame, in bytes.
const MAX_COPY_SIZE: u64 = 10 * 1024 * 1024;

/// How many calm frames in a row it takes to start using the copy. The first one that goes into
/// it is drawn from scratch and copied, which only pays off if more of them follow.
const MIN_CALM_FRAMES: usize = 3;

/// After so many busy frames in a row, only some of them are compared with the one before.
const MAX_COMPARED_BUSY_FRAMES: usize = 16;

/// The last frame of a window that is drawn on the processor, where every pixel takes time.
///
/// The textures of a surface lose their content once they are shown. So a frame that differs
/// little from the last one is drawn into a copy of the last one, and copied to the surface.
#[derive(Default)]
pub(super) struct LastFrame {
    damage: FrameDamage,
    copy: Option<FrameCopy>,
    /// How many frames up to the last one changed little.
    calm_frames: usize,
    /// How many frames up to the last one changed a lot.
    busy_frames: usize,
    /// Whether calm frames came at least [`MIN_CALM_FRAMES`] in a row the last time.
    stays_calm: bool,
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
    /// Returns `None` if the frames of the surface can't be copied to, or a GPU draws them.
    pub(super) fn for_surface(config: &wgpu::SurfaceConfiguration) -> Option<Self> {
        config
            .usage
            .contains(wgpu::TextureUsages::COPY_DST)
            .then(Self::default)
    }

    /// Makes the next frame redraw everything, because what the last one shows is unknown.
    pub(super) fn forget(&mut self) {
        self.damage.reset();
        self.copy = None;
    }

    /// Records `scene` as the next frame. Returns `None` if it is best drawn right into the
    /// surface, and not into the copy.
    pub(super) fn update(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        scene: &Scene,
        atlas: &AtlasChanges,
        size: Size<DevicePixels>,
    ) -> Option<CopyUpdate> {
        let (width, height) = (size.width.0 as u32, size.height.0 as u32);
        let pixel_size = u64::from(format.block_copy_size(None).unwrap_or(4));
        if u64::from(width) * u64::from(height) * pixel_size > MAX_COPY_SIZE {
            self.forget();
            return None;
        }
        // `FrameDamage` can't tell what these change.
        if !scene.customs.is_empty() || !scene.composite_groups().is_empty() {
            self.damage.reset();
            return self.skip_copy();
        }
        // Comparing takes time too, so while everything keeps changing, do it for two of eight
        // frames. The first of them has nothing to be compared with.
        if self.busy_frames >= MAX_COMPARED_BUSY_FRAMES && self.busy_frames % 8 > 1 {
            self.busy_frames += 1;
            self.damage.reset();
            return self.skip_copy();
        }
        let target = FrameTarget {
            width,
            height,
            clear_color: [0.0; 4],
        };
        let changed = self.damage.advance(scene, atlas, target, 1).bounds;
        if !self.goes_into_copy(is_calm(changed, size)) {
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

    /// Counts the next frame, and returns whether it is worth drawing into the copy.
    fn goes_into_copy(&mut self, is_calm: bool) -> bool {
        if is_calm {
            self.busy_frames = 0;
            self.calm_frames += 1;
            return self.stays_calm || self.calm_frames >= MIN_CALM_FRAMES;
        }
        if self.calm_frames > 0 {
            self.stays_calm = self.calm_frames >= MIN_CALM_FRAMES;
        }
        self.calm_frames = 0;
        self.busy_frames += 1;
        false
    }

    /// Leaves the copy as it is, because the next frame goes right into the surface.
    fn skip_copy(&mut self) -> Option<CopyUpdate> {
        if let Some(copy) = &mut self.copy {
            copy.is_current = false;
        }
        None
    }

    /// Whether the last frame went into the copy.
    #[cfg(test)]
    pub(super) fn is_copied(&self) -> bool {
        self.copy.as_ref().is_some_and(|copy| copy.is_current)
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

/// Whether so little changed that drawing it and copying the whole frame is faster than drawing
/// the whole frame.
fn is_calm(changed: DamageRegion, size: Size<DevicePixels>) -> bool {
    changed.is_empty() || changed.area() * 2 <= i64::from(size.width.0) * i64::from(size.height.0)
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
