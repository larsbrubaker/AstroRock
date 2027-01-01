//! # Key bindings — who does what on the keyboard
//!
//! The original's shipped `Astro.cfg` defaults (StartScreen.cpp
//! `LoadConfig` fallback): Z/X rotate, N thrust, Space shield, M fire,
//! H bomb — remappable through the Config Controls screen exactly like
//! `STATE_CONFIG_KEYS`/`STATE_GETAKEY`. On top of the six primaries, a
//! fixed layer of classic alternates (arrows, `/` thrust, Shift fire,
//! S shield, B bomb) stays live unless one of those keys has been
//! claimed as a primary for a different action.

use agg_gui::event::Key;

/// The game actions a key can map to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Left,
    Right,
    Thrust,
    Fire,
    Shield,
    Bomb,
    Start,
    /// Escape — menu navigation / in-game options.
    Menu,
}

/// The six remappable actions, in the original's config-screen order
/// (left column top-to-bottom, then right column).
pub const REMAPPABLE: [Binding; 6] = [
    Binding::Left,
    Binding::Fire,
    Binding::Thrust,
    Binding::Right,
    Binding::Bomb,
    Binding::Shield,
];

/// The ship's controls this beat: from the player's [`HeldKeys`], or from
/// whoever flies a demo.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeysHeld {
    pub left: bool,
    pub right: bool,
    pub thrust: bool,
    pub shield: bool,
    pub fire: bool,
    pub bomb: bool,
}

/// A key the player has down.
struct Held {
    /// Which key it is, where the shell knows (`agg_gui::event::physical_key`).
    code: Option<String>,
    /// What it typed when it was pressed. Shift, which fires, and Option can
    /// change that while it is down.
    key: Key,
    /// What it did when it was pressed.
    binding: Option<Binding>,
}

impl Held {
    fn is(&self, key: &Key, code: Option<&str>) -> bool {
        match (&self.code, code) {
            (Some(held), Some(code)) => held == code,
            _ => key_matches(&self.key, key),
        }
    }
}

/// The keys the player has down, the newest last.
///
/// A release can go missing, or without a physical key arrive as another
/// one, and a ship that turns or burns by itself is worse than one that has
/// to be told again. So whenever it is unclear what was let go, everything is.
#[derive(Default)]
pub struct HeldKeys {
    down: Vec<Held>,
    /// The newest of them, while the system repeats it.
    repeating: Option<Repeating>,
}

/// The system repeats the newest key for as long as it is down.
struct Repeating {
    key: Key,
    code: Option<String>,
    last_ms: u64,
    /// The longest time between two repeats, once there were two.
    gap_ms: Option<u64>,
}

/// A repeat this late may still be a hitch.
const LATE_MS: u64 = 500;
/// As is one that takes this many times as long as those before it.
const LATE_GAPS: u64 = 4;

impl HeldKeys {
    /// Let go of a key that stopped repeating with nothing else pressed: its
    /// release was lost. Should it be down after all, its next repeat presses
    /// it again.
    pub fn release_silent(&mut self, now_ms: u64) {
        let silent = self.repeating.take_if(|r| {
            let late = |gap: u64| LATE_MS.max(gap * LATE_GAPS);
            r.gap_ms
                .is_some_and(|gap| now_ms.saturating_sub(r.last_ms) > late(gap))
        });
        if let Some(Repeating { key, code, .. }) = silent {
            self.down.retain(|held| !held.is(&key, code.as_deref()));
        }
    }

    /// No Shift is down, whatever became of their releases. With both down a
    /// browser on a Mac reports the first one let go as pressed again.
    pub fn release_shift(&mut self) {
        let shift = |key: &Key| matches!(key, Key::Other(name) if name == "Shift");
        self.down.retain(|held| !shift(&held.key));
    }

    pub fn press(&mut self, key: &Key, code: Option<&str>, binding: Option<Binding>, now_ms: u64) {
        if self.is_down(key, code) {
            self.repeating = Some(match self.repeating.take() {
                Some(r) if r.code.as_deref() == code && key_matches(&r.key, key) => {
                    let gap = now_ms.saturating_sub(r.last_ms);
                    Repeating {
                        last_ms: now_ms,
                        gap_ms: Some(r.gap_ms.unwrap_or(0).max(gap)),
                        ..r
                    }
                }
                _ => Repeating {
                    key: key.clone(),
                    code: code.map(str::to_string),
                    last_ms: now_ms,
                    gap_ms: None,
                },
            });
        } else {
            self.repeating = None;
            self.down.push(Held {
                code: code.map(str::to_string),
                key: key.clone(),
                binding,
            });
        }
    }

