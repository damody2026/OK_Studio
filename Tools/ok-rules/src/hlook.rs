//! Where she looks in the H scene: her eyes' and neck's pattern and target for the state she is in, by how used to
//! this she is. Stateless, like the rest: the scene hands over the state's row and the pattern table it was exported
//! with, and this answers what to look at. Unreal only turns the answer into a world position.
//!
//! The original (D:\KoikatuSunshinezz\kks_decomp): `HMotionEyeNeckFemale.Proc` finds the animator state in the pose's
//! own table (`paramFemale.fileMotionNeck`, an `EyeNeckFemaleData`), takes `idEyeNecks[(int)heroine.HExperience]` —
//! so a girl who has never done this looks somewhere else than one who is used to it — and `HMotionEyeNeck`
//! `SetEyeNeckPtn` resolves that id through `eyeneckbase` into the eyes' and neck's look pattern
//! (`ChangeLookEyesPtn` / `ChangeLookNeckPtn`) and their targets (`SetEyesTarget` / `SetNeckTarget`).
//! The data both come from is exported by `ok-extract`'s `h_look_table` (`StreetSocialData/h_look.json`).
//!
//! Three things the original does that are kept here on purpose:
//! * `idEyeNeckNoVoice` wins while a voice's own face is showing (HMotionEyeNeckFemale.cs:112).
//! * a voice face id is itself used as the pattern id when the state's row has no `no_voice` (same place).
//! * `SetEyeNeckPtn` passes `rateNeck` to the eyes as well (HMotionEyeNeck.cs:223) — the eyes' own `rateEye` is never
//!   read. It looks like a slip in the original, but the gaze was tuned with it, so it is kept and said here.
//! Her own override (the player's "eyes always at the camera" setting) is ids 1000/1001/1002, the same as the original.
use serde_json::{json, Map, Value};

fn int(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}
fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// What the eyes or the neck turn to, by the original's target tag (`SetEyesTarget` / `SetNeckTarget`).
/// In caress the partner's body is not there to look at, so his face and his crotch fall back to the camera, exactly
/// as the original does (`flags.mode != HFlag.EMode.aibu`).
fn target(tag: i64, rate: f64, caress: bool) -> Value {
    let dial = |deg: f64| json!({"at": "direction", "deg": deg, "rate": rate});
    match tag {
        0 => json!({"at": "camera"}),
        1 => {
            if caress {
                json!({"at": "camera", "instead_of": "his_face"})
            } else {
                json!({"at": "his_face"})
            }
        }
        2 => {
            if caress {
                json!({"at": "camera", "instead_of": "his_crotch"})
            } else {
                json!({"at": "his_crotch"})
            }
        }
        3 => json!({"at": "her_crotch"}),
        // 4..11 are the eight directions round her face, 2 m out: up, then every 45 degrees (ChaControl.cs:7634).
        4..=11 => dial((tag - 4) as f64 * 45.0),
        12 => json!({"at": "her_face"}),
        13 => json!({"at": "her_crotch_second"}),
        _ => json!({"at": "camera"}),
    }
}

/// The original's `SetBehaviour`: each behaviour is one pair of look patterns, eyes then neck.
fn behaviour(b: i64) -> (i64, i64) {
    match b {
        0 => (4, 3),
        1 => (5, 3),
        2 => (5, 5),
        3 => (7, 3),
        4 => (7, 6),
        5 => (7, 5),
        6 => (5, 6),
        7 => (4, 5),
        8 => (4, 6),
        9 => (5, 0),
        10 => (7, 0),
        11 => (4, 0),
        _ => (4, 3),
    }
}

fn row_for<'a>(table: &'a [Value], state: &str) -> Option<&'a Value> {
    table.iter().find(|r| r.get("anim").and_then(Value::as_str) == Some(state))
}

/// Which pattern id the state uses now (HMotionEyeNeckFemale.cs:110-119).
fn pattern_id(row: &Value, level: usize, voice_face: i64) -> (i64, &'static str) {
    let no_voice = row.get("no_voice").and_then(Value::as_i64).unwrap_or(-1);
    if no_voice != -1 && voice_face != -1 {
        return (no_voice, "the state's own id while a voice face shows");
    }
    if voice_face != -1 {
        return (voice_face, "the voice face's id");
    }
    let ids = row.get("ids").and_then(Value::as_array).cloned().unwrap_or_default();
    let id = ids.get(level).or_else(|| ids.last()).and_then(Value::as_i64).unwrap_or(-1);
    (id, "the state's id for her experience")
}

