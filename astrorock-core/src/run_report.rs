//! # Run reports — "a run ended with this score"
//!
//! A modern platform seam with no 1997 counterpart: when a run is over
//! the game tells the platform its score. A host page can put that on
//! a scoreboard; the game itself knows nothing about who listens.
//! Shells hand a [`RunReporter`] to the game at startup, the way they
//! hand over the audio sink and the settings store. Without one
//! (native, tests) nothing happens.
//!
//! A run is over when GAME OVER appears, and that is when its score is
//! reported, so a player who closes the page on the GAME OVER screen
//! has still been counted. The world keeps simulating under the
//! overlay and shots in flight can still score: if the score rose by
//! the time the game leaves GAME OVER, it is reported once more. So a
//! finished run makes one report, or two with the second one higher. A
//! run in progress, a demo and a paused game report nothing.
//!
//! The report is output only: it draws no random numbers and changes
//! no game state, so the lockstep simulation is the same with or
//! without a reporter.

/// Platform hook for a finished run.
pub trait RunReporter {
    /// A run is over and `score` is its score, 0 included. Called when
    /// GAME OVER appears, and once more on leaving GAME OVER if the
    /// score rose under it; the later call is always the higher one,
    /// so a listener that keeps the highest score has the final one.
    fn run_ended(&mut self, score: u32);
}

/// The game's side of the seam: the installed reporter, plus what the
/// run now showing GAME OVER has already reported.
#[derive(Default)]
pub(crate) struct RunReports {
    reporter: Option<Box<dyn RunReporter>>,
    /// The score reported when GAME OVER appeared; `None` outside it.
    reported: Option<u32>,
}

impl RunReports {
    /// GAME OVER just appeared (`enter_game_over`, the one place the
    /// state is entered): report the score so far.
    pub(crate) fn run_over(&mut self, score: u32) {
        self.reported = Some(score);
        self.tell(score);
    }

    /// The game is leaving GAME OVER (`game_over_to_menu`, the one way
    /// out): report again only if the score rose under the overlay.
    pub(crate) fn left_game_over(&mut self, score: u32) {
        if self.reported.take().is_some_and(|told| score > told) {
            self.tell(score);
        }
    }

    fn tell(&mut self, score: u32) {
        if let Some(reporter) = self.reporter.as_deref_mut() {
            reporter.run_ended(score);
        }
    }
}

