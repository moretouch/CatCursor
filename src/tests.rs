use crate::{
    coat::{Coat, COATS},
    render::*,
    rig::*,
};
#[test]
fn contact_sheet() {
    let mut sheet = vec![179u8; 960 * 720 * 3];
    let mut surface = Surface::new(160., 1., 34.);
    let mut frame = vec![0; 160 * 160];
    for i in 0..24 {
        let clip = CLIPS[i % 17];
        surface.cat(
            &clip.pose(if i == 11 { 0.67 } else { 0.45 }),
            if i < 17 { -0.65 } else { (i - 17) as f32 * 0.6 },
            COATS[i % COATS.len()],
        );
        if i == 16 {
            let mut ball = Surface::new(160., 1., 34.);
            ball.origin += vec2(-34., 17.) * 2.;
            Yarn::new(HOME).draw(&mut ball);
            for (d, &c) in surface.pixels.iter_mut().zip(&ball.pixels) {
                *d = c + alpha(*d, 1. - (c >> 24) as f32 / 255.);
            }
        }
        surface.resolve(&mut frame);
        assert!(frame.iter().filter(|v| **v != 0).count() > 1600, "{clip:?}");
        for (j, v) in frame.iter().enumerate() {
            let k = (i / 6 * 180 + j / 160) * 960 + i % 6 * 160 + j % 160;
            for c in 0..3 {
                sheet[k * 3 + c] = ((v >> (16 - 8 * c)) as u8)
                    .saturating_add(((255 - (v >> 24)) * 179 / 255) as u8)
            }
        }
    }
    let mut e = png::Encoder::new(std::fs::File::create("target/poses.png").unwrap(), 960, 720);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&sheet).unwrap();
}
use crate::{cat::Cat, yarn::Yarn};
use glam::{vec2, Vec2};
use Clip::*;
const DT: f32 = 1. / 120.;
const SIZE: Vec2 = vec2(1920., 1080.);
const HOME: Vec2 = vec2(800., 500.);
fn hold(cat: &mut Cat, cursor: Vec2, n: usize) {
    for _ in 0..n {
        cat.update(cursor, SIZE, DT)
    }
}
#[test]
fn rest_wake_and_chase() {
    let mut c = Cat::new(HOME);
    for (n, action) in [(125, Sit), (150, Lie), (200, Sleep)] {
        hold(&mut c, HOME, n);
        assert_eq!(c.clip, action)
    }
    let far = HOME + vec2(600., 0.);
    hold(&mut c, far, 1);
    assert_eq!(c.clip, Wake);
    hold(&mut c, far, 90);
    assert_eq!(c.clip, Wake);
    hold(&mut c, far, 6);
    assert_eq!(c.clip, Run);
    hold(&mut c, far, 90);
    assert_eq!(c.clip, Idle);
}
#[test]
fn queued_paws_and_scroll() {
    let mut c = Cat::new(HOME);
    for k in [Left, Right, Both] {
        c.press(k)
    }
    let mut seen = Vec::new();
    for _ in 0..220 {
        hold(&mut c, HOME, 1);
        if seen.last() != Some(&c.clip) {
            seen.push(c.clip)
        }
    }
    assert_eq!(seen, [Left, Right, Both, Idle, Sit]);
    for delta in [120., -120.] {
        c.scroll(delta);
        hold(&mut c, HOME, 12);
        assert_eq!(c.clip, Roll);
        hold(&mut c, HOME, 90);
        assert_eq!(c.clip, Idle)
    }
}
#[test]
fn shake_gestures() {
    for (frames, dx, action) in [(9, 14., Spin), (22, 2., Purr)] {
        let mut c = Cat::new(HOME);
        let mut p = HOME;
        for i in 0..5 {
            for _ in 0..frames {
                p.x += if i % 2 == 0 { dx } else { -dx };
                c.update(p, SIZE, DT)
            }
        }
        assert_eq!(c.clip, action);
    }
}
#[test]
fn fast_throw_chase_brakes_and_returns() {
    let mut cat = Cat::new(HOME);
    cat.drag(HOME);
    for i in 1..=18 {
        cat.update(HOME + vec2(i as f32 * 10., 0.), SIZE, DT);
    }
    cat.release();
    let thrown = cat.pos;
    for _ in 0..100 {
        cat.update(HOME + vec2(180., 0.), SIZE, DT);
    }
    assert_ne!(cat.pos, thrown);
    for _ in 0..360 {
        cat.update(HOME + vec2(180., 0.), SIZE, DT);
    }
    assert!(cat.pos.distance(crate::yarn::plane(HOME + vec2(180., 0.))) < 180.);
}
#[test]
fn yarn_rolls_then_fades() {
    let mut y = Yarn::new(HOME);
    let start = y.pos;
    for i in 1..25 {
        y.update(DT, start + vec2(4. * i as f32, 0.), SIZE)
    }
    y.drop_ball();
    let x = y.pos.x;
    y.update(DT, start, SIZE);
    assert!(y.pos.x > x);
    assert_eq!(y.opacity(), 255);
    for _ in 0..80 {
        y.update(DT, start, SIZE)
    }
    assert!((1..255).contains(&y.opacity()));
    for _ in 0..30 {
        y.update(DT, start, SIZE)
    }
    assert_eq!(y.opacity(), 0);
}
#[test]
fn pose_interpolation_and_pixels() {
    for clip in CLIPS {
        for i in 0..=240 {
            let p = clip.pose(i as f32 / 240.);
            assert!(p.0.iter().all(|v| v.is_finite()));
            for k in 0..COUNT {
                assert!(p.shape(k).determinant() > 0., "{clip:?} {i} {k}");
            }
        }
    }
    let mut s = Surface::new(244., 0.55, 36.);
    for clip in CLIPS {
        s.cat(&clip.pose(0.45), 0.7, Coat::Orange);
        for &p in &s.pixels {
            let [b, g, r, a] = p.to_le_bytes();
            assert!(a >= r.max(b).max(g))
        }
    }
}
#[test]
fn password_retreat_and_return() {
    let mut cat = Cat::new(HOME);
    cat.password = Some((HOME - vec2(95., 18.), HOME + vec2(95., 18.)));
    hold(&mut cat, HOME, 10);
    assert_eq!(cat.clip, Walk);
    hold(&mut cat, HOME, 160);
    let pos = crate::yarn::screen(cat.pos);
    assert!(pos.distance(HOME) > 110.);
    assert!(vec2(cat.yaw.sin(), cat.yaw.cos()).dot(crate::yarn::plane(pos - HOME)) > 0.);
    cat.password = None;
    hold(&mut cat, HOME, 90);
    assert!(crate::yarn::screen(cat.pos).distance(HOME) < 55.);
}
