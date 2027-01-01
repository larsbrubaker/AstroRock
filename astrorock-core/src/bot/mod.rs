//! # The computer pilot — flies the ship in the demos
//!
//! It plays by the player's rules: it reads the field and answers with the
//! same six keys a person holds, once per 30 Hz beat, and like a person it can
//! let go of a turn key partway through one. Nothing about the
//! game bends for it, and its own small irregularities come from its own
//! random numbers, never the game's.
//!
//! It is meant to look like somebody playing, so it works in three layers:
//!
//! - [`Goals`]: what it is trying to do (attack that enemy, break this rock
//!   up, fetch that power-up, get clear), kept until it is done.
//! - Steering, here: several times a second (at once if something is about
//!   to hit) it tries a handful of flight plans, a heading and how long to
//!   burn, against where everything will be over the next second, and takes
//!   the one that serves the goal best without getting hit.
//! - [`Hands`]: carries that out the way fingers do. They hold a key for a
//!   whole turn, call close enough good enough, and tap out shots in bursts.
//!
//! It raises the shield only for a hit it can no longer fly out of.

mod goals;
mod hands;

use crate::collide::{BIG_COLLIDE_DAMAGE, LIT_COLLIDE_DAMAGE, MED_COLLIDE_DAMAGE};
use crate::fixed_trig;
use crate::game::{Game, WORLD_H, WORLD_W};
use crate::input::KeysHeld;
use crate::rand::Rand;
use crate::sprite::Sprite;
use crate::turning;
use goals::{Goal, Goals};
use hands::Hands;

/// Beats a plan looks ahead.
const HORIZON: usize = 32;
/// Rotation frames in a full turn; the ship turns one per beat.
const FRAMES: f32 = turning::FRAMES;
/// The ship's physics, from pship.rs.
const ACCELERATION: f32 = 1.2;
const FRICTION: f32 = 0.98;
/// Half the ship's width and height, give or take the way it points.
const SHIP_HALF: (f32, f32) = (20.0, 17.0);
/// A gap this small may already be a touch.
const BRUSH: f32 = 5.0;
/// The room it likes to leave around everything.
const CLEARANCE: f32 = 60.0;
/// How long the engine burns once the ship points along the plan.
const BURNS: [usize; 5] = [0, 4, 7, 12, 18];

const SHOT_SPEED: f32 = 9.0;
const SHOT_BEATS: usize = 30;
const BOMB_SPEED: f32 = 6.0;
const BOMB_BEATS: usize = 80;

/// Where it likes to be from what it is shooting at: an enemy, a rock.
const FIGHT_RANGE: f32 = 165.0;
const MINE_RANGE: f32 = 130.0;
/// It likes to keep moving: no slower than this, no faster than it can
/// still aim at, or than it can handle on the way somewhere.
const MIN_SPEED: f32 = 3.2;
const EASY_SPEED: f32 = 6.5;
const TRAVEL_SPEED: f32 = 11.0;
/// Near enough to have picked a power-up up.
const GRAB: f32 = 18.0;
/// From here on it is on the way, not there.
const FAR: f32 = 330.0;

/// Something that hurts, relative to the ship.
struct Threat {
    pos: (f32, f32),
    vel: (f32, f32),
    /// Half the size of the box around it, the ship's own included. The
    /// game's collisions test that box, corners and all, not the art.
    half: (f32, f32),
    damage: f32,
    /// Steers toward the ship: how fast, and how sharply (1 = always
    /// straight at it).
    chase: Option<(f32, f32)>,
    /// Only hurts at this beat: a spikeball's blast.
    at_beat: Option<usize>,
}

/// Something worth shooting, relative to the ship.
struct Target {
    pos: (f32, f32),
    vel: (f32, f32),
    radius: f32,
    hp: u32,
    enemy: bool,
    rock: bool,
    /// Shots bounce off it: a closed spikeball.
    closed: bool,
    /// Which one it is, the same from beat to beat.
    id: usize,
}

/// The kinds of target.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Rock,
    Enemy,
    ClosedEnemy,
    /// A bomber's bomb: worth a shot in passing, never a goal.
    Bomb,
}

