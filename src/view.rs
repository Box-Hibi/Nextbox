use super::*;
use egui_phosphor::regular as ic;
use std::sync::Arc;
const BG: Color32 = Color32::from_rgb(14, 14, 18);
const SIDE: Color32 = Color32::from_rgb(21, 21, 27);
const TILE: Color32 = Color32::from_rgb(35, 35, 44);
const WHITE: Color32 = Color32::from_rgb(248, 246, 255);
const DIM: Color32 = Color32::from_rgb(171, 170, 185);
const LILAC: Color32 = Color32::from_rgb(200, 173, 255);
const MINT: Color32 = Color32::from_rgb(72, 221, 200);
const SELECT: Color32 = Color32::from_rgb(50, 43, 66);
const LINE: Color32 = Color32::from_rgb(47, 46, 55);

pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let face = FontFamily::Name("heading".into());
    let mut names = fonts.families[&FontFamily::Proportional].clone();
    if let Some(data) = std::env::var_os("WINDIR")
        .and_then(|p| std::fs::read(PathBuf::from(p).join("Fonts/seguisb.ttf")).ok())
    {
        fonts
            .font_data
            .insert("semibold".into(), Arc::new(FontData::from_owned(data)));
        names.insert(0, "semibold".into());
    }
    fonts.families.insert(face, names);
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
    let mut style = Style {
        visuals: Visuals::dark(),
        ..Default::default()
    };
    style.visuals.window_fill = SIDE;
    style.visuals.selection.bg_fill = SELECT;
    style.visuals.selection.stroke = Stroke::new(1_f32, LILAC);
    style.visuals.override_text_color = Some(WHITE);
    style.animation_time = 0.;
    ctx.set_style(style);
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn block(ui: &Ui, r: Rect, radius: u8, color: Color32) {
    ui.painter().rect_filled(r, radius, color);
}
fn text(ui: &Ui, x: f32, y: f32, s: &str, size: f32, c: Color32) {
    ui.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        s,
        FontId::proportional(size),
        c,
    );
}
fn title(ui: &Ui, x: f32, y: f32, s: &str, size: f32, c: Color32, width: f32) {
    let mut job = epaint::text::LayoutJob::simple_singleline(
        s.to_owned(),
        FontId::new(size, FontFamily::Name("heading".into())),
        c,
    );
    job.wrap.max_width = width.max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(pos2(x, y - galley.size().y / 2.), galley, c);
}
fn center(ui: &Ui, p: Pos2, s: &str, size: f32, c: Color32) {
    ui.painter()
        .text(p, Align2::CENTER_CENTER, s, FontId::proportional(size), c);
}
fn hit(ui: &mut Ui, r: Rect, s: Sense) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    ui.interact(r, id, s)
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn button(ui: &mut Ui, r: Rect, icon: &str, desc: &str, c: Color32) -> bool {
    let res = hit(ui, r, Sense::click());
    if res.hovered() {
        block(ui, r, 20, Color32::from_white_alpha(20));
    }
    center(ui, r.center(), icon, 21., c);
    res.on_hover_text(desc).clicked()
}
fn pill(ui: &mut Ui, r: Rect, icon: &str, s: &str, primary: bool) -> bool {
    let res = hit(ui, r, Sense::click());
    let c = if primary { BG } else { WHITE };
    block(
        ui,
        r,
        24,
        match (primary, res.hovered()) {
            (true, true) => WHITE,
            (true, false) => LILAC,
            (false, true) => SELECT,
            _ => TILE,
        },
    );
    center(ui, r.left_center() + vec2(22., 0.), icon, 18., c);
    title(ui, r.left() + 39., r.center().y, s, 14., c, r.width() - 44.);
    res.clicked()
}
fn clock(t: u64) -> String {
    format!("{}:{:02}", t / 60, t % 60)
}
fn slider(ui: &mut Ui, r: Rect, value: f32) -> Option<f32> {
    let response = hit(ui, r, Sense::click_and_drag());
    let active = response.dragged() || response.clicked();
    let v = if active {
        response
            .interact_pointer_pos()
            .map(|p| ((p.x - r.left()) / r.width()).clamp(0., 1.))
            .unwrap_or(value)
    } else {
        value
    };
    let y = r.center().y;
    block(
        ui,
        rect(r.left(), y - 2., r.width(), 4.),
        2,
        Color32::from_gray(69),
    );
    if v > 0. {
        block(ui, rect(r.left(), y - 2., r.width() * v, 4.), 2, LILAC);
    }
    if response.hovered() || active {
        ui.painter()
            .circle_filled(pos2(r.left() + r.width() * v, y), 5., WHITE);
    }
    (response.drag_stopped() || response.clicked()).then(|| {
        response
            .interact_pointer_pos()
            .map(|p| ((p.x - r.left()) / r.width()).clamp(0., 1.))
            .unwrap_or(v)
    })
}
fn vinyl(ui: &Ui, r: Rect) {
    let p = ui.painter_at(r.shrink(1.));
    let c = pos2(r.right() - 148., r.center().y + 26.);
    for (rad, col) in [
        (172., 0x352b50),
        (151., 0x493968),
        (132., 0x8062b3),
        (125., 0x14121e),
    ] {
        p.circle_filled(
            c,
            rad,
            Color32::from_rgb((col >> 16) as u8, (col >> 8) as u8, col as u8),
        );
    }
    for i in 0..16 {
        p.circle_stroke(
            c,
            56. + i as f32 * 4.,
            Stroke::new(1_f32, Color32::from_rgb(53, 47, 70)),
        );
    }
    p.circle_filled(c, 49., LILAC);
    p.circle_filled(c, 9., BG);
    for i in 0..42 {
        let x = c.x - 222. + i as f32 * 8.;
        let h = 6. + (i as f32 * 0.23).sin().abs() * ((i as f32 * 1.62).sin().abs() * 26. + 11.);
        let y = c.y - 68.;
        p.rect_filled(
            rect(x, y - h, 4., h * 2.),
            2,
            if i % 7 == 0 { WHITE } else { MINT },
        );
    }
}
impl App {
    pub fn window(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let w = r.width();
                let y = r.height() - 96.;
                self.sidebar(ui, y);
                self.content(ui, w, y);
                self.transport(ui, w, y);
                let notice = if self.path.is_none() {
                    Some(
                        "Biblioteca inaccesible. Los cambios de esta sesión no se guardarán."
                            .to_string(),
                    )
                } else if self.loading.is_some() {
                    Some(format!("Importando música…  {}", self.added))
                } else if let Some((s, t)) = &self.message {
                    if t.elapsed() < Duration::from_secs(4) {
                        ctx.request_repaint_after(
                            Duration::from_secs(4).saturating_sub(t.elapsed()),
                        );
                        Some(s.clone())
                    } else {
                        self.message = None;
                        self.now.error.clone()
                    }
                } else {
                    self.now.error.clone()
                };
                if let Some(s) = notice {
                    let box_rect = rect(w / 2. - 235., y - 54., 470., 42.);
                    block(ui, box_rect, 12, SELECT);
                    center(ui, box_rect.center(), &s, 14., WHITE);
                }
            });
        self.dialog(ctx);
    }
    fn sidebar(&mut self, ui: &mut Ui, bottom: f32) {
        block(ui, rect(0., 0., 204., bottom), 0, SIDE);
        Image::new(&self.logo).paint_at(ui, rect(20., 22., 38., 38.));
        title(ui, 66., 41., "Nextbox", 23., WHITE, 125.);
        for (i, (page, icon, label)) in [
            (Page::Library, ic::MUSIC_NOTES, "Mi música"),
            (Page::Likes, ic::HEART, "Favoritas"),
            (Page::History, ic::CLOCK_COUNTER_CLOCKWISE, "Recientes"),
            (Page::Queue, ic::QUEUE, "A continuación"),
        ]
        .iter()
        .enumerate()
        {
            let r = rect(12., 84. + i as f32 * 44., 180., 40.);
            let res = hit(ui, r, Sense::click());
            let active = self.page == *page;
            let col = if active { LILAC } else { DIM };
            if active || res.hovered() {
                block(ui, r, 10, if active { SELECT } else { TILE });
            }
            center(ui, r.left_center() + vec2(22., 0.), icon, 20., col);
            title(
                ui,
                54.,
                r.center().y,
                label,
                15.,
                if res.hovered() { WHITE } else { col },
                136.,
            );
            if res.clicked() {
                self.go(*page)
            }
        }
        block(ui, rect(21., 275., 162., 1.), 0, LINE);
        text(ui, 24., 305., "PLAYLISTS", 12., DIM);
        if button(
            ui,
            rect(152., 288., 34., 34.),
            ic::PLUS,
            "Nueva playlist",
            LILAC,
        ) {
            self.new_list = Some(String::new());
        }
        let mut list =
            ui.new_child(UiBuilder::new().max_rect(rect(12., 329., 180., bottom - 395.)));
        ScrollArea::vertical()
            .drag_to_scroll(false)
            .id_salt("playlists")
            .show(&mut list, |ui| {
                if self.db.lists.is_empty()
                    && pill(
                        ui,
                        rect(16., 332., 168., 36.),
                        ic::PLUS,
                        "Crear playlist",
                        false,
                    )
                {
                    self.new_list = Some(String::new());
                }
                for i in 0..self.db.lists.len() {
                    let (r, res) = ui.allocate_exact_size(vec2(172., 34.), Sense::click());
                    let selected = self.page == Page::List(i);
                    if selected || res.hovered() {
                        block(ui, r, 9, TILE)
                    }
                    let c = if selected { LILAC } else { DIM };
                    center(ui, r.left_center() + vec2(21., 0.), ic::PLAYLIST, 18., c);
                    title(
                        ui,
                        r.left() + 41.,
                        r.center().y,
                        &self.db.lists[i].name,
                        14.,
                        c,
                        126.,
                    );
                    if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.go(Page::List(i));
                    }
                }
            });
        let r = rect(14., bottom - 56., 176., 39.);
        let res = hit(ui, r, Sense::click());
        if self.db.game || res.hovered() {
            block(ui, r, 10, TILE);
        }
        let c = if self.db.game { MINT } else { DIM };
        center(
            ui,
            r.left_center() + vec2(20., 0.),
            ic::GAME_CONTROLLER,
            22.,
            c,
        );
        text(ui, 54., r.center().y, "Modo juego", 14., c);
        block(
            ui,
            rect(148., r.center().y - 8., 30., 16.),
            9,
            if self.db.game { MINT } else { LINE },
        );
        ui.painter().circle_filled(
            pos2(if self.db.game { 170. } else { 156. }, r.center().y),
            6.,
            WHITE,
        );
        if res
            .on_hover_text("Usar el volumen guardado para jugar")
            .clicked()
        {
            self.db.game = !self.db.game;
            self.adjust()
        }
    }
    fn content(&mut self, ui: &mut Ui, w: f32, bottom: f32) {
        let x = 234.;
        let end = w - 30.;
        let width = end - x;
        let search = rect(x, 22., (width - 300.).min(454.), 40.);
        block(ui, search, 20, TILE);
        center(
            ui,
            search.left_center() + vec2(22., 0.),
            ic::MAGNIFYING_GLASS,
            19.,
            DIM,
        );
        let res = ui.put(
            rect(x + 41., 30., search.width() - 76., 26.),
            TextEdit::singleline(&mut self.query)
                .id_salt("search")
                .hint_text("Buscar canción, artista o álbum")
                .font(FontId::proportional(14.))
                .frame(false),
        );
        if res.changed() {
            self.filter();
        }
        if !self.query.is_empty()
            && button(
                ui,
                rect(search.right() - 35., 26., 31., 31.),
                ic::X,
                "Borrar búsqueda",
                DIM,
            )
        {
            self.query.clear();
            self.filter();
        }
        if pill(
            ui,
            rect(end - 280., 23., 132., 38.),
            ic::FOLDER_PLUS,
            "Carpeta",
            false,
        ) {
            self.pick(ui.ctx(), true)
        }
        if pill(
            ui,
            rect(end - 138., 23., 138., 38.),
            ic::PLUS,
            "Añadir música",
            true,
        ) {
            self.pick(ui.ctx(), false)
        }
        if self.db.tracks.is_empty() && self.page == Page::Library {
            let hero = rect(x, 94., width, (bottom - 166.).min(352.));
            block(ui, hero, 22, Color32::from_rgb(33, 28, 49));
            vinyl(ui, hero);
            let y = hero.center().y;
            text(ui, x + 30., y - 87., "NEXTBOX   /   WINDOWS", 12., MINT);
            title(ui, x + 30., y - 42., "Tu música", 35., WHITE, 270.);
            text(
                ui,
                x + 30.,
                y + 3.,
                "Arrastra aquí tus canciones",
                16.,
                WHITE,
            );
            text(
                ui,
                x + 30.,
                y + 26.,
                "o elige una carpeta de tu PC.",
                16.,
                WHITE,
            );
            if pill(
                ui,
                rect(x + 30., y + 64., 174., 42.),
                ic::FOLDER_OPEN,
                "Elegir carpeta",
                true,
            ) {
                self.pick(ui.ctx(), true)
            }
            text(
                ui,
                x + 4.,
                hero.bottom() + 32.,
                "MP3    ·    FLAC    ·    WAV    ·    OGG    ·    M4A    ·    AAC    ·    AIFF",
                13.,
                DIM,
            );
            return;
        }
        let label = match self.page {
            Page::Library => "Mi música",
            Page::Likes => "Favoritas",
            Page::Queue => "A continuación",
            Page::History => "Recientes",
            Page::List(i) => &self.db.lists[i].name,
        };
        title(ui, x, 120., label, 31., WHITE, width - 255.);
        let count = self.visible.len();
        text(
            ui,
            x,
            155.,
            &if count == 1 {
                "1 canción".to_owned()
            } else {
                format!("{count} canciones")
            },
            14.,
            DIM,
        );
        if count > 0 {
            if pill(
                ui,
                rect(end - 239., 111., 112., 39.),
                ic::SHUFFLE,
                "Mezclar",
                false,
            ) {
                self.play(0, true)
            }
            if pill(
                ui,
                rect(end - 117., 111., 117., 39.),
                ic::PLAY,
                "Escuchar",
                true,
            ) {
                self.play(0, false)
            }
        } else {
            let s = if !self.query.is_empty() {
                "No se encontraron coincidencias."
            } else {
                match self.page {
                    Page::Likes => "Marca una canción con el corazón para guardarla aquí.",
                    Page::Queue => "Reproduce una canción para iniciar la cola.",
                    Page::List(_) => "Usa el botón de lista junto a una canción para añadirla.",
                    _ => "Aquí aparecerá la música que escuches.",
                }
            };
            center(ui, pos2(x + width / 2., bottom / 2. + 60.), s, 16., DIM);
            return;
        }
        let album_x = x + width * 0.52;
        text(ui, x + 6., 200., "#", 12., DIM);
        text(ui, x + 48., 200., "CANCIÓN", 12., DIM);
        text(ui, album_x, 200., "ÁLBUM", 12., DIM);
        center(ui, pos2(end - 118., 200.), ic::CLOCK, 17., DIM);
        block(ui, rect(x, 219., width, 1.), 0, LINE);
        let mut list = ui.new_child(UiBuilder::new().max_rect(rect(x, 226., width, bottom - 232.)));
        list.spacing_mut().item_spacing.y = 2.;
        let mut play = None;
        let mut like = None;
        let mut add = None;
        ScrollArea::vertical()
            .drag_to_scroll(false)
            .id_salt(("songs", self.page, &self.query))
            .auto_shrink([false, false])
            .show_rows(&mut list, 58., count, |ui, range| {
                for i in range {
                    let id = self.visible[i];
                    let track = &self.db.tracks[id];
                    let (r, _) = ui.allocate_exact_size(vec2(width, 58.), Sense::hover());
                    let y = r.center().y;
                    let active = self.now.id == Some(id);
                    ui.push_id(("track", i, id), |ui| {
                        let click = hit(ui, rect(x, r.top(), width - 86., 58.), Sense::click());
                        if active || click.hovered() {
                            block(ui, r, 10, if active { SELECT } else { SIDE });
                        }
                        let c = if active { LILAC } else { WHITE };
                        if click.hovered() || active {
                            center(
                                ui,
                                pos2(x + 19., y),
                                if active && self.now.playing {
                                    ic::WAVEFORM
                                } else {
                                    ic::PLAY
                                },
                                20.,
                                c,
                            );
                        } else {
                            center(ui, pos2(x + 19., y), &(i + 1).to_string(), 13., DIM);
                        }
                        title(
                            ui,
                            x + 48.,
                            y - 10.,
                            &track.title,
                            15.,
                            c,
                            album_x - x - 65.,
                        );
                        title(
                            ui,
                            x + 48.,
                            y + 10.,
                            &track.artist,
                            13.,
                            DIM,
                            album_x - x - 65.,
                        );
                        title(
                            ui,
                            album_x,
                            y,
                            if track.album.is_empty() {
                                "—"
                            } else {
                                &track.album
                            },
                            14.,
                            DIM,
                            end - album_x - 159.,
                        );
                        center(
                            ui,
                            pos2(end - 118., y),
                            &if track.seconds == 0 {
                                "—".into()
                            } else {
                                clock(track.seconds)
                            },
                            13.,
                            DIM,
                        );
                        if click.clicked() {
                            play = Some(i);
                        }
                        if button(
                            ui,
                            rect(end - 85., y - 18., 36., 36.),
                            ic::HEART,
                            "Favoritas",
                            if self.db.likes.contains(&id) {
                                LILAC
                            } else {
                                DIM
                            },
                        ) {
                            like = Some(id);
                        }
                        if button(
                            ui,
                            rect(end - 45., y - 18., 36., 36.),
                            ic::LIST_PLUS,
                            "Editar playlists",
                            DIM,
                        ) {
                            add = Some(id);
                        }
                    });
                }
            });
        if let Some(i) = play {
            self.play(i, false)
        }
        if let Some(i) = like {
            self.like(i)
        }
        if add.is_some() {
            self.adding = add;
        }
    }
    fn transport(&mut self, ui: &mut Ui, w: f32, y: f32) {
        block(ui, rect(0., y, w, 96.), 0, SIDE);
        block(ui, rect(0., y, w, 1.), 0, LINE);
        let cover = rect(20., y + 18., 60., 60.);
        if let Some(img) = &self.art {
            Image::new(img).corner_radius(10).paint_at(ui, cover);
        } else {
            block(ui, cover, 10, SELECT);
            center(ui, cover.center(), ic::VINYL_RECORD, 34., LILAC);
        }
        let mid = w / 2.;
        let len = (w - 528.).min(560.);
        let left = mid - len / 2.;
        let right = mid + len / 2.;
        let song = self.now.id.map(|id| &self.db.tracks[id]);
        title(
            ui,
            93.,
            y + 38.,
            song.map_or("Nextbox", |t| t.title.as_str()),
            15.,
            WHITE,
            left - 110.,
        );
        title(
            ui,
            93.,
            y + 59.,
            song.map_or("Sin reproducción", |t| t.artist.as_str()),
            13.,
            DIM,
            left - 110.,
        );
        if button(
            ui,
            rect(mid - 108., y + 17., 36., 36.),
            ic::SHUFFLE,
            "Mezclar esta vista",
            DIM,
        ) {
            self.play(0, true)
        }
        if button(
            ui,
            rect(mid - 68., y + 17., 36., 36.),
            ic::SKIP_BACK,
            "Anterior",
            WHITE,
        ) {
            self.engine.send(Command::Prev)
        }
        ui.painter().circle_filled(pos2(mid, y + 35.), 22., LILAC);
        if button(
            ui,
            rect(mid - 21., y + 14., 42., 42.),
            if self.now.playing {
                ic::PAUSE
            } else {
                ic::PLAY
            },
            "Reproducir o pausar · Espacio",
            BG,
        ) {
            self.toggle()
        }
        if button(
            ui,
            rect(mid + 32., y + 17., 36., 36.),
            ic::SKIP_FORWARD,
            "Siguiente",
            WHITE,
        ) {
            self.engine.send(Command::Next)
        }
        if button(
            ui,
            rect(mid + 72., y + 17., 36., 36.),
            if self.repeat == Repeat::One {
                ic::REPEAT_ONCE
            } else {
                ic::REPEAT
            },
            match self.repeat {
                Repeat::Off => "Repetición desactivada",
                Repeat::All => "Repetir cola",
                Repeat::One => "Repetir canción",
            },
            if self.repeat == Repeat::Off {
                DIM
            } else {
                LILAC
            },
        ) {
            self.repeat = self.repeat.next();
            self.engine.send(Command::Repeat(self.repeat));
        }
        let duration = if self.now.duration > 0. {
            self.now.duration
        } else {
            self.now
                .id
                .map_or(0., |id| self.db.tracks[id].seconds as f32)
        };
        center(
            ui,
            pos2(left + 19., y + 73.),
            &clock(self.now.pos as u64),
            12.,
            DIM,
        );
        center(
            ui,
            pos2(right - 19., y + 73.),
            &clock(duration as u64),
            12.,
            DIM,
        );
        if let Some(v) = slider(
            ui,
            rect(left + 47., y + 62., len - 94., 22.),
            (self.now.pos / duration.max(1.)).min(1.),
        ) {
            if duration > 0. {
                self.engine.send(Command::Seek(v * duration));
            }
        }
        if button(
            ui,
            rect(w - 237., y + 30., 36., 36.),
            ic::QUEUE,
            "A continuación",
            if self.page == Page::Queue { LILAC } else { DIM },
        ) {
            self.go(Page::Queue)
        }
        if button(
            ui,
            rect(w - 192., y + 30., 36., 36.),
            if self.muted || self.db.volume() == 0. {
                ic::SPEAKER_X
            } else {
                ic::SPEAKER_HIGH
            },
            "Silenciar o activar",
            WHITE,
        ) {
            self.muted = !self.muted;
            self.adjust()
        }
        let volume = if self.muted { 0. } else { self.db.volume() };
        if let Some(v) = slider(ui, rect(w - 148., y + 37., 84., 22.), volume) {
            self.muted = false;
            self.db.volumes[self.db.game as usize] = v;
            self.adjust();
        }
        center(
            ui,
            pos2(w - 35., y + 48.),
            &format!("{:.0}%", volume * 100.),
            13.,
            if self.db.game { MINT } else { DIM },
        );
    }
    fn dialog(&mut self, ctx: &Context) {
        if self.new_list.is_none() && self.adding.is_none() {
            return;
        }
        let mut close = false;
        let res = Modal::new("playlist_editor".into())
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(22)
                    .corner_radius(18),
            )
            .show(ctx, |ui| {
                ui.set_width(314.);
                ui.spacing_mut().item_spacing.y = 12.;
                if let Some(name) = &mut self.new_list {
                    ui.heading("Nueva playlist");
                    let resp = ui.add_sized(
                        [312., 32.],
                        TextEdit::singleline(name)
                            .char_limit(64)
                            .hint_text("Nombre"),
                    );
                    resp.request_focus();
                    let accept = ui.button("Crear playlist").clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter));
                    if accept {
                        if let Some(i) = self.db.add_list(name) {
                            if let Some(id) = self.adding {
                                self.db.lists[i].ids.push(id);
                            } else {
                                self.go(Page::List(i));
                            }
                            self.changed();
                            close = true;
                        } else {
                            ui.colored_label(LILAC, "Elige un nombre nuevo.");
                        }
                    }
                } else if let Some(id) = self.adding {
                    ui.heading("Guardar en playlists");
                    ui.label(&self.db.tracks[id].title);
                    ScrollArea::vertical()
                        .drag_to_scroll(false)
                        .max_height(230.)
                        .show(ui, |ui| {
                            for i in 0..self.db.lists.len() {
                                let list = &mut self.db.lists[i];
                                let mut has = list.ids.contains(&id);
                                if ui.checkbox(&mut has, &list.name).changed() {
                                    if has {
                                        list.ids.push(id)
                                    } else {
                                        list.ids.retain(|x| *x != id);
                                    }
                                    self.changed();
                                    self.filter();
                                }
                            }
                        });
                    if ui.button("+  Nueva playlist").clicked() {
                        self.new_list = Some(String::new());
                    }
                }
                if ui.button("Cerrar").clicked() {
                    close = true;
                }
            });
        if close || res.should_close() {
            self.new_list = None;
            self.adding = None;
        }
    }
}
