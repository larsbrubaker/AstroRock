use super::*;

const PHONES: [(f64, f64); 9] = [
    (844.0, 390.0),
    (390.0, 844.0),
    (932.0, 430.0),
    (667.0, 375.0),
    (360.0, 640.0),
    (640.0, 360.0),
    (320.0, 480.0),
    (568.0, 320.0),
    (1024.0, 768.0), // a tablet, whose screen is the picture's own shape
];

fn middle(r: &GuiRect) -> (f64, f64) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

/// Round buttons: how far apart their rims are, negative when they overlap.
fn rims_apart(a: &GuiRect, b: &GuiRect) -> f64 {
    let ((ax, ay), (bx, by)) = (middle(a), middle(b));
    (ax - bx).hypot(ay - by) - (a.width + b.width) / 2.0
}

fn overlaps_picture(r: &GuiRect, (x, y, w, h): (f64, f64, f64, f64)) -> bool {
    let e = 0.01;
    r.x + e < x + w && x + e < r.x + r.width && r.y + e < y + h && y + e < r.y + r.height
}

fn inside(r: &GuiRect, w: f64, h: f64) -> bool {
    r.x >= -0.01 && r.y >= -0.01 && r.x + r.width <= w + 0.01 && r.y + r.height <= h + 0.01
}

fn always_shown(r: &TouchRects) -> Vec<(String, GuiRect)> {
    let mut all: Vec<_> = r
        .thumbs
        .iter()
        .map(|(t, r)| (format!("{t:?}"), *r))
        .collect();
    all.push(("menu".into(), r.menu));
    all.push(("gear".into(), r.gear));
    all
}

#[test]
fn phone_buttons_stay_beside_the_picture_and_apart() {
    for size in TouchSize::ALL {
        for (w, h) in PHONES {
            let r = touch_rects(w, h, size);
            let all = always_shown(&r);
            for (i, (name, a)) in all.iter().enumerate() {
                let at = format!("{size:?} {w}x{h}: {name}");
                assert!(inside(a, w, h), "{at} leaves the window");
                assert!(!overlaps_picture(a, r.game), "{at} covers the picture");
                assert!(a.width >= 40.0, "{at} is too small: {}", a.width);
                for (other, b) in &all[i + 1..] {
                    assert!(rims_apart(a, b) >= 3.0, "{at} touches {other}");
                }
            }
        }
    }
}

#[test]
fn a_phone_keeps_the_picture_as_large_as_its_screen_allows() {
    let side = touch_rects(844.0, 390.0, TouchSize::M);
    assert!((side.game.3 - 390.0).abs() < 0.01, "landscape: full height");
    let up = touch_rects(390.0, 844.0, TouchSize::M);
    assert!((up.game.2 - 390.0).abs() < 0.01, "portrait: full width");
    assert!((up.game.1 + up.game.3 - 844.0).abs() < 0.01, "at the top");
}

#[test]
fn each_button_size_is_larger_than_the_last() {
    for (w, h) in [(844.0, 390.0), (390.0, 844.0), (1024.0, 768.0)] {
        let px = TouchSize::ALL.map(|s| touch_rects(w, h, s).thumbs[0].1.width);
        assert!(px.windows(2).all(|p| p[0] < p[1]), "{w}x{h}: {px:?}");
    }
}

#[test]
fn a_thumb_near_a_button_presses_that_one() {
    for (w, h) in PHONES {
        let r = touch_rects(w, h, TouchSize::M);
        for (thumb, rect) in r.thumbs {
            let (x, y) = middle(&rect);
            assert_eq!(r.thumb_at(x, y), Some(thumb));
        }
        assert_eq!(r.thumb_at(1.0, 1.0), Some(Thumb::Left), "{w}x{h}: corner");
        assert_eq!(r.thumb_at(w - 1.0, 1.0), Some(Thumb::Fire), "{w}x{h}");
        for tap in [&r.gear, &r.menu] {
            let (x, y) = middle(tap);
            assert_eq!(r.thumb_at(x, y), None, "{w}x{h}: not for the thumbs");
        }
    }
}

#[test]
fn the_gear_panel_fits_every_screen() {
    for (w, h) in PHONES {
        let r = touch_rects(w, h, TouchSize::M);
        let p = &r.panel;
        assert!(inside(&p.frame, w, h), "{w}x{h}");
        let mut all = vec![p.music, p.sfx, p.fullscreen];
        all.extend(p.sizes);
        for (i, a) in all.iter().enumerate() {
            let f = &p.frame;
            assert!(a.x >= f.x && a.y >= f.y);
            assert!(a.x + a.width <= f.x + f.width && a.y + a.height <= f.y + f.height);
            assert!(all[i + 1..].iter().all(|b| rims_apart(a, b) >= 3.0));
        }
        assert!(
            rims_apart(&p.music, &r.gear) >= 3.0,
            "{w}x{h}: gear closes it"
        );
    }
}

#[test]
fn a_wide_window_has_the_picture_in_the_middle_at_full_height() {
    let d = desktop_rects(1280.0, 720.0);
    assert_eq!(d.game, (160.0, 0.0, 960.0, 720.0));
    assert!(d.buttons.iter().all(|b| b.width == 72.0));
}

#[test]
fn desktop_buttons_never_cover_the_picture() {
    for (w, h) in [
        (1280.0, 720.0),
        (1100.0, 800.0), // room for one side only
        (1024.0, 768.0),
        (800.0, 600.0),
        (600.0, 1000.0),
        (1000.0, 200.0),
        (3440.0, 1440.0),
        (400.0, 300.0),
    ] {
        let d = desktop_rects(w, h);
        let (x, y, gw, gh) = d.game;
        assert!(inside(&GuiRect::new(x, y, gw, gh), w, h), "{w}x{h}");
        assert!((gw / gh - 4.0 / 3.0).abs() < 0.001);
        for (i, b) in d.buttons.iter().enumerate() {
            assert!(inside(b, w, h), "{w}x{h}: {b:?}");
            assert!(!overlaps_picture(b, d.game), "{w}x{h}: {b:?}");
            assert!(d.buttons[i + 1..].iter().all(|o| rims_apart(b, o) >= 3.0));
        }
    }
}
