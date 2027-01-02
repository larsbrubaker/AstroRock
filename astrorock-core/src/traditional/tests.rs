use super::*;
use crate::smooth::Look;

fn game() -> (Traditional, Events) {
    (Traditional::new(7), Events::new())
}

fn hold(fire: bool, shield: bool) -> ShipInputs {
    ShipInputs {
        fire,
        shield,
        ..Default::default()
    }
}

/// An empty screen with the ship alone at the center, and no wave coming.
fn alone() -> (Traditional, Events) {
    let (mut g, ev) = game();
    g.rocks.clear();
    g.wave_pause = u32::MAX;
    g.saucer_timer = u32::MAX;
    (g, ev)
}

fn step(g: &mut Traditional, ev: &mut Events, beats: u32) {
    for _ in 0..beats {
        g.beat(ShipInputs::default(), None, ev);
    }
}

#[test]
fn a_run_opens_with_three_ships_and_four_rocks_clear_of_the_ship() {
    for seed in 0..50 {
        let g = Traditional::new(seed);
        assert_eq!((g.ships, g.rocks.len(), g.wave), (3, 4, 1));
        assert_eq!((g.ship.x_pos, g.ship.y_pos), (320.0, 240.0));
        assert!(g.rocks.iter().all(|r| !touching(&r.sprite, &g.ship)));
    }
}

#[test]
fn everything_wraps_inside_one_screen() {
    let (mut g, mut ev) = alone();
    g.ship.x_pos = 638.0;
    g.ship.x_delta = 8.0;
    step(&mut g, &mut ev, 1);
    assert!(g.ship.x_pos < 10.0, "x = {}", g.ship.x_pos);
}

#[test]
fn a_sprite_over_the_edge_shows_on_both_sides() {
    let (mut g, _) = alone();
    g.beats = HINT;
    g.add_rock(RockSize::Big, (0.0, 240.0), (1.0, 0.0));
    let rocks: Vec<f64> = g
        .placed(0.0)
        .iter()
        .filter(|p| p.look == Look::Plain)
        .map(|p| p.left)
        .collect();
    assert_eq!(rocks.len(), 2, "{rocks:?}");
    assert_eq!((rocks[0] - rocks[1]).abs(), SCREEN_W as f64);
}

#[test]
fn what_moves_is_drawn_between_pixels_and_between_beats() {
    let (mut g, mut ev) = alone();
    g.ship.x_pos = 300.25;
    g.ship.x_delta = 3.0;
    let left = |g: &Traditional, ahead| g.placed(ahead)[0].left;
    let start = left(&g, 0.0);
    assert_eq!(left(&g, 0.5) - start, 1.5);
    let end = left(&g, 1.0);
    // The next beat takes over from there: all it adds is the drag.
    step(&mut g, &mut ev, 1);
    assert!((left(&g, 0.0) - end).abs() < 0.05);
}

const HINT: u32 = 10_000;

#[test]
fn the_ship_turns_to_any_heading_and_shoots_that_way() {
    let (mut g, mut ev) = alone();
    // The stick, between two pictures.
    step(&mut g, &mut ev, 1);
    g.beat(hold(true, false), Some(4.4), &mut ev);
    assert_eq!(g.ship.cur_frame, 4.4);
    let hull = &g.placed(0.0)[0];
    assert!((hull.turn - 4.5).abs() < 1e-3, "{}", hull.turn);
    let shot = &g.shots[0].sprite;
    let way = shot.x_delta.atan2(-shot.y_delta).to_degrees();
    assert!((way - 4.4 * 11.25).abs() < 1.0, "{way}");

    // A key held for part of a beat, past straight up.
    g.ship.cur_frame = 0.0;
    let turn = -0.5;
    g.beat(
        ShipInputs {
            turn,
            ..Default::default()
        },
        None,
        &mut ev,
    );
    assert_eq!(g.ship.cur_frame, 31.625);
}

#[test]
fn explosions_light_up_space_and_hide_nothing() {
    let (mut g, mut ev) = alone();
    g.add_rock(RockSize::Big, (100.0, 100.0), (0.0, 0.0));
    g.explosions.play_explo(100, 100, &g.world, &mut ev);
    let looks: Vec<Look> = g.placed(0.0).iter().map(|p| p.look).collect();
    assert_eq!(looks, [Look::Glow, Look::Red, Look::Plain]);
}