impl crate::game::Game {
    /// Install the platform's run reporter.
    pub fn set_run_reporter(&mut self, reporter: Box<dyn RunReporter>) {
        self.run_reports.reporter = Some(reporter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, Screen};
    use crate::menu::MenuAction;
    use agg_gui::event::Key;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Records every report so a test can count them.
    struct Recorder(Rc<RefCell<Vec<u32>>>);

    impl RunReporter for Recorder {
        fn run_ended(&mut self, score: u32) {
            self.0.borrow_mut().push(score);
        }
    }

    fn game_with_recorder() -> (Game, Rc<RefCell<Vec<u32>>>) {
        let reports = Rc::new(RefCell::new(Vec::new()));
        let mut g = Game::new(None);
        g.set_run_reporter(Box::new(Recorder(reports.clone())));
        (g, reports)
    }

    /// Step the simulation n beats (33.4ms each).
    fn step(g: &mut Game, from_ms: u64, beats: u64) -> u64 {
        let target = from_ms + beats * 1000 / 30 + 2;
        g.advance(target);
        target
    }

    /// One Enter press, held for a single beat.
    fn press_enter(g: &mut Game, now: u64) -> u64 {
        g.set_key(&Key::Enter, true);
        let now = step(g, now, 1);
        g.set_key(&Key::Enter, false);
        now
    }

    /// Attract -> game, then through the spawn gate.
    fn start_and_spawn(g: &mut Game) -> u64 {
        let now = press_enter(g, 0);
        press_enter(g, now)
    }

    /// The last ship dies: the sim's own death check ends the run.
    /// The wreck is hidden, as a killed ship is, so nothing can hit it
    /// and it cannot fire: with no shots in flight the score stays put
    /// under the overlay. Returns the score when GAME OVER appeared.
    fn lose_the_last_ship(g: &mut Game, now: u64) -> (u64, u32) {
        g.ship.num_ships = 0;
        g.ship.sprite.visible = false;
        g.local_player_dead = true;
        let now = step(g, now, 1);
        assert!(g.state == Screen::GameOver, "the run should be over");
        (now, g.ship.score)
    }

    #[test]
    fn a_run_is_reported_once_when_game_over_appears() {
        let (mut g, reports) = game_with_recorder();
        let mut now = start_and_spawn(&mut g);
        g.ship.score = 4321;
        let at_entry;
        (now, at_entry) = lose_the_last_ship(&mut g, now);

        // Reported already: closing the page on GAME OVER loses nothing.
        assert_eq!(at_entry, 4321);
        assert_eq!(*reports.borrow(), vec![at_entry]);

        // Nothing scores under the overlay, so sitting on it and then
        // leaving it adds no second report.
        now = step(&mut g, now, 5);
        assert_eq!(g.ship.score, at_entry, "score moved under the overlay");
        now = press_enter(&mut g, now);
        assert!(g.state == Screen::Menu);
        assert!(g.menu.high_score_rank(at_entry).is_some());
        assert_eq!(*reports.borrow(), vec![at_entry]);

        // Nor does sitting on the start screen afterwards.
        step(&mut g, now, 30);
        assert_eq!(*reports.borrow(), vec![at_entry]);
    }

    #[test]
    fn a_score_that_rises_under_game_over_is_reported_again_on_leaving() {
        let (mut g, reports) = game_with_recorder();
        let mut now = start_and_spawn(&mut g);

        // Quit through the confirm page: GAME OVER over a live ship.
        g.handle_menu_action(MenuAction::EndGame);
        assert!(g.state == Screen::GameOver);
        let at_entry = g.ship.score;
        assert_eq!(*reports.borrow(), vec![at_entry]);

        // The ship still flies under the overlay: park it on a big
        // rock and fire point-blank until the hits score.
        let idx = g.rocks.big().iter().position(|s| s.visible).unwrap();
        let (rx, ry) = (g.rocks.big()[idx].x_pos, g.rocks.big()[idx].y_pos);
        for _ in 0..60 {
            g.ship.sprite.x_pos = rx;
            g.ship.sprite.y_pos = ry;
            g.ship.sprite.x_delta = 0.0;
            g.ship.sprite.y_delta = 0.0;
            g.ship.sprite.hp = 9999; // survive the ram for this test
            g.set_key(&Key::Char('m'), true);
            now = step(&mut g, now, 1);
            g.set_key(&Key::Char('m'), false);
            now = step(&mut g, now, 1);
            if g.ship.score > at_entry {
                break;
            }
        }
        assert!(g.state == Screen::GameOver, "still under the overlay");
        let before_exit = g.ship.score;
        assert!(before_exit > at_entry, "nothing scored under the overlay");
        // Still one report: a rising score is not reported beat by beat.
        assert_eq!(*reports.borrow(), vec![at_entry]);

        // Leaving GAME OVER reports the final, higher score.
        press_enter(&mut g, now);
        assert!(g.state == Screen::Menu);
        assert_eq!(*reports.borrow(), vec![at_entry, before_exit]);
    }

    #[test]
    fn a_run_in_progress_reports_nothing() {
        let (mut g, reports) = game_with_recorder();
        let mut now = start_and_spawn(&mut g);
        g.ship.score = 900;
        now = step(&mut g, now, 60);

        // Losing a ship with more in reserve is not the end of a run.
        g.local_player_dead = true;
        now = step(&mut g, now, 1);
        assert!(g.state == Screen::Playing && g.need_add_player);

        // Neither is pausing into the options page and resuming.
        g.set_key(&Key::Escape, true);
        g.set_key(&Key::Escape, false);
        assert!(g.state == Screen::Menu && g.menu.from_game);
        g.handle_menu_action(MenuAction::ResumeGame);
        step(&mut g, now, 30);

        assert!(
            reports.borrow().is_empty(),
            "reported: {:?}",
            reports.borrow()
        );
    }

    #[test]
    fn a_score_of_zero_is_reported_when_the_player_quits() {
        let (mut g, reports) = game_with_recorder();
        let now = start_and_spawn(&mut g);

        // Esc -> Quit -> Yes: the run ends with nothing scored, which
        // never makes the high-score table but is still a run.
        assert_eq!(g.ship.score, 0);
        g.handle_menu_action(MenuAction::EndGame);
        assert!(g.state == Screen::GameOver);
        assert_eq!(*reports.borrow(), vec![0]);

        // Left at once, still on 0: no second report.
        press_enter(&mut g, now);
        assert!(g.state == Screen::Menu);
        assert_eq!(g.ship.score, 0);
        assert_eq!(*reports.borrow(), vec![0]);
    }

    #[test]
    fn each_run_reports_for_itself_and_the_timeout_exit_adds_nothing() {
        let (mut g, reports) = game_with_recorder();
        let mut now = start_and_spawn(&mut g);
        g.ship.score = 50;
        let first;
        (now, first) = lose_the_last_ship(&mut g, now);

        // Nobody presses anything: GAME OVER times out on its own.
        let mut guard = 0;
        while g.state == Screen::GameOver {
            now = step(&mut g, now, 1);
            guard += 1;
            assert!(guard < 700, "GAME OVER never timed out");
        }
        assert_eq!(g.ship.score, first, "score moved under the overlay");
        assert_eq!(*reports.borrow(), vec![first]);

        // Back to the main page, then a second run: its own report,
        // though its score is no higher than what the first one left.
        g.menu.show_main();
        now = press_enter(&mut g, now);
        assert!(g.state == Screen::Playing, "second run should start");
        now = press_enter(&mut g, now);
        g.ship.score = 20;
        let second;
        (now, second) = lose_the_last_ship(&mut g, now);
        press_enter(&mut g, now);
        assert_eq!(*reports.borrow(), vec![first, second]);
    }

    #[test]
    fn a_demo_interrupted_by_a_click_reports_nothing() {
        let (mut g, reports) = game_with_recorder();
        g.handle_menu_action(MenuAction::PlayDemo);
        assert!(g.state == Screen::Demo);
        let now = step(&mut g, 0, 30);
        // A click interrupts the recording, back to the start screen.
        g.on_mouse_down(10, 10);
        assert!(g.state == Screen::Menu);
        step(&mut g, now, 5);
        assert!(reports.borrow().is_empty());
    }

    #[test]
    fn a_game_without_a_reporter_ends_its_run_the_same_way() {
        let mut g = Game::new(None);
        let mut now = start_and_spawn(&mut g);
        (now, _) = lose_the_last_ship(&mut g, now);
        press_enter(&mut g, now);
        assert!(g.state == Screen::Menu);
    }
}
