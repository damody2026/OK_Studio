//! ok-game-mcp: drives the game through its control channels (MCP over stdio), open in every mode without any switch.
//! game_* play StreetSocial like a player, studio_* OK Studio, ui_* whatever is on screen in any mode, reader_call the card
//! reader, pair_call the 1-on-1 scene; game_instances lists what runs. Everything goes through the paths a player
//! uses: walking, keys, the UI's buttons, saying things to her, waiting with the clock running. Profiling: game_exec runs
//! engine console commands, game_trace_start/stop record an Unreal Insights trace. Docs/STREET_SOCIAL_GAME_MCP.md.
mod control;
mod game;
mod guard;
mod hscene;
mod reader;
mod studio;
mod tree;
mod watchdog;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use game::Game;
use rmcp::{ServerHandler, ServiceExt, model::*, service::{RequestContext, RoleServer}};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn tools() -> Value {
    let mut all = street_tools();
    all.as_array_mut().expect("tool list").extend(studio::tools());
    all.as_array_mut().expect("tool list").extend(control::tools());
    all.as_array_mut().expect("tool list").extend(hscene::tools());
    all.as_array_mut().expect("tool list").extend(reader::tools());
    all
}

fn street_tools() -> Value {
    let t =|name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({"name": name, "description": description, "inputSchema": {"type": "object", "properties": properties, "required": required}})
    };
    json!([
        t("game_launch", "Start the StreetSocial game windowed with the control channel and wait until it answers (the first start after Saved/ was cleared rebuilds the build: up to an hour). The reply gives its pid, and the tools act on that game from then on (no game_select needed). options: more launcher options, e.g. [\"-Trace\", \"default,cpu,gpu,frame\"] or [\"-Exec\", \"stat unit\"] or [\"-Sandbox\", \"name\"].",
          json!({"window": {"type": "string", "description": "WxH, default 1280x720"}, "mic": {"type": "boolean", "description": "keep the room microphone (default: ignored, so room noise is not said for him)"}, "options": {"type": "array", "items": {"type": "string"}}, "timeout_s": {"type": "number"}}), &[]),
        t("game_stop", "Stop the game on this checkout's control port (only that one; other sessions' sandbox games keep running). Answers once the process is gone: closed, or terminated after 20 s (how).", json!({}), &[]),
        t("game_state", "What is going on: game time, the player, the talk, cart and table, the heroines (nearest first). full=true returns the whole raw state.",
          json!({"full": {"type": "boolean"}, "girls": {"type": "integer", "description": "how many heroines to list (default 5)"}}), &[]),
        t("game_talk", "Say something to the heroine he is talking with (as typed or spoken), let the clock run until she has answered and stopped speaking, then pause it. Returns her lines and the notice (favor change).",
          json!({"text": {"type": "string"}, "timeout_s": {"type": "number"}}), &["text"]),
        t("game_say", "Say something without waiting for her answer. send=false: only heard by the microphone (his subtitle), nothing sent to her mind.", json!({"text": {"type": "string"}, "send": {"type": "boolean", "description": "default true"}}), &["text"]),
        t("game_key", "Press a key as the player: E (talk), F, Escape, Tab, N (next morning), One..Four, LeftShift, or W/A/S/D held for seconds. Keys only act while the clock runs and the cursor is off (run_clock does that).",
          json!({"key": {"type": "string"}, "seconds": {"type": "number"}, "run_clock": {"type": "boolean", "description": "default true: run the clock around the press, turn the cursor off, pause after"}}), &["key"]),
        t("game_buttons", "Labels of the buttons on screen.", json!({}), &[]),
        t("game_click", "Press the on-screen button with this label (index: which of several with the same label).",
          json!({"label": {"type": "string"}, "index": {"type": "integer"}}), &["label"]),
        t("game_goto", "Walk to a heroine (slot 1..10) or a place id with the clock running, until he arrives (a heroine: within 2 m, walking again to where she is now while she moves) or someone talks to him; then pause. Answers 'goto: arrived' only when the final state shows it (a heroine within 2 m on his floor, or talking with him; a place he is in); otherwise the call fails with 'goto: FAIL, not arrived' and the numbers. Ends an open talk first.",
          json!({"girl": {"type": "integer"}, "place": {"type": "string"}, "timeout_s": {"type": "number"}}), &[]),
        t("game_wait", "Let the clock run: for seconds, until a game time (HH:MM), or until the walk/outing with her ends; then pause. Returns the state summary.",
          json!({"seconds": {"type": "number"}, "until": {"type": "string"}, "outing": {"type": "boolean"}, "timeout_s": {"type": "number"}}), &[]),
        t("game_clock", "Pause or run the game clock.", json!({"paused": {"type": "boolean"}}), &["paused"]),
        t("game_ovulate", "Her pregnancy state (girl: slot 1..10). on true: she ovulates, any finish inside takes whatever the day, until she conceives; on false: back on her cycle; omitted: only reads.",
          json!({"girl": {"type": "integer"}, "on": {"type": "boolean"}}), &["girl"]),
        t("game_warp", "Put him somewhere at once instead of walking there (tests): girl (slot 1..10) a metre in front of her, place (a place id) at its door, or x, y, z in cm. Nothing checks an x/y/z spot: a point behind a wall leaves him behind it.",
          json!({"girl": {"type": "integer"}, "place": {"type": "string"}, "x": {"type": "number"}, "y": {"type": "number"}, "z": {"type": "number"}}), &[]),
        t("game_look", "Point the camera (yaw degrees, pitch -50..15).", json!({"yaw": {"type": "number"}, "pitch": {"type": "number"}}), &["yaw"]),
        t("game_phone", "Type into the open phone thread and send.", json!({"text": {"type": "string"}}), &["text"]),
        t("game_screenshot", "A screenshot of the game window (with UI). scale 2..4: a high-resolution shot without UI.", json!({"scale": {"type": "number"}}), &[]),
        t("game_inspect", "Heroine girl (1..10) alone in the inspection room, the camera round her, and a screenshot: yaw 0 in front of her, 90 her left side, 180 behind; pitch up/down degrees; distance cm (about 330 whole body, 100 face). Without girl: the one already there. off=true sends her back to her day.",
          json!({"girl": {"type": "integer"}, "yaw": {"type": "number"}, "pitch": {"type": "number"}, "distance": {"type": "number"}, "scale": {"type": "number"}, "off": {"type": "boolean"}}), &[]),
        t("game_log", "The last lines of the running game's log, optionally only those containing a text.",
          json!({"lines": {"type": "integer"}, "contains": {"type": "string"}}), &[]),
        t("game_exec", "Run an engine console command in the game and return what it printed (stat unit, stat dumphitches, t.HitchFrameTimeThreshold 60, r.ScreenPercentage 100, ...).",
          json!({"command": {"type": "string"}}), &["command"]),
        t("game_trace_start", "Start recording an Unreal Insights trace (Trace.File) to Saved/Profiling/<name>.utrace. channels default: default,cpu,gpu,frame,bookmark,loadtime.",
          json!({"name": {"type": "string"}, "channels": {"type": "string"}}), &[]),
        t("game_trace_stop", "Stop the trace being recorded (Trace.Stop); returns the file.", json!({}), &[]),
        t("image_stats", "How bright a screenshot is (a lighting check: blown-out white, crushed black): mean luma 0..255 and the shares of pixels at 250+ and at 10 or under, over region [x0, y0, x1, y1] in fractions of the image (default [0.19, 0, 0.77, 0.72]: the 3D view between the minimap, the side panel and the dialogue box).",
          json!({"file": {"type": "string"}, "region": {"type": "array", "items": {"type": "number"}}}), &["file"]),
        t("image_diff", "Where two screenshots of the same view differ most (\"something that should be there is gone\": a pupil, an eye, a part — a small area changing a lot while the whole picture barely moves, which whole-image brightness checks miss): the luma difference in block x block tiles (default 24), the worst tile's mean |diff| and its corner, the pixels that changed by more than 80, and the whole image's mean |diff|. region (x0 y0 x1 y1 as fractions of the size, like image_stats) or circles ([[cx, cy, r], ..], cx / cy fractions of the width and height, r of the width, united): also the changed pixels inside and outside it (changed_in / changed_out), to tell a change in the right place from one next to it. mark: write b there with the circles outlined green, changed pixels outside them red and inside them blue, to check a mask by eye. clip (x0 y0 x1 y1 as fractions): pixels outside it are not looked at at all, for a view whose panels or read-outs change on their own. crop: also write a side-by-side PNG (a | b, 240x240 around the worst tile, scaled 2x, tile outlined) there.",
          json!({"a": {"type": "string"}, "b": {"type": "string"}, "block": {"type": "integer"}, "crop": {"type": "string"}, "region": {"type": "array"}, "circles": {"type": "array"}, "mark": {"type": "string"}, "clip": {"type": "array"}}), &["a", "b"]),
        t("game_call", "Any other control endpoint, POST with a JSON body (GET when body is omitted): /saves {op: open|save|load|new, slot}, /rules {action: status|reload|eval, request}, /mind {action}, /song {action, girl}, /money {amount}, /cursor {on}, /summon {slots}, /locale {lang, region}, /menu, /camera {actor, bone, yaw, pitch, distance}, /mic {ignore}, /navigate {stop: true}, /bluff {do, cards}, \
/fps (frame times), /private {girl | off} and /hscene {kind, pose, speed, orbit, ...} (use the hscene tool), /inspect, /stat, /pregnancy, /render {style}, \
/roster, /activity, /activity_try, /places_check, /text {girl, why, kind}, /ring {girl, why} (she calls him now), /wish, /play, /face, /mouse, /type, /hresult_close, /galgame, /clock {paused}, /key, /look, /warp.",
          json!({"path": {"type": "string"}, "body": {"type": "object", "additionalProperties": true}}), &["path"]),
    ])
}

