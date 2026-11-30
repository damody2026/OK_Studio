//! Breeding (配種): a child character card from two parents' cards.
//!
//! The child starts from one parent's card (the "base", drawn at random): her picture, outfits, accessories and the
//! plugin data that goes with them. Her body, face and hair (the card's `Custom` block: three msgpack maps, face, body
//! and hair) are mixed from both parents gene by gene:
//!
//! * shape sliders (`shapeValueFace`, `shapeValueBody`) each take their own point between the two parents' values, and
//!   now and then mutate a little past them;
//! * other numbers blend; colours (four floats) blend as one, and rarely shift;
//! * whole numbers (model ids: head, eyes, eyebrows, hair...) come from one parent: the hair from one parent as a whole
//!   (its parts were made together), the head with its skin, the eyes as a pair.
//!
//! A part from the other parent that is a mod part needs that parent's Sideloader entry: the child carries both
//! parents' face/body/hair entries (an entry only applies where the value is its `Slot`). The hair's Material Editor
//! rows follow the hair. Her name is put together from both names. An `okDn` chunk records the parents, the seed and
//! what came from whom; an `okId` chunk gives her her own identity. The same parents and seed give the same child.
//!
//! When either parent is an OK card the child is one too: both parents' packs and answers go into her card, which is
//! then sealed and made again (as an OK card wearing another card's outfit, `okclothes::file::wear_into`).

use rmpv::Value;
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::path::Path;

pub const DNA_CHUNK: &[u8; 4] = b"okDn";
const SIDELOADER: &str = "com.bepis.sideloader.universalautoresolver";
const MATERIAL_EDITOR: &str = "com.deathweasel.bepinex.materialeditor";
const KCOX: &str = "KCOX";
const HAIR_OBJECT: i64 = 3;

// ------------------------------------------------------------------ random

/// splitmix64: small, seedable, the same on every machine.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
    fn range(&mut self, lo: f64, hi: f64) -> f64 { lo + (hi - lo) * self.unit() }
    fn chance(&mut self, p: f64) -> bool { self.unit() < p }
    fn normal(&mut self) -> f64 {
        let (u, v) = (self.unit().max(1e-12), self.unit());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

// --------------------------------------------------------------- msgpack

fn encode(v: &Value) -> Vec<u8> { let mut b = Vec::new(); let _ = rmpv::encode::write_value(&mut b, v); b }
fn decode(b: &[u8]) -> Option<Value> { rmpv::decode::read_value(&mut Cursor::new(b)).ok() }
fn map_get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> { v.as_map()?.iter().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v) }
fn map_set(v: &mut Value, key: &str, value: Value) {
    if !v.is_map() { *v = Value::Map(Vec::new()); }
    let Value::Map(m) = v else { unreachable!() };
    match m.iter_mut().find(|(k, _)| k.as_str() == Some(key)) { Some((_, slot)) => *slot = value, None => m.push((key.into(), value)) }
}
fn unbin(v: &Value) -> Value { match v { Value::Binary(b) => decode(b).unwrap_or(Value::Nil), other => other.clone() } }
fn as_f64(v: &Value) -> Option<f64> { match v { Value::F32(x) => Some(*x as f64), Value::F64(x) => Some(*x), _ => None } }
fn like(v: &Value, x: f64) -> Value { if matches!(v, Value::F32(_)) { Value::F32(x as f32) } else { Value::F64(x) } }

/// The `Custom` block's sections: `[u32 length][msgpack]` repeated (face, body, hair), or one map holding the three.
enum Form { Prefixed, Single }
fn sections(raw: &[u8]) -> Result<(Vec<Value>, Form), String> {
    if let Some(v) = decode(raw) {
        if map_get(&v, "face").is_some() && encode(&v).len() == raw.len() {
            let parts = ["face", "body", "hair"].iter().map(|k| map_get(&v, k).cloned().ok_or("Custom section missing")).collect::<Result<Vec<_>, _>>()?;
            return Ok((parts, Form::Single));
        }
    }
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let n = u32::from_le_bytes(raw.get(pos..pos + 4).ok_or("Custom block cut short")?.try_into().unwrap()) as usize;
        pos += 4;
        out.push(decode(raw.get(pos..pos + n).ok_or("Custom block cut short")?).ok_or("Custom section is not msgpack")?);
        pos += n;
    }
    if out.len() < 3 { return Err(format!("Custom block has {} sections", out.len())); }
    Ok((out, Form::Prefixed))
}
fn write_sections(parts: &[Value], form: &Form) -> Vec<u8> {
    match form {
        Form::Single => encode(&Value::Map(["face", "body", "hair"].iter().zip(parts).map(|(k, v)| ((*k).into(), v.clone())).collect())),
        Form::Prefixed => parts.iter().flat_map(|v| { let b = encode(v); [(b.len() as u32).to_le_bytes().to_vec(), b].concat() }).collect(),
    }
}

// ------------------------------------------------------------------ genes

/// What the mixing decided: per group, whether the father's (`true`) or the mother's value was taken; per whole-number
/// field ("face.pupil.0.id"), whose value it has (None: both had it).
struct Mixer { rng: Rng, picks: BTreeMap<String, bool>, sources: BTreeMap<String, Option<bool>>, forced: BTreeMap<String, bool>,
    /// Groups (`group`) whose parent is settled before the draw: the hair of a parent whose own hairstyle cannot be
    /// shown is no hair at all, so it comes from the other one (`file::breed_whole`).
    groups: BTreeMap<String, bool>,
    /// Recessive (carried) alleles: what each parent holds unseen, per field ("face.pupil.0.id"), read from her `okDn`
    /// (`alleles`); `.0` the mother's, `.1` the father's. A card that is not a bred child has none, and then nothing
    /// here draws or decides anything -- the same seed makes the same child it did before this existed.
    carried: (BTreeMap<String, Value>, BTreeMap<String, Value>),
    /// Which allele a parent passes on, decided once per gene group per side (`group#mother`).
    contributed: BTreeMap<String, bool>,
    /// What the child herself carries unseen: the allele of the pair she did not express.
    hidden: BTreeMap<String, Value>,
    /// Fields where what she shows is a gene that skipped a generation: her parent carried it without showing it.
    surfaced: std::collections::BTreeSet<String> }


/// Fields whose `0` really is "nothing there". **Not every id 0 is nothing**: `face.headId` 0 is a real head, and
/// `face.foregroundEyes` 0 is a setting turned off, so this is a named list rather than a rule about the number 0.
/// A hair slot's 0 is the one that matters most -- it is the `p_dummy` entry, and it is why a child came out bald.
fn absent_at_zero(key: &str) -> bool {
    matches!(key, "face.moleId" | "face.lipLineId" | "face.baseMakeup.cheekId" | "face.baseMakeup.lipId"
        | "face.baseMakeup.eyeshadowId" | "face.eyeshadowId" | "face.cheekId")
        || (key.starts_with("hair.parts.") && key.ends_with(".id"))
}

/// 有壓過無 (2026-11-28, Docs/OK_BREEDING.md): where one of the two alleles is **nothing** -- no hair in that slot,
/// no mole, no lipstick -- and the other is an actual part, the part is what shows, and the nothing is carried like
/// any other recessive allele. `Some(true)`: the father's allele is the present one, `Some(false)`: the mother's,
/// `None`: both are present or both are nothing, and the ordinary draw decides.
///
/// This is the only dominance rule with anything in the data behind it (the "none" entry of a list is a thing the
/// card itself names: id 0 in the fields above, `なし`, or an empty name). Nothing says head 12 beats head 7, and
/// none is invented.
fn present_over_absent(key: &str, mother: &Value, father: &Value) -> Option<bool> {
    let absent = |v: &Value| match v {
        Value::String(s) => matches!(s.as_str(), Some("") | Some("なし")),
        Value::Integer(n) => n.as_i64() == Some(0) && absent_at_zero(key),
        _ => false,
    };
    match (absent(mother), absent(father)) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// The group a whole-number field belongs to: decided once for all of it.
fn group(section: &str, path: &str) -> String {
    let top = path.split(['.', '[']).next().unwrap_or(path);
    match (section, top) {
        ("hair", _) => "hair".into(),
        ("face", "headId" | "skinId" | "detailId") => "face.head".into(),
        ("body", "skinId" | "detailId") => "body.skin".into(),
        _ => format!("{section}.{top}"),
    }
}

impl Mixer {
    /// The allele one parent passes on for this field: what she shows, or what she carries unseen.
    ///
    /// A parent holds two alleles of a gene -- the one her card shows and the one her own parents gave her that she
    /// did not express (`okDn`'s `alleles`) -- and passes on one of them, drawn **once per gene group** so a gene
    /// whose parts were made together (the hair, the eyes as a pair) stays whole. A card that is not a bred child
    /// carries nothing, and then this draws nothing and returns what she shows: **a pair with no carried alleles
    /// consumes exactly the randomness it did before carriers existed and makes the same child.**
    ///
    /// A forced field (`file::breed_whole`'s retry, after a child could not be opened) uses what the parents show,
    /// never a carried allele: that retry is the way out when a resurfaced grandparent's part has no Sideloader
    /// entry in either parent (`sideloader_select` keeps only the parents' own).
    fn allele(&mut self, section: &str, path: &str, key: &str, shown: &Value, from_father: bool) -> (Value, bool) {
        if !matches!(section, "face" | "body" | "hair") { return (shown.clone(), false) }
        if self.forced.contains_key(key) { return (shown.clone(), false) }
        let carried = if from_father { self.carried.1.get(key) } else { self.carried.0.get(key) };
        let Some(carried) = carried.cloned() else { return (shown.clone(), false) };
        if carried == *shown { return (shown.clone(), false) }
        let g = format!("{}#{}", group(section, path), if from_father { "father" } else { "mother" });
        let take = match self.contributed.get(&g) {
            Some(&take) => take,
            None => { let take = self.rng.chance(0.5); self.contributed.insert(g, take); take }
        };
        if take { (carried, true) } else { (shown.clone(), false) }
    }
    fn pick(&mut self, group: String) -> bool {
        if let Some(&picked) = self.picks.get(&group) { return picked; }
        let settled = self.groups.get(&group).copied();
        // (drawn even for a settled group, exactly once per group as before: the seed's later genes must not move)
        let drawn = self.rng.chance(0.5);
        *self.picks.entry(group).or_insert(settled.unwrap_or(drawn))
    }
    fn blend(&mut self, a: f64, b: f64, shape: bool) -> f64 {
        let w = if shape { self.rng.range(0.1, 0.9) } else { self.rng.range(0.25, 0.75) };
        let mut x = a + (b - a) * w;
        if shape {
            // A mutation now and then: past both parents a little, within the slider's extended range.
            if self.rng.chance(0.06) { x += self.rng.normal() * 0.12; }
            let (lo, hi) = (a.min(b) - 0.2, a.max(b) + 0.2);
            x = x.clamp(lo.max(-1.0), hi.min(2.0));
        }
        x
    }
    /// A colour between the parents'. Hair colours mix in HSV (the user, 2026-11-22: 髮色要用 HSV 混，才不會愈混愈黑):
    /// RGB halfway between two saturated colours is greyer and darker, and generations of it went black.
    fn colour(&mut self, a: &[Value], b: &[Value], hsv: bool) -> Vec<Value> {
        let w = self.rng.range(0.2, 0.8);
        let shift = self.rng.chance(0.05);
        let jitter: Vec<f64> = (0..a.len()).map(|_| if shift { self.rng.normal() * 0.06 } else { 0.0 }).collect();
        let f = |v: &[Value], i: usize| v.get(i).and_then(as_f64).unwrap_or(0.0);
        let rgb = (hsv && a.len() >= 3 && b.len() >= 3).then(|| hsv_mix([f(a, 0), f(a, 1), f(a, 2)], [f(b, 0), f(b, 1), f(b, 2)], w));
        a.iter().zip(b).enumerate().map(|(i, (x, y))| {
            let (p, q) = (as_f64(x).unwrap_or(0.0), as_f64(y).unwrap_or(0.0));
            let mut c = match rgb { Some(m) if i < 3 => m[i], _ => p + (q - p) * w };
            if i < 3 { c = (c + jitter[i]).clamp(0.0, 1.0); }
            like(x, c)
        }).collect()
    }
    /// `a` (the mother's) and `b` (the father's) mixed; the shape of `a` is kept where they differ.
    fn mix(&mut self, section: &str, path: &str, a: &Value, b: &Value) -> Value {
        match (a, b) {
            (Value::F32(_) | Value::F64(_), Value::F32(_) | Value::F64(_)) => {
                let shape = path.starts_with("shapeValue");
                like(a, self.blend(as_f64(a).unwrap(), as_f64(b).unwrap(), shape))
            }
            (Value::Map(ma), Value::Map(_)) => Value::Map(ma.iter().map(|(k, va)| {
                let key = k.as_str().unwrap_or("?");
                let sub = if path.is_empty() { key.to_owned() } else { format!("{path}.{key}") };
                let v = match map_get(b, key) { Some(vb) => self.mix(section, &sub, va, vb), None => va.clone() };
                (k.clone(), v)
            }).collect()),
            (Value::Array(xa), Value::Array(xb)) if xa.len() == xb.len() => {
                let floats = |x: &Vec<Value>| !x.is_empty() && x.iter().all(|v| as_f64(v).is_some());
                if xa.len() == 4 && floats(xa) && floats(xb) && path.to_ascii_lowercase().contains("color") {
                    Value::Array(self.colour(xa, xb, section == "hair"))
                } else {
                    Value::Array(xa.iter().zip(xb).enumerate().map(|(i, (x, y))| self.mix(section, &format!("{path}.{i}"), x, y)).collect())
                }
            }
            _ => {
                let key = format!("{section}.{path}");
                let ((ma, m_carried), (fa, f_carried)) =
                    (self.allele(section, path, &key, a, false), self.allele(section, path, &key, b, true));
                let mut father = ma != fa && self.pick(group(section, path));
                // 有壓過無: the part shows, the nothing is carried (`present_over_absent`). The group's draw above
                // still happens, so the rest of the group is decided as it always was.
                if let Some(has) = present_over_absent(&key, &ma, &fa) { father = has; }
                // (a gene her parents' data could not show, taken from the other parent: `file::breed_whole`)
                if ma != fa { if let Some(f) = self.forced.get(&key) { father = *f; } }
                self.sources.insert(key.clone(), (ma != fa).then_some(father));
                // A gene that skipped a generation: what she shows is an allele her parent carried without showing it.
                if if father { f_carried } else { m_carried } { self.surfaced.insert(key.clone()); }
                let (shown, unseen) = if father { (fa, ma) } else { (ma, fa) };
                // What she did not express she still carries, so it can show again in a grandchild. Only her body,
                // face and hair: a personality option or a birthday resurfacing is noise, not a trait (`allele`
                // ignores the rest on the way in too, and her name is written over further down).
                if matches!(section, "face" | "body" | "hair") && unseen != shown { self.hidden.insert(key, unseen); }
                else { self.hidden.remove(&key); }
                shown
            }
        }
    }
}

fn rgb_to_hsv([r, g, b]: [f64; 3]) -> [f64; 3] {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d <= 1e-9 { 0.0 } else if mx == r { ((g - b) / d).rem_euclid(6.0) / 6.0 } else if mx == g { ((b - r) / d + 2.0) / 6.0 } else { ((r - g) / d + 4.0) / 6.0 };
    [h, if mx <= 1e-9 { 0.0 } else { d / mx }, mx]
}
fn hsv_to_rgb([h, s, v]: [f64; 3]) -> [f64; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let (i, f) = (h6.floor(), h6 - h6.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 { 0 => [v, t, p], 1 => [q, v, p], 2 => [p, v, t], 3 => [p, q, v], 4 => [t, p, v], _ => [v, p, q] }
}
/// `a` to `b` by `w` in HSV: hue the short way round (a near-grey colour has no hue: the other's is taken), saturation
/// and value straight.
fn hsv_mix(a: [f64; 3], b: [f64; 3], w: f64) -> [f64; 3] {
    let (x, y) = (rgb_to_hsv(a), rgb_to_hsv(b));
    let (hx, hy) = (if x[1] < 0.05 { y[0] } else { x[0] }, if y[1] < 0.05 { x[0] } else { y[0] });
    let mut dh = hy - hx;
    if dh > 0.5 { dh -= 1.0; } else if dh < -0.5 { dh += 1.0; }
    hsv_to_rgb([hx + dh * w, x[1] + (y[1] - x[1]) * w, x[2] + (y[2] - x[2]) * w])
}

// ------------------------------------------------------------------ names

fn names(parameter: &Value) -> (String, String) {
    let s = |k: &str| map_get(parameter, k).and_then(|v| v.as_str()).unwrap_or("").to_owned();
    (s("lastname"), s("firstname"))
}
/// The front of one first name and the back of the other ("刻晴" + "雷電" -> "刻電").
fn child_first_name(a: &str, b: &str, rng: &mut Rng) -> String {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() || b.is_empty() { return if a.is_empty() { b } else { a }.into_iter().collect(); }
    let (first, second) = if rng.chance(0.5) { (a, b) } else { (b, a) };
    let head = first.len().div_ceil(2);
    let tail = second.len() / 2;
    let mut name: String = first[..head].iter().chain(&second[second.len() - tail..]).collect();
    if name.chars().count() < 2 { name = first.iter().chain(second.iter().take(1)).collect(); }
    name
}

// ----------------------------------------------------------------- plugins

/// A field of the mixed `Custom` sections by section and path ("face", "pupil.0.id").
fn custom_value<'a>(custom: &'a [Value], section: &str, path: &str) -> Option<&'a Value> {
    let mut v = &custom[["face", "body", "hair"].iter().position(|s| *s == section)?];
    for part in path.split('.') {
        v = match part.parse::<usize>() { Ok(i) => v.as_array()?.get(i)?, Err(_) => map_get(v, part)? };
    }
    Some(v)
}

