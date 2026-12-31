//! # The computer pilot — flies the ship in the demos
//!
//! It plays by the player's rules: it reads the field and answers with the
//! same six keys a person holds, once per 30 Hz beat. Nothing about the
//! game bends for it, and its own small irregularities come from its own
//! random numbers, never the game's.
//!
//! It is meant to look like somebody playing, so deciding and pressing
//! keys are separate. A few times a second (at once if something is about
//! to hit) it tries a handful of flight plans, a heading and how long to
//! burn, against where everything will be over the next second, and settles
//! on the best. In between, its [`Hands`] carry that out the way fingers
//! do: they hold a key for a whole turn, call close enough good enough, and
//! tap out shots in bursts. It raises the shield only for a hit it can no
//! longer fly out of.

mod hands;

use crate::collide::{BIG_COLLIDE_DAMAGE, LIT_COLLIDE_DAMAGE, MED_COLLIDE_DAMAGE};
use crate::fixed_trig;
use crate::game::{Game, WORLD_H, WORLD_W};
use crate::input::KeysHeld;
use crate::rand::Rand;
use crate::sprite::Sprite;
use hands::Hands;

/// Beats a plan looks ahead.
const HORIZON: usize = 32;
/// Rotation frames in a full turn; the ship turns one per beat.
const FRAMES: i32 = 32;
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

/// Where it likes to fight from, and the speed it can still aim at.
const FIGHT_RANGE: f32 = 170.0;
const EASY_SPEED: f32 = 6.0;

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
    /// Shots bounce off it: a closed spikeball.
    closed: bool,
    /// Which one it is, the same from beat to beat.
    id: usize,
}

struct Field {
    threats: Vec<Threat>,
    targets: Vec<Target>,
    goodies: Vec<((f32, f32), (f32, f32))>,
}

#[derive(Clone, Copy)]
struct Plan {
    heading: i32,
    burn: usize,
}

/// How a plan turns out.
struct Outcome {
    cost: f32,
    /// The first beat something touches, or comes too close to call.
    first_hit: Option<usize>,
}

/// Beats between decisions when nothing is wrong, plus up to this many.
const DECIDE: u32 = 7;
const DECIDE_VARY: u32 = 7;
/// A hit this close makes it think again at once, though never sooner than
/// a person could after the last time.
const STARTLE: usize = 12;
const REACT: u32 = 4;
/// A new plan has to be this much better before it drops the one it has.
const CHANGE_OF_MIND: f32 = 14.0;

