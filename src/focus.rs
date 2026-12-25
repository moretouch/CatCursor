//! Inspect only focus metadata, off the render thread. Never request the field value.
use glam::{vec2, Vec2};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Debug)]
pub enum Focus {
    #[default]
    Unknown,
    Normal,
    Password(Option<(Vec2, Vec2)>),
}

#[cfg(windows)]
fn monitor(mut publish: impl FnMut(Instant, Focus) -> bool) {
    use windows::Win32::{System::Com::*, UI::Accessibility::*};
    unsafe fn read(api: &IUIAutomation) -> Option<Focus> {
        let field = api.GetFocusedElement().ok()?;
        let flag = field
            .GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true)
            .ok()?;
        if !bool::try_from(&flag).ok()? {
            return Some(Focus::Normal);
        }
        let rect = field
            .CurrentBoundingRectangle()
            .ok()
            .filter(|r| r.right > r.left && r.bottom > r.top)
            .map(|r| {
                (
                    vec2(r.left as f32, r.top as f32),
                    vec2(r.right as f32, r.bottom as f32),
                )
            });
        Some(Focus::Password(rect))
    }
    // Keep creation, use and release in the same MTA.
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        if let Ok(api) =
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        {
            while publish(Instant::now(), read(&api).unwrap_or_default()) {}
        }
        CoUninitialize();
    }
}
#[cfg(target_os = "macos")]
fn monitor(mut publish: impl FnMut(Instant, Focus) -> bool) {
    extern "C" {
        fn cc_focus(bounds: *mut f32) -> i32;
    }
    loop {
        let start = Instant::now();
        let mut r = [0.; 4];
        let focus = match unsafe { cc_focus(r.as_mut_ptr()) } {
            1 => Focus::Normal,
            2 => Focus::Password(
                (r[2] > r[0] && r[3] > r[1]).then(|| (vec2(r[0], r[1]), vec2(r[2], r[3]))),
            ),
            _ => Focus::Unknown,
        };
        if !publish(start, focus) {
            break;
        }
    }
}

pub struct Probe(Arc<Mutex<(Instant, Focus, u64)>>);
impl Probe {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new((Instant::now(), Focus::Unknown, 0)));
        let weak = Arc::downgrade(&state);
        std::thread::spawn(move || {
            monitor(|start, focus| {
                {
                    let Some(state) = weak.upgrade() else {
                        return false;
                    };
                    let mut s = state.lock().unwrap();
                    if !matches!(focus, Focus::Normal) {
                        s.2 += 1;
                    }
                    s.0 = start;
                    s.1 = focus;
                }
                std::thread::sleep(Duration::from_millis(45));
                weak.strong_count() != 0
            })
        });
        Self(state)
    }
    pub fn sample(&self) -> (Instant, Focus, u64) {
        let (start, focus, epoch) = *self.0.lock().unwrap();
        (
            start,
            if start.elapsed() > Duration::from_millis(300) {
                Focus::Unknown
            } else {
                focus
            },
            epoch,
        )
    }
}