/// The child's Sideloader entries (an entry applies where the field's value is its `Slot`). A face/body/hair entry is
/// kept when the child's value is its slot and comes from the parent who had it (both parents having the value: the
/// base's entry, else the other's); an entry of a value she does not have is dropped. Kept, a parent's entry whose slot
/// the other parent's value happened to equal (a mod's slot and an original id alike) gave her a mod part neither parent
/// wore, and her strict open asked about it (an eye highlight, cat 410 1919, 2026-11-22). Outfit entries are the base's,
/// those of clothes she took from the other parent (`outfit_from_other`) the other's.
fn sideloader_select(base: &mut Value, other: &Value, base_is_father: bool, custom: &[Value], sources: &BTreeMap<String, Option<bool>>,
    outfit_from_other: &dyn Fn(&str) -> bool) {
    let entries = |v: &Value| -> Vec<Value> {
        map_get(v, SIDELOADER).and_then(|p| match p { Value::Array(a) if a.len() == 2 => Some(&a[1]), other => Some(other) })
            .and_then(|d| map_get(d, "info")).and_then(|i| i.as_array()).cloned().unwrap_or_default()
    };
    let key = |e: &Value| { let i = unbin(e); (map_get(&i, "Property").and_then(|p| p.as_str()).unwrap_or("").to_owned(), map_get(&i, "Slot").and_then(|s| s.as_i64()).unwrap_or(0)) };
    let mut info: Vec<Value> = Vec::new();
    let mut had: Vec<(String, i64)> = Vec::new();
    for (e, from_base) in entries(base).into_iter().map(|e| (e, true)).chain(entries(other).into_iter().map(|e| (e, false))) {
        let k = key(&e);
        if had.contains(&k) { continue; }
        // Outfit entries are the base's, but for the clothes she took from the other parent (`mix_clothes`).
        if k.0.starts_with("outfit") { if from_base == outfit_from_other(&k.0) { continue; } }
        else if let Some((section, path)) = crate::appearance::custom_field_of_property(&k.0) {
            if custom_value(custom, &section, &path).and_then(|v| v.as_i64()) != Some(k.1) { continue; }
            let from_father = if from_base { base_is_father } else { !base_is_father };
            if let Some(Some(source)) = sources.get(&format!("{section}.{path}")) { if *source != from_father { continue; } }
        }
        had.push(k);
        info.push(e);
    }
    let version = match map_get(base, SIDELOADER).or_else(|| map_get(other, SIDELOADER)) { Some(Value::Array(a)) if a.len() == 2 => a[0].clone(), _ => Value::from(0) };
    if info.is_empty() {
        if let Value::Map(m) = base { m.retain(|(k, _)| k.as_str() != Some(SIDELOADER)); }
        return;
    }
    map_set(base, SIDELOADER, Value::Array(vec![version, Value::Map(vec![("info".into(), Value::Array(info))])]));
}

/// The hair's Material Editor rows (ObjectType 3) and their textures taken from `from` instead of the base's.
fn hair_material_rows(base: &mut Value, from: &Value) {
    material_rows(base, from, &|e: &Value| map_get(e, "ObjectType").and_then(|t| t.as_i64()) == Some(HAIR_OBJECT));
}

/// The Material Editor rows `take` picks (and their textures) taken from `from` instead of the base's.
fn material_rows(base: &mut Value, from: &Value, take: &dyn Fn(&Value) -> bool) {
    let data = |v: &Value| map_get(v, MATERIAL_EDITOR).map(|p| match p { Value::Array(a) if a.len() == 2 => (a[0].clone(), a[1].clone()), other => (Value::from(0), other.clone()) });
    let (Some((version, mut dst)), src) = (data(base).or_else(|| data(from).map(|(v, _)| (v, Value::Map(Vec::new())))), data(from)) else { return };
    let src = src.map(|(_, d)| d).unwrap_or(Value::Map(Vec::new()));
    let hair = take;
    let src_tex = map_get(&src, "TextureDictionary").map(unbin).unwrap_or(Value::Nil);
    let mut dst_tex = map_get(&dst, "TextureDictionary").map(unbin).filter(|v| v.is_map()).unwrap_or(Value::Map(Vec::new()));
    let mut next = dst_tex.as_map().map(|m| m.iter().filter_map(|(k, _)| k.as_i64()).max().unwrap_or(-1) + 1).unwrap_or(0);
    let mut moved: HashMap<i64, i64> = HashMap::new();
    let lists: Vec<String> = [&dst, &src].iter().flat_map(|d| d.as_map().into_iter().flatten().filter_map(|(k, _)| k.as_str().filter(|k| k.ends_with("List")).map(str::to_owned))).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for list in lists {
        let mut rows: Vec<Value> = map_get(&dst, &list).map(unbin).and_then(|v| v.as_array().cloned()).unwrap_or_default();
        rows.retain(|e| !hair(e));
        for mut e in map_get(&src, &list).map(unbin).and_then(|v| v.as_array().cloned()).unwrap_or_default() {
            if !hair(&e) { continue; }
            if let Some(id) = map_get(&e, "TexID").and_then(|t| t.as_i64()) {
                let new = *moved.entry(id).or_insert_with(|| {
                    let png = src_tex.as_map().and_then(|m| m.iter().find(|(k, _)| k.as_i64() == Some(id)).map(|(_, v)| v.clone()));
                    let n = next; next += 1;
                    if let (Some(png), Value::Map(m)) = (png, &mut dst_tex) { m.push((Value::from(n), png)); }
                    n
                });
                map_set(&mut e, "TexID", Value::from(new));
            }
            rows.push(e);
        }
        map_set(&mut dst, &list, Value::Binary(encode(&Value::Array(rows))));
    }
    map_set(&mut dst, "TextureDictionary", Value::Binary(encode(&dst_tex)));
    map_set(base, MATERIAL_EDITOR, Value::Array(vec![version, dst]));
}

// ------------------------------------------------------------------ clothes mixed between the parents

/// A piece of clothing that goes from one parent as a whole: its gene name, its `ChaFileClothes.parts` slots (the
/// Material Editor clothing slots too), the Sideloader properties after `outfitN.ChaFileClothes.` (prefixes: a piece's
/// pattern and emblem entries go with it), and whether the top's sub parts (sailor, jacket) go with it.
/// The last field is the KoiClothesOverlay (`KCOX`) slots the piece is painted on, which travel with it (see
/// `clothes_overlays`). The three masks belong to the top: they are what hides the body, bra and inner under it, which
/// is also how the clothes shop groups them (`appearance/properties.rs` `overlays_off`). Keep the two lists in step.
type ClothesGene = (&'static str, &'static [usize], &'static [&'static str], bool, &'static [&'static str]);
const CLOTHES_GENES: [ClothesGene; 3] = [
    ("top", &[0], &["ClothesTop", "ClothesSailorSub", "ClothesJacketSub"], true,
        &["ct_clothesTop", "ct_top_parts_A", "ct_top_parts_B", "ct_top_parts_C", "BodyMask", "BraMask", "InnerMask"]),
    ("bottom", &[1], &["ClothesBot"], false, &["ct_clothesBot"]),
    ("underwear", &[2, 3], &["ClothesBra", "ClothesShorts"], false, &["ct_bra", "ct_shorts"]),
];

/// KoiClothesOverlay (`KCOX`) keeps, per outfit, the overlay textures painted on each garment and the `BodyMask` /
/// `BraMask` / `InnerMask`, which replace the masks the garments themselves carry (`OverBodyMask`) and so decide what
/// of her body is drawn.
///
/// An overlay is painted on the **slot**, not on the piece (`appearance/properties.rs` `overlays_off`: 安可's red
/// cheongsam was printed over the shop's floral dress). So a piece that comes from the other parent brings that slot's
/// overlays with it, and leaves none where that parent painted none -- the same rule `BodyMask` has had since
/// 2026-11-27, now for every slot a gene owns. What measured it (alice x megumin, outfit 0; alice paints
/// `ct_bra`/`BodyMask`/`InnerMask`, megumin paints `ct_clothesTop`/`ct_clothesBot`/`BodyMask`, 2026-11-28):
/// * seed 9001, outfits and top from alice, **bottom from megumin**: the child had alice's three rows exactly, so
///   megumin's `ct_clothesBot` (42350 bytes) -- painted for the very bottom she is wearing -- was dropped.
/// * seed 9003, outfits from megumin, **top and bottom from alice**: the child kept megumin's `ct_clothesTop` (48377)
///   and `ct_clothesBot` (42350), printed onto alice's garments. `BodyMask` was already alice's (5623), which is what
///   the top-only rule did right.
///
/// `BodyMask` keeps its old reason for travelling with the top: dropping the masks altogether put a hole back in her
/// midriff, because the jacket's own `OverBodyMask` then applied (alice x megumin, seed 7107).
fn clothes_overlays(base: &mut Value, other: &Value, taken: &[(usize, ClothesGene)]) {
    let find = |v: &Value| v.as_map().and_then(|m| m.iter().find(|(k, _)| k.as_str().is_some_and(|k| k.eq_ignore_ascii_case(KCOX)))
        .map(|(k, p)| (k.as_str().unwrap_or(KCOX).to_owned(), p.clone())));
    let split = |p: &Value| match p { Value::Array(a) if a.len() == 2 => (a[0].clone(), a[1].clone()), rest => (Value::from(0), rest.clone()) };
    let Some((name, plugin)) = find(base) else { return };
    let (version, mut data) = split(&plugin);
    let src = find(other).map(|(_, p)| split(&p).1).and_then(|d| map_get(&d, "Overlays").map(unbin)).unwrap_or(Value::Nil);
    let Some(mut overlays) = map_get(&data, "Overlays").map(unbin).and_then(|v| v.as_map().cloned()) else { return };
    let mut changed = false;
    for (o, gene) in taken.iter() {
        let slots = gene.4;
        if slots.is_empty() { continue; }
        let owns = |k: &Value| k.as_str().is_some_and(|n| slots.contains(&n));
        let from: Vec<(Value, Value)> = src.as_map().and_then(|m| m.iter().find(|(k, _)| k.as_i64() == Some(*o as i64)))
            .and_then(|(_, v)| v.as_map())
            .map(|m| m.iter().filter(|(k, _)| owns(k)).cloned().collect())
            .unwrap_or_default();
        // She may have painted nothing on this outfit at all: the row is made so his paint still travels.
        let at = match overlays.iter().position(|(k, _)| k.as_i64() == Some(*o as i64)) {
            Some(at) => at,
            None if from.is_empty() => continue,
            None => { overlays.push((Value::from(*o as i64), Value::Map(Vec::new()))); overlays.len() - 1 }
        };
        let entry = &mut overlays[at].1;
        let Some(rows) = entry.as_map().cloned() else { continue };
        let mut kept: Vec<(Value, Value)> = rows.into_iter().filter(|(k, _)| !owns(k)).collect();
        kept.extend(from);
        changed = true;
        *entry = Value::Map(kept);
    }
    if !changed { return; }
    map_set(&mut data, "Overlays", Value::Binary(encode(&Value::Map(overlays))));
    map_set(base, &name, Value::Array(vec![version, data]));
}

// ------------------------------------------------- the skin's own plugin data: ABMX bones and KSOX overlays

const ABMX: &str = "KKABMPlugin.ABMData";
const KSOX: &str = "KSOX";

/// A field of one ABMX entry (`[name, coordinates, location]`, or the same keyed 0/1/2).
fn abmx_field<'a>(v: &'a Value, i: i64) -> Option<&'a Value> {
    match v {
        Value::Array(a) => a.get(i as usize),
        Value::Map(m) => m.iter().find(|(k, _)| k.as_i64() == Some(i)).map(|(_, v)| v),
        _ => None,
    }
}

/// `boneData`: ext 99 of [uncompressed length][LZ4 block] of the bone list (`okclothes::exchange_abmx`).
fn abmx_list(kkex: &Value) -> Option<Vec<Value>> {
    let plugin = map_get(kkex, ABMX)?;
    let data = match plugin { Value::Array(a) if a.len() >= 2 => &a[1], rest => rest };
    let raw = map_get(data, "boneData").and_then(|v| v.as_slice())?;
    let Some(Value::Ext(99, payload)) = decode(raw) else { return None };
    let mut c = Cursor::new(&payload[..]);
    let length = rmpv::decode::read_value(&mut c).ok().and_then(|v| v.as_u64())? as usize;
    let list = lz4_flex::block::decompress(&payload[c.position() as usize..], length).ok()?;
    decode(&list)?.as_array().cloned()
}

fn abmx_write(kkex: &mut Value, list: &[Value]) {
    let packed = encode(&Value::Array(list.to_vec()));
    let mut payload = encode(&Value::from(packed.len() as u32));
    payload.extend(lz4_flex::block::compress(&packed));
    let (version, mut data) = match map_get(kkex, ABMX) {
        Some(Value::Array(a)) if a.len() >= 2 => (a[0].clone(), a[1].clone()),
        Some(rest) => (Value::from(2), rest.clone()),
        None => (Value::from(2), Value::Map(Vec::new())),
    };
    map_set(&mut data, "boneData", Value::Binary(encode(&Value::Ext(99, payload))));
    map_set(kkex, ABMX, Value::Array(vec![version, data]));
}

