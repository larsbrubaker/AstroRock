//! Sprites where they are, not at the nearest pixel.
//!
//! The 1997 screen is 640x480 whole pixels, 30 times a second. Seen on a
//! screen several times as sharp and twice as fast, small things on it hop.
//! Traditional mode hands its sprites to the window as pictures instead,
//! each at its exact position and as far along as the beat under way has
//! got, and the ship at the full size of its art rather than the halved
//! copy its collisions use.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use agg_gui::draw_ctx::{DrawCtx, ImageSampling};

use crate::frame::Frame;
use crate::game::{SCREEN_H, SCREEN_W};
use crate::palette::Palette;

/// How a picture's palette indexes become colors.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Look {
    Plain,
    /// The player's ship.
    Red,
    /// The GAME OVER plate: its index 1 tints what is behind it.
    Overlay,
}

/// One picture on the 640x480 screen, by its top left corner, y down.
pub(crate) struct Placed<'a> {
    pub art: &'a Frame,
    pub look: Look,
    pub left: f64,
    pub top: f64,
    pub scale: f64,
}

/// `art`, its hotspot at (x, y), and again on the other side of every edge
/// it hangs over.
pub(crate) fn place_wrapped<'a>(
    out: &mut Vec<Placed<'a>>,
    art: &'a Frame,
    look: Look,
    scale: f64,
    x: f64,
    y: f64,
) {
    let (screen_w, screen_h) = (SCREEN_W as f64, SCREEN_H as f64);
    let (w, h) = (art.width as f64 * scale, art.height as f64 * scale);
    for wrap_y in [-screen_h, 0.0, screen_h] {
        for wrap_x in [-screen_w, 0.0, screen_w] {
            let left = x - art.hot_x as f64 * scale + wrap_x;
            let top = y - art.hot_y as f64 * scale + wrap_y;
            if left < screen_w && left + w > 0.0 && top < screen_h && top + h > 0.0 {
                out.push(Placed {
                    art,
                    look,
                    left,
                    top,
                    scale,
                });
            }
        }
    }
}

/// The color tables, one per look.
pub(crate) struct Looks<'a> {
    pub red: &'a [u8; 256],
    pub overlay: &'a [u8; 256],
}

/// How much of the overlay's red covers what is behind it.
const OVERLAY_ALPHA: f32 = 0.75;

/// Straight-alpha RGBA, shared with the window's texture cache.
type Picture = Arc<Vec<u8>>;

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

    /// Draw `placed` over the game surface at `game` (x, y, w, h; y up).
    pub fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        placed: &[Placed],
        looks: &Looks,
        palette: &Palette,
    ) {
        let (dx, dy, dw, dh) = game;
        let (zoom_x, zoom_y) = (dw / SCREEN_W as f64, dh / SCREEN_H as f64);
        ctx.save();
        ctx.clip_rect(dx, dy, dw, dh);
        for p in placed {
            let picture = self.get(p.art, p.look, looks, palette);
            // One clear pixel all round, so an edge between two pixels of
            // the window fades instead of being cut.
            let (w, h) = (p.art.width + 2, p.art.height + 2);
            let (left, top) = (p.left - p.scale, p.top - p.scale);
            let (wide, high) = (w as f64 * p.scale, h as f64 * p.scale);
            ctx.draw_image_rgba_arc_sampled(
                &picture,
                w as u32,
                h as u32,
                dx + left * zoom_x,
                dy + dh - (top + high) * zoom_y,
                wide * zoom_x,
                high * zoom_y,
                ImageSampling::Smooth,
            );
        }
        ctx.restore();
    }
}

/// `art` in straight-alpha RGBA with a clear border one pixel wide.
fn rgba(art: &Frame, look: Look, looks: &Looks, palette: &Palette) -> Vec<u8> {
    let mut out = Vec::with_capacity(((art.width + 2) * (art.height + 2) * 4) as usize);
    for y in -1..=art.height {
        for x in -1..=art.width {
            let inside = (0..art.width).contains(&x) && (0..art.height).contains(&y);
            let index = if inside { art.get(x, y) } else { 0 };
            let (color, alpha) = match (index, look) {
                (0, _) => ((0, 0, 0), 0.0),
                (i, Look::Plain) => (palette.color(i), 1.0),
                (i, Look::Red) => (palette.color(looks.red[i as usize]), 1.0),
                // On black it has to come out as the 1997 table has it.
                (1, Look::Overlay) => {
                    let (r, g, b) = palette.color(looks.overlay[0]);
                    let lift = |c: u8| (c as f32 / OVERLAY_ALPHA).min(255.0) as u8;
                    ((lift(r), lift(g), lift(b)), OVERLAY_ALPHA)
                }
                (i, Look::Overlay) => (palette.color(i), 1.0),
            };
            out.extend([color.0, color.1, color.2, (alpha * 255.0) as u8]);
        }
    }
    out
}
