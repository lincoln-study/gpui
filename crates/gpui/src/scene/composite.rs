use super::{Primitive, Scene};
#[cfg(any(test, feature = "test-support"))]
use crate::{Background, Hsla, Rgba, point, size};
use crate::{Bounds, ContentMask, ScaledPixels};

/// Which compositing path produced a frame or a set of counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompositePath {
    /// Draw every nested group into a viewport-sized scratch target.
    #[default]
    Reference,
    /// Size scratch targets to conservative visible bounds and skip hidden groups.
    Optimized,
}

/// Work a nested-group compositor would do for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompositeCounters {
    /// Pixels written to offscreen scratch targets.
    pub offscreen_pixels: u64,
    /// Render passes, including the window pass.
    pub passes: u32,
    /// Peak scratch storage in bytes, assuming BGRA8 targets.
    pub scratch_bytes: u64,
}

/// CPU image produced by the nested-group compositor.
#[cfg(any(test, feature = "test-support"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositeImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Straight-alpha BGRA pixels, row-major.
    pub bgra: Vec<u8>,
    /// Counters for the path that drew this image.
    pub counters: CompositeCounters,
}

#[derive(Clone, Debug)]
pub(super) struct OpenCompositeGroup {
    pub(super) index: usize,
    pub(super) clip: Option<Bounds<ScaledPixels>>,
    pub(super) opacity: f32,
    pub(super) content_bounds: Bounds<ScaledPixels>,
}

#[derive(Clone, Debug)]
pub(super) struct CompositeState {
    pub(super) recording: bool,
    pub(super) path: CompositePath,
    pub(super) viewport: Option<Bounds<ScaledPixels>>,
    pub(super) root_opacity: f32,
    pub(super) open_groups: Vec<OpenCompositeGroup>,
    pub(super) groups: Vec<CompositeGroup>,
    pub(super) counters: CompositeCounters,
}

impl Default for OpenCompositeGroup {
    fn default() -> Self {
        Self {
            index: 0,
            clip: None,
            opacity: 1.0,
            content_bounds: Bounds::default(),
        }
    }
}

impl Default for CompositeState {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositeState {
    pub(super) fn new() -> Self {
        Self {
            recording: false,
            path: CompositePath::Optimized,
            viewport: None,
            root_opacity: 1.0,
            open_groups: Vec::new(),
            groups: Vec::new(),
            counters: CompositeCounters::default(),
        }
    }

    pub(super) fn reset_frame(&mut self) {
        let path = self.path;
        let recording = self.recording;
        *self = Self::new();
        self.path = path;
        self.recording = recording;
    }

    pub(super) fn current_clip(&self) -> Option<Bounds<ScaledPixels>> {
        self.open_groups
            .last()
            .and_then(|group| group.clip)
            .or(self.viewport)
    }

    pub(super) fn conservative_visible_clip(&self) -> Option<Bounds<ScaledPixels>> {
        match (self.current_clip(), self.viewport) {
            (Some(clip), Some(viewport)) => Some(clip.intersect(&viewport)),
            (clip, viewport) => clip.or(viewport),
        }
    }

    pub(super) fn current_opacity(&self) -> f32 {
        self.open_groups
            .last()
            .map(|group| group.opacity)
            .unwrap_or(self.root_opacity)
    }

    pub(super) fn current_group_is_hidden(&self) -> bool {
        self.path == CompositePath::Optimized
            && (self.current_opacity() <= 0.0
                || self
                    .conservative_visible_clip()
                    .is_some_and(|clip| clip.is_empty()))
    }

    pub(super) fn push_group(&mut self) {
        let parent = self.open_groups.last();
        let clip = parent.and_then(|group| group.clip).or(self.viewport);
        let opacity = parent
            .map(|group| group.opacity)
            .unwrap_or(self.root_opacity);
        let index = self.groups.len();
        self.groups.push(CompositeGroup {
            clip,
            opacity,
            content_bounds: Bounds::default(),
            visible_bounds: Bounds::default(),
            hidden: false,
            depth: (self.open_groups.len() as u32) + 1,
            parent: parent.map(|group| group.index),
        });
        self.open_groups.push(OpenCompositeGroup {
            index,
            clip,
            opacity,
            content_bounds: Bounds::default(),
        });
    }

    pub(super) fn pop_group(&mut self) {
        let Some(group) = self.open_groups.pop() else {
            return;
        };
        if let Some(parent) = self.open_groups.last_mut() {
            parent.content_bounds = join_bounds(parent.content_bounds, group.content_bounds);
            if let Some(parent_group) = self.groups.get_mut(parent.index) {
                parent_group.content_bounds = parent.content_bounds;
            }
        }
        if let Some(finished) = self.groups.get_mut(group.index) {
            finished.clip = group.clip;
            finished.opacity = group.opacity;
            finished.content_bounds = group.content_bounds;
        }
    }

