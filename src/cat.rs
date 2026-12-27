use crate::{
    render::COS,
    rig::{
        Clip::{self, *},
        Pose,
    },
    yarn::*,
};
use glam::{vec2, vec3, Vec2};
use std::collections::VecDeque;
const REACH: f32 = 41.8;
const SLEEP_WAKE_DISTANCE: f32 = 28.;
const SLEEP_WAKE_SPEED: f32 = 100.;
fn forward(a: f32) -> Vec2 {
    vec2(a.sin(), a.cos())
}
fn wrap(a: f32) -> f32 {
    a.sin().atan2(a.cos())
}
fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[derive(Default)]
struct Shake {
    origin: Vec2,
    prev: Vec2,
    elapsed: f32,
    strokes: VecDeque<(f32, f32)>,
}
impl Shake {
    fn update(&mut self, p: Vec2, dt: f32) -> Option<Clip> {
        self.elapsed += dt;
        let d = self.prev - self.origin;
        let delta = p - self.prev;
        if self.elapsed > 0.55 || delta.length() > 250. {
            *self = Self {
                origin: p,
                prev: p,
                ..Self::default()
            };
            return None;
        }
        if d.length() > 7. && delta.dot(d) < -0.5 * delta.length() * d.length() {
            self.strokes.push_front((d.length(), self.elapsed));
            self.strokes.truncate(4);
            self.elapsed = 0.;
            self.origin = self.prev;
            let mut dur = 0.;
            let mut dist = 0.;
            let mut shortest = f32::MAX;
            let mut longest = 0f32;
            let mut slowest = f32::MAX;
            for (j, &(len, time)) in self.strokes.iter().enumerate() {
                dur += time;
                dist += len;
                shortest = shortest.min(len);
                longest = longest.max(len);
                slowest = slowest.min(len / time);
                let speed = dist / dur;
                let hard = j == 3
                    && dur < 1.
                    && shortest >= 55.
                    && speed >= 1100.
                    && slowest >= 420.
                    && shortest >= longest * 0.25;
                let soft = j >= 2
                    && dur >= 0.45
                    && longest <= 200.
                    && shortest >= longest * 0.3
                    && (40.0..1100.).contains(&speed);
                if hard || soft {
                    *self = Self {
                        origin: p,
                        prev: p,
                        ..Self::default()
                    };
                    return Some(if hard { Spin } else { Purr });
                }
            }
        }
        self.prev = p;
        None
    }
}

#[derive(Clone, Copy)]
enum Chase {
    Pursue,
    Brake(f32),
    LookBack(f32),
    Return(f32),
}

