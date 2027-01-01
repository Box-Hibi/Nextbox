use super::*;
impl App {
    pub(super) fn preview_lines(&mut self, ui: &mut Ui, r: Rect, id: Id, mini: bool) {
        if !cfg!(test) {
            self.gallery.search.update(
                ui.ctx(),
                id,
                self.db.remote.get(&id),
                self.now.duration,
                self.cache.items.get_mut(&id),
            );
        }
        let palette = self
            .cache
            .items
            .get(&id)
            .map_or(glass::DEFAULT, |a| a.palette);
        let area = panel(ui, r);
        if mini {
            glass::field(&area, r, palette, 1.1, true);
        } else {
            block(&area, r, 10, SIDE);
        }
        block(&area, r, 0, Color32::from_black_alpha(122));
        let Some(words) = self
            .cache
            .items
            .get(&id)
            .map(|a| &a.words)
            .filter(|w| !w.lines.is_empty())
        else {
            center(
                &area,
                r.center(),
                if self.gallery.search.querying() {
                    "Buscando letra…"
                } else {
                    "Letra no disponible"
                },
                14.,
                DIM,
            );
            return;
        };
        let t = self.now.pos
            + self
                .db
                .extras
                .get(&id)
                .map_or(0., |x| x.sync_ms as f32 * 0.001);
        let k = if words.timed {
            words.lines.partition_point(|l| l.at <= t).saturating_sub(1)
        } else {
            0
        };
        let phase = if self.db.reduce_motion || k == 0 {
            1.
        } else {
            ((t - words.lines[k].at) / 0.38).clamp(0., 1.)
        };
        let shift = 1. - phase * phase * (3. - 2. * phase);
        let h = if mini { 40. } else { 52. };
        for (i, line) in words
            .lines
            .iter()
            .enumerate()
            .take(k + 4)
            .skip(k.saturating_sub(3))
        {
            let dy = (i as f32 - k as f32 + shift) * h;
            let c = if k == i && (!words.timed || line.at <= t) {
                WHITE
            } else {
                glass::white((135. - dy.abs() * 0.88).max(15.) as u8)
            };
            let mut job = epaint::text::LayoutJob::simple(
                line.words.clone(),
                FontId::new(
                    if mini { 15. } else { 16. },
                    FontFamily::Name("strong".into()),
                ),
                c,
                r.width() - 26.,
            );
            job.halign = Align::Center;
            job.wrap.max_rows = 2;
            let gal = area.painter().layout_job(job);
            area.painter()
                .galley(r.center() + vec2(0., dy - gal.size().y * 0.5), gal, c);
        }
        if self.now.playing && words.timed {
            ui.ctx()
                .request_repaint_after(Duration::from_millis(if phase < 1. { 20 } else { 75 }));
        }
    }
    pub(crate) fn miniature(&mut self, ctx: &Context) {
        let Some(id) = self.now.id else {
            self.desk.mini = false;
            return;
        };
        self.gallery.hide();
        CentralPanel::default()
            .frame(Frame::NONE.fill(PANEL))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let w = r.width();
                let compact=self.db.onda && !self.desk.mini_lyrics;
                let y = if compact {r.center().y-3.} else {r.bottom() - 42.};
                if self.desk.mini_lyrics && y > 70. {
                    self.preview_lines(ui, r.with_max_y(y - 40.), id, true);
                }
                let grip = ui
                    .interact(
                        r.with_max_x(w - if compact {260.} else {220.}),
                        ui.id().with("drag-mini"),
                        Sense::click_and_drag(),
                    )
                    .on_hover_cursor(CursorIcon::Grab);
                if grip.drag_started() {
                    self.desk.drag_window = true;
                }
                if grip.double_clicked() {
                    self.desk.mini = false;
                }
                let a = if compact {rect(10.,y-21.,42.,42.)}else{rect(12., y - 26., 52., 52.)};
                let (x,width)=if compact {(62.,w-326.)}else{(76.,w-309.)};
                if compact {self.save_button(ui,pos2(w-241.,y),id);}
                self.cover(ui, a, id);
                title(
                    ui,
                    x,
                    y - 10.,
                    &self.db.tracks[id].title,
                    15.,
                    WHITE,
                    width,
                );
                title(
                    ui,
                    x,
                    y + 10.,
                    &self.db.tracks[id].artist,
                    13.,
                    DIM,
                    width,
                );
                if btn(ui, w - 203., y, ic::SKIP_BACK, "Anterior", DIM) {
                    self.skip(-1);
                }
                if play_button(ui, pos2(w - 164., y), 36., !self.now.playing, WHITE) {
                    self.toggle();
                }
                if btn(ui, w - 126., y, ic::SKIP_FORWARD, "Siguiente", DIM) {
                    self.skip(1);
                }
                if btn(
                    ui,
                    w - 88.,
                    y,
                    ic::SUBTITLES,
                    "Mostrar u ocultar la letra",
                    if self.desk.mini_lyrics { accent() } else { DIM },
                ) {
                    self.desk.mini_lyrics = !self.desk.mini_lyrics;
                }
                if btn(
                    ui,
                    w - 54.,
                    y,
                    ic::ARROWS_OUT_SIMPLE,
                    "Volver a Nextbox",
                    DIM,
                ) || btn(ui, w - 19., y, ic::X, "Cerrar minirreproductor", DIM)
                {
                    self.desk.mini = false;
                }
                let dur = self.now.duration;
                if let Some(f) = slider(
                    ui,
                    if compact {rect(10.,r.bottom()-10.,w-20.,10.)}else{rect(14., r.bottom() - 16., w - 28., 16.)},
                    self.now.pos / dur.max(1.),
                ) {
                    if dur > 0. {
                        self.engine.send(Command::Seek(dur * f));
                    }
                }
            });
    }
}
