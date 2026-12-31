//! # The practice field
//!
//! The game with nobody in it: the ship, the gauges, and rocks thrown in when
//! a step needs something to hit. Nothing can be lost here.

use super::Step;
use crate::bombers::Bombers;
use crate::fastdeaths::FastDeaths;
use crate::game::{Game, NUM_START_SHIPS, WORLD_H, WORLD_W};
use crate::gloops::Gloops;
use crate::goodies::Goodies;
use crate::hks::Hks;
use crate::pship::{PlayerShip, MAX_HP};
use crate::rect::Rect;
use crate::spikeballs::SpikeBalls;
use crate::turning;

/// Frames of turning each way that show the player has it: 45 degrees.
const TURNED: f32 = 4.0;
/// Beats of thrust that do: half a second.
const THRUSTED: u32 = 15;
/// Beats between one rock and the next, when the last one got away.
const ROCK_EVERY: u32 = 110;
/// How far off a rock comes in from, which is just outside the play field.
const ROCK_FROM: (f32, f32) = (360.0, 230.0);
/// Pixels a beat.
const ROCK_SPEED: f32 = 5.0;
const BLADES: u32 = 5;

/// What the player has done of the step so far.
#[derive(Default)]
pub(super) struct Progress {
    pub left: f32,
    pub right: f32,
    pub thrust: u32,
    pub done: bool,
    /// The ship's heading and score a beat ago.
    heading: f32,
    score: u32,
    /// Beats until another rock may come.
    next_rock: u32,
}

impl Progress {
    pub fn turned_left(&self) -> bool {
        self.left >= TURNED
    }

    pub fn turned_right(&self) -> bool {
        self.right >= TURNED
    }
}

impl Game {
    pub(super) fn clear_for_practice(&mut self) {
        self.gloops = Gloops::new();
        self.hks = Hks::new();
        self.bombers = Bombers::new();
        self.spikeballs = SpikeBalls::new();
        self.fastdeaths = FastDeaths::new();
        self.goodies = Goodies::new();
        self.goodies.reset(0, &mut self.net_rand);
        self.speaker.sprite.visible = false;
        self.explosions.reset();
        self.rocks.clear();
        self.ship = PlayerShip::new();
        self.ship.reset(NUM_START_SHIPS);
        self.ship.sprite.x_pos = (WORLD_W / 2) as f32;
        self.ship.sprite.y_pos = (WORLD_H / 2) as f32;
        self.ship.sprite.visible = true;
        self.local_player_dead = false;
        self.need_add_player = false;
    }

    /// Set the field up for the step the lesson is on.
    pub(super) fn begin_step(&mut self) {
        let Some(lesson) = &mut self.lesson else {
            return;
        };
        lesson.asking.clear();
        lesson.progress = Progress {
            heading: self.ship.sprite.cur_frame,
            score: self.ship.score,
            ..Progress::default()
        };
        self.rocks.clear();
        // The gauge that the shield drains starts well filled, and the blades
        // are only there to be thrown when they are what is taught.
        let step = lesson.step();
        self.ship.num_shields = 0;
        self.ship.add_shields(100);
        self.ship.num_bombs = if step == Step::Blades { BLADES } else { 0 };
    }

    pub(crate) fn lesson_beat(&mut self, clip: Rect) {
        let Some(step) = self.lesson.as_ref().map(|lesson| lesson.step()) else {
            return;
        };
        // The keys being chosen are not flying the ship yet.
        if step == Step::Keys {
            self.turn_keys.clear();
            return;
        }
        self.player_beat(clip);
        if self.local_player_dead {
            self.respawn();
        }
        self.ship.num_ships = NUM_START_SHIPS;
        self.ship.sprite.hp = self.ship.sprite.hp.clamp(MAX_HP / 2, MAX_HP);
        if self.ship.num_shields == 0 {
            self.ship.add_shields(100);
        }
        if step == Step::Blades && self.ship.num_bombs == 0 {
            self.ship.add_bombs(BLADES);
        }
        self.watch_progress(step);
        if matches!(step, Step::Fire | Step::Shield | Step::Blades) {
            self.keep_a_rock_coming();
        }
    }

    fn watch_progress(&mut self, step: Step) {
        let Some(lesson) = &mut self.lesson else {
            return;
        };
        let progress = &mut lesson.progress;
        let ship = &self.ship;

        // The short way round, whether a key or the stick turned it.
        let mut turned = turning::wrap(ship.sprite.cur_frame - progress.heading);
        if turned > turning::FRAMES / 2.0 {
            turned -= turning::FRAMES;
        }
        progress.heading = ship.sprite.cur_frame;
        if turned < 0.0 {
            progress.left -= turned;
        } else {
            progress.right += turned;
        }
        progress.thrust += ship.thrusting as u32;
        let broke_a_rock = ship.score > progress.score;
        progress.score = ship.score;

        progress.done |= match step {
            Step::Keys | Step::Ready => true,
            Step::Turn => progress.turned_left() && progress.turned_right(),
            Step::Thrust => progress.thrust >= THRUSTED,
            Step::Fire => broke_a_rock && !ship.shield_on,
            Step::Shield => broke_a_rock && ship.shield_on,
            Step::Blades => ship.bombs.iter().any(|blade| blade.visible),
        };
    }

    /// Send a rock at the ship from beyond the edge of the play field, from
    /// each corner in turn, unless there are plenty about.
    fn keep_a_rock_coming(&mut self) {
        let Some(lesson) = &mut self.lesson else {
            return;
        };
        let progress = &mut lesson.progress;
        progress.next_rock = progress.next_rock.saturating_sub(1);
        if progress.next_rock > 0 || self.rocks_alive() >= 4 {
            return;
        }
        let from = self.net_rand.rand(4);
        let x = if from & 1 == 0 { 1.0 } else { -1.0 } * ROCK_FROM.0;
        let y = if from & 2 == 0 { 1.0 } else { -1.0 } * ROCK_FROM.1;
        let far = (x * x + y * y).sqrt();
        let ship = &self.ship.sprite;
        // It keeps up with the ship, so it gets there wherever that drifts.
        self.rocks.throw(
            (ship.x_pos + x, ship.y_pos + y),
            (
                ship.x_delta - x / far * ROCK_SPEED,
                ship.y_delta - y / far * ROCK_SPEED,
            ),
        );
        if let Some(lesson) = &mut self.lesson {
            lesson.progress.next_rock = ROCK_EVERY;
        }
    }
}
