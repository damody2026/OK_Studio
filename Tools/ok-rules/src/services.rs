//! What he can do on his own at a counter, with no talk (places audit, 2026-11-28: every place needs something one
//! player can do): the bank's cash in and out, the police box's lost-property desk, a check-up at the clinic, a
//! cleaning at the dentist, a coin in the arcade's machines, the bus from the station. The post office and the
//! district office sell theirs from the menu (catalog.json). Each one changes something: his wallet and savings
//! (effects), what he has (give), his own record in ext.player (the last check-up, the best scores), or where he is
//! (move_to). Unreal shows `place_services` as buttons and does `place_service` when one is pressed.
use crate::effects::Effects;
use crate::rng::RandomStream;
use serde_json::{json, Value};

fn s<'a>(r: &'a Value, k: &str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn i(r: &Value, k: &str) -> i64 {
    r.get(k).and_then(Value::as_i64).unwrap_or(0)
}

/// Base yuan; region::price at use.
const CASH_STEPS: [i64; 2] = [100, 1000];
const CHECKUP: i64 = 25;
const CLEANING: i64 = 40;
/// A cleaning is good for half a year.
const CLEANING_DAYS: i64 = 180;
const CLAW: i64 = 2;
const MACHINE: i64 = 3;
/// One try in this many takes a bear out of the claw machine.
const CLAW_WIN: f32 = 0.15;
const CLAW_PRIZE: &str = "dept_small_bear";

/// The places with services here, for Unreal to know when the panel needs them.
pub const PLACES: [&str; 32] = [
    "bank", "police", "clinic_general", "dentist", "arcade", "station", "bowling", "batting", "skating", "waterpark", "jetski", "gym", "gym_hall",
    "orchard", "realty", "cinema", "karaoke", "livehouse", "manga_cafe", "planetarium", "museum", "zoo", "pool", "boat", "beach", "photo_studio",
    "salon", "fishing", "craft", "fortune", "onsen", "amusement",
];

/// A go at a place's own thing, on his own (batch 5 of the places audit; batch 7, the re-sweep of 2026-11-29: the
/// places judged OK for what he does with her, where alone he had nothing): (place, price in base yuan, minutes it
/// takes, score range: a score kept as his best, or (0, 0) for a count of times). The sports hall is free for
/// students, the sea for anyone.
const PLAYS: [(&str, i64, i64, (i32, i32)); 23] = [
    ("bowling", 15, 40, (60, 250)),
    ("batting", 5, 15, (0, 20)),
    ("skating", 12, 60, (0, 0)),
    ("waterpark", 10, 20, (0, 0)),
    ("jetski", 80, 30, (0, 0)),
    ("gym", 20, 60, (0, 0)),
    ("gym_hall", 0, 60, (0, 0)),
    ("cinema", 12, 120, (0, 0)),
    ("karaoke", 8, 60, (70, 100)),
    ("livehouse", 25, 90, (0, 0)),
    ("manga_cafe", 6, 60, (0, 0)),
    ("planetarium", 8, 40, (0, 0)),
    ("museum", 10, 60, (0, 0)),
    ("zoo", 10, 60, (0, 0)),
    ("pool", 5, 60, (0, 0)),
    ("boat", 15, 30, (0, 0)),
    ("beach", 0, 60, (0, 0)),
    ("photo_studio", 8, 15, (0, 0)),
    ("salon", 20, 40, (0, 0)),
    // The fish are let go again: a count kept as his best, nothing in the bag.
    ("fishing", 8, 60, (0, 5)),
    ("craft", 20, 90, (0, 0)),
    // Admission was paid at the door (shop.rs entry_fee): the public bath itself is in it.
    ("onsen", 0, 60, (0, 0)),
    ("amusement", 8, 30, (0, 0)),
];
/// What a go gives into his bag (the workshop's piece is his to keep or give).
const PLAY_GIVES: [(&str, &str); 1] = [("craft", "craft_piece")];
/// The orchard: a basket picked, what it gives (a fruit shop item, into his bag).
const ORCHARD: (i64, i64, &str) = (30, 40, "fr_strawberry");
/// The fortune teller: one reading, one of FORTUNES lines.
const FORTUNE: (i64, i64) = (15, 20);
const FORTUNES: usize = 5;