    pub(super) fn intersect_open_clip(&mut self, clip: Bounds<ScaledPixels>) {
        if let Some(group) = self.open_groups.last_mut() {
            group.clip = Some(match group.clip {
                Some(current) => current.intersect(&clip),
                None => clip,
            });
            if let Some(finished) = self.groups.get_mut(group.index) {
                finished.clip = group.clip;
            }
        }
    }

    pub(super) fn multiply_open_opacity(&mut self, opacity: f32) {
        if let Some(group) = self.open_groups.last_mut() {
            group.opacity *= opacity;
            if let Some(finished) = self.groups.get_mut(group.index) {
                finished.opacity = group.opacity;
            }
        } else {
            self.root_opacity *= opacity;
        }
    }

    pub(super) fn replace_open_opacity(&mut self, opacity: f32) {
        if let Some(group) = self.open_groups.last_mut() {
            group.opacity = opacity;
            if let Some(finished) = self.groups.get_mut(group.index) {
                finished.opacity = group.opacity;
            }
        } else {
            self.root_opacity = opacity;
        }
    }

    pub(super) fn record_content(&mut self, bounds: Bounds<ScaledPixels>) {
        if let Some(group) = self.open_groups.last_mut() {
            group.content_bounds = join_bounds(group.content_bounds, bounds);
            if let Some(finished) = self.groups.get_mut(group.index) {
                finished.content_bounds = group.content_bounds;
            }
        }
    }
}

/// A finished nested clip or opacity group.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositeGroup {
    /// Clip after intersecting every parent clip.
    pub clip: Option<Bounds<ScaledPixels>>,
    /// Product of this group's opacity and its parents'.
    pub opacity: f32,
    /// Union of the group's clipped content.
    pub content_bounds: Bounds<ScaledPixels>,
    /// Conservative visible bounds of that content.
    pub visible_bounds: Bounds<ScaledPixels>,
    /// Whether the group can be skipped entirely.
    pub hidden: bool,
    /// Nesting depth, starting at 1 for a root layer.
    pub depth: u32,
    /// Index of the parent group, if this group is nested.
    pub parent: Option<usize>,
}

fn join_bounds(left: Bounds<ScaledPixels>, right: Bounds<ScaledPixels>) -> Bounds<ScaledPixels> {
    if left.is_empty() {
        right
    } else if right.is_empty() {
        left
    } else {
        left.join(&right)
    }
}

fn pixel_area(bounds: Bounds<ScaledPixels>) -> u64 {
    if bounds.is_empty() {
        return 0;
    }
    let width = bounds.size.width.0.ceil().max(0.0) as u64;
    let height = bounds.size.height.0.ceil().max(0.0) as u64;
    width.saturating_mul(height)
}

fn scratch_bytes_for(bounds: Bounds<ScaledPixels>) -> u64 {
    pixel_area(bounds).saturating_mul(4)
}

#[cfg(any(test, feature = "test-support"))]
fn viewport_bounds(width: u32, height: u32) -> Bounds<ScaledPixels> {
    Bounds {
        origin: point(ScaledPixels(0.), ScaledPixels(0.)),
        size: size(ScaledPixels(width as f32), ScaledPixels(height as f32)),
    }
}

impl Scene {
    /// Records nested clip and opacity groups while the scene is built.
    ///
    /// Recording is off by default, so a normal frame inserts and culls primitives the same way
    /// it did before nested groups were tracked. Tests and later renderer work turn it on.
    pub fn set_composite_recording(&mut self, recording: bool) {
        self.composite.recording = recording;
    }

    /// Whether nested clip and opacity groups are recorded while the scene is built.
    pub fn composite_recording(&self) -> bool {
        self.composite.recording
    }

    /// Selects whether later inserts and [`Self::finish`] use conservative nested bounds.
    pub fn set_composite_path(&mut self, path: CompositePath) {
        self.composite.path = path;
    }

    /// The compositing path used by inserts and [`Self::finish`].
    pub fn composite_path(&self) -> CompositePath {
        self.composite.path
    }

    /// Sets the window rectangle used as the root clip.
    pub fn set_viewport(&mut self, bounds: Bounds<ScaledPixels>) {
        self.composite.viewport = Some(bounds);
    }

    /// Intersects the open layer's clip with `clip`. Nested clips become the intersection of
    /// their parents.
    pub fn set_open_layer_clip(&mut self, clip: ContentMask<ScaledPixels>) {
        self.composite.intersect_open_clip(clip.bounds);
    }

    /// Multiplies the open layer's opacity by `opacity`.
    pub fn set_open_layer_opacity(&mut self, opacity: f32) {
        self.composite.multiply_open_opacity(opacity);
    }

