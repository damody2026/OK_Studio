//! Plan §8: money between him and a heroine and what activities leave behind. Who pays at a checkout (her leaning and
//! the split, her shortfall fronted by him, her taste remembered), gifts, lending her money, an activity together ending
//! (its time, price, who pays, what it does to her and the memory), her errands, two friends meeting, his part-time job
//! (the manager's decision, the pay and rating), and the time alone in a private room. Unreal moves the money through the
//! books and plays the scenes.
use crate::catalog::{checkout_lean, gift_score, pick_meal_on, profile_int, taste_of, Catalog};
use crate::effects::Effects;
use crate::relation::Relation;
use crate::rng::RandomStream;
use serde::Deserialize;
use serde_json::{json, Map, Value};

fn s<'a>(r: &'a Value, k: &str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or("")
}
fn n(r: &Value, k: &str) -> f64 {
    r.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn b(r: &Value, k: &str) -> bool {
    r.get(k).and_then(Value::as_bool).unwrap_or(false)
}
fn rel_of(v: Option<&Value>) -> Result<Option<Relation>, String> {
    match v.filter(|v| v.is_object()) {
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|e| format!("relation: {e}")),
        None => Ok(None),
    }
}
fn profile(v: Option<&Value>) -> Value {
    v.cloned().filter(Value::is_object).unwrap_or_else(|| json!({}))
}

// ------------------------------------------------------------------------------------------------ checkout

