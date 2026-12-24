//! Maker material identities derived from the current character's decoded render parts.
use super::*;
use super::textures::{mget,mset,packed,section_data};

const PLUGIN:&str="com.deathweasel.bepinex.materialeditor";
pub(super) fn read_rows(data: &Value, list: &str) -> Result<Vec<Value>, String> {
    let Some(raw) = mget(data, list).filter(|v| !v.is_nil()) else { return Ok(Vec::new()); };
    match decode(raw.as_slice().ok_or("已有材质覆写格式错误")?)? {
        Value::Array(mut rows) => {
            if list == "MaterialColorPropertyList" { rows.iter_mut().for_each(super::textures::colour_keys); }
            Ok(rows)
        }
        _ => Err("已有材质覆写不是数组".into()),
    }
}

pub(super) fn write_rows(data: &mut Value, list: &str, rows: Vec<Value>) -> Result<(), String> {
    mset(data, list, Value::Binary(encode(&Value::Array(rows))?))
}

fn same_name(a: &str, b: &str) -> bool {
    crate::card::me_mat_key(a) == crate::card::me_mat_key(b)
}

#[derive(Clone)]
struct ShaderProperty {
    name: String,
    kind: &'static str,
    category: String,
    hidden: bool,
    range: Option<[f64; 2]>,
}

fn shader_properties(node: roxmltree::Node<'_, '_>, sort_categories: bool) -> Vec<ShaderProperty> {
    let mut properties: Vec<ShaderProperty> = Vec::new();
    for property in node.children().filter(|n| n.has_tag_name("Property")) {
        let Some(name)=property.attribute("Name") else { continue; };
        let kind=match property.attribute("Type") {
            Some("Texture")=>"texture",Some("Color")=>"color",Some("Float")=>"float",Some("Keyword")=>"keyword",
            _=>continue,
        };
        let category=property.attribute("Category").filter(|v|sort_categories&&!v.is_empty()).unwrap_or("Uncategorized");
        let mut chars=category.chars();
        let category=chars.next().into_iter().flat_map(char::to_uppercase).chain(chars).collect();
        let range=property.attribute("Range").and_then(|v| {
            let (low,high)=v.split_once(',')?;
            let (low,high)=(low.trim().parse::<f64>().ok()?,high.trim().parse::<f64>().ok()?);
            (low.is_finite()&&high.is_finite()&&low<high).then_some([low,high])
        });
        let field=ShaderProperty{name:name.into(),kind,category,
            hidden:property.attribute("Hidden").is_some_and(|v|v.eq_ignore_ascii_case("true")),range};
        if let Some(previous)=properties.iter_mut().find(|p|p.name==name) {*previous=field;}
        else {properties.push(field);}
    }
    properties
}

fn register_shader_properties(xml:&str,sort_categories:bool,only_defaults:bool,
    declarations:&mut BTreeMap<String,Vec<ShaderProperty>>,defaults:&mut Vec<ShaderProperty>){
    let Ok(document)=roxmltree::Document::parse(xml) else {return;};
    for shader in document.descendants().filter(|node|node.has_tag_name("Shader")) {
        let Some(name)=shader.attribute("Name") else {continue;};
        let properties=shader_properties(shader,sort_categories);
        for property in &properties {
            if let Some(existing)=defaults.iter_mut().find(|p|p.name==property.name){*existing=property.clone();}
            else{defaults.push(property.clone());}
        }
        if !only_defaults&&name!="default" {declarations.insert(name.into(),properties);}
    }
}

fn embedded_shader_xml(assembly:&[u8])->Option<&str>{
    // Managed embedded resources are length-prefixed. The plugin's XML is
    // UTF-8 and starts at the MaterialEditor element in both installations.
    const START:&[u8]=b"<MaterialEditor>";
    assembly.windows(START.len()).enumerate().filter(|(_,window)|*window==START).find_map(|(offset,_)|{
        let length=u32::from_le_bytes(assembly.get(offset.checked_sub(4)?..offset)?.try_into().ok()?) as usize;
        let xml=std::str::from_utf8(assembly.get(offset..offset.checked_add(length)?)?).ok()?;
        let document=roxmltree::Document::parse(xml).ok()?;
        document.root_element().has_tag_name("MaterialEditor").then_some(xml)
    })
}

fn organize_fields(fields:&mut Vec<J>, properties:&[ShaderProperty], sort_type:bool, sort_name:bool) {
    let mut categories:Vec<(String,Vec<&ShaderProperty>)>=Vec::new();
    for property in properties.iter().filter(|field|!field.hidden) {
        if let Some((_, group))=categories.iter_mut().find(|(category,_)|category==&property.category) {group.push(property);}
        else {categories.push((property.category.clone(),vec![property]));}
    }
    categories.sort_by_key(|(category,_)|category=="Uncategorized");
    let multiple=categories.len()>1;
    let mut ordered=Vec::new();
    for (category,mut properties) in categories {
        properties.sort_by(|a,b|{
            let order=|kind| match kind{"texture"=>0,"color"=>1,"float"=>2,_=>3};
            (if sort_type{order(a.kind).cmp(&order(b.kind))}else{std::cmp::Ordering::Equal})
                .then_with(||if sort_name {a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())}else{std::cmp::Ordering::Equal})
        });
        let start=ordered.len();
        for property in properties {
            if let Some(field)=fields.iter().find(|v|v["kind"]==property.kind
                &&v["property"].as_str().is_some_and(|n|n.eq_ignore_ascii_case(&property.name))) {
                let mut field=field.clone();
                field["property"]=json!(property.name);
                if let Some(range)=property.range {field["range"]=json!(range);}
                ordered.push(field);
            }
        }
        if ordered.len()>start && (multiple || category!="Uncategorized") {
            ordered.insert(start,json!({"kind":"category","property":category}));
        }
    }
    fields.retain(|v|!matches!(v["kind"].as_str(),Some("float"|"color"|"keyword"|"texture")));
    fields.extend(ordered);
}

