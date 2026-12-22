//! Maker mesh sculpting, following the installed PregnancyPlus 7.8 controller.
//! Work is performed when settings change; ordinary animation still uses GPU skin.
#[allow(unused_imports)] use crate::gamefs::GamePath as _;
use crate::pose::{Mat4, mat_mul_pub, mat_inv_pub};
use crate::session::OkSession;
use std::collections::BTreeMap;

#[derive(Debug,Clone,PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(rename="GameplayEnabled")] pub enabled:bool,
    #[serde(flatten)] pub values:BTreeMap<String,f32>,
}
impl Default for Settings {fn default()->Self{Self{enabled:true,values:Default::default()}}}
impl Settings {pub fn get(&self,key:&str)->f32{self.values.get(key).copied().unwrap_or(0.)}}
#[derive(Clone,Default)]
pub struct Runtime {pub settings:Settings,pub original:Vec<(Vec<[f32;3]>,Vec<[f32;3]>)>,pub private:Vec<Option<(Vec<[f32;3]>,Vec<[f32;3]>)>>}
/// The belly bones the sculpt follows, and the bust bones it must not touch. **One list**: `apply` asks the
/// same question of the body skeleton and of a part's own private rig, and a second copy would let the two
/// drift apart with nothing noticing.
pub(crate) const BELLY:[&str;3]=["cf_s_spine02","cf_s_waist01","cf_s_waist02"];
pub(crate) const BUST:[&str;2]=["cf_s_bust03_L","cf_s_bust03_R"];
fn add(a:[f32;3],b:[f32;3])->[f32;3]{std::array::from_fn(|i|a[i]+b[i])}
fn sub(a:[f32;3],b:[f32;3])->[f32;3]{std::array::from_fn(|i|a[i]-b[i])}
fn mul(a:[f32;3],b:f32)->[f32;3]{a.map(|x|x*b)}
fn mag(a:[f32;3])->f32{a.iter().map(|x|x*x).sum::<f32>().sqrt()}
fn unit(a:[f32;3])->[f32;3]{let n=mag(a);if n>1e-8{mul(a,1./n)}else{[0.;3]}}
fn lerp(a:f32,b:f32,t:f32)->f32{a+(b-a)*t.clamp(0.,1.)}
fn mix(a:[f32;3],b:[f32;3],t:f32)->[f32;3]{std::array::from_fn(|i|lerp(a[i],b[i],t))}
fn slerp(a:[f32;3],b:[f32;3],t:f32)->[f32;3]{
 let t=t.clamp(0.,1.);let ua=unit(a);let ub=unit(b);let dot=ua.iter().zip(ub).map(|(a,b)|a*b).sum::<f32>().clamp(-1.,1.);
 let angle=dot.acos();if angle.sin().abs()<1e-5{return mix(a,b,t);}
 mul(add(mul(ua,((1.-t)*angle).sin()/angle.sin()),mul(ub,(t*angle).sin()/angle.sin())),lerp(mag(a),mag(b),t))
}
fn curve(keys:&[(f32,f32)],x:f32)->f32{
 if x<=keys[0].0{return keys[0].1;}for w in keys.windows(2){if x<=w[1].0{let t=(x-w[0].0)/(w[1].0-w[0].0);return lerp(w[0].1,w[1].1,t*t*(3.-2.*t));}}keys.last().unwrap().1
}
fn point(m:&Mat4,p:[f32;3])->[f32;3]{std::array::from_fn(|i|m[i][0]*p[0]+m[i][1]*p[1]+m[i][2]*p[2]+m[i][3])}