/// One bone modifier as numbers: scale xyz, length, position xyz, rotation xyz. Absent is the default modifier
/// (scale 1, length 1, no move, no turn), which is what a bone the parent never touched has.
const ABMX_DEFAULT: [f32; 10] = [1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
fn abmx_data(v: Option<&Value>) -> [f32; 10] {
    let Some(v) = v else { return ABMX_DEFAULT };
    let mut out = ABMX_DEFAULT;
    for (at, n) in [(0usize, 3usize), (1, 1), (2, 3), (3, 3)] {
        let Some(f) = abmx_field(v, at as i64) else { continue };
        let slot = match at { 0 => 0, 1 => 3, 2 => 4, _ => 7 };
        if n == 1 {
            if let Some(x) = as_f64(f) { out[slot] = x as f32; }
            continue;
        }
        for j in 0..n {
            if let Some(x) = f.as_array().and_then(|a| a.get(j)).and_then(as_f64) { out[slot + j] = x as f32; }
        }
    }
    out
}
fn abmx_data_value(d: &[f32; 10]) -> Value {
    let a = |s: usize| Value::Array((0..3).map(|j| Value::F32(d[s + j])).collect());
    Value::Array(vec![a(0), Value::F32(d[3]), a(4), a(7)])
}

/// ABMX (advanced body shape, `KKABMPlugin.ABMData`): per-bone scale, length, position and rotation -- continuous
/// numbers of the same kind as the shape sliders, so they **blend** rather than come from one parent. A bone only one
/// parent moved blends against the default, so that parent's deviation reaches the child at a fraction of its size
/// instead of all or nothing. One weight per bone (not per component): a bone scaled 1.3 in x and 1.3 in z must not
/// come out 1.25 in x and 1.05 in z.
///
/// Measured before this (alice x megumin, 2026-11-28): the child's `boneData` was byte-identical to the base parent's
/// (alice 1823 bytes, megumin 147), whoever the base was -- the whole of ABMX came from one side.
fn abmx_bones(base: &mut Value, other: &Value, mixer: &mut Mixer) {
    let (la, lb) = (abmx_list(base).unwrap_or_default(), abmx_list(other).unwrap_or_default());
    if la.is_empty() && lb.is_empty() { return }
    let name_of = |b: &Value| abmx_field(b, 0).and_then(|v| v.as_str()).map(str::to_owned);
    let mut names: Vec<String> = Vec::new();
    for n in la.iter().chain(lb.iter()).filter_map(name_of) { if !names.contains(&n) { names.push(n); } }
    let mut out: Vec<Value> = Vec::new();
    for name in &names {
        let w = mixer.rng.range(0.25, 0.75);
        let find = |l: &[Value]| l.iter().find(|b| name_of(b).as_deref() == Some(name.as_str())).cloned();
        let (a, b) = (find(&la), find(&lb));
        // A list of one applies to every outfit; a longer one is per-outfit. The child's is as long as the longer.
        let coords = |e: &Option<Value>| e.as_ref().and_then(|e| abmx_field(e, 1)).and_then(|c| c.as_array()).cloned().unwrap_or_default();
        let (ca, cb) = (coords(&a), coords(&b));
        let at = |c: &Vec<Value>, i: usize| -> Option<Value> { if c.len() == 1 { c.first().cloned() } else { c.get(i).cloned() } };
        let coord: Vec<Value> = (0..ca.len().max(cb.len()).max(1)).map(|i| {
            let (x, y) = (abmx_data(at(&ca, i).as_ref()), abmx_data(at(&cb, i).as_ref()));
            let mut d = ABMX_DEFAULT;
            for k in 0..10 { d[k] = (x[k] as f64 + (y[k] as f64 - x[k] as f64) * w) as f32; }
            abmx_data_value(&d)
        }).collect();
        if coord.iter().all(|c| abmx_data(Some(c)) == ABMX_DEFAULT) { continue }
        let location = a.as_ref().or(b.as_ref()).and_then(|e| abmx_field(e, 2)).cloned().unwrap_or(Value::from(0));
        out.push(Value::Array(vec![name.clone().into(), Value::Array(coord), location]));
    }
    abmx_write(base, &out);
}

/// Skin overlays (KoiSkinOverlayX, `KSOX`): PNG layers painted on her skin -- a tattoo, makeup, body art. **The linear
/// average of two numbers is the middle, but the average of two pictures is neither of them**: blending alice's and
/// megumin's face layers pixel by pixel leaves a washed-out ghost of both and looks like no one. So a group of layers
/// comes whole from one parent, the way a piece of clothing does (`clothes_overlays`): her face makeup from one, her
/// body art from the other, and where that parent painted nothing she has nothing.
///
/// What one group is was measured, not guessed. **Her face and her body are one skin**: the first cut here gave the
/// face its own gene, and alice x megumin seed 9111 (base alice, face hers, body his) came out with alice's pale face
/// on megumin's cream body and a seam at the neck -- the overlays carry the skin's tone, so the two halves cannot come
/// from different parents. The eyes and the brows are detail on their own meshes and do stay separate; the two eyes
/// are one group, because one eye's overlay from each parent is not a face. `TexType` numbers as `card::parse_ksox`
/// names them.
///
/// Measured before this (2026-11-28): the child's overlays were byte-identical to the base parent's -- alice
/// `BodyUnder` 362181 + `FaceUnder` 521951, megumin `BodyUnder` 2160359 + `FaceUnder` 247861 -- whoever the base was.
const SKIN_GENES: [(&str, &[i64]); 3] = [
    ("skin", &[1, 2, 3, 4]),        // BodyOver, FaceOver, BodyUnder, FaceUnder: one skin
    ("skin.eyes", &[7, 8, 9, 10]),  // EyeUnder/EyeOver, left and right
    ("skin.brows", &[20, 30]),      // EyebrowUnder, EyelineUnder
];
type SkinLayer = ((i64, i64), Vec<u8>);
fn skin_overlays(base: &mut Value, other: &Value, base_is_father: bool, mixer: &mut Mixer) {
    let find = |v: &Value| v.as_map().and_then(|m| m.iter().find(|(k, _)| k.as_str().is_some_and(|n| n.eq_ignore_ascii_case(KSOX)))
        .map(|(k, p)| (k.as_str().unwrap_or(KSOX).to_owned(), p.clone())));
    let split = |p: &Value| match p { Value::Array(a) if a.len() == 2 => (a[0].clone(), a[1].clone()), rest => (Value::from(0), rest.clone()) };
    // Versions 0 and 1 keep the PNGs flat under their `TexType` names instead of the `Lookup` table; rewriting a
    // layout we cannot read back would lose her overlays, so leave such a pair alone.
    let legacy = |v: &Value| find(v).is_some_and(|(_, p)| split(&p).0.as_i64().unwrap_or(0) <= 1);
    if legacy(base) || legacy(other) { return }
    let layers = |v: &Value| -> Vec<SkinLayer> {
        let Some((_, p)) = find(v) else { return Vec::new() };
        let data = split(&p).1;
        let mut tex: HashMap<i64, Vec<u8>> = HashMap::new();
        for (k, val) in data.as_map().into_iter().flatten() {
            if let (Some(id), Some(b)) = (k.as_str().and_then(|n| n.strip_prefix("_TextureID_")).and_then(|n| n.parse::<i64>().ok()), val.as_slice()) {
                tex.insert(id, b.to_vec());
            }
        }
        let mut out: Vec<SkinLayer> = Vec::new();
        let Some(lookup) = map_get(&data, "Lookup").map(unbin) else { return out };
        for (coord, tmap) in lookup.as_map().into_iter().flatten() {
            let Some(coord) = coord.as_i64() else { continue };
            for (t, tid) in tmap.as_map().into_iter().flatten() {
                let (Some(t), Some(tid)) = (t.as_i64(), tid.as_i64()) else { continue };
                if let Some(png) = tex.get(&tid) { out.push(((coord, t), png.clone())); }
            }
        }
        out
    };
    let (mine, theirs) = (layers(base), layers(other));
    if mine.is_empty() && theirs.is_empty() { return }
    let gene_of = |t: i64| SKIN_GENES.iter().find(|(_, types)| types.contains(&t)).map(|(n, _)| *n);
    // Whose each group is. A group neither parent painted is not drawn for (no gene, nothing to decide).
    let mut from_other: BTreeMap<&str, bool> = BTreeMap::new();
    for (name, types) in SKIN_GENES.iter() {
        let has = |l: &[SkinLayer]| l.iter().any(|((_, t), _)| types.contains(t));
        if !has(&mine) && !has(&theirs) { continue }
        from_other.insert(name, mixer.pick((*name).to_owned()) != base_is_father);
    }
    let takes = |t: i64| gene_of(t).and_then(|g| from_other.get(g).copied());
    let mut kept: Vec<SkinLayer> = Vec::new();
    // Hers unless that group is his; a type no group names (a plugin newer than this list) stays hers.
    kept.extend(mine.iter().filter(|((_, t), _)| takes(*t) != Some(true)).cloned());
    kept.extend(theirs.iter().filter(|((_, t), _)| takes(*t) == Some(true)).cloned());
    let Some((name, plugin)) = find(base).or_else(|| find(other)) else { return };
    let (version, old) = split(&plugin);
    let mut rows: Vec<(Value, Value)> = old.as_map().cloned().unwrap_or_default().into_iter()
        .filter(|(k, _)| !k.as_str().is_some_and(|n| n == "Lookup" || n.starts_with("_TextureID_"))).collect();
    let (mut ids, mut lookup): (Vec<Vec<u8>>, Vec<(Value, Value)>) = (Vec::new(), Vec::new());
    for ((coord, t), png) in kept {
        let id = match ids.iter().position(|p| *p == png) { Some(i) => i, None => { ids.push(png); ids.len() - 1 } } as i64;
        let at = match lookup.iter().position(|(k, _)| k.as_i64() == Some(coord)) {
            Some(at) => at,
            None => { lookup.push((Value::from(coord), Value::Map(Vec::new()))); lookup.len() - 1 }
        };
        if let Value::Map(m) = &mut lookup[at].1 {
            if !m.iter().any(|(k, _)| k.as_i64() == Some(t)) { m.push((Value::from(t), Value::from(id))); }
        }
    }
    if lookup.is_empty() {
        // Every group went to a parent who painted none: she has no skin overlays, so the plugin section goes.
        if let Value::Map(m) = base { m.retain(|(k, _)| !k.as_str().is_some_and(|n| n.eq_ignore_ascii_case(KSOX))); }
        return;
    }
    for (i, png) in ids.iter().enumerate() { rows.push((format!("_TextureID_{i}").into(), Value::Binary(png.clone()))); }
    rows.push(("Lookup".into(), Value::Binary(encode(&Value::Map(lookup)))));
    map_set(base, &name, Value::Array(vec![version, Value::Map(rows)]));
}

/// A Coordinate entry's clothes (decoded) and the rest of it: [i32 length][clothes msgpack][accessories, makeup].
fn split_coordinate(entry: &[u8]) -> Option<(Value, Vec<u8>)> {
    let n = i32::from_le_bytes(entry.get(..4)?.try_into().ok()?);
    let end = 4usize.checked_add(usize::try_from(n).ok()?)?;
    Some((decode(entry.get(4..end)?)?, entry.get(end..)?.to_vec()))
}
fn join_coordinate(clothes: &Value, rest: &[u8]) -> Vec<u8> {
    let c = encode(clothes);
    let mut out = (c.len() as i32).to_le_bytes().to_vec();
    out.extend(c);
    out.extend_from_slice(rest);
    out
}
fn coordinate_entries(blocks: &BTreeMap<String, Vec<u8>>) -> Vec<Vec<u8>> {
    blocks.get("Coordinate").and_then(|b| decode(b)).and_then(|v| v.as_array().cloned()).unwrap_or_default()
        .into_iter().filter_map(|e| match e { Value::Binary(b) => Some(b), _ => None }).collect()
}
fn clothes_parts(clothes: &Value) -> Vec<Value> { map_get(clothes, "parts").and_then(|p| p.as_array()).cloned().unwrap_or_default() }
fn wears(clothes: &Value, slot: usize) -> bool {
    clothes_parts(clothes).get(slot).and_then(|p| map_get(p, "id")).and_then(|i| i.as_i64()).is_some_and(|i| i != 0)
}

/// Her top, bottom and underwear each from either parent (user, 2026-11-22: 上衣 下衣 內衣混搭); the rest of every
/// outfit (gloves, pantyhose, socks, shoes, accessories) is the base's. Each gene is drawn once and worn in every outfit
/// both parents have where the other parent wears that piece (taking nothing would undress her). The pieces keep their
/// colours and patterns (they are in the parts entry); their Sideloader and Material Editor entries go with them
/// (`sideloader_select`, `material_rows`). Returns the (outfit, gene) taken from the other parent.
fn mix_clothes(blocks: &mut BTreeMap<String, Vec<u8>>, other: &BTreeMap<String, Vec<u8>>, from_father: bool, mixer: &mut Mixer, unmixed: &[usize]) -> Vec<(usize, ClothesGene)> {
    let draws: Vec<bool> = CLOTHES_GENES.iter().map(|_| mixer.rng.chance(0.5)).collect();
    let (mut mine, theirs) = (coordinate_entries(blocks), coordinate_entries(other));
    let mut taken = Vec::new();
    for (o, entry) in mine.iter_mut().enumerate() {
        let Some(their) = theirs.get(o) else { break };
        if unmixed.contains(&o) { continue; }
        let (Some((mut clothes, rest)), Some((their_clothes, _))) = (split_coordinate(entry), split_coordinate(their)) else { continue };
        let mut changed = false;
        for (gene, take) in CLOTHES_GENES.iter().zip(&draws) {
            if !*take || !gene.1.iter().any(|s| wears(&their_clothes, *s)) { continue; }
            let (mut parts, from) = (clothes_parts(&clothes), clothes_parts(&their_clothes));
            for s in gene.1 { if let (Some(d), Some(v)) = (parts.get_mut(*s), from.get(*s)) { *d = v.clone(); } }
            map_set(&mut clothes, "parts", Value::Array(parts));
            if gene.3 { if let Some(v) = map_get(&their_clothes, "subPartsId").cloned() { map_set(&mut clothes, "subPartsId", v); } }
            taken.push((o, *gene));
            changed = true;
        }
        if changed { *entry = join_coordinate(&clothes, &rest); }
    }
    for (gene, take) in CLOTHES_GENES.iter().zip(&draws) {
        let applied = *take && taken.iter().any(|(_, g)| g.0 == gene.0);
        mixer.picks.insert(gene.0.into(), if applied { !from_father } else { from_father });
    }
    if !taken.is_empty() { blocks.insert("Coordinate".into(), encode(&Value::Array(mine.into_iter().map(Value::Binary).collect()))); }
    taken
}

/// Her lower body covered where mixing left it bare (the user, 2026-11-22: 下體沒穿就補上裙子): an outfit with a top
/// and no bottom gets the bottom the top's parent wore in that outfit, else the other parent's. Only when neither wore
/// one does she stay as she is. (A parent who wore that top without a bottom is no sign it covers her: Raiden's bunny
/// suit is open in front, and her children showed only underwear.) Hers, not one of the
/// game's skirts: a garment neither parent wore asks the sealed open questions neither parent's data answers (the
/// game's プリーツスカートA: skel:bone_implants of co_bot_00), and the outfit went back to the base parent's whole.
/// Returns the (outfit, bottom gene) taken from the other parent, for her Sideloader and Material Editor entries.
fn cover_bare_outfits(blocks: &mut BTreeMap<String, Vec<u8>>, base: &BTreeMap<String, Vec<u8>>, other: &BTreeMap<String, Vec<u8>>,
    taken: &[(usize, ClothesGene)]) -> Vec<(usize, ClothesGene)> {
    let (mut mine, base_c, other_c) = (coordinate_entries(blocks), coordinate_entries(base), coordinate_entries(other));
    let mut out = Vec::new();
    for (o, entry) in mine.iter_mut().enumerate() {
        let Some((mut clothes, rest)) = split_coordinate(entry) else { continue };
        if wears(&clothes, 1) || !wears(&clothes, 0) { continue; }
        let top_from_other = taken.iter().any(|(t, g)| *t == o && g.0 == "top");
        let side = |from_other: bool| (if from_other { other_c.get(o) } else { base_c.get(o) }).and_then(|e| split_coordinate(e)).map(|(c, _)| c).filter(|c| wears(c, 1));
        let Some((source, from_other)) = side(top_from_other).map(|c| (c, top_from_other)).or_else(|| side(!top_from_other).map(|c| (c, !top_from_other))) else { continue };
        let mut parts = clothes_parts(&clothes);
        let (Some(d), Some(v)) = (parts.get_mut(1), clothes_parts(&source).get(1).cloned()) else { continue };
        *d = v;
        map_set(&mut clothes, "parts", Value::Array(parts));
        *entry = join_coordinate(&clothes, &rest);
        if from_other { out.push((o, CLOTHES_GENES[1])); }
    }
    if !out.is_empty() { blocks.insert("Coordinate".into(), encode(&Value::Array(mine.into_iter().map(Value::Binary).collect()))); }
    out
}

// ------------------------------------------------------------------ chunks

fn chunks(bytes: &[u8]) -> Result<Vec<(usize, usize, [u8; 4])>, String> {
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" { return Err("not a PNG card".into()); }
    let mut out = Vec::new();
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let end = pos.checked_add(12 + len).filter(|e| *e <= bytes.len()).ok_or("truncated PNG chunk")?;
        let kind: [u8; 4] = bytes[pos + 4..pos + 8].try_into().unwrap();
        out.push((pos, end, kind));
        if &kind == b"IEND" { return Ok(out); }
        pos = end;
    }
    Err("missing PNG IEND".into())
}
/// The card without chunks of these kinds.
fn without(bytes: &[u8], kinds: &[&[u8; 4]]) -> Result<Vec<u8>, String> {
    let list = chunks(bytes)?;
    let mut out = bytes[..8].to_vec();
    for (pos, end, kind) in &list {
        if &kind == &b"IEND" { out.extend_from_slice(&bytes[*pos..]); return Ok(out); }
        if !kinds.contains(&kind) { out.extend_from_slice(&bytes[*pos..*end]); }
    }
    Err("missing PNG IEND".into())
}

