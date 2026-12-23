//! Clothes textures of the open: patterns, the create bake (GPU and CPU colour mask), runtime normal maps, over masks and overlay composites.
use super::*;

/// Illusion clothes: MainTex * (Color1*mask.r + Color2*mask.g + Color3*mask.b).
/// A clothes colour channel's pattern (StudioEditor `KoikatsuClothesBake`).
pub(crate) struct ClothesPatternSrc {
    pub(crate) png: Option<image::RgbaImage>,
    pub(crate) gpu: Option<clothes_gpu::Texture>,
    pub(crate) color: [f32; 4],
    pub(crate) tiling: [f32; 2],
    pub(crate) offset: [f32; 2],
    pub(crate) rotate: f32,
    pub(crate) sampling: crate::unity::TextureSampling,
}

/// `overrides`: whether another mod's replacement of the game's own bundle is asked too. An open asks -- among the mods its
/// card names, which is none of them for most; a list the whole installation stands behind must not (`own_texture_sampling`:
/// the picture comes from the row's own source, and its sampling with it).
pub(crate) fn named_texture_sampling(game:&Path,entry:&ListEntry,ab:&str,names:&[&str])->Option<crate::unity::TextureSampling> {
    texture_sampling(game,entry,ab,names,true)
}
pub(crate) fn own_texture_sampling(game:&Path,entry:&ListEntry,ab:&str,names:&[&str])->Option<crate::unity::TextureSampling> {
    texture_sampling(game,entry,ab,names,false)
}
fn texture_sampling(game:&Path,entry:&ListEntry,ab:&str,names:&[&str],overrides:bool)->Option<crate::unity::TextureSampling> {
    let zip=entry.extra.get("__zip").map(Path::new);
    for name in names {
        if sideloader_png(entry.extra.get("__zip").map(String::as_str),game,ab,&[name]).is_some(){
            // Sideloader.LoadTextureFromPNG chooses wrap from the whole PNG path.
            let path=format!("{ab}/{name}");let wrap=if path.contains("clamp"){1}else{0};
            return Some(crate::unity::TextureSampling{wrap_u:wrap,wrap_v:wrap,..Default::default()});
        }
    }
    let read=|parsed:std::sync::Arc<crate::unity::ParsedBundle>| {
        for name in names {
            if !character_hi_poly() {
                if let Some(sampling)=parsed.texture_sampling_named(&format!("{name}_low")){return Some(sampling);}
            }
            if let Some(sampling)=parsed.texture_sampling_named(name){return Some(sampling);}
        }
        None
    };
    zip.and_then(|z|crate::unity::parse_bundle_zip_cached(z,ab)).and_then(read)
        .or_else(||overrides.then(||crate::mods::override_bundle_source(&game.join("mods"),ab)).flatten()
            .and_then(|p|crate::unity::parse_bundle_zip_cached(&p,ab)).and_then(read))
        .or_else(||crate::unity::parse_bundle_path_cached(&game.join("abdata").join(ab)).and_then(read))
}

pub(crate) fn named_texture_gpu(game:&Path,entry:&ListEntry,ab:&str,name:&str)->Option<clothes_gpu::Texture> {
    if sideloader_png(entry.extra.get("__zip").map(String::as_str),game,ab,&[name]).is_some(){return None;}
    // Parsed per (archive, entry), never from the sampled-bytes cache (`parse_bundle_ref`): `unity::content_key`
    // keys that cache by length plus a few sampled slices, so two archives shipping the same `abdata/...unity3d`
    // with a small difference between them share the key and the cache hands back the OTHER archive's bundle. Its
    // model id is a different one (the id is the bytes' length and CRC), so the texture was recorded on the wrong
    // model: the card then carried `ztoki_socks_00_00_t` of `[RSkoi]Moved Long Socks.zipmod` while its own strict
    // open asked for `[ztokki]Long Socks.zipmod`'s, and failed with "unanswered question(s)" -- the sampling
    // sibling above was already keyed per archive, which is why only the GPU texture went to the wrong copy
    // (2026-11-27, Docs/MOD_CATALOG_SUPPORT_20261126.md §4).
    let read=|parsed:std::sync::Arc<crate::unity::ParsedBundle>| {
        if !character_hi_poly() {if let Some(tex)=parsed.texture_gpu_named(&format!("{name}_low")){return Some(tex);}}
        parsed.texture_gpu_named(name)
    };
    let got = entry.extra.get("__zip").map(|z|Path::new(z).to_path_buf())
        .and_then(|z|crate::unity::parse_bundle_zip_cached(&z,ab))
        .and_then(&read)
        .or_else(||crate::mods::override_bundle_source(&game.join("mods"),ab)
            .and_then(|z|crate::unity::parse_bundle_zip_cached(&z,ab))
            .and_then(&read))
        .or_else(||crate::unity::parse_bundle_path_cached(&game.join("abdata").join(ab)).and_then(&read));
    // `OK_TEXSRC=1`: the GPU half of the pair that `catalog_textures::png_from_bundle` prints. The two branches of
    // the clothes bake resolve a key through different code, and the bake's output size is this texture's mip 0
    // on the GPU side but the decoded PNG's size on the CPU side -- so when they disagree the replay is not a
    // replay of the same image. Printing both halves under one env var is what makes that comparable instead of
    // inferred. `None` prints too: an unresolved GPU texture is why the CPU branch runs at all, and it must not
    // look the same as the instrument not running.
    if std::env::var_os("OK_TEXSRC").is_some() {
        match &got {
            Some(t)=>eprintln!("ok-extract: TEXSRC-GPU want={name} ab={ab} -> size={}x{} format={} mips={}",t.width,t.height,t.format,t.mips),
            None=>eprintln!("ok-extract: TEXSRC-GPU want={name} ab={ab} -> NONE"),
        }
    }
    got
}

pub(crate) fn clothes_gpu_bake(game:&Path,entry:&ListEntry,main_key:&str,mask_key:&str,colors:[[f32;4];4],patterns:&[ClothesPatternSrc])->Result<Vec<u8>,String> {
    clothes_gpu_bake_rows(game,entry,main_key,mask_key,colors,patterns,true)
}

/// `source_order=false`: the bake's rows as the GPU wrote them, which is where `flip_runtime_blit_v` would have
/// taken them anyway (`clothes_gpu::bake_rows`). The caller must then not flip it again.
pub(crate) fn clothes_gpu_bake_rows(game:&Path,entry:&ListEntry,main_key:&str,mask_key:&str,colors:[[f32;4];4],patterns:&[ClothesPatternSrc],source_order:bool)->Result<Vec<u8>,String> {
    let quality=clothes_gpu::quality(game).ok_or("installed quality profile unresolved")?;
    clothes_gpu_bake_with_quality_rows(game,entry,main_key,mask_key,colors,patterns,quality,source_order)
}

pub(crate) fn clothes_gpu_bake_with_quality(game:&Path,entry:&ListEntry,main_key:&str,mask_key:&str,colors:[[f32;4];4],patterns:&[ClothesPatternSrc],quality:u32)->Result<Vec<u8>,String> {
    clothes_gpu_bake_with_quality_rows(game,entry,main_key,mask_key,colors,patterns,quality,true)
}

pub(crate) fn clothes_gpu_bake_with_quality_rows(game:&Path,entry:&ListEntry,main_key:&str,mask_key:&str,colors:[[f32;4];4],patterns:&[ClothesPatternSrc],quality:u32,source_order:bool)->Result<Vec<u8>,String> {
    let texture=|key:&str|named_texture_gpu(game,entry,&clothes_tex_ab(entry,clothes_ab_key_for(key)),&entry.info(key)).ok_or_else(||format!("authored GPU texture unresolved: {key}"));
    let t0=Instant::now();let main=texture(main_key)?;let mask=texture(mask_key)?;profile_tick("gpu bake: textures",t0);let t0=Instant::now();
    let pat=|i:usize|match patterns.get(i) {Some(p) if p.png.is_some()=>p.gpu.clone().ok_or_else(||format!("authored GPU pattern unresolved: {i}")),_=>Ok(clothes_gpu::Texture::white())};
    let textures=[pat(0)?,mask,pat(1)?,pat(2)?,main];
    let ab="chara/mm_base.unity3d";
    let read=|bytes:crate::unity::SourceBytes|crate::unity::parse_bundle_ref(&bytes).shader_pixel_dxbc_named("Koikano/create_topN");
    let shader=crate::mods::override_bundle_with_source(&game.join("mods"),ab).and_then(|(_,b)|read(b.into()))
        .or_else(||crate::gamefs::read_source(game.join("abdata").join(ab)).ok().and_then(read))
        // **A Koikatsu 1 card on a Sunshine machine can bake with the Sunshine shader** (2026-12-22, opt-in, see below). Its garments resolve
        // against the KK1 library (`base_kk1`), which holds KK1's `Shader Forge/create_topN` and no Koikano one, so
        // every garment took the CPU branch -- and that branch is a replay *of this same Koikano shader*
        // (`apply_clothes_color_mask_sampled`, same constants, same rotation), only 10-30x slower: 秋无际's clothes
        // were 2.0 s of a 9.6 s open. Taking the shader from the Sunshine installation beside it gives the CPU branch's
        // picture on the GPU (pixel-compared, `OK_CLOTHES_BAKE_DUMP`); it does not make KK's own ABI the reference.
        .or_else(||kks_installation_create_shader(ab))
        // Naming the reason, because "unresolved" otherwise reads as "the file is missing". On a Koikatsu 1
        // installation the create shader exists but is **another ABI**: `Shader Forge/create_topN`, 240-byte
        // constant buffer (KKS: 256), two fragment subprograms behind a keyword, `_ColorMask_ST` at 96 (112),
        // no `_PatternRotator*`/`_PatternOffset*` (six `_PatternScale{1,2,3}{u,v}` scalars instead) and the five
        // textures in a different slot and sampler order (`_MainTex` at index 0, not 4). Read off the installed
        // game 2026-12-03 with `unity::dump_create_shader_layout`. `clothes_create_shader_layout` rejects it, so
        // KK garments composite on the CPU instead of being baked with the wrong constants; supporting it means
        // a second packer, and that needs picture evidence (Docs/KK_CARD_COMPAT_PLAN_20261203.md, B 線).
        .ok_or_else(||if crate::is_kk_installation(game) {
            "native clothes create PS: Koikatsu 1's Shader Forge/create_topN is a different constant layout, not the verified Koikano/create_topN ABI".to_string()
        } else {
            "native clothes create PS unresolved".to_string()
        })?;profile_tick("gpu bake: shader",t0);let t0=Instant::now();
    let mut cb=[[0.0;4];16];cb[2]=[1.0,1.0,0.0,0.0];cb[7]=cb[2];
    for (i,start) in [3,8,12].into_iter().enumerate() {
        let p=patterns.get(i);let tiling=p.map(|p|p.tiling).unwrap_or([0.0;2]);let offset=p.map(|p|p.offset).unwrap_or([0.5;2]);
        cb[start]=[tiling[0],tiling[1],offset[0],offset[1]];cb[start+1][0]=p.map(|p|p.rotate).unwrap_or(0.5);
        cb[start+2]=p.map(|p|p.color).unwrap_or([1.0;4]);cb[start+3]=colors[i];
        for k in 0..3 {cb[start+2][k]=srgb_channel_to_linear(cb[start+2][k]);cb[start+3][k]=srgb_channel_to_linear(cb[start+3][k]);}
    }
    if !crate::okstrict::assembling() { return crate::unity::solid_png([1.0;4],1,1).ok_or_else(||"solid png".into()); }
    let r=clothes_gpu::bake_rows(&shader,&textures,&cb,quality,source_order);profile_tick("gpu bake: bake",t0);r
}

/// The Koikano create shader of the Sunshine installation this process falls back to, when there is one (not a
/// Koikatsu 1 one): its `mods/` override first, then its `abdata`, like the lookup in the open's own game root. Read
/// and parsed once per process and installation (a shared resource, the same for every card).
/// **Off unless `OK_KK_CLOTHES_KKS_SHADER=1`** (2026-12-22): against the CPU branch it differs by up to 7/255 (mean <= 0.11)
/// on 4 of 秋无际's 7 garments -- the same size as GPU vs CPU on a Sunshine card (Blackbird: up to 7/255), i.e. the CPU
/// replay's own error -- but the bar set for it was 1/255 against the CPU picture, and it saves only ~0.1 s.
fn kks_installation_create_shader(ab:&str)->Option<Vec<u8>> {
    if std::env::var("OK_KK_CLOTHES_KKS_SHADER").as_deref()!=Ok("1") {return None;}
    let inst=crate::gamefs::fallback_installation_root()?;
    if crate::is_kk_installation(&inst) {return None;}
    static MEMO:std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<(std::path::PathBuf,String),Option<Vec<u8>>>>>=std::sync::OnceLock::new();
    let key=(inst.clone(),ab.to_owned());
    if let Some(hit)=MEMO.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner()).get(&key) {return hit.clone();}
    let read=|bytes:crate::unity::SourceBytes|crate::unity::parse_bundle_ref(&bytes).shader_pixel_dxbc_named("Koikano/create_topN");
    let found=crate::mods::override_bundle_with_source(&inst.join("mods"),ab).and_then(|(_,b)|read(b.into()))
        .or_else(||crate::gamefs::read_source(inst.join("abdata").join(ab)).ok().and_then(read));
    MEMO.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner()).insert(key,found.clone());
    found
}

pub(crate) fn clothes_mask_sampling(game:&Path,entry:&ListEntry,key:&str)->crate::unity::TextureSampling {
    let ab=clothes_tex_ab(entry,clothes_ab_key_for(key));
    named_texture_sampling(game,entry,&ab,&[&entry.info(key)]).unwrap_or_default()
}

pub(crate) fn sample_clothes_mask(image:&image::RgbaImage,u:f32,v:f32,sampling:crate::unity::TextureSampling)->[f32;4] {
    let (w,h)=image.dimensions();
    let address=|i:i32,n:u32,mode:i32|->u32 {
        let n=n as i32;
        match mode {
            0=>i.rem_euclid(n) as u32,
            2=>{let p=i.rem_euclid(2*n);(if p<n{p}else{2*n-1-p}) as u32},
            3=>{let p=if i<0{-1-i}else{i};p.min(n-1) as u32},
            _=>i.clamp(0,n-1) as u32,
        }
    };
    let pixel=|x:i32,y:i32|image.get_pixel(address(x,w,sampling.wrap_u),address(y,h,sampling.wrap_v)).0;
    let x=u*w as f32-0.5;let y=v*h as f32-0.5;
    let channel=|p:[u8;4],i:usize|{let value=p[i] as f32/255.0;if sampling.srgb && i<3 {srgb_channel_to_linear(value)}else{value}};
    if sampling.filter==0 {let p=pixel((x+0.5).floor() as i32,(y+0.5).floor() as i32);return std::array::from_fn(|i|channel(p,i));}
    let x0=x.floor() as i32;let y0=y.floor() as i32;let fx=x-x0 as f32;let fy=y-y0 as f32;
    let a=pixel(x0,y0);let b=pixel(x0+1,y0);let c=pixel(x0,y0+1);let d=pixel(x0+1,y0+1);
    std::array::from_fn(|i|lerp_f(lerp_f(channel(a,i),channel(b,i),fx),lerp_f(channel(c,i),channel(d,i),fx),fy))
}

/// `sample_clothes_mask` at the pixel centres of a `w`×`h` target, set up once: each column's and row's texels and
/// weights, and each byte's channel value. The arithmetic and its order are those of sampling pixel by pixel, so the
/// bytes are the same (a card's accessory bakes spent most of a conversion's CPU in the per-pixel set-up).
pub(crate) struct GridSampler<'a> {
    image: &'a image::RgbaImage,
    cols: Vec<(u32, u32, f32)>,
    rows: Vec<(u32, u32, f32)>,
    nearest: bool,
    /// [alpha, colour] channel values per byte.
    lut: [[f32; 256]; 2],
}

impl<'a> GridSampler<'a> {
    /// Diagnostic (OK_TILE_DIAG): the share of target texels whose four mask texels are byte-identical. Their
    /// bilinear result is exactly that texel (`a + (b - a) * t` with `b - a == 0`), so a run of them could be worked
    /// out once instead of per texel.
    fn uniform_share(&self) -> f64 {
        let total = (self.cols.len() * self.rows.len()).max(1);
        let mut same = 0usize;
        for &(y0, y1, _) in &self.rows {
            for &(x0, x1, _) in &self.cols {
                let a = self.image.get_pixel(x0, y0);
                if a == self.image.get_pixel(x1, y0) && a == self.image.get_pixel(x0, y1) && a == self.image.get_pixel(x1, y1) {
                    same += 1;
                }
            }
        }
        same as f64 / total as f64
    }
    fn new(image: &'a image::RgbaImage, w: u32, h: u32, sampling: crate::unity::TextureSampling) -> Self {
        let (iw, ih) = image.dimensions();
        let address = |i: i32, n: u32, mode: i32| -> u32 {
            let n = n as i32;
            match mode {
                0 => i.rem_euclid(n) as u32,
                2 => { let p = i.rem_euclid(2 * n); (if p < n { p } else { 2 * n - 1 - p }) as u32 }
                3 => { let p = if i < 0 { -1 - i } else { i }; p.min(n - 1) as u32 }
                _ => i.clamp(0, n - 1) as u32,
            }
        };
        let nearest = sampling.filter == 0;
        let axis = |n: u32, size: u32, mode: i32| -> Vec<(u32, u32, f32)> {
            (0..n).map(|i| {
                let x = (i as f32 + 0.5) / n as f32 * size as f32 - 0.5;
                if nearest { let p = address((x + 0.5).floor() as i32, size, mode); (p, p, 0.0) }
                else { let x0 = x.floor() as i32; (address(x0, size, mode), address(x0 + 1, size, mode), x - x0 as f32) }
            }).collect()
        };
        let lut = [std::array::from_fn(|v| v as f32 / 255.0), std::array::from_fn(|v| {
            let value = v as f32 / 255.0;
            if sampling.srgb { srgb_channel_to_linear(value) } else { value }
        })];
        // OK_GRID_DIAG: the texture and mask sizes a bake samples between. An accessory bake is nearly all per-texel
        // work (OK_PROFILE's "mask bake:" spots: ~940 ms of maths against ~90 ms of decode and ~40 ms of encode for
        // one card), and these sizes are why — a card's heavy bakes sample a 64² or 512² mask over a 4096² texture,
        // ~67M texels. So the bilinear weights are not 0 and reading one texel instead of four is not available here.
        // That 4096 is the albedo's own size (the mod's or the original's Texture2D), not ours: nothing here resizes,
        // and the mask is read per output texel, never widened into a buffer of its own. So there is no upsampling
        // step to remove (asked 2026-11-17) — the per-texel work is the cost of producing a 4096² albedo, and the only
        // way to cut it is a smaller output, which trades picture for VRAM and is the user's call, not this code's.
        if std::env::var_os("OK_GRID_DIAG").is_some() { eprintln!("ok-extract: GRID tex={w}x{h} mask={iw}x{ih} filter={}", sampling.filter); }
        GridSampler { image, cols: axis(w, iw, sampling.wrap_u), rows: axis(h, ih, sampling.wrap_v), nearest, lut }
    }

    fn sample(&self, x: u32, y: u32) -> [f32; 4] {
        let (x0, x1, fx) = self.cols[x as usize];
        let (y0, y1, fy) = self.rows[y as usize];
        let channel = |p: [u8; 4], i: usize| self.lut[(i < 3) as usize][p[i] as usize];
        let a = self.image.get_pixel(x0, y0).0;
        if self.nearest { return std::array::from_fn(|i| channel(a, i)); }
        let b = self.image.get_pixel(x1, y0).0;
        let c = self.image.get_pixel(x0, y1).0;
        let d = self.image.get_pixel(x1, y1).0;
        std::array::from_fn(|i| lerp_f(lerp_f(channel(a, i), channel(b, i), fx), lerp_f(channel(c, i), channel(d, i), fx), fy))
    }
}

/// Colour-mask bakes without patterns already made in this process, by their inputs: the outfits of one card bake
/// the same accessories again. Dropped with the bundle caches (between the cards of a batch) or past 512 MiB.
pub(crate) static MASK_BAKES: std::sync::Mutex<(usize, Vec<([u8; 16], Option<std::sync::Arc<Vec<u8>>>)>)> = std::sync::Mutex::new((0, Vec::new()));

pub(crate) fn clear_mask_bakes() { *MASK_BAKES.lock().unwrap() = (0, Vec::new()); }

pub(crate) fn apply_clothes_color_mask(
    main: &[u8],
    mask: &[u8],
    colors: [[f32; 4]; 4],
    patterns: &[ClothesPatternSrc],
) -> Option<Vec<u8>> {
    // Direct accessory shader baking retains its separate colour convention.
    let sampling=crate::unity::TextureSampling{srgb:false,..Default::default()};
    if !patterns.is_empty() { return apply_clothes_color_mask_sampled(main,mask,colors,patterns,sampling,None); }
    let key = {
        use sha2::Digest;
        let mut h = sha2::Sha256::new();
        for part in [main, mask] { h.update((part.len() as u64).to_le_bytes()); h.update(part); }
        for c in colors.iter().flatten() { h.update(c.to_bits().to_le_bytes()); }
        h.update(std::env::var("OK_CLOTHES_MASK").unwrap_or_default().as_bytes());
        let mut id = [0u8; 16];
        id.copy_from_slice(&h.finalize()[..16]);
        id
    };
    if let Some((_, made)) = MASK_BAKES.lock().unwrap().1.iter().find(|(k, _)| *k == key) { return made.as_ref().map(|m| m.to_vec()); }
    let made = apply_clothes_color_mask_sampled(main,mask,colors,patterns,sampling,None);
    let mut bakes = MASK_BAKES.lock().unwrap();
    if bakes.0 > 512 << 20 { *bakes = (0, Vec::new()); }
    bakes.0 += made.as_ref().map_or(0, Vec::len);
    bakes.1.push((key, made.clone().map(std::sync::Arc::new)));
    made
}

