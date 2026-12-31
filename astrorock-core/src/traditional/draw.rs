//! Drawing Traditional mode. The camera never moves, so a sprite hanging
//! over an edge is drawn on both sides of the screen; the 1997 camera only
//! ever needs the nearest copy.

use std::rc::Rc;

use super::{ShipState, Traditional};
use crate::assets;
use crate::font::{Font, Justify};
use crate::frame::{BlitMode, Frame};
use crate::game::{SCREEN_H, SCREEN_W};
use crate::rand::Rand;
use crate::sequence::{self, FrameSequence};
use crate::sprite::Sprite;

const NUM_STARS: usize = 40;
const STAR_COLOR: u8 = 15;
/// Beats the controls line stays up at the start of a run.
const HINT_BEATS: u32 = 150;

pub(super) struct Drawing {
    stars: Vec<(i32, i32)>,
    flames: Vec<Rc<FrameSequence>>,
    digits: Font,
    text: Font,
    life: Frame,
    red: [u8; 256],
    overlay: [u8; 256],
    game_over: Frame,
}

impl Drawing {
    pub fn new(rand: &mut Rand) -> Self {
        Self {
            stars: (0..NUM_STARS)
                .map(|_| {
                    let x = rand.rand(SCREEN_W as u32) as i32;
                    (x, rand.rand(SCREEN_H as u32) as i32)
                })
                .collect(),
            flames: [
                sequence::thrust0(),
                sequence::thrust1(),
                sequence::thrust2(),
                sequence::thrust3(),
                sequence::thrust4(),
            ]
            .iter()
            .map(|s| s.half_size())
            .collect(),
            digits: Font::score(),
            text: Font::astro(),
            life: assets::frame_from_indexed_png(assets::LIVES_PNG),
            red: assets::remap_table(assets::PLRRED_PAL),
            overlay: assets::remap_table(assets::TRANSRED_PAL),
            game_over: assets::frame_from_indexed_png(assets::ENDGAME_PNG),
        }
    }
}

/// Every copy of a sprite that touches the screen.
fn blit_wrapped(screen: &mut Frame, art: &Frame, x: f32, y: f32, mode: BlitMode) {
    let (left, top) = art.dest_top_left(x as i32, y as i32, false);
    for wrap_y in [-SCREEN_H, 0, SCREEN_H] {
        for wrap_x in [-SCREEN_W, 0, SCREEN_W] {
            screen.blit(art, &art.bounds(), left + wrap_x, top + wrap_y, mode);
        }
    }
}

fn draw_sprite(screen: &mut Frame, sprite: &Sprite) {
    if sprite.visible {
        blit_wrapped(
            screen,
            sprite.current_art(),
            sprite.x_pos,
            sprite.y_pos,
            BlitMode::Transparent0,
        );
    }
}

impl Traditional {
    /// Compose the whole 640x480 screen.
    pub fn draw(&self, screen: &mut Frame) {
        let d = &self.drawing;
        screen.erase(&screen.bounds());
        for &(x, y) in &d.stars {
            screen.pset(x, y, STAR_COLOR);
        }
        for sprite in self.explosions.iter() {
            draw_sprite(screen, sprite);
        }
        for rock in &self.rocks {
            draw_sprite(screen, &rock.sprite);
        }
        for shot in self.shots.iter().chain(&self.saucer_shots) {
            draw_sprite(screen, &shot.sprite);
        }
        if let Some(saucer) = &self.saucer {
            draw_sprite(screen, &saucer.sprite);
        }
        if self.ship.visible {
            let (x, y) = (self.ship.x_pos, self.ship.y_pos);
            blit_wrapped(
                screen,
                self.ship.current_art(),
                x,
                y,
                BlitMode::RemapSource(&d.red),
            );
            if self.thrusting {
                let flame = &d.flames[self.beats as usize % d.flames.len()];
                let art = &flame.frames[self.ship.cur_frame as usize % flame.frames.len()];
                blit_wrapped(screen, art, x, y, BlitMode::Transparent0);
            }
        }
        self.draw_status(screen);
    }

    fn draw_status(&self, screen: &mut Frame) {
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
        for i in 1..self.ships as i32 {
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
        if let ShipState::GameOver(_) = self.state {
            let art = &d.game_over;
            screen.blit(
                art,
                &art.bounds(),
                (SCREEN_W - art.width) / 2,
                (SCREEN_H - art.height) / 2,
                BlitMode::RemapDestOn1(&d.overlay),
            );
        }
    }
}
