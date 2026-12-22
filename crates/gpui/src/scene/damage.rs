use std::{
    collections::VecDeque,
    hash::{Hash, Hasher},
};

use gpui_util::collections::FxHasher;

use super::{
    MonochromeSprite, PolychromeSprite, PrimitiveBatch, Quad, Scene, Shadow, SubpixelSprite,
    Underline,
};
use crate::{
    AtlasTextureId, AtlasTile, Bounds, ContentMask, DevicePixels, Point, ScaledPixels, Size,
    TransformationMatrix,
};

/// How many replaced tiles are worth telling apart from an atlas that changed everywhere.
const MAX_TRACKED_CHANGES: usize = 64;

/// The parts of an atlas whose pixels may differ from the last drawn frame.
#[derive(Debug)]
pub enum AtlasChanges {
    /// Only these parts of these textures.
    Tiles(Vec<(AtlasTextureId, Bounds<DevicePixels>)>),
    /// Any part of any texture.
    Everything,
}

impl Default for AtlasChanges {
    fn default() -> Self {
        Self::Tiles(Vec::new())
    }
}

impl AtlasChanges {
    /// Whether every pixel is as it was.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Tiles(tiles) => tiles.is_empty(),
            Self::Everything => false,
        }
    }

    /// Adds a part of a texture.
    pub fn add(&mut self, texture: AtlasTextureId, bounds: Bounds<DevicePixels>) {
        match self {
            Self::Tiles(tiles) if tiles.len() < MAX_TRACKED_CHANGES => {
                tiles.push((texture, bounds))
            }
            Self::Tiles(_) | Self::Everything => *self = Self::Everything,
        }
    }

    /// Adds a whole texture.
    pub fn add_texture(&mut self, texture: AtlasTextureId) {
        let whole = Size {
            width: DevicePixels(i32::MAX),
            height: DevicePixels(i32::MAX),
        };
        self.add(
            texture,
            Bounds {
                origin: Point::default(),
                size: whole,
            },
        );
    }

    fn touches(&self, tile: &AtlasTile) -> bool {
        match self {
            Self::Tiles(tiles) => tiles.iter().any(|(texture, bounds)| {
                *texture == tile.texture_id && bounds.intersects(&tile.bounds)
            }),
            Self::Everything => true,
        }
    }
}

/// A rectangle of the render target, in whole device pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DamageRegion {
    /// The first column.
    pub left: i32,
    /// The first row.
    pub top: i32,
    /// The column after the last one.
    pub right: i32,
    /// The row after the last one.
    pub bottom: i32,
}

impl DamageRegion {
    /// The pixels a primitive can touch, with a pixel to spare for antialiased edges.
    fn painted(bounds: &Bounds<ScaledPixels>, mask: &ContentMask<ScaledPixels>) -> Self {
        let bounds = bounds.intersect(&mask.bounds);
        if bounds.is_empty() {
            return Self::default();
        }
        Self {
            left: bounds.left().as_f32().floor() as i32 - 1,
            top: bounds.top().as_f32().floor() as i32 - 1,
            right: (bounds.right().as_f32().ceil() as i32).saturating_add(1),
            bottom: (bounds.bottom().as_f32().ceil() as i32).saturating_add(1),
        }
    }

