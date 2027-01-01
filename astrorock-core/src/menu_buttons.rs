//! # The start screen's buttons
//!
//! The shipped two-state bitmaps at their 1997 coordinates, which of them
//! each page shows, and where a page moves them. What a click does is in
//! menu.rs (`activate`).

use crate::assets;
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

    /// The Traditional button, which the 1997 art has no bitmap for: the
    /// Credits button's frame, with the word set in letters cut from the
    /// shipped buttons.
    fn traditional(x: i32, y: i32) -> Self {
        // A letter is a run of columns with ink in it. In START the T and
        // A overlap, and so do the R and T, so those come from elsewhere.
        let word = [
            (assets::CRED_PNG, 5),   // T
            (assets::CRED_PNG, 1),   // R
            (assets::STRGM_PNG, 4),  // A
            (assets::CRED_PNG, 3),   // D
            (assets::CRED_PNG, 4),   // I
            (assets::CRED_PNG, 5),   // T
            (assets::CRED_PNG, 4),   // I
            (assets::CONFIG_PNG, 1), // O
            (assets::CONFIG_PNG, 2), // N
            (assets::STRGM_PNG, 4),  // A
            (assets::HELP_PNG, 2),   // L
        ];
        let mut button = Self::new(assets::CRED_PNG, x, y, ButtonId::Traditional);
        for (state, art) in [&mut button.up, &mut button.down].into_iter().enumerate() {
            let letters: Vec<(Frame, Rect)> = word
                .iter()
                .map(|&(png, index)| {
                    let source = assets::frame_from_indexed_png(png[state]);
                    let at = letter_rects(&source)[index];
                    (source, at)
                })
                .collect();
            art.erase(&Rect::new(6, 4, art.width - 6, art.height - 4));
            // One clear column between letters, like the shipped ones.
            let gaps = letters.len() as i32 - 1;
            let width = letters.iter().map(|(_, r)| r.right - r.left).sum::<i32>() + gaps;
            let mut pen = (art.width - width) / 2;
            for (source, at) in &letters {
                for y in at.top..at.bottom {
                    for x in at.left..at.right {
                        art.pset(pen + x - at.left, y, source.get(x, y));
                    }
                }
                pen += at.right - at.left + 1;
            }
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

/// `reallyq.png` as it should look. Its index 1, a bright green in the file,
/// stands for the dark see-through red that the game's other plates have
/// there; and "REALY" gets its second L.
pub(crate) fn really_quit_plate(menu_palette: &Palette) -> Frame {
    let source = assets::frame_from_indexed_png(assets::REALLYQ_PNG);
    const L_WIDTH: i32 = 9;
    let (top, bottom) = (5, source.height - 5);
    let ink = |x: i32| (top..bottom).any(|y| source.get(x, y) != 1);
    // The plate between its corners, where only the letters are not index 1.
    let mut letters: Vec<(i32, i32)> = Vec::new();
    for x in (8..source.width - 8).filter(|&x| ink(x)) {
        match letters.last_mut() {
            Some((_, end)) if *end == x => *end += 1,
            _ => letters.push((x, x + 1)),
        }
    }
    let mut art = source.clone();
    art.fill_box(&Rect::new(8, top, art.width - 8, bottom), 1);
    // R E A, a second L, L with the Y leaning over its foot, Q U I T, Y / N.
    let mut word = letters.clone();
    let l = letters[3].0;
    word.insert(3, (l, l + L_WIDTH));
    let gap_after = |i: usize| if matches!(i, 4 | 8) { 5 } else { 1 };
    let width: i32 = word.iter().map(|(l, r)| r - l).sum::<i32>()
        + (0..word.len() - 1).map(gap_after).sum::<i32>();
    let mut pen = (art.width - width) / 2;
    for (i, &(left, right)) in word.iter().enumerate() {
        for y in top..bottom {
            for x in left..right {
                // The Y's arm, over the foot of the L that is copied.
                let arm = i == 3 && x - left >= L_WIDTH - 2 && y < (top + bottom) / 2;
                let bit = if arm { 1 } else { source.get(x, y) };
                art.pset(pen + x - left, y, bit);
            }
        }
        pen += right - left + gap_after(i);
    }

    let red = assets::remap_table(assets::TRANSRED_PAL)[0];
    let (r, g, b) = assets::game_palette().color(red);
    let red = menu_palette.get_color_index(r as u32, g as u32, b as u32);
    for bit in art.bits.iter_mut().filter(|bit| **bit == 1) {
        *bit = red;
    }
    art
}

/// Every button on every page.
pub(crate) fn all_buttons() -> Vec<Button> {
    // The shipped coordinates from StartScreenInit, but for the rows at the
    // top of this file.
    vec![
        Button::new(assets::STRGM_PNG, 136, MAIN_ROWS[0], ButtonId::StartGame),
        Button::traditional(344, MAIN_ROWS[0]),
        Button::new(assets::NETR_PNG, 136, MAIN_ROWS[1], ButtonId::NetRock),
        Button::new(assets::VHIGH_PNG, 136, MAIN_ROWS[2], ButtonId::ViewHigh),
        Button::new(assets::CRED_PNG, 136, MAIN_ROWS[3], ButtonId::Credits),
        Button::new(assets::CONFIG_PNG, 344, MAIN_ROWS[1], ButtonId::Config),
        Button::new(assets::HELP_PNG, 344, MAIN_ROWS[2], ButtonId::Help),
        Button::new(assets::QUIT_PNG, 344, MAIN_ROWS[3], ButtonId::Quit),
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
            // Opened mid-game, the config page grows a Quit button —
            // the way back to the original's `STATE_REALLYENDGAME`
            // "end this game?" confirm.
            Page::Config if self.from_game => &[
                ButtonId::LevelDown,
                ButtonId::LevelUp,
                ButtonId::GraphicsLeft,
                ButtonId::GraphicsRight,
                ButtonId::AttractLeft,
                ButtonId::AttractRight,
                ButtonId::CfgKeys,
                ButtonId::CfgSound,
                ButtonId::Done,
                ButtonId::Quit,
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

    /// Where a button sits on the CURRENT page. The 1997 coordinates
    /// are the default; the from-game config page (which has no 1997
    /// counterpart) rearranges its bottom row so Quit doesn't overlap
    /// Done — side by side in the main page's two columns.
    pub(crate) fn button_pos(&self, id: ButtonId) -> (i32, i32) {
        // Two of its buttons move over for the modern rows.
        if self.page == Page::Config {
            match id {
                ButtonId::CfgKeys => return (245, 302),
                ButtonId::CfgSound => return (245, 335),
                _ => {}
            }
        }
        if self.from_game && self.page == Page::Config {
            match id {
                ButtonId::Done => return (136, 370),
                ButtonId::Quit => return (344, 370),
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
    fn the_quit_plate_has_no_green_and_both_its_ls() {
        let palette = assets::palette_from_indexed_png(assets::START_PNG);
        let plate = really_quit_plate(&palette);
        for &bit in &plate.bits {
            let (r, g, _) = palette.color(bit);
            assert!(bit == 0 || g <= r, "green at index {bit}");
        }
        // Runs of columns that are not all background: every letter by
        // itself but the last L, which the Y leans over.
        let background = plate.get(plate.width / 2, 4);
        let ink = |x: i32| (5..plate.height - 5).any(|y| plate.get(x, y) != background);
        let starts = (8..plate.width - 8).filter(|&x| ink(x) && !ink(x - 1));
        assert_eq!(starts.count(), "REALLYQUITY/N".len() - 1);
    }

    #[test]
    fn traditional_is_set_in_eleven_separate_letters() {
        for art in Button::traditional(0, 0).art() {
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
