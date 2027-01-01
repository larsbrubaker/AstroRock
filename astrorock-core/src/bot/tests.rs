use super::*;
use crate::demo::DEMO_LEVELS;

#[test]
fn turns_go_the_short_way_round_and_stop_on_the_heading() {
    assert_eq!(turn_toward(0.0, 5.0), 1.0);
    assert_eq!(turn_toward(0.0, 30.0), -1.0);
    assert_eq!(turn_toward(30.0, 2.0), 1.0);
    assert_eq!(turn_toward(7.5, 7.5), 0.0);
    assert_eq!(turn_toward(31.75, 0.25), 0.5);
    assert_eq!(turn_beats(30.0, 2.5), 4.5);
}

#[test]
fn a_turn_ends_on_the_heading_between_two_pictures() {
    for to in [5.3, 27.6, 2.0] {
        let (mut hands, mut at) = (Hands::default(), 0.0);
        for _ in 0..12 {
            at = turning::wrap(at + hands.turn(at, to, false));
        }
        assert!(turn_beats(at, to) < 1e-4, "{at} for {to}");
    }
}

#[test]
fn the_pilot_points_between_the_pictures() {
    let mut game = Game::new(None);
    game.start_demo(12, 2);
    let mut between = 0;
    while game.demo_run_beat() {
        between += u32::from(game.ship.sprite.cur_frame.fract() != 0.0);
    }
    assert!(between > 300, "{between} beats");
}

#[test]
fn headings_match_the_ship_art() {
    assert_eq!(heading_of((0.0, -1.0)), 0.0); // up
    assert_eq!(heading_of((1.0, 0.0)), 8.0); // right
    assert_eq!(heading_of((0.0, 1.0)), 16.0); // down
    assert_eq!(heading_of((-1.0, 0.0)), 24.0); // left
}

#[test]
fn the_gap_to_a_box_counts_its_corners() {
    let half = (30.0, 20.0);
    assert_eq!(gap((40.0, 0.0), half), 10.0);
    assert_eq!(gap((0.0, -50.0), half), 30.0);
    // Inside both ways: overlapping, by the shallower side.
    assert_eq!(gap((29.0, 10.0), half), -1.0);
    // Past a corner it is the straight line to that corner.
    assert_eq!(gap((33.0, 24.0), half), 5.0);
}

/// What a demo came to: its score, the times the ship was lost, and the
/// turn and thrust keys on every beat.
#[derive(Debug, PartialEq)]
struct Flown {
    score: u32,
    lost: u32,
    turns: Vec<i32>,
    burns: Vec<bool>,
}

fn fly_demo(level: u32, seed: u32) -> Flown {
    let mut game = Game::new(None);
    game.start_demo(level, seed);
    let mut flown = Flown {
        score: 0,
        lost: 0,
        turns: Vec::new(),
        burns: Vec::new(),
    };
    let mut alive = true;
    while game.demo_run_beat() {
        flown.lost += u32::from(alive && !game.ship_visible());
        alive = game.ship_visible();
        let (turn, thrust, _) = game.keys_held();
        flown.turns.push(turn);
        flown.burns.push(thrust);
        assert!(flown.turns.len() < 2000, "the demo never ended");
    }
    flown.score = game.score();
    flown
}

/// The lengths of the runs of beats a key was held down.
fn presses<T: Copy + PartialEq>(beats: &[T], up: T) -> Vec<usize> {
    beats
        .chunk_by(|a, b| a == b)
        .filter(|run| run[0] != up)
        .map(<[T]>::len)
        .collect()
}

#[test]
fn the_pilot_can_play_every_demo_level() {
    let runs: Vec<Flown> = DEMO_LEVELS.iter().map(|&l| fly_demo(l, 77)).collect();
    let scored = runs.iter().filter(|r| r.score > 0).count();
    assert!(scored >= 28, "only {scored} of 31 scored");
    let lost: u32 = runs.iter().map(|r| r.lost).sum();
    assert!(lost <= 6, "{lost} ships lost over 31 demos");
}

