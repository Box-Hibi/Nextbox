//! Transient UI effects. Only visible, active effects schedule another frame.
use egui::*;
use std::time::Duration;

pub fn reduced(ctx: &Context, value: bool) {
    ctx.data_mut(|d| d.insert_temp("low-motion".into(), value));
}
fn quiet(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>("low-motion".into()).unwrap_or(false))
}

#[derive(Clone, Copy)]
struct Wave {
    widget: Id,
    layer: LayerId,
    bounds: Rect,
    origin: Pos2,
    start: f64,
}

// Paint in the widget's own layer after its icon and background. Reading egui's
// resolved click also covers modal controls without intercepting scroll or drag.
pub fn ripple(ctx: &Context) {
    let key = Id::new("click-wave");
    let previous = ctx.data_mut(|d| d.remove_temp::<Option<Wave>>(key).flatten());
    if quiet(ctx) {
        return;
    }
    let now = ctx.input(|i| i.time);
    let click = ctx
        .interaction_snapshot(|s| s.clicked)
        .and_then(|id| ctx.read_response(id))
        .filter(|r| r.enabled() && r.clicked_by(PointerButton::Primary) && r.sense.senses_click())
        .and_then(|r| {
            Some(Wave {
                widget: r.id,
                layer: r.layer_id,
                bounds: r.interact_rect,
                origin: r.interact_pointer_pos()?,
                start: now,
            })
        });
    let Some(wave) = click.or(previous) else {
        return;
    };
    let t = ((now - wave.start) / 0.42).clamp(0., 1.) as f32;
    if t >= 1. || !wave.bounds.is_positive() {
        return;
    }
    let Some(r) = ctx.read_response(wave.widget) else {
        return;
    };
    if r.layer_id != wave.layer || r.interact_rect != wave.bounds {
        return;
    }
    let p = ctx.layer_painter(wave.layer).with_clip_rect(wave.bounds);
    // Inscribe the halo in the control. A rectangular scissor cuts a circular button at its corners.
    let reach = (wave.bounds.height().min(wave.bounds.width()) * 0.5 - 2.).min(34.);
    if reach <= 3. {
        return;
    }
    let center = wave.bounds.center();
    let origin = pos2(
        wave.origin.x.clamp(
            wave.bounds.left() + reach + 2.,
            wave.bounds.right() - reach - 2.,
        ),
        center.y,
    );
    let radius = 3. + (reach - 3.) * (1. - (1. - t).powi(3));
    let alpha = (1. - t).powi(2);
    p.circle_filled(
        origin,
        radius,
        Color32::from_rgba_unmultiplied(75, 222, 215, (85. * alpha) as u8),
    );
    p.circle_stroke(
        origin,
        radius,
        Stroke::new(1.7_f32, Color32::from_white_alpha((169. * alpha) as u8)),
    );
    ctx.data_mut(|d| d.insert_temp(key, Some(wave)));
    ctx.request_repaint_after(Duration::from_millis(16));
}

