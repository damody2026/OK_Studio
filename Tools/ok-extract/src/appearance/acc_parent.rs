//! **存卡那一侧：把「挂到另一个饰品的骨」写进卡片。**
//!
//! 两件一起写，而且顺序是定的：
//!
//! 1. **`parentKey` 写最近的合法祖先**（原作 `RefObjKey` 里的 `a_n_*`，54 个）——
//!    走不出去就**整笔拒绝**，不猜一个值（见 `acc_parent_ext::nearest_original_parent`）；
//! 2. **复合键（哪一套、哪个槽、挂到哪个饰品的哪根骨）进我们自己的 chunk `okAp`**。
//!
//! ⇒ 忽略 `okAp` 的读取端（原作、旧版的我们）读这张卡，拿到的是那个**合法降级值**
//! —— 拿回原作，那个饰品挂在它所属饰品的身体骨上（例如头），**不会飘在脚下**。
//!
//! 而这一支是**真正的存卡路径**：`accessory_bone_parent` 这个 action 走的就是它，
//! 所以守门也走它（协调者点名：格式层那条纯函数门守着的是一个**存卡路径可能根本没调的**函数）。

use super::*;
use crate::acc_parent_ext::{self, AccBoneParent};

/// **写侧与读侧共用的那个栏位名。**
///
/// 协调者 2026-12-11 点的那个环节：`apply_to_blocks` 改的是哪一个栏位、
/// `parent_keys_from_blocks` 读的是不是同一个 —— **各自手写就是「同一份东西手写两次」**，
/// 而它的症状是「**存了但读不回来**」，要跑真卡才看得出来。做成一个常数之後，
/// 一侧写错就是编译期或门的事，不是实机的事。
///
/// （chunk 名 `okAp` 本来就已经是共用常数 `acc_parent_ext::CHUNK`，写侧读侧都用它；
/// 而 `"Coordinate"` 这个区段名在整个 crate 有 57 处、是既有的写法，
/// 收成常数会动到别条线的档 —— 不在这一刀的范围。）
pub(super) const PARENT_KEY: &str = "parentKey";


/// 读出某一套每个槽现在的 `parentKey`（降级要靠它找最近的合法祖先）。
pub(super) fn parent_keys(original: &[u8], outfit: usize) -> Result<Vec<String>, String> {
    parent_keys_from_blocks(&blocks_from_card(original)?, outfit)
}

pub(super) fn parent_keys_from_blocks(blocks: &std::collections::BTreeMap<String, Vec<u8>>, outfit: usize) -> Result<Vec<String>, String> {
    let v = decode(blocks.get("Coordinate").ok_or("缺少服装资料")?)?;
    let slot = match &v { Value::Array(a) => a.get(outfit).ok_or("服装索引超出范围")?, v => v };
    let Value::Binary(bin) = slot else { return Err("服装资料格式不支援".into()) };
    // clothes、accessory、makeup 三段，accessory 是第二段。
    let mut pos = 0usize;
    for section in ["clothes", "accessory"] {
        let n = u32::from_le_bytes(bin.get(pos..pos + 4).ok_or("服装资料截断")?.try_into().unwrap()) as usize;
        pos += 4;
        let bytes = bin.get(pos..pos + n).ok_or("服装资料截断")?;
        if section == "accessory" {
            let data = decode(bytes)?;
            let parts = crate::card::map_get(&data, "parts").and_then(Value::as_array)
                .ok_or("配件资料缺少 parts")?;
            return Ok(parts.iter()
                .map(|p| crate::card::map_get(p, PARENT_KEY).and_then(|v| v.as_str()).unwrap_or("").to_string())
                .collect());
        }
        pos += n;
    }
    Err("配件资料不在服装资料里".into())
}

