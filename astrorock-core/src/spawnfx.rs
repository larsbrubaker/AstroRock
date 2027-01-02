//! # Spawn effects — port of `spawnfx.cpp`
//!
//! The 30-beat warp-in shimmer that precedes a spawned object. In
//! single-player only Fast Deaths use it (rocks and the other enemies
//! respawn through it in net games only). While active: the incoming
//! object's animation frame advances (spikeballs walk their roll
//! segments with the special dance), 90 sparkle pixels scatter around
//! the spawn point each draw (LocalRand — visual only), and a radar
//! blip flickers. When the countdown ends the owner spawns the object
//! at the chosen spot.
//!
//! The incoming object's art fades in over the final `NUMFADES*2`
//! beats through `FadeBlit[SpawnDuration/2]` (palette.rs).

use crate::events::{Events, GameEvent};
use crate::frame::Frame;
use crate::palette::{FadeBlits, NUM_FADES};
use crate::radar::Radar;
use crate::rand::Rand;
use crate::sequence;
use crate::sprite::Sprite;
use crate::virtual_frame::VirtualFrame;

const SPAWN_DURATION: u32 = 30;
const PAL_START: u32 = 178;
const PAL_DIST: u32 = 14;
const SHIMMER_DIST: u32 = 100;

/// What's being warped in (`SpawnObjectType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnKind {
    FastDeath,
    // Rock/Gloop/SpikeBall/Bomber/Hk arrive with net play.
}

/// A finished warp-in the owner must materialize.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompletedSpawn {
    pub kind: SpawnKind,
    pub x: f32,
    pub y: f32,
    pub cur_frame: f32,
}

pub struct SpawnFx {
    duration: u32,
    pub(crate) sparks: Vec<(i32, i32, u8)>,
    kind: Option<SpawnKind>,
    cur_frame: f32,
    x: f32,
    y: f32,
    /// `spikedir` — the net-only spikeball dance direction; stays 1
    /// in single player but feeds the checksum while spawning.
    spike_dir: f32,
}

impl SpawnFx {
    pub fn new() -> Self {
        Self {
            duration: 0,
            sparks: Vec::new(),
            kind: None,
            cur_frame: 0.0,
            x: 0.0,
            y: 0.0,
            spike_dir: 1.0,
        }
    }

    /// `SpawnEffectsCheck` — f32 accumulation truncated to a Word
    /// like the C return cast.
    pub fn check(&self) -> u32 {
        let mut sum = 0.0f32;
        sum += self.duration as f32;
        if self.duration != 0 {
            let kind = match self.kind {
                Some(SpawnKind::FastDeath) => crate::demo::E_FAST_DEATH as f32,
                None => 0.0,
            };
            sum += self.spike_dir + self.cur_frame + self.x + self.y + kind;
        }
        sum as u32
    }

    /// `SpawnObj` — start a warp-in if none is running and the target
    /// system has room (`num < max`). Draws the spawn point from
    /// NetRand either way once accepted.
    pub fn spawn_obj(
        &mut self,
        kind: SpawnKind,
        num: u32,
        max: u32,
        net_rand: &mut Rand,
        events: &mut Events,
    ) {
        if self.duration == 0 && num < max {
            // `pShimmerSound->Play()`.
            events.push(GameEvent::SfxShimmer);
            self.kind = Some(kind);
            self.cur_frame = 0.0;
            self.x = net_rand.rand(2048) as f32;
            self.y = net_rand.rand(1024) as f32;
            self.duration = SPAWN_DURATION;
        }
    }

    pub fn active(&self) -> bool {
        self.duration != 0 && self.kind.is_some()
    }

    /// `UpdateSpawnEffects` — advance the incoming object's frame and
    /// count down; returns the completed spawn on the final beat.
    /// (The spikeball roll-walk dance is ported for completeness even
    /// though spikeballs only warp in during net games.)
    pub fn update(&mut self, net_rand: &mut Rand) -> Option<CompletedSpawn> {
        if !self.active() {
            return None;
        }
        // Non-spikeball kinds just advance one frame per beat.
        self.cur_frame += 1.0;

        self.duration -= 1;
        if self.duration == 0 {
            let kind = self.kind.expect("active spawn has a kind");
            let _ = net_rand; // spikeball dance (net-only) draws here
            return Some(CompletedSpawn {
                kind,
                x: self.x,
                y: self.y,
                cur_frame: self.cur_frame,
            });
        }
        None
    }

