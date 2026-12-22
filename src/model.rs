use crate::lyrics::*;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub open_start: bool,
    pub player_mode: crate::app_window::Mode,
    pub width: i32,
    pub height: i32,
    pub clean_height: i32,
    pub size: i32,
    pub lines: i32,
    pub clean: bool,
    pub opacity: i32,
    pub color: u8,
    pub font: u8,
    pub shadow: bool,
    pub pin: bool,
    pub bold: bool,
    pub pos: Option<(i32, i32)>,
    pub source: u8,
    pub offset: i64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            open_start: false,
            player_mode: crate::app_window::Mode::Auto,
            width: 600,
            height: 0,
            clean_height: 0,
            size: 24,
            lines: 3,
            clean: false,
            opacity: 65,
            color: 0,
            font: 0,
            shadow: true,
            pin: false,
            bold: true,
            pos: None,
            source: 0,
            offset: 0,
        }
    }
}
#[derive(Clone)]
pub struct Track {
    pub song: Song,
    pub clock: Clock,
    pub playing: bool,
    pub timed: bool,
    pub duration_ms: i64,
    pub seekable: bool,
}
#[derive(Default, PartialEq)]
pub struct Frame {
    pub progress: Option<(i64, i64, bool)>,
    pub title: String,
    pub rows: [String; 3],
    pub info: String,
    pub playing: bool,
}
#[derive(Default)]
pub struct State {
    pub track: Option<Track>,
    pub lines: Lines,
    pub status: &'static str,
    pub manual: isize,
    pub generation: u64,
}
impl State {
    pub fn load(&mut self, t: Option<Track>, jobs: &Sender<(u64, Song, bool)>, fresh: bool) {
        let changed = fresh || t.as_ref().map(|t| &t.song) != self.track.as_ref().map(|t| &t.song);
        self.track = t;
        if changed {
            self.lines = Lines::default();
            self.manual = 0;
            self.generation += 1;
            if let Some(t) = &self.track {
                self.status = "正在查詢歌詞…";
                let _ = jobs.send((self.generation, t.song.clone(), fresh));
            }
        }
    }
    pub fn frame(&self, s: &Settings) -> (Frame, Option<u32>) {
        let Some(t) = &self.track else {
            return (
                Frame {
                    progress: None,
                    title: "FloatLyrics".into(),
                    rows: [
                        "".into(),
                        "等待 YouTube Music 播放".into(),
                        "點左上角「播放器」開始聽歌".into(),
                    ],
                    info: "尚未連線".into(),
                    playing: false,
                },
                None,
            );
        };
        let mut f = Frame {
            title: if t.song.artist.is_empty() {
                t.song.title.clone()
            } else {
                format!("{}  ·  {}", t.song.title, t.song.artist)
            },
            playing: t.playing,
            ..Default::default()
        };
        let mut timer = None;
        if !s.clean && t.duration_ms > 0 {
            let ms = t.clock.now().clamp(0, t.duration_ms);
            let elapsed = if ms == t.duration_ms {
                ms
            } else {
                ms / 1000 * 1000
            };
            f.progress = Some((elapsed, t.duration_ms, t.seekable));
            if ms < t.duration_ms && t.playing {
                timer = t.clock.delay((elapsed + 1000).min(t.duration_ms));
            }
        }
        if self.lines.rows.is_empty() {
            f.rows[1] = self.status.into();
            f.info = if t.playing { "播放中" } else { "已暫停" }.into();
            return (f, timer);
        }
        let sync = self.lines.sync && t.timed;
        let index = if sync {
            self.lines.at(t.clock.now() + s.offset)
        } else {
            self.manual
        };
        if sync {
            if let Some((stamp, _)) = self.lines.rows.get((index + 1) as usize) {
                if let Some(time) = t.clock.delay(*stamp - s.offset) {
                    timer = Some(timer.map_or(time, |p| p.min(time)))
                }
            }
            f.info = if !t.playing {
                "已暫停".into()
            } else if s.offset == 0 {
                "同步歌詞".into()
            } else {
                format!("{:+.2} 秒", s.offset as f64 / 1000.)
            };
        } else {
            f.info = format!("滾輪換行  {} / {}", index + 1, self.lines.rows.len());
        }
        f.rows = [
            self.lines.get(index - 1).into(),
            self.lines.get(index).into(),
            self.lines.get(index + 1).into(),
        ];
        if f.rows[1].is_empty() {
            f.rows[1] = "♪".into()
        }
        (f, timer)
    }
}

