use super::*;
use crate::game::SCREEN_W;
use crate::menu::MenuAction;

fn waiting_to_launch() -> Game {
    let mut game = Game::new(None);
    game.handle_menu_action(MenuAction::StartGame { level: 0 });
    game
}

fn click(game: &mut Game, what: Click) {
    game.compose();
    let plates = game.plates_shown();
    let found = plates.iter().find(|(_, _, click)| *click == Some(what));
    let (_, area, _) = found.unwrap_or_else(|| panic!("no {what:?}"));
    let (x, y) = (area.left + area.width() / 2, area.top + area.height() / 2);
    game.on_mouse_down(x, y);
    game.on_mouse_up(x, y);
}

/// What the hint on the screen says.
fn says(game: &mut Game) -> Option<plate::Words> {
    game.compose();
    let plates = game.plates_shown();
    let hint = plates.into_iter().find(|(_, _, click)| click.is_none());
    hint.map(|(words, ..)| words)
}

/// A beat with nothing about that can hurt.
fn beat(game: &mut Game) {
    game.ship.sprite.hp = crate::pship::MAX_HP;
    game.player_beat(Game::clip());
    game.hint_beat();
}

/// Play on until `hint` shows, with the ones before it waved through.
fn playing_at(hint: Hint) -> Game {
    let mut game = waiting_to_launch();
    click(&mut game, Click::HowToPlay);
    game.playing_transitions();
    let hints = game.hints.as_mut().unwrap();
    hints.at = hints.steps.iter().position(|h| *h == hint).unwrap();
    hints.wait = 0;
    hints.score = game.ship.score;
    hints.heading = game.ship.sprite.cur_frame;
    game
}

fn done(game: &Game) -> bool {
    game.hints.as_ref().unwrap().done.is_some()
}

fn key(text: &str) -> Key {
    match text {
        "SHIFT" => Key::Other("Shift".into()),
        "SPACE" => Key::Char(' '),
        "LEFT" => Key::ArrowLeft,
        "RIGHT" => Key::ArrowRight,
        letter => Key::Char(letter.chars().next().unwrap().to_ascii_lowercase()),
    }
}

#[test]
fn it_starts_the_game_itself_and_shows_one_thing() {
    let mut game = waiting_to_launch();
    click(&mut game, Click::HowToPlay);
    game.playing_transitions();
    assert!(game.state == Screen::Playing && !game.need_add_player);
    assert!(game.enemies_alive() > 0, "the real level");
    for _ in 0..BETWEEN {
        beat(&mut game);
    }
    let words = says(&mut game).unwrap();
    assert_eq!(words.title, "TURN");
    assert_eq!(words.keys, [("Z".into(), false), ("X".into(), false)]);
    assert_eq!(game.plates_shown().len(), 2, "the hint and CHANGE KEYS");
}

#[test]
fn whoever_presses_enter_is_told_nothing() {
    let mut game = waiting_to_launch();
    game.enter_pressed = true;
    game.playing_transitions();
    for _ in 0..200 {
        beat(&mut game);
    }
    assert!(says(&mut game).is_none() && game.plates_shown().is_empty());
    // Nor is it offered when the next ship waits.
    game.need_add_player = true;
    game.compose();
    assert!(game.plates_shown().is_empty());
}

#[test]
fn every_key_a_hint_shows_does_it_and_lights_up() {
    for hint in ON_KEYS {
        let mut game = playing_at(*hint);
        game.ship.num_bombs = 3;
        let words = says(&mut game).unwrap();
        let actions = hint.actions();
        for (i, (label, down)) in words.keys.iter().enumerate() {
            assert!(!down);
            game.set_key(&key(label), true);
            let action = actions[i.min(actions.len() - 1)];
            assert_eq!(game.held.key_for(action), Some(key(label)), "{label}");
            assert!(says(&mut game).unwrap().keys[i].1, "{label} is not lit");
            game.set_key(&key(label), false);
        }
    }
    let words = says(&mut playing_at(Hint::Fire)).unwrap();
    assert_eq!(words.keys, [("M".into(), false), ("SHIFT".into(), false)]);
}

#[test]
fn a_hint_shows_the_keys_the_player_uses() {
    let mut game = playing_at(Hint::Turn);
    game.set_key(&Key::ArrowLeft, true);
    beat(&mut game);
    game.set_key(&Key::ArrowLeft, false);
    let keys = says(&mut game).unwrap().keys;
    assert_eq!(keys, [("LEFT".into(), false), ("X".into(), false)]);
    // Done on the cursor keys, it says what is better about the others.
    let hints = game.hints.as_mut().unwrap();
    (hints.left, hints.right) = (9.0, 9.0);
    beat(&mut game);
    let words = says(&mut game).unwrap();
    assert_eq!(words.line, "Z AND X LEAVE YOUR OTHER HAND TO FIRE");
}

