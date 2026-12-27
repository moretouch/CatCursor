use glam::Vec3;
use Coat::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Coat {
    Black,
    Orange,
    Calico,
    Ragdoll,
    Tabby,
    Siamese,
    Abyssinian,
    Blue,
}
// Stable indices shared with AppKit and its saved preferences.
pub const COATS: [Coat; 8] = [
    Black, Orange, Calico, Ragdoll, Tabby, Siamese, Abyssinian, Blue,
];
const CREAM: u32 = 0xfff9f3e8;
const GINGER: u32 = 0xffee8e35;
const COAL: u32 = 0xff262328;
const SEAL: u32 = 0xff49332e;
const ROSE: u32 = 0xffefa7a5;

impl Coat {
    #[cfg(windows)]
    pub fn key(self) -> &'static str {
        match self {
            Black => "black",
            Orange => "orange",
            Calico => "calico",
            Ragdoll => "ragdoll",
            Tabby => "tabby",
            Siamese => "siamese",
            Abyssinian => "abyssinian",
            Blue => "blue",
        }
    }
    #[cfg(windows)]
    pub fn label(self) -> &'static str {
        match self {
            Black => "黑猫",
            Orange => "橘猫",
            Calico => "三花猫",
            Ragdoll => "布偶猫",
            Tabby => "狸花猫",
            Siamese => "暹罗猫",
            Abyssinian => "阿比西尼亚猫",
            Blue => "小蓝咪",
        }
    }
    pub fn stripe(self) -> Option<u32> {
        match self {
            Orange => Some(0xffc55f14),
            Tabby => Some(0xff413026),
            Abyssinian => Some(0xffae502c),
            _ => None,
        }
    }
    pub fn eyes(self) -> u32 {
        match self {
            Black | Calico => 0xffeab73c,
            Orange => 0xfffff3d6,
            Tabby => 0xffd9e64d,
            Abyssinian => 0xff96cb48,
            _ => 0xff51b5ed,
        }
    }
    pub fn rim(self) -> u32 {
        match self {
            Black => 0xff414141,
            Orange => 0xffb4520f,
            Calico | Ragdoll => 0xffc9bfb2,
            Tabby => 0xff59463d,
            Siamese => 0xff867065,
            Abyssinian => 0xffa44624,
            Blue => 0xff858e95,
        }
    }
    pub fn fur(self, k: usize) -> u32 {
        let tail = (33..=45).contains(&k);
        if matches!(k, 35 | 38 | 41 | 44 | 45) {
            if let Some(stripe) = self.stripe() {
                return stripe;
            }
        }
        match self {
            Black => 0xff050505,
            Orange => GINGER,
            Calico if tail => {
                if k >= 39 {
                    COAL
                } else {
                    GINGER
                }
            }
            Calico => 0xffefe9dc,
            Ragdoll if tail || k >= 47 => 0xffb6aaa3,
            Ragdoll => CREAM,
            Tabby => 0xff988071,
            Siamese if tail || k >= 47 || matches!(k,12..=14|18..=20|24..=26|30..=32) => SEAL,
            Siamese => 0xffdcd1c3,
            Abyssinian if tail => 0xff924624,
            Abyssinian => 0xffcf693a,
            Blue => 0xffafb8c1,
        }
    }
    // Head-local coordinates, +Z towards the nose.
    pub fn head(self, p: Vec3, ear: bool, base: u32) -> u32 {
        let Vec3 { x, y, z } = p;
        if self == Calico {
            if ear || y > 6. - x * 0.42 {
                return if x + y * 0.38 < 1. { COAL } else { GINGER };
            }
        } else if ear {
            if z > -1. && (x.abs() - 15.).abs() < (39. - y) * 0.26 && y > 16. {
                return ROSE;
            }
        } else if z > 0. {
            let mask = (x / 19.).powi(2) + ((y - 1.) / 12.).powi(2);
            match self {
                Siamese if mask < 1. || (x.abs() < 7. && y > 0. && y < 15.) => return 0xff60423c,
                Ragdoll if mask < 1. && x.abs() > 5. - y * 0.48 => return 0xffd1c4ba,
                Blue if mask < 1.25 || (y < 0. && x.abs() < 15.) => return CREAM,
                Abyssinian if y < -1. - x.abs() * 0.35 => return 0xffffd8a3,
                _ => {}
            }
        }
        base
    }
    pub fn body(self, p: Vec3, base: u32) -> u32 {
        match self {
            Calico if (p.z + 13.).powi(2) + (p.y - 5.).powi(2) < 115. && p.x > 0. => GINGER,
            Calico if p.y > 3. && (p.z - 4.).abs() < 11. + p.x * 0.22 => COAL,
            Calico if p.x < 0. && p.z < -9. && p.y > 0. => GINGER,
            Blue if p.z > 10. + p.y.abs() * 0.3 => CREAM,
            Abyssinian if p.z > 10. + p.y.abs() * 0.3 => 0xffffd8a3,
            _ => base,
        }
    }
}
