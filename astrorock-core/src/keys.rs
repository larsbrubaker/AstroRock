//! # Keys into the game
//!
//! What each key does in each state: the ship's own go through the held
//! keys (input.rs), the rest act when they are pressed.

use agg_gui::event::Key;

use crate::game::{Game, Screen};
use crate::input::Binding;

impl Game {
    /// The window lost the keyboard: whatever is let go from here on is
    /// never reported.
    pub fn release_keys(&mut self) {
        self.count_turning(self.now_ms());
        self.held.release_all();
        self.taps.clear();
        self.keys_from_player();
    }

    /// No Shift is down any more.
    pub(crate) fn release_shift(&mut self) {
        self.held.release_shift();
        self.keys_from_player();
    }

    /// Count how long the turn keys have been down, before they change.
    pub(crate) fn count_turning(&mut self, now_ms: u64) {
        let left = self.keys.left || self.touch.left;
        let right = self.keys.right || self.touch.right;
        self.turn_keys.count(now_ms, left, right);
    }

    /// The player's keys fly the ship, except in a demo.
    pub(crate) fn keys_from_player(&mut self) {
        if self.state != Screen::Demo {
            self.keys = self.held.actions();
        }
    }

    /// Route a key through the bindings table (input.rs).
    pub fn set_key(&mut self, key: &Key, down: bool) -> bool {
        self.somebody_is_here();
        let code = agg_gui::event::physical_key();
        let code = code.as_deref();
        let changed = self.held.changes_what_keys_type();
        let bindings = &self.menu.bindings;
        let binding = self.layout.lookup(bindings, key, code, changed);
        self.count_turning(self.now_ms());
        let repeat = down && self.held.is_down(key, code);
        if down {
            self.held.press(key, code, binding, self.now_ms());
            if let Some(action) = binding.filter(|_| !repeat) {
                self.taps.pressed(action);
            }
        } else {
            self.held.release(key, code, binding);
        }
        self.keys_from_player();
        // `MyKbhit()` — ANY key interrupts demo playback.
        if self.state == Screen::Demo {
            if down {
                self.end_demo();
            }
            return true;
        }
        if down && self.hint_key(key, repeat) {
            return true;
        }
        // Menu-page key eaters run before the bindings see anything:
        // `STATE_GETAKEY` capture, high-score name typing, and the
        // help pages' arrow paging.
        if self.state == Screen::Menu && down {
            if self.menu.capture_key(key, &mut self.events)
                || self.menu.high_score_key(key, &mut self.events)
            {
                return true;
            }
            if let Some(action) = self.menu.quit_key(key, &mut self.events) {
                self.handle_menu_action(action);
                return true;
            }
            if self.menu.page == crate::menu::Page::Help
                && matches!(key, Key::ArrowLeft | Key::ArrowRight)
            {
                self.menu.help_arrow(*key == Key::ArrowRight);
                return true;
            }
        }
        match binding {
            Some(Binding::Start) => {
                if down {
                    self.enter_pressed = true;
                }
            }
            Some(Binding::Menu) => {
                if down {
                    match self.state {
                        Screen::Traditional
                            if self.traditional.as_ref().is_some_and(|run| run.over()) =>
                        {
                            self.enter_pressed = true;
                        }
                        // The requested flow: Esc pauses into options.
                        Screen::Playing | Screen::Traditional => {
                            self.menu.show_options_from_game();
                            self.state = Screen::Menu;
                        }
                        Screen::Menu => {
                            if let Some(action) = self.menu.on_escape() {
                                self.handle_menu_action(action);
                            }
                        }
                        // Esc skips the tally / game over, like the
                        // original's `KeyArray[SC_ESCAPE]` checks.
                        Screen::Intermission | Screen::GameOver => {
                            self.enter_pressed = true;
                        }
                        Screen::Demo => unreachable!("handled above"),
                    }
                }
            }
            // The ship's own keys are in `held` already.
            Some(_) => {}
            None => return false,
        }
        true
    }
}
