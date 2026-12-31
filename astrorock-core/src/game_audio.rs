//! # The game's audio pump
//!
//! Once a frame: the queued events become sounds, and the loops, the
//! spikeball whine and the music follow the game's state.

use crate::audio::{self, LoopKind};
use crate::game::{Game, Screen};

impl Game {
    /// Drain the beat's events into the platform sink.
    pub(crate) fn pump_audio(&mut self) {
        // Turn the frame's events into sound; drain regardless so the
        // queue can't grow unbounded when running silent or muted.
        if let Some(sink) = self.audio.as_deref_mut() {
            if self.sfx_on {
                audio::dispatch(
                    &mut self.events,
                    sink,
                    &mut self.local_rand,
                    &mut self.voice,
                );
                // A line that came due this frame's beats plays now.
                if let Some(sfx) = self.due_voice.take() {
                    sink.play_voice(sfx);
                }
            } else {
                for _ in self.events.drain() {}
                self.due_voice = None;
            }
            // The Config Sound sliders scale the built-in headroom.
            sink.set_volumes(self.menu.master_volume, self.menu.music_volume);
            let playing = matches!(self.state, Screen::Playing | Screen::Demo | Screen::Lesson);
            let alive = playing && self.ship.sprite.visible;
            let thrusting = match (&self.traditional, self.state) {
                (Some(run), Screen::Traditional) => run.thrusting,
                _ => alive && self.ship.thrusting,
            };
            sink.set_loop(LoopKind::Thrust, self.sfx_on && thrusting);
            sink.set_loop(
                LoopKind::Shield,
                self.sfx_on && alive && self.ship.shield_on,
            );
            // The spikeball charge whines, one per ball, pitch rising
            // with the simulated `SetFrequency` ramp.
            for i in 0..crate::spikeballs::MAX_SPIKEBALLS {
                let rate = if self.sfx_on && playing {
                    self.spikeballs.charge_rate(i)
                } else {
                    None
                };
                sink.set_charge(i, rate);
            }
            // The original starts the music stream at init and restarts
            // it from the main loop forever — attract mode included.
            sink.set_music(self.music_on);
            // The record grab is instant; the recovery spins back up.
            let target = if self.music_slow {
                audio::MUSIC_SLOW_RATE
            } else {
                1.0
            };
            if target < self.music_rate {
                self.music_rate = target;
            } else if self.music_rate < target {
                self.music_rate = (self.music_rate + audio::MUSIC_RAMP_STEP).min(target);
            }
            sink.set_music_rate(self.music_rate);
        } else {
            for _ in self.events.drain() {}
        }
    }
}