#[derive(Clone)]
struct App(Arc<Game>);

fn s(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        Value::Null => "-".into(),
        other => other.to_string(),
    }
}

/// The state in a few lines (what street_play.lua state printed): enough to decide the next step.
fn summary(st: &Value, girls: usize) -> String {
    let (t, p, f, a) = (&st["time"], &st["player"], &st["free_talk"], &st["activity"]);
    let mut out = vec![
        format!("time {}{}  player ({:.0},{:.0}) place={} cash={} cursor={}", s(&t["clock"]), if t["paused"] == true { " [paused]" } else { "" },
            p["x"].as_f64().unwrap_or(0.0), p["y"].as_f64().unwrap_or(0.0), s(&p["place"]), s(&p["cash"]), s(&p["cursor_mode"])),
        format!("message: {}", s(&st["message"])),
    ];
    if st["notice"].as_str().is_some_and(|n| !n.is_empty()) {
        out.push(format!("notice: {}", s(&st["notice"])));
    }
    out.push(format!("target={} partner={} pair={} companion={} outing={}({}@{}) nav={}/{}",
        s(&st["target"]), s(&st["partner"]), s(&st["pair"]["partner"]), s(&a["companion"]), s(&a["outing_girl"]), s(&a["outing_activity"]),
        s(&a["outing_place"]), s(&a["nav_girl"]), s(&a["nav_name"])));
    out.push(format!("talk open={} busy={} her: {}", s(&f["open"]), s(&f["busy"]), s(&f["caption_her"])));
    let list = |key: &str| -> String {
        st[key].as_array().map(|v| v.iter().map(|d| format!("{}{} {}", if d["for_her"] == true { "憟?" } else { "隞?" }, s(&d["name"]),
            d["percent"].as_f64().map(|x| format!("{x:.0}%")).unwrap_or_default())).collect::<Vec<_>>().join(", ")).unwrap_or_default()
    };
    let (cart, table) = (list("cart"), list("table"));
    if !cart.is_empty() { out.push(format!("cart: {cart}")); }
    if !table.is_empty() { out.push(format!("table: {table}")); }
    let mut gs: Vec<&Value> = st["girls"].as_array().map(|v| v.iter().collect()).unwrap_or_default();
    gs.sort_by(|x, y| x["dist"].as_f64().unwrap_or(1e9).total_cmp(&y["dist"].as_f64().unwrap_or(1e9)));
    // Said how many of how many: with him by the girls' dorm the five nearest were all in it, and that read as "every
    // heroine is upstairs in the dorm" for the whole opening (攻略 R2 #11; measured in a new game: 4 of 10 at 08:11).
    if gs.len() > girls {
        out.push(format!("heroines: the {} nearest of {} (girls=N for more)", girls.min(gs.len()), gs.len()));
    }
    for g in gs.iter().take(girls) {
        let flags: Vec<&str> = ["target", "companion", "outing", "pair", "life_pose", "commute", "scheduled", "held", "promised_treat"]
            .into_iter().filter(|k| g[*k] == true).collect();
        out.push(format!("  #{} {} {} favor={:.0} dist={:.0} place={} clip={}{} speaking={} satiety={:.0} {}", s(&g["slot"]), s(&g["name"]), s(&g["stage"]),
            g["favor"].as_f64().unwrap_or(0.0), g["dist"].as_f64().unwrap_or(0.0), s(&g["place"]), s(&g["clip"]), if g["playing"] == true { "*" } else { "" },
            s(&g["speaking"]), g["satiety"].as_f64().unwrap_or(0.0), flags.join(",")));
    }
    out.join("\n")
}

/// game_goto: within talking reach of a girl (the E prompt shows at about 1 to 2 m).
const REACH_CM: f64 = 200.0;
/// On his floor: the game's `dist` is flat (Dist2D), so a girl right over him a floor up read as "here" (攻略 R2 #16:
/// 胡桃 at the cafeteria's 5F, z 2820, him on 1F). Floors are 400 cm apart there, a step or a slope is far less.
const SAME_FLOOR_CM: f64 = 150.0;

/// A girl's flat distance from him and her height over him (cm), from the state.
fn girl_gap(st: &Value, g: i64) -> Option<(f64, f64)> {
    let her = st["girls"].as_array()?.iter().find(|x| x["slot"].as_i64() == Some(g))?;
    let p = &st["player"];
    let flat = her["dist"].as_f64()?;
    let dz = her["z"].as_f64()? - p["z"].as_f64()?;
    Some((flat, dz))
}

