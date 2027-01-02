//! cargo run -p astrorock-core --example thrust_sheet -- OUT_DIR
//! Render directly over space. Additive light has zero alpha outside
//! the ship, so recovering coverage from black/white renders loses it.
use agg_gui_wgpu::HeadlessGpu;
use astrorock_core::hd_ship::{HdShip, ShipEffects};

mod effects;
use effects::CELL;

fn draw(
    gpu: &HeadlessGpu,
    ship: &HdShip,
    heading: f32,
    thrust: Option<usize>,
    zoom: usize,
) -> Vec<u8> {
    effects::render(
        gpu,
        ship,
        heading,
        ShipEffects {
            thrust,
            shield_phase: None,
            shot: None,
        },
        zoom,
    )
}

fn main() {
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let ship = HdShip::new();
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    // Slow turn, with the five thrust pictures still cycling at 30 Hz.
    let path = std::path::Path::new(&out).join("thrust.png");
    let side = (CELL * 5) as u32;
    let mut animation = png::Encoder::new(std::fs::File::create(path).unwrap(), side, side);
    animation.set_color(png::ColorType::Rgba);
    animation.set_animated(160, 0).unwrap();
    animation.set_frame_delay(1, 30).unwrap();
    let mut writer = animation.write_header().unwrap();
    for i in 0..160 {
        let rgba = draw(gpu, &ship, i as f32 / 5.0, Some(i % 5), 5);
        writer.write_image_data(&rgba).unwrap();
    }
    writer.finish().unwrap();

    for (file, cols, rows, zoom) in [("turn.png", 8, 4, 4), ("engines.png", 3, 2, 7)] {
        let side = CELL * zoom;
        let mut bytes = vec![0; side * side * 4 * cols * rows];
        for i in 0..cols * rows {
            let heading = if rows == 4 {
                i as f32
            } else {
                [0.0, 0.0, 3.5, 8.0, 13.0, 22.0][i]
            };
            let thrust = (rows == 4 || i != 0).then_some(i % 5);
            let frame = draw(gpu, &ship, heading, thrust, zoom);
            for (line, pixels) in frame.chunks_exact(side * 4).enumerate() {
                let start = ((i / cols * side + line) * cols + i % cols) * side * 4;
                bytes[start..start + pixels.len()].copy_from_slice(pixels);
            }
        }
        let path = std::path::Path::new(&out).join(file);
        let mut png = png::Encoder::new(
            std::fs::File::create(path).unwrap(),
            (cols * side) as u32,
            (rows * side) as u32,
        );
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .unwrap()
            .write_image_data(&bytes)
            .unwrap();
    }
}

#[test]
#[ignore = "requires a GPU"]
fn jets_follow_every_heading_and_flicker() {
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let ship = HdShip::new();
    for i in 0..64 {
        let heading = i as f32 * 0.5;
        let idle = draw(gpu, &ship, heading, None, 1);
        let firing = draw(gpu, &ship, heading, Some(i % 5), 1);
        let (sin, cos) = (heading * std::f32::consts::TAU / 32.0).sin_cos();
        let mut energy = 0;
        for (index, (a, b)) in idle
            .as_chunks::<4>()
            .0
            .iter()
            .zip(firing.as_chunks::<4>().0)
            .enumerate()
        {
            let blue = b[2].saturating_sub(a[2]);
            if blue < 12 {
                continue;
            }
            let x = (index % CELL) as f32 - 35.5;
            let y = (index / CELL) as f32 - 35.5;
            assert!(-x * sin + y * cos > 3.0, "light ahead at {heading}");
            assert!(x.abs().max(y.abs()) < 35.0, "clipping at {heading}");
            energy += u32::from(blue);
        }
        assert!(energy > 1000, "missing exhaust at {heading}");
    }
    let frames: Vec<_> = (0..5).map(|i| draw(gpu, &ship, 0.0, Some(i), 2)).collect();
    for i in 0..5 {
        assert!(frames[i] != frames[(i + 1) % 5]);
    }
}
