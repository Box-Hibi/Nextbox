// Adapted from Box-Hibi/Nextbox-PC (HikibiBox), bc7509b1c1. GPL-3.0.
//! One lazy, persistent extractor supervised by Rust; IPC stays off the UI thread.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{mpsc, Mutex, OnceLock},
    time::{Duration, Instant},
};
static SERVICE: OnceLock<Mutex<Option<Worker>>> = OnceLock::new();
struct Worker {
    last: Instant,
    child: Child,
    input: ChildStdin,
    output: mpsc::Receiver<Result<Value, String>>,
    #[cfg(windows)]
    budget: crate::extractor_budget::Budget,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Worker {
    fn start(dir: &Path) -> Result<Self, String> {
        if !dir.join("python/python.exe").is_file() {
            return Err(
                "Falta el motor residente. Ejecuta scripts/motor.ps1 y empaqueta motor completo."
                    .into(),
            );
        }
        let mut command = Command::new(dir.join("python/python.exe"));
        command
            .arg("-B")
            .arg("-u")
            .arg(dir.join("extractor_worker.py"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000 | 0x00004000);
        }
        let mut child = command
            .spawn()
            .map_err(|_| "No se pudo iniciar el extractor residente.")?;
        #[cfg(windows)]
        let budget = match crate::extractor_budget::Budget::attach(&child, 0) {
            Some(b) => b,
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("No se pudo limitar el extractor residente.".into());
            }
        };
        let input = child.stdin.take().ok_or("Falta entrada del extractor")?;
        let stdout = child.stdout.take().ok_or("Falta salida del extractor")?;
        let (tx, output) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut bytes = Vec::new();
                let read = reader.by_ref().take(131_074).read_until(b'\n', &mut bytes);
                let result = match read {
                    Ok(0) => break,
                    Ok(_) if bytes.len() <= 131_073 && bytes.last() == Some(&b'\n') => {
                        serde_json::from_slice(&bytes).map_err(|_| "Respuesta invalida".to_string())
                    }
                    _ => Err("Respuesta del extractor demasiado grande o incompleta".into()),
                };
                let failed = result.is_err();
                if tx.send(result).is_err() || failed {
                    break;
                }
            }
        });
        Ok(Self {
            last: Instant::now(),
            child,
            input,
            output,
            #[cfg(windows)]
            budget,
        })
    }
}

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
static FOREGROUND: AtomicUsize = AtomicUsize::new(0);
struct Priority(u8);
impl Drop for Priority {
    fn drop(&mut self) {
        if self.0 == 0 {
            FOREGROUND.fetch_sub(1, Ordering::SeqCst);
        }
    }
}
pub fn foreground() -> bool {
    FOREGROUND.load(Ordering::SeqCst) > 0
}
fn service() -> &'static Mutex<Option<Worker>> {
    SERVICE.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(45));
            let Some(s) = SERVICE.get() else { return };
            if let Ok(mut guard) = s.try_lock() {
                if guard
                    .as_ref()
                    .is_some_and(|w| w.last.elapsed() >= Duration::from_secs(90))
                {
                    *guard = None;
                }
            }
        });
        Mutex::new(None)
    })
}
pub fn prime() {
    std::thread::spawn(|| {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let Some(dir) = exe.parent() else { return };
        if let Ok(mut state) = service().try_lock() {
            if state.is_none() && !foreground() {
                *state = Worker::start(&dir.join("motor")).ok();
            }
        }
    });
}
pub fn request(
    dir: &Path,
    id: &str,
    mode: &str,
    cancel: &AtomicBool,
    promoted: Option<&AtomicBool>,
    until: Option<Instant>,
) -> Result<crate::stream::MediaLink, &'static str> {
    use crate::stream::{permitted, FORMAT, MISSING, OFFLINE, UNAVAILABLE};
    if !crate::catalog::valid_id(id) {
        return Err(UNAVAILABLE);
    }
    static VIDEO_WAITING: AtomicUsize = AtomicUsize::new(0);
    struct Waiting(bool);
    impl Drop for Waiting {
        fn drop(&mut self) {
            if self.0 {
                VIDEO_WAITING.fetch_sub(1, Ordering::Relaxed);
            }
        }
    }
    let _waiting = Waiting(mode.starts_with("video"));
    if _waiting.0 {
        VIDEO_WAITING.fetch_add(1, Ordering::Relaxed);
    }
    let budget = Duration::from_secs(if mode.starts_with("video") {
        12
    } else if mode == "offline" {
        45
    } else {
        18
    });
    let budget = until.map_or(budget, |end| {
        budget.min(end.saturating_duration_since(Instant::now()))
    });
    if budget.is_zero() {
        return Err(OFFLINE);
    }
    let mut priority = match mode {
        "warm" | "offline" => 2,
        "video" | "video480" | "video720" | "video1080" => 1,
        _ => 0,
    };
    if priority == 0 {
        FOREGROUND.fetch_add(1, Ordering::SeqCst);
    }
    let mut _request = Priority(priority);
    let kind = match mode {
        "video" | "video480" | "video720" | "video1080" | "offline" | "m4a" | "opus" => mode,
        _ => "audio",
    };
    let state = service();
    let start = Instant::now();
    let mut promote = |priority: &mut u8| {
        if *priority == 2 && promoted.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            FOREGROUND.fetch_add(1, Ordering::SeqCst);
            _request.0 = 0;
            *priority = 0;
            return true;
        }
        false
    };
    let mut guard = loop {
        promote(&mut priority);
        if cancel.load(Ordering::Relaxed) || start.elapsed() > budget {
            return Err(OFFLINE);
        }
        if priority == 0
            || (!foreground() && (priority == 1 || VIDEO_WAITING.load(Ordering::Relaxed) == 0))
        {
            match state.try_lock() {
                Ok(g) => break g,
                Err(std::sync::TryLockError::WouldBlock) => {}
                Err(_) => return Err(MISSING),
            }
        }
        std::thread::sleep(Duration::from_millis(35));
    };
    if guard.is_none() {
        *guard = Some(Worker::start(dir).map_err(|_| MISSING)?);
    }
    let worker = guard.as_mut().unwrap();
    worker.last = Instant::now();
    #[cfg(windows)]
    worker.budget.set_priority(priority);
    let payload = json!({"target":format!("https://www.youtube.com/watch?v={id}"),"mode":kind})
        .to_string()
        + "\n";
    if worker
        .input
        .write_all(payload.as_bytes())
        .and_then(|_| worker.input.flush())
        .is_err()
    {
        *guard = None;
        return Err(OFFLINE);
    }
    loop {
        if promote(&mut priority) {
            #[cfg(windows)]
            guard.as_ref().unwrap().budget.set_priority(priority);
        }
        if cancel.load(Ordering::Relaxed)
            || (priority > 0 && foreground())
            || (priority == 2 && mode == "warm" && VIDEO_WAITING.load(Ordering::Relaxed) > 0)
            || start.elapsed() > budget
        {
            *guard = None;
            return Err(OFFLINE);
        }
        match guard
            .as_ref()
            .unwrap()
            .output
            .recv_timeout(Duration::from_millis(32))
        {
            Ok(Ok(v)) => {
                if v["ok"] != true {
                    return Err(match v["reason"].as_str() {
                        Some("restricted") => crate::stream::RESTRICTED,
                        Some("login") => crate::stream::LOGIN,
                        Some("rate") => crate::stream::RATE,
                        Some("denied") => crate::stream::DENIED,
                        _ => UNAVAILABLE,
                    });
                }
                if v["data"]["id"] != id {
                    return Err(UNAVAILABLE);
                }
                let url = v["data"]["url"]
                    .as_str()
                    .filter(|s| permitted(s))
                    .map(str::to_owned)
                    .ok_or(FORMAT)?;
                return Ok(crate::stream::MediaLink::new(url, &v["data"]["headers"])
                    .with_size(v["data"]["bytes"].as_u64()));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            _ => {
                *guard = None;
                return Err(OFFLINE);
            }
        }
    }
}
pub fn shutdown() {
    if let Some(service) = SERVICE.get() {
        if let Ok(mut worker) = service.try_lock() {
            *worker = None;
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn resident_process_is_reused_and_stopped() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dist/motor");
        if !dir.join("python/python.exe").is_file() && std::env::var_os("GITHUB_ACTIONS").is_none()
        {
            return;
        }
        let mut worker = Worker::start(&dir).expect("Run scripts/motor.ps1 first");
        let pid = worker.child.id();
        for _ in 0..2 {
            worker.input.write_all(b"{\"op\":\"ping\"}\n").unwrap();
            worker.input.flush().unwrap();
            let reply = worker
                .output
                .recv_timeout(Duration::from_secs(30))
                .unwrap()
                .unwrap();
            assert_eq!(reply["data"]["pid"].as_u64(), Some(pid as u64));
        }
        worker.child.kill().unwrap();
        worker.child.wait().unwrap();
        assert!(worker.output.recv_timeout(Duration::from_secs(3)).is_err());
        drop(worker);
        let mut restarted = Worker::start(&dir).unwrap();
        restarted.input.write_all(b"{\"op\":\"ping\"}\n").unwrap();
        restarted.input.flush().unwrap();
        assert_eq!(
            restarted
                .output
                .recv_timeout(Duration::from_secs(30))
                .unwrap()
                .unwrap()["ok"],
            true
        );
    }
}