/// Her leaning at a checkout. Request: total, relation, profile, promise (she said this one is on her and it holds).
fn lean(r: &Value) -> Result<Value, String> {
    let rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let p = profile(r.get("profile"));
    let total = n(r, "total") as i32;
    let (mut lean, mut insist) = checkout_lean(&p, rel.cash, total, rel.treat_balance, &rel.stage);
    // She cannot pay what she would offer to: she does not offer.
    if rel.cash >= 0 && rel.cash < total as i64 && lean == "she_pays" {
        lean = "player_pays";
        insist = insist.min(0.3);
    }
    // He chose her dish ("帮她点", not her own order): his treat on offer. Owing him favours she pays her own part, not
    // the whole bill with his meal in it (安可 and 刻晴 paid for both after he ordered for them, round 7, 2026-11-14).
    if b(r, "he_ordered_for_her") && lean == "she_pays" {
        lean = "split";
        insist = insist.min(0.6);
    }
    if b(r, "promise") && rel.cash >= total as i64 {
        lean = "she_pays";
        insist = 1.0;
    }
    Ok(json!({"lean": lean, "insist": insist}))
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
struct Line {
    item: String,
    size: String,
    sweetness: String,
    ice: String,
    for_her: bool,
    /// Another girl at the table ordered it (her id): hers to eat, his to pay.
    girl: String,
    /// She ordered it herself (her own words): not him remembering her taste.
    her_own: bool,
}

/// Paying the cart. Request: option (player_pays | split | she_pays), cart [line], service (%), player_cash, place
/// (id), place_name, her_id, relation and profile (when she is at the table), names {girl id: name}, as_girl (at a group
/// table each girl's dishes are settled on their own: the lines of this girl count as hers). Answer: total,
/// player_pays, her_pays, advanced, said, card (he must pay by card), effects, notice, tell_her.
fn checkout(c: &Catalog, r: &Value) -> Result<Value, String> {
    let option = s(r, "option");
    let cart: Vec<Line> = serde_json::from_value(r.get("cart").cloned().unwrap_or(json!([]))).map_err(|e| format!("cart: {e}"))?;
    let service = n(r, "service") as i32;
    let place = s(r, "place");
    let place_name = s(r, "place_name");
    let p = profile(r.get("profile"));
    let mut her = rel_of(r.get("relation"))?;
    let before = her.clone();
    let price = |l: &Line| c.find(&l.item).map(|i| i.price_of(&l.size)).unwrap_or(0);
    let subtotal: i32 = cart.iter().map(price).sum();
    let total = subtotal + subtotal * service / 100;
    let as_girl = s(r, "as_girl");
    let hers = |l: &Line| (l.for_her && l.girl.is_empty()) || (!as_girl.is_empty() && l.girl == as_girl);
    let mut her_share: i32 = cart.iter().filter(|l| hers(l)).map(price).sum();
    her_share += her_share * service / 100;
    // Who pays what; she meant to pay but cannot: he fronts it (hers to give back), and the line says so.
    let (mut player_pays, mut her_pays, mut advanced) = (total as i64, 0i64, 0i64);
    let mut said = String::new();
    if let Some(rel) = her.as_ref() {
        // She pays with cash or her card (bank account).
        let cash = rel.funds();
        let part = if option == "she_pays" { total as i64 } else if option == "split" { her_share as i64 } else { 0 };
        if part > 0 {
            if cash >= part {
                player_pays = total as i64 - part;
                her_pays = part;
            } else if rel.cash >= 0 {
                advanced = part;
                said = if option == "she_pays" { crate::tr::m("shop.she_short_you_covered", &[("amount", crate::tr::a(&crate::tr::money(advanced)))]) } else { crate::tr::m("shop.she_short_you_covered_her", &[("amount", crate::tr::a(&crate::tr::money(advanced)))]) };
            } else {
                said = crate::tr::t("shop.she_short_you_pay").into();
            }
        }
    }
    let card = n(r, "player_cash") < player_pays as f64;
    if card {
        said += crate::tr::t("shop.card_payment_label");
    }
    let mut fx = Effects::default();
    let mut remembered = Vec::new();
    let mut disliked = Vec::new();
    let names: Vec<String> = cart.iter().filter_map(|l| c.find(&l.item).map(|i| i.name.clone())).collect();
    // A novel and a pen from the bookshop were bought, not eaten ("he treated me to eating a novel").
    let ate = cart.iter().any(|l| c.find(&l.item).is_some_and(|i| i.consumable));
    if let Some(rel) = her.as_mut() {
        if rel.cash >= 0 {
            rel.pay(her_pays);
        }
        if advanced > 0 {
            rel.owes_player += advanced;
            fx.post("private", "lent", advanced, "lend", crate::tr::t("shop.checkout_advance_label"));
        }
        // Treat balance counts favours, not money: he covered her part (+1), or she covered his (-1).
        if advanced == 0 {
            if her_share > 0 && her_pays == 0 {
                rel.treat_balance += 1;
            } else if her_pays > her_share as i64 {
                rel.treat_balance -= 1;
            }
        }
        // She saw him spend.
        rel.perceived_wealth = (rel.perceived_wealth + (player_pays as f32 / crate::region::amount("goods", 64) as f32).min(10.0)).clamp(0.0, 100.0);
        // His order for her against her tastes: exactly right is remembered. What she ordered herself is not him knowing
        // her taste (her own latte read as "he remembered how I like it": +10 favor for Raiden, R3-218).
        for l in cart.iter().filter(|l| hers(l) && !l.her_own) {
            let Some(i) = c.find(&l.item) else { continue };
            match taste_of(&p, i, &l.sweetness, &l.ice) {
                2 => {
                    remembered.push(if i.options.is_empty() { i.name.clone() } else { format!("{}{}{}", l.sweetness, l.ice, i.name) });
                    rel.add_liking(3.0);
                    rel.trust = (rel.trust + 2.0).min(100.0);
                }
                -1 => disliked.push(i.name.clone()),
                _ => {}
            }
        }
        fx.relation(rel, before.as_ref().unwrap());
        // Only his own order, paid by him (or only hers, paid by her): nobody treated anybody.
        let his_share: i32 = cart.iter().filter(|l| !l.for_her && l.girl.is_empty()).map(price).sum();
        let who = if advanced > 0 {
            crate::tr::t("shop.he_advanced_me_note")
        } else if her_share == 0 && her_pays == 0 {
            crate::tr::t("shop.he_own_order")
        } else if his_share == 0 && player_pays == 0 {
            crate::tr::t("shop.i_own_order")
        } else if her_pays == 0 {
            crate::tr::t("shop.he_treats_me")
        } else if player_pays == 0 {
            crate::tr::t("shop.i_treat_him")
        } else {
            crate::tr::t("shop.we_split_separately")
        };
        fx.note_rumor(&rel.id, "treat", &crate::tr::m("shop.group_meal_recap", &[("who", crate::tr::a(&who)), ("place_name", crate::tr::a(&place_name)), ("dishes", crate::tr::a(&(names.join(crate::tr::t("bank.list_separator"))))), ("total", crate::tr::a(&crate::tr::money(total))), ("eat", crate::tr::a(if ate { "yes" } else { "no" }))]), place, -1.0, place_name);
        if !remembered.is_empty() {
            fx.note_at(&rel.id, "taste", &crate::tr::m("shop.he_remembers_likes", &[("likes", crate::tr::a(&(remembered.join(crate::tr::t("bank.list_separator")))))]), place, 0.7);
        }
        if !disliked.is_empty() {
            fx.note_at(&rel.id, "treat_disliked", &crate::tr::m("shop.ordered_disliked", &[("dishes", crate::tr::a(&(disliked.join(crate::tr::t("bank.list_separator")))))]), place, 0.4);
        }
        if total as i64 >= crate::region::amount("cash", 200) {
            fx.rumor("", "wealth", &crate::tr::m("shop.he_spent_at_once", &[("place_name", crate::tr::a(&place_name)), ("total", crate::tr::a(&crate::tr::money(total)))]), 60.0, false);
        }
    }
    // The others at the table remember being treated.
    let mut others: Vec<(String, Vec<String>)> = Vec::new();
    for l in cart.iter().filter(|l| !l.girl.is_empty()) {
        let Some(i) = c.find(&l.item) else { continue };
        match others.iter_mut().find(|o| o.0 == l.girl) {
            Some(o) => o.1.push(i.name.clone()),
            None => others.push((l.girl.clone(), vec![i.name.clone()])),
        }
    }
    for (girl, items) in others {
        fx.note_rumor(&girl, "treat", &crate::tr::m("shop.group_dinner_treat", &[("place_name", crate::tr::a(&place_name)), ("items", crate::tr::a(&(items.join(crate::tr::t("bank.list_separator")))))]), place, -1.0, place_name);
    }
    // On his own (nobody at the table): who pays is no question ("you pay 130, she pays 0" at the lodge, alone).
    let alone = her.is_none() && cart.iter().all(|l| l.girl.is_empty() && !l.for_her);
    let mut notice = if alone {
        crate::tr::m("shop.checkout_summary_alone", &[("total", crate::tr::a(&crate::tr::money(total))), ("said", crate::tr::a(&said))])
    } else {
        crate::tr::m("shop.checkout_summary", &[("total", crate::tr::a(&crate::tr::money(total))), ("player_pays", crate::tr::a(&player_pays)), ("her_pays", crate::tr::a(&her_pays)), ("said", crate::tr::a(&said))])
    };
    if !remembered.is_empty() {
        notice += crate::tr::t("shop.she_notices_taste");
    }
    // A fortune slip (tag fortune) is read as it is bought: each one's luck. Two slips paid for and none read left her
    // saying "we didn't get one" (R3-114).
    let slips = draw_fortunes(c, &cart, &hers, n(r, "seed") as i32 ^ total.wrapping_mul(7919) ^ (player_pays as i32));
    // Her words say "you" for her; the notice is his to read: 胡桃's and his slips showed him "you drew 凶, he drew 凶".
    let drawn = fortune_words(&slips, false);
    if !slips.is_empty() {
        notice += &crate::tr::m("shop.fortune_drawn", &[("slips", crate::tr::a(&fortune_words(&slips, true).join(crate::tr::t("bank.list_separator"))))]);
    }
    let tell_her = if her.is_some() {
        // How she answers depends on who paid: thanks only when he paid for her.
        let how = if her_share == 0 && her_pays == 0 {
            crate::tr::t("shop.his_own_purchase_note")
        } else if player_pays == 0 && her_share == 0 && her_pays > 0 {
            // Only his dish on this bill, hers paid by him on the one before: 惠惠 said "this meal is mine, don't fight me"
            // after he had paid ¥39 for her pancake and cocoa and she ¥7 for his dorayaki (R6-166).
            crate::tr::t("shop.she_paid_his_only_note")
        } else if player_pays == 0 && her_pays > i64::from(her_share) {
            crate::tr::t("shop.she_treated_him_note")
        } else if player_pays == 0 {
            crate::tr::t("shop.self_paid_no_treat_note")
        } else if her_pays == 0 && advanced == 0 {
            crate::tr::t("shop.he_treats_you_prompt")
        } else {
            crate::tr::t("shop.split_each_note")
        };
        crate::tr::m("shop.checkout_recap_note", &[("total", crate::tr::a(&crate::tr::money(total))), ("he_pays", crate::tr::a(&crate::tr::money(player_pays))), ("you_pay", crate::tr::a(&crate::tr::money(her_pays))), ("advance_note", crate::tr::a(&(if advanced > 0 { crate::tr::m("shop.you_short_he_advanced", &[("amount", crate::tr::a(&crate::tr::money(advanced)))]) } else { String::new() }))), ("how", crate::tr::a(&how))])
            + &(if drawn.is_empty() { String::new() } else { crate::tr::m("shop.fortune_drawn_note", &[("slips", crate::tr::a(&drawn.join(crate::tr::t("bank.list_separator"))))]) })
    } else {
        String::new()
    };
    Ok(json!({"total": total, "player_pays": player_pays, "her_pays": her_pays, "advanced": advanced, "card": card, "effects": fx.into_value(), "notice": notice, "tell_her": tell_her, "treat_kept": her_pays > i64::from(her_share) || advanced > 0}))
}

/// The luck on each fortune slip in the cart (items tagged fortune): whose it is (0 the girl at the table, 1 him, 2 another
/// girl) and its luck's text key.
fn draw_fortunes(c: &Catalog, cart: &[Line], hers: &dyn Fn(&Line) -> bool, seed: i32) -> Vec<(u8, &'static str)> {
    // The shrine's slips, most often a plain blessing and seldom the worst.
    const LUCK: [(&str, i32); 6] = [("shop.fortune_great", 15), ("shop.fortune_good", 30), ("shop.fortune_middle", 20), ("shop.fortune_small", 15), ("shop.fortune_end", 12), ("shop.fortune_bad", 8)];
    let mut rng = RandomStream::new(seed);
    let mut out = Vec::new();
    for l in cart.iter().filter(|l| c.find(&l.item).is_some_and(|i| i.tags.iter().any(|t| t == "fortune"))) {
        let mut roll = rng.rand_range(0, LUCK.iter().map(|x| x.1).sum::<i32>() - 1);
        let luck = LUCK.iter().find(|x| { roll -= x.1; roll < 0 }).map(|x| x.0).unwrap_or(LUCK[1].0);
        out.push((if hers(l) { 0 } else if l.girl.is_empty() { 1 } else { 2 }, luck));
    }
    out
}

/// The slips as words, "you drew 吉": told to her ("you" is her) or shown to him ("you" is him).
fn fortune_words(slips: &[(u8, &'static str)], for_him: bool) -> Vec<String> {
    slips
        .iter()
        .map(|&(who, luck)| {
            let who = match (who, for_him) {
                (0, false) => "shop.fortune_you",
                (0, true) => "shop.fortune_her",
                (1, false) => "shop.fortune_him",
                (1, true) => "shop.fortune_you",
                _ => "shop.fortune_other",
            };
            crate::tr::m("shop.fortune_slip", &[("who", crate::tr::a(crate::tr::t(who))), ("luck", crate::tr::a(crate::tr::t(luck)))])
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------ gifts and loans

/// Offering a gift: how she leans. Request: item, relation, profile, birthday. Answer: score, lean, insist.
fn gift_offer(c: &Catalog, r: &Value) -> Result<Value, String> {
    let rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let item = c.find(s(r, "item")).ok_or("unknown item")?;
    // Not a gift (catalog giftable:false: his shirt, a textbook, a fortune slip): no offer at all, and the reason said.
    // The bag offered "送她男装衬衫" and she took it, +25 favor (12-01 playthrough, bug list 12).
    if !item.giftable {
        return Ok(json!({"giftable": false, "why": crate::tr::m("shop.not_a_gift", &[("item_name", crate::tr::a(&item.name))])}));
    }
    // A gift on her birthday counts for more.
    let p = profile(r.get("profile"));
    let score = gift_score(&p, item, item.price_of(&item.default_size()), &rel.stage, rel.greed) + if b(r, "birthday") { 0.5 } else { 0.0 };
    let mut answer = json!({"giftable": true, "score": score, "lean": if score >= 0.0 { "accept" } else { "decline" }, "insist": score.abs().clamp(0.0, 1.0)});
    // Her gift tastes missing is said, not scored as "nothing she likes" in silence: a profile without them scores every
    // gift the same, and that was what a wrong score was first suspected of (12-02). Unreal logs "warn" (OKRulesEval).
    if let Some(missing) = gift_tastes_missing(&p) {
        answer["warn"] = json!(format!("gift_offer {}: her profile has no {missing}; scored without her gift tastes", s(r, "item")));
    }
    Ok(answer)
}

/// Which of her gift tastes the profile lacks (no tastes at all, or none of gift_likes / gift_dislikes / gift_style).
fn gift_tastes_missing(p: &Value) -> Option<&'static str> {
    let Some(t) = p.get("tastes").filter(|t| t.is_object()) else { return Some("tastes") };
    let set = |k: &str| t.get(k).is_some_and(|v| v.as_array().is_some_and(|a| !a.is_empty()) || v.as_str().is_some_and(|s| !s.is_empty()));
    (!set("gift_likes") && !set("gift_dislikes") && !set("gift_style")).then_some("gift_likes / gift_dislikes / gift_style")
}

const GIFTS_FLAG: &str = "gifts:";

/// How many gifts she took from him today (her flag "gifts:<day>:<count>"; another day's counts none).
fn gifts_today(rel: &crate::relation::Relation) -> i32 {
    rel.flags.iter().filter_map(|f| f.strip_prefix(GIFTS_FLAG)).filter_map(|f| f.split_once(':')).find(|(d, _)| d.parse::<i32>().ok() == Some(rel.day)).and_then(|(_, n)| n.parse().ok()).unwrap_or(0).max(0)
}

/// The liking a gift she takes gives: GIFT_FIXED_LIKING + GIFT_SCORE_LIKING x score (gift_offer's, how well it suits her),
/// halved by the second of the day. Was 2 + 4 x score: whatever he gave, the fixed 2 alone was +11 favor to a lover
/// (his shirt to 早瀨優香: +25, 12-01), against favor that is meant to build slowly. Now how well it is chosen decides
/// (the fixed share at score 1 is 17%, was 33%): a well chosen book about +6 to a lover, +7.5 to a friend, a gift
/// that suits her exactly under +9 (coordinator 12-02, the table in Docs/STREET_ERRORS.md).
const GIFT_FIXED_LIKING: f32 = 0.25;
const GIFT_SCORE_LIKING: f32 = 1.25;

/// Her answer to a gift. Request: item, option, score, relation. Answer: accepted, effects.
fn gift_settle(c: &Catalog, r: &Value) -> Result<Value, String> {
    let mut rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let before = rel.clone();
    let item = c.find(s(r, "item")).ok_or("unknown item")?;
    let price = item.price_of(&item.default_size());
    let score = n(r, "score") as f32;
    let mut fx = Effects::default();
    let accepted = s(r, "option") == "accept";
    if accepted {
        // The second gift of the day counts for half, the third a third: 雷电 went 58.6 -> 72.3 -> 86.0 for a ¥5 chocolate
        // and a ¥8 mooncake handed over a minute apart (round 14). Kept as a flag "gifts:<day>:<count>" (flags go to every
        // rule; the cooldowns only to the talk rules, and a patch of them here replaced her talk cooldowns).
        let given = gifts_today(&rel);
        rel.flags.retain(|f| !f.starts_with(GIFTS_FLAG));
        rel.flags.push(format!("{GIFTS_FLAG}{}:{}", rel.day, given + 1));
        rel.add_liking((GIFT_FIXED_LIKING + score.max(0.0) * GIFT_SCORE_LIKING) / (1 + given) as f32);
        rel.attraction = (rel.attraction + 1.0).clamp(0.0, 100.0);
        rel.perceived_wealth = (rel.perceived_wealth + (price as f32 / crate::region::amount("goods", 85) as f32).min(15.0)).clamp(0.0, 100.0);
        if item.tags.iter().any(|t| t == "luxury") {
            rel.lifestyle_desire = (rel.lifestyle_desire + 3.0).clamp(0.0, 100.0);
        }
        fx.relation(&rel, &before);
        fx.note_rumor(&rel.id, "gift", &crate::tr::m("shop.he_gave_gift", &[("item_name", crate::tr::a(&item.name)), ("price", crate::tr::a(&crate::tr::money(price)))]), "", (0.5 + score * 0.3).clamp(0.3, 0.9), &item.name);
    } else {
        fx.note_at(&rel.id, "gift_declined", &crate::tr::m("shop.he_offered_gift_declined", &[("item_name", crate::tr::a(&item.name))]), "", 0.5);
    }
    let event = if accepted { "gift_accepted" } else { "gift_declined" };
    let reaction = crate::motions::event_reaction(event, &before.stage, score, false);
    // Her words for it when no model speaks for her (攻略 R2 #12: a gift taken was a notice and a gesture, not a word).
    let line = crate::motions::event_line(event, &before.stage, r.get("seed").and_then(Value::as_u64).unwrap_or(0)).map(crate::tr::t).unwrap_or_default();
    Ok(json!({"accepted": accepted, "effects": fx.into_value(), "notice": if accepted { crate::tr::t("shop.she_accepted") } else { crate::tr::t("shop.she_declined") }, "reaction": reaction, "line": line}))
}

/// Offering to lend her money: she accepts when she needs it, pride may refuse. Request: amount, relation, profile.
fn loan_offer(r: &Value) -> Result<Value, String> {
    let rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let p = profile(r.get("profile"));
    let amount = n(r, "amount") as i64;
    let needs = p.get("money").and_then(|m| m.get("money_needs")).and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false);
    // Tight for her week (the same reading that has her ask him to lend: mind::money_stress), not only less in hand
    // than he offers: she asked to borrow with ¥73, he offered 50, and the rule had her turn it down.
    let tight = crate::mind::money_stress(&rel, &p).0 >= 70.0;
    let needy = (rel.cash >= 0 && rel.cash < amount) || needs || tight;
    let pride = profile_int(&p, "money", "treat_pride", 50);
    Ok(json!({"lean": if needy && rel.trust >= 30.0 { "accept" } else { "decline" }, "insist": if needy { 0.5 } else { pride as f32 / 100.0 }}))
}

/// She took the loan. Request: amount, relation, name. Answer: effects (his cash, the book, her wallet and feelings).
fn loan_settle(r: &Value) -> Result<Value, String> {
    let mut rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let before = rel.clone();
    let amount = n(r, "amount") as i64;
    let name = s(r, "name");
    let mut fx = Effects::default();
    fx.cash(-amount, "lend", &crate::tr::m("shop.lend_money_to", &[("name", crate::tr::a(&name))]));
    fx.post("private", "lent", amount, "lend", &crate::tr::m("shop.lend_money_to", &[("name", crate::tr::a(&name))]));
    rel.cash = rel.cash.max(0) + amount;
    rel.owes_player += amount;
    rel.trust = (rel.trust + 2.0).min(100.0);
    rel.dependency = (rel.dependency + 2.0).min(100.0);
    fx.relation(&rel, &before);
    fx.note_at(&rel.id, "loan", &crate::tr::m("shop.borrowed_from_him", &[("amount", crate::tr::a(&crate::tr::money(amount)))]), "", 0.6);
    Ok(json!({"effects": fx.into_value()}))
}

/// He hands her money that is hers to keep (paying her back, covering what she paid for him). Request: amount,
/// relation, name. Answer: effects (his cash, her wallet, her note that it is not a loan).
fn give_money_settle(r: &Value) -> Result<Value, String> {
    let mut rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let before = rel.clone();
    let amount = n(r, "amount") as i64;
    if amount <= 0 {
        return Err("amount must be positive".into());
    }
    let name = s(r, "name");
    let mut fx = Effects::default();
    fx.cash(-amount, "gift", &crate::tr::m("shop.give_money_to", &[("name", crate::tr::a(&name))]));
    rel.cash = rel.cash.max(0) + amount;
    fx.relation(&rel, &before);
    fx.note_at(&rel.id, "money", &crate::tr::m("shop.got_money_from_him", &[("amount", crate::tr::a(&crate::tr::money(amount)))]), "", 0.5);
    Ok(json!({"effects": fx.into_value()}))
}

/// She hands back money he just gave her (the bill his "my treat" paid back, which she will not take): it leaves her
/// cash, as much as she has, and comes back to his. 胡桃: "you paid your own, take the money back", and nothing moved.
fn return_money_settle(r: &Value) -> Result<Value, String> {
    let mut rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let before = rel.clone();
    let amount = (n(r, "amount") as i64).min(rel.cash.max(0));
    if amount <= 0 {
        return Err("amount must be positive".into());
    }
    let name = s(r, "name");
    let mut fx = Effects::default();
    fx.cash(amount, "gift", &crate::tr::m("shop.money_back_from", &[("name", crate::tr::a(&name))]));
    rel.cash -= amount;
    fx.relation(&rel, &before);
    fx.note_at(&rel.id, "money", &crate::tr::m("shop.gave_money_back", &[("amount", crate::tr::a(&crate::tr::money(amount)))]), "", 0.5);
    Ok(json!({"effects": fx.into_value()}))
}

// ------------------------------------------------------------------------------------------------ activities

/// Fixed prices of what is not on the menu (base yuan for both; region::price at use), how long it takes (game minutes), what it does to her.
// The arcade's machines take coins for each play (not a menu: places audit, 2026-11-28): the claw machine a few tries,
// a racing or rhythm round each, the photo booth one sheet. Their fun is activities.toml's feed, not added twice here.
const COSTS: [(&str, i32, i32, &str, f32); 15] = [
    ("arcade_claw", 6, 15, "fun", 0.0),
    ("arcade_seat", 6, 30, "fun", 0.0),
    ("arcade_photobooth", 15, 10, "fun", 0.0),
    ("onsen", 80, 60, "hygiene", 30.0),
    ("pool", 60, 45, "fun", 20.0),
    ("hotel_spa", 240, 90, "energy", 25.0),
    ("hotel_rest", 320, 120, "energy", 40.0),
    ("inn_rest", 240, 120, "energy", 40.0),
    ("restaurant_room", 160, 70, "satiety", 40.0),
    ("aquarium", 60, 40, "fun", 20.0),
    ("vending", 6, 10, "satiety", 5.0),
    ("splash", 0, 25, "fun", 20.0),
    ("watermelon", 20, 30, "fun", 20.0),
    ("pet_photo", 0, 15, "fun", 15.0),
    ("shrine_pray", 10, 15, "fun", 5.0),
];

/// How long an activity takes (game minutes). kind: pair | photo | solo | facility | "" (not in the table).
pub fn activity_minutes(id: &str, kind: &str, code: i32) -> i32 {
    if let Some(c) = COSTS.iter().find(|c| id.starts_with(c.0)) {
        return c.2;
    }
    match kind {
        "" => match id {
            "photo" => 10,
            "phone_together" => 20,
            _ => 30,
        },
        "photo" => 10,
        "solo" => 20,
        "facility" => 60,
        _ => match code {
            5 => 50,
            2 => 25,
            8 => 20,
            11 => 25,
            _ => 35,
        },
    }
}

/// The minutes of an activity that really went by: cut short (swapped for another by the judge, the place closed, she
/// had to go), only what went by; else the clock is filled up to its length, so all of it (elapsed is the larger then).
fn done_minutes(r: &Value) -> i32 {
    r.get("elapsed").and_then(Value::as_f64).unwrap_or(0.0).round().max(0.0) as i32
}

/// The part of the activity they did, 0..1, no floor (a floor would still pay a minute's start-and-stop): only a cut
/// short end counts less, as its minutes over the activity's length (activities.toml minutes, else activity_minutes).
fn done_share(r: &Value, kind: &str, code: i32, id: &str) -> f32 {
    if r.get("cut_short").and_then(Value::as_bool) != Some(true) || r.get("elapsed").is_none() {
        return 1.0;
    }
    let full = r.get("table_minutes").and_then(Value::as_i64).map(|m| m as i32).unwrap_or_else(|| activity_minutes(id, kind, code)).max(1);
    (done_minutes(r) as f32 / full as f32).clamp(0.0, 1.0)
}

/// An activity together ended: what it cost and who paid, what it did to her, the memory; less of everything for the
/// same thing again the same day. Request: id, kind, code, name, place, month, again, menu (a meal or drink at the
/// counter not paid yet), player_cash, relation, profile, name_her, seed. Answer: minutes, price, payer, feed {need:
/// amount}, effects, notice.
fn activity_end(c: &Catalog, r: &Value) -> Result<Value, String> {
    let id = s(r, "id");
    let (kind, code) = (s(r, "kind"), n(r, "code") as i32);
    let name = s(r, "name");
    let place = s(r, "place");
    let again = n(r, "again") as i32;
    let p = profile(r.get("profile"));
    let mut rng = RandomStream::new(n(r, "seed") as i32);
    // Cut short (the place closed on them): only the minutes that went by.
    let minutes = match r.get("spent").and_then(Value::as_f64) {
        Some(m) => m.max(0.0) as i32,
        None => r.get("table_minutes").and_then(Value::as_i64).map(|m| m as i32).unwrap_or_else(|| activity_minutes(id, kind, code)),
    };
    // Money: the menu for a meal or a drink (one for each), else a fixed fee.
    let mut price = 0;
    let mut bought = String::new();
    let mut feed: Map<String, Value> = Map::new();
    let add = |feed: &mut Map<String, Value>, k: &str, v: f32| {
        let now = feed.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        feed.insert(k.into(), json!(now + v));
    };
    if b(r, "menu") {
        let month = n(r, "month") as i32;
        let mut pick_rng = RandomStream::new(n(r, "menu_seed") as i32);
        // The activity's own floor (activities.toml floor): the food court's meal is from 9F, not the 10F view restaurant (R4-5).
        let floor = n(r, "table_floor") as i32;
        if let Some(i) = pick_meal_on(c, place, floor, month, &p, crate::region::amount("goods", 80) as i32, &mut pick_rng) {
            price += i.price_of(&i.default_size());
            bought = i.name.clone();
            for (k, v) in &i.effects {
                add(&mut feed, k, *v);
            }
        }
        if let Some(i) = pick_meal_on(c, place, floor, month, &Value::Null, crate::region::amount("goods", 80) as i32, &mut pick_rng) {
            price += i.price_of(&i.default_size());
        }
    }
    // An admission (the aquarium, the pool, the onsen) is paid once a day there: watching the tank and then the bench
    // in front of it charged the ticket twice. Request: admitted (already paid at this place today), ext and day: the
    // ticket bought at the door (entry_fee) counts too; it was charged again at the end of the first activity inside.
    let mut admission = false;
    // The tickets in the bill, his and hers: "each our own" is each one's ticket, not half of what is left.
    let mut tickets = (0i64, 0i64);
    let mut ext = r.get("ext").cloned().filter(Value::is_object);
    let day = r.get("day").and_then(Value::as_i64);
    for cst in COSTS.iter().filter(|cst| id.starts_with(cst.0)) {
        let ticket = matches!(cst.0, "aquarium" | "pool" | "onsen");
        // Both tickets bought at the door today (his and hers: he went in alone in the morning and she came at noon,
        // and her ticket was never paid).
        let her_key = entry_key(cst.0, r.get("relation"));
        let in_today = |key: &str| day.is_some() && ext.as_ref().and_then(|e| e.get("entries")).and_then(|e| e.get(key)).and_then(Value::as_i64) == day;
        let paid_at_door = in_today(cst.0) && her_key.as_deref().map_or(true, in_today);
        // The drink itself bought from the machine's menu and settled during it (bought_at_counter): the fee is that
        // drink, not a second one on top (¥5 settled, then ¥6 more at the end, R3-240).
        // Any fee that is a meal or a drink (satiety): dishes ordered at the counter for this visit are that meal — 安可's
        // soup was paid at the counter and the private room's ¥160 set dinner was billed on top (R4-7).
        let goods_paid = cst.3 == "satiety" && b(r, "bought_at_counter");
        if !goods_paid && !(ticket && (b(r, "admitted") || paid_at_door)) {
            // A ticket costs what the door charges (the place's entry, the student price for a student), for each one
            // not yet bought today: his ¥74 was taken at the door and hers came to a flat ¥60 at the tank (R6-3).
            let at_door = c.places.get(cst.0).filter(|pl| pl.entry > 0);
            price += match (ticket, at_door) {
                (true, Some(pl)) => {
                    let (him_student, her_student) = students(r);
                    let fee = |student: bool| crate::region::amount("price", if student && pl.entry_student > 0 { pl.entry_student } else { pl.entry }) as i32;
                    let him = if in_today(cst.0) { 0 } else { fee(him_student) };
                    let her = match &her_key { Some(k) if !in_today(k) => fee(her_student), _ => 0 };
                    tickets = (tickets.0 + him as i64, tickets.1 + her as i64);
                    him + her
                }
                _ => crate::region::price(cst.1 as i64) as i32,
            };
            admission |= ticket;
            // Paid here: the door does not charge it again today either.
            if let (true, Some(e), Some(d)) = (ticket, ext.as_mut(), day) {
                e["entries"][cst.0] = json!(d);
                if let Some(k) = &her_key { e["entries"][k.as_str()] = json!(d); }
            }
        }
        add(&mut feed, cst.3, cst.4);
    }
    // What the activities table says it does to her (activities.toml feed: jogging tires her).
    if let Some(t) = r.get("table_feed").and_then(Value::as_object) {
        for (k, v) in t {
            add(&mut feed, k, v.as_f64().unwrap_or(0.0) as f32);
        }
    }
    if feed.is_empty() {
        if kind == "photo" {
            add(&mut feed, "fun", 8.0);
        } else {
            add(&mut feed, "social", 10.0);
        }
    }
    for v in feed.values_mut() {
        *v = json!(v.as_f64().unwrap_or(0.0) as f32 / (1 + again) as f32);
    }
    let mut fx = Effects::default();
    let mut payer = String::new();
    // The same, as she remembers it: "你请客" in her memory was read as her own treat ("I paid for the fish too").
    let mut payer_her = String::new();
    let mut treat_kept = false;
    if let Some(mut rel) = rel_of(r.get("relation"))? {
        let before = rel.clone();
        if price > 0 {
            let (lean, insist) = {
                let (mut l, mut i) = checkout_lean(&p, rel.cash, price, rel.treat_balance, &rel.stage);
                if rel.cash >= 0 && rel.cash < price as i64 && l == "she_pays" {
                    l = "player_pays";
                    i = i.min(0.3);
                }
                if b(r, "promise") && rel.cash >= price as i64 {
                    l = "she_pays";
                    i = 1.0;
                }
                // What they settled when they set off ("门票各付各的", "我请"): the AI's reading of it.
                if let Some(o) = agreed(r) {
                    if o != "player_pays" || n(r, "player_cash") >= price as f64 {
                        l = o;
                        i = 1.0;
                    }
                }
                (l, i)
            };
            let why = crate::tr::m("shop.activity_with_her", &[("name", crate::tr::a(&(s(r, "name_her")))), ("bought", crate::tr::a(&(if bought.is_empty() { String::new() } else { crate::tr::m("shop.colon_items", &[("bought", crate::tr::a(&bought))]) })))]);
            let his = n(r, "player_cash") as i64;
            let price64 = price as i64;
            if lean == "she_pays" && rng.frand() < insist && rel.cash >= price64 {
                rel.cash -= price64;
                rel.treat_balance -= 1;
                payer = crate::tr::t("shop.she_treats").into();
                payer_her = crate::tr::t("shop.her_view_she_treats").into();
                treat_kept = true;
            } else if let Some((mine, hers)) = (lean == "split")
                // Only tickets in the bill: each pays their own. His was bought at the door and hers came due at the tank;
                // "各付各的" took half of hers from him too (R6-131).
                .then(|| if tickets.0 + tickets.1 == price64 { tickets } else { (price64 - price64 / 2, price64 / 2) })
                .filter(|&(mine, hers)| rng.frand() < insist && rel.cash >= hers && his >= mine)
            {
                rel.cash -= hers;
                fx.cash(-mine, "treat", &crate::tr::m("shop.split_half_label", &[("why", crate::tr::a(&why))]));
                payer = crate::tr::t("shop.split_half").into();
                payer_her = payer.clone();
            } else if his >= price64 {
                fx.cash(-price64, "treat", &crate::tr::m("shop.you_treat_label", &[("why", crate::tr::a(&why))]));
                rel.treat_balance += 1;
                payer = crate::tr::t("shop.you_treat").into();
                payer_her = crate::tr::t("shop.her_view_he_treats").into();
            } else if rel.funds() >= price64 {
                rel.pay(price64);
                payer = crate::tr::t("shop.short_she_paid").into();
                payer_her = crate::tr::t("shop.her_view_short_she_paid").into();
                rel.respect = (rel.respect - 2.0).max(0.0);
            } else {
                // Neither can pay it all: he pays what he has, she covers the rest on credit and thinks less of him.
                let mine = his.max(0);
                fx.cash(-mine, "treat", &crate::tr::m("shop.all_cash_label", &[("why", crate::tr::a(&why))]));
                rel.debt += price64 - mine;
                rel.respect = (rel.respect - 3.0).max(0.0);
                payer = crate::tr::t("shop.short_she_advanced").into();
                payer_her = crate::tr::t("shop.her_view_short_she_advanced").into();
            }
        }
        // Feelings: a little closer, less for the same thing again, and only for the part of it they really did (观察-17):
        // looking at the sky for one minute before the judge turned it into sitting down paid +13 like a whole outing.
        let share = done_share(r, kind, code, id);
        rel.add_liking(2.0 * share / (1 + again) as f32);
        rel.social = (rel.social + 5.0 * share / (1 + again) as f32).min(100.0);
        fx.relation(&rel, &before);
        let mut what = crate::tr::m("shop.with_him", &[("name", crate::tr::a(&name))]);
        // She remembers it as short as it was: not "we played a long time" after a minute.
        if share < 1.0 {
            what += &crate::tr::m("shop.only_minutes_suffix", &[("minutes", crate::tr::a(&(done_minutes(r))))]);
        }
        if !bought.is_empty() {
            what += &crate::tr::m("shop.you_ate_suffix", &[("bought", crate::tr::a(&bought))]);
        }
        if price > 0 {
            what += &crate::tr::m("shop.price_payer_paren", &[("price", crate::tr::a(&crate::tr::money(price))), ("payer", crate::tr::a(&payer_her))]);
        }
        fx.note_at(&rel.id, "activity", &what, place, (0.55 / (1 + again) as f32).clamp(0.15, 0.6));
    }
    // Said as long as it really went on: they sat 50 minutes, not the activity's 35 (elapsed: the minutes that went by).
    // Ended early (cut_short: the clock is not filled up to the activity's minutes, R6-1), only what went by: "about 50
    // minutes" at the snack shop after 27, and the clock said so (R6-6).
    let elapsed = r.get("elapsed").and_then(Value::as_f64).unwrap_or(0.0).round() as i32;
    let shown = if r.get("cut_short").and_then(Value::as_bool) == Some(true) { elapsed } else { minutes.max(elapsed) };
    let notice = crate::tr::m("shop.date_ended_summary", &[("name", crate::tr::a(&name)), ("minutes", crate::tr::a(&shown)), ("payment_note", crate::tr::a(&(if price > 0 { crate::tr::m("shop.price_payer_suffix", &[("price", crate::tr::a(&crate::tr::money(price))), ("payer", crate::tr::a(&payer))]) } else { String::new() })))]);
    // What it leaves (activities.toml yields: reading moves on, a drawing, a photo): Unreal asks the rule of each.
    let yields = r.get("table_yields").cloned().unwrap_or_else(|| json!([]));
    let mut out = json!({"minutes": minutes, "price": price, "payer": payer, "bought": bought, "feed": feed, "effects": fx.into_value(), "notice": notice, "treat_kept": treat_kept, "admission": admission, "yields": yields});
    if let Some(e) = ext { out["ext"] = e; }
    Ok(out)
}

/// Her errand buys something there within the budget and her wallet. Request: place, month, budget, cash, seed.
fn errand(c: &Catalog, r: &Value) -> Result<Value, String> {
    let cash = n(r, "cash") as i64;
    let budget = (n(r, "budget") as i32).max(crate::region::amount("goods", 20) as i32);
    let options: Vec<_> = c.items_at(s(r, "place"), n(r, "month") as i32).into_iter().filter(|i| {
        let p = i.price_of(&i.default_size());
        p <= budget && (cash < 0 || p as i64 <= cash)
    }).collect();
    if options.is_empty() {
        return Ok(json!({}));
    }
    let i = options[RandomStream::new(n(r, "seed") as i32).rand_range(0, options.len() as i32 - 1) as usize];
    Ok(json!({"item": i.id, "name": i.name, "price": i.price_of(&i.default_size())}))
}

/// Two friends met as planned: their bond (22 for a first meeting, else +2). Request: heat (or absent).
fn friends_met(r: &Value) -> Result<Value, String> {
    Ok(json!({"heat": match r.get("heat").and_then(Value::as_f64) { Some(h) => crate::social::bond_heat_add(h as f32, 2.0), None => 22.0 }}))
}

/// Jobs taken out of the catalogue, and where they were, for saves that still hold them (save_repair). hotel_pool: the
/// hotel on this map has no pool (its one pool anchor floated 195 cm over the 2F corridor), 2026-11-18.
const REMOVED_JOBS: [(&str, &str); 1] = [("hotel_pool", "hotel")];

/// A save's jobs against today's catalogue, as it is loaded: a held job no longer in it becomes another job at the same
/// place he does not hold yet (its rating goes with it), else it goes; a rating of a job that is gone goes. Never an
/// error: an old save loads. Request: jobs [id], ratings {id: n}. Answer: jobs, ratings, moved [[from, to or null]].
fn save_repair(c: &Catalog, r: &Value) -> Result<Value, String> {
    let held: Vec<String> = r.get("jobs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let mut ratings = r.get("ratings").and_then(Value::as_object).cloned().unwrap_or_default();
    let (mut jobs, mut moved) = (Vec::<String>::new(), Vec::new());
    for id in &held {
        if c.jobs.contains_key(id) {
            if !jobs.contains(id) {
                jobs.push(id.clone());
            }
            continue;
        }
        let place = REMOVED_JOBS.iter().find(|(j, _)| j == id).map(|(_, p)| *p);
        let alt = place.and_then(|p| c.jobs.iter().find(|(j, (at, _))| at == p && !held.contains(*j) && !jobs.contains(*j)).map(|(j, _)| j.clone()));
        let rating = ratings.remove(id);
        match alt {
            Some(a) => {
                if let Some(v) = rating {
                    ratings.entry(a.clone()).or_insert(v);
                }
                moved.push(json!([id, a]));
                jobs.push(a);
            }
            None => moved.push(json!([id, Value::Null])),
        }
    }
    ratings.retain(|id, _| c.jobs.contains_key(id));
    Ok(json!({"jobs": jobs, "ratings": ratings, "moved": moved}))
}

/// The manager (only a dialog box) decides on his application: his look and how he did here before; with nobody to
/// spare, no now and then. Request: look, rating, seed.
fn job_apply(r: &Value) -> Result<Value, String> {
    let rating = r.get("rating").and_then(Value::as_f64).unwrap_or(50.0) as f32;
    let chance = (0.2 + n(r, "look") as f32 / 125.0 + (rating - 50.0) / 200.0).clamp(0.1, 0.95);
    Ok(json!({"yes": RandomStream::new(n(r, "seed") as i32).frand() < chance}))
}

/// A shift ended. Request: wage, worked (minutes), early, chats, rating. Answer: pay, rating, fired.
fn shift_end(r: &Value) -> Result<Value, String> {
    let worked = n(r, "worked") as i64;
    let pay = n(r, "wage") as i64 * worked / 60;
    let rating = (n(r, "rating") as i32 + if b(r, "early") { -10 } else { 3 } - (n(r, "chats") as i32 - 3).max(0)).clamp(0, 100);
    Ok(json!({"pay": pay, "rating": rating, "fired": rating < 15}))
}

/// Back from the private room: she remembers it, closer. Request: relation, place.
fn intimacy_after(r: &Value) -> Result<Value, String> {
    let mut rel = rel_of(r.get("relation"))?.ok_or("missing_field: relation")?;
    let before = rel.clone();
    rel.add_liking(5.0);
    rel.attraction = (rel.attraction + 5.0).min(100.0);
    rel.dependency = (rel.dependency + 3.0).min(100.0);
    let mut fx = Effects::default();
    fx.note_at(&rel.id, "intimacy", crate::tr::t("shop.private_room_time"), s(r, "place"), 0.9);
    fx.relation(&rel, &before);
    Ok(json!({"effects": fx.into_value()}))
}

/// Who pays for what she ordered in conversation. Request: agreed (what the AI read they settled: "him" | "her" |
/// "split" | ""), promise (she promised to treat him), lean and insist (her own inclination), has_hers, has_his.
/// Answer: option (player_pays | split | she_pays | choice). Who offered what is the AI's reading, not words looked up.
pub fn chat_order_payer(r: &Value) -> Value {
    let lean = r.get("lean").and_then(Value::as_str).unwrap_or("player_pays");
    let insist = r.get("insist").and_then(Value::as_f64).unwrap_or(0.0);
    let promise = r.get("promise").and_then(Value::as_bool).unwrap_or(false);
    // What he buys to give her (his_gift: a book for her, not her own pick, nothing to eat): his, whatever they settled
    // for another bill ("the dango are on me" made her pay for the novel he gave her, R3-255b).
    if r.get("his_gift").and_then(Value::as_bool).unwrap_or(false) {
        return json!({"option": "player_pays"});
    }
    let option = match agreed(r) {
        // "her" is the girls paying for themselves (her treating him is her promise): with something of his on the
        // bill, each pays their own. 三月七 said "this one I pay myself" of her cream puff, and his douhua ordered next was
        // billed to her (R6-38).
        Some("she_pays") if !promise && r.get("has_his").and_then(Value::as_bool).unwrap_or(false) => "split",
        Some(o) => o,
        None if promise => "she_pays",
        None if lean == "she_pays" && insist > 0.6 => "choice",
        None if lean == "split" || lean == "she_pays" => lean,
        // She expects him to pay for what she ordered, but nothing was settled: his to decide (the checkout choice).
        None if r.get("has_hers").and_then(Value::as_bool).unwrap_or(false) => "choice",
        None => "player_pays",
    };
    // Her own wish to pay (nothing settled, no treat promised) pays hers, not his too: at the cafe 胡桃 paid for the Earl
    // Grey he ordered for himself at the group table (R6-108).
    let option = if option == "she_pays" && !promise && r.get("has_his").and_then(Value::as_bool).unwrap_or(false) { "split" } else { option };
    json!({"option": option})
}

/// What they settled about paying, as a checkout option: request "agreed" from the AI (her reply's payer, the judge's).
fn agreed(r: &Value) -> Option<&'static str> {
    match r.get("agreed").and_then(Value::as_str).unwrap_or("") {
        "him" => Some("player_pays"),
        "her" => Some("she_pays"),
        "split" => Some("split"),
        _ => None,
    }
}

/// The bill's choice ran out with no button pressed: what they settled decides; nothing settled, nobody treats anybody
/// when she only expected him to pay (each pays their own).
pub fn checkout_timeout(r: &Value) -> Value {
    let lean = r.get("lean").and_then(Value::as_str).unwrap_or("");
    let option = agreed(r).unwrap_or(if lean == "player_pays" || lean.is_empty() { "split" } else { lean });
    json!({"option": option})
}

/// Another dish while she still has one of its kind (a meal, a drink) in front of her or on its way: not a second one,
/// except when she is starving and it is a different dish ("one rice ball is not enough, an oden too", after a whole
/// shift on nothing). Request: has_like, same_dish (the very same one is there), for_her, satiety. Answer: order.
/// Food for her when she is already full is not ordered (she would leave it after a bite); a drink still is. What is on
/// the table (the part not eaten yet) and in the cart counts, then this dish; past 115 she could not finish it. Sweets go
/// to "another stomach": a dessert counts half, so two small cakes on a dessert date are fine after lunch.
/// Request: satiety, item {fill, category, drink}, coming [{fill, category, drink, left (0..1)}]. Answer: too_full.
fn order_too_full(r: &Value) -> Value {
    let weight = |d: &Value| {
        if d.get("drink").and_then(Value::as_bool).unwrap_or(false) {
            return 0.0;
        }
        let fill = d.get("fill").and_then(Value::as_f64).unwrap_or(0.0) * d.get("left").and_then(Value::as_f64).unwrap_or(1.0);
        if d.get("category").and_then(Value::as_str) == Some("dessert") { fill * 0.5 } else { fill }
    };
    let item = r.get("item").cloned().unwrap_or_default();
    if item.get("drink").and_then(Value::as_bool).unwrap_or(false) {
        return json!({"too_full": false});
    }
    let coming: f64 = r.get("coming").and_then(Value::as_array).map(|a| a.iter().map(weight).sum()).unwrap_or(0.0);
    let satiety = r.get("satiety").and_then(Value::as_f64).unwrap_or(0.0);
    // Food in her own stomach's terms (R3-269): satiety is 0..100 of it, a dish fills 100 / satiety_max of its own fill.
    let appetite = 100.0 / f64::from(crate::needs::satiety_max(r.get("profile").unwrap_or(&Value::Null)));
    // Her own pick (her_choice): she knows her stomach; only when she is full already (with what is coming) is it not
    // ordered. 胡桃 asked for curry omurice at seven in the evening (satiety 75) and it was quietly dropped (R6-12).
    // As the table eats it (OKStreetFullSatiety 92, then only what still fits under OVERFULL_SATIETY): 安可, at 99, ordered
    // a soup she then could not touch at all (R6-124).
    if r.get("her_choice").and_then(Value::as_bool) == Some(true) {
        let before = satiety + coming * appetite;
        return json!({"too_full": before >= 100.0 || (before >= FULL_SATIETY && before + weight(&item) * appetite > OVERFULL_SATIETY)});
    }
    json!({"too_full": satiety + (coming + weight(&item)) * appetite > OVERFULL_SATIETY})
}

/// How full she can get before a dish is too much (her stomach's 100 is full; a little more still goes in).
pub const OVERFULL_SATIETY: f64 = 115.0;
/// Where she stops eating at the table (OKStreetFullSatiety): past it only a dish whose rest fits under OVERFULL_SATIETY.
pub const FULL_SATIETY: f64 = 92.0;

fn order_second_dish(r: &Value) -> Value {
    let has_like = r.get("has_like").and_then(Value::as_bool).unwrap_or(false);
    let same = r.get("same_dish").and_then(Value::as_bool).unwrap_or(false);
    let starving = r.get("for_her").and_then(Value::as_bool).unwrap_or(false) && r.get("satiety").and_then(Value::as_f64).unwrap_or(100.0) < 40.0;
    // Most of the same dish gone: "one more" is one more, whoever it is for.
    let nearly_gone = r.get("nearly_gone").and_then(Value::as_bool).unwrap_or(false);
    json!({"order": !has_like || (starving && !same) || nearly_gone})
}

/// Her reply's give_money and the judge's he_lends about the same exchange: a loan the judge read is the loan, not a gift
/// as well ("I'll lend you fifty" paid twice); no loan read, the gift goes through; no verdict after 30 s, it goes
/// through as she said. Request: he_lends, give_pending (amount), verdict (the judge answered), waited (s).
/// Answer: action loan | give | wait | none.
fn money_handover(r: &Value) -> Value {
    let lends = r.get("he_lends").and_then(Value::as_f64).unwrap_or(0.0);
    let give = r.get("give_pending").and_then(Value::as_i64).unwrap_or(0);
    let verdict = r.get("verdict").and_then(Value::as_bool).unwrap_or(false);
    let waited = r.get("waited").and_then(Value::as_f64).unwrap_or(0.0);
    let action = if verdict && lends > 0.0 {
        "loan"
    } else if give > 0 && (verdict || waited > 30.0) {
        "give"
    } else if give > 0 {
        "wait"
    } else {
        "none"
    };
    json!({"action": action})
}

/// Admission when he walks into a place that charges it (the aquarium, the onsen): his ticket and, when she is with him,
/// hers; a student pays the student price. Who pays is what the two settled (payer: him, her, split; nothing said: he
/// does, he brought her). Once a day per place (ext.entries). He walked in for free before: nobody ever paid.
/// Passing by the door is not going in: only after minutes_inside (his minutes in it, in a row) reaches 2 is he asked;
/// before that the answer is wait (ask again next minute).
/// Request: place, day, ext, minutes_inside, him_student, relation (hers, when she is with him), her_student, payer.
/// Answer: ok (false: he cannot pay his part), wait, fee, his_pay, her_pay, notice, effects, ext.
/// The day's admission is kept per person: the place for him, "place|her id" for her.
fn entry_key(place: &str, relation: Option<&Value>) -> Option<String> {
    relation.and_then(|v| v.get("id")).and_then(Value::as_str).filter(|id| !id.is_empty()).map(|id| format!("{place}|{id}"))
}

/// Who has a student card: him (enrolled or on leave: the card is still his), her (enrolled), as the save keeps it.
fn students(r: &Value) -> (bool, bool) {
    let student = |dept: &str, status: &str| !dept.is_empty() && status != "none" && status != "expelled";
    let him = r.get("him_student").and_then(Value::as_bool).unwrap_or_else(|| student(r.get("him_dept").and_then(Value::as_str).unwrap_or(""), r.get("him_status").and_then(Value::as_str).unwrap_or("")));
    let her = r.get("her_student").and_then(Value::as_bool).unwrap_or_else(|| r.get("her_status").and_then(Value::as_str) == Some("enrolled"));
    (him, her)
}

fn entry_fee(c: &Catalog, r: &Value) -> Result<Value, String> {
    let place = r.get("place").and_then(Value::as_str).unwrap_or("");
    let mut ext = r.get("ext").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let day = r.get("day").and_then(Value::as_i64).unwrap_or(0);
    let none = |ext: Value| Ok(json!({"ok": true, "fee": 0, "his_pay": 0, "her_pay": 0, "notice": "", "effects": Effects::default().into_value(), "ext": ext}));
    let Some(p) = c.places.get(place).filter(|p| p.entry > 0) else { return none(ext) };
    // Whose ticket is still to buy today: his (the place) and hers (place|her id), each once.
    let her_key = entry_key(place, r.get("relation"));
    let in_today = |ext: &Value, key: &str| ext.get("entries").and_then(|e| e.get(key)).and_then(Value::as_i64) == Some(day);
    let (him_in, her_in) = (in_today(&ext, place), her_key.as_deref().map_or(true, |k| in_today(&ext, k)));
    if him_in && her_in {
        return none(ext);
    }
    if r.get("minutes_inside").and_then(Value::as_i64).unwrap_or(2) < 2 {
        return Ok(json!({"ok": true, "wait": true, "fee": 0, "his_pay": 0, "her_pay": 0, "notice": "", "effects": Effects::default().into_value(), "ext": ext}));
    }
    let price = |student: bool| crate::region::amount("price", if student && p.entry_student > 0 { p.entry_student } else { p.entry });
    // A student pays the student price.
    let (him_student, her_student) = students(r);
    let his_fee = if him_in { 0 } else { price(him_student) };
    let mut fx = Effects::default();
    let her = rel_of(r.get("relation"))?;
    let her_fee = if her_in { 0 } else { her.as_ref().map(|_| price(her_student)).unwrap_or(0) };
    let player_cash = r.get("player_cash").and_then(Value::as_i64).unwrap_or(i64::MAX);
    // What they settled ("门票各付各的", "我请") decides. Nobody said: she leans as at any shared checkout (checkout_lean,
    // the activities' rule): he treats unless she insists on her own ticket or both. It was always him (a proud
    // heroine met at the aquarium door never paid her own ticket).
    let settled = r.get("payer").and_then(Value::as_str).unwrap_or("");
    let payer = match (settled, her.as_ref()) {
        ("", Some(rel)) => {
            let total = (his_fee + her_fee) as i32;
            let (lean, insist) = checkout_lean(&profile(r.get("profile")), rel.cash, total, rel.treat_balance, &rel.stage);
            let roll = RandomStream::new(n(r, "seed") as i32).frand();
            if lean == "she_pays" && roll < insist && rel.cash >= total as i64 { "her" }
            else if lean == "split" && roll < insist && rel.cash >= her_fee as i64 { "split" }
            else { "" }
        }
        (s, _) => s,
    };
    let (mut his_pay, mut her_pay) = match payer {
        "her" => (0, his_fee + her_fee),
        "split" => (his_fee, her_fee),
        _ => (his_fee + her_fee, 0),
    };
    if let Some(mut rel) = her.clone() {
        // What she cannot pay of her part, he pays (she cannot stay outside).
        let can = rel.funds().max(0).min(her_pay);
        his_pay += her_pay - can;
        her_pay = can;
        if her_pay > 0 {
            let before = rel.clone();
            rel.pay(her_pay);
            fx.relation(&rel, &before);
        }
    }
    if his_pay > player_cash {
        return Ok(json!({"ok": false, "fee": his_fee + her_fee, "his_pay": his_pay, "her_pay": 0, "notice": crate::tr::m("shop.entry_no_money", &[("fee", crate::tr::a(&crate::tr::money(his_pay)))]), "effects": Effects::default().into_value(), "ext": ext}));
    }
    if his_pay > 0 {
        fx.cash(-his_pay, "entry", &crate::tr::t("shop.entry_ticket"));
    }
    ext["entries"][place] = json!(day);
    if let Some(k) = &her_key { ext["entries"][k.as_str()] = json!(day); }
    // Alone: just his ticket ("you pay 74, she pays 0" at the onsen with nobody there, re-sweep 2026-11-29).
    let notice = if her.is_none() {
        crate::tr::m("shop.entry_paid_alone", &[("fee", crate::tr::a(&crate::tr::money(his_fee)))])
    } else {
        crate::tr::m("shop.entry_paid", &[("fee", crate::tr::a(&crate::tr::money(his_fee + her_fee))), ("his_pay", crate::tr::a(&crate::tr::money(his_pay))), ("her_pay", crate::tr::a(&crate::tr::money(her_pay)))])
    };
    Ok(json!({"ok": true, "fee": his_fee + her_fee, "his_pay": his_pay, "her_pay": her_pay, "notice": notice, "effects": fx.into_value(), "ext": ext}))
}

// The activity that was going on when the game was saved (R2-03). The save only records it (saving does not change the
// game being played: an autosave or saving twice would end it early or pay it twice); the load decides once:
// - "resume": their table is there with her dishes, at that place: the meal goes on and counts from when it began;
//   `wait_minutes` for him to sit down with her again, then it is settled after all;
// - "settle": it ended where the save was, as if cut short there (activity_end, the same entry and notice);
// - "drop": nothing to settle (no girl, a start after the save, or a save older than half a day).
// Pure: the same record answers the same each time it is loaded, so each load settles it exactly once.
fn activity_on_load(r: &Value) -> Value {
    let run = r.get("running").cloned().unwrap_or(Value::Null);
    let (her, start, now) = (s(&run, "her"), n(&run, "start") as i64, n(r, "now") as i64);
    if s(&run, "id").is_empty() || her.is_empty() || start < 0 || start > now || now - start > 720 {
        return json!({"action": if run.is_null() { "none" } else { "drop" }});
    }
    let table_here = s(r, "table_her") == her && !s(&run, "place").is_empty() && s(r, "table_place") == s(&run, "place");
    if table_here {
        return json!({"action": "resume", "start": start, "wait_minutes": 15});
    }
    json!({"action": "settle", "start": start, "elapsed": now - start})
}

pub fn eval(c: &Catalog, kind: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(match kind {
        "entry_fee" => entry_fee(c, r),
        "order_second_dish" => Ok(order_second_dish(r)),
        "order_too_full" => Ok(order_too_full(r)),
        "money_handover" => Ok(money_handover(r)),
        "checkout_timeout" => Ok(checkout_timeout(r)),
        "checkout_lean" => lean(r),
        "chat_order_payer" => Ok(chat_order_payer(r)),
        "checkout" => checkout(c, r),
        "gift_offer" => gift_offer(c, r),
        "gift_settle" => gift_settle(c, r),
        "loan_offer" => loan_offer(r),
        "loan_settle" => loan_settle(r),
        "give_money_settle" => give_money_settle(r),
        "return_money_settle" => return_money_settle(r),
        "activity_end" => activity_end(c, r),
        "activity_on_load" => Ok(activity_on_load(r)),
        // How long it takes (game minutes): a solo activity (praying, watching the fish) ends on its own after this.
        "activity_minutes" => Ok(json!({"minutes": r.get("table_minutes").and_then(Value::as_i64).map(|m| m as i32).unwrap_or_else(|| activity_minutes(s(r, "id"), s(r, "kind"), n(r, "code") as i32))})),
        "errand" => errand(c, r),
        "friends_met" => friends_met(r),
        "job_apply" => job_apply(r),
        "save_repair" => save_repair(c, r),
        "shift_end" => shift_end(r),
        "intimacy_after" => intimacy_after(r),
        _ => return None,
    })
}





#[cfg(test)]
mod tests {


    use super::*;

    // R2-03: an activity going on at the save is settled by the load, once per load; saving changes nothing.
    #[test]
    fn a_running_activity_is_settled_once_by_each_load() {
        let rec = json!({"id": "park_sky", "kind": "solo", "her": "lan", "place": "park", "start": 1200});
        let load = json!({"running": rec, "now": 1213});
        // Loading the same save twice: each load answers one settlement for the 13 minutes, the same both times.
        let (a, b) = (activity_on_load(&load), activity_on_load(&load));
        assert_eq!(a["action"], "settle");
        assert_eq!(a["elapsed"], 13);
        assert_eq!(a, b, "the second load of the same save settles it the same once, not twice or never");
        // Saved and played on without loading: the rule is never asked, the normal end settles it; with no record a
        // load has nothing to settle.
        assert_eq!(activity_on_load(&json!({"now": 1300}))["action"], "none");
        // Their table there with her dishes: the meal goes on from when it began.
        let meal = json!({"running": {"id": "meal", "kind": "pair", "her": "lan", "place": "fastfood", "start": 1100}, "now": 1130,
            "table_her": "lan", "table_place": "fastfood"});
        assert_eq!(activity_on_load(&meal)["action"], "resume");
        assert_eq!(activity_on_load(&meal)["start"], 1100);
        // A table somewhere else, or someone else's: settled.
        let other = json!({"running": {"id": "meal", "kind": "pair", "her": "lan", "place": "fastfood", "start": 1100}, "now": 1130,
            "table_her": "lan", "table_place": "cafe"});
        assert_eq!(activity_on_load(&other)["action"], "settle");
        // Nothing sensible to settle.
        assert_eq!(activity_on_load(&json!({"running": {"id": "x", "her": "lan", "start": 1300}, "now": 1200}))["action"], "drop");
        assert_eq!(activity_on_load(&json!({"running": {"id": "x", "her": "lan", "start": 100}, "now": 1200}))["action"], "drop");
        assert_eq!(activity_on_load(&json!({"running": {"id": "x", "her": "", "start": 1190}, "now": 1200}))["action"], "drop");
    }
    #[test]
    fn two_desserts_fit_but_a_third_meal_does_not() {
        let cake = json!({"fill": 15, "category": "dessert"});
        assert_eq!(order_too_full(&json!({"satiety": 86, "item": cake, "coming": [cake]}))["too_full"], false, "a second cake at 86");
        let bowl = json!({"fill": 30, "category": "meal"});
        assert_eq!(order_too_full(&json!({"satiety": 86, "item": bowl}))["too_full"], true);
        assert_eq!(order_too_full(&json!({"satiety": 110, "item": {"fill": 0, "drink": true}}))["too_full"], false, "a drink still");
        assert_eq!(order_too_full(&json!({"satiety": 60, "item": bowl, "coming": [{"fill": 40, "left": 0.5}]}))["too_full"], false);
    // Her stomach (R3-269): the bowl that is too much at 86 for an ordinary appetite goes in for a big eater (200), and a
    // small one (60) is full sooner.
    assert_eq!(order_too_full(&json!({"satiety": 86, "item": bowl, "profile": {"satiety_max": 200}}))["too_full"], false);
    assert_eq!(order_too_full(&json!({"satiety": 70, "item": bowl, "profile": {"satiety_max": 60}}))["too_full"], true);
    assert_eq!(order_too_full(&json!({"satiety": 70, "item": bowl}))["too_full"], false, "the same bowl at 70, ordinary");
    // Her own pick stands unless she is full already (R6-12); ordered for her by him, the stomach rule above.
    let omurice = json!({"fill": 45, "category": "meal"});
    assert_eq!(order_too_full(&json!({"satiety": 75, "item": omurice, "her_choice": true}))["too_full"], false);
    assert_eq!(order_too_full(&json!({"satiety": 75, "item": omurice}))["too_full"], true);
    assert_eq!(order_too_full(&json!({"satiety": 70, "item": omurice, "her_choice": true, "coming": [omurice]}))["too_full"], true, "a second omurice coming");
    // Past where the table stops her (92), only what she could still eat (R6-124): a soup at 99 is not; a bite at 95 is.
    let soup = json!({"fill": 20, "category": "light"});
    assert_eq!(order_too_full(&json!({"satiety": 99, "item": soup, "her_choice": true}))["too_full"], true);
    assert_eq!(order_too_full(&json!({"satiety": 95, "item": {"fill": 10, "category": "light"}, "her_choice": true}))["too_full"], false);
    }

    #[test]
    fn admission_once_a_day_and_the_student_price() {
        let mut c = Catalog::default();
        c.places.insert("aquarium".into(), crate::catalog::Place { entry: 96, entry_student: 74, ..Default::default() });
        let r = json!({"place": "aquarium", "day": 5, "him_student": true, "relation": {"id": "a", "cash": 500}, "her_student": true, "player_cash": 1000, "payer": "him"});
        let v = entry_fee(&c, &r).unwrap();
        assert_eq!((v["fee"].as_i64(), v["his_pay"].as_i64()), (Some(148), Some(148)), "he treats her (\"我请\"): both tickets");
        let again = entry_fee(&c, &json!({"place": "aquarium", "day": 5, "ext": v["ext"], "him_student": true})).unwrap();
        assert_eq!(again["fee"], 0, "the same day again: already paid");
        let split = entry_fee(&c, &json!({"place": "aquarium", "day": 6, "him_student": false, "relation": {"id": "a", "cash": 500}, "payer": "split"})).unwrap();
        assert_eq!((split["his_pay"].as_i64(), split["her_pay"].as_i64()), (Some(96), Some(96)));
        assert_eq!(entry_fee(&c, &json!({"place": "aquarium", "day": 7, "player_cash": 10})).unwrap()["ok"], false);
        assert_eq!(entry_fee(&c, &json!({"place": "park", "day": 7})).unwrap()["fee"], 0);
        let passing = entry_fee(&c, &json!({"place": "aquarium", "day": 8, "minutes_inside": 0})).unwrap();
        assert_eq!((passing["wait"].as_bool(), passing["fee"].as_i64()), (Some(true), Some(0)), "walking past the door");
    }
    #[test]
    fn admission_nobody_settled_follows_her_checkout_lean() {
        // Met at the door, nobody said who pays: a proud girl who does not expect a treat pays her own (or both) at
        // times; one who expects to be treated never does. A settled payer always wins.
        let mut c = Catalog::default();
        c.places.insert("aquarium".into(), crate::catalog::Place { entry: 96, entry_student: 74, ..Default::default() });
        let fee = |profile: Value, seed: i32, payer: &str| {
            entry_fee(&c, &json!({"place": "aquarium", "day": 5, "him_student": true, "her_student": true, "player_cash": 1000, "seed": seed,
                "payer": payer, "relation": {"id": "a", "cash": 500, "stage": "friend"}, "profile": profile})).unwrap()
        };
        let proud = json!({"money": {"treat_pride": 100, "expects_treat": 0, "reciprocity": 100}});
        let expects = json!({"money": {"treat_pride": 0, "expects_treat": 100, "reciprocity": 0}});
        assert!((0..40).any(|seed| fee(proud.clone(), seed, "")["her_pay"].as_i64().unwrap_or(0) > 0), "a proud girl pays her ticket at times");
        assert!((0..40).all(|seed| fee(expects.clone(), seed, "")["his_pay"].as_i64() == Some(148)), "one who expects a treat is treated");
        assert!((0..40).all(|seed| fee(proud.clone(), seed, "him")["his_pay"].as_i64() == Some(148)), "\"我请\" settled: his");
    }
    #[test]
    fn a_second_dish_only_when_starving_and_different() {
        assert_eq!(order_second_dish(&json!({"has_like": false}))["order"], true);
        assert_eq!(order_second_dish(&json!({"has_like": true, "for_her": true, "satiety": 80.0}))["order"], false);
        assert_eq!(order_second_dish(&json!({"has_like": true, "for_her": true, "satiety": 20.0}))["order"], true);
        assert_eq!(order_second_dish(&json!({"has_like": true, "same_dish": true, "for_her": true, "satiety": 20.0}))["order"], false);
        assert_eq!(order_second_dish(&json!({"has_like": true, "same_dish": true, "nearly_gone": true}))["order"], true);
    }

    /// 12-01 playthrough: his shirt (catalog giftable:false) went to her through the bag's "送她" and gave +25.
    #[test]
    fn what_is_not_a_gift_cannot_be_given() {
        let c = Tuning::builtin().catalog;
        let rel = json!({"id": "a", "stage": "lover", "favor": 50});
        for id in ["dept_men_shirt", "men_cloth_shirt", "bk_textbook", "shrine_fortune"] {
            assert!(!c.find(id).unwrap().giftable, "{id} is giftable:false in the catalogue");
            let v = gift_offer(&c, &json!({"item": id, "relation": rel, "profile": {}})).unwrap();
            assert_eq!(v["giftable"], false, "{id} offered as a gift: {v}");
            assert!(v.get("score").is_none() && v.get("lean").is_none(), "{id}: no lean to answer: {v}");
            let why = v["why"].as_str().unwrap();
            assert!(!why.is_empty() && !why.starts_with("shop."), "{id}: the reason has its text: {why}");
        }
        let v = gift_offer(&c, &json!({"item": "bk_popsci_stars", "relation": rel, "profile": {}})).unwrap();
        assert_eq!((v["giftable"].as_bool(), v["lean"].is_string()), (Some(true), true), "a real gift still has her lean: {v}");
    }

    /// Her gift tastes missing from the request is said ("warn", logged by Unreal), not scored as liking nothing in silence.
    #[test]
    fn a_gift_scored_without_her_tastes_says_so() {
        let c = Tuning::builtin().catalog;
        let rel = json!({"id": "a", "stage": "lover", "favor": 50});
        for profile in [json!({}), json!({"tastes": {"likes": ["dk_pearl_milk"]}})] {
            let v = gift_offer(&c, &json!({"item": "bk_popsci_stars", "relation": rel, "profile": profile})).unwrap();
            assert!(v["warn"].as_str().is_some_and(|w| w.contains("gift")), "{profile}: no word of the missing tastes: {v}");
        }
        let v = gift_offer(&c, &json!({"item": "bk_popsci_stars", "relation": rel, "profile": {"tastes": {"gift_likes": ["popsci"]}}})).unwrap();
        assert!(v.get("warn").is_none(), "her tastes are there: {v}");
    }

    /// Favor builds slowly: one gift that suits her exactly (score 1, the first of the day) is at most +9 to a lover. The
    /// fixed 2 liking of before (+11 alone) gave his shirt +25 (12-01 playthrough).
    #[test]
    fn one_gift_is_not_a_leap() {
        let c = Tuning::builtin().catalog;
        let gain = |stage: &str, score: f64| {
            let rel = json!({"id": "a", "stage": stage, "favor": 100, "day": 1});
            let v = gift_settle(&c, &json!({"item": "bk_popsci_stars", "option": "accept", "score": score, "relation": rel})).unwrap();
            v["effects"].as_array().unwrap().iter().find(|e| e["op"] == "relation").unwrap()["set"]["favor"].as_f64().unwrap() - 100.0
        };
        let (best, plain) = (gain("lover", 1.0), gain("lover", 0.3));
        assert!(best <= 9.0, "a lover's best gift is +{best:.1}, over 9");
        assert!(best > 2.0 * plain, "how well it suits her decides: {best:.1} against {plain:.1}");
        assert!(gain("friend", 0.7) < 10.0, "a well chosen gift to a friend is single digits: {:.1}", gain("friend", 0.7));
        // The table in Docs/STREET_ERRORS.md (2026-12-02), from her real profile and the real catalogue.
        let prof = |id: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(format!("../../Content/IndependentResources/StreetSocialData/Profiles/apng-{id}.json")).unwrap()).unwrap() };
        let yuuka = "a282c751ee7ca974c1624c4aa559fbf825e00102bc4c86e39d7f222f63268f9c";
        for (who, item) in [(yuuka, "cv_choco"), (yuuka, "bk_popsci_stars"), ("5ffa1374a7341d07a427c45d0d6f8e0f14e24c94982f94690db8e327597bffd4", "dept_small_bear"),
            (yuuka, "dept_skirt"), ("91e6c5c55f77add610edd982472f7a857d0b61fe97eb93d41039fb21d0b969ba", "dept_perfume")] {
            let mut line = format!("{} {item:16}", &who[..4]);
            for stage in ["stranger", "friend", "lover"] {
                let rel = json!({"id": "a", "stage": stage, "favor": if stage == "stranger" { 30 } else { 100 }, "day": 1});
                let o = gift_offer(&c, &json!({"item": item, "relation": rel, "profile": prof(who)})).unwrap();
                let s = o["score"].as_f64().unwrap();
                let v = gift_settle(&c, &json!({"item": item, "option": o["lean"], "score": s, "relation": rel})).unwrap();
                let d = v["effects"].as_array().unwrap().iter().find(|e| e["op"] == "relation").map(|e| e["set"]["favor"].as_f64().unwrap() - rel["favor"].as_f64().unwrap()).unwrap_or(0.0);
                if stage == "lover" {
                    assert!(d <= 9.0, "{item} to a lover +{d:.1}");
                }
                line += &format!(" | {stage} s={s:.2} +{d:.1}");
            }
            println!("{line}");
        }
    }

    #[test]
    fn a_second_gift_the_same_day_counts_for_less() {
        let mut c = Catalog::default();
        c.items.push(crate::catalog::Item { id: "choc".into(), name: "choc".into(), price: [(String::new(), 5)].into_iter().collect(), ..Default::default() });
        let give = |rel: Value| gift_settle(&c, &json!({"item": "choc", "option": "accept", "score": 0.3, "relation": rel})).unwrap();
        let set = |v: &Value| v["effects"].as_array().unwrap().iter().find(|e| e["op"] == "relation").unwrap()["set"].clone();
        let base = json!({"id": "a", "stage": "lover", "favor": 58.6, "day": 7});
        assert_eq!(give(base.clone())["reaction"]["gesture"], "happy", "a gift taken is not only a notice (bug list 12)");
        let first = set(&give(base.clone()));
        let once = first["favor"].as_f64().unwrap() - 58.6;
        let mut after = base.clone();
        after["favor"] = first["favor"].clone();
        assert!(first.get("cooldowns").is_none(), "her talk cooldowns are not touched");
        after["flags"] = first["flags"].clone();
        let twice = set(&give(after.clone()))["favor"].as_f64().unwrap() - first["favor"].as_f64().unwrap();
        assert!((twice - once / 2.0).abs() < 0.01, "second of the day half: {once} then {twice}");
        after["day"] = json!(8);
        let next_day = set(&give(after))["favor"].as_f64().unwrap() - first["favor"].as_f64().unwrap();
        assert!((next_day - once).abs() < 0.01, "a new day counts in full again: {next_day}");
    }

    #[test]
    fn a_loan_the_judge_read_is_not_also_a_gift() {
        assert_eq!(money_handover(&json!({"he_lends": 50, "give_pending": 50, "verdict": true}))["action"], "loan");
        assert_eq!(money_handover(&json!({"he_lends": 0, "give_pending": 50, "verdict": true}))["action"], "give");
        assert_eq!(money_handover(&json!({"give_pending": 50, "waited": 5.0}))["action"], "wait");
        assert_eq!(money_handover(&json!({"give_pending": 50, "waited": 31.0}))["action"], "give");
    }


    #[test]
    fn short_for_her_week_she_takes_a_loan_she_asked_for() {
        let r = json!({"amount": 50, "relation": {"id": "a", "cash": 73, "trust": 60.0}, "profile": {"money": {"spending_style": "normal"}}});
        assert_eq!(loan_offer(&r).unwrap()["lean"], "accept");
        let rich = json!({"amount": 50, "relation": {"id": "a", "cash": 900, "trust": 60.0}, "profile": {"money": {"spending_style": "normal"}}});
        assert_eq!(loan_offer(&rich).unwrap()["lean"], "decline");
    }
    use crate::tuning::Tuning;

    fn rel(v: Value) -> Value {
        let mut o = json!({"id": "a"});
        for (k, x) in v.as_object().unwrap() {
            o[k] = x.clone();
        }
        o
    }

    #[test]
    fn given_money_is_hers() {
        let v = give_money_settle(&json!({"amount": 7, "relation": rel(json!({"cash": 195})), "name": "惠惠"})).unwrap();
        let fx = v["effects"].as_array().unwrap();
        assert!(fx.iter().any(|e| e["op"] == "cash" && e["amount"].as_i64() == Some(-7)), "{fx:?}");
        assert!(!fx.iter().any(|e| e["op"] == "post"), "not a loan");
        assert!(give_money_settle(&json!({"amount": 0, "relation": rel(json!({}))})).is_err());
    }
    #[test]
    fn returned_money_goes_back() {
        let v = return_money_settle(&json!({"amount": 17, "relation": rel(json!({"cash": 10})), "name": "胡桃"})).unwrap();
        let fx = v["effects"].as_array().unwrap();
        assert!(fx.iter().any(|e| e["op"] == "cash" && e["amount"].as_i64() == Some(10)), "only what she has: {fx:?}");
        assert!(return_money_settle(&json!({"amount": 5, "relation": rel(json!({"cash": 0}))})).is_err());
    }
    #[test]
    fn who_pays() {
        let c = Tuning::builtin().catalog;
        let item = c.items.iter().find(|i| i.consumable).unwrap().clone();
        let price = item.price_of(&item.default_size());
        let cart = json!([{"item": item.id, "for_her": true}, {"item": item.id}]);
        let v = checkout(&c, &json!({"option": "split", "cart": cart, "player_cash": 10000, "relation": rel(json!({"cash": 1000})), "profile": {}})).unwrap();
        assert_eq!((v["player_pays"].as_i64(), v["her_pays"].as_i64()), (Some(price as i64), Some(price as i64)));
        let v = checkout(&c, &json!({"option": "she_pays", "cart": cart, "player_cash": 10000, "relation": rel(json!({"cash": 1})), "profile": {}})).unwrap();
        assert_eq!(v["advanced"].as_i64(), Some(2 * price as i64), "he fronts it");
        assert!(v["effects"].as_array().unwrap().iter().any(|e| e["op"] == "post" && e["account"] == "lent"));
        let v = checkout(&c, &json!({"option": "player_pays", "cart": cart, "player_cash": 0, "relation": null})).unwrap();
        assert_eq!(v["card"], true);
        // At a group table another girl's dishes, settled as hers: split means she pays them.
        let group = json!([{"item": item.id, "girl": "g2"}]);
        let v = checkout(&c, &json!({"option": "split", "cart": group, "player_cash": 10000, "relation": rel(json!({"cash": 1000})), "profile": {}, "as_girl": "g2"})).unwrap();
        assert_eq!((v["player_pays"].as_i64(), v["her_pays"].as_i64()), (Some(0), Some(price as i64)));
        let v = checkout(&c, &json!({"option": "split", "cart": group, "player_cash": 10000, "relation": rel(json!({"cash": 1000})), "profile": {}})).unwrap();
        assert_eq!(v["player_pays"].as_i64(), Some(price as i64), "without as_girl another girl's dish is his to pay");
    }

    #[test]
    fn her_own_share_is_not_her_treat() {
        // Paying only for her own cocoa is not the treat she promised: 三月七's "this time I pay" still had him pay his
        // latte and scone, and the treat counted as kept (R6-96).
        let c = Tuning::builtin().catalog;
        let cart = json!([{"item": "shrine_fortune"}, {"item": "shrine_fortune", "for_her": true}]);
        let split = checkout(&c, &json!({"option": "split", "cart": cart, "player_cash": 100, "relation": rel(json!({"cash": 1000})), "profile": {}, "seed": 3})).unwrap();
        assert_eq!(split["treat_kept"], false, "{split}");
        let hers = checkout(&c, &json!({"option": "she_pays", "cart": cart, "player_cash": 100, "relation": rel(json!({"cash": 1000})), "profile": {}, "seed": 3})).unwrap();
        assert_eq!(hers["treat_kept"], true, "{hers}");
    }

    #[test]
    fn fortune_slips_are_read() {
        let c = Tuning::builtin().catalog;
        let cart = json!([{"item": "shrine_fortune"}, {"item": "shrine_fortune", "for_her": true}]);
        let v = checkout(&c, &json!({"option": "she_pays", "cart": cart, "player_cash": 100, "relation": rel(json!({"cash": 1000})), "profile": {}, "seed": 3})).unwrap();
        let (him, you) = (crate::tr::t("shop.fortune_him"), crate::tr::t("shop.fortune_you"));
        let tell = v["tell_her"].as_str().unwrap();
        assert!(tell.contains(him) && tell.contains(you), "both slips told to her: {tell}");
        // Shown to him, "you" being him: her slip is hers, none is "his" (R6-89).
        let shown = v["notice"].as_str().unwrap();
        let slip = |who: &'static str| crate::tr::m("shop.fortune_slip", &[("who", crate::tr::a(crate::tr::t(who))), ("luck", crate::tr::a("\u{1}"))]).split('\u{1}').next().unwrap().to_string();
        assert!(shown.contains(&slip("shop.fortune_her")) && shown.contains(&slip("shop.fortune_you")), "{shown}");
        assert!(!shown.contains(&slip("shop.fortune_him")), "{shown}");
    }

    #[test]
    fn activity_favor_follows_the_minutes_done() {
        // 观察-17: looking at the sky (solo, 20 minutes) for one minute before the judge swapped it for sitting down paid
        // the whole outing's +13. Only the part they did counts; no floor; a normal end fills the clock, so all of it.
        let c = Tuning::builtin().catalog;
        let end = |extra: Value| {
            let mut r = json!({"id": "park_sky", "kind": "solo", "name": "看天空", "player_cash": 1000, "relation": rel(json!({"stage": "friend", "favor": 10.0, "social": 20.0})), "profile": {}, "seed": 1});
            r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            let v = activity_end(&c, &r).unwrap();
            let set = v["effects"].as_array().unwrap().iter().find(|e| e["op"] == "relation").map(|e| e["set"].clone()).unwrap_or(json!({}));
            let gain = set["favor"].as_f64().map(|f| f - 10.0).unwrap_or(0.0);
            let social = set["social"].as_f64().map(|s| s - 20.0).unwrap_or(0.0);
            let memory = v["effects"].as_array().unwrap().iter().find(|e| e["op"] == "note").map(|e| e["detail"].as_str().unwrap().to_string()).unwrap_or_default();
            (gain, social, memory)
        };
        let short = |m: i32| crate::tr::m("shop.only_minutes_suffix", &[("minutes", crate::tr::a(&m))]);
        let (full, full_social, full_memory) = end(json!({"elapsed": 3}));
        assert!(full > 0.5, "a normal end (clock filled up) pays all of it: {full}");
        assert!(!full_memory.contains(&short(3)), "{full_memory}");
        // One minute of twenty: a twentieth, social too, and she remembers it was over after a minute.
        let (one, one_social, one_memory) = end(json!({"elapsed": 1, "cut_short": true}));
        assert!((one - full / 20.0).abs() < 1e-3, "{one} vs {full}");
        assert!((one_social - full_social / 20.0).abs() < 1e-3, "{one_social} vs {full_social}");
        assert!(one_memory.contains(&short(1)), "{one_memory}");
        // The negative: the old rule paid the whole of it for the minute.
        assert!(one < full / 10.0, "a minute must not pay like the whole outing: {one} vs {full}");
        let (half, _, _) = end(json!({"elapsed": 10, "cut_short": true}));
        assert!((half - full / 2.0).abs() < 1e-3, "{half} vs {full}");
        // Longer than its length: no more than all of it.
        let (over, _, over_memory) = end(json!({"elapsed": 45, "cut_short": true}));
        assert!((over - full).abs() < 1e-3 && !over_memory.contains(&short(45)), "{over} vs {full}, {over_memory}");
        // The same again today: the half-again discount on top of the share.
        let (again, _, _) = end(json!({"elapsed": 10, "cut_short": true, "again": 1}));
        assert!((again - full / 4.0).abs() < 1e-3, "{again} vs {full}");
        // She had to leave at once (cut short by her): nothing for nothing, and nothing taken off either.
        let (left, left_social, _) = end(json!({"elapsed": 0, "cut_short": true}));
        assert!(left.abs() < 1e-6 && left_social.abs() < 1e-6, "{left} {left_social}");
        // Swapped for another one: the first pays its minute, the next its own length, nothing of his time eaten.
        let (sky, _, _) = end(json!({"elapsed": 1, "cut_short": true}));
        let mut seat = json!({"id": "sit_talk", "kind": "", "name": "坐下聊天", "player_cash": 1000, "relation": rel(json!({"stage": "friend", "favor": 10.0, "social": 20.0})), "profile": {}, "seed": 1, "elapsed": 30});
        let seat_gain = activity_end(&c, &seat).unwrap()["effects"].as_array().unwrap().iter().find(|e| e["op"] == "relation").unwrap()["set"]["favor"].as_f64().unwrap() - 10.0;
        assert!((sky - full / 20.0).abs() < 1e-3 && (seat_gain - full).abs() < 1e-3, "{sky} {seat_gain} {full}");
        seat["cut_short"] = json!(true);
        seat["elapsed"] = json!(15);
        let seat_half = activity_end(&c, &seat).unwrap()["effects"].as_array().unwrap().iter().find(|e| e["op"] == "relation").unwrap()["set"]["favor"].as_f64().unwrap() - 10.0;
        assert!((seat_half - full / 2.0).abs() < 1e-3, "sit_talk is 30 minutes: {seat_half} vs {full}");
    }

    #[test]
    fn activities_and_shifts() {
        assert_eq!(activity_minutes("onsen_a", "facility", 0), 60);
        assert_eq!(activity_minutes("x", "pair", 5), 50);
        let c = Tuning::builtin().catalog;
        let v = activity_end(&c, &json!({"id": "onsen", "kind": "facility", "name": "泡湯", "again": 1, "player_cash": 1000, "relation": rel(json!({"cash": 0, "affection": 10})), "profile": {}, "seed": 1})).unwrap();
        // Two onsen tickets at the door's price (entry 74 each, no student price there).
        assert_eq!((v["price"].as_i64(), v["payer"].as_str()), (Some(148), Some("你請客")));
        assert_eq!(v["feed"]["hygiene"], 15.0, "half again the same day");
        assert_eq!(v["admission"], true);
        // Its length as it went: the activity's minutes unless it ran longer; cut short, only what went by (R6-6).
        let mins = |extra: Value| {
            let mut r = json!({"id": "snack_sweets", "kind": "pair", "code": 5, "name": "甜點", "player_cash": 1000, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1, "elapsed": 27});
            r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            activity_end(&c, &r).unwrap()["notice"].as_str().unwrap().to_string()
        };
        assert!(mins(json!({})).contains("50"), "{}", mins(json!({})));
        assert!(mins(json!({"cut_short": true})).contains("27"), "{}", mins(json!({"cut_short": true})));
        // A machine drink: the fee once, nothing more when the drink was already settled at the machine (R3-240).
        let machine = activity_end(&c, &json!({"id": "vending_girls_dorm", "kind": "solo", "name": "售貨機", "player_cash": 1000, "relation": rel(json!({"cash": 50})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!(machine["price"].as_i64(), Some(6));
        // The arcade's machines take coins for each play; the fun is the activities table's, once.
        let claw = activity_end(&c, &json!({"id": "arcade_claw", "kind": "solo", "name": "夾娃娃", "player_cash": 1000, "relation": rel(json!({"cash": 50})), "profile": {}, "seed": 1, "table_feed": {"fun": 12}})).unwrap();
        assert_eq!((claw["price"].as_i64(), claw["feed"]["fun"].as_f64()), (Some(6), Some(12.0)));
        let settled = activity_end(&c, &json!({"id": "vending_girls_dorm", "kind": "solo", "name": "售貨機", "bought_at_counter": true, "player_cash": 1000, "relation": rel(json!({"cash": 50})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!(settled["price"].as_i64(), Some(0));
        assert_eq!(settled["feed"]["satiety"], 5.0, "she still had the drink");
        // The private room's set dinner, when they ordered at the counter instead (R4-7: soup paid, then ¥160 more).
        let room = activity_end(&c, &json!({"id": "restaurant_room", "kind": "facility", "name": "包廂", "player_cash": 1000, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!(room["price"].as_i64(), Some(160));
        let ordered = activity_end(&c, &json!({"id": "restaurant_room", "kind": "facility", "name": "包廂", "bought_at_counter": true, "player_cash": 1000, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!(ordered["price"].as_i64(), Some(0));
        // Watching the tank and then sitting on the bench before it: one ticket for the visit.
        let tank = activity_end(&c, &json!({"id": "aquarium_observe", "kind": "solo", "name": "看魚", "player_cash": 1000, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!((tank["price"].as_i64(), tank["admission"].as_bool()), (Some(192), Some(true)));
        let bench = activity_end(&c, &json!({"id": "aquarium_bench", "kind": "pair", "code": 11, "name": "長椅", "admitted": true, "player_cash": 1000, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!((bench["price"].as_i64(), bench["admission"].as_bool()), (Some(0), Some(false)), "{bench}");
        // The ticket bought at the door today (entry_fee's ext.entries): the tank is not charged again (it was, R3-76).
        let door = activity_end(&c, &json!({"id": "aquarium_observe", "kind": "solo", "name": "看魚", "player_cash": 1000, "day": 5,
            "ext": {"entries": {"aquarium": 5, "aquarium|a": 5}}, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!((door["price"].as_i64(), door["admission"].as_bool()), (Some(0), Some(false)), "{door}");
        // Only his ticket today (he went in alone, she came later): hers is still to pay (R3-105).
        let alone = activity_end(&c, &json!({"id": "aquarium_observe", "kind": "solo", "name": "看魚", "player_cash": 1000, "day": 5,
            "ext": {"entries": {"aquarium": 5}}, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!((alone["price"].as_i64(), alone["ext"]["entries"]["aquarium|a"].as_i64()), (Some(96), Some(5)), "{alone}");
        // "各付各的" with his ticket bought at the door: she pays all of hers, he pays nothing more (R6-131: half of hers).
        let own = activity_end(&c, &json!({"id": "aquarium_observe", "kind": "solo", "name": "看魚", "player_cash": 1000, "day": 5, "agreed": "split",
            "ext": {"entries": {"aquarium": 5}}, "relation": rel(json!({"cash": 500})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!(own["price"].as_i64(), Some(96), "{own}");
        assert!(!own["effects"].to_string().contains("\"op\":\"cash\""), "he paid part of her ticket: {own}");
        // Hers at the student price, as the door would charge her (R6-3: a flat ¥60 after his ¥74 at the door).
        let student = activity_end(&c, &json!({"id": "aquarium_observe", "kind": "solo", "name": "看魚", "player_cash": 1000, "day": 5, "her_status": "enrolled",
            "ext": {"entries": {"aquarium": 5}}, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!(student["price"].as_i64(), Some(74), "{student}");
        // Bought yesterday: today's ticket again, and recorded so the door does not charge it a second time.
        let next = activity_end(&c, &json!({"id": "aquarium_observe", "kind": "solo", "name": "看魚", "player_cash": 1000, "day": 6,
            "ext": {"entries": {"aquarium": 5}}, "relation": rel(json!({"cash": 0})), "profile": {}, "seed": 1})).unwrap();
        assert_eq!((next["price"].as_i64(), next["ext"]["entries"]["aquarium"].as_i64()), (Some(192), Some(6)));
        // They settled that he pays (the AI's reading): his, however rich she is and whatever the dice say.
        for seed in 1..20 {
            let v = activity_end(&c, &json!({"id": "onsen", "kind": "facility", "name": "泡湯", "player_cash": 1000, "agreed": "him",
                "relation": rel(json!({"cash": 5000, "affection": 10, "treat_balance": -3})), "profile": {}, "seed": seed})).unwrap();
            assert_eq!(v["payer"].as_str(), Some("你請客"), "seed {seed}");
        }
        // They settled to pay their own: halves, not his treat.
        for seed in 1..20 {
            let v = activity_end(&c, &json!({"id": "aquarium_observe", "kind": "solo", "name": "看魚", "player_cash": 1000, "agreed": "split",
                "relation": rel(json!({"cash": 2000, "treat_balance": 3})), "profile": {}, "seed": seed})).unwrap();
            assert_eq!(v["payer"].as_str(), Some("各付一半"), "seed {seed}: {v}");
        }
        let v = shift_end(&json!({"wage": 120, "worked": 90, "early": true, "chats": 5, "rating": 20})).unwrap();
        assert_eq!((v["pay"].as_i64(), v["rating"].as_i64(), v["fired"].as_bool()), (Some(180), Some(8), Some(true)));
    }
    #[test]
    fn an_old_save_with_a_job_that_is_gone_still_loads() {
        // The shipped catalogue: the pool job is gone, other hotel jobs are there.
        let c = crate::tuning::Tuning::builtin().catalog;
        assert!(!c.jobs.contains_key("hotel_pool"));
        let v = save_repair(&c, &json!({"jobs": ["hotel_pool", "conveni_clerk"], "ratings": {"hotel_pool": 41, "conveni_clerk": 70, "nope": 5}})).unwrap();
        let jobs: Vec<&str> = v["jobs"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(jobs.len(), 2, "{v}");
        let to = jobs[0];
        assert!(to != "hotel_pool" && c.jobs.get(to).is_some_and(|j| j.0 == "hotel"), "moved to another hotel job: {v}");
        assert_eq!(v["ratings"][to].as_i64(), Some(41), "{v}");
        assert!(v["ratings"].get("hotel_pool").is_none() && v["ratings"].get("nope").is_none(), "{v}");
        assert_eq!(v["moved"][0][0], "hotel_pool");
        // Already holding every other hotel job: the pool job just goes; an unknown job with no place goes too.
        let hotel: Vec<String> = c.jobs.iter().filter(|(_, j)| j.0 == "hotel").map(|(id, _)| id.clone()).collect();
        let mut all = hotel.clone();
        all.push("hotel_pool".into());
        all.push("gone_somewhere".into());
        let v = save_repair(&c, &json!({"jobs": all})).unwrap();
        assert_eq!(v["jobs"].as_array().unwrap().len(), hotel.len(), "{v}");
        assert!(v["moved"].as_array().unwrap().iter().all(|m| m[1].is_null()), "{v}");
        // Nothing to repair: the same back.
        let v = save_repair(&c, &json!({"jobs": ["conveni_clerk"], "ratings": {"conveni_clerk": 70}})).unwrap();
        assert_eq!((v["jobs"][0].as_str(), v["ratings"]["conveni_clerk"].as_i64(), v["moved"].as_array().unwrap().len()), (Some("conveni_clerk"), Some(70), 0));
    }
    #[test]
    fn who_pays_for_her_chat_order() {
        let o = |v: Value| chat_order_payer(&v)["option"].as_str().unwrap().to_string();
        assert_eq!(o(json!({"lean": "split", "insist": 0.4})), "split", "nothing settled: her own way");
        assert_eq!(o(json!({"lean": "split", "insist": 0.4, "agreed": "him"})), "player_pays");
        assert_eq!(o(json!({"lean": "she_pays", "insist": 0.9})), "choice");
        assert_eq!(o(json!({"lean": "player_pays", "agreed": "split"})), "split", "settled beats her wish that he pays");
        assert_eq!(o(json!({"lean": "player_pays", "agreed": "her"})), "she_pays");
        assert_eq!(o(json!({"lean": "she_pays", "agreed": "her", "has_his": true})), "split", "she pays her own, his is his (R6-38)");
        assert_eq!(o(json!({"lean": "she_pays", "agreed": "her", "has_his": true, "promise": true})), "she_pays", "her treat pays his too");
        assert_eq!(o(json!({"lean": "she_pays", "has_his": true})), "split", "her wish to pay is for hers, his is his (R6-108)");
        assert_eq!(o(json!({"lean": "she_pays"})), "she_pays");
        assert_eq!(o(json!({"lean": "player_pays", "insist": 0.4, "has_hers": true})), "choice", "her own order, nothing settled: he decides");
        assert_eq!(o(json!({"lean": "split", "promise": true})), "she_pays", "her promise");
        assert_eq!(o(json!({"lean": "split", "promise": true, "agreed": "him"})), "player_pays", "he insisted and she let him");
        // The novel he buys to give her: his, though she said the dango were on her (R3-255b).
        assert_eq!(o(json!({"lean": "she_pays", "insist": 0.9, "agreed": "her", "promise": true, "his_gift": true})), "player_pays");
        assert_eq!(super::checkout_timeout(&json!({"lean": "player_pays"}))["option"], "split", "nothing settled");
        assert_eq!(super::checkout_timeout(&json!({"lean": "player_pays", "agreed": "him"}))["option"], "player_pays");
        assert_eq!(super::checkout_timeout(&json!({"lean": "she_pays"}))["option"], "she_pays");
    }

    /// Owing him treats she leans to pay; he chose her dish himself: her own part only, not his meal too (round 7).
    #[test]
    fn lean_after_he_ordered_for_her_is_her_part() {
        let ask = |extra: Value| {
            let mut r = json!({"total": 94, "relation": rel(json!({"cash": 300, "stage": "lover", "treat_balance": 3})), "profile": {"money": {"reciprocity": 70}}});
            r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            super::lean(&r).unwrap()["lean"].as_str().unwrap().to_string()
        };
        assert_eq!(ask(json!({})), "she_pays", "her turn to treat");
        assert_eq!(ask(json!({"he_ordered_for_her": true})), "split");
        assert_eq!(ask(json!({"he_ordered_for_her": true, "promise": true})), "she_pays", "she said this one is on her");
    }

    /// The meal of an activity on one floor comes from that floor (R4-5: the 9F food court billed 10F hot coffee).
    #[test]
    fn activity_meal_from_its_own_floor() {
        let mut c = Catalog::default();
        let item = |id: &str, floor: i32, price: i32| crate::catalog::Item { id: id.into(), place: "department".into(), name: id.into(), price: [(String::new(), price)].into_iter().collect(), consumable: true, floor, ..Default::default() };
        c.items.push(item("ramen", 9, 30));
        c.items.push(item("view_coffee", 10, 38));
        for seed in 0..20 {
            let v = activity_end(&c, &json!({"id": "dept_food", "kind": "pair", "code": 5, "place": "department", "month": 9, "menu": true, "menu_seed": seed, "table_floor": 9, "relation": {"id": "a"}})).unwrap();
            assert_eq!(v["price"], 60, "two ramen from 9F, never the 10F coffee (seed {seed})");
        }
    }

}
