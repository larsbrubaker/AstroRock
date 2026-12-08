//! # Wasm run reporter — the `gfg:score` DOM event
//!
//! When a run ends (GAME OVER appears) the page hears about it:
//!
//! ```js
//! window.dispatchEvent(new CustomEvent('gfg:score', {
//!     detail: { board: 'score', score: 12345 },
//! }))
//! ```
//!
//! If the score rose under GAME OVER, a second event carries the
//! higher, final score as the game leaves that screen (see
//! `astrorock_core::run_report`). A page that hosts the game can listen
//! and keep a scoreboard. Where nobody listens (GitHub Pages) the event
//! goes nowhere. The game makes no network call and knows no site.

use astrorock_core::run_report::RunReporter;
use wasm_bindgen::JsValue;

/// The event a host page listens for.
const EVENT_NAME: &str = "gfg:score";
/// The scoreboard this game's score belongs on.
const BOARD: &str = "score";

pub struct ScoreEvent;

impl RunReporter for ScoreEvent {
    fn run_ended(&mut self, score: u32) {
        // A browser that refuses any step just doesn't hear the score.
        let _ = dispatch(score);
    }
}

fn dispatch(score: u32) -> Result<(), JsValue> {
    let Some(window) = web_sys::window() else {
        return Ok(());
    };
    let detail = js_sys::Object::new();
    js_sys::Reflect::set(&detail, &"board".into(), &BOARD.into())?;
    js_sys::Reflect::set(&detail, &"score".into(), &JsValue::from(score))?;
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&detail);
    let event = web_sys::CustomEvent::new_with_event_init_dict(EVENT_NAME, &init)?;
    window.dispatch_event(&event)?;
    Ok(())
}
