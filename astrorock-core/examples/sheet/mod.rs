//! What the comparison sheets share (ship_sheet.rs, rock_sheet.rs): drawing
//! with the game's renderer without a window, how well two pictures agree,
//! and the sheet they are laid out on.

use std::path::Path;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};

const BACKGROUND: [u8; 3] = [14, 14, 26];

/// Straight RGBA, top row first.
pub struct Picture {
    pub side: usize,
    pub rgba: Vec<[f32; 4]>,
}

impl Picture {
    pub fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.rgba[y * self.side + x]
    }
}

/// What `draw` paints on a surface `side` pixels wide and high. It is asked
/// twice, over black and over white, which between them give back how much
/// each pixel covers.
pub fn rendered(gpu: &HeadlessGpu, side: usize, draw: impl Fn(&mut dyn DrawCtx)) -> Picture {
    let over = |shade: f32| {
        let mut frame = HeadlessFrame::new(gpu, side as u32, side as u32);
        frame
            .try_render(Color::rgba(shade, shade, shade, 1.0), |ctx| draw(ctx))
            .expect("a frame");
        frame.read_rgba().expect("its pixels")
    };
    let (black, white) = (over(0.0), over(1.0));
    let rgba = black
        .as_chunks::<4>()
        .0
        .iter()
        .zip(white.as_chunks::<4>().0)
        .map(|(b, w)| {
            let clear = (w[1] as f32 - b[1] as f32) / 255.0;
            let alpha = (1.0 - clear).clamp(0.0, 1.0);
            let whole = |c: u8| (c as f32 / alpha.max(1e-3)).min(255.0);
            [whole(b[0]), whole(b[1]), whole(b[2]), alpha]
        })
        .collect();
    Picture { side, rgba }
}

fn lab(c: [f32; 3]) -> [f32; 3] {
    let lin = c.map(|c| {
        let c = c / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    let mix = |m: [f32; 3]| m[0] * lin[0] + m[1] * lin[1] + m[2] * lin[2];
    let f = |t: f32| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let x = f(mix([0.4124, 0.3576, 0.1805]) / 0.9505);
    let y = f(mix([0.2126, 0.7152, 0.0722]));
    let z = f(mix([0.0193, 0.1192, 0.9505]) / 1.089);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

fn delta_e(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (a, b) = (lab(a), lab(b));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// The average color of the covered pixels about (x, y).
fn smooth(p: &Picture, x: usize, y: usize) -> [f32; 3] {
    let (mut sum, mut weight) = ([0.0; 3], 0.0);
    for y in y.saturating_sub(1)..(y + 2).min(p.side) {
        for x in x.saturating_sub(1)..(x + 2).min(p.side) {
            let c = p.at(x, y);
            (0..3).for_each(|i| sum[i] += c[i] * c[3]);
            weight += c[3];
        }
    }
    sum.map(|s| s / weight)
}

pub struct Agreement {
    pub overlap: f32,
    pub color: f32,
    pub smoothed: f32,
    /// Both objects' average colors.
    pub means: [[f32; 3]; 2],
}

pub fn compare(old: &Picture, new: &Picture) -> Agreement {
    let (mut both, mut either) = (0, 0);
    let (mut color, mut smoothed) = (0.0, 0.0);
    let mut means = [[0.0; 3]; 2];
    for y in 0..old.side {
        for x in 0..old.side {
            let (a, b) = (old.at(x, y), new.at(x, y));
            let (is_old, is_new) = (a[3] > 0.5, b[3] > 0.5);
            either += (is_old || is_new) as u32;
            if is_old && is_new {
                both += 1;
                color += delta_e([a[0], a[1], a[2]], [b[0], b[1], b[2]]);
                smoothed += delta_e(smooth(old, x, y), smooth(new, x, y));
                for i in 0..3 {
                    means[0][i] += a[i];
                    means[1][i] += b[i];
                }
            }
        }
    }
    let n = both as f32;
    Agreement {
        overlap: n / either as f32,
        color: color / n,
        smoothed: smoothed / n,
        means: means.map(|m| m.map(|c| c / n)),
    }
}

pub struct Sheet {
    width: usize,
    rgb: Vec<u8>,
}

impl Sheet {
    pub fn new(width: usize, height: usize) -> Self {
        let rgb = BACKGROUND.repeat(width * height);
        Sheet { width, rgb }
    }

    pub fn square(
        &mut self,
        left: usize,
        top: usize,
        side: usize,
        pixel: impl Fn(usize, usize) -> [f32; 4],
    ) {
        for y in 0..side {
            for x in 0..side {
                let c = pixel(x, y);
                let at = ((top + y) * self.width + left + x) * 3;
                for i in 0..3 {
                    let under = BACKGROUND[i] as f32;
                    self.rgb[at + i] = (under + (c[i] - under) * c[3]).round() as u8;
                }
            }
        }
    }

    pub fn save(&self, path: &Path) {
        let file = std::fs::File::create(path).expect("the sheet's file");
        let height = self.rgb.len() / 3 / self.width;
        let mut png = png::Encoder::new(file, self.width as u32, height as u32);
        png.set_color(png::ColorType::Rgb);
        png.set_depth(png::BitDepth::Eight);
        let mut writer = png.write_header().expect("a PNG header");
        writer.write_image_data(&self.rgb).expect("the sheet");
    }
}
