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
use textures::{section_data, packed, mget, mset};
use material_ui::{read_rows, write_rows};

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

/// 一个材质的身分：`(ObjectType, CoordinateIndex, Slot, MaterialName)`。
pub(super) type Mat = (i64, i64, i64, String);

fn mat_of(r: &J, outfit: usize) -> Result<Mat, String> {
    let object = r["object"].as_i64().ok_or("缺少 object")?;
    let coordinate = r["coordinate"].as_i64()
        .unwrap_or(if matches!(object, 1 | 2) { outfit as i64 } else { 0 });
    let material = r["material"].as_str().ok_or("缺少 material")?.to_string();
    Ok((object, coordinate, r["slot"].as_i64().unwrap_or(0), material))
}

/// 把 `row` 搬到另一个材质底下（身分四栏位换掉，其余原样）。
fn retarget(row: &Value, to: &Mat) -> Result<Value, String> {
    let mut r = row.clone();
    mset(&mut r, "ObjectType", to.0.into())?;
    mset(&mut r, "CoordinateIndex", to.1.into())?;
    mset(&mut r, "Slot", to.2.into())?;
    mset(&mut r, "MaterialName", to.3.clone().into())?;
    Ok(r)
}

/// MaterialEditorCharaController.AccessoriesCopiedEvent and AccessoryTransferredEvent replace the destination
/// accessory's rows in all eight lists. Read every source from the old lists so swaps do not overwrite either one.
pub(super) fn replace_accessory_slots(kkex:&mut Value,outfit:usize,moves:&[(usize,usize,usize)])->Result<(),String>{
    let Ok(data)=section_data(kkex) else {return Ok(())};
    let targets:BTreeMap<_,_>=moves.iter().map(|&(src,slot,dst)|(dst,(src,slot))).collect();
    let location=|row:&Value|{
        if mget(row,"ObjectType")?.as_i64()!=Some(2){return None;}
        let coordinate=usize::try_from(mget(row,"CoordinateIndex")?.as_i64()?).ok()?;
        let slot=usize::try_from(mget(row,"Slot")?.as_i64()?).ok()?;
        Some((coordinate,slot))
    };
    for list in ["MaterialShaderList","RendererPropertyList","MaterialNamePropertyList","MaterialFloatPropertyList",
        "MaterialKeywordPropertyList","MaterialColorPropertyList","MaterialTexturePropertyList","MaterialCopyList"]{
        let rows=packed(data,list);
        let mut result=Vec::new();
        let mut changed=false;
        for row in &rows{
            if location(row).is_some_and(|(coord,slot)|coord==outfit&&targets.contains_key(&slot)){changed=true;}
            else{result.push(row.clone());}
        }
        for (&to,&source) in &targets{
            for old in rows.iter().filter(|row|location(row)==Some(source)){
                let mut row=old.clone();
                mset(&mut row,"CoordinateIndex",(outfit as i64).into())?;
                mset(&mut row,"Slot",(to as i64).into())?;
                result.push(row);
                changed=true;
            }
        }
        if changed{mset(data,list,Value::Binary(encode(&Value::Array(result))?))?;}
    }
    Ok(())
}

