//! Thread-scoped extraction profile. Background appearance preparation must
//! extract under the canonical portable-export switches, but the process
//! environment is concurrently read (and toggled) by the live renderer.
//! Like `request_clothes_states`, a scope overrides only the current thread;
//! without a scope every read falls through to the process environment.
use std::{cell::RefCell,env::VarError,ffi::OsString};

/// Switches the established portable exporter sets before source extraction.
pub(crate) const PORTABLE_EXPORT:[&str;5]=["OK_GPU_SKIN","OK_SKELMESH","OK_NOPOSE","OK_UE_ANIM","OK_HEAD_GPUSKIN"];

thread_local! {
    static OVERRIDES:RefCell<Vec<(&'static str,Option<&'static str>)>>=const{RefCell::new(Vec::new())};
}

fn lookup(key:&str)->Option<Option<&'static str>>{
    OVERRIDES.with(|o|o.borrow().iter().rev().find(|(k,_)|*k==key).map(|(_,v)|*v))
}
pub(crate) fn var(key:&str)->Result<String,VarError>{
    match lookup(key){Some(Some(v))=>Ok(v.to_owned()),Some(None)=>Err(VarError::NotPresent),None=>std::env::var(key)}
}
pub(crate) fn var_os(key:&str)->Option<OsString>{
    match lookup(key){Some(v)=>v.map(OsString::from),None=>std::env::var_os(key)}
}

/// Restores the previous thread view on drop; scopes nest.
pub(crate) struct Scope(usize);
impl Drop for Scope{fn drop(&mut self){OVERRIDES.with(|o|o.borrow_mut().truncate(self.0));}}
pub(crate) fn scope(values:&[(&'static str,Option<&'static str>)])->Scope{
    OVERRIDES.with(|o|{let mut o=o.borrow_mut();let depth=o.len();o.extend_from_slice(values);Scope(depth)})
}
pub(crate) fn portable_export()->Scope{
    scope(&PORTABLE_EXPORT.map(|k|(k,Some("1"))))
}

#[cfg(test)]mod arm_announce_tests{
    use super::*;
    /// **The shape has to be the one the shoot greps for**, and the pattern lives in another tool, so this reads it
    /// from there instead of restating it (the gate would otherwise pin my copy of it). Liveness: the pattern must
    /// be found in that file, or this test checks nothing (reverse-armed 2026-12-11: breaking either the prefix in
    /// `arm_line` or the search string makes it red).
    #[test]
    fn an_arm_says_itself_in_the_shape_the_shoot_greps_for() {
        let lua = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Tools/kk_reader_shots.lua");
        let text = std::fs::read_to_string(&lua)
            .unwrap_or_else(|e| panic!("the shoot's arm report is this gate's other half: {} ({e})", lua.display()));
        // `for name, value in text:gmatch("OK arm (OK_[%w_]+)=([^%s:]+)")`
        assert!(text.contains("OK arm (OK_"), "`{}` no longer greps for `OK arm (OK_...` -- either the report was \
            rewritten (then this gate pins the wrong shape) or it stopped reading arms at all", lua.display());
        let l = arm_line("OK_HEAD_DETAIL_TAKEN_OFF", "1");
        assert_eq!(l, "OK arm OK_HEAD_DETAIL_TAKEN_OFF=1");
        // What that Lua pattern requires of the value: no whitespace, no `:` (it stops the capture).
        let value = l.rsplit_once('=').expect("the line carries NAME=VALUE").1;
        assert!(!value.is_empty() && !value.contains(':') && !value.chars().any(char::is_whitespace),
            "the value `{value}` would be cut or dropped by that pattern");
    }

    /// Once per distinct NAME=VALUE: once per process prints for the first card and then looks exactly like
    /// "no arm is on" for the rest of a twelve-card run.
    #[test]
    fn it_says_each_arm_once_and_a_changed_value_again() {
        let mut said = Vec::new();
        assert!(announce_once(&mut said, "OK_X", "1").is_some(), "the first time must say it");
        assert!(announce_once(&mut said, "OK_X", "1").is_none(), "the second time must stay quiet");
        assert!(announce_once(&mut said, "OK_X", "notint").is_some(), "a different value is a different arm state");
        assert!(announce_once(&mut said, "OK_Y", "1").is_some(), "another arm must not be swallowed by the first");
        assert_eq!(said.len(), 3, "{said:?}");
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn scope_is_thread_local_nested_and_restored(){
        let key="OK_PROFILE_TEST_SWITCH";std::env::remove_var(key);
        assert!(var(key).is_err());
        {
            let _a=scope(&[(key,Some("1"))]);assert_eq!(var(key).unwrap(),"1");
            std::thread::spawn(move||assert!(var(key).is_err(),"other threads keep the process view")).join().unwrap();
            {let _b=scope(&[(key,None)]);assert!(var(key).is_err());assert!(var_os(key).is_none());}
            assert_eq!(var(key).unwrap(),"1");
        }
        assert!(var(key).is_err());
        let _p=portable_export();
        for k in PORTABLE_EXPORT{assert_eq!(var(k).unwrap(),"1");}
        assert!(crate::sqlcache::env_sig().contains("OK_HEAD_GPUSKIN=1"));
    }
}

