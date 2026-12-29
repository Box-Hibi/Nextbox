//! Directory metadata only until the listener explicitly chooses a live station.
use super::*;
use std::io::Read;

#[derive(Clone, serde::Deserialize)]
struct Station {
    name: String,
    url_resolved: String,
    countrycode: String,
    geo_lat: Option<f32>,
    geo_long: Option<f32>,
    codec: String,
    hls: u8,
}
impl Station {
    fn usable(&self) -> bool {
        self.hls == 0
            && self.codec.eq_ignore_ascii_case("mp3")
            && !self.name.trim().is_empty()
            && stream::station_url(&self.url_resolved)
    }
}
fn stations(region: &str) -> Vec<Station> {
    if !region.is_empty() && (region.len() != 2 || !region.bytes().all(|c| c.is_ascii_uppercase()))
    {
        return vec![];
    }
    let Ok(agent) = catalog::agent() else {
        return vec![];
    };
    for server in ["all", "de1", "fi1"] {
        let base = format!("https://{server}.api.radio-browser.info/json/stations/search");
        let mut get = agent
            .get(&base)
            .set("User-Agent", concat!("Nextbox/", env!("CARGO_PKG_VERSION")))
            .query("hidebroken", "true")
            .query("codec", "MP3")
            .query("order", "clickcount")
            .query("reverse", "true");
        if region.is_empty() {
            get = get.query("has_geo_info", "true").query("limit", "500");
        } else {
            get = get.query("countrycode", region).query("limit", "120");
        }
        let Ok(reply) = get.call() else { continue };
        if let Ok(items) = serde_json::from_reader::<_, Vec<serde_json::Value>>(
            reply.into_reader().take(2_500_000),
        ) {
            let mut seen = std::collections::HashSet::new();
            let rows: Vec<_> = items
                .into_iter()
                .filter_map(|v| serde_json::from_value::<Station>(v).ok())
                .filter(|s| s.usable() && seen.insert(s.url_resolved.clone()))
                .collect();
            if !rows.is_empty() {
                return rows;
            }
        }
    }
    vec![]
}

