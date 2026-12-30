use super::*;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug, Default)]
enum Face {
    #[default]
    Bold,
    Light,
    Digital,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Clock {
    position: [f32; 2],
    color: [u8; 3],
    face: Face,
}
impl Default for Clock {
    fn default() -> Self {
        Self {
            position: [1260. / 1440., 164. / 860.],
            color: [255; 3],
            face: Face::Bold,
        }
    }
}
impl Clock {
    pub(super) fn sanitize(&mut self) {
        for (axis, fallback) in self.position.iter_mut().zip(Self::default().position) {
            *axis = if axis.is_finite() {
                axis.clamp(0., 1.)
            } else {
                fallback
            };
        }
    }
    fn center(&self, l: &Layout) -> Pos2 {
        l.at(self.position[0] * 1440., self.position[1] * 860.)
    }
    fn place(&mut self, l: &Layout, pos: Pos2) {
        let rel = (pos - l.o) / l.s;
        self.position = [
            rel.x.clamp(134., 1306.) / 1440.,
            rel.y.clamp(133., 685.) / 860.,
        ];
    }
}
impl Gallery {
    pub fn finish_clock_edit(&mut self) -> bool {
        std::mem::take(&mut self.custom.edit_clock)
    }
}

fn digits(p: &Painter, at: Pos2, time: &str, face: Face, size: f32, c: Color32) {
    let font = match face {
        Face::Light => FontId::proportional(size),
        Face::Bold => FontId::new(size, FontFamily::Name("heading".into())),
        Face::Digital => {
            // Seven-segment digits keep a fixed width across minute changes.
            let unit = size / 68.;
            let mut left = at.x - 106. * unit;
            let map = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
            for ch in time.bytes() {
                if ch == b':' {
                    for d in [-12., 12.] {
                        p.circle_filled(pos2(left + 7. * unit, at.y + d * unit), 3.7 * unit, c);
                    }
                    left += 20. * unit;
                    continue;
                }
                for (i, (x, y, w, h)) in [
                    (21., -29., 31., 6.),
                    (39., -14.5, 6., 24.),
                    (39., 14.5, 6., 24.),
                    (21., 29., 31., 6.),
                    (3., 14.5, 6., 24.),
                    (3., -14.5, 6., 24.),
                    (21., 0., 31., 6.),
                ]
                .into_iter()
                .enumerate()
                {
                    if map[(ch - b'0') as usize] & (1 << i) != 0 {
                        p.rect_filled(
                            Rect::from_center_size(
                                pos2(left + x * unit, at.y + y * unit),
                                vec2(w, h) * unit,
                            ),
                            2,
                            c,
                        );
                    }
                }
                left += 48. * unit;
            }
            return;
        }
    };
    p.text(at, Align2::CENTER_CENTER, time, font, c);
}

impl App {
    pub(super) fn desktop_clock(&mut self, ui: &mut Ui, l: &Layout) {
        use chrono::Timelike;
        let now = chrono::Local::now();
        ui.ctx()
            .request_repaint_after(Duration::from_secs(60 - now.second() as u64));
        let time = now.format("%H:%M").to_string();
        let before = self.db.player.clock;
        let clock = &mut self.db.player.clock;
        let edit = &mut self.gallery.custom.edit_clock;
        let r = Rect::from_center_size(clock.center(l), vec2(244., 87.) * l.s);
        let response = ui.interact(
            r,
            ui.id().with("desk-clock"),
            if *edit {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        let dragged = response.dragged();
        if response.double_clicked() {
            *edit = !*edit;
        }
        if *edit && dragged {
            clock.place(l, r.center() + response.drag_delta());
        }
        let center = clock.center(l);
        let r = Rect::from_center_size(center, r.size());
        if *edit {
            l.panel(r, 21., 175);
            ui.painter().rect_stroke(
                r,
                (21. * l.s) as u8,
                Stroke::new(1.25, glass::white(165)),
                StrokeKind::Inside,
            );
            response.on_hover_cursor(if ui.input(|i| i.pointer.primary_down()) {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        } else {
            response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Doble clic para mover o personalizar");
        }
        let color = Color32::from_rgb(clock.color[0], clock.color[1], clock.color[2]);
        digits(
            ui.painter(),
            center + vec2(0., 2. * l.s),
            &time,
            clock.face,
            68. * l.s,
            Color32::from_black_alpha(94),
        );
        digits(ui.painter(), center, &time, clock.face, 68. * l.s, color);
        if *edit && !self.scene.settings && !self.desk.queue_open && !dragged {
            let width = 332.;
            let height = 222.;
            let x = (center.x - width / 2.).clamp(
                ui.max_rect().left() + 12.,
                ui.max_rect().right() - width - 12.,
            );
            let y = if r.bottom() + height + 20. <= ui.max_rect().bottom() {
                r.bottom() + 12.
            } else {
                r.top() - height - 12.
            };
            Area::new("edit-clock".into())
                .fixed_pos(pos2(x, y))
                .movable(false)
                .order(Order::Middle)
                .show(ui.ctx(), |ui| {
                    Frame::new()
                        .inner_margin(16)
                        .corner_radius(22)
                        .fill(Color32::from_rgba_unmultiplied(24, 26, 40, 244))
                        .stroke(Stroke::new(1., glass::white(52)))
                        .show(ui, |ui| {
                            ui.set_width(width - 32.);
                            let panel = ui
                                .allocate_exact_size(
                                    vec2(width - 32., height - 32.),
                                    Sense::hover(),
                                )
                                .0;
                            let at = |x, y| panel.min + vec2(x, y);
                            let p = ui.painter().clone();
                            p.text(
                                at(0., 12.),
                                Align2::LEFT_CENTER,
                                "Reloj",
                                FontId::new(19., FontFamily::Name("strong".into())),
                                WHITE,
                            );
                            p.text(
                                at(0., 38.),
                                Align2::LEFT_CENTER,
                                "Arrastra la hora para moverla",
                                FontId::proportional(14.),
                                glass::white(195),
                            );
                            if view::prefs::key(
                                ui,
                                Rect::from_center_size(at(261., 14.), vec2(77., 31.)),
                                "",
                                "Listo",
                                true,
                            ) {
                                *edit = false;
                            }
                            for (i, (face, label)) in [
                                (Face::Bold, "Clásico"),
                                (Face::Light, "Ligero"),
                                (Face::Digital, "Digital"),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let r = Rect::from_center_size(
                                    at(47. + 103. * i as f32, 88.),
                                    vec2(94., 56.),
                                );
                                let button = ui
                                    .interact(r, ui.id().with(("clock-style", i)), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                if button.clicked() {
                                    clock.face = face;
                                }
                                let selected = clock.face == face;
                                p.rect_filled(
                                    r,
                                    12,
                                    glass::white(if selected {
                                        36
                                    } else if button.hovered() {
                                        24
                                    } else {
                                        12
                                    }),
                                );
                                if selected {
                                    view::prefs::rim(ui, r, 12, color);
                                }
                                digits(&p, r.center() - vec2(0., 8.), "12:34", face, 21., color);
                                p.text(
                                    r.center() + vec2(0., 14.),
                                    Align2::CENTER_CENTER,
                                    label,
                                    FontId::proportional(12.),
                                    glass::white(215),
                                );
                            }
                            p.text(
                                at(0., 137.),
                                Align2::LEFT_CENTER,
                                "Color",
                                FontId::proportional(14.),
                                WHITE,
                            );
                            for (i, rgb) in [
                                [255, 255, 255],
                                [255, 186, 167],
                                [249, 209, 119],
                                [151, 227, 219],
                                [142, 192, 255],
                                [202, 176, 255],
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let center = at(64. + 32. * i as f32, 137.);
                                let swatch = Rect::from_center_size(center, Vec2::splat(29.));
                                if ui
                                    .interact(
                                        swatch,
                                        ui.id().with(("clock-rgb", i)),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    clock.color = rgb;
                                }
                                p.circle_filled(
                                    center,
                                    10.,
                                    Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                                );
                                if clock.color == rgb {
                                    p.circle_stroke(center, 13., Stroke::new(1., WHITE));
                                }
                            }
                            let mut child =
                                ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(
                                    at(278., 137.),
                                    vec2(37., 22.),
                                )));
                            child
                                .color_edit_button_srgb(&mut clock.color)
                                .on_hover_text("Color personalizado");
                            if view::prefs::key(
                                ui,
                                Rect::from_center_size(at(150., 174.), vec2(299., 30.)),
                                ic::ARROW_COUNTER_CLOCKWISE,
                                "Restablecer",
                                false,
                            ) {
                                *clock = Clock::default();
                            }
                        });
                });
        }
        if before != *clock {
            self.changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_customize_lock_and_restore() {
        for w in [850., 1440.] {
            let h = if w == 850. { 545. } else { 860. };
            let ctx = Context::default();
            let mut a = App::new(&ctx, None, vec![]);
            let s = w / 1440.;
            let layout = Layout {
                p: ctx.layer_painter(LayerId::background()),
                s,
                o: pos2(0., (h - 860. * s) / 2.),
                tilt: None,
            };
            let mut frame = 0;
            let mut run = |app: &mut App, p: Pos2, down: Option<bool>| {
                frame += 1;
                let mut events = vec![Event::PointerMoved(p)];
                if let Some(pressed) = down {
                    events.push(Event::PointerButton {
                        pos: p,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    });
                }
                let input = RawInput {
                    time: Some(frame as f64 * 0.05),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    CentralPanel::default()
                        .frame(Frame::NONE)
                        .show(ctx, |ui| app.desktop_clock(ui, &layout));
                });
            };
            let base = layout.at(1260., 164.);
            for state in [
                None,
                None,
                Some(true),
                Some(false),
                Some(true),
                Some(false),
                None,
                None,
            ] {
                run(&mut a, base, state);
            }
            assert!(a.gallery.custom.edit_clock);
            let target = layout.at(743., 211.);
            run(&mut a, base, Some(true));
            run(&mut a, target, None);
            run(&mut a, target, Some(false));
            let at = a.db.player.clock.center(&layout);
            assert!(at.distance(target) < 2., "{at:?} vs {target:?}");
            let origin = at + vec2(-150., 43.5 * s + 28.);
            for p in [
                origin + vec2(253., 88.),
                origin + vec2(96., 137.),
                origin + vec2(261., 14.),
            ] {
                for state in [None, None, Some(true), Some(false), None] {
                    run(&mut a, p, state);
                }
            }
            assert_eq!(a.db.player.clock.face, Face::Digital);
            assert_eq!(a.db.player.clock.color, [255, 186, 167]);
            assert!(!a.gallery.custom.edit_clock);
            let prefs: Preferences =
                serde_json::from_slice(&serde_json::to_vec(&a.db.player).unwrap()).unwrap();
            assert_eq!(prefs.clock, a.db.player.clock);
            run(&mut a, at, Some(true));
            run(&mut a, base, None);
            run(&mut a, base, Some(false));
            assert_eq!(prefs.clock, a.db.player.clock);
        }
    }
}
