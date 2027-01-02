//! Project the muzzle rings with the ship camera. Each paired discharge
//! converges onto one simulation shot so replays and damage stay identical.
use super::{HdShip, DISTANCE, ELEVATION_DEGREES, SCREEN_H, SCREEN_W, TAU};
use crate::{
    shots::{Launch, ShotTier, Shots, SPAWN_LEAD},
    smooth::clip_to,
    sprite::Sprite,
    turning,
    virtual_frame::VirtualFrame,
};
use agg_gui::{
    draw_ctx::{DrawCtx, ImageSampling},
    CompOp,
};
use glam::{Mat4, Vec2, Vec3};
use std::sync::{Arc, OnceLock};

const JOIN: f32 = 6.0;

fn project(gun: Vec3, heading: f32) -> Vec2 {
    let p = Mat4::from_rotation_z(-heading / turning::FRAMES * TAU).transform_point3(gun);
    let (up, back) = ELEVATION_DEGREES.to_radians().sin_cos();
    Vec2::new(p.x, -up * p.y - back * p.z) * (DISTANCE / (DISTANCE + back * p.y - up * p.z))
}

// Ease out the difference between the 3D barrel and the 2D launch
// position. The ship's inherited velocity is already in the shot position.
fn offset(muzzle: Vec2, launch: Launch, age: f32) -> Vec2 {
    let u = (age / JOIN).clamp(0.0, 1.0);
    (muzzle - launch.velocity * SPAWN_LEAD) * (1.0 - u * u * (3.0 - 2.0 * u))
}

impl HdShip {
    pub(crate) fn muzzle_offsets(&self, heading: f32) -> [Vec2; 2] {
        self.guns.map(|gun| project(gun, heading))
    }

    pub fn paint_shots(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        world: &VirtualFrame,
        shots: &Shots,
        ship: &Sprite,
        ahead: f32,
    ) {
        let (dx, dy, w, h) = game;
        ctx.save();
        clip_to(ctx, game, &world.on_screen_rect);
        ctx.translate(dx, dy + h);
        ctx.scale(w / SCREEN_W as f64, -h / SCREEN_H as f64);
        ctx.set_blend_mode(CompOp::Plus);
        for (s, beats, launch, tier) in shots.live_launches() {
            let age = beats as f32 + ahead;
            let (x, y) = world.map_to_screen(s.x_pos as i32, s.y_pos as i32);
            let mut center = Vec2::new(x as f32 + s.x_pos.fract(), y as f32 + s.y_pos.fract())
                + Vec2::splat(0.5);
            let mut heading = launch.heading;
            if beats == 0 {
                // The hull is pixel snapped and still finishing this turn.
                let (sx, sy) = world.map_to_screen(ship.x_pos as i32, ship.y_pos as i32);
                center = Vec2::new(sx as f32, sy as f32)
                    + Vec2::splat(0.5)
                    + launch.velocity * SPAWN_LEAD;
                heading = turning::shown(ship, ahead);
            }
            let speed = Vec2::new(s.x_delta - ship.x_delta, s.y_delta - ship.y_delta);
            center += speed * ahead;
            let length = age.clamp(0.2, 0.95);
            for (i, &gun) in self.guns.iter().enumerate() {
                // The outer spread rounds leave their respective barrels.
                if (launch.spread < 0 && i == 1)
                    || (launch.spread > 0 && i == 0)
                    || (launch.spread == 0 && i == 1 && age >= JOIN + length)
                {
                    continue;
                }
                let muzzle = project(gun, heading);
                let head = center + offset(muzzle, launch, age);
                let tail = center - length * launch.velocity + offset(muzzle, launch, age - length);
                bolt(ctx, tail, head, tier);
            }
        }
        ctx.restore();
    }
}

