use crate::{bridge, model::Track, net};
use std::{
    cell::RefCell,
    mem::zeroed,
    ptr::{null, null_mut},
    sync::mpsc::channel,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{E_POINTER, HWND as WinHandle, RECT as Bounds},
        System::Com::*,
    },
};
use windows_sys::{
    core::w,
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
};

pub enum Notice {
    Ready(usize),
    Music(Option<Track>),
    Closed,
    Failure,
    External,
    Overlay,
}
const BACK: usize = 1;
const NEXT: usize = 2;
const REFRESH: usize = 3;
const HOME: usize = 4;
const EXTERNAL: usize = 5;
const OVERLAY: usize = 6;
const TESTED: u32 = WM_APP + 120;
pub const CONTROL: u32 = WM_APP + 121;
thread_local! {static CONTROLLER:RefCell<Option<ICoreWebView2Controller>>=const{RefCell::new(None)};}
fn controller() -> Option<ICoreWebView2Controller> {
    CONTROLLER.with(|c| c.borrow().clone())
}
unsafe fn fit(h: HWND, c: &ICoreWebView2Controller) -> windows::core::Result<()> {
    let mut r: RECT = zeroed();
    GetClientRect(h, &mut r);
    let visible = IsIconic(h) == 0;
    if visible {
        c.SetBounds(Bounds {
            left: 0,
            top: 0,
            right: r.right.max(1),
            bottom: r.bottom.max(1),
        })?;
    }
    c.SetIsVisible(visible)
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_SIZE => {
            if let Some(c) = controller() {
                let _ = fit(h, &c);
            }
            0
        }
        WM_MOVE => {
            if let Some(c) = controller() {
                let _ = c.NotifyParentWindowPositionChanged();
            }
            0
        }
        WM_SETFOCUS => {
            if let Some(c) = controller() {
                let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
            0
        }
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            0
        }
        WM_COMMAND => {
            PostMessageW(h, CONTROL, w & 0xffff, 0);
            0
        }
        WM_CLOSE => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
unsafe fn create_window() -> HWND {
    let mut wc: WNDCLASSW = zeroed();
    wc.hInstance = GetModuleHandleW(null());
    wc.lpfnWndProc = Some(proc);
    wc.lpszClassName = w!("FloatLyricsPlayer");
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hbrBackground = windows_sys::Win32::Graphics::Gdi::GetStockObject(
        windows_sys::Win32::Graphics::Gdi::BLACK_BRUSH,
    );
    RegisterClassW(&wc);
    let m = CreateMenu();
    for (id, label) in [
        (BACK, w!("上一頁")),
        (NEXT, w!("下一頁")),
        (REFRESH, w!("重新整理")),
        (HOME, w!("音樂首頁")),
        (OVERLAY, w!("顯示歌詞")),
        (EXTERNAL, w!("改用 Chrome / Edge")),
    ] {
        AppendMenuW(m, MF_STRING, id, label);
    }
    let width = (GetSystemMetrics(SM_CXSCREEN) * 4 / 5).min(1440);
    let height = (GetSystemMetrics(SM_CYSCREEN) * 4 / 5).min(940);
    CreateWindowExW(
        0,
        wc.lpszClassName,
        w!("FloatLyrics  ·  正在啟動 YouTube Music…"),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        width,
        height,
        null_mut(),
        m,
        wc.hInstance,
        null(),
    )
}
unsafe fn init(h: HWND, smoke: bool) -> Result<ICoreWebView2Controller> {
    let folder = net::dir().join(if smoke {
        "TestWebView"
    } else {
        "PlayerProfile"
    });
    let folder = HSTRING::from(folder.as_os_str());
    let (tx, rx) = channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, None, &handler)
                .map_err(Into::into)
        }),
        Box::new(move |result, env| {
            result?;
            let _ = tx.send(env);
            Ok(())
        }),
    )?;
    let env = rx.recv().ok().flatten().ok_or(Error::from(E_POINTER))?;
    let (tx, rx) = channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            env.CreateCoreWebView2Controller(WinHandle(h), &handler)
                .map_err(Into::into)
        }),
        Box::new(move |result, c| {
            result?;
            let _ = tx.send(c);
            Ok(())
        }),
    )?;
    let c = rx.recv().ok().flatten().ok_or(Error::from(E_POINTER))?;
    fit(h, &c)?;
    Ok(c)
}
unsafe fn script(view: &ICoreWebView2, js: &str) -> windows::core::Result<()> {
    view.ExecuteScript(
        &HSTRING::from(js),
        &ExecuteScriptCompletedHandler::create(Box::new(|ok, _| ok)),
    )
}
unsafe fn source(view: &ICoreWebView2) -> windows::core::Result<String> {
    let mut p = PWSTR::null();
    view.Source(&mut p)?;
    Ok(CoTaskMemPWSTR::from(p).to_string())
}
unsafe fn attach(
    h: HWND,
    view: &ICoreWebView2,
    send: impl Fn(Notice) + Clone + 'static,
    smoke: bool,
) -> Result<()> {
    let mut tok = Default::default();
    let notify = send.clone();
    view.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut p = PWSTR::null();
                a.Uri(&mut p)?;
                let url = CoTaskMemPWSTR::from(p).to_string();
                if !bridge::allowed(&url) && !smoke {
                    a.SetCancel(true)?;
                    SetWindowTextW(h, w!("這個轉址未受支援，請選「改用 Chrome / Edge」"));
                    return Ok(());
                }
                let host = url.split('/').nth(2).unwrap_or("FloatLyrics");
                let text = HSTRING::from(format!("FloatLyrics  ·  {host}"));
                SetWindowTextW(h, text.as_ptr());
                notify(Notice::Music(None));
            }
            Ok(())
        })),
        &mut tok,
    )?;
    view.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
            if let Some(v) = sender {
                if !args.is_some_and(|a| {
                    let mut ok = Default::default();
                    a.IsSuccess(&mut ok).is_ok() && ok.as_bool()
                }) {
                    SetWindowTextW(h, w!("載入失敗，請重新整理或改用 Chrome / Edge"));
                    return Ok(());
                }
                let url = source(&v)?;
                if url.starts_with(bridge::HOME) {
                    script(&v, include_str!("player.js"))?;
                } else if smoke && url == "about:blank" {
                    script(&v, include_str!("seek-test.js"))?;
                    script(
                        &v,
                        &include_str!("player.js").replace("https://music.youtube.com", "null"),
                    )?;
                }
            }
            Ok(())
        })),
        &mut tok,
    )?;
    view.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut p = PWSTR::null();
                a.Source(&mut p)?;
                let url = CoTaskMemPWSTR::from(p).to_string();
                let test = smoke && url == "about:blank";
                if !test && !url.starts_with(bridge::HOME) {
                    return Ok(());
                }
                let mut p = PWSTR::null();
                a.WebMessageAsJson(&mut p)?;
                let json = CoTaskMemPWSTR::from(p).to_string();
                let track = bridge::decode(if test { bridge::HOME } else { &url }, &json);
                if test
                    && track
                        .as_ref()
                        .is_some_and(|t| t.song.title == "視窗測試" && !t.playing)
                {
                    if let Some(t) = track
                        .as_ref()
                        .filter(|t| t.duration_ms == 4000 && t.seekable)
                    {
                        match t.clock.base {
                            0 => {
                                PostMessageW(h, CONTROL, 13, 2000);
                            }
                            1999..=2001 => {
                                PostMessageW(h, TESTED, 0, 0);
                            }
                            _ => {}
                        }
                    }
                }
                if track.is_some() || json == "null" {
                    send(Notice::Music(track));
                }
            }
            Ok(())
        })),
        &mut tok,
    )?;
    view.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut p = PWSTR::null();
                a.Uri(&mut p)?;
                let url = CoTaskMemPWSTR::from(p).to_string();
                let mut user = Default::default();
                let gesture = a.IsUserInitiated(&mut user).is_ok() && user.as_bool();
                if bridge::popup_allowed(&url, gesture) {
                    a.SetHandled(false)?;
                } else {
                    a.SetHandled(true)?;
                    SetWindowTextW(h, w!("此彈出視窗未受支援，請選「改用 Chrome / Edge」"));
                }
            }
            Ok(())
        })),
        &mut tok,
    )?;
    if smoke {
        view.NavigateToString(windows::core::w!("<!doctype html><meta charset=utf-8><video></video><ytmusic-player-bar><span class=title>視窗測試</span></ytmusic-player-bar>"))?;
    } else {
        view.Navigate(windows::core::w!("https://music.youtube.com/"))?;
    }
    Ok(())
}
unsafe fn run(send: impl Fn(Notice) + Clone + 'static, smoke: bool) -> Result<()> {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let h = create_window();
    if h.is_null() {
        return Err(Error::from(E_POINTER));
    }
    ShowWindow(h, SW_SHOW);
    let c = init(h, smoke)?;
    CONTROLLER.with(|slot| *slot.borrow_mut() = Some(c.clone()));
    let view = c.CoreWebView2()?;
    attach(h, &view, send.clone(), smoke)?;
    send(Notice::Ready(h as usize));
    let mut msg: MSG = zeroed();
    let mut tested = false;
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.hwnd == h && msg.message == TESTED && smoke {
            tested = true;
            break;
        }
        if msg.hwnd == h && msg.message == CONTROL {
            let _ = match msg.wParam {
                BACK => view.GoBack(),
                NEXT => view.GoForward(),
                REFRESH => view.Reload(),
                HOME => view.Navigate(windows::core::w!("https://music.youtube.com/")),
                EXTERNAL => {
                    send(Notice::External);
                    break;
                }
                OVERLAY => {
                    send(Notice::Overlay);
                    continue;
                }
                13 if source(&view).is_ok_and(|s| {
                    s.starts_with(bridge::HOME) || (smoke && s == "about:blank")
                }) =>
                {
                    let ms = msg.lParam.clamp(0, 86_400_000);
                    let code = include_str!("seek.js").replace("TARGET_MS", &ms.to_string());
                    let code = if smoke {
                        code.replace("https://music.youtube.com", "null")
                    } else {
                        code
                    };
                    script(&view, &code)
                }
                10..=12 if source(&view).is_ok_and(|s| s.starts_with(bridge::HOME)) => {
                    let action=match msg.wParam{10=>"const v=document.querySelector('video,audio');if(v){if(v.paused)v.play();else v.pause();}",11=>"document.querySelector('ytmusic-player-bar .previous-button')?.click()",_=>"document.querySelector('ytmusic-player-bar .next-button')?.click()"};
                    script(
                        &view,
                        &format!("if(location.origin==='https://music.youtube.com'){{{action}}}"),
                    )
                }
                _ => continue,
            };
        } else {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    CONTROLLER.with(|slot| slot.borrow_mut().take());
    let _ = c.Close();
    DestroyWindow(h);
    if smoke && !tested {
        return Err(Error::TaskCanceled);
    }
    Ok(())
}
pub fn launch(send: impl Fn(Notice) + Clone + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let r = run(send.clone(), false);
        if r.is_err() {
            send(Notice::Failure)
        }
        send(Notice::Closed);
    });
}
pub unsafe fn test() {
    if let Err(e) = run(|_| {}, true) {
        let _ = std::fs::write("webview-error.txt", format!("{e:?}"));
        eprintln!("{e:?}");
        std::process::exit(8)
    }
}
