//! # The start screen — port of `StartScreen.cpp` (Phase 8, part 1)
//!
//! The original bitmap menu on the `start.png` backdrop, presented
//! through THAT art's own palette (`LoadPalette(rStartBmp)`). Buttons
//! are the shipped two-state bitmaps at their 1997 coordinates and
//! fire on release, exactly like `ButtonCheck`.
//!
//! Ported this pass: the main screen (Start Game, Net Rock*, View
//! High*, Credits, Config, Help*, Quit, Demo), the config screen
//! (start-level picker; key/sound sub-screens still to come*), the
//! credits page, and the really-quit confirm. Starred items draw but
//! don't act yet — their systems (net, high scores, help text,
//! remapping, sliders) arrive with the rest of Phase 8.
//!
//! Modern departure by request: Esc during play opens this menu's
//! config screen with the game frozen behind it (the original's Esc
//! went to a quit-confirm; options only lived on the start screen).

use crate::assets;
use crate::events::{Events, GameEvent};
use crate::font::{Font, Justify};
use crate::frame::{BlitMode, Frame};
use crate::input::{Binding, Bindings};
use crate::menu_buttons::{
    all_buttons, confirmation, Button, ButtonId, ATTRACT_TOP, CHOICE_ARROWS, CHOICE_NAMES,
    GRAPHICS_TOP, START_LEVEL_TOP,
};
use crate::menu_pages::ScoreTable;
use crate::palette::{FadeBlits, Palette};
use crate::rand::Rand;
use crate::settings::Graphics;
use crate::showcase::Showcase;

/// `#define VERSION_NUMBER "V:1.0.2"` (+ the port's tag).
const VERSION: &str = "V:1.0.2 RUST";
/// Start-level picker bounds — the original gated the top by
/// `HighestLevelReached` from Astro.cfg; until the settings store
/// lands, the cap is the config table size.
pub const MAX_START_LEVEL: u32 = 49;

/// Which page is showing (`ScreenState`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Main,
    Config,
    /// `STATE_CONFIG_KEYS` — the key-remap screen.
    ConfigKeys,
    /// `STATE_GETAKEY` — waiting for the next keypress to bind.
    GetKey(Binding),
    /// `STATE_CONFIG_SOUND` — the volume sliders.
    ConfigSound,
    Credits,
    /// `STATE_HELP` — the bad-guy field guide, one subject at a time.
    Help,
    /// `STATE_HIGHSCORES` — the table.
    HighScores,
    /// `STATE_NEWHIGHSCORE` — typing a name onto the table.
    NewHighScore,
    /// Net Rock placeholder (`STATE_NONETPLAY`'s modern cousin).
    NetSoon,
    ReallyQuit,
}

/// What a click asks the game to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    StartGame {
        level: u32,
    },
    StartTraditional,
    PlayDemo,
    Quit,
    /// Close the menu and unfreeze the game (Esc-from-game flow).
    ResumeGame,
    /// End the current game and return to the main menu.
    EndGame,
}

