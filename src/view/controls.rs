use super::*;

// Two separate ears preserve the concave silhouette of the Nextbox mark.
pub(super) fn love_cat(ui: &Ui, p: Pos2, size: f32) {
    let at = |x, y| p + vec2(x, y) * size;
    let brush = ui.painter();
    let ink = Color32::from_rgb(38, 15, 41);
    brush.circle_filled(p, size * 0.50, PINK);
    for sign in [-1., 1.] {
        brush.add(Shape::convex_polygon(
            vec![
                at(0.31 * sign, -0.07),
                at(0.27 * sign, -0.35),
                at(0.05 * sign, -0.16),
            ],
            ink,
            Stroke::NONE,
        ));
    }
    brush.rect_filled(
        Rect::from_center_size(at(0., 0.065), vec2(0.69, 0.57) * size),
        (size * 0.24) as u8,
        ink,
    );
    for sign in [-1., 1.] {
        glyph(ui, at(0.153 * sign, 0.066), ic::HEART, size * 0.263, PINK);
    }
}

pub(super) fn button(ui: &mut Ui, r: Rect, icon: &str, label: &str, on: bool) -> bool {
    let res = hit(ui, r, Sense::click());
    let c = if on { BG } else { WHITE };
    block(
        ui,
        r,
        22,
        match (on, res.hovered()) {
            (true, true) => WHITE,
            (true, false) => accent(),
            (false, true) => glass::white(44),
            (false, false) => glass::white(21),
        },
    );
    if icon.is_empty() {
        center(ui, r.center(), label, 14., c)
    } else {
        glyph(ui, r.left_center() + vec2(21., 0.), icon, 17., c);
        title(
            ui,
            r.left() + 38.,
            r.center().y,
            label,
            14.,
            c,
            r.width() - 42.,
        );
    }
    res.clicked()
}
pub(super) fn dialog_frame(ctx: &Context) -> Frame {
    Frame::window(&ctx.style())
        .inner_margin(22)
        .corner_radius(21)
        .fill(finish::surface(Color32::from_rgb(24, 26, 34)))
}
pub(super) fn band(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover())
        .0
}
pub(super) fn heading(ui: &mut Ui, label: &str) -> bool {
    let r = band(ui, 32.);
    title(
        ui,
        r.left(),
        r.center().y,
        label,
        22.,
        WHITE,
        r.width() - 42.,
    );
    btn(ui, r.right() - 15., r.center().y, ic::X, "Cerrar", DIM)
}
impl App {
    pub(super) fn saved(&self, i: usize) -> bool {
        self.online.songs.get(i).is_some_and(|s| {
            self.db
                .likes
                .iter()
                .any(|id| self.db.remote.get(id).is_some_and(|t| t.id == s.id))
        })
    }
    fn membership(&mut self, i: usize, id: Id) {
        let ids = &mut self.db.lists[i].ids;
        if ids.contains(&id) {
            ids.retain(|j| *j != id);
        } else {
            ids.push(id);
        }
        self.changed();
        if self.page == Page::List(i) {
            self.filter();
        }
    }
    pub(crate) fn dialog(&mut self, ctx: &Context) {
        if let Some(id) = self.offline.selected {
            self.download_dialog(ctx, id);
            return;
        }
        if self.desk.queue_open {
            self.queue_dialog(ctx);
            return;
        }
        if self.new_list.is_none() && self.adding.is_none() {
            return;
        }
        let mut close = false;
        let result = Modal::new("playlist_editor".into())
            .frame(dialog_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width(360.);
                ui.spacing_mut().item_spacing.y = 12.;
                let editing = self.desk.rename;
                close = heading(
                    ui,
                    if editing.is_some() {
                        "Editar playlist"
                    } else if self.new_list.is_some() {
                        "Nueva playlist"
                    } else {
                        "Añadir a playlist"
                    },
                );
                if let Some(id) = self.adding.filter(|_| self.new_list.is_none()) {
                    let r = band(ui, 66.);
                    block(ui, r, 12, glass::white(12));
                    picture(
                        ui,
                        rect(r.left() + 8., r.top() + 8., 50., 50.),
                        self.texture(id),
                        7,
                    );
                    title(
                        ui,
                        r.left() + 71.,
                        r.top() + 22.,
                        &self.db.tracks[id].title,
                        15.,
                        WHITE,
                        r.width() - 80.,
                    );
                    title(
                        ui,
                        r.left() + 71.,
                        r.top() + 43.,
                        &self.db.tracks[id].artist,
                        13.,
                        DIM,
                        r.width() - 80.,
                    );
                }
                if self.new_list.is_some() {
                    self.edit_pics(ui, editing);
                    let name = self.new_list.as_mut().unwrap();
                    let r = band(ui, 44.);
                    block(ui, r, 10, glass::white(15));
                    let resp = panel(ui, r).put(
                        r.shrink2(vec2(11., 9.)),
                        TextEdit::singleline(name)
                            .id_salt("new-list")
                            .font(FontId::proportional(15.))
                            .char_limit(64)
                            .hint_text("Nombre de la playlist")
                            .frame(false),
                    );
                    resp.request_focus();
                    let name = name.trim().chars().take(64).collect::<String>();
                    let conflict = self.db.lists.iter().enumerate().any(|(i, l)| {
                        Some(i) != editing && l.name.to_lowercase() == name.to_lowercase()
                    });
                    if conflict {
                        ui.colored_label(PINK, "Ya existe una playlist con ese nombre.");
                    }
                    let r = band(ui, 40.);
                    if button(
                        ui,
                        r.with_max_x(r.left() + 123.),
                        "",
                        if self.adding.is_some() {
                            "Volver"
                        } else {
                            "Cancelar"
                        },
                        false,
                    ) {
                        if self.adding.is_some() {
                            self.desk.studio.reset();
                            self.new_list = None;
                        } else {
                            close = true;
                        }
                    }
                    let submit = r.with_min_x(r.left() + 137.);
                    let label = if editing.is_some() {
                        "Guardar"
                    } else if self.adding.is_some() {
                        "Crear y añadir"
                    } else {
                        "Crear playlist"
                    };
                    if name.is_empty() || conflict || self.desk.studio.busy() {
                        block(ui, submit, 20, glass::white(9));
                        center(ui, submit.center(), label, 14., DIM)
                    } else if button(ui, submit, "", label, true)
                        || ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        if let Some(i) = editing {
                            if self.commit_pics(i).is_err() {
                                self.note("No se pudo guardar la imagen");
                                return;
                            }
                            self.db.lists[i].name = name;
                            self.note("Playlist actualizada");
                        } else if let Some(i) = self.db.add_list(&name) {
                            if self.commit_pics(i).is_err() {
                                self.db.lists.pop();
                                self.db.list_order.remove(0);
                                self.note("No se pudo guardar la imagen");
                                return;
                            }
                            self.desk.filter.clear();
                            if let Some(id) = self.adding {
                                self.db.lists[i].ids.push(id);
                                self.note(format!("Añadida a {name}"));
                            } else {
                                self.go(Page::List(i));
                            }
                        }
                        self.changed();
                        close = true;
                    }
                } else if let Some(id) = self.adding {
                    let r = band(ui, 40.);
                    if button(ui, r, ic::PLUS, "Nueva playlist", false) {
                        self.new_list = Some(String::new());
                    }
                    if !self.db.lists.is_empty() {
                        let order = self.db.ordered_lists();
                        ScrollArea::vertical()
                            .id_salt("pick-playlists")
                            .max_height(188.)
                            .auto_shrink([false, true])
                            .drag_to_scroll(false)
                            .show_rows(ui, 48., self.db.lists.len(), |ui, range| {
                                for &i in &order[range] {
                                    let row = band(ui, 48.);
                                    let res = hit(ui, row, Sense::click());
                                    let has = self.db.lists[i].ids.contains(&id);
                                    if res.hovered() || has {
                                        block(
                                            ui,
                                            row,
                                            9,
                                            if has {
                                                Color32::from_rgb(28, 56, 60)
                                            } else {
                                                glass::white(17)
                                            },
                                        )
                                    }
                                    self.emblem(
                                        ui,
                                        Page::List(i),
                                        rect(row.left() + 6., row.top() + 5., 38., 38.),
                                    );
                                    let list = &self.db.lists[i];
                                    title(
                                        ui,
                                        row.left() + 55.,
                                        row.top() + 14.,
                                        &list.name,
                                        15.,
                                        WHITE,
                                        row.width() - 100.,
                                    );
                                    text(
                                        ui,
                                        row.left() + 55.,
                                        row.top() + 34.,
                                        &quantity(list.ids.len()),
                                        12.,
                                        DIM,
                                    );
                                    let p = row.right_center() - vec2(22., 0.);
                                    if has {
                                        glyph(ui, p, ic::CHECK_CIRCLE, 22., accent())
                                    } else {
                                        center(ui, p, ic::PLUS_CIRCLE, 22., DIM)
                                    }
                                    if res
                                        .on_hover_text(if has {
                                            "Quitar de esta playlist"
                                        } else {
                                            "Añadir a esta playlist"
                                        })
                                        .clicked()
                                    {
                                        self.membership(i, id);
                                    }
                                }
                            });
                    }
                    let r = band(ui, 39.);
                    if button(ui, r, "", "Listo", true) {
                        close = true;
                    }
                }
            });
        if close || result.should_close() {
            self.desk.studio.reset();
            self.new_list = None;
            self.adding = None;
            self.desk.rename = None;
            self.save_db();
            ctx.request_repaint();
        }
    }
}

