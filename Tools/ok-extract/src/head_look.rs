//! Saved Studio FIX locals and bounded additive head tracking, applied before dynamics.
use crate::finalik::*;
use crate::pose::Skeleton;

#[derive(Default)]
pub(crate) struct HeadLook {
    pub target: Option<V3>,
    /// Native NeckLookControllerVer2 aBones order: neck, head; independent of camera tracking.
    pub fixed: Option<[Quat;2]>,
    yaw: f32,
    pitch: f32,
    away: Option<AwayLook>,
    /// Last check (degrees): face to the limited desired direction, and desired to the target (beyond the limits).
    pub last_error: Option<(f32, f32)>,
}

impl HeadLook {
    pub fn set_target(&mut self, target: V3, away: bool) {
        if away && self.away.is_none() { self.away = Some(AwayLook::default()); }
        if !away { self.away = None; }
        self.target = Some(target);
    }

    pub fn apply(&mut self, skeleton: &mut Skeleton, dt: f32) {
        self.apply_preserving_fk(skeleton,dt,&[]);
    }
    /// Studio's Neck FK forces look pattern FIX to freeze tracking, but its explicit
    /// bone rotations remain authoritative over the saved tracking locals.
    pub fn apply_preserving_fk(&mut self, skeleton: &mut Skeleton, dt: f32, fk: &[(String,[f32;3])]) {
        if let Some(rotations)=self.fixed {
            for (name,rotation) in ["cf_j_neck","cf_j_head"].into_iter().zip(rotations) {
                if fk.iter().any(|(bone,_)|bone.eq_ignore_ascii_case(name)) {continue;}
                if let Some(tf)=skeleton.tfs.values_mut().find(|tf|tf.name.eq_ignore_ascii_case(name)) {tf.rot=rotation;}
            }
            skeleton.rebuild_worlds();
            self.last_error=None;
            return;
        }
        let Some(target) = self.target else { return; };
        if let Some(away) = &mut self.away {
            away.apply(skeleton, target, dt, fk);
            self.last_error = None;
            return;
        }
        let mut state = [self.yaw, self.pitch];
        self.last_error = crate::dbone::head_look_world(skeleton, target, &mut state, dt);
        if self.last_error.is_some() { self.yaw = state[0]; self.pitch = state[1]; }
    }
    pub fn reset(&mut self) { self.target = None; self.yaw = 0.; self.pitch = 0.; self.away = None; self.last_error = None; }
}

/// Maker's AWAY state in both versions' oo_base NeckLookCalcVer2, in neck/head order.
const AWAY_YAW: [f32; 2] = [40.0, 20.0];
const AWAY_PITCH: f32 = 25.0;

#[derive(Default)]
struct AwayLook {
    angles: [[f32; 2]; 2],
    outside: bool,
    start: Option<[Quat; 2]>,
    elapsed: f32,
}

fn angle_around(from: V3, to: V3, axis: V3) -> f32 {
    let plane = |v| vsub(v, vmul(axis, vdot(axis, v)));
    let from = plane(from);
    let to = plane(to);
    vdot(axis, vcross(from, to)).atan2(vdot(from, to)).to_degrees()
}

fn away_yaw(yaw: f32, applied: f32) -> f32 {
    let end = AWAY_YAW.iter().sum::<f32>();
    let margin = 10.0;
    if yaw <= applied {
        if yaw <= end - margin { end } else { -end }
    } else if yaw >= -end + margin {
        -end
    } else {
        end
    }
}

