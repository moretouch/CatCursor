use crate::render::{alpha, Surface};
use glam::{vec2, Vec2};

// Virtual key, macOS hardware key, display label. No text translation.
#[rustfmt::skip]
const KEYS: &[(u8,u8,&str)] = &[
    (0xa2,59,"CTRL"),(0xa3,62,"CTRL"),(0xa0,56,"SHIFT"),(0xa1,60,"SHIFT"),
    (0xa4,58,"ALT"),(0xa5,61,"ALT"),(91,55,"WIN"),(92,54,"WIN"),
    (65,0,"A"),(66,11,"B"),(67,8,"C"),(68,2,"D"),(69,14,"E"),(70,3,"F"),
    (71,5,"G"),(72,4,"H"),(73,34,"I"),(74,38,"J"),(75,40,"K"),(76,37,"L"),
    (77,46,"M"),(78,45,"N"),(79,31,"O"),(80,35,"P"),(81,12,"Q"),(82,15,"R"),
    (83,1,"S"),(84,17,"T"),(85,32,"U"),(86,9,"V"),(87,13,"W"),(88,7,"X"),(89,16,"Y"),(90,6,"Z"),
    (48,29,"0"),(49,18,"1"),(50,19,"2"),(51,20,"3"),(52,21,"4"),(53,23,"5"),
    (54,22,"6"),(55,26,"7"),(56,28,"8"),(57,25,"9"),
    (27,53,"ESC"),(9,48,"TAB"),(32,49,"SPACE"),(13,36,"ENTER"),(8,51,"BACK"),(46,117,"DEL"),
    (37,123,"LEFT"),(38,126,"UP"),(39,124,"RIGHT"),(40,125,"DOWN"),
    (36,115,"HOME"),(35,119,"END"),(33,116,"PGUP"),(34,121,"PGDN"),(20,57,"CAPS"),
    (112,122,"F1"),(113,120,"F2"),(114,99,"F3"),(115,118,"F4"),(116,96,"F5"),(117,97,"F6"),
    (118,98,"F7"),(119,100,"F8"),(120,101,"F9"),(121,109,"F10"),(122,103,"F11"),(123,111,"F12"),
    (186,41,";"),(187,24,"="),(188,43,","),(189,27,"-"),(190,47,"."),(191,44,"/"),
    (192,50,"`"),(219,33,"["),(220,42,"\\"),(221,30,"]"),(222,39,"'"),
    (96,82,"N0"),(97,83,"N1"),(98,84,"N2"),(99,85,"N3"),(100,86,"N4"),(101,87,"N5"),
    (102,88,"N6"),(103,89,"N7"),(104,91,"N8"),(105,92,"N9"),(106,67,"*"),(107,69,"+"),
    (109,78,"-"),(110,65,"."),(111,75,"/"),
];

#[cfg(target_os = "macos")]
extern "C" {
    fn cc_key_down(code: u16) -> bool;
}

fn snapshot() -> u128 {
    let mut mask = 0;
    for (i, &(_win, _mac, _)) in KEYS.iter().enumerate() {
        #[cfg(windows)]
        let down = unsafe {
            windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(_win.into()) < 0
        };
        #[cfg(target_os = "macos")]
        let down = unsafe { cc_key_down(_mac.into()) };
        if down {
            mask |= 1 << i;
        }
    }
    mask
}

use crate::focus::{Focus, Probe};
use std::{collections::VecDeque, time::Instant};