    /// Whether the region holds no pixels.
    pub fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    /// The smallest region that covers both.
    fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn intersect(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// The number of pixels. Only used on nonempty regions clipped to the target.
    pub fn area(self) -> i64 {
        i64::from(self.right - self.left) * i64::from(self.bottom - self.top)
    }
}

/// The most regions a [`Damage`] tells apart. It limits both the search per changed primitive
/// and the number of rectangles a renderer clears.
pub const MAX_DAMAGE_REGIONS: usize = 8;

/// The parts of a frame that have to be drawn again.
#[derive(Clone, Default)]
pub struct Damage {
    /// The smallest region that covers all of them.
    pub bounds: DamageRegion,
    regions: [DamageRegion; MAX_DAMAGE_REGIONS],
    /// Zero means to use `bounds` alone, including after running out of slots.
    count: usize,
}

impl Damage {
    fn add(&mut self, region: DamageRegion) {
        if region.is_empty() {
            return;
        }
        let collapsed = self.count == 0 && !self.bounds.is_empty();
        self.bounds = self.bounds.union(region);
        if collapsed {
            return;
        }
        for prior in &mut self.regions[..self.count] {
            let joined = prior.union(region);
            if joined.area() <= prior.area() + region.area() {
                *prior = joined;
                return;
            }
        }
        if let Some(next) = self.regions.get_mut(self.count) {
            *next = region;
            self.count += 1;
        } else {
            self.count = 0;
        }
    }

    fn regions(&self) -> &[DamageRegion] {
        if self.count == 0 {
            std::slice::from_ref(&self.bounds)
        } else {
            &self.regions[..self.count]
        }
    }

    /// The separate regions, if leaving out the gaps between them saves at least half the pixels.
    pub fn sparse_regions(&self) -> Option<&[DamageRegion]> {
        let regions = self.regions();
        (regions.len() > 1
            && regions.iter().map(|r| r.area()).sum::<i64>() <= self.bounds.area() / 2)
            .then_some(regions)
    }
}

/// What every pixel of a frame depends on besides its scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTarget {
    /// The width in device pixels.
    pub width: u32,
    /// The height in device pixels.
    pub height: u32,
    /// The color under everything in the scene.
    pub clear_color: [f32; 4],
}

/// A primitive as it was painted, identified by everything but its draw order.
#[derive(Clone, Copy, Debug)]
struct Painted {
    key: u64,
    region: DamageRegion,
}

/// Finds the part of the render target that differs from what it already holds.
///
/// Custom passes, surfaces, native views and composite groups are left out. A renderer that
/// draws them has to redraw everything in frames that hold them.
#[derive(Default)]
pub struct FrameDamage {
    target: Option<FrameTarget>,
    painted: Vec<Painted>,
    /// What changed in each of the latest frames, one per buffer of the swap chain.
    /// The buffer about to be drawn into was last drawn that many frames ago.
    recent: VecDeque<Damage>,
}

impl FrameDamage {
    /// Makes the next frames redraw everything, because the buffers' contents are unknown.
    pub fn reset(&mut self) {
        self.target = None;
    }

    /// Records `scene` as the next frame and returns the regions to redraw in a buffer
    /// that was last drawn `buffer_count` frames ago.
    pub fn advance(
        &mut self,
        scene: &Scene,
        atlas: &AtlasChanges,
        target: FrameTarget,
        buffer_count: usize,
    ) -> Damage {
        let whole = DamageRegion {
            left: 0,
            top: 0,
            right: target.width as i32,
            bottom: target.height as i32,
        };
        let painted = painted_in_order(scene);
        if self.target != Some(target) {
            self.target = Some(target);
            self.recent.clear();
            self.recent.resize(
                buffer_count,
                Damage {
                    bounds: whole,
                    ..Damage::default()
                },
            );
        } else {
            let mut changed = Damage::default();
            match atlas {
                AtlasChanges::Tiles(_) => {
                    let mut add = |region: DamageRegion| changed.add(region.intersect(whole));
                    changed_primitives(&self.painted, &painted, &mut add);
                    repainted_tiles(scene, atlas, add);
                }
                AtlasChanges::Everything => changed.add(whole),
            }
            self.recent.push_back(changed);
            while self.recent.len() > buffer_count {
                self.recent.pop_front();
            }
        }
        self.painted = painted;
        let mut redraw = Damage::default();
        for frame in &self.recent {
            for &region in frame.regions() {
                redraw.add(region);
            }
        }
        redraw
    }
}

