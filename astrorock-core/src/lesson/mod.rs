//! # How to play (modern)
//!
//! A lesson offered under the PRESS ENTER plate at the start of a game. It
//! sets up the keys first, because the rest is practiced on them, and then
//! goes through what the ship can do one thing at a time. Each is tried out
//! in the real game on an empty field (practice.rs), so it handles, sounds
//! and shows on the gauges as it will in play. When it ends, the game it was
//! opened from starts over.
//!
//! On a phone the keys and the blades are left out: it has buttons on the
//! screen, and none of them throws a blade.

mod practice;
mod view;

use agg_gui::event::Key;

use crate::events::GameEvent;
use crate::game::{Game, Screen};
use crate::input::{Binding, Bindings};
use practice::Progress;
pub(crate) use view::LessonView;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    Keys,
    Turn,
    Thrust,
    Fire,
    Shield,
    Blades,
    Ready,
}

const ON_KEYS: &[Step] = &[
    Step::Keys,
    Step::Turn,
    Step::Thrust,
    Step::Fire,
    Step::Shield,
    Step::Blades,
    Step::Ready,
];
const ON_TOUCH: &[Step] = &[
    Step::Turn,
    Step::Thrust,
    Step::Fire,
    Step::Shield,
    Step::Ready,
];

/// The order the keys are asked for: the turning hand, then the other.
const ASK_ORDER: [Binding; 6] = [
    Binding::Left,
    Binding::Right,
    Binding::Thrust,
    Binding::Fire,
    Binding::Shield,
    Binding::Bomb,
];

/// What can be clicked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Click {
    /// The offer under PRESS ENTER.
    Open,
    HomeRow,
    Classic,
    AskAll,
    Ask(Binding),
    Back,
    Next,
    Leave,
}

pub(crate) struct Lesson {
    steps: &'static [Step],
    at: usize,
    /// The level of the game it was opened from.
    level: u32,
    /// The actions still to be given a key, the next one first.
    asking: Vec<Binding>,
    progress: Progress,
}

impl Lesson {
    pub fn step(&self) -> Step {
        self.steps[self.at]
    }

    fn touch(&self) -> bool {
        self.steps == ON_TOUCH
    }
}

/// Whether a key for the ship is one of the cursor keys.
pub(crate) fn on_cursor_keys(bindings: &Bindings) -> bool {
    ASK_ORDER.iter().any(|&action| {
        matches!(
            bindings.key_for(action),
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
        )
    })
}

impl Game {
    /// The offer stands until the first ship of the game is launched.
    pub(crate) fn lesson_is_offered(&self) -> bool {
        self.lesson_offered && self.need_add_player && self.state == Screen::Playing
    }

    pub(crate) fn start_lesson(&mut self, touch: bool) {
        self.lesson = Some(Lesson {
            steps: if touch { ON_TOUCH } else { ON_KEYS },
            at: 0,
            level: self.level as u32,
            asking: Vec::new(),
            progress: Progress::default(),
        });
        self.state = Screen::Lesson;
        self.clear_for_practice();
        self.begin_step();
    }

    /// Back to the start of the game the lesson was opened from.
    fn end_lesson(&mut self, finished: bool) {
        if let Some(lesson) = self.lesson.take() {
            self.start_game(lesson.level);
            self.lesson_offered = !finished;
        }
    }

    pub(crate) fn lesson_click(&mut self, click: Click) {
        self.events.push(GameEvent::SfxClicked);
        if click == Click::Open {
            self.start_lesson(agg_gui::input_profile::is_mobile_touch());
            return;
        }
        let Some(lesson) = &mut self.lesson else {
            return;
        };
        lesson.asking.clear();
        match click {
            Click::Open => {}
            Click::HomeRow | Click::Classic => {
                self.menu.bindings = match click {
                    Click::HomeRow => Bindings::home_row(),
                    _ => Bindings::default(),
                };
                self.menu.settings_dirty = true;
            }
            Click::AskAll => lesson.asking = ASK_ORDER.to_vec(),
            Click::Ask(action) => lesson.asking = vec![action],
            Click::Back => {
                lesson.at = lesson.at.saturating_sub(1);
                self.begin_step();
            }
            Click::Next => self.next_step(),
            Click::Leave => self.end_lesson(false),
        }
    }

    pub(crate) fn next_step(&mut self) {
        let Some(lesson) = &mut self.lesson else {
            return;
        };
        if lesson.at + 1 < lesson.steps.len() {
            lesson.at += 1;
            self.begin_step();
        } else {
            self.end_lesson(true);
        }
    }

    /// A key pressed during the lesson. True when that is all it does;
    /// otherwise it goes on to fly the ship.
    pub(crate) fn lesson_key(&mut self, key: &Key) -> bool {
        let Some(lesson) = &mut self.lesson else {
            return false;
        };
        if let Some(&action) = lesson.asking.first() {
            if *key == Key::Escape {
                lesson.asking.clear();
            } else if Bindings::assignable(key) {
                lesson.asking.remove(0);
                self.menu.bindings.assign(action, key.clone());
                self.menu.settings_dirty = true;
                self.events.push(GameEvent::SfxClicked);
            }
            return true;
        }
        match key {
            Key::Escape => self.lesson_click(Click::Leave),
            Key::Enter => self.lesson_click(Click::Next),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