/// `(moved, max, sum)` in millimetres: how many of these rest positions differ, how far the furthest one
/// went and the total, so one line separates "did not move" from "moved far too little".
fn disp(now:&[[f32;3]],before:&[[f32;3]])->(usize,f32,f32){
 let (mut n,mut max,mut sum)=(0usize,0f32,0f32);
 for (a,b) in now.iter().zip(before) {
  if a==b {continue;}
  let d=mag(sub(*a,*b))*1000.;n+=1;sum+=d;if d>max {max=d;}
 }
 (n,max,sum)
}
pub fn sculpt(p:[f32;3],s:&Settings,cloth:f32)->[f32;3]{
 if !s.enabled||s.get("inflationSize")==0.{return p;}
 let r=0.13*(1.+s.get("inflationMultiplier"));if r<=1e-6{return p;}
 let base=[0.,0.97+0.155*0.97,0.];let center=add(base,[0.,s.get("inflationMoveY"),s.get("inflationMoveZ")]);
 let distance=mag(sub(p,center));if distance>=r+0.13/20.||distance<1e-7||p[2]< -0.045||p[1]<base[1]-0.13*1.5{return p;}
 let sphere=add(center,mul(unit(sub(p,center)),r+cloth));
 if distance>=mag(sub(sphere,center))||mag(sub(p,base))>mag(sub(sphere,base)){return p;}
 let mut v=sphere;let xy=mag([v[0]-center[0],v[1]-center[1],0.])/(0.26*5.);
 v[0]=lerp(v[0],p[0],xy);v[1]=lerp(v[1],p[1],xy);
 let shift=s.get("inflationShiftY");if shift!=0.{let amount=lerp(shift,shift/4.,((v[1]-center[1])/(distance*1.8)).abs());let shifted=add(v,[0.,amount,0.]);v=slerp(shifted,v,((v[0]-center[0]).abs()/(distance*3.)+0.1).abs());}
 v[2]+=lerp(0.,s.get("inflationShiftZ"),(v[2]-center[2])/(distance*2.));
 v[0]=center[0]+(v[0]-center[0])*(1.+s.get("inflationStretchX"));v[1]=center[1]+(v[1]-center[1])*(1.+s.get("inflationStretchY"));
 let edge=curve(&[(0.,0.),(0.25,0.001),(0.5,0.001),(0.75,0.2),(0.9,0.7),(1.,1.)],distance/r);
 let round=lerp(lerp(0.,s.get("inflationRoundness"),(v[2]-center[2]-0.045/2.)/r),0.,edge);
 v=add(v,mul(unit(sub(v,add(center,[0.,0.,r/3.]))),round));
 let y=v[1]-center[1];let x=v[0]-center[0];let taper=lerp(lerp(0.,s.get("inflationTaperY"),y.abs()/distance),0.,1.-x.abs()/distance)*x.signum()*y.signum();v[0]+=taper;
 let ty=lerp(0.,s.get("inflationTaperZ"),(v[1]-center[1]).abs()/distance)*(v[1]-center[1]).signum();
 let target=add(v,[0.,0.,ty]);v=mix(mix(v,target,(p[2]+0.045)/distance-distance/2.),target,(v[2]-center[2])/distance);
 let fat=s.get("inflationFatFold");if fat>0.{let height=s.get("inflationFatFoldHeight")*r;let d=(v[1]-(center[1]+height)).abs();
  if d<=r{v=slerp(p,v,d/r+fat-1.);let gap=s.get("inflationFatFoldGap");if gap!=0.{let y=v[1]-center[1]-height;let k=curve(&[(0.,0.),(0.1,0.15),(0.25,0.25),(0.5,0.7),(0.75,0.95),(1.,1.)],y.abs()/0.13);
   let side=lerp(0.,1.,((v[0]-center[0]).abs()-0.13/2.)/0.13);if k>1e-6{v[1]+=lerp(0.,lerp(lerp(y,0.,k),0.,side),(gap*0.66).abs()/k)*gap.signum();}}}
  if v[1]>center[1]+height{v=slerp(v,p,d/(r*1.5));}
 }
 v[1]-=r*lerp(0.,s.get("inflationDrop"),(v[2]-center[2])/(r*1.5));
 let sides=0.13/1.8+(r/2.5-0.13/1.8).max(0.)/3.;let z=p[2]+0.045;
 if z<=sides{v=mix(p,v,curve(&[(0.,0.),(0.25,0.15),(0.5,0.35),(0.7,0.7),(0.9,0.9),(1.,1.)],z/sides));}
 let top=base[1]+0.182;if p[1]>top{return p;}if p[1]>=top-0.091{v[2]=lerp(p[2],v[2],curve(&[(0.,0.),(0.25,0.1),(0.5,0.35),(0.75,0.9),(1.,1.)],(top-p[1])/0.091));}
 if mag([v[0],0.,v[2]])<mag([p[0],0.,p[2]]){v[0]=p[0];v[2]=p[2];}
 if distance>mag(sub(v,center))||mag(sub(p,base))>mag(sub(v,base)){return p;}
 if v[2]< -0.045||(p[2]>v[2]&&p[2]>center[2]){v[2]=p[2];}
 mix(p,v,s.get("inflationSize")/40.)
}

pub(crate) fn recalculate_normals(points:&[[f32;3]],indices:&[u32],fallback:&[[f32;3]])->Vec<[f32;3]>{
 let mut normals=vec![[0.;3];points.len()];for tri in indices.chunks_exact(3){let[a,b,c]=[tri[0] as usize,tri[1] as usize,tri[2] as usize];if a>=points.len()||b>=points.len()||c>=points.len(){continue;}
 let u=sub(points[b],points[a]);let v=sub(points[c],points[a]);let n=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];for i in[a,b,c]{normals[i]=add(normals[i],n);}}
 for(i,n)in normals.iter_mut().enumerate(){*n=if mag(*n)>1e-8{unit(*n)}else{fallback.get(i).copied().unwrap_or([0.,1.,0.])};}normals
}

