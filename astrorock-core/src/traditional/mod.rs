//! # Traditional mode — the rules of the 1979 arcade game
//!
//! A modern addition, by request: AstroRock's art and sounds, played by
//! the arcade rules. The world is exactly one screen and the camera never
//! moves; the ship, the rocks and the shots all wrap at the edges.
//!
//! - One hit kills. Three ships, and another every 10,000 points.
//! - Four shots in the air at most. No armor, shields or goodies.
//! - Shoot every rock (20, 50 and 100 points) to finish a wave. The next
//!   one brings more: 4, 6, 8, 10, then 11 big rocks.
//! - A saucer crosses the screen now and then (saucer.rs).
//! - The shield key is hyperspace: gone for a second, then back somewhere
//!   random, and now and then the ship does not survive the trip.
//!
//! This is its own small simulation. It shares sprites, explosions and the
//! split rule with the 1997 game and none of its state, so nothing here
//! can change how that game plays. Its random numbers are its own too.

mod draw;
mod flow;
mod saucer;

use std::rc::Rc;

use crate::events::{Events, GameEvent};
use crate::explosion::Explosions;
use crate::fixed_trig;
use crate::frame::Frame;
use crate::game::{SCREEN_H, SCREEN_W};
use crate::pship::ShipInputs;
use crate::rand::Rand;
use crate::rect::Rect;
use crate::rocks::split_velocity;
use crate::sequence::{self, FrameSequence};
use crate::shots::ShotTier;
use crate::sprite::Sprite;
use crate::turning;
use crate::virtual_frame::VirtualFrame;

use saucer::Saucer;

const START_SHIPS: u32 = 3;
const MAX_SHIPS: u32 = 9;
const EXTRA_SHIP_SCORE: u32 = 10_000;
/// Big rocks per wave; later waves repeat the last entry.
const WAVE_ROCKS: [usize; 5] = [4, 6, 8, 10, 11];

/// Per 30 Hz beat: about 10 pixels at most, so the ship crosses the
/// screen in two seconds and coasts for a long time after the engine cuts.
const THRUST: f32 = 0.3;
const DRAG: f32 = 0.988;
const MAX_SPEED: f32 = 10.0;
/// Rotation frames (of 32) per beat: a full turn takes about 1.4 seconds.
const TURN_RATE: f32 = 0.75;

const MAX_SHOTS: usize = 4;
const SHOT_SPEED: f32 = 14.0;
/// Beats a shot flies: about three quarters of the screen's width.
const SHOT_LIFE: u32 = 33;

const ROCK_MAX_SPEED: f32 = 5.0;

/// Beats before the next wave drifts in, and before a lost ship returns.
const WAVE_PAUSE: u32 = 60;
const RESPAWN_PAUSE: u32 = 60;
/// A new ship waits until nothing will come this close to the center.
const CLEAR_RADIUS: f32 = 90.0;

const HYPERSPACE_BEATS: u32 = 30;
/// One trip in this many ends the ship.
const HYPERSPACE_RISK: u32 = 6;

/// GAME OVER leaves by itself after 20 seconds, and ignores the fire
/// button for the first one, which a dying player is still pressing.
const GAME_OVER_BEATS: u32 = 600;
const GAME_OVER_LOCK: u32 = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RockSize {
    Big,
    Medium,
    Small,
}

impl RockSize {
    fn score(self) -> u32 {
        match self {
            RockSize::Big => 20,
            RockSize::Medium => 50,
            RockSize::Small => 100,
        }
    }

    fn smaller(self) -> Option<Self> {
        match self {
            RockSize::Big => Some(RockSize::Medium),
            RockSize::Medium => Some(RockSize::Small),
            RockSize::Small => None,
        }
    }
}

pub(crate) struct Rock {
    pub sprite: Sprite,
    pub size: RockSize,
}

pub(crate) struct Shot {
    pub sprite: Sprite,
    heading: f32,
    life: u32,
}

/// What the ship is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShipState {
    Flying,
    /// Beats until it comes out of hyperspace.
    Hyperspace(u32),
    /// Beats before it may return, then it waits for a clear center.
    Waiting(u32),
    /// Beats since the last ship was lost.
    GameOver(u32),
}

