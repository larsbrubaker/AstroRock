//! The game has the keyboard again once a sheet over it is answered, however
//! it was answered. A key's release goes only to the widget with the focus,
//! so without the focus no control works.

use crate::menu::MenuAction;
use crate::title_screen::TitleScreen;
use crate::{build_astrorock_app_with_overlays, load_default_font};
use agg_gui::event::{Key, Modifiers, MouseButton};
use agg_gui::{App, Button, FlexColumn, Framebuffer, GfxCtx, ModalSheet, Size, Widget};
use std::cell::Cell;
use std::rc::Rc;

const WINDOW: Size = Size {
    width: 800.0,
    height: 600.0,
};

/// A sheet like the native shell's crash prompt: two buttons, Enter for one
/// and Escape for the other. The cell says whether it is showing.
fn sheet() -> (Box<dyn Widget>, Rc<Cell<bool>>) {
    let visible = Rc::new(Cell::new(true));
    let close = || {
        let visible = Rc::clone(&visible);
        move || visible.set(false)
    };
    let font = load_default_font();
    let content = FlexColumn::new()
        .add(Box::new(
            Button::new("Don't send", font.clone())
                .on_click(close())
                .with_cancel_action(),
        ))
        .add(Box::new(
            Button::new("Send", font)
                .on_click(close())
                .with_default_action(),
        ));
    let sheet = ModalSheet::new(Rc::clone(&visible), Box::new(content))
        .with_panel_size(Size::new(400.0, 200.0))
        .with_cancel_action(close());
    (Box::new(sheet), visible)
}

fn frame(app: &mut App) {
    app.layout(WINDOW);
    let mut fb = Framebuffer::new(WINDOW.width as u32, WINDOW.height as u32);
    app.paint(&mut GfxCtx::new(&mut fb));
}

fn app_under(sheets: Vec<Box<dyn Widget>>) -> App {
    let mut app = build_astrorock_app_with_overlays(load_default_font(), None, None, None, sheets);
    frame(&mut app);
    app
}

fn press(app: &mut App, key: Key) {
    app.on_key_down(key.clone(), Modifiers::default());
    app.on_key_up(key, Modifiers::default());
}

fn title_screen(widget: &mut dyn Widget) -> Option<&mut TitleScreen> {
    if widget.type_name() == "TitleScreen" {
        return widget.as_any_mut()?.downcast_mut();
    }
    widget
        .children_mut()
        .iter_mut()
        .find_map(|child| title_screen(child.as_mut()))
}

/// Start a game, then hold the thrust key and let go of it again.
fn assert_the_ship_hears_the_keys(app: &mut App, answered: &str) {
    title_screen(app.root_mut())
        .unwrap()
        .game
        .handle_menu_action(MenuAction::StartGame { level: 0 });
    let thrust = |app: &mut App| title_screen(app.root_mut()).unwrap().game.keys.thrust;
    app.on_key_down(Key::Char('n'), Modifiers::default());
    assert!(thrust(app), "{answered}: the key's press is lost");
    app.on_key_up(Key::Char('n'), Modifiers::default());
    assert!(!thrust(app), "{answered}: the key's release is lost");
}

#[test]
fn a_sheet_answered_by_key_gives_the_keyboard_back() {
    for keys in [
        vec![Key::Escape],
        vec![Key::Enter],
        vec![Key::Tab, Key::Enter],
    ] {
        let (sheet, visible) = sheet();
        let mut app = app_under(vec![sheet]);
        let answered = format!("{keys:?}");
        for key in keys {
            press(&mut app, key);
        }
        assert!(!visible.get(), "{answered} answers the sheet");
        frame(&mut app);
        assert_the_ship_hears_the_keys(&mut app, &answered);
    }
}

#[test]
fn a_sheet_answered_by_mouse_gives_the_keyboard_back() {
    let (sheet, visible) = sheet();
    let mut app = app_under(vec![sheet]);
    let mut points = (0..60).flat_map(|y| (0..20).map(move |x| (x * 40, y * 10)));
    while visible.get() {
        let (x, y) = points.next().expect("a click answers the sheet");
        let (x, y) = (f64::from(x), f64::from(y));
        app.on_mouse_down(x, y, MouseButton::Left, Modifiers::default());
        app.on_mouse_up(x, y, MouseButton::Left, Modifiers::default());
    }
    frame(&mut app);
    assert_the_ship_hears_the_keys(&mut app, "mouse");
}

#[test]
fn the_keyboard_waits_for_the_last_sheet() {
    let ((under, under_visible), (over, over_visible)) = (sheet(), sheet());
    let mut app = app_under(vec![under, over]);
    over_visible.set(false);
    frame(&mut app);
    assert_ne!(app.focused_widget_type_name(), Some("TitleScreen"));
    under_visible.set(false);
    frame(&mut app);
    assert_the_ship_hears_the_keys(&mut app, "both");
}

#[test]
fn a_game_without_a_sheet_has_the_keyboard_from_the_start() {
    let mut app = app_under(Vec::new());
    assert_the_ship_hears_the_keys(&mut app, "no sheet");
}