#[test]
fn it_holds_the_keys_the_way_a_person_does() {
    let (mut beats, mut strokes, mut flickers) = (0, 0, 0);
    for (level, seed) in [(6, 1), (12, 2), (20, 3), (27, 4), (35, 5), (44, 6)] {
        let flown = fly_demo(level, seed);
        beats += flown.turns.len();
        for held in presses(&flown.turns, 0)
            .into_iter()
            .chain(presses(&flown.burns, false))
        {
            strokes += 1;
            flickers += usize::from(held <= 1);
        }
    }
    // Deciding every beat made about seven presses a second, more than
    // two of them flickers.
    let a_second = strokes as f32 * 30.0 / beats as f32;
    assert!(a_second < 4.0, "{a_second} presses a second");
    assert!(flickers * 30 < strokes, "{flickers} flickers of {strokes}");
}

#[test]
fn a_demo_repeats_only_when_its_world_does() {
    assert_eq!(fly_demo(8, 5), fly_demo(8, 5));
    assert_ne!(fly_demo(8, 5), fly_demo(8, 6));
}

/// The goals of a demo in order, each with how many beats it lasted.
fn goals_of(level: u32, seed: u32) -> Vec<(&'static str, u32)> {
    let mut game = Game::new(None);
    game.start_demo(level, seed);
    let mut goals: Vec<(&'static str, u32)> = Vec::new();
    while game.demo_run_beat() {
        let goal = game.pilot_goal();
        match goals.last_mut() {
            Some((last, beats)) if *last == goal => *beats += 1,
            _ => goals.push((goal, 1)),
        }
    }
    goals
}

#[test]
fn it_sticks_to_what_it_is_doing() {
    let goals: Vec<_> = [(6, 1), (12, 2), (20, 3), (27, 4), (30, 5), (44, 6)]
        .into_iter()
        .flat_map(|(level, seed)| goals_of(level, seed))
        .collect();
    let beats: u32 = goals.iter().map(|(_, beats)| beats).sum();
    let mean = beats as f32 / goals.len() as f32 / 30.0;
    assert!(
        mean > 1.5,
        "changes its mind every {mean} seconds: {goals:?}"
    );
    // Between them they show the whole game.
    for goal in ["attack", "mine", "collect", "escape"] {
        assert!(goals.iter().any(|(g, _)| *g == goal), "never {goal}");
    }
}

/// A world with nothing in it but the ship and what a test adds.
fn empty_space() -> Game {
    let mut game = Game::new(None);
    game.start_demo(0, 1);
    game.rocks = crate::rocks::Rocks::none();
    game.gloops = crate::gloops::Gloops::new();
    game.hks = crate::hks::Hks::new();
    game.bombers = crate::bombers::Bombers::new();
    game.spikeballs = crate::spikeballs::SpikeBalls::new();
    game.fastdeaths = crate::fastdeaths::FastDeaths::new();
    game.speaker.sprite.visible = false;
    game
}

#[test]
fn it_fetches_a_power_up_even_one_it_is_flying_away_from() {
    for (at, drift) in [
        ((200.0, 0.0), (0.0, 0.0)),
        ((0.0, 180.0), (2.0, 1.0)),
        ((-150.0, -150.0), (-3.0, 2.0)),
    ] {
        let mut game = empty_space();
        // Coasting the other way: it has to turn round and come back.
        game.ship.sprite.x_delta = -at.0 / 30.0;
        game.ship.sprite.y_delta = -at.1 / 30.0;
        let (x, y) = (game.ship.sprite.x_pos, game.ship.sprite.y_pos);
        game.goodies.place(x + at.0, y + at.1, drift.0, drift.1);
        let mut pilot = Bot::new(1);
        let took = (0..300).find(|_| {
            let turn;
            (game.keys, turn) = pilot.think(&game);
            game.sim_beat(Game::clip(), turn);
            game.goodies.in_play().count() == 0
        });
        assert!(took.is_some_and(|t| t < 150), "{at:?}: {took:?}");
    }
}