impl State {
    pub fn accept(&mut self, id: u64, result: Result<Lines, &'static str>) {
        if id != self.generation {
            return;
        }
        match result {
            Ok(lines) => {
                self.status = if lines.rows.is_empty() {
                    "純音樂"
                } else {
                    ""
                };
                self.lines = lines;
            }
            Err(e) => self.status = e,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc::channel, time::Instant};
    fn track(title: &str, ms: i64) -> Track {
        Track {
            song: Song {
                title: title.into(),
                ..Default::default()
            },
            timed: true,
            duration_ms: 0,
            seekable: false,
            playing: false,
            clock: Clock {
                base: ms,
                sampled: Instant::now(),
                rate: 0.,
            },
        }
    }
    #[test]
    fn late_result_is_discarded() {
        let mut s = State::default();
        let (tx, rx) = channel();
        s.load(Some(track("a", 0)), &tx, false);
        s.load(Some(track("b", 0)), &tx, false);
        let first = rx.recv().unwrap().0;
        let second = rx.recv().unwrap().0;
        s.accept(second, Ok(Lines::parse("[00:00]b")));
        s.accept(first, Ok(Lines::parse("[00:00]a")));
        assert_eq!(s.frame(&Settings::default()).0.rows[1], "b");
    }
    #[test]
    fn seeking_uses_existing_lyrics() {
        let mut s = State::default();
        let (tx, rx) = channel();
        s.load(Some(track("a", 5100)), &tx, false);
        s.accept(rx.recv().unwrap().0, Ok(Lines::parse("[00:00]a\n[00:05]b")));
        assert_eq!(s.frame(&Settings::default()).0.rows[1], "b");
        let late = Settings {
            offset: -250,
            ..Default::default()
        };
        assert_eq!(s.frame(&late).0.rows[1], "a");
        s.load(Some(track("a", 1500)), &tx, false);
        assert!(rx.try_recv().is_err());
        assert_eq!(s.frame(&Settings::default()).0.rows, ["", "a", "b"]);
    }
    #[test]
    fn settings_compatibility() {
        let s: Settings = serde_json::from_str(r#"{"pin":true}"#).unwrap();
        assert!(s.pin);
        assert_eq!(s.opacity, 65);
    }
    #[test]
    fn progress_without_lyrics_and_with_offset() {
        let mut s = State::default();
        let mut t = track("A", 12345);
        t.duration_ms = 200000;
        t.seekable = true;
        t.clock.rate = 1.;
        t.playing = true;
        let (tx, _) = channel();
        s.load(Some(t), &tx, false);
        let mut cfg = Settings {
            offset: 5000,
            ..Default::default()
        };
        let (f, delay) = s.frame(&cfg);
        assert_eq!(f.progress, Some((12000, 200000, true)));
        assert!(delay.unwrap() <= 1000);
        s.accept(s.generation, Ok(Lines::parse("[00:00]a\n[00:17.50]b")));
        assert!(s.frame(&cfg).1.unwrap() <= 170);
        cfg.clean = true;
        assert!(s.frame(&cfg).0.progress.is_none());
        let t = s.track.as_mut().unwrap();
        t.clock.rate = 0.;
        t.playing = false;
        cfg.clean = false;
        assert!(s.frame(&cfg).1.is_none());
    }
    #[test]
    fn without_timeline() {
        let mut s = State::default();
        let (tx, _) = channel();
        let mut t = track("a", 5300);
        t.timed = false;
        s.load(Some(t), &tx, false);
        s.accept(s.generation, Ok(Lines::parse("[00:00]a\n[00:05]b")));
        assert_eq!(s.frame(&Settings::default()).0.rows[1], "a");
        s.manual = 1;
        assert_eq!(s.frame(&Settings::default()).0.rows[1], "b");
    }
}