/// **做事的那一层**：把一笔挂点写进 `Coordinate` 区段，回传改好的区段表与完整的条目清单。
/// `apply` 只负责卡片容器（`blocks_from_card`／`write_blocks`／`with_chunk`）⇒
/// 守门可以走这一支，而不必合成一个 PNG 容器；而「`apply` 真的呼叫它」另有一条断言钉着
/// （协调者点名的那个风险：**门守着一个存卡路径没走的函数**）。
pub(super) fn apply_to_blocks(
    blocks: &mut std::collections::BTreeMap<String, Vec<u8>>,
    outfit: usize,
    existing: &[AccBoneParent],
    r: &J,
) -> Result<Vec<AccBoneParent>, String> {
    let slot = r["slot"].as_u64().ok_or("缺少 slot")? as usize;
    let target = r["target_slot"].as_u64().ok_or("缺少 target_slot")? as usize;
    let bone = r["bone"].as_str().ok_or("缺少 bone")?.to_string();
    if bone.is_empty() { return Err("bone 不可以是空的".into()) }
    if slot == target { return Err("饰品不能挂在自己身上".into()) }

    let mut rows = existing.to_vec();
    rows.retain(|e| !(e.outfit == outfit && e.slot == slot));   // 同一个槽只有一笔
    rows.push(AccBoneParent { outfit, slot, target_slot: target, bone });

    // 环／链走不出去 ⇒ **整笔拒绝**，不写任何东西。
    let keys = parent_keys_from_blocks(blocks, outfit)?;
    let downgraded = acc_parent_ext::nearest_original_parent(outfit, slot, &keys, &rows)
        .ok_or("找不到原作认得的祖先挂点（环，或链上的挂点原作也不认得）—— 这一笔不写")?;
    if !acc_parent_ext::is_original_attach_point(&downgraded) {
        return Err(format!("降级算出一个原作不认得的挂点：{downgraded}"));
    }
    if acc_parent_ext::solve_order(outfit, &rows).is_none() {
        return Err("这些挂点形成了环 —— 这一笔不写".into());
    }

    // `parentKey` ← 降级值。
    let mut v = decode(blocks.get("Coordinate").ok_or("缺少服装资料")?)?;
    {
        let coord = match &mut v { Value::Array(a) => a.get_mut(outfit).ok_or("服装索引超出范围")?, v => v };
        let Value::Binary(bin) = coord else { return Err("服装资料格式不支援".into()) };
        let mut pos = 0usize;
        let mut out: Vec<u8> = Vec::new();
        for section in ["clothes", "accessory", "makeup"] {
            if section == "makeup" { out.push(*bin.get(pos).ok_or("服装化妆资料截断")?); pos += 1; }
            let n = u32::from_le_bytes(bin.get(pos..pos + 4).ok_or("服装资料截断")?.try_into().unwrap()) as usize;
            pos += 4;
            let bytes = bin.get(pos..pos + n).ok_or("服装资料截断")?;
            let mut data = decode(bytes)?;
            if section == "accessory" {
                *at(&mut data, &format!("parts.{slot}.{PARENT_KEY}"))? = downgraded.clone().into();
            }
            let b = encode(&data)?;
            out.extend((b.len() as u32).to_le_bytes());
            out.extend(b);
            pos += n;
        }
        out.extend(&bin[pos..]);
        *bin = out;
    }
    blocks.insert("Coordinate".into(), encode(&v)?);
    Ok(rows)
}

