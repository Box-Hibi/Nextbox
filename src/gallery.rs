use super::*;
mod clock;
mod styles;
use egui::epaint::{Mesh, Vertex};
use egui_phosphor::regular as ic;
use serde::{Deserialize, Serialize};
pub use styles::Style;

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Normal,
    Video,
    Lyrics,
}
#[derive(Default)]
pub struct Gallery {
    url: String,
    choices: Vec<catalog::Song>,
    clips: Option<Receiver<Vec<catalog::Song>>>,
    pick: Option<(Id, Receiver<Option<PathBuf>>)>,
    pub open: bool,
    custom: styles::State,
    pub neighbors: Vec<Id>,
    pub video: video::Video,
    pub(crate) search: media::LyricSearch,
    pub past: Option<Id>,
    pub since: f64,
    pub edit: Option<Edit>,
    scroll: usize,
    pub(crate) moving: bool,
    pending_seek: Option<(f64, f32)>,
}
impl Gallery {
    pub fn transition(&mut self, queue: &[Id], old: Option<Id>, id: Id, now: f64) {
        self.choices.clear();
        self.clips = None;
        self.pick = None;
        self.past = old.filter(|&o| o != id);
        self.since = now;
        self.custom.offset = 0;
        self.scroll = 0;
        self.search = Default::default();
        self.pending_seek = None;
        self.moving = false;
        self.edit = None;
        self.video = Default::default();
        self.neighbors = vec![id];
        if let Some(k) = queue.iter().position(|&x| x == id) {
            for d in [1, -1, 2, -2, 3, -3, 4, -4] {
                if let Some(&i) = queue.get(k.wrapping_add_signed(d)) {
                    if !self.neighbors.contains(&i) {
                        self.neighbors.push(i)
                    }
                }
            }
        }
        if let Some(p) = self.past {
            if !self.neighbors.contains(&p) {
                self.neighbors.push(p)
            }
        }
    }
    pub fn hide(&mut self) {
        self.custom.edit_clock = false;
        self.video = Default::default();
        self.edit = None;
        self.past = None;
        self.pending_seek = None;
        self.moving = false;
    }
}
const DARK: Color32 = Color32::from_rgb(25, 21, 22);
const RED: Color32 = Color32::from_rgb(177, 9, 38);
const WHITE: Color32 = Color32::WHITE;
fn tint(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0., 1.)) as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}
fn smooth(v: f32) -> f32 {
    let u = v.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
struct Layout {
    p: Painter,
    s: f32,
    o: Pos2,
    tilt: Option<styles::Tilt>,
}
impl Layout {
    fn text_at(&self, p: Pos2, t: &str, sz: f32, c: Color32) -> Rect {
        self.p.text(
            p,
            Align2::CENTER_CENTER,
            t,
            FontId::proportional(sz * self.s),
            c,
        )
    }
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }
    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_center_size(self.at(x, y), vec2(w, h) * self.s)
    }
    fn round(&self, r: Rect, rad: f32, color: Color32) {
        self.p
            .rect_filled(r, (rad * self.s).round().min(255.) as u8, color);
    }
    fn text(&self, x: f32, y: f32, t: &str, sz: f32, c: Color32) {
        self.p.text(
            self.at(x, y),
            Align2::CENTER_CENTER,
            t,
            FontId::proportional(sz * self.s),
            c,
        );
    }
    #[allow(clippy::too_many_arguments)]
    fn label(
        &self,
        x: f32,
        y: f32,
        t: &str,
        sz: f32,
        face: &str,
        c: Color32,
        width: f32,
        left: bool,
    ) -> Rect {
        let mut job = epaint::text::LayoutJob::simple_singleline(
            t.into(),
            FontId::new(sz * self.s, FontFamily::Name(face.into())),
            c,
        );
        job.wrap.max_width = width * self.s;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = false;
        let gal = self.p.layout_job(job);
        let size = gal.size();
        let r = Rect::from_min_size(
            self.at(x, y) - vec2(if left { 0. } else { size.x / 2. }, size.y / 2.),
            size,
        );
        self.p.galley(r.min, gal, c);
        r
    }
    fn hit(&self, ui: &mut Ui, key: &str, r: Rect) -> Response {
        let res = ui
            .interact(
                self.hit_rect(ui, r),
                ui.make_persistent_id(("controls", key)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if res.hovered() {
            self.round(r, 28., Color32::from_black_alpha(10));
        }
        res
    }
    fn icon(&self, ui: &mut Ui, x: f32, y: f32, icon: &str, tip: &str, color: Color32) -> bool {
        let r = self.hit(ui, tip, self.area(x, y, 58., 58.));
        if [ic::SKIP_BACK, ic::SKIP_FORWARD].contains(&icon) {
            view::glyph(ui, self.at(x, y), icon, 27. * self.s, color);
        } else {
            self.text(
                x,
                y,
                icon,
                if r.is_pointer_button_down_on() {
                    22.
                } else {
                    27.
                },
                color,
            );
        }
        r.on_hover_text(tip).clicked()
    }
}
fn card(
    l: &Layout,
    art: Option<&media::Art>,
    title: &str,
    x: f32,
    y: f32,
    w: f32,
    yaw: f32,
) -> Rect {
    let mut bounds = Rect::NOTHING;
    let project = |u: f32, v: f32| {
        let d = 985. / (985. + u * yaw.sin());
        l.at(x + u * d * yaw.cos(), y + v * d)
    };
    let half = w / 2.;
    let mut mesh = Mesh::default();
    let textured = art.and_then(|a| a.texture.as_ref());
    if let Some(tex) = textured {
        mesh.texture_id = tex.id()
    }
    let round = 0.095 * w;
    let cols = 22;
    for i in 0..=cols {
        let t = (1. - (std::f32::consts::PI * i as f32 / cols as f32).cos()) / 2.;
        let u = (t - 0.5) * w;
        let dx = (u.abs() - (half - round)).max(0.);
        let hh = half - round + (round * round - dx * dx).max(0.).sqrt();
        for (row, v) in [-hh, hh].into_iter().enumerate() {
            let point = project(u, v);
            bounds.extend_with(point);
            let (uv, color) = if textured.is_some() {
                (
                    pos2(t, 0.5 + v / w),
                    Color32::from_gray((255. - yaw.abs() * t * 26.) as u8),
                )
            } else {
                let n = title
                    .bytes()
                    .fold(1usize, |sum, c| sum.wrapping_add(c as usize));
                let col = [
                    RED,
                    Color32::from_rgb(26, 108, 126),
                    Color32::from_rgb(104, 66, 155),
                    Color32::from_rgb(198, 92, 37),
                ][n % 4];
                (
                    Pos2::ZERO,
                    tint(col, DARK, 0.11 + t * 0.29 + row as f32 * 0.32),
                )
            };
            mesh.vertices.push(Vertex {
                pos: point,
                uv,
                color,
            });
        }
        if i > 0 {
            let k = (i - 1) * 2;
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 2, k + 1, k + 3);
        }
    }

    l.p.add(Shape::mesh(mesh));

    if textured.is_none() {
        l.text(
            x,
            y,
            ic::MUSIC_NOTES,
            w * 0.24,
            Color32::from_white_alpha(215),
        );
    }
    bounds
}
#[derive(Clone, Copy, PartialEq)]
pub enum Edit {
    Link,
    Video,
    Text,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Preferences {
    pub minimal: bool,
    pub style: Option<Style>,
    clock: clock::Clock,
    pub still: bool,
    #[serde(skip)]
    pub subtitles: bool,
    pub lyrics: [f32; 2],
    pub captions: [f32; 2],
    pub font: f32,
    pub caption_size: f32,
    pub quality: u16,
    pub zoom: f32,
    pub fill: bool,
    pub offset: [f32; 2],
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            minimal: false,
            style: None,
            clock: Default::default(),
            still: false,
            subtitles: false,
            lyrics: [0.67, 0.49],
            captions: [0.74, 0.27],
            font: 1.,
            caption_size: 1.,
            quality: 0,
            zoom: 1.,
            fill: false,
            offset: [0., 0.],
        }
    }
}
impl Preferences {
    pub fn selected(&self) -> Style {
        self.style.unwrap_or(if self.minimal {
            Style::Hikiwi
        } else {
            Style::Carousel
        })
    }
    pub fn select(&mut self, style: Style) {
        self.style = Some(style);
        self.minimal = style == Style::Hikiwi;
    }

