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
use gfg_scene::{
    paint_scene, Camera, Instance, Light, Model, ModelId, ModelPart, ModelVertex, Scene,
    SceneRenderer,
};
use glam::{Mat4, Vec3};

use crate::game::{SCREEN_H, SCREEN_W};
use crate::play_pictures::NUM_THRUSTS;
use crate::shots::ShotTier;
use crate::turning;

#[path = "hd_shots.rs"]
mod bolts;
#[path = "hd_shield.rs"]
mod shield;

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

/// Half the square of the screen the ship is drawn in, including the full
/// plume with perspective at any heading.
const HALF_SIZE: f64 = 36.0;

/// Integrate the light in thin horizontal slices. The camera always looks
/// down at 45.8 degrees, so no slice is seen edge on, even mid-turn.
/// Each fragment is depth tested against the actual engine and fins.
fn plume() -> Model {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for layer in -6..=6 {
        let z = layer as f32 * 0.5;
        let first = vertices.len() as u16;
        for (x, y) in [(-3.5, -15.0), (3.5, -15.0), (3.5, 1.4), (-3.5, 1.4)] {
            vertices.push(ModelVertex {
                position: [x, y, z],
                normal: [0.0, 0.0, 1.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                ..Default::default()
            });
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    Model {
        parts: vec![ModelPart {
            vertices,
            indices,
            material: Default::default(),
        }],
        textures: Vec::new(),
    }
}

/// Visual state sampled from the game. The shield phase is in turns.
#[derive(Clone, Copy, Default)]
pub struct ShipEffects {
    pub thrust: Option<usize>,
    pub shield_phase: Option<f32>,
    /// Most recent volley and its age in simulation beats.
    pub shot: Option<(ShotTier, f32)>,
}

pub struct HdShip {
    renderer: Rc<RefCell<SceneRenderer>>,
    model: ModelId,
    plume: ModelId,
    shield: ModelId,
    ports: [Vec3; 4],
    guns: [Vec3; 2],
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
        let mut renderer = SceneRenderer::with_model_lighting(concat!(
            include_str!("hd_flash.wgsl"),
            include_str!("hd_ship.wgsl")
        ));
        let model = renderer.add_model(Model::from_glb(SHIP_GLB).expect("ship.glb reads"));
        let plume = renderer.add_additive_model(plume(), "fs_thrust");
        let guns: [[f32; 3]; 2] =
            serde_json::from_str(include_str!("../../assets/models/muzzles.json"))
                .expect("two gun muzzles exported with ship.glb");
        let ports: [[f32; 3]; 4] =
            serde_json::from_str(include_str!("../../assets/models/exhaust.json"))
                .expect("four engine outlets exported with ship.glb");
        let ports = ports.map(Vec3::from_array);
        let guns = guns.map(Vec3::from_array);
        let shield = renderer.add_additive_model(shield::shell(&ports, &guns), "fs_shield");
        renderer.set_over_frame(true);
        renderer.set_supersample(3);
        Self {
            renderer: Rc::new(RefCell::new(renderer)),
            model,
            plume,
            shield,
            ports,
            guns,
        }
    }

    pub(crate) fn target(
        &self,
        targets: &mut crate::hd_blast::Targets,
        at: Vec3,
        heading: f32,
        scale: f32,
        shield: bool,
    ) {
        let pose = Mat4::from_translation(at)
            * Mat4::from_scale(Vec3::splat(scale))
            * Mat4::from_rotation_x(ELEVATION_DEGREES.to_radians() - std::f32::consts::FRAC_PI_2)
            * Mat4::from_rotation_z(-heading / turning::FRAMES * TAU);
        targets.ship(pose, shield, |field| {
            self.renderer
                .borrow()
                .model(if field { self.shield } else { self.model })
                .unwrap()
                .clone()
        });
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
        effects: ShipEffects,
    ) -> bool {
        self.paint_pose(
            ctx,
            game,
            (x, y),
            heading,
            brightness,
            effects,
            Mat4::IDENTITY,
            Default::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_pose(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        (x, y): (f64, f64),
        heading: f32,
        brightness: f32,
        effects: ShipEffects,
        pose: Mat4,
        lights: crate::hd_blast::Uniforms,
    ) -> bool {
        let (dx, dy, dw, dh) = game;
        let (zoom_x, zoom_y) = (dw / SCREEN_W as f64, dh / SCREEN_H as f64);
        let (wide, high) = (2.0 * HALF_SIZE * zoom_x, 2.0 * HALF_SIZE * zoom_y);
        {
            let mut renderer = self.renderer.borrow_mut();
            // Negative phase disables the field. Keep the other three
            // channels free for the shot light, even with the shield down.
            let phase = effects.shield_phase.map_or(-1.0, |p| p.rem_euclid(1.0));
            let light = effects.shot.map_or(Vec3::ZERO, |(tier, age)| {
                bolts::tint(tier) * (1.0 - age / 4.0).clamp(0.0, 1.0)
            });
            renderer.set_model_effects(lights);
            renderer.set_model_params([phase, light.x, light.y, light.z]);
            let mut scene = self.scene(heading, brightness, effects);
            for instance in &mut scene.instances {
                instance.model = pose * instance.model;
            }
            renderer.set_scene(scene);
        }
        ctx.save();
        ctx.translate(
            dx + (x + 0.5) * zoom_x - wide / 2.0,
            dy + dh - (y + 0.5) * zoom_y - high / 2.0,
        );
        let drawn = paint_scene(ctx, &self.renderer, wide, high);
        ctx.restore();
        drawn
    }

    fn scene(&self, heading: f32, brightness: f32, effects: ShipEffects) -> Scene {
        let (up, back) = ELEVATION_DEGREES.to_radians().sin_cos();
        let (sun_up, sun_along) = SUN_ELEVATION_DEGREES.to_radians().sin_cos();
        let (sun_right, sun_ahead) = SUN_AZIMUTH_DEGREES.to_radians().sin_cos();
        // A fade is of the colors on screen, which are the light's to the
        // power of 1/2.2.
        let fade = brightness.max(0.0).powf(2.2);
        let turn = Mat4::from_rotation_z(-heading / turning::FRAMES * TAU);
        let muzzle_flash = effects
            .shot
            .map_or(0.0, |(_, age)| (1.0 - age / 2.0).max(0.0));
        let mut instances = Vec::with_capacity(
            1 + usize::from(effects.shield_phase.is_some())
                + 2 * usize::from(muzzle_flash > 0.0)
                + self.ports.len() * usize::from(effects.thrust.is_some()),
        );
        instances.push(Instance::of_model(self.model, turn));
        if effects.shield_phase.is_some() {
            let field = Instance::new(self.shield, turn, Vec3::splat(fade)).without_outline();
            instances.push(field);
        }
        if muzzle_flash > 0.0 {
            for &gun in &self.guns {
                let transform = turn
                    * Mat4::from_translation(gun)
                    * Mat4::from_scale(Vec3::new(0.42, -0.34, 0.42));
                // The muzzle flash uses the same slices as the jets.
                instances.push(
                    Instance::new(
                        self.plume,
                        transform,
                        Vec3::new(fade * muzzle_flash, 0.0, 0.0),
                    )
                    .without_outline(),
                );
            }
        }
        if let Some(frame) = effects.thrust {
            for (index, port) in self.ports.iter().enumerate() {
                // Stagger the jets without consuming simulation randomness.
                // The effect shader uses the instance glow channel as phase.
                let phase = ((frame + index * 2) % NUM_THRUSTS) as f32 / NUM_THRUSTS as f32;
                instances.push(
                    Instance::new(
                        self.plume,
                        turn * Mat4::from_translation(*port),
                        Vec3::splat(fade),
                    )
                    .glowing(phase)
                    .without_outline(),
                );
            }
        }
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
            instances,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_jets_stay_on_the_bell_rims_through_a_turn() {
        let ship = HdShip::new();
        let renderer = ship.renderer.borrow();
        let hull = renderer.model(ship.model).unwrap();
        for (i, &port) in ship.ports.iter().enumerate() {
            assert!(ship.ports[..i]
                .iter()
                .all(|other| other.distance(port) > 3.0));
            // Check the exported locations against the GLB, not just each other.
            let rim = hull
                .parts
                .iter()
                .flat_map(|part| &part.vertices)
                .map(|v| Vec3::from_array(v.position) - port)
                .filter(|p| p.y.abs() < 0.001 && (p.length() - 1.44).abs() < 0.02)
                .count();
            assert!(rim >= 32, "missing engine ring at {port:?}");
        }
        for step in 0..128 {
            let heading = step as f32 * 0.25;
            assert_eq!(
                ship.scene(heading, 1.0, ShipEffects::default())
                    .instances
                    .len(),
                1
            );
            let scene = ship.scene(
                heading,
                1.0,
                ShipEffects {
                    thrust: Some(step % NUM_THRUSTS),
                    shield_phase: None,
                    shot: None,
                },
            );
            let hull = scene.instances[0].model;
            assert_eq!(scene.instances.len(), 5);
            for (jet, port) in scene.instances[1..].iter().zip(ship.ports) {
                let local = hull.inverse() * jet.model;
                assert!(local.transform_point3(Vec3::ZERO).distance(port) < 0.0001);
                assert!(local.transform_vector3(Vec3::NEG_Y).distance(Vec3::NEG_Y) < 0.0001);
            }
        }
    }
}
