//! No key stays down in the game once the player has let go of it, whatever
//! became of its release.

use crate::game::{Game, Screen};
use crate::input::KeysHeld;
use crate::menu::{MenuAction, Page};
use crate::title_screen::TitleScreen;
use agg_gui::event::{with_physical_key, Event, Key};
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

/// A US keyboard and its player, down to what Shift and Option do to a key's
/// character while it is held and to which key the system repeats.
struct Keyboard {
    screen: TitleScreen,
    /// Physical keys down, the newest last.
    down: Vec<&'static str>,
}

impl Keyboard {
    fn new() -> Self {
        let mut screen = TitleScreen::new();
        screen
            .game
            .handle_menu_action(MenuAction::StartGame { level: 0 });
        let down = Vec::new();
        Self { screen, down }
    }

    fn types(&self, code: &str) -> Key {
        let shift = self.down.iter().any(|c| c.starts_with("Shift"));
        let option = self.down.contains(&"AltLeft");
        match code {
            "ArrowLeft" => Key::ArrowLeft,
            "ArrowRight" => Key::ArrowRight,
            "ShiftLeft" | "ShiftRight" => Key::Other("Shift".into()),
            "AltLeft" => Key::Other("Alt".into()),
            "Slash" => Key::Char(match (option, shift) {
                (false, false) => '/',
                (false, true) => '?',
                (true, _) => '÷',
            }),
            "KeyZ" if option => Key::Char('Ω'),
            "KeyX" if option => Key::Char('≈'),
            "KeyM" if option => Key::Char('µ'),
            _ => {
                let letter = code.chars().last().unwrap();
                Key::Char(if shift {
                    letter
                } else {
                    letter.to_ascii_lowercase()
                })
            }
        }
    }

    fn send(&mut self, code: &str, down: bool) {
        let key = self.types(code);
        let modifiers = Default::default();
        let event = if down {
            Event::KeyDown { key, modifiers }
        } else {
            Event::KeyUp { key, modifiers }
        };
        with_physical_key(Some(code.into()), || self.screen.on_event(&event));
    }

    fn press(&mut self, code: &'static str) {
        self.down.push(code);
        self.send(code, true);
    }

    fn release(&mut self, code: &'static str) {
        self.down.retain(|c| *c != code);
        self.send(code, false);
    }

    /// The system repeats the newest key that is no modifier.
    fn repeat(&mut self) {
        let modifier = |c: &str| c.starts_with("Shift") || c.starts_with("Alt");
        if let Some(code) = self.down.iter().copied().rfind(|c| !modifier(c)) {
            self.send(code, true);
        }
    }

    /// What the fingers on the keys ask for.
    fn meant(&self) -> KeysHeld {
        let down = |codes: &[&str]| self.down.iter().any(|c| codes.contains(c));
        let turn = self.down.iter().rev().find_map(|c| match *c {
            "KeyZ" | "ArrowLeft" => Some(-1),
            "KeyX" | "ArrowRight" => Some(1),
            _ => None,
        });
        KeysHeld {
            left: turn == Some(-1),
            right: turn == Some(1),
            thrust: down(&["Slash", "KeyN"]),
            shield: false,
            fire: down(&["ShiftLeft", "ShiftRight", "KeyM"]),
            bomb: false,
        }
    }
}

#[test]
fn a_thrust_key_repeated_while_shooting_is_let_go() {
    let mut keyboard = Keyboard::new();
    keyboard.press("Slash");
    keyboard.press("ShiftLeft");
    keyboard.repeat();
    keyboard.release("Slash");
    assert!(!keyboard.screen.game.keys.thrust);
}

#[test]
fn letting_go_of_one_key_leaves_the_turn_held() {
    // The game saw nothing of the press: it may have gone to a dialog.
    let mut keyboard = Keyboard::new();
    keyboard.press("KeyZ");
    keyboard.send("KeyQ", false);
    assert!(keyboard.screen.game.keys.left);
}

#[test]
fn the_newer_of_two_turn_keys_turns_the_ship() {
    // Fingers changing direction overlap: neither key may stop the other.
    let mut keyboard = Keyboard::new();
    keyboard.press("KeyZ");
    keyboard.press("KeyX");
    assert!(keyboard.screen.game.keys.right && !keyboard.screen.game.keys.left);
    keyboard.release("KeyX");
    assert!(keyboard.screen.game.keys.left && !keyboard.screen.game.keys.right);
}

#[test]
fn a_key_does_the_same_with_shift_down() {
    let mut keyboard = Keyboard::new();
    let bindings = &mut keyboard.screen.game.menu.bindings;
    bindings.assign(crate::input::Binding::Left, Key::Char(';'));
    with_physical_key(Some("Semicolon".into()), || {
        keyboard.screen.game.set_key(&Key::Char(':'), true)
    });
    assert!(keyboard.screen.game.keys.left);
}

