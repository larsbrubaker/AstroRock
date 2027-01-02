//! # Frame composition — the port of `DrawFrame`/`DrawPlayField`
//!
//! The draw half of `game.rs` (which owns the state and the 30 Hz
//! update half): each frame erases the play field, draws the world
//! through the wrapping camera, then adds the per-state layer — stat
//! bar and radar, the intermission iris box, or the sliding bonus tally.
//! In HD the window draws the rocks too.
//! The ship, the enemies that turn, the explosions and the press-enter/game-over plates go over
//! it in the window (play_pictures.rs).

use crate::game::{Game, Screen, SCREEN_W};
use crate::play_pictures::SCORE_BOTTOM;
use crate::radar;
use crate::settings::Graphics;
use crate::traditional::Traditional;

impl Game {
    /// Draw the whole radar pass (`RadarDrawOn`s + `RadarDraw`).
    fn draw_radar(&mut self) {
        radar::plot_world(
            &mut self.radar,
            &self.world,
            &self.rocks,
            &self.gloops,
            &self.hks,
            &self.bombers,
            &self.spikeballs,
            &self.fastdeaths,
            &self.speaker.sprite,
            &self.ship.sprite,
        );
        self.radar.draw(&mut self.screen, 255, 395);
    }

    /// The Traditional run being shown: it paints what moves by itself.
    pub(crate) fn traditional_on_screen(&self) -> Option<&Traditional> {
        self.traditional
            .as_ref()
            .filter(|_| self.state == Screen::Traditional)
    }

    /// Compose one frame into the indexed back buffer (`DrawFrame`).
    pub fn compose(&mut self) {
        self.compose_surface(false);
    }

    /// The accelerated window supplies high resolution status icons. An
    /// indexed capture or a CPU window needs the originals in the frame.
    pub(crate) fn compose_surface(&mut self, gpu: bool) {
        let hd_icons = gpu && self.menu.graphics == Graphics::Hd;
        self.show_plates();
        // The start screen replaces the whole 640x480 (own palette).
        if self.state == Screen::Menu {
            self.menu.draw(&mut self.screen, &self.fades);
            return;
        }

        if self.state == Screen::Traditional {
            if let Some(run) = &self.traditional {
                run.draw_backdrop(
                    &mut self.screen,
                    self.menu.graphics == Graphics::Hd,
                    hd_icons,
                );
                return;
            }
        }

        let iris = self.state == Screen::Intermission && self.inter.close_level > 0;
        let tally = self.state == Screen::Intermission && !iris;
        let on_screen = self.on_screen();

        // `DrawPlayField`: camera follows the local player.
        if !tally {
            self.world
                .move_point_to_center(self.ship.sprite.x_pos as i32, self.ship.sprite.y_pos as i32);
        }

        // `pScreen->Erase(&OnScreenRect)` — only the play field; the
        // stat bar recomposes over the bottom every frame.
        self.screen.erase(&on_screen);

        // The tally screen erases the field and draws only the window
        // ("a cheep hack so that I don't get a frame of the
        // intermission screen when there is no bonus to count").
        if !tally {
            let hd = self.menu.graphics == Graphics::Hd;
            self.space.clear();
            if !hd {
                for &(x, y) in &self.stars {
                    self.world.pset(&mut self.screen, x, y, 15);
                }
                self.speaker.sprite.draw(&self.world, &mut self.screen);
                if self.explosions.iter().any(|s| s.visible) {
                    self.space.extend_from_slice(&self.screen.bits);
                }
                self.goodies.draw(&self.world, &mut self.screen);
                self.rocks.draw(&self.world, &mut self.screen);
            }
            if hd {
                // Keep every palette roll even when models replace sprites.
                self.gloops.choose_colors(&mut self.local_rand);
                self.hks.choose_colors(&mut self.local_rand);
                self.bombers.choose_colors(&mut self.local_rand);
                self.spikeballs.choose_colors(&mut self.local_rand);
            } else {
                self.gloops
                    .draw(&self.world, &mut self.screen, &mut self.local_rand);
                self.hks
                    .draw(&self.world, &mut self.screen, &mut self.local_rand);
                self.bombers
                    .draw(&self.world, &mut self.screen, &mut self.local_rand);
                self.spikeballs
                    .draw(&self.world, &mut self.screen, &mut self.local_rand);
            }
            self.spawnfx.draw(
                &self.world,
                &mut self.screen,
                &mut self.radar,
                &mut self.local_rand,
                &self.fades,
                hd,
            );
        }

        // The score is printed over the play field, and the enemies go
        // between the two.
        self.under_score.clear();
        if self.menu.graphics == Graphics::Hd || !self.enemies().is_empty() {
            let band = (SCORE_BOTTOM * SCREEN_W) as usize;
            self.under_score
                .extend_from_slice(&self.screen.bits[..band]);
        }

        match self.state {
            Screen::Menu | Screen::Traditional => {}
            Screen::Demo => {
                // `STATE_PLAYINGDEMO` draws the full play field.
                self.ship.draw(
                    &self.world,
                    &mut self.screen,
                    self.menu.graphics == Graphics::Hd,
                );
                self.statbar
                    .draw_mode(&mut self.screen, &self.ship, self.level as u32, hd_icons);
                self.draw_radar();
            }
            Screen::Playing => {
                self.ship.draw(
                    &self.world,
                    &mut self.screen,
                    self.menu.graphics == Graphics::Hd,
                );
                // `DrawStats` runs last in DrawPlayField; the radar
                // draws after it, onto the bar (`RadarDraw(255,395)`).
                self.statbar
                    .draw_mode(&mut self.screen, &self.ship, self.level as u32, hd_icons);
                self.draw_radar();
            }
            Screen::Intermission => {
                if iris {
                    self.ship.draw(
                        &self.world,
                        &mut self.screen,
                        self.menu.graphics == Graphics::Hd,
                    );
                    // `pScreen->Box(&InterBox, 184)`.
                    let rect = self.inter.shrink_rect(&on_screen);
                    self.screen.box_outline(&rect, 184);
                } else if self.inter.total_bonus > 0 || self.inter.raising > 0 {
                    self.inter.draw(&mut self.screen);
                }
                self.statbar
                    .draw_mode(&mut self.screen, &self.ship, self.level as u32, hd_icons);
                self.draw_radar();
            }
            Screen::GameOver => {
                self.statbar
                    .draw_mode(&mut self.screen, &self.ship, self.level as u32, hd_icons);
                self.draw_radar();
            }
        }
    }
}