fn look(r: &Value) -> Result<Value, String> {
    let state = r.get("state").and_then(Value::as_str).unwrap_or("");
    if state.is_empty() {
        return Err("h_look needs the state she is in".into());
    }
    let level = (int(r, "level")).clamp(0, 3) as usize;
    let voice_face = r.get("voice_face").and_then(Value::as_i64).unwrap_or(-1);
    let caress = int(r, "mode") == 0;
    let empty = Vec::new();
    let table = r.get("table").and_then(Value::as_array).unwrap_or(&empty);
    let patterns = r.get("patterns").and_then(Value::as_array).unwrap_or(&empty);
    let Some(row) = row_for(table, state) else {
        // No row: the original leaves her eyes as they were (its loop only acts on the state it finds).
        return Ok(json!({"state": state, "known": false, "why": "the pose's gaze table has no row for this state"}));
    };
    let (id, why) = pattern_id(row, level, voice_face);
    let mut out = Map::new();
    out.insert("state".into(), json!(state));
    out.insert("known".into(), json!(true));
    out.insert("id".into(), json!(id));
    out.insert("why".into(), json!(why));
    out.insert("range_face".into(), row.get("range_face").cloned().unwrap_or(Value::Null));
    out.insert("range_neck".into(), row.get("range_neck").cloned().unwrap_or(Value::Null));
    // Ids from 1000 up are the player's own setting, not the pose's (HMotionEyeNeck.cs:196).
    let fixed = |id: i64| -> Option<(Option<(i64, Value)>, Option<(i64, Value)>)> {
        let cam = json!({"at": "camera", "rate": 0.5});
        match id {
            1000 => Some((Some((5, cam)), None)),
            1001 => Some((None, Some((5, cam)))),
            1002 => Some((Some((5, cam.clone())), Some((5, cam)))),
            _ => None,
        }
    };
    let (mut eyes, mut neck) = (None, None);
    if let Some((e, n)) = fixed(id) {
        eyes = e;
        neck = n;
    } else if let Some(p) = patterns.iter().find(|p| p.get("id").and_then(Value::as_i64) == Some(id)) {
        let (eye_ptn, neck_ptn) = behaviour(int(p, "behaviour"));
        // rate_neck for both, as the original does.
        let rate = p.get("rate_neck").and_then(Value::as_f64).unwrap_or(0.5);
        eyes = Some((eye_ptn, target(int(p, "target_eye"), rate, caress)));
        neck = Some((neck_ptn, target(int(p, "target_neck"), rate, caress)));
    } else if id >= 0 {
        out.insert("missing_pattern".into(), json!(id));
    }
    // The player's settings win over the pose, unless the pose says it must not be disregarded.
    if flag(r, "config_eyes") && !flag(row, "eye_free") {
        eyes = Some((5, json!({"at": "camera", "rate": 0.5})));
        out.insert("eyes_forced".into(), json!(true));
    }
    if flag(r, "config_neck") && !flag(row, "neck_free") {
        neck = Some((5, json!({"at": "camera", "rate": 0.5})));
        out.insert("neck_forced".into(), json!(true));
    }
    if let Some((ptn, at)) = eyes {
        out.insert("eye_pattern".into(), json!(ptn));
        out.insert("eye".into(), at);
    }
    if let Some((ptn, at)) = neck {
        out.insert("neck_pattern".into(), json!(ptn));
        out.insert("neck".into(), at);
        // Neck pattern 0 is the original's "do not turn her head": the look controller is off for it.
        out.insert("neck_turns".into(), json!(ptn != 0));
    }
    Ok(Value::Object(out))
}

