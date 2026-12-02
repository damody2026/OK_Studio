//! What he carries and what he can do with it (user 2026-11-29: what he buys has to be usable; no needs system — only
//! what using it does, never what not using it costs): eat or drink the food he took away, feed the cat café's cats,
//! ride the bike he bought or rented for the day. Unreal lists `bag_uses` under the wallet line and does `bag_use`
//! when a button is pressed: items out of his bag (remove), his record in ext.player, riding on or off.
//! What cannot be shown is said: there is no bike model and no cat to see eat.
use crate::catalog::Catalog;
use serde_json::{json, Value};

fn s<'a>(r: &'a Value, k: &str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or_default()
}

const FOOD: [&str; 4] = ["meal", "light", "dessert", "fruit"];
const DRINK: [&str; 3] = ["drink", "coffee", "alcohol"];
const BIKE: &str = "bike_buy";
const BIKE_PASS: &str = "bike_day_pass";
const CAT_TREAT: &str = "cat_treat";
const CAT_CAFE: &str = "cat_cafe";

fn bag(r: &Value) -> Vec<String> {
    r.get("bag").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
}

fn player(r: &Value) -> Value {
    r.get("ext").and_then(|e| e.get("player")).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn with_player(r: &Value, p: Value) -> Value {
    let mut ext = r.get("ext").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    ext["player"] = p;
    ext
}

fn day(r: &Value) -> i64 {
    r.get("day").and_then(Value::as_i64).unwrap_or(0)
}

/// He may ride today: his own bike, or a rented one (a day pass used today).
fn can_ride(r: &Value, bag: &[String]) -> bool {
    bag.iter().any(|i| i == BIKE) || player(r).get("bike_rent_day").and_then(Value::as_i64) == Some(day(r))
}

fn riding(r: &Value) -> bool {
    r.get("riding").and_then(Value::as_bool).unwrap_or(false)
}

fn indoors(r: &Value) -> bool {
    r.get("indoors").and_then(Value::as_bool).unwrap_or(false)
}

fn action(id: &str, label: &str, enabled: bool, why: &str) -> Value {
    json!({"id": id, "label": label, "enabled": enabled, "why": if enabled { "" } else { why }})
}

/// The bike's buttons: get on (outdoors) or off.
fn ride_actions(r: &Value) -> Vec<Value> {
    if riding(r) {
        vec![action("unride", crate::tr::t("bag.unride_button"), true, "")]
    } else {
        vec![action("ride", crate::tr::t("bag.ride_button"), !indoors(r), crate::tr::t("bag.not_indoors"))]
    }
}

/// What an item with no button here is for, or why it only sits in the bag (coordinator 2026-11-29: say it rather than
/// show a button that does nothing). A text key: a use somewhere else (the umbrella in the rain, a book to read), only a
/// gift, or what is missing in the game for it.
fn idle_note(item: &crate::catalog::Item, r: &Value, bag: &[String]) -> &'static str {
    let id = item.id.as_str();
    let tag = |t: &str| item.tags.iter().any(|x| x == t);
    match id {
        "cv_umbrella" => "bag.note_umbrella",
        "bk_sketchbook" => "bag.note_sketchbook",
        "dept_sketchbook" => "bag.note_sketchbook_dept",
        "bk_notebook" | "bk_pen" | "dept_notebook" | "dept_pen" | "dept_stationery" => "bag.note_stationery",
        "cv_condom" => "bag.note_condom",
        "cv_medicine" => "bag.note_medicine",
        "bike_lock" => "bag.note_lock",
        BIKE_PASS if can_ride(r, bag) => "bag.note_pass_owned",
        "opt_glasses" | "opt_contacts" | "opt_cleaner" => "bag.note_glasses",
        "dept_iphone4" | "dept_htc" => "bag.note_phone",
        "pet_treat" | "pet_toy" => "bag.note_pet",
        "shrine_ema" => "bag.note_ema",
        _ if tag("book") => if item.giftable { "bag.note_book_gift" } else { "bag.note_book" },
        _ if id.starts_with("sm_") => "bag.note_daily",
        _ if id.starts_with("post_") && !item.giftable => "bag.note_post",
        _ if id.starts_with("dist_") => "bag.note_certificate",
        _ if tag("wear") && !item.giftable => "bag.note_his_clothes",
        _ if item.giftable => "bag.gift_note",
        _ => "bag.note_none",
    }
}