    pub fn sanitize(&mut self) {
        if ![0, 480, 720, 1080].contains(&self.quality) {
            self.quality = 0;
        }
        self.clock.sanitize();
        self.minimal = self.selected() == Style::Hikiwi;
        self.zoom = self.zoom.clamp(0.5, 2.5);
        self.font = self.font.clamp(0.65, 1.65);
        self.caption_size = self.caption_size.clamp(0.65, 1.65);
        for n in self.lyrics.iter_mut().chain(self.captions.iter_mut()) {
            *n = n.clamp(0., 1.);
        }
        for n in &mut self.offset {
            *n = n.clamp(-1., 1.);
        }
    }
}
fn travel(area: Vec2, size: Vec2) -> Vec2 {
    ((area - size).abs() * 0.5).max(area * 0.25)
}
fn fit(frame: Rect, aspect: f32, p: &Preferences) -> Rect {
    let scale = if p.fill {
        (frame.width() / aspect).max(frame.height())
    } else {
        (frame.width() / aspect).min(frame.height())
    };
    let size = vec2(aspect, 1.) * scale * p.zoom;
    let travel = travel(frame.size(), size);
    Rect::from_center_size(
        frame.center() + travel * vec2(p.offset[0], p.offset[1]),
        size,
    )
}

impl App {
    fn covers(&mut self, l: &Layout, ui: &mut Ui, id: Id, mode: Mode, age: f32) {
        let Some(k) = self.queue.iter().position(|&x| x == id) else {
            return;
        };
        let minimal = self.db.player.minimal;
        let lyrics = mode == Mode::Lyrics;
        let video = mode == Mode::Video;
        let cx = if lyrics { 454. } else { 800. };
        let cy = if video { 351. } else { 343. };
        let dim = if lyrics {
            312.
        } else if minimal {
            344.
        } else {
            369.
        };
        let old = self
            .gallery
            .past
            .and_then(|i| self.queue.iter().position(|&x| x == i));
        let dir = old.map_or(0., |i| (k as f32 - i as f32).signum());
        let shift = 1. - glass::settle(age);
        let mut cards = vec![];
        for delta in -4i32..=4 {
            let n = k.wrapping_add_signed(delta as isize);
            let Some(&other) = self.queue.get(n) else {
                continue;
            };
            if video && delta == 0 || minimal && delta != 0 || lyrics && delta < 0 {
                continue;
            }
            let rel = delta as f32 + shift * dir;
            let d = rel.abs().min(4.25);
            let side = if lyrics { -1. } else { rel.signum() };
            let a = d.min(1.);
            let step = (d - 1.).max(0.);
            let (first, gap) = if video {
                (394., 88.)
            } else if lyrics {
                (201., 61.)
            } else {
                (274., 127.)
            };
            let x = if minimal {
                cx + shift * dir * 50.
            } else {
                cx + side * (first * a + gap * step)
            };
            let sz = if minimal {
                dim - 18. * shift
            } else {
                dim - a * (if lyrics { 85. } else { 78. }) - step * 26.
            };
            let yaw = if minimal {
                0.
            } else {
                -side
                    * a
                    * if lyrics {
                        1.08
                    } else if video {
                        1.04
                    } else {
                        1.02
                    }
            };
            cards.push((d, n, other, x, sz, yaw));
        }
        cards.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (d, n, other, x, sz, yaw) in cards {
            let mut painter = l.p.clone();
            if minimal || lyrics && other == id {
                painter.set_opacity(0.25 + 0.75 * smooth(age * 2.));
            } else {
                painter.set_opacity((1. - 0.115 * d).clamp(0., 1.));
            }
            let layer = Layout {
                p: painter,
                s: l.s,
                o: l.o,
                tilt: None,
            };
            let bounds = card(
                &layer,
                self.cache.items.get(&other),
                &self.db.tracks[other].title,
                x,
                cy,
                sz,
                yaw,
            );
            if age >= 1.
                && ui
                    .interact(bounds, ui.make_persistent_id(("album", n)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(&self.db.tracks[other].title)
                    .clicked()
            {
                if other == id {
                    self.toggle()
                } else {
                    self.engine.send(Command::Jump(n))
                }
            }
        }
    }
    fn movie(&mut self, ui: &mut Ui, l: &Layout, id: Id) {
        let screen = ui.max_rect();
        let area = if self.db.player.minimal {
            screen
        } else {
            l.area(800., 351., 660., 371.)
        };
        let frame = self.gallery.video.frame.clone();
        let clip = frame.as_ref();
        let thumb = self.art.clone();
        let photo = clip.or(thumb.as_ref());
        let drag = ui
            .interact(
                area,
                ui.make_persistent_id("movie"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::Grab);
        let p = &mut self.db.player;
        if drag.double_clicked() {
            self.gallery.edit = Some(Edit::Video);
        }
        if let Some(tex) = photo {
            let aspect = tex.aspect_ratio();
            let dest = fit(area, aspect, p);
            if drag.dragged() {
                let v = drag.drag_delta();
                let travel = travel(area.size(), dest.size());
                for i in 0..2 {
                    if travel[i] > 1. {
                        p.offset[i] = (p.offset[i] + v[i] / travel[i]).clamp(-1., 1.);
                    }
                }
                self.changed();
            }
            let mut layer = ui.new_child(UiBuilder::new().max_rect(area));
            layer.set_clip_rect(area.intersect(ui.clip_rect()));
            Image::new(tex).paint_at(&layer, dest);
            if clip.is_none() {
                layer
                    .painter()
                    .rect_filled(area, 0, Color32::from_black_alpha(88));
            }
            if self.db.player.minimal {
                let mut m = Mesh::default();
                for (v, alpha) in [(0., 145), (0.20, 14), (0.57, 12), (1., 211)] {
                    for px in [area.left(), area.right()] {
                        m.colored_vertex(
                            pos2(px, area.top() + area.height() * v),
                            Color32::from_black_alpha(alpha),
                        );
                    }
                }
                for i in [0, 2, 4] {
                    m.add_triangle(i, i + 1, i + 2);
                    m.add_triangle(i + 1, i + 2, i + 3);
                }
                layer.painter().add(m);
            }
        }
        if clip.is_none() {
            if self.gallery.video.error.is_none()
                && (self.db.remote.contains_key(&id)
                    || self.cache.items.get(&id).is_some_and(|a| a.clip.is_some()))
            {
                motion::skeleton(
                    ui,
                    l.area(
                        800.,
                        if self.db.player.minimal { 605. } else { 528. },
                        206.,
                        6.,
                    ),
                    3,
                );
            }
            if self.gallery.video.error.is_some() && self.now.playing {
                let t = ui.input(|i| i.time) as f32;
                for k in 0..35 {
                    let f = (k as f32 - 17.) / 17.;
                    let level = if self.db.reduce_motion {
                        0.35
                    } else {
                        ((t * 4. + f * 9.).sin() * 0.24 + (t * 3.1 - f * 14.).cos() * 0.2 + 0.51)
                            * (1. - f.abs() * 0.7)
                    };
                    let bar = l.area(800. + f * 178., 421., 6., 8. + level * 99.);
                    l.round(bar, 3., Color32::from_white_alpha(160));
                }
            }
            let msg = self.gallery.video.error.as_deref().unwrap_or_else(|| {
                if self.cache.items.get(&id).is_some_and(|a| a.clip.is_some()) {
                    "Cargando video…"
                } else {
                    if self.db.remote.contains_key(&id) {
                        "Buscando videoclip…"
                    } else {
                        "Sin videoclip asociado"
                    }
                }
            });
            let y = if self.db.player.minimal { 572. } else { 495. };
            let badge = l.area(
                800.,
                y,
                (msg.chars().count() as f32 * 9.5 + 46.).clamp(240., 585.),
                39.,
            );
            l.round(badge, 18., Color32::from_black_alpha(135));
            l.text(800., y, msg, 17., WHITE);
            if self.gallery.video.error.is_some()
                || !self.db.remote.contains_key(&id)
                    && self
                        .db
                        .extras
                        .get(&id)
                        .is_none_or(|v| v.video_id.is_none() && v.clip.is_none())
            {
                let find = l.area(800., y - 54., 234., 42.);
                l.round(find, 20., Color32::from_black_alpha(210));
                l.text(800., y - 54., "Elegir videoclip", 19., WHITE);
                if l.hit(ui, "find-clip", find).clicked() {
                    let t = &self.db.tracks[id];
                    self.gallery.url.clear();
                    self.gallery.choices.clear();
                    self.gallery.clips = Some(catalog::clip_choices(
                        t.title.clone(),
                        t.artist.clone(),
                        ui.ctx().clone(),
                    ));
                    self.gallery.edit = Some(Edit::Link);
                }
            }
        }
    }
    fn lyric_block(&mut self, ui: &mut Ui, l: &Layout, id: Id, video: bool) {
        let p = &self.db.player;
        let zoom = if video { p.caption_size } else { p.font };
        let anchor = if video { p.captions } else { p.lyrics };
        let screen = ui.max_rect();
        let w = (if video { 660. } else { 710. } * l.s * zoom.sqrt()).min(screen.width() - 32.);
        let h = (if video { 268. } else { 476. } * l.s * zoom.sqrt()).min(screen.height() - 100.);
        let top = screen.top() + 63. * l.s;
        let limit = Rect::from_min_max(
            pos2(screen.left() + w * 0.5, top + h * 0.5),
            pos2(screen.right() - w * 0.5, screen.bottom() - h * 0.5),
        );
        let center = limit.clamp(screen.min + screen.size() * vec2(anchor[0], anchor[1]));
        let area = Rect::from_center_size(center, vec2(w, h));
        let enabled = video || self.gallery.moving;
        let res = ui
            .interact(
                area,
                ui.make_persistent_id("text-block"),
                if enabled {
                    Sense::click_and_drag()
                } else {
                    Sense::click()
                },
            )
            .on_hover_cursor(if enabled {
                CursorIcon::Grab
            } else {
                CursorIcon::PointingHand
            });
        if res.double_clicked() {
            self.gallery.pending_seek = None;
            if video {
                self.gallery.edit = Some(Edit::Text)
            } else {
                self.gallery.moving = !self.gallery.moving;
            }
        }
        if enabled && res.dragged() {
            let at = (limit.clamp(center + res.drag_delta()) - screen.min) / screen.size();
            if video {
                self.db.player.captions = [at.x, at.y]
            } else {
                self.db.player.lyrics = [at.x, at.y]
            }
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            self.changed();
        }
        let pen = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        if !video && self.gallery.moving {
            let tip = area.center_top() - vec2(0., 17.);
            ui.painter().rect_filled(
                Rect::from_center_size(tip, vec2(274., 27.)),
                14,
                Color32::from_black_alpha(142),
            );
            ui.painter().text(
                tip,
                Align2::CENTER_CENTER,
                "Arrastra la letra  ·  Doble clic para fijar",
                FontId::proportional(14.),
                WHITE,
            );
        }
        if (!video && self.gallery.moving) || (video && (res.hovered() || res.dragged())) {
            pen.rect_stroke(
                area,
                12,
                Stroke::new(1_f32, glass::white(92)),
                StrokeKind::Inside,
            );
        }
        let Some(words) = self
            .cache
            .items
            .get(&id)
            .map(|a| &a.words)
            .filter(|w| !w.lines.is_empty())
        else {
            if !video {
                if self.gallery.search.querying() {
                    for (n, scale) in [0.5, 0.8, 0.65, 0.45].iter().enumerate() {
                        motion::skeleton(
                            ui,
                            Rect::from_center_size(
                                center + vec2(0., (n as f32 - 1.5) * 44. * l.s),
                                vec2(area.width() * scale, 16. * l.s),
                            ),
                            8,
                        );
                    }
                    return;
                }
                l.text_at(center, "Letra no disponible", 27., glass::white(176));
            }
            return;
        };
        let lines = &words.lines;
        let sync = self
            .db
            .extras
            .get(&id)
            .map_or(0., |x| x.sync_ms as f32 / 1000.);
        let t = self.now.pos + sync;
        if !words.timed && res.hovered() {
            let wheel = ui.input(|i| i.raw_scroll_delta.y.clamp(-1., 1.).round() as isize);
            self.gallery.scroll = self
                .gallery
                .scroll
                .saturating_add_signed(-wheel)
                .min(lines.len() - 1);
        }
        let index = if words.timed {
            lines.partition_point(|line| line.at <= t).saturating_sub(1)
        } else {
            self.gallery.scroll.min(lines.len() - 1)
        };
        if let Some((until, position)) = self.gallery.pending_seek {
            if ui.input(|i| i.time) >= until {
                self.gallery.pending_seek = None;
                self.engine.send(Command::Seek(position));
            }
        }
        let slide = if words.timed && !self.db.reduce_motion && !video && index > 0 {
            1. - smooth((t - lines[index].at) / 0.52)
        } else {
            0.
        };
        let size = (if video { 49. } else { 34. }) * l.s * zoom;
        let face = FontFamily::Name("strong".into());
        let left = !video;
        let make = |row: &media::Line, alpha: u8| {
            let line = &row.words;
            let mut job = epaint::text::LayoutJob::simple(
                line.to_owned(),
                FontId::new(size, face.clone()),
                glass::white(alpha),
                w - 26.,
            );
            if alpha == 255 && !row.beats.is_empty() {
                let count = row.beats.partition_point(|b| b.0 <= t);
                job.text.clear();
                job.sections.clear();
                for (i, &(_, from)) in row.beats.iter().enumerate() {
                    let to = row.beats.get(i + 1).map_or(line.len(), |b| b.1);
                    let color = match (i + 1).cmp(&count) {
                        std::cmp::Ordering::Less => WHITE,
                        std::cmp::Ordering::Equal => Color32::from_rgb(128, 255, 234),
                        std::cmp::Ordering::Greater => glass::white(133),
                    };
                    job.append(
                        &line[from..to],
                        0.,
                        epaint::text::TextFormat::simple(FontId::new(size, face.clone()), color),
                    );
                }
            }
            job.halign = if left { Align::LEFT } else { Align::Center };
            job.wrap.max_rows = if video { 3 } else { 2 };
            job.wrap.break_anywhere = false;
            pen.layout_job(job)
        };
        let mut rows = vec![];
        let start = index.saturating_sub(if video { 0 } else { 4 });
        let end = (index + if video { 1 } else { 5 }).min(lines.len());
        for (i, line) in lines.iter().enumerate().take(end).skip(start) {
            let opacity = if i == index {
                if t >= line.at || !words.timed {
                    255
                } else {
                    103
                }
            } else {
                (97. - (i.abs_diff(index) as f32 - 1.) * 39.).max(28.) as u8
            };
            let g = make(line, opacity);
            let height = g.size().y + size * 0.79;
            rows.push((i, g, height));
        }
        let mut y = center.y
            - rows[..index - start].iter().map(|x| x.2).sum::<f32>()
            - rows[index - start].1.size().y * 0.5;
        if slide > 0. {
            if self.now.playing {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            y += slide * (rows[index - start - 1].2 + rows[index - start].2) * 0.5;
        }
        for (i, g, height) in rows {
            let origin = pos2(if left { area.left() + 12. } else { center.x }, y);
            if video {
                let shadow = pen.layout(
                    lines[i].words.clone(),
                    FontId::new(size, face.clone()),
                    Color32::from_black_alpha(112),
                    w - 26.,
                );
                if shadow.size().x <= w && shadow.size().y <= g.size().y + 1. {
                    pen.galley(
                        pos2(
                            if left {
                                origin.x
                            } else {
                                origin.x - shadow.size().x / 2.
                            },
                            y + 1.5,
                        ),
                        shadow,
                        Color32::BLACK,
                    );
                }
            }
            pen.galley(origin, g, WHITE);
            if res.clicked()
                && !res.double_clicked()
                && !self.gallery.moving
                && !res.triple_clicked()
                && words.timed
                && res
                    .interact_pointer_pos()
                    .is_some_and(|pt| pt.y >= y && pt.y < y + height)
                && i != index
            {
                // Delay a single-click seek so double-click editing cannot skip the song.
                self.gallery.pending_seek =
                    Some((ui.input(|i| i.time) + 0.35, (lines[i].at - sync).max(0.)));
                ui.ctx().request_repaint_after(Duration::from_millis(355));
            }
            y += height;
        }
    }
    fn strip(&mut self, ui: &mut Ui, l: &Layout, id: Id, mode: Mode) {
        let minimal = self.db.player.minimal;
        let video = mode == Mode::Video;
        let x = if mode == Mode::Lyrics { 454. } else { 800. };
        let bottom = if minimal && video {
            795.
        } else if minimal {
            718.
        } else {
            812.
        };
        let title_y = if minimal && video {
            690.
        } else if minimal {
            615.
        } else {
            620.
        };
        let artist_y = title_y + 39.;
        let track = &self.db.tracks[id];
        let total = if self.now.duration > 0. {
            self.now.duration
        } else {
            track.seconds as f32
        };
        let artist = track.artist.clone();
        let name = track.title.clone();
        let label = l.label(
            x,
            title_y,
            &name,
            29.,
            "strong",
            WHITE,
            if mode == Mode::Lyrics { 540. } else { 840. },
            false,
        );
        if l.hit(ui, "nombre", label).on_hover_text(name).clicked() {
            self.show_queue();
        }
        let p = label.right_center() + vec2(30. * l.s, 0.);
        let like = l.hit(
            ui,
            "Favoritas",
            Rect::from_center_size(p, Vec2::splat(38. * l.s)),
        );
        if self.db.likes.contains(&id) {
            view::glyph(
                ui,
                p,
                ic::HEART,
                23. * l.s,
                Color32::from_rgb(255, 114, 156),
            )
        } else {
            l.text_at(
                p,
                ic::HEART,
                23.,
                if like.hovered() {
                    WHITE
                } else {
                    glass::white(201)
                },
            );
        }
        if like.on_hover_text("Favoritas").clicked() {
            self.like(id);
        }
        let artist_box = l.label(
            x,
            artist_y,
            &artist,
            20.,
            "heading",
            glass::white(180),
            if mode == Mode::Lyrics { 500. } else { 760. },
            false,
        );
        if l.hit(ui, "artista", artist_box.expand(4.))
            .on_hover_text("Ver artista")
            .clicked()
        {
            self.open_artist(id);
            self.gallery.open = false;
        }
        let muted = glass::white(194);
        if l.icon(
            ui,
            x - 132.,
            bottom,
            ic::SHUFFLE,
            "Mezclar las siguientes",
            muted,
        ) {
            self.mix_queue()
        }
        if l.icon(ui, x - 69., bottom, ic::SKIP_BACK, "Anterior", WHITE) {
            self.engine.send(Command::Prev)
        }
        let play = l.hit(ui, "Reproducir", l.area(x, bottom, 62., 62.));
        let radius = if play.is_pointer_button_down_on() {
            25.
        } else if play.hovered() {
            30.
        } else {
            28.
        };
        ui.painter()
            .circle_filled(l.at(x, bottom), radius * l.s, WHITE);
        view::glyph(
            ui,
            l.at(x + if self.now.playing { 0. } else { 1.5 }, bottom),
            if self.now.loading {
                ic::X
            } else if self.now.playing {
                ic::PAUSE
            } else {
                ic::PLAY
            },
            30. * l.s,
            DARK,
        );
        if play.clicked() {
            self.toggle()
        }
        if l.icon(ui, x + 69., bottom, ic::SKIP_FORWARD, "Siguiente", WHITE) {
            self.engine.send(Command::Next)
        }
        if l.icon(
            ui,
            x + 132.,
            bottom,
            if self.repeat == Repeat::One {
                ic::REPEAT_ONCE
            } else {
                ic::REPEAT
            },
            "Repetir",
            if self.repeat == Repeat::Off {
                muted
            } else {
                WHITE
            },
        ) {
            self.repeat = self.repeat.next();
            self.engine.send(Command::Repeat(self.repeat));
        }
        if self.repeat != Repeat::Off {
            ui.painter()
                .circle_filled(l.at(x + 132., bottom + 21.), 2. * l.s, WHITE);
        }
        let y = if minimal { bottom + 51. } else { bottom - 72. };
        let w = if minimal && video {
            270.
        } else if minimal {
            484.
        } else {
            590.
        };
        let bar = l.area(x, y, w, 32.);
        let res = ui
            .interact(bar, ui.make_persistent_id("seek"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::PointingHand);
        let value = if res.dragged() || res.clicked() || res.drag_stopped() {
            res.interact_pointer_pos()
                .map(|p| ((p.x - bar.left()) / bar.width()).clamp(0., 1.))
                .unwrap_or_default()
        } else {
            (self.now.pos / total.max(1.)).min(1.)
        };
        l.round(l.area(x, y, w, 4.), 2., glass::white(54));
        if value > 0. {
            l.round(
                l.area(x - w * (1. - value) / 2., y, w * value, 4.),
                2.,
                WHITE,
            );
        }
        if res.hovered() || res.dragged() {
            ui.painter()
                .circle_filled(l.at(x + w * (value - 0.5), y), 6. * l.s, WHITE);
        }
        if total > 0. && (res.clicked() || res.drag_stopped()) {
            self.engine.send(Command::Seek(value * total))
        }
        let clock = |v: f32| format!("{}:{:02}", v as u64 / 60, v as u64 % 60);
        l.text(x - w / 2. - 44., y, &clock(value * total), 16., muted);
        l.text(x + w / 2. + 44., y, &clock(total), 16., muted);
        if let Some(err) = &self.now.error {
            let ey = if video && minimal { 619. } else { 862. };
            l.label(800., ey, err, 18., "heading", WHITE, 1280., false);
        }
    }
    fn tools(&mut self, ui: &mut Ui, l: &Layout, id: Id) {
        let screen = ui.max_rect();
        let y = screen.top() + 41. * l.s;
        let x = screen.center().x;
        let mode = self.db.mode;
        let soft = glass::white(204);
        let s = l.s.clamp(0.78, 1.12);
        let y = y.max(26.);
        let tabs = [
            (Mode::Normal, ic::VINYL_RECORD, "Portada"),
            (Mode::Video, ic::VIDEO_CAMERA, "Video"),
            (Mode::Lyrics, ic::LIST_DASHES, "Portada y letras"),
        ];
        let index = tabs.iter().position(|t| t.0 == mode).unwrap_or(0) as f32;
        let bob = glass::spring(
            ui.ctx(),
            egui::Id::new("glass-tab"),
            index,
            self.db.reduce_motion,
        );
        let active = Rect::from_center_size(
            pos2(x + (bob - 1.) * 51. * s, y),
            vec2((48. + (bob - index).abs() * 9.) * s, 36. * s),
        );
        let modes = Rect::from_center_size(pos2(x, y), vec2(160., 44.) * s);
        ui.painter()
            .rect_filled(modes, 22, Color32::from_black_alpha(100));
        view::prefs::rim(ui, modes, 22, glass::white(38));
        ui.painter().rect_filled(active, 19, glass::white(48));
        ui.painter().rect_stroke(
            active,
            19,
            Stroke::new(1_f32, glass::white(31)),
            StrokeKind::Inside,
        );
        for (n, (tab, icon, tip)) in tabs.iter().enumerate() {
            let p = pos2(x + (n as f32 - 1.) * 51. * s, y);
            let res = l.hit(ui, tip, Rect::from_center_size(p, vec2(47., 38.) * s));
            ui.painter().text(
                p,
                Align2::CENTER_CENTER,
                *icon,
                FontId::proportional(21. * s),
                if mode == *tab || res.hovered() {
                    WHITE
                } else {
                    glass::white(158)
                },
            );
            if res.on_hover_text(*tip).clicked() {
                if mode != *tab {
                    self.db.player.subtitles = false;
                }
                self.db.mode = *tab;
                self.gallery.moving = false;
                self.gallery.pending_seek = None;
                self.changed();
                ui.ctx().request_repaint();
            }
        }
        for px in [39. * s, screen.right() - 39. * s] {
            ui.painter()
                .circle_filled(pos2(px, y), 19. * s, Color32::from_black_alpha(92));
            ui.painter()
                .circle_stroke(pos2(px, y), 19. * s, Stroke::new(1., glass::white(36)));
        }
        let mut icon = |px: f32, key: &str, sign: &str, on: bool| {
            let p = pos2(px, y);
            let res = l.hit(ui, key, Rect::from_center_size(p, Vec2::splat(39. * s)));
            if on {
                view::glyph(ui, p, sign, 22. * s, WHITE)
            } else {
                ui.painter().text(
                    p,
                    Align2::CENTER_CENTER,
                    sign,
                    FontId::proportional(22. * s),
                    if res.hovered() { WHITE } else { soft },
                );
            }
            res.on_hover_text(key).clicked()
        };
        let right = screen.right() - 39. * s;
        if icon(39. * s, "Volver · Esc", ic::CARET_DOWN, false) {
            self.gallery.open = false
        }
        #[derive(Clone, Copy)]
        enum Tool {
            Desk,
            Link,
            Retry,
            Mini,
            Download,
            Queue,
            List,
            Settings,
            Captions,
            Video,
            Text,
        }
        let mut actions = vec![
            (ic::LIST_PLUS, "Añadir a playlist", Tool::List),
            (ic::QUEUE, "Cola de reproducción", Tool::Queue),
            (ic::PICTURE_IN_PICTURE, "Minirreproductor", Tool::Mini),
        ];
        if self.db.player.selected() == Style::Desktop && mode != Mode::Normal {
            actions.push((ic::HOUSE, "Volver a Escritorio", Tool::Desk));
        }
        if mode == Mode::Video {
            actions.push((ic::LINK, "Buscar o asociar videoclip", Tool::Link));
            actions.push((ic::ARROW_CLOCKWISE, "Reintentar video", Tool::Retry));
            actions.push((ic::FADERS_HORIZONTAL, "Ajustar video", Tool::Video));
            actions.push((
                ic::SUBTITLES,
                if self.db.player.subtitles {
                    "Ocultar letra"
                } else {
                    "Mostrar letra"
                },
                Tool::Captions,
            ));
        }
        if mode == Mode::Lyrics || mode == Mode::Video && self.db.player.subtitles {
            actions.push((ic::TEXT_T, "Ajustar letra", Tool::Text));
        }
        if self.db.remote.contains_key(&id) {
            actions.push((ic::DOWNLOAD_SIMPLE, "Descargar / gestionar", Tool::Download));
        }
        actions.push((ic::GEAR_SIX, "Ajustes", Tool::Settings));
        match view::flyout(ui, pos2(right, y), 39. * s, &actions, false) {
            Some(Tool::Desk) => self.custom_mode(Mode::Normal),
            Some(Tool::Link) => self.pick_clip(id, ui.ctx()),
            Some(Tool::Retry) => self.gallery.video = Default::default(),
            Some(Tool::Mini) => self.desk.mini = true,
            Some(Tool::Download) => {
                self.offline.notice = None;
                self.request_download(id)
            }
            Some(Tool::Queue) => self.show_queue(),
            Some(Tool::List) => self.adding = Some(id),
            Some(Tool::Settings) => self.scene.settings = true,
            Some(Tool::Captions) => {
                self.db.player.subtitles = !self.db.player.subtitles;
                self.changed()
            }
            Some(Tool::Video) => self.gallery.edit = Some(Edit::Video),
            Some(Tool::Text) => self.gallery.edit = Some(Edit::Text),
            None => {}
        }
    }
    fn pick_clip(&mut self, id: Id, ctx: &Context) {
        let t = &self.db.tracks[id];
        self.gallery.choices.clear();
        self.gallery.clips = Some(catalog::clip_choices(
            t.title.clone(),
            t.artist.clone(),
            ctx.clone(),
        ));
        self.gallery.url = self
            .db
            .extras
            .get(&id)
            .and_then(|x| x.video_id.as_ref())
            .map(|k| format!("https://youtu.be/{k}"))
            .unwrap_or_default();
        self.gallery.edit = Some(Edit::Link)
    }

    fn editor(&mut self, ctx: &Context) {
        let Some(edit) = self.gallery.edit else {
            return;
        };
        let mut done = false;
        let mut changed = false;
        if edit == Edit::Link {
            let Some(id) = self.now.id else { return };
            let r = Modal::new("video-source".into())
                .area(
                    Modal::default_area("video-source".into())
                        .anchor(Align2::RIGHT_TOP, vec2(-18., 62.)),
                )
                .backdrop_color(Color32::TRANSPARENT)
                .frame(
                    Frame::window(&ctx.style())
                        .inner_margin(18)
                        .corner_radius(20)
                        .fill(Color32::from_rgba_unmultiplied(26, 25, 35, 245)),
                )
                .show(ctx, |ui| {
                    ui.set_width(362.);
                    view::prefs::style(ui);
                    ui.spacing_mut().button_padding = vec2(10., 8.);
                    ui.spacing_mut().item_spacing.y = 9.;
                    ui.heading("Elegir videoclip");
                    ui.strong(&self.db.tracks[id].title);
                    if let Some(rows) = self.gallery.clips.as_ref().and_then(|r| r.try_recv().ok())
                    {
                        self.gallery.choices = rows;
                        self.gallery.clips = None;
                    }
                    if self.gallery.clips.is_some() {
                        ui.label("Buscando en YouTube Music…");
                    } else if self.gallery.choices.is_empty() {
                        ui.weak("Sin resultados. Prueba un enlace o un archivo de tu PC.");
                    }
                    ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() - 315.).clamp(88., 250.))
                        .show(ui, |ui| {
                            for item in &self.gallery.choices {
                                let text = format!("{}  ·  {}", item.name, item.artist);
                                if ui
                                    .add_sized(
                                        [354., 44.],
                                        Button::new(RichText::new(text).size(14.))
                                            .truncate()
                                            .corner_radius(9),
                                    )
                                    .clicked()
                                {
                                    self.db.extras.entry(id).or_default().video_id =
                                        Some(item.id.clone());
                                    self.gallery.video = Default::default();
                                    done = true;
                                }
                            }
                        });
                    ui.separator();
                    ui.add(
                        TextEdit::singleline(&mut self.gallery.url)
                            .desired_width(350.)
                            .hint_text("Enlace de YouTube"),
                    );
                    let found = video::youtube_link(&self.gallery.url);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled_ui(found.is_some(), |ui| {
                                view::prefs::action(ui, ic::CHECK, "Usar video", true)
                            })
                            .inner
                        {
                            self.db.extras.entry(id).or_default().video_id = found;
                            self.changed();
                            done = true
                        }
                        if ui
                            .add_enabled_ui(self.gallery.pick.is_none(), |ui| {
                                view::prefs::action(ui, ic::MONITOR_PLAY, "MP4 de mi PC", false)
                            })
                            .inner
                        {
                            let (tx, rx) = mpsc::channel();
                            let wake = ctx.clone();
                            self.gallery.pick = Some((id, rx));
                            thread::spawn(move || {
                                let _ = tx.send(view::playlists::choose_media(true));
                                wake.request_repaint();
                            });
                        }
                        if view::prefs::action(
                            ui,
                            ic::MAGNIFYING_GLASS,
                            "Búsqueda automática",
                            false,
                        ) {
                            let extra = self.db.extras.entry(id).or_default();
                            extra.video_id = None;
                            extra.clip = None;
                            self.cache.items.remove(&id);
                            self.cache.plan(&self.db, &self.gallery.neighbors);
                            self.gallery.video = Default::default();
                            self.changed();
                            done = true
                        }
                        if view::prefs::action(ui, ic::X, "Cancelar", false) {
                            done = true
                        }
                    });
                });
            if let Some((key, rx)) = &self.gallery.pick {
                if let Ok(p) = rx.try_recv() {
                    if let Some(path) = p.filter(|f| {
                        *key == id
                            && f.extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
                    }) {
                        let extra = self.db.extras.entry(id).or_default();
                        extra.clip = Some(path);
                        extra.video_id = None;
                        self.cache.items.remove(&id);
                        self.cache.plan(&self.db, &self.gallery.neighbors);
                        done = true;
                    }
                    self.gallery.pick = None;
                }
            }
            if done || r.should_close() {
                self.gallery.pick = None;
                self.gallery.edit = None;
                if done {
                    self.changed();
                }
            }
            return;
        }
        let p = &mut self.db.player;
        let compact = ctx.screen_rect().height() < 665. || ctx.screen_rect().width() < 975.;
        let width = if compact { 286. } else { 342. };
        let result = Modal::new("size".into())
            .area(Modal::default_area("size".into()).anchor(Align2::RIGHT_TOP, vec2(-18., 62.)))
            .backdrop_color(Color32::TRANSPARENT)
            .frame(view::prefs::surface(ctx))
            .show(ctx, |ui| {
                ui.set_width(width);
                view::prefs::style(ui);
                ui.spacing_mut().item_spacing.y = if compact { 6. } else { 12. };
                ui.spacing_mut().slider_width = width - 10.;
                if edit == Edit::Video {
                    changed |= view::prefs::editor(
                        ui,
                        p,
                        self.gallery.video.frame.as_ref(),
                        self.db.reduce_motion,
                    );
                } else {
                    ui.heading("Tamaño de la letra");
                    let size = if self.db.mode == Mode::Video {
                        &mut p.caption_size
                    } else {
                        &mut p.font
                    };
                    ui.label(format!("{:.0} %", *size * 100.));
                    changed |= ui
                        .add(Slider::new(size, 0.65..=1.65).show_value(false))
                        .changed();
                }
                if edit == Edit::Text {
                    if let Some(id) = self.now.id {
                        let ms = &mut self.db.extras.entry(id).or_default().sync_ms;
                        ui.label(format!("Sincronización   {:+.2} s", *ms as f32 / 1000.));
                        changed |= ui
                            .add(Slider::new(ms, -5000..=5000).step_by(50.).show_value(false))
                            .changed();
                    }
                }
                let row = ui
                    .allocate_exact_size(
                        vec2(width, if compact { 35. } else { 42. }),
                        Sense::hover(),
                    )
                    .0;
                if view::prefs::key(
                    ui,
                    row.with_max_x(row.center().x - 4.),
                    ic::ARROW_COUNTER_CLOCKWISE,
                    "Restablecer",
                    false,
                ) {
                    let defaults = Preferences::default();
                    if edit == Edit::Text {
                        if let Some(id) = self.now.id {
                            self.db.extras.entry(id).or_default().sync_ms = 0;
                        }
                    }
                    if edit == Edit::Video {
                        p.quality = 0;
                        p.subtitles = defaults.subtitles;
                        p.zoom = 1.;
                        p.fill = false;
                        p.offset = [0.; 2]
                    } else if self.db.mode == Mode::Video {
                        p.caption_size = 1.;
                        p.captions = defaults.captions
                    } else {
                        p.font = 1.;
                        p.lyrics = defaults.lyrics
                    }
                    changed = true;
                }
                done = view::prefs::key(
                    ui,
                    row.with_min_x(row.center().x + 4.),
                    ic::CHECK,
                    "Listo",
                    true,
                );
            });
        if done || result.should_close() {
            self.gallery.edit = None;
        }
        if changed {
            self.changed();
            ctx.request_repaint();
        }
    }
    pub fn player(&mut self, ctx: &Context) {
        let Some(id) = self.now.id else { return };
        let mode = self.db.mode;
        let style = self.db.player.selected();
        let desktop = style == Style::Desktop && mode == Mode::Normal;
        let crystal = style == Style::Crystal;
        if crystal && mode == Mode::Video && self.gallery.custom.last_mode != Mode::Video {
            self.gallery.custom.up_next = true;
        }
        self.gallery.custom.last_mode = mode;
        let words = if crystal {
            !self.gallery.custom.up_next
        } else {
            mode == Mode::Lyrics || mode == Mode::Video && self.db.player.subtitles
        };
        if words {
            self.gallery.search.update(
                ctx,
                id,
                self.db.remote.get(&id),
                self.now.duration,
                self.cache.items.get_mut(&id),
            );
        }
        let clip = if mode == Mode::Video
            || desktop
                && !self.db.player.still
                && !self.db.reduce_motion
                && self.gallery.custom.tab == 0
        {
            let t = &self.db.tracks[id];
            let remote = self.db.remote.get(&id);
            let chosen = self.db.extras.get(&id).and_then(|x| x.video_id.clone());
            let local = self
                .db
                .extras
                .get(&id)
                .and_then(|v| v.clip.clone())
                .or_else(|| self.cache.items.get(&id).and_then(|a| a.clip.clone()))
                .map(video::Source::File);
            if chosen.is_none() && local.is_some() {
                local
            } else if remote.is_some() || chosen.is_some() {
                Some(video::Source::Catalog(
                    remote.map(|s| s.id.clone()).unwrap_or_default(),
                    t.title.clone(),
                    t.artist.clone(),
                    remote.map(|s| s.channel.clone()).unwrap_or_default(),
                    chosen,
                    self.db.player.quality,
                ))
            } else {
                None
            }
        } else {
            None
        };
        self.gallery.video.update(ctx, clip.as_ref(), self.now.pos);
        let palette = self
            .cache
            .items
            .get(&id)
            .filter(|a| a.texture.is_some())
            .map(|a| a.palette)
            .or_else(|| {
                self.db
                    .remote
                    .get(&id)
                    .and_then(|s| self.online.colors.get(&s.id).copied())
            })
            .unwrap_or(glass::DEFAULT);
        let age = if self.db.reduce_motion || self.gallery.past.is_none() {
            1.
        } else {
            ((ctx.input(|i| i.time) - self.gallery.since) / 0.43).clamp(0., 1.) as f32
        };
        if age < 1. {
            ctx.request_repaint();
        }
        if self.now.playing {
            ctx.request_repaint_after(Duration::from_millis(
                if clip.is_some() && self.gallery.video.error.is_none() {
                    33
                } else if words && !self.db.reduce_motion {
                    35
                } else {
                    500
                },
            ));
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let s = (screen.width() / 1600.).min(screen.height() / 900.);
                let l = Layout {
                    p: ui.painter().clone(),
                    s,
                    o: screen.center() - vec2(800., 450.) * s,
                    tilt: None,
                };
                if desktop || crystal {
                    self.custom_player(ui, id, style, palette, age);
                    return;
                }
                self.scene.paint(
                    ui,
                    palette,
                    self.now.playing && !self.db.player.still,
                    self.db.reduce_motion,
                );
                if mode != Mode::Video || !self.db.player.minimal {
                    self.covers(&l, ui, id, mode, age)
                }
                if mode == Mode::Video {
                    self.movie(ui, &l, id);
                }
                if mode == Mode::Lyrics
                    || (mode == Mode::Video
                        && self.db.player.subtitles
                        && self
                            .cache
                            .items
                            .get(&id)
                            .is_some_and(|a| !a.words.lines.is_empty()))
                {
                    self.lyric_block(ui, &l, id, mode == Mode::Video)
                }
                self.strip(ui, &l, id, mode);
                self.tools(ui, &l, id);
            });
        self.editor(ctx);
        self.dialog(ctx);
        self.options(ctx);
        if desktop && self.gallery.custom.tab == 2 && !self.scene.settings {
            self.engine
                .eq
                .meters
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn video_geometry_and_reset() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1200., 600.));
        let mut p = Preferences::default();
        assert_eq!(fit(area, 1., &p).size(), vec2(600., 600.));
        p.fill = true;
        assert_eq!(fit(area, 1., &p).size(), vec2(1200., 1200.));
        p.zoom = 7.;
        p.offset = [-8., 6.];
        p.sanitize();
        assert_eq!(p.zoom, 2.5);
        assert_eq!(p.offset, [-1., 1.]);
        assert!(fit(area, 1., &p).contains_rect(area));
    }
}