fn mask_runs_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("OK_NO_MASK_RUNS").is_some())
}

/// The cascading RGB mask of the clothes bake: the per-channel colours and one sampled mask value to a tint.
/// Used by both the per-texel path and the table a uniform run is baked with, so they cannot drift apart.
fn tint_from(ch: &[[f32; 3]; 3], m: [f32; 4], mask_mode: &str) -> [f32; 3] {
    let wr = m[0].clamp(0.0, 1.0);
    let wg = m[1].clamp(0.0, 1.0);
    let wb = m[2].clamp(0.0, 1.0);
    let mut tint = [1.0f32; 3];
    if mask_mode == "norm" {
        let weight = wr + wg + wb;
        let inv = 1.0 / weight.max(0.0001);
        let t = weight.clamp(0.0, 1.0);
        for k in 0..3 {
            let mixed = (ch[0][k] * wr + ch[1][k] * wg + ch[2][k] * wb) * inv;
            tint[k] = 1.0 * (1.0 - t) + mixed * t;
        }
    } else if mask_mode == "add" {
        for k in 0..3 {
            tint[k] = (ch[0][k] * wr + ch[1][k] * wg + ch[2][k] * wb).clamp(0.0, 1.0);
        }
    } else {
        for k in 0..3 {
            let mut t = 1.0f32;
            t += (ch[0][k] - t) * wr;
            t += (ch[1][k] - t) * wg;
            t += (ch[2][k] - t) * wb;
            tint[k] = t;
        }
    }
    tint
}

/// One channel of one texel: the source byte tinted, in the albedo's colour space. There are 256 source bytes, so a
/// run with one tint can be tabulated from this and come out byte for byte the same.
fn out_byte(source: u8, tint: f32, main_srgb: Option<bool>) -> u8 {
    let mut source = source as f32 / 255.0;
    if main_srgb == Some(true) { source = srgb_channel_to_linear(source); }
    let value = source * tint;
    to_unorm8(if main_srgb.is_some() { linear_channel_to_srgb(value) } else { value })
}

pub(crate) fn apply_clothes_color_mask_sampled(
    main:&[u8],mask:&[u8],colors:[[f32;4];4],patterns:&[ClothesPatternSrc],sampling:crate::unity::TextureSampling,main_srgb:Option<bool>,
) -> Option<Vec<u8>> {let _spot=crate::profile::spot("apply_clothes_color_mask");
    // Koikano/create_topN PS DXBC 0001: three transformed pattern samples,
    // alpha-dependent pattern colour arithmetic, then cascading RGB masks.
    if !crate::okstrict::assembling() { return Some(main.to_vec()); }
    let mask_mode = std::env::var("OK_CLOTHES_MASK").unwrap_or_default();
    // OK_PROFILE: how a bake splits between the two PNG decodes, the per-texel work and the encode.
    let t_decode = crate::profile::spot("mask bake: decode");
    let src = crate::teximg::load_from_memory(main).ok()?.into_rgba8();
    let mask = crate::teximg::load_from_memory(mask).ok()?.into_rgba8();
    drop(t_decode);
    let (w, h) = src.dimensions();
    let (mw, mh) = mask.dimensions();
    if w == 0 || h == 0 || mw == 0 || mh == 0 {
        return None;
    }
    // Precompute each channel's base colour and pattern sampler.
    let mut base = [[1.0f32; 3]; 3];
    let mut has_pat = [false; 3];
    let mut pat_col = [[1.0f32; 3]; 3];
    let mut pat_scale = [[1.0f32; 2]; 3];
    for c in 0..3 {
        base[c] = [colors[c][0], colors[c][1], colors[c][2]];
        if main_srgb.is_some(){base[c]=base[c].map(srgb_channel_to_linear);}
        if let Some(p) = patterns.get(c) {
            pat_col[c] = [p.color[0], p.color[1], p.color[2]];
            if main_srgb.is_some(){pat_col[c]=pat_col[c].map(srgb_channel_to_linear);}
            let sx = 20.0 - 19.0 * p.tiling[0];
            let sy = 20.0 - 19.0 * p.tiling[1];
            pat_scale[c] = [sx, sy];
            has_pat[c] = p.png.is_some();
        }
    }
    let t_math = crate::profile::spot("mask bake: math");
    let mut out = src;
    let grid = GridSampler::new(&mask, w, h, sampling);
    if std::env::var_os("OK_TILE_DIAG").is_some() {
        eprintln!("ok-extract: TILE tex={w}x{h} mask={mw}x{mh} has_pat={has_pat:?} uniform={:.1}%", grid.uniform_share() * 100.0);
    }
    let rotations: Vec<(f32, f32)> = patterns.iter().map(|p| ((p.rotate - 0.5) * std::f32::consts::TAU).sin_cos()).collect();
    // Each pixel depends only on its own inputs: rows are baked in parallel (the same bytes as one by one; a heavy
    // accessory's bakes took seconds of an open on one thread).
    use rayon::prelude::*;
    let pixels: &mut [u8] = &mut out;
    // A mask smaller than the texture gives long runs of target texels that sample the same four mask texels (a 64²
    // mask over a 4096² albedo: 64 of them per row). When those four are byte-identical the bilinear result is
    // exactly that texel -- `lerp_f` is `a + (b - a) * t`, so `b - a == 0` makes it `a + 0.0 * t`, not an
    // approximation of it -- and with no pattern (`ch[c]` is then `base[c]`) the tint is the same for the whole run.
    // The channel map `source byte -> output byte` then has only 256 inputs, so one table per channel replaces the
    // per-texel mask sampling, the tint cascade and the two `powf` of the sRGB round trip. Measured 2026-11-17:
    // 94-100% of the texels of a card's heavy bakes are in such a run (OK_TILE_DIAG), and the bakes seen so far
    // carry no pattern. Runs that are not uniform, and any bake with a pattern, take the per-texel path below.
    // OK_NO_MASK_RUNS=1 bakes every texel the long way.
    let runs = !has_pat.iter().any(|&p| p) && !mask_runs_off();
    let (fast, slow) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    pixels.par_chunks_mut(w as usize * 4).enumerate().for_each(|(y, row)| {
        let y = y as u32;
        let (y0, y1, _) = grid.rows[y as usize];
        // Tables of this row's runs, by the mask texel they came from (a mask holds few distinct colours).
        let mut tables: Vec<(u32, [[u8; 256]; 3])> = Vec::new();
        let mut x = 0u32;
        while x < w {
            let (x0, x1, _) = grid.cols[x as usize];
            let mut end = x + 1;
            while end < w && grid.cols[end as usize].0 == x0 && grid.cols[end as usize].1 == x1 { end += 1; }
            let corner = grid.image.get_pixel(x0, y0);
            let uniform = runs
                && corner == grid.image.get_pixel(x1, y0)
                && corner == grid.image.get_pixel(x0, y1)
                && corner == grid.image.get_pixel(x1, y1);
            // A mask holds few distinct colours, so a handful of tables serve a whole row. The cap is there for a
            // mask that is not like that: past it a run takes the per-texel path, which costs what it always did,
            // rather than letting the table list grow and its scan become the expensive part.
            const MAX_TABLES: usize = 32;
            let key = u32::from_le_bytes(corner.0);
            let table = if !uniform { None } else {
                match tables.iter().position(|(k, _)| *k == key) {
                    Some(i) => Some(i),
                    None if tables.len() < MAX_TABLES => {
                        // `grid.sample` returns this corner exactly, so this is the tint every texel of the run
                        // would have been given one by one.
                        let tint = tint_from(&base, grid.sample(x, y), &mask_mode);
                        tables.push((key, std::array::from_fn(|k| std::array::from_fn(|v| out_byte(v as u8, tint[k], main_srgb)))));
                        Some(tables.len() - 1)
                    }
                    None => None,
                }
            };
            if let Some(i) = table {
                let table = &tables[i].1;
                fast.fetch_add((end - x) as usize, std::sync::atomic::Ordering::Relaxed);
                for xi in x..end {
                    let p = &mut row[xi as usize * 4..xi as usize * 4 + 4];
                    for k in 0..3 { p[k] = table[k][p[k] as usize]; }
                }
            } else {
                slow.fetch_add((end - x) as usize, std::sync::atomic::Ordering::Relaxed);
                for xi in x..end {
                    let m = grid.sample(xi, y);
                    let mut ch = [[0f32; 3]; 3];
                    for c in 0..3 {
                        ch[c] = base[c];
                        if has_pat[c] {
                            let pattern = &patterns[c];
                            if let Some(p) = pattern.png.as_ref() {
                                let u=(xi as f32+0.5)/w as f32;
                                let v=(y as f32+0.5)/h as f32;
                                let qx=(u+2.0*pattern.offset[0]-1.0)*pat_scale[c][0]-0.5;
                                let qy=(v+2.0*pattern.offset[1]-1.0)*pat_scale[c][1]-0.5;
                                let (sn,cs)=rotations[c];
                                let ps=sample_clothes_mask(p,cs*qx+sn*qy+0.5,
                                    -sn*qx+cs*qy+0.5,pattern.sampling);
                                let alpha=pattern.color[3];
                                let avg=((ps[0]+ps[1]+ps[2])/3.0).max(1.0-alpha);
                                let low=if ps[3]>=0.0 && ps[3]<=0.25 {1.0_f32}else{0.0};
                                let mix=(ps[3]*3.0-2.0).clamp(0.0,1.0).max(low).max(1.0-alpha);
                                let original=low.min(alpha);
                                for k in 0..3 {
                                    let target=pat_col[c][k]+avg*(base[c][k]-pat_col[c][k])-ps[k]*pat_col[c][k];
                                    let tinted=ps[k]*pat_col[c][k]+mix*target;
                                    ch[c][k]=tinted+original*(ps[k]-tinted);
                                }
                            }
                        }
                    }
                    let tint = tint_from(&ch, m, &mask_mode);
                    let p = &mut row[xi as usize * 4..xi as usize * 4 + 4];
                    for k in 0..3 { p[k] = out_byte(p[k], tint[k], main_srgb); }
                }
            }
            x = end;
        }
    });
    if std::env::var_os("OK_TILE_DIAG").is_some() {
        use std::sync::atomic::Ordering::Relaxed;
        eprintln!("ok-extract: RUNS runs={runs} fast={} slow={}", fast.load(Relaxed), slow.load(Relaxed));
    }
    drop(t_math);
    let _t_encode = crate::profile::spot("mask bake: encode");
    encode_png(&out)
}

/// Match the vertical orientation of a Unity Graphics.Blit output. This is
/// shared by the clothes colour bake and MaterialEditor's normal conversion.
pub(crate) fn flip_runtime_blit_v(png: Vec<u8>) -> Vec<u8> {let _spot=crate::profile::spot("flip_runtime_blit_v");
    // The same texture comes again in every garment state of an outfit, other outfits and other cards (a decode and an
    // encode each, ~10–40 ms for a 1–2K texture).
    FLIPS.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if crate::texture_bake::skip_transforms_for_measurement() { return png; }   // OK_NOTRANSFORM: wrong output, an upper bound
    png_transform_cache::transform("runtime_blit_v1", &png, &[], || {
            let t_decode = crate::profile::spot("blit flip: decode");
            let img = crate::teximg::load_from_memory(&png).ok()?;
            drop(t_decode);
            FLIPS.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            FLIPS.2.fetch_add(png.len() as u64, std::sync::atomic::Ordering::Relaxed);
            let t_flip = crate::profile::spot("blit flip: rows");
            let mut im = img.to_rgba8();
            image::imageops::flip_vertical_in_place(&mut im);
            drop(t_flip);
            let _t_encode = crate::profile::spot("blit flip: encode");
            encode_png(&im)
        })
        .unwrap_or(png)
}

/// (asked, actually decoded+encoded, source bytes of those) for `flip_runtime_blit_v`, for `OK_FLIPDIAG=1`.
/// Turning the flip off entirely (`OK_CLOTH_NOFLIP=1`, upside-down garments) is worth **−10.3%** of a six-card cold
/// open at 8 threads (2026-11-27), so the question these counters answer is which half of it is reachable: the same
/// bytes asked for more than once, or one decode+encode per baked texture that the bake could have avoided.
static FLIPS: (std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicU64) =
    (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicU64::new(0));
pub(crate) fn flip_counts() -> (usize, usize, u64) {
    use std::sync::atomic::Ordering::Relaxed;
    (FLIPS.0.load(Relaxed), FLIPS.1.load(Relaxed), FLIPS.2.load(Relaxed))
}

/// MaterialEditor's embedded normal_convert shader, Windows PS 4.0:
/// sample _MainTex, write RGB/A as (1, sample.g, sample.b, sample.a).
/// Graphics.Blit also reverses the PNG row direction used by our decoder.
pub(crate) fn convert_runtime_normal_map(png: Vec<u8>) -> Vec<u8> {
    convert_runtime_normal_map_sampled(png,false)
}

pub(crate) fn convert_runtime_normal_map_sampled(png: Vec<u8>,source_srgb:bool) -> Vec<u8> {
    convert_runtime_normal_map_rows(png,source_srgb,true)
}

pub(crate) fn convert_runtime_normal_map_rows(png: Vec<u8>,source_srgb:bool,flip_rows:bool) -> Vec<u8> {let _spot=crate::profile::spot("convert_runtime_normal_map_rows");
    if crate::texture_bake::skip_transforms_for_measurement() { return png; }   // OK_NOTRANSFORM: wrong output, an upper bound
    // Same source and switches, same output: outfit switches and shared base normals reuse it (~0.1 s per map).
    let out = png_transform_cache::transform("runtime_normal_v1",&png,&[source_srgb as u8,flip_rows as u8,normal_x_from_red() as u8,normal_raw() as u8],||Some(convert_runtime_normal_map_rows_uncached(png.clone(),source_srgb,flip_rows))).unwrap_or(png);
    tag_provenance(&out, if source_srgb { "values:rows(srgb-source)" } else { "values:rows(raw-source)" });
    out
}
/// An opaque source keeps its red as the x the DXT5nm sampling reads from alpha (2026-11-28, deliberately brighter than
/// the game). MaterialEditor's normal_convert passes alpha on, so an opaque RGB normal map there gives x = +1: every
/// normal tips onto its tangent and KKUTS clothes fall into shade from the front (C037, C039, C040). The game does the
/// same; the user ruled for C050 that KKS drawing KKUTS dark is KKS's fault and ours should not copy it. x from red is
/// Unity's UnpackNormalmapRGorAG for a non-DXT5nm map. A source whose alpha carries x (any pixel below 255) is as before.
/// OK_NORMAL_X_FROM_RED=0 restores the game's conversion (comparisons against a game dump).
fn normal_x_from_red() -> bool { std::env::var("OK_NORMAL_X_FROM_RED").map_or(true, |v| v != "0") }
/// A normal map's values are vectors, never sRGB-decoded (2026-11-29, a fix, unlike x from red above, which deliberately
/// departs from the game). Before, a source taken as sRGB (every MaterialEditor override) had G/B linearised here and
/// was then sampled through an sRGB view of its re-encoding, so the shader read the linearised value: a neutral 128
/// became 55, y = -0.57, and every such normal tipped one way (KKUTS clothes from the front sat in shade). Now the
/// shader reads the stored value. OK_NORMAL_RAW=0 brings the old linearisation back.
fn normal_raw() -> bool { std::env::var("OK_NORMAL_RAW").map_or(true, |v| v != "0") }

/// `convert_runtime_normal_map_rows` and then `linear_texture_to_srgb_png`, in **one** decode and encode.
///
/// Every normal map the project stores went through both, and every one of the seven call sites spelled them as two
/// PNG round trips: decode, rows, encode, decode, rows, encode. Thread-summed over the six baseline cards
/// (2026-11-27, 8 threads): the convert alone was 1838 ms x111 (decode 617 / rows 431 / encode 649 of the 68 that
/// missed the content cache), and the sRGB step pays the same decode and encode again on its output.
///
/// Fusing them cannot change a stored byte: both steps are pointwise u8 → u8 over the same buffer (plus the row
/// flip, which only moves rows), and the PNG between them is lossless RGBA8, so composing them in one pass produces
/// the same pixels and the same encoder settings produce the same bytes. The `--fresh-dump` gate proves it.
/// The failure paths agree too: a decode failure makes both spellings return the input unchanged.
/// **The normal map a part ends up with**, one line each, so two runs' logs can be diffed to name *which* normal map
/// a switch moved. `OK_NORMAL_RAW=0` changed a torso picture while the body's own normal map stayed byte-identical
/// (B 線 2026-12-04): "the picture changed" and "this texture changed" are different facts, and only a per-part hash
/// separates them. `srgb` is the parameter the switch gates, so a line also says whether the switch can reach it.
/// **Every texture a finished part ends up with**, one line per layer, same shape as `note_normal_map`.
///
/// `OK_NO_ME_BODY_NORMAL=1` swapped the body's normal map for an entirely different one (4130457 bytes -> 523528) and
/// the mottle was still there, only shaped differently -- so it does not live in that map, and finding where it does
/// live by adding one switch per guess costs a shoot per guess (and the last one turned out to be a no-op). A list of
/// the layers, with a hash each, lets two runs be diffed once and every layer that moved be named at once:
/// **the inventory comes before the arms** (協調者 2026-12-04).
pub(crate) fn note_part_textures(part: &crate::session::SessionPart) {
    let fnv = |p: &[u8]| p.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x1000_0000_01b3));
    let mut say = |property: &str, png: &[u8]| crate::profile::line(format!(
        "ok-extract: part texture role={} name={} property={property} bytes={} fnv={:016x}",
        part.role, part.name, png.len(), fnv(png)));
    for (property, png) in [("_MainTex", &part.png), ("_AlphaMask", &part.alpha_mask), ("_DetailMask", &part.detail_mask),
        ("_LineMask", &part.line_mask), ("_NormalMap", &part.normal_map), ("_NormalMapDetail", &part.normal_detail),
        ("_NormalMask", &part.normal_mask), ("_HairGloss", &part.hair_gloss),
        ("_overtex1", &part.overtex_png), ("_overtex2", &part.overtex2_png)] {
        if let Some(png) = png.as_ref() { say(property, png); }
    }
    // The shader slots too (the MaterialEditor overrides of other properties land here), in a fixed order.
    for (property, png) in &part.shader_textures { say(property, png); }
    note_part_matcap_floats(part);
}

/// **The two matcap-normal floats as this part hands them over**, with `(absent)` spelled out when the material does
/// not carry one: a property that is missing leaves the shader at its own default (0 for `_Is_NormalMapForMatCap`,
/// `KKUTSBindings.inl:245`), and "no line" could not be told from "zero" otherwise.
///
/// This exists to close one specific gap: whether a card's MaterialEditor float actually reaches the floats we hand
/// to UE. `apply_me_floats` matches the material's property names case-insensitively, and the card's key is
/// lowercased (`is_normalmapformatcap`), so the path only works if that match really lands — measured here rather
/// than read off the code. (2026-12-04: two rounds were spent calling this value "never read" because a `grep` over
/// `Plugins/` left `*.inl` out of its `-Include` list, where the bindings live.)
pub(crate) fn note_part_matcap_floats(part: &crate::session::SessionPart) {
    let Some(mat) = part.source_material.as_ref() else { return };
    // `_Rotate_MatCapUV` and `_Rotate_NormalMapForMatCapUV` are **two different KKUTS properties** (both Range
    // -1..1, default 0; `--oklib shader-prop matcap KKUTS` lists all seventeen matcap ones). The cards' stored key
    // is `rotate_matcapuv`, i.e. the first; asking only for the second printed `(absent)` on every card and would
    // have read as "the card's value does not arrive".
    for property in ["_Is_NormalMapForMatCap", "_MatCap", "_Rotate_MatCapUV", "_Rotate_NormalMapForMatCapUV"] {
        let found = mat.floats.iter().find(|(k, _)| k.eq_ignore_ascii_case(property));
        crate::profile::line(format!("ok-extract: part float role={} name={} property={property} value={} key={}",
            part.role, part.name,
            found.map_or_else(|| "(absent)".to_owned(), |(_, v)| format!("{v}")),
            found.map_or("-", |(k, _)| k.as_str())));
    }
}

pub(crate) fn note_normal_map(role: &str, name: &str, png: &[u8], source_srgb: bool) {
    // `srgb` doubles as "can OK_NORMAL_RAW reach this one": that switch only ever gates `source_srgb`, so a line
    // with `srgb=false` is a normal map the switch cannot change, whatever the picture does.
    // The delivered picture's own IHDR size. Added 2026-12-04 because "4,130,457 bytes is consistent with
    // 2048²" was an inference standing in for a reading, and a byte count cannot tell a 2048² apart from a
    // 1024² of a busier image. `?x?` when the bytes are not a PNG, never a plausible-looking default.
    let size = if png.len() >= 24 && &png[1..4] == b"PNG" {
        let n = |o: usize| u32::from_be_bytes([png[o], png[o + 1], png[o + 2], png[o + 3]]);
        format!("{}x{}", n(16), n(20))
    } else { "?x?".to_owned() };
    // The field is named `src_srgb`, not `srgb`. It is the **source** colour space of the bytes that came in,
    // which is a different thing from the slot flag UE receives, and the old name invited the second reading:
    // B line read `srgb=true` on `_NormalMapForMatCap` here, next to a UE-side dump showing that slot bound at
    // `srgb=0`, and filed it as a latent order-dependence defect -- "the bytes are already linear but the flag
    // says sRGB, so if that landing ever builds the shared texture first, both slots de-gamma once too often"
    // (2026-12-04). There is no such defect: the slot flag for this family is written explicitly as 0 by
    // `mark_native_runtime_normal_texture` (`[1, wrap, wrap, 0, 0]`), which is the other half of the pair
    // `89f4c27a1` landed. The two readings never disagreed -- they are two different fields.
    crate::profile::line(format!("ok-extract: normal map role={role} name={name} src_srgb={source_srgb} \
        size={size} bytes={} fnv={:016x}", png.len(), png_fnv(png)));
}

