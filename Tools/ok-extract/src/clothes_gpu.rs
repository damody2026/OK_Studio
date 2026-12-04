//! Native create_topN execution. Resource data comes from authored bundles,
//! including compressed blocks and mip chains, never renderer dumps.
use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone,serde::Serialize,serde::Deserialize)]
pub(crate) struct Texture {
    #[serde(with="serde_bytes")]
    pub data:Vec<u8>,pub width:u32,pub height:u32,pub format:u32,pub mips:u32,
    pub sampling:crate::unity::TextureSampling,pub aniso:u32,pub bias:f32,
}
impl Texture {
    pub fn white()->Self {Self{data:vec![255;4],width:1,height:1,format:28,mips:1,sampling:Default::default(),aniso:0,bias:0.0}}
}
#[repr(C)]
struct Input {data:*const u8,size:usize,width:u32,height:u32,format:u32,mips:u32,filter:u32,wrap_u:u32,wrap_v:u32,aniso:u32,bias:f32}
#[cfg(windows)]
extern "C" {
    fn ok_clothes_gpu_bake(shader:*const u8,shader_size:usize,input:*const Input,constants:*const f32,width:u32,height:u32,quality:u32,output:*mut u8,output_size:usize,error:*mut u8,error_size:usize)->i32;
    fn ok_clothes_gpu_identity(output:*mut u8,size:usize)->i32;
    fn ok_texture_gpu_readback(input:*const Input,width:u32,height:u32,output:*mut u8,output_size:usize,error:*mut u8,error_size:usize)->i32;
}

/// Time spent in GPU calls and their number (diagnostics: OK_PROFILE per converted card).
pub(crate) static GPU_NANOS:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
pub(crate) static GPU_CALLS:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);

/// GPU results kept by their inputs' content, in a process converting cards (`keep_results`). A card's opens read the
/// same texture back again and again (every outfit and garment state extracts its meshes anew): 378 calls for two
/// cards were 129 different inputs, and each call waits a round trip on the GPU (~10–50 ms, shared by every worker of
/// a batch). A result depends on its inputs and the process's one device only; errors are not kept. The game (one
/// open per card) does not keep them.
static KEEP_RESULTS:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub(crate) fn keep_results() {KEEP_RESULTS.store(true,std::sync::atomic::Ordering::Relaxed);}
fn gpu_memo(key:[u64;2],make:impl FnOnce()->Result<Vec<u8>,String>)->Result<Vec<u8>,String> {
    if !KEEP_RESULTS.load(std::sync::atomic::Ordering::Relaxed) {return make();}
    const KEPT_BYTES:usize=512<<20;
    static KEPT:std::sync::LazyLock<std::sync::Mutex<(std::collections::HashMap<[u64;2],Vec<u8>>,usize)>>=std::sync::LazyLock::new(Default::default);
    if let Some(hit)=KEPT.lock().unwrap_or_else(|e|e.into_inner()).0.get(&key).cloned() {return Ok(hit);}
    let made=make()?;
    let mut kept=KEPT.lock().unwrap_or_else(|e|e.into_inner());
    if kept.1+made.len()>KEPT_BYTES {kept.0.clear();kept.1=0;}
    kept.1+=made.len();kept.0.insert(key,made.clone());
    Ok(made)
}
fn gpu_key(kind:&str,inputs:&[&[u8]])->[u64;2] {
    use std::io::Write;
    let mut h=crate::push::StreamHash::default();
    let _=h.write_all(kind.as_bytes());
    for part in inputs {let _=h.write_all(&(part.len() as u64).to_le_bytes());let _=h.write_all(part);}
    h.finish()
}
fn texture_key(t:&Texture)->Vec<u8> {bincode::serialize(&(t.width,t.height,t.format,t.mips,&t.sampling,t.aniso,t.bias.to_bits())).unwrap_or_default()}

