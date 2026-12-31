//! # The lesson on the screen
//!
//! Drawn by the window over the composed game, in agg-gui's own type: the
//! 1997 bitmap font has one size, and this has to be read. Everything is laid
//! out on the 640x480 screen, y down, like the rest of the game.

use std::sync::Arc;

use agg_gui::color::Color;
use agg_gui::draw_ctx::DrawCtx;
use agg_gui::text::Font;

use super::{on_cursor_keys, Click, Lesson, Step};
use crate::game::{Game, SCREEN_H, SCREEN_W};
use crate::input::{Binding, Bindings};

const TITLE_FONT: &[u8] = include_bytes!("../../assets/RussoOne.ttf");
const BODY_FONT: &[u8] = include_bytes!("../../assets/Nunito-SemiBold.ttf");

const CARD: Color = Color::rgba(0.035, 0.05, 0.11, 0.98);
const EDGE: Color = Color::rgb(0.33, 0.38, 0.55);
const TILE: Color = Color::rgb(0.09, 0.12, 0.22);
const TILE_OVER: Color = Color::rgb(0.13, 0.18, 0.32);
const WHITE: Color = Color::rgb(0.95, 0.96, 1.0);
const SOFT: Color = Color::rgb(0.71, 0.76, 0.89);
const CYAN: Color = Color::rgb(0.36, 0.80, 1.0);
const AMBER: Color = Color::rgb(1.0, 0.75, 0.38);
const INK: Color = Color::rgb(0.03, 0.06, 0.13);
const CAP: Color = Color::rgb(0.90, 0.92, 0.97);
const CAP_SIDE: Color = Color::rgb(0.52, 0.57, 0.72);

const FA_CHECK: &str = "\u{f00c}";
const FA_ROTATE_LEFT: &str = "\u{f0e2}";
const FA_ROTATE_RIGHT: &str = "\u{f01e}";
const FA_ROCKET: &str = "\u{f135}";
const FA_CROSSHAIRS: &str = "\u{f05b}";
const FA_SHIELD: &str = "\u{f132}";

/// A place on the 640x480 screen: left, top, width, height.
type Area = (f64, f64, f64, f64);

const BUTTON_HIGH: f64 = 26.0;

fn inside(area: &Area, (x, y): (i32, i32)) -> bool {
    let (x, y) = (x as f64, y as f64);
    x >= area.0 && x < area.0 + area.2 && y >= area.1 && y < area.1 + area.3
}

#[derive(Clone)]
struct Fonts {
    title: Arc<Font>,
    body: Arc<Font>,
}

/// What the last frame put where, for the mouse.
#[derive(Default)]
pub(crate) struct LessonView {
    fonts: Option<Fonts>,
    pub(super) buttons: Vec<(Area, Click)>,
    pub(crate) cursor: (i32, i32),
    pressed: Option<Click>,
}

impl LessonView {
    fn under(&self, x: i32, y: i32) -> Option<Click> {
        let hit = self.buttons.iter().find(|(area, _)| inside(area, (x, y)));
        hit.map(|&(_, click)| click)
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.pressed = self.under(x, y);
    }

    /// Buttons act when let go over the one that was pressed, like the menu's.
    pub fn release(&mut self, x: i32, y: i32) -> Option<Click> {
        let pressed = self.pressed.take()?;
        (self.under(x, y) == Some(pressed)).then_some(pressed)
    }
}

/// How a button looks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Weight {
    /// The one to press.
    Main,
    Quiet,
    /// A choice that is made.
    Chosen,
}

/// Draws in the 640x480 screen's units.
struct Pen<'a> {
    ctx: &'a mut dyn DrawCtx,
    left: f64,
    top: f64,
    zoom: f64,
    /// Larger type where the whole screen is shown small, as on a phone.
    grow: f64,
    fonts: Fonts,
    icons: Arc<Font>,
    cursor: (i32, i32),
    buttons: Vec<(Area, Click)>,
}

