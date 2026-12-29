use super::*;
use std::sync::atomic::Ordering::Relaxed;

impl App {
    pub(super) fn sound_dialog(&mut self, ctx: &Context) {
        let mut done = false;
        let previous = (self.db.eq.on, self.db.eq.bands, self.db.eq.fade);
        self.engine.eq.meters.store(true, Relaxed);
        let eq = &mut self.db.eq;
        let result = Modal::new("sound".into())
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(22)
                    .corner_radius(20)
                    .fill(PANEL),
            )
            .show(ctx, |ui| {
                ui.set_width(464.);
                ui.spacing_mut().item_spacing.y = 10.;
                let head = ui.allocate_exact_size(vec2(464., 30.), Sense::hover()).0;
                title(ui, head.left(), head.center().y, "Sonido", 23., WHITE, 210.);
                done = btn(
                    ui,
                    head.right() - 12.,
                    head.center().y,
                    ic::X,
                    "Volver",
                    DIM,
                );
                let row = ui.allocate_exact_size(vec2(464., 36.), Sense::hover()).0;
                toggle_row(
                    ui,
                    row,
                    ic::FADERS_HORIZONTAL,
                    "Ecualizador",
                    "Ajusta nueve bandas de frecuencia",
                    &mut eq.on,
                    self.db.reduce_motion,
                );
                for (k, (name, values)) in [
                    ("Plano", [0; 9]),
                    ("Graves", [6, 5, 4, 1, 0, -1, 0, 1, 1]),
                    ("Voz", [-4, -3, -2, 1, 3, 4, 3, 1, 0]),
                    ("Brillo", [0, 0, 0, -1, 0, 1, 3, 4, 5]),
                ]
                .into_iter()
                .enumerate()
                {
                    if chip(
                        ui,
                        rect(head.left() + k as f32 * 118., row.bottom() + 10., 109., 27.),
                        name,
                        eq.bands == values,
                    ) {
                        eq.bands = values;
                        eq.on = true
                    }
                }
                ui.add_space(27.);
                let r = ui.allocate_exact_size(vec2(464., 199.), Sense::hover()).0;
                block(ui, r, 14, Color32::from_rgb(23, 30, 39));
                let y = r.center().y;
                let mut points = vec![];
                let mut levels = vec![];
                for l in [-1., 0., 1.] {
                    ui.painter().hline(
                        r.x_range().shrink(12.),
                        y + 67. * l,
                        Stroke::new(1_f32, glass::white(23)),
                    );
                }
                for (i, (gain, label)) in eq
                    .bands
                    .iter_mut()
                    .zip(["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k"])
                    .enumerate()
                {
                    let x = r.left() + 26. + i as f32 * 51.5;
                    let resp = ui
                        .interact(
                            rect(x - 22., y - 77., 44., 154.),
                            ui.id().with(("hz", i)),
                            Sense::click_and_drag(),
                        )
                        .on_hover_cursor(CursorIcon::ResizeVertical);
                    if resp.double_clicked() {
                        *gain = 0;
                    } else if resp.dragged() || resp.clicked() {
                        if let Some(p) = resp.interact_pointer_pos() {
                            *gain = (((y - p.y) / 67.) * 12.).round().clamp(-12., 12.) as i32;
                            eq.on = true;
                        }
                    }
                    let level = self.engine.eq.level(i).sqrt();
                    let v = if self.db.reduce_motion {
                        0.
                    } else {
                        let old = self.desk.peaks[i];
                        old + (level - old) * if level > old { 0.46 } else { 0.14 }
                    };
                    self.desk.peaks[i] = v;
                    levels.push(pos2(x, y + 68. - v.min(1.) * 134.));
                    center(ui, pos2(x, r.bottom() - 15.), label, 12., DIM);
                    center(
                        ui,
                        pos2(x, r.top() + 14.),
                        &format!("{:+}", *gain),
                        12.,
                        if resp.hovered() { GREEN } else { WHITE },
                    );
                    points.push(pos2(x, y - (*gain as f32 / 12.) * 67.));
                }
                let contour = curve(&levels);
                let mut mesh = Mesh::default();
                for (j, &p) in contour.iter().enumerate() {
                    mesh.colored_vertex(p, Color32::from_rgba_unmultiplied(67, 204, 201, 90));
                    mesh.colored_vertex(
                        pos2(p.x, y + 69.),
                        Color32::from_rgba_unmultiplied(69, 129, 182, 9),
                    );
                    if j > 0 {
                        let k = (j * 2) as u32;
                        mesh.add_triangle(k - 2, k - 1, k);
                        mesh.add_triangle(k - 1, k + 1, k);
                    }
                }
                ui.painter().add(Shape::mesh(mesh));
                let color = if eq.on { GREEN } else { DIM };
                ui.painter()
                    .add(Shape::line(curve(&points), Stroke::new(2_f32, color)));
                for p in points {
                    ui.painter().circle_filled(p, 7., color);
                    ui.painter().circle_filled(p, 3., PANEL);
                }
                let bar = ui.allocate_exact_size(vec2(464., 28.), Sense::hover()).0;
                title(
                    ui,
                    bar.left(),
                    bar.center().y,
                    "Fundido entre canciones",
                    15.,
                    WHITE,
                    230.,
                );
                ui.spacing_mut().slider_width = 148.;
                ui.put(
                    bar.with_min_x(bar.left() + 234.),
                    Slider::new(&mut eq.fade, 0..=10).suffix(" s"),
                );
                let g = ui.allocate_exact_size(vec2(464., 31.), Sense::hover()).0;
                let d = g.width() * 0.46 * eq.fade as f32 / 10.;
                let x = g.center().x;
                for (a, b, dx, c) in [
                    (g.left(), x + d, -2. * d, GREEN),
                    (g.right(), x - d, 2. * d, Color32::from_rgb(160, 143, 255)),
                ] {
                    ui.painter().add(Shape::convex_polygon(
                        vec![
                            pos2(a, g.bottom()),
                            pos2(b, g.bottom()),
                            pos2(b + dx, g.top()),
                            pos2(a, g.top()),
                        ],
                        c.gamma_multiply(0.68),
                        Stroke::NONE,
                    ));
                }
            });
        if previous != (eq.on, eq.bands, eq.fade) {
            self.engine.eq.set(eq);
            self.changed();
        }
        if done || result.should_close() {
            self.desk.sound = false;
            self.engine.eq.meters.store(false, Relaxed);
        }
        if self.now.playing && !self.db.reduce_motion {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
    }
}

// Smoothstep interpolation stays inside each pair of EQ values.
fn curve(points: &[Pos2]) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(points.len() * 14);
    for pair in points.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        for j in 0..14 {
            let t = j as f32 / 14.;
            out.push(pos2(
                a.x + (b.x - a.x) * t,
                a.y + (b.y - a.y) * t * t * (3. - 2. * t),
            ));
        }
    }
    out.extend(points.last());
    out
}
