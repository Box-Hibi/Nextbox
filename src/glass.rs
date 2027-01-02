use super::*;
pub const DEFAULT: [Color32; 2] = [
    Color32::from_rgb(11, 101, 117),
    Color32::from_rgb(119, 155, 201),
];
#[derive(Default)]
pub struct Scene {
    pub settings: bool,
    pub focus: usize,
    from: Option<[Color32; 2]>,
    to: Option<[Color32; 2]>,
    since: f64,
    phase: f32,
    last: Option<f64>,
}
fn mix(a: Color32, b: Color32, weight: f32) -> Color32 {
    let f = weight.clamp(0., 1.);
    let k = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f + 0.5) as u8;
    Color32::from_rgb(k(a.r(), b.r()), k(a.g(), b.g()), k(a.b(), b.b()))
}
pub fn white(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}
// Closed-form damped oscillator. Time comes from the UI clock, not the frame count.
#[derive(Clone, Copy)]
struct Motion {
    value: f32,
    speed: f32,
    target: f32,
    at: f64,
}
impl Motion {
    fn step(&mut self, dt: f32) {
        let dx = self.value - self.target;
        let b = (self.speed + 18. * dx) / 16.;
        let (sin, cos) = (16. * dt).sin_cos();
        let fall = (-18. * dt).exp();
        let d = fall * (dx * cos + b * sin);
        self.value = self.target + d;
        self.speed = 16. * fall * (b * cos - dx * sin) - 18. * d;
    }
}
pub fn settle(u: f32) -> f32 {
    if u >= 1. {
        return 1.;
    }
    let mut m = Motion {
        value: 0.,
        speed: 0.,
        target: 1.,
        at: 0.,
    };
    m.step(u * 0.43);
    m.value
}
pub fn spring(ctx: &Context, id: egui::Id, target: f32, snap: bool) -> f32 {
    let at = ctx.input(|i| i.time);
    let mut m = ctx
        .data_mut(|d| d.get_temp::<Motion>(id))
        .unwrap_or(Motion {
            value: target,
            speed: 0.,
            target,
            at,
        });
    let dt = if target != m.target {
        (at - m.at).min(0.016)
    } else {
        at - m.at
    };
    m.target = target;
    m.at = at;
    m.step(dt.clamp(0., 1.) as f32);
    if snap || ((m.value - target).abs() < 0.002 && m.speed.abs() < 0.03) {
        m.value = target;
        m.speed = 0.;
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, m));
    m.value
}