pub(super) fn catalog(root:&Path,card:&Path,outfit:usize,blocks:&BTreeMap<String,Vec<u8>>)->Result<J,String>{
    let mut kkex=blocks.get("KKEx").map(|b|decode(b)).transpose()?.unwrap_or(Value::Nil);
    let data=section_data(&mut kkex).ok();
    let get=|name|data.as_deref().map(|data|packed(data,name)).unwrap_or_default();
    let shaders=get("MaterialShaderList");
    let renderers=get("RendererPropertyList");
    let floats=get("MaterialFloatPropertyList");
    let colors=get("MaterialColorPropertyList");
    let keywords=get("MaterialKeywordPropertyList");
    let pictures=get("MaterialTexturePropertyList");
    let renames=get("MaterialNamePropertyList");
    let copies=get("MaterialCopyList");
    let outfit_index=outfit as i32;
    let game=crate::oklib::root_for_card(root,Some(card));
    let installation=if game.as_os_str().is_empty(){root}else{&game};
    let plugin_dir=crate::accessories::me_shader_default_list(installation)
        .or_else(||crate::accessories::me_shader_default_list(root)).map(|(dir,_)|dir);
    let configuration=fs::read_to_string(installation.join("BepInEx/config/com.deathweasel.bepinex.materialeditor.cfg")).unwrap_or_default();
    let sort=|option|configuration.lines().filter_map(|line|line.split_once('=')).find(|(key,_)|key.trim()==option)
        .is_none_or(|(_,val)| !val.trim().eq_ignore_ascii_case("false"));
    let sort_categories=sort("Sort Properties by Category");
    let sort_type=sort("Sort Properties by Type");
    let sort_name=sort("Sort Properties by Name");
    let mut declarations = BTreeMap::<String,Vec<ShaderProperty>>::new();
    let mut defaults = Vec::new();
    if let Some(dir)=plugin_dir {
        for file in ["MaterialEditorAPI.Resources.default.xml","KK_Plugins.Resources.default.xml"] {
            if let Ok(xml)=fs::read_to_string(dir.join(file)) {
                register_shader_properties(&xml,sort_categories,file.starts_with("MaterialEditorAPI"),&mut declarations,&mut defaults);
            }
        }
    } else if !installation.as_os_str().is_empty(){
        let version=if crate::is_kk_installation(installation){"KK"}else{"KKS"};
        let plugins=installation.join("BepInEx/plugins");
        let filename=format!("{version}_MaterialEditor.dll");
        for dll in [plugins.join(format!("{version}_Plugins")).join(&filename),plugins.join(filename)]{
            if let Some(bytes)=fs::read(dll).ok() {
                if let Some(xml)=embedded_shader_xml(&bytes) {
                    register_shader_properties(xml,sort_categories,false,&mut declarations,&mut defaults);
                    break;
                }
            }
        }
    }
    if !installation.as_os_str().is_empty() {
        for section in installed_shader_sections(installation) {
            register_shader_properties(&format!("<MaterialEditor>{section}</MaterialEditor>"),sort_categories,false,&mut declarations,&mut defaults);
        }
    }
    let session=crate::material_editor::with_maker_renderer_defaults(||{
        if let Some(result)=crate::oklib::open_original_card(root,card,outfit_index){return result;}
        let game=crate::oklib::root_for_card(root,Some(card));
        if game.as_os_str().is_empty(){crate::portable::load_outfit(card,outfit_index)}
        else{crate::session::open(&game,Some(card),outfit_index)}
    })?;
    let mut parts=BTreeMap::new();
    let mut seen_renderers=std::collections::BTreeSet::new();
    for part in &session.parts{
        let Some(object)=crate::material_editor::me_object_type(&part.role).map(i64::from) else{continue};
        let Some(slot)=crate::material_editor::me_slot(&part.role,part.source_property.as_deref()).map(i64::from) else{continue};
        let scope=match object{1=>"clothes",2=>"accessory",3=>"hair",4 if part.role=="body"=>"body",4=>"face",_=>continue};
        let coordinate=i64::from(crate::material_editor::me_coordinate(object as i32,outfit_index));
        let same_object=|v:&Value|{
            let (kind,coord,index,_,_)=material_ops::identity(v,false);
            kind==object&&coord==coordinate&&index==slot
        };
        let Some(material)=part.source_material.as_ref().filter(|m|!m.name.is_empty()) else{continue};
        let rename=renames.iter().filter(|v|same_object(v)).find(|v|
            mget(v,"Value").and_then(Value::as_str).is_some_and(|n|same_name(n,&material.name)));
        let copy=copies.iter().find(|v|{
            let (kind,coord,index,_,_)=material_ops::identity(v,false);
            kind==object&&index==slot&&(!matches!(object,1|2)||coord==coordinate)
                &&mget(v,"MaterialCopyName").and_then(Value::as_str).is_some_and(|n|same_name(n,&material.name))
        });
        let mut aliases=if scope=="face"&&rename.is_none()&&copy.is_none(){crate::material_editor::me_face_mat_names(&part.name)}else{Vec::new()};
        aliases.push(material.name.clone());
        let alias_matches=|name:&str|aliases.iter().any(|n|crate::card::me_mat_key(n)==crate::card::me_mat_key(name));
        let stored=shaders.iter().chain(&floats).chain(&colors).chain(&keywords).filter(|v|same_object(v)).find_map(|v|{
            let (_,_,_,name,_)=material_ops::identity(v,false);
            alias_matches(&name).then_some(name)
        });
        let name=copy.and_then(|v|mget(v,"MaterialCopyName")).and_then(Value::as_str)
            .map(str::to_owned).or(stored).unwrap_or_else(||aliases[0].clone());
        let mut fields=Vec::new();
        let from_material=|r:&Value|{let (_,_,_,matched,_)=material_ops::identity(r,false);same_object(r)&&crate::card::me_mat_key(&matched)==crate::card::me_mat_key(&name)};
        let shader=shaders.iter().find(|v|from_material(v));
        let previous=|field|shader.and_then(|row|mget(row,field));
        let shader_name=previous("ShaderName").and_then(Value::as_str).filter(|s|!s.is_empty()).unwrap_or(&material.shader);
        let properties=declarations.get(shader_name).unwrap_or(&defaults);
        fields.push(json!({"kind":"shader","property":"Shader",
            "original":previous("ShaderNameOriginal").and_then(Value::as_str).unwrap_or(&material.shader),"value":shader_name}));
        fields.push(json!({"kind":"queue","property":"Render queue",
            "original":previous("RenderQueueOriginal").and_then(Value::as_i64).unwrap_or(material.render_queue.into()),
            "value":previous("RenderQueue").and_then(Value::as_i64).unwrap_or(material.render_queue.into())}));
        let mut float_props:Vec<_>=material.floats.iter().collect();float_props.sort_by_key(|(k,_)|*k);
        for (property,original) in float_props{
            if property.starts_with("_OK"){continue;}
            let property=property.trim_start_matches('_');
            let saved=floats.iter().find(|v|from_material(v)&&mget(v,"Property").and_then(Value::as_str)==Some(property));
            let read=|key|saved.and_then(|v|mget(v,key)).and_then(|v|v.as_f64().or_else(||v.as_str()?.parse().ok())).unwrap_or(f64::from(*original));
            fields.push(json!({"kind":"float","property":property,"original":read("ValueOriginal"),"value":read("Value"),"saved":saved.is_some()}));
        }
        let mut color_props:Vec<_>=material.colors.iter().collect();color_props.sort_by_key(|(k,_)|*k);
        for (property,original) in color_props{
            let property=property.trim_start_matches('_');
            let saved=colors.iter().find(|v|from_material(v)&&mget(v,"Property").and_then(Value::as_str)==Some(property));
            let read=|key|saved.and_then(|v|mget(v,key)).and_then(Value::as_array).filter(|a|a.len()==4)
                .and_then(|a|a.iter().map(Value::as_f64).collect::<Option<Vec<_>>>()).map_or(json!(original),|v|json!(v));
            fields.push(json!({"kind":"color","property":property,"original":read("ValueOriginal"),"value":read("Value"),"saved":saved.is_some()}));
        }
        for (property,_) in &material.tex_slots{
            let property=property.trim_start_matches('_');
            let saved=pictures.iter().any(|v|from_material(v)&&mget(v,"Property").and_then(Value::as_str)==Some(property)&&mget(v,"TexID").is_some_and(|t|!t.is_nil()));
            fields.push(json!({"kind":"texture","property":property,"saved":saved}));
        }
        let mut keyword_names: std::collections::BTreeSet<_> = material.keywords.iter()
            .filter_map(|name|name.strip_prefix('_')).filter(|name|!name.is_empty()).collect();
        keyword_names.extend(properties.iter().filter(|p|p.kind=="keyword"&&!p.hidden).map(|p|p.name.as_str()));
        if properties.is_empty()&&material.shader.starts_with("Standard") {
            keyword_names.extend(["EMISSION", "NORMALMAP", "METALLICGLOSSMAP", "DETAIL_MULX2"]);
        }
        for row in keywords.iter().filter(|v|from_material(v)) {
            if let Some(property)=mget(row,"Property").and_then(Value::as_str){keyword_names.insert(property);}
        }
        for property in keyword_names {
            let enabled=material.keywords.iter().any(|k|k.strip_prefix('_')==Some(property));
            let saved=keywords.iter().find(|v|from_material(v)&&mget(v,"Property").and_then(Value::as_str)==Some(property));
            let read=|key|saved.and_then(|row|mget(row,key)).and_then(Value::as_bool).unwrap_or(enabled);
            fields.push(json!({"kind":"keyword","property":property,"original":read("ValueOriginal"),"value":read("Value")}));
        }
        if !properties.is_empty() { organize_fields(&mut fields,properties,sort_type,sort_name); }
        for renderer in &part.source_renderer_names {
            let original=renames.iter().filter(|v|same_object(v)).find(|v|
                mget(v,"Renderer").and_then(Value::as_str).is_some_and(|r|r.eq_ignore_ascii_case(renderer))
                &&mget(v,"Value").and_then(Value::as_str).is_some_and(|n|same_name(n,&name)))
                .and_then(|v|mget(v,"ValueOriginal")).and_then(Value::as_str);
            if copy.is_none() && part.source_renderer_names.len()==1 {
                fields.push(json!({"kind":"rename","property":renderer,"value":name,"renamed":original.is_some()}));
            }
        }
        if copy.is_some() || rename.is_none() {
            fields.push(json!({"kind":"copy","property":"copy","value":copy.is_some()}));
        }
        for renderer in &part.source_renderer_names{
            if !seen_renderers.insert((object,coordinate,slot,renderer.clone())){continue;}
            let defaults=part.runtime_textures.get(&crate::material_editor::maker_renderer_defaults_key(renderer));
            let skinned=defaults.map(|v| v[4]==1);
            let saved=|mode|renderers.iter().find(|row|same_object(row)
                && mget(row,"RendererName").and_then(Value::as_str).is_some_and(|name|name.eq_ignore_ascii_case(renderer))
                && mget(row,"Property").and_then(Value::as_i64)==Some(mode));
            let read=|mode,key|saved(mode).and_then(|r|mget(r,key)).and_then(|v|v.as_i64().or_else(||v.as_str()?.parse::<i64>().ok()));
            let base=|field:usize|defaults.map(|v|i64::from(v[field])).filter(|v|*v>=0);
            let original=read(0,"ValueOriginal").or_else(||base(0)).unwrap_or(i64::from(part.render_visible))!=0;
            let enabled=read(0,"Value").map_or(original,|v|v!=0);
            fields.push(json!({"kind":"renderer","property":renderer,"original":original,"value":enabled,"saved":saved(0).is_some()}));
            // MaterialEditorUI orders the skinned-only Off-Screen option before Recalculate Normals.
            for (mode,initial) in [(1,base(1)),(2,base(2)),(4,base(3)),(3,Some(0))]{
                if matches!(mode,3|4)&&!(skinned==Some(true)||skinned.is_none()&&saved(mode).is_some()){continue;}
                let Some(original)=read(mode,"ValueOriginal").or(initial) else{continue;};
                let value=read(mode,"Value").unwrap_or(original);
                fields.push(json!({"kind":"renderer_state","property":renderer,"renderer_property":mode,"original":original,"value":value,"saved":saved(mode).is_some()}));
            }
        }
        let (entry,renderer_names)=parts.entry((scope.to_string(),object,coordinate,slot,name.clone()))
            .or_insert_with(|| (Vec::new(),std::collections::BTreeSet::new()));
        renderer_names.extend(part.source_renderer_names.iter().cloned());
        let introduced:std::collections::BTreeSet<_>=entry.iter().filter_map(|v:&J|{
            Some((v["kind"].as_str()?.to_string(),v["property"].as_str()?.to_string(),v["renderer_property"].as_i64()))
        }).collect();
        entry.extend(fields.into_iter().filter(|v|!introduced.contains(&(v["kind"].as_str().unwrap().into(),v["property"].as_str().unwrap().into(),v["renderer_property"].as_i64()))));
    }
    let shared=parts.keys().filter(|(scope,object,..)|*object==4&&scope=="body").filter_map(|(_,_,_,_,name)|{
        let key=crate::card::me_mat_key(name);
        parts.keys().any(|(scope,object,_,_,other)|*object==4&&scope=="face"&&crate::card::me_mat_key(other)==key).then_some(key)
    }).collect::<std::collections::BTreeSet<_>>();
    // The preview omits a fully disabled renderer. Its explicit override must
    // remain resettable even when there is no longer a preview mesh for it.
    let hidden_renderers=renderers.iter().filter_map(|row|{
        let (object,coordinate,slot,_,_)=material_ops::identity(row,false);
        let name=mget(row,"RendererName")?.as_str()?;
        if mget(row,"Property")?.as_i64()!=Some(0)||mget(row,"Value")?.as_str()!=Some("0")
            || coordinate!=i64::from(crate::material_editor::me_coordinate(object as i32,outfit_index))
            || seen_renderers.iter().any(|(o,c,s,r)|(*o,*c,*s)==(object,coordinate,slot)&&r.eq_ignore_ascii_case(name)){
            return None;
        }
        Some(json!({"object":object,"coordinate":coordinate,"slot":slot,"property":name,"kind":"renderer","reset":true}))
    }).collect::<Vec<_>>();
    Ok(json!({"valid":true,"hidden_renderers":hidden_renderers,"materials":parts.into_iter().map(|((scope,object,coordinate,slot,name),(mut fields,renderers))|{
        let ambiguous=object==4&&shared.contains(&crate::card::me_mat_key(&name));
        fields.sort_by_key(|field|match field["kind"].as_str() {
            Some("renderer"|"renderer_state")=>0, Some("rename"|"copy")=>1, _=>2
        });
        json!({"scope":scope,"object":object,"coordinate":coordinate,"slot":slot,"name":name,"fields":fields,"renderers":renderers,"shared":ambiguous})
    }).collect::<Vec<_>>()}))
}

