// Resolve the selected ID with the adapted HikibiBox worker. Neither the UI nor the audio
// callback performs HTTP, runs the resolver, or waits for a network read.
use crate::catalog;
mod direct;
use rodio::{Decoder, Source};
use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
pub(crate) const UNAVAILABLE: &str = "No se pudo iniciar esta pista.";
pub(crate) const OFFLINE: &str = "Se agotaron los reintentos de conexión. Revisa tu red.";
pub(crate) const LOGIN: &str = "Esta fuente requiere autorización (401).";
pub(crate) const RATE: &str = "Demasiadas solicitudes (429). Espera antes de reintentar.";
pub(crate) const RESTRICTED: &str = "La pista requiere acceso del proveedor.";
pub(crate) const DENIED: &str = "Acceso denegado al audio (403).";
pub(crate) const FORMAT: &str = "No se encontró audio compatible para esta versión.";
pub(crate) const MISSING: &str = "No se pudo preparar el motor de Nextbox. Comprueba el espacio disponible y vuelve a abrir la app.";
type Result<T> = std::result::Result<T, &'static str>;
const NO_RANGES: &str = "El servidor no admite lectura por bloques.";
const START_ATTEMPTS: usize = 3;
type Cancel = Arc<AtomicBool>;
// One optional compressed prefix. Never decode speculatively or persist signed links.
const PREFIX_LIMIT: u64 = 64 * 1024;
type Prefix = Arc<std::sync::OnceLock<(u64, Vec<u8>)>>;
fn preload_prefix(link: &MediaLink, agent: &ureq::Agent, stop: &AtomicBool) -> Option<(u64, Vec<u8>)> {
    if stop.load(Ordering::Acquire) || !link.current() { return None; }
    let response = link.get(agent).timeout(Duration::from_secs(4))
        .set("Range", "bytes=0-65535").call().ok()?;
    let fixture = cfg!(test) && link.url.starts_with("http://127.0.0.1:") && response.get_url() == link.url;
    if response.status()!=206 || (!fixture && !permitted(response.get_url())) { return None; }
    let (lo, hi, total) = range(response.header("Content-Range")?)?;
    if lo!=0 || hi>=PREFIX_LIMIT || total>8_000_000_000 ||
        link.exact_bytes.is_some_and(|n| n!=total) { return None; }
    let mut data = vec![0; hi as usize + 1];
    let mut reader = response.into_reader();
    for buf in data.chunks_mut(4096) {
        if stop.load(Ordering::Acquire) { return None; }
        reader.read_exact(buf).ok()?;
    }
    Some((total,data))
}
static QUALITY:std::sync::atomic::AtomicU8=std::sync::atomic::AtomicU8::new(1);
pub fn set_quality(q:u8){
    QUALITY.store(q.min(2),Ordering::Release);
}
fn quality()->u8{QUALITY.load(Ordering::Acquire)}
fn hint_key(id:&str, q:u8)->String{format!("{id}:{q}")}
pub struct Warm {
    quality:u8,
    key: String,
    eco: bool,
    since: Instant,
    promote: Cancel,
    stop: Cancel,
    rx: Receiver<Result<Vec<MediaLink>>>,
}
impl Drop for Warm {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
fn checked_hint(result: Result<Vec<MediaLink>>) -> Result<Option<Vec<MediaLink>>> {
    match result {
        Ok(links) => Ok(Some(links)),
        Err(e @ (RATE | LOGIN | RESTRICTED)) => Err(e),
        Err(_) => Ok(None),
    }
}
impl Warm {
    fn finish(&self, stop: &Cancel) -> Result<Option<Vec<MediaLink>>> {
        self.promote.store(true, Ordering::Release);
        let t = Instant::now();
        while !stop.load(Ordering::Relaxed) && t.elapsed() < Duration::from_millis(1400) {
            match self.rx.recv_timeout(Duration::from_millis(30)) {
                Ok(r) => return checked_hint(r),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {}
            }
        }
        Ok(None)
    }
    pub fn matches(&self, id: &str, eco: bool) -> bool {
        self.key == id && self.quality==quality() && self.eco == eco && self.since.elapsed() < Duration::from_secs(480)
    }
    pub fn new(key: String, eco: bool, fast: bool) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let (tx, rx) = mpsc::channel();
        let id = key.clone();
        let promote = Cancel::default();
        let urgent = promote.clone();
        let profile=quality();
        thread::spawn(move || {
            let links = HINTS.lock().ok().and_then(|h| h.lookup(&hint_key(&id,profile)));
            let result = match links {
                Some(v) => Ok(v),
                None => resolve_inner(&id, if eco { "warm_eco" } else { "warm" }, &cancel, Some(&urgent)),
            };
            let mut links = match result {
                Ok(v) if fast && !urgent.load(Ordering::Acquire) => v,
                other => { let _ = tx.send(other); return; }
            };
            let Some(first) = links.first_mut() else { let _ = tx.send(Err(UNAVAILABLE)); return; };
            let link = first.clone();
            let slot = Prefix::default();
            first.prefix = Some(slot.clone());
            // Publish the URL immediately. Skipping ahead never waits on a slow prefetch.
            if tx.send(Ok(links)).is_err() { return; }
            // Let the current song settle and skip short-lived queue selections.
            for _ in 0..12 {
                if cancel.load(Ordering::Acquire) || urgent.load(Ordering::Acquire) { return; }
                thread::sleep(Duration::from_millis(100));
            }
            static BUSY: AtomicBool = AtomicBool::new(false);
            if BUSY.swap(true, Ordering::AcqRel) { return; }
            let start = Instant::now();
            let bytes = catalog::media_agent().ok().and_then(|a| preload_prefix(&link,&a,&cancel));
            BUSY.store(false,Ordering::Release);
            if let Some(data) = bytes {
                if !cancel.load(Ordering::Acquire) {
                    let _ = slot.set(data);
                    crate::audio_cache::log("precarga",start,"ok");
                }
            }
        });
        Self {
            key,
            quality:profile,
            eco,
            since: Instant::now(),
            promote,
            rx,
            stop,
        }
    }
}
pub struct Pending {
    expires: Instant,
    delivered: AtomicBool,
    stop: Cancel,
    rx: Receiver<Result<Playback>>,
}
impl Pending {
    pub fn start(id: String, eco: bool, warm: Option<Warm>) -> Self {
        Self::scheduled(id, eco, warm, Duration::ZERO, None)
    }
    pub(crate) fn scheduled(id: String, eco: bool, warm: Option<Warm>, delay: Duration, deadline: Option<Instant>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let work = stop.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let now = Instant::now();
            while now.elapsed() < delay {
                if work.load(Ordering::Acquire) { return; }
                thread::sleep(delay.saturating_sub(now.elapsed()).min(Duration::from_millis(20)));
            }
            if work.load(Ordering::Acquire) { return; }
            let result = prepare(&id, eco, work, warm, deadline);
            let _ = tx.send(result);
        });
        Self { rx, stop, delivered: AtomicBool::new(false),
            expires: deadline.unwrap_or_else(|| Instant::now() + Duration::from_secs(24)) }
    }
    pub fn poll(&self) -> Option<Result<Playback>> {
        match self.rx.try_recv() {
            Ok(v) => {
                self.delivered.store(v.is_ok(), Ordering::Release);
                Some(v)
            }
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(OFFLINE)),
            Err(_) if Instant::now() >= self.expires => {
                self.stop.store(true, Ordering::Release);
                Some(Err(OFFLINE))
            }
            Err(_) => None,
        }
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        // After poll hands a source to the sink, Playback owns cancellation.
        if !self.delivered.load(Ordering::Acquire) {
            self.stop.store(true, Ordering::Release);
        }
    }
}

