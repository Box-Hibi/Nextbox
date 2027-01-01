use super::*;
use std::{
    fs,
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
};

static WRITES: Mutex<()> = Mutex::new(());
static EPOCH: AtomicUsize = AtomicUsize::new(0);
pub fn generation() -> usize {
    EPOCH.load(Ordering::Acquire)
}
pub fn channel(id: &str) -> bool {
    id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
fn file(folder: &str, key: &str) -> Option<PathBuf> {
    let dir = library::location()?.with_file_name(folder);
    if dir.is_symlink() {
        return None;
    }
    Some(dir.join(format!("{key}.jpg")))
}
pub fn portrait(id: &str) -> Option<PathBuf> {
    if !channel(id) {
        return None;
    }
    file("portraits", id)
}
pub fn artwork(url: &str) -> Option<PathBuf> {
    if url.is_empty() {
        return None;
    }
    let key = url
        .rsplit_once("=w")
        .filter(|(_, s)| s.starts_with(|c: char| c.is_ascii_digit()))
        .map_or(url, |t| t.0);
    // Stable filename across sessions and thumbnail sizes.
    let id = key.bytes().fold(14695981039346656037u64, |v, b| {
        (v ^ u64::from(b)).wrapping_mul(1099511628211)
    });
    file("covers", &format!("{id:016x}"))
}
pub fn read(p: &Path, side: u32) -> Option<ColorImage> {
    if p.is_symlink() || fs::metadata(p).ok()?.len() > 2_000_000 {
        return None;
    }
    library::decode(&fs::read(p).ok()?, side)
}
pub fn save(p: &Path, img: &ColorImage, epoch: usize) -> std::io::Result<()> {
    let pixels: Vec<_> = img
        .pixels
        .iter()
        .flat_map(|v| [v.r(), v.g(), v.b()])
        .collect();
    let mut bytes = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 91)
        .encode(
            &pixels,
            img.width() as u32,
            img.height() as u32,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(std::io::Error::other)?;
    let _guard = WRITES.lock().unwrap();
    if epoch != generation() {
        return Ok(());
    }
    let dir = p.parent().unwrap();
    fs::create_dir_all(dir)?;
    let tmp = p.with_extension(format!("{}.tmp", fastrand::u64(..)));
    let write = || {
        use std::io::Write;
        fs::File::create_new(&tmp)?.write_all(&bytes)?;
        fs::rename(&tmp, p)
    };
    let result = write();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn scan(root: &Path, clear: bool) -> (usize, u64, usize) {
    let _lock = clear.then(|| WRITES.lock().unwrap());
    if clear {
        EPOCH.fetch_add(1, Ordering::AcqRel);
    }
    let (mut count, mut bytes, mut failed) = (0, 0, 0);
    for name in ["covers", "portraits"] {
        let dir = root.join(name);
        if dir.is_symlink() {
            continue;
        }
        let entries = match fs::read_dir(dir) {
            Ok(d) => d,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    failed += 1
                }
                continue;
            }
        };
        for item in entries.flatten() {
            let path = item.path();
            let key = path.file_stem().and_then(|x| x.to_str()).unwrap_or("");
            if path.extension().is_none_or(|s| s != "jpg")
                || !item.file_type().is_ok_and(|t| t.is_file())
                || !(if name == "covers" {
                    key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit())
                } else {
                    channel(key)
                })
            {
                continue;
            }
            if clear {
                if fs::remove_file(&path).is_ok() {
                    continue;
                }
                failed += 1
            }
            count += 1;
            bytes += item.metadata().map_or(0, |m| m.len());
        }
    }
    (count, bytes, failed)
}
fn measure(dir:&Path, valid:impl Fn(&str)->bool)->(usize,u64){
    if dir.is_symlink(){return (0,0)}
    fs::read_dir(dir).into_iter().flatten().flatten()
      .filter(|e|e.file_type().is_ok_and(|t|t.is_file()) && valid(&e.file_name().to_string_lossy()))
      .filter_map(|e|e.metadata().ok()).fold((0,0),|(count,n),m|(count+1,n+m.len()))
}
fn download_name(name:&str)->bool{
    name.strip_prefix("track-").and_then(|s|s.strip_suffix(".m4a")).is_some_and(catalog::valid_id)
}
#[derive(Default,Clone,Copy)]
struct Usage {
    pictures:(usize,u64,usize),
    faces:(usize,u64),
    songs:(usize,u64),
    audio:u64,
    library:u64,
}
#[derive(Default)]
pub struct Storage {
    confirm: bool,
    stats: Option<Usage>,
    rx: Option<Receiver<Usage>>,
}
impl Storage {
    pub fn start(&mut self, ctx: &Context, clear: bool) {
        self.confirm = false;
        if self.rx.is_some() {
            return;
        }
        self.stats = None;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let stats = library::location()
                .and_then(|p| p.parent().map(|d| scan(d, clear)))
                .unwrap_or((0, 0, 1));
            let mut usage=Usage{pictures:stats,audio:audio_cache::usage(false),..Default::default()};
            if let Some(p)=library::location(){
                usage.library=p.symlink_metadata().ok().filter(|m|m.is_file()).map_or(0,|m|m.len());
                usage.songs=measure(&p.with_file_name("downloads"),download_name);
                usage.faces=measure(&p.with_file_name("portraits"),|s|s.strip_suffix(".jpg").is_some_and(channel));
            }
            let _=tx.send(usage);
            ctx.request_repaint();
        });
    }
    pub fn show(&mut self, ui: &mut Ui, ctx: &Context) {
        if let Some(message) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.stats = Some(message);
            self.rx = None;
        }
        ui.spacing_mut().item_spacing.y = 14.;
        ui.heading("Almacenamiento");
        if let Some(Usage{pictures:(files,bytes,failed),faces:(portraits,photos),audio,songs:(tracks,downloads),library}) = self.stats {
            let total = bytes + audio + downloads + library;
            ui.weak("Datos locales de Nextbox en este equipo");
            ui.label(
                RichText::new(format!("{:.1} MiB", total as f64 / 1048576.))
                    .strong()
                    .size(27.),
            );
            let bar = ui
                .allocate_exact_size(vec2(ui.available_width(), 16.), Sense::hover())
                .0;
            ui.painter().rect_filled(bar, 6, Color32::from_gray(49));
            let mut left = bar.left();
            for (name, value, color) in [
                (
                    format!("Portadas e imágenes  ·  {}",files.saturating_sub(portraits)),
                    bytes.saturating_sub(photos),
                    Color32::from_rgb(102, 226, 210),
                ),
                (
                    format!("Fotos de perfil  ·  {portraits}"),
                    photos.min(bytes),
                    Color32::from_rgb(102,170,255),
                ),
                ("Biblioteca y preferencias".into(),library,Color32::from_rgb(249,134,174)),
                (
                    "Caché de audio".into(),
                    audio,
                    Color32::from_rgb(169, 151, 255),
                ),
                (
                    format!("Descargas  ·  {tracks}"),
                    downloads,
                    Color32::from_rgb(253, 177, 99),
                ),
            ] {
                let w = bar.width() * value as f32 / total.max(1) as f32;
                if w > 0. {
                    ui.painter().rect_filled(
                        Rect::from_min_size(pos2(left, bar.top()), vec2(w, bar.height())),
                        3,
                        color,
                    );
                    left += w;
                }
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(13., 20.), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 5., color);
                    ui.label(name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(format!("{:.1} MiB", value as f64 / 1048576.));
                    });
                });
            }
            ui.weak("Vaciar la caché conserva tus descargas, favoritas y playlists.");
            if view::prefs::action(ui,egui_phosphor::regular::ARROWS_CLOCKWISE,"Actualizar análisis",false) { self.start(ctx,false); }
            if audio > 0
                && view::prefs::action(
                    ui,
                    egui_phosphor::regular::TRASH,
                    "Vaciar caché de audio",
                    false,
                )
            {
                audio_cache::usage(true);
                self.start(ctx, false);
            }
            if view::prefs::action(
                ui,
                egui_phosphor::regular::COPY,
                "Copiar diagnóstico de audio",
                false,
            ) {
                let report = library::location()
                    .map(|p| p.with_file_name("audio.log"))
                    .filter(|p| !p.is_symlink() && p.metadata().is_ok_and(|m| m.len() < 70000))
                    .and_then(|p| fs::read_to_string(p).ok())
                    .unwrap_or_default();
                let lines = report
                    .lines()
                    .rev()
                    .take(20)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                ctx.copy_text(format!("Nextbox {}\n{}", env!("CARGO_PKG_VERSION"), lines));
            }
            if failed > 0 {
                ui.label("No se pudo acceder a algunos archivos.");
            }
            if files > 0
                && view::prefs::action(
                    ui,
                    egui_phosphor::regular::TRASH,
                    if self.confirm {
                        "Confirmar borrado de imágenes"
                    } else {
                        "Borrar solo imágenes"
                    },
                    false,
                )
            {
                if self.confirm {
                    self.start(ctx, true)
                } else {
                    self.confirm = true;
                }
            }
        } else {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.), Sense::hover());
            motion::skeleton(ui, r, 4);
        }
    }
}
#[test]
fn images_survive_and_clear_only_managed_files() {
    let dir = std::env::temp_dir().join(format!("nextbox9-{}", fastrand::u64(..)));
    let a = dir.join("covers/1234567890abcdef.jpg");
    let b = dir.join("portraits/UC1234567890123456789012.jpg");
    let pic = ColorImage::new([12, 12], Color32::RED);
    for p in [&a, &b] {
        save(p, &pic, generation()).unwrap();
        assert!(read(p, 12).unwrap()[(1, 1)].r() > 220);
    }
    fs::write(a.with_file_name("mine.jpg"), b"mine").unwrap();
    assert_eq!(scan(&dir, false).0, 2);
    assert_eq!(scan(&dir, true), (0, 0, 0));
    assert!(a.with_file_name("mine.jpg").exists() && !b.exists() && !a.exists());
    assert_eq!(artwork("test=w60-h60"), artwork("test=w384-h384"));
    assert!(portrait("../invalid").is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn space_only_counts_managed_downloads(){
    assert!(download_name("track-abcdEFG1_23.m4a"));
    assert!(!download_name("track-abcdEFG1_23.m4a.part"));
    assert!(!download_name("my-track-abcdEFG1_23.m4a"));
}
