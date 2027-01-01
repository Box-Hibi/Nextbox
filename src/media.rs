use super::*;
use std::{collections::HashMap, fs, io::Read, path::Path};

#[derive(Clone, Debug)]
pub struct Line {
    pub at: f32,
    pub words: String,
    pub beats: Vec<(f32, usize)>,
}
#[derive(Default, Clone)]
pub struct Words {
    pub lines: Vec<Line>,
    pub timed: bool,
}
fn stamp(s: &str) -> Option<f32> {
    let (min, sec) = s.split_once(':')?;
    let n = min.parse::<u32>().ok()? as f32;
    let t = sec.replace(',', ".").parse::<f32>().ok()?;
    (n < 1440. && (0.0..60.).contains(&t)).then_some(n * 60. + t)
}
// Enhanced LRC as in HikibiBox. Offsets are UTF-8 boundaries in the displayed text.
fn enhanced(mut raw: &str) -> (String, Vec<(f32, usize)>) {
    let mut out = String::new();
    let mut beats = Vec::new();
    while let Some((before, tail)) = raw.split_once('<') {
        out.push_str(before);
        if let Some((t, rest)) = tail.split_once('>') {
            if let Some(n) = stamp(t) {
                beats.push((n, out.len()));
                raw = rest;
                continue;
            }
        }
        out.push('<');
        raw = tail;
    }
    out.push_str(raw);
    beats.retain(|&(_, i)| i < out.len());
    if beats.first().is_none_or(|b| b.1 != 0)
        || beats
            .windows(2)
            .any(|a| a[0].0 > a[1].0 || a[0].1 >= a[1].1)
    {
        beats.clear()
    }
    (out, beats)
}
pub fn lyrics(s: &str) -> Words {
    if s.lines().take(16).any(|l| l.contains(" --> ")) {
        let mut lines = Vec::new();
        let normal = s.replace("\r\n", "\n");
        for block in normal.split("\n\n").take(4096) {
            let mut parts = block.lines();
            let Some(start) = parts.find_map(|l| l.split_once(" --> ").map(|v| v.0.trim())) else {
                continue;
            };
            let (h, t) = if start.matches(':').count() == 2 {
                let (a, b) = start.split_once(':').unwrap();
                (a.parse::<u8>().unwrap_or(0), b)
            } else {
                (0, start)
            };
            let words = parts.collect::<Vec<_>>().join(" ");
            if let Some(at) = stamp(t).filter(|_| !words.is_empty()) {
                lines.push(Line {
                    at: at + h as f32 * 3600.,
                    beats: vec![],
                    words: words.chars().take(512).collect(),
                })
            }
        }
        lines.sort_by(|a, b| a.at.total_cmp(&b.at));
        return Words { timed: true, lines };
    }
    let mut plain = vec![];
    let mut lines = vec![];
    let mut shift = 0.;
    for line in s.trim_start_matches('\u{feff}').lines().take(4096) {
        let mut rest = line.trim();
        let mut times = vec![];
        while let Some((tag, tail)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(n) = stamp(tag) {
                times.push(n)
            }
            if let Some(v) = tag
                .strip_prefix("offset:")
                .and_then(|v| v.trim().parse::<i32>().ok())
            {
                shift = v as f32 / 1000.;
            }
            rest = tail.trim();
        }
        if rest.is_empty() {
            continue;
        }
        let words: String = rest.chars().take(512).collect();
        if times.is_empty() {
            plain.push(Line {
                at: 0.,
                words,
                beats: vec![],
            })
        } else {
            let (words, beats) = enhanced(&words);
            if words.trim().is_empty() {
                continue;
            }
            let first = times[0];
            for at in times.into_iter().take(32) {
                if lines.len() < 8192 {
                    lines.push(Line {
                        at,
                        words: words.clone(),
                        beats: beats.iter().map(|&(t, i)| (t + at - first, i)).collect(),
                    })
                }
            }
        }
    }
    if lines.is_empty() {
        return Words {
            lines: plain,
            timed: false,
        };
    }
    for l in &mut lines {
        l.at = (l.at - shift).max(0.);
        for b in &mut l.beats {
            b.0 = (b.0 - shift).max(0.);
        }
    }
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    Words { lines, timed: true }
}
// Two cover colours, with more weight for saturated pixels than white margins.
pub fn palette(pic: &ColorImage) -> [Color32; 2] {
    let primary = accent(pic);
    let mut sum = [0f32; 3];
    let mut weight = 0.;
    for p in pic.pixels.iter().step_by(67) {
        let rgb = [p.r() as f32, p.g() as f32, p.b() as f32];
        let light = rgb[0].max(rgb[1]).max(rgb[2]);
        let chroma = light - rgb[0].min(rgb[1]).min(rgb[2]);
        let d = (0..3)
            .map(|i| (primary[i] as f32 - rgb[i]).powi(2))
            .sum::<f32>();
        let w = (d + 100.) * (chroma + 15.) * light;
        for i in 0..3 {
            sum[i] += rgb[i] * w
        }
        weight += w;
    }
    let [r, g, b] = sum.map(|v| (v / weight.max(1.)).min(238.) as u8);
    [primary, Color32::from_rgb(r, g, b)]
}
fn accent(pic: &ColorImage) -> Color32 {
    // Select a hue family before averaging. Complementary highlights should
    // not turn an ocean or a sunset into an almost grey background.
    let mut bins = [[0f32; 4]; 7];
    for p in pic.pixels.iter().step_by(79) {
        let rgb = [p.r() as f32, p.g() as f32, p.b() as f32];
        let mut rank = [0, 1, 2];
        rank.sort_unstable_by_key(|&i| p[i]);
        let hi = rank[2];
        let lo = rank[0];
        let light = rgb[hi];
        let sat = light - rgb[lo];
        let bin = if sat < 14. {
            6
        } else {
            hi * 2 + usize::from(lo > rank[1])
        };
        let weight = (sat + 5.).powi(2) * (1. - (light - 140.).abs() / 300.);
        bins[bin][3] += weight;
        for i in 0..3 {
            bins[bin][i] += weight * rgb[i];
        }
    }
    let strongest = bins
        .into_iter()
        .max_by(|a, b| a[3].total_cmp(&b[3]))
        .unwrap();
    let rgb = strongest.map(|n| n / strongest[3].max(1.));
    let light = rgb[0].max(rgb[1]).max(rgb[2]);
    let c = |i: usize| ((rgb[i] - light) * 1.2 + light.clamp(103., 174.)).clamp(7., 184.) as u8;
    Color32::from_rgb(c(0), c(1), c(2))
}
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Extras {
    #[serde(default)]
    pub sync_ms: i32,
    pub lyric: Option<PathBuf>,
    pub clip: Option<PathBuf>,
}
pub struct Art {
    #[cfg(windows)]
    pub shell: Option<crate::smtc::Cover>,
    pub texture: Option<TextureHandle>,
    pub palette: [Color32; 2],
    pub words: Words,
    pub clip: Option<PathBuf>,
}
struct ResultItem {
    #[cfg(windows)]
    shell: Option<crate::smtc::Cover>,
    key: Id,
    epoch: u64,
    photo: Option<ColorImage>,
    words: Words,
    clip: Option<PathBuf>,
}
type Request = (u64, Vec<(Id, PathBuf, Extras, Option<(String,String)>)>);
// Subsample the cover once on arrival, never re-decode a full image while drawing.
pub type Haze=[[Color32;9];7];
pub fn haze(pic:&ColorImage)->Haze {
    let [w,h]=pic.size;
    if w==0||h==0{return [[Color32::BLACK;9];7]}
    std::array::from_fn(|j|std::array::from_fn(|i|{
        let mut sum=[0u32;3];
        for dy in -5..=5 {
            for dx in -5..=5 {
                let x=((i as f32/8.+dx as f32*0.041)*w as f32) as usize;
                let y=((j as f32/6.+dy as f32*0.05)*h as f32) as usize;
                let p=pic.pixels[y.min(h-1)*w+x.min(w-1)];
                for k in 0..3{sum[k]+=p[k] as u32;}
            }
        }
        let [r,g,b]=sum.map(|s|(s/121) as u8);
        Color32::from_rgb(r,g,b)
    }))
}
pub struct Cache {
    pub haze:HashMap<Id,Haze>,
    thumbs:bool,
    pub items: HashMap<Id, Art>,
    rx: Receiver<ResultItem>,
    tx: mpsc::Sender<Request>,
    epoch: u64,
    pub planned: Vec<Id>,
}
fn load_words(path: &Path) -> Option<Words> {
    let f = fs::File::open(path).ok()?;
    let mut s = String::new();
    f.take(524288).read_to_string(&mut s).ok()?;
    let result = lyrics(&s);
    (!result.lines.is_empty()).then_some(result)
}
impl Cache {
    pub fn new(ctx: &Context, thumbs: bool) -> Self {
        let (tx, requests) = mpsc::channel::<Request>();
        let (results, rx) = mpsc::sync_channel(2);
        let wake = ctx.clone();
        thread::spawn(move || {
            while let Ok(mut task) = requests.recv() {
                'update: loop {
                    for newer in requests.try_iter() {
                        task = newer;
                    }
                    let (epoch, files) = task;
                    for (key, path, extra, remote) in files {
                        if let Ok(next) = requests.try_recv() {
                            task = next;
                            continue 'update;
                        }
                        let photo = if let Some((ref vid,ref url)) = remote {
                            catalog::agent().ok().and_then(|a| {
                                catalog::song_art(&a, vid,url, if thumbs { 88 } else { 384 })
                            })
                        } else {
                            library::cover(&path, if thumbs { 88 } else { 512 })
                        };
                        if thumbs {
                            if results
                                .send(ResultItem {
                                    #[cfg(windows)]
                                    shell: if remote.is_none() {photo.as_ref().and_then(crate::smtc::image)} else {None},
                                    epoch,
                                    key,
                                    photo,
                                    words: Words::default(),
                                    clip: None,
                                })
                                .is_err()
                            {
                                return;
                            }
                            wake.request_repaint();
                            continue;
                        }
                        let words = extra
                            .lyric
                            .as_deref()
                            .and_then(load_words)
                            .or_else(|| load_words(&path.with_extension("lrc")))
                            .or_else(|| load_words(&path.with_extension("srt")))
                            .or_else(|| load_words(&path.with_extension("vtt")))
                            .or_else(|| load_words(&path.with_extension("txt")))
                            .unwrap_or_default();
                        let clip = extra.clip.or_else(|| {
                            let p = path.with_extension("mp4");
                            p.is_file().then_some(p)
                        });
                        if results
                            .send(ResultItem {
                                #[cfg(windows)]
                                shell: photo.as_ref().and_then(crate::smtc::image),
                                epoch,
                                key,
                                photo,
                                words,
                                clip,
                            })
                            .is_err()
                        {
                            return;
                        }
                        wake.request_repaint();
                    }
                    break;
                }
            }
        });
        Self {
            items: HashMap::new(),
            haze: HashMap::new(), thumbs,
            tx,
            rx,
            epoch: 0,
            planned: Vec::new(),
        }
    }
    pub fn plan(&mut self, db: &Library, ids: &[Id]) {
        self.planned = ids.to_vec();
        self.epoch += 1;
        self.haze.retain(|id,_|ids.contains(id));
        self.items.retain(|id, _| ids.contains(id));
        let files = ids
            .iter()
            .filter(|id| !self.items.contains_key(id))
            .map(|&id| {
                (
                    id,
                    db.tracks[id].path.clone(),
                    db.extras.get(&id).cloned().unwrap_or_default(),
                    db.remote.get(&id).map(|s| (s.id.clone(),s.art.clone())),
                )
            })
            .collect();
        let _ = self.tx.send((self.epoch, files));
    }
    pub fn drain(&mut self, ctx: &Context) {
        for r in self.rx.try_iter().filter(|r| r.epoch == self.epoch) {
            let palette = r
                .photo
                .as_ref()
                .map(palette)
                .unwrap_or(crate::glass::DEFAULT);
            self.haze.remove(&r.key);
            if !self.thumbs { if let Some(image)=&r.photo { self.haze.insert(r.key,haze(image)); } }
            let texture = r
                .photo
                .map(|img| ctx.load_texture("Portada", img, TextureOptions::LINEAR));
            self.items.insert(
                r.key,
                Art {
                    #[cfg(windows)]
                    shell: r.shell,
                    texture,
                    palette,
                    words: r.words,
                    clip: r.clip,
                },
            );
        }
    }
}

