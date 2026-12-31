//! The game with a shell's sheets stacked over it.
//!
//! While a sheet shows it has the keyboard, and when it closes agg-gui
//! leaves the focus with nobody. The game needs it: a key's release goes
//! only to the widget with the focus. So the game asks for it back.

use agg_gui::geometry::{Rect, Size};
use agg_gui::{DrawCtx, Event, EventResult, Stack, Widget};

use crate::title_screen::GAME_FOCUS;

pub struct GameUnderSheets {
    bounds: Rect,
    /// One [`Stack`]: the game first, then the sheets.
    children: Vec<Box<dyn Widget>>,
    sheet_showing: bool,
}

impl GameUnderSheets {
    pub fn new(game: Box<dyn Widget>, sheets: Vec<Box<dyn Widget>>) -> Self {
        let stack = sheets.into_iter().fold(Stack::new().add(game), Stack::add);
        Self {
            bounds: Rect::default(),
            children: vec![Box::new(stack)],
            sheet_showing: true,
        }
    }
}

impl Widget for GameUnderSheets {
    fn type_name(&self) -> &'static str {
        "GameUnderSheets"
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }

    fn layout(&mut self, available: Size) -> Size {
        let stack = &mut self.children[0];
        stack.layout(available);
        stack.set_bounds(Rect::new(0.0, 0.0, available.width, available.height));
        // The app serves a focus request at the end of this same layout.
        let showing = stack.children()[1..].iter().any(|s| s.is_visible());
        if self.sheet_showing && !showing {
            agg_gui::focus::request_focus(GAME_FOCUS);
        }
        self.sheet_showing = showing;
        available
    }

    fn paint(&mut self, _: &mut dyn DrawCtx) {}

    fn on_event(&mut self, _: &Event) -> EventResult {
        EventResult::Ignored
    }
}
