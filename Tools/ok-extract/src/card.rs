#[allow(unused_imports)] use crate::gamefs::GamePath as _;
use rmpv::Value;
use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ResolveInfo {
    pub mod_id: String,
    pub slot: i32,
    pub local_slot: i32,
    pub property: String,
    pub category_no: i32,
    pub name: String,
    /// The GUID **the card itself wrote**, when `<migrationInfo>` moved this slot to another mod
    /// (`mods::apply_guid_migrations`). The data is read under the new `mod_id`, but anything that asks the library a
    /// question about "the GUIDs this card names" must ask with this one: that set is recorded inside an OK card, and
    /// asking it with one GUID changed is a question no existing card has an answer for -- every OK card naming a
    /// migrated mod then fails to open with `okLt guids (…, never asked: …)` (2026-12-17, `klara.png` and
    /// `enimaroah.TwilekHead -> yamadamod.nohairB`; the same trap as the uncensor GUIDs on 2026-11-19).
    pub migrated_from: Option<String>,
    /// The slot this resolve had **before** `<migrationInfo>` moved it. The card's own blocks keep the id they were
    /// saved with (`hair_ids`, the clothes and accessory ids), and every lookup that asks "which resolve is this id's"
    /// compares against the resolve's slot -- so rewriting the slot made the card's id match nothing, the slot read as
    /// "not in the catalogue", and the open fell back to the game's default id and **drew it**. That is how
    /// `ref/png/拾光.png` grew five `cf_hair_idol_b_*` back-hair meshes on a card whose back hair migrates to
    /// `yamadamod.nohairB:500` = なし = nothing at all (2026-12-17). The original rewrites the structure's value
    /// instead; keeping the old slot here lets `names_card_id` answer for both.
    pub slot_before_migration: Option<i32>,
    /// Found by the item's number alone (`mods::compatibility_resolves`): the card names no mod, and this is the one that lists the
    /// number. An accessory found so hangs where its list says, not where the card hung the item it was made with
    /// (`accessory_extract::BY_NUMBER`). One a mod's migration moved is the same item and is not marked.
    pub by_number: bool,
}