pub struct Tracker {
    probe: Option<Probe>,
    origin: Vec2,
    epoch: u64,
    pending: VecDeque<(Instant, u128)>,
    last: u128,
    thought: Thought,
    private: bool,
    wait_release: bool,
}
impl Tracker {
    pub fn new(origin: Vec2) -> Self {
        Self {
            probe: None,
            origin,
            epoch: 0,
            pending: VecDeque::new(),
            last: 0,
            thought: Thought::default(),
            private: false,
            wait_release: false,
        }
    }
    pub fn tick(&mut self, scale: f32, dt: f32) -> Option<(Vec2, Vec2)> {
        let (verified, focus, epoch) = self.probe.get_or_insert_with(Probe::new).sample();
        self.advance(scale, dt, verified, focus, epoch, snapshot)
    }
    fn advance(
        &mut self,
        scale: f32,
        dt: f32,
        verified: Instant,
        focus: Focus,
        epoch: u64,
        read: impl FnOnce() -> u128,
    ) -> Option<(Vec2, Vec2)> {
        let private = matches!(focus, Focus::Password(_));
        if private != self.private
            || epoch != self.epoch && !private
            || matches!(focus, Focus::Unknown)
        {
            self.pending.clear();
            self.last = 0;
            self.thought = Thought::default();
            self.wait_release = true;
        }
        self.private = private;
        self.epoch = epoch;
        match focus {
            Focus::Unknown => None,
            Focus::Password(rect) => {
                self.thought.questions(dt);
                let (a, b) = rect.unwrap_or((self.origin, self.origin));
                Some(((a - self.origin) / scale, (b - self.origin) / scale))
            }
            Focus::Normal => {
                let mask = read();
                if self.wait_release {
                    self.wait_release = mask != 0;
                    return None;
                }
                if mask != self.last {
                    self.last = mask;
                    self.pending.push_back((Instant::now(), mask));
                }
                // Only reveal edges bracketed by two normal focus checks.
                while self
                    .pending
                    .front()
                    .is_some_and(|(time, _)| *time <= verified)
                {
                    let (_, keys) = self.pending.pop_front().unwrap();
                    self.thought.update(keys, 0.);
                }
                self.thought.update(self.thought.held, dt);
                None
            }
        }
    }
    pub fn draw(&self, surface: &mut Surface, head: Vec2, pos: Vec2, extent: Vec2) {
        self.thought.draw(surface, head, pos, extent);
    }
}

#[derive(Default)]
struct Thought {
    held: u128,
    text: String,
    remaining: f32,
    age: f32,
    since_press: f32,
    modifiers: String,
    recent: VecDeque<String>,
}
fn label(keys: u128) -> String {
    let mut labels = Vec::new();
    for (i, &(_, _, name)) in KEYS.iter().enumerate() {
        if keys & (1 << i) == 0 {
            continue;
        }
        #[cfg(target_os = "macos")]
        let name = match name {
            "WIN" => "CMD",
            "ALT" => "OPT",
            _ => name,
        };
        if labels.last() != Some(&name) {
            labels.push(name);
        }
    }
    labels.join("+")
}
impl Thought {
    fn questions(&mut self, dt: f32) {
        // The animation clock is unrelated to password length or typing cadence.
        self.age += dt;
        self.remaining = 1.2;
        let patterns = ["?", "??", "?!?", "!?", "???", "?!"];
        self.text = patterns[(self.age * 2.5) as usize % patterns.len()].into();
    }
    fn update(&mut self, keys: u128, dt: f32) {
        const MODS: u128 = 0xff;
        let pressed = keys & !self.held;
        if keys != self.held {
            self.remaining = 1.2;
        }
        if pressed != 0 {
            let mods = label(keys & MODS);
            if self.since_press > 0.55 || mods != self.modifiers || pressed & !MODS == 0 {
                self.recent.clear();
            }
            self.modifiers = mods;
            self.since_press = 0.;
            if pressed & !MODS != 0 {
                let mut next = label(pressed & !MODS);
                if next.len() > 16 {
                    next.truncate(14);
                    next.push_str("..");
                }
                if self.recent.len() == 5 {
                    self.recent.pop_front();
                }
                self.recent.push_back(next);
            }
            loop {
                let prefix = &self.modifiers;
                self.text = match self.recent.len() {
                    0 => prefix.clone(),
                    1 if prefix.is_empty() => self.recent[0].clone(),
                    1 => format!("{prefix}+{}", self.recent[0]),
                    _ => {
                        let list = self.recent.make_contiguous().join(" ");
                        if prefix.is_empty() {
                            format!("... {list}")
                        } else {
                            format!("{prefix}+(... {list})")
                        }
                    }
                };
                if self.text.len() <= 22 || self.recent.len() <= 1 {
                    break;
                }
                self.recent.pop_front();
            }
        }
        self.held = keys;
        self.since_press += dt;
        if keys == 0 {
            self.remaining -= dt;
        }
        if self.remaining <= 0. {
            if !self.text.is_empty() {
                *self = Self::default();
            }
        } else {
            self.age += dt;
        }
    }
    fn draw(&self, surface: &mut Surface, head: Vec2, pos: Vec2, extent: Vec2) {
        if self.text.is_empty() {
            return;
        }
        let opacity = (self.remaining / 0.28).min(self.age / 0.09).min(1.);
        let float =
            1.7 * (self.age * 3.).sin() + 5. * (self.age * 22.).sin() * (-self.age * 10.).exp();
        let step = 2.25_f32.min(190. / (self.text.len() * 6) as f32);
        let half = (self.text.len() * 6 - 1) as f32 * step / 2.;
        let radius = (half + 16.).max(27.);
        let min = (-surface.origin / surface.scale).max(-pos) + vec2(radius + 3., 25.);
        let max = ((Vec2::splat(surface.side as f32) - surface.origin) / surface.scale)
            .min(extent - pos)
            - vec2(radius + 3., 25.);
        let above = pos.y + head.y >= 94.;
        let dir = if above { -1. } else { 1. };
        let center = (head + vec2(12., dir * (79. + float))).max(min).min(max);
        let ink = alpha(0xff473954, opacity);
        let cream = alpha(0xfffffbef, opacity);
        for (t, r) in [(0.46, 3.), (0.61, 5.)] {
            let p = head.lerp(center, t) + vec2(-4., 0.);
            surface.dot(p, r + 1.6, ink);
            surface.dot(p, r, cream);
        }
        let dx = vec2(radius - 16., 0.);
        for (border, color) in [(2., ink), (0., cream)] {
            surface.line(center - dx, center + dx, 29. + 2. * border, color);
            let lobes = (dx.x / 29.).ceil() as i32;
            for i in -lobes..=lobes {
                surface.dot(
                    center + vec2(dx.x * i as f32 / lobes as f32, -4.),
                    (if i.abs() == lobes { 15. } else { 18. }) + border,
                    color,
                );
            }
        }
        for (i, ch) in self.text.bytes().enumerate() {
            let start = center + vec2(i as f32 * 6. * step - half, -3. * step);
            for (x, col) in glyph(ch).into_iter().enumerate() {
                for y in 0..7 {
                    if col & (1 << y) != 0 {
                        surface.dot(start + vec2(x as f32, y as f32) * step, step * 0.69, ink);
                    }
                }
            }
        }
    }
}

