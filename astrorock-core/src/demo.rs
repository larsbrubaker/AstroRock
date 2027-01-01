//! # Demos — the computer pilot plays, and the 1996 recordings
//!
//! The Demo button plays one of the 31 original demos again: the same
//! start level, but a fresh world, flown live by the computer pilot
//! (bot/). No two are alike. A demo plays for half a minute,
//! then fades to black and the start screen fades in. A lost ship is
//! replaced, as in a real game; losing all of them ends it early, and so
//! does running out of things to shoot.
//!
//! The recordings themselves (`assets/demos/*.dat`) no longer play in the
//! game. They were made in June 1996, before the physics were rewritten,
//! and even the shipped game could not follow them: the ship died within
//! seconds. They stay as test input (tests/demo_replay.rs), pinning the
//! whole simulation beat by beat on every platform. The format is
//! `SaveADemo`'s: `u32 NumDemoUpdates, u32 DemoStartLevel`, then one
//! `KeyFlags` byte per 30 Hz beat, with no recorded checksums.
//!
//! Playback ports `InitDemo` + the `STATE_PLAYINGDEMO` path of
//! `CheckControls`: inputs only refresh while the ship is visible
//! (stale flags otherwise), and no state transitions run — demos
//! never end a level; the death gate never spawns.

use crate::bot::{self, Bot};
use crate::game::{entropy_seed, Game, Screen, NUM_START_SHIPS};
use crate::input::KeysHeld;
use crate::pship::PlayerShip;

/// `FLAG*` — the recorded input bits.
pub const FLAG_TURN_LEFT: u8 = 1;
pub const FLAG_TURN_RIGHT: u8 = 2;
pub const FLAG_THRUST: u8 = 4;
pub const FLAG_SHIELD: u8 = 8;
pub const FLAG_FIRE: u8 = 16;
pub const FLAG_BOMBS: u8 = 32;
// FLAGSPAWN (64) and FLAGQUIT (128) are net-message bits — never in
// demo recordings.

/// `#define DEMORANDSEED 12`
const DEMO_RAND_SEED: u32 = 12;
/// `eFastDeath` (spawnfx.hpp) — the only kind that warps in solo.
pub(crate) const E_FAST_DEATH: u32 = 6;

/// A parsed `demo/*.dat`.
pub struct Demo {
    pub start_level: u32,
    pub key_flags: Vec<u8>,
}

impl Demo {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 8 {
            return Err(format!("demo too short: {} bytes", bytes.len()));
        }
        let count = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let start_level = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let rest = &bytes[8..];
        if rest.len() != count {
            return Err(format!(
                "demo body is {} bytes but the header says {count} updates",
                rest.len()
            ));
        }
        Ok(Self {
            start_level,
            key_flags: rest.to_vec(),
        })
    }
}

/// The level each of the 31 original demos starts on, in file order.
pub const DEMO_LEVELS: [u32; 31] = [
    15, 26, 30, 6, 6, 12, 18, 22, 26, 8, 12, 20, 35, 34, 33, 44, 27, 19, 34, 36, 37, 11, 44, 50,
    24, 23, 42, 33, 32, 31, 0,
];

/// How long a demo runs in 30 Hz beats, its fade to black included.
const DEMO_BEATS: u32 = 900;
/// The fade to black, and the start screen's fade in after it.
const FADE_OUT_BEATS: u32 = 36;
const FADE_IN_BEATS: u32 = 18;
/// How long the wreck gets before the next ship arrives. It waits longer
/// if something is in the way, but not forever.
const RESPAWN_BEATS: u32 = 40;
const RESPAWN_PATIENCE: u32 = 150;
/// How long the world stays up once the last ship is lost, or there is
/// nothing left to shoot.
const LAST_LOOK_BEATS: u32 = 45;
/// Worlds to look through for one that does not open with a rock on top
/// of the ship.
const SPAWN_TRIES: u32 = 40;

/// A demo in progress.
pub(crate) struct DemoRun {
    pilot: Bot,
    /// Beats left to play, the fade included.
    left: u32,
    /// Beats since the ship was lost.
    lost: u32,
}

