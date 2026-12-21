//! The KK/KKS Maker's native and plugin character load switches.
use super::{blocks_from_card, decode, encode, set, text, write_blocks, J};
use crate::card::map_get;
use crate::gamefs::GamePath as _;
use crate::okclothes::{merge_character_plugins, plugin_data, set_plugin};
use rmpv::Value;
use serde_json::json;
use std::{collections::HashSet, fs, io::Cursor, path::Path};

const FACE: u16 = 1;
const BODY: u16 = 2;
const HAIR: u16 = 4;
const PARAMETER: u16 = 8;
const OUTFITS: u16 = 16;
const FACE_BONES: u16 = 32;
const BODY_BONES: u16 = 64;
const SKIN_OVERLAYS: u16 = 128;
const CLOTHES_OVERLAYS: u16 = 256;
const NATIVE: u16 = FACE | BODY | HAIR | PARAMETER | OUTFITS;
const ALL: u16 = NATIVE | FACE_BONES | BODY_BONES | SKIN_OVERLAYS | CLOTHES_OVERLAYS;
const CUSTOM: [&str; 3] = ["face", "body", "hair"];
const ABMX: &str = "KKABMPlugin.ABMData";

fn sized_bytes(bytes: &[u8]) -> Result<(&[u8], &[u8]), String> {
    let length = u32::from_le_bytes(bytes.get(..4).ok_or("截断的数据长度")?.try_into().unwrap()) as usize;
    let end = length.checked_add(4).filter(|end| *end <= bytes.len()).ok_or("截断的数据块")?;
    Ok((&bytes[4..end], &bytes[end..]))
}

fn read_custom(mut bytes: &[u8]) -> Result<[Vec<u8>; 3], String> {
    if let Ok(value @ Value::Map(_)) = decode(bytes) {
        return Ok([
            encode(map_get(&value, "face").ok_or("缺少脸部数据")?)?,
            encode(map_get(&value, "body").ok_or("缺少身体数据")?)?,
            encode(map_get(&value, "hair").ok_or("缺少头发数据")?)?,
        ]);
    }
    let mut result = [Vec::new(), Vec::new(), Vec::new()];
    for part in &mut result {
        let (section, remaining) = sized_bytes(bytes)?;
        *part = section.to_vec();
        bytes = remaining;
    }
    Ok(result)
}

fn patch_custom(target: &[u8], source: &[u8], mask: u16) -> Result<Vec<u8>, String> {
    let source = read_custom(source)?;
    if let Ok(mut value @ Value::Map(_)) = decode(target) {
        for (index, name) in CUSTOM.into_iter().enumerate() {
            if mask & (1 << index) != 0 { set(&mut value, name, decode(&source[index])?)?; }
        }
        return encode(&value);
    }
    let mut remaining = target;
    let mut output = Vec::new();
    for (index, source_part) in source.iter().enumerate() {
        let (target_part, tail) = sized_bytes(remaining)?;
        let part = if mask & (1 << index) != 0 { source_part } else { target_part };
        output.extend_from_slice(&(part.len() as u32).to_le_bytes());
        output.extend_from_slice(part);
        remaining = tail;
    }
    output.extend_from_slice(remaining);
    Ok(output)
}

// Bytes between the two .NET header strings and the native block directory.
fn avatar_range(card: &[u8]) -> Result<std::ops::Range<usize>, String> {
    let trailer = crate::portable::png_snapshot(card)?.0 + 12;
    let mut reader = Cursor::new(&card[trailer..]);
    crate::card::read_i32_le(&mut reader)?;
    crate::card::read_dotnet_string(&mut reader)?;
    crate::card::read_dotnet_string(&mut reader)?;
    let start = trailer + reader.position() as usize;
    let (avatar, _) = sized_bytes(&card[start..])?;
    Ok(start..start + 4 + avatar.len())
}