/// 卡片容器那一层。
pub(super) fn apply(original: &[u8], outfit: usize, r: &J) -> Result<Vec<u8>, String> {
    let existing = match crate::oklib::png_chunk(original, acc_parent_ext::CHUNK) {
        Some(bytes) => acc_parent_ext::decode(bytes)?,
        None => Vec::new(),
    };
    let mut blocks = blocks_from_card(original)?;
    let rows = apply_to_blocks(&mut blocks, outfit, &existing, r)?;
    let card = write_blocks(original, blocks)?;
    crate::cardbake::with_chunk(&card, acc_parent_ext::CHUNK, &acc_parent_ext::encode(&rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一个真卡形状的 `Coordinate` 区段：一套、`accessory.parts` 四个槽。
    /// 下面那条门走的是**生产用的 `apply_to_blocks`** —— 它读写的就是真卡的那个区段
    /// （同一份 `decode`／`encode`／`at`），只有 PNG 容器那一层由 `apply` 负责。
    pub(super) fn blocks_fixture(parents: &[&str]) -> std::collections::BTreeMap<String, Vec<u8>> {
        let parts: Vec<Value> = parents.iter().map(|k| Value::Map(vec![
            (Value::from(PARENT_KEY), Value::from(*k)),
            (Value::from("type"), Value::from(1)),
        ])).collect();
        let accessory = encode(&Value::Map(vec![(Value::from("parts"), Value::Array(parts))])).unwrap();
        let clothes = encode(&Value::Map(vec![(Value::from("parts"), Value::Array(vec![]))])).unwrap();
        let makeup = encode(&Value::Map(vec![])).unwrap();
        let mut bin: Vec<u8> = Vec::new();
        bin.extend((clothes.len() as u32).to_le_bytes()); bin.extend(&clothes);
        bin.extend((accessory.len() as u32).to_le_bytes()); bin.extend(&accessory);
        bin.push(1);
        bin.extend((makeup.len() as u32).to_le_bytes()); bin.extend(&makeup);
        let mut m = std::collections::BTreeMap::new();
        m.insert("Coordinate".to_string(), encode(&Value::Array(vec![Value::Binary(bin)])).unwrap());
        m
    }

    /// **协调者点名那条门：走存卡路径，断言写出去的 `parentKey` 原作收得下。**
    ///
    /// 理由是镜像的：合法性本来由 `nearest_original_parent` 这条纯函数守着，
    /// **而存卡路径会不会真的调它，是另一件事** ——
    /// 「写出来了，但写到没人读的地方」的镜像是「门守着一个存卡路径没走的函数」。
    /// 所以这条门走 `apply_to_blocks`（做事那一层），**而「`apply` 真的呼叫它」由下一条钉住**。
    #[test]
    fn the_save_path_writes_a_parent_key_the_original_accepts() {
        // 槽 1 挂到槽 0 的发丝骨上；槽 0 自己挂在 a_n_head。
        let mut b = blocks_fixture(&["a_n_head", "a_n_back", "", ""]);
        let r: J = serde_json::json!({"slot":1,"target_slot":0,"bone":"cf_j_hair_01"});
        let rows = apply_to_blocks(&mut b, 0, &[], &r).expect("该写得出来");

        // ① 写出去的 `parentKey` 一定在原作那 54 个 `a_n_*` 里。
        let keys = parent_keys_from_blocks(&b, 0).expect("读得回 parentKey");
        assert!(crate::acc_parent_ext::is_original_attach_point(&keys[1]),
            "存卡路径写了一个原作不认得的 parentKey：{}", keys[1]);
        assert_eq!(keys[1], "a_n_head", "降级该写父饰品的那个挂点");
        // **活性证明**：这条门看的是一个**真的被改过**的值 —— 原本是 `a_n_back`。
        assert_ne!(keys[1], "a_n_back", "parentKey 根本没被写");
        assert_eq!(keys[0], "a_n_head", "没被碰到的槽该原样");

        // ② 复合键回传出来，原样。
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].outfit, rows[0].slot, rows[0].target_slot, rows[0].bone.as_str()),
            (0, 1, 0, "cf_j_hair_01"));

        // ③ 同一个槽再写一次 ⇒ 覆盖，不堆两笔。
        let r2: J = serde_json::json!({"slot":1,"target_slot":0,"bone":"cf_j_hair_02"});
        let rows2 = apply_to_blocks(&mut b, 0, &rows, &r2).expect("覆盖该成功");
        assert_eq!(rows2.len(), 1, "同一个槽堆了两笔：{rows2:?}");
        assert_eq!(rows2[0].bone, "cf_j_hair_02");

        // ④ 链走不出去 ⇒ **整笔拒绝**（槽 2 的 parentKey 是空的，不是原作的挂点）。
        let mut b2 = blocks_fixture(&["a_n_head", "a_n_back", "", ""]);
        let err = apply_to_blocks(&mut b2, 0, &[], &serde_json::json!({"slot":1,"target_slot":2,"bone":"b"}))
            .expect_err("链走不出去却写了");
        assert!(err.contains("原作认得的祖先") || err.contains("环"), "{err}");
        // 而**拒绝就是什么都没写**：那一格还是原来的值。
        assert_eq!(parent_keys_from_blocks(&b2, 0).unwrap()[1], "a_n_back", "拒绝了却写了一半");

        // ⑤ 环 ⇒ 拒绝；自己挂自己、空骨名 ⇒ 拒绝。
        let mut b3 = blocks_fixture(&["a_n_head", "a_n_back", "", ""]);
        let err = apply_to_blocks(&mut b3, 0, &rows2, &serde_json::json!({"slot":0,"target_slot":1,"bone":"b"}))
            .expect_err("环却写了");
        assert!(err.contains("环") || err.contains("祖先"), "{err}");
        assert!(apply_to_blocks(&mut blocks_fixture(&["a_n_head","a_n_back","",""]), 0, &[],
            &serde_json::json!({"slot":1,"target_slot":1,"bone":"b"})).is_err(), "自己挂自己该拒绝");
        assert!(apply_to_blocks(&mut blocks_fixture(&["a_n_head","a_n_back","",""]), 0, &[],
            &serde_json::json!({"slot":1,"target_slot":0,"bone":""})).is_err(), "空骨名该拒绝");
    }

    /// **而上面那条门守的函数，存卡路径真的会走到吗** —— 这就是协调者点的那个风险本身。
    /// 钉两段：`apply` 呼叫 `apply_to_blocks`，而 action `accessory_bone_parent` 呼叫 `apply`。
    /// （门的三种空转之③：看的不是交付物。）
    #[test]
    fn the_action_really_goes_through_the_gated_function() {
        // **读自己这个档，所以要切掉门自己** —— 下面那段文字就在这行断言里，
        // 整档比的话：`apply` 不再走 `apply_to_blocks` 了，这道门**照样绿**
        // （2026-12-11 的第二个实例，而它正是钉「呼叫链被钉住」那一条的门）。
        // 两向活性：切出来的要**比整档短**（切了），**而且含锚点**（切对了）。
        let whole_me = include_str!("acc_parent.rs");
        let me = &whole_me[..whole_me.find("#[cfg(test)]").expect("找不到测试段的起点")];
        assert!(me.len() < whole_me.len(), "没切到东西");
        assert!(me.contains("pub(super) fn apply("), "切过头了：`apply` 不在切出来的这段里");
        assert!(me.contains("let rows = apply_to_blocks(&mut blocks, outfit, &existing, r)?;"),
            "`apply` 不再走 `apply_to_blocks` 了 —— 上面那条门就守着一个没人调的函数");
        let host = include_str!("../appearance.rs");
        assert!(host.contains(r#"if text(&r,"action")?=="accessory_bone_parent""#),
            "action 不见了 —— 存卡路径没有入口");
        assert!(host.contains("let raw=acc_parent::apply(&original,outfit,&r)?;"),
            "action 不再走 `acc_parent::apply` 了");
        // 活性：这两个档真的读进来了（不是空字串恒成立）。
        assert!(me.len() > 3000 && host.len() > 100_000, "来源档读不到：{} / {}", me.len(), host.len());
    }
}

