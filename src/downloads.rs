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
    job: Option<Job>,
    pub notice: Option<String>,
}
impl App {
    pub fn download_poll(&mut self, ctx: &Context) {
        let Some(job) = &self.offline.job else { return };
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
        self.note(note);
        self.offline.notice = Some(note.into());
    }
    pub fn download_dialog(&mut self, ctx: &Context, id: Id) {
        let Some(song) = self.db.remote.get(&id) else {
            self.offline.selected = None;
            return;
        };
        let key = song.id.clone();
        let mut done = false;
        let title = song.name.clone();
        let result=Modal::new("offline".into()).frame(Frame::window(&ctx.style()).inner_margin(24).corner_radius(18)).show(ctx,|ui|{
            ui.set_width(365.);
            ui.spacing_mut().item_spacing.y=13.;
            ui.heading("Sin conexión");
            ui.label(RichText::new(&title).size(17.).strong());
            if let Some(job)=&self.offline.job{
                if job.id!=id{ui.label(format!("En curso · {}",self.db.tracks[job.id].title));}
                ui.add(ProgressBar::new(job.percent.load(Relaxed) as f32/100.).show_percentage());
                if ui.button("Cancelar descarga").clicked(){job.stop.store(true,Relaxed);}
            }else{
                if let Some(msg)=&self.offline.notice{ui.label(msg);}
                if self.db.offline.contains(&id){
                    ui.label("La canción seguirá disponible en tu biblioteca si borras la copia.");
                    if ui.button("Eliminar descarga").clicked(){
                        if existing(&key).is_none_or(|p|fs::remove_file(p).is_ok()){
                            self.db.offline.remove(&id);self.changed();self.save_db();self.filter();done=true
                        }else{self.offline.notice=Some("No se pudo borrar. Cierra la pista e inténtalo de nuevo.".into());}
                    }
                }else{
                    ui.label("Solo para audio propio o con permiso de descarga. Hasta 200 MiB por pista y 2 GiB en este equipo.");
                    if ui.button("Tengo permiso · Descargar").clicked(){
                        self.offline.notice=None;
                        if let Some(p)=path(&key){
                            self.changed();self.save_db();
                            let(tx,rx)=mpsc::channel();
                            let stop=Arc::new(AtomicBool::new(false));let percent=Arc::new(AtomicUsize::new(0));
                            self.offline.job=Some(Job{id,stop:stop.clone(),percent:percent.clone(),rx});
                            let wake=ctx.clone();
                            thread::spawn(move||{let _=tx.send(write(&p,&key,stop,&percent));wake.request_repaint();});
                        }else{self.offline.notice=Some("Ruta de descarga no disponible.".into())}
                    }
                }
            }
            done|=ui.button(if self.offline.job.is_some(){"Continuar en segundo plano"}else{"Cerrar"}).clicked();
        });
        if result.should_close() || done {
            self.offline.selected = None;
            self.offline.notice = None;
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