pub struct Menu {
    backdrop: Frame,
    pub palette: Palette,
    quit_app: Frame,
    end_game: Frame,
    pub(crate) font: Font,
    pub(crate) buttons: Vec<Button>,
    pub(crate) page: Page,
    /// Buttons fire on release over the same button (`ButtonCheck`).
    pressed: Option<ButtonId>,
    cursor: (i32, i32),
    /// `GlobalStartLevel` (persisted through the settings store).
    pub start_level: u32,
    /// Set when Esc opened the menu mid-game: Resume or Esc returns to play.
    pub from_game: bool,
    /// The bad-guy showcase monitor in the backdrop's top screen.
    pub(crate) showcase: Showcase,
    /// The remappable keys (`GlobalLeftKey` ..) — the config screens
    /// edit these; gameplay looks keys up through them.
    pub bindings: Bindings,
    /// Config Sound slider fractions, 0 (silent) .. 1 (full).
    pub master_volume: f32,
    pub music_volume: f32,
    /// HD or Legacy, the config page's second row.
    pub graphics: Graphics,
    /// Demos start by themselves (attract.rs).
    pub attract: bool,
    /// Slider art + drag state (menu_config.rs).
    pub(crate) grove: Frame,
    pub(crate) drag_tab: Frame,
    pub(crate) dragging: Option<crate::menu_config::SliderId>,
    /// Set whenever a persisted setting changes; the game saves and
    /// clears it (`SaveConfig` ran on the config page's Done).
    pub settings_dirty: bool,
    /// Help page subject (`CurHelpType` — persists between visits).
    pub(crate) cur_help: usize,
    /// `GlobalHighScores` — 5 (name, score), sorted descending.
    pub high_scores: Vec<(String, u32)>,
    /// The same for Traditional mode, whose points are on another scale.
    pub traditional_scores: Vec<(String, u32)>,
    /// The table the high-score pages are on.
    pub(crate) score_table: ScoreTable,
    /// `NewHighText` + the score awaiting entry.
    pub(crate) new_high_text: String,
    pub(crate) pending_score: u32,
    /// Menu beat counter (`CursorFlashOn` for the name prompt).
    pub(crate) flash: u32,
    /// Arcade name entry (mobile): index of the letter the L/R
    /// buttons are scrolling; engaged after the first touch edge.
    pub(crate) entry_char: usize,
    pub(crate) arcade_active: bool,
}

impl Menu {
    pub fn new() -> Self {
        let palette = assets::palette_from_indexed_png(assets::START_PNG);
        let font = Font::astro();
        Self {
            backdrop: assets::frame_from_indexed_png(assets::START_PNG),
            quit_app: confirmation(&palette, &font, "QUIT ASTROROCK?  Y/N"),
            end_game: confirmation(&palette, &font, "END GAME AND RETURN TO MAIN MENU?  Y/N"),
            palette,
            font,
            buttons: all_buttons(),
            page: Page::Main,
            pressed: None,
            cursor: (-1, -1),
            start_level: 0,
            from_game: false,
            showcase: Showcase::new(),
            bindings: Bindings::default(),
            master_volume: 1.0,
            music_volume: 1.0,
            graphics: Graphics::default(),
            attract: true,
            grove: assets::frame_from_indexed_png(assets::GROVE_PNG),
            drag_tab: assets::frame_from_indexed_png(assets::DRAG_PNG),
            dragging: None,
            settings_dirty: false,
            cur_help: 0,
            high_scores: crate::settings::default_high_scores(),
            traditional_scores: crate::settings::default_high_scores(),
            score_table: ScoreTable::AstroRock,
            new_high_text: String::new(),
            pending_score: 0,
            flash: 0,
            entry_char: 0,
            arcade_active: false,
        }
    }

    /// One 30 Hz menu beat (`StartScreenUpdate(isgameupdate=1)`): the
    /// showcase monitor animates on every page, but the SUBJECT
    /// SWITCH pauses during help — those pages pick their subject
    /// manually (`ScreenState != STATE_HELP`).
    pub fn beat(&mut self, local_rand: &mut Rand, events: &mut Events) {
        self.showcase
            .update(local_rand, events, self.page != Page::Help);
        self.flash = self.flash.wrapping_add(1);
    }

    /// Boot / return-to-menu entry (`ScreenState = STATE_MAIN`).
    pub fn show_main(&mut self) {
        self.page = Page::Main;
        self.from_game = false;
        self.pressed = None;
    }

    /// Enter on the main page starts a game (`KeyArray[SC_RETURN]`
    /// in `STATE_MAIN`).
    pub fn enter_starts(&self) -> bool {
        self.page == Page::Main && !self.from_game
    }

    /// The Esc-from-game flow: straight to the config page.
    pub fn show_options_from_game(&mut self) {
        self.page = Page::Config;
        self.from_game = true;
        self.pressed = None;
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) {
        self.cursor = (x, y);
        self.slider_mouse_move(x);
    }