#[test]
fn rocks_split_twice_and_pay_20_50_100() {
    let (mut g, mut ev) = alone();
    g.add_rock(RockSize::Big, (100.0, 100.0), (2.0, 0.0));
    let mut paid = Vec::new();
    while !g.rocks.is_empty() {
        paid.push(g.break_rock(0, &mut ev));
    }
    paid.sort();
    assert_eq!(paid, [20, 50, 50, 100, 100, 100, 100]);
}

#[test]
fn a_piece_never_flies_back_the_way_its_rock_came() {
    let (mut g, mut ev) = alone();
    for _ in 0..300 {
        g.rocks.clear();
        g.add_rock(RockSize::Big, (100.0, 100.0), (1.0, 0.0));
        g.break_rock(0, &mut ev);
        assert_eq!(g.rocks.len(), 2);
        assert!(g.rocks.iter().all(|r| r.sprite.x_delta > 0.0));
    }
}

#[test]
fn four_shots_at_most_and_one_per_press() {
    let (mut g, mut ev) = alone();
    step(&mut g, &mut ev, 1);
    for _ in 0..3 {
        g.beat(hold(true, false), None, &mut ev);
    }
    assert_eq!(g.shots.len(), 1, "holding fire is one shot");
    for _ in 0..8 {
        g.beat(hold(false, false), None, &mut ev);
        g.beat(hold(true, false), None, &mut ev);
    }
    assert_eq!(g.shots.len(), MAX_SHOTS);
    step(&mut g, &mut ev, SHOT_LIFE + 1);
    assert!(g.shots.is_empty());
}

#[test]
fn one_hit_costs_a_ship_and_the_next_waits_for_a_clear_center() {
    let (mut g, mut ev) = alone();
    g.add_rock(RockSize::Small, (320.0, 240.0), (0.0, 0.0));
    step(&mut g, &mut ev, 1);
    assert_eq!((g.ships, g.score, g.ship.visible), (2, 100, false));

    g.add_rock(RockSize::Big, (320.0, 240.0), (0.0, 0.0));
    step(&mut g, &mut ev, RESPAWN_PAUSE + 100);
    assert!(!g.ship.visible, "came back on top of a rock");
    g.rocks.clear();
    step(&mut g, &mut ev, 2);
    assert!(g.ship.visible);
}

#[test]
fn the_last_ship_ends_the_run_and_a_held_fire_button_does_not_skip_it() {
    let (mut g, mut ev) = alone();
    g.ships = 1;
    g.lose_ship(&mut ev);
    assert!(g.over());
    assert!(!g.can_leave(true));
    step(&mut g, &mut ev, GAME_OVER_LOCK);
    assert!(g.can_leave(true) && !g.can_leave(false));
    step(&mut g, &mut ev, GAME_OVER_BEATS);
    assert!(g.can_leave(false));
}

#[test]
fn an_extra_ship_comes_every_ten_thousand() {
    let (mut g, _) = alone();
    g.add_score(9_990);
    assert_eq!(g.ships, 3);
    g.add_score(20);
    assert_eq!(g.ships, 4);
    g.add_score(9_000);
    assert_eq!(g.ships, 4);
}

#[test]
fn hyperspace_moves_the_ship_and_sometimes_loses_it() {
    let mut lost = 0;
    for seed in 0..120 {
        let mut g = Traditional::new(seed);
        let mut ev = Events::new();
        g.rocks.clear();
        g.wave_pause = u32::MAX;
        step(&mut g, &mut ev, 1);
        g.beat(hold(false, true), None, &mut ev);
        assert!(!g.ship.visible);
        step(&mut g, &mut ev, HYPERSPACE_BEATS + 1);
        if g.ship.visible {
            assert_ne!((g.ship.x_pos, g.ship.y_pos), (320.0, 240.0));
        } else {
            assert_eq!(g.ships, 2);
            lost += 1;
        }
    }
    assert!((8..40).contains(&lost), "lost {lost} of 120");
}

#[test]
fn a_cleared_wave_brings_a_bigger_one_up_to_eleven() {
    let (mut g, mut ev) = game();
    let mut counts = Vec::new();
    for _ in 0..7 {
        counts.push(g.rocks.len());
        g.rocks.clear();
        g.ship.visible = false;
        step(&mut g, &mut ev, WAVE_PAUSE + 1);
    }
    assert_eq!(counts, [4, 6, 8, 10, 11, 11, 11]);
}

