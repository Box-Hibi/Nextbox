//! Directory metadata only until the listener explicitly chooses a live station.
use super::*;
use chrono::{Datelike, Timelike};
use std::io::{BufReader, Read};
const CAPITALS: &[(&str, &str, f32, f32, &str)] = &[
    ("EC", "Ecuador", -0.2, -78.5, "America/Guayaquil"),
    ("CO", "Colombia", 4.7, -74.1, "America/Bogota"),
    ("PE", "Perú", -12.0, -77.0, "America/Lima"),
    ("MX", "México", 19.4, -99.1, "America/Mexico_City"),
    ("US", "Estados Unidos", 38.9, -77.0, "America/New_York"),
    ("CA", "Canadá", 45.4, -75.7, "America/Toronto"),
    ("CU", "Cuba", 23.1, -82.4, "America/Havana"),
    ("VE", "Venezuela", 10.5, -66.9, "America/Caracas"),
    ("BR", "Brasil", -15.8, -47.9, "America/Sao_Paulo"),
    ("CL", "Chile", -33.4, -70.7, "America/Santiago"),
    (
        "AR",
        "Argentina",
        -34.6,
        -58.4,
        "America/Argentina/Buenos_Aires",
    ),
    ("ES", "España", 40.4, -3.7, "Europe/Madrid"),
    ("GB", "Reino Unido", 51.5, -0.1, "Europe/London"),
    ("FR", "Francia", 48.9, 2.35, "Europe/Paris"),
    ("DE", "Alemania", 52.5, 13.4, "Europe/Berlin"),
    ("IT", "Italia", 41.9, 12.5, "Europe/Rome"),
    ("RU", "Rusia", 55.75, 37.6, "Europe/Moscow"),
    ("TR", "Turquía", 39.9, 32.9, "Europe/Istanbul"),
    ("EG", "Egipto", 30.0, 31.2, "Africa/Cairo"),
    ("NG", "Nigeria", 9.1, 7.5, "Africa/Lagos"),
    ("KE", "Kenia", -1.3, 36.8, "Africa/Nairobi"),
    ("ZA", "Sudáfrica", -25.7, 28.2, "Africa/Johannesburg"),
    ("SA", "Arabia Saudita", 24.7, 46.7, "Asia/Riyadh"),
    ("IN", "India", 28.6, 77.2, "Asia/Kolkata"),
    ("CN", "China", 39.9, 116.4, "Asia/Shanghai"),
    ("JP", "Japón", 35.7, 139.7, "Asia/Tokyo"),
    ("KR", "Corea del Sur", 37.6, 127.0, "Asia/Seoul"),
    ("TH", "Tailandia", 13.75, 100.5, "Asia/Bangkok"),
    ("ID", "Indonesia", -6.2, 106.8, "Asia/Jakarta"),
    ("PH", "Filipinas", 14.6, 121.0, "Asia/Manila"),
    ("AU", "Australia", -35.3, 149.1, "Australia/Sydney"),
    ("NZ", "Nueva Zelanda", -41.3, 174.8, "Pacific/Auckland"),
];
const BLUE: Color32 = Color32::from_rgb(129, 202, 255);
const AMBER: Color32 = Color32::from_rgb(255, 191, 109);
const MIST: Color32 = Color32::from_rgb(158, 178, 207);
const SEA: Color32 = Color32::from_rgb(6, 12, 26);
fn country(code: &str) -> &str {
    CAPITALS
        .iter()
        .map(|c| (c.0, c.1))
        .chain(catalog::REGIONS.iter().copied())
        .find(|c| c.0 == code)
        .map_or(code, |c| c.1)
}
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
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
#[derive(Clone, Copy)]
struct Sun {
    lon: f32,
    s: f32,
    c: f32,
}
impl Sun {
    fn now(now: chrono::DateTime<chrono::Utc>) -> Self {
        let lon = (180. - now.num_seconds_from_midnight() as f32 / 240.).to_radians();
        let (s, c) = (-23.44
            * ((now.ordinal() as f32 + 10.) * std::f32::consts::TAU / 365.24).cos())
        .to_radians()
        .sin_cos();
        Self { lon, s, c }
    }
    fn height(&self, lat: f32, lon: f32) -> f32 {
        let (s, c) = lat.to_radians().sin_cos();
        s * self.s + c * self.c * (lon.to_radians() - self.lon).cos()
    }
}
// Indexed country mask, equirectangular, from the QGIS Natural Earth world map.
// The index serves both hit testing and rendering. No tiles are fetched.
// A 16x16 block of one country is shared by all matching tiles. This keeps the
// 16384x8192 map under 10 MiB even with the index, instead of 128 MiB.
const MAP_WIDTH: usize = 16384;
const TILES: usize = MAP_WIDTH * MAP_WIDTH / 512;
struct Countries {
    codes: Vec<&'static str>,
    blocks: Vec<u32>,
    pixels: Vec<u8>,
}
impl Countries {
    fn load() -> Self {
        let codes = include_str!("../../assets/regions.txt").lines().collect();
        let mut decoder =
            flate2::read::GzDecoder::new(&include_bytes!("../../assets/regions.gz")[..]);
        let mut raw = vec![0u8; TILES * 4];
        decoder.read_exact(&mut raw).expect("country index");
        let blocks: Vec<u32> = raw
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        drop(raw);
        let mut pixels = vec![0; 256 * (1 + *blocks.iter().max().unwrap() as usize)];
        decoder.read_exact(&mut pixels).expect("country tiles");
        Self {
            codes,
            blocks,
            pixels,
        }
    }
    fn pixel(&self, x: usize, y: usize) -> u8 {
        let offset = self.blocks[(y / 16) * (MAP_WIDTH / 16) + x / 16] as usize;
        self.pixels[offset * 256 + (y % 16) * 16 + x % 16]
    }
    fn at(&self, lon: f32, lat: f32) -> u8 {
        let x = ((lon + 180.).rem_euclid(360.) * (MAP_WIDTH as f32 / 360.)) as usize % MAP_WIDTH;
        let y = (((90. - lat) * (MAP_WIDTH as f32 / 360.)) as usize).min(MAP_WIDTH / 2 - 1);
        self.pixel(x, y)
    }
}
fn location(uv: Vec2, angle: f32, tilt: f32) -> Option<(f32, f32)> {
    let zz = 1. - uv.length_sq();
    if zz < 0. {
        return None;
    }
    let (st, ct) = tilt.sin_cos();
    let lat = (-uv.y * ct + zz.sqrt() * st)
        .clamp(-1., 1.)
        .asin()
        .to_degrees();
    let lon = (uv.x.atan2(zz.sqrt() * ct + uv.y * st) - angle).to_degrees();
    Some((lat, (lon + 180.).rem_euclid(360.) - 180.))
}
// Native orthographic globe. Reuse the inverse projection while only longitude changes.
#[derive(Default)]
struct Atlas {
    countries: Option<Countries>,
    selected_region: u8,
    hover_region: u8,
    political: bool,

