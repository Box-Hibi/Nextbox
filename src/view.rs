use super::*;
mod community;
mod controls;
mod interfaces;
mod orbita;
mod explore;
mod mini;
mod notices;
pub(crate) mod playlists;
pub(crate) mod prefs;
mod radio;
mod sound;
use controls::*;
const PINK: Color32 = Color32::from_rgb(255, 115, 151);

use catalog::Feed;
use egui_phosphor::regular as ic;
use std::sync::Arc;
const BG: Color32 = Color32::from_rgb(10, 11, 14);
const PANEL: Color32 = Color32::from_rgb(17, 19, 25);
const SIDE: Color32 = Color32::from_gray(39);
const TILE: Color32 = Color32::from_gray(45);
const WHITE: Color32 = Color32::WHITE;
const DIM: Color32 = Color32::from_gray(179);
thread_local! {static TINT:std::cell::Cell<Color32>=const{std::cell::Cell::new(Color32::from_rgb(183,169,255))};}
pub(crate) fn accent() -> Color32 {
    TINT.get()
}
pub(crate) fn apply_color(ctx: &Context, [r, g, b]: [u8; 3]) {
    let color = Color32::from_rgb(r, g, b);
    if TINT.replace(color) != color {
        ctx.style_mut(|s| {
            s.visuals.selection.stroke.color = color;
            s.visuals.selection.bg_fill = color.gamma_multiply(0.24);
        });
    }
}
const SELECT: Color32 = Color32::from_gray(65);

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
    style.visuals.window_stroke = Stroke::new(1_f32, glass::white(20));
    style.visuals.widgets.inactive.bg_fill = TILE;
    style.visuals.widgets.inactive.weak_bg_fill = TILE;
    style.visuals.widgets.noninteractive.fg_stroke.color = WHITE;
    style.visuals.widgets.inactive.fg_stroke.color = WHITE;
    style.visuals.extreme_bg_color = Color32::from_black_alpha(56);
    style.visuals.selection.bg_fill = SELECT;
    style.visuals.selection.stroke = Stroke::new(1_f32, accent());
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
pub(crate) fn clock(t: u64) -> String {
    format!("{}:{:02}", t / 60, t % 60)
}
pub(crate) fn slider(ui: &mut Ui, r: Rect, value: f32) -> Option<f32> {
    slider_at(ui, r, r, value)
}
pub(crate) fn slider_at(ui: &mut Ui, r: Rect, hitbox: Rect, value: f32) -> Option<f32> {
    slider_mapped(ui, r, hitbox, value, |p| {
        ((p.x - hitbox.left()) / hitbox.width()).clamp(0., 1.)
    })
}
pub(crate) fn slider_mapped(
    ui: &mut Ui,
    r: Rect,
    hitbox: Rect,
    value: f32,
    map: impl Fn(Pos2) -> f32,
) -> Option<f32> {
    let response = hit(ui, hitbox, Sense::click_and_drag());
    let active = response.dragged() || response.clicked();
    let v = if active {
        response.interact_pointer_pos().map(&map).unwrap_or(value)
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
                accent()
            } else {
                WHITE
            },
        );
    }
    if response.hovered() || active {
        ui.painter()
            .circle_filled(pos2(r.left() + r.width() * v, y), 5., WHITE);
    }
    (response.drag_stopped() || response.clicked())
        .then(|| response.interact_pointer_pos().map(&map).unwrap_or(v))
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
        let f = if ui.is_rect_visible(r) {
            let key = ui.id().with(("appear", img.id(), radius));
            if ui.input(|i| i.smooth_scroll_delta.y.abs() > 0.15) {
                motion::shown(ui.ctx(), key);
                1.
            } else {
                motion::reveal(ui, key, 0.)
            }
        } else {
            1.
        };
        let alpha = (60. + 195. * f) as u8;
        let art = r.shrink((1. - f) * r.width().min(190.) * 0.022);
        Image::new(img)
            .tint(Color32::from_white_alpha(alpha))
            .corner_radius(radius)
            .paint_at(ui, art);
    } else if !motion::pending(ui, r, radius) {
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
        Stroke::new(1_f32, glass::white(12)),
        StrokeKind::Inside,
    );
}

fn panel(ui: &mut Ui, r: Rect) -> Ui {
    let mut child = ui.new_child(UiBuilder::new().max_rect(r));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.y = 0.;
    child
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
    if (icon == ic::HEART && (c == accent() || c == PINK))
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
pub(crate) fn field(ui: &mut Ui, r: Rect, q: &mut String, tip: &str, id: &str) -> Response {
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
    Download,
    Artist,
    Remove,
}
pub(super) fn flyout<T>(
    ui: &mut Ui,
    p: Pos2,
    size: f32,
    items: &[(&str, &str, T)],
    active: bool,
) -> Option<T>
where
    T: Copy,
{
    let trigger = hit(
        ui,
        Rect::from_center_size(p, Vec2::splat(size)),
        Sense::click(),
    );
    let key = trigger.id.with("more");
    if trigger.clicked() {
        ui.memory_mut(|m| m.toggle_popup(key));
    }
    let open = ui.memory(|m| m.is_popup_open(key));
    if open || trigger.hovered() {
        block(ui, trigger.rect, 18, glass::white(22));
    }
    center(
        ui,
        p,
        ic::DOTS_THREE,
        24.,
        if active { PINK } else { WHITE },
    );
    if !open {
        return None;
    }
    let h = items.len() as f32 * 36. + 18.;
    let above = trigger.rect.bottom() + h > ui.ctx().screen_rect().bottom() - 8.;
    let origin = if above {
        trigger.rect.right_top() - vec2(0., 5.)
    } else {
        trigger.rect.right_bottom() + vec2(0., 5.)
    };
    let mut result = None;
    let area = Area::new(key)
        .order(Order::Foreground)
        .fixed_pos(origin)
        .pivot(if above {
            Align2::RIGHT_BOTTOM
        } else {
            Align2::RIGHT_TOP
        })
        .show(ui.ctx(), |ui| {
            Frame::popup(ui.style())
                .inner_margin(8)
                .fill(Color32::from_rgba_unmultiplied(27, 32, 42, 237))
                .stroke(Stroke::new(1_f32, glass::white(58)))
                .corner_radius(18)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    for &(icon, label, value) in items {
                        let (r, hit) = ui.allocate_exact_size(vec2(220., 36.), Sense::click());
                        if hit.hovered() {
                            block(ui, r, 10, glass::white(23));
                        }
                        center(
                            ui,
                            r.left_center() + vec2(19., 0.),
                            icon,
                            19.,
                            if icon == ic::HEART && active {
                                PINK
                            } else {
                                accent()
                            },
                        );
                        title(ui, r.left() + 40., r.center().y, label, 14., WHITE, 178.);
                        if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            result = Some(value);
                        }
                    }
                });
        });
    if result.is_some()
        || (trigger.clicked_elsewhere() && area.response.clicked_elsewhere())
        || ui.input(|i| i.key_pressed(Key::Escape))
    {
        ui.memory_mut(|m| m.close_popup());
    }
    result
}
fn dots(ui: &mut Ui, p: Pos2, remote: bool, saved: bool) -> Option<Action> {
    row_menu(ui, p, remote, saved, false)
}
fn row_menu(ui: &mut Ui, p: Pos2, remote: bool, saved: bool, playlist: bool) -> Option<Action> {
    let mut items = vec![
        (ic::PLAY, "Reproducir", Action::Play),
        (ic::QUEUE, "Reproducir después", Action::Next),
        (ic::PLUS, "Añadir a la cola", Action::Enqueue),
        (
            ic::HEART,
            if saved {
                "Quitar de Favoritas"
            } else {
                "Guardar en Favoritas"
            },
            Action::Save,
        ),
        (ic::LIST_PLUS, "Añadir a playlist", Action::Playlist),
        (ic::USERS, "Ver artista", Action::Artist),
    ];
    if remote {
        items.push((
            ic::DOWNLOAD_SIMPLE,
            "Descargar / gestionar",
            Action::Download,
        ));
    }
    if playlist {
        items.push((ic::MINUS_CIRCLE, "Quitar de esta playlist", Action::Remove));
    }
    flyout(ui, p, 32., &items, saved)
}
fn track_menu(res: &Response, remote: bool, remove: bool, saved: bool) -> Option<Action> {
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
            (Action::Download, "Descargar / gestionar"),
            (Action::Remove, "Quitar de la cola"),
        ] {
            if (matches!(item, Action::Download) && !remote) || (item == Action::Remove && !remove)
            {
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
    pub(crate) section: usize,
    remove: Option<usize>,
    delete_copies: Option<Vec<Id>>,
    selected: Option<(Option<usize>, std::collections::HashSet<Id>)>,
    pub(super) radio: radio::Radio,
    back: Vec<Location>,
    forward: Vec<Location>,
    sleep: Option<Instant>,
    all: bool,
    pub(super) importer: crate::imports::Importer,
    minutes: u64,
    filter: String,
    custom: u64,
    pub(super) thumbs: Vec<Id>,
    pub(super) queue_open: bool,
    dragging: Option<Id>,
    reveal: bool,
    rename: Option<usize>,
    mix_offset: usize,
    featured: usize,
    slide_at: f64,
    pub(super) inbox: notices::Inbox,
    peaks: [f32; 9],
    pub(crate) mini: bool,
    pub(crate) old_pics: Vec<u64>,
    pub(crate) mini_lyrics: bool,
    pub(crate) drag_window: bool,
    panel_tab: usize,
    card: catalog::ArtistCard,
    slide_start: f64,
    studio: playlists::Studio,
}
impl App {
    fn remove_playlist(&mut self, i: usize) {
        let old = self.db.lists.remove(i);
        self.desk
            .old_pics
            .extend(old.art.into_iter().filter(|n| *n != 0));
        self.db.list_order.retain(|n| *n != i);
        for n in &mut self.db.list_order {
            if *n > i {
                *n -= 1
            }
        }
        for history in [&mut self.desk.back, &mut self.desk.forward] {
            history.retain_mut(|loc| match &mut loc.0 {
                Page::List(k) if *k == i => false,
                Page::List(k) if *k > i => {
                    *k -= 1;
                    true
                }
                _ => true,
            });
        }
        self.desk.selected = None;
        self.desk.rename = None;
        self.desk.studio = Default::default();
        if let Page::List(k) = self.page {
            if k == i {
                self.set_page(Page::Library)
            } else if k > i {
                self.set_page(Page::List(k - 1))
            }
        }
        self.changed();
        self.save_db();
        if self.dirty.is_none() {
            self.note("Playlist eliminada")
        }
    }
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
        if self.page!=page {
            self.desk.selected=None;
            self.desk.delete_copies=None;
        }
        self.desk.all = all;
        if page == Page::Online {
            self.online.input = if let Feed::Search(q) = &feed {
                q.clone()
            } else {
                String::new()
            };
            if self.online.feed != feed || !self.online.started {
                self.scene.focus = 0;
                self.desk.featured = 0;
                self.desk.slide_at = 0.;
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
    pub(crate) fn texture(&self, id: Id) -> Option<&TextureHandle> {
        self.cache
            .items
            .get(&id)
            .and_then(|a| a.texture.as_ref())
            .or_else(|| self.online.pics.get(&self.db.remote.get(&id)?.id))
            .or_else(|| self.thumbnails.items.get(&id)?.texture.as_ref())
    }
    pub(crate) fn cover(&mut self, ui: &Ui, r: Rect, id: Id) {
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
            if saved { PINK } else { DIM },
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
                    let max = (w * 0.32).clamp(216., 380.);
                    let mut width = if self.db.library_width > 0. {
                        self.db.library_width.clamp(170., max)
                    } else {
                        (w * 0.166).clamp(216., 248.)
                    };
                    let handle = rect(width + 8., 64., 8., y - 64.);
                    let res = ui
                        .interact(handle, ui.id().with("library-width"), Sense::drag())
                        .on_hover_cursor(CursorIcon::ResizeHorizontal);
                    if res.hovered() || res.dragged() {
                        block(ui, handle.shrink2(vec2(3., 6.)), 1, accent());
                    }
                    if res.dragged() {
                        width = (width + res.drag_delta().x).clamp(170., max);
                        self.db.library_width = width;
                        self.changed();
                    }
                    width
                };
                let left = glass::spring(
                    ctx,
                    "library-width-motion".into(),
                    left,
                    self.db.reduce_motion,
                )
                .max(72.);
                let right = if wide {
                    (w * 0.228).clamp(250., 356.) + 8.
                } else {
                    0.
                };
                self.desk.thumbs.clear();
                if self.db.interface=="orbita" {
                    orbita::backdrop(self,ui,r);
                }
                self.header(ui, w);
                interfaces::rail(self,ui, rect(8., 64., left, y - 64.));
                let mid = rect(16. + left, 64., w - left - right - 24., y - 64.);
                let page_key =
                    ui.id()
                        .with(("page-in", self.page, &self.online.feed, self.desk.all));
                let alpha = motion::transition(ui, page_key);
                let opacity = ui.opacity();
                ui.multiply_opacity(0.54 + 0.46 * alpha);
                interfaces::page(self,ui,mid);
                ui.set_opacity(opacity);
                if wide {
                    self.details(ui, rect(w - right, 64., right - 8., y - 64.))
                }
                interfaces::controls(self,ui, w, y);
                let notice = if self.path.is_none() {
                    Some(
                        "Biblioteca inaccesible. Los cambios de esta sesión no se guardarán."
                            .to_string(),
                    )
                } else if self.loading.is_some() {
                    Some(format!("Importando música…  {}", self.added))
                } else if let Some((s, t)) = &self.message {
                    let lifetime = if s.starts_with("Nueva versión disponible") {
                        Duration::from_secs(10)
                    } else {
                        Duration::from_secs(4)
                    };
                    if t.elapsed() < lifetime {
                        ctx.request_repaint_after(lifetime.saturating_sub(t.elapsed()));
                        Some(s.clone())
                    } else {
                        self.message = None;
                        self.now.error.clone()
                    }
                } else {
                    self.now.error.clone()
                };
                if let Some(s) = notice {
                    let width = (w * 0.3).clamp(316., 394.);
                    let box_rect = rect(
                        w - width - 18.,
                        notices::top(self.desk.importer.busy(), self.offline.transfer().is_some()),
                        width,
                        54.,
                    );
                    if !self.desk.inbox.open && !self.scene.settings {
                        let toast = ui
                            .interact(box_rect, ui.id().with("status-toast"), Sense::click())
                            .on_hover_text(&s);
                        if toast.clicked() {
                            if (s.starts_with("Nueva versión disponible")
                                && self.updates.available())
                                || s.starts_with("Nextbox · ")
                            {
                                self.desk.inbox.open = true;
                            }
                            self.message = None;
                        }
                        block(
                            ui,
                            box_rect.translate(vec2(0., 4.)),
                            16,
                            Color32::from_black_alpha(45),
                        );

                        block(ui, box_rect, 16, Color32::from_rgb(43, 43, 54));
                        title(
                            ui,
                            box_rect.left() + 51.,
                            box_rect.center().y,
                            &s,
                            14.,
                            WHITE,
                            width - 74.,
                        );
                        prefs::rim(ui, box_rect, 16, glass::white(32));
                        center(
                            ui,
                            box_rect.left_center() + vec2(26., 0.),
                            ic::BELL_RINGING,
                            22.,
                            accent(),
                        );
                    }
                }
            });

        if self.desk.radio.open {
            self.world(ctx);
            return;
        }
        if self.desk.inbox.open {
            self.notices(ctx);
            return;
        }
        self.dialog(ctx);
        self.options(ctx);
    }
}

