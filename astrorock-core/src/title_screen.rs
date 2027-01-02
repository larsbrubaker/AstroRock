//! # The game widget — agg-gui shell around `game.rs`
//!
//! Owns the widget bounds, forwards input (keys via `Game::set_key`,
//! chrome-button clicks), and presents the composed 640x480 indexed
//! frame each paint: advance the sim, compose, palette-convert to
//! RGBA, and upload inside the themed chrome (chrome.rs).

#[path = "hd_panels.rs"]
mod panels;
use std::sync::Arc;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult, Key};
use agg_gui::geometry::{Rect as GuiRect, Size};
use agg_gui::text::Font;
use agg_gui::touch_points::TouchPoint;
use agg_gui::widget::Widget;

use crate::audio::AudioSink;
use crate::chrome::{self, Thumb};
use crate::game::{Game, SCREEN_H, SCREEN_W};
use crate::touch_input::TouchHeld;

/// Font Awesome, for the chrome-button icons.
const ICON_FONT_BYTES: &[u8] = include_bytes!("../assets/fa.ttf");

/// What the game answers to in `agg_gui::focus::request_focus`.
pub(crate) const GAME_FOCUS: agg_gui::focus::FocusId = 1;

pub struct TitleScreen {
    bounds: GuiRect,
    children: Vec<Box<dyn Widget>>,
    pub(crate) game: Game,
    rgba: Vec<u8>,
    panels: panels::Instruments,
    hull: chrome::Hull,
    /// Chrome button hit rects in widget coords — recomputed each
    /// paint, checked on MouseDown.
    music_btn: GuiRect,
    sfx_btn: GuiRect,
    fullscreen_btn: GuiRect,
    /// Where the game surface landed last paint (widget coords) —
    /// translates mouse events into 640x480 game coordinates.
    game_rect: (f64, f64, f64, f64),
    /// The phone controls from the last paint — polled against the
    /// active fingers each frame.
    touch_layout: Option<chrome::TouchRects>,
    /// Gamepad buttons last frame — Start/Select fire on the edge.
    prev_pad_buttons: u32,
    /// The gear's panel is open: sound, full screen, button size.
    panel_open: bool,
}

impl TitleScreen {
    pub fn new() -> Self {
        Self::new_with_audio(None)
    }

    /// Hand the game the platform's run reporter (run_report.rs).
    pub fn set_run_reporter(&mut self, reporter: Box<dyn crate::run_report::RunReporter>) {
        self.game.set_run_reporter(reporter);
    }

    pub fn new_with_audio(audio: Option<Box<dyn AudioSink>>) -> Self {
        Self::new_with_platform(audio, None)
    }

    pub fn new_with_platform(
        audio: Option<Box<dyn AudioSink>>,
        settings: Option<Box<dyn crate::settings::SettingsStore>>,
    ) -> Self {
        let mut game = Game::new(audio);
        if let Some(store) = settings {
            game.set_settings_store(store);
        }
        Self {
            bounds: GuiRect::default(),
            children: Vec::new(),
            game,
            rgba: Vec::new(),
            panels: Default::default(),
            hull: chrome::Hull::new(
                Arc::new(Font::from_slice(ICON_FONT_BYTES).expect("fa.ttf parses")),
                crate::load_default_font(),
            ),
            music_btn: GuiRect::default(),
            sfx_btn: GuiRect::default(),
            fullscreen_btn: GuiRect::default(),
            game_rect: (0.0, 0.0, 1.0, 1.0),
            touch_layout: None,
            prev_pad_buttons: 0,
            panel_open: false,
        }
    }

    /// Widget position -> 640x480 game-surface coordinates (widget Y
    /// is bottom-up; the game screen is top-down).
    fn to_game_coords(&self, x: f64, y: f64) -> (i32, i32) {
        let (dx, dy, dw, dh) = self.game_rect;
        let gx = (x - dx) / dw * SCREEN_W as f64;
        let gy = SCREEN_H as f64 - (y - dy) / dh * SCREEN_H as f64;
        (gx as i32, gy as i32)
    }
}

impl Default for TitleScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TitleScreen {
    fn type_name(&self) -> &'static str {
        "TitleScreen"
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn bounds(&self) -> GuiRect {
        self.bounds
    }