struct Art {
    rocks: [Rc<FrameSequence>; 3],
    shot: Rc<FrameSequence>,
    saucer_shot: Rc<FrameSequence>,
    big_saucer: Rc<FrameSequence>,
    small_saucer: Rc<FrameSequence>,
}

pub(crate) struct Traditional {
    art: Art,
    world: VirtualFrame,
    rand: Rand,
    pub ship: Sprite,
    pub state: ShipState,
    pub ships: u32,
    pub score: u32,
    pub wave: usize,
    pub rocks: Vec<Rock>,
    pub shots: Vec<Shot>,
    pub saucer: Option<Saucer>,
    pub saucer_shots: Vec<Shot>,
    saucer_timer: u32,
    wave_pause: u32,
    explosions: Explosions,
    pub thrusting: bool,
    beats: u32,
    fire_held: bool,
    hyperspace_held: bool,
    drawing: draw::Drawing,
}

/// The whole screen: the clip every sprite wraps in.
fn screen_rect() -> Rect {
    Rect::new(0, 0, SCREEN_W, SCREEN_H)
}

impl Traditional {
    pub fn new(seed: u32) -> Self {
        let mut world = VirtualFrame::new(SCREEN_W, SCREEN_H);
        world.set_on_screen_rect(screen_rect());
        let mut rand = Rand::new();
        rand.seed(seed);

        let mut ship = Sprite::new();
        ship.set_sequence(sequence::ship().half_size());
        ship.heading = true;
        let art = Art {
            rocks: [
                sequence::ast_big(),
                sequence::ast_med(),
                sequence::ast_small(),
            ],
            shot: sequence::shot01().half_size(),
            saucer_shot: sequence::shothk().half_size(),
            big_saucer: sequence::gloop().shrunk(saucer::BIG_SCALE),
            small_saucer: sequence::gloop().shrunk(saucer::SMALL_SCALE),
        };
        let drawing = draw::Drawing::new(&mut rand);

        let mut game = Self {
            art,
            world,
            rand,
            ship,
            state: ShipState::Flying,
            ships: START_SHIPS,
            score: 0,
            wave: 0,
            rocks: Vec::new(),
            shots: Vec::new(),
            saucer: None,
            saucer_shots: Vec::new(),
            saucer_timer: 0,
            wave_pause: 0,
            explosions: Explosions::new(),
            thrusting: false,
            beats: 0,
            fire_held: true,
            hyperspace_held: true,
            drawing,
        };
        game.place_ship();
        game.start_wave();
        game
    }

    /// One 30 Hz beat. `heading` is the stick or tilt direction in
    /// rotation frames, when the player steers that way.
    pub fn beat(&mut self, inputs: ShipInputs, heading: Option<f32>, events: &mut Events) {
        self.beats = self.beats.wrapping_add(1);
        let clip = screen_rect();
        self.explosions.update(&clip, &mut self.rand);
        for rock in &mut self.rocks {
            let _ = rock.sprite.update(&clip, &mut self.rand);
        }
        for shots in [&mut self.shots, &mut self.saucer_shots] {
            for shot in shots.iter_mut() {
                shot.life = shot.life.saturating_sub(1);
                let _ = shot.sprite.update(&clip, &mut self.rand);
            }
            shots.retain(|s| s.life > 0);
        }
        self.beat_saucer(events);
        self.beat_ship(inputs, heading, events);
        self.collide(events);
        self.beat_wave();
    }

    /// Whether the run has ended, and the player may leave GAME OVER.
    pub fn over(&self) -> bool {
        matches!(self.state, ShipState::GameOver(_))
    }

    pub fn can_leave(&self, pressed: bool) -> bool {
        match self.state {
            ShipState::GameOver(beats) => {
                beats >= GAME_OVER_BEATS || (pressed && beats >= GAME_OVER_LOCK)
            }
            _ => false,
        }
    }

    // --- The ship -------------------------------------------------------

    fn place_ship(&mut self) {
        self.ship.x_pos = SCREEN_W as f32 / 2.0;
        self.ship.y_pos = SCREEN_H as f32 / 2.0;
        self.ship.x_delta = 0.0;
        self.ship.y_delta = 0.0;
        self.ship.moved = (0.0, 0.0);
        self.ship.cur_frame = 0.0;
        self.ship.frame_advance = 0.0;
        self.ship.visible = true;
        self.state = ShipState::Flying;
    }

