//! OK Studio (the scene editor, SceneEditor.cmd / Tools/run_scene_editor.lua): its control server is HTTP on 127.0.0.1,
//! open whenever a studio runs. Port: OK_STUDIO_PORT, else the running game's (Saved/OKControl), else port_base + 30.
//! Every op is POST /studio/<op> with a JSON body; the reply is {"ok": true, ...} or {"ok": false, "error": "..."}
//! (busy: {"busy": "<reason>"} while the user drags, a scene loads or the timeline plays/exports). Each studio_* tool
//! passes its arguments through as the body. Docs/OK_STUDIO_MCP.md.
use crate::game::http;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct Studio {
    pub root: PathBuf,
    pub port: u16,
}

impl Studio {
    /// The same checkout as the street game.
    pub fn locate(root: &Path) -> Result<Studio> {
        let default = std::fs::read_to_string(root.join("local-instance.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
            .and_then(|v| v["port_base"].as_u64())
            .unwrap_or(47860) as u16
            + 30;
        let port = match std::env::var("OK_STUDIO_PORT").ok().and_then(|p| p.parse().ok()) {
            Some(p) => p,
            None => crate::control::port(root, "studio", default)?,
        };
        Ok(Studio { root: root.to_path_buf(), port })
    }

    /// POST /studio/<op>; the reply as it came (ok true or false). Loading, saving and capturing can take a while.
    pub fn call(&self, op: &str, body: &Value) -> Result<Value> {
        // Loading, saving and capturing can take a while, but not for ever: a hung OK Studio (GPU device hang) never
        // replies. OK_MCP_TIMEOUT_STUDIO / OK_MCP_TIMEOUT override it; the process on the port is the one ended, and
        // only when it is this session's (watchdog.rs).
        let deadline = crate::watchdog::secs("studio", 180.);
        let began = Instant::now();
        match http(self.port, &format!("/studio/{op}"), Some(body), Duration::from_secs_f64(deadline.max(1.)), || {
            format!("OK Studio is not running on 127.0.0.1:{} (start it with studio_launch or SceneEditor.cmd)", self.port)
        }) {
            Ok(v) => Ok(v),
            Err(e) => {
                let waited = began.elapsed().as_secs_f64();
                if waited < deadline * 0.9 {
                    return Err(e);
                }
                let pid = self.owner().unwrap_or_else(crate::control::acting_pid);
                anyhow::bail!("{e}\n{}", crate::watchdog::timed_out(&self.root, pid, waited, &format!("OK Studio /studio/{op}")));
            }
        }
    }

    /// The process listening on this studio's port (Get-NetTCPConnection), or None.
    fn owner(&self) -> Option<u32> {
        let script = format!(
            "(Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort {} -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1).OwningProcess",
            self.port
        );
        let out = Command::new("powershell").args(["-NoProfile", "-Command", &script]).output().ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse().ok().filter(|p| *p != 0)
    }

    /// OK Studio's own process, not the launcher's: the one listening on the control port, else a game process the
    /// launcher started (`Tools/lua/lua.exe` spawns it, so it is a descendant). Without this the launch wait only knew
    /// the launcher's pid and a hung OK Studio had no deadline at all (2026-11-19).
    fn game_pid(&self, launcher: u32) -> Option<u32> {
        // (The port can be another checkout's studio's: a launch that ran out of time must not end that one.)
        if let Some(pid) = self.owner().filter(|pid| crate::tree::ours(&self.root, *pid)) {
            return Some(pid);
        }
        let script = format!(
            "$seen=@({launcher}); for($i=0;$i -lt 4;$i++){{ $seen += (Get-CimInstance Win32_Process | Where-Object {{ $seen -contains $_.ParentProcessId }} | ForEach-Object {{ $_.ProcessId }}) }} \
             Get-CimInstance Win32_Process | Where-Object {{ ($seen -contains $_.ProcessId) -and ($_.Name -like 'UnrealEditor*' -or $_.Name -like 'OpenKoikatsu*') }} | \
             Select-Object -First 1 -ExpandProperty ProcessId"
        );
        let out = Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).output().ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse().ok().filter(|p| *p != 0)
    }

    fn alive(pid: u32) -> bool {
        Command::new("powershell")
            .args(["-NoProfile", "-Command", &format!("[bool](Get-Process -Id {pid} -ErrorAction SilentlyContinue)")])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("true"))
    }

