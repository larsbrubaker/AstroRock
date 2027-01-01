//! Compares the HD asteroids with the pictures of 1997, as ship_sheet.rs
//! does the ship:
//!
//!     cargo run -p astrorock-core --example rock_sheet -- OUT_DIR
//!
//! It prints each size's agreement over all of its pictures. `rocks.png` has
//! eight of them for each size: the 1997 picture, the model at the same
//! 640x480 pixels, the model at several times that, and the silhouettes laid
//! over each other (white both, red only 1997, blue only the model).
//! `rocks_close.png` is the models alone, large.

use std::path::Path;

use agg_gui_wgpu::HeadlessGpu;
use astrorock_core::hd_rocks::{HdRocks, Rock};
use astrorock_core::rect::Rect;
use astrorock_core::{assets, sequence};

mod sheet;
use sheet::{compare, rendered, Agreement, Picture, Sheet};

/// Half a cell for each size, in pixels of the 640x480 screen.
const HALVES: [usize; 3] = [40, 28, 20];
const ZOOM: usize = 4;
const SHOWN: usize = 8;

fn original(size: usize, frame: usize) -> Picture {
    let art = [sequence::ast_big, sequence::ast_med, sequence::ast_small][size]();
    let art = &art.frames[frame];
    let (half, side) = (HALVES[size] as i32, HALVES[size] * 2);
    let palette = assets::game_palette();
    let mut rgba = vec![[0.0; 4]; side * side];
    for y in 0..art.height {
        for x in 0..art.width {
            let index = art.get(x, y);
            if index != 0 {
                let (r, g, b) = palette.color(index);
                let (to_x, to_y) = (x - art.hot_x + half, y - art.hot_y + half);
                rgba[to_y as usize * side + to_x as usize] = [r as f32, g as f32, b as f32, 1.0];
            }
        }
    }
    Picture { side, rgba }
}

fn model(gpu: &HeadlessGpu, rocks: &HdRocks, size: usize, frame: usize, zoom: usize) -> Picture {
    let side = HALVES[size] * 2 * zoom;
    rendered(gpu, side, |ctx| {
        let screen = (0.0, 0.0, (640 * zoom) as f64, (480 * zoom) as f64);
        ctx.save();
        ctx.translate(0.0, side as f64 - screen.3);
        let middle = HALVES[size] as f32;
        let rock = Rock {
            size,
            x: middle,
            y: middle,
            frame: frame as f32,
        };
        let whole = Rect::new(0, 0, 640, 480);
        assert!(rocks.paint(ctx, screen, &whole, [rock], 1.0));
        ctx.restore();
    })
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let rocks = HdRocks::new();
    let gap = 10;
    let column = HALVES[0] * 2 * ZOOM + gap;
    let high: usize = HALVES.iter().map(|h| 4 * h * 2 * ZOOM + gap).sum();
    let mut sheet = Sheet::new(column * SHOWN, high);
    let mut top = 0;
    println!("size  overlap  least  color dE  smoothed dE  average colors, 1997 and model");
    for (size, name) in ["big", "med", "small"].into_iter().enumerate() {
        let count = [45, 35, 30][size];
        let step = HALVES[size] * 2 * ZOOM;
        let mut all: Vec<Agreement> = Vec::new();
        for frame in 0..count {
            let old = original(size, frame);
            let new = model(gpu, &rocks, size, frame, 1);
            all.push(compare(&old, &new));
            let shown = (0..SHOWN).find(|i| i * count / SHOWN == frame);
            let Some(left) = shown.map(|i| i * column) else {
                continue;
            };
            let fine = model(gpu, &rocks, size, frame, ZOOM);
            sheet.square(left, top, step, |x, y| old.at(x / ZOOM, y / ZOOM));
            sheet.square(left, top + step, step, |x, y| new.at(x / ZOOM, y / ZOOM));
            sheet.square(left, top + 2 * step, step, |x, y| fine.at(x, y));
            sheet.square(left, top + 3 * step, step, |x, y| {
                let (x, y) = (x / ZOOM, y / ZOOM);
                match (old.at(x, y)[3] > 0.5, new.at(x, y)[3] > 0.5) {
                    (true, true) => [225.0, 225.0, 225.0, 1.0],
                    (true, false) => [235.0, 70.0, 50.0, 1.0],
                    (false, true) => [70.0, 130.0, 255.0, 1.0],
                    _ => [0.0; 4],
                }
            });
        }
        top += 4 * step + gap;
        let mean = |of: &dyn Fn(&Agreement) -> f32| all.iter().map(of).sum::<f32>() / count as f32;
        let least = all.iter().map(|a| a.overlap).fold(1.0, f32::min);
        let colors = [0, 1].map(|m| [0, 1, 2].map(|i| mean(&|a| a.means[m][i]).round()));
        println!(
            "{name:<5} {:>6.1}% {:>5.1}%  {:>8.1}  {:>11.1}  {:?} {:?}",
            mean(&|a| a.overlap) * 100.0,
            least * 100.0,
            mean(&|a| a.color),
            mean(&|a| a.smoothed),
            colors[0],
            colors[1]
        );
    }
    sheet.save(&Path::new(&out).join("rocks.png"));

    let side = 480;
    let mut close = Sheet::new(side * 3, side * 2);
    for (i, (size, frame)) in [(0, 4), (0, 26), (1, 3), (1, 20), (2, 8), (2, 21)]
        .into_iter()
        .enumerate()
    {
        let zoom = side / (HALVES[size] * 2);
        let fine = model(gpu, &rocks, size, frame, zoom);
        let inset = (side - fine.side) / 2;
        let (left, top) = (i % 3 * side + inset, i / 3 * side + inset);
        close.square(left, top, fine.side, |x, y| fine.at(x, y));
    }
    close.save(&Path::new(&out).join("rocks_close.png"));
}
