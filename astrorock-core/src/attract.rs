//! # Attract mode (modern)
//!
//! Left alone on the start screen, the game shows itself off as an arcade
//! machine does: a demo, a while of the start screen, another demo. Anyone
//! touching it starts the wait over, and the config page can turn it off.

use crate::game::{Game, Screen};
use crate::heartbeat::BEATS_PER_SECOND;
use crate::menu::Page;

/// Somebody was here a moment ago, and may only be reading the screen.
const FIRST_WAIT: u32 = 60 * BEATS_PER_SECOND as u32;
/// Nobody has touched it since the last demo.
const NEXT_WAIT: u32 = 30 * BEATS_PER_SECOND as u32;

/// How long the start screen has been left alone.
#[derive(Default)]
pub(crate) struct Attract {
    idle: u32,
    /// A demo has run since anyone was last here.
    shown: bool,
    cursor: (i32, i32),
}

impl Game {
    /// Somebody is here: a key, a button, a finger or the mouse.
    pub(crate) fn somebody_is_here(&mut self) {
        self.attract.idle = 0;
        self.attract.shown = false;
    }

    /// As [`Self::somebody_is_here`], if the mouse really moved: a browser
    /// also reports one that the page moved under.
    pub(crate) fn mouse_is_at(&mut self, x: i32, y: i32) {
        if self.attract.cursor != (x, y) {
            self.attract.cursor = (x, y);
            self.somebody_is_here();
        }
    }

    /// A demo ran to its end with the start screen after it.
    pub(crate) fn demo_was_shown(&mut self) {
        self.attract.idle = 0;
        self.attract.shown = true;
    }

    /// One beat of the start screen, which may be the one a demo starts on.
    pub(crate) fn attract_beat(&mut self) {
        // Whoever opened another page, or paused a game, is not done yet.
        if !self.menu.attract || self.menu.page != Page::Main || self.menu.from_game {
            self.attract.idle = 0;
            return;
        }
        self.attract.idle += 1;
        let wait = if self.attract.shown {
            NEXT_WAIT
        } else {
            FIRST_WAIT
        };
        if self.attract.idle >= wait && self.state == Screen::Menu {
            self.play_demo();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::touch_input::TouchHeld;
    use agg_gui::event::Key;

    struct Machine {
        game: Game,
        beats: u64,
    }

    impl Machine {
        fn new() -> Self {
            Self {
                game: Game::new(None),
                beats: 0,
            }
        }

        fn run(&mut self, beats: u32) {
            for _ in 0..beats {
                self.beats += 1;
                self.game.advance(self.beats * 1000 / 30 + 1);
            }
        }

        /// Beats of the start screen before a demo starts.
        fn wait(&mut self) -> u32 {
            (0..FIRST_WAIT * 2)
                .find(|_| {
                    self.run(1);
                    self.game.state == Screen::Demo
                })
                .expect("no demo")
        }

        fn see_the_demo_out(&mut self) {
            while self.game.state == Screen::Demo {
                self.run(1);
            }
            assert!(self.game.state == Screen::Menu);
        }
    }

    #[test]
    fn left_alone_it_shows_one_demo_after_another() {
        let mut m = Machine::new();
        assert!(m.wait().abs_diff(FIRST_WAIT) < 5);
        for _ in 0..2 {
            m.see_the_demo_out();
            assert!(m.wait().abs_diff(NEXT_WAIT) < 5);
        }
    }

    #[test]
    fn anyone_touching_it_starts_the_wait_over() {
        let touches: [fn(&mut Game, i32); 4] = [
            |g, _| {
                g.set_key(&Key::Char('w'), true);
                g.set_key(&Key::Char('w'), false);
            },
            |g, n| g.on_mouse_move(30 + n, 30),
            |g, _| g.on_mouse_down(5, 5),
            |g, _| {
                let left = TouchHeld {
                    left: true,
                    ..Default::default()
                };
                g.set_touch(left, TouchHeld::default());
                g.set_touch(TouchHeld::default(), TouchHeld::default());
            },
        ];
        for touch in touches {
            let mut m = Machine::new();
            m.run(FIRST_WAIT - 10);
            touch(&mut m.game, 1);
            assert!(m.wait().abs_diff(FIRST_WAIT) < 5);
            // After a demo too: whoever ended it may want to read.
            touch(&mut m.game, 2);
            m.see_the_demo_out();
            touch(&mut m.game, 3);
            assert!(m.wait().abs_diff(FIRST_WAIT) < 5);
        }
    }

    #[test]
    fn a_mouse_that_lies_still_is_nobody() {
        let mut m = Machine::new();
        m.game.on_mouse_move(30, 30);
        for _ in 0..FIRST_WAIT + 5 {
            m.run(1);
            m.game.on_mouse_move(30, 30);
        }
        assert!(m.game.state == Screen::Demo);
    }

    #[test]
    fn no_demo_over_another_page_a_paused_game_or_when_turned_off() {
        let set_ups: [fn(&mut Game); 3] = [
            |g| g.menu.page = Page::Help,
            |g| g.menu.show_options_from_game(),
            |g| g.menu.attract = false,
        ];
        for set_up in set_ups {
            let mut m = Machine::new();
            set_up(&mut m.game);
            m.run(FIRST_WAIT * 2);
            assert!(m.game.state == Screen::Menu);
        }
    }
}
