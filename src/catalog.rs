// Metadata only. Playback is handled by the native engine.
use super::*;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
const BASE: &str = "https://music.youtube.com";
const HOME: &str = "https://music.youtube.com/?hl=es&gl=EC";
const UA:&str="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;
#[derive(Default, Clone, PartialEq)]
pub enum Feed {
    #[default]
    Home,
    Charts,
    Search(String),
    Radio(String, String),
    Artist(String, String),
    Album(String, String),
}
impl Feed {
    pub fn title(&self) -> String {
        match self {
            Self::Artist(_, s) | Self::Album(_, s) => s.clone(),
            Self::Home => "Descubre".into(),
            Self::Charts => "Top Ecuador".into(),
            Self::Search(q) => format!("Resultados para «{q}»"),
            Self::Radio(_, s) => format!("Radio de {s}"),
        }
    }
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Song {
    pub id: String,
    pub name: String,
    pub artist: String,
    #[serde(default)]
    pub channel: String,
    pub art: String,
}
pub fn valid_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"_-".contains(&x))
}
fn label(v: &Value) -> &str {
    v["runs"][0]["text"]
        .as_str()
        .or_else(|| v["simpleText"].as_str())
        .unwrap_or("")
        .trim()
}
fn parse_song(v: &Value) -> Option<Song> {
    let col = |n: usize| &v["flexColumns"][n]["musicResponsiveListItemFlexColumnRenderer"]["text"];
    let t = if col(0).is_null() {
        &v["title"]
    } else {
        col(0)
    };
    let id = [
        &v["playlistItemData"]["videoId"],
        &v["videoId"],
        &v["navigationEndpoint"]["watchEndpoint"]["videoId"],
        &t["runs"][0]["navigationEndpoint"]["watchEndpoint"]["videoId"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|s| valid_id(s))?;
    let name = label(t);
    if name.is_empty() {
        return None;
    }
    let sources = [
        col(1),
        &v["longBylineText"],
        &v["shortBylineText"],
        &v["subtitle"],
    ];
    let run = sources
        .iter()
        .filter_map(|x| x["runs"].as_array())
        .flatten()
        .find(|r| channel(r).starts_with("UC"));
    let artist = run
        .and_then(|r| r["text"].as_str())
        .or_else(|| sources.iter().map(|x| label(x)).find(|s| !s.is_empty()))
        .unwrap_or("YouTube Music");
    let art = [
        "/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails",
        "/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails",
        "/thumbnail/thumbnails",
    ]
    .iter()
    .find_map(|p| v.pointer(p)?.as_array()?.last()?["url"].as_str())
    .map(str::to_owned)
    .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
    Some(Song {
        id: id.into(),
        name: name.chars().take(128).collect(),
        channel: run.map(channel).unwrap_or_default().into(),
        artist: artist.chars().take(96).collect(),
        art,
    })
}
fn collect(v: &Value, seen: &mut HashSet<String>, out: &mut Vec<Song>) {
    if out.len() >= 48 {
        return;
    }
    match v {
        Value::Object(map) => {
            for (k, v) in map {
                if matches!(
                    k.as_str(),
                    "musicResponsiveListItemRenderer"
                        | "musicTwoRowItemRenderer"
                        | "playlistPanelVideoRenderer"
                ) {
                    if let Some(song) = parse_song(v) {
                        if seen.insert(song.id.clone()) {
                            out.push(song)
                        }
                    }
                } else {
                    collect(v, seen, out)
                }
            }
        }
        Value::Array(a) => {
            for v in a {
                collect(v, seen, out)
            }
        }
        _ => {}
    }
}
pub fn agent() -> Fallible<ureq::Agent> {
    let tls = native_tls::TlsConnector::new()?;
    Ok(ureq::AgentBuilder::new()
        .user_agent(UA)
        .tls_connector(Arc::new(tls))
        .timeout(Duration::from_secs(10))
        .build())
}
fn read(r: ureq::Response, limit: u64) -> Fallible<Vec<u8>> {
    let mut bytes = vec![];
    r.into_reader().take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("Respuesta grande".into());
    }
    Ok(bytes)
}
fn playlist(v: &Value) -> Option<&str> {
    let id = v
        .pointer("/musicTwoRowItemRenderer/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str);
    if let Some(id) = id.filter(|s| s.starts_with("VLPL") && s.len() < 96) {
        return Some(id);
    }
    match v {
        Value::Array(a) => a.iter().find_map(playlist),
        Value::Object(m) => m.values().find_map(playlist),
        _ => None,
    }
}
fn channel(v: &Value) -> &str {
    v["navigationEndpoint"]["browseEndpoint"]["browseId"]
        .as_str()
        .unwrap_or_default()
}
fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|v| find(v, key))),
        Value::Array(a) => a.iter().find_map(|v| find(v, key)),
        _ => None,
    }
}
#[derive(Default, Clone)]
pub struct Profile {
    pub channel: String,
    pub name: String,
    pub bio: String,
    pub monthly: String,
    pub subs: String,
    pub image: String,
    pub artwork: Vec<(String, String)>,
    pub albums: Vec<(String, String)>,
    pub related: Vec<(String, String)>,
}
fn links(v: &Value, info: &mut Profile) {
    match v {
        Value::Object(m) => {
            if let Some(t) = m.get("musicTwoRowItemRenderer") {
                let key = channel(t);
                let title = label(&t["title"]);
                if title.is_empty() {
                    return;
                }
                let group = if key.starts_with("MPRE") {
                    &mut info.albums
                } else if key.starts_with("UC") && key != info.channel {
                    &mut info.related
                } else {
                    return;
                };
                if group.len() < 12 && !group.iter().any(|(id, _)| id == key) {
                    group.push((key.into(), title.into()));
                    if let Some(url) = find(t, "thumbnails")
                        .and_then(Value::as_array)
                        .and_then(|a| a.last())
                        .and_then(|i| i["url"].as_str())
                    {
                        info.artwork.push((key.into(), url.into()));
                    }
                }
            } else {
                for value in m.values() {
                    links(value, info)
                }
            }
        }
        Value::Array(a) => {
            for value in a {
                links(value, info)
            }
        }
        _ => {}
    }
}
pub fn artist_profile(root: &Value, channel: &str, name: &str) -> Profile {
    let header = &root["header"];
    let h = find(header, "musicImmersiveHeaderRenderer")
        .or_else(|| find(header, "musicVisualHeaderRenderer"))
        .unwrap_or(header);
    let desc = find(&root["contents"], "musicDescriptionShelfRenderer")
        .map(|s| &s["description"])
        .unwrap_or(&h["description"]);
    let photo = find(&h["thumbnail"], "thumbnails")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .rev()
                .find(|v| v["width"].as_u64().unwrap_or_default() <= 1280)
                .or_else(|| a.first())
        });
    let mut info = Profile {
        channel: channel.into(),
        name: h["title"]["runs"][0]["text"]
            .as_str()
            .unwrap_or(name)
            .into(),
        bio: label(desc).chars().take(2600).collect(),
        subs: find(header, "subscriberCountText")
            .map(label)
            .unwrap_or_default()
            .into(),
        monthly: find(header, "monthlyListenerCount")
            .map(label)
            .unwrap_or_default()
            .into(),
        image: photo
            .and_then(|v| v["url"].as_str())
            .unwrap_or_default()
            .into(),
        ..Default::default()
    };
    links(&root["contents"], &mut info);
    info
}
type PageData = (Vec<Song>, Option<Profile>);
fn album_songs(root: &Value) -> Vec<Song> {
    let page = &root["contents"];
    let header = find(page, "musicResponsiveHeaderRenderer");
    let cover = header
        .and_then(|h| find(&h["thumbnail"], "thumbnails"))
        .and_then(Value::as_array)
        .and_then(|a| a.last())
        .and_then(|v| v["url"].as_str());
    let performer = header.map(|h| &h["straplineTextOne"]["runs"][0]);
    let mut tracks = vec![];
    // Do not mix recommendations under the album into its playback queue.
    if let Some(shelf) =
        find(page, "musicShelfRenderer").or_else(|| find(page, "musicPlaylistShelfRenderer"))
    {
        collect(shelf, &mut HashSet::new(), &mut tracks);
    }
    for song in &mut tracks {
        if let Some(url) = cover {
            song.art = url.to_owned();
        }
        if let Some(run) = performer.filter(|_| song.channel.is_empty()) {
            if let Some(artist) = run["text"].as_str() {
                song.artist = artist.into();
            }
            song.channel = channel(run).into();
        }
    }
    tracks
}

