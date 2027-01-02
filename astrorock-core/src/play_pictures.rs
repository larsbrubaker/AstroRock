//! # The ships and the explosions over the play field (modern)
//!
//! `compose` draws the 1997 screen without them, and the window puts them on
//! top as pictures (smooth.rs): the ship and all that turns with it at its
//! exact heading (turning.rs), the enemies that turn as it does, and the explosions as light added to the space
//! behind everything. What is in play is drawn again over them, letting some
//! of the light through ([`IN_FRONT`]), so that a rock can be seen coming
//! through a blast. The ship is over it all. They stay on whole pixels, as the world around them
//! does. The plates that cover the play field come after them.
//!
//! HD draws the flame behind solid models and depth-checked sparks over them.
//! The software fallback keeps the legacy compositing order.

use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::draw_ctx::DrawCtx;

use crate::assets;
use crate::frame::Frame;
use crate::game::{Game, Screen, SCREEN_H, SCREEN_W};
use crate::hd_blast::{center, Blast, Effects, Targets};
use crate::hd_fleet::Fleet;
#[path = "hd_instruments.rs"]
mod instruments;
#[path = "hd_objects.rs"]
mod objects;
use crate::hd_rocks::{HdRocks, Rock};
use crate::hd_ship::{HdShip, ShipEffects};
use crate::rect::Rect;
use crate::sequence::{self, FrameSequence};
use crate::settings::Graphics;
use crate::smooth::{clip_to, Look, Looks, Pictures, Placed};
use crate::sprite::{Sprite, SpriteBlit};
use crate::turning;

/// Pictures in the thrust flame's flicker.
pub(crate) const NUM_THRUSTS: usize = 5;

/// How much of an explosion's light the rocks and the rest keep off. What is
/// left shows a hit on one that survives it.
const IN_FRONT: f32 = 0.65;

/// The score is above this line of the screen.
pub(crate) const SCORE_BOTTOM: i32 = 48;

pub(crate) struct PlayPictures {
    /// Kept here and not borrowed from the ship, which every game replaces:
    /// `made` goes by the art's address.
    hull: Rc<FrameSequence>,
    shield: Rc<FrameSequence>,
    flames: [Rc<FrameSequence>; NUM_THRUSTS],
    /// `ShipBlit[0]` (players.cpp): the local player's hull is recolored by
    /// `rPlrRedPal`, like the stat bar's extra-ship icons.
    red: [u8; 256],
    hk: Rc<FrameSequence>,
    bomber: Rc<FrameSequence>,
    fastdeath: Rc<FrameSequence>,
    /// What the harder kinds of enemy wear.
    recolors: [[u8; 256]; 8],
    made: Pictures,
    /// Read the first time it is shown: not everyone turns HD on.
    scenery: OnceCell<Fleet>,
    fleet: OnceCell<Fleet>,
    blasts: OnceCell<crate::hd_blast::Blasts>,
    hd_ship: OnceCell<HdShip>,
    hd_rocks: OnceCell<HdRocks>,
}

impl PlayPictures {
    pub fn new() -> Self {
        Self {
            hull: sequence::ship(),
            shield: sequence::shield(),
            flames: [
                sequence::thrust0(),
                sequence::thrust1(),
                sequence::thrust2(),
                sequence::thrust3(),
                sequence::thrust4(),
            ],
            red: assets::remap_table(assets::PLRRED_PAL),
            hk: sequence::hk(),
            bomber: sequence::bomber(),
            fastdeath: sequence::fastdeth(),
            recolors: [
                assets::HK2_PAL,
                assets::HK3_PAL,
                assets::BOMBER2_PAL,
                assets::BOMBER3_PAL,
                assets::GLOOP2_PAL,
                assets::GLOOP3_PAL,
                assets::SPIKEBALL2_PAL,
                assets::SPIKEBALL3_PAL,
            ]
            .map(assets::remap_table),
            made: Pictures::default(),
            scenery: OnceCell::new(),
            fleet: OnceCell::new(),
            blasts: OnceCell::new(),
            hd_ship: OnceCell::new(),
            hd_rocks: OnceCell::new(),
        }
    }
}

