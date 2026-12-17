//! What she said she would do later (R2-04): "I'll send you a few after work", "I'll tell you about it next time",
//! "you'll be the first to hear it". Not a meeting (promise.rs books those): a thing of hers to do, on the phone or face
//! to face. The judge reports it (`later`), these rules keep the list in the save's `ext.later`, say when it is due and
//! how it is done, and close it once it is done, told, or too late. Pure: the same ext answers the same each time, so a
//! save loaded twice does each thing once.
//!
//! An item: {id, her, what (photo|tell|show|sing|other), about, when (after_work|tomorrow|after_done|unspecified|HH:MM),
//! channel (phone|in_person), words, made, due (game minute, -1: when the thing exists), expires, state (open|busy|
//! expired), photo_failed}.
use serde_json::{json, Value};

const PER_GIRL: usize = 5;
const LIFE_MINUTES: i64 = 3 * 1440;
/// A photo of her shift's place is taken this many minutes before the shift ends (she is still there).
const SHOOT_BEFORE: i64 = 20;
const WHATS: [&str; 5] = ["photo", "tell", "show", "sing", "other"];

fn s<'a>(r: &'a Value, k: &str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn n(r: &Value, k: &str) -> i64 {
    r.get(k).and_then(Value::as_i64).or_else(|| r.get(k).and_then(Value::as_f64).map(|f| f as i64)).unwrap_or(0)
}

