//! A field with six open boundaries. Each end is divided into patches,
//! one per outlet. A patch runs from the metal lip to the common outline
//! or the seam with its neighbor. The engine side folds around each fin.
use std::collections::HashMap;

use gfg_scene::{Model, ModelPart, ModelVertex};
use glam::{Vec2, Vec3, Vec4};

const STEPS: usize = 12;
const CENTER: f32 = 3.3;
const BELL: f32 = 1.44;
const GUN: f32 = 0.36;

// Width, fore/aft station, height, and how far back the corners reach.
// In the stern the four lobes extend aft while the axes curl forward.
const SECTIONS: [Vec4; 12] = [
    Vec4::new(12.8, -13.4, 11.1, 5.9),
    Vec4::new(14.6, -12.0, 12.6, 6.7),
    Vec4::new(15.0, -10.5, 13.0, 5.3),
    Vec4::new(14.9, -9.0, 12.9, 3.0),
    Vec4::new(13.8, -7.0, 12.0, 1.0),
    Vec4::new(10.7, -2.4, 9.3, 0.0),
    Vec4::new(8.5, 1.5, 7.2, 0.0),
    Vec4::new(7.4, 5.0, 6.1, 0.0),
    Vec4::new(7.3, 13.0, 5.6, 0.0),
    Vec4::new(7.2, 17.5, 5.3, 0.0),
    Vec4::new(6.8, 20.5, 4.7, 0.0),
    Vec4::new(6.1, 22.2, 3.8, 0.0),
];

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn section(s: Vec4, uv: Vec2) -> Vec3 {
    let Vec2 { x, y: z } = uv;
    let inset = s.w / 6.7;
    let width = 1.0 - 0.16 * z * z - inset * 0.26 * (1.0 - z * z).powi(2);
    let height = 1.0 - 0.16 * x * x - inset * 0.26 * (1.0 - x * x).powi(2);
    let lobe = smooth((x * z).abs() * 1.42);
    Vec3::new(s.x * x * width, s.y - s.w * lobe, CENTER + s.z * z * height)
}

/// Counterclockwise perimeter in XZ. Subdivide at the same intervals
/// across all patches so they share vertices, including the center seams.
fn perimeter(lo: Vec2, hi: Vec2) -> Vec<Vec2> {
    let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y), lo];
    let mut result = Vec::new();
    for edge in corners.windows(2) {
        let n = (edge[0].distance(edge[1]) * STEPS as f32) as usize;
        for i in 0..n {
            // Opposite windings must sample exactly the same seam.
            let point = edge[0].lerp(edge[1], i as f32 / n as f32);
            result.push((point * STEPS as f32).round() / STEPS as f32);
        }
    }
    result
}

#[derive(Default)]
struct Mesh {
    ids: HashMap<[i32; 3], u16>,
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    contact: Vec<f32>,
    indices: Vec<u16>,
}

impl Mesh {
    fn ring(&mut self, points: impl Iterator<Item = Vec3>, contact: f32) -> Vec<u16> {
        points
            .map(|p| {
                let key = (p * 1000.0).round().as_ivec3().to_array();
                *self.ids.entry(key).or_insert_with(|| {
                    self.points.push(p);
                    self.normals.push(Vec3::ZERO);
                    self.contact.push(contact);
                    (self.points.len() - 1) as u16
                })
            })
            .collect()
    }

    fn join(&mut self, a: &[u16], b: &[u16]) {
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            for tri in [[a[i], b[i], a[j]], [a[j], b[i], b[j]]] {
                self.indices.extend(tri);
            }
        }
    }

    // Round the transitions between patches without moving the openings.
    fn finish(&mut self) {
        let mut neighbors = vec![Vec4::ZERO; self.points.len()];
        for _ in 0..3 {
            neighbors.fill(Vec4::ZERO);
            for tri in self.indices.as_chunks::<3>().0 {
                for i in 0..3 {
                    neighbors[tri[i] as usize] +=
                        self.points[tri[(i + 1) % 3] as usize].extend(1.0);
                }
            }
            for (i, p) in self.points.iter_mut().enumerate() {
                let sum = neighbors[i];
                *p = p.lerp(sum.truncate() / sum.w, 0.46 * (1.0 - self.contact[i]));
            }
        }
        for tri in self.indices.as_chunks::<3>().0 {
            let [p, q, r] = [0, 1, 2].map(|j| self.points[tri[j] as usize]);
            let n = (q - p).cross(r - p);
            for &i in tri {
                self.normals[i as usize] += n;
            }
        }
    }

    fn outlet(&mut self, port: Vec3, front: bool) {
        let x = if port.x < 0.0 { -1.0 } else { 0.0 };
        let z = if front || port.z < CENTER { -1.0 } else { 0.0 };
        let end = if front {
            SECTIONS[SECTIONS.len() - 1]
        } else {
            SECTIONS[0]
        };
        let radius = if front { GUN } else { BELL };
        let border = perimeter(
            Vec2::new(x, z),
            Vec2::new(x + 1.0, if front { 1.0 } else { z + 1.0 }),
        );
        let mut prev = Vec::new();
        for t in [0.0, 0.025, 0.07, 0.15, 0.27, 0.43, 0.60, 0.76, 0.90, 1.0] {
            let points = border.iter().map(|&uv| {
                let outer = section(end, uv);
                let radial = (outer - port) * Vec3::new(1., 0., 1.);
                let lip = port + radius * radial.normalize();
                let mut p = lip.lerp(outer, t);
                let distance = (radial.length() - radius) * t;
                let edge = smooth((uv.abs().max_element() - 0.67) / 0.33);
                if front {
                    // Round over the intake and draw down onto each gun.
                    let dome = 1.0 - (p.x / 6.2).powi(2) - ((p.z - CENTER) / 4.0).powi(2);
                    p.y += smooth(distance / 1.3)
                        * (1.0 - edge * smooth((t - 0.75) / 0.25))
                        * (0.6 + 1.55 * dome);
                } else {
                    // Both pairs share a recessed stern, leaving the four
                    // corners of the field to wrap around the wing tips.
                    let lobe = smooth((p.x.abs() - 4.6) / 5.1)
                        * smooth(((p.z - CENTER).abs() - 2.8) / 5.0);
                    let stern = port.y - 0.48 * smooth(t / 0.50) - 4.15 * lobe;
                    p.y = stern + (outer.y - stern) * edge * smooth((t - 0.65) / 0.35);
                }
                p
            });
            let ring = self.ring(points, 1.0 - smooth(t / 0.24));
            if !prev.is_empty() {
                if front {
                    self.join(&ring, &prev);
                } else {
                    self.join(&prev, &ring);
                }
            }
            prev = ring;
        }
    }
}