fn bone_rows(plugins: &Value) -> Result<Vec<Value>, String> {
    let Some((version, value)) = plugin_data(plugins,ABMX).and_then(|(v,data)| map_get(data,"boneData").map(|bone|(v,bone)))
        else { return Ok(Vec::new()); };
    if version.as_i64()==Some(1) {
        let legacy=value.as_str().ok_or("ABMX 旧版骨骼记录无效")?;
        let mut groups=std::collections::BTreeMap::<&str,Vec<(&str,Value)>>::new();
        for row in legacy.split_whitespace() {
            let fields:Vec<_>=row.split(',').collect();
            let [_,name,_,x,y,z,rest @ ..]=fields.as_slice() else { continue; };
            let (Ok(x),Ok(y),Ok(z),Ok(length))=(x.parse::<f32>(),y.parse::<f32>(),z.parse::<f32>(),rest.first().unwrap_or(&"1").parse::<f32>())
                else { continue; };
            let mut trimmed=*name;
            if trimmed.as_bytes().get(trimmed.len().saturating_sub(3)..).is_some_and(|end|end.starts_with(b"__")) {
                trimmed=&trimmed[..trimmed.len()-3];
            }
            groups.entry(trimmed).or_default().push((name,Value::Array(vec![
                Value::Array(vec![x.into(),y.into(),z.into()]),length.into(),
            ])));
        }
        return Ok(groups.into_iter().map(|(name,mut entries)|{
            entries.sort_by_key(|(coordinate,_)| *coordinate);
            let keep=if entries.len()>=7 { 7 } else { 1 };
            let discard=entries.len()-keep;
            let values=entries.into_iter().skip(discard).map(|(_,row)|row).collect();
            Value::Array(vec![name.into(),Value::Array(values),0.into()])
        }).collect());
    }
    let raw=value.as_slice().ok_or("ABMX 骨骼记录无效")?;
    let decoded=match decode(raw)? {
        Value::Ext(99,payload) => {
            let mut reader=Cursor::new(&payload);
            let length=rmpv::decode::read_value(&mut reader).ok().and_then(|v|v.as_u64())
                .filter(|len| *len<=64*1024*1024).ok_or("ABMX 长度无效")? as usize;
            let bytes=lz4_flex::block::decompress(&payload[reader.position() as usize..],length).map_err(|e|e.to_string())?;
            decode(&bytes)?
        }
        value => value,
    };
    match decoded {
        Value::Array(rows) => Ok(rows),
        _ => Err("ABMX 骨骼记录无效".into()),
    }
}

fn bone_field(row: &Value, index: usize) -> Option<&Value> {
    if let Some(fields)=row.as_array() { return fields.get(index); }
    row.as_map()?.iter().find(|(key,_)|key.as_u64()==Some(index as u64)).map(|(_,value)|value)
}

fn abmx_selected(row: &Value, mask: u16, head: &HashSet<String>, body: &HashSet<String>) -> bool {
    let location=bone_field(row,2).and_then(Value::as_i64).unwrap_or(0);
    if mask & (FACE_BONES|BODY_BONES|OUTFITS)==FACE_BONES|BODY_BONES|OUTFITS { return true; }
    if location>=10 { return mask & OUTFITS != 0; }
    if !matches!(location,0|1) { return false; }
    if mask & (FACE_BONES|BODY_BONES)==FACE_BONES|BODY_BONES { return true; }
    let Some(name)=bone_field(row,0).and_then(Value::as_str) else { return false; };
    if head.contains(name) { mask & FACE_BONES != 0 } else { mask & BODY_BONES != 0 && body.contains(name) }
}

fn bone_names(root: &Path, card: &Path) -> Result<(HashSet<String>,HashSet<String>),String> {
    let session = crate::session::open(&crate::oklib::root_for_card(root,Some(card)),Some(card),0)?;
    let names = |skeleton: Option<&crate::pose::Skeleton>| {
        skeleton.into_iter().flat_map(|s| s.names.iter().chain(s.tfs.values().map(|tf|&tf.name))).cloned().collect()
    };
    Ok((names(session.head_full_posed.as_ref().or(session.head_skel.as_ref())),names(session.body_skel.as_ref())))
}

