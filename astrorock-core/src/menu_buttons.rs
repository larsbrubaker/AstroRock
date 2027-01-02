//! # The start screen's buttons
//!
//! The shipped two-state bitmaps at their 1997 coordinates, which of them
//! each page shows, and where a page moves them. What a click does is in
//! menu.rs (`activate`).

use crate::assets;
use crate::font::{Font, Justify};
use crate::frame::{BlitMode, Frame};
use crate::menu::{Menu, Page};
use crate::palette::Palette;
use crate::rect::Rect;

/// The main page's rows, 35 apart. They were 40 apart from 232, and sat too
/// high in the window (modern).
const MAIN_ROWS: [i32; 5] = [244, 279, 314, 349, 386];

/// The config page's rows: Start Level, which was at 254, and two modern
/// ones under it.
pub(crate) const START_LEVEL_TOP: i32 = 244;
pub(crate) const GRAPHICS_TOP: i32 = 263;
pub(crate) const ATTRACT_TOP: i32 = 282;
/// Where their names start, and their arrows, with room for "Legacy" between.
pub(crate) const CHOICE_NAMES: i32 = 210;
pub(crate) const CHOICE_ARROWS: (i32, i32) = (344, 424);

pub(crate) struct Button {
    up: Frame,
    down: Frame,
    x: i32,
    y: i32,
    pub(crate) id: ButtonId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ButtonId {
    StartGame,
    Traditional,
    NetRock,
    ViewHigh,
    Credits,
    Config,
    Help,
    Quit,
    EndGame,
    Resume,
    Demo,
    Done,
    LevelDown,
    LevelUp,
    GraphicsLeft,
    GraphicsRight,
    AttractLeft,
    AttractRight,
    CfgKeys,
    CfgSound,
    QuitYes,
    QuitNo,
    /// The Config Controls key rows (`SetTurnLeftKey` ..).
    KeyLeft,
    KeyRight,
    KeyThrust,
    KeyFire,
    KeyShield,
    KeyBomb,
    /// Help-page subject pager (`HelpLeft`/`HelpRight`).
    HelpLeft,
    HelpRight,
}

impl Button {
    fn new(art: [&[u8]; 2], x: i32, y: i32, id: ButtonId) -> Self {
        Self {
            up: assets::frame_from_indexed_png(art[0]),
            down: assets::frame_from_indexed_png(art[1]),
            x,
            y,
            id,
        }
    }

    /// Set new labels in the original two-state lettering. Use only isolated
    /// letters (the T and A in START, for example, share a column).
    fn labeled(label: &str, x: i32, y: i32, id: ButtonId) -> Self {
        let mut button = Self::new(assets::CRED_PNG, x, y, id);
        for (state, art) in [&mut button.up, &mut button.down].into_iter().enumerate() {
            let mut line = Frame::new(art.width, art.height);
            let mut pen = 0;
            for ch in label.chars() {
                let (png, index) = match ch {
                    ' ' => {
                        pen += 5;
                        continue;
                    }
                    'A' => (assets::STRGM_PNG, 4),
                    'D' => (assets::CRED_PNG, 3),
                    'E' => (assets::CRED_PNG, 2),
                    'G' => (assets::STRGM_PNG, 3),
                    'I' => (assets::CRED_PNG, 4),
                    'L' => (assets::HELP_PNG, 2),
                    'M' => (assets::STRGM_PNG, 5),
                    'N' => (assets::CONFIG_PNG, 2),
                    'O' => (assets::CONFIG_PNG, 1),
                    'P' => (assets::HELP_PNG, 3),
                    'Q' => (assets::QUIT_PNG, 0),
                    'R' => (assets::CRED_PNG, 1),
                    'S' => (assets::CRED_PNG, 6),
                    'T' => (assets::CRED_PNG, 5),
                    'U' => (assets::QUIT_PNG, 1),
                    _ => panic!("missing button letter {ch}"),
                };
                let source = assets::frame_from_indexed_png(png[state]);
                let at = letter_rects(&source)[index];
                line.blit(&source, &at, pen, at.top, BlitMode::Normal);
                pen += at.right - at.left + 1;
            }
            let width = pen - 1;
            assert!(width <= art.width - 12);
            art.erase(&Rect::new(6, 4, art.width - 6, art.height - 4));
            art.blit(
                &line,
                &Rect::new(0, 0, width, line.height),
                (art.width - width) / 2,
                0,
                BlitMode::Transparent0,
            );
        }
        button
    }

    /// The up and down art.
    #[cfg(test)]
    pub(crate) fn art(&self) -> [&Frame; 2] {
        [&self.up, &self.down]
    }

    pub(crate) fn contains_at(&self, at: (i32, i32), x: i32, y: i32) -> bool {
        x >= at.0 && x < at.0 + self.up.width && y >= at.1 && y < at.1 + self.up.height
    }