pub fn permitted(link: &str) -> bool {
    url::Url::parse(link).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && u.host_str()
                .is_some_and(|s| s.ends_with(".googlevideo.com"))
    })
}
// Per-format public request headers stay in memory alongside the expiring URL.
#[derive(Clone, PartialEq)]
pub(crate) struct MediaLink {
    pub(crate) url: String,
    headers: Vec<(String, String)>,
    prefix: Option<Prefix>,
    pub(crate) exact_bytes: Option<u64>,
}
impl MediaLink {
    pub(crate) fn new(url: String, value: &serde_json::Value) -> Self {
        let mut headers = Vec::new();
        for name in [
            "user-agent",
            "accept",
            "accept-language",
            "referer",
            "origin",
        ] {
            if let Some(v) = value[name].as_str().filter(|s| {
                !s.is_empty() && s.len() <= 2048 && s.bytes().all(|b| (32..=126).contains(&b))
            }) {
                headers.push((name.to_owned(), v.to_owned()));
            }
        }
        Self {
            url,
            headers,
            prefix: None,
            exact_bytes: None,
        }
    }
    pub(crate) fn with_size(mut self, bytes: Option<u64>) -> Self {
        self.exact_bytes = bytes.filter(|n| (1..=8_000_000_000).contains(n));
        self
    }
    pub(crate) fn get(&self, agent: &ureq::Agent) -> ureq::Request {
        let mut request = agent.get(&self.url);
        for (k, v) in &self.headers {
            request = request.set(k, v);
        }
        request.set("Accept-Encoding", "identity")
    }
    fn current(&self) -> bool {
        let Some(exp) = url::Url::parse(&self.url).ok().and_then(|u| {
            u.query_pairs()
                .find(|(k, _)| k == "expire")
                .and_then(|(_, v)| v.parse::<u64>().ok())
        }) else {
            return true;
        };
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .saturating_add(20)
            < exp
    }
}
#[cfg(test)]
impl<T: Into<String>> From<T> for MediaLink {
    fn from(v: T) -> Self {
        Self::new(v.into(), &serde_json::Value::Null)
    }
}

// Volatile, bounded hints for recently selected tracks. Only the native reader
// validates a hint. A rejected or stale link must never be reused on retry.
#[derive(Default)]
pub(crate) struct Hints(std::collections::VecDeque<(String, Instant, MediaLink)>);
impl Hints {
    pub(crate) fn remember(&mut self, id: &str, url: &MediaLink) {
        self.0.retain(|e| e.0 != id);
        let mut hint = url.clone();
        hint.prefix = None;
        self.0.push_front((id.into(), Instant::now(), hint));
        self.0.truncate(40);
    }
    pub(crate) fn forget(&mut self, id: &str) {
        self.0.retain(|v| v.0 != id);
    }
    pub(crate) fn lookup(&self, id: &str) -> Option<Vec<MediaLink>> {
        self.0
            .iter()
            .find(|e| e.0 == id && e.2.current() && e.1.elapsed() < Duration::from_secs(480))
            .map(|e| vec![e.2.clone()])
    }
}
pub(crate) fn invalidate(id: &str) {
    if let Ok(mut hints) = HINTS.lock() {
        for q in 0..=2 {hints.forget(&hint_key(id,q));}
    }
}
static HINTS: std::sync::LazyLock<Mutex<Hints>> = std::sync::LazyLock::new(Default::default);
pub fn recent(id: &str) -> bool {
    HINTS.lock().is_ok_and(|h| h.lookup(&hint_key(id,quality())).is_some())
}
pub fn resolve(id: &str, mode: &str, stop: &Cancel) -> Result<Vec<MediaLink>> {
    resolve_inner(id, mode, stop, None)
}
fn resolve_inner(
    id: &str,
    mode: &str,
    stop: &Cancel,
    promoted: Option<&AtomicBool>,
) -> Result<Vec<MediaLink>> {
    resolve_until(id, mode, stop, promoted, None)
}
fn resolve_until(
    id: &str,
    mode: &str,
    stop: &Cancel,
    promoted: Option<&AtomicBool>,
    until: Option<Instant>,
) -> Result<Vec<MediaLink>> {
    if !catalog::valid_id(id) {
        return Err(UNAVAILABLE);
    }
    if stop.load(Ordering::Acquire) { return Err(OFFLINE); }
    let mode=match (quality(),mode) {
        (2,"warm"|"warm_eco")=>"warm_high",
        (2,"normal"|"eco")=>"high",
        (0,"warm")=>"warm_eco",
        (0,"normal")=>"eco",
        _=>mode
    };
    if let Some(direct) = direct::resolve(id, mode, until) {
        return direct.map(|url| vec![url]);
    }
    if stop.load(Ordering::Acquire) { return Err(OFFLINE); }

    let base = crate::runtime::engine_dir().ok_or(MISSING)?;
    let t = Instant::now();
    let result = crate::extractor_service::request(&base, id, mode, stop, promoted, until);
    crate::audio_cache::log(mode, t, result.as_ref().err().copied().unwrap_or("ok"));
    let url = result?;
    Ok(vec![url])
}