#[derive(Default)]
pub(crate) struct Radio {
    pub open: bool,
    region: String,
    rows: Vec<Station>,
    rx: Option<Receiver<Vec<Station>>>,
    angle: f32,
    zoom: f32,
    tilt: f32,
    stopped: bool,
    started: bool,
    search: String,
    add: bool,
    custom: String,
    url: String,
    code: String,
}
#[cfg(test)]
fn project(lat: f32, lon: f32, angle: f32) -> Option<Vec2> {
    let (a, b) = lat.to_radians().sin_cos();
    let (x, z) = (lon.to_radians() + angle).sin_cos();
    (b * z >= 0. && lat.abs() <= 90. && lon.abs() <= 180.).then_some(vec2(b * x, -a))
}
impl Radio {
    fn request(&mut self, ctx: &Context, region: &str) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.started = true;
        self.search.clear();
        self.rows.clear();
        self.region = region.to_string();
        let key = self.region.clone();
        let wake = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(stations(&key));
            wake.request_repaint();
        });
    }
    fn globe(&mut self, ui: &mut Ui, r: Rect, reduce: bool) -> Option<usize> {
        let hit = hit(ui, r, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);
        let center = r.center();
        if hit.hovered() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.1 {
                self.zoom = (self.zoom.max(1.) * (dy * 0.005).exp()).clamp(1., 5.);
                self.stopped = true
            }
        }
        let rad = r.width() * 0.47 * self.zoom.max(1.);
        if hit.dragged() {
            self.angle += hit.drag_delta().x / rad;
            self.tilt = (self.tilt + hit.drag_delta().y / rad).clamp(-1.43, 1.43);
            self.stopped = true;
        }
        if !self.stopped && !reduce && !hit.hovered() {
            self.angle += ui.input(|i| i.stable_dt.min(0.1)) * 0.08;
            ui.ctx().request_repaint_after(Duration::from_millis(46));
        }
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let (st, ct) = self.tilt.sin_cos();
        let point = |lat: f32, lon: f32| {
            let (y, b) = lat.to_radians().sin_cos();
            let (x, z) = (lon.to_radians() + self.angle).sin_cos();
            (y * st + b * z * ct >= 0. && lat.abs() <= 90. && lon.abs() <= 180.)
                .then(|| center + vec2(b * x, -y * ct + b * z * st) * rad)
        };
        p.circle_filled(center, rad, Color32::from_rgb(10, 24, 41));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let lon = 180. - (now % 86400) as f32 / 240.;
        let day = (now / 86400) as f32 % 365.2422;
        let dec = (23.44 * ((day - 80.) * std::f32::consts::TAU / 365.2422).sin()).to_radians();
        let light = |lat: f32, x: f32| {
            lat.to_radians().sin() * dec.sin()
                + lat.to_radians().cos() * dec.cos() * (x - lon).to_radians().cos()
        };
        let step = if rad > 250. { 2 } else { 4 };
        let mut mesh = egui::epaint::Mesh::default();
        for lat in (-90..90).step_by(step) {
            for x in (-180..180).step_by(step) {
                let (f, g) = (lat as f32, x as f32);
                let d = step as f32;
                let mut poly = [(Pos2::ZERO, 0f32); 4];
                let mut count = 0;
                for (u, v) in [(f, g), (f + d, g), (f + d, g + d), (f, g + d)] {
                    if let Some(pt) = point(u, v) {
                        poly[count] = (pt, light(u, v));
                        count += 1;
                    }
                }
                if count != 4 {
                    continue;
                }
                let j = mesh.vertices.len() as u32;
                for (pos, t) in poly {
                    let t = (t * 2. + 0.45).clamp(0., 1.);
                    mesh.colored_vertex(
                        pos,
                        Color32::from_rgb(11, 28 + (t * 54.) as u8, 52 + (t * 60.) as u8),
                    );
                }
                mesh.add_triangle(j, j + 1, j + 2);
                mesh.add_triangle(j, j + 2, j + 3);
            }
        }
        p.add(mesh);
        // Draw separate coastline segments. Near-coincident projected vertices
        // can produce unbounded miter joins at the horizon.
        let stroke = Stroke::new(1.25, Color32::from_rgb(131, 207, 205));
        let mut last: Option<Pos2> = None;
        for &(x, y) in COASTS.iter() {
            let current = point(y, x);
            if let (Some(a), Some(b)) = (last, current) {
                let d = a.distance(b);
                if d > 0.35 && d < rad * 0.32 && r.intersects(Rect::from_two_pos(a, b)) {
                    p.line_segment([a, b], stroke);
                }
            }
            last = current;
        }
        p.circle_stroke(center, rad, Stroke::new(1.5, GREEN.gamma_multiply(0.55)));
        if let Some(sun) = point(dec.to_degrees(), lon) {
            p.circle_filled(sun, 8., Color32::from_white_alpha(44));
            p.circle_filled(sun, 4., Color32::from_rgb(255, 216, 124));
        }
        let mut nearest = None;
        let mut limit = 14.;
        for (i, s) in self.rows.iter().enumerate() {
            let (Some(lat), Some(lon)) = (s.geo_lat, s.geo_long) else {
                continue;
            };
            if let Some(at) = point(lat, lon).filter(|p| r.contains(*p)) {
                p.circle_filled(at, 4., GREEN.gamma_multiply(0.18));
                p.circle_filled(at, 1.9, GREEN);
                if let Some(point) = hit.hover_pos() {
                    let d = at.distance(point);
                    if d < limit {
                        nearest = Some(i);
                        limit = d;
                    }
                }
            }
        }
        if let Some(i) = nearest {
            let clicked = hit.clicked();
            hit.on_hover_text(&self.rows[i].name);
            if clicked {
                return Some(i);
            }
        }
        None
    }
}
impl App {
    pub(super) fn world(&mut self, ctx: &Context) {
        let radio = &mut self.desk.radio;
        if !radio.started {
            radio.angle = 1.28;
            radio.request(ctx, "");
        }
        if let Some(rx) = &radio.rx {
            match rx.try_recv() {
                Ok(rows) => {
                    radio.rows = rows;
                    radio.rx = None;
                    if !radio.region.is_empty() {
                        if let Some(lon) = radio.rows.iter().find_map(|s| s.geo_long) {
                            radio.angle = -lon.to_radians();
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => radio.rx = None,
                Err(_) => {}
            }
        }
        let mut station = None;
        let mut close = false;
        let mut changed = false;
        let result = Modal::new("world-radio".into())
            .frame(dialog_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 110.).clamp(695., 1060.));
                ui.spacing_mut().item_spacing.y = 10.;
                close = heading(ui, "Radio del mundo");
                let line = band(ui, 34.);
                let mut change = None;
                for (i, (code, label)) in [
                    ("", "Mundo"),
                    ("EC", "Ecuador"),
                    ("MX", "México"),
                    ("CO", "Colombia"),
                ]
                .into_iter()
                .enumerate()
                {
                    if chip(
                        ui,
                        rect(line.left() + i as f32 * 102., line.top(), 96., 32.),
                        label,
                        radio.region == code,
                    ) {
                        change = Some(code)
                    }
                }
                ui.put(
                    rect(line.right() - 265., line.top(), 265., 32.),
                    TextEdit::singleline(&mut radio.search).hint_text("Filtrar emisoras"),
                );
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("country")
                        .selected_text(if radio.region == "saved" {
                            "Mis radios"
                        } else if radio.region.is_empty() {
                            "País"
                        } else {
                            catalog::region_name(&radio.region)
                        })
                        .show_ui(ui, |ui| {
                            for &(code, name) in catalog::REGIONS {
                                if ui.selectable_label(radio.region == code, name).clicked() {
                                    change = Some(code)
                                }
                            }
                        });
                    ui.add(
                        TextEdit::singleline(&mut radio.code)
                            .char_limit(2)
                            .desired_width(55.)
                            .hint_text("ISO"),
                    );
                    if ui.button("Ir al país").clicked()
                        && radio.code.len() == 2
                        && radio.code.bytes().all(|c| c.is_ascii_alphabetic())
                    {
                        radio.request(ctx, &radio.code.to_ascii_uppercase());
                    }
                    if ui.button("Mis radios").clicked() {
                        radio.rx = None;
                        radio.region = "saved".into();
                        radio.search.clear();
                    }
                    if ui
                        .button(if radio.add {
                            "Cerrar editor"
                        } else {
                            "+ Añadir emisora"
                        })
                        .clicked()
                    {
                        radio.add = !radio.add;
                    }
                });
                if radio.add {
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut radio.custom)
                                .desired_width(140.)
                                .char_limit(60)
                                .hint_text("Nombre"),
                        );
                        ui.add(
                            TextEdit::singleline(&mut radio.url)
                                .desired_width(305.)
                                .hint_text("Enlace directo MP3 · HTTPS"),
                        );
                        if ui
                            .add_enabled(
                                !radio.custom.trim().is_empty()
                                    && stream::station_url(radio.url.trim()),
                                Button::new("Guardar"),
                            )
                            .clicked()
                        {
                            self.db.stations.retain(|(_, u)| u != radio.url.trim());
                            self.db
                                .stations
                                .push((radio.custom.trim().into(), radio.url.trim().into()));
                            changed = true;
                            radio.rx = None;
                            radio.region = "saved".into();
                            radio.search.clear();
                            radio.custom.clear();
                            radio.url.clear();
                            radio.add = false;
                        }
                    });
                }
                if radio.region == "saved" {
                    radio.rows = self
                        .db
                        .stations
                        .iter()
                        .map(|(n, u)| Station {
                            name: n.clone(),
                            url_resolved: u.clone(),
                            countrycode: "Personal".into(),
                            geo_lat: None,
                            geo_long: None,
                            codec: "MP3".into(),
                            hls: 0,
                        })
                        .collect();
                }
                if let Some(key) = change.filter(|c| *c != radio.region) {
                    radio.request(ctx, key);
                }
                let main = band(
                    ui,
                    (ctx.screen_rect().height() - if radio.add { 292. } else { 250. })
                        .clamp(236., 560.),
                );
                let d = (main.height() - 38.).min(main.width() * 0.49);
                let side = (d + 16.).max(306.);
                let globe = rect(main.left() + (side - d) * 0.5, main.top(), d, d);
                station = radio.globe(ui, globe, self.db.reduce_motion);
                if !self.db.reduce_motion
                    && btn(
                        ui,
                        main.left() + 21.,
                        globe.bottom() + 19.,
                        if radio.stopped { ic::PLAY } else { ic::PAUSE },
                        "Giro automático",
                        DIM,
                    )
                {
                    radio.stopped = !radio.stopped;
                }
                for (j, (ic, tip, delta)) in [
                    (ic::MINUS, "Alejar", 0.8),
                    (ic::PLUS, "Acercar", 1.25),
                    (ic::ARROW_CLOCKWISE, "Restablecer", 0.),
                ]
                .iter()
                .enumerate()
                {
                    if btn(
                        ui,
                        main.left() + 212. + j as f32 * 34.,
                        globe.bottom() + 19.,
                        ic,
                        tip,
                        WHITE,
                    ) {
                        radio.zoom = (radio.zoom.max(1.) * delta).clamp(1., 5.);
                        if *delta == 0. {
                            radio.tilt = 0.;
                            radio.angle = 1.28;
                        }
                    }
                }
                text(
                    ui,
                    main.left() + 43.,
                    globe.bottom() + 19.,
                    "Día y noche · UTC",
                    13.,
                    DIM,
                );
                let mut list = panel(ui, main.with_min_x(main.left() + side + 12.));
                if radio.rx.is_some() {
                    for i in 0..6 {
                        let y = main.top() + i as f32 * 55.;
                        let x = main.left() + side + 14.;
                        motion::skeleton(&list, rect(x, y, 40., 40.), 20);
                        motion::skeleton(&list, rect(x + 55., y + 7., 205., 11.), 6);
                        motion::skeleton(&list, rect(x + 55., y + 28., 75., 7.), 4);
                    }
                } else if radio.rows.is_empty() {
                    center(
                        &list,
                        list.max_rect().center(),
                        "No hay emisoras compatibles.",
                        14.,
                        DIM,
                    );
                    let at = list.max_rect().center() + vec2(0., 43.);
                    if chip(
                        &mut list,
                        Rect::from_center_size(at, vec2(122., 36.)),
                        "Reintentar",
                        false,
                    ) {
                        let region = radio.region.clone();
                        radio.request(ctx, &region);
                    }
                } else {
                    let q = radio.search.trim().to_lowercase();
                    ScrollArea::vertical()
                        .id_salt(("stations", &radio.region, &q))
                        .show(&mut list, |ui| {
                            let mut found = false;
                            for (i, item) in radio.rows.iter().enumerate() {
                                if !q.is_empty()
                                    && !item.name.to_lowercase().contains(&q)
                                    && item.countrycode.to_lowercase() != q
                                {
                                    continue;
                                }
                                found = true;
                                let row = band(ui, 51.);
                                if !ui.is_rect_visible(row) {
                                    continue;
                                }
                                let saved = self
                                    .db
                                    .stations
                                    .iter()
                                    .any(|(_, u)| u == &item.url_resolved);
                                if btn(
                                    ui,
                                    row.right() - 17.,
                                    row.center().y,
                                    if saved { ic::MINUS_CIRCLE } else { ic::PLUS },
                                    if saved {
                                        "Quitar de Mis radios"
                                    } else {
                                        "Guardar en Mis radios"
                                    },
                                    GREEN,
                                ) {
                                    if saved {
                                        self.db.stations.retain(|(_, u)| u != &item.url_resolved)
                                    } else {
                                        self.db
                                            .stations
                                            .push((item.name.clone(), item.url_resolved.clone()))
                                    }
                                    changed = true;
                                }
                                let row = row.with_max_x(row.right() - 35.);
                                let res = hit(ui, row, Sense::click());
                                if res.hovered() {
                                    block(ui, row, 11, glass::white(16));
                                }
                                let hot = self
                                    .now
                                    .live
                                    .as_ref()
                                    .is_some_and(|name| name == &item.name);
                                let p = row.left_center() + vec2(23., 0.);
                                ui.painter().circle_filled(
                                    p,
                                    17.,
                                    if hot { GREEN } else { glass::white(16) },
                                );
                                glyph(
                                    ui,
                                    p,
                                    if hot { ic::STOP } else { ic::PLAY },
                                    15.,
                                    if hot { BG } else { WHITE },
                                );
                                title(
                                    ui,
                                    p.x + 30.,
                                    p.y - 8.,
                                    &item.name,
                                    15.,
                                    if hot { GREEN } else { WHITE },
                                    row.width() - 64.,
                                );
                                text(
                                    ui,
                                    p.x + 30.,
                                    p.y + 12.,
                                    &format!("{}  ·  MP3", item.countrycode),
                                    12.,
                                    DIM,
                                );
                                if res.clicked() {
                                    station = Some(i);
                                }
                            }
                            if !found {
                                ui.label("Sin coincidencias");
                            }
                        });
                }
                ui.label(
                    RichText::new(
                        "Radio Browser    ·    Emisoras en directo con transmisión HTTPS",
                    )
                    .size(12.)
                    .color(DIM),
                );
            });
        if let Some(row) = station.and_then(|i| radio.rows.get(i)) {
            if self.now.live.as_ref() == Some(&row.name) {
                self.engine.send(Command::Toggle);
            } else {
                self.engine
                    .send(Command::Tune(row.name.clone(), row.url_resolved.clone()));
            }
        }
        if close || result.should_close() {
            radio.open = false;
        }
        if changed {
            self.changed()
        }
    }
}
#[test]
fn globe_culls_back_and_invalid_coordinates() {
    assert!(project(0., 180., 0.).is_none());
    assert_eq!(project(0., 0., 0.), Some(Vec2::ZERO));
    assert!(project(100., 10., 0.).is_none());
}

// Natural Earth, 1:110m land. A blank line separates polygons.
static COASTS: std::sync::LazyLock<Vec<(f32, f32)>> = std::sync::LazyLock::new(|| {
    include_str!("../../assets/land.txt")
        .lines()
        .skip(1)
        .map(|line| {
            let Some((x, y)) = line.split_once(' ') else {
                return (320., 320.);
            };
            (x.parse().unwrap(), y.parse().unwrap())
        })
        .collect()
});

#[test]
fn coastline_does_not_flood_the_globe() {
    let ctx = Context::default();
    let mut radio = Radio {
        angle: 1.2,
        stopped: true,
        ..Default::default()
    };
    let mut raster = crate::raster::Raster::default();
    let mut pixels = vec![0u32; 512 * 512];
    for _ in 0..2 {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(rect(0., 0., 512., 512.)),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    radio.globe(ui, rect(16., 16., 480., 480.), false);
                });
            },
        );
        raster.paint(&mut pixels, 512, &ctx, out);
    }
    let coast = pixels
        .iter()
        .filter(|&&c| ((c >> 16) & 255) > 90 && ((c >> 8) & 255) > 155)
        .count();
    assert!(coast < 512 * 512 / 5, "coastline overflow {coast}");
}
