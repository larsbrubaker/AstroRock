//! Render every new fleet model beside the corresponding 1997 sprite.
//! cargo run -p astrorock-core --example fleet_sheet -- OUT_DIR
//! Use --measure in place of OUT_DIR for native-pixel overlap and CIE76.
#[allow(dead_code)]
mod sheet;
use agg_gui::Color;
use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};
use astrorock_core::{
    assets,
    hd_fleet::{Fleet, Kind, Object},
    rect::Rect,
    sequence,
};
use std::{fs::File, path::PathBuf};

const CELL: usize = 84;
const W: usize = CELL * 6;
const H: usize = CELL * 5;

fn main() {
    let gpu = HeadlessGpu::shared().unwrap();
    let fleet = Fleet::default();
    let palette = assets::game_palette();
    let subjects = [
        (Kind::Hunter, sequence::hk()),
        (Kind::Bomber, sequence::bomber()),
        (Kind::Fast, sequence::fastdeth()),
        (Kind::Gloop, sequence::gloop()),
        (Kind::Spike, sequence::spkball()),
        (Kind::Speaker, sequence::speak()),
        (Kind::Rapid, sequence::rapid()),
        (Kind::Spread, sequence::spred()),
        (Kind::Shield, sequence::pows()),
        (Kind::Power, sequence::gun01()),
        (Kind::Super, sequence::gun02()),
        (Kind::Guitar, sequence::health()),
        (Kind::Life, sequence::one_up()),
        (Kind::Razor, sequence::bombg()),
        (Kind::Razor, sequence::bomb()),
    ];
    let folder = PathBuf::from(std::env::args().nth(1).unwrap());
    if folder == std::path::Path::new("--measure") {
        for (kind, seq) in subjects {
            let mut overlap = 0.;
            let mut worst = 1.0_f32;
            let mut error = 0.;
            let mut mean = [0.; 2];
            for (n, chunk) in seq.frames.chunks(25).enumerate() {
                let sheet = sheet::rendered(gpu, 5 * CELL, |ctx| {
                    let objects = (0..chunk.len()).map(|i| Object {
                        kind,
                        x: ((i % 5) * CELL + CELL / 2) as f32,
                        y: ((i / 5) * CELL + CELL / 2) as f32,
                        frame: (n * 25 + i) as f32,
                        variant: usize::from(seq.num_frames == 3),
                    });
                    assert!(fleet.paint(
                        ctx,
                        (0., (5 * CELL) as f64 - 480., 640., 480.),
                        &Rect::new(0, 0, 640, 480),
                        objects,
                        1.0
                    ));
                });
                for (i, art) in chunk.iter().enumerate() {
                    let mut old = sheet::Picture {
                        side: CELL,
                        rgba: Vec::new(),
                    };
                    let mut new = sheet::Picture {
                        side: CELL,
                        rgba: Vec::new(),
                    };
                    for y in 0..CELL {
                        for x in 0..CELL {
                            new.rgba
                                .push(sheet.at((i % 5) * CELL + x, (i / 5) * CELL + y));
                            let xx = x as i32 - CELL as i32 / 2 + art.hot_x;
                            let yy = y as i32 - CELL as i32 / 2 + art.hot_y;
                            let c = if (0..art.width).contains(&xx) && (0..art.height).contains(&yy)
                            {
                                art.get(xx, yy)
                            } else {
                                0
                            };
                            let (r, g, b) = palette.color(c);
                            old.rgba.push([
                                r as f32,
                                g as f32,
                                b as f32,
                                if c > 0 { 1. } else { 0. },
                            ]);
                        }
                    }
                    let score = sheet::compare(&old, &new);
                    overlap += score.overlap;
                    worst = worst.min(score.overlap);
                    error += score.smoothed;
                    for (out, rgb) in mean.iter_mut().zip(score.means) {
                        *out += rgb.iter().sum::<f32>() / 3.;
                    }
                }
            }
            let count = seq.frames.len() as f32;
            println!("{kind:?} {count} frames IoU {:.2}% worst {:.2}% smoothed ΔE {:.1} RGB mean {:.0} vs {:.0}",100.*overlap/count,100.*worst,error/count,mean[0]/count,mean[1]/count);
        }
        return;
    }
    motion(gpu, &fleet, &folder);
    let playhead = |kind: Kind, count: u32, t: f32| {
        if matches!(kind, Kind::Spike) {
            // One pass through each axis (middle one reversed), then the
            // type-3 attack with a 30-beat pause, and a brief closed hold.
            let beat = t * 110.;
            match beat {
                b if b < 20. => b,
                b if b < 40. => 60. - b,
                b if b < 69. => b,
                b if b < 99. => 69.,
                b => (168. - b).max(60.),
            }
        } else {
            t * count as f32
        }
    };
    let render = |zoom: usize, t: f32| {
        let mut frame = HeadlessFrame::new(gpu, (W * zoom) as u32, (H * zoom) as u32);
        let mut objects = Vec::new();
        for (i, (kind, seq)) in subjects.iter().enumerate() {
            objects.push(Object {
                kind: *kind,
                x: ((i % 3 * 2 + 1) * CELL + CELL / 2) as f32,
                y: (i / 3 * CELL + CELL / 2) as f32,
                frame: playhead(*kind, seq.num_frames, t),
                variant: usize::from(seq.num_frames == 3),
            });
        }
        frame
            .try_render(Color::rgba(0.025, 0.025, 0.06, 1.0), |ctx| {
                let s = zoom as f64;
                assert!(fleet.paint(
                    ctx,
                    (0., (H as f64 - 480.) * s, 640. * s, 480. * s),
                    &Rect::new(0, 0, 640, 480),
                    objects,
                    1.0
                ));
            })
            .unwrap();
        let mut rgba = frame.read_rgba().unwrap();
        for (i, (kind, seq)) in subjects.iter().enumerate() {
            let art = &seq.frames
                [(playhead(*kind, seq.num_frames, t).round() as usize) % seq.frames.len()];
            let left = i % 3 * 2 * CELL + CELL / 2 - art.hot_x as usize;
            let top = i / 3 * CELL + CELL / 2 - art.hot_y as usize;
            let mut hd_pixels = 0;
            for y in 0..CELL * zoom {
                for x in 0..CELL * zoom {
                    let u = (i % 3 * 2 + 1) * CELL * zoom + x;
                    let v = i / 3 * CELL * zoom + y;
                    let k = (v * W * zoom + u) * 4;
                    if rgba[k..k + 3].iter().any(|&v| v > 55) {
                        hd_pixels += 1;
                    }
                    if x == 0 || y == 0 {
                        rgba[k..k + 3].copy_from_slice(&[33, 37, 51]);
                        let k = k - 4 * CELL * zoom;
                        rgba[k..k + 3].copy_from_slice(&[33, 37, 51]);
                    }
                }
            }
            assert!(hd_pixels > 20, "missing model {i}");
            for y in 0..art.height {
                for x in 0..art.width {
                    let c = art.get(x, y);
                    if c == 0 {
                        continue;
                    }
                    let (r, g, b) = palette.color(c);
                    for j in 0..zoom {
                        for k in 0..zoom {
                            let u = (left + x as usize) * zoom + k;
                            let v = (top + y as usize) * zoom + j;
                            let at = (v * W * zoom + u) * 4;
                            rgba[at..at + 3].copy_from_slice(&[r, g, b]);
                        }
                    }
                }
            }
        }
        rgba
    };
    for (name, zoom, count) in [("fleet", 4, 1), ("rotation", 2, 132)] {
        let file = File::create(folder.join(format!("{name}.png"))).unwrap();
        let mut image = png::Encoder::new(file, (W * zoom) as u32, (H * zoom) as u32);
        image.set_color(png::ColorType::Rgba);
        if count > 1 {
            image.set_animated(count, 0).unwrap();
            image.set_frame_delay(1, 24).unwrap();
        }
        let mut writer = image.write_header().unwrap();
        for n in 0..count {
            writer
                .write_image_data(&render(zoom, (0.125 + n as f32 / count as f32).fract()))
                .unwrap();
        }
        writer.finish().unwrap();
    }
}

