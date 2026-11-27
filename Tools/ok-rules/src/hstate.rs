//! The H scene's state machine: what the two of them do next, from where they are now, the two gauges, the speed and
//! what he just pressed. It keeps nothing: every call carries the facts and answers with the next state (or the chain of
//! states to play through), so the scene in Unreal only plays what comes back and the rules here can be tested alone.
//!
//! The original (D:\KoikatuSunshinezz\kks_decomp): HSceneProc / HAibu / HHoushi / HSonyu drive the same three modes
//! (0 caress, 1 service, 2 intercourse) through the animator states named here. Where this differs from the original it
//! is written down in Docs/ONEONE_H_SCENE_PLAN.md and said in a comment at the rule itself.
use serde_json::{json, Map, Value};

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A state without the anal prefix: both go through the same flow.
fn base(state: &str) -> &str {
    state.strip_prefix("A_").unwrap_or(state)
}
fn is_loop(state: &str) -> bool {
    matches!(base(state), "WLoop" | "SLoop")
}

/// How far she is from her own climax, by how used to it she is: the original's HSonyu feeling curve, kept as the four
/// numbers the scene was tuned with (初めて is slowest, 淫乱 fastest).
const HER_BY_LEVEL: [f64; 4] = [0.55, 0.8, 1.0, 1.35];
/// In her mouth she decides herself after a while: the more used to it she is, the likelier she swallows.
const DRINK_CHANCE: [f64; 4] = [0.2, 0.35, 0.6, 0.85];

/// The numbers the scene compares against every frame. Handing them over once (on the mode or her level changing) keeps
/// the per-frame work in the scene and the numbers here.
fn limits(r: &Value) -> Value {
    let level = (num(r, "level") as i64).clamp(0, 3) as usize;
    json!({
        // She pulls away when he goes at a place she has never had touched, hard (the original's HAibu: speed over 70%
        // at an area with no experience, unless her card says she never refuses).
        "too_hard_rate": 0.7,
        // He can only finish while he is at 70 or more (the original offers 射精 from there), and the service mode goes
        // into its last loop at the same mark.
        "his_ready": 70.0,
        "climax": 100.0,
        // Locked, a gauge stops short of its climax instead of standing at it.
        "lock_her_at": 95.0,
        "lock_his_service_at": 69.0,
        "lock_his_at": 95.0,
        "her_rate_by_level": HER_BY_LEVEL[level],
        "drink_chance": DRINK_CHANCE[level],
        // In her mouth he can wait: after this long she swallows or spits by herself.
        "oral_idle_seconds": 8.0,
    })
}

/// What he pressed, in the states where it means something. Everything else the scene keeps to itself.
fn pressed(r: &Value, mode: i64, state: &str, out: &mut Map<String, Value>) -> bool {
    let b = base(state);
    let anal = flag(r, "anal");
    let p = |s: &str| if anal { format!("A_{s}") } else { s.to_string() };
    match text(r, "press") {
        // From a standstill the button only starts them moving; faster only once moving.
        "faster" => {
            if mode == 1 && (b == "Idle" || b == "Stop_Idle" || b.ends_with("_A")) {
                out.insert("want".into(), json!("WLoop"));
            } else if mode == 2 && b == "InsertIdle" {
                out.insert("want".into(), json!(p("WLoop")));
            }
            if is_loop(b) {
                out.insert("speed".into(), json!((num(r, "rate") + 0.15).min(1.0)));
            }
        }
        "slower" => {
            let rate = (num(r, "rate") - 0.15).max(0.0);
            out.insert("speed".into(), json!(rate));
            // Slowed to a standstill while he is in her, they stop there rather than keep the loop at zero.
            if mode == 2 && rate <= 0.0 && is_loop(b) {
                out.insert("want".into(), json!(p("InsertIdle")));
            }
        }
        "toggle" => {
            if is_loop(b) {
                out.insert("want".into(), json!(p(if b == "WLoop" { "SLoop" } else { "WLoop" })));
                out.insert("strong".into(), json!(b == "WLoop"));
            }
        }
        "stop" => {
            out.insert(
                "want".into(),
                json!(if mode == 1 { if flag(r, "has_stop_idle") { "Stop_Idle".to_string() } else { "Idle".to_string() } } else { p("InsertIdle") }),
            );
        }
        _ => return false,
    }
    true
}

