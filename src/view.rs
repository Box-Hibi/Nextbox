use super::*;
use crate::glass::Tone;
use catalog::Feed;
use egui_phosphor::regular as ic;
use std::sync::Arc;
const BG: Color32 = Color32::BLACK;
const PANEL: Color32 = Color32::from_gray(18);
const SIDE: Color32 = Color32::from_gray(39);
const TILE: Color32 = Color32::from_gray(45);
const WHITE: Color32 = Color32::WHITE;
const DIM: Color32 = Color32::from_gray(179);
const GREEN: Color32 = Color32::from_rgb(30, 215, 96);
const SELECT: Color32 = Color32::from_gray(65);
const MINT: Color32 = Color32::from_rgb(43, 217, 194);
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
    style.visuals.window_fill = SIDE;
    style.visuals.window_stroke = Stroke::new(1., glass::white(20));
    style.visuals.widgets.inactive.bg_fill = TILE;
    style.visuals.widgets.inactive.weak_bg_fill = TILE;
    style.visuals.widgets.noninteractive.fg_stroke.color = WHITE;
    style.visuals.widgets.inactive.fg_stroke.color = WHITE;
    style.visuals.extreme_bg_color = Color32::from_black_alpha(56);
    style.visuals.selection.bg_fill = SELECT;
    style.visuals.selection.stroke = Stroke::new(1_f32, GREEN);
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
fn quantity(n: usize) -> String {
    if n == 1 {
        "1 canción".into()
    } else {
        format!("{n} canciones")
    }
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
        block(
            ui,
            rect(r.left(), y - 2., r.width() * v, 4.),
            2,
            if active || response.hovered() {
                GREEN
            } else {
                WHITE
            },
        );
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
pub fn glyph(ui: &Ui, pos: Pos2, icon: &str, size: f32, color: Color32) {
    ui.painter().text(
        pos,
        Align2::CENTER_CENTER,
        icon,
        FontId::new(size, FontFamily::Name("filled".into())),
        color,
    );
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
        Stroke::new(1., glass::white(12)),
        StrokeKind::Inside,
    );
}

