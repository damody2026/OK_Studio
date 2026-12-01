//! Plan §12: his appeal against her resistance, whether she accepts an invitation (strangers can say no), the reason she
//! gives, asking again after a no, and §13.1 whether she comes over to him by herself.
use crate::relation::Relation;
use crate::rng::RandomStream;
use crate::traits::Traits;
use serde_json::{json, Value};

/// Kinds of invitation from light to sleeping over (difficulty grows down the list).
pub const KINDS: usize = 6;
/// Their names: message ids (rules_text.toml [invite_kind]), shown and told to the model in the player's language.
pub const NAMES: [&str; KINDS] = ["invite_kind.casual", "invite_kind.meal", "invite_kind.stroll_elsewhere", "invite_kind.outing", "invite_kind.private_room", "invite_kind.overnight"];
pub const DIFFICULTY: [f32; KINDS] = [5.0, 15.0, 12.0, 25.0, 55.0, 70.0];
pub const LIGHT: usize = 0;
pub const MEAL: usize = 1;
pub const VISIT: usize = 2;
pub const LEISURE: usize = 3;
pub const PRIVATE: usize = 4;
pub const SLEEP: usize = 5;

/// What kind of invitation an activity id is.
pub fn kind_of(action: &str) -> usize {
    if action.starts_with("sleep") {
        return SLEEP;
    }
    if matches!(action, "hotel_rest" | "inn_rest" | "rest" | "intimacy" | "restaurant_room" | "hotel_room6" | "lodge_lounge2") {
        return PRIVATE;
    }
    if matches!(action, "meal" | "cafeteria_meal" | "dept_food" | "dept_view" | "dessert" | "fruit") {
        return MEAL;
    }
    if action.starts_with("aquarium")
        || action == "onsen"
        || action == "pool"
        || action.contains("spa")
        || action.starts_with("dept_")
        || action == "pet_photo"
        || action == "hotel_bar"
        || action.starts_with("splash")
        || action.starts_with("watermelon")
    {
        return LEISURE;
    }
    if action.starts_with("go:") {
        return VISIT;
    }
    LIGHT
}

/// Appeal (plan §12.1): look and her idea of his wealth against her resistances, weighted by what she values.
pub fn appeal(look: f32, perceived_wealth: f32, t: &Traits, profile: &Value, admiration: f32) -> f32 {
    let material = profile.get("material").and_then(Value::as_str).unwrap_or("Mixed");
    let archetype = profile.get("archetype").and_then(Value::as_str).unwrap_or("");
    let mut w_look = match material {
        "Mercenary" => 0.3,
        "Romantic" => 0.8,
        _ => 0.5,
    };
    let mut w_money = match material {
        "Mercenary" => 0.7,
        "Romantic" => 0.2,
        _ => 0.5,
    };
    if archetype == "G" {
        w_money += 0.2;
    }
    if archetype == "S" && admiration > 60.0 {
        w_look *= 1.2;
        w_money *= 1.2;
    }
    let mut a = w_look * (look - t.charm_resistance as f32) + w_money * (perceived_wealth - t.money_resistance as f32);
    if admiration > 60.0 {
        a += 10.0;
    }
    a.clamp(-100.0, 100.0)
}

/// accept_score - difficulty (plan §12.2).
pub fn score(kind: usize, r: &Relation, appeal: f32, awkward: f32) -> f32 {
    let base = match r.stage.as_str() {
        "lover" => 70.0,
        "friend" => 45.0,
        _ => 20.0,
    };
    let mut s = base + r.liking() * 0.3 + r.trust * 0.15 + appeal * 0.5 - r.resentment * 0.4;
    if kind == MEAL && r.satiety < 45.0 {
        s += 15.0;
    }
    if kind == LEISURE && r.fun < 40.0 {
        s += 10.0;
    }
    if (kind == LEISURE || kind == VISIT) && r.energy < 30.0 {
        s -= 15.0;
    }
    if kind == SLEEP && r.energy < 25.0 {
        s += 5.0;
    }
    s -= awkward * 15.0;
    s - DIFFICULTY[kind] - 30.0
}

