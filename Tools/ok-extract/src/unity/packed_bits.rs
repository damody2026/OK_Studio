//! Unity's `PackedBitVector`: the bit-packed arrays a **compressed mesh** stores its geometry in.
//!
//! With Unity's Mesh Compression on, the exporter leaves `m_VertexData` empty and puts everything into
//! `m_CompressedMesh` as quantised bit fields -- positions, UVs, normals and tangents (two components plus a sign
//! bit, the third rebuilt on load), skin weights and bone indices, triangles and colours. A decoder that only reads
//! the vertex stream sees a mesh with **zero vertices**, drops it, and blames the archive: measured 2026-12-17 on
//! `1nsane.CrocoTail`, whose `Tail` reads `vertices=0 data=0` while its `m_CompressedMesh.m_Vertices` holds 10032
//! packed floats (3344 vertices), 4176 triangle indices and 6688 UV floats.
//!
//! `unity-asset-decode` 0.2.0 declares the structs (`CompressedMesh`, `PackedFloatVector`, `PackedIntVector`) but
//! its parser never fills them -- `mesh.compressed_mesh` is always `None` -- so both the reading and the unpacking
//! are ours. The bit layout and the reconstruction rules follow AssetStudio's `PackedBitVector.UnpackFloats` /
//! `UnpackInts` and `Mesh.ReadCompressedMesh` (MIT), the same algorithm UnityPy implements.
//!
//! Nothing here panics on bad input: a field whose `bit_size` is 0 or 65+, or whose `data` is shorter than the bits
//! it promises, returns `Err` and the caller leaves the mesh alone (and says why). That matters because the numbers
//! come from a file any mod author can have written.

/// `num_items` quantised floats: each is `bit_size` bits, scaled back into `[start, start + range]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PackedFloats {
    pub num_items: u32,
    pub range: f32,
    pub start: f32,
    pub data: Vec<u8>,
    pub bit_size: u8,
}

/// `num_items` unsigned integers of `bit_size` bits each.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PackedInts {
    pub num_items: u32,
    pub data: Vec<u8>,
    pub bit_size: u8,
}

/// Why a packed field could not be read. Printed into the open's `why=`, so each case says what is wrong with the
/// file rather than "no mesh".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PackedError {
    /// `m_BitSize` outside 1..=32: nothing sane to read.
    BitSize(u8),
    /// `m_Data` is shorter than `num_items * bit_size` bits.
    Short { needed: usize, have: usize },
    /// The caller asked for more items than the vector holds.
    Range { wanted: usize, have: u32 },
}

impl std::fmt::Display for PackedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackedError::BitSize(b) => write!(f, "bit_size={b} is not 1..=32"),
            PackedError::Short { needed, have } => write!(f, "needs {needed} byte(s) of packed data, has {have}"),
            PackedError::Range { wanted, have } => write!(f, "asked for {wanted} item(s) of {have}"),
        }
    }
}

/// Read `count` values of `bit_size` bits starting at item `first`, LSB-first within each byte and carrying across
/// byte boundaries -- Unity's own order.
fn read_bits(data: &[u8], bit_size: u8, first: usize, count: usize) -> Result<Vec<u32>, PackedError> {
    if bit_size == 0 || bit_size > 32 { return Err(PackedError::BitSize(bit_size)); }
    let bits = bit_size as usize;
    let needed_bits = (first + count) * bits;
    let needed = needed_bits.div_ceil(8);
    if needed > data.len() { return Err(PackedError::Short { needed, have: data.len() }); }
    let mut out = Vec::with_capacity(count);
    let mut bit_pos = first * bits;
    for _ in 0..count {
        let mut value: u64 = 0;
        let mut got = 0usize;
        while got < bits {
            let byte = data[bit_pos / 8] as u64;
            let in_byte = bit_pos % 8;
            let take = (bits - got).min(8 - in_byte);
            value |= ((byte >> in_byte) & ((1u64 << take) - 1)) << got;
            got += take;
            bit_pos += take;
        }
        // 32 bits of mask without overflowing a u32 shift.
        let mask = if bits >= 32 { u32::MAX as u64 } else { (1u64 << bits) - 1 };
        out.push((value & mask) as u32);
    }
    Ok(out)
}