fn merge_abmx(root: &Path, target_path: &Path, source_path: &Path, mask: u16, target: &mut Value, source: &Value) -> Result<(),String> {
    if mask & (FACE_BONES|BODY_BONES|OUTFITS)==0 { return Ok(()); }
    let target_rows = bone_rows(target)?;
    let source_rows = bone_rows(source)?;
    if target_rows.is_empty() && source_rows.is_empty() { return Ok(()); }
    let split = (mask & FACE_BONES != 0) != (mask & BODY_BONES != 0);
    let (head, body) = if split {
        // Maker classifies against the result's head and body, which can come from different inputs.
        let (head, _) = bone_names(root,if mask & FACE != 0 {source_path}else{target_path})?;
        let (_, body) = bone_names(root,if mask & BODY != 0 {source_path}else{target_path})?;
        (head,body)
    } else { (HashSet::new(),HashSet::new()) };
    let take = |row: &Value| abmx_selected(row,mask,&head,&body);
    let rows = target_rows.into_iter().filter(|row|!take(row)).chain(source_rows.into_iter().filter(take)).collect();
    let bytes = encode(&Value::Array(rows))?;
    let mut payload = encode(&Value::from(bytes.len() as u64))?;
    payload.extend(lz4_flex::block::compress(&bytes));
    let mut data = plugin_data(target,ABMX).or_else(||plugin_data(source,ABMX))
        .map(|(_,d)|d.clone()).unwrap_or(Value::Map(Vec::new()));
    set(&mut data,"boneData",Value::Binary(encode(&Value::Ext(99,payload))?))?;
    set_plugin(target,ABMX,2.into(),data);
    Ok(())
}

fn patch(root: &Path, target_path: &Path, source_path: &Path, target: &[u8], source: &[u8], mask: u16) -> Result<Vec<u8>,String> {
    if !(1..=ALL).contains(&mask) { return Err("请至少勾选一个人物部位".into()); }
    let marker = crate::card::card_marker(target).ok_or("目标人物卡无效")?;
    if crate::card::card_marker(source).as_deref()!=Some(&marker) { return Err("请选择同一游戏版本的人物卡".into()); }
    let mut target_blocks = blocks_from_card(target)?;
    let source_blocks = blocks_from_card(source)?;
    let parameter = |blocks: &std::collections::BTreeMap<String,Vec<u8>>| decode(blocks.get("Parameter").ok_or("人物参数缺失")?);
    let mut target_parameter=parameter(&target_blocks)?;
    let source_parameter=parameter(&source_blocks)?;
    if map_get(&target_parameter,"sex").and_then(Value::as_i64)!=map_get(&source_parameter,"sex").and_then(Value::as_i64) {
        return Err("请选择相同性别的人物卡".into());
    }
    if mask & (FACE|BODY|HAIR) != 0 {
        let target_custom=target_blocks.get_mut("Custom").ok_or("目标外观缺失")?;
        *target_custom=patch_custom(target_custom,source_blocks.get("Custom").ok_or("来源外观缺失")?,mask)?;
    }
    if mask & PARAMETER != 0 {
        for key in ["version","sex","exType","lastname","firstname","nickname","personality","bloodType","birthMonth",
            "birthDay","clubActivities","voiceRate","awnser","weakPoint","denial","attribute","aggressive","diligence","kindness","interest"] {
            if let Some(value)=map_get(&source_parameter,key) { set(&mut target_parameter,key,value.clone())?; }
        }
        set(&mut target_parameter,"callType",(-1).into())?;
        target_blocks.insert("Parameter".into(),encode(&target_parameter)?);
    }
    if mask & OUTFITS != 0 {
        let coordinates=source_blocks.get("Coordinate").ok_or("来源配装缺失")?.clone();
        target_blocks.insert("Coordinate".into(),coordinates);
    }
    let kks = marker.contains("KoiKatuCharaSun");
    if kks && mask & NATIVE == NATIVE {
        if let Some(raw)=source_blocks.get("About") {
            let source_about=decode(raw)?;
            let mut about=target_blocks.get("About").map(|raw|decode(raw)).transpose()?.unwrap_or(Value::Map(Vec::new()));
            for key in ["userID","dataID"] {
                if let Some(value)=map_get(&source_about,key) { set(&mut about,key,value.clone())?; }
            }
            target_blocks.insert("About".into(),encode(&about)?);
        }
    }
    let mut target_plugins=target_blocks.get("KKEx").map(|raw|decode(raw)).transpose()?.unwrap_or(Value::Map(Vec::new()));
    let source_plugins=source_blocks.get("KKEx").map(|raw|decode(raw)).transpose()?.unwrap_or(Value::Map(Vec::new()));
    merge_character_plugins(&source_plugins,&mut target_plugins,(mask & NATIVE) as u8,
        mask & SKIN_OVERLAYS != 0,mask & CLOTHES_OVERLAYS != 0);
    merge_abmx(root,target_path,source_path,mask,&mut target_plugins,&source_plugins)?;
    if target_blocks.contains_key("KKEx") || target_plugins.as_map().is_some_and(|rows| !rows.is_empty()) {
        target_blocks.insert("KKEx".into(),encode(&target_plugins)?);
    }
    let mut output=write_blocks(target,target_blocks)?;
    if kks && mask & NATIVE != 0 {
        let avatar=avatar_range(&output)?;
        output.splice(avatar,source[avatar_range(source)?].iter().copied());
        output=crate::breed::repicture(&output,source)?;
    }
    if mask & HAIR != 0 {
        let kind=crate::hair_dye::CHUNK;
        output=crate::cardbake::strip_kinds(&output,&[kind]).into_owned();
        if let Some(dye)=crate::oklib::png_chunk(source,kind) { output=crate::cardbake::with_chunk(&output,kind,dye)?; }
    }
    Ok(output)
}