    fn set_bounds(&mut self, bounds: GuiRect) {
        self.bounds = bounds;
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }

    fn is_focusable(&self) -> bool {
        // Held-key state needs KeyUp delivery, which only reaches the
        // focused widget. The app calls `focus_first()` at startup.
        true
    }

    fn focus_id(&self) -> Option<agg_gui::focus::FocusId> {
        Some(GAME_FOCUS)
    }

    fn layout(&mut self, available: Size) -> Size {
        available
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        // A real gamepad works everywhere (desktop included): the
        // left stick steers exactly like the touch pad (snap heading,
        // deflection past THRUST_FRAC = thrust), South fires,
        // East/shoulders shield, West bombs, Start = Enter,
        // Select/Back = Esc.
        let pad = agg_gui::gamepad::state();
        {
            use agg_gui::gamepad::buttons as gb;
            let now = pad.map(|p| p.buttons).unwrap_or(0);
            let edge = |bit: u32| now & bit != 0 && self.prev_pad_buttons & bit == 0;
            if edge(gb::START) {
                self.game.set_key(&Key::Enter, true);
                self.game.set_key(&Key::Enter, false);
            }
            if edge(gb::SELECT) {
                self.game.set_key(&Key::Escape, true);
                self.game.set_key(&Key::Escape, false);
            }
            self.prev_pad_buttons = now;
        }
        let pad_stick = pad.and_then(|p| {
            let mag = (p.left_x * p.left_x + p.left_y * p.left_y).sqrt();
            (mag >= 0.2).then_some((p.left_x, p.left_y))
        });
        let (pad_shield, pad_fire, pad_bomb) = pad
            .map(|p| {
                use agg_gui::gamepad::buttons as gb;
                (
                    p.pressed(gb::EAST) || p.pressed(gb::L1) || p.pressed(gb::R1),
                    p.pressed(gb::SOUTH),
                    p.pressed(gb::WEST),
                )
            })
            .unwrap_or((false, false, false));

        // Pad steering applies everywhere: snap heading + thrust
        // past THRUST_FRAC of full stick.
        let steer = pad_stick.map(|(x, y)| {
            (
                x * crate::joystick::MAX_TILT_DEG,
                y * crate::joystick::MAX_TILT_DEG,
            )
        });
        self.game.set_tilt(steer);
        let pad_thrust = steer
            .map(|(x, y)| {
                (x * x + y * y).sqrt()
                    >= crate::joystick::MAX_TILT_DEG * crate::joystick::THRUST_FRAC
            })
            .unwrap_or(false);

        // Every finger that came down since the last paint, taken each time
        // so that none is left over from long ago.
        let landed = agg_gui::touch_points::take_landed();

        // Mobile: plain hold buttons — rotate pair under the left
        // thumb, fire/thrust/shield under the right (tilt steering
        // retired; it never matched the 30 Hz ship feel).
        let touch_mode = agg_gui::input_profile::is_mobile_touch();
        let touch_ui = if touch_mode {
            let under = |fingers: &[TouchPoint]| match &self.touch_layout {
                Some(t) => {
                    let over = |thumb| {
                        let at = |f: &TouchPoint| t.thumb_at(f.pos.x, f.pos.y);
                        fingers.iter().any(|f| at(f) == Some(thumb))
                    };
                    TouchHeld {
                        left: over(Thumb::Left),
                        right: over(Thumb::Right),
                        fire: over(Thumb::Fire),
                        thrust: over(Thumb::Thrust),
                        shield: over(Thumb::Shield),
                        bomb: false,
                    }
                }
                None => TouchHeld::default(),
            };
            let tapped = under(&landed);
            let fingers = under(&agg_gui::touch_points::active());
            let held = TouchHeld {
                fire: fingers.fire || pad_fire,
                thrust: fingers.thrust || pad_thrust,
                shield: fingers.shield || pad_shield,
                bomb: pad_bomb,
                ..fingers
            };
            let fresh = self.game.set_touch(held, tapped);
            // The arcade name entry goes by presses.
            self.game
                .touch_edges(fresh.left, fresh.right, fresh.fire, fresh.thrust);
            Some(chrome::TouchUi {
                held: self.game.touch,
                size: self.game.touch_size,
                panel_open: self.panel_open,
            })
        } else {
            // Desktop: no touch chrome, but a connected pad still
            // fires through the same lane.
            let pad = TouchHeld {
                left: false,
                right: false,
                shield: pad_shield,
                fire: pad_fire,
                thrust: pad_thrust,
                bomb: pad_bomb,
            };
            self.game.set_touch(pad, TouchHeld::default());
            None
        };

        self.panel_open &= touch_mode;
        self.game.held_still = self.panel_open;
        self.game.advance(self.game.now_ms());
        self.game.compose_surface(crate::smooth::accelerated(ctx));
        // Keep the loop animating — content changes every frame, so the
        // full request_draw (animation.rs: "animation ticks … must call
        // request_draw").
        agg_gui::animation::request_draw();
        let brightness = self.game.brightness();
        let palette = self.game.current_palette();
        if brightness < 1.0 {
            palette
                .dimmed(brightness)
                .frame_to_rgba(self.game.screen(), &mut self.rgba);
        } else {
            palette.frame_to_rgba(self.game.screen(), &mut self.rgba);
        }

        // The hull and its buttons (chrome/); it returns where the game
        // surface goes.
        let (w, h) = (self.bounds.width, self.bounds.height);
        let layout = self
            .hull
            .paint(ctx, w, h, self.game.music_on, self.game.sfx_on, touch_ui);
        self.music_btn = layout.music_btn;
        self.sfx_btn = layout.sfx_btn;
        self.fullscreen_btn = layout.fullscreen_btn;
        self.game_rect = layout.game;
        self.touch_layout = layout.touch;
        let (dx, dy, dw, dh) = layout.game;

        // A fresh Arc every frame, deliberately: the slice variant's
        // texture cache keys on pointer + head/tail bytes, and a reused
        // buffer whose corners stay black collides forever — the screen
        // freezes on the first uploaded frame while the sim runs at
        // 60fps. The Arc variant keys on pointer identity with proper
        // Weak-sentinel sweeping, so per-frame Arcs upload per frame.
        let frame_pixels = std::sync::Arc::new(std::mem::take(&mut self.rgba));
        ctx.draw_image_rgba_arc(
            &frame_pixels,
            SCREEN_W as u32,
            SCREEN_H as u32,
            dx,
            dy,
            dw,
            dh,
        );

        if self.game.menu.graphics == crate::settings::Graphics::Hd {
            self.panels.paint(ctx, &self.game, layout.game);
        }
        self.game.paint_pictures(ctx, layout.game);

        if let Some(r) = self.touch_layout.as_ref().filter(|_| self.panel_open) {
            let (music, sfx) = (self.game.music_on, self.game.sfx_on);
            self.hull
                .paint_panel(ctx, r, music, sfx, self.game.touch_size);
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::KeyDown { key, modifiers } => {
                // Alt+Enter: the classic Windows fullscreen toggle.
                if *key == Key::Enter && modifiers.alt {
                    agg_gui::fullscreen::request_toggle();
                    return EventResult::Consumed;
                }
                if self.game.set_key(key, true) {
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
            Event::KeyUp { key, .. } => {
                if self.game.set_key(key, false) {
                    EventResult::Consumed
                } else {
                    EventResult::Ignored
                }
            }
            Event::ModifiersChanged { modifiers } => {
                if !modifiers.shift {
                    self.game.release_shift();
                }
                EventResult::Ignored
            }
            Event::WindowDeactivated => {
                self.game.release_keys();
                EventResult::Ignored
            }
            Event::MouseDown { pos, .. } => {
                if let Some(t) = &self.touch_layout {
                    if chrome::hit(&t.gear, pos.x, pos.y) {
                        self.panel_open = !self.panel_open;
                        return EventResult::Consumed;
                    }
                    if self.panel_open {
                        let sizes = t.panel.sizes.iter().zip(chrome::TouchSize::ALL);
                        for (rect, size) in sizes {
                            if chrome::hit(rect, pos.x, pos.y) {
                                self.game.set_touch_size(size);
                            }
                        }
                        // Anywhere else puts it away, and does nothing more.
                        if !chrome::hit(&t.panel.frame, pos.x, pos.y) {
                            self.panel_open = false;
                            return EventResult::Consumed;
                        }
                    }
                }
                if chrome::hit(&self.music_btn, pos.x, pos.y) {
                    self.game.toggle_music();
                    EventResult::Consumed
                } else if chrome::hit(&self.sfx_btn, pos.x, pos.y) {
                    self.game.toggle_sfx();
                    EventResult::Consumed
                } else if chrome::hit(&self.fullscreen_btn, pos.x, pos.y) {
                    agg_gui::fullscreen::request_toggle();
                    EventResult::Consumed
                } else if self
                    .touch_layout
                    .as_ref()
                    .is_some_and(|t| chrome::hit(&t.menu, pos.x, pos.y))
                {
                    // The mobile menu button = the Esc key.
                    self.game.set_key(&Key::Escape, true);
                    self.game.set_key(&Key::Escape, false);
                    EventResult::Consumed
                } else if self.panel_open {
                    EventResult::Consumed
                } else {
                    let (gx, gy) = self.to_game_coords(pos.x, pos.y);
                    self.game.on_mouse_down(gx, gy);
                    EventResult::Consumed
                }
            }
            Event::MouseUp { pos, .. } => {
                let (gx, gy) = self.to_game_coords(pos.x, pos.y);
                self.game.on_mouse_up(gx, gy);
                EventResult::Consumed
            }
            Event::MouseMove { pos } => {
                let (gx, gy) = self.to_game_coords(pos.x, pos.y);
                self.game.on_mouse_move(gx, gy);
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_buttons_toggle_audio_flags() {
        use agg_gui::event::MouseButton;
        use agg_gui::geometry::Point;
        let mut t = TitleScreen::new();
        t.music_btn = GuiRect::new(10.0, 10.0, 90.0, 26.0);
        t.sfx_btn = GuiRect::new(110.0, 10.0, 90.0, 26.0);
        assert!(t.game.music_on && t.game.sfx_on);
        let click = |x: f64, y: f64| Event::MouseDown {
            pos: Point { x, y },
            button: MouseButton::Left,
            modifiers: Default::default(),
        };
        assert_eq!(t.on_event(&click(50.0, 20.0)), EventResult::Consumed);
        assert!(!t.game.music_on && t.game.sfx_on);
        assert_eq!(t.on_event(&click(150.0, 20.0)), EventResult::Consumed);
        assert!(!t.game.music_on && !t.game.sfx_on);
        // A click outside the chrome forwards into the game surface
        // (menu buttons live there now) without touching the toggles.
        assert_eq!(t.on_event(&click(400.0, 20.0)), EventResult::Consumed);
        assert!(!t.game.music_on && !t.game.sfx_on);
    }

    /// On a phone the sound and the button sizes are behind the gear.
    #[test]
    fn the_gear_opens_a_panel_and_a_press_elsewhere_closes_it() {
        use agg_gui::event::MouseButton;
        use agg_gui::geometry::Point;
        let mut t = TitleScreen::new();
        let phone = chrome::touch_rects(844.0, 390.0, t.game.touch_size);
        t.touch_layout = Some(phone);
        let press = |t: &mut TitleScreen, r: &GuiRect| {
            let pos = Point {
                x: r.x + r.width / 2.0,
                y: r.y + r.height / 2.0,
            };
            t.on_event(&Event::MouseDown {
                pos,
                button: MouseButton::Left,
                modifiers: Default::default(),
            })
        };
        let largest = phone.panel.sizes[3];
        press(&mut t, &largest);
        assert_eq!(t.game.touch_size, chrome::TouchSize::M, "not open yet");
        press(&mut t, &phone.gear);
        press(&mut t, &largest);
        assert_eq!(t.game.touch_size, chrome::TouchSize::XL);
        assert!(t.panel_open, "stays open to try another");
        press(&mut t, &phone.thumbs[0].1);
        assert!(!t.panel_open);
    }

    /// Nothing moves behind the panel, and the game goes on after it.
    #[test]
    fn the_game_waits_behind_the_panel() {
        let mut game = Game::new(None);
        game.start_game(0);
        game.advance(0);
        game.advance(1000);
        let rock = |g: &Game| {
            g.rocks
                .big()
                .iter()
                .map(|r| (r.x_pos, r.y_pos))
                .collect::<Vec<_>>()
        };
        let before = rock(&game);
        game.held_still = true;
        game.advance(2000);
        assert_eq!(rock(&game), before);
        game.held_still = false;
        game.advance(3000);
        assert_ne!(rock(&game), before);
    }
}