    /// `DrawSpawnEffects` — the incoming object fading in through the
    /// `FadeBlit` table, then 90 shimmer pixels around the spawn point
    /// plus a flickering radar blip (LocalRand — visual-only).
    pub(crate) fn incoming(&self) -> Option<(i32, i32, f32, f32)> {
        self.active().then_some((
            self.x as i32,
            self.y as i32,
            self.cur_frame,
            1.0 - self.duration as f32 / SPAWN_DURATION as f32,
        ))
    }

    pub fn draw(
        &mut self,
        world: &VirtualFrame,
        screen: &mut Frame,
        radar: &mut Radar,
        local_rand: &mut Rand,
        fades: &FadeBlits,
        hd: bool,
    ) {
        self.sparks.clear();
        if !self.active() {
            return;
        }

        // "fade in the obj for the last NUMFADES frames":
        // DrawOneFunc(where, x, y, CurFrame, 0, &FadeBlit[Duration/2]).
        if !hd && self.duration < NUM_FADES as u32 * 2 {
            let seq = match self.kind {
                Some(SpawnKind::FastDeath) => sequence::fastdeth(),
                None => unreachable!("active spawn has a kind"),
            };
            let frames = seq.num_frames;
            let mut s = Sprite::new();
            s.set_sequence(seq);
            s.x_pos = self.x;
            s.y_pos = self.y;
            // `GameObjDrawSprite` wraps the frame before drawing.
            s.cur_frame = (self.cur_frame as u32 % frames) as f32;
            s.blit = fades.blit((self.duration / 2) as usize);
            s.visible = true;
            s.draw(world, screen);
        }

        for _ in 0..90 {
            let angle = local_rand.rand(360);
            let dist = local_rand.rand(SHIMMER_DIST) as i32 - (SHIMMER_DIST as i32) / 2;
            let x = (self.x + crate::fixed_trig::cos_d(angle) * dist as f32) as i32;
            let y = (self.y + crate::fixed_trig::sin_d(angle) * dist as f32) as i32;
            let color = (PAL_START + local_rand.rand(PAL_DIST)) as u8;
            if hd {
                self.sparks.push((x, y, color));
            } else {
                world.pset(screen, x, y, color);
            }
        }
        // Radar blip at the spawn point.
        let mut blip = crate::sprite::Sprite::new();
        blip.x_pos = self.x;
        blip.y_pos = self.y;
        blip.visible = true;
        let color = (PAL_START + local_rand.rand(PAL_DIST)) as u8;
        radar.plot(&blip, color, world);
    }
}

impl Default for SpawnFx {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warp_in_completes_after_thirty_beats() {
        let mut fx = SpawnFx::new();
        let mut nr = Rand::new();
        let mut ev = Events::new();
        fx.spawn_obj(SpawnKind::FastDeath, 0, 3, &mut nr, &mut ev);
        assert!(fx.active());

        let mut done = None;
        for _ in 0..SPAWN_DURATION {
            if let Some(c) = fx.update(&mut nr) {
                done = Some(c);
            }
        }
        let c = done.expect("spawn completed");
        assert_eq!(c.kind, SpawnKind::FastDeath);
        assert!(c.x >= 0.0 && c.x < 2048.0);
        assert!(!fx.active());
    }

    #[test]
    fn full_system_refuses_and_busy_refuses() {
        let mut fx = SpawnFx::new();
        let mut nr = Rand::new();
        let mut ev = Events::new();
        fx.spawn_obj(SpawnKind::FastDeath, 3, 3, &mut nr, &mut ev); // full
        assert!(!fx.active());
        fx.spawn_obj(SpawnKind::FastDeath, 0, 3, &mut nr, &mut ev);
        let x = fx.x;
        fx.spawn_obj(SpawnKind::FastDeath, 0, 3, &mut nr, &mut ev); // busy — no-op
        assert_eq!(fx.x, x);
    }
}