    pub(crate) fn replace_open_layer_opacity(&mut self, opacity: f32) {
        self.composite.replace_open_opacity(opacity);
    }

    /// Nested clip and opacity groups recorded while the scene was built.
    pub fn composite_groups(&self) -> &[CompositeGroup] {
        &self.composite.groups
    }

    /// Counters collected by the last [`Self::finish`].
    pub fn composite_counters(&self) -> CompositeCounters {
        self.composite.counters
    }

    /// Counters for `path` from the groups recorded by the last [`Self::finish`].
    pub fn composite_counters_for(
        &self,
        path: CompositePath,
        viewport: Bounds<ScaledPixels>,
    ) -> CompositeCounters {
        count_groups(&self.composite.groups, path, viewport)
    }

    pub(super) fn recorded_primitive_is_visible(&self, primitive: &Primitive) -> bool {
        if self.composite.current_group_is_hidden() {
            return false;
        }
        let mut mask = primitive.content_mask().bounds;
        let clip = if self.composite.path == CompositePath::Optimized {
            self.composite.conservative_visible_clip()
        } else {
            self.composite.current_clip()
        };
        if let Some(clip) = clip {
            mask = mask.intersect(&clip);
        }
        !primitive
            .transformation()
            .transform_bounds(*primitive.bounds())
            .intersect(&mask)
            .is_empty()
    }

    pub(super) fn apply_nested_clip(&self, primitive: &mut Primitive) -> bool {
        if self.composite.current_group_is_hidden() {
            return false;
        }
        if let Some(clip) = self.composite.current_clip() {
            let mask = primitive.content_mask_mut();
            mask.bounds = mask.bounds.intersect(&clip);
        }
        !primitive.clipped_bounds().is_empty()
    }

    pub(super) fn record_composite_content(&mut self, bounds: Bounds<ScaledPixels>) {
        self.composite.record_content(bounds);
    }

    pub(super) fn finish_composite(&mut self) {
        let viewport = self.composite.viewport.unwrap_or_else(|| {
            let mut bounds = Bounds::default();
            for group in &self.composite.groups {
                bounds = join_bounds(bounds, group.content_bounds);
                if let Some(clip) = group.clip {
                    bounds = join_bounds(bounds, clip);
                }
            }
            bounds
        });
        for index in 0..self.composite.groups.len() {
            let mut visible = self.composite.groups[index].content_bounds;
            if let Some(clip) = self.composite.groups[index].clip {
                visible = visible.intersect(&clip);
            }
            visible = visible.intersect(&viewport);
            let mut parent_hidden = false;
            if let Some(parent) = self.composite.groups[index].parent {
                visible = visible.intersect(&self.composite.groups[parent].visible_bounds);
                parent_hidden = self.composite.groups[parent].hidden;
            }
            let group = &mut self.composite.groups[index];
            group.visible_bounds = visible;
            group.hidden = visible.is_empty() || group.opacity <= 0.0 || parent_hidden;
        }
        self.composite.counters =
            count_groups(&self.composite.groups, self.composite.path, viewport);
    }

    /// Rasterizes solid quads with premultiplied source-over blending.
    ///
    /// Nested group clips are applied when primitives are inserted on both paths, so
    /// [`CompositePath::Reference`] still draws with those masks. The reference path does
    /// not skip hidden groups and charges a viewport-sized scratch target for every group.
    /// [`CompositePath::Optimized`] skips hidden groups and sizes scratch to visible bounds.
    /// Other primitive kinds are ignored; the tests that need pixel checks build quad scenes.
    #[cfg(any(test, feature = "test-support"))]
    pub fn composite_quads(&self, width: u32, height: u32) -> CompositeImage {
        let viewport = viewport_bounds(width, height);
        let counters = self.composite_counters_for(self.composite.path, viewport);
        let mut bgra = vec![0; (width as usize) * (height as usize) * 4];
        for quad in &self.quads {
            let Some(color) = solid_rgba(quad.background) else {
                continue;
            };
            if color.a <= 0.0 {
                continue;
            }
            let mut clip = quad.content_mask.bounds.intersect(&quad.bounds);
            if self.composite.path == CompositePath::Optimized {
                clip = clip.intersect(&viewport);
            }
            fill_rect(&mut bgra, width, height, clip, color);
        }
        CompositeImage {
            width,
            height,
            bgra,
            counters,
        }
    }
}

