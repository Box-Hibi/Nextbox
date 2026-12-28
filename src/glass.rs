// The refraction map and background are static between style/size changes.
// Render them once in software so an idle window needs no animation timer.
use super::*;
#[derive(Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Tone {
    #[default]
    Mint,
    Lagoon,
    Cherry,
    Graphite,
}
impl Tone {
    pub fn highlight(self) -> Color32 {
        match self {
            Self::Mint => Color32::from_rgb(64, 240, 216),
            Self::Lagoon => Color32::from_rgb(135, 206, 255),
            Self::Cherry => Color32::from_rgb(255, 135, 165),
            Self::Graphite => Color32::from_rgb(220, 228, 247),
        }
    }
}
#[derive(Default)]
pub struct Scene {
    key: Option<([usize; 2], Tone, u8)>,
    surface: Option<TextureHandle>,
    bar: Option<(usize, Tone, u8, TextureHandle)>,
    pub settings: bool,
    pub focus: usize,
}
const NIGHT: Color32 = Color32::from_rgb(9, 15, 30);
fn mix(a: Color32, b: Color32, weight: f32) -> Color32 {
    let f = weight.clamp(0., 1.);
    let k = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f + 0.5) as u8;
    Color32::from_rgb(k(a.r(), b.r()), k(a.g(), b.g()), k(a.b(), b.b()))
}
// Brand light from the edge of the virtual disc and beneath the transport.
// This is a field of reflected light, independent of the images in the library.
fn canvas(w: usize, h: usize, tone: Tone) -> ColorImage {
    let (key, secondary) = match tone {
        Tone::Mint => ([23., 187., 166.], [69., 68., 164.]),
        Tone::Lagoon => ([60., 144., 229.], [106., 56., 184.]),
        Tone::Cherry => ([223., 58., 100.], [127., 50., 133.]),
        Tone::Graphite => ([109., 123., 141.], [67., 80., 100.]),
    };
    let mut pixels = Vec::with_capacity(w * h);
    let spot = |x: f32, y: f32| (1. - x * x - y * y).max(0.).powi(3);
    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let left = spot((u + 0.025) * 2.9, (v - 0.08) * 1.64);
            let foot = spot((u - 0.25) * 2.9, (v - 1.08) * 3.15);
            let right = spot((u - 0.98) * 2.9, (v - 1.04) * 3.1);
            let main = spot((u - 0.38) * 1.4, (v - 0.34) * 1.7) * 0.6;
            let violet = spot((u - 0.52) * 2., (v + 0.05) * 2.) * 0.38 + foot * 0.73;
            let teal = main * 0.60 + left * 0.27 + right * 0.50;
            let grain = (((x * 137 + y * 1117 + x * y * 23) % 79) as f32 / 79. - 0.5) * 2.4;
            let channel = |i: usize| {
                ([9., 11., 25.][i] + key[i] * teal + secondary[i] * violet + grain) as u8
            };
            pixels.push(Color32::from_rgb(channel(0), channel(1), channel(2)));
        }
    }
    ColorImage {
        size: [w, h],
        pixels,
    }
}
fn lens(pic: &mut ColorImage, rect: Rect, radius: f32, density: f32) {
    let [w, h] = pic.size;
    let r = radius.min(rect.height() / 2.).min(rect.width() / 2.);
    if r < 1. {
        return;
    }
    let inner = rect.shrink(r);
    let x0 = (rect.left() - 12.) as usize;
    let y0 = (rect.top() - 12.) as usize;
    let x1 = ((rect.right() + 12.) as usize).min(w);
    let y1 = ((rect.bottom() + 16.) as usize).min(h);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let crop: Vec<_> = (y0..y1)
        .flat_map(|y| pic.pixels[y * w + x0..y * w + x1].iter().copied())
        .collect();
    let sample = |p: Pos2| {
        crop[((p.y as usize).clamp(y0, y1 - 1) - y0) * (x1 - x0) + (p.x as usize).clamp(x0, x1 - 1)
            - x0]
    };
    for y in y0..y1 {
        for x in x0..x1 {
            let pos = pos2(x as f32 + 0.5, y as f32 + 0.5);
            let delta = pos - inner.clamp(pos);
            let depth = r - delta.length();
            let base = sample(pos);
            let out = &mut pic.pixels[y * w + x];
            if depth < -0.6 {
                *out = mix(
                    base,
                    Color32::BLACK,
                    0.25 * (1. + depth / 14.).max(0.).powi(2),
                );
                continue;
            }
            let edge = (1. - depth / 12.).clamp(0., 1.);
            let norm = delta / r;
            let uv = pos - norm * (edge * edge * 19.) + (rect.center() - pos) * 0.036;
            let mut rgb = [0u32; 3];
            for i in -1..=1 {
                for j in -1..=1 {
                    let p = sample(uv + vec2(i as f32, j as f32) * (1.7 + 2.5 * density));
                    for k in 0..3 {
                        rgb[k] += p[k] as u32;
                    }
                }
            }
            let [a, b, c] = rgb.map(|n| (n / 9) as u8);
            let mut col = Color32::from_rgb(a, b, c);
            let t = (pos.y - rect.top()) / rect.height();
            let s = (pos.x - rect.left()) / rect.width();
            let glint = (norm.x * 0.74 + norm.y * 0.68).abs();
            let caustic = (1. - (depth - 3.).abs() / 3.).max(0.).powi(2);
            let shine = (0.5 + 0.5 * (s * 6.8 + t * 1.2).cos()).powi(3);
            col = mix(col, NIGHT, 0.10 + density * 0.61);
            col = mix(
                col,
                Color32::WHITE,
                0.012 + 0.040 * (1. - t) + 0.039 * shine + 0.082 * density,
            );
            col = mix(col, Color32::BLACK, caustic * 0.22);
            col = mix(
                col,
                Color32::WHITE,
                (0.14 + 0.45 * glint * glint + 0.14 * shine) * (1.48 - depth).clamp(0., 1.)
                    + 0.08 * edge * shine,
            );
            *out = mix(base, col, (depth + 0.6).clamp(0., 1.));
        }
    }
}
impl Scene {
    pub fn paint(&mut self, ui: &Ui, db: &Library) {
        let screen = ui.max_rect();
        let w = screen.width();
        let h = screen.height();
        let scale = (1600. / w).min(1100. / h).min(1.);
        let size = [(w * scale).round() as usize, (h * scale).round() as usize];
        let key = (size, db.tone, db.density);
        if self.key != Some(key) {
            let mut pic = canvas(size[0], size[1], db.tone);
            let d = db.density.min(100) as f32 / 100.;
            let mut glass = |r: Rect, rad: f32| {
                lens(
                    &mut pic,
                    Rect::from_min_size(r.min * scale, r.size() * scale),
                    rad * scale,
                    d,
                )
            };
            {
                let z = (w / 1600.).min(h / 1000.);
                let at = |x: f32, y: f32, width: f32, height: f32| {
                    Rect::from_center_size(
                        pos2(w / 2. + (x - 800.) * z, h / 2. + (y - 500.) * z),
                        vec2(width, height) * z,
                    )
                };
                glass(at(800., 886., 1388., 128.), 64. * z);
                glass(at(811., 55., 722., 77.), 39. * z);
            }
            let texture = ui
                .ctx()
                .load_texture("Cristal", pic, TextureOptions::LINEAR);
            self.surface = Some(texture);
            self.key = Some(key);
        }
        Image::new(self.surface.as_ref().unwrap()).paint_at(ui, screen);
    }
}
pub fn white(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}
pub fn bubble(ui: &Ui, r: Rect, active: bool) {
    let p = ui.painter();
    let radius = (r.height() / 2.).min(60.) as u8;
    p.rect_filled(
        r,
        radius,
        if active {
            Color32::from_rgba_premultiplied(9, 51, 46, 54)
        } else {
            white(14)
        },
    );
    p.rect_stroke(
        r,
        radius,
        Stroke::new(
            1.,
            if active {
                Color32::from_rgba_premultiplied(26, 120, 110, 133)
            } else {
                white(68)
            },
        ),
        StrokeKind::Inside,
    );
    let q = r.shrink(1.);
    let top = p.with_clip_rect(
        r.with_max_y(r.top() + r.height() * 0.25)
            .intersect(p.clip_rect()),
    );
    top.rect_stroke(
        q,
        radius.saturating_sub(1),
        Stroke::new(1., white(33)),
        StrokeKind::Inside,
    );
    let rad = r.height() / 2. - 1.;
    for (x, angle) in [(r.left() + rad + 1., 3.26), (r.right() - rad - 1., 0.17)] {
        p.add(Shape::line(
            (0..12)
                .map(|i| pos2(x, r.center().y) + Vec2::angled(angle + i as f32 * 0.101) * rad)
                .collect(),
            Stroke::new(1., white(88)),
        ));
    }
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
    pub fn dock(&mut self, ui: &Ui, db: &Library, r: Rect) {
        // Cache one strip. Resizing the window never allocates a full desktop backdrop.
        let w = r.width().clamp(400., 1920.) as usize;
        if self
            .bar
            .as_ref()
            .is_none_or(|(n, t, d, _)| (*n, *t, *d) != (w, db.tone, db.density))
        {
            let mut pic = ColorImage::new([w, 84], Color32::BLACK);
            let tone = db.tone.highlight();
            for (i, pixel) in pic.pixels.iter_mut().enumerate() {
                let x = (i % w) as f32 / w as f32;
                let y = (i / w) as f32 / 84.;
                let light = |u: f32, v: f32| (1. - u * u - v * v).max(0.).powi(3);
                let teal =
                    light((x - 0.18) * 3.8, (y - 1.) * 0.87) + light((x - 0.97) * 4.4, y * 1.2);
                let blue = light((x - 0.65) * 2.5, (y - 1.1) * 0.86);
                *pixel = mix(
                    mix(Color32::from_gray(3), tone, 0.21 * teal),
                    Color32::from_rgb(121, 91, 237),
                    0.25 * blue,
                );
            }
            let frame = Rect::from_min_max(pos2(7., 6.), pos2(w as f32 - 7., 78.));
            lens(&mut pic, frame, 20., db.density.min(100) as f32 / 100.);
            self.bar = Some((
                w,
                db.tone,
                db.density,
                ui.ctx()
                    .load_texture("Controles", pic, TextureOptions::LINEAR),
            ));
        }
        if let Some((_, _, _, tex)) = &self.bar {
            Image::new(tex).paint_at(ui, r);
        }
    }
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