/// The list. Request: bag [item ids], place, day, ext, riding, indoors. Answer: rows [{item, label, actions [{id, label,
/// enabled, why}]}], in the order he got them, one row per kind of item.
fn uses(c: &Catalog, r: &Value) -> Value {
    let bag = bag(r);
    let mut order: Vec<(String, usize)> = vec![];
    for i in &bag {
        match order.iter_mut().find(|o| &o.0 == i) {
            Some(o) => o.1 += 1,
            None => order.push((i.clone(), 1)),
        }
    }
    let mut rows = vec![];
    for (id, n) in order {
        let Some(item) = c.find(&id) else { continue };
        let mut acts = vec![];
        if item.consumable && FOOD.contains(&item.category.as_str()) {
            acts.push(action("eat", crate::tr::t("bag.eat_button"), true, ""));
        } else if item.consumable && DRINK.contains(&item.category.as_str()) {
            acts.push(action("drink", crate::tr::t("bag.drink_button"), true, ""));
        }
        if id == CAT_TREAT {
            acts.push(action("feed", crate::tr::t("bag.feed_button"), s(r, "place") == CAT_CAFE, crate::tr::t("bag.feed_where")));
        }
        if id == BIKE {
            acts.extend(ride_actions(r));
        }
        if id == BIKE_PASS && !can_ride(r, &bag) {
            acts.push(action("rent", crate::tr::t("bag.rent_button"), !indoors(r), crate::tr::t("bag.not_indoors")));
        }
        let mut label = crate::tr::m("bag.row", &[("name", crate::tr::a(&item.name)), ("count", crate::tr::a(&n))]);
        if acts.is_empty() {
            label += crate::tr::t(idle_note(item, r, &bag));
        }
        rows.push(json!({"item": id, "label": label, "actions": acts}));
    }
    // A bike rented for today with no bike of his own: its own row (the pass is used up).
    if !bag.iter().any(|i| i == BIKE) && can_ride(r, &bag) {
        rows.push(json!({"item": BIKE_PASS, "label": crate::tr::t("bag.rented_row"), "actions": ride_actions(r)}));
    }
    json!({"rows": rows})
}

fn refused(notice: &str, r: &Value) -> Value {
    json!({"ok": false, "notice": notice, "ext": r.get("ext").cloned().unwrap_or_else(|| json!({})), "remove": []})
}

/// One press. Request: item, action and as for bag_uses. Answer: ok, notice, remove [item ids], ext, riding (when it
/// changes).
fn use_one(c: &Catalog, r: &Value) -> Result<Value, String> {
    let bag = bag(r);
    let item_id = s(r, "item");
    let act = s(r, "action");
    let has = |id: &str| bag.iter().any(|i| i == id);
    let name = c.find(item_id).map(|i| i.name.clone()).unwrap_or_else(|| item_id.to_string());
    let mut out = json!({"ok": true, "remove": [], "ext": r.get("ext").cloned().unwrap_or_else(|| json!({}))});
    let notice = match act {
        "eat" | "drink" => {
            let item = c.find(item_id).ok_or_else(|| format!("no such item: {item_id}"))?;
            if !has(item_id) {
                return Ok(refused(crate::tr::t("bag.not_in_bag"), r));
            }
            if !item.consumable {
                return Err(format!("{item_id} is not food"));
            }
            out["remove"] = json!([item_id]);
            crate::tr::m(if act == "eat" { "bag.ate" } else { "bag.drank" }, &[("name", crate::tr::a(&name))])
        }
        "feed" => {
            if !has(CAT_TREAT) {
                return Ok(refused(crate::tr::t("bag.not_in_bag"), r));
            }
            if s(r, "place") != CAT_CAFE {
                return Ok(refused(crate::tr::t("bag.feed_where"), r));
            }
            let mut p = player(r);
            let n = p.get("cats_fed").and_then(Value::as_i64).unwrap_or(0) + 1;
            p["cats_fed"] = json!(n);
            out["ext"] = with_player(r, p);
            out["remove"] = json!([CAT_TREAT]);
            crate::tr::m("bag.fed", &[("count", crate::tr::a(&n))])
        }
        "ride" => {
            if !can_ride(r, &bag) {
                return Ok(refused(crate::tr::t("bag.no_bike"), r));
            }
            if indoors(r) {
                return Ok(refused(crate::tr::t("bag.not_indoors"), r));
            }
            out["riding"] = json!(true);
            crate::tr::t("bag.rode").to_string()
        }
        "unride" => {
            out["riding"] = json!(false);
            crate::tr::t("bag.got_off").to_string()
        }
        "rent" => {
            if !has(BIKE_PASS) {
                return Ok(refused(crate::tr::t("bag.not_in_bag"), r));
            }
            if indoors(r) {
                return Ok(refused(crate::tr::t("bag.not_indoors"), r));
            }
            let mut p = player(r);
            p["bike_rent_day"] = json!(day(r));
            out["ext"] = with_player(r, p);
            out["remove"] = json!([BIKE_PASS]);
            out["riding"] = json!(true);
            crate::tr::t("bag.rented").to_string()
        }
        _ => return Err(format!("no such use: {act}")),
    };
    out["notice"] = json!(notice);
    Ok(out)
}

