//! # Native Shell for AstroRock
//!
//! Thinnest possible desktop shim: everything platform-generic (winit
//! window + event loop, wgpu surface, input forwarding, frame painting)
//! lives in the published `agg-gui-shell` crate. This file only names
//! the window, hands over the shared app built by `astrorock-core`, and
//! threads the app-specific glue (gamepad polling) through `ShellHost`.

mod audio;
mod gamepad;
mod settings;

use agg_gui_shell::{run, Frame, ShellConfig, ShellHost};
use astrorock_core::{build_astrorock_app_with_overlays, load_default_font};

/// App-specific per-frame glue: gamepad polling rides the shell's
/// `on_frame` hook, exactly like the closure the old `native_shell`
/// wrapper called once per painted frame.
struct AstroRockHost {
    pads: gamepad::GamepadPoller,
}

impl ShellHost for AstroRockHost {
    fn on_frame(&mut self, _app: &mut agg_gui::App, _frame: &Frame) {
        self.pads.poll();
    }
}

fn main() {
    // First, so a panic anywhere after this is saved for the next start. Reports
    // go beside the settings; release builds carry the ingest key
    // (CRASH_REPORTER_KEY, the release workflow's secret), other builds keep
    // reports but never send them.
    let reporter = crash_report::install(crash_report::Config::new(
        env!("CARGO_PKG_VERSION"),
        option_env!("CRASH_REPORTER_KEY"),
        settings::default_dir(),
    ));
    let sink =
        audio::RodioAudio::new().map(|a| Box::new(a) as Box<dyn astrorock_core::audio::AudioSink>);
    if sink.is_none() {
        eprintln!("audio: no output device — running silent");
    }
    let store =
        Box::new(settings::FileSettings::new()) as Box<dyn astrorock_core::settings::SettingsStore>;
    let font = load_default_font();
    // Reports a previous run left: send them, or ask once (the answer is remembered).
    let mut overlays = Vec::new();
    match reporter.next_step() {
        crash_report::NextStep::Send => reporter.send_pending(),
        crash_report::NextStep::Ask(count) => overlays.push(crash_report::prompt::sheet(
            &reporter,
            "AstroRock",
            count,
            std::sync::Arc::clone(&font),
        )),
        crash_report::NextStep::Nothing => {}
    }
    let app = build_astrorock_app_with_overlays(font, sink, Some(store), None, overlays);

    let config = ShellConfig::new("AstroRock")
        // The original game runs 640x480; give the dev window a little
        // headroom. The in-game surface stays 640x480 regardless.
        .with_logical_size(960.0, 720.0)
        .with_device_label("astrorock-native");

    if let Err(err) = run(config, move |_init| {
        Ok((
            app,
            AstroRockHost {
                pads: gamepad::GamepadPoller::new(),
            },
        ))
    }) {
        eprintln!("astrorock-native: {err}");
        std::process::exit(1);
    }
}