/// Where every OK_PROFILE line goes: stderr **and** the host's log. A windowed Unreal has no console, so
/// `eprintln!` alone is lost there and an open inside the game cannot be profiled at all (2026-11-24: that is why
/// the packaged reader's 6.9 s open had no breakdown). Same two ways as okstrict.rs's gap trace. Without a host
/// (the CLI, tests) `ffi_log` does nothing and this is just the eprintln.
/// **A diagnostic that both sides can hear.** UE's log collects the registered callback, so a bare `eprintln!`
/// is silent inside the reader and the game -- and "no warning" gets read as "did not happen" (AGENTS.md;
/// ERROR_LOG 2026-12-11). The CLI has no callback registered, so `ffi_log` alone is silent there. `line` writes
/// both, and this macro is the same thing in `eprintln!`'s shape so converting a call site is one token, not a
/// rewrite of its parentheses.
///
/// Measurement instruments that only ever run from the CLI (`APPEARANCE_PROFILE`, `COLOR_SPACE_ORACLE`) stay on
/// `eprintln!` on purpose: they would be noise in a reader log and nobody reads them there.
#[macro_export]
macro_rules! ok_log {
    ($($arg:tt)*) => { $crate::profile::line(format!($($arg)*)) };
}

pub(crate) fn line(text: String) {
    eprintln!("{text}");
    crate::ffi::ffi_log(0, &text);
}

/// **An arm that takes effect has to say so in the log the shoot reads back.** `Tools/kk_reader_shots.lua:671-686`
/// reports "which arms this run actually ran on" by grepping the reader's own log for `OK arm NAME=VALUE` --
/// deliberately not from `--launch-env`, because an arm that silently drops out would leave every table of that run
/// claiming a state it did not have (ERROR_LOG 264-67). An arm that never prints such a line is **invisible to that
/// report**, and the report then says `<none>` while the arm is on: a guarantee that looks exactly like a true one
/// (2026-12-11: `OK_HEAD_DETAIL_TAKEN_OFF`, an env-var arm, was in that blind spot).
///
/// `arm_line` is the shape, kept as a pure function so the gate can check it against the pattern in that Lua file.
pub(crate) fn arm_line(name: &str, value: &str) -> String { format!("OK arm {name}={value}") }

/// Says it once per distinct `NAME=VALUE`: once per process would print for the first card and then look exactly
/// like "no arm is on" for the rest of the run. Returns the line it said, or `None` when it already had.
fn announce_once(said: &mut Vec<String>, name: &str, value: &str) -> Option<String> {
    let line = arm_line(name, value);
    if said.iter().any(|s| *s == line) { return None; }
    said.push(line.clone());
    Some(line)
}

/// Both ways, like every other line the shoot reads: stderr **and** the host's log (a windowed Unreal has no
/// console, and the reader's log is where `kk_reader_shots` looks). Once per distinct text, for the reason in
/// `announce_once`.
pub(crate) fn say_once(text: String) {
    static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.iter().any(|s| *s == text) { return; }
    said.push(text.clone());
    drop(said);
    line(text);
}

/// An arm, in the shape the shoot greps for. **Only for real arms** (`OK_*` switches that change behaviour): the
/// shoot reports whatever matches that pattern as "an arm this run ran on", so a card value said this way would
/// claim an arm is on. Card values go through `say_once` with their own prefix.
pub(crate) fn announce_arm(name: &str, value: &str) { say_once(arm_line(name, value)); }

/// The keys whose value **some earlier instrument already printed as ours**: `extract.rs`'s
/// `body line pass _linetexon=`, and `session::from_mesh`'s `stage=as_delivered` for the detail scale. A writer
/// that replaces one of them later makes those readings disagree with what the material finally carries, and
/// **without a line here the disagreement has no author**.
///
/// 2026-12-11, why this exists: our CLI self-reported `_linetexon=1` for c09 (it printed `card.body_draw_add_line`,
/// the value *we computed at that point*) while the shoot read **0** off the live MID. The delivered value is read
/// at `session.rs`'s `mesh.mat.float("_linetexon")`, so **anything that writes the key between those two points
/// wins, and our self-report does not know it happened**. Both writers below can: `apply_me_floats` takes
/// **any** key the card's ME names (no whitelist), and `apply_me_shader_xml_defaults` writes the XML's keys after
/// a shader switch -- and the 12 KK reference cards' bodies do switch (to KKUTS).
/// `_ambientshadowG` is here as well as in the colour list: it is argued about as a scalar depth (`shadowDepth`)
/// and delivered as a colour, and a question asked about it must not miss by landing on the other half's list.
pub(crate) const LATE_WRITE_KEYS: [&str; 5] =
    ["_linetexon", "_linewidthG", "_DetailNormalMapScale", "_LineMask_ST", "_ambientshadowG"];