/// The recorded byte -> held keys (`SetInputs` from `KeyFlags`).
pub fn keys_from_flags(flags: u8) -> KeysHeld {
    KeysHeld {
        left: flags & FLAG_TURN_LEFT != 0,
        right: flags & FLAG_TURN_RIGHT != 0,
        thrust: flags & FLAG_THRUST != 0,
        shield: flags & FLAG_SHIELD != 0,
        fire: flags & FLAG_FIRE != 0,
        bomb: flags & FLAG_BOMBS != 0,
    }
}

impl Game {
    /// `InitDemo`: reseed NetRand with 12 (+12 warm-up `NetRand(10)`
    /// draws), reset the players (`InitPlayers` leaves
    /// `LocalPlayerIsDead = 1`), `ResetAll`, and `AddPlayer` — which,
    /// being dead, runs the full `NewShip`.
    pub fn init_demo(&mut self, start_level: u32) {
        self.init_demo_world(start_level, DEMO_RAND_SEED);
    }

    fn init_demo_world(&mut self, start_level: u32, seed: u32) {
        self.net_rand.seed(seed);
        for _ in 0..DEMO_RAND_SEED {
            self.net_rand.rand(10);
        }
        self.level = start_level as usize;
        // `InitPlayers`.
        self.ship = PlayerShip::new();
        self.ship.reset(NUM_START_SHIPS);
        self.local_player_dead = true;
        self.need_add_player = false;
        self.reset_level();
        self.respawn();
        self.keys = KeysHeld::default();
    }

    /// `StartDemoButton`: a LocalRand pick that never repeats the demo
    /// before it, in a world nobody has seen yet.
    pub(crate) fn play_demo(&mut self) {
        let count = DEMO_LEVELS.len() as u32;
        let mut pick = self.local_rand.rand(count) as usize;
        while pick == self.last_demo {
            pick = self.local_rand.rand(count) as usize;
        }
        self.last_demo = pick;
        self.start_demo(DEMO_LEVELS[pick], entropy_seed());
    }

    /// Start a demo on `level`. The same seed plays out the same way.
    pub fn start_demo(&mut self, level: u32, seed: u32) {
        for attempt in 0..SPAWN_TRIES {
            self.init_demo_world(level, seed.wrapping_add(attempt.wrapping_mul(7919)));
            if bot::spawn_is_fair(self) {
                break;
            }
        }
        self.demo_run = Some(DemoRun {
            pilot: Bot::new(seed),
            left: DEMO_BEATS,
            lost: 0,
        });
        self.state = Screen::Demo;
    }

    /// One beat of the running demo. Returns false when it is over.
    pub fn demo_run_beat(&mut self) -> bool {
        let Some(mut run) = self.demo_run.take() else {
            return false;
        };
        run.left -= 1;
        let mut finished = false;
        let mut turn = 0.0;
        if self.ship.sprite.visible {
            run.lost = 0;
            finished = self.enemies_alive() == 0 && self.rocks_alive() == 0;
            (self.keys, turn) = run.pilot.think(self);
        } else {
            self.keys = KeysHeld::default();
            run.lost += 1;
            if self.ship.num_ships == 0 {
                finished = true;
            } else if run.lost > RESPAWN_PATIENCE
                || (run.lost > RESPAWN_BEATS && bot::spawn_is_fair(self))
            {
                self.respawn();
            }
        }
        if finished {
            run.left = run.left.min(LAST_LOOK_BEATS + FADE_OUT_BEATS);
        }
        self.sim_beat(Self::clip(), turn);
        let over = run.left == 0;
        self.demo_run = Some(run);
        !over
    }

    /// How bright to show the screen, 0 to 1: a demo fades to black at its
    /// end, and the start screen fades in after it.
    pub fn brightness(&self) -> f32 {
        match &self.demo_run {
            Some(run) => (run.left as f32 / FADE_OUT_BEATS as f32).min(1.0),
            None => 1.0 - self.menu_fade as f32 / FADE_IN_BEATS as f32,
        }
    }