impl CardInfo {
    /// **Every** slot this card names by id, as `(group, category, id, the property a card stores)`: head, hair,
    /// clothes, sub parts, accessories, body and the face details. These are what `CompatibilityResolve` has to
    /// answer by id alone (`mods::apply_compatibility_resolve`) when the card stores a number with no GUID beside
    /// it -- and if no list holds that number, the whole row is missing, not just a texture.
    ///
    /// The categories are `StructReference.cs`'s own and the unprefixed property strings are what
    /// `CategoryProperty::ToString()` produces there. Two cautions, both measured:
    ///   * Face and body lookups match a resolve by **category and id** (`catalog_textures`, `face_texture`), so
    ///     their property is only what the logs say. Clothes, sub parts and accessories are matched by **property**
    ///     (`accessories.rs` `find(|r| r.property == prop)`), so theirs must be the stored `outfit<N>.` form
    ///     exactly -- a resolve with the panel's path instead is not an error anywhere, it just never matches.
    ///   * Our index point query asks by category and id, while the original also compares the property. The two
    ///     agree wherever a category has one property, which is everywhere except **112**, carrying both
    ///     `ClothesShoesInner` and `ClothesShoesOuter`: there a mod declaring the other shoe can answer.
    ///
    /// It names the slots whether or not anything answers them (the caller filters), so it serves the census too.
    /// Clothes and accessories are per outfit: this reports the outfit the card was parsed for.
    pub fn id_slots_all(&self) -> Vec<(&'static str, i32, i32, String)> {
        let mut out: Vec<(&'static str, i32, i32, String)> = Vec::new();
        let mut add = |group, category, id, property: String| out.push((group, category, id, property));
        add("head", 100, self.head_id, "headId".into());
        for (i, id) in self.hair_ids.iter().enumerate() {
            add("hair", 101 + i as i32, *id, format!("ChaFileHair.{}",
                ["HairBack", "HairFront", "HairSide", "HairOption"][i.min(3)]));
        }
        add("hair", 433, self.hair_gloss_id, "ChaFileHair.glossId".into());
        // Clothes: top, bottom, bra, shorts, gloves, pantyhose, socks, shoes (inner and outer share 112).
        // **The property is the one a card STORES** (`outfit<N>.ChaFileClothes.<slot>`, `push.rs` outfit_prefix):
        // the later lookups compare it exactly (`accessories.rs` `find(|r| r.property == prop)`), so a resolve
        // written with the panel's path or without the prefix is not an error anywhere -- it simply never matches.
        let outfit = self.outfit_index.max(0);
        for (i, id) in self.clothes_ids.iter().enumerate().take(9) {
            let name = ["ClothesTop", "ClothesBot", "ClothesBra", "ClothesShorts", "ClothesGloves", "ClothesPants",
                "ClothesSocks", "ClothesShoesInner", "ClothesShoesOuter"][i];
            add("clothes", [105, 106, 107, 108, 109, 110, 111, 112, 112][i], *id,
                format!("outfit{outfit}.ChaFileClothes.{name}"));
        }
        for (i, id) in self.sub_parts_id.iter().enumerate().take(6) {
            let name = ["ClothesSailorSubA", "ClothesSailorSubB", "ClothesSailorSubC",
                "ClothesJacketSubA", "ClothesJacketSubB", "ClothesJacketSubC"][i];
            add("sub parts", [200, 201, 202, 210, 211, 212][i], *id,
                format!("outfit{outfit}.ChaFileClothes.{name}"));
        }
        for (i, part) in self.accessory.iter().enumerate() {
            if part.type_id >= 121 && part.type_id <= 130 {
                add("accessory", part.type_id, part.id,
                    format!("outfit{outfit}.accessory{i}.ChaFileAccessory.PartsInfo.id"));
            }
        }
        for (group, category, id, property) in [
            ("body", 420, self.body_detail_id, "ChaFileBody.detailId"),
            ("body", 423, self.nip_id, "ChaFileBody.nipId"),
            ("body", 424, self.underhair_id, "ChaFileBody.underhairId"),
            ("face", 400, self.detail_id, "ChaFileFace.detailId"),
            ("face", 401, self.eyeshadow_id, "ChaFileMakeup.eyeshadowId"),
            ("face", 402, self.cheek_id, "ChaFileMakeup.cheekId"),
            ("face", 403, self.lip_id, "ChaFileMakeup.lipId"),
            ("face", 404, self.lip_line_id, "ChaFileFace.lipLineId"),
            ("face", 406, self.eyebrow_id, "ChaFileFace.eyebrowId"),
            ("face", 407, self.white_id, "ChaFileFace.whiteId"),
            ("face", 410, self.hl_up_id, "ChaFileFace.hlUpId"),
            ("face", 411, self.hl_down_id, "ChaFileFace.hlDownId"),
            ("face", 412, self.eyeline_up_id, "ChaFileFace.eyelineUpId"),
            ("face", 413, self.eyeline_down_id, "ChaFileFace.eyelineDownId"),
            ("face", 414, self.nose_id, "ChaFileFace.noseId"),
            ("face", 415, self.mole_id, "ChaFileFace.moleId"),
        ] { add(group, category, id, property.into()); }
        for (i, id) in self.pupil_ids.iter().enumerate() {
            add("face", 408, *id, format!("ChaFileFace.Pupil{}", i + 1));
        }
        for (i, id) in self.paint_ids.iter().enumerate() {
            add("face", 405, *id, format!("ChaFileMakeup.PaintID{}", i + 1));
        }
        // 0 is both a real id and what an unset field reads as (see `bare_texture_slots`).
        out.retain(|(_, _, id, _)| *id > 0);
        out
    }

    /// Every slot a `CompatibilityResolve` may answer, which is **all of them**: the decompiled
    /// `UniversalAutoResolver.CompatibilityResolve` (KKS_Sideloader.dll, 2026-12-17) starts with
    /// `if (Lists.InternalDataList[cat].ContainsKey(id)) return;` and makes no distinction between a low id and a
    /// mod's resolved high id, nor between one category and another.
    ///
    /// This was six face categories until 2026-12-17, and the five of them carried their property **without** the
    /// `ChaFileFace.` prefix while the two pupils carried it -- two spellings of one thing. The original builds the
    /// string once, `CategoryProperty.ToString()` (`Prefix + "." + Property`), and that is the spelling here. One
    /// list, so a category cannot be in the census and missing from the resolve step again.
    pub fn bare_texture_slots(&self) -> Vec<(i32, i32, String)> {
        // **The categories the resolve step is allowed to answer, and only those.** One list is built
        // (`id_slots_all`, every group), and this filter is the only difference, so a category can never be in the
        // census and silently missing here again -- but widening it is a measurement, not an edit.
        //
        // **Every group, which took three measurements to be sure of** (2026-12-17/18). Widening it makes 11 of 11
        // measured cards show FEWER parts, and a part count cannot say whether that is right:
        //   * `RWBY - WeissSchnee` went 45 -> 43. What she lost was `cf_hair_idol_b_00..04` -- the game's **default**
        //     back hair, the very fallback `ResolveInfo::slot_before_migration` records as wrong (拾光). What she
        //     gained was `cf_hair_31_b_00`, `cf_hair_31_b_01` and `cf_acs_31_b_ribon_00`: the item her card asks
        //     for, `101/1882` of `moderchan.BackHairTailNone`, whose row `asset-check` counts at 3 meshes. Five
        //     wrong meshes out, three right ones in, and the count alone reads as a loss.
        //   * `RWBY - RubyRose` loses 5 and gains nothing, and that is also right: her `101/3045` names
        //     `TeaDrinkingIntensifies.PyraAccessories`, whose list row points at `chara/kt_pyra_hair.unity3d`, and
        //     **no installed archive carries that bundle** (`bundle-archive`, whose own reverse test passes). The
        //     original keeps such a row (`Lists.cs` LoadListInternal gates only on `ListInfoBase::Set`, which
        //     always returns true) and then draws nothing (`LoadCharaFbxDataNoAsync` -> `actObj(null)`).
        // Two wrong readings were published before this one: `asset-check` asked with the library directory instead
        // of a zipmod said "no archive carries it" for everything (the vanilla body bundle included), and a part
        // count alone said "the replacement is never drawn". Each was caught by asking something whose answer was
        // already known.
        //
        // **And all of it was measured on a path the product does not take** (`--oklib part-list` with the library
        // as an argument). Through the reader's own entry -- `OK_BASE_LIBRARY` plus
        // `oklib::open_original_card`, which is what `FOkSession::Open` calls -- the same card comes out
        // differently, because the narrow view **refuses the very archives the resolve picked**
        // (`[yamadamod]acchairF2`, `[Nyako]Bronya Star-rail`: named by the resolve, then `refused to open`).
        // Widening the resolve while that hole is open moves parts off cards in the product, so head and face stay
        // the default and `OK_COMPAT_ALL=1` is how the wider scope is measured until the view holds what the
        // resolve names. `part-list --reader` is the only arm whose numbers may settle that (2026-12-18).
        // **Hair and face only, and accessories deliberately not** (2026-12-18). Widening to accessories put parts
        // on cards that their card art does not show -- the same `DetectiveHat` and the same `Glasses_*` arriving on
        // several unrelated cards (`KK_018140` wears one black bow, `KK_015354` an olive bow and a hair band,
        // `RWBY - WeissSchnee` no glasses at all). More parts is not the same as right parts: that looks like one
        // (category, id) several cards happen to carry being taken by whichever mod declares it, not like giving a
        // card back what it asked for. Hair is the opposite case and reads clearly: what leaves is the game's
        // default back hair, what arrives is the item the card names, in the number its row holds.
        // `OK_COMPAT_ALL=1` resolves every group, which is how the accessory question is being investigated.
        // **Hair is resolved while an original card is being opened, and not while one is being recorded or
        // replayed.** That line is `oklib::opening_original_card()`: the narrow open belongs to an original card
        // opening against an installation (`with_zipmods`, narrow). A conversion sees the whole tree
        // (`with_zipmods_and`) and an OK card opens from its own pack, so neither sets it. It is deliberately
        // not `gamefs::narrow_mods_active()`, which this was first written as: the view is not up yet when this
        // question is asked -- the answer is part of what decides which archives go into it -- so that read was
        // always false and the card opened with the default hair anyway (measured, 2026-12-18).
        //
        // The reason for the split is the OK card, not the original card. On the original card
        // the resolve is right: `RWBY - YangXiaoLong` gets her own `cf_hair_b_113_00..03` instead of the game's
        // default back hair. But a *conversion* of that card records 46 parts (the convert log's
        // `OKCARD missing part=hair` line is gone, so her hair was drawn) and the OK card then **replays as 47
        // with the default hair back**: the replay has no installation to resolve a bare id against, so the
        // part the resolve supplied at conversion time is not among the card's recorded answers. `recorded=46`
        // beside `parts=47` is that mismatch in one line; the shipped build's own card is 47/47, the same
        // character both times. A card that opens as a different character than it was converted from must not
        // ship, so the scope stays the shipped one until **the resolve's own answer is recorded in the card**
        // (the design is: record the (category, id) -> resolved row as an `okLt` answer at conversion, so the
        // replay asks the same question the conversion asked and gets the same part). `OK_COMPAT_HAIR=1` is how
        // that work is measured; `OK_COMPAT_ALL=1` resolves every group, which is how accessories are being
        // investigated (2026-12-18). **Recorded so since 2026-12-23** (`mods::COMPAT_ANSWER`), and conversions resolve them now.
        const FACE: [i32; 10] = [100, 400, 404, 405, 406, 407, 408, 412, 413, 414];
        const HAIR: std::ops::RangeInclusive<i32> = 101..=104; // back, front, side, extension (`ChaFileHair`)
        let all = crate::profile::var("OK_COMPAT_ALL").as_deref() == Ok("1");
        let hair = all || crate::profile::var("OK_COMPAT_HAIR").as_deref() == Ok("1")
            || crate::oklib::opening_original_card()
            // Since 2026-12-23 a conversion too: what it finds is recorded in the card (`okLt` "compat") and the card's own open
            // takes it from there, so it opens as the character it was converted from. That was the condition above.
            || (crate::oklib::converting_card() && crate::profile::var("OK_COMPAT_CONVERT").as_deref() != Ok("0"));
        // **Accessories join hair, under the same gate** (the coordinator's decision, 2026-12-22): the original runs
        // `CompatibilityResolve` for `PartsInfo` too (`UniversalAutoResolver.cs:1148-1163`), and the KK1 cards
        // `KK_103523`/`KK_103551` lost their fox ears and navy accessory hair because we did not. What went wrong on
        // 2026-12-18 was not the rule but our copy of it: ② tested "any resolve of this category and id" instead of
        // the slot's own property, there was no migration step, and the narrow view then refused the archives the
        // resolve named. `mods::compatibility_resolves` now asks what the original asks, for accessories.
        // `OK_COMPAT_ACC=0` leaves accessories out (the before/after of the part census).
        let acc = hair && crate::profile::var("OK_COMPAT_ACC").as_deref() != Ok("0");
        self.id_slots_all().into_iter()
            .filter(|(_, category, _, _)| all
                || FACE.contains(category) || (410..=411).contains(category)
                || (hair && (HAIR.contains(category) || *category == 433))
                || (acc && (121..=130).contains(category)))
            .map(|(_, category, id, property)| (category, id, property)).collect()
    }
}

impl ResolveInfo {
    /// Whether this resolve is the one for the id a card's own block stores -- its slot, its local slot, or the slot
    /// it had before a migration moved it (see `slot_before_migration`).
    pub fn names_card_id(&self, id: i32) -> bool {
        self.slot == id || self.local_slot == id || self.slot_before_migration == Some(id)
    }
}

#[derive(Debug, Clone, Default)]
pub struct CardInfo {
    /// Hash of the card data this was parsed from (everything after IEND) and of the parse mode: two infos with the
    /// same digest and outfit say the same. View memos of stages that read many fields key on it (extract.rs).
    pub source_digest: u64,
    pub marker: String,
    pub lastname: String,
    pub firstname: String,
    pub nickname: String,
    pub head_id: i32,
    /// Set by the head stage when the head this card names could not be drawn (its bundle is not in the archive
    /// that declares it, or its prefab is not in that bundle), so the vanilla head is worn instead.
    ///
    /// **One value decides both halves.** The face texture, the skin source and the makeup composite all read the
    /// head's list row for `MainTex`/`ColorMaskTex`, and that row belongs to the head mod: taken while the vanilla
    /// head is being drawn, it paints a texture built for other UVs onto the vanilla face -- what the packaged
    /// build drew on `Koikatu_F_20230402223052486_Haruno Chika.png`, a face of costume fragments (2026-12-17).
    /// The original reaches the same pairing from the other side: a head it cannot load falls back to `defaultId`
    /// and then row 0, and `CreateFaceTexture` reads that row (`ChaControl.cs:6721`, `:8576-8591`, `:3582-3588`).
    pub head_mod_not_drawn: bool,
    pub hair_ids: [i32; 4],
    /// ChaFileHair.glossId selects category mt_hairgloss (433).
    pub hair_gloss_id: i32,
    /// ChaFileHair.parts pos/rot/scl/length (index = HairKind).
    pub hair_parts: [HairPart; 4],
    pub shape_face: Vec<f32>,
    pub shape_body: Vec<f32>,
    pub bust_softness: f32,
    pub bust_weight: f32,
    pub collider_overrides: crate::dbone::game_colliders::CardOverrides,
    /// DynamicBoneEditor (`com.deathweasel.bepinex.dynamicboneeditor` AccessoryDynamicBoneData): per outfit, accessory
    /// slot and DynamicBone root name, the parameters the maker changed (None keeps the prefab value).
    pub dynamic_bone_edits: Vec<crate::dbone::DynamicBoneEdit>,
    pub clothes_ids: Vec<i32>,
    /// ChaFileClothes.parts[i].emblemeId / emblemeId2.
    pub clothes_emblem_ids: Vec<[i32; 2]>,
    /// 每件衣服的两个徽章栏位**在不在卡里**（`emblemeId`／`emblemeId2`）。
    /// `clothes_emblem_ids` 把「栏位在且为 0」与「栏位根本不在」都折成 0 ⇒ 读數分不出
    /// **「卡没指定徽章」** 与 **「这张卡的格式没有这个栏位」**。行为不靠它（两者都是不载），
    /// 它只让那一行说得出是哪一种。
    pub clothes_emblem_field_present: Vec<[bool; 2]>,
    /// Options 1／2 hidden, per clothes kind, as `ChaControl.DrawOption` reads them: `parts[i].hideOpt`, but the bra
    /// from `hideBraOpt` and the shorts from `hideShortsOpt`.
    pub clothes_hide_opt: Vec<[bool; 2]>,
    /// ChaFileClothes.parts[0].sleevesType (0..2; `DrawSode` shows `objSleeves0{n+1}` only).
    pub sleeves_type: i32,
    /// ChaFileClothes.parts[i].colorInfo[0..3].baseColor
    pub clothes_colors: Vec<[[f32; 4]; 4]>,
    /// ChaFileClothes.parts[i].colorInfo[0..3] pattern / patternColor / tiling.
    pub clothes_patterns: Vec<[ClothesColorPattern; 4]>,
    pub sub_parts_id: Vec<i32>,
    pub hair_color: [f32; 4],
    pub skin_color: [f32; 4],
    pub clothes_color: [f32; 4],
    pub eye_color: [f32; 4],
    pub eye_sub_color: [f32; 4],
    pub eyebrow_color: [f32; 4],
    pub eyeline_color: [f32; 4],
    pub accessory: Vec<AccPart>,
    pub resolves: Vec<ResolveInfo>,
    pub nip_id: i32,
    pub nip_color: [f32; 4],
    pub nip_gloss_power: f32,
    pub areola_size: f32,
    pub underhair_id: i32,
    pub underhair_color: [f32; 4],
    pub skin_sub_color: [f32; 4],
    /// ChaControl.CreateBodyTexture writes this as `_Color5`; mask blue selects nail tint.
    pub nail_color: [f32; 4],
    /// ChaFileParameter.sex: 0 = male, 1 = female (ChaInfo/ChaControl).
    pub sex: i32,
    /// ChaFileParameter.exType: the male variant (1 = the "Ex" male the paired scenes use; females are always 0).
    /// ChaControl.ChangeSettingHairGlossMask leaves `_HairGloss` alone for that male, so his hair keeps the gloss
    /// mask its own bundle ships.
    pub ex_type: i32,
    /// Custom.body.typeBone (0 = vanilla bone layout).
    pub type_bone: i32,
    /// The Pushup setting of the garments this outfit wears, already in `shape_body` (`unpushed_body` before it). A
    /// session pushes the sliders the editor sends with it again (`OkSession::shaping_body`).
    pub pushup: Option<PushupCloth>,
    pub unpushed_body: Option<Vec<f32>>,
    /// Status.nipStandRate blends body shape index 13.
    pub nip_stand_rate: f32,
    /// ChaFileStatus.eyesOpenMax; the saved status can be 1, while ChaControl
    /// separately limits the actual eye FBS controller to .92.
    pub eyes_open_max: f32,
    /// ChaFileStatus.eyebrowOpenMax, clamped to [0,1] by ChaControl.
    pub eyebrow_open_max: f32,
    pub eyes_blink: bool,
    /// ChaFileStatus.hohoAkaRate. `ChangeHohoAkaRate` sets `_overcolor2.a =
    /// lerp(0, 0.2, rate)` on `matDraw` (ChaControl.cs:7820).
    pub hoho_aka_rate: f32,
    /// The outfit wears a makeup of its own (enableMakeup): the face's base makeup is not the one drawn.
    pub outfit_makeup: bool,
    /// ChaFileStatus.skinTuyaRate blends saved body gloss towards 1.
    pub skin_tuya_rate: f32,
    /// ChaFileStatus.tearsLv: 0 none, 1..3 the small / medium / large tears object (ChaControl.ChangeTearsLv).
    pub tears_lv: i32,
    /// ChaFileStatus.coordinateType: the outfit the character wears (-1: not saved).
    /// ChaFileStatus face: eyebrow / eyes / mouth pattern, eye and neck look pattern (-1: not in the card).
    pub status_eyebrow_ptn: i32,
    pub status_eyes_ptn: i32,
    pub status_mouth_ptn: i32,
    pub status_eyes_look_ptn: i32,
    pub status_neck_look_ptn: i32,
    pub status_coordinate: i32,
    /// ChaFileStatus.shoesType: 0 indoor (slot 7), 1 outdoor (slot 8). Both slots are category 112 and only one
    /// is ever drawn (`ChaControl:1575`), so this decides which. The default is **the card's game's**: 0 for
    /// Koikatsu 1, 1 for Sunshine. A KK card's Status block is never read (that game does not read it either,
    /// see the `"Status"` arm of `parse_card_bytes_mode_cached`), so for a KK card this stays 0.
    pub status_shoes_type: u8,
    /// ChaFileStatus.clothesState: per clothes part, 0 on, 1 half, 2/3 off (empty: not saved).
    pub status_clothes: Vec<u8>,
    /// ChaFileStatus.showAccessory: per accessory slot (20), whether it is shown.
    pub show_accessory: Vec<bool>,
    /// ChaFileStatus.siruLv: fluid level 0..2 per part (face, chest front, chest back, lower front, lower back).
    pub siru_lv: [i32; 5],
    // Face part ids / colors needed to resolve per-mesh textures (ChaControl).
    pub white_id: i32,
    pub eyebrow_id: i32,
    pub eyeline_up_id: i32,
    pub eyeline_down_id: i32,
    pub nose_id: i32,
    pub pupil_ids: [i32; 2],
    /// ChaFileFace.pupilWidth/Height/X/Y (defaults 0.9/0.9/0.5/0.5).
    pub pupil_width: f32,
    pub pupil_height: f32,
    pub pupil_x: f32,
    pub pupil_y: f32,
    pub lip_line_id: i32,
    /// ChaControl activates RefObjKey.ObjDoubleTooth from this saved face flag.
    pub double_tooth: bool,
    pub mole_id: i32,
    pub mole_color: [f32; 4],
    /// ChaFileFace.moleLayout (default 0.5,0.5,0,0.5).
    pub mole_layout: [f32; 4],
    pub paint_layouts: [[f32; 4]; 2],
    pub body_paint_ids: [i32; 2],
    pub body_paint_layout_ids: [i32; 2],
    pub body_paint_colors: [[f32; 4]; 2],
    pub body_paint_layouts: [[f32; 4]; 2],
    pub pupils: [PupilInfo; 2],
    pub hl_up_id: i32,
    pub hl_down_id: i32,
    pub hl_up_color: [f32; 4],
    pub hl_down_color: [f32; 4],
    pub hl_up_y: f32,
    pub hl_down_y: f32,
    pub hl_up_x: f32,
    pub hl_down_x: f32,
    /// ChaFileFace.foregroundEyes / foregroundEyebrow (`ChaControl.SetForegroundEyesAndEyebrow`):
    /// 0 = follow the player's own config (`EtceteraSystem.ForegroundEyes/Eyebrow`, both `false` in a fresh
    /// install), 1 = force off, 2 = force on. "On" makes `ChaForegroundComponent.SetForeground` flip the
    /// `SetRenderQueue_Custom.isSetQueue` of the eye meshes (`cf_O_eyeline`, `cf_O_eyeline_low`,
    /// `cf_Ohitomi_L/R`, `cf_Ohitomi_L02/R02`, `cf_O_gag_eye_00..02`) or the eyebrow (`cf_O_mayuge`),
    /// which swaps each material's render queue from `m_queuesBackup` to `m_queues` so they draw over hair.
    pub foreground_eyes: i32,
    pub foreground_eyebrow: i32,
    pub detail_id: i32,
    /// ChaFileBody.detailId / detailPower drive Koikano/main_skin's
    /// `_NormalMapDetail` and `_DetailNormalMapScale` (ChaControl.cs:4807).
    pub body_detail_id: i32,
    pub body_detail_power: f32,
    /// ChaControl writes these to the body draw material, before MaterialEditor.
    pub skin_gloss_power: f32,
    pub nail_gloss_power: f32,
    /// Face draw values, distinct from the create-face texture parameters.
    pub face_detail_power: f32,
    pub cheek_gloss_power: f32,
    pub lip_gloss_power: f32,
    /// ChaControl.VisibleAddBodyLine overwrites cf_m_body._linetexon.
    pub body_draw_add_line: bool,
    pub white_base_color: [f32; 4],
    pub white_sub_color: [f32; 4],
    pub lip_line_color: [f32; 4],
    pub eye_hi_color: [f32; 4],
    pub cheek_id: i32,
    pub cheek_color: [f32; 4],
    pub paint_ids: [i32; 2],
    pub paint_colors: [[f32; 4]; 2],
    pub eyeshadow_id: i32,
    pub eyeshadow_color: [f32; 4],
    pub lip_id: i32,
    pub lip_color: [f32; 4],
    /// UncensorSelector BodyGUID (mod body replacement), e.g. "SAC.innie".
    pub body_guid: Option<String>,
    /// UncensorSelector PenisGUID / BallsGUID. Empty means the config default.
    pub penis_guid: Option<String>,
    pub balls_guid: Option<String>,
    /// UncensorSelector `DisplayPenis` / `DisplayBalls`: **whether the part is shown at all**, which is not the
    /// same question as which one. The card carries them only when it was saved with a value; `None` means the
    /// plugin's default for the character's sex (`mods::genital_displayed_with`).
    pub display_penis: Option<bool>,
    pub display_balls: Option<bool>,
    /// ChaFileParameter values UncensorSelector folds into its stable random seed.
    pub personality: i32,
    pub birth_day: i32,
    /// `voicePitch` when the card has it, otherwise `voiceRate`.
    pub voice_pitch: f32,
    /// ABM/ABMX per-bone modifiers from `KKABMPlugin.ABMData`.
    pub abm: Vec<crate::abmx::AbmBone>,
    pub pregnancy:crate::pregnancy::Settings,
    /// KK_InvisibleBody `Visible = false`: only clothes and accessories are drawn.
    pub invisible_body: bool,
    /// KSOX skin overlays: (coordinate index, KoikatsuSkinOverlayType) -> PNG.
    /// Types: 1 BodyOver, 2 FaceOver, 3 BodyUnder, 4 FaceUnder (KoikatsuCard.cs).
    pub ksox: std::collections::HashMap<(i32, i32), Vec<u8>>,
    /// KCOX BodyMask/BraMask/InnerMask replace Material.SetTexture inputs.
    pub clothes_masks: std::collections::HashMap<(i32, String), Vec<u8>>,
    /// KCOX component-name keyed albedo layers; Override clears the RT first.
    pub clothes_overlays: std::collections::HashMap<(i32, String), (Vec<u8>, bool)>,
    /// Number of outfit coordinate slots in the card (`Coordinate` array).
    pub coordinate_count: usize,
    /// Which outfit this copy was parsed for. The clothes, sub-part and accessory blocks here are that outfit's,
    /// and a resolve for one of them is stored under an `outfit<N>.` property, so the number has to travel with
    /// the parsed card (`id_slots_all`); `coordinate_count` says how many there are, not which one this is.
    pub outfit_index: i32,
    /// **KKS_ClothingUnlocker** (`com.deathweasel.bepinex.clothingunlocker`, `ClothingUnlocked`: `Dictionary<int,bool>`
    /// keyed by outfit) says this outfit is unlocked: while its clothes load, the plugin answers every list row's
    /// `Coordinate`, `NotBra` and `HideShorts` with "0" (`ClothingUnlocker.Hooks.CheckOverride`, KeyType 8/46/106). A
    /// one-piece bra (`Coordinate` 2) then no longer hides the shorts: Klukai's `スカートワンピース` with `ショーツ6`
    /// in the game (2026-12-22, `Saved/Tests/Mig1222b/Card0.json.clothes.tsv`: `notShorts=False`).
    pub clothing_unlocked: bool,
    /// Material Editor `RendererProperties.Enabled == 0`.
    /// `(object_type, coordinate, slot, renderer name lowercased)`.
    /// ObjectType: 1 clothing, 2 accessory, 3 hair, 4 character.
    pub me_renderer_off: std::collections::HashSet<(i32, i32, i32, String)>,
    pub me_renderer_on: std::collections::HashSet<(i32, i32, i32, String)>,
    pub(crate) me_renderer_modes: BTreeMap<(i32, i32, i32, String, i32), i32>,
    /// Material Editor `MaterialTexturePropertyList` resolved against
    /// `TextureDictionary`. Key is
    /// `(object_type, coordinate, slot, material lower, property lower)`.
    /// These PNGs are what the running material samples (SetTexture), not the
    /// list-item source the create-RT would have blitted.
    pub me_tex: MeTexMap,
    /// Material Editor `MaterialColorPropertyList`. Key matches `me_tex`
    /// without the texture id: `(object_type, coordinate, slot, material, property)`.
    pub me_color: MeColorMap,
    /// Material Editor `MaterialShaderList`: the runtime shader and optional
    /// render queue, keyed by object type, coordinate, slot and material.
    pub me_shader: MeShaderMap,
    /// Material Editor `MaterialCopyList`, replayed before shader and texture
    /// overrides. A copy adds another material pass over the same renderer.
    pub me_copies: Vec<MeMaterialCopy>,
    pub me_names: Vec<MeMaterialName>,
    pub me_keywords: std::collections::HashMap<(i32, i32, i32, String), Vec<(String, bool)>>,
    /// Material Editor numeric properties. The plugin stores their values as strings.
    pub me_float: MeFloatMap,
    /// HairAccessoryCustomizer `HairAccessories`: `(coordinate, slot)`.
    /// Coordinate-level `CoordinateHairAccessories` overrides the current outfit.
    pub hair_acc: std::collections::HashMap<(i32, i32), HairAccessoryInfo>,
    pub edit_fangs: Option<[f32; 4]>,
    pub clothes_blend_shapes: std::collections::HashMap<(i32, i32, i32), [f32; 4]>,
    pub acc_state_sync: crate::card_plugins::AccStateSyncData,
}

/// `(object_type, coordinate, slot, material, property) -> shader color`.
pub type MeColorMap = std::collections::HashMap<(i32, i32, i32, String, String), [f32; 4]>;

/// `(object_type, coordinate, slot, material, property) -> PNG`.
pub type MeTexMap = std::collections::HashMap<(i32, i32, i32, String, String), std::sync::Arc<Vec<u8>>>;
pub type MeShaderMap = std::collections::HashMap<(i32, i32, i32, String), (String, Option<i32>)>;
pub type MeFloatMap = std::collections::HashMap<(i32, i32, i32, String, String), f32>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeMaterialCopy {
    pub object_type: i32,
    pub coordinate: i32,
    pub slot: i32,
    pub source: String,
    pub copy: String,
}

#[derive(Debug, Clone)]
pub struct MeMaterialName {
    pub object_type: i32,
    pub coordinate: i32,
    pub slot: i32,
    pub renderer: String,
    pub source: String,
    pub name: String,
}

pub(crate) fn me_mat_key(name: &str) -> String {
    // MaterialEditor's NameFormatted removes the suffix text, not its leading
    // separator. An instance marker before a modded material's hash therefore
    // leaves a significant space ("HairF _(<hash>)d").
    let key = name.to_ascii_lowercase()
        .replace("(instance)", "")
        .replace(" instance", "")
        .trim()
        .to_string();
    // **The body's draw material and the body renderer's material are one material here.** KK keeps two:
    // `CustomTextureControl` composites from a sex-dependent *draw* material (`ChaControl.cs:8837`:
    // `cm_m_body` for male, `cf_m_body` for female) while the `o_body_a` renderer carries `cf_m_body` on
    // both sexes -- and a card's MaterialEditor entries address the renderer's name. We deliver the draw
    // material as the body's only material (`extract.rs:739`, which logs `replaced=<none>`), so on a male
    // card every body colour and float override used to miss: c12 carries `cf_m_body` entries with
    // `1st_shadecolor`/`2nd_shadecolor` and no `cm_m_body` entry at all, and the original applies them
    // (B line, 2026-12-11). On a female card the two names coincide, which is why this read as correct.
    // Normalised here because this function *is* the ME match key, so both sides of the comparison pass
    // through it; the alternative -- reading the renderer's own material -- would change which shader
    // family the body is delivered on, so it needs its own measurement first.
    if key == "cm_m_body" { return "cf_m_body".to_string(); }
    key
}

#[derive(Debug, Clone)]
pub struct ClothesColorPattern {
    /// ChaFileClothes.PartsInfo.ColorInfo.pattern (cat 430 id; 0 = none).
    pub pattern: i32,
    pub pattern_color: [f32; 4],
    /// create_topN DXBC uses `20 - 19 * tiling` (no saturation).
    pub tiling: [f32; 2],
    pub offset: [f32; 2],
    pub rotate: f32,
}

impl Default for ClothesColorPattern {
    fn default() -> Self {
        Self {
            pattern: 0,
            pattern_color: [1.0, 1.0, 1.0, 1.0],
            tiling: [0.0, 0.0],
            offset: [0.5, 0.5],
            rotate: 0.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HairPart {
    pub id: i32,
    /// ChaControl.ChangeShakeHair disables prefab DynamicBone when true.
    pub no_shake: bool,
    pub length: f32,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scl: [f32; 3],
    /// ChaFileHair.parts.baseColor → shader `_Color`.
    pub color: [f32; 4],
    /// `_Color2`
    pub start_color: [f32; 4],
    /// `_Color3`
    pub end_color: [f32; 4],
    /// ChaFileHair.parts.outlineColor → `_LineColor`.
    pub outline_color: [f32; 4],
    /// ChaFileHair.parts.glossColor → `_GlossColor`.
    pub gloss_color: [f32; 4],
    /// Base, start and end colour as the card has them; what is drawn follows from them (`settle`).
    pub(crate) raw: [Option<[f32; 4]>; 3],
    /// What a card without a usable one of those names instead (older keys).
    pub(crate) other: Option<[f32; 4]>,
}
impl HairPart {
    /// `color`, `start_color` and `end_color` from what the card has; the colour it is known by.
    pub(crate) fn settle(&mut self) -> Option<[f32; 4]> {
        let white = [1.0; 4];
        (self.color, self.start_color, self.end_color) = (self.raw[0].unwrap_or(white), self.raw[1].unwrap_or(white), self.raw[2].unwrap_or(white));
        let sum = |c: [f32; 4]| c[0] + c[1] + c[2];
        let picked = pick_hair_color(&self.raw, self.other);
        if let Some(col) = picked {
            for c in [&mut self.color, &mut self.start_color, &mut self.end_color] { if sum(*c) < 0.04 { *c = col; } }
        }
        // ChangeSettingHairColor always writes all three; missing channels
        // copy baseColor so GetDiffuse does not lerp toward default white.
        for c in [&mut self.start_color, &mut self.end_color] { if sum(*c) > 2.94 { *c = self.color; } }
        picked
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PupilInfo {
    pub id: i32,
    pub base_color: [f32; 4],
    pub sub_color: [f32; 4],
    pub grad_mask_id: i32,
    pub grad_blend: f32,
    pub grad_offset_y: f32,
    pub grad_scale: f32,
}

impl Default for PupilInfo {
    fn default() -> Self {
        Self {
            id: 0,
            base_color: [0.32, 0.55, 0.88, 1.0],
            sub_color: [0.32, 0.55, 0.88, 1.0],
            grad_mask_id: 0,
            grad_blend: 0.0,
            grad_offset_y: 0.5,
            grad_scale: 0.5,
        }
    }
}

impl Default for HairPart {
    fn default() -> Self {
        Self {
            id: 0,
            no_shake: false,
            length: 0.0,
            pos: [0.0; 3],
            rot: [0.0; 3],
            scl: [1.0, 1.0, 1.0],
            color: [1.0, 1.0, 1.0, 1.0],
            start_color: [1.0, 1.0, 1.0, 1.0],
            end_color: [1.0, 1.0, 1.0, 1.0],
            outline_color: [0.0, 0.0, 0.0, 1.0],
            gloss_color: [217.0 / 255.0, 217.0 / 255.0, 217.0 / 255.0, 1.0],
            raw: [None; 3],
            other: None,
        }
    }
}

/// `addMove[j, 0/1/2]` for one of `N_move` (j=0) / `N_move2` (j=1).
/// `UpdateAccessoryMoveFromInfo` writes position×0.01, euler, scale.
#[derive(Debug, Clone, Copy)]
pub struct AccMove {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scale: [f32; 3],
}

impl Default for AccMove {
    fn default() -> Self {
        Self {
            pos: [0.0; 3],
            rot: [0.0; 3],
            scale: [1.0, 1.0, 1.0],
        }
    }
}

/// HairAccessoryCustomizer `HairAccessoryInfo` (MessagePack keys).
#[derive(Debug, Clone, Copy)]
pub struct HairAccessoryInfo {
    pub color_match: bool,
    pub hair_gloss: bool,
    pub outline_color: [f32; 4],
    pub accessory_color: [f32; 4],
    pub hair_length: f32,
    pub gloss_color: [f32; 4],
}

impl Default for HairAccessoryInfo {
    fn default() -> Self {
        Self {
            color_match: true,
            hair_gloss: true,
            outline_color: [0.0, 0.0, 0.0, 1.0],
            accessory_color: [1.0, 0.0, 0.0, 1.0],
            hair_length: 0.0,
            gloss_color: [0.8490566, 0.8490566, 0.8490566, 1.0],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AccPart {
    pub type_id: i32,
    pub id: i32,
    pub hide_category: i32,
    /// ChaControl.ChangeShakeAccessory disables prefab DynamicBone when true.
    pub no_shake: bool,
    pub parent_key: String,
    /// j=0 mirror of `add_move[0]` (existing call sites).
    pub add_pos: [f32; 3],
    pub add_rot: [f32; 3],
    pub add_scale: [f32; 3],
    /// `addMove[j]` for `N_move` / `N_move2`.
    pub add_move: [AccMove; 2],
    /// ChaFileAccessory.parts.color[0] -> `_Color`
    pub color: [f32; 4],
    /// ChaFileAccessory.parts.color[1] -> `_Color2`
    pub color2: [f32; 4],
    /// ChaFileAccessory.parts.color[2] -> `_Color3`
    pub color3: [f32; 4],
    /// ChaFileAccessory.parts.color[3] -> `_Color4` (rendAlpha)
    pub color4: [f32; 4],
}

fn vec4(v: &Value) -> [f32; 4] {
    if let Some(a) = v.as_array() {
        return [
            a.first().map(as_f32).unwrap_or(0.0),
            a.get(1).map(as_f32).unwrap_or(0.0),
            a.get(2).map(as_f32).unwrap_or(0.0),
            a.get(3).map(as_f32).unwrap_or(0.0),
        ];
    }
    [
        map_get(v, "x").map(as_f32).unwrap_or(0.0),
        map_get(v, "y").map(as_f32).unwrap_or(0.0),
        map_get(v, "z").map(as_f32).unwrap_or(0.0),
        map_get(v, "w").map(as_f32).unwrap_or(0.0),
    ]
}

fn vec3(v: &Value) -> [f32; 3] {
    if let Some(a) = v.as_array() {
        return [
            a.first().map(as_f32).unwrap_or(0.0),
            a.get(1).map(as_f32).unwrap_or(0.0),
            a.get(2).map(as_f32).unwrap_or(0.0),
        ];
    }
    [
        map_get(v, "x").map(as_f32).unwrap_or(0.0),
        map_get(v, "y").map(as_f32).unwrap_or(0.0),
        map_get(v, "z").map(as_f32).unwrap_or(0.0),
    ]
}

fn read_u32_be(data: &[u8], pos: usize) -> Option<u32> {
    if pos + 4 > data.len() {
        return None;
    }
    Some(u32::from_be_bytes(data[pos..pos + 4].try_into().ok()?))
}

pub(crate) fn find_iend_end(data: &[u8]) -> Option<usize> {
    if data.len() < 8 {
        return None;
    }
    let mut pos = 8usize;
    while pos + 12 <= data.len() {
        let length = read_u32_be(data, pos)? as usize;
        let typ = &data[pos + 4..pos + 8];
        let next = pos.checked_add(12)?.checked_add(length)?;
        if next > data.len() {
            return None;
        }
        pos = next;
        if typ == b"IEND" {
            return Some(pos);
        }
    }
    None
}

fn read_7bit(cur: &mut Cursor<&[u8]>) -> Result<u32, String> {
    use std::io::Read;
    let mut result: u32 = 0;
    let mut shift = 0;
    for _ in 0..5 {
        let mut b = [0u8; 1];
        cur.read_exact(&mut b).map_err(|_| "eof 7bit")?;
        result |= u32::from(b[0] & 0x7f) << shift;
        if b[0] & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
    }
    Err("7bit overflow".into())
}

pub(crate) fn read_dotnet_string(cur: &mut Cursor<&[u8]>) -> Result<String, String> {
    use std::io::Read;
    let n = read_7bit(cur)? as usize;
    let mut buf = vec![0u8; n];
    cur.read_exact(&mut buf).map_err(|_| "eof string")?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

pub(crate) fn read_i32_le(cur: &mut Cursor<&[u8]>) -> Result<i32, String> {
    use std::io::Read;
    let mut b = [0u8; 4];
    cur.read_exact(&mut b).map_err(|_| "eof i32")?;
    Ok(i32::from_le_bytes(b))
}

pub(crate) fn read_i64_le(cur: &mut Cursor<&[u8]>) -> Result<i64, String> {
    use std::io::Read;
    let mut b = [0u8; 8];
    cur.read_exact(&mut b).map_err(|_| "eof i64")?;
    Ok(i64::from_le_bytes(b))
}

pub(crate) fn map_get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    let map = v.as_map()?;
    for (k, val) in map {
        if k.as_str() == Some(key) {
            return Some(val);
        }
        if let Some(n) = k.as_i64() {
            if n.to_string() == key {
                return Some(val);
            }
        }
    }
    None
}

fn as_i32(v: &Value) -> i32 {
    v.as_i64().unwrap_or(0) as i32
}

fn as_str(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn as_f32(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn float_array(v: &Value) -> Vec<f32> {
    v.as_array()
        .map(|a| a.iter().map(as_f32).collect())
        .unwrap_or_default()
}

fn parse_resolve_blob(bytes: &[u8], out: &mut Vec<ResolveInfo>) {
    let val = rmpv::decode::read_value(&mut Cursor::new(bytes)).ok();
    let Some(val) = val else {
        return;
    };
    // **Trim the GUID the card wrote.** Cards carry stray whitespace around the ModID (`"Morimiya "`,
    // `"[YueFengyu]柊筱娅 "`), and every lookup downstream is an EXACT match, so the index answers
    // "no archive of this installation declares it" about a zipmod sitting in `mods/` -- the item then goes
    // missing with the reader saying the mod is not installed (2026-12-17, measured on two mods over three
    // cards). Only the ends: a GUID may legitimately contain spaces inside it.
    let mod_id = map_get(&val, "ModID").map(as_str).unwrap_or_default().trim().to_string();
    if mod_id.is_empty() {
        return;
    }
    out.push(ResolveInfo {
        mod_id,
        slot: map_get(&val, "Slot").map(as_i32).unwrap_or(0),
        local_slot: map_get(&val, "LocalSlot").map(as_i32).unwrap_or(0),
        property: map_get(&val, "Property").map(as_str).unwrap_or_default(),
        category_no: map_get(&val, "CategoryNo").map(as_i32).unwrap_or(0),
        name: map_get(&val, "Name").map(as_str).unwrap_or_default(),
        migrated_from: None, slot_before_migration: None, by_number: false
    });
}

pub(crate) fn parse_kkex(val: &Value, out: &mut Vec<ResolveInfo>) {
    const KEYS: &[&str] = &[
        "com.bepis.sideloader.universalautoresolver",
        "EC.Core.Sideloader.UniversalAutoResolver",
    ];
    let Some(plugin) = KEYS.iter().find_map(|k| map_get(val, k)) else {
        return;
    };
    let data = if let Some(arr) = plugin.as_array() {
        arr.get(1)
    } else {
        map_get(plugin, "1").or(Some(plugin))
    };
    let Some(data) = data else {
        return;
    };
    let Some(info) = map_get(data, "info") else {
        return;
    };
    let Some(arr) = info.as_array() else {
        return;
    };
    for item in arr {
        if let Some(bin) = item.as_slice() {
            parse_resolve_blob(bin, out);
        } else if item.is_map() {
            parse_resolve_blob(&rmp_encode(item), out);
        }
    }
}

fn rmp_encode(v: &Value) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = rmpv::encode::write_value(&mut buf, v);
    buf
}

/// Material Editor `RendererPropertyList`. `Property` 0 is `Enabled`;
/// `Value` `"0"` means the game will not draw that renderer.
fn parse_material_editor(
    plugin: &Value,
    out: &mut std::collections::HashSet<(i32, i32, i32, String)>,
) {
    let mut disabled = std::collections::HashSet::new();
    let mut shadows_only = std::collections::HashSet::new();
    if let Some(data) = if let Some(arr) = plugin.as_array() { arr.get(1) } else { map_get(plugin, "1").or(Some(plugin)) } {
        let inner = map_get(data, "data").unwrap_or(data);
        if let Some(bin) = map_get(inner, "RendererPropertyList").and_then(|v| v.as_slice()) {
            if let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) {
                if let Some(arr) = list.as_array() {
                    for item in arr {
                        let prop = map_get(item, "Property").and_then(|x| x.as_i64()).unwrap_or(-1);
                        if prop != 0 && prop != 1 { continue; }
                        let val = map_get(item, "Value").and_then(|x| x.as_str()).unwrap_or("");
                        let ot = map_get(item, "ObjectType").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        let coord = map_get(item, "CoordinateIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        let slot = map_get(item, "Slot").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        let name = map_get(item, "RendererName").and_then(|x| x.as_str()).unwrap_or("").trim().to_ascii_lowercase();
                        if name.is_empty() { continue; }
                        let key = (ot, coord, slot, name);
                        if prop == 0 {
                            if val == "0" { disabled.insert(key); } else { disabled.remove(&key); }
                        } else if val == "3" {
                            shadows_only.insert(key);
                        } else {
                            shadows_only.remove(&key);
                        }
                    }
                }
            }
        }
    }
    out.extend(disabled);
    out.extend(shadows_only);
    if !out.is_empty() && card_diagnostics_enabled() {
        // **Which ones**, not just how many: a count cannot be acted on. 拾光's two white puff sleeves are missing
        // from her upper arms and this line said `off 7` without naming one of the seven (2026-12-17).
        let mut names: Vec<String> = out.iter().map(|(ot, coord, slot, name)| format!("{ot}/{coord}/{slot} {name}")).collect();
        names.sort();
        eprintln!("ok-extract: material editor renderer off {}: {}", out.len(), names.join(", "));
    }
}
fn parse_material_editor_visibility(plugin:&Value,out:&mut std::collections::HashSet<(i32,i32,i32,String)>,requested:&str) {
    let data = if let Some(arr) = plugin.as_array() {
        arr.get(1)
    } else {
        map_get(plugin, "1").or(Some(plugin))
    };
    let Some(data) = data else {
        return;
    };
    let inner = map_get(data, "data").unwrap_or(data);
    let Some(bin) = map_get(inner, "RendererPropertyList").and_then(|v| v.as_slice()) else {
        return;
    };
    let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) else {
        return;
    };
    let Some(arr) = list.as_array() else {
        return;
    };
    for item in arr {
        let prop = map_get(item, "Property").and_then(|x| x.as_i64()).unwrap_or(-1);
        let val = map_get(item, "Value").and_then(|x| x.as_str()).unwrap_or("");
        if prop != 0 || val != requested {
            continue;
        }
        let ot = map_get(item, "ObjectType").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let coord = map_get(item, "CoordinateIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let slot = map_get(item, "Slot").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let name = map_get(item, "RendererName")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        out.insert((ot, coord, slot, name));
    }
    if !out.is_empty() && card_diagnostics_enabled() {
        eprintln!("ok-extract: material editor renderer off {}", out.len());
    }
}

fn material_editor_renderer_modes(plugin: &Value) -> BTreeMap<(i32, i32, i32, String, i32), i32> {
    let data = plugin.as_array().and_then(|a| a.get(1)).or_else(|| map_get(plugin, "1")).unwrap_or(plugin);
    let inner = map_get(data, "data").unwrap_or(data);
    let Some(bytes) = map_get(inner, "RendererPropertyList").and_then(Value::as_slice) else { return BTreeMap::new(); };
    let Ok(Value::Array(rows)) = rmpv::decode::read_value(&mut Cursor::new(bytes)) else { return BTreeMap::new(); };
    rows.iter().filter_map(|row| {
        let number = |key| map_get(row,key).and_then(|v| v.as_i64().and_then(|n| i32::try_from(n).ok()).or_else(||v.as_str()?.parse().ok()));
        let mode = number("Property")?;
        if !(1..=4).contains(&mode) { return None; }
        let value = number("Value").filter(|v|(0..=if mode==1{3}else{1}).contains(v))?;
        let name = map_get(row,"RendererName")?.as_str()?.trim().to_ascii_lowercase();
        if name.is_empty() { return None; }
        Some(((number("ObjectType")?, number("CoordinateIndex")?, number("Slot")?, name, mode),value))
    }).collect()
}

/// DynamicBoneEditor's `AccessoryDynamicBoneData`: a MessagePack list of DynamicBoneData
/// (`CoordinateIndex`, `Slot`, `BoneName` = the component's m_Root name, and the edited `FreezeAxis`, `Weight`,
/// `Damping`, `Elasticity`, `Stiffness`, `Inertia`, `Radius`; nil keeps the prefab value; `*Original` is undo data).
fn parse_dynamic_bone_editor(data: &Value) -> Vec<crate::dbone::DynamicBoneEdit> {
    let Some(raw) = map_get(data, "AccessoryDynamicBoneData") else { return Vec::new() };
    let decoded = match raw.as_slice() { Some(bytes) => rmpv::decode::read_value(&mut Cursor::new(bytes)).ok(), None => Some(raw.clone()) };
    let Some(Value::Array(rows)) = decoded else { return Vec::new() };
    let number = |row: &Value, key: &str| map_get(row, key).and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|i| i as f64))).map(|v| v as f32);
    rows.iter().filter_map(|row| Some(crate::dbone::DynamicBoneEdit {
        coordinate: map_get(row, "CoordinateIndex")?.as_i64()? as i32,
        slot: map_get(row, "Slot")?.as_i64()? as i32,
        bone: map_get(row, "BoneName")?.as_str()?.to_owned(),
        freeze_axis: map_get(row, "FreezeAxis").and_then(Value::as_i64).map(|a| a.clamp(0, 3) as usize),
        weight: number(row, "Weight"),
        damping: number(row, "Damping"),
        elasticity: number(row, "Elasticity"),
        stiffness: number(row, "Stiffness"),
        inertia: number(row, "Inertia"),
        radius: number(row, "Radius"),
    })).collect()
}

/// KK_InvisibleBody's PluginData `{"Visible": bool}` (InvisibleBody 1.4 writes it only when hidden; older versions
/// wrote `true` too).
fn invisible_body(plugin: &Value) -> bool {
    me_plugin_data(plugin).and_then(|d| map_get(d, "Visible")).and_then(Value::as_bool) == Some(false)
}

/// KKS_ClothingUnlocker's `ClothingUnlocked` for one outfit: the PluginData holds a MessagePack `Dictionary<int,bool>`
/// (as bytes) keyed by coordinate index; an outfit not in it is locked (`ClothingUnlockerController.GetClothingUnlocked`).
fn clothing_unlocked_for(plugin: &Value, outfit: i32) -> bool {
    let Some(data) = me_plugin_data(plugin) else { return false };
    let Some(raw) = map_get(data, "ClothingUnlocked") else { return false };
    let decoded;
    let dict = match raw.as_slice() {
        Some(bytes) => { let Some(v) = read_msgpack(bytes) else { return false }; decoded = v; &decoded }
        None => raw,
    };
    dict.as_map().is_some_and(|m| m.iter().any(|(k, v)| k.as_i64() == Some(outfit as i64) && v.as_bool() == Some(true)))
}

pub(crate) fn me_plugin_data<'a>(plugin: &'a Value) -> Option<&'a Value> {
    let data = if let Some(arr) = plugin.as_array() {
        arr.get(1)
    } else {
        map_get(plugin, "1").or(Some(plugin))
    }?;
    Some(map_get(data, "data").unwrap_or(data))
}

// KKS Pushup saves the original body sliders in Pushup_BodyData.  On reload it
// writes the effective sliders back to ChaFileBody before ShapeBodyInfoFemale
// evaluates its animation keys (PushupController.RecalculateBody).  The PNG's
// shapeValueBody is therefore not the shape worn with outfit 0.
const PUSHUP_SHAPE_KEYS: [&str; 10] = [
    "Size", "VerticalPosition", "HorizontalAngle", "HorizontalPosition",
    "VerticalAngle", "Depth", "Roundness", "AreolaDepth", "NippleWidth", "NippleDepth",
];

#[derive(Debug, Clone, Copy)]
pub struct PushupCloth {
    shape: [f32; 10],
    firmness: f32,
    lift: f32,
    together: f32,
    squeeze: f32,
    center: f32,
    enabled: bool,
    flatten: bool,
    advanced: bool,
}

fn pushup_shape(v: &Value, fallback: &[f32]) -> [f32; 10] {
    let mut out = [0.5; 10];
    for (i, key) in PUSHUP_SHAPE_KEYS.iter().enumerate() {
        out[i] = map_get(v, key).map(as_f32)
            .or_else(|| fallback.get(i + 4).copied()).unwrap_or(0.5);
    }
    out
}

fn pushup_cloth(v: &Value, fallback: &[f32]) -> PushupCloth {
    let num = |key: &str, default: f32| map_get(v, key).map(as_f32).unwrap_or(default);
    let flag = |key: &str, default: bool| map_get(v, key).and_then(Value::as_bool).unwrap_or(default);
    PushupCloth {
        shape: pushup_shape(v, fallback),
        firmness: num("Firmness", 0.9), lift: num("Lift", 0.6),
        together: num("PushTogether", 0.55), squeeze: num("Squeeze", 0.6),
        center: num("CenterNipples", 0.5),
        enabled: flag("EnablePushup", false), flatten: flag("FlattenNipples", true),
        advanced: flag("UseAdvanced", false),
    }
}

fn pushup_value(inner: &Value, key: &str) -> Option<Value> {
    let bytes = map_get(inner, key)?.as_slice()?;
    rmpv::decode::read_value(&mut Cursor::new(bytes)).ok()
}

fn pushup_coord(inner: &Value, key: &str, outfit: i32, fallback: &[f32]) -> Option<PushupCloth> {
    let dict = pushup_value(inner, key)?;
    let entry = dict.as_map()?.iter().find(|(k, _)| k.as_i64() == Some(outfit as i64))?.1.clone();
    Some(pushup_cloth(&entry, fallback))
}

/// Port of PushupController.CalculatePush/CalculatePushFromClothes.  A missing
/// plugin record leaves the original card sliders untouched.  The garments' setting is kept (`CardInfo::pushup`): the
/// sliders the editor sends later are the card's own, and the session pushes them again (`OkSession::shaping_body`).
fn apply_pushup_shape(plugin: &Value, outfit: i32, clothes: &[i32], shape: &mut [f32]) -> Option<PushupCloth> {
    if shape.len() < 14 { return None; }
    let inner = me_plugin_data(plugin)?;
    let base = pushup_value(inner, "Pushup_BodyData")
        .map(|v| pushup_shape(&v, shape)).unwrap_or_else(|| pushup_shape(&Value::Nil, shape));
    let bra = pushup_coord(inner, "Pushup_BraData", outfit, shape)
        .filter(|c| c.enabled && clothes.get(2).copied().unwrap_or(0) != 0);
    let top = pushup_coord(inner, "Pushup_TopData", outfit, shape)
        .filter(|c| c.enabled && clothes.first().copied().unwrap_or(0) != 0);
    let selected = match (bra, top) {
        (None, None) => return None,
        (Some(b), None) => b,
        (None, Some(t)) => t,
        (Some(_), Some(t)) if t.advanced => t,
        (Some(b), Some(_)) if b.advanced => b,
        (Some(b), Some(t)) => PushupCloth {
            firmness: b.firmness.max(t.firmness), lift: b.lift.max(t.lift),
            together: b.together.max(t.together), squeeze: b.squeeze.max(t.squeeze),
            center: b.center.max(t.center), flatten: b.flatten || t.flatten,
            advanced: false, enabled: true, shape: base,
        },
    };
    shape[4..14].copy_from_slice(&selected.push(&base));
    Some(selected)
}

impl PushupCloth {
    /// The breast sliders (body 4..14) worn under these garments, from `base` (the sliders without them).
    fn push(&self, base: &[f32; 10]) -> [f32; 10] {
        if self.advanced { return self.shape; }
        let mut effective = *base;
        effective[1] = base[1].max(self.lift);
        effective[2] = base[2].min(1.0 - self.together);
        effective[3] = base[3].min(1.0 - self.together);
        let depth_limit = 1.0 - self.squeeze;
        if depth_limit < base[5] {
            effective[5] = depth_limit;
            effective[0] = base[0] + (base[5] - depth_limit) / 10.0;
        }
        effective[4] = 0.5 - (0.5 - base[4]) * (1.0 - self.center);
        if self.flatten { effective[7] = 0.0; effective[9] = 0.0; }
        effective
    }
    /// `push` on a whole body slider list (unchanged when it is too short).
    pub fn push_body(&self, shape: &mut [f32]) {
        if shape.len() < 14 { return; }
        let mut base = [0.0; 10];
        base.copy_from_slice(&shape[4..14]);
        shape[4..14].copy_from_slice(&self.push(&base));
    }
}

/// Material Editor stores the textures the maker assigned (`TextureDictionary`
/// id -> PNG) and which material slot they replace
/// (`MaterialTexturePropertyList`). Card hair/eye colours can stay at the
/// list default while these PNGs are what the game actually draws.
fn parse_material_editor_textures(plugin: &Value, out: &mut MeTexMap) {
    parse_material_editor_textures_borrowed(plugin, None, out)
}

type PngDictionary=std::collections::HashMap<i64,std::sync::Arc<Vec<u8>>>;
struct CachedPngDictionary {
    bytes:Vec<u8>,pngs:std::sync::Arc<PngDictionary>,retained_bytes:usize,
}
/// Owned by one editing context. Exact byte equality owns cache reuse; no
/// sampled hash, borrowed pointer, plugin name, or character ID is an identity.
pub(crate) struct PngDictionaryCache {
    entries:std::collections::VecDeque<CachedPngDictionary>,
    budget:usize,limit:usize,retained_bytes:usize,hits:usize,misses:usize,
    pub parse_phases:Vec<(String,[f64;3])>,
}
impl Default for PngDictionaryCache {
    fn default()->Self{Self{entries:Default::default(),budget:128*1024*1024,limit:8,retained_bytes:0,hits:0,misses:0,parse_phases:Vec::new()}}
}
impl PngDictionaryCache {
    pub fn stats(&self)->[usize;2]{[self.hits,self.misses]}
    pub fn retained_bytes(&self)->usize{self.retained_bytes}
    fn read(&mut self,bytes:&[u8])->Option<std::sync::Arc<PngDictionary>>{
        if let Some(index)=self.entries.iter().position(|entry|entry.bytes.as_slice()==bytes){
            let entry=self.entries.remove(index)?;let pngs=entry.pngs.clone();self.entries.push_back(entry);
            self.hits=self.hits.saturating_add(1);return Some(pngs);
        }
        self.misses=self.misses.saturating_add(1);
        let pngs=std::sync::Arc::new(read_png_dictionary(bytes)?);
        let retained_bytes=bytes.len().saturating_add(pngs.values().map(|png|png.len()).sum::<usize>());
        if retained_bytes<=self.budget&&self.limit>0{
            while self.entries.len()>=self.limit||self.retained_bytes>self.budget-retained_bytes{
                let oldest=self.entries.pop_front()?;self.retained_bytes-=oldest.retained_bytes;
            }
            self.entries.push_back(CachedPngDictionary{bytes:bytes.to_vec(),pngs:pngs.clone(),retained_bytes});
            self.retained_bytes+=retained_bytes;
        }
        Some(pngs)
    }
}
fn read_png_dictionary(bytes:&[u8])->Option<PngDictionary>{read_png_dictionary_of(bytes,None)}
/// `only`: the pictures asked for, the others left out.
fn read_png_dictionary_of(bytes:&[u8],only:Option<&std::collections::HashSet<i64>>)->Option<PngDictionary>{
    let value=rmpv::decode::read_value_ref(&mut Cursor::new(bytes)).ok()?;
    let rmpv::ValueRef::Map(dict)=value else{return None};
    let mut pngs=std::collections::HashMap::new();
    for(key,value)in &dict{
        let id=match key{rmpv::ValueRef::Integer(id)=>id.as_i64(),_=>None};
        let bytes=match value{rmpv::ValueRef::Binary(bytes)=>Some(*bytes),rmpv::ValueRef::String(text)=>Some(text.as_bytes()),_=>None};
        if let(Some(id),Some(bytes))=(id,bytes){if bytes.starts_with(b"\x89PNG")&&only.is_none_or(|o|o.contains(&id)){pngs.insert(id,bytes);}}
    }
    // Last valid PNG for a duplicate ID wins, as before. Only final values
    // acquire ownership; bindings to one ID share the same immutable PNG.
    // Each on its own (2026-12-22): a picture with a gamma chunk is decoded, corrected and encoded again, and a card with
    // forty of them spent 560-650 ms here on one thread before its open began.
    use rayon::prelude::*;
    Some(pngs.into_par_iter().map(|(id,bytes)|(id,std::sync::Arc::new(unity_load_image_png(bytes)))).collect())
}

/// Exponent Unity's `ImageConversion.LoadImage` raises a PNG's colour channels to, or `None` when it leaves them.
/// Material Editor builds every texture with `LoadImage` (`TextureContainer.TextureFromBytes`), and Unity's PNG
/// reader is libpng with `png_set_gamma(screen 2.0, file gamma)`: a `gAMA` chunk g gives `v^(1/(g*2.0))` on RGB,
/// alpha untouched; no gamma chunk, no change. `sRGB` without `gAMA` counts as g = 0.45455 (libpng's reading of
/// that chunk) -- NOT measured in the original game yet (ERROR_LOG 2026-12-02, pending); only gAMA PNGs were.
/// Measured in the original Studio (2026-12-02, C037): gAMA 1.0 coat (exponent 0.5) and gAMA 0.45455 metal
/// (exponent 1.1) match within one level; the panties without a gamma chunk come through unchanged.
/// `OK_ME_PNG_GAMMA=0` keeps the stored bytes.
pub(crate) fn unity_load_image_gamma(png:&[u8])->Option<f64>{
    static ON:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    if !*ON.get_or_init(||std::env::var("OK_ME_PNG_GAMMA").as_deref()!=Ok("0")){return None}
    if !png.starts_with(b"\x89PNG\r\n\x1a\n"){return None}
    let(mut at,mut gama,mut srgb)=(8usize,None,false);
    while at+8<=png.len(){
        let len=u32::from_be_bytes(png[at..at+4].try_into().ok()?) as usize;
        let kind=&png[at+4..at+8];
        if kind==b"IDAT"||kind==b"IEND"{break}
        if kind==b"gAMA"&&len==4&&at+12<=png.len(){gama=Some(u32::from_be_bytes(png[at+8..at+12].try_into().ok()?))}
        if kind==b"sRGB"{srgb=true}
        at=at.checked_add(12+len)?;
    }
    // (None,true): sRGB chunk alone -> libpng's 0.45455. Unverified against the game (see the doc comment).
    let file=match(gama,srgb){(Some(g),_) if g>0=>g as f64/100000.,(None,true)=>0.45455,_=>return None};
    let exponent=1./(file*2.0);
    // libpng skips a correction within PNG_GAMMA_THRESHOLD (0.05) of 1.
    ((exponent-1.).abs()>=0.05).then_some(exponent)
}

/// The texture `LoadImage` hands Material Editor: `unity_load_image_gamma` applied, as PNG. Unchanged when no
/// correction applies or the PNG does not decode.
fn unity_load_image_png(png:&[u8])->Vec<u8>{
    let Some(exponent)=unity_load_image_gamma(png) else{return png.to_vec()};
    let Ok(image)=crate::teximg::load_from_memory(png) else{return png.to_vec()};
    let mut rgba=image.into_rgba8();
    let lut:[u8;256]=std::array::from_fn(|v|((v as f64/255.).powf(exponent)*255.+0.5).floor().min(255.) as u8);
    for pixel in rgba.pixels_mut(){for c in 0..3{pixel.0[c]=lut[pixel.0[c] as usize]}}
    crate::teximg::png_fast_bytes(&rgba).unwrap_or_else(||png.to_vec())
}

fn parse_material_editor_textures_borrowed(plugin: &Value, dictionary: Option<&[u8]>, out: &mut MeTexMap) {
    parse_material_editor_textures_cached(plugin,dictionary,out,None)
}
fn parse_material_editor_textures_cached(plugin:&Value,dictionary:Option<&[u8]>,out:&mut MeTexMap,
    cache:Option<&mut PngDictionaryCache>){
    let Some(inner) = me_plugin_data(plugin) else {
        return;
    };
    let Some(dict_bin) = dictionary.or_else(||map_get(inner, "TextureDictionary").and_then(|v| v.as_slice())) else {
        return;
    };
    let Some(list_bin) = map_get(inner, "MaterialTexturePropertyList").and_then(|v| v.as_slice())
    else {
        return;
    };
    let Ok(list_val) = rmpv::decode::read_value(&mut Cursor::new(list_bin)) else {
        return;
    };
    let Some(arr) = list_val.as_array() else {
        return;
    };
    // Her head and body alone (looks.rs) wear the character's own pictures (ObjectType 4): those of her clothes, hair and
    // accessories are not decoded: a picture with a gamma chunk is encoded again (`read_png_dictionary`).
    let hers:Option<std::collections::HashSet<i64>>=crate::looks::only_her().then(||arr.iter()
        .filter(|item|map_get(item,"ObjectType").and_then(|x|x.as_i64()).unwrap_or(0)==4)
        .filter_map(|item|map_get(item,"TexID").and_then(|x|x.as_i64())).collect());
    let pngs=match (hers,cache){
        (Some(hers),_)=>read_png_dictionary_of(dict_bin,Some(&hers)).map(std::sync::Arc::new),
        (None,Some(cache))=>cache.read(dict_bin),
        (None,None)=>read_png_dictionary(dict_bin).map(std::sync::Arc::new),
    };
    let Some(pngs)=pngs else{return};
    let texture_diagnostics=std::env::var("OK_ME_TEX_DIAG").as_deref()==Ok("1");
    for item in arr {
        let Some(tex_id) = map_get(item, "TexID").and_then(|x| x.as_i64()) else {
            continue;
        };
        let Some(png) = pngs.get(&tex_id) else {
            continue;
        };
        let mat = map_get(item, "MaterialName")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let prop = map_get(item, "Property")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if mat.is_empty() || prop.is_empty() {
            continue;
        }
        let ot = map_get(item, "ObjectType").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let coord = map_get(item, "CoordinateIndex")
            .and_then(|x| x.as_i64())
            .unwrap_or(0) as i32;
        let slot = map_get(item, "Slot").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        if texture_diagnostics {
            eprintln!("ME texture saved object={ot} coord={coord} slot={slot} material={mat:?} property={prop:?} bytes={}",png.len());
        }
        // **第一列贏**（原作 `MaterialEditorCharaController.cs` 的每一支讀取都是 `FirstOrDefault`）。
        // 真卡上同身分重複的列確實存在，見 `appearance::material_ops` 的 `MECOLL` 讀數。
        out.entry((ot, coord, slot, me_mat_key(mat), prop.to_ascii_lowercase()))
            .or_insert_with(|| png.clone());
    }
    if !out.is_empty() && card_diagnostics_enabled() {
        eprintln!("ok-extract: material editor textures {}", out.len());
    }
}

/// Material Editor `MaterialColorPropertyList`. Applied after
/// `ChangeAccessoryColor` / HairAccessoryCustomizer, before the texture swap.
fn parse_material_editor_colors(plugin: &Value, out: &mut MeColorMap) {
    let Some(inner) = me_plugin_data(plugin) else {
        return;
    };
    let Some(bin) = map_get(inner, "MaterialColorPropertyList").and_then(|v| v.as_slice()) else {
        return;
    };
    let Ok(list_val) = rmpv::decode::read_value(&mut Cursor::new(bin)) else {
        return;
    };
    let Some(arr) = list_val.as_array() else {
        return;
    };
    for item in arr {
        let mat = map_get(item, "MaterialName")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let prop = map_get(item, "Property")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if mat.is_empty() || prop.is_empty() {
            continue;
        }
        // (`Color`: what our own editor wrote until 2026-12-24, `appearance::textures::colour_keys`)
        let Some(val) = map_get(item, "Color").filter(|v| !v.is_nil()).or_else(|| map_get(item, "Value")) else {
            continue;
        };
        let ot = map_get(item, "ObjectType").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let coord = map_get(item, "CoordinateIndex")
            .and_then(|x| x.as_i64())
            .unwrap_or(0) as i32;
        let slot = map_get(item, "Slot").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        // **`OK_ME_COLOR_RAW=1`: the colour side of `OK_ME_SHADER_RAW`.** The shader list already prints its
        // raw `ot/coord/slot/material/shader`, and that reading showed a card naming the body **twice**
        // (`cf_m_body` and `cm_m_body`) -- but the colour entries had no such line, so "the colours are only
        // under one of those names" could not be told from "there are no colour entries for it". Same fields,
        // plus the key we actually match on (`me_mat_key`) and the lowercased property, because the match is
        // what the question is about. Both ways (`profile::line`), and read in the CLI.
        if std::env::var_os("OK_ME_COLOR_RAW").is_some() {
            crate::profile::line(format!(
                "ok-extract: ME-COLOR-RAW ot={ot} coord={coord} slot={slot} material={mat} \
                 key={} property={}", me_mat_key(mat), prop.to_ascii_lowercase()));
        }
        // 第一列贏，見上。
        out.entry((ot, coord, slot, me_mat_key(mat), prop.to_ascii_lowercase()))
            .or_insert_with(|| parse_color(val));
    }
}

fn parse_material_editor_shaders(plugin: &Value, out: &mut MeShaderMap) {
    let Some(inner) = me_plugin_data(plugin) else { return; };
    let Some(bin) = map_get(inner, "MaterialShaderList").and_then(Value::as_slice) else { return; };
    let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) else { return; };
    let Some(items) = list.as_array() else { return; };
    for item in items {
        let material = map_get(item, "MaterialName").and_then(Value::as_str).unwrap_or("");
        let shader = map_get(item, "ShaderName").and_then(Value::as_str).unwrap_or("");
        let queue = map_get(item, "RenderQueue").and_then(Value::as_i64).map(|x| x as i32);
        let ot = map_get(item, "ObjectType").and_then(Value::as_i64).unwrap_or(0) as i32;
        let coord = map_get(item, "CoordinateIndex").and_then(Value::as_i64).unwrap_or(0) as i32;
        let slot = map_get(item, "Slot").and_then(Value::as_i64).unwrap_or(0) as i32;
        // **`OK_ME_SHADER_RAW=1`: the three states `unwrap_or("")` folds into one.** "the key is absent",
        // "it is nil" and "it is an empty string" all arrive downstream as `""`, and so does "it is some
        // value that is not a string" -- four different cards' worth of meaning in one reading. That
        // mattered the moment a figure was built on it: of 4242 body asks over the 101 OK cards, 42 carried
        // an empty name and were counted as *refusals*, while an entry with no name is not a request at
        // all (B line hit the same fold reading c06's own ask, 2026-12-08).
        //
        // Printed **before** the `continue` below, for the same reason the body's ask line is printed
        // before its branch: the dropped entries are precisely the ones this question is about, and a line
        // on the far side of the filter cannot be asked about them. The `unwrap_or` above is left alone --
        // what it answers may well be right; what was missing is a way to see which state it answered for.
        if std::env::var_os("OK_ME_SHADER_RAW").is_some() {
            let state = |v: Option<&Value>| match v {
                None => "absent".to_owned(),
                Some(Value::Nil) => "nil".to_owned(),
                Some(v) => match v.as_str() {
                    Some("") => "empty".to_owned(),
                    Some(s) => format!("str={s}"),
                    // `RenderQueue` is an integer, so "not a string" is its normal state and has to read
                    // as one: `nonstr=2350` for a field that is supposed to be a number invites the same
                    // misreading this line exists to prevent.
                    None => match v.as_i64() {
                        Some(i) => format!("i={i}"),
                        None => format!("other={v}"),
                    },
                },
            };
            crate::profile::line(format!(
                "ok-extract: me shader raw ot={ot} coord={coord} slot={slot} material={} name={} queue={}",
                state(map_get(item, "MaterialName")), state(map_get(item, "ShaderName")),
                state(map_get(item, "RenderQueue"))));
        }
        // An entry may change only the render queue (ShaderName nil): extra.png's tights at 3200, drawn after the
        // skin-tight suit under them; skipped, they drew first and their depth hid the suit's lower half (2026-11-12).
        if material.is_empty() || (shader.is_empty() && queue.is_none()) { continue; }
        // 第一列贏，見上。
        out.entry((ot, coord, slot, me_mat_key(material))).or_insert_with(|| (shader.to_string(), queue));
    }
}

fn parse_material_editor_copies(plugin: &Value, out: &mut Vec<MeMaterialCopy>) {
    let Some(inner) = me_plugin_data(plugin) else { return; };
    let Some(bin) = map_get(inner, "MaterialCopyList").and_then(Value::as_slice) else { return; };
    let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) else { return; };
    let Some(items) = list.as_array() else { return; };
    for item in items {
        let source = me_mat_key(map_get(item, "MaterialName").and_then(Value::as_str).unwrap_or(""));
        let copy = me_mat_key(map_get(item, "MaterialCopyName").and_then(Value::as_str).unwrap_or(""));
        if source.is_empty() || copy.is_empty() { continue; }
        let copy = MeMaterialCopy {
            object_type: map_get(item, "ObjectType").and_then(Value::as_i64).unwrap_or(0) as i32,
            coordinate: map_get(item, "CoordinateIndex").and_then(Value::as_i64).unwrap_or(0) as i32,
            slot: map_get(item, "Slot").and_then(Value::as_i64).unwrap_or(0) as i32,
            source, copy,
        };
        if !out.contains(&copy) { out.push(copy); }
    }
}

fn parse_material_editor_layout(plugin: &Value, info: &mut CardInfo) {
    let Some(data) = me_plugin_data(plugin) else { return; };
    for list in ["MaterialNamePropertyList", "MaterialKeywordPropertyList"] {
        let Some(bytes) = map_get(data, list).and_then(Value::as_slice) else { continue; };
        let Ok(Value::Array(rows)) = rmpv::decode::read_value(&mut Cursor::new(bytes)) else { continue; };
        for row in &rows {
            let number = |key| map_get(row, key).and_then(Value::as_i64).unwrap_or_default() as i32;
            let name = |key| map_get(row, key).and_then(Value::as_str).filter(|s| !s.is_empty());
            let (object_type, coordinate, slot) = (number("ObjectType"), number("CoordinateIndex"), number("Slot"));
            let Some(source) = name("MaterialName") else { continue; };
            if list == "MaterialNamePropertyList" {
                let (Some(renderer), Some(target)) = (name("Renderer"), name("Value")) else { continue; };
                info.me_names.push(MeMaterialName {
                    object_type, coordinate, slot, renderer: renderer.into(),
                    source: me_mat_key(source), name: target.into(),
                });
            } else {
                let (Some(property), Some(enabled)) = (name("Property"), map_get(row, "Value").and_then(Value::as_bool)) else { continue; };
                let keyword = format!("_{}", property.trim_start_matches('_'));
                info.me_keywords.entry((object_type, coordinate, slot, me_mat_key(source))).or_default().push((keyword, enabled));
            }
        }
    }
}

fn parse_material_editor_floats(plugin: &Value, out: &mut MeFloatMap) {
    let Some(inner) = me_plugin_data(plugin) else { return; };
    let Some(bin) = map_get(inner, "MaterialFloatPropertyList").and_then(Value::as_slice) else { return; };
    let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) else { return; };
    let Some(items) = list.as_array() else { return; };
    for item in items {
        let material = me_mat_key(map_get(item, "MaterialName").and_then(Value::as_str).unwrap_or(""));
        let property = map_get(item, "Property").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
        let Some(value) = map_get(item, "Value").and_then(Value::as_str).and_then(|s| s.parse::<f32>().ok()) else { continue; };
        if material.is_empty() || property.is_empty() { continue; }
        let ot = map_get(item, "ObjectType").and_then(Value::as_i64).unwrap_or(0) as i32;
        let coord = map_get(item, "CoordinateIndex").and_then(Value::as_i64).unwrap_or(0) as i32;
        let slot = map_get(item, "Slot").and_then(Value::as_i64).unwrap_or(0) as i32;
        out.entry((ot, coord, slot, material, property)).or_insert(value); // 第一列贏，見上。
    }
}

/// MaterialAPI applies nullable texture offset/scale independently of TexID.
/// Reuse the material ST component transport; untouched axes retain authored
/// values. Original fields are restoration history, not load-time overrides.
fn parse_material_editor_texture_transforms(plugin: &Value, out: &mut MeFloatMap) {
    let Some(inner)=me_plugin_data(plugin) else{return};
    let Some(bin)=map_get(inner,"MaterialTexturePropertyList").and_then(Value::as_slice) else{return};
    let Ok(list)=rmpv::decode::read_value(&mut Cursor::new(bin)) else{return};
    let Some(items)=list.as_array() else{return};
    for item in items {
        let material=me_mat_key(map_get(item,"MaterialName").and_then(Value::as_str).unwrap_or(""));
        let property=map_get(item,"Property").and_then(Value::as_str).unwrap_or("").trim_start_matches('_').to_ascii_lowercase();
        if material.is_empty() || property.is_empty(){continue;}
        let ot=map_get(item,"ObjectType").and_then(Value::as_i64).unwrap_or(0) as i32;
        let coord=map_get(item,"CoordinateIndex").and_then(Value::as_i64).unwrap_or(0) as i32;
        let slot=map_get(item,"Slot").and_then(Value::as_i64).unwrap_or(0) as i32;
        for (field,axes) in [("Scale",["x","y"]),("Offset",["z","w"])] {
            let Some(values)=map_get(item,field).and_then(Value::as_array).filter(|v|v.len()==2) else{continue};
            let pair:Option<Vec<f32>>=values.iter().map(|v|v.as_f64().map(|n|n as f32).filter(|n|n.is_finite())).collect();
            let Some(pair)=pair else{continue};
            for (axis,value) in axes.iter().zip(pair) {
                out.entry((ot,coord,slot,material.clone(),format!("{property}_st_{axis}"))).or_insert(value); // 第一列贏
            }
        }
    }
}

fn parse_hair_accessory_info(v: &Value) -> HairAccessoryInfo {
    let mut info = HairAccessoryInfo::default();
    if let Some(b) = map_get(v, "ColorMatch").and_then(|x| x.as_bool()) {
        info.color_match = b;
    }
    if let Some(b) = map_get(v, "HairGloss").and_then(|x| x.as_bool()) {
        info.hair_gloss = b;
    }
    if let Some(c) = map_get(v, "OutlineColor") {
        info.outline_color = parse_color(c);
    }
    if let Some(c) = map_get(v, "AccessoryColor") {
        info.accessory_color = parse_color(c);
    }
    if let Some(n) = map_get(v, "HairLength") {
        info.hair_length = as_f32(n);
    }
    if let Some(c) = map_get(v, "GlossColor") {
        info.gloss_color = parse_color(c);
    }
    info
}

fn insert_hair_acc_slots(
    coord: i32,
    slots: &Value,
    out: &mut std::collections::HashMap<(i32, i32), HairAccessoryInfo>,
) {
    let Some(map) = slots.as_map() else {
        return;
    };
    for (k, v) in map {
        let Some(slot) = k.as_i64() else {
            continue;
        };
        out.insert((coord, slot as i32), parse_hair_accessory_info(v));
    }
}

/// KKEx `com.deathweasel.bepinex.hairaccessorycustomizer`.
/// `HairAccessories` is `Dictionary<coordinate, Dictionary<slot, HairAccessoryInfo>>`.
/// `CoordinateHairAccessories` (no coordinate key) overrides `outfit`.
fn parse_hair_accessories(
    plugin: &Value,
    outfit: i32,
    out: &mut std::collections::HashMap<(i32, i32), HairAccessoryInfo>,
) {
    let Some(inner) = me_plugin_data(plugin) else {
        return;
    };
    if let Some(bin) = map_get(inner, "HairAccessories").and_then(|v| v.as_slice()) {
        if let Ok(val) = rmpv::decode::read_value(&mut Cursor::new(bin)) {
            if let Some(map) = val.as_map() {
                for (k, v) in map {
                    let Some(coord) = k.as_i64() else {
                        continue;
                    };
                    insert_hair_acc_slots(coord as i32, v, out);
                }
            }
        }
    } else if let Some(val) = map_get(inner, "HairAccessories") {
        if let Some(map) = val.as_map() {
            for (k, v) in map {
                let Some(coord) = k.as_i64() else {
                    continue;
                };
                insert_hair_acc_slots(coord as i32, v, out);
            }
        }
    }
    // Coordinate card / embedded coordinate extended data: this outfit wins.
    let coord_bin = map_get(inner, "CoordinateHairAccessories").and_then(|v| v.as_slice());
    if let Some(bin) = coord_bin {
        if let Ok(val) = rmpv::decode::read_value(&mut Cursor::new(bin)) {
            insert_hair_acc_slots(outfit, &val, out);
        }
    } else if let Some(val) = map_get(inner, "CoordinateHairAccessories") {
        insert_hair_acc_slots(outfit, val, out);
    }
}

/// MessagePack-CSharp `Vector3[2,3]` is `[2, 3, flat]` with flat row-major
/// `[j0pos, j0rot, j0scl, j1pos, j1rot, j1scl]`. A nested
/// `[[pos,rot,scl],[pos,rot,scl]]` layout is also accepted.
fn xml_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let i = tag.find(&key)?;
    let rest = &tag[i + key.len()..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn xml_f32(tag: &str, name: &str) -> f32 {
    xml_attr(tag, name).and_then(|s| s.parse().ok()).unwrap_or(0.0)
}

/// MoreAccessories `additionalAccessories` XML. Extra parts are concatenated
/// after the vanilla 20 (`CharAdditionalData` + `ChaControl` range patch), so
/// slot index is `20 + order` inside the matching `accessorySet type="{coord}"`.
fn append_more_accessories(xml: &str, outfit: i32, info: &mut CardInfo) {
    let mut extra = Vec::new();
    let mut in_set = false;
    for raw in xml.split('<').skip(1) {
        let tag = raw.split('>').next().unwrap_or("");
        let name = tag.split_whitespace().next().unwrap_or("");
        if name == "accessorySet" {
            let ty = xml_attr(tag, "type").and_then(|s| s.parse::<i32>().ok());
            in_set = ty == Some(outfit);
            continue;
        }
        if name.starts_with('/') {
            if name == "/accessorySet" {
                in_set = false;
            }
            continue;
        }
        if !in_set || name != "accessory" {
            continue;
        }
        let type_id = xml_attr(tag, "type").and_then(|s| s.parse().ok()).unwrap_or(120);
        if type_id == 120 {
            extra.push(AccPart::default());
            continue;
        }
        let mut moves = [AccMove::default(); 2];
        for j in 0..2 {
            moves[j].pos = [
                xml_f32(tag, &format!("addMove{j}0x")),
                xml_f32(tag, &format!("addMove{j}0y")),
                xml_f32(tag, &format!("addMove{j}0z")),
            ];
            moves[j].rot = [
                xml_f32(tag, &format!("addMove{j}1x")),
                xml_f32(tag, &format!("addMove{j}1y")),
                xml_f32(tag, &format!("addMove{j}1z")),
            ];
            moves[j].scale = [
                xml_f32(tag, &format!("addMove{j}2x")),
                xml_f32(tag, &format!("addMove{j}2y")),
                xml_f32(tag, &format!("addMove{j}2z")),
            ];
            if moves[j].scale == [0.0; 3] {
                moves[j].scale = [1.0, 1.0, 1.0];
            }
        }
        let color_of = |k: usize| -> [f32; 4] {
            [
                xml_f32(tag, &format!("color{k}r")),
                xml_f32(tag, &format!("color{k}g")),
                xml_f32(tag, &format!("color{k}b")),
                xml_f32(tag, &format!("color{k}a")),
            ]
        };
        extra.push(AccPart {
            type_id,
            id: xml_attr(tag, "id").and_then(|s| s.parse().ok()).unwrap_or(0),
            hide_category: xml_attr(tag, "hideCategory").and_then(|s| s.parse().ok()).unwrap_or(0),
            no_shake: xml_attr(tag, "noShake").is_some_and(|s| s.eq_ignore_ascii_case("true")),
            parent_key: xml_attr(tag, "parentKey").unwrap_or("").to_string(),
            add_pos: moves[0].pos,
            add_rot: moves[0].rot,
            add_scale: moves[0].scale,
            add_move: moves,
            color: color_of(0),
            color2: color_of(1),
            color3: color_of(2),
            color4: color_of(3),
        });
    }
    if extra.is_empty() {
        return;
    }
    if info.accessory.len() < 20 {
        info.accessory.resize(20, AccPart::default());
    }
    info.accessory.truncate(20);
    info.accessory.extend(extra);
    if card_diagnostics_enabled() { eprintln!(
        "ok-extract: more accessories outfit={outfit} slots={}",
        info.accessory.len()
    ); }
}

fn read_add_moves(arr: &[Value]) -> [AccMove; 2] {
    let mut out = [AccMove::default(); 2];
    let fill_row = |row: &[Value], dst: &mut AccMove| {
        if let Some(v) = row.first() {
            dst.pos = vec3(v);
        }
        if let Some(v) = row.get(1) {
            dst.rot = vec3(v);
        }
        if let Some(v) = row.get(2) {
            dst.scale = vec3(v);
        }
    };
    if let Some(flat) = arr.get(2).and_then(|v| v.as_array()) {
        let looks_flat = flat.len() >= 6
            && flat.first().and_then(|e| e.as_array()).is_some();
        if looks_flat {
            for j in 0..2 {
                let base = j * 3;
                if let Some(slice) = flat.get(base..base + 3) {
                    fill_row(slice, &mut out[j]);
                }
            }
            return out;
        }
    }
    let nested = arr
        .first()
        .and_then(|v| v.as_array())
        .and_then(|row| row.first())
        .map(|e| e.as_array().is_some())
        .unwrap_or(false);
    if nested {
        for j in 0..2 {
            if let Some(row) = arr.get(j).and_then(|v| v.as_array()) {
                fill_row(row, &mut out[j]);
            }
        }
        return out;
    }
    if let Some(row) = arr.first().and_then(|v| v.as_array()) {
        fill_row(row, &mut out[0]);
    }
    out
}

/// KoiClothesOverlayController.ReadOverlayExtData / BodyMaskHook.
/// Mask textures replace the input regardless of ClothesTexData.Override;
/// that flag controls clothing-albedo compositing, not mask replacement.
fn parse_clothes_masks(plugin: &Value, out: &mut std::collections::HashMap<(i32, String), Vec<u8>>) {
    let Some(data)=me_plugin_data(plugin) else {return};
    let Some(bytes)=map_get(data,"Overlays").and_then(Value::as_slice) else {return};
    let Some(overlays)=read_msgpack(bytes) else {return};
    let Some(coordinates)=overlays.as_map() else {return};
    for (coordinate,values) in coordinates {
        let Some(coordinate)=coordinate.as_i64().and_then(|v|i32::try_from(v).ok()) else {continue};
        let Some(values)=values.as_map() else {continue};
        for (name,value) in values {
            let Some(name)=name.as_str().filter(|n| matches!(*n,"BodyMask"|"BraMask"|"InnerMask")) else {continue};
            let texture=value.as_array().and_then(|v|v.first())
                .or_else(||value.as_map().and_then(|v|v.iter().find(|(k,_)|k.as_i64()==Some(0)).map(|(_,v)|v)));
            if let Some(bytes)=texture.and_then(Value::as_slice).filter(|b|!b.is_empty()) {
                out.insert((coordinate,name.to_string()),bytes.to_vec());
            }
        }
    }
}

fn parse_clothes_overlays(plugin: &Value, out: &mut std::collections::HashMap<(i32, String), (Vec<u8>,bool)>) {
    let Some(data)=me_plugin_data(plugin) else{return};
    // The importer reproduces Studio; this flag does not disable mask hooks.
    if map_get(data,"EnableInStudio").and_then(Value::as_bool)==Some(false){return;}
    let Some(bytes)=map_get(data,"Overlays").and_then(Value::as_slice) else{return};
    let Some(overlays)=read_msgpack(bytes) else{return};
    let Some(coordinates)=overlays.as_map() else{return};
    for (coordinate,values) in coordinates {
        let Some(coordinate)=coordinate.as_i64().and_then(|v|i32::try_from(v).ok()) else{continue};
        let Some(values)=values.as_map() else{continue};
        for (name,value) in values {
            let Some(name)=name.as_str().filter(|n|matches!(*n,"ct_clothesTop"|"ct_clothesBot"|"ct_bra"|"ct_shorts"|"ct_gloves"|"ct_panst"|"ct_socks"|"ct_shoes_inner"|"ct_shoes_outer"|"ct_top_parts_A"|"ct_top_parts_B"|"ct_top_parts_C")) else{continue};
            let field=|i:usize|value.as_array().and_then(|v|v.get(i)).or_else(||value.as_map().and_then(|v|v.iter().find(|(k,_)|k.as_i64()==Some(i as i64)).map(|(_,v)|v)));
            let png=field(0).and_then(Value::as_slice).unwrap_or_default();
            let clear=field(1).and_then(Value::as_bool).unwrap_or(false);
            if clear || !png.is_empty(){out.insert((coordinate,name.into()),(png.to_vec(),clear));}
        }
    }
}

/// KSOX plugin data (`KoikatsuSkinOverlayData` in KoikatsuCard.cs):
/// plugin value = [version, data map]; `Lookup` = msgpack
/// `{coordinate: {overlayType: textureId}}`, `_TextureID_<id>` = PNG bytes.
fn parse_ksox(
    plugin: &Value,
    out: &mut std::collections::HashMap<(i32, i32), Vec<u8>>,
) {
    let data = if let Some(arr) = plugin.as_array() {
        arr.get(1)
    } else {
        map_get(plugin, "1").or(Some(plugin))
    };
    let Some(data) = data else {
        return;
    };
    // KoiSkinOverlayController.OnReload / ReadLegacyData: versions 0/1
    // store PNGs directly under TexType names and copy them to every outfit.
    // Coordinate 0 is the shared fallback used by ksox_overlay_png.
    let version = plugin.as_array().and_then(|a| a.first())
        .or_else(|| map_get(plugin, "0")).and_then(Value::as_i64).unwrap_or(0);
    if version <= 1 {
        for (name, kinds) in [
            ("BodyOver", &[1][..]), ("FaceOver", &[2][..]),
            ("BodyUnder", &[3][..]), ("FaceUnder", &[4][..]),
            ("EyeUnder", &[7,9][..]), ("EyeOver", &[8,10][..]),
            ("EyeUnderL", &[7][..]), ("EyeOverL", &[8][..]),
            ("EyeUnderR", &[9][..]), ("EyeOverR", &[10][..]),
            ("EyebrowUnder", &[20][..]), ("EyelineUnder", &[30][..]),
        ] {
            if let Some(bytes) = map_get(data, name).and_then(Value::as_slice).filter(|b| !b.is_empty()) {
                for &kind in kinds { out.insert((0, kind), bytes.to_vec()); }
            }
        }
        return;
    }
    let mut textures: std::collections::HashMap<i32, Vec<u8>> =
        std::collections::HashMap::new();
    if let Some(m) = data.as_map() {
        for (k, v) in m {
            if let Some(name) = k.as_str() {
                if let Some(id) = name.strip_prefix("_TextureID_") {
                    if let (Ok(id), Some(bytes)) = (id.parse::<i32>(), v.as_slice()) {
                        textures.insert(id, bytes.to_vec());
                    }
                }
            }
        }
    }
    let Some(lookup_bytes) = map_get(data, "Lookup").and_then(|x| x.as_slice()) else {
        return;
    };
    let Some(lookup) = read_msgpack(lookup_bytes) else {
        return;
    };
    let Some(lm) = lookup.as_map() else {
        return;
    };
    for (coord, tmap) in lm {
        let Some(coord) = coord.as_i64() else {
            continue;
        };
        let Some(tmap) = tmap.as_map() else {
            continue;
        };
        for (t, tid) in tmap {
            let (Some(t), Some(tid)) = (t.as_i64(), tid.as_i64()) else {
                continue;
            };
            if let Some(png) = textures.get(&(tid as i32)) {
                out.insert((coord as i32, t as i32), png.clone());
            }
        }
    }
}

pub(crate) fn read_msgpack(bytes: &[u8]) -> Option<Value> {
    if let Ok(v) = rmpv::decode::read_value(&mut Cursor::new(bytes)) {
        if v.is_map() || v.is_array() {
            return Some(v);
        }
    }
    if bytes.len() > 4 {
        if let Ok(v) = rmpv::decode::read_value(&mut Cursor::new(&bytes[4..])) {
            if v.is_map() || v.is_array() {
                return Some(v);
            }
        }
    }
    None
}

#[allow(dead_code)]
fn clothes_part_color(p: &Value) -> [f32; 4] {
    clothes_part_colors4(p)[0]
}

fn clothes_part_colors4(p: &Value) -> [[f32; 4]; 4] {
    let mut out = [[1.0f32, 1.0, 1.0, 1.0]; 4];
    if let Some(arr) = map_get(p, "colorInfo").and_then(|v| v.as_array()) {
        for (i, c) in arr.iter().take(4).enumerate() {
            if let Some(base) = map_get(c, "baseColor")
                .or_else(|| map_get(c, "color"))
                .or_else(|| map_get(c, "mainColor"))
            {
                out[i] = parse_color(base);
            } else {
                out[i] = parse_color(c);
            }
        }
        return out;
    }
    out[0] = clothes_part_color_fallback(p);
    out
}

fn clothes_part_patterns4(p: &Value) -> [ClothesColorPattern; 4] {
    let mut out: [ClothesColorPattern; 4] = std::array::from_fn(|_| ClothesColorPattern::default());
    if let Some(arr) = map_get(p, "colorInfo").and_then(|v| v.as_array()) {
        for (i, c) in arr.iter().take(4).enumerate() {
            out[i].pattern = map_get(c, "pattern")
                .map(as_i32)
                .unwrap_or(0);
            if let Some(pc) = map_get(c, "patternColor") {
                out[i].pattern_color = parse_color(pc);
            }
            if let Some(t) = map_get(c, "tiling").and_then(|v| v.as_array()) {
                out[i].tiling = [
                    t.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                    t.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                ];
            }
            if let Some(t) = map_get(c, "offset").and_then(|v| v.as_array()) {
                out[i].offset = [t.first().and_then(|x|x.as_f64()).unwrap_or(0.5) as f32,
                    t.get(1).and_then(|x|x.as_f64()).unwrap_or(0.5) as f32];
            }
            out[i].rotate = map_get(c,"rotate").and_then(|v|v.as_f64()).unwrap_or(0.5) as f32;
        }
    }
    out
}

fn clothes_part_color_fallback(p: &Value) -> [f32; 4] {
    for key in ["color", "baseColor", "clothesColor", "startColor"] {
        let Some(c) = map_get(p, key) else {
            continue;
        };
        if let Some(arr) = c.as_array() {
            if let Some(first) = arr.first() {
                if let Some(base) = map_get(first, "baseColor")
                    .or_else(|| map_get(first, "color"))
                    .or_else(|| map_get(first, "mainColor"))
                {
                    return parse_color(base);
                }
                return parse_color(first);
            }
        }
        if let Some(base) = map_get(c, "baseColor")
            .or_else(|| map_get(c, "color1"))
            .or_else(|| map_get(c, "mainColor"))
        {
            return parse_color(base);
        }
        return parse_color(c);
    }
    [1.0, 1.0, 1.0, 1.0]
}

/// ChaFileCoordinate.SaveBytes layout:
/// [i32 clothesLen][clothes msgpack][i32 accessoryLen][accessory msgpack]
/// [bool enableMakeup][i32 makeupLen][makeup msgpack].
fn parse_coordinate_bytes(bin: &[u8]) -> Option<(Value, Value, Value, bool)> {
    let mut pos = 0usize;
    let rd_i32 = |b: &[u8], p: &mut usize| -> Option<i32> {
        let v = i32::from_le_bytes(b.get(*p..*p + 4)?.try_into().ok()?);
        *p += 4;
        Some(v)
    };
    let clothes_len = rd_i32(bin, &mut pos)?.max(0) as usize;
    let clothes = read_msgpack(bin.get(pos..pos + clothes_len)?)?;
    pos += clothes_len;
    let acc_len = rd_i32(bin, &mut pos)?.max(0) as usize;
    let accessory = read_msgpack(bin.get(pos..pos + acc_len)?)?;
    pos += acc_len;
    let enable_makeup = *bin.get(pos)? != 0;
    pos += 1;
    let mk_len = rd_i32(bin, &mut pos)?.max(0) as usize;
    let makeup = read_msgpack(bin.get(pos..pos + mk_len)?)?;
    Some((clothes, accessory, makeup, enable_makeup))
}

fn apply_accessory(acc: &Value, info: &mut CardInfo) {
    let Some(parts) = map_get(acc, "parts").and_then(|v| v.as_array()) else {
        return;
    };
    info.accessory = parts
        .iter()
        .map(|p| {
            let mut a = AccPart {
                type_id: map_get(p, "type").map(as_i32).unwrap_or(0),
                id: map_get(p, "id").map(as_i32).unwrap_or(0),
                hide_category: map_get(p, "hideCategory").map(as_i32).unwrap_or(0),
                no_shake: map_get(p, "noShake").and_then(Value::as_bool).unwrap_or(false),
                parent_key: map_get(p, "parentKey").map(as_str).unwrap_or_default(),
                color: [1.0, 1.0, 1.0, 1.0],
                ..Default::default()
            };
            a.add_scale = [1.0, 1.0, 1.0];
            a.add_move = [AccMove::default(); 2];
            a.color2 = [1.0, 1.0, 1.0, 1.0];
            a.color3 = [1.0, 1.0, 1.0, 1.0];
            a.color4 = [1.0, 1.0, 1.0, 1.0];
            if let Some(arr) = map_get(p, "color").and_then(|v| v.as_array()) {
                if let Some(c) = arr.first() {
                    a.color = parse_color(c);
                }
                if let Some(c) = arr.get(1) {
                    a.color2 = parse_color(c);
                }
                if let Some(c) = arr.get(2) {
                    a.color3 = parse_color(c);
                }
                if let Some(c) = arr.get(3) {
                    a.color4 = parse_color(c);
                }
            }
            // ChaFileAccessory.PartsInfo.addMove is Vector3[2,3]
            // (N_move / N_move2 × pos/rot/scale). Both rows are kept;
            // UpdateAccessoryMoveFromInfo writes j to N_move(j=0)/N_move2.
            if let Some(arr) = map_get(p, "addMove").and_then(|v| v.as_array()) {
                a.add_move = read_add_moves(arr);
                a.add_pos = a.add_move[0].pos;
                a.add_rot = a.add_move[0].rot;
                a.add_scale = a.add_move[0].scale;
            }
            a
        })
        .collect();
    if std::env::var("OK_DIAG").is_ok() {
        for (i, p) in parts.iter().enumerate() {
            let ty = map_get(p, "type").map(as_i32).unwrap_or(0);
            let id = map_get(p, "id").map(as_i32).unwrap_or(0);
            if ty == 120 && id == 0 {
                continue;
            }
            let am = map_get(p, "addMove")
                .map(|v| {
                    let s = format!("{v:?}");
                    s.chars().take(1400).collect::<String>()
                })
                .unwrap_or_default();
            eprintln!(
                "ok-extract: acc slot {i} type={ty} id={id} parent={:?} hide={:?} partsOfHead={:?} noShake={:?} addMove={am}",
                map_get(p, "parentKey"),
                map_get(p, "hideCategory").map(as_i32),
                map_get(p, "partsOfHead"),
                map_get(p, "noShake"),
            );
        }
    }
}

fn apply_makeup(mk: &Value, info: &mut CardInfo) {
    info.lip_id = map_get(mk, "lipId").map(as_i32).unwrap_or(info.lip_id);
    if let Some(c) = map_get(mk, "lipColor") {
        info.lip_color = parse_color(c);
    }
    info.cheek_id = map_get(mk, "cheekId").map(as_i32).unwrap_or(info.cheek_id);
    if let Some(c) = map_get(mk, "cheekColor") {
        info.cheek_color = parse_color(c);
    }
    info.eyeshadow_id = map_get(mk, "eyeshadowId").map(as_i32).unwrap_or(info.eyeshadow_id);
    if let Some(c) = map_get(mk, "eyeshadowColor") {
        info.eyeshadow_color = parse_color(c);
    }
    if let Some(a) = map_get(mk, "paintId").and_then(|v| v.as_array()) {
        for (i, x) in a.iter().take(2).enumerate() {
            info.paint_ids[i] = as_i32(x);
        }
    }
    if let Some(a) = map_get(mk, "paintColor").and_then(|v| v.as_array()) {
        for (i, x) in a.iter().take(2).enumerate() {
            info.paint_colors[i] = parse_color(x);
        }
    }
    if let Some(a) = map_get(mk, "paintLayout").and_then(|v| v.as_array()) {
        for (i, x) in a.iter().take(2).enumerate() {
            info.paint_layouts[i] = vec4(x);
        }
    }
}

fn apply_coordinate_slot(
    clothes: &Value,
    accessory: &Value,
    makeup: &Value,
    enable_makeup: bool,
    info: &mut CardInfo,
) {
    if enable_makeup {
        info.outfit_makeup = true;
        apply_makeup(makeup, info);
    }
    if let Some(parts) = map_get(clothes, "parts").and_then(|v| v.as_array()) {
        info.clothes_ids = parts
            .iter()
            .map(|p| map_get(p, "id").map(as_i32).unwrap_or(0))
            .collect();
        info.clothes_emblem_ids = parts.iter().map(|p| [
            map_get(p, "emblemeId").map(as_i32).unwrap_or(0),
            map_get(p, "emblemeId2").map(as_i32).unwrap_or(0),
        ]).collect();
        // **`unwrap_or(0)` 把两件事折成同一个 0**：栏位在且为 0（卡没指定徽章），
        // 与栏位根本不在（这张卡的格式没写这个栏位）。**行为上两者相同**（都是不载），
        // 所以这里**不改行为**，只把「栏位在不在」留下来，让 `catalog_textures.rs` 那一行
        // 说得出是哪一种 —— 否则读數里一片 `not-asked`，而其中有多少是「问都没问到」无从得知。
        info.clothes_emblem_field_present = parts.iter().map(|p| [
            map_get(p, "emblemeId").is_some(),
            map_get(p, "emblemeId2").is_some(),
        ]).collect();
        let flags = |v: Option<&Value>| -> [bool; 2] {
            let a = v.and_then(|v| v.as_array());
            let at = |i: usize| a.and_then(|a| a.get(i)).and_then(|v| v.as_bool()).unwrap_or(false);
            [at(0), at(1)]
        };
        info.clothes_hide_opt = parts.iter().enumerate().map(|(i, p)| match i {
            2 => flags(map_get(clothes, "hideBraOpt")),
            3 => flags(map_get(clothes, "hideShortsOpt")),
            _ => flags(map_get(p, "hideOpt")),
        }).collect();
        info.sleeves_type = parts.first().and_then(|p| map_get(p, "sleevesType")).map(as_i32).unwrap_or(0);
        info.clothes_colors = parts.iter().map(clothes_part_colors4).collect();
        info.clothes_patterns = parts.iter().map(clothes_part_patterns4).collect();
        if let Some(first) = info.clothes_colors.first() {
            info.clothes_color = first[0];
        }
    }
    if let Some(sub) = map_get(clothes, "subPartsId").and_then(|v| v.as_array()) {
        info.sub_parts_id = sub.iter().map(as_i32).collect();
    }
    apply_accessory(accessory, info);
}

fn unwrap_bin_map(v: &Value) -> Option<Value> {
    if v.is_map() {
        return Some(v.clone());
    }
    if let Some(bin) = v.as_slice() {
        return read_msgpack(bin);
    }
    None
}

pub(crate) fn lst_blocks(header: &Value) -> Vec<(String, i32, i32)> {
    let mut out = Vec::new();
    let Some(lst) = map_get(header, "lstInfo").and_then(|v| v.as_array()) else {
        return out;
    };
    for item in lst {
        let name = map_get(item, "name").map(as_str).unwrap_or_default();
        let pos = map_get(item, "pos").map(as_i32).unwrap_or(0);
        let size = map_get(item, "size").map(as_i32).unwrap_or(0);
        if !name.is_empty() {
            out.push((name, pos, size));
        }
    }
    out
}

fn apply_face(face: &Value, info: &mut CardInfo) {
    if let Some(value) = map_get(face, "doubleTooth").and_then(Value::as_bool) {
        info.double_tooth = value;
    }
    info.head_id = map_get(face, "headId").map(as_i32).unwrap_or(info.head_id);
    info.detail_id = map_get(face, "detailId").map(as_i32).unwrap_or(info.detail_id);
    info.face_detail_power = map_get(face, "detailPower").map(as_f32).unwrap_or(info.face_detail_power);
    info.cheek_gloss_power = map_get(face, "cheekGlossPower").map(as_f32).unwrap_or(info.cheek_gloss_power);
    info.lip_gloss_power = map_get(face, "lipGlossPower").map(as_f32).unwrap_or(info.lip_gloss_power);
    if let Some(shape) = map_get(face, "shapeValueFace") {
        if std::env::var("OK_DIAG").is_ok() {
            if let Some(a) = shape.as_array() {
                let kinds: Vec<String> = a
                    .iter()
                    .map(|v| match v {
                        Value::Integer(_) => "i".to_string(),
                        Value::F32(_) => "f32".to_string(),
                        Value::F64(_) => "f64".to_string(),
                        Value::Nil => "nil".to_string(),
                        other => format!("{}", other),
                    })
                    .collect();
                eprintln!("ok-extract: FACESHAPE n={} kinds={:?}", a.len(), kinds);
            }
        }
        info.shape_face = float_array(shape);
        if std::env::var("OK_DIAG").is_ok() {
            eprintln!("ok-extract: FACESHAPE_RAW {:?}", info.shape_face);
        }
        // Vanilla ChaFileControl.CheckDataRangeFace clamps to [0,1], but the
        // live game has SliderUnlocker which NOPs that check and extrapolates
        // AnimationKeyInfo.GetInfo outside [0,1]. Keep the raw card values.
    }
    info.white_id = map_get(face, "whiteId").map(as_i32).unwrap_or(info.white_id);
    if let Some(v) = map_get(face, "pupilWidth") {
        info.pupil_width = as_f32(v);
    }
    if let Some(v) = map_get(face, "pupilHeight") {
        info.pupil_height = as_f32(v);
    }
    if let Some(v) = map_get(face, "pupilX") {
        info.pupil_x = as_f32(v);
    }
    if let Some(v) = map_get(face, "pupilY") {
        info.pupil_y = as_f32(v);
    }
    info.eyebrow_id = map_get(face, "eyebrowId").map(as_i32).unwrap_or(info.eyebrow_id);
    info.eyeline_up_id = map_get(face, "eyelineUpId")
        .map(as_i32)
        .unwrap_or(info.eyeline_up_id);
    info.eyeline_down_id = map_get(face, "eyelineDownId")
        .map(as_i32)
        .unwrap_or(info.eyeline_down_id);
    info.nose_id = map_get(face, "noseId").map(as_i32).unwrap_or(info.nose_id);
    info.lip_line_id = map_get(face, "lipLineId")
        .map(as_i32)
        .unwrap_or(info.lip_line_id);
    info.mole_id = map_get(face, "moleId").map(as_i32).unwrap_or(info.mole_id);
    if let Some(c) = map_get(face, "moleColor") {
        info.mole_color = parse_color(c);
    }
    if let Some(v) = map_get(face, "moleLayout") {
        info.mole_layout = vec4(v);
    }
    info.foreground_eyes = map_get(face, "foregroundEyes").map(as_i32).unwrap_or(info.foreground_eyes);
    info.foreground_eyebrow = map_get(face, "foregroundEyebrow")
        .map(as_i32)
        .unwrap_or(info.foreground_eyebrow);
    info.hl_up_id = map_get(face, "hlUpId").map(as_i32).unwrap_or(info.hl_up_id);
    info.hl_down_id = map_get(face, "hlDownId").map(as_i32).unwrap_or(info.hl_down_id);
    info.hl_up_x = map_get(face, "hlUpX").map(as_f32).unwrap_or(info.hl_up_x);
    info.hl_down_x = map_get(face, "hlDownX").map(as_f32).unwrap_or(info.hl_down_x);
    if let Some(c) = map_get(face, "hlUpColor") {
        info.hl_up_color = parse_color(c);
        info.eye_hi_color = info.hl_up_color;
    }
    if let Some(c) = map_get(face, "hlDownColor") {
        info.hl_down_color = parse_color(c);
    }
    // **那四個高光位置 key **在不在****（2026-12-12）。它們的預設是 0.5（`:2653`），而
    // `head_body.rs:54-55` 把 y 換成 `lerp(0.1, -0.1, ·)` —— 所以 0.5 給出的偏移是 **0**。
    // ⇒ 於是一張卡讀出 0.5 有**兩種身分**：**卡片真的寫中點**，或**這個 key 不在而這裡回退**，
    //   而兩者在畫面上是同一個樣子（高光少了一個固定的 y 位移）。參考那一側量到我們的亮點
    //   固定高約 9.5 列（≈0.045 UV），而 ±0.1 的跨距蓋得住它 ⇒ **所以要先分清那是哪一種**。
    //   而這一行印的是 **key 在不在**，不是那個值 —— 值已經印在 `extract.rs` 那一行了。
    if std::env::var("OK_DIAG").is_ok() {
        eprintln!("ok-extract: card highlight keys hlUpY={} hlDownY={} hlUpX={} hlDownX={} \
            hlUpId={} hlDownId={}",
            map_get(face, "hlUpY").is_some(), map_get(face, "hlDownY").is_some(),
            map_get(face, "hlUpX").is_some(), map_get(face, "hlDownX").is_some(),
            map_get(face, "hlUpId").is_some(), map_get(face, "hlDownId").is_some());
    }
    if let Some(v) = map_get(face, "hlUpY") {
        info.hl_up_y = as_f32(v);
    }
    if let Some(v) = map_get(face, "hlDownY") {
        info.hl_down_y = as_f32(v);
    }
    if let Some(c) = map_get(face, "whiteBaseColor") {
        info.white_base_color = parse_color(c);
    }
    if let Some(c) = map_get(face, "whiteSubColor") {
        info.white_sub_color = parse_color(c);
    }
    if let Some(c) = map_get(face, "lipLineColor") {
        info.lip_line_color = parse_color(c);
    }
    if let Some(h) = map_get(face, "hlUpColor").or_else(|| map_get(face, "hlDownColor")) {
        info.eye_hi_color = parse_color(h);
    }
    if let Some(pupil) = map_get(face, "pupil").and_then(|v| v.as_array()) {
        for (i, p) in pupil.iter().take(2).enumerate() {
            info.pupil_ids[i] = map_get(p, "id").map(as_i32).unwrap_or(info.pupil_ids[i]);
            info.pupils[i].id = info.pupil_ids[i];
            if let Some(col) = map_get(p, "baseColor") {
                info.pupils[i].base_color = parse_color(col);
            }
            if let Some(col) = map_get(p, "subColor") {
                info.pupils[i].sub_color = parse_color(col);
            }
            info.pupils[i].grad_mask_id =
                map_get(p, "gradMaskId").map(as_i32).unwrap_or(info.pupils[i].grad_mask_id);
            info.pupils[i].grad_blend =
                map_get(p, "gradBlend").map(as_f32).unwrap_or(info.pupils[i].grad_blend);
            info.pupils[i].grad_offset_y =
                map_get(p, "gradOffsetY").map(as_f32).unwrap_or(info.pupils[i].grad_offset_y);
            info.pupils[i].grad_scale =
                map_get(p, "gradScale").map(as_f32).unwrap_or(info.pupils[i].grad_scale);
        }
        if let Some(first) = pupil.first() {
            if let Some(col) = map_get(first, "baseColor")
                .or_else(|| map_get(first, "color"))
                .or_else(|| map_get(first, "mainColor"))
            {
                let c = parse_color(col);
                // **Same shape as the hair floor, and never heard from.** Four of these live in this
                // file; the hair one (`> 0.04`) handed the shader 0.15 where the original hands it 0,
                // and it stayed hidden all evening because nothing printed when it skipped. Each line
                // below names which card would trigger it, so the trigger doubles as a search (2026-12-12).
                if c[0] + c[1] + c[2] > 0.05 {
                    info.eye_color = c;
                } else {
                    crate::profile::line(format!(
                        "ok-extract: EYECOLOR skipped=pupil.baseColor value={c:?} sum={} floor=0.05 \
                         (a card whose pupil base colour is near black keeps the default instead)",
                        c[0] + c[1] + c[2]));
                }
            }
            if let Some(col) = map_get(first, "subColor") {
                info.eye_sub_color = parse_color(col);
            }
        }
    }
    if let Some(col) = map_get(face, "eyebrowColor") {
        info.eyebrow_color = parse_color(col);
    }
    if let Some(col) = map_get(face, "eyelineColor") {
        info.eyeline_color = parse_color(col);
    }
    if let Some(mk) = map_get(face, "baseMakeup") {
        info.cheek_id = map_get(mk, "cheekId").map(as_i32).unwrap_or(info.cheek_id);
        if let Some(c) = map_get(mk, "cheekColor") {
            info.cheek_color = parse_color(c);
        }
        if let Some(a) = map_get(mk, "paintId").and_then(|v| v.as_array()) {
            for (i, x) in a.iter().take(2).enumerate() {
                info.paint_ids[i] = as_i32(x);
            }
        }
        if let Some(a) = map_get(mk, "paintColor").and_then(|v| v.as_array()) {
            for (i, x) in a.iter().take(2).enumerate() {
                info.paint_colors[i] = parse_color(x);
            }
        }
        if let Some(a) = map_get(mk, "paintLayout").and_then(|v| v.as_array()) {
            for (i, x) in a.iter().take(2).enumerate() {
                info.paint_layouts[i] = vec4(x);
            }
        }
        info.eyeshadow_id = map_get(mk, "eyeshadowId").map(as_i32).unwrap_or(info.eyeshadow_id);
        if let Some(c) = map_get(mk, "eyeshadowColor") {
            info.eyeshadow_color = parse_color(c);
        }
        info.lip_id = map_get(mk, "lipId").map(as_i32).unwrap_or(info.lip_id);
        if let Some(c) = map_get(mk, "lipColor") {
            info.lip_color = parse_color(c);
        }
    }
}

fn apply_body(body: &Value, info: &mut CardInfo) {
    for (key, values) in [("paintId", &mut info.body_paint_ids), ("paintLayoutId", &mut info.body_paint_layout_ids)] {
        if let Some(array) = map_get(body, key).and_then(Value::as_array) {
            for (value, stored) in array.iter().zip(values) { *stored = as_i32(value); }
        }
    }
    for (key, values, decode) in [
        ("paintColor", &mut info.body_paint_colors, parse_color as fn(&Value) -> [f32; 4]),
        ("paintLayout", &mut info.body_paint_layouts, vec4 as fn(&Value) -> [f32; 4]),
    ] {
        if let Some(array) = map_get(body, key).and_then(Value::as_array) {
            for (value, stored) in array.iter().zip(values) { *stored = decode(value); }
        }
    }
    info.bust_softness = map_get(body, "bustSoftness").map(as_f32).unwrap_or(info.bust_softness);
    info.bust_weight = map_get(body, "bustWeight").map(as_f32).unwrap_or(info.bust_weight);
    info.body_detail_id = map_get(body, "detailId").map(as_i32).unwrap_or(info.body_detail_id);
    info.body_detail_power = map_get(body, "detailPower").map(as_f32).unwrap_or(info.body_detail_power);
    info.skin_gloss_power = map_get(body, "skinGlossPower").map(as_f32).unwrap_or(info.skin_gloss_power);
    info.nail_gloss_power = map_get(body, "nailGlossPower").map(as_f32).unwrap_or(info.nail_gloss_power);
    info.body_draw_add_line = map_get(body, "drawAddLine").and_then(Value::as_bool).unwrap_or(info.body_draw_add_line);
    if let Some(shape) = map_get(body, "shapeValueBody") {
        info.shape_body = float_array(shape);
    }
    info.type_bone = map_get(body, "typeBone").map(as_i32).unwrap_or(info.type_bone);
    // **The highest floor of the four, and the one with the widest reach**: it decides the whole body's
    // and face's skin colour, not one part. Trigger: a card whose `skinMainColor` channels sum to 0.15
    // or less -- a deliberately dark skin tone. None of the four floors has a basis in the original,
    // which reads these fields straight; the hair one (`> 0.04`) is the member already measured
    // (20 cards, 1 triggered, and on that one we delivered the wrong colour) (2026-12-12).
    for key in ["skinMainColor", "skinColor", "mainColor", "color"] {
        if let Some(c) = map_get(body, key) {
            let col = parse_color(c);
            if col[0] + col[1] + col[2] > 0.15 {
                info.skin_color = col;
                crate::profile::line(format!(
                    "ok-extract: SKINCOLOR picked={key} value={col:?} sum={} floor=0.15",
                    col[0] + col[1] + col[2]));
                break;
            }
            crate::profile::line(format!(
                "ok-extract: SKINCOLOR skipped={key} value={col:?} sum={} floor=0.15 \
                 (below the floor, so the next key is tried -- a deliberately dark skin tone)",
                col[0] + col[1] + col[2]));
        }
    }
    if let Some(c) = map_get(body, "skinSubColor") {
        let col = parse_color(c);
        if col[0] + col[1] + col[2] > 0.05 {
            info.skin_sub_color = col;
        } else {
            crate::profile::line(format!(
                "ok-extract: SKINSUB skipped=skinSubColor value={col:?} sum={} floor=0.05 \
                 (a card whose skin sub colour is near black keeps the default instead)",
                col[0] + col[1] + col[2]));
        }
    }
    if let Some(c) = map_get(body, "nailColor") {
        info.nail_color = parse_color(c);
    }
    if let Some(n) = map_get(body, "nipId") {
        info.nip_id = as_i32(n);
    }
    if let Some(c) = map_get(body, "nipColor") {
        info.nip_color = parse_color(c);
    }
    if let Some(v) = map_get(body, "nipGlossPower") {
        info.nip_gloss_power = as_f32(v);
    }
    if let Some(n) = map_get(body, "areolaSize") {
        info.areola_size = as_f32(n);
    }
    if let Some(n) = map_get(body, "underhairId") {
        info.underhair_id = as_i32(n);
    }
    if let Some(c) = map_get(body, "underhairColor") {
        info.underhair_color = parse_color(c);
    }
}

pub(crate) fn parse_color(v: &Value) -> [f32; 4] {
    let mut c = [1.0f32, 1.0, 1.0, 1.0];
    if let Some(arr) = v.as_array() {
        for (i, x) in arr.iter().take(4).enumerate() {
            c[i] = as_f32(x);
        }
        return c;
    }
    if let Some(r) = map_get(v, "r").or_else(|| map_get(v, "0")) {
        c[0] = as_f32(r);
        c[1] = map_get(v, "g").or_else(|| map_get(v, "1")).map(as_f32).unwrap_or(c[1]);
        c[2] = map_get(v, "b").or_else(|| map_get(v, "2")).map(as_f32).unwrap_or(c[2]);
        c[3] = map_get(v, "a").or_else(|| map_get(v, "3")).map(as_f32).unwrap_or(1.0);
    }
    c
}

fn pick_hair_color(raw: &[Option<[f32; 4]>; 3], other: Option<[f32; 4]>) -> Option<[f32; 4]> {
    // ChaControl.ChangeSettingHairColor: _Color = baseColor.
    //
    // **And the original means that literally.** `ChaControl.cs:4396` is
    // `material.SetColor(ChaShader._Color, hair.parts[parts].baseColor)` -- a plain `SetColor` of the
    // card's stored float, with no conversion on either side (and no `[Gamma]` anywhere in the tree, so
    // Unity does none either). `_Color2` and `_Color3` get `startColor`/`endColor` at `:4404`/`:4412`.
    //
    // The `> 0.04` floor below therefore departs from the line it cites: a card whose `baseColor` is black
    // falls through to `startColor`, so we hand the shader 0.0196 where the original hands it 0. That is
    // the pair the B line measured on c12 (original `_Color` 0,0,0; ours 0.0196), and in linear space it
    // predicts most of our hair brightness: their decomposition puts the picture at 47.3 with c = 0.0196
    // and ~16 with c = 0 (the original is <= 6, so the rest is another term, and `A` contains rim).
    //
    // **The arm, default off** (`OK_HAIR_BASECOLOR=1`): take `baseColor` as the original does, floor and
    // all. It stays off because it changes every card's hair -- the floor was presumably put there for
    // cards that store no usable `baseColor`, and which cards those are has not been counted (2026-12-12).
    let strict = std::env::var("OK_HAIR_BASECOLOR").ok().as_deref() == Some("1");
    for (key, col) in ["baseColor", "startColor", "endColor"].into_iter().zip(raw) {
        if let Some(c) = *col {
            if strict && key == "baseColor" {
                crate::profile::line(format!(
                    "ok-extract: HAIRCOLOR picked=baseColor(strict) value={c:?} sum={} \
                     (the original's ChaControl.cs:4396 does exactly this)", c[0] + c[1] + c[2]));
                return Some(c);
            }
            if c[0] + c[1] + c[2] > 0.04 {
                crate::profile::line(format!(
                    "ok-extract: HAIRCOLOR picked={key} value={c:?} sum={} floor=0.04 \
                     (the original always uses baseColor for _Color; OK_HAIR_BASECOLOR=1 does that)",
                    c[0] + c[1] + c[2]));
                return Some(c);
            }
            crate::profile::line(format!(
                "ok-extract: HAIRCOLOR skipped={key} value={c:?} sum={} floor=0.04 \
                 (below the floor, so the next key is tried -- the original would have used this)",
                c[0] + c[1] + c[2]));
        }
    }
    other
}

/// The colour of a hair by the keys older cards have: `color` where it is one, then the first of `colorInfo`.
fn other_hair_color(part: &Value) -> Option<[f32; 4]> {
    if let Some(c) = map_get(part, "color").map(parse_color).filter(|c| c[0] + c[1] + c[2] > 0.04) { return Some(c); }
    if let Some(info) = map_get(part, "colorInfo")
        .or_else(|| map_get(part, "acsColorParts"))
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
    {
        if let Some(col) = map_get(info, "baseColor").or_else(|| map_get(info, "color")) {
            return Some(parse_color(col));
        }
        return Some(parse_color(info));
    }
    None
}

fn apply_hair(hair: &Value, info: &mut CardInfo) {
    info.hair_gloss_id = map_get(hair, "glossId").map(as_i32).unwrap_or(0);
    if std::env::var("OK_DIAG").is_ok() {
        if let Some(m) = hair.as_map() {
            let keys: Vec<String> = m
                .iter()
                .map(|(k, v)| {
                    let ks = k.as_str().unwrap_or("?");
                    let vs = match v {
                        Value::Map(_) => "{map}".to_string(),
                        Value::Array(a) => format!("[array {}]", a.len()),
                        other => format!("{other:?}"),
                    };
                    format!("{ks}={vs}")
                })
                .collect();
            eprintln!("ok-extract: hair block keys: {}", keys.join(", "));
        }
        if let Some(parts) = map_get(hair, "parts").and_then(|v| v.as_array()) {
            for (i, p) in parts.iter().enumerate() {
                if let Some(m) = p.as_map() {
                    let keys: Vec<String> = m
                        .iter()
                        .map(|(k, _)| k.as_str().unwrap_or("?").to_string())
                        .collect();
                    eprintln!("ok-extract: hair part {i} keys: {}", keys.join(", "));
                    if let Some(ac) = map_get(p, "acsColor") {
                        let cols: Vec<String> = ac
                            .as_array()
                            .map(|a| a.iter().map(|c| format!("{:?}", parse_color(c))).collect())
                            .unwrap_or_default();
                        eprintln!("ok-extract: hair part {i} acsColor={}", cols.join(" "));
                    }
                    if let Some(ci) = map_get(p, "colorInfo") {
                        eprintln!("ok-extract: hair part {i} colorInfo={ci:?}");
                    }
                }
            }
        }
    }
    if let Some(parts) = map_get(hair, "parts").and_then(|v| v.as_array()) {
        let mut best = info.hair_color;
        let mut best_chroma = -1.0f32;
        for (i, part) in parts.iter().take(4).enumerate() {
            info.hair_ids[i] = map_get(part, "id").map(as_i32).unwrap_or(0);
            info.hair_parts[i].id = info.hair_ids[i];
            info.hair_parts[i].no_shake = map_get(part, "noShake").and_then(Value::as_bool).unwrap_or(false);
            info.hair_parts[i].length = map_get(part, "length").map(as_f32).unwrap_or(0.0);
            if let Some(v) = map_get(part, "pos") {
                info.hair_parts[i].pos = vec3(v);
            }
            if let Some(v) = map_get(part, "rot") {
                info.hair_parts[i].rot = vec3(v);
            }
            if let Some(v) = map_get(part, "scl") {
                info.hair_parts[i].scl = vec3(v);
            }
            info.hair_parts[i].raw = ["baseColor", "startColor", "endColor"].map(|key| map_get(part, key).map(parse_color));
            info.hair_parts[i].other = other_hair_color(part);
            let picked = info.hair_parts[i].settle();
            if let Some(c) = map_get(part, "outlineColor") {
                info.hair_parts[i].outline_color = parse_color(c);
            }
            if let Some(c) = map_get(part, "glossColor") {
                info.hair_parts[i].gloss_color = parse_color(c);
            }
            if std::env::var("OK_DIAG").is_ok() {
                eprintln!(
                    "ok-extract: hair part {i} id={} base={:?} start={:?} end={:?}",
                    info.hair_parts[i].id,
                    info.hair_parts[i].color,
                    info.hair_parts[i].start_color,
                    info.hair_parts[i].end_color
                );
                for k in ["outlineColor", "glossColor", "acsColor"] {
                    if let Some(c) = map_get(part, k) {
                        eprintln!("ok-extract: hair part {i} {k}={:?}", parse_color(c));
                    }
                }
            }
            if let Some(col) = picked {
                let mx = col[0].max(col[1]).max(col[2]);
                let mn = col[0].min(col[1]).min(col[2]);
                let chroma = mx - mn;
                if info.hair_ids[i] != 0 && chroma >= best_chroma {
                    best = col;
                    best_chroma = chroma;
                }
            }
        }
        info.hair_color = best;
    }
}

fn read_len_prefixed_maps(bytes: &[u8]) -> Vec<Value> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos + 4 <= bytes.len() {
        let Ok(raw) = bytes[pos..pos + 4].try_into() else {
            break;
        };
        let n = u32::from_le_bytes(raw) as usize;
        pos += 4;
        if n == 0 || pos + n > bytes.len() {
            break;
        }
        if let Some(v) = read_msgpack(&bytes[pos..pos + n]) {
            out.push(v);
        }
        pos += n;
    }
    out
}

fn apply_custom(val: &Value, raw: &[u8], info: &mut CardInfo) {
    if let Some(face) = map_get(val, "face") {
        apply_face(face, info);
        if let Some(body) = map_get(val, "body") {
            apply_body(body, info);
        }
        if let Some(hair) = map_get(val, "hair") {
            apply_hair(hair, info);
        }
        return;
    }
    if map_get(val, "shapeValueFace").is_some() {
        apply_face(val, info);
    }
    let parts = read_len_prefixed_maps(raw);
    if let Some(face) = parts.get(0) {
        apply_face(face, info);
    }
    if let Some(body) = parts.get(1) {
        apply_body(body, info);
    }
    if let Some(hair) = parts.get(2) {
        apply_hair(hair, info);
    }
}

pub fn parse_card(path: &Path) -> Result<CardInfo, String> {
    parse_card_outfit(path, 0)
}

/// A card file's bytes. Every open reads the card it opens (its pack, its physics), and a conversion opens one card 42
/// times (cards run to tens of MB): while a card pack is recorded, the last two are kept and read again only when the
/// length or time changes. Other opens (the game's, each card once, up to ~160 MB an OK card) read the file.
pub(crate) fn card_file_bytes(path: &Path) -> std::io::Result<std::sync::Arc<Vec<u8>>> {
    use std::sync::{Arc, Mutex};
    type Stamp = (std::path::PathBuf, u64, std::time::SystemTime);
    static LAST: Mutex<Vec<(Stamp, Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
    // A bred child that depends on her parents opens with their packs and answers (breed::with_parents).
    let read = |path: &Path| crate::breed::with_parents(std::fs::read(path)?, path).map_err(std::io::Error::other);
    if !crate::oklib::recording_card_pack() { return read(path); }
    let m = std::fs::metadata(path)?;
    let stamp = m.modified().ok().map(|t| (path.to_path_buf(), m.len(), t));
    if let Some(key) = &stamp {
        if let Some((_, hit)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| k == key) { return Ok(hit.clone()); }
    }
    let bytes = read(path)?;
    // Read before the stamp is trusted: a file written meanwhile changes its time and is read again next time.
    if let Some(key) = stamp {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.len() >= 2 { last.remove(0); }
        last.push((key, bytes.clone()));
    }
    Ok(bytes)
}

/// Marks the outfit number of a parse made for her looks alone.
const LOOKS_PARSE: i32 = 1 << 24;
pub fn parse_card_outfit(path: &Path, outfit: i32) -> Result<CardInfo, String> {let _spot=crate::profile::spot("parse_card_outfit");
    // The same card file opened again (every outfit and garment state of a conversion, a reader switching outfits):
    // read and parsed once while its length and time stay the same. The Studio state is applied to each copy.
    use std::sync::Mutex;
    static PARSED: Mutex<Vec<((std::path::PathBuf, u64, std::time::SystemTime, i32), CardInfo)>> = Mutex::new(Vec::new());
    let stamp = card_stamp(path).map(|(p, len, time)| (p, len, time, outfit));
    // An original card's view has just read every outfit of it (`parse_card_all_outfits`): that parse, not another. Its
    // open used to read the card and its MaterialEditor pictures a second time, 560-650 ms for a 40 MB card
    // (星街彗星, March 7th, 兔田佩克拉; 2026-12-22).
    let read = card_stamp(path).and_then(|s| LAST_ALL.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        .filter(|(k, _)| *k == s).and_then(|(_, all)| all.iter().find(|(o, _)| *o == outfit).map(|(_, info)| info.clone())));
    let hit = read.or_else(|| stamp.as_ref().and_then(|key| PARSED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| k == key || (crate::looks::only_her() && (&k.0, k.1, k.2, k.3) == (&key.0, key.1, key.2, key.3 | LOOKS_PARSE))).map(|(_, info)| info.clone())));
    let mut info = match hit {
        Some(info) => info,
        None => {
            let data = crate::gamefs::read(path).map_err(|e| format!("read card: {e}"))?;
            let info = parse_card_bytes_mode(&data, outfit, true)?;
            // (A looks open's parse lacks her clothes' pictures: no other open may take it.)
            if let Some(key) = stamp.map(|(p, len, time, o)| (p, len, time, if crate::looks::only_her() { o | LOOKS_PARSE } else { o })) {
                let mut parsed = PARSED.lock().unwrap_or_else(|e| e.into_inner());
                if parsed.len() >= 8 { parsed.remove(0); }
                parsed.push((key, info.clone()));
            }
            info
        }
    };
    crate::studio_status::apply(&mut info);
    Ok(info)
}

/// (file, length, write time): what a remembered parse of a card is good for.
type CardStamp = (std::path::PathBuf, u64, std::time::SystemTime);
fn card_stamp(path: &Path) -> Option<CardStamp> { let m = crate::gamefs::metadata(path).ok()?; Some((path.to_path_buf(), m.len(), m.modified().ok()?)) }
/// The outfits `parse_card_all_outfits` read last, one card's, before the Studio state is applied.
static LAST_ALL: std::sync::Mutex<Option<(CardStamp, Vec<(i32, CardInfo)>)>> = std::sync::Mutex::new(None);

/// **Every outfit of a card, from one read of its file.** What `parse_card_outfit` gives for outfit 0..count, one
/// after another -- the same parser with the same switches, the Studio state applied to each -- but the file is read
/// once and the MaterialEditor PNG dictionary (the bulk of a large card) is decoded once and shared. Asked outfit by
/// outfit, a 12-outfit card overflowed `parse_card_outfit`'s eight remembered parses on every pass, so each pass read
/// and parsed the whole file again: `SPOT parse_card_outfit 4942.9ms x36` on one open of 星街彗星 (2026-12-22, the
/// view's `card_zipmods` asks every outfit, and it is asked three times per open).
pub(crate) fn parse_card_all_outfits(path: &Path) -> Result<Vec<CardInfo>, String> {
    let _spot = crate::profile::spot("parse_card_all_outfits");
    let stamp = card_stamp(path);
    let kept = stamp.as_ref().and_then(|s| LAST_ALL.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(k, _)| k == s).map(|(_, all)| all.clone()));
    if let Some(all) = kept { return Ok(all.into_iter().map(|(_, mut info)| { crate::studio_status::apply(&mut info); info }).collect()); }
    let data = crate::gamefs::read(path).map_err(|e| format!("read card: {e}"))?;
    let mut cache = PngDictionaryCache::default();
    let first = parse_card_bytes_mode_cached(&data, 0, true, Some(&mut cache))?;
    let count = first.coordinate_count.max(1);
    let mut all = Vec::with_capacity(count as usize);
    all.push((0, first));
    // An outfit that does not parse is left out, as the per-outfit loops did (`let Ok(..) else { continue }`).
    for outfit in 1..count as i32 {
        if let Ok(info) = parse_card_bytes_mode_cached(&data, outfit, true, Some(&mut cache)) { all.push((outfit, info)); }
    }
    if let Some(s) = stamp { *LAST_ALL.lock().unwrap_or_else(|e| e.into_inner()) = Some((s, all.clone())); }
    Ok(all.into_iter().map(|(_, mut info)| { crate::studio_status::apply(&mut info); info }).collect())
}

pub(crate) fn parse_card_bytes(data: &[u8], outfit: i32) -> Result<CardInfo, String> {
    let mut info = parse_card_bytes_mode(data, outfit, true)?;
    // An OK Studio scene's character state (only while a session is opened for it).
    crate::studio_status::apply(&mut info);
    Ok(info)
}

// Keep MaterialEditor's opaque dictionary borrowed until its individual PNGs
// acquire shared ownership. All other plugin values retain the legacy parser's
// representation, including duplicate keys and the optional four-byte prefix.
fn read_card_extended(bytes: &[u8]) -> Option<(Value,Vec<Option<&[u8]>>)> {
    use rmpv::ValueRef;
    fn get<'a,'b>(v:&'b ValueRef<'a>,key:&str)->Option<&'b ValueRef<'a>> {
        let ValueRef::Map(map)=v else{return None};
        map.iter().find(|(k,_)|matches!(k,ValueRef::String(s) if s.as_str()==Some(key))).map(|(_,v)|v)
    }
    fn own(v:&ValueRef<'_>,skip:&ValueRef<'_>)->Value {
        if std::ptr::eq(v,skip){return Value::Nil;}
        match v {
            ValueRef::Array(a)=>Value::Array(a.iter().map(|v|own(v,skip)).collect()),
            ValueRef::Map(m)=>Value::Map(m.iter().map(|(k,v)|(own(k,skip),own(v,skip))).collect()),
            _=>v.to_owned(),
        }
    }
    let mut decoded=None;
    for input in [Some(bytes),bytes.get(4..)].into_iter().flatten(){
        if let Ok(value)=rmpv::decode::read_value_ref(&mut Cursor::new(input)){
            if matches!(value,ValueRef::Map(_)|ValueRef::Array(_)){decoded=Some(value);break;}
        }
    }
    let value=decoded?;
    let ValueRef::Map(map)=&value else{return Some((value.to_owned(),Vec::new()));};
    let mut dictionaries=Vec::with_capacity(map.len());let mut owned=Vec::with_capacity(map.len());
    for (key,plugin) in map {
        let material=matches!(key,ValueRef::String(s) if s.as_str().is_some_and(|s|s.to_ascii_lowercase().contains("materialeditor")));
        let dictionary=if material {
            let data=match plugin {ValueRef::Array(a)=>a.get(1),_=>get(plugin,"1").or(Some(plugin))};
            data.and_then(|data|get(get(data,"data").unwrap_or(data),"TextureDictionary"))
        }else{None};
        // Non-binary legacy encodings retain the original owned path.
        let bytes=dictionary.and_then(|v|match v{ValueRef::Binary(b)=>Some(*b),_=>None});
        owned.push((key.to_owned(),if bytes.is_some(){own(plugin,dictionary.unwrap())}else{plugin.to_owned()}));
        dictionaries.push(bytes);
    }
    Some((Value::Map(owned),dictionaries))
}

pub(crate) fn parse_card_bytes_mode(data: &[u8], outfit: i32, apply_shape_plugins: bool) -> Result<CardInfo, String> {
    parse_card_bytes_mode_cached(data,outfit,apply_shape_plugins,None)
}
fn card_diagnostics_enabled()->bool {
    std::env::var_os("OK_DIAG").is_some() || std::env::var_os("OK_APPEARANCE_PROFILE").is_some()
}
pub(crate) fn parse_card_bytes_cached(data:&[u8],outfit:i32,cache:&mut PngDictionaryCache)->Result<CardInfo,String>{
    parse_card_bytes_mode_cached(data,outfit,true,Some(cache))
}
/// The marker a character card carries right after its PNG, without parsing the rest of the card:
/// `【KoiKatuChara】` (Koikatsu 1), `【KoiKatuCharaSun】` (Sunshine), `【KoiKatuCharaSP】` (the Special Patch).
/// None when the bytes are not a character card.
pub fn card_marker(data: &[u8]) -> Option<String> {
    let iend = find_iend_end(data)?;
    let mut cur = Cursor::new(data.get(iend..)?);
    let _product = read_i32_le(&mut cur).ok()?;
    read_dotnet_string(&mut cur).ok()
}

/// The token an open's error carries when the file is a coordinate (clothes) card rather than a character card.
/// The reader matches this prefix and shows `reader.load.clothes_card_not_character` in the player's language;
/// nothing else may be keyed on the sentence after it, which is for the command line.
pub const CLOTHES_CARD_ERROR: &str = "okerr:clothes-card";

/// A **Koikatsu 1** marker, which is a different game from Sunshine with its own vanilla id lists; the Sunshine
/// and Special Patch markers both say "CharaSun"/"CharaSP", so this is exact equality, not a substring.
/// One place for the literal: three asked it separately (this, `shoes_type_default`, and since 2026-12-08 the
/// open's cross-generation line), and a substring reading of any of them calls every Sunshine card a KK card.
pub(crate) fn marker_is_kk(marker: &str) -> bool { marker.trim() == "【KoiKatuChara】" }

/// A **Koikatsu 1** card. `CardInfo::marker` is the same answer without the bytes (`marker_is_kk`).
pub fn card_is_kk(data: &[u8]) -> bool {
    card_marker(data).is_some_and(|m| marker_is_kk(&m))
}

/// `ChaFileStatus.shoesType` when the card's Status block does not carry it: **the card's own game's** default.
/// Koikatsu 1's `Init()` sets 0, the indoor slot (kk_decomp `Assembly-CSharp/ChaFileStatus.cs:112`); Sunshine's
/// sets 1 and forces 1 again at the end of its load (kks_decomp `ChaFileStatus.cs:112`, `:231`). Both shoe slots
/// are category 112 and only the selected one is drawn (`ChaControl:1575`), so this decides which shoe is worn.
pub(crate) fn shoes_type_default(marker: &str) -> u8 {
    if marker_is_kk(marker) { 0 } else { 1 }
}

/// Which shoe slot an open draws (`ChaControl:1575`: slot 7 while `shoesType == 0`, slot 8 while it is 1).
/// Sunshine **forces** `shoesType = 1` at the end of its load (kks_decomp `ChaFileStatus.cs:231`), so a Sunshine
/// card is always the outer slot whatever it stored; a Koikatsu 1 card keeps its own `shoesType`, which defaults
/// to 0 (`shoes_type_default`). The open used to ask neither and take 1 flat (`unity::requested_shoes_type`),
/// which drew KK cards' outer-slot id out of the one list both slots share -- card 08's 上履き came out as
/// ハイカットスニーカー and card 12 had no shoe (B 線 2026-12-04). `OK_SHOES_TYPE` still overrides both.
pub fn worn_shoes_type(card: &CardInfo) -> u8 {
    if let Some(forced) = std::env::var("OK_SHOES_TYPE").ok().and_then(|v| v.parse().ok()) { return forced; }
    if card.marker.trim() == "【KoiKatuChara】" { card.status_shoes_type.min(1) } else { 1 }
}

/// `fileStatus.visibleSonAlways`: **whether the son object is drawn at all**, which is a different question from
/// UncensorSelector's `DisplayPenis` (that one is the plugin's own "which one, and does the maker show it").
///
/// Measured from both games' decompiled sources, and the two answers agree:
/// * `ChaFileStatus.MemberInit()` leaves it **true** (kk_decomp `ChaFileStatus.cs:148`, kks_decomp the same line),
///   and the Status block is never read from a card at all (`parse_card_bytes_mode_cached`), so that is the value a
///   card arrives with.
/// * CharaStudio's own `ChaControl.Initialize` then sets it true again (kk_decomp
///   `Managed/CharaStudio_Data/Assembly-CSharp/ChaControl.cs:241`) -- **but adding a card overwrites it**:
///   `AddObjectMale.cs:133` / `AddObjectFemale.cs:169` assign `_info.visibleSon`, and `OICharInfo.visibleSon` is a
///   plain field with no initializer, i.e. **false** (`Studio/OICharInfo.cs:89`). `AddObjectAssist.UpdateState`
///   applies it, and the Studio build's `ChaControl.cs:1241` gates the `S_Son` object's active state on it.
/// * UncensorSelector deliberately does **not** overwrite it in Studio:
///   `fileStatus.visibleSonAlways = (StudioAPI.InsideStudio ? visibleSonAlways : DisplayPenis)`
///   (kk_decomp `KK_Plugins/KK_UncensorSelector/KK_Plugins/UncensorSelector.cs:468`).
///
/// So a card freshly added in CharaStudio draws **no son, whatever `DisplayPenis` the card carries**: card 12 says
/// `DisplayPenis = true` and the original Studio still draws none (B 線 2026-12-04). Its mesh is still loaded and
/// attached, exactly as the plugin loads it; this is only the active gate.
///
/// **Outside Studio it is the other way round** (2026-12-16, read again from kk_decomp): the game's own
/// `ChaControl.cs:243` sets it false only for a female (`_sex == 1`), and UncensorSelector then writes
/// `visibleSonAlways = DisplayPenis` (`UncensorSelector.cs:468`, `DisplayPenis` defaulting to `sex == 0` at `:233`).
/// The S_Son object is active when this **and** his clothes are off (`ChaControl.cs:1246`, `YS_Assist.SetActiveControl`
/// requires every flag) -- the H scene's "his bottoms off shows it" (`OKHScene.cpp`, `SetGenitalVisible`).
/// So outside Studio the second gate repeats the first (`DisplayPenis`, `mods::genital_displayed_with`): it is
/// `true` here and the conjunction is the first gate alone.
///
/// Until 2026-12-16 this answered "false unless `OK_VISIBLE_SON` is set" everywhere: the 12-04 cut compared the card
/// reader with CharaStudio ("the only original we can compare a card reader against") and so copied Studio's special
/// case onto every open. Nobody set the variable, so the one-on-one's man had no son at all and the reader's
/// "show it" checkbox showed nothing (Docs/ERROR_LOG.md 2026-12-16).
///
/// Which case an open is in is the **caller's** to say, per thread (`SonGateStudio`, FFI `ok_open_son_gate_studio`):
/// OK Studio adding a card is the Studio case; the card reader, the street, the one-on-one and the H scene are not
/// (they are the maker and normal play). Not saying anything is the non-Studio answer, so a caller that never heard
/// of this flag gets the original's behaviour. `OK_VISIBLE_SON` is only a test override now: set and not `0`/`no`/
/// `false`/`off` forces it on, one of those forces it off.
///
/// **Known simplification**: the Studio case here is always `false`, which is right for a card **added** in Studio
/// (`AddObjectMale.cs:133` assigns `_info.visibleSon`, and `OICharInfo.cs:89` gives it no initializer). The plugin's
/// line is `InsideStudio ? <the existing value> : DisplayPenis` (`UncensorSelector.cs:468`), so a Studio **scene
/// loaded** with `visibleSon = true` saved in it keeps true in the original and gets false here. If OK Studio's scene
/// files ever carry that value, the Studio case has to split into "add a card" and "load a scene".
pub fn son_is_drawn() -> bool {
    son_is_drawn_with(std::env::var("OK_VISIBLE_SON").ok().as_deref(), son_gate_is_studio())
}

/// The decision itself, so every answer is pinned without touching the environment or the thread.
/// `pub(crate)` because the decision that actually runs is the **conjunction** of this and
/// `mods::genital_displayed_with` (`mods::genital_shown`), and a gate on either half alone stays green
/// when the conjunction loses a conjunct.
pub(crate) fn son_is_drawn_with(override_env: Option<&str>, studio: bool) -> bool {
    match override_env.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => !matches!(v.to_ascii_lowercase().as_str(), "0" | "no" | "false" | "off"),
        // Studio: the value an added card gets, `OICharInfo.visibleSon` with no initializer. Elsewhere: `DisplayPenis`,
        // which the first gate already is.
        None => !studio,
    }
}

