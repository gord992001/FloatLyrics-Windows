#![cfg(windows)]
use std::{
    mem::zeroed,
    process::{Child, Command},
    ptr::null,
    thread::sleep,
    time::Duration,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

struct App(Child);
impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(mut ready: impl FnMut() -> bool) {
    for _ in 0..150 {
        if ready() {
            return;
        }
        sleep(Duration::from_millis(50));
    }
    panic!("FloatLyrics did not reach the expected window state");
}

unsafe fn rect(h: HWND) -> RECT {
    let mut bounds = zeroed();
    assert_ne!(GetWindowRect(h, &mut bounds), 0);
    bounds
}

unsafe fn double_click(h: HWND, x: i32, y: i32) {
    let point = (x | (y << 16)) as isize;
    for msg in [WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_LBUTTONUP] {
        assert_ne!(
            PostMessageW(h, msg, usize::from(msg != WM_LBUTTONUP), point),
            0
        );
    }
}

#[test]
fn double_click_lyrics_round_trip() {
    // Only exercise the system-wide single-instance overlay on an isolated runner.
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let tmp = std::env::temp_dir().join(format!("FloatLyrics-test-{}", std::process::id()));
        let mut app = App(Command::new(env!("CARGO_BIN_EXE_floatlyrics"))
            .env("LOCALAPPDATA", &tmp)
            .spawn()
            .unwrap());
        let mut h = std::ptr::null_mut();
        wait_for(|| {
            h = FindWindowW(w!("FloatLyricsOverlay"), null());
            let mut pid = 0;
            !h.is_null()
                && GetWindowThreadProcessId(h, &mut pid) != 0
                && pid == app.0.id()
                && IsWindowVisible(h) != 0
        });
        assert_ne!(GetClassLongW(h, GCL_STYLE) & CS_DBLCLKS, 0);
        let full = rect(h);
        let x = (full.right - full.left) / 2;
        let height = full.bottom - full.top;
        let y = height / 2;
        double_click(h, x, y);
        wait_for(|| rect(h).bottom < full.bottom);
        let small = rect(h);
        assert_eq!(
            (small.left, small.top, small.right),
            (full.left, full.top, full.right)
        );
        double_click(h, x, (small.bottom - small.top) / 2);
        wait_for(|| rect(h).bottom == full.bottom);
        let rail = height - (GetDpiForWindow(h) as i32 * 57 + 48) / 96;
        double_click(h, x, rail);
        sleep(Duration::from_millis(250));
        assert_eq!(rect(h).bottom, full.bottom);
        // Round-tripping to the original mode cancels the pending write.
        let file = tmp.join("FloatLyrics").join("settings.json");
        assert!(!file.exists());
        let wheel = |amount: i16| {
            assert_ne!(
                PostMessageW(h, WM_MOUSEWHEEL, ((amount as u16 as usize) << 16) | 4, 0),
                0
            )
        };
        wheel(120);
        sleep(Duration::from_millis(1100));
        wheel(120);
        sleep(Duration::from_millis(1100));
        assert!(!file.exists());
        let opacity = || {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(&file).unwrap()).unwrap()
                ["opacity"]
                .as_i64()
                .unwrap()
        };
        wait_for(|| file.is_file());
        assert_eq!(opacity(), 75);
        wheel(-120);
        assert_ne!(PostMessageW(h, WM_CLOSE, 0, 0), 0);
        wait_for(|| app.0.try_wait().unwrap().is_some());
        assert_eq!(opacity(), 70);
        drop(app);
        let _ = std::fs::remove_dir_all(tmp);
    }
}