/// She likes him a lot and wants him (her desire or how lewd she is): alone with him or staying over is a yes, whatever
/// the roll (user 2026-11-09: favor, desire and arousal that high, Raiden said "not ready"). Not while she is angry.
pub fn eager(r: &Relation) -> bool {
    let want = (r.sex_desire / crate::relation::SEX_DESIRE_MAX).max(r.lewdness / 100.0);
    r.liking() >= 70.0 && want >= 0.6 && r.resentment < 50.0
}

/// P(accept) = sigmoid(score / 10).
pub fn chance(score: f32) -> f32 {
    1.0 / (1.0 + (-score / 10.0).exp())
}

/// What she says aloud when she turns him down, for when no model speaks for her (no AI talk: -NoCloud, no key): the
/// refusal was a notice alone and the box kept her last line (bug list 6, 12-01). By how close they are, a fond no to
/// a lover, a polite one to a stranger, a curt one when he keeps asking; two of each so it is not one stock line.
pub fn refusal_line(stage: &str, pestered: bool, seed: u64) -> &'static str {
    const LINES: [[&str; 2]; 4] = [
        ["invite.refusal_line_stranger_1", "invite.refusal_line_stranger_2"],
        ["invite.refusal_line_friend_1", "invite.refusal_line_friend_2"],
        ["invite.refusal_line_lover_1", "invite.refusal_line_lover_2"],
        ["invite.refusal_line_pestered_1", "invite.refusal_line_pestered_2"],
    ];
    let tier = if pestered { 3 } else { match stage { "lover" => 2, "friend" => 1, _ => 0 } };
    LINES[tier][(seed % 2) as usize]
}

/// The reason she gives when she refuses (rules choose; the model says it).
pub fn refusal_reason(kind: usize, r: &Relation) -> &'static str {
    if r.resentment > 50.0 {
        return crate::tr::t("invite.still_angry_at_him");
    }
    if r.energy < 25.0 && kind != SLEEP {
        return crate::tr::t("invite.too_tired");
    }
    if r.stage == "stranger" {
        return if kind >= PRIVATE { crate::tr::t("invite.just_met_too_soon") } else { crate::tr::t("invite.not_close_enough") };
    }
    if kind >= PRIVATE {
        return crate::tr::t("invite.not_ready_yet");
    }
    crate::tr::t("invite.not_in_mood_now")
}

/// Approach score (plan §13.1) for the 2-10 minute timer; above 60 she comes to him.
pub fn approach_score(r: &Relation, appeal: f32, distance_m: f32, recently_rejected: bool) -> f32 {
    let base = match r.stage.as_str() {
        "lover" => 45.0,
        "friend" => 25.0,
        _ => 5.0,
    };
    let (peak, _) = crate::bias::peak_jealousy(r);
    let mut s = base + r.liking() * 0.25 + appeal * 0.5 + (100.0 - r.social) * 0.25 + peak * 0.3 + r.dependency * 0.2;
    s -= distance_m.min(120.0) * 0.15;
    if recently_rejected {
        s -= 30.0;
    }
    s
}

/// His intent bonus on top of the approach score (her plan for today) and the withdraw bias.
pub fn intent_bonus(intent: &str) -> f32 {
    match intent {
        "seek_player" | "ask_help" => 15.0,
        "avoid_player" => -40.0,
        _ => 0.0,
    }
}