fn list(r: &Value) -> Vec<Value> {
    r.get("ext").and_then(|e| e.get("later")).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn with_list(r: &Value, items: Vec<Value>) -> Value {
    let mut ext = r.get("ext").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    ext["later"] = Value::Array(items);
    ext
}

/// When it is due (game minute; -1: when what she was to finish exists). Not said: the next day, from ten. After work
/// with no shift left today (tomorrow's is not planned yet): the next day's evening, not an hour from now (雷电 said
/// "tomorrow after work" at 19:06 and it came due at 20:06).
fn due_of(when: &str, now: i64, work_end: i64) -> i64 {
    let next_morning = (now / 1440 + 1) * 1440 + 600;
    match when {
        "after_work" if work_end > now => work_end,
        "after_work" => (now / 1440 + 1) * 1440 + 17 * 60,
        "after_done" => -1,
        "tomorrow" | "unspecified" | "" => next_morning,
        hm => match hm.split_once(':').and_then(|(h, m)| Some((h.trim().parse::<i64>().ok()?, m.trim().parse::<i64>().ok()?))) {
            Some((h, m)) if (0..24).contains(&h) && (0..60).contains(&m) => {
                let today = now / 1440 * 1440 + h * 60 + m;
                if today >= now { today } else { today + 1440 }
            }
            _ => next_morning,
        },
    }
}

/// She said she would do something later. Request: ext, girl, now, work_end (the end of her next shift, game minute, or
/// -1), item {id (one of hers already listed: the same thing said again), what, about, when, channel, words}.
/// Only what she said she will do (words) and of a kind it knows; an id of hers updates that one; five open at most.
/// Answer: ext, result (added|updated|full|rejected), id.
fn add(r: &Value) -> Value {
    let mut items = list(r);
    let girl = s(r, "girl");
    let item = r.get("item").cloned().unwrap_or(Value::Null);
    let what = s(&item, "what");
    let words = s(&item, "words").trim();
    if girl.is_empty() || words.is_empty() || !WHATS.contains(&what) {
        return json!({"ext": with_list(r, items), "result": "rejected", "id": 0});
    }
    let now = n(r, "now");
    let channel = if s(&item, "channel") == "phone" { "phone" } else { "in_person" };
    let due = due_of(s(&item, "when"), now, r.get("work_end").and_then(Value::as_i64).unwrap_or(-1));
    let same = n(&item, "id");
    if same > 0 {
        if let Some(k) = items.iter().position(|x| n(x, "id") == same && s(x, "her") == girl && s(x, "state") != "expired") {
            let it = &mut items[k];
            it["what"] = json!(what);
            if !s(&item, "about").is_empty() {
                it["about"] = json!(s(&item, "about"));
            }
            it["when"] = json!(s(&item, "when"));
            it["channel"] = json!(channel);
            it["words"] = json!(words);
            it["due"] = json!(due);
            return json!({"ext": with_list(r, items), "result": "updated", "id": same});
        }
    }
    if items.iter().filter(|x| s(x, "her") == girl).count() >= PER_GIRL {
        return json!({"ext": with_list(r, items), "result": "full", "id": 0});
    }
    let id = items.iter().map(|x| n(x, "id")).max().unwrap_or(0).max(n(r.get("ext").unwrap_or(&Value::Null), "later_next")) + 1;
    items.push(json!({
        "id": id, "her": girl, "what": what, "about": s(&item, "about"), "when": s(&item, "when"), "channel": channel,
        "words": words, "made": now, "due": due, "expires": now + LIFE_MINUTES, "state": "open", "photo_failed": false,
        // Where it is to be taken (a photo of her shop "after work": her shift's place), shot there before she leaves.
        "place": if what == "photo" { s(r, "place") } else { "" }
    }));
    let mut ext = with_list(r, items);
    ext["later_next"] = json!(id);
    json!({"ext": ext, "result": "added", "id": id})
}

/// Her newest drawing finished after she said she would show it (photos.rs drawing_made files it in "drawings").
fn drawn_since(r: &Value, girl: &str, made: i64) -> Option<i64> {
    r.get("ext").and_then(|e| e.get("photos")).and_then(Value::as_array).and_then(|ps| {
        ps.iter().filter(|p| s(p, "taker") == girl && s(p, "album") == "drawings" && n(p, "day") * 1440 + n(p, "minute") >= made).map(|p| n(p, "id")).last()
    })
}

/// What is due now, and how. Request: ext, now, girls {her id: {free (awake, not at work or class), near_him,
/// has_number}}. Phone ones only (face to face ones are in her facts until she does them): a photo she takes and sends
/// where she is (not beside him: there she shows it), else (her camera failed) a message about it; anything else a
/// message; a drawing she said she would show goes itself (send, photo_id). Each one handed out is busy until it is sent (later_done) or handed back (later_reset). Past its three
/// days an open one is expired: told once in her facts, then closed. Answer: ext, changed, actions [{id, girl, action
/// (shoot|photo|send|text), photo_id, what, about, words, place}].
fn due(r: &Value) -> Value {
    let mut items = list(r);
    let now = n(r, "now");
    let girls = r.get("girls").cloned().unwrap_or(json!({}));
    let mut actions = Vec::new();
    let mut changed = false;
    for it in items.iter_mut() {
        if s(it, "state") != "open" {
            continue;
        }
        let girl = s(it, "her").to_string();
        let g = girls.get(&girl).cloned().unwrap_or(Value::Null);
        let on = |k: &str| g.get(k).and_then(Value::as_bool).unwrap_or(false);
        let photo = matches!(s(it, "what"), "photo" | "show") && !it.get("photo_failed").and_then(Value::as_bool).unwrap_or(false);
        if now >= n(it, "expires") {
            // A photo never taken in time, on the phone: she writes that she did not get it taken (no picture, no
            // "sent"); anything else is told face to face once.
            if photo && s(it, "channel") == "phone" && on("has_number") && on("free") {
                it["state"] = json!("busy");
                actions.push(json!({"id": n(it, "id"), "girl": girl, "action": "text", "not_taken": true, "photo_id": 0,
                    "what": s(it, "what"), "about": s(it, "about"), "words": s(it, "words")}));
            } else {
                it["state"] = json!("expired");
            }
            changed = true;
            continue;
        }
        let shot = n(it, "shot_id");
        // A photo of the place she works, sent "after work": taken there in her shift's last minutes, kept until it is
        // due (雷电 promised "the shop" and was in the park when it was due, R2-04).
        if s(it, "what") == "photo" && shot <= 0 && !s(it, "place").is_empty() && n(it, "due") > now && now >= n(it, "due") - SHOOT_BEFORE
            && g.get("at").and_then(Value::as_str) == Some(s(it, "place"))
        {
            it["state"] = json!("busy");
            actions.push(json!({"id": n(it, "id"), "girl": girl, "action": "shoot", "photo_id": 0, "what": s(it, "what"),
                "about": s(it, "about"), "words": s(it, "words"), "place": s(it, "place")}));
            changed = true;
            continue;
        }
        let ready = match n(it, "due") {
            -1 => s(it, "what") == "show" && drawn_since(r, &girl, n(it, "made")).is_some(),
            d => now >= d,
        };
        if !ready || s(it, "channel") != "phone" || !on("has_number") || !on("free") {
            continue;
        }
        if photo && on("near_him") {
            continue; // beside him she shows it; her facts carry it
        }
        // Far from him the street around her is not loaded: the picture was empty ground and a white sky (R2-04). Until
        // it is taken away from his view, only where the city around her is loaded (in_range), else it waits.
        // Taken by its own camera where she is, with the city there loaded for it; when that failed (not loaded in time,
        // the picture not of anything) it waits for him to be where the city around her is loaded already.
        let drawing_ready = s(it, "what") == "show" && drawn_since(r, &girl, n(it, "made")).is_some();
        if photo && !drawing_ready && shot <= 0 && !on("in_range") && it.get("far_failed").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        it["state"] = json!("busy");
        // Her drawing to show, or the photo she took earlier: that one goes, not a new photo.
        let drawing = if s(it, "what") == "show" { drawn_since(r, &girl, n(it, "made")) } else if shot > 0 { Some(shot) } else { None };
        let action = match (photo, drawing) { (true, Some(_)) => "send", (true, None) => "photo", _ => "text" };
        actions.push(json!({"id": n(it, "id"), "girl": girl, "action": action, "photo_id": drawing.unwrap_or(0),
            "what": s(it, "what"), "about": s(it, "about"), "words": s(it, "words"), "place": s(it, "place")}));
    }
    changed |= !actions.is_empty();
    json!({"ext": with_list(r, items), "actions": actions, "changed": changed})
}

/// It went (sent), she did it face to face (kept), she was told it is too late (told), or her photo could not be
/// taken (photo_failed: open again, a message next time). Request: ext, id (or 0 with girl and what), outcome. Answer: ext, item (the closed
/// one, for her memory: memory is the text), memory.
fn done(r: &Value) -> Value {
    let mut items = list(r);
    let id = n(r, "id");
    let outcome = s(r, "outcome");
    // No id: her first open one of that kind (her song began: what she said she would sing).
    let found = if id > 0 {
        items.iter().position(|x| n(x, "id") == id)
    } else {
        items.iter().position(|x| s(x, "her") == s(r, "girl") && s(x, "what") == s(r, "what") && s(x, "state") != "expired")
    };
    let Some(k) = found else {
        return json!({"ext": with_list(r, items), "item": Value::Null, "memory": ""});
    };
    // Taken ahead and kept (shot: photo_id), or her camera could not take it where she is (capture_failed: it waits for
    // him to be near): open again, nothing for her memory yet.
    if outcome == "shot" || outcome == "capture_failed" {
        if outcome == "shot" {
            items[k]["shot_id"] = json!(n(r, "photo_id"));
        } else {
            items[k]["far_failed"] = json!(true);
        }
        items[k]["state"] = json!("open");
        let item = items[k].clone();
        return json!({"ext": with_list(r, items), "item": item, "memory": ""});
    }
    if outcome == "photo_failed" {
        items[k]["photo_failed"] = json!(true);
        items[k]["state"] = json!("open");
        let item = items[k].clone();
        return json!({"ext": with_list(r, items), "item": item, "memory": ""});
    }
    let it = items.remove(k);
    let about = crate::tr::a(s(&it, "about"));
    let memory = match outcome {
        "sent" if s(&it, "what") == "photo" || s(&it, "what") == "show" => crate::tr::m("later.memory_sent_photo", &[("about", about)]),
        "sent" => crate::tr::m("later.memory_sent_text", &[("about", about)]),
        "told" => crate::tr::m("later.memory_too_late", &[("about", about)]),
        _ => crate::tr::m("later.memory_kept", &[("about", about)]),
    };
    json!({"ext": with_list(r, items), "item": it, "memory": memory})
}

/// After a load (or a message that could not be written): busy ones go back to open, except those still queued to be
/// sent (keep: their ids). Request: ext, keep [ids]. Answer: ext.
fn reset(r: &Value) -> Value {
    let keep: Vec<i64> = r.get("keep").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
    let only = r.get("id").and_then(Value::as_i64);
    let mut items = list(r);
    for it in items.iter_mut() {
        if s(it, "state") == "busy" && !keep.contains(&n(it, "id")) && only.is_none_or(|o| o == n(it, "id")) {
            it["state"] = json!("open");
        }
    }
    json!({"ext": with_list(r, items)})
}

fn when_text(it: &Value) -> String {
    match s(it, "when") {
        "after_work" => crate::tr::t("later.when_after_work").to_string(),
        "tomorrow" => crate::tr::t("later.when_tomorrow").to_string(),
        "after_done" => crate::tr::t("later.when_after_done").to_string(),
        "unspecified" | "" => crate::tr::t("later.when_unspecified").to_string(),
        hm => hm.to_string(),
    }
}

/// Her facts (for her and the judge, every turn): what she said she would do and has not, with its number (the judge
/// answers that number for the same thing), and those past their time, once. Facts only: whether and when she brings
/// it up is hers. Request: ext, girl. Answer: text, expired [ids] (told now: the caller closes them as told).
fn facts(r: &Value) -> Value {
    let girl = s(r, "girl");
    let items = list(r);
    let mut open = Vec::new();
    let mut late = Vec::new();
    let mut expired = Vec::new();
    for it in items.iter().filter(|x| s(x, "her") == girl) {
        let channel = if s(it, "channel") == "phone" { crate::tr::t("later.by_phone") } else { crate::tr::t("later.in_person") };
        if s(it, "state") == "expired" {
            late.push(crate::tr::m("later.fact_too_late", &[("about", crate::tr::a(s(it, "about"))), ("words", crate::tr::a(s(it, "words")))]));
            expired.push(json!(n(it, "id")));
        } else {
            open.push(crate::tr::m("later.fact_item", &[("id", crate::tr::a(&n(it, "id").to_string())), ("about", crate::tr::a(s(it, "about"))),
                ("when", crate::tr::a(&when_text(it))), ("channel", crate::tr::a(channel))]));
        }
    }
    let mut parts = Vec::new();
    if !open.is_empty() {
        parts.push(crate::tr::m("later.fact_open", &[("items", crate::tr::a(&open.join(crate::tr::t("items.separator"))))]));
    }
    parts.extend(late);
    json!({"text": parts.join(crate::tr::t("items.fact_separator")), "expired": expired})
}

pub fn eval(kind: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(Ok(match kind {
        "later_add" => add(r),
        "later_due" => due(r),
        "later_done" => done(r),
        "later_reset" => reset(r),
        "later_facts" => facts(r),
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo_item(id: i64) -> Value {
        json!({"id": id, "what": "photo", "about": "今天拍的照片", "when": "after_work", "channel": "phone", "words": "下班之后挑几张传给你"})
    }
    fn free(near: bool) -> Value {
        json!({"raiden": {"free": true, "near_him": near, "in_range": true, "has_number": true}})
    }

    // Promised, due, done once: after_work is the end of her shift; before it nothing; at it one photo; once sent the
    // same ext asks nothing more.
    #[test]
    fn promised_due_done_once() {
        let a = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "work_end": 900, "item": photo_item(0)}));
        assert_eq!(a["result"], "added");
        // No shift left today: the next day's evening (17:00), not an hour from now.
        let none = add(&json!({"ext": {}, "girl": "raiden", "now": 1140, "work_end": -1, "item": photo_item(0)}));
        assert_eq!(list(&json!({"ext": none["ext"]}))[0]["due"], 1440 + 17 * 60);
        let id = a["id"].as_i64().unwrap();
        assert!(due(&json!({"ext": a["ext"], "now": 899, "girls": free(false)}))["actions"].as_array().unwrap().is_empty(), "not before her shift ends");
        let d = due(&json!({"ext": a["ext"], "now": 905, "girls": free(false)}));
        let acts = d["actions"].as_array().unwrap();
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0]["action"], "photo");
        // Busy now: asked again (the next tick) nothing more is handed out.
        assert!(due(&json!({"ext": d["ext"], "now": 915, "girls": free(false)}))["actions"].as_array().unwrap().is_empty());
        let sent = done(&json!({"ext": d["ext"], "id": id, "outcome": "sent"}));
        assert!(list(&json!({"ext": sent["ext"]})).is_empty(), "closed once sent");
        // By kind: her song began, what she said she would sing is kept.
        let sing = add(&json!({"ext": {}, "girl": "luo", "now": 600, "item": {"what": "sing", "about": "那首歌", "channel": "in_person", "words": "第一个唱给你听"}}));
        let kept = done(&json!({"ext": sing["ext"], "id": 0, "girl": "luo", "what": "sing", "outcome": "kept"}));
        assert!(kept["item"].is_object() && list(&json!({"ext": kept["ext"]})).is_empty());
        assert!(done(&json!({"ext": kept["ext"], "id": 0, "girl": "luo", "what": "sing", "outcome": "kept"}))["item"].is_null(), "nothing left to keep");
        assert!(!sent["memory"].as_str().unwrap().is_empty());
        // Beside him the photo waits (she shows it there); asleep or at work too; without his number it stays in her facts.
        assert!(due(&json!({"ext": a["ext"], "now": 905, "girls": free(true)}))["actions"].as_array().unwrap().is_empty());
        assert!(due(&json!({"ext": a["ext"], "now": 905, "girls": {"raiden": {"free": false, "has_number": true}}}))["actions"].as_array().unwrap().is_empty());
        assert!(due(&json!({"ext": a["ext"], "now": 905, "girls": {"raiden": {"free": true, "has_number": false}}}))["actions"].as_array().unwrap().is_empty());
    }

    // A save loaded twice: both loads hand out the same one thing (pure), never two; a busy one saved mid-way goes back
    // to open on load (reset), unless its message is still queued to go.
    #[test]
    fn loaded_twice_once_each() {
        let a = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "work_end": 900, "item": photo_item(0)}));
        let (x, y) = (due(&json!({"ext": a["ext"], "now": 905, "girls": free(false)})), due(&json!({"ext": a["ext"], "now": 905, "girls": free(false)})));
        assert_eq!(x, y);
        assert_eq!(x["actions"].as_array().unwrap().len(), 1);
        // Saved while busy (the photo being taken): the load puts it back, it is handed out once again, not lost.
        let loaded = reset(&json!({"ext": x["ext"], "keep": []}));
        assert_eq!(due(&json!({"ext": loaded["ext"], "now": 906, "girls": free(false)}))["actions"].as_array().unwrap().len(), 1);
        // Its message still queued (saved with the phone): stays busy, not handed out a second time.
        let kept = reset(&json!({"ext": x["ext"], "keep": [a["id"]]}));
        assert!(due(&json!({"ext": kept["ext"], "now": 906, "girls": free(false)}))["actions"].as_array().unwrap().is_empty());
    }

    // Small talk is not a promise: no words, or a kind it does not know, is not kept; the same thing said again (its id)
    // updates it; five open at most.
    #[test]
    fn small_talk_not_recorded_and_same_thing_updates() {
        let none = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "item": {"what": "photo", "about": "照片", "words": ""}}));
        assert_eq!(none["result"], "rejected");
        let odd = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "item": {"what": "maybe", "about": "x", "words": "有机会再说"}}));
        assert_eq!(odd["result"], "rejected");
        let a = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "work_end": 900, "item": photo_item(0)}));
        let id = a["id"].as_i64().unwrap();
        let again = add(&json!({"ext": a["ext"], "girl": "raiden", "now": 700, "work_end": 900, "item": {"id": id, "what": "photo", "about": "下班拍的那几张", "when": "after_work", "channel": "phone", "words": "我这就传"}}));
        assert_eq!(again["result"], "updated");
        assert_eq!(list(&json!({"ext": again["ext"]})).len(), 1);
        let mut ext = again["ext"].clone();
        for _ in 0..4 {
            ext = add(&json!({"ext": ext, "girl": "raiden", "now": 700, "item": {"what": "tell", "about": "书", "words": "下次讲给你听"}}))["ext"].clone();
        }
        assert_eq!(add(&json!({"ext": ext, "girl": "raiden", "now": 700, "item": {"what": "tell", "about": "书", "words": "下次讲给你听"}}))["result"], "full");
    }

    // Too late: past three days it is expired, in her facts once (its id handed back to be closed as told), and closed.
    #[test]
    fn expired_told_once() {
        let a = add(&json!({"ext": {}, "girl": "lan", "now": 600, "item": {"what": "tell", "about": "星座", "when": "tomorrow", "channel": "in_person", "words": "下次讲给你听"}}));
        let id = a["id"].as_i64().unwrap();
        let d = due(&json!({"ext": a["ext"], "now": 600 + LIFE_MINUTES, "girls": {}}));
        assert!(d["actions"].as_array().unwrap().is_empty(), "face to face: nothing sent");
        let f = facts(&json!({"ext": d["ext"], "girl": "lan"}));
        assert_eq!(f["expired"], json!([id]));
        assert!(!f["text"].as_str().unwrap().is_empty());
        let told = done(&json!({"ext": d["ext"], "id": id, "outcome": "told"}));
        let f2 = facts(&json!({"ext": told["ext"], "girl": "lan"}));
        assert_eq!(f2["expired"], json!([]));
        assert_eq!(f2["text"], "");
    }

    // A photo her camera could not take: open again, and next time a message about it, never "sent a photo" without one.
    #[test]
    fn failed_photo_becomes_a_message() {
        let a = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "work_end": 900, "item": photo_item(0)}));
        let id = a["id"].as_i64().unwrap();
        let d = due(&json!({"ext": a["ext"], "now": 905, "girls": free(false)}));
        let failed = done(&json!({"ext": d["ext"], "id": id, "outcome": "photo_failed"}));
        let again = due(&json!({"ext": failed["ext"], "now": 910, "girls": free(false)}));
        assert_eq!(again["actions"][0]["action"], "text");
    }

    // A drawing to show: due when the drawing exists (made after she said so), not before.
    #[test]
    fn after_done_waits_for_the_drawing() {
        let a = add(&json!({"ext": {}, "girl": "klara", "now": 2000, "item": {"what": "show", "about": "史瓦罗的画", "when": "after_done", "channel": "phone", "words": "画完就给你看"}}));
        let g = json!({"klara": {"free": true, "near_him": false, "in_range": false, "has_number": true}});
        assert!(due(&json!({"ext": a["ext"], "now": 2500, "girls": g}))["actions"].as_array().unwrap().is_empty());
        let mut ext = a["ext"].clone();
        ext["photos"] = json!([{"id": 1, "taker": "klara", "album": "drawings", "day": 1, "minute": 700}]);
        let d = due(&json!({"ext": ext, "now": 2500, "girls": g}));
        assert_eq!(d["actions"][0]["action"], "send");
        assert_eq!(d["actions"][0]["photo_id"], 1);
    }
    // Far from him (the city around her not loaded) a photo waits; never taken in time, the message says it was not
    // taken (not_taken), once.
    #[test]
    fn far_photo_waits_then_says_not_taken() {
        let a = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "work_end": 900, "item": photo_item(0)}));
        let far = json!({"raiden": {"free": true, "near_him": false, "in_range": false, "has_number": true}});
        // Far from him it is tried with its own camera; that failing, it waits for him to be near.
        let tried = due(&json!({"ext": a["ext"], "now": 905, "girls": far}));
        assert_eq!(tried["actions"][0]["action"], "photo");
        let failed = done(&json!({"ext": tried["ext"], "id": 1, "outcome": "capture_failed"}));
        assert!(due(&json!({"ext": failed["ext"], "now": 915, "girls": far}))["actions"].as_array().unwrap().is_empty());
        let late = due(&json!({"ext": failed["ext"], "now": 600 + LIFE_MINUTES, "girls": far}));
        assert_eq!(late["actions"][0]["action"], "text");
        assert_eq!(late["actions"][0]["not_taken"], true);
        assert!(due(&json!({"ext": late["ext"], "now": 610 + LIFE_MINUTES, "girls": far}))["actions"].as_array().unwrap().is_empty(), "once");
    }

    // A photo of her shift's place: taken there in the shift's last minutes, kept, and that one sent when it is due
    // (wherever she is then); a capture that failed far from him waits for him to be near.
    #[test]
    fn place_photo_taken_before_she_leaves_then_sent() {
        let a = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "work_end": 900, "place": "restaurant", "item": photo_item(0)}));
        let at = |p: &str, near: bool| json!({"raiden": {"free": true, "near_him": false, "in_range": near, "has_number": true, "at": p}});
        assert!(due(&json!({"ext": a["ext"], "now": 870, "girls": at("restaurant", false)}))["actions"].as_array().unwrap().is_empty(), "too early");
        let shoot = due(&json!({"ext": a["ext"], "now": 885, "girls": at("restaurant", false)}));
        assert_eq!(shoot["actions"][0]["action"], "shoot");
        let kept = done(&json!({"ext": shoot["ext"], "id": 1, "outcome": "shot", "photo_id": 7}));
        assert_eq!(kept["memory"], "");
        let send = due(&json!({"ext": kept["ext"], "now": 905, "girls": at("park", false)}));
        assert_eq!(send["actions"][0]["action"], "send");
        assert_eq!(send["actions"][0]["photo_id"], 7);
        // Not at her shift's place in time: taken where she is when due; it failing far from him, it waits.
        let b = add(&json!({"ext": {}, "girl": "raiden", "now": 600, "work_end": 900, "place": "restaurant", "item": photo_item(0)}));
        let late = due(&json!({"ext": b["ext"], "now": 905, "girls": at("park", false)}));
        assert_eq!(late["actions"][0]["action"], "photo");
        let failed = done(&json!({"ext": late["ext"], "id": 1, "outcome": "capture_failed"}));
        assert!(due(&json!({"ext": failed["ext"], "now": 915, "girls": at("park", false)}))["actions"].as_array().unwrap().is_empty());
        assert_eq!(due(&json!({"ext": failed["ext"], "now": 925, "girls": at("park", true)}))["actions"][0]["action"], "photo");
    }
}