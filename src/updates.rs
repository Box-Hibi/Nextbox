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
fn request(path: &str, token: &str, accept: &str) -> Fallible<ureq::Response> {
    let agent = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(native_tls::TlsConnector::new()?))
        .redirects(0)
        .timeout(Duration::from_secs(30))
        .build();
    let r = agent
        .get(&format!("{API}/{path}"))
        .set("User-Agent", "Nextbox-Windows")
        .set("Accept", accept)
        .set("Authorization", &format!("Bearer {token}"))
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
fn check(token: &str) -> Fallible<Option<Release>> {
    let mut s = String::new();
    request(
        "contents/windows.sig?ref=signed-windows",
        token,
        "application/vnd.github.raw+json",
    )?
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
fn install(r: Release, token: &str, progress: &AtomicU8) -> Fallible<()> {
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
        let zip = dir.join("Nextbox.zip");
        let resp = request(
            &format!("releases/assets/{}", r.asset),
            token,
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
            include_str!("../scripts/install.ps1"),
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
    token: String,
    draft: String,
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
fn path() -> Option<PathBuf> {
    library::location().map(|p| p.with_file_name("github.dat"))
}
impl Updates {
    pub(crate) fn needs_access(&self) -> bool {
        self.token.is_empty()
    }
    pub(crate) fn status_label(&self) -> &'static str {
        if self.applying {
            "Instalando actualización…"
        } else if self.work.is_some() {
            "Buscando actualizaciones…"
        } else if self.token.is_empty() {
            "Beta privada sin vincular"
        } else if self.failed {
            "No se pudo comprobar la versión"
        } else if self.ready.is_some() {
            "Actualización disponible"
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
        if self.work.is_some() || self.token.is_empty() {
            return;
        }
        if apply && self.ready.is_none() {
            return;
        }
        self.failed = false;
        self.applying = apply;
        self.progress.store(0, Ordering::Relaxed);
        let progress = self.progress.clone();
        let token = self.token.clone();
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
                Some(r) => install(r, &token, &progress).map(|_| Outcome::Installed),
                None => check(&token).map(Outcome::Checked),
            };
            let _ = tx.send(result.unwrap_or(Outcome::Failed));
            ctx.request_repaint();
        });
    }
    pub fn poll(&mut self, ctx: &Context) {
        if cfg!(test) {
            return;
        }
        if self.last.is_none() {
            self.token = path()
                .and_then(|p| vault::read(&p).ok())
                .and_then(|v| String::from_utf8(v).ok())
                .unwrap_or_default();
            self.last = Some(Instant::now());
            self.draft = self.token.clone();
            self.run(ctx, false)
        }
        if !self.token.is_empty() {
            if self.last.is_some_and(|t| t.elapsed().as_secs() > 14400) {
                self.run(ctx, false)
            }
            ctx.request_repaint_after(
                Duration::from_secs(14401)
                    .saturating_sub(self.last.unwrap().elapsed())
                    .max(Duration::from_secs(1)),
            );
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
                    self.failed = true;
                    self.message =
                        "Revisa la conexión, el acceso privado y la firma del paquete.".into()
                }
            }
        }
    }
    pub fn settings(&mut self, ui: &mut Ui, ctx: &Context) {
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
                            "Configura el acceso para buscar versiones firmadas."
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
        if !self.token.is_empty()
            && self.work.is_none()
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
        ui.collapsing("Acceso a la beta privada", |ui| {
        ui.weak("Configura una vez el acceso de lectura a Box-Hibi/Nextbox. Windows lo guarda para las próximas versiones.");
        ui.add_enabled_ui(self.work.is_none(), |ui| {
            ui.add(TextEdit::singleline(&mut self.draft).password(true).desired_width(420.).hint_text("Token de GitHub"));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled_ui(!self.draft.trim().is_empty(), |ui| {
                        view::prefs::action(
                            ui,
                            egui_phosphor::regular::CHECK,
                            "Guardar y buscar",
                            true,
                        )
                    })
                    .inner
                {
                    let candidate=self.draft.trim().to_owned();
                    if path().is_some_and(|p| vault::save(&p, candidate.as_bytes()).is_ok()) {
                        self.token=candidate;
                        self.ready=None;
                        self.run(ctx, false)
                    } else {
                        self.message = "No se pudo proteger el acceso.".into()
                    }
                }
                if view::prefs::action(ui, egui_phosphor::regular::X, "Quitar acceso", false) {
                    if let Some(p) = path() {
                        if !p.exists() || fs::remove_file(p).is_ok() {
                            self.draft.clear();
                            self.token.clear();
                            self.ready = None;
                            self.message = "Acceso eliminado.".into()
                        } else {
                            self.message = "No se pudo borrar el acceso.".into()
                        }
                    }
                }
            });
        });
        });
    }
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
    assert_eq!(u.status_label(), "Beta privada sin vincular");
    u.token = "test".into();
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