impl Pen<'_> {
    fn shape(&mut self, (x, y, w, h): Area, round: f64) {
        let z = self.zoom;
        self.ctx.begin_path();
        self.ctx.rounded_rect(
            self.left + x * z,
            self.top - (y + h) * z,
            w * z,
            h * z,
            round * z,
        );
    }

    fn fill(&mut self, area: Area, round: f64, color: Color) {
        self.ctx.set_fill_color(color);
        self.shape(area, round);
        self.ctx.fill();
    }

    fn outline(&mut self, area: Area, round: f64, wide: f64, color: Color) {
        self.ctx.set_stroke_color(color);
        self.ctx.set_line_width((wide * self.zoom).max(1.0));
        self.shape(area, round);
        self.ctx.stroke();
    }

    fn set(&mut self, font: &Arc<Font>, size: f64) {
        self.ctx.set_font(font.clone());
        self.ctx.set_font_size(size * self.zoom);
    }

    fn wide(&mut self, font: &Arc<Font>, size: f64, text: &str) -> f64 {
        self.set(font, size);
        self.ctx.measure_text(text).map_or(0.0, |m| m.width) / self.zoom
    }

    /// `text` from `x`, standing on `y`.
    fn text(&mut self, font: &Arc<Font>, size: f64, color: Color, x: f64, y: f64, text: &str) {
        self.set(font, size);
        self.ctx.set_fill_color(color);
        let (x, y) = (self.left + x * self.zoom, self.top - y * self.zoom);
        self.ctx.fill_text(text, x, y);
    }

    fn centered(&mut self, font: &Arc<Font>, size: f64, color: Color, x: f64, y: f64, text: &str) {
        let wide = self.wide(font, size, text);
        self.text(font, size, color, x - wide / 2.0, y, text);
    }

    /// `text` broken into lines no wider than `room`.
    fn wrapped(&mut self, size: f64, room: f64, text: &str) -> Vec<String> {
        let font = self.fonts.body.clone();
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(' ') {
            let longer = match lines.last() {
                Some(line) => format!("{line} {word}"),
                None => word.to_string(),
            };
            if lines.is_empty() {
                lines.push(longer);
            } else if self.wide(&font, size, &longer) <= room {
                *lines.last_mut().expect("a line") = longer;
            } else {
                lines.push(word.to_string());
            }
        }
        lines
    }

    /// Lines of body text down from `top`; returns where they end.
    fn lines(&mut self, size: f64, color: Color, x: f64, top: f64, lines: &[String]) -> f64 {
        let font = self.fonts.body.clone();
        let step = size * 1.32;
        for (i, line) in lines.iter().enumerate() {
            let y = top + size + i as f64 * step;
            self.text(&font, size, color, x, y, line);
        }
        top + lines.len() as f64 * step
    }

    fn card(&mut self, area: Area) {
        self.fill(area, 10.0, CARD);
        self.outline(area, 10.0, 1.2, EDGE);
    }

    fn button(&mut self, area: Area, click: Click, weight: Weight, label: &str, under: &str) {
        let over = inside(&area, self.cursor);
        let (fill, ink, edge) = match weight {
            Weight::Main if over => (WHITE, INK, WHITE),
            Weight::Main => (CYAN, INK, CYAN),
            Weight::Chosen => (TILE_OVER, WHITE, CYAN),
            Weight::Quiet if over => (TILE_OVER, WHITE, SOFT),
            Weight::Quiet => (TILE, WHITE, EDGE),
        };
        self.fill(area, 7.0, fill);
        self.outline(area, 7.0, 1.4, edge);
        let (title, body) = (self.fonts.title.clone(), self.fonts.body.clone());
        let (x, y, w, h) = area;
        let size = 13.0 * self.grow;
        if under.is_empty() {
            let base = y + h / 2.0 + size * 0.36;
            self.centered(&title, size, ink, x + w / 2.0, base, label);
        } else {
            let soft = if weight == Weight::Main { INK } else { SOFT };
            self.centered(&title, size, ink, x + w / 2.0, y + h * 0.45, label);
            self.centered(&body, 11.5, soft, x + w / 2.0, y + h * 0.82, under);
        }
        self.buttons.push((area, click));
    }

    /// A key, `high` tall, from `x`; returns where it ends.
    fn key_cap(&mut self, x: f64, y: f64, high: f64, face: &Face, done: bool) -> f64 {
        let (font, text) = match face {
            Face::Key(name) => (self.fonts.title.clone(), name.as_str()),
            Face::Icon(glyph) => (self.icons.clone(), *glyph),
        };
        let mut size = high * 0.5;
        let mut wide = self.wide(&font, size, text);
        // A long name (BKSP, SPACE) in smaller type, on a wider key.
        if wide > high * 1.5 {
            size *= 0.8;
            wide = self.wide(&font, size, text);
        }
        let w = (wide + high * 0.5).max(high);
        self.fill((x, y, w, high), 5.0, CAP_SIDE);
        let face = (x + 1.0, y + 0.5, w - 2.0, high - 4.0);
        self.fill(face, 4.5, if done { CYAN } else { CAP });
        let base = y + (high - 3.0) / 2.0 + size * 0.36;
        self.centered(&font, size, INK, x + w / 2.0, base, text);
        x + w
    }
}

