//! Additive shot effects at 4x.
use crate::{frame::Frame, palette::Palette};
use glam::{Vec2, Vec3};

pub const SCALE: i32 = 4;

pub fn glow(art: &Frame, palette: &Palette, tint: Vec3) -> Vec<u8> {
    let w = (art.width + 2) * SCALE;
    let h = (art.height + 2) * SCALE;
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    let color = |x, y| {
        if x < 0 || y < 0 || x >= art.width || y >= art.height || art.get(x, y) == 0 {
            return Vec3::ZERO;
        }
        let (r, g, b) = palette.color(art.get(x, y));
        Vec3::new(r as f32, g as f32, b as f32) / 255.
    };
    let sample = |p: Vec2| {
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        let row = |j| color(x, j).lerp(color(x + 1, j), p.x - x as f32);
        row(y).lerp(row(y + 1), p.y - y as f32)
    };
    for y in 0..h {
        for x in 0..w {
            let p = (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) / SCALE as f32
                - Vec2::splat(1.5);
            let q = p - Vec2::new(art.hot_x as f32, art.hot_y as f32);
            let rgb = {
                let d = q.length_squared();
                let rays = (-q.abs() * 2.6).exp();
                let corona = (rays.x + rays.y) * (-d * 0.064).exp();
                let pulse = 0.82 + sample(p).max_element() * 0.36;
                (Vec3::splat((-1.25 * d).exp())
                    + tint * (0.48 * corona + 1.1 * (-d * 0.24).exp() + 0.26 * (-d * 0.055).exp()))
                    * pulse
            };
            pixels.extend((rgb * 255.).to_array().map(|v| v as u8));
            pixels.push(if rgb.max_element() > 0.001 { 255 } else { 0 });
        }
    }
    pixels
}

// Preserve the precise letterforms of the message plates while reconstructing
// sloping strokes and the clipped corners of the glass at window resolution.
pub fn plate(src: &[u8], width: usize) -> Vec<u8> {
    let height = src.len() / 4 / width;
    let pixel = |x: usize, y: usize| &src[4 * (y * width + x)..4 * (y * width + x) + 4];
    let mut out = Vec::with_capacity(src.len() * 9);
    for y in 0..height {
        for sy in 0..3 {
            for x in 0..width {
                let c = pixel(x, y);
                let top = pixel(x, y.saturating_sub(1));
                let bottom = pixel(x, (y + 1).min(height - 1));
                let left = pixel(x.saturating_sub(1), y);
                let right = pixel((x + 1).min(width - 1), y);
                for sx in 0..3 {
                    let a = if sx == 0 { left } else { right };
                    let b = if sy == 0 { top } else { bottom };
                    let corner = sx != 1 && sy != 1 && left != right && top != bottom && a == b;
                    out.extend_from_slice(if corner { a } else { c });
                }
            }
        }
    }
    out
}