thread_local! { static SON_GATE_STUDIO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// This thread's next opens are a Studio add (`true`) or not (`false`, the default). Thread-scoped because an open
/// runs on the thread that called it; the caller sets it right around that call **on that thread**.
pub(crate) fn set_son_gate_studio(on: bool) { SON_GATE_STUDIO.with(|f| f.set(on)); }
pub(crate) fn son_gate_is_studio() -> bool { SON_GATE_STUDIO.with(|f| f.get()) }
/// Sets the Studio case for this thread while alive and puts the previous value back on drop -- an early return or
/// a panic cannot leave a pooled thread in the Studio case, where a later non-Studio open would inherit it and lose
/// his son only now and then (the hardest kind to find).
pub(crate) struct SonGateStudio(bool);
impl SonGateStudio {
    pub(crate) fn begin(on: bool) -> Self { let before = son_gate_is_studio(); set_son_gate_studio(on); Self(before) }
}
impl Drop for SonGateStudio { fn drop(&mut self) { set_son_gate_studio(self.0); } }

#[test]
fn a_cards_guid_is_trimmed_at_the_ends_only_like_sideloader() {
    // Cards carry stray whitespace around ModID and every lookup downstream is an exact match, so an installed
    // mod read as "not in this installation" and the item went missing (2026-12-17: `"Morimiya "`,
    // `"[YueFengyu]柊筱娅 "`). Sideloader trims on both sides -- `ResolveInfo.cs` `_guid = value?.Trim()`,
    // `UniversalAutoResolver.cs` `guid = guid?.Trim()` before every `x.GUID == guid`.
    let blob = |mod_id: &str| {
        let val = rmpv::Value::Map(vec![
            (rmpv::Value::from("ModID"), rmpv::Value::from(mod_id)),
            (rmpv::Value::from("Slot"), rmpv::Value::from(901)),
            (rmpv::Value::from("CategoryNo"), rmpv::Value::from(105)),
            (rmpv::Value::from("Property"), rmpv::Value::from("outfit0.ChaFileClothes.ClothesTop")),
        ]);
        let mut bytes = Vec::new();
        rmpv::encode::write_value(&mut bytes, &val).unwrap();
        let mut out = Vec::new();
        parse_resolve_blob(&bytes, &mut out);
        out
    };
    for raw in ["Morimiya ", " Morimiya", "  Morimiya\t", "Morimiya"] {
        let got = blob(raw);
        assert_eq!(got.len(), 1, "{raw:?}");
        assert_eq!(got[0].mod_id, "Morimiya", "{raw:?}");
    }
    // **Only the ends.** A GUID may contain spaces inside it, and collapsing those would point the lookup at
    // nothing: the negative control for the trim.
    assert_eq!(blob("giuls.sunshine accessories")[0].mod_id, "giuls.sunshine accessories");
    assert_eq!(blob("  giuls.sunshine accessories  ")[0].mod_id, "giuls.sunshine accessories");
    // Whitespace only is no GUID at all, and an empty ModID is dropped as before.
    assert!(blob("   ").is_empty());
    assert!(blob("").is_empty());
}

#[test]
fn the_son_gate_is_open_outside_studio_and_closed_for_a_studio_add() {
    // Nothing set, not Studio: open (the maker, normal play, the H scene). This is the leg the 12-04 cut had wrong.
    for quiet in [None, Some(""), Some("  ")] { assert!(son_is_drawn_with(quiet, false), "{quiet:?}"); }
    // A Studio add with nothing overriding: closed (`OICharInfo.visibleSon`, no initializer).
    for quiet in [None, Some("")] { assert!(!son_is_drawn_with(quiet, true), "{quiet:?}"); }
    // The test override wins both ways, in both cases.
    for studio in [false, true] {
        for on in ["1", "2", " 1 ", "yes"] { assert!(son_is_drawn_with(Some(on), studio), "{on} {studio}"); }
        for off in ["0", "no", "false", "OFF"] { assert!(!son_is_drawn_with(Some(off), studio), "{off} {studio}"); }
    }
}

#[test]
fn the_studio_case_is_cleared_when_its_guard_goes_even_on_a_panic() {
    assert!(!son_gate_is_studio());
    { let _g = SonGateStudio::begin(true); assert!(son_gate_is_studio()); }
    assert!(!son_gate_is_studio(), "dropped guard leaves the thread in the Studio case");
    let r = std::panic::catch_unwind(|| { let _g = SonGateStudio::begin(true); panic!("an open failed"); });
    assert!(r.is_err());
    assert!(!son_gate_is_studio(), "a panic left the thread in the Studio case");
    // Nested: the inner guard puts the outer value back, not false.
    { let _o = SonGateStudio::begin(true); { let _i = SonGateStudio::begin(false); assert!(!son_gate_is_studio()); } assert!(son_gate_is_studio()); }
    assert!(!son_gate_is_studio());
}

#[test]
fn a_kk_card_wears_the_shoe_slot_it_saved_and_a_sunshine_card_always_the_outer_one() {
    let card = |marker: &str, saved: u8| CardInfo { marker: marker.to_string(), status_shoes_type: saved, ..CardInfo::default() };
    // A KK card's field is `shoes_type_default` = 0 (the indoor slot), since the parse does not read that game's
    // Status block at all -- 1 can only arrive from `OK_SHOES_TYPE` or from a caller setting the field itself,
    // and the field is still what decides, so both values are pinned here.
    assert_eq!(worn_shoes_type(&card("【KoiKatuChara】", 0)), 0);
    assert_eq!(worn_shoes_type(&card("【KoiKatuChara】", 1)), 1, "the field is what decides, whoever set it");
    // Sunshine's load forces 1, so every Sunshine card must stay on the outer slot whatever it stored. This is the
    // counter-test for the KK fix: getting it wrong moves the shoe of every KKS card.
    for saved in [0u8, 1] {
        assert_eq!(worn_shoes_type(&card("【KoiKatuCharaSun】", saved)), 1);
        assert_eq!(worn_shoes_type(&card("【KoiKatuCharaSP】", saved)), 1);
        assert_eq!(worn_shoes_type(&card("", saved)), 1, "an unknown marker keeps the Sunshine behaviour");
    }
}

#[test]
fn the_default_shoe_slot_is_the_cards_own_games() {
    // A KK card with no saved shoesType wears the indoor shoe: card 08's 上履き, not the ハイカットスニーカー of
    // the same id in the outer slot (B 線 2026-12-04).
    assert_eq!(shoes_type_default("【KoiKatuChara】"), 0);
    // The counter-cases, which must keep Sunshine's outer slot: every Sunshine and Special Patch card, and
    // anything whose marker we do not recognise (changing those would move every KKS card's shoe).
    for other in ["【KoiKatuCharaSun】", "【KoiKatuCharaSP】", "", "something else"] {
        assert_eq!(shoes_type_default(other), 1, "{other} must keep Sunshine's default shoe slot");
    }
}

#[test]
fn the_marker_tells_koikatsu_1_from_sunshine() {
    // A card is the PNG, then a product id, then the marker as a .NET length-prefixed string.
    let card = |marker: &str| {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(b"IEND");
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(&100i32.to_le_bytes());
        bytes.push(marker.len() as u8);
        bytes.extend_from_slice(marker.as_bytes());
        bytes
    };
    assert_eq!(card_marker(&card("【KoiKatuChara】")).as_deref(), Some("【KoiKatuChara】"));
    assert!(card_is_kk(&card("【KoiKatuChara】")));
    // Neither Sunshine nor the Special Patch is Koikatsu 1, and both contain "KoiKatuChara".
    for other in ["【KoiKatuCharaSun】", "【KoiKatuCharaSP】", "【KoiKatuClothes】", ""] {
        assert!(!card_is_kk(&card(other)), "{other} must not read as a Koikatsu 1 card");
    }
    assert_eq!(card_marker(b"not a png"), None);
}

pub(crate) fn parse_card_bytes_mode_cached(data:&[u8],outfit:i32,apply_shape_plugins:bool,
    mut cache:Option<&mut PngDictionaryCache>)->Result<CardInfo,String>{
    let iend = find_iend_end(&data).ok_or("PNG IEND not found")?;
    if iend >= data.len() {
        return Err("no payload after IEND".into());
    }
    let extra = &data[iend..];
    let mut cur = Cursor::new(extra);
    let _product = read_i32_le(&mut cur)?;
    let marker = read_dotnet_string(&mut cur)?;
    // **A coordinate card is one outfit, not a person**, and it says so right here: `【KoiKatuClothes】` where a
    // character card says `【KoiKatuChara…】`. Read as a character card it gets a few fields further and dies on
    // `bad header len` -- a sentence that tells the player nothing about what they picked (their own
    // `UserData/coordinate` folder is full of these). The token is what the reader matches to say it in their
    // language; the rest of the line is for the command line, which has no text table.
    if marker.contains("Clothes") {
        return Err(format!("{CLOTHES_CARD_ERROR}: this is a coordinate card ({}), one outfit rather than a \
            character -- wear it on a character instead of opening it as one", marker.trim()));
    }
    let _version = read_dotnet_string(&mut cur)?;
    let face_len = read_i32_le(&mut cur)?;
    if face_len < 0 {
        return Err("bad face len".into());
    }
    {
        use std::io::{Seek, SeekFrom};
        cur.seek(SeekFrom::Current(face_len as i64))
            .map_err(|_| "seek face")?;
    }
    let header_len = read_i32_le(&mut cur)? as usize;
    let pos = cur.position() as usize;
    if pos + header_len > extra.len() {
        return Err("bad header len".into());
    }
    let header_bytes = &extra[pos..pos + header_len];
    cur.set_position((pos + header_len) as u64);
    let header = rmpv::decode::read_value(&mut Cursor::new(header_bytes))
        .map_err(|e| format!("header msgpack: {e}"))?;
    let _total = read_i64_le(&mut cur)?;
    let base = cur.position() as usize;
    let blocks = lst_blocks(&header);

    let source_digest = {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (extra, apply_shape_plugins).hash(&mut hash);
        hash.finish()
    };
    // Which shoe slot is worn when the card's Status block does not say (`status_shoes_type`), and the two games
    // do not agree: Koikatsu 1's `ChaFileStatus.Init()` sets `shoesType = 0`, the indoor slot (kk_decomp
    // `Assembly-CSharp/ChaFileStatus.cs:112`), while Sunshine's sets 1 and its load forces 1 again at the end
    // (kks_decomp `ChaFileStatus.cs:112` and `:231`). Taking Sunshine's default for a KK card drew its **outer**
    // shoe id out of the one list both slots share: card 08's 上履き id 2 came out as ハイカットスニーカー
    // id 22, and card 12 got no shoe at all (B 線 2026-12-04).
    let shoes_type_default = shoes_type_default(&marker);
    let card_is_koikatsu_1 = marker.trim() == "【KoiKatuChara】";
    let mut info = CardInfo {
        head_mod_not_drawn: false,
        clothing_unlocked: false,
        source_digest,
        marker,
        lastname: String::new(),
        firstname: String::new(),
        nickname: String::new(),
        head_id: 0,
        hair_ids: [0; 4],
        hair_gloss_id: 0,
        hair_parts: Default::default(),
        shape_face: Vec::new(),
        shape_body: Vec::new(),
        bust_softness: 0.5,
        collider_overrides: crate::dbone::game_colliders::CardOverrides::default(),
        dynamic_bone_edits: Vec::new(),
        bust_weight: 0.5,
        clothes_ids: Vec::new(),
        clothes_emblem_ids: Vec::new(),
        clothes_emblem_field_present: Vec::new(),
        clothes_hide_opt: Vec::new(),
        sleeves_type: 0,
        clothes_colors: Vec::new(),
        clothes_patterns: Vec::new(),
        sub_parts_id: Vec::new(),
        hair_color: [1.0, 1.0, 1.0, 1.0],
        skin_color: [0.78, 0.56, 0.46, 1.0],
        clothes_color: [1.0, 1.0, 1.0, 1.0],
        eye_color: [0.32, 0.55, 0.88, 1.0],
        eye_sub_color: [0.32, 0.55, 0.88, 1.0],
        eyebrow_color: [0.12, 0.08, 0.10, 1.0],
        eyeline_color: [0.08, 0.06, 0.08, 1.0],
        accessory: Vec::new(),
        resolves: Vec::new(),
        nip_id: 0,
        nip_color: [1.0, 1.0, 1.0, 1.0],
        nip_gloss_power: 0.5,
        areola_size: 0.5,
        underhair_id: 0,
        underhair_color: [0.0, 0.0, 0.0, 1.0],
        skin_sub_color: [0.78, 0.56, 0.46, 1.0],
        nail_color: [1.0, 1.0, 1.0, 1.0],
        // Viewer targets female cards (Character.CreateFemale -> sex 1).
        sex: 1,
        ex_type: 0,
        type_bone: 0,
        nip_stand_rate: 0.0,
        pushup: None,
        unpushed_body: None,
        eyes_open_max: 1.0,
        eyebrow_open_max: 1.0,
        eyes_blink: true,
        hoho_aka_rate: 0.0,
        outfit_makeup: false,
        white_id: 0,
        eyebrow_id: 0,
        eyeline_up_id: 0,
        eyeline_down_id: 0,
        nose_id: 0,
        pupil_ids: [0, 0],
        pupil_width: 0.9,
        pupil_height: 0.9,
        pupil_x: 0.5,
        pupil_y: 0.5,
        lip_line_id: 0,
        double_tooth: false,
        mole_id: 0,
        mole_color: [1.0, 1.0, 1.0, 1.0],
        mole_layout: [0.5, 0.5, 0.0, 0.5],
        paint_layouts: [[0.5, 0.5, 0.5, 0.7], [0.5, 0.5, 0.5, 0.7]],
        body_paint_ids: [0; 2],
        body_paint_layout_ids: [0; 2],
        body_paint_colors: [[1.; 4]; 2],
        body_paint_layouts: [[0.5; 4]; 2],
        pupils: Default::default(),
        hl_up_id: 0,
        hl_down_id: 0,
        hl_up_color: [1.0, 1.0, 1.0, 1.0],
        hl_down_color: [1.0, 1.0, 1.0, 1.0],
        hl_up_y: 0.5,
        hl_up_x: 0.5,
        hl_down_x: 0.5,
        hl_down_y: 0.5,
        // 0 = the player's own config decides, and a fresh install has both off.
        foreground_eyes: 0,
        foreground_eyebrow: 0,
        detail_id: 0,
        body_detail_id: 0,
        // ChaFileBody constructor: detailPower=0, not the slider midpoint.
        body_detail_power: 0.0,
        skin_gloss_power: 0.0,
        skin_tuya_rate: 0.0,
        tears_lv: 0,
        status_eyebrow_ptn: -1,
        status_eyes_ptn: -1,
        status_mouth_ptn: -1,
        status_eyes_look_ptn: -1,
        status_neck_look_ptn: -1,
        status_coordinate: -1,
        status_shoes_type: shoes_type_default,
        status_clothes: Vec::new(),
        show_accessory: vec![true; 20],
        siru_lv: [0; 5],
        nail_gloss_power: 0.5,
        face_detail_power: 0.0,
        cheek_gloss_power: 0.0,
        lip_gloss_power: 0.0,
        body_draw_add_line: true,
        white_base_color: [1.0, 1.0, 1.0, 1.0],
        white_sub_color: [1.0, 1.0, 1.0, 1.0],
        lip_line_color: [1.0, 1.0, 1.0, 1.0],
        eye_hi_color: [1.0, 1.0, 1.0, 1.0],
        cheek_id: 0,
        cheek_color: [1.0, 1.0, 1.0, 1.0],
        paint_ids: [0, 0],
        paint_colors: [[1.0; 4], [1.0; 4]],
        eyeshadow_id: 0,
        eyeshadow_color: [1.0, 1.0, 1.0, 1.0],
        lip_id: 0,
        lip_color: [1.0, 1.0, 1.0, 1.0],
        body_guid: None,
        penis_guid: None,
        balls_guid: None,
        display_penis: None,
        display_balls: None,
        personality: 0,
        birth_day: 0,
        voice_pitch: 0.5,
        abm: Vec::new(),
        pregnancy:Default::default(),
        invisible_body: false,
        ksox: std::collections::HashMap::new(),
        clothes_masks: std::collections::HashMap::new(),
        clothes_overlays: std::collections::HashMap::new(),
        coordinate_count: 0,
        outfit_index: outfit.max(0),
        me_renderer_off: std::collections::HashSet::new(),
        me_renderer_on: std::collections::HashSet::new(),
        me_renderer_modes: BTreeMap::new(),
        me_tex: MeTexMap::new(),
        me_color: MeColorMap::new(),
        me_shader: MeShaderMap::new(),
        me_copies: Vec::new(),
        me_names: Vec::new(),
        me_keywords: Default::default(),
        me_float: MeFloatMap::new(),
        hair_acc: std::collections::HashMap::new(),
        edit_fangs: None,
        clothes_blend_shapes: std::collections::HashMap::new(),
        acc_state_sync: Default::default(),
    };

    let mut more_acc_xml: Option<String> = None;
    let mut pushup_plugin: Option<Value> = None;
    let mut accessory_states_plugin: Option<Value> = None;
    if let Some(cache)=cache.as_deref_mut(){cache.parse_phases.clear();}
    for (name, bpos, bsize) in blocks {
        let start = base + bpos as usize;
        let end = start + bsize as usize;
        if end > extra.len() {
            continue;
        }
        let slice = &extra[start..end];
        let phase_begin=std::time::Instant::now();
        let parsed=if name=="KKEx"{read_card_extended(slice)}else{read_msgpack(slice).map(|v|(v,Vec::new()))};
        let Some((val,dictionaries)) = parsed else {
            continue;
        };
        let decode_ms=phase_begin.elapsed().as_secs_f64()*1000.;
        if std::env::var("OK_DIAG").is_ok() {
            eprintln!("ok-extract: card block {name}");
        }
        match name.as_str() {
            "Parameter" => {
                info.lastname = map_get(&val, "lastname").map(as_str).unwrap_or_default();
                info.firstname = map_get(&val, "firstname").map(as_str).unwrap_or_default();
                info.nickname = map_get(&val, "nickname").map(as_str).unwrap_or_default();
                info.sex = map_get(&val, "sex").map(as_i32).unwrap_or(info.sex);
                info.ex_type = map_get(&val, "exType").map(as_i32).unwrap_or(info.ex_type);
                info.personality = map_get(&val, "personality").map(as_i32).unwrap_or(info.personality);
                info.birth_day = map_get(&val, "birthDay").map(as_i32).unwrap_or(info.birth_day);
                if let Some(pitch) = map_get(&val, "voicePitch").or_else(|| map_get(&val, "voiceRate")) {
                    info.voice_pitch = as_f32(pitch);
                }
            }
            // **Koikatsu 1 never reads a card's Status block.** Every `LoadCharaFile` overload defaults
            // `noLoadStatus = true` (kk_decomp `ChaFileControl.cs:478/486/492`, `ChaFile.cs:143/155/161`, and
            // `ChaFile.cs:255` only reads the block when it is false), and the whole decompiled game has exactly
            // one call site passing false: `Studio/OICharInfo.cs:251`, which reads a character out of a saved
            // **Studio scene**, not out of a card. So in KK the block is written and never read: the character
            // always starts from `ChaFileStatus.MemberInit()` (`ChaFileStatus.cs:106` -- shoesType 0, clothesState
            // all worn, every accessory shown), which is what KK CharaStudio shows when the card is added and the
            // only original picture there is to compare against. Reading it would make us draw something no entry
            // point of that game produces (card 12 stored shoesType 1, the game draws its indoor shoe id 201).
            // Sunshine is different and keeps this branch: it reads the block and then forces its own values
            // (kks_decomp `ChaFileStatus.cs:231`). `OK_SHOES_TYPE` still overrides the shoe slot either way.
            "Status" if card_is_koikatsu_1 => {
                if std::env::var("OK_DIAG").is_ok() { eprintln!("ok-extract: KK card: Status block skipped, as the game does"); }
            }
            "Status" => {
                info.nip_stand_rate = map_get(&val, "nipStandRate")
                    .map(as_f32)
                    .unwrap_or(info.nip_stand_rate);
                info.eyes_open_max = map_get(&val, "eyesOpenMax")
                    .map(as_f32)
                    .unwrap_or(info.eyes_open_max);
                info.eyebrow_open_max = map_get(&val, "eyebrowOpenMax")
                    .map(as_f32)
                    .unwrap_or(info.eyebrow_open_max);
                info.eyes_blink = map_get(&val,"eyesBlink").and_then(Value::as_bool).unwrap_or(info.eyes_blink);
                info.hoho_aka_rate = map_get(&val, "hohoAkaRate")
                    .map(as_f32)
                    .unwrap_or(info.hoho_aka_rate);
                info.skin_tuya_rate = map_get(&val, "skinTuyaRate")
                    .map(as_f32).unwrap_or(info.skin_tuya_rate);
                info.tears_lv = map_get(&val, "tearsLv").map(as_i32).unwrap_or(info.tears_lv);
                info.status_coordinate = map_get(&val, "coordinateType").map(as_i32).unwrap_or(info.status_coordinate);
                info.status_shoes_type = map_get(&val, "shoesType").map(|v| as_i32(v).clamp(0, 1) as u8).unwrap_or(info.status_shoes_type);
                info.status_eyebrow_ptn = map_get(&val, "eyebrowPtn").map(as_i32).unwrap_or(info.status_eyebrow_ptn);
                info.status_eyes_ptn = map_get(&val, "eyesPtn").map(as_i32).unwrap_or(info.status_eyes_ptn);
                info.status_mouth_ptn = map_get(&val, "mouthPtn").map(as_i32).unwrap_or(info.status_mouth_ptn);
                info.status_eyes_look_ptn = map_get(&val, "eyesLookPtn").map(as_i32).unwrap_or(info.status_eyes_look_ptn);
                info.status_neck_look_ptn = map_get(&val, "neckLookPtn").map(as_i32).unwrap_or(info.status_neck_look_ptn);
                match map_get(&val, "clothesState") {
                    Some(Value::Binary(b)) => info.status_clothes = b.clone(),
                    Some(Value::Array(a)) => info.status_clothes = a.iter().map(|v| as_i32(v).clamp(0, 255) as u8).collect(),
                    _ => {}
                }
                if let Some(Value::Array(shown)) = map_get(&val, "showAccessory") {
                    info.show_accessory = shown.iter().map(|v| v.as_bool().unwrap_or(true)).collect();
                }
                if let Some(Value::Array(siru)) = map_get(&val, "siruLv") {
                    for (i, v) in siru.iter().take(5).enumerate() { info.siru_lv[i] = as_i32(v); }
                }
            }
            "Custom" => {
                apply_custom(&val, slice, &mut info);
            }
            "Coordinate" => {
                let slot_bin = if let Some(arr) = val.as_array() {
                    info.coordinate_count = arr.len();
                    let idx = (outfit as usize).min(arr.len().saturating_sub(1));
                    arr.get(idx)
                        .and_then(|v| v.as_slice().map(|s| s.to_vec()))
                        .or_else(|| arr.first().and_then(|v| v.as_slice().map(|s| s.to_vec())))
                } else {
                    val.as_slice().map(|s| s.to_vec())
                };
                if let Some(bin) = slot_bin {
                    if let Some((clothes, accessory, makeup, enable_makeup)) =
                        parse_coordinate_bytes(&bin)
                    {
                        apply_coordinate_slot(
                            &clothes,
                            &accessory,
                            &makeup,
                            enable_makeup,
                            &mut info,
                        );
                    }
                }
            }
            "KKEx" => {
                if let Some(m) = val.as_map() {
                    for (plugin_index,(k, kv)) in m.iter().enumerate() {
                        if k.as_str().map(|s| s.eq_ignore_ascii_case("com.deathweasel.bepinex.pushup")).unwrap_or(false) {
                            pushup_plugin = Some(kv.clone());
                        }
                        if k.as_str()
                            .map(|s| s.to_lowercase().contains("uncensorselector"))
                            .unwrap_or(false)
                        {
                            if let Some(inner) = kv.as_array().and_then(|a| a.get(1)) {
                                if let Some(g) =
                                    map_get(inner, "BodyGUID").and_then(|x| x.as_str())
                                {
                                    info.body_guid = Some(g.to_string());
                                }
                                if let Some(g) = map_get(inner, "PenisGUID").and_then(|x| x.as_str()) {
                                    let g = g.trim();
                                    if !g.is_empty() { info.penis_guid = Some(g.to_string()); }
                                }
                                if let Some(g) = map_get(inner, "BallsGUID").and_then(|x| x.as_str()) {
                                    let g = g.trim();
                                    if !g.is_empty() { info.balls_guid = Some(g.to_string()); }
                                }
                                // Whether the parts show. `UncensorSelector.OnReload` starts from the sex
                                // (`DisplayPenis = sex == 0`) and only then lets the card's own values override,
                                // so an absent key is **not** "show it": it is the default for that sex
                                // (`mods::genital_displayed_with`). A version-1 card carries `DisplayBalls`
                                // and no `DisplayPenis`; there the plugin turns the penis on only when migrating
                                // its `UncensorGUID` yields a penis, which needs the plugin's migration table
                                // (not here), so such a card keeps the default for its sex.
                                if let Some(v) = map_get(inner, "DisplayPenis").and_then(|x| x.as_bool()) {
                                    info.display_penis = Some(v);
                                }
                                if let Some(v) = map_get(inner, "DisplayBalls").and_then(|x| x.as_bool()) {
                                    info.display_balls = Some(v);
                                }
                            }
                        }
                        if k.as_str()
                            .map(|s| s.contains("ABMData"))
                            .unwrap_or(false)
                        {
                            if let Some(inner) = kv.as_array().and_then(|a| a.get(1)) {
                                if let Some(bytes) =
                                    map_get(inner, "boneData").and_then(|x| x.as_slice())
                                {
                                    info.abm = crate::abmx::decode(bytes);
                                }
                            }
                        }
                        if k.as_str()
                            .map(|s| s.eq_ignore_ascii_case("KSOX"))
                            .unwrap_or(false)
                        {
                            parse_ksox(kv, &mut info.ksox);
                        }
                        if k.as_str().is_some_and(|k|k.eq_ignore_ascii_case("KCOX")) {
                            parse_clothes_masks(kv, &mut info.clothes_masks);
                            parse_clothes_overlays(kv, &mut info.clothes_overlays);
                        }
                        if k.as_str()==Some("KK_PregnancyPlus") {
                            if let Some(data)=kv.as_array().and_then(|a|a.get(1)).and_then(Value::as_map){
                                for(key,value)in data{if let Some(key)=key.as_str(){
                                    if key=="GameplayEnabled"{info.pregnancy.enabled=value.as_bool().unwrap_or(true);}
                                    if key.starts_with("inflation"){if let Some(n)=value.as_f64(){info.pregnancy.values.insert(key.to_string(),n as f32);}}
                                }}
                            }
                        }
                        if k.as_str() == Some("KK_InvisibleBody") {
                            info.invisible_body = invisible_body(kv);
                        }
                        if k.as_str() == Some("com.deathweasel.bepinex.clothingunlocker") {
                            info.clothing_unlocked = clothing_unlocked_for(kv, info.outfit_index);
                        }
                        if k.as_str() == Some("com.deathweasel.bepinex.dynamicboneeditor") {
                            if let Some(data) = me_plugin_data(kv) {
                                info.dynamic_bone_edits = parse_dynamic_bone_editor(data);
                            }
                        }
                        if k.as_str().is_some_and(|s| s.eq_ignore_ascii_case("com.deathweasel.bepinex.eyecontrol")) {
                            crate::card_plugins::apply_eyecontrol(kv, &mut info);
                        }
                        if k.as_str().is_some_and(|s| s.eq_ignore_ascii_case("org.njaecha.plugins.editfangs")) {
                            info.edit_fangs = crate::card_plugins::parse_edit_fangs(kv);
                        }
                        if k.as_str().is_some_and(|s| s.eq_ignore_ascii_case("nakay.kk.ClothingBlendShape")) {
                            crate::card_plugins::parse_clothing_blend_shapes(kv, None, &mut info.clothes_blend_shapes);
                        }
                        if k.as_str().is_some_and(|s| s.eq_ignore_ascii_case("madevil.kk.ass")) {
                            crate::card_plugins::parse_acc_state_sync(
                                kv,
                                None,
                                crate::studio_status::current().is_some(),
                                &mut info.acc_state_sync,
                            );
                        }
                        if k.as_str().is_some_and(|s| s.eq_ignore_ascii_case("Accessory_States")) {
                            accessory_states_plugin = Some(kv.clone());
                        }
                        if k.as_str() == Some("com.deathweasel.bepinex.colliders") {
                            if let Some(data) = me_plugin_data(kv) {
                                info.collider_overrides = crate::dbone::game_colliders::CardOverrides {
                                    breast: map_get(data, "BreastCollidersEnabled").and_then(Value::as_bool),
                                    floor: map_get(data, "FloorColliderEnabled").and_then(Value::as_bool),
                                    skirt: map_get(data, "SkirtCollidersEnabled").and_then(Value::as_bool),
                                };
                            }
                        }
                        if k.as_str()
                            .map(|s| s.to_ascii_lowercase().contains("materialeditor"))
                            .unwrap_or(false)
                        {
                            parse_material_editor(kv, &mut info.me_renderer_off);
                            parse_material_editor_visibility(kv,&mut info.me_renderer_on,"1");
                            info.me_renderer_modes = material_editor_renderer_modes(kv);
                            parse_material_editor_textures_cached(kv,dictionaries.get(plugin_index).copied().flatten(),&mut info.me_tex,cache.as_deref_mut());
                            parse_material_editor_colors(kv, &mut info.me_color);
                            parse_material_editor_shaders(kv, &mut info.me_shader);
                            parse_material_editor_copies(kv, &mut info.me_copies);
                            parse_material_editor_layout(kv, &mut info);
                            parse_material_editor_floats(kv, &mut info.me_float);
                            parse_material_editor_texture_transforms(kv, &mut info.me_float);
                            // **Which MaterialEditor texture properties this card actually carries.** The
                            // iris question needs it: `_expression` reaches `cf_m_hitomi_00` only as an ME
                            // row (nothing else fills it for a character card -- `extract.rs`'s only
                            // writer is the `studio_eyes` path), and `appearance/eye_overlay.rs`'s
                            // `applies()` returns false for every non-mask property on a `hitomi`
                            // material, so such a row is dropped. Whether any card has one was unknown,
                            // and a count is the cheapest way to tell a live gap from a theoretical one
                            // (2026-12-12). Material and property, because the same property on another
                            // material is a different question.
                            let mut props: Vec<String> = info.me_tex.keys()
                                .map(|(_, _, _, m, p)| format!("{}/{}", me_mat_key(m), p.to_ascii_lowercase()))
                                .collect();
                            props.sort();
                            props.dedup();
                            crate::profile::line(format!(
                                "ok-extract: METEXPROPS count={} iris_expression={} pairs={props:?}",
                                info.me_tex.len(),
                                props.iter().any(|s| s.contains("hitomi") && s.ends_with("/expression"))));
                        }
                        if k.as_str()
                            .map(|s| s.to_ascii_lowercase().contains("hairaccessorycustomizer"))
                            .unwrap_or(false)
                        {
                            parse_hair_accessories(kv, outfit, &mut info.hair_acc);
                        }
                        if k.as_str()
                            .map(|s| s.to_ascii_lowercase().contains("moreaccessories"))
                            .unwrap_or(false)
                        {
                            if let Some(inner) = me_plugin_data(kv) {
                                if let Some(xml) = map_get(inner, "additionalAccessories")
                                    .and_then(|x| x.as_str())
                                {
                                    more_acc_xml = Some(xml.to_string());
                                }
                            }
                        }
                    }
                }
                parse_kkex(&val, &mut info.resolves);
            }
            _ => {}
        }
        let applied_ms=phase_begin.elapsed().as_secs_f64()*1000.;
        drop(val);drop(dictionaries);
        if let Some(cache)=cache.as_deref_mut(){cache.parse_phases.push((name,[decode_ms,applied_ms-decode_ms,phase_begin.elapsed().as_secs_f64()*1000.-applied_ms]));}
    }
    if let Some(acc_states) = accessory_states_plugin.as_ref() {
        crate::card_plugins::parse_accessory_states(acc_states, &mut info.acc_state_sync);
    }
    if let Some(xml) = more_acc_xml {
        append_more_accessories(&xml, outfit, &mut info);
    }
    if apply_shape_plugins {
        if let Some(plugin) = pushup_plugin.as_ref() {
            let unpushed = info.shape_body.clone();
            info.pushup = apply_pushup_shape(plugin, outfit, &info.clothes_ids, &mut info.shape_body);
            if info.pushup.is_some() { info.unpushed_body = Some(unpushed); }
        }
    }
    if !info.hair_acc.is_empty() && card_diagnostics_enabled() {
        eprintln!("ok-extract: hair accessories {}", info.hair_acc.len());
    }
    Ok(info)
}

#[cfg(test)]
mod all_outfits_tests {
    /// **`parse_card_all_outfits` is `parse_card_outfit` for every outfit, from one read.** Each card of a folder
    /// (`OK_ALL_OUTFITS_DIR`, else the installation's female cards) is parsed both ways and compared field by field
    /// (`Debug`). Needs local cards, hence `#[ignore]`. Reverse: parse outfit 0 in the loop -- the second outfit of
    /// any multi-outfit card differs.
    #[test]
    #[ignore = "needs local character cards (OK_ALL_OUTFITS_DIR or the installation's UserData/chara/female)"]
    fn all_outfits_from_one_read_equal_one_by_one() {
        let dir = std::env::var_os("OK_ALL_OUTFITS_DIR").map(std::path::PathBuf::from)
            .unwrap_or_else(|| crate::test_support::game_path("/UserData/chara/female"));
        let mut cards: Vec<_> = std::fs::read_dir(&dir).expect("card folder").flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))).collect();
        cards.sort();
        let (mut checked, mut multi, mut shared) = (0, 0, 0);
        for card in &cards {
            let Ok(all) = super::parse_card_all_outfits(card) else { continue };
            // The open that follows takes this very parse: its pictures are the same ones, not a second decode.
            let opened = super::parse_card_outfit(card, 0).expect("the same card opens");
            for (key, png) in &all[0].me_tex {
                assert!(std::sync::Arc::ptr_eq(png, &opened.me_tex[key]), "{}: {key:?} was decoded again", card.display());
                shared += 1;
            }
            let data = std::fs::read(card).unwrap();
            for (outfit, info) in all.iter().enumerate() {
                let one = super::parse_card_bytes(&data, outfit as i32).expect("the same card parses one by one");
                // `Debug` of the whole card cannot be compared byte for byte -- its HashMaps (`ksox` among them) list
                // their entries in a different order on every parse -- and on a large card it runs to a gigabyte. So:
                // what the caller reads, in a fixed order (the outfit, its resolves, every id slot the compatibility
                // resolve asks about, the clothes, hair and accessory ids). The whole open is compared separately
                // (part-list over the cards, `OK_OUTFITS_ONE_BY_ONE=1` against not: every PARTLIST/PARTCOLOR line equal).
                let key = |c: &super::CardInfo| format!("{}|{:?}|{:?}|{:?}|{:?}|{:?}", c.coordinate_count, c.resolves,
                    c.id_slots_all(), c.clothes_ids, c.hair_ids, c.accessory.iter().map(|a| (a.type_id, a.id)).collect::<Vec<_>>());
                assert_eq!(key(info), key(&one), "{} outfit {outfit}: what the compatibility resolve reads", card.display());
            }
            checked += 1;
            if all.len() > 1 { multi += 1; }
        }
        assert!(shared > 0, "no card here has a Material Editor picture");
        assert!(checked > 0 && multi > 0, "nothing compared in {} ({checked} cards, {multi} with several outfits)", dir.display());
        println!("all_outfits: {checked} cards, {multi} with several outfits, identical");
    }
}