fn play_of(place: &str) -> Option<(i64, i64, (i32, i32))> {
    PLAYS.iter().find(|p| p.0 == place).map(|p| (p.1, p.2, p.3))
}

/// A free go says who it is free for: the sports hall for students (services.free), the sea for anyone ({place}_free).
fn price_text(place: &str, y: i64) -> String {
    if y != 0 {
        return crate::tr::money(crate::region::price(y));
    }
    let own = text_of(place, "free");
    if own.is_empty() { crate::tr::t("services.free").to_string() } else { own.to_string() }
}

fn text_of(place: &str, what: &str) -> &'static str {
    crate::tr::lookup(&format!("services.{place}_{what}"), "")
}

fn player(ext: &Value) -> Value {
    ext.get("player").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn with_player(ext: &Value, p: Value) -> Value {
    let mut ext = ext.clone();
    if !ext.is_object() {
        ext = json!({});
    }
    ext["player"] = p;
    ext
}

/// A bus ride from the station to a stop: the fare and the minutes (the town line, transit.rs).
fn bus(from: (f64, f64), to: (f64, f64)) -> (i64, i64) {
    let d = ((from.0 - to.0).powi(2) + (from.1 - to.1).powi(2)).sqrt();
    (crate::transit::bus_fare(1), crate::transit::bus_minutes(d))
}

fn stops(r: &Value) -> Vec<(String, String, (f64, f64))> {
    r.get("stops")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| Some((v.get("id")?.as_str()?.to_string(), s(v, "name").to_string(), (v.get("x")?.as_f64()?, v.get("y")?.as_f64()?))))
                .collect()
        })
        .unwrap_or_default()
}

fn here(r: &Value) -> Option<(f64, f64)> {
    let a = r.get("from")?.as_array()?;
    Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
}

/// The buttons of a place. Request: place, stops [{id, name, x, y}] and from [x, y] (m, the station). Answer: services
/// [{id, label}].
fn list(r: &Value) -> Value {
    let money = |y: i64| crate::tr::money(crate::region::price(y));
    let mut out = vec![];
    let mut add = |id: String, label: String| out.push(json!({"id": id, "label": label}));
    match s(r, "place") {
        "bank" => {
            for y in CASH_STEPS {
                add(format!("cash_in:{y}"), crate::tr::m("services.cash_in_button", &[("amount", crate::tr::a(&money(y)))]));
            }
            for y in CASH_STEPS {
                add(format!("cash_out:{y}"), crate::tr::m("services.cash_out_button", &[("amount", crate::tr::a(&money(y)))]));
            }
        }
        "police" => add("lost_query".into(), crate::tr::t("services.lost_query_button").into()),
        "clinic_general" => add("checkup".into(), crate::tr::m("services.checkup_button", &[("price", crate::tr::a(&money(CHECKUP)))])),
        "dentist" => add("cleaning".into(), crate::tr::m("services.cleaning_button", &[("price", crate::tr::a(&money(CLEANING)))])),
        "arcade" => {
            add("claw".into(), crate::tr::m("services.claw_button", &[("price", crate::tr::a(&money(CLAW)))]));
            add("racing".into(), crate::tr::m("services.racing_button", &[("price", crate::tr::a(&money(MACHINE)))]));
            add("rhythm".into(), crate::tr::m("services.rhythm_button", &[("price", crate::tr::a(&money(MACHINE)))]));
        }
        p if play_of(p).is_some() => {
            let (price, minutes, _) = play_of(p).unwrap();
            add("play".into(), crate::tr::m("services.play_button", &[("what", crate::tr::a(text_of(p, "button"))), ("price", crate::tr::a(&price_text(p, price))), ("minutes", crate::tr::a(&minutes))]));
        }
        "fortune" => add("reading".into(), crate::tr::m("services.fortune_button", &[("price", crate::tr::a(&money(FORTUNE.0))), ("minutes", crate::tr::a(&FORTUNE.1))])),
        "orchard" => add("pick".into(), crate::tr::m("services.orchard_button", &[("price", crate::tr::a(&price_text("orchard", ORCHARD.0))), ("minutes", crate::tr::a(&ORCHARD.1))])),
        "realty" => add("listings".into(), crate::tr::t("services.realty_button").into()),
        "station" => {
            if let Some(from) = here(r) {
                for (id, name, at) in stops(r) {
                    if id == "station" {
                        continue;
                    }
                    let (fare, minutes) = bus(from, at);
                    add(
                        format!("bus:{id}"),
                        crate::tr::m("services.bus_button", &[("stop", crate::tr::a(&name)), ("fare", crate::tr::a(&crate::tr::money(fare))), ("minutes", crate::tr::a(&minutes))]),
                    );
                }
            }
        }
        _ => {}
    }
    json!({"services": out})
}