#[test]
fn a_hint_goes_when_it_is_done_and_the_next_one_comes() {
    let mut game = playing_at(Hint::Turn);
    let hints = game.hints.as_mut().unwrap();
    hints.left = TURNED;
    beat(&mut game);
    assert!(!done(&game), "one way only");
    game.hints.as_mut().unwrap().right = TURNED;
    beat(&mut game);
    assert_eq!(says(&mut game).unwrap().line, "GOOD");
    for _ in 0..PRAISE + 1 {
        beat(&mut game);
    }
    assert!(says(&mut game).is_none());
    for _ in 0..BETWEEN {
        beat(&mut game);
    }
    assert_eq!(game.hint(), Some(Hint::Fire));

    let mut game = playing_at(Hint::Fire);
    beat(&mut game);
    assert!(!done(&game));
    game.ship.score += 10;
    beat(&mut game);
    assert!(done(&game));

    for (hint, hold) in [
        (Hint::Thrust, Key::Char('n')),
        (Hint::Shield, Key::Char(' ')),
        (Hint::Blades, Key::Char('h')),
    ] {
        let mut game = playing_at(hint);
        game.ship.num_bombs = 3;
        beat(&mut game);
        assert!(!done(&game));
        game.set_key(&hold, true);
        for _ in 0..HELD + 1 {
            beat(&mut game);
        }
        assert!(done(&game), "{hint:?}");
    }
}

#[test]
fn blades_are_not_mentioned_until_there_are_some() {
    let mut game = playing_at(Hint::Blades);
    game.ship.num_bombs = 0;
    assert!(says(&mut game).is_none());
    game.ship.num_bombs = 1;
    assert_eq!(says(&mut game).unwrap().title, "BLADES");
}

#[test]
fn a_key_is_changed_on_the_spot_while_the_game_waits() {
    let mut game = playing_at(Hint::Turn);
    click(&mut game, Click::ChangeKey);
    assert_eq!(says(&mut game).unwrap().title, "PRESS A KEY FOR TURN LEFT");
    // The game's clock runs on, and nothing in it moves.
    let now = 1_000_000;
    game.advance(now);
    let at = (game.ship.sprite.x_pos, game.rocks.check());
    for n in 1..30 {
        game.advance(now + n * 34);
    }
    assert_eq!(at, (game.ship.sprite.x_pos, game.rocks.check()));
    // A key held down answers one question, not the next.
    game.set_key(&Key::Char('a'), true);
    game.set_key(&Key::Char('a'), true);
    game.set_key(&Key::Char('a'), false);
    assert_eq!(says(&mut game).unwrap().title, "PRESS A KEY FOR TURN RIGHT");
    game.set_key(&Key::Char('d'), true);
    game.set_key(&Key::Char('d'), false);
    assert!(!game.asking_for_a_key() && game.menu.settings_dirty);
    let keys = says(&mut game).unwrap().keys;
    assert_eq!(keys, [("A".into(), false), ("D".into(), false)]);
    assert!(!game.keys.left && !game.keys.right);

    // Escape leaves only the question.
    click(&mut game, Click::ChangeKey);
    game.set_key(&Key::Escape, true);
    assert!(game.state == Screen::Playing && !game.asking_for_a_key());
    assert_eq!(game.menu.bindings.left, Key::Char('a'));
}

#[test]
fn a_phone_is_told_about_its_own_controls() {
    let mut game = playing_at(Hint::Turn);
    game.hints = Some(Hints::new(true));
    game.hints.as_mut().unwrap().wait = 0;
    let words = says(&mut game).unwrap();
    assert!(words.keys.is_empty() && words.line.contains("STICK"));
    assert_eq!(game.plates_shown().len(), 1, "no keys to change");
    assert!(!ON_TOUCH.contains(&Hint::Blades));
}

#[test]
fn the_plates_fit_and_keep_clear_of_the_ship() {
    for touch in [false, true] {
        for hint in if touch { ON_TOUCH } else { ON_KEYS } {
            let mut game = playing_at(Hint::Turn);
            game.ship.num_bombs = 3;
            let mut hints = Hints::new(touch);
            hints.at = hints.steps.iter().position(|h| h == hint).unwrap();
            hints.wait = 0;
            game.hints = Some(hints);
            game.compose();
            let mut areas: Vec<_> = game.plates_shown().into_iter().map(|p| p.1).collect();
            assert!(!areas.is_empty());
            areas.sort_by_key(|a| a.top);
            for (i, a) in areas.iter().enumerate() {
                assert!(a.left >= 0 && a.right <= SCREEN_W && a.top > 48 && a.bottom < 384);
                assert!(a.bottom < 160 || a.top > 224, "{hint:?} covers the ship");
                assert!(i == 0 || areas[i - 1].bottom < a.top);
            }
        }
    }
}
