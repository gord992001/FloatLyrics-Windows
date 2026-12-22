use crate::model::Settings;
pub const MIN_W: i32 = 380;
pub const MAX_W: i32 = 2400;
pub const MAX_H: i32 = 1200;
pub const MARGIN: i32 = 68;
pub const RAIL_Y: i32 = 57;
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const TOP: u8 = 4;
pub const BOTTOM: u8 = 8;
pub fn lyric_insets(s: &Settings) -> (i32, i32) {
    if s.clean {
        (8, 8)
    } else {
        (41, 71)
    }
}
pub fn chrome(s: &Settings) -> i32 {
    let (top, bottom) = lyric_insets(s);
    top + bottom
}
pub fn in_lyrics(s: &Settings, x: i32, y: i32) -> bool {
    let (w, h) = dimensions(s);
    let (top, bottom) = lyric_insets(s);
    edge(x, y, w, h) == 0 && (top..h - bottom).contains(&y)
}
#[derive(Clone, Copy)]
pub struct LyricPress {
    pub anchor: (i32, i32),
    pub origin: (i32, i32),
    pub threshold: (i32, i32),
    pub moved: bool,
}
impl LyricPress {
    pub fn position(&mut self, point: (i32, i32)) -> Option<(i32, i32)> {
        let dx = point.0 - self.anchor.0;
        let dy = point.1 - self.anchor.1;
        self.moved |= dx.abs() >= self.threshold.0 || dy.abs() >= self.threshold.1;
        self.moved
            .then_some((self.origin.0 + dx, self.origin.1 + dy))
    }
}
pub fn min_height(s: &Settings) -> i32 {
    chrome(s) + s.size * 3 / 2 + 6 + (s.lines - 1) * (s.size + 6)
}
pub fn dimensions(s: &Settings) -> (i32, i32) {
    let saved = if s.clean { s.clean_height } else { s.height };
    let auto = chrome(s) + s.size * 2 + 12 + (s.lines - 1) * (s.size + 6);
    (
        s.width.clamp(MIN_W, MAX_W),
        if saved == 0 {
            auto
        } else {
            saved.clamp(min_height(s), MAX_H)
        },
    )
}
pub fn edge(x: i32, y: i32, w: i32, h: i32) -> u8 {
    let corner = (x < 18 || w - x <= 18) && (y < 18 || h - y <= 18);
    let pad = if corner { 18 } else { 7 };
    let horizontal = if x < pad {
        LEFT
    } else if x >= w - pad {
        RIGHT
    } else {
        0
    };
    let vertical = if y < pad {
        TOP
    } else if y >= h - pad {
        BOTTOM
    } else {
        0
    };
    horizontal | vertical
}
pub fn rail(x: i32, y: i32, w: i32, h: i32) -> bool {
    (MARGIN - 8..=w - MARGIN + 8).contains(&x) && (y - (h - RAIL_Y)).abs() <= 11
}
pub fn seek_ms(x: i32, width: i32, duration: i64) -> i64 {
    let span = (width - 2 * MARGIN).max(1) as i64;
    let pixels = (x - MARGIN).clamp(0, span as i32) as i64;
    ((pixels * duration + span / 2) / span).min((duration - 1).max(0))
}
pub fn timestamp(ms: i64) -> String {
    let sec = ms.max(0) / 1000;
    if sec >= 3600 {
        format!("{}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60)
    } else {
        format!("{}:{:02}", sec / 60, sec % 60)
    }
}
#[derive(Clone, Copy)]
pub struct Resize {
    pub edge: u8,
    pub anchor: (i32, i32),
    pub pos: (i32, i32),
    pub size: (i32, i32),
    pub dpi: u32,
}
impl Resize {
    pub fn apply(self, s: &mut Settings, point: (i32, i32)) {
        let delta = |v: i32| (v as f64 * 96. / self.dpi as f64).round() as i32;
        let physical = |v: i32| (v as f64 * self.dpi as f64 / 96.).round() as i32;
        let (dx, dy) = (
            delta(point.0 - self.anchor.0),
            delta(point.1 - self.anchor.1),
        );
        let (w, h) = self.size;
        let (mut x, mut y) = self.pos;
        if self.edge & (LEFT | RIGHT) != 0 {
            s.width = (w + if self.edge & LEFT != 0 { -dx } else { dx }).clamp(MIN_W, MAX_W);
            if self.edge & LEFT != 0 {
                x += physical(w) - physical(s.width);
            }
        }
        if self.edge & (TOP | BOTTOM) != 0 {
            let height =
                (h + if self.edge & TOP != 0 { -dy } else { dy }).clamp(min_height(s), MAX_H);
            if s.clean {
                s.clean_height = height
            } else {
                s.height = height
            }
            if self.edge & TOP != 0 {
                y += physical(h) - physical(height);
            }
        }
        s.pos = Some((x, y))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lyrics_exclude_controls_and_edges() {
        for clean in [false, true] {
            let s = Settings {
                clean,
                ..Settings::default()
            };
            let (w, h) = dimensions(&s);
            assert!(in_lyrics(&s, w / 2, h / 2));
            assert!(!in_lyrics(&s, 2, h / 2));
            assert!(!in_lyrics(&s, w - 10, 10));
            assert!(!in_lyrics(&s, w / 2, h - 3));
            assert_eq!(in_lyrics(&s, 60, 22), clean);
            assert_eq!(in_lyrics(&s, w / 2, h - 24), clean);
            if !clean {
                for y in h - 71..h {
                    assert!(!in_lyrics(&s, w / 2, y));
                }
                assert!(in_lyrics(&s, w / 2, h - 72));
            }
        }
    }
    #[test]
    fn drag_is_not_a_click_even_after_returning() {
        let mut press = LyricPress {
            anchor: (-300, 60),
            origin: (-500, 10),
            threshold: (6, 4),
            moved: false,
        };
        assert_eq!(press.position((-295, 57)), None);
        assert_eq!(press.position((-300, 64)), Some((-500, 14)));
        assert_eq!(press.position((-300, 60)), Some((-500, 10)));
        assert!(press.moved);
    }
    #[test]
    fn edges() {
        for (x, y, bits) in [
            (4, 80, LEFT),
            (598, 80, RIGHT),
            (50, 3, TOP),
            (50, 199, BOTTOM),
            (12, 12, LEFT | TOP),
            (589, 11, RIGHT | TOP),
            (11, 192, LEFT | BOTTOM),
            (589, 192, RIGHT | BOTTOM),
            (250, 95, 0),
        ] {
            assert_eq!(edge(x, y, 600, 200), bits)
        }
    }
    #[test]
    fn resize_at_high_dpi() {
        let mut s = Settings::default();
        let r = Resize {
            edge: TOP | LEFT,
            anchor: (100, 100),
            pos: (100, 100),
            size: dimensions(&s),
            dpi: 144,
        };
        r.apply(&mut s, (40, 70));
        assert_eq!(s.width, 640);
        assert_eq!(s.height, r.size.1 + 20);
        assert_eq!(s.pos, Some((40, 70)));
        r.apply(&mut s, (3000, 3000));
        assert_eq!(s.width, MIN_W);
        assert_eq!(s.height, min_height(&s));
        assert_eq!(s.pos.unwrap().0 + 570, 1000)
    }
    #[test]
    fn clean_has_own_height() {
        let mut s = Settings {
            height: 310,
            ..Settings::default()
        };
        s.clean = true;
        assert!(dimensions(&s).1 < 310);
        s.clean = false;
        assert_eq!(dimensions(&s).1, 310);
    }
    #[test]
    fn progress() {
        assert_eq!(seek_ms(-100, 600, 120000), 0);
        assert_eq!(seek_ms(300, 600, 120000), 60000);
        assert_eq!(seek_ms(900, 600, 120000), 119999);
        assert!(rail(300, 143, 600, 200));
        assert!(!rail(300, 177, 600, 200));
        assert_eq!(timestamp(4_504_999), "1:15:04");
        assert_eq!(timestamp(61999), "1:01")
    }
}
