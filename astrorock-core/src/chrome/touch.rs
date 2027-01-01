//! # Where a phone's controls go
//!
//! Pure geometry. The picture takes the whole height of a phone on its side,
//! or the whole width of one held upright, and every control is on the metal
//! beside or below it: a thumb never covers the game. The thumb buttons are
//! staggered like a gamepad's, which fits larger ones in a narrow column.

use agg_gui::geometry::Rect as GuiRect;

use super::{game_aspect, hit, TouchSize};

/// From the window's edge to the outer buttons.
const EDGE: f64 = 5.0;
/// Below the lowest button.
const FLOOR: f64 = 10.0;
/// Between the rims of two thumb buttons.
const APART: f64 = 6.0;
/// How far beside its rim a thumb still presses a button.
const REACH: f64 = 28.0;

/// The hold buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thumb {
    Left,
    Right,
    Fire,
    Thrust,
    Shield,
}

/// What the gear opens: the sound and screen switches, and the button sizes.
#[derive(Clone, Copy)]
pub struct Panel {
    pub frame: GuiRect,
    pub music: GuiRect,
    pub sfx: GuiRect,
    pub fullscreen: GuiRect,
    /// In the order of [`TouchSize::ALL`].
    pub sizes: [GuiRect; 4],
}

/// Every control, as the square its round button fills.
#[derive(Clone, Copy)]
pub struct TouchRects {
    /// Where the picture goes: x, y, w, h.
    pub game: (f64, f64, f64, f64),
    pub thumbs: [(Thumb, GuiRect); 5],
    pub menu: GuiRect,
    pub gear: GuiRect,
    /// Drawn and pressed only while it is open.
    pub panel: Panel,
}

impl TouchRects {
    /// The button a finger here holds down: the nearest one in reach, so a
    /// press beside a button still counts.
    pub fn thumb_at(&self, x: f64, y: f64) -> Option<Thumb> {
        if hit(&self.menu, x, y) || hit(&self.gear, x, y) {
            return None;
        }
        self.thumbs
            .iter()
            .map(|(thumb, r)| {
                let radius = r.width / 2.0;
                let away = (x - r.x - radius).hypot(y - r.y - radius);
                (*thumb, away - radius)
            })
            .filter(|(_, away)| *away <= REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(thumb, _)| thumb)
    }
}

/// How one column's thumb buttons stagger: from the outer one to the inner
/// one sideways, and from each to the next upward.
fn stagger(col_w: f64, px: f64) -> (f64, f64) {
    let between = px + APART;
    let dx = (col_w - 2.0 * EDGE - px).clamp(0.0, between);
    let dy = (between * between - dx * dx).max(0.0).sqrt();
    // Two outer buttons are above each other, two steps apart.
    (dx, dy.max(between / 2.0))
}

/// Lay a phone's screen out, with the thumb buttons at `size` if they fit.
pub fn touch_rects(w: f64, h: f64, size: TouchSize) -> TouchRects {
    let landscape = w >= h;
    let aspect = game_aspect();
    // A screen of about the picture's own shape leaves no room beside it: the
    // picture gives up enough for the buttons, within reason.
    let (game, col_w, zone_h) = if landscape {
        let least = (size.px() + 2.0 * EDGE).min(w * 0.15);
        let dw = (h * aspect).min(w - 2.0 * least).max(1.0);
        let dh = dw / aspect;
        let side = (w - dw) / 2.0;
        ((side, (h - dh) / 2.0, dw, dh), side, h)
    } else {
        let least = (2.5 * size.px() + 80.0).min(h * 0.45);
        let dh = (w / aspect).min(h - least).max(1.0);
        let dw = dh * aspect;
        (((w - dw) / 2.0, h - dh, dw, dh), w / 2.0, h - dh)
    };

    // Menu and gear at the top left, side by side or one above the other.
    let beside = col_w >= 130.0;
    let small = if beside { 56.0 } else { 48.0 };
    let small = f64::min(small, col_w - 2.0 * EDGE).max(1.0);
    let top = zone_h - 12.0 - small;
    let (menu, gear) = if beside {
        let gap = ((col_w - 2.0 * small) / 3.0).min(22.0);
        (
            GuiRect::new(gap, top, small, small),
            GuiRect::new(2.0 * gap + small, top, small, small),
        )
    } else {
        let x = (col_w - small) / 2.0;
        (
            GuiRect::new(x, top, small, small),
            GuiRect::new(x, top - small - 8.0, small, small),
        )
    };

    // The chosen size, or the largest that fits: two at the left under those,
    // three at the right.
    let mut px = size.px().min(col_w - 2.0 * EDGE);
    while px > 24.0 {
        let (_, dy) = stagger(col_w, px);
        let left_top = FLOOR + px + dy + APART;
        let right_top = FLOOR + px + 2.0 * dy + APART;
        if left_top <= gear.y && right_top <= zone_h {
            break;
        }
        px -= 1.0;
    }
    let px = px.max(1.0);
    let (dx, dy) = stagger(col_w, px);
    let at = |x: f64, row: f64| GuiRect::new(x, FLOOR + row * dy, px, px);
    let outer = w - EDGE - px;
    let thumbs = [
        (Thumb::Left, at(EDGE, 0.0)),
        (Thumb::Right, at(EDGE + dx, 1.0)),
        (Thumb::Fire, at(outer, 0.0)),
        (Thumb::Thrust, at(outer - dx, 1.0)),
        (Thumb::Shield, at(outer, 2.0)),
    ];

    TouchRects {
        game,
        thumbs,
        menu,
        gear,
        panel: panel(w, h, game, landscape),
    }
}

/// On the picture, next to the gear: beside it on a phone on its side, above
/// it on one held upright.
fn panel(w: f64, h: f64, game: (f64, f64, f64, f64), landscape: bool) -> Panel {
    const PAD: f64 = 14.0;
    const GAP: f64 = 10.0;
    let cell = ((w - 16.0 - 2.0 * PAD - 3.0 * GAP) / 4.0).clamp(1.0, 54.0);
    let (pw, ph) = (
        4.0 * cell + 3.0 * GAP + 2.0 * PAD,
        2.0 * cell + GAP + 2.0 * PAD,
    );
    let x = if landscape { game.0 + 8.0 } else { 8.0 };
    let y = if landscape {
        h - 8.0 - ph
    } else {
        game.1 + 8.0
    };
    let at = |col: f64, row: f64| {
        GuiRect::new(
            x + PAD + col * (cell + GAP),
            y + PAD + row * (cell + GAP),
            cell,
            cell,
        )
    };
    Panel {
        frame: GuiRect::new(x, y, pw, ph),
        music: at(0.0, 1.0),
        sfx: at(1.0, 1.0),
        fullscreen: at(2.0, 1.0),
        sizes: [at(0.0, 0.0), at(1.0, 0.0), at(2.0, 0.0), at(3.0, 0.0)],
    }
}
