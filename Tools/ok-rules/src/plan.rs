//! Plan §6: each heroine's day, written by rules (no LLM). The day plan (promises, his company, sleep, classes and
//! shifts, three meals, a jealous detour, free time), everyone's own morning and pace, errands, friends meeting, leaving
//! in time for fixed blocks, rain moving outdoor plans in, asking him to pick her up, and through the day the urgent
//! cut-ins (hungry, worn out, grimy) and what she orders when she eats alone. Also the weather and the holidays.
//! Blocks are game minutes of the day (0..1440+, a block may run past midnight); place "" is the street.
use crate::calendar::date;
use crate::campus::{self, Phase};
use crate::catalog::{self, Catalog};
use crate::effects::Effects;
use crate::places::PlacesTuning;
use crate::relation::Relation;
use crate::rng::RandomStream;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Block {
    pub start: i32,
    pub end: i32,
    pub place: String,
    pub activity: String,
    pub kind: String,
    pub source: String,
    pub job_id: String,
    pub budget: i32,
}

fn block(start: i32, end: i32, place: &str, kind: &str, source: &str, activity: &str, budget: i32) -> Block {
    Block { start, end, place: place.into(), kind: kind.into(), source: source.into(), activity: activity.into(), budget, ..Default::default() }
}

/// Free time is filled around the fixed blocks; blocks never overlap.
fn put(day: &mut Vec<Block>, b: Block) -> bool {
    if day.iter().any(|x| b.start < x.end && x.start < b.end) {
        return false;
    }
    day.push(b);
    true
}

// ------------------------------------------------------------------------------------------------ weather and dates

/// Weather for a game day: deterministic per day, rainier in autumn; rain hours from a start hour for 2-6 hours.
pub fn raining_at(day: i32, minute: i32) -> bool {
    let mut rng = RandomStream::new(day.wrapping_mul(2654435).wrapping_add(17));
    let m = date(day, 12.0).month;
    let chance = if (9..=11).contains(&m) {
        0.3
    } else if (5..=8).contains(&m) {
        0.35
    } else {
        0.15
    };
    if rng.frand() >= chance {
        return false;
    }
    let from = rng.rand_range(8, 17) * 60;
    minute >= from && minute < from + rng.rand_range(2, 6) * 60
}

/// Holidays and school weeks (events.toml through events.rs).
pub fn holiday_on(day: i32) -> &'static str {
    crate::events::holiday_text(day)
}

// ------------------------------------------------------------------------------------------------ one heroine's day

pub struct Inputs<'a> {
    pub profile: &'a Value,
    pub weekday: i32,
    pub money_stress: f32,
    pub energy: f32,
    /// How full she is as her day is planned (the morning): a lunch date skips the breakfast she does not need.
    pub satiety: f32,
    pub wealth: i64,
    pub promises: Vec<Block>,
    pub stalk_place: String,
    pub rainy: bool,
    pub exam_week: bool,
    pub company_place: String,
    pub company_role: String,
    pub classes: Vec<Block>,
    pub timetable: bool,
    pub seed: i32,
}

fn pstr<'a>(p: &'a Value, section: Option<&str>, field: &str) -> &'a str {
    match section {
        Some(s) => p.get(s).and_then(|x| x.get(field)),
        None => p.get(field),
    }
    .and_then(Value::as_str)
    .unwrap_or("")
}

/// The meal windows (minute of the day): lunch, dinner.
/// A breakfast date (06:00–10:30): her own breakfast is that meal too. 惠惠 had her 07:30 breakfast alone at the
/// cafeteria, then met him there for the 07:30 breakfast they had just agreed on, already full (R6-142).
const BREAKFAST_WINDOW: (i32, i32) = (360, 630);
const LUNCH_WINDOW: (i32, i32) = (630, 870);
const DINNER_WINDOW: (i32, i32) = (1020, 1320);

/// A meeting with him at a place that serves food, starting inside a meal window: that meal is the meeting.
fn meal_with_him(c: &Catalog, place: &str, start: i32, window: (i32, i32)) -> bool {
    start >= window.0 && start < window.1 && c.items.iter().any(|it| it.place == place && it.consumable)
}

/// A lunch or dinner date with him later that day: her own meal before it is a light one, so she comes hungry enough to
/// eat with him (Hu Tao had a pork-chop rice at 08:30 and could only drink tea at the 12:00 lunch date: satiety 90, the
/// beef noodles too much). A quarter of an hour at the table and a small dish (plan_meal); its budget is kept as its
/// negative to say so, as the block goes to the game and back to plan_meal unchanged.
const LIGHT_MEAL_MINUTES: i32 = 15;
/// The most a light meal's dish fills (a roll, a yoghurt; not a rice bowl).
const LIGHT_MEAL_FILL: f32 = 12.0;
/// How long before a meal date her own meal is the light one (breakfast before lunch, lunch before dinner).
const LIGHT_BEFORE_DATE: i32 = 8 * 60;
/// Not hungry in the morning of a lunch date: no breakfast at all. Hu Tao slept to 08:30 still at 76 (the night costs
/// little), had only a tea and was 74 at noon: the beef noodles (45) did not fit under OVERFULL_SATIETY.
const SKIP_BREAKFAST_SATIETY: f32 = 60.0;
/// The least time between the end of her lunch and her dinner.
const MEAL_GAP: i32 = 180;

/// Where her own meals are (besides home): every one is a place where he can ask her to eat together there (an
/// activities.toml code 5 pair activity), and the everyday places to eat together are where she eats on her own too:
/// one list both ways. She had breakfast at the cafe while "eat together" there sent them to the restaurant (closed
/// until 11, round 13, 2026-11-15); the ramen, fast-food, sushi and yakiniku places were his alone.
pub const MEAL_PLACES: &[&str] = &["cafeteria", "conveni", "cafe", "breakfast", "restaurant", "department", "fastfood", "sushi", "yakiniku"];
/// Places to eat together that are not where she has her meals, and why.
pub const NOT_HER_MEALS: &[(&str, &str)] = &[
    ("snack", "desserts"), ("crepe", "desserts"), ("fruitshop", "fruit"), ("amusement", "a snack at the park"),
    ("festival", "only at the festival"), ("beach_house", "only at the beach"), ("bbq", "an outing"), ("orchard", "an outing"),
    ("izakaya", "a drinking place"), ("ramen", "no dishes in the catalogue for her to order"),
];
/// Places whose meals are beyond a small budget.
const EXPENSIVE: &[&str] = &["sushi", "yakiniku"];