#[test]
fn video_editor_controls_and_small_screen() {
    for (w, h) in [(850., 545.), (1366., 820.)] {
        let ctx = Context::default();
        let mut a = App::new(&ctx, None, vec![]);
        a.gallery.edit = Some(Edit::Video);
        let frame = |app: &mut App, p: Pos2, down: Option<bool>| {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                ..Default::default()
            };
            input.events.push(Event::PointerMoved(p));
            if let Some(pressed) = down {
                input.events.push(Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |c| app.editor(c));
        };
        for _ in 0..4 {
            frame(&mut a, Pos2::ZERO, None);
        }
        let click = |app: &mut App, index: usize| {
            let p = ctx.data(|d| d.get_temp::<[Pos2; 5]>("test-editor".into()).unwrap()[index]);
            assert!(p.x > w * 0.5 && p.y < h);
            for down in [None, Some(true), Some(false)] {
                frame(app, p, down);
            }
        };
        click(&mut a, 0);
        assert_eq!(a.db.player.quality, 1080);
        click(&mut a, 1);
        assert!(a.db.player.fill);
        click(&mut a, 2);
        assert!(a.db.player.subtitles);
        click(&mut a, 3);
        assert!(!a.db.player.fill);
        assert!(!a.db.player.subtitles);
        assert_eq!(a.db.player.quality, 0);
        click(&mut a, 4);
        assert!(a.gallery.edit.is_none());
    }
}
