//! # What a key does whatever Shift and Option make it type (modern)
//!
//! The bindings go by what a key types, so they follow the player's keyboard
//! layout. But Shift fires, and with it down `;` types `:`. So the game notes
//! what each physical key types by itself, and with Shift or Option down goes
//! by that. Going by the US layout instead is wrong for everybody else: where
//! a US keyboard has Z, a Dvorak one has `;`, and its player lost a turn to
//! whatever was on Z.

use agg_gui::event::{current_modifiers, Key};

use crate::input::{key_matches, Binding, Bindings};

/// What the physical keys of the player's keyboard type by themselves, as
/// far as they have been pressed.
#[derive(Default)]
pub(crate) struct Layout {
    typed: Vec<(String, Key)>,
}

impl Layout {
    /// What pressing or letting go of `key` is for. `code` is its physical
    /// key, and `changed` whether Shift or Option is down in the game.
    pub fn lookup(
        &mut self,
        bindings: &Bindings,
        key: &Key,
        code: Option<&str>,
        changed: bool,
    ) -> Option<Binding> {
        let modifiers = current_modifiers();
        let changed = changed || modifiers.shift || modifiers.alt;
        let (Key::Char(typed), Some(code)) = (key, code) else {
            return bindings.lookup(key);
        };
        // A Shift whose press the game missed shows in what the key types.
        if !changed && without_shift(*typed).is_none() {
            self.typed.retain(|(known, _)| known != code);
            self.typed.push((code.to_string(), key.clone()));
            return bindings.lookup(key);
        }
        if let Some((_, plain)) = self.typed.iter().find(|(known, _)| known == code) {
            return bindings.lookup(plain);
        }
        bindings
            .lookup(key)
            .or_else(|| bindings.lookup(&without_shift(*typed)?))
            .or_else(|| bindings.lookup(&us_key(code).filter(|_| self.may_be_us())?))
    }

    /// No key typed anything else than it does on a US keyboard.
    fn may_be_us(&self) -> bool {
        self.typed.iter().all(|(code, typed)| {
            let us = us_key(code);
            us.is_none_or(|us| key_matches(&us, typed))
        })
    }
}

/// What a key that types the punctuation `typed` with Shift types without, on
/// the layouts that keep the US pairs, as Dvorak and Colemak do.
fn without_shift(typed: char) -> Option<Key> {
    const PAIRS: [(char, char); 11] = [
        (':', ';'),
        ('"', '\''),
        ('<', ','),
        ('>', '.'),
        ('?', '/'),
        ('{', '['),
        ('}', ']'),
        ('|', '\\'),
        ('+', '='),
        ('_', '-'),
        ('~', '`'),
    ];
    let pair = PAIRS.iter().find(|(shifted, _)| *shifted == typed)?;
    Some(Key::Char(pair.1))
}

/// What the physical key `code` types on a US keyboard with nothing else
/// down, for the keys that type.
fn us_key(code: &str) -> Option<Key> {
    let letter = code.strip_prefix("Key").or(code.strip_prefix("Digit"));
    let typed = match code {
        "Minus" => '-',
        "Equal" => '=',
        "BracketLeft" => '[',
        "BracketRight" => ']',
        "Backslash" => '\\',
        "Semicolon" => ';',
        "Quote" => '\'',
        "Backquote" => '`',
        "Comma" => ',',
        "Period" => '.',
        "Slash" => '/',
        _ => letter?.chars().next()?.to_ascii_lowercase(),
    };
    Some(Key::Char(typed))
}