impl AwayLook {
    fn apply(&mut self, skel: &mut Skeleton, target: V3, dt: f32, fk: &[(String,[f32;3])]) {
        use crate::pose::{mat_pos, mat_vec, world_of, world_rotation_of};
        use std::collections::HashMap;
        let id = |name: &str| skel.tfs.iter().find_map(|(id, tf)| tf.name.eq_ignore_ascii_case(name).then_some(*id));
        let (Some(neck), Some(head), Some(spine)) = (id("cf_j_neck"), id("cf_j_head"), id("cf_s_spine03")) else { return; };
        let mut worlds = HashMap::new();
        let neck_ref_id = id("NeckRef");
        let neck_ref = neck_ref_id.map(|bone| mat_pos(&world_of(bone, &skel.tfs, &mut worlds)))
            .unwrap_or_else(|| mat_vec(&world_of(spine, &skel.tfs, &mut worlds), [0., 0.1219171, 0.]));
        let aim_origin = id("aim").filter(|bone| skel.tfs[bone].parent == id("cf_s_head"))
            .map(|bone| mat_pos(&world_of(bone, &skel.tfs, &mut worlds)))
            .unwrap_or_else(|| mat_vec(&world_of(id("cf_s_head").unwrap_or(head), &skel.tfs, &mut worlds), [0., 0.07, 0.]));
        let head_rot = world_rotation_of(head, &skel.tfs);
        let head_ref_rot = world_rotation_of(id("HeadRef").unwrap_or(neck), &skel.tfs);
        let ref_rot = world_rotation_of(neck_ref_id.unwrap_or(spine), &skel.tfs);
        let forward = qrot(ref_rot, [0., 0., 1.]);
        let up = qrot(ref_rot, [0., 1., 0.]);
        let right = qrot(ref_rot, [1., 0., 0.]);
        let direction = vsub(target, neck_ref);
        let limit_margin = if self.outside { 0. } else { 10. };
        self.outside = angle_around(forward, direction, up).abs() > 80. + limit_margin ||
            angle_around(forward, direction, right).abs() > 90. + limit_margin;
        let mut remaining = [0., 0.];
        if !self.outside {
            let aim = vsub(target, aim_origin);
            let aim_rotation = id("cf_s_head").map_or(head_rot, |bone| world_rotation_of(bone, &skel.tfs));
            let adjusted = qrot(qmul(qfrom_to_rotation(qrot(aim_rotation, [0., 0., 1.]), aim), head_rot), [0., 0., 1.]);
            let yaw = angle_around(forward, adjusted, up);
            let yaw_forward = qrot(qangle_axis(yaw, up), forward);
            let pitch = angle_around(yaw_forward, adjusted, vnorm(vcross(up, yaw_forward)));
            let applied = self.angles[0][0] + self.angles[1][0];
            remaining = [away_yaw(yaw, applied), -pitch];
        }
        let start = *self.start.get_or_insert([skel.tfs[&neck].rot, skel.tfs[&head].rot]);
        self.elapsed = (self.elapsed + dt.max(0.)).min(1.);
        let t = self.elapsed;
        // The transition curve is the same unweighted Hermite segment in KK and KKS.
        let blend = (2.*t*t*t - 3.*t*t + 1.) * 0.002166748
            + (t*t*t - 2.*t*t + t) * 2.2096143 + (-2.*t*t*t + 3.*t*t);
        let step = (dt * 2.).clamp(0., 1.);
        for (index, bone, reference) in [(1, head, head_ref_rot), (0, neck, ref_rot)] {
            let yaw = remaining[0].clamp(-AWAY_YAW[index], AWAY_YAW[index]);
            let pitch = remaining[1].clamp(-AWAY_PITCH, AWAY_PITCH);
            remaining[0] -= yaw;
            remaining[1] -= pitch;
            let [old_yaw, old_pitch] = self.angles[index];
            let angles = [old_yaw + (yaw - old_yaw) * step, old_pitch + (pitch - old_pitch) * step];
            self.angles[index] = angles;
            if fk.iter().any(|(name,_)| name.eq_ignore_ascii_case(&skel.tfs[&bone].name)) { continue; }
            let desired = qmul(reference, qmul(qangle_axis(angles[0], [0., 1., 0.]), qangle_axis(angles[1], [1., 0., 0.])));
            let parent = skel.tfs[&bone].parent.map_or(IDENTITY, |id| world_rotation_of(id, &skel.tfs));
            skel.tfs.get_mut(&bone).unwrap().rot = qslerp(start[index], qmul(qinv(parent), desired), blend);
        }
        skel.rebuild_worlds();
    }
}