#[cfg(test)]
mod round_trip_tests {
    use super::*;
    use super::tests::blocks_fixture;

    /// **存卡那道门的第二半：往返。**
    ///
    /// 第一半答的是「**写出去的东西对不对**」（`parentKey` 在那 54 个里）。
    /// 这一半答通则的另一问：「**我们读不读得回来**」——
    /// 而格式层那条纯函数门答的是「**若有人调它**」，所以这一条走的是
    /// **存卡那一侧真正写出去的那串 bytes** ＋ **开卡那一侧真正用的那段过滤**。
    ///
    /// （PNG 容器那一层由 `apply` 负责，而「`apply` 真的走 `apply_to_blocks`／真的把 rows
    /// 交给 `with_chunk`」由 `tests::the_action_really_goes_through_the_gated_function` 钉著；
    /// 真卡的往返由实机那一步走，因为它需要一张卡。）
    #[test]
    fn save_then_open_gets_the_attach_point_back() {
        let mut b = blocks_fixture(&["a_n_head", "a_n_back", "a_n_waist_b", ""]);
        let r: J = serde_json::json!({"slot":1,"target_slot":0,"bone":"cf_j_hair_01"});
        let rows = apply_to_blocks(&mut b, 0, &[], &r).expect("存得出来");

        // 存卡那一侧真正写进 chunk 的 bytes。
        let payload = crate::acc_parent_ext::encode(&rows);
        // 开卡那一侧：decode ＋ **只收这一套**（`session.rs` `open` 里那段）。
        let want = 0usize;
        let back: Vec<_> = crate::acc_parent_ext::decode(&payload).expect("读得回来")
            .into_iter().filter(|e| e.outfit == want).collect();

        // ① 挂点回得来：同一个 target 饰品、同一根骨。
        assert_eq!(back.len(), 1, "回来的条目数不对：{back:?}");
        assert_eq!((back[0].slot, back[0].target_slot, back[0].bone.as_str()), (1, 0, "cf_j_hair_01"));

        // ② **忽略 `okAp` 的读取端**（原作、旧版的我们）仍然拿到那个合法 `parentKey` ——
        //    这一条在**真正的存卡路径写出去的那份 Coordinate** 上成立，不只在纯函数上。
        let keys = parent_keys_from_blocks(&b, 0).expect("读得回 parentKey");
        assert!(crate::acc_parent_ext::is_original_attach_point(&keys[1]), "{}", keys[1]);
        assert_eq!(keys[1], "a_n_head");

        // ③ 别的套不会被收进来 —— 槽按套各自一份（`4fc181095` 那一刀）。
        let mut rows3 = rows.clone();
        rows3.push(crate::acc_parent_ext::AccBoneParent {
            outfit: 3, slot: 1, target_slot: 2, bone: "cf_j_hair_09".into() });
        let payload = crate::acc_parent_ext::encode(&rows3);
        let back: Vec<_> = crate::acc_parent_ext::decode(&payload).unwrap()
            .into_iter().filter(|e| e.outfit == want).collect();
        assert_eq!(back.len(), 1, "第 0 套收到了第 3 套的条目：{back:?}");
        assert_eq!(back[0].bone, "cf_j_hair_01");

        // ④ 活性：这条门真的在看一个**被存过**的值 —— 空 rows 走同一条路会回空。
        let empty = crate::acc_parent_ext::decode(&crate::acc_parent_ext::encode(&[])).unwrap();
        assert!(empty.is_empty(), "空的往返该回空，否则上面那几条可能恒成立");
    }
}