pub(super) fn request(root: &Path, request: &J) -> Result<J,String> {
    let target=Path::new(text(request,"card")?);
    let source=Path::new(text(request,"source")?);
    let output=Path::new(text(request,"output")?);
    let mask=request["parts"].as_u64().filter(|value|(1..=u64::from(ALL)).contains(value)).ok_or("请至少勾选一个人物部位")? as u16;
    if output.ok_exists() { return Err("人物载入的工作卡已存在".into()); }
    let read=|path:&Path| crate::gamefs::read(path).map_err(|e|e.to_string());
    let mut target_bytes=read(target)?;
    let mut source_bytes=read(source)?;
    let legacy=|bytes:&[u8]| crate::portable::png_snapshot(bytes).is_ok_and(|(_,snapshot)|snapshot.is_some());
    let ok=|bytes:&[u8]|crate::oklib::png_has_chunk(bytes,crate::oklib::CARD_CHUNK);
    let takes_resources=mask & (FACE|BODY|HAIR|OUTFITS)!=0;
    let changes_preview=mask & !PARAMETER!=0;
    let independent=ok(&target_bytes)||legacy(&target_bytes)||(takes_resources&&(ok(&source_bytes)||legacy(&source_bytes)));
    let reseal=independent&&(changes_preview||!ok(&target_bytes));
    let library=if reseal { Some(crate::oklib::configured_library().ok_or("人物载入需要 OK 基础资源库")?) } else { None };
    if let Some(lib)=&library {
        if !ok(&target_bytes) { target_bytes=crate::oklib::remake_ok_card(lib,root,target)?.2; }
        if takes_resources&&!ok(&source_bytes) { source_bytes=crate::oklib::remake_ok_card(lib,root,source)?.2; }
    }
    let mut bytes=patch(root,target,source,&target_bytes,&source_bytes,mask)?;
    if let Some(lib)=library {
        if let Some(pack)=crate::oklib::png_chunk(&source_bytes,crate::oklib::PACK_CHUNK).filter(|_|takes_resources) {
            bytes=crate::oklib::merge_card_pack(&bytes,pack)?;
        }
        if let Some(answers)=crate::oklib::png_chunk(&source_bytes,crate::tree_answers::CHUNK).filter(|_|takes_resources) {
            bytes=crate::tree_answers::merge(&bytes,answers)?;
        }
        let (sealed,_,report)=crate::oklib::seal_card_adding_answers_reporting(&lib,&bytes)?;
        let (digest,parts)=report.digest.ok_or("人物工作卡没有通过封装回读")?;
        bytes=crate::oklib::ok_card_with_answers(&sealed,&report.models,&digest,parts)?;
    }
    let temporary=output.with_extension("loading.tmp");
    fs::write(&temporary,&bytes).map_err(|e|e.to_string())?;
    if let Err(error)=fs::rename(&temporary,output) {
        let _=fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    Ok(json!({"valid":true,"output":output,"parts":mask,"independent":independent}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maker_character_selects_custom_sections_without_rewriting_the_others() {
        let custom=|start:u8| (start..start+3).flat_map(|n|[1,0,0,0,n]).collect::<Vec<_>>();
        let target=custom(1);
        let source=custom(4);
        for (mask, expected) in [
            (FACE,[4,2,3]), (BODY,[1,5,3]), (HAIR,[1,2,6]),
            (FACE|HAIR,[4,2,6]), (ALL,[4,5,6]), (FACE_BONES|BODY_BONES,[1,2,3]),
        ] {
            let bytes=patch_custom(&target,&source,mask).unwrap();
            assert_eq!(read_custom(&bytes).unwrap().map(|part|part[0]),expected);
        }
        assert!(patch_custom(&target,&source[..2],FACE).is_err());
    }

    #[test]
    fn maker_character_selects_bone_groups_independently() {
        let head=HashSet::from(["leftEar".into(),"rightEar".into()]);
        let body=HashSet::from(["hips".into(),"leftEar".into(),"rightEar".into()]);
        let row=|name:&str,location:i32| Value::Array(vec![name.into(),Value::Nil,location.into()]);
        let rows=[row("leftEar",0),row("rightEar",1),row("hips",1),row("rightEar",10),row("unknown",2)];
        for (mask,expected) in [
            (FACE,[false,false,false,false,false]),
            (FACE_BONES,[true,true,false,false,false]),
            (BODY_BONES,[false,false,true,false,false]),
            (OUTFITS,[false,false,false,true,false]),
            (FACE_BONES|BODY_BONES,[true,true,true,false,false]),
        ] {
            assert_eq!(rows.each_ref().map(|bone|abmx_selected(bone,mask,&head,&body)),expected);
        }
    }

    #[test]
    fn maker_character_loads_overlay_sections_only_when_requested() {
        let data=|value:i32| Value::Map(vec![("fixture".into(),value.into())]);
        let mut target=Value::Map(Vec::new());
        let mut source=Value::Map(Vec::new());
        for (name,version) in [("KSOX",2),("KCOX",1)] {
            set_plugin(&mut target,name,version.into(),data(11));
            set_plugin(&mut source,name,version.into(),data(22));
        }
        let initial=target.clone();
        merge_character_plugins(&source,&mut target,(FACE|BODY|OUTFITS) as u8,false,false);
        assert_eq!(target,initial);
        merge_character_plugins(&source,&mut target,0,true,false);
        assert_eq!(map_get(&target,"KSOX"),map_get(&source,"KSOX"));
        assert_eq!(map_get(&target,"KCOX"),map_get(&initial,"KCOX"));
        merge_character_plugins(&source,&mut target,0,false,true);
        assert_eq!(target,source);
        merge_character_plugins(&Value::Map(Vec::new()),&mut target,0,true,false);
        assert!(map_get(&target,"KSOX").is_none());
        assert_eq!(map_get(&target,"KCOX"),map_get(&source,"KCOX"));
    }

    #[test]
    fn maker_character_material_records_keep_other_objects_and_remap_animation_textures() {
        let plugin="com.deathweasel.bepinex.materialeditor";
        let animator=|id:i32| Value::Map(vec![("parentTexID".into(),id.into()),
            ("frames".into(),Value::Array(vec![Value::Map(vec![("texID".into(),(id+1).into())])]))]);
        let make=|object:i32, pixels:u8| {
            let row=Value::Map(vec![("ObjectType".into(),object.into()),("TexID".into(),1.into()),
                ("TexAnimationDef".into(),animator(1))]);
            let dictionary=Value::Map(vec![(1.into(),Value::Binary(vec![pixels])),(2.into(),Value::Binary(vec![pixels+1]))]);
            Value::Map(vec![(plugin.into(),Value::Array(vec![1.into(),Value::Map(vec![
                ("TextureDictionary".into(),Value::Binary(encode(&dictionary).unwrap())),
                ("MaterialTexturePropertyList".into(),Value::Binary(encode(&Value::Array(vec![row])).unwrap())),
            ])]))])
        };
        let mut target=make(3,10);
        merge_character_plugins(&make(4,20),&mut target,FACE as u8,false,false);
        let (_, data)=plugin_data(&target,plugin).unwrap();
        let rows=decode(map_get(data,"MaterialTexturePropertyList").unwrap().as_slice().unwrap()).unwrap();
        let rows=rows.as_array().unwrap();
        assert_eq!(map_get(&rows[0],"ObjectType").and_then(Value::as_i64),Some(3));
        let copied=&rows[1];
        assert_eq!(map_get(copied,"TexID").and_then(Value::as_i64),Some(3));
        assert_eq!(map_get(copied,"TexAnimationDef"),Some(&animator(3)));
        let dictionary=decode(map_get(data,"TextureDictionary").unwrap().as_slice().unwrap()).unwrap();
        assert_eq!(dictionary.as_map().unwrap().len(),4);
    }
}
