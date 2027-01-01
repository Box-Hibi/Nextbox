// Both layouts use the same queue, clock, artwork cache and video decoder.
use super::*;
use glass::white;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Style {
    Carousel,
    Hikiwi,
    Desktop,
    Crystal,
}
impl Style {
    pub const ALL: [Self; 4] = [Self::Carousel, Self::Hikiwi, Self::Desktop, Self::Crystal];
    pub fn name(self) -> &'static str {
        match self {
            Self::Carousel => "Carrusel",
            Self::Hikiwi => "Hikiwi",
            Self::Desktop => "Escritorio",
            Self::Crystal => "Cristal",
        }
    }
}
#[derive(Default)]
pub(super) struct State {
    pub(super) quick: Option<Quick>,
    copied: bool,
    pub(super) offset: usize,
    pub(super) tab: usize,
    pub(super) up_next: bool,
    pub(super) last_mode: Mode,
    pub(super) edit_clock: bool,
    collapsed: bool,
    focus_search: bool,
    phase: f32,
    query: String,
}
impl Gallery {
    pub fn reset_style(&mut self) {
        self.custom = Default::default();
        self.edit = None;
        self.pending_seek = None;
        self.moving = false;
        self.video = Default::default();
    }
}
const PEACH: Color32 = Color32::from_rgb(255, 186, 167);
// Sample the cover palette into a small moving mesh instead of blurring the
// full frame. Glass and backdrop share the same light sources.
fn atmosphere(l: &Layout, screen: Rect, palette: [Color32; 2], phase: f32) {
    let [a, b] = palette;
    let (cols, rows) = (48, 30);
    let mut mesh = Mesh::default();
    for j in 0..=rows {
        for i in 0..=cols {
            let u = i as f32 / cols as f32;
            let v = j as f32 / rows as f32;
            let x = u + 0.052 * (v * 7. + phase).sin() + 0.035 * (u * 14. - phase).sin();
            let y = v + 0.068 * (u * 8. + phase * 0.73).cos() + 0.046 * (v * 8. + phase).sin();
            let glow = |cx: f32, cy: f32, w: f32, h: f32| {
                (-((x - cx) / w).powi(2) - ((y - cy) / h).powi(2)).exp()
            };
            let primary = glow(0.16, 0.29, 0.23, 0.37)
                + glow(0.70, 0.28, 0.24, 0.40)
                + 0.56 * glow(0.04, 0.8, 0.13, 0.23);
            let edge = glow(0.31, 0.82, 0.17, 0.14) + 0.53 * glow(0.86, 0.56, 0.18, 0.35);
            let shine = glow(0.53, 0.07, 0.19, 0.12)
                + 0.59 * glow(0.16, 0.6, 0.105, 0.18)
                + 0.75 * glow(0.46, 0.96, 0.28, 0.12);
            let base = Color32::from_rgb(6, 9, 20);
            let mid = tint(a, b, 0.38);
            let c = |k: usize| {
                (base[k] as f32
                    + primary * a[k] as f32 * 0.91
                    + edge * b[k] as f32 * 1.1
                    + shine * (mid[k] as f32 * 0.5 + 107.))
                    .min(233.) as u8
            };
            let color = tint(
                Color32::from_rgb(c(0), c(1), c(2)),
                base,
                0.15 + 0.30 * u.powi(3) + 0.19 * (v * 9. + x * 6.).sin().powi(2),
            );
            mesh.colored_vertex(screen.min + screen.size() * vec2(u, v), color);
            if i > 0 && j > 0 {
                let k = j * (cols + 1) + i;
                mesh.add_triangle(k - cols - 2, k - cols - 1, k);
                mesh.add_triangle(k - cols - 2, k, k - 1);
            }
        }
    }
    l.p.add(Shape::mesh(mesh));
}
// Project just the two side panels after tessellation. The video, cover,
// menus and the rest of the app stay in their original coordinate system.
#[derive(Clone, Copy)]
pub(super) struct Tilt {
    center: Pos2,
    depth: f32,
    width_factor: f32,
}
impl Tilt {
    // The inside edge recedes towards the cover. The outside edge comes
    // forward. The verticals stay vertical and both sides share a horizon.
    fn new(center: Pos2, half_width: f32, strength: f32) -> Self {
        Self {
            center,
            depth: strength * 0.145 / half_width,
            width_factor: 1. - 0.115 * strength.abs(),
        }
    }
    fn apply(self, p: Pos2) -> Pos2 {
        let d = p - self.center;
        self.center + vec2(d.x * self.width_factor, d.y) / (1. + self.depth * d.x)
    }
    fn unproject(self, p: Pos2) -> Pos2 {
        let d = p - self.center;
        let x = d.x / (self.width_factor - self.depth * d.x).max(0.2);
        self.center + vec2(x, d.y * (1. + self.depth * x))
    }
    fn bounds(self, r: Rect) -> Rect {
        let mut result = Rect::NOTHING;
        for point in [
            r.left_top(),
            r.right_top(),
            r.left_bottom(),
            r.right_bottom(),
        ] {
            result.extend_with(self.apply(point));
        }
        result
    }
    fn target(self, r: Rect, pointer: Option<Pos2>) -> Rect {
        let mut hit = self.bounds(r);
        if let Some(cursor) = pointer {
            let x = self.unproject(cursor).x.clamp(r.left(), r.right());
            hit.min.y = self.apply(pos2(x, r.top())).y;
            hit.max.y = self.apply(pos2(x, r.bottom())).y;
        }
        hit
    }
}
impl Layout {
    pub(super) fn hit_rect(&self, ui: &Ui, r: Rect) -> Rect {
        self.tilt
            .map_or(r, |t| t.target(r, ui.input(|i| i.pointer.interact_pos())))
    }
    fn tilted(&self, ui: &mut Ui, tilt: Tilt, draw: impl FnOnce(&mut Ui, &Layout)) {
        let layer = ui.layer_id();
        let first = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx().0);
        draw(
            ui,
            &Layout {
                p: self.p.clone(),
                o: self.o,
                s: self.s,
                tilt: Some(tilt),
            },
        );
        let shapes = ui.ctx().graphics_mut(|g| {
            let list = g.entry(layer);
            let mut shapes = Vec::new();
            for i in first..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(i), |entry| {
                    shapes.push(egui::epaint::ClippedShape {
                        clip_rect: entry.clip_rect,
                        shape: std::mem::replace(&mut entry.shape, Shape::Noop),
                    });
                });
            }
            shapes
        });
        let clip = ui.clip_rect();
        for cmd in ui.ctx().tessellate(shapes, ui.ctx().pixels_per_point()) {
            if let epaint::Primitive::Mesh(mut mesh) = cmd.primitive {
                for v in &mut mesh.vertices {
                    v.pos = tilt.apply(v.pos);
                }
                let bounds = if cmd.clip_rect.contains_rect(clip) {
                    clip
                } else {
                    tilt.bounds(cmd.clip_rect).intersect(clip)
                };
                self.p.with_clip_rect(bounds).add(Shape::mesh(mesh));
            }
        }
    }
}