    pub fn release(&mut self, key: &Key, code: Option<&str>, binding: Option<Binding>) {
        self.repeating = None;
        // macOS never reports a key let go while Command is down.
        let command = matches!(key, Key::Other(name) if name == "Meta" || name == "Super");
        // Shift or Option can change a key's character while it is down:
        // pressed as `/`, released as `?`.
        let found = self
            .down
            .iter()
            .position(|held| held.is(key, code))
            .or_else(|| {
                self.down.iter().position(|held| {
                    held.code.is_none() && held.binding.is_some() && held.binding == binding
                })
            });
        match found {
            Some(i) if !command => {
                self.down.remove(i);
            }
            // A key whose press went elsewhere: the others are still down.
            None if code.is_some() && !command => {}
            _ => self.down.clear(),
        }
    }

    /// Down already: pressing it again is the keyboard repeating it.
    pub fn is_down(&self, key: &Key, code: Option<&str>) -> bool {
        self.down.iter().any(|held| held.is(key, code))
    }

    /// Shift or Option is down.
    pub(crate) fn changes_what_keys_type(&self) -> bool {
        let changes =
            |key: &Key| matches!(key, Key::Other(name) if name == "Shift" || name == "Alt");
        self.down.iter().any(|held| changes(&held.key))
    }

    /// Whether the key that is known as `key` is down.
    pub(crate) fn is_down_as(&self, key: &Key) -> bool {
        let label = key_label(key);
        self.down.iter().any(|held| key_label(&held.key) == label)
    }

    /// The key the player holds for `action`.
    pub(crate) fn key_for(&self, action: Binding) -> Option<Key> {
        let mut down = self.down.iter().rev();
        let held = down.find(|held| held.binding == Some(action));
        held.map(|held| held.key.clone())
    }

    /// The keys that are down do nothing until they are pressed again.
    pub(crate) fn forget_actions(&mut self) {
        for held in &mut self.down {
            held.binding = None;
        }
    }

    pub fn release_all(&mut self) {
        self.repeating = None;
        self.down.clear();
    }

    /// What the held keys ask of the ship. Of the two turns the newer one
    /// counts (modern): fingers changing direction overlap, and in 1997 the
    /// ship stood still meanwhile.
    pub fn actions(&self) -> KeysHeld {
        let held = |action| self.down.iter().any(|held| held.binding == Some(action));
        let is_turn = |b: &Binding| matches!(b, Binding::Left | Binding::Right);
        let mut newest_first = self.down.iter().rev().filter_map(|held| held.binding);
        let turn = newest_first.find(is_turn);
        KeysHeld {
            left: turn == Some(Binding::Left),
            right: turn == Some(Binding::Right),
            thrust: held(Binding::Thrust),
            shield: held(Binding::Shield),
            fire: held(Binding::Fire),
            bomb: held(Binding::Bomb),
        }
    }
}

/// Presses since the last beat (modern). The game looks at the keys once a
/// beat, and a quick finger fits a press, or a release and a press, between.
#[derive(Default)]
pub(crate) struct Taps {
    pressed: Vec<Binding>,
    /// What the last beat was told.
    told: KeysHeld,
}

impl Taps {
    pub fn pressed(&mut self, action: Binding) {
        if !self.pressed.contains(&action) {
            self.pressed.push(action);
        }
    }

    /// Nobody is flying by these keys.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// What one beat is to go by, with `held` down now.
    pub fn beat(&mut self, held: KeysHeld) -> KeysHeld {
        let pressed = std::mem::take(&mut self.pressed);
        let tapped = |action| pressed.contains(&action);
        // These go off once a press: pressed again, the beat before the press
        // has to see them up.
        let mut once = |action, held: bool, told: bool| {
            if tapped(action) && told {
                self.pressed.push(action);
                return false;
            }
            held || tapped(action)
        };
        let fire = once(Binding::Fire, held.fire, self.told.fire);
        let bomb = once(Binding::Bomb, held.bomb, self.told.bomb);
        self.told = KeysHeld {
            thrust: held.thrust || tapped(Binding::Thrust),
            shield: held.shield || tapped(Binding::Shield),
            fire,
            bomb,
            ..held
        };
        self.told
    }
}

