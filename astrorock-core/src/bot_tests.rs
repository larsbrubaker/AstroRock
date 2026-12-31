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

/// Fly a whole demo; returns the beats it ran, the score, and whether
/// the ship came through.
fn fly_demo(level: u32, seed: u32) -> (u32, u32, bool) {
    let mut game = Game::new(None);
    game.start_demo(level, seed);
    let mut beats = 0;
    while game.demo_run_beat() {
        beats += 1;
        assert!(beats < 3000, "the demo never ended");
    }
    (beats, game.score(), game.ship_visible())
}

#[test]
fn the_pilot_clears_the_easy_levels() {
    // Several worlds, so no one lucky layout decides it.
    let won = (1..=8).filter(|&seed| fly_demo(6, seed).2).count();
    assert!(won >= 6, "came through only {won} of 8");
}

#[test]
fn the_pilot_can_play_every_demo_level() {
    let runs: Vec<_> = DEMO_LEVELS.iter().map(|&l| fly_demo(l, 77)).collect();
    let long = runs.iter().filter(|(beats, ..)| *beats > 300).count();
    assert!(long >= 24, "only {long} of 31 lasted ten seconds: {runs:?}");
    let scored = runs.iter().filter(|(_, score, _)| *score > 0).count();
    assert!(scored >= 28, "only {scored} of 31 scored: {runs:?}");
}

#[test]
fn a_demo_repeats_only_when_its_world_does() {
    assert_eq!(fly_demo(8, 5), fly_demo(8, 5));
    assert_ne!(fly_demo(8, 5), fly_demo(8, 6));
}