const BLOCK: u64 = 256 * 1024;
const FIRST: u64 = 32 * 1024;
const EARLY: u64 = 128 * 1024;
struct Network {
    writer: Option<crate::audio_cache::Writer>,
    agent: ureq::Agent,
    url: MediaLink,
    pos: u64,
    len: u64,
    base: u64,
    data: Vec<u8>,
    tail: Option<Box<dyn Read + Send + Sync>>,
    progressive: bool,
    aborted: Cancel,
    failed: Cancel,
}
pub(crate) fn range(s: &str) -> Option<(u64, u64, u64)> {
    let (span, total) = s.strip_prefix("bytes ")?.split_once('/')?;
    let (lo, hi) = span.split_once('-')?;
    let (lo, hi, total) = (lo.parse().ok()?, hi.parse().ok()?, total.parse().ok()?);
    (lo <= hi && hi < total).then_some((lo, hi, total))
}
fn read_active(reader: &mut dyn Read, data: &mut [u8], stop: &AtomicBool) -> io::Result<()> {
    for chunk in data.chunks_mut(8192) {
        if stop.load(Ordering::Acquire) { return Err(io::Error::other(OFFLINE)); }
        reader.read_exact(chunk)?;
    }
    Ok(())
}
impl Network {
    fn fill(&mut self) -> io::Result<()> {
        self.read_block(2)
    }
    fn read_block(&mut self, retries: usize) -> io::Result<()> {
        for attempt in 0..=retries {
            let result = self.fetch();
            // Never let a partial read look like a valid cached block after a seek.
            if result.is_err() {
                self.data.clear();
            }
            match result {
                Ok(()) => {
                    if let Some(w) = &mut self.writer {
                        w.push(self.base, &self.data, self.len)
                    }
                    return Ok(());
                }
                Err(e)
                    if self.aborted.load(Ordering::Relaxed)
                        || attempt == retries
                        || matches!(
                            e.kind(),
                            io::ErrorKind::PermissionDenied
                                | io::ErrorKind::InvalidData
                                | io::ErrorKind::Unsupported
                        ) =>
                {
                    return Err(e)
                }
                Err(_) => {
                    self.tail = None;
                    thread::sleep(Duration::from_millis(110 << attempt));
                }
            }
        }
        unreachable!()
    }
    fn fetch(&mut self) -> io::Result<()> {
        let error = || io::Error::new(io::ErrorKind::InvalidData, FORMAT);
        if self.aborted.load(Ordering::Relaxed) {
            return Err(io::Error::other(OFFLINE));
        }
        if self.pos == 0 && !self.progressive {
            if let Some(prefix) = self.url.prefix.take() {
                if let Some((total, data)) = prefix.get() {
                    self.len = *total;
                    self.base = 0;
                    self.data.clone_from(data);
                    crate::audio_cache::log("precarga_usada", Instant::now(), "ok");
                    return Ok(());
                }
            }
        }
        let count = if self.pos < EARLY { FIRST } else if self.pos < BLOCK { EARLY } else { BLOCK };
        let end = (self.pos + count - 1).min(self.len - 1);
        if let Some(mut reader) = self.tail.take() {
            if self.pos == self.base + self.data.len() as u64 {
                self.data.resize((end - self.pos + 1) as usize, 0);
                read_active(&mut reader, &mut self.data, &self.aborted)?;
                self.base = self.pos;
                self.tail = Some(reader);
                return Ok(());
            }
        }
        let mut request = self.url.get(&self.agent);
        if !self.progressive {
            request = request.set("Range", &format!("bytes={}-{}", self.pos, end));
        }
        let resp = request.call().map_err(|e| match e {
            ureq::Error::Status(401, _) => io::Error::new(io::ErrorKind::PermissionDenied, LOGIN),
            ureq::Error::Status(429, _) => io::Error::new(io::ErrorKind::PermissionDenied, RATE),
            ureq::Error::Status(403, _) => io::Error::new(io::ErrorKind::PermissionDenied, DENIED),
            ureq::Error::Status(416, _) if self.pos == 0 => {
                io::Error::new(io::ErrorKind::Unsupported, NO_RANGES)
            }
            ureq::Error::Status(400..=499, _) => error(),
            _ => io::Error::other(OFFLINE),
        })?;
        #[cfg(test)]
        let fixture =
            self.url.url.starts_with("http://127.0.0.1:") && resp.get_url() == self.url.url;
        #[cfg(not(test))]
        let fixture = false;
        if !fixture && !permitted(resp.get_url()) {
            return Err(error());
        }
        let len = if resp.status() == 206 {
            let (lo, hi, total) = resp
                .header("Content-Range")
                .and_then(range)
                .ok_or_else(error)?;
            if lo != self.pos
                || hi - lo >= 2 * 1024 * 1024
                || total > 8_000_000_000
                || (self.len != u64::MAX && self.len != total)
            {
                return Err(error());
            }
            self.len = total;
            hi - lo + 1
        } else if resp.status() == 200 {
            let total = match resp.header("Content-Length") {
                Some(s) => s.parse::<u64>().map_err(|_| error())?,
                None => self.url.exact_bytes.ok_or_else(error)?,
            };
            if total <= self.pos
                || total > 8_000_000_000
                || (self.len != u64::MAX && self.len != total)
                || self.pos > 32 * 1024 * 1024
            {
                return Err(error());
            }
            self.len = total;
            // Some CDNs ignore Range. Keep the reader and consume one bounded
            // block at a time, including after a seek on a short song.
            let mut reader = resp.into_reader();
            if self.pos > 0
                && io::copy(&mut reader.by_ref().take(self.pos), &mut io::sink())? != self.pos
            {
                return Err(error());
            }
            self.data.resize((total - self.pos).min(count) as usize, 0);
            read_active(&mut reader, &mut self.data, &self.aborted)?;
            self.base = self.pos;
            self.tail = Some(reader);
            return Ok(());
        } else {
            return Err(error());
        };
        self.data.resize(len as usize, 0);
        read_active(&mut resp.into_reader(), &mut self.data, &self.aborted)?;
        self.base = self.pos;
        Ok(())
    }
}
impl Read for Network {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        if self.pos < self.base || self.pos - self.base >= self.data.len() as u64 {
            if let Err(e) = self.fill() {
                self.failed.store(true, Ordering::Relaxed);
                return Err(e);
            }
        }
        let n = (&self.data[(self.pos - self.base) as usize..]).read(buf)?;
        self.pos += n as u64;
        Ok(n)
    }
}
impl symphonia::core::io::MediaSource for Network {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}
impl Seek for Network {
    fn seek(&mut self, offset: SeekFrom) -> io::Result<u64> {
        let at = match offset {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        self.pos = at;
        Ok(at)
    }
}
fn prepare(id: &str, eco: bool, stop: Cancel, warm: Option<Warm>, until: Option<Instant>) -> Result<Playback> {
    let started = Instant::now();
    if let Some(p) = crate::audio_cache::existing(id) {
        if let Ok(mut f) = std::fs::File::open(&p) {
            let mut magic = [0; 4];
            let _ = f.read_exact(&mut magic);
            let _ = f.rewind();
            let result = if magic == [26, 69, 223, 163] {
                crate::opus::Webm::open(f)
                    .and_then(|x| Playback::decode(x, Arc::default(), Arc::default()).ok())
            } else {
                Decoder::try_from(f)
                    .ok()
                    .and_then(|x| Playback::decode(x, Arc::default(), Arc::default()).ok())
            };
            if let Some(x) = result {
                crate::audio_cache::log("cache", started, "ok");
                return Ok(x);
            }
            let _ = std::fs::remove_file(p);
        }
    }
    let agent = catalog::media_agent().map_err(|_| OFFLINE)?;
    let hint_id=hint_key(id,quality());
    let mode = if eco { "eco" } else { "normal" };
    if stop.load(Ordering::Relaxed) {
        return Err(OFFLINE);
    }
    // A slow speculative request must never hold up local playback. Prefer
    // a completed lookup, then a cached hint, then promote to foreground.
    let warm = warm.filter(|w| w.matches(id, eco));
    let mut links = match warm.as_ref().and_then(|w| w.rx.try_recv().ok()) {
        Some(r) => checked_hint(r)?,
        None => None,
    }.or_else(|| HINTS.lock().ok()?.lookup(&hint_id));
    if links.is_none() {
        if let Some(w) = &warm { links = w.finish(&stop)?; }
    }
    if stop.load(Ordering::Relaxed) {
        return Err(OFFLINE);
    }
    drop(warm);
    let deadline = until.unwrap_or(started + Duration::from_secs(24));
    let play = |v: Vec<MediaLink>, progressive| {
        if Instant::now() >= deadline { return Err(OFFLINE); }
        let hint = v.first().cloned();
        let result = connect_using(v, stop.clone(), agent.clone(), id, progressive);
        crate::audio_cache::log(
            if progressive {
                "inicio_continuo"
            } else {
                "inicio_bloques"
            },
            started,
            result.as_ref().err().copied().unwrap_or("ok"),
        );
        let stream = result?;
        if let (Some(url), Ok(mut hints)) = (hint, HINTS.lock()) {
            hints.remember(&hint_id, &url);
        }
        Ok(stream)
    };
    start_audio(
        links,
        mode,
        &stop,
        |kind| {
            invalidate(id);
            resolve_until(id, kind, &stop, None, Some(deadline))
        },
        play,
    )
}
// One bounded startup per track. Retry resolution, not the queue. A cached
// candidate consumes slot one; never send another GET for a rejected URL.
fn start_audio<T>(
    mut hint: Option<Vec<MediaLink>>,
    initial: &str,
    stop: &AtomicBool,
    mut resolve: impl FnMut(&str) -> Result<Vec<MediaLink>>,
    mut play: impl FnMut(Vec<MediaLink>, bool) -> Result<T>,
) -> Result<T> {
    let mut mode = initial;
    let mut denied = Vec::<String>::new();
    let mut failure = UNAVAILABLE;
    let mut progressive = false;
    for attempt in 0..START_ATTEMPTS {
        if attempt > 0 && failure == OFFLINE && !cfg!(test) {
            for _ in 0..(attempt * 4) {
                if stop.load(Ordering::Relaxed) {
                    return Err(OFFLINE);
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
        if stop.load(Ordering::Relaxed) {
            return Err(OFFLINE);
        }
        let start = Instant::now();
        let result = hint
            .take()
            .filter(|a| a.first().is_some_and(MediaLink::current))
            .map_or_else(|| {
                // Let the native reader validate the first candidate. After a
                // failure ask yt-dlp to probe alternatives before returning.
                let kind = if attempt > 0 && matches!(mode, "normal" | "eco") {
                    "checked"
                } else {
                    mode
                };
                resolve(kind)
            }, Ok)
            .and_then(|links| {
                if stop.load(Ordering::Relaxed) {
                    return Err(OFFLINE);
                }
                // The worker returns exactly one source for the selected ID.
                let link = links.into_iter().next().ok_or(UNAVAILABLE)?;
                if denied.contains(&link.url) {
                    return Err(DENIED);
                }
                if !link.current() {
                    return Err(UNAVAILABLE);
                }
                let url = link.url.clone();
                let result = play(vec![link], progressive);
                match result.as_ref().err().copied() {
                    Some(DENIED) => denied.push(url),
                    Some(NO_RANGES) => progressive = true,
                    Some(FORMAT) => {
                        let was_opus = mode == "opus"
                            || url::Url::parse(&url).is_ok_and(|u| {
                                u.query_pairs()
                                    .any(|(k, v)| k == "mime" && v == "audio/webm")
                            });
                        mode = if was_opus { "m4a" } else { "opus" };
                        progressive = false;
                    }
                    _ => {}
                }
                result
            });
        crate::audio_cache::log(
            ["audio_1", "audio_2", "audio_3"][attempt],
            start,
            result.as_ref().err().copied().unwrap_or("ok"),
        );
        match result {
            Ok(value) => return Ok(value),
            Err(e @ (OFFLINE | UNAVAILABLE | DENIED | FORMAT | NO_RANGES)) => failure = e,
            Err(e) => return Err(e),
        }
    }
    Err(failure)
}
#[cfg(test)]
fn connect(urls: Vec<MediaLink>, stop: Cancel, agent: ureq::Agent, id: &str) -> Result<Playback> {
    connect_using(urls, stop, agent, id, false)
}
fn connect_using(
    urls: Vec<MediaLink>,
    stop: Cancel,
    agent: ureq::Agent,
    id: &str,
    progressive: bool,
) -> Result<Playback> {
    let mut reason = UNAVAILABLE;
    for url in urls {
        if stop.load(Ordering::Relaxed) {
            return Err(OFFLINE);
        }
        let failed = Arc::new(AtomicBool::new(false));
        let aborted = stop.clone();
        let mut network = Network {
            writer: crate::audio_cache::Writer::start(id),
            agent: agent.clone(),
            url,
            pos: 0,
            len: u64::MAX,
            base: 0,
            data: vec![],
            tail: None,
            progressive,
            aborted: aborted.clone(),
            failed: failed.clone(),
        };
        let first_at = Instant::now();
        // Startup retries belong to start_audio. Do not multiply them by per-block retries.
        if let Err(e) = network.read_block(0) {
            reason = match e.kind() {
                io::ErrorKind::PermissionDenied => match e.to_string().as_str() {
                    LOGIN => LOGIN,
                    RATE => RATE,
                    _ => DENIED,
                },
                io::ErrorKind::Unsupported => NO_RANGES,
                io::ErrorKind::InvalidData => FORMAT,
                _ => OFFLINE,
            };
            continue;
        }
        crate::audio_cache::log(
            "primer_bloque",
            first_at,
            if network.data.starts_with(&[26, 69, 223, 163]) {
                "webm"
            } else if network.data.get(4..8) == Some(b"ftyp") {
                "mp4"
            } else {
                "otro"
            },
        );
        reason = FORMAT;
        let len = network.len;
        if stop.load(Ordering::Relaxed) {
            return Err(OFFLINE);
        }
        if network.data.starts_with(&[26, 69, 223, 163]) {
            let dec = crate::opus::Webm::open(network).ok_or(FORMAT)?;
            return Playback::decode(dec, aborted, failed);
        }
        let hint = if network.data.get(4..8) == Some(b"ftyp") {
            "m4a"
        } else {
            "mp3"
        };
        if let Ok(dec) = Decoder::builder()
            .with_data(network)
            .with_byte_len(len)
            .with_hint(hint)
            .with_seekable(true)
            .build()
        {
            if let Ok(playback) = Playback::decode(dec, aborted, failed) {
                return Ok(playback);
            }
        }
    }
    Err(reason)
}

// Each packet holds 20 ms of decoded audio. The decoder owns allocation and
// blocking work. The sink only polls, swaps buffers and returns consumed packets.
const PACKETS: usize = 100;
const BASE_PACKETS: usize = 30;
const START_PACKETS: usize = 6;

#[derive(Clone, Default)]
pub(crate) struct Clock {
    padding_ms: Arc<std::sync::atomic::AtomicUsize>,
}
impl Clock {
    pub fn elapsed(&self, output: f32) -> f32 {
        (output - self.padding_ms.load(Ordering::Relaxed) as f32 / 1000.).max(0.)
    }
    fn reset(&self) {
        self.padding_ms.store(0, Ordering::Relaxed);
    }
}
fn target_depth(gaps: usize, slow: bool) -> usize {
    if gaps > 1 { PACKETS } else if slow || gaps > 0 { 65 } else { BASE_PACKETS }
}
pub struct Playback {
    rate: u32,
    channels: u16,
    duration: Option<Duration>,
    seek: Sender<(usize, Duration)>,
    chunks: Mutex<Receiver<(usize, Vec<f32>)>>,
    recycle: mpsc::SyncSender<Vec<f32>>,
    epoch: usize,
    chunk: Vec<f32>,
    cursor: usize,
    padding: usize,
    starved: bool,
    pub clock: Clock,
    aborted: Cancel,
    pub failed: Cancel,
}
impl Playback {
    fn decode(
        mut dec: impl Source + Send + 'static,
        aborted: Cancel,
        failed: Cancel,
    ) -> Result<Self> {
        let (rate, channels, duration) = (dec.sample_rate(), dec.channels(), dec.total_duration());
        if !(1..=384000).contains(&rate) || !(1..=32).contains(&channels) {
            return Err(FORMAT);
        }
        let size = (rate as usize / 50).max(1) * channels as usize;
        let initial: Vec<_> = dec.by_ref().take(size).collect();
        if initial.is_empty() { return Err(UNAVAILABLE); }
        let (send, chunks) = mpsc::sync_channel(PACKETS);
        let (recycle, pool) = mpsc::sync_channel::<Vec<f32>>(PACKETS + 1);
        let (seek, commands) = mpsc::channel::<(usize, Duration)>();
        let (ready, started) = mpsc::sync_channel(1);
        let error = failed.clone();
        let cancelled = aborted.clone();
        let clock = Clock::default();
        let timing = clock.clone();
        thread::spawn(move || {
            let mut epoch = 0;
            let mut allocated = 1;
            let mut target = BASE_PACKETS;
            let mut count = 1;
            let mut ready = Some(ready);
            let mut slow = false;
            let mut last_pad = 0;
            let mut gaps = 0;
            loop {
                if cancelled.load(Ordering::Relaxed) { break; }
                // The fixed memory ceiling includes both ready and recycled packets.
                let mut packet = match pool.try_recv() {
                    Ok(v) => v,
                    Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(_) if allocated < target => {
                        allocated += 1;
                        Vec::with_capacity(size)
                    }
                    Err(_) => match pool.recv() {
                        Ok(v) => v,
                        Err(_) => break,
                    }
                };
                if let Some((e, to)) = commands.try_iter().last() {
                    if dec.try_seek(to).is_err() {
                        error.store(true, Ordering::Relaxed);
                        break;
                    }
                    epoch = e;
                    last_pad = 0;
                }
                packet.clear();
                let begin = Instant::now();
                packet.extend(dec.by_ref().take(size));
                if packet.is_empty() { break; }
                let pad = timing.padding_ms.load(Ordering::Relaxed);
                if pad > last_pad { gaps += 1; }
                last_pad = pad;
                slow |= begin.elapsed() >= Duration::from_millis(100);
                target = target_depth(gaps, slow).min((1_048_576 / size).max(START_PACKETS));
                if send.send((epoch, packet)).is_err() { break; }
                count += 1;
                if count == START_PACKETS {
                    if let Some(tx) = ready.take() { let _ = tx.send(()); }
                }
            }
        });
        // Wait only on the setup thread. A fast decoder can start immediately.
        // If the next read stalls, cap additional startup latency at 60 ms.
        let _ = started.recv_timeout(Duration::from_millis(60));
        Ok(Self {
            rate, channels, duration, seek, chunks: Mutex::new(chunks), recycle,
            epoch: 0, chunk: initial, cursor: 0, padding: 0, starved: false,
            clock, aborted, failed,
        })
    }
}
impl Drop for Playback {
    fn drop(&mut self) {
        self.aborted.store(true, Ordering::Relaxed);
    }
}
impl Iterator for Playback {
    type Item = f32;
    #[inline]
    fn next(&mut self) -> Option<f32> {
        if self.cursor < self.chunk.len() {
            let sample = self.chunk[self.cursor];
            self.cursor += 1;
            return Some(sample);
        }
        if self.padding > 0 {
            self.padding -= 1;
            return Some(0.);
        }
        loop {
            match self.chunks.get_mut().ok()?.try_recv() {
                Ok((epoch, block)) if epoch == self.epoch => {
                    let old = std::mem::replace(&mut self.chunk, block);
                    let _ = self.recycle.try_send(old);
                    self.cursor = 1;
                    self.starved = false;
                    return self.chunk.first().copied();
                }
                Ok((_, old)) => { let _ = self.recycle.try_send(old); }
                Err(mpsc::TryRecvError::Empty) => {
                    if !self.starved {
                        crate::motor::gap();
                        self.starved = true;
                    }
                    self.clock.padding_ms.fetch_add(5, Ordering::Relaxed);
                    self.padding = (self.rate as usize / 200).max(1) * self.channels as usize - 1;
                    return Some(0.);
                }
                Err(_) => return None,
            }
        }
    }
}
impl Source for Playback {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), rodio::source::SeekError> {
        self.epoch += 1;
        self.seek
            .send((self.epoch, pos))
            .map_err(|_| rodio::source::SeekError::NotSupported {
                underlying_source: "Nextbox",
            })?;
        self.cursor = self.chunk.len();
        self.padding = 0;
        self.starved = false;
        self.clock.reset();
        Ok(())
    }
}

pub fn save_authorized(
    id: &str,
    stop: Cancel,
    progress: &std::sync::atomic::AtomicUsize,
    limit: u64,
    file: std::fs::File,
) -> Result<()> {
    let url = resolve(id, "offline", &stop)?.pop().ok_or(UNAVAILABLE)?;
    let agent = catalog::media_agent().map_err(|_| OFFLINE)?;
    let network = Network {
        writer: None,
        agent,
        url,
        pos: 0,
        len: u64::MAX,
        base: 0,
        data: vec![],
        tail: None,
        progressive: false,
        aborted: stop,
        failed: Arc::default(),
    };
    save_stream(network, progress, limit, file)
}
fn save_stream(
    mut reader: Network,
    progress: &std::sync::atomic::AtomicUsize,
    limit: u64,
    mut file: std::fs::File,
) -> Result<()> {
    use std::io::Write;
    let error = "No se pudo guardar el audio.";
    reader.fill().map_err(|_| OFFLINE)?;
    if reader.len > limit {
        return Err("No hay espacio suficiente para esta pista.");
    }
    let mut block = [0; 32768];
    while reader.pos < reader.len {
        if reader.aborted.load(Ordering::Relaxed) {
            return Err(OFFLINE);
        }
        let n = reader.read(&mut block).map_err(|_| OFFLINE)?;
        if n == 0 {
            return Err(OFFLINE);
        }
        file.write_all(&block[..n]).map_err(|_| error)?;
        progress.store((reader.pos * 100 / reader.len) as usize, Ordering::Relaxed);
    }
    file.sync_all().map_err(|_| error)?;
    file.rewind().map_err(|_| error)?;
    Decoder::try_from(file)
        .map_err(|_| FORMAT)?
        .next()
        .ok_or(FORMAT)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_hints_are_bounded_and_expire() {
        let mut h = Hints::default();
        for k in 0..50 {
            h.remember(&k.to_string(), &"fixture".into());
        }
        assert_eq!(h.0.len(), 40);
        assert!(h.lookup("1").is_none());
        assert_eq!(h.lookup("49").unwrap()[0].url, "fixture");
        h.0[0].1 -= Duration::from_secs(240);
        assert!(h.lookup("49").is_some());
        h.0[0].1 -= Duration::from_secs(241);
        assert!(h.lookup("49").is_none());
    }
    #[test]
    fn validate_origin_and_ranges() {
        assert!(permitted("https://r1.googlevideo.com/example"));
        assert!(!permitted("https://r1.googlevideo.com.other.test/"));
        assert!(!permitted("http://r1.googlevideo.com/example"));
        assert_eq!(range("bytes 0-159/160"), Some((0, 159, 160)));
        assert_eq!(range("bytes 0-160/160"), None);
        assert_eq!(range("bytes 9-2/16"), None);
    }
    #[test]
    fn offline_stream_saves_verified_audio() {
        let (url, agent, server) = local_server();
        let path = std::env::temp_dir().join(format!("nextbox-{}.m4a", fastrand::u64(..)));
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .read(true)
            .open(&path)
            .unwrap();
        let progress = std::sync::atomic::AtomicUsize::new(0);
        let network = Network {
            writer: None,
            agent,
            url: url.into(),
            pos: 0,
            len: u64::MAX,
            base: 0,
            data: vec![],
            tail: None,
            progressive: false,
            aborted: Arc::default(),
            failed: Arc::default(),
        };
        save_stream(network, &progress, 200 << 20, file).unwrap();
        assert_eq!(progress.load(Ordering::Relaxed), 100);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            include_bytes!("../fixtures/silence.mp4")
        );
        std::fs::remove_file(path).unwrap();
        server.join().unwrap();
    }
    fn local_server() -> (String, ureq::Agent, thread::JoinHandle<()>) {
        serve(include_bytes!("../fixtures/silence.mp4"), 206)
    }
    #[test]
    fn first_403_refreshes_once_and_preserves_headers() {
        let (link, agent, server) = serve(&[], 403);
        let (new, _, second) = local_server();
        let fresh = MediaLink::new(
            new,
            &serde_json::json!({"user-agent":"Nextbox-Test","cookie":"no","authorization":"no","accept":"bad\r\nvalue"}),
        );
        assert_eq!(fresh.headers.len(), 1);
        assert_eq!(fresh.get(&agent).header("User-Agent"), Some("Nextbox-Test"));
        let mut refreshed = 0;
        let mut audio = start_audio(
            Some(vec![link.into()]),
            "normal",
            &AtomicBool::new(false),
            |_| {
                refreshed += 1;
                Ok(vec![fresh.clone()])
            },
            |v, p| connect_using(v, Arc::default(), agent.clone(), "test", p),
        )
        .unwrap();
        assert_eq!(refreshed, 1);
        assert!(audio.next().is_some());
        server.join().unwrap();
        second.join().unwrap();
    }
    #[test]
    fn recovers_after_two_failures_without_manual_input() {
        let (first, agent, a) = serve(&[], 403);
        let (second, _, b) = serve(&[], 403);
        let (last, _, c) = local_server();
        let mut sources = [first, second, last].into_iter();
        let mut attempts = 0;
        let mut audio = start_audio(
            None,
            "normal",
            &AtomicBool::new(false),
            |mode| {
                assert_eq!(mode, if attempts == 0 { "normal" } else { "checked" });
                attempts += 1;
                Ok(vec![sources.next().unwrap().into()])
            },
            |v, p| connect_using(v, Arc::default(), agent.clone(), "test", p),
        )
        .unwrap();
        assert!(audio.next().is_some());
        assert_eq!(attempts, 3);
        for handle in [a, b, c] {
            handle.join().unwrap();
        }
    }
    #[test]
    fn stops_after_three_lookups_and_does_not_resend_denied_url() {
        let (mut requests, mut plays) = (0, 0);
        let result: Result<()> = start_audio(
            None,
            "normal",
            &AtomicBool::new(false),
            |_| {
                requests += 1;
                Ok(vec!["https://example.invalid/denied".into()])
            },
            |_, _| {
                plays += 1;
                Err(DENIED)
            },
        );
        assert_eq!((result, requests, plays), (Err(DENIED), 3, 1));
        let mut count = 0;
        let failed: Result<()> = start_audio(
            None,
            "normal",
            &AtomicBool::new(false),
            |_| {
                count += 1;
                Err(UNAVAILABLE)
            },
            |_, _| panic!(),
        );
        assert_eq!((failed, count), (Err(UNAVAILABLE), 3));
    }
    #[test]
    fn aborts_recovery_on_new_song_or_terminal_error() {
        let cancel = AtomicBool::new(false);
        let mut lookups = 0;
        let result: Result<()> = start_audio(
            None,
            "normal",
            &cancel,
            |_| {
                lookups += 1;
                cancel.store(true, Ordering::Relaxed);
                Err(OFFLINE)
            },
            |_, _| panic!(),
        );
        assert_eq!((result, lookups), (Err(OFFLINE), 1));
        for code in [LOGIN, RATE, MISSING, RESTRICTED] {
            let r: Result<()> = start_audio(
                Some(vec!["a".into()]),
                "normal",
                &AtomicBool::new(false),
                |_| panic!(),
                |_, _| Err(code),
            );
            assert_eq!(r, Err(code));
        }
    }
    #[test]
    fn never_uses_expired_renewal_and_switches_codec_on_decode_only() {
        let mut n = 0;
        let mut plays = 0;
        start_audio(
            None,
            "normal",
            &AtomicBool::new(false),
            |kind| {
                n += 1;
                assert_eq!(kind, match n { 1 => "normal", 2 => "checked", _ => "opus" });
                Ok(vec![if n == 1 {
                    "https://example.invalid/?expire=1"
                } else {
                    "fresh"
                }
                .into()])
            },
            |_, _| {
                plays += 1;
                if plays == 1 {
                    Err(FORMAT)
                } else {
                    Ok(())
                }
            },
        )
        .unwrap();
        assert_eq!((n, plays), (3, 2));
    }
    #[test]
    fn chunked_progressive_uses_exact_media_size() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/audio", listener.local_addr().unwrap());
        let bytes = include_bytes!("../fixtures/silence.mp4");
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            for line in BufReader::new(&socket).lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: audio/mp4\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n",bytes.len()).unwrap();
            socket.write_all(bytes).unwrap();
            socket.write_all(b"\r\n0\r\n\r\n").unwrap();
        });
        let agent = ureq::AgentBuilder::new()
            .try_proxy_from_env(false)
            .timeout(Duration::from_secs(3))
            .build();
        let link = MediaLink::from(url).with_size(Some(bytes.len() as u64));
        let mut audio = connect_using(vec![link], Arc::default(), agent, "test", true).unwrap();
        assert!(audio.next().is_some());
        server.join().unwrap();
    }
    #[test]
    fn range_unavailable_falls_back_to_progressive() {
        use std::io::{BufRead, BufReader, Write};
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/song", socket.local_addr().unwrap());
        let server = thread::spawn(move || {
            for first in [true, false] {
                let (mut socket, _) = socket.accept().unwrap();
                let has_range = BufReader::new(&socket)
                    .lines()
                    .map_while(|v| v.ok())
                    .take_while(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .iter()
                    .any(|s| s.to_ascii_lowercase().starts_with("range:"));
                assert_eq!(has_range, first);
                if first {
                    write!(socket,"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                } else {
                    let bytes = include_bytes!("../fixtures/silence.mp4");
                    write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        bytes.len()
                    )
                    .unwrap();
                    socket.write_all(bytes).unwrap();
                }
            }
        });
        let agent = ureq::AgentBuilder::new()
            .try_proxy_from_env(false)
            .timeout(Duration::from_secs(3))
            .build();
        let mut audio = start_audio(
            None,
            "normal",
            &AtomicBool::new(false),
            |_| Ok(vec![url.clone().into()]),
            |v, p| connect_using(v, Arc::default(), agent.clone(), "test", p),
        )
        .unwrap();
        assert!(audio.next().is_some());
        server.join().unwrap();
    }
    #[test]
    fn startup_formats_and_denials() {
        for (name, data) in [
            ("opus", &include_bytes!("../fixtures/silence.webm")[..]),
            ("mp3", &include_bytes!("../fixtures/silence.mp3")[..]),
            ("aac", &include_bytes!("../fixtures/silence.mp4")[..]),
        ] {
            let (url, agent, server) = serve(data, 206);
            let t = Instant::now();
            let mut stream = connect(vec![url.into()], Arc::default(), agent, "test").unwrap();
            assert!(stream.next().is_some());
            println!("{name} first PCM {:?}", t.elapsed());
            server.join().unwrap();
        }
        for (code, error) in [(401, LOGIN), (403, DENIED), (429, RATE)] {
            let (url, agent, server) = serve(&[], code);
            assert_eq!(
                connect(vec![url.into()], Arc::default(), agent, "test").err(),
                Some(error)
            );
            server.join().unwrap();
        }
    }
    fn serve(body: &'static [u8], status: u16) -> (String, ureq::Agent, thread::JoinHandle<()>) {
        use std::io::{BufRead, BufReader, Write};
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/silence.m4a", socket.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut client, _) = socket.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let lines: Vec<_> = BufReader::new(&client)
                .lines()
                .map_while(|s| s.ok())
                .take_while(|s| !s.is_empty())
                .collect();
            assert!(lines
                .iter()
                .any(|s| s.to_ascii_lowercase().starts_with("range: bytes=0-")));
            if status != 206 {
                write!(
                    client,
                    "HTTP/1.1 {status} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                return;
            }
            write!(client,"HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mp4\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()-1,body.len(),body.len()).unwrap();
            client.write_all(body).unwrap();
        });
        let agent = ureq::AgentBuilder::new()
            .try_proxy_from_env(false)
            .timeout(Duration::from_secs(5))
            .build();
        (url, agent, server)
    }
    #[test]
    fn preloaded_audio_plays_after_server_closes() {
        let (url, agent, server) = local_server();
        let mut link: MediaLink = url.into();
        let data = preload_prefix(&link, &agent, &AtomicBool::new(false)).unwrap();
        server.join().unwrap();
        assert!(data.1.len() <= PREFIX_LIMIT as usize);
        link.prefix = Some(Arc::new(std::sync::OnceLock::from(data)));
        let mut hints=Hints::default();
        hints.remember("test",&link);
        assert!(hints.lookup("test").unwrap()[0].prefix.is_none());
        let mut audio=connect(vec![link],Arc::default(),agent,"test").unwrap();
        assert!(audio.next().is_some());
    }
    #[test]
    fn preload_rejects_full_response_and_cancelled_work() {
        let (url,agent,server)=serve(&[],200);
        let link: MediaLink=url.into();
        assert!(preload_prefix(&link,&agent,&AtomicBool::new(false)).is_none());
        server.join().unwrap();
        assert!(preload_prefix(&link,&agent,&AtomicBool::new(true)).is_none());
    }
    #[test]
    fn range_server_to_native_playback() {
        let (url, agent, server) = local_server();
        let source = connect(
            vec![url.into()],
            Arc::new(AtomicBool::new(false)),
            agent,
            "test",
        )
        .unwrap();
        assert!(source.total_duration().unwrap().as_secs_f32() > 0.8);
        let (sink, mut audio) = rodio::Sink::new();
        sink.append(source);
        assert_eq!(audio.by_ref().take(4000).count(), 4000);
        server.join().unwrap();
    }
    #[test]
    fn full_response_over_half_megabyte_after_drop() {
        use std::io::{BufRead, BufReader, Write};
        let sock = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/data", sock.local_addr().unwrap());
        let size = 600_007usize;
        let server = thread::spawn(move || {
            for count in [21, size] {
                let (mut c, _) = sock.accept().unwrap();
                let mut lines = BufReader::new(&c).lines();
                while !lines.next().unwrap().unwrap().is_empty() {}
                write!(
                    c,
                    "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                c.write_all(&vec![42u8; count]).unwrap();
            }
        });
        let mut f = Network {
            writer: None,
            agent: ureq::AgentBuilder::new()
                .try_proxy_from_env(false)
                .timeout(Duration::from_secs(3))
                .build(),
            url: url.into(),
            pos: 0,
            len: u64::MAX,
            base: 0,
            data: vec![],
            tail: None,
            progressive: false,
            aborted: Arc::new(AtomicBool::new(false)),
            failed: Arc::new(AtomicBool::new(false)),
        };
        let mut actual = vec![];
        f.read_to_end(&mut actual).unwrap();
        assert_eq!(actual.len(), size);
        assert!(actual.iter().all(|v| *v == 42));
        assert!(f.data.capacity() <= 2 * BLOCK as usize);
        assert!(!f.failed.load(Ordering::Relaxed));
        server.join().unwrap();
    }
    #[test]
    fn progressive_decode_without_network() {
        let bytes = include_bytes!("../fixtures/silence.mp4").to_vec();
        let len = bytes.len() as u64;
        let flag = || Arc::new(AtomicBool::new(false));
        let data = Network {
            writer: None,
            agent: catalog::agent().unwrap(),
            url: String::new().into(),
            pos: 0,
            len,
            base: 0,
            data: bytes,
            tail: None,
            progressive: false,
            aborted: flag(),
            failed: flag(),
        };
        let decoder = Decoder::builder()
            .with_data(data)
            .with_byte_len(len)
            .with_hint("m4a")
            .with_seekable(true)
            .build()
            .unwrap();
        let mut audio = Playback::decode(decoder, flag(), flag()).unwrap();
        assert!(audio.sample_rate() >= 8000);
        thread::sleep(Duration::from_millis(30));
        assert!(audio.by_ref().take(8000).count() >= 8000);
        assert!(!audio.failed.load(Ordering::Relaxed));
    }
}

// Live radio is explicitly selected by the listener. Do not reuse the song
// resolver, disk cache or download pipeline for an unbounded stream.
pub fn station_url(url: &str) -> bool {
    url.len()<=2048 && url::Url::parse(url).is_ok_and(|u|{
        u.scheme()=="https" && u.username().is_empty() && u.password().is_none()
        && matches!(u.host(),Some(url::Host::Domain(name)) if name.contains('.')&&!name.ends_with(".local"))
        && matches!(u.port_or_known_default(),Some(443|8000..=8999))
    })
}
struct LiveReader(Box<dyn Read + Send + Sync>, Cancel);
impl Read for LiveReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.1.load(Ordering::Relaxed) {
            Ok(0)
        } else {
            self.0.read(buf)
        }
    }
}
impl Seek for LiveReader {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
fn station_reader(url: &str, stop: Cancel) -> Result<Playback> {
    use std::net::ToSocketAddrs;
    let error = "Esta emisora no está disponible. Prueba otra señal.";
    if !station_url(url) {
        return Err(error);
    }
    let agent = ureq::AgentBuilder::new()
        .tls_connector(Arc::new(
            native_tls::TlsConnector::new().map_err(|_| error)?,
        ))
        .try_proxy_from_env(false)
        .resolver(|host: &str| {
            Ok(host
                .to_socket_addrs()?
                .filter(|s| match s.ip() {
                    std::net::IpAddr::V4(a) => {
                        !a.is_private()
                            && !a.is_loopback()
                            && !a.is_link_local()
                            && !a.is_multicast()
                            && !a.is_broadcast()
                            && !matches!(
                                a.octets(),
                                [0, ..]
                                    | [100, 64..=127, ..]
                                    | [192, 0, 0, _]
                                    | [198, 18..=19, ..]
                                    | [224..=255, ..]
                            )
                    }
                    std::net::IpAddr::V6(a) => a.segments()[0] & 0xe000 == 0x2000,
                })
                .collect::<Vec<_>>())
        })
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(8))
        .redirects(0)
        .build();
    let mut address = url::Url::parse(url).map_err(|_| error)?;
    let mut redirects = 0;
    let response = loop {
        if stop.load(Ordering::Relaxed) || !station_url(address.as_str()) {
            return Err(error);
        }
        let r = agent
            .get(address.as_str())
            .set("Icy-MetaData", "0")
            .call()
            .map_err(|_| error)?;
        if !matches!(r.status(), 301 | 302 | 303 | 307 | 308) {
            break r;
        }
        if redirects >= 3 {
            return Err(error);
        }
        address = address
            .join(r.header("Location").ok_or(error)?)
            .map_err(|_| error)?;
        redirects += 1;
    };
    if response.status() != 200
        || !matches!(
            response.content_type(),
            "audio/mpeg" | "audio/mp3" | "audio/mpeg3"
        )
    {
        return Err(error);
    }
    let active = stop.clone();
    if stop.load(Ordering::Relaxed) {
        return Err(error);
    }
    let decoder = Decoder::builder()
        .with_data(LiveReader(response.into_reader(), active.clone()))
        .with_hint("mp3")
        .with_seekable(false)
        .build()
        .map_err(|_| error)?;
    Playback::decode(decoder, active, Arc::default()).map_err(|_| error)
}
impl Pending {
    pub fn tune(url: String) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(station_reader(&url, cancel));
        });
        Self { rx, stop, delivered: AtomicBool::new(false),
            expires: Instant::now() + Duration::from_secs(24) }
    }
}
#[test]
fn station_destinations_are_constrained() {
    assert!(station_url("https://radio.example.org/live"));
    for url in [
        "http://radio.example.org/",
        "https://user@radio.example.org/",
        "https://localhost/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://radio.example.org:22/",
    ] {
        assert!(!station_url(url));
    }
}
#[test]
fn unseekable_station_decodes_silent_fixture() {
    let live = LiveReader(
        Box::new(io::Cursor::new(include_bytes!("../fixtures/silence.mp3"))),
        Arc::default(),
    );
    let mut dec = Decoder::builder()
        .with_data(live)
        .with_hint("mp3")
        .with_seekable(false)
        .build()
        .unwrap();
    assert!(dec.next().is_some());
}