/// What is on a key.
enum Face {
    Key(String),
    Icon(&'static str),
}

fn face(action: Binding, bindings: &Bindings, touch: bool) -> Face {
    if !touch {
        let name = bindings.key_name(action);
        // It comes as 'A'. The key could be the quote itself.
        let bare = name.strip_prefix('\'').and_then(|n| n.strip_suffix('\''));
        return Face::Key(bare.unwrap_or(&name).to_string());
    }
    Face::Icon(match action {
        Binding::Left => FA_ROTATE_LEFT,
        Binding::Right => FA_ROTATE_RIGHT,
        Binding::Thrust => FA_ROCKET,
        Binding::Shield => FA_SHIELD,
        _ => FA_CROSSHAIRS,
    })
}

fn name(action: Binding) -> &'static str {
    match action {
        Binding::Left => "TURN LEFT",
        Binding::Right => "TURN RIGHT",
        Binding::Thrust => "THRUST",
        Binding::Fire => "FIRE",
        Binding::Shield => "SHIELD",
        Binding::Bomb => "BLADES",
        Binding::Start | Binding::Menu => unreachable!("not the ship's"),
    }
}

/// The step's name, what it says, and the keys it is about. A phone says it
/// in two lines at most, which is the room there is under the ship.
fn words(step: Step, touch: bool) -> (&'static str, &'static str, &'static [Binding]) {
    match step {
        Step::Keys => (
            "Set up your keys",
            "There are six, so share them between your hands: one turns, the \
             other flies and fights. Keep SHIELD and BLADES within easy reach: \
             they are what saves you.",
            &[],
        ),
        Step::Turn => (
            "Turn",
            "Hold to swing the ship round, tap to turn it a little. \
             Try it both ways.",
            &[Binding::Left, Binding::Right],
        ),
        Step::Thrust if touch => (
            "Thrust",
            "It pushes you the way you point. To stop, turn round and thrust \
             the other way.",
            &[Binding::Thrust],
        ),
        Step::Thrust => (
            "Thrust",
            "It pushes you the way you point. There are no brakes: to stop, \
             turn round and thrust the other way.",
            &[Binding::Thrust],
        ),
        Step::Fire if touch => (
            "Fire",
            "One press, one shot. Small rocks may drop something worth \
             having. Break one.",
            &[Binding::Fire],
        ),
        Step::Fire => (
            "Fire",
            "One press, one shot. Rocks break into smaller rocks, and the \
             smallest may drop something worth having. Break one.",
            &[Binding::Fire],
        ),
        Step::Shield if touch => (
            "Shield",
            "Nothing can hurt you while you hold it, but it drains the blue \
             gauge. Ram a rock.",
            &[Binding::Shield],
        ),
        Step::Shield => (
            "Shield",
            "While you hold it nothing can hurt you, and what you run into \
             breaks. It drains the blue SHIELD gauge below, so use it in \
             bursts. Hold it and ram a rock.",
            &[Binding::Shield],
        ),
        Step::Blades => (
            "Saw blades",
            "Your second weapon. A blade cuts through everything in its way. \
             In a real game you start with none and pick them up from broken \
             rocks. Here are a few: throw one.",
            &[Binding::Bomb],
        ),
        Step::Ready if touch => (
            "You're ready",
            "Pick up what falls out of the rocks, and destroy every enemy to \
             clear the level.",
            &[],
        ),
        Step::Ready => (
            "You're ready",
            "Pick up what falls out of the rocks, and destroy every enemy to \
             clear the level. Esc pauses the game, and CONFIG CONTROLS there \
             changes the keys again.",
            &[],
        ),
    }
}

const CURSOR_NOTE: &str = "The cursor keys work too, but they crowd one hand and leave \
                           the shield and the blades a long way off.";

/// The six keys as the page has them, in two columns, and what each is for.
const TILES: [(Binding, &str); 6] = [
    (Binding::Left, "Tap it for a small turn"),
    (Binding::Thrust, "Pushes the way you point"),
    (Binding::Right, "Hold it to keep turning"),
    (Binding::Fire, "One press, one shot"),
    (Binding::Shield, "Stops every hit while it lasts"),
    (Binding::Bomb, "Second weapon, cuts through all"),
];