struct Field {
    threats: Vec<Threat>,
    targets: Vec<Target>,
    goodies: Vec<Goody>,
}

/// A power-up adrift, relative to the ship.
struct Goody {
    pos: (f32, f32),
    vel: (f32, f32),
    id: usize,
}

/// What the goal asks of the steering.
enum Purpose {
    /// Get within range of something and point at it.
    Shoot { aim: Aim, range: f32 },
    /// Fly over something, by where it is and how it moves.
    Reach((f32, f32), (f32, f32)),
    /// Put distance between the ship and every enemy.
    Away,
    /// Nothing in particular.
    Drift,
}

#[derive(Clone, Copy)]
struct Plan {
    heading: f32,
    burn: usize,
}

/// How a plan turns out.
struct Outcome {
    cost: f32,
    /// The first beat something touches, or comes too close to call.
    first_hit: Option<usize>,
}

/// Beats between decisions when nothing is wrong, plus up to this many.
const DECIDE: u32 = 4;
const DECIDE_VARY: u32 = 4;
/// A hit this close makes it think again at once, though never sooner than
/// a person could after the last time.
const STARTLE: usize = 12;
const REACT: u32 = 4;
/// A new plan has to be this much better before it drops the one it has,
/// and a little more for each step it would have to turn from it.
const CHANGE_OF_MIND: f32 = 6.0;
const CHANGE_OF_COURSE: f32 = 0.7;

pub(crate) struct Bot {
    rand: Rand,
    plan: Plan,
    /// The plan is to face the target, wherever it goes.
    aiming: bool,
    /// Beats since the last decision, and until the next.
    thought: u32,
    decide: u32,
    goals: Goals,
    hands: Hands,
    /// Beats before it may throw another razor bomb.
    bomb_wait: u32,
}

impl Bot {
    pub fn new(seed: u32) -> Self {
        let mut rand = Rand::new();
        rand.seed(seed);
        Self {
            rand,
            plan: Plan {
                heading: 0.0,
                burn: 0,
            },
            aiming: false,
            thought: 0,
            // A moment to take in where it is.
            decide: 10,
            goals: Goals::default(),
            hands: Hands::default(),
            bomb_wait: 0,
        }
    }

    /// The keys to hold for the coming beat, and how much of it the turn key
    /// is down for: -1 (left all through it) to 1.
    pub fn think(&mut self, game: &Game) -> (KeysHeld, f32) {
        let ship = &game.ship.sprite;
        let field = Field::read(game);
        let frame = ship.cur_frame;
        self.goals.update(&field, game, &mut self.rand);
        let purpose = self.purpose(&field, ship);

        if let (true, Purpose::Shoot { aim, .. }) = (self.aiming, &purpose) {
            // Follow the target around, but not every last twitch of it.
            if turn_beats(self.plan.heading, aim.heading) >= 1.0 {
                self.plan.heading = aim.heading;
            }
        }
        let mut outcome = fly(&field, game, self.plan, &purpose);
        self.thought += 1;
        self.decide = self.decide.saturating_sub(1);
        let startled = outcome.first_hit.is_some_and(|beat| beat <= STARTLE);
        if self.decide == 0 || (startled && self.thought >= REACT) {
            outcome = self.decide(&field, game, &purpose, outcome);
        }

        let near = |heading: f32| {
            first_hit_along(&field, ship, heading, SHOT_SPEED, SHOT_BEATS)
                .is_some_and(|t| !t.closed)
        };
        // Close enough to try: a person fires a touch early and late.
        let lined_up = [-1.0, 0.0, 1.0].iter().any(|off| near(frame + off));

        self.bomb_wait = self.bomb_wait.saturating_sub(1);
        let bomb = game.ship.num_bombs > 0
            && self.bomb_wait == 0
            && first_hit_along(&field, ship, frame, BOMB_SPEED, BOMB_BEATS)
                .is_some_and(|t| t.enemy);
        if bomb {
            self.bomb_wait = 25;
        }

        let turn = self.hands.turn(frame, self.plan.heading, startled);
        let thrust = self.hands.thrust(
            &mut self.plan.burn,
            turn_beats(frame, self.plan.heading) <= 1.0,
        );
        let keys = KeysHeld {
            left: turn < 0.0,
            right: turn > 0.0,
            thrust,
            // It takes a beat to come up, so call for it a little early.
            shield: self
                .hands
                .shield(outcome.first_hit.is_some_and(|beat| beat <= 3)),
            fire: self
                .hands
                .fire(lined_up, game.ship.num_rapids > 0, &mut self.rand),
            bomb,
        };
        (keys, turn)
    }