    fn beat_ship(&mut self, inputs: ShipInputs, heading: Option<f32>, events: &mut Events) {
        let fire = inputs.fire && !self.fire_held;
        let hyperspace = inputs.shield && !self.hyperspace_held;
        self.fire_held = inputs.fire;
        self.hyperspace_held = inputs.shield;
        self.thrusting = false;

        match self.state {
            ShipState::Flying => {
                self.fly(inputs, heading);
                if fire {
                    self.fire(events);
                }
                if hyperspace {
                    self.ship.visible = false;
                    self.state = ShipState::Hyperspace(HYPERSPACE_BEATS);
                    events.push(GameEvent::SfxShimmer);
                }
            }
            ShipState::Hyperspace(0) => {
                self.ship.x_pos = (40 + self.rand.rand(SCREEN_W as u32 - 80)) as f32;
                self.ship.y_pos = (40 + self.rand.rand(SCREEN_H as u32 - 80)) as f32;
                self.ship.x_delta = 0.0;
                self.ship.y_delta = 0.0;
                self.ship.moved = (0.0, 0.0);
                self.ship.visible = true;
                self.state = ShipState::Flying;
                if self.rand.rand(HYPERSPACE_RISK) == 0 {
                    self.lose_ship(events);
                }
            }
            ShipState::Hyperspace(beats) => self.state = ShipState::Hyperspace(beats - 1),
            ShipState::Waiting(0) => {
                if self.center_is_clear() {
                    self.place_ship();
                }
            }
            ShipState::Waiting(beats) => self.state = ShipState::Waiting(beats - 1),
            ShipState::GameOver(beats) => self.state = ShipState::GameOver(beats + 1),
        }
    }

    fn fly(&mut self, inputs: ShipInputs, heading: Option<f32>) {
        let ship = &mut self.ship;
        ship.frame_advance = inputs.turn * TURN_RATE;
        if let Some(heading) = heading {
            ship.cur_frame = turning::wrap(heading);
        }
        if inputs.thrust {
            let (x, y) = facing(ship);
            ship.x_delta += x * THRUST;
            ship.y_delta += y * THRUST;
            self.thrusting = true;
        }
        ship.x_delta *= DRAG;
        ship.y_delta *= DRAG;
        let speed = (ship.x_delta * ship.x_delta + ship.y_delta * ship.y_delta).sqrt();
        if speed > MAX_SPEED {
            ship.x_delta *= MAX_SPEED / speed;
            ship.y_delta *= MAX_SPEED / speed;
        }
        let _ = ship.update(&screen_rect(), &mut self.rand);
        ship.cur_frame = turning::wrap(ship.cur_frame);
    }

    fn fire(&mut self, events: &mut Events) {
        if self.shots.len() >= MAX_SHOTS {
            return;
        }
        let (x, y) = facing(&self.ship);
        let mut sprite = Sprite::new();
        sprite.set_sequence(self.art.shot.clone());
        sprite.x_pos = self.ship.x_pos + x * SHOT_SPEED;
        sprite.y_pos = self.ship.y_pos + y * SHOT_SPEED;
        // It came out of the ship, and hits what is right in front of it.
        sprite.moved = (x * SHOT_SPEED, y * SHOT_SPEED);
        // Half the ship's own speed carries over, as in the arcade.
        sprite.x_delta = x * SHOT_SPEED + self.ship.x_delta * 0.5;
        sprite.y_delta = y * SHOT_SPEED + self.ship.y_delta * 0.5;
        self.shots.push(Shot {
            sprite,
            heading: self.ship.cur_frame,
            life: SHOT_LIFE,
        });
        events.push(GameEvent::SfxShotFire {
            tier: ShotTier::Normal,
        });
    }

    fn lose_ship(&mut self, events: &mut Events) {
        self.explosions
            .explo_sprite(&mut self.ship, &self.world, events);
        events.push(GameEvent::VoiceDead);
        self.thrusting = false;
        self.ships -= 1;
        self.state = if self.ships == 0 {
            ShipState::GameOver(0)
        } else {
            ShipState::Waiting(RESPAWN_PAUSE)
        };
    }

