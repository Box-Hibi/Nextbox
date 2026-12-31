// Local Rich Presence. No OAuth secret, remote login page or user token.
use crate::{Library, Status};
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
const APP: &str = "1587497026847768598";
const LOGO: &str =
    "https://raw.githubusercontent.com/Box-Hibi/Nextbox/connect-pc-13/assets/nextbox.png";
const MAX: usize = 64 * 1024;
fn label(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect::<String>()
        .trim()
        .to_owned()
}
fn activity(db: &Library, s: &Status, now: u64) -> Value {
    if !s.playing || s.loading || s.error.is_some() {
        return Value::Null;
    }
    let (title, artist, cover) = if let Some(name) = &s.live {
        (label(name), "Radio en directo".to_owned(), LOGO)
    } else if let Some((id, t)) = s.id.and_then(|i| db.tracks.get(i).map(|t| (i, t))) {
        let art = db
            .remote
            .get(&id)
            .map(|v| v.art.as_str())
            .filter(|url| {
                url.len() < 256
                    && (url.starts_with("https://i.ytimg.com/")
                        || url.starts_with("https://lh3.googleusercontent.com/"))
            })
            .unwrap_or(LOGO);
        (label(&t.title), label(&t.artist), art)
    } else {
        return Value::Null;
    };
    if title.is_empty() {
        return Value::Null;
    }
    let mut a =
        json!({"type":2,"details":title,"assets":{"large_image":cover,"large_text":"Nextbox"}});
    if !artist.is_empty() {
        a["state"] = artist.into();
    }
    if s.live.is_none() && s.duration > s.pos && s.duration.is_finite() {
        let start = now.saturating_sub(s.pos.max(0.) as u64);
        a["timestamps"] =
            json!({"start":start,"end":start.saturating_add(s.duration.ceil() as u64)});
    }
    a
}
fn frame(out: &mut impl Write, op: u32, payload: &[u8]) -> io::Result<()> {
    let mut bytes = Vec::with_capacity(payload.len() + 8);
    bytes.extend(op.to_le_bytes());
    bytes.extend((payload.len() as u32).to_le_bytes());
    bytes.extend(payload);
    out.write_all(&bytes)
}
fn unpack(b: &mut Vec<u8>) -> io::Result<Option<(u32, Vec<u8>)>> {
    if b.len() < 8 {
        return Ok(None);
    }
    let op = u32::from_le_bytes(b[..4].try_into().unwrap());
    let n = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    if n > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if b.len() < n + 8 {
        return Ok(None);
    }
    let body = b[8..8 + n].to_vec();
    b.drain(..8 + n);
    Ok(Some((op, body)))
}
fn set_activity(a: &Value) -> Value {
    json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":a},"nonce":fastrand::u64(..).to_string()})
}
#[cfg(windows)]
fn connect() -> io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    for n in 0..10 {
        // SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION
        if let Ok(f) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(0x00110000)
            .open(format!(r"\\.\pipe\discord-ipc-{n}"))
        {
            return Ok(f);
        }
    }
    Err(io::ErrorKind::NotFound.into())
}
#[cfg(windows)]
fn available(f: &std::fs::File) -> io::Result<usize> {
    use std::{ffi::c_void, os::windows::io::AsRawHandle, ptr::null_mut};
    #[link(name = "kernel32")]
    extern "system" {
        fn PeekNamedPipe(
            pipe: *mut c_void,
            buf: *mut c_void,
            size: u32,
            read: *mut u32,
            avail: *mut u32,
            left: *mut u32,
        ) -> i32;
    }
    let mut n = 0;
    // SAFETY: f owns the pipe handle, no buffer is passed, n is writable.
    if unsafe {
        PeekNamedPipe(
            f.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut n,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(n as usize)
}
#[cfg(not(windows))]
fn connect() -> io::Result<std::fs::File> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
fn available(_: &std::fs::File) -> io::Result<usize> {
    Err(io::ErrorKind::Unsupported.into())
}

fn session(rx: &Receiver<Value>, a: &mut Value, notify: &impl Fn(String)) -> io::Result<bool> {
    let mut f = connect()?;
    frame(
        &mut f,
        0,
        json!({"v":1,"client_id":APP}).to_string().as_bytes(),
    )?;
    let mut buf = Vec::new();
    let mut user = None;
    let mut dirty = true;
    let mut last = None::<Instant>;
    let mut pending = Some(Instant::now());
    loop {
        if pending.is_some_and(|at| at.elapsed() > Duration::from_secs(8)) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let n = available(&f)?.min(8192);
        if n > 0 {
            let mut data = [0; 8192];
            let read = f.read(&mut data[..n])?;
            if read == 0 {
                return Ok(true);
            }
            buf.extend_from_slice(&data[..read]);
            while let Some((op, body)) = unpack(&mut buf)? {
                if op == 3 {
                    frame(&mut f, 4, &body)?;
                    continue;
                }
                if op != 1 {
                    return Ok(true);
                }
                let v: Value = serde_json::from_slice(&body)?;
                if v["evt"] == "READY" {
                    let u = &v["data"]["user"];
                    let name = label(u["username"].as_str().unwrap_or("Discord"));
                    notify(format!("Conectado · {name}"));
                    user = Some(name);
                    pending = None;
                } else if v["cmd"] == "SET_ACTIVITY" {
                    pending = None;
                    if let Some(name) = &user {
                        notify(if v["evt"] == "ERROR" {
                            "Discord rechazó la actividad".into()
                        } else if a.is_null() {
                            format!("Conectado · {name}")
                        } else {
                            format!("Compartiendo con {name}")
                        });
                    }
                }
            }
        }
        if user.is_some()
            && pending.is_none()
            && dirty
            && (a.is_null() || last.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)))
        {
            frame(&mut f, 1, set_activity(a).to_string().as_bytes())?;
            pending = Some(Instant::now());
            last = pending;
            dirty = false;
        }
        match rx.recv_timeout(Duration::from_millis(if n > 0 { 5 } else { 500 })) {
            Ok(v) => {
                *a = rx.try_iter().last().unwrap_or(v);
                dirty = true;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if user.is_some() {
                    let _ = frame(&mut f, 1, set_activity(&Value::Null).to_string().as_bytes());
                }
                return Ok(false);
            }
            Err(_) => {}
        }
    }
}
#[derive(Default)]
pub struct Presence {
    worker: Option<(Sender<Value>, Receiver<String>)>,
    last: Option<(Option<usize>, u64, bool, u64, u64)>,
    pub status: String,
}
impl Presence {
    pub fn sync(&mut self, db: &Library, s: &Status, ctx: &egui::Context) {
        if !db.discord || cfg!(test) {
            *self = Self::default();
            return;
        }
        if self.worker.is_none() {
            let (tx, rx) = mpsc::channel();
            let (send, recv) = mpsc::channel();
            let wake = ctx.clone();
            self.status = "Conectando con Discord…".into();
            self.worker = Some((tx, recv));
            std::thread::spawn(move || {
                let notify = |text: String| {
                    let _ = send.send(text);
                    wake.request_repaint();
                };
                let Ok(mut a) = rx.recv() else { return };
                loop {
                    if let Ok(false) = session(&rx, &mut a, &notify) {
                        break;
                    }
                    notify("Abre Discord en esta PC · reconexión automática".into());
                    let end = Instant::now() + Duration::from_secs(10);
                    loop {
                        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                            Ok(v) => a = v,
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                            Err(_) => break,
                        }
                    }
                }
            });
        }
        let (tx, rx) = self.worker.as_ref().unwrap();
        if let Some(status) = rx.try_iter().last() {
            self.status = status
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let active = s.playing && !s.loading && s.error.is_none();
        let key = (
            s.id,
            s.generation,
            active,
            if active && s.live.is_none() {
                now.saturating_sub(s.pos as u64)
            } else {
                0
            },
            s.duration as u64,
        );
        if self.last.is_none_or(|p| {
            p.0 != key.0 || p.1 != key.1 || p.2 != key.2 || p.3.abs_diff(key.3) > 2 || p.4 != key.4
        }) {
            self.last = Some(key);
            let _ = tx.send(activity(db, s, now));
        }
    }
}
#[test]
fn ipc_and_privacy() {
    let mut b = vec![];
    frame(&mut b, 3, b"test").unwrap();
    let last = b.pop().unwrap();
    assert!(unpack(&mut b).unwrap().is_none());
    b.push(last);
    assert_eq!(unpack(&mut b).unwrap(), Some((3, b"test".to_vec())));
    assert!(unpack(&mut vec![255; 8]).is_err());
    let mut db = Library::default();
    db.tracks.push(crate::Track {
        title: "Ejemplo".into(),
        artist: "Luna".into(),
        album: "".into(),
        seconds: 60,
        path: "secret.wav".into(),
    });
    let mut s = Status {
        id: Some(0),
        playing: true,
        pos: 10.,
        duration: 60.,
        ..Default::default()
    };
    let a = activity(&db, &s, 1000);
    assert_eq!(a["timestamps"]["end"], 1050);
    assert_eq!(a["type"], 2);
    assert!(!a.to_string().contains("secret"));
    s.playing = false;
    assert!(set_activity(&activity(&db, &s, 1000))["args"]["activity"].is_null());
}
