//! Reconstruct the 1997 instrument panels from the actual indexed render,
//! so even remapped keys, live radar and score changes use the right glyphs.
//! A strip is rebuilt only when its source pixels change.
use crate::{
    game::{Game, Screen},
    palette::Palette,
};
use agg_gui::draw_ctx::{DrawCtx, ImageSampling};
use glam::Vec3;
use std::sync::Arc;

const W: usize = 640;
const H: usize = 480;
const SCALE: usize = 3;
const ROWS: usize = 24;
// Keep the radar in its own texture. Its blips can change every beat.
const EDGES: [usize; 4] = [0, 254, 385, W];

#[derive(Default)]
struct Strip {
    source: Vec<u8>,
    texture: Arc<Vec<u8>>,
}
#[derive(Default)]
pub(super) struct Instruments {
    strips: Vec<Strip>,
    state: Option<Screen>,
}

impl Instruments {
    pub(super) fn paint(
        &mut self,
        ctx: &mut dyn DrawCtx,
        game: &Game,
        (dx, dy, dw, dh): (f64, f64, f64, f64),
    ) {
        if self.state != Some(game.state) {
            self.strips.clear();
            self.state = Some(game.state);
        }
        self.strips.resize_with(H / ROWS * 3, Strip::default);
        let screen = &game.screen().bits;
        let colors = colors(game.current_palette());
        ctx.save();
        // The underlying game surface already has the correct fade.
        // Keep it during transitions to avoid blending the fade twice.
        if game.brightness() < 1.0 {
            ctx.restore();
            return;
        }
        let menu = game.state == Screen::Menu;
        let tally = game.state == Screen::Intermission && game.inter.close_level == 0;
        for (i, strip) in self.strips.iter_mut().enumerate() {
            let y = i / 3 * ROWS;
            let (left, right) = (EDGES[i % 3], EDGES[i % 3 + 1]);
            let width = right - left;
            let bar = y >= 384 && game.state != Screen::Traditional;
            if !menu
                && !tally
                && !bar
                && y >= 48
                && !(game.state == Screen::Traditional && y >= 408)
            {
                continue;
            }
            let src = left.saturating_sub(1)..(right + 1).min(W);
            let rows = screen[y.saturating_sub(1) * W..(y + ROWS + 1).min(H) * W]
                .as_chunks::<W>()
                .0
                .iter()
                .map(|r| &r[src.clone()]);
            if !rows.clone().eq(strip.source.chunks_exact(src.len())) {
                strip.source.clear();
                for row in rows {
                    strip.source.extend_from_slice(row);
                }
                let pixels = Arc::make_mut(&mut strip.texture);
                pixels.clear();
                pixels.reserve(width * ROWS * SCALE * SCALE * 4);
                for row in y..y + ROWS {
                    for sub in 0..SCALE {
                        for x in left..right {
                            let at = row * W + x;
                            let c = colors[screen[at] as usize];
                            let l = colors[screen[at - x.min(1)] as usize];
                            let r = colors[screen[at + usize::from(x + 1 < W)] as usize];
                            let t = colors[screen[at.saturating_sub(W).max(x)] as usize];
                            let b = colors[screen[(at + W).min((H - 1) * W + x)] as usize];
                            // Lift diagonal corners on type and one-pixel symbols.
                            // Preserve isolated stars, square counters and crossbars.
                            let vertical = if sub == 0 { t } else { b };
                            let diagonal = t != b && l != r && sub != 1;
                            let metal = (bar || menu)
                                && c.min_element() > 26.
                                && c.max_element() - c.min_element() < 85.;
                            let plate = if metal {
                                c * 0.55 + (l + r + t + b) * 0.1125
                            } else {
                                c
                            };
                            for col in 0..SCALE {
                                let side = if col == 0 { l } else { r };
                                let mut value = if diagonal && col != 1 && side == vertical {
                                    plate.lerp(side, 0.72)
                                } else {
                                    plate
                                };
                                if metal {
                                    // Restore fine brushed grain above the old dither.
                                    let u = x * SCALE + col;
                                    let v = row * SCALE + sub;
                                    let grain = hash(u / 17, v) * 6. + hash(u, v) * 3.;
                                    let bevel = (l + t - r - b) * 0.075;
                                    value += bevel + Vec3::splat(grain);
                                } else if menu && c.x > 95. && c.y < 32. && c.z < 32. {
                                    value *= 1.32;
                                }
                                pixels.extend(value.to_array().map(|v| v as u8));
                                pixels.push(255);
                            }
                        }
                    }
                }
            }
            ctx.draw_image_rgba_arc_sampled(
                &strip.texture,
                (width * SCALE) as u32,
                (ROWS * SCALE) as u32,
                dx + dw * left as f64 / W as f64,
                dy + dh * (H - y - ROWS) as f64 / H as f64,
                dw * width as f64 / W as f64,
                dh * ROWS as f64 / H as f64,
                ImageSampling::Smooth,
            );
        }
        ctx.restore();
    }
}
fn colors(palette: &Palette) -> [Vec3; 256] {
    std::array::from_fn(|i| {
        let (r, g, b) = palette.color(i as u8);
        Vec3::new(r as f32, g as f32, b as f32)
    })
}
fn hash(u: usize, v: usize) -> f32 {
    let mixed = (u as u32).wrapping_mul(1664525) ^ (v as u32).wrapping_mul(22695477);
    ((mixed ^ (mixed >> 9)).wrapping_mul(0x9e3779b9) >> 24) as f32 / 255. - 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};
    #[test]
    #[ignore = "requires GPU"]
    fn hd_monitor_reel() {
        let gpu = HeadlessGpu::shared().unwrap();
        let mut g = Game::new(None);
        g.menu.graphics = crate::settings::Graphics::Hd;
        let mut output = std::env::var_os("ASTROROCK_HD_REVIEW").map(|path| {
            let file =
                std::fs::File::create(std::path::PathBuf::from(path).join("monitor.png")).unwrap();
            let mut encoder = png::Encoder::new(file, 360, 204);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_animated(15 * 47, 0).unwrap();
            encoder.set_frame_delay(1, 10).unwrap();
            encoder.write_header().unwrap()
        });
        let mut rand = crate::rand::Rand::new();
        let mut events = crate::events::Events::new();
        for subject in [7, 0, 4, 3, 5, 2, 1, 6, 8, 9, 10, 11, 12, 13, 14] {
            g.menu.showcase.switch_to(subject);
            for beat in 0..150 {
                g.menu.showcase.update(&mut rand, &mut events, false);
                if beat < 9 || beat % 3 != 0 {
                    continue;
                }
                let mut frame = HeadlessFrame::new(gpu, 360, 204);
                frame
                    .try_render(agg_gui::Color::rgba(0., 0., 0., 1.), |ctx| {
                        g.paint_monitor(ctx, (-460., -558., 1280., 960.));
                    })
                    .unwrap();
                let data = frame.read_rgba().unwrap();
                if beat > 40 {
                    assert!(
                        data.as_chunks::<4>()
                            .0
                            .iter()
                            .any(|c| c[0].max(c[1]).max(c[2]) > 30),
                        "empty monitor {subject} at {beat}"
                    );
                }
                if let Some(writer) = &mut output {
                    writer.write_image_data(&data).unwrap();
                }
            }
        }
    }

    #[test]
    #[ignore = "requires GPU"]
    fn hd_game_screens() {
        let gpu = HeadlessGpu::shared().expect("GPU");
        let mut g = Game::new(None);
        g.menu.graphics = crate::settings::Graphics::Hd;
        let mut panels = Instruments::default();
        let mut draw = |g: &mut Game, name: &str| {
            g.compose_surface(true);
            let mut rgba = Vec::new();
            g.current_palette().frame_to_rgba(g.screen(), &mut rgba);
            let mut frame = HeadlessFrame::new(gpu, 1280, 960);
            frame
                .try_render(agg_gui::Color::rgba(0., 0., 0., 1.), |ctx| {
                    let area = (0., 0., 1280., 960.);
                    ctx.draw_image_rgba_arc(&Arc::new(rgba), 640, 480, 0., 0., 1280., 960.);
                    panels.paint(ctx, g, area);
                    g.paint_pictures(ctx, area);
                })
                .unwrap();
            let pixels = frame.read_rgba().unwrap();
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[0].max(p[1]).max(p[2]) > 70)
                    .count()
                    > 300
            );
            if let Some(path) = std::env::var_os("ASTROROCK_HD_REVIEW") {
                let file = std::fs::File::create(
                    std::path::PathBuf::from(path).join(format!("{name}.png")),
                )
                .unwrap();
                let mut image = png::Encoder::new(file, 1280, 960);
                image.set_color(png::ColorType::Rgba);
                image
                    .write_header()
                    .unwrap()
                    .write_image_data(&pixels)
                    .unwrap();
            }
        };
        g.menu.showcase.switch_to(4);
        for i in 0..35 {
            g.advance(i * 34);
        }
        draw(&mut g, "menu");
        g.menu.page = crate::menu::Page::Help;
        g.menu.cur_help = 7;
        g.menu.showcase.switch_to(7);
        for i in 35..67 {
            g.advance(i * 34);
        }
        draw(&mut g, "help");
        g.start_traditional();
        draw(&mut g, "traditional");
        for level in [1, 5, 12] {
            g.start_demo(level, 110);
            for _ in 0..54 {
                g.demo_run_beat();
            }
            draw(&mut g, &format!("level-{level}"));
        }
        g.ship.num_super_shots = 16;
        g.ship.num_power_shots = 25;
        g.ship.num_bombs = 4;
        g.ship.num_spreads = 8;
        g.ship.num_rapids = 32;
        draw(&mut g, "instruments");
    }
}
