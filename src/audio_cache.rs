// Only contiguous, fully received files become replayable. No network identifiers in logs.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::*},
        Mutex,
    },
};
pub static ENABLED: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicUsize = AtomicUsize::new(0);
static LOCK: Mutex<()> = Mutex::new(());
fn root() -> Option<PathBuf> {
    crate::library::location()
        .map(|p| p.with_file_name("audio-cache"))
        .filter(|d| !d.is_symlink())
}
fn managed(p: &Path) -> bool {
    p.is_file()
        && !p.is_symlink()
        && p.extension().is_some_and(|x| x == "audio")
        && p.file_stem()
            .and_then(|x| x.to_str())
            .and_then(|s| s.strip_prefix("track-"))
            .is_some_and(crate::catalog::valid_id)
}
pub fn existing(id: &str) -> Option<PathBuf> {
    if !ENABLED.load(Acquire) || !crate::catalog::valid_id(id) {
        return None;
    }
    let p = root()?.join(format!("track-{id}.audio"));
    managed(&p).then_some(p)
}
fn prune(dir: &Path, limit: u64) -> u64 {
    let mut entries = vec![];
    let mut sum = 0;
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if !managed(&e.path()) {
            continue;
        }
        if let Ok(m) = e.metadata() {
            entries.push((m.modified().ok(), e.path(), m.len()));
            sum += m.len();
        }
    }
    entries.sort();
    for (_, p, n) in entries {
        if sum <= limit {
            break;
        }
        if fs::remove_file(p).is_ok() {
            sum -= n
        }
    }
    sum
}
pub fn usage(clear: bool) -> u64 {
    let _lock = LOCK.lock().unwrap();
    if clear {
        GENERATION.fetch_add(1, AcqRel);
    }
    root().map_or(0, |d| prune(&d, if clear { 0 } else { u64::MAX }))
}
pub struct Writer {
    file: Option<fs::File>,
    tmp: PathBuf,
    dest: PathBuf,
    n: u64,
    epoch: usize,
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.file.take();
        let _ = fs::remove_file(&self.tmp);
    }
}
impl Writer {
    pub fn start(id: &str) -> Option<Self> {
        if !ENABLED.load(Acquire) || !crate::catalog::valid_id(id) {
            return None;
        }
        Self::at(&root()?, id)
    }
    fn at(d: &Path, id: &str) -> Option<Self> {
        fs::create_dir_all(d).ok()?;
        let tmp = d.join(format!("{}.part", fastrand::u64(..)));
        Some(Self {
            file: Some(fs::File::create_new(&tmp).ok()?),
            tmp,
            dest: d.join(format!("track-{id}.audio")),
            n: 0,
            epoch: GENERATION.load(Acquire),
        })
    }
    pub fn push(&mut self, pos: u64, data: &[u8], len: u64) {
        if len > 64 << 20 || pos > self.n || self.n >= len {
            return;
        }
        let Some(bytes) = data.get((self.n - pos) as usize..) else {
            return;
        };
        let Some(f) = &mut self.file else { return };
        if f.write_all(bytes).is_err() {
            self.file.take();
            return;
        }
        self.n += bytes.len() as u64;
        if self.n == len {
            self.file.take();
            let _lock = LOCK.lock().unwrap();
            if self.epoch == GENERATION.load(Acquire)
                && !self.dest.exists()
                && fs::rename(&self.tmp, &self.dest).is_ok()
            {
                prune(self.dest.parent().unwrap(), 256 << 20);
            }
        }
    }
}
pub fn log(stage: &str, start: std::time::Instant, detail: &str) {
    if cfg!(test) {
        return;
    }
    let Some(p) = crate::library::location().map(|p| p.with_file_name("audio.log")) else {
        return;
    };
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    if p.is_symlink() {
        return;
    }
    let mut o = fs::OpenOptions::new();
    o.create(true).write(true);
    if p.metadata().is_ok_and(|m| m.len() > 65536) {
        o.truncate(true);
    } else {
        o.append(true);
    }
    if let Ok(mut f) = o.open(p) {
        let _ = writeln!(f, "{} {}ms {}", stage, start.elapsed().as_millis(), detail);
    }
}
#[test]
fn contiguous_only() {
    let d = std::env::temp_dir().join(format!("nx{}", fastrand::u64(..)));
    let mut w = Writer::at(&d, "abcdefghijk").unwrap();
    w.push(0, b"aa", 4);
    w.push(3, b"d", 4);
    assert!(!w.dest.exists());
    w.push(1, b"abc", 4);
    assert_eq!(fs::read(&w.dest).unwrap(), b"aabc");
    assert_eq!(prune(&d, 0), 0);
    drop(w);
    fs::remove_dir(d).unwrap()
}