fn edit_material_layout(data: &mut Value, scope: (i64, i64, i64), name: &str, property: &str, kind: &str, edit: &J) -> Result<(), String> {
    let in_scope = |row:&Value| {
        let (object, coordinate, slot, _, _) = material_ops::identity(row, false);
        (object, coordinate, slot) == scope
    };
    let named = |row:&Value, field, value:&str| {
        mget(row, field).and_then(Value::as_str).is_some_and(|n| same_name(n, value))
    };
    let identity = || Value::Map(vec![("ObjectType".into(),scope.0.into()),
        ("CoordinateIndex".into(),scope.1.into()),("Slot".into(),scope.2.into())]);
    let mut renames = read_rows(data, "MaterialNamePropertyList")?;
    let mut copies = read_rows(data, "MaterialCopyList")?;
    let copy_scope=|row:&Value|{
        let (object,coordinate,slot,_,_)=material_ops::identity(row,false);
        object==scope.0&&slot==scope.2&&(!matches!(object,1|2)||coordinate==scope.1)
    };
    let reset = edit["reset"] == true;
    let target;
    if kind == "rename" {
        let found = renames.iter().position(|r|in_scope(r) && named(r,"Value",name)
            &&mget(r,"Renderer").and_then(Value::as_str).is_some_and(|s|s.eq_ignore_ascii_case(property)));
        let original = found.and_then(|i|mget(&renames[i],"ValueOriginal")).and_then(Value::as_str).unwrap_or(name);
        let new = if reset { original } else { edit["value"].as_str().unwrap_or("").trim() };
        if new.is_empty() || new.len()>256 || new.chars().any(char::is_control) || new.to_ascii_lowercase().contains(".mecopy") {
            return Err("新材质名称无效".into());
        }
        if same_name(new,name) { return Ok(()); }
        if renames.iter().enumerate().any(|(i,r)|Some(i)!=found && in_scope(r) && named(r,"Value",new))
            || copies.iter().any(|r|copy_scope(r) && (named(r,"MaterialCopyName",new)||named(r,"MaterialCopyName",name))) {
            return Err("材质名称与此部位现有的改名或副本冲突".into());
        }
        target = new.to_owned();
        let restoring=same_name(&target,original);
        if restoring {
            if let Some(i)=found { renames.remove(i); }
        } else if let Some(i)=found {
            mset(&mut renames[i],"Value",target.as_str().into())?;
        } else {
            let mut row=identity();
            for (key,value) in [("Renderer",property),("MaterialName",name),("Value",target.as_str()),("ValueOriginal",name)] {
                mset(&mut row,key,value.into())?;
            }
            renames.push(row);
        }
        write_rows(data,"MaterialNamePropertyList",renames)?;
        // The original renderer's property rows can also be used by other renderers.
        // Returning to the original name reuses those rows, as in the original plugin.
        if restoring { return Ok(()); }
    } else {
        if reset {
            if !copies.iter().any(|r|copy_scope(r)&&named(r,"MaterialCopyName",name)) {return Ok(());}
            if copies.iter().any(|r|copy_scope(r)&&named(r,"MaterialName",name)) {
                return Err("请先移除引用此材质的副本".into());
            }
            copies.retain(|r|!(copy_scope(r)&&named(r,"MaterialCopyName",name)));
            renames.retain(|r|!(in_scope(r)&&named(r,"MaterialName",name)));
            write_rows(data,"MaterialNamePropertyList",renames)?;
            target = String::new();
        } else {
            if name.to_ascii_lowercase().contains(".mecopy") || renames.iter().any(|r|in_scope(r)&&named(r,"Value",name)) {
                return Err("请选择源材质以创建副本".into());
            }
            target = (1..=1024).map(|index|format!("{name}.MECopy{index}"))
                .find(|candidate|!copies.iter().any(|r|copy_scope(r)&&named(r,"MaterialCopyName",candidate)))
                .ok_or("材质副本数量已达上限")?;
            let mut row=identity();
            mset(&mut row,"MaterialName",name.into())?;
            mset(&mut row,"MaterialCopyName",target.as_str().into())?;
            copies.push(row);
        }
        write_rows(data,"MaterialCopyList",copies)?;
    }
    for (list, _) in material_ops::LISTS {
        let mut rows=read_rows(data,list)?;
        if kind=="copy"&&reset {
            rows.retain(|r|!(in_scope(r)&&named(r,"MaterialName",name)));
        } else {
            let additions=rows.iter().filter(|r|in_scope(r)&&named(r,"MaterialName",name))
                .filter(|r|!rows.iter().any(|other|in_scope(other)&&named(other,"MaterialName",&target)
                    &&mget(other,"Property")==mget(r,"Property")))
                .map(|r|{
                    let mut row=r.clone();
                    mset(&mut row,"MaterialName",target.as_str().into())?;
                    Ok(row)
                }).collect::<Result<Vec<_>,String>>()?;
            rows.extend(additions);
        }
        write_rows(data,list,rows)?;
    }
    Ok(())
}

