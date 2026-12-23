use crate::gamefs::GamePath;
use serde_json::{json, Value};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}};

fn sunshine_bundles(dir: &Path, bundles: &mut Vec<PathBuf>) {
    let Ok(entries) = crate::gamefs::read_dir(dir) else { return; };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.ok_is_dir() {
            sunshine_bundles(&path, bundles);
        } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("unity3d")) {
            bundles.push(path);
        }
    }
}

pub(super) fn accessory_additions_installed(root: &Path) -> bool {
    let mut dirs = vec![root.join("BepInEx/plugins")];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else { continue; };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue; };
            if kind.is_dir() {
                dirs.push(entry.path());
            } else if entry.file_name().eq_ignore_ascii_case("KKS_MakerAdditions.dll")
                && entry.path().is_file() {
                return true;
            }
        }
    }
    false
}

#[cfg(feature = "studio-sounds")]
pub(super) fn voice_sample(root: &Path, _: &Path, request: &Value) -> Result<Value, String> {
    let personality = request["personality"].as_i64()
        .and_then(|id| i32::try_from(id).ok()).ok_or("Missing personality")?;
    let variant = request["sample"].as_u64().filter(|sample| *sample < 3)
        .ok_or("Invalid Maker voice sample")? + 1;
    let output = request["audio_output"].as_str().filter(|path| !path.is_empty())
        .ok_or("Missing audio output")?;
    let catalog = crate::list::load_characustom_dir_shared(&root.join("abdata/list/characustom"));
    let row = catalog.get(6, personality).ok_or("No Maker voice sample for this personality")?;
    let clip = row.info(&format!("Data{variant:02}"));
    let bundle = row.info("MainAB");
    if clip.is_empty() || bundle.is_empty() {
        return Err("Maker voice sample has no source asset".into());
    }
    let bundle = format!("abdata/{bundle}");
    let (_, bank) = crate::studio_sounds::clip_banks(root, &bundle, &BTreeSet::from([clip.as_str()]))?
        .into_iter().next().ok_or("Maker voice clip is missing from its bundle")?;
    let (bytes, kind) = crate::studio_sounds::bank_to_audio(&bank)?;
    if kind != "ogg" {
        return Err("Maker sample isn't encoded as Vorbis".into());
    }
    std::fs::write(output, bytes).map_err(|error| error.to_string())?;
    let value = |key: &str| row.info(&format!("{key}{variant:02}")).parse::<i32>().unwrap_or(0);
    Ok(json!({
        "valid": true, "eyebrow": value("Eyebrow"), "eye": value("Eye"),
        "mouth": value("Mouth"), "hide_highlight": value("EyeHiLight") == 0,
    }))
}

#[cfg(not(feature = "studio-sounds"))]
pub(super) fn voice_sample(root: &Path, request: &Path, data: &Value) -> Result<Value, String> {
    // Unreal already supplies libvorbis. Use the same local tool discovery as card sealing
    // to decode FSB in the command-line build, where fsbex does not conflict at link time.
    let search_root = data["project_root"].as_str().filter(|path| !path.is_empty())
        .map(Path::new).unwrap_or(request);
    let exe = crate::oklib::ok_extract_exe(search_root)?;
    let current = std::env::current_exe().map_err(|error| error.to_string())?;
    if exe == current {
        return Err("Maker voice samples require an ok-extract executable with Studio sound support".into());
    }
    let report = request.with_extension("voice-result.json");
    let mut command = std::process::Command::new(exe);
    command.args([root.as_os_str(), std::ffi::OsStr::new("--appearance"), request.as_os_str(), report.as_os_str()])
        .env("RAYON_NUM_THREADS", "8");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let result = command.output().map_err(|error| error.to_string())?;
    let json = std::fs::read(&report);
    let _ = std::fs::remove_file(report);
    if !result.status.success() {
        let error = String::from_utf8_lossy(&result.stderr);
        return Err(format!("Maker voice sample conversion failed: {}", error.trim()));
    }
    serde_json::from_slice(&json.map_err(|error| error.to_string())?).map_err(|error| error.to_string())
}