fn field(ports: &[Vec3; 4], guns: &[Vec3; 2]) -> Mesh {
    let mut mesh = Mesh::default();
    let outline = perimeter(Vec2::NEG_ONE, Vec2::ONE);
    let mut prev = Vec::new();
    for section_data in SECTIONS {
        let ring = mesh.ring(outline.iter().map(|&p| section(section_data, p)), 0.0);
        if !prev.is_empty() {
            mesh.join(&prev, &ring);
        }
        prev = ring;
    }
    for &port in ports {
        mesh.outlet(port, false);
    }
    for &gun in guns {
        mesh.outlet(gun, true);
    }
    mesh.finish();
    mesh
}

pub(super) fn shell(ports: &[Vec3; 4], guns: &[Vec3; 2]) -> Model {
    let mesh = field(ports, guns);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    // The luminous skin and surrounding interference layers converge at
    // the outlets. Scaling the entire model would move the holes off-axis.
    for offset in [0.0, 0.42, 0.95, 1.65] {
        let first = vertices.len() as u16;
        for (i, &p) in mesh.points.iter().enumerate() {
            let n = mesh.normals[i].normalize();
            let contact = mesh.contact[i];
            // Fade the layer spacing near the ports so the outer surfaces
            // cannot curl into the path of a jet or a shot.
            let spread = ports
                .iter()
                .chain(guns)
                .map(|&port| {
                    let radius = if port.y > 0.0 { GUN } else { BELL };
                    smooth((p.distance(port) - radius) / 3.5)
                })
                .fold(1.0, f32::min);
            vertices.push(ModelVertex {
                position: (p + n * offset * spread).to_array(),
                normal: n.to_array(),
                tangent: n.any_orthonormal_vector().extend(1.0).to_array(),
                uv: [contact, offset],
            });
        }
        indices.extend(mesh.indices.iter().map(|i| first + i));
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

#[cfg(test)]
mod tests {
    use super::super::HdShip;
    use super::*;

    #[test]
    fn only_the_six_rims_are_open_and_their_paths_are_clear() {
        let ship = HdShip::new();
        let mesh = field(&ship.ports, &ship.guns);
        let mut edges = HashMap::new();
        for tri in mesh.indices.as_chunks::<3>().0 {
            for i in 0..3 {
                let (a, b) = (tri[i], tri[(i + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let mut boundary = [0; 6];
        for ((a, b), count) in edges {
            if count == 2 {
                continue;
            }
            assert_eq!(count, 1);
            let rim = ship
                .ports
                .iter()
                .chain(&ship.guns)
                .position(|&port| {
                    let radius = if port.y > 0.0 { GUN } else { BELL };
                    [a, b].iter().all(|&i| {
                        let v = mesh.points[i as usize] - port;
                        v.y.abs() < 0.001 && (v.length() - radius).abs() < 0.001
                    })
                })
                .unwrap_or_else(|| {
                    panic!(
                        "unexpected opening {:?} {:?}",
                        mesh.points[a as usize], mesh.points[b as usize]
                    )
                });
            boundary[rim] += 1;
        }
        assert!(boundary.iter().all(|&count| count >= 32));
        let renderer = ship.renderer.borrow();
        let part = &renderer.model(ship.shield).unwrap().parts[0];
        for &port in ship.ports.iter().chain(&ship.guns) {
            let radius = if port.y > 0.0 { GUN } else { BELL };
            for tri in part.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2]
                    .map(|i| Vec3::from_array(part.vertices[tri[i] as usize].position) - port);
                if v.iter().all(|p| p.y * port.y.signum() < -0.001) {
                    continue;
                }
                // Project onto the muzzle plane. There must be a clear
                // cylinder through all layers beyond the metal rim.
                let pts = v.map(|p| Vec2::new(p.x, p.z));
                let mut inside = true;
                let mut outside = true;
                for i in 0..3 {
                    let a = pts[i];
                    let d = pts[(i + 1) % 3] - a;
                    let closest =
                        a + d * (-a.dot(d) / d.length_squared().max(1e-10)).clamp(0.0, 1.0);
                    assert!(
                        closest.length() > 0.87 * radius,
                        "blocked at {port:?}: {closest:?}"
                    );
                    inside &= a.perp_dot(d) > 0.0;
                    outside &= a.perp_dot(d) < 0.0;
                }
                assert!(!inside && !outside);
            }
        }
    }
}