impl Game {
    /// Draw what the composed screen leaves to the window, over the game
    /// surface at `game` (x, y, w, h; y up).
    pub(crate) fn paint_pictures(&self, ctx: &mut dyn DrawCtx, game: (f64, f64, f64, f64)) {
        ctx.save();
        // The composed screen under them is as much darker in a fade.
        ctx.set_global_alpha(self.brightness() as f64);
        if self.state == Screen::Menu {
            self.paint_showcase(ctx, game);
        } else if let Some(run) = self.traditional_on_screen() {
            let rocks = self.hd_rocks().map(|rocks| (rocks, self.brightness()));
            run.paint(ctx, game, self.ahead, &self.palette, rocks);
        } else {
            let looks = self.looks();
            // The play field, or what the level's closing iris leaves of it.
            let field = self.world.on_screen_rect;
            let made = &self.pictures.made;
            let paint = |ctx: &mut dyn DrawCtx, placed: &[Placed]| {
                made.paint(ctx, game, &field, placed, &looks, &self.palette);
            };
            let mut fx = Effects::default();
            let (enemies, light) = (self.enemies(), self.light());
            if let Some(rocks) = self.hd_rocks().filter(|_| self.flying().1) {
                crate::smooth::stars(
                    ctx,
                    game,
                    &field,
                    self.stars
                        .iter()
                        .map(|&(x, y)| self.world.map_to_screen(x, y)),
                );
                let glow = |ctx: &mut dyn DrawCtx, part: f32| {
                    ctx.set_global_alpha((self.brightness() * part) as f64);
                    paint(ctx, &light);
                    ctx.set_global_alpha(self.brightness() as f64);
                };
                let gpu = crate::smooth::accelerated(ctx);
                if !gpu && !light.is_empty() {
                    glow(ctx, IN_FRONT);
                }
                let active = gpu && !light.is_empty();
                let (bursts, mut targets) = if active {
                    self.ignite(ctx, game, &field, rocks)
                } else {
                    Default::default()
                };
                let lights = Effects::illumination(&bursts, false);
                self.paint_objects(ctx, game, true, active.then_some(&mut targets), lights);
                if !rocks.paint_lit(
                    ctx,
                    game,
                    &field,
                    self.rocks_shown(),
                    self.brightness(),
                    lights,
                ) {
                    paint(ctx, &self.rock_pictures());
                }
                self.paint_objects(ctx, game, false, active.then_some(&mut targets), lights);
                if active {
                    let renderer = self.pictures.blasts.get_or_init(Default::default);
                    fx = renderer.simulate(&bursts, &targets, false);
                    if !renderer.sparks(ctx, game, &field, &fx, self.brightness(), false) {
                        paint(ctx, &light);
                    }
                } else if !gpu {
                    glow(ctx, 1.0 - IN_FRONT);
                }
            } else {
                paint(ctx, &enemies);
                if !light.is_empty() {
                    paint(ctx, &light);
                    self.paint_over(ctx, game, &self.space, IN_FRONT);
                    ctx.set_global_alpha((self.brightness() * IN_FRONT) as f64);
                    paint(ctx, &enemies);
                    ctx.set_global_alpha(self.brightness() as f64);
                }
            }
            if self.menu.graphics == Graphics::Hd
                || enemies.iter().any(|p| p.top < SCORE_BOTTOM as f64)
            {
                self.paint_over(ctx, game, &self.under_score, 1.0);
            }
            if self.menu.graphics == Graphics::Hd && self.flying().0 {
                let shots = &self.ship.shots[self.ship.cur_shots];
                if shots.any_on_screen() {
                    self.pictures.hd_ship.get_or_init(HdShip::new).paint_shots(
                        ctx,
                        game,
                        &self.world,
                        shots,
                        &self.ship.sprite,
                        self.ahead,
                    );
                }
            }
            let mut placed = self.placed();
            if self.menu.graphics == Graphics::Hd {
                if let Some(message) = placed.last_mut().filter(|p| p.look == Look::Overlay) {
                    message.look = Look::HdOverlay;
                }
            }
            // In HD one depth-tested scene replaces the whole ship stack.
            // Keep message plates above it and fall back to every sprite
            // together if this window has no GPU.
            let hd = self.menu.graphics == Graphics::Hd
                && placed.iter().any(|p| p.look == Look::Red)
                && self.paint_hd_ship(ctx, game, &field, &fx);
            if hd {
                if let Some(message) = placed.last().filter(|p| p.look == Look::HdOverlay) {
                    paint(ctx, std::slice::from_ref(message));
                }
            } else {
                paint(ctx, &placed);
            }
            for (made, mut plate) in self.plates.placed() {
                if self.menu.graphics == Graphics::Hd {
                    plate.look = Look::HdOverlay;
                }
                made.paint(ctx, game, &field, &[plate], &looks, &self.palette);
            }
        }
        if self.menu.graphics == Graphics::Hd && crate::smooth::accelerated(ctx) {
            instruments::icons(self, ctx, game);
        }
        ctx.restore();
    }

