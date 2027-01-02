//! Models that share one view of the playfield. One depth interval per
//! object preserves the order of the 1997 blits even where hulls overlap.
use crate::{
    game::{SCREEN_H, SCREEN_W},
    rect::Rect,
    smooth::clip_to,
};
use agg_gui::draw_ctx::DrawCtx;
use gfg_scene::{paint_scene, Camera, Instance, Light, Model, ModelId, Scene, SceneRenderer};
use gfg_scene::{ModelPart, ModelVertex};
use glam::{Mat4, Vec3};
use std::{
    cell::RefCell,
    f32::consts::{FRAC_PI_2, TAU},
    rc::Rc,
};

/// HD motion uses continuous game beats. Legacy frames and collision masks
/// still advance at the simulation rate.
pub const SHIELD_RATE: f32 = 0.22;

pub fn gloop_phase(beats: f32, slot: usize) -> f32 {
    let seed = slot as f32;
    beats * (0.29 + 0.115 * (seed * 2.39996).sin()) + seed * 11.73
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Hunter,
    Bomber,
    Fast,
    Gloop,
    Spike,
    Razor,
    Speaker,
    Shield,
    Rapid,
    Guitar,
    Power,
    Super,
    Spread,
    Life,
}
#[derive(Clone, Copy)]
pub struct Object {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub frame: f32,
    pub variant: usize,
}

impl Object {
    pub(crate) fn transform(self) -> Mat4 {
        use Kind::*;
        let turn = TAU * self.frame;

        let x = Mat4::from_rotation_x;

        let z = Mat4::from_rotation_z;
        let scale = |s| Mat4::from_scale(Vec3::splat(s));
        match self.kind {
            Hunter | Bomber | Fast => {
                let (elevation, cx, cy) = match self.kind {
                    Hunter => (56.8_f32, -0.31, -0.09),
                    Bomber => (44.9, -0.06, 0.65),
                    _ => (45.1, -0.14, -0.26),
                };
                Mat4::from_translation(Vec3::new(cx, -cy, 0.0))
                    * x((elevation - 90.).to_radians())
                    * z(-turn / 32.)
            }
            Gloop => scale(
                24.0 * match self.variant {
                    3 => 0.7,
                    4 => 0.35,
                    _ => 1.0,
                },
            ),
            Life => scale(0.68) * x(-0.52) * z(-turn / 32.0),
            _ => Mat4::IDENTITY,
        }
    }
    // Fleet shaders use the instance color channels for the model tag,
    // fractional animation frame and palette variant. Life uses normal tinting.
    fn color(self) -> Vec3 {
        use Kind::*;
        let code = match self.kind {
            Hunter => 10.,
            Bomber => 11.,
            Fast => 12.,
            Rapid => 13.,
            Spread => 14.,
            Shield => 15.,
            Speaker => 16.,
            Guitar => 17.,
            Power => 18.,
            Super => 19.,
            Spike => 20.,
            Razor if self.variant == 1 => 22.,
            Razor => 21.,
            Gloop => 100.,
            Life => return Vec3::splat(1.28),
        };
        Vec3::new(code, self.frame, self.variant as f32)
    }
}

pub struct Fleet {
    renderer: Rc<RefCell<SceneRenderer>>,
    aura: ModelId,
    glass: ModelId,
    ids: RefCell<[Option<ModelId>; 14]>,
}

impl Default for Fleet {
    fn default() -> Self {
        let mut renderer = SceneRenderer::with_model_lighting(concat!(
            include_str!("hd_flash.wgsl"),
            include_str!("cage_keys.wgsl"),
            include_str!("fleet_motion.wgsl"),
            include_str!("fleet_surface.wgsl"),
            include_str!("speaker.wgsl"),
            include_str!("gloop_keys.wgsl"),
            include_str!("gloop.wgsl"),
            include_str!("hd_fleet.wgsl")
        ));
        renderer.set_over_frame(true);
        let vertices = [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]]
            .map(|position| ModelVertex {
                position,
                normal: [0., 0., 1.],
                tangent: [1., 0., 0., 1.],
                ..Default::default()
            })
            .to_vec();
        let quad = || Model {
            parts: vec![ModelPart {
                vertices: vertices.clone(),
                indices: vec![0, 1, 2, 0, 2, 3],
                material: Default::default(),
            }],
            textures: vec![],
        };
        let aura = renderer.add_additive_model(quad(), "fs_aura");
        let mut ids = [None; 14];
        ids[Kind::Gloop as usize] = Some(renderer.add_model(quad()));
        Self {
            aura,
            glass: renderer.add_model(quad()),
            renderer: Rc::new(RefCell::new(renderer)),
            ids: RefCell::new(ids),
        }
    }
}

