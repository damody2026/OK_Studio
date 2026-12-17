//! Garment states of an open: the requested and the session's resolved states (thread scopes) and which garments and state nodes show.
use super::*;

thread_local! {
    pub(crate) static ACTIVE_CLOTHES_STATES: std::cell::Cell<Option<[u8; 9]>> = const { std::cell::Cell::new(None) };
    pub(crate) static REQUESTED_CLOTHES_STATES: std::cell::Cell<Option<[u8; 9]>> = const { std::cell::Cell::new(None) };
}

pub struct RequestedClothesScope(Option<[u8;9]>);
impl Drop for RequestedClothesScope {
    fn drop(&mut self){REQUESTED_CLOTHES_STATES.with(|cell|cell.set(self.0));}
}
pub fn request_clothes_states(states:[u8;9])->RequestedClothesScope {
    RequestedClothesScope(REQUESTED_CLOTHES_STATES.with(|cell|cell.replace(Some(states))))
}
pub fn explicit_requested_clothes_states()->Option<[u8;9]>{REQUESTED_CLOTHES_STATES.with(|cell|cell.get())}

/// A session owns its resolved `fileStatus.clothesState`. Keep it scoped so a
/// later card in the same process cannot inherit this card's state types.
pub struct ClothesStatesScope(Option<[u8; 9]>);

impl Drop for ClothesStatesScope {
    fn drop(&mut self) {
        ACTIVE_CLOTHES_STATES.with(|cell| cell.set(self.0));
    }
}

pub fn set_session_clothes_states(states: [u8; 9]) -> ClothesStatesScope {
    ClothesStatesScope(ACTIVE_CLOTHES_STATES.with(|cell| cell.replace(Some(states))))
}

/// Parse the requested runtime state; `set_session_clothes_states` applies the
/// card's StateType and linked-garment rules before prefab selection.
pub fn requested_clothes_states() -> [u8; 9] {
    if let Some(states)=REQUESTED_CLOTHES_STATES.with(|cell|cell.get()){return states;}
    let mut states = [0u8; 9];
    if let Ok(raw) = std::env::var("OK_CLOTHES_STATES") {
        for (i, value) in raw.split(',').take(9).enumerate() {
            if let Ok(state) = value.trim().parse::<u8>() {
                states[i] = state.min(3);
            }
        }
    }
    states
}

pub(crate) fn active_clothes_states() -> Option<[u8; 9]> { ACTIVE_CLOTHES_STATES.with(|cell| cell.get()) }
pub fn clothes_states() -> [u8; 9] {
    ACTIVE_CLOTHES_STATES.with(|cell| cell.get().unwrap_or_else(requested_clothes_states))
}

/// ChaFileStatus.MemberInit uses outdoor shoes (1). Studio card import does
/// not load saved Status; scene/runtime controls can explicitly select 0/1.
pub fn requested_shoes_type() -> u8 {
    std::env::var("OK_SHOES_TYPE").ok().and_then(|value| value.parse().ok()).unwrap_or(1)
}

/// Object-level visibility in ChaControl.DrawClothes, before switching the
/// DEF/NUGE child nodes. Gloves, socks and shoes have no loosened object;
/// pantyhose has only DEF and NUGE.
pub fn clothes_kind_visible(kind: usize, states: &[u8; 9], shoes_type: u8) -> bool {
    match kind {
        0..=3 => states[kind] != 3,
        4 | 6 => states[kind] == 0,
        7 => shoes_type == 0 && states[kind] == 0,
        8 => shoes_type == 1 && states[kind] == 0,
        5 => states[kind] <= 1,
        _ => false,
    }
}

thread_local! {
    // State nodes the garment-state filter looked at while collecting (collect_state_nodes).
    static STATE_NODES_SEEN: std::cell::RefCell<Option<Vec<(String, Option<i32>)>>> = const { std::cell::RefCell::new(None) };
}

/// `f()` and the state nodes (name, clothes category) whose visibility decided which of its meshes the garment-state
/// filter kept: the only way the garment states reach what `f` extracts. Same visibility of these nodes, same result.
pub(crate) fn collect_state_nodes<R>(f: impl FnOnce() -> R) -> (R, Vec<(String, Option<i32>)>) {
    struct Restore(Option<Vec<(String, Option<i32>)>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            // A collection around this one also depends on what this one saw.
            let seen = STATE_NODES_SEEN.with(|s| s.replace(self.0.take()));
            if let Some(seen) = seen { STATE_NODES_SEEN.with(|s| if let Some(outer) = s.borrow_mut().as_mut() { outer.extend(seen) }); }
        }
    }
    let restore = Restore(STATE_NODES_SEEN.with(|s| s.replace(Some(Vec::new()))));
    let result = f();
    let mut seen = STATE_NODES_SEEN.with(|s| s.borrow().clone()).unwrap_or_default();
    drop(restore);
    seen.sort();
    seen.dedup();
    (result, seen)
}

/// Notes the state nodes of these GameObject chains (no-op unless collecting).
pub(crate) fn note_state_nodes<'a>(names: impl Iterator<Item = &'a String>, clothes_category: Option<i32>) {
    STATE_NODES_SEEN.with(|s| if let Some(seen) = s.borrow_mut().as_mut() {
        for name in names {
            if clothes_state_node_visible(name, &[0; 9], clothes_category).is_some() { seen.push((name.to_ascii_lowercase(), clothes_category)); }
        }
    });
}

