//! When she says something of her own in the H scene, and what the moment is. Stateless: the scene hands over how it
//! stands right now (her gauge, what is playing, how long nothing has happened) and this answers whether she speaks
//! now and which moment it is. The line itself is written by the AI from that moment and spoken by TTS
//! (`AOKInteractionMode::HSceneSpeak`); the original played a recorded clip per action code instead.
//!
//! The original (D:\KoikatuSunshinezz\kks_decomp) decides this in each mode's Proc. The parts ported here:
//! * **Nothing happening**: `!hand.IsAction() && voice.nowVoices[0].state == breath && flags.voice.Is<Mode>IdleTime()`
//!   (HSonyu.cs:145/291/716, the same shape in HHoushi and HAibu) — his hands off her, nothing of hers playing but
//!   breathing, and the mode's own idle timer up. `HFlag.TimeWait` makes that timer 15–25 s (`timeIdleMin/Max`).
//! * **Her gauge past 70 %**: HSonyu.cs:1006 plays 314/315 (slow / fast loop) once per rise past 70
//!   (`isFemale70PercentageVoicePlay`, which the Proc clears again as soon as her gauge falls back under 70 —
//!   H3PDarkSonyu.cs:72 — so a second climb says it again), and `SetSonyuWaitTime(false)` then shortens the timer to
//!   3 s (`time70Min/Max`) — near her climax she keeps talking.
//! * **He speeds up**: `flags.click == ClickKind.speedup` (HSonyu.cs:687) plays a line at once.
//! * **After he has finished in or on her**: 331 / 335 / 336 on the idle timer while the finish is still the
//!   last thing that happened (HSonyu.cs:716/810/886), and only when no "after voice" is already playing.
//!
//! What the scene must not let her say over: her own cry or line still playing, her mouth round him, and him in her
//! at double speed or more (the project's own `CannotAnswer`, the user's 2026-11-07 decision). Those come in as
//! `busy` / `cannot_answer` and refuse every moment.
use serde_json::{json, Value};

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// Her gauge is this far along before the once-a-scene line and the short timer (HSonyu.cs:1006 `gaugeFemale >= 70f`).
pub const SEVENTY: f64 = 70.0;
/// The original's two idle windows, in seconds (`HFlag.TimeWait`): before her 70 %, and after it.
pub const IDLE_MIN: f64 = 15.0;
pub const IDLE_MAX: f64 = 25.0;
pub const CLOSE_MIN: f64 = 3.0;
pub const CLOSE_MAX: f64 = 3.0;

fn moment(r: &Value) -> Result<Value, String> {
    let state = r.get("state").and_then(Value::as_str).unwrap_or("");
    if state.is_empty() {
        return Err("h_voice_moment needs the animator state".into());
    }
    let gauge = num(r, "gauge");
    let past_70 = gauge >= SEVENTY;
    // After her 70 % the wait is the original's three seconds, whether or not that line has been said yet.
    let (wait_min, wait_max) = if past_70 { (CLOSE_MIN, CLOSE_MAX) } else { (IDLE_MIN, IDLE_MAX) };
    let mut out = json!({
        "state": state,
        "wait_min": wait_min,
        "wait_max": wait_max,
        "past_70": past_70,
        "say": false,
        "why": "nothing to say now",
    });
    let mut answer = |moment: &str, event: &str, mark: bool, why: &str| {
        out["say"] = json!(true);
        out["moment"] = json!(moment);
        out["event"] = json!(event);
        out["mark_70"] = json!(mark);
        out["why"] = json!(why);
        Ok(out.clone())
    };
    // Nothing of hers may be talked over, and the panel's own two cases where she cannot answer at all.
    if flag(r, "busy") {
        out["why"] = json!("something of hers is still playing");
        return Ok(out);
    }
    if flag(r, "cannot_answer") {
        out["why"] = json!("her mouth is on him, or he is in her too fast to talk");
        return Ok(out);
    }
    // He just pressed faster: the original says a line at once, without waiting for any timer.
    if flag(r, "speedup") {
        return answer("speedup", "ui.hscene.event_voice_speedup", false, "he sped up");
    }
    // Her gauge past 70: said once per climb (the scene clears said_70 when she falls back under it, as the original
    // does), and which of the two lines the original picks depends on whether he is moving fast.
    if past_70 && !flag(r, "said_70") {
        return answer(
            if flag(r, "fast") { "close_fast" } else { "close" },
            if flag(r, "fast") { "ui.hscene.event_voice_close_fast" } else { "ui.hscene.event_voice_close" },
            true,
            "her gauge is past 70 and she has not said so since it last was",
        );
    }
    // The rest wait for the mode's idle timer, and the original also wants his hands off her.
    if num(r, "idle_elapsed") < num(r, "idle_target").max(0.0) {
        out["why"] = json!("the idle time is not up yet");
        return Ok(out);
    }
    if flag(r, "hand") {
        out["why"] = json!("his hands are on her: the caress speaks for itself");
        return Ok(out);
    }
    // He has finished in or on her and nothing has happened since: her words about that, not a plain idle line.
    let finish = r.get("finish").and_then(Value::as_str).unwrap_or("none");
    if finish != "none" && !flag(r, "after_line") {
        return answer(
            match finish {
                "inside" => "after_inside",
                "mouth" => "after_mouth",
                _ => "after_outside",
            },
            match finish {
                "inside" => "ui.hscene.event_voice_after_inside",
                "mouth" => "ui.hscene.event_voice_after_mouth",
                _ => "ui.hscene.event_voice_after_outside",
            },
            false,
            "he has finished and nothing has happened since",
        );
    }
    answer("idle", "ui.hscene.event_voice_idle", false, "the idle time is up and nothing else is happening")
}

