//! # The ship's hull around the picture
//!
//! The start screen's own riveted plate, darkened, carried on past the edges
//! of the picture, and the round metal ports set into it as buttons.

use std::sync::Arc;

use agg_gui::color::Color;
use agg_gui::draw_ctx::DrawCtx;
use agg_gui::geometry::Rect as GuiRect;
use agg_gui::paints::{GradientSpread, GradientStop, LinearGradientPaint, RadialGradientPaint};
use agg_gui::text::Font;
use agg_gui::TransAffine;

use crate::assets;

/// A patch of plain plate on the start screen, and one of its rivets:
/// x, y, w, h.
const PATCH: (usize, usize, usize, usize) = (48, 84, 120, 76);
const RIVET: (usize, usize, usize, usize) = (7, 89, 24, 24);
/// How much of the start screen's light falls on the hull, so that it stays
/// behind the picture.
const LIGHT: f64 = 0.62;
/// Across a rivet.
const RIVET_PX: f64 = 24.0;

fn rgba(r: u8, g: u8, b: u8, a: f64) -> Color {
    Color::from_rgba8(r, g, b, (a * 255.0) as u8)
}

fn stop(offset: f64, color: Color) -> GradientStop {
    GradientStop { offset, color }
}

fn fill_gradient(ctx: &mut dyn DrawCtx, from: (f64, f64), to: (f64, f64), stops: &[GradientStop]) {
    ctx.set_fill_linear_gradient(LinearGradientPaint {
        x1: from.0,
        y1: from.1,
        x2: to.0,
        y2: to.1,
        transform: TransAffine::new(),
        spread: GradientSpread::Pad,
        stops: stops.to_vec(),
    });
    ctx.fill();
}

/// A disc shaded from its middle out.
fn disc(ctx: &mut dyn DrawCtx, x: f64, y: f64, r: f64, stops: &[GradientStop]) {
    ctx.begin_path();
    ctx.circle(x, y, r);
    ctx.set_fill_radial_gradient(RadialGradientPaint {
        cx: x,
        cy: y,
        r,
        fx: x,
        fy: y,
        fr: 0.0,
        transform: TransAffine::new(),
        spread: GradientSpread::Pad,
        stops: stops.to_vec(),
    });
    ctx.fill();
}

/// How a port looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lamp {
    /// A switch that is on.
    On,
    /// A switch that is off: dim, with a stroke through it.
    Off,
    /// Something to press.
    Idle,
    /// Under a finger.
    Held,
}

impl Lamp {
    pub fn switch(on: bool) -> Lamp {
        if on {
            Lamp::On
        } else {
            Lamp::Off
        }
    }

    pub fn button(held: bool) -> Lamp {
        if held {
            Lamp::Held
        } else {
            Lamp::Idle
        }
    }

    fn color(self) -> Color {
        match self {
            Lamp::On | Lamp::Held => Color::from_rgb8(255, 74, 53),
            Lamp::Off => Color::from_rgb8(125, 58, 53),
            Lamp::Idle => Color::from_rgb8(217, 220, 238),
        }
    }
}

/// What is shown in a port.
pub enum Mark<'a> {
    Icon(char),
    Word(&'a str),
}

/// The metal, cut once from the start screen, and the fonts for its buttons.
pub struct Hull {
    plate: Arc<Vec<u8>>,
    rivet: Arc<Vec<u8>>,
    icons: Arc<Font>,
    words: Arc<Font>,
}

