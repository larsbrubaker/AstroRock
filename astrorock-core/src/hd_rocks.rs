//! # The HD asteroids (modern)
//!
//! The three sizes of rock as 3D models, all of them on the screen drawn by
//! the GPU in one go. As with the ship (hd_ship.rs) only the drawing changes.
//!
//! The models are the rocks of 1997: `art/rocks/` works their shapes, the
//! axis they turn about and the light out of the pictures. They turn by any
//! angle, where the pictures have 30 to 45 of them, and their units are
//! pixels of the 640x480 screen: X right, Y up, Z to the viewer.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use agg_gui::draw_ctx::DrawCtx;
use gfg_scene::{paint_scene, Camera, Instance, Light, Model, ModelId, Scene, SceneRenderer};
use glam::{Mat4, Vec2, Vec3};
use serde::Deserialize;

use crate::game::{SCREEN_H, SCREEN_W};
use crate::rect::Rect;
use crate::smooth::clip_to;

/// By size, big first.
const ROCKS: [(&str, &[u8]); 3] = [
    ("astb", include_bytes!("../../assets/models/astb.glb")),
    ("astm", include_bytes!("../../assets/models/astm.glb")),
    ("asts", include_bytes!("../../assets/models/asts.glb")),
];
/// What fit_rocks.py found besides the shapes.
const MOTION: &str = include_str!("../../assets/models/rocks.json");

/// The one light for all three, toward the sun.
const SUN_DIRECTION: Vec3 = Vec3::new(-0.80, 0.42, 0.36);
const SUN: f32 = 1.5;
const SKY: f32 = 0.05;
const GROUND: f32 = 0.02;

/// How much of it each size gives back: the small pictures are darker for
/// their shape than the others.
const PALENESS: [f32; 3] = [0.92, 1.0, 0.80];

/// No rock reaches further from what it turns about.
const REACH: f32 = 42.0;
/// So far off that its lens does not show: every rock is seen from straight
/// in front, wherever on the screen it is.
const DISTANCE: f32 = 20_000.0;
/// Surfaces of more pixels than this are sharp enough without smoothing, and
/// too large for some phones to smooth.
const SMOOTHED_PIXELS: f64 = 4.0e6;

/// A rock to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// 0 is the big one, 2 the small one.
    pub size: usize,
    /// Its hotspot on the 640x480 screen, y down.
    pub x: f32,
    pub y: f32,
    /// How far it has turned, in the art's pictures.
    pub frame: f32,
}

#[derive(Deserialize)]
struct Motion {
    pictures: f32,
    axis: [f32; 3],
    /// Where the turning point is from the hotspot, right and down: always,
    /// and by the cosine and the sine of the turn. Each picture was cut out
    /// and centered by itself, so it wanders.
    sway: [[f32; 2]; 3],
}

impl Motion {
    fn angle(&self, frame: f32) -> f32 {
        frame / self.pictures * TAU
    }

    fn sway(&self, angle: f32) -> Vec2 {
        let [middle, cos, sin] = self.sway.map(Vec2::from);
        middle + cos * angle.cos() + sin * angle.sin()
    }
}

pub struct HdRocks {
    renderer: Rc<RefCell<SceneRenderer>>,
    sizes: [(ModelId, Motion); 3],
}

impl Default for HdRocks {
    fn default() -> Self {
        Self::new()
    }
}

impl HdRocks {
    /// Panics on a broken model: it ships inside the binary, so that is a
    /// build defect.
    pub fn new() -> Self {
        let mut renderer = SceneRenderer::with_model_lighting(concat!(
            include_str!("hd_flash.wgsl"),
            include_str!("hd_rock.wgsl")
        ));
        renderer.set_over_frame(true);
        let mut motions: HashMap<String, Motion> =
            serde_json::from_str(MOTION).expect("rocks.json reads");
        let sizes = ROCKS.map(|(name, glb)| {
            let model = renderer.add_model(Model::from_glb(glb).expect("the rock's model reads"));
            (
                model,
                motions.remove(name).expect("rocks.json has them all"),
            )
        });
        Self {
            renderer: Rc::new(RefCell::new(renderer)),
            sizes,
        }
    }

