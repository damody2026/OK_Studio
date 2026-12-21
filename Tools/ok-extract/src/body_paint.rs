//! Body paint inputs shared by the Maker presets and the body texture bake.
use crate::{
    card::CardInfo,
    face_create::Texture,
    list::{ChaListCatalog, ListEntry},
    unity::{MeshMaterial, ParsedBundle, TextureSampling},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

fn number(entry: &ListEntry, column: &str) -> Option<f32> {
    entry
        .info(column)
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
}

fn limits(entry: &ListEntry) -> Option<[[f32; 2]; 4]> {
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

struct PaintTexture {
    image: image::RgbaImage,
    sampling: TextureSampling,
    st: [f32; 4],
}

impl PaintTexture {
    fn sample(&self, uv: [f32; 2]) -> [f32; 4] {
        Texture {
            image: &self.image,
            sampling: self.sampling,
            st: self.st,
        }
        .sample(uv)
    }
}

struct Layer {
    texture: PaintTexture,
    transform: [f32; 4],
    color: [f32; 4],
}

pub(crate) struct BodyPaint {
    layers: [Option<Layer>; 2],
    mask: Option<PaintTexture>,
}

impl BodyPaint {
    pub(crate) fn colors_at(&self, uv: [f32; 2], base: &mut [f32; 4]) {
        let mask = self.mask.as_ref().map_or(1., |mask| mask.sample(uv)[0]);
        for layer in self.layers.iter().flatten() {
            let sample = layer
                .texture
                .sample(crate::face_create::layout_uv(uv, layer.transform));
            let weight = sample[3] * layer.color[3] * mask;
            for c in 0..3 {
                base[c] += weight * (sample[c] * layer.color[c] - base[c]);
            }
        }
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
    let kk = material.shader == "Shader Forge/create_body";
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
        let transform = std::array::from_fn(|j| {
            let [lo, hi] = bounds[j];
            // CreateBodyTexture reverses the X, Y and rotation ranges when filling _paint1/_paint2.
            let [from, to] = if j == 3 { [lo, hi] } else { [hi, lo] };
            from + (to - from) * card.body_paint_layouts[i][j]
        });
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
        let png = crate::png_in_runtime_row_order(game, &paint, &ab, &[&name])?;
        let sampling = crate::named_texture_sampling(game, &paint, &ab, &[&name])?;
        let st = if kk {
            texture_transform(&material, ["_Texture3", "_Texture6"][i])
        } else {
            [1., 1., 0., 0.]
        };
        let texture = PaintTexture {
            image: crate::teximg::load_from_memory(&png).ok()?.into_rgba8(),
            sampling,
            st,
        };
        let mut color = card.body_paint_colors[i];
        for value in &mut color[..3] {
            *value = crate::srgb_channel_to_linear(*value);
        }
        Some(Layer {
            texture,
            transform,
            color,
        })
    });
    if layers.iter().all(Option::is_none) {
        return None;
    }
    let mask = material.slot("_paintmask").and_then(|name| {
        let png = crate::flip_runtime_blit_v(bundle.texture_png_named(name)?);
        Some(PaintTexture {
            image: crate::teximg::load_from_memory(&png).ok()?.into_rgba8(),
            sampling: bundle.texture_sampling_named(name)?,
            st: texture_transform(&material, "_paintmask"),
        })
    });
    Some(BodyPaint { layers, mask })
}