// Bake a white-hot core, a tapered ion trail and a broader halo once
// per weapon. One additive quad per bolt, even during rapid spread fire.
const W: u32 = 192;
const H: u32 = 128;
fn plasma(tint: Vec3) -> Arc<Vec<u8>> {
    let mut pixels = Vec::with_capacity((W * H * 4) as usize);
    for row in 0..H {
        for col in 0..W {
            let x = (col as f32 + 0.5) / 8.0 - 16.0;
            let y = (row as f32 + 0.5) / 8.0 - 8.0;
            let trail = (-x).max(0.0);
            let front = x.max(0.0);
            let d = front * front + y * y;
            let core = (-d * 3.4 - trail * trail * 0.085).exp();
            let sheath = (-d * 0.72 - trail * trail * 0.044).exp();
            let halo = (-d * 0.095 - trail * trail * 0.026).exp();
            let rgb = Vec3::splat(1.55 * core) + tint * (1.23 * sheath + 0.34 * halo);
            let alpha = rgb.max_element().min(1.0);
            pixels.extend((rgb * (255.0 / alpha)).to_array().map(|v| v as u8));
            pixels.push((255.0 * alpha) as u8);
        }
    }
    Arc::new(pixels)
}

// The bolt texture, flash and both receiving surfaces share one palette.
// Peak channel = 1 so the shader can recover the fade from the RGB light.
pub(super) fn tint(tier: ShotTier) -> Vec3 {
    match tier {
        ShotTier::Normal => Vec3::new(0.04, 0.64, 1.0),
        ShotTier::Power => Vec3::new(1.0, 0.045, 0.095),
        ShotTier::Super => Vec3::new(1.0, 0.54, 0.015),
        ShotTier::Hk => Vec3::ZERO,
    }
}

fn bolt(ctx: &mut dyn DrawCtx, tail: Vec2, head: Vec2, tier: ShotTier) {
    static BLUE: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    static RED: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    static GOLD: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    let (cache, size): (_, f64) = match tier {
        ShotTier::Normal => (&BLUE, 1.0),
        ShotTier::Power => (&RED, 1.35),
        ShotTier::Super => (&GOLD, 1.6),
        ShotTier::Hk => return,
    };
    let image = cache.get_or_init(|| plasma(tint(tier)));
    let axis = head - tail;
    let stretch = (axis.length() as f64 / 8.0).max(0.48) * size.sqrt();
    ctx.save();
    ctx.translate(head.x as f64, head.y as f64);
    ctx.rotate(axis.to_angle() as f64);
    ctx.draw_image_rgba_arc_sampled(
        image,
        W,
        H,
        -16.0 * stretch,
        -8.0 * size,
        24.0 * stretch,
        16.0 * size,
        ImageSampling::Smooth,
    );
    ctx.restore();
}

#[cfg(test)]
mod tests {
    use super::super::{ShipEffects, HALF_SIZE};
    use super::*;
    use crate::{events::Events, sequence};

    #[test]
    fn twin_bolts_start_at_the_rendered_flashes_and_join_the_simulated_shot() {
        let model = HdShip::new();
        let mut ship = Sprite::new();
        ship.x_delta = 3.5;
        ship.y_delta = -1.25;
        let mut shots = Shots::new(sequence::shot01(), ShotTier::Normal, 3);
        let mut events = Events::new();
        for step in 0..128 {
            ship.cur_frame = step as f32 * 0.25;
            let scene = model.scene(
                ship.cur_frame,
                1.0,
                ShipEffects {
                    shot: Some((ShotTier::Normal, 0.0)),
                    ..Default::default()
                },
            );
            shots.reset();
            assert!(shots.fire(&ship, true, &mut events));
            assert_eq!(
                shots
                    .live_launches()
                    .map(|(_, _, l, _)| l.spread)
                    .collect::<Vec<_>>(),
                [0, -15, 15]
            );
            for (s, _, launch, _) in shots.live_launches() {
                let start = Vec2::new(s.x_pos, s.y_pos);
                for (&gun, flash) in model.guns.iter().zip(&scene.instances[1..]) {
                    let p = (scene.camera.view_proj(1.0) * flash.model).project_point3(Vec3::ZERO);
                    let expected = Vec2::new(p.x, -p.y) * HALF_SIZE as f32;
                    let muzzle = project(gun, launch.heading);
                    assert!((start + offset(muzzle, launch, 0.0)).distance(expected) < 0.001);
                    assert_eq!(offset(muzzle, launch, JOIN), Vec2::ZERO);
                }
            }
        }
    }
}