pub struct Cat {
    chase: Option<Chase>,
    pub pos: Vec2,
    pub yaw: f32,
    pub password: Option<(Vec2, Vec2)>,
    pub clip: Clip,
    pub pose: Pose,
    pub yarn: Option<Yarn>,
    phase: f32,
    rest: f32,
    anchor: Vec2,
    prev: Vec2,
    velocity: Vec2,
    grip: f32,
    fade: Option<(Pose, f32, f32)>,
    queue: VecDeque<Clip>,
    shake: Shake,
    cool: f32,
    wheel: f32,
    rate: f32,
    cycles: f32,
    quick: bool,
    previewing: bool,
    tail_sway: f32,
    drag_fade: f32,
}
impl Cat {
    pub fn new(cursor: Vec2) -> Self {
        let yaw = -0.94;
        Self {
            chase: None,
            pos: plane(cursor) - forward(yaw) * REACH,
            yaw,
            password: None,
            clip: Idle,
            pose: Idle.pose(0.),
            yarn: None,
            phase: 0.,
            rest: 0.,
            anchor: cursor,
            prev: cursor,
            velocity: Vec2::ZERO,
            grip: 0.,
            fade: None,
            queue: VecDeque::new(),
            shake: Shake {
                prev: cursor,
                origin: cursor,
                ..Shake::default()
            },
            cool: 0.,
            wheel: 0.,
            rate: 0.,
            cycles: 0.,
            quick: false,
            previewing: false,
            tail_sway: 0.,
            drag_fade: 0.,
        }
    }
    pub fn preview(&mut self, clip: Clip) {
        self.chase = None;
        self.clip = clip;
        self.phase = 0.;
        self.previewing = true;
    }
    fn start(&mut self, next: Clip, blend: f32) {
        let gait_phase = self.phase;
        let keep_gait = matches!(self.clip, Walk | Run) && matches!(next, Walk | Run);
        self.previewing = false;
        self.fade = Some((self.pose.clone(), 0., blend));
        self.phase = if keep_gait {
            gait_phase
        } else if next == Lie {
            0.32
        } else {
            0.
        };
        self.clip = next;
    }
    pub fn held(&self) -> bool {
        self.yarn.as_ref().is_some_and(|y| y.held)
    }
    pub fn drag_offset(&self) -> Vec2 {
        -forward(self.yaw) * (30. * self.drag_fade)
    }
    pub fn visual_opacity(&self, opacity: u8) -> u8 {
        (opacity as f32 * (1. - 0.5 * self.drag_fade)).round() as u8
    }
    pub fn drag(&mut self, cursor: Vec2) {
        self.chase = None;
        self.yarn = Some(Yarn::new(cursor));
        self.queue.clear();
        if self.clip != Spin {
            self.start(Idle, 0.12)
        }
    }
    pub fn release(&mut self) {
        if let Some(y) = &mut self.yarn {
            if y.held && y.speed() >= 700. && self.clip != Spin {
                self.chase = Some(Chase::Pursue);
                self.grip = 0.;
            }
            y.drop_ball()
        }
    }
    pub fn press(&mut self, clip: Clip) {
        if self.held() || self.clip == Spin {
            return;
        }
        self.chase = None;
        self.rest = 0.;
        if matches!(self.clip, Left | Right | Both) {
            if self.queue.len() < 3 {
                self.queue.push_back(clip)
            }
        } else {
            self.start(clip, 0.075)
        }
    }
    pub fn scroll(&mut self, d: f32) {
        if self.held() || matches!(self.clip, Spin | Left | Right | Both) || d == 0. {
            return;
        }
        self.chase = None;
        if self.clip != Roll {
            self.start(Roll, 0.15);
            self.cycles = 0.;
        }
        self.rest = 0.;
        self.wheel = 0.16;
        self.rate = d.signum() * (self.rate.abs() + d.abs() / 250.).clamp(1.15, 3.);
    }
    // Choose a point outside the field, staying on the current display. Use the
    // cursor as the input location when the provider has no usable bounds.
    fn retreat(&self, cursor: Vec2, size: Vec2) -> Option<(Vec2, f32)> {
        let (mut a, mut b) = self.password?;
        if a == b {
            a = cursor;
            b = cursor;
        }
        let center = (a + b) * 0.5;
        let margin = vec2(65., 94.).min(size * 0.4);
        let clamp = |p: Vec2| p.clamp(margin, size - margin);
        let mut dest = clamp(cursor);
        if cursor.distance(cursor.clamp(a, b)) < 110. {
            let candidates = [
                vec2(a.x - 145., cursor.y),
                vec2(b.x + 145., cursor.y),
                vec2(cursor.x, a.y - 120.),
                vec2(cursor.x, b.y + 140.),
            ];
            let score = |p: Vec2| {
                p.distance(cursor)
                    + 4. * p.distance(clamp(p))
                    + if p.y != cursor.y { 90. } else { 0. }
            };
            dest = clamp(
                candidates
                    .into_iter()
                    .min_by(|a, b| score(*a).total_cmp(&score(*b)))
                    .unwrap(),
            );
        }
        let away = plane(dest - center);
        Some((plane(dest), away.x.atan2(away.y)))
    }
    fn blended_pose(&mut self, dt: f32) -> Pose {
        self.phase = self.phase.rem_euclid(1.);
        let mut pose = self.clip.pose(self.phase);
        if let Some((prev, time, dur)) = &mut self.fade {
            *time += dt;
            pose.blend(prev, 1. - ease(*time / *dur));
            if time >= dur {
                self.fade = None
            }
        }
        pose
    }
    fn follow_throw(&mut self, state: Chase, cursor: Vec2, dt: f32) {
        self.rest = 0.;
        self.anchor = cursor;
        self.shake = Shake {
            origin: cursor,
            prev: cursor,
            ..Shake::default()
        };
        let home = plane(cursor) - self.pos;
        let mut tilt = 0.;
        let mut glance = 0.;
        let (clip, rate) = match state {
            Chase::Pursue => {
                let ball = self.yarn.as_ref().expect("pursuit ends when yarn fades");
                let gap = ball.pos - self.pos;
                let turn = wrap(gap.x.atan2(gap.y) - self.yaw);
                self.yaw += turn.clamp(-12. * dt, 12. * dt);
                let speed = ((gap.length() - REACH).max(0.) * 12.).min(1450.);
                self.pos += gap.normalize_or_zero() * speed * dt;
                (Run, (speed / 110.).clamp(2., 4.6))
            }
            Chase::Brake(t) => {
                let remaining = 1. - ease(t / 0.38);
                self.pos += forward(self.yaw) * (150. * remaining * dt);
                self.chase = Some(if t + dt >= 0.38 {
                    Chase::LookBack(0.)
                } else {
                    Chase::Brake(t + dt)
                });
                (Walk, 0.7 + 2.5 * remaining)
            }
            Chase::LookBack(t) => {
                // Eyes lead the head, then the body pivots in place.
                let turn = wrap(home.x.atan2(home.y) - self.yaw);
                let peek = ease(t / 0.23) * (1. - ease((t - 0.45) / 0.32));
                glance = turn.clamp(-1., 1.) * peek;
                tilt = 0.24 * peek;
                let step = 7. * dt * ease((t - 0.28) / 0.22);
                self.yaw += turn.clamp(-step, step);
                if t + dt >= 0.87 {
                    self.chase = Some(Chase::Return(0.));
                } else {
                    self.chase = Some(Chase::LookBack(t + dt));
                }
                (Idle, 1. / Idle.seconds())
            }
            Chase::Return(current_speed) => {
                let turn = wrap(home.x.atan2(home.y) - self.yaw);
                self.yaw += turn.clamp(-9. * dt, 9. * dt);
                let distance = home.length() - REACH;
                let wanted_speed = (distance * 8.).clamp(0., 440.);
                let acceleration = if wanted_speed < current_speed {
                    760.
                } else {
                    520.
                };
                let speed = current_speed
                    + (wanted_speed - current_speed).clamp(-acceleration * dt, acceleration * dt);
                let speed = speed * turn.cos().max(0.);
                self.pos += forward(self.yaw) * speed * dt;
                if distance < 2. {
                    self.chase = None;
                } else {
                    self.chase = Some(Chase::Return(speed));
                }
                (Walk, (speed / 75.).clamp(1., 4.6))
            }
        };
        if self.clip != clip {
            self.start(clip, 0.14);
        }
        self.phase += rate * dt;
        self.pose = self.blended_pose(dt);
        if tilt > 0. {
            self.pose.look(glance, 0.);
            self.pose.turn_head(glance * 0.55, tilt);
        }
    }
    pub fn update(&mut self, cursor: Vec2, size: Vec2, dt: f32) {
        if self.previewing {
            self.phase += dt / self.clip.seconds();
            if self.password.is_none() && self.phase < 1. && cursor.distance(self.prev) < 6. {
                self.pose = self.clip.pose(self.phase);
                return;
            }
            self.start(Idle, 0.16);
        }
        let held = self.held();
        let target_fade = if held { 1. } else { 0. };
        let rate = if held { 3.5 } else { 8. };
        self.drag_fade += (target_fade - self.drag_fade) * (1. - (-dt * rate).exp());
        let privacy = if held {
            None
        } else {
            self.retreat(cursor, size)
        };
        if privacy.is_some() {
            self.chase = None;
            self.rest = 0.;
            if !matches!(self.clip, Idle | Walk | Run) {
                self.queue.clear();
                self.start(Idle, 0.15);
            }
        }
        let delta = cursor - self.prev;
        self.prev = cursor;
        self.velocity = self.velocity.lerp(delta / dt, 1. - (-dt / 0.05).exp());
        let speed = self.velocity.length();
        self.cool -= dt;
        if let Some(state) = self.chase {
            if let Some(y) = &mut self.yarn {
                y.update(dt, cursor, size);
                if y.opacity() == 0 {
                    self.yarn = None;
                    self.chase = Some(Chase::Brake(0.));
                }
            }
            self.follow_throw(self.chase.unwrap_or(state), cursor, dt);
            return;
        }
        self.rest += dt;
        let moved = self.anchor.distance(cursor);
        let intentional_wake = if self.clip == Sleep {
            moved > SLEEP_WAKE_DISTANCE && speed > SLEEP_WAKE_SPEED
        } else {
            moved > 5.
        };
        if intentional_wake || held {
            self.rest = 0.;
            self.anchor = cursor;
        }
        if privacy.is_none() && !held && self.cool <= 0. && !matches!(self.clip, Spin | Purr) {
            if let Some(action) = self.shake.update(cursor, dt) {
                self.queue.clear();
                self.start(action, 0.1);
            }
        }
        let target = plane(cursor + vec2(0., if held { 17. * COS } else { 0. }));
        let gap = target - self.pos;
        let distance = gap.length();
        match self.clip {
            Spin | Purr | Meow | Wake => {
                self.rest = 0.;
                let fast = self.clip == Wake && self.quick;
                self.phase += dt / if fast { 0.78 } else { self.clip.seconds() };
                if self.phase >= 1. || self.clip == Purr && distance > 200. {
                    if matches!(self.clip, Spin | Purr) {
                        self.cool = 1.2
                    }
                    self.start(Idle, 0.13)
                }
            }
            Roll => {
                self.rest = 0.;
                self.wheel -= dt;
                let rate = if self.wheel > 0. {
                    self.rate
                } else {
                    3.3 * self.rate.signum()
                };
                let last = self.phase;
                self.phase += rate * dt;
                self.cycles += rate.abs() * dt;
                if self.wheel <= 0.
                    && self.cycles > 0.6
                    && (last - 0.9).floor() != (self.phase - 0.9).floor()
                {
                    self.start(Idle, 0.26)
                }
                self.phase = self.phase.rem_euclid(1.);
            }
            Left | Right | Both => {
                self.rest = 0.;
                self.phase += dt / self.clip.seconds()
                    * if !self.queue.is_empty() {
                        1.7
                    } else if self.phase > 0.4 {
                        1.25
                    } else {
                        1.
                    };
                if self.phase >= 1. || self.phase > 0.5 && !self.queue.is_empty() {
                    let next = self.queue.pop_front().unwrap_or(Idle);
                    self.start(next, 0.08)
                }
            }
            Sit | Lie | Sleep => {
                self.phase += dt / self.clip.seconds();
                if self.rest == 0. {
                    self.quick = speed > 260.;
                    self.start(if self.clip == Sit { Idle } else { Wake }, 0.14)
                } else if self.clip == Sit && self.rest > 2.2 {
                    self.start(Lie, 0.12)
                } else if self.clip == Lie && self.phase >= 1. {
                    self.start(Sleep, 0.05)
                }
            }
            _ => {
                let run =
                    distance > REACH + if self.clip == Run { 130. } else { 185. } || speed > 300.;
                let walk = distance > REACH + 9. || speed > 20.;
                let next = if let Some((dest, _)) = privacy {
                    if dest.distance(self.pos) > 2. {
                        Walk
                    } else {
                        Idle
                    }
                } else if run {
                    Run
                } else if walk {
                    Walk
                } else if self.rest > 1. {
                    Sit
                } else {
                    Idle
                };
                if next != self.clip {
                    self.start(next, if next == Sit { 0.34 } else { 0.12 })
                }
                let rate = match next {
                    Walk => (speed / 40.).clamp(1., 3.5),
                    Run => (speed / 100.).clamp(2., 4.6),
                    _ => 1. / next.seconds(),
                };
                self.phase += dt * rate;
            }
        }
        if !matches!(self.clip, Spin | Purr | Sleep | Lie | Wake | Sit | Roll) {
            let aim = gap + plane(self.velocity).clamp_length_max(1200.) * 0.045;
            let mut desired = aim.x.atan2(aim.y);
            if self.rest > 0.5 && self.clip == Idle {
                desired = if cursor.x > size.x - 55. { 0.94 } else { -0.94 };
                if cursor.y < 75. {
                    desired = desired.signum() * 2.55;
                }
            }
            if let Some((_, angle)) = privacy {
                desired = angle;
            }
            let turn = wrap(desired - self.yaw);
            self.tail_sway += (turn.clamp(-1., 1.) - self.tail_sway) * (1. - (-dt / 0.10).exp());
            self.yaw += (turn * (1. - (-dt * 21.).exp())).clamp(-17. * dt, 17. * dt);
            let wanted = target - forward(self.yaw) * REACH;
            let tau = if matches!(self.clip, Run | Walk) {
                0.075
            } else {
                0.04
            };
            if let Some((dest, _)) = privacy {
                self.pos += (dest - self.pos).clamp_length_max(360. * dt);
            } else {
                self.pos += (wanted - self.pos)
                    .clamp_length_max(12000. * dt / (1. - (-dt / tau).exp()))
                    * (1. - (-dt / tau).exp());
            }
        }
        let mut pose = self.blended_pose(dt);
        let reach = self.pos + REACH * forward(self.yaw);
        let offset = (target - reach).clamp_length_max(26.);
        self.grip += ((if held && distance < REACH + 34. && self.clip != Spin {
            1.
        } else {
            0.
        }) - self.grip)
            * (1. - (-dt / 0.075).exp());
        if let Some(yarn) = &mut self.yarn {
            if self.grip > 0.01 {
                pose.blend(&Grip.pose((yarn.age / 2.8).fract()), self.grip);
            }
            let goal = target.lerp(reach + offset + forward(self.yaw) * 17. * 0.85, self.grip);
            yarn.update(dt, goal, size);
            if yarn.opacity() == 0 {
                self.yarn = None
            }
        }
        // Align the active paw with the actual click instead of the lagging body.
        let hit = matches!(self.clip, Left | Right | Both);
        if hit || self.grip > 0.01 {
            let t = if hit {
                ease((self.phase - 0.12) / 0.28) * ease((0.86 - self.phase) / 0.3)
            } else {
                self.grip
            };
            for foot in [14, 20] {
                if foot == 14 && self.clip == Right || foot == 20 && self.clip == Left {
                    continue;
                }
                let v = Vec2::from_angle(self.yaw).rotate(target - self.pos);
                let p = pose.center(foot);
                let adjust =
                    vec2(v.x - if hit { p.x } else { 0. }, v.y - p.z).clamp_length_max(26.);
                for k in foot - 4..=foot {
                    pose.set(
                        k,
                        pose.center(k)
                            + vec3(adjust.x, 0., adjust.y)
                                * t
                                * ((k + 5 - foot) as f32 / 4.).min(1.),
                    );
                }
            }
        }
        if matches!(self.clip, Idle | Walk | Run) {
            // The tip lags behind rapid changes of heading.
            for k in 34..=45 {
                let t = (k - 33) as f32 / 12.;
                pose.set(
                    k,
                    pose.center(k) + vec3(14. * self.tail_sway * t * t, 0., 0.),
                );
            }
            let look = if privacy.is_some() {
                forward(self.yaw)
            } else {
                gap + plane(self.velocity) * 0.12
            };
            pose.look(
                wrap(look.x.atan2(look.y) - self.yaw) * 1.4,
                (distance / REACH - 1.).min(0.),
            );
        }
        self.pose = pose;
    }
}
