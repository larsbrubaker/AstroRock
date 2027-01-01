//! # How to play (modern)
//!
//! Chosen under PRESS ENTER, it starts the game and says what to do while
//! it is played, one thing at a time: the key, what it does, and nothing
//! about the others. A hint goes when the player has done it, and the next
//! comes a little later. The shield and the blades wait until the ship has
//! one to use. Each offers to change its own key, for which the game stops.
//!
//! plate.rs draws them as the game's own plates.

mod plate;

use agg_gui::event::Key;

use crate::events::GameEvent;
use crate::game::{Game, Screen};
use crate::input::{key_label, Binding, Bindings};
use crate::turning;
pub(crate) use plate::Plates;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hint {
    Turn,
    Fire,
    Thrust,
    Shield,
    Blades,
}

const ON_KEYS: &[Hint] = &[
    Hint::Turn,
    Hint::Fire,
    Hint::Thrust,
    Hint::Shield,
    Hint::Blades,
];
/// A phone has no button that throws a blade.
const ON_TOUCH: &[Hint] = &[Hint::Turn, Hint::Fire, Hint::Thrust, Hint::Shield];

/// Pictures of turning each way that show the player has it: 45 degrees.
const TURNED: f32 = 4.0;
/// Beats of thrust, and of shield, that do.
const HELD: u32 = 12;
/// Beats a hint stays once it is done, and until the next one.
const PRAISE: u32 = 25;
const ADVICE: u32 = 120;
const BETWEEN: u32 = 45;

impl Hint {
    fn actions(self) -> &'static [Binding] {
        match self {
            Hint::Turn => &[Binding::Left, Binding::Right],
            Hint::Fire => &[Binding::Fire],
            Hint::Thrust => &[Binding::Thrust],
            Hint::Shield => &[Binding::Shield],
            Hint::Blades => &[Binding::Bomb],
        }
    }

    /// What it is called, and what there is to know about it.
    fn words(self, touch: bool) -> (&'static str, &'static str) {
        match self {
            Hint::Turn if touch => ("TURN", "PUSH THE STICK WHERE YOU WANT TO POINT"),
            Hint::Turn => ("TURN", "HOLD TO SWING ROUND, TAP TO AIM"),
            Hint::Fire => ("FIRE", "ONE SHOT A PRESS. BREAK A ROCK"),
            Hint::Thrust => ("THRUST", "TO STOP, TURN ROUND AND THRUST"),
            Hint::Shield => ("SHIELD", "HOLD IT AND RAM A ROCK"),
            Hint::Blades => ("BLADES", "THEY CUT THROUGH EVERYTHING"),
        }
    }
}

fn name(action: Binding) -> &'static str {
    match action {
        Binding::Left => "TURN LEFT",
        Binding::Right => "TURN RIGHT",
        Binding::Thrust => "THRUST",
        Binding::Fire => "FIRE",
        Binding::Shield => "SHIELD",
        Binding::Bomb => "BLADES",
        Binding::Start | Binding::Menu => unreachable!("not the ship's"),
    }
}

/// What can be clicked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Click {
    HowToPlay,
    ChangeKey,
}

pub(crate) struct Hints {
    steps: &'static [Hint],
    at: usize,
    /// Beats until the hint comes.
    wait: u32,
    /// Beats it still shows, once it is done.
    done: Option<u32>,
    /// What the player has done of it: pictures turned, or beats held.
    left: f32,
    right: f32,
    held: u32,
    /// The ship's heading and score a beat ago.
    heading: f32,
    score: u32,
    /// The other key the player uses for an action, if not its own.
    used: Vec<(Binding, Key)>,
    /// The actions being given a key, the next one first.
    asking: Vec<Binding>,
}

impl Hints {
    fn new(touch: bool) -> Self {
        Self {
            steps: if touch { ON_TOUCH } else { ON_KEYS },
            at: 0,
            wait: BETWEEN / 2,
            done: None,
            left: 0.0,
            right: 0.0,
            held: 0,
            heading: 0.0,
            score: 0,
            used: Vec::new(),
            asking: Vec::new(),
        }
    }

    fn touch(&self) -> bool {
        self.steps == ON_TOUCH
    }

    /// The keys to press for `action`: the one the player has been using, or
    /// else its own. Shift always fires as well.
    fn keys_for(&self, action: Binding, bindings: &Bindings) -> Vec<Key> {
        let used = self.used.iter().find(|(a, _)| *a == action);
        let key = used.map_or_else(|| bindings.key_for(action), |(_, key)| key);
        let mut keys = vec![key.clone()];
        if action == Binding::Fire {
            keys.push(Key::Other("Shift".into()));
        }
        keys
    }

    /// The player turns on the cursor keys, and has others for it.
    fn on_cursor_keys(&self, bindings: &Bindings) -> bool {
        let cursor = |key: &Key| matches!(key, Key::ArrowLeft | Key::ArrowRight);
        self.used.iter().any(|(_, key)| cursor(key)) && !cursor(&bindings.left)
    }
}