fn load(a: &ureq::Agent, feed: &Feed, version: &mut String) -> Fallible<PageData> {
    if version.is_empty() {
        let html = String::from_utf8(read(a.get(HOME).call()?, 4_000_000)?)?;
        *version = html
            .split_once("\"INNERTUBE_CLIENT_VERSION\":\"")
            .and_then(|(_, v)| v.split('"').next())
            .filter(|s| s.len() < 64 && s.chars().all(|c| c.is_ascii_digit() || c == '.'))
            .ok_or("Falta versión")?
            .into();
    }
    let (endpoint, mut body) = match feed {
        Feed::Home => ("browse", json!({"browseId":"FEmusic_home"})),
        Feed::Charts => (
            "browse",
            json!({"browseId":"FEmusic_charts","formData":{"selectedValues":["EC"]}}),
        ),
        Feed::Artist(id, name) if id.is_empty() => {
            let (rows, _) = load(a, &Feed::Search(name.clone()), version)?;
            let Some(s) = rows
                .iter()
                .find(|s| !s.channel.is_empty() && s.artist.to_lowercase() == name.to_lowercase())
            else {
                return Err("No se encontró un perfil verificado para ese nombre".into());
            };
            return load(a, &Feed::Artist(s.channel.clone(), name.clone()), version);
        }
        Feed::Artist(id, _) | Feed::Album(id, _) => ("browse", json!({"browseId":id})),
        Feed::Search(q) => ("search", json!({"query":q})),
        Feed::Radio(id, _) => (
            "next",
            json!({"videoId":id,"playlistId":format!("RDAMVM{id}"),"isAudioOnly":true,"enablePersistentPlaylistPanel":true}),
        ),
    };
    body["context"] = json!({"client":{"clientName":"WEB_REMIX","clientVersion":version,"hl":"es","gl":"EC","utcOffsetMinutes":-300}});
    let response = a
        .post(&format!(
            "{BASE}/youtubei/v1/{endpoint}?alt=json&prettyPrint=false"
        ))
        .set("Origin", BASE)
        .set("Accept-Language", "es-EC,es;q=0.9")
        .send_json(&body)?;
    let mut root: Value = serde_json::from_slice(&read(response, 12_000_000)?)?;
    if matches!(feed, Feed::Charts) {
        if let Some(id) = playlist(&root["contents"]) {
            let req = json!({"context":body["context"],"browseId":id});
            let r = a
                .post(&format!(
                    "{BASE}/youtubei/v1/browse?alt=json&prettyPrint=false"
                ))
                .set("Origin", BASE)
                .send_json(req)?;
            root = serde_json::from_slice(&read(r, 12_000_000)?)?;
        }
    }
    let mut result = vec![];
    let mut seen = HashSet::new();
    if let Feed::Radio(id, _) = feed {
        seen.insert(id.clone());
    }
    let profile = if let Feed::Artist(id, name) = feed {
        let info = artist_profile(&root, id, name);
        if let Some(shelf) = find(&root["contents"], "musicShelfRenderer") {
            collect(shelf, &mut seen, &mut result)
        }
        if result.is_empty() {
            collect(&root["contents"], &mut seen, &mut result);
        }
        for s in &mut result {
            if s.channel.is_empty() {
                s.artist = info.name.clone();
                s.channel = id.clone();
            }
        }
        Some(info)
    } else if matches!(feed, Feed::Album(..)) {
        result = album_songs(&root);
        None
    } else {
        collect(&root["contents"], &mut seen, &mut result);
        None
    };
    if result.is_empty() && profile.is_none() {
        return Err("No hay pistas".into());
    }
    Ok((result, profile))
}
pub fn cover(a: &ureq::Agent, url: &str) -> Option<ColorImage> {
    // Album tiles may be supplied as tiny list thumbnails.
    if let Some((base, size)) = url.rsplit_once("=w") {
        if size.starts_with("120-h120-")
            || size.starts_with("60-h60-")
            || size.starts_with("226-h226-")
        {
            let hi = format!("{base}=w384-h384-l90-rj");
            if let Some(pic) = read_cover(a, &hi) {
                return Some(pic);
            }
        }
    }
    read_cover(a, url)
}
fn read_cover(a: &ureq::Agent, url: &str) -> Option<ColorImage> {
    let u = url::Url::parse(url).ok()?;
    if u.scheme() != "https"
        || !matches!(
            u.host_str()?,
            "lh3.googleusercontent.com"
                | "yt3.googleusercontent.com"
                | "i.ytimg.com"
                | "i1.ytimg.com"
                | "i9.ytimg.com"
                | "yt3.ggpht.com"
        )
    {
        return None;
    }
    let data = read(a.get(url).call().ok()?, 2_000_000).ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(16 << 20);
    reader.limits(limits);
    let source = reader.decode().ok()?;
    let side = source.width().min(source.height()).clamp(1, 384);
    let img = source
        .resize_to_fill(side, side, image::imageops::FilterType::Triangle)
        .into_rgb8();
    Some(ColorImage::from_rgb(
        [side as usize, side as usize],
        img.as_raw(),
    ))
}
enum Answer {
    Songs(Vec<Song>, Option<Box<Profile>>),
    More(Vec<Song>),
    Photo(String, ColorImage),
    Failed,
}
pub struct Online {
    pub feed: Feed,
    pub songs: Vec<Song>,
    pub pics: HashMap<String, TextureHandle>,
    pub colors: HashMap<String, [Color32; 2]>,
    pub profile: Option<Profile>,
    pub portraits: HashMap<String, TextureHandle>,
    pub input: String,
    pub loading: bool,
    pub failed: bool,
    pub started: bool,
    tx: mpsc::Sender<(usize, Feed)>,
    rx: Receiver<(usize, Answer)>,
    seq: Arc<AtomicUsize>,
}
impl Online {
    pub fn new(ctx: &Context) -> Self {
        let (tx, requests) = mpsc::channel::<(usize, Feed)>();
        let (output, rx) = mpsc::sync_channel(12);
        let seq = Arc::new(AtomicUsize::new(0));
        let active = seq.clone();
        let wake = ctx.clone();
        thread::spawn(move || {
            let mut ver = String::new();
            while let Ok((n, feed)) = requests.recv() {
                if n != active.load(Ordering::Relaxed) {
                    continue;
                }
                let result =
                    agent().and_then(|a| load(&a, &feed, &mut ver).map(|songs| (a, songs)));
                if n != active.load(Ordering::Relaxed) {
                    continue;
                }
                let Ok((a, (songs, profile))) = result else {
                    ver.clear();
                    let _ = output.send((n, Answer::Failed));
                    wake.request_repaint();
                    continue;
                };
                let mut batch: Vec<_> = songs
                    .iter()
                    .map(|s| (s.id.clone(), s.art.clone()))
                    .collect();
                if matches!(feed, Feed::Album(..)) {
                    let mut unique = HashSet::new();
                    batch.retain(|(_, url)| unique.insert(url.clone()));
                }
                if let Some(info) = &profile {
                    if !info.image.is_empty() {
                        batch.insert(0, ("portrait".to_owned(), info.image.clone()));
                    }
                    batch.extend(info.artwork.iter().cloned());
                }
                if output
                    .send((n, Answer::Songs(songs.clone(), profile.map(Box::new))))
                    .is_err()
                {
                    break;
                }
                wake.request_repaint();
                if feed == Feed::Home && songs.len() < 48 && !songs.is_empty() {
                    let (out, a, active, wake, mut version) = (
                        output.clone(),
                        a.clone(),
                        active.clone(),
                        wake.clone(),
                        ver.clone(),
                    );
                    let seed = songs[0].id.clone();
                    let mut seen: HashSet<_> = songs.iter().map(|s| s.id.clone()).collect();
                    thread::spawn(move || {
                        let Ok((rows, _)) =
                            load(&a, &Feed::Radio(seed, String::new()), &mut version)
                        else {
                            return;
                        };
                        let count = 48 - seen.len();
                        let more: Vec<_> = rows
                            .into_iter()
                            .filter(|s| seen.insert(s.id.clone()))
                            .take(count)
                            .collect();
                        if active.load(Ordering::Relaxed) != n
                            || out.send((n, Answer::More(more.clone()))).is_err()
                        {
                            return;
                        }
                        wake.request_repaint();
                        for song in more {
                            if active.load(Ordering::Relaxed) != n {
                                break;
                            }
                            if let Some(pic) = cover(&a, &song.art) {
                                if out.send((n, Answer::Photo(song.id, pic))).is_err() {
                                    break;
                                }
                                wake.request_repaint();
                            }
                        }
                    });
                }
                for lane in 0..3 {
                    let (a, wake, active, out) =
                        (a.clone(), wake.clone(), active.clone(), output.clone());
                    let group: Vec<_> = batch.iter().skip(lane).step_by(3).cloned().collect();
                    thread::spawn(move || {
                        for (id, art) in group {
                            if active.load(Ordering::Relaxed) != n {
                                break;
                            }
                            if let Some(pic) = cover(&a, &art) {
                                if out.send((n, Answer::Photo(id, pic))).is_err() {
                                    break;
                                }
                                wake.request_repaint();
                            }
                        }
                    });
                }
            }
        });
        Self {
            feed: Feed::Home,
            songs: vec![],
            pics: HashMap::new(),
            colors: HashMap::new(),
            profile: None,
            portraits: HashMap::new(),
            loading: false,
            failed: false,
            input: String::new(),
            started: false,
            tx,
            rx,
            seq,
        }
    }
    pub fn request(&mut self, feed: Feed) {
        let n = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        self.started = true;
        self.failed = false;
        self.loading = true;
        if self.feed != feed {
            self.pics.clear();
            self.colors.clear();
            self.profile = None;
            self.songs.clear()
        }
        self.feed = feed;
        let _ = self.tx.send((n, self.feed.clone()));
    }
    pub fn poll(&mut self, ctx: &Context) {
        for (n, result) in self.rx.try_iter() {
            if n != self.seq.load(Ordering::Relaxed) {
                continue;
            }
            match result {
                Answer::Failed => {
                    self.failed = true;
                    self.loading = false
                }
                Answer::More(items) => self.songs.extend(items),
                Answer::Songs(items, profile) => {
                    self.profile = profile.map(|p| *p);
                    self.songs = items;
                    self.loading = false;
                    self.colors
                        .retain(|id, _| self.songs.iter().any(|s| s.id == *id));
                    self.pics
                        .retain(|id, _| self.songs.iter().any(|s| s.id == *id));
                }
                Answer::Photo(id, img) => {
                    let palette = media::palette(&img);
                    let tex = ctx.load_texture("Carátula", img, TextureOptions::LINEAR);
                    if id == "portrait" || id.starts_with("UC") && id.len() > 11 {
                        let key = if id == "portrait" {
                            self.profile
                                .as_ref()
                                .map(|p| p.channel.clone())
                                .unwrap_or_default()
                        } else {
                            id.clone()
                        };
                        if self.portraits.len() >= 24 {
                            self.portraits.clear();
                        }
                        self.portraits.insert(key, tex.clone());
                    }
                    if matches!(self.feed, Feed::Album(..)) {
                        if let Some(source) = self.songs.iter().find(|t| t.id == id) {
                            for t in self.songs.iter().filter(|t| t.art == source.art) {
                                self.colors.insert(t.id.clone(), palette);
                                self.pics.insert(t.id.clone(), tex.clone());
                            }
                        }
                    } else {
                        self.colors.insert(id.clone(), palette);
                        self.pics.insert(id, tex);
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn album_uses_its_cover_and_excludes_suggestions() {
        let item = json!({"musicResponsiveListItemRenderer":{"title":{"runs":[{"text":"Luz"}]},"playlistItemData":{"videoId":"abcdefghijk"}}});
        let root = json!({"contents":{"musicResponsiveHeaderRenderer":{"thumbnail":{"thumbnails":[{"url":"cover"}]},"straplineTextOne":{"runs":[{"text":"Mar","navigationEndpoint":{"browseEndpoint":{"browseId":"UCtest"}}}]}},"musicShelfRenderer":{"contents":[item]},"other":{"musicTwoRowItemRenderer":{"title":{"runs":[{"text":"Extra"}]},"videoId":"12345678901"}}}});
        let result = album_songs(&root);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].art, "cover");
        assert_eq!(result[0].artist, "Mar");
        assert_eq!(result[0].channel, "UCtest");
    }
    #[test]
    fn check_collection() {
        let fixture = json!({"musicResponsiveListItemRenderer":{"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Noche"}]}}}],"playlistItemData":{"videoId":"abcdefghijk"}}});
        let mut out = vec![];
        collect(&json!([fixture, fixture]), &mut HashSet::new(), &mut out);
        assert_eq!(out.len(), 1);
        assert!(!valid_id("../?not-safe"));
    }
    #[test]
    #[ignore = "Acceso a metadatos públicos"]
    fn live_metadata() {
        let a = agent().unwrap();
        let mut ver = String::new();
        let (songs, _) = load(&a, &Feed::Home, &mut ver).unwrap();
        println!(
            "Inicio {} / miniatura {}",
            songs.len(),
            cover(&a, &songs[0].art).is_some()
        );
        let (_, profile) = load(
            &a,
            &Feed::Artist("UCDaQK4nrsvz27YzufrhJfgg".into(), "Aventura".into()),
            &mut ver,
        )
        .unwrap();
        let info = profile.unwrap();
        let (id, name) = info.albums.first().unwrap().clone();
        let (album, _) = load(&a, &Feed::Album(id, name.clone()), &mut ver).unwrap();
        assert!(album.iter().all(|s| !s.art.is_empty()));
        assert!(cover(&a, &album[0].art).is_some());
        println!(
            "{} · {} portadas · {} · {} canciones · {}",
            info.name,
            info.artwork.len(),
            name,
            album.len(),
            album[0].artist
        );
        for f in [
            Feed::Artist(songs[0].channel.clone(), songs[0].artist.clone()),
            Feed::Charts,
            Feed::Search("Música electrónica".into()),
            Feed::Radio(songs[0].id.clone(), songs[0].name.clone()),
        ] {
            let rows = load(&a, &f, &mut ver);
            println!("{} {:?}", f.title(), rows.as_ref().map(|v| v.0.len()));
            assert!(rows.is_ok());
        }
    }
}
