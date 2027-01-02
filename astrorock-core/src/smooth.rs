//! Sprites where they are, not at the nearest pixel.
//!
//! The 1997 screen is 640x480 whole pixels, 30 times a second. Seen on a
//! screen several times as sharp and twice as fast, small things on it hop.
//! What gains from it is handed to the window as pictures instead, which it
//! can put between pixels, turn to any angle and add to what is behind them.
//! In Traditional mode that is everything that moves (traditional/draw.rs),
//! in the full game the ship and the explosions (play_pictures.rs).

#[path = "hd_light.rs"]
mod light;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use agg_gui::draw_ctx::{DrawCtx, ImageSampling};
use agg_gui::CompOp;

use crate::frame::Frame;
use crate::game::{SCREEN_H, SCREEN_W};
use crate::palette::Palette;
use crate::rect::Rect;

/// How a picture's palette indexes become colors.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Look {
    Plain,
    /// The art's own colors, added to what is behind: on black they look
    /// as they are, and over anything else they light it up.
    Glow,
    EnemyBolt,
    PlayerBolt,
    /// The player's ship.
    Red,
    /// An enemy of a harder kind: which of [`Looks::recolors`] it wears.
    Recolored(u8),
    /// The GAME OVER plate: its index 1 tints what is behind it.
    Overlay,
    HdOverlay,
}

/// One picture on the 640x480 screen, by its top left corner, y down.
#[derive(Clone, Copy)]
pub(crate) struct Placed<'a> {
    pub art: &'a Frame,
    pub look: Look,
    pub left: f64,
    pub top: f64,
    pub scale: f64,
    /// Degrees clockwise, about the art's hotspot.
    pub turn: f64,
}

impl<'a> Placed<'a> {
    /// `art` with its hotspot at (x, y).
    pub fn at(art: &'a Frame, look: Look, scale: f64, x: f64, y: f64) -> Self {
        Self {
            art,
            look,
            left: x - art.hot_x as f64 * scale,
            top: y - art.hot_y as f64 * scale,
            scale,
            turn: 0.0,
        }
    }

    /// `art` in the middle of `area`.
    pub fn centered(art: &'a Frame, look: Look, area: &Rect) -> Self {
        Self {
            art,
            look,
            left: ((area.width() - art.width) / 2) as f64,
            top: ((area.height() - art.height) / 2) as f64,
            scale: 1.0,
            turn: 0.0,
        }
    }

    pub fn turned(self, turn: f64) -> Self {
        Self { turn, ..self }
    }
}

/// `picture`, and again on the other side of every edge it hangs over.
pub(crate) fn place_wrapped<'a>(out: &mut Vec<Placed<'a>>, picture: Placed<'a>) {
    let (screen_w, screen_h) = (SCREEN_W as f64, SCREEN_H as f64);
    let w = picture.art.width as f64 * picture.scale;
    let h = picture.art.height as f64 * picture.scale;
    // A corner swings out by a tenth of the size at most: the nearest
    // picture is never turned by more than 5.7 degrees.
    let swing = if picture.turn == 0.0 {
        0.0
    } else {
        w.max(h) * 0.1
    };
    for wrap_y in [-screen_h, 0.0, screen_h] {
        for wrap_x in [-screen_w, 0.0, screen_w] {
            let (left, top) = (picture.left + wrap_x, picture.top + wrap_y);
            let across = left - swing < screen_w && left + w + swing > 0.0;
            let down = top - swing < screen_h && top + h + swing > 0.0;
            if across && down {
                out.push(Placed {
                    left,
                    top,
                    ..picture
                });
            }
        }
    }
}

/// The color tables, one per look.
pub(crate) struct Looks<'a> {
    pub red: &'a [u8; 256],
    pub overlay: &'a [u8; 256],
    pub recolors: &'a [[u8; 256]],
}

/// How much of the overlay's red covers what is behind it.
const OVERLAY_ALPHA: f32 = 0.75;

/// Straight-alpha RGBA, shared with the window's texture cache.
type Picture = Arc<Vec<u8>>;

/// Draw only inside `area` of the 640x480 screen, which the game surface at
/// `game` (x, y, w, h; y up) shows.
pub(crate) fn clip_to(ctx: &mut dyn DrawCtx, game: (f64, f64, f64, f64), area: &Rect) {
    let (dx, dy, dw, dh) = game;
    let (zoom_x, zoom_y) = (dw / SCREEN_W as f64, dh / SCREEN_H as f64);
    ctx.clip_rect(
        dx + area.left as f64 * zoom_x,
        dy + dh - area.bottom as f64 * zoom_y,
        area.width() as f64 * zoom_x,
        area.height() as f64 * zoom_y,
    );
}

/// RGBA copies of the art, made the first time each is shown. The keys are
/// addresses, so this lives and dies with the art it copies.
#[derive(Default)]
pub(crate) struct Pictures {
    made: RefCell<HashMap<(*const Frame, Look), Picture>>,
}

impl Pictures {
    fn get(&self, art: &Frame, look: Look, looks: &Looks, palette: &Palette) -> Picture {
        self.made
            .borrow_mut()
            .entry((art as *const Frame, look))
            .or_insert_with(|| Arc::new(rgba(art, look, looks, palette)))
            .clone()
    }

