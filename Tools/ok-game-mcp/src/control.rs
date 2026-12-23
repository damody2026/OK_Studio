//! Every mode's control channels, always open (Docs/GAME_CONTROL_CHANNELS.md): each running game writes
//! Saved/OKControl/<pid>.json with its ports and mailbox. game_instances lists them, game_select picks which one the tools
//! act on. ui_* speak to any mode's UI channel, reader_call to the card reader's mailbox, pair_call to the 1-on-1 scene.
use crate::game::{http, http_text};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static SELECTED: AtomicU32 = AtomicU32::new(0);
/// The game this server started (game_launch): with nothing selected the tools act on it, not on the newest game of the
/// checkout. The newest was another session's sandbox game, and that session's game_stop closed it (2026-11-08, the
/// conquest game's "silent ends" at 00:24, 01:15 and 19:04: the window closed, no error in the log).
static OWN: AtomicU32 = AtomicU32::new(0);
static LAST_ID: AtomicU64 = AtomicU64::new(0);

/// Starting a game makes it the one the tools act on: a pid selected before (game_select) is dropped with it. Kept, the
/// launch waited on the selected game, closed for the restart, and timed out after half an hour (R6-188).
pub fn set_own(pid: u32) {
    OWN.store(pid, Ordering::Relaxed);
    SELECTED.store(0, Ordering::Relaxed);
}

/// This server's own game, when it started one that still runs and has written its channels.
pub fn own_ready(root: &Path) -> bool {
    let own = OWN.load(Ordering::Relaxed);
    own != 0 && instances(root).iter().any(|v| v["pid"].as_u64() == Some(own.into()) && v["port_street"].is_string())
}

/// Whether the game the tools act on now is one this server may stop: selected (game_select), or started here.
pub fn may_stop(root: &Path) -> bool {
    SELECTED.load(Ordering::Relaxed) != 0 || own_ready(root)
}

/// The pids of game processes alive now (editor -game, packaged game, city build). Only these: Windows gives a dead
/// game's pid out again, and a registry file left by a crashed game then named conhost.exe or ShellExperienceHost.exe
/// as a running game (2026-11-17: two such entries made every change with nothing picked be refused).
fn live_pids() -> Vec<u32> {
    let Ok(out) = Command::new("tasklist").args(["/NH", "/FO", "CSV"]).output() else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut f = l.trim_start_matches('"').split("\",\"");
            let image = f.next()?.to_ascii_lowercase();
            let game = image.starts_with("unrealeditor") || image.starts_with("openkoikatsu") || image.starts_with("streetsocialcity");
            if game { f.next()?.parse().ok() } else { None }
        })
        .collect()
}

/// The running games of this checkout, oldest first.
pub fn instances(root: &Path) -> Vec<Value> {
    let Ok(dir) = std::fs::read_dir(root.join("Saved/OKControl")) else { return Vec::new() };
    let live = live_pids();
    let mut found: Vec<Value> = dir
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_str::<Value>(std::fs::read_to_string(e.path()).ok()?.trim_start_matches('\u{feff}')).ok())
        .filter(|v| v["pid"].as_u64().is_some_and(|p| live.contains(&(p as u32))))
        .collect();
    found.sort_by_key(|v| v["started"].as_i64().unwrap_or(0));
    found
}

thread_local! {
    /// Whether the tool call running on this thread changes a game (load, set, press, key...) rather than only reads it.
    static CALL_MUTATES: Cell<bool> = const { Cell::new(false) };
    /// The game the call went to when nothing picked it (game_select, OK_GAME_PID, game_launch): shown in the reply.
    static DEFAULT_TARGET: Cell<u32> = const { Cell::new(0) };
}

/// Marks the call about to run on this thread; returns nothing to undo (every call sets it first).
pub fn begin_call(mutates: bool) {
    CALL_MUTATES.with(|c| c.set(mutates));
    DEFAULT_TARGET.with(|c| c.set(0));
}

/// The pid the last call on this thread went to by default (nothing selected), or 0.
pub fn default_target() -> u32 {
    DEFAULT_TARGET.with(Cell::get)
}