fn parameter_choices(
    root: &Path,
    folder: &str,
    id_key: &str,
    label_key: &str,
    sorted: bool,
) -> Vec<Value> {
    let mut files = Vec::new();
    sunshine_bundles(&root.join(folder), &mut files);
    files.sort();
    let mut results: Vec<(i32, String, i64)> = Vec::new();
    for file in files {
        let Ok(bytes) = crate::gamefs::read(file) else {
            continue;
        };
        crate::unity::parse_bundle_cached(bytes).with_serialized(|files| {
            for file in files {
                for bundle in file.objects_of_type(142) {
                    let Ok(bundle) = file.scene_object(&bundle) else {
                        continue;
                    };
                    let Some(container) = bundle
                        .class
                        .properties()
                        .get("m_Container")
                        .and_then(|v| v.as_array())
                    else {
                        continue;
                    };
                    let mut seen = BTreeSet::new();
                    for pair in container {
                        let asset = match pair {
                            unity_asset_core::UnityValue::Array(pair) => pair.get(1),
                            unity_asset_core::UnityValue::Object(pair) => pair.get("second"),
                            _ => None,
                        };
                        let Some(asset) = asset
                            .and_then(|v| v.as_object())
                            .and_then(|v| v.get("asset"))
                            .and_then(|v| v.as_object())
                        else {
                            continue;
                        };
                        if asset.get("m_FileID").and_then(|v| v.as_i64()) != Some(0) {
                            continue;
                        }
                        let Some(id) = asset.get("m_PathID").and_then(|v| v.as_i64()) else {
                            continue;
                        };
                        if !seen.insert(id) {
                            continue;
                        }
                        let Some(info) = file
                            .objects_of_type(114)
                            .into_iter()
                            .find(|info| info.path_id == id)
                        else {
                            continue;
                        };
                        let Ok(object) = file.scene_object(&info) else {
                            continue;
                        };
                        let Some(rows) = object
                            .class
                            .properties()
                            .get("param")
                            .and_then(|v| v.as_array())
                        else {
                            continue;
                        };
                        for row in rows {
                            let Some(row) = row.as_object() else {
                                continue;
                            };
                            let Some(id) = row
                                .get(id_key)
                                .and_then(|value| value.as_i64())
                                .filter(|n| (0..=255).contains(n))
                            else {
                                continue;
                            };
                            let Some(label) = row
                                .get(label_key)
                                .and_then(|value| value.as_str())
                                .filter(|s| !s.is_empty())
                            else {
                                continue;
                            };
                            let sort = row
                                .get("Sort")
                                .and_then(|value| value.as_i64())
                                .unwrap_or(id);
                            let entry = (id as i32, label.to_owned(), sort);
                            if let Some(current) = results.iter_mut().find(|row| row.0 == entry.0) {
                                *current = entry;
                            } else {
                                results.push(entry);
                            }
                        }
                    }
                }
            }
        });
    }
    if sorted {
        results.sort_by_key(|row| row.2);
    }
    results
        .into_iter()
        .map(|(id, label, _)| json!({"id":id,"label":label}))
        .collect()
}

/// The files the lists are read from, as they lie in the game folder: (path, size and write time; none: served by the library).
fn stamp(path: &Path) -> Value {
    let time = |m: &std::fs::Metadata| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|t| t.as_nanos().to_string());
    json!([path, std::fs::metadata(path).ok().map(|m| json!([m.len(), time(&m)]))])
}
fn sources(root: &Path, variant: &Value, sex: &Value) -> Value {
    let mut files = Vec::new();
    for folder in ["abdata/custom/customscenelist", "abdata/action/list/clubinfo", "abdata/etcetra/list/config"] { sunshine_bundles(&root.join(folder), &mut files); }
    let custom = root.join("abdata/custom");
    files.push(custom.join("customscenelist.unity3d"));
    files.extend((14..99).map(|index| custom.join(format!("customscenelist_{index:02}.unity3d"))).filter(|f| f.is_file()));
    if let Some(library) = crate::oklib::active_dir() { files.push(library.join("oklib.json")); files.push(library.join("sources.okidx")); }
    files.sort();
    json!({"version": 1, "variant": variant, "sex": sex, "files": files.iter().map(|f| stamp(f)).collect::<Vec<_>>()})
}
/// `catalog`, kept in `cache` for the next start: it opens every bundle of poses to name their clips, 7-25 s, and gives the
/// same for every card of a game folder. Read again once a file it was read from is another.
pub(super) fn kept_catalog(root: &Path, request: &Value) -> Result<Value, String> {
    let Some(cache) = request["cache"].as_str().filter(|_| request["probe_pose"].is_null()) else { return catalog(root, request) };
    let sources = sources(root, &request["variant"], &request["sex"]);
    let name = format!("{}|{}|{}", root.display(), request["variant"], request["sex"]).to_lowercase();
    let store = Path::new(cache).join(format!("maker-preview-{:08x}.json", crc32fast::hash(name.as_bytes())));
    let poses = |result: &Value| result["pose"].as_array().into_iter().flatten().filter_map(|p| p["animation_bundle"].as_str())
        .collect::<BTreeSet<_>>().into_iter().map(|b| stamp(&root.join("abdata").join(b))).collect::<Vec<_>>();
    let kept = std::fs::read(&store).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    if let Some(mut kept) = kept.filter(|k| k["sources"] == sources && k["poses"] == json!(poses(&k["result"]))) { return Ok(kept["result"].take()); }
    let result = catalog(root, request)?;
    let _ = std::fs::create_dir_all(cache);
    // Beside it first: a reader closed in the middle leaves no half of one.
    let part = store.with_extension(format!("{}.part", std::process::id()));
    if std::fs::write(&part, json!({"sources": sources, "poses": poses(&result), "result": result}).to_string()).and_then(|_| std::fs::rename(&part, &store)).is_err() { let _ = std::fs::remove_file(&part); }
    Ok(result)
}

