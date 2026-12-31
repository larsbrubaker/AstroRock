//! How well the computer pilot plays: runs every demo level from many
//! worlds, on all cores, and prints how long it lasts and what it gets
//! done. Use it when changing `bot/`.
//!
//! ```text
//! cargo run --release -p astrorock-core --example pilot_report -- [worlds]
//! ```

use astrorock_core::demo::DEMO_LEVELS;
use astrorock_core::game::Game;

struct Run {
    seconds: f32,
    score: u32,
    ships_lost: u32,
    cleared: bool,
    /// Presses of the turn, thrust and fire keys.
    turns: u32,
    thrusts: u32,
    shots: u32,
    /// Presses nobody would make: a turn or a burn let go within two beats.
    flickers: u32,
    /// How many things it set out to do, one after another.
    goals: u32,
}

fn play(level: u32, seed: u32) -> Run {
    let mut game = Game::new(None);
    game.start_demo(level, seed);
    let (mut beats, mut turns, mut thrusts, mut shots, mut flickers) = (0, 0, 0, 0, 0);
    let (mut ships_lost, mut alive) = (0, true);
    let (mut goals, mut goal) = (0, "");
    let mut last = (0, false, false);
    let (mut turn_held, mut thrust_held) = (0, 0);
    while game.demo_run_beat() {
        beats += 1;
        ships_lost += u32::from(alive && !game.ship_visible());
        alive = game.ship_visible();
        if game.pilot_goal() != goal {
            goal = game.pilot_goal();
            goals += 1;
        }
        let now = game.keys_held();
        if now.0 != last.0 {
            flickers += u32::from(last.0 != 0 && turn_held <= 1);
            turns += u32::from(now.0 != 0);
            turn_held = 0;
        }
        if now.1 != last.1 {
            flickers += u32::from(last.1 && thrust_held <= 1);
            thrusts += u32::from(now.1);
            thrust_held = 0;
        }
        shots += u32::from(now.2 && !last.2);
        turn_held += 1;
        thrust_held += 1;
        last = now;
    }
    Run {
        seconds: beats as f32 / 30.0,
        score: game.score(),
        ships_lost,
        cleared: game.enemies_left() == 0,
        turns,
        thrusts,
        shots,
        flickers,
        goals,
    }
}

fn main() {
    let worlds: u32 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(24);
    let mut levels = DEMO_LEVELS.to_vec();
    levels.sort();
    levels.dedup();

    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let jobs: Vec<(u32, u32)> = levels
        .iter()
        .flat_map(|&level| (0..worlds).map(move |w| (level, w * 104_729 + 1)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..cores.saturating_sub(2).max(1) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&(level, seed)) = jobs.get(i) else {
                    break;
                };
                let run = play(level, seed);
                done.lock().unwrap().push((level, run));
            });
        }
    });

    let done = done.into_inner().unwrap();
    let line = |name: String, runs: Vec<&Run>| {
        let n = runs.len();
        let mut seconds: Vec<f32> = runs.iter().map(|r| r.seconds).collect();
        seconds.sort_by(f32::total_cmp);
        let total = |f: fn(&Run) -> u32| runs.iter().map(|r| f(r)).sum::<u32>() as f32;
        let time: f32 = seconds.iter().sum();
        println!(
            "{name:>9}  {:5.1} {:5.1} {:5.1}  ships lost {:.2}  cleared {:3.0}%  score {:5.0}  \
             a second: {:.1} turns {:.1} burns {:.1} shots {:.2} flickers  {:.1}s a goal",
            seconds[n / 10],
            seconds[n / 2],
            seconds[n * 9 / 10],
            total(|r| r.ships_lost) / n as f32,
            total(|r| r.cleared as u32) * 100.0 / n as f32,
            total(|r| r.score) / n as f32,
            total(|r| r.turns) / time,
            total(|r| r.thrusts) / time,
            total(|r| r.shots) / time,
            total(|r| r.flickers) / time,
            time / total(|r| r.goals),
        );
    };
    println!("           seconds: 10th, median, 90th percentile");
    for &level in &levels {
        let runs = done.iter().filter(|(l, _)| *l == level).map(|(_, r)| r);
        line(format!("level {level}"), runs.collect());
    }
    line("all".into(), done.iter().map(|(_, r)| r).collect());
}