impl Game {
    /// HOW TO PLAY stands under PRESS ENTER until the first ship is launched.
    pub(crate) fn how_to_play_is_offered(&self) -> bool {
        self.how_to_play_offered && self.need_add_player && self.state == Screen::Playing
    }

    /// The hint on the screen.
    pub(crate) fn hint(&self) -> Option<Hint> {
        let hints = self.hints.as_ref()?;
        let hint = *hints.steps.get(hints.at)?;
        let ship = &self.ship;
        let usable = match hint {
            Hint::Shield => ship.num_shields > 0,
            Hint::Blades => ship.num_bombs > 0,
            _ => true,
        };
        let shows = self.state == Screen::Playing
            && !self.need_add_player
            && ship.sprite.visible
            && hints.wait == 0
            && (usable || hints.done.is_some() || !hints.asking.is_empty());
        shows.then_some(hint)
    }

    /// The game stands still while the player picks a key.
    pub(crate) fn asking_for_a_key(&self) -> bool {
        let asking = self.hints.as_ref().is_some_and(|h| !h.asking.is_empty());
        asking && self.state == Screen::Playing
    }

    pub(crate) fn hint_click(&mut self, click: Click) {
        self.events.push(GameEvent::SfxClicked);
        let hint = self.hint();
        match (click, &mut self.hints) {
            (Click::HowToPlay, _) => {
                let touch = agg_gui::input_profile::is_mobile_touch();
                self.hints = Some(Hints::new(touch));
                self.enter_pressed = true;
            }
            (Click::ChangeKey, Some(hints)) => {
                hints.asking = hint.map_or(Vec::new(), |hint| hint.actions().to_vec());
            }
            _ => {}
        }
    }

    /// A key pressed while the player is asked for one. True when it was.
    pub(crate) fn hint_key(&mut self, key: &Key, repeat: bool) -> bool {
        if !self.asking_for_a_key() {
            return false;
        }
        let Some(hints) = self.hints.as_mut().filter(|_| !repeat) else {
            return true;
        };
        if *key == Key::Escape {
            hints.asking.clear();
        } else if Bindings::assignable(key) {
            let action = hints.asking.remove(0);
            hints.used.retain(|(a, _)| *a != action);
            self.menu.bindings.assign(action, key.clone());
            self.menu.settings_dirty = true;
            self.events.push(GameEvent::SfxClicked);
            // The answer flies nothing, whatever that key did until now.
            self.held.forget_actions();
            self.keys_from_player();
        }
        true
    }

    /// See what the player did this beat.
    pub(crate) fn hint_beat(&mut self) {
        let hint = self.hint();
        let Some(hints) = &mut self.hints else {
            return;
        };
        let ship = &self.ship;
        // The short way round, whether a key or the stick turned it.
        let mut turned = turning::wrap(ship.sprite.cur_frame - hints.heading);
        if turned > turning::FRAMES / 2.0 {
            turned -= turning::FRAMES;
        }
        hints.heading = ship.sprite.cur_frame;
        let broke_a_rock = ship.score > hints.score;
        hints.score = ship.score;

        let Some(hint) = hint else {
            hints.wait = hints.wait.saturating_sub(1);
            return;
        };
        for &action in hint.actions() {
            let key = self.held.key_for(action);
            if let Some(key) = key.filter(|key| *key != Key::Other("Shift".into())) {
                hints.used.retain(|(a, _)| *a != action);
                let own = key_label(&key) == key_label(self.menu.bindings.key_for(action));
                if !own && self.menu.bindings.lookup(&key) == Some(action) {
                    hints.used.push((action, key));
                }
            }
        }
        if let Some(left) = &mut hints.done {
            *left = left.saturating_sub(1);
            if *left == 0 {
                hints.at += 1;
                hints.wait = BETWEEN;
                hints.done = None;
                (hints.left, hints.right, hints.held) = (0.0, 0.0, 0);
            }
            return;
        }
        hints.left += (-turned).max(0.0);
        hints.right += turned.max(0.0);
        let done = match hint {
            Hint::Turn => hints.left >= TURNED && hints.right >= TURNED,
            Hint::Fire => broke_a_rock && !ship.shield_on,
            Hint::Thrust => {
                hints.held += ship.thrusting as u32;
                hints.held >= HELD
            }
            Hint::Shield => {
                hints.held += ship.shield_on as u32;
                hints.held >= HELD
            }
            Hint::Blades => ship.bombs.iter().any(|blade| blade.visible),
        };
        if done {
            let advice = hint == Hint::Turn && hints.on_cursor_keys(&self.menu.bindings);
            hints.done = Some(if advice { ADVICE } else { PRAISE });
        }
    }
}

#[cfg(test)]
mod tests;
