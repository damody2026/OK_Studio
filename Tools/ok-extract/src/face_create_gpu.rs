//! Execute the installed create_skinface DXBC with authored mip chains.
use crate::{clothes_gpu::Texture, face_create::Inputs};

/// Sideloader.GetPng creates RGBA32 with mipmap=true. Unity's byte mip
/// generator truncates each horizontal average before the vertical average;
/// averaging four floating-point texels and rounding is a different chain.
pub(crate) fn png_texture(png:&[u8],mut sampling:crate::unity::TextureSampling)->Option<Texture> {
    let mut image=crate::teximg::load_from_memory(png).ok()?.into_rgba8();
    image::imageops::flip_vertical_in_place(&mut image);
    let (width,height)=image.dimensions();if width==0||height==0{return None;}
    let mut data=image.as_raw().clone();let mut mips=1;
    while image.width()>1||image.height()>1 {
        let (w,h)=((image.width()/2).max(1),(image.height()/2).max(1));
        image=image::RgbaImage::from_fn(w,h,|x,y| {
            let x0=(2*x).min(image.width()-1);let x1=(x0+1).min(image.width()-1);
            let y0=(2*y).min(image.height()-1);let y1=(y0+1).min(image.height()-1);
            image::Rgba(std::array::from_fn(|c| {
                let top=(image.get_pixel(x0,y0)[c] as u16+image.get_pixel(x1,y0)[c] as u16)/2;
                let bottom=(image.get_pixel(x0,y1)[c] as u16+image.get_pixel(x1,y1)[c] as u16)/2;
                ((top+bottom)/2) as u8
            }))
        });
        data.extend_from_slice(image.as_raw());mips+=1;
    }
    sampling.srgb=true;sampling.mip_count=mips as i32;
    Some(Texture{data,width,height,format:29,mips,sampling,aniso:1,bias:0.})
}

#[repr(C)]
struct Input { data:*const u8,size:usize,width:u32,height:u32,format:u32,mips:u32,
               filter:u32,wrap_u:u32,wrap_v:u32,aniso:u32,bias:f32 }
#[cfg(windows)]
extern "C" {
    fn ok_face_create_gpu_bake(shader:*const u8,size:usize,input:*const Input,constants:*const f32,
        width:u32,height:u32,quality:u32,forge_head:i32,output:*mut u8,output_size:usize,error:*mut u8,error_size:usize)->i32;
    fn ok_face_live_prepare(shader:*const u8,size:usize,input:*const Input,width:u32,height:u32,quality:u32,forge_head:i32,
        error:*mut u8,error_size:usize)->*mut std::ffi::c_void;
    fn ok_face_live_draw(set:*const std::ffi::c_void,constants:*const f32,output:*mut u8,output_size:usize,error:*mut u8,error_size:usize)->i32;
    fn ok_face_live_free(set:*mut std::ffi::c_void);
    fn ok_face_live_replace(set:*mut std::ffi::c_void,index:u32,input:*const Input,error:*mut u8,error_size:usize)->i32;
}

pub(crate) type Constants=[[f32;4];22];
/// The part of the constants a card's makeup sliders and colours decide (`Inputs::colors` order: skin, skin_sub, paint0,
/// cheek, lipline, mole, paint1). The open writes them through here and so does a live edit (live_face.rs).
pub(crate) fn write_card_constants(constants:&mut Constants,forge_head:bool,colors:&[[f32;4];7],paint_uv:&[[f32;4];2],mole_uv:[f32;4]) {
    let slots=if forge_head {[2,7,4,8,10,12,15]} else {[2,4,11,7,9,16,14]};
    for (slot,color) in slots.into_iter().zip(colors) {
        constants[slot]=std::array::from_fn(|c| if c<3 {crate::srgb_channel_to_linear(color[c])}else{color[c]});
    }
    let [paint0,paint1,mole]=if forge_head {[14,17,18]} else {[10,13,15]};
    constants[paint0]=paint_uv[0];constants[paint1]=paint_uv[1];constants[mole]=mole_uv;
}
pub(crate) fn constants(inputs:&Inputs<'_>,forge_head:bool)->Constants {
        let mut constants=[[0.;4];22];
        write_card_constants(&mut constants,forge_head,&inputs.colors,&inputs.paint_uv,inputs.mole_uv);
        let transform = |texture: &Option<crate::face_create::Texture<'_>>|
            texture.as_ref().map(|t| t.st).unwrap_or([1., 1., 0., 0.]);
        if forge_head {
            // Shader Forge/create_head in KK mm_base: CB0 is 22 vectors, and
            // each overlay has a texture transform in addition to its layout.
            constants[3] = inputs.main.st;
            constants[5] = transform(&inputs.paint[0]);
            constants[6] = transform(&inputs.mask);
            constants[9] = transform(&inputs.cheek);
            constants[11] = transform(&inputs.lipline);
            constants[13] = transform(&inputs.mole);
            constants[16] = transform(&inputs.paint[1]);
            constants[19] = inputs.cheek_uv;
            constants[20] = inputs.lipline_uv;
            constants[21] = transform(&inputs.paint_mask);
        } else {
            constants[3]=transform(&inputs.mask);
            constants[5]=inputs.main.st;constants[6]=inputs.cheek_uv;constants[8]=inputs.lipline_uv;
            constants[12]=transform(&inputs.paint_mask);
        }
        constants
}

