use crate::lyrics::*;
use crate::model::Track;
use std::{
    sync::mpsc::*,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    core::Result,
    Foundation::{EventRegistrationToken as Token, TypedEventHandler},
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::System::WinRT::*,
};
pub enum Cmd {
    Refresh,
    Next,
    Prev,
    Play,
    Source(u8),
    Seek(i64, Song),
}
struct Watch(Session, Option<Token>, Option<Token>, Option<Token>);
impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(t) = self.1 {
            let _ = self.0.RemoveMediaPropertiesChanged(t);
        }
        if let Some(t) = self.2 {
            let _ = self.0.RemoveTimelinePropertiesChanged(t);
        }
        if let Some(t) = self.3 {
            let _ = self.0.RemovePlaybackInfoChanged(t);
        }
    }
}
macro_rules! notify {
    ($tx:expr) => {{
        let tx = $tx.clone();
        TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Refresh);
            Ok(())
        })
    }};
}
fn pick(m: &Manager, source: u8) -> Option<Session> {
    let current = m.GetCurrentSession().ok();
    if source == 0 {
        return current;
    }
    let sessions = m.GetSessions().ok()?;
    let mut best = None;
    let mut high = -1;
    for i in 0..sessions.Size().ok()? {
        let Ok(s) = sessions.GetAt(i) else { continue };
        let id = s
            .SourceAppUserModelId()
            .unwrap_or_default()
            .to_string()
            .to_lowercase();
        if !crate::app_window::matches_source(&id, source) {
            continue;
        }
        let score = 2
            * (s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() == Some(Status::Playing))
                as i32
            + (current.as_ref() == Some(&s)) as i32;
        if score > high {
            best = Some(s);
            high = score
        }
    }
    if source >= 3 {
        if high < 2
            && current.as_ref().is_some_and(|s| {
                s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() == Some(Status::Playing)
            })
        {
            return current;
        }
        best.or(current)
    } else {
        best
    }
}
fn track(s: &Session) -> Result<Track> {
    let p = s.TryGetMediaPropertiesAsync()?.get()?;
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    let rate = if playing {
        info.PlaybackRate()
            .and_then(|r| r.Value())
            .ok()
            .filter(|v| *v > 0. && *v <= 16.)
            .unwrap_or(1.)
    } else {
        0.
    };
    let tl = s.GetTimelineProperties().ok();
    let duration = tl
        .as_ref()
        .and_then(|p| p.EndTime().ok())
        .map_or(0, |v| v.Duration / 10000);
    let pos = tl
        .as_ref()
        .and_then(|p| p.Position().ok())
        .map_or(0, |v| v.Duration / 10000);
    let stamp = tl
        .as_ref()
        .and_then(|p| p.LastUpdatedTime().ok())
        .map_or(0, |v| v.UniversalTime / 10000);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
        + 11644473600000;
    let age = now.saturating_sub(stamp);
    let base = pos
        .saturating_add(if (0..86_400_000).contains(&age) {
            (rate * age as f64) as i64
        } else {
            0
        })
        .max(0);
    let artist = p.Artist().unwrap_or_default().to_string();
    let song = Song {
        title: p
            .Title()?
            .to_string()
            .trim()
            .trim_end_matches(" - YouTube Music")
            .to_owned(),
        artist: artist.trim().trim_end_matches(" - Topic").to_string(),
        album: p.AlbumTitle().unwrap_or_default().to_string(),
        seconds: duration.clamp(0, 86_400_000) / 1000,
    };
    Ok(Track {
        song,
        playing,
        clock: Clock {
            base: if duration > 0 {
                base.min(duration)
            } else {
                base
            },
            sampled: Instant::now(),
            rate,
        },
        timed: duration > 0 || pos > 0,
        duration_ms: duration.clamp(0, 86_400_000),
        seekable: duration > 0
            && info
                .Controls()
                .and_then(|v| v.IsPlaybackPositionEnabled())
                .unwrap_or(false),
    })
}
pub fn listen(tx: Sender<Cmd>, rx: Receiver<Cmd>, mut source: u8, send: impl Fn(Option<Track>)) {
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        send(None);
        return;
    }
    let m = loop {
        match Manager::RequestAsync().and_then(|a| a.get()) {
            Ok(m) => break m,
            Err(_) => {
                send(None);
                std::thread::sleep(Duration::from_secs(8))
            }
        }
    };
    let _current = m.CurrentSessionChanged(&notify!(tx));
    let _sessions = m.SessionsChanged(&notify!(tx));
    let mut watched: Option<Watch> = None;
    loop {
        let s = pick(&m, source);
        if watched.as_ref().map(|w| &w.0) != s.as_ref() {
            watched = s.map(|s| {
                let a = s.MediaPropertiesChanged(&notify!(tx)).ok();
                let b = s.TimelinePropertiesChanged(&notify!(tx)).ok();
                let c = s.PlaybackInfoChanged(&notify!(tx)).ok();
                Watch(s, a, b, c)
            });
        }
        let current = watched
            .as_ref()
            .and_then(|w| track(&w.0).ok())
            .filter(|t| !t.song.title.is_empty());
        let secs = if current.as_ref().is_some_and(|t| t.playing) {
            8
        } else {
            30
        };
        send(current);
        let Ok(cmd) = rx.recv_timeout(Duration::from_secs(secs)) else {
            continue;
        };
        for c in std::iter::once(cmd).chain(rx.try_iter()) {
            if let Cmd::Source(n) = c {
                source = n;
                continue;
            }
            if let Some(w) = &watched {
                let _ = match c {
                    Cmd::Seek(ms, song) => {
                        if !track(&w.0).is_ok_and(|t| {
                            t.song == song && t.seekable && ms >= 0 && ms < t.duration_ms
                        }) {
                            continue;
                        }
                        w.0.TryChangePlaybackPositionAsync(ms * 10_000)
                    }
                    Cmd::Next => w.0.TrySkipNextAsync(),
                    Cmd::Prev => w.0.TrySkipPreviousAsync(),
                    Cmd::Play => w.0.TryTogglePlayPauseAsync(),
                    _ => continue,
                }
                .and_then(|op| op.get());
            }
        }
        std::thread::sleep(Duration::from_millis(70));
    }
}