    /// The demo ran its course: the start screen fades in.
    pub(crate) fn demo_finished(&mut self) {
        self.end_demo();
        self.menu_fade = FADE_IN_BEATS;
        self.demo_was_shown();
    }

    /// `sim_beat` as the original ran it: a turn key that is down turns the
    /// ship one whole frame. The recordings count on it.
    pub(crate) fn whole_frame_beat(&mut self) {
        let turn = self.keys.right as i32 - self.keys.left as i32;
        self.sim_beat(Self::clip(), turn as f32);
    }

    /// One `STATE_PLAYINGDEMO` beat of a recording: refresh the held keys from the
    /// recording only while the ship is visible (`CheckControls`
    /// keeps the stale flags otherwise), then run `AdvanceFrames`.
    /// No transitions: demos never end levels or gate respawns.
    pub fn demo_beat(&mut self, flags: u8) {
        if self.ship.sprite.visible {
            self.keys = keys_from_flags(flags);
        }
        self.whole_frame_beat();
        // Headless runs have no sink; don't let events pile up.
        if self.audio.is_none() {
            for _ in self.events.drain() {}
        }
    }

    /// `CheckPlayField` — the per-beat f32 checksum, truncated to a
    /// byte exactly like the C cast.
    pub fn check_play_field(&self) -> u8 {
        let mut sum = 0.0f32;
        sum += self.net_rand.sync() as f32;
        sum += self.level as f32;
        // GlobalNetSpawnRocks + GlobalNetSpawnBadGuys +
        // NetGetNumPlayers() are all 0 in single player (+0.0 exact).
        sum += self.spawnfx.check() as f32;
        sum += self.explosions.check();
        sum += self.speaker.sprite.check(false);
        sum += self.goodies.check();
        sum += self.rocks.check();
        sum += self.gloops.check();
        sum += self.spikeballs.check();
        sum += self.hks.check();
        sum += self.bombers.check();
        sum += self.fastdeaths.check();
        sum += self.check_players();
        (sum as i32) as u8
    }

    /// `PlayersCheck`: `PlayerList.Check()` counts only VISIBLE
    /// sprites (the seven ghost slots and a waiting-to-spawn ship add
    /// exactly 0.0); then per slot the six power-up counters while
    /// visible, and the three shot pools + bombs always (all zero for
    /// ghosts).
    fn check_players(&self) -> f32 {
        let mut sum = 0.0f32;
        if self.ship.sprite.visible {
            sum += self.ship.sprite.check(false);
        }
        if self.ship.sprite.visible {
            sum += self.ship.num_power_shots as f32;
            sum += self.ship.num_super_shots as f32;
            sum += self.ship.num_bombs as f32;
            sum += self.ship.num_spreads as f32;
            sum += self.ship.num_rapids as f32;
            sum += self.ship.num_shields as f32;
        }
        sum += self.ship.shots[crate::pship::NORMAL_SHOTS].check();
        sum += self.ship.shots[crate::pship::POWER_SHOTS].check();
        sum += self.ship.shots[crate::pship::SUPER_SHOTS].check();
        sum += self.ship.bombs.check();
        sum
    }

