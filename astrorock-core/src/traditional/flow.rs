//! Traditional mode inside the game: starting a run, the 30 Hz beat, and
//! the way back to the menu.

use super::Traditional;
use crate::game::{entropy_seed, Game, Screen};
use crate::menu_pages::ScoreTable;
use crate::pship::ShipInputs;

impl Game {
    pub(crate) fn start_traditional(&mut self) {
        self.traditional = Some(Traditional::new(entropy_seed()));
        self.state = Screen::Traditional;
    }

    pub(crate) fn traditional_beat(&mut self) {
        let Some(run) = &mut self.traditional else {
            self.menu.show_main();
            self.state = Screen::Menu;
            return;
        };
        if run.can_leave(self.enter_pressed) {
            self.end_traditional();
            return;
        }
        let (keys, touch) = (self.keys, self.touch);
        let inputs = ShipInputs {
            left: keys.left || touch.left,
            right: keys.right || touch.right,
            thrust: keys.thrust || touch.thrust,
            shield: keys.shield || touch.shield,
            fire: keys.fire || touch.fire,
            bomb: false,
        };
        run.beat(inputs, self.tilt_target, &mut self.events);
    }

    /// Back to the start screen, through the name page when the score made
    /// Traditional's own table. The platform hears nothing about the run:
    /// its board holds scores from the 1997 rules, and these are on
    /// another scale.
    pub(crate) fn end_traditional(&mut self) {
        let score = self.traditional.take().map_or(0, |run| run.score);
        self.menu.score_table = ScoreTable::Traditional;
        if score > 0 && self.menu.high_score_rank(score).is_some() {
            self.menu.start_high_score_entry(score);
        } else {
            self.menu.show_main();
        }
        self.state = Screen::Menu;
    }
}