/// Every mod's own shaders, whichever card is open: an edited card opened just before leaves the view of its own mods behind, in
/// which each of some 7000 archives was refused, with a stack said for each (two minutes, and the properties of every mod's shader
/// missing from the page, 2026-12-23).
fn installed_shader_sections(installation:&Path)->Vec<String>{
    let _outside=crate::oklib::outside_opens_scope();
    crate::accessories::me_maker_manifest_sections(installation)
}
/// Reverse: without `outside_opens_scope` there are none.
#[test]
#[ignore = "reads the installation (OK_TEST_GAME_ROOT)"]
fn every_mod_shader_is_listed_whichever_card_is_open(){
    let game=std::env::var("OK_TEST_GAME_ROOT").expect("OK_TEST_GAME_ROOT");let game=Path::new(&game);
    crate::gamefs::set_narrow_mods(Some(crate::gamefs::NarrowMods::new(game,&[],&[])));
    let (narrowed,listed)=(crate::accessories::me_maker_manifest_sections(game).len(),installed_shader_sections(game).len());
    crate::gamefs::set_narrow_mods(None);
    let whole=crate::accessories::me_maker_manifest_sections(game).len();
    println!("SECTIONS whole={whole} listed={listed} narrowed={narrowed}");
    assert!(narrowed<whole,"the view hides nothing: this test cannot tell");
    assert_eq!(listed,whole);
}
/// `change`, or `changes` one after the other into one card. One that cannot be made does not lose the others: what was wrong
/// with it comes back beside the card.
pub(super) fn apply_all(original:&[u8],blocks:BTreeMap<String,Vec<u8>>,outfit:usize,request:&J)->Result<(Vec<u8>,Option<String>),String>{
    let Some(changes)=request["changes"].as_array() else{return apply(original,blocks,outfit,&request["change"]).map(|card|(card,None));};
    let (mut card,mut blocks,mut made,mut refused)=(original.to_vec(),blocks,false,None);
    for change in changes{
        match apply(&card,blocks.clone(),outfit,change){
            Ok(next)=>{blocks=super::blocks_from_card(&next)?;card=next;made=true;}
            Err(why)=>refused=Some(why),
        }
    }
    if made{Ok((card,refused))}else{Err(refused.unwrap_or_else(||"没有材质改动".into()))}
}