    /// The models of the rocks, if that is how they are drawn.
    fn hd_rocks(&self) -> Option<&HdRocks> {
        let hd = self.menu.graphics == Graphics::Hd;
        hd.then(|| self.pictures.hd_rocks.get_or_init(HdRocks::new))
    }

    fn rocks_shown(&self) -> impl Iterator<Item = Rock> + '_ {
        self.rocks.shown().map(|(size, s)| {
            let (x, y) = self.world.map_to_screen(s.x_pos as i32, s.y_pos as i32);
            let frame = s.cur_frame + s.frame_advance * self.ahead;
            Rock {
                size,
                x: x as f32,
                y: y as f32,
                frame,
            }
        })
    }

    /// The same rocks as the pictures they have, for a window without a GPU.
    fn rock_pictures(&self) -> Vec<Placed<'_>> {
        let rocks = self.rocks.shown();
        rocks
            .map(|(_, s)| self.place(s, s.current_art(), Look::Plain))
            .collect()
    }

    fn looks(&self) -> Looks<'_> {
        Looks {
            red: &self.pictures.red,
            overlay: &self.transred,
            recolors: &self.pictures.recolors,
        }
    }

    /// What turns on the start screen's monitor.
    fn paint_showcase(&self, ctx: &mut dyn DrawCtx, game: (f64, f64, f64, f64)) {
        if self.menu.graphics == Graphics::Hd {
            self.paint_monitor(ctx, game);
            return;
        }
        let monitor = &self.menu.showcase;
        if let Some((subject, seen)) = monitor.turning(self.ahead) {
            let screen = Rect::new(0, 0, SCREEN_W, SCREEN_H);
            let (made, palette) = (&monitor.made, &self.menu.palette);
            ctx.set_global_alpha((self.brightness() * seen) as f64);
            made.paint(ctx, game, &screen, &[subject], &self.looks(), palette);
        }
    }

    /// The ship as a model where its picture would be, inside `field` of the
    /// 640x480 screen. False, with nothing drawn, in a window that the GPU
    /// does not draw.
    fn paint_hd_ship(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        field: &Rect,
        fx: &Effects,
    ) -> bool {
        let ship = &self.ship.sprite;
        let (x, y) = self
            .world
            .map_to_screen(ship.x_pos as i32, ship.y_pos as i32);
        let heading = turning::shown(ship, self.ahead);
        let model = self.pictures.hd_ship.get_or_init(HdShip::new);
        ctx.save();
        clip_to(ctx, game, field);
        let thrust = self.ship.thrusting.then_some(self.ship.cur_thrust);
        // Charge falls by one per active beat. Interpolate that same
        // clock between beats, with one wave per second.
        let shield_phase = self.ship.shield_on.then_some(
            (self.ahead - self.ship.num_shields as f32) / crate::heartbeat::BEATS_PER_SECOND as f32,
        );
        let shot = self.ship.shots[self.ship.cur_shots]
            .live_launches()
            .min_by_key(|(_, age, _, _)| *age)
            .map(|(_, age, _, tier)| (tier, age as f32 + self.ahead));
        let drawn = model.paint_pose(
            ctx,
            game,
            (x as f64, y as f64),
            heading,
            self.brightness(),
            ShipEffects {
                thrust,
                shield_phase,
                shot,
            },
            glam::Mat4::IDENTITY,
            fx.ship(center(x as f32, y as f32), 1.),
        );
        ctx.restore();
        drawn
    }

    /// What the composed play field has more than `before`, which is the
    /// same lines of it from the top at an earlier stage, once again over
    /// the pictures.
    fn paint_over(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        before: &[u8],
        alpha: f32,
    ) {
        if before.is_empty() {
            return; // nothing has been composed yet
        }
        let lines = before.len() as i32 / SCREEN_W;
        let (dx, dy, dw, dh) = game;
        let high = dh * lines as f64 / SCREEN_H as f64;
        // In the colors the composed screen has under it, which in a fade
        // are darker already.
        let palette = self.current_palette().dimmed(self.brightness());
        let field = self.world.on_screen_rect;
        let (mut pixels, mut any) = (vec![0; before.len() * 4], false);
        let seen = self.screen().bits.iter().zip(before);
        for (i, (&index, &before)) in seen.enumerate() {
            let (x, y) = (i as i32 % SCREEN_W, i as i32 / SCREEN_W);
            let inside =
                (field.left..field.right).contains(&x) && (field.top..field.bottom).contains(&y);
            if inside && index != before {
                any = true;
                let (r, g, b) = palette.color(index);
                pixels[i * 4..][..4].copy_from_slice(&[r, g, b, (alpha * 255.0) as u8]);
            }
        }
        if !any {
            return;
        }
        ctx.save();
        ctx.set_global_alpha(1.0);
        ctx.draw_image_rgba_arc(
            &Arc::new(pixels),
            SCREEN_W as u32,
            lines as u32,
            dx,
            dy + dh - high,
            dw,
            high,
        );
        ctx.restore();
    }

    /// Whether the play field shows the ship, and whether it shows at all.
    fn flying(&self) -> (bool, bool) {
        let iris = self.state == Screen::Intermission && self.inter.close_level > 0;
        let flying = iris || matches!(self.state, Screen::Playing | Screen::Demo);
        (flying, flying || self.state == Screen::GameOver)
    }

    fn place<'a>(&self, sprite: &Sprite, art: &'a Frame, look: Look) -> Placed<'a> {
        let (x, y) = (sprite.x_pos as i32, sprite.y_pos as i32);
        let (x, y) = self.world.map_to_screen(x, y);
        Placed::at(art, look, 1.0, x as f64, y as f64)
    }

    /// The full game's enemies that turn as the ship does.
    pub(crate) fn enemies(&self) -> Vec<Placed<'_>> {
        let mut out = Vec::new();
        if !self.flying().1 {
            return out;
        }
        let d = &self.pictures;
        for (pool, art) in [
            (self.hks.pool(), &d.hk),
            (self.bombers.pool(), &d.bomber),
            (self.fastdeaths.pool(), &d.fastdeath),
        ] {
            for enemy in pool.iter().filter(|s| s.visible) {
                let heading = turning::shown_in_steps(enemy, self.ahead);
                let (frame, turn) = turning::nearest(heading);
                let worn = |table: &[u8; 256]| d.recolors.iter().position(|r| r == table);
                let look = match &enemy.blit {
                    SpriteBlit::RemapSource(table) => {
                        worn(table).map_or(Look::Plain, |n| Look::Recolored(n as u8))
                    }
                    _ => Look::Plain,
                };
                out.push(self.place(enemy, &art.frames[frame], look).turned(turn));
            }
        }
        out
    }

    /// The full game's explosions.
    fn light(&self) -> Vec<Placed<'_>> {
        let booms = self.explosions.iter().filter(|s| s.visible);
        let light = booms.map(|boom| self.place(boom, boom.current_art(), Look::Glow));
        match self.flying() {
            (_, true) => light.collect(),
            _ => Vec::new(),
        }
    }

    /// The full game's pictures over the play field, back to front.
    pub(crate) fn placed(&self) -> Vec<Placed<'_>> {
        let (flying, shows) = self.flying();
        let mut out = Vec::new();
        if !shows {
            return out;
        }
        let ship = &self.ship;
        if flying && ship.sprite.visible {
            let (frame, turn) = turning::nearest(turning::shown(&ship.sprite, self.ahead));
            if ship.shield_on {
                let art = &self.pictures.shield.frames[frame];
                out.push(self.place(&ship.sprite, art, Look::Plain).turned(turn));
            }
            let art = &self.pictures.hull.frames[frame];
            out.push(self.place(&ship.sprite, art, Look::Red).turned(turn));
            if ship.thrusting {
                let art = &self.pictures.flames[ship.cur_thrust].frames[frame];
                out.push(self.place(&ship.sprite, art, Look::Plain).turned(turn));
            }
        }
        // `pScreen->Blit(art, centered on OnScreenRect, &RedBlit)`.
        let plate = match self.state {
            Screen::Playing if self.need_add_player => Some(&self.press_enter),
            Screen::GameOver => Some(&self.endgame),
            _ => None,
        };
        if let Some(art) = plate {
            out.push(Placed::centered(art, Look::Overlay, &self.on_screen()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MenuAction;
    use agg_gui::event::Key;
    use agg_gui::{Framebuffer, GfxCtx};

    /// A game with the ship alone in front of nothing.
    fn alone() -> Game {
        let mut g = Game::new(None);
        g.handle_menu_action(MenuAction::StartGame { level: 0 });
        g.need_add_player = false;
        g.ship.sprite.visible = true;
        g.ship.thrusting = false;
        g.ship.shield_on = false;
        g.ship.sprite.frame_advance = 0.0;
        g.explosions.reset();
        g.compose();
        g
    }

    /// The pictures at 640x480 over `behind`, as (r, g, b) by x and y down.
    fn painted(g: &Game, behind: agg_gui::Color) -> impl Fn(i32, i32) -> [u8; 3] {
        let mut fb = Framebuffer::new(SCREEN_W as u32, SCREEN_H as u32);
        {
            let mut ctx = GfxCtx::new(&mut fb);
            ctx.clear(behind);
            let whole = (0.0, 0.0, SCREEN_W as f64, SCREEN_H as f64);
            g.paint_pictures(&mut ctx, whole);
        }
        let pixels = fb.pixels().to_vec();
        move |x, y| {
            let i = (((SCREEN_H - 1 - y) * SCREEN_W + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        }
    }

    #[test]
    fn the_ship_shows_at_headings_between_its_pictures() {
        let mut g = alone();
        let looks_at = |g: &mut Game, heading| {
            g.ship.sprite.cur_frame = heading;
            let placed = g.placed();
            (placed[0].turn, placed[0].art as *const _ as usize)
        };
        assert_eq!(looks_at(&mut g, 4.0).0, 0.0);
        let (turn, low) = looks_at(&mut g, 4.4);
        assert!((turn - 4.5).abs() < 1e-3);
        let (turn, high) = looks_at(&mut g, 4.6);
        assert!((turn + 4.5).abs() < 1e-3);
        assert_ne!(low, high);

        // On the screen it really comes round, a bit with each step.
        let black = agg_gui::Color::rgba(0.0, 0.0, 0.0, 1.0);
        let pictures: Vec<_> = [4.0, 4.25, 4.5, 4.75, 5.0]
            .iter()
            .map(|&h| {
                g.ship.sprite.cur_frame = h;
                let at = painted(&g, black);
                let mut all = Vec::new();
                for y in 150..240 {
                    all.extend((270..370).flat_map(|x| at(x, y)));
                }
                all
            })
            .collect();
        for pair in pictures.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
    }

    #[test]
    fn without_a_gpu_hd_still_shows_the_ship_and_effects() {
        let mut g = alone();
        g.ship.shield_on = true;
        g.ship.thrusting = true;
        let black = agg_gui::Color::rgba(0.0, 0.0, 0.0, 1.0);
        let seen = |g: &Game| {
            let at = painted(g, black);
            let all = (150..240).flat_map(|y| (270..370).map(move |x| (x, y)));
            all.map(|(x, y)| at(x, y)).collect::<Vec<_>>()
        };
        let legacy = seen(&g);
        assert!(legacy.iter().any(|c| *c != [0, 0, 0]));
        g.menu.graphics = Graphics::Hd;
        assert_eq!(seen(&g), legacy);
    }

    #[test]
    fn the_ship_turns_smoothly_from_beat_to_beat_and_never_swings_back() {
        let mut g = alone();
        g.ship.sprite.cur_frame = 6.0;
        g.ship.sprite.frame_advance = 1.0;
        let heading = |g: &mut Game, ahead| {
            g.ahead = ahead;
            turning::shown(&g.ship.sprite, g.ahead)
        };
        assert_eq!(heading(&mut g, 0.0), 5.0);
        assert_eq!(heading(&mut g, 0.5), 5.5);
        assert_eq!(heading(&mut g, 1.0), 6.0);
        // The key is up: the next beat starts where that one ended.
        g.ship.sprite.frame_advance = 0.0;
        assert_eq!(heading(&mut g, 0.0), 6.0);
    }

    #[test]
    fn a_turn_key_turns_the_ship_for_as_long_as_it_is_down() {
        let mut g = alone();
        // Far ahead of the real clock, so only the times given count.
        let start = 1_000_000;
        g.advance(start);
        g.ship.sprite.cur_frame = 0.0;
        g.ship.sprite.frame_advance = 0.0;
        g.set_key(&Key::ArrowRight, true);
        g.advance(start + 50);
        g.set_key(&Key::ArrowRight, false);
        for n in 1..6 {
            g.advance(start + 50 + n * 34);
        }
        // 50 ms at 30 pictures a second.
        assert!((g.ship.sprite.cur_frame - 1.5).abs() < 1e-3);
    }

    #[test]
    fn an_explosion_is_itself_on_black_and_lights_up_what_is_behind_it() {
        let mut g = alone();
        g.ship.sprite.visible = false;
        let (x, y) = (g.ship.sprite.x_pos as i32, g.ship.sprite.y_pos as i32);
        let one = |g: &mut Game| {
            g.explosions.play_explo(x, y, &g.world, &mut g.events);
        };
        one(&mut g);
        let gray = agg_gui::Color::rgba(0.2, 0.2, 0.2, 1.0);
        let black = agg_gui::Color::rgba(0.0, 0.0, 0.0, 1.0);
        let (on_black, on_gray) = (painted(&g, black), painted(&g, gray));
        one(&mut g);
        let twice = painted(&g, black);

        let boom = g.explosions.iter().find(|s| s.visible).unwrap();
        let art = boom.current_art();
        let (cx, cy) = (SCREEN_W / 2, g.on_screen().height() / 2);
        let mut lit = 0;
        for ay in 0..art.height {
            for ax in 0..art.width {
                let (r, g_, b) = g.palette.color(art.get(ax, ay));
                let want = match art.get(ax, ay) {
                    0 => [0, 0, 0],
                    _ => [r, g_, b],
                };
                let (sx, sy) = (cx - art.hot_x + ax, cy - art.hot_y + ay);
                assert_eq!(on_black(sx, sy), want);
                assert_eq!(on_gray(sx, sy), want.map(|c| c.saturating_add(51)));
                assert_eq!(twice(sx, sy), want.map(|c| c.saturating_add(c)));
                lit += (want != [0, 0, 0]) as u32;
            }
        }
        assert!(lit > 20, "only {lit} pixels lit");
    }

    /// [`alone`], with a hunter-killer of a harder kind at (x, y) from it.
    fn hunted(x: f32, y: f32) -> Game {
        let mut g = alone();
        g.ship.sprite.visible = false;
        g.stars.clear();
        g.speaker.sprite.visible = false;
        let remap = Rc::new(assets::remap_table(assets::HK2_PAL));
        let hk = &mut g.hks.pool_mut()[0];
        hk.visible = true;
        hk.blit = SpriteBlit::RemapSource(remap);
        (hk.cur_frame, hk.frame_advance) = (4.0, 0.0);
        hk.x_pos = g.ship.sprite.x_pos + x;
        hk.y_pos = g.ship.sprite.y_pos + y;
        g.compose();
        g
    }

    const BLACK: agg_gui::Color = agg_gui::Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    /// The composed screen with the pictures over it, as RGBA, y up.
    fn whole(g: &Game) -> Vec<u8> {
        let mut fb = Framebuffer::new(SCREEN_W as u32, SCREEN_H as u32);
        let mut ctx = GfxCtx::new(&mut fb);
        ctx.clear(BLACK);
        let mut rgba = Vec::new();
        g.palette.frame_to_rgba(g.screen(), &mut rgba);
        let (wide, high) = (SCREEN_W as u32, SCREEN_H as u32);
        let (w, h) = (wide as f64, high as f64);
        ctx.draw_image_rgba_arc(&Arc::new(rgba), wide, high, 0.0, 0.0, w, h);
        g.paint_pictures(&mut ctx, (0.0, 0.0, w, h));
        drop(ctx);
        fb.pixels().to_vec()
    }

    /// Without a GPU the window paints the rocks' own pictures, so all the
    /// layers have to come out as they do in Legacy.
    #[test]
    fn hd_puts_the_rocks_between_what_is_under_and_over_them() {
        let mut g = hunted(20.0, 0.0);
        let (x, y) = (g.ship.sprite.x_pos, g.ship.sprite.y_pos);
        for (size, dx) in [(0, 0.0), (1, 25.0), (2, -20.0)] {
            let rock = g.rocks.one_mut(size);
            (rock.visible, rock.cur_frame) = (true, 7.0);
            (rock.x_pos, rock.y_pos) = (x + dx, y);
        }
        let ball = &mut g.spikeballs.pool_mut()[0];
        ball.visible = true;
        (ball.x_pos, ball.y_pos) = (x, y);
        let both = |g: &mut Game| {
            [Graphics::Legacy, Graphics::Hd].map(|graphics| {
                g.menu.graphics = graphics;
                g.compose();
                whole(g)
            })
        };
        let [legacy, hd] = both(&mut g);
        assert!(legacy == hd, "the rocks are out of order");

        // A blast behind them shows through as much, give or take rounding,
        // but where it is brighter than the screen can be Legacy cuts it
        // before the rock dims it and HD does not.
        g.hks.pool_mut()[0].visible = false;
        let [dark, _] = both(&mut g);
        g.explosions
            .play_explo(x as i32, y as i32, &g.world, &mut g.events);
        let [legacy, hd] = both(&mut g);
        let mut lit = 0;
        for ((&dark, &legacy), &hd) in dark.iter().zip(&legacy).zip(&hd) {
            let [dark, legacy, hd] = [dark, legacy, hd].map(|c| c as f32);
            let whole_light = dark + (hd - dark) / (1.0 - IN_FRONT);
            let cut = hd > legacy && whole_light > 245.0;
            assert!(cut || (hd - legacy).abs() <= 3.0, "{legacy} is {hd}");
            lit += (hd > dark + 3.0) as u32;
        }
        assert!(lit > 100, "only {lit} lit");
    }

    #[test]
    fn an_enemy_turns_between_its_pictures_in_its_own_colors() {
        let mut g = hunted(0.0, 0.0);
        let mut seen = Vec::new();
        for heading in [4.0, 4.25, 4.5, 4.75] {
            g.hks.pool_mut()[0].cur_frame = heading;
            assert_eq!(g.enemies()[0].look, Look::Recolored(0));
            let at = painted(&g, BLACK);
            let all: Vec<_> = (150..240)
                .flat_map(|y| (270..370).map(move |x| (x, y)))
                .map(|(x, y)| at(x, y))
                .collect();
            assert!(all.iter().filter(|c| **c != [0, 0, 0]).count() > 200);
            assert!(!seen.contains(&all), "stands still at {heading}");
            seen.push(all);
        }
    }

    #[test]
    fn the_score_stays_over_an_enemy() {
        let plain = hunted(900.0, 400.0);
        // Over the score's first digits, at the top left.
        let over = hunted(-270.0, -165.0);
        let (without, with) = (whole(&plain), whole(&over));
        assert!(without != with, "the enemy is there");
        let mut digits = 0;
        for y in 0..SCORE_BOTTOM {
            for x in 0..SCREEN_W {
                if plain.screen().get(x, y) != 0 {
                    let i = (((SCREEN_H - 1 - y) * SCREEN_W + x) * 4) as usize;
                    assert_eq!(without[i..i + 3], with[i..i + 3], "at {x}, {y}");
                    digits += 1;
                }
            }
        }
        assert!(digits > 200);
        // All of the score is above the line.
        let field = plain.on_screen();
        let below = (SCORE_BOTTOM..field.bottom).flat_map(|y| (0..SCREEN_W).map(move |x| (x, y)));
        assert!(below
            .into_iter()
            .all(|(x, y)| plain.screen().get(x, y) == 0));
    }

    #[test]
    fn a_rock_can_be_seen_through_any_number_of_explosions() {
        let mut g = alone();
        g.ship.sprite.visible = false;
        let (x, y) = (g.ship.sprite.x_pos as i32, g.ship.sprite.y_pos as i32);
        let (cx, cy) = (SCREEN_W / 2, g.on_screen().height() / 2);
        for _ in 0..6 {
            g.explosions.play_explo(x, y, &g.world, &mut g.events);
        }
        g.compose();
        // A rock's pixel in the middle of them, and space beside it.
        let rock = (1..=255).max_by_key(|&i| {
            let (r, gr, b) = g.palette.color(i);
            (r.abs_diff(90) < 9 && gr.abs_diff(90) < 9 && b.abs_diff(90) < 9) as u8
        });
        g.screen.pset(cx, cy, rock.unwrap());
        let black = agg_gui::Color::rgba(0.0, 0.0, 0.0, 1.0);
        let at = painted(&g, black);
        let (seen, beside) = (at(cx, cy), at(cx + 1, cy));
        let sum = |c: [u8; 3]| c.iter().map(|&c| c as u32).sum::<u32>();
        assert!(sum(beside) > sum(seen) + 200, "{beside:?} hides {seen:?}");
    }

    #[test]
    fn the_plates_cover_the_explosions_and_the_tally_shows_neither() {
        let mut g = alone();
        g.explosions.play_explo(5, 5, &g.world, &mut g.events);
        g.need_add_player = true;
        let looks: Vec<Look> = g.placed().iter().map(|p| p.look).collect();
        assert_eq!(looks, [Look::Red, Look::Overlay]);
        assert_eq!(g.light().len(), 1);
        // A closing level narrows down on the ship, and them with it.
        let black = agg_gui::Color::rgba(0.0, 0.0, 0.0, 1.0);
        g.state = Screen::Intermission;
        g.inter.close_level = 5;
        let (cx, cy) = (SCREEN_W / 2, g.on_screen().height() / 2);
        g.world
            .set_on_screen_rect(Rect::new(cx - 4, cy - 4, cx + 4, cy + 4));
        g.compose();
        let at = painted(&g, black);
        assert_ne!(at(cx, cy), [0, 0, 0]);
        assert!((-30..30).all(|d| (-4..4).contains(&d) || at(cx + d, cy) == [0, 0, 0]));

        g.inter.close_level = 0;
        assert!(g.placed().is_empty() && g.light().is_empty());
        g.state = Screen::Menu;
        assert!(g.placed().is_empty() && g.light().is_empty());
    }
}