#[test]
fn reuse_matching_warm_without_restarting() {
    let (tx, rx) = mpsc::channel();
    let w = Warm {
        quality:1,
        since: Instant::now(),
        rx,
        key: "abcdefghijkl".into(),
        eco: false,
        promote: Default::default(),
        stop: Default::default(),
    };
    let flag = w.promote.clone();
    let worker = thread::spawn(move || {
        let t = Instant::now();
        while !flag.load(Ordering::Acquire) && t.elapsed().as_secs() < 2 {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(flag.load(Ordering::Acquire));
        thread::sleep(Duration::from_millis(210));
        tx.send(Ok(vec!["fixture".into()])).unwrap();
    });
    assert!(!w.matches("different", false));
    assert_eq!(w.finish(&Cancel::default()).unwrap().unwrap()[0].url, "fixture");
    worker.join().unwrap();
}

#[cfg(test)]
mod probe {
    use super::*;

    // A virtual mono decoder stalls once at 60 ms. Constant nonzero test samples
    // let us count output blanks without speakers, a network or real tracks.
    struct Probe { at: usize, stall_ms: u64 }
    impl Iterator for Probe {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            if self.at == 60 * 48 { thread::sleep(Duration::from_millis(self.stall_ms)); }
            self.at += 1;
            (self.at <= 48000).then_some(0.125)
        }
    }
    impl Source for Probe {
        fn sample_rate(&self) -> u32 { 48000 }
        fn channels(&self) -> u16 { 1 }
        fn current_span_len(&self) -> Option<usize> { None }
        fn total_duration(&self) -> Option<Duration> { Some(Duration::from_secs(1)) }
    }
    #[test]
    fn decoder_jitter() {
        for stall_ms in [0, 85] {
            let start = Instant::now();
            let mut pcm = Playback::decode(Probe { at: 0, stall_ms }, Arc::default(), Arc::default()).unwrap();
            let ready = start.elapsed().as_micros();
            let clock = Instant::now();
            let mut blanks = 0;
            for step in 0..40 {
                thread::sleep(Duration::from_millis(step * 10).saturating_sub(clock.elapsed()));
                for _ in 0..480 {
                    if pcm.next().unwrap() == 0. { blanks += 1; }
                }
            }
            println!("PERF decoder stall_ms={stall_ms} ready_us={ready} silence_samples={blanks}");
            assert!(blanks < 40 * 480);
        }
    }
}

