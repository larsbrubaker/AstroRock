use std::sync::Arc;

use super::*;
use crate::game::{SCREEN_H, SCREEN_W};
use crate::menu::MenuAction;
use crate::rect::Rect;
use agg_gui::text::Font;
use agg_gui::{Framebuffer, GfxCtx};

fn waiting_to_launch() -> Game {
    let mut game = Game::new(None);
    game.handle_menu_action(MenuAction::StartGame { level: 3 });
    game
}

fn at_step(step: Step) -> Game {
    let mut game = waiting_to_launch();
    game.start_lesson(false);
    while game.lesson.as_ref().unwrap().step() != step {
        game.lesson_click(Click::Next);
    }
    game
}

fn beats(game: &mut Game, count: u32) {
    for _ in 0..count {
        game.lesson_beat(Game::clip());
    }
}

fn done(game: &Game) -> bool {
    game.lesson.as_ref().unwrap().progress.done
}

fn paint(game: &mut Game) {
    let mut fb = Framebuffer::new(SCREEN_W as u32, SCREEN_H as u32);
    let mut ctx = GfxCtx::new(&mut fb);
    let icons = Arc::new(Font::from_slice(include_bytes!("../../assets/fa.ttf")).unwrap());
    let whole = (0.0, 0.0, SCREEN_W as f64, SCREEN_H as f64);
    game.paint_lesson(&mut ctx, whole, &icons);
}

/// Click the middle of a button that is on the screen.
fn click(game: &mut Game, what: Click) {
    paint(game);
    let found = game.lesson_view.buttons.iter().find(|(_, c)| *c == what);
    let &((x, y, w, h), _) = found.unwrap_or_else(|| panic!("no {what:?} button"));
    let (x, y) = ((x + w / 2.0) as i32, (y + h / 2.0) as i32);
    game.on_mouse_down(x, y);
    game.on_mouse_up(x, y);
}

fn press(game: &mut Game, key: Key) {
    game.set_key(&key, true);
    game.set_key(&key, false);
}

#[test]
fn it_is_offered_until_the_first_ship_is_launched() {
    let mut game = Game::new(None);
    paint(&mut game);
    assert!(game.lesson_view.buttons.is_empty(), "offered on the menu");

    let mut game = waiting_to_launch();
    paint(&mut game);
    assert_eq!(game.lesson_view.buttons.len(), 1);
    game.enter_pressed = true;
    game.playing_transitions();
    assert!(!game.lesson_is_offered());
    // Nor when the next ship waits.
    game.need_add_player = true;
    paint(&mut game);
    assert!(game.lesson_view.buttons.is_empty());
}

#[test]
fn the_whole_lesson_and_then_the_game_it_came_from() {
    let mut game = waiting_to_launch();
    click(&mut game, Click::Open);
    assert!(game.state == Screen::Lesson);
    for step in ON_KEYS {
        assert_eq!(game.lesson.as_ref().unwrap().step(), *step);
        beats(&mut game, 3);
        click(&mut game, Click::Next);
    }
    assert!(game.state == Screen::Playing && game.need_add_player);
    assert_eq!(game.level, 3);
    assert!(game.enemies_alive() > 0 && game.speaker.sprite.visible);
    assert!(game.ship.score == 0 && game.ship.num_bombs == 0);
    // It isn't offered again right after.
    assert!(!game.lesson_is_offered());

    // Left early, it still is.
    let mut game = at_step(Step::Fire);
    press(&mut game, Key::Escape);
    assert!(game.state == Screen::Playing && game.lesson_is_offered());
}

#[test]
fn it_sets_up_the_keys() {
    let mut game = at_step(Step::Keys);
    click(&mut game, Click::HomeRow);
    assert_eq!(game.menu.bindings, Bindings::home_row());
    assert!(game.menu.settings_dirty);
    assert!(!on_cursor_keys(&game.menu.bindings));

    // One of them, and Escape leaves only the question.
    click(&mut game, Click::Ask(Binding::Bomb));
    press(&mut game, Key::Escape);
    assert_eq!(game.menu.bindings, Bindings::home_row());
    assert!(game.state == Screen::Lesson);
    click(&mut game, Click::Ask(Binding::Bomb));
    press(&mut game, Key::Tab);
    assert_eq!(game.menu.bindings.bomb, Key::Tab);

    // All six in a row. A key held down answers one question, not the next.
    click(&mut game, Click::AskAll);
    game.set_key(&Key::ArrowLeft, true);
    game.set_key(&Key::ArrowLeft, true);
    game.set_key(&Key::ArrowLeft, false);
    assert_eq!(game.lesson.as_ref().unwrap().asking[0], Binding::Right);
    for key in "sefgh".chars() {
        press(&mut game, Key::Char(key));
    }
    assert!(game.lesson.as_ref().unwrap().asking.is_empty());
    let set = &game.menu.bindings;
    assert_eq!(set.left, Key::ArrowLeft);
    let rest = [&set.right, &set.thrust, &set.fire, &set.shield, &set.bomb];
    assert_eq!(rest, ['s', 'e', 'f', 'g', 'h'].map(Key::Char).each_ref());
    assert!(on_cursor_keys(set));
    // Choosing a key doesn't fly the ship.
    assert_eq!(game.ship.sprite.cur_frame, 0.0);
}