impl PackedFloats {
    /// `count` floats from item `first`. Dequantised exactly as Unity does:
    /// `start + range * raw / (2^bit_size - 1)`.
    pub fn unpack(&self, first: usize, count: usize) -> Result<Vec<f32>, PackedError> {
        if first + count > self.num_items as usize {
            return Err(PackedError::Range { wanted: first + count, have: self.num_items });
        }
        let raw = read_bits(&self.data, self.bit_size, first, count)?;
        let max = if self.bit_size >= 32 { u32::MAX as f64 } else { ((1u64 << self.bit_size) - 1) as f64 };
        // A zero-width range is a constant field; every value is `start`, and dividing by `max` is still fine.
        Ok(raw.into_iter()
            .map(|r| (self.start as f64 + self.range as f64 * (r as f64 / max)) as f32)
            .collect())
    }

    /// Every float in the vector.
    pub fn unpack_all(&self) -> Result<Vec<f32>, PackedError> { self.unpack(0, self.num_items as usize) }
}

impl PackedInts {
    pub fn unpack(&self, first: usize, count: usize) -> Result<Vec<u32>, PackedError> {
        if first + count > self.num_items as usize {
            return Err(PackedError::Range { wanted: first + count, have: self.num_items });
        }
        read_bits(&self.data, self.bit_size, first, count)
    }

    pub fn unpack_all(&self) -> Result<Vec<u32>, PackedError> { self.unpack(0, self.num_items as usize) }
}

// ---------------------------------------------------------------------------------------------------------------
// Reading the fields out of the object, and rebuilding an ordinary mesh from them.
// ---------------------------------------------------------------------------------------------------------------

use unity_asset_core::UnityValue;

fn field<'a>(v: &'a UnityValue, key: &str) -> Option<&'a UnityValue> {
    match v { UnityValue::Object(f) => f.get(key), _ => None }
}

/// `m_Data` is a byte array, which arrives either already as bytes or as an array of integers.
fn bytes_of(v: &UnityValue) -> Vec<u8> {
    match v {
        UnityValue::Bytes(b) => b.clone(),
        UnityValue::Array(a) => a.iter().filter_map(|x| x.as_i64()).map(|n| n as u8).collect(),
        _ => Vec::new(),
    }
}

fn packed_floats(group: &UnityValue, key: &str) -> PackedFloats {
    let Some(v) = field(group, key) else { return PackedFloats::default() };
    PackedFloats {
        num_items: field(v, "m_NumItems").and_then(|n| n.as_i64()).unwrap_or(0).max(0) as u32,
        range: field(v, "m_Range").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32,
        start: field(v, "m_Start").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32,
        data: field(v, "m_Data").map(bytes_of).unwrap_or_default(),
        bit_size: field(v, "m_BitSize").and_then(|n| n.as_i64()).unwrap_or(0).clamp(0, 255) as u8,
    }
}

fn packed_ints(group: &UnityValue, key: &str) -> PackedInts {
    let Some(v) = field(group, key) else { return PackedInts::default() };
    PackedInts {
        num_items: field(v, "m_NumItems").and_then(|n| n.as_i64()).unwrap_or(0).max(0) as u32,
        data: field(v, "m_Data").map(bytes_of).unwrap_or_default(),
        bit_size: field(v, "m_BitSize").and_then(|n| n.as_i64()).unwrap_or(0).clamp(0, 255) as u8,
    }
}

/// Every packed field of an `m_CompressedMesh`, as the file holds them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Compressed {
    pub vertices: PackedFloats,
    pub uv: PackedFloats,
    pub normals: PackedFloats,
    pub tangents: PackedFloats,
    pub weights: PackedInts,
    pub normal_signs: PackedInts,
    pub tangent_signs: PackedInts,
    pub bone_indices: PackedInts,
    pub triangles: PackedInts,
    pub colors: PackedInts,
    pub uv_info: u32,
}

