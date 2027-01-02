//! # AstroRock Core
//!
//! Target-agnostic game core for AstroRock, a Rust port of the 1995–97
//! Win95 DirectDraw asteroids game. Every visible pixel renders through
//! agg-gui's [`DrawCtx`] — the native and WASM shells in sibling crates
//! only own the OS window/canvas, the event loop, and platform services.
//!
//! The crate is `wasm32`-clean: no `tokio`, no `winit`, no direct `wgpu`
//! calls.
//!
//! Current state: Phase 0 scaffold — a title screen proving the full
//! native + web pipeline. The game systems land phase by phase; see
//! `todo.md` at the workspace root.

pub mod assets;
mod attract;
pub mod audio;
pub mod bombers;
pub mod bombs;
mod bot;
pub mod chrome;
pub mod collide;
pub mod compose;
pub mod demo;
pub mod events;
pub mod explosion;
pub mod fastdeaths;
pub mod fixed_trig;
pub mod flow;
pub mod font;
pub mod frame;
pub mod game;
mod game_audio;
pub mod gloops;
pub mod goodies;
mod hd_blast;
pub mod hd_fleet;
pub mod hd_rocks;
pub mod hd_ship;
pub mod heartbeat;
#[cfg(test)]
mod held_keys_tests;
mod hints;
pub mod hks;
pub mod input;
pub mod intermission;
pub mod joystick;
mod keys;
mod layout;
pub mod menu;
mod menu_buttons;
pub mod menu_config;
pub mod menu_pages;
pub mod palette;
mod play_pictures;
pub mod pship;
pub mod radar;
pub mod rand;
pub mod rect;
pub mod rocks;
pub mod run_report;
pub mod sequence;
pub mod settings;
#[cfg(test)]
mod sheet_focus_tests;
mod sheets;
pub mod shots;
pub mod showcase;
mod smooth;
pub mod spawnfx;
pub mod speaker;
pub mod spikeballs;
pub mod sprite;
pub mod sprite_list;
pub mod statbar;
pub mod title_screen;
pub mod touch_input;
mod traditional;
mod turning;
pub mod virtual_frame;

use std::sync::Arc;

use agg_gui::text::Font;
use agg_gui::App;

use crate::title_screen::TitleScreen;

/// CascadiaCode bundled into the binary.
///
/// Native + WASM shells pull this via [`load_default_font`] so both targets
/// render the same glyphs without filesystem access (agg-gui's text stack
/// needs a parsed `Font` before the first paint). The original game's
/// bitmap fonts arrive with the UI port; this font covers development
/// overlays and pre-port screens.
pub const DEFAULT_FONT_BYTES: &[u8] = include_bytes!("../assets/CascadiaCode.ttf");

/// Load the default font (CascadiaCode) as an `Arc<Font>`.
pub fn load_default_font() -> Arc<Font> {
    Arc::new(Font::from_slice(DEFAULT_FONT_BYTES).expect("astrorock default font"))
}

/// Build the shared AstroRock widget tree. Both the native and WASM shells
/// call this and forward platform input into the returned [`App`].
///
/// The font isn't consumed yet — the game surface is pure indexed
/// composition; the bitmap-font UI phase will take it (and until then
/// shells keep passing it so the signature is stable).
pub fn build_astrorock_app(_font: Arc<Font>) -> App {
    build_astrorock_app_with_audio(_font, None)
}

/// Build the app with a platform audio sink (rodio native, WebAudio
/// wasm). `None` runs silent — the deterministic sim is unaffected.
pub fn build_astrorock_app_with_audio(
    _font: Arc<Font>,
    audio: Option<Box<dyn audio::AudioSink>>,
) -> App {
    build_astrorock_app_with_platform(_font, audio, None)
}

/// Build the app with an audio sink and a settings store (a JSON
/// file on native, localStorage on wasm) and no run reporter. This is
/// the builder the native shell calls.
pub fn build_astrorock_app_with_platform(
    _font: Arc<Font>,
    audio: Option<Box<dyn audio::AudioSink>>,
    settings: Option<Box<dyn settings::SettingsStore>>,
) -> App {
    build_astrorock_app_with_run_reporter(_font, audio, settings, None)
}

/// Build the app with an audio sink, a settings store and a run
/// reporter, which hears each finished run's score (the wasm shell
/// turns it into a DOM event for a host page). `None` reports nowhere.
pub fn build_astrorock_app_with_run_reporter(
    _font: Arc<Font>,
    audio: Option<Box<dyn audio::AudioSink>>,
    settings: Option<Box<dyn settings::SettingsStore>>,
    run_reporter: Option<Box<dyn run_report::RunReporter>>,
) -> App {
    build_astrorock_app_with_overlays(_font, audio, settings, run_reporter, Vec::new())
}

/// [`build_astrorock_app_with_run_reporter`] with `overlays` stacked above
/// the game: sheets a shell owns, such as the native shell's crash-report
/// prompt (the crash reporter is native-only, so the core does not depend
/// on it).
pub fn build_astrorock_app_with_overlays(
    _font: Arc<Font>,
    audio: Option<Box<dyn audio::AudioSink>>,
    settings: Option<Box<dyn settings::SettingsStore>>,
    run_reporter: Option<Box<dyn run_report::RunReporter>>,
    overlays: Vec<Box<dyn agg_gui::Widget>>,
) -> App {
    let mut screen = TitleScreen::new_with_platform(audio, settings);
    if let Some(reporter) = run_reporter {
        screen.set_run_reporter(reporter);
    }
    let mut root: Box<dyn agg_gui::Widget> = Box::new(screen);
    if !overlays.is_empty() {
        root = Box::new(sheets::GameUnderSheets::new(root, overlays));
    }
    let mut app = App::new(root);
    // Held-key tracking needs KeyUp delivery, which only reaches the
    // focused widget — focus the game surface from the first frame. A
    // sheet over the game takes the focus and hands it back (sheets.rs).
    app.focus_first();
    app
}
