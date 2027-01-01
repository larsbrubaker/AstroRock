//! # The HD ship (modern)
//!
//! The player's ship as a 3D model, drawn by the GPU at the window's own
//! resolution where the 1997 game blits one of 32 pictures. Nothing but the
//! drawing changes: position, heading and collisions stay the 2D game's.
//!
//! The camera and the light are those the pictures were rendered with,
//! worked out from them (`art/fit_camera.py`, `art/ship/`), so the model
//! covers the pixels the picture would have. Its units are pixels of the
//! 640x480 screen and its origin is the art's hotspot.

use std::cell::RefCell;
use std::f32::consts::TAU;
use std::rc::Rc;

use agg_gui::draw_ctx::DrawCtx;
use gfg_scene::{paint_scene, Camera, Instance, Light, Model, ModelId, Scene, SceneRenderer};
use glam::{Mat4, Vec3};

use crate::game::{SCREEN_H, SCREEN_W};
use crate::turning;

const SHIP_GLB: &[u8] = include_bytes!("../../assets/models/ship.glb");

/// The 1997 camera: how far above the horizon it looks down from, and how
/// far off it is. It is a real lens, not a flat projection: a nose turned
/// toward it is a third wider than one turned away.
const ELEVATION_DEGREES: f32 = 45.8;
const DISTANCE: f32 = 124.8;

/// The light the pictures show, from the upper left: degrees clockwise from
/// up the screen, and above the horizon.
const SUN_AZIMUTH_DEGREES: f32 = -20.0;
const SUN_ELEVATION_DEGREES: f32 = 32.0;
const SUN: f32 = 1.35;
const SKY: f32 = 0.27;
const GROUND: f32 = 0.20;

/// Half the square of the screen the ship is drawn in, which the ship fits
/// in at any heading.
const HALF_SIZE: f64 = 32.0;

pub struct HdShip {
    renderer: Rc<RefCell<SceneRenderer>>,
    model: ModelId,
}

impl Default for HdShip {
    fn default() -> Self {
        Self::new()
    }
}

impl HdShip {
    /// Panics on a broken model: it ships inside the binary, so that is a
    /// build defect.
    pub fn new() -> Self {
        let mut renderer = SceneRenderer::new();
        let model = renderer.add_model(Model::from_glb(SHIP_GLB).expect("ship.glb reads"));
        renderer.set_over_frame(true);
        renderer.set_supersample(3);
        Self {
            renderer: Rc::new(RefCell::new(renderer)),
            model,
        }
    }

    /// Draw the ship over the game surface at `game` (x, y, w, h; y up) with
    /// its hotspot on the pixel at (x, y) of the 640x480 screen, y down.
    /// `heading` is in the art's pictures, 32 to a turn. False, with nothing
    /// drawn, where the window is not drawn by the GPU.
    pub fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        (x, y): (f64, f64),
        heading: f32,
        brightness: f32,
    ) -> bool {
        let (dx, dy, dw, dh) = game;
        let (zoom_x, zoom_y) = (dw / SCREEN_W as f64, dh / SCREEN_H as f64);
        let (wide, high) = (2.0 * HALF_SIZE * zoom_x, 2.0 * HALF_SIZE * zoom_y);
        self.renderer
            .borrow_mut()
            .set_scene(self.scene(heading, brightness));
        ctx.save();
        ctx.translate(
            dx + (x + 0.5) * zoom_x - wide / 2.0,
            dy + dh - (y + 0.5) * zoom_y - high / 2.0,
        );
        let drawn = paint_scene(ctx, &self.renderer, wide, high);
        ctx.restore();
        drawn
    }

    fn scene(&self, heading: f32, brightness: f32) -> Scene {
        let (up, back) = ELEVATION_DEGREES.to_radians().sin_cos();
        let (sun_up, sun_along) = SUN_ELEVATION_DEGREES.to_radians().sin_cos();
        let (sun_right, sun_ahead) = SUN_AZIMUTH_DEGREES.to_radians().sin_cos();
        // A fade is of the colors on screen, which are the light's to the
        // power of 1/2.2.
        let fade = brightness.max(0.0).powf(2.2);
        let turn = Mat4::from_rotation_z(-heading / turning::FRAMES * TAU);
        Scene {
            camera: Camera {
                eye: Vec3::new(0.0, -back, up) * DISTANCE,
                target: Vec3::ZERO,
                fov_y: 2.0 * (HALF_SIZE as f32 / DISTANCE).atan(),
                near: DISTANCE - 40.0,
                far: DISTANCE + 40.0,
            },
            light: Light {
                sun_direction: Vec3::new(sun_right * sun_along, sun_ahead * sun_along, sun_up),
                sun: Vec3::splat(SUN * fade),
                sky: Vec3::splat(SKY * fade),
                ground: Vec3::splat(GROUND * fade),
            },
            background: Vec3::ZERO,
            instances: vec![Instance::of_model(self.model, turn)],
        }
    }
}
