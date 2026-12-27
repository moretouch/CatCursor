//! AppKit owns the event loop. All calls and pixel-buffer reads happen on its main thread.
use crate::{
    cat::Cat,
    render::Surface,
    rig::{Clip, CLIPS},
    yarn::screen,
};
use glam::{vec2, Vec2};

extern "C" {
    fn cc_run();
}

pub fn run_app() {
    // SAFETY: called once on the process main thread, before any UI exists.
    unsafe { cc_run() }
}

struct Layer {
    surface: Surface,
    pixels: Vec<u32>,
}

// Same layout as CCLayer in AppKit.m. Coordinates in points relative to screen top left.
#[repr(C)]
pub struct Frame {
    pixels: *const u32,
    side: u32,
    x: f32,
    y: f32,
    opacity: f32,
}

impl Layer {
    fn new(width: f32, scale: f32, offset: f32) -> Self {
        let surface = Surface::new(width, scale, offset);
        let pixels = vec![0; (surface.side / 2).pow(2)];
        Self { surface, pixels }
    }
    fn resolve(&mut self, center: Vec2, density: f32, opacity: u8) -> Frame {
        self.surface.resolve(&mut self.pixels);
        let corner = center - self.surface.origin / (2. * density);
        Frame {
            pixels: self.pixels.as_ptr(),
            side: (self.surface.side / 2) as u32,
            x: corner.x,
            y: corner.y,
            opacity: opacity as f32 / 255.,
        }
    }
}

pub struct Scene {
    cat: Cat,
    thought: Option<crate::thought::Tracker>,
    body: Layer,
    ball: Layer,
    scale: f32,
    density: f32,
    down: Option<Vec2>,
}

#[no_mangle]
pub extern "C" fn cc_new(x: f32, y: f32, scale: f32, density: f32) -> *mut Scene {
    Box::into_raw(Box::new(Scene {
        thought: None,
        cat: Cat::new(vec2(x, y) / scale),
        body: Layer::new(244., scale * density, 36.),
        ball: Layer::new(180., scale * density, 6.),
        scale,
        density,
        down: None,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn cc_free(scene: *mut Scene) {
    // SAFETY: the AppKit delegate owns this handle and clears it after releasing it.
    if !scene.is_null() {
        drop(Box::from_raw(scene));
    }
}

#[no_mangle]
pub extern "C" fn cc_input(s: &mut Scene, action: i32, x: f32, y: f32, delta: f32) {
    match action {
        1 => {
            s.down = Some(vec2(x, y));
            s.cat.press(Clip::Left)
        }
        2 => {
            s.down = None;
            s.cat.release()
        }
        3 => s.cat.press(Clip::Right),
        4 => s.cat.press(Clip::Both),
        5 => s.cat.scroll(delta),
        6 => s.thought = Some(crate::thought::Tracker::new(vec2(x, y))),
        200..=215 => s.cat.preview(CLIPS[(action - 200) as usize]),
        _ => (),
    }
}

// The returned buffers remain valid until the next call on this scene. The native
// layer copies them into immutable CFData before handing them to Core Animation.
#[no_mangle]
pub extern "C" fn cc_tick(
    s: &mut Scene,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    dt: f32,
    left: i32,
    coat: i32,
    body: &mut Frame,
    ball: &mut Frame,
) -> i32 {
    let point = vec2(x, y);
    let cursor = point / s.scale;
    if left == 0 {
        if s.down.take().is_some() {
            s.cat.release();
        }
    } else if s.down.is_some_and(|p| p.distance(point) >= 3.) && !s.cat.held() {
        s.cat.drag(cursor);
    }
    s.cat.password = s.thought.as_mut().and_then(|t| t.tick(s.scale, dt));
    s.cat
        .update(cursor, vec2(width, height) / s.scale, dt.clamp(0.001, 0.05));
    let head = s.body.surface.cat(
        &s.cat.pose,
        s.cat.yaw,
        crate::coat::COATS
            .get(coat as usize)
            .copied()
            .unwrap_or(crate::coat::Coat::Black),
    );
    if let Some(t) = &s.thought {
        t.draw(
            &mut s.body.surface,
            head,
            screen(s.cat.pos + s.cat.drag_offset()),
            vec2(width, height) / s.scale,
        );
    }
    let dragging = s.cat.held();
    *body = s.body.resolve(
        screen(s.cat.pos + s.cat.drag_offset()) * s.scale,
        s.density,
        s.cat.visual_opacity(255),
    );
    if let Some(yarn) = &s.cat.yarn {
        yarn.draw(&mut s.ball.surface);
        *ball = s.ball.resolve(
            screen(yarn.pos) * s.scale,
            s.density,
            s.cat.visual_opacity(yarn.opacity()),
        );
    } else {
        ball.pixels = std::ptr::null();
    }
    i32::from(dragging)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retina_drag_and_release() {
        let ptr = cc_new(150., 200., 0.78, 2.);
        let s = unsafe { &mut *ptr };
        let blank = || Frame {
            pixels: std::ptr::null(),
            side: 0,
            x: 0.,
            y: 0.,
            opacity: 0.,
        };
        let (mut body, mut ball) = (blank(), blank());
        cc_input(s, 1, 150., 200., 0.);
        for i in 0..80 {
            let left = i < 10;
            let held = cc_tick(
                s,
                160.,
                200.,
                1024.,
                768.,
                1. / 60.,
                left as i32,
                1,
                &mut body,
                &mut ball,
            );
            assert_eq!(held, left as i32);
            assert_eq!(body.side, 381);
            assert!(!body.pixels.is_null());
            if left {
                assert!(!ball.pixels.is_null());
            }
        }
        assert!(ball.pixels.is_null());
        unsafe {
            cc_free(ptr);
        }
    }
}

// AppKit calls this only on its main thread. The label is copied before returning.
thread_local! {
    static UPDATES: std::cell::RefCell<crate::update::Updates> = Default::default();
}
#[no_mangle]
pub extern "C" fn cc_updates(
    click: bool,
    display: extern "C" fn(*const std::ffi::c_char, bool, bool),
) -> bool {
    UPDATES.with_borrow_mut(|updates| {
        if click {
            updates.click();
        }
        if updates.poll() {
            return true;
        }
        if let Ok(text) = std::ffi::CString::new(updates.label.as_str()) {
            display(text.as_ptr(), updates.installing(), updates.available());
        }
        false
    })
}
