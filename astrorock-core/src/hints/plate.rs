//! # The hints' plates
//!
//! Put together like PRESS ENTER: see-through dark red in a bright red edge
//! with its corners cut, and the game's own red lettering. The keys are small
//! plates of their own that light up while they are down.

use super::{name, Click, Hint};
use crate::font::{Font, Justify};
use crate::frame::{BlitMode, Frame};
use crate::game::{Game, SCREEN_W};
use crate::input::{key_label, Binding};
use crate::rect::Rect;
use crate::smooth::{Look, Pictures, Placed};

/// PRESS ENTER's colors: what shows through, the edge, and its shadow.
const GLASS: u8 = 1;
const EDGE: u8 = 183;
const SHADOW: u8 = 189;
/// The lettering's two, and what they turn into on a key that is down.
const INK: u8 = 185;
const INK_EDGE: u8 = 190;
const LIT: u8 = 15;

const GAP: i32 = 8;
const LINE: i32 = 19;
/// PRESS ENTER and the ship are in the middle of the play field, at 192.
const OFFER_Y: i32 = 250;
const HINT_Y: i32 = 290;
const CHANGE_Y: i32 = 348;
/// On a phone the thumbs and their buttons are below.
const TOUCH_HINT_Y: i32 = 90;

/// What a plate says.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(super) struct Words {
    /// Each key, and whether it is down.
    pub keys: Vec<(String, bool)>,
    /// Any one of them will do.
    pub either: bool,
    pub title: String,
    pub line: String,
}

struct Plate {
    words: Words,
    y: i32,
    click: Option<Click>,
    /// Boxed to stay where it is: its picture goes by its address.
    art: Box<Frame>,
    made: Pictures,
}

impl Plate {
    fn area(&self) -> Rect {
        let (w, h) = (self.art.width, self.art.height);
        let (left, top) = ((SCREEN_W - w) / 2, self.y - h / 2);
        Rect::new(left, top, left + w, top + h)
    }
}

/// The plates on the screen, and the one the mouse went down on.
#[derive(Default)]
pub(crate) struct Plates {
    font: Option<Font>,
    shown: Vec<Plate>,
    pressed: Option<Click>,
}

impl Plates {
    fn show(&mut self, wanted: Vec<(Words, i32, Option<Click>)>) {
        let font = self.font.get_or_insert_with(Font::astro);
        let mut old = std::mem::take(&mut self.shown);
        for (words, y, click) in wanted {
            let same = |p: &Plate| p.words == words && p.y == y && p.click == click;
            let plate = match old.iter().position(same) {
                Some(i) => old.swap_remove(i),
                None => Plate {
                    art: Box::new(draw(&words, font)),
                    words,
                    y,
                    click,
                    made: Pictures::default(),
                },
            };
            self.shown.push(plate);
        }
    }

    fn at(&self, x: i32, y: i32) -> Option<Click> {
        let mut plates = self.shown.iter();
        plates.find(|p| p.area().pt_in_rect(x, y))?.click
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.pressed = self.at(x, y);
    }

    /// The button the mouse went down on, if it comes up on it too.
    pub fn release(&mut self, x: i32, y: i32) -> Option<Click> {
        let pressed = self.pressed.take();
        pressed.filter(|_| self.at(x, y) == pressed)
    }

    /// Each plate with the pictures it is drawn from, back to front.
    pub fn placed(&self) -> impl Iterator<Item = (&Pictures, Placed<'_>)> {
        self.shown.iter().map(|plate| {
            let mut placed = Placed::centered(&plate.art, Look::Overlay, &plate.area());
            placed.left += plate.area().left as f64;
            placed.top += plate.area().top as f64;
            (&plate.made, placed)
        })
    }
}

/// A plate's edge and glass over the whole of `area`.
fn draw_plate(art: &mut Frame, area: &Rect) {
    let (w, h) = (area.width(), area.height());
    for y in 0..h {
        for x in 0..w {
            // How far in from the edge, with the corners cut.
            let (dx, dy) = (x.min(w - 1 - x), y.min(h - 1 - y));
            let bit = match dx.min(dy).min(dx + dy - 4) {
                i32::MIN..=-1 => 0,
                0 => EDGE,
                1 => SHADOW,
                _ => GLASS,
            };
            art.pset(area.left + x, area.top + y, bit);
        }
    }
}

