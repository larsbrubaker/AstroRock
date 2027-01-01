//! # What is around the picture — the ship's hull and its buttons
//!
//! Modern presentation, not part of the 1997 look, but made of its metal
//! (hull.rs). The picture gets as much of the window as possible. A wide
//! window has it in the middle with hull on both sides; one of about the
//! picture's own shape has the hull below. Sound and full screen are buttons
//! there. A phone has the thumb buttons on the hull (touch.rs), and those
//! three behind a gear. Everything is drawn through agg-gui, so native and
//! wasm render identically — no platform UI.

mod hull;
#[cfg(test)]
mod tests;
mod touch;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::geometry::Rect as GuiRect;

pub use hull::Hull;
use hull::{Lamp, Mark};
pub use touch::{touch_rects, Thumb, TouchRects};

/// The least hull below the picture, and the least beside it.
const BAR_H: f64 = 48.0;
const RAIL_W: f64 = 56.0;
/// Hull at least this wide has rivets in its corners.
const RIVETED_W: f64 = 100.0;

/// Font Awesome glyphs.
const FA_MUSIC: char = '\u{f001}';
const FA_VOLUME: char = '\u{f028}';
const FA_EXPAND: char = '\u{f065}';
const FA_COMPRESS: char = '\u{f066}';
const FA_SHIELD: char = '\u{f132}';
const FA_CROSSHAIRS: char = '\u{f05b}';
const FA_ROTATE_LEFT: char = '\u{f0e2}';
const FA_ROTATE_RIGHT: char = '\u{f01e}';
const FA_ROCKET: char = '\u{f135}';
const FA_GEAR: char = '\u{f013}';
const FA_BACK: char = '\u{f060}';

/// How large the thumb buttons are — the gear panel's S/M/L/XL.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TouchSize {
    S,
    #[default]
    M,
    L,
    XL,
}

impl TouchSize {
    pub const ALL: [TouchSize; 4] = [TouchSize::S, TouchSize::M, TouchSize::L, TouchSize::XL];

    /// Across a button, in logical pixels, where the screen has the room.
    pub fn px(self) -> f64 {
        match self {
            TouchSize::S => 68.0,
            TouchSize::M => 86.0,
            TouchSize::L => 100.0,
            TouchSize::XL => 114.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TouchSize::S => "S",
            TouchSize::M => "M",
            TouchSize::L => "L",
            TouchSize::XL => "XL",
        }
    }

    pub fn from_label(s: &str) -> TouchSize {
        match s {
            "S" => TouchSize::S,
            "L" => TouchSize::L,
            "XL" => TouchSize::XL,
            _ => TouchSize::M,
        }
    }
}

/// What the phone controls show this frame.
#[derive(Clone, Copy, Default)]
pub struct TouchUi {
    pub held: crate::touch_input::TouchHeld,
    pub size: TouchSize,
    /// The gear's panel is open.
    pub panel_open: bool,
}

/// Where everything landed this frame, in widget coords (bottom-left
/// origin, Y-up). Button rects are hit-tested on MouseDown; one that is not
/// on the screen is empty.
pub struct ChromeLayout {
    /// Destination of the game surface: x, y, w, h.
    pub game: (f64, f64, f64, f64),
    pub music_btn: GuiRect,
    pub sfx_btn: GuiRect,
    pub fullscreen_btn: GuiRect,
    /// Present only in mobile-touch mode.
    pub touch: Option<TouchRects>,
}

pub fn hit(r: &GuiRect, x: f64, y: f64) -> bool {
    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
}

fn game_aspect() -> f64 {
    crate::game::SCREEN_W as f64 / crate::game::SCREEN_H as f64
}

struct DesktopRects {
    game: (f64, f64, f64, f64),
    /// Music, sound, full screen.
    buttons: [GuiRect; 3],
}

fn desktop_rects(w: f64, h: f64) -> DesktopRects {
    let spare = w - h * game_aspect();
    if spare >= RAIL_W {
        // In the middle when both sides have room for it, else as near as the
        // buttons allow.
        let right = (spare / 2.0).max(RAIL_W);
        let game = (spare - right, 0.0, w - spare, h);
        let top = f64::min(if right >= RIVETED_W { 70.0 } else { 14.0 }, h * 0.1);
        let px = (right - 12.0).min(72.0).min((h - 2.0 * top) / 3.6).max(1.0);
        let x = w - right / 2.0 - px / 2.0;
        let at = |i: f64| GuiRect::new(x, h - top - px - i * px * 1.28, px, px);
        return DesktopRects {
            game,
            buttons: [at(0.0), at(1.0), at(2.0)],
        };
    }
    let dw = w.min((h - BAR_H).max(1.0) * game_aspect());
    let dh = dw / game_aspect();
    let below = ((h - dh) / 2.0).max(BAR_H);
    let px = (below - 10.0).min(56.0);
    let at = |i: f64| {
        let x = w / 2.0 + i * px * 1.4 - px / 2.0;
        GuiRect::new(x, (below - px) / 2.0, px, px)
    };
    DesktopRects {
        game: ((w - dw) / 2.0, below, dw, dh),
        buttons: [at(-1.0), at(0.0), at(1.0)],
    }
}

