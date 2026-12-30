//! Authorized offline copies, following the bounded download model of HikibiBox.
use super::*;
use std::{
    fs,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        Arc,
    },
};

fn path(id: &str) -> Option<PathBuf> {
    if !catalog::valid_id(id) {
        return None;
    }
    let dir = library::location()?.with_file_name("downloads");
    if dir.is_symlink() {
        return None;
    }
    Some(dir.join(format!("track-{id}.m4a")))
}
pub fn existing(id: &str) -> Option<PathBuf> {
    path(id).filter(|p| !p.is_symlink() && p.is_file())
}
type Outcome = Result<(), &'static str>;
fn write(p: &Path, key: &str, stop: Arc<AtomicBool>, percent: &AtomicUsize) -> Outcome {
    let dir = p.parent().unwrap();
    let error = "No se pudo guardar en este equipo.";
    fs::create_dir_all(dir).map_err(|_| error)?;
    let used = fs::read_dir(dir)
        .map_err(|_| error)?
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum::<u64>();
    let free = (2u64 << 30).saturating_sub(used).min(200 << 20);
    if free == 0 {
        return Err("Libera espacio en Descargas.");
    }
    let temp = p.with_extension(format!("{}.part", fastrand::u64(..)));
    let run = || {
        let f = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|_| error)?;
        stream::save_authorized(key, stop.clone(), percent, free, f)?;
        if stop.load(Relaxed) {
            return Err("Descarga cancelada");
        }
        if p.exists() {
            return Err("Ya hay una copia en este equipo.");
        }
        fs::rename(&temp, p).map_err(|_| error)
    };
    let result = run();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
struct Job {
    id: Id,
    stop: Arc<AtomicBool>,
    percent: Arc<AtomicUsize>,
    rx: Receiver<Outcome>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}
#[derive(Default)]
pub struct Manager {
    pub selected: Option<Id>,
    paused: bool,
    job: Option<Job>,
    wait: std::collections::VecDeque<Id>,
    pub notice: Option<String>,
}
impl Manager {
    pub fn transfer(&self) -> Option<(Id, usize, usize)> {
        self.job
            .as_ref()
            .map(|j| (j.id, j.percent.load(Relaxed), self.wait.len()))
    }
}
impl App {
    pub fn download_poll(&mut self, ctx: &Context) {
        if self.offline.job.is_none() && self.offline.paused && !self.offline.wait.is_empty() {
            Area::new("download-resume".into())
                .anchor(Align2::RIGHT_TOP, vec2(-110., 10.))
                .show(ctx, |ui| {
                    if ui.button("Reanudar descargas").clicked() {
                        self.offline.paused = false;
                        ctx.request_repaint();
                    }
                });
            return;
        }
        if self.offline.job.is_none() {
            self.offline.paused = false;
            while let Some(id) = self.offline.wait.pop_front() {
                let Some(key) = self.db.remote.get(&id).map(|x| x.id.clone()) else {
                    continue;
                };
                let Some(p) = path(&key) else {
                    self.note("Carpeta de descarga no disponible");
                    continue;
                };
                let (tx, rx) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                let percent = Arc::new(AtomicUsize::new(0));
                self.offline.job = Some(Job {
                    id,
                    stop: stop.clone(),
                    percent: percent.clone(),
                    rx,
                });
                let wake = ctx.clone();
                thread::spawn(move || {
                    let _ = tx.send(write(&p, &key, stop, &percent));
                    wake.request_repaint();
                });
                break;
            }
        }
        let Some(job) = &self.offline.job else { return };
        let pct = job.percent.load(Relaxed);
        let left = self.offline.wait.len();
        let title = &self.db.tracks[job.id].title;
        Area::new("download-strip".into())
            .order(Order::Foreground)
            .anchor(
                Align2::RIGHT_TOP,
                vec2(-106., if self.desk.importer.busy() { 54. } else { 7. }),
            )
            .show(ctx, |ui| {
                Frame::window(ui.style())
                    .corner_radius(13)
                    .inner_margin(7)
                    .show(ui, |ui| {
                        ui.set_width(268.);
                        ui.visuals_mut().selection.bg_fill = view::accent();
                        ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
                        ui.horizontal(|ui| {
                            ui.label(format!("{pct}% · {left} en cola"));
                            if left > 0
                                && ui
                                    .small_button(if self.offline.paused {
                                        "Reanudar"
                                    } else {
                                        "Pausar cola"
                                    })
                                    .clicked()
                            {
                                self.offline.paused = !self.offline.paused;
                            }
                            if ui
                                .small_button("×")
                                .on_hover_text("Cancelar pista")
                                .clicked()
                            {
                                job.stop.store(true, Relaxed);
                            }
                            if left > 0 && ui.small_button("Vaciar").clicked() {
                                job.stop.store(true, Relaxed);
                                self.offline.wait.clear();
                                self.offline.paused = false;
                            }
                        });

                        ui.add(ProgressBar::new(pct as f32 / 100.).desired_height(6.));
                    });
            });

        let id = job.id;
        let result = match job.rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(225));
                return;
            }
            _ => Err("No se pudo finalizar la descarga."),
        };
        let note = match result {
            Ok(()) => {
                self.db.offline.insert(id);
                self.changed();
                self.save_db();
                self.filter();
                "Guardada para escuchar sin conexión"
            }
            Err(_) if job.stop.load(Relaxed) => "Descarga cancelada",
            Err(reason) => reason,
        };
        self.offline.job = None;
        ctx.request_repaint();
        self.note(note);
        self.offline.notice = Some(note.into());
    }
    pub fn request_download(&mut self, id: Id) {
        if self.db.offline.contains(&id) {
            self.offline.selected = Some(id);
            return;
        }
        if self.offline.job.as_ref().is_some_and(|j| j.id == id) || self.offline.wait.contains(&id)
        {
            self.note("Ya está en la cola");
            return;
        }
        self.offline.wait.push_back(id);
        self.note("Descarga en cola");
        self.changed();
    }
    pub fn remove_saved(&mut self, id: Id) -> bool {
        if !self.db.offline.contains(&id) {
            return false;
        }
        let Some(key) = self.db.remote.get(&id).map(|v| &v.id) else {
            return false;
        };
        if existing(key).is_none_or(|p| fs::remove_file(p).is_ok()) {
            self.db.offline.remove(&id);
            self.changed();
            true
        } else {
            false
        }
    }
    pub fn download_dialog(&mut self, ctx: &Context, id: Id) {
        let Some(song) = self.db.remote.get(&id) else {
            self.offline.selected = None;
            return;
        };
        let key = song.id.clone();
        let mut remove = false;
        let result = Modal::new("offline".into()).show(ctx, |ui| {
            ui.heading("Descarga guardada");
            ui.label(&song.name);
            remove = ui.button("Eliminar copia local").clicked();
            if ui.button("Cerrar").clicked() {
                self.offline.selected = None;
            }
        });
        if remove {
            if existing(&key).is_none_or(|p| fs::remove_file(p).is_ok()) {
                self.db.offline.remove(&id);
                self.filter();
                self.note("Copia eliminada")
            } else {
                self.note("Cierra la pista e inténtalo de nuevo.")
            }
        }
        if remove || result.should_close() {
            self.offline.selected = None
        }
    }
}
#[test]
fn only_valid_ids_can_name_copies() {
    assert!(path("../test.wav").is_none());
    assert!(path("abcdefghijk")
        .unwrap()
        .ends_with("track-abcdefghijk.m4a"));
}
