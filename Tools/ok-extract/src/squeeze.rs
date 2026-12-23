//! Her soft tissue pressed by rigid colliders (Docs/SOFT_BODY_SQUEEZE_PLAN.md; the C side is include/ok_extract.h, "Squeeze").

/// One rigid collider where the caller says it is this frame: her skeleton space, Unity metres.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct OkSqueezeCollider {
    /// 1 a rounded box, 2 a capsule along its own y, 0 skipped.
    pub kind: i32,
    pub id: i32,
    pub center: [f32; 3],
    /// Unit quaternion x, y, z, w.
    pub rot: [f32; 4],
    pub half: [f32; 3],
    pub radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct OkSqueezeParams {
    pub volume_keep: f32,
    /// Below 0: her card's.
    pub softness: f32,
    /// Phase 2.
    pub friction: f32,
    pub reserved: [f32; 5],
}
impl Default for OkSqueezeParams {
    fn default() -> Self { OkSqueezeParams { volume_keep: 0.9, softness: -1., friction: 0., reserved: [0.; 5] } }
}

pub const REGIONS: usize = 8;

/// What the last solve did: metres, cubic metres, milliseconds.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct OkSqueezeStats {
    pub struct_size: u32,
    pub body_part: i32,
    pub body_verts: u32,
    pub colliders: u32,
    pub solves: u32,
    pub revision: u32,
    pub contact_verts: u32,
    pub moved_verts: u32,
    pub region_verts: [u32; REGIONS],
    pub region_moved: [u32; REGIONS],
    pub max_depth_m: f32,
    pub max_move_m: f32,
    pub residual_depth_m: f32,
    pub cap_m: f32,
    pub dent_volume_m3: f32,
    pub bulge_volume_m3: f32,
    pub region_volume_m3: [f32; REGIONS],
    pub region_rest_m3: [f32; REGIONS],
    pub prepare_ms: f32,
    pub solve_ms: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_structs_are_as_the_header_says() {
        assert_eq!(std::mem::size_of::<OkSqueezeCollider>(), 52);
        assert_eq!(std::mem::size_of::<OkSqueezeParams>(), 32);
        assert_eq!(std::mem::size_of::<OkSqueezeStats>(), 4 * (8 + 16 + 6 + 16 + 2));
    }
}