fn painted_in_order(scene: &Scene) -> Vec<Painted> {
    let mut painted = Vec::with_capacity(scene.len());
    let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
    for batch in scene.batches() {
        match batch {
            PrimitiveBatch::Shadows(range) => {
                painted.extend(scene.shadows[range].iter().map(|shadow| Painted {
                    key: key(
                        0,
                        &Shadow {
                            order: 0,
                            ..*shadow
                        },
                    ),
                    region: DamageRegion::painted(&shadow.bounds, &shadow.content_mask),
                }))
            }
            PrimitiveBatch::Quads(range) => {
                painted.extend(scene.quads[range].iter().map(|quad| Painted {
                    key: key(1, &Quad { order: 0, ..*quad }),
                    region: DamageRegion::painted(&quad.bounds, &quad.content_mask),
                }))
            }
            PrimitiveBatch::Paths(range) => painted.extend(scene.paths[range].iter().map(|path| {
                paints.clear();
                curves.clear();
                tiles.clear();
                path.append_to(&mut paints, &mut curves, &mut tiles);
                Painted {
                    key: key(key(key(2, &paints), &curves), &tiles),
                    region: DamageRegion::painted(&path.bounds(), path.content_mask()),
                }
            })),
            PrimitiveBatch::Underlines(range) => {
                painted.extend(scene.underlines[range].iter().map(|underline| Painted {
                    key: key(
                        3,
                        &Underline {
                            order: 0,
                            ..*underline
                        },
                    ),
                    region: DamageRegion::painted(&underline.bounds, &underline.content_mask),
                }))
            }
            PrimitiveBatch::MonochromeSprites { range, .. } => painted.extend(
                scene.monochrome_sprites[range]
                    .iter()
                    .map(|sprite| Painted {
                        key: key(
                            4,
                            &MonochromeSprite {
                                order: 0,
                                ..*sprite
                            },
                        ),
                        region: sprite_region(
                            &sprite.bounds,
                            &sprite.content_mask,
                            &sprite.transformation,
                        ),
                    }),
            ),
            PrimitiveBatch::SubpixelSprites { range, .. } => {
                painted.extend(scene.subpixel_sprites[range].iter().map(|sprite| Painted {
                    key: key(
                        5,
                        &SubpixelSprite {
                            order: 0,
                            ..*sprite
                        },
                    ),
                    region: sprite_region(
                        &sprite.bounds,
                        &sprite.content_mask,
                        &sprite.transformation,
                    ),
                }))
            }
            PrimitiveBatch::PolychromeSprites { range, .. } => painted.extend(
                scene.polychrome_sprites[range]
                    .iter()
                    .map(|sprite| Painted {
                        key: key(
                            6,
                            &PolychromeSprite {
                                order: 0,
                                ..*sprite
                            },
                        ),
                        region: DamageRegion::painted(&sprite.bounds, &sprite.content_mask),
                    }),
            ),
            PrimitiveBatch::Customs(_)
            | PrimitiveBatch::Surfaces(_)
            | PrimitiveBatch::NativeViews(_) => {}
        }
    }
    painted
}

fn sprite_region(
    bounds: &Bounds<ScaledPixels>,
    mask: &ContentMask<ScaledPixels>,
    transformation: &TransformationMatrix,
) -> DamageRegion {
    DamageRegion::painted(&transformation.transform_bounds(*bounds), mask)
}

fn key(seed: u64, primitive: &impl Hash) -> u64 {
    let mut hasher = FxHasher::default();
    seed.hash(&mut hasher);
    primitive.hash(&mut hasher);
    hasher.finish()
}

