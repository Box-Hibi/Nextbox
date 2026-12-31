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
fn connect(cursor: &mut usize) -> io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut error = io::Error::from(io::ErrorKind::NotFound);
    for i in 0..10 {
        let n = (*cursor + i) % 10;
        // SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(0x00110000)
            .open(format!(r"\\.\pipe\discord-ipc-{n}"))
        {
            Ok(f) => {
                *cursor = (n + 1) % 10;
                return Ok(f);
            }
            Err(e) if e.kind() != io::ErrorKind::NotFound => error = e,
            Err(_) => {}
        }
    }
    Err(error)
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
fn connect(_: &mut usize) -> io::Result<std::fs::File> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
fn available(_: &std::fs::File) -> io::Result<usize> {
    Err(io::ErrorKind::Unsupported.into())
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Account {
    id: u64,
    pub name: String,
    pub username: String,
    avatar_url: String,
}
pub(crate) fn account(u: &Value) -> Option<Account> {
    let id = u["id"].as_u64().or_else(|| u["id"].as_str()?.parse::<u64>().ok())?;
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
        id,
        name,
        username,
        avatar_url,
    })
}
fn avatar(url: &str) -> Option<(egui::ColorImage, Vec<u8>)> {
    if !url.starts_with("https://cdn.discordapp.com/") { return None; }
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
    Some((crate::library::decode(&bytes, 128)?, bytes))
}