    pub(crate) fn draw_at(&self, screen: &mut Frame, at: (i32, i32), pressed: bool) {
        let art = if pressed { &self.down } else { &self.up };
        screen.blit(art, &art.bounds(), at.0, at.1, BlitMode::Transparent0);
    }
}

/// The box around each letter on a button, left to right.
fn letter_rects(art: &Frame) -> Vec<Rect> {
    let (top, bottom) = (4, art.height - 4);
    let mut letters = Vec::new();
    let mut start = None;
    for x in 6..art.width - 5 {
        let ink = x < art.width - 6 && (top..bottom).any(|y| art.get(x, y) != 0);
        match (ink, start) {
            (true, None) => start = Some(x),
            (false, Some(left)) => {
                letters.push(Rect::new(left, top, x, bottom));
                start = None;
            }
            _ => {}
        }
    }
    letters
}

/// Keep the original red border and stretch its center to fit each question.
pub(crate) fn confirmation(palette: &Palette, font: &Font, text: &str) -> Frame {
    let source = assets::frame_from_indexed_png(assets::REALLYQ_PNG);
    let mut art = Frame::new(font.width_of(text) + 28, source.height);
    let (r, g, b) = assets::game_palette().color(assets::remap_table(assets::TRANSRED_PAL)[0]);
    let red = palette.get_color_index(r.into(), g.into(), b.into());
    for y in 0..art.height {
        for x in 0..art.width {
            let sx = if x < 8 {
                x
            } else if x >= art.width - 8 {
                source.width - (art.width - x)
            } else {
                8
            };
            let pixel = source.get(sx, y);
            art.pset(x, y, if pixel == 1 { red } else { pixel });
        }
    }
    let (x, y) = (art.width / 2, (art.height - font.height()) / 2);
    font.print(
        &mut art,
        x,
        y,
        text,
        Justify::Center,
        BlitMode::Transparent0,
    );
    art
}

/// Every button on every page.
pub(crate) fn all_buttons() -> Vec<Button> {
    // The shipped coordinates from StartScreenInit, but for the rows at the
    // top of this file.
    vec![
        Button::new(assets::STRGM_PNG, 136, MAIN_ROWS[0], ButtonId::StartGame),
        Button::labeled("TRADITIONAL", 344, MAIN_ROWS[0], ButtonId::Traditional),
        Button::new(assets::NETR_PNG, 136, MAIN_ROWS[1], ButtonId::NetRock),
        Button::new(assets::VHIGH_PNG, 136, MAIN_ROWS[2], ButtonId::ViewHigh),
        Button::new(assets::CRED_PNG, 136, MAIN_ROWS[3], ButtonId::Credits),
        Button::new(assets::CONFIG_PNG, 344, MAIN_ROWS[1], ButtonId::Config),
        Button::new(assets::HELP_PNG, 344, MAIN_ROWS[2], ButtonId::Help),
        Button::labeled("QUIT APP", 344, MAIN_ROWS[3], ButtonId::Quit),
        Button::labeled("RESUME", 136, 370, ButtonId::Resume),
        Button::labeled("END GAME", 344, 370, ButtonId::EndGame),
        Button::new(assets::DEMO_PNG, 295, MAIN_ROWS[4], ButtonId::Demo),
        Button::new(assets::DONE_PNG, 245, 370, ButtonId::Done),
        Button::new(
            assets::BUTTONL_PNG,
            350,
            START_LEVEL_TOP,
            ButtonId::LevelDown,
        ),
        Button::new(
            assets::BUTTONR_PNG,
            CHOICE_ARROWS.1,
            START_LEVEL_TOP,
            ButtonId::LevelUp,
        ),
        Button::new(
            assets::BUTTONL_PNG,
            CHOICE_ARROWS.0,
            GRAPHICS_TOP,
            ButtonId::GraphicsLeft,
        ),
        Button::new(
            assets::BUTTONR_PNG,
            CHOICE_ARROWS.1,
            GRAPHICS_TOP,
            ButtonId::GraphicsRight,
        ),
        Button::new(
            assets::BUTTONL_PNG,
            CHOICE_ARROWS.0,
            ATTRACT_TOP,
            ButtonId::AttractLeft,
        ),
        Button::new(
            assets::BUTTONR_PNG,
            CHOICE_ARROWS.1,
            ATTRACT_TOP,
            ButtonId::AttractRight,
        ),
        Button::new(assets::CFGKEYS_PNG, 245, 284, ButtonId::CfgKeys),
        Button::new(assets::CFGSND_PNG, 245, 324, ButtonId::CfgSound),
        Button::new(assets::YES_PNG, 136, 310, ButtonId::QuitYes),
        Button::new(assets::NO_PNG, 344, 310, ButtonId::QuitNo),
        // Config Controls rows: CONFIGTOP 242 + CONFIGSKIP 30 per
        // row; left column x=136, right column x=344.
        Button::new(assets::TURNL_PNG, 136, 272, ButtonId::KeyLeft),
        Button::new(assets::FIREBTN_PNG, 136, 302, ButtonId::KeyFire),
        Button::new(assets::THRUSTBTN_PNG, 136, 332, ButtonId::KeyThrust),
        Button::new(assets::TURNR_PNG, 344, 272, ButtonId::KeyRight),
        Button::new(assets::BLADE_PNG, 344, 302, ButtonId::KeyBomb),
        Button::new(assets::SHIELDBTN_PNG, 344, 332, ButtonId::KeyShield),
        // Help pager at (218/418, HELPTOP + 5).
        Button::new(assets::BUTTONL_PNG, 218, 375, ButtonId::HelpLeft),
        Button::new(assets::BUTTONR_PNG, 418, 375, ButtonId::HelpRight),
    ]
}

impl Menu {
    /// Which buttons live on the current page. On wasm there is no
    /// process to quit, so Quit disappears from the main page (and
    /// Credits recenters via `button_pos`).
    pub(crate) fn page_buttons(&self) -> &'static [ButtonId] {
        match self.page {
            #[cfg(target_arch = "wasm32")]
            Page::Main => &[
                ButtonId::StartGame,
                ButtonId::Traditional,
                ButtonId::NetRock,
                ButtonId::ViewHigh,
                ButtonId::Credits,
                ButtonId::Config,
                ButtonId::Help,
                ButtonId::Demo,
            ],
            #[cfg(not(target_arch = "wasm32"))]
            Page::Main => &[
                ButtonId::StartGame,
                ButtonId::Traditional,
                ButtonId::NetRock,
                ButtonId::ViewHigh,
                ButtonId::Credits,
                ButtonId::Config,
                ButtonId::Help,
                ButtonId::Quit,
                ButtonId::Demo,
            ],
            Page::Config if self.from_game => &[
                ButtonId::LevelDown,
                ButtonId::LevelUp,
                ButtonId::GraphicsLeft,
                ButtonId::GraphicsRight,
                ButtonId::AttractLeft,
                ButtonId::AttractRight,
                ButtonId::CfgKeys,
                ButtonId::CfgSound,
                ButtonId::Resume,
                ButtonId::EndGame,
            ],
            Page::Config => &[
                ButtonId::LevelDown,
                ButtonId::LevelUp,
                ButtonId::GraphicsLeft,
                ButtonId::GraphicsRight,
                ButtonId::AttractLeft,
                ButtonId::AttractRight,
                ButtonId::CfgKeys,
                ButtonId::CfgSound,
                ButtonId::Done,
            ],
            Page::ConfigKeys => &[
                ButtonId::KeyLeft,
                ButtonId::KeyFire,
                ButtonId::KeyThrust,
                ButtonId::KeyRight,
                ButtonId::KeyBomb,
                ButtonId::KeyShield,
                ButtonId::Done,
            ],
            // `STATE_GETAKEY` shows only the prompt; `STATE_CONFIG_
            // SOUND`'s sliders are custom-drawn (menu_config.rs).
            Page::GetKey(_) => &[],
            Page::ConfigSound => &[ButtonId::Done],
            Page::Credits => &[ButtonId::Done],
            Page::Help => &[ButtonId::HelpLeft, ButtonId::HelpRight, ButtonId::Done],
            Page::HighScores => &[ButtonId::HelpLeft, ButtonId::HelpRight, ButtonId::Done],
            Page::NewHighScore => &[],
            Page::NetSoon => &[ButtonId::Done],
            Page::ReallyQuit => &[ButtonId::QuitYes, ButtonId::QuitNo],
        }
    }

