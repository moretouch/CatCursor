use crate::coat::Coat;
use crate::rig::*;
use glam::{vec2, vec3, Mat3, Vec2, Vec3};
use std::f32::consts::TAU;
pub const SIN: f32 = 0.3746066;
pub const COS: f32 = 0.92718387;
pub const WHITE: u32 = 0xfff6f6f3;
const GOLD: u32 = 0xffeab73c;
const PART: [u8; 61] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4,
    4, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6, 7, 7, 7, 7, 7, 7, 6, 8, 8, 8, 8, 8, 8, 6,
];

pub fn alpha(c: u32, a: f32) -> u32 {
    let f = (256. * a.clamp(0., 1.)) as u32;
    ((((c & 0xff00ff) * f) >> 8) & 0xff00ff) | ((((c >> 8) & 0xff00ff) * f) & 0xff00ff00)
}
fn over(c: u32, d: u32) -> u32 {
    if c >> 24 == 255 {
        c
    } else {
        c + alpha(d, 1. - (c >> 24) as f32 / 255.)
    }
}
// Supersampled premultiplied BGRA. The output can go straight into a top-down DIB.
pub struct Surface {
    pub side: usize,
    pub origin: Vec2,
    pub scale: f32,
    pub pixels: Vec<u32>,
    depth: Vec<f32>,
    part: Vec<u8>,
}
impl Surface {
    pub fn new(width: f32, scale: f32, offset: f32) -> Self {
        let side = ((width * scale).ceil() as usize) * 2;
        let n = side * side;
        Self {
            side,
            scale: scale * 2.,
            origin: vec2(side as f32 / 2., side as f32 / 2. + offset * scale * 2.),
            pixels: vec![0; n],
            depth: vec![0.; n],
            part: vec![0; n],
        }
    }
    pub fn clear(&mut self) {
        self.pixels.fill(0);
        self.depth.fill(-10000.);
        self.part.fill(255);
    }
    pub fn resolve(&self, dst: &mut [u32]) {
        let s = self.side;
        for (y, row) in dst.chunks_exact_mut(s / 2).enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                let i = 2 * (y * s + x);
                let a = &self.pixels;
                let mut rb = 0;
                let mut ag = 0;
                for v in [a[i], a[i + 1], a[i + s], a[i + s + 1]] {
                    rb += v & 0xff00ff;
                    ag += (v >> 8) & 0xff00ff;
                }
                *p = ((rb >> 2) & 0xff00ff) | ((ag << 6) & 0xff00ff00);
            }
        }
    }
    fn bounds(&self, p: Vec2, r: Vec2) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let a = p - r;
        let b = p + r + Vec2::ONE;
        (
            a.x as usize..(b.x as usize).min(self.side),
            a.y as usize..(b.y as usize).min(self.side),
        )
    }
    pub fn oval(&mut self, p: Vec2, r: Vec2, c: u32) {
        let p = self.origin + p * self.scale;
        let r = r * self.scale;
        let (xs, ys) = self.bounds(p, r);
        for y in ys {
            let dy = (y as f32 - p.y) / r.y;
            for x in xs.clone() {
                let dx = (x as f32 - p.x) / r.x;
                if dx * dx + dy * dy <= 1. {
                    let v = &mut self.pixels[y * self.side + x];
                    *v = over(c, *v)
                }
            }
        }
    }
    pub fn dot(&mut self, p: Vec2, r: f32, c: u32) {
        self.oval(p, Vec2::splat(r), c)
    }
    pub fn line(&mut self, a: Vec2, b: Vec2, w: f32, c: u32) {
        let p = self.origin + a * self.scale;
        let v = (b - a) * self.scale;
        let r = w * self.scale * 0.5;
        let inv = 1. / v.length_squared().max(0.0001);
        let (xs, ys) = self.bounds(p + v * 0.5, v.abs() * 0.5 + Vec2::splat(r));
        for y in ys {
            for x in xs.clone() {
                let d = vec2(x as f32, y as f32) - p;
                if (d - v * (d.dot(v) * inv).clamp(0., 1.)).length_squared() <= r * r {
                    let pixel = &mut self.pixels[y * self.side + x];
                    *pixel = over(c, *pixel)
                }
            }
        }
    }
    pub fn stroke(&mut self, pts: &[Vec2], w: f32, c: u32) {
        for pair in pts.windows(2) {
            self.line(pair[0], pair[1], w, c)
        }
    }
    fn sticker(&mut self, pts: &[Vec2], w: f32, c: u32, a: f32) {
        self.stroke(pts, w + 2.6, alpha(WHITE, a));
        self.stroke(pts, w, alpha(c, a))
    }
    // Project an ellipsoid and solve its front intersection for each covered pixel.
    fn solid(&mut self, k: usize, p: Vec3, m: Mat3, coat: Coat) {
        let center = self.origin + p.truncate() * self.scale;
        let (xx, xy, yy) = (m.x_axis.x, m.x_axis.y, m.y_axis.y);
        let inv = 1. / (xx * yy - xy * xy).max(0.000001);
        let tilt = m.z_axis.truncate();
        let slope = vec2(yy * tilt.x - xy * tilt.y, xx * tilt.y - xy * tilt.x) * inv;
        let depth = (m.z_axis.z - slope.dot(tilt)).max(0.);
        let (xs, ys) = self.bounds(center, vec2(xx.sqrt(), yy.sqrt()) * self.scale);
        let color = coat.fur(k);
        for y in ys {
            let dy = (y as f32 - center.y) / self.scale;
            for x in xs.clone() {
                let dx = (x as f32 - center.x) / self.scale;
                let q = 1. - (yy * dx * dx - 2. * xy * dx * dy + xx * dy * dy) * inv;
                if q < 0. {
                    continue;
                }
                let z = p.z + slope.x * dx + slope.y * dy + (q * depth).sqrt();
                let i = y * self.side + x;
                if z > self.depth[i] {
                    self.depth[i] = z;
                    self.part[i] = PART[k];
                    self.pixels[i] = color;
                }
            }
        }
    }
    fn edges(&mut self, coat: Coat) {
        let n = self.side;
        let r = (3.1 * self.scale).round() as i32;
        let rim = coat.rim();
        for i in n..n * (n - 1) {
            let part = self.part[i];
            if part == 255 {
                continue;
            }
            let adjacent = [i - 1, i + 1, i - n, i + n];
            if adjacent.iter().any(|&j| self.part[j] == 255) {
                let x = (i % n) as i32;
                let y = (i / n) as i32;
                for dy in -r..=r {
                    let row = y + dy;
                    if row < 0 || row >= n as i32 {
                        continue;
                    }
                    let dx = ((r * r - dy * dy) as f32).sqrt() as i32;
                    for u in (x - dx).max(0)..=(x + dx).min(n as i32 - 1) {
                        let j = row as usize * n + u as usize;
                        if self.part[j] == 255 {
                            self.pixels[j] = WHITE
                        }
                    }
                }
            } else if adjacent
                .iter()
                .any(|&j| self.part[j] != part && self.depth[i] - self.depth[j] > 2.)
            {
                self.dot(
                    (vec2((i % n) as f32, (i / n) as f32) - self.origin) / self.scale,
                    0.72,
                    rim,
                );
            }
        }
    }
    pub fn cat(&mut self, pose: &Pose, yaw: f32, coat: Coat) -> Vec2 {
        self.clear();
        let camera = Mat3::from_cols(Vec3::X, vec3(0., -COS, SIN), vec3(0., SIN, COS))
            * Mat3::from_rotation_y(yaw);
        let points: [Vec3; COUNT] = std::array::from_fn(|k| camera * pose.center(k));
        let f = pose.face();
        // Project a soft contact shadow from the same moving joints as the fur.
        for k in [0, 3, 5, 14, 20, 26, 32, 36, 39, 42, 45, HEAD] {
            let p = points[k];
            let height = (-p.y * COS + p.z * SIN).max(0.);
            let center = vec2(p.x, p.y * SIN + p.z * COS) * f[10]
                + vec2(0.47, 0.18) * 38. * (1. - (-height / 38.).exp());
            let blur = 2.5 + height * 0.12;
            let radius = pose.shape(k).x_axis.x.sqrt() * f[10];
            let pos = self.origin + center * vec2(1., SIN) * self.scale;
            let (xs, ys) = self.bounds(pos, vec2(1., SIN) * (radius + blur) * self.scale);
            for y in ys {
                for x in xs.clone() {
                    let r =
                        ((vec2(x as f32, y as f32) - pos) / vec2(1., SIN)).length() / self.scale;
                    let a = ((radius + blur - r) / (2. * blur)).clamp(0., 1.) * f[9] * 41.;
                    let v = &mut self.pixels[y * self.side + x];
                    *v = (*v).max((a as u32) << 24);
                }
            }
        }
        for (k, p) in points.iter().enumerate() {
            if k != 53 && k != 60 {
                let shape = camera * pose.shape(k) * camera.transpose();
                self.solid(k, *p, shape, coat);
                if k > 0 && PART[k] == PART[k - 1] {
                    let prev = camera * pose.shape(k - 1) * camera.transpose();
                    let steps = if k >= 47 { 6 } else { 3 };
                    for step in 1..steps {
                        let t = step as f32 / steps as f32;
                        self.solid(
                            k,
                            p.lerp(points[k - 1], t),
                            shape * (1. - t) + prev * t,
                            coat,
                        )
                    }
                }
            }
        }
        if !matches!(coat, Coat::Black | Coat::Orange) {
            self.markings(&points, camera * pose.axes(), coat);
        }
        if let Some(stripe) = coat.stripe() {
            self.stripes(&points, camera, stripe);
        }
        // Head and ears form one silhouette; separate part ids create a false white seam.
        for part in &mut self.part {
            if matches!(*part, 7 | 8) {
                *part = 6;
            }
        }
        self.edges(coat);
        self.face(points[HEAD], camera * pose.axes(), f, coat);
        self.effects(&points, pose.fx(), yaw);
        points[HEAD].truncate()
    }
    // Shade only the frontmost sample, in the moving head and torso frames.
    fn markings(&mut self, pts: &[Vec3; COUNT], head: Mat3, coat: Coat) {
        let local = head.inverse();
        let forward = (pts[5] - pts[0]).normalize_or_zero();
        let right = (pts[9] - pts[15]).normalize_or_zero();
        // Screen Y is inverted by the camera.
        let up = right.cross(forward).normalize_or_zero();
        let body = Mat3::from_cols(right, up, forward).transpose();
        for (i, &part) in self.part.iter().enumerate() {
            if !matches!(part, 0 | 6..=8) {
                continue;
            }
            let xy =
                (vec2((i % self.side) as f32, (i / self.side) as f32) - self.origin) / self.scale;
            let p = xy.extend(self.depth[i]);
            let base = self.pixels[i];
            self.pixels[i] = if part == 0 {
                coat.body(body * (p - pts[3]), base)
            } else {
                coat.head(local * (p - pts[HEAD]), part != 6, base)
            };
        }
    }
    fn visible(&self, p: Vec3, part: u8) -> bool {
        let q = (self.origin + p.truncate() * self.scale).round();
        if q.min_element() < 0. || q.max_element() >= self.side as f32 {
            return false;
        }
        let i = q.y as usize * self.side + q.x as usize;
        self.part[i] == part && self.depth[i] < p.z + 1.8
    }
    fn stripes(&mut self, pts: &[Vec3; COUNT], camera: Mat3, stripe: u32) {
        for k in [1, 3, 5] {
            let mut last = None;
            for j in -20..=20 {
                let t = j as f32 * 0.072;
                let p = pts[k] + camera * vec3(t.sin(), t.cos(), 0.) * 15.;
                if self.visible(p, 0) {
                    if let Some(a) = last {
                        self.line(a, p.truncate(), 3.3 - t.abs() * 1.6, stripe)
                    }
                    last = Some(p.truncate())
                } else {
                    last = None
                }
            }
        }
    }
    fn face(&mut self, h: Vec3, m: Mat3, f: &[f32], coat: Coat) {
        let radii = vec3(26., 20., 21.5);
        let project = |az: f32, el: f32, x: f32, y: f32| {
            let d = vec3(az.sin() * el.cos(), el.sin(), az.cos() * el.cos());
            let n = (d / radii / radii).normalize();
            let u = vec3(n.z, 0., -n.x).normalize_or_zero();
            let v = n.cross(u);
            let a = d / (d / radii).length() + x * u + y * v;
            h + m * (a / (a / radii).length())
        };
        if let Some(stripe) = coat.stripe() {
            for side in [-1., 0., 1.] {
                let mut last = None;
                for i in 0..=40 {
                    let t = i as f32 / 40.;
                    let a = (0.27 + 0.12 * t) * side;
                    let b = 0.62 + 2.25 * t;
                    let p = h + m * (radii * vec3(a.sin(), a.cos() * b.sin(), a.cos() * b.cos()));
                    if self.visible(p, 6) {
                        if let Some(q) = last {
                            self.line(q, p.truncate(), 2.5, stripe)
                        }
                        last = Some(p.truncate())
                    } else {
                        last = None
                    }
                }
                if side != 0. {
                    for el in [0., -0.39] {
                        for j in 0..12 {
                            let t = j as f32 / 12.;
                            let p = project(side * (1. + t * 0.56), el - t * 0.32, 0., 0.);
                            if self.visible(p, 6) {
                                self.dot(p.truncate(), 1.3 - t * 0.7, stripe)
                            }
                        }
                    }
                }
            }
        }
        for s in [-1., 1.] {
            let eye = |x, y| project(s * 0.485 + f[1] * 0.09, 0.12 + f[2] * 0.09, x, y);
            let center = eye(0., 0.);
            if !self.visible(center, 6) {
                continue;
            }
            let closed = f[0] < 0.35 || f[3] > 0.5;
            let dizzy = f[4] > 0.5;
            let c = if (closed || dizzy) && coat != Coat::Black {
                0xff4a1f06
            } else {
                coat.eyes()
            };
            let mut last = None;
            for j in 0..=48 {
                let t = j as f32 / 48.;
                let a = TAU * t;
                let p = if dizzy {
                    let b = a * 2.15 + f[5] * s;
                    let r = 6.1 * (0.06 + 0.94 * t);
                    eye(s * r * b.cos(), r * b.sin())
                } else if closed {
                    let x = t * 2. - 1.;
                    eye(x * 5.8, (1. - x * x) * (6.2 * f[3] - 2.8) + 1. - 3. * f[3])
                } else {
                    eye(5.6 * a.cos(), 5.6 * a.sin() * f[0])
                };
                if self.visible(p, 6) {
                    if coat != Coat::Black && !closed && !dizzy {
                        self.line(center.truncate(), p.truncate(), 1., 0xff1d0d04)
                    }
                    if let Some(q) = last {
                        self.line(q, p.truncate(), 1.5, c)
                    }
                    last = Some(p.truncate())
                } else {
                    last = None
                }
            }
        }
        if f[6] > 0.03 {
            let p = project(0., -0.3, 0., -3. * f[6]);
            if self.visible(p, 6) {
                self.oval(p.truncate(), vec2(5.8, 5.6 * f[6]), 0xffa32a38);
                self.oval(
                    p.truncate() + vec2(0., 3. * f[6]),
                    vec2(3.4, 1.7 * f[6]),
                    0xfff2878c,
                )
            }
        }
        if f[7] > 0.01 {
            for j in 0..12 {
                let a = j as f32 * TAU / 12.;
                let d = Vec2::from_angle(a);
                let p = project(0., 0.99, d.x * 7., d.y * 7.);
                let q = project(0., 0.99, d.x * 12., d.y * 12.);
                if self.visible(p, 6) {
                    self.line(
                        p.truncate(),
                        q.truncate(),
                        3.2,
                        alpha(
                            0xffffffff,
                            f[7] * (0.25 + 0.75 * (a / TAU - f[8]).rem_euclid(1.)),
                        ),
                    )
                }
            }
        }
    }
    fn effects(&mut self, p: &[Vec3; COUNT], fx: &[f32], yaw: f32) {
        let head = p[HEAD].truncate();
        let phase = fx[9];
        for j in 0..3 {
            let t = (phase + j as f32 / 3.).fract();
            let a = (t * 6.).min(1.) * ((1. - t) * 4.).min(1.);
            if fx[0] > 0.01 {
                let r = 2.4 + t * 3.;
                let v = head + vec2(17. + t * 17. + 2.2 * (t * 7.).sin(), -20. - 30. * t);
                let pts = [
                    vec2(-0.8, -1.),
                    vec2(0.8, -1.),
                    vec2(-0.8, 1.),
                    vec2(0.8, 1.),
                ]
                .map(|x| v + Vec2::from_angle(-0.14).rotate(x * r));
                self.sticker(&pts, 1.5 + 0.7 * t, 0xff3a3a3a, a * fx[0]);
            }
            if fx[1] > 0.01 {
                let v = head
                    + vec2(
                        if j == 1 { -1. } else { 1. }
                            * (22. + 9. * t + 2.5 * (t * 9. + j as f32).sin()),
                        -14. - 32. * t,
                    );
                let r = 2.6 + 2.2 * (t * 2.).min(1.);
                for (w, c) in [(2.5, WHITE), (0., GOLD)] {
                    for s in [-1., 1.] {
                        self.line(
                            v + vec2(s * 0.5, -0.5) * r,
                            v + vec2(0., 0.43) * r,
                            r + w,
                            alpha(c, a * fx[1]),
                        )
                    }
                }
            }
            if fx[5] > 0.01 {
                let t = (2. * phase + j as f32 / 3.).fract();
                for s in [-1., 1.] {
                    let pts: [Vec2; 9] = std::array::from_fn(|i| {
                        let d = Vec2::from_angle(i as f32 * 0.075 - 0.3);
                        head + vec2(s * d.x, d.y) * (29. + 11. * t)
                    });
                    self.stroke(&pts, 1.5, alpha(0xff8d8d8d, fx[5] * (t * TAU * 0.5).sin()))
                }
            }
        }
        if fx[2] > 0.01 {
            for j in 0..5 {
                let d = Vec2::from_angle(TAU * (phase + j as f32 / 5.));
                let center = head + vec2(d.x * 26., -37. + d.y * 10.);
                let pts: [Vec2; 6] = std::array::from_fn(|i| {
                    center + Vec2::from_angle(i as f32 * TAU * 0.4 - TAU * 0.25) * 4.
                });
                self.sticker(&pts, 1.9, GOLD, fx[2]);
            }
        }
        let both = fx[3] > 0.01 && fx[4] > 0.01;
        for (k, b) in [(14, fx[3]), (20, fx[4])] {
            if b < 0.01 || both && k == 20 {
                continue;
            }
            let foot = if both { (p[14] + p[20]) * 0.5 } else { p[k] };
            let v = vec2(foot.x, foot.y * SIN * SIN + foot.z * COS * SIN);
            for j in -2..=2 {
                let angle = yaw + j as f32 * 0.62;
                let d = vec2(angle.sin(), angle.cos() * SIN);
                let a = v + d * (if both { 17. } else { 11. } + 7. * (1. - b));
                self.sticker(
                    &[a, a + d * (3. + 5. * b) * if j % 2 == 0 { 1. } else { 0.6 }],
                    2.,
                    0xff2b2b2b,
                    b * 1.8,
                )
            }
        }
        if fx[6] > 0.01 {
            for s in [-1., 1.] {
                for j in -1..=1 {
                    let d = vec2(s, j as f32 * 0.45);
                    self.sticker(
                        &[head + d * 26., head + d * (32. + fx[7] * 4.)],
                        2.,
                        GOLD,
                        fx[6],
                    )
                }
            }
        }
    }
}
