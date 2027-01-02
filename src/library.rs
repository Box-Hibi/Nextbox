use directories::ProjectDirs;
use egui::{ColorImage, Context};
use lofty::{
    config::ParseOptions,
    file::{AudioFile, TaggedFileExt},
    probe::Probe,
    tag::Accessor,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
};
use walkdir::WalkDir;

pub const TYPES: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "aiff", "mp4"];
pub type Id = usize;
#[derive(Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub seconds: u64,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub art: [u64; 2],
    pub order: usize,
    pub descending: bool,
    pub pinned: bool,
    pub name: String,
    pub ids: Vec<Id>,
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub remote: std::collections::HashMap<Id, crate::catalog::Song>,
    pub likes: HashSet<Id>,
    pub favorites: Playlist,
    pub liked_at: Vec<Id>,
    pub accent_rgb: [u8; 3],
    #[serde(skip)]
    pub offline: HashSet<Id>,
    pub list_order: Vec<usize>,
    pub list_sort: usize,
    pub region: String,
    pub lists: Vec<Playlist>,
    pub history: Vec<Id>,
    pub volumes: [f32; 2],
    pub avatar: Vec<u8>,
    pub nickname: String,
    pub follows: Vec<(String, String)>,
    pub player: crate::gallery::Preferences,
    pub extras: std::collections::HashMap<Id, crate::media::Extras>,
    pub disk_audio: bool,
    pub fast_playback: bool,
    pub reduce_motion: bool,
    pub look: crate::view::finish::Appearance,
    pub interface:String,
    pub studio_seen:bool,
    pub orbit_seen:bool,
    pub orbit_stage:u8,
    pub cinema_style:u8,
    pub compact: bool,
    pub infinite: bool,
    pub affinity: usize,
    pub stations: Vec<(String, String)>,
    pub seen: Vec<String>,
    pub seen_version: String,
    pub beta_read: bool,
    pub discord: bool,
    pub discord_muted: bool,
    pub notice_ids: Vec<String>,
    pub notice_cache: Vec<(String, String, String)>,
    pub library_width: f32,
    pub eq: crate::equalizer::Settings,
    pub hide_panel: bool,
    pub mode: crate::gallery::Mode,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            tracks: vec![],
            remote: Default::default(),
            likes: HashSet::new(),
            favorites: Playlist::default(),
            liked_at: vec![],
            accent_rgb: [183, 169, 255],
            offline: Default::default(),
            list_order: vec![],
            list_sort: 0,
            region: "EC".into(),
            lists: vec![],
            history: vec![],
            volumes: [0.65, 0.25],
            avatar: vec![],
            nickname: String::new(),
            follows: vec![],
            player: Default::default(),
            extras: Default::default(),
            disk_audio: false,
            fast_playback: false,
            reduce_motion: false,
            look:Default::default(),
            interface:"nextbox".into(),
            studio_seen:false,
            orbit_seen:false,
            orbit_stage:0,
            cinema_style:0,
            compact: false,
            infinite: false,
            affinity: 0,
            stations: vec![],
            seen: vec![],
            seen_version: String::new(),
            beta_read: false,
            discord: false,
            discord_muted: false,
            notice_ids: vec![],
            notice_cache: vec![],
            library_width: 0.,
            eq: Default::default(),
            hide_panel: true,
            mode: Default::default(),
        }
    }
}
pub fn location() -> Option<PathBuf> {
    let dirs = ProjectDirs::from("", "Box-Hibi", "Nextbox")?;
    let root = dirs.data_local_dir();
    if env!("CARGO_PKG_VERSION_PRE").is_empty() || cfg!(test) {
        return Some(root.join("library.json"));
    }
    Some(root.join("Pruebas-Motor2").join("library.json"))
}
impl Library {
    pub fn register_in_feed(
        &mut self,
        song: &crate::catalog::Song,
        feed: &crate::catalog::Feed,
    ) -> Id {
        let id = self.register(song);
        if let crate::catalog::Feed::Album(_, title) = feed {
            self.tracks[id].album = title.clone();
        }
        id
    }
    pub fn register(&mut self, song: &crate::catalog::Song) -> Id {
        let id = self
            .remote
            .iter()
            .find_map(|(&id, t)| (t.id == song.id).then_some(id))
            .unwrap_or_else(|| {
                let id = self.tracks.len();
                self.tracks.push(Track {
                    path: PathBuf::new(),
                    title: song.name.clone(),
                    artist: song.artist.clone(),
                    album: "En línea".into(),
                    seconds: 0,
                });
                id
            });
        let mut record = song.clone();
        if crate::catalog::album_picture(&record.art).is_none() {
            if let Some(known)=self.remote.get(&id).filter(|old|crate::catalog::album_picture(&old.art).is_some()){
                record.art.clone_from(&known.art);
            }
        }
        if crate::catalog::is_credit(&record.artist) {
            self.tracks[id].artist.clone_from(&record.artist);
        } else if crate::catalog::is_credit(&self.tracks[id].artist) {
            record.artist.clone_from(&self.tracks[id].artist);
            if let Some(known) = self.remote.get(&id) {
                record.channel.clone_from(&known.channel);
            }
        }
        self.remote.insert(id, record);
        id
    }
    pub fn input(&self, id: Id) -> crate::engine::Input {
        match self.remote.get(&id) {
            Some(s) => crate::engine::Input::Online(s.id.clone(), self.look.quality==0),
            None => crate::engine::Input::Local(self.tracks[id].path.clone()),
        }
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        let f = match fs::File::open(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        let mut db: Self = serde_json::from_reader(io::BufReader::new(f))?;
        if db.avatar.len() != AVATAR * AVATAR * 4 {
            db.avatar.clear();
        }
        let n = db.tracks.len();
        db.remote
            .retain(|id, s| *id < n && crate::catalog::valid_id(&s.id));
        db.likes.retain(|i| *i < n);
        db.repair_favorites();
        db.history.retain(|i| *i < n);
        let mut seen = HashSet::new();
        db.list_order
            .retain(|&i| i < db.lists.len() && seen.insert(i));
        db.list_order
            .extend((0..db.lists.len()).rev().filter(|i| !seen.contains(i)));
        if !crate::catalog::REGIONS.iter().any(|p| p.0 == db.region) {
            db.region = "EC".into();
        }
        db.list_sort = db.list_sort.min(3);
        for list in &mut db.lists {
            list.order = list.order.min(5);
            list.ids.retain(|i| *i < n);
        }
        for v in &mut db.volumes {
            *v = v.clamp(0., 1.);
        }
        db.player.sanitize();
        db.look.sanitize();
        db.offline = db
            .remote
            .iter()
            .filter(|(_, s)| crate::downloads::existing(&s.id).is_some())
            .map(|(&id, _)| id)
            .collect();
        db.eq.fade = db.eq.fade.min(10);
        for g in &mut db.eq.bands {
            *g = (*g).clamp(-12, 12);
        }
        Ok(db)
    }
    pub fn write(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        let mut file = io::BufWriter::new(fs::File::create(&tmp)?);
        serde_json::to_writer(&mut file, self)?;
        file.flush()?;
        file.get_ref().sync_all()?;
        drop(file);
        fs::rename(tmp, path)
    }
    pub fn visit(&mut self, id: Id) {
        self.history.retain(|i| *i != id);
        self.history.insert(0, id);
        self.history.truncate(100);
    }
    pub fn volume(&self) -> f32 {
        self.volumes[0]
    }
    pub fn ordered_lists(&self) -> Vec<usize> {
        let mut v = self.list_order.clone();
        match self.list_sort {
            1 => v.sort_by_key(|&i| std::cmp::Reverse(i)),
            2 => v.sort_by_cached_key(|&i| self.lists[i].name.to_lowercase()),
            3 => v.sort_by_key(|&i| std::cmp::Reverse(self.lists[i].ids.len())),
            _ => {}
        }
        v.sort_by_key(|&i| !self.lists[i].pinned);
        v
    }
    pub fn repair_favorites(&mut self) {
        self.favorites.order = self.favorites.order.min(5);
        for v in [&mut self.favorites.ids, &mut self.liked_at] {
            let mut seen = HashSet::new();
            v.retain(|id| self.likes.contains(id) && seen.insert(*id));
            let mut missing = self.likes.difference(&seen).copied().collect::<Vec<_>>();
            missing.sort_unstable();
            v.extend(missing);
        }
    }
    pub fn ordered_songs(&self, i: usize) -> Vec<Id> {
        self.sorted(&self.lists[i])
    }
    pub fn ordered_likes(&self) -> Vec<Id> {
        if self.favorites.order == 1 {
            let mut ids = self.liked_at.clone();
            if !self.favorites.descending {
                ids.reverse()
            }
            return ids;
        }
        self.sorted(&self.favorites)
    }
    fn sorted(&self, l: &Playlist) -> Vec<Id> {
        let mut v = l.ids.clone();
        match l.order {
            1 => v.reverse(),
            2 => v.sort_by_cached_key(|&k| self.tracks[k].title.to_lowercase()),
            3 => v.sort_by_cached_key(|&k| self.tracks[k].artist.to_lowercase()),
            4 => v.sort_by_cached_key(|&k| self.tracks[k].album.to_lowercase()),
            5 => v.sort_by_key(|&k| self.tracks[k].seconds),
            _ => {}
        }
        if l.order != 0 && l.descending {
            v.reverse()
        }
        v
    }
    pub fn add_list(&mut self, name: &str) -> Option<usize> {
        let name = name.trim();
        if name.is_empty()
            || self
                .lists
                .iter()
                .any(|p| p.name.to_lowercase() == name.to_lowercase())
        {
            return None;
        }
        self.lists.push(Playlist {
            name: name.to_owned(),
            ..Default::default()
        });
        self.list_order.insert(0, self.lists.len() - 1);
        Some(self.lists.len() - 1)
    }
}
fn metadata(path: PathBuf) -> Option<Track> {
    let parsed = Probe::open(&path)
        .ok()?
        .options(ParseOptions::new().read_cover_art(false))
        .read()
        .ok();
    let tag = parsed
        .as_ref()
        .and_then(|f| f.primary_tag().or_else(|| f.first_tag()));
    let title = tag
        .and_then(|t| t.title())
        .map(|s| s.into_owned())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    let artist = tag
        .and_then(|t| t.artist())
        .map(|s| s.into_owned())
        .unwrap_or_else(|| "Artista desconocido".into());
    let album = tag.and_then(|t| t.album()).unwrap_or_default().into_owned();
    let seconds = parsed
        .as_ref()
        .map_or(0, |f| f.properties().duration().as_secs());
    if parsed.is_none() && rodio::Decoder::try_from(fs::File::open(&path).ok()?).is_err() {
        return None;
    }
    Some(Track {
        path,
        title,
        artist,
        album,
        seconds,
    })
}
pub fn scan(ctx: Context, roots: Vec<PathBuf>, mut seen: HashSet<PathBuf>) -> Receiver<Vec<Track>> {
    let (tx, rx) = mpsc::sync_channel(3);
    thread::spawn(move || {
        let mut batch = vec![];
        for entry in roots.into_iter().flat_map(WalkDir::new).flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.into_path();
            let ext = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if !TYPES.contains(&ext.as_str()) {
                continue;
            }
            let path = path.canonicalize().unwrap_or(path);
            if !seen.insert(path.clone()) {
                continue;
            }
            if let Some(song) = metadata(path) {
                batch.push(song);
            }
            if batch.len() >= 64 {
                if tx.send(std::mem::take(&mut batch)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        }
        if !batch.is_empty() {
            let _ = tx.send(batch);
        }
        drop(tx);
        ctx.request_repaint();
    });
    rx
}
// Decode one bounded image at a time in the cache worker.
pub fn cover(path: &Path, side: u32) -> Option<ColorImage> {
    for p in [
        path.with_extension("jpg"),
        path.with_extension("png"),
        path.with_file_name("cover.jpg"),
        path.with_file_name("folder.jpg"),
    ] {
        if let Ok(f) = fs::File::open(p) {
            let mut bytes = vec![];
            use std::io::Read;
            if f.take(6 * 1024 * 1024 + 1).read_to_end(&mut bytes).is_ok() {
                if let Some(image) = decode(&bytes, side) {
                    return Some(image);
                }
            }
        }
    }
    let file = Probe::open(path)
        .ok()?
        .options(ParseOptions::new().read_properties(false))
        .read()
        .ok()?;
    let data = file
        .primary_tag()
        .or_else(|| file.first_tag())?
        .pictures()
        .first()?
        .data();
    decode(data, side)
}
pub(crate) fn decode(data: &[u8], side: u32) -> Option<ColorImage> {
    if data.len() > 6 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::new(io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .ok()?
        .resize_to_fill(side, side, image::imageops::FilterType::Triangle)
        .into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [side as usize, side as usize],
        img.as_raw(),
    ))
}

pub const AVATAR: usize = 128;