/// The classic alternates — active unless their key is claimed as a
/// primary for a DIFFERENT action (rebinding wins, like the original's
/// single `KeyArray` scan honoring only the `Global*Key` slots).
const ALTERNATES: [(&Key, Binding); 8] = [
    (&Key::ArrowLeft, Binding::Left),
    (&Key::ArrowRight, Binding::Right),
    (&Key::Char('/'), Binding::Thrust),
    (&Key::Char('?'), Binding::Thrust),
    (&Key::ArrowUp, Binding::Thrust),
    (&Key::Char('s'), Binding::Shield),
    (&Key::Char('b'), Binding::Bomb),
    (&Key::Char(' '), Binding::Shield),
];

/// What is printed on `key`.
pub(crate) fn key_label(key: &Key) -> String {
    match key {
        // With Shift down.
        Key::Char('?') => "/".to_string(),
        Key::Char(' ') => "SPACE".to_string(),
        Key::Char(c) => c.to_uppercase().to_string(),
        Key::ArrowLeft => "LEFT".into(),
        Key::ArrowRight => "RIGHT".into(),
        Key::ArrowUp => "UP".into(),
        Key::ArrowDown => "DOWN".into(),
        Key::Tab => "TAB".into(),
        Key::Backspace => "BKSP".into(),
        Key::Delete => "DEL".into(),
        Key::Insert => "INS".into(),
        Key::Home => "HOME".into(),
        Key::End => "END".into(),
        Key::PageUp => "PGUP".into(),
        Key::PageDown => "PGDN".into(),
        Key::Enter => "ENTER".into(),
        Key::Escape => "ESC".into(),
        Key::F(n) => format!("F{n}"),
        Key::Other(s) => s.to_uppercase(),
    }
}

/// Case-insensitive key equality (Char keys arrive shifted).
pub(crate) fn key_matches(a: &Key, b: &Key) -> bool {
    match (a, b) {
        (Key::Char(x), Key::Char(y)) => x.eq_ignore_ascii_case(y),
        _ => a == b,
    }
}

/// The remappable bindings: one primary key per action
/// (`GlobalLeftKey` .. `GlobalBombKey`).
#[derive(Clone, Debug, PartialEq)]
pub struct Bindings {
    pub left: Key,
    pub right: Key,
    pub thrust: Key,
    pub fire: Key,
    pub shield: Key,
    pub bomb: Key,
}

impl Default for Bindings {
    /// The shipped `Astro.cfg` defaults.
    fn default() -> Self {
        Self {
            left: Key::Char('z'),
            right: Key::Char('x'),
            thrust: Key::Char('n'),
            fire: Key::Char('m'),
            shield: Key::Char(' '),
            bomb: Key::Char('h'),
        }
    }
}

impl Bindings {
    pub fn key_for(&self, action: Binding) -> &Key {
        match action {
            Binding::Left => &self.left,
            Binding::Right => &self.right,
            Binding::Thrust => &self.thrust,
            Binding::Fire => &self.fire,
            Binding::Shield => &self.shield,
            Binding::Bomb => &self.bomb,
            Binding::Start | Binding::Menu => unreachable!("not remappable"),
        }
    }

    fn key_for_mut(&mut self, action: Binding) -> &mut Key {
        match action {
            Binding::Left => &mut self.left,
            Binding::Right => &mut self.right,
            Binding::Thrust => &mut self.thrust,
            Binding::Fire => &mut self.fire,
            Binding::Shield => &mut self.shield,
            Binding::Bomb => &mut self.bomb,
            Binding::Start | Binding::Menu => unreachable!("not remappable"),
        }
    }

    /// The action bound to `key`, if any. Primaries first; the
    /// alternate layer only answers when its key isn't a primary of
    /// some other action. Enter/Escape are hardwired, exactly like
    /// `SC_RETURN`/`SC_ESCAPE` in the original.
    pub fn lookup(&self, key: &Key) -> Option<Binding> {
        match key {
            Key::Enter => return Some(Binding::Start),
            Key::Escape => return Some(Binding::Menu),
            Key::Other(name) if name == "Shift" => return Some(Binding::Fire),
            _ => {}
        }
        for action in REMAPPABLE {
            if key_matches(self.key_for(action), key) {
                return Some(action);
            }
        }
        for (alt, action) in ALTERNATES {
            if key_matches(alt, key)
                && !REMAPPABLE
                    .iter()
                    .any(|&other| other != action && key_matches(self.key_for(other), key))
            {
                return Some(action);
            }
        }
        None
    }