pub(super) fn catalog(root: &Path, request: &Value) -> Result<Value, String> {
    let sex = request["sex"].as_u64().filter(|sex| *sex < 2).unwrap_or(1) as usize;
    let custom = root.join("abdata/custom");
    // The KK set over a Koikatsu Sunshine folder (the usual case: one game installed, a KK card opened with it) has no
    // KK customscenelist.unity3d, and its gaze / neck / pose drop-downs stayed empty (2026-12-21): read the folder's
    // own lists, the same rows the Sunshine set reads.
    let sunshine = request["variant"] == "kks" || !crate::gamefs::is_file(&custom.join("customscenelist.unity3d"));
    let mut files = Vec::new();
    if sunshine {
        sunshine_bundles(&custom.join("customscenelist"), &mut files);
        files.sort();
    } else {
        files.push(custom.join("customscenelist.unity3d"));
        files.extend((14..99).map(|index| custom.join(format!("customscenelist_{index:02}.unity3d"))));
    }
    let mut rows: BTreeMap<&str, Vec<(i32, Value)>> = BTreeMap::new();
    let mut animation_sources: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (bundle_index, file) in files.iter().enumerate() {
        let Ok(bytes) = crate::gamefs::read(file) else { continue; };
        let mut accepted = BTreeSet::new();
        for (asset_path, values) in crate::studio_items::asset_sheets(bytes) {
            let sheet = Path::new(&asset_path).file_stem().and_then(|name| name.to_str()).unwrap_or("");
            let kind = match sheet {
                "cus_eb_ptn" => "brow",
                "cus_e_ptn" => "eye",
                "cus_m_ptn" => "mouth",
                "cus_eyeslook" => "eyes_look",
                "cus_necklook" => "neck_look",
                "cus_pose" => "pose",
                _ => continue,
            };
            if !sunshine && bundle_index > 0 && kind != "pose" { continue; }
            if !sunshine && !accepted.insert(kind) { continue; }
            let header = usize::from(matches!(kind, "pose" | "eyes_look" | "neck_look"));
            for (row_index, cells) in values.into_iter().enumerate().skip(header) {
                let cell = |index: usize| cells.get(index).map_or("", |value| value.trim());
                let Ok(id) = cell(0).parse::<i32>() else { continue; };
                let row = match kind {
                    "pose" => {
                        let allowed = cell(5 + sex);
                        if allowed == "0" || allowed.eq_ignore_ascii_case("false") { continue; }
                        let asset = cell(2);
                        let (bundle, label, state) = (cell(1), cell(3), cell(4));
                        if [asset, bundle, state, label].contains(&"") { continue; }
                        let source = json!([bundle, asset, "", ""]).to_string();
                        let encoded = source.bytes().map(|byte| format!("{byte:02X}")).collect::<String>();
                        let exact = format!("states:controller@{encoded}");
                        let plain = format!("states:{bundle}");
                        let tail = format!(".{state}");
                        let expected = format!("{asset} / [Controller layer 0] Base Layer.{state}");
                        let mut key = String::new();
                        for source in [exact, plain] {
                            let labels = animation_sources.entry(source.clone())
                                .or_insert_with(|| crate::anim::clip_names_for_source(root, &source));
                            if labels.contains(&expected) {
                                key = format!("{source}|{expected}");
                                break;
                            }
                            let candidates = labels.iter().filter(|label| label.contains("[Controller layer 0]") && label.ends_with(&tail))
                                .collect::<Vec<_>>();
                            if let [candidate] = candidates.as_slice() {
                                key = format!("{source}|{candidate}");
                                break;
                            }
                        }
                        let mut pose = json!({"id":id, "label":label, "key":key,
                            "table_bundle":file.file_name().and_then(|name| name.to_str()),
                            "table_row":row_index, "table_asset":asset_path,
                            "animation_bundle":bundle, "asset":asset, "state":state});
                        if request["probe_pose"].as_i64() == Some(i64::from(id)) && !key.is_empty() {
                            let probe_root = request["probe_root"].as_str().map(Path::new).unwrap_or(root);
                            let mut leaves = crate::anim::leaf_clips(probe_root, &key);
                            leaves.sort();
                            let checks = leaves.iter().map(|leaf| json!({
                                "key":leaf, "decoded":crate::anim::prepare_leaf_clip(probe_root, leaf),
                                "duration":crate::anim::clip_duration(probe_root, leaf),
                            })).collect::<Vec<_>>();
                            pose["probe"] = json!({"root":probe_root, "leaves":checks,
                                "prepared":crate::anim::prepare_animation_clip(probe_root, &key),
                                "duration":crate::anim::clip_duration(probe_root, &key)});
                        }
                        pose
                    }
                    "eyes_look" | "neck_look" => {
                        let (Ok(pattern), Ok(target)) = (cell(2).parse::<i32>(), cell(3).parse::<i32>()) else { continue; };
                        let rate = cell(4) == "1" || cell(4).eq_ignore_ascii_case("true");
                        json!({"id":id, "label":cell(1), "pattern":pattern, "target":target, "rate":rate})
                    }
                    _ => json!({"id":id, "label":cell(1)}),
                };
                let entries = rows.entry(kind).or_default();
                if sunshine {
                    if let Some(existing) = entries.iter_mut().find(|entry| entry.0 == id) {
                        *existing = (id, row);
                        continue;
                    }
                }
                entries.push((id, row));
            }
        }
    }
    if rows.is_empty() { return Err("没有读到原作预览目录".into()); }
    let mut result = serde_json::Map::new();
    for (kind, mut entries) in rows {
        if sunshine { entries.sort_by_key(|entry| entry.0); }
        result.insert(kind.into(), Value::Array(entries.into_iter().map(|(_, row)| row).collect()));
    }
    if let Some(preset) = super::properties::maker_preset(root, sex as i64)
        .and_then(|bytes| crate::card::parse_card_bytes_mode(&bytes, 0, false).ok())
    {
        if preset.shape_body.len() == 44 && preset.shape_face.len() == 52 {
            result.insert("shape_defaults".into(), json!({"body":preset.shape_body, "face":preset.shape_face}));
        }
    }
    result.insert("clubs".into(),json!(parameter_choices(root,"abdata/action/list/clubinfo","ID","Name",false)));
    result.insert("personalities".into(),json!(parameter_choices(root,"abdata/etcetra/list/config","No","Personality",true)));
    result.insert("valid".into(), true.into());
    Ok(Value::Object(result))
}