/// `apply` would change no vertex: the same settings, or nothing applied yet and nothing to apply.
pub fn is_noop(session:&OkSession,settings:&Settings)->bool{
 let old=&session.editor_pregnancy.settings;
 (old.enabled==settings.enabled&&old.values.keys().chain(settings.values.keys()).all(|k|old.get(k)==settings.get(k)))
  ||(session.editor_pregnancy.original.is_empty()&&(!settings.enabled||settings.get("inflationSize")==0.))
}
/// **Which parts could be inflated at all, printed on the condition and not on the result.**
///
/// `moved=0` has many causes (the plugin is off, the size is 0, the filter dropped every vertex); a bone
/// count of 0 has one. So this prints the *premises* of the two filters below -- how many of the part's
/// bones are `BELLY` (`eligible`) and `BUST` (`excluded`), and how many of its vertices carry a weight on
/// a belly bone -- for the body and the garments, on **every** open, whether or not the card asks for an
/// inflation (`size=` says that). The body's own line is this diagnostic's liveness: a body with
/// `belly=0` means the premise reading itself is not wired, not that the body cannot be inflated.
///
/// The counts are needed because `BELLY` is **three bones** (`cf_s_spine02`, `cf_s_waist01`,
/// `cf_s_waist02`) and the body's skin is weighted on `cf_s_*`, while a garment may be weighted on the
/// joint bones instead -- in which case no garment vertex ever passes `eligible` and the belly grows
/// under clothes that never move (c12, `inflationSize=40`: Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md).
pub(crate) fn log_eligibility(session:&OkSession,size:f32){
 let Some(rest)=crate::skel_export::bind_body(session) else{
  crate::ok_log!("ok-extract: preg-eligible <no bind body> size={size}");return;};
 // **Not filtered by `skel_kind`.** The first version of this line was, and the garments printed nothing
 // at all -- which reads as "no garments on this card" and not as "the garments are a different kind".
 // The kind is in the line instead, because that is the thing being asked about.
 for part in session.parts.iter().filter(|p|p.role=="body"||p.role.starts_with("clothes")) {
  let belly=rest.names.iter().filter(|n|BELLY.contains(&n.as_str())).count();
  let bust=rest.names.iter().filter(|n|BUST.contains(&n.as_str())).count();
  let (mut on_belly,mut on_bust)=(0usize,0usize);
  for j in 0..part.rest_positions.len() {
   let Some(indices)=part.bone_idx.get(j) else{continue;};let Some(weights)=part.weights.get(j) else{continue;};
   let named=|set:&[&str]|indices.iter().zip(weights).any(|(b,w)|*w>0.
     &&rest.names.get(*b as usize).is_some_and(|n|set.contains(&n.as_str())));
   if named(&BELLY){on_belly+=1;}
   if named(&BUST){on_bust+=1;}
  }
  // **A private-rig part is judged on its own skeleton, not on the body's** -- that is what the branch at
  // the top of `apply` does, so the counts above (weights against the body bind skeleton) are the wrong
  // ruler for `kind=4`. These three read that branch's own premises: whether `editor_bind_source` yields
  // anything at all during an open, how many of the private rig's bone names are `BELLY`, and how many of
  // its vertices carry a weight on one.
  let (mut bind,mut priv_belly,mut priv_on_belly,mut priv_total)=("n/a",0usize,0usize,0usize);
  if let Some(runtime)=part.runtime_accessory.as_ref() {
   bind="no";
   if let Some((mesh,_))=runtime.editor_bind_source(&rest) {
    bind="yes";priv_total=mesh.rest_positions.len();
    if let Some(private)=&mesh.smr_skel {
     priv_belly=private.names.iter().filter(|n|BELLY.contains(&n.as_str())).count();
     for j in 0..mesh.rest_positions.len() {
      let Some(indices)=mesh.bone_idx.get(j) else{continue;};let Some(weights)=mesh.weights.get(j) else{continue;};
      if indices.iter().zip(weights).any(|(b,w)|*w>0.
        &&private.names.get(*b as usize).is_some_and(|n|BELLY.contains(&n.as_str()))){priv_on_belly+=1;}
     }
    }
   }
  }
  crate::ok_log!("ok-extract: preg-eligible part={} role={} kind={} private_rig={} inflated={} size={size} skel_bones={} belly={belly} bust={bust} verts_on_belly={on_belly}/{} verts_on_bust={on_bust} priv_bind={bind} priv_belly={priv_belly} priv_verts_on_belly={priv_on_belly}/{priv_total}",
   part.name,part.role,part.skel_kind,part.runtime_accessory.is_some(),
   part.skel_kind==1&&part.runtime_accessory.is_none(),
   rest.names.len(),part.rest_positions.len());
 }
}