/// Whether game_goto got there, measured on the final state: a girl within reach on his floor or talking with him, a
/// place he is in. Not there: why, said with the numbers. A state without the numbers is a failure, never an arrival.
fn goto_verdict(st: &Value, girl: Option<i64>, place: Option<&str>) -> Result<String, String> {
    if let Some(g) = girl {
        let target = st["target"].as_i64().unwrap_or(-1);
        if target == g {
            return Ok(format!("talking with #{g}"));
        }
        if target != -1 {
            return Err(format!("#{target} started talking to him, #{g} is not the one he is with"));
        }
        let Some((flat, dz)) = girl_gap(st, g) else { return Err(format!("#{g} or his position is not in the state")) };
        if dz.abs() >= SAME_FLOOR_CM {
            return Err(format!("#{g} is on another floor: {:.1} m {} him, {:.1} m away flat", dz.abs() / 100.0, if dz > 0.0 { "above" } else { "below" }, flat / 100.0));
        }
        if flat > REACH_CM {
            return Err(format!("#{g} is {:.1} m away (talking reach {:.0} m)", flat / 100.0, REACH_CM / 100.0));
        }
        return Ok(format!("#{g} is {:.1} m away on his floor", flat / 100.0));
    }
    if let Some(want) = place {
        let here = st["player"]["place"].as_str().unwrap_or("");
        return if here == want { Ok(format!("in {want}")) } else { Err(format!("he is in '{here}', not in {want}")) };
    }
    Err("no girl or place to check".into())
}

fn clock(game: &Game, paused: bool) -> Result<()> {
    game.call("/clock", Some(&json!({"paused": paused}))).map(|_| ())
}

fn sleep(seconds: f64) {
    std::thread::sleep(Duration::from_secs_f64(seconds));
}

fn arg_f(a: &Value, key: &str, default: f64) -> f64 {
    a[key].as_f64().unwrap_or(default)
}

fn text(t: String) -> Value {
    json!({"content": [{"type": "text", "text": t}], "isError": false})
}

fn json_text(v: Value) -> Value {
    text(serde_json::to_string_pretty(&v).unwrap_or_default())
}

/// The talk ended (her last line said, nothing queued): navigation and other girls are free again.
fn end_talk(game: &Game) -> Result<()> {
    for _ in 0..15 {
        let st = game.call("/state", None)?;
        if st["target"] == -1 && st["pair"]["partner"] == -1 {
            return Ok(());
        }
        game.call("/cursor", Some(&json!({"on": false})))?;
        clock(game, false)?;
        game.call("/key", Some(&json!({"key": "Escape", "seconds": 0.0})))?;
        sleep(1.0);
    }
    Ok(())
}

/// One tool call. With nothing picking the game (game_select, OK_GAME_PID, game_launch) and several running, a change is
/// refused in control::target; a read says in its reply which pid answered.
fn run(game: &Game, name: &str, a: &Value) -> Result<Value> {
    // An argument we do not know is an error, and a call that starts an engine looks at the machine first (guard.rs).
    guard::check_args(&tools(), name, a)?;
    let forced = guard::check_launch(name, a)?;
    control::begin_call(control::mutates(name, a));
    let mut r = dispatch(game, name, a)?;
    if let (Some(note), Some(content)) = (forced, r["content"].as_array_mut()) {
        content.push(json!({"type": "text", "text": note}));
    }
    let pid = control::default_target();
    if pid != 0 {
        if let Some(content) = r["content"].as_array_mut() {
            content.push(json!({"type": "text", "text": format!("(answered by pid {pid}: no game was picked; game_select it to be sure)")}));
        }
    }
    Ok(r)
}

/// game_instances with the channel files of dead games moved aside first (a reused pid is not a running game), and each
/// game marked: launched_here (game_launch in this server) and acts_on (the one a change goes to: the selected game, else
/// the one launched here; none when nothing is picked).
fn instances(game: &Game, a: &Value) -> Result<Value> {
    let pruned = game::prune_stale_channels(&game.root);
    let r = control::run(&game.root, "game_instances", a)?;
    let Some(mut v) = r["content"][0]["text"].as_str().and_then(|t| serde_json::from_str::<Value>(t).ok()) else { return Ok(r) };
    let selected = v["selected"].as_u64().unwrap_or(0);
    let launched = u64::from(game::launched());
    let listed = |p: u64| p != 0 && v["instances"].as_array().is_some_and(|l| l.iter().any(|i| i["pid"].as_u64() == Some(p)));
    let acts_on = if selected != 0 { selected } else if listed(launched) { launched } else { 0 };
    if let Some(list) = v["instances"].as_array_mut() {
        for i in list {
            let pid = i["pid"].as_u64().unwrap_or(0);
            i["launched_here"] = json!(pid == launched && launched != 0);
            i["acts_on"] = json!(pid == acts_on && acts_on != 0);
        }
    }
    v["acts_on"] = json!(acts_on);
    v["pruned_stale"] = json!(pruned);
    Ok(json_text(v))
}