fn panel(ui: &mut Ui, r: Rect) -> Ui {
    let mut child = ui.new_child(UiBuilder::new().max_rect(r));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.y = 0.;
    child
}
fn wash(ui: &Ui, r: Rect, a: Color32, b: Color32) {
    let mut mesh = Mesh::default();
    for (p, c) in [
        (r.left_top(), a),
        (r.right_top(), a),
        (r.left_bottom(), b),
        (r.right_bottom(), b),
    ] {
        mesh.colored_vertex(p, c)
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(mesh);
}
fn backdrop(ui: &Ui, r: Rect, c: Color32) {
    block(ui, r, 8, PANEL);
    let end = r.top() + r.height().min(345.);
    block(ui, r.with_max_y(r.top() + 20.), 8, c);
    wash(ui, r.with_min_y(r.top() + 9.).with_max_y(end), c, PANEL);
}
fn btn(ui: &mut Ui, x: f32, y: f32, icon: &str, label: &str, c: Color32) -> bool {
    let p = pos2(x, y);
    let res = hit(
        ui,
        Rect::from_center_size(p, vec2(30., 32.)),
        Sense::click(),
    );
    let col = if res.hovered() && c == DIM { WHITE } else { c };
    let size = if res.hovered() { 22. } else { 20. };
    if [
        ic::SKIP_FORWARD,
        ic::SKIP_BACK,
        ic::PLAY,
        ic::PAUSE,
        ic::CHECK_CIRCLE,
    ]
    .contains(&icon)
    {
        glyph(ui, p, icon, size, col)
    } else {
        center(ui, p, icon, size, col)
    }
    res.on_hover_text(label).clicked()
}
fn chip(ui: &mut Ui, r: Rect, label: &str, selected: bool) -> bool {
    let h = hit(ui, r, Sense::click());
    block(
        ui,
        r,
        18,
        if selected {
            WHITE
        } else {
            glass::white(if h.hovered() { 49 } else { 28 })
        },
    );
    center(
        ui,
        r.center(),
        label,
        14.,
        if selected { BG } else { WHITE },
    );
    h.clicked()
}
fn play_dot(ui: &Ui, p: Pos2, d: f32, paused: bool, c: Color32) {
    ui.painter().circle_filled(p, d / 2., c);
    glyph(
        ui,
        p + vec2(if paused { 1. } else { 0. }, 0.),
        if paused { ic::PLAY } else { ic::PAUSE },
        d * 0.56,
        BG,
    )
}
fn play_button(ui: &mut Ui, p: Pos2, d: f32, paused: bool, c: Color32) -> bool {
    let res = hit(
        ui,
        Rect::from_center_size(p, Vec2::splat(d)),
        Sense::click(),
    );
    play_dot(ui, p, if res.hovered() { d + 2. } else { d }, paused, c);
    res.on_hover_text(if paused { "Reproducir" } else { "Pausar" })
        .clicked()
}
fn field(ui: &mut Ui, r: Rect, q: &mut String, tip: &str, id: &str) -> Response {
    ui.put(
        r,
        TextEdit::singleline(q)
            .id_salt(id)
            .char_limit(140)
            .font(FontId::proportional(15.))
            .hint_text(RichText::new(tip).color(DIM))
            .frame(false),
    )
}
#[derive(Clone, PartialEq)]
struct Location(Page, Feed, bool);
#[derive(Copy, Clone, PartialEq, Eq)]
enum Action {
    Play,
    Next,
    Enqueue,
    Save,
    Playlist,
    Radio,
    Remove,
}
fn track_menu(res: &Response, radio: bool, remove: bool, saved: bool) -> Option<Action> {
    let mut action = res.clicked().then_some(Action::Play);
    res.context_menu(|ui| {
        ui.set_min_width(195.);
        ui.spacing_mut().item_spacing.y = 5.;
        for (item, label) in [
            (Action::Play, "Reproducir"),
            (Action::Next, "Reproducir después"),
            (Action::Enqueue, "Añadir al final de la cola"),
            (
                Action::Save,
                if saved {
                    "Quitar de Tus me gusta"
                } else {
                    "Guardar en Tus me gusta"
                },
            ),
            (Action::Playlist, "Guardar en playlist"),
            (Action::Radio, "Ir a la radio de la canción"),
            (Action::Remove, "Quitar de la cola"),
        ] {
            if (item == Action::Radio && !radio) || (item == Action::Remove && !remove) {
                continue;
            }
            if ui.button(label).clicked() {
                action = Some(item);
                ui.close_menu();
            }
        }
    });
    action
}

#[derive(Default)]
pub(super) struct Desktop {
    back: Vec<Location>,
    forward: Vec<Location>,
    sleep: Option<Instant>,
    all: bool,
    playlists: bool,
    alphabetical: bool,
    filter: String,
    find: bool,
    thumbs: Vec<Id>,
}
impl App {
    fn location(&self) -> Location {
        Location(self.page, self.online.feed.clone(), self.desk.all)
    }
    pub(super) fn navigate(&mut self, page: Page, feed: Option<Feed>) {
        let from = self.location();
        let to = Location(
            page,
            feed.unwrap_or_else(|| self.online.feed.clone()),
            false,
        );
        if from != to {
            self.desk.forward.clear();
            if self.desk.back.len() >= 64 {
                self.desk.back.remove(0);
            }
            self.desk.back.push(from);
        }
        self.restore(to);
    }
    fn restore(&mut self, Location(page, feed, all): Location) {
        self.desk.all = all;
        if page == Page::Online {
            self.online.input = if let Feed::Search(q) = &feed {
                q.clone()
            } else {
                String::new()
            };
            if self.online.feed != feed || !self.online.started {
                self.scene.focus = 0;
                self.online.request(feed);
            }
        }
        self.set_page(page)
    }
    fn step(&mut self, forward: bool) {
        let here = self.location();
        let next = if forward {
            self.desk.forward.pop()
        } else {
            self.desk.back.pop()
        };
        if let Some(next) = next {
            if forward {
                self.desk.back.push(here)
            } else {
                self.desk.forward.push(here)
            }
            self.restore(next);
        }
    }
    fn feed(&mut self, f: Feed) {
        self.navigate(Page::Online, Some(f))
    }
    fn texture(&self, id: Id) -> Option<&TextureHandle> {
        self.cache
            .items
            .get(&id)
            .and_then(|a| a.texture.as_ref())
            .or_else(|| self.online.pics.get(&self.db.remote.get(&id)?.id))
            .or_else(|| self.thumbnails.items.get(&id)?.texture.as_ref())
    }
    fn cover(&mut self, ui: &Ui, r: Rect, id: Id) {
        if self
            .cache
            .items
            .get(&id)
            .and_then(|a| a.texture.as_ref())
            .is_none()
            && !self
                .db
                .remote
                .get(&id)
                .is_some_and(|s| self.online.pics.contains_key(&s.id))
        {
            self.desk.thumbs.push(id);
        }
        picture(ui, r, self.texture(id), 5)
    }
    fn save_button(&mut self, ui: &mut Ui, p: Pos2, id: Id) {
        let saved = self.db.likes.contains(&id);
        if btn(
            ui,
            p.x,
            p.y,
            if saved {
                ic::CHECK_CIRCLE
            } else {
                ic::PLUS_CIRCLE
            },
            if saved {
                "Quitar de Tus me gusta"
            } else {
                "Guardar en Tus me gusta"
            },
            if saved { GREEN } else { DIM },
        ) {
            self.like(id)
        }
    }
    pub fn window(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let w = r.width();
                let y = r.height() - 84.;
                let wide = w >= 1080. && !self.db.hide_panel;
                let left = if self.db.compact {
                    72.
                } else {
                    (w * 0.193).clamp(216., 310.)
                };
                let right = if wide {
                    (w * 0.228).clamp(250., 356.) + 8.
                } else {
                    0.
                };
                self.desk.thumbs.clear();
                self.header(ui, w);
                self.sidebar(ui, rect(8., 64., left, y - 64.));
                let mid = rect(16. + left, 64., w - left - right - 24., y - 64.);
                if self.page == Page::Online {
                    self.discover(ui, mid)
                } else {
                    self.collection(ui, mid)
                }
                if wide {
                    self.details(ui, rect(w - right, 64., right - 8., y - 64.))
                }
                self.transport(ui, w, y);
                self.desk.thumbs.sort_unstable();
                self.desk.thumbs.dedup();
                if self.desk.thumbs != self.thumbnails.planned {
                    self.thumbnails.plan(&self.db, &self.desk.thumbs);
                }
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
                    let box_rect = rect(w / 2. - 318., y - 54., 636., 42.);
                    block(ui, box_rect, 20, SIDE);
                    title(
                        ui,
                        box_rect.left() + 18.,
                        box_rect.center().y,
                        &s,
                        14.,
                        WHITE,
                        600.,
                    );
                }
            });
        self.dialog(ctx);
        self.options(ctx);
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
                    .corner_radius(12),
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
                            ui.colored_label(GREEN, "Elige un nombre nuevo.");
                        }
                    }
                } else if let Some(id) = self.adding {
                    ui.heading("Guardar en playlists");
                    ui.label(&self.db.tracks[id].title);
                    ScrollArea::vertical()
                        .auto_shrink([false, true])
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
                    .corner_radius(12),
            )
            .show(ctx, |ui| {
                ui.set_width(336.);
                ui.spacing_mut().item_spacing.y = 10.;
                ui.horizontal(|ui| {
                    ui.heading("Ajustes de Nextbox");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Listo").clicked() {
                            close = true;
                        }
                    });
                });
                ui.label(RichText::new("Interfaz").strong().size(16.));
                changed |= ui
                    .checkbox(&mut self.db.reduce_motion, "Reducir movimiento")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.db.flat, "Barra de reproducción negra sin cristal")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.db.compact, "Biblioteca compacta")
                    .changed();
                ui.separator();
                ui.label(RichText::new("Liquid Glass").strong().size(16.));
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
                    .checkbox(&mut self.db.classic, "Reproductor ampliado en crema")
                    .changed();
                ui.separator();
                let now = Instant::now();
                let remaining = self.desk.sleep.and_then(|t| t.checked_duration_since(now));
                ui.label(
                    RichText::new(remaining.map_or("Temporizador de pausa".into(), |d| {
                        format!("Pausa en {} min", d.as_secs() / 60 + 1)
                    }))
                    .strong()
                    .size(16.),
                );
                ui.horizontal(|ui| {
                    for n in [0, 15, 30, 45, 60] {
                        let label = if n == 0 {
                            "Desactivar".to_string()
                        } else {
                            format!("{n} min")
                        };
                        if ui
                            .selectable_label(n == 0 && remaining.is_none(), label)
                            .clicked()
                        {
                            self.desk.sleep = (n != 0).then_some(now + Duration::from_secs(n * 60));
                            self.engine.send(Command::Sleep(self.desk.sleep));
                            ui.ctx().request_repaint();
                        }
                    }
                });
                if remaining.is_some() {
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                }
            });
        if close || res.should_close() {
            self.scene.settings = false;
        }
        if changed {
            self.changed();
            ctx.request_repaint();
        }
    }
}
impl App {
    fn header(&mut self, ui: &mut Ui, w: f32) {
        Image::new(&self.logo).paint_at(ui, rect(19., 13., 38., 38.));
        if hit(ui, rect(12., 8., 52., 48.), Sense::click())
            .on_hover_text("Nextbox · Inicio")
            .clicked()
        {
            self.feed(Feed::Home)
        }
        for (x, forward, icon, tip, enabled) in [
            (
                93.,
                false,
                ic::CARET_LEFT,
                "Atrás",
                !self.desk.back.is_empty(),
            ),
            (
                133.,
                true,
                ic::CARET_RIGHT,
                "Adelante",
                !self.desk.forward.is_empty(),
            ),
        ] {
            if btn(
                ui,
                x,
                32.,
                icon,
                tip,
                if enabled {
                    WHITE
                } else {
                    Color32::from_gray(96)
                },
            ) && enabled
            {
                self.step(forward)
            }
        }
        let width = (w - 398.).min(478.);
        let x = (w - width) * 0.5 + 23.;
        let h = pos2(x - 36., 32.);
        let home = hit(
            ui,
            Rect::from_center_size(h, Vec2::splat(48.)),
            Sense::click(),
        );
        ui.painter().circle_filled(
            h,
            24.,
            if home.hovered() {
                TILE
            } else {
                Color32::from_gray(31)
            },
        );
        if self.page == Page::Online && self.online.feed == Feed::Home {
            glyph(ui, h, ic::HOUSE, 25., WHITE)
        } else {
            center(ui, h, ic::HOUSE, 25., DIM)
        }
        if home.on_hover_text("Inicio").clicked() {
            self.feed(Feed::Home)
        }
        let area = rect(x, 8., width, 48.);
        block(
            ui,
            area,
            24,
            if ui.rect_contains_pointer(area) {
                SIDE
            } else {
                Color32::from_gray(31)
            },
        );
        if !self.db.flat {
            glass::bubble(ui, area, false);
        }
        let input = field(
            ui,
            rect(x + 50., 19., width - 108., 26.),
            &mut self.online.input,
            "¿Qué quieres reproducir?",
            "music-search",
        );
        if !self.scene.settings
            && self.new_list.is_none()
            && self.adding.is_none()
            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::K))
        {
            input.request_focus();
        }
        if input.has_focus() {
            ui.painter()
                .rect_stroke(area, 24, Stroke::new(2., WHITE), StrokeKind::Inside);
        }
        if btn(ui, x + 24., 32., ic::MAGNIFYING_GLASS, "Buscar", DIM)
            || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
        {
            let q = self.online.input.trim().to_string();
            if q.is_empty() {
                input.request_focus()
            } else {
                self.feed(Feed::Search(q))
            }
        }
        let end = area.right();
        block(
            ui,
            rect(end - 50., 20., 1., 24.),
            0,
            Color32::from_gray(117),
        );
        if self.online.input.is_empty() {
            if btn(ui, end - 25., 32., ic::COMPASS, "Explorar Top Ecuador", DIM) {
                self.feed(Feed::Charts)
            }
        } else if btn(ui, end - 25., 32., ic::X, "Borrar búsqueda", DIM) {
            self.feed(Feed::Home)
        }
        if btn(
            ui,
            w - 143.,
            32.,
            ic::FOLDER_PLUS,
            "Importar una carpeta",
            DIM,
        ) {
            self.pick(ui.ctx(), true)
        }
        if btn(
            ui,
            w - 99.,
            32.,
            ic::GAME_CONTROLLER,
            "Modo juego · volumen independiente",
            if self.db.game { GREEN } else { DIM },
        ) {
            self.db.game = !self.db.game;
            self.adjust();
        }
        ui.painter()
            .circle_filled(pos2(w - 44., 32.), 22., Color32::from_gray(32));
        if btn(
            ui,
            w - 44.,
            32.,
            ic::GEAR_SIX,
            "Ajustes y temporizador",
            WHITE,
        ) {
            self.scene.settings = true
        }
    }
    fn emblem(&mut self, ui: &Ui, page: Page, r: Rect) {
        let (c, icon) = match page {
            Page::Likes => (Color32::from_rgb(83, 29, 222), ic::HEART),
            Page::Library => (Color32::from_rgb(0, 97, 74), ic::FOLDER),
            Page::History => (Color32::from_rgb(57, 48, 96), ic::CLOCK_COUNTER_CLOCKWISE),
            Page::Queue => (TILE, ic::QUEUE),
            Page::List(i) => {
                let ids: Vec<_> = self.db.lists[i].ids.iter().copied().take(4).collect();
                if let Some(&id) = ids.first() {
                    if ids.len() == 4 {
                        let d = r.width() / 2.;
                        for (i, &id) in ids.iter().enumerate() {
                            self.desk.thumbs.push(id);
                            picture(
                                ui,
                                rect(
                                    r.left() + (i % 2) as f32 * d,
                                    r.top() + (i / 2) as f32 * d,
                                    d,
                                    d,
                                ),
                                self.texture(id),
                                1,
                            );
                        }
                    } else {
                        self.cover(ui, r, id)
                    }
                    return;
                }
                (TILE, ic::MUSIC_NOTES)
            }
            _ => return,
        };
        block(ui, r, 5, c);
        if page == Page::Likes {
            let mut mesh = Mesh::default();
            for (p, col) in [
                (r.left_top(), c),
                (r.right_top(), Color32::from_rgb(114, 85, 225)),
                (r.left_bottom(), Color32::from_rgb(136, 121, 231)),
                (r.right_bottom(), Color32::from_rgb(181, 225, 218)),
            ] {
                mesh.colored_vertex(p, col)
            }
            mesh.add_triangle(0, 1, 3);
            mesh.add_triangle(0, 3, 2);
            ui.painter().add(mesh);
        }
        glyph(
            ui,
            r.center(),
            icon,
            r.width() * 0.46,
            if page == Page::Library { GREEN } else { WHITE },
        );
    }
    fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        block(ui, r, 8, PANEL);
        let x = r.left();
        let end = r.right();
        let small = self.db.compact;
        if btn(
            ui,
            x + if small { 36. } else { 28. },
            94.,
            ic::BOOKS,
            "Expandir o contraer biblioteca",
            WHITE,
        ) {
            self.db.compact = !small;
            self.changed();
        }
        if !small {
            title(
                ui,
                x + 50.,
                94.,
                "Tu biblioteca",
                16.,
                WHITE,
                r.width() - 94.,
            );
        }
        let add = pos2(
            if small { x + 36. } else { end - 30. },
            if small { 136. } else { 94. },
        );
        ui.painter().circle_filled(add, 16., Color32::from_gray(31));
        if btn(ui, add.x, add.y, ic::PLUS, "Crear playlist", DIM) {
            self.new_list = Some(String::new())
        }
        if !small {
            if chip(
                ui,
                rect(x + 16., 123., 84., 32.),
                "Playlists",
                self.desk.playlists,
            ) {
                self.desk.playlists = !self.desk.playlists
            }
            if chip(
                ui,
                rect(x + 107., 123., 92., 32.),
                "Archivos",
                self.page == Page::Library,
            ) {
                self.go(Page::Library)
            }
            if btn(
                ui,
                x + 28.,
                181.,
                if self.desk.find {
                    ic::X
                } else {
                    ic::MAGNIFYING_GLASS
                },
                "Buscar en tu biblioteca",
                DIM,
            ) {
                self.desk.find = !self.desk.find;
                self.desk.filter.clear();
            }
            if self.desk.find {
                field(
                    ui,
                    rect(x + 46., 169., r.width() - 58., 26.),
                    &mut self.desk.filter,
                    "Buscar playlist",
                    "playlist-filter",
                );
            } else {
                text(
                    ui,
                    end - 108.,
                    181.,
                    if self.desk.alphabetical {
                        "Nombre"
                    } else {
                        "Recientes"
                    },
                    13.,
                    DIM,
                );
                center(ui, pos2(end - 28., 181.), ic::LIST, 19., DIM);
                if hit(ui, rect(end - 114., 164., 102., 34.), Sense::click()).clicked() {
                    self.desk.alphabetical = !self.desk.alphabetical
                }
            }
        }
        let mut items = vec![(
            Page::Likes,
            "Tus me gusta".to_string(),
            format!("Playlist · {}", quantity(self.db.likes.len())),
        )];
        if !self.desk.playlists || small {
            items.push((
                Page::History,
                "Historial".into(),
                "Escuchado recientemente".into(),
            ));
            items.push((
                Page::Library,
                "Archivos locales".into(),
                quantity(self.db.tracks.len() - self.db.remote.len()),
            ));
        }
        let mut lists: Vec<_> = self
            .db
            .lists
            .iter()
            .enumerate()
            .rev()
            .map(|(i, l)| {
                (
                    Page::List(i),
                    l.name.clone(),
                    format!("Playlist · {}", quantity(l.ids.len())),
                )
            })
            .collect();
        if self.desk.alphabetical {
            lists.sort_by_cached_key(|it| it.1.to_lowercase());
        }
        items.extend(lists);
        let q = self.desk.filter.trim().to_lowercase();
        if !q.is_empty() && !small {
            items.retain(|it| it.1.to_lowercase().contains(&q));
        }
        let mut list = panel(ui, r.shrink(6.).with_min_y(if small { 161. } else { 202. }));
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .id_salt("side")
            .drag_to_scroll(false)
            .show_rows(&mut list, 64., items.len(), |ui, range| {
                for i in range {
                    let (page, name, kind) = &items[i];
                    let (area, _) =
                        ui.allocate_exact_size(vec2(r.width() - 12., 64.), Sense::hover());
                    let res = hit(ui, area, Sense::click());
                    if res.hovered() || self.page == *page {
                        block(
                            ui,
                            area,
                            6,
                            glass::white(if res.hovered() { 29 } else { 18 }),
                        );
                    }
                    let y = area.center().y;
                    self.emblem(
                        ui,
                        *page,
                        rect(x + if small { 12. } else { 14. }, y - 24., 48., 48.),
                    );
                    if !small {
                        title(ui, x + 74., y - 10., name, 15., WHITE, r.width() - 90.);
                        let pin = *page == Page::Likes;
                        if pin {
                            glyph(ui, pos2(x + 81., y + 12.), ic::PUSH_PIN, 15., GREEN);
                        }
                        let start = if pin { 92. } else { 74. };
                        title(
                            ui,
                            x + start,
                            y + 12.,
                            kind,
                            13.,
                            DIM,
                            r.width() - start - 10.,
                        );
                    }
                    if res.on_hover_text(name).clicked() {
                        self.go(*page)
                    }
                }
            });
    }
    fn sync_queue(&mut self, id: Id) {
        self.engine.send(Command::Reorder(
            id,
            self.queue.iter().map(|&i| (i, self.db.input(i))).collect(),
        ));
        self.gallery.transition(&self.queue, None, id, 0.);
        self.cache.plan(&self.db, &self.gallery.neighbors);
        if self.page == Page::Queue {
            self.filter()
        }
    }
    fn edit_queue(&mut self, id: Id, action: Action) {
        let Some(current) = self.now.id else {
            self.queue = vec![id];
            self.start_queue(0);
            return;
        };
        if current == id {
            self.note("Esta canción ya está sonando.");
            return;
        }
        self.queue.retain(|&n| n != id);
        match action {
            Action::Next => {
                let idx = self
                    .queue
                    .iter()
                    .position(|&n| n == current)
                    .map_or(0, |k| k + 1);
                self.queue.insert(idx, id);
                self.note("La escucharás a continuación.");
            }
            Action::Remove => self.note("Canción retirada de la cola."),
            _ => {
                self.queue.push(id);
                self.note("Añadida al final de la cola.");
            }
        }
        self.sync_queue(current);
    }
    fn perform(&mut self, id: Id, action: Action) {
        match action {
            Action::Playlist => self.adding = Some(id),
            Action::Save => self.like(id),
            Action::Radio => {
                if let Some(s) = self.db.remote.get(&id) {
                    self.feed(Feed::Radio(s.id.clone(), s.name.clone()))
                }
            }
            Action::Play => {}
            _ => self.edit_queue(id, action),
        }
    }
    fn song_action(&mut self, i: usize, action: Action) {
        let Some(s) = self.online.songs.get(i) else {
            return;
        };
        match action {
            Action::Radio => self.feed(Feed::Radio(s.id.clone(), s.name.clone())),
            Action::Play => self.play_online(i),
            _ => {
                let id = self.db.register(s);
                self.changed();
                self.perform(id, action)
            }
        }
    }
    fn menu(&self, res: &Response, i: usize) -> Option<(usize, Action)> {
        let saved = self.db.likes.iter().any(|id| {
            self.db
                .remote
                .get(id)
                .is_some_and(|s| s.id == self.online.songs[i].id)
        });
        track_menu(res, true, false, saved).map(|a| (i, a))
    }
    fn song_card(&self, ui: &mut Ui, r: Rect, i: usize, short: bool) -> Option<(usize, Action)> {
        let song = &self.online.songs[i];
        let res = hit(ui, if short { r } else { r.expand(8.) }, Sense::click());
        let active = self
            .now
            .id
            .and_then(|id| self.db.remote.get(&id))
            .is_some_and(|s| s.id == song.id);
        let color = if active { GREEN } else { WHITE };
        let pic = self.online.pics.get(&song.id);
        let lift = glass::spring(
            ui.ctx(),
            res.id.with("lift"),
            if res.hovered() { 1. } else { 0. },
            self.db.reduce_motion || self.db.game,
        )
        .clamp(0., 1.05);
        if short {
            block(ui, r, 5, glass::white((28. + 33. * lift) as u8));
            picture(
                ui,
                Rect::from_min_size(r.min, Vec2::splat(r.height())),
                pic,
                4,
            );
            let x = r.left() + r.height() + 11.;
            title(
                ui,
                x,
                r.center().y,
                &song.name,
                14.,
                color,
                r.right() - x - if res.hovered() { 48. } else { 9. },
            );
            if lift > 0.03 {
                play_dot(
                    ui,
                    r.right_center() - vec2(23., 0.),
                    34. * lift,
                    true,
                    GREEN,
                );
            }
        } else {
            if lift > 0.03 {
                block(ui, r.expand(8.), 7, glass::white((18. * lift) as u8));
            }
            let art =
                Rect::from_min_size(r.min, Vec2::splat(r.width())).translate(vec2(0., -4. * lift));
            picture(ui, art, pic, 6);
            title(
                ui,
                r.left(),
                art.bottom() + 20.,
                &song.name,
                15.,
                color,
                r.width(),
            );
            title(
                ui,
                r.left(),
                art.bottom() + 41.,
                &song.artist,
                13.5,
                DIM,
                r.width(),
            );
            if lift > 0.03 {
                let dot = art.right_bottom() - vec2(30., 18. + 12. * lift);
                ui.painter().circle_filled(
                    dot + vec2(0., 4.),
                    22. * lift,
                    Color32::from_black_alpha(95),
                );
                play_dot(ui, dot, 44. * lift, true, GREEN);
            }
        }
        let choice = self.menu(&res, i);
        res.on_hover_text(format!(
            "{} · {}\nClic derecho para más opciones",
            song.name, song.artist
        ));
        choice
    }
    fn discover(&mut self, ui: &mut Ui, r: Rect) {
        if !self.online.started {
            self.feed(Feed::Home)
        }
        let home = self.online.feed == Feed::Home;
        let charts = self.online.feed == Feed::Charts;
        backdrop(
            ui,
            r,
            if home {
                Color32::from_rgb(70, 54, 132)
            } else if charts {
                Color32::from_rgb(10, 97, 80)
            } else {
                Color32::from_gray(35)
            },
        );
        let x = r.left() + 22.;
        let w = r.width() - 44.;
        let y = r.top() + 16.;
        if chip(ui, rect(x, y, 63., 32.), "Todo", home && !self.desk.all) {
            self.feed(Feed::Home)
        }
        if chip(
            ui,
            rect(x + 71., y, 86., 32.),
            "Canciones",
            home && self.desk.all,
        ) {
            self.feed(Feed::Home);
            self.desk.all = true;
        }
        if chip(ui, rect(x + 165., y, 112., 32.), "Top Ecuador", charts) {
            self.feed(Feed::Charts)
        }
        if chip(ui, rect(x + 285., y, 95., 32.), "Recientes", false) {
            self.go(Page::History);
            return;
        }
        if btn(
            ui,
            r.right() - 35.,
            y + 16.,
            ic::ARROW_CLOCKWISE,
            "Actualizar",
            WHITE,
        ) {
            self.online.request(self.online.feed.clone());
        }
        let count = self.online.songs.len();
        if count == 0 {
            let msg = if self.online.loading {
                "Cargando canciones…"
            } else if self.online.failed {
                "No se pudo conectar con el catálogo."
            } else {
                "No se encontraron canciones."
            };
            center(ui, r.center(), msg, 16., WHITE);
            if !self.online.loading
                && chip(
                    ui,
                    Rect::from_center_size(r.center() + vec2(0., 53.), vec2(160., 34.)),
                    "Volver a intentar",
                    true,
                )
            {
                self.online.request(self.online.feed.clone());
            }
            return;
        }
        self.scene.focus = self.scene.focus.min(count - 1);
        let mut pane = panel(ui, r.with_min_y(y + 46.));
        let mut action = None;
        let salt = (self.online.feed.title(), self.desk.all);
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .id_salt(salt)
            .drag_to_scroll(false)
            .show(&mut pane, |ui| {
                let mut top = ui.cursor().top() + 4.;
                let mut start = 0;
                let cols = ((w + 18.) / 167.).round().clamp(3., 8.) as usize;
                let size = (w + 18.) / cols as f32 - 18.;
                if home && !self.desk.all {
                    let short_cols = if w > 755. { 4 } else { 3 };
                    let width = (w + 8.) / short_cols as f32 - 8.;
                    let d = if w < 640. { 48. } else { 56. };
                    start = if count > short_cols * 2 + cols {
                        short_cols * 2
                    } else {
                        short_cols.min(count)
                    };
                    for i in 0..start {
                        let area = rect(
                            x + (i % short_cols) as f32 * (width + 8.),
                            top + (i / short_cols) as f32 * (d + 8.),
                            width,
                            d,
                        );
                        if ui.is_rect_visible(area) {
                            action = action.or_else(|| self.song_card(ui, area, i, true));
                        }
                    }
                    top += start.div_ceil(short_cols) as f32 * (d + 8.) + 31.;
                } else if matches!(self.online.feed, Feed::Search(_)) && count > 1 {
                    let span = (w * 0.41).min(365.);
                    let sx = x + span + 22.;
                    title(
                        ui,
                        x,
                        top + 18.,
                        "Resultado principal",
                        if span < 235. { 19. } else { 22. },
                        WHITE,
                        span,
                    );
                    title(ui, sx, top + 18., "Canciones", 22., WHITE, w - span - 22.);
                    let feature = rect(x, top + 45., span, 222.);
                    let res = hit(ui, feature, Sense::click());
                    block(
                        ui,
                        feature,
                        8,
                        if res.hovered() {
                            TILE
                        } else {
                            Color32::from_gray(28)
                        },
                    );
                    let s = &self.online.songs[0];
                    picture(
                        ui,
                        rect(x + 19., top + 64., 105., 105.),
                        self.online.pics.get(&s.id),
                        6,
                    );
                    title(ui, x + 19., top + 204., &s.name, 25., WHITE, span - 35.);
                    title(ui, x + 19., top + 236., &s.artist, 13.5, DIM, span - 35.);
                    if res.hovered() {
                        play_dot(ui, pos2(x + span - 38., top + 139.), 46., true, GREEN);
                    }
                    action = self.menu(&res, 0);
                    start = count.min(4);
                    for i in 0..start {
                        let y = top + 72. + i as f32 * 56.;
                        let item = rect(sx, y - 26., x + w - sx, 52.);
                        let s = &self.online.songs[i];
                        let res = hit(ui, item.with_max_x(x + w - 35.), Sense::click());
                        if res.hovered() {
                            block(ui, item, 5, glass::white(22));
                        }
                        picture(
                            ui,
                            rect(sx + 6., y - 20., 40., 40.),
                            self.online.pics.get(&s.id),
                            4,
                        );
                        title(
                            ui,
                            sx + 58.,
                            y - 9.,
                            &s.name,
                            14.,
                            WHITE,
                            item.width() - 98.,
                        );
                        title(
                            ui,
                            sx + 58.,
                            y + 10.,
                            &s.artist,
                            13.,
                            DIM,
                            item.width() - 98.,
                        );
                        action = action.or_else(|| self.menu(&res, i));
                        if btn(
                            ui,
                            x + w - 16.,
                            y,
                            ic::BROADCAST,
                            "Ir a la radio de la canción",
                            DIM,
                        ) {
                            action = Some((i, Action::Radio));
                        }
                    }
                    top += 307.;
                } else {
                    title(
                        ui,
                        x,
                        top + 22.,
                        &if home {
                            "Todas las canciones".into()
                        } else {
                            self.online.feed.title()
                        },
                        29.,
                        WHITE,
                        w,
                    );
                    top += 60.;
                }
                let mut row = 0;
                while start < count {
                    if home && !self.desk.all && row < 2 {
                        title(
                            ui,
                            x,
                            top,
                            if row == 0 {
                                "Para ti"
                            } else {
                                "Más para explorar"
                            },
                            24.,
                            WHITE,
                            w - 120.,
                        );
                        if row == 0 {
                            let a = rect(x + w - 97., top - 14., 97., 32.);
                            let h = hit(ui, a, Sense::click());
                            title(
                                ui,
                                a.left() + 7.,
                                top + 3.,
                                "Mostrar todo",
                                14.,
                                if h.hovered() { WHITE } else { DIM },
                                97.,
                            );
                            if h.clicked() {
                                self.desk.back.push(self.location());
                                self.desk.forward.clear();
                                self.desk.all = true;
                            }
                        }
                        top += 30.;
                    } else if row == 0 && matches!(self.online.feed, Feed::Search(_)) {
                        title(ui, x, top, "Más resultados", 23., WHITE, w);
                        top += 30.;
                    }
                    for j in 0..cols.min(count - start) {
                        let tile = rect(x + j as f32 * (size + 18.), top, size, size + 54.);
                        if ui.is_rect_visible(tile) {
                            action = action.or_else(|| self.song_card(ui, tile, start + j, false));
                        }
                    }
                    start += cols;
                    top += size
                        + if row == 0 && home && !self.desk.all {
                            92.
                        } else {
                            76.
                        };
                    row += 1;
                }
                ui.allocate_space(vec2(w, (top - ui.cursor().top()).max(1.)));
            });
        if let Some((i, act)) = action {
            self.song_action(i, act);
        }
    }
    fn collection(&mut self, ui: &mut Ui, r: Rect) {
        let (name, color) = match self.page {
            Page::Likes => ("Tus me gusta", Color32::from_rgb(80, 56, 153)),
            Page::Library => ("Archivos locales", Color32::from_rgb(22, 90, 75)),
            Page::History => ("Historial", Color32::from_rgb(59, 55, 101)),
            Page::List(i) => (
                self.db.lists[i].name.as_str(),
                Color32::from_rgb(128, 52, 62),
            ),
            _ => ("Cola de reproducción", Color32::from_gray(59)),
        };
        let name = name.to_string();
        backdrop(ui, r, color);
        let x = r.left() + 20.;
        let end = r.right() - 20.;
        let w = end - x;
        let d = ((r.height() - 275.) * 0.50).clamp(86., 158.);
        let top = r.top() + 20.;
        let y = top + d + 41.;
        self.emblem(ui, self.page, rect(x, top, d, d));
        let tx = x + d + 22.;
        text(
            ui,
            tx,
            top + d * 0.16,
            if matches!(self.page, Page::List(_) | Page::Likes) {
                "Playlist"
            } else {
                "Tu biblioteca"
            },
            13.,
            WHITE,
        );
        title(
            ui,
            tx,
            top + d * 0.53,
            &name,
            (d * 0.37).min((end - tx) / 8.).max(28.),
            WHITE,
            end - tx,
        );
        text(
            ui,
            tx,
            top + d - 11.,
            &format!("Nextbox  •  {}", quantity(self.visible.len())),
            14.,
            WHITE,
        );
        if play_button(ui, pos2(x + 24., y), 48., true, GREEN) {
            self.play(0, false)
        }
        if btn(ui, x + 81., y, ic::SHUFFLE, "Reproducción aleatoria", DIM) {
            self.play(0, true)
        }
        if self.page == Page::Library {
            if btn(ui, x + 122., y, ic::FILE_PLUS, "Añadir archivos", DIM) {
                self.pick(ui.ctx(), false)
            }
            if btn(ui, x + 162., y, ic::FOLDER_PLUS, "Añadir carpeta", DIM) {
                self.pick(ui.ctx(), true)
            }
        }
        let width = (w * 0.45).min(241.);
        block(
            ui,
            rect(end - width, y - 17., width, 34.),
            6,
            glass::white(17),
        );
        center(
            ui,
            pos2(end - width + 19., y),
            ic::MAGNIFYING_GLASS,
            18.,
            DIM,
        );
        if field(
            ui,
            rect(end - width + 35., y - 12., width - 44., 24.),
            &mut self.query,
            "Buscar en esta lista",
            "local-filter",
        )
        .changed()
        {
            self.filter();
        }
        let album = x + w * 0.52;
        let show_album = w >= 570.;
        text(ui, x + 12., y + 50., "#", 14., DIM);
        text(ui, x + 43., y + 50., "Título", 14., DIM);
        if show_album {
            text(ui, album, y + 50., "Álbum", 14., DIM);
        }
        center(ui, pos2(end - 68., y + 50.), ic::CLOCK, 17., DIM);
        block(ui, rect(x, y + 67., w, 1.), 0, glass::white(37));
        if self.visible.is_empty() {
            let msg = if !self.query.is_empty() {
                "No hay coincidencias."
            } else {
                match self.page {
                    Page::Library => "Arrastra música aquí o añade una carpeta.",
                    Page::Likes => "Usa el botón + de una canción para guardarla.",
                    Page::List(_) => "Usa el icono de lista para añadir canciones.",
                    _ => "Reproduce una canción para verla aquí.",
                }
            };
            center(
                ui,
                pos2(r.center().x, (y + 74. + r.bottom()) / 2.),
                msg,
                15.,
                DIM,
            );
            return;
        }
        let mut list = panel(ui, rect(x, y + 74., w, (r.bottom() - y - 74.).max(1.)));
        let mut select = None;
        let mut fav = None;
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .drag_to_scroll(false)
            .id_salt((self.page, &self.query))
            .show_rows(&mut list, 56., self.visible.len(), |ui, range| {
                for i in range {
                    let id = self.visible[i];
                    let (row, _) = ui.allocate_exact_size(vec2(w, 56.), Sense::hover());
                    let cy = row.center().y;
                    let res = hit(ui, row.with_max_x(end - 128.), Sense::click());
                    let current = self.now.id == Some(id);
                    if res.hovered() || current {
                        block(
                            ui,
                            row,
                            5,
                            glass::white(if res.hovered() { 25 } else { 12 }),
                        );
                    }
                    if res.hovered() {
                        glyph(ui, pos2(x + 16., cy), ic::PLAY, 17., WHITE)
                    } else if current && self.now.playing {
                        glyph(ui, pos2(x + 16., cy), ic::EQUALIZER, 19., GREEN)
                    } else {
                        center(ui, pos2(x + 16., cy), &(i + 1).to_string(), 14., DIM)
                    }
                    self.cover(ui, rect(x + 43., cy - 20., 40., 40.), id);
                    let t = &self.db.tracks[id];
                    let space = if show_album { album - 12. } else { end - 130. } - x - 96.;
                    title(
                        ui,
                        x + 96.,
                        cy - 10.,
                        &t.title,
                        15.,
                        if current { GREEN } else { WHITE },
                        space,
                    );
                    title(ui, x + 96., cy + 11., &t.artist, 13., DIM, space);
                    if show_album {
                        title(ui, album, cy, &t.album, 13., DIM, end - 135. - album);
                    }
                    center(
                        ui,
                        pos2(end - 68., cy),
                        &if t.seconds > 0 {
                            clock(t.seconds)
                        } else {
                            "—".into()
                        },
                        13.,
                        DIM,
                    );
                    let saved = self.db.likes.contains(&id);
                    if let Some(action) = track_menu(
                        &res,
                        self.db.remote.contains_key(&id),
                        self.page == Page::Queue && !current,
                        saved,
                    ) {
                        select = Some((i, action));
                    }
                    if btn(
                        ui,
                        end - 112.,
                        cy,
                        if saved {
                            ic::CHECK_CIRCLE
                        } else {
                            ic::PLUS_CIRCLE
                        },
                        "Tus me gusta",
                        if saved { GREEN } else { DIM },
                    ) {
                        fav = Some(id)
                    }
                    if btn(
                        ui,
                        end - 22.,
                        cy,
                        ic::LIST_PLUS,
                        "Añadir o quitar de playlists",
                        DIM,
                    ) {
                        self.adding = Some(id)
                    }
                }
            });
        if let Some((i, act)) = select {
            if act == Action::Play {
                self.play(i, false)
            } else {
                self.perform(self.visible[i], act)
            }
        }
        if let Some(id) = fav {
            self.like(id)
        }
    }
    fn details(&mut self, ui: &mut Ui, r: Rect) {
        block(ui, r, 8, PANEL);
        let mut pane = panel(ui, r.shrink(16.));
        let ui = &mut pane;
        let x = r.left() + 16.;
        let end = r.right() - 16.;
        let w = end - x;
        let active = self.now.id;
        let y = r.top() + 29.;
        title(
            ui,
            x,
            y,
            if active.is_some() {
                "En reproducción"
            } else {
                "Sugerencias"
            },
            16.,
            WHITE,
            w - 70.,
        );
        if active.is_some() && btn(ui, end - 47., y, ic::ARROWS_OUT_SIMPLE, "Ampliar", DIM) {
            self.gallery.open = true
        }
        if btn(ui, end - 12., y, ic::X, "Cerrar panel", DIM) {
            self.db.hide_panel = true;
            self.changed();
        }
        let focus = self.scene.focus;
        let side = w.min((r.height() - 234.).max(130.));
        let art = rect(x + (w - side) * 0.5, r.top() + 58., side, side);
        let cy = art.bottom() + 33.;
        let (name, artist) = if let Some(id) = active {
            self.cover(ui, art, id);
            let t = &self.db.tracks[id];
            (t.title.clone(), t.artist.clone())
        } else if let Some(s) = self.online.songs.get(focus) {
            picture(ui, art, self.online.pics.get(&s.id), 7);
            (s.name.clone(), s.artist.clone())
        } else {
            Image::new(&self.logo).paint_at(ui, art.shrink(side * 0.23));
            center(ui, pos2(r.center().x, cy), "Elige una canción", 16., DIM);
            return;
        };
        let cover = hit(ui, art, Sense::click());
        if cover.hovered() {
            play_dot(
                ui,
                art.right_bottom() - vec2(34., 34.),
                48.,
                !self.now.playing,
                GREEN,
            );
        }
        if cover.clicked() {
            if active.is_some() {
                self.toggle()
            } else {
                self.play_online(focus)
            }
        }
        title(ui, x, cy, &name, 22., WHITE, w - 40.);
        title(
            ui,
            x,
            cy + 25.,
            if self.now.loading {
                "Preparando audio…"
            } else {
                &artist
            },
            13.5,
            DIM,
            w - 35.,
        );
        if let Some(id) = active {
            self.save_button(ui, pos2(end - 13., cy + 9.), id)
        } else if btn(
            ui,
            end - 13.,
            cy + 10.,
            ic::PLUS_CIRCLE,
            "Guardar en Tus me gusta",
            DIM,
        ) {
            let id = self.db.register(&self.online.songs[focus]);
            self.like(id)
        }
        let top = cy + 60.;
        let group = rect(x, top, w, r.bottom() - top - 16.);
        block(ui, group, 9, Color32::from_gray(32));
        title(
            ui,
            x + 13.,
            top + 24.,
            if active.is_some() {
                "A continuación"
            } else {
                "Más canciones"
            },
            15.,
            WHITE,
            w - 84.,
        );
        if active.is_some() {
            if btn(
                ui,
                end - 24.,
                top + 24.,
                ic::QUEUE,
                "Abrir la cola completa",
                DIM,
            ) {
                self.go(Page::Queue)
            }
        } else {
            for (dx, delta, icon) in [(52., -1, ic::CARET_LEFT), (21., 1, ic::CARET_RIGHT)] {
                if btn(ui, end - dx, top + 24., icon, "Cambiar sugerencia", DIM)
                    && !self.online.songs.is_empty()
                {
                    self.scene.focus = (focus as isize + delta)
                        .rem_euclid(self.online.songs.len() as isize)
                        as usize;
                }
            }
        }
        let first = active
            .and_then(|id| self.queue.iter().position(|&i| i == id))
            .map_or(focus + 1, |k| k + 1);
        let count = if active.is_some() {
            self.queue.len()
        } else {
            self.online.songs.len()
        };
        if first >= count {
            center(
                ui,
                pos2(r.center().x, top + 70.),
                "Fin de la lista",
                14.,
                DIM,
            );
        }
        for j in 0..count.saturating_sub(first).min(4) {
            let i = first + j;
            let cy = top + 75. + j as f32 * 58.;
            if cy + 24. > group.bottom() {
                break;
            }
            let row = rect(x + 5., cy - 27., w - 10., 54.);
            let h = hit(ui, row, Sense::click());
            if h.hovered() {
                block(ui, row, 5, glass::white(24));
            }
            let tile = rect(x + 13., cy - 21., 42., 42.);
            let (name, artist) = if active.is_some() {
                let id = self.queue[i];
                self.cover(ui, tile, id);
                let t = &self.db.tracks[id];
                (&t.title, &t.artist)
            } else {
                let s = &self.online.songs[i];
                picture(ui, tile, self.online.pics.get(&s.id), 4);
                (&s.name, &s.artist)
            };
            title(ui, x + 66., cy - 9., name, 14., WHITE, w - 76.);
            title(ui, x + 66., cy + 11., artist, 13., DIM, w - 76.);
            if h.clicked() {
                if active.is_some() {
                    self.engine.send(Command::Jump(i))
                } else {
                    self.play_online(i)
                }
            }
        }
    }
    pub(super) fn mix_queue(&mut self) {
        if let Some(id) = self.now.id {
            if let Some(k) = self.queue.iter().position(|&i| i == id) {
                if k + 2 >= self.queue.len() {
                    self.note("No quedan suficientes canciones para mezclar.");
                    return;
                }
                fastrand::shuffle(&mut self.queue[k + 1..]);
                self.sync_queue(id);
                self.note("Se mezclaron las canciones siguientes.");
            }
        } else if self.page == Page::Online && !self.online.songs.is_empty() {
            self.queue = self
                .online
                .songs
                .iter()
                .map(|s| self.db.register(s))
                .collect();
            fastrand::shuffle(&mut self.queue);
            self.changed();
            self.start_queue(0)
        } else {
            self.play(0, true)
        }
    }
    fn skip(&mut self, step: isize) {
        if self.now.id.is_some() {
            self.engine.send(if step > 0 {
                Command::Next
            } else {
                Command::Prev
            })
        } else if self.page == Page::Online && !self.online.songs.is_empty() {
            self.scene.focus = (self.scene.focus as isize + step)
                .rem_euclid(self.online.songs.len() as isize)
                as usize;
        }
    }
    fn transport(&mut self, ui: &mut Ui, w: f32, y: f32) {
        if !self.db.flat {
            self.scene.dock(ui, &self.db, rect(0., y, w, 84.));
        }
        let mid = w / 2.;
        let cy = y + 42.;
        let span = (w - 530.).clamp(290., 635.);
        let left = mid - span / 2.;
        let r = rect(16., cy - 28., 56., 56.);
        if let Some(id) = self.now.id {
            picture(ui, r, self.art.as_ref().or_else(|| self.texture(id)), 5);
            if hit(ui, r, Sense::click())
                .on_hover_text("Ampliar reproductor · F11")
                .clicked()
            {
                self.gallery.open = true;
            }
            let t = &self.db.tracks[id];
            let width = left - 146.;
            title(ui, 86., cy - 9., &t.title, 15., WHITE, width);
            title(
                ui,
                86.,
                cy + 12.,
                if self.now.loading {
                    "Preparando audio…"
                } else {
                    &t.artist
                },
                13.,
                DIM,
                width,
            );
            let len = ui
                .painter()
                .layout_no_wrap(
                    t.title.clone(),
                    FontId::new(15., FontFamily::Name("heading".into())),
                    WHITE,
                )
                .size()
                .x;
            self.save_button(ui, pos2(109. + width.min(len), cy), id);
            if w >= 1010.
                && btn(
                    ui,
                    138. + width.min(len),
                    cy,
                    ic::LIST_PLUS,
                    "Guardar en playlist",
                    DIM,
                )
            {
                self.adding = Some(id)
            }
        } else if self.page == Page::Online {
            if let Some(s) = self.online.songs.get(self.scene.focus) {
                picture(ui, r, self.online.pics.get(&s.id), 5);
                title(ui, 86., cy - 9., &s.name, 15., WHITE, left - 100.);
                title(ui, 86., cy + 12., &s.artist, 13., DIM, left - 100.);
                if hit(ui, r, Sense::click()).clicked() {
                    self.play_online(self.scene.focus)
                }
            }
        }
        let row = y + 27.;
        if btn(
            ui,
            mid - 92.,
            row,
            ic::SHUFFLE,
            "Mezclar las siguientes",
            DIM,
        ) {
            self.mix_queue()
        }
        if btn(ui, mid - 48., row, ic::SKIP_BACK, "Anterior", DIM) {
            self.skip(-1)
        }
        if play_button(ui, pos2(mid, row), 34., !self.now.playing, WHITE) {
            self.toggle()
        }
        if btn(ui, mid + 48., row, ic::SKIP_FORWARD, "Siguiente", DIM) {
            self.skip(1)
        }
        if btn(
            ui,
            mid + 92.,
            row,
            if self.repeat == Repeat::One {
                ic::REPEAT_ONCE
            } else {
                ic::REPEAT
            },
            "Repetir cola, canción o desactivar",
            if self.repeat == Repeat::Off {
                DIM
            } else {
                GREEN
            },
        ) {
            self.repeat = self.repeat.next();
            self.engine.send(Command::Repeat(self.repeat))
        }
        if self.repeat != Repeat::Off {
            ui.painter()
                .circle_filled(pos2(mid + 92., row + 15.), 2., GREEN);
        }
        let duration = if self.now.duration > 0. {
            self.now.duration
        } else {
            self.now.id.map_or(0., |i| self.db.tracks[i].seconds as f32)
        };
        center(
            ui,
            pos2(left + 21., y + 61.),
            &clock(self.now.pos as u64),
            12.,
            DIM,
        );
        center(
            ui,
            pos2(w - left - 21., y + 61.),
            &clock(duration as u64),
            12.,
            DIM,
        );
        if let Some(v) = slider(
            ui,
            rect(left + 45., y + 50., span - 90., 22.),
            (self.now.pos / duration.max(1.)).min(1.),
        ) {
            if duration > 0. {
                self.engine.send(Command::Seek(v * duration))
            }
        }
        if w >= 1080.
            && btn(
                ui,
                w - 249.,
                cy,
                ic::PLAY_CIRCLE,
                "En reproducción",
                if self.db.hide_panel { DIM } else { GREEN },
            )
        {
            self.db.hide_panel = !self.db.hide_panel;
            self.changed();
        }
        if btn(
            ui,
            w - 215.,
            cy,
            ic::MICROPHONE_STAGE,
            "Portada y letras",
            DIM,
        ) {
            if self.now.id.is_some() {
                self.db.mode = gallery::Mode::Lyrics;
                self.changed();
                self.gallery.open = true
            } else {
                self.note("Reproduce una canción para ver su letra.")
            }
        }
        if btn(
            ui,
            w - 182.,
            cy,
            ic::QUEUE,
            "Cola de reproducción",
            if self.page == Page::Queue { GREEN } else { DIM },
        ) {
            self.go(Page::Queue)
        }
        let volume = if self.muted { 0. } else { self.db.volume() };
        if btn(
            ui,
            w - 149.,
            cy,
            if volume == 0. {
                ic::SPEAKER_X
            } else if volume < 0.5 {
                ic::SPEAKER_LOW
            } else {
                ic::SPEAKER_HIGH
            },
            "Silenciar o activar sonido",
            DIM,
        ) {
            self.muted = !self.muted;
            self.adjust()
        }
        if let Some(v) = slider(ui, rect(w - 130., cy - 12., 82., 24.), volume) {
            self.muted = false;
            self.db.volumes[self.db.game as usize] = v;
            self.adjust();
        }
        if btn(
            ui,
            w - 24.,
            cy,
            ic::ARROWS_OUT_SIMPLE,
            "Ampliar reproductor · F11",
            DIM,
        ) {
            if self.now.id.is_some() {
                self.gallery.open = true
            } else {
                self.note("Elige una canción para ampliar el reproductor.")
            }
        }
    }
}