// Store only display data from READY, never credentials, RPC frames or tokens.
fn cache_path() -> Option<std::path::PathBuf> {
    if cfg!(test) { return None; }
    Some(crate::library::location()?.with_file_name("discord-profile.dat"))
}
fn save_profile(path: &std::path::Path, user: &Account, png: &[u8]) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(user)?;
    bytes.push(b'\n');
    bytes.extend_from_slice(png);
    crate::vault::save(path, &bytes)
}
fn load_profile(path: &std::path::Path) -> Option<(Account, Vec<u8>)> {
    if std::fs::metadata(path).ok()?.len() > 600_000 { return None; }
    let bytes = crate::vault::read(path).ok()?;
    let end = bytes.iter().position(|&b| b == b'\n')?;
    let user = serde_json::from_slice(&bytes[..end]).ok()?;
    Some((user, bytes[end+1..].to_vec()))
}
fn problem(e: &io::Error) -> &'static str {
    match e.kind() {
        io::ErrorKind::NotFound => "Abre Discord de escritorio e inicia sesión.",
        io::ErrorKind::PermissionDenied => "Abre ambas aplicaciones sin permisos de administrador.",
        io::ErrorKind::TimedOut => "Discord no respondió. Comprueba tu sesión.",
        io::ErrorKind::InvalidData => "Discord no confirmó una cuenta. Inicia sesión en Discord.",
        io::ErrorKind::InvalidInput => "Discord rechazó el identificador de Nextbox.",
        _ if e.raw_os_error() == Some(231) => "Discord está ocupado. Se reintentará automáticamente.",
        _ => "Se perdió la conexión con Discord. Reintentando…",
    }
}
fn rejection(value: &Value) -> io::Error {
    let code = value["code"].as_i64().or_else(|| value["data"]["code"].as_i64());
    let message = value["message"].as_str().or_else(|| value["data"]["message"].as_str()).unwrap_or_default().to_ascii_lowercase();
    if code == Some(4000) || message.contains("client id") || message.contains("client_id") {
        io::ErrorKind::InvalidInput.into()
    } else {
        io::ErrorKind::InvalidData.into()
    }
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
    Offline(&'static str),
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

fn session(mut f: std::fs::File, rx: &Receiver<Update>, a: &mut Update, notify: &impl Fn(Event)) -> io::Result<bool> {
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
                if op == 2 {
                    return Err(rejection(&serde_json::from_slice(&body).unwrap_or(Value::Null)));
                }
                if op != 1 { return Err(io::ErrorKind::InvalidData.into()); }
                let v: Value = serde_json::from_slice(&body)?;
                if !ready && v["evt"] == "ERROR" { return Err(rejection(&v)); }
                if v["evt"] == "READY" || (ready && v["evt"] == "CURRENT_USER_UPDATE") {
                    let profile = account(&v["data"]["user"]).or_else(|| account(&v["data"])).ok_or(io::ErrorKind::InvalidData)?;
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
    photo: Option<Receiver<(egui::ColorImage, Vec<u8>)>>,
    retry_photo: Option<Instant>,
    png: Vec<u8>,
    pub reason: Option<&'static str>,
    pub profile: Option<Account>,
    pub avatar: Option<egui::TextureHandle>,
    pub state: State,
}
impl Presence {
    pub fn online(&self) -> bool {
        self.profile.is_some() && !matches!(self.state, State::Offline | State::Connecting)
    }
    pub fn retry(&mut self) {
        self.worker = None;
        self.last = None;
        self.reason = None;
        self.state = State::Connecting;
    }
    pub fn unlink(&mut self) {
        *self = Self::default();
        if let Some(path) = cache_path() {
            let _ = std::fs::remove_file(path.with_extension("pending"));
            let _ = std::fs::remove_file(path);
        }
    }
    fn persist(&self) {
        if let (Some(path), Some(profile)) = (cache_path(), self.profile.as_ref()) {
            let _ = save_profile(&path, profile, &self.png);
        }
    }
    fn request_avatar(&mut self, ctx: &egui::Context) {
        if cfg!(test) || !self.online() || self.avatar.is_some() || self.photo.is_some() { return; }
        if let Some(next) = self.retry_photo {
            if next > Instant::now() {
                ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
                return;
            }
        }
        let url = self.profile.as_ref().unwrap().avatar_url.clone();
        let wake = ctx.clone();
        let (tx,rx) = mpsc::channel();
        self.photo = Some(rx);
        self.retry_photo = None;
        std::thread::spawn(move || {
            if let Some(img) = avatar(&url) { let _ = tx.send(img); }
            drop(tx);
            wake.request_repaint();
        });
    }
    fn receive(&mut self, event: Event, ctx: &egui::Context) {
        match event {
            Event::Ready(user) => {
                self.state = State::Sending;
                self.reason = None;
                if self.profile.as_ref() != Some(&user) {
                    if !self.profile.as_ref().is_some_and(|p| p.id == user.id && p.avatar_url == user.avatar_url) {
                        self.avatar = None;
                        self.photo = None;
                        self.png.clear();
                        self.retry_photo = None;
                    }
                    self.profile = Some(user);
                    self.persist();
                }
                self.request_avatar(ctx);
            }
            Event::Offline(reason) => {
                self.state = State::Offline;
                self.reason = Some(reason);
            }
            Event::Reply(id, state) if id == self.revision && self.online() => {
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
            if self.profile.is_none() {
                if let Some((user, bytes)) = cache_path().and_then(|path| load_profile(&path)) {
                    self.profile = Some(user);
                    if let Some(img) = crate::library::decode(&bytes, 128) {
                        self.avatar = Some(ctx.load_texture("discord-avatar",img,Default::default()));
                        self.png = bytes;
                    }
                }
            }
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
                let mut cursor = 0;
                loop {
                    let reason = match connect(&mut cursor).and_then(|f| session(f, &rx, &mut a, &notify)) {
                        Ok(false) => break,
                        Err(err) => problem(&err),
                        Ok(true) => "Discord cerró la conexión. Reintentando…",
                    };
                    notify(Event::Offline(reason));
                    let end = Instant::now() + Duration::from_secs(4);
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
                Ok((img, bytes)) => {
                    self.avatar = Some(ctx.load_texture("discord-avatar", img, Default::default()));
                    self.photo = None;
                    self.png = bytes;
                    self.persist();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.photo = None;
                    self.retry_photo = Some(Instant::now() + Duration::from_secs(30));
                },
                Err(_) => {}
            }
        }
        self.request_avatar(ctx);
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
            if self.online() {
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
    p.receive(Event::Offline("offline"), &ctx);
    p.receive(Event::Reply(2, State::Accepted), &ctx);
    assert_eq!(p.profile.as_ref().unwrap().username, "ana");
    assert!(!p.online());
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

#[test]
fn cached_identity_is_offline_and_cannot_leak_between_accounts() {
    let ctx = egui::Context::default();
    let a = account(&json!({"id":"13","username":"uno","global_name":"Primer perfil"})).unwrap();
    let b = account(&json!({"id":14,"username":"dos"})).unwrap();
    let file = std::env::temp_dir().join(format!("profile-{}.dat",fastrand::u64(..)));
    let png = include_bytes!("../assets/discord.png");
    save_profile(&file, &a, png).unwrap();
    let (user, bytes) = load_profile(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!((user.clone(), bytes.as_slice()), (a.clone(), png.as_slice()));
    let mut p = Presence::default();
    p.profile = Some(user);
    p.png = bytes;
    p.avatar = Some(ctx.load_texture("cached", crate::library::decode(&p.png,128).unwrap(), Default::default()));
    assert!(!p.online());
    p.receive(Event::Ready(a), &ctx);
    assert!(p.online() && p.avatar.is_some());
    p.receive(Event::Offline("closed"), &ctx);
    assert!(!p.online() && p.avatar.is_some());
    p.receive(Event::Ready(b), &ctx);
    assert_eq!(p.profile.as_ref().unwrap().username,"dos");
    assert!(p.png.is_empty() && p.avatar.is_none());
    p.unlink();
    assert!(!p.online() && p.profile.is_none());
}

#[test]
fn handshake_failure_is_distinct_from_an_absent_client() {
    let error = rejection(&json!({"code":4000,"message":"Invalid client ID"}));
    assert!(problem(&error).contains("identificador"));
    assert_ne!(problem(&error), problem(&io::ErrorKind::NotFound.into()));
}

#[cfg(all(test, windows))]
#[test]
fn desktop_ipc_handshake_over_windows_pipe() {
    use std::{ffi::c_void, os::windows::io::FromRawHandle, os::windows::fs::OpenOptionsExt};
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateNamedPipeW(name: *const u16, access: u32, mode: u32,
            instances: u32, out_size: u32, in_size: u32, timeout: u32,
            security: *const c_void) -> *mut c_void;
    }
    // Local, single-instance duplex byte pipe. No live Discord session required.
    let name = format!(r"\\.\pipe\nextbox-test-{}", fastrand::u64(..));
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let handle = unsafe { CreateNamedPipeW(wide.as_ptr(), 3, 8, 1, 8192, 8192, 1000, std::ptr::null()) };
    assert_ne!(handle as isize, -1);
    let mut desktop = unsafe { std::fs::File::from_raw_handle(handle) };
    let client = std::fs::OpenOptions::new().read(true).write(true)
        .custom_flags(0x00110000).open(&name).unwrap();
    let (tx, rx) = mpsc::channel();
    let (events, responses) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        session(client, &rx, &mut (7, Value::Null), &|e| { let _ = events.send(e); })
    });
    let read = |pipe: &mut std::fs::File| {
        let start = Instant::now();
        let mut bytes = Vec::new();
        loop {
            assert!(start.elapsed() < Duration::from_secs(6), "IPC timeout");
            let n = available(pipe).unwrap();
            if n == 0 { std::thread::sleep(Duration::from_millis(10)); continue; }
            let mut b = vec![0; n];
            pipe.read_exact(&mut b).unwrap();
            bytes.extend_from_slice(&b);
            if let Some((op, data)) = unpack(&mut bytes).unwrap() {
                return (op, serde_json::from_slice::<Value>(&data).unwrap());
            }
        }
    };
    let (op, hello) = read(&mut desktop);
    assert_eq!((op, hello), (0, json!({"v":1,"client_id":APP})));
    let ready = json!({"evt":"READY","cmd":"DISPATCH","data":{"v":1,"user":{
        "id":"777","username":"prueba","global_name":"Perfil de prueba","avatar":"0123456789abcdef0123456789abcdef"
    }}});
    frame(&mut desktop,1,ready.to_string().as_bytes()).unwrap();
    let Event::Ready(user) = responses.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!("no profile"); };
    assert_eq!(user.name,"Perfil de prueba");
    assert!(user.avatar_url.starts_with("https://cdn.discordapp.com/avatars/777/"));
    let (op, update) = read(&mut desktop);
    assert_eq!(op, 1);
    assert_eq!(update["cmd"], "SET_ACTIVITY");
    let response = json!({"cmd":"SET_ACTIVITY","nonce":update["nonce"],"data":null});
    frame(&mut desktop,1,response.to_string().as_bytes()).unwrap();
    assert!(matches!(responses.recv_timeout(Duration::from_secs(5)),Ok(Event::Reply(7,State::Hidden))));
    drop(tx);
    assert!(!worker.join().unwrap().unwrap());
}
