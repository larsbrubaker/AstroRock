//! # Headings between the art's (modern)
//!
//! The ship is drawn at 32 angles, 11.25 degrees apart, and the 1997 game
//! could point it no finer: a turn key moved it one picture a beat. Here
//! `cur_frame` is the heading itself, whole or not. Collisions and drawing
//! use the picture nearest to it, and drawing turns that picture the rest of
//! the way (smooth.rs), as Swarm did.
//!
//! A turn key turns the ship at the same rate as before, but for as long as
//! it is down rather than for whole beats ([`TurnKeys`]), so it stops where
//! it is let go. Recordings and the computer pilot still turn by whole
//! pictures: they fly on beats, and the recordings have to replay exactly.

use crate::heartbeat::BEATS_PER_SECOND;
use crate::sprite::Sprite;

/// Pictures in a full turn: 0 points up, and they go clockwise.
pub const FRAMES: f32 = 32.0;
const DEGREES_PER_FRAME: f32 = 360.0 / FRAMES;
const BEAT_MS: f32 = 1000.0 / BEATS_PER_SECOND as f32;

/// `heading` brought back into 0 up to 32.
pub(crate) fn wrap(heading: f32) -> f32 {
    let heading = heading.rem_euclid(FRAMES);
    // A hair under zero rounds up to a full turn.
    if heading < FRAMES {
        heading
    } else {
        0.0
    }
}

/// A heading in whole degrees, for the trig tables. On a whole frame this is
/// the original's `CurFrame * 360 / 32`.
pub(crate) fn degrees(heading: f32) -> u32 {
    (wrap(heading) * DEGREES_PER_FRAME) as u32
}

/// The picture nearest to `heading`, and how many degrees clockwise to turn
/// it from there.
pub(crate) fn nearest(heading: f32) -> (usize, f64) {
    let frame = heading.round();
    let left_over = (heading - frame) * DEGREES_PER_FRAME;
    (wrap(frame) as usize, left_over as f64)
}

/// The heading to draw a ship at, `ahead` (0 to 1) of the way through the
/// beat on screen: from where it was to where that beat turned it. Guessing
/// ahead instead would swing it back whenever a key is let go.
pub(crate) fn shown(ship: &Sprite, ahead: f32) -> f32 {
    wrap(ship.cur_frame - ship.frame_advance * (1.0 - ahead))
}

/// The heading to draw an enemy at, as [`shown`] does for a ship. It flies,
/// shoots and is hit as the picture `cur_frame` is in, which stands for the
/// whole step to the next. So it is drawn from half a step before that
/// picture to half a step after it: never further off than that.
pub(crate) fn shown_in_steps(enemy: &Sprite, ahead: f32) -> f32 {
    wrap(shown(enemy, ahead) - 0.5)
}

/// How long the turn keys were down, dealt out to the beats.
#[derive(Default)]
pub(crate) struct TurnKeys {
    counted_to_ms: u64,
    left_ms: f32,
    right_ms: f32,
}

impl TurnKeys {
    /// Count the time up to `now_ms`, with the keys as they were until now.
    pub fn count(&mut self, now_ms: u64, left: bool, right: bool) {
        let passed = now_ms.saturating_sub(self.counted_to_ms) as f32;
        self.counted_to_ms = self.counted_to_ms.max(now_ms);
        if left {
            self.left_ms += passed;
        }
        if right {
            self.right_ms += passed;
        }
    }

    /// One beat's turning, -1 (left all through it) to 1.
    pub fn take_beat(&mut self) -> f32 {
        let take = |held: &mut f32| {
            let part = held.min(BEAT_MS);
            *held -= part;
            part / BEAT_MS
        };
        take(&mut self.right_ms) - take(&mut self.left_ms)
    }

    /// After the beats: what a stall left over is dropped, as its beats are.
    pub fn drop_backlog(&mut self) {
        self.left_ms = self.left_ms.min(BEAT_MS);
        self.right_ms = self.right_ms.min(BEAT_MS);
    }

    /// Nobody is flying by these keys.
    pub fn clear(&mut self) {
        self.left_ms = 0.0;
        self.right_ms = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_is_the_nearest_picture_and_the_rest_of_the_turn() {
        assert_eq!(nearest(5.0), (5, 0.0));
        assert_eq!(nearest(5.25), (5, 2.8125));
        assert_eq!(nearest(5.75), (6, -2.8125));
        assert_eq!(nearest(31.75), (0, -2.8125));
        assert!((0..3200).all(|n| nearest(n as f32 / 100.0).1.abs() <= 5.63));
    }

    #[test]
    fn whole_frames_have_the_angles_they_always_had() {
        for frame in 0..32 {
            assert_eq!(degrees(frame as f32), (frame * 360 / 32) as u32);
        }
        assert_eq!(degrees(-0.5), 354);
        assert_eq!(wrap(-1e-9), 0.0);
    }

    #[test]
    fn an_enemy_is_drawn_within_half_a_step_of_the_picture_it_is_hit_as() {
        let mut enemy = Sprite::new();
        for n in 0..3200 {
            enemy.cur_frame = n as f32 / 100.0;
            let (_, turn) = nearest(shown_in_steps(&enemy, 1.0));
            assert!(turn.abs() <= 5.63);
            let off = shown_in_steps(&enemy, 1.0) - enemy.cur_frame.floor();
            let off = (off + 16.0).rem_euclid(FRAMES) - 16.0;
            assert!(off.abs() <= 0.5, "{n}: {off}");
        }
    }

    #[test]
    fn a_ship_turns_as_long_as_the_key_is_down() {
        for held in [5, 20, 33, 50, 71, 200, 1000] {
            let mut keys = TurnKeys::default();
            // Pressed 10 ms into a beat and let go `held` later, with the
            // screen drawn every 16 ms.
            keys.count(10, false, false);
            let (mut turned, mut beats) = (0.0, 0);
            let mut now = 10;
            let mut counted = false;
            for draw in (16..2000).step_by(16) {
                if !counted && draw >= 10 + held {
                    keys.count(10 + held, true, false);
                    counted = true;
                }
                keys.count(draw, !counted, false);
                now = now.max(draw);
                while (beats + 1) * 1000 / 30 <= now {
                    beats += 1;
                    let turn = keys.take_beat();
                    assert!((-1.0..=0.0).contains(&turn));
                    turned += turn;
                }
                keys.drop_backlog();
            }
            let want = -(held as f32) / BEAT_MS;
            assert!((turned - want).abs() < 0.01, "{held} ms turned {turned}");
        }
    }

    #[test]
    fn both_keys_cancel_and_a_stall_is_not_made_up_for() {
        let mut keys = TurnKeys::default();
        keys.count(33, true, true);
        assert_eq!(keys.take_beat(), 0.0);
        keys.count(5000, false, true);
        keys.drop_backlog();
        assert_eq!(keys.take_beat(), 1.0);
        assert_eq!(keys.take_beat(), 0.0);
    }
}
