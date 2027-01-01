//! # Settings — the modern `Astro.cfg`
//!
//! The original persisted a binary `Astro.cfg` (key scancodes, volumes,
//! stereo/mixing flags, start level, highest level reached, high
//! scores). The port stores JSON through a platform trait: a file on
//! native, `localStorage` on wasm. Missing/corrupt data falls back to
//! the shipped defaults, exactly like `LoadConfig`.

use agg_gui::event::Key;
use serde::{Deserialize, Serialize};

use crate::input::Bindings;

/// Platform persistence: shells hand one to the game at startup.
pub trait SettingsStore {
    fn load(&self) -> Option<String>;
    fn save(&self, json: &str);
}

/// How the game's objects are drawn. Only the drawing: both play alike.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Graphics {
    /// The 1997 pictures.
    #[default]
    Legacy,
    /// 3D models at the window's resolution, for what has one so far: the
    /// player's ship (hd_ship.rs) and the asteroids (hd_rocks.rs).
    Hd,
}

impl Graphics {
    pub fn label(self) -> &'static str {
        match self {
            Graphics::Legacy => "Legacy",
            Graphics::Hd => "HD",
        }
    }

    fn from_label(label: &str) -> Self {
        match label {
            "HD" => Graphics::Hd,
            _ => Graphics::Legacy,
        }
    }

    pub(crate) fn other(self) -> Self {
        match self {
            Graphics::Legacy => Graphics::Hd,
            Graphics::Hd => Graphics::Legacy,
        }
    }
}

/// Everything the game remembers between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub key_left: String,
    pub key_right: String,
    pub key_thrust: String,
    pub key_fire: String,
    pub key_shield: String,
    pub key_bomb: String,
    pub start_level: u32,
    pub music_on: bool,
    pub sfx_on: bool,
    /// Slider fractions, 0.0 (silent) .. 1.0 (full) — the port of the
    /// dB ramps on `GlobalSetVolume`/`CStreamSoundSetVolume`.
    pub master_volume: f32,
    pub music_volume: f32,
    /// `GlobalHighScores` — 5 entries, name + score, sorted
    /// descending (`HSListInit(5,15)`; fresh slots are "EMPTY"/0).
    pub high_scores: Vec<(String, u32)>,
    /// Traditional mode's table, the same shape.
    pub traditional_scores: Vec<(String, u32)>,
    /// Touch-plate size preset ("S"/"M"/"L"/"XL").
    pub touch_size: String,
    /// [`Graphics`], by its label.
    pub graphics: String,
    /// Demos start by themselves (attract.rs).
    pub attract: bool,
}

/// The 1997 fresh-install table.
pub fn default_high_scores() -> Vec<(String, u32)> {
    vec![("EMPTY".to_string(), 0); 5]
}

/// A stored table made whole: always exactly five entries, sorted.
fn five_scores(mut scores: Vec<(String, u32)>) -> Vec<(String, u32)> {
    scores.resize(5, ("EMPTY".to_string(), 0));
    scores.sort_by_key(|e| std::cmp::Reverse(e.1));
    scores
}

impl Default for Settings {
    fn default() -> Self {
        let b = Bindings::default();
        Self {
            key_left: key_to_string(&b.left),
            key_right: key_to_string(&b.right),
            key_thrust: key_to_string(&b.thrust),
            key_fire: key_to_string(&b.fire),
            key_shield: key_to_string(&b.shield),
            key_bomb: key_to_string(&b.bomb),
            start_level: 0,
            music_on: true,
            sfx_on: true,
            master_volume: 1.0,
            music_volume: 1.0,
            high_scores: default_high_scores(),
            traditional_scores: default_high_scores(),
            touch_size: "M".to_string(),
            graphics: Graphics::default().label().to_string(),
            attract: true,
        }
    }
}

impl Settings {
    pub fn from_json(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings serialize")
    }

    pub fn bindings(&self) -> Bindings {
        let d = Bindings::default();
        Bindings {
            left: string_to_key(&self.key_left).unwrap_or(d.left),
            right: string_to_key(&self.key_right).unwrap_or(d.right),
            thrust: string_to_key(&self.key_thrust).unwrap_or(d.thrust),
            fire: string_to_key(&self.key_fire).unwrap_or(d.fire),
            shield: string_to_key(&self.key_shield).unwrap_or(d.shield),
            bomb: string_to_key(&self.key_bomb).unwrap_or(d.bomb),
        }
    }