/// Which finish it is when a gauge fills on its own. The names are the original's: "org*" she alone, "same*" the two of
/// them together, "inside" / "outside" him alone; S is the strong loop, W the weak one.
fn finish_on_her(r: &Value) -> String {
    let strong = flag(r, "strong");
    // He does not come with her while his gauge is held, nor raw in her vagina: he rises as fast as she does, so raw
    // would be every time and he would never have chosen it (user 2026-11-04).
    let with_her = num(r, "his") >= 70.0 && !flag(r, "lock_his") && (flag(r, "condom") || flag(r, "anal"));
    match (with_her, strong) {
        (true, true) => "sameS",
        (true, false) => "sameW",
        (false, true) => "orgS",
        (false, false) => "orgW",
    }
    .into()
}
fn finish_on_him(r: &Value) -> String {
    let strong = flag(r, "strong");
    if !flag(r, "condom") {
        return "outside".into(); // raw, he pulls out unless he says otherwise
    }
    if num(r, "her") >= 70.0 && !flag(r, "lock_her") {
        return if strong { "sameS".into() } else { "sameW".into() };
    }
    "inside".into()
}

/// The next thing to play: the scene asks only when something happened (a gauge reached its mark, he pressed a button,
/// she has waited long enough with his in her mouth), never every frame.
fn next(r: &Value) -> Result<Value, String> {
    let mode = num(r, "mode") as i64;
    let state = text(r, "state");
    let b = base(state);
    let (her, his) = (num(r, "her"), num(r, "his"));
    let level = (num(r, "level") as i64).clamp(0, 3) as usize;
    let mut out = Map::new();
    out.insert("limits".into(), limits(r));
    if pressed(r, mode, state, &mut out) {
        return Ok(Value::Object(out));
    }
    match mode {
        // Caress: he touches a place. Too hard where she has never been touched and she pulls away; at her mark she
        // comes and the scene plays her climax through to Idle.
        0 => {
            if num(r, "rate") >= 0.7 && num(r, "area_used") <= 0.0 && num(r, "touch_area") != 0.0 && !flag(r, "never_refuses") {
                out.insert("chain".into(), json!([if (3.0..=4.0).contains(&num(r, "touch_area")) { "Back_Dislikes" } else { "Front_Dislikes" }, "Idle"]));
                out.insert("note".into(), json!("ui.hscene.too_hard"));
                out.insert("release".into(), json!(true));
            } else if her >= 100.0 {
                out.insert("chain".into(), json!(["Orgasm_Start", "Orgasm_Loop", "Orgasm_A", "Idle"]));
                out.insert("note".into(), json!("ui.hscene.event_her_orgasm"));
                out.insert("her_climax".into(), json!(true));
                out.insert("release".into(), json!(true));
            }
        }
        // Service: his gauge alone rises; at 70 she goes into the last loop, and at the top he finishes (in her mouth
        // for a mouth pose, else over her).
        1 => {
            if b == "OLoop" {
                if his >= 100.0 {
                    out.insert("finish".into(), json!(if flag(r, "in_mouth") { "inside" } else { "outside" }));
                }
            } else if is_loop(b) && his >= 70.0 {
                out.insert("want".into(), json!("OLoop"));
            }
            // His in her mouth and he waits: she swallows or spits by herself, the more used to it the likelier she
            // swallows (DRINK_CHANCE, the original's HHoushi Oral_Idle).
            if b == "Oral_Idle" && num(r, "idle_seconds") >= 8.0 {
                out.insert("drink_chance".into(), json!(DRINK_CHANCE[level]));
            }
        }
        // Intercourse: both gauges rise together, and whichever fills first decides whose climax it is.
        2 => {
            if is_loop(b) {
                if her >= 100.0 {
                    out.insert("finish".into(), json!(finish_on_her(r)));
                } else if his >= 100.0 {
                    out.insert("finish".into(), json!(finish_on_him(r)));
                }
            }
        }
        _ => {}
    }
    Ok(Value::Object(out))
}