/// 把 `from` 材质的 ME 编辑贴到 `to` 材质上。**就地 upsert**，照原作 `Set…` 的语意：
/// 同五元组**找到就改那一列**，没有才加 —— 不是附加一列。
///
/// **为什么非得是 upsert**（协调者 2026-12-11 点的陷阱）：读取端现在是 **first-wins**
/// （`card.rs`，照原作的 `FirstOrDefault`）⇒ 附加到後面的那一列**永远没人读**
/// ⇒ 贴上变成**静默的 no-op**，而「贴上之後存在一列带新值」那种守门**会绿**。
/// 在 `fb4063ac9`（last-wins）之前附加反而会「侥幸正确」—— 同一个写法，改了读取端就从
/// 侥幸变成失效。所以门钉的是**第一笔匹配的列带新值**与**列数不变**，不是「新值存在」。
///
/// `overwrite`：目的材质上**来源没提到**的列要不要清掉。
/// **原作是不清的**（`MaterialPasteEdits`，`MaterialEditorCharaController.cs:1761`，只是逐项 `Set…`）
/// —— 所以 `false` 是原作行为、`true` 是**我们自己的选择**（使用者要的「覆盖」）。
/// `kinds`：只贴某几张清单（空 = 全部五张）；原作那个「添加」有人当功能用，所以留这个口。
pub(super) fn paste(data: &mut Value, from: &Mat, to: &Mat, kinds: &[String], overwrite: bool)
    -> Result<(usize, usize), String>
{
    if from == to { return Err("來源和目的是同一個材質".into()) }
    let (mut written, mut cleared) = (0usize, 0usize);
    for (name, has_prop) in LISTS {
        if !kinds.is_empty() && !kinds.iter().any(|k| k == name) { continue }
        let mut rows = packed(data, name);
        if rows.is_empty() { continue }
        let src: Vec<Value> = rows.iter().filter(|r| { let i = identity(r, has_prop); (i.0, i.1, i.2, i.3) == *from })
            .cloned().collect();
        if overwrite {
            let before = rows.len();
            // 来源没提到的属性也要走：这一半是我们的选择，不是原作的。
            let keep: Vec<String> = src.iter().map(|r| identity(r, has_prop).4).collect();
            rows.retain(|r| { let i = identity(r, has_prop);
                (i.0, i.1, i.2, i.3) != *to || keep.contains(&i.4) });
            cleared += before - rows.len();
        }
        for row in &src {
            let want = retarget(row, to)?;
            let id = identity(&want, has_prop);
            // **第一笔**匹配的列：和读取端（first-wins）看的是同一列。
            match rows.iter().position(|r| identity(r, has_prop) == id) {
                Some(i) => rows[i] = want,
                None => rows.push(want),
            }
            written += 1;
        }
        let packed_bytes = encode(&Value::Array(rows))?;
        mset(data, name, Value::Binary(packed_bytes))?;
    }
    if written == 0 { return Err("來源材質沒有任何 MaterialEditor 編輯".into()) }
    Ok((written, cleared))
}