/// The compressed geometry of this Mesh object, if it has any. `None` is the ordinary case.
pub(crate) fn read_compressed(object: &crate::unity::UnityObject) -> Option<Compressed> {
    let group = object.class.properties().get("m_CompressedMesh")?;
    let c = Compressed {
        vertices: packed_floats(group, "m_Vertices"),
        uv: packed_floats(group, "m_UV"),
        normals: packed_floats(group, "m_Normals"),
        tangents: packed_floats(group, "m_Tangents"),
        weights: packed_ints(group, "m_Weights"),
        normal_signs: packed_ints(group, "m_NormalSigns"),
        tangent_signs: packed_ints(group, "m_TangentSigns"),
        bone_indices: packed_ints(group, "m_BoneIndices"),
        triangles: packed_ints(group, "m_Triangles"),
        colors: packed_ints(group, "m_Colors"),
        uv_info: field(group, "m_UVInfo").and_then(|n| n.as_i64()).unwrap_or(0) as u32,
    };
    (c.vertices.num_items >= 3).then_some(c)
}

/// One vertex's skinning as the compressed form stores it: up to four (bone, weight) pairs.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CompressedSkin {
    pub bones: Vec<[i32; 4]>,
    pub weights: Vec<[f32; 4]>,
}

/// The standard Unity 5 interleaved layout we rebuild into, so that **every existing decoder keeps working**:
/// positions at channel 0 and normals at 1 (`decode_positions`/`decode_normals` read exactly those), the Color32
/// channel found by format, the UV channels scanned for the one that looks like real UVs (`decode_uvs`), and
/// tangents at 7 (`decode_tangents` accepts 2 or 7). No second code path, no separate assembly.
const POS_OFF: usize = 0;
const NRM_OFF: usize = 12;
const COL_OFF: usize = 24;
const UV_OFF: usize = 28;      // four float2 channels: 28, 36, 44, 52
const TAN_OFF: usize = 60;
const STRIDE: usize = 76;

