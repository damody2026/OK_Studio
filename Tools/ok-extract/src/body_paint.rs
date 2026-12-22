//! Body paint inputs shared by the Maker presets and the body texture bake.
use crate::{
    card::CardInfo,
    list::{ChaListCatalog, ListEntry},
    unity::{MeshMaterial, ParsedBundle, TextureSampling},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

fn number(entry: &ListEntry, column: &str) -> Option<f32> {
    entry
        .info(column)
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
}

/// How far a position preset lets each of the four sliders go.
pub(crate) type Bounds = [[f32; 2]; 4];
pub(crate) fn limits(entry: &ListEntry) -> Option<Bounds> {
    let span = |middle, size| {
        let center = number(entry, middle)?;
        let delta = number(entry, size)?;
        Some([center - delta, center + delta])
    };
    Some([
        span("CenterX", "MoveX")?,
        span("CenterY", "MoveY")?,
        [-1., 1.],
        span("CenterScale", "AddScale")?,
    ])
}

/// ChaControl.GetLayoutInfo maps the catalog positions onto the four Maker sliders.
pub(crate) fn default_rates(entry: &ListEntry) -> Option<[f32; 4]> {
    let bounds = limits(entry)?;
    let values = [
        number(entry, "PosX")?,
        number(entry, "PosY")?,
        number(entry, "Rot")?,
        number(entry, "Scale")?,
    ];
    Some(std::array::from_fn(|i| {
        let [lo, hi] = bounds[i];
        if lo == hi {
            0.
        } else {
            ((values[i] - lo) / (hi - lo)).clamp(0., 1.)
        }
    }))
}

pub(crate) struct PaintTexture {
    image: image::RgbaImage,
    sampling: TextureSampling,
    st: [f32; 4],
    /// Each byte's channel value: [alpha, colour].
    lut: [[f32; 256]; 2],
    /// Clamped, with a border of no opacity: nothing of it outside its own square.
    clear_outside: bool,
}

/// The texels one sample reads and their weights; `nearest` reads the first alone.
struct Taps {
    texels: [[u8; 4]; 4],
    at: [f32; 2],
    nearest: bool,
}

impl PaintTexture {
    fn new(image: image::RgbaImage, sampling: TextureSampling, st: [f32; 4]) -> Self {
        let raw: [f32; 256] = std::array::from_fn(|i| i as f32 / 255.);
        let colour = if sampling.srgb { raw.map(crate::srgb_channel_to_linear) } else { raw };
        let (w, h) = image.dimensions();
        let clear = |x: u32, y: u32| image.get_pixel(x, y).0[3] == 0;
        let clear_outside = sampling.wrap_u == 1 && sampling.wrap_v == 1 && w > 0 && h > 0
            && (0..w).all(|x| clear(x, 0) && clear(x, h - 1)) && (0..h).all(|y| clear(0, y) && clear(w - 1, y));
        PaintTexture { image, sampling, st, lut: [raw, colour], clear_outside }
    }
    pub(crate) fn bytes(&self) -> usize { self.image.as_raw().len() }
    /// `face_create::Texture::sample` in two steps (the arithmetic and its order are `sample_clothes_mask`'s): a texel the
    /// paint leaves alone is known from its alpha, and most of a body is that.
    fn taps(&self, uv: [f32; 2]) -> Taps {
        let u = uv[0] * self.st[0] + self.st[2];
        let v = 1. - (uv[1] * self.st[1] + self.st[3]);
        let (w, h) = self.image.dimensions();
        let address = |i: i32, n: u32, mode: i32| -> u32 {
            let n = n as i32;
            match mode {
                0 => i.rem_euclid(n) as u32,
                2 => { let p = i.rem_euclid(2 * n); (if p < n { p } else { 2 * n - 1 - p }) as u32 }
                3 => { let p = if i < 0 { -1 - i } else { i }; p.min(n - 1) as u32 }
                _ => i.clamp(0, n - 1) as u32,
            }
        };
        let raw = self.image.as_raw();
        let pixel = |x: u32, y: u32| -> [u8; 4] { let at = (y as usize * w as usize + x as usize) * 4; raw[at..at + 4].try_into().unwrap() };
        let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
        let (wrap_u, wrap_v) = (self.sampling.wrap_u, self.sampling.wrap_v);
        if self.sampling.filter == 0 {
            let p = pixel(address((x + 0.5).floor() as i32, w, wrap_u), address((y + 0.5).floor() as i32, h, wrap_v));
            return Taps { texels: [p; 4], at: [0.; 2], nearest: true };
        }
        let (x0, y0) = (x.floor() as i32, y.floor() as i32);
        let (left, right) = (address(x0, w, wrap_u), address(x0.saturating_add(1), w, wrap_u));
        let (up, down) = (address(y0, h, wrap_v), address(y0.saturating_add(1), h, wrap_v));
        Taps { texels: [pixel(left, up), pixel(right, up), pixel(left, down), pixel(right, down)],
            at: [x - x0 as f32, y - y0 as f32], nearest: false }
    }
    /// Far enough outside the square that every texel a sample reads is of its border.
    fn misses(&self, uv: [f32; 2]) -> bool {
        self.clear_outside && [0, 1].iter().any(|&i| { let at = uv[i] * self.st[i] + self.st[i + 2]; at < -0.01 || at > 1.01 })
    }
    fn channel(&self, taps: &Taps, c: usize) -> f32 {
        let lut = &self.lut[usize::from(c < 3)];
        let [a, b, d, e] = taps.texels.map(|p| lut[p[c] as usize]);
        if taps.nearest { return a; }
        crate::lerp_f(crate::lerp_f(a, b, taps.at[0]), crate::lerp_f(d, e, taps.at[0]), taps.at[1])
    }
}

#[derive(Clone)]
struct Layer {
    texture: Arc<PaintTexture>,
    bounds: [[f32; 2]; 4],
    place: Place,
}

/// Where a layer lies and its colour, as the texels use them.
#[derive(Clone, Copy)]
struct Place {
    offset: [f32; 2],
    scale: f32,
    turn: (f32, f32),
    color: [f32; 4],
}

impl Place {
    fn new(bounds: &[[f32; 2]; 4], layout: [f32; 4], mut color: [f32; 4]) -> Self {
        let value: [f32; 4] = std::array::from_fn(|j| {
            let [lo, hi] = bounds[j];
            // CreateBodyTexture reverses the X, Y and rotation ranges when filling _paint1/_paint2.
            let [from, to] = if j == 3 { [lo, hi] } else { [hi, lo] };
            from + (to - from) * layout[j]
        });
        for v in &mut color[..3] { *v = crate::srgb_channel_to_linear(*v); }
        Place { offset: [value[0], value[1]], scale: 4. * (1. - value[3]), turn: (value[2] * std::f32::consts::TAU).sin_cos(), color }
    }
    /// `face_create::layout_uv` with what does not change from texel to texel worked out once.
    fn uv(&self, uv: [f32; 2]) -> [f32; 2] {
        let x = (uv[0] + self.offset[0]) * self.scale - self.scale * 0.5;
        let y = (uv[1] + self.offset[1]) * self.scale - self.scale * 0.5;
        let (sin, cos) = self.turn;
        [x * cos + y * sin + 0.5, -x * sin + y * cos + 0.5]
    }
}

#[derive(Clone)]
pub(crate) struct BodyPaint {
    layers: [Option<Layer>; 2],
    mask: Option<Arc<PaintTexture>>,
}

impl BodyPaint {
    /// `base` painted over: worked out by the caller only where a paint is (None: nowhere here).
    pub(crate) fn colors_at(&self, uv: [f32; 2], start: impl Fn() -> [f32; 4]) -> Option<[f32; 4]> {
        let (mut mask, mut painted) = (None, None);
        for layer in self.layers.iter().flatten() {
            let at = layer.place.uv(uv);
            if layer.texture.misses(at) { continue; }
            let taps = layer.texture.taps(at);
            let alpha = layer.texture.channel(&taps, 3) * layer.place.color[3];
            if alpha == 0. { continue; }
            let mask = *mask.get_or_insert_with(|| self.mask.as_ref().map_or(1., |mask| mask.channel(&mask.taps(uv), 0)));
            let weight = alpha * mask;
            let base = painted.get_or_insert_with(&start);
            for c in 0..3 {
                base[c] += weight * (layer.texture.channel(&taps, c) * layer.place.color[c] - base[c]);
            }
        }
        painted
    }
    /// The textures and how far they go, and what covers the skin that takes no paint.
    pub(crate) fn inputs(&self) -> ([Option<(Arc<PaintTexture>, Bounds)>; 2], Option<Arc<PaintTexture>>) {
        (std::array::from_fn(|i| self.layers[i].as_ref().map(|l| (l.texture.clone(), l.bounds))), self.mask.clone())
    }
    pub(crate) fn of(layers: [Option<(Arc<PaintTexture>, Bounds)>; 2], mask: Option<Arc<PaintTexture>>) -> Self {
        BodyPaint { layers: layers.map(|l| l.map(|(texture, bounds)| Layer { texture, bounds, place: Place::new(&bounds, [0.; 4], [0.; 4]) })), mask }
    }
    /// The same paints elsewhere, or in another colour (a card's layout rates and sRGB colours).
    pub(crate) fn placed(&self, layouts: &[[f32; 4]; 2], colors: &[[f32; 4]; 2]) -> Self {
        let mut out = self.clone();
        for (i, layer) in out.layers.iter_mut().enumerate() {
            if let Some(layer) = layer { layer.place = Place::new(&layer.bounds, layouts[i], colors[i]); }
        }
        out
    }
}
fn texture_transform(mat: &MeshMaterial, slot: &str) -> [f32; 4] {
    std::array::from_fn(|i| {
        mat.float(&format!("{slot}_ST_{}", ["x", "y", "z", "w"][i]))
            .unwrap_or(if i < 2 { 1. } else { 0. })
    })
}

pub(crate) fn resolve(
    game: &Path,
    vanilla: &ChaListCatalog,
    mods: &ChaListCatalog,
    card: &CardInfo,
    guids: &HashMap<String, PathBuf>,
    bundle: Option<&ParsedBundle>,
) -> Option<BodyPaint> {
    let enabled = |i: usize| card.body_paint_ids[i] > 0 && card.body_paint_colors[i][3] > 0.;
    if !(enabled(0) || enabled(1)) || (card.sex == 0 && card.ex_type == 1) {
        return None;
    }
    let bundle = bundle?;
    let material = bundle.material_named("cf_m_body_create")?;
    let layers = std::array::from_fn(|i| {
        if !enabled(i) {
            return None;
        }
        let lookup = |category, id, property| {
            crate::face_detail_entry_for_property(
                vanilla,
                mods,
                card,
                guids,
                category,
                id,
                Some(property),
            )
        };
        let paint = lookup(
            421,
            card.body_paint_ids[i],
            ["ChaFileBody.PaintID1", "ChaFileBody.PaintID2"][i],
        )?;
        let layout = lookup(
            3,
            card.body_paint_layout_ids[i],
            ["ChaFileBody.PaintLayoutID1", "ChaFileBody.PaintLayoutID2"][i],
        )?;
        let bounds = limits(&layout)?;
        Some(Layer {
            texture: Arc::new(texture(game, &paint, &material, i, true)?),
            bounds,
            place: Place::new(&bounds, card.body_paint_layouts[i], card.body_paint_colors[i]),
        })
    });
    if layers.iter().all(Option::is_none) {
        return None;
    }
    Some(BodyPaint { layers, mask: mask(bundle, &material) })
}

/// The picture of paint row `paint` as layer `i` draws it. `material`: `cf_m_body_create`; `overrides`: see
/// `clothes_texture::named_texture_sampling`.
pub(crate) fn texture(game: &Path, paint: &ListEntry, material: &MeshMaterial, i: usize, overrides: bool) -> Option<PaintTexture> {
    let ab = paint.info("MainAB");
    let name = paint.info("PaintTex");
    if ab.is_empty() || name.is_empty() || name == "0" {
        return None;
    }
    let name = if crate::character_hi_poly() {
        name
    } else {
        format!("{name}_low")
    };
    let png = crate::png_in_runtime_row_order(game, paint, &ab, &[&name])?;
    let sampling = if overrides { crate::named_texture_sampling(game, paint, &ab, &[&name]) }
        else { crate::clothes_texture::own_texture_sampling(game, paint, &ab, &[&name]) }?;
    let st = if material.shader == "Shader Forge/create_body" {
        texture_transform(material, ["_Texture3", "_Texture6"][i])
    } else {
        [1., 1., 0., 0.]
    };
    let image = crate::teximg::load_from_memory(&png).ok()?.into_rgba8();
    Some(PaintTexture::new(image, sampling, st))
}
/// Where the create pass takes no paint.
pub(crate) fn mask(bundle: &ParsedBundle, material: &MeshMaterial) -> Option<Arc<PaintTexture>> {
    let name = material.slot("_paintmask")?;
    let png = crate::flip_runtime_blit_v(bundle.texture_png_named(name)?);
    Some(Arc::new(PaintTexture::new(crate::teximg::load_from_memory(&png).ok()?.into_rgba8(),
        bundle.texture_sampling_named(name)?, texture_transform(material, "_paintmask"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(w: u32, h: u32, mut s: u32) -> image::RgbaImage {
        image::RgbaImage::from_fn(w, h, |_, _| image::Rgba(std::array::from_fn(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 24) as u8 })))
    }

    /// Every texel is painted as `face_create`'s sampler and layout paint it (the way it was done before a slider had to
    /// follow), whatever the texture's wrap, filter, colour space and scale, with a clear border and without.
    /// Reverse: call a texel missed at 0.99 of the square, or clamp the wrapped side.
    #[test]
    fn a_paint_lands_where_it_landed() {
        let bounds = [[-0.4f32, 0.6], [-0.3, 0.5], [-1., 1.], [0.2, 0.9]];
        let (mut painted, mut bare) = (0, 0);
        for case in 0..48u32 {
            let sampling = TextureSampling { filter: (case % 5 != 0) as i32, wrap_u: (case % 4) as i32, wrap_v: ((case / 4) % 4) as i32, srgb: case % 2 == 0, mip_count: 1 };
            let sampling = if case % 3 == 0 { TextureSampling { wrap_u: 1, wrap_v: 1, ..sampling } } else { sampling };
            let mut image = noise(20 + case, 33, case + 1);
            let (w, h) = image.dimensions();
            if case % 2 == 0 { for (x, y, p) in image.enumerate_pixels_mut() { if x < 2 || y < 2 || x + 2 >= w || y + 2 >= h { p.0[3] = 0; } } }
            let st = if case % 7 == 0 { [1.3, 0.8, 0.1, -0.2] } else { [1., 1., 0., 0.] };
            let (mask, mask_st) = (noise(16, 16, 900 + case), [1., 1., 0., 0.]);
            let layouts: [[f32; 4]; 2] = std::array::from_fn(|l| std::array::from_fn(|j| ((case * 7 + l as u32 * 3 + j as u32 * 5) % 11) as f32 / 10.));
            let colors = [[0.9, 0.2, 0.4, 0.8], [0.1, 0.7, 0.5, if case % 6 == 1 { 0. } else { 0.6 }]];
            let layer = || Some(Layer { texture: Arc::new(PaintTexture::new(image.clone(), sampling, st)), bounds, place: Place::new(&bounds, [0.; 4], [0.; 4]) });
            let paint = BodyPaint { layers: [layer(), layer()], mask: (case % 2 == 1).then(|| Arc::new(PaintTexture::new(mask.clone(), sampling, mask_st))) }
                .placed(&layouts, &colors);
            for y in 0..40 { for x in 0..40 {
                let uv = [(x as f32 + 0.5) / 40., (y as f32 + 0.5) / 40.];
                let start = [0.3, 0.6, 0.2, 1.];
                let mut want: [f32; 4] = start;
                let covered = if paint.mask.is_some() { crate::face_create::Texture { image: &mask, sampling, st: mask_st }.sample(uv)[0] } else { 1. };
                for l in 0..2 {
                    let place = std::array::from_fn(|j| {
                        let [lo, hi]: [f32; 2] = bounds[j];
                        let [from, to] = if j == 3 { [lo, hi] } else { [hi, lo] };
                        from + (to - from) * layouts[l][j]
                    });
                    let mut colour: [f32; 4] = colors[l];
                    for c in &mut colour[..3] { *c = crate::srgb_channel_to_linear(*c); }
                    let sample = crate::face_create::Texture { image: &image, sampling, st }.sample(crate::face_create::layout_uv(uv, place));
                    let weight = sample[3] * colour[3] * covered;
                    for c in 0..3 { want[c] += weight * (sample[c] * colour[c] - want[c]); }
                }
                let got = paint.colors_at(uv, || start);
                if got.is_some() { painted += 1 } else { bare += 1 }
                assert_eq!(got.unwrap_or(start).map(f32::to_bits), want.map(f32::to_bits), "case {case} at {x},{y}");
            } }
        }
        assert!(painted > 1000 && bare > 1000, "{painted} painted, {bare} bare");
    }
}