/// The card without what Material Editor's page says of herself (object 4): no number, colour, keyword, picture or renderer mode.
/// What she is drawn with then is what a reset, or a picture cleared, goes back to (KKPreviewLiveMaterial.cpp). Which program,
/// which material's name and copy, which renderer is off, and where a picture lies (its offset and scale) stay. None: it says nothing.
pub(super) fn plain(original:&[u8],mut blocks:BTreeMap<String,Vec<u8>>)->Result<Option<Vec<u8>>,String>{
    let Some(mut kkex)=blocks.get("KKEx").map(|b|decode(b)).transpose()? else{return Ok(None);};
    let Ok(data)=section_data(&mut kkex) else{return Ok(None);};
    // Where she is cut away decides how she is drawn (extract.rs face_alpha_blend): without those rows her face is another material
    // and nothing of it could be compared. They stay; taking one of them off is seen when her looks are made again.
    let of_mask=|row:&Value|mget(row,"Property").and_then(Value::as_str).is_some_and(|p|{let p=p.trim_start_matches('_').to_ascii_lowercase();p.starts_with("alphamask")||matches!(p.as_str(),"alpha_a"|"alpha_b"|"alpha")});
    let hers=|row:&Value|material_ops::identity(row,false).0==4&&!of_mask(row);
    let mut said=false;
    for list in ["MaterialFloatPropertyList","MaterialColorPropertyList","MaterialKeywordPropertyList","RendererPropertyList","MaterialTexturePropertyList"]{
        let mut rows=read_rows(data,list)?;let before=rows.len();
        if list=="MaterialTexturePropertyList"{
            for row in rows.iter_mut().filter(|r|hers(r)&&mget(r,"TexID").is_some_and(|v|!v.is_nil())){mset(row,"TexID",Value::Nil)?;said=true;}
            rows.retain(|r|["TexID","Offset","Scale"].iter().any(|k|mget(r,k).is_some_and(|v|!v.is_nil())));
        }else{
            rows.retain(|r|!hers(r)||(list=="RendererPropertyList"&&mget(r,"Property").and_then(Value::as_i64)==Some(0)));
            said|=rows.len()!=before;
        }
        if mget(data,list).is_some_and(|v|!v.is_nil()){write_rows(data,list,rows)?;}
    }
    if !said{return Ok(None);}
    blocks.insert("KKEx".into(),encode(&kkex)?);
    write_blocks(original,blocks).map(Some)
}

/// The keywords the card turns on: (object, coordinate, slot, material, keyword, the program the card gives that material or "").
#[cfg(test)]
pub(super) fn keyword_rows(blocks:BTreeMap<String,Vec<u8>>)->Result<Vec<(i64,i64,i64,String,String,String)>,String>{
    let Some(mut kkex)=blocks.get("KKEx").map(|b|decode(b)).transpose()? else{return Ok(Vec::new());};
    let Ok(data)=section_data(&mut kkex) else{return Ok(Vec::new());};
    let shaders=read_rows(data,"MaterialShaderList")?;
    Ok(read_rows(data,"MaterialKeywordPropertyList")?.iter().filter(|r|mget(r,"Value").and_then(Value::as_bool)==Some(true)).map(|r|{
        let (o,c,s,material,keyword)=material_ops::identity(r,true);
        let program=shaders.iter().find(|v|{let i=material_ops::identity(v,false);(i.0,i.1,i.2)==(o,c,s)&&same_name(&i.3,&material)})
            .and_then(|v|mget(v,"ShaderName")).and_then(Value::as_str).unwrap_or("").to_owned();
        (o,c,s,material,keyword,program)
    }).collect())
}

/// What the card says of the renderers of her face and body (object 4), as written: (coordinate, renderer, property, value).
#[cfg(test)]
pub(super) fn renderer_rows(blocks:BTreeMap<String,Vec<u8>>)->Result<Vec<(i64,String,i64,String)>,String>{
    let Some(mut kkex)=blocks.get("KKEx").map(|b|decode(b)).transpose()? else{return Ok(Vec::new());};
    let Ok(data)=section_data(&mut kkex) else{return Ok(Vec::new());};
    let text=|row:&Value,key|mget(row,key).map(|v|v.as_str().map_or_else(||v.to_string(),str::to_owned)).unwrap_or_default();
    Ok(read_rows(data,"RendererPropertyList")?.iter().filter(|r|material_ops::identity(r,false).0==4)
        .map(|r|(material_ops::identity(r,false).1,text(r,"RendererName"),mget(r,"Property").and_then(Value::as_i64).unwrap_or(-1),text(r,"Value"))).collect())
}

