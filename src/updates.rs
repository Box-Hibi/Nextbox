//! Validate a detached signature over version, GitHub asset id, size and SHA256.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use ring::{digest, signature};
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};
use std::{
    fs,
    io::{Read, Write},
};
const API: &str = "https://api.github.com/repos/Box-Hibi/Nextbox";
const PUBLIC: &str = include_str!("../assets/actualizaciones.pub");
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;
#[derive(serde::Deserialize, Clone)]
struct Release {
    version: String,
    asset: u64,
    bytes: u64,
    sha256: String,
}
fn version(v: &str) -> Option<[u32; 3]> {
    v.split('.')
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()
        .ok()?
        .try_into()
        .ok()
}
fn verify(body: &str, key: &[u8]) -> Fallible<Release> {
    let (signature, manifest) = body.trim().split_once('\n').ok_or("manifest")?;
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(manifest.as_bytes(), &STANDARD.decode(signature.trim())?)
        .map_err(|_| "signature")?;
    let release: Release = serde_json::from_str(manifest)?;
    if version(&release.version).is_none()
        || release.asset == 0
        || release.bytes == 0
        || release.bytes > 400_000_000
        || release.sha256.len() != 64
        || !release.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("metadata".into());
    }
    Ok(release)
}
fn request(path: &str, accept: &str) -> Fallible<ureq::Response> {
    let agent = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(native_tls::TlsConnector::new()?))
        .redirects(0)
        .timeout(Duration::from_secs(30))
        .build();
    let r = agent
        .get(&format!("{API}/{path}"))
        .set("User-Agent", "Nextbox-Windows")
        .set("Accept", accept)
        .call()?;
    if r.status() == 200 {
        return Ok(r);
    }
    if r.status() != 302 || !path.starts_with("releases/assets/") {
        return Err("redirect".into());
    }
    let url = url::Url::parse(r.header("Location").ok_or("location")?)?;
    if url.scheme() != "https"
        || !matches!(
            url.domain(),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        )
    {
        return Err("origin".into());
    }
    let download = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(native_tls::TlsConnector::new()?))
        .redirects(0)
        .timeout(Duration::from_secs(300))
        .build();
    Ok(download
        .get(url.as_str())
        .set("User-Agent", "Nextbox-Windows")
        .call()?)
}
fn check() -> Fallible<Option<Release>> {
    let mut s = String::new();
    ureq::AgentBuilder::new()
        .tls_connector(Arc::new(native_tls::TlsConnector::new()?))
        .redirects(0)
        .timeout(Duration::from_secs(15))
        .build()
        .get(if cfg!(feature="portable") {
            "https://raw.githubusercontent.com/Box-Hibi/Nextbox/signed-windows/portable.sig"
        } else {
            "https://raw.githubusercontent.com/Box-Hibi/Nextbox/signed-windows/windows.sig"
        })
        .set("User-Agent", "Nextbox-Windows")
        .set("Cache-Control", "no-cache")
        .call()?
        .into_reader()
        .take(4097)
        .read_to_string(&mut s)?;
    if s.len() > 4096 {
        return Err("size".into());
    }
    let release = verify(&s, &STANDARD.decode(PUBLIC.trim())?)?;
    Ok((version(&release.version) > version(env!("CARGO_PKG_VERSION"))).then_some(release))
}
fn download(
    mut src: impl Read,
    mut dst: impl Write,
    manifest: &Release,
    progress: &AtomicU8,
) -> Fallible<()> {
    let mut hash = digest::Context::new(&digest::SHA256);
    let mut buf = [0; 65536];
    let mut count = 0;
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > manifest.bytes {
            return Err("length".into());
        }
        hash.update(&buf[..n]);
        dst.write_all(&buf[..n])?;
        progress.store(
            ((count * 100 / manifest.bytes).min(99)) as u8,
            Ordering::Relaxed,
        );
    }
    let actual: String = hash
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if count != manifest.bytes || !actual.eq_ignore_ascii_case(&manifest.sha256) {
        return Err("digest".into());
    }
    dst.flush()?;
    progress.store(100, Ordering::Relaxed);
    Ok(())
}
fn install(r: Release, progress: &AtomicU8) -> Fallible<()> {
    if !cfg!(windows) {
        return Err("platform".into());
    }
    let current = std::env::current_exe()?;
    let dir = current
        .parent()
        .ok_or("dir")?
        .join(format!(".nextbox-{:016x}", fastrand::u64(..)));
    fs::create_dir(&dir)?;
    let task = || -> Fallible<()> {
        let zip = dir.join(if cfg!(feature="portable") { "Nextbox.exe" } else { "Nextbox.zip" });
        let resp = request(
            &format!("releases/assets/{}", r.asset),
            "application/octet-stream",
        )?;
        download(resp.into_reader(), fs::File::create(&zip)?, &r, progress)?;
        let shell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("windows")?)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let mut p = std::process::Command::new(shell);
        p.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            if cfg!(feature="portable") {
                include_str!("../scripts/update-portable.ps1")
            } else {
                include_str!("../scripts/install.ps1")
            },
        ])
        .env("NB_PID", std::process::id().to_string())
        .env("NB_EXE", current)
        .env("NB_DIR", &dir)
        .env("NB_HASH", r.sha256);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            p.creation_flags(0x08000000);
        }
        p.spawn()?;
        Ok(())
    };
    let result = task();
    if result.is_err() {
        let _ = fs::remove_dir_all(dir);
    }
    result
}
#[derive(Default)]
pub struct Updates {
    pub exit: bool,
    pub notify: bool,
    progress: Arc<AtomicU8>,
    applying: bool,
    failed: bool,
    checked: bool,
    ready: Option<Release>,
    message: String,
    last: Option<Instant>,
    work: Option<Receiver<Outcome>>,
}
enum Outcome {
    Checked(Option<Release>),
    Installed,
    Failed,
}
const INTERVAL: Duration = Duration::from_secs(4 * 3600);
const RETRY: Duration = Duration::from_secs(15 * 60);
impl Updates {
    fn due_in(&self, now: Instant) -> Duration {
        let period = if self.failed { RETRY } else { INTERVAL };
        self.last.map_or(Duration::ZERO, |last| {
            period.saturating_sub(now.saturating_duration_since(last))
        })
    }
    pub(crate) fn check_on_open(&mut self, ctx: &Context) {
        let due = self.last.is_none_or(|t| t.elapsed().as_secs() >= 60);
        if due && self.ready.is_none() && !self.exit {
            self.run(ctx, false);
        }
    }
    pub(crate) fn retry(&mut self, ctx: &Context) {
        self.run(ctx, false);
    }
    pub(crate) fn status_label(&self) -> &'static str {
        if self.applying {
            "Instalando actualización…"
        } else if self.work.is_some() {
            "Buscando actualizaciones…"
        } else if self.failed {
            "No se pudo comprobar la versión"
        } else if self.ready.is_some() {
            "Actualización disponible"
        } else if !self.checked {
            "Comprobación pendiente"
        } else {
            "Estás al día"
        }
    }
    pub fn failed(&self) -> bool {
        self.failed
    }
    pub fn available(&self) -> bool {
        self.ready.is_some()
    }
    pub fn prompt(&mut self, ui: &mut Ui, ctx: &Context) {
        let Some(release) = self.ready.as_ref() else {
            return;
        };
        if self.applying {
            let pct = self.progress.load(Ordering::Relaxed);
            ui.add(ProgressBar::new(pct as f32 / 100.).text(if pct == 100 {
                "Reiniciando…".to_string()
            } else {
                format!("Descargando · {pct} %")
            }));
            ctx.request_repaint_after(Duration::from_millis(200));
        } else if self.work.is_none() {
            ui.strong("Actualización disponible");
            ui.weak(format!(
                "Nextbox {} · Se reiniciará al instalar",
                release.version
            ));
            let label = String::from("Instalar");
            if view::prefs::action(ui, egui_phosphor::regular::DOWNLOAD_SIMPLE, &label, true) {
                self.run(ctx, true)
            }
        }
    }
    fn run(&mut self, ctx: &Context, apply: bool) {
        if self.work.is_some() {
            return;
        }
        if apply && self.ready.is_none() {
            return;
        }
        self.failed = false;
        self.applying = apply;
        self.progress.store(0, Ordering::Relaxed);
        let progress = self.progress.clone();
        let next = self.ready.clone().filter(|_| apply);
        self.last = Some(Instant::now());
        self.message = if apply {
            "Descargando y verificando…"
        } else {
            "Buscando una versión firmada…"
        }
        .into();
        let (tx, rx) = mpsc::channel();
        self.work = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = match next {
                Some(r) => install(r, &progress).map(|_| Outcome::Installed),
                None => check().map(Outcome::Checked),
            };
            let _ = tx.send(result.unwrap_or(Outcome::Failed));
            ctx.request_repaint();
        });
    }
    pub fn poll(&mut self, ctx: &Context) {
        if cfg!(test) || !env!("CARGO_PKG_VERSION_PRE").is_empty() {
            return;
        }
        if self.last.is_none() {
            // Retire only the legacy updater credential. Connect has its own vault.
            if let Some(file) = library::location().map(|p| p.with_file_name("github.dat")) {
                let _ = fs::remove_file(file);
            }
        }
        if self.work.is_none() && self.due_in(Instant::now()).is_zero() {
            self.run(ctx, false);
        }
        if let Some(result) = self.work.as_ref().and_then(|w| match w.try_recv() {
            Ok(v) => Some(v),
            Err(mpsc::TryRecvError::Disconnected) => Some(Outcome::Failed),
            _ => None,
        }) {
            self.applying = false;
            self.work = None;
            match result {
                Outcome::Checked(r) => {
                    self.checked = true;
                    self.notify = r.as_ref().is_some_and(|next| {
                        self.ready
                            .as_ref()
                            .is_none_or(|old| old.version != next.version)
                    });
                    self.ready = r;
                    self.message = if let Some(r) = &self.ready {
                        format!("Disponible · Nextbox {}", r.version)
                    } else {
                        "Tienes la versión actual.".into()
                    }
                }
                Outcome::Installed => self.exit = true,
                Outcome::Failed => {
                    self.last = Some(Instant::now());
                    self.failed = true;
                    self.message =
                        "No se pudo verificar la actualización. Volveremos a buscar en 15 minutos."
                            .into()
                }
            }
        }
        if self.work.is_none() && !self.exit {
            ctx.request_repaint_after(self.due_in(Instant::now()));
        }
    }
    pub fn settings(&mut self, ui: &mut Ui, ctx: &Context) {
        if !env!("CARGO_PKG_VERSION_PRE").is_empty() {
            ui.label("Connect 2 · versión de pruebas. Actualización oficial desactivada.");
            return;
        }
        ui.heading("Actualizaciones");
        Frame::new()
            .inner_margin(18)
            .fill(Color32::from_rgb(27, 47, 55))
            .corner_radius(16)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(egui_phosphor::regular::ARROWS_CLOCKWISE)
                            .size(36.)
                            .color(crate::view::accent()),
                    );
                    ui.add_space(8.);
                    ui.vertical(|ui| {
                        ui.strong(concat!(
                            "Nextbox para Windows  ·  ",
                            env!("CARGO_PKG_VERSION")
                        ));
                        ui.label(if self.message.is_empty() {
                            "Comprobando la versión instalada…"
                        } else {
                            self.message.as_str()
                        });
                    });
                });
                if self.work.is_some() {
                    ui.spinner();
                }
            });
        self.prompt(ui, ctx);
        if self.work.is_none()
            && view::prefs::action(
                ui,
                egui_phosphor::regular::ARROWS_CLOCKWISE,
                "Buscar actualizaciones",
                false,
            )
        {
            self.run(ctx, false);
        }
        ui.add_space(10.);
        ui.weak("Búsqueda automática al abrir Nextbox y cada 4 horas. Instala desde la campana cuando quieras reiniciar.");
    }
}
#[test]
fn schedule_without_credentials() {
    let mut u = Updates::default();
    let now = Instant::now();
    assert_eq!(u.due_in(now), Duration::ZERO);
    u.last = Some(now);
    assert_eq!(
        u.due_in(now + Duration::from_secs(10)),
        INTERVAL - Duration::from_secs(10)
    );
    assert!(u.due_in(now + INTERVAL).is_zero());
    u.failed = true;
    assert!(u.due_in(now + RETRY).is_zero());
}
#[test]
fn signed_update() {
    use ring::signature::KeyPair;
    let kp = signature::Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
    let key = kp.public_key().as_ref();
    let msg = r#"{"version":"1.2.3","asset":23,"bytes":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}"#;
    let body = format!(
        "{}\n{msg}",
        STANDARD.encode(kp.sign(msg.as_bytes()).as_ref())
    );
    let r = verify(&body, key).unwrap();
    assert!(verify(&body.replace("1.2.3", "9.2.3"), key).is_err());
    assert!(verify(&body, &STANDARD.decode(PUBLIC.trim()).unwrap()).is_err());
    let progress = AtomicU8::new(0);
    assert!(download(&b"abc"[..], Vec::new(), &r, &progress).is_ok());
    assert_eq!(progress.load(Ordering::Relaxed), 100);
    assert!(download(&b"abd"[..], Vec::new(), &r, &progress).is_err());
    assert!(download(&b"ab"[..], Vec::new(), &r, &progress).is_err());
    assert!(version("0.13.0") > version("0.9.1"));
}

#[test]
fn updates_require_a_completed_check() {
    let mut u = Updates::default();
    assert_eq!(u.status_label(), "Comprobación pendiente");
    u.work = Some(mpsc::channel().1);
    assert_eq!(u.status_label(), "Buscando actualizaciones…");
    u.work = None;
    u.failed = true;
    assert_ne!(u.status_label(), "Estás al día");
    u.failed = false;
    u.ready = Some(Release {
        version: "1.0.0".into(),
        asset: 1,
        bytes: 4,
        sha256: String::new(),
    });
    assert_eq!(u.status_label(), "Actualización disponible");
}
