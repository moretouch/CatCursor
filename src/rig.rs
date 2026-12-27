use glam::{Mat3, Vec3};

// Each clip includes its endpoint. Times are normalized to one cycle.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Clip {
    Idle,
    Walk,
    Run,
    Sit,
    Loading,
    Lie,
    Sleep,
    Wake,
    Left,
    Right,
    Both,
    Spin,
    Purr,
    Stretch,
    Meow,
    Roll,
    Grip,
}
use Clip::*;
pub const CLIPS: [Clip; 17] = [
    Idle, Walk, Run, Sit, Loading, Lie, Sleep, Wake, Left, Right, Both, Spin, Purr, Stretch, Meow,
    Roll, Grip,
];
const START: [usize; 18] = [
    0, 241, 286, 314, 555, 748, 875, 1092, 1261, 1288, 1315, 1348, 1565, 1722, 1891, 1958, 1998,
    2167,
];
const SECONDS: [f32; 17] = [
    4., 0.72, 0.44, 4., 3.2, 2.1, 3.6, 2.8, 0.42, 0.42, 0.52, 3.6, 2.6, 2.8, 1.1, 0.64, 2.8,
];
pub const HEAD: usize = 46;
pub const COUNT: usize = 61;
const ROW: usize = COUNT * 9 + 30;
const DATA: &[u8; 2167 * ROW * 4] = include_bytes!("../assets/rig.bin");
#[derive(Clone)]
pub struct Pose(pub [f32; ROW]);
impl Clip {
    pub fn seconds(self) -> f32 {
        SECONDS[self as usize]
    }
    pub fn pose(self, phase: f32) -> Pose {
        let k = self as usize;
        let n = START[k + 1] - START[k] - 1;
        let f = phase.clamp(0., 1.) * n as f32;
        let idx = (f as usize).min(n - 1);
        let base = (START[k] + idx) * ROW * 4;
        let read = |i: usize| f32::from_le_bytes(DATA[i..i + 4].try_into().unwrap());
        Pose(std::array::from_fn(|i| {
            let b = base + i * 4;
            let a = read(b);
            let z = read(b + ROW * 4);
            let t = f - idx as f32;
            // Do not interpolate backwards across the phase wrap.
            if (i == ROW - 1 || i == ROW - 12) && (a - z).abs() > 0.5 {
                if t < 0.5 {
                    a
                } else {
                    z
                }
            } else {
                a + (z - a) * t
            }
        }))
    }
}
impl Pose {
    pub fn blend(&mut self, other: &Pose, t: f32) {
        for (v, b) in self.0.iter_mut().zip(&other.0) {
            *v += (*b - *v) * t;
        }
    }
    pub fn center(&self, k: usize) -> Vec3 {
        Vec3::from_slice(&self.0[k * 9..])
    }
    pub fn set(&mut self, k: usize, v: Vec3) {
        v.write_to_slice(&mut self.0[k * 9..])
    }
    // Symmetric shape tensor for each fitted ellipsoid, before camera projection.
    pub fn shape(&self, k: usize) -> Mat3 {
        let a = &self.0[k * 9 + 3..];
        Mat3::from_cols_array(&[a[0], a[1], a[2], a[1], a[3], a[4], a[2], a[4], a[5]])
    }
    pub fn axes(&self) -> Mat3 {
        Mat3::from_cols_slice(&self.0[COUNT * 9..])
    }
    // Keep the ears, markings and face attached as the head turns.
    pub fn turn_head(&mut self, yaw: f32, tilt: f32) {
        let rot = Mat3::from_rotation_y(yaw) * Mat3::from_rotation_z(tilt);
        let pivot = self.center(HEAD);
        for k in HEAD..COUNT {
            self.set(k, pivot + rot * (self.center(k) - pivot));
            let m = rot * self.shape(k) * rot.transpose();
            self.0[k * 9 + 3..k * 9 + 9].copy_from_slice(&[
                m.x_axis.x, m.x_axis.y, m.x_axis.z, m.y_axis.y, m.y_axis.z, m.z_axis.z,
            ]);
        }
        let axes = rot * self.axes();
        self.0[COUNT * 9..COUNT * 9 + 9].copy_from_slice(&axes.to_cols_array());
    }
    pub fn look(&mut self, x: f32, y: f32) {
        for (index, delta) in [(10, x), (11, y)] {
            let v = &mut self.0[COUNT * 9 + index];
            *v = (*v + delta).clamp(-1., 1.);
        }
    }
    pub fn face(&self) -> &[f32] {
        &self.0[COUNT * 9 + 9..]
    }
    pub fn fx(&self) -> &[f32] {
        &self.0[ROW - 10..]
    }
}
