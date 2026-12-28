use super::*;
use egui::epaint::{Mesh, Vertex};
use egui_phosphor::regular as ic;
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Normal,
    Video,
    Lyrics,
}
#[derive(Default)]
pub struct Gallery {
    pub open: bool,
    pub neighbors: Vec<Id>,
    pub video: video::Video,
    pub past: Option<Id>,
    pub since: f64,
    theme: Option<(Color32, TextureHandle)>,
}
impl Gallery {
    pub fn transition(&mut self, queue: &[Id], old: Option<Id>, id: Id, now: f64) {
        self.past = old.filter(|&o| o != id);
        self.since = now;
        self.video = Default::default();
        self.neighbors = vec![id];
        if let Some(k) = queue.iter().position(|&x| x == id) {
            for d in [1, -1, 2, -2, 3, -3] {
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
        self.video = Default::default();
        self.theme = None;
        self.past = None;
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
fn time(sec: f32) -> String {
    let s = sec as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

// A small static light field. The edge of the lens bends the color of the cover
// into the controls. Rebuilt only when the accent changes, never per video frame.
fn surface(accent: Color32) -> ColorImage {
    let (w, h) = (960, 600);
    let mut pixels = Vec::with_capacity(w * h);
    let base = Color32::from_rgb(253, 250, 247);
    for j in 0..h {
        let y = j as f32 / 0.6;
        for i in 0..w {
            let x = i as f32 / 0.6;
            let glow = (1. - ((x - 535.) / 740.).powi(2) - ((y - 478.) / 640.).powi(2)).max(0.);
            let mut c = tint(base, accent, 0.115 * glow * glow);
            if y > 620. {
                let amount = ((y - 620.) / 380.).powi(2);
                let ray = (x * 0.005 + 1.).sin();
                c = tint(c, accent, amount * (0.119 + 0.063 * ray));
                let dist = (x - x.clamp(170., 1430.)).hypot(y - 886.);
                let shade = (x - x.clamp(170., 1430.)).hypot(y - 902.);
                c = tint(
                    c,
                    Color32::from_rgb(71, 41, 39),
                    0.16 * (1. - ((shade - 34.).max(0.) / 74.)).max(0.).powi(2),
                );
                let z = 64. - dist;
                if z >= 0. {
                    let hue = (0.104 + 0.045 * ray + 0.029 * ((y - 886.) / 64.)).max(0.);
                    c = tint(WHITE, accent, hue);
                    let fold = 880. + 30. * (x * 0.006).sin();
                    if y > fold {
                        c = tint(c, WHITE, 0.33);
                    }
                    let depth = (1. - z / 20.).max(0.);
                    c = tint(c, accent, 0.18 * depth * depth);
                    c = tint(
                        c,
                        DARK,
                        (1. - ((z - 6.) / 6.).abs()).max(0.) * (0.07 + (y - 886.) / 820.),
                    );
                    c = tint(c, WHITE, (1. - z / 4.).max(0.));
                }
            }
            pixels.push(c);
        }
    }
    ColorImage {
        size: [w, h],
        pixels,
    }
}
struct Layout {
    p: Painter,
    s: f32,
    o: Pos2,
}
impl Layout {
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
        job.wrap.break_anywhere = true;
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
            .interact(r, ui.make_persistent_id(("controls", key)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if res.hovered() {
            self.round(r, 28., Color32::from_black_alpha(10));
        }
        res
    }
    fn icon(&self, ui: &mut Ui, x: f32, y: f32, icon: &str, tip: &str, color: Color32) -> bool {
        let r = self.hit(ui, tip, self.area(x, y, 58., 58.));
        if [ic::SKIP_BACK, ic::SKIP_FORWARD].contains(&icon) {
            view::glyph(ui, self.at(x, y), icon, 34. * self.s, color);
        } else {
            self.text(
                x,
                y,
                icon,
                if r.is_pointer_button_down_on() {
                    29.
                } else {
                    35.
                },
                color,
            );
        }
        r.on_hover_text(tip).clicked()
    }
    fn orb(&self, x: f32, y: f32, r: f32, col: Color32) {
        let p = self.at(x, y);
        let rad = r * self.s;
        self.p.circle_filled(
            p + vec2(0., rad * 0.13),
            rad * 1.04,
            col.gamma_multiply(0.15),
        );
        self.p.circle_filled(p, rad, tint(col, DARK, 0.14));
        self.p.circle_filled(p, rad * 0.95, col);
        self.p.circle_stroke(p, rad, Stroke::new(1.1_f32, WHITE));
        for (start, len, alpha) in [(3.88, 1.48, 195), (0.74, 1.65, 110)] {
            self.p.add(Shape::line(
                (0..=20)
                    .map(|i| p + Vec2::angled(start + len * i as f32 / 20.) * rad * 0.89)
                    .collect(),
                Stroke::new(1.5_f32, Color32::from_white_alpha(alpha)),
            ));
        }
    }
    fn scrub(
        &self,
        ui: &mut Ui,
        key: &str,
        x: f32,
        width: f32,
        value: f32,
        col: Color32,
    ) -> Option<f32> {
        let r = self.area(x, 886., width, 56.);
        let res = ui
            .interact(r, ui.make_persistent_id(key), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::PointingHand);
        let moving = res.dragged() || res.clicked() || res.drag_stopped();
        let v = if moving {
            res.interact_pointer_pos()
                .map(|p| ((p.x - r.min.x) / r.width()).clamp(0., 1.))
                .unwrap_or(value)
        } else {
            value
        };
        let start = x - width * 0.5;
        self.round(
            self.area(x, 886., width, 7.),
            4.,
            Color32::from_rgba_premultiplied(65, 65, 65, 87),
        );
        self.round(
            self.area(start + v * width / 2., 886., width * v, 7.),
            4.,
            col,
        );
        self.orb(start + v * width, 886., if moving { 16. } else { 12. }, col);
        (res.clicked() || res.drag_stopped() || (key == "volume" && res.dragged())).then_some(v)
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
    let mut top = vec![];
    let mut bottom = vec![];
    let round = 0.028 * w;
    let cols = 32;
    for i in 0..=cols {
        let t = (1. - (std::f32::consts::PI * i as f32 / cols as f32).cos()) / 2.;
        let u = (t - 0.5) * w;
        let dx = (u.abs() - (half - round)).max(0.);
        let hh = half - round + (round * round - dx * dx).max(0.).sqrt();
        for (row, v) in [-hh, hh].into_iter().enumerate() {
            let point = project(u, v);
            bounds.extend_with(point);
            if row == 0 {
                top.push(point)
            } else {
                bottom.push(point)
            }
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
    let hull: Vec<_> = top.into_iter().chain(bottom.into_iter().rev()).collect();
    for n in [2, 5, 8, 10] {
        let d = n as f32 * l.s;
        let shift = vec2(0., 10. * l.s + d);
        let shadow = hull
            .iter()
            .map(|p| *p + (*p - bounds.center()) * (n as f32 * 0.009) + shift)
            .collect();
        l.p.add(Shape::convex_polygon(
            shadow,
            Color32::from_black_alpha(12),
            Stroke::NONE,
        ));
    }
    l.p.add(Shape::mesh(mesh));
    l.p.add(Shape::closed_line(
        hull,
        Stroke::new(0.9_f32, Color32::from_rgba_premultiplied(76, 76, 76, 76)),
    ));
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
fn pose(mode: Mode, delta: f32) -> (f32, f32, f32, f32) {
    let side = if mode == Mode::Lyrics {
        -1.
    } else {
        delta.signum()
    };
    let d = delta.abs();
    let p = d.min(1.);
    let q = (d - 1.).max(0.);
    let center = if mode == Mode::Lyrics { 522. } else { 800. };
    let offset = match mode {
        Mode::Lyrics => 348. * p + 205. * q,
        Mode::Normal => 405. * p + 257. * q,
        Mode::Video => 568. * p + 232. * q,
    };
    (
        center + side * offset,
        369. - (p * std::f32::consts::PI).sin() * 20.,
        490. - 136. * p - 68. * q,
        -side * (1.035 * p - 0.06 * q),
    )
}
fn age(app: &App, ctx: &Context) -> f32 {
    if app.gallery.past.is_none() || app.db.reduce_motion || app.db.game {
        1.
    } else {
        ((ctx.input(|i| i.time) - app.gallery.since) / 0.72).clamp(0., 1.) as f32
    }
}
impl App {
    fn covers(&mut self, l: &Layout, ui: &mut Ui, id: Id, u: f32) {
        let Some(k) = self.queue.iter().position(|&x| x == id) else {
            return;
        };
        let prev = self
            .gallery
            .past
            .and_then(|old| self.queue.iter().position(|&x| x == old));
        let dir = prev.map_or(0., |n| (k as f32 - n as f32).clamp(-1., 1.));
        let p = glass::settle(u);
        let mode = self.db.mode;
        let mut cards = vec![];
        for d in -3i32..=3 {
            let at = k.wrapping_add_signed(d as isize);
            let Some(&other) = self.queue.get(at) else {
                continue;
            };
            if mode == Mode::Lyrics && d < 0 {
                continue;
            }
            if mode == Mode::Video && d == 0 {
                continue;
            }
            let t = d as f32 + (1. - p) * dir;
            if t.abs() >= 2.96 {
                continue;
            }
            let pos = pose(mode, t);
            cards.push((other, at, pos, t.abs()));
        }
        cards.sort_by(|a, b| b.3.total_cmp(&a.3));
        if mode == Mode::Lyrics && u < 0.67 {
            if let Some(old) = self.gallery.past {
                let r = smooth(u / 0.67);
                let mut shadow = l.p.clone();
                shadow.set_opacity(1. - smooth((u - 0.32) / 0.35));
                let old_l = Layout {
                    p: shadow,
                    s: l.s,
                    o: l.o,
                };
                card(
                    &old_l,
                    self.cache.items.get(&old),
                    &self.db.tracks[old].title,
                    522. + (r * std::f32::consts::PI).sin() * 62. - r * r * 220.,
                    369. + 26. * (r * std::f32::consts::PI).sin(),
                    490. - 200. * r,
                    -0.94 * r,
                );
            }
        }
        for (other, index, (x, y, w, a), _) in cards {
            let name = &self.db.tracks[other].title;
            let r = card(l, self.cache.items.get(&other), name, x, y, w, a);
            if u >= 1.
                && ui
                    .interact(r, ui.make_persistent_id(("album", other)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(name)
                    .clicked()
            {
                if other == id {
                    self.toggle()
                } else {
                    self.engine.send(Command::Jump(index));
                }
            }
        }
    }
    fn strip(&mut self, ui: &mut Ui, l: &Layout, color: Color32, id: Id) {
        let ink = if self.db.classic { DARK } else { WHITE };
        let contrast = if self.db.classic { WHITE } else { DARK };
        let stroke = Stroke::new(
            (1.4 * l.s).max(1.),
            if self.db.classic {
                WHITE
            } else {
                Color32::from_rgba_premultiplied(65, 65, 65, 65)
            },
        );
        l.p.rect_stroke(
            l.area(800., 886., 1388., 128.),
            (64. * l.s) as u8,
            stroke,
            StrokeKind::Inside,
        );
        if l.icon(ui, 178., 886., ic::SHUFFLE, "Mezclar las siguientes", ink) {
            self.mix_queue();
        }
        if l.icon(ui, 255., 886., ic::SKIP_BACK, "Anterior", ink) {
            self.engine.send(Command::Prev)
        }
        let res = l.hit(ui, "pausa", l.area(348., 886., 90., 90.));
        l.orb(
            348.,
            886.,
            if res.is_pointer_button_down_on() {
                39.
            } else {
                44.
            },
            color,
        );
        if self.now.playing {
            for x in [339., 357.] {
                l.round(l.area(x, 886., 9., 32.), 2., contrast);
            }
        } else {
            l.p.add(Shape::convex_polygon(
                vec![l.at(337., 868.), l.at(366., 886.), l.at(337., 904.)],
                contrast,
                Stroke::NONE,
            ));
        }
        if res.clicked() {
            self.toggle()
        }
        if l.icon(ui, 442., 886., ic::SKIP_FORWARD, "Siguiente", ink) {
            self.engine.send(Command::Next)
        }
        if l.icon(
            ui,
            520.,
            886.,
            if self.repeat == Repeat::One {
                ic::REPEAT_ONCE
            } else {
                ic::REPEAT
            },
            "Repetir",
            if self.repeat == Repeat::Off {
                ink
            } else {
                color
            },
        ) {
            self.repeat = self.repeat.next();
            self.engine.send(Command::Repeat(self.repeat));
        }
        for x in [576., 1204.] {
            l.round(
                l.area(x, 886., 1.6, 48.),
                0.,
                if self.db.classic {
                    Color32::from_black_alpha(33)
                } else {
                    Color32::from_rgba_premultiplied(62, 62, 62, 62)
                },
            )
        }
        let total = if self.now.duration > 0. {
            self.now.duration
        } else {
            self.db.tracks[id].seconds as f32
        };
        l.text(637., 886., &time(self.now.pos), 23., ink);
        l.text(1148., 886., &time(total), 23., ink);
        if let Some(v) = l.scrub(
            ui,
            "seek",
            895.,
            395.,
            (self.now.pos / total.max(1.)).min(1.),
            color,
        ) {
            if total > 0. {
                self.engine.send(Command::Seek(v * total))
            }
        }
        if l.icon(
            ui,
            1257.,
            886.,
            if self.muted || self.db.volume() == 0. {
                ic::SPEAKER_X
            } else {
                ic::SPEAKER_HIGH
            },
            "Silenciar",
            ink,
        ) {
            self.muted = !self.muted;
            self.adjust()
        }
        if let Some(v) = l.scrub(
            ui,
            "volume",
            1370.,
            144.,
            if self.muted { 0. } else { self.db.volume() },
            color,
        ) {
            self.db.volumes[self.db.game as usize] = v;
            self.muted = false;
            self.adjust();
        }
    }
    fn attach(&mut self, _id: Id) {
        #[cfg(windows)]
        {
            let video = self.db.mode == Mode::Video;
            let picker = rfd::FileDialog::new();
            let sel = if video {
                picker.add_filter("Videoclip", &["mp4", "m4v", "mov"])
            } else {
                picker.add_filter("Letra", &["lrc", "txt"])
            };
            if let Some(file) = sel.pick_file() {
                let extra = self.db.extras.entry(_id).or_default();
                if video {
                    extra.clip = Some(file)
                } else {
                    extra.lyric = Some(file)
                }
                self.cache.items.remove(&_id);
                self.cache.plan(&self.db, &self.gallery.neighbors);
                self.gallery.video = Default::default();
                self.changed();
            }
        }
    }
    fn words(&mut self, l: &Layout, ui: &mut Ui, id: Id) {
        let Some(art) = self.cache.items.get(&id) else {
            return;
        };
        let ink = if self.db.classic { DARK } else { WHITE };
        let accent = if self.db.classic {
            art.accent
        } else {
            self.db.tone.highlight()
        };
        let lines = &art.words.lines;
        if lines.is_empty() {
            l.label(
                1190.,
                351.,
                "Letra de la canción",
                46.,
                "strong",
                ink,
                642.,
                false,
            );
            l.text(
                1190.,
                417.,
                "Usa un archivo LRC sincronizado o TXT",
                28.,
                if self.db.classic {
                    Color32::from_gray(103)
                } else {
                    Color32::from_gray(198)
                },
            );
            let r = l.area(1190., 506., 330., 76.);
            l.round(r, 38., accent);
            l.text(
                1190.,
                506.,
                "Elegir letra",
                29.,
                if self.db.classic { WHITE } else { DARK },
            );
            if l.hit(ui, "cargar", r).clicked() {
                self.attach(id)
            }
            return;
        }
        if !art.words.timed {
            let mut pane = ui.new_child(UiBuilder::new().max_rect(l.area(1184., 432., 670., 617.)));
            ScrollArea::vertical()
                .id_salt(("txt", id))
                .show(&mut pane, |ui| {
                    for line in lines {
                        ui.label(
                            RichText::new(&line.words)
                                .size(38. * l.s)
                                .color(ink)
                                .family(FontFamily::Name("strong".into())),
                        );
                        ui.add_space(14. * l.s);
                    }
                });
            return;
        }
        let t = self.now.pos;
        let idx = lines.partition_point(|l| l.at <= t).saturating_sub(1);
        let end = lines.get(idx + 1).map_or(lines[idx].at + 4., |l| l.at);
        let duration = (end - lines[idx].at).max(0.1);
        let passed = ((t - lines[idx].at) / duration).clamp(0., 1.);
        let offset = if idx + 1 == lines.len() {
            0.
        } else {
            smooth((passed - 0.77) / 0.23)
        };
        for (j, line) in lines
            .iter()
            .enumerate()
            .take(idx + 6)
            .skip(idx.saturating_sub(4))
        {
            let delta = j as f32 - idx as f32 - offset;
            let y = 430. + 88. * delta;
            let fade = smooth((y - 118.) / 174.) * smooth((765. - y) / 174.);
            if fade <= 0. {
                continue;
            }
            let current = 1. - delta.abs().min(1.);
            let mut p = l.p.clone();
            p.set_opacity(fade);
            let row = Layout { p, s: l.s, o: l.o };

            let width = row
                .p
                .layout_no_wrap(
                    line.words.clone(),
                    FontId::new(42. * l.s, FontFamily::Name("strong".into())),
                    ink,
                )
                .size()
                .x;
            let size = (42. + 9. * current)
                .min(42. * 640. * l.s / width.max(1.))
                .max(26.);
            let r = row.label(
                876.,
                y,
                &line.words,
                size,
                "strong",
                tint(
                    if self.db.classic {
                        Color32::from_gray(142)
                    } else {
                        Color32::from_rgb(153, 173, 188)
                    },
                    ink,
                    current,
                ),
                668.,
                true,
            );
            if j == idx && t >= line.at {
                let mut hi = row.p.with_clip_rect(Rect::from_min_max(
                    r.min,
                    pos2(
                        r.left() + r.width() * (passed / 0.8).min(1.),
                        r.bottom() + 3.,
                    ),
                ));
                hi.set_opacity(1. - offset);
                Layout {
                    p: hi,
                    s: l.s,
                    o: l.o,
                }
                .label(876., y, &line.words, size, "strong", accent, 668., true);
                for b in 0..4 {
                    let height = 13. + 11. * (t * 6. + b as f32 * 1.8).sin().abs();
                    row.round(l.area(835. + 7. * b as f32, y, 4.5, height), 2., accent);
                }
            }
            if ui
                .interact(r, ui.make_persistent_id(("line", j)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(&line.words)
                .clicked()
            {
                self.engine.send(Command::Seek(line.at));
            }
        }
    }
    fn video_pane(&mut self, l: &Layout, ui: &mut Ui, id: Id) {
        let r = l.area(800., 369., 890., 501.);
        l.round(r, 16., Color32::from_rgb(23, 22, 26));
        if let Some(texture) = &self.gallery.video.frame {
            let scale = (r.width() / texture.size_vec2().x).min(r.height() / texture.size_vec2().y);
            let target = Rect::from_center_size(r.center(), texture.size_vec2() * scale);
            Image::new(texture)
                .corner_radius((12. * l.s) as u8)
                .paint_at(ui, target);
            if l.hit(ui, "play_video", r).clicked() {
                self.toggle()
            }
        } else {
            let msg = self.gallery.video.error.as_deref().unwrap_or(
                if self.cache.items.get(&id).is_some_and(|a| a.clip.is_none()) {
                    "Elige el videoclip de esta canción"
                } else {
                    "Abriendo video…"
                },
            );
            l.label(800., 328., msg, 31., "strong", WHITE, 840., false);
            let pick = l.area(800., 435., 342., 75.);
            l.round(pick, 38., WHITE);
            l.text(800., 435., "Elegir video", 29., DARK);
            if l.hit(ui, "clip", pick).clicked() {
                self.attach(id)
            }
        }
    }
    pub fn player(&mut self, ctx: &Context) {
        let Some(id) = self.now.id else { return };
        let u = age(self, ctx);
        let mode = self.db.mode;
        let video = if mode == Mode::Video {
            self.cache.items.get(&id).and_then(|a| a.clip.as_ref())
        } else {
            None
        };
        self.gallery.video.update(ctx, video, self.now.pos);
        if u < 1. {
            ctx.request_repaint();
        }
        if self.now.playing {
            ctx.request_repaint_after(Duration::from_millis(match mode {
                Mode::Video => 35,
                Mode::Lyrics => 48,
                Mode::Normal => 450,
            }));
        }
        let ink = if self.db.classic { DARK } else { WHITE };
        let color = if self.db.classic {
            self.cache.items.get(&id).map_or(RED, |a| a.accent)
        } else {
            self.db.tone.highlight()
        };
        if self.db.classic && self.gallery.theme.as_ref().is_none_or(|t| t.0 != color) {
            self.gallery.theme = Some((
                color,
                ctx.load_texture("Cristal", surface(color), TextureOptions::LINEAR),
            ));
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(252, 248, 245)))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let s = (screen.width() / 1600.).min(screen.height() / 1000.);
                let o = screen.center() - vec2(800., 500.) * s;
                let l = Layout {
                    p: ui.painter().clone(),
                    o,
                    s,
                };
                let area = l.area(800., 500., 1600., 1000.);
                if self.db.classic {
                    Image::new(&self.gallery.theme.as_ref().unwrap().1).paint_at(ui, area);
                } else {
                    self.scene.paint(ui, &self.db);
                }
                Image::new(&self.logo).paint_at(ui, l.area(62., 55., 51., 51.));
                l.label(102., 55., "Nextbox", 35., "strong", ink, 195., true);
                if l.hit(ui, "Volver", l.area(161., 55., 272., 70.))
                    .on_hover_text("Volver a la biblioteca · Esc")
                    .clicked()
                {
                    self.gallery.open = false;
                }
                if !self.db.classic {
                    let (cx, width) = match mode {
                        Mode::Normal => (563., 166.),
                        Mode::Video => (758., 144.),
                        Mode::Lyrics => (1005., 291.),
                    };
                    let snap = self.db.reduce_motion || self.db.game;
                    let x = glass::spring(ctx, egui::Id::new("glass-tab"), cx, snap);
                    let width = glass::spring(ctx, egui::Id::new("glass-width"), width, snap);
                    let stretch = ((cx - x).abs() * 0.085).min(30.);
                    glass::bubble(
                        ui,
                        l.area(x, 55., width + stretch, 60. - stretch * 0.13),
                        true,
                    );
                }
                for (x, tab, label, w) in [
                    (563., Mode::Normal, "Normal", 166.),
                    (758., Mode::Video, "Video", 144.),
                    (1005., Mode::Lyrics, "Portada y letras", 291.),
                ] {
                    let r = l.area(x, 55., w, 60.);
                    if l.hit(ui, label, r).clicked() && tab != mode {
                        self.db.mode = tab;
                        self.changed();
                        ctx.request_repaint();
                    }
                    if tab == mode && self.db.classic {
                        l.round(l.area(x, 83., 74., 4.), 2., color)
                    }
                    l.label(
                        x,
                        54.,
                        label,
                        27.,
                        if tab == mode { "strong" } else { "heading" },
                        if tab == mode {
                            if self.db.classic {
                                ink
                            } else {
                                color
                            }
                        } else if self.db.classic {
                            Color32::from_gray(101)
                        } else {
                            Color32::from_gray(222)
                        },
                        w,
                        false,
                    );
                }
                if mode != Mode::Normal
                    && l.icon(ui, 1369., 55., ic::FOLDER_OPEN, "Elegir archivo", ink)
                {
                    self.attach(id)
                }
                if l.icon(ui, 1459., 55., ic::QUEUE, "A continuación", ink) {
                    self.go(Page::Queue);
                    self.gallery.open = false;
                }
                if l.icon(ui, 1540., 55., ic::CARET_DOWN, "Minimizar reproductor", ink) {
                    self.gallery.open = false;
                }
                self.covers(&l, ui, id, u);
                if mode == Mode::Video {
                    self.video_pane(&l, ui, id)
                }
                let d = if u < 0.46 {
                    1. - smooth((u - 0.14) / 0.32)
                } else {
                    smooth((u - 0.46) / 0.34)
                };
                let show = if u < 0.46 {
                    self.gallery.past.unwrap_or(id)
                } else {
                    id
                };
                let mut p = l.p.clone();
                p.set_opacity(d);
                let label = Layout {
                    p,
                    s,
                    o: o + vec2(0., s * (1. - d) * if u < 0.46 { -25. } else { 28. }),
                };
                if mode == Mode::Lyrics {
                    self.words(&label, ui, show)
                }
                let track = &self.db.tracks[show];
                let x = if mode == Mode::Lyrics { 522. } else { 800. };
                let width = if mode == Mode::Lyrics { 500. } else { 900. };
                let title = label.label(
                    x,
                    671.,
                    &track.title,
                    if track.title.chars().count() > 12 {
                        49.
                    } else {
                        68.
                    },
                    if self.db.classic { "display" } else { "strong" },
                    ink,
                    width,
                    false,
                );
                label.label(x, 746., &track.artist, 31., "heading", ink, width, false);
                let liked = self.db.likes.contains(&show);
                if label.icon(
                    ui,
                    (title.right() - o.x) / s + 46.,
                    676.,
                    if liked { "♥" } else { ic::HEART },
                    "Favoritas",
                    if liked { color } else { ink },
                ) {
                    self.like(show)
                }
                self.strip(ui, &l, color, id);
                if self.now.loading {
                    l.text(800., 793., "Conectando con el audio…", 24., ink);
                } else if let Some(msg) = &self.now.error {
                    l.text(
                        800.,
                        793.,
                        msg,
                        24.,
                        if self.db.classic {
                            RED
                        } else {
                            Color32::LIGHT_RED
                        },
                    );
                }
            });
    }
}
