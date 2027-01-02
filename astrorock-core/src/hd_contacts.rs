//! Visual contact space is measured in playfield pixels. X points right,
//! Y points up and positive Z is toward the viewer. Unlike the renderer's
//! artificial depth layers, all rotation centers share one play plane.
use super::{Blast, BlastKind};
use crate::hd_fleet::{Kind, Object};
use gfg_scene::Model;
use glam::{Mat4, Vec2, Vec3};
use std::{cell::OnceCell, rc::Rc, sync::OnceLock};
use tinybvh_rust::{Bvh, Ray, Triangle};

struct Surface {
    tree: Bvh<'static>,
    triangles: &'static [Triangle],
    radius: f32,
}

// Three rock sizes, ship, shield skin, hunter, bomber and Fast Death.
// TinyBVH borrows the geometry. Keep one immutable copy per embedded
// asset and reuse the hierarchy across every pose and every game.
fn surface(index: usize, build: impl FnOnce() -> Model) -> Rc<Surface> {
    static MESH: [OnceLock<Vec<Triangle>>; 8] = [const { OnceLock::new() }; 8];
    thread_local! {static TREES:[OnceCell<Rc<Surface>>;8]=const{[const{OnceCell::new()};8]};}
    TREES.with(|trees| {
        trees[index]
            .get_or_init(|| {
                let triangles = MESH[index].get_or_init(|| {
                    let mut mesh = Vec::new();
                    for part in build().parts {
                        for ids in part.indices.as_chunks::<3>().0 {
                            // Ignore the shield's decorative interference layers.
                            if index == 4 && part.vertices[ids[0] as usize].uv[1] > 0. {
                                continue;
                            }
                            mesh.push([0, 1, 2].map(|j| part.vertices[ids[j] as usize].position));
                        }
                    }
                    mesh
                });
                let radius = triangles
                    .iter()
                    .flatten()
                    .map(|p| Vec3::from(*p).length_squared())
                    .fold(0., f32::max)
                    .sqrt();
                Rc::new(Surface {
                    tree: Bvh::build_quick(triangles),
                    triangles,
                    radius,
                })
            })
            .clone()
    })
}

struct Body {
    center: Vec3,
    radius: f32,
    local: Mat4,
    mesh: Option<Rc<Surface>>,
    shield: bool,
}

struct Hit {
    t: f32,
    normal: Vec3,
    shield: Option<Vec3>,
}

impl Body {
    fn hit(&self, start: Vec3, delta: Vec3, limit: f32) -> Option<Hit> {
        let rel = start - self.center;
        let a = delta.length_squared();
        if a < 1e-10 {
            return None;
        }
        let b = rel.dot(delta);
        let c = rel.length_squared() - self.radius * self.radius;
        let disc = b * b - a * c;
        if disc < 0. {
            return None;
        }
        let t = (-b - disc.sqrt()) / a;
        if t >= limit || (c > 0. && b >= 0.) {
            return None;
        }
        let Some(mesh) = &self.mesh else {
            return (t >= 0.).then(|| Hit {
                t,
                normal: (rel + delta * t).normalize(),
                shield: None,
            });
        };
        let origin = self.local.transform_point3(start);
        let dir = self.local.transform_vector3(delta);
        let mut ray = Ray::new(origin.to_array(), dir.to_array(), limit);
        mesh.tree.intersect(&mut ray);
        let t = ray.hit.t;
        if t >= limit {
            return None;
        }
        let [p, q, r] = mesh.triangles[ray.hit.prim as usize].map(Vec3::from);
        let mut normal = self
            .local
            .transpose()
            .transform_vector3((q - p).cross(r - p))
            .normalize_or_zero();
        if normal.dot(delta) > 0. {
            normal = -normal;
        }
        Some(Hit {
            t,
            normal,
            shield: self.shield.then_some(origin + dir * t),
        })
    }
}

pub(crate) fn center(x: f32, y: f32) -> Vec3 {
    Vec3::new(x - 319.5, 239.5 - y, 0.)
}

#[derive(Default)]
pub(crate) struct Targets {
    bodies: Vec<Body>,
    regions: Vec<(Vec3, f32)>,
}
impl Targets {
    pub fn around(bursts: &[Blast]) -> Self {
        Self {
            bodies: Vec::new(),
            regions: bursts
                .iter()
                .map(|b| (center(b.center.0, b.center.1), b.radius() * 1.3))
                .collect(),
        }
    }

