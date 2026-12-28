use super::*;

use catalog::Feed;
use egui_phosphor::regular as ic;
use std::sync::Arc;
const BG: Color32 = Color32::from_rgb(10, 11, 14);
const PANEL: Color32 = Color32::from_gray(23);
const SIDE: Color32 = Color32::from_gray(39);
const TILE: Color32 = Color32::from_gray(45);
const WHITE: Color32 = Color32::WHITE;
const DIM: Color32 = Color32::from_gray(179);
const GREEN: Color32 = Color32::from_rgb(95, 226, 215);
const SELECT: Color32 = Color32::from_gray(65);
const ACCENT: Color32 = Color32::from_rgb(95, 226, 215);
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
    if let Some(root) = std::env::var_os("WINDIR") {
        for file in ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc", "msyh.ttc"] {
            let Ok(data) = std::fs::read(PathBuf::from(&root).join("Fonts").join(file)) else {
                continue;
            };
            fonts
                .font_data
                .insert("east-asia".into(), Arc::new(FontData::from_owned(data)));
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .push("east-asia".into());
            break;
        }
    }
    for family in ["heading", "strong"] {
        let mut names = fonts.families[&FontFamily::Proportional].clone();
        names.insert(0, "bold".into());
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
    if (icon == ic::HEART && c == GREEN)
        || [ic::SKIP_FORWARD, ic::SKIP_BACK, ic::PLAY, ic::PAUSE].contains(&icon)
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
    Artist,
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
                    "Quitar de Favoritas"
                } else {
                    "Guardar en Favoritas"
                },
            ),
            (Action::Playlist, "Guardar en playlist"),
            (Action::Artist, "Ver artista"),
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
    minutes: u64,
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
            ic::HEART,
            if saved {
                "Quitar de Favoritas"
            } else {
                "Guardar en Favoritas"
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
                if self.page == Page::Artists {
                    self.artists(ui, mid)
                } else if self.page == Page::Online {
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

fn toggle_row(ui: &mut Ui, label: &str, tip: &str, on: &mut bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
    let res = response.on_hover_cursor(CursorIcon::PointingHand);
    if res.clicked() {
        *on = !*on
    }
    title(
        ui,
        r.left(),
        r.center().y - 7.,
        label,
        14.,
        WHITE,
        r.width() - 68.,
    );
    title(
        ui,
        r.left(),
        r.center().y + 10.,
        tip,
        12.,
        DIM,
        r.width() - 68.,
    );
    let shell = rect(r.right() - 44., r.center().y - 11., 42., 22.);
    block(
        ui,
        shell,
        12,
        if *on { ACCENT } else { Color32::from_gray(71) },
    );
    ui.painter().circle_filled(
        pos2(shell.left() + if *on { 31. } else { 11. }, shell.center().y),
        8.,
        if *on { BG } else { WHITE },
    );
    res.clicked()
}
fn sample(
    ui: &Ui,
    r: Rect,
    mini: bool,
    active: bool,
    img: Option<&TextureHandle>,
    palette: [Color32; 2],
) {
    block(ui, r, 10, Color32::from_gray(22));
    let area = r.shrink(4.).with_max_y(r.bottom() - 31.);
    glass::field(ui, area, palette, 1., false);
    let x = area.center().x;
    let y = area.top() + area.height() * 0.4;
    let side = area.height() * 0.49;
    if !mini {
        for i in [-3i32, -2, -1, 1, 2, 3] {
            let dx = i.signum() as f32 * (side * 0.77 + side * 0.32 * (i.abs() - 1) as f32);
            let h = side * (0.92 - 0.115 * i.abs() as f32);
            block(
                ui,
                Rect::from_center_size(pos2(x + dx, y), vec2(side * 0.25, h)),
                3,
                if i.abs() % 2 == 1 {
                    palette[0]
                } else {
                    palette[1]
                },
            );
        }
    }
    picture(
        ui,
        Rect::from_center_size(pos2(x, y), Vec2::splat(side)),
        img,
        5,
    );
    block(ui, rect(x - 18., y + side * 0.5 + 6., 36., 2.), 1, WHITE);
    let controls = if mini {
        area.bottom() - 15.
    } else {
        area.bottom() - 8.
    };
    block(
        ui,
        rect(x - 33., controls + if mini { 8. } else { -9. }, 66., 1.),
        0,
        glass::white(146),
    );
    for d in [-11., 0., 11.] {
        ui.painter()
            .circle_filled(pos2(x + d, controls), if d == 0. { 4. } else { 1.8 }, WHITE);
    }
    title(
        ui,
        r.left() + 12.,
        r.bottom() - 15.,
        if mini { "Hikiwi" } else { "Carrusel" },
        14.,
        if active { ACCENT } else { WHITE },
        r.width() - 22.,
    );
    if active {
        ui.painter()
            .rect_stroke(r, 10, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
    }
}
impl App {
    pub(super) fn options(&mut self, ctx: &Context) {
        if !self.scene.settings {
            return;
        }
        let mut close = false;
        let mut changed = false;
        let result = Modal::new("settings".into())
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(21)
                    .corner_radius(18)
                    .fill(Color32::from_rgb(21, 23, 29)),
            )
            .show(ctx, |ui| {
                ui.set_width(472.);
                ui.spacing_mut().item_spacing.y = 8.;
                let (bar, _) = ui.allocate_exact_size(vec2(472., 28.), Sense::hover());
                title(ui, bar.left(), bar.center().y, "Ajustes", 23., WHITE, 320.);
                if btn(ui, bar.right() - 14., bar.center().y, ic::X, "Cerrar", DIM) {
                    close = true
                }
                let (section, _) = ui.allocate_exact_size(vec2(472., 22.), Sense::hover());
                title(
                    ui,
                    section.left(),
                    section.center().y,
                    "Interfaz del reproductor",
                    15.,
                    WHITE,
                    350.,
                );
                let (layout, _) = ui.allocate_exact_size(vec2(472., 143.), Sense::hover());
                for mini in [false, true] {
                    let r = rect(
                        layout.left() + if mini { 242. } else { 0. },
                        layout.top(),
                        230.,
                        143.,
                    );
                    let hitbox = hit(ui, r, Sense::click());
                    let img = self
                        .art
                        .as_ref()
                        .or_else(|| {
                            self.online
                                .songs
                                .first()
                                .and_then(|s| self.online.pics.get(&s.id))
                        })
                        .unwrap_or(&self.logo);
                    let palette = self
                        .now
                        .id
                        .and_then(|i| self.cache.items.get(&i))
                        .map_or(glass::DEFAULT, |a| a.palette);
                    sample(
                        ui,
                        r,
                        mini,
                        mini == self.db.player.minimal,
                        Some(img),
                        palette,
                    );
                    if hitbox.clicked() {
                        self.db.player.minimal = mini;
                        changed = true
                    }
                }
                let mut motion = !self.db.player.still;
                if toggle_row(
                    ui,
                    "Fondo en movimiento",
                    "Usa los colores de la portada.",
                    &mut motion,
                ) {
                    self.db.player.still = !motion;
                    changed = true;
                }
                changed |= toggle_row(
                    ui,
                    "Letra en video",
                    "Arrastra para moverla. Doble clic para ajustar.",
                    &mut self.db.player.subtitles,
                );
                changed |= toggle_row(
                    ui,
                    "Reducir movimiento",
                    "Pausa el fondo y omite las transiciones.",
                    &mut self.db.reduce_motion,
                );
                changed |= toggle_row(
                    ui,
                    "Biblioteca compacta",
                    "Muestra solo los iconos laterales.",
                    &mut self.db.compact,
                );
                let remaining = self
                    .desk
                    .sleep
                    .and_then(|t| t.checked_duration_since(Instant::now()));
                let (row, _) = ui.allocate_exact_size(vec2(472., 28.), Sense::hover());
                title(
                    ui,
                    row.left(),
                    row.center().y,
                    "Temporizador",
                    15.,
                    WHITE,
                    250.,
                );
                if let Some(d) = remaining {
                    text(
                        ui,
                        row.right() - 129.,
                        row.center().y,
                        &format!("Pausa en {} min", d.as_secs().div_ceil(60)),
                        13.,
                        ACCENT,
                    );
                    ctx.request_repaint_after(Duration::from_secs(1));
                }
                let (buttons, _) = ui.allocate_exact_size(vec2(472., 32.), Sense::hover());
                for (i, n) in [0u64, 15, 30, 45, 60].iter().copied().enumerate() {
                    let message = if n == 0 {
                        "Apagado".to_string()
                    } else {
                        format!("{n} min")
                    };
                    if chip(
                        ui,
                        rect(buttons.left() + i as f32 * 96., buttons.top(), 88., 32.),
                        &message,
                        if n == 0 {
                            remaining.is_none()
                        } else {
                            remaining.is_some() && self.desk.minutes == n
                        },
                    ) {
                        self.desk.minutes = n;
                        self.desk.sleep =
                            (n != 0).then_some(Instant::now() + Duration::from_secs(n * 60));
                        self.engine.send(Command::Sleep(self.desk.sleep));
                    }
                }
            });
        if close || result.should_close() {
            self.scene.settings = false
        }
        if changed {
            self.changed();
            ctx.request_repaint();
        }
    }
}

impl App {
    fn header(&mut self, ui: &mut Ui, w: f32) {
        let small = self.db.compact;
        let mid = if small { 74. } else { 83. };
        Image::new(&self.logo).paint_at(ui, rect(mid - 17., 13., 34., 34.));
        if hit(ui, rect(mid - 20., 10., 40., 40.), Sense::click())
            .on_hover_text("Nextbox · Inicio")
            .clicked()
        {
            self.feed(Feed::Home)
        }
        for (x, forward, icon, tip, enabled) in [
            (
                mid - 46.,
                false,
                ic::CARET_LEFT,
                "Atrás",
                !self.desk.back.is_empty(),
            ),
            (
                mid + 46.,
                true,
                ic::CARET_RIGHT,
                "Adelante",
                !self.desk.forward.is_empty(),
            ),
        ] {
            if btn(
                ui,
                x,
                30.,
                icon,
                tip,
                if enabled {
                    WHITE
                } else {
                    Color32::from_gray(108)
                },
            ) && enabled
            {
                self.step(forward)
            }
        }
        let caption = self
            .now
            .id
            .map(|i| self.db.tracks[i].title.clone())
            .unwrap_or_else(|| "Nextbox".into());
        let g = ui.painter().layout_no_wrap(
            caption.clone(),
            FontId::new(14., FontFamily::Name("strong".into())),
            DIM,
        );
        let width = g.size().x.min(w - 368.);
        title(ui, (w - width) / 2., 30., &caption, 14., DIM, width + 1.);
        if self.now.id.is_some()
            && hit(ui, rect((w - width) / 2., 12., width, 36.), Sense::click()).clicked()
        {
            self.gallery.open = true;
        }
        if btn(
            ui,
            w - 84.,
            30.,
            ic::USER_SOUND,
            "Artistas",
            if self.page == Page::Artists {
                WHITE
            } else {
                DIM
            },
        ) {
            self.go(Page::Artists)
        }
        if btn(ui, w - 38., 30., ic::GEAR_SIX, "Ajustes", WHITE) {
            self.scene.settings = true
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        let small = self.db.compact;
        let x = r.left() + 8.;
        let w = r.width() - 16.;
        let right = x + w;
        let y = r.top();
        if btn(
            ui,
            x + 20.,
            y + 17.,
            ic::SIDEBAR_SIMPLE,
            "Tamaño de la biblioteca",
            DIM,
        ) {
            self.db.compact = !small;
            self.changed();
        }
        if !small {
            title(ui, x + 46., y + 17., "Biblioteca", 17., WHITE, w - 55.);
        }
        let shortcut = !self.scene.settings
            && self.new_list.is_none()
            && self.adding.is_none()
            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::K));
        if small {
            if btn(ui, x + 20., y + 65., ic::MAGNIFYING_GLASS, "Buscar", DIM) || shortcut {
                self.db.compact = false;
                self.desk.find = true;
                self.changed();
                ui.ctx().request_repaint();
            }
        } else {
            let area = rect(x, y + 44., w, 38.);
            block(ui, area, 8, glass::white(10));
            ui.painter().rect_stroke(
                area,
                8,
                Stroke::new(1., glass::white(26)),
                StrokeKind::Inside,
            );
            let input = field(
                ui,
                rect(x + 35., y + 51., w - 72., 26.),
                &mut self.online.input,
                "Buscar",
                "music-search",
            );
            if self.desk.find || shortcut {
                input.request_focus();
                self.desk.find = false;
            }
            if btn(
                ui,
                x + 17.,
                y + 63.,
                ic::MAGNIFYING_GLASS,
                "Buscar · Ctrl + K",
                DIM,
            ) || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                let q = self.online.input.trim().to_string();
                if q.is_empty() {
                    input.request_focus()
                } else {
                    self.feed(Feed::Search(q))
                }
            }
            if !self.online.input.is_empty() {
                if btn(ui, right - 17., y + 63., ic::X, "Borrar búsqueda", DIM) {
                    self.feed(Feed::Home)
                }
            } else {
                center(ui, pos2(right - 18., y + 63.), "/", 14., DIM);
            }
            if !self.scene.settings
                && !ui.ctx().wants_keyboard_input()
                && ui.input(|i| i.key_pressed(Key::Slash))
            {
                input.request_focus()
            }
        }
        let mut scroll = panel(ui, r.with_min_y(y + 94.));
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .id_salt("library-links")
            .drag_to_scroll(false)
            .show(&mut scroll, |ui| {
                let start = ui.cursor().top();
                let mut top = start;
                for (page, label, icon) in [
                    (Page::Online, "Inicio", ic::HOUSE),
                    (Page::Artists, "Artistas", ic::MICROPHONE_STAGE),
                    (Page::Library, "Canciones", ic::MUSIC_NOTES),
                    (Page::Likes, "Favoritas", ic::HEART),
                    (Page::History, "Historial", ic::CLOCK_COUNTER_CLOCKWISE),
                    (Page::Queue, "Cola", ic::QUEUE),
                ] {
                    let pitch = if r.height() < 470. { 34. } else { 42. };
                    let row = rect(x, top, w, pitch - 2.);
                    let res = hit(ui, row, Sense::click());
                    let on = page == self.page
                        && (page != Page::Online || self.online.feed == Feed::Home);
                    if res.hovered() || on {
                        block(ui, row, 7, glass::white(if on { 24 } else { 13 }));
                    }
                    let c = if on || res.hovered() {
                        WHITE
                    } else {
                        Color32::from_gray(209)
                    };
                    if on {
                        glyph(ui, pos2(x + 20., top + 19.), icon, 19., c)
                    } else {
                        center(ui, pos2(x + 20., top + 19.), icon, 19., c)
                    }
                    if !small {
                        title(ui, x + 42., top + 19., label, 14., c, w - 56.);
                    }
                    if res.on_hover_text(label).clicked() {
                        if page == Page::Online {
                            self.feed(Feed::Home)
                        } else {
                            self.go(page)
                        }
                    }
                    top += pitch;
                }
                top += if r.height() < 470. { 6. } else { 20. };
                if !small {
                    title(ui, x + 10., top + 17., "Playlists", 17., WHITE, w - 84.);
                    if btn(
                        ui,
                        right - 56.,
                        top + 17.,
                        ic::MAGNIFYING_GLASS,
                        "Filtrar playlists",
                        DIM,
                    ) {
                        self.desk.playlists = !self.desk.playlists;
                        self.desk.filter.clear();
                    }
                }
                if btn(
                    ui,
                    if small { x + 20. } else { right - 18. },
                    top + 17.,
                    ic::PLUS,
                    "Crear playlist",
                    WHITE,
                ) {
                    self.new_list = Some(String::new());
                }
                top += 46.;
                if self.desk.playlists && !small {
                    block(ui, rect(x, top, w, 34.), 6, TILE);
                    field(
                        ui,
                        rect(x + 6., top + 5., w - 12., 25.),
                        &mut self.desk.filter,
                        "Buscar playlist",
                        "playlist-filter",
                    );
                    top += 41.;
                }
                let q = self.desk.filter.trim().to_lowercase();
                for i in (0..self.db.lists.len()).rev() {
                    let name = &self.db.lists[i].name;
                    if !q.is_empty() && !small && !name.to_lowercase().contains(&q) {
                        continue;
                    }
                    let row = rect(x, top, w, 37.);
                    top += 39.;
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    let res = hit(ui, row, Sense::click());
                    if res.hovered() || self.page == Page::List(i) {
                        block(ui, row, 7, glass::white(22))
                    }
                    center(ui, pos2(x + 20., row.center().y), ic::PLAYLIST, 18., DIM);
                    if !small {
                        title(ui, x + 41., row.center().y, name, 14., WHITE, w - 49.)
                    }
                    if res.on_hover_text(name).clicked() {
                        self.go(Page::List(i))
                    }
                }
                ui.allocate_space(vec2(w, top - start + 15.));
            });
    }
    fn emblem(&mut self, ui: &Ui, page: Page, r: Rect) {
        let (c, icon) = match page {
            Page::Likes => (Color32::from_rgb(83, 29, 222), ic::HEART),
            Page::Library => (Color32::from_rgb(0, 97, 74), ic::MUSIC_NOTES),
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
            Action::Artist => self.open_artist(id),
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
            Action::Artist => self.feed(Feed::Artist(s.channel.clone(), s.artist.clone())),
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
            self.db.reduce_motion,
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
        if let Some(info) = self.online.profile.clone() {
            self.profile(ui, r, info);
            return;
        }
        let home = self.online.feed == Feed::Home;
        let charts = self.online.feed == Feed::Charts;
        backdrop(
            ui,
            r,
            if home {
                Color32::from_rgb(31, 49, 60)
            } else if charts {
                Color32::from_rgb(10, 97, 80)
            } else {
                Color32::from_gray(35)
            },
        );
        let x = r.left() + 22.;
        let w = r.width() - 44.;
        let y = r.top() + 16.;
        if chip(ui, rect(x, y, 66., 32.), "Inicio", home && !self.desk.all) {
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
        if let Feed::Search(q) = &self.online.feed {
            if w > 563. && chip(ui, rect(x + w - 166., y, 117., 32.), "Ver artista", false) {
                let name = q.clone();
                let exact = self.online.songs.iter().find(|s| {
                    s.artist.to_lowercase() == name.to_lowercase() && !s.channel.is_empty()
                });
                self.feed(Feed::Artist(
                    exact.map(|s| s.channel.clone()).unwrap_or_default(),
                    name,
                ));
                return;
            }
        }
        let count = self.online.songs.len();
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
                let cols = ((w + 18.) / 153.).round().clamp(3., 10.) as usize;
                let size = (w + 18.) / cols as f32 - 18.;
                if home && !self.desk.all {
                    let short_cols = if w > 1060. {
                        5
                    } else if w > 745. {
                        4
                    } else {
                        3
                    };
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
            Page::Likes => ("Favoritas", Color32::from_rgb(80, 56, 153)),
            Page::Library => ("Canciones", Color32::from_rgb(22, 90, 75)),
            Page::History => ("Historial", Color32::from_rgb(59, 55, 101)),
            Page::List(i) => (
                self.db.lists[i].name.as_str(),
                Color32::from_rgb(128, 52, 62),
            ),
            _ => ("Cola de reproducción", Color32::from_gray(59)),
        };
        let name = name.to_string();
        block(ui, r, 0, PANEL);
        let palette = self
            .visible
            .first()
            .and_then(|i| {
                self.cache
                    .items
                    .get(i)
                    .or_else(|| self.thumbnails.items.get(i))
            })
            .map_or([color, glass::DEFAULT[1]], |a| a.palette);
        glass::field(
            ui,
            r.with_max_y(r.top() + r.height().min(269.)),
            palette,
            2.,
            true,
        );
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
        if play_button(ui, pos2(x + 24., y), 48., true, WHITE) {
            self.play(0, false)
        }
        if btn(ui, x + 81., y, ic::SHUFFLE, "Reproducción aleatoria", DIM) {
            self.play(0, true)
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
                    Page::Library => "Arrastra canciones a esta ventana.",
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
                        ic::HEART,
                        "Favoritas",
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
            ic::HEART,
            "Guardar en Favoritas",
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
        block(ui, rect(0., y, w, 84.), 0, BG);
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
            if hit(ui, rect(85., cy + 2., width, 22.), Sense::click())
                .on_hover_text("Ver artista")
                .clicked()
            {
                self.open_artist(id)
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
        if let Some(id) = self.now.id {
            if btn(
                ui,
                mid - 135.,
                row,
                ic::LIST_PLUS,
                "Guardar en playlist",
                DIM,
            ) {
                self.adding = Some(id);
            }
            self.save_button(ui, pos2(mid + 135., row), id);
        }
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
            self.db.volumes[0] = v;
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

impl App {
    pub(super) fn open_artist(&mut self, id: Id) {
        let key = self
            .db
            .remote
            .get(&id)
            .map(|s| s.channel.clone())
            .unwrap_or_default();
        self.feed(Feed::Artist(key, self.db.tracks[id].artist.clone()))
    }
    fn follow(&mut self, key: String, name: String) {
        if let Some(i) = self.db.follows.iter().position(|(k, n)| {
            if k.is_empty() || key.is_empty() {
                n.to_lowercase() == name.to_lowercase()
            } else {
                *k == key
            }
        }) {
            self.db.follows.remove(i);
        } else {
            self.db.follows.insert(0, (key, name));
        }
        self.changed()
    }
    fn artists(&mut self, ui: &mut Ui, r: Rect) {
        block(ui, r, 0, PANEL);
        let mut pane = panel(ui, r.shrink(18.));
        let mut select = None;
        let mut toggle = None;
        let mut seen = std::collections::HashSet::new();
        let mut items = vec![];
        for (key, name) in &self.db.follows {
            seen.insert(name.to_lowercase());
            items.push((key.clone(), name.clone(), true));
        }
        for song in self
            .online
            .songs
            .iter()
            .chain(self.db.history.iter().filter_map(|i| self.db.remote.get(i)))
        {
            if !song.channel.is_empty() && seen.insert(song.artist.to_lowercase()) {
                items.push((song.channel.clone(), song.artist.clone(), false));
            }
        }
        for (i, t) in self.db.tracks.iter().enumerate().take(3000) {
            if !t.artist.is_empty()
                && t.artist != "YouTube Music"
                && seen.insert(t.artist.to_lowercase())
            {
                items.push((
                    self.db
                        .remote
                        .get(&i)
                        .map(|s| s.channel.clone())
                        .unwrap_or_default(),
                    t.artist.clone(),
                    false,
                ))
            }
        }
        let x = r.left() + 25.;
        let w = r.width() - 50.;
        title(&pane, x, r.top() + 43., "Artistas", 34., WHITE, w - 165.);
        title(
            &pane,
            x + w - 135.,
            r.top() + 46.,
            &format!("Siguiendo · {}", self.db.follows.len()),
            14.,
            DIM,
            136.,
        );
        if items.is_empty() {
            center(
                &pane,
                r.center(),
                "Busca un artista por su nombre en la barra lateral.",
                15.,
                DIM,
            );
        }
        pane.set_clip_rect(pane.clip_rect().with_min_y(r.top() + 83.));
        let mut list = panel(&mut pane, r.shrink(18.).with_min_y(r.top() + 83.));
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .id_salt("artists")
            .drag_to_scroll(false)
            .show_rows(&mut list, 73., items.len(), |ui, range| {
                for i in range {
                    let (id, name, on) = &items[i];
                    let (row, _) = ui.allocate_exact_size(vec2(w, 73.), Sense::hover());
                    let cy = row.center().y;
                    let area = rect(x, cy - 33., w, 66.);
                    let res = hit(ui, area.with_max_x(x + w - 129.), Sense::click());
                    if res.hovered() {
                        block(ui, area, 8, glass::white(17))
                    }
                    let art = self
                        .online
                        .songs
                        .iter()
                        .find(|s| s.artist == *name)
                        .and_then(|s| self.online.pics.get(&s.id))
                        .or_else(|| {
                            self.db
                                .history
                                .iter()
                                .find(|&&j| self.db.tracks[j].artist == *name)
                                .and_then(|i| self.texture(*i))
                        });
                    if let Some(pic) = art {
                        Image::new(pic)
                            .corner_radius(25)
                            .paint_at(ui, rect(x + 8., cy - 25., 50., 50.))
                    } else {
                        ui.painter().circle_filled(pos2(x + 33., cy), 25., TILE);
                        center(
                            ui,
                            pos2(x + 33., cy),
                            &name.chars().take(1).collect::<String>(),
                            22.,
                            WHITE,
                        );
                    }
                    title(ui, x + 76., cy, name, 17., WHITE, w - 209.);
                    if res.clicked() {
                        select = Some(Feed::Artist(id.clone(), name.clone()))
                    }
                    if chip(
                        ui,
                        rect(x + w - 112., cy - 16., 106., 32.),
                        if *on { "Siguiendo" } else { "Seguir" },
                        *on,
                    ) {
                        toggle = Some((id.clone(), name.clone()));
                    }
                }
            });
        if let Some((id, name)) = toggle {
            self.follow(id, name)
        }
        if let Some(feed) = select {
            self.feed(feed)
        }
    }
    fn profile(&mut self, ui: &mut Ui, r: Rect, info: catalog::Profile) {
        block(ui, r, 0, PANEL);
        let mut pane = panel(ui, r);
        let w = r.width() - 54.;
        let x = r.left() + 27.;
        let mut action = None;
        let mut go = None;
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .id_salt(("profile", &info.channel))
            .drag_to_scroll(false)
            .show(&mut pane, |ui| {
                let top = ui.cursor().top();
                let palette = self
                    .online
                    .colors
                    .get("portrait")
                    .copied()
                    .or_else(|| {
                        self.online
                            .songs
                            .first()
                            .and_then(|s| self.online.colors.get(&s.id))
                            .copied()
                    })
                    .unwrap_or(glass::DEFAULT);
                glass::field(ui, rect(r.left(), top, r.width(), 248.), palette, 1.6, true);
                let d = (w * 0.22).clamp(118., 174.);
                let photo = self.online.pics.get("portrait").or_else(|| {
                    self.online
                        .songs
                        .first()
                        .and_then(|s| self.online.pics.get(&s.id))
                });
                picture(ui, rect(x, top + 24., d, d), photo, 9);
                let tx = x + d + 23.;
                let span = w - d - 23.;
                text(ui, tx, top + 38., "Artista", 13., WHITE);
                title(
                    ui,
                    tx,
                    top + 35. + d * 0.34,
                    &info.name,
                    (span / 7.5).clamp(29., 54.),
                    WHITE,
                    span,
                );
                let stats = [
                    info.monthly.clone(),
                    if info.subs.is_empty() {
                        String::new()
                    } else {
                        format!("{} suscriptores", info.subs)
                    },
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("   ·   ");
                title(ui, tx, top + d + 6., &stats, 13.5, WHITE, span);
                let mut y = top + d + 70.;
                let on = self.db.follows.iter().any(|(k, n)| {
                    *k == info.channel
                        || k.is_empty() && n.to_lowercase() == info.name.to_lowercase()
                });
                if !self.online.songs.is_empty()
                    && play_button(ui, pos2(x + 22., y), 44., true, WHITE)
                {
                    action = Some((0, Action::Play))
                }
                if chip(
                    ui,
                    rect(x + 65., y - 17., 114., 34.),
                    if on { "Siguiendo" } else { "Seguir" },
                    on,
                ) {
                    self.follow(info.channel.clone(), info.name.clone())
                }
                if let Some(s) = self.online.songs.first() {
                    if chip(
                        ui,
                        rect(x + 189., y - 17., 129., 34.),
                        "Mix del artista",
                        false,
                    ) {
                        go = Some(Feed::Radio(s.id.clone(), info.name.clone()))
                    }
                }
                y += 61.;
                if !self.online.songs.is_empty() {
                    title(ui, x, y, "Populares", 22., WHITE, w);
                    y += 28.;
                    for (i, s) in self.online.songs.iter().enumerate() {
                        let row = rect(x, y, w, 54.);
                        if ui.is_rect_visible(row) {
                            let res = hit(ui, row.with_max_x(x + w - 48.), Sense::click());
                            if res.hovered() {
                                block(ui, row, 6, glass::white(17))
                            }
                            center(ui, pos2(x + 14., y + 27.), &(i + 1).to_string(), 14., DIM);
                            picture(
                                ui,
                                rect(x + 40., y + 6., 42., 42.),
                                self.online.pics.get(&s.id),
                                4,
                            );
                            title(ui, x + 100., y + 27., &s.name, 15., WHITE, w - 170.);
                            if btn(
                                ui,
                                x + w - 20.,
                                y + 27.,
                                ic::BROADCAST,
                                "Mix de la canción",
                                DIM,
                            ) {
                                action = Some((i, Action::Radio))
                            }
                            action = action.or_else(|| self.menu(&res, i));
                        }
                        y += 56.;
                    }
                }
                for (label, links) in [
                    ("Álbumes y sencillos", &info.albums),
                    ("Artistas relacionados", &info.related),
                ] {
                    if links.is_empty() {
                        continue;
                    }
                    y += 28.;
                    title(ui, x, y, label, 21., WHITE, w);
                    y += 22.;
                    let cols = (w / 220.).floor().max(2.) as usize;
                    let width = (w + 10.) / cols as f32;
                    for (i, (key, name)) in links.iter().enumerate() {
                        let row = rect(
                            x + (i % cols) as f32 * width,
                            y + (i / cols) as f32 * 47.,
                            width - 10.,
                            40.,
                        );
                        let h = hit(ui, row, Sense::click());
                        block(ui, row, 6, glass::white(if h.hovered() { 33 } else { 14 }));
                        center(
                            ui,
                            row.left_center() + vec2(20., 0.),
                            if key.starts_with("UC") {
                                ic::USER_SOUND
                            } else {
                                ic::DISC
                            },
                            19.,
                            DIM,
                        );
                        title(
                            ui,
                            row.left() + 40.,
                            row.center().y,
                            name,
                            14.,
                            WHITE,
                            row.width() - 50.,
                        );
                        if h.on_hover_text(name).clicked() {
                            go = Some(if key.starts_with("UC") {
                                Feed::Artist(key.clone(), name.clone())
                            } else {
                                Feed::Album(key.clone(), name.clone())
                            });
                        }
                    }
                    y += links.len().div_ceil(cols) as f32 * 47.;
                }
                if !info.bio.is_empty() {
                    y += 30.;
                    title(ui, x, y, "Biografía", 21., WHITE, w);
                    y += 23.;
                    let galley =
                        ui.painter()
                            .layout(info.bio.clone(), FontId::proportional(15.), DIM, w);
                    let height = galley.size().y;
                    ui.painter().galley(pos2(x, y), galley, DIM);
                    y += height + 17.;
                    text(ui, x, y, "Fuente · YouTube Music", 12., DIM);
                }
                ui.allocate_space(vec2(w, y - top + 42.));
            });
        if let Some(f) = go {
            self.feed(f)
        } else if let Some((i, a)) = action {
            self.song_action(i, a)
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
