//! Bake small, transparent HUD versions with the game's own lighting.
//! cargo run -p astrorock-core --example hud_icons -- assets/models
use agg_gui_wgpu::HeadlessGpu;
use astrorock_core::{
    hd_fleet::{Fleet, Kind, Object},
    hd_ship::HdShip,
    rect::Rect,
};
#[allow(dead_code)]
mod sheet;

fn main() {
    let gpu = HeadlessGpu::shared().unwrap();
    let ship = HdShip::new();
    let fleet = Fleet::default();
    let folder = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let side = 160;
    for (name, kind) in [
        ("life", Kind::Life),
        ("power", Kind::Power),
        ("super", Kind::Super),
        ("razor", Kind::Razor),
    ] {
        let pic = sheet::rendered(gpu, side, |ctx| {
            let zoom = match kind {
                Kind::Life => 3.4,
                _ => 5.0,
            };
            let area = (0.0, side as f64 - 480.0 * zoom, 640. * zoom, 480. * zoom);
            let c = side as f64 * 0.5 / zoom - 0.5;
            if matches!(kind, Kind::Life) {
                assert!(ship.paint(ctx, area, (c, c), 4.0, 1.0, Default::default()));
            } else {
                assert!(fleet.paint(
                    ctx,
                    area,
                    &Rect::new(0, 0, 640, 480),
                    [Object {
                        x: c as f32,
                        y: c as f32,
                        kind,
                        frame: 0.,
                        variant: 0,
                    }],
                    1.0
                ));
            }
        });
        let mut out = Vec::new();
        for row in pic.rgba.chunks(side) {
            for i in 0..side {
                let [r, g, b, a] = row[if matches!(kind, Kind::Power | Kind::Super) {
                    side - 1 - i
                } else {
                    i
                }];
                out.extend([r as u8, g as u8, b as u8, (a * 255.) as u8]);
            }
        }
        let mut png = png::Encoder::new(
            std::fs::File::create(folder.join(format!("hud-{name}.png"))).unwrap(),
            side as u32,
            side as u32,
        );
        png.set_color(png::ColorType::Rgba);
        png.write_header().unwrap().write_image_data(&out).unwrap();
    }
}
