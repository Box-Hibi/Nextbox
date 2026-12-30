use super::*;
use std::{
    fs,
    io::{self, Read},
    path::Path,
};
#[cfg(windows)]
pub(crate) fn choose_media(video: bool) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 32768];
    let filter: Vec<u16> = (if video {
        "Video MP4\0*.mp4\0\0"
    } else {
        "Imágenes JPG y PNG\0*.jpg;*.jpeg;*.png\0\0"
    })
    .encode_utf16()
    .collect();
    let mut req = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        lpstrFilter: filter.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    // Both buffers live through the blocking dialog on this worker.
    if unsafe { GetOpenFileNameW(&mut req) } == 0 {
        return None;
    }
    let n = buf.iter().position(|v| *v == 0)?;
    Some(std::ffi::OsString::from_wide(&buf[..n]).into())
}
#[cfg(not(windows))]
pub(crate) fn choose_media(_video: bool) -> Option<PathBuf> {
    None
}

fn choose() -> Option<PathBuf> {
    choose_media(false)
}
fn crop(path: &Path, slot: usize) -> Option<Vec<u8>> {
    let mut data = vec![];
    fs::File::open(path)
        .ok()?
        .take(12 * 1024 * 1024 + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() > 12 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::new(io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let src = reader.decode().ok()?;
    let (w, h) = if slot == 0 { (448, 448) } else { (1200, 360) };
    let (sw, sh) = (src.width(), src.height());
    let cw = sw.min(sh * w / h).max(1);
    let ch = sh.min(sw * h / w).max(1);
    let img = src
        .crop_imm((sw - cw) / 2, (sh - ch) / 2, cw, ch)
        .resize_exact(w, h, image::imageops::FilterType::Triangle)
        .into_rgb8();
    let mut bytes = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
        .encode_image(&img)
        .ok()?;
    Some(bytes)
}
fn texture(ctx: &Context, bytes: &[u8], small: bool) -> Option<TextureHandle> {
    let mut reader = image::ImageReader::new(io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut l = image::Limits::default();
    l.max_image_width = Some(1200);
    l.max_image_height = Some(448);
    reader.limits(l);
    let mut img = reader.decode().ok()?;
    if small {
        img = img.thumbnail(80, 80)
    }
    Some(ctx.load_texture(
        "playlist",
        ColorImage::from_rgb(
            [img.width() as usize, img.height() as usize],
            img.into_rgb8().as_raw(),
        ),
        TextureOptions::LINEAR,
    ))
}
type Pending = Receiver<Result<Option<Vec<u8>>, ()>>;
#[derive(Default)]
pub(super) struct Studio {
    pics: std::collections::VecDeque<(u64, bool, TextureHandle)>,
    drafts: [Option<(Vec<u8>, TextureHandle)>; 2],
    cleared: [bool; 2],
    loading: Option<(usize, Pending)>,
    message: Option<&'static str>,
    pub(super) dragging: Option<usize>,
    pub(super) track: Option<Id>,
}
impl Studio {
    pub(super) fn reset(&mut self) {
        self.drafts = Default::default();
        self.cleared = [false; 2];
        self.loading = None;
        self.message = None;
    }
    pub(super) fn busy(&self) -> bool {
        self.loading.is_some()
    }
    fn pick(&mut self, ctx: Context, slot: usize, file: Option<PathBuf>) {
        if self.loading.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.loading = Some((slot, rx));
        self.message = None;
        thread::spawn(move || {
            let res = match file.or_else(choose) {
                Some(path) => crop(&path, slot).map(Some).ok_or(()),
                None => Ok(None),
            };
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }
}
impl App {
    pub(super) fn playlist_pic(
        &mut self,
        ui: &Ui,
        i: usize,
        slot: usize,
        small: bool,
    ) -> Option<TextureHandle> {
        let key = self.db.lists[i].art[slot];
        if key == 0 {
            return None;
        }
        let store = &mut self.desk.studio.pics;
        if let Some(p) = store.iter().position(|v| v.0 == key && v.1 == small) {
            let v = store.remove(p)?;
            let t = v.2.clone();
            store.push_front(v);
            return Some(t);
        }
        let path = self
            .path
            .as_ref()?
            .with_file_name("playlists")
            .join(format!("{key}.jpg"));
        if path.metadata().ok()?.len() > 3_000_000 {
            return None;
        }
        let t = texture(ui.ctx(), &fs::read(path).ok()?, small)?;
        if !small {
            store.retain(|v| v.1 || v.0 == self.db.lists[i].art[1 - slot]);
        }
        store.push_front((key, small, t.clone()));
        store.truncate(48);
        Some(t)
    }
    pub(super) fn commit_pics(&mut self, i: usize) -> io::Result<()> {
        let mut keys = self.db.lists[i].art;
        for (slot, key) in keys.iter_mut().enumerate() {
            if let Some((bytes, _)) = &self.desk.studio.drafts[slot] {
                let dir = self
                    .path
                    .as_ref()
                    .ok_or_else(|| io::Error::other("sin carpeta"))?
                    .with_file_name("playlists");
                fs::create_dir_all(&dir)?;
                *key = fastrand::u64(1..);
                let mut file = fs::File::create_new(dir.join(format!("{key}.jpg")))?;
                std::io::Write::write_all(&mut file, bytes)?;
                file.sync_all()?;
            } else if self.desk.studio.cleared[slot] {
                *key = 0;
            }
        }
        for key in self.db.lists[i].art {
            if key != 0 && !keys.contains(&key) {
                self.desk.old_pics.push(key);
            }
        }
        self.db.lists[i].art = keys;
        Ok(())
    }
    pub(super) fn edit_pics(&mut self, ui: &mut Ui, editing: Option<usize>) {
        let st = &mut self.desk.studio;
        if let Some((slot, rx)) = &st.loading {
            let slot = *slot;
            match rx.try_recv() {
                Ok(Ok(Some(bytes))) => {
                    st.drafts[slot] = texture(ui.ctx(), &bytes, false).map(|t| (bytes, t));
                    st.loading = None;
                }
                Ok(Ok(None)) => st.loading = None,
                Err(mpsc::TryRecvError::Empty) => {}
                _ => {
                    st.loading = None;
                    st.message = Some("Prueba otra imagen JPG o PNG de hasta 12 MB.");
                }
            }
        }
        let r = band(ui, 128.);
        let cover = rect(r.left() + 12., r.bottom() - 96., 84., 84.);
        glass::field(ui, r, glass::DEFAULT, 1.1, true);
        for (slot, tile, label) in [(1, r, "Banner"), (0, cover, "Portada")] {
            let st = &self.desk.studio;
            let cleared = st.cleared[slot];
            let t = st.drafts[slot].as_ref().map(|d| d.1.clone()).or_else(|| {
                if cleared {
                    None
                } else {
                    editing.and_then(|i| self.playlist_pic(ui, i, slot, false))
                }
            });
            if slot == 0 {
                block(ui, tile.expand(3.), 12, BG);
            }
            if let Some(tex) = &t {
                picture(ui, tile, Some(tex), 10);
            } else if slot == 0 {
                if let Some(i) = editing.filter(|_| !cleared) {
                    self.emblem(ui, Page::List(i), tile)
                } else {
                    block(ui, tile, 10, TILE);
                    glyph(ui, tile.center(), ic::IMAGE, 28., accent());
                }
            }
            if slot == 1 {
                block(ui, r, 10, Color32::from_black_alpha(72));
            }
            let action = if slot == 0 {
                tile
            } else {
                r.with_min_x(cover.right() + 5.)
            };
            let response = hit(
                ui,
                action.shrink2(vec2(0., 1.)).with_max_y(if t.is_some() {
                    action.bottom() - 30.
                } else {
                    action.bottom()
                }),
                Sense::click(),
            );
            if response.clicked() {
                self.desk.studio.pick(ui.ctx().clone(), slot, None);
            }
            if t.is_some()
                && btn(
                    ui,
                    tile.right() - 16.,
                    tile.bottom() - 16.,
                    ic::X,
                    &format!("Quitar {label}"),
                    WHITE,
                )
            {
                self.desk.studio.cleared[slot] = true;
                self.desk.studio.drafts[slot] = None;
                self.desk.studio.message = None;
            }
        }
        let row = band(ui, 34.);
        for (i, tile, label) in [
            (0, row.with_max_x(row.center().x - 4.), "Elegir portada"),
            (1, row.with_min_x(row.center().x + 4.), "Elegir banner"),
        ] {
            if button(ui, tile, ic::IMAGE, label, false) {
                self.desk.studio.pick(ui.ctx().clone(), i, None);
            }
        }
        if let Some(f) = ui.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            let slot = usize::from(ui.input(|i| {
                i.pointer
                    .hover_pos()
                    .is_some_and(|p| r.contains(p) && !cover.contains(p))
            }));
            self.desk.studio.pick(ui.ctx().clone(), slot, Some(f));
        }
        let st = &self.desk.studio;
        let msg = if st.loading.is_some() {
            "Preparando imagen…"
        } else {
            st.message
                .unwrap_or("Arrastra una imagen JPG o PNG sobre la vista previa")
        };
        ui.label(
            RichText::new(msg)
                .size(12.)
                .color(if st.message.is_some() { PINK } else { DIM }),
        );
    }
}

#[test]
fn images_persist_without_the_source_and_removed_images_are_retired() {
    let ctx = Context::default();
    let dir = std::env::temp_dir().join(format!("nextbox-art-{}", fastrand::u64(..)));
    fs::create_dir(&dir).unwrap();
    let db = dir.join("db.json");
    let mut app = App::new(&ctx, Some(db.clone()), vec![]);
    let i = app.db.add_list("Prueba").unwrap();
    let source = dir.join("foto.png");
    image::RgbImage::new(256, 128).save(&source).unwrap();
    for (slot, draft) in app.desk.studio.drafts.iter_mut().enumerate() {
        let bytes = crop(&source, slot).unwrap();
        let tex = texture(&ctx, &bytes, false).unwrap();
        assert_eq!(tex.size(), if slot == 0 { [448, 448] } else { [1200, 360] });
        *draft = Some((bytes, tex));
    }
    app.commit_pics(i).unwrap();
    app.changed();
    app.save_db();
    fs::remove_file(source).unwrap();
    let [a, b] = Library::read(&db).unwrap().lists[i].art;
    let path = |k| dir.join(format!("playlists/{k}.jpg"));
    assert!(path(a).exists() && path(b).exists());
    app.desk.studio.reset();
    app.desk.studio.cleared[0] = true;
    app.commit_pics(i).unwrap();
    assert!(path(a).exists());
    app.changed();
    app.save_db();
    assert!(!path(a).exists() && path(b).exists());
    fs::remove_dir_all(dir).unwrap();
}