#[cfg(test)]
mod tests {
    /// **同身分重複的列：第一列贏。** 原作 `MaterialEditorCharaController.cs` 的每一支讀取
    /// （`:1937` float、`:2037` color、`:2347` shader、`:2126` texture…）都是 `FirstOrDefault`
    /// ⇒ 後面那些列被忽略。我們這側四個折疊點原本都是 `out.insert` ⇒ **最後一列贏** ⇒ 在那種卡上
    /// 畫面和原作不同（實例：C072 的 `yifu` MainTex 原作用 `TexID 18`、我們用 `1`；
    /// C092 的 `衣服二` 原作 `KKUTS`、我們 `main_opaque`；C083 `ShadowExtend` 原作 1、我們 0.66）。
    ///
    /// 分母量過（`appearance::material_ops::tests::diag_rows_lists_and_collisions`）：
    /// CrowdAPNG 101 張／71577 列裡同身分重複 **304 筆**，其中**值不同的真衝突 38 筆**；
    /// 本機原作卡 146 張／89215 列裡 378／**69**。不是零。
    ///
    /// 這道門用手搭的 `Value`，**不需要卡片**（見 `Docs/MEASUREMENT_RULES.md`
    /// 「只能掛 `#[ignore]` 的門，等於沒有門」）。
    #[test]
    fn me_duplicate_rows_keep_the_first_one_like_the_original() {
        use rmpv::Value as V;
        fn row(prop: &str, value: V, original: V) -> V {
            V::Map(vec![("ObjectType".into(), 1.into()), ("CoordinateIndex".into(), 0.into()),
                ("Slot".into(), 0.into()), ("MaterialName".into(), "yifu".into()),
                ("Property".into(), prop.into()), ("Value".into(), value), ("ValueOriginal".into(), original)])
        }
        fn plugin(list: &str, rows: Vec<V>) -> V {
            let packed = { let mut b = Vec::new(); rmpv::encode::write_value(&mut b, &V::Array(rows)).expect("pack"); b };
            V::Map(vec![("data".into(), V::Map(vec![(list.into(), V::Binary(packed))]))])
        }

        // float：第一列 1、第二列 0.66 ⇒ 要拿到 1。
        let mut floats = super::MeFloatMap::new();
        super::parse_material_editor_floats(
            &plugin("MaterialFloatPropertyList", vec![row("ShadowExtend", "1".into(), "0.66".into()),
                row("ShadowExtend", "0.66".into(), "1".into())]), &mut floats);
        assert_eq!(floats.get(&(1, 0, 0, "yifu".to_string(), "shadowextend".to_string())), Some(&1.0),
            "float 取了後面那一列：{floats:?}");

        // shader：第一列 KKUTS ⇒ 要拿到 KKUTS。
        let srow = |name: &str| V::Map(vec![("ObjectType".into(), 1.into()), ("CoordinateIndex".into(), 0.into()),
            ("Slot".into(), 0.into()), ("MaterialName".into(), "yifu".into()), ("ShaderName".into(), name.into())]);
        let mut shaders = super::MeShaderMap::new();
        super::parse_material_editor_shaders(
            &plugin("MaterialShaderList", vec![srow("KKUTS"), srow("Shader Forge/main_opaque")]), &mut shaders);
        assert_eq!(shaders.get(&(1, 0, 0, "yifu".to_string())).map(|(s, _)| s.as_str()), Some("KKUTS"),
            "shader 取了後面那一列：{shaders:?}");

        // color：第一列黑 ⇒ 要拿到黑。
        let crow = |v: [f32; 4]| V::Map(vec![("ObjectType".into(), 1.into()), ("CoordinateIndex".into(), 0.into()),
            ("Slot".into(), 0.into()), ("MaterialName".into(), "yifu".into()), ("Property".into(), "ShadowColor".into()),
            ("Value".into(), V::Array(v.iter().map(|x| V::F32(*x)).collect()))]);
        let mut colors = super::MeColorMap::new();
        super::parse_material_editor_colors(
            &plugin("MaterialColorPropertyList", vec![crow([0.0, 0.0, 0.0, 1.0]), crow([1.0, 1.0, 1.0, 1.0])]), &mut colors);
        assert_eq!(colors.get(&(1, 0, 0, "yifu".to_string(), "shadowcolor".to_string())), Some(&[0.0, 0.0, 0.0, 1.0]),
            "color 取了後面那一列：{colors:?}");
    }

