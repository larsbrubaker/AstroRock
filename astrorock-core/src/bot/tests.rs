use super::*;
use crate::demo::DEMO_LEVELS;

#[test]
fn turns_go_the_short_way_round() {
    assert_eq!(turn_toward(0, 5), 1);
    assert_eq!(turn_toward(0, 30), -1);
    assert_eq!(turn_toward(30, 2), 1);
    assert_eq!(turn_toward(7, 7), 0);
    assert_eq!(turn_beats(30, 2), 4);
}

#[test]
fn headings_match_the_ship_art() {
    assert_eq!(heading_of((0.0, -1.0)), 0); // up
    assert_eq!(heading_of((1.0, 0.0)), 8); // right
    assert_eq!(heading_of((0.0, 1.0)), 16); // down
    assert_eq!(heading_of((-1.0, 0.0)), 24); // left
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
