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
#[derive(Default, Clone, PartialEq, Hash)]
pub enum Feed {
    #[default]
    Home,
    Charts(String),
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
            Self::Charts(code) => format!("Top {}", region_name(code)),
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
pub fn is_credit(s: &str) -> bool {
    let text = s.trim().to_lowercase();
    !matches!(
        text.as_str(),
        "" | "canción"
            | "cancion"
            | "song"
            | "vídeo"
            | "video"
            | "single"
            | "álbum"
            | "album"
            | "youtube music"
            | "artista"
            | "artist"
    ) && text.chars().any(char::is_alphabetic)
        || (!text.is_empty() && text.chars().all(|c| c.is_ascii_digit()))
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
        .find(|r| channel(r).starts_with("UC") && r["text"].as_str().is_some_and(is_credit));
    let artist = run
        .and_then(|r| r["text"].as_str())
        .or_else(|| {
            sources
                .iter()
                .flat_map(|x| x["runs"].as_array().into_iter().flatten())
                .filter_map(|r| r["text"].as_str())
                .map(str::trim)
                .find(|s| is_credit(s))
        })
        .or_else(|| sources.iter().map(|x| label(x)).find(|s| is_credit(s)))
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
    timed_agent(10)
}
// A progressive response can stay open for the entire song. Limit socket
// inactivity without imposing the catalog's total deadline on playback.
pub fn media_agent() -> Fallible<ureq::Agent> {
    static SHARED: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    if let Some(a) = SHARED.get() { return Ok(a.clone()); }
    let tls = native_tls::TlsConnector::new()?;
    let agent = ureq::AgentBuilder::new()
        .user_agent(UA)
        .tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .timeout_write(Duration::from_secs(5))
        .build();
    Ok(SHARED.get_or_init(|| agent).clone())
}
fn timed_agent(seconds: u64) -> Fallible<ureq::Agent> {
    let tls = native_tls::TlsConnector::new()?;
    Ok(ureq::AgentBuilder::new()
        .user_agent(UA)
        .tls_connector(Arc::new(tls))
        .timeout(Duration::from_secs(seconds))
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
    pub verified: bool,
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
fn biography(text: &str) -> String {
    let mut end = text.len();
    for marker in ["Fuente:", "Source:", "Fuente ·", "Fuente :", "Fuente："] {
        if let Some(pos) = text.rfind(marker) {
            if pos == 0 || text[..pos].ends_with(char::is_whitespace) {
                end = end.min(pos);
            }
        }
    }
    text[..end].trim_end().chars().take(2600).collect()
}
pub fn artist_profile(root: &Value, channel: &str, name: &str) -> Profile {
    let header = &root["header"];
    let h = find(header, "musicImmersiveHeaderRenderer")
        .or_else(|| find(header, "musicVisualHeaderRenderer"))
        .or_else(|| find(header, "musicResponsiveHeaderRenderer"))
        .or_else(|| find(header, "musicDetailHeaderRenderer"))
        .or_else(|| find(&root["contents"],"musicResponsiveHeaderRenderer"))
        .unwrap_or(header);
    let desc = find(&root["contents"], "musicDescriptionShelfRenderer")
        .map(|s| &s["description"])
        .unwrap_or(&h["description"]);
    let photo = [&h["thumbnail"],&h["foregroundThumbnail"],&h["avatar"],&h["background"],&root["background"]]
        .into_iter().find_map(|part|find(part,"thumbnails"))
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .rev()
                .find(|v| v["width"].as_u64().unwrap_or_default() <= 1280)
                .or_else(|| a.first())
        });
    let mut info = Profile {
        verified: find(&h["badges"],"iconType").and_then(Value::as_str)
            .is_some_and(|kind| matches!(kind,"CHECK_CIRCLE_THICK"|"VERIFIED"|"OFFICIAL_ARTIST_BADGE")) ||
            find(&h["badges"],"style").and_then(Value::as_str)
                .is_some_and(|style| matches!(style,"BADGE_STYLE_TYPE_VERIFIED"|"BADGE_STYLE_TYPE_VERIFIED_ARTIST")) ,
        channel: channel.into(),
        name: if label(&h["title"]).is_empty(){name}else{label(&h["title"])}.into(),
        bio: biography(label(desc)),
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

static RECENT: std::sync::Mutex<Option<(std::time::Instant, String)>> =
    std::sync::Mutex::new(None);
fn version_for(a: &ureq::Agent, version: &mut String) -> Fallible<()> {
    if version.is_empty() {
        if let Some((_, text)) = RECENT
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .filter(|(t, _)| t.elapsed().as_secs() < 900)
        {
            *version = text;
            return Ok(());
        }
        let html = String::from_utf8(read(a.get(HOME).call()?, 4_000_000)?)?;
        *version = html
            .split_once("\"INNERTUBE_CLIENT_VERSION\":\"")
            .and_then(|(_, v)| v.split('"').next())
            .filter(|s| s.len() < 64 && s.chars().all(|c| c.is_ascii_digit() || c == '.'))
            .ok_or("Falta versión")?
            .into();
        if let Ok(mut g) = RECENT.lock() {
            *g = Some((std::time::Instant::now(), version.clone()));
        }
    }
    Ok(())
}

// Reuse the catalogue session. Never fetch the home page on the audio path.
pub(crate) fn player_metadata(id: &str, timeout: Duration) -> Option<Value> {
    let version = RECENT.lock().ok()?.clone()
        .filter(|(t, _)| t.elapsed() < Duration::from_secs(900))?.1;
    let a = media_agent().ok()?;
    let request = json!({"videoId": id, "context":{"client":{
        "clientName":"WEB_REMIX", "clientVersion":version, "hl":"es","gl":"EC"
    }}});
    let response = a.post(&format!("{BASE}/youtubei/v1/player?prettyPrint=false"))
        .set("Origin", BASE).timeout(timeout).send_json(request);
    let body = match response {
        Ok(r) => read(r, 1_500_000).ok()?,
        Err(ureq::Error::Status(429, _)) => return Some(json!({"playabilityStatus":{"status":"RATE_LIMIT"}})),
        Err(ureq::Error::Status(401, _)) => return Some(json!({"playabilityStatus":{"status":"LOGIN_REQUIRED"}})),
        Err(ureq::Error::Status(403, _)) => return Some(json!({"playabilityStatus":{"status":"RESTRICTED"}})),
        _ => return None,
    };
    serde_json::from_slice(&body).ok()
}

fn paired(item: &Value, id: &str) -> Option<String> {
    if let Some(v) = item.get("playlistPanelVideoWrapperRenderer") {
        let main = &v["primaryRenderer"]["playlistPanelVideoRenderer"];
        if main["videoId"] == id {
            if find(main, "musicVideoType").and_then(Value::as_str) == Some("MUSIC_VIDEO_TYPE_OMV")
            {
                return Some(id.into());
            }
            return v["counterpart"].as_array()?.iter().find_map(|alt| {
                let row = &alt["counterpartRenderer"]["playlistPanelVideoRenderer"];
                if find(row, "musicVideoType").and_then(Value::as_str)
                    == Some("MUSIC_VIDEO_TYPE_ATV")
                {
                    return None;
                }
                row["videoId"]
                    .as_str()
                    .filter(|k| valid_id(k) && *k != id)
                    .map(str::to_owned)
            });
        }
    }
    match item {
        Value::Array(a) => a.iter().find_map(|v| paired(v, id)),
        Value::Object(m) => m.values().find_map(|v| paired(v, id)),
        _ => None,
    }
}

fn clip_text(v: &str) -> String {
    v.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            _ => c,
        })
        .collect()
}

// Match the recording, allowing credits and presentation tags to differ.
// Keep edition names (live/remix/cover etc.) significant.
fn video_artist(s: &str) -> String {
    let s = clip_text(s);
    s.trim_end_matches("topic").trim_end_matches("vevo")
        .trim_end_matches("oficial").trim_end_matches("official").to_owned()
}
fn primary_artist(s: &str) -> String {
    let mut first = s.to_lowercase();
    for sep in [" feat. ", " ft. ", " x ", " & ", ", ", " con "] {
        if let Some((v,_)) = first.split_once(sep) { first = v.to_owned(); }
    }
    video_artist(&first)
}
fn video_title(s: &str) -> String {
    // An album is often appended after the official video marker.
    // Do not drop edition names from titles without that marker.
    let head = s.split_once('|').map(|(left,_)|left).filter(|left| {
        let key = clip_text(left);
        ["videooficial","officialvideo","officialmusicvideo","videoclipoficial"]
            .iter().any(|tag| key.ends_with(tag))
    });
    let mut name = head.unwrap_or(s).to_lowercase();
    for tag in ["(feat. ", "[feat. ", "(ft. ", "[ft. ", "(feat ", "(ft "] {
        if let Some(i) = name.find(tag) {
            if let Some(end) = name[i..].find([')',']']) {
                name.replace_range(i..=i+end, "");
            }
        }
    }
    let mut name = clip_text(&name);
    for _ in 0..3 {
        let Some(base) = ["1080p","4k","hd","officialmusicvideo","officialhdvideo",
            "officialvideoclip","videomusicaloficial","videoclipofficial","officialvideo",
            "videoclipoficial","videooficial","officialmv","musicvideo","videoclip",
            "officialaudio","audiooficial","officiallyricvideo","lyricvideo","letra","mv"]
            .iter().find_map(|suffix| name.strip_suffix(suffix).filter(|v| !v.is_empty()))
            else {break};
        name = base.to_owned();
    }
    name
}
fn same_video(song: &Song, title: &str, owner: &str, same_channel: bool) -> bool {
    let artist = video_artist(&song.artist);
    let first = primary_artist(&song.artist);
    let author = video_artist(owner);
    let raw = clip_text(title);
    if clip_text(owner).ends_with("topic") || ["officialaudio","audiooficial","lyricvideo","visualizer"]
        .iter().any(|x| raw.contains(x)) || raw.ends_with("letra") {return false}
    if !same_channel && (author.is_empty() || author == "youtubemusic"
        || author != artist && author != first) {return false}
    let name = video_title(&song.name);
    let target = video_title(title);
    if name.is_empty() || target.is_empty() {return false}
    name == target || [&artist,&first,&author].iter().any(|a| !a.is_empty() &&
        (target == format!("{a}{name}") || target == format!("{name}{a}") ||
         name == format!("{a}{target}")))
}

#[test]
fn video_credits_and_versions() {
    let song = Song {name:"Azul (feat. Mar)".into(), artist:"Cielo - Topic".into(),
        channel:String::new(),id:"abcdefghijk".into(),art:String::new()};
    assert!(same_video(&song,"Cielo - Azul (Vídeo Oficial) | Mar abierto","Cielo",false));
    assert!(!same_video(&song,"Cielo - Azul | Remix","Cielo",false));
    assert!(same_video(&song,"Cielo - Azul (Vídeo Oficial) 4K","CieloVEVO", false));
    assert!(same_video(&song,"Azul (ft. Mar) [Official Music Video]","Cielo", false));
    assert!(!same_video(&song,"Azul (Remix)","Cielo",false));
    assert!(!same_video(&song,"Azul (Audio Oficial)","Cielo",true));
    assert!(!same_video(&song,"Azul","Otro",false));
    let song = Song {artist:"Cielo & Mar".into(),..song};
    assert!(same_video(&song,"Cielo & Mar - Azul","Cielo",false));
}

// Public YouTube search metadata, as a fallback for tracks without a paired video.
// Never treat an arbitrary first search result as a match.
#[cfg(test)]
fn youtube_match(v: &Value, song: &Song) -> Option<String> {
    clips::ranked(v,song,0).into_iter().next().map(|x|x.1)
}
mod clips;
// rank, video ID, original title, publisher
pub type Clip=(u8,String,String,String);
pub fn youtube_videos(song: &Song,seconds:u32) -> Option<Vec<Clip>> {
    if song.name.is_empty() || song.artist.is_empty() {
        return None;
    }
    let a = timed_agent(6).ok()?;
    let r = a
        .get("https://www.youtube.com/results")
        .query(
            "search_query",
            &format!("{} {} video", song.artist, song.name),
        )
        .query("hl", "es")
        .call()
        .ok()?;
    let raw = String::from_utf8(read(r, 6_000_000).ok()?).ok()?;
    let (_, data) = raw
        .split_once("var ytInitialData = ")
        .or_else(|| raw.split_once("ytInitialData = "))
        .or_else(|| raw.split_once("ytInitialData="))
        .or_else(|| raw.split_once("window[\"ytInitialData\"] = "))?;
    let rows = serde_json::Deserializer::from_str(data.trim_start())
        .into_iter::<Value>()
        .next()?
        .ok()?;
    Some(clips::ranked(&rows["contents"],song,seconds))
}
#[test]
fn youtube_rejects_mismatches_and_static_audio() {
    let s = Song {
        id: "abcdefghijk".into(),
        name: "Azul".into(),
        artist: "Cielo".into(),
        channel: String::new(),
        art: String::new(),
    };
    let row = |t: &str, a: &str| json!({"videoRenderer":{"videoId":"11122233344","ownerText":{"runs":[{"text":a}]},"title":{"runs":[{"text":t}]},"lengthText":{"simpleText":"3:54"}}});
    assert_eq!(
        youtube_match(&row("Cielo – Azul (Video Oficial)", "CíeloVEVO"), &s).as_deref(),
        Some("11122233344")
    );
    let mut multi = row("Cielo – ", "Cielo");
    multi["videoRenderer"]["title"]["runs"] = json!([{"text":"Cielo – "},{"text":"Azul"},{"text":" (Official Video)"}]);
    assert!(youtube_match(&multi,&s).is_some());
    assert!(youtube_match(&row("Azul", "Otro"), &s).is_none());
    assert!(youtube_match(
        &row("Cielo - Azul (Video musical oficial)", "Cielo Oficial"),
        &s
    )
    .is_some());
    assert!(youtube_match(&row("Azul", "Cielo - Topic"), &s).is_none());
    for t in ["Azul (live)", "Azul (Letra)"] {
        assert!(youtube_match(&row(t,"Cielo"),&s).is_some());
    }
    for t in [
        "Azul remix",
        "Azul (Official Audio)",
        "Azul Cover",
    ] {
        assert!(youtube_match(&row(t, "Cielo"), &s).is_none())
    }
}
fn video_row<'a>(v: &'a Value, id: &str) -> Option<&'a Value> {
    if let Some(main) = v
        .get("playlistPanelVideoRenderer")
        .filter(|main| main["videoId"].as_str() == Some(id))
    {
        return Some(main);
    }
    match v {
        Value::Object(map) => map.values().find_map(|v| video_row(v, id)),
        Value::Array(list) => list.iter().find_map(|v| video_row(v, id)),
        _ => None,
    }
}
pub fn video_id(id: &str) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    let a = timed_agent(7).ok()?;
    let mut version = String::new();
    version_for(&a, &mut version).ok()?;
    let data = json!({"videoId":id,"isAudioOnly":false,"context":{"client":{"clientName":"WEB_REMIX","clientVersion":version,"hl":"es","gl":"EC"}}});
    let reply = a
        .post(&format!("{BASE}/youtubei/v1/next?prettyPrint=false"))
        .set("Origin", BASE)
        .send_json(data)
        .ok()?;
    let root = serde_json::from_slice(&read(reply, 6_000_000).ok()?).ok()?;
    if let Some(other) = paired(&root, id) {
        return Some(other);
    }
    let main = video_row(&root, id)?;
    let kind = find(main, "musicVideoType")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if matches!(kind, "MUSIC_VIDEO_TYPE_OMV" | "MUSIC_VIDEO_TYPE_UGC") {
        return Some(id.into());
    }
    None
}
pub fn find_videos(song: &Song, seconds:u32, stop:&std::sync::atomic::AtomicBool) -> Vec<Clip> {
    let mut picks=Vec::new();
    let Ok(a)=timed_agent(6) else {return picks};
    let mut version=String::new();
    if version_for(&a,&mut version).is_err(){return picks}
    for params in ["EgWKAQIQAWoKEAkQBRAKEAMQBA%3D%3D", ""] {
        if stop.load(Ordering::Acquire){break}
        let suffix=if params.is_empty(){""}else{" video oficial"};
        let mut query = json!({"query":format!("{} {}{}",song.artist,song.name,suffix),"context":{"client":{"clientName":"WEB_REMIX","clientVersion":version,"hl":"es","gl":"EC"}}});
        if !params.is_empty() {
            query["params"] = params.into();
        }
        let Ok(response) = a
            .post(&format!("{BASE}/youtubei/v1/search?prettyPrint=false"))
            .set("Origin", BASE)
            .send_json(query)
        else {
            continue;
        };
        let Some(rows) = read(response, 6_000_000)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        else {
            continue;
        };
        picks.extend(clips::ranked(&rows, song,seconds));
        if picks.iter().any(|v|v.0<=1){break}
    }
    picks
}
mod artists;
fn load(a:&ureq::Agent,feed:&Feed,version:&mut String)->Fallible<PageData>{
    if let Feed::Artist(id,name)=feed{
        version_for(a,version)?;
        return artists::resolve(a,id,name,version)
    }
    load_page(a,feed,version)
}
fn load_page(a: &ureq::Agent, feed: &Feed, version: &mut String) -> Fallible<PageData> {
    version_for(a, version)?;
    let (endpoint, mut body) = match feed {
        Feed::Home => ("browse", json!({"browseId":"FEmusic_home"})),
        Feed::Charts(code) => (
            "browse",
            json!({"browseId":"FEmusic_charts","formData":{"selectedValues":[code]}}),
        ),
        Feed::Artist(id, _) | Feed::Album(id, _) => ("browse", json!({"browseId":id})),
        Feed::Search(q) => ("search", json!({"query":q})),
        Feed::Radio(id, _) => (
            "next",
            json!({"videoId":id,"playlistId":format!("RDAMVM{id}"),"isAudioOnly":true,"enablePersistentPlaylistPanel":true}),
        ),
    };
    let region = if let Feed::Charts(code) = feed {
        code.as_str()
    } else {
        "EC"
    };
    body["context"] =
        json!({"client":{"clientName":"WEB_REMIX","clientVersion":version,"hl":"es","gl":region}});
    let response = a
        .post(&format!(
            "{BASE}/youtubei/v1/{endpoint}?alt=json&prettyPrint=false"
        ))
        .set("Origin", BASE)
        .set("Accept-Language", "es-EC,es;q=0.9")
        .send_json(&body)?;
    let mut root: Value = serde_json::from_slice(&read(response, 12_000_000)?)?;
    if matches!(feed, Feed::Charts(_)) {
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
            if s.channel.is_empty() && (!is_credit(&s.artist) || video_artist(&s.artist)==video_artist(&info.name)) {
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
#[cfg(test)]
pub fn cover(a: &ureq::Agent, url: &str) -> Option<ColorImage> {
    cached_cover(a, url, 384)
}
// Connect sends the album picture, never a file path or an arbitrary network location.
pub(crate) fn album_picture(value: &str) -> Option<&str> {
    if value.len()>700 || value.chars().any(char::is_control) {return None}
    let u=url::Url::parse(value).ok()?;
    (u.scheme()=="https" && u.username().is_empty() && u.password().is_none()
        && u.port().is_none() && u.query().is_none() && u.fragment().is_none()
        && matches!(u.host_str()?, "lh3.googleusercontent.com"|"yt3.googleusercontent.com"|"yt3.ggpht.com")
        && u.path().len()>1).then_some(value)
}
pub(crate) fn connected_art(id:&str, value:&str)->String {
    album_picture(value).map(str::to_owned)
        .unwrap_or_else(||format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}
fn video_tile(url:&str)->bool{
    url.split('?').next().is_some_and(|s| s.contains(".ytimg.com/vi") &&
        ["hqdefault.jpg","hqdefault.webp","default.jpg","sddefault.jpg"].iter().any(|name|s.ends_with(&format!("/{name}"))))
}
fn unframe(source:image::DynamicImage,url:&str)->image::DynamicImage{
    let (w,h)=(source.width(),source.height());
    // The 4:3 thumbnail holds a 16:9 frame, often itself a pillarboxed square.
    if !video_tile(url)||w<120||w*3!=h*4{return source}
    let rgb=source.to_rgb8();
    let dark=|y:u32|(1..20).filter(|&k| rgb.get_pixel(w*k/20,y).0.iter().all(|&v|v<30)).count()>=18;
    if ![h/30,h/11,h-1-h/30,h-1-h/11].into_iter().all(dark){return source}
    let size=(w*9/16).saturating_sub(2).max(1);
    source.crop_imm((w-size)/2,(h-size)/2,size,size)
}

#[cfg(test)]
mod connected_art_tests{
    use super::*;
    #[test]
    fn crop_only_letterboxed_video_thumbnails(){
        let url=connected_art("abcdefghijk","file:///private");
        assert_eq!(url,"https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg");
        assert_eq!(connected_art("abcdefghijk","https://lh3.googleusercontent.com/album"),"https://lh3.googleusercontent.com/album");
        assert!(album_picture("https://lh3.googleusercontent.com.evil.invalid/cover").is_none());
        let rgb=image::RgbImage::from_fn(480,360,|x,y|image::Rgb(if !(45..315).contains(&y){[0,0,0]}else if !(105..375).contains(&x){[90,60,10]}else{[200,150,50]}));
        let img=image::DynamicImage::ImageRgb8(rgb);
        assert_eq!(unframe(img.clone(),"https://lh3.googleusercontent.com/cover").width(),480);
        let tile=unframe(img,&url);
        assert_eq!(tile.width(),tile.height());
        assert!(tile.to_rgb8().pixels().all(|p|p.0==[200,150,50]));
        let plain=image::RgbImage::from_pixel(480,360,image::Rgb([120,100,20]));
        assert_eq!(unframe(image::DynamicImage::ImageRgb8(plain),&url).width(),480);
    }
}
pub fn cached_cover(a: &ureq::Agent, url: &str, side: u32) -> Option<ColorImage> {
    let epoch = crate::storage::generation();
    // Old square cache files may contain the baked-in bars.
    let path = if video_tile(url) || small_square(url).is_some() {crate::storage::artwork(&format!("square-v3:{url}"))}
        else {crate::storage::artwork(url)};
    if let Some(img) = path.as_deref().and_then(|p| crate::storage::read(p, side)) {
        return Some(img);
    }
    let pic = fetch_cover(a, url)?;
    if let Some(p) = path {
        let _ = crate::storage::save(&p, &pic, epoch);
    }
    Some(thumbnail(pic, side as usize))
}
pub fn song_art(a:&ureq::Agent,id:&str,url:&str,side:u32)->Option<ColorImage>{
    cached_cover(a,url,side).or_else(||{
        if !valid_id(id){return None}
        let fallback=format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg");
        if url==fallback{return None}
        cached_cover(a,&fallback,side)
    })
}
fn small_square(url:&str)->Option<&str>{
    let (base,size)=url.rsplit_once("=w")?;
    let (w,h)=size.split_once("-h")?;
    (w.parse::<u32>().is_ok_and(|n|n>0&&n<512) && h.split('-').next()==Some(w)).then_some(base)
}
fn fetch_cover(a: &ureq::Agent, url: &str) -> Option<ColorImage> {
    if let Some(base) = small_square(url) {
        if let Some(pic) = read_cover(a, &format!("{base}=w512-h512-l90-rj")) {
            return Some(pic);
        }
    }
    read_cover(a, url)
}
fn read_cover(a: &ureq::Agent, url: &str) -> Option<ColorImage> {
    let absolute;
    let url=if url.starts_with("//"){absolute=format!("https:{url}");absolute.as_str()}else{url};
    let u = url::Url::parse(url).ok()?;
    if !u.username().is_empty() || u.password().is_some() || u.port().is_some() || u.scheme() != "https"
        || !matches!(
            u.host_str()?,
            "lh3.googleusercontent.com"
                | "yt3.googleusercontent.com"
                | "i.ytimg.com"
                | "i1.ytimg.com"
                | "i2.ytimg.com" | "i3.ytimg.com" | "i4.ytimg.com"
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
    let source = unframe(reader.decode().ok()?,url);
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
fn thumbnail(pic: ColorImage, limit: usize) -> ColorImage {
    if pic.width() <= limit {
        return pic;
    }
    let mut out = ColorImage::new([limit, limit], Color32::BLACK);
    for y in 0..limit {
        for x in 0..limit {
            out[(x, y)] = pic[(x * pic.width() / limit, y * pic.height() / limit)];
        }
    }
    out
}

fn portrait(a: &ureq::Agent, id: &str, name:&str, ver: &mut String) -> Option<ColorImage> {
    let epoch = crate::storage::generation();
    let path = crate::storage::portrait(id).or_else(||crate::storage::artwork(&format!("artist-face:{id}")));
    if let Some(pic) = path.as_deref().and_then(|p|crate::storage::read(p,160)) {
        return Some(pic);
    }
    let photo = if crate::storage::channel(id){
        load(a,&Feed::Artist(id.into(),String::new()),ver).ok().and_then(|(_,p)|p)
            .filter(|p|name.is_empty()||p.name.is_empty()||artists::compatible(name,&p.name))
            .and_then(|p|cached_cover(a,&p.image,192))
    }else{None}.or_else(||{
        if name.is_empty(){return None}
        version_for(a,ver).ok()?;
        let card=artists::lookup_photo(a,name,ver)?;
        cached_cover(a,&card,192)
    })?;
    if let Some(p)=path {let _ = crate::storage::save(&p, &photo, epoch);}
    Some(photo)
}
// A side panel request must never replace the current page or playback queue.
#[derive(Default)]
pub struct ArtistCard {
    target: Option<Feed>,
    pending: Option<Receiver<Option<Profile>>>,
    pub info: Option<Profile>,
}
impl ArtistCard {
    pub fn load(
        &mut self,
        ctx: &Context,
        key: &str,
        name: &str,
        current: Option<&Profile>,
    ) -> bool {
        let target = Feed::Artist(key.into(), name.into());
        if self.target.as_ref() != Some(&target) {
            self.target = Some(target.clone());
            self.info = None;
            self.pending = None;
            if let Some(p) = current.filter(|p| {
                if key.is_empty() {
                    p.name.eq_ignore_ascii_case(name)
                } else {
                    p.channel == key
                }
            }) {
                self.info = Some(p.clone());
            } else if !name.is_empty() || !key.is_empty() {
                let (tx, rx) = mpsc::channel();
                self.pending = Some(rx);
                let ctx = ctx.clone();
                thread::spawn(move || {
                    let profile = timed_agent(5)
                        .ok()
                        .and_then(|a| load(&a, &target, &mut String::new()).ok()?.1);
                    if tx.send(profile).is_ok() {
                        ctx.request_repaint();
                    }
                });
            }
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(v) => {
                    self.info = v;
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                _ => {}
            }
        }
        self.pending.is_some()
    }
}
fn face_key(channel:&str,name:&str)->String{
    if crate::storage::channel(channel){return channel.to_owned()}
    let name=name.trim().trim_end_matches(" - Topic").to_lowercase();
    if matches!(name.as_str(),""|"youtube music"|"artista desconocido"){String::new()}else{format!("name:{name}")}
}
#[test]
fn distinct_portraits_without_channel(){
    assert_ne!(face_key("","Cielo"),face_key("","Mar"));
    assert_eq!(face_key("bad","Cielo - Topic"),face_key("","CIELO"));
    assert_eq!(face_key("",""),"");
}
type Face = (String, Option<ColorImage>, bool);
pub struct Online {
    pub feed: Feed,
    pub songs: Vec<Song>,
    pub pics: HashMap<String, TextureHandle>,
    pub colors: HashMap<String, [Color32; 2]>,
    pub profile: Option<Profile>,
    pub portraits: HashMap<String, TextureHandle>,
    faces: mpsc::SyncSender<(String, String, bool)>,
    pub warm: std::collections::VecDeque<String>,
    background: usize,
    done: Receiver<Face>,
    recent: std::collections::VecDeque<String>,
    attempts: HashMap<String, Instant>,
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
        let (faces, jobs) = mpsc::sync_channel::<(String,String, bool)>(24);
        let jobs = Arc::new(std::sync::Mutex::new(jobs));
        let (result, done) = mpsc::sync_channel::<Face>(6);
        for _ in 0..3 {
            let (work, send, wake) = (jobs.clone(), result.clone(), ctx.clone());
            thread::spawn(move || {
                let mut version = String::new();
                let mut client = None;
                loop {
                    let next = work.lock().unwrap().recv();
                    let Ok((id,name, bg)) = next else { break };
                    if client.is_none() {
                        client = agent().ok()
                    }
                    let pic = client.as_ref().and_then(|a| portrait(a, &id,&name, &mut version));
                    if send.send((id, pic, bg)).is_err() {
                        return;
                    }
                    wake.request_repaint();
                }
            });
        }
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
                // A shared album image is decoded once and assigned to all matching rows.
                if matches!(feed, Feed::Album(..)) {
                    let mut unique = HashSet::new();
                    batch.retain(|(_, url)| url.is_empty() || unique.insert(url.clone()));
                }
                let profile_id = profile
                    .as_ref()
                    .map(|p| p.channel.clone())
                    .unwrap_or_default();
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
                if feed == Feed::Home && songs.len() < 120 && !songs.is_empty() {
                    let (out, a, active, wake, mut version) = (
                        output.clone(),
                        a.clone(),
                        active.clone(),
                        wake.clone(),
                        ver.clone(),
                    );
                    let seeds: Vec<_> = songs.iter().take(4).map(|s| s.id.clone()).collect();
                    let mut seen: HashSet<_> = songs.iter().map(|s| s.id.clone()).collect();
                    thread::spawn(move || {
                        let mut more = vec![];
                        for seed in seeds {
                            if active.load(Ordering::Relaxed) != n || seen.len() >= 120 {
                                break;
                            }
                            let Ok((rows, _)) =
                                load(&a, &Feed::Radio(seed, String::new()), &mut version)
                            else {
                                continue;
                            };
                            let count = 120 - seen.len();
                            let extra: Vec<_> = rows
                                .into_iter()
                                .filter(|s| seen.insert(s.id.clone()))
                                .take(count)
                                .collect();
                            if active.load(Ordering::Relaxed) != n
                                || out.send((n, Answer::More(extra.clone()))).is_err()
                            {
                                return;
                            }
                            wake.request_repaint();
                            more.extend(extra);
                        }
                        for song in more {
                            if active.load(Ordering::Relaxed) != n {
                                break;
                            }
                            if let Some(pic) = song_art(&a, &song.id, &song.art, 178) {
                                if out
                                    .send((n, Answer::Photo(song.id, thumbnail(pic, 178))))
                                    .is_err()
                                {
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
                    let profile_id = profile_id.clone();
                    let group: Vec<_> = batch
                        .iter()
                        .cloned()
                        .enumerate()
                        .skip(lane)
                        .step_by(3)
                        .collect();
                    thread::spawn(move || {
                        for (idx, (id, art)) in group {
                            if active.load(Ordering::Relaxed) != n {
                                break;
                            }
                            let epoch = crate::storage::generation();
                            if let Some(pic) =
                                song_art(&a, &id, &art, if idx < 3 { 384 } else { 178 })
                            {
                                if let Some(p) = crate::storage::portrait(if id == "portrait" {
                                    &profile_id
                                } else {
                                    &id
                                }) {
                                    let _ = crate::storage::save(
                                        &p,
                                        &thumbnail(pic.clone(), 160),
                                        epoch,
                                    );
                                }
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
            faces,
            warm: Default::default(),
            background: 0,
            done,
            recent: Default::default(),
            attempts: HashMap::new(),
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
    pub fn request_face(&mut self, channel: &str,name:&str)->String {
        let id=face_key(channel,name);
        if self.portraits.contains_key(&id) {
            if self.recent.back()!=Some(&id) {
                self.recent.retain(|k| k != &id);
                self.recent.push_back(id.clone());
            }
        } else if !id.is_empty() && self.attempts.get(&id).is_none_or(|t|t.elapsed()>=Duration::from_secs(30))
            && self.faces.try_send((id.clone(),name.to_owned(),false)).is_ok(){
                self.attempts.insert(id.clone(),Instant::now());
        }
        id
    }
    pub fn poll(&mut self, ctx: &Context) {
        for (key, img, bg) in self.done.try_iter() {
            if bg {
                self.background = self.background.saturating_sub(1);
                if img.is_none(){continue;}
            }
            if let Some(pic) = img {
                self.attempts.remove(&key);
                self.recent.retain(|k| k != &key);
                self.recent.push_back(key.clone());
                self.portraits
                    .entry(key)
                    .or_insert_with(|| ctx.load_texture("Artista", pic, TextureOptions::LINEAR));
            } else {
                ctx.request_repaint_after(Duration::from_secs(31));
            }
        }
        for (n, result) in self.rx.try_iter() {
            if n != self.seq.load(Ordering::Relaxed) {
                continue;
            }
            if let Answer::Songs(items, _) | Answer::More(items) = &result {
                for s in items {
                    if crate::storage::channel(&s.channel)
                        && !self.warm.contains(&s.channel)
                        && self.warm.len() < 200
                    {
                        self.warm.push_back(s.channel.clone());
                    }
                }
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
                        self.recent.retain(|k| k != &key);
                        self.recent.push_back(key.clone());
                        self.portraits.insert(key, tex.clone());
                    }
                    if matches!(self.feed, Feed::Album(..)) {
                        if let Some(source) = self.songs.iter().find(|t| t.id == id) {
                            for t in self.songs.iter().filter(|t| t.id==source.id || !source.art.is_empty() && t.art == source.art) {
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
        while self.background < 2 && !crate::extractor_service::foreground() {
            let Some(id) = self.warm.pop_front() else {
                break;
            };
            if self.portraits.contains_key(&id)
                || self.attempts.contains_key(&id)
                || !crate::storage::channel(&id)
            {
                continue;
            }
            if self.faces.try_send((id.clone(),String::new(), true)).is_err() {
                self.warm.push_front(id);
                break;
            }
            self.background += 1;
        }
        while self.recent.len() > 60 {
            if let Some(old) = self.recent.pop_front() {
                self.portraits.remove(&old);
            }
        }
        self.attempts
            .retain(|_, t| t.elapsed() < Duration::from_secs(90));
    }
}
pub const REGIONS: &[(&str, &str)] = &[
    ("AR", "Argentina"),
    ("AU", "Australia"),
    ("AT", "Austria"),
    ("BE", "Bélgica"),
    ("BO", "Bolivia"),
    ("BR", "Brasil"),
    ("CA", "Canadá"),
    ("CL", "Chile"),
    ("CO", "Colombia"),
    ("CR", "Costa Rica"),
    ("KR", "Corea del Sur"),
    ("DK", "Dinamarca"),
    ("EC", "Ecuador"),
    ("SV", "El Salvador"),
    ("ES", "España"),
    ("US", "EE. UU."),
    ("FR", "Francia"),
    ("DE", "Alemania"),
    ("GT", "Guatemala"),
    ("HN", "Honduras"),
    ("IN", "India"),
    ("IT", "Italia"),
    ("JP", "Japón"),
    ("MX", "México"),
    ("NI", "Nicaragua"),
    ("PA", "Panamá"),
    ("PY", "Paraguay"),
    ("PE", "Perú"),
    ("PT", "Portugal"),
    ("GB", "Reino Unido"),
    ("DO", "Rep. Dominicana"),
    ("UY", "Uruguay"),
    ("VE", "Venezuela"),
];
pub fn region_name(code: &str) -> &'static str {
    REGIONS
        .iter()
        .find(|p| p.0 == code)
        .map_or("Ecuador", |p| p.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn artist_is_not_the_kind_and_video_matches_the_requested_row() {
        let row = json!({"videoId":"12345678901","title":{"simpleText":"Azul"},"subtitle":{"runs":[{"text":"Canción"},{"text":" • "},{"text":"Cielo"}]}});
        assert_eq!(parse_song(&row).unwrap().artist, "Cielo");
        let root = json!([{"playlistPanelVideoRenderer":{"videoId":"abcdefghijk"}},{"playlistPanelVideoRenderer":row}]);
        assert_eq!(video_row(&root, "12345678901"), Some(&row));
        assert!(video_row(&root, "12345678902").is_none());
    }
    #[test]
    fn match_video_by_artist_and_name() {
        let source = Song {
            id: "abcdefghijk".into(),
            artist: "Cielo".into(),
            name: "Azul".into(),
            channel: "UCuno".into(),
            art: String::new(),
        };
        let make = |name: &str, artist: &str| {
            json!({"musicResponsiveListItemRenderer":{
            "videoId":"11223344556","title":{"runs":[{"text":name}]},"subtitle":{"runs":[{"text":artist}]},"musicVideoType":"MUSIC_VIDEO_TYPE_OMV"}})
        };
        assert!(youtube_match(&make("Cielo - Azul (Video Oficial)", "Cielo"), &source).is_some());
        assert!(youtube_match(&make("Azul (remix)", "Cielo"), &source).is_none());
        assert!(youtube_match(&make("Azul", "Otro"), &source).is_none());
        assert!(
            youtube_match(&make("Azul (Official Music Video)", "CíeloVEVO"), &source).is_some()
        );
        let mut ugc = make("Azul", "Cielo");
        ugc["musicResponsiveListItemRenderer"]["musicVideoType"] = "MUSIC_VIDEO_TYPE_UGC".into();
        assert!(youtube_match(&ugc, &source).is_some());
        ugc["musicResponsiveListItemRenderer"]["subtitle"]["runs"][0]["text"]="Otro".into();
        assert!(youtube_match(&ugc, &source).is_none());
    }
    #[test]
    fn cleans_credit_and_finds_only_matching_video() {
        assert_eq!(biography("Texto.\n\nFuente: Wikipedia ("), "Texto.");
        let v = json!({"playlistPanelVideoWrapperRenderer":{"primaryRenderer":{"playlistPanelVideoRenderer":{"videoId":"abcdefghijk"}},"counterpart":[{"counterpartRenderer":{"playlistPanelVideoRenderer":{"videoId":"12345678901"}}}]}});
        assert_eq!(paired(&v, "abcdefghijk").as_deref(), Some("12345678901"));
        assert!(paired(&v, "ABCDEFGHIJK").is_none());
    }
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
            Feed::Charts("EC".into()),
            Feed::Search("Música electrónica".into()),
            Feed::Radio(songs[0].id.clone(), songs[0].name.clone()),
        ] {
            let rows = load(&a, &f, &mut ver);
            println!("{} {:?}", f.title(), rows.as_ref().map(|v| v.0.len()));
            assert!(rows.is_ok());
        }
    }
}
pub fn playlist_metadata(key: &str) -> Fallible<(String, Vec<Song>)> {
    let a = agent()?;
    let mut v = String::new();
    version_for(&a, &mut v)?;
    let body = json!({"browseId":format!("VL{key}"),"context":{"client":{"clientName":"WEB_REMIX","clientVersion":v,"hl":"es","gl":"EC"}}});
    let resp = a
        .post(&format!(
            "{BASE}/youtubei/v1/browse?alt=json&prettyPrint=false"
        ))
        .set("Origin", BASE)
        .send_json(body)?;
    let page: Value = serde_json::from_slice(&read(resp, 12_000_000)?)?;
    let title = [
        "musicResponsiveHeaderRenderer",
        "musicDetailHeaderRenderer",
        "musicEditablePlaylistDetailHeaderRenderer",
    ]
    .iter()
    .filter_map(|k| find(&page, k))
    .map(|v| label(&v["title"]))
    .find(|s| !s.is_empty())
    .unwrap_or("YouTube Music");
    let mut songs = vec![];
    let mut ids = HashSet::new();
    if let Some(rows) =
        find(&page["contents"], "musicPlaylistShelfRenderer").and_then(|v| v["contents"].as_array())
    {
        for row in rows.iter().take(100) {
            if let Some(song) = parse_song(&row["musicResponsiveListItemRenderer"]) {
                if ids.insert(song.id.clone()) {
                    songs.push(song)
                }
            }
        }
    }
    Ok((title.into(), songs))
}
pub fn match_title(a: &ureq::Agent, v: &mut String, title: &str, artist: &str) -> Option<Song> {
    let normalize = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let t = normalize(title);
    let artist_key = normalize(artist);
    let (songs, _) = load(a, &Feed::Search(format!("{title} {artist}")), v).ok()?;
    songs.into_iter().find(|s| {
        let x = normalize(&s.artist);
        !t.is_empty()
            && normalize(&s.name) == t
            && (artist_key.is_empty()
                || !x.is_empty() && (x.contains(&artist_key) || artist_key.contains(&x)))
    })
}
pub fn related(seed: String) -> Vec<Song> {
    agent()
        .and_then(|a| load(&a, &Feed::Radio(seed, String::new()), &mut String::new()))
        .map(|(s, _)| s)
        .unwrap_or_default()
}
pub fn remote_search(q: &str) -> Vec<Song> {
    agent()
        .ok()
        .and_then(|a| load(&a, &Feed::Search(q.into()), &mut String::new()).ok())
        .map(|x| x.0.into_iter().take(40).collect())
        .unwrap_or_default()
}