fn refused(notice: String, ext: &Value) -> Value {
    json!({"ok": false, "notice": notice, "ext": ext, "effects": []})
}

/// One press. Request: place, id (from place_services), cash, bank (his wallet and savings, region money), day, seed,
/// ext; the station's stops and from as for place_services. Answer: ok, notice, effects (cash / bank), ext, give
/// [item ids into his bag], move_to (a stop's place id) and minutes (the ride) for the bus.
fn act(r: &Value) -> Result<Value, String> {
    let ext = r.get("ext").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let (cash, bank, day) = (i(r, "cash"), i(r, "bank"), r.get("day").and_then(Value::as_i64).unwrap_or(0));
    let id = s(r, "id");
    let mut fx = Effects::default();
    let money = |v: i64| crate::tr::money(v);
    let short = |price: i64| crate::tr::m("services.not_enough_cash", &[("price", crate::tr::a(&money(price))), ("cash", crate::tr::a(&money(cash)))]);
    let (verb, arg) = id.split_once(':').unwrap_or((id, ""));
    let mut give: Vec<&str> = vec![];
    let mut out = json!({});
    let (notice, ext) = match (s(r, "place"), verb) {
        ("bank", "cash_in" | "cash_out") => {
            let amount = crate::region::price(arg.parse::<i64>().map_err(|_| format!("bad amount: {id}"))?);
            let into_bank = verb == "cash_in";
            let (have, key) = if into_bank { (cash, "services.wallet_short") } else { (bank, "services.savings_short") };
            if have < amount {
                return Ok(refused(crate::tr::m(key, &[("amount", crate::tr::a(&money(amount))), ("have", crate::tr::a(&money(have)))]), &ext));
            }
            let sign = if into_bank { 1 } else { -1 };
            let note = crate::tr::t(if into_bank { "services.cash_in_note" } else { "services.cash_out_note" });
            fx.cash(-sign * amount, "atm", note);
            fx.bank(sign * amount, "atm", note);
            let (cash_after, bank_after) = (cash - sign * amount, bank + sign * amount);
            (
                crate::tr::m(
                    if into_bank { "services.cash_in_done" } else { "services.cash_out_done" },
                    &[("amount", crate::tr::a(&money(amount))), ("cash", crate::tr::a(&money(cash_after))), ("bank", crate::tr::a(&money(bank_after)))],
                ),
                ext,
            )
        }
        ("police", "lost_query") => {
            // Nothing he owns gets lost in the game yet (no lost-property system): the desk says so, truthfully.
            (crate::tr::t("services.lost_none").to_string(), ext)
        }
        ("clinic_general", "checkup") => {
            let mut p = player(&ext);
            if p.get("checkup_day").and_then(Value::as_i64) == Some(day) {
                return Ok(refused(crate::tr::t("services.checkup_again").into(), &ext));
            }
            let price = crate::region::price(CHECKUP);
            if cash < price {
                return Ok(refused(short(price), &ext));
            }
            fx.cash(-price, "service", crate::tr::t("services.checkup_note"));
            p["checkup_day"] = json!(day);
            (crate::tr::m("services.checkup_done", &[("price", crate::tr::a(&money(price)))]), with_player(&ext, p))
        }
        ("dentist", "cleaning") => {
            let mut p = player(&ext);
            if let Some(last) = p.get("cleaning_day").and_then(Value::as_i64).filter(|d| day - d < CLEANING_DAYS) {
                if last == day {
                    return Ok(refused(crate::tr::t("services.cleaning_today").into(), &ext));
                }
                return Ok(refused(crate::tr::m("services.cleaning_again", &[("days", crate::tr::a(&(day - last))), ("next", crate::tr::a(&(CLEANING_DAYS - (day - last))))]), &ext));
            }
            let price = crate::region::price(CLEANING);
            if cash < price {
                return Ok(refused(short(price), &ext));
            }
            fx.cash(-price, "service", crate::tr::t("services.cleaning_note"));
            p["cleaning_day"] = json!(day);
            (crate::tr::m("services.cleaning_done", &[("price", crate::tr::a(&money(price)))]), with_player(&ext, p))
        }
        ("arcade", "claw" | "racing" | "rhythm") => {
            let price = crate::region::price(if verb == "claw" { CLAW } else { MACHINE });
            if cash < price {
                return Ok(refused(short(price), &ext));
            }
            fx.cash(-price, "service", crate::tr::t("services.arcade_note"));
            let mut rng = RandomStream::new(i(r, "seed") as i32);
            if verb == "claw" {
                if rng.frand() < CLAW_WIN {
                    give.push(CLAW_PRIZE);
                    (crate::tr::m("services.claw_won", &[("price", crate::tr::a(&money(price)))]), ext)
                } else {
                    (crate::tr::m("services.claw_lost", &[("price", crate::tr::a(&money(price)))]), ext)
                }
            } else {
                let key = format!("{verb}_best");
                let mut p = player(&ext);
                let best = p.get(&key).and_then(Value::as_i64).unwrap_or(0);
                let score = rng.rand_range(40, 100) as i64 * 1000 + rng.rand_range(0, 999) as i64;
                let record = score > best;
                if record {
                    p[&key] = json!(score);
                }
                let game = crate::tr::t(if verb == "racing" { "services.racing_name" } else { "services.rhythm_name" });
                (
                    crate::tr::m(
                        if record { "services.machine_record" } else { "services.machine_played" },
                        &[("game", crate::tr::a(game)), ("price", crate::tr::a(&money(price))), ("score", crate::tr::a(&score)), ("best", crate::tr::a(&best.max(score)))],
                    ),
                    with_player(&ext, p),
                )
            }
        }
        ("station", "bus") => {
            let from = here(r).ok_or("missing_field: from")?;
            let (_, name, at) = stops(r).into_iter().find(|x| x.0 == arg).ok_or_else(|| format!("no such stop: {arg}"))?;
            let (fare, minutes) = bus(from, at);
            if cash < fare {
                return Ok(refused(short(fare), &ext));
            }
            fx.cash(-fare, "service", crate::tr::t("services.bus_note"));
            out["move_to"] = json!(arg);
            out["minutes"] = json!(minutes);
            (crate::tr::m("services.bus_done", &[("stop", crate::tr::a(&name)), ("fare", crate::tr::a(&money(fare))), ("minutes", crate::tr::a(&minutes))]), ext)
        }
        (p, "play") if play_of(p).is_some() => {
            let (base, minutes, (lo, hi)) = play_of(p).unwrap();
            let price = crate::region::price(base);
            if cash < price {
                return Ok(refused(short(price), &ext));
            }
            fx.cash(-price, "service", text_of(p, "note"));
            out["minutes"] = json!(minutes);
            give.extend(PLAY_GIVES.iter().filter(|g| g.0 == p).map(|g| g.1));
            let mut pl = player(&ext);
            let what = text_of(p, "name");
            if hi > 0 {
                // A score, kept as his best.
                let score = RandomStream::new(i(r, "seed") as i32).rand_range(lo, hi) as i64;
                let key = format!("{p}_best");
                let best = pl.get(&key).and_then(Value::as_i64);
                let record = best.is_some_and(|b| score > b);
                let best = best.map_or(score, |b| b.max(score));
                pl[&key] = json!(best);
                (
                    crate::tr::m(
                        if record { "services.play_record" } else { "services.play_scored" },
                        &[("what", crate::tr::a(what)), ("price", crate::tr::a(&price_text(p, base))), ("score", crate::tr::a(&score)), ("unit", crate::tr::a(text_of(p, "unit"))), ("best", crate::tr::a(&best))],
                    ),
                    with_player(&ext, pl),
                )
            } else {
                // A count of times.
                let key = format!("{p}_times");
                let n = pl.get(&key).and_then(Value::as_i64).unwrap_or(0) + 1;
                pl[&key] = json!(n);
                (
                    crate::tr::m(if base == 0 { "services.play_counted_free" } else { "services.play_counted" }, &[("what", crate::tr::a(what)), ("price", crate::tr::a(&price_text(p, base))), ("minutes", crate::tr::a(&minutes)), ("count", crate::tr::a(&n))]),
                    with_player(&ext, pl),
                )
            }
        }
        ("orchard", "pick") => {
            let price = crate::region::price(ORCHARD.0);
            if cash < price {
                return Ok(refused(short(price), &ext));
            }
            fx.cash(-price, "shopping", crate::tr::t("services.orchard_note"));
            give.push(ORCHARD.2);
            out["minutes"] = json!(ORCHARD.1);
            (crate::tr::m("services.orchard_done", &[("price", crate::tr::a(&money(price))), ("minutes", crate::tr::a(&ORCHARD.1))]), ext)
        }
        ("fortune", "reading") => {
            let price = crate::region::price(FORTUNE.0);
            if cash < price {
                return Ok(refused(short(price), &ext));
            }
            fx.cash(-price, "service", crate::tr::t("services.fortune_note"));
            out["minutes"] = json!(FORTUNE.1);
            let n = RandomStream::new(i(r, "seed") as i32).rand_range(1, FORTUNES as i32);
            let line = text_of("fortune", &n.to_string());
            (crate::tr::m("services.fortune_done", &[("price", crate::tr::a(&money(price))), ("reading", crate::tr::a(line))]), ext)
        }
        // The units for rent or sale are the company app's (property.json): the agent shows them there.
        ("realty", "listings") => {
            out["open_app"] = json!("company");
            (crate::tr::t("services.realty_open").to_string(), ext)
        }
        _ => return Err(format!("no such service: {} {id}", s(r, "place"))),
    };
    out["ok"] = json!(true);
    out["notice"] = json!(notice);
    out["ext"] = ext;
    out["effects"] = fx.into_value();
    out["give"] = json!(give);
    Ok(out)
}