impl Scene {
    fn palette_at(&self, now: f64) -> [Color32; 2] {
        let t = ((now - self.since) / 0.85).clamp(0., 1.) as f32;
        let u = t * t * (3. - 2. * t);
        let from = self.from.unwrap_or(DEFAULT);
        let to = self.to.unwrap_or(DEFAULT);
        [mix(from[0], to[0], u), mix(from[1], to[1], u)]
    }
    pub fn paint(&mut self, ui: &Ui, target: [Color32; 2], animate: bool, reduced: bool) {
        if crate::view::finish::oled(){ui.painter().rect_filled(ui.max_rect(),0,Color32::BLACK);return}
        let now = ui.input(|i| i.time);
        if self.to != Some(target) {
            self.from = Some(if reduced || self.to.is_none() {
                target
            } else {
                self.palette_at(now)
            });
            self.to = Some(target);
            self.since = now;
        }
        if animate && !reduced {
            self.phase += self.last.map_or(0., |t| (now - t).clamp(0., 0.25) as f32);
            ui.ctx().request_repaint_after(Duration::from_millis(59));
        }
        self.last = Some(now);
        if self.from != self.to && !reduced && now - self.since < 0.85 {
            ui.ctx().request_repaint();
        }
        let c = if reduced {
            target
        } else {
            self.palette_at(now)
        };
        field(ui, ui.max_rect(), c, self.phase, false)
    }
}
// Interpolated colour field. The mesh is independent of the monitor resolution.
pub fn field(ui: &Ui, r: Rect, [a, b]: [Color32; 2], phase: f32, banner: bool) {
    if crate::view::finish::oled(){ui.painter().rect_filled(r,0,Color32::BLACK);return}
    let mut m = Mesh::default();
    let (cols, rows) = (44, if banner { 12 } else { 28 });
    let t = phase * if banner { 0.28 } else { 0.61 };
    for j in 0..=rows {
        for i in 0..=cols {
            let x = i as f32 / cols as f32;
            let y = j as f32 / rows as f32;
            let vertex = pos2(r.left() + r.width() * x, r.top() + r.height() * y);
            let (x, y) = if banner {
                (x, y)
            } else {
                (
                    x + 0.054 * (y * 6.1 + t * 1.4).sin() + 0.06 * (t * 1.6 - x * 7.).cos(),
                    y + 0.057 * (x * 5.8 + t).cos() + 0.051 * (t * 2.1 + y * 5.).sin(),
                )
            };
            let spot = |u: f32, v: f32| (-u * u - v * v).exp();
            let main = spot(
                (x - 0.6 - 0.19 * t.sin()) * 2.75,
                (y - 0.34 - 0.21 * (t * 0.76).cos()) * 1.95,
            );
            let low = spot(
                (x - 0.13 - 0.16 * (t * 0.7).sin()) * 3.25,
                (y - 0.63 + 0.11 * t.cos()) * 2.2,
            );
            let high = spot(
                (x - 0.38 - 0.22 * (t * 0.9).cos()) * 3.5,
                (y - 0.07 - 0.12 * t.sin()) * 2.4,
            );
            let edge = spot(
                (x - 0.98 + 0.15 * t.cos()) * 4.,
                (y - 0.45 - 0.3 * t.sin()) * 2.9,
            );
            let glow = if banner {
                0.
            } else {
                let cloud =
                    |u: f32, v: f32, scale: f32| spot((x - u) * scale * 1.6, (y - v) * scale);
                0.41 * cloud(0.46 + 0.4 * (0.87 * t).cos(), 0.46 + 0.34 * t.sin(), 4.)
                    + 0.38
                        * cloud(
                            0.5 + 0.41 * (t + 2.).cos(),
                            0.52 + 0.36 * (1.3 * t).sin(),
                            3.6,
                        )
            };
            let end = if banner {
                (1. - y).powf(1.5)
            } else {
                (1. - 0.95 * (j as f32 / rows as f32).powi(2))
                    * (1. - 0.54 * (2. * i as f32 / cols as f32 - 1.).powi(2))
            };
            let c = |k: usize| {
                let base = if banner { 23. } else { 6. };
                (base
                    + end
                        * (((main * 0.82 + low * 0.7 + edge * 0.37)
                            * if banner { 1. } else { 0.62 }
                            + glow)
                            * a[k] as f32
                            + ((high * 0.58 + edge * 0.36) * if banner { 1. } else { 0.72 }
                                + glow * 0.28)
                                * b[k] as f32))
                    .min(204.) as u8
            };
            m.colored_vertex(vertex, Color32::from_rgb(c(0), c(1), c(2)));
            if i > 0 && j > 0 {
                let p = j * (cols + 1) + i;
                m.add_triangle(p, p - 1, p - cols - 2);
                m.add_triangle(p, p - cols - 2, p - cols - 1);
            }
        }
    }
    ui.painter().add(m);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spring_is_independent_of_frame_rate() {
        let mut a = Motion {
            value: 0.,
            speed: 0.,
            target: 200.,
            at: 0.,
        };
        let mut b = a;
        for _ in 0..10 {
            a.step(1. / 30.)
        }
        for _ in 0..40 {
            b.step(1. / 120.)
        }
        assert!((a.value - b.value).abs() < 0.01);
        assert!((a.value - 200.).abs() < 1.);
        assert_eq!(settle(0.), 0.);
        assert_eq!(settle(1.), 1.);
    }
}