fn fullscreen_mark() -> Mark<'static> {
    Mark::Icon(if agg_gui::fullscreen::is_active() {
        FA_COMPRESS
    } else {
        FA_EXPAND
    })
}

impl Hull {
    /// The music, sound and full screen buttons.
    fn switches(&self, ctx: &mut dyn DrawCtx, at: [&GuiRect; 3], music_on: bool, sfx_on: bool) {
        self.port(ctx, at[0], &Mark::Icon(FA_MUSIC), Lamp::switch(music_on));
        self.port(ctx, at[1], &Mark::Icon(FA_VOLUME), Lamp::switch(sfx_on));
        self.port(ctx, at[2], &fullscreen_mark(), Lamp::Idle);
    }

    /// Paint the hull and the buttons on it, all beside the (still
    /// unpainted) picture; the caller blits it into `layout.game` afterwards.
    pub fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        w: f64,
        h: f64,
        music_on: bool,
        sfx_on: bool,
        touch: Option<TouchUi>,
    ) -> ChromeLayout {
        if let Some(ui) = touch {
            return self.paint_touch(ctx, w, h, ui);
        }
        let DesktopRects { game, buttons } = desktop_rects(w, h);
        self.around(ctx, w, h, game);
        let right = game.0 + game.2;
        for side in [(0.0, game.0), (right, w - right)] {
            if side.1 >= RIVETED_W {
                self.rivets(ctx, &GuiRect::new(side.0, 0.0, side.1, h));
            }
        }
        let [music_btn, sfx_btn, fullscreen_btn] = buttons;
        let at = [&music_btn, &sfx_btn, &fullscreen_btn];
        self.switches(ctx, at, music_on, sfx_on);
        ChromeLayout {
            game,
            music_btn,
            sfx_btn,
            fullscreen_btn,
            touch: None,
        }
    }

    fn paint_touch(&self, ctx: &mut dyn DrawCtx, w: f64, h: f64, ui: TouchUi) -> ChromeLayout {
        let r = touch_rects(w, h, ui.size);
        self.around(ctx, w, h, r.game);
        for (thumb, rect) in &r.thumbs {
            let (glyph, held) = match thumb {
                Thumb::Left => (FA_ROTATE_LEFT, ui.held.left),
                Thumb::Right => (FA_ROTATE_RIGHT, ui.held.right),
                Thumb::Fire => (FA_CROSSHAIRS, ui.held.fire),
                Thumb::Thrust => (FA_ROCKET, ui.held.thrust),
                Thumb::Shield => (FA_SHIELD, ui.held.shield),
            };
            self.port(ctx, rect, &Mark::Icon(glyph), Lamp::button(held));
        }
        // Back (Esc): back through menus, options in play.
        self.port(ctx, &r.menu, &Mark::Icon(FA_BACK), Lamp::Idle);
        let gear = Lamp::button(ui.panel_open);
        self.port(ctx, &r.gear, &Mark::Icon(FA_GEAR), gear);

        let shown = |rect: GuiRect| {
            if ui.panel_open {
                rect
            } else {
                GuiRect::default()
            }
        };
        ChromeLayout {
            game: r.game,
            music_btn: shown(r.panel.music),
            sfx_btn: shown(r.panel.sfx),
            fullscreen_btn: shown(r.panel.fullscreen),
            touch: Some(r),
        }
    }

    /// The gear's panel, over the picture the caller just drew.
    pub fn paint_panel(
        &self,
        ctx: &mut dyn DrawCtx,
        r: &TouchRects,
        music_on: bool,
        sfx_on: bool,
        size: TouchSize,
    ) {
        let p = &r.panel;
        self.panel(ctx, &p.frame);
        self.switches(ctx, [&p.music, &p.sfx, &p.fullscreen], music_on, sfx_on);
        for (rect, preset) in p.sizes.iter().zip(TouchSize::ALL) {
            let lamp = if preset == size { Lamp::On } else { Lamp::Idle };
            self.port(ctx, rect, &Mark::Word(preset.label()), lamp);
        }
    }
}