#[cfg(test)]
mod buffering_tests {
    use super::*;
    #[test]
    fn transfer_of_cancellation_and_expiry() {
        let (tx,rx) = mpsc::channel();
        let stop:Cancel=Arc::default();
        let pending=Pending { rx, stop:stop.clone(), delivered:AtomicBool::new(false), expires:Instant::now() };
        assert_eq!(pending.poll().unwrap().err(),Some(OFFLINE));
        assert!(stop.load(Ordering::Acquire));
        drop(tx);

        let (tx,rx) = mpsc::channel();
        let stop:Cancel=Arc::default();
        let pending=Pending { rx, stop:stop.clone(), delivered:AtomicBool::new(false), expires:Instant::now()+Duration::from_secs(2) };
        let source=rodio::buffer::SamplesBuffer::new(1,8000,vec![0.25;8000]);
        let playback=Playback::decode(source,stop.clone(),Arc::default()).unwrap();
        assert!(tx.send(Ok(playback)).is_ok());
        let audio=pending.poll().unwrap().unwrap();
        drop(pending);
        assert!(!stop.load(Ordering::Acquire));
        drop(audio);
        assert!(stop.load(Ordering::Acquire));
    }

    #[test]
    fn padding_is_not_played_time() {
        let clock = Clock::default();
        clock.padding_ms.store(375,Ordering::Relaxed);
        assert_eq!(clock.elapsed(4.),3.625);
        assert_eq!(clock.elapsed(0.1),0.);
        clock.reset();
        assert_eq!(clock.elapsed(4.),4.);
    }
    #[test]
    fn queue_stays_bounded_even_after_many_gaps() {
        assert_eq!(target_depth(0,false),30);
        assert_eq!(target_depth(0,true),65);
        assert_eq!(target_depth(1,false),65);
        assert_eq!(target_depth(1000,false),PACKETS);
    }
    #[test]
    fn terminal_warm_errors_do_not_start_a_second_request() {
        for reason in [LOGIN,RESTRICTED,RATE] {
            assert_eq!(checked_hint(Err(reason)).err(), Some(reason));
        }
        assert!(checked_hint(Err(OFFLINE)).unwrap().is_none());
    }
    #[test]
    fn zero_output_during_a_late_read_is_accounted_without_allocating() {
        let (_send,chunks) = mpsc::sync_channel(1);
        let (recycle,_) = mpsc::sync_channel(1);
        let (seek,_) = mpsc::channel();
        let mut p = Playback {
            rate:48000, channels:2, duration:None, seek, chunks:Mutex::new(chunks), recycle,
            epoch:0, chunk:vec![0.25;6], cursor:6, padding:0, starved:false,
            clock:Clock::default(), aborted:Arc::default(), failed:Arc::default()
        };
        let address = p.chunk.as_ptr();
        assert!(p.by_ref().take(960).all(|v| v==0.));
        assert_eq!(p.clock.padding_ms.load(Ordering::Relaxed),10);
        assert_eq!(p.chunk.as_ptr(),address);
    }
}
