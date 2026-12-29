// Public playlist metadata parsers adapted from Box-Hibi/Nextbox-PC, bc7509b1c1.
use super::*;
use catalog::Song;
use serde_json::{json, Value};
use std::io::Read;
fn scan(v: &Value, out: &mut Vec<Value>, depth: usize) {
    if depth > 30 || out.len() >= 100 {
        return;
    }
    if let Some(a) = v.as_array() {
        for x in a {
            scan(x, out, depth + 1);
        }
        return;
    }
    let Some(o) = v.as_object() else {
        return;
    };
    if v["uri"]
        .as_str()
        .is_some_and(|s| s.starts_with("spotify:track:"))
    {
        if let (Some(title), Some(artist)) = (v["title"].as_str(), v["subtitle"].as_str()) {
            out.push(json!({"title":title,"artist":artist}));
            return;
        }
    }
    if v["@type"].as_str() == Some("MusicRecording") {
        if let Some(title) = v["name"].as_str() {
            let artist = v["byArtist"]["name"]
                .as_str()
                .or(v["byArtist"][0]["name"].as_str())
                .unwrap_or("");
            out.push(json!({"title":title,"artist":artist}));
            return;
        }
    }
    if v["type"].as_str() == Some("songs") {
        if let (Some(title), Some(artist)) = (
            v["attributes"]["name"].as_str(),
            v["attributes"]["artistName"].as_str(),
        ) {
            out.push(json!({"title":title,"artist":artist}));
            return;
        }
    }
    for child in o.values() {
        scan(child, out, depth + 1);
    }
}
fn parse_page(text: &str) -> Vec<Value> {
    let mut result = vec![];
    for segment in text.split("<script").skip(1) {
        let Some((head, body)) = segment.split_once('>') else {
            continue;
        };
        if !(head.contains("application/ld+json") || head.contains("application/json")) {
            continue;
        }
        let Some((raw, _)) = body.split_once("</script>") else {
            continue;
        };
        if let Ok(v) = serde_json::from_str::<Value>(raw) {
            scan(&v, &mut result, 0);
        }
    }
    let mut seen = std::collections::HashSet::new();
    result.retain(|v| seen.insert(format!("{}:{}", v["artist"], v["title"])));
    result.truncate(100);
    result
}