impl Layout {
    fn slider(&self, ui: &mut Ui, r: Rect, value: f32) -> Option<f32> {
        let map = |pos: Pos2| {
            let p = self.tilt.map_or(pos, |t| t.unproject(pos));
            ((p.x - r.left()) / r.width()).clamp(0., 1.)
        };
        view::slider_mapped(ui, r, self.hit_rect(ui, r), value, map)
    }
    fn frost(&self, r: Rect) {
        let rad = 33. * self.s;
        let mut mesh = Mesh::default();
        for j in 0..=36 {
            let v = j as f32 / 36.;
            let d = (rad - v.min(1. - v) * r.height()).max(0.);
            let inset = rad - (rad * rad - d * d).max(0.).sqrt();
            let y = r.top() + v * r.height();
            for side in [0., 1.] {
                let light = (v - side * 0.4 - 0.25).abs();
                let glow = 0.64 * (-light * light * 13.).exp() + 0.65 * v.powi(4);
                mesh.colored_vertex(
                    pos2(
                        if side == 0. {
                            r.left() + inset
                        } else {
                            r.right() - inset
                        },
                        y,
                    ),
                    Color32::from_rgba_unmultiplied(181, 207, 255, (12. + glow * 46.) as u8),
                );
            }
            if j > 0 {
                let k = 2 * j;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k + 1, k);
            }
        }
        self.p.add(Shape::mesh(mesh));
    }

    pub(super) fn panel(&self, r: Rect, radius: f32, alpha: u8) {
        self.round(
            r,
            radius,
            Color32::from_rgba_unmultiplied(25, 28, 46, alpha),
        );
        self.p.rect_stroke(
            r,
            (radius * self.s) as u8,
            Stroke::new(1., white(55)),
            StrokeKind::Inside,
        );
    }
    fn button(
        &self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        icon: &str,
        name: &str,
        size: f32,
        c: Color32,
    ) -> bool {
        let r = self.area(x, y, 40., 40.);
        let h = self.hit(ui, name, r);
        if h.hovered() {
            self.round(r, 20., white(23));
        }
        if matches!(
            icon,
            ic::SKIP_BACK | ic::SKIP_FORWARD | ic::REWIND | ic::FAST_FORWARD
        ) || (icon == ic::HEART && c.r() != c.g())
        {
            view::glyph(ui, r.center(), icon, size * self.s, c);
        } else {
            self.text(x, y, icon, size, c);
        }
        h.on_hover_text(name).clicked()
    }
    fn pill(
        &self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        w: f32,
        text: &str,
        icon: &str,
        on: bool,
        light: bool,
    ) -> bool {
        let r = self.area(x, y, w, 40.);
        let resp = self.hit(ui, text, r);
        if on || resp.hovered() {
            self.round(
                r,
                20.,
                white(if on && light {
                    228
                } else if on {
                    53
                } else {
                    20
                }),
            );
        }
        let c = if on && light {
            DARK
        } else {
            white(if on { 255 } else { 201 })
        };
        if !icon.is_empty() {
            self.text(x - w * 0.5 + 23., y, icon, 19., c);
        }
        if !text.is_empty() {
            self.label(
                x + if icon.is_empty() { 0. } else { 11. },
                y,
                text,
                16.,
                "strong",
                c,
                w - 8.,
                false,
            );
        }
        resp.clicked()
    }
}
impl App {
    pub(crate) fn custom_mode(&mut self, mode: Mode) {
        self.db.player.subtitles = false;
        self.db.mode = mode;
        self.gallery.moving = false;
        self.gallery.pending_seek = None;
        self.gallery.custom.up_next = mode == Mode::Video;
        self.gallery.custom.tab = 0;
        self.gallery.custom.edit_clock = false;
        self.changed();
    }
    fn open_prefs(&mut self, section: usize) {
        self.scene.settings = true;
        self.desk.section = section;
    }
    pub(super) fn custom_player(
        &mut self,
        ui: &mut Ui,
        id: Id,
        style: Style,
        palette: [Color32; 2],
        age: f32,
    ) {
        let screen = ui.max_rect();
        let s = (screen.width() / 1440.).min(screen.height() / 860.);
        let l = Layout {
            p: ui.painter().clone(),
            s,
            o: screen.center() - vec2(720., 430.) * s,
            tilt: None,
        };
        let crystal = style == Style::Crystal;
        let film = if crystal {
            None
        } else {
            self.gallery.video.frame.as_ref()
        };
        if let Some(tex) = film {
            let size = tex.size_vec2();
            let r =
                Rect::from_center_size(screen.center(), size * (screen.size() / size).max_elem());
            l.p.image(
                tex.id(),
                r,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::from_gray(220),
            );
            l.round(screen, 0., Color32::from_rgba_unmultiplied(9, 6, 20, 51));
        } else if crystal {
            let active = self.now.playing && !self.db.player.still && !self.db.reduce_motion;
            if active {
                self.gallery.custom.phase += ui.input(|i| i.stable_dt).min(0.2) * 0.36;
                ui.ctx().request_repaint_after(Duration::from_millis(55));
            }
            let prev = self
                .gallery
                .past
                .and_then(|id| self.cache.items.get(&id))
                .map_or(palette, |c| c.palette);
            atmosphere(
                &l,
                screen,
                [
                    tint(prev[0], palette[0], smooth(age)),
                    tint(prev[1], palette[1], smooth(age)),
                ],
                self.gallery.custom.phase,
            );
        } else {
            self.scene.paint(
                ui,
                palette,
                self.now.playing && !self.db.player.still,
                self.db.reduce_motion,
            );
            l.round(screen, 0., Color32::from_rgba_unmultiplied(6, 9, 26, 115));
        }
        if crystal {
            self.crystal(ui, &l, id, age)
        } else {
            self.desktop_player(ui, &l, id, age)
        }
        if self.now.loading || self.now.error.is_some() {
            let msg = self.now.error.as_deref().unwrap_or("Preparando audio…");
            l.label(720., 103., msg, 16., "strong", WHITE, 465., false);
        }
    }
    fn skin_transport(&mut self, ui: &mut Ui, l: &Layout, x: f32, y: f32, desk: bool) {
        let gap = if desk { 82. } else { 80. };
        if desk {
            if l.button(
                ui,
                x - 2. * gap,
                y,
                ic::SHUFFLE,
                "Aleatorio",
                23.,
                if self.connect.ordered.is_some() {
                    PEACH
                } else {
                    white(205)
                },
            ) {
                self.mix_queue()
            }
            if l.button(
                ui,
                x + 2. * gap,
                y,
                if self.repeat == Repeat::One {
                    ic::REPEAT_ONCE
                } else {
                    ic::REPEAT
                },
                "Repetir",
                23.,
                if self.repeat == Repeat::Off {
                    white(205)
                } else {
                    PEACH
                },
            ) {
                self.repeat = self.repeat.next();
                self.engine.send(Command::Repeat(self.repeat))
            }
        }
        for (n, icon, tip, cmd) in [
            (-1., ic::SKIP_BACK, "Anterior", Command::Prev),
            (1., ic::SKIP_FORWARD, "Siguiente", Command::Next),
        ] {
            let icon = if desk {
                icon
            } else if n < 0. {
                ic::REWIND
            } else {
                ic::FAST_FORWARD
            };
            if l.button(
                ui,
                x + n * gap,
                y,
                icon,
                tip,
                if desk { 24. } else { 33. },
                WHITE,
            ) {
                self.engine.send(cmd)
            }
        }
        let a = l.area(x, y, 50., 50.);
        if desk {
            l.round(a, 25., WHITE)
        }
        view::glyph(
            ui,
            a.center(),
            if self.now.playing {
                ic::PAUSE
            } else {
                ic::PLAY
            },
            l.s * if desk { 25. } else { 38. },
            if desk { DARK } else { WHITE },
        );
        if l.hit(ui, "reproducir", a)
            .on_hover_text("Reproducir o pausar")
            .clicked()
        {
            self.toggle()
        }
    }
    fn timeline(&mut self, ui: &mut Ui, l: &Layout, x: f32, y: f32, w: f32, desk: bool) {
        let duration = if self.now.duration > 0. {
            self.now.duration
        } else {
            self.now
                .id
                .map_or(0., |id| self.db.tracks[id].seconds as f32)
        };
        let pos = self.now.pos;
        let bar = l.area(x, y, w, 22.);
        if let Some(v) = l.slider(ui, bar, (pos / duration.max(1.)).clamp(0., 1.)) {
            if duration > 0. {
                self.engine.send(Command::Seek(v * duration));
            }
        }
        let (dx, dy, sz) = if desk {
            (w / 2. + 30., 0., 14.)
        } else {
            (w / 2. - 21., 25., 16.)
        };
        l.text(x - dx, y + dy, &view::clock(pos as u64), sz, white(217));
        let end = if desk {
            view::clock(duration as u64)
        } else {
            format!("−{}", view::clock((duration - pos).ceil() as u64))
        };
        l.text(x + dx, y + dy, &end, sz, white(217));
    }
    fn volume_control(&mut self, ui: &mut Ui, l: &Layout, x: f32, y: f32, w: f32, desk: bool) {
        let v = if self.muted { 0. } else { self.db.volume() };
        if l.button(
            ui,
            x - w / 2. - 26.,
            y,
            if self.muted {
                ic::SPEAKER_SLASH
            } else if desk {
                ic::SPEAKER_HIGH
            } else {
                ic::SPEAKER_LOW
            },
            "Silenciar",
            21.,
            white(215),
        ) {
            self.muted = !self.muted;
            self.adjust()
        }
        if !desk
            && l.button(
                ui,
                x + w / 2. + 26.,
                y,
                ic::SPEAKER_HIGH,
                "Volumen máximo",
                21.,
                white(215),
            )
        {
            self.db.volumes[0] = 1.;
            self.muted = false;
            self.adjust();
        }
        let bar = l.area(x, y, w, 23.);
        if let Some(v) = l.slider(ui, bar, v) {
            self.muted = false;
            self.db.volumes[0] = v;
            self.adjust();
        }
    }
    fn like_button(&mut self, ui: &mut Ui, l: &Layout, id: Id, x: f32, y: f32) {
        let saved = self.db.likes.contains(&id);
        if l.button(
            ui,
            x,
            y,
            ic::HEART,
            if saved {
                "Quitar de favoritas"
            } else {
                "Añadir a favoritas"
            },
            25.,
            if saved {
                Color32::from_rgb(255, 133, 158)
            } else {
                white(222)
            },
        ) {
            self.like(id)
        }
    }
    fn track_caption(
        &mut self,
        ui: &mut Ui,
        l: &Layout,
        id: Id,
        x: f32,
        y: f32,
        width: f32,
        sz: f32,
    ) {
        let t = &self.db.tracks[id];
        l.label(x, y, &t.title, sz, "strong", WHITE, width, true);
        let r = l.label(
            x,
            y + sz * 1.26,
            &t.artist,
            sz * 0.84,
            "strong",
            white(192),
            width,
            true,
        );
        if l.hit(ui, "ver-artista", r)
            .on_hover_text("Ver artista")
            .clicked()
        {
            self.gallery.open = false;
            self.open_artist(id);
        }
    }
    fn crystal(&mut self, ui: &mut Ui, l: &Layout, id: Id, age: f32) {
        if l.icon(ui, 53., 52., ic::CARET_DOWN, "Volver · Esc", white(192)) {
            self.gallery.open = false
        }
        let depth = self.db.player.depth as f32 / 100.;
        let left = Tilt::new(l.at(198., 430.), 166. * l.s, depth);
        let right = Tilt::new(l.at(1172., 430.), 208. * l.s, -depth);
        l.tilted(ui, left, |ui, l| {
            let r = l.area(198., 430., 332., 244.);
            for i in (1..=8).rev() {
                let d = i as f32 * l.s;
                l.round(
                    r.translate(vec2(0., d)).expand(d * 1.6),
                    32. + i as f32,
                    Color32::from_black_alpha(5),
                );
            }
            l.round(r, 33., Color32::from_black_alpha(82));
            l.frost(r);
            for (d, a) in [(0., 135), (1., 56), (2., 26), (3., 12)] {
                l.p.rect_stroke(
                    r.shrink(d * l.s),
                    ((33. - d) * l.s) as u8,
                    Stroke::new(1., white(a)),
                    StrokeKind::Inside,
                );
            }
            self.track_caption(ui, l, id, 55., 347., 161., 20.);
            if l.button(ui, 235., 356., ic::WAVEFORM, "Sonido", 26., WHITE) {
                self.gallery.toggle_quick(Quick::Sound)
            }
            self.like_button(ui, l, id, 277., 356.);
            self.timeline(ui, l, 198., 396., 291., false);
            self.skin_transport(ui, l, 198., 463., false);
            self.volume_control(ui, l, 198., 520., 229., false);
        });
        let repeat_label = match self.repeat {
            Repeat::Off => "Repetir toda la cola",
            Repeat::All => "Repetir esta canción",
            Repeat::One => "Desactivar repetición",
        };
        let mut actions = vec![
            (ic::LIST_PLUS, "Añadir a playlist", 0),
            (ic::SHUFFLE, "Aleatorio", 1),
            (ic::REPEAT, repeat_label, 2),
            (ic::TEXT_T, "Ajustar letra", 4),
            (ic::PICTURE_IN_PICTURE, "Minirreproductor", 5),
            (ic::GEAR_SIX, "Ajustes", 6),
        ];

        if self.db.remote.contains_key(&id) {
            actions.push((ic::DOWNLOAD_SIMPLE, "Descargar / gestionar", 7));
        }
        match view::flyout(ui, left.apply(l.at(321., 356.)), 39. * l.s, &actions, false) {
            Some(0) => self.adding = Some(id),
            Some(1) => self.mix_queue(),
            Some(2) => {
                self.repeat = self.repeat.next();
                self.engine.send(Command::Repeat(self.repeat))
            }
            Some(4) => self.gallery.edit = Some(Edit::Text),
            Some(5) => self.desk.mini = true,
            Some(6) => self.open_prefs(1),
            Some(7) => self.request_download(id),
            _ => {}
        }
        let video = self.db.mode == Mode::Video;
        let frame = if video {
            self.gallery.video.frame.as_ref()
        } else {
            None
        };
        let missing = frame.is_none();
        let size = 442. - (1. - glass::settle(age)) * 26.;
        let art = l.area(666., 430., size, size);
        for k in [1., 3., 5., 7., 9.] {
            l.round(
                art.translate(vec2(0., k * l.s)).expand(k * l.s),
                24. + k,
                Color32::from_black_alpha(6),
            );
        }
        if let Some(tex) = frame.or_else(|| self.texture(id)) {
            let mut img = Image::new(tex);
            if frame.is_some() {
                let v = tex.size_vec2();
                let half = Vec2::splat(v.min_elem()) / v * 0.5;
                let mid = pos2(0.5, 0.5);
                img = img.uv(Rect::from_min_max(mid - half, mid + half));
            }
            img.corner_radius((23. * l.s) as u8).paint_at(ui, art);
        } else {
            self.cover(ui, art, id);
        }
        if video && missing {
            if let Some(msg) = self.gallery.video.badge(ui.ctx()) {
                let badge = l.area(666., 252., 250., 38.);
                l.round(badge, 19., Color32::from_black_alpha(166));
                l.text(666., 252., msg, 16., WHITE);
            }
        }
        let pill = l.area(666., 606., 221., 48.);
        l.round(pill, 24., Color32::from_black_alpha(179));
        if l.pill(ui, 613., 606., 106., "Audio", ic::WAVEFORM, !video, false) && video {
            self.custom_mode(Mode::Normal)
        }
        if l.pill(
            ui,
            719.,
            606.,
            106.,
            "Video",
            ic::VIDEO_CAMERA,
            video,
            false,
        ) && !video
        {
            self.custom_mode(Mode::Video)
        }
        l.tilted(ui, right, |ui, l| {
            let up = self.gallery.custom.up_next;
            l.panel(l.area(1093., 113., 258., 48.), 24., 131);
            if l.pill(ui, 1019., 113., 102., "Letra", "", !up, true) {
                self.gallery.custom.up_next = false;
            }
            if l.pill(ui, 1144., 113., 146., "A continuación", "", up, true) {
                self.gallery.custom.up_next = true;
            }
            if up {
                self.song_rows(ui, l, 964., 195., 413., 7, false);
            } else {
                let r = l.area(1361., 113., 56., 44.);
                l.label(1361., 113., "Aa", 24., "strong", white(221), 56., false);
                if l.hit(ui, "tamano", r)
                    .on_hover_text("Tamaño de letra")
                    .clicked()
                {
                    let font = if video {
                        &mut self.db.player.caption_size
                    } else {
                        &mut self.db.player.font
                    };
                    *font = match *font {
                        v if v < 1. => 1.,
                        v if v < 1.2 => 1.25,
                        _ => 0.82,
                    };
                    self.changed()
                }
                self.crystal_words(ui, l, id);
            }
            for (i, (ic, name, section)) in [
                (ic::MOON, "Temporizador", Quick::Timer),
                (ic::HEADPHONES, "Sonido y ecualizador", Quick::Sound),
                (ic::SPEAKER_HIFI, "Nextbox Connect", Quick::Devices),
            ]
            .into_iter()
            .enumerate()
            {
                if l.icon(
                    ui,
                    1011. + i as f32 * 106.,
                    752.,
                    ic,
                    name,
                    if self.gallery.custom.quick == Some(section) {
                        view::accent()
                    } else {
                        white(212)
                    },
                ) {
                    if self.gallery.custom.quick == Some(Quick::Devices) {
                        self.connect.hide_code();
                    }
                    self.gallery.toggle_quick(section)
                }
            }
            if self.db.remote.contains_key(&id) {
                if l.icon(
                    ui,
                    1329.,
                    752.,
                    ic::SHARE,
                    "Compartir canción",
                    if self.gallery.custom.quick == Some(Quick::Share) {
                        view::accent()
                    } else {
                        white(215)
                    },
                ) {
                    if self.gallery.custom.quick == Some(Quick::Devices) {
                        self.connect.hide_code();
                    }
                    self.gallery.toggle_quick(Quick::Share);
                }
            } else if l.icon(
                ui,
                1329.,
                752.,
                ic::LIST_PLUS,
                "Añadir a playlist",
                white(199),
            ) {
                self.adding = Some(id)
            }
        });
    }
    fn crystal_words(&mut self, ui: &mut Ui, l: &Layout, id: Id) {
        let bounds = if self.db.onda { l.area(1100.,450.,684.,690.) } else {l.area(1172., 426., 418., 516.)};
        let Some(words) = self
            .cache
            .items
            .get(&id)
            .map(|a| &a.words)
            .filter(|w| !w.lines.is_empty())
        else {
            if self.gallery.search.querying() {
                for (i, w) in [270., 350., 306., 212.].into_iter().enumerate() {
                    motion::skeleton(ui, l.area(965. + w / 2., 330. + i as f32 * 56., w, 19.), 9);
                }
            } else {
                l.text(1172., 386., ic::MUSIC_NOTES, 40., white(175));
                l.text(1172., 435., "Letra no disponible", 22., white(191));
            }
            return;
        };
        let sync = self
            .db
            .extras
            .get(&id)
            .map_or(0., |v| v.sync_ms as f32 / 1000.);
        let t = self.now.pos + sync;
        let lines = &words.lines;
        let focus = if words.timed {
            lines.partition_point(|line| line.at <= t).saturating_sub(1)
        } else {
            if ui.rect_contains_pointer(l.hit_rect(ui, bounds)) {
                let delta = ui.input(|i| i.raw_scroll_delta.y);
                if delta != 0. {
                    self.gallery.scroll = self
                        .gallery
                        .scroll
                        .saturating_add_signed(-delta.signum() as isize)
                        .min(lines.len() - 1);
                }
            }
            self.gallery.scroll.min(lines.len() - 1)
        };
        if self.db.onda && words.timed && self.now.playing {
            let next = lines.partition_point(|line| line.at <= t);
            if let Some(line) = lines.get(next) {
                ui.ctx().request_repaint_after(Duration::from_secs_f32((line.at - t).clamp(0.016,0.5)));
            }
            if !self.db.reduce_motion && focus>0 && t-lines[focus].at < 0.42 {
                ui.ctx().request_repaint_after(Duration::from_millis(35));
            }
        }
        let font = (if self.db.onda {32.}else{25.})
            * l.s
            * if self.db.mode == Mode::Video {
                self.db.player.caption_size
            } else {
                self.db.player.font
            };
        let p = l.p.with_clip_rect(bounds);
        let shape = |index: usize, c: Color32| {
            p.layout(
                lines[index].words.clone(),
                if index == focus {
                    FontId::new(font, FontFamily::Name("strong".into()))
                } else {
                    FontId::proportional(font)
                },
                c,
                bounds.width(),
            )
        };
        let gap = 34. * l.s;
        let shift = if focus > 0 && words.timed && !self.db.reduce_motion {
            (1. - smooth(((t - lines[focus].at) / 0.42).clamp(0., 1.)))
                * (gap + shape(focus - 1, WHITE).size().y)
        } else {
            0.
        };
        let start = l.at(964., if self.db.onda {411.}else{372.}).y + shift;
        for direction in [1isize, -1] {
            let mut y = start;
            for n in if direction > 0 { 0..10 } else { 1..10 } {
                let i = focus.wrapping_add_signed(n * direction);
                if i >= lines.len() {
                    break;
                }
                let alpha = if !words.timed {
                    214
                } else if n == 0 {
                    255
                } else {
                    (188. - (n - 1) as f32 * 39.).max(32.) as u8
                };
                let g = shape(i, white(alpha));
                let h = g.size().y + gap;
                if direction < 0 {
                    y -= h;
                }
                if y > bounds.bottom() || y + h < bounds.top() {
                    break;
                }
                let r = Rect::from_min_size(pos2(bounds.left(), y), g.size());
                p.galley(r.min, g, WHITE);
                if words.timed
                    && l.hit(ui, &format!("lyric-{i}"), r.intersect(bounds))
                        .on_hover_text("Reproducir desde aquí")
                        .clicked()
                {
                    self.engine
                        .send(Command::Seek((lines[i].at - sync).max(0.)));
                }
                if direction > 0 {
                    y += h;
                }
            }
        }
    }
    fn edit_next(&mut self, i: usize, to: Option<usize>) {
        let Some(current) = self.now.id else { return };
        if i <= self.now.index || i >= self.queue.len() {
            return;
        }
        if let Some(j) = to {
            if j <= self.now.index || j >= self.queue.len() {
                return;
            }
            self.queue.swap(i, j);
        } else {
            self.queue.remove(i);
        }
        self.sync_queue(current)
    }
    fn song_rows(
        &mut self,
        ui: &mut Ui,
        l: &Layout,
        left: f32,
        top: f32,
        w: f32,
        count: usize,
        desk: bool,
    ) {
        let step = if desk { 68. } else { 71. };
        let bounds = l.area(
            left + w / 2.,
            top + count as f32 * step / 2.,
            w,
            step * count as f32,
        );
        let start = self.now.index.saturating_add(1);
        let cap = self.queue.len().saturating_sub(start + count);
        let delta = if ui.rect_contains_pointer(l.hit_rect(ui, bounds)) {
            ui.input(|i| i.raw_scroll_delta.y)
        } else {
            0.
        };
        let offset = &mut self.gallery.custom.offset;
        if delta != 0. {
            *offset = offset.saturating_add_signed(-delta.signum() as isize);
        }
        *offset = (*offset).min(cap);
        let start = start + *offset;
        if start >= self.queue.len() {
            l.text(left + w / 2., top + 55., "Fin de la cola", 17., white(174));
        }
        for k in 0..count {
            let i = start + k;
            let Some(&id) = self.queue.get(i) else { break };
            let y = top + step * (k as f32 + 0.5);
            let r = l.area(left + w / 2., y, w, step - 4.);
            let hit = l.hit(
                ui,
                &format!("song-{i}"),
                if desk {
                    r
                } else {
                    r.with_max_x(r.right() - 107. * l.s)
                },
            );
            if hit.hovered() {
                l.round(r, 12., white(21));
            }
            self.cover(ui, l.area(left + 25., y, 49., 49.), id);
            let song = &self.db.tracks[id];
            l.label(
                left + 62.,
                y - 10.,
                &song.title,
                if desk { 16. } else { 18. },
                "strong",
                WHITE,
                w - if desk { 114. } else { 184. },
                true,
            );
            l.label(
                left + 62.,
                y + 12.,
                &song.artist,
                14.,
                "strong",
                white(171),
                w - if desk { 112. } else { 184. },
                true,
            );
            if !desk {
                let x = left + w - 90.;
                if i > self.now.index + 1
                    && l.button(
                        ui,
                        x,
                        y,
                        ic::CARET_UP,
                        &format!("Subir · {i}"),
                        19.,
                        white(189),
                    )
                {
                    self.edit_next(i, Some(i - 1));
                    break;
                }
                if i + 1 < self.queue.len()
                    && l.button(
                        ui,
                        x + 36.,
                        y,
                        ic::CARET_DOWN,
                        &format!("Bajar · {i}"),
                        19.,
                        white(189),
                    )
                {
                    self.edit_next(i, Some(i + 1));
                    break;
                }
                if l.button(
                    ui,
                    x + 72.,
                    y,
                    ic::X,
                    &format!("Quitar · {i}"),
                    18.,
                    white(182),
                ) {
                    self.edit_next(i, None);
                    break;
                }
            } else if song.seconds > 0 {
                l.text(
                    left + w - 21.,
                    y,
                    &view::clock(song.seconds),
                    15.,
                    white(183),
                );
            }
            if hit.clicked() {
                self.engine.send(Command::Jump(i));
            }
        }
    }
    fn desktop_player(&mut self, ui: &mut Ui, l: &Layout, id: Id, age: f32) {
        Image::new(&self.logo).paint_at(ui, l.area(46., 44., 38., 38.));
        l.label(75., 44., "Nextbox", 26., "strong", WHITE, 175., true);
        if l.hit(ui, "salir", l.area(112., 44., 185., 50.))
            .on_hover_text("Volver a la biblioteca")
            .clicked()
        {
            self.gallery.open = false;
        }
        let tab = self.gallery.custom.tab;
        l.panel(l.area(720., 44., 260., 54.), 27., 196);
        let mut x = 596.;
        for (i, (icon, label)) in [
            (ic::HOUSE, "Inicio"),
            (ic::BOOKS, "Mi música"),
            (ic::WAVEFORM, "Sonido"),
        ]
        .into_iter()
        .enumerate()
        {
            let on = tab == i;
            let w = if on { 142. } else { 53. };
            let r = l.area(x + w / 2., 44., w, 43.);
            let hit = l.hit(ui, label, r);
            if on || hit.hovered() {
                l.round(r, 22., white(if on { 37 } else { 16 }));
            }
            l.text(x + 26., 44., icon, 22., if on { PEACH } else { white(192) });
            if on {
                l.label(x + 83., 44., label, 16., "strong", WHITE, 105., false);
            }
            if hit.on_hover_text(label).clicked() {
                self.gallery.custom.tab = i;
            }
            x += w;
        }
        if l.icon(ui, 1270., 44., ic::MAGNIFYING_GLASS, "Buscar", white(223)) {
            self.gallery.custom.tab = 0;
            self.gallery.custom.focus_search = true;
        }
        if l.icon(ui, 1334., 44., ic::GEAR_SIX, "Ajustes", white(223)) {
            self.open_prefs(1)
        }
        if l.icon(ui, 1396., 44., ic::CARET_DOWN, "Volver · Esc", white(223)) {
            self.gallery.open = false
        }
        let folded = self.gallery.custom.collapsed;
        if !folded {
            l.panel(l.area(204., 407., 336., 584.), 30., 204);
            l.label(
                58.,
                150.,
                "En reproducción",
                23.,
                "strong",
                WHITE,
                254.,
                true,
            );
            l.round(l.area(204., 232., 306., 100.), 18., white(20));
            self.cover(ui, l.area(98., 232., 68., 68.), id);
            self.track_caption(ui, l, id, 147., 215., 168., 17.);
            l.text(327., 215., ic::WAVEFORM, 24., PEACH);
            let progress = (self.now.pos / self.now.duration.max(1.)).clamp(0., 1.);
            l.round(l.area(242., 259., 190., 4.), 2., white(40));
            l.round(
                l.area(147. + 95. * progress, 259., 190. * progress, 4.),
                2.,
                PEACH,
            );
            l.label(
                58.,
                316.,
                "A continuación",
                17.,
                "strong",
                WHITE,
                203.,
                true,
            );
            for (x, ic, dir) in [(290., ic::CARET_LEFT, -5isize), (335., ic::CARET_RIGHT, 5)] {
                if l.button(
                    ui,
                    x,
                    316.,
                    ic,
                    if dir < 0 {
                        "Página anterior"
                    } else {
                        "Página siguiente"
                    },
                    17.,
                    white(188),
                ) {
                    self.gallery.custom.offset =
                        self.gallery.custom.offset.saturating_add_signed(dir);
                }
            }
            self.song_rows(ui, l, 58., 340., 291., 5, true);
        }
        if l.button(
            ui,
            if folded { 54. } else { 337. },
            150.,
            if folded { ic::QUEUE } else { ic::CARET_LEFT },
            "Mostrar u ocultar cola",
            20.,
            white(194),
        ) {
            self.gallery.custom.collapsed = !folded;
        }
        let mid = if folded { 720. } else { 902. };
        match tab {
            0 => {
                self.deck(ui, l, mid, age);
                l.panel(l.area(mid - 23., 682., 539., 56.), 28., 196);
                l.text(mid - 261., 682., ic::MAGNIFYING_GLASS, 22., WHITE);
                let field = view::field(
                    ui,
                    l.area(mid - 16., 682., 420., 32.),
                    &mut self.gallery.custom.query,
                    "Buscar canciones o artistas",
                    "deck-search",
                );
                if ui.input(|i| i.key_pressed(Key::Slash))
                    || std::mem::take(&mut self.gallery.custom.focus_search)
                {
                    field.request_focus();
                }
                let submit = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                    || l.button(
                        ui,
                        mid + 218.,
                        682.,
                        ic::ARROW_RIGHT,
                        "Ver resultados",
                        21.,
                        white(203),
                    );
                if submit {
                    let q = self.gallery.custom.query.trim().to_owned();
                    if !q.is_empty() {
                        self.navigate(Page::Online, Some(catalog::Feed::Search(q)));
                        self.gallery.open = false;
                    }
                }
                l.panel(l.area(mid + 286., 682., 56., 56.), 28., 190);
                if l.icon(ui, mid + 286., 682., ic::VIDEO_CAMERA, "Ver video", PEACH) {
                    self.custom_mode(Mode::Video);
                }
            }
            1 => {
                l.panel(l.area(mid, 406., 840., 578.), 31., 221);
                l.label(
                    mid - 375.,
                    165.,
                    "Mi música",
                    26.,
                    "heading",
                    WHITE,
                    340.,
                    true,
                );
                for (j, (text, icon, page)) in [
                    ("Favoritas", ic::HEART, Page::Likes),
                    ("Descargas", ic::DOWNLOAD_SIMPLE, Page::Downloads),
                    ("Biblioteca", ic::BOOKS, Page::Library),
                ]
                .into_iter()
                .enumerate()
                {
                    if l.pill(
                        ui,
                        mid - 240. + 240. * j as f32,
                        225.,
                        210.,
                        text,
                        icon,
                        true,
                        false,
                    ) {
                        self.navigate(page, None);
                        self.gallery.open = false;
                    }
                }
                let likes = self.db.ordered_likes();
                if likes.is_empty() {
                    l.text(mid, 430., "Tus favoritas aparecerán aquí", 21., white(188));
                }
                for (i, &other) in likes.iter().take(10).enumerate() {
                    let x = mid - 360. + (i % 5) as f32 * 150.;
                    let y = 336. + (i / 5) as f32 * 196.;
                    self.cover(ui, l.area(x + 60., y, 120., 120.), other);
                    l.label(
                        x + 60.,
                        y + 82.,
                        &self.db.tracks[other].title,
                        15.,
                        "strong",
                        WHITE,
                        137.,
                        false,
                    );
                    if l.hit(
                        ui,
                        &format!("fav-{i}"),
                        l.area(x + 60., y + 16., 143., 166.),
                    )
                    .clicked()
                    {
                        self.queue = likes.clone();
                        self.start_queue(i);
                    }
                }
            }
            _ => {
                let r = l.area(mid, 407., 850., 585.);
                l.panel(r, 28., 232);
                let mut body = ui.new_child(
                    UiBuilder::new()
                        .id_salt("desk-eq")
                        .max_rect(r.shrink(26. * l.s)),
                );
                view::prefs::style(&mut body);
                ScrollArea::vertical().show(&mut body, |body| self.sound_settings(body, ui.ctx()));
            }
        }
        l.panel(l.area(720., 788., 1245., 95.), 33., 214);
        self.cover(ui, l.area(148., 788., 61., 61.), id);
        let song = &self.db.tracks[id];
        l.label(197., 777., &song.title, 17., "strong", WHITE, 181., true);
        l.label(
            197.,
            800.,
            &song.artist,
            15.,
            "strong",
            white(177),
            181.,
            true,
        );
        self.like_button(ui, l, id, 407., 788.);
        self.skin_transport(ui, l, 720., 778., true);
        self.timeline(ui, l, 720., 814., 376., true);
        if l.button(
            ui,
            1033.,
            788.,
            ic::QUEUE,
            "Cola de reproducción",
            23.,
            PEACH,
        ) {
            self.show_queue()
        }
        if l.button(
            ui,
            1088.,
            788.,
            ic::MICROPHONE_STAGE,
            "Portada y letra",
            24.,
            WHITE,
        ) {
            self.custom_mode(Mode::Lyrics)
        }
        self.volume_control(ui, l, 1253., 788., 114., true);
        if tab == 0 {
            self.desktop_clock(ui, l);
        } else {
            self.gallery.custom.edit_clock = false;
        }
    }
    fn deck(&mut self, ui: &mut Ui, l: &Layout, mid: f32, age: f32) {
        let n = self.queue.len();
        if n == 0 {
            return;
        }
        let active = self.now.index.min(n - 1);
        let shift = self
            .gallery
            .past
            .and_then(|id| self.queue.iter().position(|i| *i == id))
            .map_or(0., |p| {
                (active as f32 - p as f32).clamp(-1., 1.) * (1. - glass::settle(age))
            });
        for d in [-3isize, 3, -2, 2, -1, 1, 0] {
            if d < -(n as isize / 2) || d > (n as isize - 1) / 2 {
                continue;
            }
            let index = (active as isize + d).rem_euclid(n as isize) as usize;
            let other = self.queue[index];
            let z = d as f32 + shift;
            let abs = z.abs();
            let w = 196. - 23. * abs;
            let x = mid + z.signum() * (abs.min(1.) * 185. + (abs - 1.).max(0.) * 106.);
            let y = 445. + abs * 2.;
            let body = l.area(x, y + 23., w + 15., w + 58. - abs * 4.);
            l.panel(body, 18., 248);
            let track = &self.db.tracks[other];
            if self
                .cache
                .items
                .get(&other)
                .is_some_and(|a| a.texture.is_some())
            {
                card(
                    l,
                    self.cache.items.get(&other),
                    &track.title,
                    x,
                    y,
                    w,
                    -z * 0.16,
                );
            } else {
                self.cover(ui, l.area(x, y, w, w), other);
            }
            let title_y = y + w / 2. + 14.;
            l.label(
                x,
                title_y,
                &self.db.tracks[other].title,
                14. - abs,
                "strong",
                WHITE,
                w - 5.,
                false,
            );
            l.label(
                x,
                title_y + 15.,
                &self.db.tracks[other].artist,
                12. - abs,
                "strong",
                white(197),
                w,
                false,
            );
            if d != 0 {
                l.round(body, 18., Color32::from_black_alpha((abs * 49.) as u8));
            }
            if l.hit(ui, &format!("deck-{index}"), body).clicked() {
                if d == 0 {
                    self.toggle()
                } else {
                    self.engine.send(Command::Jump(index))
                }
            }
        }
        for i in 0..n.min(7) {
            let on = i == active % 7;
            l.round(
                l.area(
                    mid + (i as f32 - (n.min(7) - 1) as f32 * 0.5) * 22.,
                    624.,
                    if on { 14. } else { 6. },
                    6.,
                ),
                3.,
                if on { PEACH } else { white(106) },
            );
        }
        if l.button(
            ui,
            mid - 115.,
            624.,
            ic::CARET_LEFT,
            "Portada anterior",
            21.,
            WHITE,
        ) {
            self.engine.send(Command::Prev)
        }
        if l.button(
            ui,
            mid + 115.,
            624.,
            ic::CARET_RIGHT,
            "Portada siguiente",
            21.,
            WHITE,
        ) {
            self.engine.send(Command::Next)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_style_is_backward_compatible() {
        for (minimal, old) in [(false, Style::Carousel), (true, Style::Hikiwi)] {
            let prefs: Preferences =
                serde_json::from_value(serde_json::json!({"minimal":minimal})).unwrap();
            assert_eq!(prefs.selected(), old);
        }
        for style in Style::ALL {
            let mut prefs = Preferences::default();
            prefs.select(style);
            let mut restored: Preferences =
                serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
            restored.sanitize();
            assert_eq!(restored.selected(), style);
            assert_eq!(restored.minimal, style == Style::Hikiwi);
        }
    }
    #[test]
    fn new_player_controls_preserve_playback() {
        for (width, height) in [(850., 545.), (1440., 860.)] {
            let ctx = Context::default();
            let mut app = App::new(&ctx, None, vec![]);
            for i in 0..9 {
                app.db.tracks.push(Track {
                    path: Default::default(),
                    artist: "Local".into(),
                    title: format!("Prueba {i}"),
                    album: Default::default(),
                    seconds: 180,
                });
                app.queue.push(i);
            }
            app.now = Status {
                id: Some(1),
                index: 1,
                pos: 60.,
                duration: 180.,
                playing: true,
                ..Default::default()
            };
            let click = |app: &mut App, x: f32, y: f32| {
                let s = (width / 1440_f32).min(height / 860.);
                let pos = pos2(width * 0.5, height * 0.5) + vec2(x - 720., y - 430.) * s;
                for button in [None, Some(true), Some(false), None] {
                    let mut input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
                        ..Default::default()
                    };
                    input.events.push(Event::PointerMoved(pos));
                    if let Some(pressed) = button {
                        input.events.push(Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        });
                    }
                    let _ = ctx.run(input, |ctx| app.player(ctx));
                }
            };
            app.db.player.select(Style::Crystal);
            let left = Tilt::new(pos2(198., 430.), 166., 0.62);
            let volume = left.apply(pos2(103., 520.));
            click(&mut app, volume.x, volume.y);
            assert!((app.db.volume() - 0.085).abs() < 0.02);
            let heart = left.apply(pos2(277., 356.));
            click(&mut app, heart.x, heart.y);
            assert!(app.db.likes.contains(&1));
            click(&mut app, 719., 606.);
            assert_eq!(app.db.mode, Mode::Video);
            assert!(app.gallery.custom.up_next);
            let right = Tilt::new(pos2(1172., 430.), 208., -0.62);
            let lyrics = right.apply(pos2(1019., 113.));
            click(&mut app, lyrics.x, lyrics.y);
            assert!(!app.gallery.custom.up_next);
            click(&mut app, 613., 606.);
            assert_eq!(app.db.mode, Mode::Normal);
            let aa = right.apply(pos2(1361., 113.));
            click(&mut app, aa.x, aa.y);
            assert_eq!(app.db.player.font, 1.25);
            let queue = right.apply(pos2(1144., 113.));
            click(&mut app, queue.x, queue.y);
            assert!(app.gallery.custom.up_next);
            assert!(!app.desk.queue_open);
            let down = right.apply(pos2(1323., 230.5));
            click(&mut app, down.x, down.y);
            assert_eq!(app.queue[2], 3);
            let up = right.apply(pos2(1287., 301.5));
            click(&mut app, up.x, up.y);
            assert_eq!(app.queue[2], 2);
            app.db.remote.insert(
                1,
                catalog::Song {
                    id: "abcdefghijk".into(),
                    name: "Prueba".into(),
                    artist: "Test".into(),
                    channel: String::new(),
                    art: String::new(),
                },
            );
            for (i, k) in [Quick::Timer, Quick::Sound, Quick::Devices, Quick::Share]
                .into_iter()
                .enumerate()
            {
                let at = right.apply(pos2(1011. + 106. * i as f32, 752.));
                click(&mut app, at.x, at.y);
                assert!(app.gallery.custom.quick == Some(k) && !app.scene.settings);
                app.gallery.close_quick();
            }
            app.db.player.select(Style::Desktop);
            app.gallery.reset_style();
            click(&mut app, 764., 44.);
            assert_eq!(app.gallery.custom.tab, 1);
            click(&mut app, 817., 44.);
            assert_eq!(app.gallery.custom.tab, 2);
            click(&mut app, 621., 44.);
            assert_eq!(app.gallery.custom.tab, 0);
            click(&mut app, 337., 150.);
            assert!(app.gallery.custom.collapsed);
            assert_eq!(app.now.pos, 60.);
            assert_eq!(app.now.id, Some(1));
            assert!(app.now.playing);
            assert_eq!(app.queue, (0..9).collect::<Vec<_>>());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Quick {
    Timer,
    Sound,
    Devices,
    Share,
}
impl Gallery {
    fn toggle_quick(&mut self, panel: Quick) {
        self.custom.copied = false;
        self.custom.quick = if self.custom.quick == Some(panel) {
            None
        } else {
            Some(panel)
        };
    }
    pub(crate) fn close_quick(&mut self) -> bool {
        self.custom.quick.take().is_some()
    }
}
impl App {
    pub(super) fn crystal_popover(&mut self, ctx: &Context) {
        let Some(which) = self.gallery.custom.quick else {
            return;
        };
        if self.scene.settings
            || self.adding.is_some()
            || self.gallery.edit.is_some()
            || self.offline.selected.is_some()
        {
            self.gallery.close_quick();
            return;
        }
        let screen = ctx.screen_rect();
        let s = (screen.width() / 1440.).min(screen.height() / 860.);
        let anchor = screen.center() + vec2(679., 254.) * s;
        let mut close = false;
        let result = Area::new(egui::Id::new(("crystal_quick", which as u8)))
            .order(Order::Foreground)
            .movable(false)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(anchor)
            .show(ctx, |ui| {
                view::prefs::surface(ctx)
                    .inner_margin(16)
                    .fill(Color32::from_rgba_unmultiplied(22, 23, 37, 245))
                    .show(ui, |ui| {
                        view::prefs::style(ui);
                        ui.set_width(match which {
                            Quick::Timer => 480.,
                            Quick::Sound => 451.,
                            Quick::Devices | Quick::Share => 340.,
                        });
                        let top = ui.available_rect_before_wrap().right_top();
                        let button =
                            Rect::from_center_size(top + vec2(-14., 14.), Vec2::splat(28.));
                        close = view::prefs::key(ui, button, ic::X, "", false);
                        ScrollArea::vertical()
                            .max_height((anchor.y - screen.top() - 56.).max(150.))
                            .auto_shrink([false, true])
                            .show(ui, |ui| match which {
                                Quick::Timer => {
                                    ui.heading("Pausar la música");
                                    ui.add_space(10.);
                                    self.timer_controls(ui, ctx)
                                }
                                Quick::Sound => self.sound_settings(ui, ctx),
                                Quick::Devices => self.connect.quick_controls(ui),
                                Quick::Share => {
                                    ui.heading("Compartir canción");
                                    ui.add_space(12.);
                                    if let Some(song) = self
                                        .now
                                        .id
                                        .and_then(|id| self.db.remote.get(&id))
                                        .filter(|s| catalog::valid_id(&s.id))
                                    {
                                        ui.strong(&song.name);
                                        ui.weak(&song.artist);
                                        let link = format!(
                                            "https://music.youtube.com/watch?v={}",
                                            song.id
                                        );
                                        ui.add_space(6.);
                                        ui.add(
                                            egui::Label::new(link.as_str()).selectable(true).wrap(),
                                        );
                                        ui.add_space(8.);
                                        if view::prefs::action(ui, ic::COPY, "Copiar enlace", true)
                                        {
                                            ctx.copy_text(link);
                                            self.gallery.custom.copied = true;
                                        }
                                        if self.gallery.custom.copied {
                                            ui.colored_label(view::accent(), "Enlace copiado");
                                        }
                                    } else {
                                        ui.label("Esta pista no tiene enlace.");
                                    }
                                }
                            });
                    });
            });
        if close
            || ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !result.response.rect.contains(p))
            })
        {
            self.gallery.close_quick();
            if which == Quick::Devices {
                self.connect.hide_code();
            }
        }
    }
}
#[test]
fn perspective_is_mirrored_and_invertible() {
    for depth in [0., 0.62, 1.] {
        let left = Tilt::new(Pos2::ZERO, 166., depth);
        let right = Tilt::new(Pos2::ZERO, 166., -depth);
        for x in [-166., -50., 10., 166.] {
            let p = pos2(x, 122.);
            let a = left.apply(p);
            let b = right.apply(pos2(-x, 122.));
            assert!((a.x + b.x).abs() < 0.001 && (a.y - b.y).abs() < 0.001);
            assert!(left.unproject(a).distance(p) < 0.001);
            if depth == 0. {
                assert_eq!(p, a)
            }
        }
        if depth > 0. {
            assert!(left.apply(pos2(-166., 122.)).y > left.apply(pos2(166., 122.)).y);
        }
    }
}