fn native_input(t:&Texture)->Input {
    Input{data:t.data.as_ptr(),size:t.data.len(),width:t.width,height:t.height,
        format:t.format,mips:t.mips,filter:t.sampling.filter as u32,wrap_u:t.sampling.wrap_u as u32,
        wrap_v:t.sampling.wrap_v as u32,aniso:t.aniso,bias:t.bias}
}
fn native_inputs(textures:&[Texture;8])->[Input;8] {textures.each_ref().map(native_input)}
fn error_text(error:&[u8])->String {String::from_utf8_lossy(&error[..error.iter().position(|&b|b==0).unwrap_or(error.len())]).into()}

/// The composite's shader, textures and samplers on the device (`BakeSet`), drawn again for every new set of constants.
#[cfg(windows)]
pub(crate) struct Kept { set:*mut std::ffi::c_void,width:u32,height:u32 }
#[cfg(windows)]
// The set is immutable once made, and every use of the device holds clothes_gpu.cpp's GpuLock.
unsafe impl Send for Kept {}
#[cfg(windows)]
unsafe impl Sync for Kept {}
#[cfg(windows)]
impl Drop for Kept {fn drop(&mut self){unsafe{ok_face_live_free(self.set)}}}
#[cfg(windows)]
impl Kept {
    pub fn new(shader:&[u8],textures:&[Texture;8],width:u32,height:u32,quality:u32,forge_head:bool)->Result<Self,String> {
        let (native,mut error)=(native_inputs(textures),[0u8;512]);
        let set=unsafe{ok_face_live_prepare(shader.as_ptr(),shader.len(),native.as_ptr(),width,height,quality,i32::from(forge_head),error.as_mut_ptr(),error.len())};
        if set.is_null(){return Err(error_text(&error));}
        Ok(Self{set,width,height})
    }
    /// Texture `index` (as `new` was given them) becomes `texture` for the drawings after this.
    pub fn replace(&mut self,index:usize,texture:&Texture)->Result<(),String> {
        let mut error=[0u8;512];
        let result=unsafe{ok_face_live_replace(self.set,index as u32,&native_input(texture),error.as_mut_ptr(),error.len())};
        if result!=0{return Err(error_text(&error));}
        Ok(())
    }
    pub fn draw(&self,constants:&Constants)->Result<image::RgbaImage,String> {
        let (mut output,mut error)=(vec![0;self.width as usize*self.height as usize*4],[0u8;512]);
        let result=unsafe{ok_face_live_draw(self.set,constants.as_ptr().cast(),output.as_mut_ptr(),output.len(),error.as_mut_ptr(),error.len())};
        if result!=0{return Err(error_text(&error));}
        image::RgbaImage::from_raw(self.width,self.height,output).ok_or("invalid face readback".into())
    }
}

pub(crate) fn bake(shader:&[u8],textures:&[Texture;8],constants:&Constants,
                   width:u32,height:u32,quality:u32,forge_head:bool)->Result<image::RgbaImage,String> {
    #[cfg(not(windows))] { let _=(shader,textures,constants,width,height,quality,forge_head);return Err("D3D11 unavailable".into()); }
    #[cfg(windows)] {
        let native=native_inputs(textures);
        let size=(width as usize).checked_mul(height as usize).and_then(|s|s.checked_mul(4)).ok_or("image overflow")?;
        let mut output=vec![0;size];let mut error=[0u8;512];
        let result=unsafe {ok_face_create_gpu_bake(shader.as_ptr(),shader.len(),native.as_ptr(),constants.as_ptr().cast(),
            width,height,quality,i32::from(forge_head),output.as_mut_ptr(),output.len(),error.as_mut_ptr(),error.len())};
        if result!=0 {return Err(error_text(&error));}
        image::RgbaImage::from_raw(width,height,output).ok_or("invalid face readback".into())
    }
}
