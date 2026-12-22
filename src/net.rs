use crate::lyrics::*;
use std::{
    ffi::c_void,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    ptr::null,
    ptr::null_mut,
};
use windows_sys::{core::w, Win32::Networking::WinHttp::*};
struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Result<Self, &'static str> {
        if h.is_null() {
            Err("無法連線 LRCLIB")
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn request(path: &str) -> Result<Vec<Record>, &'static str> {
    unsafe {
        let agent = Handle::new(WinHttpOpen(
            w!("FloatLyrics/0.4.1 (https://github.com/gord992001/FloatLyrics-Windows)"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(agent.0, 4000, 5000, 5000, 8000);
        let host = Handle::new(WinHttpConnect(agent.0, w!("lrclib.net"), 443, 0))?;
        let url: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let req = Handle::new(WinHttpOpenRequest(
            host.0,
            w!("GET"),
            url.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err("歌詞連線失敗，請稍後重試");
        }
        let mut code = 0u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut code as *mut u32).cast(),
            &mut 4,
            null_mut(),
        ) == 0
            || code != 200
        {
            return Err(if code == 429 {
                "查詢次數已達上限，請稍後重試"
            } else {
                "LRCLIB 暫時無法使用"
            });
        }
        let mut data = vec![];
        let mut part = [0u8; 8192];
        loop {
            let mut n = 0;
            if WinHttpReadData(req.0, part.as_mut_ptr().cast(), 8192, &mut n) == 0 {
                return Err("下載中斷");
            }
            if n == 0 {
                break;
            }
            data.extend_from_slice(&part[..n as usize]);
            if data.len() > 2_097_152 {
                return Err("歌詞回應過大");
            }
        }
        serde_json::from_slice(&data).map_err(|_| "無法讀取歌詞")
    }
}
pub fn dir() -> PathBuf {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("FloatLyrics");
    let _ = fs::create_dir_all(&dir);
    dir
}
pub fn fetch(song: &Song, fresh: bool) -> Result<Lines, &'static str> {
    let mut hash = DefaultHasher::new();
    song.hash(&mut hash);
    let cache = dir().join("cache");
    let path = cache.join(format!("{:016x}.json", hash.finish()));
    if !fresh {
        if let Some((key, record)) = fs::read(&path)
            .ok()
            .and_then(|v| serde_json::from_slice::<(Song, Record)>(&v).ok())
        {
            if key == *song {
                return Ok(Lines::from_record(&record));
            }
        }
    }
    let mut query = format!("/api/search?track_name={}", encode(&song.title));
    if !song.artist.is_empty() {
        query.push_str("&artist_name=");
        query.push_str(&encode(&song.artist));
    }
    let record = choose(song, request(&query)?).ok_or("找不到相符歌詞")?;
    let lines = Lines::from_record(&record);
    if !lines.rows.is_empty() || record.instrumental {
        let _ = fs::create_dir_all(&cache);
        if let Ok(v) = serde_json::to_vec(&(song, record)) {
            let _ = fs::write(path, v);
        }
    }
    Ok(lines)
}
