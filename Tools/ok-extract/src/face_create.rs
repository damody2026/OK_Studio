//! CPU replay of Koikano/create_skinface 0001 DXBC. Images in this API use
//! readback rows (top row = Unity v=1), independently of asset decoder rows.
use crate::unity::TextureSampling;
use image::RgbaImage;

pub(crate) struct Texture<'a> {
    pub image: &'a RgbaImage,
    pub sampling: TextureSampling,
    pub st: [f32; 4],
}

impl Texture<'_> {
    pub(crate) fn sample(&self, uv: [f32; 2]) -> [f32; 4] {
        let u = uv[0] * self.st[0] + self.st[2];
        let v = uv[1] * self.st[1] + self.st[3];
        super::sample_clothes_mask(self.image, u, 1. - v, self.sampling)
    }
}

pub(crate) struct Inputs<'a> {
    pub main: Texture<'a>,
    pub mask: Option<Texture<'a>>,
    pub cheek: Option<Texture<'a>>,
    pub lipline: Option<Texture<'a>>,
    pub paint: [Option<Texture<'a>>; 2],
    pub paint_mask: Option<Texture<'a>>,
    pub mole: Option<Texture<'a>>,
    // Unity Color properties are converted to linear RGB, independently of
    // each texture's imported sRGB bit. Alpha is never gamma-converted.
    pub colors: [[f32; 4]; 7],
    pub cheek_uv: [f32; 4],
    pub lipline_uv: [f32; 4],
    pub paint_uv: [[f32; 4]; 2],
    pub mole_uv: [f32; 4],
}

fn scale_uv(uv: [f32; 2], value: [f32; 4]) -> [f32; 2] {
    std::array::from_fn(|i| (uv[i] + value[i]) * (1. - value[i + 2])
                        + value[i + 2] - 0.5)
}

pub(crate) fn layout_uv(uv: [f32; 2], value: [f32; 4]) -> [f32; 2] {
    let scale = 4. * (1. - value[3]);
    let x = (uv[0] + value[0]) * scale - scale * 0.5;
    let y = (uv[1] + value[1]) * scale - scale * 0.5;
    let (sin, cos) = (value[2] * std::f32::consts::TAU).sin_cos();
    [x * cos + y * sin + 0.5, -x * sin + y * cos + 0.5]
}

fn blend(base: &mut [f32; 4], texture: &Option<Texture<'_>>, uv: [f32; 2],
         color: [f32; 4], mask: f32) {
    let Some(texture) = texture else { return };
    let sample = texture.sample(uv);
    let alpha = sample[3] * color[3] * mask;
    for c in 0..4 {
        base[c] += alpha * (sample[c] * color[c] - base[c]);
    }
}

pub(crate) fn bake(inputs: &Inputs<'_>, width: u32, height: u32) -> RgbaImage {
    let colors: [[f32; 4]; 7] = inputs.colors.map(|color| std::array::from_fn(|c|
        if c < 3 { super::srgb_channel_to_linear(color[c]) } else { color[c] }));
    RgbaImage::from_fn(width, height, |x, y| {
        let uv = [(x as f32 + 0.5) / width as f32, 1. - (y as f32 + 0.5) / height as f32];
        let mask = inputs.mask.as_ref().map(|t| t.sample(uv)).unwrap_or([1.; 4]);
        let source = inputs.main.sample(uv);
        let mut value = std::array::from_fn(|c|
            source[c] * ((1. + mask[0] * (colors[0][c] - 1.))
                       * (1. + mask[1] * (colors[1][c] - 1.))).max(mask[2]));
        blend(&mut value, &inputs.cheek, scale_uv(uv, inputs.cheek_uv), colors[3], 1.);
        blend(&mut value, &inputs.lipline, scale_uv(uv, inputs.lipline_uv), colors[4], 1.);
        let paint_mask = inputs.paint_mask.as_ref().map(|t| t.sample(uv)[0]).unwrap_or(1.);
        blend(&mut value, &inputs.paint[0], layout_uv(uv, inputs.paint_uv[0]), colors[2], paint_mask);
        blend(&mut value, &inputs.paint[1], layout_uv(uv, inputs.paint_uv[1]), colors[6], paint_mask);
        blend(&mut value, &inputs.mole, layout_uv(uv, inputs.mole_uv), colors[5], 1.);
        image::Rgba(std::array::from_fn(|c| super::to_unorm8(
            if c < 3 { super::linear_channel_to_srgb(value[c]) } else { value[c] })))
    })
}
#[cfg(test)]
mod no_mask_tests {
    use super::*;

    /// Why a head row with no create texture must NOT be baked by this shader. The skin tint lives in the colour
    /// mask: `source * ((1 + mask.r * (skin - 1)) * (1 + mask.g * (sub - 1))).max(mask.b)`. With no mask the sampler
    /// reads white, and `.max(mask.b)` with `mask.b = 1` clamps the whole factor back to 1, so the skin colour never
    /// reaches the face. Baking a white face that way left the head paler than the body, which carries the same
    /// skin colour through `create_skinbody` (2026-11-30, Docs/ERROR_LOG.md); `face_create_source::compose` now hands
    /// such a row to the legacy compositor instead.
    #[test]
    fn without_a_colour_mask_the_create_shader_cannot_tint_the_face() {
        let white = RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]));
        let skin = [0.95, 0.89, 0.85, 1.0];
        let inputs = Inputs {
            main: Texture { image: &white, sampling: TextureSampling::default(), st: [1., 1., 0., 0.] },
            mask: None, cheek: None, lipline: None, paint: [None, None], paint_mask: None, mole: None,
            colors: [skin, [1.; 4], [1.; 4], [1.; 4], [1.; 4], [1.; 4], [1.; 4]],
            cheek_uv: [1., 1., 0., 0.], lipline_uv: [1., 1., 0., 0.],
            paint_uv: [[1., 1., 0., 0.]; 2], mole_uv: [1., 1., 0., 0.],
        };
        let baked = bake(&inputs, 2, 2);
        assert_eq!(baked.get_pixel(0, 0).0, [255, 255, 255, 255],
            "no mask means no tint: the face stays the source white, not the card's skin colour");

        // With the mask the game actually ships (red where the skin is tinted, blue 0 so nothing clamps it), the
        // same shader does apply the skin colour -- that is the path a real head row takes.
        let mask_image = RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
        let inputs = Inputs {
            mask: Some(Texture { image: &mask_image, sampling: TextureSampling::default(), st: [1., 1., 0., 0.] }),
            ..inputs
        };
        let tinted = bake(&inputs, 2, 2).get_pixel(0, 0).0;
        assert_eq!(&tinted[..3], &[242, 227, 217], "the skin colour reaches the face through the mask");
    }
}