    /// Draw `rocks`, the last on top, over the game surface at `game` (x, y,
    /// w, h; y up), inside `area` of the 640x480 screen. False, with nothing
    /// drawn, where the window is not drawn by the GPU.
    pub fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        rocks: impl IntoIterator<Item = Rock>,
        brightness: f32,
    ) -> bool {
        self.paint_lit(ctx, game, area, rocks, brightness, Default::default())
    }

    pub(crate) fn target(&self, targets: &mut crate::hd_blast::Targets, rock: Rock) {
        let motion = &self.sizes[rock.size].1;
        let angle = motion.angle(rock.frame);
        let sway = motion.sway(angle);
        let pos = crate::hd_blast::center(rock.x + sway.x, rock.y + sway.y);
        let pose = Mat4::from_translation(pos)
            * Mat4::from_axis_angle(Vec3::from(motion.axis).normalize(), angle);
        targets.rock(rock.size, pose, ROCKS[rock.size].1);
    }

    pub(crate) fn paint_lit(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        rocks: impl IntoIterator<Item = Rock>,
        brightness: f32,
        lights: crate::hd_blast::Uniforms,
    ) -> bool {
        let (dx, dy, dw, dh) = game;
        let scene = self.scene(rocks, brightness);
        if scene.instances.is_empty() {
            return true;
        }
        let t = ctx.transform();
        let pixels = dw * dh * (t.sx * t.sy - t.shx * t.shy).abs();
        let mut renderer = self.renderer.borrow_mut();
        renderer.set_supersample(if pixels > SMOOTHED_PIXELS { 1 } else { 2 });
        renderer.set_model_effects(lights);
        renderer.set_scene(scene);
        drop(renderer);
        ctx.save();
        clip_to(ctx, game, area);
        ctx.translate(dx, dy);
        let drawn = paint_scene(ctx, &self.renderer, dw, dh);
        ctx.restore();
        drawn
    }

    fn scene(&self, rocks: impl IntoIterator<Item = Rock>, brightness: f32) -> Scene {
        let (wide, high) = (SCREEN_W as f32, SCREEN_H as f32);
        let mut instances = Vec::new();
        for rock in rocks {
            let (model, motion) = &self.sizes[rock.size];
            let angle = motion.angle(rock.frame);
            let at = Vec2::new(rock.x + 0.5, rock.y + 0.5) + motion.sway(angle);
            let inside =
                (-REACH..wide + REACH).contains(&at.x) && (-REACH..high + REACH).contains(&at.y);
            if !inside {
                continue;
            }
            // Each in front of all before it, so none cuts into another, and
            // as much smaller as it is nearer, so the lens does not show that.
            let near = instances.len() as f32 * 2.0 * REACH;
            let middle = Vec3::new(at.x - wide / 2.0, high / 2.0 - at.y, 0.0);
            let lens = (DISTANCE - near) / DISTANCE;
            let place = Mat4::from_translation(middle * lens + Vec3::Z * near)
                * Mat4::from_scale(Vec3::splat(lens))
                * Mat4::from_axis_angle(Vec3::from(motion.axis).normalize(), angle);
            instances.push(Instance {
                color: Vec3::splat(PALENESS[rock.size]),
                ..Instance::of_model(*model, upright() * place)
            });
        }
        // As for the ship, a fade is of the colors on screen.
        let fade = brightness.max(0.0).powf(2.2);
        let front = instances.len() as f32 * 2.0 * REACH;
        Scene {
            camera: Camera {
                eye: upright().transform_point3(Vec3::Z * DISTANCE),
                target: Vec3::ZERO,
                fov_y: 2.0 * (high / 2.0 / DISTANCE).atan(),
                near: DISTANCE - front,
                far: DISTANCE + 2.0 * REACH,
            },
            light: Light {
                sun_direction: upright().transform_vector3(SUN_DIRECTION),
                sun: Vec3::splat(SUN * fade),
                sky: Vec3::splat(SKY * fade),
                ground: Vec3::splat(GROUND * fade),
            },
            background: Vec3::ZERO,
            instances,
        }
    }
}

/// From the models' axes to the scene's, where Z is up.
fn upright() -> Mat4 {
    Mat4::from_rotation_x(FRAC_PI_2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rock(size: usize, x: f32, y: f32) -> Rock {
        Rock {
            size,
            x,
            y,
            frame: 3.5,
        }
    }

    /// Where on the 640x480 screen the scene shows a point of an instance.
    fn seen(scene: &Scene, which: usize, point: Vec3) -> Vec3 {
        let view = scene.camera.view_proj(SCREEN_W as f32 / SCREEN_H as f32);
        let at = (view * scene.instances[which].model).project_point3(point);
        Vec3::new(
            (at.x + 1.0) / 2.0 * SCREEN_W as f32,
            (1.0 - at.y) / 2.0 * SCREEN_H as f32,
            at.z,
        )
    }

    #[test]
    fn a_rock_is_drawn_where_it_is_however_many_are_under_it() {
        let hd = HdRocks::new();
        let scene = hd.scene((0..70).map(|_| rock(0, 600.0, 30.0)), 1.0);
        assert_eq!(scene.instances.len(), 70);
        let (first, last) = (seen(&scene, 0, Vec3::ZERO), seen(&scene, 69, Vec3::ZERO));
        let motion = &hd.sizes[0].1;
        let want = Vec2::new(600.5, 30.5) + motion.sway(motion.angle(3.5));
        for at in [first, last] {
            assert!((at.truncate() - want).length() < 0.05, "{at} for {want}");
        }
        // As large, and wholly in front.
        let edge = Vec3::new(20.0, 10.0, 5.0);
        let wide = |which, middle: Vec3| (seen(&scene, which, edge) - middle).truncate().length();
        assert!((wide(0, first) - wide(69, last)).abs() < 0.05);
        let reach = Vec3::splat(REACH / 3f32.sqrt());
        for which in 1..70 {
            for side in [-reach, reach] {
                assert!(seen(&scene, which, side).z < seen(&scene, which - 1, -side).z);
            }
        }
        let all = (0..70).flat_map(|i| [seen(&scene, i, reach).z, seen(&scene, i, -reach).z]);
        assert!(all.into_iter().all(|z| (0.0..=1.0).contains(&z)));
    }

    #[test]
    fn only_what_can_show_is_drawn() {
        let hd = HdRocks::new();
        let far = [
            rock(0, -100.0, 50.0),
            rock(2, 30.0, 900.0),
            rock(1, 5.0, 5.0),
        ];
        assert_eq!(hd.scene(far, 1.0).instances.len(), 1);
    }

    #[test]
    fn a_rock_is_back_where_it_was_after_all_its_pictures() {
        let hd = HdRocks::new();
        for (size, seq) in [
            crate::sequence::ast_big(),
            crate::sequence::ast_med(),
            crate::sequence::ast_small(),
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(hd.sizes[size].1.pictures, seq.num_frames as f32);
        }
    }
}