#[cfg(test)]
mod kept_tests {
    /// The lists kept from the last start are the lists read again, and a bundle written since is read. Reverse: leave
    /// `sources` out of the comparison -- the changed bundle is not noticed.
    fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value::*;
        match (a, b) {
            (Object(a), Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))),
            (Array(a), Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(v, w)| same(v, w)),
            // The shapes are f32 on the card; as text and back an f64 can lose its last bit.
            (Number(a), Number(b)) => a.as_f64().map(|v| v as f32) == b.as_f64().map(|v| v as f32),
            _ => a == b,
        }
    }
    #[test]
    #[ignore = "reads the original installation (OK_TEST_GAME_ROOT)"]
    fn the_kept_lists_are_the_lists_read_again() {
        let (root, dir) = (crate::test_support::game_path(""), std::env::temp_dir().join(format!("ok-maker-lists-{}", std::process::id())));
        for variant in ["kk", "kks"] {
            let request = serde_json::json!({"variant": variant, "sex": 1, "cache": dir});
            let timed = |request: &serde_json::Value| { let began = std::time::Instant::now(); (super::kept_catalog(&root, request).unwrap(), began.elapsed().as_millis()) };
            let ((first, read), (second, again)) = (timed(&request), timed(&request));
            println!("MAKER {variant} read {read} ms, kept {again} ms, poses {}", first["pose"].as_array().unwrap().len());
            assert!(same(&first, &second) && same(&second, &super::catalog(&root, &request).unwrap()), "{variant}");
            for file in std::fs::read_dir(&dir).unwrap().flatten() {
                let mut kept: serde_json::Value = serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap();
                kept["sources"]["files"][0][1] = serde_json::json!([1, "1"]);
                kept["result"]["clubs"] = serde_json::json!("old");
                std::fs::write(file.path(), kept.to_string()).unwrap();
            }
            assert!(same(&super::kept_catalog(&root, &request).unwrap(), &first), "a bundle written since is read");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