    fn wait_gone(pid: u32, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if !Self::alive(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        !Self::alive(pid)
    }

    /// studio_stop: asks the studio to quit (app.quit, or leave with discard: no unsaved-changes dialog), then waits for
    /// its process to end. A quit request that answered ok proves nothing: the dialog can hold the process (2026-11-18,
    /// an imported scene's editor stayed up after studio_stop and its slot was released). force ends that one process.
    pub fn stop(&self, a: &Value) -> Result<Value> {
        let discard = a["discard"].as_bool().unwrap_or(false);
        let force = a["force"].as_bool().unwrap_or(false);
        let pid = self.owner();
        // The port is machine-wide: with the same one in two checkouts the quit went to whoever listens.
        if let Some(pid) = pid.filter(|pid| !crate::tree::ours(&self.root, *pid)) {
            bail!("the OK Studio on port {} (pid {pid}) is not one of {}; not stopped", self.port, self.root.display());
        }
        let asked = if discard { self.call("leave", &json!({})) } else { self.call("cmd", &json!({"id": "app.quit"})) };
        let text = |v: Value, err: bool| json!({"content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}], "isError": err});
        // What the studio answered to the quit request: {"ok": true} when it took it, {"busy": ...} when it refused it.
        let request = match &asked {
            Ok(v) => v.clone(),
            Err(e) => json!(format!("{e:#}")),
        };
        let Some(pid) = pid else {
            // Nothing listened on the port: either not running, or it never opened its control server.
            return Ok(match asked {
                Ok(_) => text(json!({"stopped": true, "pid": null, "how": "no process listened on the port after the request"}), false),
                Err(e) => text(json!({"stopped": true, "pid": null, "how": format!("not running on port {} ({e:#})", self.port)}), false),
            });
        };
        if Self::wait_gone(pid, Duration::from_secs(20)) {
            return Ok(text(json!({"stopped": true, "pid": pid, "how": if discard { "leave (unsaved changes discarded)" } else { "app.quit" }}), false));
        }
        if force {
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-Command", &format!("Get-CimInstance Win32_Process -Filter \"ProcessId={pid}\" | Invoke-CimMethod -MethodName Terminate | Out-Null")])
                .output();
            let gone = Self::wait_gone(pid, Duration::from_secs(10));
            return Ok(text(json!({"stopped": gone, "pid": pid, "how": "terminated (CIM) after the quit request did not end it", "request": request}), !gone));
        }
        Ok(text(
            json!({"stopped": false, "pid": pid, "request": request,
                   "how": "still running 20 s after the quit request. request ok: the unsaved-changes dialog holds it (studio_stop discard=true quits without it); request busy: the studio refused it; force=true ends the process either way."}),
            true,
        ))
    }

    pub fn up(&self) -> bool {
        self.call("state", &json!({})).is_ok_and(|r| r["ok"] == true)
    }

    fn log_file(&self) -> PathBuf {
        self.root.join("Saved/Studio/ok-game-mcp-studio-launch.log")
    }