pub fn eval(c: &Catalog, kind: &str, r: &Value) -> Option<Result<Value, String>> {
    match kind {
        "bag_uses" => Some(Ok(uses(c, r))),
        "bag_use" => Some(use_one(c, r)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat() -> Catalog {
        Catalog::parse(&json!({"items": [
            {"id": "fr_strawberry", "place": "fruitshop", "name": "草莓", "category": "fruit", "price": {"": 30}, "consumable": true, "giftable": true},
            {"id": "fr_juice", "place": "fruitshop", "name": "果汁", "category": "drink", "price": {"": 5}, "consumable": true},
            {"id": "cat_treat", "place": "cat_cafe", "name": "貓零食", "category": "goods", "price": {"": 5}},
            {"id": "bike_buy", "place": "bike_shop", "name": "單車", "category": "goods", "price": {"": 299}},
            {"id": "bike_day_pass", "place": "bike_shop", "name": "租借券", "category": "goods", "price": {"": 10}},
            {"id": "opt_sunglasses", "place": "optician", "name": "太陽眼鏡", "category": "gift", "price": {"": 159}, "giftable": true}
        ]}))
    }

    fn acts(v: &Value, item: &str) -> Vec<(String, bool)> {
        v["rows"].as_array().unwrap().iter().filter(|r| r["item"] == item).flat_map(|r| r["actions"].as_array().unwrap().iter().map(|a| (a["id"].as_str().unwrap().to_string(), a["enabled"].as_bool().unwrap()))).collect()
    }

    #[test]
    fn food_is_eaten_and_leaves_the_bag() {
        let c = cat();
        let r = json!({"bag": ["fr_strawberry", "fr_strawberry", "fr_juice"], "place": "park"});
        let l = uses(&c, &r);
        assert_eq!(acts(&l, "fr_strawberry"), vec![("eat".into(), true)]);
        assert_eq!(acts(&l, "fr_juice"), vec![("drink".into(), true)]);
        let mut q = r.clone();
        q["item"] = json!("fr_strawberry");
        q["action"] = json!("eat");
        let v = use_one(&c, &q).unwrap();
        assert_eq!((v["ok"].as_bool(), v["remove"].clone()), (Some(true), json!(["fr_strawberry"])));
        q["bag"] = json!([]);
        assert_eq!(use_one(&c, &q).unwrap()["ok"], false, "not in the bag");
    }

    #[test]
    fn cats_are_fed_at_the_cat_cafe_only() {
        let c = cat();
        let away = json!({"bag": ["cat_treat"], "place": "park", "item": "cat_treat", "action": "feed"});
        assert_eq!(acts(&uses(&c, &away), "cat_treat"), vec![("feed".into(), false)]);
        let v = use_one(&c, &away).unwrap();
        assert_eq!((v["ok"].as_bool(), v["remove"].as_array().unwrap().len()), (Some(false), 0));
        let mut there = away.clone();
        there["place"] = json!("cat_cafe");
        let v = use_one(&c, &there).unwrap();
        assert_eq!((v["remove"].clone(), v["ext"]["player"]["cats_fed"].as_i64()), (json!(["cat_treat"]), Some(1)));
        there["ext"] = v["ext"].clone();
        assert_eq!(use_one(&c, &there).unwrap()["ext"]["player"]["cats_fed"], 2);
    }

    #[test]
    fn the_bike_is_ridden_outdoors_and_a_pass_lasts_the_day() {
        let c = cat();
        let out = json!({"bag": ["bike_buy"], "indoors": false, "item": "bike_buy", "action": "ride"});
        assert_eq!(acts(&uses(&c, &out), "bike_buy"), vec![("ride".into(), true)]);
        assert_eq!(use_one(&c, &out).unwrap()["riding"], true);
        let mut inside = out.clone();
        inside["indoors"] = json!(true);
        assert_eq!(acts(&uses(&c, &inside), "bike_buy"), vec![("ride".into(), false)]);
        assert_eq!(use_one(&c, &inside).unwrap()["ok"], false);
        let mut on = out.clone();
        on["riding"] = json!(true);
        assert_eq!(acts(&uses(&c, &on), "bike_buy"), vec![("unride".into(), true)]);
        let none = json!({"bag": [], "item": "bike_buy", "action": "ride"});
        assert_eq!(use_one(&c, &none).unwrap()["ok"], false, "no bike");
        let pass = json!({"bag": ["bike_day_pass"], "day": 5, "item": "bike_day_pass", "action": "rent"});
        let v = use_one(&c, &pass).unwrap();
        assert_eq!((v["remove"].clone(), v["riding"].as_bool(), v["ext"]["player"]["bike_rent_day"].as_i64()), (json!(["bike_day_pass"]), Some(true), Some(5)));
        let today = json!({"bag": [], "day": 5, "ext": v["ext"].clone()});
        assert_eq!(acts(&uses(&c, &today), "bike_day_pass"), vec![("ride".into(), true)], "the rented bike, today");
        let tomorrow = json!({"bag": [], "day": 6, "ext": v["ext"].clone()});
        assert!(uses(&c, &tomorrow)["rows"].as_array().unwrap().is_empty(), "gone tomorrow");
    }

    #[test]
    fn a_gift_says_so_and_has_no_button() {
        let c = cat();
        let l = uses(&c, &json!({"bag": ["opt_sunglasses"]}));
        let row = &l["rows"][0];
        assert!(row["actions"].as_array().unwrap().is_empty());
        assert!(row["label"].as_str().unwrap().len() > "太陽眼鏡".len());
    }

    /// Every real item that can sit in his bag with no button says what it is for, not the bare "only kept".
    #[test]
    fn every_real_item_in_the_bag_says_what_it_is_for() {
        let c = crate::Tuning::builtin().catalog;
        let spot = ["stay", "leisure", "spa", "bath", "game", "service", "clinic", "clothes"];
        let r = json!({"bag": []});
        assert!(c.find("cv_magazine").is_some() && c.find("post_stamp").is_some(), "the real catalogue");
        let bare: Vec<String> = c
            .items
            .iter()
            .filter(|i| !spot.contains(&i.category.as_str()))
            .filter(|i| uses(&c, &json!({"bag": [i.id]}))["rows"][0]["actions"].as_array().is_some_and(Vec::is_empty))
            .filter(|i| idle_note(i, &r, &[]) == "bag.note_none")
            .map(|i| format!("{} ({}, {})", i.id, i.place, i.category))
            .collect();
        assert!(bare.is_empty(), "no reason given: {bare:?}");
    }

    #[test]
    fn what_only_sits_in_the_bag_says_why() {
        let c = Catalog::parse(&json!({"items": [
            {"id": "cv_umbrella", "place": "conveni", "name": "傘", "category": "goods", "price": {"": 5}},
            {"id": "bk_comic", "place": "bookstore", "name": "漫畫", "category": "goods", "price": {"": 5}, "tags": ["book"]},
            {"id": "sm_tissue", "place": "supermarket", "name": "面紙", "category": "goods", "price": {"": 5}},
            {"id": "bike_day_pass", "place": "bike_shop", "name": "租借券", "category": "goods", "price": {"": 10}},
            {"id": "bike_buy", "place": "bike_shop", "name": "單車", "category": "goods", "price": {"": 299}}
        ]}));
        let r = json!({"bag": ["cv_umbrella", "bk_comic", "sm_tissue", "bike_day_pass", "bike_buy"]});
        let item = |id: &str| c.find(id).unwrap();
        let b = bag(&r);
        assert_eq!(idle_note(item("cv_umbrella"), &r, &b), "bag.note_umbrella");
        assert_eq!(idle_note(item("bk_comic"), &r, &b), "bag.note_book");
        assert_eq!(idle_note(item("sm_tissue"), &r, &b), "bag.note_daily");
        assert_eq!(idle_note(item("bike_day_pass"), &r, &b), "bag.note_pass_owned", "he has a bike already");
        let l = uses(&c, &r);
        for row in l["rows"].as_array().unwrap() {
            if row["item"] != "bike_buy" {
                assert!(row["actions"].as_array().unwrap().is_empty(), "no dead buttons: {row}");
            }
        }
    }
}