    pub(crate) fn button(&self, id: ButtonId) -> &Button {
        self.buttons.iter().find(|b| b.id == id).expect("button")
    }

    pub(crate) fn button_pos(&self, id: ButtonId) -> (i32, i32) {
        // Two of its buttons move over for the modern rows.
        if self.page == Page::Config {
            match id {
                ButtonId::CfgKeys => return (245, 302),
                ButtonId::CfgSound => return (245, 335),
                _ => {}
            }
        }
        // Quit is hidden on wasm — Credits centers into its row.
        #[cfg(target_arch = "wasm32")]
        if self.page == Page::Main && id == ButtonId::Credits {
            return (240, MAIN_ROWS[3]);
        }
        let b = self.button(id);
        (b.x, b.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_and_exit_labels_fit_both_states() {
        for label in ["END GAME", "RESUME", "QUIT APP"] {
            for art in Button::labeled(label, 0, 0, ButtonId::Quit).art() {
                assert_eq!(letter_rects(art).len(), label.replace(' ', "").len());
            }
        }
    }

    #[test]
    fn traditional_is_set_in_eleven_separate_letters() {
        for art in Button::labeled("TRADITIONAL", 0, 0, ButtonId::Traditional).art() {
            let letters = letter_rects(art);
            assert_eq!(letters.len(), "TRADITIONAL".len());
            // The same letter comes out the same wherever it stands.
            let width = |i: usize| letters[i].right - letters[i].left;
            assert_eq!(width(0), width(5), "T");
            assert_eq!(width(2), width(9), "A");
            assert_eq!(width(4), width(6), "I");
        }
    }
}