/// 一张卡上的一次贴上：解 KKEx → `paste` → 写回。
pub(super) fn apply(original: &[u8], outfit: usize, r: &J) -> Result<Vec<u8>, String> {
    let mut blocks = blocks_from_card(original)?;
    let mut v = decode(blocks.get("KKEx").ok_or("缺少模组资料")?)?;
    let data = section_data(&mut v)?;
    let from = mat_of(r.get("from").ok_or("缺少 from")?, outfit)?;
    let to = mat_of(r.get("to").ok_or("缺少 to")?, outfit)?;
    let kinds: Vec<String> = r["kinds"].as_array().map(|a| a.iter()
        .filter_map(|k| k.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    for k in &kinds { if !LISTS.iter().any(|(n, _)| n == k) { return Err(format!("{k} 不是 MaterialEditor 的清單")) } }
    paste(data, &from, &to, &kinds, r["overwrite"].as_bool() == Some(true))?;
    blocks.insert("KKEx".into(), encode(&v)?);
    write_blocks(original, blocks)
}

pub(super) fn copy_snapshot(blocks:&BTreeMap<String,Vec<u8>>,outfit:usize,material:&J)->Result<J,String>{
    let source=mat_of(material,outfit)?;
    let mut kkex=blocks.get("KKEx").map(|bytes|decode(bytes)).transpose()?.unwrap_or(Value::Nil);
    let data=section_data(&mut kkex).ok();
    let mut snapshot=Vec::new();
    let mut used=std::collections::BTreeSet::new();
    let mut count=0;
    if let Some(data)=data {
        for (list,has_property) in LISTS {
            let rows=read_rows(data,list)?.into_iter().filter(|row|{
                let (object,coordinate,slot,material,_)=identity(row,has_property);
                (object,coordinate,slot)==(source.0,source.1,source.2)
                    &&crate::card::me_mat_key(&material)==crate::card::me_mat_key(&source.3)
            }).collect::<Vec<_>>();
            if list=="MaterialTexturePropertyList" {
                used.extend(rows.iter().filter_map(|r|mget(r,"TexID").and_then(Value::as_i64)));
            }
            count+=rows.len();
            snapshot.push((list.into(),Value::Array(rows)));
        }
        let images=textures::packed_map(data,"TextureDictionary").into_iter().filter(|(id,_)|used.contains(id))
            .map(|(id,bytes)|(id.into(),Value::Binary(bytes))).collect();
        snapshot.push(("TextureDictionary".into(),Value::Map(images)));
    }
    Ok(json!({"valid":true,"count":count,"clipboard":if count>0{
        crate::studio_scene::base64(&encode(&Value::Map(snapshot))?)
    }else{String::new()}}))
}

pub(super) fn paste_snapshot(data:&mut Value,target:&Mat,edit:&J)->Result<(),String>{
    let bytes=crate::studio_scene::unbase64(text(edit,"clipboard")?).ok_or("材质剪贴板格式错误")?;
    let snapshot=decode(&bytes)?;
    let fields=edit["target_fields"].as_array().ok_or("缺少目标材质属性")?;
    let images=mget(&snapshot,"TextureDictionary").and_then(Value::as_map);
    let mut dictionary=textures::packed_map(data,"TextureDictionary");
    let mut updated=false;
    for (list,has_property) in LISTS {
        let Some(source)=mget(&snapshot,list).and_then(Value::as_array) else {continue;};
        let mut rows=read_rows(data,list)?;
        for entry in source {
            let property=identity(entry,has_property).4;
            let row_id=|row:&Value|{
                let (object,coordinate,slot,material,prop)=identity(row,has_property);
                (object,coordinate,slot)==(target.0,target.1,target.2)
                    &&crate::card::me_mat_key(&material)==crate::card::me_mat_key(&target.3)&&prop==property
            };
            let index=rows.iter().position(row_id);
            let mut row=if let Some(index)=index {rows[index].clone()} else {
                let mut row=retarget(&Value::Map(Vec::new()),target)?;
                if has_property {mset(&mut row,"Property",property.as_str().into())?;}
                row
            };
            let field=|kind| fields.iter().find(|v|v["kind"]==kind&&(!has_property||v["property"]==property));
            let mut changed=false;
            let specs:&[(&str,&str,&str)]=match list {
                "MaterialShaderList"=>&[("shader","ShaderName","ShaderNameOriginal"),("queue","RenderQueue","RenderQueueOriginal")],
                "MaterialFloatPropertyList"=>&[("float","Value","ValueOriginal")],
                "MaterialColorPropertyList"=>&[("color","Value","ValueOriginal")],
                "MaterialKeywordPropertyList"=>&[("keyword","Value","ValueOriginal")],
                _=>&[],
            };
            for &(kind,key,original) in specs {
                let Some(value)=mget(entry,key).filter(|v|!v.is_nil()&&v.as_str()!=Some("")) else {continue;};
                if field(kind).is_none()&&kind!="keyword" {continue;}
                let base=match kind {
                    "shader"=>field(kind).and_then(|f|f["original"].as_str()).map(Value::from),
                    "queue"=>field(kind).and_then(|f|f["original"].as_i64()).map(Value::from),
                    "keyword"=>Some(field(kind).and_then(|f|f["original"].as_bool()).unwrap_or(false).into()),
                    "float"=>field(kind).and_then(|f|f["original"].as_f64()).map(|n|Value::from((n as f32).to_string())),
                    "color"=>field(kind).and_then(|f|f["original"].as_array()).and_then(|a|a.iter()
                        .map(|v|v.as_f64().map(|n|Value::F32(n as f32))).collect::<Option<Vec<_>>>()).map(Value::Array),
                    _=>None,
                };
                let value=if mget(&row,original).or(base.as_ref())==Some(value) {Value::Nil} else {value.clone()};
                mset(&mut row,key,value)?;
                if mget(&row,original).is_none_or(Value::is_nil) {
                    if let Some(base)=base {mset(&mut row,original,base)?;}
                }
                changed=true;
            }
            if list=="MaterialTexturePropertyList"&&field("texture").is_some() {
                if let Some(id)=mget(entry,"TexID").and_then(Value::as_i64) {
                    let image=images.and_then(|m|m.iter().find(|(i,_)|i.as_i64()==Some(id)))
                        .and_then(|(_,v)|v.as_slice()).ok_or("剪贴板缺少贴图数据")?;
                    let id=match dictionary.iter().find(|(_,bytes)|bytes.as_slice()==image) {
                        Some((id,_))=>*id,
                        None=>{
                            let id=dictionary.iter().map(|(id,_)|*id).max().unwrap_or(0).checked_add(1).ok_or("贴图 ID 已满")?;
                            dictionary.push((id,image.to_vec()));id
                        }
                    };
                    mset(&mut row,"TexID",id.into())?;
                    mset(&mut row,"TexAnimationDef",Value::Nil)?;
                    changed=true;
                }
                for key in ["Offset","Scale"] {
                    if let Some(value)=mget(entry,key).filter(|v|!v.is_nil()) {mset(&mut row,key,value.clone())?;changed=true;}
                }
            }
            if !changed {continue;}
            updated=true;
            let keys:Vec<&str>=if list=="MaterialTexturePropertyList"{vec!["TexID","Offset","Scale"]}
                else{specs.iter().map(|(_,key,_)|*key).collect()};
            if keys.iter().all(|key|mget(&row,key).is_none_or(Value::is_nil)) {
                if let Some(index)=index {rows.remove(index);}
            } else if let Some(index)=index {rows[index]=row;}
            else {rows.push(row);}
        }
        write_rows(data,list,rows)?;
    }
    if !updated {return Err("所选材质没有可粘贴的属性".into());}
    if !dictionary.is_empty(){
        mset(data,"TextureDictionary",Value::Binary(encode(&Value::Map(dictionary.into_iter()
            .map(|(id,bytes)|(id.into(),Value::Binary(bytes))).collect()))?))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn clipboard_snapshot_remaps_images_and_keeps_destination_originals() {
        let source_id=(2,0,0,"Hair".to_string());
        let target=(2,1,1,"Hair".to_string());
        let source_row=|property|retarget(&Value::Map(vec![("Property".into(),Value::from(property))]),&source_id).unwrap();
        let mut shader=source_row("");
        mset(&mut shader,"RenderQueue",3001.into()).unwrap();
        let mut image=source_row("MainTex");
        mset(&mut image,"TexID",1.into()).unwrap();
        let mut from=section(vec![("MaterialShaderList",vec![shader]),("MaterialTexturePropertyList",vec![image])]);
        let dict=|bytes| Value::Binary(encode(&Value::Map(vec![(1.into(),Value::Binary(vec![bytes]))])).unwrap());
        mset(&mut from,"TextureDictionary",dict(9)).unwrap();
        let mut blocks=BTreeMap::new();
        blocks.insert("KKEx".into(),encode(&Value::Map(vec![("com.deathweasel.bepinex.materialeditor".into(),
            Value::Array(vec![1.into(),from]))])).unwrap());
        let clipboard=copy_snapshot(&blocks,0,&json!({"object":2,"coordinate":0,"slot":0,"material":"Hair"})).unwrap();
        assert_eq!(clipboard["count"],2);
        let mut to=section(vec![]);
        mset(&mut to,"TextureDictionary",dict(7)).unwrap();
        let edit=json!({"clipboard":clipboard["clipboard"],"target_fields":[
            {"kind":"queue","property":"Render queue","original":2411},
            {"kind":"texture","property":"MainTex"}]});
        paste_snapshot(&mut to,&target,&edit).unwrap();
        let queues=packed(&to,"MaterialShaderList");
        assert_eq!(identity(&queues[0],false),(2,1,1,"Hair".into(),String::new()));
        assert_eq!(mget(&queues[0],"RenderQueueOriginal").and_then(Value::as_i64),Some(2411));
        let textures=packed(&to,"MaterialTexturePropertyList");
        assert_eq!(mget(&textures[0],"TexID").and_then(Value::as_i64),Some(2));
        assert_eq!(textures::packed_map(&to,"TextureDictionary"),[(1,vec![7]),(2,vec![9])]);
    }

    /// 手搭一张 KKEx 的 MaterialEditor 区段：五张清单各自打包。
    fn section(lists: Vec<(&str, Vec<Value>)>) -> Value {
        Value::Map(lists.into_iter().map(|(n, rows)| {
            let mut b = Vec::new();
            rmpv::encode::write_value(&mut b, &Value::Array(rows)).expect("pack");
            (n.into(), Value::Binary(b))
        }).collect())
    }
    fn frow(mat: &str, prop: &str, value: &str) -> Value {
        Value::Map(vec![("ObjectType".into(), 1.into()), ("CoordinateIndex".into(), 0.into()),
            ("Slot".into(), 0.into()), ("MaterialName".into(), mat.into()),
            ("Property".into(), prop.into()), ("Value".into(), value.into()),
            ("ValueOriginal".into(), "0".into())])
    }
    fn fvalue(data: &Value, mat: &str, prop: &str) -> Option<String> {
        // **照读取端的方式取**：第一笔匹配的列（`card.rs` 现在是 first-wins）。
        packed(data, "MaterialFloatPropertyList").iter()
            .find(|r| { let i = identity(r, true); i.3 == mat && i.4 == prop })
            .and_then(|r| mget(r, "Value").and_then(|v| v.as_str().map(str::to_owned)))
    }
    fn count(data: &Value, mat: &str, prop: &str) -> usize {
        packed(data, "MaterialFloatPropertyList").iter()
            .filter(|r| { let i = identity(r, true); i.3 == mat && i.4 == prop }).count()
    }

    #[test]
    fn copying_accessory_rows_changes_only_the_selected_destination_slots() {
        let make=|outfit:i64,slot:i64,value:&str|{
            let mut row=frow("clip","Power",value);
            mset(&mut row,"ObjectType",2.into()).unwrap();
            mset(&mut row,"CoordinateIndex",outfit.into()).unwrap();
            mset(&mut row,"Slot",slot.into()).unwrap();
            row
        };
        let source=make(0,3,"7");
        let destination=make(1,3,"1");
        let destination_empty_source=make(1,4,"2");
        let untouched=make(1,5,"9");
        let cloth=frow("shirt","Power","4");
        let list="MaterialFloatPropertyList";
        let mut plugin=section(vec![(list,vec![source.clone(),destination,destination_empty_source,untouched.clone(),cloth.clone()])]);
        mset(&mut plugin,"TextureDictionary",Value::Binary(vec![1,2,3])).unwrap();
        let mut kkex=Value::Map(vec![("com.deathweasel.bepinex.materialeditor".into(),Value::Array(vec![1.into(),plugin]))]);
        replace_accessory_slots(&mut kkex,1,&[(0,3,3),(0,4,4)]).unwrap();
        let plugin=section_data(&mut kkex).unwrap();
        assert_eq!(packed(plugin,list),vec![source,untouched,cloth,make(1,3,"7")]);
        assert_eq!(mget(plugin,"TextureDictionary"),Some(&Value::Binary(vec![1,2,3])));
    }

    /// **贴上是就地 upsert，不是附加一列。**
    ///
    /// 这道门钉的是协调者点的那个陷阱（2026-12-11）：读取端现在是 first-wins
    /// ⇒ 把新值**附加到後面**的写法，原作与我们都只会读到**旧值** ⇒ **贴上等于什么都没发生**，
    /// 而「贴上之後存在一列带新值」那种守门**会绿**（那一列真的在，只是没人读）。
    /// 所以这里断言两件：**第一笔匹配的列带新值**，而且**同五元组的列数不变**。
    #[test]
    fn pasting_upserts_in_place_so_the_row_that_is_read_is_the_one_that_changed() {
        let mut data = section(vec![("MaterialFloatPropertyList", vec![
            frow("src", "ShadowExtend", "1"),      // 来源
            frow("dst", "ShadowExtend", "0.66"),   // 目的：同属性，旧值
            frow("dst", "RimPower", "3"),          // 目的：来源没提到的属性
        ])]);
        let from = (1i64, 0i64, 0i64, "src".to_string());
        let to = (1i64, 0i64, 0i64, "dst".to_string());
        let (written, cleared) = paste(&mut data, &from, &to, &[], false).expect("贴上");
        assert_eq!((written, cleared), (1, 0), "只有一列要贴，而且不覆盖时不清任何列");

        // ① 读取端看得到的那一列（第一笔）带的是**新值**。
        assert_eq!(fvalue(&data, "dst", "ShadowExtend").as_deref(), Some("1"),
            "第一笔匹配的列还是旧值 ⇒ 贴上是写到没人读的地方了");
        // ② 没有多出一笔（附加的写法会让这里变 2）。
        assert_eq!(count(&data, "dst", "ShadowExtend"), 1, "同五元组多出一列 ⇒ 不是就地 upsert");
        // ③ 原作行为：来源没提到的属性**留着**（`MaterialPasteEdits` 不先清）。
        assert_eq!(fvalue(&data, "dst", "RimPower").as_deref(), Some("3"),
            "不覆盖时不该动来源没提到的列");
        // ④ 来源自己不受影响。
        assert_eq!(fvalue(&data, "src", "ShadowExtend").as_deref(), Some("1"));

        // ⑤ `overwrite`（**我们的选择**，不是原作）：来源没提到的那一列要被清掉。
        let mut data = section(vec![("MaterialFloatPropertyList", vec![
            frow("src", "ShadowExtend", "1"), frow("dst", "ShadowExtend", "0.66"), frow("dst", "RimPower", "3"),
        ])]);
        let (written, cleared) = paste(&mut data, &from, &to, &[], true).expect("覆盖贴上");
        assert_eq!((written, cleared), (1, 1), "覆盖要清掉来源没提到的那一列");
        assert_eq!(fvalue(&data, "dst", "RimPower"), None, "覆盖之后它应该不在了");
        assert_eq!(fvalue(&data, "dst", "ShadowExtend").as_deref(), Some("1"));

        // ⑥ 同一个材质拒绝；来源没有任何编辑也拒绝。
        assert!(paste(&mut data, &to, &to, &[], false).is_err());
        let mut empty = section(vec![("MaterialFloatPropertyList", vec![frow("dst", "X", "1")])]);
        assert!(paste(&mut empty, &from, &to, &[], false).is_err(), "来源没有编辑却说成功了");
    }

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