fn dispatch(game: &Game, name: &str, a: &Value) -> Result<Value> {
    match name {
        "reader_launch" => return Ok(json_text(reader::launch(&game.root, a)?)),
        "reader_stop" => return Ok(json_text(reader::stop(&game.root, a)?)),
        _ => {}
    }
    if name.starts_with("studio_") {
        return studio::run(&studio::Studio::locate(&game.root)?, name, a);
    }
    if name == "game_instances" {
        return instances(game, a);
    }
    if name == "game_select" {
        game::prune_stale_channels(&game.root);
    }
    if matches!(name, "game_select" | "reader_call" | "pair_call" | "mod_call") || name.starts_with("ui_") {
        return control::run(&game.root, name, a);
    }
    Ok(match name {
        "game_launch" => {
            let window = a["window"].as_str().unwrap_or("1280x720");
            let options: Vec<String> = a["options"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let mut r = game.launch(window, &options, Duration::from_secs_f64(arg_f(a, "timeout_s", 3600.0)))?;
            // The room microphone is live by default: anything it hears (a cough, an "mm") is said for him while an AI
            // drives the game, and she answers it. Ignored unless mic=true.
            let ignore = a["mic"] != true;
            r["mic_ignored"] = game.call("/mic", Some(&json!({"ignore": ignore})))?["ignore"].clone();
            json_text(r)
        }
        "game_stop" => json_text(game.stop()?),
        "game_state" => {
            let st = game.call("/state", None)?;
            if a["full"] == true { json_text(st) } else { text(summary(&st, a["girls"].as_u64().unwrap_or(5) as usize)) }
        }
        "game_say" => json_text(game.call("/say", Some(&json!({"text": a["text"], "send": a["send"].as_bool().unwrap_or(true)})))?),
        "game_talk" => {
            let r = game.call("/say", Some(&json!({"text": a["text"]})))?;
            if r["ok"] != true {
                bail!("not said: {}", s(&r["error"]));
            }
            clock(game, false)?;
            let start = Instant::now();
            let (mut lines, mut last) = (Vec::<String>::new(), String::new());
            sleep(1.0);
            while start.elapsed().as_secs_f64() < arg_f(a, "timeout_s", 120.0) {
                let st = game.call("/state", None)?;
                let her = st["free_talk"]["caption_her"].as_str().unwrap_or("").to_string();
                if !her.is_empty() && her != last {
                    lines.push(her.clone());
                    last = her;
                }
                let speaking = st["girls"].as_array().is_some_and(|g| g.iter().any(|x| x["speaking"] == true));
                let f = &st["free_talk"];
                if start.elapsed().as_secs_f64() > 3.0 && f["busy"] != true && !speaking && f["queued_events"].as_i64().unwrap_or(0) == 0 {
                    break;
                }
                sleep(0.7);
            }
            clock(game, true)?;
            let st = game.call("/state", None)?;
            let mut out: Vec<String> = lines.iter().map(|l| format!("her: {l}")).collect();
            out.push(format!("{} | {} | {}", s(&st["time"]["clock"]), s(&st["message"]), s(&st["notice"])));
            text(out.join("\n"))
        }
        "game_key" => {
            let held = arg_f(a, "seconds", 0.0);
            let around = a["run_clock"] != false;
            if around {
                game.call("/cursor", Some(&json!({"on": false})))?;
                clock(game, false)?;
            }
            let r = game.call("/key", Some(&json!({"key": a["key"], "seconds": held})))?;
            if around {
                sleep(held.max(0.0) + 1.5);
                clock(game, true)?;
            }
            json_text(r)
        }
        "game_buttons" => json_text(game.call("/buttons", None)?["buttons"].clone()),
        "game_click" => {
            let was = game.call("/state", None)?["player"]["cursor_mode"] == true;
            if !was {
                // The game only takes mouse events once cursor mode has been on for a frame.
                game.call("/cursor", Some(&json!({"on": true})))?;
                sleep(0.4);
            }
            let body = json!({"label": a["label"], "index": a["index"].as_i64().unwrap_or(0)});
            let mut r = game.call("/click", Some(&body))?;
            if r["ok"] != true && s(&r["error"]).contains("scrolled") {
                sleep(0.8); // below the fold: the panel scrolled to it, press again
                r = game.call("/click", Some(&body))?;
            }
            if !was {
                sleep(0.3);
                game.call("/cursor", Some(&json!({"on": false})))?;
            }
            json_text(r)
        }
        "game_goto" => {
            let body = if let Some(g) = a["girl"].as_i64() { json!({"girl": g}) } else if let Some(p) = a["place"].as_str() { json!({"place": p}) } else { bail!("girl or place is required") };
            end_talk(game)?;
            let r = game.call("/navigate", Some(&body))?;
            if r["ok"] != true {
                bail!("navigation refused: {}", s(&r["error"]));
            }
            clock(game, false)?;
            // A girl walking somewhere is not where the walk ended: the navigation stopped 8 to 20 m short of her three
            // times in one session (R17), and each time took another goto. Arriving means she is within talking reach
            // (the E prompt shows at about 1 to 2 m); until then walk to where she is now.
            let girl = a["girl"].as_i64();
            // How far she is for walking on: a girl on another floor counts as far (girl_gap), not by her flat distance.
            let dist_to = |st: &Value, g: i64| girl_gap(st, g).map(|(flat, dz)| if dz.abs() < SAME_FLOOR_CM { flat } else { f64::INFINITY });
            // A walk that ends where it began was refused or has no way through: she is upstairs in the girls' dorm
            // (the game stops the walk and says so) or no route exists. Walking again only repeats it: on 2026-12-01 a
            // goto to 刻晴 in her dorm room re-walked 28 times, the clock ran an hour and he never moved 10 cm, and
            // the tool still said "she is moving". Two such ends in a row: stop and pass on the game's own message.
            const NO_PROGRESS_CM: f64 = 50.0;
            let at = |st: &Value| (st["player"]["x"].as_f64().unwrap_or(0.0), st["player"]["y"].as_f64().unwrap_or(0.0));
            // The game keeps why the last walk was stopped (activity.nav_stop, counted by nav_stops): the message line is
            // no source, the "E 与 X 交谈" prompt of whoever stands near overwrites it at once.
            let stops = |st: &Value| st["activity"]["nav_stops"].as_i64().unwrap_or(0);
            let first = game.call("/state", None)?;
            let mut walk_from = at(&first);
            let mut seen_stops = stops(&first);
            let mut last_notice = String::new();
            let mut stalled = 0;
            let mut unreachable: Option<String> = None;
            let mut again = 0;
            let start = Instant::now();
            sleep(2.0);
            while start.elapsed().as_secs_f64() < arg_f(a, "timeout_s", 300.0) {
                let st = game.call("/state", None)?;
                let act = &st["activity"];
                if st["target"] != -1 {
                    break;
                }
                if act["nav_girl"] == -1 && act["nav_point"] != true {
                    let here = at(&st);
                    let moved = ((here.0 - walk_from.0).powi(2) + (here.1 - walk_from.1).powi(2)).sqrt();
                    stalled = if moved < NO_PROGRESS_CM { stalled + 1 } else { 0 };
                    // The same stop reason twice in a row is the game refusing the walk, not her moving away.
                    let notice = if stops(&st) > seen_stops { s(&st["activity"]["nav_stop"]).to_string() } else { String::new() };
                    seen_stops = stops(&st);
                    let far = girl.and_then(|g| dist_to(&st, g)).is_some_and(|d| d > REACH_CM);
                    if far && !notice.is_empty() && notice == last_notice {
                        unreachable = Some(notice);
                        break;
                    }
                    if !notice.is_empty() {
                        last_notice = notice;
                    }
                    if stalled >= 2 {
                        unreachable = Some(if last_notice.is_empty() { s(&st["message"]).to_string() } else { last_notice.clone() });
                        break;
                    }
                    match girl.and_then(|g| dist_to(&st, g)) {
                        Some(d) if d > REACH_CM => {
                            let r = game.call("/navigate", Some(&body))?;
                            if r["ok"] != true {
                                unreachable = Some(s(&r["error"]).to_string());
                                break;
                            }
                            walk_from = here;
                            again += 1;
                        }
                        _ => break,
                    }
                }
                sleep(1.0);
            }
            clock(game, true)?;
            let st = game.call("/state", None)?;
            let out = summary(&st, 5);
            // The verdict is measured on the state, never taken from the walk or the game's message: "已到胡桃身边" was
            // shown with her a floor up, 4 to 16 m away, and the tool said nothing (攻略 R2 #13/#16). Not there: an error.
            match goto_verdict(&st, girl, a["place"].as_str()) {
                Ok(how) => {
                    let walked = if again > 0 { format!(" (she was moving; walked again {again} times)") } else { String::new() };
                    text(format!("goto: arrived, {how}{walked}\n{out}"))
                }
                Err(why) => {
                    let walk = match unreachable {
                        Some(w) if !w.trim().is_empty() => format!("; the walk was stopped: {w}"),
                        Some(_) => "; the walk ended where it began twice (no route)".to_string(),
                        None => String::new(),
                    };
                    bail!("goto: FAIL, not arrived: {why}{walk}\n{out}")
                }
            }
        }
        "game_wait" => {
            let until = a["until"].as_str().map(String::from);
            let outing = a["outing"] == true;
            let seconds = a["seconds"].as_f64();
            if until.is_none() && !outing && seconds.is_none() {
                bail!("seconds, until or outing is required");
            }
            // Someone starting to talk to him ends the wait: the clock kept running while she stood there and he said
            // nothing (she asked why he was silent and took it badly). A talk already open (a meal) does not.
            let talk_open = |st: &Value| st["free_talk"]["open"] == true;
            let talking_at_start = talk_open(&game.call("/state", None)?);
            // A time earlier than now is tomorrow's: wait for the clock to wrap past midnight first (a plain string
            // compare ended "until 09:20" at 20:56 at once).
            let clock_now = |st: &Value| st["time"]["clock"].as_str().unwrap_or("").to_string();
            let start_clock = clock_now(&game.call("/state", None)?);
            let mut wrapped = until.as_ref().is_none_or(|u| u.as_str() > start_clock.as_str());
            clock(game, false)?;
            let start = Instant::now();
            let limit = seconds.unwrap_or(arg_f(a, "timeout_s", 600.0));
            sleep(1.0);
            while start.elapsed().as_secs_f64() < limit {
                {
                    let st = game.call("/state", None)?;
                    if !talking_at_start && talk_open(&st) {
                        break;
                    }
                    if outing && st["activity"]["outing_girl"] == -1 {
                        break;
                    }
                    if let Some(u) = &until {
                        let c = clock_now(&st);
                        wrapped |= c < start_clock;
                        if wrapped && c.as_str() >= u.as_str() {
                            break;
                        }
                    }
                }
                sleep(1.0);
            }
            clock(game, true)?;
            text(summary(&game.call("/state", None)?, 5))
        }
        "game_clock" => json_text(game.call("/clock", Some(&json!({"paused": a["paused"] != false})))?),
        "game_ovulate" => {
            let mut body = json!({"girl": a["girl"]});
            if let Some(on) = a["on"].as_bool() { body["ovulate"] = json!(on); }
            json_text(game.call("/pregnancy", Some(&body))?)
        }
        "game_look" => {
            let mut body = json!({"yaw": arg_f(a, "yaw", 0.0)});
            if let Some(p) = a["pitch"].as_f64() {
                body["pitch"] = json!(p);
            }
            json_text(game.call("/look", Some(&body))?)
        }
        "game_phone" => json_text(game.call("/phone", Some(&json!({"text": a["text"]})))?),
        "game_screenshot" => screenshot(game, arg_f(a, "scale", 1.0))?,
        "image_stats" => json_text(image_stats(a["file"].as_str().context("file is required")?, &a["region"])?),
        "image_diff" => json_text(image_diff(a["a"].as_str().context("a is required")?, a["b"].as_str().context("b is required")?,
            a["block"].as_u64().unwrap_or(24).clamp(4, 256) as u32, a["crop"].as_str(), &a["region"], &a["circles"], a["mark"].as_str(), &a["clip"])?),
        "game_inspect" => {
            if a["off"] == true {
                return Ok(json_text(game.call("/inspect", Some(&json!({"off": true})))?));
            }
            let mut body = json!({});
            for k in ["girl", "yaw", "pitch", "distance"] {
                if a[k].is_number() {
                    body[k] = a[k].clone();
                }
            }
            let r = game.call("/inspect", Some(&body))?;
            if r["ok"] != true {
                bail!("inspect: {}", s(&r["error"]));
            }
            // The camera and her place are set the next frames; a moment for the room and her pose to settle.
            sleep(1.5);
            screenshot(game, arg_f(a, "scale", 1.0))?
        }
        "game_log" => {
            let r = game.log(a["lines"].as_u64().unwrap_or(60) as usize, a["contains"].as_str())?;
            text(format!("{}\n{}", s(&r["file"]), s(&r["lines"])))
        }
        "game_warp" => json_text(game.call("/warp", Some(&json!({"girl": a["girl"], "place": a["place"], "x": a["x"], "y": a["y"], "z": a["z"]})))?),
        "game_exec" => json_text(game.call("/exec", Some(&json!({"command": a["command"]})))?),
        "game_trace_start" => {
            let dir = game.root.join("Saved/Profiling");
            std::fs::create_dir_all(&dir)?;
            let name = a["name"].as_str().map(String::from).unwrap_or_else(|| format!("street-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)));
            let file = dir.join(format!("{name}.utrace"));
            let channels = a["channels"].as_str().unwrap_or("default,cpu,gpu,frame,bookmark,loadtime");
            let r = game.call("/exec", Some(&json!({"command": format!("Trace.File \"{}\" {channels}", file.to_string_lossy().replace('\\', "/"))})))?;
            json_text(json!({"file": file.to_string_lossy(), "channels": channels, "reply": r}))
        }
        "game_trace_stop" => json_text(game.call("/exec", Some(&json!({"command": "Trace.Stop"})))?),
        "hscene" => hscene::run(game, a)?,
        "game_call" => {
            let path = a["path"].as_str().context("path is required")?;
            let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
            json_text(game.call(&path, if a["body"].is_null() { None } else { Some(&a["body"]) })?)
        }
        other => bail!("unknown tool {other}"),
    })
}

/// A screenshot of the game window as an MCP image (scale 2..4: high resolution, no UI).
fn screenshot(game: &Game, scale: f64) -> Result<Value> {
    Ok({
        {
            let r = game.call("/screenshot", Some(&json!({"scale": scale})))?;
            let file = r["path"].as_str().context("no screenshot path")?.to_string();
            json!({"content": [{"type": "text", "text": file}, image_part(&file)?], "isError": false})
        }
    })
}

/// Brightness of a region of an image (Rec. 709 luma of the 8-bit pixels): mean, and the shares clipped white and black.
fn image_stats(file: &str, region: &Value) -> Result<Value> {
    let img = image::open(file)?.to_rgb8();
    let r: Vec<f64> = region.as_array().map(|v| v.iter().filter_map(|x| x.as_f64()).collect()).filter(|v: &Vec<f64>| v.len() == 4).unwrap_or(vec![0.19, 0.0, 0.77, 0.72]);
    let (w, h) = (img.width() as f64, img.height() as f64);
    let (x0, y0, x1, y1) = ((r[0] * w) as u32, (r[1] * h) as u32, ((r[2] * w) as u32).min(img.width()), ((r[3] * h) as u32).min(img.height()));
    let (mut sum, mut white, mut black, mut n) = (0.0, 0u64, 0u64, 0u64);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = img.get_pixel(x, y);
            let l = 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64;
            sum += l;
            n += 1;
            if l >= 250.0 { white += 1; }
            if l <= 10.0 { black += 1; }
        }
    }
    let n = n.max(1) as f64;
    Ok(json!({"file": file, "mean": (sum / n * 10.0).round() / 10.0, "white": (white as f64 / n * 1000.0).round() / 1000.0, "black": (black as f64 / n * 1000.0).round() / 1000.0}))
}

/// Two shots of one view, tile by tile (see the image_diff tool): the worst block's mean luma difference and corner,
/// pixels changed by more than 80, the whole image's mean difference; optionally a side-by-side crop around that block.
fn image_diff(a: &str, b: &str, block: u32, crop: Option<&str>, region: &Value, circles: &Value, mark: Option<&str>, clip: &Value) -> Result<Value> {
    let (ia, ib) = (image::open(a)?.to_rgb8(), image::open(b)?.to_rgb8());
    if ia.dimensions() != ib.dimensions() {
        bail!("sizes differ: {:?} and {:?}", ia.dimensions(), ib.dimensions());
    }
    let (w, h) = ia.dimensions();
    let luma = |p: &image::Rgb<u8>| (p[0] as i32 * 77 + p[1] as i32 * 150 + p[2] as i32 * 29) >> 8;
    let (bw, bh) = (w.div_ceil(block), h.div_ceil(block));
    let (mut sum, mut cnt) = (vec![0u64; (bw * bh) as usize], vec![0u32; (bw * bh) as usize]);
    let (mut big, mut all) = (0u64, 0u64);
    // An optional region, as image_stats takes it (fractions of the width / height: x0 y0 x1 y1): the changed pixels
    // are then also counted inside and outside it. A total says how much changed, never whether it changed in the
    // right place; the foreground eye sweep needs "the feature painted on her eyes" apart from "the same feature
    // painted on her nose" (2026-12-01).
    let rect: Option<(u32, u32, u32, u32)> = region
        .as_array()
        .map(|v| v.iter().filter_map(|x| x.as_f64()).collect::<Vec<f64>>())
        .filter(|v| v.len() == 4)
        .map(|r| {
            let (fw, fh) = (w as f64, h as f64);
            ((r[0] * fw).max(0.0) as u32, (r[1] * fh).max(0.0) as u32, ((r[2] * fw) as u32).min(w), ((r[3] * fh) as u32).min(h))
        });
    // Circles instead of a rectangle, united, as [cx, cy, r] (cx / cy fractions of the width and height, r of the
    // width). A rectangle cannot answer the question the eye sweep asks: her nose bridge sits BETWEEN her eyes, so any
    // box holding both eyes holds the bleed as well. One circle per eye and eyebrow does separate them.
    let discs: Vec<(f64, f64, f64)> = circles
        .as_array()
        .map(|v| v.iter().filter_map(|c| {
            let c = c.as_array()?;
            if c.len() < 3 { return None; }
            Some((c[0].as_f64()? * w as f64, c[1].as_f64()? * h as f64, c[2].as_f64()? * w as f64))
        }).collect())
        .unwrap_or_default();
    // clip (x0 y0 x1 y1, fractions): pixels outside are not looked at at all. Two shots of the same still view differ
    // in the reader's own panels -- its FPS read-out alone was 500 changed pixels, more than this feature paints
    // (2026-12-01) -- so a measurement of the character has to be told where the character is.
    let keep: Option<(u32, u32, u32, u32)> = clip
        .as_array()
        .map(|v| v.iter().filter_map(|x| x.as_f64()).collect::<Vec<f64>>())
        .filter(|v| v.len() == 4)
        .map(|r| {
            let (fw, fh) = (w as f64, h as f64);
            ((r[0] * fw).max(0.0) as u32, (r[1] * fh).max(0.0) as u32, ((r[2] * fw) as u32).min(w), ((r[3] * fh) as u32).min(h))
        });
    let looked = |x: u32, y: u32| keep.map_or(true, |(x0, y0, x1, y1)| x >= x0 && x < x1 && y >= y0 && y < y1);
    let (mut in_big, mut out_big, mut in_sum, mut out_sum, mut in_n, mut out_n) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for y in 0..h {
        for x in 0..w {
            if !looked(x, y) { continue; }
            let d = (luma(ia.get_pixel(x, y)) - luma(ib.get_pixel(x, y))).unsigned_abs() as u64;
            let t = ((y / block) * bw + x / block) as usize;
            sum[t] += d;
            cnt[t] += 1;
            all += d;
            if d > 80 { big += 1; }
            if rect.is_some() || !discs.is_empty() {
                let inside = rect.map_or(false, |(x0, y0, x1, y1)| x >= x0 && x < x1 && y >= y0 && y < y1)
                    || discs.iter().any(|&(cx, cy, r)| {
                        let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                        dx * dx + dy * dy <= r * r
                    });
                if inside { in_sum += d; in_n += 1; if d > 80 { in_big += 1; } }
                else { out_sum += d; out_n += 1; if d > 80 { out_big += 1; } }
            }
        }
    }
    // mark: picture b with the circles outlined in green and every changed pixel outside them in red, so a mask can be
    // checked by eye instead of trusted (2026-12-01: the sweep before this one measured the back of her head for a day).
    if let Some(out) = mark {
        let mut sheet = ib.clone();
        for y in 0..h {
            for x in 0..w {
                let d = (luma(ia.get_pixel(x, y)) - luma(ib.get_pixel(x, y))).unsigned_abs();
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                if !looked(x, y) {
                    let p = sheet.get_pixel(x, y).0;
                    sheet.put_pixel(x, y, image::Rgb([p[0] / 3 + 60, p[1] / 3, p[2] / 3]));
                    continue;
                }
                let near_edge = discs.iter().any(|&(cx, cy, r)| {
                    let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                    (dist - r).abs() <= 1.0
                });
                let inside = rect.map_or(false, |(x0, y0, x1, y1)| x >= x0 && x < x1 && y >= y0 && y < y1)
                    || discs.iter().any(|&(cx, cy, r)| (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r);
                if near_edge { sheet.put_pixel(x, y, image::Rgb([0, 255, 0])); }
                else if d > 80 && !inside { sheet.put_pixel(x, y, image::Rgb([255, 0, 0])); }
                else if d > 80 { sheet.put_pixel(x, y, image::Rgb([0, 128, 255])); }
            }
        }
        sheet.save(out)?;
    }
    let (mut worst, mut wi) = (0.0f64, 0usize);
    for t in 0..sum.len() {
        let m = sum[t] as f64 / cnt[t].max(1) as f64;
        if m > worst { worst = m; wi = t; }
    }
    let (tx, ty) = ((wi as u32 % bw) * block, (wi as u32 / bw) * block);
    if let Some(out) = crop {
        let side = 240u32.min(w).min(h);
        let cx = (tx + block / 2).saturating_sub(side / 2).min(w - side);
        let cy = (ty + block / 2).saturating_sub(side / 2).min(h - side);
        let mut sheet = image::RgbImage::new(side * 4, side * 2);
        for (k, img) in [&ia, &ib].into_iter().enumerate() {
            for y in 0..side * 2 {
                for x in 0..side * 2 {
                    let (sx, sy) = (cx + x / 2, cy + y / 2);
                    let edge = (sx == tx || sx == tx + block - 1) && sy >= ty && sy < ty + block
                        || (sy == ty || sy == ty + block - 1) && sx >= tx && sx < tx + block;
                    let p = if edge { image::Rgb([255, 0, 0]) } else { *img.get_pixel(sx, sy) };
                    sheet.put_pixel(k as u32 * side * 2 + x, y, p);
                }
            }
        }
        sheet.save(out)?;
    }
    let mut out = json!({"tile": (worst * 10.0).round() / 10.0, "x": tx, "y": ty, "block": block, "changed_px": big,
        "mean": ((all as f64 / (w as f64 * h as f64)) * 100.0).round() / 100.0, "crop": crop});
    if let Some((x0, y0, x1, y1)) = keep { out["clip_px"] = json!([x0, y0, x1, y1]); }
    if rect.is_some() || !discs.is_empty() {
        if let Some((x0, y0, x1, y1)) = rect { out["region_px"] = json!([x0, y0, x1, y1]); }
        if !discs.is_empty() { out["circles"] = json!(discs.len()); }
        out["in_px_total"] = json!(in_n);
        out["changed_in"] = json!(in_big);
        out["changed_out"] = json!(out_big);
        out["mean_in"] = json!((in_sum as f64 / in_n.max(1) as f64 * 100.0).round() / 100.0);
        out["mean_out"] = json!((out_sum as f64 / out_n.max(1) as f64 * 100.0).round() / 100.0);
    }
    Ok(out)
}

/// An image file as MCP image content (JPEG, at most 1600 wide). It is written a frame or two after the request: waits
/// until it is there and its size stops changing.
pub(crate) fn image_part(file: &str) -> Result<Value> {
    let start = Instant::now();
    let mut last = 0;
    loop {
        let size = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
        if size > 0 && size == last {
            break;
        }
        if start.elapsed() > Duration::from_secs(15) {
            bail!("image not written: {file}");
        }
        last = size;
        sleep(0.4);
    }
    let img = image::open(file)?.to_rgb8();
    let img = if img.width() > 1600 { image::imageops::resize(&img, 1600, img.height() * 1600 / img.width(), image::imageops::FilterType::Triangle) } else { img };
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&img)?;
    Ok(json!({"type": "image", "data": base64::engine::general_purpose::STANDARD.encode(jpeg), "mimeType": "image/jpeg"}))
}

impl ServerHandler for App {
    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListToolsResult, rmcp::ErrorData> {
        serde_json::from_value(json!({"tools": tools()})).map_err(|e| rmcp::ErrorData::internal_error(e.to_string(), None))
    }
    async fn call_tool(&self, request: CallToolRequestParams, _c: RequestContext<RoleServer>) -> Result<CallToolResponse, rmcp::ErrorData> {
        let args = Value::Object(request.arguments.unwrap_or_default());
        let game = self.0.clone();
        let name = request.name.to_string();
        // The control channel is blocking HTTP and the waits are real time: off the async runtime.
        let result = tokio::task::spawn_blocking(move || run(&game, &name, &args)).await;
        let value = match result {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
            Err(e) => json!({"content": [{"type": "text", "text": e.to_string()}], "isError": true}),
        };
        serde_json::from_value::<CallToolResult>(value).map(Into::into).map_err(|e| rmcp::ErrorData::internal_error(e.to_string(), None))
    }
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("ok-game", "0.1.0"))
            .with_instructions("Every mode of the game keeps its control channels open: game_instances lists the running games; ui_* act on any mode, reader_call on the card reader, pair_call on the 1-on-1 scene, studio_* on OK Studio, game_* on the street. StreetSocial through its control channel. game_launch if game_state says the channel is not up. Keys act only while the clock runs (game_key does it). Talk: walk to her (game_goto girl), game_key E, then game_talk. Profiling: game_exec, game_trace_start/stop. OK Studio (SceneEditor): the studio_* tools on its own port (OK_STUDIO_PORT, default 47890); studio_launch when studio_state says it is not running; studio_state lists the objects and their ids.")
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let game = Arc::new(Game::locate()?);
    let argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(String::as_str) == Some("--check") {
        // Development check without an MCP client: the checkout, the port and whether the game answers.
        println!("root={} port={} up={}", game.root.display(), game.port, game.up());
        return Ok(());
    }
    if argv.get(1).map(String::as_str) == Some("call") {
        // ok-game-mcp call TOOL [JSON]: the same tools from a shell (scripts, or a session without the MCP loaded).
        let name = argv.get(2).context("call TOOL [JSON] | call TOOL --describe | call --list")?.clone();
        // Asking what a tool takes must never run it. Without this, the only way to ask was to call it with a made-up
        // field and read the error ??and a tool that ignores unknown fields answers that by doing its job (2026-11-19:
        // `reader_launch {"help":true}` started a card reader inside someone else's exclusive measurement).
        let describe = argv.iter().any(|x| x == "--describe" || x == "--schema");
        if name == "--list" || describe || name == "--describe" || name == "--schema" {
            let want = if name.starts_with("--") { argv.get(3).cloned() } else { Some(name.clone()) };
            for t in tools().as_array().into_iter().flatten() {
                if want.as_deref().is_some_and(|w| t["name"] != w) { continue }
                if want.is_none() { println!("{}", s(&t["name"])); continue }
                println!("{}", serde_json::to_string_pretty(t)?);
            }
            return Ok(());
        }
        let args: Value = call_json_arg(&argv)?;
        let tool = name.clone();
        let r = tokio::task::spawn_blocking(move || run(&game, &tool, &args)).await??;
        for c in r["content"].as_array().into_iter().flatten() {
            if c["type"] == "text" { println!("{}", s(&c["text"])); } else { println!("[{} {} bytes]", s(&c["type"]), c["data"].as_str().map(str::len).unwrap_or(0)); }
        }
        // A reply the tool marked as an error is a failed call: exit 1, not 0. Without this a refused command
        // (`studio_cmd` with an id the studio does not know: {"ok": false}) printed its error and exited 0, and a
        // script that only looked at the exit code took it for done (2026-12-02).
        if call_failed(&r) {
            eprintln!("Error: {name} answered with an error (above)");
            std::process::exit(1);
        }
        return Ok(());
    }
    let service = App(game).serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}

