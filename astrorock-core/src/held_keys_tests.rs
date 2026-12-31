//! No key stays down in the game once the player has let go of it, whatever
//! became of its release.

use crate::game::{Game, Screen};
use crate::input::KeysHeld;
use crate::menu::{MenuAction, Page};
use crate::title_screen::TitleScreen;
use agg_gui::event::{Event, Key};
use agg_gui::Widget;

const NOTHING: KeysHeld = KeysHeld {
    left: false,
    right: false,
    thrust: false,
    shield: false,
    fire: false,
    bomb: false,
};

fn playing() -> Game {
    let mut game = Game::new(None);
    game.handle_menu_action(MenuAction::StartGame { level: 0 });
    game
}

#[test]
fn what_the_demo_pilot_held_is_not_held_in_the_next_game() {
    for by_key in [true, false] {
        let mut game = Game::new(None);
        game.start_demo(3, 1);
        while game.keys == NOTHING {
            assert!(game.demo_run_beat());
        }
        if by_key {
            game.set_key(&Key::Char('q'), true);
            game.set_key(&Key::Char('q'), false);
        } else {
            game.on_mouse_down(10, 10);
        }
        assert!(game.state == Screen::Menu);
        game.handle_menu_action(MenuAction::StartGame { level: 0 });
        assert_eq!(game.keys, NOTHING);
    }
}

#[test]
fn keys_are_let_go_when_the_window_loses_the_keyboard() {
    let mut screen = TitleScreen::new();
    screen
        .game
        .handle_menu_action(MenuAction::StartGame { level: 0 });
    screen.game.set_key(&Key::Char('n'), true);
    screen.game.set_key(&Key::ArrowLeft, true);
    assert!(screen.game.keys.thrust && screen.game.keys.left);
    screen.on_event(&Event::WindowDeactivated);
    assert_eq!(screen.game.keys, NOTHING);
}

#[test]
fn a_release_whose_character_changed_still_lets_go() {
    // On a Mac, Option turns Z into another character while Z is down, and
    // Shift, which fires, turns / into ?.
    for (down, up) in [('z', 'Ω'), ('n', '˜'), ('z', 'Z'), ('/', '?')] {
        let mut game = playing();
        game.set_key(&Key::Char(down), true);
        assert_ne!(game.keys, NOTHING);
        game.set_key(&Key::Char(up), false);
        assert_eq!(game.keys, NOTHING, "{down} released as {up}");
    }
}

#[test]
fn keys_released_under_the_command_key_are_let_go() {
    // macOS never reports the release of a key let go while Command is down.
    let mut game = playing();
    game.set_key(&Key::Char('n'), true);
    game.set_key(&Key::Other("Meta".into()), true);
    game.set_key(&Key::Other("Meta".into()), false);
    assert_eq!(game.keys, NOTHING);
}

#[test]
fn two_keys_for_one_action_hold_it_until_both_are_up() {
    let mut game = playing();
    game.set_key(&Key::Char('z'), true);
    game.set_key(&Key::ArrowLeft, true);
    game.set_key(&Key::ArrowLeft, false);
    assert!(game.keys.left);
    game.set_key(&Key::Char('z'), false);
    assert_eq!(game.keys, NOTHING);
}

#[test]
fn y_and_n_answer_the_quit_question() {
    for (key, state) in [('y', Screen::Menu), ('n', Screen::Playing)] {
        let mut game = playing();
        game.set_key(&Key::Escape, true);
        game.menu.page = Page::ReallyQuit;
        assert!(game.set_key(&Key::Char(key), true));
        assert!(game.state == state, "after {key}");
    }
}
