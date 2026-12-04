//! Her own room in the girls' dorm (攻略 R2 #48): each heroine sleeps, and spends her time upstairs, in one room of
//! her own, kept by her stable id (okId / card sha) in the save (store "dorm_rooms"), so a different roster does not
//! put her in another heroine's bed. Before, the bed was the slot's: beds[(slot-1) % beds], by the roster's index.
//!
//! `dorm_room` {rooms, assigned, present, her} -> {room, assigned, reclaimed, shared}
//!   rooms: the girls' rooms with a bed (city_places.json anchor "room"), any order: taken in sorted order.
//!   assigned: her id -> room, as the save has it. present: the stable ids of this cast's heroines.
//! 1. Hers already, and the room is still one of them: kept, for good.
//! 2. Else the first room nobody holds.
//! 3. All held: the room of a heroine who is not in this cast (the first such room in room order) is hers now; that
//!    heroine gets a room again when she is back (rule 2 or 3). A heroine in the cast never loses hers.
//! 4. Every room held by heroines of this cast (more heroines than rooms): none; she sleeps in a bed outside the rooms.
//! shared: rooms more than one heroine holds in the answer (never, by the rules above; the save's own may have them).
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

pub struct Assignment {
    pub room: Option<String>,
    pub assigned: BTreeMap<String, String>,
    pub reclaimed: Option<String>,
}

pub fn assign(rooms: &[String], assigned: &BTreeMap<String, String>, present: &[String], her: &str) -> Assignment {
    let order: BTreeSet<&str> = rooms.iter().map(String::as_str).collect();
    let mut out = assigned.clone();
    if let Some(r) = out.get(her) {
        if order.contains(r.as_str()) {
            return Assignment { room: Some(r.clone()), assigned: out, reclaimed: None };
        }
        out.remove(her); // a room the dorm no longer has
    }
    let held: BTreeSet<&str> = out.values().map(String::as_str).collect();
    if let Some(free) = order.iter().find(|r| !held.contains(**r)) {
        out.insert(her.to_owned(), (*free).to_owned());
        return Assignment { room: Some((*free).to_owned()), assigned: out, reclaimed: None };
    }
    let here: BTreeSet<&str> = present.iter().map(String::as_str).collect();
    let away = order.iter().find_map(|r| out.iter().find(|(id, room)| room.as_str() == *r && !here.contains(id.as_str())).map(|(id, _)| id.clone()));
    if let Some(id) = away {
        let room = out.remove(&id).unwrap_or_default();
        out.insert(her.to_owned(), room.clone());
        return Assignment { room: Some(room), assigned: out, reclaimed: Some(id) };
    }
    Assignment { room: None, assigned: out, reclaimed: None }
}

/// No room (rule 4): which of the beds outside the rooms is hers, counted from 0 — how many heroines of this cast who
/// have no room either have a stable id before hers. Not the roster's order: another roster would move her (#49).
/// The caller gives the bed with that index, or the lounge when there are fewer beds.
pub fn overflow_rank(assigned: &BTreeMap<String, String>, present: &[String], her: &str) -> usize {
    present.iter().filter(|id| id.as_str() != her && !assigned.contains_key(id.as_str()) && id.as_str() < her).count()
}

/// Rooms more than one heroine holds (guard 2).
pub fn shared(assigned: &BTreeMap<String, String>) -> Vec<String> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for r in assigned.values() {
        *count.entry(r.as_str()).or_default() += 1;
    }
    count.into_iter().filter(|(_, n)| *n > 1).map(|(r, _)| r.to_owned()).collect()
}

fn dorm_room(r: &Value) -> Value {
    let rooms = strings(r.get("rooms"));
    let present = strings(r.get("present"));
    let her = r.get("her").and_then(Value::as_str).unwrap_or_default();
    let assigned: BTreeMap<String, String> = r
        .get("assigned")
        .and_then(Value::as_object)
        .map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned()))).collect())
        .unwrap_or_default();
    let a = if her.is_empty() { Assignment { room: None, assigned: assigned.clone(), reclaimed: None } } else { assign(&rooms, &assigned, &present, her) };
    let map: Map<String, Value> = a.assigned.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    let overflow = if a.room.is_none() && !her.is_empty() { Some(overflow_rank(&a.assigned, &present, her)) } else { None };
    json!({"room": a.room, "assigned": map, "reclaimed": a.reclaimed, "shared": shared(&a.assigned), "overflow": overflow})
}