/// One of the places to eat out, by weight, from a draw in [0, 1): the expensive ones turn into the department store's
/// food court when her budget is small.
fn eat_out(r: f32, budget: i32, choices: &[(&'static str, f32)]) -> &'static str {
    let total: f32 = choices.iter().map(|c| c.1).sum();
    let mut at = r.clamp(0.0, 0.999_999) * total;
    let mut pick = choices.last().map(|c| c.0).unwrap_or("restaurant");
    for (place, weight) in choices {
        if at < *weight {
            pick = place;
            break;
        }
        at -= weight;
    }
    if EXPENSIVE.contains(&pick) && budget < crate::region::amount("goods", 50) as i32 {
        "department"
    } else {
        pick
    }
}

fn lighten(b: &mut Block) {
    b.budget = -b.budget.abs().max(1);
    b.end = b.end.min(b.start + LIGHT_MEAL_MINUTES);
}

/// Her own meals in the hours before a meal date are light (plan_day, plan_set_promises).
fn lighten_before(c: &Catalog, day: &mut [Block], place: &str, start: i32) {
    if ![LUNCH_WINDOW, DINNER_WINDOW].iter().any(|w| meal_with_him(c, place, start, *w)) {
        return;
    }
    for b in day.iter_mut().filter(|b| b.kind == "meal" && b.source == "need" && b.budget >= 0 && b.end <= start && b.start >= start - LIGHT_BEFORE_DATE) {
        lighten(b);
    }
}

pub fn plan_day(i: &Inputs, c: &Catalog) -> Vec<Block> {
    let mut day = Vec::new();
    let mut rng = RandomStream::new(i.seed);
    let home = Some(pstr(i.profile, None, "home_place_id")).filter(|h| !h.is_empty()).unwrap_or("girls_dorm").to_string();
    let primary = pstr(i.profile, Some("occupation"), "primary");
    let work = pstr(i.profile, Some("occupation"), "workplace_place_id");
    let job_id = pstr(i.profile, Some("occupation"), "job_id");
    let weekend = i.weekday >= 5;
    // 1. Promises first: they are what she planned the day around.
    for p in &i.promises {
        put(&mut day, p.clone());
    }
    // His company comes before classes and her old job: she changed career when she took the offer.
    if !i.company_place.is_empty() && !weekend {
        put(&mut day, block(600, 1080, &i.company_place, "work", "company", &i.company_role, 0));
    }
    // Night: sleep at home until 07:00, and from 23:00 on.
    put(&mut day, block(0, 420, &home, "sleep", "template", "", 0));
    put(&mut day, block(1380, 1440, &home, "sleep", "template", "", 0));
    // 2. Classes on weekdays for students; shifts at her workplace (more when money is tight).
    if i.timetable {
        for cl in &i.classes {
            put(&mut day, cl.clone());
        }
    } else if primary == "student" && !weekend {
        let place = if rng.frand() < 0.5 { "lecture" } else { "school" };
        put(&mut day, block(540, 720, place, "class", "schedule", "", 0));
        if rng.frand() < 0.6 {
            put(&mut day, block(810, 960, "lecture", "class", "schedule", "", 0));
        }
    }
    let shift_days = (if primary == "student" { 3 } else { 5 }) + if i.money_stress > 60.0 { 2 } else { 0 };
    // No shift on the day her workplace is closed (the library on Mondays: she "worked" there and asked to be picked up).
    let closed = c.places.get(work).is_some_and(|p| p.closed_weekdays.contains(&i.weekday));
    if !work.is_empty() && rng.frand() < shift_days as f32 / 7.0 && !closed {
        // A shift from the catalogue's hours when known, else an evening shift.
        let (mut s, mut e) = (1020, 1320);
        if let Some((from, to)) = c.places.get(work).and_then(|p| p.open.first()) {
            s = ((*from * 60.0) as i32).max(if primary == "student" && !weekend { 1020 } else { 600 });
            e = (s + 300).min((*to * 60.0) as i32);
        }
        let mut w = block(s, e, work, "work", "occupation", "", 0);
        w.job_id = job_id.into();
        put(&mut day, w);
    }
    // 3. Meals, cheaper when money is tight; when a class or shift sits on the usual hour, just before or after it.
    let budget = (if i.money_stress > 60.0 {
        crate::region::amount("goods", 13)
    } else if i.money_stress > 30.0 {
        crate::region::amount("goods", 25)
    } else if i.wealth >= crate::region::amount("cash", 30000) {
        crate::region::amount("goods", 90)
    } else {
        crate::region::amount("goods", 55)
    }) as i32;
    let lunch = if i.money_stress > 50.0 || (primary == "student" && !weekend) {
        "cafeteria".to_string()
    } else {
        eat_out(rng.frand(), budget, &[("restaurant", 0.35), ("department", 0.25), ("fastfood", 0.15), ("cafe", 0.1), ("sushi", 0.08), ("yakiniku", 0.07)]).to_string()
    };
    let meal = |day: &mut Vec<Block>, starts: &[i32], len: i32, place: &str, b: i32| {
        for s in starts {
            if put(day, block(*s, s + len, place, "meal", "need", "", b)) {
                return;
            }
        }
    };
    // Breakfast is not the convenience store at 07:10 for everybody (seven heroines stood in it at once): at home, the
    // store, the cafeteria (students on weekdays) or the cafe, at a time of her own; the cafe opens at 08:00.
    let breakfast = if i.money_stress > 50.0 {
        home.clone()
    } else {
        let r = rng.frand();
        if r < 0.35 {
            home.clone()
        } else if r < 0.65 {
            "conveni".to_string()
        } else if primary == "student" && !weekend {
            "cafeteria".to_string()
        } else if r < 0.83 {
            "cafe".to_string()
        } else {
            "breakfast".to_string()
        }
    };
    let morning: &[i32] = match (rng.frand() * 3.0) as i32 { 0 => &[420, 450, 480], 1 => &[450, 480, 510], _ => &[480, 510, 450] };
    let mut morning: Vec<i32> = morning.iter().copied().filter(|s| breakfast != "cafe" || *s >= 480).collect();
    // A lunch date: her breakfast as early as she has it, and light (lighten_before below); none when she is not hungry.
    let lunch_date = i.promises.iter().any(|p| meal_with_him(c, &p.place, p.start, LUNCH_WINDOW));
    if lunch_date {
        morning.sort();
    }
    let breakfast_date = i.promises.iter().any(|p| meal_with_him(c, &p.place, p.start, BREAKFAST_WINDOW));
    if !breakfast_date && (!lunch_date || i.satiety < SKIP_BREAKFAST_SATIETY) {
        meal(&mut day, &morning, 30, &breakfast, budget.min(crate::region::amount("goods", 17) as i32));
    }
    // A lunch or dinner date with him is that meal: she does not eat it alone first (dinner at 17:30, then the 20:00
    // dinner date with him full).
    let eats_with_him = |w: (i32, i32)| i.promises.iter().any(|p| meal_with_him(c, &p.place, p.start, w));
    // Nor a late lunch just before one: three hours at least before a meal date (lunch at 16:15 after her shift, and the
    // 18:00 dinner date with him full).
    let before_date = |s: i32| !i.promises.iter().any(|p| p.start > s && p.start < s + 180 && [LUNCH_WINDOW, DINNER_WINDOW].iter().any(|w| meal_with_him(c, &p.place, p.start, *w)));
    if !eats_with_him(LUNCH_WINDOW) {
        // A shift or class over the lunch hours: as soon as it ends (爱丽丝's 10:00-15:00 shift at the drink shop: lunch only
        // at 16:15, seven hours after breakfast, c-conquest 2026-11-18), before the late 16:15.
        let mut starts: Vec<i32> = vec![720, 660, 780];
        for b in day.iter().filter(|b| (b.kind == "work" || b.kind == "class") && b.end > LUNCH_WINDOW.0 && b.end < 975) {
            if !starts.contains(&b.end) {
                starts.push(b.end);
            }
        }
        starts.push(975);
        let starts: Vec<i32> = starts.into_iter().filter(|s| before_date(*s)).collect();
        meal(&mut day, &starts, 60, &lunch, budget);
    }
    // Dinner is not one restaurant for everybody (all ten heroines sat in it at 18:00): a student on a weekday often
    // eats at the cafeteria (open until 19:00), a small budget skips the restaurant, and the hour moves a little.
    let dinner = if i.money_stress > 50.0 {
        "conveni"
    } else {
        let r = rng.frand();
        let student_day = primary == "student" && !weekend;
        if student_day && r < 0.4 {
            "cafeteria"
        } else if budget < crate::region::amount("goods", 40) as i32 && r < 0.75 {
            if student_day { "cafeteria" } else { "department" }
        } else {
            // The rest of her draw over the places to eat out (the same r: no extra draw, so seeds keep their days).
            eat_out(r, budget, &[("restaurant", 0.45), ("department", 0.17), ("fastfood", 0.1), ("sushi", 0.1), ("yakiniku", 0.08), ("cafe", 0.1)])
        }
    };
    let starts: &[i32] = match (rng.frand() * 3.0) as i32 { 0 => &[1050, 1080, 1020, 960, 1320], 1 => &[1080, 1110, 1020, 960, 1290], _ => &[1110, 1080, 1050, 960, 1290] };
    // The cafeteria closes at 19:00: only the starts that end by then.
    let starts: Vec<i32> = starts.iter().copied().filter(|s| dinner != "cafeteria" || s + 60 <= 1140).collect();
    // Not two meals two hours apart: Raiden worked through lunch, ate it at 16:15 after her shift and had dinner at 18:15.
    // Dinner comes three hours after her lunch at least (a later start of the list, or none at a place closing early).
    let lunch_end = day.iter().filter(|b| b.kind == "meal" && b.source == "need" && b.start >= LUNCH_WINDOW.0 && b.start < 1000).map(|b| b.end).max();
    let starts: Vec<i32> = starts.into_iter().filter(|s| lunch_end.map_or(true, |e| *s >= e + MEAL_GAP)).collect();
    if !eats_with_him(DINNER_WINDOW) {
        meal(&mut day, &starts, 60, dinner, budget);
    }
    for p in &i.promises {
        lighten_before(c, &mut day, &p.place, p.start);
    }
    // 4. Jealous: she turns up where he usually is.
    if !i.stalk_place.is_empty() {
        put(&mut day, block(1170, 1230, &i.stalk_place, "encounter", "jealousy", "", 0));
    }
    // 5. Free time: favourite places, or rest when tired, or home.
    let mut fav: Vec<String> = i.profile.get("favorite_places").and_then(Value::as_array).map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    if fav.is_empty() {
        fav = vec!["cafe".into(), "park".into(), "bookstore".into()];
    }
    if i.rainy {
        fav.retain(|p| p != "park" && p != "playground" && p != "shrine");
        if fav.is_empty() {
            fav.push("cafe".into());
        }
    }
    if i.exam_week && primary == "student" {
        fav = vec!["library".into()];
    }
    let mut start = 420;
    while start < 1410 {
        let end = start + 60;
        if day.iter().any(|x| start < x.end && x.start < end) {
            start += 60;
            continue;
        }
        if i.energy < 30.0 && rng.frand() < 0.6 {
            put(&mut day, block(start, end, &home, "rest", "need", "", 0));
            start += 60;
            continue;
        }
        let roll = rng.frand();
        if roll < 0.35 {
            put(&mut day, block(start, end, "", "leisure", "template", "walk", 0));
        } else if roll < 0.8 {
            let place = fav[rng.rand_range(0, fav.len() as i32 - 1) as usize].clone();
            put(&mut day, block(start, end, &place, "leisure", "favorite", "", if i.money_stress > 60.0 { 0 } else { crate::region::amount("goods", 150) as i32 }));
        } else {
            put(&mut day, block(start, end, &home, "rest", "template", "", 0));
        }
        start += 60;
    }
    day.sort_by_key(|b| b.start);
    day
}

// ------------------------------------------------------------------------------------------------ everyone's own day

/// A gap this long after a meal is not eaten through: she leaves and walks (settle).
const MEAL_GAP_WALK: i32 = 30;

fn fixed(b: &Block) -> bool {
    b.kind == "class" || b.kind == "work" || b.kind == "promise" || b.kind == "encounter" || (b.kind == "sleep" && b.start > 0)
}

/// Fixed blocks win; movable ones are trimmed round them, gaps go to the block before, slivers are dropped.
fn settle(day: &mut Vec<Block>, wake: i32) {
    day.sort_by_key(|b| b.start);
    let mut out: Vec<Block> = Vec::new();
    for mut b in day.drain(..) {
        let f = fixed(&b);
        if !f && !(b.kind == "sleep" && b.start == 0) {
            b.start = b.start.max(wake);
        }
        if let Some(prev) = out.last_mut() {
            if b.start < prev.end {
                // A fixed block wins over a movable one, and a meal over free time: the one before is cut short.
                let meal_over_free = b.kind == "meal" && prev.kind != "meal" && !fixed(prev) && b.start > prev.start;
                if (f && !fixed(prev)) || meal_over_free {
                    prev.end = b.start;
                    if prev.end - prev.start < 15 {
                        out.pop();
                    }
                } else {
                    b.start = prev.end;
                }
            }
        }
        if b.end - b.start >= 15 {
            out.push(b);
        }
    }
    // Close gaps: a movable block runs on until the next one begins. Not a meal past half an hour: the gap after it is a
    // walk (Raiden's late lunch at 16:28 ran on to 18:22, two hours at the restaurant full; lunches of 1 h 45 at the
    // cafeteria, a dinner of 2 h at the department store).
    let mut closed: Vec<Block> = Vec::with_capacity(out.len());
    for k in 0..out.len() {
        let mut b = out[k].clone();
        if let Some(next) = out.get(k + 1) {
            if b.end < next.start && !fixed(&b) {
                if b.kind == "meal" && next.start - b.end >= MEAL_GAP_WALK {
                    let walk = block(b.end, next.start, "", "leisure", "template", "walk", 0);
                    closed.push(b);
                    closed.push(walk);
                    continue;
                }
                b.end = next.start;
            }
        }
        closed.push(b);
    }
    // Out and straight back: a short walk between two blocks at the same place is not taken. 刻晴 and 贞德·Alter woke at
    // 08:36 and 08:41 in the dorm, walked out onto the street for twenty minutes and were brought back for breakfast at
    // the dorm at 09:01 (R17-1). She stays in and rests there instead.
    for k in 1..closed.len().saturating_sub(1) {
        let (before, after) = (closed[k - 1].place.clone(), closed[k + 1].place.clone());
        let b = &mut closed[k];
        if b.kind == "leisure" && b.place.is_empty() && b.end - b.start < MEAL_GAP_WALK && !before.is_empty() && before == after {
            b.place = before;
            b.kind = "rest".into();
            b.activity.clear();
        }
    }
    *day = closed;
}

/// Puts b into the day over free time only (no fixed block in the way); what it covers is cut round it.
fn insert(day: &mut Vec<Block>, b: &Block) -> bool {
    if day.iter().any(|x| x.start < b.end && b.start < x.end && (fixed(x) || x.kind == "sleep" || x.kind == "social")) {
        return false;
    }
    let mut out = Vec::new();
    for x in day.iter() {
        if !(x.start < b.end && b.start < x.end) {
            out.push(x.clone());
            continue;
        }
        if x.start < b.start {
            let mut head = x.clone();
            head.end = b.start;
            if head.end - head.start >= 15 {
                out.push(head);
            }
        }
        if x.end > b.end {
            let mut tail = x.clone();
            tail.start = b.end;
            if tail.end - tail.start >= 15 {
                out.push(tail);
            }
        }
    }
    out.push(b.clone());
    out.sort_by_key(|x| x.start);
    *day = out;
    true
}

#[derive(Deserialize, Debug, Clone, Default)]
struct Heroine {
    actor: i32,
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    profile: Value,
    relation: Relation,
    #[serde(default)]
    invest_total: i64,
    #[serde(default)]
    intent: String,
    #[serde(default)]
    academic: Option<Value>,
    /// Today's appointments with him: minute of the day and place.
    #[serde(default)]
    promises: Vec<Block>,
    /// Her pregnancy today (pregnancy.rs view, the street asks preg_day first): heavy, she rests more; the day she
    /// gives birth, she stays home.
    #[serde(default)]
    pregnancy: Value,
    #[serde(default)]
    company_place: String,
    #[serde(default)]
    company_role: String,
}

/// Campus: today's classes from her timetable (rolled for attendance) and her own study; true when she has a record.
fn campus_blocks(h: &Heroine, day: i32) -> (bool, Vec<Block>) {
    let Some(a) = h.academic.as_ref().filter(|a| !a.get("dept").and_then(Value::as_str).unwrap_or("").is_empty()) else { return (false, Vec::new()) };
    let mut out = Vec::new();
    if a.get("status").and_then(Value::as_str) != Some("enrolled") {
        return (true, out);
    }
    let civil = campus::civil_day(day);
    let (term, phase) = campus::term_at(civil);
    if phase == Phase::Break || a.get("term").and_then(Value::as_str) != Some(term.key.as_str()) {
        return (true, out);
    }
    let weekday = date(day, 12.0).weekday as i32;
    let mut rng = RandomStream::new(day.wrapping_mul(31).wrapping_add(h.actor.wrapping_mul(977)));
    let num = |s: &str, f: &str| h.profile.get(s).and_then(|x| x.get(f)).and_then(Value::as_f64).map(|v| v as i32).unwrap_or(50) as f32;
    let (competence, drive) = (num("occupation", "competence"), num("traits", "competitiveness"));
    let r = &h.relation;
    let low = r.emotion_intensity > 0.2 && (r.emotion == "低落" || r.emotion == "疲倦");
    let attend = (0.45 + competence / 400.0 + drive / 500.0 - if low { 0.2 } else { 0.0 }).clamp(0.3, 0.92);
    // Her own study: an evening at the library or at home, nearly every day before exams.
    let cram = phase != Phase::Classes || (civil >= term.midterm - 7 && civil < term.midterm) || civil >= term.fin - 7;
    if rng.frand() < (0.12 + drive / 400.0 + competence / 600.0 + if cram { 0.45 } else { 0.0 } - if low { 0.1 } else { 0.0 }).clamp(0.05, 0.95) {
        let home = Some(pstr(&h.profile, None, "home_place_id")).filter(|x| !x.is_empty()).unwrap_or("girls_dorm");
        let place = if (1..=5).contains(&weekday) && rng.frand() < 0.6 { "library" } else { home };
        out.push(block(1140, if cram { 1320 } else { 1260 }, place, "study", "timetable", "study", 0));
    }
    if phase != Phase::Classes || weekday >= 5 {
        return (true, out);
    }
    const SLOT_START: [i32; 2] = [540, 810];
    const SLOT_END: [i32; 2] = [720, 990];
    for cl in a.get("courses").and_then(Value::as_array).into_iter().flatten() {
        let n = |k: &str| cl.get(k).and_then(Value::as_i64).unwrap_or(0) as i32;
        if n("weekday") != weekday || rng.frand() > attend {
            continue;
        }
        let slot = n("slot").clamp(0, 1) as usize;
        let building = cl.get("building").and_then(Value::as_str).unwrap_or("");
        out.push(block(SLOT_START[slot], SLOT_END[slot], building, "class", "timetable", &format!("class{}_{}", n("floor"), n("room")), 0));
    }
    (true, out)
}

/// The whole street's plans for a day. Request: day, now (game minute), haunt, bond_heat [[key, heat]...], doors
/// {place: [x, y]}, place_names, heroines.
pub fn plan_all(c: &Catalog, r: &Value) -> Result<Value, String> {
    let day = r.get("day").and_then(Value::as_i64).ok_or("missing_field: day")? as i32;
    let now = r.get("now").and_then(Value::as_i64).unwrap_or(0);
    let haunt = r.get("haunt").and_then(Value::as_str).unwrap_or("").to_string();
    let heroines: Vec<Heroine> = serde_json::from_value(r.get("heroines").cloned().unwrap_or(json!([]))).map_err(|e| format!("heroines: {e}"))?;
    let bonds: Vec<(String, f32)> = serde_json::from_value(r.get("bond_heat").cloned().unwrap_or(json!([]))).unwrap_or_default();
    let doors: BTreeMap<String, (f32, f32)> = serde_json::from_value(r.get("doors").cloned().unwrap_or(json!({}))).unwrap_or_default();
    let names: BTreeMap<String, String> = serde_json::from_value(r.get("place_names").cloned().unwrap_or(json!({}))).unwrap_or_default();
    let weekday = date(day, 8.0).weekday as i32;
    let exam_week = crate::events::is_exam(day);
    let mut fx = Effects::default();
    let mut plans: Vec<(i32, Vec<Block>)> = Vec::new();
    for h in &heroines {
        let (stress, _) = crate::mind::money_stress(&h.relation, &h.profile);
        let mut stress = stress;
        // Tomorrow's intent from last night's reflection.
        if h.intent == "more_shifts" || h.intent == "save_money" {
            stress = stress.max(70.0);
        }
        let mut stalk = String::new();
        if h.intent == "seek_player" && !haunt.is_empty() {
            stalk = haunt.clone();
        }
        if crate::bias::peak_jealousy(&h.relation).0 >= 61.0 {
            stalk = haunt.clone();
        }
        // As long as they said ("the whole Saturday with you": she took no shift that day), else an hour and a half.
        let promises = h.promises.iter().map(|p| block(p.start, if p.end > p.start { p.end.min(1440) } else { p.start + 90 }, &p.place, "promise", "promise", "", 0)).collect();
        let (timetable, classes) = campus_blocks(h, day);
        let inputs = Inputs {
            profile: &h.profile,
            weekday,
            money_stress: stress,
            energy: if h.pregnancy["heavy"] == true { h.relation.energy.min(25.0) } else { h.relation.energy },
            satiety: h.relation.satiety,
            wealth: h.relation.cash.max(0) + h.relation.bank + h.invest_total,
            promises,
            stalk_place: stalk,
            rainy: false,
            exam_week,
            company_place: h.company_place.clone(),
            company_role: h.company_role.clone(),
            classes,
            timetable,
            seed: day.wrapping_mul(7919).wrapping_add(h.actor.wrapping_mul(104729)),
        };
        let mut plan = plan_day(&inputs, c);
        if h.pregnancy["days_since_birth"] == 0 {
            let home = Some(pstr(&h.profile, None, "home_place_id")).filter(|x| !x.is_empty()).unwrap_or("girls_dorm").to_string();
            plan = vec![block(0, 420, &home, "sleep", "template", "", 0), block(420, 1380, &home, "rest", "birth", "", 0), block(1380, 1440, &home, "sleep", "template", "", 0)];
        }
        fx.log(format!("Street plan day {day} actor {}: {}", h.actor, summary(&plan)));
        plans.push((h.actor, plan));
    }
    // Everyone's own morning: up between 06:30 and 09:00 (an hour before an early fixed block at the latest), breakfast
    // once up, free time slid by her own few minutes.
    let mut wakes: BTreeMap<i32, i32> = BTreeMap::new();
    for (actor, plan) in plans.iter_mut() {
        let mut rng = RandomStream::new(day.wrapping_mul(31337).wrapping_add(actor.wrapping_mul(977)));
        let mut wake = 390 + rng.rand_range(0, 150);
        for b in plan.iter() {
            if fixed(b) && b.start < 720 {
                wake = wake.min((b.start - 60).max(390));
            }
        }
        let slide = rng.rand_range(0, 45);
        for b in plan.iter_mut() {
            if b.kind == "sleep" && b.start == 0 {
                b.end = wake;
                continue;
            }
            if fixed(b) {
                continue;
            }
            if b.kind == "meal" && b.start < 540 {
                b.start = wake + rng.rand_range(10, 25);
                b.end = b.start + 30;
                continue;
            }
            let len = b.end - b.start;
            b.start += if b.kind == "meal" { rng.rand_range(-15, 20) } else { slide };
            b.end = b.start + len;
        }
        settle(plan, wake);
        wakes.insert(*actor, wake);
    }
    let actor_of = |id: &str| heroines.iter().find(|h| h.id == id).map(|h| h.actor);
    // The best friends (if any pair is close enough) share the morning: she wakes with her friend and goes along.
    let mut morning_pair = json!(null);
    {
        let mut best = 60.0f32;
        let mut key = String::new();
        for (k, v) in &bonds {
            if *v >= best {
                best = *v;
                key = k.clone();
            }
        }
        if let Some((ida, idb)) = key.split_once('|') {
            if let (Some(a), Some(b)) = (actor_of(ida), actor_of(idb)) {
                if plans.iter().any(|p| p.0 == a) && plans.iter().any(|p| p.0 == b) {
                    let from = wakes[&a];
                    let theirs: Vec<Block> = plans.iter().find(|p| p.0 == a).unwrap().1.iter().filter(|x| !fixed(x) && x.start >= from && x.start < 720 && x.kind != "sleep" && !(x.kind == "meal" && x.start >= 600)).map(|x| Block { end: x.end.min(720), ..x.clone() }).filter(|x| x.end - x.start >= 15).collect();
                    let mine = &mut plans.iter_mut().find(|p| p.0 == b).unwrap().1;
                    // Her own lunch stays hers; the rest of the morning follows her friend.
                    let lunch = |x: &Block| x.kind == "meal" && x.start >= 600;
                    mine.retain(|x| lunch(x) || !(!fixed(x) && x.start < 720 && x.end > from && !(x.kind == "sleep" && x.start == 0)));
                    for x in mine.iter_mut() {
                        if x.kind == "sleep" && x.start == 0 {
                            x.end = from;
                        }
                    }
                    mine.extend(theirs);
                    settle(mine, from);
                    morning_pair = json!([a, b]);
                    fx.log(format!("Street plan: actors {a} and {b} (bond {best:.0}) spend the morning together"));
                }
            }
        }
    }
    // Errands: now and then a free hour goes to a quick errand.
    let rainy = raining_at(day, 900);
    for (actor, plan) in plans.iter_mut() {
        let mut rng = RandomStream::new(day.wrapping_mul(4447).wrapping_add(actor.wrapping_mul(613)));
        if rng.frand() >= 0.45 {
            continue;
        }
        let free: Vec<usize> = plan.iter().enumerate().filter(|(_, x)| x.kind == "leisure" && x.start >= 600 && x.end <= 1200).map(|(k, _)| k).collect();
        if free.is_empty() {
            continue;
        }
        const SHOPS: [&str; 4] = ["conveni", "bookstore", "department", "conveni"];
        let k = free[rng.rand_range(0, free.len() as i32 - 1) as usize];
        let x = &mut plan[k];
        x.kind = "errand".into();
        x.place = SHOPS[rng.rand_range(0, 3) as usize].into();
        x.source = "errand".into();
        x.budget = crate::region::amount("goods", 60) as i32;
        x.end = x.end.min(x.start + 40);
    }
    // Friends meet: up to three pairs who get on (bond heat 40+) spend an hour together, if both are free then.
    {
        let mut list: Vec<(String, f32)> = bonds.iter().filter(|b| b.1 >= 40.0).cloned().collect();
        list.sort_by(|l, r| r.1.partial_cmp(&l.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut rng = RandomStream::new(day.wrapping_mul(1999).wrapping_add(7));
        let mut busy: Vec<i32> = Vec::new();
        let mut met = 0;
        for (key, heat) in &list {
            if met >= 3 {
                break;
            }
            let Some((fa, fb)) = key.split_once('|') else { continue };
            let (Some(a), Some(b)) = (actor_of(fa), actor_of(fb)) else { continue };
            if !plans.iter().any(|p| p.0 == a) || !plans.iter().any(|p| p.0 == b) || busy.contains(&a) || busy.contains(&b) {
                continue;
            }
            const SPOTS: [&str; 4] = ["cafe", "restaurant", "department", "park"];
            let mut meet = block(0, 0, SPOTS[rng.rand_range(0, if rainy { 2 } else { 3 }) as usize], "social", "friends", "", crate::region::amount("goods", 80) as i32);
            for hour in [19, 15, 20, 16, 13] {
                meet.start = hour * 60 + rng.rand_range(0, 2) * 10;
                meet.end = meet.start + 60;
                let mut da = plans.iter().find(|p| p.0 == a).unwrap().1.clone();
                let mut db = plans.iter().find(|p| p.0 == b).unwrap().1.clone();
                if insert(&mut da, &meet) && insert(&mut db, &meet) {
                    plans.iter_mut().find(|p| p.0 == a).unwrap().1 = da;
                    plans.iter_mut().find(|p| p.0 == b).unwrap().1 = db;
                    busy.push(a);
                    busy.push(b);
                    met += 1;
                    fx.log(format!("Street plan: actors {a} and {b} meet at {} {:02}:{:02} (bond {heat:.0})", meet.place, meet.start / 60, meet.start % 60));
                    break;
                }
            }
        }
    }
    // Classes, shifts and promises: she sets off in time to be there 1-10 minutes early (2.75 m a game minute).
    for (actor, plan) in plans.iter_mut() {
        let mut rng = RandomStream::new(day.wrapping_mul(7717).wrapping_add(actor.wrapping_mul(131)));
        let mut early = Vec::new();
        for k in 1..plan.len() {
            let (f, before) = (&plan[k], &plan[k - 1]);
            if !(f.kind == "class" || f.kind == "work" || f.kind == "promise") || f.place.is_empty() || before.place == f.place {
                continue;
            }
            let metres = match (doors.get(&f.place), doors.get(&before.place).filter(|_| !before.place.is_empty())) {
                (Some(to), Some(from)) => ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt() / 100.0 * 1.3,
                _ => 22.0,
            };
            let walk = ((metres / (110.0 / 100.0 * 60.0 / 24.0)).ceil() as i32).clamp(3, 60);
            let leave = (f.start - walk - rng.rand_range(1, 10)).max(before.start + 10);
            if leave >= f.start {
                continue;
            }
            let mut go = f.clone();
            go.start = leave;
            go.end = f.start;
            go.source = "early".into();
            early.push(go);
        }
        for go in early {
            for x in plan.iter_mut() {
                if x.start < go.start && x.end > go.start && !fixed(x) {
                    x.end = go.start;
                }
            }
            plan.push(go);
        }
        plan.sort_by_key(|b| b.start);
    }
    // Outdoor free time in the rain moves indoors (or home). To the indoor place the fewest others are moved to at that
    // time: a stream seeded actor*31+start drew its first number almost the same for every girl, and on a rainy
    // afternoon five of them sat in the one small bookstore.
    let mut moved: Vec<(String, i32, i32)> = Vec::new();
    for (actor, plan) in plans.iter_mut() {
        let home = heroines.iter().find(|h| h.actor == *actor).map(|h| pstr(&h.profile, None, "home_place_id").to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| "girls_dorm".into());
        for b in plan.iter_mut() {
            if b.kind != "leisure" && b.kind != "social" && b.kind != "errand" {
                continue;
            }
            let outdoor = b.place.is_empty() || b.place == "park" || b.place == "playground" || b.place == "shrine";
            if !outdoor || !raining_at(day, b.start) {
                continue;
            }
            const INDOOR: [&str; 4] = ["cafe", "library", "bookstore", "department"];
            let go_home = b.kind == "leisure" && RandomStream::new(actor.wrapping_mul(97).wrapping_add(b.start)).frand() < 0.3;
            b.place = if go_home {
                home.clone()
            } else {
                let mut ties = RandomStream::new(actor.wrapping_mul(31).wrapping_add(b.start));
                let _ = ties.frand(); // the first number follows the seed too closely
                let offset = ties.rand_range(0, INDOOR.len() as i32 - 1) as usize;
                let crowd = |p: &str| moved.iter().filter(|(q, s, e)| q == p && *s < b.end && *e > b.start).count();
                (0..INDOOR.len()).map(|k| INDOOR[(k + offset) % INDOOR.len()]).min_by_key(|p| crowd(p)).unwrap().into()
            };
            if !go_home {
                moved.push((b.place.clone(), b.start, b.end));
            }
            if go_home {
                b.kind = "rest".into();
            }
            b.source = "rain".into();
        }
    }
    // Pickup: a friend or lover with class or work ending in the evening may ask him to come for her.
    let mut pickups = Vec::new();
    // His evening is one person's: two girls asking him to come for them both at 17:00 in different places (and a
    // meeting he already has at 17:30) left him a promise he could not keep. Within 90 minutes of a meeting he
    // already has, or of a pickup already asked for, nobody asks.
    let mut taken: Vec<i64> = r.get("his_meetings").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let mut text_rng = RandomStream::new(r.get("seed").and_then(Value::as_i64).unwrap_or(0) as i32);
    for (actor, plan) in &plans {
        let Some(h) = heroines.iter().find(|h| h.actor == *actor) else { continue };
        let rel = &h.relation;
        if rel.stage == "stranger" || rel.liking() < 45.0 {
            continue;
        }
        let mut rng = RandomStream::new(day.wrapping_mul(911).wrapping_add(actor.wrapping_mul(53)));
        if rng.frand() >= if rel.stage == "lover" { 0.3 } else { 0.12 } {
            continue;
        }
        for b in plan {
            if !(b.kind == "class" || b.kind == "work") || b.end < 1020 || b.end > 1320 || b.place.is_empty() {
                continue;
            }
            // Class until five and her shift from five: nothing to come for her for ("五点到了。我先去打工").
            if plan.iter().any(|n| (n.kind == "class" || n.kind == "work") && n.start >= b.end && n.start < b.end + 30) {
                continue;
            }
            let Some(place_name) = names.get(&b.place) else { break };
            let start = day as i64 * 1440 + b.end as i64;
            if start <= now + 60 || taken.iter().any(|t| (t - start).abs() < 90) {
                break;
            }
            taken.push(start);
            pickups.push(json!({"actor": actor, "place": b.place, "start": start, "grace": 20, "label": crate::tr::m("plan.go_pick_up", &[("place", crate::tr::a(&place_name)), ("name", crate::tr::a(&h.name)), ("hour", crate::tr::a(&(b.end / 60))), ("minute", crate::tr::a(&(b.end % 60)))])}));
            let delay = text_rng.frand_range(20.0, 90.0);
            fx.text(&h.id, &crate::tr::m("plan.pickup_offer_end_time", &[("activity", crate::tr::a(&(if b.kind == "class" { crate::tr::t("plan.class_label") } else { crate::tr::t("plan.part_time_job") }))), ("hour", crate::tr::a(&(b.end / 60))), ("minute", crate::tr::a(&(b.end % 60))), ("place", crate::tr::a(&place_name))]), "pickup", delay);
            fx.log(format!("Street pickup: actor {actor} asks to be picked up at {} {:02}:{:02}", b.place, b.end / 60, b.end % 60));
            break;
        }
    }
    // Last, whatever moved a block (her own minutes, leaving early, the rain): it stays within the place's hours.
    for (actor, plan) in plans.iter_mut() {
        within_hours(plan, c, weekday);
        let fav: Vec<String> = heroines.iter().find(|h| h.actor == *actor).and_then(|h| h.profile.get("favorite_places")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        let birth = heroines.iter().any(|h| h.actor == *actor && h.pregnancy["days_since_birth"] == 0);
        if !birth {
            out_of_the_dorm(plan, c, day, weekday, &fav);
        }
    }
    for (actor, plan) in &plans {
        fx.log(format!("Street plan staggered day {day} actor {actor}: {}", summary(plan)));
    }
    let plans: serde_json::Map<String, Value> = plans.into_iter().map(|(a, p)| (a.to_string(), json!(p))).collect();
    Ok(json!({"plans": plans, "morning_pair": morning_pair, "pickups": pickups, "effects": fx.into_value()}))
}

/// A block at a place with hours ends when it closes and starts when it opens: her dinner at the cafeteria slid from
/// 18:00 to 18:15-19:15 and she sat eating in it, closed at 19:00, while he was told it was closed. A block that does
/// not overlap the hours at all is left for the day's tick (plan_alternative); one cut below 10 minutes goes, the gap
/// is street time.
fn within_hours(plan: &mut Vec<Block>, c: &Catalog, weekday: i32) {
    plan.retain_mut(|b| {
        if b.place.is_empty() || b.kind == "sleep" || b.kind == "rest" || b.kind == "promise" {
            return true;
        }
        let Some(p) = c.places.get(&b.place) else { return true };
        let hours = if weekday >= 5 && !p.weekend_open.is_empty() { &p.weekend_open } else { &p.open };
        if hours.is_empty() || p.closed_weekdays.contains(&weekday) {
            return true;
        }
        let Some((from, to)) = hours.iter().map(|(f, t)| ((f * 60.0) as i32, (t * 60.0) as i32)).find(|(f, t)| b.start < *t && b.end > *f) else { return true };
        b.start = b.start.max(from);
        b.end = b.end.min(to);
        b.end - b.start >= 10
    });
}

/// Awake, she is not out of his reach for longer than this on end: upstairs in the girls' dorm he cannot go (her meals
/// are in the lounge, where he can sit with her). Rest, rain and spare hours at home added up: 早濑优香 07:00-12:12 on
/// day 51, 爱丽丝 five hours on two days (c-conquest, 2026-11-18).
pub const OUT_OF_REACH_MAX: i32 = 180;

fn out_of_reach(b: &Block) -> bool {
    b.place == "girls_dorm" && b.kind != "sleep" && b.kind != "meal"
}

/// The longest awake stretch out of his reach in a day (OUT_OF_REACH_MAX), in minutes.
pub fn longest_out_of_reach(plan: &[Block]) -> i32 {
    let (mut best, mut run, mut end) = (0, 0, i32::MIN);
    let mut sorted: Vec<&Block> = plan.iter().collect();
    sorted.sort_by_key(|b| b.start);
    for b in sorted {
        if !out_of_reach(b) {
            if b.end > b.start {
                run = 0;
            }
            continue;
        }
        if b.start > end {
            run = 0;
        }
        run += b.end - b.start.max(end);
        end = end.max(b.end);
        best = best.max(run);
    }
    best
}

/// A stretch at home longer than OUT_OF_REACH_MAX goes on somewhere he can find her: a favourite place, else a cafe,
/// the library, a bookstore or the department store, open the whole time (indoors in the rain), else a walk.
fn out_of_the_dorm(plan: &mut Vec<Block>, c: &Catalog, day: i32, weekday: i32, fav: &[String]) {
    plan.sort_by_key(|b| b.start);
    let (mut run, mut end) = (0, i32::MIN);
    let mut k = 0;
    while k < plan.len() {
        let b = plan[k].clone();
        if !out_of_reach(&b) {
            if b.end > b.start {
                run = 0;
            }
            k += 1;
            continue;
        }
        if b.start > end {
            run = 0;
        }
        let len = b.end - b.start;
        if run + len <= OUT_OF_REACH_MAX {
            run += len;
            end = b.end;
            k += 1;
            continue;
        }
        let cut = b.start + (OUT_OF_REACH_MAX - run).max(0);
        let open_all = |p: &str| (cut..b.end).step_by(30).chain(std::iter::once(b.end - 1)).all(|m| c.place_open(p, m as f64 / 60.0, weekday));
        let rain = (cut..b.end).step_by(30).any(|m| raining_at(day, m));
        const PUBLIC: [&str; 5] = ["cafe", "library", "bookstore", "department", "park"];
        let place = fav.iter().map(String::as_str).chain(PUBLIC).filter(|p| *p != "girls_dorm" && !p.is_empty()).filter(|p| !(rain && matches!(*p, "park" | "playground" | "shrine"))).find(|p| open_all(p)).unwrap_or("");
        let out = block(cut, b.end, place, "leisure", "reach", if place.is_empty() { "walk" } else { "" }, 0);
        if cut > b.start {
            plan[k].end = cut;
            plan.insert(k + 1, out);
            k += 2;
        } else {
            plan[k] = out;
            k += 1;
        }
        run = 0;
        end = i32::MIN;
    }
}

/// A day planned before OUT_OF_REACH_MAX (kept in the save, not planned again on load): the same split applied to it.
/// Request: day, actors {id: blocks}, favorites {id: [place]}. Answer: actors {id: blocks} for the plans it changed,
/// moved [id]. Her birth day (a "birth" block) is left as it is, like plan_all.
fn plan_reach(c: &Catalog, r: &Value) -> Result<Value, String> {
    let day = r.get("day").and_then(Value::as_i64).ok_or("missing_field: day")? as i32;
    let weekday = date(day, 8.0).weekday as i32;
    let actors: BTreeMap<String, Vec<Block>> = serde_json::from_value(r.get("actors").cloned().unwrap_or(json!({}))).map_err(|e| format!("actors: {e}"))?;
    let favorites: BTreeMap<String, Vec<String>> = serde_json::from_value(r.get("favorites").cloned().unwrap_or(json!({}))).unwrap_or_default();
    let mut fx = Effects::default();
    let (mut changed, mut moved) = (serde_json::Map::new(), Vec::new());
    for (id, plan) in actors {
        if plan.iter().any(|b| b.source == "birth") || longest_out_of_reach(&plan) <= OUT_OF_REACH_MAX {
            continue;
        }
        let before = longest_out_of_reach(&plan);
        let mut fixed = plan;
        out_of_the_dorm(&mut fixed, c, day, weekday, favorites.get(&id).map(Vec::as_slice).unwrap_or(&[]));
        fx.log(format!("Street plan: saved day {day} of {id} had {before} min at home on end, now {}", summary(&fixed)));
        changed.insert(id.clone(), serde_json::to_value(&fixed).map_err(|e| e.to_string())?);
        moved.push(json!(id));
    }
    Ok(json!({"actors": changed, "moved": moved, "effects": fx.into_value()}))
}

fn summary(plan: &[Block]) -> String {
    plan.iter().map(|x| format!("{:02}:{:02} {} {}", x.start / 60, x.start % 60, x.kind, if x.place.is_empty() { "street" } else { &x.place })).collect::<Vec<_>>().join(", ")
}

// ------------------------------------------------------------------------------------------------ through the day

/// A fixed block (class, work, a promise, the night) is only cut into when the need is really low.
fn fixed_block(b: Option<&Block>) -> bool {
    b.map(|b| b.kind == "class" || b.kind == "work" || b.kind == "promise" || b.kind == "sleep").unwrap_or(false)
}

#[derive(Deserialize, Debug, Clone)]
struct Tick {
    actor: i32,
    satiety: f32,
    energy: f32,
    hygiene: f32,
    #[serde(default)]
    block: Option<Block>,
    /// The block index she was in (-2 eating, -3 resting, -4 bathing when a cut-in held her).
    #[serde(default = "none")]
    previous: i32,
    #[serde(default)]
    bathing: bool,
    #[serde(default)]
    home: String,
}

fn none() -> i32 {
    -1
}

/// Every half second: urgent needs cut in before the plan (hungry eats until 50, worn out rests until 40, grimy
/// bathes until 80; a class, shift or promise only when it is really bad). Request: minute, cafeteria_open, heroines.
pub fn schedule_tick(r: &Value) -> Result<Value, String> {
    let minute = r.get("minute").and_then(Value::as_i64).unwrap_or(0) as i32;
    let cafeteria_open = r.get("cafeteria_open").and_then(Value::as_bool).unwrap_or(true);
    let ticks: Vec<Tick> = serde_json::from_value(r.get("heroines").cloned().unwrap_or(json!([]))).map_err(|e| format!("heroines: {e}"))?;
    let mut out = Vec::new();
    for t in ticks {
        let b = t.block.as_ref();
        let home = if t.home.is_empty() { "girls_dorm".to_string() } else { t.home.clone() };
        let mut urgent = Value::Null;
        let mut bathing = t.bathing;
        if t.satiety < if t.previous == -2 { 50.0 } else { 20.0 } && b.map(|b| b.kind != "meal").unwrap_or(true) && (!fixed_block(b) || t.satiety < 5.0) {
            urgent = json!({"index": -2, "block": block(minute, minute + 45, if cafeteria_open { "cafeteria" } else { "conveni" }, "meal", "", "", crate::region::amount("goods", 80) as i32)});
        } else if t.energy < if t.previous == -3 { 40.0 } else { 15.0 } && b.map(|b| b.kind != "sleep").unwrap_or(true) && (!fixed_block(b) || t.energy < 5.0) {
            urgent = json!({"index": -3, "block": block(minute, minute + 120, &home, "rest", "", "", 0)});
        } else {
            // Grimy (hygiene under 15) and free: home to wash first; clean again, or class, work or a promise begins.
            if bathing && (t.hygiene >= 80.0 || (fixed_block(b) && t.hygiene >= 5.0)) {
                bathing = false;
            } else {
                let free = b.map(|b| !(b.kind == "sleep" || b.kind == "class" || b.kind == "work" || b.kind == "promise")).unwrap_or(true);
                if bathing || (t.hygiene < 15.0 && free) {
                    urgent = json!({"index": -4, "block": block(minute, minute + 45, &home, "bath", "", "", 0), "starts": !bathing});
                    bathing = true;
                }
            }
        }
        out.push(json!({"actor": t.actor, "urgent": urgent, "bathing": bathing}));
    }
    Ok(json!({"heroines": out}))
}

/// What she orders when a meal block starts and she pays for it (Request: place, month, budget, seed, relation, profile).
/// What a meal that costs nothing fills (half of a proper one).
const FRUGAL_MEAL_SATIETY: f32 = 25.0;

pub fn meal(c: &Catalog, r: &Value) -> Result<Value, String> {
    let ctx = crate::heroine::Ctx::from_request(r)?;
    let place = r.get("place").and_then(Value::as_str).unwrap_or("");
    let mut rng = RandomStream::new(r.get("seed").and_then(Value::as_i64).unwrap_or(0) as i32);
    // Her stomach's share of the food (R3-269): satiety is 0..100 of it.
    let appetite = 100.0 / crate::needs::satiety_max(&ctx.profile);
    // Nothing she can pay for (broke after the fees, or nothing here within her budget): a meal that costs nothing (the
    // bread she brought, instant noodles in the dorm), not none at all: she stayed at 0 satiety for days, no money.
    let frugal = |rel: &crate::relation::Relation| {
        let mut fed = rel.clone();
        fed.satiety = (fed.satiety + FRUGAL_MEAL_SATIETY * appetite).clamp(0.0, 100.0);
        Ok(json!({"item": "frugal_meal", "name": crate::tr::t("plan.frugal_meal"), "price": 0, "frugal": true, "relation": fed.patch(rel)}))
    };
    let month = r.get("month").and_then(Value::as_i64).unwrap_or(1) as i32;
    let budget = r.get("budget").and_then(Value::as_i64).unwrap_or(0) as i32;
    // A light meal before a meal date (lighten): a small dish of what she likes here, or a little of what she brought.
    let item = if budget < 0 {
        let small: Vec<&catalog::Item> = c.items_at(place, month).into_iter()
            .filter(|it| it.consumable && it.price_of(&it.default_size()) <= (-budget).max(crate::region::amount("goods", 30) as i32))
            .filter(|it| it.effects.get("satiety").copied().unwrap_or(0.0) <= LIGHT_MEAL_FILL && catalog::taste_of(&ctx.profile, it, "", "") >= 0)
            .collect();
        if small.is_empty() {
            let mut fed = ctx.rel.clone();
            fed.satiety = (fed.satiety + LIGHT_MEAL_FILL * appetite).clamp(0.0, 100.0);
            return Ok(json!({"item": "frugal_meal", "name": crate::tr::t("plan.frugal_meal"), "price": 0, "frugal": true, "light": true, "relation": fed.patch(&ctx.rel)}));
        }
        small[rng.rand_range(0, small.len() as i32 - 1) as usize]
    } else {
        let Some(item) = catalog::pick_meal(c, place, month, &ctx.profile, budget, &mut rng) else {
            return frugal(&ctx.rel);
        };
        item
    };
    let price = item.price_of(&item.default_size());
    let mut rel = ctx.rel.clone();
    if rel.cash >= 0 && rel.cash < price as i64 {
        return frugal(&ctx.rel);
    }
    if rel.cash >= 0 {
        rel.cash -= price as i64;
    }
    for (k, v) in &item.effects {
        let f = match k.as_str() {
            "satiety" => &mut rel.satiety,
            "energy" => &mut rel.energy,
            "fun" => &mut rel.fun,
            _ => continue,
        };
        *f = (*f + v * if k == "satiety" { appetite } else { 1.0 }).clamp(0.0, 100.0);
    }
    Ok(json!({"item": item.id, "name": item.name, "price": price, "relation": rel.patch(&ctx.rel)}))
}

/// Several picks from one menu with one random stream (her meal and his at an activity). Request: place, month, budget,
/// seed, picks [profile or null, ...]. Answer: items [{id, name, price, effects} or null, ...].
pub fn meal_pick(c: &Catalog, r: &Value) -> Result<Value, String> {
    let place = r.get("place").and_then(Value::as_str).unwrap_or("");
    let month = r.get("month").and_then(Value::as_i64).unwrap_or(1) as i32;
    let budget = r.get("budget").and_then(Value::as_i64).unwrap_or(0) as i32;
    let mut rng = RandomStream::new(r.get("seed").and_then(Value::as_i64).unwrap_or(0) as i32);
    let items: Vec<Value> = r.get("picks").and_then(Value::as_array).into_iter().flatten().map(|profile| {
        catalog::pick_meal(c, place, month, profile, budget, &mut rng).map(|i| json!({"id": i.id, "name": i.name, "price": i.price_of(&i.default_size()), "effects": i.effects})).unwrap_or(Value::Null)
    }).collect();
    Ok(json!({"items": items}))
}

/// The place in her plan is closed: the nearest open place of the same kind, else home to rest. Not her shift: closed
/// is closed to customers, and staff work there before and while it opens (the day it is shut she has no shift,
/// plan_day). 爱丽丝's drink shop shift 10:00-15:00, and the early walk there from 09:49, became "rest at girls_dorm",
/// five hours upstairs where he cannot go, on two different days (c-conquest, 2026-11-18).
pub fn open_alternative(c: &Catalog, places: &PlacesTuning, r: &Value) -> Result<Value, String> {
    let b: Block = serde_json::from_value(r.get("block").cloned().ok_or("missing_field: block")?).map_err(|e| format!("block: {e}"))?;
    if b.kind == "work" {
        return Ok(json!({"block": b}));
    }
    let doors: BTreeMap<String, (f32, f32)> = serde_json::from_value(r.get("doors").cloned().unwrap_or(json!({}))).unwrap_or_default();
    let from: (f32, f32) = serde_json::from_value(r.get("from").cloned().unwrap_or(json!([0, 0]))).unwrap_or((0.0, 0.0));
    let hours = r.get("hours").and_then(Value::as_f64).unwrap_or(12.0);
    let weekday = r.get("weekday").and_then(Value::as_i64).unwrap_or(0) as i32;
    let label = &places.norms(&b.place).label;
    let mut best = f32::MAX;
    let mut alt = b.clone();
    for (id, door) in &doors {
        if *id == b.place || places.norms(id).label != *label || !c.place_open(id, hours, weekday) {
            continue;
        }
        let d = ((door.0 - from.0).powi(2) + (door.1 - from.1).powi(2)).sqrt();
        if d < best {
            best = d;
            alt.place = id.clone();
        }
    }
    // None of its kind open: a public place he can find her at (the nearest open), not home upstairs for the rest of the
    // block (OUT_OF_REACH_MAX); home only when nothing is open.
    if best == f32::MAX {
        const PUBLIC: [&str; 5] = ["cafe", "library", "bookstore", "department", "park"];
        for id in PUBLIC {
            let Some(door) = doors.get(id) else { continue };
            if b.place == id || !c.place_open(id, hours, weekday) {
                continue;
            }
            let d = ((door.0 - from.0).powi(2) + (door.1 - from.1).powi(2)).sqrt();
            if d < best {
                best = d;
                alt.place = id.into();
                alt.kind = "leisure".into();
            }
        }
    }
    if best == f32::MAX {
        alt.kind = "rest".into();
        let home = r.get("home").and_then(Value::as_str).unwrap_or("");
        alt.place = if home.is_empty() { "girls_dorm".into() } else { home.into() };
    }
    Ok(json!({"block": alt}))
}

/// Her next block is too far to reach before it ends (her walk, seen by him, at `pace` m a game minute along a way 1.3
/// times the straight line): a meal at the nearest open place she eats at, anything else free where she is (in a place;
/// on the street she goes on). A class, shift, promise or the night is kept. 刻晴 left the cafeteria at 13:51 and was on
/// her way all afternoon, the errand, the dorm, the sushi bar, the cafe, the drink shop, each an hour, each farther than
/// an hour's walk: at 20:00 she had got nowhere and had no dinner (round 14, 2026-11-15).
/// Request: block, doors {id: [x, y]}, from [x, y], minute, hours, weekday, here, pace. Answer: block, changed, minutes.
pub fn reachable(c: &Catalog, r: &Value) -> Result<Value, String> {
    let mut b: Block = serde_json::from_value(r.get("block").cloned().ok_or("missing_field: block")?).map_err(|e| format!("block: {e}"))?;
    let doors: BTreeMap<String, (f32, f32)> = serde_json::from_value(r.get("doors").cloned().unwrap_or(json!({}))).unwrap_or_default();
    let from: (f32, f32) = serde_json::from_value(r.get("from").cloned().unwrap_or(json!([0, 0]))).unwrap_or((0.0, 0.0));
    let minute = r.get("minute").and_then(Value::as_i64).unwrap_or(0) as i32;
    let hours = r.get("hours").and_then(Value::as_f64).unwrap_or(12.0);
    let weekday = r.get("weekday").and_then(Value::as_i64).unwrap_or(0) as i32;
    let here = r.get("here").and_then(Value::as_str).unwrap_or("");
    let pace = r.get("pace").and_then(Value::as_f64).unwrap_or(4.0).max(0.5) as f32;
    let walk = |id: &str| doors.get(id).map(|d| (((d.0 - from.0).powi(2) + (d.1 - from.1).powi(2)).sqrt() / 100.0 * 1.3 / pace).ceil() as i32);
    let left = b.end - minute;
    let need = if here == b.place { Some(0) } else { walk(&b.place) };
    let keep = |b: &Block, minutes: Option<i32>| json!({"block": b, "changed": false, "minutes": minutes.unwrap_or(-1)});
    if fixed(&b) || b.kind == "sleep" || need.is_none_or(|m| m <= left) {
        return Ok(keep(&b, need));
    }
    if b.kind == "meal" {
        // Home is where she eats too (breakfast at home, plan_day): 刻晴 walked 82 minutes from the dorm to a 30-minute
        // breakfast at the cafeteria, nothing nearer.
        let home = r.get("home").and_then(Value::as_str).filter(|h| !h.is_empty()).unwrap_or("girls_dorm");
        let best = MEAL_PLACES.iter().copied().chain(std::iter::once(home)).filter(|p| *p == here || *p == home || c.place_open(p, hours, weekday)).filter_map(|p| (if p == here { Some(0) } else { walk(p) }).map(|m| (m, p))).min();
        match best {
            Some((m, p)) if Some(m) < need => {
                b.place = p.to_string();
                return Ok(json!({"block": b, "changed": true, "minutes": m, "need": need.unwrap_or(-1), "left": left}));
            }
            _ => return Ok(keep(&b, need)),
        }
    }
    if here.is_empty() {
        return Ok(keep(&b, need));
    }
    // Free where she is: the thing itself does not move with her. Only the place was changed, and her day read "resting
    // at home at the cafe" and "meeting friends at the cafe" (the friends were at the department store); 胡桃 then said
    // the department store, and half an hour later the library, the next block (攻略 R2 #30, r2play1204a trace 54).
    b.place = here.to_string();
    b.kind = "leisure".into();
    b.activity.clear();
    Ok(json!({"block": b, "changed": true, "minutes": 0, "need": need.unwrap_or(-1), "left": left}))
}

/// Her day with today's meetings with him as they stand now (one made, moved or called off after the day was planned:
/// "lunch at noon?" said at nine). Earlier promise blocks go; each meeting takes [start, start + 90) and the blocks it
/// overlaps are cut back or dropped. Request: blocks [Block], promises [{start, place}]. Answer: blocks.
fn plan_set_promises(c: &Catalog, r: &Value) -> Result<Value, String> {
    let mut day: Vec<Block> = serde_json::from_value(r.get("blocks").cloned().unwrap_or(json!([]))).map_err(|e| format!("blocks: {e}"))?;
    day.retain(|b| b.kind != "promise");
    for p in r.get("promises").and_then(Value::as_array).into_iter().flatten() {
        let start = p.get("start").and_then(Value::as_i64).unwrap_or(0) as i32;
        let end = p.get("end").and_then(Value::as_i64).map(|e| (e as i32).min(1440)).filter(|e| *e > start).unwrap_or(start + 90);
        let place = p.get("place").and_then(Value::as_str).unwrap_or("");
        // A lunch or dinner date: her own meal of that window goes (made at nine for noon, the 12:00 lunch stayed).
        for w in [BREAKFAST_WINDOW, LUNCH_WINDOW, DINNER_WINDOW] {
            if meal_with_him(c, place, start, w) {
                day.retain(|b| !(b.kind == "meal" && b.source == "need" && b.start > (start - 180).min(w.0 - 60) && b.start < w.1));
            }
        }
        lighten_before(c, &mut day, place, start);
        let mut kept = Vec::with_capacity(day.len() + 2);
        for b in day.drain(..) {
            if b.end <= start || b.start >= end {
                kept.push(b);
                continue;
            }
            // the part before the meeting, and the part after it, of what she had planned
            if b.start < start {
                kept.push(Block { end: start, ..b.clone() });
            }
            if b.end > end {
                kept.push(Block { start: end, ..b });
            }
        }
        kept.push(block(start, end, place, "promise", "promise", "", 0));
        kept.sort_by_key(|b| b.start);
        day = kept;
    }
    Ok(json!({"blocks": day}))
}

pub fn eval(c: &Catalog, places: &PlacesTuning, kind: &str, r: &Value) -> Option<Result<Value, String>> {
    let day = || r.get("day").and_then(Value::as_i64).unwrap_or(0) as i32;
    Some(match kind {
        "plan_all" => plan_all(c, r),
        "schedule_tick" => schedule_tick(r),
        "plan_meal" => meal(c, r),
        "meal_pick" => meal_pick(c, r),
        "plan_alternative" => open_alternative(c, places, r),
        "plan_reachable" => reachable(c, r),
        "plan_set_promises" => plan_set_promises(c, r),
        "plan_reach" => plan_reach(c, r),
        "weather" => Ok(json!({"raining": raining_at(day(), r.get("minute").and_then(Value::as_i64).unwrap_or(0) as i32)})),
        "holiday" => Ok(json!({"holiday": holiday_on(day())})),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::Tuning;

    #[test]
    fn where_she_eats_is_where_they_can_eat_together() {
        let t = Tuning::builtin();
        let together: Vec<&str> = t.activities.activity.iter().filter(|a| a.code == 5 && a.kind == "pair").map(|a| a.place.as_str()).collect();
        for p in MEAL_PLACES {
            assert!(together.contains(p), "she eats at {p} but he cannot ask her to eat together there (activities.toml)");
            assert!(t.catalog.items.iter().any(|it| it.place == *p && it.consumable), "she eats at {p}: nothing there to order");
        }
        for p in &together {
            assert!(MEAL_PLACES.contains(p) || NOT_HER_MEALS.iter().any(|n| n.0 == *p), "they can eat together at {p}: put it in MEAL_PLACES or NOT_HER_MEALS");
        }
        // Every place her day plans a meal at is one of them (or home).
        let c = &t.catalog;
        for seed in 0..400 {
            for weekday in 0..7 {
                let profile = json!({"occupation": {"primary": if seed % 2 == 0 { "student" } else { "office" }}});
                let i = Inputs { profile: &profile, weekday, money_stress: (seed % 5) as f32 * 20.0, energy: 80.0, satiety: 50.0, wealth: (seed as i64 % 3) * 20000,
                    promises: vec![], stalk_place: String::new(), rainy: false, exam_week: false, company_place: String::new(), company_role: String::new(),
                    classes: vec![], timetable: false, seed };
                for b in plan_day(&i, c).iter().filter(|b| b.kind == "meal") {
                    assert!(b.place == "girls_dorm" || MEAL_PLACES.contains(&b.place.as_str()), "seed {seed} day {weekday}: a meal at {}", b.place);
                }
            }
        }
        // The draw reaches every place to eat out, and a small budget never sits down at the sushi bar.
        let list = [("restaurant", 0.4), ("sushi", 0.3), ("fastfood", 0.3)];
        assert_eq!(eat_out(0.1, 1000, &list), "restaurant");
        assert_eq!(eat_out(0.5, 1000, &list), "sushi");
        assert_eq!(eat_out(0.99, 1000, &list), "fastfood");
        assert_eq!(eat_out(0.5, 1, &list), "department");
    }

    #[test]
    fn a_block_too_far_to_reach_in_time() {
        let c = Tuning::builtin().catalog;
        // Doors 20 000 cm apart: 260 m of way at 4 m a minute, 65 minutes.
        let doors = json!({"sushi": [20000.0, 0.0], "cafe": [1000.0, 0.0], "park": [0.0, 0.0], "lecture": [20000.0, 0.0]});
        let ask = |block: Value, here: &str| reachable(&c, &json!({"block": block, "doors": doors, "from": [0, 0], "minute": 1060, "hours": 17.7, "weekday": 2, "here": here, "pace": 4.0})).unwrap();
        // Dinner at the far sushi bar, an hour long: the nearest open place she eats at (the cafe, 4 minutes).
        let a = ask(json!({"start": 1060, "end": 1120, "place": "sushi", "kind": "meal"}), "park");
        assert_eq!((a["changed"].as_bool(), a["block"]["place"].as_str()), (Some(true), Some("cafe")), "{a}");
        // Long enough to get there: kept.
        let a = ask(json!({"start": 1060, "end": 1200, "place": "sushi", "kind": "meal"}), "park");
        assert_eq!(a["changed"], false);
        // Breakfast far away and nothing nearer open: at home, where she is.
        let a = reachable(&c, &json!({"block": {"start": 450, "end": 480, "place": "sushi", "kind": "meal"}, "doors": doors, "from": [0, 0], "minute": 450, "hours": 7.5, "weekday": 2, "here": "girls_dorm", "home": "girls_dorm", "pace": 4.0})).unwrap();
        assert_eq!(a["block"]["place"], "girls_dorm", "{a}");
        // Leisure too far: she stays in the park; on the street she goes on.
        let a = ask(json!({"start": 1060, "end": 1100, "place": "sushi", "kind": "leisure"}), "park");
        assert_eq!(a["block"]["place"], "park");
        // Meeting friends, or resting at home, too far away: free time in the park, not "resting at home in the park"
        // (攻略 R2 #30).
        for kind in ["social", "rest"] {
            let a = ask(json!({"start": 1060, "end": 1100, "place": "sushi", "kind": kind, "activity": "x"}), "park");
            assert_eq!((a["block"]["place"].as_str(), a["block"]["kind"].as_str(), a["block"]["activity"].as_str()), (Some("park"), Some("leisure"), Some("")), "{kind}: {a}");
        }
        let a = ask(json!({"start": 1060, "end": 1100, "place": "sushi", "kind": "leisure"}), "");
        assert_eq!((a["changed"].as_bool(), a["block"]["place"].as_str()), (Some(false), Some("sushi")));
        // A class is a class.
        let a = ask(json!({"start": 1060, "end": 1100, "place": "lecture", "kind": "class"}), "park");
        assert_eq!(a["changed"], false);
    }

    #[test]
    fn her_shift_is_not_moved_because_the_shop_is_not_open_yet() {
        let t = Tuning::builtin();
        let mut c = t.catalog.clone();
        c.places.insert("drinkshop".into(), crate::catalog::Place { open: vec![(11.0, 21.0)], ..Default::default() });
        let doors = json!({"drinkshop": [0.0, 0.0], "cafe": [1000.0, 0.0]});
        // 09:49, her walk there before the 10:00 shift, and the shift: still the drink shop, still work.
        for (block, hours) in [(json!({"start": 589, "end": 600, "place": "drinkshop", "kind": "work", "source": "early", "job_id": "drinkshop_staff"}), 9.8),
                               (json!({"start": 600, "end": 900, "place": "drinkshop", "kind": "work", "source": "occupation", "job_id": "drinkshop_staff"}), 10.0)] {
            let a = open_alternative(&c, &t.places, &json!({"block": block, "doors": doors, "from": [0, 0], "hours": hours, "weekday": 2, "home": "girls_dorm"})).unwrap();
            assert_eq!((a["block"]["place"].as_str(), a["block"]["kind"].as_str()), (Some("drinkshop"), Some("work")), "{a}");
        }
        // Leisure at a shop not open yet still goes elsewhere (or home).
        let a = open_alternative(&c, &t.places, &json!({"block": {"start": 600, "end": 660, "place": "drinkshop", "kind": "leisure"}, "doors": doors, "from": [0, 0], "hours": 10.0, "weekday": 2, "home": "girls_dorm"})).unwrap();
        assert_ne!(a["block"]["place"].as_str(), Some("drinkshop"), "{a}");
    }

    #[test]
    fn a_meeting_made_today_goes_into_her_day() {
        let day = json!([{"start": 660, "end": 780, "place": "cafe", "kind": "leisure"}, {"start": 780, "end": 840, "place": "department", "kind": "meal"}]);
        let c = Tuning::builtin().catalog;
        let out = plan_set_promises(&c, &json!({"blocks": day, "promises": [{"start": 720, "place": "restaurant"}]})).unwrap();
        let b: Vec<Block> = serde_json::from_value(out["blocks"].clone()).unwrap();
        assert_eq!(b.iter().map(|x| (x.start, x.end, x.kind.as_str())).collect::<Vec<_>>(), vec![(660, 720, "leisure"), (720, 810, "promise"), (810, 840, "meal")]);
        // As long as they said: the whole afternoon.
        let long = plan_set_promises(&c, &json!({"blocks": day, "promises": [{"start": 720, "end": 1080, "place": "restaurant"}]})).unwrap();
        assert!(long["blocks"].as_array().unwrap().iter().any(|x| x["kind"] == "promise" && x["end"] == 1080));
        // called off: the promise block goes again
        let out = plan_set_promises(&c, &json!({"blocks": out["blocks"], "promises": []})).unwrap();
        assert!(out["blocks"].as_array().unwrap().iter().all(|x| x["kind"] != "promise"));
    }

    #[test]
    fn a_slid_dinner_ends_when_the_cafeteria_closes() {
        let mut c = Catalog::default();
        c.places.insert("cafeteria".into(), crate::catalog::Place { open: vec![(7.0, 19.0)], ..Default::default() });
        let mut plan = vec![block(1095, 1155, "cafeteria", "meal", "", "", 0), block(1135, 1200, "cafeteria", "leisure", "", "", 0), block(1155, 1270, "library", "study", "", "", 0)];
        within_hours(&mut plan, &c, 2);
        assert_eq!((plan[0].start, plan[0].end), (1095, 1140));
        // Five minutes of the second before closing: it goes.
        assert_eq!(plan.len(), 2);
        assert_eq!(plan[1].place, "library");
    }

    #[test]
    fn a_meal_is_not_eaten_through_a_long_gap() {
        // Raiden's late lunch after her shift: 16:28-17:28, nothing until 18:22. The meal stays an hour, then she walks.
        let mut day = vec![block(988, 1048, "restaurant", "meal", "need", "", 0), block(1102, 1160, "", "leisure", "template", "walk", 0)];
        settle(&mut day, 420);
        assert_eq!((day[0].kind.as_str(), day[0].start, day[0].end), ("meal", 988, 1048), "{day:?}");
        assert_eq!((day[1].kind.as_str(), day[1].place.as_str(), day[1].start, day[1].end), ("leisure", "", 1048, 1102), "{day:?}");
        // A short gap is still eaten through (no sliver of a walk).
        let mut day = vec![block(720, 780, "cafeteria", "meal", "need", "", 0), block(800, 860, "library", "leisure", "favorite", "", 0)];
        settle(&mut day, 420);
        assert_eq!((day[0].end, day.len()), (800, 2), "{day:?}");
        // Free time still runs on to the next block.
        let mut day = vec![block(600, 660, "park", "leisure", "favorite", "", 0), block(760, 820, "cafeteria", "meal", "need", "", 0)];
        settle(&mut day, 420);
        assert_eq!((day[0].end, day.len()), (760, 2), "{day:?}");
    }

    #[test]
    fn no_short_walk_out_and_back_to_the_same_place() {
        // R17-1: up at 08:36 in the dorm, a 25-minute walk, breakfast in the dorm at 09:01: she stays in.
        let mut day = vec![block(0, 516, "girls_dorm", "sleep", "", "", 0), block(516, 541, "", "leisure", "template", "walk", 0), block(541, 571, "girls_dorm", "meal", "need", "", 0)];
        settle(&mut day, 420);
        assert_eq!((day[1].kind.as_str(), day[1].place.as_str()), ("rest", "girls_dorm"), "{day:?}");
        // To somewhere else after, or a full hour out: still a walk.
        let mut day = vec![block(0, 516, "girls_dorm", "sleep", "", "", 0), block(516, 541, "", "leisure", "template", "walk", 0), block(541, 571, "cafeteria", "meal", "need", "", 0)];
        settle(&mut day, 420);
        assert_eq!((day[1].kind.as_str(), day[1].place.as_str()), ("leisure", ""), "{day:?}");
        let mut day = vec![block(0, 480, "girls_dorm", "sleep", "", "", 0), block(480, 540, "", "leisure", "template", "walk", 0), block(540, 570, "girls_dorm", "meal", "need", "", 0)];
        settle(&mut day, 420);
        assert_eq!((day[1].kind.as_str(), day[1].place.as_str()), ("leisure", ""), "{day:?}");
    }

    fn inputs(profile: &Value, weekday: i32, seed: i32) -> Inputs<'_> {
        Inputs { profile, weekday, money_stress: 0.0, energy: 90.0, satiety: 50.0, wealth: 0, promises: vec![], stalk_place: String::new(), rainy: false, exam_week: false, company_place: String::new(), company_role: String::new(), classes: vec![], timetable: false, seed }
    }

    #[test]
    fn a_shift_over_lunch_is_followed_by_lunch() {
        // 爱丽丝 (c-conquest play1 day 4, a Sunday): breakfast 08:59, the drink shop 10:00-15:00, lunch only at 16:10.
        let c = Tuning::builtin().catalog;
        let p = json!({"occupation": {"primary": "clerk", "workplace_place_id": "drinkshop"}});
        let mut shifts = 0;
        for seed in 0..300 {
            let plan = plan_day(&inputs(&p, 6, seed), &c);
            let Some(w) = plan.iter().find(|b| b.kind == "work" && b.start <= LUNCH_WINDOW.0 && b.end >= 840 && b.end < 975) else { continue };
            shifts += 1;
            let lunch = plan.iter().find(|b| b.kind == "meal" && b.start >= w.end && b.start < 1080).unwrap_or_else(|| panic!("seed {seed}: no lunch after the shift: {}", summary(&plan)));
            assert!(lunch.start <= w.end + 15, "seed {seed}: lunch at {} after a shift ending {}: {}", lunch.start, w.end, summary(&plan));
        }
        assert!(shifts > 20, "only {shifts} shifts over lunch in 300 days");
    }

    #[test]
    fn breakfast_is_not_one_shop_for_everybody() {
        let c = Tuning::builtin().catalog;
        let student = json!({"occupation": {"primary": "student"}});
        let mut places = std::collections::BTreeSet::new();
        let mut starts = std::collections::BTreeSet::new();
        for k in 0..10 {
            for weekday in [2, 5] {
                let plan = plan_day(&inputs(&student, weekday, 3 * 7919 + k * 104729), &c);
                let breakfast = plan.iter().filter(|x| x.kind == "meal" && x.start < 600).min_by_key(|x| x.start).expect("breakfast");
                assert!(breakfast.place != "cafe" || breakfast.start >= 480, "the cafe opens at 08:00: {breakfast:?}");
                places.insert(breakfast.place.clone());
                starts.insert(breakfast.start);
            }
        }
        assert!(places.len() >= 3, "ten heroines, one breakfast place: {places:?}");
        assert!(starts.len() >= 2, "ten heroines, one breakfast hour: {starts:?}");
    }
    #[test]
    fn dinner_is_not_one_restaurant_for_everybody() {
        let c = Tuning::builtin().catalog;
        let student = json!({"occupation": {"primary": "student"}});
        let mut places = std::collections::BTreeSet::new();
        let mut starts = std::collections::BTreeSet::new();
        for k in 0..10 {
            let plan = plan_day(&inputs(&student, 3, 4 * 7919 + k * 104729), &c);
            let dinner = plan.iter().filter(|x| x.kind == "meal" && x.start >= 960).min_by_key(|x| x.start).expect("dinner");
            assert!(dinner.place != "cafeteria" || dinner.end <= 1140, "the cafeteria closes at 19:00: {dinner:?}");
            places.insert(dinner.place.clone());
            starts.insert(dinner.start);
        }
        assert!(places.len() >= 2, "ten heroines, one dinner place: {places:?}");
        assert!(starts.len() >= 2, "ten heroines, one dinner hour: {starts:?}");
    }
    #[test]
    fn a_day_is_well_formed() {
        // Ported from Tests/OKStreetLongRun.spec.cpp: blocks run forward, stay inside the day, never overlap, she sleeps.
        let c = Tuning::builtin().catalog;
        for (k, p) in [json!({"occupation": {"primary": "student", "workplace_place_id": "drinkshop"}}), json!({"occupation": {"primary": "clerk", "workplace_place_id": "conveni"}}), json!({})].iter().enumerate() {
            for day in 0..30 {
                let plan = plan_day(&inputs(p, day % 7, day * 7919 + k as i32 * 104729), &c);
                assert!(!plan.is_empty());
                for (a, x) in plan.iter().enumerate() {
                    assert!(x.end > x.start && x.start >= 0 && x.end <= 24 * 60 + 12 * 60, "{x:?}");
                    for y in &plan[a + 1..] {
                        assert!(!(x.start < y.end && y.start < x.end), "overlap {x:?} {y:?}");
                    }
                }
                assert!(plan.iter().any(|x| x.kind == "sleep"));
                assert!(plan.iter().filter(|x| x.kind == "meal").count() >= 2, "she eats");
            }
        }
    }

    #[test]
    fn a_dinner_date_is_her_dinner() {
        let c = Tuning::builtin().catalog;
        let p = json!({});
        let dinner = |plan: &[Block]| plan.iter().filter(|x| x.kind == "meal" && x.start >= DINNER_WINDOW.0 - 60 && x.start < DINNER_WINDOW.1).count();
        for seed in 1..40 {
            let mut i = inputs(&p, seed, 1);
            i.promises = vec![block(1200, 1290, "restaurant", "promise", "promise", "", 0)];
            assert_eq!(dinner(&plan_day(&i, &c)), 0, "seed {seed}: she ate dinner before the 20:00 dinner date");
            // an 18:00 dinner date: no meal from 15:00 on
            i.promises = vec![block(1080, 1170, "restaurant", "promise", "promise", "", 0)];
            assert!(!plan_day(&i, &c).iter().any(|x| x.kind == "meal" && x.start > 900 && x.start < 1080), "seed {seed}: a late lunch right before the dinner date");
            // a date at a place without food is not her dinner
            i.promises = vec![block(1200, 1290, "library", "promise", "promise", "", 0)];
            let _ = plan_day(&i, &c);
        }
        // made later the same day: her planned dinner goes
        let day = json!([{"start": 1050, "end": 1110, "place": "cafeteria", "kind": "meal", "source": "need"}]);
        let out = plan_set_promises(&c, &json!({"blocks": day, "promises": [{"start": 1200, "place": "restaurant"}]})).unwrap();
        let blocks: Vec<Block> = serde_json::from_value(out["blocks"].clone()).unwrap();
        assert!(!blocks.iter().any(|b| b.kind == "meal"), "{blocks:?}");
        // a breakfast date made at 07:20 for 07:30: her own breakfast (at 07:30 or a little earlier) goes, lunch stays
        let day = json!([{"start": 440, "end": 470, "place": "cafeteria", "kind": "meal", "source": "need"},
                         {"start": 720, "end": 780, "place": "cafeteria", "kind": "meal", "source": "need"}]);
        let out = plan_set_promises(&c, &json!({"blocks": day, "promises": [{"start": 450, "place": "cafeteria"}]})).unwrap();
        let blocks: Vec<Block> = serde_json::from_value(out["blocks"].clone()).unwrap();
        assert_eq!(blocks.iter().filter(|b| b.kind == "meal").map(|b| b.start).collect::<Vec<_>>(), vec![720], "{blocks:?}");
    }

    #[test]
    fn promises_and_company_come_first() {
        let c = Tuning::builtin().catalog;
        let p = json!({});
        let mut i = inputs(&p, 1, 5);
        i.promises = vec![block(720, 810, "cafe", "promise", "promise", "", 0)];
        i.company_place = "dept_office".into();
        let plan = plan_day(&i, &c);
        assert!(plan.iter().any(|x| x.kind == "promise" && x.start == 720));
        assert!(!plan.iter().any(|x| x.source == "company"), "blocks never overlap: the promise wins over the company day");
        i.promises.clear();
        let plan = plan_day(&i, &c);
        assert!(plan.iter().any(|x| x.kind == "work" && x.source == "company" && x.start == 600 && x.end == 1080));
    }

    #[test]
    fn weather_and_holidays() {
        let rainy_days = (0..365).filter(|d| (0..1440).step_by(60).any(|m| raining_at(*d, m))).count();
        assert!(rainy_days > 40 && rainy_days < 140, "{rainy_days}");
        assert_eq!(holiday_on(21), "中秋節（大家會烤肉、賞月）");
        assert!(holiday_on(69).contains("期中考"));
        assert_eq!(holiday_on(5), "");
    }

    #[test]
    fn urgent_cut_ins() {
        let v = schedule_tick(&json!({"minute": 600, "cafeteria_open": false, "heroines": [
            {"actor": 1, "satiety": 10, "energy": 90, "hygiene": 90},
            {"actor": 2, "satiety": 60, "energy": 10, "hygiene": 90, "home": "lodge"},
            {"actor": 3, "satiety": 60, "energy": 90, "hygiene": 10},
            {"actor": 4, "satiety": 10, "energy": 90, "hygiene": 90, "block": {"kind": "class", "start": 540, "end": 720}},
            {"actor": 5, "satiety": 45, "energy": 90, "hygiene": 90, "previous": -2}]})).unwrap();
        let h = v["heroines"].as_array().unwrap();
        assert_eq!((h[0]["urgent"]["index"].as_i64(), h[0]["urgent"]["block"]["place"].as_str()), (Some(-2), Some("conveni")));
        assert_eq!(h[1]["urgent"]["block"]["place"], "lodge");
        assert_eq!((h[2]["urgent"]["index"].as_i64(), h[2]["bathing"].as_bool()), (Some(-4), Some(true)));
        assert!(h[3]["urgent"].is_null(), "class: only when starving");
        assert_eq!(h[4]["urgent"]["index"], -2, "keeps eating until 50");
    }

    #[test]
    fn the_street_plans_a_day() {
        let c = Tuning::builtin().catalog;
        let heroine = |actor: i32, id: &str| json!({"actor": actor, "id": id, "name": id, "profile": {}, "relation": {"id": id, "stage": "lover", "affection": 80}});
        let v = plan_all(&c, &json!({"day": 3, "now": 0, "bond_heat": [["a|b", 70.0]], "doors": {"cafe": [0, 0], "lecture": [10000, 0]}, "place_names": {"lecture": "教室"},
            "heroines": [heroine(1, "a"), heroine(2, "b")]})).unwrap();
        assert_eq!(v["morning_pair"], json!([1, 2]));
        // Over many days with five lovers: never two pickups within 90 minutes, nor one on top of his own meeting.
        let five: Vec<Value> = (1..=5)
            .map(|k| json!({"actor": k, "id": format!("h{k}"), "name": format!("h{k}"), "relation": {"id": format!("h{k}"), "stage": "lover", "favor": 150},
                "profile": {"occupation": {"primary": "student", "role": "staff", "workplace_place_id": "lecture"}}}))
            .collect();
        let mut asked = 0;
        for day in 3..40 {
            let meet = day as i64 * 1440 + 18 * 60;
            let v = plan_all(&c, &json!({"day": day, "now": 0, "doors": {"cafe": [0, 0], "lecture": [10000, 0]}, "place_names": {"lecture": "教室"}, "heroines": five, "his_meetings": [meet]})).unwrap();
            let starts: Vec<i64> = v["pickups"].as_array().unwrap().iter().map(|p| p["start"].as_i64().unwrap()).collect();
            asked += starts.len();
            for (i, a) in starts.iter().enumerate() {
                assert!((a - meet).abs() >= 90, "day {day}: pickup at {a} on top of his meeting");
                assert!(starts[i + 1..].iter().all(|b| (a - b).abs() >= 90), "day {day}: {starts:?}");
            }
        }
        assert!(asked > 0, "the test saw pickups at all");
        // The library is closed on Mondays (days 12, 19, 26): nobody works a shift there.
        let lib: Vec<Value> = (1..=5)
            .map(|k| json!({"actor": k, "id": format!("l{k}"), "name": format!("l{k}"), "relation": {"id": format!("l{k}"), "stage": "lover", "favor": 150},
                "profile": {"occupation": {"primary": "staff", "workplace_place_id": "library"}}}))
            .collect();
        let mut worked_other_days = 0;
        for day in 12..27 {
            let v = plan_all(&c, &json!({"day": day, "now": 0, "doors": {"cafe": [0, 0]}, "place_names": {"library": "圖書館"}, "heroines": lib})).unwrap();
            for p in v["plans"].as_object().unwrap().values() {
                let at_library = p.as_array().unwrap().iter().any(|b| b["kind"] == "work" && b["place"] == "library");
                if (day - 12) % 7 == 0 {
                    assert!(!at_library, "day {day} is a Monday");
                } else if at_library {
                    worked_other_days += 1;
                }
            }
        }
        assert!(worked_other_days > 0);
        for p in v["plans"].as_object().unwrap().values() {
            assert!(p.as_array().unwrap().iter().any(|b| b["kind"] == "sleep"));
        }
    }

    #[test]
    fn rain_does_not_send_everybody_to_one_place() {
        // A rainy afternoon: ten girls' outdoor free time moved indoors, at most a fair share in one place at once.
        let c = Tuning::builtin().catalog;
        let ten: Vec<Value> = (1..=10)
            .map(|k| json!({"actor": k, "id": format!("r{k}"), "name": format!("r{k}"), "relation": {"id": format!("r{k}"), "stage": "friend", "favor": 60}, "profile": {}}))
            .collect();
        let mut seen = 0;
        for day in (0..120).filter(|d| raining_at(*d, 900)) {
            let v = plan_all(&c, &json!({"day": day, "now": 0, "doors": {"cafe": [0, 0]}, "heroines": ten})).unwrap();
            let moved: Vec<(String, i64, i64)> = v["plans"].as_object().unwrap().values().flat_map(|p| p.as_array().unwrap().clone())
                .filter(|b| b["source"] == "rain" && b["kind"] != "rest")
                .map(|b| (b["place"].as_str().unwrap().to_string(), b["start"].as_i64().unwrap(), b["end"].as_i64().unwrap()))
                .collect();
            seen += moved.len();
            for minute in (600..1320).step_by(30) {
                let now: Vec<&str> = moved.iter().filter(|(_, s, e)| *s <= minute && *e > minute).map(|(p, _, _)| p.as_str()).collect();
                for p in &now {
                    let here = now.iter().filter(|q| *q == p).count();
                    assert!(here <= now.len().div_ceil(4) + 1, "day {day} {minute}: {here} of {} in {p}: {now:?}", now.len());
                }
            }
        }
        assert!(seen > 0, "the test saw rain moves at all");
    }

    #[test]
    fn a_shared_morning_keeps_her_lunch() {
        // Following her friend's morning must not cost her lunch (playtest 2026-10-13: lunch vanished).
        let c = Tuning::builtin().catalog;
        let heroine = |actor: i32, id: &str| json!({"actor": actor, "id": id, "name": id, "profile": {}, "relation": {"id": id}});
        for day in 0..60 {
            let v = plan_all(&c, &json!({"day": day, "bond_heat": [["a|b", 90.0]], "heroines": [heroine(1, "a"), heroine(2, "b")]})).unwrap();
            let b = v["plans"]["2"].as_array().unwrap();
            assert!(b.iter().any(|x| x["kind"] == "meal" && (600..=900).contains(&x["start"].as_i64().unwrap())), "day {day}: {b:?}");
            for w in b.windows(2) {
                assert!(w[0]["end"].as_i64() <= w[1]["start"].as_i64(), "day {day}: overlap {w:?}");
            }
        }
    }
    #[test]
    fn awake_she_is_never_out_of_his_reach_three_hours_on_end() {
        // Tired girls rest at home, rain sends some home, shifts at shops that open late: added up, 早濑优香 was upstairs in
        // the dorm 07:00-12:12 (c-conquest, 2026-11-18). Ten girls, every day of four months.
        let c = Tuning::builtin().catalog;
        let jobs = ["drinkshop", "cafe", "library", "", "conveni"];
        let ten: Vec<Value> = (1..=10)
            .map(|k| json!({"actor": k, "id": format!("d{k}"), "name": format!("d{k}"), "relation": {"id": format!("d{k}"), "stage": "friend", "favor": 60, "energy": if k % 2 == 0 { 20.0 } else { 70.0 }},
                "profile": {"occupation": {"primary": if k % 3 == 0 { "staff" } else { "student" }, "role": "staff", "workplace_place_id": jobs[k as usize % jobs.len()]}}}))
            .collect();
        let mut moved = 0;
        for day in 0..120 {
            let v = plan_all(&c, &json!({"day": day, "now": 0, "doors": {"cafe": [0, 0]}, "heroines": ten})).unwrap();
            for (actor, p) in v["plans"].as_object().unwrap() {
                let plan: Vec<Block> = serde_json::from_value(p.clone()).unwrap();
                let longest = longest_out_of_reach(&plan);
                assert!(longest <= OUT_OF_REACH_MAX, "day {day} actor {actor}: {longest} min upstairs: {}", summary(&plan));
                moved += plan.iter().filter(|b| b.source == "reach").count();
                for w in plan.windows(2) {
                    assert!(w[0].end <= w[1].start, "day {day} actor {actor}: overlap {}", summary(&plan));
                }
            }
        }
        assert!(moved > 0, "the test saw long stretches at home at all");
    }

    #[test]
    fn nothing_of_its_kind_open_is_a_public_place_not_her_room() {
        let t = Tuning::builtin();
        let c = &t.catalog;
        let doors = json!({"drinkshop": [0, 0], "park": [500, 0], "girls_dorm": [100, 0]});
        let a = open_alternative(c, &t.places, &json!({"block": {"start": 600, "end": 900, "place": "drinkshop", "kind": "leisure"}, "doors": doors, "from": [0, 0], "hours": 9.0, "weekday": 2, "home": "girls_dorm"})).unwrap();
        assert_ne!(a["block"]["place"], "girls_dorm", "{a}");
    }

    /// A real save (c-conquest play1 slot 30, 2010-09-04 day 3, written before OUT_OF_REACH_MAX): her shift turned into a
    /// rest at the dorm, 09:49-15:00 at home on end. Loaded, that day is kept, not planned again: plan_reach fixes it.
    #[test]
    fn a_saved_day_at_home_five_hours_is_fixed_on_load() {
        let t = Tuning::builtin();
        let saved = json!([
            {"start":0,"end":480,"place":"girls_dorm","kind":"sleep","source":"template"},
            {"start":480,"end":510,"place":"breakfast","kind":"meal","source":"need","budget":17},
            {"start":510,"end":548,"place":"","activity":"walk","kind":"leisure","source":"template"},
            {"start":548,"end":589,"place":"","activity":"walk","kind":"leisure","source":"template"},
            {"start":589,"end":600,"place":"girls_dorm","kind":"rest","source":"early","job_id":"drinkshop_staff"},
            {"start":600,"end":900,"place":"girls_dorm","kind":"rest","source":"occupation","job_id":"drinkshop_staff"},
            {"start":920,"end":980,"place":"cafe","kind":"social","source":"friends","budget":80},
            {"start":980,"end":1034,"place":"restaurant","kind":"meal","source":"need","budget":55},
            {"start":1034,"end":1088,"place":"","activity":"walk","kind":"leisure","source":"template"},
            {"start":1088,"end":1148,"place":"bookstore","kind":"leisure","source":"favorite","budget":150},
            {"start":1148,"end":1208,"place":"cafe","kind":"leisure","source":"favorite","budget":150},
            {"start":1208,"end":1268,"place":"","activity":"walk","kind":"leisure","source":"template"},
            {"start":1268,"end":1314,"place":"girls_dorm","kind":"rest","source":"template"},
            {"start":1380,"end":1440,"place":"girls_dorm","kind":"sleep","source":"template"}
        ]);
        let before: Vec<Block> = serde_json::from_value(saved.clone()).unwrap();
        assert!(longest_out_of_reach(&before) > OUT_OF_REACH_MAX);
        let fine = json!([{"start":0,"end":420,"place":"girls_dorm","kind":"sleep"},{"start":420,"end":600,"place":"girls_dorm","kind":"rest"},{"start":600,"end":1440,"place":"cafe","kind":"leisure"}]);
        let a = plan_reach(&t.catalog, &json!({"day": 3, "actors": {"alice": saved, "other": fine}, "favorites": {"alice": ["bookstore", "cafe"]}})).unwrap();
        assert_eq!(a["moved"], json!(["alice"]), "{a}");
        assert!(a["actors"].get("other").is_none(), "an untouched plan is not sent back: {a}");
        let after: Vec<Block> = serde_json::from_value(a["actors"]["alice"].clone()).unwrap();
        assert!(longest_out_of_reach(&after) <= OUT_OF_REACH_MAX, "{}", summary(&after));
        // the rest of her day as it was, and every minute still covered as before
        assert_eq!(after.iter().map(|b| b.end - b.start).sum::<i32>(), before.iter().map(|b| b.end - b.start).sum::<i32>());
        assert!(after.iter().any(|b| b.source == "reach" && b.start == 589 + OUT_OF_REACH_MAX && b.end == 900), "{}", summary(&after));
        // her birth day stays at home
        let birth = json!([{"start":0,"end":420,"place":"girls_dorm","kind":"sleep"},{"start":420,"end":1380,"place":"girls_dorm","kind":"rest","source":"birth"}]);
        let b = plan_reach(&t.catalog, &json!({"day": 3, "actors": {"x": birth}})).unwrap();
        assert_eq!(b["moved"], json!([]));
    }

    #[test]
    fn a_broke_heroine_still_eats_something() {
        let c = crate::tuning::Tuning::builtin().catalog;
        let r = json!({"relation": {"id": "a", "cash": 3, "satiety": 0.0}, "profile": {}, "place": "cafeteria", "budget": 40, "month": 9, "seed": 1});
        let v = meal(&c, &r).unwrap();
        assert_eq!(v["frugal"], true, "{v}");
        assert_eq!(v["price"], 0);
    }

    #[test]
    fn a_lunch_date_makes_her_breakfast_light() {
        let c = Tuning::builtin().catalog;
        let student = json!({"occupation": {"primary": "student"}});
        let breakfast = |plan: &[Block]| plan.iter().filter(|x| x.kind == "meal" && x.start < 600).min_by_key(|x| x.start).cloned();
        for seed in 1..40 {
            let mut i = inputs(&student, seed % 7, seed * 7919);
            // no date: breakfast as always (half an hour, her own budget)
            if let Some(b) = breakfast(&plan_day(&i, &c)) {
                assert!(b.budget >= 0 && b.end - b.start == 30, "seed {seed}: an ordinary day's breakfast changed: {b:?}");
            }
            // a 12:00 lunch date at the cafeteria: a quarter of an hour, marked light, as early as she has it
            i.promises = vec![block(720, 810, "cafeteria", "promise", "promise", "", 0)];
            let plan = plan_day(&i, &c);
            let b = breakfast(&plan).expect("hungry in the morning, she still has breakfast");
            assert!(b.budget < 0 && b.end - b.start <= LIGHT_MEAL_MINUTES, "seed {seed}: breakfast before the lunch date not light: {b:?}");
            assert!(!plan.iter().any(|x| x.kind == "meal" && x.start >= 600 && x.start < 870), "seed {seed}: she ate lunch alone");
            // not hungry in the morning: no breakfast before the lunch date; an ordinary day keeps it
            i.satiety = 76.0;
            assert!(breakfast(&plan_day(&i, &c)).is_none(), "seed {seed}: breakfast at 76 before the lunch date");
            let date = std::mem::take(&mut i.promises);
            assert!(breakfast(&plan_day(&i, &c)).is_some(), "seed {seed}: no breakfast on an ordinary day at 76");
            i.promises = date;
            i.satiety = 50.0;
            // a date at a place without food is not a meal: breakfast stays
            i.promises = vec![block(720, 810, "library", "promise", "promise", "", 0)];
            assert!(breakfast(&plan_day(&i, &c)).map_or(true, |b| b.budget >= 0), "seed {seed}: a library meeting made breakfast light");
        }
    }

    #[test]
    fn a_dinner_date_makes_her_lunch_light() {
        let c = Tuning::builtin().catalog;
        let p = json!({});
        for seed in 1..40 {
            let mut i = inputs(&p, seed % 7, seed * 104729);
            i.promises = vec![block(1140, 1230, "restaurant", "promise", "promise", "", 0)];
            for m in plan_day(&i, &c).iter().filter(|x| x.kind == "meal" && x.source == "need" && x.end <= 1140 && x.start >= 1140 - LIGHT_BEFORE_DATE) {
                assert!(m.budget < 0 && m.end - m.start <= LIGHT_MEAL_MINUTES, "seed {seed}: her meal before the 19:00 dinner date: {m:?}");
            }
        }
        // made at nine for noon: her breakfast still ahead turns light, the meals after the date stay
        let day = json!([{"start": 480, "end": 510, "place": "conveni", "kind": "meal", "source": "need", "budget": 17},
                         {"start": 1080, "end": 1140, "place": "cafeteria", "kind": "meal", "source": "need", "budget": 40}]);
        let out = plan_set_promises(&c, &json!({"blocks": day, "promises": [{"start": 720, "place": "cafeteria"}]})).unwrap();
        let blocks: Vec<Block> = serde_json::from_value(out["blocks"].clone()).unwrap();
        let first = blocks.iter().find(|b| b.start == 480).unwrap();
        assert!(first.budget < 0 && first.end == 495, "{first:?}");
        assert!(blocks.iter().find(|b| b.start == 1080).unwrap().budget == 40);
    }

    #[test]
    fn dinner_is_not_right_after_a_late_lunch() {
        let c = Tuning::builtin().catalog;
        // working through lunch at the cafe, as Raiden: her lunch comes after the shift (15:00-16:00, once 16:15)
        let p = json!({"occupation": {"primary": "clerk", "workplace_place_id": "cafe"}});
        let mut late = 0;
        for seed in 1..60 {
            let plan = plan_day(&inputs(&p, seed % 7, seed * 7919), &c);
            let lunch = plan.iter().filter(|x| x.kind == "meal" && x.start >= LUNCH_WINDOW.0 && x.start < 1000).map(|x| x.end).max();
            if lunch.map_or(false, |e| e > 930) {
                late += 1;
            }
            if let Some(end) = lunch {
                assert!(!plan.iter().any(|x| x.kind == "meal" && x.start >= 1000 && x.start < end + MEAL_GAP), "seed {seed}: dinner within three hours of lunch ending {end}: {plan:?}");
            }
        }
        assert!(late > 0, "no late lunch among the seeds: the case is not exercised");
    }
    #[test]
    fn a_light_meal_is_a_small_dish() {
        let c = Tuning::builtin().catalog;
        for seed in 1..30 {
            let r = json!({"relation": {"id": "a", "cash": 500, "satiety": 60.0}, "profile": {}, "place": "cafeteria", "budget": -17, "month": 9, "seed": seed});
            let v = meal(&c, &r).unwrap();
            let fill = c.items.iter().find(|it| it.id == v["item"].as_str().unwrap_or("")).and_then(|it| it.effects.get("satiety").copied()).unwrap_or(LIGHT_MEAL_FILL);
            assert!(fill <= LIGHT_MEAL_FILL, "seed {seed}: a light breakfast of {v}");
            assert!(v["relation"]["satiety"].as_f64().unwrap_or(60.0) <= 60.0 + LIGHT_MEAL_FILL as f64 + 0.01, "{v}");
        }
        // an ordinary meal there can still be the rice bowl
        let r = json!({"relation": {"id": "a", "cash": 500, "satiety": 30.0}, "profile": {}, "place": "cafeteria", "budget": 40, "month": 9, "seed": 1});
        assert!(meal(&c, &r).unwrap()["item"].is_string());
    }
}