/// The JSON of `call TOOL JSON`: every argument after TOOL, joined by one space. Windows PowerShell 5.1 does not quote
/// an argument that already contains `"`, so `{\"command\":\"ok.Debug.HideParts Part_3\"}` arrived as two arguments,
/// split at the space; only the first was read and it failed to parse ("EOF while parsing a string"), and a script
/// that discarded the output never knew the command did not run (2026-12-02, C056: three rounds of "HideParts does
/// nothing"). A JSON value never has two spaces in a row outside a string, and inside one PowerShell only ever splits
/// at the one space it found, so joining with one space puts it back.
/// Whether `call` must exit non-zero: the tool marked its reply `isError`.
fn call_failed(r: &Value) -> bool {
    r["isError"] == true
}

fn call_json_arg(argv: &[String]) -> Result<Value> {
    let parts: Vec<&str> = argv.iter().skip(3).map(String::as_str).filter(|a| *a != "--describe" && *a != "--schema").collect();
    if parts.is_empty() { return Ok(json!({})); }
    // `@file`: the JSON from a file, which no shell rewrites (the one way that works the same from every shell).
    let joined = parts.join(" ");
    let text = match joined.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path.trim()).with_context(|| format!("call: cannot read the JSON file {}", path.trim()))?,
        None => joined,
    };
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| {
        // Windows PowerShell 5.1 drops the inner quotes of '{"id":"x"}' on the way to an exe: the tool got {id:x}.
        // Said so plainly, instead of serde's "key must be a string" that reads like a bug of ours (2026-12-02).
        let stripped = text.trim_start().starts_with('{') && !text.contains('"') && text.contains(':');
        if stripped {
            anyhow!("call: the JSON arrived without its quotes ({text}): Windows PowerShell 5.1 drops the inner \" of \
                     '{{\"k\":\"v\"}}'. Write '{{\\\"k\\\":\\\"v\\\"}}', or put the JSON in a file and pass @file. ({e})")
        } else {
            anyhow!("call: the JSON does not parse ({e}): {text}")
        }
    })?;
    if !v.is_object() { bail!("call: the arguments must be a JSON object, got {text}"); }
    Ok(v)
}