pub(super) fn apply(original:&[u8],mut blocks:BTreeMap<String,Vec<u8>>,outfit:usize,edit:&J)->Result<Vec<u8>,String>{
    let property=text(edit,"property")?;
    let kind=text(edit,"kind")?;
    let renderer_kind=matches!(kind,"renderer"|"renderer_state");
    let name=if renderer_kind{""}else{text(edit,"material")?};
    let object=edit["object"].as_i64().unwrap_or(4);
    let slot=edit["slot"].as_i64().unwrap_or(0);
    let valid_slot=match object{1=>(0..=8).contains(&slot),2=>(0..4116).contains(&slot),3=>(0..=3).contains(&slot),4=>slot==0,_=>false};
    let coordinate=i64::from(crate::material_editor::me_coordinate(object as i32,outfit as i32));
    if !valid_slot||edit["coordinate"].as_i64().is_some_and(|s|s!=coordinate){return Err("材质所属套装或部位已经改变".into());}
    if (!renderer_kind&&name.is_empty())||property.is_empty()||[name,property].iter().any(|s|s.len()>256||s.chars().any(char::is_control)){
        return Err("材质或属性名无效".into());
    }
    let mut kkex=blocks.get("KKEx").map(|v|decode(v)).transpose()?.unwrap_or(Value::Map(Vec::new()));
    if !kkex.as_map().ok_or("模组资料格式错误")?.iter().any(|(k,_)|k.as_str().is_some_and(|s|s.eq_ignore_ascii_case(PLUGIN))){
        set(&mut kkex,PLUGIN,Value::Array(vec![1.into(),Value::Map(Vec::new())]))?;
    }
    if kind=="texture"{
        blocks.insert("KKEx".into(),encode(&kkex)?);
        let raw=write_blocks(original,blocks)?;
        let mut change=edit.clone();change["object"]=json!(object);change["coordinate"]=json!(coordinate);change["slot"]=json!(slot);
        return textures::apply(&raw,outfit,&[change]);
    }
    if matches!(kind,"rename"|"copy") {
        edit_material_layout(section_data(&mut kkex)?,(object,coordinate,slot),name,property,kind,edit)?;
        blocks.insert("KKEx".into(),encode(&kkex)?);
        return write_blocks(original,blocks);
    }
    if kind=="paste_edits" {
        let target=(object,coordinate,slot,name.to_owned());
        material_ops::paste_snapshot(section_data(&mut kkex)?,&target,edit)?;
        blocks.insert("KKEx".into(),encode(&kkex)?);
        return write_blocks(original,blocks);
    }
    let renderer_property=if kind=="renderer_state"{
        edit["renderer_property"].as_i64().filter(|n|(1..=4).contains(n)).ok_or("渲染器状态项目无效")?
    }else{0};
    let (list,key,old_key)=match kind{
        "shader"=>("MaterialShaderList","ShaderName","ShaderNameOriginal"),
        "queue"=>("MaterialShaderList","RenderQueue","RenderQueueOriginal"),
        "float"=>("MaterialFloatPropertyList","Value","ValueOriginal"),
        "color"=>("MaterialColorPropertyList","Value","ValueOriginal"),
        "keyword"=>("MaterialKeywordPropertyList","Value","ValueOriginal"),
        "renderer"|"renderer_state"=>("RendererPropertyList","Value","ValueOriginal"),
        _=>return Err("不支持的材质属性类型".into()),
    };
    let convert=|value:&J|->Result<Value,String>{Ok(match kind{
        "shader"=>value.as_str().filter(|s|!s.is_empty()&&s.len()<=256&&!s.chars().any(char::is_control)).ok_or("Shader 名称无效")?.into(),
        "queue"=>value.as_i64().filter(|n|(-1..=5000).contains(n)).ok_or("渲染队列超出范围")?.into(),
        "float"=>value.as_f64().filter(|n|(*n as f32).is_finite()).ok_or("材质数值无效")?.to_string().into(),
        "color"=>Value::Array(value.as_array().filter(|v|v.len()==4).ok_or("颜色需要四个分量")?.iter().map(|v|v.as_f64()
            .filter(|n|(*n as f32).is_finite()).map(|n|Value::F32(n as f32)).ok_or("颜色分量无效")).collect::<Result<_,_>>()?),
        "renderer"=>if value.as_bool().ok_or("渲染器状态无效")?{"1"}else{"0"}.into(),
        "keyword"=>value.as_bool().ok_or("Shader 关键字状态无效")?.into(),
        "renderer_state"=>value.as_i64().filter(|n|(0..=if renderer_property==1{3}else{1}).contains(n)).ok_or("渲染器状态超出范围")?.to_string().into(),
        _=>unreachable!(),
    })};
    let data=section_data(&mut kkex)?;
    let mut rows=read_rows(data,list)?;
    let found=rows.iter().position(|r|{
        let (kind,coord,index,material,p)=material_ops::identity(r,true);
        if (kind,coord,index)!=(object,coordinate,slot){return false;}
        if list=="RendererPropertyList"{return mget(r,"RendererName").and_then(Value::as_str).is_some_and(|name|name.eq_ignore_ascii_case(property))
            &&mget(r,"Property").and_then(Value::as_i64)==Some(renderer_property);}
        crate::card::me_mat_key(&material)==crate::card::me_mat_key(name)&&(list=="MaterialShaderList"||p==property)
    });
    let mut value=if edit["reset"]==true{Value::Nil}else{convert(&edit["value"])?};
    if let Some(i)=found{
        if mget(&rows[i],old_key)==Some(&value){value=Value::Nil;}
    }
    match found{
        Some(i)=>{
            if value.is_nil()&&list!="MaterialShaderList"{rows.remove(i);}
            else{
                mset(&mut rows[i],key,value)?;
                if list=="MaterialShaderList"&&["ShaderName","RenderQueue"].iter().all(|k|mget(&rows[i],k).is_none_or(|v|v.is_nil()||v.as_str()==Some(""))){rows.remove(i);}
            }
        }
        None if !value.is_nil()=>{
            let mut row=Value::Map(vec![("ObjectType".into(),object.into()),("CoordinateIndex".into(),coordinate.into()),("Slot".into(),slot.into())]);
            if list=="RendererPropertyList"{mset(&mut row,"RendererName",property.into())?;mset(&mut row,"Property",renderer_property.into())?;}
            else{mset(&mut row,"MaterialName",name.into())?;if list!="MaterialShaderList"{mset(&mut row,"Property",property.into())?;}}
            mset(&mut row,key,value)?;
            mset(&mut row,old_key,convert(&edit["original"])?)?;
            if mget(&row,key)!=mget(&row,old_key){rows.push(row);}
        }
        None=>{}
    }
    write_rows(data,list,rows)?;
    blocks.insert("KKEx".into(),encode(&kkex)?);
    write_blocks(original,blocks)
}

