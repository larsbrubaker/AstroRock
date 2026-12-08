//! # WebAssembly Shell for AstroRock
//!
//! Thinnest possible browser shim: everything platform-generic (canvas
//! sizing, wgpu/WebGL2 surface, the rAF loop, DOM pointer / wheel /
//! keyboard listeners, DPR tracking) lives in the `agg-gui-web-shell`
//! crate. This crate only boots the shared app built by
//! `astrorock-core` and supplies the browser's platform services
//! (audio, settings, the run-ended score event).

#![cfg(target_arch = "wasm32")]

mod audio;
mod score;
mod settings;

use agg_gui_web_shell::{Backend, NoHost, RedrawPolicy, WebShellConfig};
use astrorock_core::{build_astrorock_app_with_run_reporter, load_default_font};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    let config = WebShellConfig::new("astrorock-canvas")
        .with_backend(Backend::WebGl2)
        .with_device_label("astrorock-wasm")
        // The 30 Hz simulation runs continuously — paint every frame.
        .with_redraw_policy(RedrawPolicy::Continuous);
    // A failure is already on the console and in the shell's error
    // panel by the time `start` returns it; there is nothing to add.
    let _ = agg_gui_web_shell::start(config, |_init| {
        let sink = audio::WebAudio::new()
            .map(|a| Box::new(a) as Box<dyn astrorock_core::audio::AudioSink>);
        let store = Box::new(settings::LocalStorageSettings)
            as Box<dyn astrorock_core::settings::SettingsStore>;
        let reporter =
            Box::new(score::ScoreEvent) as Box<dyn astrorock_core::run_report::RunReporter>;
        let app = build_astrorock_app_with_run_reporter(
            load_default_font(),
            sink,
            Some(store),
            Some(reporter),
        );
        Ok((app, NoHost))
    });
}
