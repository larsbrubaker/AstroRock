//! Render a slow HD turn with and without thrust, including a pulse at
//! a fixed heading. Run with cargo run -p astrorock-core --example shield_sheet -- OUT_DIR
use agg_gui_wgpu::HeadlessGpu;
use astrorock_core::hd_ship::{HdShip, ShipEffects};

mod effects;
use effects::{render, CELL};

fn main() {
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let ship = HdShip::new();
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let path = std::path::Path::new(&out).join("shield.png");
    let side = (CELL * 5) as u32;
    let mut animation = png::Encoder::new(std::fs::File::create(path).unwrap(), side, side);
    animation.set_color(png::ColorType::Rgba);
    animation.set_animated(180, 0).unwrap();
    animation.set_frame_delay(1, 30).unwrap();
    let mut writer = animation.write_header().unwrap();
    for i in 0usize..180 {
        let heading = 3.5 + i.saturating_sub(30) as f32 * 32.0 / 150.0;
        let state = ShipEffects {
            thrust: (60..150).contains(&i).then_some(i % 5),
            shield_phase: Some(i as f32 / 30.0),
            shot: Some((astrorock_core::shots::ShotTier::Normal, (i % 12) as f32)),
        };
        let rgba = render(gpu, &ship, heading, state, 5);
        writer.write_image_data(&rgba).unwrap();
    }
    writer.finish().unwrap();
    compare(gpu, &ship, std::path::Path::new(&out));
}

// Each row shows the 1997 shield and hull, HD at the same pixel count,
// then HD at full resolution. Both sprite layers use the game palette.
fn compare(gpu: &HeadlessGpu, ship: &HdShip, out: &std::path::Path) {
    use astrorock_core::{assets, sequence};
    let palette = assets::game_palette();
    let red = assets::remap_table(assets::PLRRED_PAL);
    let headings = [0, 4, 8, 16];
    let zoom = 4;
    let side = CELL * zoom;
    let mut pixels = Vec::new();
    for heading in headings {
        let mut original = vec![[6, 6, 15, 255]; CELL * CELL];
        for (frames, remap) in [(sequence::shield(), false), (sequence::ship(), true)] {
            let art = &frames.frames[heading];
            for y in 0..art.height {
                for x in 0..art.width {
                    let c = art.get(x, y);
                    if c != 0 {
                        let (r, g, b) = palette.color(if remap { red[c as usize] } else { c });
                        let col = (36 + x - art.hot_x) as usize;
                        let row = (36 + y - art.hot_y) as usize;
                        original[row * CELL + col] = [r, g, b, 255];
                    }
                }
            }
        }
        let state = ShipEffects {
            thrust: None,
            shield_phase: Some(heading as f32 / 32.0),
            shot: None,
        };
        let small = render(gpu, ship, heading as f32, state, 1);
        let large = render(gpu, ship, heading as f32, state, zoom);
        for y in 0..side {
            let at = |x: usize| y / zoom * CELL + x / zoom;
            for x in 0..side {
                pixels.extend(original[at(x)]);
            }
            for x in 0..side {
                pixels.extend_from_slice(&small[4 * at(x)..4 * at(x) + 4]);
            }
            pixels.extend_from_slice(&large[y * side * 4..(y + 1) * side * 4]);
        }
    }
    let file = std::fs::File::create(out.join("shield-comparison.png")).unwrap();
    let mut image = png::Encoder::new(file, (3 * side) as u32, (headings.len() * side) as u32);
    image.set_color(png::ColorType::Rgba);
    image
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
}

