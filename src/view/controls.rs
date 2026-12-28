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
            (true, false) => GREEN,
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
fn dialog_frame(ctx: &Context) -> Frame {
    Frame::window(&ctx.style())
        .inner_margin(22)
        .corner_radius(21)
        .fill(Color32::from_rgb(24, 26, 34))
}
fn band(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover())
        .0
}
fn heading(ui: &mut Ui, label: &str) -> bool {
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
    pub(crate) fn load_avatar(&mut self, ctx: &Context) {
        let d = library::AVATAR;
        self.desk.avatar = (self.db.avatar.len() == d * d * 4).then(|| {
            ctx.load_texture(
                "Foto de perfil",
                ColorImage::from_rgba_premultiplied([d, d], &self.db.avatar),
                TextureOptions::LINEAR,
            )
        });
    }
    pub(super) fn avatar(&self, ui: &Ui, r: Rect) {
        if let Some(pic) = &self.desk.avatar {
            Image::new(pic)
                .corner_radius((r.width() / 2.) as u8)
                .paint_at(ui, r);
        } else {
            ui.painter()
                .circle_filled(r.center(), r.width() * 0.5, Color32::from_rgb(65, 55, 100));
            if let Some(initial) = self.db.nickname.trim().chars().next() {
                center(
                    ui,
                    r.center(),
                    &initial.to_uppercase().to_string(),
                    r.width() * 0.5,
                    WHITE,
                )
            } else {
                glyph(
                    ui,
                    r.center(),
                    ic::USER,
                    r.width() * 0.58,
                    Color32::from_rgb(214, 205, 255),
                );
            }
        }
        ui.painter().circle_stroke(
            r.center(),
            r.width() * 0.5,
            Stroke::new(1_f32, glass::white(55)),
        );
    }
    pub(super) fn account_dialog(&mut self, ctx: &Context) {
        if !self.desk.account {
            return;
        }
        let mut close = false;
        let result = Modal::new("profile-local".into())
            .frame(dialog_frame(ctx))
            .show(ctx, |ui| {
                ui.set_width(362.);
                ui.spacing_mut().item_spacing.y = 10.;
                close = heading(ui, "Mi perfil");
                let r = band(ui, 86.);
                self.avatar(ui, rect(r.left(), r.top() + 5., 76., 76.));
                let x = r.left() + 92.;
                let name = panel(ui, r).put(
                    rect(x, r.top() + 6., 256., 33.),
                    TextEdit::singleline(&mut self.db.nickname)
                        .char_limit(30)
                        .hint_text("Tu nombre"),
                );
                if name.changed() {
                    self.changed()
                }
                text(
                    ui,
                    x,
                    r.top() + 58.,
                    "Arrastra aquí tu foto JPG o PNG",
                    13.,
                    DIM,
                );
                if self.desk.avatar_error {
                    ui.colored_label(PINK, "Usa un JPG o PNG de hasta 6 MB y 4096 px por lado.");
                }
                if self.desk.avatar.is_some() && ui.link("Quitar foto").clicked() {
                    self.db.avatar.clear();
                    self.load_avatar(ctx);
                    self.changed()
                }
                for (page, icon, label) in [
                    (Page::History, ic::CLOCK_COUNTER_CLOCKWISE, "Historial"),
                    (Page::Library, ic::MUSIC_NOTES, "Música local"),
                ] {
                    let row = band(ui, 41.);
                    if button(ui, row, icon, label, false) {
                        self.go(page);
                        close = true;
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(concat!(
                            "Nextbox para Windows  ·  ",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .size(12.)
                        .color(DIM),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let row = ui.allocate_exact_size(vec2(94., 36.), Sense::hover()).0;
                        if button(ui, row, "", "Listo", true) {
                            close = true;
                        }
                    });
                });
            });
        if close || result.should_close() {
            self.desk.account = false;
            self.save_db();
        }
    }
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
                if let Some(id) = self.adding {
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
                    if self.adding.is_none() {
                        let r = band(ui, 80.);
                        let area = rect(r.center().x - 40., r.top(), 80., 80.);
                        if let Some(i) = editing {
                            self.emblem(ui, Page::List(i), area)
                        } else {
                            block(ui, area, 16, Color32::from_rgb(33, 73, 77));
                            glyph(ui, area.center(), ic::PLAYLIST, 40., GREEN)
                        }
                    }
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
                    if name.is_empty() || conflict {
                        block(ui, submit, 20, glass::white(9));
                        center(ui, submit.center(), label, 14., DIM)
                    } else if button(ui, submit, "", label, true)
                        || ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        if let Some(i) = editing {
                            self.db.lists[i].name = name;
                            self.note("Nombre actualizado");
                        } else if let Some(i) = self.db.add_list(&name) {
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
                        ScrollArea::vertical()
                            .id_salt("pick-playlists")
                            .max_height(188.)
                            .auto_shrink([false, true])
                            .drag_to_scroll(false)
                            .show_rows(ui, 48., self.db.lists.len(), |ui, range| {
                                for i in range {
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
                                        glyph(ui, p, ic::CHECK_CIRCLE, 22., GREEN)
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
            self.new_list = None;
            self.adding = None;
            self.desk.rename = None;
            self.save_db();
            ctx.request_repaint();
        }
    }
}
