use crate::render::{Surface, COS, SIN, WHITE};
use glam::{vec2, vec3, Mat3, Vec2, Vec3};
pub fn plane(p: Vec2) -> Vec2 {
    p / vec2(1., SIN)
}
pub fn screen(p: Vec2) -> Vec2 {
    p * vec2(1., SIN)
}
const R: f32 = 17.;
const GOLD: u32 = 0xffe9b53a;
// Coordinates in the ground plane, in unscaled model units.
pub struct Yarn {
    pub pos: Vec2,
    velocity: Vec2,
    tail: [Vec2; 15],
    rotation: Mat3,
    pub age: f32,
    pub held: bool,
}
impl Yarn {
    pub fn new(cursor: Vec2) -> Self {
        let pos = plane(cursor + vec2(0., R * COS));
        Self {
            pos,
            velocity: Vec2::ZERO,
            tail: std::array::from_fn(|i| {
                pos + R * vec2(i as f32 * 0.2, (i as f32 * 0.62).sin() * 0.42)
            }),
            rotation: Mat3::from_cols_array(&[0.8, -0.6, 0., 0.36, 0.48, -0.8, 0.48, 0.64, 0.6]),
            age: 0.,
            held: true,
        }
    }
    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }
    pub fn drop_ball(&mut self) {
        if !self.held {
            return;
        }
        self.held = false;
        self.age = 0.;
        self.velocity = if self.velocity.length() < 60. {
            Vec2::ZERO
        } else {
            self.velocity.clamp_length_max(1100.)
        }
    }
    pub fn update(&mut self, dt: f32, goal: Vec2, size: Vec2) {
        self.age += dt;
        let old = self.pos;
        if self.held {
            self.pos = self.pos.lerp(
                goal,
                (1. - (-dt / 0.035).exp()).max((self.age / 0.3).min(1.)),
            );
            self.velocity = self
                .velocity
                .lerp((self.pos - old) / dt.max(0.004), 1. - (-dt / 0.06).exp());
        } else {
            let speed = self.velocity.length();
            self.velocity =
                self.velocity.normalize_or_zero() * (speed * (-1.05 * dt).exp() - 46. * dt).max(0.);
            self.pos += self.velocity * dt;
            let lo = plane(vec2(R + 8., (R + 8.) * 1.2));
            let hi = plane(size - vec2(R * 1.4 + 8., R * 0.6));
            for i in 0..2 {
                let correction = self.pos[i].clamp(lo[i], hi[i]) - self.pos[i];
                if correction != 0. {
                    if (old[i] - self.pos[i].clamp(lo[i], hi[i])) * correction >= 0. {
                        self.velocity[i] *= -0.72;
                        self.pos[i] += correction
                    } else {
                        self.velocity[i] = 0.;
                        self.pos[i] += correction * (1. - (-dt / 0.09).exp())
                    }
                }
            }
        }
        let delta = self.pos - old;
        if delta.length() > 0.0001 {
            self.rotation =
                Mat3::from_axis_angle(vec3(delta.y, 0., -delta.x).normalize(), delta.length() / R)
                    * self.rotation;
        }
        let mut prev = self.pos;
        for (i, p) in self.tail.iter_mut().enumerate() {
            let d = *p - prev;
            let len = R * if i == 0 { 0.55 } else { 0.24 };
            let extra = d.length() - len;
            if extra > 0. {
                let n = d.normalize();
                *p = prev + n * len + n.perp() * extra.min(len) * 0.5 * (i as f32 * 0.75).sin()
            }
            prev = *p;
        }
    }
    pub fn opacity(&self) -> u8 {
        if self.held {
            255
        } else {
            (255. * (0.9 - self.age) / 0.5) as u8
        }
    }
    pub fn draw(&self, s: &mut Surface) {
        s.clear();
        let center = vec2(0., -R * COS);
        for i in 0..6 {
            s.oval(
                vec2(R * 0.5, R * 0.1),
                vec2(1., SIN) * R * (1.22 - 0.12 * i as f32),
                0x08000000,
            )
        }
        for (c, w, pad) in [(WHITE, 5., 3.4), (GOLD, 0., 0.)] {
            let mut a = vec2(0., -2.);
            for p in self.tail {
                let b = screen(p - self.pos) - vec2(0., 1.5);
                s.line(a, b, R * 0.135 + w, c);
                a = b;
            }
            s.dot(center, R + pad, c);
        }
        for axis in 0..3 {
            for sign in [-1., 1.] {
                for strip in -2..=2 {
                    let mut last = None;
                    let d = strip as f32 * 0.27;
                    let r = (1. - d * d).sqrt();
                    for j in -9..=9 {
                        let angle = j as f32 / 9. * 0.86;
                        let mut p = Vec3::ZERO;
                        p[axis] = sign * r * angle.cos();
                        p[(axis + 1) % 3] = d;
                        p[(axis + 2) % 3] = r * angle.sin();
                        if p[axis].abs() < p.abs().max_element() - 0.03 {
                            continue;
                        }
                        let p = self.rotation * p;
                        if p.z * COS + p.y * SIN < 0. {
                            last = None;
                            continue;
                        }
                        let q = center + vec2(p.x, p.z * SIN - p.y * COS) * R;
                        if let Some(v) = last {
                            s.line(v, q, 1.45, 0xffb98717)
                        }
                        last = Some(q);
                    }
                }
            }
        }
    }
}
