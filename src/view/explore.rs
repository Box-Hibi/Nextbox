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
pub(super) fn counter(s: &str) -> String {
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
    pub(super) fn prepare_player(&self, res: &Response) {
        // Load the runtime only. Hover must never start a stream or query a track.
        if !cfg!(test) && self.db.fast_playback && res.hovered() && !self.now.playing && !self.now.loading {
            let now = Instant::now();
            let start = res.ctx.data_mut(|d| {
                let t = d.get_temp_mut_or_insert_with("runtime-init".into(), || None::<Instant>);
                if t.is_none_or(|a| a.elapsed().as_secs() >= 90) {
                    *t = Some(now);
                    true
                } else {
                    false
                }
            });
            if start {
                self.engine.send(Command::Prime);
            }
        }
    }
    pub(super) fn song_line(&self, ui: &mut Ui, row: Rect, i: usize) -> Choice {
        let s = &self.online.songs[i];
        let x = row.left();
        let end = row.right();
        let y = row.center().y;
        let res = hit(ui, row.with_max_x(end - 44.), Sense::click());
        self.prepare_player(&res);
        let current = self
            .now
            .id
            .and_then(|j| self.db.remote.get(&j))
            .is_some_and(|t| t.id == s.id);
        if res.hovered() || current {
            block(ui, row, 9, glass::white(16))
        }
        if res.hovered() {
            glyph(ui, pos2(x + 15., y), ic::PLAY, 16., accent())
        } else {
            center(ui, pos2(x + 15., y), &(i + 1).to_string(), 13., DIM)
        }
        picture(
            ui,
            rect(x + 36., y - 21., 42., 42.),
            self.online.pics.get(&s.id),
            6,
        );
        let width = row.width() - 146.;
        title(
            ui,
            x + 92.,
            y - 9.,
            &s.name,
            15.,
            if current { accent() } else { WHITE },
            width,
        );
        title(ui, x + 92., y + 11., &s.artist, 13., DIM, width);
        dots(ui, pos2(end - 22., y), true, self.saved(i))
            .map(|a| (i, a))
            .or_else(|| self.menu(&res, i))
    }
    pub(super) fn tile(&self, ui: &mut Ui, r: Rect, i: usize) -> Choice {
        let song = &self.online.songs[i];
        let d = r.width();
        let art = rect(r.left(), r.top(), d, d);
        let res = hit(ui, art, Sense::click());
        self.prepare_player(&res);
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
                accent(),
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
            if link.hovered() { accent() } else { DIM },
            d - 34.,
        );
        if link
            .on_hover_text(format!("Ver a {}", song.artist))
            .clicked()
        {
            action = Some((i, Action::Artist))
        }
        dots(
            ui,
            pos2(r.right() - 13., art.bottom() + 23.),
            true,
            self.saved(i),
        )
        .map(|a| (i, a))
        .or(action)
    }
    fn feature(&mut self, ui: &mut Ui, r: Rect) -> Choice {
        let count = self.online.songs.len().min(5);
        self.desk.featured %= count;
        let now = ui.input(|i| i.time);
        if self.desk.slide_at <= 0.
            || ui.rect_contains_pointer(r) && ui.input(|i| i.pointer.primary_down())
            || self.scene.settings
            || self.desk.queue_open
        {
            self.desk.slide_at = now + 3.8;
        }
        // Do not animate the feature behind dialogs or while the window is idle.
        let interactive = ui.input(|i| i.focused && (!i.events.is_empty() || i.pointer.any_down()));
        let recent = ui.ctx().data_mut(|d| {
            let last = d.get_temp_mut_or_insert_with("featured-interaction".into(), || now);
            if interactive {
                *last = now;
            }
            now - *last < 12.
        });
        if count > 1
            && !self.db.reduce_motion
            && recent
            && !self.scene.settings
            && !self.desk.queue_open
            && !self.desk.inbox.open
            && ui.input(|i| i.focused)
        {
            if now >= self.desk.slide_at {
                self.desk.slide_start = now;
                self.desk.featured = (self.desk.featured + 1) % count;
                self.desk.slide_at = now + 3.8;
                if self.now.id.is_none() {
                    self.scene.focus = self.desk.featured;
                }
            }
            ui.ctx().request_repaint_after(Duration::from_secs_f64(
                (self.desk.slide_at - now).clamp(0.01, 3.8),
            ));
        }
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
        glass::field(
            &paint,
            r.expand2(vec2(0., 54.)).with_max_y(r.bottom()),
            palette,
            1.8,
            true,
        );
        let dx = if !self.db.reduce_motion
            && self.desk.slide_start > 0.
            && now - self.desk.slide_start < 0.48
        {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
            (1. - glass::settle(((now - self.desk.slide_start) / 0.48) as f32)) * 52.
        } else {
            0.
        };
        let x = r.left() + dx * 0.45 + 28.;
        let y = r.top();
        let h = r.height();
        let d = (h - 38.).min(r.width() * 0.30);
        let cover = rect(
            r.right() + dx - d * 1.54 - 36.,
            r.center().y - d * 0.5,
            d,
            d,
        );
        disc(&paint, cover, self.online.pics.get(&s.id), palette[0]);
        let mut action = self.menu(&hit(ui, cover, Sense::click()), i);
        let room = cover.left() - x - 20.;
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
                accent()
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
        if count > 1 {
            let dots = count.min(5);
            let first = i.saturating_sub(1).min(count - dots);
            for k in first..first + dots {
                let p = pos2(
                    r.center().x + ((k - first) as f32 - (dots - 1) as f32 / 2.) * 12.,
                    r.bottom() - 13.,
                );
                let resp = hit(
                    ui,
                    Rect::from_center_size(p, vec2(12., 20.)),
                    Sense::click(),
                );
                block(
                    ui,
                    Rect::from_center_size(p, Vec2::splat(if i == k { 8. } else { 6. })),
                    3,
                    if i == k {
                        accent()
                    } else if resp.hovered() {
                        WHITE
                    } else {
                        glass::white(101)
                    },
                );
                if resp.on_hover_text(&self.online.songs[k].name).clicked() {
                    self.desk.slide_start = now;
                    self.desk.slide_at = now + 3.8;
                    self.desk.featured = k;
                    ui.ctx().request_repaint();
                }
            }
        }
        if self.now.id.is_none() && i != self.desk.featured {
            self.scene.focus = self.desk.featured;
        }
        dots(ui, pos2(x + 167., row), true, self.saved(i))
            .map(|item| (i, item))
            .or(action)
    }
    pub(super) fn explore(&mut self, ui: &mut Ui, r: Rect) {
        let home = self.online.feed == Feed::Home && !self.desk.all;
        let x = r.left() + 26.;
        let w = r.width() - 52.;
        let y = r.top() + 28.;
        let mut action = None;
        let mut artist = None;
        let count = self.online.songs.len();
        self.scene.focus = self.scene.focus.min(count.saturating_sub(1));
        let header = if home {
            "Inicio".into()
        } else if self.desk.all {
            "Recomendaciones".into()
        } else {
            self.online.feed.title()
        };
        block(ui, r, 20, PANEL);
        if home && count > 0 {
            let current = self.desk.featured % count;
            let palette = self
                .online
                .colors
                .get(&self.online.songs[current].id)
                .copied()
                .unwrap_or(glass::DEFAULT);
            let h = (r.height() * 0.33).clamp(183., 252.);
            let mut bg = ui.new_child(UiBuilder::new().max_rect(r));
            bg.set_clip_rect(r.with_max_y(r.top() + 54.).intersect(ui.clip_rect()));
            glass::field(&bg, r.with_max_y(r.top() + 54. + h), palette, 1.8, true);
            for i in 0..20 {
                let cut = 20. - (400. - (19.5 - i as f32).powi(2)).sqrt();
                for x in [r.left(), r.right() - cut] {
                    block(&bg, rect(x, r.top() + i as f32, cut, 1.), 0, BG);
                }
            }
        }
        title(
            ui,
            x,
            y,
            &header,
            24.,
            WHITE,
            if home { w - 294. } else { w - 188. },
        );
        if home
            && button(
                ui,
                rect(x + w - 288., y - 16., 90., 33.),
                ic::GLOBE,
                "Radio",
                false,
            )
        {
            self.desk.radio.open = true;
        }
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
                &format!("Top {}", catalog::region_name(&self.db.region)),
                false,
            )
        {
            self.feed(Feed::Charts(self.db.region.clone()));
            return;
        }
        if btn(ui, x + w - 13., y, ic::ARROW_CLOCKWISE, "Actualizar", DIM) {
            self.online.request(self.online.feed.clone());
        }
        if count > 0 && self.online.loading {
            motion::skeleton(ui, rect(x, y + 21., w, 3.), 2);
        }
        if count == 0 {
            if self.online.loading {
                let mut pane = panel(ui, r.with_min_y(y + 26.));
                loading_feed(
                    &mut pane,
                    x,
                    w,
                    y + 26.,
                    home,
                    self.desk.all || matches!(self.online.feed, Feed::Search(_)),
                    r.height(),
                );
                return;
            }
            let msg = if self.online.failed && matches!(self.online.feed, Feed::Artist(_, _)) {
                "No se encontró una ficha para este artista."
            } else if self.online.failed {
                "No se pudo conectar con el catálogo."
            } else {
                "No se encontraron canciones."
            };
            center(ui, r.center(), msg, 16., WHITE);
            if chip(
                ui,
                Rect::from_center_size(r.center() + vec2(0., 48.), vec2(152., 34.)),
                "Reintentar",
                true,
            ) {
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
                if home {
                    let h = (r.height() * 0.33).clamp(183., 252.);
                    let area = rect(r.left(), top, r.width(), h);
                    if ui.is_rect_visible(area) {
                        action = self.feature(ui, area)
                    }
                    top += h + 26.;
                    // The grid must stay still when the banner rotates.
                    if count > 1 {
                        order.remove(0);
                    }
                } else {
                    top += 12.;
                }
                if w >= 495. {
                    if let Feed::Search(query) = &self.online.feed {
                        let candidate = self.online.songs.iter().find(|s| {
                            !s.artist.is_empty() && s.artist.eq_ignore_ascii_case(query.trim())
                        }).or_else(|| self.online.songs.iter().find(|s| !s.artist.trim().is_empty()));
                        if let Some(song) = candidate {
                            let (key, name, song_id) = (song.channel.clone(), song.artist.clone(), song.id.clone());
                            let span = (w * 0.35).min(340.);
                            let card = rect(x, top, span, 169.);
                            if ui.is_rect_visible(card) {
                                let link = hit(ui, card, Sense::click()).on_hover_text("Abrir ficha del artista");
                                block(ui, card, 16, glass::white(if link.hovered() { 28 } else { 15 }));
                                let face = self.online.request_face(&key, &name);
                                let img = self.online.portraits.get(&face)
                                    .or_else(|| self.online.pics.get(&song_id));
                                face_tile(ui, Rect::from_center_size(card.center() - vec2(0., 22.), Vec2::splat(92.)), img, &name);
                                caption(ui, rect(x + 9., top + 114., span - 18., 24.), &name, WHITE);
                                center(ui, pos2(card.center().x, top + 149.), "Artista", 13., DIM);
                                if link.clicked() { artist = Some(Some(Feed::Artist(key, name.clone()))); }
                            }
                            for (k, i) in order.drain(..count.min(3)).enumerate() {
                                let row = rect(x + span + 14., top + k as f32 * 57., w - span - 14., 55.);
                                if ui.is_rect_visible(row) { action = action.or(self.song_line(ui, row, i)); }
                            }
                            top += 196.;
                            let mut choices=Vec::<(String,String,String)>::new();
                            let limit=((w+14.)/118.).floor().clamp(3.,7.) as usize;
                            for item in &self.online.songs {
                                if item.artist.trim().is_empty() || item.artist.eq_ignore_ascii_case(&name)
                                    || choices.iter().any(|(_,n,_)|n.eq_ignore_ascii_case(&item.artist)){continue}
                                choices.push((item.channel.clone(),item.artist.clone(),item.id.clone()));
                                if choices.len()==limit{break}
                            }
                            if choices.len()>=2{
                                title(ui,x,top,"Artistas de la búsqueda",19.,WHITE,w);
                                top+=23.;
                                let pitch=(w+12.)/limit as f32;
                                for (i,(key,name,song)) in choices.into_iter().enumerate(){
                                    let r=rect(x+pitch*i as f32,top,pitch-12.,127.);
                                    if !ui.is_rect_visible(r){continue}
                                    let res=hit(ui,r,Sense::click());
                                    if res.hovered(){block(ui,r,14,glass::white(18));}
                                    let face=self.online.request_face(&key,&name);
                                    let img=self.online.portraits.get(&face).or_else(||self.online.pics.get(&song));
                                    face_tile(ui,Rect::from_center_size(r.center()-vec2(0.,13.),Vec2::splat(88.)),img,&name);
                                    caption(ui,r.with_min_y(r.bottom()-29.),&name,WHITE);
                                    if res.clicked(){artist=Some(Some(Feed::Artist(key,name)));}
                                }
                                top+=151.;
                            }
                            if !order.is_empty() {
                                title(ui, x, top, "Más canciones", 20., WHITE, w);
                                top += 27.;
                            }
                        }
                    }
                }
                if home || self.desk.all || matches!(self.online.feed, Feed::Search(_)) {
                    let cols = ((w + 18.) / 166.).round().clamp(3., 11.) as usize;
                    let pitch = (w + 18.) / cols as f32;
                    let size = pitch - 18.;
                    for (k, &i) in order.iter().enumerate() {
                        if home && k == cols {
                            let mut artists = self
                                .db
                                .follows
                                .iter()
                                .take(cols)
                                .cloned()
                                .collect::<Vec<_>>();
                            let followed = !artists.is_empty();
                            for song in self
                                .db
                                .history
                                .iter()
                                .filter_map(|id| self.db.remote.get(id))
                                .chain(self.online.songs.iter())
                            {
                                if artists.len() >= cols {
                                    break;
                                }
                                if !song.artist.is_empty()
                                    && !artists
                                        .iter()
                                        .any(|p| p.1.eq_ignore_ascii_case(&song.artist))
                                {
                                    artists.push((song.channel.clone(), song.artist.clone()));
                                }
                            }
                            if !artists.is_empty() {
                                title(
                                    ui,
                                    x,
                                    top,
                                    if followed {
                                        "Tus artistas y más"
                                    } else {
                                        "Descubre artistas"
                                    },
                                    22.,
                                    WHITE,
                                    w - 126.,
                                );
                                if chip(
                                    ui,
                                    rect(x + w - 111., top - 16., 111., 32.),
                                    "Ver artistas",
                                    false,
                                ) {
                                    artist = Some(None);
                                }
                                top += 28.;
                                let d = size.min(139.);
                                for (j, (key, name)) in artists.iter().enumerate() {
                                    let tile =
                                        rect(x + j as f32 * pitch + (size - d) * 0.5, top, d, d);
                                    if !ui.is_rect_visible(tile.expand(25.)) {
                                        continue;
                                    }
                                    let face=self.online.request_face(key,name);
                                    let h = hit(ui, tile.expand2(vec2(0., 8.)), Sense::click());
                                    let grow = glass::spring(
                                        ui.ctx(),
                                        h.id.with("home"),
                                        if h.hovered() { 3. } else { 0. },
                                        self.db.reduce_motion,
                                    );
                                    let img = self.online.portraits.get(&face).or_else(|| {
                                        self.online
                                            .songs
                                            .iter()
                                            .find(|s| s.artist == *name)
                                            .and_then(|s| self.online.pics.get(&s.id))
                                    });
                                    face_tile(ui,tile.expand(grow),img,name);
                                    caption(
                                        ui,
                                        rect(
                                            tile.center().x - size * 0.5,
                                            tile.bottom() + 7.,
                                            size,
                                            25.,
                                        ),
                                        name,
                                        if h.hovered() { accent() } else { WHITE },
                                    );
                                    if h.clicked() {
                                        artist =
                                            Some(Some(Feed::Artist(key.clone(), name.clone())));
                                    }
                                }
                                top += d + 63.;
                            }
                        }
                        if home && (k == 0 || k == cols) {
                            title(
                                ui,
                                x,
                                top,
                                if k == 0 {
                                    "Para ti"
                                } else {
                                    "Sigue explorando"
                                },
                                22.,
                                WHITE,
                                w - 150.,
                            );
                            top += 29.;
                        }
                        let area = rect(x + (k % cols) as f32 * pitch, top, size, size + 57.);
                        if ui.is_rect_visible(area) {
                            let key = ui.id().with(("card", &self.online.songs[i].id));
                            let f = if ui.input(|i| i.smooth_scroll_delta.y.abs() > 0.2) {
                                motion::shown(ui.ctx(), key);
                                1.
                            } else {
                                motion::reveal(ui, key, (k % cols) as f64 * 0.006)
                            };
                            let opacity = ui.opacity();
                            ui.multiply_opacity(0.15 + 0.85 * f);
                            action = action.or(self.tile(
                                ui,
                                area.translate(vec2(0., (1. - f) * 11.)),
                                i,
                            ));
                            ui.set_opacity(opacity);
                        }
                        if k % cols == cols - 1 || k + 1 == order.len() {
                            top += size + 73.;
                        }
                    }
                    ui.allocate_space(vec2(w, top - first + 12.));
                    return;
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
                for i in order {
                    let row = rect(x, top, w, 54.);
                    if ui.is_rect_visible(row) {
                        action = action.or(self.song_line(ui, row, i))
                    }
                    top += 56.;
                }
                ui.allocate_space(vec2(w, top - first + 16.));
            });
        if let Some(dest) = artist {
            if let Some(f) = dest {
                self.feed(f)
            } else {
                self.go(Page::Artists)
            }
            return;
        }
        if let Some((i, act)) = action {
            self.song_action(i, act)
        }
    }
    pub(super) fn bubbles(
        &mut self,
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
        center(ui, pos2(x + w - 55., top + 39.), &status, 14., accent());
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
                    let face=self.online.request_face(key,name);
                    let img = self
                        .online
                        .portraits
                        .get(&face)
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
                    face_tile(ui,art,img,name);
                    ui.painter().circle_stroke(
                        art.center(),
                        art.width() / 2. + 3.,
                        Stroke::new(
                            1.4_f32,
                            if h.hovered() || *following {
                                accent()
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
                            accent()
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
        &mut self,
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
        let face=if info.image.is_empty() || self.online.failed {self.online.request_face(&info.channel,&info.name)}else{info.channel.clone()};
        let pic = self.online.pics.get("portrait").or_else(|| self.online.portraits.get(&face)).or_else(|| {
            self.online
                .songs
                .first()
                .and_then(|s| self.online.pics.get(&s.id).or_else(||self.db.remote.iter().find(|(_,t)|t.id==s.id).and_then(|(i,_)|self.texture(*i))))
        });
        if self.db.interface=="orbita" {
            return orbita::artist(ui,header,info,pic)
        }
        if let Some(tex) = pic {
            let banner = header
                .with_min_x(header.right() - (header.width() * 0.62).min(header.height() * 2.25));
            let frac = (banner.height() / banner.width() * 0.5).min(0.5);
            let mid = 0.398f32.clamp(frac, 1. - frac);
            // Interpolate opacity in the texture itself so the portrait
            // blends continuously with the cover palette on the left.
            let mut shade = Mesh::with_texture(tex.id());
            for (i, (t, alpha)) in [(0., 0), (0.19, 15), (0.42, 108), (0.78, 230), (1., 178)]
                .into_iter()
                .enumerate()
            {
                let x = banner.left() + banner.width() * t;
                for (y, a) in [(0., alpha), (0.51, alpha), (1., 0)] {
                    shade.vertices.push(epaint::Vertex {
                        pos: pos2(x, banner.top() + y * banner.height()),
                        uv: pos2(t, mid - frac + 2. * frac * y),
                        color: glass::white(a),
                    });
                }
                if i > 0 {
                    for n in [0, 1] {
                        let k = i as u32 * 3 + n;
                        shade.add_triangle(k - 3, k, k + 1);
                        shade.add_triangle(k - 3, k + 1, k - 2);
                    }
                }
            }
            ui.painter().add(shade);
        }
        face_tile(ui,p,pic,&info.name);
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
                    if res.hovered() { accent() } else { WHITE },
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

fn loading_feed(ui: &mut Ui, x: f32, w: f32, mut top: f32, home: bool, grid: bool, height: f32) {
    let bar = |x, y, w, h| motion::skeleton(ui, rect(x, y, w, h), 6);
    if home {
        let h = (height * 0.33).clamp(183., 252.);
        let d = (h - 38.).min(w * 0.3);
        bar(x + 19., top + h * 0.30, w * 0.42, 29.);
        bar(x + 19., top + h * 0.55, w * 0.21, 12.);
        motion::skeleton(ui, rect(x + 19., top + h - 60., 123., 37.), 20);
        motion::skeleton(
            ui,
            rect(x + w - d * 1.54 - 10., top + (h - d) * 0.5, d, d),
            12,
        );
        top += h + 26.;
    } else {
        top += 12.;
    }
    if home || grid {
        let cols = ((w + 18.) / 166.).round().clamp(3., 11.) as usize;
        let pitch = (w + 18.) / cols as f32;
        let side = pitch - 18.;
        for row in 0..8 {
            if top >= ui.clip_rect().bottom() {
                break;
            }
            if home && row < 3 {
                bar(x, top - 6., if row == 0 { 88. } else { 158. }, 15.);
                top += 29.;
            }
            let round = home && row == 1;
            let d = if round { side.min(139.) } else { side };
            for col in 0..cols {
                let left = x + pitch * col as f32 + (side - d) * 0.5;
                motion::skeleton(ui, rect(left, top, d, d), if round { 100 } else { 10 });
                bar(
                    left + if round { d * 0.2 } else { 0. },
                    top + d + 12.,
                    d * if round { 0.6 } else { 0.8 },
                    11.,
                );
                if !round {
                    bar(left, top + d + 36., d * 0.49, 8.);
                }
            }
            top += d + if round { 63. } else { 73. };
        }
    } else {
        while top < ui.clip_rect().bottom() {
            motion::skeleton(ui, rect(x + 30., top + 6., 42., 42.), 6);
            bar(x + 92., top + 10., w * 0.4, 11.);
            bar(x + 92., top + 32., w * 0.2, 8.);
            top += 56.;
        }
    }
}

fn face_tile(ui:&Ui,r:Rect,img:Option<&TextureHandle>,name:&str){
    if img.is_some(){picture(ui,r,img,100);return}
    let letters=name.split_whitespace().take(2).filter_map(|v|v.chars().next()).collect::<String>().to_uppercase();
    ui.painter().circle_filled(r.center(),r.width()/2.,accent().gamma_multiply(0.23));
    center(ui,r.center(),&letters,r.width()*0.29,WHITE);
}
pub(super) fn loading_artist(ui:&mut Ui,r:Rect){
    block(ui,r,0,PANEL);
    let pane=panel(ui,r);
    let w=r.width()-54.;
    let d=(w*0.235).clamp(128.,188.);
    let x=r.left()+27.;
    let y=r.top()+23.;
    let tx=x+d+26.;
    let span=(w-d-26.).max(64.);
    let bar=|x,y,w,h,c|motion::skeleton(&pane,rect(x,y,w,h),c);
    bar(x,y,d,d,100);
    bar(tx,y+d*0.18,68.,11.,5);
    bar(tx,y+d*0.34,span.min(388.)*0.88,d*0.23,10);
    for i in 0..2 {bar(tx+i as f32*span.min(365.)*0.5,y+d*0.69,span.min(365.)*0.46,34.,10);}
    let actions=y+d+23.;
    bar(x,actions,44.,44.,22);
    bar(x+59.,actions+4.,104.,36.,18);
    bar(x+175.,actions+4.,112.,36.,18);
    bar(x,actions+75.,125.,22.,7);
    for i in 0..5{
        let top=actions+114.+i as f32*56.;
        bar(x+31.,top,44.,44.,6);
        bar(x+90.,top+4.,(w*0.42).min(240.),14.,6);
        bar(x+90.,top+26.,(w*0.24).min(125.),10.,5);
    }
    bar(x,actions+410.,176.,22.,6);
    for i in 0..6{bar(x+i as f32*w/6.,actions+450.,w/6.-10.,w/6.-10.,10);}
}
