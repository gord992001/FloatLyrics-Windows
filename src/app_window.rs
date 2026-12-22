use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Auto,
    Chrome,
    Edge,
    WebView,
}
impl Mode {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Chrome, Self::Edge, Self::WebView];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自動（優先 Chrome，其次 Edge）",
            Self::Chrome => "Chrome 獨立視窗",
            Self::Edge => "Edge 獨立視窗",
            Self::WebView => "內建 WebView2",
        }
    }
    fn browsers(self) -> &'static [Self] {
        match self {
            Self::Auto => &[Self::Chrome, Self::Edge],
            Self::Chrome => &[Self::Chrome],
            Self::Edge => &[Self::Edge],
            Self::WebView => &[],
        }
    }
    pub fn preferred_source(self) -> u8 {
        match self {
            Self::Chrome => 3,
            Self::Edge => 4,
            _ => 0,
        }
    }
}
pub fn matches_source(id: &str, source: u8) -> bool {
    let id = id.to_ascii_lowercase();
    match source {
        1 | 3 => id.contains("chrome"),
        2 | 4 => {
            id.contains("msedge")
                || id.contains("microsoftedge")
                || id.starts_with("microsoft.edge")
        }
        _ => false,
    }
}
#[cfg(windows)]
pub use win::launch;
#[cfg(windows)]
mod win {
    use super::Mode;
    use crate::bridge::HOME;
    use std::{
        ffi::OsString,
        os::windows::ffi::OsStringExt,
        path::{Path, PathBuf},
        process::Command,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::System::Registry::*;
    fn registered(root: HKEY, exe: &str, view: u32) -> Option<PathBuf> {
        let key: Vec<u16> = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe}")
            .encode_utf16()
            .chain([0])
            .collect();
        let mut buf = vec![0u16; 32768];
        let mut size = (buf.len() * 2) as u32;
        let result = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                null(),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | view,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if result != 0 {
            return None;
        }
        let end = buf.iter().position(|n| *n == 0)?;
        let mut word = &buf[..end];
        if word.len() > 1 && word.first() == Some(&34) && word.last() == Some(&34) {
            word = &word[1..word.len() - 1];
        }
        let path = PathBuf::from(OsString::from_wide(word));
        (path.is_absolute() && path.file_name()?.eq_ignore_ascii_case(exe) && path.is_file())
            .then_some(path)
    }
    fn find(browser: Mode) -> Option<PathBuf> {
        let (file, relative) = match browser {
            Mode::Chrome => ("chrome.exe", r"Google\Chrome\Application\chrome.exe"),
            Mode::Edge => ("msedge.exe", r"Microsoft\Edge\Application\msedge.exe"),
            _ => return None,
        };
        for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            for view in [RRF_SUBKEY_WOW6464KEY, RRF_SUBKEY_WOW6432KEY] {
                if let Some(path) = registered(root, file, view) {
                    return Some(path);
                }
            }
        }
        ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|root| PathBuf::from(root).join(relative))
            .find(|path| path.is_absolute() && path.is_file())
    }
    fn app_command(path: &Path, url: &str) -> Command {
        let mut cmd = Command::new(path);
        cmd.arg(format!("--app={url}"));
        cmd
    }
    pub fn launch(mode: Mode) -> Option<Mode> {
        for &browser in mode.browsers() {
            if let Some(path) = find(browser) {
                if app_command(&path, HOME).spawn().is_ok() {
                    return Some(browser);
                }
            }
        }
        None
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn no_profile_override() {
            let cmd = app_command(Path::new("chrome.exe"), HOME);
            assert_eq!(
                cmd.get_args().collect::<Vec<_>>(),
                ["--app=https://music.youtube.com/"]
            );
        }
        #[test]
        fn actual_app_windows_on_runner() {
            if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
                return;
            }
            use std::{
                fs, thread,
                time::{Duration, Instant},
            };
            use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
            struct Probe {
                title: String,
                found: bool,
            }
            unsafe extern "system" fn check(h: HWND, l: LPARAM) -> BOOL {
                let test = &mut *(l as *mut Probe);
                if IsWindowVisible(h) == 0 {
                    return 1;
                }
                let mut buf = [0u16; 512];
                let n = GetWindowTextW(h, buf.as_mut_ptr(), 512);
                if n > 0 && String::from_utf16_lossy(&buf[..n as usize]).contains(&test.title) {
                    test.found = true;
                    PostMessageW(h, WM_CLOSE, 0, 0);
                    return 0;
                }
                1
            }
            for &mode in Mode::Auto.browsers() {
                let exe = find(mode).expect("Browser missing on runner");
                let title = format!("FloatLyrics-WindowTest-{}-{mode:?}", std::process::id());
                let folder = std::env::temp_dir().join(&title);
                fs::create_dir_all(&folder).unwrap();
                let file = folder.join("window.html");
                fs::write(&file, format!("<title>{title}</title>")).unwrap();
                let url = format!(
                    "file:///{}",
                    file.display()
                        .to_string()
                        .replace('\\', "/")
                        .replace(' ', "%20")
                );
                let mut child = app_command(&exe, &url)
                    .arg(format!(
                        "--user-data-dir={}",
                        folder.join("profile").display()
                    ))
                    .args(["--no-first-run", "--no-default-browser-check"])
                    .spawn()
                    .unwrap();
                let mut probe = Probe {
                    title,
                    found: false,
                };
                let start = Instant::now();
                while !probe.found && start.elapsed() < Duration::from_secs(25) {
                    unsafe {
                        EnumWindows(Some(check), (&mut probe as *mut Probe) as isize);
                    }
                    thread::sleep(Duration::from_millis(200));
                }
                for _ in 0..20 {
                    if child.try_wait().unwrap().is_some() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                if child.try_wait().unwrap().is_none() {
                    let _ = child.kill();
                }
                let _ = child.wait();
                assert!(probe.found, "No app window for {mode:?}");
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mode_order() {
        assert_eq!(Mode::default().browsers(), [Mode::Chrome, Mode::Edge]);
        assert!(Mode::WebView.browsers().is_empty());
        assert_eq!(Mode::Edge.browsers(), [Mode::Edge]);
    }
    #[test]
    fn media_sources() {
        assert!(matches_source("MSEdge", 4));
        assert!(matches_source("MicrosoftEdge.Stable", 2));
        assert!(matches_source("Chrome.Default", 3));
        assert!(!matches_source("chrome", 4));
    }
    #[test]
    fn old_settings() {
        let mut s: crate::model::Settings =
            serde_json::from_str(r#"{"width":820,"open_start":true}"#).unwrap();
        assert_eq!(s.player_mode, Mode::Auto);
        assert_eq!(s.width, 820);
        for mode in Mode::ALL {
            s.player_mode = mode;
            let data = serde_json::to_string(&s).unwrap();
            assert_eq!(
                serde_json::from_str::<crate::model::Settings>(&data)
                    .unwrap()
                    .player_mode,
                mode
            )
        }
    }
}