fn count_groups(
    groups: &[CompositeGroup],
    path: CompositePath,
    viewport: Bounds<ScaledPixels>,
) -> CompositeCounters {
    let mut counters = CompositeCounters {
        offscreen_pixels: 0,
        passes: 1,
        scratch_bytes: 0,
    };
    let viewport_pixels = pixel_area(viewport);
    let viewport_bytes = scratch_bytes_for(viewport);
    for group in groups {
        let hidden = match path {
            CompositePath::Reference => false,
            CompositePath::Optimized => group.hidden,
        };
        if hidden {
            continue;
        }
        let scratch = match path {
            CompositePath::Reference => viewport,
            CompositePath::Optimized => group.visible_bounds,
        };
        let pixels = match path {
            CompositePath::Reference => viewport_pixels,
            CompositePath::Optimized => pixel_area(scratch),
        };
        if pixels == 0 {
            continue;
        }
        counters.passes = counters.passes.saturating_add(1);
        counters.offscreen_pixels = counters.offscreen_pixels.saturating_add(pixels);
        let bytes = match path {
            CompositePath::Reference => viewport_bytes,
            CompositePath::Optimized => scratch_bytes_for(scratch),
        };
        let mut live = bytes;
        let mut parent = group.parent;
        while let Some(index) = parent {
            let ancestor = &groups[index];
            live = live.saturating_add(match path {
                CompositePath::Reference => viewport_bytes,
                CompositePath::Optimized => scratch_bytes_for(ancestor.visible_bounds),
            });
            parent = ancestor.parent;
        }
        counters.scratch_bytes = counters.scratch_bytes.max(live);
    }
    counters
}

#[cfg(any(test, feature = "test-support"))]
fn solid_rgba(background: Background) -> Option<Rgba> {
    background.as_solid().map(Hsla::to_rgb)
}

