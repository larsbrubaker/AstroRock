//! Fire behind the solids, individually depth-checked sparks in front. Particle motion uses
//! the sprite's age and a stable seed, independent of replay randomness.
use crate::{explosion::BlastKind, rect::Rect, smooth, sprite::Sprite};
use agg_gui::draw_ctx::DrawCtx;
use gfg_scene::{
    paint_scene, Camera, Instance, Light, Model, ModelId, ModelPart, ModelVertex, Scene,
    SceneRenderer,
};
use glam::{Mat4, Vec3};
use std::{cell::RefCell, rc::Rc};

#[path = "hd_contacts.rs"]
mod contacts;
pub(crate) use contacts::{center, Effects, Targets, Uniforms};
pub(crate) struct Blasts {
    history: RefCell<contacts::History>,
    fire: Layer,
    sparks: Layer,
}

// The window queues both layers, each needs its own scene until submission.
struct Layer {
    renderer: Rc<RefCell<SceneRenderer>>,
    id: ModelId,
    chip: ModelId,
}

impl Default for Blasts {
    fn default() -> Self {
        Self {
            history: Default::default(),
            fire: Layer::new(true),
            sparks: Layer::new(false),
        }
    }
}

impl Layer {
    fn new(fire: bool) -> Self {
        let mut renderer = SceneRenderer::with_model_lighting(include_str!("hd_blast.wgsl"));
        renderer.set_over_frame(true);
        let vertices = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
            .map(|[x, y]| ModelVertex {
                position: [x, y, 0.],
                normal: [0., 0., 1.],
                tangent: [1., 0., 0., 1.],
                ..Default::default()
            })
            .to_vec();
        let indices = vec![0, 1, 2, 0, 2, 3];
        let id = renderer.add_additive_model(
            Model {
                parts: vec![ModelPart {
                    vertices,
                    indices,
                    material: gfg_scene::Material {
                        base_color_texture: fire.then_some(0),
                        ..Default::default()
                    },
                }],
                textures: if fire {
                    vec![
                        gfg_scene::decode_png(include_bytes!("../../assets/models/pyro.png"))
                            .unwrap(),
                    ]
                } else {
                    vec![]
                },
            },
            "fs_blast",
        );
        let chip = if fire {
            id
        } else {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            let edge = [
                Vec3::new(1.2, 0.08, 0.06),
                Vec3::new(0.17, 0.86, 0.11),
                Vec3::new(-0.92, 0.26, -0.12),
                Vec3::new(-0.83, -0.46, 0.12),
                Vec3::new(0.58, -0.6, -0.06),
            ];
            for j in 0..5 {
                let (a, b) = (edge[j], edge[(j + 1) % 5]);
                for tri in [
                    [a, b, Vec3::new(-0.24, 0.07, 0.52)],
                    [b, a, Vec3::new(0.34, -0.18, -0.56)],
                ] {
                    let normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize();
                    for p in tri {
                        indices.push(vertices.len() as u16);
                        vertices.push(ModelVertex {
                            position: p.to_array(),
                            normal: normal.to_array(),
                            tangent: normal.any_orthonormal_vector().extend(1.).to_array(),
                            ..Default::default()
                        });
                    }
                }
            }
            renderer.add_additive_model(
                Model {
                    parts: vec![ModelPart {
                        vertices,
                        indices,
                        material: Default::default(),
                    }],
                    textures: vec![],
                },
                "fs_chip",
            )
        };
        Self {
            chip,
            renderer: Rc::new(RefCell::new(renderer)),
            id,
        }
    }
}

pub(crate) struct Blast {
    pub slot: usize,
    pub kind: BlastKind,
    pub center: (f32, f32),
    pub age: f32,
    pub seed: f32,
    pub large: bool,
}

impl Blast {
    fn radius(&self) -> f32 {
        if self.kind == BlastKind::Impact {
            24.
        } else if self.large {
            70.
        } else {
            35.
        }
    }
    pub fn at(
        s: &Sprite,
        slot: usize,
        (kind, serial): (BlastKind, u32),
        center: (f32, f32),
        ahead: f32,
    ) -> Self {
        let duration = s.sequence().expect("active blast").num_frames as f32;
        // Independent of camera position and gameplay RNG, even on repeated hits.
        let seed = contacts::random(0., serial) * 19.;
        Self {
            kind,
            slot,
            center,
            age: ((s.cur_frame + ahead) / duration).clamp(0., 1.),
            seed,
            large: slot == 0,
        }
    }
}

impl Blasts {
    pub fn simulate(&self, blasts: &[Blast], targets: &Targets, wrap: bool) -> Effects {
        self.history.borrow_mut().step(blasts, targets, wrap)
    }

