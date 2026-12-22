use crate::lyrics::{Lines, Record, Song};
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    time::SystemTime,
};

const LIMIT: u64 = 50_000_000;
const RECENT: usize = 100;
fn key(song: &Song) -> u64 {
    let mut hash = DefaultHasher::new();
    song.hash(&mut hash);
    hash.finish()
}

struct Entry {
    size: u64,
    used: SystemTime,
    touched: bool,
}

pub struct Cache {
    folder: PathBuf,
    disk: HashMap<u64, Entry>,
    bytes: u64,
    limit: u64,
    memory: VecDeque<(Song, Lines)>,
    pub epoch: u64,
}
impl Cache {
    pub fn open(folder: PathBuf) -> Self {
        let mut c = Self {
            folder,
            disk: HashMap::new(),
            bytes: 0,
            limit: LIMIT,
            memory: VecDeque::new(),
            epoch: 0,
        };
        c.scan();
        c.make_room(0, None);
        c
    }
    fn scan(&mut self) {
        self.disk.clear();
        self.bytes = 0;
        for f in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = f.file_name();
            let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            let Ok(k) = u64::from_str_radix(stem, 16) else {
                continue;
            };
            if stem != format!("{k:016x}") || !f.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            if let Ok(m) = f.metadata() {
                self.disk.insert(
                    k,
                    Entry {
                        size: m.len(),
                        used: m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                        touched: false,
                    },
                );
                self.bytes += m.len();
            }
        }
    }
    fn path(&self, k: u64) -> PathBuf {
        self.folder.join(format!("{k:016x}.json"))
    }
    pub fn usage(&self) -> String {
        let used = if self.bytes < 1_000_000 {
            format!("{:.1} KB", self.bytes as f64 / 1000.)
        } else {
            format!("{:.2} MB", self.bytes as f64 / 1e6)
        };
        format!(
            "磁碟 {used} / 50 MB　記憶體 {} / {RECENT} 首",
            self.memory.len()
        )
    }
    fn forget(&mut self, k: u64) {
        if let Some(e) = self.disk.remove(&k) {
            self.bytes -= e.size;
        }
    }
    fn remove(&mut self, k: u64) {
        match fs::remove_file(self.path(k)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => (),
            _ => self.forget(k),
        }
    }
    pub fn clear(&mut self) -> bool {
        self.epoch += 1;
        self.memory.clear();
        self.scan();
        for k in self.disk.keys().copied().collect::<Vec<_>>() {
            self.remove(k)
        }
        self.disk.is_empty()
    }
    fn make_room(&mut self, n: u64, replace: Option<u64>) -> bool {
        if n > self.limit {
            return false;
        }
        let old = replace
            .and_then(|k| self.disk.get(&k))
            .map_or(0, |e| e.size);
        let max = self.limit - n + old;
        if self.bytes > max {
            let mut candidates: Vec<_> = self
                .disk
                .iter()
                .filter(|(k, _)| Some(**k) != replace)
                .map(|(&k, e)| (e.used, k))
                .collect();
            candidates.sort_unstable();
            for (_, k) in candidates {
                self.remove(k);
                if self.bytes <= max {
                    break;
                }
            }
        }
        self.bytes <= max
    }
    fn remember(&mut self, song: &Song, lines: &Lines) {
        self.memory.retain(|(s, _)| s != song);
        self.memory.push_front((song.clone(), lines.clone()));
        self.memory.truncate(RECENT);
    }
    pub fn get(&mut self, song: &Song) -> Option<Lines> {
        let k = key(song);
        let lines = if let Some(i) = self.memory.iter().position(|(s, _)| s == song) {
            let item = self.memory.remove(i)?;
            self.memory.push_front(item);
            self.memory.front()?.1.clone()
        } else {
            self.disk.get(&k)?;
            let bytes = fs::read(self.path(k)).ok()?;
            let (saved, r) = serde_json::from_slice::<(Song, Record)>(&bytes).ok()?;
            if saved != *song {
                return None;
            }
            let lines = Lines::from_record(&r);
            self.remember(song, &lines);
            lines
        };
        if let Some(entry) = self.disk.get_mut(&k) {
            entry.used = SystemTime::now();
            entry.touched = true;
        }
        Some(lines)
    }
    // Coalesce repeated hits. Only update metadata once per reused file on exit.
    pub fn flush_times(&mut self) {
        for (k, e) in &mut self.disk {
            if e.touched {
                if let Ok(f) = File::options()
                    .write(true)
                    .open(self.folder.join(format!("{k:016x}.json")))
                {
                    let _ = f.set_modified(e.used);
                }
                e.touched = false;
            }
        }
    }
    pub fn put(&mut self, epoch: u64, song: &Song, r: &Record, lines: &Lines) {
        if epoch != self.epoch || (lines.rows.is_empty() && !r.instrumental) {
            return;
        }
        self.remember(song, lines);
        let Ok(bytes) = serde_json::to_vec(&(song, r)) else {
            return;
        };
        let k = key(song);
        let path = self.path(k);
        let size = bytes.len() as u64;
        if let Ok(m) = fs::symlink_metadata(&path) {
            if !m.is_file() {
                return;
            }
            if m.len() == size && fs::read(&path).is_ok_and(|old| old == bytes) {
                if let Some(e) = self.disk.get_mut(&k) {
                    e.used = SystemTime::now();
                    e.touched = true;
                }
                return;
            }
        }
        if !self.make_room(size, Some(k)) || fs::create_dir_all(&self.folder).is_err() {
            return;
        }
        let tmp = path.with_extension("part");
        if fs::write(&tmp, &bytes)
            .and_then(|_| fs::rename(&tmp, &path))
            .is_err()
        {
            let _ = fs::remove_file(tmp);
            return;
        }
        self.forget(k);
        self.bytes += size;
        self.disk.insert(
            k,
            Entry {
                size,
                used: SystemTime::now(),
                touched: false,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };
    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "fl-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn open(&self) -> Cache {
            Cache::open(self.0.clone())
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn song(i: usize) -> Song {
        Song {
            title: format!("{i:03}"),
            ..Song::default()
        }
    }
    fn add(c: &mut Cache, i: usize, text: &str) {
        let r = Record {
            plain_lyrics: Some(text.into()),
            ..Record::default()
        };
        c.put(c.epoch, &song(i), &r, &Lines::from_record(&r))
    }
    #[test]
    fn memory_lru_serves_without_files() {
        let d = TestDir::new();
        let mut c = d.open();
        c.limit = 0;
        for i in 0..100 {
            add(&mut c, i, "a")
        }
        assert_eq!(c.get(&song(0)).unwrap().get(0), "a");
        add(&mut c, 100, "b");
        assert_eq!(c.bytes, 0);
        assert!(c.get(&song(1)).is_none());
        assert!(c.get(&song(0)).is_some());
        assert!(c.usage().contains("100 / 100"));
    }
    #[test]
    fn disk_lru_preserves_recent_reads_across_launches() {
        let d = TestDir::new();
        let mut c = d.open();
        add(&mut c, 1, "a");
        add(&mut c, 2, "b");
        let limit = c.bytes;
        let old = SystemTime::now() - Duration::from_secs(600);
        let b = c.path(key(&song(2)));
        File::options()
            .write(true)
            .open(&b)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let mut c = d.open();
        assert_eq!(c.get(&song(2)).unwrap().get(0), "b");
        c.disk.get_mut(&key(&song(2))).unwrap().used = SystemTime::now() + Duration::from_secs(5);
        c.flush_times();
        let mut c = d.open();
        c.limit = limit;
        add(&mut c, 3, "c");
        assert_eq!(c.bytes, limit);
        assert!(!c.path(key(&song(1))).exists());
        assert!(b.exists());
        assert_eq!(d.open().bytes, limit);
    }
    #[test]
    fn startup_trims_legacy_cache_to_fifty_mb() {
        let d = TestDir::new();
        for i in 0..2 {
            File::create(d.0.join(format!("{i:016x}.json")))
                .unwrap()
                .set_len(25_000_001)
                .unwrap();
        }
        let c = d.open();
        assert_eq!(c.bytes, 25_000_001);
        assert_eq!(c.disk.len(), 1);
    }
    #[test]
    fn clear_preserves_unrelated_files_and_rejects_inflight_response() {
        let d = TestDir::new();
        let mut c = d.open();
        let other = d.0.join("other.json");
        fs::write(&other, "unrelated").unwrap();
        add(&mut c, 1, "a");
        let epoch = c.epoch;
        assert!(c.clear());
        let r = Record {
            instrumental: true,
            ..Record::default()
        };
        c.put(epoch, &song(2), &r, &Lines::default());
        assert_eq!(c.bytes, 0);
        assert!(c.memory.is_empty());
        assert!(other.exists());
        assert_eq!(d.open().bytes, 0);
    }
    #[test]
    fn refresh_replaces_one_entry_and_unchanged_payload_is_not_rewritten() {
        let d = TestDir::new();
        let mut c = d.open();
        add(&mut c, 1, "a");
        let file = c.path(key(&song(1)));
        let stamp = SystemTime::now() - Duration::from_secs(60);
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(stamp)
            .unwrap();
        let before = fs::metadata(&file).unwrap().modified().unwrap();
        add(&mut c, 1, "a");
        assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), before);
        add(&mut c, 1, "updated");
        assert_eq!(c.memory.len(), 1);
        assert_eq!(c.bytes, fs::metadata(file).unwrap().len());
        assert_eq!(d.open().get(&song(1)).unwrap().get(0), "updated");
    }
}