    /// What it is up to, in a word.
    pub fn goal(&self) -> &'static str {
        self.goals.now.map_or("nothing", Goal::name)
    }

    /// What the goal means for the steering right now.
    fn purpose(&self, field: &Field, ship: &Sprite) -> Purpose {
        let shoot = |id: usize, range: f32| {
            goals::target(field, id).map(|t| Purpose::Shoot {
                aim: Aim {
                    heading: lead(t, ship),
                    pos: t.pos,
                    vel: t.vel,
                },
                range,
            })
        };
        match self.goals.now {
            Some(Goal::Attack(id)) => shoot(id, FIGHT_RANGE),
            Some(Goal::Mine(id)) => shoot(id, MINE_RANGE),
            Some(Goal::Collect(id)) => field
                .goodies
                .iter()
                .find(|g| g.id == id)
                .map(|g| Purpose::Reach(g.pos, g.vel)),
            Some(Goal::Escape) => Some(Purpose::Away),
            None => None,
        }
        .unwrap_or(Purpose::Drift)
    }

    /// Look the field over and settle on a plan. `now` is how the current
    /// one turns out.
    fn decide(&mut self, field: &Field, game: &Game, purpose: &Purpose, now: Outcome) -> Outcome {
        self.thought = 0;
        self.decide = DECIDE + self.rand.rand(DECIDE_VARY);
        let course = self.plan.heading;
        let mut best = now;
        let mut to_beat = best.cost - CHANGE_OF_MIND;
        let headings = (0..FRAMES as i32).step_by(2).map(|h| (h as f32, false));
        let target = match purpose {
            Purpose::Shoot { aim, .. } => Some((aim.heading, true)),
            Purpose::Reach(pos, vel) => Some((push_toward(*pos, *vel, &game.ship.sprite), false)),
            _ => None,
        };
        for (heading, aiming) in headings.chain(target) {
            let change = turn_beats(course, heading) * CHANGE_OF_COURSE;
            for burn in BURNS {
                let plan = Plan { heading, burn };
                let result = fly(field, game, plan, purpose);
                if result.cost + change < to_beat {
                    to_beat = result.cost + change;
                    best = result;
                    self.plan = plan;
                    self.aiming = aiming;
                }
            }
        }
        best
    }
}

/// Whether a ship appearing here would have a moment to look around.
pub(crate) fn spawn_is_fair(game: &Game) -> bool {
    let field = Field::read(game);
    let still = Plan {
        heading: 0.0,
        burn: 0,
    };
    fly(&field, game, still, &Purpose::Drift)
        .first_hit
        .is_none()
        && field.threats.iter().all(|t| gap(t.pos, t.half) > 70.0)
}