/// Whether a tool call changes the game it goes to. Reads may go to the newest game when several run; changes may not
/// (2026-11-16: reader_call load with nothing selected opened a card in another session's card reader).
pub fn mutates(name: &str, a: &Value) -> bool {
    match name {
        "game_instances" | "game_select" | "game_launch" | "game_stop" | "image_stats" | "image_diff" => false,
        "game_state" | "game_buttons" | "game_screenshot" | "game_log" => false,
        "ui_state" | "ui_widgets" | "ui_screenshot" | "ui_focus" => false,
        "reader_call" => !matches!(a["action"].as_str().unwrap_or(""), "state" | "cards" | "parameters" | "get" | "controls" | "views" | "measure" | "catalog" | "screenshot" | "snapshot" | "eye_page" | "appearance_page" | "thumbnails" | "squeeze_stats"),
        "pair_call" => !a["path"].as_str().is_some_and(|p| p.starts_with("/stats") || p.starts_with("/pose")),
        "studio_launch" => false,
        "reader_launch" | "reader_stop" => false,
        "hscene" => crate::hscene::mutates(a),
        "studio_state" | "studio_inspect" | "studio_scenes" | "studio_catalog" | "studio_catalog_search" | "studio_bones" | "studio_bounds"
        | "studio_report" | "studio_capture" | "studio_ui_shot" => false,
        _ => true,
    }
}

/// This process's Claude session: the nearest claude.exe above it, "pid yyyyMMddHHmmss" (as Tools/ok_instance.lua
/// record_launch writes it), or None outside a session.
fn my_session() -> Option<&'static str> {
    static SESSION: OnceLock<Option<String>> = OnceLock::new();
    SESSION
        .get_or_init(|| {
            let script = format!(
                "$p = Get-CimInstance Win32_Process -Filter \"ProcessId={}\"; for ($i = 0; $i -lt 16 -and $p; $i++) {{ $p = Get-CimInstance Win32_Process -Filter \"ProcessId=$($p.ParentProcessId)\"; if ($p -and $p.Name -eq 'claude.exe') {{ '' + $p.ProcessId + ' ' + $p.CreationDate.ToString('yyyyMMddHHmmss'); break }} }}",
                std::process::id()
            );
            let out = Command::new("powershell").args(["-NoProfile", "-Command", &script]).output().ok()?;
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (!text.is_empty()).then_some(text)
        })
        .as_deref()
}

/// Whether this session started the game: game_launch here, or CardReaderDevelopment.cmd / SceneEditor.cmd /
/// studio_launch run from this Claude session (their launchers record it under Saved/OKControl/launched).
fn is_mine(root: &Path, pid: u64) -> bool {
    if pid == u64::from(OWN.load(Ordering::Relaxed)) && pid != 0 {
        return true;
    }
    let Some(me) = my_session() else { return false };
    std::fs::read_to_string(root.join("Saved/OKControl/launched").join(format!("{pid}.json")))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
        .is_some_and(|v| v["session"].as_str() == Some(me))
}

/// The pid this call is acting on: the one the caller named with `OK_GAME_PID` or game_select, else the one the last
/// lookup on this thread chose, else this session's own game. 0 when there is none (nothing to end on a timeout).
pub fn acting_pid() -> u32 {
    if let Some(pid) = std::env::var("OK_GAME_PID").ok().and_then(|p| p.trim().parse::<u32>().ok()).filter(|p| *p != 0) {
        return pid;
    }
    let selected = SELECTED.load(Ordering::Relaxed);
    if selected != 0 {
        return selected;
    }
    let default = default_target();
    if default != 0 {
        return default;
    }
    OWN.load(Ordering::Relaxed)
}

/// Whether this session may end that game when it hangs: the caller named it with `OK_GAME_PID`, or this session
/// started it. Nothing else is ever ended -- another session's game on the same machine is not ours to kill.
pub fn owned(root: &Path, pid: u32) -> bool {
    if std::env::var("OK_GAME_PID").ok().and_then(|p| p.trim().parse::<u32>().ok()) == Some(pid) {
        return true;
    }
    is_mine(root, u64::from(pid))
}

