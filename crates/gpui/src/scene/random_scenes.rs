use anyhow::{Context as _, Result};

use super::{
    BorderStyle, CornerCurve, MonochromeSprite, PaintedPath, PolychromeSprite, Primitive, Quad,
    Scene, Shadow, SpriteAnimationId, Underline,
};
use crate::{
    AtlasKey, AtlasTile, Background, Bounds, ContentMask, Corners, DevicePixels, Edges, Hsla,
    ImageId, PathBuilder, Pixels, PlatformAtlas, RenderImageParams, RenderSvgParams, ScaledPixels,
    TransformationMatrix, hsla, linear_color_stop, linear_gradient, point, px, radians, size,
};

/// Scenes of 128x128 pixels that each differ from the one before in a few primitives.
/// Every run makes the same ones.
pub struct RandomScenes {
    state: u32,
    image: AtlasTile,
    mask: AtlasTile,
    primitives: Vec<Primitive>,
}

impl RandomScenes {
    /// Makes scenes whose sprites show tiles that this adds to `atlas`.
    pub fn new(atlas: &dyn PlatformAtlas) -> Result<Self> {
        let tile_size = size(DevicePixels(16), DevicePixels(16));
        let insert = |key: AtlasKey, bytes: &[u8]| {
            atlas
                .get_or_insert_with(key, &mut || Ok(Some((tile_size, bytes.into()))))?
                .context("the atlas has no room for the tile")
        };
        let image = RenderImageParams {
            image_id: ImageId(1),
            frame_index: 0,
        };
        let mask = RenderSvgParams {
            path: "random scenes".into(),
            size: tile_size,
        };
        let mut scenes = Self {
            state: 0x5eed,
            image: insert(AtlasKey::Image(image), &[40, 90, 200, 255].repeat(16 * 16))?,
            mask: insert(AtlasKey::Svg(mask), &(0..=255).collect::<Vec<u8>>())?,
            primitives: Vec::new(),
        };
        scenes.primitives = (0..24).map(|_| scenes.primitive()).collect();
        Ok(scenes)
    }

    /// Adds, removes, replaces or swaps up to two primitives.
    pub fn next_scene(&mut self) -> Scene {
        for _ in 0..=self.below(2) {
            let at = self.below(self.primitives.len() as u32) as usize;
            let other = self.below(self.primitives.len() as u32) as usize;
            match self.below(4) {
                0 => self.primitives.swap(at, other),
                1 => self.primitives[at] = self.primitive(),
                2 => {
                    let added = self.primitive();
                    self.primitives.insert(at, added);
                }
                _ => drop(self.primitives.remove(at)),
            }
            if self.primitives.len() < 12 {
                let added = self.primitive();
                self.primitives.push(added);
            }
        }
        let mut scene = Scene::default();
        for primitive in &self.primitives {
            scene.insert_primitive(primitive.clone());
        }
        scene.finish();
        scene
    }

    fn below(&mut self, end: u32) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state % end
    }

    fn bounds(&mut self) -> Bounds<ScaledPixels> {
        scaled_bounds(
            self.below(220) as f32 / 2.0 - 10.0,
            self.below(220) as f32 / 2.0 - 10.0,
            self.below(80) as f32 / 2.0,
            self.below(80) as f32 / 2.0,
        )
    }

    fn color(&mut self) -> Hsla {
        let alpha = [0.3, 0.7, 1.0][self.below(3) as usize];
        hsla(self.below(100) as f32 / 100.0, 1.0, 0.5, alpha)
    }

    fn background(&mut self) -> Background {
        if self.below(3) == 0 {
            linear_gradient(
                self.below(360) as f32,
                linear_color_stop(self.color(), 0.0),
                linear_color_stop(self.color(), 1.0),
            )
        } else {
            self.color().into()
        }
    }

    /// A triangle that fills half of `bounds`.
    fn path(
        &mut self,
        bounds: Bounds<ScaledPixels>,
        content_mask: ContentMask<ScaledPixels>,
    ) -> Primitive {
        let bounds = unscaled(bounds);
        let mut path = PathBuilder::fill();
        path.move_to(bounds.origin);
        path.line_to(bounds.top_right());
        path.line_to(bounds.bottom_left());
        path.close();
        PaintedPath::new(
            path.build().expect("a triangle is a path"),
            1.0,
            ContentMask {
                bounds: unscaled(content_mask.bounds),
            },
            self.background(),
        )
        .into()
    }

    fn primitive(&mut self) -> Primitive {
        let bounds = self.bounds();
        let content_mask = ContentMask {
            bounds: if self.below(3) == 0 {
                self.bounds()
            } else {
                scaled_bounds(0.0, 0.0, 128.0, 128.0)
            },
        };
        let color = self.color();
        let corner_radii = Corners::all((self.below(12) as f32).into());
        let corner_curve = if self.below(3) == 0 {
            CornerCurve::Continuous
        } else {
            CornerCurve::Circular
        };
        match self.below(8) {
            0 => Shadow {
                order: 0,
                blur_radius: (self.below(6) as f32).into(),
                bounds,
                corner_radii,
                content_mask,
                color,
                shape_bounds: bounds,
                shape_corner_radii: corner_radii,
                inset: false.into(),
                corner_curve,
                pad: 0,
            }
            .into(),
            1 => Underline {
                order: 0,
                wave_thickness: 1.0.into(),
                bounds,
                content_mask,
                color,
                thickness: 1.0.into(),
                wavy: (self.below(2) == 0).into(),
            }
            .into(),
            2 => PolychromeSprite {
                order: 0,
                corner_curve,
                pad: 0,
                tile: self.image,
                grayscale: false.into(),
                opacity: 0.8,
                bounds,
                content_mask,
                corner_radii,
            }
            .into(),
            // Renderers draw opaque rectangles without corners and borders separately.
            3 => Quad {
                bounds,
                content_mask,
                background: color.alpha(1.0).into(),
                ..Quad::default()
            }
            .into(),
            4 => MonochromeSprite {
                order: 0,
                animation: SpriteAnimationId::NONE,
                tile: self.mask,
                bounds,
                content_mask,
                color,
                transformation: if self.below(2) == 0 {
                    TransformationMatrix::unit()
                } else {
                    let center = bounds.center();
                    TransformationMatrix::unit()
                        .translate(center)
                        .rotate(radians(self.below(63) as f32 / 10.0))
                        .translate(point(-center.x, -center.y))
                },
            }
            .into(),
            5 => self.path(bounds, content_mask),
            _ => Quad {
                order: 0,
                border_style: BorderStyle::Solid,
                corner_curve,
                bounds,
                content_mask,
                background: self.background(),
                border_color: self.color(),
                corner_radii,
                border_widths: Edges::all((self.below(3) as f32).into()),
            }
            .into(),
        }
    }
}

fn unscaled(bounds: Bounds<ScaledPixels>) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(bounds.origin.x.as_f32()), px(bounds.origin.y.as_f32())),
        size: size(
            px(bounds.size.width.as_f32()),
            px(bounds.size.height.as_f32()),
        ),
    }
}

fn scaled_bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<ScaledPixels> {
    Bounds {
        origin: point(x.into(), y.into()),
        size: size(width.into(), height.into()),
    }
}
