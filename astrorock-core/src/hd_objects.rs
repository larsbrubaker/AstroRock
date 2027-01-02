//! Collect models in the same two layers as the original playfield.
//! Each layer needs its own renderer because the window queues both scenes.
use super::*;
use crate::hd_fleet::{gloop_phase, Kind, Object, SHIELD_RATE};
impl Game {
    pub(super) fn ignite(
        &self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        field: &Rect,
        rocks: &HdRocks,
    ) -> (Vec<Blast>, Targets) {
        let mut bursts = Vec::new();
        for (i, s) in self
            .explosions
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible)
        {
            let (x, y) = self.world.map_to_screen(s.x_pos as i32, s.y_pos as i32);
            bursts.push(Blast::at(
                s,
                i,
                self.explosions.visual(i),
                (x as f32, y as f32),
                self.ahead,
            ));
        }
        self.pictures.blasts.get_or_init(Default::default).fire(
            ctx,
            game,
            field,
            &bursts,
            self.brightness(),
            false,
        );
        let mut targets = Targets::around(&bursts);
        for rock in self.rocks_shown() {
            rocks.target(&mut targets, rock);
        }
        let ship = &self.ship.sprite;
        if self.flying().0 && ship.visible {
            let (x, y) = self
                .world
                .map_to_screen(ship.x_pos as i32, ship.y_pos as i32);
            self.pictures.hd_ship.get_or_init(HdShip::new).target(
                &mut targets,
                center(x as f32, y as f32),
                turning::shown(ship, self.ahead),
                1.,
                self.ship.shield_on,
            );
        }

        (bursts, targets)
    }

    pub(super) fn paint_objects<'a>(
        &'a self,
        ctx: &mut dyn DrawCtx,
        game: (f64, f64, f64, f64),
        behind: bool,
        targets: Option<&mut crate::hd_blast::Targets>,
        lights: crate::hd_blast::Uniforms,
    ) {
        let mut models = Vec::new();
        let mut fallback = Vec::new();
        let mut add = |kind: Kind, s: &'a Sprite, munition: bool, frame_override: Option<f32>| {
            if !s.visible {
                return;
            }
            let (x, y) = self.world.map_to_screen(s.x_pos as i32, s.y_pos as i32);
            if !(-60..SCREEN_W + 60).contains(&x) || !(-60..SCREEN_H + 60).contains(&y) {
                return;
            }
            let recolor = match &s.blit {
                SpriteBlit::RemapSource(table) => self
                    .pictures
                    .recolors
                    .iter()
                    .position(|r| r == table.as_ref()),
                _ => None,
            };
            let variant = if munition {
                1
            } else {
                recolor.map_or(0, |i| 1 + i % 2)
            };
            let frame = frame_override.unwrap_or_else(|| match kind {
                Kind::Hunter | Kind::Bomber | Kind::Fast => turning::shown_in_steps(s, self.ahead),
                Kind::Shield => s.animation_time(self.ahead) * SHIELD_RATE,
                _ => s.cur_frame + s.frame_advance * self.ahead,
            });
            models.push(Object {
                kind,
                x: x as f32,
                y: y as f32,
                frame,
                variant,
            });
            if !matches!(kind, Kind::Hunter | Kind::Bomber | Kind::Fast) {
                fallback.push(self.place(
                    s,
                    s.current_art(),
                    recolor.map_or(Look::Plain, |i| Look::Recolored(i as u8)),
                ));
            }
        };
        let renderer = if behind {
            add(Kind::Speaker, &self.speaker.sprite, false, None);
            for (kind, s) in self.goodies.artwork() {
                add(kind, s, false, None);
            }
            &self.pictures.scenery
        } else {
            if self.gloops.num_gloops != 0 {
                for (i, s) in self.gloops.pool().iter().enumerate() {
                    let phase = gloop_phase(s.animation_time(self.ahead), i);
                    add(Kind::Gloop, s, false, Some(phase));
                }
            }
            for b in &self.bombers.bombs {
                for s in b.iter() {
                    add(Kind::Razor, s, true, None);
                }
            }
            if self.spikeballs.num_spikeballs != 0 {
                for (i, s) in self.spikeballs.pool().iter().enumerate() {
                    add(
                        Kind::Spike,
                        s,
                        false,
                        Some(self.spikeballs.hd_frame(i, self.ahead)),
                    );
                }
            }
            if self.flying().0 {
                for s in self.ship.bombs.iter() {
                    add(Kind::Razor, s, true, None);
                }
            }
            for (pool, kind) in [
                (self.hks.pool(), Kind::Hunter),
                (self.bombers.pool(), Kind::Bomber),
                (self.fastdeaths.pool(), Kind::Fast),
            ] {
                for s in pool {
                    add(kind, s, false, None);
                }
            }
            if let Some((x, y, frame, amount)) = self.spawnfx.incoming() {
                let (x, y) = self.world.map_to_screen(x, y);
                models.push(Object {
                    kind: Kind::Fast,
                    x: x as f32,
                    y: y as f32,
                    frame: frame + self.ahead,
                    variant: 1 + (amount * 100.) as usize,
                });
                let art = &self.pictures.fastdeath.frames[frame as usize % 32];
                fallback.push(Placed::at(art, Look::Plain, 1., x as f64, y as f64));
            }
            &self.pictures.fleet
        };
        let field = &self.world.on_screen_rect;
        if let Some(targets) = targets {
            for model in &models {
                targets.enemy(*model);
            }
        }
        if !models.is_empty()
            && !renderer.get_or_init(Fleet::default).paint_with_pose(
                ctx,
                game,
                field,
                models,
                self.brightness(),
                glam::Mat4::IDENTITY,
                lights,
            )
        {
            if !behind {
                fallback.extend(self.enemies());
            }
            self.pictures
                .made
                .paint(ctx, game, field, &fallback, &self.looks(), &self.palette);
        }
        if !behind && self.spawnfx.active() {
            let (dx, dy, w, h) = game;
            ctx.save();
            clip_to(ctx, game, field);
            ctx.translate(dx, dy + h);
            ctx.scale(w / 640., -h / 480.);
            ctx.set_blend_mode(agg_gui::CompOp::Plus);
            for &(x, y, c) in &self.spawnfx.sparks {
                let (x, y) = self.world.map_to_screen(x, y);
                let (r, g, b) = self.palette.color(c);
                for (radius, alpha) in [(1.9, 0.15), (0.57, 1.0)] {
                    ctx.set_fill_color(agg_gui::Color::rgba(
                        r as f32 / 255.,
                        g as f32 / 255.,
                        b as f32 / 255.,
                        alpha,
                    ));
                    ctx.begin_path();
                    ctx.circle(x as f64 + 0.5, y as f64 + 0.5, radius);
                    ctx.fill();
                }
            }
            ctx.restore();
        }
        if !behind {
            let shots: Vec<_> = self
                .hks
                .shots
                .iter()
                .flat_map(|p| p.iter())
                .filter(|s| s.visible)
                .map(|s| self.place(s, s.current_art(), Look::EnemyBolt))
                .collect();
            self.pictures
                .made
                .paint(ctx, game, field, &shots, &self.looks(), &self.palette);
        }
    }
}