/// The **colour** half (2026-12-11). Same shape as `LATE_WRITE_KEYS`, and the list is written out here **so that
/// what it covers can be asserted** rather than assumed: a `late float write` was once sent to answer a question
/// about `_ambientshadowG`, which **was not in the float list at all** -- so one of the three branches written
/// down before that run was decided by the instrument's reach, not by the subject. A list nobody can check is a
/// list that answers by omission.
///
/// Covers what the shade/tone family is argued from: the body and face base colour (`_BaseColor`), the two KKUTS
/// shade colours, the main_skin shadow colour under both spellings, the per-material `_Color` (the drawn-line
/// families' delivered tint), and the ambient global.
pub(crate) const LATE_WRITE_COLOR_KEYS: [&str; 7] = ["_BaseColor", "_1st_ShadeColor", "_2nd_ShadeColor",
    "_ShadowColor", "_Color", "_shadowcolor", "_ambientshadowG"];

/// The line for a late colour write, or `None` for a key outside the list (pure, for the same reason as the
/// float version: the gate has to be able to check both halves).
pub(crate) fn late_write_color_line(stage: &str, role: &str, material: &str, key: &str,
    was: Option<[f32; 4]>, now: [f32; 4]) -> Option<String> {
    if !LATE_WRITE_COLOR_KEYS.iter().any(|k| key.eq_ignore_ascii_case(k)) { return None; }
    let fmt = |v: [f32; 4]| format!("({:.6},{:.6},{:.6},{:.6})", v[0], v[1], v[2], v[3]);
    Some(format!("ok-extract: late colour write stage={stage} key={key} role={role} material={material} \
        was={} now={}", was.map_or("none".into(), fmt), fmt(now)))
}

/// Says it when the key is one of `LATE_WRITE_COLOR_KEYS`. Once per distinct text, as for floats.
pub(crate) fn late_write_color(stage: &str, role: &str, material: &str, key: &str,
    was: Option<[f32; 4]>, now: [f32; 4]) {
    if let Some(text) = late_write_color_line(stage, role, material, key, was, now) { say_once(text); }
}

/// The line for a late write of one of `LATE_WRITE_KEYS`, or `None` for a key nobody self-reports early (pure, so
/// the gate can check both halves: that the four keys are covered and that an unrelated key stays silent).
pub(crate) fn late_write_line(stage: &str, role: &str, material: &str, key: &str, was: Option<f32>, now: f32)
    -> Option<String> {
    if !LATE_WRITE_KEYS.iter().any(|k| key.eq_ignore_ascii_case(k)) { return None; }
    Some(format!("ok-extract: late float write stage={stage} key={key} role={role} material={material} \
        was={was:?} now={now:.6}"))
}

/// Says it when the key is one of `LATE_WRITE_KEYS`. Once per distinct text: a card can name the same key on many
/// materials, and the thing the shoot needs to see is *that it happened and with what value*, not the count.
pub(crate) fn late_write(stage: &str, role: &str, material: &str, key: &str, was: Option<f32>, now: f32) {
    if let Some(text) = late_write_line(stage, role, material, key, was, now) { say_once(text); }
}

/// OK_PROFILE: total wall time and call count per named hot spot, printed and reset by `dump_spots` (once per
/// extraction), so nested helpers called from many places show their share without a sampling profiler.
pub(crate) struct Spot(&'static str,Option<std::time::Instant>);
static SPOTS:std::sync::Mutex<Vec<(&'static str,f64,u32)>>=std::sync::Mutex::new(Vec::new());
fn spots_on()->bool{static ON:std::sync::OnceLock<bool>=std::sync::OnceLock::new();*ON.get_or_init(||std::env::var_os("OK_PROFILE").is_some())}
pub(crate) fn spot(name:&'static str)->Spot{Spot(name,spots_on().then(std::time::Instant::now))}
impl Drop for Spot{fn drop(&mut self){
 let Some(start)=self.1 else{return};let ms=start.elapsed().as_secs_f64()*1000.;
 let mut spots=SPOTS.lock().unwrap_or_else(|e|e.into_inner());
 if let Some(row)=spots.iter_mut().find(|r|r.0==self.0){row.1+=ms;row.2+=1;}else{spots.push((self.0,ms,1));}
}}
pub(crate) fn dump_spots(){
 if !spots_on(){return;}
 let mut spots=std::mem::take(&mut *SPOTS.lock().unwrap_or_else(|e|e.into_inner()));
 spots.sort_by(|a,b|b.1.total_cmp(&a.1));
 for (name,ms,n) in spots{crate::profile::line(format!("ok-extract: SPOT {name:<32} {ms:>9.1}ms x{n}"));}
}

/// This thread's switch overrides, to apply on a helper thread doing part of the same extraction.
pub(crate) fn snapshot()->Vec<(&'static str,Option<&'static str>)>{OVERRIDES.with(|o|o.borrow().clone())}