pub fn apply(session:&mut OkSession,settings:&Settings)->bool{
 let old=&session.editor_pregnancy.settings;
 if old.enabled==settings.enabled&&old.values.keys().chain(settings.values.keys()).all(|k|old.get(k)==settings.get(k)){return false;}
 if session.editor_pregnancy.original.is_empty()&&(!settings.enabled||settings.get("inflationSize")==0.){session.editor_pregnancy.settings=settings.clone();return false;}
 if session.editor_pregnancy.original.is_empty(){session.editor_pregnancy.original=session.parts.iter().map(|p|(p.rest_positions.clone(),p.rest_normals.clone())).collect();}
 let Some(rest)=crate::skel_export::bind_body(session) else{return false;};
 let eligible:Vec<bool>=rest.names.iter().map(|n|BELLY.contains(&n.as_str())).collect();
 let excluded:Vec<bool>=rest.names.iter().map(|n|BUST.contains(&n.as_str())).collect();
 // The private-rig parts whose source this call replaced: their render geometry is re-solved below, so
 // that an open shows what a refresh would have shown.
 let mut resolved:Vec<usize>=Vec::new();
 for (i,part) in session.parts.iter_mut().enumerate(){
  // **Any part on a private rig, judged by its weights -- not by its role** (痛点 §7). Clothes worn in an
  // accessory slot ("服装饰品化叠穿") are `role=="accessory"` with a private rig, and before this they were
  // skipped by the `skel_kind!=1||runtime_accessory.is_some()` line below, so the belly grew under them.
  //
  // What keeps a pair of glasses out of this is not a role string, it is the mesh: a part whose private rig
  // does not even carry a belly bone can never be sculpted, so it is left alone before anything about it is
  // recorded or re-uploaded. Measured over C000..C011 before this line changed: 200 accessory parts with a
  // private rig, **3** of them carry a belly bone and belly-weighted vertices (all three `o_normal_a` on C001,
  // 2677 verts of which 734 are belly-weighted); the other 197 cannot move. The scan is
  // `diag_accessory_parts_that_carry_belly_weights`.
  if part.runtime_accessory.is_some(){
   let runtime=part.runtime_accessory.as_mut().unwrap();
   if let Some((mesh,matrices))=runtime.editor_bind_source(&rest)
    .filter(|(mesh,_)|mesh.smr_skel.as_ref().is_some_and(|s|s.names.iter().any(|n|BELLY.contains(&n.as_str())))){
    if session.editor_pregnancy.private.len()<=i {session.editor_pregnancy.private.resize(i+1,None);}
    let original=session.editor_pregnancy.private[i].get_or_insert_with(||(mesh.rest_positions.clone(),mesh.rest_normals.clone()));
    let mut changed=mesh.clone();changed.rest_positions.clone_from(&original.0);changed.rest_normals.clone_from(&original.1);
    if let Some(private)=&changed.smr_skel{
     for j in 0..changed.rest_positions.len(){
      let Some(indices)=changed.bone_idx.get(j) else{continue;};let Some(weights)=changed.weights.get(j) else{continue;};
      let allowed=indices.iter().zip(weights).any(|(b,w)|*w>0.&&private.names.get(*b as usize).is_some_and(|n|BELLY.contains(&n.as_str())));
      let excluded=indices.iter().zip(weights).any(|(b,w)|*w>0.&&private.names.get(*b as usize).is_some_and(|n|BUST.contains(&n.as_str())));
      if !allowed||excluded{continue;}
      let mut skin=[[0.;4];4];for(b,w)in indices.iter().zip(weights){if let Some(m)=matrices.get(*b as usize){for a in 0..4{for k in 0..4{skin[a][k]+=m[a][k]*w;}}}}
      let p=point(&skin,original.0[j]);let v=sculpt(p,settings,0.13/120.+0.13/100.*settings.get("inflationClothOffset"));
      if v!=p{changed.rest_positions[j]=point(&mat_inv_pub(&skin),v);}
     }
    }
    if changed.rest_positions!=original.0{changed.rest_normals=recalculate_normals(&changed.rest_positions,&changed.indices,&original.1);}
    changed.positions.clone_from(&changed.rest_positions);changed.normals.clone_from(&changed.rest_normals);
    // Both the native private GPU stream and inspection geometry use this source.
    if !settings.enabled||settings.get("inflationSize")==0.{part.rest_positions.clone_from(&session.editor_pregnancy.original[i].0);part.rest_normals.clone_from(&session.editor_pregnancy.original[i].1);}else{part.rest_positions.clone_from(&changed.rest_positions);part.rest_normals.clone_from(&changed.rest_normals);}
    // **The result end, and it only runs where `apply` does** (the OK-card path and the reader; the CLI
    // never calls `apply`). `preg-eligible` says whether a part *could* move; this says whether it did.
    // **A count alone cannot tell "it moved" from "it moved far too little".** The sphere `sculpt` works
    // against is a fixed constant (`base=[0., 0.97+0.155*0.97, 0.]`, `r=0.13*(1+inflationMultiplier)`), the
    // same for every part, so a garment moving an order of magnitude less than the body would mean the
    // displacement is being damped or undone somewhere, not that the garment has its own smaller sphere.
    let (moved,max_disp,sum_disp)=disp(&changed.rest_positions,&original.0);
    crate::ok_log!("ok-extract: preg-moved part={} role={} private_rig=true moved={moved}/{} max_disp={max_disp:.2}mm mean_disp={:.2}mm sphere=fixed",
     part.name,part.role,original.0.len(),if moved>0 {sum_disp/moved as f32} else {0.});
    runtime.replace_source(changed);
    // **The part's own arrays are what the open path builds the display from, and `replace_source` does not
    // touch them.** Only `query_private_geometry` fills them (from the runtime source), and on an open
    // nothing calls it: so the body -- whose `rest_positions` this function writes in place -- came out
    // inflated while every garment kept the geometry it was pushed with. A runtime re-apply looked right
    // only because the reader's refresh path queries them afterwards (B 线 2026-12-12, ERROR_LOG 264-265-F).
    resolved.push(i);
   }
   continue;
  }
  if part.skel_kind!=1||part.runtime_accessory.is_some(){continue;}
  let (source,normals)=&session.editor_pregnancy.original[i];part.rest_positions.clone_from(source);part.rest_normals.clone_from(normals);
  let (worlds,binds)=crate::skel_export::palettes(&rest,part);
  for j in 0..source.len(){let Some(indices)=part.bone_idx.get(j) else{continue;};let Some(weights)=part.weights.get(j) else{continue;};
   if !indices.iter().zip(weights).any(|(b,w)|*w>0.&&eligible.get(*b as usize)==Some(&true))||indices.iter().zip(weights).any(|(b,w)|*w>0.&&excluded.get(*b as usize)==Some(&true)){continue;}
   let mut skin=[[0.;4];4];for (b,w)in indices.iter().zip(weights){let b=*b as usize;if *w==0.||b>=worlds.len(){continue;}let m=mat_mul_pub(&worlds[b],&binds[b]);for a in 0..4{for k in 0..4{skin[a][k]+=m[a][k]*w;}}}
   let p=point(&skin,source[j]);let cloth=if part.role=="body"{0.}else{0.13/120.+0.13/100.*settings.get("inflationClothOffset")};
   let changed=sculpt(p,settings,cloth);if changed!=p{part.rest_positions[j]=point(&mat_inv_pub(&skin),changed);}
  }
  let (moved,max_disp,sum_disp)=disp(&part.rest_positions,source);
  crate::ok_log!("ok-extract: preg-moved part={} role={} private_rig=false moved={moved}/{} max_disp={max_disp:.2}mm mean_disp={:.2}mm sphere=fixed",
   part.name,part.role,source.len(),if moved>0 {sum_disp/moved as f32} else {0.});
  if part.rest_positions!=*source{
   let mut normal=vec![[0.;3];source.len()];for triangle in part.indices.chunks_exact(3){let [a,b,c]=[triangle[0] as usize,triangle[1] as usize,triangle[2] as usize];if a>=normal.len()||b>=normal.len()||c>=normal.len(){continue;}
    let u=sub(part.rest_positions[b],part.rest_positions[a]);let v=sub(part.rest_positions[c],part.rest_positions[a]);let cross=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];for k in[a,b,c]{normal[k]=add(normal[k],cross);}}
   for j in 0..normal.len(){if mag(normal[j])>1e-8{part.rest_normals[j]=unit(normal[j]);}}
  }
 }
 // Same call the reader's refresh makes (`ok_query_private_skin_geometry`): with it, the open path and the
 // refresh path produce the same garment geometry instead of two different ones.
 // **Each part's own number, because "it was re-solved" and "its geometry changed" are not the same
 // claim** -- and a part whose garment the belly does not reach must print 0 here, which is this line's
 // own negative arm (the shoes and the chest emblem do).
 // **The cost of the re-solve, because an open is always a cold read** (the user's rule: an open may not
 // cache per card, so what it spends has to be visible). Only the parts whose source this call replaced
 // are re-solved, so a card without Pregnancy+ pays nothing and this line does not print at all.
 let resolve_began=std::time::Instant::now();
 let mut solved=0usize;
 for index in resolved {
  let before=session.parts.get(index).map(|p|p.positions.clone()).unwrap_or_default();
  if !session.query_private_geometry(index){continue;}
  solved+=1;
  let Some(part)=session.parts.get(index) else{continue;};
  let (mut moved,mut max)=(0usize,0f32);
  for (a,b) in part.positions.iter().zip(&before) {
   let d=mag(sub(*a,*b))*1000.;if d>1e-6 {moved+=1;}if d>max {max=d;}
  }
  crate::ok_log!("ok-extract: preg-resolved part={} role={} moved={moved}/{} max_disp={max:.2}mm",
   part.name,part.role,before.len());
 }
 if solved>0 {crate::ok_log!("ok-extract: preg-resolved private parts re-solved={solved} in {:.1}ms",resolve_began.elapsed().as_secs_f64()*1000.);}
 session.editor_pregnancy.settings=settings.clone();session.skel_export=Some(crate::skel_export::build(session));true
}