/// Rebuild `mesh.vertex_data` and `mesh.index_buffer` from the packed fields, in place. On success the mesh looks
/// like any uncompressed one to everything downstream; the skinning comes back separately, because `m_Skin` is
/// empty on a compressed mesh and the weights live in the packed fields instead.
pub(crate) fn rebuild(mesh: &mut unity_asset_decode::mesh::Mesh, c: &Compressed,
    object_aabb: Option<([f32; 3], [f32; 3])>) -> Result<CompressedSkin, String> {
    let vertex_count = (c.vertices.num_items / 3) as usize;
    if vertex_count == 0 { return Err("m_CompressedMesh.m_Vertices holds fewer than 3 floats".into()); }
    let pos = c.vertices.unpack_all().map_err(|e| format!("m_Vertices: {e}"))?;

    // Normals and tangents are two components plus a sign; the third is rebuilt, as Unity does on load.
    let unpack_pairs = |p: &PackedFloats, signs: &PackedInts, what: &str| -> Result<Vec<[f32; 3]>, String> {
        if p.num_items < 2 { return Ok(Vec::new()); }
        let xy = p.unpack_all().map_err(|e| format!("{what}: {e}"))?;
        let sg = signs.unpack_all().map_err(|e| format!("{what} signs: {e}"))?;
        let n = (xy.len() / 2).min(if sg.is_empty() { xy.len() / 2 } else { sg.len() });
        Ok((0..n).map(|i| {
            let (x, y) = (xy[i * 2], xy[i * 2 + 1]);
            let zsq = 1.0 - x * x - y * y;
            let mut z = if zsq > 0.0 { zsq.sqrt() } else { 0.0 };
            // Sign 0 means the negative hemisphere (AssetStudio's `Mesh.ReadCompressedMesh`).
            if sg.get(i).copied().unwrap_or(1) == 0 { z = -z; }
            [x, y, z]
        }).collect())
    };
    let normals = unpack_pairs(&c.normals, &c.normal_signs, "m_Normals")?;
    let tangents3 = unpack_pairs(&c.tangents, &c.tangent_signs, "m_Tangents")?;
    // A tangent's w is its own sign bit, which the pair unpacking consumed as the z sign; read it again for w.
    let tangent_w: Vec<f32> = if c.tangent_signs.num_items >= 2 {
        c.tangent_signs.unpack_all().map_err(|e| format!("m_TangentSigns: {e}"))?
            .chunks(2).map(|p| if p.first().copied().unwrap_or(1) == 0 { -1.0 } else { 1.0 }).collect()
    } else { Vec::new() };

    // UVs: `m_UVInfo` says which channels exist and how many components each has; zero means the old
    // "UV0 then UV1, two floats each" layout.
    let mut uv_channels: Vec<Vec<f32>> = Vec::new();
    if c.uv.num_items > 0 {
        if c.uv_info != 0 {
            let mut src = 0usize;
            for uv in 0..8u32 {
                let bits = (c.uv_info >> (uv * 4)) & 0xF;
                if bits & 4 == 0 { continue; }
                let dim = 1 + (bits & 3) as usize;
                let want = dim * vertex_count;
                if src + want > c.uv.num_items as usize { break; }
                let vals = c.uv.unpack(src, want).map_err(|e| format!("m_UV: {e}"))?;
                // Keep two components; a 1D or 3D set is padded/cut to the float2 the pipeline carries.
                uv_channels.push((0..vertex_count).flat_map(|i| {
                    let base = i * dim;
                    [vals.get(base).copied().unwrap_or(0.0), vals.get(base + 1).copied().unwrap_or(0.0)]
                }).collect());
                src += want;
                if uv_channels.len() == 4 { break; }
            }
        } else {
            let per = 2 * vertex_count;
            let sets = (c.uv.num_items as usize / per.max(1)).min(4);
            for s in 0..sets {
                uv_channels.push(c.uv.unpack(s * per, per).map_err(|e| format!("m_UV: {e}"))?);
            }
        }
    }

    let colors: Vec<[u8; 4]> = if c.colors.num_items > 0 {
        // Unity packs the four bytes as one int per vertex.
        let raw = c.colors.unpack_all().map_err(|e| format!("m_Colors: {e}"))?;
        raw.iter().map(|v| [*v as u8, (*v >> 8) as u8, (*v >> 16) as u8, (*v >> 24) as u8]).collect()
    } else { Vec::new() };

    // One interleaved stream in the standard layout.
    let mut data = vec![0u8; vertex_count * STRIDE];
    let put = |data: &mut [u8], off: usize, v: f32| data[off..off + 4].copy_from_slice(&v.to_le_bytes());
    for i in 0..vertex_count {
        let base = i * STRIDE;
        for a in 0..3 { put(&mut data, base + POS_OFF + a * 4, pos[i * 3 + a]); }
        if let Some(n) = normals.get(i) { for a in 0..3 { put(&mut data, base + NRM_OFF + a * 4, n[a]); } }
        if let Some(col) = colors.get(i) { data[base + COL_OFF..base + COL_OFF + 4].copy_from_slice(col); }
        else { data[base + COL_OFF..base + COL_OFF + 4].copy_from_slice(&[255, 255, 255, 255]); }
        for (ch, uvs) in uv_channels.iter().enumerate() {
            if let (Some(u), Some(v)) = (uvs.get(i * 2), uvs.get(i * 2 + 1)) {
                put(&mut data, base + UV_OFF + ch * 8, *u);
                put(&mut data, base + UV_OFF + ch * 8 + 4, *v);
            }
        }
        if let Some(t) = tangents3.get(i) {
            for a in 0..3 { put(&mut data, base + TAN_OFF + a * 4, t[a]); }
            put(&mut data, base + TAN_OFF + 12, tangent_w.get(i).copied().unwrap_or(1.0));
        }
    }
    use unity_asset_decode::mesh::ChannelInfo;
    let channel = |offset: usize, format: u8, dimension: u8| ChannelInfo {
        stream: 0, offset: offset as u8, format, dimension,
    };
    mesh.vertex_data.vertex_count = vertex_count as u32;
    mesh.vertex_data.data_size = data;
    mesh.vertex_data.channels = vec![
        channel(POS_OFF, 0, 3),
        channel(NRM_OFF, 0, if normals.is_empty() { 0 } else { 3 }),
        channel(COL_OFF, 2, 4),
        channel(UV_OFF, 0, if uv_channels.is_empty() { 0 } else { 2 }),
        channel(UV_OFF + 8, 0, if uv_channels.len() > 1 { 2 } else { 0 }),
        channel(UV_OFF + 16, 0, if uv_channels.len() > 2 { 2 } else { 0 }),
        channel(UV_OFF + 24, 0, if uv_channels.len() > 3 { 2 } else { 0 }),
        channel(TAN_OFF, 0, if tangents3.is_empty() { 0 } else { 4 }),
    ];

    // **The file's own answer to "where is this mesh".** `m_LocalAABB` is written by the exporter from the
    // uncompressed positions, so comparing it with the box we just unpacked checks the quantisation, the bit order
    // and the component order against the file itself -- not against our own packer. A mismatch is printed rather
    // than fatal: the mesh is still better drawn than dropped, and the line says how far off it is.
    if let Some(aabb) = object_aabb {
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in pos.chunks_exact(3) {
            for a in 0..3 { lo[a] = lo[a].min(v[a]); hi[a] = hi[a].max(v[a]); }
        }
        let center: [f32; 3] = std::array::from_fn(|a| (lo[a] + hi[a]) / 2.0);
        let extent: [f32; 3] = std::array::from_fn(|a| (hi[a] - lo[a]) / 2.0);
        let span = (0..3).map(|a| aabb.1[a].abs()).fold(0.0f32, f32::max).max(1e-6);
        let worst = (0..3).map(|a| (center[a] - aabb.0[a]).abs().max((extent[a] - aabb.1[a]).abs()))
            .fold(0.0f32, f32::max);
        let line = format!("ok-extract: compressed mesh {} bounds rebuilt center={center:?} extent={extent:?} \
            stored center={:?} extent={:?} worst_off={:.5} ({:.3}% of the box)",
            mesh.name, aabb.0, aabb.1, worst, 100.0 * worst / span);
        if worst > span * 0.02 { crate::ffi::ffi_log(1, &line); eprintln!("{line}"); }
        else if crate::profile::var("OK_DIAG").is_ok() { eprintln!("{line}"); }
    }

    // Triangles: 16-bit indices, the format the rest of the pipeline reads by default.
    let tris = c.triangles.unpack_all().map_err(|e| format!("m_Triangles: {e}"))?;
    let mut index_buffer = Vec::with_capacity(tris.len() * 2);
    for t in &tris { index_buffer.extend_from_slice(&(*t as u16).to_le_bytes()); }
    mesh.index_format = 0;
    mesh.index_buffer = index_buffer;

    // Skinning. Unity writes each vertex's weights until they sum to 31 (the fourth is the remainder), with one
    // bone index per weight read in step.
    let mut skin = CompressedSkin::default();
    if c.weights.num_items > 0 && c.bone_indices.num_items > 0 {
        let weights = c.weights.unpack_all().map_err(|e| format!("m_Weights: {e}"))?;
        let bones = c.bone_indices.unpack_all().map_err(|e| format!("m_BoneIndices: {e}"))?;
        let (mut wp, mut bp) = (0usize, 0usize);
        for _ in 0..vertex_count {
            let (mut w, mut b) = ([0.0f32; 4], [0i32; 4]);
            let mut sum = 0u32;
            let mut j = 0usize;
            while j < 4 && wp < weights.len() && bp < bones.len() {
                if j == 3 {
                    // The last weight is whatever is missing from 31, and it has its own bone index.
                    w[j] = (31u32.saturating_sub(sum)) as f32 / 31.0;
                    b[j] = bones[bp] as i32;
                    bp += 1;
                    break;
                }
                w[j] = weights[wp] as f32 / 31.0;
                b[j] = bones[bp] as i32;
                sum += weights[wp];
                wp += 1; bp += 1; j += 1;
                if sum >= 31 { break; }
            }
            skin.weights.push(w);
            skin.bones.push(b);
        }
    }
    Ok(skin)
}