/// The card shown by another picture (a PNG: its first image): the card's `ok*` chunks and its card data stay.
pub fn repicture(card: &[u8], picture: &[u8]) -> Result<Vec<u8>, String> {
    let picture = crate::okclothes::still_picture(picture)?;
    let mut out = picture[..8].to_vec();
    for (pos, end, kind) in chunks(&picture)? { if &kind != b"IEND" { out.extend_from_slice(&picture[pos..end]); } }
    for (pos, end, kind) in chunks(card)? {
        if &kind == b"IEND" { out.extend_from_slice(&card[pos..]); return Ok(out); }
        if kind.starts_with(b"ok") { out.extend_from_slice(&card[pos..end]); }
    }
    Err("missing PNG IEND".into())
}

/// A parent as the okDn record names her.
fn parent_record(bytes: &[u8], file: &Path) -> serde_json::Value {
    let blocks = crate::appearance::blocks_from_card(bytes).unwrap_or_default();
    let (last, first) = blocks.get("Parameter").and_then(|p| decode(p)).map(|p| names(&p)).unwrap_or_default();
    let generation = crate::oklib::png_chunk(bytes, DNA_CHUNK).and_then(|d| serde_json::from_slice::<serde_json::Value>(d).ok()).and_then(|d| d["generation"].as_u64()).unwrap_or(0);
    serde_json::json!({ "id": crate::oklib::card_identity(bytes), "name": format!("{last} {first}").trim(), "file": file.file_name().map(|f| f.to_string_lossy().into_owned()), "generation": generation })
}

/// The child of `mother` and `father` (card bytes), from `seed`: the card (on the base parent's PNG and chunks, with
/// her own `okId` and an `okDn` record), which parent is the base (`true`: the father), and a one-line summary.
pub fn breed(mother: &[u8], father: &[u8], seed: u64, files: (&Path, &Path)) -> Result<(Vec<u8>, bool, String), String> {
    breed_forced(mother, father, seed, files, &BTreeMap::new(), &BTreeMap::new()).map(|b| (b.card, b.from_father, b.summary))
}

/// A child as reed makes her, with what file::breed_whole needs to change genes.
pub struct Bred { pub card: Vec<u8>, pub from_father: bool, pub hair_from_father: bool, pub summary: String, custom: Vec<Value>, sources: BTreeMap<String, Option<bool>>, mixed_outfits: Vec<usize> }

/// `forced` key of an outfit whose clothes stay the base's whole (its mix needed what neither parent's data had).
fn unmixed_key(outfit: usize) -> String { format!("clothes.outfit{outfit}") }

/// reed with some whole-number fields (section.path) taken from the father (	rue) or the mother whatever the draw.
fn breed_forced(mother: &[u8], father: &[u8], seed: u64, files: (&Path, &Path), forced: &BTreeMap<String, bool>,
    groups: &BTreeMap<String, bool>) -> Result<Bred, String> {
    let mut mixer = Mixer { rng: Rng(seed ^ 0x6F6B_4272_6565_6421), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: forced.clone(), groups: groups.clone(),
        carried: (carried_alleles(mother), carried_alleles(father)), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
    let (bm, bf) = (crate::appearance::blocks_from_card(mother)?, crate::appearance::blocks_from_card(father)?);
    let from_father = mixer.rng.chance(0.5);
    let (base_card, base, other) = if from_father { (father, &bf, &bm) } else { (mother, &bm, &bf) };
    let mut blocks = base.clone();

    // Body, face and hair.
    let (cm, form) = sections(bm.get("Custom").ok_or("mother: no Custom block")?)?;
    let (cf, _) = sections(bf.get("Custom").ok_or("father: no Custom block")?)?;
    let mut mixed: Vec<Value> = Vec::new();
    for (i, section) in ["face", "body", "hair"].iter().enumerate() { mixed.push(mixer.mix(section, "", &cm[i], &cf[i])); }
    mixed.extend(cm.iter().skip(3).cloned());
    blocks.insert("Custom".into(), write_sections(&mixed, &form));

    // Her name, and the rest of the parameters mixed as the body is.
    let (pm, pf) = (bm.get("Parameter").and_then(|p| decode(p)).ok_or("mother: no Parameter")?, bf.get("Parameter").and_then(|p| decode(p)).ok_or("father: no Parameter")?);
    let ((lm, fm), (lf, ff)) = (names(&pm), names(&pf));
    let mut parameter = mixer.mix("parameter", "", &pm, &pf);
    let first = child_first_name(&fm, &ff, &mut mixer.rng);
    let last = if from_father { lf.clone() } else { lm.clone() };
    map_set(&mut parameter, "firstname", first.clone().into());
    map_set(&mut parameter, "lastname", last.clone().into());
    map_set(&mut parameter, "nickname", first.clone().into());
    map_set(&mut parameter, "sex", map_get(&pm, "sex").cloned().unwrap_or(Value::from(1)));
    blocks.insert("Parameter".into(), encode(&parameter));

    // Plugin data: the base's, with the other parent's face/body/hair mod entries, and the hair's materials.
    // Her top, bottom and underwear, each from either parent (drawn after everything above: a seed's earlier genes
    // stay what they were before clothes were mixed).
    let unmixed: Vec<usize> = (0..64).filter(|o| forced.contains_key(&unmixed_key(*o))).collect();
    let mut clothes_taken = mix_clothes(&mut blocks, other, from_father, &mut mixer, &unmixed);
    let covered = cover_bare_outfits(&mut blocks, base, other, &clothes_taken);
    let skirted: Vec<usize> = covered.iter().map(|(o, _)| *o).collect();
    clothes_taken.extend(covered);
    let mut mixed_outfits: Vec<usize> = clothes_taken.iter().map(|(o, _)| *o).collect();
    mixed_outfits.dedup();

    let hair_from_father = mixer.picks.get("hair").copied().unwrap_or(false);
    let mut kkex = base.get("KKEx").and_then(|k| decode(k)).unwrap_or(Value::Map(Vec::new()));
    let other_kkex = other.get("KKEx").and_then(|k| decode(k)).unwrap_or(Value::Map(Vec::new()));
    let outfit_from_other = |p: &str| clothes_taken.iter().any(|(o, gene)| {
        p.strip_prefix(&format!("outfit{o}.ChaFileClothes.")).is_some_and(|rest| gene.2.iter().any(|n| rest.starts_with(n)))
    });
    sideloader_select(&mut kkex, &other_kkex, from_father, &mixed, &mixer.sources, &outfit_from_other);
    if hair_from_father != from_father { hair_material_rows(&mut kkex, &other_kkex); }
    if !clothes_taken.is_empty() {
        // (Material Editor clothing rows: ObjectType 1, the outfit and the slot of ChaFileClothes.parts)
        material_rows(&mut kkex, &other_kkex, &|e: &Value| {
            let int = |k: &str| map_get(e, k).and_then(|v| v.as_i64());
            int("ObjectType") == Some(1) && clothes_taken.iter().any(|(o, gene)| int("CoordinateIndex") == Some(*o as i64)
                && int("Slot").is_some_and(|s| gene.1.contains(&(s as usize))))
        });
        clothes_overlays(&mut kkex, &other_kkex, &clothes_taken);
    }
    // Her skin's own plugin data, drawn after the clothes so a seed's earlier genes stay what they were: the bones
    // blend, the skin's overlays go by group.
    abmx_bones(&mut kkex, &other_kkex, &mut mixer);
    skin_overlays(&mut kkex, &other_kkex, from_father, &mut mixer);
    blocks.insert("KKEx".into(), encode(&kkex));

    // Her own identity: from her parents and the seed (the same child is the same person).
    let (rm, rf) = (parent_record(mother, files.0), parent_record(father, files.1));
    let id = {
        use sha2::Digest;
        let text = format!("ok-breed:{}:{}:{seed}", rm["id"].as_str().unwrap_or(""), rf["id"].as_str().unwrap_or(""));
        sha2::Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>()
    };
    // A KKS card's own id (ChaFileAbout.dataID) is hers, not the base parent's.
    if let Some(mut about) = blocks.get("About").and_then(|a| decode(a)) {
        if map_get(&about, "dataID").is_some() {
            let guid = format!("{}-{}-{}-{}-{}", &id[0..8], &id[8..12], &id[12..16], &id[16..20], &id[20..32]);
            map_set(&mut about, "dataID", guid.into());
            blocks.insert("About".into(), encode(&about));
        }
    }

    let card = crate::appearance::write_blocks(base_card, blocks)?;
    let card = without(&card, &[crate::oklib::IDENTITY_CHUNK, b"okVo", b"okPv", DNA_CHUNK])?;
    // HairDeck hair (okHk) goes with the hair: the parent her hairstyle came from, whoever the base is.
    let hair_parent = if hair_from_father { father } else { mother };
    let card = crate::portable::hairdeck::inherit(&card, hair_parent)?;
    let hairdeck = crate::portable::hairdeck::card_payload(hair_parent).is_some();
    let card = crate::oklib::with_card_identity(&card, &id)?;
    let side = |b: bool| if b { "father" } else { "mother" };
    let generation = rm["generation"].as_u64().unwrap_or(0).max(rf["generation"].as_u64().unwrap_or(0)) + 1;
    let record = serde_json::json!({
        "format": "ok-breed", "version": 1, "name": format!("{last} {first}").trim(), "seed": seed, "generation": generation, "mother": rm, "father": rf,
        "base": side(from_father), "picks": mixer.picks.iter().map(|(k, v)| (k.clone(), side(*v))).collect::<BTreeMap<_, _>>(),
        "changed": forced.iter().filter(|(k, _)| !k.starts_with("clothes.")).map(|(k, v)| (k.clone(), side(*v))).collect::<BTreeMap<_, _>>(),
        "clothes_not_mixed": unmixed,
        "bottom_added": skirted,
        "hairdeck": if hairdeck { serde_json::Value::from(side(hair_from_father)) } else { serde_json::Value::Null },
        // What she carries unseen: the allele of each pair she did not express, for her own children (`allele`).
        "alleles": alleles_record(&mixer.hidden),
        // Genes that skipped a generation: she shows what a parent carried without showing it.
        "carried_from_grandparent": mixer.surfaced.iter().cloned().collect::<Vec<_>>(),
    });
    let card = crate::tree_answers::with_chunk(&card, DNA_CHUNK, &serde_json::to_vec(&record).unwrap())?;
    let pick = |g: &str| side(mixer.picks.get(g).copied().unwrap_or(from_father));
    let summary = format!("child {last} {first} (generation {generation}, seed {seed}, outfits from the {} with the top from the {}, bottom from the {}, underwear from the {}, hair from the {}{}{})",
        side(from_father), pick("top"), pick("bottom"), pick("underwear"), side(hair_from_father), if hairdeck { ", HairDeck hair" } else { "" },
        if skirted.is_empty() { String::new() } else { format!(", the bottom worn with her top where her lower body was bare (outfits {skirted:?})") });
    Ok(Bred { card, from_father, hair_from_father, summary: summary.replace("  ", " "), custom: mixed, sources: mixer.sources, mixed_outfits })
}

/// The list entries (category, id) an OK card's strict open lacked, as its error names them ("okLt cat 410 1919").
fn catalogue_gaps(error: &str) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = error.match_indices("okLt cat ").filter_map(|(at, m)| {
        let mut words = error[at + m.len()..].split(|c: char| !c.is_ascii_digit()).filter(|w| !w.is_empty());
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }).collect();
    out.sort();
    out.dedup();
    out
}

/// Genes to take from the other parent: the fields of the child whose value is a list entry (category, id) her open
/// lacked and that came from one parent (`sources`).
/// The outfits a strict open failed in, as its error names them ("outfit 4: ...", "| outfit 4 clothes [...]").
fn failing_outfits(error: &str) -> Vec<usize> {
    let mut out: Vec<usize> = error.match_indices("outfit ").filter_map(|(at, m)| {
        let rest = &error[at + m.len()..];
        rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())].parse().ok()
    }).collect();
    out.sort();
    out.dedup();
    out
}

fn genes_to_change(bred: &Bred, gaps: &[(i64, i64)]) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    for &(category, id) in gaps {
        for (section, path) in crate::appearance::custom_fields_of_category(category as i32) {
            if custom_value(&bred.custom, &section, &path).and_then(Value::as_i64) != Some(id) { continue; }
            let key = format!("{section}.{path}");
            if let Some(Some(father)) = bred.sources.get(&key) { out.insert(key, !father); }
        }
    }
    out
}


// --------------------------------------------------------- recessive (carried) alleles

/// What a card carries unseen: her `okDn`'s `alleles`, a field ("face.pupil.0.id") to the allele she holds but does
/// not show. An ordinary card (not a bred child) carries nothing, and then breeding behaves exactly as it did before
/// carriers existed. Only whole numbers and names travel: a carried value has to be one a card can hold on its own,
/// and that also keeps a resurfaced allele to the kind of field `sideloader_select` can reason about.
fn carried_alleles(card: &[u8]) -> BTreeMap<String, Value> {
    let Some(record) = dna(card) else { return BTreeMap::new() };
    let Some(alleles) = record.get("alleles").and_then(|a| a.as_object()) else { return BTreeMap::new() };
    alleles.iter().filter_map(|(k, v)| Some((k.clone(), match v {
        serde_json::Value::Number(n) if n.is_i64() => Value::from(n.as_i64()?),
        serde_json::Value::String(s) => Value::from(s.as_str()),
        serde_json::Value::Bool(b) => Value::from(*b),
        _ => return None,
    }))).collect()
}

/// The child's own carried alleles for her `okDn`, in the same shape `carried_alleles` reads.
fn alleles_record(hidden: &BTreeMap<String, Value>) -> serde_json::Value {
    serde_json::Value::Object(hidden.iter().filter_map(|(k, v)| Some((k.clone(), match v {
        Value::Integer(n) => serde_json::Value::from(n.as_i64()?),
        Value::String(s) => serde_json::Value::from(s.as_str()?),
        Value::Boolean(b) => serde_json::Value::from(*b),
        _ => return None,
    }))).collect())
}

// ------------------------------------------------------------------ depending on the parents

/// The `okDn` record of a card (None: not a bred child).
fn dna(bytes: &[u8]) -> Option<serde_json::Value> {
    crate::oklib::png_chunk(bytes, DNA_CHUNK).and_then(|d| serde_json::from_slice(d).ok())
}
/// The parents a child depends on, in the order their packs go (the base parent first): ("mother"|"father").
fn depended_parents(record: &serde_json::Value) -> Vec<&'static str> {
    let base_is_father = record["base"].as_str() == Some("father");
    let order = if base_is_father { ["father", "mother"] } else { ["mother", "father"] };
    order.into_iter().filter(|p| record["depends"][*p].as_bool() == Some(true)).collect()
}
/// A child that depends on her parents: her card carries only what they do not (okDn `depends`).
pub fn is_dependent(bytes: &[u8]) -> bool { dna(bytes).is_some_and(|r| !depended_parents(&r).is_empty()) }