pub fn eval(kind: &str, r: &Value) -> Option<Result<Value, String>> {
    Some(match kind {
        "h_look" => look(r),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shape `ok-extract`'s `h_look_table` writes, cut down to what these tests need.
    fn scene(state: &str, level: i64, voice_face: i64, mode: i64) -> Value {
        json!({
            "state": state, "level": level, "voice_face": voice_face, "mode": mode,
            "table": [
                {"anim": "Idle", "ids": [13, 13, 1, 1], "no_voice": -1, "eye_free": false, "neck_free": false,
                 "range_face": [-25.0, 25.0, -40.0, 40.0], "range_neck": [-25.0, 25.0, -40.0, 40.0]},
                {"anim": "WLoop", "ids": [234, 234, 229, 229], "no_voice": 13, "eye_free": false, "neck_free": false},
                {"anim": "OLoop", "ids": [300, 300, 300, 300], "no_voice": -1, "eye_free": true, "neck_free": true}
            ],
            "patterns": [
                {"id": 1, "behaviour": 1, "target_eye": 1, "target_neck": 1, "rate_neck": 1.0, "rate_eye": 1.0},
                {"id": 13, "behaviour": 0, "target_eye": 0, "target_neck": 0, "rate_neck": 1.0, "rate_eye": 1.0},
                {"id": 229, "behaviour": 2, "target_eye": 2, "target_neck": 2, "rate_neck": 0.5, "rate_eye": 1.0},
                {"id": 234, "behaviour": 3, "target_eye": 7, "target_neck": 4, "rate_neck": 0.25, "rate_eye": 1.0},
                {"id": 300, "behaviour": 11, "target_eye": 3, "target_neck": 3, "rate_neck": 1.0, "rate_eye": 1.0}
            ]
        })
    }
    fn ask(r: Value) -> Value {
        look(&r).unwrap()
    }

    #[test]
    fn how_used_to_it_she_is_decides_where_she_looks() {
        // Idle: the first two levels take id 13 (the camera), the two experienced ones id 1 (his face).
        for level in [0, 1] {
            let out = ask(scene("Idle", level, -1, 2));
            assert_eq!(out["id"], 13, "level {level} keeps the beginner's gaze");
            assert_eq!(out["eye"]["at"], "camera");
            assert_eq!(out["eye_pattern"], 4);
            assert_eq!(out["neck_pattern"], 3);
        }
        for level in [2, 3] {
            let out = ask(scene("Idle", level, -1, 2));
            assert_eq!(out["id"], 1, "level {level} looks at him");
            assert_eq!(out["eye"]["at"], "his_face");
            assert_eq!(out["eye_pattern"], 5, "behaviour 1 is eyes 5, neck 3");
            assert_eq!(out["neck_pattern"], 3);
        }
    }

    #[test]
    fn in_caress_his_body_is_not_there_so_she_looks_at_the_camera_instead() {
        let her = ask(scene("Idle", 3, -1, 0));
        assert_eq!(her["eye"]["at"], "camera", "caress has no partner object to look at");
        assert_eq!(her["eye"]["instead_of"], "his_face", "and it says what it stood in for");
        let him = ask(scene("Idle", 3, -1, 2));
        assert_eq!(him["eye"]["at"], "his_face", "intercourse looks at him for real");
    }

    #[test]
    fn a_voice_face_takes_the_states_own_id_when_it_has_one_else_its_own() {
        let with_own = ask(scene("WLoop", 3, 77, 2));
        assert_eq!(with_own["id"], 13, "no_voice 13 wins while a voice face shows");
        assert_eq!(with_own["why"], "the state's own id while a voice face shows");
        let without = ask(scene("Idle", 3, 229, 2));
        assert_eq!(without["id"], 229, "with no no_voice the voice face's id is the pattern id");
        assert_eq!(without["eye"]["at"], "his_crotch");
    }

    #[test]
    fn the_directions_round_her_face_are_every_forty_five_degrees() {
        let out = ask(scene("WLoop", 0, -1, 2));
        assert_eq!(out["id"], 234);
        assert_eq!(out["eye"]["at"], "direction", "target 7 is the dial, not an object");
        assert_eq!(out["eye"]["deg"], 135.0, "4 is up, each step 45 degrees");
        assert_eq!(out["neck"]["deg"], 0.0, "target 4 is straight up");
        assert_eq!(out["eye"]["rate"], 0.25, "the original hands rate_neck to the eyes too");
        assert_eq!(out["neck"]["rate"], 0.25);
    }

    #[test]
    fn the_players_setting_pulls_her_to_the_camera_unless_the_pose_forbids_it() {
        let mut r = scene("Idle", 3, -1, 2);
        r["config_eyes"] = json!(true);
        r["config_neck"] = json!(true);
        let out = ask(r);
        assert_eq!(out["eye"]["at"], "camera");
        assert_eq!(out["eyes_forced"], true);
        assert_eq!(out["neck"]["at"], "camera");
        // OLoop's row is marked free of both settings: it keeps its own gaze.
        let mut free = scene("OLoop", 3, -1, 2);
        free["config_eyes"] = json!(true);
        free["config_neck"] = json!(true);
        let out = ask(free);
        assert_eq!(out["eye"]["at"], "her_crotch", "a row that disregards the setting is left alone");
        assert!(out.get("eyes_forced").is_none());
        assert_eq!(out["neck_turns"], false, "behaviour 11 leaves her head where the animation puts it");
    }

    #[test]
    fn a_state_the_pose_has_no_row_for_changes_nothing() {
        let out = ask(scene("Orgasm_Loop", 2, -1, 2));
        assert_eq!(out["known"], false);
        assert!(out.get("eye").is_none(), "nothing to apply, so the scene leaves her eyes as they are");
    }

    #[test]
    fn a_pattern_id_the_table_does_not_hold_is_reported_not_guessed() {
        let mut r = scene("Idle", 0, -1, 2);
        r["patterns"] = json!([]);
        let out = ask(r);
        assert_eq!(out["missing_pattern"], 13);
        assert!(out.get("eye").is_none());
    }

    #[test]
    fn the_rule_needs_a_state() {
        assert!(look(&json!({"level": 1})).is_err());
    }
}