/// FNV-1a over a whole PNG byte slice. Factored out 2026-12-04 so the ABI-boundary dumps
/// (`ffi.rs` `part_at` and `ok_part_shader_texture`) hash **the same way over the same range** as
/// `note_normal_map`, which prints where the stored PNG is produced. Comparing those two ends answers
/// "does anything rewrite this picture on the way to the ABI" with one output comparison, instead of
/// scanning the texture post-processing steps a file-name scan happened to cover.
///
/// It is a single function on purpose: a copied hash constant is how two ends stop being comparable
/// while still printing something that looks like a hash. Both ends here are the same implementation
/// in the same tree, so a hash is legitimate; a cross-implementation comparison would need raw values.
pub(crate) fn png_fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x1000_0000_01b3))
}

/// `OK_TEXSET=1`: every part's `runtime_textures`, i.e. exactly what `ok_part_texture_settings` answers
/// (`ffi.rs:2532` reads this same map). It exists because the two body normal landings reach UE through
/// **different** call sites with different pre-query defaults — `KKRuntimeMaterial.cpp:306` passes the body
/// `_NormalMap` with `Linear=true` (so a miss leaves `SRGB=false, EncodedMips=false`) while `:302`'s generic
/// `shader_textures` loop passes `_NormalMapForMatCap` with `Linear=false` — so the final sampler state is
/// "our record, else the call site's default", and only the record half is readable here.
///
/// Three habits this follows, each paid for earlier in this project:
/// - the totals (`parts=`, `entries=`) are the **liveness proof**: a run with no entry of interest must not
///   look like a run where the instrument never fired;
/// - an absent key prints `MISS` rather than nothing, so "we wrote no record here" is a readable answer
///   instead of a silence;
/// - every entry is printed, not just the two of interest, so "which keys do we write that nobody reads"
///   is answerable from the same dump without a second pass.
/// `OK_TEXSET=1`: who wrote a `runtime_textures` entry. The map is last-write-wins, and two sites can write
/// `_NormalMapForMatCap` — `mark_native_runtime_normal_texture`'s literal `mip_policy` 1 and `unity.rs`'s
/// KKUTS-extra-slot loop, which puts the source's raw `mip_count` in that field. A dumped `mip_policy=1`
/// therefore does **not** say which of the two it is, and the two have different fixes. The last line printed
/// for a key is the writer that won.
/// Write a `runtime_textures` entry and, under `OK_TEXSET`, say **where from** — as a real `file:line`, not a
/// hand-typed site name. A typed name is itself a field that was never data: copy a call and the label lies while
/// looking exactly like a reading. This layer has already misled twice (`accessories.rs:841-846` records the
/// first time; the second was a scope ruling that would have made a cut a no-op on the cards in question,
/// because the body's matcap landing is written at `accessories.rs:839` and not at `push.rs:527`).
///
/// `#[track_caller]` reports only the **nearest** caller, so every wrapper on the way has to carry it too or the
/// label points at the wrapper instead of the write site —
/// `mark_native_runtime_normal_texture` is such a wrapper and carries it for that reason.
#[track_caller]
pub(crate) fn set_runtime_texture(map: &mut std::collections::BTreeMap<String, [i32; 5]>, key: &str, v: [i32; 5]) {
    if crate::profile::var("OK_TEXSET").is_ok() {
        let at = std::panic::Location::caller();
        crate::profile::line(format!(
            "OKTEXSET-WRITE at={}:{} {key} filter={} wrap={},{} srgb={} mip_policy={}",
            at.file(), at.line(), v[0], v[1], v[2], v[3], v[4]));
    }
    map.insert(key.to_owned(), v);
    // And the same write under `RTSITE`, so one variable covers the helper writes, the direct inserts and the
    // removes together: `OK_TEXSET` only ever saw this funnel, and the face's settings turned out to be
    // decided outside it (2026-12-12). The caller's file:line is the site name here -- `#[track_caller]` is
    // what makes that the write site rather than this function.
    let at = std::panic::Location::caller();
    crate::material_editor::log_rt_site(
        &format!("{}:{}", at.file().rsplit(['\\', '/']).next().unwrap_or(at.file()), at.line()),
        "<map>", key, Some(v));
}

/// `OK_TEXSEEN=1` (264-91, the R22 predicate scan): what each normal converter's output **means**, keyed by the
/// output bytes' FNV. "values" = the bytes are the numbers the shader must read (a linear slot reads them back);
/// "encoded" = gamma-encoded values (an sRGB slot decodes them back). The suffix names the source path the
/// converter was called for. Registered only under the switch; untagged bytes print `prov=untagged`, never a guess.
static PROVENANCE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<u64, std::collections::BTreeSet<&'static str>>>> =
    std::sync::OnceLock::new();
fn texseen_on() -> bool { crate::profile::var("OK_TEXSEEN").is_ok() }
fn bytes_fnv(p: &[u8]) -> u64 { p.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x1000_0000_01b3)) }
pub(crate) fn tag_provenance(out: &[u8], label: &'static str) {
    if !texseen_on() { return; }
    PROVENANCE.get_or_init(Default::default).lock().unwrap().entry(bytes_fnv(out)).or_default().insert(label);
}
fn provenance_of(b: &[u8]) -> String {
    PROVENANCE.get().and_then(|m| m.lock().unwrap().get(&bytes_fnv(b)).map(|s| s.iter().copied().collect::<Vec<_>>().join("+")))
        .unwrap_or_else(|| "untagged".to_owned())
}

/// The R22 scan, one line per (part, slot): the bytes UE will be handed for that property, the sRGB flag it will
/// sample them with, and for normal slots the y the shader reads on the flat region. Mirrors
/// `KKRuntimeMaterial.cpp` CaptureRuntimeMaterials: the first `Add` of a property wins (`_RampG`, then every
/// `shader_textures` entry with `Linear=false`, then the dedicated fields with their own `Linear`), and a sampler
/// record, when present, overrides the call site's flag (`S.SRGB=Raw.srgb!=0`).
fn dump_texseen(parts: &[crate::session::SessionPart]) {
    let decode = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (mut slots, mut normals, mut p1, mut p2, mut untagged_normals) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for (i, p) in parts.iter().enumerate() {
        // The body material's final values, one line each, so two cards can be diffed by value (R22-③ pure reads).
        if p.role == "body" {
            if let Some(m) = p.source_material.as_ref() {
                let mut f: Vec<_> = m.floats.iter().collect(); f.sort_by(|a, b| a.0.cmp(b.0));
                for (k, v) in f { crate::profile::line(format!("OKSEEN-VAL {i} {} shader={} float {k}={v:.6}", p.name, m.shader)); }
                let mut c: Vec<_> = m.colors.iter().collect(); c.sort_by(|a, b| a.0.cmp(b.0));
                for (k, v) in c { crate::profile::line(format!("OKSEEN-VAL {i} {} shader={} color {k}=({:.5},{:.5},{:.5},{:.5})", p.name, m.shader, v[0], v[1], v[2], v[3])); }
            }
        }
        // (property, bytes, call-site srgb default, where from), in UE's Add order.
        type Slot<'a> = (String, &'a Vec<u8>, bool, &'static str);
        fn push<'a>(k: &str, b: Option<&'a Vec<u8>>, srgb: bool, from: &'static str, order: &mut Vec<Slot<'a>>) {
            if let Some(b) = b { if !b.is_empty() && !order.iter().any(|(n, ..)| n == k) { order.push((k.to_owned(), b, srgb, from)); } }
        }
        let mut order: Vec<Slot> = Vec::new();
        // `_RampG` (session-level, `Linear=true`, Add'ed first) is not a part field and is not listed.
        for (k, b) in &p.shader_textures { push(k, Some(b), true, "shader_textures", &mut order); }
        for (k, b, srgb) in [("_MainTex", &p.png, true), ("_AlphaMask", &p.alpha_mask, false), ("_HairGloss", &p.hair_gloss, false),
            ("_DetailMask", &p.detail_mask, false), ("_LineMask", &p.line_mask, false), ("_NormalMap", &p.normal_map, false),
            ("_NormalMask", &p.normal_mask, false), ("_overtex1", &p.overtex_png, true), ("_overtex2", &p.overtex2_png, true),
            ("_NormalDetail", &p.normal_detail, false)] {
            push(k, b.as_ref(), srgb, "field", &mut order);
        }
        for (k, b, default_srgb, from) in order {
            slots += 1;
            // `OK_TEXSEEN_DIR=<dir>`: the bytes UE is handed for this slot, one file per (part, slot) -- the side of a
            // two-side texture comparison that is ours (2026-12-09, R23-4).
            if let Ok(dir) = crate::profile::var("OK_TEXSEEN_DIR") {
                let safe = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).collect::<String>();
                let path = std::path::Path::new(&dir).join(format!("p{i:02}_{}_{}.png", safe(&p.name), safe(k.trim_start_matches('_'))));
                if let Err(e) = std::fs::write(&path, b) { crate::profile::line(format!("OKSEEN-DUMP-FAILED {} {e}", path.display())); }
            }
            let rec = p.runtime_textures.get(&k);
            let srgb = rec.map_or(default_srgb, |v| v[3] != 0);
            let flag_from = if rec.is_some() { "record" } else if from == "field" { "default:field" } else { "default:shader_textures" };
            let prov = provenance_of(b);
            let is_normal = (k.contains("Normal") || k.contains("Bump")) && !k.contains("Mask") && !k.ends_with("Scale");
            if !is_normal {
                crate::profile::line(format!("OKSEEN {i} role={} name={} {k} from={from} srgb={} flag_from={flag_from} prov={prov} kind=other",
                    p.role, p.name, srgb as u8));
                continue;
            }
            normals += 1;
            if prov == "untagged" { untagged_normals += 1; }
            let seen = match crate::teximg::load_from_memory(b) {
                Err(e) => format!("DECODE-FAILED {e}"),
                Ok(img) => {
                    let im = img.to_rgba8();
                    let mut gf = [0u64; 256]; let mut ga = [0u64; 256];
                    for px in im.pixels() { if (120..=136).contains(&px[3]) { gf[px[1] as usize] += 1; } if px[3] > 0 { ga[px[1] as usize] += 1; } }
                    let med = |h: &[u64; 256]| { let n: u64 = h.iter().sum(); if n == 0 { return None; }
                        let mut s = 0u64; h.iter().enumerate().find(|(_, c)| { s += **c; s * 2 >= n }).map(|(v, _)| (v, n)) };
                    let total = (im.width() as u64) * (im.height() as u64);
                    let y = |g: usize| { let c = g as f32 / 255.0; 2.0 * (if srgb { decode(c) } else { c }) - 1.0 };
                    match (med(&gf), med(&ga)) {
                        (Some((g, n)), _) if n * 200 >= total => format!("flatG={g} flat_n={n}/{total} seen_y={:+.3}", y(g)),
                        (_, Some((g, n))) => format!("flat TOO-THIN; allG={g} n={n}/{total} seen_y_all={:+.3}", y(g)),
                        _ => format!("no pixels with alpha>0 ({total})"),
                    }
                }
            };
            let values = prov.split('+').any(|l| l.starts_with("values"));
            let encoded = prov.split('+').any(|l| l.starts_with("encoded"));
            let verdict = if values && !encoded && srgb { p1 += 1; "P1:values-in-sRGB-slot" }
                else if encoded && !values && !srgb { p2 += 1; "P2:encoded-in-linear-slot" }
                else if values && encoded { "ambiguous-prov" } else if prov == "untagged" { "untagged" } else { "consistent" };
            crate::profile::line(format!("OKSEEN {i} role={} name={} {k} from={from} srgb={} flag_from={flag_from} prov={prov} kind=normal {seen} verdict={verdict} shader_kind={}",
                p.role, p.name, srgb as u8, p.shader_kind));
        }
    }
    crate::profile::line(format!("OKSEEN-TOTAL parts={} slots={slots} normal_slots={normals} P1={p1} P2={p2} untagged_normals={untagged_normals}", parts.len()));
}

pub(crate) fn dump_runtime_texture_settings(parts: &[crate::session::SessionPart]) {
    if texseen_on() { dump_texseen(parts); }
    if crate::profile::var("OK_TEXSET").is_err() { return; }
    let shown = |v: &[i32; 5]| format!("filter={} wrap={},{} srgb={} mip_policy={}", v[0], v[1], v[2], v[3], v[4]);
    let entries: usize = parts.iter().map(|p| p.runtime_textures.len()).sum();
    crate::profile::line(format!("OKTEXSET parts={} entries={entries}", parts.len()));
    for (i, p) in parts.iter().enumerate() {
        for key in ["_NormalMap", "_NormalMapForMatCap"] {
            let state = p.runtime_textures.get(key).map_or_else(|| "MISS".to_owned(), |v| shown(v));
            crate::profile::line(format!("OKTEXSET {i} role={} name={} {key} {state}", p.role, p.name));
        }
        for (key, v) in &p.runtime_textures {
            // `clothes_states.rs`'s private STATE_NODE_KEY: clothing-state bookkeeping, not a sampler setting.
            if key.starts_with("#state:") { continue; }
            // The width was the missing column. A narrow LUT sampled with point filtering is one of the three
            // ways a fixed-u hard edge can arise, and without a width "is `_RampG` a low-width LUT" stays a
            // guess about a name. `?x?` when the bytes are not a PNG and `no-bytes` when this property's
            // picture is not one we carry -- never a plausible-looking default, because a parse that fails
            // must not produce a passing value.
            let bytes = p.shader_textures.get(key)
                .or(match key.as_str() {
                    "_MainTex" => p.png.as_ref(),
                    "_NormalMap" => p.normal_map.as_ref(),
                    "_AlphaMask" => p.alpha_mask.as_ref(),
                    "_DetailMask" => p.detail_mask.as_ref(),
                    "_NormalMask" => p.normal_mask.as_ref(),
                    "_LineMask" => p.line_mask.as_ref(),
                    _ => None,
                });
            let size = bytes.map_or_else(|| "no-bytes".to_owned(), |b| {
                if b.len() >= 24 && &b[1..4] == b"PNG" {
                    let n = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
                    format!("{}x{}", n(16), n(20))
                } else { "?x?".to_owned() }
            });
            crate::profile::line(format!("OKTEXSET-ALL {i} role={} {key} {} size={size}", p.role, shown(v)));
        }
        // The `_ST` values. The installed body programs apply these *inside* the program as
        // `mad(v1.xy, cb0[N].xy, cb0[N].zw)` -- KoikanoSkinProgram.inl has 9 such, KKUTSProgram.inl 17 --
        // while the primary UV reaches the shader unscaled (`KKNativeSkin.cpp:52` declares
        // `v1=float4(UV.x,1-UV.y,0,0)`; only the clothes varyings branch multiplies it).
        // So "UV times a cbuffer value plus an offset" is real, and these are that value. Printed next to
        // `wrap=` because a tiling above 1 only repeats at all under a wrapping address mode.
        // "A slot we did not record" has two very different meanings that look identical in the settings dump:
        // we carry no picture for it at all (UE then binds the slot's declared default -- `white`, cube or
        // volume, `KKNativeSkin.cpp:82-85` with `KKRuntimeSharedMaterial.cpp:99`), or we DO carry the bytes and
        // only the sampler record is missing, which is an instrument installed half way whose silence reads as
        // "there is nothing there". Both counts are printed with the totals as the denominator, and the names
        // are listed, because a count alone cannot say which slot is in which set.
        let runtime: std::collections::BTreeSet<&str> = p.runtime_textures.keys()
            .filter(|k| !k.starts_with("#state:")).map(String::as_str).collect();
        let carried: std::collections::BTreeSet<&str> = p.shader_textures.keys().map(String::as_str).collect();
        let only_bytes: Vec<&str> = carried.difference(&runtime).copied().collect();
        let only_record: Vec<&str> = runtime.difference(&carried).copied().collect();
        crate::profile::line(format!(
            "OKTEXSET-SLOTS {i} role={} name={} runtime={} shader_textures={} \
             bytes_without_record={} {:?} record_without_bytes={} {:?}",
            p.role, p.name, runtime.len(), carried.len(),
            only_bytes.len(), only_bytes, only_record.len(), only_record));
        // The dedicated fields, as present/absent. Added 2026-12-04 because the line above could not be asked
        // this at all: the size lookup tries `shader_textures` first, so for a property carried in BOTH places
        // only the `shader_textures` copy is ever described, and "the dedicated field is empty" and "I never
        // looked at the dedicated field" print identically. An instrument can be installed, and running, and
        // still not have the question in its range of values.
        //
        // `both` is the count that matters: `KKRuntimeMaterial.cpp:306` adds e.g. `_NormalMap` from the
        // dedicated field with `Linear=true`, while `:302`'s generic loop adds whatever `shader_textures`
        // lists with `Linear` defaulted to false -- and `Add` ends in `P.Textures.Add({Property,Index})` with
        // no de-duplication. So a property present on both sides is handed over twice with opposite sRGB
        // decisions; which one wins is UE's, not ours, and this count says how many can be in that state.
        let field = |name: &str, b: &Option<Vec<u8>>| match b {
            Some(v) => format!("{name}={}", v.len()),
            None => format!("{name}=none"),
        };
        // `color_mask` is deliberately absent: the field at `session.rs:735` of that name belongs to a
        // different struct, so naming it here would describe a field this part does not have.
        // `_NormalMapDetail`, the name UE binds this field under since the detail-normal cut: with the old
        // label (`_NormalDetail`, which no binding table declared) this table's `both=` could not see the
        // very duplication it was built to count -- the two name sets never intersected, so for this
        // property it was **0 by construction**, while another line said it was happening on every card
        // (`part texture role=body property=_NormalMapDetail` 6864 = 2 x 3432 over the 101 OK cards: one
        // line for the field, one for the `shader_textures` copy). A table mapping a dedicated field to a
        // property name has to use the name the consumer samples, or its intersection is empty for free.
        let dedicated: [(&str, &Option<Vec<u8>>); 9] = [
            ("_MainTex", &p.png), ("_NormalMap", &p.normal_map), ("_NormalMapDetail", &p.normal_detail),
            ("_AlphaMask", &p.alpha_mask), ("_DetailMask", &p.detail_mask), ("_NormalMask", &p.normal_mask),
            ("_LineMask", &p.line_mask), ("_HairGloss", &p.hair_gloss), ("_overtex1", &p.overtex_png),
        ];
        let both: Vec<&str> = dedicated.iter()
            .filter(|(n, b)| b.is_some() && carried.contains(*n)).map(|(n, _)| *n).collect();
        // The harmful conjunct is "added twice AND no sampler record": with a record, `:273` overwrites both
        // copies from it, so they end up identical whatever each call site passed for `Linear`. Without one,
        // each copy keeps its own call site's default, and those differ between `:306` and `:302`. So this is
        // the set worth looking at, and it is printed rather than left to be re-derived by joining two lines.
        let both_without_record: Vec<&str> =
            both.iter().copied().filter(|n| !runtime.contains(n)).collect();
        crate::profile::line(format!(
            "OKTEXSET-FIELDS {i} role={} name={} {} both={} {:?} both_without_record={} {:?}",
            p.role, p.name,
            dedicated.iter().map(|(n, b)| field(n, b)).collect::<Vec<_>>().join(" "),
            both.len(), both, both_without_record.len(), both_without_record));
        // `OK_TEXPIX=1`: the stored payload's **own** statistics for the normal slots. Separate switch, not a
        // column on the lines above, because it decodes every normal PNG (2048² here) and nothing else in this
        // dump pays that.
        //
        // Why it is needed: "which value the shader sees" cannot be read off the flags. A payload whose flat
        // region is 187 is `encode(0.5)`, and that is correct only if the slot also says sRGB; with the slot
        // linear the shader reads 0.733 and a flat normal has become y≈+0.47. The flags alone print identically
        // in both cases. Two statistics, not one: the mode is the flat plateau (a normal map is mostly flat),
        // the median is the whole picture -- 187 and 224 were measured as different statistics of the same
        // family of pictures, and reporting one of them as "the" value is how they got compared to each other.
        //
        // `asLinear` / `asSrgb` are the two readings of the same byte, printed side by side rather than one
        // "effective" number: with no sampler record the decision belongs to the UE call site
        // (`KKRuntimeMaterial.cpp:306` passes `Linear=true`, `:302`'s generic loop passes nothing), and this
        // side must not assert which applied. `record=MISS` says exactly that the question is open.
        if crate::profile::var("OK_TEXPIX").is_ok() {
            // sRGB -> linear in float: the u8 helper quantises, and the whole question is a few thousandths.
            let decode = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
            for key in ["_NormalMap", "_NormalMapForMatCap", "_NormalMapa"] {
                let (src, bytes) = match p.shader_textures.get(key) {
                    Some(b) => ("shader_textures", Some(b)),
                    // Only `_NormalMap` has a dedicated field; naming the source keeps "the dedicated field is
                    // empty" apart from "this slot has no dedicated field to look at".
                    None if key == "_NormalMap" => ("dedicated", p.normal_map.as_ref()),
                    None => ("no-dedicated-field", None),
                };
                let record = p.runtime_textures.get(key)
                    .map_or_else(|| "record=MISS".to_owned(),
                                 |v| format!("record=srgb={} mip_policy={}", v[3], v[4]));
                let Some(bytes) = bytes else {
                    crate::profile::line(format!(
                        "OKTEXPIX {i} role={} name={} {key} src={src} {record} no-bytes", p.role, p.name));
                    continue;
                };
                // A decode that fails says so and is counted as a failure; it never falls back to a number.
                match crate::teximg::load_from_memory(bytes) {
                    Err(e) => crate::profile::line(format!(
                        "OKTEXPIX {i} role={} name={} {key} src={src} {record} DECODE-FAILED {e}",
                        p.role, p.name)),
                    Ok(img) => {
                        let im = img.to_rgba8();
                        let (mut g, mut a) = ([0u64; 256], [0u64; 256]);
                        for px in im.pixels() { g[px[1] as usize] += 1; a[px[3] as usize] += 1; }
                        let n: u64 = g.iter().sum();
                        let mode = |h: &[u64; 256]| h.iter().enumerate()
                            .max_by_key(|(_, c)| **c).map(|(v, c)| (v, *c)).unwrap_or((0, 0));
                        let median = |h: &[u64; 256]| {
                            let mut seen = 0u64;
                            h.iter().enumerate().find(|(_, c)| { seen += **c; seen * 2 >= n })
                                .map_or(255, |(v, _)| v)
                        };
                        let ((gm, gc), (am, ac)) = (mode(&g), mode(&a));
                        // The whole-picture mode is **not** the flat normal region: on c01 it is G=255 with
                        // A=0 over 40.6% of the texture, which is the UV island's exterior. A ruler whose
                        // largest bin is the background cannot answer "what does a flat normal store here",
                        // and 255/191 would read exactly like an answer. So the flat interior is selected by
                        // the **alpha** channel, which is a different channel from the one being measured:
                        // this format carries X in A (`x_from_red` above), so a flat normal is A≈128 while the
                        // exterior is A=0. Both denominators are printed; a thin subset is reported as such
                        // rather than as a value.
                        let flat: u64 = a[126..=130].iter().sum();
                        let mut gf = [0u64; 256];
                        for px in im.pixels() { if (126..=130).contains(&px[3]) { gf[px[1] as usize] += 1; } }
                        let nf: u64 = gf.iter().sum();
                        let (gfm, gfc) = mode(&gf);
                        let mut b = [0u64; 256];
                        for px in im.pixels() { b[px[2] as usize] += 1; }
                        let (bm, bc) = mode(&b);
                        let unit = gm as f32 / 255.0;
                        let flat_part = if nf * 200 < n {
                            // Under 0.5% of the picture: say so, do not hand back a number that will be read
                            // as the flat region's value.
                            format!("flat_n={nf}/{n} TOO-THIN (no flat-region value)")
                        } else {
                            let median_f = {
                                let mut seen = 0u64;
                                gf.iter().enumerate().find(|(_, c)| { seen += **c; seen * 2 >= nf })
                                    .map_or(255, |(v, _)| v)
                            };
                            let uf = gfm as f32 / 255.0;
                            format!("flat_n={nf}/{n} flatModeG={gfm} flatModeG_share={gfc}/{nf} \
                                     flatMedianG={median_f} flatAsLinear={uf:.4} flatAsSrgb={:.4}",
                                    decode(uf))
                        };
                        crate::profile::line(format!(
                            "OKTEXPIX {i} role={} name={} {key} src={src} {record} n={n} \
                             modeG={gm} modeG_share={gc}/{n} medianG={} modeA={am} modeA_share={ac}/{n} \
                             modeB={bm} modeB_share={bc}/{n} asLinear={unit:.4} asSrgb={:.4} \
                             alphaBand126_130={flat} {flat_part}",
                            p.role, p.name, median(&g), decode(unit)));
                    }
                }
            }
        }
        let st = |v: &[f32; 4]| format!("{:.4},{:.4},{:.4},{:.4}", v[0], v[1], v[2], v[3]);
        crate::profile::line(format!(
            "OKTEXSET-ST {i} role={} name={} main={} normal={} normal_detail={} normal_mask={} \
             detail_mask={} line_mask={} alpha_mask={}",
            p.role, p.name, st(&p.main_tex_st), st(&p.normal_map_st), st(&p.normal_detail_st),
            st(&p.normal_mask_st), st(&p.detail_mask_st), st(&p.line_mask_st), st(&p.alpha_mask_st)));
    }
}

