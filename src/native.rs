use crate::render::Surface;
use glam::Vec2;
use std::{
    mem::{size_of, zeroed},
    process::{Child, Command},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::WindowsAndMessaging::*,
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub type Result<T> = std::result::Result<T, String>;
pub fn ensure(ok: bool, what: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(format!("{what}: {}", std::io::Error::last_os_error()))
    }
}

struct Bitmap {
    handle: HBITMAP,
    bits: *mut u32,
    n: i32,
}
impl Bitmap {
    unsafe fn new(n: i32) -> Result<Self> {
        let mut info: BITMAPINFO = zeroed();
        let h = &mut info.bmiHeader;
        h.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        h.biWidth = n;
        h.biHeight = -n;
        h.biBitCount = 32;
        h.biPlanes = 1;
        let mut bits = null_mut();
        let handle = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ensure(!handle.is_null(), "CreateDIBSection")?;
        Ok(Self {
            handle,
            bits: bits.cast(),
            n,
        })
    }
    unsafe fn data(&mut self) -> &mut [u32] {
        std::slice::from_raw_parts_mut(self.bits, (self.n * self.n) as usize)
    }
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.handle);
        }
    }
}

pub struct Layer {
    pub hwnd: HWND,
    dc: HDC,
    old: HGDIOBJ,
    bitmap: Bitmap,
    pub surface: Surface,
}
impl Layer {
    pub unsafe fn new(class: *const u16, width: f32, scale: f32, offset: f32) -> Result<Self> {
        let surface = Surface::new(width, scale, offset);
        let bitmap = Bitmap::new((surface.side / 2) as i32)?;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class,
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        ensure(!hwnd.is_null(), "CreateWindowEx")?;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            DestroyWindow(hwnd);
            return Err("CreateCompatibleDC".into());
        }
        let old = SelectObject(dc, bitmap.handle);
        Ok(Self {
            hwnd,
            dc,
            old,
            bitmap,
            surface,
        })
    }
    pub unsafe fn present(&mut self, center: Vec2, opacity: u8, show: bool) -> Result<()> {
        let n = self.bitmap.n;
        let dst = (center - self.surface.origin * 0.5).round();
        self.surface.resolve(self.bitmap.data());
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        ensure(
            UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &POINT {
                    x: dst.x as i32,
                    y: dst.y as i32,
                },
                &SIZE { cx: n, cy: n },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) != 0,
            "UpdateLayeredWindow",
        )?;
        if show && IsWindowVisible(self.hwnd) == 0 {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(())
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.hwnd, SW_HIDE);
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            SelectObject(self.dc, self.old);
            DeleteDC(self.dc);
        }
    }
}

pub unsafe fn restore() -> bool {
    SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) != 0
}
// Windows consumes the cursor handle on installation. The self-test destroys
// the same handles itself and never calls SetSystemCursor.
pub unsafe fn test_pointers() -> Result<()> {
    laser(false, false)?;
    laser(true, false)
}
unsafe fn laser(hidden: bool, install: bool) -> Result<()> {
    let n = GetSystemMetrics(SM_CXCURSOR).max(32);
    let mut bitmap = Bitmap::new(n)?;
    let mut s = Surface::new(32., n as f32 / 32., 0.);
    s.origin = Vec2::splat((n / 2 * 2) as f32 + 0.5);
    if !hidden {
        for r in 6..=12 {
            s.dot(Vec2::ZERO, r as f32, 0x1e1e0102)
        }
        s.dot(Vec2::ZERO, 5., 0xffffffff);
        s.dot(Vec2::ZERO, 3.5, 0xffff0000);
        s.dot(Vec2::ZERO, 1., 0xffffffff)
    }
    s.resolve(bitmap.data());
    let mask_bytes = vec![if hidden { 255u8 } else { 0 }; ((n + 15) / 16 * 2 * n) as usize];
    let mask = CreateBitmap(n, n, 1, 1, mask_bytes.as_ptr().cast());
    ensure(!mask.is_null(), "CreateBitmap")?;
    let info = ICONINFO {
        fIcon: 0,
        xHotspot: n as u32 / 2,
        yHotspot: n as u32 / 2,
        hbmMask: mask,
        hbmColor: bitmap.handle,
    };
    let result = [
        OCR_NORMAL,
        OCR_IBEAM,
        OCR_WAIT,
        OCR_CROSS,
        OCR_UP,
        OCR_SIZENWSE,
        OCR_SIZENESW,
        OCR_SIZEWE,
        OCR_SIZENS,
        OCR_SIZEALL,
        OCR_NO,
        OCR_HAND,
        OCR_APPSTARTING,
        OCR_HELP,
    ]
    .into_iter()
    .try_for_each(|id| {
        let cursor = CreateIconIndirect(&info);
        ensure(!cursor.is_null(), "CreateIconIndirect")?;
        if install {
            ensure(SetSystemCursor(cursor, id) != 0, "SetSystemCursor")
        } else {
            ensure(DestroyCursor(cursor) != 0, "DestroyCursor")
        }
    });
    DeleteObject(mask);
    result
}

// The watcher only restores a scheme if the parent died with the active event set.
fn name(pid: u32, kind: &str) -> Vec<u16> {
    wide(&format!("Local\\CatCursor.Rust.{pid}.{kind}"))
}
pub unsafe fn watch(pid: u32) -> bool {
    let parent = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    let active = OpenEventW(0x100000, 0, name(pid, "active").as_ptr());
    let ready = OpenEventW(EVENT_MODIFY_STATE, 0, name(pid, "ready").as_ptr());
    if parent.is_null() || active.is_null() || ready.is_null() {
        return false;
    }
    SetEvent(ready);
    WaitForSingleObject(parent, INFINITE) == WAIT_OBJECT_0
        && (WaitForSingleObject(active, 0) != WAIT_OBJECT_0 || restore())
}
pub struct Guard {
    child: Child,
    active: HANDLE,
    mode: Option<bool>,
}
impl Guard {
    pub unsafe fn new() -> Result<Self> {
        let pid = std::process::id();
        let active = CreateEventW(null(), 1, 0, name(pid, "active").as_ptr());
        let ready = CreateEventW(null(), 1, 0, name(pid, "ready").as_ptr());
        ensure(!active.is_null() && !ready.is_null(), "CreateEvent")?;
        let child = std::env::current_exe()
            .and_then(|exe| {
                Command::new(exe)
                    .arg("--guard")
                    .arg(pid.to_string())
                    .spawn()
            })
            .map_err(|e| e.to_string())?;
        let ok = WaitForSingleObject(ready, 5000) == WAIT_OBJECT_0;
        CloseHandle(ready);
        ensure(ok, "指针恢复进程启动失败")?;
        Ok(Self {
            active,
            child,
            mode: None,
        })
    }
    pub unsafe fn apply(&mut self, mode: Option<bool>) -> Result<()> {
        ensure(
            matches!(self.child.try_wait(), Ok(None)),
            "指针恢复进程已退出",
        )?;
        if self.mode == mode {
            return Ok(());
        }
        if let Some(hidden) = mode {
            ensure(SetEvent(self.active) != 0, "SetEvent")?;
            laser(hidden, true)?;
        } else {
            self.reset()?;
        }
        self.mode = mode;
        Ok(())
    }
    unsafe fn reset(&self) -> Result<()> {
        if WaitForSingleObject(self.active, 0) == WAIT_OBJECT_0 {
            ensure(restore(), "恢复系统指针")?;
            ResetEvent(self.active);
        }
        Ok(())
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            let _ = self.reset();
            CloseHandle(self.active);
        }
    }
}