    /// Material Editor PNGs go through Unity's LoadImage gamma: the levels the original Studio sampled (2026-12-02,
    /// `run_card_sweep.lua --dump-tex`, C037; the dump is linear, so sRGB-decoded here) from stored levels.
    /// Reverse: `OK_ME_PNG_GAMMA=0` keeps the stored bytes and this fails.
    #[test]
    fn material_editor_png_gets_unity_load_image_gamma() {
        fn png_with(chunk:Option<(&[u8;4],Vec<u8>)>,levels:&[u8])->Vec<u8>{
            let img=image::RgbaImage::from_fn(levels.len() as u32,1,|x,_|image::Rgba([levels[x as usize];4]));
            let png=crate::teximg::png_bytes(&img).unwrap();
            let Some((kind,data))=chunk else{return png};
            let mut out=png[..33].to_vec(); // signature + IHDR
            out.extend((data.len() as u32).to_be_bytes());out.extend(kind);out.extend(&data);
            let mut crc=crc32fast::Hasher::new();crc.update(kind);crc.update(&data);out.extend(crc.finalize().to_be_bytes());
            out.extend(&png[33..]);out
        }
        let dec=|v:u8|{let c=v as f64/255.;let l=if c<=0.04045{c/12.92}else{((c+0.055)/1.055).powf(2.4)};(l*255.).round() as i32};
        // (gAMA chunk, stored level, level the game sampled)
        let coat=[(51,43),(96,85),(124,114),(150,140),(186,178)]; // C037 coat1, gAMA 1.0
        let metal=[(93,23),(128,47),(164,86),(208,154)]; // C037 outfit 1 metal1, sRGB + gAMA 0.45455
        for(gama,pairs)in[(100000u32,&coat[..]),(45455,&metal[..])]{
            let levels:Vec<u8>=pairs.iter().map(|p|p.0).collect();
            let png=png_with(Some((b"gAMA",gama.to_be_bytes().to_vec())),&levels);
            let got=super::unity_load_image_png(&png);
            let rgba=crate::teximg::load_from_memory(&got).unwrap().into_rgba8();
            for(x,(stored,game))in pairs.iter().enumerate(){
                let p=rgba.get_pixel(x as u32,0).0;
                assert!((dec(p[0])-game).abs()<=1,"gAMA {gama}: stored {stored} -> {} sampled {}, game {game}",p[0],dec(p[0]));
                assert_eq!(p[3],*stored,"alpha is left alone");
            }
        }
        // No gamma chunk (C059 panties): the bytes stay as stored.
        let plain=png_with(None,&[51,128,208]);
        assert_eq!(super::unity_load_image_png(&plain),plain);
        // iCCP alone: libpng takes no gamma from it.
        let icc=png_with(Some((b"iCCP",b"x\0\0".to_vec())),&[51,128,208]);
        assert_eq!(super::unity_load_image_png(&icc),icc);
    }

