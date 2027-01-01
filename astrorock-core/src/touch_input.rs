//! # Mobile touch + tilt input (modern layer)
//!
//! The virtual gamepad for phones: on-screen shield/fire/thrust holds
//! (chrome.rs draws them, title_screen.rs polls the fingers) and tilt
//! steering. Tilt finds the lean angle and turns the ship toward it
//! at the NORMAL key-rotate speed — a way to reach a direction, never
//! a faster-than-keys rotate. Everything here merges into the same
//! `ShipInputs` the keyboard feeds, and demo playback bypasses it
//! entirely (`sim_beat` gates on the Demo state).

use crate::game::{Game, Screen};
use crate::input::{Binding, KeysHeld};
use crate::turning;

/// Held state of the on-screen touch buttons (and gamepad buttons —
/// both merge into the same lane).
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub struct TouchHeld {
    pub left: bool,
    pub right: bool,
    pub shield: bool,
    pub fire: bool,
    pub thrust: bool,
    /// No on-screen button — gamepad West only.
    pub bomb: bool,
}

impl Game {
    /// Update the virtual-gamepad hold state (widget, per frame):
    /// `held` is down now, and `landed` was pressed since the last
    /// call, even if it is up again. Such a tap is down until the next
    /// call, so it turns the ship, and the next beat is told of it. A
    /// fresh FIRE or THRUST press also acts as Start/continue — the
    /// touch path through the press-Enter gates (spawn, tally skip,
    /// game over); both read as "go" under a thumb. Returns what was
    /// freshly pressed.
    pub fn set_touch(&mut self, held: TouchHeld, landed: TouchHeld) -> TouchHeld {
        let was = self.touch;
        let each = |f: fn(bool, bool, bool) -> bool| TouchHeld {
            left: f(held.left, landed.left, was.left),
            right: f(held.right, landed.right, was.right),
            shield: f(held.shield, landed.shield, was.shield),
            fire: f(held.fire, landed.fire, was.fire),
            thrust: f(held.thrust, landed.thrust, was.thrust),
            bomb: f(held.bomb, landed.bomb, was.bomb),
        };
        let fresh = each(|held, landed, was| landed || (held && !was));
        let down = each(|held, landed, _| held || landed);
        for (pressed, action) in [
            (fresh.fire, Binding::Fire),
            (fresh.thrust, Binding::Thrust),
            (fresh.shield, Binding::Shield),
            (fresh.bomb, Binding::Bomb),
        ] {
            if pressed {
                self.taps.pressed(action);
            }
        }
        if (fresh.fire || fresh.thrust) && !matches!(self.state, Screen::Menu) {
            self.enter_pressed = true;
        }
        if down != TouchHeld::default() {
            self.somebody_is_here();
        }
        self.touch = down;
        fresh
    }

    /// What the player holds or has pressed for one beat, by key, touch
    /// and gamepad.
    pub(crate) fn beat_keys(&mut self) -> KeysHeld {
        let (keys, touch) = (self.keys, self.touch);
        self.taps.beat(KeysHeld {
            thrust: keys.thrust || touch.thrust,
            shield: keys.shield || touch.shield,
            fire: keys.fire || touch.fire,
            bomb: keys.bomb || touch.bomb,
            ..keys
        })
    }

    /// Feed the tilt reading (screen-space lean, degrees). Inside the
    /// dead zone the ship keeps its heading; outside, the vector's
    /// angle becomes the rotation target: frame 0 points up, angles
    /// grow clockwise, 32 frames per turn — `atan2(sx, -sy)` in the
    /// game's screen coordinates (y down).
    pub fn set_tilt(&mut self, reading: Option<(f64, f64)>) {
        // Degrees of lean before tilt starts steering — mirrored by
        // the joystick pad's thin inner ring.
        const DEAD_ZONE: f64 = crate::joystick::DEAD_ZONE_DEG;
        self.tilt_target = reading.and_then(|(sx, sy)| {
            if (sx * sx + sy * sy).sqrt() < DEAD_ZONE {
                return None;
            }
            let angle = sx.atan2(-sy); // radians, 0 = up, clockwise
            let frame = (angle / std::f64::consts::TAU * 32.0 + 32.0) % 32.0;
            Some(frame as f32)
        });
    }