#[test]
fn a_saucer_crosses_shoots_and_leaves() {
    let (mut g, mut ev) = alone();
    g.ship.visible = false;
    g.state = ShipState::Waiting(u32::MAX);
    g.add_rock(RockSize::Small, (5.0, 5.0), (0.0, 0.0));
    g.saucer_timer = 0;
    step(&mut g, &mut ev, 1);
    assert!(g.saucer.is_some());
    let mut shot = false;
    let mut beats = 0;
    while g.saucer.is_some() {
        g.rocks[0].sprite.x_pos = 5.0;
        g.rocks[0].sprite.y_pos = (g.saucer.as_ref().unwrap().sprite.y_pos + 240.0) % 480.0;
        g.saucer_shots.truncate(1);
        shot |= !g.saucer_shots.is_empty();
        g.saucer_shots.clear();
        step(&mut g, &mut ev, 1);
        beats += 1;
        assert!(beats < 400, "never left");
    }
    assert!(shot, "never fired");
}

#[test]
fn a_saucer_is_worth_200_and_its_own_shots_score_nothing() {
    let (mut g, mut ev) = alone();
    g.add_rock(RockSize::Small, (50.0, 50.0), (0.0, 0.0));
    g.saucer_timer = 0;
    step(&mut g, &mut ev, 1);
    let at = {
        let s = &g.saucer.as_ref().unwrap().sprite;
        (s.x_pos, s.y_pos)
    };
    let mut sprite = Sprite::new();
    sprite.set_sequence(g.art.shot.clone());
    (sprite.x_pos, sprite.y_pos) = (50.0, 50.0);
    (sprite.x_delta, sprite.y_delta) = (0.0, 0.0);
    g.saucer_shots.push(Shot {
        sprite,
        heading: 0.0,
        life: 5,
    });
    g.collide(&mut ev);
    assert_eq!((g.rocks.len(), g.score), (0, 0));

    let mut sprite = Sprite::new();
    sprite.set_sequence(g.art.shot.clone());
    (sprite.x_pos, sprite.y_pos) = at;
    g.shots.push(Shot {
        sprite,
        heading: 0.0,
        life: 5,
    });
    g.collide(&mut ev);
    assert!(g.saucer.is_none());
    assert_eq!(g.score, 200);
}

#[test]
fn touching_needs_solid_pixels_and_reaches_across_the_edge() {
    let (mut g, _) = alone();
    g.add_rock(RockSize::Big, (2.0, 240.0), (0.0, 0.0));
    let rock = &g.rocks[0].sprite;
    let mut ship = Sprite::new();
    ship.set_sequence(sequence::ship().half_size());
    (ship.x_pos, ship.y_pos) = (636.0, 240.0);
    assert!(touching(rock, &ship) && touching(&ship, rock));
    (ship.x_pos, ship.y_pos) = (500.0, 240.0);
    assert!(!touching(rock, &ship));
}

mod in_the_game {
    use crate::game::{Game, Screen};
    use crate::menu::{MenuAction, Page};
    use agg_gui::event::Key;

    fn step(g: &mut Game, now: &mut u64, beats: u64) {
        for _ in 0..beats {
            *now += 34;
            g.advance(*now);
        }
    }

    #[test]
    fn pause_resume_quit_and_score_go_through_the_menu() {
        let mut g = Game::new(None);
        let mut now = 0;
        g.handle_menu_action(MenuAction::StartTraditional);
        assert!(g.state == Screen::Traditional);
        step(&mut g, &mut now, 10);

        g.set_key(&Key::Escape, true);
        assert!(g.state == Screen::Menu && g.menu.from_game);
        g.handle_menu_action(MenuAction::ResumeGame);
        assert!(g.state == Screen::Traditional);

        // Ending it leaves at once, through the name page for a good score.
        g.traditional.as_mut().unwrap().score = 500;
        g.set_key(&Key::Escape, true);
        g.handle_menu_action(MenuAction::EndGame);
        assert!(g.state == Screen::Menu && g.menu.page == Page::NewHighScore);
        g.menu.commit_high_score();
        assert_eq!(g.menu.traditional_scores[0].1, 500);
        assert_eq!(g.menu.high_scores[0].1, 0);

        // The next classic game is not mistaken for a paused Traditional.
        g.handle_menu_action(MenuAction::StartGame { level: 0 });
        g.set_key(&Key::Escape, true);
        g.handle_menu_action(MenuAction::ResumeGame);
        assert!(g.state == Screen::Playing);
    }

