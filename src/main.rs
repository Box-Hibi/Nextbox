#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod engine;
mod library;
#[cfg(test)]
mod tests;
mod view;

use eframe::egui::*;
use engine::{Command, Engine, Repeat, Status};
use library::{Id, Library, Track};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    Library,
    Likes,
    History,
    Queue,
    List(usize),
}

struct App {
    db: Library,
    path: Option<PathBuf>,
    engine: Engine,
    now: Status,
    repeat: Repeat,
    queue: Vec<Id>,
    page: Page,
    query: String,
    visible: Vec<Id>,
    dirty: Option<Instant>,
    loading: Option<Receiver<Vec<Track>>>,
    added: usize,
    art_rx: Receiver<(u64, Option<ColorImage>)>,
    art_tx: mpsc::Sender<(u64, PathBuf)>,
    art: Option<TextureHandle>,
    logo: TextureHandle,
    new_list: Option<String>,
    adding: Option<Id>,
    message: Option<(String, Instant)>,
    muted: bool,
}

fn icon() -> IconData {
    let img = image::load_from_memory(include_bytes!("../assets/nextbox.png"))
        .unwrap()
        .into_rgba8();
    IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Nextbox")
            .with_icon(icon())
            .with_inner_size([1130., 730.])
            .with_min_inner_size([850., 545.])
            .with_drag_and_drop(true),
        renderer: eframe::Renderer::Glow,
        vsync: true,
        multisampling: 0,
        ..Default::default()
    };
    eframe::run_native(
        "Nextbox",
        options,
        Box::new(|cc| {
            Ok(Box::new(App::new(
                &cc.egui_ctx,
                library::location(),
                std::env::args_os().skip(1).map(PathBuf::from).collect(),
            )))
        }),
    )
}
impl App {
    fn new(ctx: &Context, mut path: Option<PathBuf>, files: Vec<PathBuf>) -> Self {
        view::configure(ctx);
        let img = icon();
        let logo = ctx.load_texture(
            "Nextbox",
            ColorImage::from_rgba_unmultiplied(
                [img.width as usize, img.height as usize],
                &img.rgba,
            ),
            TextureOptions::LINEAR,
        );
        let db = path
            .as_ref()
            .and_then(|p| Library::read(p).ok())
            .unwrap_or_else(|| {
                path = None;
                Library::default()
            });
        let (art_tx, requests) = mpsc::channel::<(u64, PathBuf)>();
        let (results, art_rx) = mpsc::sync_channel(1);
        let wake = ctx.clone();
        thread::spawn(move || {
            while let Ok(mut req) = requests.recv() {
                for next in requests.try_iter() {
                    req = next;
                }
                if results.send((req.0, library::cover(&req.1))).is_err() {
                    break;
                }
                wake.request_repaint();
            }
        });
        let engine = Engine::new(ctx.clone(), db.volume());
        let mut app = Self {
            db,
            path,
            engine,
            now: Status::default(),
            repeat: Repeat::Off,
            queue: vec![],
            page: Page::Library,
            query: String::new(),
            visible: vec![],
            dirty: None,
            loading: None,
            added: 0,
            art_tx,
            art_rx,
            art: None,
            logo,
            new_list: None,
            adding: None,
            message: None,
            muted: false,
        };
        app.filter();
        app.import(ctx, files);
        app
    }
    fn note(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), Instant::now()));
    }
    fn changed(&mut self) {
        self.dirty = Some(Instant::now());
    }
    fn save_db(&mut self) {
        if self.dirty.take().is_some() {
            if let Some(path) = &self.path {
                if self.db.write(path).is_err() {
                    self.note("No se pudieron guardar los cambios.");
                    self.dirty = Some(Instant::now());
                }
            }
        }
    }
    fn import(&mut self, ctx: &Context, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.loading.is_some() {
            self.note("Espera a que termine la importación.");
            return;
        }
        self.go(Page::Library);
        self.added = 0;
        self.loading = Some(library::scan(
            ctx.clone(),
            paths,
            self.db.tracks.iter().map(|t| t.path.clone()).collect(),
        ));
    }
    #[cfg(windows)]
    fn pick(&mut self, ctx: &Context, folder: bool) {
        if self.loading.is_some() {
            return;
        }
        let dialog = rfd::FileDialog::new();
        let paths = if folder {
            dialog.pick_folder().into_iter().collect()
        } else {
            dialog
                .add_filter("Música", library::TYPES)
                .pick_files()
                .unwrap_or_default()
        };
        self.import(ctx, paths)
    }
    #[cfg(not(windows))]
    fn pick(&mut self, _: &Context, _: bool) {
        self.note("Arrastra los archivos a la ventana.")
    }
    fn go(&mut self, page: Page) {
        self.page = page;
        self.query.clear();
        self.filter();
    }
    fn filter(&mut self) {
        let db = &self.db;
        self.visible = match self.page {
            Page::Library => (0..db.tracks.len()).collect(),
            Page::Likes => (0..db.tracks.len())
                .filter(|i| db.likes.contains(i))
                .collect(),
            Page::History => db.history.clone(),
            Page::Queue => self.queue.clone(),
            Page::List(i) => db.lists[i].ids.clone(),
        };
        let q = self.query.trim().to_lowercase();
        if !q.is_empty() {
            self.visible.retain(|&id| {
                let t = &db.tracks[id];
                [&t.title, &t.artist, &t.album]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&q))
            });
        }
    }
    fn play(&mut self, index: usize, shuffle: bool) {
        if index >= self.visible.len() {
            return;
        }
        self.queue = self.visible.clone();
        if shuffle {
            fastrand::shuffle(&mut self.queue);
        }
        self.engine.send(Command::Start(
            self.queue
                .iter()
                .map(|&i| (i, self.db.tracks[i].path.clone()))
                .collect(),
            index,
        ));
        if self.page == Page::Queue {
            self.filter();
        }
    }
    fn toggle(&mut self) {
        if self.now.id.is_some() {
            self.engine.send(Command::Toggle)
        } else if self.visible.is_empty() {
            self.note("Elige una canción de tu biblioteca.")
        } else {
            self.play(0, false)
        }
    }
    fn like(&mut self, id: Id) {
        if !self.db.likes.insert(id) {
            self.db.likes.remove(&id);
        }
        self.changed();
        if self.page == Page::Likes {
            self.filter()
        }
    }
    fn adjust(&mut self) {
        self.engine.send(Command::Volume(if self.muted {
            0.
        } else {
            self.db.volume()
        }));
        self.changed();
    }
    fn poll(&mut self, ctx: &Context) {
        let next = self.engine.status();
        if next.generation != self.now.generation {
            self.art = None;
            if let Some(i) = next.id.filter(|_| next.playing) {
                let _ = self
                    .art_tx
                    .send((next.generation, self.db.tracks[i].path.clone()));
                self.db.visit(i);
                self.changed();
                if self.page == Page::History {
                    self.filter()
                }
            }
        }
        self.now = next;
        while let Ok((n, img)) = self.art_rx.try_recv() {
            if n == self.now.generation {
                self.art =
                    img.map(|image| ctx.load_texture("Portada", image, TextureOptions::LINEAR));
            }
        }
        if let Some(rx) = &self.loading {
            let prev = self.added;
            let mut done = false;
            for _ in 0..4 {
                match rx.try_recv() {
                    Ok(batch) => {
                        self.added += batch.len();
                        self.db.tracks.extend(batch);
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        done = true;
                        break;
                    }
                }
            }
            if self.added != prev {
                self.changed();
                self.filter();
            }
            if done {
                self.loading = None;
                self.note(if self.added == 0 {
                    "No se encontraron canciones nuevas.".to_owned()
                } else {
                    format!("Pistas añadidas · {}", self.added)
                });
            } else {
                ctx.request_repaint_after(Duration::from_millis(180));
            }
        }
        if let Some(t) = self.dirty {
            if t.elapsed() >= Duration::from_secs(2) {
                self.save_db();
            } else {
                ctx.request_repaint_after(
                    Duration::from_secs(2) - t.elapsed().min(Duration::from_secs(2)),
                );
            }
        }
        if self.now.playing && !ctx.input(|i| i.viewport().minimized.unwrap_or(false)) {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
    fn draw(&mut self, ctx: &Context) {
        self.poll(ctx);
        let drops = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        self.import(ctx, drops);
        if !ctx.wants_keyboard_input() && self.adding.is_none() && self.new_list.is_none() {
            if ctx.input(|i| i.key_pressed(Key::Space)) {
                self.toggle()
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::ArrowRight)) {
                self.engine.send(Command::Next)
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::ArrowLeft)) {
                self.engine.send(Command::Prev)
            }
        }
        self.window(ctx);
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.draw(ctx);
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save_db();
    }
}