    pub fn set_bindings(&mut self, b: &Bindings) {
        self.key_left = key_to_string(&b.left);
        self.key_right = key_to_string(&b.right);
        self.key_thrust = key_to_string(&b.thrust);
        self.key_fire = key_to_string(&b.fire);
        self.key_shield = key_to_string(&b.shield);
        self.key_bomb = key_to_string(&b.bomb);
    }
}

/// Stable string form for a bindable key. Single characters are the
/// character itself; named keys use a `@` prefix so `@Tab` can never
/// collide with a future layout's literal characters. A function key
/// is stored as `@Other:F5`, its platform name: stored bindings date
/// from when it arrived as `Key::Other("F5")`, and reading that form
/// as `Key::F(5)` keeps them working.
pub fn key_to_string(key: &Key) -> String {
    match key {
        Key::Char(' ') => "@Space".into(),
        Key::Char(c) => c.to_string(),
        Key::ArrowLeft => "@ArrowLeft".into(),
        Key::ArrowRight => "@ArrowRight".into(),
        Key::ArrowUp => "@ArrowUp".into(),
        Key::ArrowDown => "@ArrowDown".into(),
        Key::Tab => "@Tab".into(),
        Key::Backspace => "@Backspace".into(),
        Key::Delete => "@Delete".into(),
        Key::Insert => "@Insert".into(),
        Key::Home => "@Home".into(),
        Key::End => "@End".into(),
        Key::PageUp => "@PageUp".into(),
        Key::PageDown => "@PageDown".into(),
        Key::Enter => "@Enter".into(),
        Key::Escape => "@Escape".into(),
        Key::F(n) => format!("@Other:F{n}"),
        Key::Other(s) => format!("@Other:{s}"),
    }
}

pub fn string_to_key(s: &str) -> Option<Key> {
    if let Some(name) = s.strip_prefix('@') {
        return Some(match name {
            "Space" => Key::Char(' '),
            "ArrowLeft" => Key::ArrowLeft,
            "ArrowRight" => Key::ArrowRight,
            "ArrowUp" => Key::ArrowUp,
            "ArrowDown" => Key::ArrowDown,
            "Tab" => Key::Tab,
            "Backspace" => Key::Backspace,
            "Delete" => Key::Delete,
            "Insert" => Key::Insert,
            "Home" => Key::Home,
            "End" => Key::End,
            "PageUp" => Key::PageUp,
            "PageDown" => Key::PageDown,
            "Enter" => Key::Enter,
            "Escape" => Key::Escape,
            other => {
                let name = other.strip_prefix("Other:")?;
                if name.is_empty() {
                    return None;
                }
                // "F1".."F24" are the function keys, which the shells
                // deliver as `Key::F(n)`.
                Key::function_key_from_name(name).unwrap_or_else(|| Key::Other(name.to_string()))
            }
        });
    }
    let mut chars = s.chars();
    let c = chars.next()?;
    chars.next().is_none().then_some(Key::Char(c))
}

impl crate::game::Game {
    /// Attach the platform's settings store and apply what it holds
    /// (`LoadConfig` at startup; absent/corrupt data keeps defaults).
    pub fn set_settings_store(&mut self, store: Box<dyn SettingsStore>) {
        if let Some(s) = store.load().as_deref().and_then(Settings::from_json) {
            self.menu.bindings = s.bindings();
            self.menu.start_level = s.start_level.min(crate::menu::MAX_START_LEVEL);
            self.menu.master_volume = s.master_volume.clamp(0.0, 1.0);
            self.menu.music_volume = s.music_volume.clamp(0.0, 1.0);
            self.music_on = s.music_on;
            self.sfx_on = s.sfx_on;
            self.menu.high_scores = five_scores(s.high_scores);
            self.menu.traditional_scores = five_scores(s.traditional_scores);
            self.touch_size = crate::chrome::TouchSize::from_label(&s.touch_size);
            self.menu.graphics = Graphics::from_label(&s.graphics);
            self.menu.attract = s.attract;
        }
        self.settings_store = Some(store);
    }