/// `OK_ME_NORMAL_SRGB=1`: honour `source_srgb` again, but **only** where it came from a MaterialEditor override.
///
/// Measured, both halves (2026-12-04, KK): a card's override texture is loaded by `ImageHelper.cs:83`
/// `new Texture2D(2, 2, format, mipmaps)` — the four-argument ctor's `linear` defaults to false, so the original
/// holds it as an sRGB texture — and KK is a **linear** project, so its sampler de-gammas it (its own
/// `Skybox/Cubemap` program carries the linear `unity_ColorSpaceDouble` 4.594794, same as KKS's; the `2` that
/// `Skybox/Procedural` shows is only "no such literal", not a gamma project). A bundle texture the game imported as
/// a normal map carries `m_ColorSpace` 0 and so arrives here with `source_srgb` false anyway, which is why this
/// switch is narrowed to overrides instead of being `OK_NORMAL_RAW=0`: that one also re-linearises a *bundle*
/// texture whose own colour space says sRGB, which is what 2026-11-29 turned off.
/// How far the MaterialEditor-override arm reaches. `matcap` exists because the installed KKUTS pixel program
/// **weights** the matcap normal's perturbation by `_Is_NormalMapForMatCap` and does nothing else with it
/// (`KKUTSProgram.inl`, whose header records the installed DXBC's SHA-256: `cb0[32]`, the binding's offset 512,
/// occurs exactly once, at `r3.xyz=mad(cb0[32].xxx,r7.xyz,r3.xyz)` — `normal += value * perturbation`, after the map
/// is unpacked from alpha and green and scaled by `_BumpScaleMatcap`). So on a card that carries no such float the
/// value is 0 and the matcap normal **cannot reach the picture at all**, whatever we store for it; anything that
/// changes on such a card came from the body's `_NormalMap` landing instead.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum MeNormalSrgb { Off, MatCapOnly, All }

/// **`All` is the default since 2026-12-04**, and the switch now turns it off. What settled it is a reading of
/// the original, not a preference between two of our own representations:
///
/// ```text
/// kk_decomp KK_MaterialEditor/KK_Plugins/ImageHelper.cs
///   :66  fn LoadTexture2DFromBytes(texBytes, format, mipmaps)
///   :75  Texture2DExt.CreateTexture2DFromWebP(texBytes, mipmaps, lLinear: false, …)
///   :83  new Texture2D(2, 2, format, mipmaps)   // the 4-arg ctor: `linear` absent ⇒ Unity defaults it false
/// ```
///
/// `:83` alone would only be an overload's default value. `:75` is the same function **passing `lLinear: false`
/// where the parameter is available** ⇒ sRGB is the author's choice, not the language's — both branches land on
/// it. KK is a linear project, so its sampler de-gammas such a texture and the shader sees ≈0.5 for a flat
/// normal. Measured on our side (`OK_TEXPIX`, c01, both landings): the stored flat region is **187**, and
/// `srgb_to_linear(187/255) = 0.49698`, i.e. 187 *is* `encode(0.5)`; left linear the shader reads 0.733 and a
/// flat normal becomes y ≈ +0.47, which is what pushed the matcap UV outside `_MatCap_Sampler`'s circle (the
/// brown mottle on five of the twelve KK cards, with `_Is_NormalMapForMatCap = 2` doubling it).
///
/// A **bundle** normal map is the other family and is untouched: the game imported it with `m_ColorSpace 0`, so
/// it is linear and must stay raw — that is what 2026-11-29 (`16c6fbca2`) established, and what fixed
/// C037/C039/C040. Two families, one discriminator we already carry (`me_override`), so this is a
/// classification and not a global switch. `the_me_override_srgb_arm_reaches_overrides_only` is what holds that
/// line.
fn me_normal_srgb() -> MeNormalSrgb {
    match std::env::var("OK_ME_NORMAL_SRGB").as_deref() {
        Ok("1" | "all") => MeNormalSrgb::All,
        Ok("matcap") => MeNormalSrgb::MatCapOnly,
        // The off switch, for a comparison shot against the pre-2026-12-04 pictures.
        Ok("0" | "off") => MeNormalSrgb::Off,
        _ => MeNormalSrgb::All,
    }
}

/// The matcap normal family: the slots `accessories.rs` and `push.rs` run through the matcap conversion together.
pub(crate) fn is_matcap_normal_slot(slot: &str) -> bool {
    slot.eq_ignore_ascii_case("_NormalMapForMatCap") || slot.eq_ignore_ascii_case("_NormalMapa")
}

/// Whether a call linearises its source, given the switches. Separated so the truth table can be tested without
/// setting process-wide environment variables under a parallel test runner.
pub(crate) fn normal_source_srgb(source_srgb: bool, me_override: bool, matcap_slot: bool, raw: bool,
    mode: MeNormalSrgb) -> bool {
    let arm = me_override && match mode {
        MeNormalSrgb::Off => false,
        MeNormalSrgb::All => true,
        MeNormalSrgb::MatCapOnly => matcap_slot,
    };
    source_srgb && (!raw || arm)
}

/// The body's `_NormalMap` landing of a MaterialEditor override (`extract.rs`'s normal job, which converts rows only
/// and never had an sRGB decision at all). The same payload also lands as `_NormalMapForMatCap`, where
/// `accessories.rs` does take one, so without this the arm would treat one run of bytes two ways and a photograph of it
/// would show half a hypothesis. With the switch off this is byte-identical to `convert_runtime_normal_map`: the same
/// call with `source_srgb` false.
/// `flip_rows`: from `extract::body_normal_flip_rows`, not a constant. Until 2026-12-04 this landing flipped a
/// MaterialEditor override like the body's own bundle map, and then its rows ran opposite to the ME `_MainTex`'s,
/// so the body sampled it upside down -- c01's two vertical lines were the map's alpha-0 gaps between islands
/// (F group, `cf10e0390`). That also answers the question
/// `the_two_normal_landings_differ_by_exactly_one_row_flip` left open: it was **the body that had one flip too
/// many**, not the matcap that lacked one.
/// The `source_srgb` that `convert_runtime_normal_map_me_override` actually passes, for its caller's log line: that
/// line used to print the literal `rows(false,…)` while this function ran the `true` arm (ledger 264-27).
pub(crate) fn me_override_body_source_srgb() -> bool {
    me_normal_srgb() == MeNormalSrgb::All && !crate::texture_bake::skip_transforms_for_measurement()
}

pub(crate) fn convert_runtime_normal_map_me_override(png: Vec<u8>, flip_rows: bool) -> Vec<u8> {
    // The body `_NormalMap` landing is not the matcap one, so only the `all` reach includes it.
    if me_normal_srgb() != MeNormalSrgb::All {
        return convert_runtime_normal_map_rows_uncached(png, false, flip_rows);
    }
    if crate::texture_bake::skip_transforms_for_measurement() { return png; }
    // `normal_raw()` is bypassed on purpose: this switch exists to restore exactly the linearisation it turns off,
    // and only for a picture the original holds as an sRGB texture. Its own cache key, so neither arm reads the
    // other's entry -- and `flip_rows` joins it, or the two row orders would share one entry.
    let out = png_transform_cache::transform("runtime_normal_me_srgb_v2", &png,
        &[normal_x_from_red() as u8, flip_rows as u8],
        || Some(convert_runtime_normal_map_rows_effective(png.clone(), true, flip_rows))).unwrap_or(png);
    tag_provenance(&out, "values:me-override");
    out
}

/// The body's MaterialEditor `_NormalMapDetail` as it is stored: the override conversion above (the `_NormalMap`
/// landing's rows and sRGB decision, unchanged), then its RGB gamma-encoded again -- the head family's stored form
/// (`normal_map_stored_png_from`'s `store_srgb`), paired with the `[1,w,w,1,1]` record its caller writes
/// (`mark_native_runtime_normal_texture`). Alpha (the x the shader reads through `.wy`) is not touched: the sampler
/// never de-gammas alpha, and x was measured right.
///
/// Why (ledger 264-87/88): the slot is sampled as sRGB -- the record was missing and the generic `shader_textures`
/// call site defaults to sRGB, the same flag the original's slot has (the ME override is an sRGB RenderTexture,
/// `rt_sRGB=True`) -- while the bytes were linear, so a flat detail normal (G 127) reached the shader as
/// y = 2·0.212−1 = −0.57 (measured −0.571/−0.563 on c01/c03) and tilted the base-shade normal of the whole body.
/// The flag side has no disagreement with the original, the bytes side does, so the bytes change. That the
/// original's bytes are encoded is **by construction** from its slot flag, not a read of its bytes.
#[cfg(test)]
pub(crate) fn body_me_detail_normal_stored_png(png: Vec<u8>, flip_rows: bool) -> Vec<u8> {
    body_detail_normal_for_srgb_slot(convert_runtime_normal_map_me_override(png, flip_rows))
}

/// The body's `_NormalMapDetail` for its sRGB slot (`[1,w,w,1,1]`): `values` is what the shader must read (the ME
/// override after its conversion, or the catalogue's bundle normal after `convert_runtime_normal_map`, both the
/// values the original's shader reads), and its RGB is gamma-encoded so the sRGB sample gives those values back.
/// Alpha is x (`.wy`) and is never de-gammaed, so it stays. extract.rs calls this exactly where it writes the record,
/// under the same KKUTS/KKUSS condition: the encoded bytes and the sRGB record have one domain (2026-12-09, 264-90).
pub(crate) fn body_detail_normal_for_srgb_slot(values: Vec<u8>) -> Vec<u8> {
    if crate::texture_bake::skip_transforms_for_measurement() { return values; }
    let out = png_transform_cache::transform("body_detail_normal_srgb_slot_v1", &values, &[], || {
        let mut im = crate::teximg::load_from_memory(&values).ok()?.to_rgba8();
        for pixel in im.pixels_mut() { for c in 0..3 { pixel[c] = linear_to_srgb_u8(pixel[c]); } }
        encode_png(&im)
    }).unwrap_or(values);
    tag_provenance(&out, "encoded:body-detail");
    out
}

pub(crate) fn normal_map_stored_png(png: Vec<u8>, source_srgb: bool, flip_rows: bool) -> Vec<u8> {
    normal_map_stored_png_from(png, source_srgb, flip_rows, false, "")
}

/// `me_override`: the picture is a MaterialEditor override of this property, not the bundle's own texture.
pub(crate) fn normal_map_stored_png_from(png: Vec<u8>, source_srgb: bool, flip_rows: bool, me_override: bool,
    slot: &str) -> Vec<u8> {
    let _spot = crate::profile::spot("normal convert+srgb");
    // The two switches of the unfused pair (2026-11-28/29, F's tree) are part of this one too, and part of its key.
    let source_srgb = normal_source_srgb(source_srgb, me_override, is_matcap_normal_slot(slot), normal_raw(),
        me_normal_srgb());
    if crate::texture_bake::skip_transforms_for_measurement() { return png; }   // OK_NOTRANSFORM: wrong output, an upper bound
    static SLOW: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // 2026-12-04: a matcap normal landing stores **raw** bytes, like the body `_NormalMap` landing, instead of
    // gamma-encoding them and flagging the slot sRGB. Faithfulness, not internal tidiness: MaterialEditor's
    // texture cache is keyed by CRC64 of the bytes (+format+mipmaps) with a single loader
    // (`TextureContainerManager.cs:25-29/:40/:137`), so identical payload bytes give both properties
    // *literally the same* `Texture` instance — and Unity's sampling settings live on the texture, not on the
    // property. The original therefore cannot treat the two landings differently, which makes "the two landings
    // agree" a condition on us, not a preference. Which side is right was measured on 2026-11-29
    // (`16c6fbca2`, de-gamma removed as a bug: C039 77.9→107.8, C040 91.0→121.0, C037 137.0→152.6,
    // C041 122.3→140.0; 68 changed / 33 unchanged, 24 bit-identical) ⇒ the shader is to receive `raw`.
    //
    // The one reading that points the other way is B line's dump of the original RT's `rt_sRGB=True`. It is not
    // taken as decisive: that is a field on the RenderTexture, which is not the same claim as "the KKUTS
    // sampler de-gammas it on read" — the same "what the asset says is not what runs" step — and 11-29's
    // picture readings are in substance the refutation of it. Recorded rather than omitted, because leaving it
    // out would make this look like a free choice between two sides.
    let store_srgb = !is_matcap_normal_slot(slot);
    if *SLOW.get_or_init(|| std::env::var_os("OK_SLOW_NORMAL_SRGB").is_some()) {
        // The two-round-trip spelling the call sites used until 2026-11-27, for comparing the two outputs.
        let converted = convert_runtime_normal_map_rows(png, source_srgb, flip_rows);
        if !store_srgb { return converted; }
        return crate::face_texture::linear_texture_to_srgb_png(&converted).unwrap_or(converted);
    }
    // `store_srgb` joins the key: these outputs are memoised **into the OK card** and replayed from it
    // (`png_transform_cache.rs:31-37`, `memosnap::TEX`). Without it an already-converted card would replay its
    // old gamma-encoded bytes and this change would read as a no-op on every existing card — the same shape as
    // a stale `ok-extract.exe` making a switch look inert.
    let out = png_transform_cache::transform("runtime_normal_srgb_v2", &png,
        &[source_srgb as u8, flip_rows as u8, normal_x_from_red() as u8, normal_raw() as u8,
          store_srgb as u8], || {
        let t_decode = crate::profile::spot("normal+srgb: decode");
        let img = crate::teximg::load_from_memory(&png).ok()?;
        drop(t_decode);
        let t_rows = crate::profile::spot("normal+srgb: rows");
        let mut im = img.to_rgba8();
        if flip_rows { image::imageops::flip_vertical_in_place(&mut im); }
        let x_from_red = normal_x_from_red() && im.pixels().all(|p| p[3] == 255);
        for pixel in im.pixels_mut() {
            if x_from_red { pixel[3] = if source_srgb { srgb_to_linear_u8(pixel[0]) } else { pixel[0] }; }
            pixel[0] = 255;
            if source_srgb { for c in 1..3 { pixel[c] = srgb_to_linear_u8(pixel[c]); } }
            // Paired with the slot's `srgb` flag in `mark_native_runtime_normal_texture`: dropping this encode
            // while leaving the flag at 1 would have UE de-gamma data that was never gamma-encoded — worse than
            // before. The two always move together.
            if store_srgb { for c in 0..3 { pixel[c] = linear_to_srgb_u8(pixel[c]); } }
        }
        drop(t_rows);
        let _t_encode = crate::profile::spot("normal+srgb: encode");
        encode_png(&im)
    }).unwrap_or(png);
    tag_provenance(&out, match (store_srgb, me_override) {
        (true, true) => "encoded:stored(me)", (true, false) => "encoded:stored(bundle)",
        (false, true) => "values:stored-raw(me)", (false, false) => "values:stored-raw(bundle)",
    });
    out
}

pub(crate) fn convert_runtime_normal_map_rows_uncached(png: Vec<u8>,source_srgb:bool,flip_rows:bool) -> Vec<u8> {
    convert_runtime_normal_map_rows_effective(png, source_srgb && !normal_raw(), flip_rows)
}

/// The rows convert with the sRGB decision already made, so a caller that must bypass `normal_raw()` (the
/// MaterialEditor-override arm) does not have to copy the loop.
pub(crate) fn convert_runtime_normal_map_rows_effective(png: Vec<u8>,source_srgb:bool,flip_rows:bool) -> Vec<u8> {
    let t_decode = crate::profile::spot("normal convert: decode");
    let decoded = crate::teximg::load_from_memory(&png).ok();
    drop(t_decode);
    decoded
        .and_then(|img| {
            let t_rows = crate::profile::spot("normal convert: rows");
            let mut im = img.to_rgba8();
            if flip_rows {image::imageops::flip_vertical_in_place(&mut im);}
            let x_from_red = normal_x_from_red() && im.pixels().all(|p| p[3] == 255);
            for pixel in im.pixels_mut() {
                // x goes where y goes: G is linearised for an sRGB source, and the alpha it lands in is never
                // sRGB-decoded by the sampler, so linearise it here.
                if x_from_red {pixel[3] = if source_srgb {srgb_to_linear_u8(pixel[0])} else {pixel[0]};}
                pixel[0] = 255;
                if source_srgb {
                    for c in 1..3 {pixel[c]=srgb_to_linear_u8(pixel[c]);}
                }
            }
            drop(t_rows);
            let _t_encode = crate::profile::spot("normal convert: encode");
            encode_png(&im)
        })
        .unwrap_or(png)
}

/// MaterialEditorPlugin.ConvertNormalMap allocates a default sRGB RT with
/// automatic mips and preserves the replaced texture's wrapMode. Native shader
/// programs sample that view; the legacy linear-normal adapter is separate.
/// `#[track_caller]` so `set_runtime_texture`'s label names the path that marked this slot
/// (`accessories.rs`, `push.rs`, `head_body.rs`) and not this wrapper — the whole chain has to carry it or the
/// label stops at the nearest frame, which is this function.
#[track_caller]
pub(crate) fn mark_native_runtime_normal_texture(mesh:&mut ExtractedMesh,property:&str) {
    let wrap=runtime_texture_wrap(mesh,property);
    // The matcap normal family stores raw bytes (`normal_map_stored_png_from`'s `store_srgb`), so its slot must
    // say `srgb=0`, and `mip_policy=0` so UE averages mips in the same space the body landing does.
    //
    // Why an explicit 0 rather than simply writing no record, which is how the body `_NormalMap` ends up linear:
    // the two landings reach UE through different call sites with different pre-query defaults. The body arrives
    // at `KKRuntimeMaterial.cpp:306` with `Linear=true`, so a missing record leaves it linear; the matcap arrives
    // through `:302`'s generic `shader_textures` loop with `Linear=false`, so a missing record would leave it
    // **sRGB** and UE would de-gamma bytes that are no longer gamma-encoded — worse than before the change. The
    // pairing is therefore three things, not two: the stored bytes, this flag, and which call-site default applies.
    //
    // Scope: the same-`Texture`-instance evidence (MaterialEditor's CRC64-keyed cache) was measured for
    // `_NormalMapForMatCap` on c01. `_NormalMapa` follows by family membership, the same way `normal_source_srgb`
    // already treats the two together — not by its own measurement.
    let v = if is_matcap_normal_slot(property) { [1,wrap,wrap,0,0] } else { [1,wrap,wrap,1,1] };
    set_runtime_texture(&mut mesh.runtime_textures, property, v);
}