pub(crate) struct Bot {
    rand: Rand,
    plan: Plan,
    /// The plan is to face the target, wherever it goes.
    aiming: bool,
    /// Beats since the last decision, and until the next.
    thought: u32,
    decide: u32,
    /// The target it is working on.
    target: Option<usize>,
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
                heading: 0,
                burn: 0,
            },
            aiming: false,
            thought: 0,
            // A moment to take in where it is.
            decide: 10,
            target: None,
            hands: Hands::default(),
            bomb_wait: 0,
        }
    }

    /// The keys to hold for the coming beat.
    pub fn think(&mut self, game: &Game) -> KeysHeld {
        let ship = &game.ship.sprite;
        let field = Field::read(game);
        let frame = ship.cur_frame as i32;
        let aim = choose_target(&field, ship, self.target);
        self.target = aim.map(|a| a.id);

        if let (true, Some(aim)) = (self.aiming, aim) {
            // Follow the target around, but not every last twitch of it.
            if turn_beats(self.plan.heading, aim.heading) >= 2 {
                self.plan.heading = aim.heading;
            }
        }
        let mut outcome = fly(&field, game, self.plan, aim);
        self.thought += 1;
        self.decide = self.decide.saturating_sub(1);
        let startled = outcome.first_hit.is_some_and(|beat| beat <= STARTLE);
        if self.decide == 0 || (startled && self.thought >= REACT) {
            outcome = self.decide(&field, game, aim, outcome);
        }

        let near = |heading: i32| {
            first_hit_along(&field, ship, heading, SHOT_SPEED, SHOT_BEATS)
                .is_some_and(|t| !t.closed)
        };
        // Close enough to try: a person fires a touch early and late.
        let lined_up = (-1..=1).any(|off| near((frame + off).rem_euclid(FRAMES)));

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
            turn_beats(frame, self.plan.heading) <= 1,
        );
        KeysHeld {
            left: turn < 0,
            right: turn > 0,
            thrust,
            // It takes a beat to come up, so call for it a little early.
            shield: self
                .hands
                .shield(outcome.first_hit.is_some_and(|beat| beat <= 3)),
            fire: self
                .hands
                .fire(lined_up, game.ship.num_rapids > 0, &mut self.rand),
            bomb,
        }
    }

    /// Look the field over and settle on a plan. `now` is how the current
    /// one turns out.
    fn decide(&mut self, field: &Field, game: &Game, aim: Option<Aim>, now: Outcome) -> Outcome {
        self.thought = 0;
        self.decide = DECIDE + self.rand.rand(DECIDE_VARY);
        let mut best = now;
        let mut to_beat = best.cost - CHANGE_OF_MIND;
        let headings = (0..FRAMES).step_by(2).map(|h| (h, false));
        for (heading, aiming) in headings.chain(aim.map(|a| (a.heading, true))) {
            for burn in BURNS {
                let plan = Plan { heading, burn };
                let result = fly(field, game, plan, aim);
                if result.cost < to_beat {
                    to_beat = result.cost;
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
        heading: 0,
        burn: 0,
    };
    fly(&field, game, still, None).first_hit.is_none()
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
        // be shot (`target` is whether it is an enemy, and closed).
        let mut id = 0;
        let mut see = |s: &Sprite, damage: f32, chase: f32, target: Option<(bool, bool)>| {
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
            if let Some((enemy, closed)) = target {
                field.targets.push(Target {
                    pos: rel(s),
                    vel,
                    radius: size,
                    hp: s.hp,
                    enemy,
                    closed,
                    id,
                });
            }
        };

        let rock = Some((false, false));
        for (pool, damage) in [
            (game.rocks.big(), BIG_COLLIDE_DAMAGE),
            (game.rocks.med(), MED_COLLIDE_DAMAGE),
            (game.rocks.lit(), LIT_COLLIDE_DAMAGE),
        ] {
            for s in pool {
                see(s, damage as f32, 0.0, rock);
            }
        }
        let enemy = Some((true, false));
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
            see(s, 50.0, 0.0, Some((true, !game.spikeballs.is_open(i))));
        }
        for shots in &game.hks.shots {
            for s in shots.iter() {
                see(s, shots.damage as f32, 0.0, None);
            }
        }
        for bombs in &game.bombers.bombs {
            for s in bombs.iter() {
                see(s, bombs.damage as f32, 0.0, rock);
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
            .map(|s| (rel(s), (s.x_delta, s.y_delta)))
            .filter(|(pos, _)| length(*pos) < 350.0)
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
#[derive(Clone, Copy)]
struct Aim {
    heading: i32,
    pos: (f32, f32),
    vel: (f32, f32),
    id: usize,
}

/// The enemy that is least trouble to get to, or a rock when no enemy is
/// anywhere near a shot. It sticks with `current` unless another is clearly
/// better.
fn choose_target(field: &Field, ship: &Sprite, current: Option<usize>) -> Option<Aim> {
    let frame = ship.cur_frame as i32;
    let mut best: Option<(f32, Aim)> = None;
    for t in &field.targets {
        let heading = lead(t, ship);
        let turn = turn_beats(frame, heading) as f32;
        let mut trouble = length(t.pos) + turn * 8.0 + t.hp as f32 * 0.05;
        if current == Some(t.id) {
            trouble -= 70.0;
        }
        if t.closed {
            trouble += 250.0;
        }
        if !t.enemy {
            trouble += 200.0;
        }
        if best.is_none_or(|(b, _)| trouble < b) {
            best = Some((
                trouble,
                Aim {
                    heading,
                    pos: t.pos,
                    vel: t.vel,
                    id: t.id,
                },
            ));
        }
    }
    best.map(|(_, aim)| aim)
}

/// The heading whose shot meets the target. A shot carries the ship's own
/// speed, so everything here is measured from the moving ship.
fn lead(t: &Target, ship: &Sprite) -> i32 {
    let vel = (t.vel.0 - ship.x_delta, t.vel.1 - ship.y_delta);
    let frame = ship.cur_frame as i32;
    let mut heading = heading_of(t.pos);
    for _ in 0..3 {
        let turn = turn_beats(frame, heading) as f32;
        let at = |beats: f32| (t.pos.0 + vel.0 * beats, t.pos.1 + vel.1 * beats);
        let flight = (length(at(turn)) / SHOT_SPEED).min(SHOT_BEATS as f32);
        heading = heading_of(at(turn + flight));
    }
    heading
}

/// Fly one plan and see what it costs.
fn fly(field: &Field, game: &Game, plan: Plan, aim: Option<Aim>) -> Outcome {
    let ship = &game.ship.sprite;
    let mut frame = ship.cur_frame as i32;
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut vx, mut vy) = (ship.x_delta, ship.y_delta);
    let mut burn = plan.burn;
    let mut chasers: Vec<(f32, f32)> = field.threats.iter().map(|t| t.pos).collect();
    let mut hit = vec![false; field.threats.len()];
    let mut near = vec![0.0f32; field.threats.len()];
    let mut goody = f32::MAX;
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
        if burn > 0 && turn_beats(frame, plan.heading) <= 1 {
            let angle = (frame * 360 / FRAMES) as u32;
            vx += fixed_trig::sin_d(angle) * ACCELERATION;
            vy -= fixed_trig::cos_d(angle) * ACCELERATION;
            burn -= 1;
        }
        vx *= FRICTION;
        vy *= FRICTION;
        x += vx;
        y += vy;
        frame = (frame + turn_toward(frame, plan.heading)).rem_euclid(FRAMES);

        for (pos, vel) in &field.goodies {
            let b = beat as f32;
            goody = goody.min(length((pos.0 + vel.0 * b - x, pos.1 + vel.1 * b - y)));
        }
    }

    cost += near.iter().sum::<f32>();
    cost += (length((vx, vy)) - EASY_SPEED).max(0.0) * 6.0;
    if goody < f32::MAX {
        cost += (goody - 25.0).clamp(0.0, 250.0) * 0.25;
    }
    if let Some(aim) = aim {
        let b = HORIZON as f32;
        let to = (
            nearest(aim.pos.0 + aim.vel.0 * b - x, WORLD_W as f32),
            nearest(aim.pos.1 + aim.vel.1 * b - y, WORLD_H as f32),
        );
        let distance = length(to);
        cost += if distance > FIGHT_RANGE {
            (distance - FIGHT_RANGE) * 0.25
        } else {
            (FIGHT_RANGE - distance) * 0.15
        };
        // Pointing at it only matters from where a shot would reach.
        if length(aim.pos) < SHOT_SPEED * SHOT_BEATS as f32 {
            cost += turn_beats(plan.heading, aim.heading) as f32 * 4.0;
        }
    }
    Outcome { cost, first_hit }
}

/// What a shot leaving now at this heading would hit first.
fn first_hit_along<'a>(
    field: &'a Field,
    ship: &Sprite,
    heading: i32,
    speed: f32,
    beats: usize,
) -> Option<&'a Target> {
    let angle = (heading * 360 / FRAMES) as u32;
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

/// The rotation frame that points along `v` (0 = up, clockwise).
fn heading_of(v: (f32, f32)) -> i32 {
    let turns = libm::atan2f(v.0, -v.1) / std::f32::consts::TAU;
    (turns * FRAMES as f32).round() as i32 & (FRAMES - 1)
}

/// One beat's turn from one heading toward another: -1, 0 or 1.
fn turn_toward(from: i32, to: i32) -> i32 {
    match (to - from).rem_euclid(FRAMES) {
        0 => 0,
        right if right <= FRAMES / 2 => 1,
        _ => -1,
    }
}

fn turn_beats(from: i32, to: i32) -> i32 {
    let right = (to - from).rem_euclid(FRAMES);
    right.min(FRAMES - right)
}

#[cfg(test)]
mod tests;