impl App {
    pub(crate) fn show_queue(&mut self) {
        self.desk.queue_open = true;
        self.desk.reveal = true;
        self.desk.dragging = None;
    }
    fn move_song(&mut self, id: Id, to: usize) {
        if let (Some(current), Some(from)) = (self.now.id, self.queue.iter().position(|i| *i == id))
        {
            if from != to && to < self.queue.len() {
                self.queue.remove(from);
                self.queue.insert(to, id);
                self.sync_queue(current);
            }
        }
    }
    fn queue_dialog(&mut self, ctx: &Context) {
        let mut close = false;
        let mut moved = None;
        let mut remove = None;
        let n = self.queue.len();
        let height = ((ctx.screen_rect().height() * 0.63 / 56.).floor() * 56.).min(560.);
        let mut scroll = ScrollArea::vertical()
            .id_salt("up-next")
            .max_height(height)
            .drag_to_scroll(false)
            .auto_shrink([false, true]);
        if std::mem::take(&mut self.desk.reveal) {
            let pos = self
                .queue
                .iter()
                .position(|i| Some(*i) == self.now.id)
                .unwrap_or(0);
            scroll = scroll.vertical_scroll_offset(pos.saturating_sub(1) as f32 * 56.);
        }
        let modal = Modal::new("queue_view".into())
            .frame(dialog_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width(530.);
                close = heading(ui, "Cola de reproducción");
                let subtitle = band(ui, 27.);
                text(
                    ui,
                    subtitle.left(),
                    subtitle.center().y,
                    &quantity(n),
                    13.,
                    accent(),
                );
                if n == 0 {
                    ui.label("Pon una canción para empezar.");
                    return;
                }
                text(
                    ui,
                    subtitle.left() + 135.,
                    subtitle.center().y,
                    "Arrastra para cambiar el orden",
                    13.,
                    DIM,
                );
                ui.spacing_mut().item_spacing.y = 2.;
                scroll.show_rows(ui, 54., n, |ui, range| {
                    for i in range {
                        let id = self.queue[i];
                        let r = band(ui, 54.);
                        let x = r.left();
                        let right = r.right();
                        let y = r.center().y;
                        let active = Some(id) == self.now.id;
                        let drag = ui
                            .interact(
                                rect(x, y - 24., 35., 48.),
                                ui.make_persistent_id(("move", id)),
                                Sense::drag(),
                            )
                            .on_hover_cursor(CursorIcon::Grab);
                        if drag.drag_started() {
                            self.desk.dragging = Some(id)
                        }
                        if let Some(source) = self.desk.dragging {
                            if ui.input(|inp| {
                                inp.pointer.interact_pos().is_some_and(|p| {
                                    r.expand(1.).contains(p) && ui.clip_rect().contains(p)
                                })
                            }) {
                                block(ui, r, 10, glass::white(28));
                                if ui.input(|inp| inp.pointer.any_released()) {
                                    moved = Some((source, i))
                                }
                            }
                        }
                        let row = hit(
                            ui,
                            rect(x + 37., y - 24., right - x - 148., 48.),
                            Sense::click(),
                        );
                        if active || row.hovered() {
                            block(
                                ui,
                                r,
                                11,
                                if active {
                                    Color32::from_rgba_unmultiplied(74, 220, 199, 27)
                                } else {
                                    glass::white(12)
                                },
                            )
                        }
                        center(ui, pos2(x + 17., y), ic::DOTS_SIX_VERTICAL, 19., DIM);
                        self.cover(ui, rect(x + 38., y - 20., 40., 40.), id);
                        let track = &self.db.tracks[id];
                        title(
                            ui,
                            x + 90.,
                            y - 9.,
                            &track.title,
                            15.,
                            if active { accent() } else { WHITE },
                            316.,
                        );
                        title(ui, x + 90., y + 10., &track.artist, 13., DIM, 316.);
                        if row.clicked() {
                            if active {
                                self.toggle()
                            } else {
                                self.engine.send(Command::Jump(i))
                            }
                        }
                        if i > 0 && btn(ui, right - 92., y, ic::CARET_UP, "Subir", DIM) {
                            moved = Some((id, i - 1))
                        }
                        if i + 1 < n && btn(ui, right - 55., y, ic::CARET_DOWN, "Bajar", DIM) {
                            moved = Some((id, i + 1))
                        }
                        if !active && btn(ui, right - 18., y, ic::X, "Quitar de la cola", DIM) {
                            remove = Some(id)
                        }
                        if active {
                            glyph(ui, pos2(right - 18., y), ic::SPEAKER_HIGH, 17., accent());
                        }
                    }
                });
            });
        if ctx.input(|i| !i.pointer.any_down()) {
            self.desk.dragging = None
        }
        if let Some((id, to)) = moved {
            self.move_song(id, to)
        }
        if let Some(id) = remove {
            self.edit_queue(id, Action::Remove)
        }
        if close || modal.should_close() {
            self.desk.queue_open = false;
        }
    }
}
#[test]
fn queue_move_preserves_song_and_clock() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, None, vec![]);
    for i in 0..4 {
        app.db.tracks.push(Track {
            title: i.to_string(),
            artist: String::new(),
            path: PathBuf::new(),
            album: String::new(),
            seconds: 0,
        })
    }
    app.queue = vec![0, 1, 2, 3];
    app.now.id = Some(1);
    app.now.pos = 34.;
    app.show_queue();
    app.move_song(3, 1);
    assert_eq!(app.queue, [0, 3, 1, 2]);
    assert_eq!(app.now.id, Some(1));
    assert_eq!(app.now.pos, 34.);
}
