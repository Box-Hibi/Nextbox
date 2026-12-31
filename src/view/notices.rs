use super::*;
use std::{fs, io::Read};
#[derive(serde::Deserialize)]
struct Item {
    id: String,
    title: String,
    body: String,
}
fn read(bytes: &[u8]) -> Option<Vec<Item>> {
    let list: Vec<Item> = serde_json::from_slice(bytes).ok()?;
    Some(
        list.into_iter()
            .filter(|n| {
                !n.id.is_empty() && n.id.len() < 81 && n.title.len() <= 120 && n.body.len() <= 900
            })
            .take(20)
            .collect(),
    )
}
fn valid(link: &str) -> bool {
    url::Url::parse(link).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.host().is_some()
    })
}
fn fetch() -> Result<Vec<Item>, ()> {
    let root = std::env::current_exe()
        .map_err(|_| ())?
        .with_file_name("avisos.url");
    if !root.exists() {
        return Ok(vec![]);
    }
    let link = fs::read_to_string(root).map_err(|_| ())?;
    if !valid(link.trim()) {
        return Err(());
    }
    let agent = catalog::agent().map_err(|_| ())?;
    let result = agent.get(link.trim()).call().map_err(|_| ())?;
    if !valid(result.get_url()) {
        return Err(());
    }
    let mut bytes = vec![];
    result
        .into_reader()
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > 65536 {
        return Err(());
    }
    read(&bytes).ok_or(())
}
#[derive(Default)]
pub(crate) struct Inbox {
    pub open: bool,
    feed: Vec<Item>,
    rx: Option<Receiver<Result<Vec<Item>, ()>>>,
    last: Option<Instant>,
    failed: bool,
}
pub(super) fn top(importing: bool, downloading: bool) -> f32 {
    if importing && downloading {
        128.
    } else if downloading || importing {
        80.
    } else {
        66.
    }
}
impl App {
    pub(super) fn bell(&mut self, ui: &mut Ui, x: f32) {
        let inbox = &mut self.desk.inbox;
        if let Some(result) = inbox.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            inbox.failed = result.is_err();
            if let Ok(items) = result {
                inbox.feed = items
            }
            inbox.rx = None;
        }
        let hit = btn(ui, x, 30., ic::BELL, "Avisos", WHITE);
        if self.updates.available()
            || self.db.seen_version != env!("CARGO_PKG_VERSION")
            || inbox.feed.iter().any(|n| !self.db.seen.contains(&n.id))
        {
            ui.painter().circle_filled(pos2(x + 7., 22.), 3.5, accent());
        }
        if hit {
            inbox.open = true;
        }
        if !cfg!(test)
            && inbox.rx.is_none()
            && (hit || inbox.last.is_none_or(|t| t.elapsed().as_secs() >= 3600))
        {
            inbox.last = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            inbox.rx = Some(rx);
            let ctx = ui.ctx().clone();
            thread::spawn(move || {
                let _ = tx.send(fetch());
                ctx.request_repaint();
            });
        }
    }
    pub(super) fn notices(&mut self, ctx: &Context) {
        let top = top(self.desk.importer.busy(), self.offline.transfer().is_some());
        let inbox = &mut self.desk.inbox;
        let mut close = false;
        let mut configure = false;
        let out = Modal::new("notices".into())
            .area(Modal::default_area("notices".into()).anchor(Align2::RIGHT_TOP, vec2(-18., top)))
            .backdrop_color(Color32::TRANSPARENT)
            .frame(prefs::surface(ctx))
            .show(ctx, |ui| {
                ui.set_width(352.);
                ui.spacing_mut().item_spacing.y = 13.;
                let head = band(ui, 32.);
                center(
                    ui,
                    head.left_center() + vec2(11., 0.),
                    ic::BELL_RINGING,
                    22.,
                    accent(),
                );
                title(
                    ui,
                    head.left() + 34.,
                    head.center().y,
                    "Notificaciones",
                    21.,
                    WHITE,
                    275.,
                );
                close = btn(
                    ui,
                    head.right() - 14.,
                    head.center().y,
                    ic::X,
                    "Cerrar",
                    DIM,
                );
                if !self.updates.available() {
                    ui.strong(self.updates.status_label());
                    if self.updates.needs_access() || self.updates.failed() {
                        configure = prefs::action(ui, ic::GEAR, "Revisar acceso", false);
                    }
                } else {
                    self.updates.prompt(ui, ctx);
                    if self.updates.failed() {
                        ui.weak("No se pudo actualizar. Revisa Ajustes → Actualizaciones.");
                    }
                }
                if let Some(note) = &self.offline.notice {
                    let line = band(ui, 64.);
                    block(ui, line, 15, glass::white(13));
                    prefs::rim(ui, line, 15, glass::white(18));
                    let icon = line.left_center() + vec2(29., 0.);
                    block(
                        ui,
                        Rect::from_center_size(icon, Vec2::splat(36.)),
                        12,
                        accent().gamma_multiply(0.15),
                    );
                    center(ui, icon, ic::DOWNLOAD_SIMPLE, 22., accent());
                    title(
                        ui,
                        line.left() + 59.,
                        line.top() + 21.,
                        "Descargas",
                        15.,
                        WHITE,
                        252.,
                    );
                    title(
                        ui,
                        line.left() + 59.,
                        line.top() + 43.,
                        note,
                        13.,
                        DIM,
                        282.,
                    );
                    ui.interact(line, ui.id().with("last-download"), Sense::hover())
                        .on_hover_text(note);
                }
                ScrollArea::vertical()
                    .max_height(
                        (ctx.screen_rect().bottom() - ui.cursor().top() - 120.).clamp(18., 240.),
                    )
                    .show(ui, |ui| {
                        for item in &inbox.feed {
                            Frame::new()
                                .inner_margin(12)
                                .corner_radius(13)
                                .fill(glass::white(12))
                                .show(ui, |ui| {
                                    ui.set_width(312.);
                                    ui.label(RichText::new(&item.title).strong().color(
                                        if self.db.seen.contains(&item.id) {
                                            WHITE
                                        } else {
                                            accent()
                                        },
                                    ));
                                    ui.label(&item.body);
                                });
                        }
                        if inbox.feed.is_empty()
                            && !inbox.failed
                            && inbox.rx.is_none()
                            && self.offline.notice.is_none()
                        {
                            ui.weak("Sin otros avisos");
                        }
                        if inbox.failed {
                            ui.label("No se pudieron actualizar los avisos.");
                        }
                        if inbox.rx.is_some() {
                            let line = band(ui, 8.);
                            motion::skeleton(ui, line, 4);
                        }
                    });
                let foot = band(ui, 39.);
                center(
                    ui,
                    foot.left_center() + vec2(11., 0.),
                    ic::SEAL_CHECK,
                    19.,
                    DIM,
                );
                text(
                    ui,
                    foot.left() + 26.,
                    foot.center().y,
                    concat!("Nextbox ", env!("CARGO_PKG_VERSION")),
                    13.,
                    DIM,
                );
                close |= prefs::key(
                    ui,
                    foot.with_min_x(foot.right() - 110.),
                    ic::CHECK,
                    "Listo",
                    false,
                );
            });
        #[cfg(test)]
        ctx.data_mut(|d| d.insert_temp("notice-bounds".into(), out.response.rect));
        if configure {
            self.scene.settings = true;
            self.desk.section = 5;
            close = true;
        }
        if close || out.should_close() {
            inbox.open = false;
            self.db.seen_version = env!("CARGO_PKG_VERSION").into();
            self.db.seen = inbox.feed.iter().map(|n| n.id.clone()).collect();
            self.changed();
        }
    }
}
#[test]
fn notifications_are_data_only() {
    assert!(!valid("file:///C:/archivo"));
    assert!(!valid("https://u:secret@example.org"));
    assert_eq!(
        read(br#"[{"id":"1","title":"Aviso","body":"Hola"}]"#)
            .unwrap()
            .len(),
        1
    );
    assert!(read(b"{}").is_none());
}

#[test]
fn inbox_stays_below_bell_and_above_transport() {
    assert!(top(true, true) > top(false, true));
    for (w, h) in [(850., 545.), (1366., 820.)] {
        let ctx = Context::default();
        let mut a = App::new(&ctx, None, vec![]);
        a.desk.inbox.open = true;
        a.offline.notice = Some("Descarga completa".into());
        a.desk.inbox.feed = (0..20)
            .map(|i| Item {
                id: i.to_string(),
                title: "Aviso".into(),
                body: "Texto ".repeat(100),
            })
            .collect();
        for _ in 0..4 {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., w, h)),
                    ..Default::default()
                },
                |c| a.notices(c),
            );
        }
        let bounds = ctx.data(|d| d.get_temp::<Rect>("notice-bounds".into()).unwrap());
        assert!(
            bounds.right() > w - 30.
                && bounds.right() <= w
                && bounds.top() >= 60.
                && bounds.top() < 80.
                && bounds.bottom() < h,
            "{bounds:?}"
        );
    }
}
