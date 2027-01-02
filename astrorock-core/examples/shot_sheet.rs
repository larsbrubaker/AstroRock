//! A quarter-speed turn with the real player shot pools and HD renderer.
use agg_gui::Color;
use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};
use astrorock_core::{
    events::Events,
    hd_ship::{HdShip, ShipEffects},
    rand::Rand,
    rect::Rect,
    sequence,
    shots::{ShotTier, Shots},
    sprite::Sprite,
    virtual_frame::VirtualFrame,
};

fn main() {
    let gpu = HeadlessGpu::shared().expect("a GPU");
    let model = HdShip::new();
    let mut world = VirtualFrame::new(2048, 1024);
    world.set_on_screen_rect(Rect::new(0, 0, 640, 480));
    let mut ship = Sprite::new();
    ship.x_pos = 1024.0;
    ship.y_pos = 512.0;
    ship.x_delta = 0.0;
    ship.y_delta = 0.0;
    ship.frame_advance = 0.5;
    world.move_point_to_center(1024, 512);
    let out = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let path = std::path::Path::new(&out).join("shots.png");
    let mut animation = png::Encoder::new(std::fs::File::create(path).unwrap(), 480, 480);
    animation.set_color(png::ColorType::Rgba);
    animation.set_animated(256, 0).unwrap();
    animation.set_frame_delay(1, 30).unwrap();
    let mut writer = animation.write_header().unwrap();
    let mut rand = Rand::new();
    let mut events = Events::new();
    for (tier, seq) in [
        (ShotTier::Normal, sequence::shot01()),
        (ShotTier::Power, sequence::shot02()),
        (ShotTier::Super, sequence::shot03()),
        (ShotTier::Normal, sequence::shot01()),
    ] {
        let mut shots = Shots::new(seq, tier, 15);
        for beat in 0..16 {
            ship.cur_frame += 0.5;
            shots.update(&Rect::new(0, 0, 2048, 1024), &mut rand);
            if beat % 8 == 0 {
                assert!(shots.fire(&ship, ship.cur_frame > 24.0, &mut events));
            }
            for sub in 0..4 {
                let ahead = sub as f32 / 4.0;
                let age = (beat % 8) as f32 + ahead;
                let mut frame = HeadlessFrame::new(gpu, 480, 480);
                frame
                    .try_render(Color::rgba(0.025, 0.025, 0.06, 1.0), |ctx| {
                        let screen = (-721.5, -478.5, 1920.0, 1440.0);
                        model.paint_shots(ctx, screen, &world, &shots, &ship, ahead);
                        assert!(model.paint(
                            ctx,
                            screen,
                            (320.0, 240.0),
                            ship.cur_frame - 0.5 * (1.0 - ahead),
                            1.0,
                            ShipEffects {
                                shot: Some((tier, age)),
                                shield_phase: Some((ship.cur_frame * 2.0 - 1.0 + ahead) / 30.0),
                                thrust: None,
                            }
                        ));
                    })
                    .unwrap();
                writer
                    .write_image_data(&frame.read_rgba().unwrap())
                    .unwrap();
            }
        }
    }
    writer.finish().unwrap();
}
