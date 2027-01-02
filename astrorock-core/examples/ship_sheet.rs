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

use agg_gui_wgpu::HeadlessGpu;
use astrorock_core::hd_ship::HdShip;
use astrorock_core::{assets, sequence};

mod sheet;
use sheet::{compare, rendered, Agreement, Picture, Sheet};

/// Half a cell, in pixels of the 640x480 screen.
const HALF: usize = 25;
const CELL: usize = HALF * 2;
/// How much the cells are enlarged on the sheet.
const ZOOM: usize = 5;
const HEADINGS: usize = 32;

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

/// The model, `zoom` times the 1997 size.
fn model(gpu: &HeadlessGpu, ship: &HdShip, heading: usize, zoom: usize) -> Picture {
    rendered(gpu, CELL * zoom, |ctx| {
        let screen = (0.0, 0.0, (640 * zoom) as f64, (480 * zoom) as f64);
        // The cell's corner is the corner of the target, y up.
        ctx.save();
        ctx.translate(0.0, (CELL * zoom) as f64 - screen.3);
        let middle = (HALF as f64, HALF as f64);
        assert!(ship.paint(ctx, screen, middle, heading as f32, 1.0, Default::default()));
        ctx.restore();
    })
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
        sheet.square(left, top, step, |x, y| old.at(x / ZOOM, y / ZOOM));
        sheet.square(left + step, top, step, |x, y| new.at(x / ZOOM, y / ZOOM));
        sheet.square(left + 2 * step, top, step, |x, y| fine.at(x, y));
        sheet.square(left + 3 * step, top, step, |x, y| {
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

/// Run with cargo test -p astrorock-core --example ship_sheet -- --ignored
#[test]
#[ignore = "requires a GPU"]
fn highlights_follow_the_original_turn() {
    // Count bright pink paint and blue-white reflections at game resolution.
    // Composite over the sheet background so an edge sliver isn't a glint.
    fn glints(p: &Picture, heading: usize) -> [f32; 2] {
        let (sin, cos) = (heading as f32 * std::f32::consts::TAU / HEADINGS as f32).sin_cos();
        let mut pink = 0.0;
        let mut cool = 0.0;
        for (i, &[r, g, b, a]) in p.rgba.iter().enumerate() {
            let r = r * a + 14.0 * (1.0 - a);
            let g = g * a + 14.0 * (1.0 - a);
            let b = b * a + 26.0 * (1.0 - a);
            if r > 210.0 && g > 65.0 && b > 60.0 && r - g > 35.0 {
                pink += 1.0;
            }
            // Approximate the projected cockpit ellipse using the original
            // camera and fit.json. Weight blue highlights continuously to
            // avoid flicker as a subpixel reflection crosses a pixel edge.
            let x = (i % CELL) as f32 - HALF as f32 - 3.0 * sin;
            let y = (i / CELL) as f32 - HALF as f32 + 5.3 + 2.1 * cos;
            let along = x * sin - y * cos;
            let across = x * cos + y * sin;
            if along * along / 30.0 + across * across / 10.0 < 1.0 {
                cool += ((b - 150.0) / 95.0).clamp(0.0, 1.0);
            }
        }
        [pink, cool]
    }

    let gpu = HeadlessGpu::shared().expect("a GPU");
    let ship = HdShip::new();
    let mut old = Vec::new();
    let mut new = Vec::new();
    for heading in 0..HEADINGS {
        old.push(glints(&original(heading), heading));
        new.push(glints(&model(gpu, &ship, heading, 1), heading));
    }
    for (i, label) in ["Pink paint", "Canopy"].iter().enumerate() {
        let average = |v: &[[f32; 2]]| v.iter().map(|p| p[i]).sum::<f32>() / HEADINGS as f32;
        let (a, b) = (average(&old), average(&new));
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for (o, n) in old.iter().zip(&new) {
            xy += (o[i] - a) * (n[i] - b);
            xx += (o[i] - a).powi(2);
            yy += (n[i] - b).powi(2);
        }
        let correlation = xy / (xx * yy).sqrt();
        let ratio = b / a;
        println!("{label} correlation {correlation:.2}, relative brightness {ratio:.2}");
        assert!(correlation > 0.68, "{label} timing");
        assert!((0.65..1.5).contains(&ratio), "{label} intensity");
    }
}