impl Game {
    pub(crate) fn paint_monitor(&self, ctx: &mut dyn DrawCtx, game: (f64, f64, f64, f64)) {
        use Kind::*;
        let m = &self.menu.showcase;
        let Some((picture, view, seen)) = m.hd_subject(self.ahead) else {
            return;
        };
        let area = Rect::new(0, 0, SCREEN_W, SCREEN_H);
        let brightness = self.brightness() * seen;
        let x = picture.left + picture.art.hot_x as f64;
        let y = picture.top + picture.art.hot_y as f64;
        use glam::{Mat4, Vec3};
        let frame = view.frame;
        let pose = Mat4::from_scale(Vec3::splat(view.scale))
            * Mat4::from_rotation_x(view.pitch)
            * Mat4::from_rotation_y(view.roll);
        let shown = match m.cur {
            0 => self.pictures.hd_ship.get_or_init(HdShip::new).paint_pose(
                ctx,
                game,
                (x, y),
                frame,
                brightness,
                ShipEffects::default(),
                pose,
                Default::default(),
            ),
            6 => self.hd_rocks().unwrap().paint(
                ctx,
                game,
                &area,
                [Rock {
                    size: 0,
                    x: x as f32,
                    y: y as f32,
                    frame,
                }],
                brightness,
            ),
            _ => {
                let kind = match m.cur {
                    1 => Gloop,
                    2 => Spike,
                    3 => Bomber,
                    4 => Hunter,
                    5 => Fast,
                    7 => Guitar,
                    8 => Shield,
                    9 => Rapid,
                    10 => Spread,
                    11 => Razor,
                    12 => Power,
                    13 => Super,
                    14 => Life,
                    _ => unreachable!(),
                };
                let pose = if matches!(
                    kind,
                    Guitar | Razor | Power | Super | Spike | Spread | Rapid
                ) {
                    Mat4::from_rotation_z(view.roll)
                        * Mat4::from_rotation_x(view.pitch)
                        * Mat4::from_scale(Vec3::splat(view.scale))
                } else {
                    pose
                };
                self.pictures
                    .fleet
                    .get_or_init(Fleet::default)
                    .paint_with_pose(
                        ctx,
                        game,
                        &area,
                        [Object {
                            kind,
                            x: x as f32,
                            y: y as f32,
                            frame,
                            variant: 0,
                        }],
                        brightness,
                        pose,
                        Default::default(),
                    )
            }
        };
        if !shown {
            ctx.set_global_alpha(brightness as f64);
            m.made.paint(
                ctx,
                game,
                &area,
                &[picture],
                &self.looks(),
                &self.menu.palette,
            );
        }
    }
}
