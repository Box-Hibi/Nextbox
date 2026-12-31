// Metadata commands never open files. One explicitly approved local transfer per PC.
use super::*;
use ring::digest::{Context as Hasher, SHA256};
use server::Session;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
};
type R<T> = Result<T, &'static str>;
const CHUNK: usize = 49152;
const MAX: u64 = 536870912;
#[derive(Default)]
pub(super) struct Control {
    job: Option<Job>,
    received: Option<PathBuf>,
}
struct Job {
    serial: u64,
    label: String,
    size: u64,
    bytes: u64,
    allow: Option<bool>,
}
impl Control {
    pub fn clear(&mut self, serial: u64) {
        if self.job.as_ref().is_some_and(|j| j.serial == serial) {
            self.job = None
        }
    }
    pub fn take(&mut self) -> Option<PathBuf> {
        self.received.take()
    }
}
pub(super) fn settings(ui: &mut Ui, h: &mut Shared, ctx: &Context) {
    if let Some(j) = &mut h.files.job {
        ui.group(|ui| {
            ui.strong("Transferencia de audio local");
            ui.label(&j.label);
            ui.label(format!("{} de {} bytes", j.bytes, j.size));
            ui.add(egui::ProgressBar::new(j.bytes as f32 / j.size as f32).show_percentage());
            ui.horizontal_wrapped(|ui| {
                if j.allow.is_none() && ui.button("Autorizar este archivo").clicked() {
                    j.allow = Some(true)
                }
                if ui.button("Cancelar").clicked() {
                    j.allow = Some(false)
                }
            });
        });
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}
struct Active {
    file: Option<File>,
    temp: Option<PathBuf>,
    digest: Hasher,
    expected: Option<String>,
    id: String,
    done: u64,
    size: u64,
    last: Instant,
}
impl Drop for Active {
    fn drop(&mut self) {
        self.file.take();
        if let Some(p) = self.temp.take() {
            let _ = fs::remove_file(p);
        }
    }
}
fn ext(name: &str) -> R<String> {
    let suffix = name
        .rsplit_once('.')
        .ok_or("BAD_REQUEST")?
        .1
        .to_ascii_lowercase();
    if !matches!(
        suffix.as_str(),
        "wav" | "mp3" | "m4a" | "flac" | "ogg" | "opus" | "aac"
    ) {
        return Err("UNSUPPORTED_TRACK");
    }
    Ok(suffix)
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
#[derive(Default)]
pub(super) struct Transfer(Option<Active>);
impl Transfer {
    fn clear(&mut self, s: &Session) {
        self.0 = None;
        s.hub.lock().unwrap().files.clear(s.serial);
        s.ctx.request_repaint();
    }
    pub fn tick(&mut self, s: &Session) {
        if let Some(a) = &self.0 {
            let cancelled = s
                .hub
                .lock()
                .unwrap()
                .files
                .job
                .as_ref()
                .is_none_or(|j| j.serial != s.serial || j.allow != Some(true));
            if cancelled || a.last.elapsed().as_secs() > 60 {
                self.clear(s)
            }
        }
    }
    fn open(&mut self, s: &Session, key: &str, receive: bool, p: &Value) -> R<Value> {
        if self.0.is_some() {
            return Err("BUSY");
        }
        let mut path = None;
        let mut expected = None;
        let (name, size) = if receive {
            let name=p["name"].as_str().filter(|n|n.len()<=150&&!n.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))).ok_or("BAD_REQUEST")?;
            expected = Some(
                p["sha256"]
                    .as_str()
                    .filter(|n| n.len() == 64 && n.bytes().all(|c| c.is_ascii_hexdigit()))
                    .ok_or("BAD_REQUEST")?
                    .to_ascii_lowercase(),
            );
            (name.to_owned(), p["size"].as_u64().ok_or("BAD_REQUEST")?)
        } else {
            let reply = v2::dispatch(
                s,
                &json!({"version":2,"type":"command","action":"_local","payload":p}),
            )?;
            let file = PathBuf::from(reply["payload"]["path"].as_str().ok_or("NOT_FOUND")?);
            if !file.is_absolute() || file.to_string_lossy().starts_with(r"\\") {
                return Err("DENIED");
            }
            let meta = fs::symlink_metadata(&file).map_err(|_| "NOT_FOUND")?;
            if !meta.is_file() {
                return Err("DENIED");
            }
            let name = file
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("BAD_REQUEST")?
                .to_owned();
            path = Some(file);
            (name, meta.len())
        };
        let suffix = ext(&name)?;
        if !(1..=MAX).contains(&size) {
            return Err("LIMIT");
        }
        let folder = {
            let mut h = s.hub.lock().unwrap();
            if h.files.job.is_some() || h.files.received.is_some() {
                return Err("BUSY");
            }
            let phone = h.config.names.get(key).ok_or("DENIED")?;
            let label = if receive {
                format!("Recibir de {phone} · {name}")
            } else {
                format!("Enviar a {phone} · {}", path.as_ref().unwrap().display())
            };
            h.files.job = Some(Job {
                serial: s.serial,
                label,
                size,
                bytes: 0,
                allow: None,
            });
            h.path.with_file_name("Recibidos")
        };
        s.ctx.request_repaint();
        let start = std::time::SystemTime::now();
        loop {
            let h = s.hub.lock().unwrap();
            if !h.valid(s.serial)
                || s.stop.load(Relaxed)
                || !start.elapsed().is_ok_and(|d| d.as_secs() < 35)
            {
                return Err("DENIED");
            }
            let j = h
                .files
                .job
                .as_ref()
                .filter(|j| j.serial == s.serial)
                .ok_or("CANCELLED")?;
            match j.allow {
                Some(true) => break,
                Some(false) => return Err("DENIED"),
                None => (),
            }
            drop(h);
            thread::sleep(Duration::from_millis(100));
        }
        let id = secret();
        let mut temp = None;
        let file = if let Some(path) = path {
            File::open(path).map_err(|_| "STORAGE")?
        } else {
            fs::create_dir_all(&folder).map_err(|_| "STORAGE")?;
            let target = folder.join(format!("Nextbox-{}.{suffix}.part", &id[..24]));
            let f = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&target)
                .map_err(|_| "STORAGE")?;
            temp = Some(target);
            f
        };
        self.0 = Some(Active {
            file: Some(file),
            temp,
            digest: Hasher::new(&SHA256),
            expected,
            id: id.clone(),
            done: 0,
            size,
            last: Instant::now(),
        });
        Ok(json!({"transferId":id,"name":name,"size":size,"chunkSize":CHUNK}))
    }
    pub fn run(&mut self, s: &Session, key: &str, action: &str, p: &Value) -> R<Value> {
        if matches!(action, "fileOffer" | "fileGet") {
            let r = self.open(s, key, action == "fileOffer", p);
            if r.is_err() && self.0.is_none() {
                self.clear(s)
            }
            return r;
        }
        self.tick(s);
        let a = self
            .0
            .as_mut()
            .filter(|v| p["transferId"] == v.id)
            .ok_or("CANCELLED")?;
        if action == "fileCancel" {
            self.clear(s);
            return Ok(json!({}));
        }
        if action == "fileFinish" {
            if a.done != a.size {
                return Err("OFFSET");
            }
            let mut a = self.0.take().unwrap();
            let sum = hex(a.digest.clone().finish().as_ref());
            let mut h = s.hub.lock().unwrap();
            h.files.clear(s.serial);
            if !h.valid(s.serial) || s.stop.load(Relaxed) {
                return Err("CANCELLED");
            }
            if let Some(part) = &a.temp {
                if a.expected.as_ref() != Some(&sum) {
                    return Err("INTEGRITY");
                }
                a.file.take().unwrap().sync_all().map_err(|_| "STORAGE")?;
                let final_path = part.with_extension("");
                fs::rename(part, &final_path).map_err(|_| "STORAGE")?;
                a.temp = None;
                h.files.received = Some(final_path);
            }
            s.ctx.request_repaint();
            return Ok(json!({"sha256":sum,"size":a.size}));
        }
        if action != "fileChunk" {
            return Err("UNKNOWN_ACTION");
        }
        if p["offset"].as_u64() != Some(a.done) || a.done >= a.size {
            return Err("OFFSET");
        }
        let n = ((a.size - a.done) as usize).min(CHUNK);
        let mut out = json!({});
        let f = a.file.as_mut().ok_or("CANCELLED")?;
        let bytes = if a.temp.is_some() {
            let data = p["data"]
                .as_str()
                .filter(|s| s.len() <= 65536)
                .ok_or("LIMIT")?;
            let bytes = B64.decode(data).map_err(|_| "BAD_REQUEST")?;
            if bytes.is_empty() || bytes.len() > n {
                return Err("OFFSET");
            }
            if f.write_all(&bytes).is_err() {
                self.clear(s);
                return Err("STORAGE");
            }
            bytes
        } else {
            let mut bytes = vec![0; n];
            if f.read_exact(&mut bytes).is_err() {
                self.clear(s);
                return Err("STORAGE");
            }
            out["data"] = B64.encode(&bytes).into();
            bytes
        };
        a.digest.update(&bytes);
        a.done += bytes.len() as u64;
        a.last = Instant::now();
        if let Some(j) = &mut s.hub.lock().unwrap().files.job {
            j.bytes = a.done
        }
        out["offset"] = a.done.into();
        Ok(out)
    }
}