#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn shader_groups_keep_visible_off_keywords_with_native_order() {
        let doc=roxmltree::Document::parse(r#"<Shader Name="Fixture">
            <Property Name="Power" Type="Float" Category="light" Range="0,2"/>
            <Property Name="EnableTint" Type="Keyword" Category="surface"/>
            <Property Name="Tint" Type="Color" Category="surface"/>
            <Property Name="Internal" Type="Keyword" Category="surface" Hidden="true"/>
            <Property Name="MainTex" Type="Texture"/>
        </Shader>"#).unwrap();
        let props=shader_properties(doc.root_element(),true);
        let mut fields=vec![json!({"kind":"color","property":"Tint"}),json!({"kind":"texture","property":"MainTex"}),
            json!({"kind":"float","property":"Power"}),json!({"kind":"keyword","property":"EnableTint","value":false}),
            json!({"kind":"keyword","property":"Internal","value":false})];
        organize_fields(&mut fields,&props,true,true);
        assert_eq!(fields.iter().map(|f|f["property"].as_str().unwrap()).collect::<Vec<_>>(),
            ["Light","Power","Surface","Tint","EnableTint","Uncategorized","MainTex"]);
        assert_eq!(fields[1]["range"],json!([0.0,2.0]));
        assert_eq!(fields[4]["value"],false);
    }

    #[test]
    fn unregistered_shaders_use_the_latest_default_declarations() {
        let mut declarations=BTreeMap::new();
        let mut defaults=Vec::new();
        register_shader_properties(r#"<MaterialEditor><Shader Name="Original">
            <Property Name="Power" Type="Float"/>
            <Property Name="UsedWhenOff" Type="Keyword"/>
        </Shader></MaterialEditor>"#,true,false,&mut declarations,&mut defaults);
        register_shader_properties(r#"<MaterialEditor><Shader Name="Mod">
            <Property Name="Power" Type="Float" Hidden="true"/>
            <Property Name="Wind" Type="Keyword"/>
        </Shader></MaterialEditor>"#,true,false,&mut declarations,&mut defaults);
        let fields=||vec![json!({"kind":"float","property":"Power","value":0}),
            json!({"kind":"keyword","property":"Wind","value":false}),json!({"kind":"keyword","property":"UsedWhenOff","value":false})];
        let mut custom=fields();
        organize_fields(&mut custom,declarations.get("Unregistered").unwrap_or(&defaults),true,true);
        assert_eq!(custom.iter().map(|v|v["property"].as_str().unwrap()).collect::<Vec<_>>(),["UsedWhenOff","Wind"]);
        let mut original=fields();
        organize_fields(&mut original,&declarations["Original"],true,true);
        assert_eq!(original.iter().map(|v|v["property"].as_str().unwrap()).collect::<Vec<_>>(),["Power","UsedWhenOff"]);
    }

    #[test]
    #[ignore = "requires local CrowdAPNG card"]
    fn native_material_layout_roundtrips_with_separate_renderer_and_slot_identities() {
        let mut card=fs::read(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png")).unwrap();
        let mut blocks=blocks_from_card(&card).unwrap();
        blocks.remove("KKEx");
        let keyword=|slot|json!({"kind":"keyword","object":2,"coordinate":0,"slot":slot,"material":"Hair",
            "property":"OUTLINE_ON","original":false,"value":true});
        card=apply(&card,blocks,0,&keyword(0)).unwrap();
        let rename=json!({"kind":"rename","object":2,"slot":0,"material":"Hair","property":"Front","value":"Hair front"});
        card=apply(&card,blocks_from_card(&card).unwrap(),0,&rename).unwrap();
        let duplicate=json!({"kind":"copy","object":2,"slot":0,"material":"Hair","property":"copy"});
        card=apply(&card,blocks_from_card(&card).unwrap(),0,&duplicate).unwrap();
        card=apply(&card,blocks_from_card(&card).unwrap(),0,&duplicate).unwrap();
        let preview = |card:&[u8], slot:usize| {
            let parsed=crate::card::parse_card_bytes_mode(card,0,false).unwrap();
            let mut parts=vec![crate::unity::ExtractedMesh {
                renderer_names:vec!["Back".into(),"Front".into()],renderer_ids:vec![10,11],
                mat:Some(crate::unity::MeshMaterial{name:"Hair".into(),shader:"Koikano/main_clothes_opaque".into(),..Default::default()}),..Default::default()
            }];
            crate::accessories::apply_me_material_layout(&mut parts,&parsed,0,"accessory",Some(&format!("accessory{slot}")));
            parts.into_iter().map(|part| {
                let rendered=crate::session::SessionPart::from_mesh("accessory",&part,"opaque",true);
                (part.mat.unwrap().name,part.renderer_names,rendered.source_outline_enabled)
            }).collect::<Vec<_>>()
        };
        let rendered=preview(&card,0);
        assert!(rendered.contains(&("Hair front".into(),vec!["Front".into()],true)), "{rendered:?}");
        assert!(rendered.contains(&("Hair".into(),vec!["Back".into()],true)), "{rendered:?}");
        assert_eq!(rendered.iter().filter(|(name,_,enabled)|name.starts_with("hair.mecopy")&&*enabled).count(),2);
        assert_eq!(preview(&card,1),vec![("Hair".into(),vec!["Back".into(),"Front".into()],false)]);
        let remove=json!({"kind":"copy","object":2,"slot":0,"material":"Hair.MECopy1","property":"copy","reset":true});
        card=apply(&card,blocks_from_card(&card).unwrap(),0,&remove).unwrap();
        let reset_name=json!({"kind":"rename","object":2,"slot":0,"material":"Hair front","property":"Front","reset":true});
        card=apply(&card,blocks_from_card(&card).unwrap(),0,&reset_name).unwrap();
        let mut reset_keyword=keyword(0);
        reset_keyword["reset"]=json!(true);
        card=apply(&card,blocks_from_card(&card).unwrap(),0,&reset_keyword).unwrap();
        assert_eq!(preview(&card,0),vec![
            ("Hair".into(),vec!["Back".into(),"Front".into()],false),
            ("hair.mecopy2".into(),vec!["Back".into(),"Front".into()],true),
        ]);
    }
    #[test]
    #[ignore = "requires local CrowdAPNG card"]
    fn typed_edits_create_roundtrip_and_reset_without_dropping_other_plugin_data(){
        let original=fs::read(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png")).unwrap();
        let mut blocks=blocks_from_card(&original).unwrap();
        let other=Value::Array(vec![2.into(),Value::Map(vec![("unrelated".into(),3.into())])]);
        blocks.insert("KKEx".into(),encode(&Value::Map(vec![("KSOX".into(),other.clone())])).unwrap());
        let edit=json!({"material":"cf_m_body","property":"Render queue","kind":"queue","value":3001,"original":2000});
        let edited=apply(&original,blocks,0,&edit).unwrap();
        let blocks=blocks_from_card(&edited).unwrap();
        let mut kkex=decode(&blocks["KKEx"]).unwrap();
        let queue=packed(section_data(&mut kkex).unwrap(),"MaterialShaderList");
        assert_eq!(mget(&queue[0],"RenderQueue").and_then(Value::as_i64),Some(3001));
        assert_eq!(mget(&kkex,"KSOX"),Some(&other));
        // Several at once are the card they make one after the other; one that cannot be made does not take the others with it.
        let gloss=json!({"material":"cf_m_body","property":"Gloss","kind":"float","value":0.25,"original":0.0});
        let wrong=json!({"material":"cf_m_body","property":"","kind":"float","value":0.25});
        let singly=apply(&edited,blocks.clone(),0,&gloss).unwrap();
        let mut first=blocks_from_card(&original).unwrap();
        first.insert("KKEx".into(),encode(&Value::Map(vec![("KSOX".into(),other.clone())])).unwrap());
        let (together,refused)=apply_all(&original,first.clone(),0,&json!({"changes":[edit,wrong,gloss]})).unwrap();
        assert_eq!(blocks_from_card(&together).unwrap(),blocks_from_card(&singly).unwrap());
        assert!(refused.is_some());
        assert!(apply_all(&original,first.clone(),0,&json!({"changes":[wrong]})).is_err());
        let mut reset=edit;reset["reset"]=json!(true);
        let out=apply(&edited,blocks,0,&reset).unwrap();
        let mut data=decode(&blocks_from_card(&out).unwrap()["KKEx"]).unwrap();
        assert!(packed(section_data(&mut data).unwrap(),"MaterialShaderList").is_empty());
        assert_eq!(mget(&data,"KSOX"),Some(&other));
    }

    #[test]
    fn a_colour_row_is_kept_under_the_originals_keys() {
        let map=|pairs:&[(&str,f32)]|Value::Map(pairs.iter().map(|(k,v)|((*k).into(),Value::Array(vec![Value::F32(*v);4]))).collect());
        let fixed=|mut row:Value|{crate::appearance::textures::colour_keys(&mut row);row};
        // What this editor wrote on its own, and beside a row the original had written: the picked colour wins.
        assert_eq!(fixed(map(&[("Color",0.2),("ColorOriginal",0.1)])),map(&[("Value",0.2),("ValueOriginal",0.1)]));
        assert_eq!(fixed(map(&[("Value",0.3),("ValueOriginal",0.1),("Color",0.2)])),map(&[("Value",0.2),("ValueOriginal",0.1)]));
        let own=map(&[("Value",0.3),("ValueOriginal",0.1)]);
        assert_eq!(fixed(own.clone()),own);
    }

    #[test]
    #[ignore = "requires local CrowdAPNG card"]
    fn a_colour_put_on_the_page_is_what_the_next_open_reads(){
        let card=fs::read(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C050.png")).unwrap();
        let edit=json!({"object":4,"coordinate":0,"slot":0,"material":"cf_m_body","property":"LiquidTiling","kind":"color",
            "original":[0.0,0.0,3.5,3.5],"value":[0.9,0.3,0.4,1.0]});
        let key=(4,0,0,crate::card::me_mat_key("cf_m_body"),"liquidtiling".to_owned());
        let read=|card:&[u8]|crate::card::parse_card_bytes(card,0).unwrap().me_color.get(&key).copied();
        let before=read(&card);
        let edited=apply(&card,blocks_from_card(&card).unwrap(),0,&edit).unwrap();
        assert_eq!(read(&edited),Some([0.9,0.3,0.4,1.0]));
        // Under the original's keys in the card itself (the open reads our old ones too, and would not tell).
        let mut kkex=decode(&blocks_from_card(&edited).unwrap()["KKEx"]).unwrap();
        let raw=decode(mget(section_data(&mut kkex).unwrap(),"MaterialColorPropertyList").and_then(Value::as_slice).unwrap()).unwrap();
        let row=raw.as_array().unwrap().iter().find(|r|{let (object,_,_,name,p)=material_ops::identity(r,true);object==4&&name=="cf_m_body"&&p=="LiquidTiling"}).unwrap();
        assert!(mget(row,"Value").is_some()&&mget(row,"ValueOriginal").is_some()&&mget(row,"Color").is_none(),"{row}");
        let mut reset=edit.clone();reset["reset"]=true.into();
        assert_eq!(read(&apply(&edited,blocks_from_card(&edited).unwrap(),0,&reset).unwrap()),before);
    }

    #[test]
    #[ignore = "requires local CrowdAPNG card"]
    fn the_same_material_name_in_another_slot_or_outfit_is_untouched(){
        let mut card=fs::read(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png")).unwrap();
        for (coordinate,slot,value) in [(0,1,0.25),(0,2,0.5),(1,1,0.75),(0,1,0.9)]{
            let edit=json!({"object":2,"coordinate":coordinate,"slot":slot,"material":"body","property":"Gloss","kind":"float","value":value,"original":0.0});
            card=apply(&card,blocks_from_card(&card).unwrap(),coordinate as usize,&edit).unwrap();
        }
        let mut kkex=decode(&blocks_from_card(&card).unwrap()["KKEx"]).unwrap();
        let rows=packed(section_data(&mut kkex).unwrap(),"MaterialFloatPropertyList");
        let written: BTreeMap<_,_>=rows.iter().filter_map(|r|{
            let (object,coordinate,slot,name,property)=material_ops::identity(r,true);
            (object==2&&name=="body"&&property=="Gloss").then(||((coordinate,slot),mget(r,"Value").unwrap().as_str().unwrap()))
        }).collect();
        assert_eq!(written,BTreeMap::from([((0,1),"0.9"),((0,2),"0.5"),((1,1),"0.75")]));
    }

    #[test]
    #[ignore = "requires local CrowdAPNG card"]
    fn new_renderer_modes_roundtrip_into_preview_and_reset_independently(){
        let original=fs::read(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png")).unwrap();
        let mut blocks=blocks_from_card(&original).unwrap();
        blocks.remove("KKEx");
        let casting=json!({"object":3,"coordinate":0,"slot":1,"property":"HairRenderer","kind":"renderer_state","renderer_property":1,"original":1,"value":2});
        let receive=json!({"object":3,"coordinate":0,"slot":1,"property":"HairRenderer","kind":"renderer_state","renderer_property":2,"original":1,"value":0});
        let card=apply(&original,blocks,2,&casting).unwrap();
        let card=apply(&card,blocks_from_card(&card).unwrap(),2,&receive).unwrap();
        let part=||{
            let mesh=crate::unity::ExtractedMesh{
                renderer_names:vec!["HairRenderer".into()],mat:Some(Default::default()),..Default::default()
            };
            crate::session::SessionPart::from_mesh("hair_f",&mesh,"opaque",true)
        };
        let preview=|bytes:&[u8]|{
            let info=crate::card::parse_card_bytes_mode(bytes,2,false).unwrap();
            let mut parts=[part()];
            crate::material_editor::apply_character_renderer_modes(&mut parts,&info,2);
            parts.into_iter().next().unwrap().source_material.unwrap().floats
        };
        let floats=preview(&card);
        assert_eq!(floats.get("_OKRendererShadowMode"),Some(&2.0));
        assert_eq!(floats.get("_OKRendererReceiveShadows"),Some(&0.0));
        let mut reset=casting;reset["reset"]=json!(true);
        let reset=apply(&card,blocks_from_card(&card).unwrap(),2,&reset).unwrap();
        let floats=preview(&reset);
        assert!(!floats.contains_key("_OKRendererShadowMode"));
        assert_eq!(floats.get("_OKRendererReceiveShadows"),Some(&0.0));
    }
}
