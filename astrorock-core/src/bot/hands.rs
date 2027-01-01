//! The pilot's fingers: what turns a plan into keys held and tapped the
//! way a person would, rather than a new answer every beat.

use super::{turn_beats, turn_toward};
use crate::rand::Rand;

/// Beats a finger rests between two strokes on the turn keys.
const TURN_REST: u32 = 3;
/// How far off a heading has to be, in beats of turning, to put it right.
const NOTICED: f32 = 1.5;
/// The shortest press of the thrust key, and the shield's.
const THRUST_PRESS: u32 = 4;
const SHIELD_PRESS: u32 = 5;

/// The fingers on the keys: what each one is doing and for how long.
#[derive(Default)]
pub(super) struct Hands {
    /// The turn key held down: -1, 0 or 1.
    turning: i32,
    turn_rest: u32,
    thrusting: u32,
    shielding: u32,
    /// Shots left in this burst, and beats until the fire key moves.
    burst: u32,
    fire_down: bool,
    fire_wait: u32,
}

impl Hands {
    /// Turn in one held stroke, then leave it alone until it is off by
    /// enough to notice. The answer is how much of the beat the key is down
    /// for, left below zero: it is let go when the ship points right.
    pub fn turn(&mut self, frame: f32, heading: f32, hurry: bool) -> f32 {
        let turn = turn_toward(frame, heading);
        let way = if turn < 0.0 { -1 } else { 1 };
        if self.turning == 0 {
            self.turn_rest = self.turn_rest.saturating_sub(1);
            if self.turn_rest > 0 || turn_beats(frame, heading) < NOTICED {
                return 0.0;
            }
            self.turning = way;
        }
        let there = turn.abs() < 1.0;
        if way != self.turning || there {
            self.turning = 0;
            self.turn_rest = if hurry { 1 } else { TURN_REST };
        }
        // What it was turning to may have gone past the other way.
        if there || self.turning != 0 {
            turn
        } else {
            0.0
        }
    }

    /// Burn for as long as the plan says, but never a flicker of the key.
    pub fn thrust(&mut self, burn: &mut usize, pointing: bool) -> bool {
        let held = (1..THRUST_PRESS).contains(&self.thrusting);
        if held || (*burn > 0 && pointing) {
            self.thrusting += 1;
            *burn = burn.saturating_sub(1);
            return true;
        }
        self.thrusting = 0;
        false
    }

    pub fn shield(&mut self, wanted: bool) -> bool {
        if wanted {
            self.shielding = self.shielding.max(SHIELD_PRESS);
        }
        self.shielding = self.shielding.saturating_sub(1);
        self.shielding > 0
    }

    /// Tap out a burst while the target is lined up; it runs on a shot or
    /// two after. With rapid fire the key just stays down.
    pub fn fire(&mut self, lined_up: bool, rapid: bool, rand: &mut Rand) -> bool {
        if lined_up {
            self.burst = self.burst.max(1 + rand.rand(2));
        }
        if rapid {
            self.fire_down = lined_up;
            self.fire_wait = 0;
            return lined_up;
        }
        self.fire_wait = self.fire_wait.saturating_sub(1);
        if self.fire_wait == 0 {
            if self.fire_down {
                self.fire_down = false;
                self.fire_wait = 2 + rand.rand(2);
            } else if self.burst > 0 {
                self.fire_down = true;
                self.fire_wait = 2;
                self.burst -= 1;
            }
        }
        self.fire_down
    }
}