#[test]
fn turning_wants_both_ways() {
    let mut game = at_step(Step::Turn);
    let now = 1_000_000;
    game.advance(now);
    let hold = |game: &mut Game, key: Key, from: u64| {
        game.set_key(&key, true);
        for n in 1..12 {
            game.advance(from + n * 34);
        }
        game.set_key(&key, false);
    };
    hold(&mut game, Key::Char('x'), now);
    assert!(!done(&game));
    hold(&mut game, Key::Char('z'), now + 1000);
    assert!(done(&game));
}

#[test]
fn thrust_fire_shield_and_blades_are_done_by_doing_them() {
    let mut game = at_step(Step::Thrust);
    game.keys.thrust = true;
    beats(&mut game, 20);
    assert!(done(&game));

    // Shooting: point at the rock that comes and tap the key.
    let mut game = at_step(Step::Fire);
    for beat in 0..900 {
        let ship = (game.ship.sprite.x_pos, game.ship.sprite.y_pos);
        if let Some(rock) = game.rocks.med().iter().find(|r| r.visible) {
            let (dx, dy) = (rock.x_pos - ship.0, rock.y_pos - ship.1);
            game.ship.sprite.cur_frame = turning_to(dx, dy);
        }
        game.keys.fire = beat % 4 == 0;
        beats(&mut game, 1);
    }
    assert!(done(&game));

    // A rock that comes hits the shield by itself, sooner or later.
    let mut game = at_step(Step::Shield);
    beats(&mut game, 300);
    assert!(!done(&game), "no shield, and it counted");
    game.keys.shield = true;
    beats(&mut game, 600);
    assert!(done(&game));

    let mut game = at_step(Step::Blades);
    assert!(game.ship.num_bombs > 0);
    game.keys.bomb = true;
    beats(&mut game, 2);
    assert!(done(&game));
}

fn turning_to(dx: f32, dy: f32) -> f32 {
    crate::turning::wrap(dx.atan2(-dy) / std::f32::consts::TAU * crate::turning::FRAMES)
}

#[test]
fn nothing_is_lost_however_long_it_takes() {
    let mut game = at_step(Step::Fire);
    beats(&mut game, 6000);
    assert!(game.state == Screen::Lesson);
    assert!(game.ship.sprite.visible && game.ship.num_ships > 0);
    assert_eq!(game.enemies_alive(), 0);
}

#[test]
fn a_phone_is_taught_its_own_buttons() {
    let mut game = waiting_to_launch();
    game.start_lesson(true);
    let lesson = game.lesson.as_ref().unwrap();
    assert!(!lesson.steps.contains(&Step::Keys) && !lesson.steps.contains(&Step::Blades));
    // The fire button fires; it doesn't also press NEXT.
    game.set_touch(crate::touch_input::TouchHeld {
        fire: true,
        ..Default::default()
    });
    assert!(!game.enter_pressed);
    game.compose();
    paint(&mut game);
    assert_eq!(game.lesson.as_ref().unwrap().at, 0);
}

#[test]
fn no_button_covers_another_and_all_are_on_the_play_field() {
    for step in ON_KEYS {
        let mut game = at_step(*step);
        paint(&mut game);
        let areas: Vec<Rect> = game
            .lesson_view
            .buttons
            .iter()
            .map(|((x, y, w, h), _)| {
                Rect::new(*x as i32, *y as i32, (x + w) as i32, (y + h) as i32)
            })
            .collect();
        for (i, a) in areas.iter().enumerate() {
            assert!(a.left >= 0 && a.top >= 0 && a.right <= SCREEN_W && a.bottom <= 384);
            for b in &areas[..i] {
                let apart = a.right <= b.left
                    || b.right <= a.left
                    || a.bottom <= b.top
                    || b.bottom <= a.top;
                assert!(apart, "two buttons overlap at {step:?}");
            }
        }
    }
}