// Shared by both layouts. Local files always win, even on a late response.
fn choose(rows: &serde_json::Value, name: &str, artist: &str, duration: f32) -> Option<Words> {
    let key = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let (name, artist) = (key(name), key(artist));
    rows.as_array()?
        .iter()
        .take(32)
        .filter_map(|row| {
            if key(row["trackName"].as_str()?) != name
                || !key(row["artistName"].as_str()?).contains(&artist)
            {
                return None;
            }
            let delta = (row["duration"].as_f64().unwrap_or_default() as f32 - duration).abs();
            if duration > 0. && delta > 9. {
                return None;
            }
            let w = ["syncedLyrics", "plainLyrics"].iter().find_map(|f| {
                row[*f]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(lyrics)
            })?;
            Some(((!w.timed, delta as u32), w))
        })
        .min_by_key(|r| r.0)
        .map(|r| r.1)
}
fn lookup(s: &catalog::Song, duration: f32) -> Option<Words> {
    let a = catalog::agent().ok()?;
    let get = |url: &str| -> Option<serde_json::Value> {
        let r = a
            .get(url)
            .timeout(Duration::from_secs(5))
            .set(
                "User-Agent",
                concat!(
                    "Nextbox v",
                    env!("CARGO_PKG_VERSION"),
                    " (https://github.com/Box-Hibi/Nextbox)"
                ),
            )
            .call()
            .ok()?;
        serde_json::from_reader(r.into_reader().take(1_500_000)).ok()
    };
    let mut exact = None;
    if duration.is_finite() && duration > 0. {
        let mut url = url::Url::parse("https://lrclib.net/api/get").ok()?;
        url.query_pairs_mut()
            .append_pair("track_name", &s.name)
            .append_pair("artist_name", &s.artist)
            .append_pair("duration", &duration.round().to_string());
        exact = get(url.as_str()).and_then(|v| {
            choose(
                &serde_json::Value::Array(vec![v]),
                &s.name,
                &s.artist,
                duration,
            )
        });
        if exact.as_ref().is_some_and(|w| w.timed) {
            return exact;
        }
    }
    let mut url = url::Url::parse("https://lrclib.net/api/search").ok()?;
    url.query_pairs_mut()
        .append_pair("track_name", &s.name)
        .append_pair("artist_name", &s.artist);
    if let Some(w) = get(url.as_str()).and_then(|v| choose(&v, &s.name, &s.artist, duration)) {
        return Some(w);
    }
    if exact.is_some() {
        return exact;
    }
    let mut url = url::Url::parse("https://api.lyrics.ovh/v1").ok()?;
    url.path_segments_mut().ok()?.push(&s.artist).push(&s.name);
    let w = lyrics(get(url.as_str())?["lyrics"].as_str()?);
    (!w.lines.is_empty()).then_some(w)
}
#[derive(Default)]
pub struct LyricSearch {
    current: Option<Id>,
    exact_attempted: bool,
    pending: Option<Receiver<Option<Words>>>,
}
impl LyricSearch {
    pub fn querying(&self) -> bool {
        self.pending.is_some()
    }
    pub fn update(
        &mut self,
        ctx: &Context,
        id: Id,
        song: Option<&catalog::Song>,
        duration: f32,
        art: Option<&mut Art>,
    ) {
        let (Some(s), Some(item)) = (song, art) else {
            return;
        };
        if !item.words.lines.is_empty() {
            self.pending = None;
            return;
        }
        if self.current != Some(id) || (!self.exact_attempted && duration > 0.) {
            self.exact_attempted = duration > 0.;
            self.current = Some(id);
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            let wake = ctx.clone();
            let song = s.clone();
            thread::spawn(move || {
                let _ = tx.send(lookup(&song, duration));
                wake.request_repaint();
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    item.words = result.unwrap_or_default();
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                _ => {}
            }
        }
    }
}
#[test]
fn timed_sources_match_recording() {
    let s = lyrics("WEBVTT\n\n00:00:03.200 --> 00:00:07.600\nPrueba");
    assert_eq!(s.lines[0].at, 3.2);
    let rows = serde_json::json!([{"artistName":"A","trackName":"Sol","duration":80,"plainLyrics":"Prueba"},
        {"artistName":"A","trackName":"Sol","duration":81,"syncedLyrics":"[00:03]Prueba"}]);
    assert!(choose(&rows, "Sol", "A", 80.).unwrap().timed);
    assert!(choose(&rows, "Sol", "B", 80.).is_none());
    assert!(choose(&rows, "Sol", "A", 200.).is_none());
}

#[test]
fn enhanced_words_use_real_times_and_utf8() {
    let l = lyrics(
        "[offset:200]\n[00:02]<00:02>Árbol <00:03>azul<00:04>\n[00:05]<00:06>uno <00:05>dos",
    );
    assert_eq!(l.lines[0].words, "Árbol azul");
    assert_eq!(l.lines[0].beats, vec![(1.8, 0), (2.8, 7)]);
    assert!(l.lines[1].beats.is_empty());
}