/// Decode compressed authored texels with their actual GPU sRGB view. This
/// avoids CPU BC interpolation errors being amplified by a second transfer.
pub(crate) fn texture_readback(texture:Texture)->Result<Vec<u8>,String> {
    let described=texture_key(&texture);
    gpu_memo(gpu_key("readback",&[&described,&texture.data]),||texture_readback_now(texture))
}
fn texture_readback_now(texture:Texture)->Result<Vec<u8>,String> {
    #[cfg(not(windows))] {let _=texture;return Err("D3D11 unavailable".into());}
    #[cfg(windows)] {
        let mut textures=std::array::from_fn::<_,5,_>(|_|Texture::white());
        let (width,height)=(texture.width,texture.height);textures[4]=texture;
        let inputs=textures.each_ref().map(|t|Input {data:t.data.as_ptr(),size:t.data.len(),width:t.width,height:t.height,
            format:t.format,mips:t.mips,filter:t.sampling.filter as u32,wrap_u:t.sampling.wrap_u as u32,
            wrap_v:t.sampling.wrap_v as u32,aniso:t.aniso,bias:t.bias});
        let mut out=vec![0u8;width as usize*height as usize*4];let mut error=vec![0u8;512];
        let t=std::time::Instant::now();
        let result=unsafe{ok_texture_gpu_readback(inputs.as_ptr(),width,height,out.as_mut_ptr(),out.len(),error.as_mut_ptr(),error.len())};
        GPU_NANOS.fetch_add(t.elapsed().as_nanos() as u64,std::sync::atomic::Ordering::Relaxed);GPU_CALLS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        if result!=0 {return Err(String::from_utf8_lossy(&error[..error.iter().position(|&b|b==0).unwrap_or(error.len())]).into_owned());}
        let mut image=image::RgbaImage::from_raw(width,height,out).ok_or("invalid GPU texture readback")?;
        image::imageops::flip_vertical_in_place(&mut image);
        crate::encode_png(&image).ok_or("PNG encoding failed".into())
    }
}
pub(crate) fn identity()->&'static str {
    static ID:OnceLock<String>=OnceLock::new();
    ID.get_or_init(||{
        #[cfg(windows)] {let mut s=vec![0u8;256];unsafe{ok_clothes_gpu_identity(s.as_mut_ptr(),s.len());}return String::from_utf8_lossy(&s[..s.iter().position(|&x|x==0).unwrap_or(s.len())]).into_owned();}
        #[cfg(not(windows))] {"unavailable".into()}
    })
}

/// Where `textureQuality` and `anisotropicTextures` sit inside one serialized quality level: how many four-byte
/// fields follow the level's name before `textureQuality`, and how many bytes follow `anisotropicTextures` before
/// the next level's name. `globalgamemanagers` **strips its type tree**, so this cannot be read from the file and
/// has to be known per Unity version; `dump_quality_settings_object` (ignored test) prints a real one to read it off.
///
/// | Unity | installed in | fields before | bytes after | level stride |
/// |---|---|---:|---:|---:|
/// | `5.6.2f1` | Koikatsu 1 | 12 | 32 | 88 |
/// | `2019.4.9f1` | Koikatsu Sunshine | 13 | 72 | 132 |
///
/// 2019.4 has one four-byte field more before `textureQuality` because it adds `shadowmaskMode` after
/// `shadowCascade4Split` (read off both files 2026-12-03: KK's six levels and KKS's both say
/// `textureQuality=0`, `anisotropicTextures=2`).
///
/// **An unknown version returns None, never a number.** Before 2026-12-03 only 2019.4 was known and KK fell
/// through to None, which made every KK garment take the CPU path ("installed quality profile unresolved");
/// the fix is another layout, not a default value.
fn quality_layout(unity_version:&str)->Option<(usize,usize)> {
    if unity_version.starts_with("2019.4."){return Some((13,72));}
    if unity_version.starts_with("5.6."){return Some((12,32));}
    None
}