    /// `SaveConfig` — write the current state through the store.
    pub(crate) fn save_settings(&mut self) {
        let Some(store) = self.settings_store.as_deref() else {
            return;
        };
        let mut s = Settings::default();
        s.set_bindings(&self.menu.bindings);
        s.start_level = self.menu.start_level;
        s.master_volume = self.menu.master_volume;
        s.music_volume = self.menu.music_volume;
        s.music_on = self.music_on;
        s.sfx_on = self.sfx_on;
        s.high_scores = self.menu.high_scores.clone();
        s.traditional_scores = self.menu.traditional_scores.clone();
        s.touch_size = self.touch_size.label().to_string();
        s.graphics = self.menu.graphics.label().to_string();
        s.attract = self.menu.attract;
        store.save(&s.to_json());
    }

    /// Chrome-bar toggles — persisted like every other setting.
    pub fn toggle_music(&mut self) {
        self.music_on = !self.music_on;
        self.save_settings();
    }

    pub fn toggle_sfx(&mut self) {
        self.sfx_on = !self.sfx_on;
        self.save_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Binding;

    #[test]
    fn settings_roundtrip_through_json() {
        let mut s = Settings::default();
        let mut b = s.bindings();
        b.assign(Binding::Fire, Key::Char('q'));
        b.assign(Binding::Shield, Key::ArrowDown);
        s.set_bindings(&b);
        s.start_level = 7;
        s.master_volume = 0.5;
        s.music_on = false;

        let back = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(back, s);
        let rb = back.bindings();
        assert_eq!(rb.lookup(&Key::Char('q')), Some(Binding::Fire));
        assert_eq!(rb.lookup(&Key::ArrowDown), Some(Binding::Shield));
    }

    #[test]
    fn corrupt_json_falls_back_to_defaults() {
        assert!(Settings::from_json("not json").is_none());
        // Unknown keys in stored bindings fall back per-slot.
        let s = Settings {
            key_fire: "@Other:".into(), // malformed
            ..Default::default()
        };
        assert_eq!(s.bindings().fire, Bindings::default().fire);
        // Partial JSON fills the rest with defaults (serde(default)).
        let partial = Settings::from_json(r#"{"start_level": 3}"#).unwrap();
        assert_eq!(partial.start_level, 3);
        assert!(partial.music_on && partial.attract);
        assert_eq!(partial.master_volume, 1.0);
    }

    #[test]
    fn hd_or_legacy_is_remembered() {
        for graphics in [Graphics::Legacy, Graphics::Hd] {
            let json = Settings {
                graphics: graphics.label().into(),
                ..Default::default()
            }
            .to_json();
            let read = Settings::from_json(&json).unwrap();
            assert_eq!(Graphics::from_label(&read.graphics), graphics);
        }
        // Saved before there was a choice.
        let old = Settings::from_json("{}").unwrap();
        assert_eq!(Graphics::from_label(&old.graphics), Graphics::Legacy);
    }

    #[test]
    fn every_bindable_key_roundtrips() {
        for key in [
            Key::Char('z'),
            Key::Char(' '),
            Key::Char('/'),
            Key::ArrowUp,
            Key::Tab,
            Key::PageDown,
            Key::F(5),
            Key::Other("Control".into()),
        ] {
            assert_eq!(string_to_key(&key_to_string(&key)), Some(key));
        }
    }

    #[test]
    fn a_function_key_keeps_its_stored_form() {
        // F5 used to arrive as `Key::Other("F5")` and was stored as
        // "@Other:F5"; the shells deliver `Key::F(5)` now. A stored
        // binding must load as the key that is delivered, and saving
        // must not change what is stored.
        assert_eq!(string_to_key("@Other:F5"), Some(Key::F(5)));
        assert_eq!(key_to_string(&Key::F(5)), "@Other:F5");
        let s = Settings {
            key_fire: "@Other:F12".into(),
            ..Default::default()
        };
        assert_eq!(s.bindings().lookup(&Key::F(12)), Some(Binding::Fire));
        // Only F1..F24 are function keys; any other name stays `Other`.
        assert_eq!(string_to_key("@Other:F25"), Some(Key::Other("F25".into())));
        assert_eq!(
            string_to_key("@Other:Control"),
            Some(Key::Other("Control".into()))
        );
    }
}