fn absolute(p: &Path) -> std::path::PathBuf {
    if p.is_absolute() { p.to_owned() } else { std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_owned()) }
}
/// `to` relative to the folder `from` (None: another drive).
fn relative_path(from: &Path, to: &Path) -> Option<String> {
    use std::path::Component;
    let norm = |p: &Path| -> Vec<String> { p.components().filter(|c| !matches!(c, Component::CurDir)).map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect() };
    let (a, b) = (norm(&absolute(from)), norm(&absolute(to)));
    if a.first() != b.first() { return None; }
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let names: Vec<String> = absolute(to).components().filter(|c| !matches!(c, Component::CurDir)).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let mut parts: Vec<String> = std::iter::repeat("..".to_owned()).take(a.len() - common).collect();
    parts.extend(names.into_iter().skip(common));
    Some(parts.join("/"))
}

/// The parent's card file a child names: by the path relative to the child, the absolute path, then the same file name
/// beside the child (that one only when it is the same person, `okId`).
fn find_parent(record: &serde_json::Value, child: &Path) -> Result<(std::path::PathBuf, Vec<u8>), String> {
    let dir = child.parent().unwrap_or(Path::new("."));
    let id = record["id"].as_str().unwrap_or("");
    let mut tried = Vec::new();
    let candidates = [record["relative"].as_str().map(|r| dir.join(r)), record["path"].as_str().map(std::path::PathBuf::from)];
    for path in candidates.into_iter().flatten() {
        if let Ok(bytes) = std::fs::read(&path) {
            if crate::oklib::card_identity(&bytes).as_deref() != Some(id) {
                crate::profile::line(format!("ok-extract: breed: {} is not the card the child was bred from (its identity changed); used anyway", path.display()));
            }
            return Ok((path, bytes));
        }
        tried.push(path.display().to_string());
    }
    if let Some(name) = record["file"].as_str() {
        let path = dir.join(name);
        if let Ok(bytes) = std::fs::read(&path) { if crate::oklib::card_identity(&bytes).as_deref() == Some(id) { return Ok((path, bytes)); } }
        tried.push(path.display().to_string());
        // Every spelling the card remembers is now wrong, which is what moving the child, moving the whole family or
        // tidying the card folders does -- and the card is usually still right there, one folder away. So look for it
        // by name under the folders this child and those spellings point at (`search_roots`). The identity is still
        // what decides: a file of that name whose `okId` matches is her parent, one that does not is only used if
        // nothing matches, with the same warning as an edited parent above.
        let mut budget = 4000usize;
        let mut named = None;
        for (root, depth) in search_roots(dir, record) {
            // Each root gets a slice of the budget, so one wide folder (a card library, a user profile) cannot starve
            // the roots after it -- which is what happened when the folder above the child was the whole of the
            // temp directory and the family's own folder was never reached.
            let slice = budget.min(600);
            let mut mine = slice;
            let found = find_named(&root, name, depth, &mut mine);
            budget -= slice - mine;
            let Some(found) = found else { tried.push(format!("{}\\**\\{name}", root.display())); continue };
            let Ok(bytes) = std::fs::read(&found) else { continue };
            if crate::oklib::card_identity(&bytes).as_deref() == Some(id) {
                crate::profile::line(format!("ok-extract: breed: her parent {} was not where the card says; found at {}", name, found.display()));
                return Ok((found, bytes));
            }
            if named.is_none() { named = Some((found, bytes)); }
        }
        if let Some((found, bytes)) = named {
            crate::profile::line(format!("ok-extract: breed: {} is not the card the child was bred from (its identity changed); used anyway", found.display()));
            return Ok((found, bytes));
        }
    }
    Err(format!("{}: her parent {} is missing (looked for {}). Keep the parents' cards: a child made this way carries only \
what they do not, so she opens with theirs. Put them back, or keep them together with her, or give the folders they are \
in through OK_BREED_PARENT_DIRS (separated by ;). A card to pass on alone is made with 匯出完整卡 / --oklib breed-export.",
        child.display(), record["name"].as_str().unwrap_or("?"), tried.join(", ")))
}

/// Extra folders to look for a parent card in, `;`-separated: for an installation that keeps its cards somewhere this
/// child has never seen (the reader's own folders, a shared drive).
const PARENT_DIRS_ENV: &str = "OK_BREED_PARENT_DIRS";

/// Where to look for a parent whose recorded spellings have all gone stale, nearest first: the child's own folder, the
/// two folders above it (she may have been moved into a subfolder of the family's), the folders the record names, and
/// `OK_BREED_PARENT_DIRS`. Each is searched a few levels deep, so "the parents are in a subfolder" is covered without
/// ever walking a whole drive.
fn search_roots(dir: &Path, record: &serde_json::Value) -> Vec<(std::path::PathBuf, usize)> {
    let mut roots: Vec<(std::path::PathBuf, usize)> = Vec::new();
    let mut add = |p: std::path::PathBuf, depth: usize, roots: &mut Vec<(std::path::PathBuf, usize)>| {
        let p = absolute(&p);
        if p.is_dir() && !roots.iter().any(|(r, _)| r.as_os_str().eq_ignore_ascii_case(p.as_os_str())) { roots.push((p, depth)); }
    };
    add(dir.to_owned(), 4, &mut roots);
    // Upwards, only the folder itself and its immediate subfolders: that covers "she was moved into a subfolder of
    // the familys" and "the parents are in the folder next to hers", while the folder above a card folder can be
    // anything at all (a user profile, a whole drive) and must never be walked deeply.
    let mut up = absolute(dir);
    for _ in 0..2 {
        let Some(parent) = up.parent().map(Path::to_owned) else { break };
        add(parent.clone(), 1, &mut roots);
        up = parent;
    }
    for key in ["relative", "path"] {
        if let Some(spelling) = record[key].as_str() {
            let named = if key == "relative" { dir.join(spelling) } else { std::path::PathBuf::from(spelling) };
            if let Some(folder) = named.parent() { add(folder.to_owned(), 4, &mut roots); }
        }
    }
    if let Some(extra) = std::env::var_os(PARENT_DIRS_ENV) {
        for entry in extra.to_string_lossy().split(';').map(str::trim).filter(|s| !s.is_empty()) {
            add(std::path::PathBuf::from(entry), 4, &mut roots);
        }
    }
    roots
}

/// The first file named `name` under `root`, no deeper than `depth` folders below it. Breadth first, so the nearest
/// one wins. Reparse points are not followed (a junction into a card library would turn this into a walk of it), and
/// `budget` caps the folders looked in across every root of one lookup, so a failed lookup in a card folder of
/// thousands stays cheap.
fn find_named(root: &Path, name: &str, depth: usize, budget: &mut usize) -> Option<std::path::PathBuf> {
    let mut level = vec![root.to_owned()];
    for _ in 0..=depth {
        let mut next = Vec::new();
        for dir in level {
            if *budget == 0 { return None; }
            *budget -= 1;
            let direct = dir.join(name);
            if direct.is_file() { return Some(direct); }
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let Ok(kind) = entry.file_type() else { continue };
                // `is_dir` follows a link; a reparse point is skipped whether it points at a folder or not.
                if kind.is_dir() && !kind.is_symlink() { next.push(entry.path()); }
            }
        }
        if next.is_empty() { break; }
        level = next;
    }
    None
}

/// Gathers the packs and answers a card opens with, in precedence order: her own, then each parent's (the base parent
/// first), an ancestor met twice once.
fn gather(bytes: &[u8], path: &Path, depth: usize, seen: &mut Vec<std::path::PathBuf>, packs: &mut Vec<Vec<u8>>, answers: &mut Vec<Vec<u8>>,
          stamps: &mut Vec<(std::path::PathBuf, u64, Option<std::time::SystemTime>)>) -> Result<(), String> {
    if depth > 64 { return Err(format!("{}: lineage deeper than 64 generations (a card that is its own ancestor?)", path.display())); }
    if let Some(p) = crate::oklib::png_chunk(bytes, crate::oklib::PACK_CHUNK) { packs.push(p.to_vec()); }
    if let Some(a) = crate::oklib::png_chunk(bytes, crate::tree_answers::CHUNK) { answers.push(a.to_vec()); }
    let Some(record) = dna(bytes) else { return Ok(()) };
    for side in depended_parents(&record) {
        let (parent, parent_bytes) = find_parent(&record[side], path)?;
        let key = absolute(&parent);
        if seen.iter().any(|s| s.as_os_str().eq_ignore_ascii_case(key.as_os_str())) { continue; }
        seen.push(key);
        let m = std::fs::metadata(&parent).ok();
        stamps.push((parent.clone(), m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok())));
        gather(&parent_bytes, &parent, depth + 1, seen, packs, answers, stamps)?;
    }
    Ok(())
}

type Stamps = Vec<(std::path::PathBuf, u64, Option<std::time::SystemTime>)>;
fn stamps_current(stamps: &Stamps) -> bool {
    stamps.iter().all(|(p, len, t)| std::fs::metadata(p).ok().is_some_and(|m| m.len() == *len && m.modified().ok() == *t))
}

/// A card as it opens: a child that depends on her parents gets her own pack and answers merged with theirs (read from
/// their cards now, generations up), an OK card carrying everything; any other card as it is. The last few are kept
/// while none of their files changed.
pub fn with_parents(bytes: Vec<u8>, path: &Path) -> Result<std::sync::Arc<Vec<u8>>, String> {
    use std::sync::{Arc, Mutex};
    if !is_dependent(&bytes) { return Ok(Arc::new(bytes)); }
    static LAST: Mutex<Vec<(Stamps, Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
    let own = { let m = std::fs::metadata(path).ok(); (absolute(path), m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok())) };
    if let Some(hit) = LAST.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(s, _)| s.first() == Some(&own) && stamps_current(s)).map(|e| e.1.clone()) {
        return Ok(hit);
    }
    let t = std::time::Instant::now();
    let (mut seen, mut packs, mut answers, mut stamps) = (vec![absolute(path)], Vec::new(), Vec::new(), vec![own]);
    gather(&bytes, path, 0, &mut seen, &mut packs, &mut answers, &mut stamps)?;
    let packs_ref: Vec<&[u8]> = packs.iter().map(Vec::as_slice).collect();
    let answers_ref: Vec<&[u8]> = answers.iter().map(Vec::as_slice).collect();
    let mut card = without(&bytes, &[crate::oklib::PACK_CHUNK, crate::tree_answers::CHUNK])?;
    if let Some(pack) = crate::oklib::merge_pack_payloads(&packs_ref)? { card = crate::tree_answers::with_chunk(&card, crate::oklib::PACK_CHUNK, &pack)?; }
    if let Some(table) = crate::tree_answers::merge_payloads(&answers_ref)? { card = crate::tree_answers::with_chunk(&card, crate::tree_answers::CHUNK, &table)?; }
    crate::profile::line(format!("ok-extract: breed: {} opens with {} ancestor card(s) ({} packs, {} bytes) in {:.2}s", path.display(), stamps.len() - 1, packs.len(), card.len(), t.elapsed().as_secs_f64()));
    let card = Arc::new(card);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.len() >= 2 { last.remove(0); }
    last.push((stamps, card.clone()));
    Ok(card)
}

/// A dependent child's card as it opens -- hers merged with her ancestors' -- with the record of whom she depends on
/// cleared. These are bytes to **open**, not to write: the opener merges by what `okDn` says, and a merged card still
/// says it, so opening the merged bytes from somewhere else (the library's `work/` copy a strict open makes) would go
/// looking for her parents a second time, from a folder they are not near. `export_into` writes a card like this on
/// purpose and records `exported_from`; a save only opens one.
pub fn merged_for_open(bytes: Vec<u8>, path: &Path) -> Result<Vec<u8>, String> {
    let whole = with_parents(bytes, path)?;
    let Some(mut record) = dna(&whole) else { return Ok(std::sync::Arc::unwrap_or_clone(whole)) };
    record["depends"] = serde_json::Value::Null;
    crate::tree_answers::with_chunk(&whole, DNA_CHUNK, &serde_json::to_vec(&record).unwrap())
}