#[cfg(test)] mod tests {
 use super::*;
 /// **Which accessory parts the belly judgment would let through, before the knife is anywhere near them**
 /// (plan 痛点 §7: "这一刀要先列出哪些饰品会被这个判断放行 ... 拍前登记预期"). One line per part, so the
 /// table can be compared with what the same cards do after the knife lands.
 ///
 /// It asks exactly what `apply` asks: does this part's private rig carry a belly bone at all, and how many of
 /// its vertices are weighted to one (and not to a bust bone). A part with 0 can never be sculpted -- that is
 /// the glasses-and-earrings case, and it is a property of the mesh, not of the role string.
 #[test]
 #[ignore = "diagnostic: which accessory parts carry belly weights (prints a table)"]
 fn diag_accessory_parts_that_carry_belly_weights(){
  let mut cards:Vec<std::path::PathBuf>=Vec::new();
  for n in 0..12 {cards.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../Content/CharacterCards/CrowdAPNG/C{n:03}.png")));}
  let (mut seen,mut with_bone,mut with_weights)=(0usize,0usize,0usize);
  for card in &cards {
   if !card.ok_is_file(){eprintln!("BELLYSCAN card={} missing",card.display());continue;}
   let Ok(session)=crate::oklib::open_test_card(card,0) else {eprintln!("BELLYSCAN card={} open failed",card.display());continue;};
   let Some(rest)=crate::skel_export::bind_body(&session) else {continue;};
   for part in session.parts.iter(){
    let Some(runtime)=&part.runtime_accessory else {continue;};
    if part.role.starts_with("clothes"){continue;}   // those already follow the belly today
    seen+=1;
    let Some((mesh,_))=runtime.editor_bind_source(&rest) else {
     eprintln!("BELLYSCAN card={} role={} name={} bind=none",card.file_name().unwrap().to_string_lossy(),part.role,part.name);continue;};
    let names:Vec<String>=mesh.smr_skel.as_ref().map(|s|s.names.clone()).unwrap_or_default();
    let bone=names.iter().any(|n|BELLY.contains(&n.as_str()));
    let mut belly_verts=0usize;
    for j in 0..mesh.rest_positions.len(){
     let (Some(indices),Some(weights))=(mesh.bone_idx.get(j),mesh.weights.get(j)) else {continue;};
     let allowed=indices.iter().zip(weights).any(|(b,w)|*w>0.&&names.get(*b as usize).is_some_and(|n|BELLY.contains(&n.as_str())));
     let excluded=indices.iter().zip(weights).any(|(b,w)|*w>0.&&names.get(*b as usize).is_some_and(|n|BUST.contains(&n.as_str())));
     if allowed&&!excluded{belly_verts+=1;}
    }
    if bone{with_bone+=1;}
    if belly_verts>0{with_weights+=1;}
    eprintln!("BELLYSCAN card={} role={} name={} verts={} belly_bone={} belly_verts={}",
     card.file_name().unwrap().to_string_lossy(),part.role,part.name,mesh.rest_positions.len(),bone,belly_verts);
   }
  }
  eprintln!("BELLYSCAN accessory_parts={seen} with_belly_bone={with_bone} with_belly_weights={with_weights}");
  assert!(seen>0,"no accessory parts with a private rig in these cards: the scan proves nothing");
 }
 #[test] fn every_control_changes_real_mesh_geometry_without_accumulation(){
  let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG/C000.png");
  let mut session=crate::oklib::open_test_card(&path,0).unwrap();
  let mut base=Settings::default();base.values.insert("inflationSize".into(),30.);base.values.insert("inflationMultiplier".into(),0.25);base.values.insert("inflationFatFold".into(),0.5);
  assert!(apply(&mut session,&base));
  let original=session.parts.iter().map(|p|p.rest_positions.clone()).collect::<Vec<_>>();
  for (key,value) in [("inflationSize",40.),("inflationMultiplier",0.6),("inflationRoundness",0.05),("inflationMoveY",0.05),("inflationMoveZ",0.03),("inflationStretchX",0.2),("inflationStretchY",0.15),("inflationShiftY",0.1),("inflationShiftZ",0.06),("inflationTaperY",0.06),("inflationTaperZ",0.06),("inflationDrop",0.7),("inflationClothOffset",8.),("inflationFatFold",1.5),("inflationFatFoldHeight",0.4),("inflationFatFoldGap",0.8)]{
   let mut changed=base.clone();changed.values.insert(key.into(),value);assert!(apply(&mut session,&changed));
   assert!(session.parts.iter().zip(&original).any(|(p,o)|p.rest_positions!=*o),"control {key} has no geometry effect");
   assert!(session.parts.iter().all(|p|p.rest_positions.iter().flatten().chain(p.rest_normals.iter().flatten()).all(|v|v.is_finite())),"control {key} creates invalid geometry");
   assert!(apply(&mut session,&base));assert_eq!(original,session.parts.iter().map(|p|p.rest_positions.clone()).collect::<Vec<_>>(),"control {key} accumulates deformation");
  }
 }
 /// **Clothes worn in an accessory slot follow the belly, and nothing else in that slot moves** (痛点 §7).
 ///
 /// The card is C001 because the scan says so: over C000..C011 it is the only one of 200 accessory parts with a
 /// private rig that carries belly weights (three instances of `o_normal_a`, 2677 verts / 734 belly-weighted).
 /// So this gate has both halves on one card -- the part that must move, and ~60 hair and ornament parts in the
 /// same slots that must not -- and it prints the denominator, because "no accessory moved" and "accessories are
 /// not reached at all" look identical without it.
 ///
 /// Arms (each one run and its output read, see §M of the plan): drop the per-vertex weight test ->
 /// the hair parts deform too; drop the belly-bone filter in front -> the same; keep the old role test ->
 /// `o_normal_a` moves no vertex.
 #[test]
 fn accessorised_clothes_follow_the_belly_and_other_accessories_do_not(){
  let path=&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG/C001.png");
  assert!(path.ok_is_file(),"native fixture missing");
  let mut session=crate::oklib::open_test_card(path,0).unwrap();
  let original:Vec<_>=session.parts.iter().map(|p|(p.rest_positions.clone(),p.rest_normals.clone())).collect();
  let mut settings=Settings::default();settings.values.insert("inflationSize".into(),40.);settings.values.insert("inflationMultiplier".into(),0.25);
  assert!(apply(&mut session,&settings));
  let rest=crate::skel_export::bind_body(&session).unwrap();
  // One row per accessory part on a private rig: how many of its vertices moved.
  let mut accessories=0usize;let mut moved:Vec<(String,usize)>=Vec::new();
  for (i,part) in session.parts.iter().enumerate(){
   let Some(runtime)=&part.runtime_accessory else {continue;};
   if part.role.starts_with("clothes"){continue;}
   accessories+=1;
   let count=match (runtime.editor_bind_source(&rest),session.editor_pregnancy.private.get(i).and_then(|p|p.as_ref())){
    (Some((mesh,_)),Some(before))=>mesh.rest_positions.iter().zip(&before.0).filter(|(a,b)|a!=b).count(),
    _=>0,
   };
   if count>0{moved.push((part.name.clone(),count));}
   // A part that cannot move is not recorded and not re-uploaded either: the belly-bone filter sits in front
   // of `editor_bind_source`'s bookkeeping, so a hair part costs nothing at all here.
   else{assert!(session.editor_pregnancy.private.get(i).and_then(|p|p.as_ref()).is_none(),
    "{} moved no vertex yet its source was recorded",part.name);}
  }
  assert!(accessories>20,"this card must carry a crowd of accessory parts, it has {accessories}");
  assert!(!moved.is_empty(),"clothes worn in an accessory slot must follow the belly ({accessories} accessory parts, none moved)");
  // Only the one the scan named, and every instance of it.
  assert!(moved.iter().all(|(name,_)|name=="o_normal_a"),
   "only the belly-weighted part may move, {accessories} accessory parts in total: {moved:?}");
  // **Pinned, because an upper bound has no teeth here**: 734 is how many vertices are belly-weighted, but the
  // sculpt itself only reaches the ones inside the belly sphere, so dropping the per-vertex weight test
  // leaves the count well under 734 (measured: 480/452/480 instead of 384/358/384 -- arm A). The three
  // numbers are what this card does today; a change in them is exactly when someone should look.
  //
  // Looked at on 2026-12-22: 384/358/384 became 320/292/324 when `skel_export::align_rest_to_binds` put the bust
  // chain's rest where the body mesh was bound (01d2bc644). The garment hangs from a bone near it, so its rest had
  // been out of place under the belly sphere. Checked against where the garment really is (posed vertices carried
  // back to the rest by the bone they follow): the vertices on cf_s_spine02 are 8.8 mm off (median, 21 mm at most)
  // with the aligned rest and 13.8 mm (52 mm) without; those on cf_s_waist01 are the same either way.
  assert_eq!(moved.iter().map(|(_,c)|*c).collect::<Vec<_>>(),vec![320usize,292,324],
   "the belly reaches a different set of vertices than when this was measured: {moved:?}");
  assert!(session.parts.iter().all(|p|p.rest_positions.iter().flatten().chain(p.rest_normals.iter().flatten()).all(|v|v.is_finite())));
  eprintln!("BELLYACC accessory_parts={accessories} moved={} rows={moved:?}",moved.len());
  // Off: every part back, byte for byte -- the newly reached ones included.
  settings.enabled=false;assert!(apply(&mut session,&settings));
  for (p,o) in session.parts.iter().zip(&original){assert_eq!(p.rest_positions,o.0);assert_eq!(p.rest_normals,o.1);}
 }
 #[test] fn portable_belly_updates_gpu_source_and_restores_exactly(){
  let path=&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG/C000.png");
  assert!(path.ok_is_file(),"native fixture missing");
  let mut session=crate::oklib::open_test_card(path,0).unwrap();
  let original:Vec<_>=session.parts.iter().map(|p|(p.rest_positions.clone(),p.rest_normals.clone())).collect();
  let mut settings=Settings::default();settings.values.insert("inflationSize".into(),40.);settings.values.insert("inflationMultiplier".into(),0.25);
  assert!(apply(&mut session,&settings));
  let rest=crate::skel_export::bind_body(&session).unwrap();
  let changes:Vec<_>=session.parts.iter().enumerate().filter_map(|(i,p)|{
   let count=if let Some(runtime)=&p.runtime_accessory{let(mesh,_)=runtime.editor_bind_source(&rest)?;let o=session.editor_pregnancy.private.get(i)?.as_ref()?;mesh.rest_positions.iter().zip(&o.0).filter(|(a,b)|a!=b).count()}
      else{p.rest_positions.iter().zip(&original[i].0).filter(|(a,b)|a!=b).count()};
   (count>0).then(||serde_json::json!({"role":p.role,"name":p.name,"vertices":count}))
  }).collect();
  assert!(changes.iter().any(|v|v["role"]=="body"),"body belly must deform: {changes:?}");
  assert!(changes.iter().any(|v|v["role"].as_str().is_some_and(|r|r.starts_with("clothes"))),"wearing clothes must follow belly: {changes:?}");
  assert!(session.parts.iter().all(|p|p.rest_positions.iter().flatten().chain(p.rest_normals.iter().flatten()).all(|v|v.is_finite())));
  let delta=session.parts.iter().map(|p|p.rest_positions.clone()).collect::<Vec<_>>();
  session.apply_anim_frame(0.2,0.);assert_eq!(delta,session.parts.iter().map(|p|p.rest_positions.clone()).collect::<Vec<_>>());
  settings.enabled=false;assert!(apply(&mut session,&settings));
  for(p,o)in session.parts.iter().zip(&original){assert_eq!(p.rest_positions,o.0);assert_eq!(p.rest_normals,o.1);}
  settings.enabled=true;assert!(apply(&mut session,&settings));
  assert_eq!(delta,session.parts.iter().map(|p|p.rest_positions.clone()).collect::<Vec<_>>());
  apply(&mut session,&Settings::default());
  for(p,o)in session.parts.iter().zip(&original){assert_eq!(p.rest_positions,o.0);assert_eq!(p.rest_normals,o.1);}
  std::fs::create_dir_all(crate::test_support::project_path!("Saved/Tests/EditorMods")).unwrap();
  std::fs::write(crate::test_support::project_path!("Saved/Tests/EditorMods/belly.json"),serde_json::to_vec_pretty(&serde_json::json!({"valid":true,"changes":changes,"exact_restore":true,"animation_preserves_source":true})).unwrap()).unwrap();
 }
}