/// The wrap a slot's record carries: an existing record's, else the material's authored `tex_wraps`, else 0.
/// Factored out because two writers need the same answer and a copy would drift. 0 is Unity's
/// `TextureWrapMode::Repeat` (0=Repeat, 1=Clamp -- 2026-12-04 a `wrap=1` was read off the wrong table and
/// called Repeat, and a candidate lived two extra rounds on it).
pub(crate) fn runtime_texture_wrap(mesh: &ExtractedMesh, property: &str) -> i32 {
    mesh.runtime_textures.get(property).map(|s| s[1])
        .or_else(|| mesh.mat.as_ref().and_then(|m| m.tex_wraps.get(property).copied())).unwrap_or(0)
}

pub(crate) fn material_editor_converts_normals(game_root: &Path) -> bool {
    let path = game_root.join("BepInEx/config/com.deathweasel.bepinex.materialeditor.cfg");
    crate::gamefs::read_to_string(path).ok().map(|cfg| {
        cfg.lines().find_map(|line| line.trim().strip_prefix("Convert Normal Maps ="))
            .map(|value| value.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(true)
    // The project-owned standalone source intentionally has no installed
    // BepInEx config. Its supported MaterialEditor semantics use the decompiled
    // Config.Bind default (true), rather than treating absence as explicit false.
    // Keep unmarked installed sources and explicit config values compatible.
    }).unwrap_or_else(|| game_root.join("require_complete_mods").ok_is_file())
}

/// MaterialEditorCharaController.RemoveRim runs after card float overrides.
/// It changes only clothing, hair and accessories with a `_rimV` shader
/// property and only when that exact material/slot has no saved rim override.
pub(crate) fn apply_material_editor_remove_rim(
    remove_rim: bool,
    overrides: Option<&crate::card::MeFloatMap>,
    outfit: i32,
    role: &str,
    property: Option<&str>,
    mesh: &mut ExtractedMesh,
) {
    if !remove_rim { return; }
    let (Some(ot @ (1 | 2 | 3)), Some(slot), Some(mat)) =
        (me_object_type(role), me_slot(role, property), mesh.mat.as_mut()) else { return; };
    if !material_has_rim_property(mat) { return; }
    let name = crate::card::me_mat_key(&mat.name);
    let has_card_value = overrides.is_some_and(|map| map.keys().any(|(t, coord, s, material, prop)|
        *t == ot && *coord == outfit && *s == slot && *material == name
            && prop.trim_start_matches('_').eq_ignore_ascii_case("rimv")));
    if !has_card_value { mat.floats.insert("_rimV".into(), 0.0); }
}

pub(crate) fn material_editor_removes_rim(game_root: &Path) -> bool {
    let has_me = [
        "BepInEx/plugins/KKS_Plugins/KKS_MaterialEditor.dll",
        "BepInEx/plugins/KKS_MaterialEditor.dll",
        "BepInEx/plugins/KK_Plugins/KK_MaterialEditor.dll",
        "BepInEx/plugins/KK_MaterialEditor.dll",
    ]
    .iter()
    .any(|p| game_root.join(p).ok_is_file());
    if !has_me { return false; }
    let path = game_root.join("BepInEx/config/com.deathweasel.bepinex.materialeditor.cfg");
    crate::gamefs::read_to_string(path).ok().and_then(|cfg| {
        cfg.lines().find_map(|line| line.trim().strip_prefix("Remove Rim Lighting =")
            .map(|value| value.trim().eq_ignore_ascii_case("true")))
    }).unwrap_or(false)
}

/// Prefer the referenced Unity Shader's serialized property declaration,
/// which is the source of Material.HasProperty even for unsaved default values.
/// Some replacement shaders are external to the material bundle; for those,
/// use the installed MaterialEditor shader declarations or a serialized float.
pub(crate) fn material_has_rim_property(mat: &crate::unity::MeshMaterial) -> bool {
    if let Some(has_rim) = mat.shader_has_rim { return has_rim; }
    if mat.float("_rimV").is_some() { return true; }
    matches!(mat.shader.to_ascii_lowercase().as_str(),
        "koikano/main_clothes_item_glasses"
        | "koikano/hair_main_sun"
        | "koikano/hair_main_sun_front"
        | "shader forge/main_item_emission"
        | "shader forge/main_item_studio_alpha"
        | "shader forge/main_alpha"
        | "shader forge/main_hair"
        | "shader forge/main_hair_front"
        | "shader forge/main_item"
        | "shader forge/main_item_studio"
        | "shader forge/main_opaque"
        | "shader forge/main_opaque2"
        | "shader forge/main_skin"
        | "kkutshair"
        | "kkutshair_tess"
        | "kkuss")
}

/// The game's clothes albedo is a runtime RenderTexture produced by
/// `cf_m_clothesN_create`; Unity's blit writes it vertically flipped relative
/// to the source `MainTex`, and the renderer samples the RT with the mesh UV.
/// Our CPU bake has the source orientation, so flip V to match the game.
/// `already_blit_order`: the meshes `apply_clothes_create_textures` just handed a baked create texture, which comes
/// in blit row order already (`bake_clothes_create_textures`) — flipping those would undo the bake. An empty slice
/// means "none of them", for the callers that assign no baked texture.
pub(crate) fn finalize_clothes_texture(meshes: &mut [ExtractedMesh], already_blit_order: &[bool]) {
    if std::env::var("OK_CLOTH_NOFLIP").is_ok() {
        return;
    }
    // Each mesh's own texture (decode, flip, encode): all at once.
    use rayon::prelude::*;
    let before = flip_counts();
    let diag = std::env::var_os("OK_FLIPDIAG").is_some();
    crate::session::native_parallel_work(|| meshes.par_iter_mut().enumerate().for_each(|(index, m)| {
        if already_blit_order.get(index).copied().unwrap_or(false) { return; }
        if let Some(png) = m.texture_png.take() {
            // OK_FLIPDIAG=1: which meshes still pay a decode+flip+encode now that the baked ones do not, with the
            // texture's size, so the next person can see whether the rest is a family worth another change.
            if diag {
                let n = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]);
                let (w, h) = if png.len() >= 24 && png.starts_with(b"\x89PNG") { (n(16), n(20)) } else { (0, 0) };
                eprintln!("ok-extract: clothes flip mesh '{}' sub={} {}x{} {:.2} MiB shader={}", m.name, m.submesh_index,
                    w, h, png.len() as f64 / 1048576.0, m.mat.as_ref().map(|x| x.shader.as_str()).unwrap_or("-"));
            }
            m.texture_png = Some(flip_runtime_blit_v(png));
        }
    }));
    if std::env::var_os("OK_FLIPDIAG").is_some() {
        let now = flip_counts();
        eprintln!("ok-extract: clothes flip meshes={} asked={} computed={} source={:.1} MiB baked_assigned={}",
            meshes.len(), now.0 - before.0, now.1 - before.1, (now.2 - before.2) as f64 / 1048576.0,
            crate::catalog_textures::BAKED_ASSIGNED.load(std::sync::atomic::Ordering::Relaxed));
        let b = &crate::catalog_textures::BAKE_BRANCH;
        eprintln!("ok-extract: clothes bake branches gpu={} cpu={} passthrough={}",
            b.0.load(std::sync::atomic::Ordering::Relaxed), b.1.load(std::sync::atomic::Ordering::Relaxed),
            b.2.load(std::sync::atomic::Ordering::Relaxed));
    }
}

/// Load the three colour channels' pattern textures (cat 430) for a clothes part.
pub(crate) fn pattern_resolve_matches(r:&crate::card::ResolveInfo,outfit:i32,part:usize,channel:usize,id:i32)->bool {
    let Some(kind)=["Top","Bot","Bra","Shorts","Gloves","Pants","Socks","ShoesInner","ShoesOuter"].get(part) else{return false};
    r.category_no==430 && r.names_card_id(id)
        && r.property==format!("outfit{outfit}.ChaFileClothes.Clothes{kind}Pattern{channel}")
}

pub(crate) fn build_clothes_patterns(
    game_root: &Path,
    vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog,
    card: &CardInfo,
    guid_index: &std::collections::HashMap<String,PathBuf>,
    part: usize,
    ch0: usize,
    head_texs: &[(String, Vec<u8>)],
    body_texs: &[(String, Vec<u8>)],
    outfit: i32,
) -> Vec<ClothesPatternSrc> {
    // `ch0` is the `ColorInfo` index feeding shader channel 1 (`_Color`).
    // `ChaControl.ChangeCustomClothes`: main clothes and sub-kinds A/B use
    // `colorInfo[0]`; sub-kind C (`!main && 2 == kind`) uses `colorInfo[3]`.
    let pats = card.clothes_patterns.get(part);
    let idx = [ch0, 1, 2];
    let mut out = Vec::with_capacity(3);
    for c in 0..3 {
        let (id, color, tiling, offset, rotate) = pats
            .map(|p| {
                let e = &p[idx[c]];
                (e.pattern, e.pattern_color, e.tiling, e.offset, e.rotate)
            })
            .unwrap_or((0, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0], [0.5,0.5], 0.5));
        let mut pattern_sampling=crate::unity::TextureSampling::default();
        let mut gpu=None;
        let png = if id != 0 {
            let mut zip_lists=std::collections::HashMap::new();
            let entry=if let Some(resolve)=card.resolves.iter().find(|r|
                pattern_resolve_matches(r,outfit,part,idx[c],id)) {
                lookup_entry(vanilla,&mut zip_lists,guid_path(guid_index,&resolve.mod_id).map(|p|p.as_path()),
                    &resolve.mod_id,430,resolve.slot,resolve.local_slot)
            }else{vanilla.get(430,id).or_else(||mod_catalog.get(430,id)).cloned()};
            entry.and_then(|entry| {
                // ChangeCustomClothes uses MainTexAB, independently of MainAB.
                let ab=entry.info("MainTexAB");let name=entry.info("MainTex");
                if ab.is_empty() || ab=="0" || name.is_empty() || name=="0" {return None;}
                pattern_sampling=named_texture_sampling(game_root,&entry,&ab,&[&name]).unwrap_or_default();
                gpu=named_texture_gpu(game_root,&entry,&ab,&name);
                let name=if character_hi_poly(){name}else{format!("{name}_low")};
                png_from_bundle(game_root,&ab,entry.extra.get("__zip").map(|p|p.as_str()),
                    &[name.as_str()],head_texs,body_texs)
            })
            .and_then(|b| crate::teximg::load_from_memory(&b).ok())
            .map(|i| i.to_rgba8())
        } else {
            None
        };
        if std::env::var("OK_PATDIAG").is_ok() && id != 0 {
            eprintln!(
                "ok-extract: clothes pattern part={part} ch={c} id={id} tiling={tiling:?} loaded={}",
                png.is_some()
            );
        }
        out.push(ClothesPatternSrc { png, gpu, color, tiling, offset, rotate, sampling:pattern_sampling });
    }
    out
}

/// Studio item patterns (OIItemInfo patterns: the character list's mt_pattern, category 430, as clothes patterns):
/// (id, name) of every pattern, from `root` (a game root, or the OK base library replaying one).
pub fn studio_patterns(root: &Path) -> Vec<(i32, String)> {
    let vanilla = load_characustom_dir(&root.join("abdata/list/characustom"));
    let mut out: Vec<(i32, String)> = vanilla.entries().filter(|e| e.category_no == 430 && e.id > 0).map(|e| (e.id, e.name.clone())).collect();
    out.sort();
    out
}

/// A Studio item pattern's mask texture as PNG. Studio takes the list's thumbnail without its "thumb/" folder and
/// "thumb_" prefix (OCIItem.SetPatternTex); MainTexAB / MainTex (clothes patterns) when that gives nothing.
pub fn studio_pattern_png(root: &Path, id: i32) -> Option<Vec<u8>> {
    let vanilla = load_characustom_dir(&root.join("abdata/list/characustom"));
    let entry = vanilla.get(430, id)?.clone();
    let zip = entry.extra.get("__zip").map(|p| p.as_str());
    let usable = |s: &str| !s.is_empty() && s != "0";
    let (thumb_ab, thumb) = (entry.info("ThumbAB").replace("thumb/", ""), entry.info("ThumbTex").replace("thumb_", ""));
    if usable(&thumb_ab) && usable(&thumb) {
        if let Some(png) = png_from_bundle(root, &thumb_ab, zip, &[thumb.as_str()], &[], &[]) { return Some(png); }
    }
    let (ab, name) = (entry.info("MainTexAB"), entry.info("MainTex"));
    if !usable(&ab) || !usable(&name) { return None; }
    png_from_bundle(root, &ab, zip, &[name.as_str()], &[], &[])
}

/// Load the `OverBodyMask` of a clothes list entry (its own `OverBodyMaskAB`
/// bundle), matching `ChaControl.LoadAlphaMaskTexture(..., type 0)`.
pub(crate) fn load_over_clothes_mask(game_root: &Path, e: &ListEntry, key: &str) -> Option<Vec<u8>> {
    let name = e.info(key);
    let ab = e.info(&format!("{key}AB"));
    if name.is_empty() || name == "0" || ab.is_empty() || ab == "0" {
        return None;
    }
    let low = format!("{name}_low");
    let names: Vec<&str> = if character_hi_poly() { vec![&name] } else { vec![&low, &name] };
    // LoadAlphaMaskTexture is AssetBundle.LoadAsset<Texture2D>(name): an exact name or nothing. A ranked (prefix)
    // match would take another texture of the bundle as the mask (C077: a top whose OverBodyMask names its own prefab
    // drew its albedo as the body's mask and cut her legs away, where the game has no mask at all).
    let exact = |bytes: &[u8]| names.iter().find_map(|n| crate::unity::exact_png_from_ref(bytes, n));
    // Mod bundles live inside the zipmod, not on disk; use the entry's source zip.
    let zip = e.extra.get("__zip").map(String::as_str);
    if let Some(zip) = zip {
        if let Some(bytes) = crate::mods::zipmod_bundle_named(Path::new(zip), &ab) {
            if let Some(b) = exact(&bytes[..]) {
                return Some(b);
            }
        }
    }
    // Sideloader serves one abdata from every zipmod: the mask bundle may come from another mod than the item (a
    // sweater whose masks ship in a shared pack), or the mask be a png it overrides. `--mask-report` found these missed.
    if let Some(b) = sideloader_png(zip, game_root, &ab, &names) {
        return Some(b);
    }
    if let Some(b) = crate::mods::override_bundle(&game_root.join("mods"), &ab).and_then(|b| exact(&b)) {
        return Some(b);
    }
    let found = if ab.is_empty() || ab == "0" { None }
        else { crate::gamefs::read(&game_root.join("abdata").join(&ab)).ok().and_then(|b| exact(&b)) };
    if found.is_none() {
        // Why, not just "not found": a card's zipmod is served from what the base library converted of it, and an
        // archive whose mask bundle it never converted has no bytes here at all -- `chara/mt_mask_body_usa.unity3d`
        // of `[Creamstar] US Military Equipment v3` is in the archive and in the mods index, while converted.tsv
        // holds only that archive's three mesh bundles, so the mask silently went missing while the same open with
        // the game installed finds it (2026-11-25). Name which of the two it is.
        let why = if crate::gamefs::state_active() && crate::gamefs::fallback_installation().is_none() {
            " -- the base library has no content for that bundle and no game is installed here (convert that archive \
             again: ok-extract <game> --oklib convert <library> 8 <archive file name>)"
        } else { "" };
        eprintln!("ok-extract: {key} {name} not found in {ab}{why} (zip={:?})", e.extra.get("__zip"));
    }
    found
}