/// This turn's answers to every kind of invitation, rolled once so her words and the rules agree. `cooling[k]`:
/// she refused that kind less than ten minutes ago.
pub fn stance(r: &Relation, appeal: f32, awkward: f32, cooling: &[bool], seed: i32) -> (Vec<bool>, String) {
    let mut rng = RandomStream::new(seed);
    let mut accept = Vec::with_capacity(KINDS);
    let mut lines = Vec::with_capacity(KINDS);
    for k in 0..KINDS {
        let cool = cooling.get(k).copied().unwrap_or(false);
        let p = if k >= PRIVATE && eager(r) { 1.0 } else if cool { 0.0 } else { chance(score(k, r, appeal, awkward)) };
        let yes = rng.frand() < p;
        accept.push(yes);
        lines.push(if yes {
            crate::tr::m("invite.will_accept", &[("name", crate::tr::a(crate::tr::t(NAMES[k])))])
        } else {
            crate::tr::m("invite.will_refuse_with_reason", &[("name", crate::tr::a(crate::tr::t(NAMES[k]))), ("reason", crate::tr::a(&(if cool { crate::tr::t("invite.refused_just_now") } else { refusal_reason(k, r) })))])
        });
    }
    (accept, lines.join(crate::tr::t("academics.semicolon_sep")))
}

/// She is eating here already: joining her is a yes unless he is a stranger, she is angry with him or she just said no.
pub fn eats_with_him(r: &Relation, cooling: bool) -> bool {
    r.stage != "stranger" && r.resentment < 50.0 && !cooling
}

/// She is working now (her plan's work block; request: shift_until, minute of the day it ends): the reason she gives.
fn on_shift(request: &Value) -> Option<String> {
    let until = request.get("shift_until").and_then(Value::as_i64).filter(|m| *m > 0)?;
    Some(crate::tr::m("invite.on_shift_until", &[("until", crate::tr::a(&format!("{}:{:02}", until / 60, until % 60)))]))
}

/// The lodge's rooms a couple goes to alone (activities.toml kind "facility" at the lodge): the oil room is a leisure
/// invitation by kind_of (its "spa"), but it is the same closed room as the rest room.
const LODGE_ROOMS: [&str; 2] = ["rest", "spa"];

/// Whether the talk panel offers this activity to her at all, and why not: a stranger is not offered a private room
/// (rest, the restaurant's room) or the lodge's rooms. They were listed for a girl met that day and then refused
/// ("跟他还不熟", 12-01 playthrough 三月七 at favor 41); asking is still possible in words, the panel just does not suggest it.
pub fn offered(action: &str, stage: &str) -> (bool, &'static str) {
    let closed_room = kind_of(action) >= PRIVATE || LODGE_ROOMS.contains(&action);
    if closed_room && (stage.is_empty() || stage == "stranger") {
        return (false, crate::tr::t("invite.just_met_too_soon"));
    }
    (true, "")
}

pub fn eval(places: &crate::places::PlacesTuning, kind: &str, request: &Value) -> Option<Result<Value, String>> {
    match kind {
        "panel_offered" => {
            let s = |k: &str| request.get(k).and_then(Value::as_str).unwrap_or("");
            let (offered, why) = offered(s("action"), s("stage"));
            Some(Ok(json!({"offered": offered, "why": why})))
        }
        "invite_kind" | "appeal" | "invite_stance" | "invite_refused" | "approach_score" => Some(handle(places, kind, request)),
        _ => None,
    }
}