impl Kind {
    pub(crate) fn file(self) -> &'static [u8] {
        match self {
            Self::Hunter => include_bytes!("../../assets/models/hk.glb"),
            Self::Bomber => include_bytes!("../../assets/models/bomber.glb"),
            Self::Fast => include_bytes!("../../assets/models/fastdeth.glb"),
            Self::Gloop => unreachable!("procedural field"),
            Self::Spike => include_bytes!("../../assets/models/spkball.glb"),
            Self::Razor => include_bytes!("../../assets/models/bombg.glb"),
            Self::Speaker => include_bytes!("../../assets/models/speak.glb"),
            Self::Shield => include_bytes!("../../assets/models/pows.glb"),
            Self::Rapid => include_bytes!("../../assets/models/rapid.glb"),
            Self::Guitar => include_bytes!("../../assets/models/health.glb"),
            Self::Power => include_bytes!("../../assets/models/gun01.glb"),
            Self::Super => include_bytes!("../../assets/models/gun02.glb"),
            Self::Spread => include_bytes!("../../assets/models/spred.glb"),
            Self::Life => include_bytes!("../../assets/models/ship.glb"),
        }
    }
}

impl Fleet {
    pub fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        objects: impl IntoIterator<Item = Object>,
        brightness: f32,
    ) -> bool {
        self.paint_with_pose(
            ctx,
            game,
            area,
            objects,
            brightness,
            Mat4::IDENTITY,
            Default::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_with_pose(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        objects: impl IntoIterator<Item = Object>,
        brightness: f32,
        pose: Mat4,
        lights: crate::hd_blast::Uniforms,
    ) -> bool {
        let (dx, dy, w, h) = game;
        let mut instances = Vec::new();
        let upright = Mat4::from_rotation_x(FRAC_PI_2);
        let distance = 50000.0;
        let half_w = SCREEN_W as f32 / 2.0;
        let half_h = SCREEN_H as f32 / 2.0;
        for object in objects {
            let x = object.x + 0.5 - half_w;
            let y = half_h - object.y - 0.5;
            if x.abs() > half_w + 60.0 || y.abs() > half_h + 60.0 {
                continue;
            }
            let z = instances.len() as f32 * 120.0;
            let lens = 1.0 - z / distance;
            let place = Mat4::from_translation(Vec3::new(x * lens, y * lens, z))
                * Mat4::from_scale(Vec3::splat(lens));
            let zoom = Mat4::from_scale(Vec3::splat(pose.x_axis.truncate().length()));
            let id = *self.ids.borrow_mut()[object.kind as usize].get_or_insert_with(|| {
                let mut model = Model::from_glb(object.kind.file()).expect("fleet GLB");
                if !matches!(object.kind, Kind::Life) {
                    // Fleet emitters respond to the same scene fade as reflective parts.
                    for part in &mut model.parts {
                        part.material.emissive = [0.; 3];
                    }
                }
                self.renderer.borrow_mut().add_model(model)
            });
            let instance = Instance::new(
                id,
                upright * place * pose * object.transform(),
                object.color(),
            );
            if matches!(object.kind, Kind::Life) {
                let back = upright
                    * place
                    * zoom
                    * Mat4::from_translation(Vec3::new(0.28, 0.41, -22.))
                    * Mat4::from_scale(Vec3::splat(19.32));
                instances.push(Instance::new(self.glass, back, Vec3::new(90., 0., 0.)));
            }
            instances.push(instance);
            if matches!(object.kind, Kind::Life | Kind::Shield) {
                let radius = if matches!(object.kind, Kind::Life) {
                    20.0
                } else {
                    25.0
                };
                let transform = upright
                    * place
                    * zoom
                    * Mat4::from_translation(Vec3::Z * 22.)
                    * Mat4::from_scale(Vec3::splat(radius));
                let code = if matches!(object.kind, Kind::Life) {
                    1.0
                } else {
                    0.0
                };
                instances.push(
                    Instance::new(
                        self.aura,
                        transform,
                        Vec3::new(code, object.frame, brightness),
                    )
                    .without_outline(),
                );
            }
        }
        if instances.is_empty() {
            return true;
        }
        let fade = brightness.max(0.0).powf(2.2);
        let scene = Scene {
            camera: Camera {
                eye: upright.transform_point3(Vec3::Z * distance),
                target: Vec3::ZERO,
                fov_y: 2.0 * (half_h / distance).atan(),
                near: distance - instances.len() as f32 * 120.0,
                far: distance + 120.0,
            },
            light: Light {
                sun_direction: upright.transform_vector3(Vec3::new(-0.74, 0.48, 0.47).normalize()),
                sun: Vec3::splat(fade),
                sky: Vec3::splat(0.33 * fade),
                ground: Vec3::splat(0.12 * fade),
            },
            background: Vec3::ZERO,
            instances,
        };
        let t = ctx.transform();
        let mut renderer = self.renderer.borrow_mut();
        renderer.set_supersample(if w * h * (t.sx * t.sy - t.shx * t.shy).abs() > 4e6 {
            1
        } else {
            2
        });
        renderer.set_model_effects(lights);
        renderer.set_scene(scene);
        drop(renderer);
        ctx.save();
        clip_to(ctx, game, area);
        ctx.translate(dx, dy);
        let drawn = paint_scene(ctx, &self.renderer, w, h);
        ctx.restore();
        drawn
    }
}