pub fn eval(kind: &str, r: &Value) -> Option<Result<Value, String>> {
    match kind {
        "service_places" => Some(Ok(json!({"places": PLACES}))),
        "place_services" => Some(Ok(list(r))),
        "place_service" => Some(act(r)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(place: &str, id: &str, extra: Value) -> Value {
        let mut r = json!({"place": place, "id": id, "cash": 500, "bank": 300, "day": 10, "seed": 7, "ext": {}});
        for (k, v) in extra.as_object().unwrap() {
            r[k] = v.clone();
        }
        r
    }

    fn ops(v: &Value) -> Vec<(String, i64)> {
        v["effects"].as_array().unwrap().iter().map(|e| (e["op"].as_str().unwrap().to_string(), e["amount"].as_i64().unwrap())).collect()
    }

    #[test]
    fn bank_moves_both_sides_and_refuses_short() {
        let v = act(&req("bank", "cash_in:100", json!({}))).unwrap();
        assert_eq!(ops(&v), vec![("cash".into(), -100), ("bank".into(), 100)]);
        let v = act(&req("bank", "cash_out:100", json!({}))).unwrap();
        assert_eq!(ops(&v), vec![("cash".into(), 100), ("bank".into(), -100)]);
        let v = act(&req("bank", "cash_in:1000", json!({}))).unwrap();
        assert_eq!((v["ok"].as_bool(), ops(&v).len()), (Some(false), 0), "wallet ¥500 cannot put in ¥1000");
        let v = act(&req("bank", "cash_out:1000", json!({}))).unwrap();
        assert_eq!((v["ok"].as_bool(), ops(&v).len()), (Some(false), 0), "savings ¥300 cannot give ¥1000");
    }

    #[test]
    fn clinic_and_dentist_keep_a_record() {
        let v = act(&req("clinic_general", "checkup", json!({}))).unwrap();
        assert_eq!(ops(&v), vec![("cash".into(), -25)]);
        assert_eq!(v["ext"]["player"]["checkup_day"], 10);
        let again = act(&req("clinic_general", "checkup", json!({"ext": v["ext"].clone()}))).unwrap();
        assert_eq!((again["ok"].as_bool(), ops(&again).len()), (Some(false), 0), "once a day");
        let next_day = act(&req("clinic_general", "checkup", json!({"ext": v["ext"].clone(), "day": 11}))).unwrap();
        assert_eq!(next_day["ok"], true);
        let v = act(&req("dentist", "cleaning", json!({}))).unwrap();
        assert_eq!(ops(&v), vec![("cash".into(), -40)]);
        let soon = act(&req("dentist", "cleaning", json!({"ext": v["ext"].clone(), "day": 100}))).unwrap();
        assert_eq!(soon["ok"], false, "half a year between cleanings");
        let later = act(&req("dentist", "cleaning", json!({"ext": v["ext"].clone(), "day": 190}))).unwrap();
        assert_eq!(later["ok"], true);
        let poor = act(&req("dentist", "cleaning", json!({"cash": 10}))).unwrap();
        assert_eq!((poor["ok"].as_bool(), ops(&poor).len()), (Some(false), 0));
    }

    #[test]
    fn arcade_charges_each_play_and_keeps_the_best() {
        let mut won = 0;
        for seed in 0..200 {
            let v = act(&req("arcade", "claw", json!({"seed": seed}))).unwrap();
            assert_eq!(ops(&v), vec![("cash".into(), -2)]);
            won += v["give"].as_array().unwrap().len();
        }
        assert!((10..=60).contains(&won), "about one in seven: {won}");
        let first = act(&req("arcade", "racing", json!({}))).unwrap();
        let best = first["ext"]["player"]["racing_best"].as_i64().unwrap();
        assert!(best >= 40000);
        let second = act(&req("arcade", "racing", json!({"ext": first["ext"].clone(), "seed": 8}))).unwrap();
        assert!(second["ext"]["player"]["racing_best"].as_i64().unwrap() >= best);
    }

    #[test]
    fn station_bus_moves_him_for_the_fare() {
        let stops = json!([{"id": "station", "name": "車站", "x": 0.0, "y": 0.0}, {"id": "park", "name": "公園", "x": 500.0, "y": 0.0}]);
        let l = list(&json!({"place": "station", "stops": stops, "from": [0.0, 0.0]}));
        assert_eq!(l["services"].as_array().unwrap().len(), 1, "not to the station itself");
        let v = act(&req("station", "bus:park", json!({"stops": stops, "from": [0.0, 0.0]}))).unwrap();
        assert_eq!((v["move_to"].as_str(), ops(&v)), (Some("park"), vec![("cash".into(), -1)]));
        assert!(v["minutes"].as_i64().unwrap() > 0);
        let broke = act(&req("station", "bus:park", json!({"stops": stops, "from": [0.0, 0.0], "cash": 0}))).unwrap();
        assert_eq!((broke["ok"].as_bool(), broke.get("move_to").is_none()), (Some(false), true));
    }

    #[test]
    fn a_go_costs_takes_time_and_keeps_a_score_or_a_count() {
        let first = act(&req("bowling", "play", json!({}))).unwrap();
        assert_eq!((ops(&first), first["minutes"].as_i64()), (vec![("cash".into(), -15)], Some(40)));
        let best = first["ext"]["player"]["bowling_best"].as_i64().unwrap();
        assert!((60..=250).contains(&best));
        for seed in 0..20 {
            let v = act(&req("bowling", "play", json!({"ext": first["ext"].clone(), "seed": seed}))).unwrap();
            assert!(v["ext"]["player"]["bowling_best"].as_i64().unwrap() >= best, "the best never goes down");
        }
        let once = act(&req("skating", "play", json!({}))).unwrap();
        let twice = act(&req("skating", "play", json!({"ext": once["ext"].clone()}))).unwrap();
        assert_eq!(twice["ext"]["player"]["skating_times"], 2);
        let hall = act(&req("gym_hall", "play", json!({"cash": 0}))).unwrap();
        assert_eq!((hall["ok"].as_bool(), ops(&hall).len()), (Some(true), 0), "free for students");
        let poor = act(&req("jetski", "play", json!({"cash": 50}))).unwrap();
        assert_eq!((poor["ok"].as_bool(), ops(&poor).len(), poor.get("minutes").is_none()), (Some(false), 0, true));
    }

    #[test]
    fn orchard_gives_fruit_and_realty_opens_the_listings() {
        let v = act(&req("orchard", "pick", json!({}))).unwrap();
        assert_eq!((ops(&v), v["give"][0].as_str()), (vec![("cash".into(), -30)], Some("fr_strawberry")));
        let v = act(&req("realty", "listings", json!({}))).unwrap();
        assert_eq!((v["open_app"].as_str(), ops(&v).len()), (Some("company"), 0));
        for p in PLACES {
            assert!(!list(&json!({"place": p, "stops": [{"id": "park", "name": "x", "x": 1.0, "y": 1.0}], "from": [0.0, 0.0]}))["services"].as_array().unwrap().is_empty(), "{p}");
        }
    }

    #[test]
    fn re_sweep_places_have_a_paid_go_alone() {
        let v = act(&req("cinema", "play", json!({}))).unwrap();
        assert_eq!((ops(&v), v["minutes"].as_i64()), (vec![("cash".into(), -12)], Some(120)));
        let sea = act(&req("beach", "play", json!({"cash": 0}))).unwrap();
        assert_eq!((sea["ok"].as_bool(), ops(&sea).len()), (Some(true), 0), "the sea is free");
        assert!(!text_of("beach", "free").is_empty(), "free for anyone, not \"for students\"");
        let craft = act(&req("craft", "play", json!({}))).unwrap();
        assert_eq!(craft["give"][0].as_str(), Some("craft_piece"));
        let fish = act(&req("fishing", "play", json!({}))).unwrap();
        assert!((0..=5).contains(&fish["ext"]["player"]["fishing_best"].as_i64().unwrap()));
        assert_eq!(fish["give"].as_array().unwrap().len(), 0, "the fish go back");
        let f = act(&req("fortune", "reading", json!({}))).unwrap();
        assert_eq!((ops(&f), f["minutes"].as_i64()), (vec![("cash".into(), -15)], Some(20)));
        let poor = act(&req("livehouse", "play", json!({"cash": 10}))).unwrap();
        assert_eq!((poor["ok"].as_bool(), ops(&poor).len()), (Some(false), 0));
        let poor = act(&req("fortune", "reading", json!({"cash": 10}))).unwrap();
        assert_eq!((poor["ok"].as_bool(), ops(&poor).len()), (Some(false), 0));
        for p in PLACES {
            for l in list(&json!({"place": p, "stops": [{"id": "park", "name": "x", "x": 1.0, "y": 1.0}], "from": [0.0, 0.0]}))["services"].as_array().unwrap() {
                let label = l["label"].as_str().unwrap();
                assert!(!label.contains("services.") && !label.starts_with('（'), "{p}: {label}");
            }
        }
    }

    #[test]
    fn police_desk_answers() {
        let v = act(&req("police", "lost_query", json!({}))).unwrap();
        assert!(v["notice"].as_str().is_some_and(|n| !n.is_empty()));
        assert!(ops(&v).is_empty());
    }
}
