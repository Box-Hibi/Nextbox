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
    if db.discord_muted || !s.playing || s.loading || s.error.is_some() {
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

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Account {
    pub name: String,
    pub username: String,
    avatar_url: String,
}
pub(crate) fn account(u: &Value) -> Option<Account> {
    let id = u["id"].as_str()?.parse::<u64>().ok()?;
    let username = label(u["username"].as_str()?);
    if id == 0 || username.is_empty() {
        return None;
    }
    let name = u["global_name"]
        .as_str()
        .map(label)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| username.clone());
    let avatar_url = if let Some(hash) = u["avatar"].as_str().filter(|h| {
        let digits = h.strip_prefix("a_").unwrap_or(h);
        digits.len() == 32 && digits.bytes().all(|c| c.is_ascii_hexdigit())
    }) {
        format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png?size=128")
    } else {
        let index = match u["discriminator"]
            .as_str()
            .and_then(|s| s.parse::<u32>().ok())
        {
            Some(n) if n > 0 => n % 5,
            _ => ((id >> 22) % 6) as u32,
        };
        format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
    };
    Some(Account {
        name,
        username,
        avatar_url,
    })
}
fn avatar(url: &str) -> Option<egui::ColorImage> {
    let tls = native_tls::TlsConnector::new().ok()?;
    let agent = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(tls))
        .redirects(0)
        .timeout(Duration::from_secs(8))
        .build();
    let response = agent
        .get(url)
        .set("User-Agent", "Nextbox-Windows")
        .call()
        .ok()?;
    if response.status() != 200 {
        return None;
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(524289)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 524288 {
        return None;
    }
    crate::library::decode(&bytes, 128)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum State {
    #[default]
    Connecting,
    Offline,
    Sending,
    Accepted,
    Rejected,
    Hidden,
}
enum Event {
    Ready(Account),
    Offline,
    Reply(u64, State),
}
type Update = (u64, Value);

fn reply(v: &Value, nonce: &str, clear: bool) -> Option<State> {
    if v["nonce"].as_str() != Some(nonce) || v["cmd"] != "SET_ACTIVITY" {
        return None;
    }
    if v["evt"] == "ERROR" {
        Some(State::Rejected)
    } else if !v["evt"].is_null() || v.get("data").is_none() {
        None
    } else if clear {
        Some(State::Hidden)
    } else {
        Some(State::Accepted)
    }
}

fn session(rx: &Receiver<Update>, a: &mut Update, notify: &impl Fn(Event)) -> io::Result<bool> {
    let mut f = connect()?;
    frame(
        &mut f,
        0,
        json!({"v":1,"client_id":APP}).to_string().as_bytes(),
    )?;
    let mut buf = Vec::new();
    let mut ready = false;
    let mut dirty = true;
    let mut last = None::<Instant>;
    let mut pending = None::<(String, u64, bool)>;
    let mut since = Instant::now();
    loop {
        if (!ready || pending.is_some()) && since.elapsed() > Duration::from_secs(8) {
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
                if op == 4 {
                    continue;
                }
                if op != 1 {
                    return Ok(true);
                }
                let v: Value = serde_json::from_slice(&body)?;
                if v["evt"] == "READY" {
                    let profile = account(&v["data"]["user"]).ok_or(io::ErrorKind::InvalidData)?;
                    notify(Event::Ready(profile));
                    ready = true;
                    pending = None;
                    dirty = true;
                } else if let Some((nonce, revision, clear)) = pending.as_ref() {
                    if let Some(state) = reply(&v, nonce, *clear) {
                        notify(Event::Reply(*revision, state));
                        pending = None;
                    }
                }
            }
        }
        // Drain new settings before publishing, even if READY arrived during a pause.
        let mut closed = false;
        loop {
            match rx.try_recv() {
                Ok(next) => {
                    *a = next;
                    dirty = true;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        if closed {
            if ready {
                let _ = frame(&mut f, 1, set_activity(&Value::Null).to_string().as_bytes());
            }
            return Ok(false);
        }
        // Clearing bypasses the music throttle and supersedes a pending publication.
        if ready
            && dirty
            && (a.1.is_null()
                || (pending.is_none()
                    && last.is_none_or(|t| t.elapsed() >= Duration::from_secs(3))))
        {
            let command = set_activity(&a.1);
            frame(&mut f, 1, command.to_string().as_bytes())?;
            since = Instant::now();
            last = Some(since);
            pending = Some((
                command["nonce"].as_str().unwrap().to_owned(),
                a.0,
                a.1.is_null(),
            ));
            dirty = false;
        }
        match rx.recv_timeout(Duration::from_millis(if n > 0 { 5 } else { 400 })) {
            Ok(v) => {
                *a = v;
                dirty = true;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if ready {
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
    worker: Option<(Sender<Update>, Receiver<Event>)>,
    last: Option<(Option<usize>, u64, bool, u64, u64)>,
    revision: u64,
    photo: Option<Receiver<egui::ColorImage>>,
    pub profile: Option<Account>,
    pub avatar: Option<egui::TextureHandle>,
    pub state: State,
}
impl Presence {
    fn receive(&mut self, event: Event, ctx: &egui::Context) {
        match event {
            Event::Ready(user) => {
                self.state = State::Sending;
                self.avatar = None;
                self.photo = None;
                if !cfg!(test) {
                    let url = user.avatar_url.clone();
                    let wake = ctx.clone();
                    let (tx, rx) = mpsc::channel();
                    self.photo = Some(rx);
                    std::thread::spawn(move || {
                        if let Some(img) = avatar(&url) {
                            let _ = tx.send(img);
                        }
                        wake.request_repaint();
                    });
                }
                self.profile = Some(user);
            }
            Event::Offline => {
                self.state = State::Offline;
                self.profile = None;
                self.avatar = None;
                self.photo = None;
            }
            Event::Reply(id, state) if id == self.revision && self.profile.is_some() => {
                self.state = state;
            }
            _ => {}
        }
    }
    pub fn sync(&mut self, db: &Library, s: &Status, ctx: &egui::Context) {
        if !db.discord || cfg!(test) {
            *self = Self::default();
            return;
        }
        if self.worker.is_none() {
            let (tx, rx) = mpsc::channel();
            let (send, recv) = mpsc::channel();
            let wake = ctx.clone();
            self.worker = Some((tx, recv));
            std::thread::spawn(move || {
                let notify = |event: Event| {
                    let _ = send.send(event);
                    wake.request_repaint();
                };
                let Ok(mut a) = rx.recv() else { return };
                loop {
                    if let Ok(false) = session(&rx, &mut a, &notify) {
                        break;
                    }
                    notify(Event::Offline);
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
        while let Ok(event) = self.worker.as_ref().unwrap().1.try_recv() {
            self.receive(event, ctx);
        }
        if let Some(rx) = &self.photo {
            match rx.try_recv() {
                Ok(img) => {
                    self.avatar = Some(ctx.load_texture("discord-avatar", img, Default::default()));
                    self.photo = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.photo = None,
                Err(_) => {}
            }
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let active = !db.discord_muted && s.playing && !s.loading && s.error.is_none();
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
            self.revision = self.revision.wrapping_add(1);
            if self.profile.is_some() {
                self.state = State::Sending;
            }
            let tx = &self.worker.as_ref().unwrap().0;
            let _ = tx.send((self.revision, activity(db, s, now)));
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

#[test]
fn account_and_photo_use_the_desktop_identity() {
    let u = json!({"id":"123","username":"luna","global_name":"Luna","avatar":"a_1234567890abcdef1234567890abcdef"});
    let p = account(&u).unwrap();
    assert_eq!(p.name, "Luna");
    assert_eq!(p.username, "luna");
    assert_eq!(
        p.avatar_url,
        "https://cdn.discordapp.com/avatars/123/a_1234567890abcdef1234567890abcdef.png?size=128"
    );
    let invalid = json!({"id":"42","username":"ana","avatar":"../invalid"});
    let p = account(&invalid).unwrap();
    assert_eq!(p.name, "ana");
    assert_eq!(
        p.avatar_url,
        "https://cdn.discordapp.com/embed/avatars/0.png"
    );
    assert!(account(&json!({"username":"missing"})).is_none());
}

#[test]
fn old_responses_cannot_confirm_a_new_track() {
    let mut v = json!({"cmd":"SET_ACTIVITY","nonce":"1","data":{}});
    assert_eq!(reply(&v, "2", false), None);
    assert_eq!(reply(&v, "1", false), Some(State::Accepted));
    assert_eq!(reply(&v, "1", true), Some(State::Hidden));
    v["evt"] = "ERROR".into();
    assert_eq!(reply(&v, "1", false), Some(State::Rejected));
    let ctx = egui::Context::default();
    let mut p = Presence::default();
    let user = account(&json!({"id":"42","username":"ana"})).unwrap();
    p.receive(Event::Ready(user), &ctx);
    p.revision = 2;
    p.receive(Event::Reply(1, State::Accepted), &ctx);
    assert_eq!(p.state, State::Sending);
    p.receive(Event::Reply(2, State::Accepted), &ctx);
    assert_eq!(p.state, State::Accepted);
    p.receive(Event::Offline, &ctx);
    p.receive(Event::Reply(2, State::Accepted), &ctx);
    assert!(p.profile.is_none() && p.avatar.is_none());
    assert_eq!(p.state, State::Offline);
}

#[test]
fn linked_account_can_keep_music_private() {
    let mut db: Library = serde_json::from_str(r#"{"discord":true}"#).unwrap();
    assert!(db.discord && !db.discord_muted);
    let s = Status {
        playing: true,
        live: Some("My station".into()),
        ..Default::default()
    };
    assert_eq!(activity(&db, &s, 5)["details"], "My station");
    db.discord_muted = true;
    assert!(activity(&db, &s, 5).is_null());
    let saved = serde_json::to_string(&db).unwrap();
    let loaded: Library = serde_json::from_str(&saved).unwrap();
    assert!(loaded.discord && loaded.discord_muted);
}
