use crate::layout::*;
use crate::{
    app_window::{self, Mode},
    lyrics::{Lines, Song},
    media::{self, Cmd},
    model::*,
    net,
    player::{self, Notice},
    render::*,
};
use std::{
    fs,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::mpsc::*,
    thread,
};
use windows::Win32::System::Com::*;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::*, Registry::*, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
const TRAY: u32 = WM_APP + 1;
const UPDATE: u32 = WM_APP + 2;
const ACTION: u32 = WM_APP + 3;
const MENU: usize = 1;
const PIN: usize = 2;
const PASS: usize = 3;
const CLEAN: usize = 4;
const HIDE: usize = 5;
const PLAY: usize = 6;
const PREV: usize = 7;
const NEXT: usize = 8;
const QUIT: usize = 9;
const RETRY: usize = 10;
const SAVE: usize = 11;
const SHOW: usize = 12;
const RESET: usize = 13;
const AUTO: usize = 14;
const REFRESH: usize = 15;
const BOLD: usize = 16;
const SHADOW: usize = 17;
const LAUNCH: usize = 18;
const TRAY_ADD: usize = 19;
const CLEAR: usize = 20;
const EARLY: usize = 21;
const LATE: usize = 22;
const ZERO: usize = 23;
const FIT: usize = 24;
const WHEEL: usize = 25;
const BROWSER: usize = 26;
const OPEN_START: usize = 27;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn error(s: &str) {
    MessageBoxW(
        null_mut(),
        wide(s).as_ptr(),
        w!("FloatLyrics"),
        MB_ICONWARNING,
    );
}
impl Settings {
    fn load() -> Self {
        let mut s: Self = fs::read(net::dir().join("settings.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        s.size = s.size.clamp(14, 60);
        s.width = s.width.clamp(MIN_W, MAX_W);
        s.opacity = s.opacity.clamp(0, 100);
        s.lines = s.lines.clamp(1, 3);
        s.font = s.font.min(2);
        s.color = s.color.min(3);
        s.source = s.source.min(2);
        s.offset = s.offset.clamp(-10000, 10000);
        s
    }
    fn store(&self) -> bool {
        let folder = net::dir();
        let temp = folder.join("settings.tmp");
        serde_json::to_vec_pretty(self).is_ok_and(|data| {
            fs::write(&temp, data)
                .and_then(|_| fs::rename(&temp, folder.join("settings.json")))
                .is_ok()
        })
    }
}

const SAVE_TIMER: usize = 2;
struct Saver {
    saved: Settings,
    due: Option<std::time::Instant>,
}
impl Saver {
    unsafe fn schedule(&mut self, h: HWND, s: &Settings) {
        if *s == self.saved {
            KillTimer(h, SAVE_TIMER);
            self.due = None;
            return;
        }
        self.due = Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
        if SetTimer(h, SAVE_TIMER, 2000, None) == 0 {
            self.flush(h, s);
        }
    }
    unsafe fn flush(&mut self, h: HWND, s: &Settings) {
        KillTimer(h, SAVE_TIMER);
        self.due = None;
        if *s != self.saved && s.store() {
            self.saved = s.clone();
        }
    }
}
unsafe fn startup(toggle: bool) -> bool {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w!("FloatLyrics");
    let exists = RegGetValueW(
        HKEY_CURRENT_USER,
        key,
        name,
        RRF_RT_REG_SZ,
        null_mut(),
        null_mut(),
        null_mut(),
    ) == 0;
    if toggle {
        let mut h = null_mut();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key,
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut h,
            null_mut(),
        ) != 0
        {
            error("無法修改登入啟動設定");
            return exists;
        }
        let result = if exists {
            RegDeleteValueW(h, name)
        } else if let Ok(exe) = std::env::current_exe() {
            let path = wide(&format!("\"{}\"", exe.display()));
            RegSetValueExW(
                h,
                name,
                0,
                REG_SZ,
                path.as_ptr().cast(),
                (path.len() * 2) as u32,
            )
        } else {
            1
        };
        RegCloseKey(h);
        if result != 0 {
            error("無法修改登入啟動設定");
        }
    }
    exists
}
unsafe fn item(m: HMENU, id: usize, label: &str, on: bool) {
    AppendMenuW(
        m,
        MF_STRING | if on { MF_CHECKED } else { 0 },
        id,
        wide(label).as_ptr(),
    );
}
unsafe fn sub(m: HMENU, label: &str) -> HMENU {
    let sm = CreatePopupMenu();
    AppendMenuW(m, MF_POPUP, sm as usize, wide(label).as_ptr());
    sm
}
unsafe fn menu(h: HWND, s: &Settings, pass: bool) -> usize {
    let m = CreatePopupMenu();
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    item(
        m,
        if IsWindowVisible(h) == 0 { SHOW } else { HIDE },
        if IsWindowVisible(h) == 0 {
            "顯示歌詞"
        } else {
            "隱藏到系統匣"
        },
        false,
    );
    item(m, LAUNCH, "開啟 YouTube Music", false);
    let modes = sub(m, "播放器模式");
    for (index, mode) in Mode::ALL.into_iter().enumerate() {
        item(modes, 180 + index, mode.label(), mode == s.player_mode);
    }
    item(m, BROWSER, "用預設瀏覽器開啟", false);
    item(m, OPEN_START, "啟動時開啟播放器", s.open_start);
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    item(m, PIN, "永遠置頂", s.pin);
    item(m, CLEAN, "只顯示歌詞（雙擊歌詞區）", s.clean);
    item(m, PASS, "滑鼠穿透\tCtrl+Alt+L", pass);
    let alpha = sub(m, &format!("背景不透明度　{}%", s.opacity));
    for i in 0..=20 {
        item(
            alpha,
            100 + i,
            &format!("{}%", i * 5),
            s.opacity == i as i32 * 5,
        )
    }
    let layout = sub(m, "歌詞行數與視窗大小");
    item(layout, FIT, "還原預設大小", false);
    for (i, v) in ["單行", "雙行", "三行"].iter().enumerate() {
        item(layout, 130 + i, v, s.lines == 1 + i as i32)
    }
    for (i, v) in [420, 600, 800, 1000, 1280].iter().enumerate() {
        item(layout, 140 + i, &format!("寬度　{v}"), s.width == *v)
    }
    let font = sub(m, "字體與顏色");
    for (i, v) in ["Segoe UI", "微軟正黑體", "游ゴシック"].iter().enumerate() {
        item(font, 150 + i, v, s.font == i as u8)
    }
    item(font, BOLD, "粗體", s.bold);
    item(font, SHADOW, "文字陰影", s.shadow);
    for (i, v) in ["薄荷綠", "暖白", "琥珀黃", "天空藍"].iter().enumerate() {
        item(font, 160 + i, v, s.color == i as u8)
    }
    let sizes = sub(font, "文字大小");
    for i in [16, 20, 24, 28, 32, 36, 42, 48, 56] {
        item(sizes, 200 + i, &i.to_string(), s.size == i as i32)
    }
    let src = sub(m, "媒體來源");
    for (i, v) in ["自動跟隨播放器", "只跟隨 Chrome", "只跟隨 Microsoft Edge"]
        .iter()
        .enumerate()
    {
        item(src, 170 + i, v, s.source == i as u8)
    }
    item(src, REFRESH, "重新偵測", false);

    let lyrics = sub(m, "歌詞與同步");
    item(lyrics, RETRY, "重新查詢歌詞", false);
    item(lyrics, EARLY, "提前 0.25 秒", false);
    item(lyrics, LATE, "延後 0.25 秒", false);
    item(
        lyrics,
        ZERO,
        &format!("重設時間差（目前 {:+.2} 秒）", s.offset as f64 / 1000.),
        false,
    );
    let cache_menu = sub(lyrics, "歌詞快取");
    AppendMenuW(
        cache_menu,
        MF_STRING | MF_GRAYED,
        0,
        wide(&net::usage()).as_ptr(),
    );
    item(cache_menu, CLEAR, "清除磁碟與記憶體快取", false);
    item(m, AUTO, "登入 Windows 時啟動", startup(false));
    item(m, RESET, "移回主螢幕並解除穿透", false);
    item(m, QUIT, "結束 FloatLyrics", false);
    SetForegroundWindow(h);
    let result = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
    PostMessageW(h, WM_NULL, 0, 0);
    DestroyMenu(m);
    result as usize
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg >= 0xC000 && msg == RegisterWindowMessageW(w!("TaskbarCreated")) {
        PostMessageW(h, ACTION, TRAY_ADD, 0);
        return 0;
    }
    let action = match msg {
        WM_RBUTTONUP => MENU,
        WM_SETCURSOR if (l & 65535) == HTCLIENT as isize => {
            let mut p = zeroed();
            let mut r: RECT = zeroed();
            GetCursorPos(&mut p);
            GetWindowRect(h, &mut r);
            let scale = GetDpiForWindow(h).max(96) as f32 / 96.;
            let dip = |v: i32| (v as f32 / scale).floor() as i32;
            let (x, y, wid, ht) = (
                dip(p.x - r.left),
                dip(p.y - r.top),
                dip(r.right - r.left),
                dip(r.bottom - r.top),
            );
            let cursor = match edge(x, y, wid, ht) {
                LEFT | RIGHT => IDC_SIZEWE,
                TOP | BOTTOM => IDC_SIZENS,
                5 | 10 => IDC_SIZENWSE,
                6 | 9 => IDC_SIZENESW,
                _ if CAN_SEEK.with(|v| v.get()) && rail(x, y, wid, ht) => IDC_HAND,
                _ => IDC_ARROW,
            };
            SetCursor(LoadCursorW(null_mut(), cursor));
            return 1;
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            PostMessageW(h, UPDATE, 0, 0);
            return 0;
        }
        WM_MOUSEWHEEL => {
            PostMessageW(h, ACTION, WHEEL, w as isize);
            return 0;
        }
        WM_HOTKEY => PASS,
        WM_EXITSIZEMOVE => SAVE,
        WM_DISPLAYCHANGE => RESET,
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            SAVE
        }
        WM_CLOSE => QUIT,
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_KEYDOWN => match w as u16 {
            VK_SPACE => PLAY,
            VK_ESCAPE => HIDE,
            VK_RIGHT => NEXT,
            VK_LEFT => PREV,
            _ => return DefWindowProcW(h, msg, w, l),
        },
        TRAY => match l as u32 {
            WM_LBUTTONUP => SHOW,
            WM_RBUTTONUP => MENU,
            _ => return 0,
        },
        _ => return DefWindowProcW(h, msg, w, l),
    };
    PostMessageW(h, ACTION, action, l);
    0
}
unsafe fn tray(h: HWND, op: u32) -> bool {
    let mut data: NOTIFYICONDATAW = zeroed();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = h;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = TRAY;
    let tip = wide("FloatLyrics · 右鍵開啟設定");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    let mut pixels = [0u32; 32 * 32];
    for y in 0..32i32 {
        for x in 0..32i32 {
            let d = (x * 2 - 31).pow(2) + (y * 2 - 31).pow(2);
            if d <= 940 {
                pixels[(y * 32 + x) as usize] = if (6..26).contains(&x)
                    && (x - 6) % 4 < 3
                    && (y - 16).abs() < [4, 8, 6, 10, 5][((x - 6) / 4) as usize]
                {
                    0xffb3f3d5
                } else {
                    0xff193b34
                };
            }
        }
    }
    data.hIcon = CreateIcon(
        GetModuleHandleW(null()),
        32,
        32,
        1,
        32,
        [0u8; 128].as_ptr(),
        pixels.as_ptr().cast(),
    );
    let ok = Shell_NotifyIconW(op, &data) != 0;
    DestroyIcon(data.hIcon);
    ok
}
enum Event {
    Cleared(bool),
    Player(Notice),
    Media(Option<Track>),
    Lyrics(u64, Result<Lines, &'static str>),
}
unsafe fn place(h: HWND, s: &Settings, pass: bool, move_it: bool) {
    let mut style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if pass {
        style |= WS_EX_TRANSPARENT
    } else {
        style &= !WS_EX_TRANSPARENT
    }
    SetWindowLongW(h, GWL_EXSTYLE, style as i32);
    let (mut x, mut y) = s.pos.unwrap_or((-10000, -10000));
    if MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_null() {
        let mut work: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let (w, h) = dimensions(s);
        let scale = GetDpiForSystem() as f32 / 96.;
        x = (work.right - (w as f32 * scale) as i32) / 2;
        y = work.bottom - (h as f32 * scale) as i32 - 48;
        x = x.max(work.left);
        y = y.max(work.top);
    }
    SetWindowPos(
        h,
        if s.pin { HWND_TOPMOST } else { HWND_NOTOPMOST },
        x,
        y,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOSIZE | if move_it { 0 } else { SWP_NOMOVE },
    );
}
thread_local! {static CAN_SEEK:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
#[derive(Clone, Copy)]
enum Drag {
    Lyrics(LyricPress),
    Size(Resize),
    Seek {
        generation: u64,
        duration: i64,
        target: i64,
    },
}
fn logical(l: isize, dpi: u32) -> (i32, i32) {
    let scale = dpi.max(96) as f32 / 96.;
    (
        ((l as i16) as f32 / scale).floor() as i32,
        (((l >> 16) as i16) as f32 / scale).floor() as i32,
    )
}
unsafe fn hit(h: HWND, s: &Settings, l: isize) -> usize {
    if !s.clean {
        let scale = GetDpiForWindow(h) as f32 / 96.;
        let x = ((l as i16) as f32 / scale) as i32;
        let y = (((l >> 16) as i16) as f32 / scale) as i32;
        let (width, height) = dimensions(s);
        if y < lyric_insets(s).0 {
            if x < 137 {
                return LAUNCH;
            }
            match width - x {
                0..=40 => return HIDE,
                41..=75 => return MENU,
                76..=110 => return PIN,
                _ => {}
            }
        }
        if y > height - 44 {
            match x - width / 2 {
                -68..=-25 => return PREV,
                -24..=24 => return PLAY,
                25..=68 => return NEXT,
                _ => {}
            }
            if x > width - 90 {
                return MENU;
            }
        }
    }
    ReleaseCapture();
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    SendMessageW(
        h,
        WM_NCLBUTTONDOWN,
        HTCAPTION as usize,
        ((p.x as u16 as u32) | ((p.y as u16 as u32) << 16)) as isize,
    );
    PostMessageW(h, UPDATE, 0, 0);
    0
}
pub unsafe fn run() {
    let smoke = std::env::args().any(|a| a == "--smoke-test");
    if !smoke {
        let mutex = CreateMutexW(null(), 0, w!("Local\\FloatLyricsWindows_v1"));
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let old = FindWindowW(w!("FloatLyricsOverlay"), null());
            if !old.is_null() {
                PostMessageW(old, ACTION, SHOW, 0);
            }
            return;
        }
    }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
        std::process::exit(2)
    }
    let instance = GetModuleHandleW(null());
    let mut wc: WNDCLASSW = zeroed();
    wc.style = CS_DBLCLKS;
    wc.hInstance = instance;
    wc.lpfnWndProc = Some(proc);
    wc.lpszClassName = w!("FloatLyricsOverlay");
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        wc.lpszClassName,
        w!("FloatLyrics"),
        WS_POPUP,
        0,
        0,
        600,
        200,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if h.is_null() {
        if !smoke {
            error("無法建立歌詞視窗")
        }
        std::process::exit(3)
    }
    let Ok(renderer) = Renderer::new() else {
        if !smoke {
            error("無法初始化 Direct2D 或 DirectWrite")
        }
        std::process::exit(4)
    };
    let mut s = if smoke {
        Settings::default()
    } else {
        Settings::load()
    };
    let mut pass = false;
    let mut state = State::default();
    place(h, &s, false, true);
    let mut last = state.frame(&s).0;
    if let Err(e) = renderer.paint(h, &s, &last, GetDpiForWindow(h)) {
        if !smoke {
            error(&format!("無法顯示歌詞\n{e}"))
        }
        std::process::exit(5)
    }
    ShowWindow(h, SW_SHOWNOACTIVATE);
    if smoke {
        for a in [0, 65, 100] {
            s.opacity = a;
            s.pin = a == 65;
            place(h, &s, a == 0, false);
            if renderer.paint(h, &s, &last, 96).is_err()
                || IsWindowVisible(h) == 0
                || ((GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0) != s.pin)
            {
                std::process::exit(6)
            }
        }
        let mut example = last;
        example.progress = Some((65000, 180000, true));
        for (dpi, side, point) in [
            (96, RIGHT | BOTTOM, (100, 50)),
            (144, LEFT | TOP, (60, 30)),
            (120, RIGHT | BOTTOM, (-1500, -750)),
        ] {
            let r = Resize {
                edge: side,
                anchor: (0, 0),
                pos: (100, 100),
                size: dimensions(&s),
                dpi,
            };
            r.apply(&mut s, point);
            let (w, ht) = dimensions(&s);
            let mut bounds: RECT = zeroed();
            if renderer.paint(h, &s, &example, dpi).is_err()
                || GetWindowRect(h, &mut bounds) == 0
                || bounds.right - bounds.left != (w * dpi as i32 + 48) / 96
                || bounds.bottom - bounds.top != (ht * dpi as i32 + 48) / 96
            {
                std::process::exit(7);
            }
        }
        DestroyWindow(h);
        return;
    }
    let mut saver = Saver {
        saved: s.clone(),
        due: None,
    };
    let mut tray_ok = tray(h, NIM_ADD);
    let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
    let hotkey = RegisterHotKey(h, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x4c) != 0;
    let (tx, rx) = channel();
    let (jobs, requests) = channel::<(u64, Song, bool)>();
    let (out, events) = channel();
    let address = h as usize;
    let update = move |event| {
        if out.send(event).is_ok() {
            PostMessageW(address as HWND, UPDATE, 0, 0);
        }
    };
    let clear_notify = update.clone();
    let mut clearing: Option<thread::JoinHandle<()>> = None;
    let player_notify = update.clone();
    let mut embedded: HWND = null_mut();
    let mut starting = false;
    let mut preferred = 0;
    if s.open_start {
        PostMessageW(h, ACTION, LAUNCH, 0);
    }
    let music = update.clone();
    let mt = tx.clone();
    let src = s.source;
    thread::spawn(move || media::listen(mt, rx, src, |t| music(Event::Media(t))));
    thread::spawn(move || {
        net::cache();
        while let Ok(job) = requests.recv() {
            let (id, song, fresh) = requests.try_iter().last().unwrap_or(job);
            update(Event::Lyrics(id, net::fetch(&song, fresh)));
        }
    });
    let mut drag: Option<Drag> = None;
    let mut lyric_clicked = false;
    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        let mut force = false;
        if drag.is_some() && GetCapture() != h {
            drag = None;
            force = true;
        }
        // Windows classifies the second press using the user's double-click
        // settings. Outside the lyrics it must still act as a regular press.
        if msg.hwnd == h
            && matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)
            && drag.is_none()
        {
            let double = std::mem::take(&mut lyric_clicked) && msg.message == WM_LBUTTONDBLCLK;
            let dpi = GetDpiForWindow(h).max(96);
            let (x, y) = logical(msg.lParam, dpi);
            let (w, ht) = dimensions(&s);
            let side = edge(x, y, w, ht);
            if side != 0 {
                let mut r = zeroed();
                GetWindowRect(h, &mut r);
                drag = Some(Drag::Size(Resize {
                    edge: side,
                    anchor: (msg.pt.x, msg.pt.y),
                    pos: (r.left, r.top),
                    size: (w, ht),
                    dpi,
                }));
            } else if in_lyrics(&s, x, y) {
                if double {
                    PostMessageW(h, ACTION, CLEAN, 0);
                    continue;
                }
                let mut r = zeroed();
                GetWindowRect(h, &mut r);
                drag = Some(Drag::Lyrics(LyricPress {
                    anchor: (msg.pt.x, msg.pt.y),
                    origin: (r.left, r.top),
                    threshold: (
                        GetSystemMetricsForDpi(SM_CXDRAG, dpi).max(1),
                        GetSystemMetricsForDpi(SM_CYDRAG, dpi).max(1),
                    ),
                    moved: false,
                }));
            } else if !s.clean && rail(x, y, w, ht) {
                let Some(t) = state
                    .track
                    .as_ref()
                    .filter(|t| t.seekable && t.duration_ms > 0)
                else {
                    continue;
                };
                drag = Some(Drag::Seek {
                    generation: state.generation,
                    duration: t.duration_ms,
                    target: seek_ms(x, w, t.duration_ms),
                });
            } else {
                let action = hit(h, &s, msg.lParam);
                if action != 0 {
                    PostMessageW(h, ACTION, action, 0);
                }
                continue;
            }
            SetCapture(h);
        } else if msg.hwnd == h
            && drag.is_some()
            && matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONUP)
        {
            let done = msg.message == WM_LBUTTONUP;
            match drag.take() {
                Some(Drag::Lyrics(mut press)) => {
                    if let Some((left, top)) = press.position((msg.pt.x, msg.pt.y)) {
                        SetWindowPos(
                            h,
                            null_mut(),
                            left,
                            top,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    if !done {
                        drag = Some(Drag::Lyrics(press));
                        continue;
                    }
                    if press.moved {
                        PostMessageW(h, ACTION, SAVE, 0);
                    } else {
                        let (x, y) = logical(msg.lParam, GetDpiForWindow(h));
                        lyric_clicked = in_lyrics(&s, x, y);
                    }
                }
                Some(Drag::Size(r)) => {
                    r.apply(&mut s, (msg.pt.x, msg.pt.y));
                    if let Some((left, top)) = s.pos {
                        SetWindowPos(
                            h,
                            null_mut(),
                            left,
                            top,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    force = true;
                    if done {
                        saver.schedule(h, &s)
                    } else {
                        drag = Some(Drag::Size(r));
                    }
                }
                Some(Drag::Seek {
                    generation,
                    duration,
                    ..
                }) if generation == state.generation => {
                    let (x, _) = logical(msg.lParam, GetDpiForWindow(h));
                    let target = seek_ms(x, s.width, duration);
                    if !done {
                        drag = Some(Drag::Seek {
                            generation,
                            duration,
                            target,
                        })
                    } else if let Some(t) = state.track.as_mut().filter(|t| t.seekable) {
                        if embedded.is_null() {
                            let _ = tx.send(Cmd::Seek(target, t.song.clone()));
                        } else {
                            PostMessageW(embedded, player::CONTROL, 13, target as isize);
                        }
                        t.clock.base = target;
                        t.clock.sampled = std::time::Instant::now();
                    }
                }
                _ => {}
            }
            if drag.is_none() {
                ReleaseCapture();
            }
        } else if msg.message == UPDATE {
            for event in events.try_iter() {
                match event {
                    Event::Media(t) => if embedded.is_null(){state.load(t,&jobs,false)},
                    Event::Player(notice)=> match notice{
                       Notice::Ready(handle)=>{starting=false;embedded=handle as HWND;state.load(None,&jobs,false);
                            if s.player_mode!=Mode::WebView{PostMessageW(embedded,WM_CLOSE,0,0);}
                       }
                       Notice::Music(track)=>state.load(track,&jobs,false),
                       Notice::External=>{PostMessageW(h,ACTION,180,0);},
                       Notice::Overlay=>{PostMessageW(h,ACTION,SHOW,0);},
                       Notice::Failure=>{if MessageBoxW(h,w!("內建播放器無法啟動，請確認已安裝 Microsoft Edge WebView2 Runtime。要改用 Chrome 或 Edge 獨立視窗嗎？"),w!("FloatLyrics"),MB_ICONWARNING|MB_YESNO)==IDYES{PostMessageW(h,ACTION,180,0);}},
                       Notice::Closed=>{starting=false;embedded=null_mut();state.load(None,&jobs,false);let _=tx.send(Cmd::Refresh);}
                    },
                    Event::Cleared(ok)=>{
                        clearing=None;
                        if !ok {error("部分歌詞檔無法清除，請稍後再試。")}
                    }
                    Event::Lyrics(id, result) => state.accept(id, result),
                }
            }
        } else if msg.hwnd == h && msg.message == WM_TIMER && msg.wParam == SAVE_TIMER {
            if saver.due.is_some_and(|d| std::time::Instant::now() >= d) {
                saver.flush(h, &s);
            }
            continue;
        } else if msg.message == WM_TIMER && msg.wParam == 1 {
        } else if msg.message == ACTION || msg.message == taskbar {
            lyric_clicked = false;
            let mut a = if msg.message == taskbar {
                TRAY_ADD
            } else {
                msg.wParam
            };

            if a == MENU {
                a = menu(h, &s, pass);
                PostMessageW(h, UPDATE, 0, 0);
            }
            if (180..184).contains(&a) {
                s.player_mode = Mode::ALL[a - 180];
                saver.schedule(h, &s);
                a = LAUNCH;
            }
            if a == 0 {
                continue;
            }
            let mut move_it = false;
            match a {
                FIT => {
                    s.width = 600;
                    s.height = 0;
                    s.clean_height = 0;
                }
                PIN => s.pin = !s.pin,
                CLEAN => s.clean = !s.clean,
                PASS => {
                    if tray_ok || hotkey || pass {
                        pass = !pass
                    } else {
                        error("系統匣和快捷鍵無法使用，暫時無法開啟穿透")
                    }
                }
                HIDE => {
                    if tray_ok {
                        ShowWindow(h, SW_HIDE);
                    } else {
                        error("無法存取系統匣")
                    }
                }
                SHOW => {
                    ShowWindow(h, SW_SHOWNOACTIVATE);
                    SetForegroundWindow(h);
                }
                PLAY | PREV | NEXT if !embedded.is_null() => {
                    PostMessageW(
                        embedded,
                        player::CONTROL,
                        match a {
                            PLAY => 10,
                            PREV => 11,
                            _ => 12,
                        },
                        0,
                    );
                }
                PLAY | PREV | NEXT => {
                    let _ = tx.send(if a == PLAY {
                        Cmd::Play
                    } else if a == PREV {
                        Cmd::Prev
                    } else {
                        Cmd::Next
                    });
                }
                QUIT => break,
                RETRY => state.load(state.track.clone(), &jobs, true),
                SAVE => {
                    let mut r = zeroed();
                    GetWindowRect(h, &mut r);
                    s.pos = Some((r.left, r.top));
                }
                RESET => {
                    s.pos = None;
                    pass = false;
                    move_it = true;
                    ShowWindow(h, SW_SHOWNOACTIVATE);
                }
                AUTO => {
                    startup(true);
                }
                REFRESH => {
                    let _ = tx.send(Cmd::Refresh);
                }
                BOLD => s.bold = !s.bold,
                SHADOW => s.shadow = !s.shadow,
                OPEN_START => s.open_start = !s.open_start,
                LAUNCH if s.player_mode != Mode::WebView => {
                    if let Some(browser) = app_window::launch(s.player_mode) {
                        if !embedded.is_null() {
                            PostMessageW(embedded, WM_CLOSE, 0, 0);
                        }
                        preferred = browser.preferred_source();
                        if s.source != 0 && s.source != preferred - 2 {
                            s.source = 0;
                            saver.schedule(h, &s);
                        }
                        state.load(None, &jobs, false);
                        let _ = tx.send(Cmd::Source(if s.source == 0 {
                            preferred
                        } else {
                            s.source
                        }));
                    } else if MessageBoxW(
                        h,
                        w!("找不到所選瀏覽器或無法啟動，是否改用預設瀏覽器開啟 YouTube Music？"),
                        w!("FloatLyrics"),
                        MB_YESNO | MB_ICONWARNING,
                    ) == IDYES
                    {
                        PostMessageW(h, ACTION, BROWSER, 0);
                    }
                }
                LAUNCH => {
                    if !embedded.is_null() {
                        if IsIconic(embedded) != 0 {
                            ShowWindow(embedded, SW_RESTORE);
                        }
                        SetForegroundWindow(embedded);
                    } else if !starting {
                        starting = true;
                        let notify = player_notify.clone();
                        player::launch(move |n| notify(Event::Player(n)));
                    }
                }
                BROWSER => {
                    if !embedded.is_null() {
                        PostMessageW(embedded, WM_CLOSE, 0, 0);
                    }
                    preferred = 0;
                    s.source = 0;
                    let _ = tx.send(Cmd::Source(0));
                    ShellExecuteW(
                        h,
                        w!("open"),
                        w!("https://music.youtube.com/"),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    );
                }
                TRAY_ADD => {
                    tray_ok = tray(h, NIM_ADD);
                    if !tray_ok {
                        pass = false;
                        ShowWindow(h, SW_SHOWNOACTIVATE);
                    }
                }
                CLEAR => {
                    if clearing.is_none() {
                        let notify = clear_notify.clone();
                        clearing = Some(thread::spawn(move || {
                            let ok = net::cache().lock().unwrap().clear();
                            notify(Event::Cleared(ok));
                        }));
                    }
                    continue;
                }
                EARLY => s.offset = (s.offset + 250).min(10000),
                LATE => s.offset = (s.offset - 250).max(-10000),
                ZERO => s.offset = 0,
                WHEEL => {
                    let n = if (msg.lParam >> 16) as i16 > 0 { 1 } else { -1 };
                    if msg.lParam & 8 != 0 {
                        s.size = (s.size + n * 2).clamp(14, 60)
                    } else if !state.lines.rows.is_empty()
                        && (!state.lines.sync || !state.track.as_ref().is_some_and(|t| t.timed))
                        && msg.lParam & 4 == 0
                    {
                        state.manual = (state.manual - n as isize)
                            .clamp(0, state.lines.rows.len() as isize - 1)
                    } else {
                        s.opacity = (s.opacity + 5 * n).clamp(0, 100)
                    }
                }
                100..=120 => s.opacity = (a as i32 - 100) * 5,
                130..=132 => s.lines = a as i32 - 129,
                140..=144 => s.width = [420, 600, 800, 1000, 1280][a - 140],
                150..=152 => s.font = (a - 150) as u8,
                160..=163 => s.color = (a - 160) as u8,
                170..=172 => {
                    s.source = (a - 170) as u8;
                    state.load(None, &jobs, false);
                    let _ = tx.send(Cmd::Source(if s.source == 0 {
                        preferred
                    } else {
                        s.source
                    }));
                }
                216..=256 => s.size = a as i32 - 200,
                _ => continue,
            }
            place(h, &s, pass, move_it);
            force = true;
            if !matches!(
                a,
                PLAY | PREV | NEXT | TRAY_ADD | SHOW | HIDE | PASS | REFRESH | LAUNCH | RETRY
            ) {
                saver.schedule(h, &s);
            }
        } else {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        if matches!(drag,Some(Drag::Seek{generation,..}) if generation!=state.generation) {
            drag = None;
            ReleaseCapture();
        }
        KillTimer(h, 1);
        if IsWindowVisible(h) != 0 {
            let (mut f, mut delay) = state.frame(&s);
            if let Some(Drag::Seek {
                target, duration, ..
            }) = drag
            {
                f.progress = Some((target, duration, true));
                f.info = "放開跳轉".into();
                delay = None;
            }
            CAN_SEEK.with(|v| v.set(f.progress.is_some_and(|p| p.2)));
            if (force || f != last) && renderer.paint(h, &s, &f, GetDpiForWindow(h)).is_ok() {
                last = f
            }
            if let Some(ms) = delay {
                SetTimer(h, 1, ms, None);
            }
        }
    }
    saver.flush(h, &s);
    if let Some(task) = clearing {
        let _ = task.join();
    }
    net::finish();
    if !embedded.is_null() {
        SendMessageTimeoutW(embedded, WM_CLOSE, 0, 0, SMTO_ABORTIFHUNG, 1000, null_mut());
    }
    tray(h, NIM_DELETE);
    UnregisterHotKey(h, 1);
    DestroyWindow(h);
}
