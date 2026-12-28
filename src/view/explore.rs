use super::*;

type Choice = Option<(usize, Action)>;

fn caption(ui: &Ui, r: Rect, s: &str, c: Color32) {
    let mut job = epaint::text::LayoutJob::simple_singleline(
        s.to_owned(),
        FontId::new(15., FontFamily::Name("strong".into())),
        c,
    );
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(r.center() - galley.size() * 0.5, galley, c);
}
fn disc(ui: &Ui, r: Rect, img: Option<&TextureHandle>, accent: Color32) {
    let rad = r.height() * 0.485;
    let c = r.center() + vec2(rad * 0.91, 0.);
    let p = ui.painter();
    p.circle_filled(c, rad, Color32::from_rgb(14, 14, 20));
    for i in 0..16 {
        p.circle_stroke(
            c,
            rad * (0.42 + i as f32 * 0.038),
            Stroke::new(1_f32, glass::white(if i % 4 == 0 { 30 } else { 13 })),
        );
    }
    // Soft highlights across the grooves.
    let mut m = Mesh::default();
    for i in 0..=80 {
        let t = std::f32::consts::TAU * i as f32 / 80.;
        let dir = vec2(t.cos(), t.sin());
        let a = (75. * (t + 0.79).cos().powi(16)) as u8;
        m.colored_vertex(c + dir * rad * 0.36, glass::white(a / 2));
        m.colored_vertex(c + dir * rad, glass::white(a));
        if i > 0 {
            let n = 2 * i;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(Shape::mesh(m));
    p.circle_filled(c, rad * 0.34, accent);
    p.circle_filled(c, rad * 0.06, BG);
    block(
        ui,
        r.translate(vec2(4., 7.)).expand(3.),
        13,
        Color32::from_black_alpha(65),
    );
    picture(ui, r, img, 10);
}
fn counter(s: &str) -> String {
    let value = s.replace(['\u{a0}', '\u{202f}'], " ");
    let mut parts = value.split_whitespace();
    let Some(n) = parts.next() else {
        return String::new();
    };
    if !n.chars().any(|c| c.is_ascii_digit()) {
        return String::new();
    }
    match parts.next().unwrap_or_default().to_lowercase().as_str() {
        "millones" | "millón" | "million" | "m" => format!("{n} M"),
        "k" | "mil" => format!("{n} mil"),
        _ => n.to_owned(),
    }
}
impl App {
    fn song_buttons(&self, ui: &mut Ui, p: Pos2, i: usize) -> Choice {
        let saved = self.saved(i);
        let mut a = None;
        if btn(
            ui,
            p.x - 38.,
            p.y,
            ic::HEART,
            if saved {
                "Quitar de Favoritas"
            } else {
                "Guardar en Favoritas"
            },
            if saved { PINK } else { DIM },
        ) {
            a = Some((i, Action::Save))
        }
        if btn(ui, p.x, p.y, ic::LIST_PLUS, "Añadir a playlist", DIM) {
            a = Some((i, Action::Playlist))
        }
        a
    }
    pub(super) fn song_line(&self, ui: &mut Ui, row: Rect, i: usize) -> Choice {
        let s = &self.online.songs[i];
        let x = row.left();
        let end = row.right();
        let y = row.center().y;
        let res = hit(ui, row.with_max_x(end - 120.), Sense::click());
        let current = self
            .now
            .id
            .and_then(|j| self.db.remote.get(&j))
            .is_some_and(|t| t.id == s.id);
        if res.hovered() || current {
            block(ui, row, 9, glass::white(16))
        }
        if res.hovered() {
            glyph(ui, pos2(x + 15., y), ic::PLAY, 16., GREEN)
        } else {
            center(ui, pos2(x + 15., y), &(i + 1).to_string(), 13., DIM)
        }
        picture(
            ui,
            rect(x + 36., y - 21., 42., 42.),
            self.online.pics.get(&s.id),
            6,
        );
        let width = row.width() - 221.;
        title(
            ui,
            x + 92.,
            y - 9.,
            &s.name,
            15.,
            if current { GREEN } else { WHITE },
            width,
        );
        title(ui, x + 92., y + 11., &s.artist, 13., DIM, width);
        let mut a = self.menu(&res, i);
        if btn(ui, end - 100., y, ic::BROADCAST, "Mix de la canción", DIM) {
            a = Some((i, Action::Radio))
        }
        self.song_buttons(ui, pos2(end - 22., y), i).or(a)
    }
    fn tile(&self, ui: &mut Ui, r: Rect, i: usize) -> Choice {
        let song = &self.online.songs[i];
        let d = r.width();
        let art = rect(r.left(), r.top(), d, d);
        let res = hit(ui, art, Sense::click());
        let lift = glass::spring(
            ui.ctx(),
            res.id.with("lift"),
            if res.hovered() { 1. } else { 0. },
            self.db.reduce_motion,
        )
        .clamp(0., 1.);
        let a = art.translate(vec2(0., -3. * lift));
        picture(ui, a, self.online.pics.get(&song.id), 10);
        if lift > 0.04 {
            play_dot(
                ui,
                a.right_bottom() - vec2(25., 25.),
                36. * lift,
                true,
                GREEN,
            );
        }
        let mut action = self.menu(&res, i);
        let song_box = rect(r.left(), art.bottom() + 5., d - 34., 26.);
        title(
            ui,
            r.left(),
            song_box.center().y,
            &song.name,
            15.,
            WHITE,
            d - 34.,
        );
        if hit(ui, song_box, Sense::click())
            .on_hover_text(&song.name)
            .clicked()
        {
            action = Some((i, Action::Play))
        }
        let artist_box = song_box.translate(vec2(0., 24.));
        let link = hit(ui, artist_box, Sense::click());
        title(
            ui,
            r.left(),
            artist_box.center().y,
            &song.artist,
            13.,
            if link.hovered() { GREEN } else { DIM },
            d - 34.,
        );
        if link
            .on_hover_text(format!("Ver a {}", song.artist))
            .clicked()
        {
            action = Some((i, Action::Artist))
        }
        for (n, icon, tip, act) in [
            (0, ic::HEART, "Favoritas", Action::Save),
            (1, ic::LIST_PLUS, "Añadir a playlist", Action::Playlist),
        ] {
            let p = pos2(r.right() - 12., art.bottom() + 17. + n as f32 * 25.);
            let h = hit(
                ui,
                Rect::from_center_size(p, vec2(28., 24.)),
                Sense::click(),
            );
            if n == 0 && self.saved(i) {
                glyph(ui, p, icon, 18., PINK)
            } else {
                center(ui, p, icon, 18., if h.hovered() { WHITE } else { DIM })
            }
            if h.on_hover_text(tip).clicked() {
                action = Some((i, act))
            }
        }
        action
    }
    fn feature(&mut self, ui: &mut Ui, r: Rect) -> Choice {
        let count = self.online.songs.len().min(6);
        self.desk.featured %= count;
        let i = self.desk.featured;
        let s = &self.online.songs[i];
        let palette = self
            .online
            .colors
            .get(&s.id)
            .copied()
            .unwrap_or(glass::DEFAULT);
        let mut paint = ui.new_child(UiBuilder::new().max_rect(r));
        paint.set_clip_rect(ui.clip_rect().intersect(r));
        glass::field(&paint, r, palette, 1.8, true);
        let x = r.left() + 28.;
        let y = r.top();
        let h = r.height();
        let d = (h - 38.).min(r.width() * 0.30);
        let cover = rect(r.right() - d * 1.54 - 13., r.center().y - d * 0.5, d, d);
        disc(&paint, cover, self.online.pics.get(&s.id), palette[0]);
        let mut action = self.menu(&hit(ui, cover, Sense::click()), i);
        let room = cover.left() - x - 20.;
        glyph(ui, pos2(x + 8., y + 30.), ic::SPARKLE, 17., GREEN);
        title(ui, x + 25., y + 30., "DESTACADA", 12., WHITE, room - 25.);
        let size = (room / (s.name.chars().count() as f32 * 0.61 + 0.5))
            .min(h * 0.212)
            .clamp(23., 52.);
        title(ui, x, y + h * 0.37, &s.name, size, WHITE, room);
        let anchor = rect(x, y + h * 0.565 - 13., room, 26.);
        let artist = hit(ui, anchor, Sense::click());
        title(
            ui,
            x,
            anchor.center().y,
            &s.artist,
            16.,
            if artist.hovered() {
                GREEN
            } else {
                glass::white(209)
            },
            room,
        );
        if artist.on_hover_text("Ver artista").clicked() {
            action = Some((i, Action::Artist))
        }
        let row = r.bottom() - 42.;
        if button(
            ui,
            rect(x, row - 20., 139., 40.),
            ic::PLAY,
            "Reproducir",
            true,
        ) {
            action = Some((i, Action::Play))
        }
        for (dx, icon, step) in [(0., ic::CARET_LEFT, -1), (39., ic::CARET_RIGHT, 1)] {
            if count > 1
                && room > 327.
                && btn(
                    ui,
                    cover.left() - 89. + dx,
                    row,
                    icon,
                    "Cambiar destacada",
                    WHITE,
                )
            {
                self.desk.featured = (i as isize + step).rem_euclid(count as isize) as usize;
                ui.ctx().request_repaint();
            }
        }
        if room <= 327.
            && count > 1
            && btn(
                ui,
                x + 254.,
                row,
                ic::CARET_RIGHT,
                "Siguiente destacada",
                WHITE,
            )
        {
            self.desk.featured = (i + 1) % count;
            ui.ctx().request_repaint();
        }
        if self.now.id.is_none() && i != self.desk.featured {
            self.scene.focus = self.desk.featured;
        }
        self.song_buttons(ui, pos2(x + 209., row), i).or(action)
    }
    pub(super) fn explore(&mut self, ui: &mut Ui, r: Rect) {
        let home = self.online.feed == Feed::Home && !self.desk.all;
        let x = r.left() + 26.;
        let w = r.width() - 52.;
        let y = r.top() + 28.;
        let mut action = None;
        let count = self.online.songs.len();
        self.scene.focus = self.scene.focus.min(count.saturating_sub(1));
        let header = if home {
            "Inicio".into()
        } else if self.desk.all {
            "Recomendaciones".into()
        } else {
            self.online.feed.title()
        };
        block(ui, r, 12, PANEL);
        title(ui, x, y, &header, 24., WHITE, w - 188.);
        if let Feed::Search(q) = &self.online.feed {
            if chip(
                ui,
                rect(x + w - 166., y - 16., 118., 32.),
                "Ver artista",
                false,
            ) {
                let name = q.clone();
                let key = self
                    .online
                    .songs
                    .iter()
                    .find(|s| s.artist.eq_ignore_ascii_case(q) && !s.channel.is_empty())
                    .map(|s| s.channel.clone())
                    .unwrap_or_default();
                self.feed(Feed::Artist(key, name));
                return;
            }
        } else if home
            && button(
                ui,
                rect(x + w - 190., y - 16., 145., 33.),
                ic::CHART_LINE_UP,
                "Top Ecuador",
                false,
            )
        {
            self.feed(Feed::Charts);
            return;
        }
        if btn(ui, x + w - 13., y, ic::ARROW_CLOCKWISE, "Actualizar", DIM) {
            self.online.request(self.online.feed.clone());
        }
        if count == 0 {
            let msg = if self.online.loading {
                "Cargando canciones…"
            } else if self.online.failed && matches!(self.online.feed, Feed::Artist(_, _)) {
                "No se encontró una ficha para este artista."
            } else if self.online.failed {
                "No se pudo conectar con el catálogo."
            } else {
                "No se encontraron canciones."
            };
            center(ui, r.center(), msg, 16., WHITE);
            if !self.online.loading
                && chip(
                    ui,
                    Rect::from_center_size(r.center() + vec2(0., 48.), vec2(152., 34.)),
                    "Reintentar",
                    true,
                )
            {
                self.online.request(self.online.feed.clone());
            }
            return;
        }
        let mut pane = panel(ui, r.with_min_y(y + 26.));
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .drag_to_scroll(false)
            .id_salt(("discover", self.online.feed.title(), self.desk.all))
            .show(&mut pane, |ui| {
                let first = ui.cursor().top();
                let mut top = first;
                let mut order: Vec<_> = (0..count).collect();
                let mut offset = 0;
                if home {
                    let h = (r.height() * 0.365).clamp(183., 258.);
                    let area = rect(r.left(), top, r.width(), h);
                    if ui.is_rect_visible(area) {
                        action = self.feature(ui, area)
                    }
                    top += h + 25.;
                    title(ui, x, top, "Para ti", 23., WHITE, w - 150.);
                    let more = rect(x + w - 102., top - 16., 102., 32.);
                    if chip(ui, more, "Ver todo", false) {
                        self.desk.back.push(self.location());
                        self.desk.forward.clear();
                        self.desk.all = true;
                    }
                    top += 30.;
                    let cols = ((w + 19.) / 169.).round().clamp(3., 9.) as usize;
                    let pitch = (w + 19.) / cols as f32;
                    let size = pitch - 19.;
                    if self.desk.featured < count {
                        order.remove(self.desk.featured);
                    }
                    offset = cols.min(order.len());
                    for (k, &i) in order.iter().take(offset).enumerate() {
                        let tile = rect(x + k as f32 * pitch, top, size, size + 58.);
                        if ui.is_rect_visible(tile) {
                            action = action.or_else(|| self.tile(ui, tile, i))
                        }
                    }
                    top += size + 89.;
                    if offset < order.len() {
                        title(ui, x, top, "Sigue explorando", 22., WHITE, w);
                        top += 23.;
                    }
                }
                if let Feed::Album(..) = &self.online.feed {
                    let s = &self.online.songs[0];
                    let img = self.online.pics.get(&s.id);
                    picture(ui, rect(x, top + 11., 114., 114.), img, 9);
                    title(ui, x + 135., top + 33., &s.artist, 19., WHITE, w - 138.);
                    text(ui, x + 135., top + 58., &quantity(count), 14., DIM);
                    if button(
                        ui,
                        rect(x + 135., top + 80., 139., 38.),
                        ic::PLAY,
                        "Reproducir",
                        true,
                    ) {
                        action = Some((0, Action::Play))
                    }
                    top += 144.;
                }
                let cols = if w > 830. && home { 2 } else { 1 };
                let pitch = (w + 28.) / cols as f32;
                let mut k = 0usize;
                for &i in order.iter().skip(offset) {
                    let row = rect(
                        x + (k % cols) as f32 * pitch,
                        top + (k / cols) as f32 * 56.,
                        pitch - 28.,
                        54.,
                    );
                    if ui.is_rect_visible(row) {
                        action = action.or_else(|| self.song_line(ui, row, i))
                    }
                    k += 1;
                }
                top += k.div_ceil(cols) as f32 * 56.;
                ui.allocate_space(vec2(w, top - first + 16.));
            });
        if let Some((i, act)) = action {
            self.song_action(i, act)
        }
    }
    pub(super) fn bubbles(
        &self,
        ui: &mut Ui,
        r: Rect,
        items: &[(String, String, bool)],
        select: &mut Option<Feed>,
        toggle: &mut Option<(String, String)>,
    ) {
        let w = r.width() - 56.;
        let x = r.left() + 28.;
        let top = r.top();
        title(ui, x, top + 39., "Artistas", 31., WHITE, w - 150.);
        let n = self.db.follows.len();
        let status = if n == 1 {
            "1 seguido".into()
        } else {
            format!("{n} seguidos")
        };
        center(ui, pos2(x + w - 55., top + 39.), &status, 14., GREEN);
        if items.is_empty() {
            center(
                ui,
                r.center(),
                "Busca a un artista por su nombre para seguirlo.",
                15.,
                DIM,
            );
            return;
        }
        let mut pane = panel(ui, r.shrink2(vec2(18., 0.)).with_min_y(top + 75.));
        ScrollArea::vertical()
            .id_salt("bubbles")
            .drag_to_scroll(false)
            .auto_shrink([false, true])
            .show(&mut pane, |ui| {
                let start = ui.cursor().top();
                let mut y = start + 13.;
                let cols = (w / 163.).round().clamp(3., 9.) as usize;
                let pitch = w / cols as f32;
                let d = (pitch - 39.).clamp(80., 146.);
                let mut k = 0usize;
                for (i, (key, name, following)) in items.iter().enumerate() {
                    if i == 0 || i == n {
                        if i > 0 {
                            y += k.div_ceil(cols) as f32 * (d + 76.) + 23.;
                            k = 0;
                        }
                        title(
                            ui,
                            x,
                            y,
                            if *following {
                                "Siguiendo"
                            } else {
                                "Descubre artistas"
                            },
                            20.,
                            WHITE,
                            w,
                        );
                        y += 29.;
                    }
                    let cx = x + pitch * ((k % cols) as f32 + 0.5);
                    let cy = y + (k / cols) as f32 * (d + 76.) + d * 0.5;
                    k += 1;
                    let area = Rect::from_center_size(pos2(cx, cy), Vec2::splat(d));
                    if !ui.is_rect_visible(area.expand(36.)) {
                        continue;
                    }
                    let h = hit(ui, area.with_max_y(area.bottom() + 29.), Sense::click());
                    let img = self
                        .online
                        .portraits
                        .get(key)
                        .or_else(|| self.online.pics.get(key))
                        .or_else(|| {
                            self.online
                                .songs
                                .iter()
                                .find(|s| s.artist == *name)
                                .and_then(|s| self.online.pics.get(&s.id))
                        })
                        .or_else(|| {
                            self.db
                                .history
                                .iter()
                                .find(|&&i| self.db.tracks[i].artist == *name)
                                .and_then(|&i| self.texture(i))
                        });
                    let grow = glass::spring(
                        ui.ctx(),
                        h.id.with("bubble"),
                        if h.hovered() { 3. } else { 0. },
                        self.db.reduce_motion,
                    );
                    let art = area.expand(grow);
                    if let Some(pic) = img {
                        Image::new(pic)
                            .corner_radius((art.width() * 0.5).ceil() as u8)
                            .paint_at(ui, art)
                    } else {
                        let color = [
                            Color32::from_rgb(61, 55, 100),
                            Color32::from_rgb(30, 89, 92),
                            Color32::from_rgb(105, 48, 76),
                        ][i % 3];
                        ui.painter()
                            .circle_filled(art.center(), art.width() / 2., color);
                        center(
                            ui,
                            art.center(),
                            &name.chars().take(1).collect::<String>(),
                            d * 0.35,
                            WHITE,
                        );
                    }
                    ui.painter().circle_stroke(
                        art.center(),
                        art.width() / 2. + 3.,
                        Stroke::new(
                            1.4_f32,
                            if h.hovered() || *following {
                                GREEN
                            } else {
                                glass::white(33)
                            },
                        ),
                    );
                    caption(
                        ui,
                        rect(cx - pitch / 2. + 5., area.bottom() + 12., pitch - 10., 21.),
                        name,
                        WHITE,
                    );
                    if h.on_hover_text(name).clicked() {
                        *select = Some(Feed::Artist(key.clone(), name.clone()));
                    }
                    let follow = rect(cx - 49., area.bottom() + 34., 98., 25.);
                    let f = hit(ui, follow, Sense::click());
                    center(
                        ui,
                        follow.center(),
                        if *following {
                            if f.hovered() {
                                "Dejar de seguir"
                            } else {
                                "Siguiendo"
                            }
                        } else {
                            "+ Seguir"
                        },
                        13.,
                        if f.hovered() {
                            WHITE
                        } else if *following {
                            DIM
                        } else {
                            GREEN
                        },
                    );
                    if f.clicked() {
                        *toggle = Some((key.clone(), name.clone()))
                    }
                }
                ui.allocate_space(vec2(w, y - start + k.div_ceil(cols) as f32 * (d + 76.)));
            });
    }

    pub(super) fn artist_banner(
        &self,
        ui: &Ui,
        r: Rect,
        top: f32,
        info: &catalog::Profile,
        palette: [Color32; 2],
    ) -> f32 {
        let x = r.left() + 27.;
        let w = r.width() - 54.;
        let d = (w * 0.235).clamp(128., 188.);
        let header = rect(r.left(), top, r.width(), d + 112.);
        glass::field(ui, header, palette, 2.3, true);
        let p = rect(x, top + 23., d, d);
        let pic = self.online.pics.get("portrait").or_else(|| {
            self.online
                .songs
                .first()
                .and_then(|s| self.online.pics.get(&s.id))
        });
        picture(ui, p, pic, (d / 2.).ceil() as u8);
        ui.painter().circle_stroke(
            p.center(),
            d / 2. + 3.,
            Stroke::new(1.5_f32, glass::white(84)),
        );
        let tx = p.right() + 26.;
        let span = w - d - 26.;
        let ty = p.center().y;
        title(ui, tx, ty - 55., "ARTISTA", 12., glass::white(200), span);
        let font =
            (span / (info.name.chars().count() as f32 * 0.62)).clamp(25., (d * 0.30).min(56.));
        title(ui, tx, ty - 20., &info.name, font, WHITE, span);
        let mut left = tx;
        for (raw, icon, label) in [
            (&info.monthly, ic::HEADPHONES, "Oyentes mensuales"),
            (&info.subs, ic::USERS, "Suscriptores"),
        ] {
            let value = counter(raw);
            if value.is_empty() {
                continue;
            }
            let width = ((span - 9.) / 2.).min(202.);
            let stat = rect(left, ty + 17., width, 53.);
            block(ui, stat, 12, Color32::from_black_alpha(79));
            let padding = if width >= 161. { 41. } else { 12. };
            if padding > 12. {
                center(ui, pos2(left + 21., stat.center().y), icon, 20., WHITE);
            }
            title(
                ui,
                left + padding,
                stat.top() + 17.,
                &value,
                18.,
                WHITE,
                width - padding - 5.,
            );
            title(
                ui,
                left + padding,
                stat.top() + 37.,
                label,
                12.,
                glass::white(195),
                width - padding - 4.,
            );
            left += width + 9.;
        }
        p.bottom() + 45.
    }

    pub(super) fn releases(
        &self,
        ui: &mut Ui,
        area: Rect,
        info: &catalog::Profile,
        y: &mut f32,
        go: &mut Option<Feed>,
    ) {
        let w = area.width();
        let x = area.left();
        for (label, links, bubbles) in [
            ("Álbumes y sencillos", &info.albums, false),
            ("Artistas relacionados", &info.related, true),
        ] {
            if links.is_empty() {
                continue;
            }
            *y += 30.;
            title(ui, x, *y, label, 22., WHITE, w);
            *y += 30.;
            let cols = ((w + 18.) / 165.).round().clamp(3., 9.) as usize;
            let pitch = (w + 18.) / cols as f32;
            let d = pitch - 18.;
            for (i, (key, name)) in links.iter().enumerate() {
                let area = rect(
                    x + (i % cols) as f32 * pitch,
                    *y + (i / cols) as f32 * (d + 54.),
                    d,
                    d,
                );
                if !ui.is_rect_visible(area.expand(30.)) {
                    continue;
                }
                let res = hit(ui, area.with_max_y(area.bottom() + 32.), Sense::click());
                let lift = if res.hovered() { 3. } else { 0. };
                let art = area.translate(vec2(0., -lift));
                picture(
                    ui,
                    art,
                    self.online.pics.get(key),
                    if bubbles { (d / 2.).ceil() as u8 } else { 10 },
                );
                if !bubbles && res.hovered() {
                    play_dot(ui, art.right_bottom() - vec2(23., 23.), 34., true, WHITE)
                }
                caption(
                    ui,
                    rect(area.left(), area.bottom() + 8., d, 22.),
                    name,
                    if res.hovered() { GREEN } else { WHITE },
                );
                if res.on_hover_text(name).clicked() {
                    *go = Some(if bubbles {
                        Feed::Artist(key.clone(), name.clone())
                    } else {
                        Feed::Album(key.clone(), name.clone())
                    });
                }
            }
            *y += links.len().div_ceil(cols) as f32 * (d + 54.);
        }
    }
}