    fn log_tail(&self) -> String {
        let text = std::fs::read_to_string(self.log_file()).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(20)..].join("\n")
    }

    /// Tools/lua/lua.exe Tools/run_scene_editor.lua [scene] [-WindowWidth N -WindowHeight N] [-NoBuild] -- -Control
    /// -StudioControlPort=<port> [unreal args], detached, from the checkout; waits until state answers.
    pub fn launch(&self, a: &Value) -> Result<Value> {
        if self.up() {
            bail!("OK Studio already answers on port {}; quit it first (studio_stop)", self.port);
        }
        let logs = self.root.join("Saved/Studio");
        std::fs::create_dir_all(&logs)?;
        let log = std::fs::File::create(self.log_file())?;
        let mut cmd = Command::new(self.root.join("Tools/lua/lua.exe"));
        cmd.env("OK_NO_ACTIVATE", "1"); // opens behind the operator's windows and leaves them the keyboard
        cmd.arg("Tools/run_scene_editor.lua");
        if let Some(scene) = a["scene"].as_str().filter(|s| !s.is_empty()) {
            cmd.arg(scene);
        }
        if let Some(w) = a["width"].as_u64() {
            cmd.args(["-WindowWidth", &w.to_string()]);
        }
        if let Some(h) = a["height"].as_u64() {
            cmd.args(["-WindowHeight", &h.to_string()]);
        }
        if a["no_build"] == true {
            cmd.arg("-NoBuild");
        }
        cmd.args(["--", "-Control", &format!("-StudioControlPort={}", self.port)]);
        cmd.args(a["options"].as_array().into_iter().flatten().filter_map(|x| x.as_str()));
        cmd.env("OK_STUDIO_PORT", self.port.to_string()).current_dir(&self.root);
        cmd.stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log)).stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        }
        let mut child = cmd.spawn().context("could not start Tools/run_scene_editor.lua")?;
        let pid = child.id();
        // OK_MCP_TIMEOUT_LAUNCH / OK_MCP_TIMEOUT override it. On a timeout the OK Studio process itself is ended --
        // `game_pid` resolves it from the control port or from the launcher's descendants, never by name alone; when it
        // cannot be found the reply says so instead of silently leaving it without a deadline (watchdog.rs).
        let timeout = Duration::from_secs_f64(a["timeout_s"].as_f64().unwrap_or_else(|| crate::watchdog::secs("launch", 120.0)));
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Some(status) = child.try_wait()? {
                if !status.success() && !self.up() {
                    bail!("the launcher stopped ({status}); see {}:\n{}", self.log_file().display(), self.log_tail());
                }
            }
            if self.up() {
                // `pid` is OK Studio's own process (the port's owner); the launcher leaves once it has started it.
                let studio = self.game_pid(pid).unwrap_or(pid);
                return Ok(json!({"ok": true, "pid": studio, "launcher_pid": pid, "port": self.port, "seconds": start.elapsed().as_secs()}));
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        let waited = timeout.as_secs_f64();
        let note = match self.game_pid(pid) {
            Some(studio) => crate::watchdog::launch_timed_out(&self.root, studio, waited, "OK Studio"),
            None => format!(
                "OK Studio has no timeout protection this time: its process could not be found (nothing listens on port {} \
                 and the launcher pid {pid} has no game process under it), so nothing was ended. Check it by hand.",
                self.port
            ),
        };
        bail!(
            "OK Studio did not answer on port {} in {}s (launcher pid {pid}; studio_state later, or see {}):\n{}\n{note}",
            self.port,
            timeout.as_secs(),
            self.log_file().display(),
            self.log_tail()
        )
    }
}

fn vec3(description: &str) -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": description})
}

fn id(description: &str) -> Value {
    json!({"type": ["integer", "string"], "description": description})
}

fn ids(description: &str) -> Value {
    json!({"type": "array", "items": {"type": ["integer", "string"]}, "description": description})
}

