// Rasterize egui meshes directly to the window's XRGB buffer. No graphics driver API
// or extra full-size texture is required. Solid spans take the fast path.
use egui::{
    epaint::{Primitive, Vertex},
    *,
};
use std::collections::HashMap;
#[derive(Default)]
pub struct Raster {
    textures: HashMap<TextureId, ColorImage>,
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}
fn packed(color: Color32) -> u32 {
    u32::from_be_bytes([0, color.r(), color.g(), color.b()])
}
// Inputs are premultiplied sRGBA.
fn blend(dest: u32, src: [u32; 4]) -> u32 {
    let inv = 255 - src[3].min(255);
    let mix =
        |i: usize, shift: u32| (src[i] + (((dest >> shift) & 255) * inv + 127) / 255).min(255);
    (mix(0, 16) << 16) | (mix(1, 8) << 8) | mix(2, 0)
}
impl Raster {
    pub fn paint(&mut self, target: &mut [u32], width: usize, ctx: &Context, out: FullOutput) {
        let scale = out.pixels_per_point;
        for (id, delta) in out.textures_delta.set {
            let size = delta.image.size();
            let pixels = match delta.image {
                ImageData::Font(f) => f.srgba_pixels(None).collect::<Vec<_>>(),
                ImageData::Color(img) => std::sync::Arc::unwrap_or_clone(img).pixels,
            };
            if let Some([x, y]) = delta.pos {
                let Some(texture) = self.textures.get_mut(&id) else {
                    continue;
                };
                for (row, line) in pixels.chunks_exact(size[0]).enumerate() {
                    let offset = (y + row) * texture.width() + x;
                    texture.pixels[offset..offset + size[0]].copy_from_slice(line);
                }
            } else {
                self.textures.insert(id, ColorImage { size, pixels });
            }
        }
        let bounds = Rect::from_min_size(
            Pos2::ZERO,
            vec2(width as f32, (target.len() / width) as f32),
        );
        for cmd in ctx.tessellate(out.shapes, scale) {
            let Primitive::Mesh(mesh) = cmd.primitive else {
                continue;
            };
            let Some(tex) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let clip = Rect::from_min_max(cmd.clip_rect.min * scale, cmd.clip_rect.max * scale)
                .intersect(bounds);
            if !clip.is_positive() {
                continue;
            }
            for ix in mesh.indices.as_chunks::<3>().0 {
                let vs = [0, 1, 2].map(|i| {
                    let mut v = mesh.vertices[ix[i] as usize];
                    v.pos = v.pos * scale;
                    v
                });
                triangle(
                    target,
                    width,
                    tex,
                    clip,
                    vs,
                    mesh.texture_id == TextureId::default(),
                );
            }
        }
        for id in out.textures_delta.free {
            self.textures.remove(&id);
        }
    }
}

