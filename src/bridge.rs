use crate::{
    lyrics::{Clock, Song},
    model::Track,
};
use serde::Deserialize;
use std::time::Instant;

pub const HOME: &str = "https://music.youtube.com/";
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    matches!(
        host,
        "music.youtube.com"
            | "www.youtube.com"
            | "youtube.com"
            | "accounts.google.com"
            | "accounts.youtube.com"
            | "consent.youtube.com"
            | "consent.google.com"
            | "myaccount.google.com"
            | "www.google.com"
            | "gds.google.com"
    )
}
#[derive(Deserialize)]
struct Snapshot {
    title: String,
    artist: String,
    album: String,
    position: f64,
    duration: f64,
    rate: f64,
    playing: bool,
    #[serde(default)]
    seekable: bool,
}
pub fn decode(origin: &str, json: &str) -> Option<Track> {
    if !origin.starts_with(HOME) || json.len() > 16384 {
        return None;
    }
    let data: Snapshot = serde_json::from_str(json).ok()?;
    let title = data.title.trim();
    if title.is_empty()
        || title.len() > 1000
        || data.artist.len() > 1000
        || data.album.len() > 1000
        || !(0.0..=86400.).contains(&data.position)
        || !(0.0..=86400.).contains(&data.duration)
        || !(0.0..=16.).contains(&data.rate)
    {
        return None;
    }
    Some(Track {
        song: Song {
            title: title.to_owned(),
            artist: data.artist.trim().trim_end_matches(" - Topic").to_owned(),
            album: data.album,
            seconds: data.duration.round() as i64,
        },
        clock: Clock {
            base: (data.position * 1000.) as i64,
            rate: if data.playing { data.rate } else { 0. },
            sampled: Instant::now(),
        },
        playing: data.playing,
        timed: true,
        duration_ms: (data.duration * 1000.).round() as i64,
        seekable: data.seekable && data.duration > 0.,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = r#"{"title":"晴空","artist":"A - Topic","album":"森","duration":224.8,"position":8.25,"rate":1,"playing":false}"#;
    #[test]
    fn origin_filter() {
        for url in [
            "https://music.youtube.com.other.test/",
            "https://music.youtube.com@other.test/",
            "http://music.youtube.com/",
            "file:///tmp",
        ] {
            assert!(!allowed(url));
            assert!(decode(url, SAMPLE).is_none())
        }
        assert!(allowed("https://accounts.google.com/signin"));
        assert!(decode("https://accounts.google.com/signin", SAMPLE).is_none())
    }
    #[test]
    fn paused_snapshot() {
        let t = decode(HOME, SAMPLE).unwrap();
        assert_eq!(t.clock.now(), 8250);
        assert_eq!(t.song.seconds, 225);
        assert_eq!(t.song.artist, "A");
    }
    #[test]
    fn rejects_bad_data() {
        assert!(decode(HOME, &SAMPLE.replace("8.25", "-1")).is_none());
        assert!(decode(HOME, "null").is_none())
    }
}