fn toggle_row(
    ui: &mut Ui,
    r: Rect,
    icon: &str,
    label: &str,
    tip: &str,
    on: &mut bool,
    reduce: bool,
) -> bool {
    let res = hit(ui, r, Sense::click()).on_hover_text(tip);
    if res.clicked() {
        *on = !*on
    }
    block(
        ui,
        r,
        14,
        if res.hovered() {
            glass::white(27)
        } else if *on {
            accent().gamma_multiply(0.11)
        } else {
            glass::white(10)
        },
    );
    prefs::rim(
        ui,
        r,
        14,
        if *on {
            accent().gamma_multiply(0.28)
        } else {
            glass::white(18)
        },
    );
    let c = r.left_center() + vec2(28., 0.);
    block(
        ui,
        Rect::from_center_size(c, Vec2::splat(31.)),
        10,
        if *on {
            accent().gamma_multiply(0.17)
        } else {
            glass::white(14)
        },
    );
    if r.width() > 430. && r.height() >= 50. {
        let x = r.right() - 163.;
        let hi = if *on { accent() } else { DIM };
        let low = glass::white(47);
        match icon {
            ic::SIDEBAR_SIMPLE => {
                let left = if *on { 13. } else { 28. };
                block(ui, rect(x, c.y - 13., left, 26.), 4, hi);
                for j in 0..3 {
                    block(
                        ui,
                        rect(x + left + 4., c.y - 12. + j as f32 * 10., 72. - left, 5.),
                        2,
                        low,
                    );
                }
            }
            ic::DOWNLOAD_SIMPLE => {
                for j in 0..7 {
                    block(
                        ui,
                        rect(x + j as f32 * 11., c.y - 8., 8., 16.),
                        3,
                        if *on && j < 5 { hi } else { low },
                    );
                }
            }
            ic::FEATHER => {
                for j in 0..4 {
                    if !*on || j == 3 {
                        ui.painter().circle_filled(
                            pos2(x + 11. + 17. * j as f32, c.y),
                            7.,
                            if j == 3 {
                                hi
                            } else {
                                glass::white(25 + j * 23)
                            },
                        );
                    }
                }
            }
            _ => {
                for j in 0..20 {
                    let h = 3. + ((j as f32 * 0.55).sin() * 10.).abs();
                    block(
                        ui,
                        rect(x + j as f32 * 4., c.y - h, 2.4, h * 2.),
                        1,
                        if *on { hi } else { low },
                    );
                }
            }
        }
        if r.width() > 790. && label.chars().count() < 20 {
            text(ui, c.x + 210., c.y, tip, 13., DIM);
        }
    }
    center(ui, c, icon, 21., if *on { accent() } else { DIM });
    title(
        ui,
        c.x + 26.,
        c.y,
        label,
        if r.height() > 47. { 16. } else { 14. },
        WHITE,
        r.width() - 95.,
    );
    let v = glass::spring(
        ui.ctx(),
        res.id.with("switch"),
        if *on { 1. } else { 0. },
        reduce,
    )
    .clamp(0., 1.);
    prefs::switch(ui, r.right_center() - vec2(39., 0.), v, *on);
    res.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *on, label));
    res.clicked()
}
fn sample(
    ui: &Ui,
    r: Rect,
    style: gallery::Style,
    active: bool,
    img: Option<&TextureHandle>,
    palette: [Color32; 2],
) {
    block(
        ui,
        r,
        14,
        if active {
            accent().gamma_multiply(0.16)
        } else {
            glass::white(13)
        },
    );
    let area = r.shrink(4.).with_max_y(r.bottom() - 31.);
    glass::field(ui, area, palette, 1., false);
    let mini = style == gallery::Style::Hikiwi;
    let deck = style == gallery::Style::Desktop;
    let crystal = style == gallery::Style::Crystal;
    let x = area.center().x
        + area.width()
            * if deck {
                0.105
            } else if crystal {
                -0.055
            } else {
                0.
            };
    let y = area.top() + area.height() * if deck || crystal { 0.50 } else { 0.4 };
    let side = (area.height() * if deck { 0.30 } else { 0.49 })
        .min(area.width() * if crystal || deck { 0.3 } else { 0.43 });
    if deck || crystal {
        let left = area.left() + area.width() * 0.04;
        let card = rect(
            left,
            y - if deck { 33. } else { 15. },
            area.width() * 0.235,
            if deck { 66. } else { 30. },
        );
        block(ui, card, 6, glass::white(38));
        prefs::rim(ui, card, 6, glass::white(80));
        for j in 0..if deck { 5 } else { 2 } {
            block(
                ui,
                rect(
                    left + 5.,
                    card.top() + 6. + j as f32 * 9.,
                    card.width() - 10.,
                    2.,
                ),
                1,
                glass::white(160),
            );
        }
        if deck {
            center(ui, pos2(x, area.top() + 13.), "18:42", 13., WHITE);
        }
        if crystal {
            for j in 0..5 {
                block(
                    ui,
                    rect(
                        area.left() + area.width() * 0.68,
                        y - 24. + j as f32 * 11.,
                        area.width() * 0.25,
                        3.,
                    ),
                    1,
                    glass::white(if j == 2 { 255 } else { 99 }),
                );
            }
        }
    }
    if !mini && !crystal {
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
    if crystal {
        return style_footer(ui, r, style, active);
    }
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
    style_footer(ui, r, style, active);
}
fn style_footer(ui: &Ui, r: Rect, style: gallery::Style, active: bool) {
    title(
        ui,
        r.left() + 10.,
        r.bottom() - 15.,
        style.name(),
        14.,
        if active { accent() } else { WHITE },
        r.width() - 22.,
    );
    prefs::rim(ui, r, 14, if active { accent() } else { glass::white(24) });
    let tick = r.right_bottom() - vec2(20., 16.);
    if active {
        ui.painter().circle_filled(tick, 9., accent());
        center(ui, tick, ic::CHECK, 13., prefs::ink(accent()));
    } else {
        ui.painter()
            .circle_stroke(tick, 8., Stroke::new(1., glass::white(78)));
    }
}
impl App {
    pub(crate) fn timer_controls(&mut self, ui: &mut Ui, ctx: &Context) {
        let remaining = self
            .desk
            .sleep
            .and_then(|t| t.checked_duration_since(Instant::now()));
        let row = ui
            .allocate_exact_size(vec2(ui.available_width(), 88.), Sense::hover())
            .0;
        block(ui, row, 14, Color32::from_rgb(37, 40, 55));
        let x = row.left() + 13.;
        let y = row.top() + 22.;
        center(
            ui,
            pos2(x + 9., y),
            ic::MOON_STARS,
            20.,
            Color32::from_rgb(179, 175, 255),
        );
        #[cfg(test)]
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                "timer-test".into(),
                [pos2(x + 377., y + 31.), pos2(row.right() - 24., y)],
            )
        });
        title(ui, x + 28., y, "Temporizador", 15., WHITE, 150.);
        let mut action = None;
        if let Some(d) = remaining {
            title(
                ui,
                row.right() - 173.,
                y,
                &format!("Pausa en {}", clock(d.as_secs())),
                13.,
                accent(),
                130.,
            );
            if btn(
                ui,
                row.right() - 24.,
                y,
                ic::X,
                "Cancelar temporizador",
                WHITE,
            ) {
                action = Some(0)
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        } else {
            title(ui, row.right() - 102., y, "Desactivado", 13., DIM, 99.);
        }
        for (i, n) in [15, 30, 45, 60].into_iter().enumerate() {
            if prefs::key(
                ui,
                rect(x + i as f32 * 62., y + 19., 56., 31.),
                "",
                &format!("{n} m"),
                remaining.is_some() && self.desk.minutes == n,
            ) {
                action = Some(n);
            }
        }
        if self.desk.custom == 0 {
            self.desk.custom = 20
        }
        let mut input = ui.new_child(UiBuilder::new().max_rect(row));
        input.spacing_mut().button_padding = vec2(5., 4.);
        input.spacing_mut().interact_size.y = 31.;
        input
            .put(
                rect(x + 249., y + 19., 73., 31.),
                DragValue::new(&mut self.desk.custom)
                    .range(1..=1440)
                    .suffix(" min"),
            )
            .on_hover_text("Minutos personalizados · 1 a 1440");
        if prefs::key(
            ui,
            rect(x + 328., y + 19., 118., 31.),
            ic::CLOCK,
            "Iniciar",
            true,
        ) {
            action = Some(self.desk.custom);
        }
        if let Some(n) = action {
            self.desk.minutes = n;
            self.desk.sleep = (n != 0).then(|| Instant::now() + Duration::from_secs(n * 60));
            self.engine.send(Command::Sleep(self.desk.sleep));
        }
    }
    pub(super) fn options(&mut self, ctx: &Context) {
        self.engine.eq.meters.store(
            self.scene.settings && self.desk.section == 3,
            std::sync::atomic::Ordering::Relaxed,
        );
        if let Some(i) = self.desk.remove {
            let mut discard = false;
            let mut cancel = false;
            let confirmation = Modal::new("remove-playlist".into())
                .frame(dialog_frame(ctx))
                .show(ctx, |ui| {
                    ui.set_width(360.);
                    ui.heading("¿Eliminar playlist?");
                    ui.label(&self.db.lists[i].name);
                    ui.weak("Las canciones y las descargas se conservan.");
                    ui.add_space(12.);
                    ui.horizontal(|ui| {
                        cancel = ui.button("Cancelar").clicked();
                        discard = ui
                            .button(RichText::new("Eliminar playlist").color(Color32::LIGHT_RED))
                            .clicked();
                    });
                });
            if discard {
                self.remove_playlist(i)
            }
            if discard || cancel || confirmation.should_close() {
                self.desk.remove = None;
            }
            return;
        }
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
                    .fill(Color32::from_rgb(23, 23, 29)),
            )
            .show(ctx, |ui| {
                let w = (ctx.screen_rect().width() - 82.).clamp(700., 1280.);
                let h = (ctx.screen_rect().height() - 76.).clamp(402., 880.);
                ui.set_width(w);
                ui.set_min_height(h);
                ui.spacing_mut().item_spacing.y = 12.;
                prefs::style(ui);
                for (style, size) in [
                    (TextStyle::Body, 16.),
                    (TextStyle::Button, 15.),
                    (TextStyle::Heading, 24.),
                ] {
                    ui.style_mut()
                        .text_styles
                        .insert(style, FontId::proportional(size));
                }
                let bar = ui.allocate_exact_size(vec2(w, 36.), Sense::hover()).0;
                title(
                    ui,
                    bar.left() + 10.,
                    bar.center().y,
                    "Ajustes",
                    27.,
                    WHITE,
                    320.,
                );
                if btn(ui, bar.right() - 14., bar.center().y, ic::X, "Cerrar", DIM) {
                    close = true
                }
                let col = if w < 790. { 196. } else { 228. };
                let left = rect(bar.left(), bar.bottom() + 18., col, h - 60.);
                let mut nav = panel(ui, left);
                nav.spacing_mut().item_spacing.y = 7.;
                for (i, (label, icon)) in [
                    ("Reproducción", ic::PLAY_CIRCLE),
                    ("Apariencia", ic::PALETTE),
                    ("Nextbox Connect", ic::DEVICES),
                    ("Sonido", ic::HEADPHONES),
                    ("Almacenamiento", ic::HARD_DRIVE),
                    ("Actualizaciones", ic::ARROWS_CLOCKWISE),
                    ("Discord", ""),
                    ("Nextbox Store", ic::STOREFRONT),
                ]
                .iter()
                .enumerate()
                {
                    let r = nav
                        .allocate_exact_size(
                            vec2(col - 5., ((h-112.)/8.).clamp(32.,54.)),
                            Sense::hover(),
                        )
                        .0;
                    let res = hit(&mut nav, r, Sense::click());
                    if res.clicked() {
                        self.desk.section = i;
                        if i == 4 {
                            self.storage.start(ctx, false)
                        }
                    }
                    let active = self.desk.section == i;
                    if active || res.hovered() {
                        block(
                            &nav,
                            r,
                            14,
                            if active {
                                accent().gamma_multiply(0.19)
                            } else {
                                glass::white(18)
                            },
                        )
                    }
                    let c = if active { accent() } else { WHITE };
                    let it = r.left_center() + vec2(24., 0.);
                    if i == 6 {
                        community::mark(&nav, it, 23., WHITE);
                    } else {
                        block(
                            &nav,
                            Rect::from_center_size(it, Vec2::splat(32.)),
                            10,
                            if active { accent() } else { glass::white(17) },
                        );
                        center(
                            &nav,
                            it,
                            icon,
                            20.,
                            if active { prefs::ink(accent()) } else { WHITE },
                        );
                    }
                    if active {
                        prefs::rim(&nav, r, 14, accent().gamma_multiply(0.28));
                    }
                    title(
                        &nav,
                        r.left() + 49.,
                        r.center().y,
                        label,
                        if col > 200. { 17. } else { 15. },
                        c,
                        col - 49.,
                    );
                }
                let right = rect(left.right() + 18., left.top(), w - col - 18., h - 58.);
                ui.painter().vline(
                    left.right() + 2.,
                    left.y_range(),
                    Stroke::new(1., glass::white(16)),
                );
                let mut body = panel(ui, right);
                ScrollArea::vertical()
                    .id_salt(("pref", self.desk.section))
                    .max_height(right.height())
                    .show(&mut body, |ui| {
                        ui.set_width((right.width() - 14.).max(472.));
                        ui.spacing_mut().item_spacing.y = 14.;
                        match self.desk.section {
                            2 => return self.connect.settings(ui,&self.db.lists),
                            3 => return self.sound_settings(ui, ctx),
                            4 => {
                                self.storage.show(ui, ctx);
                                if prefs::action(ui,ic::DOWNLOAD_SIMPLE,"Gestionar descargas",true){
                                    close=true;
                                    self.go(Page::Downloads);
                                }
                                return
                            },
                            5 => return self.updates.settings(ui, ctx),
                            6 => return self.discord_panel(ui,ctx),
                            7 => return interfaces::store(ui),
                            _ => {}
                        }
                        if self.desk.section == 1 {
                            ui.heading("Apariencia");
                            interfaces::picker(ui,&mut self.db,&mut changed);
                            let mut rgb = self.db.accent_rgb;
                            ui.horizontal_wrapped(|ui| {
                                ui.strong("Color de acento");
                                for color in [
                                    [224, 226, 236],
                                    [183, 169, 255],
                                    [131, 177, 255],
                                    [255, 179, 143],
                                    [255, 144, 192],
                                    [255, 212, 112],
                                    [95, 226, 215],
                                ] {
                                    let (r, res) =
                                        ui.allocate_exact_size(Vec2::splat(38.), Sense::click());
                                    let [red, g, b] = color;
                                    let swatch = Color32::from_rgb(red, g, b);
                                    block(ui, r.shrink(4.), 10, swatch);
                                    if color == rgb || res.hovered() {
                                        prefs::rim(ui, r, 13, WHITE);
                                    }
                                    if color == rgb {
                                        center(ui, r.center(), ic::CHECK, 19., prefs::ink(swatch));
                                    }
                                    if res.clicked() {
                                        rgb = color
                                    }
                                }
                                let (r, response) =
                                    ui.allocate_exact_size(vec2(43., 38.), Sense::click());
                                block(
                                    ui,
                                    r.shrink(2.),
                                    11,
                                    glass::white(if response.hovered() { 40 } else { 19 }),
                                );
                                center(ui, r.center(), ic::EYEDROPPER, 21., WHITE);
                                let response = response.on_hover_text("Color personalizado");
                                let key = response.id.with("color-picker");
                                if response.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(key));
                                }
                                egui::popup_below_widget(
                                    ui,
                                    key,
                                    &response,
                                    PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        let mut color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                        if egui::color_picker::color_picker_color32(
                                            ui,
                                            &mut color,
                                            egui::color_picker::Alpha::Opaque,
                                        ) {
                                            rgb = [color.r(), color.g(), color.b()];
                                        }
                                    },
                                );
                            });
                            if rgb != self.db.accent_rgb {
                                self.db.accent_rgb = rgb;
                                apply_color(ctx, rgb);
                                changed = true;
                            }
                            let demo = band(ui, 98.);
                            glass::field(
                                ui,
                                demo,
                                [accent().gamma_multiply(0.59), Color32::from_rgb(44, 42, 57)],
                                1.,
                                true,
                            );
                            let art = self
                                .art
                                .as_ref()
                                .or_else(|| {
                                    self.online
                                        .songs
                                        .first()
                                        .and_then(|s| self.online.pics.get(&s.id))
                                })
                                .unwrap_or(&self.logo);
                            picture(
                                ui,
                                rect(demo.left() + 11., demo.top() + 11., 76., 76.),
                                Some(art),
                                12,
                            );
                            let track = self.now.id.and_then(|id| self.db.tracks.get(id));
                            title(
                                ui,
                                demo.left() + 105.,
                                demo.top() + 28.,
                                track.map_or("Vista previa", |t| &t.title),
                                19.,
                                WHITE,
                                demo.width() - 188.,
                            );
                            text(
                                ui,
                                demo.left() + 105.,
                                demo.top() + 51.,
                                track.map_or("Nextbox", |t| &t.artist),
                                14.,
                                DIM,
                            );
                            let trackbar = rect(
                                demo.left() + 105.,
                                demo.bottom() - 22.,
                                demo.width() - 190.,
                                4.,
                            );
                            block(ui, trackbar, 2, glass::white(55));
                            block(
                                ui,
                                trackbar.with_max_x(
                                    trackbar.left()
                                        + trackbar.width()
                                            * (self.now.pos / self.now.duration.max(1.))
                                                .clamp(0., 1.),
                                ),
                                2,
                                accent(),
                            );
                            play_dot(
                                ui,
                                demo.right_center() - vec2(40., 0.),
                                42.,
                                self.now.playing,
                                accent(),
                            );
                            if hit(ui, demo, Sense::click()).clicked() {
                                self.toggle()
                            }

                            let (section, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 29.),
                                Sense::hover(),
                            );
                            title(
                                ui,
                                section.left(),
                                section.center().y,
                                "Interfaz del reproductor",
                                19.,
                                WHITE,
                                350.,
                            );
                            let region =
                                rect(section.right() - 187., section.top() - 6., 187., 32.);
                            let resp = hit(ui, region, Sense::click());
                            block(
                                ui,
                                region,
                                16,
                                if resp.hovered() {
                                    glass::white(38)
                                } else {
                                    accent().gamma_multiply(0.15)
                                },
                            );
                            center(
                                ui,
                                region.left_center() + vec2(18., 0.),
                                ic::GLOBE,
                                18.,
                                accent(),
                            );
                            title(
                                ui,
                                region.left() + 35.,
                                region.center().y,
                                &format!("Top · {}", catalog::region_name(&self.db.region)),
                                13.,
                                WHITE,
                                128.,
                            );
                            center(
                                ui,
                                region.right_center() - vec2(15., 0.),
                                ic::CARET_DOWN,
                                14.,
                                DIM,
                            );
                            let key = resp.id.with("region");
                            if resp.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(key));
                            }
                            if let Some(code) = egui::popup_below_widget(
                                ui,
                                key,
                                &resp,
                                PopupCloseBehavior::CloseOnClickOutside,
                                |ui| {
                                    ui.set_min_width(177.);
                                    ScrollArea::vertical()
                                        .max_height(265.)
                                        .show(ui, |ui| {
                                            catalog::REGIONS.iter().find_map(|&(code, name)| {
                                                ui.selectable_label(self.db.region == code, name)
                                                    .clicked()
                                                    .then_some(code)
                                            })
                                        })
                                        .inner
                                },
                            )
                            .flatten()
                            {
                                ui.memory_mut(|m| m.close_popup());
                                self.db.region = code.into();
                                changed = true;
                                if matches!(self.online.feed, Feed::Charts(_)) {
                                    self.online.request(Feed::Charts(code.into()));
                                }
                            }
                            let cols = if ui.available_width() < 634. { 2 } else { 4 };
                            let height = if cols == 2 { 296. } else { 143. };
                            let (layout, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), height),
                                Sense::hover(),
                            );
                            let width = (layout.width() + 10.) / cols as f32;
                            for (j, style) in gallery::Style::ALL.into_iter().enumerate() {
                                let r = rect(
                                    layout.left() + (j % cols) as f32 * width,
                                    layout.top() + (j / cols) as f32 * 153.,
                                    width - 10.,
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
                                    style,
                                    style == self.db.player.selected(),
                                    Some(img),
                                    palette,
                                );
                                if hitbox.clicked() && style != self.db.player.selected() {
                                    if self.db.interface=="orbita" {self.db.orbit_stage=3;}
                                    self.db.player.select(style);
                                    self.gallery.reset_style();
                                    self.db.mode = gallery::Mode::Normal;
                                    self.db.player.subtitles = false;
                                    changed = true
                                }
                            }
                            if self.db.player.selected()==gallery::Style::Crystal{
                                ui.add_space(10.);
                                ui.horizontal(|ui|{
                                    ui.label("Perspectiva de Cristal");
                                    ui.spacing_mut().slider_width=(ui.available_width()-140.).clamp(80.,220.);
                                    changed|=ui.add(Slider::new(&mut self.db.player.depth,0..=100).suffix(" %")).changed();
                                    if ui.small_button("Restablecer").clicked(){self.db.player.depth=62;changed=true;}
                                });
                                ui.weak("0 % deja los paneles planos. La portada se mantiene de frente.");
                            }
                            let reduce = self.db.reduce_motion;
                            let mut motion = !self.db.player.still;
                            ui.spacing_mut().item_spacing.y = 8.;
                            ui.add_space(12.);
                            let switches = ui
                                .allocate_exact_size(
                                    vec2(ui.available_width(), 244.),
                                    Sense::hover(),
                                )
                                .0;
                            for (k, (icon, name, tip, on)) in [
                                (
                                    ic::WAVES,
                                    "Fondo animado",
                                    if self.db.player.selected() == gallery::Style::Desktop {
                                        "Usa el videoclip cuando esté disponible"
                                    } else {
                                        "Usa los colores de la portada"
                                    },
                                    &mut motion,
                                ),
                                (
                                    ic::DOWNLOAD_SIMPLE,
                                    "Caché de audio",
                                    "Solo con permiso · 256 MiB",
                                    &mut self.db.disk_audio,
                                ),
                                (
                                    ic::FEATHER,
                                    "Menos movimiento",
                                    "Pausa el fondo y evita transiciones",
                                    &mut self.db.reduce_motion,
                                ),
                                (
                                    ic::SIDEBAR_SIMPLE,
                                    "Barra compacta",
                                    "Solo iconos en la biblioteca",
                                    &mut self.db.compact,
                                ),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let r = rect(
                                    switches.left(),
                                    switches.top() + k as f32 * 62.,
                                    switches.width(),
                                    52.,
                                );
                                changed |= toggle_row(ui, r, icon, name, tip, on, reduce);
                            }
                            self.db.player.still = !motion;
                            audio_cache::ENABLED
                                .store(self.db.disk_audio, std::sync::atomic::Ordering::Release);
                            return;
                        }
                        ui.heading("Reproducción");

                        let r = ui
                            .allocate_exact_size(vec2(ui.available_width(), 58.), Sense::hover())
                            .0;
                        changed |= toggle_row(
                            ui,
                            r,
                            ic::WAVES,
                            "Recomendaciones infinitas",
                            "Amplía la cola con música relacionada",
                            &mut self.db.infinite,
                            self.db.reduce_motion,
                        );
                        ui.strong("Afinidad musical");
                        let row = band(ui, 48.);
                        if let Some(i) = prefs::segments(
                            ui,
                            row,
                            &["Equilibrado", "Mismo artista", "Radio similar"],
                            self.db.affinity,
                        ) {
                            self.db.affinity = i;
                            changed = true;
                        }
                        ui.weak("Con cinco temas pendientes se añaden hasta 20 más.");
                        self.timer_controls(ui,ctx);
                        let foot = band(ui, 40.);
                        for (i, (name, page)) in [
                            ("Historial", Page::History),
                            ("Música local", Page::Library),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let half = (foot.width() - 10.) / 2.;
                            if prefs::key(
                                ui,
                                rect(foot.left() + i as f32 * (half + 10.), foot.top(), half, 39.),
                                if i == 0 {
                                    ic::CLOCK_COUNTER_CLOCKWISE
                                } else {
                                    ic::MUSIC_NOTES
                                },
                                name,
                                false,
                            ) {
                                self.gallery.open = false;
                                self.go(page);
                                close = true;
                            }
                        }
                    });
                if self.desk.section != 2 {
                    self.connect.hide_code()
                }
            });
        if close || result.should_close() {
            self.engine
                .eq
                .meters
                .store(false, std::sync::atomic::Ordering::Relaxed);
            self.connect.hide_code();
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
        if self.connect.online
            && btn(
                ui,
                166.,
                30.,
                ic::DEVICE_MOBILE,
                "Control remoto activo",
                accent(),
            )
        {
            self.scene.settings = true;
            self.desk.section = 2;
        }
        let mid = 36.;
        let logo_rect = rect(mid - 17., 13., 34., 34.);
        if self.db.reduce_motion || (!self.now.playing && !ui.rect_contains_pointer(logo_rect)) {
            Image::new(&self.logo).paint_at(ui, logo_rect);
        } else {
            let t = ui.input(|i| i.time) as f32 % 5.;
            let active = ui.rect_contains_pointer(logo_rect);
            let blink = (1. - ((t - 0.65) / 0.13).abs()).max(0.);
            let lift = ui.ctx().animate_bool(ui.id().with("cat-wave"), active);
            let pos = logo_rect.center() - vec2(0., lift * 2.);
            let area = Rect::from_center_size(pos, Vec2::splat(34. + lift * 3.));
            Image::new(&self.logo).paint_at(ui, area);
            if blink > 0. {
                for sign in [-1., 1.] {
                    let pt = pos + vec2(0.136 * sign, 0.06) * area.width();
                    ui.painter()
                        .circle_filled(pt, 4.5, Color32::from_rgb(20, 18, 43));
                    ui.painter().rect_filled(
                        Rect::from_center_size(pt, vec2(4., (7. - 6. * blink).max(1.))),
                        2,
                        Color32::from_rgb(43, 217, 194),
                    );
                }
            }
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f32(if t < 0.52 {
                    0.52 - t
                } else if t < 0.79 {
                    0.022
                } else {
                    5.52 - t
                }));
        }
        if hit(ui, rect(mid - 20., 10., 40., 40.), Sense::click())
            .on_hover_text("Nextbox · Inicio")
            .clicked()
        {
            self.feed(Feed::Home)
        }
        for (x, forward, icon, tip, enabled) in [
            (
                mid + 46.,
                false,
                ic::CARET_LEFT,
                "Atrás",
                !self.desk.back.is_empty(),
            ),
            (
                mid + 82.,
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
        let shortcut = !self.scene.settings
            && !self.desk.queue_open
            && self.new_list.is_none()
            && self.adding.is_none()
            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::K));
        let width = (w * 0.39).clamp(312., 528.);
        let x = (w - width) * 0.5;
        let right = x + width;
        let y = 0.;
        {
            let area = rect(x, y + 11., width, 38.);
            block(ui, area, 19, glass::white(10));
            ui.painter().rect_stroke(
                area,
                19,
                Stroke::new(1_f32, glass::white(26)),
                StrokeKind::Inside,
            );
            let input = field(
                ui,
                rect(x + 35., y + 18., width - 72., 26.),
                &mut self.online.input,
                if width < 370. {
                    "Buscar música y artistas"
                } else {
                    "Buscar canciones, artistas y álbumes"
                },
                "music-search",
            );
            if shortcut {
                input.request_focus();
            }
            if btn(
                ui,
                x + 17.,
                y + 30.,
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
                if btn(ui, right - 17., y + 30., ic::X, "Borrar búsqueda", DIM) {
                    self.feed(Feed::Home)
                }
            } else {
                center(ui, pos2(right - 18., y + 30.), "/", 14., DIM);
            }
            if !self.scene.settings
                && !ui.ctx().wants_keyboard_input()
                && ui.input(|i| i.key_pressed(Key::Slash))
            {
                input.request_focus()
            }
        }
        self.bell(ui, w - 80.);
        if btn(ui, w - 38., 30., ic::GEAR_SIX, "Ajustes", WHITE) {
            self.scene.settings = true
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        if self.db.interface=="orbita" {
            block(ui,r,19,glass::white(12));
            prefs::rim(ui,r,19,glass::white(21));
        } else {block(ui, r, 20, Color32::from_rgb(17, 19, 25));}
        let small = self.db.compact || r.width() < 160.;
        let x = r.left() + 8.;
        let w = r.width() - 16.;
        let right = x + w;
        let y = r.top();
        if btn(
            ui,
            x + 20.,
            y + 17.,
            ic::BOOKS,
            "Tamaño de la biblioteca",
            DIM,
        ) {
            self.db.compact = !small;
            self.changed();
        }
        if !small {
            title(ui, x + 46., y + 17., "Biblioteca", 17., WHITE, w - 84.);
            if btn(ui,right-18.,y+17.,ic::CLOCK_COUNTER_CLOCKWISE,"Historial",DIM){self.go(Page::History);}
        }
        let mut scroll = panel(ui, r.with_min_y(y + 46.));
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
                    (Page::Likes, "Favoritas", ic::HEART),
                    (Page::Downloads, "Descargas", ic::DOWNLOAD),

                ] {
                    let pitch = if r.height() < 470. { 34. } else { 42. };
                    let row = rect(x, top, w, pitch - 2.);
                    let res = hit(ui, row, Sense::click());
                    let on = page == self.page
                        && (page != Page::Online || self.online.feed == Feed::Home);
                    if res.hovered() || on {
                        block(
                            ui,
                            row,
                            21,
                            if on {
                                accent().gamma_multiply(0.16)
                            } else {
                                glass::white(14)
                            },
                        );
                    }
                    let c = if on || res.hovered() {
                        WHITE
                    } else {
                        Color32::from_gray(209)
                    };
                    if page == Page::Likes {
                        love_cat(ui, pos2(x + 20., row.center().y), 24.);
                        if !small {
                            center(
                                ui,
                                pos2(right - 20., row.center().y),
                                &self.db.likes.len().to_string(),
                                12.,
                                PINK,
                            );
                        }
                    } else if on {
                        glyph(ui, pos2(x + 20., top + 19.), icon, 19., accent())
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
                if btn(ui, x + 20., top + 18., ic::BROADCAST, "Radio · Orbe", WHITE) {
                    self.desk.radio.open = true;
                }
                if !small {
                    title(ui, x + 42., top + 18., "Radio", 14., WHITE, w - 56.);
                    if hit(ui, rect(x + 39., top, w - 40., 36.), Sense::click()).clicked() {
                        self.desk.radio.open = true;
                    }
                }
                top += 40.;
                block(ui, rect(x + 6., top + 3., w - 12., 1.), 0, glass::white(27));
                top += if r.height() < 470. { 6. } else { 20. };
                if small {
                    if btn(ui,x+20.,top+18.,ic::CLOCK_COUNTER_CLOCKWISE,"Historial",if self.page==Page::History{accent()}else{DIM}){self.go(Page::History);}
                    top+=40.;
                    if btn(ui,x+20.,top+18.,ic::LINK,"Importar música",DIM){self.desk.importer.open=true;self.desk.filter.clear();}
                    top+=40.;
                }
                if !small {
                    title(ui, x + 10., top + 17., "Playlists", 17., WHITE, w - 84.);
                    if btn(ui, right - 56., top + 17., ic::LINK, "Importar música", DIM) {
                        self.desk.importer.open = true;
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
                let q = self.desk.filter.trim().to_lowercase();
                let mut order = self.db.ordered_lists();
                if !small {
                    let trigger = hit(ui, rect(x + 5., top, w - 10., 24.), Sense::click());
                    let labels = [
                        "Personalizado",
                        "Creación reciente",
                        "Nombre",
                        "Más canciones",
                    ];
                    title(
                        ui,
                        x + 10.,
                        top + 12.,
                        labels[self.db.list_sort],
                        13.,
                        if trigger.hovered() { accent() } else { DIM },
                        w - 38.,
                    );
                    center(
                        ui,
                        pos2(right - 19., top + 12.),
                        ic::SORT_ASCENDING,
                        17.,
                        DIM,
                    );
                    if let Some(k) = sort_menu(ui, &trigger, &labels, self.db.list_sort) {
                        self.db.list_sort = k;
                        self.changed();
                    }
                    top += 30.;
                }
                let mut reorder = None;
                for &i in &order {
                    let name = self.db.lists[i].name.clone();
                    if !q.is_empty() && !small && !name.to_lowercase().contains(&q) {
                        continue;
                    }
                    let row = rect(x, top, w, 47.);
                    top += 50.;
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    let res =
                        ui.interact(row, ui.id().with(("playlist", i)), Sense::click_and_drag());
                    if let Some(to) = drop_target(ui, &res, &mut self.desk.studio.dragging, i) {
                        reorder = Some((to, i));
                    }
                    res.context_menu(|ui| {
                        let l = &mut self.db.lists[i];
                        if ui
                            .button(if l.pinned { "Desfijar" } else { "Fijar arriba" })
                            .clicked()
                        {
                            l.pinned = !l.pinned;
                            self.changed();
                            ui.close_menu();
                        }
                        if ui
                            .button(RichText::new("Eliminar playlist").color(Color32::LIGHT_RED))
                            .clicked()
                        {
                            self.desk.remove = Some(i);
                            ui.close_menu();
                        }
                        if ui.button("Editar playlist").clicked() {
                            self.desk.rename = Some(i);
                            self.new_list = Some(name.clone());
                            ui.close_menu();
                        }
                    });
                    if res.hovered() || self.page == Page::List(i) {
                        block(ui, row, 7, glass::white(22))
                    }
                    self.emblem(ui, Page::List(i), rect(x + 4., top - 43., 34., 34.));
                    if !small {
                        title(ui, x + 49., row.center().y - 8., &name, 14., WHITE, w - 56.);
                        text(
                            ui,
                            x + 49.,
                            row.center().y + 10.,
                            &format!(
                                "{}{}",
                                if self.db.lists[i].pinned {
                                    "Fijada · "
                                } else {
                                    ""
                                },
                                quantity(self.db.lists[i].ids.len())
                            ),
                            12.,
                            DIM,
                        );
                    }
                    if res.on_hover_text(name).clicked() {
                        self.go(Page::List(i))
                    }
                }
                if let Some((from, to)) = reorder {
                    self.db.lists[from].pinned = self.db.lists[to].pinned;
                    move_item(&mut order, from, to);
                    self.db.list_order = order;
                    self.db.list_sort = 0;
                    self.changed()
                }
                ui.allocate_space(vec2(w, top - start + 15.));
            });
    }
    fn emblem(&mut self, ui: &Ui, page: Page, r: Rect) {
        let (c, icon) = match page {
            Page::Likes => {
                block(ui, r, 16, Color32::from_rgb(60, 25, 48));
                love_cat(ui, r.center(), r.width() * 0.76);
                return;
            }
            Page::Library => (Color32::from_rgb(0, 97, 74), ic::MUSIC_NOTES),
            Page::Downloads => (accent().gamma_multiply(0.25), ic::DOWNLOAD_SIMPLE),
            Page::History => (Color32::from_rgb(57, 48, 96), ic::CLOCK_COUNTER_CLOCKWISE),

            Page::List(i) => {
                if let Some(tex) = self.playlist_pic(ui, i, 0, r.width() <= 60.) {
                    picture(ui, r, Some(&tex), 8);
                    return;
                }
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
        glyph(
            ui,
            r.center(),
            icon,
            r.width() * 0.46,
            if matches!(page, Page::Library | Page::Downloads) {
                accent()
            } else {
                WHITE
            },
        );
    }
    pub(super) fn sync_queue(&mut self, id: Id) {
        if let Some(order) = &self.connect.ordered {
            let mut a = order.clone();
            let mut b = self.queue.clone();
            a.sort_unstable();
            b.sort_unstable();
            if a != b {
                self.connect.ordered = None;
            }
        }
        self.engine.send(Command::Reorder(
            id,
            self.queue.iter().map(|&i| (i, self.db.input(i))).collect(),
        ));
        // Updating neighbors must not restart a playing video or reset lyrics.
        let mut preview = gallery::Gallery::default();
        preview.transition(&self.queue, None, id, 0.);
        self.gallery.neighbors = preview.neighbors;
        self.cache.plan(&self.db, &self.gallery.neighbors);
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
            Action::Download => {
                self.offline.notice = None;
                self.request_download(id)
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
            Action::Play => self.play_online(i),
            Action::Artist => self.feed(Feed::Artist(s.channel.clone(), s.artist.clone())),
            _ => {
                let id = self.db.register_in_feed(s, &self.online.feed);
                self.changed();
                self.perform(id, action)
            }
        }
    }
    fn menu(&self, res: &Response, i: usize) -> Option<(usize, Action)> {
        let saved = self.saved(i);
        track_menu(res, true, false, saved).map(|a| (i, a))
    }
    fn discover(&mut self, ui: &mut Ui, r: Rect) {
        if !self.online.started {
            self.feed(Feed::Home)
        }
        if self.online.failed && self.online.profile.is_none() {
            if let Feed::Artist(channel,name)=&self.online.feed {
                // Retain known songs and cached artwork during a provider outage.
                let channel=channel.clone();
                let name=name.clone();
                let key=name.to_lowercase();
                let mut rows:Vec<_>=self.db.remote.iter().filter(|(_,s)|
                    (!channel.is_empty() && s.channel==channel) || (!key.is_empty() && s.artist.to_lowercase()==key)
                ).collect();
                rows.sort_unstable_by_key(|(id,_)|std::cmp::Reverse(**id));
                self.online.songs=rows.into_iter().take(60).map(|(_,s)|s.clone()).collect();
                self.online.profile=Some(catalog::Profile{channel,name,..Default::default()});
            }
        }
        if let Some(info) = self.online.profile.clone() {
            self.profile(ui, r, info);
            return;
        }
        if self.online.loading && matches!(self.online.feed,Feed::Artist(_, _)) {
            explore::loading_artist(ui,r);
            return
        }
        self.explore(ui, r);
    }
    fn collection(&mut self, ui: &mut Ui, r: Rect) {
        if let Some(ids)=self.desk.delete_copies.take().filter(|_|self.page==Page::Downloads) {
            let mut yes=false;
            let mut cancel=false;
            let modal=Modal::new("remove-downloads".into()).frame(prefs::surface(ui.ctx())).show(ui.ctx(),|ui|{
                ui.set_width(360.);
                ui.heading(format!("¿Borrar {} copias locales?",ids.len()));
                ui.label("Conservarás las canciones en tus playlists y favoritas. Para escucharlas sin conexión tendrás que descargarlas de nuevo.");
                ui.add_space(8.);
                ui.horizontal(|ui|{
                    cancel=ui.button("Cancelar").clicked();
                    yes=ui.button("Borrar del equipo").clicked();
                });
            });
            if yes {
                let removed=ids.iter().filter(|&&id|self.remove_saved(id)).count();
                self.desk.selected=None;
                self.filter();
                self.note(format!("Copias eliminadas · {removed} de {}",ids.len()));
            } else if !cancel && !modal.should_close() {
                self.desk.delete_copies=Some(ids);
            }
        }
        let (name, color) = match self.page {
            Page::Likes => ("Favoritas", Color32::from_rgb(161, 48, 92)),
            Page::Library => ("Canciones", Color32::from_rgb(22, 90, 75)),
            Page::Downloads => ("Descargas", Color32::from_rgb(18, 96, 110)),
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
        let palette = match self.page {
            Page::Likes => [
                Color32::from_rgb(95, 88, 119),
                Color32::from_rgb(152, 129, 151),
            ],
            Page::Downloads => [Color32::from_rgb(64, 67, 99), accent()],
            _ => palette,
        };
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
        if let Page::List(i) = self.page {
            if let Some(tex) = self.playlist_pic(ui, i, 1, false) {
                let banner = r.with_max_y(y + 29.);
                let ratio = banner.aspect_ratio() / (1200. / 360.);
                let size = vec2(ratio.min(1.), (1. / ratio).min(1.));
                ui.painter().image(
                    tex.id(),
                    banner,
                    Rect::from_center_size(pos2(0.5, 0.5), size),
                    WHITE,
                );
                block(ui, banner, 0, Color32::from_black_alpha(123));
            }
            if hit(ui, rect(x, top, w, d), Sense::click())
                .on_hover_text("Editar portada, banner y nombre")
                .clicked()
            {
                self.desk.rename = Some(i);
                self.new_list = Some(name.clone());
            }
        }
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
            &format!("{}  •  {}", "Nextbox", quantity(self.visible.len())),
            14.,
            WHITE,
        );
        if self.page == Page::Downloads {
            if let Some((id, pct, left)) = self.offline.transfer() {
                let bar = rect(tx, top + d + 1., end - tx, 5.);
                block(ui, bar, 3, glass::white(55));
                block(
                    ui,
                    bar.with_max_x(tx + bar.width() * pct as f32 / 100.),
                    3,
                    accent(),
                );
                title(
                    ui,
                    tx,
                    top + d + 15.,
                    &format!(
                        "{}  ·  {}%  ·  {} en cola",
                        self.db.tracks[id].title, pct, left
                    ),
                    13.,
                    WHITE,
                    end - tx,
                );
            }
        }
        if play_button(ui, pos2(x + 24., y), 48., true, WHITE) {
            self.play(0, false)
        }
        if btn(ui, x + 81., y, ic::SHUFFLE, "Reproducción aleatoria", DIM) {
            self.play(0, true)
        }
        if let Page::List(i) = self.page {
            if btn(ui, x + 123., y, ic::PENCIL_SIMPLE, "Editar playlist", DIM) {
                self.desk.rename = Some(i);
                self.new_list = Some(name.clone());
            }
        }
        let mut sort_width = 0.;
        let collection = match self.page {
            Page::List(k) => Some(Some(k)),
            Page::Likes => Some(None),
            _ => None,
        };
        if let Some(list) = collection {
            let prefs = match list {
                Some(i) => &mut self.db.lists[i],
                None => &mut self.db.favorites,
            };
            let labels = [
                "Personalizado",
                "Más recientes",
                "Título",
                "Artista",
                "Álbum",
                "Duración",
            ];
            let order = prefs.order;
            sort_width = if w > 650. { 112. } else { 38. };
            let area = rect(end - sort_width + 4., y - 16., sort_width - 4., 32.);
            if w > 650. {
                title(ui, area.left() + 35., y, "Ordenar", 14., WHITE, 70.);
            }
            let trigger = hit(ui, area, Sense::click());
            block(
                ui,
                area,
                16,
                glass::white(if trigger.hovered() { 38 } else { 17 }),
            );
            center(
                ui,
                area.left_center() + vec2(18., 0.),
                if prefs.descending {
                    ic::SORT_DESCENDING
                } else {
                    ic::SORT_ASCENDING
                },
                17.,
                accent(),
            );
            let trigger = trigger.on_hover_text(format!("Ordenar · {}", labels[order]));
            if let Some(k) = sort_menu(ui, &trigger, &labels, order) {
                prefs.descending = k != 0 && k == order && !prefs.descending;
                prefs.order = k;
                self.filter();
                self.changed();
            }
        }
        let downloads = self.page==Page::Downloads;
        if let Some(k) = collection.or_else(||downloads.then_some(None)) {
            if self.desk.selected.as_ref().is_some_and(|v| v.0 != k) {
                self.desk.selected = None;
            }
            let select = if w > 650. {
                chip(
                    ui,
                    rect(end - sort_width - 114., y - 16., 110., 32.),
                    if self.desk.selected.is_some() {
                        "Listo"
                    } else {
                        "Seleccionar"
                    },
                    self.desk.selected.is_some(),
                )
            } else {
                btn(
                    ui,
                    end - sort_width - 16.,
                    y,
                    ic::CHECKS,
                    "Seleccionar canciones",
                    if self.desk.selected.is_some() {
                        accent()
                    } else {
                        DIM
                    },
                )
            };
            if select {
                self.desk.selected = if self.desk.selected.is_some() {
                    None
                } else {
                    Some((k, Default::default()))
                };
            }
            sort_width += if w > 650. { 118. } else { 38. };
            if let Some(k) = k {
                let choice = flyout(
                    ui,
                    pos2(x + 164., y),
                    32.,
                    &[
                        (ic::LINK, "Copiar enlace", false),
                        (ic::TRASH, "Eliminar playlist", true),
                    ],
                    false,
                );
                if choice == Some(true) {
                    self.desk.remove = Some(k)
                } else if choice == Some(false) {
                    match crate::imports::share(&self.db, k) {
                        Ok(link) => {
                            ui.ctx().copy_text(link);
                            self.note("Enlace de Nextbox copiado")
                        }
                        Err(e) => self.note(e),
                    }
                }
            }
        } else {
            self.desk.selected = None
        }
        let width = (w * 0.45).min(241.).min(w - 190. - sort_width).max(48.);
        block(
            ui,
            rect(end - sort_width - width, y - 17., width, 34.),
            6,
            glass::white(17),
        );
        center(
            ui,
            pos2(end - sort_width - width + 19., y),
            ic::MAGNIFYING_GLASS,
            18.,
            DIM,
        );
        if field(
            ui,
            rect(end - sort_width - width + 35., y - 12., width - 44., 24.),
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
        if let Some((k, set)) = &mut self.desk.selected {
            if downloads || !self.query.is_empty() {
                let shown: std::collections::HashSet<_> = self.visible.iter().copied().collect();
                set.retain(|id| shown.contains(id));
            }
            let n = set.len();
            if chip(
                ui,
                rect(x, y + 34., 95., 30.),
                &format!("Todas · {n}"),
                false,
            ) {
                if n == self.visible.len() {
                    set.clear()
                } else {
                    *set = self.visible.iter().copied().collect()
                }
            }
            let mut op = 0;
            let mut target = None;
            if w >= 550. {
                ui.scope_builder(
                    UiBuilder::new().max_rect(rect(x + 425., y + 34., 120., 30.)),
                    |ui| {
                        ui.menu_button("Añadir a playlist", |ui| {
                            if self.db.lists.is_empty() {
                                ui.weak("Crea una playlist primero");
                            }
                            for (i, l) in self.db.lists.iter().enumerate() {
                                if ui.button(&l.name).clicked() {
                                    target = Some(i);
                                    ui.close_menu();
                                }
                            }
                        });
                    },
                );
            }
            if let Some(i) = target {
                let list = &mut self.db.lists[i];
                let mut seen: std::collections::HashSet<_> = list.ids.iter().copied().collect();
                list.ids.extend(
                    self.visible
                        .iter()
                        .copied()
                        .filter(|id| set.contains(id) && seen.insert(*id)),
                );
                self.desk.selected = None;
                self.changed();
                self.filter();
                self.note("Selección guardada");
                return;
            }
            if downloads {
                if chip(ui,rect(x+102.,y+34.,132.,30.),"Borrar copias",false) && n>0 {
                    self.desk.delete_copies=Some(set.iter().copied().collect());
                }
            } else {
            for (j, label) in ["Descargar", "Borrar copias", "Quitar de lista"]
                .iter()
                .enumerate()
            {
                if chip(
                    ui,
                    rect(x + 100. + j as f32 * 107., y + 34., 103., 30.),
                    label,
                    false,
                ) && n > 0
                {
                    op = j + 1
                }
            }
            }
            if op > 0 {
                let (k, ids) = (*k, set.clone());
                let mut count = 0;
                for id in self.visible.clone().into_iter().filter(|v| ids.contains(v)) {
                    if op == 1 && self.db.remote.contains_key(&id) && !self.db.offline.contains(&id)
                    {
                        self.request_download(id);
                        count += 1;
                    }
                    if op == 2 && self.remove_saved(id) {
                        count += 1;
                    }
                }
                if op == 3 {
                    if let Some(k) = k {
                        self.db.lists[k].ids.retain(|v| !ids.contains(v));
                    } else {
                        self.db.likes.retain(|v| !ids.contains(v));
                        self.db.repair_favorites();
                    }
                    self.changed();
                    count = n;
                }
                self.desk.selected = None;
                self.filter();
                self.note(format!("Canciones procesadas · {count}"));
                return;
            }
        } else {
            text(ui, x + 12., y + 50., "#", 14., DIM);
            text(ui, x + 43., y + 50., "Título", 14., DIM);
            if show_album {
                text(ui, album, y + 50., "Álbum", 14., DIM);
            }
            center(ui, pos2(end - 68., y + 50.), ic::CLOCK, 17., DIM);
        }
        block(ui, rect(x, y + 67., w, 1.), 0, glass::white(37));
        if self.visible.is_empty() {
            let msg = if !self.query.is_empty() {
                "No hay coincidencias."
            } else {
                match self.page {
                    Page::Library => "Arrastra canciones a esta ventana.",
                    Page::Downloads => {
                        "Usa los tres puntos de una canción y elige Descargar / gestionar."
                    }
                    Page::Likes => "Pulsa el corazón de una canción para guardarla aquí.",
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
        let mut reorder = None;
        let mut remove = None;

        ScrollArea::vertical()
            .auto_shrink([false, true])
            .drag_to_scroll(false)
            .id_salt((self.page, &self.query))
            .show_rows(&mut list, 56., self.visible.len(), |ui, range| {
                for i in range {
                    let id = self.visible[i];
                    let (row, _) = ui.allocate_exact_size(vec2(w, 56.), Sense::hover());
                    let cy = row.center().y;
                    let res = ui.interact(
                        row.with_max_x(end - 128.),
                        ui.id().with(("song", i, id)),
                        Sense::click_and_drag(),
                    );
                    if collection.is_some() && self.desk.selected.is_none() {
                        if let Some(from) = drop_target(ui, &res, &mut self.desk.studio.track, id) {
                            reorder = Some((from, id));
                        }
                    }
                    if self.db.offline.contains(&id) {
                        glyph(ui, pos2(end - 107., cy), ic::DOWNLOAD_SIMPLE, 17., accent());
                        hit(ui, rect(end - 119., cy - 12., 24., 24.), Sense::hover())
                            .on_hover_text("Disponible sin conexión");
                    }
                    let current = self.now.id == Some(id);
                    if res.hovered() || current {
                        block(
                            ui,
                            row,
                            5,
                            glass::white(if res.hovered() { 25 } else { 12 }),
                        );
                    }
                    if let Some((_, set)) = &mut self.desk.selected {
                        if res.clicked() && !set.remove(&id) {
                            set.insert(id);
                        }
                        let yes = set.contains(&id);
                        if yes {
                            block(ui, row, 8, accent().gamma_multiply(0.16));
                        }
                        glyph(
                            ui,
                            pos2(x + 16., cy),
                            if yes { ic::CHECK_CIRCLE } else { ic::CIRCLE },
                            19.,
                            if yes { accent() } else { DIM },
                        );
                    } else if res.hovered() {
                        glyph(ui, pos2(x + 16., cy), ic::PLAY, 17., WHITE)
                    } else if current && self.now.playing {
                        let t = if self.db.reduce_motion {
                            0.
                        } else {
                            ui.ctx().request_repaint_after(Duration::from_millis(65));
                            ui.input(|i| i.time) as f32
                        };
                        for j in 0..4 {
                            let h = 5.
                                + (t * (3.8 + j as f32 * 0.5) + j as f32 * 1.42).sin().abs() * 12.;
                            block(
                                ui,
                                rect(x + 8. + j as f32 * 4.7, cy - h / 2., 2.8, h),
                                2,
                                accent(),
                            );
                        }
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
                        if current { accent() } else { WHITE },
                        space,
                    );
                    title(ui, x + 96., cy + 11., &t.artist, 13., DIM, space);
                    if show_album {
                        let album_name = if self.db.offline.contains(&id) && t.album == "En línea"
                        {
                            "Sin conexión"
                        } else {
                            &t.album
                        };
                        title(ui, album, cy, album_name, 13., DIM, end - 135. - album);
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
                    if self.desk.selected.is_some() {
                        continue;
                    }
                    let saved = self.db.likes.contains(&id);
                    if let Some(action) =
                        track_menu(&res, self.db.remote.contains_key(&id), false, saved)
                    {
                        select = Some((i, action));
                    }
                    if let Some(a) = row_menu(
                        ui,
                        pos2(end - 22., cy),
                        self.db.remote.contains_key(&id),
                        saved,
                        matches!(self.page, Page::List(_)),
                    ) {
                        if a == Action::Remove {
                            remove = Some(id)
                        } else {
                            select = Some((i, a));
                        }
                    }
                }
            });
        if self.page == Page::Likes {
            if let Some((from, to)) = reorder {
                let mut v = self.db.ordered_likes();
                move_item(&mut v, from, to);
                self.db.favorites.ids = v;
                self.db.favorites.order = 0;
                self.filter();
                self.changed();
            }
        }
        if let Page::List(k) = self.page {
            if let Some((from, to)) = reorder {
                let mut v = self.db.ordered_songs(k);
                move_item(&mut v, from, to);
                self.db.lists[k].ids = v;
                self.db.lists[k].order = 0;
                self.filter();
                self.changed();
            }
            if let Some(id) = remove {
                self.db.lists[k].ids.retain(|&n| n != id);
                self.filter();
                self.changed();
            }
        }
        if let Some((i, act)) = select {
            if act == Action::Play {
                self.play(i, false)
            } else {
                self.perform(self.visible[i], act)
            }
        }
    }
    fn details(&mut self, ui: &mut Ui, r: Rect) {
        block(ui, r, 20, PANEL);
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
            if self.now.live.is_some() {
                "Radio"
            } else if active.is_some() {
                "En reproducción"
            } else {
                "Sugerencias"
            },
            16.,
            WHITE,
            w - 106.,
        );
        if self.now.live.is_some() {
            center(ui, r.center(), ic::BROADCAST, 57., accent());
            if chip(
                ui,
                Rect::from_center_size(r.center() + vec2(0., 60.), vec2(151., 34.)),
                "Radio del mundo",
                false,
            ) {
                self.desk.radio.open = true;
            }
            return;
        }
        if let Some(id) = active {
            if let Some(a) = dots(
                ui,
                pos2(end - 81., y),
                self.db.remote.contains_key(&id),
                self.db.likes.contains(&id),
            ) {
                if a == Action::Play {
                    self.toggle()
                } else {
                    self.perform(id, a)
                }
            }
        }
        if active.is_some() && btn(ui, end - 47., y, ic::ARROWS_OUT_SIMPLE, "Ampliar", DIM) {
            self.gallery.open = true
        }
        if btn(ui, end - 12., y, ic::X, "Cerrar panel", DIM) {
            self.db.hide_panel = true;
            self.changed();
        }
        let focus = self.scene.focus;
        let side = w.min((r.height() - if active.is_some() { 308. } else { 234. }).max(89.));
        let art = rect(x + (w - side) * 0.5, r.top() + 58., side, side);
        let cy = art.bottom() + 33.;
        let (name, artist) = if let Some(id) = active {
            self.cover(ui, art, id);
            let t = &self.db.tracks[id];
            (t.title.clone(), t.artist.clone())
        } else if let Some(s) = self.online.songs.get(focus) {
            picture(ui, art, self.online.pics.get(&s.id), 7);
            (s.name.clone(), s.artist.clone())
        } else if self.online.loading && self.page == Page::Online {
            motion::skeleton(ui, art, 9);
            motion::skeleton(ui, rect(x, cy - 8., w * 0.71, 16.), 8);
            motion::skeleton(ui, rect(x, cy + 20., w * 0.43, 10.), 5);
            return;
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
                accent(),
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
        let link = hit(ui, rect(x, cy + 13., w - 40., 26.), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Ver artista");
        title(
            ui,
            x,
            cy + 25.,
            &artist,
            14.,
            if link.hovered() { accent() } else { DIM },
            w - 43.,
        );
        if link.clicked() {
            if let Some(id) = active {
                self.open_artist(id)
            } else {
                self.song_action(focus, Action::Artist)
            }
            return;
        }
        if self.now.loading {
            motion::skeleton(ui, rect(x, cy + 45., w, 4.), 2);
        }
        if let Some(id) = active {
            self.save_button(ui, pos2(end - 13., cy + 9.), id)
        } else if btn(
            ui,
            end - 13.,
            cy + 10.,
            ic::HEART,
            "Favoritas",
            if self.saved(focus) { PINK } else { DIM },
        ) {
            let id = self
                .db
                .register_in_feed(&self.online.songs[focus], &self.online.feed);
            self.like(id)
        }
        let mut top = cy + 50.;
        if let Some(id) = active {
            for (k, label) in ["Cola", "Letra", "Artista"].iter().enumerate() {
                if chip(
                    ui,
                    rect(x + k as f32 * (w + 5.) / 3., top, (w - 10.) / 3., 29.),
                    label,
                    self.desk.panel_tab == k,
                ) {
                    self.desk.panel_tab = k;
                }
            }
            top += 39.;
            let area = rect(x, top, w, r.bottom() - top - 16.);
            if self.desk.panel_tab == 1 {
                self.preview_lines(ui, area, id, false);
                if hit(ui, area, Sense::click())
                    .on_hover_text("Ampliar letra")
                    .clicked()
                {
                    if self.db.interface=="orbita" {self.db.orbit_stage=0;}
                    self.custom_mode(gallery::Mode::Lyrics);
                    self.gallery.open = true;
                    self.changed();
                }
                return;
            }
            if self.desk.panel_tab == 2 {
                block(ui, area, 14, glass::white(12));
                let key = self
                    .db
                    .remote
                    .get(&id)
                    .map(|s| s.channel.clone())
                    .unwrap_or_default();
                let busy =
                    self.desk
                        .card
                        .load(ui.ctx(), &key, &artist, self.online.profile.as_ref());
                let key = self
                    .desk
                    .card
                    .info
                    .as_ref()
                    .map(|p| &p.channel)
                    .filter(|k| !k.is_empty())
                    .cloned()
                    .unwrap_or(key);
                let face=self.online.request_face(&key,&artist);
                let mut body = panel(ui, area.shrink(9.));
                let mut follow = false;
                let mut open = None;
                let mut retry = false;
                ScrollArea::vertical()
                    .id_salt(("artist-info", &key, &artist))
                    .show(&mut body, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.;
                        let r = band(ui, 58.);
                        picture(
                            ui,
                            rect(r.left(), r.top(), 54., 54.),
                            self.online.portraits.get(&face).or_else(|| self.texture(id)),
                            27,
                        );
                        title(
                            ui,
                            r.left() + 64.,
                            r.top() + 11.,
                            &artist,
                            16.,
                            WHITE,
                            r.width() - 66.,
                        );
                        let followed = self.db.follows.iter().any(|(_, n)| *n == artist);
                        follow = chip(
                            ui,
                            rect(r.left() + 64., r.top() + 28., 98., 27.),
                            if followed { "Siguiendo" } else { "+ Seguir" },
                            followed,
                        );
                        if busy {
                            for i in 0..4 {
                                let r = band(ui, 10.);
                                motion::skeleton(ui, r.with_max_x(r.right() - i as f32 * 12.), 5);
                            }
                        } else if let Some(info) = &self.desk.card.info {
                            for (num, what) in [
                                (&info.monthly, "oyentes al mes"),
                                (&info.subs, "suscriptores"),
                            ] {
                                let n = explore::counter(num);
                                if !n.is_empty() {
                                    ui.colored_label(accent(), format!("{n}  {what}"));
                                }
                            }
                            if !info.bio.is_empty() {
                                let bio = info.bio.split(['.', '\n']).next().unwrap_or("");
                                let mut brief = bio.chars().take(102).collect::<String>();
                                brief.push_str(if brief == bio { "." } else { "…" });
                                ui.label(RichText::new(brief).color(DIM));
                            }
                        } else {
                            ui.weak("Perfil no disponible");
                            retry = ui.button("Reintentar").clicked();
                        }
                        if ui.button("Ver perfil y discografía").clicked() {
                            open = Some(Feed::Artist(key.clone(), artist.clone()))
                        }
                    });
                if retry {
                    self.desk.card = Default::default();
                }
                if follow {
                    self.follow(key, artist);
                }
                if let Some(feed) = open {
                    self.feed(feed);
                }
                return;
            }
        }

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
                self.show_queue()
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
            .and_then(|id| {
                (self.queue.get(self.now.index) == Some(&id))
                    .then_some(self.now.index)
                    .or_else(|| self.queue.iter().position(|&i| i == id))
            })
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
        if first >= count || group.height() < 50. {
            return;
        }
        let mut list = panel(ui, group.with_min_y(top + 46.));
        ScrollArea::vertical()
            .id_salt(("side-queue", active, first))
            .show_rows(&mut list, 56., count - first, |ui, rows| {
                let start = rows.start;
                let top = ui.cursor().top();
                for j in rows {
                    let i = first + j;
                    let cy = top + 28. + (j - start) as f32 * 56.;
                    let row = rect(x + 5., cy - 27., w - 10., 54.);
                    let h = hit(ui, row.with_max_x(end - 36.), Sense::click());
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
                    title(ui, x + 66., cy - 9., name, 14., WHITE, w - 107.);
                    title(ui, x + 66., cy + 11., artist, 13., DIM, w - 107.);
                    let (radio, saved) = if active.is_some() {
                        (
                            self.db.remote.contains_key(&self.queue[i]),
                            self.db.likes.contains(&self.queue[i]),
                        )
                    } else {
                        (true, self.saved(i))
                    };
                    if let Some(action) = dots(ui, pos2(end - 20., cy), radio, saved) {
                        if active.is_some() {
                            if action == Action::Play {
                                self.engine.send(Command::Jump(i))
                            } else {
                                self.perform(self.queue[i], action)
                            }
                        } else {
                            self.song_action(i, action)
                        }
                        return;
                    }
                    if h.clicked() {
                        if active.is_some() {
                            self.engine.send(Command::Jump(i))
                        } else {
                            self.play_online(i)
                        }
                    }
                }
            });
    }
    pub(super) fn mix_queue(&mut self) {
        if self.now.id.is_some() {
            self.set_shuffle(self.connect.ordered.is_none());
        } else if self.page == Page::Online && !self.online.songs.is_empty() {
            self.queue = self
                .online
                .songs
                .iter()
                .map(|s| self.db.register_in_feed(s, &self.online.feed))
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
        if self.db.interface=="orbita" {
            let dock=rect(8.,y+5.,w-16.,74.);
            block(ui,dock,18,glass::white(14));
            prefs::rim(ui,dock,18,glass::white(24));
        } else {block(ui, rect(0., y, w, 84.), 0, BG);}
        let mid = w / 2.;
        let cy = y + 42.;
        let span = (w - if w >= 1080. { 596. } else { 530. }).clamp(290., 635.);
        let left = mid - span / 2.;
        let r = rect(16., cy - 28., 56., 56.);
        if let Some(name) = &self.now.live {
            let res = hit(ui, rect(16., cy - 28., left - 22., 56.), Sense::click());
            block(ui, r, 15, Color32::from_rgb(23, 61, 67));
            center(ui, r.center(), ic::BROADCAST, 26., accent());
            title(ui, 86., cy - 10., name, 15., WHITE, left - 99.);
            text(
                ui,
                86.,
                cy + 12.,
                if self.now.loading {
                    "Conectando…"
                } else {
                    "Radio en directo"
                },
                13.,
                accent(),
            );
            if res.clicked() {
                self.desk.radio.open = true;
            }
            let stop = hit(
                ui,
                Rect::from_center_size(pos2(mid, cy), Vec2::splat(42.)),
                Sense::click(),
            );
            ui.painter().circle_filled(stop.rect.center(), 21., WHITE);
            glyph(ui, stop.rect.center(), ic::STOP, 18., BG);
            if stop.on_hover_text("Detener radio").clicked() {
                self.toggle();
            }
            if button(
                ui,
                rect(mid + 45., cy - 17., 126., 34.),
                ic::GLOBE,
                "Emisoras",
                false,
            ) {
                self.desk.radio.open = true;
            }
            if btn(
                ui,
                w - 156.,
                cy,
                ic::SPEAKER_HIGH,
                "Silenciar o activar sonido",
                DIM,
            ) {
                self.muted = !self.muted;
                self.adjust();
            }
            if let Some(v) = slider(
                ui,
                rect(w - 130., cy - 12., 100., 24.),
                if self.muted { 0. } else { self.db.volume() },
            ) {
                self.muted = false;
                self.db.volumes[0] = v;
                self.adjust();
            }
            return;
        }
        if let Some(id) = self.now.id {
            picture(ui, r, self.art.as_ref().or_else(|| self.texture(id)), 5);
            if hit(ui, r, Sense::click())
                .on_hover_text("Ampliar reproductor · F11")
                .clicked()
            {
                self.gallery.open = true;
            }
            let t = &self.db.tracks[id];
            let width = left - 98.;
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
        } else if self.page == Page::Online && self.scene.focus < self.online.songs.len() {
            let i = self.scene.focus;
            if btn(ui, mid - 135., row, ic::LIST_PLUS, "Añadir a playlist", DIM) {
                self.song_action(i, Action::Playlist)
            }
            if btn(
                ui,
                mid + 135.,
                row,
                ic::HEART,
                "Favoritas",
                if self.saved(i) { PINK } else { DIM },
            ) {
                self.song_action(i, Action::Save)
            }
        }
        if btn(
            ui,
            mid - 92.,
            row,
            ic::SHUFFLE,
            "Mezclar las siguientes",
            if self.connect.ordered.is_some() {
                accent()
            } else {
                DIM
            },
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
                accent()
            },
        ) {
            self.repeat = self.repeat.next();
            self.engine.send(Command::Repeat(self.repeat))
        }
        if self.repeat != Repeat::Off {
            ui.painter()
                .circle_filled(pos2(mid + 92., row + 15.), 2., accent());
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
                if self.db.hide_panel { DIM } else { accent() },
            )
        {
            self.db.hide_panel = !self.db.hide_panel;
            self.changed();
        }
        if self.now.id.is_some()
            && btn(
                ui,
                w - if w >= 1080. { 283. } else { 249. },
                cy,
                ic::PICTURE_IN_PICTURE,
                "Minirreproductor · Ctrl + Mayús + M",
                DIM,
            )
        {
            self.desk.mini = true;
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
                if self.db.interface=="orbita" {self.db.orbit_stage=0;}
                self.custom_mode(gallery::Mode::Lyrics);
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
            if self.desk.queue_open { accent() } else { DIM },
        ) {
            self.show_queue()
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
        self.bubbles(&mut pane, r, &items, &mut select, &mut toggle);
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
                let mut y = self.artist_banner(ui, r, top, &info, palette);
                let on = self.db.follows.iter().any(|(k, n)| {
                    if k.is_empty() || info.channel.is_empty() { n.to_lowercase()==info.name.to_lowercase() } else { *k==info.channel }
                });
                if !self.online.songs.is_empty()
                    && play_button(ui, pos2(x + 22., y), 44., true, WHITE)
                {
                    action = Some((0, Action::Play))
                }
                if let Some(a) = (!self.online.songs.is_empty()).then(||dots(ui, pos2(x + 336., y), true, self.saved(0))).flatten()
                {
                    action = Some((0, a));
                }
                if !self.online.songs.is_empty() && btn(ui, x + 377., y, ic::SHUFFLE, "Mezclar populares", DIM)
                {
                    self.queue = self
                        .online
                        .songs
                        .iter()
                        .map(|s| self.db.register_in_feed(s, &self.online.feed))
                        .collect();
                    fastrand::shuffle(&mut self.queue);
                    self.start_queue(0);
                    self.changed();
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
                if self.online.failed || self.online.songs.is_empty() {
                    title(ui,x,y,if self.online.loading {"Actualizando perfil…"}else{"El catálogo no devolvió canciones."},15.,DIM,w-130.);
                    if !self.online.loading && chip(ui,rect(x+w-115.,y-16.,115.,32.),"Reintentar",false) {
                        self.online.request(self.online.feed.clone());
                    }
                    y+=47.;
                }
                if !self.online.songs.is_empty() {
                    title(ui, x, y, if self.online.failed || self.online.loading {"En tu biblioteca"} else {"Populares"}, 22., WHITE, w);
                    y += 28.;
                    for i in 0..self.online.songs.len() {
                        let row = rect(x, y, w, 54.);
                        if ui.is_rect_visible(row) {
                            action = action.or(self.song_line(ui, row, i));
                        }
                        y += 56.;
                    }
                }
                self.releases(ui, rect(x, y, w, 0.), &info, &mut y, &mut go);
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

fn move_item(order: &mut Vec<usize>, from: usize, to: usize) {
    if let (Some(i), Some(j)) = (
        order.iter().position(|&a| a == from),
        order.iter().position(|&a| a == to),
    ) {
        order.remove(i);
        order.insert(j, from);
    }
}
fn drop_target(ui: &Ui, res: &Response, drag: &mut Option<usize>, key: usize) -> Option<usize> {
    if res.drag_started() {
        *drag = Some(key);
    }
    if let Some(from) = *drag {
        if ui.input(|i| i.pointer.primary_down() || i.pointer.primary_released()) {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            if key != from && ui.rect_contains_pointer(res.rect) {
                block(ui, res.rect, 7, accent().gamma_multiply(0.18));
                if ui.input(|i| i.pointer.primary_released()) {
                    return drag.take();
                }
            }
        } else {
            *drag = None;
        }
    }
    None
}
fn sort_menu(ui: &mut Ui, res: &Response, labels: &[&str], order: usize) -> Option<usize> {
    let key = res.id.with("sort");
    if res.clicked() {
        ui.memory_mut(|m| m.toggle_popup(key));
    }
    egui::popup_below_widget(ui, key, res, PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(196.);
        ui.spacing_mut().item_spacing.y = 3.;
        let mut chosen = None;
        for (k, label) in labels.iter().enumerate() {
            let icon = match *label {
                "Título" | "Nombre" => ic::TEXT_T,
                "Artista" => ic::MICROPHONE,
                "Álbum" => ic::VINYL_RECORD,
                "Duración" => ic::CLOCK,
                "Más recientes" => ic::CLOCK_COUNTER_CLOCKWISE,
                _ => ic::LIST,
            };
            let r = band(ui, 32.);
            let row = hit(ui, r, Sense::click());
            if row.hovered() || k == order {
                block(ui, r, 9, glass::white(if row.hovered() { 32 } else { 18 }));
            }
            let c = if k == order { accent() } else { WHITE };
            center(ui, r.left_center() + vec2(17., 0.), icon, 17., c);
            text(ui, r.left() + 35., r.center().y, label, 14., c);
            if k == order {
                center(ui, r.right_center() - vec2(16., 0.), ic::CHECK, 15., c);
            }
            if row.clicked() {
                chosen = Some(k);
            }
        }
        chosen
    })
    .flatten()
}

#[cfg(test)]
mod checks {
    use super::*;
    #[test]
    fn custom_timer_and_cancel_in_small_window() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None, vec![]);
        app.desk.custom = 37;
        app.scene.settings = true;
        let input = |app: &mut App, p: Pos2, press: Option<bool>| {
            let mut i = RawInput {
                screen_rect: Some(rect(0., 0., 850., 545.)),
                ..Default::default()
            };
            i.events.push(Event::PointerMoved(p));
            if let Some(pressed) = press {
                i.events.push(Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let _ = ctx.run(i, |ctx| app.options(ctx));
        };
        for _ in 0..4 {
            input(&mut app, Pos2::ZERO, None);
        }
        for n in 0..2 {
            let p = ctx.data(|d| d.get_temp::<[Pos2; 2]>("timer-test".into()).unwrap()[n]);
            assert!(rect(0., 0., 850., 545.).contains(p));
            for down in [None, None, None, Some(true), Some(false)] {
                input(&mut app, p, down);
            }
            if n == 0 {
                assert_eq!(app.desk.minutes, 37);
                assert!(
                    app.desk
                        .sleep
                        .unwrap()
                        .duration_since(Instant::now())
                        .as_secs()
                        > 2210
                );
            } else {
                assert!(app.desk.sleep.is_none())
            }
        }
    }
    #[test]
    fn deletion_repairs_indices_and_keeps_queue() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None, vec![]);
        for label in ["a", "b", "c"] {
            app.db.add_list(label).unwrap();
        }
        app.set_page(Page::List(2));
        app.desk
            .back
            .push(Location(Page::List(1), Feed::Home, false));
        app.desk
            .forward
            .push(Location(Page::List(2), Feed::Home, false));
        app.queue = vec![0, 1];
        app.remove_playlist(1);
        assert!(
            app.page == Page::List(1)
                && app.desk.back.is_empty()
                && app.desk.forward[0].0 == Page::List(1)
        );
        assert_eq!(app.db.list_order, vec![1, 0]);
        assert_eq!(app.queue, vec![0, 1]);
    }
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
        app.show_queue();
        app.edit_queue(3, Action::Next);
        assert_eq!(app.queue, [0, 1, 3, 2]);
        app.edit_queue(4, Action::Enqueue);
        app.edit_queue(2, Action::Remove);
        app.edit_queue(1, Action::Remove);
        assert_eq!(app.queue, [0, 1, 3, 4]);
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
        app.show_queue();
        assert!(!app.desk.forward.is_empty() && app.desk.queue_open && app.page == Page::Online);
    }
}

#[test]
fn featured_advances_under_resting_pointer() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, None, vec![]);
    app.online.started = true;
    app.set_page(Page::Online);
    for id in ["abcdefghijk", "01234567890"] {
        app.online.songs.push(catalog::Song {
            id: id.into(),
            name: "Nube".into(),
            artist: "Test".into(),
            channel: String::new(),
            art: String::new(),
        });
    }
    for time in [0., 3., 6., 8.] {
        let input = RawInput {
            time: Some(time),
            screen_rect: Some(rect(0., 0., 1280., 740.)),
            events: vec![Event::PointerMoved(pos2(522., 189.))],
            ..Default::default()
        };
        let _ = ctx.run(input, |c| app.window(c));
    }
    assert_eq!(app.desk.featured, 1);
}
#[test]
fn artist_link_in_side_panel_preserves_current_track() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, None, vec![]);
    app.db.hide_panel = false;
    app.online.started = true;
    let id = app.db.register(&catalog::Song {
        id: "abcdefghijk".into(),
        name: "Nube".into(),
        artist: "Marea".into(),
        channel: "UCtest".into(),
        art: String::new(),
    });
    app.now.id = Some(id);
    app.queue = vec![id];
    let pos = pos2(1078., 440.);
    for pressed in [None, None, Some(true), Some(false)] {
        let mut input = RawInput {
            screen_rect: Some(rect(0., 0., 1280., 740.)),
            events: vec![Event::PointerMoved(pos)],
            ..Default::default()
        };
        if let Some(pressed) = pressed {
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            })
        }
        let _ = ctx.run(input, |c| app.window(c));
    }
    assert!(app.online.feed == Feed::Artist("UCtest".into(), "Marea".into()));
    assert_eq!(app.now.id, Some(id));
    assert_eq!(app.queue, [id]);
}

#[test]
fn downloads_select_visible_only_and_confirm(){
    let ctx=Context::default();
    let mut app=App::new(&ctx,None,vec![]);
    for n in 0..3{
        let id=app.db.register(&catalog::Song{id:format!("{n:011}"),name:format!("Tema {n}"),artist:"Mar".into(),channel:String::new(),art:String::new()});
        app.db.offline.insert(id);
    }
    app.go(Page::Downloads);
    app.query="Tema 1".into();
    app.filter();
    let mut draw=|app:&mut App,events|{
        let _=ctx.run(RawInput{screen_rect:Some(rect(0.,0.,850.,545.)),events,..Default::default()},|ctx|{
            CentralPanel::default().show(ctx,|ui|app.collection(ui,rect(232.,64.,610.,397.)));
        });
    };
    draw(&mut app,vec![]);
    for pos in [pos2(806.,211.),pos2(292.,260.),pos2(410.,260.)]{
        draw(&mut app,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{
            draw(&mut app,vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);
        }
    }
    assert_eq!(app.desk.delete_copies.as_ref(),Some(&app.visible));
    assert_eq!(app.visible.len(),1);
    assert_eq!(app.db.offline.len(),3);
    app.go(Page::Likes);
    assert!(app.desk.selected.is_none() && app.desk.delete_copies.is_none());
}
