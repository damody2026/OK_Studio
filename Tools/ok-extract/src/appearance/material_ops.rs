//! 痛点 #3 的起手量测：ME 五张清单的列身分、碰撞，以及「覆盖」会清掉多少。
//!
//! **碰撞规则是原作定的，这里逐字记下出处**（KKS
//! `plugins/KKS_Plugins/KKS_MaterialEditor/KK_Plugins.MaterialEditor/MaterialEditorCharaController.cs`）：
//!
//! | 清单 | `Set…` | 列的身分 |
//! |---|---|---|
//! | `MaterialFloatPropertyList` | `:1937` | `(ObjectType, CoordinateIndex, Slot, MaterialName, Property)` |
//! | `MaterialKeywordPropertyList` | `:1992` | 同上 |
//! | `MaterialColorPropertyList` | `:2037` | 同上 |
//! | `MaterialTexturePropertyList` | `:2126` | 同上 |
//! | `MaterialShaderList` | `:2347` | **四元组**（没有 `Property`） |
//!
//! 五支 `Set…` 是同一个形状：按那个元组 `FirstOrDefault` ⇒
//! **没有就 `Add`、有就改 `Value`**（三张带 `ValueOriginal` 的还多一条：**新值等于 `ValueOriginal`
//! 就整列 `Remove`** —— 「改回原值」＝没有编辑）。
//!
//! ⇒ **同材质同属性两列并存，在原作里按构造不可能发生**：`Set…` 永远是 upsert。
//! 所以计划 §3 讲的「添加不是覆盖」**不是**「同一属性两列并存」，而是
//! **「目的材质上来源没提到的那些列，贴上之后还留着」**（`MaterialPasteEdits`，`:1761`，
//! 只是逐项 `Set…`，没有先清）。
//!
//! ⇒ 分成两半，而这个区分决定了守门钉的是谁的行为：
//! * **碰撞（同一属性）＝覆盖，是原作行为** —— 门钉原作，有出处。
//! * **来源没提到的列要不要清掉** —— 原作明确是**留着**；计划要的「覆盖」是**我们自己的选择**，
//!   门钉的是我们的选择，注解必须讲明它和原作不同（并提供「只贴某几类」，因为有人把原作那个
//!   「添加」当功能在用）。

use super::*;
use textures::{section_data, packed, mget};

/// 五张清单，连同它们的身分栏位（`None` = 这张清单没有 `Property`）。
pub(super) const LISTS: [(&str, bool); 5] = [
    ("MaterialShaderList", false),
    ("MaterialFloatPropertyList", true),
    ("MaterialKeywordPropertyList", true),
    ("MaterialColorPropertyList", true),
    ("MaterialTexturePropertyList", true),
];

/// 一列的身分：照原作的元组。`property` 在 shader 清单上是空的。
pub(super) fn identity(row: &Value, has_property: bool) -> (i64, i64, i64, String, String) {
    let n = |k: &str| mget(row, k).and_then(Value::as_i64).unwrap_or(-1);
    let s = |k: &str| mget(row, k).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
    (n("ObjectType"), n("CoordinateIndex"), n("Slot"), s("MaterialName"),
        if has_property { s("Property") } else { String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// 分母：真卡上这五张清单有多少列、**同身分重复的有几列**（照原作应该是 0），
    /// 以及**每个材质身上有多少列**（那是「先清干净」会清掉的东西的分母）。
    ///
    /// `OK_ME_CARDS=<资料夹> cargo test --release --lib material_ops -- --ignored --nocapture`
    #[test]
    #[ignore = "需要本机的卡片"]
    fn diag_rows_lists_and_collisions() {
        let dir = std::env::var("OK_ME_CARDS").expect("OK_ME_CARDS");
        let (mut cards, mut with_me) = (0, 0);
        let mut per_list = BTreeMap::<&str, usize>::new();
        let mut dupes = BTreeMap::<&str, usize>::new();
        let mut conflicts = BTreeMap::<&str, usize>::new();
        let mut conflict_cards = BTreeMap::<String, Vec<&str>>::new();
        // 每个 (卡, 材质) 上的列数，拿来给「覆盖会清掉多少」当分母。
        let mut per_material = Vec::<usize>::new();
        for e in fs::read_dir(&dir).expect("读资料夹").flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "png") { continue }
            let Ok(card) = fs::read(&p) else { continue };
            cards += 1;
            let Ok(blocks) = blocks_from_card(&card) else { continue };
            let Some(kkex) = blocks.get("KKEx") else { continue };
            let Ok(mut v) = decode(kkex) else { continue };
            let Ok(data) = section_data(&mut v) else { continue };
            let mut any = false;
            let mut mats = BTreeMap::<(i64, i64, i64, String), usize>::new();
            for (name, has_prop) in LISTS {
                let rows = packed(data, name);
                if rows.is_empty() { continue }
                any = true;
                *per_list.entry(name).or_default() += rows.len();
                let mut seen = BTreeMap::new();
                for r in &rows {
                    let id = identity(r, has_prop);
                    match seen.insert(id.clone(), r.clone()) {
                        Some(prev) => {
                            // 两种重复完全不同：一模一样的列是冗余；同身分不同值是**真冲突**，
                            // 而原作读取端是 `FirstOrDefault` ⇒ **第一列赢**，后面那些被忽略。
                            if prev == *r { *dupes.entry(name).or_default() += 1 }
                            else {
                                *conflicts.entry(name).or_default() += 1;
                                let card = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                                if conflicts[name] <= 1 { println!("MECONF {card} {name} id={id:?}\n   first={prev}\n   later={r}"); }
                                conflict_cards.entry(card).or_default().push(name);
                            }
                        }
                        None => {}
                    }
                    *mats.entry((id.0, id.1, id.2, id.3)).or_default() += 1;
                }
            }
            if any { with_me += 1; per_material.extend(mats.into_values()); }
        }
        per_material.sort_unstable();
        let total: usize = per_material.iter().sum();
        let max = per_material.last().copied().unwrap_or(0);
        let median = per_material.get(per_material.len() / 2).copied().unwrap_or(0);
        println!("MECOLL cards={cards} with_me={with_me} materials={} rows={total} median_rows_per_material={median} max={max}",
            per_material.len());
        println!("MECARDS cards_with_conflicts={}", conflict_cards.len());
        for (card, lists) in &conflict_cards { println!("MECARD {card} n={} {lists:?}", lists.len()); }
        for (name, n) in &per_list { println!("MECOLL list {name}={n} identical_dupes={} conflicts={}",
            dupes.get(name).copied().unwrap_or(0), conflicts.get(name).copied().unwrap_or(0)); }
    }
}