#[cfg(test)]
mod checks {
    use super::*;
    #[test]
    fn reorder_keeps_song_and_position() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None, vec![]);
        for i in 0..5 {
            app.db.tracks.push(Track {
                path: PathBuf::new(),
                title: format!("Demo {i}"),
                artist: String::new(),
                album: String::new(),
                seconds: 100,
            });
        }
        app.now = Status {
            id: Some(1),
            pos: 33.,
            playing: true,
            ..Default::default()
        };
        app.queue = vec![0, 1, 2, 3];
        app.go(Page::Queue);
        app.edit_queue(3, Action::Next);
        assert_eq!(app.visible, [0, 1, 3, 2]);
        app.edit_queue(4, Action::Enqueue);
        app.edit_queue(2, Action::Remove);
        app.edit_queue(1, Action::Remove);
        assert_eq!(app.visible, [0, 1, 3, 4]);
        assert_eq!(app.now.id, Some(1));
        assert_eq!(app.now.pos, 33.);
        assert!(app.now.playing);
    }
    #[test]
    fn navigation_preserves_the_feed() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None, vec![]);
        app.online.started = true;
        app.online.feed = Feed::Search("Marea".into());
        app.go(Page::Online);
        app.go(Page::Likes);
        app.step(false);
        assert_eq!(app.online.input, "Marea");
        assert!(app.page == Page::Online);
        app.step(true);
        assert!(app.page == Page::Likes);
        app.step(false);
        app.go(Page::Queue);
        assert!(app.desk.forward.is_empty());
    }
}
