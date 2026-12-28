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
#[derive(Default)]
pub struct Storage {
    pub open: bool,
    confirm: bool,
    stats: Option<(usize, u64, usize)>,
    rx: Option<Receiver<(usize, u64, usize)>>,
}
impl Storage {
    pub fn start(&mut self, ctx: &Context, clear: bool) {
        self.open = true;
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
            let _ = tx.send(stats);
            ctx.request_repaint();
        });
    }
    pub fn show(&mut self, ctx: &Context) {
        if let Some(message) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.stats = Some(message);
            self.rx = None;
        }
        let result=Modal::new("storage".into()).frame(Frame::window(&ctx.style()).inner_margin(24).corner_radius(18)).show(ctx,|ui|{
            ui.set_width(364.);ui.spacing_mut().item_spacing.y=14.;
            ui.heading("Almacenamiento");
            if let Some((files,bytes,failed))=self.stats{
                ui.label(format!("{} imágenes   ·   {:.1} MB",files,bytes as f64/1e6));
                ui.label("Las portadas y fotos permanecen en este equipo hasta que las borres. Las descargas se conservan por separado.");
                if failed>0{ui.label("No se pudo acceder a algunos archivos.");}
                if files>0 && ui.button(if self.confirm{"Confirmar borrado de imágenes"}else{"Liberar espacio"}).clicked(){
                    if self.confirm{self.start(ctx,true)}else{self.confirm=true;}
                }
            }else{ui.spinner();}
            if ui.button("Volver").clicked(){self.open=false}
        });
        if result.should_close() {
            self.open = false;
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
