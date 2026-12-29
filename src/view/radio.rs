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
    if !region.is_empty() && !catalog::REGIONS.iter().any(|(c, _)| *c == region) {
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
            return items
                .into_iter()
                .filter_map(|v| serde_json::from_value::<Station>(v).ok())
                .filter(|s| s.usable() && seen.insert(s.url_resolved.clone()))
                .collect();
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
    stopped: bool,
    started: bool,
    search: String,
}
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
        let rad = r.width() * 0.47;
        if hit.dragged() {
            self.angle += hit.drag_delta().x / rad;
            self.stopped = true;
        }
        if !self.stopped && !reduce && !hit.hovered() {
            self.angle += ui.input(|i| i.stable_dt.min(0.1)) * 0.18;
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        }
        let p = ui.painter();
        for i in 0..18 {
            let d = i as f32 / 18.;
            p.circle_filled(
                center + vec2(-0.16, -0.26) * d * rad,
                rad * (1. - d * 0.5),
                Color32::from_rgb(12, 33 + (29. * d) as u8, 47 + (21. * d) as u8),
            );
        }
        p.circle_stroke(
            center,
            rad,
            Stroke::new(1.3_f32, GREEN.gamma_multiply(0.65)),
        );
        for lat in (-75..=75).step_by(15) {
            let (a, b) = (lat as f32).to_radians().sin_cos();
            p.line_segment(
                [center + vec2(-b, -a) * rad, center + vec2(b, -a) * rad],
                Stroke::new(1_f32, glass::white(25)),
            );
        }
        for lon in (-180..180).step_by(20) {
            let points: Vec<_> = (-90..=90)
                .step_by(4)
                .filter_map(|lat| project(lat as f32, lon as f32, self.angle))
                .map(|v| center + v * rad)
                .collect();
            if !points.is_empty() {
                p.add(Shape::line(points, Stroke::new(1_f32, glass::white(30))));
            }
        }
        // Simplified coastline guides. Clip each line segment at the horizon
        // so a hidden continent never cuts across the visible hemisphere.
        for outline in COASTS {
            let mut line = vec![];
            for edge in outline.windows(2) {
                let (lon, lat) = edge[0];
                let (x, y) = edge[1];
                for i in 0..6 {
                    let f = i as f32 / 6.;
                    if let Some(v) = project(lat + (y - lat) * f, lon + (x - lon) * f, self.angle) {
                        line.push(center + v * rad);
                    } else if !line.is_empty() {
                        p.add(Shape::line(
                            std::mem::take(&mut line),
                            Stroke::new(1.2_f32, GREEN.gamma_multiply(0.42)),
                        ));
                    }
                }
            }
            if !line.is_empty() {
                p.add(Shape::line(
                    line,
                    Stroke::new(1.2_f32, GREEN.gamma_multiply(0.42)),
                ));
            }
        }
        let mut nearest = None;
        let mut limit = 14.;
        for (i, s) in self.rows.iter().enumerate() {
            let (Some(lat), Some(lon)) = (s.geo_lat, s.geo_long) else {
                continue;
            };
            if let Some(v) = project(lat, lon, self.angle) {
                let at = center + v * rad;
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
        let result = Modal::new("world-radio".into())
            .frame(dialog_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width(695.);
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
                    TextEdit::singleline(&mut radio.search)
                        .hint_text("Buscar emisora o código de país"),
                );
                if let Some(key) = change.filter(|c| *c != radio.region) {
                    radio.request(ctx, key);
                }
                let main = band(ui, (ctx.screen_rect().height() - 194.).clamp(280., 354.));
                let d = (main.height() - 38.).min(302.);
                let globe = rect(main.left() + (306. - d) * 0.5, main.top(), d, d);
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
                text(
                    ui,
                    main.left() + 43.,
                    globe.bottom() + 19.,
                    "Arrastra para girar el globo",
                    13.,
                    DIM,
                );
                let mut list = panel(ui, main.with_min_x(main.left() + 321.));
                if radio.rx.is_some() {
                    for i in 0..6 {
                        let y = main.top() + i as f32 * 55.;
                        let x = main.left() + 324.;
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
    }
}
#[test]
fn globe_culls_back_and_invalid_coordinates() {
    assert!(project(0., 180., 0.).is_none());
    assert_eq!(project(0., 0., 0.), Some(Vec2::ZERO));
    assert!(project(100., 10., 0.).is_none());
}

// Longitude, latitude. Station positions always come from the directory.
const COASTS: &[&[(f32, f32)]] = &[
    &[
        (-167., 66.),
        (-140., 70.),
        (-95., 73.),
        (-82., 64.),
        (-92., 56.),
        (-80., 52.),
        (-65., 59.),
        (-53., 47.),
        (-72., 41.),
        (-81., 31.),
        (-80., 25.),
        (-89., 30.),
        (-97., 26.),
        (-96., 19.),
        (-85., 21.),
        (-77., 8.),
        (-87., 11.),
        (-106., 22.),
        (-122., 37.),
        (-125., 49.),
        (-140., 59.),
        (-160., 55.),
        (-167., 66.),
    ],
    &[
        (-77., 8.),
        (-67., 11.),
        (-49., 0.),
        (-35., -6.),
        (-40., -22.),
        (-53., -33.),
        (-65., -43.),
        (-67., -55.),
        (-75., -48.),
        (-71., -20.),
        (-81., -6.),
        (-77., 8.),
    ],
    &[
        (-51., 60.),
        (-62., 77.),
        (-31., 83.),
        (-17., 76.),
        (-41., 61.),
        (-51., 60.),
    ],
    &[
        (-17., 15.),
        (-6., 35.),
        (11., 37.),
        (24., 32.),
        (33., 31.),
        (44., 11.),
        (51., 12.),
        (41., -2.),
        (40., -16.),
        (32., -26.),
        (21., -35.),
        (12., -19.),
        (9., 3.),
        (-6., 5.),
        (-17., 15.),
    ],
    &[
        (-9., 37.),
        (-8., 44.),
        (2., 49.),
        (13., 55.),
        (6., 61.),
        (27., 71.),
        (47., 67.),
        (98., 77.),
        (145., 70.),
        (177., 65.),
        (159., 54.),
        (138., 46.),
        (121., 31.),
        (106., 19.),
        (104., 3.),
        (95., 20.),
        (86., 20.),
        (78., 8.),
        (67., 24.),
        (56., 26.),
        (45., 13.),
        (35., 30.),
        (27., 39.),
        (14., 42.),
        (8., 44.),
        (-9., 37.),
    ],
    &[
        (114., -22.),
        (131., -12.),
        (141., -17.),
        (145., -11.),
        (154., -28.),
        (145., -39.),
        (130., -32.),
        (116., -35.),
        (114., -22.),
    ],
    &[(129., 31.), (140., 36.), (144., 45.)],
    &[(-5., 50.), (-6., 58.), (1., 52.), (-5., 50.)],
];
