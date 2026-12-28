use super::*;
use std::{collections::HashMap, fs, io::Read, path::Path};

#[derive(Clone, Debug)]
pub struct Line {
    pub at: f32,
    pub words: String,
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
pub fn lyrics(s: &str) -> Words {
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
            plain.push(Line { at: 0., words })
        } else {
            for at in times.into_iter().take(32) {
                if lines.len() < 8192 {
                    lines.push(Line {
                        at,
                        words: words.clone(),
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
        l.at = (l.at - shift).max(0.)
    }
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    Words { lines, timed: true }
}
pub fn accent(pic: &ColorImage) -> Color32 {
    let mut sum = [0.; 3];
    let mut total = 0.;
    for p in pic.pixels.iter().step_by(79) {
        let rgb = [p.r() as f32, p.g() as f32, p.b() as f32];
        let light = rgb[0].max(rgb[1]).max(rgb[2]);
        let sat = light - rgb[0].min(rgb[1]).min(rgb[2]);
        let weight = (sat + 3.).powi(2) * (1. - (light - 160.).abs() / 300.);
        for i in 0..3 {
            sum[i] += weight * rgb[i];
        }
        total += weight;
    }
    let f = total.max(1.);
    let lum = (sum[0] * 0.299 + sum[1] * 0.587 + sum[2] * 0.114) / f;
    let col = sum.map(|v| ((v / f - lum) * 1.18 + lum.clamp(70., 103.)).clamp(7., 193.) as u8);
    Color32::from_rgb(col[0], col[1], col[2])
}
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Extras {
    pub lyric: Option<PathBuf>,
    pub clip: Option<PathBuf>,
}
pub struct Art {
    pub texture: Option<TextureHandle>,
    pub accent: Color32,
    pub words: Words,
    pub clip: Option<PathBuf>,
}
struct ResultItem {
    key: Id,
    epoch: u64,
    photo: Option<ColorImage>,
    words: Words,
    clip: Option<PathBuf>,
}
type Request = (u64, Vec<(Id, PathBuf, Extras, Option<String>)>);
pub struct Cache {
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
                        let photo = if let Some(url) = remote {
                            catalog::agent().ok().and_then(|a| catalog::cover(&a, &url))
                        } else {
                            library::cover(&path, if thumbs { 88 } else { 512 })
                        };
                        if thumbs {
                            if results
                                .send(ResultItem {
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
                            .or_else(|| load_words(&path.with_extension("txt")))
                            .unwrap_or_default();
                        let clip = extra.clip.or_else(|| {
                            let p = path.with_extension("mp4");
                            p.is_file().then_some(p)
                        });
                        if results
                            .send(ResultItem {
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
            tx,
            rx,
            epoch: 0,
            planned: Vec::new(),
        }
    }
    pub fn plan(&mut self, db: &Library, ids: &[Id]) {
        self.planned = ids.to_vec();
        self.epoch += 1;
        self.items.retain(|id, _| ids.contains(id));
        let files = ids
            .iter()
            .filter(|id| !self.items.contains_key(id))
            .map(|&id| {
                (
                    id,
                    db.tracks[id].path.clone(),
                    db.extras.get(&id).cloned().unwrap_or_default(),
                    db.remote.get(&id).map(|s| s.art.clone()),
                )
            })
            .collect();
        let _ = self.tx.send((self.epoch, files));
    }
    pub fn drain(&mut self, ctx: &Context) {
        for r in self.rx.try_iter().filter(|r| r.epoch == self.epoch) {
            let accent = r
                .photo
                .as_ref()
                .map(accent)
                .unwrap_or(Color32::from_rgb(178, 17, 44));
            let texture = r
                .photo
                .map(|img| ctx.load_texture("Portada", img, TextureOptions::LINEAR));
            self.items.insert(
                r.key,
                Art {
                    texture,
                    accent,
                    words: r.words,
                    clip: r.clip,
                },
            );
        }
    }
}
