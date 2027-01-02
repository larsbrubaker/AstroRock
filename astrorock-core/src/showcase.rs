//! # The bad-guy showcase monitor
//!
//! `SwitchBadGuy`/`UpdateBadGuyScreen`/`DrawBadGuyScreen` from
//! `StartScreen.cpp`: a random subject from 15 — the ship, five
//! enemies, a rock, and the eight goodies — switches every
//! `SWITCHBADGUYPAUSE` beats behind nine frames of TV static and
//! fades in through the `FadeBlit` tables.
//!
//! What turns like the ship is left to the window to draw, at every angle
//! between its pictures ([`Showcase::turning`]; modern).

use std::rc::Rc;

use crate::assets;
use crate::events::{Events, GameEvent};
use crate::frame::{BlitMode, Frame};
use crate::palette::{FadeBlits, NUM_FADES};
use crate::rand::Rand;
use crate::sequence::{self, FrameSequence};
use crate::smooth::{Look, Pictures, Placed};
use crate::turning;

/// `#define SWITCHBADGUYPAUSE 150`
pub(crate) const SWITCH_PAUSE: i32 = 150;
/// `#define NUMSTATICUPDATES 9`
pub(crate) const NUM_STATIC_UPDATES: i32 = 9;
/// `BADGUYX/Y` — direct screen coordinates.
const BADGUY_X: i32 = 320;
const BADGUY_Y: i32 = 150;
/// Spikeballs are showcase type 2 (they get the roll-walk dance).
const TYPE_SPIKEBALL: usize = 2;
/// The ship, bomber, hunter-killer and kamikaze: 32 pictures of one turn.
const TYPES_TURNING: [usize; 4] = [0, 3, 4, 5];

pub(crate) struct Presentation {
    pub frame: f32,
    pub pitch: f32,
    pub roll: f32,
    pub scale: f32,
}

pub(crate) struct Showcase {
    seqs: Vec<Rc<FrameSequence>>,
    statics: [Frame; 3],
    pub(crate) cur: usize,
    pub(crate) pause: i32,
    cur_frame: f32,
    spike_dir: f32,
    visits: [u32; 15],
    pub(crate) cur_fade: usize,
    /// Copies of `seqs`, in the start screen's own colors.
    pub(crate) made: Pictures,
}

impl Showcase {
    pub(crate) fn new() -> Self {
        // `SwitchBadGuy` type order, goodies in `GetType` order.
        let seqs: Vec<Rc<FrameSequence>> = vec![
            sequence::ship(),
            sequence::gloop(),
            sequence::spkball(),
            sequence::bomber(),
            sequence::hk(),
            sequence::fastdeth(),
            sequence::ast_big(),
            sequence::health(),
            sequence::pows(),
            sequence::rapid(),
            sequence::spred(),
            sequence::bombg(),
            sequence::gun01(),
            sequence::gun02(),
            sequence::one_up(),
        ];
        Self {
            seqs,
            statics: [
                assets::frame_from_indexed_png(assets::STATIC1_PNG),
                assets::frame_from_indexed_png(assets::STATIC2_PNG),
                assets::frame_from_indexed_png(assets::STATIC3_PNG),
            ],
            cur: 0,
            // Starts at the threshold: the first beat switches.
            pause: SWITCH_PAUSE,
            cur_frame: 0.0,
            spike_dir: 1.0,
            visits: [0; 15],
            cur_fade: 0,
            made: Pictures::default(),
        }
    }

    /// `SwitchBadGuy(type)` — the help pages pick their subject
    /// manually; the static burst plays like any other switch.
    pub(crate) fn switch_to(&mut self, subject: usize) {
        self.cur = subject % self.seqs.len();
        self.pause = 0;
    }

