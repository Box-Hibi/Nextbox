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
            ui.painter().circle_filled(pos2(x + 7., 22.), 3.5, GREEN);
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
        let inbox = &mut self.desk.inbox;
        let mut close = false;
        let out = Modal::new("notices".into())
            .frame(dialog_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width(415.);
                ui.spacing_mut().item_spacing.y = 11.;
                close = heading(ui, "Notificaciones");
                if self.updates.available()
                    && ui.button("Nueva versión disponible · Actualizar").clicked()
                {
                    self.updates.open = true;
                    self.scene.settings = true;
                    close = true;
                }
                let r = band(ui, 84.);
                glass::field(ui, r, glass::DEFAULT, 2., true);
                ui.painter()
                    .circle_filled(r.left_center() + vec2(38., 0.), 23., glass::white(30));
                center(ui, r.left_center() + vec2(38., 0.), ic::BELL, 25., WHITE);
                title(
                    ui,
                    r.left() + 78.,
                    r.top() + 28.,
                    concat!("Nextbox  ", env!("CARGO_PKG_VERSION")),
                    20.,
                    WHITE,
                    286.,
                );
                text(
                    ui,
                    r.left() + 78.,
                    r.top() + 55.,
                    "Versión instalada en este equipo",
                    13.,
                    glass::white(198),
                );
                ScrollArea::vertical().max_height(237.).show(ui, |ui| {
                    for item in &inbox.feed {
                        Frame::new()
                            .inner_margin(12)
                            .corner_radius(13)
                            .fill(glass::white(12))
                            .show(ui, |ui| {
                                ui.set_width(389.);
                                ui.label(RichText::new(&item.title).strong().color(
                                    if self.db.seen.contains(&item.id) {
                                        WHITE
                                    } else {
                                        GREEN
                                    },
                                ));
                                ui.label(&item.body);
                            });
                    }
                    for (icon, label, detail) in [
                        (
                            ic::IMAGE,
                            "Playlists a tu estilo",
                            "Cambia la portada y el banner desde el lápiz.",
                        ),
                        (
                            ic::PICTURE_IN_PICTURE,
                            "Minirreproductor",
                            "Pulsa Ctrl + Mayús + M para abrirlo o volver.",
                        ),
                        (
                            ic::GLOBE,
                            "Elige tu Top",
                            "Cambia el país de las listas desde Ajustes.",
                        ),
                    ] {
                        let r = band(ui, 60.);
                        block(ui, r, 13, glass::white(10));
                        center(ui, r.left_center() + vec2(26., 0.), icon, 22., GREEN);
                        title(
                            ui,
                            r.left() + 51.,
                            r.top() + 20.,
                            label,
                            15.,
                            WHITE,
                            r.width() - 62.,
                        );
                        text(ui, r.left() + 51., r.top() + 41., detail, 13., DIM);
                    }
                    if inbox.failed {
                        ui.label("No se pudieron actualizar los avisos.");
                    }
                    if inbox.rx.is_some() {
                        let line = band(ui, 8.);
                        motion::skeleton(ui, line, 4);
                    }
                });
                let r = band(ui, 36.);
                close |= button(ui, r, "", "Listo", true);
            });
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