fn paint_keys(pen: &mut Pen, lesson: &Lesson, bindings: &Bindings) {
    let (title, body) = (pen.fonts.title.clone(), pen.fonts.body.clone());
    let (heading, text, _) = words(Step::Keys, false);
    pen.card((16.0, 8.0, 608.0, 368.0));
    pen.text(&title, 22.0, WHITE, 34.0, 38.0, heading);

    let asked = lesson.asking.first().copied();
    let lines = pen.wrapped(14.0, 572.0, text);
    let end = pen.lines(14.0, SOFT, 34.0, 46.0, &lines);
    let (note, color) = match asked {
        Some(action) => (
            format!("Press the key you want for {}. Esc cancels.", name(action)),
            CYAN,
        ),
        None if on_cursor_keys(bindings) => (CURSOR_NOTE.to_string(), AMBER),
        None => (CURSOR_NOTE.to_string(), SOFT),
    };
    let lines = pen.wrapped(14.0, 572.0, &note);
    pen.lines(14.0, color, 34.0, end + 3.0, &lines);

    let chosen = |set: Bindings| match *bindings == set && asked.is_none() {
        true => Weight::Chosen,
        false => Weight::Quiet,
    };
    let top = 145.0;
    let home_row = chosen(Bindings::home_row());
    let classic = chosen(Bindings::default());
    pen.button(
        (34.0, top, 184.0, 40.0),
        Click::HomeRow,
        home_row,
        "EASY REACH",
        "A D   J K L   Space",
    );
    pen.button(
        (228.0, top, 184.0, 40.0),
        Click::Classic,
        classic,
        "THE 1997 KEYS",
        "Z X   N M H   Space",
    );
    pen.button(
        (422.0, top, 184.0, 40.0),
        Click::AskAll,
        Weight::Quiet,
        "PICK MY OWN",
        "or click one below",
    );

    for (i, (action, about)) in TILES.into_iter().enumerate() {
        let x = 34.0 + (i % 2) as f64 * 291.0;
        let y = 193.0 + (i / 2) as f64 * 46.0;
        let area = (x, y, 281.0, 41.0);
        let waiting = asked == Some(action);
        let over = inside(&area, pen.cursor);
        pen.fill(area, 7.0, if over || waiting { TILE_OVER } else { TILE });
        if over || waiting {
            pen.outline(area, 7.0, 1.4, if waiting { CYAN } else { EDGE });
        }
        let cap = if waiting {
            Face::Key("?".into())
        } else {
            face(action, bindings, false)
        };
        let end = pen.key_cap(x + 8.0, y + 6.0, 29.0, &cap, waiting);
        let at = end.max(x + 62.0) + 10.0;
        pen.text(&title, 12.5, WHITE, at, y + 18.0, name(action));
        pen.text(&body, 12.0, SOFT, at, y + 33.0, about);
        pen.buttons.push((area, Click::Ask(action)));
    }
}

/// The top of the buttons under the lesson.
fn buttons_top(pen: &Pen) -> f64 {
    370.0 - BUTTON_HIGH * pen.grow
}

/// The card over the practice field: at the top of it, or with `low` between
/// the ship in the middle and the buttons.
fn paint_step(pen: &mut Pen, lesson: &Lesson, bindings: &Bindings, low: bool) {
    let (title, body) = (pen.fonts.title.clone(), pen.fonts.body.clone());
    let (heading, text, actions) = words(lesson.step(), lesson.touch());
    let (big, small) = (20.0 * pen.grow, 14.5 * pen.grow);
    let lines = pen.wrapped(small, 564.0, text);
    let head = big + 14.0;
    let height = head + lines.len() as f64 * small * 1.32 + 14.0;
    let top = if low {
        buttons_top(pen) - 8.0 - height
    } else {
        10.0
    };
    pen.card((20.0, top, 600.0, height));

    let base = top + 10.0 + big * 0.85;
    let end = 38.0 + pen.wide(&title, big, heading);
    pen.text(&title, big, WHITE, 38.0, base, heading);
    let mut x = end + 18.0;
    for &action in actions {
        let progress = &lesson.progress;
        let done = match action {
            Binding::Left => progress.turned_left(),
            Binding::Right => progress.turned_right(),
            _ => progress.done,
        };
        let cap = face(action, bindings, lesson.touch());
        x = pen.key_cap(x, top + 8.0, big + 4.0, &cap, done) + 8.0;
    }
    if lesson.progress.done && !actions.is_empty() {
        let icons = pen.icons.clone();
        pen.text(&icons, big * 0.8, CYAN, x + 4.0, base, FA_CHECK);
        pen.text(&title, small, CYAN, x + 8.0 + big, base, "Got it");
    }
    let count = format!("{} of {}", lesson.at + 1, lesson.steps.len());
    let wide = pen.wide(&body, small * 0.9, &count);
    pen.text(&body, small * 0.9, SOFT, 602.0 - wide, base, &count);
    pen.lines(small, SOFT, 38.0, top + head, &lines);
}