fn angles(local: V3) -> Option<(f32,f32)> {
    if !local.iter().all(|v| v.is_finite()) || vlen(local) < 0.05 { return None; }
    Some((local[0].atan2(local[2]).to_degrees().clamp(-65.,65.),
        local[1].atan2((local[0]*local[0]+local[2]*local[2]).sqrt()).to_degrees().clamp(-35.,35.)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_targets() {
        assert_eq!(angles([0.,0.,1.]), Some((0.,0.)));
        assert_eq!(angles([100.,100.,0.]), Some((65.,35.)));
        assert!(angles([0.;3]).is_none());
        assert!(angles([f32::NAN,0.,1.]).is_none());
        assert!(angles([0.,0.,-1.]).unwrap().0.abs() <= 65.);
    }

    #[test]
    fn maker_away_uses_separate_neck_and_head_limits() {
        use crate::pose::Tf;
        let bone = |name: &str, parent, pos| Tf {
            name: name.into(), parent, sibling_index: None, pos, rot: IDENTITY, scale: [1.; 3],
        };
        let mut skeleton = Skeleton {
            names: vec![], worlds: vec![], rest: vec![], smr_count: 3, source_mesh: 0,
            tfs: [
                (1, bone("cf_s_spine03", None, [0.; 3])),
                (2, bone("cf_j_neck", Some(1), [0., 0.12, 0.])),
                (3, bone("cf_j_head", Some(2), [0., 0.065, 0.])),
            ].into(), bone_ids: vec![1, 2, 3],
        };
        skeleton.rebuild_worlds();
        let base = skeleton.clone();
        for (target_x, sign) in [(-1., 1.), (1., -1.)] {
            let mut look = HeadLook::default();
            look.set_target([target_x, 0.2, 2.], true);
            for _ in 0..240 {
                skeleton = base.clone();
                look.apply(&mut skeleton, 1./60.);
            }
            for (id, expected) in [(2, 40.), (3, 20.)] {
                let facing = qrot(skeleton.tfs[&id].rot, [0.,0.,1.]);
                let yaw = facing[0].atan2(facing[2]).to_degrees();
                assert!((yaw - sign * expected).abs() < 0.02, "bone {id}: {yaw}");
            }
            look.set_target([target_x, 0.2, -2.], true);
            for _ in 0..240 {
                skeleton = base.clone();
                look.apply(&mut skeleton, 1./60.);
            }
            assert!(qdot(skeleton.tfs[&2].rot, IDENTITY) > 0.99999);
            assert!(qdot(skeleton.tfs[&3].rot, IDENTITY) > 0.99999);
        }
    }
    #[test]
    fn fresh_pose_tracking_is_bounded_and_disable_restores_animation() {
        use crate::pose::{Tf,ident};
        // head_look_world measures the body frame from the chest (spine03) and the shoulders (arm00_L/R).
        let bone=|name:&str,parent:Option<i64>,pos:[f32;3]|Tf{name:name.into(),parent,sibling_index:None,pos,rot:[0.,0.,0.,1.],scale:[1.;3]};
        let mut skeleton=Skeleton {names:vec![],worlds:vec![],rest:vec![],smr_count:6,
            tfs:[(1,bone("cf_j_neck",Some(4),[0.,0.1,0.])),(2,bone("cf_j_head",Some(1),[0.,0.1,0.])),(3,bone("hair_anchor",Some(2),[0.,0.,0.2])),
                (4,bone("cf_j_spine03",None,[0.;3])),(5,bone("cf_j_arm00_L",Some(4),[-0.2,0.05,0.])),(6,bone("cf_j_arm00_R",Some(4),[0.2,0.05,0.]))].into(),
            bone_ids:vec![1,2,3,4,5,6],source_mesh:0};
        skeleton.rebuild_worlds();skeleton.rest=vec![ident();6];let base=skeleton.clone();
        let mut look=HeadLook::default();look.target=Some([1.,0.4,1.]);
        for _ in 0..240 {skeleton=base.clone();look.apply(&mut skeleton,1./120.);}
        let forward=qrot(qmul(skeleton.tfs[&1].rot,skeleton.tfs[&2].rot),[0.,0.,1.]);
        assert!(forward[0]>0.6 && forward[2]>0.6,"head did not face target: {forward:?}");
        assert_ne!(skeleton.worlds[2],base.worlds[2],"attachment did not follow head");
        let held=skeleton.worlds.clone();for _ in 0..240 {skeleton=base.clone();look.apply(&mut skeleton,1./120.);}
        assert!(skeleton.worlds.iter().flatten().flatten().zip(held.iter().flatten().flatten()).all(|(a,b)|(a-b).abs()<1e-5),"tracking accumulated rotations");
        look.reset();skeleton=base.clone();look.apply(&mut skeleton,1./120.);assert_eq!(skeleton.worlds,base.worlds);
        look.target=Some([0.,0.,-10.]);skeleton=base;look.apply(&mut skeleton,0.);
        assert!(skeleton.worlds.iter().flatten().flatten().all(|v|v.is_finite()));assert!(look.yaw.abs()<=65.&&look.pitch.abs()<=35.);
    }
}

#[cfg(test)]
#[test]
fn saved_fix_respects_explicit_neck_fk_per_bone() {
    use crate::pose::{Skeleton,Tf};
    let tf=|name:&str,parent|Tf{name:name.into(),parent,sibling_index:None,pos:[0.;3],rot:[0.,0.,0.,1.],scale:[1.;3]};
    let mut sk=Skeleton{names:vec![],worlds:vec![],rest:vec![],smr_count:2,
        tfs:[(1,tf("cf_j_neck",None)),(2,tf("cf_j_head",Some(1)))].into(),bone_ids:vec![1,2],source_mesh:0};
    let fixed=[crate::pose::euler_deg_to_quat([10.,0.,0.]),crate::pose::euler_deg_to_quat([0.,15.,0.])];
    let fk=vec![("cf_j_neck".into(),[0.,22.899248,0.]),("cf_j_head".into(),[4.6806436,8.702961,342.8514])];
    let mut look=HeadLook::default();look.fixed=Some(fixed);
    crate::session::apply_user_fk(&mut sk,&fk);look.apply_preserving_fk(&mut sk,0.,&fk);
    for (id,(_,euler)) in [1,2].into_iter().zip(&fk) {assert_eq!(sk.tfs[&id].rot,crate::pose::euler_deg_to_quat(*euler));}
    look.apply_preserving_fk(&mut sk,0.,&fk[1..]);
    assert_eq!(sk.tfs[&1].rot,fixed[0]);assert_eq!(sk.tfs[&2].rot,crate::pose::euler_deg_to_quat(fk[1].1));
    look.apply_preserving_fk(&mut sk,0.,&[]);
    assert_eq!(sk.tfs[&1].rot,fixed[0]);assert_eq!(sk.tfs[&2].rot,fixed[1]);
}