fn triangle(
    target: &mut [u32],
    width: usize,
    tex: &ColorImage,
    clip: Rect,
    mut vs: [Vertex; 3],
    font_atlas: bool,
) {
    vs.sort_unstable_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
    let [a, b, c] = vs;
    let ab = b.pos - a.pos;
    let ac = c.pos - a.pos;
    let det = cross(ab, ac);
    if det.abs() < 0.00001 {
        return;
    }
    let solid = a.uv == Pos2::ZERO
        && b.uv == a.uv
        && c.uv == a.uv
        && a.color == b.color
        && b.color == c.color
        && a.color.a() == 255;
    let flat = a.uv == Pos2::ZERO
        && b.uv == a.uv
        && c.uv == a.uv
        && a.color == b.color
        && a.color == c.color;
    // Rotated glyphs need subpixel coverage. Keep the original fast paths
    // for axis-aligned text, backgrounds, covers and video.
    let rotated_text = font_atlas
        && a.uv != b.uv
        && a.pos.y != b.pos.y
        && b.pos.y != c.pos.y
        && a.color == b.color
        && b.color == c.color;
    let flat_color = a.color.to_array().map(u32::from);
    // Gradients over video need only one opacity per scanline.
    let vertical = a.uv == Pos2::ZERO
        && b.uv == a.uv
        && c.uv == a.uv
        && !flat
        && ((a.pos.y == b.pos.y && a.color == b.color)
            || (c.pos.y == b.pos.y && c.color == b.color));
    let white = a.color == Color32::WHITE && a.color == b.color && a.color == c.color;
    // When an image maps to physical pixels 1:1, the
    // source and destination offsets coincide. Verify all corners, including
    // the image bounds, before bypassing UV interpolation on the inner loop.
    let aligned = white
        && [a, b, c].iter().all(|v| {
            v.pos.x == v.uv.x * tex.width() as f32 && v.pos.y == v.uv.y * tex.height() as f32
        });
    let field = a.uv == Pos2::ZERO
        && b.uv == a.uv
        && c.uv == a.uv
        && a.color.a() == 255
        && b.color.a() == 255
        && c.color.a() == 255
        && !solid
        && !vertical;
    // Per-channel slopes across the ambient field are constant for a triangle.
    let slope = if field {
        [0, 1, 2].map(|i| {
            ((b.color[i] as f32 - a.color[i] as f32) * ac.y
                - (c.color[i] as f32 - a.color[i] as f32) * ab.y)
                / det
        })
    } else {
        [0.; 3]
    };
    // For axis-aligned images, each scanline uses just one row of the texture.
    let straight = white
        && a.pos.y != c.pos.y
        && ((a.pos.y == b.pos.y && a.uv.y == b.uv.y) || (c.pos.y == b.pos.y && c.uv.y == b.uv.y));
    let du = ((b.uv.x - a.uv.x) * ac.y - (c.uv.x - a.uv.x) * ab.y) / det;
    let intersect = |u: Pos2, v: Pos2, y: f32| u.x + (v.x - u.x) * (y - u.y) / (v.y - u.y);
    let pixel = |v: f32| (v - 0.5).ceil() as usize;
    for y in pixel(a.pos.y.max(clip.top()))..pixel(c.pos.y.min(clip.bottom())) {
        let fy = y as f32 + 0.5;
        let s = intersect(a.pos, c.pos, fy);
        let t = if fy < b.pos.y {
            intersect(a.pos, b.pos, fy)
        } else {
            intersect(b.pos, c.pos, fy)
        };
        let x0 = pixel(s.min(t).max(clip.left()));
        let x1 = pixel(s.max(t).min(clip.right()));
        if x1 <= x0 {
            continue;
        }
        let span = &mut target[y * width + x0..y * width + x1];
        if solid {
            span.fill(packed(a.color));
            continue;
        }
        if aligned && x1 <= tex.width() && y < tex.height() {
            let row = &tex.pixels[y * tex.width() + x0..y * tex.width() + x1];
            for (out, &p) in span.iter_mut().zip(row) {
                *out = if p.a() == 255 {
                    packed(p)
                } else {
                    blend(*out, p.to_array().map(u32::from))
                };
            }
            continue;
        }
        if vertical {
            let t = ((fy - a.pos.y) / (c.pos.y - a.pos.y)).clamp(0., 1.);
            let rgba = [0, 1, 2, 3]
                .map(|i| (a.color[i] as f32 * (1. - t) + c.color[i] as f32 * t + 0.5) as u32);
            if rgba[3] == 255 {
                span.fill((rgba[0] << 16) | (rgba[1] << 8) | rgba[2]);
            } else {
                for dest in span {
                    *dest = blend(*dest, rgba);
                }
            }
            continue;
        }
        if field {
            let d = pos2(x0 as f32 + 0.5, fy) - a.pos;
            let u = cross(d, ac) / det;
            let v = cross(ab, d) / det;
            let value = [0, 1, 2].map(|i| {
                a.color[i] as f32 * (1. - u - v)
                    + b.color[i] as f32 * u
                    + c.color[i] as f32 * v
                    + 0.5
            });
            // Independent pixels allow the compiler to vectorize the field.
            for (i, dest) in span.iter_mut().enumerate() {
                let rgb = [0, 1, 2].map(|k| (value[k] + i as f32 * slope[k]) as u8);
                *dest = u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]);
            }
            continue;
        }
        if flat {
            for dest in span.iter_mut() {
                *dest = blend(*dest, flat_color);
            }
            continue;
        }
        if straight && span.len() > 6 {
            let f = (fy - a.pos.y) / ac.y;
            let ty = ((a.uv.y + (c.uv.y - a.uv.y) * f) * tex.height() as f32) as usize;
            let begin = ty.min(tex.height() - 1) * tex.width();
            let row = &tex.pixels[begin..begin + tex.width()];
            let u = a.uv.x + (c.uv.x - a.uv.x) * f + (x0 as f32 + 0.5 - s) * du;
            let tx = u * tex.width() as f32;
            let step = du * tex.width() as f32;
            for (x, dest) in span.iter_mut().enumerate() {
                let sample = row[((tx + step * x as f32) as usize).min(row.len() - 1)];
                *dest = if sample.a() == 255 {
                    packed(sample)
                } else {
                    blend(*dest, sample.to_array().map(u32::from))
                };
            }
            continue;
        }
        for (x, dest) in span.iter_mut().enumerate() {
            let delta = pos2((x0 + x) as f32 + 0.5, fy) - a.pos;
            let u = cross(delta, ac) / det;
            let v = cross(ab, delta) / det;
            let uv = a.uv + (b.uv - a.uv) * u + (c.uv - a.uv) * v;
            if rotated_text {
                let x = (uv.x * tex.width() as f32 - 0.5).clamp(0., (tex.width() - 1) as f32);
                let y = (uv.y * tex.height() as f32 - 0.5).clamp(0., (tex.height() - 1) as f32);
                let left = x as usize;
                let right = (left + 1).min(tex.width() - 1);
                let top = y as usize;
                let bottom = (top + 1).min(tex.height() - 1);
                let lerp = |v: f32, w: f32, f: f32| v + (w - v) * f;
                let row = |j: usize| {
                    let pix = |i: usize| tex.pixels[j * tex.width() + i].a() as f32;
                    lerp(pix(left), pix(right), x - left as f32)
                };
                let opacity = lerp(row(top), row(bottom), y - top as f32) / 255.;
                *dest = blend(
                    *dest,
                    a.color
                        .to_array()
                        .map(|c| (c as f32 * opacity + 0.5) as u32),
                );
                continue;
            }
            let tx = ((uv.x * tex.width() as f32) as usize).min(tex.width() - 1);
            let ty = ((uv.y * tex.height() as f32) as usize).min(tex.height() - 1);
            let sample = tex.pixels[ty * tex.width() + tx];
            if white && sample.a() == 255 {
                *dest = packed(sample);
                continue;
            }
            let rgba = [0, 1, 2, 3].map(|i| {
                let tint = a.color[i] as f32 * (1. - u - v)
                    + b.color[i] as f32 * u
                    + c.color[i] as f32 * v;
                (tint * sample[i] as f32 / 255. + 0.5) as u32
            });
            *dest = blend(*dest, rgba);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aligned_image_honors_clip_and_alpha() {
        let mut tex = ColorImage::new([6, 4], Color32::from_rgb(41, 153, 130));
        tex.pixels[8] = Color32::TRANSPARENT;
        tex.pixels[9] = Color32::from_rgba_premultiplied(64, 16, 0, 128);
        let mut target = vec![0x202020; 8 * 4];
        let p = |x: f32, y: f32| Vertex {
            pos: pos2(x * 6., y * 4.),
            uv: pos2(x, y),
            color: Color32::WHITE,
        };
        let clip = Rect::from_min_max(pos2(1., 1.), pos2(5., 3.));
        for vertices in [
            [p(0., 0.), p(1., 0.), p(1., 1.)],
            [p(0., 0.), p(0., 1.), p(1., 1.)],
        ] {
            triangle(&mut target, 8, &tex, clip, vertices, false);
        }
        for y in 0..4 {
            for x in 0..8 {
                let expected = if (1..=2).contains(&y) && (1..=4).contains(&x) {
                    blend(0x202020, tex.pixels[y * 6 + x].to_array().map(u32::from))
                } else {
                    0x202020
                };
                assert_eq!(target[y * 8 + x], expected, "({x}, {y})");
            }
        }
    }

    #[test]
    fn scaled_clip_and_vertical_shade() {
        let mut tex = ColorImage::new([2, 1], Color32::RED);
        tex.pixels[1] = Color32::TRANSPARENT;
        let mut target = vec![0xffffff; 64 * 4];
        let clip = Rect::from_min_max(pos2(2., 0.), pos2(62., 4.));
        let mut render = |shade: bool| {
            let p = |x: f32, y: f32| Vertex {
                pos: pos2(x * 64., y * 4.),
                uv: if shade { Pos2::ZERO } else { pos2(x, y) },
                color: if shade {
                    Color32::from_black_alpha((y * 200.) as u8)
                } else {
                    Color32::WHITE
                },
            };
            for vs in [
                [p(0., 0.), p(1., 0.), p(1., 1.)],
                [p(1., 1.), p(0., 1.), p(0., 0.)],
            ] {
                triangle(&mut target, 64, &tex, clip, vs, false);
            }
        };
        render(false);
        render(true);
        for (y, row) in target.as_chunks::<64>().0.iter().enumerate() {
            let opacity = 25 + y as u32 * 50;
            for (x, &v) in row.iter().enumerate() {
                let base = if (2..32).contains(&x) {
                    0xff0000
                } else {
                    0xffffff
                };
                assert_eq!(
                    v,
                    if (2..62).contains(&x) {
                        blend(base, [0, 0, 0, opacity])
                    } else {
                        base
                    }
                );
            }
        }
    }
}