/// The games listed for a caller that has to pick one.
fn listing(all: &[Value]) -> String {
    all.iter()
        .map(|v| format!("pid {} ({} {})", v["pid"], v["game_mode"].as_str().or(v["mode"].as_str()).unwrap_or("?"), v["map"].as_str().unwrap_or("?")))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The game the tools act on for this value: the selected one (game_select, OK_GAME_PID), else this session's own, else
/// the only one that has it. With several and none picked, a change is refused (listing them); a read goes to the newest
/// and the reply says which pid answered.
fn target(root: &Path, key: &str) -> Result<Option<Value>> {
    // OK_GAME_PID picks the game as game_select does, for `ok-game-mcp call` (a process per call keeps no selection).
    let env_pid = std::env::var("OK_GAME_PID").ok().and_then(|p| p.trim().parse::<u32>().ok()).unwrap_or(0);
    let selected = if env_pid != 0 { env_pid } else { SELECTED.load(Ordering::Relaxed) };
    if selected != 0 {
        // A game named by its pid needs no list of what runs: tasklist took 1.1 of the 1.2 s of every call (2026-12-23). One
        // that has gone answers on no port, and the call says so.
        if let Some(v) = std::fs::read_to_string(root.join("Saved/OKControl").join(format!("{selected}.json"))).ok()
            .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()) {
            return Ok(Some(v));
        }
        return Ok(instances(root).into_iter().find(|v| v["pid"].as_u64() == Some(selected.into())));
    }
    let all = instances(root);
    let own = OWN.load(Ordering::Relaxed);
    if own != 0 {
        if let Some(v) = all.iter().find(|v| v["pid"].as_u64() == Some(own.into())) {
            return Ok(v[key].is_string().then(|| v.clone()));
        }
    }
    let with: Vec<Value> = all.into_iter().filter(|v| v[key].is_string()).collect();
    let mine: Vec<Value> = with.iter().filter(|v| v["pid"].as_u64().is_some_and(|p| is_mine(root, p))).cloned().collect();
    let pool = if mine.is_empty() { &with } else { &mine };
    if pool.len() > 1 && CALL_MUTATES.with(Cell::get) {
        bail!(
            "ambiguous_target: {} games run and none is picked for a change: game_select one (or OK_GAME_PID for ok-game-mcp call): {}",
            pool.len(),
            listing(pool)
        );
    }
    let chosen = pool.last().cloned();
    if let Some(pid) = chosen.as_ref().and_then(|v| v["pid"].as_u64()) {
        DEFAULT_TARGET.with(|c| c.set(pid as u32));
    }
    Ok(chosen)
}

/// The channel's port in the running game (the registry writes values as text), else the default.
pub fn port(root: &Path, channel: &str, default: u16) -> Result<u16> {
    let key = format!("port_{channel}");
    Ok(target(root, &key)?.and_then(|v| v[&key].as_str()?.parse().ok()).unwrap_or(default))
}