/// The studio tools: name, description, properties, required.
pub fn tools() -> Vec<Value> {
    let t = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({"name": name, "description": description, "inputSchema": {"type": "object", "properties": properties, "required": required}})
    };
    let loc = || vec3("[x, y, z] cm");
    let rot = || vec3("[pitch, yaw, roll] degrees");
    let scl = || vec3("[x, y, z]");
    vec![
        t("studio_launch", "Start OK Studio (Tools/run_scene_editor.lua, the SceneEditor.cmd launcher) with its control server on OK_STUDIO_PORT (default 47890), detached, and wait until studio_state answers (default 120 s; the launcher rebuilds the editor first when the engine changed). Returns the launcher pid.",
          json!({"scene": {"type": "string", "description": "an .okscene, OK scene card PNG or KStudio scene PNG to open (path relative to the checkout or absolute); none: a new scene"},
                 "width": {"type": "integer"}, "height": {"type": "integer"},
                 "no_build": {"type": "boolean", "description": "skip the editor rebuild check (-NoBuild)"},
                 "options": {"type": "array", "items": {"type": "string"}, "description": "more Unreal arguments after --"},
                 "timeout_s": {"type": "number"}}), &[]),
        t("studio_stop", "Quit OK Studio and wait until its process has really ended (up to 20 s). Returns {stopped, pid, how}. By default it quits like the menu (app.quit), which waits on the unsaved-changes dialog when the scene has unsaved edits (an imported scene always has): then the reply is an error saying the process still runs. discard=true quits without that dialog (unsaved edits are lost); force=true also ends the process if it is still there after the wait (CIM Terminate of the process listening on this studio's port only, never another one). A studio of another checkout on that port is refused.",
          json!({"discard": {"type": "boolean", "description": "quit without asking about unsaved changes (they are lost)"},
                 "force": {"type": "boolean", "description": "end the process if it is still running after the wait"}}), &[]),
        t("studio_state", "The scene: scene_file, dirty, selection ids, primary, objects [{id, parent, name, kind, visible, attach_bone, location, rotation, scale, error?}], ui (ui.commands: the command ids for studio_cmd), busy, timeline {time, duration, playing}, loading {shown, scene, step, text, done, total} (the loading box: step is a text id such as load.stage_cards, or build while objects build). studio_state needs the game thread: it answers while objects build (step build), not while a scene file is read or imported (that blocks the game thread, so the call waits until it ends); the steps of that part are seen only in the window or as pictures with OK_STUDIO_STAGE_SHOT=<dir>.",
          json!({}), &[]),
        t("studio_inspect", "Everything about one object.", json!({"id": id("object id from studio_state")}), &["id"]),
        t("studio_catalog_search", "Search what can be added or applied: items, effects, maps, animations, poses, cards. query: space-separated terms that must all match; -word excludes. Returns [{kind, key, name, path?}]; key is what studio_spawn item/effect and studio_pose anim take, path what card / pose_file take.",
          json!({"query": {"type": "string"}, "kinds": {"type": "array", "items": {"type": "string", "enum": ["item", "effect", "map", "anim", "pose", "card"]}}, "limit": {"type": "integer"}}), &["query"]),
        t("studio_spawn", "Add an object. character: card (path); item: item \"group/category/no\"; effect: effect key; light: light_type; camera, folder: nothing else. parent: object id to attach to (bone: a bone of a character parent). Returns {id}.",
          json!({"kind": {"type": "string", "enum": ["character", "item", "light", "camera", "effect", "folder"]},
                 "card": {"type": "string"}, "item": {"type": "string", "description": "group/category/no"}, "effect": {"type": "string"},
                 "light_type": {"type": "string", "enum": ["directional", "point", "spot"]},
                 "parent": id("parent object id"), "bone": {"type": "string"}, "name": {"type": "string"},
                 "location": loc(), "rotation": rot(), "scale": scl()}), &["kind"]),
        t("studio_transform", "Move, turn or scale an object (relative=true: add to the current values).",
          json!({"id": id("object id"), "location": loc(), "rotation": rot(), "scale": scl(), "relative": {"type": "boolean"}}), &["id"]),
        t("studio_reparent", "Attach an object to another (parent -1: the scene root); bone: a bone of a character parent.",
          json!({"id": id("object id"), "parent": id("new parent id, -1 for the root"), "bone": {"type": "string"}}), &["id", "parent"]),
        t("studio_delete", "Delete objects (undoable).", json!({"ids": ids("object ids")}), &["ids"]),
        t("studio_select", "Select objects (the first is primary; [] clears).", json!({"ids": ids("object ids")}), &["ids"]),
        t("studio_pose", "Pose a character: FK bone rotations, IK effector positions, a pose file, an animation, expression, hands, look direction, mirror.",
          json!({"id": id("character id"),
                 "fk": {"type": "array", "items": {"type": "object", "properties": {"bone": {"type": "string"}, "euler": vec3("[x, y, z] degrees")}, "required": ["bone", "euler"]}},
                 "ik": {"type": "array", "items": {"type": "object", "properties": {"effector": {"type": "string"}, "position": vec3("[x, y, z] cm")}, "required": ["effector", "position"]}},
                 "clear_fk": {"type": "boolean"}, "clear_ik": {"type": "boolean"},
                 "pose_file": {"type": "string"}, "anim": {"type": "string", "description": "kind/group/category/no (studio_catalog_search kinds [\"anim\"])"},
                 "expression": {"type": "object", "properties": {"eyebrow": {"type": "integer"}, "eyes": {"type": "integer"}, "mouth": {"type": "integer"}, "mouth_open": {"type": "number"}}},
                 "hands": {"type": "object", "properties": {"left": {"type": "integer"}, "right": {"type": "integer"}}},
                 "look": {"type": "object", "properties": {"eyes": {"type": ["integer", "string"]}, "neck": {"type": ["integer", "string"]}}},
                 "mirror": {"type": "string", "enum": ["all", "left_to_right", "right_to_left"]},
                "anim_file": {"type": "string", "description": "An .okanim file to play (studio_catalog kind video lists them; Saved/VideoMotions holds video motions)"},
                "video_pair": {"type": "string", "description": "A video motion pair by name: the woman's motion on this character, the man's on the other selected (or the next) character"}}), &["id"]),
        t("studio_camera", "The view camera: orbit focus/yaw/pitch/distance, a preset, frame the selection, look through a camera object, save/load bookmarks 0..9. Returns {focus, yaw, pitch, distance}.",
          json!({"focus": vec3("[x, y, z] cm"), "yaw": {"type": "number"}, "pitch": {"type": "number"}, "distance": {"type": "number"},
                 "preset": {"type": "string", "enum": ["front", "side", "top", "reset"]}, "focus_selection": {"type": "boolean"},
                 "use_camera": id("camera object id"), "bookmark_save": {"type": "integer", "minimum": 0, "maximum": 9}, "bookmark_load": {"type": "integer", "minimum": 0, "maximum": 9}}), &[]),
        t("studio_capture", "Render the view to an image file (never overwrites; path optional) and show it. transparent: PNG with alpha.",
          json!({"width": {"type": "integer"}, "height": {"type": "integer"}, "transparent": {"type": "boolean"}, "path": {"type": "string"}}), &[]),
        t("studio_save", "Save the scene under a new name (never overwrites). Returns {file}.", json!({"name": {"type": "string"}}), &["name"]),
        t("studio_load", "Open a scene (.okscene, OK scene card or KStudio scene PNG); merge=true adds it to the current one. Returns {report}.",
          json!({"path": {"type": "string"}, "merge": {"type": "boolean"}}), &["path"]),
        t("studio_undo", "Undo the last edit.", json!({}), &[]),
        t("studio_redo", "Redo.", json!({}), &[]),
        t("studio_cmd", "Run a command of the studio's command table (ids in studio_state ui.commands), with an optional argument.",
          json!({"id": {"type": "string"}, "arg": {"description": "the command's argument, any JSON"}}), &["id"]),
        t("studio_timeline", "The timeline: seek (time s), play/stop, add keys for objects. Returns {time, duration, playing}.",
          json!({"time": {"type": "number"}, "play": {"type": "boolean"}, "loop": {"type": "boolean"}, "speed": {"type": "number"}, "divisions": {"type": "integer"}, "key": {"type": "object", "properties": {"ids": ids("object ids")}, "required": ["ids"]}}), &[]),
        t("studio_patch", "Change any setting of one object by deep-merging `fields` into its JSON (the same JSON studio_inspect returns under `object`: objects merge key by key, arrays and plain values replace). For everything studio_transform / studio_pose do not cover (colours, light intensity, item patterns, character clothes state, visibility...); studio_inspect first to see the keys. id, kind and parent cannot change (use studio_reparent). Undoable, in the same undo history as the person's edits in the SceneEditor. Returns {object} after the change.",
          json!({"id": id("object id"), "fields": {"type": "object", "additionalProperties": true, "description": "partial object JSON to merge, e.g. {\"visible\": false}"}}), &["id", "fields"]),
        t("studio_style_tuning", "The numbers of the character style slider's realistic end, live: shown characters take them at once, no rebuild. Widths are against the card's (1 = the card's): hips, shoulders, upper, waist, upper_arm, forearm, thigh, calf, bust, hem; head_size likewise; leg_length = the legs against what the growth gives them; heads = how many heads tall; breast = the breast size slider it pulls to; arm_growth = how much of the character's growth the arms keep; real_jaw = how far the jaw sliders go towards the realistic end, on a middling jaw; real_face = how far the eye shape, nose and mouth go towards it; real_eye = how far the eyes go up; real_chin, chibi_chin = how far each end rounds the tip of the chin; chibi_head = the chibi end's head against what its head slider gives; chibi_jaw = the most the chibi end widens the jaw sliders. Only what is passed changes; returns them all. Kept until the studio closes.",
          json!({"heads": {"type": "number"}, "head_size": {"type": "number"}, "hips": {"type": "number"}, "shoulders": {"type": "number"}, "upper": {"type": "number"}, "waist": {"type": "number"}, "leg_length": {"type": "number"}, "upper_arm": {"type": "number"}, "forearm": {"type": "number"}, "thigh": {"type": "number"}, "calf": {"type": "number"}, "bust": {"type": "number"}, "hem": {"type": "number"}, "breast_scale": {"type": "number"}, "bust_height": {"type": "number"}, "arm_growth": {"type": "number"}, "real_jaw": {"type": "number"}, "real_face": {"type": "number"}, "real_eye": {"type": "number"}, "real_chin": {"type": "number"}, "chibi_chin": {"type": "number"}, "chibi_head": {"type": "number"}, "chibi_jaw": {"type": "number"}}), &[]),
        t("studio_scene", "The scene's look and global settings, for the first version's mood: post (bloom, depth of field, fog, sky, filter, background..., deep-merged like studio_patch; the keys are what this tool returns under post), the map (-1 none) and its transform, the timeline duration and the active camera (-1 free view). With no arguments it only reads. Returns {post, map, map_transform, duration, active_camera, bookmarks}.",
          json!({"post": {"type": "object", "additionalProperties": true, "description": "partial post settings to merge (keys as returned under post)"},
                 "map": {"type": "integer", "description": "map number (studio_catalog kind map), -1 none"},
                 "map_transform": {"type": "object", "properties": {"location": loc(), "rotation": rot(), "scale": scl()}},
                 "duration": {"type": "number", "description": "timeline length in seconds"},
                 "active_camera": id("camera object id to render through, -1 the free view")}), &[]),
        t("studio_bones", "A character's posing handles, read before studio_pose: FK bones [{bone, name, part, euler, set, world}] (euler: current rotation in degrees, set: holds an FK value, world: position cm), IK effectors [{effector, name, enabled, position, world}], look_point, and accessory_points [{key, name, group, world}] (bones to attach items to with studio_spawn / studio_reparent bone).",
          json!({"id": id("character id")}), &["id"]),
        t("studio_bounds", "World-space bounding boxes in cm, to place objects on the floor, on top of or next to each other (e.g. move an item so its min z meets a table's max z). No ids: every object. Returns {objects [{id, min, max, center, size}]}; with map, also {map [{min, max}]}, the boxes of the map's parts.",
          json!({"ids": ids("object ids (default: all)"), "map": {"type": "boolean", "description": "also list the map's parts"}}), &[]),
        t("studio_catalog", "Browse a catalogue by group and category (studio_catalog_search stays the text search). kind alone lists its groups; with group, its categories; with group + category, the entries (keys for studio_spawn item/effect, studio_scene map, post filter / sky, studio_pose anim, accessory point bones). anim_kind: which animation table for kind anim. Returns {groups?, categories?, entries [...]}.",
          json!({"kind": {"type": "string", "enum": ["item", "map", "effect", "anim", "video", "filter", "sky", "accessory_point"]},
                 "group": {"type": "integer"}, "category": {"type": "integer"}, "anim_kind": {"type": "integer", "description": "kind anim: the animation table"}}), &["kind"]),
        t("studio_keys", "The timeline keys of one object (id -2: the scene's own track): list, set a key at time (the object's current state), remove the key at time, move it to `to`, set its ease, clear all, or smooth (smooth=true: curves through the keys). Scene-track keys also cut the view: camera (-1 free view, a camera id, -2 none; default the current view). Returns {keys [{time, ease, ...}], duration}.",
          json!({"id": id("object id, -2 for the scene track"),
                 "action": {"type": "string", "enum": ["list", "set", "remove", "move", "ease", "clear", "smooth"]},
                 "time": {"type": "number", "description": "seconds: the key to set / remove / move / ease"},
                 "to": {"type": "number", "description": "move: the new time in seconds"},
                 "ease": {"type": "string", "enum": ["linear", "ease_in_out", "ease_in", "ease_out", "step"]},
                 "smooth": {"type": "boolean"},
                 "orbit": {"type": "boolean", "description": "smooth on a camera: go round the point the keys look at"},
                 "camera": {"type": "integer", "description": "set on the scene track: the view from this key on (-1 free view, a camera id, -2 none)"}}), &["id", "action"]),
        t("studio_duplicate", "Copy objects (undoable), e.g. a row of chairs or a second character with the same card. Returns {ids} of the new copies.",
          json!({"ids": ids("object ids")}), &["ids"]),
        t("studio_export", "Export the timeline: png (an image sequence into a folder), mp4 (a movie), okanim (one character's animation; id). Runs in the background: progress in studio_state `export` {running, frame, frames, last_movie, error}; edits answer busy meanwhile. Returns {folder} or {file}.",
          json!({"kind": {"type": "string", "enum": ["png", "mp4", "okanim"]},
                 "fps": {"type": "number"}, "width": {"type": "integer"}, "height": {"type": "integer"},
                 "from": {"type": "number", "description": "start time s"}, "to": {"type": "number", "description": "end time s"},
                 "folder": {"type": "string", "description": "output folder"},
                 "transparent": {"type": "boolean", "description": "png: only the characters and items, the rest transparent"},
                 "id": id("okanim: the character")}), &["kind"]),
        t("studio_scenes", "List scene files to open with studio_load (default: the studio's scene folder). Returns {folder, files [{path, name, kind, modified}]}.",
          json!({"folder": {"type": "string"}}), &[]),
        t("studio_report", "What the last open could not show and which resources the scene lacks (cards, mods, items). Returns {load [lines], missing [lines]}.",
          json!({}), &[]),
        t("studio_ui_shot", "Screenshot the whole studio window WITH its UI panels (studio_capture renders only the view), to see what the person sees in the SceneEditor. Written a frame or two later; waits up to 15 s for the file and shows it. Returns {file, width, height, dpi_scale}: the window's actual pixels, which studio_mouse uses too.",
          json!({"name": {"type": "string", "description": "file name (never overwrites)"}}), &[]),
        t("studio_mouse", "A mouse click at a point of the studio window (pixels from its top-left, as in studio_ui_shot), sent through the UI inside the process (the real cursor does not move): right opens context menus such as a timeline key's; wheel turns the mouse wheel there instead (scrolls a panel or list). Returns {screen, under, handled, captor, path}.",
          json!({"x": {"type": "number"}, "y": {"type": "number"}, "button": {"type": "string", "enum": ["left", "right", "middle"]},
                 "to": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "drag to [x, y] with the button held"},
                 "steps": {"type": "integer", "description": "moves along a drag (default 10)"},
                 "wheel": {"type": "number", "description": "wheel notches instead of a click (positive scrolls up)"},
                 "press": {"type": "boolean", "description": "false: only move the mouse (to x, y, then along to with no button held: the hover, Blender's G / R / S which follows the mouse)"}}), &["x", "y"]),
        t("studio_key", "A key press in the studio as the keyboard sends it (inside the process): its shortcuts run as for a person, e.g. Delete, Z with ctrl (undo), F (focus), K (key). key is an Unreal key name (Delete, Z, F, SpaceBar, F2, Escape...). Returns {handled}.",
          json!({"key": {"type": "string"}, "ctrl": {"type": "boolean"}, "shift": {"type": "boolean"}, "alt": {"type": "boolean"}}), &["key"]),
        t("studio_combo", "The drop-downs shown in the studio UI, in window order. Without pick: {combos [{index, current, options [text]}]}. With index and pick (an option's number or its exact text): chooses it as a click in the open list would. Returns {picked}.",
          json!({"index": {"type": "integer"}, "pick": {"type": ["integer", "string"]}}), &[]),
        t("studio_timeline_interp", "KK Timeline continuous interpolable tracks and XML single/full files: list, add, key (sample current value), enable, curve_preset, remove, import_xml, export_xml.",
          json!({"action": {"type": "string", "enum": ["list", "add", "key", "enable", "curve_preset", "remove", "import_xml", "export_xml"]},
                 "owner": {"type": "string"}, "interpolable_id": {"type": "string"}, "id": id("target object id (-1 global)"),
                 "track": {"type": "integer"}, "time": {"type": "number"}, "enabled": {"type": "boolean"},
                 "preset": {"type": ["integer", "string"], "description": "0..5 or linear/ease_in_out/ease_in/ease_out/step/overshoot"},
                 "all_keys": {"type": "boolean"}, "path": {"type": "string"}, "single_file": {"type": "boolean"},
                 "target_path": {"type": "string"}, "target_bone": {"type": "string"}, "ik_effector": {"type": "integer"},
                 "param_int": {"type": "integer"}, "param_str": {"type": "string"}, "alias": {"type": "string"}, "group_path": {"type": "string"}}), &[]),
        crate::guard::passthrough(t("studio_vnge", "VNGE Studio panels and runtime: state, poselib_list/apply/save, apply_state/capture_state, apply_camera/capture_camera, clip_play/pause/stop/bake, text_add, sound_play/stop, physics_trigger, status_copy/paste, script_step/jump/reset.",
          json!({"action": {"type": "string"},
                 "index": {"type": "integer"}, "id": id("object id"), "ids": ids("object ids"),
                 "category": {"type": "string"}, "search": {"type": "string"}, "path": {"type": "string"},
                 "name": {"type": "string"}, "png": {"type": "boolean"}, "smooth": {"type": "boolean"},
                 "state_id": {"type": "string"}, "who_say": {"type": "string"}, "what_say": {"type": "string"},
                 "duration": {"type": "number"}, "reset": {"type": "boolean"}, "replace": {"type": "boolean"},
                 "text": {"type": "string"}, "is_3d": {"type": "boolean"}, "block": {"type": "string"},
                 "face": {"type": "boolean"}, "pose": {"type": "boolean"}, "hands": {"type": "boolean"},
                 "look": {"type": "boolean"}, "clothes": {"type": "boolean"}, "state": {"type": ["boolean", "object"]}}), &[])),
    ]
}