impl App {
    pub(super) fn onda_player(&mut self,ui:&mut Ui,l:&Layout,id:Id,palette:[Color32;2]) {
        glass::field(ui,ui.max_rect(),[palette[1],palette[0]],2.7,false);
        l.p.rect_filled(ui.max_rect(),0,Color32::from_black_alpha(90));
        if l.icon(ui,56.,54.,ic::CARET_DOWN,"Volver · Esc",white(215)){self.gallery.open=false;}
        if l.icon(ui,1334.,54.,ic::VIDEO_CAMERA,"Video",white(210)){self.custom_mode(Mode::Video);}
        if l.icon(ui,1402.,54.,ic::QUEUE,"Cola de reproducción",white(210)){self.show_queue();}
        if l.icon(ui,1470.,54.,ic::PICTURE_IN_PICTURE,"Minirreproductor",white(210)){self.desk.mini=true;}
        if l.icon(ui,1538.,54.,ic::GEAR_SIX,"Apariencia",white(210)){self.open_prefs(1);}
        let x=411.;
        let art=l.area(x,307.,374.,374.);
        if let Some(tex)=self.texture(id).or(self.art.as_ref()){
            Image::new(tex).corner_radius((12.*l.s) as u8).paint_at(ui,art);
        } else { self.cover(ui,art,id); }
        self.track_caption(ui,l,id,224.,536.,313.,27.);
        if l.button(ui,578.,552.,ic::PLUS_CIRCLE,"Añadir a playlist",34.,WHITE){self.adding=Some(id);}
        self.timeline(ui,l,x,614.,374.,false);
        self.skin_transport(ui,l,x,706.,true);
        self.volume_control(ui,l,x+14.,787.,222.,true);
        self.crystal_words(ui,l,id);
    }
}