    #[test]
    fn borrowed_material_texture_dictionary_keeps_bindings_and_duplicate_ids() {
        let first=vec![0;1024*1024];let mut png=b"\x89PNG".to_vec();png.extend(vec![37;1024*1024]);
        let dict=Value::Map(vec![(1.into(),Value::Binary(first)),(1.into(),Value::Binary(png.clone())),
            (2.into(),Value::Binary(b"not png".to_vec())),("ignored".into(),Value::Binary(png.clone()))]);
        let row=|id:i64,material:&str,property:&str|Value::Map(vec![("TexID".into(),id.into()),
            ("MaterialName".into(),material.into()),("Property".into(),property.into()),
            ("ObjectType".into(),4.into()),("CoordinateIndex".into(),2.into()),("Slot".into(),3.into())]);
        let list=Value::Array(vec![row(1,"cf_m_a (Instance)","_MainTex"),row(1,"cf_m_b","_OverTex2"),
            row(2,"cf_m_bad","_MainTex"),row(9,"cf_m_missing","_MainTex")]);
        let pack=|value:&Value|{let mut bytes=Vec::new();rmpv::encode::write_value(&mut bytes,value).unwrap();bytes};
        let plugin=Value::Array(vec![1.into(),Value::Map(vec![("TextureDictionary".into(),Value::Binary(pack(&dict))),
            ("MaterialTexturePropertyList".into(),Value::Binary(pack(&list)))])]);
        let mut actual=MeTexMap::new();parse_material_editor_textures(&plugin,&mut actual);
        assert_eq!(actual.len(),2);
        let a=&actual[&(4,2,3,me_mat_key("cf_m_a (Instance)"),"_maintex".into())];
        let b=&actual[&(4,2,3,me_mat_key("cf_m_b"),"_overtex2".into())];
        assert_eq!(a.as_slice(),png.as_slice());assert_eq!(b.as_slice(),png.as_slice());
        assert!(std::sync::Arc::ptr_eq(a,b),"bindings to the same dictionary id must share one owned PNG");
        let inner=me_plugin_data(&plugin).unwrap().clone();
        let variants=[plugin.clone(),inner.clone(),Value::Map(vec![("1".into(),inner.clone())]),
            Value::Array(vec![1.into(),Value::Map(vec![("data".into(),inner)])])];
        fn restore(v:&mut Value,bytes:&[u8])->bool {
            match v {
                Value::Map(m)=>{
                    for (k,v) in m.iter_mut(){if k.as_str()==Some("TextureDictionary")&&v.is_nil(){*v=Value::Binary(bytes.to_vec());return true;}}
                    m.iter_mut().any(|(_,v)|restore(v,bytes))
                },
                Value::Array(a)=>a.iter_mut().any(|v|restore(v,bytes)),_=>false,
            }
        }
        for variant in variants {
            let root=Value::Map(vec![("unknown".into(),Value::Binary(vec![19;1024])),
                ("MaterialEditor".into(),variant.clone()),("MaterialEditor".into(),variant.clone())]);
            for prefix in [false,true] {
                let mut bytes=if prefix{vec![255;4]}else{Vec::new()};bytes.extend(pack(&root));
                let (mut thin,dictionaries)=read_card_extended(&bytes).unwrap();
                let Value::Map(m)=&mut thin else{panic!("map expected")};
                for i in 1..=2 {
                    let dictionary=dictionaries[i].unwrap();
                    assert!(dictionary.as_ptr()>=bytes.as_ptr()&&dictionary.as_ptr()<unsafe{bytes.as_ptr().add(bytes.len())},"dictionary must borrow original card bytes");
                    let mut optimized=MeTexMap::new();parse_material_editor_textures_borrowed(&m[i].1,Some(dictionary),&mut optimized);
                    assert_eq!(optimized,actual);
                    assert!(restore(&mut m[i].1,dictionary));
                }
                assert_eq!(thin,root,"all other fields and duplicate plugin keys must remain exact");
            }
        }
    }
    #[test]
    fn cached_material_texture_dictionary_owns_assets_and_revalidates_bytes(){
        let pack=|value:&Value|{let mut bytes=Vec::new();rmpv::encode::write_value(&mut bytes,value).unwrap();bytes};
        let png=|byte:u8|{let mut bytes=b"\x89PNG".to_vec();bytes.extend([byte;32]);bytes};
        let dictionary=|byte:u8|pack(&Value::Map(vec![(1.into(),Value::Binary(png(9))),
            (1.into(),Value::Binary(png(byte))),(1.into(),Value::Binary(b"invalid".to_vec())),
            (2.into(),Value::String(String::from("\u{89}PNG legacy").into()))]));
        let row=|material:&str|Value::Map(vec![("TexID".into(),1.into()),("MaterialName".into(),material.into()),("Property".into(),"_MainTex".into())]);
        let plugin=|bytes:Vec<u8>,rows:Vec<Value>|Value::Array(vec![1.into(),Value::Map(vec![
            ("TextureDictionary".into(),Value::Binary(bytes)),("MaterialTexturePropertyList".into(),Value::Binary(pack(&Value::Array(rows))))])]);
        let mut cache=PngDictionaryCache::default();
        let first=plugin(dictionary(37),vec![row("a"),row("b")]);
        let mut expected=MeTexMap::new();parse_material_editor_textures(&first,&mut expected);
        let mut a=MeTexMap::new();parse_material_editor_textures_cached(&first,None,&mut a,Some(&mut cache));
        assert_eq!(a,expected);assert_eq!(cache.stats(),[0,1]);
        let first_owner=a.values().next().unwrap().clone();
        assert_eq!(first_owner.as_slice(),png(37));
        let repeated=plugin(dictionary(37),vec![row("a"),row("b")]);
        let mut b=MeTexMap::new();parse_material_editor_textures_cached(&repeated,None,&mut b,Some(&mut cache));
        assert_eq!(b,expected);assert_eq!(cache.stats(),[1,1]);
        assert!(b.values().all(|p|std::sync::Arc::ptr_eq(&first_owner,p)));
        // Binding edits still take effect with a warm immutable dictionary.
        let bindings=plugin(dictionary(37),vec![row("c")]);
        let mut edited=MeTexMap::new();parse_material_editor_textures_cached(&bindings,None,&mut edited,Some(&mut cache));
        assert_eq!(edited.len(),1);assert!(edited.keys().all(|(_,_,_,name,_)|name=="c"));
        assert!(std::sync::Arc::ptr_eq(&first_owner,edited.values().next().unwrap()));
        // Same byte length is insufficient identity: a changed PNG misses.
        assert_eq!(dictionary(37).len(),dictionary(38).len());
        let changed=plugin(dictionary(38),vec![row("a")]);let mut changed_map=MeTexMap::new();
        parse_material_editor_textures_cached(&changed,None,&mut changed_map,Some(&mut cache));
        assert_eq!(changed_map.values().next().unwrap().as_slice(),png(38));
        assert!(!std::sync::Arc::ptr_eq(&first_owner,changed_map.values().next().unwrap()));
        assert_eq!(cache.stats(),[2,2]);
        // Eviction is bounded and cannot invalidate already published owners.
        let mut small=PngDictionaryCache{budget:1024,limit:2,..Default::default()};
        let old=small.read(&dictionary(1)).unwrap();
        small.read(&dictionary(2)).unwrap();small.read(&dictionary(3)).unwrap();
        assert_eq!(small.entries.len(),2);assert!(small.retained_bytes<=small.budget);
        assert_eq!(old[&1].as_slice(),png(1));
        let reloaded=small.read(&dictionary(1)).unwrap();assert!(!std::sync::Arc::ptr_eq(&old[&1],&reloaded[&1]));
        let mut oversized=PngDictionaryCache{budget:1,limit:2,..Default::default()};
        let uncached=oversized.read(&dictionary(7)).unwrap();assert!(oversized.entries.is_empty());assert_eq!(oversized.retained_bytes,0);
        drop(cache);drop(first);drop(repeated);assert_eq!(first_owner.as_slice(),png(37));
        drop(oversized);assert_eq!(uncached[&1].as_slice(),png(7));
    }