pub fn eval(kind: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(match kind {
        "h_state" => next(r),
        "h_state_limits" => Ok(limits(r)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(r: Value) -> Value {
        next(&r).unwrap()
    }

    #[test]
    fn caress_takes_her_to_her_climax_and_back_to_idle() {
        let out = ask(json!({"mode": 0, "state": "Touch", "her": 100.0, "touch_area": 1, "area_used": 50.0}));
        assert_eq!(out["chain"], json!(["Orgasm_Start", "Orgasm_Loop", "Orgasm_A", "Idle"]), "her climax plays Start, Loop, A, then back to Idle");
        assert_eq!(out["her_climax"], true);
        // Below her mark nothing happens: the scene keeps touching.
        let waiting = ask(json!({"mode": 0, "state": "Touch", "her": 99.0, "touch_area": 1, "area_used": 50.0}));
        assert!(waiting.get("chain").is_none() && waiting.get("finish").is_none());
    }

    #[test]
    fn she_pulls_away_from_a_place_she_has_never_had_touched_done_hard() {
        let hard = json!({"mode": 0, "state": "Touch", "her": 10.0, "rate": 0.8, "touch_area": 3, "area_used": 0.0});
        let out = ask(hard.clone());
        assert_eq!(out["chain"], json!(["Back_Dislikes", "Idle"]), "behind her, so the back refusal");
        assert_eq!(out["note"], "ui.hscene.too_hard");
        // Gently, or at a place she is used to, or on her lips (area 0), she does not.
        let mut gentle = hard.clone();
        gentle["rate"] = json!(0.6);
        assert!(ask(gentle).get("chain").is_none());
        let mut used = hard.clone();
        used["area_used"] = json!(20.0);
        assert!(ask(used).get("chain").is_none());
        let mut lips = hard.clone();
        lips["touch_area"] = json!(0);
        assert!(ask(lips).get("chain").is_none());
        // Her card says she never refuses (the original's denial.aibu).
        let mut never = hard;
        never["never_refuses"] = json!(true);
        assert!(ask(never).get("chain").is_none());
    }

    #[test]
    fn service_goes_into_its_last_loop_at_seventy_and_finishes_at_the_top() {
        let out = ask(json!({"mode": 1, "state": "WLoop", "his": 70.0}));
        assert_eq!(out["want"], "OLoop", "70 is the original's mark for his finish being offered");
        assert!(ask(json!({"mode": 1, "state": "WLoop", "his": 69.0})).get("want").is_none());
        let mouth = ask(json!({"mode": 1, "state": "OLoop", "his": 100.0, "in_mouth": true}));
        assert_eq!(mouth["finish"], "inside", "a mouth pose finishes in her mouth");
        let hand = ask(json!({"mode": 1, "state": "OLoop", "his": 100.0, "in_mouth": false}));
        assert_eq!(hand["finish"], "outside");
    }

    #[test]
    fn in_her_mouth_she_decides_by_herself_once_he_has_waited() {
        let soon = ask(json!({"mode": 1, "state": "Oral_Idle", "idle_seconds": 3.0, "level": 3}));
        assert!(soon.get("drink_chance").is_none(), "he has not waited long enough yet");
        let waited = ask(json!({"mode": 1, "state": "Oral_Idle", "idle_seconds": 9.0, "level": 3}));
        assert_eq!(waited["drink_chance"], 0.85, "淫亂 swallows most of the time");
        let first = ask(json!({"mode": 1, "state": "Oral_Idle", "idle_seconds": 9.0, "level": 0}));
        assert_eq!(first["drink_chance"], 0.2);
    }

    #[test]
    fn whoever_fills_first_decides_whose_climax_it_is() {
        // She first, him nowhere near: hers alone.
        let hers = ask(json!({"mode": 2, "state": "WLoop", "her": 100.0, "his": 20.0}));
        assert_eq!(hers["finish"], "orgW");
        // She first with him ready in a condom: together, and the strong loop says so.
        let both = ask(json!({"mode": 2, "state": "SLoop", "her": 100.0, "his": 80.0, "condom": true, "strong": true}));
        assert_eq!(both["finish"], "sameS");
        // Ready but raw in her vagina: he does not come with her, so it stays her own.
        let raw = ask(json!({"mode": 2, "state": "WLoop", "her": 100.0, "his": 80.0, "condom": false}));
        assert_eq!(raw["finish"], "orgW");
        // Raw in her anus he does come with her: there is nothing to decide about coming inside.
        let anal = ask(json!({"mode": 2, "state": "A_WLoop", "her": 100.0, "his": 80.0, "condom": false, "anal": true}));
        assert_eq!(anal["finish"], "sameW");
        // His gauge held: he does not come with her however high he is.
        let held = ask(json!({"mode": 2, "state": "WLoop", "her": 100.0, "his": 95.0, "condom": true, "lock_his": true}));
        assert_eq!(held["finish"], "orgW");
    }

    #[test]
    fn he_first_pulls_out_raw_and_stays_in_with_a_condom() {
        let raw = ask(json!({"mode": 2, "state": "WLoop", "her": 30.0, "his": 100.0, "condom": false}));
        assert_eq!(raw["finish"], "outside", "raw he pulls out unless he says otherwise");
        let on = ask(json!({"mode": 2, "state": "WLoop", "her": 30.0, "his": 100.0, "condom": true}));
        assert_eq!(on["finish"], "inside");
        // She is nearly there too: they come together.
        let close = ask(json!({"mode": 2, "state": "WLoop", "her": 75.0, "his": 100.0, "condom": true}));
        assert_eq!(close["finish"], "sameW");
        // Her gauge held, she does not come with him.
        let held = ask(json!({"mode": 2, "state": "WLoop", "her": 75.0, "his": 100.0, "condom": true, "lock_her": true}));
        assert_eq!(held["finish"], "inside");
    }

    #[test]
    fn the_buttons_say_where_each_mode_goes() {
        // Standing still, the move button starts them moving instead of going faster.
        let start = ask(json!({"mode": 2, "state": "InsertIdle", "press": "faster", "rate": 0.3}));
        assert_eq!(start["want"], "WLoop");
        assert!(start.get("speed").is_none(), "from a standstill it only starts them");
        let faster = ask(json!({"mode": 2, "state": "WLoop", "press": "faster", "rate": 0.3}));
        assert!((faster["speed"].as_f64().unwrap() - 0.45).abs() < 1e-9);
        assert!(faster.get("want").is_none());
        // Anal keeps the A_ states.
        let anal = ask(json!({"mode": 2, "state": "A_InsertIdle", "press": "faster", "anal": true}));
        assert_eq!(anal["want"], "A_WLoop");
        // Slowed to a standstill they stop where they are.
        let stopped = ask(json!({"mode": 2, "state": "WLoop", "press": "slower", "rate": 0.1}));
        assert_eq!(stopped["speed"], 0.0);
        assert_eq!(stopped["want"], "InsertIdle");
        // Strong and back.
        let strong = ask(json!({"mode": 2, "state": "WLoop", "press": "toggle"}));
        assert_eq!(strong["want"], "SLoop");
        assert_eq!(strong["strong"], true);
        let weak = ask(json!({"mode": 2, "state": "SLoop", "press": "toggle"}));
        assert_eq!(weak["want"], "WLoop");
        assert_eq!(weak["strong"], false);
        // Stopping: the service mode rests where the pose has a rest, else at Idle.
        assert_eq!(ask(json!({"mode": 1, "state": "WLoop", "press": "stop", "has_stop_idle": true}))["want"], "Stop_Idle");
        assert_eq!(ask(json!({"mode": 1, "state": "WLoop", "press": "stop"}))["want"], "Idle");
        assert_eq!(ask(json!({"mode": 2, "state": "SLoop", "press": "stop"}))["want"], "InsertIdle");
    }

    #[test]
    fn the_numbers_the_scene_compares_against_come_from_here() {
        let l = limits(&json!({"level": 0}));
        assert_eq!(l["his_ready"], 70.0);
        assert_eq!(l["climax"], 100.0);
        assert_eq!(l["too_hard_rate"], 0.7);
        assert_eq!(l["her_rate_by_level"], 0.55);
        assert_eq!(limits(&json!({"level": 3}))["her_rate_by_level"], 1.35);
        assert_eq!(limits(&json!({"level": 9}))["drink_chance"], 0.85, "a level past the table is still the top one");
    }
}
