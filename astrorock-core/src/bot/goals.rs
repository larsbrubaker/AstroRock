//! What the pilot is trying to do, and for how long.
//!
//! A person playing is always up to something: going after that enemy,
//! breaking up this rock for what might be in it, fetching the power-up
//! that fell out, getting clear of a crowd. The pilot picks one of those
//! and stays with it until it is done, it has clearly failed, or something
//! better turns up that a player would also drop everything for. Its
//! steering (mod.rs) then only ever asks what serves the goal.

use super::{length, nearest, turn_beats, Field, Target};
use crate::game::{Game, WORLD_H, WORLD_W};
use crate::rand::Rand;

/// The goal, and which target or power-up it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Finish off this enemy.
    Attack(usize),
    /// Break this rock up, and then its pieces, for the power-ups inside.
    Mine(usize),
    /// Pick this power-up up.
    Collect(usize),
    /// Too many of them too close: get clear.
    Escape,
}

impl Goal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Attack(_) => "attack",
            Self::Mine(_) => "mine",
            Self::Collect(_) => "collect",
            Self::Escape => "escape",
        }
    }

    /// Beats before it admits this is not working out.
    fn patience(self) -> u32 {
        match self {
            Self::Attack(_) => 330,
            Self::Mine(_) => 300,
            Self::Collect(_) => 150,
            Self::Escape => 75,
        }
    }
}

/// How far a power-up is still worth a trip, and worth dropping what it is
/// doing for.
const FETCH: f32 = 520.0;
const DISTRACT: f32 = 260.0;
/// How fast one can drift and still be worth chasing.
const CATCHABLE: f32 = 7.0;
/// Pieces this close to where a rock broke are part of the same job.
const PIECES: f32 = 200.0;
/// Enemies this close count as a crowd, and this far away as shaken off.
const CROWD: f32 = 190.0;
const CLEAR: f32 = 330.0;
/// Beats after getting clear before it will run again.
const NERVE: u32 = 150;
/// Beats it stays away from what it gave up on.
const LEAVE_ALONE: u32 = 240;

#[derive(Default)]
pub struct Goals {
    pub now: Option<Goal>,
    /// Beats spent on this goal.
    age: u32,
    /// Where in the world its subject was last seen.
    spot: (f32, f32),
    /// Beats until it may run away again.
    nerve: u32,
    /// The fight or the rock it left for a detour, to go back to after.
    unfinished: Option<Goal>,
    /// What it gave up on, and for how many beats it leaves that alone.
    gave_up: Option<Goal>,
    leave_alone: u32,
}

impl Goals {
    /// Keep the goal, or settle on the next one.
    pub fn update(&mut self, field: &Field, game: &Game, rand: &mut Rand) {
        self.age += 1;
        self.nerve = self.nerve.saturating_sub(1);

        self.leave_alone = self.leave_alone.saturating_sub(1);
        if self.leave_alone == 0 {
            self.gave_up = None;
        }

        if self.now != Some(Goal::Escape) && self.nerve == 0 && in_trouble(field, game) {
            self.take(Goal::Escape, field, game);
        }
        let next = self.now.and_then(|goal| {
            if self.age > goal.patience() {
                self.gave_up = Some(goal);
                self.leave_alone = LEAVE_ALONE;
                return None;
            }
            self.carry_on(goal, field, game)
        });
        match next {
            Some(goal) if Some(goal) == self.now => self.look(goal, field, game),
            Some(goal) => self.take(goal, field, game),
            None => {
                if self.now == Some(Goal::Escape) {
                    self.nerve = NERVE;
                }
                self.now = None;
                if let Some(goal) = self.next(field, game, rand) {
                    self.take(goal, field, game);
                }
            }
        }
    }

    /// Something new to do: anything lying around first, then back to what
    /// it was in the middle of, then whatever looks best.
    fn next(&mut self, field: &Field, game: &Game, rand: &mut Rand) -> Option<Goal> {
        if let Some(goal) = self.loot(field, FETCH) {
            return Some(goal);
        }
        if let Some(goal @ (Goal::Attack(id) | Goal::Mine(id))) = self.unfinished.take() {
            if target(field, id).is_some_and(|t| length(t.pos) < FETCH) {
                return Some(goal);
            }
        }
        choose(field, game, self.gave_up, rand)
    }

    /// The nearest power-up within reach, unless it just gave up on it.
    fn loot(&self, field: &Field, within: f32) -> Option<Goal> {
        field
            .goodies
            .iter()
            .filter(|g| length(g.pos) < within && self.gave_up != Some(Goal::Collect(g.id)))
            // No use running after one that is flying off.
            .filter(|g| length(g.vel) < CATCHABLE || length(g.pos) < within / 3.0)
            .min_by(|a, b| length(a.pos).total_cmp(&length(b.pos)))
            .map(|g| Goal::Collect(g.id))
    }

