// Resolve the selected ID in the Android adapter. Neither the UI nor the audio
// callback performs HTTP, runs the resolver, or waits for a network read.
use crate::catalog;
use rodio::{Decoder, Source};
use std::{
    io::{self, Read, Seek, SeekFrom},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
const UNAVAILABLE: &str = "Audio no disponible. Prueba otra canción.";
const OFFLINE: &str = "No se pudo conectar al audio. Pulsa reproducir para reintentar.";
const MISSING: &str = "Falta el motor de Nextbox. Extrae la carpeta completa del ZIP.";
type Result<T> = std::result::Result<T, &'static str>;
type Cancel = Arc<AtomicBool>;
pub struct Pending {
    stop: Cancel,
    rx: Receiver<Result<Playback>>,
}
impl Pending {
    pub fn start(id: String, eco: bool) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let work = stop.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = prepare(&id, eco, work);
            let _ = tx.send(result);
        });
        Self { rx, stop }
    }
    pub fn poll(&self) -> Option<Result<Playback>> {
        match self.rx.try_recv() {
            Ok(v) => Some(v),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(OFFLINE)),
            Err(_) => None,
        }
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn permitted(link: &str) -> bool {
    url::Url::parse(link).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && u.host_str()
                .is_some_and(|s| s.ends_with(".googlevideo.com"))
    })
}
fn resolve(id: &str, eco: bool, stop: &Cancel) -> Result<Vec<String>> {
    if !catalog::valid_id(id) {
        return Err(UNAVAILABLE);
    }
    let base = std::env::current_exe()
        .map_err(|_| MISSING)?
        .parent()
        .ok_or(MISSING)?
        .join("motor");
    let mut cmd = Command::new(base.join("runtime/bin/java.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.current_dir(&base)
        .args([
            "-XX:+UseSerialGC",
            "-Xms6m",
            "-Xmx72m",
            "-XX:ActiveProcessorCount=2",
            "-Djava.awt.headless=true",
            "-cp",
            "classes;lib/*",
            "Catalog",
            id,
            if eco { "eco" } else { "normal" },
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut process = cmd.spawn().map_err(|_| MISSING)?;
    let pipe = process.stdout.take().ok_or(MISSING)?;
    let output = thread::spawn(move || {
        let mut s = String::new();
        pipe.take(131072).read_to_string(&mut s).map(|_| s)
    });
    let start = Instant::now();
    loop {
        match process.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return Err(UNAVAILABLE);
                }
                break;
            }
            Ok(None)
                if start.elapsed() < Duration::from_secs(24) && !stop.load(Ordering::Relaxed) =>
            {
                thread::sleep(Duration::from_millis(40))
            }
            _ => {
                let _ = process.kill();
                let _ = process.wait();
                return Err(OFFLINE);
            }
        }
    }
    let raw = output.join().map_err(|_| OFFLINE)?.map_err(|_| OFFLINE)?;
    let list: Vec<_> = raw
        .lines()
        .filter(|u| permitted(u))
        .take(3)
        .map(str::to_owned)
        .collect();
    if list.is_empty() {
        return Err(UNAVAILABLE);
    }
    Ok(list)
}

const BLOCK: u64 = 512 * 1024;
struct Network {
    agent: ureq::Agent,
    url: String,
    pos: u64,
    len: u64,
    base: u64,
    data: Vec<u8>,
    aborted: Cancel,
    failed: Cancel,
}
fn range(s: &str) -> Option<(u64, u64, u64)> {
    let (span, total) = s.strip_prefix("bytes ")?.split_once('/')?;
    let (lo, hi) = span.split_once('-')?;
    let (lo, hi, total) = (lo.parse().ok()?, hi.parse().ok()?, total.parse().ok()?);
    (lo <= hi && hi < total).then_some((lo, hi, total))
}
impl Network {
    fn fill(&mut self) -> io::Result<()> {
        let error = || io::Error::other(OFFLINE);
        if self.aborted.load(Ordering::Relaxed) {
            return Err(error());
        }
        let end = (self.pos + BLOCK - 1).min(self.len - 1);
        let resp = self
            .agent
            .get(&self.url)
            .set("Range", &format!("bytes={}-{}", self.pos, end))
            .set("Accept-Encoding", "identity")
            .call()
            .map_err(|_| error())?;
        #[cfg(test)]
        let fixture = self.url.starts_with("http://127.0.0.1:") && resp.get_url() == self.url;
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
                || hi > end
                || total > 8_000_000_000
                || (self.len != u64::MAX && self.len != total)
            {
                return Err(error());
            }
            self.len = total;
            hi - lo + 1
        } else if resp.status() == 200 && self.pos == 0 {
            let total = resp
                .header("Content-Length")
                .and_then(|n| n.parse::<u64>().ok())
                .ok_or_else(error)?;
            if total == 0 || total > BLOCK {
                return Err(error());
            }
            self.len = total;
            total
        } else {
            return Err(error());
        };
        self.data.resize(len as usize, 0);
        resp.into_reader().read_exact(&mut self.data)?;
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
fn prepare(id: &str, eco: bool, stop: Cancel) -> Result<Playback> {
    let urls = resolve(id, eco, &stop)?;
    connect(urls, stop, catalog::agent().map_err(|_| OFFLINE)?)
}
fn connect(urls: Vec<String>, stop: Cancel, agent: ureq::Agent) -> Result<Playback> {
    for url in urls {
        if stop.load(Ordering::Relaxed) {
            return Err(OFFLINE);
        }
        let failed = Arc::new(AtomicBool::new(false));
        let aborted = Arc::new(AtomicBool::new(false));
        let mut network = Network {
            agent: agent.clone(),
            url,
            pos: 0,
            len: u64::MAX,
            base: 0,
            data: vec![],
            aborted: aborted.clone(),
            failed: failed.clone(),
        };
        if network.fill().is_err() {
            continue;
        }
        let len = network.len;
        if stop.load(Ordering::Relaxed) {
            return Err(OFFLINE);
        }
        if let Ok(dec) = Decoder::builder()
            .with_data(network)
            .with_byte_len(len)
            .with_hint("m4a")
            .with_seekable(true)
            .build()
        {
            if let Ok(playback) = Playback::decode(dec, aborted, failed) {
                return Ok(playback);
            }
        }
    }
    Err(OFFLINE)
}

// A bounded queue keeps about a second of decoded PCM. Generation numbers
// discard old samples after a seek; dropping the receiver ends the worker.
pub struct Playback {
    rate: u32,
    channels: u16,
    duration: Option<Duration>,
    seek: Sender<(usize, Duration)>,
    chunks: Mutex<Receiver<(usize, Vec<f32>)>>,
    epoch: usize,
    chunk: std::vec::IntoIter<f32>,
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
        let size = (rate as usize / 10).max(1) * channels as usize;
        let initial: Vec<_> = dec.by_ref().take(size).collect();
        if initial.is_empty() {
            return Err(UNAVAILABLE);
        }
        let (send, chunks) = mpsc::sync_channel(10);
        let (seek, commands) = mpsc::channel::<(usize, Duration)>();
        let error = failed.clone();
        thread::spawn(move || {
            let mut epoch = 0;
            loop {
                if let Some((e, to)) = commands.try_iter().last() {
                    if dec.try_seek(to).is_err() {
                        error.store(true, Ordering::Relaxed);
                        break;
                    }
                    epoch = e;
                }
                let next: Vec<_> = dec.by_ref().take(size).collect();
                if next.is_empty() || send.send((epoch, next)).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            rate,
            channels,
            duration,
            seek,
            chunks: Mutex::new(chunks),
            epoch: 0,
            chunk: initial.into_iter(),
            aborted,
            failed,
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
    fn next(&mut self) -> Option<f32> {
        if let Some(sample) = self.chunk.next() {
            return Some(sample);
        }
        loop {
            match self.chunks.get_mut().ok()?.try_recv() {
                Ok((epoch, block)) if epoch == self.epoch => {
                    self.chunk = block.into_iter();
                    return self.chunk.next();
                }
                Ok(_) => continue,
                Err(mpsc::TryRecvError::Empty) => {
                    self.chunk =
                        vec![0.; (self.rate as usize / 100) * self.channels as usize].into_iter();
                    return self.chunk.next();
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
        self.chunk = Vec::new().into_iter();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn range_server_to_native_playback() {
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
            let body = include_bytes!("../fixtures/silence.mp4");
            write!(client,"HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mp4\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()-1,body.len(),body.len()).unwrap();
            client.write_all(body).unwrap();
        });
        let agent = ureq::AgentBuilder::new()
            .try_proxy_from_env(false)
            .timeout(Duration::from_secs(5))
            .build();
        let source = connect(vec![url], Arc::new(AtomicBool::new(false)), agent).unwrap();
        assert!(source.total_duration().unwrap().as_secs_f32() > 0.8);
        let (sink, mut audio) = rodio::Sink::new();
        sink.append(source);
        assert_eq!(audio.by_ref().take(4000).count(), 4000);
        server.join().unwrap();
    }
    #[test]
    fn progressive_decode_without_network() {
        let bytes = include_bytes!("../fixtures/silence.mp4").to_vec();
        let len = bytes.len() as u64;
        let flag = || Arc::new(AtomicBool::new(false));
        let data = Network {
            agent: catalog::agent().unwrap(),
            url: String::new(),
            pos: 0,
            len,
            base: 0,
            data: bytes,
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