#[test]
fn file_approval_hash_cancel_and_cleanup() {
    let dir = std::env::temp_dir().join(format!("nb2-{}", secret()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Shared {
        config: Default::default(),
        path: dir.join("connect.dat"),
        active: Default::default(),
        window: None,
        pending: None,
        qr: None,
        files: Default::default(),
        state: String::new(),
        event: String::new(),
        diagnostic: String::new(),
        offers: Default::default(),
    };
    h.active.insert("test".into(), 42);
    h.config.names.insert("test".into(), "Android".into());
    let hub = Arc::new(Mutex::new(h));
    let s = Session {
        hub: hub.clone(),
        serial: 42,
        tx: mpsc::sync_channel(1).0,
        ctx: egui::Context::default(),
        stop: Default::default(),
    };
    let mut f = Transfer::default();
    let bytes = include_bytes!("../../fixtures/silence.mp4");
    let open = |f: &mut Transfer, sum: String, allow: bool| {
        let h = hub.clone();
        let handle = thread::spawn(move || {
            for _ in 0..100 {
                if let Some(j) = &mut h.lock().unwrap().files.job {
                    j.allow = Some(allow);
                    return;
                }
                thread::sleep(Duration::from_millis(10))
            }
            panic!("missing consent")
        });
        let r = f.run(
            &s,
            "test",
            "fileOffer",
            &json!({"name":"local.m4a","size":bytes.len(),"sha256":sum}),
        );
        handle.join().unwrap();
        r
    };
    assert_eq!(open(&mut f, hash(bytes), false).unwrap_err(), "DENIED");
    let id = open(&mut f, hash(bytes), true).unwrap();
    f.run(&s, "test", "fileCancel", &id).unwrap();
    for good in [false, true] {
        let id = open(
            &mut f,
            if good {
                hash(bytes)
            } else {
                hash(b"incorrect")
            },
            true,
        )
        .unwrap();
        let mut offset = 0;
        for chunk in bytes.chunks(1200) {
            let v=f.run(&s,"test","fileChunk",&json!({"transferId":id["transferId"],"offset":offset,"data":B64.encode(chunk)})).unwrap();
            offset += chunk.len();
            assert_eq!(v["offset"], offset);
        }
        let result = f.run(&s, "test", "fileFinish", &id);
        if !good {
            assert_eq!(result.unwrap_err(), "INTEGRITY");
            assert_eq!(fs::read_dir(dir.join("Recibidos")).unwrap().count(), 0);
        } else {
            assert_eq!(result.unwrap()["sha256"], hash(bytes));
            assert_eq!(
                fs::read(hub.lock().unwrap().files.take().unwrap()).unwrap(),
                bytes
            );
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