    fn add(&mut self, index: usize, pose: Mat4, model: impl FnOnce() -> Model) {
        // Don't even decode a mesh until a burst reaches its vicinity.
        let at = pose.transform_point3(Vec3::ZERO);
        if !self.regions.is_empty()
            && !self
                .regions
                .iter()
                .any(|(p, reach)| at.distance_squared(*p) < (reach + 48.).powi(2))
        {
            return;
        }
        let mesh = surface(index, model);
        self.bodies.push(Body {
            center: pose.transform_point3(Vec3::ZERO),
            radius: mesh.radius * pose.x_axis.truncate().length(),
            local: pose.inverse(),
            mesh: Some(mesh),
            shield: index == 4,
        });
    }
    pub fn rock(&mut self, size: usize, pose: Mat4, glb: &[u8]) {
        self.add(size, pose, || Model::from_glb(glb).unwrap());
    }
    pub fn ship(&mut self, pose: Mat4, shield: bool, model: impl Fn(bool) -> Model) {
        self.add(3, pose, || model(false));
        if shield {
            self.add(4, pose, || model(true));
        }
    }
    pub fn ball(&mut self, center: Vec3, radius: f32) {
        self.bodies.push(Body {
            center,
            radius,
            local: Mat4::IDENTITY,
            mesh: None,
            shield: false,
        });
    }
    pub fn enemy(&mut self, o: Object) {
        use Kind::*;
        let pos = center(o.x, o.y);
        match o.kind {
            Hunter | Bomber | Fast => {
                let id = match o.kind {
                    Hunter => 5,
                    Bomber => 6,
                    _ => 7,
                };
                self.add(id, Mat4::from_translation(pos) * o.transform(), || {
                    Model::from_glb(o.kind.file()).unwrap()
                });
            }
            // These meshes deform in the vertex or fragment shader.
            Spike => self.ball(pos, 14. + 4. * ((o.frame - 60.) / 9.).clamp(0., 1.)),
            Gloop => self.ball(
                pos,
                match o.variant {
                    3 => 10.,
                    4 => 5.,
                    _ => 14.,
                },
            ),
            Speaker => {
                self.ball(pos, 21.);
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        self.ball(pos + Vec3::new(x * 19., y * 12., 0.), 14.);
                    }
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Flight {
    distance: f32,
    pos: Vec3,
    velocity: Vec3,
    contacts: u8,
    ripple: Option<(Vec3, f32)>,
}

#[derive(Default)]
pub(crate) struct History {
    slots: Vec<(f32, f32, Vec<Flight>)>,
}

pub(crate) struct Streak {
    pub pos: Vec3,
    pub axis: Vec2,
    pub width: f32,
    pub age: f32,
    pub bounced: bool,
    pub fragment: bool,
    pub spin: f32,
}

pub(crate) type Uniforms = [[f32; 4]; 8];
#[derive(Default)]
pub(crate) struct Effects {
    pub streaks: Vec<Streak>,
    pub lights: Uniforms,
}

impl Effects {
    pub fn illumination(blasts: &[Blast], wrap: bool) -> Uniforms {
        let mut lamps = [[0.; 4]; 8];
        let mut lights: Vec<_> = blasts
            .iter()
            .map(|b| {
                let origin = center(b.center.0, b.center.1);
                [
                    origin.x,
                    origin.y,
                    b.radius() * 1.65,
                    0.38 * (1. - b.age).powi(4),
                ]
            })
            .collect();
        if wrap {
            for light in &mut lights {
                // World lights on the torus use shortest-distance falloff.
                light[2] = -light[2];
            }
        }
        lights.sort_by(|a, b| b[3].total_cmp(&a[3]));
        for (dst, light) in lamps[..4].iter_mut().zip(lights) {
            *dst = light;
        }
        lamps
    }

    pub fn ship(&self, at: Vec3, scale: f32) -> Uniforms {
        let mut data = self.lights;
        for lamp in &mut data[..4] {
            if lamp[2] < 0. {
                lamp[0] -= 640. * ((lamp[0] - at.x) / 640.).round();
                lamp[1] -= 480. * ((lamp[1] - at.y) / 480.).round();
                lamp[2] = -lamp[2];
            }
            lamp[0] = (lamp[0] - at.x) / scale;
            lamp[1] = (lamp[1] - at.y) / scale;
            lamp[2] /= scale;
        }
        data
    }
}

pub(super) fn random(seed: f32, i: u32) -> f32 {
    let n = seed.to_bits().wrapping_add(i.wrapping_mul(0x9e3779b9));
    let n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    let n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

impl History {
    pub fn step(&mut self, blasts: &[Blast], targets: &Targets, wrap: bool) -> Effects {
        // Slots may be reused after a quiet interval.
        for (i, (_, _, tracks)) in self.slots.iter_mut().enumerate() {
            if !blasts.iter().any(|b| b.slot == i) {
                tracks.clear();
            }
        }
        let mut fx = Effects::default();
        let mut pulses = Vec::new();
        fx.lights = Effects::illumination(blasts, wrap);
        for blast in blasts {
            let origin = center(blast.center.0, blast.center.1);
            let radius = blast.radius();

            if self.slots.len() <= blast.slot {
                self.slots.resize_with(blast.slot + 1, Default::default);
            }
            let (seed, last, tracks) = &mut self.slots[blast.slot];
            if *seed != blast.seed || *last > blast.age || tracks.is_empty() {
                *seed = blast.seed;
                let jets = 5 + (random(*seed, 900) * 5.) as u32;
                let count = if blast.kind == BlastKind::Impact {
                    42
                } else {
                    108
                };
                *tracks = (0..count)
                    .map(|j| {
                        let angle = if j % 4 == 0 {
                            std::f32::consts::TAU * random(*seed, j * 6)
                        } else {
                            std::f32::consts::TAU * random(*seed, 1000 + j % jets)
                                + 0.24 * (random(*seed, j * 6) - 0.5)
                        };
                        let z = 0.97 * random(*seed, j * 6 + 1) - 0.485;
                        let dir = Vec2::from_angle(angle) * (1. - z * z).sqrt();
                        Flight {
                            velocity: dir.extend(z),
                            ..Default::default()
                        }
                    })
                    .collect();
            }
            *last = blast.age;
            // Reject distant objects once per burst, before tracing sparks.
            let near: Vec<_> = targets
                .bodies
                .iter()
                .filter(|body| {
                    body.center.distance_squared(origin) < (radius * 1.3 + body.radius).powi(2)
                })
                .collect();
            for (j, flight) in tracks.iter_mut().enumerate() {
                let rand = |k| random(*seed, j as u32 * 6 + k);
                let speed = rand(2);
                let start = if j % 3 == 0 { 0.33 } else { 0.07 } * rand(3);
                let age =
                    ((blast.age - start) / ((1. - start) * (0.62 + 0.38 * rand(4)))).clamp(0., 1.);
                let drag = (-3.5 * age).exp();
                let distance = radius * (0.38 + speed * 0.83) * (1. - drag);
                let mut travel = distance - flight.distance;
                flight.distance = distance;
                while travel > 0.00001 {
                    let start = origin + flight.pos;
                    let delta = flight.velocity * travel;
                    let mut closest = None;
                    let mut limit = 1.;
                    for body in &near {
                        if let Some(hit) = body.hit(start, delta, limit) {
                            limit = hit.t;
                            closest = Some(hit);
                        }
                    }
                    flight.pos += delta * limit;
                    let Some(hit) = closest else {
                        break;
                    };
                    flight.contacts += 1;
                    flight.pos += hit.normal * 0.06;
                    let incoming = flight.velocity;
                    let normal = hit.normal * incoming.dot(hit.normal);
                    flight.velocity = if let Some(point) = hit.shield {
                        // Skim the field rather than reflecting straight back.
                        flight.ripple = Some((point, blast.age));
                        (incoming - normal * 1.28 + hit.normal.cross(incoming) * 0.45) * 0.87
                    } else {
                        (incoming - 2. * normal) * 0.59
                    };
                    travel *= 1. - limit;
                    if flight.contacts >= 3 {
                        flight.velocity = Vec3::ZERO;
                        break;
                    }
                }
                if let Some((p, born)) = flight.ripple {
                    let elapsed = (blast.age - born) * if blast.large { 25. } else { 15. };
                    if elapsed < 7. {
                        pulses.push(p.extend(elapsed + 0.001));
                    }
                }
                if age <= 0. || age >= 1. {
                    continue;
                }
                let pos = origin + flight.pos;
                if near
                    .iter()
                    .any(|b| !b.shield && b.hit(pos, Vec3::Z * 130., 1.).is_some())
                {
                    continue;
                }
                let width = radius * (0.004 + 0.009 * rand(5));
                let rock = blast.kind == BlastKind::Rock;
                let trail = if rock {
                    0.159 * drag + 0.013
                } else {
                    0.085 * drag + 0.005
                };
                let axis = flight.velocity.truncate() * (width + radius * speed * trail);
                fx.streaks.push(Streak {
                    pos,
                    axis,
                    width,
                    age,
                    bounced: flight.contacts > 0,
                    fragment: rock && j % 4 == 0,
                    spin: rand(1) * std::f32::consts::TAU,
                });
            }
        }
        pulses.sort_by(|a, b| a.w.total_cmp(&b.w));
        for (dst, pulse) in fx.lights[4..].iter_mut().zip(pulses) {
            *dst = pulse.to_array();
        }
        fx
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        hd_rocks::{HdRocks, Rock},
        hd_ship::HdShip,
    };

    #[test]
    fn ray_crosses_rock_and_is_hidden_only_on_the_far_side() {
        let rocks = HdRocks::new();
        let mut targets = Targets::default();
        rocks.target(
            &mut targets,
            Rock {
                x: 319.5,
                y: 239.5,
                size: 0,
                frame: 4.,
            },
        );
        let body = &targets.bodies[0];
        let hit = body.hit(Vec3::NEG_X * 60., Vec3::X * 120., 1.).unwrap();
        assert!(hit.t > 0. && hit.t < 0.5 && hit.normal.x < 0.);
        assert!(body.hit(Vec3::NEG_Z * 50., Vec3::Z * 120., 1.).is_some());
        assert!(body.hit(Vec3::Z * 50., Vec3::Z * 120., 1.).is_none());
    }

    #[test]
    fn only_rock_destruction_emits_fragments() {
        for kind in [BlastKind::Ship, BlastKind::Rock, BlastKind::Impact] {
            let blast = Blast {
                kind,
                center: (319.5, 239.5),
                slot: 0,
                age: 0.35,
                large: true,
                seed: 4.2,
            };
            let fx = History::default().step(&[blast], &Targets::default(), false);
            assert!(!fx.streaks.is_empty());
            assert_eq!(
                fx.streaks.iter().any(|s| s.fragment),
                kind == BlastKind::Rock
            );
        }
    }

    #[test]
    fn spark_contacts_are_persistent_and_shield_specific() {
        let ship = HdShip::new();
        let blast = Blast {
            kind: BlastKind::Rock,
            center: (319.5, 239.5),
            slot: 0,
            age: 0.32,
            large: true,
            seed: 4.2,
        };
        for shield in [false, true] {
            let mut targets = Targets::default();
            ship.target(&mut targets, Vec3::new(37., 0., 0.), 4., 1., shield);
            let mut history = History::default();
            let run = |h: &mut History| h.step(std::slice::from_ref(&blast), &targets, false);
            let a = run(&mut history);
            let b = run(&mut history);
            assert!(a.streaks.iter().any(|s| s.bounced));
            assert_eq!(a.lights[4][3] > 0., shield);
            assert_eq!(a.lights, b.lights);
            assert!(a
                .streaks
                .iter()
                .map(|s| s.pos)
                .eq(b.streaks.iter().map(|s| s.pos)));
        }
    }

    #[test]
    fn crowded_burst_stays_bounded() {
        let rocks = HdRocks::new();
        let ship = HdShip::new();
        let mut targets = Targets::default();
        ship.target(&mut targets, Vec3::new(34., 0., 0.), 4., 1., true);
        rocks.target(
            &mut targets,
            Rock {
                x: 279.,
                y: 241.,
                size: 0,
                frame: 5.,
            },
        );
        for (i, kind) in [Kind::Hunter, Kind::Bomber, Kind::Fast]
            .into_iter()
            .enumerate()
        {
            targets.enemy(Object {
                kind,
                x: 290. + i as f32 * 30.,
                y: 275.,
                frame: i as f32 * 4.,
                variant: 0,
            });
        }
        let mut history = History::default();
        let mut bursts: Vec<_> = (0..15)
            .map(|slot| Blast {
                kind: BlastKind::Rock,
                center: (303. + (slot % 5) as f32 * 8., 231. + (slot / 5) as f32 * 8.),
                age: 0.,
                slot,
                seed: slot as f32 + 0.71,
                large: slot == 0,
            })
            .collect();
        let start = std::time::Instant::now();
        let mut count = 0;
        for frame in 0..30 {
            for b in &mut bursts {
                b.age = frame as f32 / if b.large { 50. } else { 30. };
            }
            let fx = history.step(&bursts, &targets, false);
            assert!(fx.streaks.len() <= 15 * 108);
            assert!(fx
                .streaks
                .iter()
                .all(|s| s.pos.is_finite() && s.axis.is_finite()));
            count += fx.streaks.iter().filter(|s| s.bounced).count();
        }
        eprintln!(
            "15 simultaneous bursts, 30 visual simulation steps in {:?}",
            start.elapsed()
        );
        assert!(count > 0);
    }
}