    /// Whether a ship could sit at the center for the next second.
    fn center_is_clear(&self) -> bool {
        if self.saucer.is_some() || !self.saucer_shots.is_empty() {
            return false;
        }
        let (cx, cy) = (SCREEN_W as f32 / 2.0, SCREEN_H as f32 / 2.0);
        self.rocks.iter().all(|rock| {
            (0..30).step_by(5).all(|beat| {
                let x = rock.sprite.x_pos + rock.sprite.x_delta * beat as f32 - cx;
                let y = rock.sprite.y_pos + rock.sprite.y_delta * beat as f32 - cy;
                x * x + y * y > CLEAR_RADIUS * CLEAR_RADIUS
            })
        })
    }

    fn add_score(&mut self, points: u32) {
        let before = self.score / EXTRA_SHIP_SCORE;
        self.score += points;
        if self.score / EXTRA_SHIP_SCORE > before && self.ships < MAX_SHIPS {
            self.ships += 1;
        }
    }

    // --- Rocks ----------------------------------------------------------

    fn start_wave(&mut self) {
        let count = WAVE_ROCKS[self.wave.min(WAVE_ROCKS.len() - 1)];
        self.wave += 1;
        for _ in 0..count {
            // Along the edges, so a wave never starts on top of the ship.
            let (x, y) = if self.rand.rand(2) == 0 {
                (0.0, self.rand.rand(SCREEN_H as u32) as f32)
            } else {
                (self.rand.rand(SCREEN_W as u32) as f32, 0.0)
            };
            let angle = self.rand.rand(360);
            let speed = 1.0 + self.rand.rand(150) as f32 / 100.0;
            let velocity = (
                fixed_trig::sin_d(angle) * speed,
                -fixed_trig::cos_d(angle) * speed,
            );
            self.add_rock(RockSize::Big, (x, y), velocity);
        }
        self.saucer_timer = self.next_saucer_wait();
    }

    fn add_rock(&mut self, size: RockSize, at: (f32, f32), velocity: (f32, f32)) {
        let mut sprite = Sprite::new();
        sprite.set_sequence(self.art.rocks[size as usize].clone());
        let frames = sprite.sequence().expect("seq").num_frames;
        sprite.cur_frame = self.rand.rand(frames) as f32;
        sprite.frame_advance = if self.rand.rand(2) != 0 { -0.5 } else { 0.5 };
        (sprite.x_pos, sprite.y_pos) = at;
        (sprite.x_delta, sprite.y_delta) = velocity;
        self.rocks.push(Rock { sprite, size });
    }

    /// Blow up a rock into two smaller ones; returns what it is worth.
    fn break_rock(&mut self, index: usize, events: &mut Events) -> u32 {
        let mut rock = self.rocks.swap_remove(index);
        let at = (rock.sprite.x_pos, rock.sprite.y_pos);
        let parent = (rock.sprite.x_delta, rock.sprite.y_delta);
        self.explosions
            .explo_rock(&mut rock.sprite, &self.world, events);
        if let Some(size) = rock.size.smaller() {
            for _ in 0..2 {
                let push = (
                    self.rand.rand_about0(250) as f32 / 100.0,
                    self.rand.rand_about0(250) as f32 / 100.0,
                );
                self.add_rock(size, at, split_velocity(parent, push, ROCK_MAX_SPEED));
            }
        }
        rock.size.score()
    }

    fn beat_wave(&mut self) {
        if !self.rocks.is_empty() || self.saucer.is_some() || self.over() {
            self.wave_pause = WAVE_PAUSE;
        } else if self.wave_pause > 0 {
            self.wave_pause -= 1;
        } else {
            self.start_wave();
        }
    }

    // --- Collisions -----------------------------------------------------

    fn collide(&mut self, events: &mut Events) {
        // Shots against rocks: the player's score, the saucer's do not. A
        // shot of the player's that met the saucer first is left for it.
        for from_player in [true, false] {
            let mut s = 0;
            while s < self.shots_of(from_player).len() {
                let shot = &self.shots_of(from_player)[s].sprite;
                let first = self
                    .rocks
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| Some((met(&r.sprite, shot)?, i)))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let saucer = self
                    .saucer
                    .as_ref()
                    .filter(|_| from_player)
                    .and_then(|saucer| met(&saucer.sprite, shot));
                let hit = first.filter(|(when, _)| saucer.is_none_or(|s| *when < s));
                let Some((_, rock)) = hit else {
                    s += 1;
                    continue;
                };
                let points = self.break_rock(rock, events);
                if from_player {
                    self.shots.remove(s);
                    self.add_score(points);
                } else {
                    self.saucer_shots.remove(s);
                }
            }
        }