    /// One menu beat (`UpdateBadGuyScreen` + the switch check).
    /// `auto_switch` is off during the help pages (`ScreenState !=
    /// STATE_HELP` gate in StartScreenUpdate).
    pub(crate) fn update(&mut self, local_rand: &mut Rand, events: &mut Events, auto_switch: bool) {
        if auto_switch && self.pause >= SWITCH_PAUSE {
            let n = self.seqs.len() as u32;
            let mut next = local_rand.rand(n) as usize;
            while next == self.cur {
                next = local_rand.rand(n) as usize;
            }
            self.cur = next;
            self.pause = 0;
            // `curframe` is a persistent static — it keeps counting
            // across switches (no reset in SwitchBadGuy).
        }

        if self.cur == TYPE_SPIKEBALL {
            // The roll-walk dance (LocalRand — visual only).
            self.cur_frame += self.spike_dir;
            if self.cur_frame > 60.0 {
                self.cur_frame = 0.0;
            }
            if self.cur_frame < 0.0 {
                self.cur_frame = 60.0;
            }
            if (self.cur_frame as i32) % 20 == 0 {
                self.cur_frame = (local_rand.rand(4) * 20) as f32;
                if local_rand.rand(2) != 0 {
                    self.spike_dir = -1.0;
                    if self.cur_frame == 0.0 {
                        self.cur_frame = 60.0;
                    }
                } else {
                    self.spike_dir = 1.0;
                    if self.cur_frame == 60.0 {
                        self.cur_frame = 0.0;
                    }
                }
            }
        } else {
            self.cur_frame += 1.0;
        }

        if self.pause == 0 {
            self.visits[self.cur] = self.visits[self.cur].wrapping_add(1);
            events.push(GameEvent::SfxStatic);
        }

        // Fade the fresh subject in from black behind the static.
        if self.pause >= NUM_STATIC_UPDATES - 1
            && self.pause < NUM_FADES as i32 + NUM_STATIC_UPDATES
        {
            let fade = NUM_FADES as i32 + NUM_STATIC_UPDATES - self.pause;
            self.cur_fade = (fade.min(NUM_FADES as i32 - 1)) as usize;
        } else {
            self.cur_fade = 0;
        }
        self.pause += 1;
    }

    /// The subject as a picture for the window and how much of it has faded
    /// in, if it is one that turns and the static has cleared. `ahead` (0 to
    /// 1) is how far into the beat on screen it is.
    pub(crate) fn turning(&self, ahead: f32) -> Option<(Placed<'_>, f32)> {
        if !TYPES_TURNING.contains(&self.cur) || self.pause < NUM_STATIC_UPDATES {
            return None;
        }
        // It turns one picture a beat.
        let heading = turning::wrap(self.cur_frame - (1.0 - ahead));
        let (frame, turn) = turning::nearest(heading);
        let art = &self.seqs[self.cur].frames[frame];
        let placed = Placed::at(art, Look::Plain, 1.0, BADGUY_X as f64, BADGUY_Y as f64);
        let seen = 1.0 - self.cur_fade as f32 / (NUM_FADES - 1) as f32;
        Some((placed.turned(turn), seen))
    }

    fn presentation(&self, beats: f32) -> Presentation {
        use std::f32::consts::TAU;
        let reverse = self.visits[self.cur].is_multiple_of(2);
        let sign = if reverse { -1. } else { 1. };
        let t = beats / (SWITCH_PAUSE - NUM_STATIC_UPDATES + 1) as f32;
        let a = TAU * t;
        let sweep = t - 0.074 * a.sin();
        let turn = sign * 32. * sweep;
        let bank = sign * (a * 1.5).sin();
        let lift = (a * 0.73).cos();
        let (frame, pitch, roll, size) = match self.cur {
            0 => (16. + turn, 0.32 * lift, 0.38 * bank, 1.27),
            1 => (beats * 0.19, 0., 0., 1.52),
            2 => {
                // Let each pair of hemispheres finish before changing axis.
                let step = beats / 43.;
                let axis = (step.floor() + if reverse { 1. } else { 0. }) % 3.;
                let forward = (step.floor() % 2. == 0.) != reverse;
                (
                    axis * 20.
                        + 19.
                            * if forward {
                                step.fract()
                            } else {
                                1. - step.fract()
                            },
                    0.17 * lift,
                    0.16 * bank,
                    1.43,
                )
            }
            3 => (14. + turn, 0.38 * lift, 0.36 * bank, 1.36),
            4 => (18. + turn, 0.42 * lift, 0.52 * bank, 1.51),
            5 => (16. + turn, 0.37 * bank, 0.48 * lift, 1.42),
            6 => (turn * 0.71, 0., 0., 1.),
            // Hold the detailed face longer and bring the neck upright.
            7 => (
                sign * 30. * (t - 0.102 * a.sin() - 0.022 * (2. * a).sin()),
                0.11 * lift,
                0.34 * bank,
                1.48,
            ),
            8 => (beats * 0.15, 0., 0., 1.83),
            9 => (beats * 0.29, 0.28 * lift, 0.22 * bank, 1.88),
            10 => (beats * 0.25, 0.23 * bank, 0.32 * lift, 1.88),
            11 => (sign * 30. * sweep, 0.35 * lift, 0.4 * bank, 1.99),
            12 | 13 => (sign * 30. * sweep, 0.21 * lift, 0.35 * bank, 1.93),
            _ => (16. + turn, 0.34 * lift, 0.33 * bank, 1.68),
        };
        Presentation {
            frame,
            pitch,
            roll,
            scale: size * (0.96 - 0.06 * (0.82 * a).cos()),
        }
    }