// Five columns, low bit at the top. The same tiny pixel font on both hosts.
#[rustfmt::skip]
fn glyph(c:u8)->[u8;5]{
    match c {
        b'?'=>[2,1,81,9,6],b'!'=>[0,0,95,0,0],b'('=>[0,28,34,65,0],b')'=>[0,65,34,28,0],
        b'A'=>[126,9,9,9,126],b'B'=>[127,73,73,73,54],b'C'=>[62,65,65,65,34],
        b'D'=>[127,65,65,34,28],b'E'=>[127,73,73,73,65],b'F'=>[127,9,9,9,1],
        b'G'=>[62,65,73,73,58],b'H'=>[127,8,8,8,127],b'I'=>[0,65,127,65,0],
        b'J'=>[32,64,65,63,1],b'K'=>[127,8,20,34,65],b'L'=>[127,64,64,64,64],
        b'M'=>[127,2,12,2,127],b'N'=>[127,4,8,16,127],b'O'=>[62,65,65,65,62],
        b'P'=>[127,9,9,9,6],b'Q'=>[62,65,81,33,94],b'R'=>[127,9,25,41,70],
        b'S'=>[38,73,73,73,50],b'T'=>[1,1,127,1,1],b'U'=>[63,64,64,64,63],
        b'V'=>[31,32,64,32,31],b'W'=>[127,32,24,32,127],b'X'=>[99,20,8,20,99],
        b'Y'=>[3,4,120,4,3],b'Z'=>[97,81,73,69,67],b'0'=>[62,81,73,69,62],
        b'1'=>[0,66,127,64,0],b'2'=>[98,81,73,73,70],b'3'=>[34,65,73,73,54],
        b'4'=>[24,20,18,127,16],b'5'=>[39,69,69,69,57],b'6'=>[62,73,73,73,50],
        b'7'=>[1,113,9,5,3],b'8'=>[54,73,73,73,54],b'9'=>[38,73,73,73,62],
        b'+'=>[8,8,62,8,8],b'-'=>[8;5],b'='=>[20;5],b'*'=>[20,8,62,8,20],
        b'.'=>[0,96,96,0,0],b','=>[0,64,48,0,0],b';'=>[0,64,54,0,0],
        b'/'=>[32,16,8,4,2],b'\\'=>[2,4,8,16,32],b'['=>[0,127,65,65,0],
        b']'=>[0,65,65,127,0],b'`'=>[0,1,2,0,0],b'\''=>[0,0,3,0,0],_=>[0;5],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(name: &str) -> u128 {
        1 << KEYS.iter().position(|k| k.2 == name).unwrap()
    }
    #[test]
    fn chord_release_and_timeout() {
        let mut t = Thought::default();
        let chord = key("CTRL") | key("SHIFT") | key("S");
        t.update(chord, 0.02);
        t.update(chord, 3.);
        assert_eq!(t.text, "CTRL+SHIFT+S");
        t.update(key("CTRL"), 0.03);
        t.update(0, 1.);
        assert_eq!(t.text, "CTRL+SHIFT+S");
        t.update(key("A"), 0.02);
        assert_eq!(t.text, "A");
        t.update(0, 1.21);
        assert!(t.text.is_empty());
    }
    #[test]
    fn rapid_sequence_and_modifiers() {
        let mut t = Thought::default();
        for name in ["X", "S", "H", "U", "R", "U"] {
            t.update(key(name), 0.06);
            t.update(0, 0.03);
        }
        assert_eq!(t.text, "... S H U R U");
        let shift = key("SHIFT");
        t.update(shift, 0.1);
        t.update(shift | key("A"), 0.08);
        t.update(shift, 0.1);
        t.update(shift | key("D"), 0.05);
        assert_eq!(t.text, "SHIFT+(... A D)");
        t.update(0, 0.6);
        t.update(key("B"), 0.06);
        assert_eq!(t.text, "B");
    }
    #[test]
    fn secure_focus_discards_unverified_keys() {
        let mut t = Tracker::new(Vec2::ZERO);
        t.advance(1., 0.1, Instant::now(), Focus::Normal, 0, || key("Q"));
        assert!(t.thought.text.is_empty());
        t.advance(1., 0.1, Instant::now(), Focus::Normal, 0, || key("S"));
        assert_eq!(t.thought.text, "Q");
        t.advance(
            1.,
            0.1,
            Instant::now(),
            Focus::Password(None),
            1,
            || panic!(),
        );
        assert!(t.pending.is_empty() && t.thought.recent.is_empty());
        assert_eq!(t.thought.text, "?");
        t.advance(1., 0.1, Instant::now(), Focus::Normal, 1, || key("S"));
        assert!(t.thought.text.is_empty() && t.pending.is_empty());
        t.advance(1., 0.1, Instant::now(), Focus::Unknown, 2, || panic!());
        assert!(t.thought.text.is_empty());
    }
    #[test]
    fn bubble_preview() {
        assert!(KEYS.len() <= 128);
        for &(_, _, name) in KEYS {
            assert!(name.bytes().all(|b| glyph(b) != [0; 5]));
        }
        let mut t = Thought::default();
        let mut surface = Surface::new(244., 1., 36.);
        let mut rgb = vec![0; 732 * 244 * 3];
        for i in 0..3 {
            let head = surface.cat(
                &crate::rig::Clip::Idle.pose(0.3),
                if i == 2 { 2.6 } else { -0.45 },
                crate::coat::COATS[i],
            );
            if i == 0 {
                for k in ["S", "H", "U", "R", "U"] {
                    t.update(key(k), 0.1);
                    t.update(0, 0.05);
                }
            }
            if i == 1 {
                for k in ["A", "D"] {
                    t.update(key("SHIFT") | key(k), 0.1);
                    t.update(key("SHIFT"), 0.05);
                }
            }
            if i == 2 {
                t = Thought::default();
                t.questions(1.);
            }
            t.draw(&mut surface, head, Vec2::splat(300.), Vec2::splat(600.));
            let mut pixels = vec![0; 244 * 244];
            surface.resolve(&mut pixels);
            for (j, p) in pixels.into_iter().enumerate() {
                let [b, g, r, a] = p.to_le_bytes();
                let bg = ((255 - a) as u16 * 175 / 255) as u8;
                let k = (j / 244 * 732 + i * 244 + j % 244) * 3;
                rgb[k..k + 3].copy_from_slice(&[r + bg, g + bg, b + bg]);
            }
        }
        let mut e = png::Encoder::new(
            std::fs::File::create("target/bubbles.png").unwrap(),
            732,
            244,
        );
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&rgb).unwrap();
    }
}