impl Hull {
    pub fn new(icons: Arc<Font>, words: Arc<Font>) -> Self {
        let art = assets::frame_from_indexed_png(assets::START_PNG);
        let palette = assets::palette_from_indexed_png(assets::START_PNG);
        let pixel = |x: usize, y: usize| {
            let (r, g, b) = palette.color(art.get(x as i32, y as i32));
            [r, g, b].map(f64::from)
        };

        // Mirrored both ways, the patch meets itself without a seam.
        let (px, py, pw, ph) = PATCH;
        let mut plate = Vec::with_capacity(pw * ph * 16);
        for y in 0..2 * ph {
            for x in 0..2 * pw {
                let c = pixel(px + x.min(2 * pw - 1 - x), py + y.min(2 * ph - 1 - y));
                plate.extend(c.map(|v| (v * LIGHT) as u8));
                plate.push(255);
            }
        }

        // The rivet's head alone, round.
        let (rx, ry, rw, rh) = RIVET;
        let mut rivet = Vec::with_capacity(rw * rh * 4);
        for y in 0..rh {
            for x in 0..rw {
                let middle = rw as f64 / 2.0;
                let away = (x as f64 + 0.5 - middle).hypot(y as f64 + 0.5 - middle);
                rivet.extend(pixel(rx + x, ry + y).map(|v| v as u8));
                rivet.push(((middle - away).clamp(0.0, 1.0) * 255.0) as u8);
            }
        }
        Self {
            plate: Arc::new(plate),
            rivet: Arc::new(rivet),
            icons,
            words,
        }
    }

    /// Cover `r` with plate.
    pub fn plate(&self, ctx: &mut dyn DrawCtx, r: &GuiRect) {
        if r.width <= 0.0 || r.height <= 0.0 {
            return;
        }
        let (pw, ph) = (2 * PATCH.2, 2 * PATCH.3);
        let (tw, th) = (pw as f64, ph as f64);
        ctx.save();
        ctx.clip_rect(r.x, r.y, r.width, r.height);
        for row in 0..(r.height / th).ceil() as usize {
            for col in 0..(r.width / tw).ceil() as usize {
                let x = r.x + col as f64 * tw;
                let y = r.y + r.height - (row + 1) as f64 * th;
                ctx.draw_image_rgba_arc(&self.plate, pw as u32, ph as u32, x, y, tw, th);
            }
        }
        ctx.restore();
    }

    /// The hull on every side of the picture, which sits a little below it.
    pub fn around(&self, ctx: &mut dyn DrawCtx, w: f64, h: f64, game: (f64, f64, f64, f64)) {
        let (x, y, gw, gh) = game;
        let (right, top) = (x + gw, y + gh);
        self.plate(ctx, &GuiRect::new(0.0, 0.0, x, h));
        self.plate(ctx, &GuiRect::new(right, 0.0, w - right, h));
        self.plate(ctx, &GuiRect::new(x, 0.0, gw, y));
        self.plate(ctx, &GuiRect::new(x, top, gw, h - top));

        const DEEP: f64 = 12.0;
        let shade = [
            stop(0.0, rgba(0, 0, 0, 0.85)),
            stop(1.0, rgba(0, 0, 0, 0.0)),
        ];
        let mut edge = |rect: (f64, f64, f64, f64), from, to| {
            ctx.begin_path();
            ctx.rect(rect.0, rect.1, rect.2, rect.3);
            fill_gradient(ctx, from, to, &shade);
        };
        if x > 0.0 {
            edge((x - DEEP, y, DEEP, gh), (x, 0.0), (x - DEEP, 0.0));
        }
        if right < w {
            edge((right, y, DEEP, gh), (right, 0.0), (right + DEEP, 0.0));
        }
        if y > 0.0 {
            edge((x, y - DEEP, gw, DEEP), (0.0, y), (0.0, y - DEEP));
        }
        if top < h {
            edge((x, top, gw, DEEP), (0.0, top), (0.0, top + DEEP));
        }
    }

    /// A rivet in each corner of a panel.
    pub fn rivets(&self, ctx: &mut dyn DrawCtx, panel: &GuiRect) {
        const IN: f64 = 16.0;
        let far = IN + RIVET_PX;
        for x in [panel.x + IN, panel.x + panel.width - far] {
            for y in [panel.y + IN, panel.y + panel.height - far] {
                let r = RIVET_PX / 2.0;
                let shadow = [stop(0.6, rgba(0, 0, 0, 0.6)), stop(1.0, rgba(0, 0, 0, 0.0))];
                disc(ctx, x + r + 2.0, y + r - 2.0, r + 5.0, &shadow);
                let (w, h) = (RIVET.2 as u32, RIVET.3 as u32);
                ctx.draw_image_rgba_arc(&self.rivet, w, h, x, y, RIVET_PX, RIVET_PX);
            }
        }
    }