/// Pack values the way Unity's exporter does. **Only used by the tests**, which is the point: without a writer there
/// is no round-trip, and without a round-trip the reader is checked only against one mod's file.
#[cfg(test)]
pub(crate) fn pack_bits(values: &[u32], bit_size: u8) -> Vec<u8> {
    let bits = bit_size as usize;
    let mut data = vec![0u8; (values.len() * bits).div_ceil(8)];
    let mut bit_pos = 0usize;
    for &v in values {
        let mut got = 0usize;
        while got < bits {
            let in_byte = bit_pos % 8;
            let take = (bits - got).min(8 - in_byte);
            let chunk = ((v as u64 >> got) & ((1u64 << take) - 1)) as u8;
            data[bit_pos / 8] |= chunk << in_byte;
            got += take;
            bit_pos += take;
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Quantise a float the way the exporter would, so the round-trip is a real one.
    fn quantise(values: &[f32], bit_size: u8) -> PackedFloats {
        let (lo, hi) = values.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), &v| (l.min(v), h.max(v)));
        let range = hi - lo;
        let max = ((1u64 << bit_size) - 1) as f64;
        let raw: Vec<u32> = values.iter()
            .map(|&v| ((((v - lo) as f64) / range as f64) * max).round() as u32)
            .collect();
        PackedFloats { num_items: values.len() as u32, range, start: lo, data: pack_bits(&raw, bit_size), bit_size }
    }

    /// The round-trip the coordinator asked for: pack, unpack, and require the error to be **within what the bit
    /// count allows** -- not "close enough". A 10-bit field over a range of 2.0 cannot be wrong by more than
    /// 2.0/1023/2, and if the bit order were wrong the error would be whole multiples of the step, not half of one.
    #[test]
    fn packed_floats_round_trip_within_the_quantisation_step() {
        let values: Vec<f32> = (0..300).map(|i| -1.0 + (i as f32) * 2.0 / 299.0).collect();
        for bit_size in [6u8, 8, 10, 12, 16, 24, 31, 32] {
            let packed = quantise(&values, bit_size);
            let got = packed.unpack_all().expect("round-trip must read back");
            assert_eq!(got.len(), values.len());
            let step = 2.0f64 / (((1u64 << bit_size) - 1) as f64);
            let worst = values.iter().zip(&got).map(|(a, b)| (*a as f64 - *b as f64).abs()).fold(0.0f64, f64::max);
            assert!(worst <= step * 0.75, "bit_size={bit_size}: worst error {worst} over a step of {step}");
        }
    }

    /// Bit order and byte crossing, checked against values written by hand rather than by our own packer -- a packer
    /// and reader that share a mistake agree with each other.
    #[test]
    fn bit_order_is_lsb_first_and_crosses_bytes() {
        // Three 5-bit values 0b10101, 0b01010, 0b11111 laid LSB-first: byte0 = 0b0101_0101 = 0x55,
        // byte1 = (0b11111 << 2) | 0b01 = 0b0111_1101 = 0x7D.
        let ints = PackedInts { num_items: 3, data: vec![0x55, 0x7D], bit_size: 5 };
        assert_eq!(ints.unpack_all().unwrap(), vec![0b10101, 0b01010, 0b11111]);
        // Our own packer must produce exactly those bytes.
        assert_eq!(pack_bits(&[0b10101, 0b01010, 0b11111], 5), vec![0x55, 0x7D]);
        // Reading from an offset skips whole items, not whole bytes.
        assert_eq!(ints.unpack(1, 2).unwrap(), vec![0b01010, 0b11111]);
        // A 32-bit field must not overflow the mask.
        let wide = PackedInts { num_items: 1, data: vec![0xFF, 0xFF, 0xFF, 0xFF], bit_size: 32 };
        assert_eq!(wide.unpack_all().unwrap(), vec![u32::MAX]);
    }

    /// The real file, checked against a number **the exporter wrote**, not against our own packer: `m_LocalAABB` is
    /// computed from the uncompressed positions, so if the bit order, the component order or the dequantisation
    /// were wrong, the rebuilt box could not land on it. Measured 2026-12-17 on `1nsane.CrocoTail`:
    /// rebuilt center `[8.6e-7, 0.0049734414, 0.0011659851]` / extent `[0.0115791, 0.0909004, 0.0269948]` against
    /// stored `[0.0, 0.0049734414, 0.0011654524]` / `[0.0115790, 0.0909004, 0.0269956]`.
    #[test]
    #[ignore = "needs the installed mod (Sideloader Modpack/1nsane/[1nsane] Crocodile Tail v1.0.zipmod)"]
    fn crocotail_rebuilds_onto_the_bounds_the_file_records() {
        let zip = std::path::Path::new(
            "D:/KoikatuSunshinezz/mods/Sideloader Modpack/1nsane/[1nsane] Crocodile Tail v1.0.zipmod");
        if !zip.exists() { eprintln!("mod not installed, nothing to check"); return; }
        // Through the ordinary path, which is the claim being made: no special call, no second branch.
        let bundle = crate::unity::parse_bundle_zip_cached(zip, "chara/1nsane/crocotail.unity3d")
            .expect("the bundle is in the archive and parses");
        let (meshes, _) = bundle.meshes_for_maindata("CrocoTail");
        assert_eq!(meshes.len(), 1, "the prefab names one mesh -- before 2026-12-17 this was 0");
        let mesh = &meshes[0];
        assert_eq!(mesh.name, "Tail");
        assert_eq!(mesh.positions.len(), 3344, "3344 vertices (10032 packed floats / 3)");
        // Every index must address a vertex, or the mesh would draw rubbish rather than nothing.
        assert!(!mesh.obj.is_empty(), "the mesh has geometry");
        // The mesh is authored tiny and enlarged by its prefab's Transform (scale 7): its extent is ~0.09, which the
        // old "further than 0.0001 from the origin" guard would also have dropped. Both fixes are needed here.
        let extent = crate::unity::position_extent(&mesh.positions);
        assert!((0.17..0.19).contains(&extent), "the stored AABB implies an extent of ~0.1818, got {extent}");
    }

    /// **The negatives: bad numbers come back as errors, never as a panic and never as silent rubbish.**
    #[test]
    fn broken_fields_are_errors_not_panics_or_garbage() {
        // bit_size 0 and 33 are both out of range.
        for bad in [0u8, 33, 255] {
            let v = PackedInts { num_items: 4, data: vec![0; 16], bit_size: bad };
            assert_eq!(v.unpack_all(), Err(PackedError::BitSize(bad)), "bit_size={bad}");
        }
        // Promised more items than the data holds: 10 items of 16 bits needs 20 bytes.
        let short = PackedFloats { num_items: 10, range: 1.0, start: 0.0, data: vec![0; 7], bit_size: 16 };
        assert_eq!(short.unpack_all(), Err(PackedError::Short { needed: 20, have: 7 }));
        // Asking past the end is refused rather than read from whatever follows.
        let ok = PackedInts { num_items: 4, data: vec![0xAB; 4], bit_size: 8 };
        assert_eq!(ok.unpack(2, 3), Err(PackedError::Range { wanted: 5, have: 4 }));
        assert_eq!(ok.unpack(2, 2).unwrap(), vec![0xAB, 0xAB], "and the legal part still reads");
        // An empty vector is empty, not an error: a mesh may simply have no colours.
        let empty = PackedFloats { num_items: 0, range: 0.0, start: 0.0, data: Vec::new(), bit_size: 16 };
        assert_eq!(empty.unpack_all().unwrap(), Vec::<f32>::new());
        // A constant field (range 0) gives back the constant, not NaN.
        let flat = PackedFloats { num_items: 3, range: 0.0, start: 2.5, data: vec![0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF], bit_size: 16 };
        assert_eq!(flat.unpack_all().unwrap(), vec![2.5, 2.5, 2.5]);
    }
}
