//! Optional native CPU trace bridge. The callback is registered once before
//! playback and must remain valid for the lifetime of the native module.
use std::sync::atomic::{AtomicUsize,Ordering};
type Callback=extern "C" fn(u32,i32);
static CALLBACK:AtomicUsize=AtomicUsize::new(0);

#[no_mangle]
pub extern "C" fn ok_set_cpu_trace_callback(callback:Option<Callback>)->i32{
    let Some(callback)=callback else{return -1;};
    let pointer=callback as usize;
    match CALLBACK.compare_exchange(0,pointer,Ordering::AcqRel,Ordering::Acquire){
        Ok(_)=>0,Err(existing)if existing==pointer=>0,Err(_)=>-1,
    }
}

pub(crate) struct Scope{callback:Option<Callback>,event:u32}
impl Scope{
    #[inline]
    pub(crate) fn new(event:u32)->Self{
        let pointer=CALLBACK.load(Ordering::Acquire);
        let callback=if pointer==0{None}else{Some(unsafe{std::mem::transmute::<usize,Callback>(pointer)})};
        if let Some(callback)=callback{callback(event,1);}
        Self{callback,event}
    }
}
impl Drop for Scope{
    #[inline]
    fn drop(&mut self){if let Some(callback)=self.callback{callback(self.event,0);}}
}

/// The events UE names (KKRustExtract.cpp `NativeTraceNames`): an id at or past it is dropped there without a word, so
/// a new scope that is not added to that table reads in Insights exactly like code that never ran (2026-12-16).
pub(crate) const NAMED_EVENTS:u32=92;

#[test]
fn every_native_scope_id_has_a_name_on_the_unreal_side(){
    let src=include_str!("../../../Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKRustExtract.cpp");
    let table=src.split("NativeTraceNames[]={").nth(1).and_then(|s|s.split("};").next()).expect("NativeTraceNames table");
    let names=table.matches("\"KK_Native").count() as u32;
    assert_eq!(names,NAMED_EVENTS,"KKRustExtract.cpp names {names} native events, native_profile says {NAMED_EVENTS}");
    // Every Scope::new(id) in the crate is below that count.
    let (mut worst,mut seen)=(0u32,0usize);
    let mut dirs=vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"),"/src"))];
    while let Some(dir)=dirs.pop(){
        for entry in std::fs::read_dir(&dir).unwrap().flatten(){
            let path=entry.path();
            if path.is_dir(){dirs.push(path);continue;}
            if path.extension().and_then(|e|e.to_str())!=Some("rs"){continue;}
            let text=std::fs::read_to_string(&path).unwrap();
            for piece in text.split("native_profile::Scope::new(").skip(1){
                if let Some(id)=piece.split(')').next().and_then(|n|n.trim().parse::<u32>().ok()){worst=worst.max(id);seen+=1;}
            }
        }
    }
    // The scan itself has to find the scopes it is about (a wrong path would pass with none).
    assert!(seen>=60,"only {seen} Scope::new calls found: the scan is not reading the crate");
    assert!(worst<NAMED_EVENTS,"Scope::new({worst}) has no name on the Unreal side ({NAMED_EVENTS} named)");
}