/// The buttons along the bottom of the play field.
fn paint_buttons(pen: &mut Pen, lesson: &Lesson) {
    let high = BUTTON_HIGH * pen.grow;
    let y = buttons_top(pen);
    let last = lesson.at + 1 == lesson.steps.len();
    let next = if last { "PLAY" } else { "NEXT" };
    let weight = if lesson.progress.done || lesson.step() == Step::Keys {
        Weight::Main
    } else {
        Weight::Quiet
    };
    // A phone has its own buttons in the corners.
    let (from, to) = if lesson.touch() {
        (170.0, 470.0)
    } else {
        (34.0, 606.0)
    };
    pen.button(
        (from, y, 90.0, high),
        Click::Leave,
        Weight::Quiet,
        "LEAVE",
        "",
    );
    pen.button((to - 100.0, y, 100.0, high), Click::Next, weight, next, "");
    if lesson.at > 0 {
        let back = (to - 200.0, y, 90.0, high);
        pen.button(back, Click::Back, Weight::Quiet, "BACK", "");
    }
}

impl Game {
    /// Draw the lesson, or the offer of one, over the game surface at `game`
    /// (x, y, w, h; y up).
    pub(crate) fn paint_lesson(
        &mut self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        icons: &Arc<Font>,
    ) {
        self.lesson_view.buttons.clear();
        if self.lesson.is_none() && !self.lesson_is_offered() {
            return;
        }
        let load = |bytes| Arc::new(Font::from_slice(bytes).expect("the lesson's font"));
        let fonts = self.lesson_view.fonts.get_or_insert_with(|| Fonts {
            title: load(TITLE_FONT),
            body: load(BODY_FONT),
        });
        let (dx, dy, dw, dh) = game;
        let zoom = dw / SCREEN_W as f64;
        let touch = agg_gui::input_profile::is_mobile_touch();
        ctx.save();
        let mut pen = Pen {
            ctx,
            left: dx,
            top: dy + dh,
            zoom,
            grow: (0.85 / zoom).clamp(1.0, 1.35),
            fonts: fonts.clone(),
            icons: icons.clone(),
            cursor: self.lesson_view.cursor,
            buttons: Vec::new(),
        };
        match &self.lesson {
            None => {
                let under = if touch { "" } else { "and set up your keys" };
                let field = SCREEN_H - self.statbar.height();
                let area = (225.0, field as f64 / 2.0 + 42.0, 190.0, 42.0);
                pen.button(area, Click::Open, Weight::Quiet, "HOW TO PLAY", under);
            }
            Some(lesson) => {
                if lesson.step() == Step::Keys {
                    paint_keys(&mut pen, lesson, &self.menu.bindings);
                } else {
                    // A phone on its side has small buttons along the top.
                    let low = lesson.touch() && dx > dy;
                    paint_step(&mut pen, lesson, &self.menu.bindings, low);
                }
                paint_buttons(&mut pen, lesson);
            }
        }
        self.lesson_view.buttons = std::mem::take(&mut pen.buttons);
        ctx.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agg_gui::{Framebuffer, GfxCtx};

    #[test]
    fn a_phone_on_its_side_shows_the_ship_over_the_card() {
        let mut fb = Framebuffer::new(760, 351);
        let mut ctx = GfxCtx::new(&mut fb);
        let load = |bytes| Arc::new(Font::from_slice(bytes).unwrap());
        let zoom = 351.0 / SCREEN_H as f64;
        let mut pen = Pen {
            ctx: &mut ctx,
            left: 146.0,
            top: 351.0,
            zoom,
            grow: 0.85 / zoom,
            fonts: Fonts {
                title: load(TITLE_FONT),
                body: load(BODY_FONT),
            },
            icons: load(TITLE_FONT),
            cursor: (0, 0),
            buttons: Vec::new(),
        };
        for step in super::super::ON_TOUCH {
            let (_, text, _) = words(*step, true);
            let size = 14.5 * pen.grow;
            let lines = pen.wrapped(size, 564.0, text);
            assert!(lines.len() <= 2, "{step:?}: {lines:?}");
        }
    }
}