/// `--mask-report`: every clothes mask a card's outfits ask for (OverBodyMask, OverBraMask, OverInnerMask) and where
/// it can be found, one line each. `ok`: the extraction finds it. `ours`: it exists (a Sideloader png, or the bundle in
/// another zipmod) but the extraction does not look there, which is ours to fix. `mod`: no source has it (the mod ships
/// without it; the game cannot load it either). `none`: the item asks for no mask.
pub fn mask_report(game_root: &Path, card_path: &Path) -> Result<Vec<String>, String> {
    let bytes = std::fs::read(card_path).map_err(|e| format!("read {}: {e}", card_path.display()))?;
    let count = crate::card::parse_card_bytes_mode(&bytes, 0, false).map(|c| c.coordinate_count).unwrap_or(1).max(1);
    let vanilla = load_characustom_dir(&game_root.join("abdata/list/characustom"));
    let mods_dir = game_root.join("mods");
    let mod_catalog = crate::list::load_mods_catalog_shared(&mods_dir);
    let mut rows = Vec::new();
    for outfit in 0..count as i32 {
        let card = parse_card_outfit(card_path, outfit).map_err(|e| format!("parse {} outfit {outfit}: {e}", card_path.display()))?;
        let wanted: std::collections::HashSet<String> = card.resolves.iter().map(|r| r.mod_id.clone()).collect();
        let guids = if wanted.is_empty() { Default::default() } else { crate::mods::find_guids(&mods_dir, Some(&wanted)) };
        for key in ["OverBodyMask", "OverBraMask", "OverInnerMask"] {
            let kind = match key { "OverBodyMask" => "BodyMask", "OverBraMask" => "BraMask", _ => "InnerMask" };
            let Some(entry) = active_clothes_mask_entry(&card, &vanilla, &mod_catalog, &guids, outfit, key) else {
                // **A silent skip and an unchecked outfit look the same in the report.** Nine of the twelve KK
                // reference cards are topless (top id 0 on both sides), so their mask report printed nothing at
                // all and the reader had to guess whether the outfit wears no garment or was never examined --
                // the coordinator lined up two candidates over those nine zeroes before that was clear.
                // (Rode along with this commit per Docs/PENDING_ONE_LINE_CHANGES.md: the builds were paid for.)
                rows.push(format!("none {} outfit {outfit} {key}: no garment selected",
                    card_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                continue;
            };
            let (name, ab) = (entry.info(key), entry.info(&format!("{key}AB")));
            let item = format!("{} outfit {outfit} {key}", card_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            if card.clothes_masks.contains_key(&(outfit, kind.to_string())) { rows.push(format!("ok   {item}: in the card")); continue; }
            if name.is_empty() || name == "0" || ab.is_empty() || ab == "0" { rows.push(format!("none {item}")); continue; }
            let low = format!("{name}_low");
            let names: Vec<&str> = if character_hi_poly() { vec![&name] } else { vec![&low, &name] };
            let zip = entry.extra.get("__zip").map(String::as_str);
            // The extraction now searches every source below too; a source it still misses would be "ours".
            let source = if load_over_clothes_mask(game_root, &entry, key).is_some() { Some(("ok  ", "found")) }
                else if sideloader_png(zip, game_root, &ab, &names).is_some() { Some(("ours", "Sideloader png")) }
                else if crate::mods::override_bundle(&mods_dir, &ab).is_some_and(|b| names.iter().any(|n| crate::unity::exact_png_from_ref(&b, n).is_some())) { Some(("ours", "bundle in another zipmod")) }
                // Only another texture whose name starts the same: the game's exact lookup loads no mask (an extraction
                // before exact matching drew that texture as the mask).
                else if zip.and_then(|z| crate::mods::zipmod_bundle_named(Path::new(z), &ab)).and_then(|b| crate::unity::named_png_from_bytes(b, &names))
                    .or_else(|| crate::mods::override_bundle(&mods_dir, &ab).and_then(|b| crate::unity::named_png_from_bytes(b, &names))).is_some() {
                    Some(("near", "no texture of that exact name; the game loads none, only a texture of a similar name is there"))
                }
                else { None };
            rows.push(match source {
                Some((tag, what)) => format!("{tag} {item}: {name} in {ab} ({what})"),
                None => format!("mod  {item}: {name} in {ab} found nowhere (zip={})", zip.unwrap_or("-")),
            });
        }
    }
    Ok(rows)
}

pub(crate) fn set_material_color(mesh: &mut ExtractedMesh, property: &str, value: [f32; 4]) {
    if let Some(mat) = mesh.mat.as_mut() {
        mat.colors.retain(|name, _| !name.eq_ignore_ascii_case(property));
        mat.colors.insert(property.to_string(), value);
    }
}

// ChaControl.ChangeSettingLip/EyeShadow and ChangeHohoAkaRate operate on
// matDraw after CreateFaceTexture. MaterialEditor then overrides that material.
pub(crate) fn apply_native_face_overlays(game: &Path, vanilla: &ChaListCatalog, mods: &ChaListCatalog,
    card: &CardInfo, guid_index: &std::collections::HashMap<String, PathBuf>, outfit: i32,
    mesh: &mut ExtractedMesh) {
    let is_skin = |s: &str| matches!(s.to_ascii_lowercase().as_str(), "koikano/main_skin" | "shader forge/main_skin" | "kkuss" | "kkussalpha" | "kkuts" | "kkuts_tess" | "kkutsalpha" | "kkutsalpha_tess" | "xukmi/skinplus");
    if !mesh.mat.as_ref().is_some_and(|m| is_skin(&m.shader)
        || card.me_shader.get(&(4, 0, 0, crate::card::me_mat_key(&m.name))).is_some_and(|(target, _)| is_skin(target))) {return;}
    let mut hoho=mesh.mat.as_ref().and_then(|m|m.color("_overcolor2")).unwrap_or([1.;4]);
    hoho[3]=0.2*card.hoho_aka_rate.clamp(0.,1.);
    if crate::gamefs::read_to_string(game.join("UserData/config/system.xml")).ok()
        .is_some_and(|s|s.contains("<hohoAka>false</hohoAka>")) {hoho[3]=0.;}
    for (slot,color) in [("_overcolor1",card.lip_color),("_overcolor2",hoho),("_overcolor3",card.eyeshadow_color)] {
        let value=me_material_color(Some(&card.me_color),outfit,"head",None,mesh,slot.trim_start_matches('_')).unwrap_or(color);
        set_material_color(mesh,slot,value);
    }
    // This existing prefab texture is authored Texture2D data. Unlike the
    // catalog display helper it has not crossed the runtime PNG row boundary.
    if let Some(png)=mesh.shader_extra_textures.remove("_overtex2") {
        mesh.shader_extra_textures.insert("_overtex2".into(),flip_png_v(&png).unwrap_or(png));
    }
    for (slot,category,id,key) in [("_overtex1",403,card.lip_id,"LipTex"),("_overtex3",401,card.eyeshadow_id,"EyeshadowTex")] {
        mesh.shader_extra_textures.remove(slot);mesh.runtime_textures.remove(slot);
        if let Some((png,settings))=load_catalog_display_texture(game,vanilla,mods,Some(card),guid_index,category,id,key) {
            mesh.shader_extra_textures.insert(slot.into(),png);
            if let Some(settings)=settings {mesh.runtime_textures.insert(slot.into(),settings);}
        }
    }
    for slot in ["_overtex1","_overtex2","_overtex3"] {
        if let Some(png)=me_texture(Some(&card.me_tex),outfit,"head",None,mesh,slot.trim_start_matches('_')).map(|p|p.to_vec()) {
            mesh.shader_extra_textures.insert(slot.into(),png);mark_material_editor_texture(mesh,slot);
        }
    }
}

pub(crate) fn load_over_body_mask(game_root: &Path, e: &ListEntry) -> Option<Vec<u8>> {
    load_over_clothes_mask(game_root, e, "OverBodyMask")
}

/// `ChangeClothesTopPartsAsync` assigns the subpart A mask to the bra and
/// subpart B mask to the inner renderer. Both are loaded from the equipped
/// list entry, not the underlying bra/inner material's prefab texture.
pub(crate) fn active_clothes_mask_entry(
    card: &CardInfo, vanilla: &ChaListCatalog, mod_catalog: &ChaListCatalog,
    guid_index: &std::collections::HashMap<String,PathBuf>, outfit: i32, key: &str,
) -> Option<ListEntry> {
    let selected=select_card_clothes(card,outfit,vanilla,mod_catalog,guid_index);
    let top=selected.first()?.as_ref()?;
    let top_type=top.0.info("Kind").parse().unwrap_or(0);
    let subparts=select_card_top_subparts(card,outfit,top_type,vanilla,mod_catalog,guid_index);
    let sub_index=if key=="OverInnerMask" {1}else{0};
    Some(subparts.get(sub_index).and_then(Option::as_ref)
        .map(|(_,entry,_,_)|entry).unwrap_or(&top.0).clone())
}

pub(crate) fn over_layer_mask_png(
    game_root: &Path, card: &CardInfo, vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog, guid_index: &std::collections::HashMap<String,PathBuf>,
    outfit: i32, key: &str,
) -> Option<Vec<u8>> {let _spot=crate::profile::spot("over_layer_mask_png");
    // The card's outfit decides it (not the garment states): once per view, card, outfit and mask.
    crate::view_memo(format!("over_layer_mask|{:016x}|{outfit}|{key}", card.source_digest),
        || crate::early_pictures::mask(key, card, outfit)
            .unwrap_or_else(|| over_layer_mask_png_now(game_root, card, vanilla, mod_catalog, guid_index, outfit, key)))
}
pub(crate) fn over_layer_mask_png_now(
    game_root: &Path, card: &CardInfo, vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog, guid_index: &std::collections::HashMap<String,PathBuf>,
    outfit: i32, key: &str,
) -> Option<Vec<u8>> {
    // ChangeClothesTop loads its list mask first. Only Kind 1/2 loads SubA/B
    // afterwards, replacing that mask. IDs/resolves retained from another
    // style do not load subparts, even when their ID zero is a valid item.
    let entry=active_clothes_mask_entry(card,vanilla,mod_catalog,guid_index,outfit,key)?;
    let mask_kind=match key {"OverBodyMask"=>"BodyMask","OverBraMask"=>"BraMask","OverInnerMask"=>"InnerMask",_=>""};
    if let Some(png)=card.clothes_masks.get(&(outfit,mask_kind.to_string())) {return flip_png_v(png);}
    load_over_clothes_mask(game_root,&entry,key)
}

/// ChaFileDefine.alphaState toggles the two _AlphaMask channels. Clothes
/// combine them with MainTex.a; Koikano/main_skin clips the channels alone.
pub(crate) fn clothes_alpha_state(top_state: u8) -> [bool; 2] {
    // ChaFileDefine.alphaState[state, 0..2], used by ChangeAlphaMask.
    match top_state {
        0 => [true, true],
        1 | 2 => [false, true],
        _ => [false, false],
    }
}

pub(crate) fn apply_native_clothes_over_mask(mesh: &mut ExtractedMesh, mask: &[u8],
    v_scale: f32, v_offset: f32, enabled: [bool; 2]) {
    // Catalog textures are Unity bottom-origin; native shader PNG bindings
    // use top-origin rows, matching the existing CPU mask sampling contract.
    mesh.alpha_mask_png = flip_png_v(mask);
    mesh.runtime_textures.remove("_AlphaMask");
    if let Some(mat) = mesh.mat.as_mut() {
        for (key, value) in [("_AlphaMask_ST_x", 1.), ("_AlphaMask_ST_y", v_scale),
            ("_AlphaMask_ST_z", 0.), ("_AlphaMask_ST_w", v_offset),
            ("_alpha_a", if enabled[0] {1.} else {0.}),
            ("_alpha_b", if enabled[1] {1.} else {0.})] {
            mat.floats.retain(|name, _| !name.eq_ignore_ascii_case(key));
            mat.floats.insert(key.into(), value);
        }
    }
}

#[test]
pub(crate) fn native_clothes_dynamic_mask_matches_cpu_rows_and_keeps_main_texture() {
    let mut mask = image::RgbaImage::new(2, 2);
    mask.put_pixel(0,0,image::Rgba([0,255,255,255]));
    mask.put_pixel(1,0,image::Rgba([255,0,255,255]));
    mask.put_pixel(0,1,image::Rgba([255,255,255,255]));
    mask.put_pixel(1,1,image::Rgba([128,255,255,255]));
    let mask = encode_png(&mask).unwrap();
    let main = crate::unity::solid_png([1.;4],2,2).unwrap();
    for state in 0..4 {
        let flags=clothes_alpha_state(state);
        let mut mesh=ExtractedMesh {mat:Some(crate::unity::MeshMaterial {
            shader:"Shader Forge/main_opaque".into(),..Default::default()}),
            texture_png:Some(main.clone()),..Default::default()};
        apply_native_clothes_over_mask(&mut mesh,&mask,1.,0.,flags);
        let part=crate::session::SessionPart::from_mesh("clothes_top",&mesh,"masked",true);
        assert_eq!(part.shader_textures["_MainTex"],main);
        assert_eq!(part.alpha_mask_st,[1.,1.,0.,0.]);
        let native=crate::teximg::load_from_memory(&part.shader_textures["_AlphaMask"]).unwrap().into_rgba8();
        let cpu=crate::teximg::load_from_memory(&apply_clothes_over_mask(&main,&mask,1.,0.,flags).unwrap()).unwrap().into_rgba8();
        for (a,b) in native.pixels().zip(cpu.pixels()) {
            assert_eq!(masked_alpha(255,[a[0],a[1]],flags),b[3]);
        }
        let mat=part.source_material.unwrap();
        assert_eq!(mat.float("_alpha_a"),Some(if flags[0] {1.}else{0.}));
        assert_eq!(mat.float("_alpha_b"),Some(if flags[1] {1.}else{0.}));
    }
}

pub(crate) fn masked_alpha(alpha: u8, mask: [u8; 2], enabled: [bool; 2]) -> u8 {
    let red = if enabled[0] { mask[0] } else { 255 };
    let green = if enabled[1] { mask[1] } else { 255 };
    alpha.min(red).min(green)
}

pub(crate) fn apply_clothes_over_mask(png: &[u8], mask_png: &[u8], v_scale: f32, v_offset: f32, enabled: [bool; 2]) -> Option<Vec<u8>> {
    let mut parameters=Vec::with_capacity(mask_png.len()+10);
    parameters.extend_from_slice(&v_scale.to_le_bytes());parameters.extend_from_slice(&v_offset.to_le_bytes());
    parameters.extend([enabled[0] as u8,enabled[1] as u8]);parameters.extend_from_slice(mask_png);
    png_transform_cache::transform("clothes_over_mask_v1",png,&parameters,||apply_clothes_over_mask_uncached(png,mask_png,v_scale,v_offset,enabled))
}
pub(crate) fn apply_clothes_over_mask_uncached(png: &[u8], mask_png: &[u8], v_scale: f32, v_offset: f32, enabled: [bool; 2]) -> Option<Vec<u8>> {
    let mut main = crate::teximg::load_from_memory(png).ok()?.into_rgba8();
    let mask = crate::teximg::load_from_memory(mask_png).ok()?.into_rgba8();
    let (w,h) = main.dimensions();
    let (mw,mh) = mask.dimensions();
    if w == 0 || h == 0 || mw == 0 || mh == 0 { return None; }
    for y in 0..h {
        let v = ((y as f32 + 0.5) / h as f32 * v_scale + v_offset).rem_euclid(1.0);
        let my = ((1.0 - v) * mh as f32).floor().min((mh-1) as f32) as u32;
        for x in 0..w {
            let mx = (x as u64 * mw as u64 / w as u64) as u32;
            let m = mask.get_pixel(mx.min(mw-1),my).0;
            let p = main.get_pixel_mut(x,y);
            p[3] = masked_alpha(p[3], [m[0], m[1]], enabled);
        }
    }
    encode_png(&main)
}

/// Shader Forge/main_hair and main_hair_front discard when
/// `_MainTex.a * _AlphaMask.r < 0.5`. Material Editor can supply the mask even
/// when the prefab material's `_AlphaMask` slot is empty. Both decoded PNGs
/// use the same top-origin row convention, so combine corresponding texels.
pub(crate) fn apply_hair_alpha_mask(png: &[u8], mask_png: &[u8]) -> Option<Vec<u8>> {let _spot=crate::profile::spot("apply_hair_alpha_mask");
    png_transform_cache::transform("hair_alpha_mask_v1",png,mask_png,||apply_hair_alpha_mask_uncached(png,mask_png))
}
pub(crate) fn apply_hair_alpha_mask_uncached(png: &[u8], mask_png: &[u8]) -> Option<Vec<u8>> {
    let mut main = crate::teximg::load_from_memory(png).ok()?.into_rgba8();
    let mask = crate::teximg::load_from_memory(mask_png).ok()?.into_rgba8();
    let (w, h) = main.dimensions();
    let (mw, mh) = mask.dimensions();
    if w == 0 || h == 0 || mw == 0 || mh == 0 { return None; }
    for y in 0..h {
        let my = (y as u64 * mh as u64 / h as u64).min((mh - 1) as u64) as u32;
        for x in 0..w {
            let mx = (x as u64 * mw as u64 / w as u64).min((mw - 1) as u64) as u32;
            let alpha = &mut main.get_pixel_mut(x, y)[3];
            *alpha = ((*alpha as u16 * mask.get_pixel(mx, my)[0] as u16 + 127) / 255) as u8;
        }
    }
    encode_png(&main)
}

/// Body `_AlphaMask` texture supplied by the equipped top / inner sub-clothes
/// (`ChaControl.cs:5968/6245/9444`). Port of StudioEditor `KoikatsuBodyMaskBake`:
///   body.a *= lerp(1, mask.r, chR) * lerp(1, mask.g, chG)  with chR=chG=1.
pub(crate) fn over_body_mask_png(
    game_root: &Path, card: &CardInfo, vanilla: &ChaListCatalog,
    mod_catalog: &ChaListCatalog, guid_index: &std::collections::HashMap<String,PathBuf>,
    outfit: i32,
) -> Option<Vec<u8>> {
    over_layer_mask_png(game_root,card,vanilla,mod_catalog,guid_index,outfit,"OverBodyMask")
}

/// ChaControl's alpha_a/alpha_b are binary outfit-state switches. Whiten
/// disabled channels, then let the GPU sample and min the two channels at the
/// body's authored UV, matching Koikano/main_skin t0 and avoiding a MainTex
/// alpha bake that a later Material Editor override can erase.
/// The face's draw blend: "masked" when its _AlphaMask (with the material's _alpha_a/_alpha_b) can clip anything.
pub(crate) fn face_alpha_blend(mesh: &mut ExtractedMesh) -> &'static str {
    if let Some(s) = mesh.mat.as_ref().map(|m| m.shader.to_ascii_lowercase()) {
        if matches!(s.as_str(), "kkutsalpha" | "kkutsalpha_tess" | "kkuts" | "kkuts_tess" | "kkussalpha" | "kkuss") {
            if let Some(mask) = mesh.alpha_mask_png.take() {
                let enabled = ["_alpha_a", "_alpha_b"].map(|key| mesh.mat.as_ref().and_then(|m| m.float(key)).unwrap_or(1.0) != 0.0);
                mesh.alpha_mask_png = if enabled == [false, false] { None } else { body_mask_for_alpha_state(&mask, enabled) };
            }
            return if s.starts_with("kkutsalpha") || s == "kkussalpha" { "translucent" } else { "masked" };
        }
    }
    let Some(mask) = mesh.alpha_mask_png.take() else { return "opaque" };
    let enabled = ["_alpha_a", "_alpha_b"].map(|key| mesh.mat.as_ref().and_then(|m| m.float(key)).unwrap_or(1.0) != 0.0);
    mesh.alpha_mask_png = if enabled == [false, false] { None } else { body_mask_for_alpha_state(&mask, enabled) };
    if mesh.alpha_mask_png.is_some() { "masked" } else { "opaque" }
}

pub(crate) fn body_mask_for_alpha_state(mask_png: &[u8], enabled: [bool; 2]) -> Option<Vec<u8>> {
    if enabled == [true, true] { return Some(mask_png.to_vec()); }
    png_transform_cache::transform("body_alpha_state_v1",mask_png,&[enabled[0] as u8,enabled[1] as u8],||body_mask_for_alpha_state_uncached(mask_png,enabled))
}
pub(crate) fn body_mask_for_alpha_state_uncached(mask_png: &[u8], enabled: [bool; 2]) -> Option<Vec<u8>> {
    if enabled == [true, true] { return Some(mask_png.to_vec()); }
    let mut mask = crate::teximg::load_from_memory(mask_png).ok()?.into_rgba8();
    for pixel in mask.pixels_mut() {
        if !enabled[0] { pixel[0] = 255; }
        if !enabled[1] { pixel[1] = 255; }
    }
    encode_png(&mask)
}

/// KSOX skin overlay for (outfit, kind); mirrors `KoikatsuSkinOverlayData.TryGetTexture`
/// (use the outfit's coordinate, else coordinate 0, else the first).
pub(crate) fn ksox_overlay_png(card: &CardInfo, outfit: i32, kind: i32) -> Option<Vec<u8>> {
    let coord = ksox_overlay_coordinate(card, outfit, kind)?;
    let png = card.ksox.get(&(coord, kind)).cloned()?;
    // **This path had no log line at all, and that silence was read as "we do not apply KSOX".** There are
    // nine call sites (body/face over and under, four eye slots); one line here covers every one of them, and
    // it carries the overlay's own size because the size is what decides whether the composite loses detail --
    // `composite_overlay_space_uncached` prints the other half, the rate the composite actually ran at.
    // 2026-12-12: the B line inferred "not read" from a log that contained no such line; a silence with no
    // speaker is not evidence either way (ERROR_LOG, same day).
    let size = if png.len() >= 24 && &png[1..4] == b"PNG" {
        let n = |o: usize| u32::from_be_bytes([png[o], png[o + 1], png[o + 2], png[o + 3]]);
        format!("{}x{}", n(16), n(20))
    } else { "?x?".to_owned() };
    crate::profile::line(format!(
        "ok-extract: KSOX-READ type={kind} coord={coord} outfit={outfit} size={size} bytes={}", png.len()));
    Some(png)
}

/// The coordinate whose overlay of this kind `ksox_overlay_png` gives (None: no overlay).
pub(crate) fn ksox_overlay_coordinate(card: &CardInfo, outfit: i32, kind: i32) -> Option<i32> {
    if card.ksox.is_empty() {
        return None;
    }
    let has = |c: i32| card.ksox.keys().any(|(cc, _)| *cc == c);
    let coord = if has(outfit) {
        outfit
    } else if has(0) {
        0
    } else {
        card.ksox.keys().next().map(|(c, _)| *c)?
    };
    card.ksox.contains_key(&(coord, kind)).then_some(coord)
}

pub(crate) fn sample_rgba_clamped(image:&image::RgbaImage,u:f32,v:f32)->[f32;4] {
    sample_rgba_clamped_space(image,u,v,false)
}
pub(crate) fn sample_rgba_clamped_space(image:&image::RgbaImage,u:f32,v:f32,linear:bool)->[f32;4] {
    static TRANSFER:std::sync::OnceLock<[f32;256]>=std::sync::OnceLock::new();
    let transfer=TRANSFER.get_or_init(||std::array::from_fn(|i|srgb_channel_to_linear(i as f32/255.0)));
    let (width,height)=image.dimensions();let x=u*width as f32-0.5;let y=v*height as f32-0.5;
    let x0=x.floor();let y0=y.floor();let fx=x-x0;let fy=y-y0;
    let pixel=|x:f32,y:f32| image.get_pixel(x.clamp(0.,(width-1) as f32) as u32,y.clamp(0.,(height-1) as f32) as u32).0;
    let a=pixel(x0,y0);let b=pixel(x0+1.,y0);let c=pixel(x0,y0+1.);let d=pixel(x0+1.,y0+1.);
    std::array::from_fn(|i| {
        let channel=|p:[u8;4]| {let v=p[i] as f32/255.0;if linear&&i<3 {transfer[p[i] as usize]}else{v}};
        lerp_f(lerp_f(channel(a),channel(b),fx),lerp_f(channel(c),channel(d),fx),fy)
    })
}

/// KSOX PS lerps RGB in linear space and emits max(base.a, overlay.a).
/// Its SrcAlpha/OneMinusSrcAlpha pass blends back over the existing RT.
/// KSOX face/body/eye hooks all use this same composite material and pass.
pub(crate) fn composite_overlay(base:&[u8],overlay:&[u8])->Option<Vec<u8>> {
    composite_overlay_space(base,overlay,true,true)
}

/// KSOX's own configuration file, which states the canvas rule this module follows.
pub(crate) const KSOX_CONFIG: &str = "BepInEx/config/KSOX.cfg";

/// Which of KSOX's overlays takes the place of a line's own texture: 20 the eyebrow's, 30 the upper eye line's (its first
/// material, not the shadow). The other lines have none (`KoiSkinOverlayX.Hooks.ChangeTextureHook`).
pub(crate) fn ksox_line_kind(part: &str) -> Option<i32> {
    let name = part.to_ascii_lowercase();
    if name.contains("mayuge") { Some(20) }
    else if name.contains("eyeline") && !name.contains("low") && !name.contains("down") && !name.ends_with("_kage") { Some(30) } else { None }
}
/// Such an overlay as it is drawn: on an empty picture of the size of the texture it replaces (None: 512), larger if the
/// setting lets it (`ApplyEyeUnderlays`, `GetOutputSize`: both sides by the same factor). The card's colour comes after.
pub(crate) fn ksox_line_picture(over: &image::RgbaImage, replaces: Option<(u32, u32)>, limit: u32) -> Option<image::RgbaImage> {
    let (w, h) = replaces.filter(|(w, h)| *w > 0 && *h > 0).unwrap_or((512, 512));
    let grow = (over.width() as f32 / w as f32).max(over.height() as f32 / h as f32).clamp(1., limit as f32)
        .min((our_canvas_cap() as f32 / w.max(h) as f32).max(1.));
    let mut drawn = image::RgbaImage::new((w as f32 * grow).round() as u32, (h as f32 * grow).round() as u32);
    composite_overlay_rgba_at(&mut drawn, over, true, true, 1)?;
    Some(drawn)
}

/// **How much larger than the base the composite may get, in the plugin's own words.**
///
/// `KSOX.cfg` documents `Texture size limit` itself: "If an overlay has a higher resolution than the base
/// image, allow the finished texture to be this much larger than the base image size. Original will force the
/// same resolution as the original texture, OriginalX2 will allow sizes up to twice as large", with
/// `Acceptable values: Original, OriginalX2, Unlimited` and `Default value: OriginalX2`. So the rule needed no
/// experiment -- the file on the machine spells it out, and that is worth remembering before designing one.
///
/// **An absent file still means 2, not 1.** `OriginalX2` is the plugin's own default, so a player who
/// installed KSOX and never touched the setting is on 2; falling back to 1 would quietly give the smaller
/// canvas to exactly the common case.
pub(crate) fn ksox_size_limit_mult(text: Option<&str>) -> u32 {
    let Some(text) = text else { return 2 };
    // Twin of `mods::uncensor_config_value`, except KSOX writes its keys under `[General]`. Kept here rather
    // than shared because that function lives in a file another line is actively changing.
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') { section = &line[1..line.len() - 1]; continue }
        if !section.eq_ignore_ascii_case("General") || line.starts_with('#') || line.is_empty() { continue }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("Texture size limit") {
                return match value.trim().to_ascii_lowercase().as_str() {
                    "original" => 1,
                    "unlimited" => u32::MAX,
                    _ => 2,
                };
            }
        }
    }
    2
}