fn draw(words: &Words, font: &Font) -> Frame {
    let key_wide = |label: &str| font.width_of(label) + 14;
    let keys: i32 = words.keys.iter().map(|(k, _)| key_wide(k) + GAP).sum();
    let or = if words.either {
        font.width_of("OR") + GAP
    } else {
        0
    };
    let ors = or * (words.keys.len() as i32 - 1).max(0);
    let top_line = keys + ors + font.width_of(&words.title);
    let wide = top_line.max(font.width_of(&words.line)) + 28;
    let first = if words.keys.is_empty() { LINE } else { 23 };
    let second = if words.line.is_empty() { 0 } else { LINE };
    let mut art = Frame::new(wide, first + second + 12);
    let whole = art.bounds();
    draw_plate(&mut art, &whole);

    let mut lit = [0u8; 256];
    for (i, to) in lit.iter_mut().enumerate() {
        *to = match i as u8 {
            INK | EDGE => LIT,
            INK_EDGE => SHADOW,
            other => other,
        };
    }
    let middle = 6 + first / 2;
    let letters = middle - font.height() / 2;
    let mut pen = (wide - top_line) / 2;
    for (i, (label, down)) in words.keys.iter().enumerate() {
        if i > 0 && words.either {
            let mode = BlitMode::Transparent0;
            font.print(&mut art, pen, letters, "OR", Justify::Left, mode);
            pen += or;
        }
        let key = Rect::new(pen, middle - 11, pen + key_wide(label), middle + 11);
        let mut cap = Frame::new(key.width(), key.height());
        let all = cap.bounds();
        draw_plate(&mut cap, &all);
        let (x, y) = (7, (key.height() - font.height()) / 2);
        font.print(&mut cap, x, y, label, Justify::Left, BlitMode::Transparent0);
        let mode = if *down {
            BlitMode::RemapSource(&lit)
        } else {
            BlitMode::Transparent0
        };
        art.blit(&cap, &all, key.left, key.top, mode);
        pen += key.width() + GAP;
    }
    let mut print = |x, y, text: &str, justify| {
        font.print(&mut art, x, y, text, justify, BlitMode::Transparent0);
    };
    print(pen, letters, &words.title, Justify::Left);
    print(wide / 2, 6 + first + 3, &words.line, Justify::Center);
    art
}

impl Game {
    /// Bring the plates up to date with the game.
    pub(crate) fn show_plates(&mut self) {
        let mut wanted = Vec::new();
        if self.how_to_play_is_offered() {
            let offer = Words {
                title: "HOW TO PLAY".into(),
                ..Words::default()
            };
            wanted.push((offer, OFFER_Y, Some(Click::HowToPlay)));
        }
        if let (Some(hint), Some(hints)) = (self.hint(), &self.hints) {
            if let Some(&action) = hints.asking.first() {
                let ask = Words {
                    title: format!("PRESS A KEY FOR {}", name(action)),
                    line: "ESC LEAVES IT AS IT IS".into(),
                    ..Words::default()
                };
                wanted.push((ask, HINT_Y, None));
            } else {
                let y = if hints.touch() { TOUCH_HINT_Y } else { HINT_Y };
                wanted.push((self.hint_words(hint), y, None));
                if !hints.touch() {
                    let several = hint.actions().len() > 1;
                    let change = Words {
                        title: if several { "CHANGE KEYS" } else { "CHANGE KEY" }.into(),
                        ..Words::default()
                    };
                    wanted.push((change, CHANGE_Y, Some(Click::ChangeKey)));
                }
            }
        }
        self.plates.show(wanted);
    }

    pub(super) fn hint_words(&self, hint: Hint) -> Words {
        let Some(hints) = &self.hints else {
            return Words::default();
        };
        let bindings = &self.menu.bindings;
        let (title, line) = hint.words(hints.touch());
        let mut keys = Vec::new();
        if !hints.touch() {
            for &action in hint.actions() {
                for key in hints.keys_for(action, bindings) {
                    keys.push((key_label(&key), self.held.is_down_as(&key)));
                }
            }
        }
        let line = match hints.done {
            None => line.to_string(),
            Some(_) if hint == Hint::Turn && hints.on_cursor_keys(bindings) => format!(
                "{} AND {} LEAVE YOUR OTHER HAND TO FIRE",
                key_label(bindings.key_for(Binding::Left)),
                key_label(bindings.key_for(Binding::Right)),
            ),
            Some(_) => "GOOD".to_string(),
        };
        Words {
            either: hint.actions().len() == 1,
            keys,
            title: title.to_string(),
            line,
        }
    }

    #[cfg(test)]
    pub(super) fn plates_shown(&self) -> Vec<(Words, Rect, Option<Click>)> {
        let shown = self.plates.shown.iter();
        shown
            .map(|p| (p.words.clone(), p.area(), p.click))
            .collect()
    }
}