/// An open that keeps every garment state's meshes, as a prefab holds them: the state only shows and hides them
/// (ChaControl.UpdateVisible). One-on-one undresses her this way, without loading anything.
pub(crate) const ALL_STATES_SWITCH: &str = "OK_CLOTHES_ALL_STATES";
pub(crate) fn all_clothes_states() -> bool { crate::profile::var(ALL_STATES_SWITCH).is_ok_and(|v| v == "1") }
/// The state nodes over a mesh travel in its `runtime_textures` under this prefix (category:node): that map is
/// serialized with a part in every format, snapshots in cards included, and nothing walks its keys.
const STATE_NODE_KEY: &str = "#state:";
pub(crate) fn mark_state_nodes(mesh: &mut ExtractedMesh, chain: &[String], clothes_category: Option<i32>) {
    for name in chain {
        if clothes_state_node_visible(name, &[0; 9], clothes_category).is_some() {
            mesh.runtime_textures.insert(format!("{STATE_NODE_KEY}{}:{name}", clothes_category.unwrap_or(0)), [0; 5]);
        }
    }
}
/// Why a part reached us with no material, in the same carrier as the state nodes (`#state:`): one key, no change
/// to `ExtractedMesh`'s field order, so the library's recorded answers stay readable.
///
/// **UE has to tell these apart before it draws, not afterwards.** All three arrive as `"material": null`, and the
/// substitute-material fallback is right for one of them and wrong for the others: a renderer whose `m_Materials`
/// is empty or holds a null PPtr is one the original draws with no material either, so drawing it invents a part
/// (2026-12-17: `cf_bot_succubus_n_base`, a hidden other-state piece, came out as a black board across her thighs);
/// a material we could not resolve because its dependency CAB is not installed is one the original *does* draw, so
/// the substitute is what keeps it visible. A log line cannot be read from inside that decision -- the kind has to
/// travel with the part (`ok_part_source_material`), or UE ends up classifying it a second time and the two
/// classifications drift, the way `name` and `name_c` did.
const SOURCE_MATERIAL_KEY: &str = "#material:";
/// 1 empty `m_Materials`, 2 a null PPtr in it, 3 a reference we could not resolve. Never called for a part whose
/// material we did resolve: 0 means "nothing said", which is also what an answer recorded before this change says.
pub(crate) fn mark_source_material(mesh: &mut ExtractedMesh, kind: u8) {
    mesh.runtime_textures.insert(format!("{SOURCE_MATERIAL_KEY}{kind}"), [kind as i32; 5]);
}
/// The kind [`mark_source_material`] recorded, or 0 when none was (it has a material, or the answer predates this).
pub(crate) fn source_material_kind(runtime_textures: &std::collections::BTreeMap<String, [i32; 5]>) -> u8 {
    runtime_textures.keys().filter_map(|key| key.strip_prefix(SOURCE_MATERIAL_KEY))
        .filter_map(|kind| kind.parse::<u8>().ok()).max().unwrap_or(0)
}

/// Whether every state node over a renderer is active in these states, as activeInHierarchy.
pub(crate) fn state_nodes_shown(runtime_textures: &std::collections::BTreeMap<String, [i32; 5]>, states: &[u8; 9]) -> bool {
    runtime_textures.keys().filter_map(|key| key.strip_prefix(STATE_NODE_KEY)).all(|node| {
        let Some((category, name)) = node.split_once(':') else { return true };
        let category = category.parse::<i32>().ok().filter(|c| *c != 0);
        clothes_state_node_visible(name, states, category) != Some(false)
    })
}

pub(crate) fn clothes_state_node_visible(name: &str, states: &[u8; 9], clothes_category: Option<i32>) -> Option<bool> {
    let (prefix, suffix) = name.rsplit_once('_')?;
    let variant = match suffix.to_ascii_lowercase().as_str() {
        "a" => 0, "b" => 1, "c" => 2, _ => return None,
    };
    let prefix = prefix.to_ascii_lowercase();
    let kind = match prefix.as_str() {
        "n_top" | "o_inner" => 0,
        "n_bot" => 1,
        "n_uwt" | "o_bra" => 2,
        "n_uwb" => 3,
        "n_panst" => 5,
        "n_socks" => 6,
        "n_shoes_inner" => 7,
        "n_shoes_outer" | "n_shoes" => 8,
        _ => return None,
    };
    // Bool8.Any(n) in the decompiled DrawClothes is an AND. Main top/bottom
    // and bra variants each contain a region controlled by the adjacent
    // garment's state; top subparts instead use topPartsKey[top_state].
    let selected = match (clothes_category, prefix.as_str()) {
        (Some(200..=202 | 210..=212), _) => states[0] == variant,
        (Some(105), "n_top" | "o_inner") => states[0] == variant,
        (Some(105), "n_bot") => states[0] != 3 && match variant {
            0 => states[1] == 0, 1 => states[1] != 0, _ => false,
        },
        (Some(106), "n_bot") => states[1] == variant,
        (Some(106), "n_top") => states[1] != 2 && match variant {
            0 => states[0] == 0, 1 => states[0] != 0, _ => false,
        },
        (Some(107), "n_top" | "n_uwt" | "o_bra") => states[2] == variant,
        (Some(107), "n_bot") => states[2] != 3 && match variant {
            0 => states[3] == 0, 1 => states[3] != 0, _ => false,
        },
        (Some(108), "n_bot" | "n_uwb") => states[3] == variant,
        (Some(105..=112), _) => states[(clothes_category.unwrap() - 105) as usize] == variant,
        _ => states[kind] == variant,
    };
    Some(selected)
}