/// Covers every primitive that was added, removed or moved in the drawing order.
///
/// Outside these regions, both frames paint the same primitives in the same order.
fn changed_primitives(before: &[Painted], after: &[Painted], mut add: impl FnMut(DamageRegion)) {
    let same = |(before, after): &(&Painted, &Painted)| before.key == after.key;
    let prefix = before.iter().zip(after).take_while(same).count();
    let (before, after) = (&before[prefix..], &after[prefix..]);
    if before.is_empty() && after.is_empty() {
        return;
    }
    let suffix = before
        .iter()
        .rev()
        .zip(after.iter().rev())
        .take_while(same)
        .count();
    let (before, after) = (
        &before[..before.len() - suffix],
        &after[..after.len() - suffix],
    );

    let kept = longest_increasing(&matches(before, after));
    let (mut kept_before, mut kept_after) = (vec![false; before.len()], vec![false; after.len()]);
    for (before, after) in kept {
        kept_before[before] = true;
        kept_after[after] = true;
    }
    for (painted, kept) in before
        .iter()
        .zip(kept_before)
        .chain(after.iter().zip(kept_after))
    {
        if !kept {
            add(painted.region);
        }
    }
}

/// Pairs equal primitives by their indices, ordered by the index in `after`.
fn matches(before: &[Painted], after: &[Painted]) -> Vec<(usize, usize)> {
    let by_key = |painted: &[Painted]| {
        let mut indices = (0..painted.len()).collect::<Vec<_>>();
        indices.sort_unstable_by_key(|&index| (painted[index].key, index));
        indices
    };
    let (old, new) = (by_key(before), by_key(after));
    let (mut old, mut new) = (old.into_iter().peekable(), new.into_iter().peekable());
    let mut pairs = Vec::new();
    while let (Some(&old_index), Some(&new_index)) = (old.peek(), new.peek()) {
        let order = before[old_index].key.cmp(&after[new_index].key);
        if order.is_eq() {
            pairs.push((old_index, new_index));
        }
        if order.is_le() {
            old.next();
        }
        if order.is_ge() {
            new.next();
        }
    }
    pairs.sort_unstable_by_key(|&(_, new_index)| new_index);
    pairs
}

/// The longest subsequence of `pairs` whose first indices increase.
fn longest_increasing(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    // `tails[n]` is the pair that ends the best subsequence of `n + 1` pairs so far.
    let mut tails: Vec<usize> = Vec::new();
    let mut previous = vec![None; pairs.len()];
    for (index, pair) in pairs.iter().enumerate() {
        let length = tails.partition_point(|&tail| pairs[tail].0 < pair.0);
        previous[index] = length.checked_sub(1).map(|length| tails[length]);
        if length == tails.len() {
            tails.push(index);
        } else {
            tails[length] = index;
        }
    }
    let mut next = tails.last().copied();
    let mut longest = Vec::with_capacity(tails.len());
    while let Some(index) = next {
        longest.push(pairs[index]);
        next = previous[index];
    }
    longest
}