#[derive(Default, Clone)]
struct Visible {
    pass: u64,
    items: std::collections::HashMap<Id, (f64, u64)>,
}
fn age(ctx: &Context, key: Id) -> f64 {
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let frames = d.get_temp_mut_or_default::<Visible>("onscreen-items".into());
        if frames.pass != pass {
            frames.items.retain(|_, (_, last)| pass <= *last + 1);
            frames.pass = pass;
        }
        let (since, last) = frames.items.entry(key).or_insert((now, pass));
        *last = pass;
        now - *since
    })
}
pub fn transition(ui: &Ui, key: Id) -> f32 {
    let now = ui.input(|i| i.time);
    let start = ui.ctx().data_mut(|d| {
        let last = d.get_temp_mut_or_insert_with(Id::new("navigation"), || (key, now - 1.));
        if last.0 != key {
            *last = (key, now);
        }
        last.1
    });
    if quiet(ui.ctx()) || now - start >= 0.22 {
        return 1.;
    }
    ui.ctx().request_repaint_after(Duration::from_millis(16));
    1. - (1. - ((now - start) / 0.22) as f32).powi(3)
}
pub fn reveal(ui: &Ui, key: Id, delay: f64) -> f32 {
    if quiet(ui.ctx()) {
        return 1.;
    }
    let t = ((age(ui.ctx(), key) - delay) / 0.27).clamp(0., 1.) as f32;
    if t < 1. {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
    1. - (1. - t).powi(3)
}

// Missing artwork is not necessarily pending. After two sweeps fall back to
// the regular icon and let the event loop sleep until a worker delivers art.
pub fn pending(ui: &Ui, r: Rect, radius: u8) -> bool {
    if quiet(ui.ctx()) || !ui.is_rect_visible(r) {
        return false;
    }
    let key = ui.next_auto_id().with(("waiting-art", radius));
    if age(ui.ctx(), key) >= 2.8 {
        return false;
    }
    skeleton(ui, r, radius);
    true
}

pub fn skeleton(ui: &Ui, r: Rect, radius: u8) {
    if !r.is_positive() || !ui.is_rect_visible(r) {
        return;
    }
    let base = Color32::from_rgb(36, 39, 46);
    ui.painter().rect_filled(r, radius, base);
    if quiet(ui.ctx()) {
        return;
    }
    ui.ctx().request_repaint_after(Duration::from_millis(25));
    let viewport = ui.clip_rect();
    let phase = ui.input(|i| (i.time / 1.4).rem_euclid(1.) as f32);
    let spread = (viewport.width() * 0.21).clamp(95., 300.);
    let mid = viewport.left() - spread + phase * (viewport.width() + 2. * spread);
    let sweep = |y: f32| mid + (viewport.center().y - y) * 0.21;
    if r.right() < sweep(r.bottom()) - spread || r.left() > sweep(r.top()) + spread {
        return;
    }
    // Sample a diagonal highlight inside the rounded silhouette. All tiles
    // share the same clock and use the rasterizer's opaque gradient path.
    let rad = (radius as f32).min(r.width() * 0.5).min(r.height() * 0.5);
    let steps = if rad > 20. { 32 } else { 12 };
    let mut mesh = Mesh::default();
    const N: u32 = 13;
    for row in 0..=steps {
        let y = r.center().y
            - r.height() * 0.5 * (std::f32::consts::PI * row as f32 / steps as f32).cos();
        let dy = ((y - r.center().y).abs() - r.height() * 0.5 + rad).max(0.);
        let inset = rad - (rad * rad - dy * dy).max(0.).sqrt();
        let half = (r.width() * 0.5 - inset).max(0.);
        let x0 = sweep(y);
        for col in 0..N {
            let x = (x0 + spread * (col as f32 / 6. - 1.))
                .clamp(r.center().x - half, r.center().x + half);
            let u = ((x - x0) / spread).clamp(-1., 1.);
            let v = (1. - u * u).powi(3);
            let c = Color32::from_rgb(
                36 + (34. * v) as u8,
                39 + (41. * v) as u8,
                46 + (44. * v) as u8,
            );
            mesh.colored_vertex(pos2(x, y), c);
            if row > 0 && col > 0 {
                let j = row * N + col;
                mesh.add_triangle(j - N - 1, j - N, j);
                mesh.add_triangle(j - N - 1, j, j - 1);
            }
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(t: f64) -> RawInput {
        RawInput {
            time: Some(t),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320., 200.))),
            ..Default::default()
        }
    }
    #[test]
    fn sweep_moves_and_stops_for_reduced_motion_or_missing_art() {
        let ctx = Context::default();
        let frame = |time: f64, reduce: bool| {
            let mut pending_art = false;
            let out = ctx.run(input(time), |c| {
                reduced(c, reduce);
                CentralPanel::default().show(c, |ui| {
                    pending_art = pending(
                        ui,
                        Rect::from_center_size(pos2(160., 100.), vec2(290., 166.)),
                        10,
                    )
                });
            });
            let center = out.shapes.iter().find_map(|s| match &s.shape {
                Shape::Mesh(m) => m
                    .vertices
                    .iter()
                    .max_by_key(|v| v.color.g())
                    .map(|v| v.pos.x),
                _ => None,
            });
            (
                pending_art,
                center,
                out.viewport_output[&ViewportId::ROOT].repaint_delay,
            )
        };
        let first = frame(0.52, false);
        let second = frame(0.84, false);
        assert!(first.1.unwrap() + 50. < second.1.unwrap());
        assert!(second.2 < Duration::from_millis(50));
        assert!(!frame(3.5, false).0);
        assert_eq!(frame(3.7, false).2, Duration::MAX);
        assert!(!frame(3.8, true).0);
        assert_eq!(frame(3.9, true).2, Duration::MAX);
    }
    #[test]
    fn ripple_follows_real_click_and_expires() {
        let ctx = Context::default();
        ctx.on_end_pass("wave-test", std::sync::Arc::new(ripple));
        let origin = pos2(62., 71.);
        let frame = |t, down: Option<bool>, low| {
            let mut i = input(t);
            i.events.push(Event::PointerMoved(origin));
            if let Some(pressed) = down {
                i.events.push(Event::PointerButton {
                    pos: origin,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let out = ctx.run(i, |c| {
                reduced(c, low);
                CentralPanel::default().show(c, |ui| {
                    ui.interact(
                        Rect::from_min_max(pos2(50., 50.), pos2(126., 90.)),
                        "test-button".into(),
                        Sense::click(),
                    );
                });
            });
            out.shapes.iter().find_map(|s| match &s.shape {
                Shape::Circle(c) if c.center == pos2(70., 70.) => {
                    assert!(c.radius <= 18.);
                    assert_eq!(s.clip_rect.width(), 76.);
                    Some(c.radius)
                }
                _ => None,
            })
        };
        assert!(frame(0., None, false).is_none());
        frame(0.1, Some(true), false);
        let small = frame(0.2, Some(false), false).unwrap();
        assert!(frame(0.31, None, false).unwrap() > small);
        assert!(frame(0.7, None, false).is_none());
        frame(0.8, Some(true), true);
        assert!(frame(0.9, Some(false), true).is_none());
    }
    #[test]
    fn entry_restarts_only_when_item_reenters_view() {
        let ctx = Context::default();
        let frame = |t, visible, reduce| {
            let mut value = 0.;
            let _ = ctx.run(input(t), |c| {
                reduced(c, reduce);
                CentralPanel::default().show(c, |ui| {
                    reveal(ui, "always".into(), 0.);
                    if visible {
                        value = reveal(ui, "tile".into(), 0.02);
                    }
                });
            });
            value
        };
        assert_eq!(frame(0., true, false), 0.);
        assert!((0.01..0.99).contains(&frame(0.12, true, false)));
        assert_eq!(frame(1., true, false), 1.);
        frame(1.1, false, false);
        assert_eq!(frame(1.2, true, false), 0.);
        assert_eq!(frame(1.25, true, true), 1.);
    }
}
