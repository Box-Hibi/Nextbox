use super::*;
use std::io::Read;
const FEED: &str = "https://raw.githubusercontent.com/Box-Hibi/Nextbox/signed-windows/avisos.json";
const PERIOD: Duration = Duration::from_secs(600);
#[derive(serde::Deserialize)]
struct Item {
    #[serde(default)]
    id: String,
    #[serde(alias = "asunto")]
    title: String,
    #[serde(alias = "mensaje")]
    body: String,
}
fn read(bytes: &[u8]) -> Option<Vec<Item>> {
    let list: Vec<Item> = serde_json::from_slice(bytes).ok()?;
    let mut items = Vec::<Item>::new();
    for mut item in list {
        item.title = item.title.trim().to_owned();
        item.body = item.body.trim().to_owned();
        if item.title.is_empty()
            || item.title.chars().count() > 120
            || item.title.chars().any(char::is_control)
            || item.body.is_empty()
            || item.body.chars().count() > 900
            || item.id.len() > 80
        {
            continue;
        }
        if item.id.is_empty() {
            let hash = ring::digest::digest(
                &ring::digest::SHA256,
                format!("{}\0{}", item.title, item.body).as_bytes(),
            );
            item.id = hash.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        }
        if !items.iter().any(|i| i.id == item.id) {
            items.push(item);
        }
        if items.len() == 20 {
            break;
        }
    }
    Some(items)
}
fn fetch() -> Result<Vec<Item>, ()> {
    let agent = catalog::agent().map_err(|_| ())?;
    let result = agent
        .get(FEED)
        .set("Cache-Control", "no-cache")
        .call()
        .map_err(|_| ())?;
    if result.get_url() != FEED {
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
    pending: Option<String>,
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
    pub(crate) fn poll_notices(&mut self, ctx: &Context) {
        if cfg!(test) {
            return;
        }
        let inbox = &mut self.desk.inbox;
        if inbox.last.is_none() {
            inbox.feed = self
                .db
                .notice_cache
                .iter()
                .take(20)
                .map(|(id, title, body)| Item {
                    id: id.clone(),
                    title: title.clone(),
                    body: body.clone(),
                })
                .collect();
        }
        if let Some(result) = inbox.rx.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(v) => Some(v),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(())),
            _ => None,
        }) {
            inbox.failed = result.is_err();
            inbox.rx = None;
            if let Ok(items) = result {
                let cached: Vec<_> = items
                    .iter()
                    .map(|i| (i.id.clone(), i.title.clone(), i.body.clone()))
                    .collect();
                if cached != self.db.notice_cache {
                    let fresh = items.iter().find(|i| {
                        !self.db.notice_ids.contains(&i.id) && !self.db.seen.contains(&i.id)
                    });
                    if !inbox.open {
                        if let Some(item) = fresh {
                            inbox.pending = Some(item.title.clone());
                        }
                    }
                    self.db
                        .notice_ids
                        .retain(|id| !items.iter().any(|i| &i.id == id));
                    self.db
                        .notice_ids
                        .extend(items.iter().map(|i| i.id.clone()));
                    self.db
                        .notice_ids
                        .drain(..self.db.notice_ids.len().saturating_sub(100));
                    self.db.notice_cache = cached;
                    self.dirty = Some(Instant::now());
                }
                inbox.feed = items;
            }
        }
        if inbox.rx.is_none() && inbox.last.is_none_or(|t| t.elapsed() >= PERIOD) {
            inbox.last = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            inbox.rx = Some(rx);
            let wake = ctx.clone();
            thread::spawn(move || {
                let _ = tx.send(fetch());
                wake.request_repaint();
            });
        }
        ctx.request_repaint_after(
            PERIOD
                .saturating_sub(inbox.last.unwrap().elapsed())
                .max(Duration::from_secs(1)),
        );
        if inbox.pending.is_some()
            && self.db.beta_read
            && !self.scene.settings
            && !self.desk.mini
            && !ctx.input(|i| i.viewport().minimized.unwrap_or(false))
        {
            if self
                .message
                .as_ref()
                .is_none_or(|(_, t)| t.elapsed().as_secs() >= 10)
            {
                self.message = Some((
                    format!("Nextbox · {}", inbox.pending.take().unwrap()),
                    Instant::now(),
                ));
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
    }
    pub(super) fn bell(&mut self, ui: &mut Ui, x: f32) {
        let inbox = &mut self.desk.inbox;
        let hit = btn(ui, x, 30., ic::BELL, "Avisos", WHITE);
        if self.updates.available()
            || self.db.seen_version != env!("CARGO_PKG_VERSION")
            || inbox.feed.iter().any(|n| !self.db.seen.contains(&n.id))
        {
            ui.painter().circle_filled(pos2(x + 7., 22.), 3.5, accent());
        }
        if hit {
            if !cfg!(test) {
                self.updates.check_on_open(ui.ctx());
            }
            inbox.open = true;
            inbox.pending = None;
            if inbox.rx.is_none() && inbox.last.is_some_and(|t| t.elapsed().as_secs() > 30) {
                inbox.last = None;
                ui.ctx().request_repaint();
            }
        }
    }
    pub(super) fn notices(&mut self, ctx: &Context) {
        let top = top(self.desk.importer.busy(), self.offline.transfer().is_some());
        let inbox = &mut self.desk.inbox;
        let mut close = false;
        let out = Modal::new("notices".into())
            .area(Modal::default_area("notices".into()).anchor(Align2::RIGHT_TOP, vec2(-18., top)))
            .backdrop_color(Color32::TRANSPARENT)
            .frame(prefs::surface(ctx))
            .show(ctx, |ui| {
                ui.set_width(374.);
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
                    let state=band(ui,34.);
                    block(ui,state,12,accent().gamma_multiply(0.14));
                    center(ui,state.left_center()+vec2(19.,0.),if self.updates.failed(){ic::ARROWS_CLOCKWISE}else{ic::SEAL_CHECK},19.,accent());
                    title(ui,state.left()+38.,state.center().y,&self.updates.status_label(),14.,WHITE,state.width()-47.);
                    if self.updates.failed()
                        && prefs::action(ui, ic::ARROWS_CLOCKWISE, "Volver a buscar", false)
                    {
                        self.updates.retry(ctx);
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
                            let fresh=!self.db.seen.contains(&item.id);
                            let release=item.id.starts_with("nextbox-windows-");
                            let tile=band(ui,76.);
                            let hit=ui.interact(tile,ui.id().with(&item.id),Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                            let open=hit.id.with("expanded");
                            let mut expanded=ui.ctx().data(|d|d.get_temp::<bool>(open).unwrap_or(false));
                            if hit.clicked(){expanded=!expanded;ui.ctx().data_mut(|d|d.insert_temp(open,expanded));}
                            let hue=if release{accent()}else{Color32::from_rgb(109,222,197)};
                            block(ui,tile,15,if fresh{hue.gamma_multiply(0.14)}else{glass::white(if hit.hovered(){22}else{11})});
                            let icon=tile.left_center()+vec2(30.,0.);
                            block(ui,Rect::from_center_size(icon,Vec2::splat(38.)),12,hue.gamma_multiply(0.19));
                            center(ui,icon,if release{ic::DOWNLOAD_SIMPLE}else{ic::BELL_RINGING},21.,hue);
                            if fresh{ui.painter().circle_filled(icon+vec2(15.,-15.),4.,hue);}
                            let x=tile.left()+60.;
                            let version=item.id.strip_prefix("nextbox-windows-").map(|v|format!("Nextbox {v}"));
                            title(ui,x,tile.top()+23.,version.as_deref().unwrap_or(&item.title),16.,WHITE,tile.width()-98.);
                            title(ui,x,tile.top()+49.,item.body.lines().next().unwrap_or(""),13.,DIM,tile.width()-93.);
                            center(ui,tile.right_center()-vec2(17.,0.),if expanded{ic::CARET_UP}else{ic::CARET_DOWN},15.,DIM);
                            if expanded{
                                Frame::new().inner_margin(10).corner_radius(12).fill(glass::white(10)).show(ui,|ui|{
                                    ui.set_width(320.);
                                    ui.strong(&item.title);
                                    ui.label(&item.body);
                                });
                            }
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
    let feed = br#"[{"asunto":"Aviso","mensaje":"Hola"},{"asunto":"Aviso","mensaje":"Hola"}]"#;
    let a = read(feed).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].id, read(feed).unwrap()[0].id);
    assert_eq!(read(br#"[{"asunto":"","mensaje":"x"}]"#).unwrap().len(), 0);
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