    /// `STATE_GETAKEY` assignment with the `CheckAndSwap` rule: if the
    /// new key is already the primary of another action, that action
    /// inherits this action's old key — no dead slots, ever.
    pub fn assign(&mut self, action: Binding, key: Key) {
        let key = match key {
            Key::Char(c) => Key::Char(c.to_ascii_lowercase()),
            k => k,
        };
        let old = self.key_for(action).clone();
        for other in REMAPPABLE {
            if other != action && key_matches(self.key_for(other), &key) {
                *self.key_for_mut(other) = old.clone();
            }
        }
        *self.key_for_mut(action) = key;
    }

    /// The config screen's `PrintKeyUsed` label for an action's key.
    pub fn key_name(&self, action: Binding) -> String {
        format!("'{}'", key_label(self.key_for(action)))
    }

    /// A key is usable as a primary if the platform can deliver it
    /// and it isn't one of the hardwired system keys.
    pub fn assignable(key: &Key) -> bool {
        !matches!(key, Key::Enter | Key::Escape)
            && !matches!(key, Key::Other(name) if name == "Shift")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_match_the_shipped_defaults() {
        // Z/X rotate, N and / thrust, M and Shift fire, Space shield,
        // H bomb (Astro.cfg defaults + classic alternates).
        let b = Bindings::default();
        assert_eq!(b.lookup(&Key::Char('z')), Some(Binding::Left));
        assert_eq!(b.lookup(&Key::Char('Z')), Some(Binding::Left));
        assert_eq!(b.lookup(&Key::ArrowLeft), Some(Binding::Left));
        assert_eq!(b.lookup(&Key::Char('x')), Some(Binding::Right));
        assert_eq!(b.lookup(&Key::Char('n')), Some(Binding::Thrust));
        assert_eq!(b.lookup(&Key::Char('/')), Some(Binding::Thrust));
        assert_eq!(b.lookup(&Key::ArrowUp), Some(Binding::Thrust));
        assert_eq!(b.lookup(&Key::Char('m')), Some(Binding::Fire));
        assert_eq!(b.lookup(&Key::Other("Shift".into())), Some(Binding::Fire));
        assert_eq!(b.lookup(&Key::Char(' ')), Some(Binding::Shield));
        assert_eq!(b.lookup(&Key::Char('s')), Some(Binding::Shield));
        assert_eq!(b.lookup(&Key::Char('h')), Some(Binding::Bomb));
        assert_eq!(b.lookup(&Key::Char('b')), Some(Binding::Bomb));
        assert_eq!(b.lookup(&Key::Enter), Some(Binding::Start));
        assert_eq!(b.lookup(&Key::Escape), Some(Binding::Menu));
    }

    #[test]
    fn assign_swaps_like_check_and_swap() {
        let mut b = Bindings::default();
        // Bind fire to Z (left's key): left inherits fire's old M.
        b.assign(Binding::Fire, Key::Char('z'));
        assert_eq!(b.lookup(&Key::Char('z')), Some(Binding::Fire));
        assert_eq!(b.lookup(&Key::Char('m')), Some(Binding::Left));
        assert_eq!(b.key_name(Binding::Fire), "'Z'");
        assert_eq!(b.key_name(Binding::Left), "'M'");
    }

    #[test]
    fn rebinding_shadows_the_alternate_layer() {
        let mut b = Bindings::default();
        // Claim S (default shield alternate) as the fire primary: it
        // must now fire, not shield.
        b.assign(Binding::Fire, Key::Char('s'));
        assert_eq!(b.lookup(&Key::Char('s')), Some(Binding::Fire));
        // Other alternates stay live.
        assert_eq!(b.lookup(&Key::Char('/')), Some(Binding::Thrust));
        // Uppercase capture normalizes.
        b.assign(Binding::Bomb, Key::Char('Q'));
        assert_eq!(b.lookup(&Key::Char('q')), Some(Binding::Bomb));
        assert_eq!(b.key_name(Binding::Bomb), "'Q'");
    }

    #[test]
    fn hardwired_keys_are_not_assignable() {
        assert!(!Bindings::assignable(&Key::Enter));
        assert!(!Bindings::assignable(&Key::Escape));
        assert!(!Bindings::assignable(&Key::Other("Shift".into())));
        assert!(Bindings::assignable(&Key::Char('q')));
        assert!(Bindings::assignable(&Key::ArrowDown));
    }

    #[test]
    fn a_function_key_binds_and_is_named_by_its_cap() {
        // The shells deliver F5 as `Key::F(5)`.
        let mut b = Bindings::default();
        assert!(Bindings::assignable(&Key::F(5)));
        b.assign(Binding::Bomb, Key::F(5));
        assert_eq!(b.lookup(&Key::F(5)), Some(Binding::Bomb));
        assert_eq!(b.key_name(Binding::Bomb), "'F5'");
    }
}
