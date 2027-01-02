//! The flying saucer, played by a gloop. A big one is
//! worth 200 and shoots anywhere; a small one is worth 1,000 and aims,
//! better as the score climbs. It crosses the screen once, changing height
//! as it goes, and leaves on the far side if nobody shoots it down.

use super::{nearest, screen_rect, Shot, Traditional, SHOT_LIFE};
use crate::events::{Events, GameEvent};
use crate::fixed_trig;
use crate::game::{SCREEN_H, SCREEN_W};
use crate::shots::ShotTier;
use crate::sprite::Sprite;

/// Beats between saucers in the first wave, and the least it gets to.
const FIRST_WAIT: u32 = 600;
const LEAST_WAIT: u32 = 180;
/// Small saucers join at this score, and from the second only they come.
const SMALL_FROM: u32 = 10_000;
const ONLY_SMALL_FROM: u32 = 40_000;

const BIG_SPEED: f32 = 2.4;
const SMALL_SPEED: f32 = 3.2;
const FIRE_EVERY: u32 = 30;
/// How large the gloop's art is shown. In 1979 the big saucer was 40 by 24
/// and the small one half that, with a ship 24 long. A gloop is round: at
/// this it is a little longer than the ship.
pub(super) const BIG_SCALE: f64 = 0.7;
pub(super) const SMALL_SCALE: f64 = BIG_SCALE / 2.0;
const MAX_SAUCER_SHOTS: usize = 2;
const SAUCER_SHOT_SPEED: f32 = 9.0;

pub(crate) struct Saucer {
    pub sprite: Sprite,
    pub(super) small: bool,
    /// How far it still has to fly before it is across.
    left_to_go: f32,
    reload: u32,
}

impl Saucer {
    /// At the edge, with the whole screen to cross.
    pub(super) fn crossing(sprite: Sprite, small: bool) -> Self {
        Self {
            sprite,
            small,
            left_to_go: SCREEN_W as f32,
            reload: FIRE_EVERY,
        }
    }

    pub fn score(&self) -> u32 {
        if self.small {
            1000
        } else {
            200
        }
    }
}

impl Traditional {
    pub(super) fn next_saucer_wait(&mut self) -> u32 {
        let base = FIRST_WAIT.saturating_sub(self.wave as u32 * 60);
        base.max(LEAST_WAIT) + self.rand.rand(120)
    }

    pub(super) fn beat_saucer(&mut self, events: &mut Events) {
        let Some(saucer) = &mut self.saucer else {
            if self.rocks.is_empty() || self.over() {
                return;
            }
            if self.saucer_timer > 0 {
                self.saucer_timer -= 1;
            } else {
                self.launch_saucer(events);
            }
            return;
        };

        // A new height now and then: up, down or level.
        if self.rand.rand(40) == 0 {
            let climb = self.rand.rand(3) as f32 - 1.0;
            saucer.sprite.y_delta = climb * saucer.sprite.x_delta.abs() * 0.8;
        }
        saucer.left_to_go -= saucer.sprite.x_delta.abs();
        let _ = saucer.sprite.update(&screen_rect(), &mut self.rand);
        if saucer.left_to_go <= 0.0 {
            self.saucer = None;
            self.saucer_timer = self.next_saucer_wait();
            return;
        }
        if saucer.reload > 0 {
            saucer.reload -= 1;
        } else {
            saucer.reload = FIRE_EVERY;
            self.saucer_fire(events);
        }
    }

    fn launch_saucer(&mut self, events: &mut Events) {
        let small =
            self.score >= ONLY_SMALL_FROM || (self.score >= SMALL_FROM && self.rand.rand(2) == 0);
        let speed = if small { SMALL_SPEED } else { BIG_SPEED };
        let from_left = self.rand.rand(2) == 0;
        let mut sprite = Sprite::new();
        sprite.set_sequence(if small {
            self.art.small_saucer.clone()
        } else {
            self.art.big_saucer.clone()
        });
        sprite.x_pos = if from_left {
            0.0
        } else {
            SCREEN_W as f32 - 1.0
        };
        sprite.y_pos = (40 + self.rand.rand(SCREEN_H as u32 - 80)) as f32;
        sprite.x_delta = if from_left { speed } else { -speed };
        sprite.y_delta = 0.0;
        self.saucer = Some(Saucer::crossing(sprite, small));
        events.push(GameEvent::SfxShimmer);
    }

    fn saucer_fire(&mut self, events: &mut Events) {
        let Some(saucer) = &self.saucer else {
            return;
        };
        if self.saucer_shots.len() >= MAX_SAUCER_SHOTS {
            return;
        }
        let (x, y) = (saucer.sprite.x_pos, saucer.sprite.y_pos);
        let angle = if saucer.small && self.ship.visible {
            let dx = nearest(self.ship.x_pos as i32 - x as i32, SCREEN_W) as f64;
            let dy = nearest(self.ship.y_pos as i32 - y as i32, SCREEN_H) as f64;
            // Off by up to 25 degrees at first, down to 6.
            let off = 25u32.saturating_sub(self.score / 4000).max(6);
            let aim = libm::atan2(dx, -dy).to_degrees() as i32 + self.rand.rand_about0(off);
            aim.rem_euclid(360) as u32
        } else {
            self.rand.rand(360)
        };
        let mut sprite = Sprite::new();
        sprite.set_sequence(self.art.saucer_shot.clone());
        (sprite.x_pos, sprite.y_pos) = (x, y);
        sprite.x_delta = fixed_trig::sin_d(angle) * SAUCER_SHOT_SPEED;
        sprite.y_delta = -fixed_trig::cos_d(angle) * SAUCER_SHOT_SPEED;
        self.saucer_shots.push(Shot {
            sprite,
            heading: angle as f32 * 32.0 / 360.0,
            life: SHOT_LIFE,
        });
        events.push(GameEvent::SfxShotFire { tier: ShotTier::Hk });
    }

    pub(super) fn lose_saucer(&mut self, events: &mut Events) {
        if let Some(mut saucer) = self.saucer.take() {
            self.explosions
                .explo_sprite(&mut saucer.sprite, &self.world, events);
        }
        self.saucer_timer = self.next_saucer_wait();
    }
}