#[test]
#[ignore = "requires a GPU"]
fn field_surrounds_and_lights_the_turning_ship() {
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let ship = HdShip::new();
    let draws = |heading, thrust, shield_phase| {
        render(
            gpu,
            &ship,
            heading,
            ShipEffects {
                thrust,
                shield_phase,
                shot: None,
            },
            1,
        )
    };
    for i in 0..64 {
        let heading = i as f32 * 0.5;
        let thrust = (i % 2 != 0).then_some(i % 5);
        let bare = draws(heading, thrust, None);
        let field = draws(heading, thrust, Some(i as f32 / 30.0));
        let mut hull = 0;
        let mut space = 0;
        for (j, (a, b)) in bare
            .as_chunks::<4>()
            .0
            .iter()
            .zip(field.as_chunks::<4>().0)
            .enumerate()
        {
            if b[2].saturating_sub(a[2]) < 18 {
                continue;
            }
            let x = j % CELL;
            let y = j / CELL;
            assert!(
                x > 0 && y > 0 && x < CELL - 1 && y < CELL - 1,
                "clipped at {heading}"
            );
            if a[0] > 100 {
                hull += 1;
            }
            if a[2] < 20 && a[0] < 20 {
                space += 1;
            }
        }
        assert!(space > 130, "missing field at {heading}: {space}");
        assert!(hull > 35, "missing reflected light at {heading}: {hull}");
    }
    // With the nose facing us both muzzle flashes must emerge through
    // the shield, on opposite sides of the grille.
    let firing = |shot| {
        render(
            gpu,
            &ship,
            16.0,
            ShipEffects {
                thrust: Some(0),
                shield_phase: Some(0.25),
                shot,
            },
            2,
        )
    };
    let dark = firing(None);
    let flash = firing(Some((astrorock_core::shots::ShotTier::Power, 0.0)));
    let mut visible = [0; 2];
    for (i, (a, b)) in dark
        .as_chunks::<4>()
        .0
        .iter()
        .zip(flash.as_chunks::<4>().0)
        .enumerate()
    {
        if b[0].saturating_sub(a[0]) > 35 && i / (2 * CELL) > CELL + 30 {
            visible[usize::from(i % (2 * CELL) >= CELL)] += 1;
        }
    }
    assert!(visible.iter().all(|&n| n > 3), "muzzle flashes {visible:?}");

    let idle = draws(0.0, None, None);
    assert!(draws(0.0, None, Some(0.0)) != draws(0.0, None, Some(0.5)));
    assert!(draws(0.0, None, Some(0.0)) == draws(0.0, None, Some(1.0)));
    assert!(
        idle == draws(0.0, None, None),
        "light stuck on after release"
    );
}

#[test]
#[ignore = "requires a GPU"]
fn shot_color_reaches_hull_and_shield_and_fades() {
    use astrorock_core::shots::ShotTier;
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let ship = HdShip::new();
    let draw = |shot, shield_phase| {
        render(
            gpu,
            &ship,
            8.0,
            ShipEffects {
                shot,
                shield_phase,
                thrust: None,
            },
            3,
        )
    };
    for shield in [None, Some(0.25)] {
        let idle = draw(None, shield);
        for tier in [ShotTier::Normal, ShotTier::Power, ShotTier::Super] {
            let lit = draw(Some((tier, 0.5)), shield);
            assert!(draw(Some((tier, 4.0)), shield) == idle);
            let mut gain = [0u32; 3];
            // Nose behind the barrels, or the shield just beyond the hull.
            // Exclude the flashes themselves at x = +22 and beyond.
            for y in 0..CELL * 3 {
                for x in 3 * 49..3 * 55 {
                    let j = (y * CELL * 3 + x) * 4;
                    if shield.is_some() != (idle[j..j + 3].iter().max().unwrap() < &55) {
                        continue;
                    }
                    for c in 0..3 {
                        gain[c] += lit[j + c].saturating_sub(idle[j + c]) as u32;
                    }
                }
            }
            let [r, g, b] = gain;
            assert!(r + g + b > 300, "{tier:?} {shield:?} {gain:?}");
            assert!(
                match tier {
                    ShotTier::Normal => b > r && g > r,
                    ShotTier::Power => r > g && r > b,
                    ShotTier::Super => r + g > 2 * b && g > b,
                    _ => unreachable!(),
                },
                "{tier:?} {shield:?} {gain:?}"
            );
        }
    }
}