    use super::*;
    use std::path::PathBuf;

    #[test]
    fn ksox_legacy_and_coordinate_storage() {
        let png = Value::Binary(vec![1,2,3]);
        let legacy = Value::Array(vec![Value::from(1), Value::Map(vec![
            (Value::from("FaceOver"),png.clone()),(Value::from("EyeOver"),png.clone()),
            (Value::from("EyeUnderR"),Value::Binary(vec![4,5])),
            (Value::from("BodyUnder"),Value::Binary(vec![])),
        ])]);
        let mut overlays=std::collections::HashMap::new();parse_ksox(&legacy,&mut overlays);
        assert_eq!(overlays.len(),4);
        for kind in [2,8,10] {assert_eq!(overlays.get(&(0,kind)),Some(&vec![1,2,3]));}
        assert_eq!(overlays.get(&(0,9)),Some(&vec![4,5]));
        let lookup=Value::Map(vec![(Value::from(3),Value::Map(vec![(Value::from(2),Value::from(17))]))]);
        let mut packed=Vec::new();rmpv::encode::write_value(&mut packed,&lookup).unwrap();
        let modern=Value::Array(vec![Value::from(2),Value::Map(vec![
            (Value::from("Lookup"),Value::Binary(packed)),(Value::from("_TextureID_17"),png),
            (Value::from("FaceOver"),Value::Binary(vec![99])),
        ])]);
        overlays.clear();parse_ksox(&modern,&mut overlays);
        assert_eq!(overlays.len(),1);assert_eq!(overlays.get(&(3,2)),Some(&vec![1,2,3]));
    }

    #[test]
    fn native_skin_constructor_defaults_for_missing_card_blocks() {
        let mut bytes=b"\x89PNG\r\n\x1a\n\0\0\0\0IEND\0\0\0\0".to_vec();
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(b"\x04test\x031.0");
        bytes.extend_from_slice(&0i32.to_le_bytes());
        let mut header=Vec::new();
        rmpv::encode::write_value(&mut header,&Value::Map(Vec::new())).unwrap();
        bytes.extend_from_slice(&(header.len() as i32).to_le_bytes());
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(&0i64.to_le_bytes());
        let path=std::env::temp_dir().join(format!("ok-skin326-missing-blocks-{}.png",std::process::id()));
        std::fs::write(&path,bytes).unwrap();
        let parsed=parse_card(&path);
        std::fs::remove_file(&path).unwrap();
        let info=parsed.unwrap();
        assert_eq!([info.body_detail_power,info.skin_gloss_power,info.nail_gloss_power],[0.,0.,0.5]);
        assert_eq!([info.face_detail_power,info.cheek_gloss_power,info.lip_gloss_power],[0.,0.,0.]);
        assert_eq!(info.skin_tuya_rate,0.);
    }

    #[test]
    fn native_skin_tuya_status_block_is_parsed() {
        let mut status=Vec::new();rmpv::encode::write_value(&mut status,&Value::Map(vec![
            (Value::from("skinTuyaRate"),Value::from(0.375))])).unwrap();
        let header=Value::Map(vec![(Value::from("lstInfo"),Value::Array(vec![Value::Map(vec![
            (Value::from("name"),Value::from("Status")),(Value::from("pos"),Value::from(0)),
            (Value::from("size"),Value::from(status.len() as i32))])]))]);
        let mut packed=Vec::new();rmpv::encode::write_value(&mut packed,&header).unwrap();
        let mut bytes=b"\x89PNG\r\n\x1a\n\0\0\0\0IEND\0\0\0\0".to_vec();
        bytes.extend_from_slice(&0i32.to_le_bytes());bytes.extend_from_slice(b"\x04test\x031.0");
        bytes.extend_from_slice(&0i32.to_le_bytes());bytes.extend_from_slice(&(packed.len() as i32).to_le_bytes());
        bytes.extend_from_slice(&packed);bytes.extend_from_slice(&(status.len() as i64).to_le_bytes());bytes.extend_from_slice(&status);
        let path=std::env::temp_dir().join(format!("ok-skin339-status-{}.png",std::process::id()));
        std::fs::write(&path,bytes).unwrap();let parsed=parse_card(&path);std::fs::remove_file(&path).unwrap();
        assert_eq!(parsed.unwrap().skin_tuya_rate,0.375);
    }