/// Loose check of the arguments against the tool's schema: required ones present, the given ones of the right JSON
/// type (top level only; the studio checks the rest).
fn check(name: &str, a: &Value) -> Result<()> {
    let Some(tool) = tools().into_iter().find(|t| t["name"] == name) else { bail!("unknown tool {name}") };
    let schema = &tool["inputSchema"];
    for r in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if a[r].is_null() {
            bail!("{name}: {r} is required");
        }
    }
    let fits = |ty: &str, v: &Value| match ty {
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64() || v.as_f64().is_some_and(|f| f.fract() == 0.0),
        "array" => v.is_array(),
        "object" => v.is_object(),
        _ => true,
    };
    for (key, v) in a.as_object().into_iter().flatten() {
        let types: Vec<&str> = match &schema["properties"][key]["type"] {
            Value::String(t) => vec![t.as_str()],
            Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
            _ => continue,
        };
        if !v.is_null() && !types.iter().any(|t| fits(t, v)) {
            bail!("{name}: {key} must be {}", types.join(" or "));
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn reply_for_test(op: &str, r: Value) -> Value {
    reply(op, r)
}

fn reply(op: &str, r: Value) -> Value {
    let text = serde_json::to_string_pretty(&r).unwrap_or_default();
    if r["ok"] == true {
        return json!({"content": [{"type": "text", "text": text}], "isError": false});
    }
    let head = match r["busy"].as_str() {
        Some(why) => format!("studio {op}: busy ({why}); try again when the user has finished / the load or playback is over"),
        None => format!("studio {op}: {}", r["error"].as_str().unwrap_or("refused")),
    };
    json!({"content": [{"type": "text", "text": format!("{head}\n{text}")}], "isError": true})
}

pub fn run(studio: &Studio, name: &str, a: &Value) -> Result<Value> {
    check(name, a)?;
    let body = if a.is_object() { a.clone() } else { json!({}) };
    Ok(match name {
        "studio_launch" => {
            let r = studio.launch(a)?;
            json!({"content": [{"type": "text", "text": serde_json::to_string_pretty(&r).unwrap_or_default()}], "isError": false})
        }
        "studio_stop" => studio.stop(a)?,
        // Both answer {file}; ui_shot writes it a frame or two later, image_part waits up to 15 s for it.
        "studio_capture" | "studio_ui_shot" => {
            let op = &name["studio_".len()..];
            let r = studio.call(op, &body)?;
            let mut out = reply(op, r.clone());
            if r["ok"] == true {
                if let Some(file) = r["file"].as_str() {
                    match crate::image_part(file) {
                        Ok(img) => out["content"].as_array_mut().expect("content").push(img),
                        Err(e) => out["content"].as_array_mut().expect("content").push(json!({"type": "text", "text": format!("(no preview: {e:#})")})),
                    }
                }
            }
            out
        }
        other => {
            let op = other.strip_prefix("studio_").unwrap_or(other);
            reply(op, studio.call(op, &body)?)
        }
    })
}