    pub fn fire(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        blasts: &[Blast],
        brightness: f32,
        wrap: bool,
    ) -> bool {
        let mut instances = Vec::new();
        let upright = Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let offsets = if wrap { -1..=1 } else { 0..=0 };
        for blast in blasts {
            let radius = blast.radius();
            let rand = |n| contacts::random(blast.seed, n);
            let (size, rate) = match blast.kind {
                BlastKind::Ship => (0.86, 1.),
                BlastKind::Rock => (0.60, 72. / 47.),
                BlastKind::Impact => (0.50, 1.75),
            };
            let t = blast.age;
            if t >= 1. {
                continue;
            }
            let phase = (t * rate).min(1.);
            let age = phase + phase * (1. - phase) * (rand(901) - 0.5) * 0.44;
            let scale = radius * size * (0.92 + 0.16 * rand(902));
            let stretch = 0.90 + 0.20 * rand(903);
            let variant = (rand(904) * 3.).floor().min(2.);
            for j in offsets.clone() {
                for i in offsets.clone() {
                    let x = blast.center.0 + 0.5 + 640. * i as f32 - 320.;
                    let y = 240. - blast.center.1 - 0.5 + 480. * j as f32;
                    if x.abs() > 320. + radius || y.abs() > 240. + radius {
                        continue;
                    }
                    let pose = upright * Mat4::from_translation(Vec3::new(x, y, 0.));
                    let mut emit = |model, age, layer| {
                        instances.push(
                            Instance::new(
                                self.fire.id,
                                model,
                                Vec3::new(age, layer, brightness.max(0.).powf(2.2)),
                            )
                            .without_outline(),
                        );
                    };
                    if t < 0.4 {
                        emit(pose * Mat4::from_scale(Vec3::splat(radius)), t, -3.);
                    }
                    if age < 1. {
                        let plume = pose
                            * Mat4::from_rotation_z(blast.seed + 0.24)
                            * Mat4::from_scale(Vec3::new(scale * stretch, scale / stretch, 1.));
                        emit(plume, age, variant);
                    }
                }
            }
        }
        self.fire.paint(ctx, game, area, instances)
    }

    pub fn sparks(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        fx: &Effects,
        brightness: f32,
        wrap: bool,
    ) -> bool {
        let mut instances = Vec::new();
        let upright = Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let offsets = if wrap { -1..=1 } else { 0..=0 };
        for spark in &fx.streaks {
            let axis = spark.axis;
            if axis.length_squared() < 1e-6 {
                continue;
            }
            let perpendicular = axis.normalize().perp() * spark.width;
            let basis = Mat4::from_cols(
                axis.extend(0.).extend(0.),
                perpendicular.extend(0.).extend(0.),
                Vec3::Z.extend(0.),
                glam::Vec4::W,
            );
            for j in offsets.clone() {
                for i in offsets.clone() {
                    let x = spark.pos.x + 640. * i as f32;
                    let y = spark.pos.y + 480. * j as f32;
                    if x.abs() > 340. || y.abs() > 260. {
                        continue;
                    }
                    if spark.fragment {
                        let a = spark.age;
                        let spin = spark.spin + a * (3.2 + spark.spin * 1.72);
                        let scale = spark.width * 2.9 * (1. - a * 0.32);
                        let model = upright
                            * Mat4::from_translation(Vec3::new(x, y, 0.))
                            * Mat4::from_rotation_z(spin)
                            * Mat4::from_rotation_x(spin * 1.6)
                            * Mat4::from_rotation_y(2. * spark.spin - spin * 0.6)
                            * Mat4::from_scale(Vec3::new(
                                scale * 1.47,
                                scale * (0.91 + 0.36 * spark.spin.sin()),
                                scale,
                            ));
                        let dir = spark.axis.normalize_or_zero();
                        instances.push(
                            Instance::new(self.sparks.chip, model, Vec3::new(a, dir.x, dir.y))
                                .glowing(brightness.max(0.).powf(2.2))
                                .without_outline(),
                        );
                        continue;
                    }
                    let model = upright * Mat4::from_translation(Vec3::new(x, y, 0.)) * basis;
                    // Negative seed distinguishes a streak from a fireball.
                    let kind = if spark.bounced { -2. } else { -1. };
                    instances.push(
                        Instance::new(
                            self.sparks.id,
                            model,
                            Vec3::new(spark.age, kind, brightness.max(0.).powf(2.2)),
                        )
                        .without_outline(),
                    );
                }
            }
        }
        self.sparks.paint(ctx, game, area, instances)
    }
}