fn base(root: &Path) -> u16 {
    std::fs::read_to_string(root.join("local-instance.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v["port_base"].as_u64())
        .unwrap_or(47860) as u16
}

fn ui(root: &Path, path: &str, body: Option<&Value>) -> Result<Value> {
    let port = port(root, "ui", base(root) + 12)?;
    // A hung game (GPU device hang) keeps its socket open and never replies: wait only so long, then end it
    // (watchdog.rs). The deadline is OK_MCP_TIMEOUT_CALL / OK_MCP_TIMEOUT.
    let deadline = crate::watchdog::secs("call", 60.);
    let began = std::time::Instant::now();
    let r = match http(port, path, body, Duration::from_secs_f64(deadline.max(1.)), || {
        format!("no game answers on the UI channel 127.0.0.1:{port} (game_instances lists what runs)")
    }) {
        Ok(r) => r,
        Err(e) => {
            // Only a wait that actually ran out is a hang; a refused connection or a bad reply comes back at once.
            let waited = began.elapsed().as_secs_f64();
            if waited < deadline * 0.9 {
                return Err(e);
            }
            let pid = acting_pid();
            bail!("{e}\n{}", crate::watchdog::timed_out(root, pid, waited, &format!("the UI channel {path}")));
        }
    };
    if r["ok"] == false {
        bail!("{}", r["error"].as_str().unwrap_or("failed"));
    }
    Ok(r)
}

/// One request through the card reader's mailbox; the reply's result. Edits need the session and revision of now: they are
/// read first when not given.
fn reader(root: &Path, a: &Value) -> Result<Value> {
    let action = a["action"].as_str().context("action is required")?;
    // (a picked game whose mailbox is not up yet is still starting: not the same as no card reader at all)
    let picked = target(root, "mailbox")?;
    let mailbox = match picked.as_ref().and_then(|v| v["mailbox"].as_str().map(String::from)) {
        Some(m) => m,
        None => {
            let env_pid = std::env::var("OK_GAME_PID").ok().and_then(|p| p.trim().parse::<u32>().ok()).unwrap_or(0);
            let chosen = if env_pid != 0 { env_pid } else { SELECTED.load(Ordering::Relaxed) };
            match picked.and_then(|v| v["pid"].as_u64()).or((chosen != 0).then_some(chosen.into())) {
                Some(pid) => bail!("not_ready: game pid {pid} has no card reader mailbox yet (still starting, or not the card reader); retry, or game_instances"),
                None => bail!("no_reader: no running game has a card reader mailbox (game_instances)"),
            }
        }
    };
    let mut body = a.clone();
    if action != "state" && body["session"].is_null() {
        let state = mailbox_call(root, Path::new(&mailbox), &json!({"action": "state"}), 10.)?;
        body["session"] = state["session"].clone();
        if body["revision"].is_null() {
            body["revision"] = state["revision"].clone();
        }
    }
    let timeout = a["timeout_s"].as_f64().unwrap_or_else(|| crate::watchdog::secs("reader", if action == "state" { 10. } else { 120. }));
    mailbox_call(root, Path::new(&mailbox), &body, timeout)
}

/// `checkout` is the tree the game runs from (for the watchdog); `root` is that reader's mailbox folder.
fn mailbox_call(checkout: &Path, root: &Path, body: &Value, timeout: f64) -> Result<Value> {
    // The mailbox is there before the reader can answer it: a reader still loading its modules on a busy machine was ended
    // as a hung one after 10 s (2026-12-23). Asked again once it answers at all.
    match mailbox_once(root, body, timeout) {
        Err(e) if e.to_string().starts_with("no_answer:") => {
            let pid = acting_pid();
            if crate::watchdog::wait_started(checkout, pid) { return mailbox_once(root, body, timeout).map_err(|e| ended(checkout, pid, timeout, e)); }
            Err(ended(checkout, pid, timeout, e))
        }
        other => other,
    }
}
fn ended(checkout: &Path, pid: u32, timeout: f64, e: anyhow::Error) -> anyhow::Error {
    // The mailbox is answered from the reader's own tick: a hung game (GPU device hang) never gets back to it. End it
    // rather than leave it stuck for ever -- only if it is this session's and answers nothing (watchdog.rs).
    if !e.to_string().starts_with("no_answer:") { return e; }
    anyhow::anyhow!("the card reader did not answer in {timeout} s\n{}", crate::watchdog::timed_out(checkout, pid, timeout, "the card reader mailbox"))
}
fn mailbox_once(root: &Path, body: &Value, timeout: f64) -> Result<Value> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?;
    let id = format!("{:032x}", now.as_nanos() + u128::from(LAST_ID.fetch_add(1, Ordering::Relaxed)));
    let name = format!("{id}.json");
    let mut payload = body.clone();
    payload["deadline"] = (now.as_secs_f64() + timeout).into();
    // Who is asking (the HTTP channel sends the same as X-OK-From): the reader logs it with the operation, so a
    // command from a tool that forgot OK_GAME_PID can be told apart from this session's own (2026-11-19).
    payload["from"] = crate::game::from_who().into();
    let request = root.join("requests").join(&name);
    let temp = root.join("requests").join(format!("{id}.tmp"));
    std::fs::write(&temp, payload.to_string())?;
    std::fs::rename(&temp, &request)?;
    let response = root.join("responses").join(&name);
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < timeout {
        if let Ok(text) = std::fs::read_to_string(&response) {
            let _ = std::fs::remove_file(&response);
            let r: Value = serde_json::from_str(&text)?;
            if r["ok"] != true {
                // "<code>: <error>" (OKCharacterMCP.cpp Finish): busy, bad_request, stale, expired, wrong_screen. A
                // caller retries "busy:" after state shows busy=false; the others are real refusals.
                let error = r["error"].as_str().unwrap_or("failed");
                match r["code"].as_str() {
                    Some(code) => bail!("{code}: {error}"),
                    None => bail!("{error}"),
                }
            }
            return Ok(r["result"].clone());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = std::fs::remove_file(&request);
    bail!("no_answer: nothing in {timeout} s")
}

pub fn tools() -> Vec<Value> {
    let t = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({"name": name, "description": description, "inputSchema": {"type": "object", "properties": properties, "required": required}})
    };
    let which = || json!({"label": {"type": "string"}, "index": {"type": "integer", "description": "which of several with this label, from 0"}});
    let mut set = which();
    set["key"] = json!({"type": "string", "description": "a control's key from ui_widgets"});
    set["value"] = json!({"description": "number, text, true/false or one of the choices"});
    // reader_call and mod_call carry their action's own fields: guard::passthrough declares that (guard.rs).
    let dispatch = crate::guard::passthrough;
    vec![
        t("game_instances", "The games running from this checkout, in any mode: pid, game mode, map, ports (port_ui, port_street, port_studio, port_pair) and the card reader's mailbox. Every mode opens its channels by itself; started by hand, it is here too.", json!({}), &[]),
        t("game_select", "Which game the tools act on when several run: a pid from game_instances; 0 goes back to the newest.", json!({"pid": {"type": "integer"}}), &["pid"]),
        t("ui_state", "Any mode: pid, map, game mode, fps, viewport, camera, and what the mode adds (the crowd room: its girls).", json!({}), &[]),
        t("ui_widgets", "Any mode: everything operable on screen now: buttons (label, index) and controls (key, label, kind, value, min, max, choices).", json!({}), &[]),
        t("ui_press", "Any mode: press the on-screen button with this label.", which(), &["label"]),
        t("ui_set", "Any mode: set a control from ui_widgets, by key or by label, the way a person's change does.", set, &["value"]),
        t("ui_key", "Any mode: a key straight into the game's input (APlayerController::InputKey: W, E, Escape, ...), held for seconds. It goes PAST every UI -- Slate, UMG and DreamGUI never see it -- so it moves the player even with a text field focused. For game input; to test what the UI does with a key, use ui_type.", json!({"key": {"type": "string"}, "seconds": {"type": "number"}}), &["key"]),
        t("ui_type", "Any mode: the keyboard as a real one reaches the UI, through Slate (FSlateApplication key down / character / key up): input pre-processors such as DreamGUI's fields first, then the focused widget, then the game. text: characters typed (with their key down/up; keys=false sends the characters only). key: one named key (Enter, Tab, Escape, Left, BackSpace, A, F5, ...), action tap (default) / down / up, modifiers [shift, ctrl, alt, cmd]. enter=true presses Enter after the text. Replies whether the key was handled and where the focus is (as ui_focus).",
          json!({"text": {"type": "string"}, "keys": {"type": "boolean"}, "key": {"type": "string"}, "action": {"type": "string", "enum": ["tap", "down", "up"]}, "modifiers": {"type": "array", "items": {"type": "string"}}, "enter": {"type": "boolean"}}), &[]),
        t("ui_mouse", "Any mode: the mouse through Slate, as a real one (inside the game only: the OS cursor is never moved), at x, y in the window's pixels as ui_screenshot shows them: it reaches DreamGUI controls and the 3D view, not only UMG buttons (ui_press). action: click (default), double, down, up, move, drag (to_x, to_y), wheel (notches). button: left (default), right, middle. Click and drag play over the next frames.",
          json!({"x": {"type": "number"}, "y": {"type": "number"}, "action": {"type": "string", "enum": ["click", "double", "down", "up", "move", "drag", "wheel"]}, "button": {"type": "string", "enum": ["left", "right", "middle"]}, "to_x": {"type": "number"}, "to_y": {"type": "number"}, "notches": {"type": "number"}}), &["x", "y"]),
        t("ui_focus", "Any mode: where the keyboard goes now: Slate's focused widget, its path up to the window, whether the game viewport has it, mouse buttons held, and the DreamGUI text fields being edited (they take keys before Slate's focus does).", json!({}), &[]),
        t("ui_camera", "Any mode with a free camera (the crowd room): place it.", json!({"location": {"type": "array", "items": {"type": "number"}}, "rotation": {"type": "array", "items": {"type": "number"}}}), &["location", "rotation"]),
        t("ui_exec", "Any mode: run an engine console command and return what it printed.", json!({"command": {"type": "string"}}), &["command"]),
        t("ui_screenshot", "Any mode: a screenshot of the window (ui=false leaves the UI out).", json!({"ui": {"type": "boolean"}}), &[]),
        dispatch(t("reader_call", "The card reader through its mailbox. action: state, cards (the card wall: offset, limit, query), select (index: pick a card on the wall, without opening it), open (path | index | neither for the selected one: the way INTO character edit mode, what pressing 載入3D does -- every other action below needs to be there already), load (path), parameters (query; shape.*, bone.*, physics.*, pregnancy.*, style.* and properties), eye_page (page: eye_scale2 | eyes -- one eye detail page in one answer), appearance_page (page: eyebrow | hair | accessory -- one picker page's kinds, slots and counts), thumbnails (keys: 1-48 item keys from catalog -- each one's picture as a local PNG path), get (keys), set (edits [{key, value}]), reset (keys), apply, ops (the original editor's composite actions, each applied as one write -- Docs/READER_UI_APPEARANCE_API.md section 10), controls, control_set (key, value), action (command), camera, screenshot, views, measure, catalog, appearance, snapshot, restore, save, studio, video_import, partner. session and revision are filled in. Docs/CHARACTER_EDITOR_MCP_USAGE.md.",
          json!({"action": {"type": "string"}, "timeout_s": {"type": "number"}}), &["action"])),
        dispatch(t("mod_call", "Any mode: the OK mod host (Rust mods in Mods/, Docs/OK_MOD_FRAMEWORK_PLAN.md). op: list (every mod: version, state enabled/skipped/rejected/faulted/disabled, reason, commands), command (command \"mod.<id>.<name>\", args), config (mod: its settings), config_set (mod, key, value), event (event mode_enter|mode_exit, mode), disable (mod). Without op: list.",
          json!({"op": {"type": "string", "enum": ["list", "command", "config", "config_set", "event", "disable"]}, "command": {"type": "string"}, "args": {"type": "string"}, "mod": {"type": "string"}, "key": {"type": "string"}, "value": {}, "event": {"type": "string"}, "mode": {"type": "string"}}), &[])),
        t("pair_call", "The 1-on-1 interaction scene's channel: /stats, /reset, /exec?cmd=<url-encoded command>, /pose?filter=<text>. Returns its text.", json!({"path": {"type": "string"}}), &["path"]),
    ]
}

fn text(v: &Value) -> Value {
    json!({"content": [{"type": "text", "text": serde_json::to_string_pretty(v).unwrap_or_default()}], "isError": false})
}

pub fn run(root: &Path, name: &str, a: &Value) -> Result<Value> {
    Ok(match name {
        "game_instances" => text(&json!({"selected": SELECTED.load(Ordering::Relaxed), "instances": instances(root)})),
        "game_select" => {
            let pid = a["pid"].as_u64().context("pid is required")? as u32;
            if pid != 0 && !instances(root).iter().any(|v| v["pid"].as_u64() == Some(pid.into())) {
                bail!("no running game with pid {pid}");
            }
            SELECTED.store(pid, Ordering::Relaxed);
            text(&json!({"selected": pid}))
        }
        "ui_state" => text(&ui(root, "/state", None)?),
        "ui_widgets" => text(&ui(root, "/widgets", None)?),
        "ui_press" | "ui_set" => text(&ui(root, "/widget", Some(a))?),
        "ui_key" => text(&ui(root, "/key", Some(a))?),
        "ui_type" => text(&ui(root, "/type", Some(a))?),
        "ui_mouse" => text(&ui(root, "/mouse", Some(a))?),
        "ui_focus" => text(&ui(root, "/focus", None)?),
        "ui_camera" => text(&ui(root, "/camera", Some(a))?),
        "ui_exec" => text(&ui(root, "/exec", Some(a))?),
        "ui_screenshot" => {
            let r = ui(root, "/screenshot", Some(a))?;
            let file = r["path"].as_str().context("no screenshot path")?.to_string();
            json!({"content": [{"type": "text", "text": file}, crate::image_part(&file)?], "isError": false})
        }
        "reader_call" => text(&reader(root, a)?),
        "mod_call" => {
            let mut req = if a.is_object() { a.clone() } else { json!({}) };
            if req.get("op").is_none() {
                req["op"] = json!("list");
            }
            text(&ui(root, "/mod", Some(&req))?)
        }
        "pair_call" => {
            let port = port(root, "pair", base(root) + 11)?;
            let path = a["path"].as_str().context("path is required")?;
            let reply = http_text(port, path, None, Duration::from_secs(60), || format!("no 1-on-1 scene answers on 127.0.0.1:{port}"))?;
            json!({"content": [{"type": "text", "text": reply}], "isError": false})
        }
        other => bail!("unknown tool {other}"),
    })
}