/// The configuration of the installation being opened, or the one an OK card recorded.
///
/// Shaped after `mods::uncensor_config_text`: an installation answers from its own file, an OK card from the
/// bytes it carries, and an original card from wherever it is opened, recorded into the card being made. That
/// last step is why `KSOX_CONFIG` has to be in `gamefs::INSTALLATION_SETTINGS`: a setting that decides the
/// canvas but does not travel with the card would make the same card render at two sizes on two machines.
fn ksox_config_text() -> Option<String> {
    // (Asked of the library's root, which is what a card's records are keyed by: asked of the installation's, nothing was
    // ever recorded, nor what a card had recorded read: every OK card opened at the default, 2026-12-23.)
    let own = crate::oklib::active_dir().map(|dir| dir.join(KSOX_CONFIG));
    let bytes = own.as_ref().and_then(|own| crate::gamefs::overlay_bytes(own))
        .or_else(|| std::fs::read(crate::gamefs::settings_installation()?.join(KSOX_CONFIG)).ok())?;
    if let Some(own) = &own { crate::gamefs::record_overlay_bytes(own, &bytes); }
    String::from_utf8(bytes).ok()
}

/// Our own ceiling on the canvas, which is not the game's rule and is reported when it bites.
///
/// `Unlimited` with a 1024 base and a 4096 overlay is a 4096 canvas: 64 MB of RGBA for one face, on a target
/// machine of 16 GB RAM and 8 GB VRAM with ten characters in the street scene. So the game's rule is followed
/// up to this, and past it we clamp and say so -- being faithful and being runnable are two different things,
/// and saying "we clamped" is the honest half of choosing the second.
/// **Our own ceiling on the composite canvas, which defaults to the cap downstream of us.**
///
/// A cap must never sit above the next cap down: the renderer halves every runtime texture above
/// `OKRuntimeTextureMaxDimension` (1024, `KKRuntimeMaterial.h`), so a 2048 composite is computed, allocated,
/// and then resized straight back -- CPU time and a peak allocation for pixels nothing can show. Measured on
/// 2026-12-12: with the renderer's cap raised to 2048 the faces really arrive at 2048, and the picture is
/// identical to the decimal place (eye and mouth `mean|dx|`, and c12's lower lip line value for value), so
/// nothing was lost by the halving -- the cost was pure. `OK_RUNTIME_TEXTURE_MAX` is how that cap is raised
/// (it accepts 2048 or 4096), so reading the same variable keeps the two layers in step from one knob, and a
/// scene or launcher that raises one raises both. `OK_OVERLAY_CANVAS_CAP` still overrides, for an arm that
/// wants to measure the composite alone.
fn our_canvas_cap() -> u32 {
    if let Some(v) = std::env::var("OK_OVERLAY_CANVAS_CAP").ok().and_then(|v| v.parse().ok()) {
        return v;
    }
    match std::env::var("OK_RUNTIME_TEXTURE_MAX").ok().and_then(|v| v.parse().ok()) {
        Some(n @ (2048 | 4096)) => n,
        _ => 1024, // OKRuntimeTextureMaxDimension
    }
}

/// The two numbers the canvas depends on, for callers that memoise a composite and therefore have to key on
/// them. Every layer that remembers a composed texture needs both: the OK card's settings list, the transform
/// cache's key, and any in-process memo (2026-12-12 -- the third was missed until it was asked for by name).
pub(crate) fn canvas_cap_active() -> u32 { our_canvas_cap() }
/// The setting is the installation's, or the card's own, which only an open sees: what is composed again after it
/// (live_face.rs) hands the one that open had to the `_at` functions below. **An argument, not a value left on the thread**:
/// a thread that waits in a parallel loop takes up another's work, and an open's iris was drawn with the limit of the
/// overlay whose loop it was waiting in (C012, once in 72 opens, 2026-12-23).
pub(crate) fn ksox_size_limit_mult_active() -> u32 { ksox_size_limit_mult(ksox_config_text().as_deref()) }

/// **The canvas the composite runs on: the game's rule first, then our ceiling.**
///
/// The game's rule, from the cfg above: grow to the overlay when it is finer, but never past `base * mult`.
/// Then our own cap, which can never take the canvas below the base -- shrinking the base would throw away
/// what the card actually carries, which is a different defect from the one this solves.
///
/// Returns the canvas and whether our cap (not the game's rule) decided it, so the caller can report that.
pub(crate) fn overlay_canvas(base: (u32, u32), over: (u32, u32), mult: u32, cap: u32) -> ((u32, u32), bool) {
    let grow = |b: u32, o: u32| {
        let limit = b.saturating_mul(mult);
        o.max(b).min(limit)
    };
    let (w, h) = (grow(base.0, over.0), grow(base.1, over.1));
    let ceiling = |b: u32| cap.max(b);
    let (cw, ch) = (w.min(ceiling(base.0)), h.min(ceiling(base.1)));
    ((cw, ch), (cw, ch) != (w, h))
}

pub(crate) fn composite_overlay_space(base:&[u8],overlay:&[u8],base_srgb:bool,output_srgb:bool)->Option<Vec<u8>> {
    composite_overlay_space_at(base,overlay,base_srgb,output_srgb,ksox_size_limit_mult_active())
}
pub(crate) fn composite_overlay_space_at(base:&[u8],overlay:&[u8],base_srgb:bool,output_srgb:bool,limit:u32)->Option<Vec<u8>> {
    if !crate::okstrict::assembling() { return Some(base.to_vec()); }
    let mut parameters=Vec::with_capacity(overlay.len()+10);parameters.extend([base_srgb as u8,output_srgb as u8]);
    // The canvas now depends on the machine's KSOX setting and on our cap, so both belong in the cache key:
    // without them one machine's 2048 result would be served to a machine set to `Original` (2026-12-12).
    parameters.extend_from_slice(&limit.to_le_bytes());
    parameters.extend_from_slice(&our_canvas_cap().to_le_bytes());
    parameters.extend_from_slice(overlay);
    png_transform_cache::transform("composite_overlay_v2",base,&parameters,||composite_overlay_space_uncached(base,overlay,base_srgb,output_srgb,limit))
}
pub(crate) fn composite_overlay_space_uncached(base:&[u8],overlay:&[u8],base_srgb:bool,output_srgb:bool,limit:u32)->Option<Vec<u8>> {
    let mut dst=crate::teximg::load_from_memory(base).ok()?.into_rgba8();let over=crate::teximg::load_from_memory(overlay).ok()?.into_rgba8();
    composite_overlay_rgba_at(&mut dst,&over,base_srgb,output_srgb,limit)?;
    encode_png(&dst)
}

/// `image`'s Triangle resize to twice the size, byte for byte, in parallel (its own takes tens of ms for a 512 iris): the
/// weights are quarters, so the sixteenths below are the exact value it rounds.
fn doubled(from: &image::RgbaImage) -> image::RgbaImage {
    use rayon::prelude::*;
    let (w, h) = (from.width() as usize, from.height() as usize);
    let raw = from.as_raw();
    // Texel `i` of the doubled side takes three quarters of its own texel and one of the neighbour on its side.
    let pair = |i: usize, n: usize| (i / 2, if i % 2 == 0 { (i / 2).saturating_sub(1) } else { (i / 2 + 1).min(n - 1) });
    let mut out = image::RgbaImage::new(w as u32 * 2, h as u32 * 2);
    out.as_mut().par_chunks_mut(w * 8).enumerate().for_each(|(y, line)| {
        let (near, far) = pair(y, h);
        let (near, far) = (&raw[near * w * 4..][..w * 4], &raw[far * w * 4..][..w * 4]);
        for (x, d) in line.chunks_exact_mut(4).enumerate() {
            let (a, b) = pair(x, w);
            for c in 0..4 {
                let column = |x: usize| 3 * near[x * 4 + c] as u32 + far[x * 4 + c] as u32;
                d[c] = ((3 * column(a) + column(b) + 8) / 16) as u8;
            }
        }
    });
    out
}
#[cfg(test)]
mod doubled_tests {
    #[test]
    fn a_doubled_picture_is_the_librarys_own() {
        for (w, h) in [(1, 1), (2, 3), (7, 5), (512, 512)] {
            let mut seed = 7u32;
            let from = image::RgbaImage::from_fn(w, h, |_, _| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); image::Rgba(seed.to_le_bytes()) });
            let t = std::time::Instant::now();
            let theirs = image::imageops::resize(&from, w * 2, h * 2, image::imageops::FilterType::Triangle);
            let (one, t) = (t.elapsed(), std::time::Instant::now());
            let ours = super::doubled(&from);
            println!("DOUBLED {w}x{h} image {one:?} ours {:?}", t.elapsed());
            assert!(ours == theirs, "{w}x{h}");
        }
        let over = image::RgbaImage::from_pixel(2134, 2134, image::Rgba([9, 8, 7, 6]));
        let mut iris = image::RgbaImage::from_pixel(512, 512, image::Rgba([1, 2, 3, 255]));
        let t = std::time::Instant::now();
        super::composite_overlay_rgba_at(&mut iris, &over, true, true, 2).unwrap();
        println!("DOUBLED composite {:?} {:?}", iris.dimensions(), t.elapsed());
    }
}

/// `composite_overlay_space` on images already decoded: the body composite chains its steps without a PNG between
/// them (head_body::compose_body_texture_uncached), so the arithmetic lives here and the PNG wrapper calls it.
/// None: an empty image, which the wrapper reports as before.
pub(crate) fn composite_overlay_rgba(dst:&mut image::RgbaImage,over:&image::RgbaImage,base_srgb:bool,output_srgb:bool)->Option<()> {
    composite_overlay_rgba_at(dst,over,base_srgb,output_srgb,ksox_size_limit_mult_active())
}
pub(crate) fn composite_overlay_rgba_at(dst:&mut image::RgbaImage,over:&image::RgbaImage,base_srgb:bool,output_srgb:bool,mult:u32)->Option<()> {
    let (w,h)=dst.dimensions();if w==0||h==0||over.width()==0||over.height()==0{return None;}
    // **The rate the composite ran at, which is the other half of the overlay story.** The loop below walks
    // the *base*'s texels and samples the overlay, so the output is the base's size: a 2048 overlay on a 1024
    // base comes out 1024, while the game composites on its own canvas (face 1024, body 2048) and KSOX may
    // take that to twice the base. `overlay > base` here is a resolution we dropped, and nothing else in the
    // log says so. The check sits in this function rather than in the PNG wrapper because the body chains its
    // steps on decoded images and never passes through the wrapper -- put it there and the body, the one part
    // with a 2048 overlay, is the single case it misses (2026-12-12: it did).
    // **And since 2026-12-12 the canvas grows instead of dropping that detail.** The game does not composite
    // on the base's size: `CustomTextureCreate` makes its own RenderTexture and KSOX lets it reach the
    // overlay's resolution, capped at `base * Texture size limit` (whose default is `OriginalX2`, so most
    // installations are on 2). Growing the base here with a bilinear resize is what `Graphics.Blit` into the
    // larger RT does on their side; the loop below then walks the canvas, so the overlay is sampled at its own
    // rate rather than one texel in sixteen.
    let ((cw, ch), capped) = overlay_canvas((w, h), over.dimensions(), mult, our_canvas_cap());
    if (cw, ch) != (w, h) {
        crate::profile::line(format!(
            "ok-extract: OVERLAY-CANVAS base={w}x{h} overlay={}x{} canvas={cw}x{ch} limit=x{} (KSOX \
             `Texture size limit`)", over.width(), over.height(),
            if mult == u32::MAX { "unlimited".to_owned() } else { mult.to_string() }));
        *dst = if (cw, ch) == (w * 2, h * 2) { doubled(dst) } else { image::imageops::resize(dst, cw, ch, image::imageops::FilterType::Triangle) };
    }
    if capped {
        // Ours, not the game's: the one line that keeps this from being a silent downgrade.
        crate::profile::line(format!(
            "ok-extract: OVERLAY-CLAMP base={w}x{h} overlay={}x{} canvas={cw}x{ch} our_cap={} (the game's \
             rule allowed more; set OK_OVERLAY_CANVAS_CAP to raise it)",
            over.width(), over.height(), our_canvas_cap()));
    }
    let (w, h) = dst.dimensions();
    if over.width()>w||over.height()>h {
        crate::profile::line(format!(
            "ok-extract: OVERLAY-RATE base={w}x{h} overlay={}x{} out={w}x{h} (overlay finer than base: that \
             detail is lost here)", over.width(), over.height()));
    }
    // Each texel reads only the overlay and its own base texel: the rows go in parallel (a 2048 body took ~90 ms on
    // one thread). The bytes are the ones the texel-by-texel loop produced.
    use rayon::prelude::*;
    let row=w as usize*4;
    // The arithmetic is `sample_rgba_linear`'s and the same expressions per texel, with what repeats worked out once: the
    // columns' and rows' texels and weights, the transfer functions per byte, and what a texel under nothing of the
    // overlay becomes (most of a body: ~120 ms of a 2048 one went into texels that did not change).
    let raw:[f32;256]=std::array::from_fn(|i|i as f32/255.);
    let linear:[f32;256]=raw.map(srgb_channel_to_linear);
    let base_lut=if base_srgb {linear}else{raw};
    let out=|v:f32|if output_srgb {linear_to_srgb_unorm8(v)}else{to_unorm8(v)};
    let bare:[u8;256]=base_lut.map(out);
    let taps=|n:u32,size:u32|->Vec<(usize,usize,f32)>{(0..n).map(|i|{
        let at=(i as f32+0.5)/n as f32*size as f32-0.5;let low=at.floor();
        let texel=|v:f32|v.clamp(0.,(size-1) as f32) as usize;
        (texel(low)*4,texel(low+1.)*4,at-low)
    }).collect()};
    let (columns,rows)=(taps(w,over.width()),taps(h,over.height()));
    let (over_raw,over_row)=(over.as_raw(),over.width() as usize);
    dst.as_mut().par_chunks_mut(row).enumerate().for_each(|(y,line)|{
        let (up,down,fy)=rows[y];let (up,down)=(up*over_row,down*over_row);
        for (d,&(left,right,fx)) in line.chunks_exact_mut(4).zip(&columns) {
            let at=[up+left,up+right,down+left,down+right];
            if at.iter().all(|a|over_raw[a+3]==0) {for c in 0..3 {d[c]=bare[d[c] as usize];}continue;}
            let sample=|c:usize,lut:&[f32;256]|{let [a,b,e,f]=at.map(|a|lut[over_raw[a+c] as usize]);lerp_f(lerp_f(a,b,fx),lerp_f(e,f,fx),fy)};
            let over_alpha=sample(3,&raw);let alpha=raw[d[3] as usize];let source_alpha=alpha.max(over_alpha);
            for c in 0..3 {
                d[c]=out(lerp_f(base_lut[d[c] as usize],sample(c,&linear),over_alpha*source_alpha));
            }
            d[3]=to_unorm8(lerp_f(alpha,source_alpha,source_alpha));
        }
    });
    Some(())
}
/// `srgb_channel_to_linear` of every byte, and `to_unorm8(linear_channel_to_srgb(v))` as where each byte begins: the same
/// bytes without a power per channel (a face under a full overlay: 11 ms of a live edit's 16, 2026-12-22).
pub(crate) struct SrgbTables { linear:[f32;256], first:[f32;257], coarse:Vec<u8> }
impl SrgbTables {
    fn plain(v:f32)->u8 {to_unorm8(linear_channel_to_srgb(v))}
    pub(crate) fn encode(&self,v:f32)->u8 {
        if !(v>0.) {return 0;} if v>=1. {return 255;}
        let mut k=self.coarse[(v*4096.) as usize];
        while v>=self.first[k as usize+1] {k+=1;}
        k
    }
}
pub(crate) fn srgb_tables()->&'static SrgbTables {
    static TABLES:std::sync::OnceLock<SrgbTables>=std::sync::OnceLock::new();
    TABLES.get_or_init(||{
        let mut first=[f32::INFINITY;257];first[0]=0.;
        for k in 1..=255u8 { // the smallest value that rounds to k, by halving over the bits of 0..=1
            let (mut below,mut at)=(0u32,1f32.to_bits());
            while at-below>1 {let middle=below+(at-below)/2;if SrgbTables::plain(f32::from_bits(middle))>=k {at=middle}else{below=middle}}
            first[k as usize]=f32::from_bits(at);
        }
        SrgbTables{linear:std::array::from_fn(|i|srgb_channel_to_linear(i as f32/255.)),first,
            coarse:(0..4096).map(|i|SrgbTables::plain(i as f32/4096.)).collect()}
    })
}
#[test]
fn srgb_tables_give_the_same_bytes() {
    let tables=srgb_tables();
    for i in 0..=4_000_000u32 {let v=i as f32/4_000_000.;assert_eq!(tables.encode(v),SrgbTables::plain(v),"{v}");}
    for first in &tables.first[1..256] {for step in -40i32..=40 {
        let v=f32::from_bits((first.to_bits() as i32+step) as u32);assert_eq!(tables.encode(v),SrgbTables::plain(v),"{v}");
    }}
    for v in [-1.,-0.,0.,1.,1.5] {assert_eq!(tables.encode(v),SrgbTables::plain(v),"{v}");}
}
/// An sRGB overlay sampled once for a base of one size, for a composite drawn over and over (live_face.rs): only the
/// texels it covers, a clear one leaves the base's bytes as they are. None: the canvas would outgrow the base.
pub(crate) struct OverlaySamples { size:(u32,u32), rows:Vec<Vec<(u32,[f32;4])>> }
impl OverlaySamples {
    pub fn new(over:&image::RgbaImage,(w,h):(u32,u32),limit:u32)->Option<Self> {
        if w==0||h==0||over.width()==0||over.height()==0{return None;}
        if overlay_canvas((w,h),over.dimensions(),limit,our_canvas_cap()).0!=(w,h){return None;}
        use rayon::prelude::*;
        let rows=(0..h).into_par_iter().map(|y|(0..w).filter_map(|x|{
            let p=sample_rgba_linear(over,(x as f32+0.5)/w as f32,(y as f32+0.5)/h as f32);(p[3]>0.).then_some((x,p))
        }).collect()).collect();
        Some(Self{size:(w,h),rows})
    }
    pub fn over(&self,dst:&mut image::RgbaImage)->bool {
        if dst.dimensions()!=self.size{return false;}
        use rayon::prelude::*;
        dst.as_mut().par_chunks_mut(self.size.0 as usize*4).zip(&self.rows).for_each(|(line,row)|{
            // `composite_overlay_rgba`'s arithmetic for an sRGB base and result, its two powers per channel read from tables.
            let tables=srgb_tables();
            for &(x,p) in row {
                let d=&mut line[x as usize*4..x as usize*4+4];let alpha=d[3] as f32/255.0;let source_alpha=alpha.max(p[3]);
                for c in 0..3 {d[c]=tables.encode(lerp_f(tables.linear[d[c] as usize],p[c],p[3]*source_alpha));}
                d[3]=to_unorm8(lerp_f(alpha,source_alpha,source_alpha));
            }
        });
        true
    }
}

