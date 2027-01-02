//! Compact controls shared by the player and desktop preferences.
use super::*;

pub(super) fn ink(color: Color32) -> Color32 {
    if color.r() as u32 * 299 + color.g() as u32 * 587 + color.b() as u32 * 114 > 145000 {
        BG
    } else {
        WHITE
    }
}
pub(crate) fn rim(ui: &Ui, r: Rect, rad: u8, c: Color32) {
    ui.painter()
        .rect_stroke(r, rad, Stroke::new(1., c), StrokeKind::Inside);
}
pub(crate) fn style(ui: &mut Ui) {
    ui.spacing_mut().button_padding = vec2(16., 10.);
    ui.spacing_mut().interact_size.y = 32.;
    let v = ui.visuals_mut();
    for (w, f, b) in [
        (&mut v.widgets.inactive, 15, 26),
        (&mut v.widgets.hovered, 30, 65),
        (&mut v.widgets.active, 45, 80),
    ] {
        w.corner_radius = CornerRadius::same(13);
        w.weak_bg_fill = glass::white(f);
        w.bg_stroke = Stroke::new(1., glass::white(b));
        w.expansion = 0.;
    }
    v.selection.bg_fill = accent().gamma_multiply(0.22);
}
pub(crate) fn surface(ctx: &Context) -> Frame {
    Frame::window(&ctx.style())
        .inner_margin(20)
        .corner_radius(23)
        .stroke(Stroke::new(1., glass::white(44)))
        .fill(finish::surface(Color32::from_rgba_unmultiplied(24, 24, 31, 246)))
}
pub(crate) fn key(ui: &mut Ui, r: Rect, icon: &str, label: &str, primary: bool) -> bool {
    let a = hit(ui, r, Sense::click());
    let active = a.hovered() || a.has_focus();
    let r = if a.is_pointer_button_down_on() {
        r.shrink(1.5)
    } else {
        r
    };
    let fill = if primary {
        accent()
    } else {
        glass::white(if active { 33 } else { 15 })
    };
    let c = if primary { ink(fill) } else { WHITE };
    block(ui, r, 13, fill);
    if active && primary {
        block(ui, r, 13, glass::white(30));
    }
    rim(ui, r, 13, glass::white(if active { 96 } else { 32 }));
    let font = FontId::new(14., FontFamily::Name("heading".into()));
    let span = ui.fonts(|f| f.layout_no_wrap(label.into(), font.clone(), c).size().x);
    let mid = r.center();
    let pad = if icon.is_empty() { 0. } else { 24. };
    if pad > 0. {
        center(ui, mid - vec2(span * 0.5 + 4., 0.), icon, 18., c);
    }
    ui.painter().text(
        mid + vec2(pad * 0.5, 0.),
        Align2::CENTER_CENTER,
        label,
        font,
        c,
    );
    a.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    a.clicked()
}
pub(crate) fn action(ui: &mut Ui, icon: &str, label: &str, primary: bool) -> bool {
    let w = ui.fonts(|f| {
        f.layout_no_wrap(
            label.into(),
            FontId::new(14., FontFamily::Name("heading".into())),
            WHITE,
        )
        .size()
        .x
    }) + 57.;
    let r = ui.allocate_exact_size(vec2(w, 39.), Sense::hover()).0;
    key(ui, r, icon, label, primary)
}
pub(crate) fn segments(ui: &mut Ui, r: Rect, labels: &[&str], index: usize) -> Option<usize> {
    block(ui, r, 15, Color32::from_black_alpha(64));
    rim(ui, r, 15, glass::white(17));
    let slots = r.shrink(4.);
    let w = slots.width() / labels.len() as f32;
    let mut choice = None;
    for (i, label) in labels.iter().enumerate() {
        let b = rect(slots.left() + w * i as f32, slots.top(), w, slots.height());
        let res = hit(ui, b, Sense::click());
        let on = index == i;
        if on || res.hovered() || res.has_focus() {
            block(ui, b, 11, if on { accent() } else { glass::white(17) });
            rim(ui, b, 11, glass::white(26));
        }
        let col = if on { ink(accent()) } else { glass::white(210) };
        ui.painter().text(
            b.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::new(14., FontFamily::Name("heading".into())),
            col,
        );
        res.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), on, *label)
        });
        if res.clicked() {
            choice = Some(i);
        }
    }
    choice
}
pub(super) fn switch(ui: &Ui, c: Pos2, v: f32, on: bool) {
    let r = Rect::from_center_size(c, vec2(51., 28.));
    block(
        ui,
        r,
        14,
        if on {
            accent()
        } else {
            Color32::from_rgb(66, 66, 78)
        },
    );
    rim(ui, r, 14, glass::white(38));
    let knob = r.left_center() + vec2(14. + v * 23., 0.);
    let color = if on { ink(accent()) } else { WHITE };
    ui.painter()
        .circle_filled(knob + vec2(0., 1.), 11., Color32::from_black_alpha(36));
    ui.painter().circle_filled(knob, 10.5, color);
    center(
        ui,
        knob,
        if on { ic::CHECK } else { ic::MINUS },
        14.,
        if on { accent() } else { BG },
    );
}
pub(crate) fn editor(
    ui: &mut Ui,
    p: &mut gallery::Preferences,
    frame: Option<&TextureHandle>,
    reduce: bool,
) -> bool {
    let mut changed = false;
    let compact = ui.available_width() < 300.;
    let head = band(ui, 32.);
    center(
        ui,
        head.left_center() + vec2(11., 0.),
        ic::SLIDERS,
        23.,
        accent(),
    );
    title(
        ui,
        head.left() + 34.,
        head.center().y,
        "Videoclip",
        22.,
        WHITE,
        145.,
    );
    if let Some(t) = frame {
        let [w, h] = t.size();
        let size = rect(head.right() - 113., head.top() + 2., 113., 28.);
        block(ui, size, 10, glass::white(15));
        center(ui, size.center(), &format!("{w} × {h}"), 13., DIM);
    }
    let h = band(ui, 18.);
    title(
        ui,
        h.left(),
        h.center().y,
        "Calidad máxima",
        15.,
        WHITE,
        200.,
    );
    let bar = band(ui, 43.);
    let levels = [0, 480, 720, 1080];
    let i = levels.iter().position(|&h| h == p.quality).unwrap_or(0);
    if let Some(j) = segments(ui, bar, &["Auto", "480p", "720p", "1080p"], i) {
        changed |= i != j;
        p.quality = levels[j];
    }
    if !compact {
        let h = band(ui, 18.);
        title(ui, h.left(), h.center().y, "Encuadre", 15., WHITE, 200.);
    }
    let row = band(ui, if compact { 41. } else { 85. });
    let w = (row.width() - 10.) * 0.5;
    for (i, (label, icon)) in [("Encajar", ic::ARROWS_IN), ("Llenar", ic::ARROWS_OUT)]
        .iter()
        .enumerate()
    {
        let full = i == 1;
        let r = rect(
            row.left() + i as f32 * (w + 10.),
            row.top(),
            w,
            row.height(),
        );
        let resp = hit(ui, r, Sense::click());
        let selected = p.fill == full;
        let color = if selected { accent() } else { WHITE };
        block(
            ui,
            r,
            14,
            if selected {
                accent().gamma_multiply(0.13)
            } else if resp.hovered() {
                glass::white(25)
            } else {
                glass::white(11)
            },
        );
        rim(
            ui,
            r,
            14,
            if selected { accent() } else { glass::white(26) },
        );
        if compact {
            center(ui, r.center() - vec2(33., 0.), icon, 18., color);
            center(ui, r.center() + vec2(12., 0.), label, 14., color);
        } else {
            let screen = Rect::from_center_size(r.center_top() + vec2(0., 30.), vec2(78., 44.));
            block(ui, screen, 6, BG);
            if let Some(tex) = frame {
                let ratio = tex.aspect_ratio() / screen.aspect_ratio();
                let k = vec2(ratio.min(1.), (1. / ratio).min(1.));
                let uv = if full {
                    vec2(k.y, k.x)
                } else {
                    Vec2::splat(1.)
                };
                let dest = if full {
                    screen
                } else {
                    Rect::from_center_size(screen.center(), screen.size() * k)
                };
                ui.painter().image(
                    tex.id(),
                    dest,
                    Rect::from_center_size(pos2(0.5, 0.5), uv),
                    WHITE,
                );
            } else {
                center(ui, screen.center(), icon, 24., color);
            }
            rim(ui, screen, 4, glass::white(62));
            center(ui, r.center_bottom() - vec2(0., 17.), label, 14., color);
            if selected {
                center(
                    ui,
                    r.right_top() + vec2(-16., 16.),
                    ic::CHECK,
                    16.,
                    accent(),
                );
            }
        }
        if resp.clicked() {
            p.fill = full;
            p.zoom = 1.;
            p.offset = [0.; 2];
            changed = true;
        }
    }
    let z = band(ui, if compact { 27. } else { 34. });
    title(ui, z.left(), z.center().y, "Zoom", 15., WHITE, 57.);
    let track = rect(z.left() + 61., z.top(), z.width() - 131., z.height());
    let mut val = (p.zoom - 0.5) / 2.;
    let drag = hit(ui, track, Sense::click_and_drag());
    if drag.clicked() || drag.dragged() {
        if let Some(cursor) = drag.interact_pointer_pos() {
            val = ((cursor.x - track.left()) / track.width()).clamp(0., 1.);
            p.zoom = (50. + 200. * val).round() * 0.01;
            changed = true;
        }
    }
    if drag.has_focus() {
        let step = ui.input(|i| {
            i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32
        });
        if step != 0 {
            p.zoom = (p.zoom + step as f32 * 0.05).clamp(0.5, 2.5);
            changed = true;
        }
    }
    let rail = Rect::from_center_size(track.center(), vec2(track.width(), 5.));
    let x = rail.left() + rail.width() * val;
    block(ui, rail, 3, glass::white(38));
    block(ui, rail.with_max_x(x), 3, accent());
    ui.painter()
        .circle_filled(pos2(x, track.center().y), 7., WHITE);
    center(
        ui,
        z.right_center() - vec2(26., 0.),
        &format!("{:.0} %", p.zoom * 100.),
        14.,
        WHITE,
    );
    let r = band(ui, 44.);
    #[cfg(test)]
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            "test-editor".into(),
            [
                bar.right_center() - vec2(32., 0.),
                row.right_center() - vec2(50., 0.),
                r.center(),
                r.left_bottom() + vec2(57., 27.),
                r.right_bottom() + vec2(-54., 27.),
            ],
        )
    });
    changed |= toggle_row(
        ui,
        r,
        ic::SUBTITLES,
        if compact {
            "Mostrar letra"
        } else {
            "Letra sobre el video"
        },
        "Mostrar la letra en este videoclip",
        &mut p.subtitles,
        reduce,
    );
    changed
}