impl Field {
    fn read(game: &Game) -> Self {
        let ship = &game.ship.sprite;
        let rel = |s: &Sprite| {
            (
                nearest(s.x_pos - ship.x_pos, WORLD_W as f32),
                nearest(s.y_pos - ship.y_pos, WORLD_H as f32),
            )
        };
        let mut field = Field {
            threats: Vec::new(),
            targets: Vec::new(),
            goodies: Vec::new(),
        };
        // How a thing looks to the pilot: a threat, and a target if it can
        // be shot (`target` is what kind of target).
        let mut id = 0;
        let mut see = |s: &Sprite, damage: f32, chase: f32, target: Option<Kind>| {
            id += 1;
            if !s.visible {
                return;
            }
            let art = s.current_art();
            let size = (art.width + art.height) as f32 / 4.0;
            let vel = (s.x_delta, s.y_delta);
            field.threats.push(Threat {
                pos: rel(s),
                vel,
                half: (
                    art.width as f32 / 2.0 + SHIP_HALF.0,
                    art.height as f32 / 2.0 + SHIP_HALF.1,
                ),
                damage,
                chase: (chase > 0.0).then(|| (length(vel).max(2.0), chase)),
                at_beat: None,
            });
            if let Some(kind) = target {
                field.targets.push(Target {
                    pos: rel(s),
                    vel,
                    radius: size,
                    hp: s.hp,
                    enemy: matches!(kind, Kind::Enemy | Kind::ClosedEnemy),
                    rock: kind == Kind::Rock,
                    closed: kind == Kind::ClosedEnemy,
                    id,
                });
            }
        };

        for (pool, damage) in [
            (game.rocks.big(), BIG_COLLIDE_DAMAGE),
            (game.rocks.med(), MED_COLLIDE_DAMAGE),
            (game.rocks.lit(), LIT_COLLIDE_DAMAGE),
        ] {
            for s in pool {
                see(s, damage as f32, 0.0, Some(Kind::Rock));
            }
        }
        let enemy = Some(Kind::Enemy);
        for s in game.gloops.pool() {
            see(s, 50.0, 1.0, enemy);
        }
        for s in game.hks.pool() {
            see(s, 50.0, 0.5, enemy);
        }
        for s in game.fastdeaths.pool() {
            // They stay on the ship and hit again every beat.
            see(s, 100.0, 0.5, enemy);
        }
        for s in game.bombers.pool() {
            see(s, 100.0, 0.0, enemy);
        }
        for (i, s) in game.spikeballs.pool().iter().enumerate() {
            let kind = if game.spikeballs.is_open(i) {
                Kind::Enemy
            } else {
                Kind::ClosedEnemy
            };
            see(s, 50.0, 0.0, Some(kind));
        }
        for shots in &game.hks.shots {
            for s in shots.iter() {
                see(s, shots.damage as f32, 0.0, None);
            }
        }
        for bombs in &game.bombers.bombs {
            for s in bombs.iter() {
                see(s, bombs.damage as f32, 0.0, Some(Kind::Bomb));
            }
        }
        // Ten points a beat for as long as they touch.
        see(&game.speaker.sprite, 100.0, 0.0, None);

        for (i, s) in game.spikeballs.pool().iter().enumerate() {
            let blast = game.spikeballs.coming_blast(i);
            if let (true, Some((half, beats))) = (s.visible, blast) {
                field.threats.push(Threat {
                    pos: rel(s),
                    vel: (0.0, 0.0),
                    half: (half + SHIP_HALF.0, half + SHIP_HALF.1),
                    damage: game.spikeballs.bang_damage as f32,
                    chase: None,
                    // Past the horizon it still pushes the pilot away.
                    at_beat: Some((beats as usize).min(HORIZON)),
                });
            }
        }
        field.goodies = game
            .goodies
            .in_play()
            .map(|(id, s)| Goody {
                pos: rel(s),
                vel: (s.x_delta, s.y_delta),
                id,
            })
            .collect();
        // What could not reach the ship within the horizon can wait.
        let own = length((ship.x_delta, ship.y_delta)) + 12.0;
        field
            .threats
            .retain(|t| gap(t.pos, t.half) < (own + length(t.vel)) * HORIZON as f32);
        field
    }
}

/// The target it is working on: which way to point, and where it is.
struct Aim {
    heading: f32,
    pos: (f32, f32),
    vel: (f32, f32),
}

/// The heading whose shot meets the target. A shot carries the ship's own
/// speed, so everything here is measured from the moving ship.
fn lead(t: &Target, ship: &Sprite) -> f32 {
    let vel = (t.vel.0 - ship.x_delta, t.vel.1 - ship.y_delta);
    let frame = ship.cur_frame;
    let mut heading = heading_of(t.pos);
    for _ in 0..3 {
        let turn = turn_beats(frame, heading);
        let at = |beats: f32| (t.pos.0 + vel.0 * beats, t.pos.1 + vel.1 * beats);
        let flight = (length(at(turn)) / SHOT_SPEED).min(SHOT_BEATS as f32);
        heading = heading_of(at(turn + flight));
    }
    heading
}