    #[test]
    #[ignore="installed card fixture for partial typed skin updates"]
    fn skin_draw_numeric_partial_updates_preserve_loaded_fields() {
        let mut info=parse_card(&crate::test_support::game_path("/UserData/chara/female/KK_380982.png")).unwrap();
        apply_body(&Value::Map(vec![(Value::from("skinGlossPower"),Value::from(0.25)),
            (Value::from("nailGlossPower"),Value::from(0.75)),
            (Value::from("detailPower"),Value::from(0.375))]),&mut info);
        apply_face(&Value::Map(vec![(Value::from("detailPower"),Value::from(0.125)),
            (Value::from("cheekGlossPower"),Value::from(0.5)),
            (Value::from("lipGlossPower"),Value::from(0.625))]),&mut info);
        apply_face(&Value::Map(Vec::new()),&mut info);
        apply_body(&Value::Map(Vec::new()),&mut info);
        assert_eq!([info.skin_gloss_power,info.nail_gloss_power,info.body_detail_power], [0.25,0.75,0.375]);
        assert_eq!([info.face_detail_power,info.cheek_gloss_power,info.lip_gloss_power], [0.125,0.5,0.625]);
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn saved_double_tooth_flag_and_partial_face_updates() {
        let root = crate::test_support::game_path("/UserData/chara/female");
        for name in ["[Card] March_7th_keiyuu.png", "Alice_keiyuu.png",
            "Hayase_yuuka_keiyuu_V1_02 For KKS.png", "KK_091207.png", "KK_384283.png"] {
            let mut info = parse_card(&root.join(name)).expect("five-card reference fixture");
            eprintln!("DOUBLE_TOOTH_CARD name={name} visible={}", info.double_tooth);
            for value in [false, true, false] {
                apply_face(&Value::Map(vec![(Value::from("doubleTooth"), Value::from(value))]), &mut info);
                assert_eq!(info.double_tooth, value);
                apply_face(&Value::Map(Vec::new()), &mut info);
                assert_eq!(info.double_tooth, value, "partial update preserves loaded flag");
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn saved_hair_and_accessory_no_shake_flags() {
        let part = |id: i32, no_shake: bool| Value::Map(vec![
            (Value::from("id"), Value::from(id)),
            (Value::from("noShake"), Value::from(no_shake)),
        ]);
        let path = crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        if !path.ok_exists() { return; }
        let mut info = parse_card(&path).expect("reference card");
        assert!(!info.accessory[10].no_shake);
        assert!(info.accessory[11].no_shake);
        apply_hair(&Value::Map(vec![(Value::from("parts"),
            Value::Array(vec![part(1, true), part(2, false)]))]), &mut info);
        assert!(info.hair_parts[0].no_shake);
        assert!(!info.hair_parts[1].no_shake);
        apply_accessory(&Value::Map(vec![(Value::from("parts"),
            Value::Array(vec![part(3, true), part(4, false)]))]), &mut info);
        assert!(info.accessory[0].no_shake);
        assert!(!info.accessory[1].no_shake);
    }

    /// Prints one card's Material Editor entries for a clothes slot (diagnostic):
    /// `OK_ME_CARD=<card.png> OK_ME_SLOT=<clothes kind> cargo test --release --lib print_me_entries -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn print_me_entries() {
        let Some(path) = std::env::var_os("OK_ME_CARD") else { return };
        let slot: i32 = std::env::var("OK_ME_SLOT").ok().and_then(|s| s.parse().ok()).unwrap_or(-1);
        let info = parse_card(Path::new(&path)).unwrap();
        let keep = |s: i32| slot < 0 || s == slot;
        let mut lines = Vec::new();
        for ((t, c, s, m, p), v) in &info.me_color { if keep(*s) { lines.push(format!("COLOR t={t} c={c} s={s} {m} {p} {v:?}")); } }
        for ((t, c, s, m, p), v) in &info.me_float { if keep(*s) { lines.push(format!("FLOAT t={t} c={c} s={s} {m} {p} {v}")); } }
        for ((t, c, s, m, p), v) in &info.me_tex { if keep(*s) {
            lines.push(format!("TEX t={t} c={c} s={s} {m} {p} bytes={}", v.len()));
            // OK_ME_SAVE=<dir>: each texture as <dir>/<t>_<c>_<s>_<material>_<property>.png.
            if let Some(dir) = std::env::var_os("OK_ME_SAVE") { let _ = std::fs::write(Path::new(&dir).join(format!("{t}_{c}_{s}_{m}_{p}.png")), v.as_slice()); }
        } }
        for ((t, c, s, m), v) in &info.me_shader { if keep(*s) { lines.push(format!("SHADER t={t} c={c} s={s} {m} {v:?}")); } }
        for (k, p) in info.clothes_patterns.iter().enumerate() { if keep(k as i32) { for (c, q) in p.iter().enumerate() {
            lines.push(format!("PATTERN s={k} ch={c} id={} color={:?} tiling={:?}", q.pattern, q.pattern_color, q.tiling)); } } }
        lines.sort();
        for l in lines { println!("{l}"); }
        println!("CLOTHES ids={:?} colors={:?}", info.clothes_ids, info.clothes_colors);
        println!("SUBPARTS ids={:?}", info.sub_parts_id);
        for r in info.resolves.iter().filter(|r| r.property.contains("Sub")) { println!("RESOLVE {} guid={} slot={} cat={}", r.property, r.mod_id, r.slot, r.category_no); }
        for (i, a) in info.accessory.iter().enumerate() { println!("ACC {i} {a:?}"); }
    }

    /// Every MaterialEditor entry a card keeps for its eyeline materials (`cf_m_eyeline*`), as parsed: colours,
    /// textures (size and a PNG's first pixel when it decodes), floats and shader switches, plus each map's total.
    /// OK_CARDS=<png>;<png>... Ledger 264-152: where the original's eye-ring colour comes from.
    #[test]
    #[ignore]
    fn diag_me_eyeline_entries() {
        let Ok(cards) = std::env::var("OK_CARDS") else { return; };
        for card in cards.split(';').filter(|s| !s.is_empty()) {
            let info = match parse_card(Path::new(card)) { Ok(i) => i, Err(e) => { println!("{card}\terror {e}"); continue; } };
            println!("{card}\ttotals color={} tex={} float={} shader={}", info.me_color.len(), info.me_tex.len(), info.me_float.len(), info.me_shader.len());
            let eye = |m: &str| m.contains("eyeline");
            let mut lines = Vec::new();
            for (k, v) in &info.me_color { if eye(&k.3) { lines.push(format!("color ot={} coord={} slot={} {} {} = ({:.4},{:.4},{:.4},{:.4})", k.0, k.1, k.2, k.3, k.4, v[0], v[1], v[2], v[3])); } }
            for (k, v) in &info.me_tex {
                if eye(&k.3) {
                    let px = image::load_from_memory(v).ok().map(|i| { let i = i.to_rgba8(); let p = i.get_pixel(i.width() / 2, i.height() / 2); format!("{}x{} centre=({},{},{},{})", i.width(), i.height(), p[0], p[1], p[2], p[3]) }).unwrap_or_else(|| "undecodable".into());
                    lines.push(format!("tex ot={} coord={} slot={} {} {} = {} bytes {px}", k.0, k.1, k.2, k.3, k.4, v.len()));
                }
            }
            for (k, v) in &info.me_float { if eye(&k.3) { lines.push(format!("float ot={} coord={} slot={} {} {} = {v}", k.0, k.1, k.2, k.3, k.4)); } }
            for (k, v) in &info.me_shader { if eye(&k.3) { lines.push(format!("shader ot={} coord={} slot={} {} = {:?}", k.0, k.1, k.2, k.3, v)); } }
            lines.sort();
            if lines.is_empty() { println!("{card}\t(no eyeline entries)"); }
            for l in lines { println!("{card}\t{l}"); }
        }
    }

    /// MaterialEditor's MaterialShaderList as written in the card, without parse_material_editor_shaders' folding
    /// (`unwrap_or("")` makes a nil ShaderName, an empty one and no key at all the same ""). OK_CARDS=<png>;<png>...
    /// One line per entry, ShaderName as `str "<name>"` / `str ""` / `nil` / `absent` / `other <type>`, and per card
    /// whether the plugin and the list are there at all (no entry for a material is then a real "not asked").
    #[test]
    #[ignore]
    fn diag_me_shader_list_raw() {
        let Ok(cards) = std::env::var("OK_CARDS") else { return; };
        for card in cards.split(';').filter(|s| !s.is_empty()) {
            let data = std::fs::read(card).unwrap();
            let iend = find_iend_end(&data).unwrap();
            let extra = &data[iend..];
            let mut cur = Cursor::new(extra);
            let _ = read_i32_le(&mut cur).unwrap();
            let _ = read_dotnet_string(&mut cur).unwrap();
            let _ = read_dotnet_string(&mut cur).unwrap();
            let face_len = read_i32_le(&mut cur).unwrap();
            { use std::io::{Seek, SeekFrom}; cur.seek(SeekFrom::Current(face_len as i64)).unwrap(); }
            let header_len = read_i32_le(&mut cur).unwrap() as usize;
            let pos = cur.position() as usize;
            let header = rmpv::decode::read_value(&mut Cursor::new(&extra[pos..pos + header_len])).unwrap();
            cur.set_position((pos + header_len) as u64);
            let _ = read_i64_le(&mut cur).unwrap();
            let base = cur.position() as usize;
            let mut plugins = 0;
            let mut lists = 0;
            for (name, bpos, bsize) in lst_blocks(&header) {
                if name != "KKEx" { continue; }
                let slice = &extra[base + bpos as usize..base + bpos as usize + bsize as usize];
                let Some(v) = read_msgpack(slice) else { println!("{card}\tKKEx undecodable"); continue; };
                let Some(map) = v.as_map() else { println!("{card}\tKKEx not a map"); continue; };
                for (k, kv) in map {
                    let key = k.as_str().unwrap_or("?");
                    if !key.to_ascii_lowercase().contains("materialeditor") { continue; }
                    plugins += 1;
                    let Some(inner) = me_plugin_data(kv) else { println!("{card}\tplugin {key}: no data"); continue; };
                    let Some(bin) = map_get(inner, "MaterialShaderList").and_then(Value::as_slice) else { println!("{card}\tplugin {key}: no MaterialShaderList"); continue; };
                    lists += 1;
                    let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) else { println!("{card}\tMaterialShaderList undecodable"); continue; };
                    let Some(items) = list.as_array() else { println!("{card}\tMaterialShaderList not an array"); continue; };
                    println!("{card}\tplugin {key}: MaterialShaderList {} entries", items.len());
                    for item in items {
                        let shader = match map_get(item, "ShaderName") {
                            None => "absent".to_string(),
                            Some(Value::Nil) => "nil".to_string(),
                            Some(s) if s.as_str().is_some() => format!("str {:?}", s.as_str().unwrap()),
                            Some(other) => format!("other {other}"),
                        };
                        let int = |f: &str| map_get(item, f).and_then(Value::as_i64).map_or("-".to_string(), |x| x.to_string());
                        println!("{card}\tot={} coord={} slot={} material={:?} shader={shader} queue={}", int("ObjectType"), int("CoordinateIndex"), int("Slot"),
                            map_get(item, "MaterialName").and_then(Value::as_str).unwrap_or("<none>"), int("RenderQueue"));
                    }
                }
            }
            println!("{card}\tsummary materialeditor_plugins={plugins} shader_lists={lists}");
        }
    }

    #[test]
    #[ignore]
    fn diag_kk384283_material_editor() {
        let path = crate::test_support::game_path(r"\UserData\chara\female\KK_384283.png");
        if !path.ok_exists() {
            return;
        }
        let data = crate::gamefs::read(&path).unwrap();
        let iend = find_iend_end(&data).unwrap();
        let extra = &data[iend..];
        let mut cur = Cursor::new(extra);
        let _ = read_i32_le(&mut cur).unwrap();
        let _ = read_dotnet_string(&mut cur).unwrap();
        let _ = read_dotnet_string(&mut cur).unwrap();
        let face_len = read_i32_le(&mut cur).unwrap();
        {
            use std::io::{Seek, SeekFrom};
            cur.seek(SeekFrom::Current(face_len as i64)).unwrap();
        }
        let header_len = read_i32_le(&mut cur).unwrap() as usize;
        let pos = cur.position() as usize;
        let header = rmpv::decode::read_value(&mut Cursor::new(&extra[pos..pos + header_len])).unwrap();
        cur.set_position((pos + header_len) as u64);
        let _ = read_i64_le(&mut cur).unwrap();
        let base = cur.position() as usize;
        for (name, bpos, bsize) in lst_blocks(&header) {
            if name != "KKEx" {
                continue;
            }
            let slice = &extra[base + bpos as usize..base + bpos as usize + bsize as usize];
            let Some(v) = read_msgpack(slice) else {
                eprintln!("KKEx decode none");
                return;
            };
            let Some(map) = v.as_map() else {
                eprintln!("KKEx not map");
                return;
            };
            for (k, kv) in map {
                let key = k.as_str().unwrap_or("?");
                if !key.to_ascii_lowercase().contains("material") {
                    continue;
                }
                eprintln!("plugin {key}");
                let data = kv.as_array().and_then(|a| a.get(1)).unwrap_or(kv);
                let Some(inner) = map_get(data, "data").or(Some(data)) else {
                    continue;
                };
                let Some(dmap) = inner.as_map() else {
                    eprintln!("  data not map {}", inner.to_string().chars().take(120).collect::<String>());
                    continue;
                };
                for (dk, dv) in dmap {
                    let dkey = dk.as_str().unwrap_or("?");
                    let nbytes = dv.as_slice().map(|b| b.len()).unwrap_or(0);
                    eprintln!("  field {dkey} bytes={nbytes}");
                    if dkey != "RendererPropertyList" {
                        continue;
                    }
                    let Some(bin) = dv.as_slice() else { continue };
                    let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) else {
                        eprintln!("  RendererPropertyList decode fail");
                        continue;
                    };
                    let Some(arr) = list.as_array() else {
                        eprintln!("  RendererPropertyList not array {}", list.to_string().chars().take(200).collect::<String>());
                        continue;
                    };
                    eprintln!("  renderers {}", arr.len());
                    for item in arr {
                        let ot = map_get(item, "ObjectType").and_then(|x| x.as_i64()).unwrap_or(-1);
                        let coord = map_get(item, "CoordinateIndex").and_then(|x| x.as_i64()).unwrap_or(-1);
                        let slot = map_get(item, "Slot").and_then(|x| x.as_i64()).unwrap_or(-1);
                        let name = map_get(item, "RendererName").and_then(|x| x.as_str()).unwrap_or("?");
                        let prop = map_get(item, "Property").and_then(|x| x.as_i64()).unwrap_or(-1);
                        let val = map_get(item, "Value").and_then(|x| x.as_str()).unwrap_or("?");
                        if prop == 0 {
                            eprintln!("    ot={ot} coord={coord} slot={slot} prop={prop} val={val} name={name}");
                        }
                    }
                }
            }
        }
    }

    /// Which cards really carry MaterialEditor overrides (read only). The key names are in every card that has the
    /// plugin, even with empty lists, so `grep` cannot tell; this counts the parsed entries (outfit 0):
    /// `OK_ME_DIR=<card folder> cargo test --release --lib material_editor_override_census -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads every PNG of OK_ME_DIR"]
    fn material_editor_override_census() {
        let Some(dir) = std::env::var_os("OK_ME_DIR") else { eprintln!("set OK_ME_DIR"); return };
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))).collect();
        files.sort();
        for p in files {
            let Ok(card) = parse_card_outfit(&p, 0) else { println!("ME skip {}", p.display()); continue };
            println!("ME me_tex={} me_color={} {}", card.me_tex.len(), card.me_color.len(), p.display());
        }
    }

    #[test]
    fn probe_handoff2_cards() {
        let cards = [
            r"UserData\chara\female\[Card] March_7th_keiyuu.png",
            r"UserData\chara\female\Alice_keiyuu.png",
            r"UserData\chara\female\Hayase_yuuka_keiyuu_V1_02 For KKS.png",
        ];
        for path in cards {
            let p = crate::test_support::game_path(path);
            if !p.ok_exists() {
                eprintln!("missing {path}");
                continue;
            }
            let card = parse_card_outfit(&p, 0).expect("parse");
            let hair = &card.hair_parts[0];
            eprintln!(
                "CARD {} first='{}' last='{}' hair_ids={:?} base={:?} start={:?} end={:?} acc={} hair_acc={} me_color={} me_tex={}",
                p.file_name().and_then(|s| s.to_str()).unwrap_or("?"),
                card.firstname,
                card.lastname,
                card.hair_ids,
                hair.color,
                hair.start_color,
                hair.end_color,
                card.accessory.len(),
                card.hair_acc.len(),
                card.me_color.len(),
                card.me_tex.len()
            );
            let mut saved = 0;
            for ((ot, coord, slot, mat, prop), png) in &card.me_tex {
                if *ot == 2 && *coord == 0 && prop == "maintex" && *slot < 6 {
                    eprintln!("  metex slot={slot} mat={mat} bytes={}", png.len());
                    if saved < 2 {
                        let path = crate::dump_path(&format!(
                            "me_{}_{}_{}.png",
                            card.firstname.replace(' ', "_"),
                            slot,
                            saved
                        ));
                        let _ = std::fs::write(&path, png.as_slice());
                        eprintln!("    wrote {}", path.display());
                        saved += 1;
                    }
                }
            }
            let mut me_n = 0;
            for ((ot, coord, slot, mat, prop), col) in &card.me_color {
                if *ot == 2 && *coord == 0 && prop.contains("color") && *slot < 8 {
                    if me_n < 12 {
                        eprintln!("  me ot={ot} slot={slot} mat={mat} prop={prop} col={col:?}");
                    }
                    me_n += 1;
                }
            }
            eprintln!("  me acc color rows shown/total-ish {me_n}");
            for (i, a) in card.accessory.iter().enumerate() {
                if a.id == 0 {
                    continue;
                }
                let hac = card.hair_acc.get(&(0, i as i32));
                eprintln!(
                    "  slot {i} type={} id={} parent={} move0={:?} move1={:?} c0={:?} hac={:?}",
                    a.type_id,
                    a.id,
                    a.parent_key,
                    a.add_move[0],
                    a.add_move[1],
                    a.color,
                    hac.map(|h| (h.color_match, h.hair_length, h.accessory_color, h.outline_color))
                );
            }
        }
    }

    #[test]
    fn material_editor_instance_name_preserves_internal_separator() {
        assert_eq!(
            me_mat_key("Hair_F310-HairF (Instance)_(-722896)d (Instance) (Instance)"),
            "hair_f310-hairf _(-722896)d"
        );
        assert_eq!(me_mat_key("Hair (Instance) (Instance)"), "hair");
        assert_eq!(me_mat_key("Hair Instance"), "hair");
        // **A male card's body overrides have to be findable.** We deliver the body's *draw* material,
        // whose name is sex-dependent (`cm_m_body`), while the card addresses the renderer's
        // (`cf_m_body` on both sexes). Both arms are asserted: the alias, and that the female name is
        // untouched -- an alias that also rewrote `cf_m_body` would be invisible here without the
        // second line. The `(Instance)` form too, because that is how a live material reaches a lookup.
        assert_eq!(me_mat_key("cm_m_body"), "cf_m_body");
        assert_eq!(me_mat_key("cm_m_body (Instance)"), "cf_m_body");
        assert_eq!(me_mat_key("cf_m_body"), "cf_m_body");
        // Not every `cm_` material is that one: `cm_m_ex_body_00` is a different draw material.
        assert_eq!(me_mat_key("cm_m_ex_body_00"), "cm_m_ex_body_00");
        {
            // The shape of c12: the entry is stored under the renderer's name while the lookup starts
            // from the material we delivered, both keyed through `me_mat_key` as the pipeline does.
            let mut me: MeFloatMap = Default::default();
            me.insert((4, 0, 0, me_mat_key("cf_m_body"), "1st_shadecolor".into()), 0.7008929);
            assert_eq!(
                me.get(&(4, 0, 0, me_mat_key("cm_m_body"), "1st_shadecolor".into())),
                Some(&0.7008929),
                "a male card's body ME entry must be found from the delivered draw material");
        }
        let root = crate::test_support::game_path(r"\UserData\chara\female");
        let path = root.join("KK_384914.png");
        if path.ok_is_file() {
            let card = parse_card_outfit(&path, 0).expect("card");
            let key = (2, 0, 5, me_mat_key("Hair_F310-HairF (Instance)_(-722896)d (Instance) (Instance)"), "color".to_string());
            let color = card.me_color.get(&key).expect("partial-hair MaterialEditor color");
            assert!((color[0] - 0.847).abs() < 1e-4, "{color:?}");
            assert!((color[1] - 0.815).abs() < 1e-4, "{color:?}");
        }
    }

    #[test]
    fn invisible_body_reads_visible_flag() {
        let plugin = |visible: bool| Value::Array(vec![Value::from(0), Value::Map(vec![(Value::from("Visible"), Value::from(visible))])]);
        assert!(super::invisible_body(&plugin(false)));
        assert!(!super::invisible_body(&plugin(true)));
        assert!(!super::invisible_body(&Value::Nil));
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn pushup_advanced_top_uses_saved_outfit_shape() {
        let path = &crate::test_support::game_path(r"\UserData\chara\female\Hayase_yuuka_keiyuu_V1_02 For KKS.png");
        if !path.ok_is_file() { return; }
        let card = parse_card_outfit(path, 0).unwrap();
        // KKS Pushup's outfit-0 advanced top overrides the raw card's
        // 0.62/0.40/0.8748727/0.4770243.  These values also reproduce the
        // game's cf_a_bust* intermediate transforms in shape_body.json.
        for (index, want) in [(4, 0.58), (5, 0.48), (9, 0.6), (10, 0.45434362)] {
            assert!((card.shape_body[index] - want).abs() < 1e-5, "shape[{index}]");
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_march7_plugins() {
        let path = PathBuf::from(crate::test_support::game_path(r"\UserData\chara\female\[Card] March_7th_keiyuu.png"),
        );
        if !path.ok_exists() {
            return;
        }
        let data = crate::gamefs::read(&path).unwrap();
        let iend = find_iend_end(&data).unwrap();
        let extra = &data[iend..];
        let mut cur = Cursor::new(extra);
        let _ = read_i32_le(&mut cur).unwrap();
        let _ = read_dotnet_string(&mut cur).unwrap();
        let _ = read_dotnet_string(&mut cur).unwrap();
        let face_len = read_i32_le(&mut cur).unwrap();
        {
            use std::io::{Seek, SeekFrom};
            cur.seek(SeekFrom::Current(face_len as i64)).unwrap();
        }
        let header_len = read_i32_le(&mut cur).unwrap() as usize;
        let pos = cur.position() as usize;
        let header =
            rmpv::decode::read_value(&mut Cursor::new(&extra[pos..pos + header_len])).unwrap();
        cur.set_position((pos + header_len) as u64);
        let _ = read_i64_le(&mut cur).unwrap();
        let base = cur.position() as usize;
        for (name, bpos, bsize) in lst_blocks(&header) {
            if name != "KKEx" {
                continue;
            }
            let slice = &extra[base + bpos as usize..base + bpos as usize + bsize as usize];
            let Some(v) = read_msgpack(slice) else {
                eprintln!("KKEx decode none");
                return;
            };
            let Some(map) = v.as_map() else {
                eprintln!("KKEx not map");
                return;
            };
            for (k, kv) in map {
                let key = k.as_str().unwrap_or("?");
                eprintln!("plugin {key}");
                let low = key.to_ascii_lowercase();
                if !low.contains("material") && !low.contains("overlay") && !low.contains("kcox") {
                    continue;
                }
                let data = kv.as_array().and_then(|a| a.get(1)).unwrap_or(kv);
                let Some(inner) = map_get(data, "data").or(Some(data)) else {
                    continue;
                };
                let Some(dmap) = inner.as_map() else {
                    eprintln!(
                        "  data not map {}",
                        inner.to_string().chars().take(160).collect::<String>()
                    );
                    continue;
                };
                for (dk, dv) in dmap {
                    let dkey = dk.as_str().unwrap_or("?");
                    let nbytes = dv.as_slice().map(|b| b.len()).unwrap_or(0);
                    eprintln!("  field {dkey} bytes={nbytes}");
                    let Some(bin) = dv.as_slice() else { continue };
                    if !dkey.contains("List") && dkey != "TextureDictionary" {
                        continue;
                    }
                    let Ok(list) = rmpv::decode::read_value(&mut Cursor::new(bin)) else {
                        eprintln!("  {dkey} decode fail");
                        continue;
                    };
                    let items: Vec<&Value> = if let Some(arr) = list.as_array() {
                        arr.iter().collect()
                    } else if let Some(m) = list.as_map() {
                        eprintln!("  {dkey} map keys={}", m.len());
                        let want = [7i64, 10, 12, 13, 14, 17, 30, 36, 39, 40];
                        for (mk, mv) in m.iter() {
                            let id = mk.as_i64().unwrap_or(-1);
                            let Some(bytes) = mv.as_slice() else { continue };
                            if !want.contains(&id) {
                                continue;
                            }
                            let mag = bytes.get(..8).map(|b| format!("{b:02X?}")).unwrap_or_default();
                            let path = crate::dump_path(&format!("me_tex_{id}.bin"));
                            let _ = std::fs::write(&path, bytes);
                            eprintln!("    tex {id} bytes={} mag={mag} -> {}", bytes.len(), path.display());
                        }
                        continue;
                    } else {
                        eprintln!(
                            "  {dkey} not list {}",
                            list.to_string().chars().take(120).collect::<String>()
                        );
                        continue;
                    };
                    eprintln!("  {dkey} n={}", items.len());
                    for item in items.iter() {
                        let mat = map_get(item, "MaterialName")
                            .and_then(|x| x.as_str())
                            .unwrap_or("");
                        let prop = map_get(item, "Property")
                            .map(|x| x.to_string())
                            .unwrap_or_default();
                        let slot = map_get(item, "Slot").and_then(|x| x.as_i64()).unwrap_or(-1);
                        let ot = map_get(item, "ObjectType")
                            .and_then(|x| x.as_i64())
                            .unwrap_or(-1);
                        let val = map_get(item, "Value")
                            .map(|x| x.to_string().chars().take(80).collect::<String>())
                            .unwrap_or_default();
                        let tex = map_get(item, "TexID")
                            .map(|x| x.to_string())
                            .unwrap_or_default();
                        let rname = map_get(item, "RendererName")
                            .and_then(|x| x.as_str())
                            .unwrap_or("");
                        if mat.is_empty() && rname.is_empty() && val.is_empty() {
                            continue;
                        }
                        let interesting = ot == 4
                            || mat.to_ascii_lowercase().contains("hitomi")
                            || mat.to_ascii_lowercase().contains("eyeline")
                            || mat.to_ascii_lowercase().contains("sirome")
                            || (dkey.contains("Texture") && mat.to_ascii_lowercase().contains("hair"));
                        if !interesting {
                            continue;
                        }
                        let coord = map_get(item, "CoordinateIndex")
                            .and_then(|x| x.as_i64())
                            .unwrap_or(-1);
                        eprintln!(
                            "    ot={ot} coord={coord} slot={slot} mat={mat} rend={rname} prop={prop} val={val} tex={tex}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn real_card_custom_and_coordinate() {
        let path = crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        if !path.ok_exists() {
            return;
        }
        let card = parse_card(&path).expect("parse");
        assert!(card.shape_face.len() >= 52, "shape_face={}", card.shape_face.len());
        assert!(card.shape_body.len() >= 32, "shape_body={}", card.shape_body.len());
        assert!(card.hair_ids.iter().any(|id| *id != 0), "hair all zero: {:?}", card.hair_ids);
        assert!(!card.clothes_ids.is_empty(), "clothes empty hair={:?} shapeB={}", card.hair_ids, card.shape_body.len());
        assert!(card.resolves.len() > 10);
        eprintln!(
            "ok-extract: nip_id={} areola={} underhair={}",
            card.nip_id, card.areola_size, card.underhair_id
        );
        assert!(card.hair_ids.iter().any(|id| *id != 0), "hair all zero: {:?}", card.hair_ids);
        assert!(
            card.sub_parts_id.iter().any(|id| *id != 0),
            "sub_parts_id empty or zero: {:?}",
            card.sub_parts_id
        );
        assert!(
            card.resolves.iter().any(|r| r.category_no == 210 || r.category_no == 200),
            "no sailor/jacket UAR"
        );
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn dump_accessory_and_body_color() {
        let path = crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        if !path.ok_exists() {
            return;
        }
        let data = crate::gamefs::read(&path).unwrap();
        let iend = find_iend_end(&data).unwrap();
        let extra = &data[iend..];
        let mut cur = Cursor::new(extra);
        let _ = read_i32_le(&mut cur).unwrap();
        let _ = read_dotnet_string(&mut cur).unwrap();
        let _ = read_dotnet_string(&mut cur).unwrap();
        let face_len = read_i32_le(&mut cur).unwrap();
        {
            use std::io::{Seek, SeekFrom};
            cur.seek(SeekFrom::Current(face_len as i64)).unwrap();
        }
        let header_len = read_i32_le(&mut cur).unwrap() as usize;
        let pos = cur.position() as usize;
        let header = rmpv::decode::read_value(&mut Cursor::new(&extra[pos..pos + header_len])).unwrap();
        let _ = read_i64_le(&mut cur).unwrap();
        let base = cur.position() as usize;
        let mut lines = Vec::new();
        for (name, bpos, bsize) in lst_blocks(&header) {
            let slice = &extra[base + bpos as usize..base + bpos as usize + bsize as usize];
            if name == "Coordinate" {
                let Some(v) = read_msgpack(slice) else {
                    lines.push("coord decode none".into());
                    continue;
                };
                let Some(arr) = v.as_array() else {
                    lines.push(format!("coord not array {}", v.to_string().chars().take(80).collect::<String>()));
                    continue;
                };
                let Some(slot) = unwrap_bin_map(&arr[0]) else {
                    lines.push("coord slot none".into());
                    continue;
                };
                if let Some(parts) = map_get(&slot, "accessory").and_then(|c| map_get(c, "parts")).and_then(|x| x.as_array()) {
                    lines.push(format!("acc_n={}", parts.len()));
                    for (i, p) in parts.iter().take(8).enumerate() {
                        let keys = p.as_map().map(|m| {
                            m.iter().map(|(k, val)| format!("{}:{}", k.as_str().unwrap_or("?"), if val.is_map() {"map"} else if val.is_array() {"arr"} else {"v"})).collect::<Vec<_>>().join(",")
                        }).unwrap_or_default();
                        lines.push(format!("  acc{i} keys={keys}"));
                        lines.push(format!("  acc{i} preview={}", p.to_string().chars().take(350).collect::<String>()));
                    }
                }
                if let Some(parts) = map_get(&slot, "parts").and_then(|x| x.as_array()) {
                    if let Some(p0) = parts.first() {
                        lines.push(format!("clothes0={}", p0.to_string().chars().take(400).collect::<String>()));
                    }
                }
            }
            if name == "Custom" {
                let maps = read_len_prefixed_maps(slice);
                if let Some(body) = maps.get(1) {
                    let keys = body.as_map().map(|m| {
                        m.iter().map(|(k, _)| k.as_str().unwrap_or("?").to_string()).collect::<Vec<_>>().join(",")
                    }).unwrap_or_default();
                    lines.push(format!("body_keys={keys}"));
                    for k in ["skinMainColor", "skinColor", "mainColor", "color", "sunburnColor", "paintColor"] {
                        if let Some(v) = map_get(body, k) {
                            lines.push(format!("  body.{k}={}", v.to_string().chars().take(200).collect::<String>()));
                        }
                    }
                }
            }
        }
        std::fs::write(crate::test_support::project_path!("Saved/spike/acc_body.txt"), lines.join("\n")).ok();
        eprintln!("{}", lines.join("\n"));
        assert!(!lines.is_empty());
    }
}

#[cfg(test)]
mod clothes_mask_tests {
    use super::*;
    #[test]
    fn kcox_albedo_keeps_clear_without_png_and_coordinate_scope() {
        let entries=Value::Map(vec![(Value::from(3),Value::Map(vec![
            (Value::from("ct_top_parts_A"),Value::Array(vec![Value::Binary(vec![7,8]),Value::Boolean(false)])),
            (Value::from("ct_gloves"),Value::Map(vec![(Value::from(0),Value::Nil),(Value::from(1),Value::Boolean(true))])),
            (Value::from("ct_shorts"),Value::Array(vec![Value::Nil,Value::Boolean(false)])),
            (Value::from("BodyMask"),Value::Array(vec![Value::Binary(vec![9]),Value::Boolean(true)])),
        ]))]);
        let mut bin=Vec::new();rmpv::encode::write_value(&mut bin,&entries).unwrap();
        let plugin=Value::Array(vec![Value::from(1),Value::Map(vec![(Value::from("Overlays"),Value::Binary(bin))])]);
        let mut out=std::collections::HashMap::new();parse_clothes_overlays(&plugin,&mut out);
        assert_eq!(out.len(),2);
        assert_eq!(out[&(3,"ct_top_parts_A".into())],(vec![7,8],false));
        assert_eq!(out[&(3,"ct_gloves".into())],(vec![],true));
        assert!(!out.contains_key(&(0,"ct_top_parts_A".into())));
    }
    #[test]
    fn kcox_mask_coordinate_and_override_rules() {
        let entry=|bytes:Value, flag:bool|Value::Array(vec![bytes,Value::Boolean(flag)]);
        let masks=Value::Map(vec![(Value::from(0),Value::Map(vec![
            (Value::from("BodyMask"),entry(Value::Binary(vec![1,2]),false)),
            (Value::from("BraMask"),entry(Value::Binary(vec![3,4]),true)),
            (Value::from("InnerMask"),entry(Value::Nil,true)),
            (Value::from("ct_gloves"),entry(Value::Binary(vec![5,6]),false)),
        ])),(Value::from(3),Value::Map(vec![(Value::from("BodyMask"),entry(Value::Binary(vec![7,8]),false))]))]);
        let mut bytes=Vec::new();rmpv::encode::write_value(&mut bytes,&masks).unwrap();
        let plugin=Value::Array(vec![Value::from(1),Value::Map(vec![(Value::from("Overlays"),Value::Binary(bytes))])]);
        let mut out=std::collections::HashMap::new();parse_clothes_masks(&plugin,&mut out);
        assert_eq!(out.len(),3);
        assert_eq!(out.get(&(0,"BodyMask".into())).unwrap(),&[1,2]);
        assert_eq!(out.get(&(0,"BraMask".into())).unwrap(),&[3,4]);
        assert_eq!(out.get(&(3,"BodyMask".into())).unwrap(),&[7,8]);
        assert!(!out.contains_key(&(1,"BodyMask".into())));
        assert!(!out.contains_key(&(0,"InnerMask".into())));
    }

    #[test]
    fn material_editor_texture_transforms_without_tex_id() {
        let row=Value::Map(vec![
            (Value::from("ObjectType"),Value::from(4)),(Value::from("CoordinateIndex"),Value::from(0)),
            (Value::from("Slot"),Value::from(0)),(Value::from("MaterialName"),Value::from("Body (Instance)")),
            (Value::from("Property"),Value::from("NormalMap")),(Value::from("TexID"),Value::Nil),
            (Value::from("Scale"),Value::Array(vec![Value::F32(5.),Value::F32(-2.)])),
            (Value::from("Offset"),Value::Nil),
            (Value::from("OffsetOriginal"),Value::Array(vec![Value::F32(0.3),Value::F32(0.4)])),
        ]);
        let mut bytes=Vec::new();rmpv::encode::write_value(&mut bytes,&Value::Array(vec![row])).unwrap();
        let plugin=Value::Map(vec![(Value::from("MaterialTexturePropertyList"),Value::Binary(bytes))]);
        let mut values=MeFloatMap::new();parse_material_editor_texture_transforms(&plugin,&mut values);
        assert_eq!(values.len(),2);
        assert_eq!(values.get(&(4,0,0,"body".into(),"normalmap_st_x".into())),Some(&5.));
        assert_eq!(values.get(&(4,0,0,"body".into(),"normalmap_st_y".into())),Some(&-2.));
    }

    #[test]
    fn material_editor_texture_offsets_keep_coordinate_and_slot_identity() {
        let row=|coord,slot,offset:Value|Value::Map(vec![
            (Value::from("ObjectType"),Value::from(2)),(Value::from("CoordinateIndex"),Value::from(coord)),
            (Value::from("Slot"),Value::from(slot)),(Value::from("MaterialName"),Value::from("Mat (Instance)")),
            (Value::from("Property"),Value::from("_MainTex")),
            (Value::from("Offset"),offset),(Value::from("Scale"),Value::Nil),
            (Value::from("ScaleOriginal"),Value::Array(vec![Value::F32(9.),Value::F32(9.)])),
        ]);
        let mut bytes=Vec::new();
        rmpv::encode::write_value(&mut bytes,&Value::Array(vec![
            row(3,11,Value::Array(vec![Value::F32(-0.25),Value::F32(1.5)])),
            row(0,12,Value::Array(vec![Value::F32(f32::NAN),Value::F32(2.)])),
        ])).unwrap();
        let plugin=Value::Map(vec![(Value::from("MaterialTexturePropertyList"),Value::Binary(bytes))]);
        let mut values=MeFloatMap::new();parse_material_editor_texture_transforms(&plugin,&mut values);
        assert_eq!(values.len(),2);
        assert_eq!(values.get(&(2,3,11,"mat".into(),"maintex_st_z".into())),Some(&-0.25));
        assert_eq!(values.get(&(2,3,11,"mat".into(),"maintex_st_w".into())),Some(&1.5));
    }

    #[test]
    fn material_editor_shadows_only_hides_renderer_from_camera() {
        let row = |prop: i64, val: &str, name: &str| Value::Map(vec![
            (Value::from("ObjectType"), Value::from(3)),
            (Value::from("CoordinateIndex"), Value::from(0)),
            (Value::from("Slot"), Value::from(0)),
            (Value::from("RendererName"), Value::from(name)),
            (Value::from("Property"), Value::from(prop)),
            (Value::from("Value"), Value::from(val)),
        ]);
        let mut bytes = Vec::new();
        rmpv::encode::write_value(&mut bytes, &Value::Array(vec![
            row(1, "3", "Shadow"),
            row(0, "0", "HiddenMesh"),
            row(1, "1", "HiddenMesh"),
        ])).unwrap();
        let plugin = Value::Map(vec![(Value::from("RendererPropertyList"), Value::Binary(bytes))]);
        let mut off = std::collections::HashSet::new();
        parse_material_editor(&plugin, &mut off);
        assert!(off.contains(&(3, 0, 0, "shadow".into())));
        assert!(off.contains(&(3, 0, 0, "hiddenmesh".into())));
    }

    #[test]
    #[ignore="installed Siesta source/native texture transform control"]
    fn installed_material_editor_texture_transforms() {
        let info=parse_card(&crate::test_support::game_path("/UserData/chara/female/KK_380982.png")).unwrap();
        for axis in ["x","y"] {
            assert_eq!(info.me_float.get(&(4,0,0,"cf_m_body".into(),format!("normalmap_st_{axis}"))),Some(&5.));
        }
    }
}

#[cfg(test)]
mod clothing_unlocker_tests {
    use rmpv::Value;

    fn plugin(dict: &[(i64, bool)]) -> Value {
        let inner = Value::Map(dict.iter().map(|(k, v)| (Value::from(*k), Value::from(*v))).collect());
        let mut bytes = Vec::new();
        rmpv::encode::write_value(&mut bytes, &inner).unwrap();
        Value::Map(vec![(Value::from("data"), Value::Map(vec![(Value::from("ClothingUnlocked"), Value::Binary(bytes))]))])
    }

    /// **KKS_ClothingUnlocker's `ClothingUnlocked` is per outfit** (`Dictionary<int,bool>` serialized as bytes): outfit 0
    /// unlocked, 2 explicitly locked, 1 absent (locked). Reverse: make `clothing_unlocked_for` return `false` -- the first
    /// assertion goes red.
    #[test]
    fn an_outfit_is_unlocked_only_where_the_card_says_so() {
        let p = plugin(&[(0, true), (2, false)]);
        assert!(super::clothing_unlocked_for(&p, 0), "outfit 0 is unlocked");
        assert!(!super::clothing_unlocked_for(&p, 1), "an outfit the dictionary does not name is locked");
        assert!(!super::clothing_unlocked_for(&p, 2), "false is locked");
        assert!(!super::clothing_unlocked_for(&Value::Map(vec![]), 0), "no data, locked");
    }
}