    pub fn on_mouse_down(&mut self, x: i32, y: i32) {
        self.cursor = (x, y);
        if self.slider_mouse_down(x, y) {
            return;
        }
        self.pressed = self.page_buttons().iter().find_map(|&id| {
            let b = self.button(id);
            b.contains_at(self.button_pos(id), x, y).then_some(id)
        });
    }

    pub fn on_mouse_up(&mut self, x: i32, y: i32, events: &mut Events) -> Option<MenuAction> {
        self.cursor = (x, y);
        if self.slider_mouse_up() {
            return None;
        }
        let pressed = self.pressed.take()?;
        if !self
            .button(pressed)
            .contains_at(self.button_pos(pressed), x, y)
        {
            return None; // released elsewhere — no fire (ButtonCheck)
        }
        events.push(GameEvent::SfxClicked);
        self.activate(pressed)
    }

    /// Esc inside the menu, following `DoDone`'s page ladder: key and
    /// sound configs step back to Config; Config and the flat pages go
    /// to Main (or resume the frozen game when Esc opened the menu);
    /// Main asks the quit confirm.
    pub fn on_escape(&mut self) -> Option<MenuAction> {
        match self.page {
            Page::GetKey(_) => {
                self.page = Page::ConfigKeys;
                None
            }
            Page::ConfigKeys | Page::ConfigSound => {
                self.page = Page::Config;
                None
            }
            Page::Config | Page::Credits | Page::Help | Page::HighScores | Page::NetSoon => {
                if self.from_game {
                    Some(MenuAction::ResumeGame)
                } else {
                    self.page = Page::Main;
                    None
                }
            }
            // Esc during name entry commits like Enter — losing a
            // typed name to a reflex Esc would sting.
            Page::NewHighScore => {
                self.commit_high_score();
                None
            }
            Page::Main => {
                // No process to quit on wasm — Esc idles on Main.
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.page = Page::ReallyQuit;
                }
                None
            }
            Page::ReallyQuit => {
                if self.from_game {
                    Some(MenuAction::ResumeGame)
                } else {
                    self.page = Page::Main;
                    None
                }
            }
        }
    }

    /// Enter anywhere but the main page acts like Done (`SC_RETURN`
    /// checks in every sub-state's update arm).
    pub fn on_enter(&mut self) -> Option<MenuAction> {
        match self.page {
            Page::Main | Page::ReallyQuit => None,
            _ => self.on_escape(),
        }
    }

    /// The quit plate asks "Y/N": those keys press its buttons.
    pub fn quit_key(
        &mut self,
        key: &agg_gui::event::Key,
        events: &mut Events,
    ) -> Option<MenuAction> {
        use agg_gui::event::Key::Char;
        let button = match key {
            _ if self.page != Page::ReallyQuit => return None,
            Char('y' | 'Y') => ButtonId::QuitYes,
            Char('n' | 'N') => ButtonId::QuitNo,
            _ => return None,
        };
        events.push(GameEvent::SfxClicked);
        self.activate(button)
    }

    /// `STATE_GETAKEY`: the next keypress binds (with the
    /// `CheckAndSwap` duplicate rule); Enter/Escape cancel. Returns
    /// true when the key was consumed by capture.
    pub fn capture_key(&mut self, key: &agg_gui::event::Key, events: &mut Events) -> bool {
        let Page::GetKey(action) = self.page else {
            return false;
        };
        if Bindings::assignable(key) {
            self.bindings.assign(action, key.clone());
            self.settings_dirty = true;
            events.push(GameEvent::SfxClicked);
        }
        self.page = Page::ConfigKeys;
        true
    }

    fn activate(&mut self, id: ButtonId) -> Option<MenuAction> {
        match id {
            ButtonId::StartGame => Some(MenuAction::StartGame {
                level: self.start_level,
            }),
            ButtonId::Traditional => Some(MenuAction::StartTraditional),
            ButtonId::Demo => Some(MenuAction::PlayDemo),
            ButtonId::Config => {
                self.page = Page::Config;
                None
            }
            ButtonId::Credits => {
                self.page = Page::Credits;
                None
            }
            ButtonId::Resume => Some(MenuAction::ResumeGame),
            ButtonId::EndGame | ButtonId::Quit => {
                self.page = Page::ReallyQuit;
                None
            }
            // From a running game the confirm ends THE GAME, not the
            // app (`STATE_REALLYENDGAME`: Y -> GAME OVER, N -> play).
            ButtonId::QuitYes if self.from_game => Some(MenuAction::EndGame),
            ButtonId::QuitYes => Some(MenuAction::Quit),
            ButtonId::QuitNo if self.from_game => Some(MenuAction::ResumeGame),
            ButtonId::QuitNo => {
                self.page = Page::Main;
                None
            }
            ButtonId::Done => {
                // `DoDone`'s ladder: sub-configs -> Config; Config ->
                // save + Main (or resume the frozen game).
                match self.page {
                    Page::ConfigKeys | Page::ConfigSound => {
                        self.page = Page::Config;
                        None
                    }
                    Page::Config if self.from_game => Some(MenuAction::ResumeGame),
                    _ => {
                        self.page = Page::Main;
                        None
                    }
                }
            }
            ButtonId::LevelDown => {
                self.start_level = self.start_level.saturating_sub(1);
                self.settings_dirty = true;
                None
            }
            ButtonId::LevelUp => {
                self.start_level = (self.start_level + 1).min(MAX_START_LEVEL);
                self.settings_dirty = true;
                None
            }
            ButtonId::GraphicsLeft | ButtonId::GraphicsRight => {
                self.graphics = self.graphics.other();
                self.settings_dirty = true;
                None
            }
            ButtonId::AttractLeft | ButtonId::AttractRight => {
                self.attract = !self.attract;
                self.settings_dirty = true;
                None
            }
            ButtonId::CfgKeys => {
                self.page = Page::ConfigKeys;
                None
            }
            ButtonId::CfgSound => {
                self.page = Page::ConfigSound;
                None
            }
            ButtonId::KeyLeft => {
                self.page = Page::GetKey(Binding::Left);
                None
            }
            ButtonId::KeyRight => {
                self.page = Page::GetKey(Binding::Right);
                None
            }
            ButtonId::KeyThrust => {
                self.page = Page::GetKey(Binding::Thrust);
                None
            }
            ButtonId::KeyFire => {
                self.page = Page::GetKey(Binding::Fire);
                None
            }
            ButtonId::KeyShield => {
                self.page = Page::GetKey(Binding::Shield);
                None
            }
            ButtonId::KeyBomb => {
                self.page = Page::GetKey(Binding::Bomb);
                None
            }
            ButtonId::Help => {
                // `ShowHelp`: the monitor switches to the current
                // help subject with the usual static burst.
                self.page = Page::Help;
                self.showcase.switch_to(self.cur_help);
                None
            }
            ButtonId::HelpLeft | ButtonId::HelpRight if self.page == Page::HighScores => {
                self.score_table = self.score_table.other();
                None
            }
            ButtonId::HelpLeft => {
                if self.cur_help > 0 {
                    self.cur_help -= 1;
                    self.showcase.switch_to(self.cur_help);
                }
                None
            }
            ButtonId::HelpRight => {
                if self.cur_help < crate::menu_pages::NUM_HELP_SUBJECTS - 1 {
                    self.cur_help += 1;
                    self.showcase.switch_to(self.cur_help);
                }
                None
            }
            ButtonId::ViewHigh => {
                self.page = Page::HighScores;
                None
            }
            // Net play isn't ported yet — the modern STATE_NONETPLAY.
            ButtonId::NetRock => {
                self.page = Page::NetSoon;
                None
            }
        }
    }

    /// Draw the whole page into the 640x480 screen. `fades` is the
    /// game-palette `FadeBlit` table — the original built it once at
    /// init and the start screen used it as-is.
    pub fn draw(&self, screen: &mut Frame, fades: &FadeBlits) {
        screen.blit(
            &self.backdrop,
            &self.backdrop.bounds(),
            0,
            0,
            BlitMode::Normal,
        );

        // `DrawBadGuyScreen` — right after the backdrop, every page.
        if self.graphics != Graphics::Hd
            || self.showcase.pause < crate::showcase::NUM_STATIC_UPDATES
        {
            self.showcase.draw(screen, fades);
        }

        match self.page {
            Page::Main => {}
            Page::ConfigKeys => self.draw_config_keys(screen),
            Page::GetKey(action) => self.draw_get_key(screen, action),
            Page::ConfigSound => self.draw_config_sound(screen),
            Page::Help => self.draw_help(screen),
            Page::HighScores => self.draw_high_scores(screen),
            Page::NewHighScore => self.draw_new_high_score(screen),
            Page::NetSoon => self.draw_net_soon(screen),
            Page::Config => {
                let level = self.start_level.to_string();
                // The choices stand between their arrows, which are 16 wide.
                let between = (CHOICE_ARROWS.0 + 16 + CHOICE_ARROWS.1) / 2;
                let attract = if self.attract { "On" } else { "Off" };
                let words = [
                    ("Start Level", CHOICE_NAMES, START_LEVEL_TOP, Justify::Left),
                    (&level, between, START_LEVEL_TOP, Justify::Center),
                    ("Graphics", CHOICE_NAMES, GRAPHICS_TOP, Justify::Left),
                    (
                        self.graphics.label(),
                        between,
                        GRAPHICS_TOP,
                        Justify::Center,
                    ),
                    ("Attract Mode", CHOICE_NAMES, ATTRACT_TOP, Justify::Left),
                    (attract, between, ATTRACT_TOP, Justify::Center),
                ];
                for (text, x, y, justify) in words {
                    self.font
                        .print(screen, x, y, text, justify, BlitMode::Transparent0);
                }
            }
            Page::Credits => {
                let lines = [
                    "Design & Programming:   Lars Brubaker ",
                    "         Art & Music:   Chad Max      ",
                    "  Explosions & Rocks:   Tony Bowren   ",
                    "        Lots of Help:   Scott Campbell",
                    "            Net Rock:   James C. Smith",
                    "                 DOS:   Bill Heineman ",
                    "  Businesslike Stuff:   Steven Parsons",
                ];
                self.font.print(
                    screen,
                    320,
                    245 - 17,
                    VERSION,
                    Justify::Center,
                    BlitMode::Transparent0,
                );
                for (i, line) in lines.iter().enumerate() {
                    self.font.print(
                        screen,
                        320,
                        i as i32 * 17 + 245,
                        line,
                        Justify::Center,
                        BlitMode::Transparent0,
                    );
                }
            }
            Page::ReallyQuit => {
                let prompt = if self.from_game {
                    &self.end_game
                } else {
                    &self.quit_app
                };
                screen.blit(
                    prompt,
                    &prompt.bounds(),
                    320 - prompt.width / 2,
                    240 - prompt.height / 2,
                    BlitMode::Transparent0,
                );
            }
        }

        let (cx, cy) = self.cursor;
        for &id in self.page_buttons() {
            let b = self.button(id);
            let at = self.button_pos(id);
            let down = self.pressed == Some(id) && b.contains_at(at, cx, cy);
            b.draw_at(screen, at, down);
        }
    }
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::showcase::{NUM_STATIC_UPDATES, SWITCH_PAUSE};

    #[test]
    fn click_fires_on_release_over_the_same_button() {
        let mut menu = Menu::new();
        let mut ev = Events::new();
        // Start Game button lives at (136, 244).
        menu.on_mouse_down(150, 250);
        assert!(menu.pressed.is_some());
        // Release elsewhere: no action (ButtonCheck semantics).
        assert_eq!(menu.on_mouse_up(10, 10, &mut ev), None);

        menu.on_mouse_down(150, 250);
        let action = menu.on_mouse_up(151, 251, &mut ev);
        assert_eq!(action, Some(MenuAction::StartGame { level: 0 }));
        assert!(ev.drain().next().is_some(), "click sound queued");
    }

    #[test]
    fn the_config_page_turns_attract_mode_off_and_on() {
        let mut menu = Menu::new();
        let mut ev = Events::new();
        menu.page = Page::Config;
        assert!(menu.attract);
        for (x, want) in [(435, false), (355, true)] {
            menu.settings_dirty = false;
            menu.on_mouse_down(x, ATTRACT_TOP + 5);
            assert_eq!(menu.on_mouse_up(x, ATTRACT_TOP + 5, &mut ev), None);
            assert_eq!(menu.attract, want);
            assert!(menu.settings_dirty);
        }
    }

    #[test]
    fn the_config_page_switches_between_hd_and_legacy() {
        let mut menu = Menu::new();
        let mut ev = Events::new();
        menu.page = Page::Config;
        assert_eq!(menu.graphics, Graphics::Legacy);
        for (x, want) in [(435, Graphics::Hd), (355, Graphics::Legacy)] {
            menu.settings_dirty = false;
            menu.on_mouse_down(x, GRAPHICS_TOP + 5);
            assert_eq!(menu.on_mouse_up(x, GRAPHICS_TOP + 5, &mut ev), None);
            assert_eq!(menu.graphics, want);
            assert!(menu.settings_dirty, "it is kept");
        }
        // The buttons under it moved down and still do what they did.
        menu.on_mouse_down(260, 310);
        menu.on_mouse_up(260, 310, &mut ev);
        assert_eq!(menu.page, Page::ConfigKeys);
    }

    #[test]
    fn no_two_buttons_of_a_page_overlap() {
        let mut menu = Menu::new();
        for (page, from_game) in [(Page::Config, false), (Page::Config, true)] {
            (menu.page, menu.from_game) = (page, from_game);
            let ids = menu.page_buttons();
            for (i, &a) in ids.iter().enumerate() {
                let ((x, y), size) = (menu.button_pos(a), menu.button(a).art()[0].bounds());
                for &b in &ids[i + 1..] {
                    let at = menu.button_pos(b);
                    let hit = (x..x + size.width()).any(|x| {
                        (y..y + size.height()).any(|y| menu.button(b).contains_at(at, x, y))
                    });
                    assert!(!hit, "{a:?} over {b:?}");
                }
            }
        }
    }

    #[test]
    fn traditional_has_its_own_button_beside_start_game() {
        let mut menu = Menu::new();
        let mut ev = Events::new();
        menu.on_mouse_down(350, 250);
        assert_eq!(
            menu.on_mouse_up(350, 250, &mut ev),
            Some(MenuAction::StartTraditional)
        );
        // Its label is really there, in both states.
        let button = menu.button(ButtonId::Traditional);
        let plain = menu.button(ButtonId::Credits);
        for (ours, theirs) in button.art().into_iter().zip(plain.art()) {
            assert_eq!(ours.bounds(), theirs.bounds());
            assert_ne!(ours.bits, theirs.bits);
            assert!((40..120).any(|x| ours.get(x, 12) != 0), "no label");
        }
    }

    #[test]
    fn config_page_picks_the_start_level() {
        let mut menu = Menu::new();
        let mut ev = Events::new();
        menu.on_mouse_down(350, 258); // config button? no — navigate first
        menu.page = Page::Config;
        menu.pressed = None;

        // LevelUp at (424, 244).
        menu.on_mouse_down(430, 252);
        menu.on_mouse_up(430, 252, &mut ev);
        assert_eq!(menu.start_level, 1);
        // LevelDown at (344, 244).
        menu.on_mouse_down(350, 252);
        menu.on_mouse_up(350, 252, &mut ev);
        assert_eq!(menu.start_level, 0);
        menu.on_mouse_down(350, 252);
        menu.on_mouse_up(350, 252, &mut ev);
        assert_eq!(menu.start_level, 0, "clamped at zero");
    }

    #[test]
    fn escape_walks_quit_confirm_and_resume() {
        let mut menu = Menu::new();
        assert_eq!(menu.on_escape(), None);
        assert_eq!(menu.page, Page::ReallyQuit);
        assert_eq!(menu.on_escape(), None);
        assert_eq!(menu.page, Page::Main);

        menu.show_options_from_game();
        assert_eq!(menu.on_escape(), Some(MenuAction::ResumeGame));
    }

    #[test]
    fn showcase_switches_subjects_behind_static() {
        let mut menu = Menu::new();
        let mut rand = Rand::new();
        let mut ev = Events::new();

        // First beat: the pause starts at the threshold, so a subject
        // is picked (never the current one) and the static burst
        // begins with its sound.
        menu.beat(&mut rand, &mut ev);
        let first = menu.showcase.cur;
        assert_ne!(first, 0, "first pick must differ from the initial 0");
        assert!(ev.drain().any(|e| e == GameEvent::SfxStatic));
        assert_eq!(menu.showcase.pause, 1);

        // Static frames cover updates 0..NUMSTATICUPDATES; the fade
        // ramp runs while they clear, then settles at full (0).
        for _ in 0..NUM_STATIC_UPDATES + 3 {
            menu.beat(&mut rand, &mut ev);
        }
        assert!(menu.showcase.cur_fade > 0, "fade-in should be running");
        for _ in 0..crate::palette::NUM_FADES as i32 {
            menu.beat(&mut rand, &mut ev);
        }
        assert_eq!(menu.showcase.cur_fade, 0, "fade completes");

        // At SWITCHBADGUYPAUSE the subject changes again.
        while menu.showcase.pause < SWITCH_PAUSE {
            menu.beat(&mut rand, &mut ev);
        }
        menu.beat(&mut rand, &mut ev);
        assert_ne!(menu.showcase.cur, first, "subject never repeats");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn desktop_quit_confirms_app_exit() {
        let mut menu = Menu::new();
        let mut ev = Events::new();
        assert!(menu.page_buttons().contains(&ButtonId::Quit));
        assert!(!menu.page_buttons().contains(&ButtonId::EndGame));
        let (x, y) = menu.button_pos(ButtonId::Quit);
        menu.on_mouse_down(x + 5, y + 5);
        assert_eq!(menu.on_mouse_up(x + 5, y + 5, &mut ev), None);
        assert_eq!(menu.page, Page::ReallyQuit);
        assert_eq!(
            menu.quit_key(&agg_gui::event::Key::Char('y'), &mut ev),
            Some(MenuAction::Quit)
        );
    }

    #[test]
    fn from_game_quit_confirm_ends_the_game() {
        let mut menu = Menu::new();
        let mut ev = Events::new();
        menu.show_options_from_game();
        assert!(!menu.page_buttons().contains(&ButtonId::Quit));
        let resume = menu.button_pos(ButtonId::Resume);
        let quit = menu.button_pos(ButtonId::EndGame);
        assert!(resume.0 + 162 <= quit.0);
        menu.on_mouse_down(resume.0 + 5, resume.1 + 5);
        assert_eq!(
            menu.on_mouse_up(resume.0 + 5, resume.1 + 5, &mut ev),
            Some(MenuAction::ResumeGame)
        );
        menu.on_mouse_down(quit.0 + 5, quit.1 + 5);
        assert_eq!(menu.on_mouse_up(quit.0 + 5, quit.1 + 5, &mut ev), None);
        assert_eq!(menu.page, Page::ReallyQuit);

        // No resumes play; Yes ends the current game.
        menu.on_mouse_down(350, 315); // QuitNo at (344, 310)
        assert_eq!(
            menu.on_mouse_up(350, 315, &mut ev),
            Some(MenuAction::ResumeGame)
        );
        menu.page = Page::ReallyQuit;
        menu.on_mouse_down(140, 315); // QuitYes at (136, 310)
        assert_eq!(
            menu.on_mouse_up(140, 315, &mut ev),
            Some(MenuAction::EndGame)
        );
    }

    #[test]
    fn start_palette_differs_from_game_palette() {
        let menu = Menu::new();
        let game = crate::assets::game_palette();
        assert_ne!(
            menu.palette.rgb.to_vec(),
            game.rgb.to_vec(),
            "start.png should carry its own palette"
        );
    }
}