/// Only accept an unambiguous installed profile. Mixed quality overrides or
/// reduced texture resolution need runtime evidence and stay outside this gate.
/// A layout that does not belong to the file fails here rather than returning a value: the levels' names must
/// parse, `textureQuality` must be 0, every level must agree on the mode, and the walk must land exactly on the
/// end of the object.
fn quality_levels(raw:&[u8],fields_before:usize,bytes_after:usize)->Option<u32> {
    let mut at=0usize;
    let read=|at:&mut usize|->Option<i32>{let n=i32::from_le_bytes(raw.get(*at..*at+4)?.try_into().ok()?);*at+=4;Some(n)};
    let current=read(&mut at)?;let count=read(&mut at)?;
    if !(1..=32).contains(&count)||current<0||current>=count{return None;}
    let mut selected=None;
    for _ in 0..count {
        let n=read(&mut at)?;if !(1..=1024).contains(&n){return None;}
        let name=raw.get(at..at+n as usize)?;std::str::from_utf8(name).ok()?;
        at=(at+n as usize+3)&!3;at=at.checked_add(fields_before.checked_mul(4)?)?;
        if read(&mut at)?!=0{return None;}
        let mode=read(&mut at)?;if !(0..=2).contains(&mode)||selected.is_some_and(|p|p!=mode){return None;}
        selected=Some(mode);at=at.checked_add(bytes_after)?;
    }
    read(&mut at)?;if at!=raw.len(){return None;}
    selected.map(|n|n as u32)
}

pub(crate) fn quality(game:&Path)->Option<u32> {
    let bytes=crate::gamefs::read(game.join("CharaStudio_Data/globalgamemanagers")).ok()?;
    crate::oklib::memo_bytes(&bytes.clone(),"quality_settings",&(),||quality_unity(bytes))
}
fn quality_unity(bytes:Vec<u8>)->Option<u32> {
    let file=unity_asset_binary::asset::parse_serialized_file(bytes).ok()?;
    // globalgamemanagers strips its type tree; do not use the general object
    // converter's partial/unknown QualitySettings properties as a valid mode.
    let (fields_before,bytes_after)=quality_layout(&file.unity_version)?;
    let info=file.objects_of_type(47).into_iter().next()?;
    quality_levels(&file.object_bytes(info).ok()?,fields_before,bytes_after)
}

pub(crate) fn bake(shader:&[u8],textures:&[Texture;5],constants:&[[f32;4];16],quality:u32)->Result<Vec<u8>,String> {
    bake_rows(shader,textures,constants,quality,true)
}
/// `source_order`: the readback flipped back to the row order of the authored textures (what a reader of a single
/// baked texture expects). `false` hands back **the rows as the GPU wrote them**, which is already the order a
/// Unity `Graphics.Blit` assignment ends up in — so the clothes create path takes this and skips
/// `flip_runtime_blit_v` afterwards, where the flip used to cost a PNG decode and encode per garment mesh
/// (34 of the ~49 flips in a six-card cold open; the whole flip pass is worth −10.2% at 8 threads, 2026-11-27,
/// Docs/CARD_OPEN_PERF_20261117.md 第四节). The two orders are the same pixels, so both are correct output;
/// what makes this safe is that nobody re-flips the one they asked for.
pub(crate) fn bake_rows(shader:&[u8],textures:&[Texture;5],constants:&[[f32;4];16],quality:u32,source_order:bool)->Result<Vec<u8>,String> {
    let described:Vec<Vec<u8>>=textures.iter().map(texture_key).collect();
    let numbers=bincode::serialize(&(constants.map(|c|c.map(f32::to_bits)),quality,source_order)).unwrap_or_default();
    let mut inputs:Vec<&[u8]>=vec![shader,&numbers];
    for (d,t) in described.iter().zip(textures) {inputs.push(d);inputs.push(&t.data);}
    gpu_memo(gpu_key("bake",&inputs),||bake_now(shader,textures,constants,quality,source_order))
}
fn bake_now(shader:&[u8],textures:&[Texture;5],constants:&[[f32;4];16],quality:u32,source_order:bool)->Result<Vec<u8>,String> {
    #[cfg(not(windows))] {let _=(shader,textures,constants,quality,source_order);return Err("native clothes GPU unavailable on this platform".into());}
    #[cfg(windows)] {
        let width=textures[4].width;let height=textures[4].height;
        let size=(width as usize).checked_mul(height as usize).and_then(|n|n.checked_mul(4)).ok_or("image overflow")?;
        let input:[Input;5]=std::array::from_fn(|i|{let t=&textures[i];Input{data:t.data.as_ptr(),size:t.data.len(),width:t.width,height:t.height,format:t.format,mips:t.mips,filter:t.sampling.filter as u32,wrap_u:t.sampling.wrap_u as u32,wrap_v:t.sampling.wrap_v as u32,aniso:t.aniso,bias:t.bias}});
        let mut output=vec![0;size];let mut error=[0u8;512];
        let t=std::time::Instant::now();
        let result=unsafe{ok_clothes_gpu_bake(shader.as_ptr(),shader.len(),input.as_ptr(),constants.as_ptr().cast(),width,height,quality,output.as_mut_ptr(),output.len(),error.as_mut_ptr(),error.len())};
        GPU_NANOS.fetch_add(t.elapsed().as_nanos() as u64,std::sync::atomic::Ordering::Relaxed);GPU_CALLS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        if result!=0 {return Err(String::from_utf8_lossy(&error[..error.iter().position(|&x|x==0).unwrap_or(error.len())]).into_owned());}
        let mut image=image::RgbaImage::from_raw(width,height,output).ok_or("invalid GPU readback")?;
        // The public bake returns source row order; the shared runtime Blit
        // conversion performs the final flip once when assigning the RT.
        if source_order {image::imageops::flip_vertical_in_place(&mut image);}
        crate::encode_png(&image).ok_or("PNG encoding failed".into())
    }
}