/// On a Dvorak keyboard the key left of X types `;`, and `:` with Shift, which
/// fires. On a US one it is Z, and that is what this player thrusts with.
#[test]
fn a_dvorak_player_turns_while_shooting() {
    use crate::input::Binding;
    for turned_before in [true, false] {
        let mut game = playing();
        for (action, typed) in [
            (Binding::Left, ';'),
            (Binding::Right, 'q'),
            (Binding::Thrust, 'z'),
        ] {
            game.menu.bindings.assign(action, Key::Char(typed));
        }
        let mut send = |code: &str, key: Key, down| {
            with_physical_key(Some(code.into()), || game.set_key(&key, down));
            game.keys
        };
        if turned_before {
            send("KeyZ", Key::Char(';'), true);
            send("KeyZ", Key::Char(';'), false);
        }
        send("Slash", Key::Char('z'), true);
        send("ShiftLeft", Key::Other("Shift".into()), true);
        let keys = send("KeyZ", Key::Char(':'), true);
        assert!(keys.left && keys.fire && keys.thrust, "{keys:?}");
        let keys = send("Slash", Key::Char('Z'), false);
        assert!(keys.left && !keys.thrust, "{keys:?}");
        let keys = send("KeyZ", Key::Char(':'), false);
        assert!(!keys.left, "{keys:?}");
    }
}

/// The game looks at the keys 30 times a second. What was pressed and let go
/// in between still counts, and so does a second press of the trigger.
#[test]
fn a_press_between_two_beats_counts() {
    use crate::input::{Binding, Taps};
    let fire = KeysHeld {
        fire: true,
        ..NOTHING
    };
    let mut taps = Taps::default();
    taps.pressed(Binding::Fire);
    assert_eq!(taps.beat(NOTHING), fire, "pressed and let go");
    assert_eq!(taps.beat(NOTHING), NOTHING);

    assert_eq!(taps.beat(fire), fire);
    taps.pressed(Binding::Fire);
    assert_eq!(taps.beat(fire), NOTHING, "let go and pressed again");
    assert_eq!(taps.beat(fire), fire);
    assert_eq!(taps.beat(fire), fire, "held");

    // Thrust and the shield never blink.
    let thrust = KeysHeld {
        thrust: true,
        ..NOTHING
    };
    assert_eq!(taps.beat(thrust), thrust);
    taps.pressed(Binding::Thrust);
    assert_eq!(taps.beat(thrust), thrust);
    assert_eq!(taps.beat(NOTHING), NOTHING);
}

#[test]
fn the_ship_does_what_the_fingers_do() {
    const KEYS: [&str; 10] = [
        "KeyZ",
        "KeyX",
        "ArrowLeft",
        "ArrowRight",
        "Slash",
        "KeyN",
        "KeyM",
        "ShiftLeft",
        "ShiftRight",
        "AltLeft",
    ];
    let mut rand = crate::rand::Rand::new();
    let mut keyboard = Keyboard::new();
    let mut story = Vec::new();
    for _ in 0..20_000 {
        let code = KEYS[rand.rand(KEYS.len() as u32) as usize];
        if rand.rand(3) == 0 {
            keyboard.repeat();
            story.push("repeat".to_string());
        } else if keyboard.down.contains(&code) {
            keyboard.release(code);
            story.push(format!("{code} up"));
        } else {
            keyboard.press(code);
            story.push(format!("{code} down"));
        }
        let last = &story[story.len().saturating_sub(8)..];
        assert_eq!(keyboard.screen.game.keys, keyboard.meant(), "{last:?}");
    }
}

/// A browser on a Mac tells a Shift going down from one coming up by whether
/// any Shift is down. So with both down, the first let go comes as a press.
#[test]
fn both_shift_keys_let_go_stop_firing() {
    let mut keyboard = Keyboard::new();
    let shift = |down| Event::ModifiersChanged {
        modifiers: agg_gui::event::Modifiers {
            shift: down,
            ..Default::default()
        },
    };
    keyboard.press("KeyZ");
    keyboard.screen.on_event(&shift(true));
    keyboard.press("ShiftLeft");
    keyboard.press("ShiftRight");
    keyboard.send("ShiftLeft", true);
    assert!(keyboard.screen.game.keys.fire);
    keyboard.screen.on_event(&shift(false));
    keyboard.release("ShiftRight");
    assert!(!keyboard.screen.game.keys.fire, "fire is stuck");
    assert!(keyboard.screen.game.keys.left, "the turn is still held");
}

/// The system repeats the newest key for as long as it is down. When that
/// stops and nothing else was pressed, its release was lost.
#[test]
fn a_key_that_stops_repeating_is_let_go() {
    let held_at = |repeats: &[u64], now: u64| {
        let mut held = crate::input::HeldKeys::default();
        let mut press = |at| {
            let binding = Some(crate::input::Binding::Left);
            held.press(&Key::Char('z'), Some("KeyZ"), binding, at);
        };
        press(1000);
        repeats.iter().for_each(|at| press(*at));
        held.release_silent(now);
        held.actions().left
    };
    let repeats = [1500, 1533, 1566, 1600];
    assert!(held_at(&repeats, 1900), "a hitch is no release");
    assert!(!held_at(&repeats, 2200));
    // Slowly repeated, it is waited for longer.
    assert!(held_at(&[3000, 5000, 7000], 10_000));
    assert!(!held_at(&[3000, 5000, 7000], 16_000));
    // Nobody can tell where keys don't repeat.
    assert!(held_at(&[], 60_000) && held_at(&[1500], 60_000));
}

#[test]
fn a_key_held_under_a_newer_one_stays_held() {
    let mut held = crate::input::HeldKeys::default();
    let left = Some(crate::input::Binding::Left);
    for at in [0, 500, 530, 560] {
        held.press(&Key::Char('z'), Some("KeyZ"), left, at);
    }
    let fire = Some(crate::input::Binding::Fire);
    held.press(&Key::Char('m'), Some("KeyM"), fire, 590);
    held.release(&Key::Char('m'), Some("KeyM"), fire);
    held.release_silent(60_000);
    assert!(held.actions().left);
}
