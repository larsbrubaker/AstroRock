//! How well the computer pilot plays: runs every demo level from many
//! worlds, on all cores, and prints how long it lasts and what it gets
//! done. Use it when changing `bot.rs`.
//!
//! ```text
//! cargo run --release -p astrorock-core --example pilot_report -- [worlds]
//! ```

use astrorock_core::demo::DEMO_LEVELS;
use astrorock_core::game::Game;

struct Run {
    seconds: f32,
    score: u32,
    lost: bool,
    cleared: bool,
}

fn play(level: u32, seed: u32) -> Run {
    let mut game = Game::new(None);
    game.start_demo(level, seed);
    let mut beats = 0;
    while game.demo_run_beat() {
        beats += 1;
    }
    Run {
        seconds: beats as f32 / 30.0,
        score: game.score(),
        lost: !game.ship_visible(),
        cleared: game.enemies_left() == 0,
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
        let percent = |f: fn(&Run) -> bool| runs.iter().filter(|r| f(r)).count() * 100 / n;
        println!(
            "{name:>9}  {:5.1} {:5.1} {:5.1}  lost {:3}%  cleared {:3}%  score {:5}",
            seconds[n / 10],
            seconds[n / 2],
            seconds[n * 9 / 10],
            percent(|r| r.lost),
            percent(|r| r.cleared),
            runs.iter().map(|r| r.score as usize).sum::<usize>() / n,
        );
    };
    println!("           seconds: 10th, median, 90th percentile");
    for &level in &levels {
        let runs = done.iter().filter(|(l, _)| *l == level).map(|(_, r)| r);
        line(format!("level {level}"), runs.collect());
    }
    line("all".into(), done.iter().map(|(_, r)| r).collect());
}
