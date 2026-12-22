use super::{
    CompositeGroup, MonochromeSprite, PaintedPath, PolychromeSprite, Quad, Scene, Shadow,
    SubpixelSprite, Underline,
};

/// What a scene painted, kept to tell whether a later scene looks the same.
#[derive(Default)]
pub struct PaintedFrame {
    shadows: Vec<Shadow>,
    quads: Vec<Quad>,
    paths: Vec<PaintedPath>,
    underlines: Vec<Underline>,
    monochrome_sprites: Vec<MonochromeSprite>,
    subpixel_sprites: Vec<SubpixelSprite>,
    polychrome_sprites: Vec<PolychromeSprite>,
    groups: Vec<CompositeGroup>,
    root_opacity: f32,
}

impl PaintedFrame {
    /// Replaces the record with what `scene` paints, reusing its memory.
    ///
    /// Returns `false` for a scene with custom passes, surfaces or native views. Their
    /// content changes without the scene changing, so such a scene must not be recorded.
    pub fn record(&mut self, scene: &Scene) -> bool {
        if has_outside_content(scene) {
            return false;
        }
        self.shadows.clone_from(&scene.shadows);
        self.quads.clone_from(&scene.quads);
        self.paths.clone_from(&scene.paths);
        self.underlines.clone_from(&scene.underlines);
        self.monochrome_sprites
            .clone_from(&scene.monochrome_sprites);
        self.subpixel_sprites.clone_from(&scene.subpixel_sprites);
        self.polychrome_sprites
            .clone_from(&scene.polychrome_sprites);
        self.groups.clone_from(&scene.composite.groups);
        self.root_opacity = scene.composite.root_opacity;
        true
    }

    /// Whether `scene` paints exactly what was recorded. The atlas tiles it refers to must
    /// not have been written since.
    pub fn matches(&self, scene: &Scene) -> bool {
        !has_outside_content(scene)
            && self.root_opacity == scene.composite.root_opacity
            && self.groups == scene.composite.groups
            && self.quads == scene.quads
            && self.monochrome_sprites == scene.monochrome_sprites
            && self.subpixel_sprites == scene.subpixel_sprites
            && self.polychrome_sprites == scene.polychrome_sprites
            && self.shadows == scene.shadows
            && self.underlines == scene.underlines
            && self.paths == scene.paths
    }
}

fn has_outside_content(scene: &Scene) -> bool {
    !(scene.customs.is_empty() && scene.surfaces.is_empty() && scene.native_views.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bounds, ContentMask, PaintCustom, ScaledPixels, point, px, size};
    use std::rc::Rc;

    fn bounds(x: f32) -> Bounds<ScaledPixels> {
        Bounds {
            origin: point(px(x).scale(1.), px(0.).scale(1.)),
            size: size(px(10.).scale(1.), px(10.).scale(1.)),
        }
    }

    fn quad(x: f32) -> Quad {
        Quad {
            bounds: bounds(x),
            content_mask: ContentMask { bounds: bounds(x) },
            ..Default::default()
        }
    }

    fn scene(quads: &[Quad]) -> Scene {
        let mut scene = Scene::default();
        for quad in quads {
            scene.insert_primitive(*quad);
        }
        scene.finish();
        scene
    }

    #[test]
    fn a_rebuilt_scene_matches_until_something_in_it_changes() {
        let mut painted = PaintedFrame::default();
        assert!(painted.record(&scene(&[quad(0.), quad(5.)])));
        assert!(painted.matches(&scene(&[quad(0.), quad(5.)])));

        assert!(!painted.matches(&scene(&[quad(0.), quad(6.)])), "moved");
        assert!(!painted.matches(&scene(&[quad(0.)])), "removed");
        assert!(!painted.matches(&scene(&[quad(5.), quad(0.)])), "reordered");

        assert!(painted.record(&scene(&[quad(0.)])));
        assert!(painted.matches(&scene(&[quad(0.)])));
    }

    #[test]
    fn a_group_with_another_opacity_does_not_match() {
        let faded = |opacity| {
            let mut scene = Scene::default();
            scene.set_composite_recording(true);
            scene.push_layer();
            scene.set_open_layer_opacity(opacity);
            scene.insert_primitive(quad(0.));
            scene.pop_layer();
            scene.finish();
            scene
        };
        let mut painted = PaintedFrame::default();
        assert!(painted.record(&faded(0.5)));
        assert!(painted.matches(&faded(0.5)));
        assert!(!painted.matches(&faded(0.25)));
    }

    #[test]
    fn a_custom_pass_is_never_recorded_or_matched() {
        let mut with_custom = scene(&[]);
        with_custom.customs.push(PaintCustom {
            order: 0,
            bounds: bounds(0.),
            content_mask: ContentMask { bounds: bounds(0.) },
            reads_target: false,
            data: Rc::new(()),
        });
        let mut painted = PaintedFrame::default();
        assert!(painted.record(&scene(&[])));
        assert!(!painted.matches(&with_custom));
        assert!(!painted.record(&with_custom));
    }
}
