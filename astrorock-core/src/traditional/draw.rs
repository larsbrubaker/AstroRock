//! Drawing Traditional mode, in two layers: the 640x480 screen has what
//! stays put, and what moves goes over it at exact positions (smooth.rs).
//! The camera never moves, so a sprite hanging over an edge is drawn on
//! both sides of the screen.

use crate::{
    hd_fleet::{Fleet, Kind, Object},
    hd_ship::{HdShip, ShipEffects},
};
use std::{cell::OnceCell, rc::Rc};

use agg_gui::draw_ctx::DrawCtx;

use super::saucer::{BIG_SCALE, SMALL_SCALE};
use super::{screen_rect, Rock, ShipState, Traditional};
use crate::assets;
use crate::font::{Font, Justify};
use crate::frame::{BlitMode, Frame};
use crate::game::{SCREEN_H, SCREEN_W};
use crate::hd_blast::{center, Blast, Effects, Targets};
use crate::hd_rocks::{self, HdRocks};
use crate::palette::Palette;
use crate::rand::Rand;
use crate::sequence::{self, FrameSequence};
use crate::smooth::{place_wrapped, Look, Looks, Pictures, Placed};
use crate::sprite::Sprite;
use crate::turning;

const NUM_STARS: usize = 40;
const STAR_COLOR: u8 = 15;
/// Beats the controls line stays up at the start of a run.
const HINT_BEATS: u32 = 150;

pub(super) struct Drawing {
    blasts: OnceCell<crate::hd_blast::Blasts>,
    hd_ship: OnceCell<HdShip>,
    fleet: OnceCell<Fleet>,
    stars: Vec<(i32, i32)>,
    /// Full-size art for what collides at a smaller one.
    ship: Rc<FrameSequence>,
    shot: Rc<FrameSequence>,
    saucer: Rc<FrameSequence>,
    saucer_shot: Rc<FrameSequence>,
    flames: [Rc<FrameSequence>; 5],
    pictures: Pictures,
    digits: Font,
    text: Font,
    life: Frame,
    red: [u8; 256],
    overlay: [u8; 256],
    game_over: Frame,
}

/// The picture in `art` for the frame a sprite is on.
fn frame_of<'a>(art: &'a FrameSequence, sprite: &Sprite) -> &'a Frame {
    &art.frames[sprite.cur_frame as usize % art.frames.len()]
}

impl Drawing {
    pub fn new(rand: &mut Rand) -> Self {
        Self {
            blasts: OnceCell::new(),
            hd_ship: OnceCell::new(),
            fleet: OnceCell::new(),
            stars: (0..NUM_STARS)
                .map(|_| {
                    let x = rand.rand(SCREEN_W as u32) as i32;
                    (x, rand.rand(SCREEN_H as u32) as i32)
                })
                .collect(),
            ship: sequence::ship(),
            shot: sequence::shot01(),
            saucer: sequence::gloop(),
            saucer_shot: sequence::shothk(),
            flames: [
                sequence::thrust0(),
                sequence::thrust1(),
                sequence::thrust2(),
                sequence::thrust3(),
                sequence::thrust4(),
            ],
            pictures: Pictures::default(),
            digits: Font::score(),
            text: Font::astro(),
            life: assets::frame_from_indexed_png(assets::LIVES_PNG),
            red: assets::remap_table(assets::PLRRED_PAL),
            overlay: assets::remap_table(assets::TRANSRED_PAL),
            game_over: assets::frame_from_indexed_png(assets::ENDGAME_PNG),
        }
    }
}

impl Traditional {
    /// Compose what stays put: the stars, the score and the ships left.
    /// The rest is [`Self::paint`]ed over it.
    pub(crate) fn draw_backdrop(&self, screen: &mut Frame, hd: bool, hd_icons: bool) {
        screen.erase(&screen.bounds());
        if !hd {
            for &(x, y) in &self.drawing.stars {
                screen.pset(x, y, STAR_COLOR);
            }
        }
        self.draw_status(screen, hd_icons);
    }