        // The saucer: the player's shots, then any rock in its way.
        if let Some(saucer) = &self.saucer {
            let points = saucer.score();
            let shot = self
                .shots
                .iter()
                .position(|s| met(&saucer.sprite, &s.sprite).is_some());
            let rock = self
                .rocks
                .iter()
                .position(|r| touching(&r.sprite, &saucer.sprite));
            if let Some(shot) = shot {
                self.shots.remove(shot);
                self.lose_saucer(events);
                self.add_score(points);
            } else if let Some(rock) = rock {
                self.lose_saucer(events);
                self.break_rock(rock, events);
            }
        }

        // The ship: anything at all.
        if !self.ship.visible {
            return;
        }
        if let Some(rock) = self
            .rocks
            .iter()
            .position(|r| touching(&r.sprite, &self.ship))
        {
            let points = self.break_rock(rock, events);
            self.add_score(points);
            self.lose_ship(events);
        } else if let Some(shot) = self
            .saucer_shots
            .iter()
            .position(|s| met(&self.ship, &s.sprite).is_some())
        {
            self.saucer_shots.remove(shot);
            self.lose_ship(events);
        } else if let Some(saucer) = &self.saucer {
            if touching(&saucer.sprite, &self.ship) {
                let points = saucer.score();
                self.lose_saucer(events);
                self.add_score(points);
                self.lose_ship(events);
            }
        }
    }

    fn shots_of(&self, player: bool) -> &[Shot] {
        if player {
            &self.shots
        } else {
            &self.saucer_shots
        }
    }
}

/// Unit vector of a sprite's facing.
fn facing(sprite: &Sprite) -> (f32, f32) {
    let angle = turning::degrees(sprite.cur_frame);
    (fixed_trig::sin_d(angle), -fixed_trig::cos_d(angle))
}

/// `delta` folded to the nearest way around a world `size` wide.
fn nearest(delta: i32, size: i32) -> i32 {
    let d = delta.rem_euclid(size);
    if d > size / 2 {
        d - size
    } else {
        d
    }
}

/// Whether two sprites share a solid pixel, across the edges too. One hit
/// kills here, so this checks both sprites' pixels; the 1997 test
/// (`Sprite::collide_sprite`) treats one of them as a solid box.
fn touching(a: &Sprite, b: &Sprite) -> bool {
    touching_at(a, b, (0, 0))
}

/// When in the last beat a shot first touched a sprite, 0 (its start) to 1.
/// A shot goes further in a beat than the small saucer is wide, so where
/// both have got to does not tell.
fn met(a: &Sprite, shot: &Sprite) -> Option<f32> {
    let steps = a.way_of(shot).count().max(2) - 1;
    let step = a.way_of(shot).position(|at| touching_at(a, shot, at))?;
    Some(step as f32 / steps as f32)
}

/// [`touching`], with `b` moved by `(dx, dy)`.
fn touching_at(a: &Sprite, b: &Sprite, (dx, dy): (i32, i32)) -> bool {
    let (art_a, art_b) = (a.current_art(), b.current_art());
    // Where b's top left lands inside a's frame.
    let left = nearest(b.x_pos as i32 + dx - a.x_pos as i32, SCREEN_W) - art_b.hot_x + art_a.hot_x;
    let top = nearest(b.y_pos as i32 + dy - a.y_pos as i32, SCREEN_H) - art_b.hot_y + art_a.hot_y;
    let solid = |f: &Frame, x: i32, y: i32| f.get(x, y) != 0;
    (top.max(0)..(top + art_b.height).min(art_a.height)).any(|y| {
        (left.max(0)..(left + art_b.width).min(art_a.width))
            .any(|x| solid(art_a, x, y) && solid(art_b, x - left, y - top))
    })
}

#[cfg(test)]
mod tests;