#[cfg(test)]
mod normal_entry_tests {
    // The fused normal convert+sRGB (normal_map_stored_png, cache key runtime_normal_srgb_v2) against the two-round-trip
    // spelling OK_SLOW_NORMAL_SRGB selects (convert_runtime_normal_map_rows then linear_texture_to_srgb_png): the same
    // pixels for every source layout, both sRGB flags and both row directions. Run once per switch setting too:
    // OK_NORMAL_RAW=0 / OK_NORMAL_X_FROM_RED=0 (the switches the integration put on both entries, 2026-11-30).
    fn png_of(img: image::DynamicImage) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }
    fn sources() -> Vec<(&'static str, Vec<u8>)> {
        let (w, h) = (17u32, 9u32);
        let v = |x: u32, y: u32, k: u32| ((x * 37 + y * 91 + k * 53 + x * y * 7) % 256) as u8;
        let rgba_opaque = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([v(x, y, 0), v(x, y, 1), v(x, y, 2), 255]));
        let rgba_alpha = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([v(x, y, 0), v(x, y, 1), v(x, y, 2), v(x, y, 3)]));
        let rgb = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([v(x, y, 4), v(x, y, 5), v(x, y, 6)]));
        let gray = image::GrayImage::from_fn(w, h, |x, y| image::Luma([v(x, y, 7)]));
        // The `+ 3` keeps the 16-bit red off a multiple of 257, so the 16 -> 8 rounding is exercised instead of
        // being exact. It has to saturate: `v` returns u8, and on this 17x9 grid `v(x, y, 8) == 255` at exactly
        // one pixel (x=2, y=5), where `255 * 257 + 3 = 65538` overflows u16 -- in debug that panics (it did:
        // these three tests failed at 0.00s, `attempt to add with overflow`), and `--release` quietly wraps it,
        // so our `cargo test --release` verification lines were green for weeks. That one pixel saturates to
        // 65535, which *is* a multiple of 257 and so does not exercise the rounding; the other 152 keep their
        // values byte for byte. 2026-12-08, `Docs/ERROR_LOG.md`.
        let rgba16 = image::ImageBuffer::<image::Rgba<u16>, Vec<u16>>::from_fn(w, h, |x, y|
            image::Rgba([(v(x, y, 8) as u16 * 257).saturating_add(3), v(x, y, 9) as u16 * 257, v(x, y, 10) as u16 * 255, if x % 3 == 0 { 65535 } else { 40000 }]));
        // every value 0..255 in each channel at least once (the sRGB tables are per value)
        let ramp = image::RgbaImage::from_fn(256, 4, |x, y| image::Rgba([x as u8, (x as u8).wrapping_add(y as u8 * 64), 255 - x as u8, if y == 3 { x as u8 } else { 255 }]));
        let ramp_opaque = image::RgbaImage::from_fn(256, 3, |x, y| image::Rgba([x as u8, (x as u8).wrapping_add(y as u8 * 80), 255 - x as u8, 255]));
        vec![
            ("rgba opaque", png_of(image::DynamicImage::ImageRgba8(rgba_opaque))),
            ("rgba alpha", png_of(image::DynamicImage::ImageRgba8(rgba_alpha))),
            ("rgb", png_of(image::DynamicImage::ImageRgb8(rgb))),
            ("gray", png_of(image::DynamicImage::ImageLuma8(gray))),
            ("rgba16", png_of(image::DynamicImage::ImageRgba16(rgba16))),
            ("ramp", png_of(image::DynamicImage::ImageRgba8(ramp))),
            ("ramp opaque", png_of(image::DynamicImage::ImageRgba8(ramp_opaque))),
        ]
    }
    /// The three arms of the body's MaterialEditor normal map (`extract.rs`'s `start_normal_job`:
    /// `OK_ME_BODY_NORMAL_RAW`, `OK_ME_BODY_NORMAL_NOFLIP`, and the default) must be **three different outputs**, or
    /// a picture shot under one of them says nothing. A control that silently does what the default does is worth
    /// less than no control: it looks like a ruled-out cause (AGENTS.md 2026-12-02, the `KKForgeAlpha` switch the
    /// reader's parts never reached).
    ///
    /// There is no fourth "treat the source as sRGB" arm on purpose: `normal_raw()` already forces `source_srgb`
    /// false everywhere, so such an arm would be byte-identical to the default and read as a ruled-out cause. The
    /// colour-space candidate is shot with the switch that exists, `OK_NORMAL_RAW=0`.
    #[test]
    fn the_body_normal_map_arms_are_three_different_pictures() {
        let mut checked = 0;
        // **The arm selection, not a constant.** Before 2026-12-04 this read `rows(_, false, true)` for the
        // default and `rows(_, false, false)` for the flip arm. `cf10e0390` moved the default to the
        // override's own rows, and this gate would have gone on **passing** against the old pair while its own
        // claim had stopped being about `extract.rs`'s arms -- a gate that keeps measuring the thing it used
        // to measure is indistinguishable from one that still measures the right thing.
        let flip_default = crate::extract::body_normal_flip_rows(true);
        assert!(!flip_default, "the default arm must keep the override's rows; set no OK_ME_BODY_NORMAL_NOFLIP \
                                for this gate (got flip={flip_default})");
        for (name, png) in sources() {
            let default = super::convert_runtime_normal_map_rows_uncached(png.clone(), false, flip_default);
            let flip_arm = super::convert_runtime_normal_map_rows_uncached(png.clone(), false, !flip_default);
            let pixels = |p: &[u8]| image::load_from_memory(p).unwrap().to_rgba8().into_raw();
            // `raw` is the source itself: it must not already equal what converting produces.
            assert_ne!(pixels(&png), pixels(&default), "{name}: RAW and the default arm are the same picture");
            // The sRGB arm that is deliberately absent: with `normal_raw()` on (the default) asking for it changes
            // nothing, which is why it is not an arm.
            if super::normal_raw() {
                assert_eq!(pixels(&super::convert_runtime_normal_map_rows_uncached(png.clone(), true, flip_default)), pixels(&default),
                    "{name}: OK_NORMAL_RAW makes source_srgb a no-op, so an sRGB arm would be a silent control");
            }
            // A source one row tall, or one symmetric in y, would legitimately be flip-invariant; these are not.
            if image::load_from_memory(&png).unwrap().height() > 1 {
                assert_ne!(pixels(&flip_arm), pixels(&default),
                    "{name}: the OK_ME_BODY_NORMAL_NOFLIP=0 arm and the default arm are the same picture");
                checked += 1;
            }
        }
        assert_eq!(checked, 7, "every source layout must be covered");
    }

    /// `OK_ME_NORMAL_SRGB` must reach a MaterialEditor override and nothing else. The reverse case is the point:
    /// with the switch on and the picture coming from the bundle, the decision has to stay exactly where the default
    /// leaves it — otherwise the arm also re-linearises the bundle textures that 2026-11-29 turned off, and whatever
    /// B line then photographs cannot tell the two causes apart.
    #[test]
    fn the_me_override_srgb_arm_reaches_overrides_only() {
        use super::MeNormalSrgb::{All, MatCapOnly, Off};
        use super::normal_source_srgb as f;
        // raw off (the pre-2026-11-29 world): the switch changes nothing, `source_srgb` already decides.
        for me_override in [false, true] { for matcap in [false, true] { for mode in [Off, MatCapOnly, All] {
            assert!(f(true, me_override, matcap, false, mode), "raw off must honour source_srgb");
            assert!(!f(false, me_override, matcap, false, mode), "a linear source is never linearised");
        }}}
        // raw on (today's default): only an override the mode reaches linearises.
        assert!(!f(true, false, true, true, Off), "default: nothing linearises");
        assert!(!f(true, true, true, true, Off), "an override without the switch must stay at the default");
        assert!(!f(true, false, true, true, All), "the switch must not reach a bundle texture");
        assert!(f(true, true, false, true, All), "all: an override linearises whatever the slot");
        assert!(!f(false, true, true, true, All), "an override the original holds as linear is still not linearised");
        // `matcap`: the reach the shader justifies -- the matcap slot only, because `_Is_NormalMapForMatCap`
        // weights that perturbation and nothing else. The body's `_NormalMap` must come out at the default.
        assert!(f(true, true, true, true, MatCapOnly), "matcap: the matcap slot linearises");
        assert!(!f(true, true, false, true, MatCapOnly), "matcap must not reach a non-matcap slot");
        assert!(super::is_matcap_normal_slot("_NormalMapForMatCap") && super::is_matcap_normal_slot("_normalmapa"),
            "the matcap family is matched case-insensitively");
        assert!(!super::is_matcap_normal_slot("_NormalMap") && !super::is_matcap_normal_slot("_NormalMapDetail"),
            "the body and detail normals are not the matcap slot");
        // And at the picture level. **This half inverted on 2026-12-04**: the arm became the default, so the
        // claim is no longer "asking for it changes nothing" but "it reaches an override and only an override".
        //
        // The comparand is the **same slot** with `me_override` false, not `normal_map_stored_png`'s slotless
        // output. That used to be the same thing, and stopped being so on 2026-12-04 when the matcap family began
        // storing raw bytes instead of gamma-encoded ones (revision 52). Comparing across slots would make this
        // assertion fail for a change of *representation*, which is not what it is about.
        if super::me_normal_srgb() != super::MeNormalSrgb::Off {
            for (name, png) in sources() {
                for slot in ["_NormalMapForMatCap", "_NormalMap"] {
                    let no_arm = super::normal_map_stored_png_from(png.clone(), true, true, false, slot);
                    let arm = super::normal_map_stored_png_from(png.clone(), true, true, true, slot);
                    // The reach: an override is linearised. `sources()` includes pictures whose channels are
                    // already linear-equal under the curve (0 and 255 map to themselves), so this is asserted
                    // over the set and not per source, with the count as the denominator.
                    if arm != no_arm { continue; }
                    // Equal is only allowed when the source genuinely has nothing to linearise.
                    let rows = |b: &[u8]| crate::teximg::load_from_memory(b).unwrap().into_rgba8();
                    let flat = rows(&no_arm).pixels()
                        .all(|p| (1..3).all(|c| crate::texture_bake::srgb_to_linear_u8(p[c]) == p[c]));
                    assert!(flat, "{name} {slot}: the arm is on by default and must change a non-trivial source");
                }
            }
        }
        for (name, png) in sources() {
            // A **bundle** texture is the other family: the arm must not reach it, whatever the mode.
            for slot in ["_NormalMapForMatCap", "_NormalMap"] {
                let bundle_linear = super::normal_map_stored_png_from(png.clone(), false, true, false, slot);
                assert_eq!(super::normal_map_stored_png_from(png.clone(), false, true, true, slot),
                    bundle_linear,
                    "{name} {slot}: a linear (bundle) source must be untouched by the override arm");
            }
            // The body's `_NormalMap` landing: the same, for the path that converts rows only.
            //
            // The comparand carries the **same `flip_rows`**, not `convert_runtime_normal_map`'s hardcoded flip.
            // Those were the same thing until 2026-12-04, when the MaterialEditor default moved to the
            // override's own rows (`cf10e0390`). Comparing against the flipped one would make this fail for a
            // **row order**, while its claim is that the sRGB arm is off — the second time today that this
            // gate's comparand drifted from the thing it is named after.
            let flip = crate::extract::body_normal_flip_rows(true);
            let with_arm = super::convert_runtime_normal_map_me_override(png.clone(), flip);
            let no_arm = super::convert_runtime_normal_map_rows_uncached(png.clone(), false, flip);
            let rows = |b: &[u8]| crate::teximg::load_from_memory(b).unwrap().into_rgba8();
            if super::me_normal_srgb() == super::MeNormalSrgb::All && with_arm == no_arm {
                let flat = rows(&no_arm).pixels()
                    .all(|p| (1..3).all(|c| crate::texture_bake::srgb_to_linear_u8(p[c]) == p[c]));
                assert!(flat, "{name}: the body landing must take the arm too, or one run of bytes gets two \
                               treatments across the two landings");
            }
        }
    }

    /// **What the shader receives**, which is the thing the mottle was about -- not the stored bytes.
    ///
    /// A flat normal's G is `encode(0.5) = 187` in a MaterialEditor override (measured on c01, both landings,
    /// `OK_TEXPIX`). With the slot linear the shader reads `187/255 = 0.733`; after the arm the stored byte is
    /// the linearised one and the shader reads ≈0.5.
    ///
    /// The tolerance is **1/255 and it comes from the quantisation**, not from taste: the exact value is
    /// `srgb_to_linear(187/255) = 0.49698`, `×255 = 126.73`, and an 8-bit store rounds that to 127, so
    /// `127/255 = 0.4980`. Asserting 0.5 exactly would be asserting something an 8-bit texture cannot hold.
    /// The curve is the real piecewise sRGB one (`texture_bake::srgb_to_linear_u8`); `pow(x, 2.2)` would give
    /// 0.5049, and `_Is_NormalMapForMatCap = 2` doubles any error into y.
    #[test]
    fn a_flat_me_override_normal_reaches_the_shader_as_one_half() {
        // The fixture is the measured flat region itself: G and B at 187, X in alpha at 128.
        let mut source = image::RgbaImage::new(2, 2);
        for p in source.pixels_mut() { *p = image::Rgba([200, 187, 187, 128]); }
        let png = png_of(image::DynamicImage::ImageRgba8(source));
        let flip = crate::extract::body_normal_flip_rows(true);
        let expect = crate::texture_bake::srgb_to_linear_u8(187);
        assert_eq!(expect, 127, "the curve's 8-bit image of 187 is the value both landings must store");
        let shader_reads = f32::from(expect) / 255.0;
        assert!((shader_reads - 0.5).abs() <= 1.0 / 255.0,
            "the stored byte must reach the shader as one half within the 8-bit step (got {shader_reads})");
        // Both landings, because the original has one texture: the matcap slot through
        // `normal_map_stored_png_from`, the body's `_NormalMap` through the rows-only path.
        let g_of = |bytes: &[u8]| crate::teximg::load_from_memory(bytes).unwrap().into_rgba8().get_pixel(0, 0)[1];
        let matcap = super::normal_map_stored_png_from(png.clone(), true, flip, true, "_NormalMapForMatCap");
        assert_eq!(g_of(&matcap), expect, "the matcap landing must store the linearised byte");
        let body = super::convert_runtime_normal_map_me_override(png.clone(), flip);
        assert_eq!(g_of(&body), expect, "the body landing must store the same byte");
        // The negative half: a bundle source (`source_srgb` false) is linear already and must stay at 187.
        let bundle = super::normal_map_stored_png_from(png, false, flip, false, "_NormalMapForMatCap");
        assert_eq!(g_of(&bundle), 187, "a bundle normal map must not be linearised");
    }

    #[test]
    fn fused_normal_convert_matches_two_round_trips() {
        let mut checked = 0;
        for (name, png) in sources() {
            for source_srgb in [false, true] {
                for flip in [false, true] {
                    let fused = super::normal_map_stored_png(png.clone(), source_srgb, flip);
                    // what normal_map_stored_png's OK_SLOW_NORMAL_SRGB branch does, uncached
                    let source = source_srgb && !super::normal_raw();
                    let converted = super::convert_runtime_normal_map_rows_uncached(png.clone(), source, flip);
                    let slow = crate::face_texture::linear_texture_to_srgb_png_uncached(&converted).unwrap_or(converted);
                    let a = image::load_from_memory(&fused).unwrap().to_rgba8();
                    let b = image::load_from_memory(&slow).unwrap().to_rgba8();
                    assert_eq!(a.dimensions(), b.dimensions(), "{name} srgb={source_srgb} flip={flip}");
                    let differ = a.pixels().zip(b.pixels()).filter(|(p, q)| p != q).count();
                    assert_eq!(differ, 0, "{name} srgb={source_srgb} flip={flip}: {differ} pixels differ (raw={} x_from_red={})",
                        super::normal_raw(), super::normal_x_from_red());
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 28);
    }
}
#[cfg(test)]
mod body_me_detail_normal_tests {
    // 2026-12-09 (ledger 264-87/88): the body's ME `_NormalMapDetail` is sampled through an sRGB slot ([1,w,w,1,1]),
    // so the guard is on **what the shader receives** -- y from the sRGB-decoded G, x from the raw alpha (`.wy`) --
    // not on the stored bytes. A flat detail normal must reach the shader flat.
    fn flat_me_override_png() -> Vec<u8> {
        // A card's ME normal is an sRGB picture: the flat normal (0.5, 0.5, 1) linear is stored as encode(0.5) = 188.
        let im = image::RgbaImage::from_pixel(8, 8, image::Rgba([188, 188, 255, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(im).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }
    fn srgb_decode(b: u8) -> f32 { let c = b as f32 / 255.; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
    /// (x, y) as the KKUTS program decodes them from an sRGB-flagged sample: `.wy * 2 - 1`.
    fn shader_xy(png: &[u8]) -> (f32, f32) {
        let im = image::load_from_memory(png).unwrap().to_rgba8();
        let p = im.get_pixel(3, 3);
        (2. * (p[3] as f32 / 255.) - 1., 2. * srgb_decode(p[1]) - 1.)
    }
    #[test]
    fn a_flat_body_me_detail_normal_reaches_the_shader_flat() {
        let (x, y) = shader_xy(&super::body_me_detail_normal_stored_png(flat_me_override_png(), false));
        assert!(x.abs() < 0.02 && y.abs() < 0.02, "shader sees ({x}, {y}) for a flat detail normal");
    }
    /// The negative arm: the override conversion alone (linear bytes, the pre-2026-12-09 store) in the same sRGB slot
    /// gives the measured tilt (264-88: y −0.571/−0.563). If this stops failing the way it should, the guard above
    /// is no longer telling the two stores apart.
    #[test]
    fn the_linear_store_in_an_srgb_slot_is_the_measured_tilt() {
        let (x, y) = shader_xy(&super::convert_runtime_normal_map_me_override(flat_me_override_png(), false));
        assert!(x.abs() < 0.02, "x moved: {x}");
        assert!((y + 0.568).abs() < 0.02, "linear store read as sRGB should give y = -0.568, got {y}");
    }
    /// A bundle (catalogue cat 420) normal is linear: its flat pixel is G 128, x in alpha 128.
    fn flat_bundle_png() -> Vec<u8> {
        let im = image::RgbaImage::from_pixel(8, 8, image::Rgba([128, 128, 128, 128]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(im).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }
    /// 264-90: the catalogue's detail normal goes through the same encode for the same sRGB slot (c09 measured
    /// y −0.553 before).
    #[test]
    fn a_flat_catalogue_detail_normal_reaches_the_shader_flat() {
        let (x, y) = shader_xy(&super::body_detail_normal_for_srgb_slot(
            super::convert_runtime_normal_map(flat_bundle_png())));
        assert!(x.abs() < 0.02 && y.abs() < 0.02, "shader sees ({x}, {y}) for a flat catalogue detail normal");
    }
    /// Its negative arm: the bundle conversion alone (the store before 264-90) in the sRGB slot is the c09 tilt.
    #[test]
    fn the_raw_catalogue_store_in_an_srgb_slot_is_the_measured_tilt() {
        let (x, y) = shader_xy(&super::convert_runtime_normal_map(flat_bundle_png()));
        assert!(x.abs() < 0.02, "x moved: {x}");
        assert!((y + 0.57).abs() < 0.03, "raw bundle bytes read as sRGB should give y about -0.57, got {y}");
    }
}
#[cfg(test)]
mod overlay_canvas_tests {
    use super::{ksox_size_limit_mult, overlay_canvas};

    /// The rule is the plugin's, quoted in `ksox_size_limit_mult`'s doc: grow to the overlay when it is finer,
    /// never past `base * mult`, and `Original` forces the base's own resolution.
    #[test]
    fn the_canvas_follows_the_setting_and_never_shrinks_the_base() {
        // OriginalX2 with a finer overlay: the case every measured card is in.
        assert_eq!(overlay_canvas((1024, 1024), (2048, 2048), 2, 4096), ((2048, 2048), false));
        // The overlay is finer than twice the base: the limit, not the overlay, decides.
        assert_eq!(overlay_canvas((1024, 1024), (4096, 4096), 2, 4096), ((2048, 2048), false));
        // `Original` forces the base's resolution -- this is what we did for every setting before.
        assert_eq!(overlay_canvas((1024, 1024), (4096, 4096), 1, 4096), ((1024, 1024), false));
        // A coarser overlay never shrinks the canvas.
        assert_eq!(overlay_canvas((2048, 2048), (512, 512), 2, 4096), ((2048, 2048), false));
        // `Unlimited` reaches the overlay, and then our cap bites and says so.
        assert_eq!(overlay_canvas((1024, 1024), (4096, 4096), u32::MAX, 4096), ((4096, 4096), false));
        assert_eq!(overlay_canvas((1024, 1024), (4096, 4096), u32::MAX, 2048), ((2048, 2048), true));
        // And our cap can never take the canvas below what the card carries: a 4096 base stays 4096.
        assert_eq!(overlay_canvas((4096, 4096), (4096, 4096), 2, 2048), ((4096, 4096), false));
    }

    /// `Original` must not be read as the default: the plugin's own default is `OriginalX2`, so an absent or
    /// silent configuration means 2. Reading it as 1 would quietly give the smaller canvas to the common case.
    #[test]
    fn an_absent_setting_means_the_plugins_own_default() {
        assert_eq!(ksox_size_limit_mult(None), 2);
        assert_eq!(ksox_size_limit_mult(Some("[General]\nCompress overlay textures in RAM = false\n")), 2);
        assert_eq!(ksox_size_limit_mult(Some("[General]\nTexture size limit = Original\n")), 1);
        assert_eq!(ksox_size_limit_mult(Some("[General]\nTexture size limit = OriginalX2\n")), 2);
        assert_eq!(ksox_size_limit_mult(Some("[General]\nTexture size limit = Unlimited\n")), u32::MAX);
        // A key of the same name in another section is not this setting.
        assert_eq!(ksox_size_limit_mult(Some("[Maker]\nTexture size limit = Original\n")), 2);
        // And the file really is laid out this way: `# Default value: OriginalX2` sits in `[General]` above
        // the key, as a comment, which is why comment lines are skipped rather than parsed.
        assert_eq!(ksox_size_limit_mult(Some("[General]\n# Texture size limit = Original\nTexture size limit = Unlimited\n")), u32::MAX);
    }

    /// And that the composite still asks: the arithmetic above stays green on a build that never calls it.
    #[test]
    fn the_composite_still_asks_for_a_canvas() {
        let needle = concat!("overlay_canvas((w, h), over.dimensions()", ", mult, our_canvas_cap())");
        assert!(include_str!("clothes_texture.rs").contains(needle),
            "composite_overlay_rgba has to keep asking for the canvas; without it the overlay is sampled one \
             texel in sixteen again and only the OVERLAY-RATE line says so");
    }
}

#[cfg(test)]
mod bake_dump_compare_tests {
    /// Two `OK_CLOTHES_BAKE_DUMP` folders of the same card (a GPU run and an `OK_CLOTHES_CPU=1` run) compared channel
    /// by channel: prints each file's largest difference and how many channels differ by more than 1/255, and fails
    /// on any such channel. `OK_BAKE_A=<dir> OK_BAKE_B=<dir> cargo test --release --lib bake_dumps_agree -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn bake_dumps_agree_within_one_step() {
        let (Some(a), Some(b)) = (std::env::var_os("OK_BAKE_A"), std::env::var_os("OK_BAKE_B")) else { panic!("set OK_BAKE_A and OK_BAKE_B") };
        let (a, b) = (std::path::PathBuf::from(a), std::path::PathBuf::from(b));
        let mut names: Vec<_> = std::fs::read_dir(&a).unwrap().flatten().map(|e| e.file_name()).collect();
        names.sort();
        assert!(!names.is_empty(), "no dumps in {}", a.display());
        let mut over_total = 0usize;
        for name in names {
            let x = image::open(a.join(&name)).unwrap().into_rgba8();
            let y = image::open(b.join(&name)).unwrap_or_else(|e| panic!("{name:?} missing in B: {e}")).into_rgba8();
            assert_eq!(x.dimensions(), y.dimensions(), "{name:?} sizes differ");
            let (mut max, mut over, mut sum) = (0u8, 0usize, 0u64);
            for (p, q) in x.as_raw().iter().zip(y.as_raw()) {
                let d = p.abs_diff(*q);
                max = max.max(d); sum += d as u64; if d > 1 { over += 1; }
            }
            println!("{name:?} {}x{} max={max} mean={:.4} over1={over}", x.width(), x.height(), sum as f64 / x.as_raw().len() as f64);
            over_total += over;
        }
        assert_eq!(over_total, 0, "channels differing by more than 1/255");
    }
}