pub fn eval(kind: &str, r: &Value) -> Option<Result<Value, String>> {
    match kind {
        "dorm_room" => Some(Ok(dorm_room(r))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rooms(n: usize) -> Vec<String> {
        (0..n).map(|k| format!("g{}-{:02}", 2 + k / 7, k % 7)).collect()
    }
    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|k| format!("okid-{:02}", k)).collect()
    }
    /// Each heroine of the roster asks for her room in roster order (her first night), the save carried over.
    fn night(roster: &[String], rooms: &[String], save: &mut BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut got = BTreeMap::new();
        for her in roster {
            let a = assign(rooms, save, roster, her);
            *save = a.assigned;
            if let Some(r) = a.room {
                got.insert(her.clone(), r);
            }
        }
        got
    }
    /// The old rule: the slot's bed, beds[(slot-1) % beds] (slot = roster index + 1).
    fn old_rule(roster: &[String], rooms: &[String], _: &mut BTreeMap<String, String>) -> BTreeMap<String, String> {
        roster.iter().enumerate().map(|(i, id)| (id.clone(), rooms[i % rooms.len()].clone())).collect()
    }
    /// Reverse test 3: the heroines whose room changed when the roster is reordered (a save carried over).
    fn moved_on_reorder(rule: fn(&[String], &[String], &mut BTreeMap<String, String>) -> BTreeMap<String, String>) -> Vec<String> {
        let (r, cast) = (rooms(14), ids(10));
        let mut save = BTreeMap::new();
        let before = rule(&cast, &r, &mut save);
        let mut reordered = cast.clone();
        reordered.reverse();
        reordered.swap(0, 3);
        let after = rule(&reordered, &r, &mut save);
        cast.iter().filter(|id| before.get(*id) != after.get(*id)).cloned().collect()
    }

    #[test]
    fn roster_reorder_keeps_her_room() {
        let moved = moved_on_reorder(night);
        assert!(moved.is_empty(), "rooms changed on a reordered roster: {moved:?}");
    }
    #[test]
    fn roster_reorder_moves_her_bed_under_the_old_rule() {
        // the guard above must fail on the old code: 10 of 10 heroines moved (the bed was the roster's index)
        let moved = moved_on_reorder(old_rule);
        assert_eq!(moved.len(), 10, "the reorder guard does not see the old rule: {moved:?}");
    }
    #[test]
    fn no_two_heroines_share_a_room() {
        let (r, cast) = (rooms(14), ids(10));
        let mut save = BTreeMap::new();
        let got = night(&cast, &r, &mut save);
        assert_eq!(got.len(), 10);
        assert!(shared(&save).is_empty());
        let distinct: BTreeSet<&String> = got.values().collect();
        assert_eq!(distinct.len(), 10);
        // in room order: the first ten rooms
        assert_eq!(got[&cast[0]], r[0]);
    }
    #[test]
    fn two_in_one_room_are_reported() {
        // reverse test 2: a save that put two heroines in one room is seen
        let mut save = BTreeMap::new();
        save.insert("okid-00".to_owned(), "g2-00".to_owned());
        save.insert("okid-01".to_owned(), "g2-00".to_owned());
        assert_eq!(shared(&save), vec!["g2-00".to_owned()]);
        let out = dorm_room(&json!({"rooms": ["g2-00", "g2-01"], "assigned": save, "present": ["okid-00", "okid-01"], "her": "okid-00"}));
        assert_eq!(out["shared"], json!(["g2-00"]));
    }
    #[test]
    fn kept_for_good_and_across_a_round_trip() {
        let (r, cast) = (rooms(14), ids(10));
        let mut save = BTreeMap::new();
        let first = night(&cast, &r, &mut save);
        let text = serde_json::to_string(&save).unwrap();
        let mut back: BTreeMap<String, String> = serde_json::from_str(&text).unwrap();
        for _ in 0..3 {
            assert_eq!(night(&cast, &r, &mut back), first);
        }
    }
    #[test]
    fn rooms_run_out() {
        // 14 rooms: 10 heroines, then 6 others in another cast; the four left over take rooms of heroines away
        let r = rooms(14);
        let (a, b) = (ids(10), (10..16).map(|k| format!("okid-{k:02}")).collect::<Vec<_>>());
        let mut save = BTreeMap::new();
        let first = night(&a, &r, &mut save);
        let second = night(&b, &r, &mut save);
        assert_eq!(second.len(), 6);
        assert!(shared(&save).is_empty());
        let mut lost = 0;
        for id in &a {
            if save.get(id) != first.get(id) {
                lost += 1;
            }
        }
        assert_eq!(lost, 2, "4 free rooms for 6 newcomers: two rooms of absent heroines taken");
        // a heroine of this cast never loses hers: more heroines than rooms leaves the last without one
        let many: Vec<String> = (0..15).map(|k| format!("big-{k:02}")).collect();
        let mut save = BTreeMap::new();
        let got = night(&many, &r, &mut save);
        assert_eq!(got.len(), 14);
        assert!(!got.contains_key(&many[14]));
    }
    /// A cast of 20 for 14 rooms (the save carried over), then the same cast reversed: the six without a room and the
    /// bed outside the rooms each gets, by the given rule. Returns the heroines whose bed changed.
    fn overflow_moved_on_reorder(rank: fn(&BTreeMap<String, String>, &[String], &str) -> usize) -> (usize, Vec<String>) {
        let (r, cast) = (rooms(14), ids(20));
        let mut save = BTreeMap::new();
        night(&cast, &r, &mut save);
        let beds = |roster: &[String], save: &BTreeMap<String, String>| -> BTreeMap<String, usize> {
            roster.iter().filter(|id| !save.contains_key(id.as_str())).map(|id| (id.clone(), rank(save, roster, id))).collect()
        };
        let before = beds(&cast, &save);
        let mut reordered = cast.clone();
        reordered.reverse();
        night(&reordered, &r, &mut save);
        let after = beds(&reordered, &save);
        (before.len(), before.iter().filter(|(id, b)| after.get(*id) != Some(*b)).map(|(id, _)| id.clone()).collect())
    }
    /// The old rule: the place among the roomless in roster order.
    fn overflow_rank_by_roster(assigned: &BTreeMap<String, String>, present: &[String], her: &str) -> usize {
        present.iter().take_while(|id| id.as_str() != her).filter(|id| !assigned.contains_key(id.as_str())).count()
    }
    #[test]
    fn roomless_beds_keep_on_a_reordered_roster() {
        let (n, moved) = overflow_moved_on_reorder(overflow_rank);
        assert_eq!(n, 6, "20 heroines for 14 rooms: six without one");
        assert!(moved.is_empty(), "beds outside the rooms changed on a reordered roster: {moved:?}");
        let ranks: BTreeSet<usize> = (14..20).map(|k| overflow_rank(&BTreeMap::new(), &[], &format!("okid-{k:02}"))).collect();
        assert_eq!(ranks.len(), 1); // no one else roomless: each is first
    }
    #[test]
    fn roomless_beds_move_under_the_roster_order() {
        // the guard above must fail on 163003da1's rule: 6 of 6 moved (the order reversed)
        let (n, moved) = overflow_moved_on_reorder(overflow_rank_by_roster);
        assert_eq!((n, moved.len()), (6, 6), "the reorder guard does not see the roster-order rule: {moved:?}");
    }
    #[test]
    fn a_room_gone_from_the_dorm_is_given_again() {
        let mut save = BTreeMap::new();
        save.insert("okid-00".to_owned(), "gone".to_owned());
        let a = assign(&rooms(3), &save, &ids(1), "okid-00");
        assert_eq!(a.room.as_deref(), Some("g2-00"));
    }
}