pub fn eval(kind: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(match kind {
        "h_voice_moment" => moment(r),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Value {
        json!({"rule": "h_voice_moment", "state": "WLoop", "gauge": 20.0, "idle_elapsed": 0.0, "idle_target": 20.0})
    }
    fn ask(r: Value) -> Value {
        moment(&r).expect("the rule answers")
    }

    #[test]
    fn nothing_happening_and_the_timer_not_up_keeps_her_quiet() {
        let out = ask(scene());
        assert_eq!(out["say"], false);
        assert_eq!(out["wait_min"], 15.0, "the original's idle window before her 70 %");
        assert_eq!(out["wait_max"], 25.0);
    }

    #[test]
    fn the_idle_timer_being_up_makes_her_say_something_of_her_own() {
        let mut r = scene();
        r["idle_elapsed"] = json!(21.0);
        let out = ask(r);
        assert_eq!(out["say"], true);
        assert_eq!(out["moment"], "idle");
        assert_eq!(out["event"], "ui.hscene.event_voice_idle");
    }

    #[test]
    fn his_hands_on_her_hold_back_the_idle_line() {
        let mut r = scene();
        r["idle_elapsed"] = json!(21.0);
        r["hand"] = json!(true);
        assert_eq!(ask(r)["say"], false);
    }

    #[test]
    fn her_gauge_past_seventy_speaks_once_per_climb_and_shortens_the_wait() {
        let mut r = scene();
        r["gauge"] = json!(71.0);
        let out = ask(r.clone());
        assert_eq!(out["say"], true);
        assert_eq!(out["moment"], "close");
        assert_eq!(out["mark_70"], true);
        assert_eq!(out["wait_min"], 3.0, "after her 70 % the original waits three seconds");
        assert_eq!(out["wait_max"], 3.0);
        // The same moment while he moves fast is the original's other line (314 / 315).
        r["fast"] = json!(true);
        assert_eq!(ask(r.clone())["moment"], "close_fast");
        // Said once per climb: afterwards only the (now short) idle timer speaks.
        r["said_70"] = json!(true);
        let out = ask(r.clone());
        assert_eq!(out["say"], false);
        assert_eq!(out["wait_min"], 3.0);
        r["idle_elapsed"] = json!(3.0);
        r["idle_target"] = json!(3.0);
        assert_eq!(ask(r)["moment"], "idle");
    }

    #[test]
    fn he_speeds_up_and_she_answers_at_once_without_any_timer() {
        let mut r = scene();
        r["speedup"] = json!(true);
        let out = ask(r);
        assert_eq!(out["moment"], "speedup");
        assert_eq!(out["mark_70"], false);
    }

    #[test]
    fn after_he_has_finished_she_speaks_about_that_instead_of_the_idle_line() {
        let mut r = scene();
        r["idle_elapsed"] = json!(21.0);
        for (finish, moment) in [("inside", "after_inside"), ("outside", "after_outside"), ("mouth", "after_mouth")] {
            r["finish"] = json!(finish);
            assert_eq!(ask(r.clone())["moment"], moment);
        }
        // Once she has said her line about it, the idle line takes over again (the original's isAfterVoicePlay).
        r["after_line"] = json!(true);
        assert_eq!(ask(r)["moment"], "idle");
    }

    #[test]
    fn she_is_never_talked_over_and_never_talks_when_she_cannot() {
        let mut r = scene();
        r["idle_elapsed"] = json!(21.0);
        r["speedup"] = json!(true);
        r["busy"] = json!(true);
        let out = ask(r.clone());
        assert_eq!(out["say"], false, "her own cry or line is still playing");
        r["busy"] = json!(false);
        r["cannot_answer"] = json!(true);
        assert_eq!(ask(r)["say"], false, "her mouth is on him, or he is in her too fast");
    }

    #[test]
    fn the_rule_needs_a_state() {
        assert!(moment(&json!({"gauge": 10.0})).is_err());
    }
}