#[cfg(test)]
mod call_arg_tests {
    use super::*;
    /// A value with a space, as Windows PowerShell 5.1 passes it (split in two), still reaches the tool whole.
    /// Reverse: read only `argv[3]` again and this fails with the parse error the scripts hit.
    #[test]
    fn json_split_at_a_space_by_powershell_is_joined_back() {
        let argv: Vec<String> = ["ok-game-mcp", "call", "ui_exec", "{\"command\":\"ok.Debug.HideParts", "Part_3,Part_4\"}"]
            .iter().map(|s| s.to_string()).collect();
        assert_eq!(call_json_arg(&argv).unwrap()["command"], "ok.Debug.HideParts Part_3,Part_4");
        let whole: Vec<String> = ["ok-game-mcp", "call", "ui_exec", "{\"command\":\"ok.Debug.DumpParts\"}"].iter().map(|s| s.to_string()).collect();
        assert_eq!(call_json_arg(&whole).unwrap()["command"], "ok.Debug.DumpParts");
        let none: Vec<String> = ["ok-game-mcp", "call", "state"].iter().map(|s| s.to_string()).collect();
        assert_eq!(call_json_arg(&none).unwrap(), json!({}));
    }

    /// Arguments that cannot reach the tool are an error, never an empty call: the quotes PowerShell 5.1 strips,
    /// a cut-off JSON, a non-object. `@file` reads the JSON from a file. Reverse: make call_json_arg return
    /// `Ok(json!({}))` on a parse error and every assert_err here fails.
    #[test]
    fn arguments_that_cannot_be_delivered_are_errors() {
        let argv = |a: &str| -> Vec<String> { vec!["ok-game-mcp".into(), "call".into(), "studio_cmd".into(), a.into()] };
        let e = call_json_arg(&argv("{id:chara.pause,arg:true}")).unwrap_err().to_string();
        assert!(e.contains("PowerShell 5.1") && e.contains("@file"), "{e}");
        assert!(call_json_arg(&argv("{\"id\":\"chara.pause\",\"arg\":")).is_err());
        assert!(call_json_arg(&argv("[1,2]")).is_err());
        let file = std::env::temp_dir().join(format!("ok-game-mcp-call-{}.json", std::process::id()));
        std::fs::write(&file, "\u{feff}{\"id\":\"chara.pause\",\"arg\":\"a b\"}").unwrap();
        let v = call_json_arg(&argv(&format!("@{}", file.display()))).unwrap();
        let _ = std::fs::remove_file(&file);
        assert_eq!(v["arg"], "a b");
        assert!(call_json_arg(&argv("@Z:/no/such/file.json")).is_err());
    }