/// Run the same HD clocks as the game for eight seconds at 30 Hz.
/// Unlike the comparison grid, this does not normalize every cycle to one loop.
fn motion(gpu: &HeadlessGpu, fleet: &Fleet, folder: &std::path::Path) {
    use astrorock_core::hd_fleet::{gloop_phase, SHIELD_RATE};
    let mut image = png::Encoder::new(File::create(folder.join("motion.png")).unwrap(), 720, 416);
    image.set_color(png::ColorType::Rgba);
    image.set_animated(240, 0).unwrap();
    image.set_frame_delay(1, 30).unwrap();
    let mut writer = image.write_header().unwrap();
    for beat in 0..240 {
        let t = beat as f32;
        let models = [
            (Kind::Gloop, gloop_phase(t, 0), 0),
            (Kind::Gloop, gloop_phase(-t, 1), 0),
            (Kind::Gloop, gloop_phase(t, 2), 0),
            (Kind::Shield, t * SHIELD_RATE, 0),
            (Kind::Razor, t, 0),
            (Kind::Razor, t, 1),
        ];
        let mut frame = HeadlessFrame::new(gpu, 720, 416);
        frame
            .try_render(Color::rgba(0.025, 0.025, 0.06, 1.0), |ctx| {
                let objects = models
                    .iter()
                    .enumerate()
                    .map(|(i, &(kind, frame, variant))| Object {
                        kind,
                        frame,
                        variant,
                        x: (30 + 60 * (i % 3)) as f32,
                        y: (26 + 52 * (i / 3)) as f32,
                    });
                assert!(fleet.paint(
                    ctx,
                    (0., 416. - 480. * 4., 640. * 4., 480. * 4.),
                    &Rect::new(0, 0, 640, 480),
                    objects,
                    1.
                ));
            })
            .unwrap();
        writer
            .write_image_data(&frame.read_rgba().unwrap())
            .unwrap();
    }
    writer.finish().unwrap();
}
