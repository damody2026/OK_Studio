//! The post office (coordinator 2026-12-01, state plan's second cut): he posts her something from his bag and it reaches
//! her the next day. Kept in ext.mail = [{id, to, to_name, item, item_name, sent_day, arrive_day}]. A postcard needs a
//! stamp; anything else he can give her needs a parcel box and a stamp. Only a girl he knows (friend or closer) — he does
//! not know where a stranger lives.
//!
//! When it arrives is the day change: Unreal asks `mail_arrive` once with the new day, the answer takes what arrived out
//! of ext.mail in the same ext it hands back, and Unreal hands each one to her with the gift rules (shop.rs gift_offer /
//! gift_settle), so the favor is the gift's, not a second calculation. Saved with the rest of ext, so a load neither loses
//! a letter nor brings it twice.
use crate::catalog::Catalog;
use serde_json::{json, Value};

pub const STAMP: &str = "post_stamp";
pub const BOX: &str = "post_box";
pub const POSTCARD: &str = "post_postcard";

fn s<'a>(r: &'a Value, k: &str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn day(r: &Value) -> i64 {
    r.get("day").and_then(Value::as_i64).unwrap_or(0)
}

fn ext(r: &Value) -> Value {
    r.get("ext").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn mail(ext: &Value) -> Vec<Value> {
    ext.get("mail").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn bag(r: &Value) -> Vec<String> {
    r.get("bag").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
}

fn count(bag: &[String], id: &str) -> usize {
    bag.iter().filter(|i| *i == id).count()
}

/// What posting `item` takes out of his bag besides the item: a stamp, and a box unless it is a postcard.
fn needs(item: &str) -> Vec<&'static str> {
    if item == POSTCARD { vec![STAMP] } else { vec![STAMP, BOX] }
}

fn refused(reason: &str) -> Value {
    json!({"ok": false, "reason": reason, "fact": crate::tr::lookup(&format!("mail.refused_{reason}"), "")})
}

/// He posts `item` to her. Request: girl, girl_name, item, day, bag, ext, relation (hers). Answer: ok, ext, remove (bag
/// ids to take out), arrive_day, fact; or ok false, reason, fact.
fn send(c: &Catalog, r: &Value) -> Result<Value, String> {
    let girl = r.get("girl").and_then(Value::as_str).filter(|g| !g.is_empty()).ok_or("missing_field: girl")?;
    let id = s(r, "item");
    let item = c.find(id).ok_or("unknown item")?;
    let bag = bag(r);
    if !item.giftable || id == STAMP || id == BOX {
        return Ok(refused("not_postable"));
    }
    if r.get("relation").and_then(|v| v.get("stage")).and_then(Value::as_str).unwrap_or("stranger") == "stranger" {
        return Ok(refused("no_address"));
    }
    if count(&bag, id) == 0 {
        return Ok(refused("not_in_bag"));
    }
    let need = needs(id);
    if need.iter().any(|n| count(&bag, n) == 0) {
        return Ok(refused(if need.contains(&BOX) && count(&bag, BOX) == 0 && count(&bag, STAMP) > 0 { "no_box" } else { "no_stamp" }));
    }
    let today = day(r);
    let arrive = today + 1;
    let mut e = ext(r);
    let mut list = mail(&e);
    let serial = list.iter().filter_map(|m| m.get("id").and_then(Value::as_i64)).max().unwrap_or(0).max(e.get("mail_serial").and_then(Value::as_i64).unwrap_or(0)) + 1;
    list.push(json!({"id": serial, "to": girl, "to_name": s(r, "girl_name"), "item": id, "item_name": item.name, "sent_day": today, "arrive_day": arrive}));
    e["mail"] = Value::Array(list);
    e["mail_serial"] = json!(serial);
    let mut remove = vec![id.to_string()];
    remove.extend(need.iter().map(|n| n.to_string()));
    Ok(json!({"ok": true, "ext": e, "remove": remove, "arrive_day": arrive,
        "fact": crate::tr::m("mail.sent_fact", &[("name", crate::tr::a(s(r, "girl_name"))), ("item_name", crate::tr::a(&item.name))])}))
}

/// The new day: what reaches its girl today. Request: day, ext, present (ids of the girls in this game; mail to one who
/// is not stays where it is). Answer: arrived [{to, to_name, item, item_name, sent_day}], ext (without them, and with
/// them in ext.mail_delivered, the day's deliveries his panel shows until the next day change).
fn arrive(r: &Value) -> Value {
    let today = day(r);
    let present: Vec<&str> = r.get("present").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let mut e = ext(r);
    let (arrived, waiting): (Vec<Value>, Vec<Value>) = mail(&e)
        .into_iter()
        .partition(|m| m.get("arrive_day").and_then(Value::as_i64).unwrap_or(i64::MAX) <= today && present.contains(&s(m, "to")));
    e["mail"] = Value::Array(waiting);
    let delivered: Vec<Value> = arrived.iter().map(|m| {
        let mut d = m.clone();
        d["delivered_day"] = json!(today);
        d
    }).collect();
    e["mail_delivered"] = Value::Array(delivered);
    json!({"arrived": arrived, "ext": e})
}

/// What he has posted and not yet arrived, and what was delivered today, for the post office and his panel. Request:
/// ext, day. Answer: pending (oldest first) and delivered, each {to_name, item_name, sent_day, arrive_day}.
fn pending(r: &Value) -> Value {
    let e = ext(r);
    let mut list = mail(&e);
    list.sort_by_key(|m| m.get("id").and_then(Value::as_i64).unwrap_or(0));
    let today = day(r);
    let delivered: Vec<Value> = e.get("mail_delivered").and_then(Value::as_array).cloned().unwrap_or_default()
        .into_iter().filter(|d| d.get("delivered_day").and_then(Value::as_i64) == Some(today)).collect();
    json!({"pending": list, "delivered": delivered})
}

/// What he can post now: the giftable things in his bag, and whether he has the stamp (and box) each needs.
/// Request: bag. Answer: items [{item, name, ok, why}].
fn postable(c: &Catalog, r: &Value) -> Value {
    let bag = bag(r);
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for id in &bag {
        if seen.contains(id) || id == STAMP || id == BOX {
            continue;
        }
        seen.push(id.clone());
        let Some(item) = c.find(id) else { continue };
        if !item.giftable {
            continue;
        }
        let missing = needs(id).into_iter().find(|n| count(&bag, n) == 0);
        let why = match missing {
            Some(STAMP) => crate::tr::t("mail.refused_no_stamp"),
            Some(_) => crate::tr::t("mail.refused_no_box"),
            None => "",
        };
        out.push(json!({"item": id, "name": item.name, "ok": missing.is_none(), "why": why}));
    }
    json!({"items": out})
}

pub fn eval(c: &Catalog, kind: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(match kind {
        "mail_send" => send(c, r),
        "mail_arrive" => Ok(arrive(r)),
        "mail_pending" => Ok(pending(r)),
        "mail_postable" => Ok(postable(c, r)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        crate::catalog::Catalog::parse(&json!({"items": [
            {"id": "post_stamp", "place": "post", "name": "郵票", "category": "goods", "price": {"": 2}, "giftable": false},
            {"id": "post_box", "place": "post", "name": "紙箱", "category": "goods", "price": {"": 5}, "giftable": false},
            {"id": "post_postcard", "place": "post", "name": "明信片", "category": "gift", "price": {"": 3}, "giftable": true},
            {"id": "flower", "place": "florist", "name": "花", "category": "gift", "price": {"": 30}, "giftable": true},
            {"id": "bread", "place": "conveni", "name": "麵包", "category": "light", "price": {"": 5}, "giftable": false}
        ]}))
    }

    fn friend() -> Value {
        json!({"stage": "friend"})
    }

    fn post(ext: Value, item: &str, bag: Value, day: i64) -> Value {
        send(&catalog(), &json!({"girl": "g1", "girl_name": "小美", "item": item, "day": day, "bag": bag, "ext": ext, "relation": friend()})).unwrap()
    }

    #[test]
    fn a_postcard_takes_a_stamp_and_a_parcel_a_box_too() {
        let v = post(json!({}), "post_postcard", json!(["post_postcard", "post_stamp"]), 5);
        assert_eq!(v["ok"], true);
        assert_eq!(v["remove"], json!(["post_postcard", "post_stamp"]));
        assert_eq!(v["arrive_day"], 6);
        let v = post(json!({}), "flower", json!(["flower", "post_stamp"]), 5);
        assert_eq!(v["reason"], "no_box");
        let v = post(json!({}), "flower", json!(["flower", "post_stamp", "post_box"]), 5);
        assert_eq!(v["remove"], json!(["flower", "post_stamp", "post_box"]));
        assert_eq!(post(json!({}), "post_postcard", json!(["post_postcard"]), 5)["reason"], "no_stamp");
        assert_eq!(post(json!({}), "bread", json!(["bread", "post_stamp", "post_box"]), 5)["reason"], "not_postable");
        assert_eq!(post(json!({}), "flower", json!(["post_stamp", "post_box"]), 5)["reason"], "not_in_bag");
    }

    #[test]
    fn not_to_a_stranger() {
        let v = send(&catalog(), &json!({"girl": "g1", "item": "post_postcard", "day": 1, "bag": ["post_postcard", "post_stamp"], "ext": {}, "relation": {"stage": "stranger"}})).unwrap();
        assert_eq!(v["reason"], "no_address");
    }

    #[test]
    fn it_arrives_the_next_day_once() {
        let sent = post(json!({"wardrobe": {"g1": {}}}), "post_postcard", json!(["post_postcard", "post_stamp"]), 5);
        let ext = sent["ext"].clone();
        assert_eq!(ext["wardrobe"], json!({"g1": {}}), "the rest of ext is kept");
        // The same day: nothing yet.
        let same = arrive(&json!({"day": 5, "ext": ext, "present": ["g1"]}));
        assert_eq!(same["arrived"], json!([]));
        assert_eq!(same["ext"]["mail"].as_array().unwrap().len(), 1);
        // The next day: it arrives, and it is gone from the ext handed back.
        let next = arrive(&json!({"day": 6, "ext": ext, "present": ["g1"]}));
        assert_eq!(next["arrived"].as_array().unwrap().len(), 1);
        assert_eq!(next["arrived"][0]["item"], "post_postcard");
        assert_eq!(next["ext"]["mail"], json!([]));
        // His panel says it was delivered, that day only.
        assert_eq!(pending(&json!({"ext": next["ext"], "day": 6}))["delivered"].as_array().unwrap().len(), 1);
        assert_eq!(pending(&json!({"ext": next["ext"], "day": 7}))["delivered"], json!([]));
        // Asked again with that ext (another day change, or a load of the save made after it): not a second time.
        let again = arrive(&json!({"day": 7, "ext": next["ext"], "present": ["g1"]}));
        assert_eq!(again["arrived"], json!([]));
    }

    #[test]
    fn a_load_from_before_the_day_change_brings_it_once_more_only_because_it_had_not_arrived_then() {
        // A save made the day it was posted still holds it as waiting: loading that save and changing the day delivers it
        // (it had not reached her in that save); the save made after the change holds nothing.
        let sent = post(json!({}), "post_postcard", json!(["post_postcard", "post_stamp"]), 5);
        let saved_before = sent["ext"].clone();
        let changed = arrive(&json!({"day": 6, "ext": saved_before, "present": ["g1"]}));
        let saved_after = changed["ext"].clone();
        assert_eq!(arrive(&json!({"day": 6, "ext": saved_after, "present": ["g1"]}))["arrived"], json!([]));
        assert_eq!(arrive(&json!({"day": 6, "ext": saved_before, "present": ["g1"]}))["arrived"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn mail_to_a_girl_not_in_this_game_waits() {
        let sent = post(json!({}), "post_postcard", json!(["post_postcard", "post_stamp"]), 5);
        let v = arrive(&json!({"day": 9, "ext": sent["ext"], "present": ["other"]}));
        assert_eq!(v["arrived"], json!([]));
        assert_eq!(v["ext"]["mail"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn pending_lists_what_is_on_its_way_and_postable_says_what_is_missing() {
        let a = post(json!({}), "post_postcard", json!(["post_postcard", "post_stamp"]), 5);
        let b = send(&catalog(), &json!({"girl": "g2", "girl_name": "小花", "item": "flower", "day": 5, "bag": ["flower", "post_stamp", "post_box"], "ext": a["ext"], "relation": friend()})).unwrap();
        let p = pending(&json!({"ext": b["ext"]}));
        let names: Vec<_> = p["pending"].as_array().unwrap().iter().map(|m| m["to_name"].as_str().unwrap().to_string()).collect();
        assert_eq!(names, ["小美", "小花"]);
        let ids: Vec<_> = p["pending"].as_array().unwrap().iter().map(|m| m["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, [1, 2], "each its own id");
        let v = postable(&catalog(), &json!({"bag": ["flower", "post_postcard", "post_stamp", "bread"]}));
        let items = v["items"].as_array().unwrap();
        assert_eq!(items.len(), 2, "only what can be given");
        assert_eq!(items.iter().find(|i| i["item"] == "flower").unwrap()["ok"], false);
        assert_eq!(items.iter().find(|i| i["item"] == "post_postcard").unwrap()["ok"], true);
    }
}