/// File operations for the CLI (`--oklib breed`) and the reader (`ok_breed_file`).
pub mod file {
    use super::*;
    fn read(p: &Path) -> Result<Vec<u8>, String> { std::fs::read(p).map_err(|e| format!("{}: {e}", p.display())) }
    fn write(p: &Path, bytes: &[u8]) -> Result<(), String> {
        if let Some(dir) = p.parent() { let _ = std::fs::create_dir_all(dir); }
        std::fs::write(p, bytes).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// The child of the cards `mother` and `father` written to `out`. An OK card parent makes her an OK card: a parent
    /// that is not one is made one first (from the game's zipmods), both packs and answers go into her card, and it is
    /// sealed and made again so it opens from her own data and the shared library alone.
    pub fn breed_into(lib: Option<&Path>, game: &Path, mother: &Path, father: &Path, seed: u64, out: &Path) -> Result<String, String> {
        breed_into_with(lib, game, mother, father, seed, out, true)
    }

    /// `breed_into`; `depend`: the child carries only what her OK card parents' cards do not (okDn `depends`, the
    /// parents' packs and answers read from their cards when she opens, `with_parents`), else everything (a whole card).
    pub fn breed_into_with(lib: Option<&Path>, game: &Path, mother: &Path, father: &Path, seed: u64, out: &Path, depend: bool) -> Result<String, String> {
        let summary = breed_whole(lib, game, mother, father, seed, out)?;
        let made = read(out)?;
        let Some(mut record) = dna(&made) else { return Ok(summary) };
        let ok = (crate::oklib::is_library_card(mother), crate::oklib::is_library_card(father));
        if !depend || !(ok.0 || ok.1) || crate::oklib::png_chunk(&made, crate::oklib::CARD_CHUNK).is_none() { return Ok(summary); }
        // Where her parents are, and which of them she opens with (an OK card file: a parent that was an original card was
        // made into one only for her, and what that gave stays in her own card).
        let dir = absolute(out).parent().map(Path::to_owned).unwrap_or_default();
        for (side, path, is_ok) in [("mother", mother, ok.0), ("father", father, ok.1)] {
            let abs = absolute(path);
            record[side]["path"] = abs.display().to_string().into();
            record[side]["relative"] = relative_path(&dir, &abs).map_or(serde_json::Value::Null, Into::into);
            record["depends"][side] = is_ok.into();
        }
        let mut theirs: Vec<std::sync::Arc<Vec<u8>>> = Vec::new();
        for side in depended_parents(&record) {
            let path = if side == "mother" { mother } else { father };
            theirs.push(with_parents(read(path)?, path)?);
        }
        let packs: Vec<&[u8]> = theirs.iter().filter_map(|b| crate::oklib::png_chunk(b, crate::oklib::PACK_CHUNK)).collect();
        let answers: Vec<&[u8]> = theirs.iter().filter_map(|b| crate::oklib::png_chunk(b, crate::tree_answers::CHUNK)).collect();
        let own_pack = match crate::oklib::png_chunk(&made, crate::oklib::PACK_CHUNK) { Some(full) => crate::oklib::pack_delta(full, &packs)?, None => None };
        let own_answers = match crate::oklib::png_chunk(&made, crate::tree_answers::CHUNK) {
            Some(full) if answers.is_empty() => Some(full.to_vec()),
            Some(full) => crate::tree_answers::delta(full, &answers)?,
            None => None,
        };
        let mut card = without(&made, &[crate::oklib::PACK_CHUNK, crate::tree_answers::CHUNK])?;
        if let Some(p) = &own_pack { card = crate::tree_answers::with_chunk(&card, crate::oklib::PACK_CHUNK, p)?; }
        if let Some(a) = &own_answers { card = crate::tree_answers::with_chunk(&card, crate::tree_answers::CHUNK, a)?; }
        card = crate::tree_answers::with_chunk(&card, DNA_CHUNK, &serde_json::to_vec(&record).unwrap())?;
        write(out, &card)?;
        Ok(format!("{summary}; depends on her parents: card {} bytes (whole {}), own pack {} bytes, own answers {} bytes", card.len(), made.len(),
            own_pack.as_ref().map_or(0, Vec::len), own_answers.as_ref().map_or(0, Vec::len)))
    }

    /// A child that depends on her parents written as a whole card to `out`: her pack and answers with theirs, every
    /// outfit opened strictly from it (opens from her own data and the shared library alone, the parents not needed).
    pub fn export_into(lib: Option<&Path>, game: &Path, card: &Path, out: &Path) -> Result<String, String> {
        let bytes = read(card)?;
        if !is_dependent(&bytes) { return Err(format!("{}: not a child that depends on her parents (already a whole card)", card.display())); }
        let whole = with_parents(bytes, card)?;
        let mut record = dna(&whole).unwrap_or_default();
        record["depends"] = serde_json::Value::Null;
        record["exported_from"] = absolute(card).display().to_string().into();
        let whole = crate::tree_answers::with_chunk(&whole, DNA_CHUNK, &serde_json::to_vec(&record).unwrap())?;
        write(out, &whole)?;
        let lib = lib.map(Path::to_owned).or_else(crate::oklib::configured_library).ok_or("OK base library not configured")?;
        let (digest, _, made, pack) = crate::oklib::remake_ok_card(&lib, game, out)?;
        write(out, &made)?;
        Ok(format!("whole card {} bytes, pack {pack} bytes, digest {digest}", made.len()))
    }

    fn breed_whole(lib: Option<&Path>, game: &Path, mother: &Path, father: &Path, seed: u64, out: &Path) -> Result<String, String> {
        let ok = (crate::oklib::is_library_card(mother), crate::oklib::is_library_card(father));
        let needs_ok = ok.0 || ok.1;
        let lib = if needs_ok { Some(lib.map(Path::to_owned).or_else(crate::oklib::configured_library).ok_or("OK base library not configured")?) } else { None };
        let parent = |path: &Path, is_ok: bool| -> Result<Vec<u8>, String> {
            // (a parent that depends on her own parents: with theirs, as she opens)
            if needs_ok && !is_ok { let (_, _, made, _) = crate::oklib::remake_ok_card(lib.as_deref().unwrap(), game, path)?; Ok(made) }
            else { Ok(std::sync::Arc::unwrap_or_clone(with_parents(read(path)?, path)?)) }
        };
        let (m, f) = (parent(mother, ok.0)?, parent(father, ok.1)?);
        let Some(lib) = lib else { let (child, _, summary) = breed(&m, &f, seed, (mother, father))?; write(out, &child)?; return Ok(summary); };
        // A gene whose part neither parent's data can show (a mod's list entry neither of them read: Raiden's mod eye
        // highlight, which her Material Editor rows cover, on a granddaughter without them) is taken from the other parent.
        let mut forced = BTreeMap::new();
        // Her hair comes from one parent whole. A parent whose own hairstyle cannot be shown (his card names a back
        // hair no list has: crowd_C011, 2026-11-23) would make her bald, so her hair comes from the other one. Nothing
        // to choose when neither can show hers: the draw stands.
        let mut groups = BTreeMap::new();
        let bald = |path: &Path| match crate::outfit_gaps::hairstyle_gaps(game, path) {
            Ok(gaps) => { if !gaps.is_empty() { eprintln!("ok-extract: breed: {} cannot show her own hairstyle: {}", path.display(),
                gaps.iter().map(|g| format!("cat {} id {} guid {}", g.category, g.id, g.guid)).collect::<Vec<_>>().join(", ")); } !gaps.is_empty() }
            Err(e) => { eprintln!("ok-extract: breed: {}: hairstyle not checked ({e})", path.display()); false }
        };
        match (bald(mother), bald(father)) {
            (false, true) => { groups.insert("hair".to_owned(), false); }
            (true, false) => { groups.insert("hair".to_owned(), true); }
            _ => {}
        }
        for attempt in 0.. {
            let bred = breed_forced(&m, &f, seed, (mother, father), &forced, &groups)?;
            match seal(&lib, game, &bred, if bred.from_father { &m } else { &f }, out) {
                Ok(sealing) => {
                    // Her hairstyle gene only carries the game's hair slots. A parent whose hair is made of accessories
                    // has an empty hairstyle, and her accessories go with the base's outfits, not with the gene: a
                    // child who drew that empty hairstyle from the parent she is not built on came out with no hair at
                    // all (lan x luo_tianyi_2024, 2026-11-25). Seen on the sealed child, the hairstyle comes from the
                    // other parent instead; nothing to do when the other one leaves her bald too.
                    // Two hairstyles at once. Her hairstyle gene carries only the game's hair slots, while hair made
                    // of **accessories** comes with the outfits, from the base parent. When the two are different
                    // people the child wears both: megumin × raiden seed 44 (2026-11-28) had megumin's bob on her
                    // head and Raiden's braid hanging off the back of it, in two colours -- a wig on top of hair, and
                    // the first thing anyone would notice. So when the base's own hair is made of accessories, the
                    // hairstyle gene comes from the base too: the slots and the accessories are then the pair that
                    // parent's head was built from (hers may be empty, and her accessory hair is the hair). Only the
                    // base is asked -- the other parent's accessory hair is not inherited at all, so nothing stacks.
                    if !groups.contains_key("hair") && bred.hair_from_father != bred.from_father
                        && hair_is_all_accessories(&lib, game, if bred.from_father { father } else { mother }) {
                        groups.insert("hair".to_owned(), bred.from_father);
                        crate::profile::line(format!("ok-extract: breed: the {}'s hair is all accessories, and accessories come with her outfits: \
taking the hairstyle gene from her too, so the child does not wear two hairstyles",
                            if bred.from_father { "father" } else { "mother" }));
                        continue;
                    }
                    if !groups.contains_key("hair") && bald_card(&lib, game, out) {
                        groups.insert("hair".to_owned(), !bred.hair_from_father);
                        eprintln!("ok-extract: breed: the child had no hair (her hairstyle gene came from the {}, whose own hair is not in the hairstyle slots): taking it from the other parent",
                            if bred.hair_from_father { "father" } else { "mother" });
                        continue;
                    }
                    let changed = if forced.is_empty() { String::new() } else { format!("; genes from the other parent (her parents' data could not show them): {}", forced.keys().cloned().collect::<Vec<_>>().join(", ")) };
                    return Ok(format!("{}; {sealing}{changed}", bred.summary));
                }
                Err(e) => {
                    let mut more = genes_to_change(&bred, &catalogue_gaps(&e));
                    // A mixed outfit that cannot open (a top and a bottom from different parents ask for a body mask
                    // neither parent's data has: texture_payload ... bodymask, 2026-11-22): that outfit stays the base's.
                    if more.is_empty() {
                        for o in failing_outfits(&e) { if bred.mixed_outfits.contains(&o) { more.insert(unmixed_key(o), true); } }
                    }
                    if attempt >= 6 || more.is_empty() || more.iter().all(|(k, v)| forced.get(k) == Some(v)) { return Err(e); }
                    eprintln!("ok-extract: breed: sealing failed: {}", e.chars().take(800).collect::<String>());
                    eprintln!("ok-extract: breed: {} gene(s) her parents' data cannot show, taken from the other parent: {more:?}", more.len());
                    forced.extend(more);
                }
            }
        }
        unreachable!()
    }

    /// Whether **all** of this card's hair is made of accessories: she has hair-ish accessories and nothing in the
    /// game's hair slots. Raiden, Keqing, Hu Tao and Alice are like this (measured 2026-11-28: no `hair_*` part at
    /// all); megumin is not (`hair_b` + 7 × `hair_f` under her ribbons). Hair-ish is `portable::hairdeck`'s telling
    /// apart (a hair shader, "hair"/"kami" in the mesh or renderer name, or the 髪 accessory category), the same one
    /// that decides what a HairDeck picture of her face may leave out -- so hats, bunny ears, pins and ribbons do
    /// not count. "Some of her hair is accessories" is **not** enough to ask this question: nearly every card has a
    /// ribbon, and tying the hairstyle gene to the base for all of them would end the gene.
    fn hair_is_all_accessories(lib: &Path, game: &Path, card: &Path) -> bool {
        match crate::oklib::open_original_card(game, card, 0).unwrap_or_else(|| crate::session::open(lib, Some(card), 0)) {
            Ok(s) => {
                let not_hair = crate::portable::hairdeck::non_hair_accessory_parts(&s);
                let visible = |p: &crate::session::SessionPart| p.render_visible;
                let slots = s.parts.iter().any(|p| visible(p) && p.role.starts_with("hair"));
                let accessory_hair = s.parts.iter().enumerate()
                    .any(|(i, p)| visible(p) && p.role == "accessory" && !not_hair.contains(&i));
                accessory_hair && !slots
            }
            Err(e) => { crate::profile::line(format!("ok-extract: breed: {}: accessory hair not checked ({e})", card.display())); false }
        }
    }

    /// She opens with no hair at all (`portable::hairdeck::visible_hair_parts`). A card that cannot be opened is not
    /// called bald: the caller is about to return it, and its own error says more than this would.
    fn bald_card(lib: &Path, game: &Path, card: &Path) -> bool {
        match crate::oklib::open_original_card(game, card, 0).unwrap_or_else(|| crate::session::open(lib, Some(card), 0)) {
            Ok(s) => crate::portable::hairdeck::visible_hair_parts(&s).is_empty(),
            Err(e) => { eprintln!("ok-extract: breed: the child was not checked for hair ({e})"); false }
        }
    }

    /// The child sealed as an OK card with the other parent's pack and answers, written to `out`.
    fn seal(lib: &Path, game: &Path, bred: &Bred, other: &[u8], out: &Path) -> Result<String, String> {
        let child = bred.card.clone();
        let merged = match crate::oklib::png_chunk(other, crate::oklib::PACK_CHUNK) { Some(pack) => crate::oklib::merge_card_pack(&child, pack)?, None => child };
        // Both parents' answers (her questions ask about both): recorded again from the shared library they would lose
        // the third-party mods of the parent whose pack is not the base's.
        let (merged, keep) = match (crate::oklib::png_chunk(other, crate::tree_answers::CHUNK), crate::oklib::png_chunk(&merged, crate::tree_answers::CHUNK).is_some()) {
            (Some(answers), true) => (crate::tree_answers::merge(&merged, answers)?, true),
            _ => (crate::cardbake::strip_answers(&merged).into_owned(), false),
        };
        // (her mix asks questions neither parent did: those the shared library can answer are)
        let (sealed, sealing) = if keep { crate::oklib::seal_card_adding_answers(lib, &merged)? } else { crate::oklib::seal_card_with(lib, &merged, true)? };
        write(out, &sealed)?;
        let (digest, _, made, pack) = crate::oklib::remake_ok_card(lib, game, out)?;
        write(out, &made)?;
        Ok(format!("sealed: {sealing}; digest {digest} pack={pack}"))
    }

    /// `card` shown by `picture` (a PNG), written to `out` (may be `card`).
    pub fn repicture_into(card: &Path, picture: &Path, out: &Path) -> Result<String, String> {
        let made = repicture(&read(card)?, &read(picture)?)?;
        write(out, &made)?;
        Ok(format!("picture {} bytes", made.len()))
    }
}

#[cfg(test)]
mod parent_lookup_tests {
    use super::*;