    /// Everything that moves, `ahead` (0 to 1) of the way into the next beat,
    /// back to front.
    #[cfg(test)]
    pub(super) fn placed(&self, ahead: f32) -> Vec<Placed<'_>> {
        [
            self.under_rocks(ahead),
            self.rock_pictures(ahead),
            self.over_rocks(ahead, false),
        ]
        .concat()
    }

    /// Where a sprite is by then.
    fn at(sprite: &Sprite, ahead: f32) -> (f32, f32) {
        (
            sprite.x_pos + sprite.x_delta * ahead,
            sprite.y_pos + sprite.y_delta * ahead,
        )
    }

    fn place<'a>(
        out: &mut Vec<Placed<'a>>,
        sprite: &Sprite,
        ahead: f32,
        art: &'a Frame,
        look: Look,
        (scale, turn): (f64, f64),
    ) {
        if sprite.visible {
            let (x, y) = Self::at(sprite, ahead);
            let picture = Placed::at(art, look, scale, x as f64, y as f64);
            place_wrapped(out, picture.turned(turn));
        }
    }

    fn rock_pictures(&self, ahead: f32) -> Vec<Placed<'_>> {
        let mut out = Vec::new();
        for Rock { sprite, .. } in &self.rocks {
            let art = sprite.current_art();
            Self::place(&mut out, sprite, ahead, art, Look::Plain, (1.0, 0.0));
        }
        out
    }

    /// The rocks for the models of them, with what hangs over an edge again
    /// on the other side.
    fn rocks_shown(&self, ahead: f32) -> impl Iterator<Item = hd_rocks::Rock> + '_ {
        let around = [-1.0, 0.0, 1.0];
        let images = around.map(|y| around.map(|x| (x, y)));
        self.rocks.iter().flat_map(move |rock| {
            let (x, y) = Self::at(&rock.sprite, ahead);
            let frame = rock.sprite.cur_frame + rock.sprite.frame_advance * ahead;
            let size = rock.size as usize;
            images
                .into_iter()
                .flatten()
                .map(move |(across, down)| hd_rocks::Rock {
                    size,
                    x: x + across * SCREEN_W as f32,
                    y: y + down * SCREEN_H as f32,
                    frame,
                })
        })
    }

    fn under_rocks(&self, ahead: f32) -> Vec<Placed<'_>> {
        let d = &self.drawing;
        let mut out = Vec::new();
        let mut place_turned = |sprite, art, look, scale, turn| {
            Self::place(&mut out, sprite, ahead, art, look, (scale, turn));
        };
        // First: their light goes behind whatever has to be dodged.
        for sprite in self.explosions.iter().filter(|s| s.visible) {
            place_turned(sprite, sprite.current_art(), Look::Glow, 1.0, 0.0);
        }
        let (heading, turn) = turning::nearest(turning::shown(&self.ship, ahead));
        let hull = &d.ship.frames[heading];
        place_turned(&self.ship, hull, Look::Red, 0.5, turn);
        if self.thrusting {
            let flame = &d.flames[self.beats as usize % d.flames.len()];
            place_turned(&self.ship, &flame.frames[heading], Look::Plain, 0.5, turn);
        }
        out
    }

    fn over_rocks(&self, ahead: f32, hd: bool) -> Vec<Placed<'_>> {
        let d = &self.drawing;
        let mut out = Vec::new();
        for shot in &self.shots {
            let s = &shot.sprite;
            let art = frame_of(&d.shot, s);
            let age = (super::SHOT_LIFE - shot.life) as f32 + ahead;
            if hd && age < 3.0 && s.visible {
                // At half scale the barrels are five pixels apart and the
                // faster arcade shot reaches their common path in three beats.
                let model = d.hd_ship.get_or_init(HdShip::new);
                let angle = crate::turning::degrees(shot.heading);
                let lead = glam::Vec2::new(
                    crate::fixed_trig::sin_d(angle),
                    -crate::fixed_trig::cos_d(angle),
                ) * super::SHOT_SPEED;
                let heading = if age < 1.0 {
                    turning::shown(&self.ship, ahead)
                } else {
                    shot.heading
                };
                let center = glam::Vec2::from(Self::at(s, ahead));
                for muzzle in model.muzzle_offsets(heading) {
                    let pos = center + (0.5 * muzzle - lead) * (1. - age / 3.);
                    place_wrapped(
                        &mut out,
                        Placed::at(art, Look::PlayerBolt, 0.5, pos.x as f64, pos.y as f64),
                    );
                }
            } else {
                Self::place(
                    &mut out,
                    s,
                    ahead,
                    art,
                    if hd { Look::PlayerBolt } else { Look::Plain },
                    (0.5, 0.0),
                );
            }
        }
        for shot in &self.saucer_shots {
            let s = &shot.sprite;
            Self::place(
                &mut out,
                s,
                ahead,
                frame_of(&d.saucer_shot, s),
                if hd { Look::EnemyBolt } else { Look::Plain },
                (0.5, 0.0),
            );
        }
        if let Some(saucer) = &self.saucer {
            let scale = if saucer.small { SMALL_SCALE } else { BIG_SCALE };
            let art = frame_of(&d.saucer, &saucer.sprite);
            Self::place(
                &mut out,
                &saucer.sprite,
                ahead,
                art,
                Look::Plain,
                (scale, 0.0),
            );
        }
        if let ShipState::GameOver(_) = self.state {
            out.push(Placed::centered(
                &d.game_over,
                Look::Overlay,
                &screen_rect(),
            ));
        }
        out
    }

    /// Draw what moves over the game surface, which is at `game` (x, y, w,
    /// h) in the window. `hd` has the models of the rocks and how bright they
    /// are, where those are to be drawn.
    pub(crate) fn paint(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        ahead: f32,
        palette: &Palette,
        hd: Option<(&HdRocks, f32)>,
    ) {
        let d = &self.drawing;
        let looks = Looks {
            red: &d.red,
            overlay: &d.overlay,
            recolors: &[],
        };
        let paint = |ctx: &mut dyn DrawCtx, placed: &[Placed]| {
            let pictures = &d.pictures;
            pictures.paint(ctx, game, &screen_rect(), placed, &looks, palette);
        };
        let under = self.under_rocks(ahead);
        let mut fx = Effects::default();
        let mut bursts = Vec::new();
        let blasts = under.partition_point(|p| p.look == Look::Glow);
        if let Some((rocks, brightness)) = hd {
            if self.explosions.iter().any(|s| s.visible) {
                for (i, s) in self
                    .explosions
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.visible)
                {
                    bursts.push(Blast::at(
                        s,
                        i,
                        self.explosions.visual(i),
                        Self::at(s, ahead),
                        ahead,
                    ));
                }
                let mut targets = Targets::around(&bursts);
                for rock in self.rocks_shown(ahead) {
                    if (-110.0..750.).contains(&rock.x) && (-110.0..590.).contains(&rock.y) {
                        rocks.target(&mut targets, rock);
                    }
                }
                for dx in [-640., 0., 640.] {
                    for dy in [-480., 0., 480.] {
                        if self.ship.visible {
                            let (x, y) = Self::at(&self.ship, ahead);
                            d.hd_ship.get_or_init(HdShip::new).target(
                                &mut targets,
                                center(x + dx, y + dy),
                                turning::shown(&self.ship, ahead),
                                0.5,
                                false,
                            );
                        }
                        if let Some(s) = &self.saucer {
                            let (x, y) = Self::at(&s.sprite, ahead);
                            targets.ball(center(x + dx, y + dy), if s.small { 5. } else { 10. });
                        }
                    }
                }
                fx = d
                    .blasts
                    .get_or_init(Default::default)
                    .simulate(&bursts, &targets, true);
            }
            crate::smooth::stars(ctx, game, &screen_rect(), d.stars.iter().copied());
            if !bursts.is_empty() {
                d.blasts.get_or_init(Default::default).fire(
                    ctx,
                    game,
                    &screen_rect(),
                    &bursts,
                    brightness,
                    true,
                );
            }
            let mut drawn = false;
            if self.ship.visible {
                let ship = d.hd_ship.get_or_init(HdShip::new);
                let (x, y) = Self::at(&self.ship, ahead);
                let (dx, dy, w, h) = game;
                let effects = ShipEffects {
                    shot: self.shots.last().map(|s| {
                        (
                            crate::shots::ShotTier::Normal,
                            (super::SHOT_LIFE - s.life) as f32 + ahead,
                        )
                    }),
                    thrust: self.thrusting.then_some(self.beats as usize % 5),
                    shield_phase: None,
                };
                ctx.save();
                crate::smooth::clip_to(ctx, game, &screen_rect());
                for ox in [-640., 0., 640.] {
                    for oy in [-480., 0., 480.] {
                        let (sx, sy) = (x as f64 + ox, y as f64 + oy);
                        if (-18.0..658.0).contains(&sx) && (-18.0..498.0).contains(&sy) {
                            drawn |= ship.paint_pose(
                                ctx,
                                (dx, dy + h * 0.5, w * 0.5, h * 0.5),
                                (2. * sx, 2. * sy),
                                turning::shown(&self.ship, ahead),
                                brightness,
                                effects,
                                glam::Mat4::IDENTITY,
                                fx.ship(center(x, y), 0.5),
                            );
                        }
                    }
                }
                ctx.restore();
            }
            if !drawn {
                paint(ctx, &under[blasts..]);
            }
        } else {
            paint(ctx, &under);
        }
        let modeled = hd.is_some_and(|(rocks, brightness)| {
            let shown = self.rocks_shown(ahead);
            rocks.paint_lit(ctx, game, &screen_rect(), shown, brightness, fx.lights)
        });
        if !modeled {
            paint(ctx, &self.rock_pictures(ahead));
        }
        let mut over = self.over_rocks(ahead, hd.is_some());
        if let Some((_, brightness)) = hd {
            let mut saucers = Vec::new();
            for p in &mut over {
                if p.look == Look::Overlay {
                    p.look = Look::HdOverlay;
                    continue;
                }
                if p.look == Look::Plain {
                    let s = &self.saucer.as_ref().unwrap().sprite;
                    saucers.push(Object {
                        kind: Kind::Gloop,
                        x: (p.left + p.art.hot_x as f64 * p.scale) as f32,
                        y: (p.top + p.art.hot_y as f64 * p.scale) as f32,
                        frame: crate::hd_fleet::gloop_phase(s.animation_time(ahead), 0),
                        variant: if p.scale == BIG_SCALE { 3 } else { 4 },
                    });
                }
            }
            let first =
                over.partition_point(|p| matches!(p.look, Look::PlayerBolt | Look::EnemyBolt));
            paint(ctx, &over[..first]);
            if !saucers.is_empty()
                && d.fleet.get_or_init(Fleet::default).paint_with_pose(
                    ctx,
                    game,
                    &screen_rect(),
                    saucers,
                    brightness,
                    glam::Mat4::IDENTITY,
                    fx.lights,
                )
            {
                over.retain(|p| p.look != Look::Plain);
            }
            if !bursts.is_empty()
                && !d.blasts.get_or_init(Default::default).sparks(
                    ctx,
                    game,
                    &screen_rect(),
                    &fx,
                    brightness,
                    true,
                )
            {
                paint(ctx, &under[..blasts]);
            }
            paint(ctx, &over[first..]);
        } else {
            paint(ctx, &over);
        }
    }

    fn draw_status(&self, screen: &mut Frame, hd: bool) {
        let d = &self.drawing;
        d.digits.print(
            screen,
            20,
            20,
            &format!("{:06}", self.score),
            Justify::Left,
            BlitMode::Transparent0,
        );
        d.digits.print(
            screen,
            SCREEN_W - 20,
            20,
            &self.wave.to_string(),
            Justify::Right,
            BlitMode::Transparent0,
        );
        // The ships still to come, as on the 1997 screen.
        for i in 1..if hd { 1 } else { self.ships as i32 } {
            screen.blit(
                &d.life,
                &d.life.bounds(),
                140 + (i - 1) * d.life.width,
                14,
                BlitMode::RemapSource(&d.red),
            );
        }
        if self.beats < HINT_BEATS {
            d.text.print(
                screen,
                SCREEN_W / 2,
                SCREEN_H - 40,
                "SHIELD KEY: HYPERSPACE",
                Justify::Center,
                BlitMode::Transparent0,
            );
        }
    }
}
