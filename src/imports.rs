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
fn page_name(v: &Value) -> Option<&str> {
    let playlist = v["uri"]
        .as_str()
        .is_some_and(|uri| uri.starts_with("spotify:playlist:"))
        || v["@type"] == "MusicPlaylist"
        || v["type"] == "playlists";
    if playlist {
        for name in [&v["title"], &v["name"], &v["attributes"]["name"]] {
            if let Some(s) = name.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                return Some(s);
            }
        }
    }
    match v {
        Value::Object(o) => o.values().find_map(page_name),
        Value::Array(a) => a.iter().find_map(page_name),
        _ => None,
    }
}
fn parse_page(text: &str) -> (String, Vec<Value>) {
    let mut name = None;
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
            name = name.or_else(|| page_name(&v).map(str::to_owned));
            scan(&v, &mut result, 0);
        }
    }
    let mut seen = std::collections::HashSet::new();
    result.retain(|v| seen.insert(format!("{}:{}", v["artist"], v["title"])));
    result.truncate(100);
    let title = name.unwrap_or_else(|| {
        text.split("<title")
            .nth(1)
            .and_then(|t| t.split_once('>')?.1.split_once("</title>"))
            .map(|(t, _)| {
                t.trim()
                    .replace("&amp;", "&")
                    .replace("&#39;", "'")
                    .replace("&quot;", "\"")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Playlist".into())
    });
    (title, result)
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
    ready: Option<String>,
    download: bool,
    filter: String,
    provider: usize,
    textures: std::collections::HashMap<String, TextureHandle>,
    thumbs: Option<Receiver<(String, ColorImage)>>,
    services: Vec<TextureHandle>,
}
impl Importer {
    pub fn busy(&self) -> bool {
        self.ready.is_some() || self.rx.is_some()
    }
}
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
const PAGE: &str = "https://box-hibi.github.io/nextbox/#v1_";
pub fn share(db: &Library, k: usize) -> Result<String, &'static str> {
    use std::io::Write;
    let list = &db.lists[k];
    let mut songs = vec![];
    for i in db.ordered_songs(k) {
        let Some(s) = db.remote.get(&i) else { continue };
        if !catalog::valid_id(&s.id) {
            continue;
        }
        songs.push(json!({"id":format!("https://www.youtube.com/watch?v={}",s.id),"kind":"song","duration":db.tracks[i].seconds.min(86400),"source":"YouTube","title":s.name.chars().take(180).collect::<String>(),"artist":s.artist.chars().take(140).collect::<String>()}));
    }
    if songs.is_empty() {
        return Err("La playlist no contiene canciones públicas.");
    }
    let payload=json!({"format":"nyx-playlist-1","name":list.name.chars().take(100).collect::<String>(),"tracks":songs}).to_string();
    let large = "La lista supera el límite de enlaces de Android.";
    if payload.len() > 240000 || songs.len() > 1000 {
        return Err(large);
    }
    let mut zip = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    zip.write_all(payload.as_bytes()).map_err(|_| large)?;
    let encoded = URL_SAFE_NO_PAD.encode(zip.finish().map_err(|_| large)?);
    if encoded.len() > 1897 {
        return Err(large);
    }
    Ok(format!("{PAGE}{encoded}"))
}
fn switch(ui: &mut Ui, on: &mut bool) {
    let (r, res) = ui.allocate_exact_size(vec2(40., 23.), Sense::click());
    if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *on = !*on
    }
    ui.painter().rect_filled(
        r,
        12,
        if *on {
            crate::view::accent()
        } else {
            Color32::from_gray(70)
        },
    );
    ui.painter().circle_filled(
        r.center() + vec2(if *on { 8. } else { -8. }, 0.),
        8.,
        if *on {
            Color32::from_gray(20)
        } else {
            Color32::WHITE
        },
    );
}
fn target(url: &str) -> Option<(usize, String)> {
    if let Some(id) = url.trim().strip_prefix(PAGE) {
        return (id.len() <= 1897 && id.len() >= 8).then(|| (4, id.to_string()));
    }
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
    if kind == 4 {
        let buf = URL_SAFE_NO_PAD.decode(url).map_err(|_| fail)?;
        let mut data = Vec::new();
        flate2::read::ZlibDecoder::new(buf.as_slice())
            .take(240001)
            .read_to_end(&mut data)
            .map_err(|_| fail)?;
        if data.len() > 240000 {
            return Err(fail.into());
        }
        let (name, rows) =
            connect::actions::playlist(&serde_json::from_slice(&data).map_err(|_| fail)?)
                .ok_or(fail)?;
        let n = rows.len();
        let songs: Vec<_> = rows
            .into_iter()
            .filter_map(|(s, _)| catalog::valid_id(&s.id).then_some(s))
            .collect();
        let skipped = n - songs.len();
        return Ok((name, songs, skipped));
    }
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
        parse_page(&raw)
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
                match data {
                    Ok((name, songs, skipped)) => {
                        imp.textures.clear();
                        let (send, recv) = mpsc::sync_channel(4);
                        imp.thumbs = Some(recv);
                        let pics: Vec<_> = songs
                            .iter()
                            .take(100)
                            .map(|s| (s.id.clone(), s.art.clone()))
                            .collect();
                        let wake = ctx.clone();
                        thread::spawn(move || {
                            let Ok(a) = catalog::agent() else { return };
                            for (id, url) in pics {
                                if let Some(pic) = catalog::cached_cover(&a, &url, 60) {
                                    if send.send((id, pic)).is_err() {
                                        break;
                                    }
                                    wake.request_repaint()
                                }
                            }
                        });
                        imp.name = name.chars().take(80).collect();
                        let base = imp.name.clone();
                        let mut n = 2;
                        while self
                            .db
                            .lists
                            .iter()
                            .any(|l| l.name.eq_ignore_ascii_case(imp.name.trim()))
                        {
                            imp.name = format!("{} ({n})", base.trim());
                            n += 1;
                        }
                        imp.open = true;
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
                if !imp.open {
                    let ready = if imp.rows.is_empty() {
                        imp.message.as_str()
                    } else {
                        "Revisar playlist"
                    };
                    imp.ready = Some(ready.to_string());
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if let Some(rx) = &imp.thumbs {
            for (id, pic) in rx.try_iter().take(8) {
                imp.textures.insert(
                    id,
                    ctx.load_texture("import-art", pic, TextureOptions::LINEAR),
                );
            }
        }
        let room = (ctx.screen_rect().width() * 0.29).clamp(240., 340.);
        if imp.rx.is_some() && !imp.open {
            Area::new("importing".into())
                .order(Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, vec2(-22., -102.))
                .show(ctx, |ui| {
                    Frame::window(ui.style())
                        .corner_radius(15)
                        .inner_margin(7)
                        .show(ui, |ui| {
                            ui.set_width(room);
                            ui.horizontal(|ui|{
                                ui.image((self.logo.id(),vec2(24.,24.)));
                                ui.strong("Importando playlist…");
                            });
                            let (r, _) = ui.allocate_exact_size(vec2(room, 4.), Sense::hover());
                            motion::skeleton(ui, r, 3);
                        });
                });
        }
        if let Some(ready) = &imp.ready {
            let mut dismiss = false;
            Area::new("import-ready".into())
                .order(Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, vec2(-22., -102.))
                .show(ctx, |ui| {
                    Frame::window(ui.style())
                        .corner_radius(15)
                        .inner_margin(7)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_max_width(room);
                                if ui
                                    .button(
                                        RichText::new(if room < 200. {
                                            "Revisar"
                                        } else {
                                            ready.as_str()
                                        })
                                        .color(crate::view::accent()),
                                    )
                                    .clicked()
                                {
                                    imp.open = true;
                                }
                                if ui.small_button("×").clicked() {
                                    dismiss = true;
                                }
                            });
                        });
                });
            if imp.open || dismiss {
                imp.ready = None;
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
                let width = (ctx.screen_rect().width() - 160.).clamp(532., 705.);
                ui.set_width(width);
                ui.spacing_mut().interact_size.y = 34.;
                ui.style_mut().visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
                ui.spacing_mut().item_spacing.y = 10.;
                ui.label(RichText::new("Importar playlist").size(26.).strong());
                if imp.services.is_empty() {
                    let inks = [
                        (30, 215, 96),
                        (255, 66, 100),
                        (255, 36, 52),
                        (175, 101, 255),
                    ];
                    let masks = include_str!("../assets/services.txt")
                        .lines()
                        .filter(|s| !s.starts_with("# "))
                        .collect::<Vec<_>>();
                    for (rows, (r, g, b)) in masks.chunks_exact(56).zip(inks) {
                        let mut pixels = Vec::new();
                        for row in rows {
                            for c in row.bytes() {
                                let a = match c {
                                    b'#' => 255,
                                    b'+' => 191,
                                    b':' => 128,
                                    b'.' => 64,
                                    _ => 0,
                                };
                                pixels.extend_from_slice(&[r, g, b, a]);
                            }
                        }
                        imp.services.push(ctx.load_texture(
                            "provider",
                            ColorImage::from_rgba_unmultiplied([56, 56], &pixels),
                            TextureOptions::LINEAR,
                        ));
                    }
                }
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
                        let (r, response) = ui.allocate_exact_size(
                            vec2([103., 122., 148., 104.][i], 38.),
                            Sense::hover(),
                        );
                        let active = imp.provider == i && target(&imp.url).is_some();
                        let fill = if active {
                            Color32::from_white_alpha(25)
                        } else {
                            Color32::from_white_alpha(8)
                        };
                        ui.painter().rect(
                            r,
                            11,
                            fill,
                            Stroke::new(
                                1_f32,
                                if active {
                                    color
                                } else {
                                    Color32::from_white_alpha(28)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        if let Some(icon) = imp.services.get(i) {
                            Image::new(icon).paint_at(
                                ui,
                                Rect::from_center_size(
                                    r.left_center() + vec2(20., 0.),
                                    vec2(23., 23.),
                                ),
                            );
                        }
                        ui.painter().text(
                            r.left_center() + vec2(37., 0.),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(13.),
                            Color32::WHITE,
                        );
                        response.on_hover_text("La plataforma se detecta al pegar el enlace");
                    }
                });
                ui.weak("Nextbox o enlace público");
                ui.horizontal(|ui| {
                    let input = ui.add_enabled(
                        imp.rx.is_none(),
                        TextEdit::singleline(&mut imp.url)
                            .desired_width(width - 188.)
                            .hint_text("Pega aquí el enlace de la playlist"),
                    );
                    if ui
                        .add_enabled(imp.rx.is_none(), Button::new("Pegar"))
                        .clicked()
                    {
                        input.request_focus();
                        ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
                    }
                    if input.changed() {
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
                            imp.open = true;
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
                    let (r, _) = ui.allocate_exact_size(vec2(504., 7.), Sense::hover());
                    motion::skeleton(ui, r, 4);
                }
                if !imp.message.is_empty() {
                    ui.colored_label(Color32::from_rgb(120, 227, 212), &imp.message);
                }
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
                    ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() - 427.).clamp(85., 345.))
                        .show(ui, |ui| {
                            for (on, s) in &mut imp.rows {
                                let text = format!("{} · {}", s.name, s.artist);
                                if text.to_lowercase().contains(&q) {
                                    ui.horizontal(|ui| {
                                        let (r, _) =
                                            ui.allocate_exact_size(vec2(34., 34.), Sense::hover());
                                        if let Some(pic) = imp
                                            .textures
                                            .get(&s.id)
                                            .or_else(|| self.online.pics.get(&s.id))
                                        {
                                            Image::new(pic).corner_radius(6).paint_at(ui, r);
                                        } else {
                                            motion::skeleton(ui, r, 6);
                                        }
                                        ui.allocate_ui(vec2(383., 34.), |ui| {
                                            ui.add(
                                                Label::new(RichText::new(&s.name).strong())
                                                    .truncate(),
                                            );
                                            ui.add(
                                                Label::new(RichText::new(&s.artist).weak().small())
                                                    .truncate(),
                                            );
                                        });
                                        switch(ui, on);
                                    });
                                }
                            }
                        });
                    ui.horizontal(|ui| {
                        switch(ui, &mut imp.download);
                        ui.label("Descargar las pistas autorizadas");
                    });
                    let n = imp.rows.iter().filter(|x| x.0).count();
                    save = ui
                        .add_enabled(
                            n > 0 && !imp.name.trim().is_empty(),
                            Button::new(format!("Crear playlist · {n} canciones")),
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
    let (name, _) = parse_page(
        r#"<title>Playlist</title><script type="application/json">{"props":{"entity":{"uri":"spotify:playlist:xyz","title":"Japon top"}}}</script>"#,
    );
    assert_eq!(name, "Japon top");
    assert_eq!(parse_page(r#"<script type="application/json">{"uri":"spotify:track:123","title":"A","subtitle":"B"}</script>"#).1.len(),1);
}

#[test]
fn link_roundtrip() {
    let mut db = Library::default();
    let i = db.add_list("Japón").unwrap();
    let id = db.register(&Song {
        id: "12345678901".into(),
        name: "Prueba".into(),
        artist: "Luz".into(),
        art: String::new(),
        channel: String::new(),
    });
    db.lists[i].ids = vec![id, id];
    let link = share(&db, i).unwrap();
    let (k, p) = target(&link).unwrap();
    let (n, s, _) = fetch(k, p).unwrap();
    assert_eq!(n, "Japón");
    assert_eq!(s.len(), 2);
    assert_eq!(s[1].id, "12345678901");
}
