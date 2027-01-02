#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod audio_cache;
mod catalog;
mod connect;
mod continuation;
mod discord;
mod downloads;
mod engine;
mod equalizer;
#[cfg(windows)]
mod extractor_budget;
mod extractor_service;
mod gallery;
mod glass;
mod imports;
mod library;
mod media;
mod motion;
mod motor;
mod opus;
mod runtime;
mod storage;
mod stream;
#[cfg(test)]
mod tests;
mod updates;
mod vault;
mod video;
mod view;

use egui::*;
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
    Online,
    Library,
    Artists,
    Likes,
    History,
    Downloads,
    List(usize),
}

struct App {
    more: continuation::Continuation,
    updates: updates::Updates,
    presence: discord::Presence,
    connect: connect::Connect,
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
    online: catalog::Online,
    cache: media::Cache,
    thumbnails: media::Cache,
    gallery: gallery::Gallery,
    scene: glass::Scene,
    desk: view::Desktop,
    storage: storage::Storage,
    offline: downloads::Manager,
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
mod desktop;
mod raster;
#[cfg(windows)]
mod smtc;
#[cfg(windows)]
mod taskbar;
fn main() -> Result<(), winit::error::EventLoopError> {
    #[cfg(feature="portable")]
    std::thread::spawn(runtime::engine_dir);
    let exit = desktop::run();
    extractor_service::shutdown();
    exit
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
        let mut db = path
            .as_ref()
            .and_then(|p| Library::read(p).ok())
            .unwrap_or_else(|| {
                path = None;
                Library::default()
            });
        if !cfg!(test) && !db.orbit_seen {
            db.interface = "orbita".into();
            db.orbit_seen = true;
            if db.mode != gallery::Mode::Video { db.mode = gallery::Mode::Normal; }
        }
        if !cfg!(test) {stream::set_quality(db.look.quality);}
        let engine = Engine::new(ctx.clone(), db.volume(), db.fast_playback);
        engine.eq.set(&db.eq);
        // Only the optional fast mode keeps the fallback JVM warm at startup.
        if !cfg!(test) && db.fast_playback {
            engine.send(Command::Prime);
        }
        audio_cache::ENABLED.store(db.disk_audio, std::sync::atomic::Ordering::Release);
        let mut app = Self {
            updates: Default::default(),
            presence: Default::default(),
            connect: connect::Connect::init(path.as_ref(), ctx),
            db,
            path,
            engine,
            now: Status::default(),
            repeat: Repeat::Off,
            more: Default::default(),
            queue: vec![],
            page: if cfg!(test) {
                Page::Library
            } else {
                Page::Online
            },
            query: String::new(),
            visible: vec![],
            dirty: None,
            loading: None,
            added: 0,
            online: catalog::Online::new(ctx),
            cache: media::Cache::new(ctx, false),
            thumbnails: media::Cache::new(ctx, true),
            gallery: Default::default(),
            scene: Default::default(),
            desk: Default::default(),
            storage: Default::default(),
            offline: Default::default(),
            art: None,
            logo,
            new_list: None,
            adding: None,
            message: None,
            muted: false,
        };

        app.online
            .warm
            .extend(app.db.follows.iter().map(|t| t.0.clone()).take(100));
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
                } else {
                    for key in self.desk.old_pics.drain(..) {
                        if !self.db.lists.iter().any(|l| l.art.contains(&key)) {
                            let _ = std::fs::remove_file(
                                path.with_file_name("playlists").join(format!("{key}.jpg")),
                            );
                        }
                    }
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
    fn go(&mut self, page: Page) {
        self.navigate(page, None);
    }
    fn set_page(&mut self, page: Page) {
        self.page = page;
        self.query.clear();
        self.filter();
    }
    fn filter(&mut self) {
        if self.page == Page::Likes {
            self.db.repair_favorites();
        }
        let db = &self.db;
        self.visible = match self.page {
            Page::Online | Page::Artists => vec![],
            Page::Library => (0..db.tracks.len())
                .filter(|i| !db.remote.contains_key(i))
                .collect(),
            Page::Likes => db.ordered_likes(),
            Page::History => db.history.clone(),
            Page::Downloads => (0..db.tracks.len())
                .filter(|i| db.offline.contains(i))
                .collect(),

            Page::List(i) => db.ordered_songs(i),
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
    fn play_online(&mut self, index: usize) {
        if index >= self.online.songs.len() {
            return;
        }
        self.scene.focus = index;
        self.queue = self
            .online
            .songs
            .iter()
            .map(|s| self.db.register_in_feed(s, &self.online.feed))
            .collect();
        self.changed();
        self.start_queue(index);
    }
    fn play(&mut self, index: usize, shuffle: bool) {
        if index >= self.visible.len() {
            return;
        }
        self.queue = self.visible.clone();
        if shuffle {
            fastrand::shuffle(&mut self.queue);
        }
        self.start_queue(index);
    }
    fn start_queue(&mut self, index: usize) {
        self.more = Default::default();
        self.connect.ordered = None;
        self.engine.send(Command::Start(
            self.queue.iter().map(|&i| (i, self.db.input(i))).collect(),
            index,
        ));
    }
    fn toggle(&mut self) {
        if self.now.live.is_some() {
            self.engine.send(Command::Toggle);
            return;
        }
        if self.page == Page::Online && self.now.id.is_none() {
            self.play_online(self.scene.focus);
            return;
        }
        if self.now.id.is_some() {
            self.engine.send(Command::Toggle)
        } else if self.visible.is_empty() {
            self.note("Elige una canción de tu biblioteca.")
        } else {
            self.play(0, false)
        }
    }
    fn like(&mut self, id: Id) {
        if self.db.likes.insert(id) {
            self.note("Guardada en Favoritas");
        } else {
            self.db.likes.remove(&id);
            self.note("Eliminada de Favoritas");
        }
        self.db.repair_favorites();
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
        self.updates.poll(ctx);
        if std::mem::take(&mut self.updates.notify) {
            self.note("Nueva versión disponible · Actualizar");
        }
        self.online.poll(ctx);
        self.download_poll(ctx);
        self.imports_ui(ctx);
        let next = self.engine.status();
        if next.generation != self.now.generation {
            if let Some(i) = next.id {
                if next.error.is_none() {
                    self.db.visit(i);
                    self.changed();
                    if self.page == Page::History {
                        self.filter()
                    }
                }
                self.gallery
                    .transition(&self.queue, self.now.id, i, ctx.input(|x| x.time));
                self.cache.plan(&self.db, &self.gallery.neighbors);
            }
        }
        if next.duration > 0. {
            if let Some(id) = next.id.filter(|id| self.db.remote.contains_key(id)) {
                let d = next.duration.round() as u64;
                if self.db.tracks[id].seconds != d {
                    self.db.tracks[id].seconds = d;
                    self.changed();
                }
            }
        }
        self.now = next;
        self.presence.sync(&self.db, &self.now, ctx);
        self.poll_notices(ctx);
        self.remote_poll(ctx);
        self.continue_music(ctx);
        self.cache.drain(ctx);
        for (id, item) in &mut self.cache.items {
            if let Some(song) = self.db.remote.get(id) {
                if let Some(tex) = self.online.pics.get(&song.id).filter(|tex| {
                    item.texture
                        .as_ref()
                        .is_none_or(|t| t.size()[0] < tex.size()[0])
                }) {
                    item.texture = Some(tex.clone());
                    if let Some(palette) = self.online.colors.get(&song.id) {
                        item.palette = *palette;
                    }
                }
            }
        }
        self.thumbnails.drain(ctx);
        self.art = self
            .now
            .id
            .and_then(|i| self.cache.items.get(&i)?.texture.clone());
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
        view::finish::apply(ctx,self.db.look);
        view::apply_color(ctx, self.db.accent_rgb);
        motion::reduced(ctx, self.db.reduce_motion);
        self.poll(ctx);
        if self.now.id.is_some()
            && ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(Key::M))
        {
            self.desk.mini = !self.desk.mini;
            ctx.request_repaint();
            return;
        }
        if self.desk.mini {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.desk.mini = false;
                ctx.request_repaint();
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Space)) {
                self.toggle();
            }
            self.miniature(ctx);
            return;
        }
        let drops: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        let mut audio = vec![];
        for file in drops {
            if self.new_list.is_some() {
                continue;
            }
            let ext = file
                .extension()
                .and_then(|p| p.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if let Some(id) = self.now.id.filter(|_| {
                self.gallery.open && matches!(ext.as_str(), "lrc" | "txt" | "mp4" | "srt" | "vtt")
            }) {
                let extra = self.db.extras.entry(id).or_default();
                if ext == "mp4" {
                    self.gallery.reset_clip();
                    extra.clip = Some(file)
                } else {
                    extra.lyric = Some(file)
                }
                self.cache.items.remove(&id);
                self.cache.plan(&self.db, &self.gallery.neighbors);
                self.changed();
            } else {
                audio.push(file)
            }
        }
        self.import(ctx, audio);
        if self.gallery.open
            && self.adding.is_none()
            && self.new_list.is_none()
            && !self.scene.settings
            && !self.desk.queue_open
            && !self.desk.inbox.open
            && !self.desk.radio.open
            && !self.desk.importer.open
            && self.offline.selected.is_none()
            && !ctx.memory(|m| m.any_popup_open())
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            if self.gallery.close_quick() {
                self.connect.hide_code();
            } else if self.gallery.finish_clock_edit() {
                self.changed();
            } else if self.gallery.edit.is_some() {
                self.gallery.edit = None;
            } else {
                self.gallery.open = false;
            }
        }
        if self.now.id.is_some()
            && !self.scene.settings
            && !self.desk.queue_open
            && !self.desk.inbox.open
            && !self.desk.radio.open
            && !self.desk.importer.open
            && self.offline.selected.is_none()
            && self.adding.is_none()
            && self.new_list.is_none()
            && self.gallery.edit.is_none()
            && !ctx.wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(Key::F11))
        {
            self.gallery.open = !self.gallery.open;
        }
        if !self.scene.settings
            && self.gallery.edit.is_none()
            && !ctx.wants_keyboard_input()
            && !self.desk.queue_open
            && !self.desk.inbox.open
            && !self.desk.radio.open
            && !self.desk.importer.open
            && self.offline.selected.is_none()
            && self.adding.is_none()
            && self.new_list.is_none()
        {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::M)) {
                self.muted = !self.muted;
                self.adjust();
            }
            for (key, delta) in [(Key::ArrowUp, 0.05), (Key::ArrowDown, -0.05)] {
                if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(key)) {
                    self.muted = false;
                    self.db.volumes[0] = (self.db.volume() + delta).clamp(0., 1.);
                    self.adjust();
                }
            }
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
        self.desk.thumbs.clear();
        if self.gallery.open && self.now.id.is_some() {
            self.player(ctx)
        } else {
            self.db.player.subtitles = false;
            self.gallery.hide();
            self.window(ctx);
            if !cfg!(test) {
                self.beta_notice(ctx);
            }
        }
        if self.gallery.open && !self.scene.settings {
            if let Some((s, t)) = self
                .message
                .as_ref()
                .filter(|(s, t)| s.starts_with("Nextbox · ") && t.elapsed().as_secs() < 8)
            {
                Area::new("player-news".into())
                    .order(Order::Foreground)
                    .anchor(Align2::RIGHT_TOP, vec2(-18., 18.))
                    .show(ctx, |ui| {
                        view::prefs::surface(ctx).show(ui, |ui| {
                            ui.set_width(300.);
                            ui.strong(s);
                            if ui.button("Ver avisos").clicked() {
                                self.gallery.open = false;
                                self.desk.inbox.open = true;
                            }
                        });
                    });
                ctx.request_repaint_after(Duration::from_secs(8).saturating_sub(t.elapsed()));
            }
        }
        if self.gallery.open
            && !self.scene.settings
            && self.updates.available()
            && self.message.as_ref().is_some_and(|(s, t)| {
                s.starts_with("Nueva versión disponible") && t.elapsed().as_secs() < 8
            })
        {
            Area::new("version-player".into())
                .order(Order::Foreground)
                .anchor(Align2::RIGHT_TOP, vec2(-18., 18.))
                .show(ctx, |ui| {
                    view::prefs::surface(ctx).show(ui, |ui| {
                        ui.set_width(298.);
                        ui.strong("Nueva versión disponible");
                        self.updates.prompt(ui, ctx);
                    });
                });
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self.gallery.open && self.desk.thumbs.is_empty() {
            // Keep the last small row thumbnails until the library is visible again.
            return;
        }
        self.desk.thumbs.sort_unstable();
        self.desk.thumbs.dedup();
        if self.desk.thumbs != self.thumbnails.planned {
            self.thumbnails.plan(&self.db, &self.desk.thumbs);
        }
    }
}
