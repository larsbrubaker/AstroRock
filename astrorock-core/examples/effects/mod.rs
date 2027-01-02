use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use agg_gui_wgpu::{HeadlessFrame, HeadlessGpu};
use astrorock_core::hd_ship::{HdShip, ShipEffects};

pub const CELL: usize = 72;

pub fn render(
    gpu: &HeadlessGpu,
    ship: &HdShip,
    heading: f32,
    effects: ShipEffects,
    zoom: usize,
) -> Vec<u8> {
    let side = CELL * zoom;
    let mut frame = HeadlessFrame::new(gpu, side as u32, side as u32);
    frame
        .try_render(Color::rgba(0.025, 0.025, 0.06, 1.0), |ctx| {
            let screen = (0.0, 0.0, 640.0 * zoom as f64, 480.0 * zoom as f64);
            ctx.save();
            ctx.translate(0.0, side as f64 - screen.3);
            assert!(ship.paint(ctx, screen, (35.5, 35.5), heading, 1.0, effects));
            ctx.restore();
        })
        .unwrap();
    frame.read_rgba().unwrap()
}