#[cfg(any(test, feature = "test-support"))]
fn fill_rect(bgra: &mut [u8], width: u32, height: u32, bounds: Bounds<ScaledPixels>, color: Rgba) {
    if bounds.is_empty() || width == 0 || height == 0 {
        return;
    }
    let x0 = bounds.origin.x.0.floor().max(0.0) as u32;
    let y0 = bounds.origin.y.0.floor().max(0.0) as u32;
    let x1 = bounds.bottom_right().x.0.ceil().min(width as f32).max(0.0) as u32;
    let y1 = bounds.bottom_right().y.0.ceil().min(height as f32).max(0.0) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let index = ((y as usize) * (width as usize) + (x as usize)) * 4;
            blend_premultiplied(&mut bgra[index..index + 4], color);
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
fn blend_premultiplied(dst: &mut [u8], src: Rgba) {
    let src_a = src.a.clamp(0.0, 1.0);
    let dst_a = dst[3] as f32 / 255.0;
    let dst_b = dst[0] as f32 / 255.0;
    let dst_g = dst[1] as f32 / 255.0;
    let dst_r = dst[2] as f32 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    let out_r = src.r * src_a + dst_r * (1.0 - src_a);
    let out_g = src.g * src_a + dst_g * (1.0 - src_a);
    let out_b = src.b * src_a + dst_b * (1.0 - src_a);
    dst[0] = (out_b * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[1] = (out_g * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[2] = (out_r * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Maximum per-channel difference between two compositor images.
#[cfg(any(test, feature = "test-support"))]
pub fn max_channel_delta(left: &CompositeImage, right: &CompositeImage) -> u8 {
    if left.width != right.width
        || left.height != right.height
        || left.bgra.len() != right.bgra.len()
    {
        return u8::MAX;
    }
    left.bgra
        .iter()
        .zip(&right.bgra)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{BorderStyle, ContentMask, Quad};
    use crate::{Edges, Hsla, ScaledPixels, Scene, point};

    fn viewport() -> Bounds<ScaledPixels> {
        viewport_bounds(64, 48)
    }

    fn mask(x: f32, y: f32, w: f32, h: f32) -> ContentMask<ScaledPixels> {
        ContentMask {
            bounds: Bounds {
                origin: point(ScaledPixels(x), ScaledPixels(y)),
                size: size(ScaledPixels(w), ScaledPixels(h)),
            },
        }
    }

    fn quad(x: f32, y: f32, w: f32, h: f32, color: Hsla, clip: ContentMask<ScaledPixels>) -> Quad {
        Quad {
            bounds: Bounds {
                origin: point(ScaledPixels(x), ScaledPixels(y)),
                size: size(ScaledPixels(w), ScaledPixels(h)),
            },
            content_mask: clip,
            background: color.into(),
            border_style: BorderStyle::Solid,
            corner_curve: Default::default(),
            border_color: Hsla::default(),
            corner_radii: Default::default(),
            border_widths: Edges::default(),
            order: 0,
        }
    }

    fn nested_clip_scene(path: CompositePath) -> Scene {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(path);
        scene.set_viewport(viewport());
        scene.insert_primitive(quad(
            0.,
            0.,
            64.,
            48.,
            Hsla {
                h: 0.6,
                s: 0.2,
                l: 0.2,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.push_layer();
        scene.set_open_layer_clip(mask(8., 8., 32., 24.));
        scene.set_open_layer_opacity(0.5);
        scene.push_layer();
        scene.set_open_layer_clip(mask(20., 4., 32., 24.));
        scene.set_open_layer_opacity(0.5);
        scene.insert_primitive(quad(
            0.,
            0.,
            64.,
            48.,
            Hsla {
                h: 0.0,
                s: 0.8,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.pop_layer();
        scene.pop_layer();
        scene.finish();
        scene
    }

    #[test]
    fn nested_clip_is_the_intersection_of_parents() {
        let scene = nested_clip_scene(CompositePath::Optimized);
        assert_eq!(scene.quads.len(), 2);
        let clip = scene.quads[1].content_mask.bounds;
        assert_eq!(clip.origin.x.0, 20.0);
        assert_eq!(clip.origin.y.0, 8.0);
        assert_eq!(clip.size.width.0, 20.0);
        assert_eq!(clip.size.height.0, 20.0);
        let groups = scene.composite_groups();
        assert_eq!(groups.len(), 2);
        let inner = groups.iter().max_by_key(|group| group.depth).unwrap();
        let clip = inner.clip.unwrap();
        assert_eq!(clip.origin.x.0, 20.0);
        assert_eq!(clip.origin.y.0, 8.0);
        assert_eq!(clip.size.width.0, 20.0);
        assert_eq!(clip.size.height.0, 20.0);
    }

    #[test]
    fn fully_hidden_groups_are_skipped_without_changing_draw_order() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport());
        scene.insert_primitive(quad(
            0.,
            0.,
            8.,
            8.,
            Hsla {
                h: 0.3,
                s: 0.5,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.push_layer();
        scene.set_open_layer_clip(mask(80., 80., 10., 10.));
        scene.insert_primitive(quad(
            80.,
            80.,
            10.,
            10.,
            Hsla {
                h: 0.1,
                s: 0.5,
                l: 0.5,
                a: 0.4,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.pop_layer();
        scene.insert_primitive(quad(
            4.,
            4.,
            8.,
            8.,
            Hsla {
                h: 0.7,
                s: 0.5,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.finish();

        let mut reference = Scene::default();
        reference.set_composite_recording(true);
        reference.set_composite_path(CompositePath::Optimized);
        reference.set_viewport(viewport());
        reference.insert_primitive(quad(
            0.,
            0.,
            8.,
            8.,
            Hsla {
                h: 0.3,
                s: 0.5,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        reference.insert_primitive(quad(
            4.,
            4.,
            8.,
            8.,
            Hsla {
                h: 0.7,
                s: 0.5,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        reference.finish();

        assert_eq!(scene.quads.len(), 2);
        assert_eq!(scene.quads[0].bounds.origin.x.0, 0.0);
        assert_eq!(scene.quads[1].bounds.origin.x.0, 4.0);
        assert_eq!(
            scene
                .quads
                .iter()
                .map(|quad| quad.order)
                .collect::<Vec<_>>(),
            reference
                .quads
                .iter()
                .map(|quad| quad.order)
                .collect::<Vec<_>>()
        );
        assert_eq!(scene.culled_primitives(), 1);
        assert!(scene.composite_groups()[0].hidden);
    }

    #[test]
    fn reference_and_optimized_quads_match_within_one_channel_step() {
        let reference = nested_clip_scene(CompositePath::Reference);
        let optimized = nested_clip_scene(CompositePath::Optimized);
        let reference_image = reference.composite_quads(64, 48);
        let optimized_image = optimized.composite_quads(64, 48);
        assert!(max_channel_delta(&reference_image, &optimized_image) <= 1);

        // Overlapping translucent quads keep painter order and premultiplied blending.
        let mut overlap_reference = Scene::default();
        overlap_reference.set_composite_recording(true);
        overlap_reference.set_composite_path(CompositePath::Reference);
        overlap_reference.set_viewport(viewport());
        overlap_reference.push_layer();
        overlap_reference.set_open_layer_opacity(0.5);
        overlap_reference.insert_primitive(quad(
            4.,
            4.,
            20.,
            20.,
            Hsla {
                h: 0.0,
                s: 1.0,
                l: 0.5,
                a: 0.5,
            },
            mask(0., 0., 64., 48.),
        ));
        overlap_reference.insert_primitive(quad(
            12.,
            12.,
            20.,
            20.,
            Hsla {
                h: 0.6,
                s: 1.0,
                l: 0.5,
                a: 0.5,
            },
            mask(0., 0., 64., 48.),
        ));
        overlap_reference.pop_layer();
        overlap_reference.finish();

        let mut overlap_optimized = Scene::default();
        overlap_optimized.set_composite_recording(true);
        overlap_optimized.set_composite_path(CompositePath::Optimized);
        overlap_optimized.set_viewport(viewport());
        overlap_optimized.push_layer();
        overlap_optimized.set_open_layer_opacity(0.5);
        overlap_optimized.insert_primitive(quad(
            4.,
            4.,
            20.,
            20.,
            Hsla {
                h: 0.0,
                s: 1.0,
                l: 0.5,
                a: 0.5,
            },
            mask(0., 0., 64., 48.),
        ));
        overlap_optimized.insert_primitive(quad(
            12.,
            12.,
            20.,
            20.,
            Hsla {
                h: 0.6,
                s: 1.0,
                l: 0.5,
                a: 0.5,
            },
            mask(0., 0., 64., 48.),
        ));
        overlap_optimized.pop_layer();
        overlap_optimized.finish();

        let left = overlap_reference.composite_quads(64, 48);
        let right = overlap_optimized.composite_quads(64, 48);
        assert!(max_channel_delta(&left, &right) <= 1);
        // The overlap pixel is neither quad alone.
        let overlap = ((16 * 64 + 16) * 4) as usize;
        assert_ne!(&left.bgra[overlap..overlap + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn reference_path_counts_viewport_scratch_for_every_group() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Reference);
        scene.set_viewport(viewport_bounds(1920, 1080));
        for i in 0..100 {
            let x = 120. + ((i % 10) as f32) * 140.;
            let y = 100. + ((i / 10) as f32) * 78.;
            scene.push_layer();
            scene.set_open_layer_clip(mask(x, y, 200., 140.));
            scene.set_open_layer_opacity(0.45);
            scene.insert_primitive(quad(
                x,
                y,
                200.,
                140.,
                Hsla {
                    h: 0.1,
                    s: 0.4,
                    l: 0.5,
                    a: 0.45,
                },
                mask(0., 0., 1920., 1080.),
            ));
            scene.pop_layer();
        }
        scene.finish();

        let counters = scene.composite_counters();
        assert_eq!(counters.passes, 101);
        assert_eq!(counters.offscreen_pixels, 100 * 1920 * 1080);
        assert_eq!(counters.scratch_bytes, 1920 * 1080 * 4);
        assert_eq!(scene.quads.len(), 100);
    }

    #[test]
    fn optimized_path_bounds_scratch_to_visible_groups() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport_bounds(1920, 1080));
        for i in 0..100 {
            let x = 120. + ((i % 10) as f32) * 140.;
            let y = 100. + ((i / 10) as f32) * 78.;
            scene.push_layer();
            scene.set_open_layer_clip(mask(x, y, 200., 140.));
            scene.set_open_layer_opacity(0.45);
            scene.insert_primitive(quad(
                x,
                y,
                200.,
                140.,
                Hsla {
                    h: 0.1,
                    s: 0.4,
                    l: 0.5,
                    a: 0.45,
                },
                mask(0., 0., 1920., 1080.),
            ));
            scene.pop_layer();
        }
        scene.finish();

        let optimized = scene.composite_counters();
        let reference =
            scene.composite_counters_for(CompositePath::Reference, viewport_bounds(1920, 1080));
        assert_eq!(reference.offscreen_pixels, 100 * 1920 * 1080);
        assert!(optimized.offscreen_pixels * 10 <= reference.offscreen_pixels * 7);
        assert!(optimized.scratch_bytes < reference.scratch_bytes);
        assert_eq!(optimized.passes, 101);
        assert_eq!(scene.quads.len(), 100);
        for group in scene.composite_groups() {
            assert!(!group.hidden);
            assert!(group.visible_bounds.size.width.0 <= 200.0);
            assert!(group.visible_bounds.size.height.0 <= 140.0);
        }
    }

    #[test]
    fn nested_composite_groups_intersect_parent_clips() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport());
        scene.push_composite_group();
        scene.set_open_layer_clip(mask(8., 8., 32., 24.));
        scene.push_composite_group();
        scene.set_open_layer_clip(mask(20., 4., 32., 24.));
        scene.insert_primitive(quad(
            0.,
            0.,
            64.,
            48.,
            Hsla {
                h: 0.0,
                s: 0.8,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.pop_composite_group();
        scene.pop_composite_group();
        scene.finish();

        assert_eq!(scene.quads.len(), 1);
        let clip = scene.quads[0].content_mask.bounds;
        assert_eq!(clip.origin.x.0, 20.0);
        assert_eq!(clip.origin.y.0, 8.0);
        assert_eq!(clip.size.width.0, 20.0);
        assert_eq!(clip.size.height.0, 20.0);
        assert_eq!(scene.composite_groups().len(), 2);
    }

    #[test]
    fn zero_opacity_groups_are_hidden() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport());
        scene.push_layer();
        scene.set_open_layer_opacity(0.0);
        scene.insert_primitive(quad(
            4.,
            4.,
            8.,
            8.,
            Hsla {
                h: 0.0,
                s: 1.0,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.pop_layer();
        scene.finish();
        assert!(scene.quads.is_empty());
        assert_eq!(scene.culled_primitives(), 1);
        assert!(scene.composite_groups()[0].hidden);
    }

    #[test]
    fn recording_is_off_by_default() {
        let mut scene = Scene::default();
        scene.set_viewport(viewport());
        scene.push_layer();
        scene.set_open_layer_clip(mask(80., 80., 10., 10.));
        scene.insert_primitive(quad(
            0.,
            0.,
            8.,
            8.,
            Hsla {
                h: 0.3,
                s: 0.5,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.pop_layer();
        scene.finish();

        assert!(!scene.composite_recording());
        assert!(scene.composite_groups().is_empty());
        assert_eq!(scene.quads.len(), 1);
        assert_eq!(scene.culled_primitives(), 0);
    }

    fn quad_orders(scene: &Scene) -> Vec<u32> {
        scene.quads.iter().map(|quad| quad.order).collect()
    }

    fn insert_visible_quad(scene: &mut Scene, x: f32, y: f32) {
        scene.insert_primitive(quad(
            x,
            y,
            12.,
            12.,
            Hsla {
                h: 0.2,
                s: 0.6,
                l: 0.5,
                a: 0.7,
            },
            mask(0., 0., 64., 48.),
        ));
    }

    #[test]
    fn conservative_visible_bounds_intersect_parent_clips_and_viewport() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.push_composite_group();
        scene.set_open_layer_clip(mask(0., 0., 80., 80.));
        scene.push_composite_group();
        scene.set_open_layer_clip(mask(16., 8., 40., 40.));
        scene.insert_primitive(quad(
            0.,
            0.,
            80.,
            80.,
            Hsla {
                h: 0.0,
                s: 0.8,
                l: 0.5,
                a: 1.0,
            },
            mask(0., 0., 80., 80.),
        ));
        scene.pop_composite_group();
        scene.pop_composite_group();
        scene.set_viewport(viewport());
        scene.finish();

        let groups = scene.composite_groups();
        assert_eq!(groups.len(), 2);
        let outer = &groups[0];
        let inner = groups.iter().max_by_key(|group| group.depth).unwrap();
        assert!(!outer.hidden);
        assert!(!inner.hidden);
        assert_eq!(inner.visible_bounds.origin.x.0, 16.0);
        assert_eq!(inner.visible_bounds.origin.y.0, 8.0);
        assert_eq!(inner.visible_bounds.size.width.0, 40.0);
        assert_eq!(inner.visible_bounds.size.height.0, 40.0);
        assert!(inner.visible_bounds.size.width.0 <= 64.0);
        assert!(inner.visible_bounds.size.height.0 <= 48.0);
        assert!(outer.visible_bounds.size.width.0 <= 64.0);
        assert!(outer.visible_bounds.size.height.0 <= 48.0);
        assert_eq!(scene.quads.len(), 1);
    }

    #[test]
    fn disjoint_nested_clips_skip_hidden_child_work() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport());
        insert_visible_quad(&mut scene, 0., 0.);
        scene.push_layer();
        scene.set_open_layer_clip(mask(0., 0., 16., 16.));
        scene.push_layer();
        scene.set_open_layer_clip(mask(32., 32., 16., 16.));
        scene.insert_primitive(quad(
            32.,
            32.,
            16.,
            16.,
            Hsla {
                h: 0.1,
                s: 0.5,
                l: 0.5,
                a: 0.4,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.pop_layer();
        scene.pop_layer();
        insert_visible_quad(&mut scene, 4., 4.);
        scene.finish();

        let mut reference = Scene::default();
        reference.set_composite_recording(true);
        reference.set_composite_path(CompositePath::Optimized);
        reference.set_viewport(viewport());
        insert_visible_quad(&mut reference, 0., 0.);
        insert_visible_quad(&mut reference, 4., 4.);
        reference.finish();

        assert_eq!(scene.quads.len(), 2);
        assert_eq!(quad_orders(&scene), quad_orders(&reference));
        assert_eq!(scene.culled_primitives(), 1);
        assert!(scene.composite_groups().iter().any(|group| group.hidden));
        let image = scene.composite_quads(64, 48);
        let reference_image = reference.composite_quads(64, 48);
        assert!(max_channel_delta(&image, &reference_image) <= 1);
    }

    #[test]
    fn group_outside_the_viewport_is_skipped_without_changing_draw_order() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        insert_visible_quad(&mut scene, 0., 0.);
        scene.push_layer();
        scene.set_open_layer_clip(mask(80., 8., 16., 16.));
        scene.set_viewport(viewport());
        scene.insert_primitive(quad(
            80.,
            8.,
            16.,
            16.,
            Hsla {
                h: 0.8,
                s: 0.5,
                l: 0.5,
                a: 0.5,
            },
            mask(0., 0., 128., 64.),
        ));
        scene.pop_layer();
        insert_visible_quad(&mut scene, 6., 6.);
        scene.finish();

        let mut reference = Scene::default();
        reference.set_composite_recording(true);
        reference.set_composite_path(CompositePath::Optimized);
        insert_visible_quad(&mut reference, 0., 0.);
        insert_visible_quad(&mut reference, 6., 6.);
        reference.set_viewport(viewport());
        reference.finish();

        assert_eq!(scene.quads.len(), 2);
        assert_eq!(scene.quads[0].bounds.origin.x.0, 0.0);
        assert_eq!(scene.quads[1].bounds.origin.x.0, 6.0);
        assert_eq!(quad_orders(&scene), quad_orders(&reference));
        assert_eq!(scene.culled_primitives(), 1);
        assert!(scene.composite_groups()[0].hidden);
        assert!(scene.composite_groups()[0].visible_bounds.is_empty());
    }

    #[test]
    fn partially_visible_nested_clip_keeps_overlapping_content() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport());
        scene.push_layer();
        scene.set_open_layer_clip(mask(8., 8., 24., 24.));
        scene.set_open_layer_opacity(0.5);
        insert_visible_quad(&mut scene, 4., 4.);
        insert_visible_quad(&mut scene, 12., 12.);
        scene.pop_layer();
        scene.finish();

        assert_eq!(scene.quads.len(), 2);
        let clip = scene.quads[0].content_mask.bounds;
        assert_eq!(clip.origin.x.0, 8.0);
        assert_eq!(clip.origin.y.0, 8.0);
        assert_eq!(clip.size.width.0, 24.0);
        assert_eq!(clip.size.height.0, 24.0);
        assert!(!scene.composite_groups()[0].hidden);
        assert_eq!(scene.composite_groups()[0].visible_bounds.origin.x.0, 8.0);
        assert_eq!(scene.composite_groups()[0].visible_bounds.origin.y.0, 8.0);

        let image = scene.composite_quads(64, 48);
        let overlap = ((16 * 64 + 16) * 4) as usize;
        assert_ne!(&image.bgra[overlap..overlap + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn overlapping_quads_keep_shared_order_after_a_hidden_group() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport());
        insert_visible_quad(&mut scene, 4., 4.);
        insert_visible_quad(&mut scene, 10., 10.);
        scene.push_layer();
        scene.set_open_layer_clip(mask(80., 80., 8., 8.));
        scene.insert_primitive(quad(
            80.,
            80.,
            8.,
            8.,
            Hsla {
                h: 0.4,
                s: 0.5,
                l: 0.5,
                a: 0.3,
            },
            mask(0., 0., 64., 48.),
        ));
        scene.pop_layer();
        insert_visible_quad(&mut scene, 8., 8.);
        scene.finish();

        let mut reference = Scene::default();
        reference.set_composite_recording(true);
        reference.set_composite_path(CompositePath::Optimized);
        reference.set_viewport(viewport());
        insert_visible_quad(&mut reference, 4., 4.);
        insert_visible_quad(&mut reference, 10., 10.);
        insert_visible_quad(&mut reference, 8., 8.);
        reference.finish();

        assert_eq!(scene.quads.len(), 3);
        assert_eq!(quad_orders(&scene), quad_orders(&reference));
        let image = scene.composite_quads(64, 48);
        let reference_image = reference.composite_quads(64, 48);
        assert!(max_channel_delta(&image, &reference_image) <= 1);
    }

    #[test]
    fn zero_opacity_parent_hides_nested_child_without_changing_draw_order() {
        let mut scene = Scene::default();
        scene.set_composite_recording(true);
        scene.set_composite_path(CompositePath::Optimized);
        scene.set_viewport(viewport());
        insert_visible_quad(&mut scene, 0., 0.);
        scene.push_layer();
        scene.set_open_layer_opacity(0.0);
        scene.push_layer();
        scene.set_open_layer_opacity(0.5);
        insert_visible_quad(&mut scene, 4., 4.);
        scene.pop_layer();
        scene.pop_layer();
        insert_visible_quad(&mut scene, 8., 8.);
        scene.finish();

        let mut reference = Scene::default();
        reference.set_composite_recording(true);
        reference.set_composite_path(CompositePath::Optimized);
        reference.set_viewport(viewport());
        insert_visible_quad(&mut reference, 0., 0.);
        insert_visible_quad(&mut reference, 8., 8.);
        reference.finish();

        assert_eq!(scene.quads.len(), 2);
        assert_eq!(quad_orders(&scene), quad_orders(&reference));
        assert_eq!(scene.culled_primitives(), 1);
        assert!(scene.composite_groups().iter().all(|group| group.hidden));
    }
}