#[cfg(test)]
mod real_card_diag {
    use super::*;

    /// 列出真卡每一套每个饰品槽现在的 `parentKey`，用来挑实机那一步的卡与槽。
    /// `OK_ACC_CARDS=<dir>[;<dir>]`，输出 `ACCPARENT <卡名> outfit=<n> slot=<i> key=<key>`。
    #[test]
    #[ignore]
    fn diag_parent_keys_on_real_cards() {
        let dirs = std::env::var("OK_ACC_CARDS").unwrap_or_default();
        for dir in dirs.split(';').filter(|d| !d.is_empty()) {
            let Ok(rd) = std::fs::read_dir(dir) else { println!("ACCPARENT dir-missing {dir}"); continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) != Some("png") { continue }
                let Ok(bytes) = crate::gamefs::read(p.to_string_lossy().as_ref()) else { continue };
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                for outfit in 0..8usize {
                    match parent_keys(&bytes, outfit) {
                        Ok(keys) => {
                            let used: Vec<_> = keys.iter().enumerate().filter(|(_, k)| !k.is_empty()).collect();
                            if used.is_empty() { continue }
                            for (i, k) in used {
                                println!("ACCPARENT {name} outfit={outfit} slot={i} key={k}");
                            }
                        }
                        Err(_) => break,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod one_spelling_tests {
    /// **写侧与读侧用的是同一个常数** —— 协调者点名那个环节。
    ///
    /// 这一条看的是**原始码文字**，所以照那条规矩带活性，并把**支援的写法**写在旁边：
    /// 写侧 `format!("parts.{slot}.{PARENT_KEY}")`、读侧 `map_get(p, PARENT_KEY)`。
    /// 换成字面值 `"parentKey"` 一样会跑得通，**而症状是「存了但读不回来」**，
    /// 要跑真卡才看得出来 —— 所以这道门存在。
    #[test]
    fn both_sides_spell_the_field_through_the_same_constant() {
        let whole = include_str!("acc_parent.rs");
        assert!(whole.len() > 4000, "来源档读不到：{}", whole.len());
        // **先把「门自己」切掉**：这几条断言的讯息里就带著它们要找的那段文字，
        // 在整个档上比会**自我满足** —— 写侧改坏了，门照样绿（2026-12-11 的反面臂抓到的，
        // 和 `OK_NO_LUT` 那次同一个形状）。所以只看第一个 `#[cfg(test)]` 之前的生产码。
        let me = &whole[..whole.find("#[cfg(test)]").expect("找不到测试段的起点")];
        // **两向**（协调者 2026-12-11）：只断言「比整档短」是**单向**的 ——
        // 切过头也满足它（`session.rs` 那次切出 382 字，当然比整档短，而那条抓不到）。
        // ⇒ 再钉一个**锚点**：本来要量的那个东西必须**在切出来的这段里**。
        assert!(me.len() < whole.len(), "没切到东西：{} vs {}", me.len(), whole.len());
        assert!(me.contains("pub(super) fn apply_to_blocks("),
            "切过头了：要量的那支函数不在切出来的这段里（{} 字）", me.len());

        // 生产用途那三处都走常数：定义一处、写侧一处、读侧一处、夹具一处。
        assert_eq!(me.matches("const PARENT_KEY: &str = \"parentKey\"").count(), 1,
            "那个常数的定义不见了，或写法变了");
        assert!(me.contains("format!(\"parts.{slot}.{PARENT_KEY}\")"),
            "写侧不走那个常数了 —— 换回字面值的症状是「存了但读不回来」");
        assert!(me.contains("map_get(p, PARENT_KEY)"),
            "读侧不走那个常数了");

        // 而**除了那一处定义**，生产码里不该再有这个字面值。
        // （注解、门自己的讯息与断言字串不算：它们在 `///`、`//` 或 `assert` 行上。）
        let strays: Vec<_> = me.lines().enumerate()
            .filter(|(_, l)| l.contains("\"parentKey\""))
            .filter(|(_, l)| !l.trim_start().starts_with("///") && !l.trim_start().starts_with("//"))
            .filter(|(_, l)| !l.contains("const PARENT_KEY"))
            .filter(|(_, l)| !l.contains("assert"))
            .map(|(i, l)| format!("{}: {}", i + 1, l.trim()))
            .collect();
        assert!(strays.is_empty(), "这个栏位名又被手写了一次：{strays:?}");

        // chunk 名那一侧：读侧（`session.rs` `open`）与写侧用的是同一个常数。
        let open = include_str!("../session.rs");
        assert!(open.len() > 200_000, "来源档读不到：{}", open.len());
        assert!(open.contains("crate::oklib::png_chunk(&bytes, crate::acc_parent_ext::CHUNK)"),
            "开卡那侧不走 `acc_parent_ext::CHUNK` 了");
        assert!(me.contains("with_chunk(&card, acc_parent_ext::CHUNK,"),
            "存卡那侧不走 `acc_parent_ext::CHUNK` 了");
        assert_eq!(open.matches("b\"okAp\"").count(), 0, "开卡那侧出现了 chunk 名的字面值");
    }
}

#[cfg(test)]
mod open_reads_it_diag {
    /// 开一张真卡，印出 `open` 收进 `acc_parents` 的条目数。
    /// `OK_OKAP_CARD=<卡>`（可加 `OK_OKAP_LIB=<基础库>`），输出 `OKAPOPEN <卡> rows=<n>`。
    #[test]
    #[ignore]
    fn diag_open_populates_acc_parents() {
        let Ok(card) = std::env::var("OK_OKAP_CARD") else { println!("OKAPOPEN no-card"); return };
        let lib = std::env::var("OK_OKAP_LIB")
            .unwrap_or_else(|_| "E:/OpenKoikatsu/Content/IndependentResources/base_v1".into());
        std::env::set_var("OK_BUILTIN_RESOURCES", &lib);
        // **照 FFI 那一支的次序**：OK 卡要先经 `root_for_card`，否则 `session::open` 会把它
        // 当原作卡、去找 abdata（2026-12-11 这个诊断第一次就是这样错的）。
        let p = std::path::Path::new(&card);
        let game = std::env::var("OK_OKAP_GAME").unwrap_or_else(|_| "X:/NoGame".into());
        let root = crate::oklib::root_for_card(std::path::Path::new(&game), Some(p));
        match crate::session::open(&root, Some(p), 0) {
            Ok(s) => println!("OKAPOPEN {card} {}", s.acc_parents_report()),
            Err(e) => println!("OKAPOPEN {card} open-failed {e}"),
        }
    }
}

#[cfg(test)]
mod ignoring_reader_tests {
    /// **「忽略 `okAp` 的读取端」是一条明确的路，不是一次巧合。**
    ///
    /// 2026-12-11 那行读数（不懂 `okAp` 的旧 exe 把卡开起来了）是**两个 target dir 的巧合**
    /// 拿到的 —— 结果有效，**取得方式不可重复**。`OK_NO_OKAP=1` 把它变成设计：
    /// 同一支 exe、同一张卡，开关一开就是那个读取端。
    #[test]
    fn the_ignoring_reader_is_a_switch_not_a_coincidence() {
        // **这里不必切掉「门自己」**：这道门在 `acc_parent.rs`，被测的文字在 `session.rs`
        // ——不同档 ⇒ 断言的讯息不可能被自己找到。（切法只在门与被测文字同一个档时才需要；
        // 而 `session.rs` 的第一个 `#[cfg(test)]` 出现在第 382 字处，照切会只剩开头那一段。）
        let prod = include_str!("../session.rs");
        assert!(prod.len() > 100_000, "来源档读不到：{}", prod.len());
        assert!(prod.contains(r#"std::env::var("OK_NO_OKAP")"#),
            "那个开关不见了 —— 「原作读到会怎么办」就又只能靠手边刚好有一支旧 exe");
        // 开关一开，那段读取整个不走：`filter` 挂在 `png_chunk` 的结果上。
        assert!(prod.contains(".filter(|_| !ignore_okap)"),
            "开关没有真的挡住那段读取（写法变了就改这道门，并说出原本钉的是什么）");
    }
}

#[cfg(test)]
mod in_place_whitelist_tests {
    /// **`in_place` 只接受已知不改部件的请求种类。**
    ///
    /// `in_place` 跳过预览重建 ⇒ 对挂点是对的（不改部件），**而对任何会改外观的编辑就是错的**：
    /// 卡会留着一张**与内容不符的预览**，症状是「卡看起来没变、打开才发现变了」。
    /// ⇒ **一个「跳过重建」的捷径，正确性取决于呼叫端的种类 ⇒ 那个条件必须由码强制，不能靠记得。**
    ///
    /// 这道门看的是 `appearance.rs`（**另一个档** ⇒ 不必切掉门自己）。
    #[test]
    fn in_place_is_refused_for_anything_that_changes_how_she_looks() {
        let host = include_str!("../appearance.rs");
        assert!(host.len() > 100_000, "来源档读不到：{}", host.len());

        // 白名单存在，而且**今天只有挂点那一种**。
        assert!(host.contains(r#"const SKIPS_REBUILD_SAFELY:&[&str]=&["accessory_bone_parent"];"#),
            "白名单不见了，或多／少了种类 —— 加一种之前要先确认它真的不改部件");
        // 检查在**入口**，不在那个分支里：任何带 `in_place` 的请求都要经过它。
        let at_entry = host.find(r#"if r["in_place"].as_bool()==Some(true){"#).expect("入口那段不见了");
        let at_branch = host.find(r#"if text(&r,"action")?=="accessory_bone_parent""#).expect("那个 action 不见了");
        assert!(at_entry < at_branch,
            "白名单跑到那个 action 的分支後面了 —— 新加的 action 就绕得过它（{at_entry} vs {at_branch}）");
        // 拒绝时**指名是哪一种**。
        assert!(host.contains("会改变外观，不能用 `in_place` 跳过预览重建"),
            "拒绝的讯息没说清楚为什么");
    }
}

#[cfg(test)]
mod index_space_tests {
    /// **两个索引空间：卡片的「饰品槽号」与 session 的 `parts` 索引。**
    ///
    /// 2026-12-11 这件事咬了两次，而两次都是**实机的读数出口**抓到的，不是测试：
    /// 第一次 `why: "slot-not-an-accessory"`（拿槽号去索引 `parts`）；
    /// 第二次是同一个错在上一层（`solve_order` 回槽号，而分区吃 part 索引）。
    ///
    /// ⇒ 这道门钉的是**换算真的在路上**：两处都必须经过 `parts_of_accessory_slot`。
    /// 看的是 `session.rs`（**别的档** ⇒ 不必切掉门自己）。
    #[test]
    fn the_slot_number_is_converted_before_it_indexes_parts() {
        let s = include_str!("../session.rs");
        assert!(s.len() > 100_000, "来源档读不到：{}", s.len());

        // 换算那支存在，而且说得出两个空间不同。
        assert!(s.contains("pub(crate) fn parts_of_accessory_slot(&self, slot: usize) -> Vec<usize>"),
            "换算那支不见了 —— 槽号又会被直接拿去索引 `parts`");
        // ① 每帧那段：拿槽号找 part，不是直接比。
        assert!(s.contains(".find(|e| self.parts_of_accessory_slot(e.slot).contains(&index))"),
            "每帧那段又把槽号当 part 索引了");
        // ② 拓扑序换算成 part 索引之後才进分区。
        assert!(s.contains(".flat_map(|slot| self.parts_of_accessory_slot(*slot)).collect()"),
            "拓扑序没换算就进分区了 —— 那一段会一条也对不上，而且是**静默**的");
        // ③ 依赖安全那条断言留在**槽号**那一侧（换算後再比会永远 Ok ⇒ 空转）。
        let dep = s.find("schedule_is_dependency_safe(").expect("那条断言不见了");
        let by_slot = s.find("let by_slot = crate::acc_parent_ext::solve_order").expect("`by_slot` 不见了");
        assert!(dep > by_slot && dep - by_slot < 1200,
            "依赖安全那条断言离开了槽号那一段 —— 拿 part 索引比它会永远 Ok（{by_slot} vs {dep}）");
    }
}


#[cfg(test)]
mod cpu_path_only_tests {
    //! **(i) 的两道门。**边界：这一刀**只覆盖 CPU 那条路**。

    /// 解析那一半要真的接在那个查询上 —— **呼叫链被钉住**。
    /// （2026-12-11：一道同形状的门自己是空的，整整一天没人知道。）
    #[test]
    fn the_bone_query_falls_back_to_the_private_rig() {
        let ffi = include_str!("../ffi.rs");
        assert!(ffi.len() > 10_000, "来源档读不到或太短：{}", ffi.len());
        let at = ffi.find("fn ok_bone_world_matrix").expect("那支查询不见了");
        // **窗口按位元组算，而中文注解一个字三个位元组** ⇒ 700 比它看起来短得多
        // （2026-12-11 这道门第一次就红在这里，而红的原因不是被量的那件事）。
        let body: String = ffi[at..].chars().take(1200).collect();
        let body = body.as_str();
        assert!(body.contains("acc_parent_bone_world"),
            "那个查询不再回退到私有 rig 了 ⇒ (i) 断了，而画面上不会有任何声音");
        assert!(body.contains("crate::bone_world("),
            "身体＋头那条不见了 ⇒ 回退变成了取代，那会动到每一个刚性饰品");
    }

    /// **只改刚性的那些**：runtime 子饰品走的是每帧那条，
    /// 把它们的跟随源也改掉会让两条路同时动同一个部件。
    #[test]
    fn only_rigid_children_get_their_follow_source_retargeted() {
        // **2026-12-11 改写**：这道门原本断言「那个 `runtime_accessory.is_none()` 的筛子在不在」
        // ⇒ 它**验的是源码文字** ⇒ 而那段当时恒为空集（两个过滤器互斥），**它一声都没响**；
        // 修好之後（改用 `rigid_retarget_plan`）它反而变红 —— 因为那段文字不在了。
        // ⇒ **行为由 `acc_parent_ext::rigid_retarget_tests` 的那两道门保证**（断言集合大小，
        // 反面臂跑过红）；这里只留**接线检查**：那段确实呼叫了那个纯函式，而且两份栏位都改。
        let sess = include_str!("../session.rs");
        assert!(sess.len() > 100_000, "来源档读不到或太短：{}", sess.len());
        let at = sess.find("rigid_retarget_plan(").expect("那段改跟随源的不见了");
        let body: String = sess[at..].chars().take(1200).collect();
        let body = body.as_str();
        assert!(body.contains("rigid_follow_bone"),
            "没改 Rust 那一侧的栏位");
        assert!(body.contains("rigid_follow_c"),
            "只改了 Rust 那一侧的栏位、没改送给 UE 的那一份 ⇒ UE 读到的还是旧骨名");
    }
}


#[cfg(test)]
mod rest_seam_tests {
    //! **①②之间那条接缝的门。**
    //!
    //! ①在开卡时算一次、②在每帧算 —— **若两者对同一根骨算出不同的结果，
    //! 使用者按下播放的瞬间会看到子饰品跳一下。**

    /// ①必须呼叫**和②同一支几何** —— 接缝由构造保证，而这道门钉住那个构造。
    #[test]
    fn the_rest_pass_uses_the_same_geometry_as_the_per_frame_one() {
        let sess = include_str!("../session.rs");
        assert!(sess.len() > 100_000, "来源档读不到或太短：{}", sess.len());
        let at = sess.find("fn apply_acc_parents_at_rest").expect("①那支不见了");
        // **窗口要切在这支函式结尾** —— 1200 字会溢出到隔壁那支，
        // 而隔壁的名字正是针 ⇒ 那道门会自我满足（2026-12-11 的反面臂当场抓到）。
        let rest = &sess[at..];
        let end = rest.find("\n    ///").unwrap_or(rest.len().min(1200));
        let body = &rest[..end];
        assert!(body.contains("acc_parent_bone_world"),
            "①不再走那支共用几何了 ⇒ 静止与播放第一帧可能算出不同的位置，按下播放会跳一下");
        assert!(body.contains("ext_parent_world"),
            "①算了却没写回去 ⇒ 静止态还是旧位置，而读数会说「算得出来」");
    }

    /// 两个出口都要走 —— **少一个，那条路上的卡静止时就是错的，而它不会吵**。
    #[test]
    fn both_open_paths_apply_it() {
        let sess = include_str!("../session.rs");
        let n = sess.matches("apply_acc_parents_at_rest()").count();
        assert!(n >= 2, "开卡的两条出口（OK 卡快取那条、原作卡那条）要各走一次，数到 {n} 次");
    }
}


#[cfg(test)]
mod ue_part_boundary_tests {
    //! **Rust part ↔ UE Parts 那道边界的门。**
    //!
    //! 而它钉的**不是「两边数量相等」** —— 2026-12-11 量到数量**本来就不该相等**：
    //! UE 对来源上 `render_visible == false` 的部件刻意不建（那张卡少的是 `cf_O_canine`）。
    //! ⇒ 钉的是**用有分辨力的方式对应**：`role` ＋ 它在该 role 里的第几个。

    #[test]
    fn the_ue_side_matches_by_role_and_nth_not_by_index() {
        let cpp = include_str!("../../../../Source/OpenKoikatsu/OKCharacterMCP.cpp");
        assert!(cpp.len() > 10_000, "来源档读不到或太短：{}", cpp.len());
        let at = cpp.find("FindByRoleNth").expect("那个按 role＋序号找的 lambda 不见了");
        let body: String = cpp[at..].chars().take(1500).collect();
        assert!(body.contains("part_role") && body.contains("part_nth"),
            "UE 侧不再按 role＋序号对应了 ⇒ 会退回用序号，而两边序号差一个（UE 不建不可见的部件）");
        assert!(!body.contains("Parts[Index]") || body.contains("FindByRoleNth(PartRole,Nth)"),
            "看起来又直接用外来的序号索引 Parts 了");
    }
}
