use serde::{Deserialize, Serialize};
use std::time::Instant;
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub seconds: i64,
}
#[derive(Default, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub track_name: String,
    pub artist_name: String,
    pub album_name: String,
    pub duration: f64,
    pub synced_lyrics: Option<String>,
    pub plain_lyrics: Option<String>,
    pub instrumental: bool,
}
#[derive(Clone, Default, Debug)]
pub struct Lines {
    pub rows: Vec<(i64, String)>,
    pub sync: bool,
}

fn stamp(tag: &str) -> Option<i64> {
    let (m, s) = tag.split_once(':')?;
    let (s, frac) = s.split_once(['.', ':']).unwrap_or((s, ""));
    if !frac.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ms = frac
        .bytes()
        .chain(std::iter::repeat(b'0'))
        .take(3)
        .fold(0, |n, c| n * 10 + (c - b'0') as i64);
    let m = m.parse::<u16>().ok()?;
    let s = s.parse::<u8>().ok()?;
    (s < 60).then_some(m as i64 * 60000 + s as i64 * 1000 + ms)
}
impl Lines {
    pub fn parse(lrc: &str) -> Self {
        let mut off = 0;
        let mut rows = vec![];
        for raw in lrc.trim_start_matches('\u{feff}').lines() {
            let mut line = raw.trim();
            let mut times = vec![];
            while let Some((tag, rest)) = line.strip_prefix('[').and_then(|s| s.split_once(']')) {
                if let Some(num) = tag.strip_prefix("offset:") {
                    off = num.trim().parse::<i32>().unwrap_or(0);
                    break;
                }
                if let Some(t) = stamp(tag) {
                    times.push(t)
                } else {
                    break;
                }
                line = rest.trim_start();
            }
            for t in times {
                rows.push((t, line.to_string()))
            }
        }
        rows.sort_by_key(|v| v.0);
        let mut merged: Vec<(i64, String)> = vec![];
        for (t, s) in rows {
            let t = t - off as i64;
            if let Some((_, prev)) = merged.last_mut().filter(|v| v.0 == t) {
                if !s.is_empty() && *prev != s {
                    if !prev.is_empty() {
                        prev.push_str("  /  ")
                    }
                    prev.push_str(&s)
                }
            } else {
                merged.push((t, s))
            }
        }
        Self {
            sync: merged.iter().any(|v| !v.1.is_empty()),
            rows: merged,
        }
    }
    pub fn from_record(r: &Record) -> Self {
        let lines = Self::parse(r.synced_lyrics.as_deref().unwrap_or(""));
        if lines.sync {
            return lines;
        }
        Self {
            rows: r
                .plain_lyrics
                .as_deref()
                .unwrap_or("")
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| (0, s.to_string()))
                .collect(),
            sync: false,
        }
    }
    pub fn at(&self, ms: i64) -> isize {
        self.rows.partition_point(|row| row.0 <= ms) as isize - 1
    }
    pub fn get(&self, i: isize) -> &str {
        self.rows.get(i as usize).map_or("", |x| x.1.as_str())
    }
}
#[derive(Clone, Debug)]
pub struct Clock {
    pub base: i64,
    pub sampled: Instant,
    pub rate: f64,
}
impl Clock {
    pub fn now(&self) -> i64 {
        self.base
            .saturating_add((self.sampled.elapsed().as_secs_f64() * 1000. * self.rate) as i64)
    }
    pub fn delay(&self, next: i64) -> Option<u32> {
        (self.rate > 0.).then(|| {
            ((next.saturating_sub(self.now())) as f64 / self.rate)
                .ceil()
                .clamp(10., 60000.) as u32
        })
    }
}
pub fn encode(s: &str) -> String {
    use std::fmt::Write;
    let mut v = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            v.push(b as char)
        } else {
            let _ = write!(v, "%{b:02X}");
        }
    }
    v
}
fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn choose(song: &Song, items: Vec<Record>) -> Option<Record> {
    let title = norm(&song.title);
    let artist = norm(&song.artist);
    items
        .into_iter()
        .filter_map(|r| {
            let a = norm(&r.artist_name);
            let t = norm(&r.track_name);
            if t != title
                || title.is_empty()
                || (!artist.is_empty()
                    && (a.is_empty() || (!a.contains(&artist) && !artist.contains(&a))))
            {
                return None;
            }
            let diff = if song.seconds > 0 && r.duration > 0. {
                (r.duration - song.seconds as f64).abs()
            } else {
                0.
            };
            if diff > 12. {
                return None;
            }
            let lines = Lines::from_record(&r);
            if !r.instrumental && lines.rows.is_empty() {
                return None;
            }
            let score = if a == artist { 30 } else { 0 }
                + if lines.sync { 20 } else { 0 }
                + if !song.album.is_empty() && norm(&song.album) == norm(&r.album_name) {
                    12
                } else {
                    0
                }
                - (diff * 2.).round() as i32;
            Some((score, r))
        })
        .max_by_key(|v| v.0)
        .map(|x| x.1)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamps() {
        let l = Lines::parse("\u{feff}[ar:X]\n[00:04.02][00:01.3]風\n[00:03.125]雨\n[offset:+100]");
        assert_eq!(l.at(1199), -1);
        assert_eq!(l.at(1200), 0);
        assert_eq!(l.get(l.at(3025)), "雨");
        assert_eq!(l.get(l.at(3920)), "風");
    }
    #[test]
    fn merge() {
        let l = Lines::parse("[00:01]甲\n[00:01.000]乙\n[00:04.00]\n[00:61]壞");
        assert_eq!(l.get(0), "甲  /  乙");
        assert_eq!(l.rows.len(), 2);
        assert_eq!(l.get(l.at(5000)), "");
    }
    #[test]
    fn fallback() {
        let l = Lines::from_record(&Record {
            synced_lyrics: Some("[ti:test]".into()),
            plain_lyrics: Some("甲\n\n乙".into()),
            ..Default::default()
        });
        assert!(!l.sync);
        assert_eq!(l.get(1), "乙")
    }
    #[test]
    fn url() {
        assert_eq!(encode("A&B +鳥"), "A%26B%20%2B%E9%B3%A5")
    }
    #[test]
    fn choose_version() {
        let s = Song {
            title: "風".into(),
            artist: "林".into(),
            seconds: 100,
            ..Default::default()
        };
        let r:Vec<Record>=serde_json::from_str(r#"[{"trackName":"風","artistName":"林","duration":100,"plainLyrics":"a"},{"trackName":"風","artistName":"林","duration":101,"syncedLyrics":"[00:00]b"},{"trackName":"風","artistName":"林","duration":145,"syncedLyrics":"[00:00]c"}]"#).unwrap();
        assert_eq!(choose(&s, r).unwrap().duration, 101.)
    }
    #[test]
    fn pause() {
        let c = Clock {
            base: 4567,
            sampled: Instant::now(),
            rate: 0.,
        };
        assert_eq!(c.now(), 4567);
        assert_eq!(c.delay(9000), None)
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires a local LRCLIB response fixture"]
fn response_fixture() {
    let data = std::fs::read(std::env::var("LRCLIB_FIXTURE").unwrap()).unwrap();
    let records: Vec<Record> = serde_json::from_slice(&data).unwrap();
    let song = Song {
        title: "Yellow".into(),
        artist: "Coldplay".into(),
        seconds: 266,
        ..Default::default()
    };
    let found = choose(&song, records).unwrap();
    let lines = Lines::from_record(&found);
    assert!(lines.sync && lines.rows.len() > 10);
    println!(
        "{} timestamp groups, duration {} s",
        lines.rows.len(),
        found.duration
    );
}
