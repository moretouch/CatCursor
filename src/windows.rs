use crate::{
    cat::Cat,
    coat::{Coat, COATS},
    native::*,
    rig::{self, Clip::*},
    yarn::screen,
};
use glam::{vec2, Vec2};

use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Media::{timeBeginPeriod, timeEndPeriod},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{HiDpi::*, Input::KeyboardAndMouse::GetAsyncKeyState, Shell::*, WindowsAndMessaging::*},
};

const TRAY: u32 = WM_APP + 1;
const READD: u32 = WM_APP + 3;
thread_local! {static TASKBAR:u32=unsafe{RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())};}
const COMMAND: u32 = WM_APP + 2;
const CLASS: *const u16 = windows_sys::core::w!("CatCursor.Rust");
thread_local! {static EVENTS:RefCell<Vec<(u32,i32,POINT)>>=const{RefCell::new(Vec::new())};}
unsafe extern "system" fn mouse(code: i32, msg: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(
            msg as u32,
            WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
        )
    {
        let m = &*(data as *const MSLLHOOKSTRUCT);
        EVENTS.with_borrow_mut(|q| q.push((msg as u32, m.mouseData as i32 >> 16, m.pt)));
    }
    CallNextHookEx(null_mut(), code, msg, data)
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        TRAY => {
            PostMessageW(hwnd, COMMAND, w, l);
            0
        }
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_CLOSE | WM_ENDSESSION => {
            if msg == WM_CLOSE || w != 0 {
                PostQuitMessage(0);
            }
            0
        }
        _ if msg >= 0xc000 && TASKBAR.with(|&id| msg == id) => {
            PostMessageW(hwnd, READD, 0, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("CatCursor")
}
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn startup(toggle: bool) -> std::io::Result<bool> {
    use winreg::{enums::*, RegKey};
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let key = if toggle {
        user.create_subkey(RUN_KEY)?.0
    } else {
        user.open_subkey(RUN_KEY)?
    };
    let command = format!("\"{}\"", std::env::current_exe()?.display());
    let enabled = key
        .get_value::<String, _>("CatCursor")
        .is_ok_and(|s| s == command);
    if toggle {
        if enabled {
            key.delete_value("CatCursor")?;
        } else {
            key.set_value("CatCursor", &command)?;
        }
    }
    Ok(enabled ^ toggle)
}
// The old instance owns the single-instance mutex until it exits.
unsafe fn after_update(pid: u32) {
    use windows_sys::Win32::System::Threading::*;
    let parent = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    if !parent.is_null() {
        WaitForSingleObject(parent, INFINITE);
        CloseHandle(parent);
    }
    if let Ok(exe) = std::env::current_exe() {
        let old = exe.with_extension(format!("exe.{pid}.old"));
        for _ in 0..20 {
            if !old.exists() || std::fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
struct Options {
    coat: Coat,
    size: i32,
    paused: bool,
    keys: bool,
}
impl Options {
    fn load() -> Self {
        let text = std::fs::read_to_string(folder().join("preferences.txt")).unwrap_or_default();
        Self::parse(&text)
    }
    fn parse(text: &str) -> Self {
        let mut lines = text.lines();
        let key = lines.next();
        let coat = COATS
            .iter()
            .copied()
            .find(|c| Some(c.key()) == key)
            .unwrap_or(Coat::Black);
        let size = match lines.next() {
            Some("55") => 55,
            Some("116") => 116,
            _ => 78,
        };
        Self {
            coat,
            size,
            paused: false,
            keys: lines.next() == Some("keys=on"),
        }
    }
    fn encode(&self) -> String {
        let coat = self.coat.key();
        let keys = if self.keys { "on" } else { "off" };
        format!("{coat}\n{}\nkeys={keys}", self.size)
    }
    fn save(&self) {
        let _ = std::fs::write(folder().join("preferences.txt"), self.encode());
    }
    unsafe fn menu(&self, hwnd: HWND, updates: &crate::update::Updates) -> i32 {
        let menu = CreatePopupMenu();
        let item = |id, label: &str, checked| {
            AppendMenuW(
                menu,
                if checked { MF_CHECKED } else { MF_STRING },
                id,
                wide(label).as_ptr(),
            );
        };
        for (i, coat) in COATS.iter().enumerate() {
            item(100 + i, coat.label(), self.coat == *coat);
        }
        if !self.paused {
            let clips = CreatePopupMenu();
            for (i, label) in [
                "待机",
                "走路",
                "奔跑",
                "坐下",
                "加载",
                "趴下",
                "睡觉",
                "睡醒",
                "左爪",
                "右爪",
                "双爪",
                "转圈摔倒",
                "呼噜转身",
                "伸懒腰",
                "喵叫",
                "翻滚",
            ]
            .into_iter()
            .enumerate()
            {
                AppendMenuW(clips, MF_STRING, 200 + i, wide(label).as_ptr());
            }
            AppendMenuW(menu, MF_POPUP, clips as usize, wide("动作预览").as_ptr());
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        for (id, text) in [(55, "小"), (78, "中"), (116, "大")] {
            item(id, text, self.size == id as i32)
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(
            3,
            if self.paused {
                "恢复猫猫光标"
            } else {
                "暂停并恢复系统指针"
            },
            false,
        );
        item(5, "按键气泡（会显示敏感按键）", self.keys);
        item(6, "开机启动", startup(false).unwrap_or(false));
        item(7, &updates.label, false);
        if !updates.installing() {
            item(4, "退出", false);
        }
        let mut p = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            p.x,
            p.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        id
    }
}
struct Tray(NOTIFYICONDATAW, HHOOK);
impl Tray {
    unsafe fn new() -> Result<Self> {
        let instance = GetModuleHandleW(null());
        let host = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            CLASS,
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure(!host.is_null(), "tray host")?;
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = host;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY;
        data.hIcon = LoadIconW(instance, 1 as _);
        if data.hIcon.is_null() {
            data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION)
        }
        let mut tray = Self(data, null_mut());
        tray.tip("猫猫光标", NIM_ADD)?;
        tray.1 = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), instance, 0);
        ensure(!tray.1.is_null(), "鼠标监听")?;
        timeBeginPeriod(1);
        Ok(tray)
    }
    unsafe fn tip(&mut self, text: &str, action: u32) -> Result<()> {
        let buf = wide(text);
        self.0.szTip[..buf.len()].copy_from_slice(&buf);
        ensure(Shell_NotifyIconW(action, &self.0) != 0, "系统托盘")
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if !self.1.is_null() {
                UnhookWindowsHookEx(self.1);
                timeEndPeriod(1);
            }
            Shell_NotifyIconW(NIM_DELETE, &self.0);
            DestroyWindow(self.0.hWnd);
        }
    }
}
fn point(p: POINT) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}
struct Scene {
    cat: Cat,
    thought: Option<crate::thought::Tracker>,
    body: Layer,
    ball: Layer,
    origin: Vec2,
    extent: Vec2,
    scale: f32,
    down: Option<Vec2>,
}
impl Scene {
    unsafe fn new(p: POINT, opt: &Options) -> Result<Self> {
        let (origin, extent, scale) = display(p, opt)?;
        Ok(Self {
            thought: opt.keys.then(|| crate::thought::Tracker::new(origin)),
            cat: Cat::new((point(p) - origin) / scale),
            body: Layer::new(CLASS, 244., scale, 36.)?,
            ball: Layer::new(CLASS, 180., scale, 6.)?,
            origin,
            extent,
            scale,
            down: None,
        })
    }
    fn local(&self, p: POINT) -> Vec2 {
        (point(p) - self.origin) / self.scale
    }
    fn event(&mut self, msg: u32, d: i32, p: POINT) {
        match msg {
            WM_LBUTTONDOWN => {
                self.down = Some(point(p));
                self.cat.press(Left)
            }
            WM_LBUTTONUP => {
                self.down = None;
                self.cat.release()
            }
            WM_RBUTTONDOWN => self.cat.press(Right),
            WM_MBUTTONDOWN => self.cat.press(Both),
            WM_MOUSEWHEEL => self.cat.scroll(-(d as f32)),
            WM_MOUSEHWHEEL => self.cat.scroll(d as f32),
            _ => {}
        }
    }
    unsafe fn frame(&mut self, p: POINT, dt: f32, opt: &Options, show: bool) -> Result<()> {
        let cursor = self.local(p);
        if let Some(start) = self.down {
            if show && GetAsyncKeyState(1) >= 0 {
                self.event(WM_LBUTTONUP, 0, p)
            } else if !self.cat.held() && start.distance(point(p)) >= 3. {
                self.cat.drag(cursor)
            }
        }
        let cat = &mut self.cat;
        cat.password = self.thought.as_mut().and_then(|t| t.tick(self.scale, dt));
        cat.update(cursor, self.extent / self.scale, dt);
        let head = self.body.surface.cat(&cat.pose, cat.yaw, opt.coat);
        if let Some(t) = &self.thought {
            t.draw(
                &mut self.body.surface,
                head,
                screen(cat.pos + cat.drag_offset()),
                self.extent / self.scale,
            );
        }
        self.body.present(
            self.origin + screen(cat.pos + cat.drag_offset()) * self.scale,
            cat.visual_opacity(255),
            show,
        )?;
        if let Some(y) = &cat.yarn {
            y.draw(&mut self.ball.surface);
            self.ball.present(
                self.origin + screen(y.pos) * self.scale,
                cat.visual_opacity(y.opacity()),
                show,
            )?;
        } else if IsWindowVisible(self.ball.hwnd) != 0 {
            self.ball.hide()
        }
        Ok(())
    }
}
unsafe fn display(p: POINT, opt: &Options) -> Result<(Vec2, Vec2, f32)> {
    let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    ensure(GetMonitorInfoW(monitor, &mut info) != 0, "GetMonitorInfo")?;
    let r = info.rcMonitor;
    let (mut x, mut y) = (96, 96);
    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    Ok((
        vec2(r.left as f32, r.top as f32),
        vec2((r.right - r.left) as f32, (r.bottom - r.top) as f32),
        x as f32 / 96. * opt.size as f32 / 100.,
    ))
}
unsafe fn self_test() -> Result<()> {
    let mut opt = Options::load();
    opt.keys = false;
    let mut p = POINT { x: 320, y: 300 };
    let mut scene = Scene::new(p, &opt)?;
    for (k, clip) in rig::CLIPS.iter().enumerate() {
        opt.coat = COATS[k % COATS.len()];
        for t in [0., 0.4, 0.8] {
            scene.body.surface.cat(&clip.pose(t), -0.94, opt.coat);
            let count = scene
                .body
                .surface
                .pixels
                .iter()
                .filter(|v| **v != 0)
                .count();
            ensure(
                count > 300 && count < scene.body.surface.pixels.len() / 2,
                "动画透明度异常",
            )?;
        }
    }
    for i in 0..200 {
        match i {
            0 | 30 => scene.event(WM_LBUTTONDOWN, 0, p),
            1 | 65 => scene.event(WM_LBUTTONUP, 0, p),
            8 => scene.event(WM_RBUTTONDOWN, 0, p),
            15 => scene.event(WM_MBUTTONDOWN, 0, p),
            24 => scene.event(WM_MOUSEWHEEL, 120, p),
            31..=64 => p.x += 4,
            _ => {}
        }
        scene.frame(p, 1. / 120., &opt, false)?;
        ensure(scene.cat.held() == (31..65).contains(&i), "拖拽状态异常")?;
    }
    ensure(scene.cat.yarn.is_none(), "毛线球未淡出")?;
    for h in [scene.body.hwnd, scene.ball.hwnd] {
        let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let mask = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        ensure(style & mask == mask, "鼠标穿透异常")?;
    }
    Ok(())
}
unsafe fn run(test: bool) -> Result<()> {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let mut wc: WNDCLASSW = zeroed();
    wc.hInstance = GetModuleHandleW(null());
    wc.lpszClassName = CLASS;
    wc.lpfnWndProc = Some(window);
    ensure(RegisterClassW(&wc) != 0, "RegisterClass")?;
    if test {
        let _watcher = Guard::new()?;
        test_pointers()?;
        return self_test();
    }
    let mutex = CreateMutexW(null(), 1, wide("Local\\CatCursor.Windows").as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
        return Ok(());
    }
    ensure(!mutex.is_null(), "CreateMutex")?;
    TASKBAR.with(|_| ());
    let mut tray = Tray::new()?;
    let mut guard = Guard::new()?;
    let mut updates = crate::update::Updates::default();
    let mut opt = Options::load();
    let mut scene: Option<Scene> = None;
    let mut preview = None;
    let mut last = Instant::now();
    let mut start = last;
    let mut frames = 0;
    let mut worst = 0f32;

    let mut next = last;
    loop {
        if updates.poll() {
            return Ok(());
        }
        let mut msg: MSG = zeroed();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                return Ok(());
            }
            if msg.message == READD && msg.hwnd == tray.0.hWnd {
                tray.tip("猫猫光标", NIM_ADD)?;
            }
            if msg.message == COMMAND {
                let action = match msg.lParam as u32 {
                    WM_RBUTTONUP => opt.menu(tray.0.hWnd, &updates),
                    WM_LBUTTONDBLCLK => 3,
                    _ => 0,
                };
                if action != 0 {
                    match action {
                        100..=107 => opt.coat = COATS[action as usize - 100],
                        55 | 78 | 116 => opt.size = action,
                        3 => opt.paused = !opt.paused,
                        5 => opt.keys = !opt.keys,
                        6 => {
                            if let Err(e) = startup(true) {
                                MessageBoxW(
                                    tray.0.hWnd,
                                    wide(&format!("无法更改开机启动：{e}")).as_ptr(),
                                    wide("猫猫光标").as_ptr(),
                                    MB_ICONERROR,
                                );
                            }
                            continue;
                        }
                        7 => {
                            updates.click();
                            continue;
                        }
                        4 => return Ok(()),
                        200..=215 => preview = Some(rig::CLIPS[action as usize - 200]),
                        _ => {}
                    }
                    opt.save();
                    scene = None;
                    EVENTS.with_borrow_mut(Vec::clear);
                    guard.apply(if opt.paused { None } else { Some(false) })?;
                    tray.tip(
                        if opt.paused {
                            "猫猫光标 · 已暂停"
                        } else {
                            "猫猫光标"
                        },
                        NIM_MODIFY,
                    )?;
                    start = Instant::now();
                    last = start;
                    frames = 0;
                    worst = 0.;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let now = Instant::now();
        if now >= next {
            next = if opt.paused {
                now + Duration::from_millis(250)
            } else {
                let sleeping = scene.as_ref().is_some_and(|s| s.cat.clip == Sleep);
                let period = Duration::from_secs_f64(1. / if sleeping { 24. } else { 60. });
                (next + period).max(now)
            };
            let gap = (now - last).as_secs_f32();
            last = now;
            let events = EVENTS.with_borrow_mut(std::mem::take);
            let mut p = zeroed();
            if !opt.paused && GetCursorPos(&mut p) != 0 {
                let bounds = display(p, &opt)?;
                if scene
                    .as_ref()
                    .is_none_or(|s| (s.origin, s.extent, s.scale) != bounds)
                {
                    let down = scene.as_ref().and_then(|s| s.down);
                    let mut new = Scene::new(p, &opt)?;
                    new.down = down;
                    scene = Some(new);
                }
                let scene = scene.as_mut().unwrap();
                if let Some(clip) = preview.take() {
                    scene.cat.preview(clip);
                }
                for (m, d, pt) in events {
                    scene.event(m, d, pt)
                }
                scene.frame(p, gap.clamp(0.001, 0.05), &opt, true)?;
                guard.apply(if scene.cat.held() { None } else { Some(false) })?;
                frames += 1;
                worst = worst.max(gap);
                let secs = (now - start).as_secs_f32();
                if secs >= 3. {
                    tray.tip(
                        &format!(
                            "猫猫光标{} · {:.1} FPS · 最长帧间隔 {:.1} ms",
                            if updates.available() {
                                " · 有新版本"
                            } else {
                                ""
                            },
                            frames as f32 / secs,
                            worst * 1000.
                        ),
                        NIM_MODIFY,
                    )?;
                    frames = 0;
                    worst = 0.;
                    start = now;
                }
            }
        }
        let timeout = next
            .saturating_duration_since(Instant::now())
            .as_micros()
            .div_ceil(1000) as u32;
        MsgWaitForMultipleObjectsEx(0, null(), timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}
pub fn run_app() {
    let mut args = std::env::args().skip(1);
    let mode = args.next();
    unsafe {
        match mode.as_deref() {
            Some("--after-update") => {
                if let Some(pid) = args.next().and_then(|s| s.parse().ok()) {
                    after_update(pid)
                }
            }
            Some("--restore") => std::process::exit((!restore()) as i32),
            Some("--guard") => std::process::exit(
                (!args
                    .next()
                    .and_then(|s| s.parse().ok())
                    .is_some_and(|pid| watch(pid))) as i32,
            ),
            _ => {}
        }
        let test = mode.as_deref() == Some("--self-test");
        let _ = std::fs::create_dir_all(folder());
        let result = run(test);
        if test {
            let _ = std::fs::write(folder().join("test.log"), format!("{result:?}"));
        }
        if let Err(e) = result {
            if !test {
                MessageBoxW(
                    null_mut(),
                    wide(&e).as_ptr(),
                    wide("猫猫光标").as_ptr(),
                    MB_ICONERROR,
                );
            }
            std::process::exit(1)
        }
    }
}
#[test]
fn preferences_preserve_bubble_toggle() {
    let mut opt = Options::parse("orange\n116");
    assert_eq!(Options::parse("unknown").coat, Coat::Black);
    for coat in COATS {
        let mut selected = Options::parse("");
        selected.coat = coat;
        assert_eq!(Options::parse(&selected.encode()).coat, coat);
    }
    assert!(!opt.keys);
    for enabled in [true, false] {
        opt.keys = enabled;
        let loaded = Options::parse(&opt.encode());
        assert_eq!(loaded.keys, enabled);
        assert_eq!(loaded.coat, Coat::Orange);
        assert_eq!(loaded.size, 116);
    }
}