    pub(crate) fn hd_subject(&self, ahead: f32) -> Option<(Placed<'_>, Presentation, f32)> {
        if self.pause < NUM_STATIC_UPDATES {
            return None;
        }
        let seq = &self.seqs[self.cur];
        // Independent of the persistent sprite clock. Help can stay on
        // one subject indefinitely. Alternate approaches on repeat visits.
        let beats = (self.pause - NUM_STATIC_UPDATES) as f32 + ahead;
        let frame = self.presentation(beats);
        let art = &seq.frames[self.cur_frame as usize % seq.frames.len()];
        let picture = Placed::at(art, Look::Plain, 1.0, BADGUY_X as f64, BADGUY_Y as f64);
        let seen = 1.0 - self.cur_fade as f32 / (NUM_FADES - 1) as f32;
        Some((picture, frame, seen))
    }

    /// `DrawBadGuyScreen`, less what [`Self::turning`] gives the window.
    pub(crate) fn draw(&self, screen: &mut Frame, fades: &FadeBlits) {
        if self.turning(1.0).is_some() {
            return;
        }
        let seq = &self.seqs[self.cur];
        let index = (self.cur_frame as u32 % seq.num_frames) as usize;
        let art = &seq.frames[index];
        let blit = fades.blit(self.cur_fade);
        screen.blit(
            art,
            &art.bounds(),
            BADGUY_X - art.hot_x,
            BADGUY_Y - art.hot_y,
            blit.to_mode(),
        );

        if self.pause < NUM_STATIC_UPDATES {
            let st = &self.statics[(self.pause % 3) as usize];
            screen.blit(st, &st.bounds(), 225, 118, BlitMode::Transparent0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_keeps_animating_after_the_menu_switch_time() {
        let mut monitor = Showcase::new();
        let (mut rand, mut events) = (Rand::new(), Events::new());
        for subject in 0..monitor.seqs.len() {
            monitor.switch_to(subject);
            assert!(monitor.hd_subject(0.).is_none());
            for _ in 0..SWITCH_PAUSE * 3 {
                let end = monitor.hd_subject(1.);
                let end = end.map(|(_, p, _)| [p.frame, p.pitch, p.roll, p.scale]);
                monitor.update(&mut rand, &mut events, false);
                if let Some(end) = end {
                    let (_, p, _) = monitor.hd_subject(0.).unwrap();
                    assert_eq!(end, [p.frame, p.pitch, p.roll, p.scale]);
                    if subject == TYPE_SPIKEBALL {
                        assert!((0.0..=60.).contains(&p.frame));
                    }
                }
            }
            assert_eq!(monitor.cur, subject);
            assert_ne!(
                monitor.hd_subject(0.).unwrap().1.frame,
                monitor.hd_subject(1.).unwrap().1.frame
            );
        }
    }

    #[test]
    fn what_turns_is_drawn_between_its_pictures() {
        let mut monitor = Showcase::new();
        let (mut rand, mut events) = (Rand::new(), Events::new());
        for subject in 0..monitor.seqs.len() {
            monitor.switch_to(subject);
            // Nothing of it before the static clears.
            assert!(monitor.turning(0.5).is_none());
            for _ in 0..NUM_STATIC_UPDATES + NUM_FADES as i32 + 2 {
                monitor.update(&mut rand, &mut events, false);
            }
            let turns = TYPES_TURNING.contains(&subject);
            assert_eq!(monitor.turning(0.5).is_some(), turns);
            if turns {
                assert_eq!(monitor.seqs[subject].frames.len(), 32);
                let (now, seen) = monitor.turning(0.25).expect("turning");
                assert_eq!((now.turn, seen), (2.8125, 1.0));
                assert_eq!(monitor.turning(1.0).expect("turning").0.turn, 0.0);
            }
        }
    }

    #[test]
    fn one_beat_ends_where_the_next_begins() {
        let mut monitor = Showcase::new();
        let (mut rand, mut events) = (Rand::new(), Events::new());
        monitor.switch_to(TYPES_TURNING[2]);
        for _ in 0..80 {
            monitor.update(&mut rand, &mut events, false);
            let end = monitor.turning(1.0).map(|(p, _)| p.art as *const Frame);
            monitor.update(&mut rand, &mut events, false);
            let begin = monitor.turning(0.0).map(|(p, _)| p.art as *const Frame);
            assert!(end.is_none() || end == begin);
        }
    }
}