fn handle(places: &crate::places::PlacesTuning, kind: &str, request: &Value) -> Result<Value, String> {
    let num = |name: &str| request.get(name).and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let text = |name: &str| request.get(name).and_then(Value::as_str).unwrap_or("").to_string();
    let flag = |name: &str| request.get(name).and_then(Value::as_bool).unwrap_or(false);
    if kind == "invite_kind" {
        let k = kind_of(&text("action"));
        return Ok(json!({"kind": k, "name": crate::tr::t(NAMES[k]), "private": k == PRIVATE}));
    }
    let c = crate::heroine::Ctx::from_request(request)?;
    let appeal = c.appeal(num("look"));
    Ok(match kind {
        "appeal" => json!({"appeal": appeal}),
        "invite_stance" => {
            let cooling: Vec<bool> = request.get("cooling").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let seed = request.get("seed").and_then(Value::as_i64).unwrap_or(0) as i32;
            // Where they are makes saying yes a little harder (a loud place feels wrong for a quiet library).
            let place = text("place");
            let crowd = crate::places::crowd_at(&place, request.get("hours").and_then(Value::as_f64).unwrap_or(12.0));
            let awkward = crate::places::awkwardness(places.norms(&place), crowd, places.act("loud")) * 0.3;
            let (mut accept, mut line) = stance(&c.rel, appeal, awkward, &cooling, seed);
            // She is having her meal right here (her plan's meal block at this place): eating with him at her table is a
            // yes to anyone she knows and is not angry with (round 15: 贞德, a friend, at lunch in the yakiniku shop said
            // "not now" to "let's eat together").
            if flag("eating_here") && eats_with_him(&c.rel, cooling.get(MEAL).copied().unwrap_or(false)) && !accept[MEAL] {
                accept[MEAL] = true;
                let mut lines: Vec<String> = line.split(crate::tr::t("academics.semicolon_sep")).map(str::to_string).collect();
                if let Some(l) = lines.get_mut(MEAL) {
                    *l = crate::tr::m("invite.will_accept", &[("name", crate::tr::a(crate::tr::t(NAMES[MEAL])))]);
                }
                line = lines.join(crate::tr::t("academics.semicolon_sep"));
            }
            // On her shift (serving drinks at the shop): no sitting down with him, no going off until it ends.
            if let Some(why) = on_shift(request) {
                accept = vec![false; accept.len()];
                line = (0..accept.len())
                    .map(|k| crate::tr::m("invite.will_refuse_with_reason", &[("name", crate::tr::a(crate::tr::t(NAMES[k]))), ("reason", crate::tr::a(&why))]))
                    .collect::<Vec<_>>()
                    .join(crate::tr::t("academics.semicolon_sep"));
            }
            json!({"accept": accept, "text": line, "appeal": appeal})
        }
        "invite_refused" => {
            // A refused invitation (her rolled stance said no): her reason; when he keeps asking after a no within ten
            // minutes, the third time costs respect and she remembers being pestered.
            let k = kind_of(&text("action"));
            let why = on_shift(request).unwrap_or_else(|| refusal_reason(k, &c.rel).to_string());
            let count = request.get("refusals").and_then(Value::as_i64).unwrap_or(0) as i32 + if flag("again") { 1 } else { 0 };
            let mut notes = vec![json!({"act": "invite_refused", "text": crate::tr::m("invite.refused_his_invite", &[("activity", crate::tr::a(crate::tr::t(NAMES[k]))), ("reason", crate::tr::a(&why))]), "importance": 0.35})];
            let mut rel = c.rel.clone();
            let pestered = count >= 3;
            if pestered {
                rel.respect = (rel.respect - 5.0).max(0.0);
                rel.resentment = (rel.resentment + 5.0).min(100.0);
                notes.push(json!({"act": "pestered", "text": crate::tr::t("invite.he_keeps_pestering"), "importance": 0.6}));
            }
            let reaction = crate::motions::event_reaction("invite_refused", &c.rel.stage, 0.0, pestered);
            let line = crate::tr::t(refusal_line(&c.rel.stage, pestered, request.get("seed").and_then(Value::as_u64).unwrap_or(0)));
            json!({"kind": k, "why": why, "refusals": if pestered { 0 } else { count }, "notes": notes, "relation": rel.patch(&c.rel), "reaction": reaction, "line": line})
        }
        _ => {
            // approach_score
            let score = approach_score(&c.rel, appeal, num("distance_m"), flag("rejected")) + intent_bonus(&text("intent")) - num("withdraw") * 40.0;
            // Charmed enough: she comes to ask him out, and will lead the way (plan §12.3).
            json!({"score": score, "appeal": appeal, "comes": score >= 60.0, "invites": appeal >= 50.0})
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 12-01 playthrough: 三月七, met that day (stranger, favor 41), was offered the rest room and the oil room.
    #[test]
    fn a_stranger_is_not_offered_a_closed_room() {
        for action in ["rest", "spa", "restaurant_room", "sleep_hotel"] {
            assert!(!offered(action, "stranger").0, "{action} offered to a stranger");
            assert!(offered(action, "friend").0 && offered(action, "lover").0, "{action} hidden from a friend");
        }
        for action in ["drink", "meal", "splash", "watermelon", "pool"] {
            assert!(offered(action, "stranger").0, "{action} hidden from a stranger");
        }
        assert!(!offered("rest", "").0, "no stage known counts as a stranger");
    }

    #[test]
    fn kinds_of_actions() {
        assert_eq!(kind_of("sleep_hotel"), SLEEP);
        assert_eq!(kind_of("hotel_rest"), PRIVATE);
        assert_eq!(kind_of("cafeteria_meal"), MEAL);
        assert_eq!(kind_of("dept_food"), MEAL, "the meal list wins over dept_");
        assert_eq!(kind_of("dept_clothes"), LEISURE);
        assert_eq!(kind_of("go:park"), VISIT);
        assert_eq!(kind_of("drink"), LIGHT);
    }

    #[test]
    fn appeal_weights_by_material() {
        let t = Traits::default();
        let merc = serde_json::json!({"material": "Mercenary"});
        assert_eq!(appeal(50.0, 100.0, &t, &merc, 0.0), 35.0);
        assert_eq!(appeal(50.0, 100.0, &t, &serde_json::json!({}), 70.0), 35.0, "mixed 25 + admiration 10");
        assert_eq!(appeal(500.0, 500.0, &t, &serde_json::json!({}), 0.0), 100.0);
    }

    #[test]
    fn scores_reasons_and_stance() {
        let stranger = Relation::default();
        let s = score(PRIVATE, &stranger, 0.0, 0.0);
        assert!((s - (20.0 + 3.0 - 55.0 - 30.0)).abs() < 1e-4, "trust 20 counts 3; a stranger at favor 0 likes him 0");
        assert!(chance(s) < 0.01);
        assert_eq!(refusal_reason(PRIVATE, &stranger), "我們才剛認識，太快了");
        assert_eq!(refusal_reason(LIGHT, &Relation { resentment: 60.0, ..Default::default() }), "還在氣他");
        let (accept, text) = stance(&stranger, 0.0, 0.0, &[false, true], 7);
        assert_eq!(accept.len(), KINDS);
        assert!(!accept[1], "cooling never accepts");
        assert!(text.contains("剛剛才拒絕過"));
        assert_eq!(stance(&stranger, 0.0, 0.0, &[], 7), stance(&stranger, 0.0, 0.0, &[], 7), "same seed, same answers");
    }

    #[test]
    fn pestering_costs_respect_on_the_third_refusal() {
        let req = serde_json::json!({"relation": {"id": "a"}, "profile": {}, "action": "meal", "again": true, "refusals": 2});
        let v = eval(&crate::tuning::Tuning::builtin().places, "invite_refused", &req).unwrap().unwrap();
        assert_eq!(v["refusals"], 0);
        assert_eq!(v["notes"].as_array().unwrap().len(), 2);
        assert_eq!(v["relation"]["respect"], 15.0);
        assert_eq!(v["reaction"]["gesture"], "sulk", "pestered: she shows it");
        let req = serde_json::json!({"relation": {"id": "a"}, "profile": {}, "action": "meal", "again": false, "refusals": 0});
        let v = eval(&crate::tuning::Tuning::builtin().places, "invite_refused", &req).unwrap().unwrap();
        assert_eq!((v["refusals"].as_i64(), v["notes"].as_array().unwrap().len()), (Some(0), 1));
        assert!(v["reaction"]["gesture"].is_string(), "a refusal is not only a notice (bug list 6): {v}");
    }

    /// Bug list 6 (12-01): with no AI she turned him down in a notice alone. The rules give her own words, by stage.
    #[test]
    fn a_refusal_has_her_words_by_stage() {
        let places = crate::tuning::Tuning::builtin().places;
        let mut seen = std::collections::HashSet::new();
        for (stage, refusals, again) in [("stranger", 0, false), ("friend", 0, false), ("lover", 0, false), ("friend", 2, true)] {
            for seed in 0..2u64 {
                let req = serde_json::json!({"relation": {"id": "a", "stage": stage}, "profile": {}, "action": "meal", "again": again, "refusals": refusals, "seed": seed});
                let v = eval(&places, "invite_refused", &req).unwrap().unwrap();
                let line = v["line"].as_str().unwrap().to_string();
                assert!(!line.is_empty() && !line.starts_with("invite."), "{stage} seed {seed}: no text for {line}");
                seen.insert(line);
            }
        }
        assert_eq!(seen.len(), 8, "four tiers, two lines each, none shared: {seen:?}");
        assert_eq!(refusal_line("", false, 0), refusal_line("stranger", false, 0), "no stage known is a stranger");
    }

    #[test]
    fn on_her_shift_she_goes_nowhere() {
        let places = crate::tuning::Tuning::builtin().places;
        let lover = serde_json::json!({"id": "a", "stage": "lover", "affection": 100, "trust": 90, "energy": 100});
        let req = serde_json::json!({"relation": lover, "profile": {}, "seed": 3, "shift_until": 900});
        let v = eval(&places, "invite_stance", &req).unwrap().unwrap();
        assert!(v["accept"].as_array().unwrap().iter().all(|a| a == false), "{v}");
        assert!(v["text"].as_str().unwrap().contains("15:00"), "{v}");
        let req = serde_json::json!({"relation": {"id": "a"}, "profile": {}, "action": "drink_shop", "shift_until": 900});
        let v = eval(&places, "invite_refused", &req).unwrap().unwrap();
        assert!(v["why"].as_str().unwrap().contains("15:00"), "{v}");
    }

    #[test]
    fn eating_here_she_eats_with_him() {
        let places = crate::tuning::Tuning::builtin().places;
        let friend = serde_json::json!({"id": "a", "stage": "friend", "affection": 38, "satiety": 90, "resentment": 0});
        for seed in 0..20 {
            let req = serde_json::json!({"relation": friend, "profile": {}, "seed": seed, "eating_here": true, "place": "yakiniku", "hours": 12.4});
            let v = eval(&places, "invite_stance", &req).unwrap().unwrap();
            assert_eq!(v["accept"][MEAL], true, "seed {seed}: {v}");
        }
        let angry = serde_json::json!({"id": "a", "stage": "friend", "resentment": 80});
        let stranger = serde_json::json!({"id": "a"});
        assert!(!eats_with_him(&serde_json::from_value(angry).unwrap(), false));
        assert!(!eats_with_him(&serde_json::from_value(stranger).unwrap(), false));
        assert!(!eats_with_him(&Relation { stage: "friend".into(), ..Default::default() }, true), "she just said no");
    }

    #[test]
    fn eager_says_yes_to_being_alone() {
        let hot = Relation { stage: "lover".into(), sex_desire: 170.0, ..Default::default() }.with_liking(90.0);
        assert!(eager(&hot));
        for seed in 0..20 {
            let (accept, _) = stance(&hot, -25.0, 0.5, &[false, false, false, false, true, true], seed);
            assert!(accept[PRIVATE] && accept[SLEEP], "seed {seed}");
        }
        assert!(!eager(&Relation { resentment: 60.0, ..hot.clone() }));
        assert!(!eager(&Relation { sex_desire: 20.0, ..hot.clone() }));
    }

    #[test]
    fn approach() {
        let lover = Relation { stage: "lover".into(), social: 20.0, ..Default::default() }.with_liking(80.0);
        let s = approach_score(&lover, 20.0, 10.0, false);
        assert!((s - (45.0 + 20.0 + 10.0 + 20.0 - 1.5)).abs() < 1e-4);
        assert!(approach_score(&lover, 20.0, 1000.0, true) < s - 30.0);
    }
}