    /// Playback probes for the harness.
    pub fn ship_visible(&self) -> bool {
        self.ship.sprite.visible
    }
    /// The turn (-1, 0, 1), thrust and fire keys held on the last beat.
    pub fn keys_held(&self) -> (i32, bool, bool) {
        let turn = self.keys.right as i32 - self.keys.left as i32;
        (turn, self.keys.thrust, self.keys.fire)
    }
    /// What the demo's pilot is up to, in a word.
    pub fn pilot_goal(&self) -> &'static str {
        self.demo_run.as_ref().map_or("nothing", |r| r.pilot.goal())
    }
    pub fn enemies_left(&self) -> u32 {
        self.enemies_alive()
    }
    pub fn score(&self) -> u32 {
        self.ship.score
    }
    pub fn rand_sync(&self) -> u32 {
        self.net_rand.sync()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rejects_bad_sizes() {
        assert!(Demo::parse(&[0u8; 4]).is_err());
        // Header says 4 updates, body has 3.
        let mut bytes = vec![4, 0, 0, 0, 0, 0, 0, 0];
        bytes.extend_from_slice(&[0, 0, 0]);
        assert!(Demo::parse(&bytes).is_err());
        bytes.push(0);
        let demo = Demo::parse(&bytes).expect("valid");
        assert_eq!(demo.key_flags.len(), 4);
        assert_eq!(demo.start_level, 0);
    }

    #[test]
    fn flags_map_to_keys() {
        let keys = keys_from_flags(FLAG_TURN_LEFT | FLAG_FIRE | FLAG_THRUST);
        assert!(keys.left && keys.fire && keys.thrust);
        assert!(!keys.right && !keys.shield && !keys.bomb);
    }

    #[test]
    fn init_demo_is_reproducible() {
        let mut a = Game::new(None);
        let mut b = Game::new(None);
        a.init_demo(3);
        b.init_demo(3);
        assert_eq!(a.check_play_field(), b.check_play_field());
        assert_eq!(a.rand_sync(), b.rand_sync());
        assert!(a.ship_visible(), "AddPlayer spawns the demo pilot");

        // And a few beats of identical inputs stay identical.
        for flags in [0u8, FLAG_THRUST, FLAG_THRUST | FLAG_FIRE, 0, FLAG_TURN_LEFT] {
            a.demo_beat(flags);
            b.demo_beat(flags);
        }
        assert_eq!(a.check_play_field(), b.check_play_field());
    }

    /// Advance the game one beat.
    fn beat(game: &mut Game, now: &mut u64) {
        *now += 34;
        game.advance(*now);
    }

    #[test]
    fn a_demo_plays_half_a_minute_then_fades_to_the_menu() {
        let mut game = Game::new(None);
        game.start_demo(12, 3);
        let mut beats = 0;
        let mut last = 1.0;
        while game.demo_run_beat() {
            beats += 1;
            let brightness = game.brightness();
            assert!(brightness <= last, "the fade went back up");
            last = brightness;
            if beats < DEMO_BEATS - FADE_OUT_BEATS {
                assert_eq!(brightness, 1.0);
            }
        }
        assert!((890..=900).contains(&beats), "ran {beats} beats");
        assert!(last < 0.05, "still {last} bright at the end");

        // The start screen comes up out of the black.
        game.demo_finished();
        assert!(game.state == Screen::Menu);
        assert_eq!(game.brightness(), 0.0);
        let mut now = 0;
        for _ in 0..FADE_IN_BEATS * 2 {
            beat(&mut game, &mut now);
        }
        assert_eq!(game.brightness(), 1.0);
    }

    #[test]
    fn stopping_a_demo_goes_straight_to_a_bright_menu() {
        let mut game = Game::new(None);
        game.start_demo(12, 3);
        for _ in 0..DEMO_BEATS - 10 {
            game.demo_run_beat();
        }
        assert!(game.brightness() < 1.0);
        game.on_mouse_down(10, 10);
        assert!(game.state == Screen::Menu);
        assert_eq!(game.brightness(), 1.0);
    }

    #[test]
    fn a_lost_ship_is_replaced_until_there_are_none() {
        let mut game = Game::new(None);
        game.start_demo(12, 3);
        let lose = |game: &mut Game| {
            game.ship.sprite.visible = false;
            game.ship.remove_ship();
            game.local_player_dead = true;
        };
        while game.ship.num_ships > 1 {
            lose(&mut game);
            for _ in 0..=RESPAWN_PATIENCE {
                assert!(game.demo_run_beat());
            }
            assert!(game.ship_visible(), "no new ship");
        }
        lose(&mut game);
        let mut beats = 0;
        while game.demo_run_beat() {
            beats += 1;
            assert!(!game.ship_visible());
        }
        assert!(beats <= LAST_LOOK_BEATS + FADE_OUT_BEATS);
    }
}