    #[test]
    fn end_game_goes_straight_to_the_main_menu() {
        let mut g = Game::new(None);
        g.handle_menu_action(MenuAction::StartTraditional);
        g.set_key(&Key::Escape, true);
        g.handle_menu_action(MenuAction::EndGame);
        assert!(g.state == Screen::Menu && g.menu.page == Page::Main);
        assert!(!g.menu.from_game);
    }

    #[test]
    fn escape_leaves_game_over_instead_of_opening_the_options() {
        let mut g = Game::new(None);
        let mut now = 0;
        g.handle_menu_action(MenuAction::StartTraditional);
        g.traditional.as_mut().unwrap().state = super::ShipState::GameOver(0);
        step(&mut g, &mut now, 40);
        g.set_key(&Key::Escape, true);
        step(&mut g, &mut now, 2);
        assert!(g.state == Screen::Menu && !g.menu.from_game);
    }

    #[test]
    fn a_traditional_run_leaves_the_classic_random_numbers_alone() {
        let mut g = Game::new(None);
        let mut now = 0;
        let before = g.rand_sync();
        g.handle_menu_action(MenuAction::StartTraditional);
        step(&mut g, &mut now, 200);
        assert_eq!(g.rand_sync(), before);
    }
}

#[test]
fn the_saucers_are_sized_by_the_ship() {
    let (g, _) = alone();
    let long = |art: &FrameSequence| {
        let sizes = art.frames.iter().map(|f| f.width.max(f.height));
        sizes.sum::<i32>() as f32 / art.frames.len() as f32
    };
    let ship = long(&sequence::ship().half_size());
    let (big, small) = (long(&g.art.big_saucer), long(&g.art.small_saucer));
    assert!((0.9..1.4).contains(&(big / ship)), "{big} to {ship}");
    assert!((0.45..0.55).contains(&(small / big)), "{small} to {big}");
}

/// A small saucer flying right along the middle of the screen's top half.
fn small_saucer(g: &mut Traditional) {
    let mut sprite = Sprite::new();
    sprite.set_sequence(g.art.small_saucer.clone());
    (sprite.x_pos, sprite.y_pos) = (320.0, 100.0);
    (sprite.x_delta, sprite.y_delta) = (3.2, 0.0);
    g.saucer = Some(Saucer::crossing(sprite, true));
}

#[test]
fn a_shot_across_the_small_saucer_never_misses_it() {
    // Straight up through its middle, from every distance a beat can start.
    for start in 0..14 {
        let (mut g, mut ev) = alone();
        small_saucer(&mut g);
        let mut sprite = Sprite::new();
        sprite.set_sequence(g.art.shot.clone());
        (sprite.x_pos, sprite.y_pos) = (330.0, 140.0 + start as f32);
        (sprite.x_delta, sprite.y_delta) = (0.0, -(SHOT_SPEED + 5.0));
        g.shots.push(Shot {
            sprite,
            heading: 0.0,
            life: 20,
        });
        step(&mut g, &mut ev, 6);
        assert!(g.saucer.is_none(), "from {start} it went right through");
        assert_eq!(g.score, 1000);
    }
}

#[test]
fn a_shot_hits_the_nearer_of_two_things_in_its_way() {
    let (mut g, mut ev) = alone();
    small_saucer(&mut g);
    g.add_rock(RockSize::Small, (322.0, 78.0), (0.0, 0.0));
    let mut sprite = Sprite::new();
    sprite.set_sequence(g.art.shot.clone());
    (sprite.x_pos, sprite.y_pos) = (323.0, 118.0);
    (sprite.x_delta, sprite.y_delta) = (0.0, -40.0);
    g.shots.push(Shot {
        sprite,
        heading: 0.0,
        life: 20,
    });
    step(&mut g, &mut ev, 1);
    assert!(g.saucer.is_none());
    assert_eq!((g.score, g.rocks.len()), (1000, 1));
}