    /// Draw `placed`, in order, over the game surface at `game` (x, y, w, h;
    /// y up), as much of them as is inside `area` of the 640x480 screen.
    pub fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        area: &Rect,
        placed: &[Placed],
        looks: &Looks,
        palette: &Palette,
    ) {
        let (dx, dy, dw, dh) = game;
        let (zoom_x, zoom_y) = (dw / SCREEN_W as f64, dh / SCREEN_H as f64);
        ctx.save();
        clip_to(ctx, game, area);
        for p in placed {
            let density = match p.look {
                Look::EnemyBolt | Look::PlayerBolt => light::SCALE,
                Look::HdOverlay => 3,
                _ => 1,
            };
            let picture = self.get(p.art, p.look, looks, palette);
            // One clear pixel all round, so an edge between two pixels of
            // the window fades instead of being cut.
            let (w, h) = (p.art.width + 2, p.art.height + 2);
            let (wide, high) = (w as f64 * p.scale, h as f64 * p.scale);
            // From the middle of the hotspot's pixel, which it turns about,
            // to the picture's edges.
            let west = (p.art.hot_x as f64 + 1.5) * p.scale;
            let north = (p.art.hot_y as f64 + 1.5) * p.scale;
            let x = p.left - p.scale + west;
            let y = p.top - p.scale + north;
            ctx.set_blend_mode(match p.look {
                Look::Glow | Look::EnemyBolt | Look::PlayerBolt => CompOp::Plus,
                _ => CompOp::SrcOver,
            });
            ctx.save();
            ctx.translate(dx + x * zoom_x, dy + dh - y * zoom_y);
            ctx.rotate(-p.turn.to_radians());
            ctx.draw_image_rgba_arc_sampled(
                &picture,
                (w * density) as u32,
                (h * density) as u32,
                -west * zoom_x,
                (north - high) * zoom_y,
                wide * zoom_x,
                high * zoom_y,
                ImageSampling::Smooth,
            );
            ctx.restore();
        }
        ctx.restore();
    }
}

/// `art` in straight-alpha RGBA with a clear border one pixel wide.
fn rgba(art: &Frame, look: Look, looks: &Looks, palette: &Palette) -> Vec<u8> {
    match look {
        Look::HdOverlay => {
            return light::plate(
                &rgba(art, Look::Overlay, looks, palette),
                (art.width + 2) as usize,
            )
        }
        Look::EnemyBolt => return light::glow(art, palette, glam::Vec3::new(0.06, 1., 0.13)),
        Look::PlayerBolt => return light::glow(art, palette, glam::Vec3::new(0.04, 0.64, 1.)),
        _ => {}
    }
    let mut out = Vec::with_capacity(((art.width + 2) * (art.height + 2) * 4) as usize);
    for y in -1..=art.height {
        for x in -1..=art.width {
            let inside = (0..art.width).contains(&x) && (0..art.height).contains(&y);
            let index = if inside { art.get(x, y) } else { 0 };
            let (color, alpha) = match (index, look) {
                (0, _) => ((0, 0, 0), 0.0),
                (i, Look::Plain | Look::Glow | Look::EnemyBolt | Look::PlayerBolt) => {
                    (palette.color(i), 1.0)
                }
                (i, Look::Recolored(n)) => {
                    (palette.color(looks.recolors[n as usize][i as usize]), 1.0)
                }
                (i, Look::Red) => (palette.color(looks.red[i as usize]), 1.0),
                // On black it has to come out as the 1997 table has it.
                (1, Look::Overlay) => {
                    let (r, g, b) = palette.color(looks.overlay[0]);
                    let lift = |c: u8| (c as f32 / OVERLAY_ALPHA).min(255.0) as u8;
                    ((lift(r), lift(g), lift(b)), OVERLAY_ALPHA)
                }
                (i, Look::Overlay | Look::HdOverlay) => (palette.color(i), 1.0),
            };
            out.extend([color.0, color.1, color.2, (alpha * 255.0) as u8]);
        }
    }
    out
}

pub(crate) fn stars(
    ctx: &mut dyn DrawCtx,
    game: (f64, f64, f64, f64),
    field: &Rect,
    points: impl Iterator<Item = (i32, i32)>,
) {
    let (dx, dy, w, h) = game;
    ctx.save();
    clip_to(ctx, game, field);
    ctx.translate(dx, dy + h);
    ctx.scale(w / 640., -h / 480.);
    let mut centers = Vec::new();
    for (x, y) in points {
        if field.pt_in_rect(x, y) {
            centers.push((x as f64 + 0.5, y as f64 + 0.5));
        }
    }
    for (r, a) in [(1.8, 0.065), (0.94, 0.19), (0.52, 1.0)] {
        ctx.set_fill_color(agg_gui::Color::rgba(0.83, 0.9, 1., a));
        ctx.fill_disjoint_circles(&centers, r);
    }
    ctx.restore();
}

pub(crate) fn accelerated(ctx: &mut dyn DrawCtx) -> bool {
    ctx.as_any_mut()
        .is_some_and(|ctx| ctx.is::<agg_gui_wgpu::WgpuGfxCtx>())
}