    /// A loose plate laid over the picture, with a bright edge.
    pub fn panel(&self, ctx: &mut dyn DrawCtx, r: &GuiRect) {
        let mut frame = |grow: f64, color: Color| {
            ctx.set_fill_color(color);
            ctx.begin_path();
            ctx.rect(
                r.x - grow,
                r.y - grow,
                r.width + 2.0 * grow,
                r.height + 2.0 * grow,
            );
            ctx.fill();
        };
        frame(5.0, rgba(0, 0, 0, 0.5));
        frame(2.0, Color::from_rgb8(163, 164, 191));
        self.plate(ctx, r);
    }

    /// One round button filling the square `r`.
    pub fn port(&self, ctx: &mut dyn DrawCtx, r: &GuiRect, mark: &Mark, lamp: Lamp) {
        let radius = r.width / 2.0;
        let (x, y) = (r.x + radius, r.y + r.height / 2.0);
        let rim = (r.width * 0.085).max(3.5);

        let out = radius + 7.0;
        let shadow = [
            stop((radius - 2.0) / out, rgba(0, 0, 0, 0.6)),
            stop(1.0, rgba(0, 0, 0, 0.0)),
        ];
        disc(ctx, x, y - 3.0, out, &shadow);
        ctx.set_fill_color(Color::from_rgb8(42, 43, 56));
        ctx.begin_path();
        ctx.circle(x, y, radius + 1.0);
        ctx.fill();
        ctx.begin_path();
        ctx.circle(x, y, radius);
        let metal = [
            stop(0.0, Color::from_rgb8(226, 227, 242)),
            stop(0.5, Color::from_rgb8(163, 164, 191)),
            stop(1.0, Color::from_rgb8(103, 104, 130)),
        ];
        fill_gradient(ctx, (x, y + radius), (x, y - radius), &metal);
        let glass = match lamp {
            Lamp::Held => [
                stop(0.0, Color::from_rgb8(74, 16, 12)),
                stop(1.0, Color::from_rgb8(12, 2, 3)),
            ],
            _ => [
                stop(0.0, Color::from_rgb8(9, 9, 13)),
                stop(1.0, Color::from_rgb8(2, 2, 3)),
            ],
        };
        disc(ctx, x, y, radius - rim, &glass);

        if matches!(lamp, Lamp::On | Lamp::Held) {
            let glow = [
                stop(0.0, rgba(255, 60, 40, 0.42)),
                stop(1.0, rgba(255, 60, 40, 0.0)),
            ];
            disc(ctx, x, y, radius - rim, &glow);
        }
        ctx.set_fill_color(lamp.color());
        match mark {
            Mark::Icon(glyph) => self.icon(ctx, *glyph, (x, y), r.width * 0.42),
            Mark::Word(word) => {
                let px = r.width * 0.36;
                ctx.set_font(self.words.clone());
                ctx.set_font_size(px);
                let wide = ctx.measure_text(word).map_or(0.0, |m| m.width);
                let baseline = y - self.words.cap_height_px(px) / 2.0;
                ctx.fill_text(word, x - wide / 2.0, baseline);
            }
        }
        if lamp == Lamp::Off {
            let reach = r.width * 0.2;
            ctx.set_stroke_color(lamp.color());
            ctx.set_line_width((r.width * 0.045).max(2.0));
            ctx.begin_path();
            ctx.move_to(x - reach, y - reach);
            ctx.line_to(x + reach, y + reach);
            ctx.stroke();
        }
    }

    /// An icon whose longer side is `px`, centred on what is drawn of it.
    fn icon(&self, ctx: &mut dyn DrawCtx, glyph: char, (x, y): (f64, f64), px: f64) {
        let Some((x0, y0, x1, y1)) = self.icons.glyph_visual_rect(glyph, 1.0) else {
            return;
        };
        let size = px / (x1 - x0).max(y1 - y0);
        ctx.set_font(self.icons.clone());
        ctx.set_font_size(size);
        ctx.fill_text(
            glyph.encode_utf8(&mut [0; 4]),
            x - (x0 + x1) / 2.0 * size,
            y - (y0 + y1) / 2.0 * size,
        );
    }
}