    /// Apply the tilt/joystick heading: the ship SNAPS to the stick
    /// direction (instant, by request — incremental chase felt
    /// confusing in play).
    pub(crate) fn apply_tilt_heading(&mut self) {
        if let Some(target) = self.tilt_target {
            if self.ship.sprite.visible {
                self.ship.sprite.cur_frame = turning::wrap(target);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilt_snaps_the_heading_instantly() {
        let mut g = Game::new(None);
        g.ship.sprite.visible = true;
        g.ship.sprite.cur_frame = 0.0; // pointing up

        // Lean hard right: heading snaps straight to east (frame 8).
        g.set_tilt(Some((30.0, 0.0)));
        g.apply_tilt_heading();
        assert_eq!(g.ship.sprite.cur_frame, 8.0);

        // Lean hard left: snaps to west (24) in ONE beat, no chase.
        g.set_tilt(Some((-30.0, 0.0)));
        g.apply_tilt_heading();
        assert_eq!(g.ship.sprite.cur_frame, 24.0);

        // Inside the dead zone: heading holds.
        g.set_tilt(Some((2.0, 3.0)));
        g.apply_tilt_heading();
        assert_eq!(g.ship.sprite.cur_frame, 24.0);
        g.set_tilt(None);
        g.apply_tilt_heading();
        assert_eq!(g.ship.sprite.cur_frame, 24.0);

        // It points exactly where the stick does, between two pictures too.
        g.set_tilt(Some((30.0, -20.0)));
        g.apply_tilt_heading();
        let want = 30.0f32.atan2(20.0) / std::f32::consts::TAU * 32.0;
        assert!((g.ship.sprite.cur_frame - want).abs() < 1e-3);
        g.set_tilt(Some((-30.0, 0.0)));
        g.apply_tilt_heading();

        // An invisible (dead) ship never snaps.
        g.ship.sprite.visible = false;
        g.set_tilt(Some((30.0, 0.0)));
        g.apply_tilt_heading();
        assert_eq!(g.ship.sprite.cur_frame, 24.0);
    }

    #[test]
    fn fresh_fire_touch_acts_as_start() {
        let mut g = Game::new(None);
        let fire = TouchHeld {
            fire: true,
            ..Default::default()
        };
        // On the menu a fire-hold means nothing.
        g.set_touch(fire, TouchHeld::default());
        assert!(!g.enter_pressed);
        g.set_touch(TouchHeld::default(), TouchHeld::default());

        // In play, the press edge doubles as Enter (spawn gate).
        g.state = Screen::Playing;
        g.set_touch(fire, TouchHeld::default());
        assert!(g.enter_pressed);
        g.enter_pressed = false;
        // Holding does not re-trigger.
        g.set_touch(fire, TouchHeld::default());
        assert!(!g.enter_pressed);
    }

    /// A tap can start and end between two looks at the fingers, and between
    /// two beats of the game.
    #[test]
    fn a_tap_counts_however_short_it_is() {
        let fire = TouchHeld {
            fire: true,
            ..Default::default()
        };
        let nothing = TouchHeld::default();
        let mut g = Game::new(None);
        g.state = Screen::Playing;

        // Down for one look with no beat in it.
        g.set_touch(fire, nothing);
        g.set_touch(nothing, nothing);
        assert!(g.beat_keys().fire);
        assert!(!g.beat_keys().fire, "once");

        // Never seen down at all.
        g.enter_pressed = false;
        g.set_touch(nothing, fire);
        assert!(g.enter_pressed, "it starts a game too");
        g.set_touch(nothing, nothing);
        assert!(g.beat_keys().fire);
        assert!(!g.beat_keys().fire, "once");

        // Let go and pressed again between two looks: a second shot.
        g.set_touch(fire, fire);
        assert!(g.beat_keys().fire);
        g.set_touch(fire, fire);
        assert!(!g.beat_keys().fire);
        assert!(g.beat_keys().fire);
        assert!(g.beat_keys().fire, "held");
    }

    #[test]
    fn a_tapped_turn_button_turns_the_ship() {
        let left = TouchHeld {
            left: true,
            ..Default::default()
        };
        let mut g = Game::new(None);
        g.state = Screen::Playing;
        g.count_turning(1000);
        g.turn_keys.clear();
        g.set_touch(TouchHeld::default(), left);
        g.count_turning(1016);
        g.set_touch(TouchHeld::default(), TouchHeld::default());
        g.count_turning(1032);
        let turned = g.turn_keys.take_beat();
        assert!((turned + 0.48).abs() < 0.01, "one look's worth: {turned}");
    }
}