#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 #[cfg(windows)]
 fn texture_gpu_readback_preserves_srgb_source_rows_and_alpha() {
  let data=vec![32,188,188,73,80,128,255,191];
  let texture=Texture {data:data.clone(),width:1,height:2,format:29,mips:1,sampling:Default::default(),aniso:0,bias:0.};
  let png=texture_readback(texture.clone()).unwrap();
  assert_eq!(crate::teximg::load_from_memory(&png).unwrap().into_rgba8().into_raw(),data);
  let mut linear=texture;linear.format=28;linear.sampling.srgb=false;
  let png=texture_readback(linear).unwrap();
  let pixels=crate::teximg::load_from_memory(&png).unwrap().into_rgba8();
  assert_eq!(pixels.into_raw(),data);
  let pixels=crate::teximg::load_from_memory(&png).unwrap().into_rgba8();
  assert_eq!(pixels.get_pixel(0,0)[3],73);
 }
 /// A QualitySettings object in the layout of one Unity version, with the given (textureQuality, aniso) per level.
 fn fixture_layout(modes:&[(i32,i32)],fields_before:usize,bytes_after:usize)->Vec<u8>{
  let mut b=Vec::new();b.extend_from_slice(&0i32.to_le_bytes());b.extend_from_slice(&(modes.len() as i32).to_le_bytes());
  for &(texture,aniso) in modes {b.extend_from_slice(&4i32.to_le_bytes());b.extend_from_slice(b"Test");
   b.extend(std::iter::repeat_n(0u8,fields_before*4));
   b.extend_from_slice(&texture.to_le_bytes());b.extend_from_slice(&aniso.to_le_bytes());
   b.extend(std::iter::repeat_n(0u8,bytes_after));}
  b.extend_from_slice(&0i32.to_le_bytes());b
 }
 fn fixture(modes:&[(i32,i32)])->Vec<u8>{fixture_layout(modes,13,72)}
 /// The installed `globalgamemanagers` of a game, as bytes: `globalgamemanagers` strips its type tree, so the
 /// layout of QualitySettings has to be read off a real file per Unity version. Needs a game, hence ignored:
 /// `OK_QUALITY_FILE=<…/globalgamemanagers> cargo test --release --lib dump_quality_settings -- --ignored --nocapture`.
 #[test]
 #[ignore]
 fn dump_quality_settings_object() {
  let path=std::env::var("OK_QUALITY_FILE").expect("set OK_QUALITY_FILE to a globalgamemanagers path");
  let bytes=std::fs::read(&path).expect("read the file");
  let file=unity_asset_binary::asset::parse_serialized_file(bytes).expect("parse the serialized file");
  println!("unity_version={} path={path}",file.unity_version);
  let info=file.objects_of_type(47).into_iter().next().expect("a QualitySettings object");
  let raw=file.object_bytes(info).expect("its bytes");
  println!("object_bytes len={}",raw.len());
  for (i,chunk) in raw.chunks(16).enumerate() {
   let hex:Vec<String>=chunk.iter().map(|b|format!("{b:02x}")).collect();
   let ascii:String=chunk.iter().map(|&b|if (0x20..0x7f).contains(&b){b as char}else{'.'}).collect();
   println!("{:04x}  {:<47}  {ascii}",i*16,hex.join(" "));
  }
 }
 #[test]fn quality_layout_rejects_ambiguous_or_truncated_profiles(){
  assert_eq!(quality_levels(&fixture(&[(0,2),(0,2)]),13,72),Some(2));
  assert_eq!(quality_levels(&fixture(&[(0,0)]),13,72),Some(0));assert_eq!(quality_levels(&fixture(&[(0,1)]),13,72),Some(1));
  for b in [fixture(&[(0,2),(0,1)]),fixture(&[(1,2)]),fixture(&[(0,3)]),fixture(&[])]{assert_eq!(quality_levels(&b,13,72),None);}
  let mut b=fixture(&[(0,2)]);b.pop();assert_eq!(quality_levels(&b,13,72),None);
  let mut b=fixture(&[(0,2)]);b.push(0);assert_eq!(quality_levels(&b,13,72),None);
 }
 /// The 5.6 layout of Koikatsu 1, and the negative half of it: **the wrong layout has to fail, not answer.**
 #[test]fn quality_layout_is_per_unity_version_and_the_wrong_one_fails(){
  let (kk,kks)=((12usize,32usize),(13usize,72usize));
  assert_eq!(quality_layout("5.6.2f1"),Some(kk));
  assert_eq!(quality_layout("2019.4.9f1"),Some(kks));
  // An unknown version resolves to nothing at all: no default, no guessed layout.
  for version in ["","5.6","5.6b","5.5.0f1","2018.4.1f1","2019.3.15f1","2019.44.1f1","2022.3.8f1","x2019.4.9f1"] {
   assert_eq!(quality_layout(version),None,"{version} must not resolve to a layout");
  }
  let (kk_bytes,kks_bytes)=(fixture_layout(&[(0,2);6],kk.0,kk.1),fixture_layout(&[(0,2);6],kks.0,kks.1));
  assert_eq!(quality_levels(&kk_bytes,kk.0,kk.1),Some(2));
  assert_eq!(quality_levels(&kks_bytes,kks.0,kks.1),Some(2));
  // Six levels of either layout read under the other one land off the end of the object, or on a non-zero
  // textureQuality / an out-of-range mode. Either way: None.
  assert_eq!(quality_levels(&kk_bytes,kks.0,kks.1),None,"the KK file under the KKS layout must fail");
  assert_eq!(quality_levels(&kks_bytes,kk.0,kk.1),None,"the KKS file under the KK layout must fail");
 }
 /// Both installed games, from their own `globalgamemanagers`. Needs the games, hence ignored:
 /// `cargo test --release --lib installed_games_resolve -- --ignored --nocapture`.
 #[test]
 #[ignore]
 fn installed_games_resolve_their_quality_profile() {
  // Installations come from the environment, never from a path written here (see `test_support`):
  // `OK_KK_ROOT` is a Koikatsu 1 install (Unity 5.6), `OK_TEST_GAME_ROOT` a Koikatsu Sunshine one (2019.4).
  let mut checked=0;
  for (var,prefix) in [("OK_KK_ROOT","5.6."),("OK_TEST_GAME_ROOT","2019.4.")] {
   let Some(root)=std::env::var_os(var).map(std::path::PathBuf::from) else {println!("{var} unset: skipped");continue};
   let path=root.join("CharaStudio_Data/globalgamemanagers");
   if !path.is_file() {println!("{var}: no {} — skipped",path.display());continue}
   let bytes=std::fs::read(&path).unwrap_or_else(|e|panic!("read {}: {e}",path.display()));
   let file=unity_asset_binary::asset::parse_serialized_file(bytes).expect("parse");
   assert!(file.unity_version.starts_with(prefix),"{var}: unity {} is not {prefix}x",file.unity_version);
   println!("{var}={}: unity={} quality={:?}",root.display(),file.unity_version,quality(&root));
   assert_eq!(quality(&root),Some(2),"{} must resolve an unambiguous profile",root.display());
   checked+=1;
  }
  assert!(checked>0,"set OK_KK_ROOT and/or OK_TEST_GAME_ROOT for this test");
 }
}
