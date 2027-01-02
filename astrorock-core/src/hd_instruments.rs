//! Reuse the models' real material and camera for small status icons.
//! These are baked with examples/hud_icons.rs, avoiding a scene per life.
use crate::game::{Game, Screen};
use agg_gui::{
    draw_ctx::{DrawCtx, ImageSampling},
    Color,
};
use std::sync::{Arc, OnceLock};

pub(super) fn icons(g: &Game, ctx: &mut dyn DrawCtx, (x, y, w, h): (f64, f64, f64, f64)) {
    if g.state == Screen::Menu {
        return;
    }
    static ART: OnceLock<[Arc<Vec<u8>>; 4]> = OnceLock::new();
    let files: [&[u8]; 4] = [
        include_bytes!("../../assets/models/hud-life.png"),
        include_bytes!("../../assets/models/hud-power.png"),
        include_bytes!("../../assets/models/hud-super.png"),
        include_bytes!("../../assets/models/hud-razor.png"),
    ];
    let images = ART.get_or_init(|| {
        files.map(|bytes| {
            let mut reader = png::Decoder::new(bytes).read_info().unwrap();
            let mut rgba = vec![0; reader.output_buffer_size()];
            reader.next_frame(&mut rgba).unwrap();
            Arc::new(rgba)
        })
    });
    ctx.save();
    ctx.set_global_alpha(g.brightness() as f64);
    ctx.clip_rect(x, y, w, h);
    ctx.translate(x, y);
    ctx.scale(w / 640., h / 480.);
    let icon = |ctx: &mut dyn DrawCtx, id: usize, x: f64, y: f64, side: f64, angle: f64| {
        ctx.save();
        ctx.translate(x, 480. - y);
        ctx.rotate(angle);
        ctx.draw_image_rgba_arc_sampled(
            &images[id],
            160,
            160,
            -side / 2.,
            -side / 2.,
            side,
            side,
            ImageSampling::Smooth,
        );
        ctx.restore();
    };
    let ship = &g.ship;
    let lives = g
        .traditional_on_screen()
        .map_or(ship.num_ships, |run| run.ships);
    for i in 1..lives.min(21) {
        icon(ctx, 0, 152.5 + 25. * (i - 1) as f64, 26.5, 25., 0.);
    }
    if g.state != Screen::Traditional {
        if ship.num_power_shots > 0 {
            icon(ctx, 1, 516., 421.5, 37., 0.59);
        }
        if ship.num_super_shots > 0 {
            icon(ctx, 2, 455.5, 433., 33., 0.43);
        }
        if ship.num_bombs > 0 {
            icon(ctx, 3, 577., 436., 20., 0.);
        }
        let mut dots = Vec::new();
        for i in [-1., 0., 1.] {
            if ship.num_rapids > 0 {
                dots.push((490.5, 23.5 + 6. * i));
            }
            if ship.num_spreads > 0 {
                dots.push((543.5, 23.5 + 6. * i));
                if i != 0. {
                    dots.push((543.5 + i * 6., 23.5 + 3.));
                    dots.push((543.5 + i * 12., 23.5));
                }
            }
        }
        for (r, c) in [
            (2.4, Color::from_rgb8(0, 44, 76)),
            (1.65, Color::from_rgb8(0, 157, 233)),
            (0.76, Color::from_rgb8(179, 250, 255)),
        ] {
            ctx.set_fill_color(c);
            ctx.fill_disjoint_circles(&dots, r);
        }
    }
    ctx.restore();
}