/// Which way to burn to meet something drifting: what is missing between
/// the speed the ship has and the speed that would take it there.
fn push_toward(pos: (f32, f32), vel: (f32, f32), ship: &Sprite) -> f32 {
    let beats = (length(pos) / 7.0).clamp(8.0, HORIZON as f32);
    heading_of((
        pos.0 / beats + vel.0 - ship.x_delta,
        pos.1 / beats + vel.1 - ship.y_delta,
    ))
}

/// Fly one plan and see what it costs.
fn fly(field: &Field, game: &Game, plan: Plan, purpose: &Purpose) -> Outcome {
    let ship = &game.ship.sprite;
    let mut frame = ship.cur_frame;
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut vx, mut vy) = (ship.x_delta, ship.y_delta);
    let mut burn = plan.burn;
    let mut chasers: Vec<(f32, f32)> = field.threats.iter().map(|t| t.pos).collect();
    let mut hit = vec![false; field.threats.len()];
    let mut near = vec![0.0f32; field.threats.len()];
    // How near the plan comes to what it is reaching for, and when.
    let mut closest = (f32::MAX, 0);
    let mut hp = ship.hp as f32;
    let mut first_hit = None;
    let mut cost = 0.0;

    for beat in 1..=HORIZON {
        // The game's order: everything else moves, then collisions are
        // tested, and only then does the ship move.
        for (i, t) in field.threats.iter().enumerate() {
            let at = &mut chasers[i];
            let step = match t.chase {
                Some((speed, turn)) => {
                    let to = (x - at.0, y - at.1);
                    let d = length(to).max(1.0);
                    // Between where it is heading and straight at the ship.
                    (
                        t.vel.0 * (1.0 - turn) + to.0 / d * speed * turn,
                        t.vel.1 * (1.0 - turn) + to.1 / d * speed * turn,
                    )
                }
                None => t.vel,
            };
            at.0 += step.0;
            at.1 += step.1;
            if hit[i] || t.at_beat.is_some_and(|b| b != beat) {
                continue;
            }
            let gap = gap((at.0 - x, at.1 - y), t.half);
            if gap < BRUSH {
                hit[i] = true;
                first_hit.get_or_insert(beat);
                // Sooner is worse: a later hit can still be flown out of.
                let soon = 1.0 - beat as f32 / (HORIZON as f32 * 1.5);
                hp -= t.damage;
                cost += (t.damage * 4.0 + if hp <= 0.0 { 1200.0 } else { 0.0 }) * soon;
            } else if gap < CLEARANCE {
                near[i] = near[i].max((CLEARANCE - gap) * t.damage * 0.012);
            }
        }
        if burn > 0 && turn_beats(frame, plan.heading) <= 1.0 {
            let angle = turning::degrees(frame);
            vx += fixed_trig::sin_d(angle) * ACCELERATION;
            vy -= fixed_trig::cos_d(angle) * ACCELERATION;
            burn -= 1;
        }
        vx *= FRICTION;
        vy *= FRICTION;
        x += vx;
        y += vy;
        frame = turning::wrap(frame + turn_toward(frame, plan.heading));

        if let Purpose::Reach(pos, vel) = purpose {
            let b = beat as f32;
            let off = length((pos.0 + vel.0 * b - x, pos.1 + vel.1 * b - y));
            if off < closest.0 && closest.0 > GRAB {
                closest = (off, beat);
            }
        }
    }

    cost += near.iter().sum::<f32>();
    // How far something will be from the ship when the plan has run.
    let left = |pos: (f32, f32), vel: (f32, f32)| {
        let b = HORIZON as f32;
        length((
            nearest(pos.0 + vel.0 * b - x, WORLD_W as f32),
            nearest(pos.1 + vel.1 * b - y, WORLD_H as f32),
        ))
    };
    let mut top_speed = EASY_SPEED;
    match purpose {
        Purpose::Shoot { aim, range } => {
            let distance = left(aim.pos, aim.vel);
            if length(aim.pos) > FAR {
                top_speed = TRAVEL_SPEED;
            }
            cost += if distance > *range {
                (distance - range) * 0.25
            } else {
                (range - distance) * 0.15
            };
            // Pointing at it only matters from where a shot would reach.
            if length(aim.pos) < SHOT_SPEED * SHOT_BEATS as f32 {
                cost += turn_beats(plan.heading, aim.heading) * 3.5;
            }
        }
        Purpose::Reach(pos, vel) => {
            if length(*pos) > FAR / 2.0 {
                top_speed = TRAVEL_SPEED;
            }
            // Sooner is better, or it would always be about to get there. A
            // plan that misses is worth where it ends up, or drifting off
            // would cost no more than turning back.
            cost += closest.1 as f32 * 0.8;
            if closest.0 > GRAB {
                cost += 10.0 + closest.0 * 0.3 + left(*pos, *vel) * 0.35;
            }
        }
        Purpose::Away => {
            top_speed = TRAVEL_SPEED;
            for t in field.targets.iter().filter(|t| t.enemy) {
                cost += (450.0 - left(t.pos, t.vel)).max(0.0) * 0.15;
            }
        }
        Purpose::Drift => {}
    }
    let speed = length((vx, vy));
    cost += (speed - top_speed).max(0.0) * 6.0 + (MIN_SPEED - speed).max(0.0) * 9.0;
    Outcome { cost, first_hit }
}

