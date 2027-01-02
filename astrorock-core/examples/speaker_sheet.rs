//! 1:1 comparison in the native palette. Run with the output directory as argument.
#[allow(dead_code)]
mod sheet;
use agg_gui_wgpu::HeadlessGpu;
use astrorock_core::{
    assets,
    hd_fleet::{Fleet, Kind, Object},
    rect::Rect,
    sequence,
};
use std::{fs::File, path::PathBuf};

fn main() {
    let folder = PathBuf::from(std::env::args().nth(1).unwrap());
    match std::env::args().nth(2).as_deref() {
        Some("guitar") => compare::<60>(folder, Kind::Guitar, sequence::health(), "guitar"),
        None => compare::<84>(folder, Kind::Speaker, sequence::speak(), "speaker"),
        _ => panic!("expected an output directory and optionally guitar"),
    }
}
fn compare<const N: usize>(
    folder: PathBuf,
    kind: Kind,
    seq: std::rc::Rc<sequence::FrameSequence>,
    name: &str,
) {
    let gpu = HeadlessGpu::shared().unwrap();
    let fleet = Fleet::default();
    let palette = assets::game_palette();

    let colors: Vec<_> = (0..=255)
        .map(|i| {
            let (r, g, b) = palette.color(i);
            [r, g, b]
        })
        .collect();
    let mut grid = vec![0u8; N * N * 4 * seq.frames.len() * 3];
    let mut scores = Vec::new();
    let mut raw = Vec::new();
    for (page, chunk) in seq.frames.chunks(25).enumerate() {
        let pic = sheet::rendered(gpu, N * 5, |ctx| {
            let objects = (0..chunk.len()).map(|i| Object {
                kind,
                x: (i % 5 * N + N / 2) as f32,
                y: (i / 5 * N + N / 2) as f32,
                frame: (page * 25 + i) as f32,
                variant: 0,
            });
            assert!(fleet.paint(
                ctx,
                (0., (5 * N) as f64 - 480., 640., 480.),
                &Rect::new(0, 0, 640, 480),
                objects,
                1.
            ));
        });
        for (i, art) in chunk.iter().enumerate() {
            let index = page * 25 + i;
            let mut original = sheet::Picture {
                side: N,
                rgba: vec![],
            };
            let mut reduced = sheet::Picture {
                side: N,
                rgba: vec![],
            };
            let (mut exact, mut union, mut error) = (0, 0, 0);
            for y in 0..N {
                for x in 0..N {
                    let xx = x as i32 - N as i32 / 2 + art.hot_x;
                    let yy = y as i32 - N as i32 / 2 + art.hot_y;
                    let c = if (0..art.width).contains(&xx) && (0..art.height).contains(&yy) {
                        art.get(xx, yy)
                    } else {
                        0
                    };
                    let old = if c == 0 { [0; 3] } else { colors[c as usize] };
                    let [r, g, b, a] = pic.at(i % 5 * N + x, i / 5 * N + y);
                    let visible = a > 0.5;
                    let hd = if visible {
                        [r as u8, g as u8, b as u8]
                    } else {
                        [0; 3]
                    };
                    let quant = if visible {
                        *colors[1..]
                            .iter()
                            .min_by_key(|col| {
                                (0..3)
                                    .map(|ch| (col[ch] as i32 - hd[ch] as i32).pow(2))
                                    .sum::<i32>()
                            })
                            .unwrap()
                    } else {
                        [0; 3]
                    };
                    let diff = std::array::from_fn(|ch| old[ch].abs_diff(quant[ch]));
                    if visible || c != 0 {
                        union += 1;
                        exact += u32::from(visible && c != 0 && old == quant);
                        error += diff.iter().map(|&v| v as u32).sum::<u32>();
                    }
                    let pixel = |[r, g, b]: [u8; 3], covered: bool| {
                        [r as f32, g as f32, b as f32, if covered { 1. } else { 0. }]
                    };
                    original.rgba.push(pixel(old, c != 0));
                    reduced.rgba.push(pixel(quant, visible));
                    for (j, rgb) in [old, hd, quant, diff].into_iter().enumerate() {
                        let k = ((index / 3 * N + y) * 12 * N + (index % 3 * 4 + j) * N + x) * 3;
                        grid[k..k + 3].copy_from_slice(&rgb);
                    }
                }
            }
            let score = sheet::compare(&original, &reduced);
            let values = [
                score.overlap * 100.,
                100. * exact as f32 / union as f32,
                error as f32 / (3 * union) as f32,
                score.smoothed,
            ];
            scores.push(values);
            raw.push(format!(
                "{index},{:.2},{:.2},{:.2},{:.2}",
                values[0], values[1], values[2], values[3]
            ));
        }
    }
    let means: [f32; 4] =
        std::array::from_fn(|j| scores.iter().map(|s| s[j]).sum::<f32>() / scores.len() as f32);
    println!(
        "Mean IoU {:.2}%, exact palette RGB {:.2}%, channel MAE {:.2}, smoothed CIE76 {:.2}",
        means[0], means[1], means[2], means[3]
    );
    std::fs::write(
        folder.join(format!("{name}.csv")),
        format!(
            "frame,overlap_percent,exact_rgb_percent,channel_mae,smoothed_delta_e\n{}\n",
            raw.join("\n")
        ),
    )
    .unwrap();
    let mut image = png::Encoder::new(
        File::create(folder.join(format!("{name}.png"))).unwrap(),
        (12 * N) as u32,
        (10 * N) as u32,
    );
    image.set_color(png::ColorType::Rgb);
    image
        .write_header()
        .unwrap()
        .write_image_data(&grid)
        .unwrap();
}