    /// The same goal, or the one it leads straight on to; `None` when it is
    /// done.
    fn carry_on(&self, goal: Goal, field: &Field, game: &Game) -> Option<Goal> {
        // Not the moment it starts on something, though.
        let loot = || self.loot(field, DISTRACT).filter(|_| self.age > 12);
        match goal {
            Goal::Attack(id) => {
                target(field, id)?;
                loot().or(Some(goal))
            }
            Goal::Mine(id) => {
                if let Some(loot) = loot() {
                    return Some(loot);
                }
                // Still the same rock, not another that took its place?
                if target(field, id).is_some_and(|t| length(self.off_spot(t.pos, game)) < 60.0) {
                    return Some(goal);
                }
                // It broke: on to the nearest piece of it.
                field
                    .targets
                    .iter()
                    .filter(|t| t.rock && length(self.off_spot(t.pos, game)) < PIECES)
                    .min_by(|a, b| length(a.pos).total_cmp(&length(b.pos)))
                    .map(|t| Goal::Mine(t.id))
            }
            Goal::Collect(id) => field.goodies.iter().any(|g| g.id == id).then_some(goal),
            Goal::Escape => field
                .targets
                .iter()
                .any(|t| t.enemy && length(t.pos) < CLEAR)
                .then_some(goal),
        }
    }

    fn take(&mut self, goal: Goal, field: &Field, game: &Game) {
        // Working through the pieces of a rock is one job, not many.
        if !matches!((self.now, goal), (Some(Goal::Mine(_)), Goal::Mine(_))) {
            self.age = 0;
        }
        if let (Some(left @ (Goal::Attack(_) | Goal::Mine(_))), Goal::Collect(_) | Goal::Escape) =
            (self.now, goal)
        {
            self.unfinished = Some(left);
        }
        self.now = Some(goal);
        self.look(goal, field, game);
    }

    fn look(&mut self, goal: Goal, field: &Field, game: &Game) {
        if let Goal::Attack(id) | Goal::Mine(id) = goal {
            if let Some(t) = target(field, id) {
                let ship = &game.ship.sprite;
                self.spot = (ship.x_pos + t.pos.0, ship.y_pos + t.pos.1);
            }
        }
    }

    /// How far `pos` (from the ship) is from the spot.
    fn off_spot(&self, pos: (f32, f32), game: &Game) -> (f32, f32) {
        let ship = &game.ship.sprite;
        (
            nearest(ship.x_pos + pos.0 - self.spot.0, WORLD_W as f32),
            nearest(ship.y_pos + pos.1 - self.spot.1, WORLD_H as f32),
        )
    }
}

pub fn target(field: &Field, id: usize) -> Option<&Target> {
    field.targets.iter().find(|t| t.id == id)
}

/// Crowded, or hurt with something right there.
fn in_trouble(field: &Field, game: &Game) -> bool {
    let close = field
        .targets
        .iter()
        .filter(|t| t.enemy && !t.closed && length(t.pos) < CROWD)
        .count();
    let weak = game.ship.sprite.hp <= 50 && game.ship.num_shields < 12;
    close >= 3 || (weak && close >= 1)
}

/// What to do next, from what is around. A little luck in it keeps two
/// games from going the same way.
fn choose(field: &Field, game: &Game, gave_up: Option<Goal>, rand: &mut Rand) -> Option<Goal> {
    let ship = &game.ship;
    let frame = ship.sprite.cur_frame as i32;
    // Short of shields, health or a better gun: rocks are where they are.
    let mut need = 0.0;
    if ship.num_shields < 15 {
        need += 110.0;
    }
    if ship.sprite.hp <= 50 {
        need += 110.0;
    }
    if ship.num_power_shots + ship.num_super_shots + ship.num_rapids == 0 {
        need += 60.0;
    }
    let mood = rand.rand(160) as f32;

    let mut best: Option<(f32, Goal)> = None;
    for t in &field.targets {
        let turn = turn_beats(frame, super::heading_of(t.pos)) as f32;
        let mut trouble = length(t.pos) + turn * 6.0;
        let goal = if t.enemy {
            trouble += t.hp as f32 * 0.05;
            if t.closed {
                trouble += 250.0;
            }
            Goal::Attack(t.id)
        } else if t.rock {
            trouble += 170.0 - need - mood;
            Goal::Mine(t.id)
        } else {
            continue;
        };
        if gave_up == Some(goal) {
            trouble += 400.0;
        }
        if best.is_none_or(|(b, _)| trouble < b) {
            best = Some((trouble, goal));
        }
    }
    best.map(|(_, goal)| goal)
}
