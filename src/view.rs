use super::*;
use crate::glass::{bubble, Tone};
use egui_phosphor::regular as ic;
use std::sync::Arc;
const BG: Color32 = Color32::from_rgb(14, 17, 30);
const SIDE: Color32 = Color32::from_rgba_premultiplied(15, 18, 31, 222);
const TILE: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
const WHITE: Color32 = Color32::WHITE;
const DIM: Color32 = Color32::from_rgba_premultiplied(190, 190, 190, 190);
const AQUA: Color32 = Color32::from_rgb(71, 238, 212);
const MINT: Color32 = Color32::from_rgb(43, 217, 194);
const SELECT: Color32 = Color32::from_rgba_premultiplied(42, 42, 42, 42);
const LINE: Color32 = Color32::from_rgba_premultiplied(44, 44, 44, 44);
pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "regular".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/DMSans_400Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "bold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/DMSans_700Bold.ttf"
        ))),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "regular".into());
    for family in ["heading", "strong", "display"] {
        let mut names = fonts.families[&FontFamily::Proportional].clone();
        names.insert(0, "bold".into());
        if family == "display" {
            let file = std::env::var_os("WINDIR")
                .map(|p| PathBuf::from(p).join("Fonts/georgiab.ttf"))
                .unwrap_or_else(|| {
                    PathBuf::from(
                        "/usr/share/fonts/truetype/artifacts/bodoni-moda/BodoniModa_700Bold.ttf",
                    )
                });
            if let Ok(data) = std::fs::read(file) {
                fonts
                    .font_data
                    .insert("serif".into(), Arc::new(FontData::from_owned(data)));
                names.insert(0, "serif".into());
            }
        }
        fonts
            .families
            .insert(FontFamily::Name(family.into()), names);
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    fonts.font_data.insert(
        "filled".into(),
        egui_phosphor::Variant::Fill.font_data().into(),
    );
    fonts
        .families
        .insert(FontFamily::Name("filled".into()), vec!["filled".into()]);
    ctx.set_fonts(fonts);
    let mut style = Style {
        visuals: Visuals::dark(),
        ..Default::default()
    };
    style.visuals.window_fill = Color32::from_rgba_premultiplied(17, 21, 35, 235);
    style.visuals.window_stroke = Stroke::new(1., glass::white(96));
    style.visuals.widgets.inactive.bg_fill = TILE;
    style.visuals.widgets.inactive.weak_bg_fill = TILE;
    style.visuals.widgets.noninteractive.fg_stroke.color = WHITE;
    style.visuals.widgets.inactive.fg_stroke.color = WHITE;
    style.visuals.extreme_bg_color = Color32::from_black_alpha(56);
    style.visuals.selection.bg_fill = SELECT;
    style.visuals.selection.stroke = Stroke::new(1_f32, AQUA);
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
        if size <= 13.5 {
            FontId::proportional(size)
        } else {
            FontId::new(size, FontFamily::Name("heading".into()))
        },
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
        block(ui, r, 20, glass::white(20));
    }
    if [ic::SKIP_FORWARD, ic::SKIP_BACK, ic::PLAY, ic::PAUSE].contains(&icon) {
        glyph(
            ui,
            r.center(),
            icon,
            if res.is_pointer_button_down_on() {
                16.
            } else {
                20.
            },
            c,
        );
    } else {
        center(
            ui,
            r.center(),
            icon,
            if res.is_pointer_button_down_on() {
                18.
            } else {
                21.
            },
            c,
        );
    }
    res.on_hover_text(desc).clicked()
}
fn pill(ui: &mut Ui, r: Rect, icon: &str, s: &str, primary: bool) -> bool {
    let res = hit(ui, r, Sense::click());
    let c = if primary { BG } else { WHITE };
    if primary {
        mint_button(ui, r, res.hovered());
    } else {
        bubble(ui, r, res.hovered());
    }
    if primary {
        glyph(ui, r.left_center() + vec2(22., 0.), icon, 18., c);
    } else {
        center(ui, r.left_center() + vec2(22., 0.), icon, 18., c);
    }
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
        glass::white(65),
    );
    if v > 0. {
        block(ui, rect(r.left(), y - 2., r.width() * v, 4.), 2, WHITE);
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
impl App {
    pub fn window(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let w = r.width();
                let y = r.height() - 108.;
                let layout = if self.page != Page::Online {
                    1
                } else if self.scene.all || self.online.feed != catalog::Feed::Home {
                    2
                } else {
                    0
                };
                self.scene.paint(ui, &self.db, layout);
                self.sidebar(ui, y);
                if self.page == Page::Online {
                    self.discover(ui, w, y)
                } else {
                    self.content(ui, w, y);
                }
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
                    block(ui, box_rect, 20, SIDE);
                    center(ui, box_rect.center(), &s, 14., WHITE);
                }
            });
        self.dialog(ctx);
        self.options(ctx);
    }
    fn sidebar(&mut self, ui: &mut Ui, bottom: f32) {
        Image::new(&self.logo).paint_at(ui, rect(38., 35., 33., 33.));
        title(ui, 79., 51., "Nextbox", 23., WHITE, 121.);
        let rhythm = ((bottom - 254.) / 5.).clamp(35., 48.);
        for (i, (page, icon, label)) in [
            (Page::Online, ic::COMPASS, "Descubre"),
            (Page::Library, ic::MUSIC_NOTES, "Mi música"),
            (Page::Likes, ic::HEART, "Favoritas"),
            (Page::History, ic::CLOCK_COUNTER_CLOCKWISE, "Recientes"),
            (Page::Queue, ic::QUEUE, "A continuación"),
        ]
        .iter()
        .enumerate()
        {
            let r = rect(27., 87. + i as f32 * rhythm, 176., rhythm - 4.);
            let res = hit(ui, r, Sense::click());
            let active = self.page == *page;
            let col = if active { AQUA } else { DIM };
            if active || res.hovered() {
                bubble(ui, r, active);
            }
            if active {
                glyph(ui, r.left_center() + vec2(22., 0.), icon, 22., col);
            } else {
                center(ui, r.left_center() + vec2(22., 0.), icon, 21., col);
            }
            title(
                ui,
                70.,
                r.center().y,
                label,
                15.,
                if res.hovered() { WHITE } else { col },
                129.,
            );
            if res.clicked() {
                self.go(*page);
                if *page == Page::Online {
                    self.home();
                }
            }
        }
        let sep = 96. + rhythm * 5.;
        block(ui, rect(40., sep, 150., 1.), 0, LINE);
        title(ui, 42., sep + 27., "PLAYLISTS", 11., DIM, 112.);
        if button(
            ui,
            rect(161., sep + 10., 34., 34.),
            ic::PLUS,
            "Nueva playlist",
            AQUA,
        ) {
            self.new_list = Some(String::new());
        }
        let mut list = ui.new_child(UiBuilder::new().max_rect(rect(
            29.,
            sep + 48.,
            170.,
            (bottom - sep - 124.).max(36.),
        )));
        ScrollArea::vertical()
            .drag_to_scroll(false)
            .id_salt("playlists")
            .show(&mut list, |ui| {
                if self.db.lists.is_empty()
                    && pill(
                        ui,
                        rect(35., sep + 48., 160., 35.),
                        ic::PLUS,
                        "Crear playlist",
                        false,
                    )
                {
                    self.new_list = Some(String::new());
                }
                for i in 0..self.db.lists.len() {
                    let (r, res) = ui.allocate_exact_size(vec2(163., 33.), Sense::click());
                    let selected = self.page == Page::List(i);
                    if selected || res.hovered() {
                        block(ui, r, 9, TILE)
                    }
                    let c = if selected { AQUA } else { DIM };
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
        let r = rect(26., bottom - 65., 137., 38.);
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
        text(ui, 64., r.center().y, "Juego", 14., c);
        block(
            ui,
            rect(118., r.center().y - 8., 30., 16.),
            9,
            if self.db.game { MINT } else { LINE },
        );
        ui.painter().circle_filled(
            pos2(if self.db.game { 140. } else { 126. }, r.center().y),
            6.,
            WHITE,
        );
        if button(
            ui,
            rect(163., bottom - 65., 38., 38.),
            ic::SLIDERS_HORIZONTAL,
            "Apariencia",
            WHITE,
        ) {
            self.scene.settings = true;
        }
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
            let size = (hero.height() - 12.).min(width * 0.44);
            self.scene.vinyl(
                ui,
                Rect::from_center_size(pos2(end - size * 0.58, hero.center().y), vec2(size, size)),
            );
            let y = hero.center().y;
            text(ui, x + 30., y - 87., "BIBLIOTECA LOCAL", 12., MINT);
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
            Page::Online => "Descubre",
            Page::Library => "Mi música",
            Page::Likes => "Favoritas",
            Page::Queue => "A continuación",
            Page::History => "Recientes",
            Page::List(i) => &self.db.lists[i].name,
        };
        title(ui, x + 10., 114., label, 39., WHITE, width - 255.);
        let count = self.visible.len();
        text(
            ui,
            x + 12.,
            151.,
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
        let x = x + 12.;
        let width = width - 12.;
        let album_x = x + width * 0.54;
        text(ui, x + 6., 200., "#", 12., DIM);
        text(ui, x + 88., 200., "CANCIÓN", 12., DIM);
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
                let ids = &self.visible[range.clone()];
                if self.thumbnails.planned != ids {
                    self.thumbnails.plan(&self.db, ids);
                }

                for i in range {
                    let id = self.visible[i];
                    let track = &self.db.tracks[id];
                    let (r, _) = ui.allocate_exact_size(vec2(width, 58.), Sense::hover());
                    let y = r.center().y;
                    let active = self.now.id == Some(id);
                    ui.push_id(("track", i, id), |ui| {
                        let click = hit(ui, rect(x, r.top(), width - 86., 58.), Sense::click());
                        if active || click.hovered() {
                            block(ui, r, 10, if active { SELECT } else { TILE });
                        }
                        let c = if active { AQUA } else { WHITE };
                        let cover = rect(x + 38., y - 20., 40., 40.);
                        if let Some(tex) = self
                            .cache
                            .items
                            .get(&id)
                            .or_else(|| self.thumbnails.items.get(&id))
                            .and_then(|a| a.texture.as_ref())
                        {
                            Image::new(tex).corner_radius(8).paint_at(ui, cover);
                        } else {
                            block(ui, cover, 8, TILE);
                            center(ui, cover.center(), ic::MUSIC_NOTE, 21., DIM);
                        }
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
                            x + 88.,
                            y - 10.,
                            &track.title,
                            15.,
                            c,
                            album_x - x - 98.,
                        );
                        title(
                            ui,
                            x + 88.,
                            y + 10.,
                            &track.artist,
                            13.,
                            DIM,
                            album_x - x - 98.,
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
                            if self.db.likes.contains(&id) {
                                "♥"
                            } else {
                                ic::HEART
                            },
                            "Favoritas",
                            if self.db.likes.contains(&id) {
                                AQUA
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
        if self.now.id.is_none() && self.page == Page::Online && !self.online.songs.is_empty() {
            self.online_bar(ui, w, y);
            return;
        }
        let cover = rect(34., y + 18., 58., 58.);
        if self.now.id.is_some()
            && hit(ui, rect(16., y + 10., 225., 76.), Sense::click())
                .on_hover_text("Abrir reproductor · F11")
                .clicked()
        {
            self.gallery.open = true;
        }
        if let Some(img) = &self.art {
            Image::new(img).corner_radius(10).paint_at(ui, cover);
        } else {
            block(ui, cover, 10, SELECT);
            center(ui, cover.center(), ic::VINYL_RECORD, 34., AQUA);
        }
        let mid = w / 2.;
        let len = (w - 528.).min(560.);
        let left = mid - len / 2.;
        let right = mid + len / 2.;
        let song = self.now.id.map(|id| &self.db.tracks[id]);
        title(
            ui,
            104.,
            y + 38.,
            song.map_or("Nextbox", |t| t.title.as_str()),
            15.,
            WHITE,
            left - 108.,
        );
        title(
            ui,
            104.,
            y + 59.,
            song.map_or("Sin reproducción", |t| t.artist.as_str()),
            13.,
            DIM,
            left - 108.,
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
        mint_button(ui, rect(mid - 22., y + 13., 44., 44.), false);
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
                AQUA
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
            if self.page == Page::Queue { AQUA } else { DIM },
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
        if let Some(v) = slider(ui, rect(w - 155., y + 37., 84., 22.), volume) {
            self.muted = false;
            self.db.volumes[self.db.game as usize] = v;
            self.adjust();
        }
        center(
            ui,
            pos2(w - 50., y + 48.),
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
                    .corner_radius(26),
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
                            ui.colored_label(AQUA, "Elige un nombre nuevo.");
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

impl App {
    pub fn open_music(&mut self, url: String) {
        if self.now.playing {
            self.engine.send(Command::Toggle);
        }
        self.online.web = Some(url)
    }
    pub fn web_header(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(SIDE))
            .show(ctx, |ui| {
                if pill(
                    ui,
                    rect(12., 10., 143., 40.),
                    ic::ARROW_LEFT,
                    "Nextbox",
                    false,
                ) {
                    self.online.web = None;
                }
                title(ui, 177., 30., "YouTube Music", 18., WHITE, 190.);
                #[cfg(windows)]
                if pill(
                    ui,
                    rect(ui.max_rect().width() - 223., 10., 211., 40.),
                    ic::ARROW_SQUARE_OUT,
                    "Abrir en navegador",
                    false,
                ) {
                    if let Some(url) = self.online.web.take() {
                        crate::desktop::external(&url)
                    }
                }
            });
    }
    fn options(&mut self, ctx: &Context) {
        if !self.scene.settings {
            return;
        }
        let mut close = false;
        let mut changed = false;
        let res = Modal::new("style".into())
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(25)
                    .corner_radius(26),
            )
            .show(ctx, |ui| {
                ui.set_width(336.);
                ui.spacing_mut().item_spacing.y = 14.;
                ui.horizontal(|ui| {
                    ui.heading("Apariencia");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Listo").clicked() {
                            close = true;
                        }
                    });
                });
                ui.label("Color del cristal");
                ui.horizontal(|ui| {
                    for (tone, name, color) in [
                        (Tone::Mint, "Menta", MINT),
                        (Tone::Lagoon, "Azul", Color32::from_rgb(100, 159, 255)),
                        (Tone::Cherry, "Cereza", Color32::from_rgb(244, 85, 125)),
                        (Tone::Graphite, "Grafito", Color32::from_gray(148)),
                    ] {
                        let (r, res) = ui.allocate_exact_size(vec2(76., 76.), Sense::click());
                        let p = r.center() - vec2(0., 11.);
                        ui.painter().circle_filled(p, 19., color);
                        if self.db.tone == tone {
                            ui.painter().circle_stroke(p, 23., Stroke::new(1.5, WHITE));
                            glyph(ui, p, ic::CHECK, 18., BG);
                        }
                        center(ui, p + vec2(0., 41.), name, 13., WHITE);
                        if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.db.tone = tone;
                            changed = true;
                        }
                    }
                });
                let mut amount = 100 - self.db.density.min(100);
                ui.label(format!("Transparencia   {amount} %"));
                ui.spacing_mut().slider_width = 328.;
                if ui
                    .add(Slider::new(&mut amount, 0..=100).show_value(false))
                    .changed()
                {
                    self.db.density = 100 - amount;
                    changed = true;
                }
                changed |= ui
                    .checkbox(&mut self.db.classic, "Reproductor en crema clásico")
                    .changed();
            });
        if close || res.should_close() {
            self.scene.settings = false;
        }
        if changed {
            self.changed();
            ctx.request_repaint();
        }
    }
    fn feed(&mut self, f: catalog::Feed) {
        self.scene.focus = 0;
        self.scene.shelf = 0;
        self.scene.all = false;
        self.scene.focus_at = 0.;
        self.online.request(f);
    }
    fn home(&mut self) {
        self.online.input.clear();
        self.scene.all = false;
        if self.online.feed != catalog::Feed::Home {
            self.feed(catalog::Feed::Home)
        }
    }
    fn select_feature(&mut self, ctx: &Context, step: isize) {
        let len = self.online.songs.len();
        if len == 0 {
            return;
        }
        self.scene.focus = (self.scene.focus as isize + step).rem_euclid(len as isize) as usize;
        self.scene.focus_at = ctx.input(|i| i.time);
        ctx.request_repaint();
    }
    fn online_bar(&mut self, ui: &mut Ui, w: f32, y: f32) {
        let Some(song) = self.online.songs.get(self.scene.focus).cloned() else {
            return;
        };
        let art = rect(34., y + 18., 58., 58.);
        picture(ui, art, self.online.pics.get(&song.id), 18);
        let mid = w * 0.5;
        title(ui, 106., y + 36., &song.name, 16., WHITE, mid - 230.);
        text(ui, 106., y + 59., "YouTube Music", 13., DIM);
        if hit(ui, rect(34., y + 11., mid - 154., 74.), Sense::click())
            .on_hover_text("Abrir en YouTube Music")
            .clicked()
        {
            self.open_music(song.url());
        }
        let cy = y + 47.;
        for (d, icon, tip) in [
            (-1, ic::SKIP_BACK, "Portada anterior"),
            (1, ic::SKIP_FORWARD, "Portada siguiente"),
        ] {
            if button(
                ui,
                rect(mid + 66. * d as f32 - 21., cy - 21., 42., 42.),
                icon,
                tip,
                WHITE,
            ) {
                self.select_feature(ui.ctx(), d);
            }
        }
        let play = rect(mid - 26., cy - 26., 52., 52.);
        let res = hit(ui, play, Sense::click());
        mint_button(ui, play, res.hovered());
        glyph(ui, play.center() + vec2(1., 0.), ic::PLAY, 23., BG);
        if res.on_hover_text("Escuchar en YouTube Music").clicked() {
            self.open_music(song.url());
        }
        if pill(
            ui,
            rect(w - 231., cy - 20., 137., 40.),
            ic::RADIO,
            "Crear radio",
            false,
        ) {
            self.feed(catalog::Feed::Radio(song.id, song.name));
        }
        if button(
            ui,
            rect(w - 80., cy - 20., 40., 40.),
            ic::ARROW_SQUARE_OUT,
            "Ver en YouTube Music",
            WHITE,
        ) {
            self.open_music(self.online.feed.url());
        }
    }
    fn discover(&mut self, ui: &mut Ui, w: f32, bottom: f32) {
        use catalog::Feed;
        if !self.online.started {
            self.feed(Feed::Home)
        }
        let x = 244.;
        let span = w - x - 30.;
        let search = rect(x, 22., (w - 248. - 318.).min(478.), 44.);
        center(
            ui,
            search.left_center() + vec2(25., 0.),
            ic::MAGNIFYING_GLASS,
            21.,
            WHITE,
        );
        let input = ui.put(
            search.shrink2(vec2(46., 10.)),
            TextEdit::singleline(&mut self.online.input)
                .id_salt("music-search")
                .char_limit(140)
                .font(FontId::proportional(16.))
                .hint_text("Buscar canciones o artistas")
                .frame(false),
        );
        if !self.online.input.is_empty()
            && button(
                ui,
                rect(search.right() - 41., 26., 35., 35.),
                ic::X,
                "Limpiar",
                WHITE,
            )
        {
            self.home();
        }
        if button(ui, rect(x + 5., 24., 39., 39.), "", "Buscar", WHITE)
            || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
        {
            let q = self.online.input.trim().to_owned();
            if q.is_empty() {
                input.request_focus();
            } else {
                self.feed(Feed::Search(q))
            }
        }
        if pill(
            ui,
            rect(w - 284., 23., 151., 42.),
            ic::CHART_BAR,
            "Top Ecuador",
            self.online.feed == Feed::Charts,
        ) {
            self.online.input.clear();
            self.feed(Feed::Charts)
        }
        if circle(ui, pos2(w - 99., 44.), ic::ARROW_CLOCKWISE, "Actualizar") {
            self.feed(self.online.feed.clone())
        }
        if circle(ui, pos2(w - 46., 44.), ic::PALETTE, "Apariencia") {
            self.scene.settings = true
        }
        if self.online.songs.is_empty() {
            if self.online.failed {
                let cy = bottom * 0.5;
                title(ui, x, cy - 42., "No hay resultados", 32., WHITE, span);
                text(
                    ui,
                    x,
                    cy,
                    "Prueba otra búsqueda o revisa tu conexión.",
                    16.,
                    DIM,
                );
                if pill(
                    ui,
                    rect(x, cy + 36., 131., 43.),
                    ic::ARROW_CLOCKWISE,
                    "Reintentar",
                    true,
                ) {
                    self.feed(self.online.feed.clone())
                }
                if pill(
                    ui,
                    rect(x + 143., cy + 36., 212., 43.),
                    ic::ARROW_SQUARE_OUT,
                    "Abrir YouTube Music",
                    false,
                ) {
                    self.open_music(self.online.feed.url())
                }
            } else {
                let cy = bottom * 0.46;
                title(ui, x, cy - 16., "Buscando música…", 30., WHITE, span);
                for i in 0..4 {
                    block(
                        ui,
                        rect(
                            x + i as f32 * (span + 14.) / 4.,
                            cy + 50.,
                            (span - 42.) / 4.,
                            (bottom - cy - 80.).min(span / 4.),
                        ),
                        19,
                        TILE,
                    );
                }
            }
            return;
        }
        self.scene.focus = self.scene.focus.min(self.online.songs.len() - 1);
        let home = self.online.feed == Feed::Home && !self.scene.all;
        if home {
            let height = bottom - 80.;
            let side = (height * 0.30).min(218.);
            let cols = (((span + 18.) / (side + 18.)).ceil() as usize).clamp(4, 9);
            let gap = if cols > 6 { 14. } else { 18. };
            let size = ((span + gap) / cols as f32 - gap).min(side);
            let row = bottom - size - 78.;
            self.feature(ui, x, span, rect(x, 82., span, row - 152.));
            let y = row - 34.;
            title(ui, x, y, "Para ti", 26., WHITE, span - 245.);
            if pill(
                ui,
                rect(w - 247., y - 18., 117., 36.),
                ic::SQUARES_FOUR,
                "Ver todo",
                false,
            ) {
                self.scene.all = true;
            }
            let count = self.online.songs.len().saturating_sub(1);
            let last = count.saturating_sub(cols);
            if button(
                ui,
                rect(w - 111., y - 18., 36., 36.),
                ic::CARET_LEFT,
                "Atrás",
                WHITE,
            ) {
                self.scene.shelf = self.scene.shelf.checked_sub(cols).unwrap_or(last);
            }
            if button(
                ui,
                rect(w - 65., y - 18., 36., 36.),
                ic::CARET_RIGHT,
                "Más música",
                WHITE,
            ) {
                self.scene.shelf = if self.scene.shelf >= last {
                    0
                } else {
                    (self.scene.shelf + cols).min(last)
                };
            }
            self.scene.shelf = self.scene.shelf.min(last);
            for i in 0..cols.min(count) {
                let mut idx = self.scene.shelf + i;
                if idx >= self.scene.focus {
                    idx += 1;
                }
                let r = rect(
                    x + i as f32 * ((span - size) / (cols - 1) as f32),
                    row,
                    size,
                    size,
                );
                if let Some(action) = self.tile(ui, idx, r) {
                    self.tile_action(idx, action);
                    break;
                }
            }
        } else {
            if circle(ui, pos2(x + 21., 114.), ic::ARROW_LEFT, "Volver a Descubre") {
                self.home();
            }
            title(
                ui,
                x + 59.,
                114.,
                &if self.scene.all {
                    "Para ti".into()
                } else {
                    self.online.feed.title()
                },
                29.,
                WHITE,
                span - 60.,
            );
            let cols = ((span / 170.) as usize).clamp(3, 8);
            let cell = (span - 10.) / cols as f32;
            let side = cell - 17.;
            let mut grid =
                ui.new_child(UiBuilder::new().max_rect(rect(x, 159., span, bottom - 175.)));
            let mut action = None;
            ScrollArea::vertical()
                .drag_to_scroll(false)
                .id_salt(("songs-online", self.online.feed.title()))
                .show_rows(
                    &mut grid,
                    side + 73.,
                    self.online.songs.len().div_ceil(cols),
                    |ui, range| {
                        for row in range {
                            let (r, _) = ui
                                .allocate_exact_size(vec2(span - 14., side + 73.), Sense::hover());
                            for i in 0..cols {
                                let idx = row * cols + i;
                                let img = Rect::from_min_size(
                                    r.min + vec2(i as f32 * cell, 0.),
                                    vec2(side, side),
                                );
                                if let Some(a) = self.tile(ui, idx, img) {
                                    action = Some((idx, a))
                                }
                            }
                        }
                    },
                );
            if let Some((idx, a)) = action {
                self.tile_action(idx, a);
            }
        }
    }
    fn tile(&self, ui: &mut Ui, i: usize, r: Rect) -> Option<bool> {
        let song = self.online.songs.get(i)?;
        let res = ui
            .interact(
                r,
                ui.make_persistent_id(("cover", &song.id)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let hover = res.hovered();
        let art = if hover { r.translate(vec2(0., -4.)) } else { r };
        picture(ui, art, self.online.pics.get(&song.id), 15);
        if hover {
            let play = rect(art.right() - 50., art.bottom() - 50., 40., 40.);
            mint_button(ui, play, false);
            glyph(ui, play.center(), ic::PLAY, 18., BG);
        }
        let y = r.bottom();
        title(
            ui,
            r.left() + 1.,
            y + 20.,
            &song.name,
            15.,
            WHITE,
            r.width() - 29.,
        );
        title(
            ui,
            r.left() + 1.,
            y + 41.,
            &song.artist,
            13.,
            DIM,
            r.width() - 11.,
        );
        if button(
            ui,
            rect(r.right() - 27., y + 5., 31., 31.),
            ic::RADIO,
            "Canciones similares",
            DIM,
        ) {
            return Some(true);
        }
        res.on_hover_text(format!("{} · {}", song.name, song.artist))
            .clicked()
            .then_some(false)
    }
    fn tile_action(&mut self, idx: usize, radio: bool) {
        let song = &self.online.songs[idx];
        if radio {
            self.feed(catalog::Feed::Radio(song.id.clone(), song.name.clone()));
        } else {
            self.scene.focus = idx;
            self.open_music(song.url());
        }
    }
    fn feature(&mut self, ui: &mut Ui, x: f32, span: f32, r: Rect) {
        let song = self.online.songs[self.scene.focus].clone();
        let cy = r.center().y;
        let h = r.height().max(145.);
        let size = (h - 12.).clamp(136., (span * 0.31).max(136.));
        let compact = h < 207.;
        let dy = if compact { 37. } else { 51. };
        let at = ui.input(|i| i.time) - self.scene.focus_at;
        let slide = if self.scene.focus_at > 0. && (0.0..0.38).contains(&at) {
            ui.ctx().request_repaint();
            (1. - at as f32 / 0.38).powi(3)
        } else {
            0.
        };
        let art = rect(
            x + span * 0.937 - size * 1.37 + slide * 35.,
            cy - size / 2.,
            size,
            size,
        );
        let record = art
            .shrink(size * 0.014)
            .translate(vec2(size * (0.435 - 0.30 * slide), 0.));
        self.scene.vinyl(ui, record);
        let width = (art.left() - x - 39. - slide * 35.).max(218.);
        let by = cy - 1.75 * dy;
        glyph(ui, pos2(x + 11., by), ic::WAVEFORM, 21., AQUA);
        title(ui, x + 29., by, "DESTACADA", 12., AQUA, width - 31.);
        let font = (width * 1.56 / (song.name.chars().count().max(1) as f32)).clamp(
            if compact { 25. } else { 31. },
            if compact { 41. } else { 66. },
        );
        title(ui, x - 1., cy - 0.73 * dy, &song.name, font, WHITE, width);
        title(
            ui,
            x + 1.,
            cy + 0.28 * dy,
            &song.artist,
            if compact { 16. } else { 20. },
            DIM,
            width,
        );
        let play = rect(
            x,
            cy + 1.39 * dy - 20.,
            148.,
            if compact { 38. } else { 46. },
        );
        let listen = pill(ui, play, ic::PLAY, "Reproducir", true);
        let radio = circle(
            ui,
            play.right_center() + vec2(36., 0.),
            ic::RADIO,
            "Crear radio",
        );
        picture(ui, art, self.online.pics.get(&song.id), 18);
        let cover =
            hit(ui, art.union(record), Sense::click()).on_hover_text("Abrir en YouTube Music");
        if listen || cover.clicked() {
            self.open_music(song.url());
        }
        if radio {
            self.feed(catalog::Feed::Radio(song.id, song.name));
            return;
        }
        for i in 0..self.online.songs.len().min(5) {
            let p = pos2(x + span - 4., cy + (i as f32 - 2.) * 18.);
            let active = i == self.scene.focus % 5;
            let h = if active { 14. } else { 6. };
            block(
                ui,
                Rect::from_center_size(p, vec2(6., h)),
                3,
                if active { AQUA } else { glass::white(100) },
            );
            if hit(
                ui,
                Rect::from_center_size(p, vec2(24., 18.)),
                Sense::click(),
            )
            .clicked()
            {
                self.select_feature(ui.ctx(), i as isize - (self.scene.focus % 5) as isize);
            }
        }
    }
}
pub fn glyph(ui: &Ui, pos: Pos2, icon: &str, size: f32, color: Color32) {
    ui.painter().text(
        pos,
        Align2::CENTER_CENTER,
        icon,
        FontId::new(size, FontFamily::Name("filled".into())),
        color,
    );
}
fn circle(ui: &mut Ui, p: Pos2, icon: &str, tip: &str) -> bool {
    let r = Rect::from_center_size(p, vec2(42., 42.));
    let res = hit(ui, r, Sense::click());
    bubble(ui, r, res.hovered());
    center(
        ui,
        p,
        icon,
        if res.is_pointer_button_down_on() {
            18.
        } else {
            22.
        },
        WHITE,
    );
    res.on_hover_text(tip).clicked()
}
fn mint_button(ui: &Ui, r: Rect, hover: bool) {
    let rad = (r.height() / 2.) as u8;
    for k in [5., 2.] {
        ui.painter().rect_filled(
            r.expand(k),
            rad + k as u8,
            Color32::from_rgba_premultiplied(1, 13, 12, 16),
        );
    }
    block(
        ui,
        r,
        rad,
        if hover {
            Color32::from_rgb(126, 253, 234)
        } else {
            MINT
        },
    );
    ui.painter().rect_stroke(
        r,
        rad,
        Stroke::new(1., glass::white(150)),
        StrokeKind::Inside,
    );
    let mut p = ui.painter_at(r.with_max_y(r.center().y));
    p.set_opacity(0.10);
    p.rect_filled(r.shrink(2.), rad.saturating_sub(2), WHITE);
}
fn picture(ui: &Ui, r: Rect, img: Option<&TextureHandle>, radius: u8) {
    if let Some(img) = img {
        block(
            ui,
            r.translate(vec2(0., 4.)).expand(2.),
            radius + 2,
            Color32::from_black_alpha(32),
        );
        Image::new(img).corner_radius(radius).paint_at(ui, r);
    } else {
        block(ui, r, radius, TILE);
        center(
            ui,
            r.center(),
            ic::MUSIC_NOTES,
            (r.width() * 0.2).min(41.),
            DIM,
        );
    }
    ui.painter().rect_stroke(
        r,
        radius,
        Stroke::new(1., glass::white(46)),
        StrokeKind::Inside,
    );
}