    /// A refused command exits non-zero: the reply studio.rs builds for {"ok": false} is a failed call.
    /// Reverse: make call_failed return false and this fails.
    #[test]
    fn a_refused_command_is_a_failed_call() {
        assert!(call_failed(&crate::studio::reply_for_test("cmd", json!({"ok": false, "error": "command failed or unknown: x"}))));
        assert!(!call_failed(&crate::studio::reply_for_test("cmd", json!({"ok": true}))));
    }
}

#[cfg(test)]
mod goto_tests {
    use super::*;
    fn state(target: i64, place: &str, player_z: f64, her: Value) -> Value {
        json!({"target": target, "player": {"x": 0.0, "y": 0.0, "z": player_z, "place": place}, "girls": [her]})
    }
    /// 攻略 R2 #16 as the state showed it: 胡桃 (5) at the cafeteria's 5F (z 2820), him on 1F (z 1200) under her, flat
    /// 1.2 m. The old check (flat dist only) called that arrived. Reverse: drop the floor test in goto_verdict and the
    /// first assert fails.
    #[test]
    fn a_girl_a_floor_up_is_not_reached() {
        let st = state(-1, "cafeteria", 1200.0, json!({"slot": 5, "dist": 120.0, "z": 2820.0}));
        let e = goto_verdict(&st, Some(5), None).unwrap_err();
        assert!(e.contains("another floor"), "{e}");
        assert!(dist_from_old_check(&st, 5) <= REACH_CM, "the case must be one the old flat check passed");
        let same = state(-1, "cafeteria", 2820.0, json!({"slot": 5, "dist": 120.0, "z": 2822.0}));
        assert!(goto_verdict(&same, Some(5), None).is_ok());
    }
    /// 攻略 R2 #13: she walked on and the goto ended 6 to 8 m short. Reverse: make the reach check `flat > 1000.0`
    /// and this fails.
    #[test]
    fn a_girl_out_of_reach_on_his_floor_fails() {
        let st = state(-1, "street", 0.0, json!({"slot": 3, "dist": 700.0, "z": 10.0}));
        assert!(goto_verdict(&st, Some(3), None).unwrap_err().contains("7.0 m away"));
        let talking = state(3, "street", 0.0, json!({"slot": 3, "dist": 700.0, "z": 10.0}));
        assert!(goto_verdict(&talking, Some(3), None).is_ok(), "talking with her is there, wherever she stands");
        let other = state(4, "street", 0.0, json!({"slot": 3, "dist": 100.0, "z": 0.0}));
        assert!(goto_verdict(&other, Some(3), None).is_err(), "someone else talking to him is not reaching her");
    }
    /// No numbers is no arrival: a state without her or without his height fails. Reverse: return Ok on a missing
    /// girl and this fails.
    #[test]
    fn missing_numbers_are_a_failure() {
        let st = json!({"target": -1, "player": {"x": 0.0, "y": 0.0, "place": "street"}, "girls": [{"slot": 5, "dist": 10.0, "z": 0.0}]});
        assert!(goto_verdict(&st, Some(5), None).is_err());
        assert!(goto_verdict(&st, Some(6), None).is_err());
        assert!(goto_verdict(&st, Some(5), Some("x")).is_err());
    }
    #[test]
    fn a_place_is_reached_when_he_is_in_it() {
        let st = state(-1, "cafeteria", 0.0, json!({"slot": 1, "dist": 0.0, "z": 0.0}));
        assert!(goto_verdict(&st, None, Some("cafeteria")).is_ok());
        assert!(goto_verdict(&st, None, Some("library")).unwrap_err().contains("not in library"));
    }
    /// What the tool used before: the game's flat `dist`, nothing else.
    fn dist_from_old_check(st: &Value, g: i64) -> f64 {
        st["girls"].as_array().unwrap().iter().find(|x| x["slot"].as_i64() == Some(g)).unwrap()["dist"].as_f64().unwrap()
    }
}

#[cfg(test)]
mod schema_tests {
    /// **The gate**: every tool whose fields belong to its action, and every free-form object property, says so
    /// in its schema. A client may drop what the schema does not name, and one does: the fields of
    /// `reader_call open` / `control_set` never reached the game and it answered `Unknown action`
    /// (E, 2026-12-02). Reverse test: take `dispatch(` off `reader_call` in control.rs, or
    /// `additionalProperties` off `game_call`'s `body`, and this names the one that went closed.
    #[test]
    fn every_bag_of_fields_is_declared_open() {
        let tools = super::tools();
        let mut checked = 0;
        for tool in tools.as_array().expect("tool list") {
            for bag in crate::guard::open_bags(tool) {
                checked += 1;
                assert!(crate::guard::is_open(tool, &bag),
                    "{} {} takes fields its schema does not name, and does not declare additionalProperties",
                    tool["name"], if bag.is_empty() { "itself".into() } else { format!("'s {bag}") });
            }
        }
        // The tools that have such a bag today: reader_call, mod_call, game_call.body, studio_patch.fields,
        // studio_scene.post. If this drops to 0 the loop above stopped checking anything.
        assert!(checked >= 5, "only {checked} bags found: the check stopped finding them");
    }
}
