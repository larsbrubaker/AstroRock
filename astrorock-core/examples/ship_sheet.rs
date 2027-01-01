//! Compares the HD ship with the 32 pictures of 1997, drawn by the game's
//! own renderer without a window:
//!
//!     cargo run -p astrorock-core --example ship_sheet -- OUT_DIR
//!
//! For every heading it prints how much of the two silhouettes overlaps
//! (shared pixels over all pixels of either) and how far apart their colors
//! are where they do: CIE76 delta E pixel by pixel, and again after a 3x3
//! average, which takes out the 256-color dither. It writes `sheet.png`: for
//! each heading the 1997 picture, the model at the same 640x480 pixels, the
//! model at several times that, and the silhouettes laid over each other
//! (white both, red only 1997, blue only the model). `close.png` is the model
//! alone at six headings, large.

use std::path::Path;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};
use astrorock_core::hd_ship::HdShip;
use astrorock_core::{assets, sequence};

/// Half a cell, in pixels of the 640x480 screen.
const HALF: usize = 25;
const CELL: usize = HALF * 2;
/// How much the cells are enlarged on the sheet.
const ZOOM: usize = 5;
const BACKGROUND: [u8; 3] = [14, 14, 26];
const HEADINGS: usize = 32;

/// Straight RGBA, top row first.
struct Picture {
    side: usize,
    rgba: Vec<[f32; 4]>,
}

impl Picture {
    fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.rgba[y * self.side + x]
    }
}

/// The 1997 picture, recolored as the game does, its hotspot on the pixel
/// at (HALF, HALF).
fn original(heading: usize) -> Picture {
    let ship = sequence::ship();
    let art = &ship.frames[heading];
    let red = assets::remap_table(assets::PLRRED_PAL);
    let palette = assets::game_palette();
    let mut rgba = vec![[0.0; 4]; CELL * CELL];
    for y in 0..art.height {
        for x in 0..art.width {
            let index = art.get(x, y);
            if index != 0 {
                let (r, g, b) = palette.color(red[index as usize]);
                let to = ((y - art.hot_y + HALF as i32) * CELL as i32 + x - art.hot_x) as usize;
                rgba[to + HALF] = [r as f32, g as f32, b as f32, 1.0];
            }
        }
    }
    Picture { side: CELL, rgba }
}

/// The model, `zoom` times the 1997 size. Drawn over black and over white,
/// which between them give back how much each pixel covers.
fn model(gpu: &HeadlessGpu, ship: &HdShip, heading: usize, zoom: usize) -> Picture {
    let side = CELL * zoom;
    let over = |shade: f32| {
        let mut frame = HeadlessFrame::new(gpu, side as u32, side as u32);
        frame
            .try_render(Color::rgba(shade, shade, shade, 1.0), |ctx| {
                let screen = (0.0, 0.0, (640 * zoom) as f64, (480 * zoom) as f64);
                // The cell's corner is the corner of the target, y up.
                ctx.save();
                ctx.translate(0.0, (CELL * zoom) as f64 - screen.3);
                let middle = (HALF as f64, HALF as f64);
                assert!(ship.paint(ctx, screen, middle, heading as f32, 1.0));
                ctx.restore();
            })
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

struct Agreement {
    overlap: f32,
    color: f32,
    smoothed: f32,
    /// Both ships' average colors.
    means: [[f32; 3]; 2],
}

fn compare(old: &Picture, new: &Picture) -> Agreement {
    let (mut both, mut either) = (0, 0);
    let (mut color, mut smoothed) = (0.0, 0.0);
    let mut means = [[0.0; 3]; 2];
    for y in 0..CELL {
        for x in 0..CELL {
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

struct Sheet {
    width: usize,
    rgb: Vec<u8>,
}

impl Sheet {
    fn new(width: usize, height: usize) -> Self {
        let rgb = BACKGROUND.repeat(width * height);
        Sheet { width, rgb }
    }

    fn cell(&mut self, left: usize, top: usize, pixel: impl Fn(usize, usize) -> [f32; 4]) {
        self.square(left, top, CELL * ZOOM, pixel);
    }

    fn square(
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

    fn save(&self, path: &Path) {
        let file = std::fs::File::create(path).expect("the sheet's file");
        let height = self.rgb.len() / 3 / self.width;
        let mut png = png::Encoder::new(file, self.width as u32, height as u32);
        png.set_color(png::ColorType::Rgb);
        png.set_depth(png::BitDepth::Eight);
        let mut writer = png.write_header().expect("a PNG header");
        writer.write_image_data(&self.rgb).expect("the sheet");
    }
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let ship = HdShip::new();
    let (across, gap) = (4, 10);
    let (wide, high) = (4 * CELL * ZOOM + gap, CELL * ZOOM + gap);
    let (width, rows) = (wide * across, HEADINGS / across);
    let mut sheet = Sheet::new(width, high * rows);
    let mut all = Vec::new();
    println!("heading  overlap  color dE  smoothed dE");
    for heading in 0..HEADINGS {
        let old = original(heading);
        let new = model(gpu, &ship, heading, 1);
        let fine = model(gpu, &ship, heading, ZOOM);
        let found = compare(&old, &new);
        println!(
            "{heading:>7}  {:>6.1}%  {:>8.1}  {:>11.1}",
            found.overlap * 100.0,
            found.color,
            found.smoothed
        );
        let (left, top) = (heading % across * wide, heading / across * high);
        let step = CELL * ZOOM;
        sheet.cell(left, top, |x, y| old.at(x / ZOOM, y / ZOOM));
        sheet.cell(left + step, top, |x, y| new.at(x / ZOOM, y / ZOOM));
        sheet.cell(left + 2 * step, top, |x, y| fine.at(x, y));
        sheet.cell(left + 3 * step, top, |x, y| {
            let (x, y) = (x / ZOOM, y / ZOOM);
            match (old.at(x, y)[3] > 0.5, new.at(x, y)[3] > 0.5) {
                (true, true) => [225.0, 225.0, 225.0, 1.0],
                (true, false) => [235.0, 70.0, 50.0, 1.0],
                (false, true) => [70.0, 130.0, 255.0, 1.0],
                _ => [0.0; 4],
            }
        });
        all.push(found);
    }
    let mean = |of: &dyn Fn(&Agreement) -> f32| all.iter().map(of).sum::<f32>() / all.len() as f32;
    let least = all.iter().map(|a| a.overlap).fold(1.0, f32::min);
    println!(
        "   mean  {:>6.1}%  {:>8.1}  {:>11.1}   (least overlap {:.1}%)",
        mean(&|a| a.overlap) * 100.0,
        mean(&|a| a.color),
        mean(&|a| a.smoothed),
        least * 100.0
    );
    for (name, which) in [("1997", 0), ("model", 1)] {
        let color = [0, 1, 2].map(|i| mean(&|a| a.means[which][i]).round());
        println!("average color, {name}: {color:?}");
    }
    sheet.save(&Path::new(&out).join("sheet.png"));

    // Six headings close up, for the look of the model itself.
    let (zoom, across) = (13, 3);
    let side = CELL * zoom;
    let mut close = Sheet::new(side * across, side * 2);
    for (i, heading) in [2, 7, 12, 17, 22, 28].into_iter().enumerate() {
        let fine = model(gpu, &ship, heading, zoom);
        let (left, top) = (i % across * side, i / across * side);
        close.square(left, top, side, |x, y| fine.at(x, y));
    }
    close.save(&Path::new(&out).join("close.png"));
}