    maps: Option<[image::RgbImage; 2]>,
    index: Vec<(usize, f32, usize, f32, f32, f32)>,
    fast: bool,
    projection: Option<(usize, f32, f32)>,
    rendered: Option<(f32, i64)>,
    texture: Option<TextureHandle>,
}
impl Atlas {
    fn draw(
        &mut self,
        ctx: &Context,
        p: &Painter,
        r: Rect,
        angle: f32,
        tilt: f32,
        zoom: f32,
        now: chrono::DateTime<chrono::Utc>,
    ) {
        let sun = Sun::now(now);
        let n = (r.width() * ctx.pixels_per_point())
            .clamp(240., if self.fast { 396. } else { 920. }) as usize;
        if !self.political && self.maps.is_none() {
            self.maps = Some({
                [
                    include_bytes!("../../assets/orbe0.jpg").as_slice(),
                    include_bytes!("../../assets/orbe1.jpg").as_slice(),
                ]
                .map(|bytes| {
                    image::load_from_memory(bytes)
                        .expect("embedded Earth")
                        .into_rgb8()
                })
            });
        }
        let w = if self.political {
            MAP_WIDTH
        } else {
            self.maps.as_ref().unwrap()[0].width() as usize
        };
        let (st, ct) = tilt.sin_cos();
        let tau = std::f32::consts::TAU;
        let m = w as f32 / tau;
        if self.projection != Some((n, tilt, zoom)) {
            self.projection = Some((n, tilt, zoom));
            self.rendered = None;
            self.index.clear();
            let step = 1. / (n as f32 * 0.47 * zoom);
            for y in 0..n {
                let v = (n as f32 * 0.5 - y as f32 - 0.5) * step;
                for x in 0..n {
                    let u = (x as f32 + 0.5 - n as f32 * 0.5) * step;
                    let zz = 1. - u * u - v * v;
                    if zz < 0. {
                        continue;
                    }
                    let z = zz.sqrt();
                    let a = (v * ct + z * st).clamp(-1., 1.);
                    let b = u.atan2(z * ct - v * st);
                    let row = if self.political {
                        ((0.5 - a.asin() * 2. / tau) * (MAP_WIDTH / 2) as f32) as usize
                    } else {
                        ((0.5 - a.atanh() / tau) * w as f32).clamp(0., (w - 1) as f32) as usize
                    };
                    self.index
                        .push((y * n + x, b * m, row * w, a, (1. - a * a).sqrt(), z));
                }
            }
        }
        let phase = (
            angle,
            if self.political {
                self.hover_region as i64 + 256 * self.selected_region as i64
            } else {
                now.timestamp() / 60
            },
        );
        if self.rendered != Some(phase) {
            self.rendered = Some(phase);
            let mut img = ColorImage::new([n, n], Color32::TRANSPARENT);
            let dx = 0.5 * w as f32 - angle.rem_euclid(tau) * m + 2. * w as f32;
            let light: Vec<_> = (0..w)
                .map(|i| sun.c * ((i as f32 - w as f32 * 0.5) / m - sun.lon).cos())
                .collect();
            if self.political {
                let data = self.countries.as_ref().unwrap();
                let mut prev = vec![0u8; n];
                let mut last = 0;
                let mut prior = usize::MAX;
                for &(i, b, row, _, _, z) in &self.index {
                    let x = (b + dx) as usize % MAP_WIDTH;
                    let code = data.pixel(x, (row / w).min(MAP_WIDTH / 2 - 1));
                    let border = (last != code && prior.wrapping_add(1) == i && i % n != 0)
                        || prev[i % n] != code;
                    let lit =
                        |v: u8| v != 0 && (v == self.selected_region || v == self.hover_region);
                    let rgb = if border && zoom > 2. && (lit(code) || lit(last) || lit(prev[i % n]))
                    {
                        [216, 239, 255]
                    } else if border {
                        [22, 39, 61]
                    } else if code == 0 {
                        [13, 26, 45]
                    } else if code == self.hover_region || code == self.selected_region {
                        [107, 182, 255]
                    } else {
                        [145, 163, 185]
                    };
                    let light = 0.61 + 0.39 * z;
                    let [r, g, b] = rgb.map(|v| (v as f32 * light) as u8);
                    img.pixels[i] = Color32::from_rgb(r, g, b);
                    last = code;
                    prior = i;
                    prev[i % n] = code;
                }
            } else {
                let maps = self.maps.as_ref().unwrap();
                for &(i, b, row, a, c, z) in &self.index {
                    let fx = b + dx;
                    let column = (fx as usize) % w;
                    let px = 3 * (row + column);
                    let day = (0.47 + 4.8 * (a * sun.s + c * light[column])).clamp(0., 1.);
                    let rim = (1. - z).powi(4);
                    let rgb = [0, 1, 2].map(|k| {
                        let sample = |map: &image::RgbImage| {
                            let a = map.as_raw()[px + k] as f32;
                            if self.fast {
                                return a;
                            }
                            let next = 3 * (row + (column + 1) % w);
                            a + (map.as_raw()[next + k] as f32 - a) * fx.fract()
                        };
                        let d = sample(&maps[0]);
                        let l = sample(&maps[1]);
                        let f = day * (d * 1.09 + 2.) + (1. - day) * l * [1.48, 1.23, 1.03][k];
                        (f * (0.86 + 0.14 * z) + [38., 117., 192.][k] * rim + [1., 5., 11.][k])
                            as u8
                    });
                    img.pixels[i] = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                }
            }
            if let Some(t) = &mut self.texture {
                t.set(img, TextureOptions::LINEAR)
            } else {
                self.texture = Some(ctx.load_texture("Orbe", img, TextureOptions::LINEAR))
            }
        }
        p.image(
            self.texture.as_ref().unwrap().id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
    }
}

#[derive(Clone, serde::Deserialize)]
struct Station {
    #[serde(default)]
    state: String,
    #[serde(default)]
    country: String,
    name: String,
    url_resolved: String,
    countrycode: String,
    geo_lat: Option<f32>,
    geo_long: Option<f32>,
    #[serde(default)]
    bitrate: Option<u32>,
    #[serde(default)]
    tags: Option<String>,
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
    for server in ["de1", "de2", "fi1", "all"] {
        let base = format!("https://{server}.api.radio-browser.info/json/stations/search");
        let mut get = agent
            .get(&base)
            .set("User-Agent", concat!("Nextbox/", env!("CARGO_PKG_VERSION")))
            .query("hidebroken", "true")
            .query("is_https", "true")
            .query("codec", "MP3")
            .query("order", "clickcount")
            .query("reverse", "true");
        if region.is_empty() {
            get = get.query("has_geo_info", "true").query("limit", "8000");
        } else {
            get = get.query("countrycode", region).query("limit", "700");
        }
        let Ok(reply) = get.call() else { continue };
        if let Ok(items) = serde_json::from_reader::<_, Vec<Station>>(BufReader::new(
            reply.into_reader().take(20_000_000),
        )) {
            let mut seen = std::collections::HashSet::new();
            let rows: Vec<_> = items
                .into_iter()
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
    tab: usize,
    atlas: Atlas,
    target: Option<(f32, f32, f32)>,
    selected: Option<String>,
    filter: Option<String>,
    matches: Vec<usize>,
    country_menu: bool,
    satellite: bool,
    clicked_country: Option<String>,
}
#[cfg(test)]
fn project(lat: f32, lon: f32, angle: f32) -> Option<Vec2> {
    let (a, b) = lat.to_radians().sin_cos();
    let (x, z) = (lon.to_radians() + angle).sin_cos();
    (b * z >= 0. && lat.abs() <= 90. && lon.abs() <= 180.).then_some(vec2(b * x, -a))
}
impl Radio {
    fn request(&mut self, ctx: &Context, region: &str) {
        self.matches.clear();
        self.filter = None;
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
    fn fly(&mut self, lat: f32, lon: f32, zoom: f32) {
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return;
        }
        self.stopped = true;
        let delta = (-lon.to_radians() - self.angle + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        self.target = Some((self.angle + delta, lat.to_radians(), zoom));
    }
    fn globe(&mut self, ui: &mut Ui, r: Rect, reduce: bool) -> Option<usize> {
        self.zoom = self.zoom.max(1.);
        let moving = ui.input(|i| i.stable_dt.min(0.1));
        if let Some((angle, tilt, z)) = self.target {
            let t = if reduce {
                1.
            } else {
                1. - (-6.8 * moving).exp()
            };
            self.angle += (angle - self.angle) * t;
            self.tilt += (tilt - self.tilt) * t;
            self.zoom += (z - self.zoom) * t;
            if (self.angle - angle).abs() + (self.tilt - tilt).abs() + (self.zoom - z).abs() < 0.002
            {
                self.target = None;
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(24));
            }
        }
        let hit = hit(ui, r, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);
        let center = r.center();
        if hit.hovered() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.1 {
                self.zoom = (self.zoom.max(1.) * (dy * 0.005).exp()).clamp(1., 14.);
                self.target = None;
                self.stopped = true
            }
        }
        let rad = r.width() * 0.47 * self.zoom.max(1.);
        if hit.dragged() {
            self.angle += hit.drag_delta().x / rad;
            self.tilt = (self.tilt + hit.drag_delta().y / rad).clamp(-1.43, 1.43);
            self.target = None;
            self.stopped = true;
        }
        if !self.stopped && !reduce && !hit.hovered() {
            self.angle += ui.input(|i| i.stable_dt.min(0.1)) * 0.031;
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        }
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let (st, ct) = self.tilt.sin_cos();
        let point = |lat: f32, lon: f32| {
            let (y, b) = lat.to_radians().sin_cos();
            let (x, z) = (lon.to_radians() + self.angle).sin_cos();
            (y * st + b * z * ct >= 0. && lat.abs() <= 90. && lon.abs() <= 180.)
                .then(|| center + vec2(b * x, -y * ct + b * z * st) * rad)
        };
        if self.zoom < 1.04 {
            for i in 1..=7 {
                p.circle_stroke(
                    center,
                    rad + i as f32 * 1.9,
                    Stroke::new(
                        2.,
                        Color32::from_rgba_unmultiplied(77, 167, 255, (45. / i as f32) as u8),
                    ),
                );
            }
        }
        let fast = self.target.is_some()
            || hit.dragged()
            || hit.hovered() && ui.input(|i| i.smooth_scroll_delta.y.abs() > 0.1);
        if fast {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        self.atlas.fast = fast;
        if self.atlas.political == self.satellite {
            self.atlas.political = !self.satellite;
            self.atlas.projection = None;
        }
        let countries = self.atlas.countries.get_or_insert_with(Countries::load);
        let over = hit
            .hover_pos()
            .and_then(|p| location((p - center) / rad, self.angle, self.tilt));
        let code = over.map(|(lat, lon)| countries.at(lon, lat)).unwrap_or(0);
        self.atlas.hover_region = code;
        self.atlas.selected_region = countries
            .codes
            .iter()
            .position(|a| *a == self.region)
            .unwrap_or(0) as u8;
        let pick = countries.codes[code as usize];
        self.atlas.draw(
            ui.ctx(),
            &p,
            r,
            self.angle,
            self.tilt,
            self.zoom,
            chrono::Utc::now(),
        );
        p.circle_stroke(center, rad, Stroke::new(1., BLUE.gamma_multiply(0.48)));
        if self.zoom > 1.4 {
            let mut labels: Vec<Rect> = Vec::new();
            for c in CAPITALS.iter().chain(
                [
                    ("EC", "Manta", -0.95, -80.72, ""),
                    ("EC", "Guayaquil", -2.16, -79.84, ""),
                    ("EC", "Cuenca", -2.82, -79.0, ""),
                ]
                .iter(),
            ) {
                if let Some(at) = point(c.2, c.3).filter(|pt| r.shrink(23.).contains(*pt)) {
                    let label = if c.0 == "EC" && c.1 == "Ecuador" && self.zoom > 6. {
                        "Quito"
                    } else {
                        c.1
                    };
                    let pos = at - vec2(0., 18.);
                    let bounds = Rect::from_center_size(
                        pos,
                        vec2(8. * label.chars().count() as f32 + 8., 20.),
                    );
                    if labels.iter().any(|r| r.intersects(bounds)) {
                        continue;
                    }
                    labels.push(bounds);
                    p.rect_filled(bounds, 7, Color32::from_black_alpha(164));
                    p.text(
                        pos,
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(13.),
                        WHITE,
                    );
                }
            }
        }
        let mut nearest = None;
        let mut limit = 12.;
        // Coalesce overlapping markers, but still hit-test every visible station.
        let pitch = if fast { 10. } else { 5.8 };
        let cols = (r.width() / pitch).ceil() as usize + 1;
        let mut occupied = vec![false; cols * cols];
        for (i, s) in self.rows.iter().enumerate() {
            if self.tab == 0
                && !self.search.trim().is_empty()
                && self.matches.binary_search(&i).is_err()
            {
                continue;
            }
            let (Some(lat), Some(lon)) = (s.geo_lat, s.geo_long) else {
                continue;
            };
            if let Some(at) = point(lat, lon).filter(|p| r.contains(*p)) {
                let active = self.selected.as_ref() == Some(&s.url_resolved);
                let cell = ((at.y - r.top()) / pitch) as usize * cols
                    + ((at.x - r.left()) / pitch) as usize;
                if active || !std::mem::replace(&mut occupied[cell], true) {
                    let radius = if active {
                        4.8
                    } else {
                        (1.5 * self.zoom.sqrt()).min(3.3)
                    };
                    let col = if active {
                        AMBER
                    } else if self.satellite {
                        accent()
                    } else {
                        WHITE
                    };
                    p.circle_filled(at, radius * 2.6, col.gamma_multiply(0.17));
                    p.circle_filled(at, radius, col);
                    if active {
                        p.circle_stroke(at, 10., Stroke::new(1.5, WHITE));
                    }
                }
                if let Some(pt) = hit.hover_pos() {
                    let d = at.distance(pt);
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
                if self.region.is_empty() && self.zoom < 2. && self.rows[i].countrycode.len() == 2 {
                    self.clicked_country = Some(self.rows[i].countrycode.clone());
                    return None;
                }
                return Some(i);
            }
        } else if !pick.is_empty() && !hit.dragged() {
            let clicked = hit.clicked();
            hit.on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!("{} · Explorar emisoras", country(pick)));
            if clicked {
                if let Some((lat, lon)) = over {
                    self.fly(
                        lat,
                        lon,
                        if pick == "EC" {
                            12.
                        } else {
                            self.zoom.max(3.3)
                        },
                    );
                }
                self.clicked_country = Some(pick.to_owned());
            }
        }
        None
    }
}
fn surface(ui: &Ui, r: Rect) {
    block(ui, r, 20, Color32::from_rgba_unmultiplied(17, 28, 49, 228));
    ui.painter().rect_stroke(
        r,
        20,
        Stroke::new(1., Color32::from_rgba_unmultiplied(156, 198, 255, 39)),
        StrokeKind::Inside,
    );
}
impl App {
    pub(super) fn world(&mut self, ctx: &Context) {
        let radio = &mut self.desk.radio;
        if !radio.started {
            radio.angle = 1.36;
            radio.tilt = 0.09;
            radio.request(ctx, "");
        }
        if let Some(rx) = &radio.rx {
            match rx.try_recv() {
                Ok(data) => {
                    if !radio.region.is_empty() && !CAPITALS.iter().any(|c| c.0 == radio.region) {
                        if let Some((a, b)) =
                            data.iter().find_map(|s| Some((s.geo_lat?, s.geo_long?)))
                        {
                            radio.fly(a, b, 3.);
                        }
                    }
                    radio.rows = data;
                    radio.filter = None;
                    radio.rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => radio.rx = None,
                _ => {}
            }
        }
        if radio.region == "saved" && radio.filter.is_none() {
            radio.rows = self
                .db
                .stations
                .iter()
                .map(|(n, u)| Station {
                    name: n.clone(),
                    url_resolved: u.clone(),
                    countrycode: "Personal".into(),
                    state: String::new(),
                    country: String::new(),
                    bitrate: None,
                    tags: None,
                    codec: "MP3".into(),
                    hls: 0,
                    geo_lat: None,
                    geo_long: None,
                })
                .collect();
        }
        let now = chrono::Utc::now();
        let sun = Sun::now(now);
        let mut close = false;
        let mut changed = false;
        let mut station = None;
        let mut volume = None;
        let mut region = None;
        let mut stop = false;
        let dialog = Modal::new("world-radio".into())
            .frame(Frame::NONE.fill(SEA).corner_radius(26).inner_margin(16))
            .show(ctx, |ui| {
                let dim = ctx.screen_rect().size() - vec2(70., 70.);
                let area = ui
                    .allocate_exact_size(dim.min(vec2(1480., 980.)), Sense::hover())
                    .0;
                let nav = area.with_max_x(area.left() + (area.width() * 0.30).clamp(310., 370.));
                let sky = area.with_min_x(nav.right() + 14.);
                let x = nav.left() + 17.;
                let w = nav.width() - 34.;
                let top = nav.top();
                for i in 1..610u32 {
                    let a = i.wrapping_mul(2654435761);
                    let pos = sky.min
                        + vec2(
                            (a & 65535) as f32 / 65536. * sky.width(),
                            (a.rotate_left(12).wrapping_mul(16807) & 65535) as f32 / 65536.
                                * sky.height(),
                        );
                    ui.painter().circle_filled(
                        pos,
                        if i % 9 == 0 { 1.12 } else { 0.68 },
                        glass::white((a % 130 + 32) as u8),
                    );
                }
                surface(ui, nav);
                glyph(ui, pos2(x + 15., top + 32.), ic::PLANET, 31., accent());
                title(ui, x + 40., top + 32., "Radio", 28., WHITE, w - 120.);
                text(
                    ui,
                    x,
                    top + 62.,
                    &format!(
                        "Radio mundial   ·   {} local",
                        now.with_timezone(&chrono::Local).format("%H:%M")
                    ),
                    14.,
                    MIST,
                );
                if btn(
                    ui,
                    nav.right() - 65.,
                    top + 32.,
                    ic::BOOKMARK_SIMPLE,
                    "Mis radios",
                    if radio.region == "saved" {
                        accent()
                    } else {
                        WHITE
                    },
                ) {
                    region = Some("saved".to_owned());
                }
                if btn(
                    ui,
                    nav.right() - 27.,
                    top + 32.,
                    if radio.add { ic::X } else { ic::PLUS },
                    "Añadir emisora",
                    WHITE,
                ) {
                    radio.add = !radio.add;
                    radio.country_menu = false;
                }
                for (i, n) in ["Radios", "De noche", "De día"].iter().enumerate() {
                    if chip(
                        ui,
                        rect(x + i as f32 * (w + 6.) / 3., top + 86., (w - 12.) / 3., 34.),
                        n,
                        radio.tab == i,
                    ) {
                        radio.tab = i;
                        radio.search.clear();
                        radio.country_menu = false;
                        radio.add = false;
                    }
                }
                let mut y = top + 134.;
                if radio.add {
                    ui.put(
                        rect(x, y, w, 34.),
                        TextEdit::singleline(&mut radio.custom)
                            .char_limit(60)
                            .hint_text("Nombre de la emisora"),
                    );
                    ui.put(
                        rect(x, y + 42., w, 34.),
                        TextEdit::singleline(&mut radio.url)
                            .char_limit(2048)
                            .hint_text("URL directa MP3 · HTTPS"),
                    );
                    let ok =
                        !radio.custom.trim().is_empty() && stream::station_url(radio.url.trim());
                    if chip(ui, rect(x, y + 84., w, 34.), "Guardar en Mis radios", ok) && ok {
                        self.db.stations.retain(|(_, u)| u != radio.url.trim());
                        self.db
                            .stations
                            .push((radio.custom.trim().into(), radio.url.trim().into()));
                        changed = true;
                        radio.add = false;
                        radio.custom.clear();
                        radio.url.clear();
                        region = Some("saved".into());
                    }
                    y += 128.;
                } else {
                    let search = rect(x, y, w, 37.);
                    block(ui, search, 12, glass::white(17));
                    center(
                        ui,
                        search.left_center() + vec2(18., 0.),
                        ic::MAGNIFYING_GLASS,
                        18.,
                        MIST,
                    );
                    ui.put(
                        search.shrink2(vec2(4., 5.)).with_min_x(x + 34.),
                        TextEdit::singleline(&mut radio.search)
                            .frame(false)
                            .hint_text(if radio.tab == 0 {
                                "Emisora, género o país"
                            } else {
                                "Buscar país"
                            })
                            .char_limit(70),
                    );
                    y += 49.;
                }
                if radio.tab == 0 && !radio.add {
                    let label = match radio.region.as_str() {
                        "" => "Todo el mundo",
                        "saved" => "Mis radios",
                        k => country(k),
                    };
                    if button(ui, rect(x, y, w - 42., 32.), ic::GLOBE, label, false) {
                        radio.country_menu = !radio.country_menu;
                        radio.search.clear();
                    }
                    if btn(
                        ui,
                        x + w - 17.,
                        y + 16.,
                        ic::ARROW_CLOCKWISE,
                        "Recargar",
                        MIST,
                    ) && radio.rx.is_none()
                    {
                        region = Some(radio.region.clone());
                    }
                    y += 43.;
                    if nav.height() > 545. && !radio.country_menu {
                        for (i, (label, key)) in [
                            ("Todas", ""),
                            ("Pop", "pop"),
                            ("Rock", "rock"),
                            ("Salsa", "salsa"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            if chip(
                                ui,
                                rect(x + i as f32 * (w + 4.) / 4., y, (w - 12.) / 4., 31.),
                                label,
                                radio.search == *key,
                            ) {
                                radio.search = key.to_string();
                            }
                        }
                        y += 39.;
                    }
                }
                if radio.country_menu {
                    ui.put(
                        rect(x, y, 90., 32.),
                        TextEdit::singleline(&mut radio.code)
                            .char_limit(2)
                            .hint_text("ISO · EC"),
                    );
                    if chip(ui, rect(x + 96., y, w - 96., 32.), "Ir al país", false)
                        && radio.code.len() == 2
                        && radio.code.bytes().all(|c| c.is_ascii_alphabetic())
                    {
                        region = Some(radio.code.to_ascii_uppercase());
                    }
                    y += 42.;
                }
                let query = fold(radio.search.trim());
                if radio.filter.as_ref() != Some(&query) {
                    radio.matches = radio
                        .rows
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| {
                            query.is_empty()
                                || fold(&format!(
                                    "{} {} {} {} {} {}",
                                    s.tags.as_deref().unwrap_or_default(),
                                    s.name,
                                    s.state,
                                    country(&s.countrycode),
                                    s.country,
                                    s.countrycode
                                ))
                                .contains(&query)
                        })
                        .map(|(i, _)| i)
                        .collect();
                    radio.filter = Some(query.clone());
                }
                let list = rect(x - 4., y + 29., w + 8., (nav.bottom() - y - 43.).max(15.));
                let mut body = panel(ui, list);
                let scroll = ScrollArea::vertical()
                    .id_salt(("orbe", radio.tab, &radio.region, &query, radio.country_menu))
                    .auto_shrink([false, true]);
                let status: String;
                if radio.country_menu {
                    let mut countries = vec![("", "Todo el mundo"), ("saved", "Mis radios")];
                    countries.extend(catalog::REGIONS.iter().copied());
                    for a in CAPITALS {
                        if !countries.iter().any(|c| c.0 == a.0) {
                            countries.push((a.0, a.1));
                        }
                    }
                    countries[2..].sort_by_key(|c| c.1);
                    status = "Elige una región".into();
                    scroll.show(&mut body, |ui| {
                        for (code, name) in countries {
                            if !fold(name).contains(&query) {
                                continue;
                            }
                            let r = band(ui, 35.);
                            if ui.is_rect_visible(r) && chip(ui, r, name, code == radio.region) {
                                region = Some(code.into());
                            }
                        }
                    });
                } else if radio.tab > 0 {
                    let night = radio.tab == 1;
                    let choices: Vec<_> = CAPITALS
                        .iter()
                        .filter(|c| {
                            (sun.height(c.2, c.3) < 0.) == night && fold(c.1).contains(&query)
                        })
                        .collect();
                    status = format!("{} países según su capital", choices.len());
                    scroll.show_rows(&mut body, 48., choices.len(), |ui, rows| {
                        for i in rows {
                            let &(code, name, _, _, tz) = choices[i];
                            let time = now.with_timezone(&tz.parse::<chrono_tz::Tz>().unwrap());
                            let r = band(ui, 48.);
                            let h = hit(ui, r, Sense::click());
                            if h.hovered() {
                                block(ui, r, 12, glass::white(19));
                            }
                            let col = if night { AMBER } else { BLUE };
                            center(
                                ui,
                                r.left_center() + vec2(19., 0.),
                                if night { ic::MOON_STARS } else { ic::SUN },
                                20.,
                                col,
                            );
                            title(
                                ui,
                                r.left() + 40.,
                                r.center().y,
                                name,
                                15.,
                                WHITE,
                                r.width() - 105.,
                            );
                            center(
                                ui,
                                r.right_center() - vec2(34., 0.),
                                &time.format("%H:%M").to_string(),
                                15.,
                                col,
                            );
                            if h.clicked() {
                                region = Some(code.into());
                            }
                        }
                    });
                } else if radio.rx.is_some() {
                    status = "Buscando emisoras…".into();
                    for i in 0..(list.height() / 54.) as usize {
                        motion::skeleton(&body, rect(x, y + 41. + i as f32 * 54., w, 36.), 10);
                    }
                } else if radio.matches.is_empty() {
                    status = if radio.region == "saved" {
                        "Sin emisoras guardadas"
                    } else if !query.is_empty() {
                        "Sin coincidencias"
                    } else {
                        "No se encontraron señales MP3 HTTPS"
                    }
                    .into();
                    if !radio.add
                        && chip(
                            &mut body,
                            Rect::from_center_size(list.center(), vec2(183., 36.)),
                            "Explorar el mundo",
                            false,
                        )
                    {
                        region = Some(String::new());
                    }
                } else {
                    status = format!("{} emisoras   ·   MP3", radio.matches.len());
                    scroll.show_rows(&mut body, 56., radio.matches.len(), |ui, rows| {
                        for i in rows {
                            let k = radio.matches[i];
                            let s = &radio.rows[k];
                            let row = band(ui, 56.);
                            let h = hit(ui, row.with_max_x(row.right() - 36.), Sense::click());
                            let active = self.now.live.is_some()
                                && radio.selected.as_ref() == Some(&s.url_resolved);
                            if active || h.hovered() {
                                block(
                                    ui,
                                    row,
                                    13,
                                    if active {
                                        Color32::from_rgb(27, 66, 74)
                                    } else {
                                        glass::white(17)
                                    },
                                );
                            }
                            let dot = row.left_center() + vec2(15., 0.);
                            let c = match (s.geo_lat, s.geo_long) {
                                (Some(a), Some(b)) if sun.height(a, b) < 0. => AMBER,
                                (Some(_), Some(_)) => BLUE,
                                _ => MIST,
                            };
                            if active || h.hovered() {
                                glyph(
                                    ui,
                                    dot,
                                    if active { ic::STOP } else { ic::PLAY },
                                    15.,
                                    accent(),
                                );
                            } else {
                                ui.painter().circle_filled(dot, 9., c.gamma_multiply(0.11));
                                ui.painter().circle_filled(dot, 4., c);
                            }
                            title(
                                ui,
                                row.left() + 34.,
                                row.center().y - 9.,
                                s.name.trim(),
                                15.,
                                if active { accent() } else { WHITE },
                                row.width() - 72.,
                            );
                            let mut sub = country(&s.countrycode).to_string();
                            if sub == s.countrycode && !s.country.is_empty() {
                                sub.clone_from(&s.country);
                            }
                            if !s.state.is_empty() {
                                sub.push_str("  ·  ");
                                sub.push_str(&s.state);
                            }
                            if let Some(rate) = s.bitrate.filter(|n| *n > 0) {
                                sub.push_str(&format!("  ·  {rate} kbps"));
                            }
                            title(
                                ui,
                                row.left() + 34.,
                                row.center().y + 12.,
                                &sub,
                                13.,
                                MIST,
                                row.width() - 72.,
                            );
                            if h.on_hover_text(&s.name).clicked() {
                                station = Some(k);
                            }
                            let saved = self.db.stations.iter().any(|(_, u)| u == &s.url_resolved);
                            if btn(
                                ui,
                                row.right() - 18.,
                                row.center().y,
                                if saved { ic::MINUS_CIRCLE } else { ic::PLUS },
                                if saved {
                                    "Quitar de Mis radios"
                                } else {
                                    "Guardar en Mis radios"
                                },
                                if saved { accent() } else { MIST },
                            ) {
                                if saved {
                                    self.db.stations.retain(|(_, u)| u != &s.url_resolved);
                                } else {
                                    self.db
                                        .stations
                                        .push((s.name.clone(), s.url_resolved.clone()));
                                }
                                changed = true;
                                radio.filter = None;
                            }
                        }
                    });
                }
                text(ui, x, y + 10., &status, 13., MIST);
                let d = (sky.width() - 20.).min(sky.height() - 116.);
                let globe = Rect::from_center_size(sky.center() - vec2(0., 21.), Vec2::splat(d));
                station = station.or(radio.globe(ui, globe, self.db.reduce_motion));

                if let Some(code) = radio.clicked_country.take() {
                    region = Some(code)
                }

                let mid = sky.center().x;
                let cy = sky.top() + 21.;
                let navbox = Rect::from_center_size(pos2(mid, cy), vec2(174., 41.));
                if btn(
                    ui,
                    mid - 115.,
                    cy,
                    ic::GLOBE,
                    if radio.satellite {
                        "Ver fronteras"
                    } else {
                        "Vista satélite"
                    },
                    BLUE,
                ) {
                    radio.satellite = !radio.satellite;
                }
                if btn(ui, mid + 115., cy, ic::PLANET, "Todo el mundo", BLUE) {
                    region = Some(String::new());
                }
                surface(ui, navbox);
                for (i, (icon, tip)) in [
                    (ic::MINUS, "Alejar"),
                    (ic::PLUS, "Acercar"),
                    (ic::ARROW_CLOCKWISE, "Restablecer"),
                    (
                        if radio.stopped { ic::PLAY } else { ic::PAUSE },
                        "Giro automático",
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let xx = mid - 63. + i as f32 * 42.;
                    if i == 3 && self.db.reduce_motion {
                        center(ui, pos2(xx, cy), ic::PAUSE, 17., MIST);
                        continue;
                    }
                    if btn(ui, xx, cy, icon, tip, WHITE) {
                        if i < 2 {
                            radio.zoom =
                                (radio.zoom * if i == 0 { 0.72 } else { 1.4 }).clamp(1., 14.);
                            radio.stopped = true;
                            radio.target = None;
                        }
                        if i == 2 {
                            radio.fly(4., -78., 1.);
                        }
                        if i == 3 {
                            radio.target = None;
                            radio.stopped = !radio.stopped;
                        }
                    }
                }
                close = btn(ui, sky.right() - 16., cy, ic::X, "Cerrar", WHITE);
                let line = Rect::from_center_size(
                    pos2(mid, sky.bottom() - 51.),
                    vec2(sky.width().min(530.), 58.),
                );
                surface(ui, line);
                if let Some(n) = &self.now.live {
                    stop = btn(
                        ui,
                        line.left() + 26.,
                        line.center().y,
                        ic::STOP,
                        "Detener radio",
                        accent(),
                    );
                    title(
                        ui,
                        line.left() + 54.,
                        line.center().y - 9.,
                        n,
                        16.,
                        WHITE,
                        line.width() - 223.,
                    );
                    text(
                        ui,
                        line.left() + 54.,
                        line.center().y + 12.,
                        if self.now.loading {
                            "Conectando…"
                        } else {
                            "En directo"
                        },
                        13.,
                        accent(),
                    );
                } else {
                    glyph(
                        ui,
                        line.left_center() + vec2(27., 0.),
                        ic::BROADCAST,
                        24.,
                        accent(),
                    );
                    let msg = if radio.selected.is_some() && self.now.error.is_some() {
                        "Emisora no disponible"
                    } else {
                        if radio.region.is_empty() && radio.zoom < 2. {
                            "Elige un país"
                        } else {
                            "Elige una emisora"
                        }
                    };
                    title(
                        ui,
                        line.left() + 52.,
                        line.center().y,
                        msg,
                        15.,
                        WHITE,
                        line.width() - 214.,
                    );
                }
                center(
                    ui,
                    line.right_center() - vec2(145., 0.),
                    ic::SPEAKER_HIGH,
                    19.,
                    MIST,
                );
                volume = slider(
                    ui,
                    rect(line.right() - 124., line.center().y - 14., 101., 28.),
                    if self.muted { 0. } else { self.db.volume() },
                );
                center(
                    ui,
                    pos2(mid, sky.bottom() - 6.),
                    if radio.satellite {
                        "Radio Browser  ·  NASA GIBS"
                    } else {
                        "Radio Browser  ·  Natural Earth"
                    },
                    12.,
                    MIST,
                );
            });
        if let Some(s) = station.and_then(|k| radio.rows.get(k)).cloned() {
            if self.now.live.is_some() && radio.selected.as_ref() == Some(&s.url_resolved) {
                stop = true;
            } else {
                if let (Some(a), Some(b)) = (s.geo_lat, s.geo_long) {
                    radio.fly(a, b, radio.zoom.max(3.3));
                }
                radio.selected = Some(s.url_resolved.clone());
                self.engine.send(Command::Tune(s.name, s.url_resolved));
            }
        }
        if let Some(code) = region {
            radio.tab = 0;
            radio.country_menu = false;
            radio.search.clear();
            radio.filter = None;
            radio.add = false;
            if code == "saved" {
                radio.rx = None;
                radio.region = code;
                radio.rows.clear();
            } else {
                if code == "EC" {
                    radio.fly(-1.85, -78.65, 12.);
                } else if let Some(c) = CAPITALS.iter().find(|c| c.0 == code) {
                    radio.fly(c.2, c.3, 3.);
                } else if code.is_empty() {
                    radio.fly(4., -78., 1.);
                }
                radio.request(ctx, &code);
            }
        }
        if stop && self.now.live.is_some() {
            self.engine.send(Command::Toggle);
            radio.selected = None;
        }
        ctx.request_repaint_after(Duration::from_secs(60 - now.second() as u64));
        if close || dialog.should_close() {
            radio.open = false;
            radio.atlas = Default::default();
        }
        if let Some(v) = volume {
            self.muted = false;
            self.db.volumes[0] = v;
            self.adjust();
        }
        if changed {
            self.changed();
        }
    }
}
#[test]
fn orbe_zones_and_solar_position() {
    assert_eq!(CAPITALS.len(), 32);
    for c in CAPITALS {
        assert!(c.4.parse::<chrono_tz::Tz>().is_ok());
    }
    let s = Sun::now(chrono::DateTime::from_timestamp(12 * 3600, 0).unwrap());
    assert!(s.height(0., 0.) > 0.9 && s.height(0., 180.) < -0.9);
    assert_eq!(fold("Perú"), "peru");
}
#[test]
fn globe_culls_back_and_invalid_coordinates() {
    assert!(project(0., 180., 0.).is_none());
    assert_eq!(project(0., 0., 0.), Some(Vec2::ZERO));
    assert!(project(100., 10., 0.).is_none());
}

#[test]
fn earth_texture_and_atmosphere_stay_inside_globe() {
    let ctx = Context::default();
    let mut radio = Radio {
        angle: 1.2,
        satellite: true,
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

#[test]
fn map_picker_ecuador_and_ocean() {
    let countries = Countries::load();
    assert_eq!(countries.codes[countries.at(-78.5, -0.2) as usize], "EC");
    assert_eq!(countries.codes[countries.at(-74.1, 4.7) as usize], "CO");
    assert_eq!(countries.at(-118., -4.), 0);
    assert_eq!(countries.codes[countries.at(-80.72, -0.95) as usize], "EC");
    assert!(countries
        .pixels
        .iter()
        .all(|v| (*v as usize) < countries.codes.len()));
    assert!(location(vec2(1.1, 0.), 0., 0.).is_none());
    let (lat, lon) = location(Vec2::ZERO, 78.5f32.to_radians(), (-0.2f32).to_radians()).unwrap();
    assert_eq!(countries.codes[countries.at(lon, lat) as usize], "EC");
}