impl Layer {
    fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        instances: Vec<Instance>,
    ) -> bool {
        if instances.is_empty() {
            return true;
        }
        self.renderer.borrow_mut().set_scene(Scene {
            camera: Camera {
                eye: Vec3::NEG_Y * 1000.,
                target: Vec3::ZERO,
                fov_y: 2. * 0.24_f32.atan(),
                near: 950.,
                far: 1050.,
            },
            light: Light {
                sun_direction: Vec3::Z,
                sun: Vec3::ONE,
                sky: Vec3::ZERO,
                ground: Vec3::ZERO,
            },
            background: Vec3::ZERO,
            instances,
        });
        ctx.save();
        smooth::clip_to(ctx, game, area);
        ctx.translate(game.0, game.1);
        let drawn = paint_scene(ctx, &self.renderer, game.2, game.3);
        ctx.restore();
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets, sequence};
    use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};

    #[test]
    #[ignore = "requires GPU"]
    fn hd_blast_variations() {
        let gpu = HeadlessGpu::shared().unwrap();
        let renderer = Blasts::default();
        let mut output = std::env::var_os("ASTROROCK_HD_REVIEW").map(|path| {
            let file = std::fs::File::create(std::path::PathBuf::from(path).join("variations.png"))
                .unwrap();
            let mut encoder = png::Encoder::new(file, 840, 560);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_animated(75, 0).unwrap();
            encoder.set_frame_delay(1, 60).unwrap();
            encoder.write_header().unwrap()
        });
        // Seeds chosen to show each simulation once per row at the same age.
        for beat in 0..75 {
            let mut frame = HeadlessFrame::new(gpu, 840, 560);
            frame
                .try_render(agg_gui::Color::rgba(0., 0., 0., 1.), |ctx| {
                    let bursts: Vec<_> = [2., 5., 1., 7., 8., 10.]
                        .into_iter()
                        .enumerate()
                        .map(|(slot, seed)| Blast {
                            slot,
                            seed,
                            large: true,
                            kind: if slot < 3 {
                                BlastKind::Ship
                            } else {
                                BlastKind::Rock
                            },
                            center: (
                                69.5 + 140. * (slot % 3) as f32,
                                69.5 + 140. * (slot / 3) as f32,
                            ),
                            age: (beat as f32 / 50.).min(1.),
                        })
                        .collect();
                    let fx = renderer.simulate(&bursts, &Targets::default(), false);
                    let game = (0., -400., 1280., 960.);
                    let area = Rect::new(0, 0, 640, 480);
                    assert!(renderer.fire(ctx, game, &area, &bursts, 1., false));
                    assert!(renderer.sparks(ctx, game, &area, &fx, 1., false));
                })
                .unwrap();
            let pixels = frame.read_rgba().unwrap();
            if beat == 10 {
                for row in pixels.as_chunks::<{ 840 * 280 * 4 }>().0 {
                    for column in 0..3 {
                        assert!(row.as_chunks::<{ 840 * 4 }>().0.iter().any(|line| line
                            [column * 280 * 4..(column + 1) * 280 * 4]
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .any(|p| p[0] > 130)));
                    }
                }
            }
            if let Some(writer) = &mut output {
                writer.write_image_data(&pixels).unwrap();
            }
        }
    }

    #[test]
    #[ignore = "requires GPU"]
    fn hd_blast_comparison() {
        let gpu = HeadlessGpu::shared().unwrap();
        let renderer = Blasts::default();
        let palette = assets::game_palette();
        let sprites = [sequence::explo(), sequence::bg_explo()];
        let mut output = std::env::var_os("ASTROROCK_HD_REVIEW").map(|path| {
            let file =
                std::fs::File::create(std::path::PathBuf::from(path).join("blasts.png")).unwrap();
            let mut encoder = png::Encoder::new(file, 560, 480);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_animated(60, 0).unwrap();
            encoder.set_frame_delay(1, 60).unwrap();
            encoder.write_header().unwrap()
        });
        for beat in 0..60 {
            let mut frame = HeadlessFrame::new(gpu, 560, 480);
            frame
                .try_render(agg_gui::Color::rgba(0., 0., 0., 1.), |ctx| {
                    let bursts: Vec<_> = sprites
                        .iter()
                        .enumerate()
                        .map(|(i, seq)| Blast {
                            kind: BlastKind::Ship,
                            slot: i,
                            center: (209.5, 59.5 + 120. * i as f32),
                            age: (beat as f32 * 0.5 / seq.num_frames as f32).min(1.),
                            seed: 3.6 + i as f32,
                            large: i == 1,
                        })
                        .collect();
                    let fx = renderer.simulate(&bursts, &Targets::default(), false);
                    let game = (0., -480., 1280., 960.);
                    let area = Rect::new(0, 0, 640, 480);
                    assert!(renderer.fire(ctx, game, &area, &bursts, 1., false));
                    assert!(renderer.sparks(ctx, game, &area, &fx, 1., false));
                })
                .unwrap();
            let mut pixels = frame.read_rgba().unwrap();
            let light = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|c| c[0] > 80)
                .count();
            if beat < 10 {
                assert!(light > 200, "flash missing at {beat}");
            }
            // Bound white clipping across the two HD blasts. A saturated
            // core used to hide the fire detail for most of the animation.
            if beat >= 4 {
                let white = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| i % 560 >= 280 && p[..3].iter().all(|&v| v >= 245))
                    .count();
                assert!(white < 500, "{white} clipped pixels at {beat}");
            }
            if beat >= 50 {
                assert_eq!(light, 0);
            }
            for (i, seq) in sprites.iter().enumerate() {
                if let Some(art) = seq.frames.get(beat / 2) {
                    for y in 0..art.height {
                        for x in 0..art.width {
                            let index = art.get(x, y);
                            if index == 0 {
                                continue;
                            }
                            let (r, g, b) = palette.color(index);
                            for j in 0..2 {
                                for k in 0..2 {
                                    let row = 120 + 240 * i as i32 + 2 * (y - art.hot_y) + j;
                                    let col = 140 + 2 * (x - art.hot_x) + k;
                                    let start = 4 * (row * 560 + col) as usize;
                                    pixels[start..start + 4].copy_from_slice(&[r, g, b, 255]);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(writer) = &mut output {
                writer.write_image_data(&pixels).unwrap();
            }
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires GPU"]
fn hd_spark_contacts() {
    use crate::{
        hd_fleet::{Fleet, Kind, Object},
        hd_rocks::{HdRocks, Rock},
        hd_ship::{HdShip, ShipEffects},
    };
    use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};
    let gpu = HeadlessGpu::shared().unwrap();
    let ship = HdShip::new();
    let rocks = HdRocks::new();
    let fleet = Fleet::default();
    let renderer = Blasts::default();
    let mut output = std::env::var_os("ASTROROCK_HD_REVIEW").map(|path| {
        let file =
            std::fs::File::create(std::path::PathBuf::from(path).join("contacts.png")).unwrap();
        let mut encoder = png::Encoder::new(file, 800, 600);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_animated(90, 0).unwrap();
        encoder.set_frame_delay(1, 60).unwrap();
        encoder.set_compression(png::Compression::Fast);
        encoder.write_header().unwrap()
    });
    let mut ripples = 0;
    let mut rebounds = 0;
    for k in 0..90 {
        let t = ((k as f32 - 10.) * 0.5).min(28.);
        let bursts: Vec<_> = (0.0..25.)
            .contains(&t)
            .then_some(Blast {
                center: (320., 232.),
                slot: 0,
                age: t / 25.,
                large: true,
                kind: BlastKind::Rock,
                seed: 3.79,
            })
            .into_iter()
            .collect();
        let rock = Rock {
            size: 0,
            x: 278.,
            y: 224.,
            frame: 3. + t * 0.23,
        };
        let hunter = Object {
            kind: Kind::Hunter,
            x: 323.,
            y: 287.,
            frame: 16. + t * 0.18,
            variant: 0,
        };
        let mut targets = Targets::default();
        let at = center(376., 219.);
        ship.target(&mut targets, at, 3., 1., true);
        rocks.target(&mut targets, rock);
        targets.enemy(hunter);
        let fx = renderer.simulate(&bursts, &targets, false);
        if fx.lights[4][3] > 0. {
            ripples += 1;
        }
        rebounds += fx.streaks.iter().filter(|s| s.bounced).count();
        let mut frame = HeadlessFrame::new(gpu, 800, 600);
        let game = (-880., -660., 2560., 1920.);
        let area = Rect::new(0, 0, 640, 480);
        frame
            .try_render(agg_gui::Color::rgba(0.013, 0.016, 0.036, 1.), |ctx| {
                assert!(renderer.fire(ctx, game, &area, &bursts, 1., false));
                assert!(rocks.paint_lit(ctx, game, &area, [rock], 1., fx.lights));
                assert!(fleet.paint_with_pose(
                    ctx,
                    game,
                    &area,
                    [hunter],
                    1.,
                    Mat4::IDENTITY,
                    fx.lights
                ));
                assert!(renderer.sparks(ctx, game, &area, &fx, 1., false));
                assert!(ship.paint_pose(
                    ctx,
                    game,
                    (376., 219.),
                    3.,
                    1.,
                    ShipEffects {
                        shield_phase: Some(t / 30.),
                        ..Default::default()
                    },
                    Mat4::IDENTITY,
                    fx.ship(at, 1.)
                ));
            })
            .unwrap();
        let pixels = frame.read_rgba().unwrap();
        if let Some(writer) = &mut output {
            writer.write_image_data(&pixels).unwrap();
        }
    }
    assert!(
        ripples > 0 && rebounds > 0,
        "{ripples} ripple frames, {rebounds} deflections"
    );
}