/// What a shot leaving now at this heading would hit first.
fn first_hit_along<'a>(
    field: &'a Field,
    ship: &Sprite,
    heading: f32,
    speed: f32,
    beats: usize,
) -> Option<&'a Target> {
    let angle = turning::degrees(heading);
    let dir = (fixed_trig::sin_d(angle), -fixed_trig::cos_d(angle));
    let vel = (dir.0 * speed + ship.x_delta, dir.1 * speed + ship.y_delta);
    let start = (dir.0 * speed * 1.3, dir.1 * speed * 1.3);
    (0..beats).find_map(|beat| {
        let b = beat as f32;
        let shot = (start.0 + vel.0 * b, start.1 + vel.1 * b);
        field.targets.iter().find(|t| {
            let at = (t.pos.0 + t.vel.0 * b, t.pos.1 + t.vel.1 * b);
            length((at.0 - shot.0, at.1 - shot.1)) < t.radius
        })
    })
}

/// The space left between the ship and a box `half` in size (the ship's
/// own included) whose middle is at `at`; negative when they overlap.
fn gap(at: (f32, f32), half: (f32, f32)) -> f32 {
    let (x, y) = (at.0.abs() - half.0, at.1.abs() - half.1);
    if x < 0.0 || y < 0.0 {
        x.max(y)
    } else {
        length((x, y))
    }
}

fn length(v: (f32, f32)) -> f32 {
    (v.0 * v.0 + v.1 * v.1).sqrt()
}

/// The short way around a world `size` across.
fn nearest(delta: f32, size: f32) -> f32 {
    let d = delta.rem_euclid(size);
    if d > size / 2.0 {
        d - size
    } else {
        d
    }
}

/// The heading (turning.rs) that points along `v`: 0 = up, clockwise.
fn heading_of(v: (f32, f32)) -> f32 {
    let turns = libm::atan2f(v.0, -v.1) / std::f32::consts::TAU;
    turning::wrap(turns * FRAMES)
}

/// One beat's turn from one heading toward another, -1 to 1: all of the way
/// there if that is less.
fn turn_toward(from: f32, to: f32) -> f32 {
    nearest(to - from, FRAMES).clamp(-1.0, 1.0)
}

/// The beats it takes to turn from one heading to another.
fn turn_beats(from: f32, to: f32) -> f32 {
    nearest(to - from, FRAMES).abs()
}

#[cfg(test)]
mod tests;