    /// A card file with an identity and nothing else: enough for `find_parent`, which decides by the `okId` chunk.
    fn card(id: &str) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in [(b"IHDR", &[0u8; 13][..]), (b"IDAT", b"x"), (b"IEND", b"")] {
            png.extend((data.len() as u32).to_be_bytes());
            png.extend(kind);
            png.extend(data);
            png.extend(crc32(kind, data).to_be_bytes());
        }
        crate::oklib::with_card_identity(&png, id).unwrap()
    }
    fn crc32(kind: &[u8], data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for byte in kind.iter().chain(data) {
            crc ^= *byte as u32;
            for _ in 0..8 { crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 }; }
        }
        !crc
    }
    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ok-breed-parent-{name}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The card remembers where her parent was; a user who moves her, or tidies the folders, makes every one of those
    /// spellings wrong while the parent card is still right there. She has to open anyway: she carries only what her
    /// parents do not, so "the path changed" would otherwise mean "the card is dead".
    #[test]
    fn a_parent_that_moved_is_found_by_name_and_identity() {
        // An identity is 64 hex digits (`ok_card_mods::card_identity`); anything else is not read as one.
        let (mine, hers) = ("a".repeat(64), "b".repeat(64));
        let root = temp("moved");
        // A folder of its own, not under `root`: "moved away entirely" has to be a tree the search cannot reach from
        // her, because reaching the family from two folders up is the whole point of the search.
        let elsewhere = temp("elsewhere").join("deeper");
        let family = root.join("family");
        std::fs::create_dir_all(&family).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(family.join("mother.png"), card(&mine)).unwrap();
        // What the child recorded: both spellings point at where the card is not any more.
        let record = serde_json::json!({ "name": "Mother", "file": "mother.png",
            "relative": "../gone/mother.png", "path": root.join("gone/mother.png").display().to_string(), "id": mine });

        // She sits beside her parent: found in her own folder.
        let (found, _) = find_parent(&record, &family.join("child.png")).unwrap();
        assert_eq!(found, family.join("mother.png"));
        // She was moved into a subfolder of the family's: found one level up.
        let under = family.join("children");
        std::fs::create_dir_all(&under).unwrap();
        let (found, _) = find_parent(&record, &under.join("child.png")).unwrap();
        assert_eq!(found, family.join("mother.png"));
        // She was moved away entirely and the folders are not related: nothing is found, and the message says what
        // was looked for and what to do -- never a silent wrong parent.
        let message = find_parent(&record, &elsewhere.join("child.png")).unwrap_err();
        assert!(message.contains("mother.png"), "{message}");
        assert!(message.contains(PARENT_DIRS_ENV), "the way out has to be in the message: {message}");
        // ... unless the folder she is in is given.
        std::env::set_var(PARENT_DIRS_ENV, format!("{}", family.display()));
        let (found, _) = find_parent(&record, &elsewhere.join("child.png")).unwrap();
        std::env::remove_var(PARENT_DIRS_ENV);
        assert_eq!(found, family.join("mother.png"));

        // Same name, different person: used only because nothing else matched, which is the existing warning's case.
        let other = temp("other");
        std::fs::write(other.join("mother.png"), card(&hers)).unwrap();
        let (found, _) = find_parent(&record, &other.join("child.png")).unwrap();
        assert_eq!(found, other.join("mother.png"));
        // The real one wins over the namesake when both are in reach.
        std::fs::create_dir_all(other.join("real")).unwrap();
        std::fs::write(other.join("real/mother.png"), card(&mine)).unwrap();
        let (found, _) = find_parent(&record, &other.join("real/child.png")).unwrap();
        assert_eq!(found, other.join("real/mother.png"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&other);
        if let Some(p) = elsewhere.parent() { let _ = std::fs::remove_dir_all(p); }
    }

    /// The bytes a save opens must not say "I depend on my parents" any more: a strict open copies the card into the
    /// library's `work/` folder, and from there the merge would start again, looking for parents that are nowhere near
    /// it. Measured as exactly that: `--oklib card` on a child whose parents were only findable from her own folder
    /// failed inside the refreshed open with "her parent ... is missing" (2026-11-28).
    #[test]
    fn the_merged_card_a_save_opens_no_longer_depends_on_anyone() {
        let root = temp("merged");
        let id = "c".repeat(64);
        std::fs::write(root.join("mother.png"), card(&id)).unwrap();
        let record = serde_json::json!({ "generation": 1, "depends": { "mother": true, "father": false },
            "mother": { "name": "Mother", "file": "mother.png", "id": id, "relative": "mother.png" } });
        let child = crate::tree_answers::with_chunk(&card(&"d".repeat(64)), DNA_CHUNK, &serde_json::to_vec(&record).unwrap()).unwrap();
        let child_path = root.join("child.png");
        std::fs::write(&child_path, &child).unwrap();
        assert!(is_dependent(&child), "the fixture has to be a dependent child");
        let merged = merged_for_open(child, &child_path).unwrap();
        assert!(!is_dependent(&merged), "a save would open these bytes and merge all over again");
        // Her own file is untouched: only what a save *opens* loses the record, never what it writes.
        assert!(is_dependent(&std::fs::read(&child_path).unwrap()), "the card on disk must still be the dependent one");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The search must not become a walk of a card library, and must not follow a junction into one.
    #[test]
    fn the_search_is_bounded_in_depth_and_folders() {
        let root = temp("bounded");
        let mut deep = root.clone();
        for level in 0..8 { deep = deep.join(format!("l{level}")); }
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("mother.png"), card(&"a".repeat(64))).unwrap();
        let mut budget = 4000usize;
        assert!(find_named(&root, "mother.png", 4, &mut budget).is_none(), "deeper than the depth asked for");
        let mut spent = 0usize;
        assert!(find_named(&root, "mother.png", 8, &mut spent).is_none(), "no folders left in the budget");
        let mut enough = 4000usize;
        assert_eq!(find_named(&root, "mother.png", 8, &mut enough), Some(deep.join("mother.png")));
        assert!(enough < 4000, "the budget is spent as folders are looked in");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 有壓過無: a part beats nothing, and the nothing is carried on like any other recessive allele.
    #[test]
    fn a_part_shows_over_nothing_and_the_nothing_is_still_carried() {
        let hair = |id: i64| Value::Map(vec![("parts".into(), Value::Array(vec![
            Value::Map(vec![("id".into(), Value::from(id))])]))]);
        const KEY: &str = "hair.parts.0.id";
        let run = |seed: u64, carried: (BTreeMap<String, Value>, BTreeMap<String, Value>), a: i64, b: i64| {
            let mut m = Mixer { rng: Rng(seed), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(),
                groups: BTreeMap::new(), carried, contributed: BTreeMap::new(),
                hidden: BTreeMap::new(), surfaced: Default::default() };
            let child = m.mix("hair", "", &hair(a), &hair(b));
            let id = map_get(&child, "parts").and_then(|p| p.as_array().and_then(|a| a.first().cloned()))
                .and_then(|p| map_get(&p, "id").and_then(|i| i.as_i64())).unwrap();
            (id, m.hidden.get(KEY).and_then(|v| v.as_i64()))
        };
        // She has no hair in this slot, he does: every seed gives the child his, not a coin toss -- this is the
        // "child came out bald" case. And her nothing is carried: it is recessive, not thrown away.
        for seed in 0..32u64 {
            assert_eq!(run(seed, Default::default(), 0, 12), (12, Some(0)), "seed {seed}");
            assert_eq!(run(seed, Default::default(), 12, 0), (12, Some(0)), "seed {seed}, the other way round");
        }
        // Both have a part: nothing is dominant here, the ordinary draw decides, so both outcomes still happen.
        let seen: std::collections::BTreeSet<i64> = (0..32u64).map(|s| run(s, Default::default(), 7, 12).0).collect();
        assert_eq!(seen, [7, 12].into_iter().collect(), "two real parts are still drawn: {seen:?}");
        // Both have nothing: she has nothing, and nothing to carry either.
        assert_eq!(run(1, Default::default(), 0, 0), (0, None));

        // The nothing is not thrown away, it is recessive -- and recessive means it shows when **both** sides give
        // it. Two parents who each show a part but carry a nothing have children with no hair in that slot now and
        // then, which is the grandparents' trait coming back.
        let carriers: BTreeMap<String, Value> = [(KEY.to_owned(), Value::from(0))].into_iter().collect();
        let got: std::collections::BTreeSet<i64> =
            (0..64u64).map(|s| run(s, (carriers.clone(), carriers.clone()), 12, 12).0).collect();
        assert!(got.contains(&0), "a carried nothing must be able to show again: {got:?}");
        assert!(got.contains(&12), "and the part still shows the rest of the time: {got:?}");
        // Against a parent who has a part on both of her alleles it never shows -- that is the whole point of
        // calling it recessive, and it is why the child is not bald half the time any more.
        let only_her: std::collections::BTreeSet<i64> =
            (0..64u64).map(|s| run(s, (carriers.clone(), BTreeMap::new()), 12, 12).0).collect();
        assert_eq!(only_her, [12].into_iter().collect(), "one carrier is not enough: {only_her:?}");

        // Only the named fields treat 0 as nothing: head 0 is a real head, and `foregroundEyes` 0 is a setting off.
        assert!(present_over_absent("hair.parts.3.id", &Value::from(0), &Value::from(9)).is_some());
        assert!(present_over_absent("face.moleId", &Value::from(0), &Value::from(9)).is_some());
        assert!(present_over_absent("face.headId", &Value::from(0), &Value::from(9)).is_none(), "head 0 is a head");
        assert!(present_over_absent("face.foregroundEyes", &Value::from(0), &Value::from(1)).is_none());
        // A name says it plainly, whatever the field.
        assert_eq!(present_over_absent("x.y", &Value::from("なし"), &Value::from("a bow")), Some(true));
        assert_eq!(present_over_absent("x.y", &Value::from("a bow"), &Value::from("")), Some(false));
    }

    /// A gene she does not show she still carries, and it can show again in her own children. The draw happens only
    /// where something is carried, so two ordinary cards make the child they always made.
    #[test]
    fn a_carried_gene_can_show_again_in_the_next_generation() {
        const KEY: &str = "face.pupil.id";
        let face = |id: i64| Value::Map(vec![("pupil".into(), Value::Map(vec![("id".into(), Value::from(id))]))]);
        let id_of = |v: &Value| map_get(v, "pupil").and_then(|p| map_get(p, "id")).and_then(|i| i.as_i64()).unwrap();
        let carrying = |pairs: &[(&str, i64)]| -> BTreeMap<String, Value> {
            pairs.iter().map(|(k, v)| ((*k).to_owned(), Value::from(*v))).collect()
        };
        let run = |seed: u64, carried: (BTreeMap<String, Value>, BTreeMap<String, Value>), a: i64, b: i64| {
            let mut m = Mixer { rng: Rng(seed), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(),
                groups: BTreeMap::new(), carried, contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
            let child = m.mix("face", "", &face(a), &face(b));
            (id_of(&child), m.hidden.get(KEY).and_then(|v| v.as_i64()), m.contributed.len())
        };

        // Two ordinary cards: she shows one parent's pupils and carries the other's, and **nothing was drawn for
        // the carrier** (`contributed` empty) -- that is what keeps a seed making the same child as before.
        for seed in 0..32u64 {
            let (shown, hidden, draws) = run(seed, Default::default(), 3, 8);
            assert!(shown == 3 || shown == 8, "{shown}");
            assert_eq!(hidden, Some(if shown == 3 { 8 } else { 3 }), "the allele she did not show is the one she carries");
            assert_eq!(draws, 0, "a pair that carries nothing must not draw");
        }

        // Her mother shows 3 and carries 8 (from the grandparents); the father shows 5. The child can show 8 --
        // a gene neither of her parents shows -- and whatever happens it is one of the three alleles in play.
        let mut seen: std::collections::BTreeSet<i64> = Default::default();
        for seed in 0..64u64 {
            let (shown, _, _) = run(seed, (carrying(&[(KEY, 8)]), BTreeMap::new()), 3, 5);
            assert!([3, 5, 8].contains(&shown), "an allele out of nowhere: {shown}");
            seen.insert(shown);
        }
        assert!(seen.contains(&8), "a carried allele must be able to show again: saw {seen:?}");
        assert!(seen.contains(&5) && seen.contains(&3), "and the shown ones still do: saw {seen:?}");

        // Both show the same and one carries another: the pair can still be two different alleles, so what she
        // does not show is carried on.
        let (shown, hidden, _) = run(7, (carrying(&[(KEY, 8)]), BTreeMap::new()), 3, 3);
        assert!(shown == 3 || shown == 8);
        assert_eq!(hidden, Some(if shown == 3 { 8 } else { 3 }));

        // Carried alleles travel as `okDn` does: what `alleles_record` writes, `carried_alleles` reads back.
        let hidden: BTreeMap<String, Value> = carrying(&[(KEY, 8), ("face.head.id", 2)]);
        let record = alleles_record(&hidden);
        assert_eq!(record["face.pupil.id"], serde_json::json!(8));
        assert_eq!(record["face.head.id"], serde_json::json!(2));

        // The retry that saves a child who cannot be opened (`file::breed_whole`) must be able to get rid of a
        // resurfaced allele: a forced field uses what the parents show, never what they carry.
        let mut m = Mixer { rng: Rng(1), picks: BTreeMap::new(), sources: BTreeMap::new(),
            forced: [(KEY.to_owned(), true)].into_iter().collect(), groups: BTreeMap::new(),
            carried: (carrying(&[(KEY, 8)]), BTreeMap::new()), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
        assert_eq!(id_of(&m.mix("face", "", &face(3), &face(5))), 5, "forced takes the father's own value");
        assert_eq!(m.contributed.len(), 0, "and does not draw a carrier at all");

        // Only the body, face and hair carry: a personality option resurfacing is noise, not a trait.
        let mut m = Mixer { rng: Rng(1), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(),
            groups: BTreeMap::new(), carried: (carrying(&[("parameter.personality", 8)]), BTreeMap::new()),
            contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
        let _ = m.mix("parameter", "", &Value::Map(vec![("personality".into(), Value::from(3))]),
            &Value::Map(vec![("personality".into(), Value::from(5))]));
        assert_eq!(m.contributed.len(), 0, "parameters do not carry");
    }

    fn mixer(seed: u64, picks: &[(&str, bool)]) -> Mixer {
        Mixer { rng: Rng(seed), picks: picks.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
            sources: BTreeMap::new(), forced: BTreeMap::new(), groups: BTreeMap::new(), carried: Default::default(), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() }
    }

    /// A `KKEx` with ABMX data for the named bones, each scaled `s` on all three axes.
    fn abm(bones: &[(&str, f32)]) -> Value {
        let mut kkex = Value::Map(Vec::new());
        let list: Vec<Value> = bones.iter().map(|(name, s)| Value::Array(vec![(*name).into(),
            Value::Array(vec![abmx_data_value(&[*s, *s, *s, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])]), Value::from(0)])).collect();
        abmx_write(&mut kkex, &list);
        kkex
    }
    /// The x scale of each bone of a `KKEx`, read back through the production decoder (`abmx::decode`), which is also
    /// what proves the ext 99 / LZ4 blob `abmx_write` makes is the shape the game and the card reader read.
    fn abm_scales(kkex: &Value) -> Vec<(String, f32)> {
        let plugin = map_get(kkex, ABMX).expect("ABMX kept");
        let data = match plugin { Value::Array(a) => a[1].clone(), rest => rest.clone() };
        let raw = map_get(&data, "boneData").and_then(|v| v.as_slice()).expect("boneData");
        crate::abmx::decode(raw).into_iter().map(|b| (b.name, b.coord[0].scale[0])).collect()
    }

    #[test]
    fn the_bones_blend_and_a_bone_only_one_parent_moved_comes_partway() {
        // Both parents moved the bone: hers 1.0, his 2.0, so the child is somewhere between, neither parent's value.
        let (mut base, other) = (abm(&[("cf_j_bust00_L", 1.0)]), abm(&[("cf_j_bust00_L", 2.0)]));
        abmx_bones(&mut base, &other, &mut mixer(1, &[]));
        let x = abm_scales(&base)[0].1;
        assert!(x > 1.0 && x < 2.0, "blended between the parents, got {x}");

        // Only she moved it (his card has no ABMX at all): it blends against the default, so the child keeps part of
        // her deviation -- not all of it, and not none of it.
        let mut base = abm(&[("cf_j_bust00_L", 2.0)]);
        abmx_bones(&mut base, &Value::Map(Vec::new()), &mut mixer(2, &[]));
        let x = abm_scales(&base)[0].1;
        assert!(x > 1.0 && x < 2.0, "blended against the default, got {x}");

        // Only he moved it: the bone is in the child even though the base parent never had it.
        let mut base = Value::Map(Vec::new());
        abmx_bones(&mut base, &abm(&[("cf_j_bust00_L", 2.0)]), &mut mixer(3, &[]));
        let bones = abm_scales(&base);
        assert_eq!(bones.len(), 1, "{bones:?}");
        assert!(bones[0].1 > 1.0 && bones[0].1 < 2.0, "{bones:?}");

        // Neither has any: nothing is written, so a card with no ABMX does not grow one.
        let mut base = Value::Map(Vec::new());
        abmx_bones(&mut base, &Value::Map(Vec::new()), &mut mixer(4, &[]));
        assert!(map_get(&base, ABMX).is_none(), "{base:?}");

        // A bone both moved back to the default is dropped rather than kept as a row of 1s.
        let mut base = abm(&[("a", 1.0), ("cf_j_bust00_L", 2.0)]);
        abmx_bones(&mut base, &abm(&[("a", 1.0), ("cf_j_bust00_L", 2.0)]), &mut mixer(5, &[]));
        assert_eq!(abm_scales(&base).iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["cf_j_bust00_L"]);

        // **Never outside the two parents**, so there is no range to clamp to and none is invented: the weight is
        // between 0.25 and 0.75 of the way from one value to the other, with no mutation term (the shape sliders have
        // one, `Mixer::blend(shape: true)`, and those are clamped there). Both ends are values a real card already
        // has, so the child's is a proportion neither parent exceeds -- even for two body shapes as far apart as
        // 0.2 and 3.0. The project's own sanity bounds (`editor_mods::valid`) are what the result is held to.
        for seed in 0..64u64 {
            let mut base = abm(&[("cf_j_bust00_L", 0.2)]);
            abmx_bones(&mut base, &abm(&[("cf_j_bust00_L", 3.0)]), &mut mixer(seed, &[]));
            let x = abm_scales(&base)[0].1;
            assert!((0.2..=3.0).contains(&x), "seed {seed} left the parents' range: {x}");
        }
        let mut base = abm(&[("cf_j_bust00_L", 0.2)]);
        abmx_bones(&mut base, &abm(&[("cf_j_bust00_L", 3.0)]), &mut mixer(7, &[]));
        let plugin = map_get(&base, ABMX).unwrap();
        let data = match plugin { Value::Array(a) => a[1].clone(), rest => rest.clone() };
        let raw = map_get(&data, "boneData").and_then(|v| v.as_slice()).unwrap();
        assert!(crate::editor_mods::valid(&crate::editor_mods::EditorMods {
            abm: crate::abmx::decode(raw), pregnancy: Default::default() }), "the blend must pass the project's own bounds");
    }

    #[test]
    fn the_skin_overlays_go_by_group() {
        // A KSOX section (version 2) painting one PNG per (outfit 0, TexType).
        let ksox = |layers: &[(i64, &str)]| {
            let mut rows: Vec<(Value, Value)> = Vec::new();
            let mut lookup: Vec<(Value, Value)> = Vec::new();
            for (i, (t, png)) in layers.iter().enumerate() {
                rows.push((format!("_TextureID_{i}").into(), Value::Binary(png.as_bytes().to_vec())));
                lookup.push((Value::from(0), Value::Map(vec![(Value::from(*t), Value::from(i as i64))])));
            }
            // (one row per TexType under outfit 0: `skin_overlays` reads every pair the table holds)
            rows.push(("Lookup".into(), Value::Binary(encode(&Value::Map(lookup)))));
            Value::Map(vec![(KSOX.into(), Value::Array(vec![Value::from(2), Value::Map(rows)]))])
        };
        let painted = |v: &Value| -> Vec<(i64, String)> {
            let Some(plugin) = map_get(v, KSOX) else { return Vec::new() };
            let data = match plugin { Value::Array(a) => a[1].clone(), rest => rest.clone() };
            let tex: Vec<(i64, String)> = data.as_map().unwrap().iter().filter_map(|(k, val)| {
                let id = k.as_str()?.strip_prefix("_TextureID_")?.parse::<i64>().ok()?;
                Some((id, String::from_utf8_lossy(val.as_slice()?).into_owned()))
            }).collect();
            let mut out: Vec<(i64, String)> = Vec::new();
            for (_, tmap) in map_get(&data, "Lookup").map(unbin).unwrap().as_map().unwrap() {
                for (t, id) in tmap.as_map().unwrap() {
                    let png = tex.iter().find(|(i, _)| Some(*i) == id.as_i64()).map(|(_, p)| p.clone()).unwrap();
                    out.push((t.as_i64().unwrap(), png));
                }
            }
            out.sort();
            out
        };
        // (base is the mother, so a pick of the father means the group comes from the other parent)
        let skin_his = [("skin", true), ("skin.eyes", false)];
        let skin_hers = [("skin", false), ("skin.eyes", true)];

        // Both painted both halves of the skin: all of it goes to one parent, and it is that parent's own layers,
        // not a pixel average of the two -- which would look like no one.
        let (hers, his) = (ksox(&[(4, "her face"), (3, "her body")]), ksox(&[(4, "his face"), (3, "his body")]));
        let mut base = hers.clone();
        skin_overlays(&mut base, &his, false, &mut mixer(1, &skin_his));
        assert_eq!(painted(&base), vec![(3, "his body".into()), (4, "his face".into())]);
        let mut base = hers.clone();
        skin_overlays(&mut base, &his, false, &mut mixer(1, &skin_hers));
        assert_eq!(painted(&base), vec![(3, "her body".into()), (4, "her face".into())]);

        // Her face and her body are one skin: whatever is drawn, she never wears one parent's face over the other
        // parent's body (alice's pale face on megumin's cream body, with a seam at the neck -- seed 9111).
        for picks in [&skin_his, &skin_hers] {
            let mut base = hers.clone();
            skin_overlays(&mut base, &his, false, &mut mixer(1, picks));
            let rows = painted(&base);
            let whose = |t: i64| rows.iter().find(|(k, _)| *k == t).map(|(_, p)| p.split(' ').next().unwrap().to_owned());
            assert_eq!(whose(3), whose(4), "face and body came from different parents: {rows:?}");
        }

        // Only one parent painted anything: drawn to the parent who painted none she is bare, and drawn to the one
        // who did she has his, even where the base parent had nothing.
        let mut base = ksox(&[(4, "her face")]);
        skin_overlays(&mut base, &ksox(&[(3, "his body")]), false, &mut mixer(1, &skin_hers));
        assert_eq!(painted(&base), vec![(4, "her face".into())], "his body must not be printed under her face");
        let mut base = ksox(&[(4, "her face")]);
        skin_overlays(&mut base, &ksox(&[(3, "his body")]), false, &mut mixer(1, &skin_his));
        assert_eq!(painted(&base), vec![(3, "his body".into())], "her face goes with the skin she did not get");

        // Neither painted anything: a card with no KSOX does not grow one.
        let mut base = Value::Map(Vec::new());
        skin_overlays(&mut base, &Value::Map(Vec::new()), false, &mut mixer(1, &skin_his));
        assert!(map_get(&base, KSOX).is_none(), "{base:?}");

        // The eyes are their own group, and both eyes are one: she cannot take one eye from each parent.
        let mut base = ksox(&[(7, "her left"), (9, "her right"), (3, "her body")]);
        skin_overlays(&mut base, &ksox(&[(7, "his left"), (9, "his right"), (3, "his body")]), false,
            &mut mixer(1, &[("skin.eyes", true), ("skin", false)]));
        assert_eq!(painted(&base), vec![(3, "her body".into()), (7, "his left".into()), (9, "his right".into())]);
    }

    /// What is painted on a slot goes with the piece that slot is wearing: the top's overlays and the three masks
    /// travel with the top, the bottom's with the bottom, and a slot the donor left unpainted ends up unpainted.
    #[test]
    fn the_overlays_of_a_slot_follow_the_piece() {
        let kcox = |body: &str, bra: &str| {
            let rows = Value::Map(vec![
                ("BodyMask".into(), Value::from(body)),
                ("BraMask".into(), Value::from(bra)),
                ("ct_clothesTop".into(), Value::from(format!("{body} top"))),
                ("ct_clothesBot".into(), Value::from(format!("{body} bottom"))),
            ]);
            let overlays = Value::Map(vec![(Value::from(0), rows)]);
            Value::Map(vec![(KCOX.into(), Value::Array(vec![Value::from(1),
                Value::Map(vec![("Overlays".into(), Value::Binary(encode(&overlays)))])]))])
        };
        let rows_of = |v: &Value| -> Vec<(String, String)> {
            let plugin = map_get(v, KCOX).cloned().unwrap();
            let data = match plugin { Value::Array(a) => a[1].clone(), rest => rest };
            let overlays = map_get(&data, "Overlays").map(unbin).unwrap();
            overlays.as_map().unwrap().iter().find(|(k, _)| k.as_i64() == Some(0)).unwrap().1
                .as_map().unwrap().iter().map(|(k, v)| (k.as_str().unwrap_or("").to_owned(), v.as_str().unwrap_or("").to_owned())).collect()
        };
        // The real genes, so the slot lists under test are the ones breeding uses.
        let gene = |name: &str| *CLOTHES_GENES.iter().find(|g| g.0 == name).unwrap();
        let (top, bottom) = (gene("top"), gene("bottom"));
        let at = |rows: &[(String, String)], k: &str| rows.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        // Her top is the other parent's: his top overlays and his three masks come with it, and what is painted on
        // the slots she still owns stays hers.
        let mut base = kcox("hers", "her bra");
        clothes_overlays(&mut base, &kcox("his", "his bra"), &[(0, top)]);
        let rows = rows_of(&base);
        assert_eq!(at(&rows, "BodyMask").as_deref(), Some("his"), "{rows:?}");
        assert_eq!(at(&rows, "BraMask").as_deref(), Some("his bra"), "{rows:?}");
        // Her paint must not be left on his garment: 安可's cheongsam over the shop's dress, in breeding.
        assert_eq!(at(&rows, "ct_clothesTop").as_deref(), Some("his top"), "{rows:?}");
        // Her bottom is still hers, so it keeps her bottom's paint.
        assert_eq!(at(&rows, "ct_clothesBot").as_deref(), Some("hers bottom"), "{rows:?}");
        // Only the bottom is his (seed 9001's shape): his bottom paint travels, her top and masks do not move.
        let mut base = kcox("hers", "her bra");
        clothes_overlays(&mut base, &kcox("his", "his bra"), &[(0, bottom)]);
        let rows = rows_of(&base);
        assert_eq!(at(&rows, "ct_clothesBot").as_deref(), Some("his bottom"), "{rows:?}");
        assert_eq!(at(&rows, "BodyMask").as_deref(), Some("hers"), "{rows:?}");
        assert_eq!(at(&rows, "ct_clothesTop").as_deref(), Some("hers top"), "{rows:?}");
        // He painted nothing on this outfit: every slot his pieces bring ends up unpainted. Leaving her masks there
        // is what put a hole in her midriff (seed 7107), and leaving her top paint prints it on his garment.
        let mut base = kcox("hers", "her bra");
        let bare = Value::Map(vec![(KCOX.into(), Value::Array(vec![Value::from(1),
            Value::Map(vec![("Overlays".into(), Value::Binary(encode(&Value::Map(vec![(Value::from(0), Value::Map(vec![]))]))))])]))]);
        clothes_overlays(&mut base, &bare, &[(0, top)]);
        let rows = rows_of(&base);
        for slot in ["BodyMask", "BraMask", "ct_clothesTop"] { assert!(at(&rows, slot).is_none(), "{slot} in {rows:?}"); }
        assert_eq!(at(&rows, "ct_clothesBot").as_deref(), Some("hers bottom"), "{rows:?}");
        // She painted nothing on this outfit and he did: the row is made, so his paint still reaches his garment.
        let mut base = Value::Map(vec![(KCOX.into(), Value::Array(vec![Value::from(1),
            Value::Map(vec![("Overlays".into(), Value::Binary(encode(&Value::Map(vec![]))))])]))]);
        clothes_overlays(&mut base, &kcox("his", "his bra"), &[(0, top)]);
        let rows = rows_of(&base);
        assert_eq!(at(&rows, "ct_clothesTop").as_deref(), Some("his top"), "{rows:?}");
        assert_eq!(at(&rows, "BodyMask").as_deref(), Some("his"), "{rows:?}");
        assert!(at(&rows, "ct_clothesBot").is_none(), "{rows:?}");
        // Nothing taken from him: her overlays are untouched.
        let mut base = kcox("hers", "her bra");
        clothes_overlays(&mut base, &kcox("his", "his bra"), &[]);
        assert_eq!(rows_of(&base).iter().find(|(k, _)| k == "BodyMask").map(|(_, v)| v.as_str()), Some("hers"));
    }

    #[test]
    fn mixing_is_repeatable_and_between_the_parents() {
        let face = |v: f32| Value::Map(vec![("shapeValueFace".into(), Value::Array((0..52).map(|_| Value::F32(v)).collect())), ("headId".into(), Value::from(if v < 0.5 { 1 } else { 2 }))]);
        let run = |seed| { let mut m = Mixer { rng: Rng(seed), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(), groups: BTreeMap::new(), carried: Default::default(), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() }; m.mix("face", "", &face(0.2), &face(0.8)) };
        assert_eq!(run(7), run(7));
        let child = run(7);
        let values: Vec<f64> = map_get(&child, "shapeValueFace").unwrap().as_array().unwrap().iter().map(|v| as_f64(v).unwrap()).collect();
        assert!(values.iter().all(|v| (0.0..=1.0).contains(v)), "{values:?}");
        assert!(values.iter().any(|v| (v - 0.2).abs() > 1e-3 && (v - 0.8).abs() > 1e-3));
        assert!(matches!(map_get(&child, "headId").and_then(|v| v.as_i64()), Some(1 | 2)));
    }

    #[test]
    fn colours_blend_as_one() {
        let mut m = Mixer { rng: Rng(3), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(), groups: BTreeMap::new(), carried: Default::default(), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
        let c = |r: f32| Value::Array(vec![Value::F32(r), Value::F32(r), Value::F32(r), Value::F32(1.0)]);
        let out = m.mix("hair", "baseColor", &c(0.0), &c(1.0));
        let v: Vec<f64> = out.as_array().unwrap().iter().map(|v| as_f64(v).unwrap()).collect();
        assert!((v[0] - v[1]).abs() < 0.2 && (v[1] - v[2]).abs() < 0.2 && v[3] == 1.0, "{v:?}");
        // Hair in HSV: red and blue meet as a bright purple, not RGB's darker half.
        for seed in 0..32 {
            let mut m = Mixer { rng: Rng(seed), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(), groups: BTreeMap::new(), carried: Default::default(), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
            let rgb = |r: f32, g: f32, b: f32| Value::Array(vec![Value::F32(r), Value::F32(g), Value::F32(b), Value::F32(1.0)]);
            let out = m.mix("hair", "parts.0.baseColor", &rgb(0.9, 0.1, 0.1), &rgb(0.1, 0.1, 0.9));
            let v: Vec<f64> = out.as_array().unwrap().iter().map(|v| as_f64(v).unwrap()).collect();
            assert!(v[0].max(v[1]).max(v[2]) > 0.8, "darker than the parents: {v:?}");
        }
        let back = hsv_to_rgb(rgb_to_hsv([0.3, 0.6, 0.2]));
        assert!((back[0] - 0.3).abs() < 1e-9 && (back[1] - 0.6).abs() < 1e-9 && (back[2] - 0.2).abs() < 1e-9);
    }

    #[test]
    fn sideloader_entries_follow_the_value() {
        let entry = |slot: i64, guid: &str| Value::Binary(encode(&Value::Map(vec![("ModID".into(), guid.into()), ("Slot".into(), slot.into()), ("Property".into(), "ChaFileFace.hlUpId".into())])));
        let kkex = |rows: Vec<Value>| Value::Map(vec![(SIDELOADER.into(), Value::Array(vec![Value::from(1), Value::Map(vec![("info".into(), Value::Array(rows))])]))]);
        let custom = |v: i64| vec![Value::Map(vec![("hlUpId".into(), Value::from(v))]), Value::Map(vec![]), Value::Map(vec![])];
        let guids = |k: &Value| -> Vec<String> { map_get(k, SIDELOADER).and_then(|p| p.as_array()).map(|a| map_get(&a[1], "info").unwrap().as_array().unwrap().iter()
            .map(|e| map_get(&unbin(e), "ModID").unwrap().as_str().unwrap().to_owned()).collect()).unwrap_or_default() };
        // Her highlight 5 is her father's original one: her mother's dormant mod entry for slot 5 must not take it.
        let sources = BTreeMap::from([("face.hlUpId".to_owned(), Some(true))]);
        let mut base = kkex(vec![entry(5, "mother.mod")]);
        sideloader_select(&mut base, &kkex(vec![]), false, &custom(5), &sources, &|_| false);
        assert!(guids(&base).is_empty());
        // Her father's mod highlight (slot 5) comes with its entry; one for a value she lacks does not.
        let mut base = kkex(vec![entry(9, "mother.mod")]);
        sideloader_select(&mut base, &kkex(vec![entry(5, "father.mod")]), false, &custom(5), &sources, &|_| false);
        assert_eq!(guids(&base), ["father.mod"]);
    }

    #[test]
    fn clothes_mix_by_piece() {
        // Outfit 0: mother (base) wears top 1, bottom 2, bra 3, shorts 4; father top 11, bottom 0 (none), bra 13, shorts 14.
        let outfit = |ids: [i64; 4]| {
            let parts: Vec<Value> = (0..9).map(|i| Value::Map(vec![("id".into(), Value::from(*ids.get(i).unwrap_or(&0)))])).collect();
            join_coordinate(&Value::Map(vec![("parts".into(), Value::Array(parts)), ("subPartsId".into(), Value::Array(vec![]))]), b"rest")
        };
        let blocks = |ids| BTreeMap::from([("Coordinate".to_owned(), encode(&Value::Array(vec![Value::Binary(outfit(ids))])))]);
        let ids = |b: &BTreeMap<String, Vec<u8>>| { let (c, rest) = split_coordinate(&coordinate_entries(b)[0]).unwrap(); assert_eq!(rest, b"rest");
            clothes_parts(&c).iter().take(4).map(|p| map_get(p, "id").unwrap().as_i64().unwrap()).collect::<Vec<_>>() };
        for seed in 0..64 {
            let (mut mine, theirs) = (blocks([1, 2, 3, 4]), blocks([11, 0, 13, 14]));
            let mut m = Mixer { rng: Rng(seed), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(), groups: BTreeMap::new(), carried: Default::default(), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
            let taken = mix_clothes(&mut mine, &theirs, false, &mut m, &[]);
            let got = ids(&mine);
            // Never undressed: the father wears no bottom, so hers stays. Bra and shorts go together.
            assert_eq!(got[1], 2);
            assert!((got[2], got[3]) == (3, 4) || (got[2], got[3]) == (13, 14), "{got:?}");
            assert_eq!(taken.iter().any(|(_, g)| g.0 == "top"), got[0] == 11);
            assert_eq!(m.picks.get("top") == Some(&true), got[0] == 11);
        }
        // An outfit kept whole: nothing taken.
        let (mut mine, theirs) = (blocks([1, 2, 3, 4]), blocks([11, 12, 13, 14]));
        let mut m = Mixer { rng: Rng(3), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(), groups: BTreeMap::new(), carried: Default::default(), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
        assert!(mix_clothes(&mut mine, &theirs, false, &mut m, &[0]).is_empty());
        assert_eq!(ids(&mine), [1, 2, 3, 4]);
        assert_eq!(failing_outfits("sealing open failed: outfit 4: x | outfit 4 clothes [1] | outfit 12: y"), [4, 12]);
        // Bare below: the base (father) wears top 11 and no bottom; she never stays bare while the mother wears bottom 2.
        let mut skirted_seen = false;
        for seed in 0..64 {
            let (base, other) = (blocks([11, 0, 13, 14]), blocks([1, 2, 3, 4]));
            let mut mine = base.clone();
            let mut m = Mixer { rng: Rng(seed), picks: BTreeMap::new(), sources: BTreeMap::new(), forced: BTreeMap::new(), groups: BTreeMap::new(), carried: Default::default(), contributed: BTreeMap::new(), hidden: BTreeMap::new(), surfaced: Default::default() };
            let taken = mix_clothes(&mut mine, &other, true, &mut m, &[]);
            let skirted = cover_bare_outfits(&mut mine, &base, &other, &taken);
            let got = ids(&mine);
            assert_eq!(got[1], 2, "bare below: {got:?}");
            assert!(skirted.iter().all(|(o, g)| *o == 0 && g.0 == "bottom"));
            skirted_seen |= !skirted.is_empty();
        }
        assert!(skirted_seen);
    }

    #[test]
    fn names_mix() {
        let mut rng = Rng(1);
        let n = child_first_name("刻晴", "雷電", &mut rng);
        assert_eq!(n.chars().count(), 2);
        assert!(["刻電", "雷晴"].contains(&n.as_str()), "{n}");
    }
}