/// Covers the sprites whose pixels in the atlas were replaced since the last frame.
fn repainted_tiles(scene: &Scene, atlas: &AtlasChanges, mut damage: impl FnMut(DamageRegion)) {
    let mut add = |tile: &AtlasTile, painted: DamageRegion| {
        if atlas.touches(tile) {
            damage(painted);
        }
    };
    if atlas.is_empty() {
        return;
    }
    for sprite in &scene.monochrome_sprites {
        add(
            &sprite.tile,
            sprite_region(&sprite.bounds, &sprite.content_mask, &sprite.transformation),
        );
    }
    for sprite in &scene.subpixel_sprites {
        add(
            &sprite.tile,
            sprite_region(&sprite.bounds, &sprite.content_mask, &sprite.transformation),
        );
    }
    for sprite in &scene.polychrome_sprites {
        add(
            &sprite.tile,
            DamageRegion::painted(&sprite.bounds, &sprite.content_mask),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AtlasTextureKind, PaintedPath, PathBuilder, Primitive, SpriteAnimationId, TileId, black, px,
    };

    const TARGET: FrameTarget = FrameTarget {
        width: 100,
        height: 100,
        clear_color: [0.0; 4],
    };

    fn quad(x: f32, y: f32) -> Quad {
        let bounds = Bounds {
            origin: crate::point(x.into(), y.into()),
            size: crate::size(10.0.into(), 10.0.into()),
        };
        Quad {
            bounds,
            content_mask: ContentMask { bounds },
            ..Quad::default()
        }
    }

    fn region(left: i32, top: i32, right: i32, bottom: i32) -> DamageRegion {
        DamageRegion {
            left,
            top,
            right,
            bottom,
        }
    }

    fn advance(
        damage: &mut FrameDamage,
        quads: &[Quad],
        target: FrameTarget,
        buffer_count: usize,
    ) -> DamageRegion {
        redraw(damage, quads, target, buffer_count).bounds
    }

    fn redraw(
        damage: &mut FrameDamage,
        quads: &[Quad],
        target: FrameTarget,
        buffer_count: usize,
    ) -> Damage {
        let mut scene = Scene::default();
        for quad in quads {
            scene.insert_primitive(*quad);
        }
        scene.finish();
        damage.advance(&scene, &AtlasChanges::default(), target, buffer_count)
    }

    fn whole_target<T: Clone + std::fmt::Debug + Default + PartialEq>(
        length: impl Fn(f32) -> T,
    ) -> ContentMask<T> {
        ContentMask {
            bounds: Bounds {
                origin: crate::point(length(0.0), length(0.0)),
                size: crate::size(length(100.0), length(100.0)),
            },
        }
    }

    fn tile(kind: AtlasTextureKind) -> AtlasTile {
        AtlasTile {
            texture_id: AtlasTextureId { index: 0, kind },
            tile_id: TileId(1),
            padding: 0,
            bounds: Bounds {
                origin: crate::point(DevicePixels(16), DevicePixels(0)),
                size: crate::size(DevicePixels(10), DevicePixels(10)),
            },
        }
    }

    /// Sprites of 10x10 pixels, moved to the right by their transformation if they have one.
    fn sprites(x: f32, moved: f32) -> Vec<Primitive> {
        let Quad { bounds, .. } = quad(x, 10.0);
        let content_mask = whole_target(ScaledPixels::from);
        let transformation =
            TransformationMatrix::unit().translate(crate::point(moved.into(), 0.0.into()));
        vec![
            MonochromeSprite {
                order: 0,
                animation: SpriteAnimationId::NONE,
                tile: tile(AtlasTextureKind::Monochrome),
                bounds,
                content_mask,
                color: black(),
                transformation,
            }
            .into(),
            SubpixelSprite {
                order: 0,
                pad: 0,
                tile: tile(AtlasTextureKind::Subpixel),
                bounds,
                content_mask,
                color: black(),
                transformation,
            }
            .into(),
            PolychromeSprite {
                order: 0,
                corner_curve: Default::default(),
                pad: 0,
                tile: tile(AtlasTextureKind::Polychrome),
                grayscale: false.into(),
                opacity: 1.0,
                bounds: Bounds {
                    origin: crate::point((x + moved).into(), 10.0.into()),
                    ..bounds
                },
                content_mask,
                corner_radii: Default::default(),
            }
            .into(),
        ]
    }

    /// A shadow, an underline and a path of 10x10 pixels.
    fn shapes(x: f32) -> Vec<Primitive> {
        let Quad { bounds, .. } = quad(x, 10.0);
        let content_mask = whole_target(ScaledPixels::from);
        let mut path = PathBuilder::fill();
        path.move_to(crate::point(px(x), px(10.0)));
        path.line_to(crate::point(px(x + 10.0), px(10.0)));
        path.line_to(crate::point(px(x), px(20.0)));
        path.close();
        vec![
            Shadow {
                order: 0,
                blur_radius: 0.0.into(),
                bounds,
                corner_radii: Default::default(),
                content_mask,
                color: black(),
                shape_bounds: bounds,
                shape_corner_radii: Default::default(),
                inset: false.into(),
                corner_curve: Default::default(),
                pad: 0,
            }
            .into(),
            Underline {
                order: 0,
                wave_thickness: 1.0.into(),
                bounds,
                content_mask,
                color: black(),
                thickness: 1.0.into(),
                wavy: false.into(),
            }
            .into(),
            PaintedPath::new(
                path.build().expect("a triangle is a path"),
                1.0,
                whole_target(px),
                black().into(),
            )
            .into(),
        ]
    }

    fn scene_of(primitive: Primitive) -> Scene {
        let mut scene = Scene::default();
        scene.insert_primitive(primitive);
        scene.finish();
        scene
    }

    /// Records `scene` and returns the bounds of what changed since the last one.
    fn advance_scene(damage: &mut FrameDamage, scene: &Scene) -> DamageRegion {
        let atlas = AtlasChanges::default();
        damage.advance(scene, &atlas, TARGET, 1).bounds
    }

    #[test]
    fn damage_covers_every_kind_of_primitive() {
        let kinds = |x| shapes(x).into_iter().chain(sprites(x, 0.0));
        for (kind, (before, after)) in kinds(10.0).zip(kinds(30.0)).enumerate() {
            let mut damage = FrameDamage::default();
            let after = scene_of(after);
            advance_scene(&mut damage, &scene_of(before));
            let changed = advance_scene(&mut damage, &after);
            assert_eq!(
                changed.union(region(10, 10, 40, 20)),
                changed,
                "kind {kind} was drawn outside of the damage"
            );
            assert!(changed.right < 60, "kind {kind} damages {changed:?}");
            let unchanged = advance_scene(&mut damage, &after);
            assert!(unchanged.is_empty(), "kind {kind} didn't change");
        }
    }

    #[test]
    fn a_moved_sprite_is_damaged_only_where_it_lands() {
        for (kind, sprite) in sprites(10.0, 20.0).into_iter().enumerate() {
            let mut damage = FrameDamage::default();
            let mut empty = Scene::default();
            empty.finish();
            advance_scene(&mut damage, &empty);
            let changed = advance_scene(&mut damage, &scene_of(sprite));
            assert_eq!(changed, region(29, 9, 41, 21), "sprite {kind}");
        }
    }

    #[test]
    fn sprites_are_damaged_when_their_tile_changes() {
        let kinds = [
            AtlasTextureKind::Monochrome,
            AtlasTextureKind::Subpixel,
            AtlasTextureKind::Polychrome,
        ];
        for (sprite, kind) in sprites(10.0, 20.0).into_iter().zip(kinds) {
            let mut damage = FrameDamage::default();
            let scene = scene_of(sprite);
            let mut advance = |tile: Bounds<DevicePixels>| {
                let mut atlas = AtlasChanges::default();
                atlas.add(AtlasTextureId { index: 0, kind }, tile);
                damage.advance(&scene, &atlas, TARGET, 1).bounds
            };
            let shown = tile(kind).bounds;
            let neighbor = Bounds {
                origin: crate::point(DevicePixels(26), DevicePixels(0)),
                ..shown
            };
            advance(shown);
            assert_eq!(advance(shown), region(29, 9, 41, 21), "{kind:?}");
            assert!(advance(neighbor).is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn damage_covers_where_a_primitive_was_and_is() {
        let mut damage = FrameDamage::default();
        let still = quad(80.0, 80.0);
        advance(&mut damage, &[quad(10.0, 10.0), still], TARGET, 1);
        assert_eq!(
            advance(&mut damage, &[quad(30.0, 10.0), still], TARGET, 1),
            region(9, 9, 41, 21)
        );
        assert!(advance(&mut damage, &[quad(30.0, 10.0), still], TARGET, 1).is_empty());
    }

    #[test]
    fn distant_changes_expire_separately_for_each_buffer() {
        let mut damage = FrameDamage::default();
        let first = quad(-4.5, 0.0);
        let second = quad(95.0, 90.0);
        for _ in 0..3 {
            advance(&mut damage, &[], TARGET, 3);
        }
        advance(&mut damage, &[first], TARGET, 3);
        for _ in 0..2 {
            let changes = redraw(&mut damage, &[first, second], TARGET, 3);
            assert_eq!(
                changes.sparse_regions().unwrap(),
                &[region(0, 0, 7, 11), region(94, 89, 100, 100)]
            );
        }
        assert_eq!(
            advance(&mut damage, &[first, second], TARGET, 3),
            region(94, 89, 100, 100)
        );
        assert!(advance(&mut damage, &[first, second], TARGET, 3).is_empty());
    }

    #[test]
    fn dense_and_fragmented_changes_use_one_bounding_rectangle() {
        let mut damage = FrameDamage::default();
        advance(&mut damage, &[], TARGET, 1);
        let dense = redraw(&mut damage, &[quad(1.0, 0.0), quad(15.0, 0.0)], TARGET, 1);
        assert_eq!(dense.bounds, region(0, 0, 26, 11));
        assert!(dense.sparse_regions().is_none());

        let scattered = (0..16)
            .map(|i| quad((i % 4) as f32 * 30.0, (i / 4) as f32 * 30.0))
            .collect::<Vec<_>>();
        let fragmented = redraw(&mut damage, &scattered, TARGET, 1);
        assert_eq!(fragmented.bounds, region(0, 0, 100, 100));
        assert!(fragmented.sparse_regions().is_none());
    }

    #[test]
    fn each_buffer_gets_the_changes_of_the_frames_it_missed() {
        let mut damage = FrameDamage::default();
        let whole = region(0, 0, 100, 100);
        for _ in 0..3 {
            assert_eq!(advance(&mut damage, &[], TARGET, 3), whole);
        }
        assert!(advance(&mut damage, &[], TARGET, 3).is_empty());
        for _ in 0..3 {
            assert_eq!(
                advance(&mut damage, &[quad(10.0, 10.0)], TARGET, 3),
                region(9, 9, 21, 21)
            );
        }
        assert!(advance(&mut damage, &[quad(10.0, 10.0)], TARGET, 3).is_empty());
    }

    #[test]
    fn another_target_or_a_reset_redraws_everything() {
        let mut damage = FrameDamage::default();
        let whole = region(0, 0, 100, 100);
        advance(&mut damage, &[], TARGET, 1);
        let clear_color = [1.0; 4];
        let target = FrameTarget {
            clear_color,
            ..TARGET
        };
        assert_eq!(advance(&mut damage, &[], target, 1), whole);
        assert!(advance(&mut damage, &[], target, 1).is_empty());
        damage.reset();
        assert_eq!(advance(&mut damage, &[], target, 1), whole);
    }

    #[test]
    fn only_primitives_that_changed_places_are_damaged() {
        let painted = |key| Painted {
            key,
            region: region(key as i32, 0, key as i32 + 1, 1),
        };
        let order = |keys: &[u64]| keys.iter().copied().map(painted).collect::<Vec<_>>();
        let changed = |before: &[u64], after: &[u64]| {
            let mut damage = Damage::default();
            changed_primitives(&order(before), &order(after), |rect| damage.add(rect));
            damage.bounds
        };
        assert_eq!(
            changed(&[1, 2, 3, 4, 5], &[1, 5, 2, 3, 4]),
            region(5, 0, 6, 1)
        );
        assert_eq!(changed(&[1, 2, 3, 4], &[1, 3, 4]), region(2, 0, 3, 1));
        assert_eq!(changed(&[7, 7, 1], &[7, 1]), region(7, 0, 8, 1));
        assert!(changed(&[1, 2, 2, 3], &[1, 2, 2, 3]).is_empty());
    }
}