type Batch = Result<(String, Vec<Song>, usize), String>;
#[derive(Default)]
pub struct Importer {
    pub open: bool,
    url: String,
    name: String,
    rx: Option<Receiver<Batch>>,
    rows: Vec<(bool, Song)>,
    message: String,
    download: bool,
    filter: String,
    provider: usize,
}
fn target(url: &str) -> Option<(usize, String)> {
    let u = url::Url::parse(url.trim()).ok()?;
    if url.len() > 2048
        || u.scheme() != "https"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
    {
        return None;
    }
    let mut parts = u.path_segments()?;
    let id = parts
        .find(|s| *s == "playlist")
        .and_then(|_| parts.next())
        .unwrap_or("");
    match u.host_str()? {
        "music.youtube.com" | "www.youtube.com" | "youtube.com" => {
            let key = u.query_pairs().find(|p| p.0 == "list")?.1.into_owned();
            if (2..=100).contains(&key.len())
                && key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
            {
                Some((2, key))
            } else {
                None
            }
        }
        "open.spotify.com" if id.len() == 22 && id.bytes().all(|c| c.is_ascii_alphanumeric()) => {
            Some((0, format!("https://open.spotify.com/embed/playlist/{id}")))
        }
        "music.apple.com" if !id.is_empty() => {
            Some((1, format!("https://music.apple.com{}", u.path())))
        }
        "www.deezer.com" | "deezer.com"
            if !id.is_empty() && id.len() <= 20 && id.bytes().all(|c| c.is_ascii_digit()) =>
        {
            Some((3, format!("https://api.deezer.com/playlist/{id}")))
        }
        _ => None,
    }
}
fn fetch(kind: usize, url: String) -> Batch {
    let fail = "La plataforma no entregó una lista pública legible.";
    if kind == 2 {
        return catalog::playlist_metadata(&url)
            .map(|(n, s)| (n, s, 0))
            .map_err(|_| fail.into());
    }
    let mut raw = String::new();
    ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(
            native_tls::TlsConnector::new().map_err(|_| fail)?,
        ))
        .redirects(0)
        .timeout(Duration::from_secs(12))
        .build()
        .get(&url)
        .call()
        .map_err(|_| fail)?
        .into_reader()
        .take(4000001)
        .read_to_string(&mut raw)
        .map_err(|_| fail)?;
    if raw.len() > 4000000 {
        return Err(fail.into());
    }
    let (name, tracks) = if kind == 3 {
        let v: Value = serde_json::from_str(&raw).map_err(|_| fail)?;
        (
            v["title"].as_str().unwrap_or("Deezer").to_owned(),
            v["tracks"]["data"]
                .as_array()
                .ok_or(fail)?
                .iter()
                .take(100)
                .map(|t| json!({"title":t["title"],"artist":t["artist"]["name"]}))
                .collect(),
        )
    } else {
        let title = raw
            .split_once("<title>")
            .and_then(|(_, t)| t.split_once("</title>"))
            .map(|p| p.0)
            .unwrap_or("Playlist")
            .replace("&amp;", "&");
        (title, parse_page(&raw))
    };
    let count = tracks.len();
    let mut songs = vec![];
    let a = catalog::agent().map_err(|_| fail)?;
    let mut version = String::new();
    for t in tracks {
        if let Some(song) = catalog::match_title(
            &a,
            &mut version,
            t["title"].as_str().unwrap_or(""),
            t["artist"].as_str().unwrap_or(""),
        ) {
            if !songs.iter().any(|s: &Song| s.id == song.id) {
                songs.push(song)
            }
        }
    }
    let skipped = count - songs.len();
    Ok((name, songs, skipped))
}
impl App {
    pub fn imports_ui(&mut self, ctx: &Context) {
        let imp = &mut self.desk.importer;
        if let Some(rx) = &imp.rx {
            if let Ok(data) = rx.try_recv() {
                imp.rx = None;
                imp.open = true;
                match data {
                    Ok((name, songs, skipped)) => {
                        imp.name = name.chars().take(80).collect();
                        imp.rows = songs.into_iter().map(|s| (true, s)).collect();
                        imp.message = if imp.rows.is_empty() {
                            "Sin coincidencias. Comprueba que la lista sea pública.".into()
                        } else {
                            format!(
                                "{} encontradas  ·  {} sin coincidencia o repetidas",
                                imp.rows.len(),
                                skipped
                            )
                        }
                    }
                    Err(msg) => imp.message = msg,
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if !imp.open {
            return;
        }
        let mut save = false;
        let result = Modal::new("import-songs".into())
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(22)
                    .corner_radius(20),
            )
            .show(ctx, |ui| {
                ui.set_width(515.);
                ui.spacing_mut().item_spacing.y = 10.;
                ui.heading("Importar música");
                ui.horizontal(|ui| {
                    for (i, (label, color)) in [
                        ("Spotify", Color32::LIGHT_GREEN),
                        ("Apple Music", Color32::LIGHT_RED),
                        ("YouTube Music", Color32::RED),
                        ("Deezer", Color32::LIGHT_BLUE),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if ui
                            .selectable_label(
                                imp.provider == i,
                                RichText::new(format!("● {label}")).color(color),
                            )
                            .clicked()
                        {
                            imp.provider = i
                        }
                    }
                });
                ui.label("Pega un enlace público · Hasta 100 canciones visibles");
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            imp.rx.is_none(),
                            TextEdit::singleline(&mut imp.url)
                                .desired_width(377.)
                                .hint_text("https://…"),
                        )
                        .changed()
                    {
                        imp.rows.clear();
                        imp.message.clear();
                        imp.download = false;
                        imp.filter.clear();
                        if let Some((i, _)) = target(&imp.url) {
                            imp.provider = i
                        }
                    }
                    if ui
                        .add_enabled(imp.rx.is_none(), Button::new("Buscar"))
                        .clicked()
                    {
                        if let Some((kind, url)) = target(&imp.url) {
                            imp.provider = kind;
                            imp.rows.clear();
                            let (tx, rx) = mpsc::channel();
                            imp.rx = Some(rx);
                            imp.message = "Buscando coincidencias…".into();
                            let c = ctx.clone();
                            thread::spawn(move || {
                                let _ = tx.send(fetch(kind, url));
                                c.request_repaint();
                            });
                        } else {
                            imp.message = "Enlace de playlist no válido".into()
                        }
                    }
                });
                if imp.rx.is_some() {
                    ui.spinner();
                }
                ui.label(&imp.message);
                if !imp.rows.is_empty() {
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut imp.name);
                        ui.add(
                            TextEdit::singleline(&mut imp.filter)
                                .hint_text("Filtrar canciones")
                                .desired_width(150.),
                        );
                    });
                    let q = imp.filter.to_lowercase();
                    ScrollArea::vertical().max_height(150.).show(ui, |ui| {
                        for (on, s) in &mut imp.rows {
                            let text = format!("{} · {}", s.name, s.artist);
                            if text.to_lowercase().contains(&q) {
                                ui.checkbox(on, text);
                            }
                        }
                    });
                    ui.checkbox(
                        &mut imp.download,
                        "Descargar también el audio que tengo permiso de guardar",
                    );
                    let n = imp.rows.iter().filter(|x| x.0).count();
                    save = ui
                        .add_enabled(
                            n > 0 && !imp.name.trim().is_empty(),
                            Button::new(format!("Importar selección ({n})")),
                        )
                        .clicked();
                }
                if ui.button("Cerrar").clicked() {
                    imp.open = false
                }
            });
        if result.should_close() {
            imp.open = false
        }
        if save {
            let Some(i) = self.db.add_list(&imp.name) else {
                imp.message = "Esa playlist ya existe. Cambia el nombre.".into();
                return;
            };
            let download = imp.download;
            let rows = std::mem::take(&mut imp.rows);
            *imp = Default::default();
            for (_, s) in rows.into_iter().filter(|x| x.0) {
                let id = self.db.register(&s);
                self.db.lists[i].ids.push(id);
                if download && !self.db.offline.contains(&id) {
                    self.request_download(id)
                }
            }
            self.changed();
            self.save_db();
            self.go(Page::List(i));
            self.note("Playlist importada");
        }
    }
}
#[test]
fn public_only() {
    assert!(target("https://open.spotify.com.evil.com/playlist/0000000000000000000000").is_none());
    assert_eq!(
        target("https://music.youtube.com/playlist?list=PL123")
            .unwrap()
            .1,
        "PL123"
    );
    assert_eq!(parse_page(r#"<script type="application/json">{"uri":"spotify:track:123","title":"A","subtitle":"B"}</script>"#).len(),1);
}
