using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using BepInEx;
using UnityEngine;

// KK (Koikatsu 1, Unity 5.6) CharaStudio: several cards in one instance, each shot the same way as the card reader
// will be shot. Built against the KK install by build_kk.lua (Probe.cs needs KKS / Unity 2019 APIs and does not build
// there). OK_KK_SHOT_LIST=<file>, each line <card path> TAB <output prefix>. Per card, in outfit 0, eyes open and not
// blinking, after the card has loaded:
//   <prefix>.parts.tsv   every renderer: path, mesh, vertex count, enabled/active, each material's name and shader
//   <prefix>.shots.tsv   the figure's bounds and each view's centre, orthographic size, pitch
//   <prefix>.shot-<view>.png / .graded.png   orthographic 1600x1000 on gray, before / after Studio's display grade
// Views: full (whole figure), head (0.3 of the height at 0.86 of it), torso (0.4 at 0.62), back (full from behind).
// Only reads: no card, scene or configuration is saved. <list>.done is written when every card is finished.
[BepInPlugin("openkoikatsu.kk-card-shot", "OpenKoikatsu KK Card Shot", "1.0.0")]
public sealed class KKCardShot : BaseUnityPlugin {
    // OK_KK_SCALE=<n>: shoot every view at n× the pixels (same framing), so a feature narrower than a 1× pixel shows as
    // whole pixels (264-117: the reference KKUTS shell almost never covers a 1× pixel centre). Default 1.
    private static int ReadShotScale() { int s; return int.TryParse(Environment.GetEnvironmentVariable("OK_KK_SCALE"), out s) ? Math.Max(1, Math.Min(4, s)) : 1; }
    private static readonly int ShotScale = ReadShotScale();
    private static readonly int W = 1600 * ShotScale, H = 1000 * ShotScale;

    private void Start() {
        if (string.IsNullOrEmpty(Environment.GetEnvironmentVariable("OK_KK_SHOT_LIST"))) return;
        StartCoroutine(Environment.GetEnvironmentVariable("OK_KK_MAKER") == "1" ? RunMaker() : Run());
    }

    // OK_KK_MAKER=1 (Koikatu.exe, not CharaStudio): the title's own "male maker" entry (TitleScene.OnCustomMale ->
    // Enter("CustomScene"), modeNew, modeSex 0, TitleScene.cs:106-110/268-288), then in the maker:
    //   <first prefix>.maker_default.sh.tsv   the ambient SH at the maker's default character, before any card
    // and per card (male cards only: the maker's character keeps its sex), loaded the way the maker's own load button
    // does it (CustomCharaFile.cs:110-120: LoadFileLimited(path, sex, all true), ChangeCoordinateType, Reload):
    //   <prefix>.parts.tsv, <prefix>.sh.tsv, <prefix>.uncensor.tsv (WriteUncensor). No shots, nothing saved.
    private IEnumerator RunMaker() {
        string list = Environment.GetEnvironmentVariable("OK_KK_SHOT_LIST");
        var cards = new List<string[]>();
        foreach (string line in File.ReadAllLines(list)) if (line.Trim().Length > 0) cards.Add(line.Split('\t'));
        string first = cards[0][1];
        var log = new List<string>();
        Action flush = () => File.WriteAllText(list + ".maker.log", string.Join("\n", log.ToArray()) + "\n");
        float deadline = Time.realtimeSinceStartup + 240f;
        // Enter returns at once while the title's raycaster is off (TitleScene.cs:194), so keep asking until the maker is up.
        while (!Singleton<ChaCustom.CustomBase>.IsInstance() && Time.realtimeSinceStartup < deadline) {
            TitleScene title = UnityEngine.Object.FindObjectOfType<TitleScene>();
            if (title != null) { try { title.OnCustomMale(); } catch (Exception ex) { log.Add("OnCustomMale " + ex.Message); } }
            yield return new WaitForSecondsRealtime(2f);
        }
        if (!Singleton<ChaCustom.CustomBase>.IsInstance()) { log.Add("FAIL maker never started"); flush(); File.WriteAllText(list + ".done", "fail"); Application.Quit(); yield break; }
        log.Add("maker up at " + R(Time.realtimeSinceStartup) + " scene=" + UnityEngine.SceneManagement.SceneManager.GetActiveScene().name);
        ChaControl cha = null;
        while (Time.realtimeSinceStartup < deadline) {
            cha = Singleton<ChaCustom.CustomBase>.Instance.chaCtrl;
            if (cha != null && cha.loadEnd) break;
            yield return null;
        }
        if (cha == null || !cha.loadEnd) { log.Add("FAIL maker character never loaded"); flush(); File.WriteAllText(list + ".done", "fail"); Application.Quit(); yield break; }
        yield return new WaitForSecondsRealtime(10f);
        // KKS replaces the maker's ChaControl after it first reports loadEnd (2026-12-04: the reference held from above
        // threw NullReferenceException in get_gameObject 10 s later), so it is fetched again right before every read.
        cha = Singleton<ChaCustom.CustomBase>.Instance.chaCtrl;
        while ((cha == null || !cha.loadEnd) && Time.realtimeSinceStartup < deadline) { yield return null; cha = Singleton<ChaCustom.CustomBase>.Instance.chaCtrl; }
        if (cha == null) { log.Add("FAIL maker character gone"); flush(); File.WriteAllText(list + ".done", "fail"); Application.Quit(); yield break; }
        log.Add("maker character sex=" + cha.sex + " name=" + cha.name);
        try { WriteSH(cha, first + ".maker_default"); } catch (Exception ex) { log.Add("default SH FAILED " + ex); }
        try { WriteSHRender(first + ".maker_default"); } catch (Exception ex) { log.Add("default SH render FAILED " + ex); }
        try { WriteUncensor(cha, first + ".maker_default"); } catch (Exception ex) { log.Add("default uncensor FAILED " + ex); }
        foreach (string[] c in cards) {
            string card = c[0], output = c[1];
            // LoadFileLimited returns false whatever happens (ChaFileControl.cs:537) and the maker's button ignores it, so
            // the card is read once on its own first: its sex (a female card into the male maker is skipped) and the
            // uncensor extended data it carries (ExtendedSave.GetExtendedDataById(ChaFile, GUID), ExtendedSave.cs:1157).
            bool loaded = false;
            try {
                var probe = new ChaFileControl();
                if (!probe.LoadCharaFile(card, byte.MaxValue, true, true)) throw new Exception("LoadCharaFile false");
                log.Add(output + " card sex=" + probe.parameter.sex);
                WriteCardUncensorData(probe, output);
                if (probe.parameter.sex == cha.sex) {
                    cha.chaFile.LoadFileLimited(card, cha.sex, true, true, true, true, true);
                    cha.ChangeCoordinateType(); cha.Reload(false, false, false, false); Singleton<ChaCustom.CustomBase>.Instance.updateCustomUI = true;
                    loaded = true;
                }
            } catch (Exception ex) { log.Add(output + " load FAILED " + ex.Message); }
            log.Add(output + " loaded_into_maker=" + loaded);
            if (!loaded) { File.WriteAllText(output + ".error.txt", "not loaded into the maker (sex " + cha.sex + "), see maker.log"); continue; }
            yield return new WaitForSecondsRealtime(8f);
            float d2 = Time.realtimeSinceStartup + 60f;
            while (!cha.loadEnd && Time.realtimeSinceStartup < d2) yield return null;
            yield return new WaitForEndOfFrame();
            try { WriteParts(cha, output); WriteSH(cha, output); WriteUncensor(cha, output); }
            catch (Exception ex) { File.WriteAllText(output + ".error.txt", ex.ToString()); }
        }
        flush();
        File.WriteAllText(list + ".done", "done");
        Application.Quit();
    }

    // <prefix>.carddata.tsv: the card file's own com.deathweasel.bepinex.uncensorselector extended data (every key and
    // value, version), read from a fresh ChaFileControl, independent of any controller or scene. "none" = the card has
    // no such block; FAILED = the read itself broke.
    private static void WriteCardUncensorData(ChaFileControl file, string output) {
        using (var w = new StreamWriter(output + ".carddata.tsv")) {
            try {
                Type es = null;
                foreach (var asm in AppDomain.CurrentDomain.GetAssemblies()) { es = asm.GetType("ExtensibleSaveFormat.ExtendedSave"); if (es != null) break; }
                if (es == null) { w.WriteLine("FAILED no ExtensibleSaveFormat.ExtendedSave"); return; }
                var m = es.GetMethod("GetExtendedDataById", new[] { typeof(ChaFile), typeof(string) });
                object pd = m.Invoke(null, new object[] { file, "com.deathweasel.bepinex.uncensorselector" });
                w.WriteLine("sex\t" + file.parameter.sex);
                if (pd == null) { w.WriteLine("uncensor\tnone"); return; }
                w.WriteLine("version\t" + Member(pd.GetType(), pd, "version"));
                var data = (System.Collections.IDictionary)Member(pd.GetType(), pd, "data");
                w.WriteLine("keys\t" + data.Count);
                foreach (System.Collections.DictionaryEntry e in data) w.WriteLine("data\t" + e.Key + "\t" + (e.Value == null ? "null" : e.Value.ToString()));
            } catch (Exception ex) { w.WriteLine("FAILED " + (ex.InnerException ?? ex)); }
        }
    }

    // ChaControl.sibBody (ShapeBodyInfoFemale, for males too, ChaControl.cs:3351): InitEnd, its type, and for each
    // entry of dictCategory[category] the entry's name, the bone it drives (dictSrc[id].trfBone) and the scale
    // ChangeValue last wrote there (dictSrc[id].vctScl), next to that bone's live localScale. A failed read prints FAILED.
    private static string SibCategory(ChaControl cha, int category) {
        try {
            object sib = Member(typeof(ChaControl), cha, "sibBody");
            if (sib == null) return "sibBody=null";
            Type st = sib.GetType();
            var parts = new List<string> { "type=" + st.Name, "InitEnd=" + Member(st, sib, "InitEnd") };
            var cats = (System.Collections.IDictionary)Member(st, sib, "dictCategory");
            var src = (System.Collections.IDictionary)Member(st, sib, "dictSrc");
            if (!cats.Contains(category)) { parts.Add("no category " + category); return string.Join(" ", parts.ToArray()); }
            foreach (object info in (System.Collections.IEnumerable)cats[category]) {
                int id = (int)Member(info.GetType(), info, "id");
                string name = (string)Member(info.GetType(), info, "name");
                object bone = src.Contains(id) ? src[id] : null;
                if (bone == null) { parts.Add(name + ":no-src"); continue; }
                var trf = (Transform)Member(bone.GetType(), bone, "trfBone");
                parts.Add(name + ":" + (trf == null ? "null" : trf.name) + " vctScl=" + V((Vector3)Member(bone.GetType(), bone, "vctScl")) +
                    " live=" + (trf == null ? "-" : V(trf.localScale)));
            }
            return string.Join(" ", parts.ToArray());
        } catch (Exception ex) { return "FAILED " + (ex.InnerException ?? ex).Message; }
    }

    // OK_KK_MAT_FLOATS=<name,name,...>: <prefix>.matfloats.tsv, for every renderer under the character (active or not)
    // and every material slot: path, material, shader, then per name "has" (Material.HasProperty) and the value
    // (GetFloat), or "absent" when the shader has no such property -- an absent property is not a 0. The material
    // that is read is renderer.sharedMaterials, the one the renderer draws with.
    private static void WriteMatFloats(ChaControl cha, string output, string names) {
        string[] props = names.Split(',');
        using (var w = new StreamWriter(output + ".matfloats.tsv")) {
            w.WriteLine("path\tslot\tmaterial\tshader\t" + string.Join("\t", props));
            int rows = 0;
            foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) {
                Material[] mats = r.sharedMaterials;
                for (int i = 0; i < mats.Length; i++) {
                    Material m = mats[i];
                    if (m == null) continue;
                    var cols = new List<string> { PathOf(r.transform), i.ToString(), m.name, m.shader == null ? "null" : m.shader.name };
                    // "c:<name>" reads a colour (GetColor, r,g,b,a as the material holds it) instead of a float (264-234).
                    foreach (string p in props) {
                        // "t:<name>" reads which texture is bound (name(WxH), or "null" when the slot is empty).
                        bool col = p.StartsWith("c:"); bool tx = p.StartsWith("t:"); string pn = (col || tx) ? p.Substring(2) : p;
                        if (!m.HasProperty(pn)) { cols.Add("absent"); continue; }
                        if (tx) { Texture t = m.GetTexture(pn); cols.Add(t == null ? "null" : t.name + "(" + t.width + "x" + t.height + ")"); }
                        else if (col) { Color c = m.GetColor(pn); cols.Add(R(c.r) + "," + R(c.g) + "," + R(c.b) + "," + R(c.a)); }
                        else cols.Add(R(m.GetFloat(pn)));
                    }
                    w.WriteLine(string.Join("\t", cols.ToArray()));
                    rows++;
                }
            }
            w.WriteLine("rows\t" + rows);
        }
    }

    // Reflection read of a member (property or field, any visibility, instance or static).
    private static object Member(Type t, object o, string name) {
        const System.Reflection.BindingFlags all = System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic |
            System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.FlattenHierarchy;
        for (Type x = t; x != null; x = x.BaseType) {
            var p = x.GetProperty(name, all); if (p != null) return p.GetValue(p.GetGetMethod(true).IsStatic ? null : o, null);
            var f = x.GetField(name, all); if (f != null) return f.GetValue(f.IsStatic ? null : o);
        }
        throw new Exception("no member " + t.Name + "." + name);
    }

    private static string Fields(object data) {
        if (data == null) return "null";
        var parts = new List<string>();
        foreach (var f in data.GetType().GetFields()) {
            object v = f.GetValue(data);
            if (v == null || v is string || v.GetType().IsPrimitive) parts.Add(f.Name + "=" + (v == null ? "null" : Convert.ToString(v, CultureInfo.InvariantCulture)));
        }
        return string.Join("\t", parts.ToArray());
    }

    // <prefix>.uncensor.tsv: what KK_UncensorSelector chose for this character (UncensorSelector.cs:39-167). The card's
    // own BodyGUID (internal, null when the card names none), the BodyData the controller resolves (the getter falls
    // to DefaultData.GetDefaultOrRandomBody), the configured default, the seed inputs of GetRandomNumber
    // (birthDay + personality + (int)(voicePitch * 100), System.Random(seed).Next(n), :124-129), GetRandomBody called
    // twice (same answer twice = not re-rolled per call), and every BodyDictionary entry in its own order with Sex and
    // AllowRandom, so the candidate array can be rebuilt outside the game. Every read that fails prints FAILED.
    private static void WriteUncensor(ChaControl cha, string output) {
        using (var w = new StreamWriter(output + ".uncensor.tsv")) {
            MonoBehaviour ctrl = null;
            foreach (MonoBehaviour m in cha.GetComponents<MonoBehaviour>()) if (m != null && m.GetType().Name == "UncensorSelectorController") { ctrl = m; break; }
            if (ctrl == null) { w.WriteLine("controller\tFAILED none on " + cha.name); return; }
            Type ct = ctrl.GetType(), outer = ct.DeclaringType;
            w.WriteLine("controller\t" + ct.FullName + "\tsex=" + cha.sex);
            Action<string, Func<object>> line = (name, get) => { try { object v = get(); w.WriteLine(name + "\t" + (v == null ? "null" : v.ToString())); } catch (Exception ex) { w.WriteLine(name + "\tFAILED " + (ex.InnerException ?? ex).Message); } };
            line("card_BodyGUID", () => Member(ct, ctrl, "BodyGUID"));
            line("resolved_BodyData", () => Fields(Member(ct, ctrl, "BodyData")));
            line("cfg_DefaultMaleBody", () => Member(Member(outer, null, "DefaultMaleBody").GetType(), Member(outer, null, "DefaultMaleBody"), "Value"));
            line("cfg_DefaultFemaleBody", () => Member(Member(outer, null, "DefaultFemaleBody").GetType(), Member(outer, null, "DefaultFemaleBody"), "Value"));
            line("seed_inputs", () => "birthDay=" + cha.fileParam.birthDay + " personality=" + cha.fileParam.personality + " voicePitch=" + R(cha.fileParam.voicePitch) +
                " seed=" + (cha.fileParam.birthDay + cha.fileParam.personality + (int)(cha.fileParam.voicePitch * 100f)));
            Type dd = ct.GetNestedType("DefaultData", System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic);
            for (int i = 1; i <= 2; i++) {
                int k = i;
                line("GetRandomBody#" + k, () => Fields(dd.GetMethod("GetRandomBody", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public).Invoke(null, new object[] { cha })));
            }
            try {
                var dict = (System.Collections.IEnumerable)Member(outer, null, "BodyDictionary");
                int n = 0;
                foreach (object kv in dict) {
                    object v = kv.GetType().GetProperty("Value").GetValue(kv, null);
                    w.WriteLine("dict\t" + n++ + "\t" + kv.GetType().GetProperty("Key").GetValue(kv, null) + "\t" + Fields(v));
                }
                w.WriteLine("dict_count\t" + n);
            } catch (Exception ex) { w.WriteLine("dict\tFAILED " + (ex.InnerException ?? ex).Message); }
        }
    }

    private IEnumerator Run() {
        string list = Environment.GetEnvironmentVariable("OK_KK_SHOT_LIST");
        // Studio builds its scene after the plugins start.
        float ready = Time.realtimeSinceStartup + 120f;
        while (!Singleton<Studio.Studio>.IsInstance() && Time.realtimeSinceStartup < ready) yield return null;
        yield return new WaitForSecondsRealtime(10f);
        var studio = Singleton<Studio.Studio>.Instance;
        foreach (string line in File.ReadAllLines(list)) {
            if (line.Trim().Length == 0) continue;
            string[] cols = line.Split('\t');
            string card = cols[0], output = cols[1];
            ChaControl cha = null; string error = null; int savedCoordinate = -1;
            try {
                studio.InitScene(false);
                // OK_KK_MAKER_LIMBS=1: the maker's limb corrections in CharaStudio. CustomScene.Initialize sets both
                // global flags (CustomScene.cs:66-67) and ChaControl applies them to cf_j_forearm01 (0.92,1,1) and
                // cf_j_hand (1,0.9,0.9) (ChaControl.cs:577-600); CharaStudio never sets the arm one, so it stays false.
                // A synthetic reference: no KK screen has these flags with Studio's arms-level pose (2026-12-04).
                if (Environment.GetEnvironmentVariable("OK_KK_MAKER_LIMBS") == "1") {
                    SetMakerLimbFlags();
                }
                var file = new ChaFileControl();
                if (!file.LoadCharaFile(card, byte.MaxValue, true, true)) throw new Exception("Cannot read character card: " + card);
                Studio.OCIChar oci = file.parameter.sex == 0 ? (Studio.OCIChar)Studio.AddObjectMale.Add(card) : Studio.AddObjectFemale.Add(card);
                cha = oci.charInfo;
                savedCoordinate = cha.fileStatus.coordinateType;
                if (cha.fileStatus.coordinateType != 0 && !cha.ChangeCoordinateTypeAndReload((ChaFileDefine.CoordinateType)0)) throw new Exception("Outfit 0 reload rejected");
            } catch (Exception ex) { error = ex.ToString(); }
            if (error != null) { File.WriteAllText(output + ".error.txt", error); continue; }
            yield return new WaitForSecondsRealtime(8f);
            float deadline = Time.realtimeSinceStartup + 60f;
            while (!cha.loadEnd && Time.realtimeSinceStartup < deadline) yield return null;
            if (!cha.loadEnd) { File.WriteAllText(output + ".error.txt", "load timeout"); continue; }
            // OK_KK_COORD_SWAP=1: one outfit change after the load (ChangeCoordinateTypeAndReload: ReloadAsync with
            // noChangeBody=true, which still runs UpdateShapeBodyValueFromCustomInfo, ChaControl.cs:6741, where a male's
            // shapeValueBody[0] is set to exType!=0 ? 1 : 0.6, :5235-5237). cf_n_height's local scale is that value's
            // output (0.84 + 0.16 v): read before and after, with the card's own value, sex and exType, so the swap
            // either moves it or does not. The outfit index the card was saved with is printed too: the load above
            // already reloads into outfit 0 when it was not 0, which would make the "before" an after.
            if (Environment.GetEnvironmentVariable("OK_KK_COORD_SWAP") == "1") {
                var lines = new List<string>();
                Func<string> height = () => { Transform h = cha.objBodyBone == null ? null : FindDeep(cha.objBodyBone.transform, "cf_n_height"); return h == null ? "ABSENT" : V(h.localScale); };
                try {
                    lines.Add("saved_coordinate\t" + savedCoordinate);
                    lines.Add("sex\t" + cha.sex + "\texType\t" + cha.exType + "\tcard_shapeBody0\t" + R(cha.fileBody.shapeValueBody[0]));
                    lines.Add("before\tcf_n_height\t" + height() + "\tshapeBody0_now\t" + R(cha.fileBody.shapeValueBody[0]));
                    lines.Add("sib_before\t" + SibCategory(cha, 0));
                } catch (Exception ex) { lines.Add("before_error\t" + ex.Message); }
                bool swapped = false;
                try { swapped = cha.ChangeCoordinateTypeAndReload((ChaFileDefine.CoordinateType)1); } catch (Exception ex) { lines.Add("swap_error\t" + ex.Message); }
                lines.Add("swap_to_1\t" + swapped);
                yield return new WaitForSecondsRealtime(4f);
                float swapDeadline = Time.realtimeSinceStartup + 60f;
                while (!cha.loadEnd && Time.realtimeSinceStartup < swapDeadline) yield return null;
                lines.Add("loadEnd\t" + cha.loadEnd + "\tcoordinate_now\t" + cha.fileStatus.coordinateType);
                try { lines.Add("after\tcf_n_height\t" + height() + "\tshapeBody0_now\t" + R(cha.fileBody.shapeValueBody[0])); } catch (Exception ex) { lines.Add("after_error\t" + ex.Message); }
                // UpdateShapeBodyValueFromCustomInfo (ChaControl.cs:5213) writes sibBody, never the card: what sibBody
                // holds for category 0 (dictSrc BoneInfo.vctScl, ShapeInfoBase.cs:191-263) separates "returned early at
                // :5215 / never ran" (still the card's value) from "set, not yet applied" (0.6's scale while the bone is
                // not), and the bone is read again a few frames later in case UpdateShapeBody (:556-559) runs late.
                lines.Add("sib_after\t" + SibCategory(cha, 0));
                for (int fr = 1; fr <= 60; fr++) {
                    yield return null;
                    if (fr == 1 || fr == 10 || fr == 60) lines.Add("after_frame" + fr + "\tcf_n_height\t" + height() + "\t" + SibCategory(cha, 0));
                }
                File.WriteAllText(output + ".coordswap.tsv", string.Join("\n", lines.ToArray()) + "\n");
            }
            // OK_KK_BLINK_DELAY=<seconds> (264-231): let the blink run that long before switching it off. If the live eye
            // weight (33/67 at the default moment) is the blink ramp frozen where it was switched off, a different moment
            // gives a different weight; blink.tsv records cf_O_face's eye cl/op right at the switch-off and after the wait.
            string blinkDelay = Environment.GetEnvironmentVariable("OK_KK_BLINK_DELAY");
            var blinkLines = new List<string>();
            Func<string, string> eyeW = when => {
                foreach (var smr in cha.GetComponentsInChildren<SkinnedMeshRenderer>(true)) {
                    if (smr.name != "cf_O_face" || smr.sharedMesh == null) continue;
                    var mm = smr.sharedMesh; var parts = new List<string>();
                    for (int b = 0; b < mm.blendShapeCount; b++) { float wv = smr.GetBlendShapeWeight(b); if (wv != 0f && mm.GetBlendShapeName(b).StartsWith("eye_face.")) parts.Add(mm.GetBlendShapeName(b) + "=" + R(wv)); }
                    return when + "\tt=" + R(Time.realtimeSinceStartup) + "\t" + string.Join(" ", parts.ToArray());
                }
                return when + "\tno cf_O_face";
            };
            if (!string.IsNullOrEmpty(blinkDelay)) {
                cha.ChangeEyesBlinkFlag(true);
                blinkLines.Add(eyeW("blink_on"));
                yield return new WaitForSecondsRealtime(float.Parse(blinkDelay, System.Globalization.CultureInfo.InvariantCulture));
                blinkLines.Add(eyeW("before_off delay=" + blinkDelay));
            }
            cha.ChangeEyesBlinkFlag(false); cha.ChangeEyesOpenMax(1f);
            blinkLines.Add(eyeW("at_off"));
            // OK_KK_GAZE_LEVEL=1 (264-240): point the eye-look target straight ahead of the eyes, at eye height, so
            // EyeLookCalc's angleVRate goes to 0 -- does correctOpenMax then come back to OpenMax? A new GameObject at
            // n_eyebase + 1 m forward (head forward) is put into every Transform field of EyeLookController and
            // EyeLookCalc (the camera itself is never moved). blink.tsv records which fields were set.
            // OK_KK_EYE_PTN=<n> (264-240): ChaControl.ChangeLookEyesPtn(n) through reflection -- the game's own way to
            // change where the eyes look (moving EyeLookController.target did not move the angles: the Studio scene puts
            // the camera back each frame). blink.tsv says whether the call was found.
            string eyePtn = Environment.GetEnvironmentVariable("OK_KK_EYE_PTN");
            // OK_KK_EYE_ONLY=<suffix> (264-241): the gaze switches below apply only to the card whose output name ends
            // with it (e.g. Card02), so one run can load the same card twice -- as is, and with the gaze moved.
            string eyeOnly = Environment.GetEnvironmentVariable("OK_KK_EYE_ONLY");
            bool eyeHere = string.IsNullOrEmpty(eyeOnly) || output.EndsWith(eyeOnly);
            if (!eyeHere) eyePtn = null;
            // OK_KK_EYE_TARGET=<targetType> (264-241): ChaControl.ChangeLookEyesTarget(targetType, far target, defaults)
            // through reflection, the target a new GameObject 50 m straight ahead of n_eyebase at eye height, so the
            // eyes look level and do not converge. blink.tsv records the method's signature and the target.
            string eyeTarget = Environment.GetEnvironmentVariable("OK_KK_EYE_TARGET");
            if (eyeHere && !string.IsNullOrEmpty(eyeTarget)) {
                Transform eb = null;
                foreach (var t in cha.GetComponentsInChildren<Transform>(true)) if (t.name == "n_eyebase") { eb = t; break; }
                var far = new GameObject("OK_gaze_far_target");
                far.transform.position = (eb != null ? eb.position : cha.transform.position) + cha.transform.forward * 50f;
                System.Reflection.MethodInfo ct = null;
                foreach (var m2 in cha.GetType().GetMethods()) if (m2.Name == "ChangeLookEyesTarget") { ct = m2; break; }
                if (ct == null) blinkLines.Add("eye_target\tno ChangeLookEyesTarget");
                else {
                    var ps = ct.GetParameters(); var args = new object[ps.Length]; var sig = new List<string>();
                    for (int k = 0; k < ps.Length; k++) {
                        sig.Add(ps[k].ParameterType.Name + " " + ps[k].Name + (ps[k].IsOptional ? "=" + ps[k].DefaultValue : ""));
                        if (k == 0) args[k] = int.Parse(eyeTarget);
                        else if (ps[k].ParameterType == typeof(Transform)) args[k] = far.transform;
                        else args[k] = ps[k].IsOptional ? ps[k].DefaultValue : (ps[k].ParameterType.IsValueType ? Activator.CreateInstance(ps[k].ParameterType) : null);
                    }
                    ct.Invoke(cha, args);
                    blinkLines.Add("eye_target\t" + eyeTarget + "\tcalled ChangeLookEyesTarget(" + string.Join(", ", sig.ToArray()) + ")\tfar=" + R(far.transform.position.x) + "," + R(far.transform.position.y) + "," + R(far.transform.position.z));
                }
            }
            if (!string.IsNullOrEmpty(eyePtn)) {
                var mi = cha.GetType().GetMethod("ChangeLookEyesPtn", new Type[] { typeof(int) });
                if (mi != null) { mi.Invoke(cha, new object[] { int.Parse(eyePtn) }); blinkLines.Add("eye_ptn\t" + eyePtn + "\tcalled"); }
                else blinkLines.Add("eye_ptn\t" + eyePtn + "\tno ChangeLookEyesPtn(int)");
            }
            if (Environment.GetEnvironmentVariable("OK_KK_GAZE_LEVEL") == "1") {
                Transform eyeBase = null;
                foreach (var t in cha.GetComponentsInChildren<Transform>(true)) if (t.name == "n_eyebase") { eyeBase = t; break; }
                var go = new GameObject("OK_gaze_level_target");
                Transform head = eyeBase != null ? eyeBase : cha.transform;
                // 10 m, not 1 m: a near target makes the eyes converge (angleHRate +/-0.22 at 1 m).
                go.transform.position = head.position + cha.transform.forward * 10f;
                var set = new List<string>();
                var fl = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic;
                foreach (var comp in cha.GetComponentsInChildren<Component>(true)) {
                    if (comp == null) continue; string tn = comp.GetType().Name;
                    // Only the controller's target: EyeLookCalc's rootNode / trfCenter are its own reference frame
                    // (the first try replaced them too and the angles went wrong, 264-240).
                    if (tn != "EyeLookController") continue;
                    for (var ty = comp.GetType(); ty != null && ty != typeof(MonoBehaviour); ty = ty.BaseType)
                        foreach (var f in ty.GetFields(fl | System.Reflection.BindingFlags.DeclaredOnly))
                            if (f.FieldType == typeof(Transform) && f.Name == "target") { var was = f.GetValue(comp) as Transform; f.SetValue(comp, go.transform); set.Add(tn + "." + f.Name + " was=" + (was == null ? "null" : was.name)); }
                }
                blinkLines.Add("gaze_level\teyebase=" + (eyeBase == null ? "none" : R(eyeBase.position.x) + "," + R(eyeBase.position.y) + "," + R(eyeBase.position.z)) + "\ttarget=" + R(go.transform.position.x) + "," + R(go.transform.position.y) + "," + R(go.transform.position.z) + "\tset=" + string.Join("; ", set.ToArray()));
            }
            // OK_KK_NO_EXPRESSION=1: Studio adds an ExpressionBone (AddObjectFemale.cs:70 InitializeExpression); the
            // maker never does (CustomScene has no InitializeExpression), so a maker-semantics reference turns it off.
            if (Environment.GetEnvironmentVariable("OK_KK_NO_EXPRESSION") == "1") cha.enableExpression = false;
            yield return new WaitForSecondsRealtime(1f);
            blinkLines.Add(eyeW("after_wait_1s"));
            // OK_KK_COMP_DUMP=<substr,substr> (264-239): every component under the character whose type name contains one
            // of them: each instance field (public or not) of a simple type, and the value of each zero-argument method
            // named Get* that returns float -- e.g. FaceBlendShape's EyeLookUp/Down/SideCorrect and EyeLookCalc's
            // GetAngleVRate, read in the same frame as blink.tsv's after_wait_1s line.
            string compDump = Environment.GetEnvironmentVariable("OK_KK_COMP_DUMP");
            if (!string.IsNullOrEmpty(compDump)) {
                var cl = new List<string>();
                var flags = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic;
                foreach (var comp in cha.GetComponentsInChildren<Component>(true)) {
                    if (comp == null) continue;
                    string tn = comp.GetType().Name; bool want = false;
                    foreach (var s in compDump.Split(',')) if (tn.Contains(s)) want = true;
                    if (!want) continue;
                    cl.Add("# " + tn + "\t" + PathOf(comp.transform));
                    for (var ty = comp.GetType(); ty != null && ty != typeof(MonoBehaviour); ty = ty.BaseType)
                        foreach (var f in ty.GetFields(flags | System.Reflection.BindingFlags.DeclaredOnly)) {
                            var ft = f.FieldType;
                            Func<Type, bool> simple = t => t.IsPrimitive || t.IsEnum || t == typeof(string) || t == typeof(Vector2) || t == typeof(Vector3) || t == typeof(Vector4);
                            if (ft == typeof(float[])) { // e.g. EyeLookCalc.angleHRate (index 0 = L), 264-240
                                var arr = f.GetValue(comp) as float[];
                                var parts = new List<string>(); if (arr != null) foreach (var a in arr) parts.Add(R(a));
                                cl.Add("field\t" + ty.Name + "." + f.Name + "\t" + (arr == null ? "null" : "[" + string.Join(",", parts.ToArray()) + "]"));
                                continue;
                            }
                            if (!simple(ft)) {
                                // One level into a plain game-class field (e.g. FaceBlendShape.EyesCtrl, an FBSCtrlEyes):
                                // its simple fields as <field>.<sub> (264-239: FixedRate lives there).
                                if (!ft.IsClass || typeof(UnityEngine.Object).IsAssignableFrom(ft) || ft.Assembly != comp.GetType().Assembly) continue;
                                object sub; try { sub = f.GetValue(comp); } catch (Exception) { sub = null; }
                                if (sub == null) { cl.Add("field\t" + ty.Name + "." + f.Name + "\tnull"); continue; }
                                for (var st = sub.GetType(); st != null && st != typeof(object); st = st.BaseType)
                                    foreach (var sf in st.GetFields(flags | System.Reflection.BindingFlags.DeclaredOnly)) {
                                        if (!simple(sf.FieldType)) continue;
                                        object sv; try { sv = sf.GetValue(sub); } catch (Exception) { sv = "?"; }
                                        cl.Add("field\t" + ty.Name + "." + f.Name + "." + sf.Name + "\t" + (sv is float ? R((float)sv) : Convert.ToString(sv, System.Globalization.CultureInfo.InvariantCulture)));
                                    }
                                continue;
                            }
                            object val; try { val = f.GetValue(comp); } catch (Exception) { val = "?"; }
                            cl.Add("field\t" + ty.Name + "." + f.Name + "\t" + (val is float ? R((float)val) : Convert.ToString(val, System.Globalization.CultureInfo.InvariantCulture)));
                        }
                    foreach (var mi in comp.GetType().GetMethods(flags)) {
                        if (!mi.Name.StartsWith("Get") || mi.GetParameters().Length != 0 || mi.ReturnType != typeof(float)) continue;
                        object val; try { val = mi.Invoke(comp, null); } catch (Exception) { val = "?"; }
                        cl.Add("method\t" + mi.Name + "()\t" + (val is float ? R((float)val) : Convert.ToString(val)));
                    }
                }
                try { File.WriteAllText(output + ".comp.tsv", string.Join("\n", cl.ToArray()) + "\n"); } catch (Exception) { }
            }
            try { File.WriteAllText(output + ".blink.tsv", string.Join("\n", blinkLines.ToArray()) + "\n"); } catch (Exception) { }
            // What the flags actually were when this card was read, so a reference says what it is a synthesis of.
            try {
                File.WriteAllText(output + ".flags.tsv",
                    MakerLimbFlags() +
                    "enableExpression\t" + cha.enableExpression + "\n");
            } catch (Exception ex) { File.WriteAllText(output + ".flags.error.txt", ex.ToString()); }
            yield return new WaitForEndOfFrame();
            try {
                WriteParts(cha, output); WriteCoord(cha, output);
                if (Environment.GetEnvironmentVariable("OK_KK_TEX_INFO") == "1") WriteTexInfo(cha, output);
                if (Environment.GetEnvironmentVariable("OK_KK_FACE_CREATE") == "1") WriteFaceCreate(cha, output);
                if (!string.IsNullOrEmpty(Environment.GetEnvironmentVariable("OK_KK_MAT_FLOATS"))) WriteMatFloats(cha, output, Environment.GetEnvironmentVariable("OK_KK_MAT_FLOATS"));
                if (Environment.GetEnvironmentVariable("OK_KK_BONES") == "1") WriteBones(cha, output);
                if (Environment.GetEnvironmentVariable("OK_KK_RENDER_MATRIX") == "1") WriteRenderMatrices(cha, output);
                if (!string.IsNullOrEmpty(Environment.GetEnvironmentVariable("OK_KK_MESH_DUMP"))) WriteMeshDump(cha, output, Environment.GetEnvironmentVariable("OK_KK_MESH_DUMP"));
                WriteLights(output);
                if (Environment.GetEnvironmentVariable("OK_KK_SH") == "1") WriteSH(cha, output);
                Shoot(cha, output);
            }
            catch (Exception ex) { File.WriteAllText(output + ".error.txt", ex.ToString()); }
        }
        try { studio.InitScene(false); } catch (Exception) { }
        File.WriteAllText(list + ".done", "done");
        Application.Quit();
    }

    // Manager.Character's limb flags are instance members in KK and static in KKS (build_kk.lua --kks defines KKS).
    private static void SetMakerLimbFlags() {
#if KKS
        Manager.Character.enableCorrectArmSize = true; Manager.Character.enableCorrectHandSize = true;
#else
        Singleton<Manager.Character>.Instance.enableCorrectArmSize = true; Singleton<Manager.Character>.Instance.enableCorrectHandSize = true;
#endif
    }

    private static string MakerLimbFlags() {
#if KKS
        return "enableCorrectArmSize\t" + Manager.Character.enableCorrectArmSize + "\nenableCorrectHandSize\t" + Manager.Character.enableCorrectHandSize + "\n";
#else
        return "enableCorrectArmSize\t" + Singleton<Manager.Character>.Instance.enableCorrectArmSize + "\nenableCorrectHandSize\t" + Singleton<Manager.Character>.Instance.enableCorrectHandSize + "\n";
#endif
    }

    private static string R(float v) { return v.ToString("R", CultureInfo.InvariantCulture); }
    // Texture2D.isReadable is not in KK's Unity; GetPixel throws on a texture without CPU data.
    private static bool IsReadable(Texture2D t) { try { t.GetPixel(0, 0); return true; } catch (UnityException) { return false; } }
    private static string V(Vector3 v) { return R(v.x) + "," + R(v.y) + "," + R(v.z); }
    private static string V4(Vector4 v) { return R(v.x) + "," + R(v.y) + "," + R(v.z) + "," + R(v.w); }

    private static Transform FindDeep(Transform root, string name) {
        if (root.name == name) return root;
        for (int i = 0; i < root.childCount; i++) { Transform f = FindDeep(root.GetChild(i), name); if (f != null) return f; }
        return null;
    }

    private static string PathOf(Transform t) {
        var names = new List<string>();
        for (; t != null; t = t.parent) names.Add(t.name);
        names.Reverse();
        return string.Join("/", names.ToArray());
    }

    private static void WriteParts(ChaControl cha, string output) {
        using (var w = new StreamWriter(output + ".parts.tsv")) {
            w.WriteLine("path\tmesh\tvertices\tenabled\tactive\tmaterials");
            foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) {
                var skin = r as SkinnedMeshRenderer; var filter = r.GetComponent<MeshFilter>();
                var mesh = skin != null ? skin.sharedMesh : filter != null ? filter.sharedMesh : null;
                var mats = new List<string>();
                foreach (Material m in r.sharedMaterials) mats.Add(m == null ? "null" : m.name + "|" + (m.shader == null ? "" : m.shader.name));
                w.WriteLine(PathOf(r.transform) + "\t" + (mesh == null ? "" : mesh.name) + "\t" + (mesh == null ? 0 : mesh.vertexCount) + "\t" +
                    r.enabled + "\t" + r.gameObject.activeInHierarchy + "\t" + string.Join(";", mats.ToArray()));
            }
        }
    }

    // OK_KK_RENDER_MATRIX=1: <prefix>.rmatrix.tsv, one row per renderer under the character whose first material's shader
    // name starts with "KKUTS" (active or not): the renderer's localToWorldMatrix (what Unity documents as the drawn
    // object-to-world), its transform's, and for a SkinnedMeshRenderer the rootBone's, each as 16 values in row-major
    // order (m00 m01 m02 m03 m10 ...). asym = max |Rn - Rn^T| over the 3x3 with its columns normalised: the KKUTS
    // ForwardBase VS (pass 2, blob 4) writes o3..o6 through the transposed object matrix and o9..o12 through the matrix
    // itself (2026-12-08, ERROR_LOG 264-48), so the two frames agree only when asym is 0 and, for o3, the translation is 0.
    // A renderer with no rootBone prints "none", never an identity.
    private static string M(Matrix4x4 m) {
        var v = new List<string>();
        for (int r = 0; r < 4; r++) for (int c = 0; c < 4; c++) v.Add(R(m[r, c]));
        return string.Join(" ", v.ToArray());
    }
    private static float Asym(Matrix4x4 m) {
        var col = new Vector3[3];
        for (int c = 0; c < 3; c++) { col[c] = new Vector3(m[0, c], m[1, c], m[2, c]); float l = col[c].magnitude; if (l > 0) col[c] /= l; }
        float worst = 0;
        for (int r = 0; r < 3; r++) for (int c = 0; c < 3; c++) worst = Mathf.Max(worst, Mathf.Abs(col[c][r] - col[r][c]));
        return worst;
    }
    private static void WriteRenderMatrices(ChaControl cha, string output) {
        using (var w = new StreamWriter(output + ".rmatrix.tsv")) {
            w.WriteLine("path\tkind\tshader\tactive\troot_bone\tasym_renderer\tasym_root\trenderer_l2w\ttransform_l2w\troot_l2w");
            int rows = 0;
            foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) {
                Material m = r.sharedMaterial;
                string shader = m == null || m.shader == null ? "" : m.shader.name;
                if (!shader.StartsWith("KKUTS")) continue;
                var skin = r as SkinnedMeshRenderer;
                Transform root = skin != null ? skin.rootBone : null;
                w.WriteLine(PathOf(r.transform) + "\t" + (skin != null ? "skinned" : "mesh") + "\t" + shader + "\t" + r.gameObject.activeInHierarchy + "\t" +
                    (root == null ? "none" : PathOf(root)) + "\t" + R(Asym(r.localToWorldMatrix)) + "\t" + (root == null ? "none" : R(Asym(root.localToWorldMatrix))) + "\t" +
                    M(r.localToWorldMatrix) + "\t" + M(r.transform.localToWorldMatrix) + "\t" + (root == null ? "none" : M(root.localToWorldMatrix)));
                rows++;
            }
            w.WriteLine("rows\t" + rows);
        }
    }

    // OK_KK_MESH_DUMP=<name,name>: <prefix>.mesh-<name>.tsv for each renderer of that name, every vertex of its sharedMesh as
    // the original holds it (vertices, normals, tangents, mesh space), so ok-extract's decode of the same bundle
    // (OK_TBN_FULL) can be compared value by value, paired by position (ERROR_LOG 264-60). The header row says whether
    // the mesh is readable and how long each array is; an unreadable mesh or a short array is a header, never zeros.
    private static void WriteMeshDump(ChaControl cha, string output, string names) {
        var wanted = new HashSet<string>(names.Split(','));
        int written = 0;
        foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) {
            if (!wanted.Contains(r.name)) continue;
            var skin = r as SkinnedMeshRenderer; var filter = r.GetComponent<MeshFilter>();
            var mesh = skin != null ? skin.sharedMesh : filter != null ? filter.sharedMesh : null;
            using (var w = new StreamWriter(output + ".mesh-" + r.name + (written > 0 ? "-" + written : "") + ".tsv")) {
                if (mesh == null) { w.WriteLine("# path=" + PathOf(r.transform) + " mesh=none"); written++; continue; }
                Vector3[] p = mesh.isReadable ? mesh.vertices : new Vector3[0];
                Vector3[] n = mesh.isReadable ? mesh.normals : new Vector3[0];
                Vector4[] t = mesh.isReadable ? mesh.tangents : new Vector4[0];
                w.WriteLine("# path=" + PathOf(r.transform) + " mesh=" + mesh.name + " readable=" + mesh.isReadable + " vertexCount=" + mesh.vertexCount +
                    " vertices=" + p.Length + " normals=" + n.Length + " tangents=" + t.Length + " active=" + r.gameObject.activeInHierarchy);
                w.WriteLine("i\tpx\tpy\tpz\tnx\tny\tnz\ttx\tty\ttz\ttw");
                for (int i = 0; i < p.Length; i++) {
                    string nn = i < n.Length ? R(n[i].x) + "\t" + R(n[i].y) + "\t" + R(n[i].z) : "nan\tnan\tnan";
                    string tt = i < t.Length ? R(t[i].x) + "\t" + R(t[i].y) + "\t" + R(t[i].z) + "\t" + R(t[i].w) : "nan\tnan\tnan\tnan";
                    w.WriteLine(i + "\t" + R(p[i].x) + "\t" + R(p[i].y) + "\t" + R(p[i].z) + "\t" + nn + "\t" + tt);
                }
            }
            // The other per-vertex inputs the pixel program reads (uv0..3, vertex colour), same rows (264-68): a sibling
            // file so the position/normal/tangent file keeps its columns. Short or absent arrays say so in the header.
            if (mesh != null) using (var w = new StreamWriter(output + ".meshuv-" + r.name + (written > 0 ? "-" + written : "") + ".tsv")) {
                Vector3[] p = mesh.isReadable ? mesh.vertices : new Vector3[0];
                Vector2[] u0 = mesh.isReadable ? mesh.uv : new Vector2[0], u1 = mesh.isReadable ? mesh.uv2 : new Vector2[0];
                Vector2[] u2 = mesh.isReadable ? mesh.uv3 : new Vector2[0], u3 = mesh.isReadable ? mesh.uv4 : new Vector2[0];
                Color32[] c = mesh.isReadable ? mesh.colors32 : new Color32[0];
                w.WriteLine("# mesh=" + mesh.name + " readable=" + mesh.isReadable + " vertices=" + p.Length + " uv=" + u0.Length + " uv2=" + u1.Length +
                    " uv3=" + u2.Length + " uv4=" + u3.Length + " colors32=" + c.Length);
                w.WriteLine("i\tpx\tpy\tpz\tu0\tv0\tu1\tv1\tu2\tv2\tu3\tv3\tcr\tcg\tcb\tca");
                Func<Vector2[], int, string> uv = (a, i) => i < a.Length ? R(a[i].x) + "\t" + R(a[i].y) : "nan\tnan";
                for (int i = 0; i < p.Length; i++) {
                    string cc = i < c.Length ? c[i].r + "\t" + c[i].g + "\t" + c[i].b + "\t" + c[i].a : "nan\tnan\tnan\tnan";
                    w.WriteLine(i + "\t" + R(p[i].x) + "\t" + R(p[i].y) + "\t" + R(p[i].z) + "\t" + uv(u0, i) + "\t" + uv(u1, i) + "\t" + uv(u2, i) + "\t" + uv(u3, i) + "\t" + cc);
                }
            }
            // 264-228: the original's delivered side. blendshapes-<name>.tsv = every blend shape's name and the weight the
            // live game holds right now (the eye-open clamp, ChaControl.cs:7440, is expected to leave 92 on the eye shapes);
            // bakedmesh-<name>.tsv = BakeMesh (blend shapes + skinning) in the renderer's space, same rows and order as
            // mesh-<name>.tsv, with the renderer's transform in the header so it can be put into world units.
            if (skin != null && mesh != null) {
                using (var w = new StreamWriter(output + ".blendshapes-" + r.name + (written > 0 ? "-" + written : "") + ".tsv")) {
                    w.WriteLine("# mesh=" + mesh.name + " blendShapeCount=" + mesh.blendShapeCount);
                    w.WriteLine("index\tname\tweight\tframes");
                    for (int b = 0; b < mesh.blendShapeCount; b++)
                        w.WriteLine(b + "\t" + mesh.GetBlendShapeName(b) + "\t" + R(skin.GetBlendShapeWeight(b)) + "\t" + mesh.GetBlendShapeFrameCount(b));
                }
                var baked = new Mesh(); skin.BakeMesh(baked);
                Vector3[] bp = baked.vertices;
                Transform tr = r.transform;
                using (var w = new StreamWriter(output + ".bakedmesh-" + r.name + (written > 0 ? "-" + written : "") + ".tsv")) {
                    w.WriteLine("# mesh=" + mesh.name + " baked_vertices=" + bp.Length + " shared_vertices=" + mesh.vertexCount +
                        " pos=" + R(tr.position.x) + "," + R(tr.position.y) + "," + R(tr.position.z) +
                        " rot=" + R(tr.rotation.x) + "," + R(tr.rotation.y) + "," + R(tr.rotation.z) + "," + R(tr.rotation.w) +
                        " lossyScale=" + R(tr.lossyScale.x) + "," + R(tr.lossyScale.y) + "," + R(tr.lossyScale.z));
                    w.WriteLine("i\tbx\tby\tbz\twx\twy\twz");
                    for (int i = 0; i < bp.Length; i++) {
                        Vector3 wp = tr.position + tr.rotation * bp[i]; // ASSUMES BakeMesh already carries the lossy scale (check against bx*lossyScale before using w*)
                        w.WriteLine(i + "\t" + R(bp[i].x) + "\t" + R(bp[i].y) + "\t" + R(bp[i].z) + "\t" + R(wp.x) + "\t" + R(wp.y) + "\t" + R(wp.z));
                    }
                }
                UnityEngine.Object.Destroy(baked);
            }
            written++;
        }
        File.WriteAllText(output + ".mesh-dump.txt", "wanted\t" + names + "\nwritten\t" + written + "\n");
    }

    // OK_KK_BONES=1: <prefix>.bones.tsv, the arm chain and a few landmarks as the shot sees them (same pose, same frame),
    // to split "the arm is 5.5 % short" (2026-12-04, 11/12 cards) into upper arm / forearm / hand against the reader's
    // reader_call measure. World position in Unity metres, then local position, local scale and lossy scale. A bone
    // that is not found prints "missing", never a zero.
    private static readonly string[] BoneNames = {
        "cf_j_root", "cf_n_height", "cf_j_hips", "cf_j_spine01", "cf_j_neck", "cf_j_head",
        "cf_d_shoulder_L", "cf_d_shoulder_R", "cf_j_shoulder_L", "cf_j_shoulder_R",
        "cf_j_arm00_L", "cf_j_arm00_R", "cf_s_arm01_L", "cf_s_arm01_R", "cf_j_forearm01_L", "cf_j_forearm01_R",
        "cf_s_forearm01_L", "cf_s_forearm01_R", "cf_j_hand_L", "cf_j_hand_R", "cf_s_wrist_L", "cf_s_wrist_R",
        "cf_j_middle03_L", "cf_j_middle03_R", "cf_j_foot_L", "cf_j_foot_R", "cf_j_toes_L", "cf_j_toes_R" };
    private static void WriteBones(ChaControl cha, string output) {
        var found = new Dictionary<string, Transform>();
        foreach (Transform t in cha.GetComponentsInChildren<Transform>(true))
            if (!found.ContainsKey(t.name)) found[t.name] = t;
        using (var w = new StreamWriter(output + ".bones.tsv")) {
            w.WriteLine("bone\tworld\tlocal_position\tlocal_scale\tlossy_scale\tpath");
            foreach (string n in BoneNames) {
                Transform t;
                if (!found.TryGetValue(n, out t)) { w.WriteLine(n + "\tmissing"); continue; }
                w.WriteLine(n + "\t" + V(t.position) + "\t" + V(t.localPosition) + "\t" + V(t.localScale) + "\t" + V(t.lossyScale) + "\t" + PathOf(t));
            }
        }
    }

    // OK_KK_TEX_INFO=1: what the sampler will see for the body's normal maps, read at run time (2026-12-04, A line's
    // question: MaterialEditor hands over a RenderTexture -- is it sRGB, and do _NormalMap and _NormalMapForMatCap share one
    // object). Every line that cannot be read prints the exception, never a default. Unity 5.6 has no
    // Shader.GetPropertyCount, so the properties are named.
    // Texture properties only. `_MatCap` is a float switch in KKUTS (the matcap texture is `_MatCap_Sampler`): asking
    // GetTexture for it returned null and was misread as "no matcap texture" (2026-12-04), so floats are read apart.
    private static readonly string[] TexProps = { "_MainTex", "_NormalMap", "_NormalMapForMatCap", "_NormalMapDetail", "_MatCap_Sampler", "_Set_MatcapMask", "_DetailMask" };
    private static readonly string[] FloatProps = { "_MatCap", "_Is_NormalMapForMatCap", "_BumpScaleMatcap", "_BlurLevelMatcap", "_Is_BlendAddToMatCap", "_Is_LightColor_MatCap", "_Tweak_MatcapMaskLevel", "_Inverse_MatcapMask", "_Rotate_MatCapUV" };
    // _NormalMap and _NormalMapForMatCap too: the original's MaterialEditor converts only {NormalMap, NormalMapDetail,
    // BumpMap} (A line, MaterialEditorPlugin.cs:228-230), so the two maps built from one payload should differ in content.
    // _MainTex (2048簡, known different content) sits between the two normal maps: the positive control that a
    // same-size dump right after another one reads its own texture.
    private static readonly string[] DumpProps = { "_MatCap_Sampler", "_Set_MatcapMask", "_NormalMap", "_MainTex", "_NormalMapForMatCap", "_NormalMap" };
    // OK_KK_DUMP_EXTRA=<prop>,<prop>: more texture properties dumped after the fixed list (run_kk_card_shot.lua
    // --dump-props), e.g. _NormalMapDetail (2026-12-08: c08's body holds an 8x8 cf_body_00_n there and whether it is a
    // flat normal decides if we miss a layer). Each dump also gets a dumpstats line, so "flat" is a reading, not a look.
    private static string[] DumpList() {
        string extra = Environment.GetEnvironmentVariable("OK_KK_DUMP_EXTRA");
        if (string.IsNullOrEmpty(extra)) return DumpProps;
        var list = new List<string>(DumpProps);
        foreach (string p in extra.Split(',')) { string q = p.Trim(); if (q.Length > 0) list.Add(q); }
        return list.ToArray();
    }
    // OK_KK_TEX_PROPS=<prop>,<prop>: the texture properties the "tex" lines read, instead of the fixed seven
    // (run_kk_card_shot.lua --tex-props). 2026-12-08: a recipe's full slot table (KKUTSItemBindings.inl, 26 slots) is
    // what closes a per-slot comparison; the fixed seven left 19 slots unread.
    private static string[] EnvList(string name, string[] fallback) {
        string v = Environment.GetEnvironmentVariable(name);
        if (string.IsNullOrEmpty(v)) return fallback;
        var list = new List<string>();
        foreach (string p in v.Split(',')) { string q = p.Trim(); if (q.Length > 0) list.Add(q); }
        return list.ToArray();
    }
    // OK_KK_UNIFORMS=<name>,<name>: one "uniform" line per name with the value as a Vector4 (GetVector covers float,
    // range, color and vector properties). A name the material does not have is read as a shader global and marked
    // so; a name neither holds prints the global's value with src=global (Unity returns zero for an unset global, so
    // the line says which source it came from rather than guessing). Colors are the material's stored (gamma) values:
    // in Linear space the shader receives them linearised, so a comparison applies that conversion, not this line.
    private static void WriteUniforms(StreamWriter w, int m, Material mat) {
        string[] names = EnvList("OK_KK_UNIFORMS", null);
        if (names == null) return;
        w.WriteLine("uniforms\t" + m + "\tcount=" + names.Length);
        foreach (string u in names) {
            try {
                if (mat.HasProperty(u)) {
                    // Unity keeps float and vector/color properties in separate tables: GetVector on a Float/Range
                    // property answers 0,0,0,0 without any error (2026-12-08: every float of c06's body read 0 that
                    // way, _Cutoff and _alpha_a included). So print GetFloat too; the reader picks the column by kind.
                    Vector4 v = mat.GetVector(u);
                    float f = mat.GetFloat(u);
                    w.WriteLine("uniform\t" + m + "\t" + u + "\tsrc=material\t" + R(v.x) + "," + R(v.y) + "," + R(v.z) + "," + R(v.w) + "\tfloat=" + R(f));
                } else {
                    // Globals have the same float/vector table split as material properties: GetGlobalVector on a float
                    // global (_linewidthG) answers 0,0,0,0. So print GetGlobalFloat too (2026-12-08, ledger 264-28).
                    Vector4 v = Shader.GetGlobalVector(u);
                    float f = Shader.GetGlobalFloat(u);
                    w.WriteLine("uniform\t" + m + "\t" + u + "\tsrc=global\t" + R(v.x) + "," + R(v.y) + "," + R(v.z) + "," + R(v.w) + "\tfloat=" + R(f));
                }
            } catch (Exception e) { w.WriteLine("uniform\t" + m + "\t" + u + "\tERROR " + e.GetType().Name + ": " + e.Message); }
        }
        try { w.WriteLine("keywords\t" + m + "\t" + string.Join(" ", mat.shaderKeywords ?? new string[0])); }
        catch (Exception e) { w.WriteLine("keywords\t" + m + "\tERROR " + e.GetType().Name + ": " + e.Message); }
        // The material's shader passes (264-93): a keyword such as _OUTLINE_ON on the material does not say the shader
        // has a pass that uses it. passCount always; the names through Material.GetPassName when this Unity has it
        // (reflection, so an older runtime prints names=unavailable instead of failing to load the plugin).
        try {
            var sb = new System.Text.StringBuilder();
            var getName = typeof(Material).GetMethod("GetPassName", new[] { typeof(int) });
            for (int i = 0; i < mat.passCount; i++) {
                if (i > 0) sb.Append(' ');
                sb.Append(getName != null ? (string)getName.Invoke(mat, new object[] { i }) : "?");
            }
            w.WriteLine("passes\t" + m + "\tshader=" + (mat.shader != null ? mat.shader.name : "null") + "\tcount=" + mat.passCount +
                "\tnames=" + (getName != null ? sb.ToString() : "unavailable"));
        } catch (Exception e) { w.WriteLine("passes\t" + m + "\tERROR " + e.GetType().Name + ": " + e.Message); }
    }
    // Which ForwardBase variant the body can draw with depends on whether the main directional light casts shadows
    // (SHADOWS_SCREEN): the quality level's shadow setting and every directional light's own shadows.
    private static void WriteShadowState(StreamWriter w) {
        try { w.WriteLine("quality\tshadows=" + QualitySettings.shadows + "\tshadowDistance=" + R(QualitySettings.shadowDistance) + "\tlevel=" + QualitySettings.GetQualityLevel() +
            "\tanisotropicFiltering=" + QualitySettings.anisotropicFiltering + "\tmasterTextureLimit=" + QualitySettings.masterTextureLimit); }
        catch (Exception e) { w.WriteLine("quality\tERROR " + e.GetType().Name + ": " + e.Message); }
        try {
            foreach (var l in UnityEngine.Object.FindObjectsOfType<Light>())
                w.WriteLine("light\t" + PathOf(l.transform) + "\ttype=" + l.type + "\tenabled=" + (l.enabled && l.gameObject.activeInHierarchy) + "\tshadows=" + l.shadows + "\tstrength=" + R(l.shadowStrength) + "\tcullingMask=" + l.cullingMask);
        } catch (Exception e) { w.WriteLine("light\tERROR " + e.GetType().Name + ": " + e.Message); }
    }
    // OK_KK_TEXINFO_FACE=1: the same lines for the face renderer (ChaInfo.rendFace, KK `ChaInfo.cs:122`) in
    // <tag>.texinfo_face.tsv, the body's file unchanged. 2026-12-08: whether the reference's face `_DetailMask` is an sRGB
    // texture decides if our face ME mask flag (srgb=1) is right; the body's answer cannot stand in for the face's.
    // OK_KK_TEX_RENDERERS=<name>,<name> (2026-12-11): the same lines for any renderer of the character found by its
    // GameObject name (inactive ones included), in <tag>.texinfo_<name>.tsv with dumps as <tag>.<name>.tex*.png. Face
    // and body have their own ChaInfo fields; the brow, eyeline and kage do not, and each new material question used
    // to need a probe change.
    private static void WriteTexInfo(ChaControl cha, string output) {
        WriteTexInfoFor(cha, output, output + ".texinfo.tsv", "rendBody", "", () => cha.rendBody);
        if (Environment.GetEnvironmentVariable("OK_KK_TEXINFO_FACE") == "1") WriteTexInfoFor(cha, output, output + ".texinfo_face.tsv", "rendFace", ".face", () => cha.rendFace);
        foreach (string name in EnvList("OK_KK_TEX_RENDERERS", new string[0])) {
            string n = name;
            WriteTexInfoFor(cha, output, output + ".texinfo_" + n + ".tsv", n, "." + n, () => {
                foreach (var r in cha.GetComponentsInChildren<Renderer>(true)) if (r.gameObject.name == n) return r;
                return null;
            });
        }
    }
    private static void WriteTexInfoFor(ChaControl cha, string output, string file, string label, string dumpTag, Func<Renderer> find) {
        using (var w = new StreamWriter(file)) {
            if (Environment.GetEnvironmentVariable("OK_KK_UNIFORMS") != null) WriteShadowState(w);
            w.WriteLine("colorSpace\t" + QualitySettings.activeColorSpace);
            Renderer body = null;
            try { body = find(); } catch (Exception e) { w.WriteLine(label + "\tERROR " + e.GetType().Name + ": " + e.Message); }
            if (body == null) { w.WriteLine(label + "\tnull"); }
            else {
                var mats = body.sharedMaterials;
                w.WriteLine(label + "\t" + PathOf(body.transform) + "\tmaterials=" + mats.Length);
                for (int m = 0; m < mats.Length; m++) {
                    var mat = mats[m];
                    if (mat == null) { w.WriteLine("material\t" + m + "\tnull"); continue; }
                    w.WriteLine("material\t" + m + "\t" + mat.name + "\t" + (mat.shader == null ? "" : mat.shader.name));
                    WriteUniforms(w, m, mat);
                    foreach (string p in EnvList("OK_KK_TEX_PROPS", TexProps)) {
                        string info;
                        try { info = mat.HasProperty(p) ? TexInfo(mat.GetTexture(p)) : "no-property"; }
                        catch (Exception e) { info = "ERROR " + e.GetType().Name + ": " + e.Message; }
                        w.WriteLine("tex\t" + m + "\t" + p + "\t" + info);
                    }
                    foreach (string p in FloatProps) {
                        string v;
                        try { v = mat.HasProperty(p) ? R(mat.GetFloat(p)) : "no-property"; }
                        catch (Exception e) { v = "ERROR " + e.GetType().Name + ": " + e.Message; }
                        w.WriteLine("float\t" + m + "\t" + p + "\t" + v);
                    }
                    try { w.WriteLine("color\t" + m + "\t_MatCapColor\t" + (mat.HasProperty("_MatCapColor") ? mat.GetColor("_MatCapColor").ToString("R") : "no-property")); }
                    catch (Exception e) { w.WriteLine("color\t" + m + "\t_MatCapColor\tERROR " + e.GetType().Name + ": " + e.Message); }
                    // The matcap texture's content as the sampler reads it (sRGB-decoded into a linear target, then
                    // written as stored bytes of an sRGB PNG): to compare with the texture we bind.
                    foreach (string p in DumpList()) {
                        try {
                            Texture t = mat.HasProperty(p) ? mat.GetTexture(p) : null;
                            if (t == null) { w.WriteLine("dump\t" + m + "\t" + p + "\tnull"); continue; }
                            string png = output + dumpTag + ".tex" + m + p + ".png";
                            var rt = RenderTexture.GetTemporary(t.width, t.height, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
                            var prev = RenderTexture.active;
                            // GetTemporary hands back the RT the previous same-size dump used: clear it to magenta
                            // first, so a Blit that drew nothing reads back magenta, not the previous texture.
                            RenderTexture.active = rt; GL.Clear(true, true, new Color(1f, 0f, 1f, 1f));
                            Graphics.Blit(t, rt);
                            RenderTexture.active = rt;
                            var read = new Texture2D(t.width, t.height, TextureFormat.RGBA32, false);
                            read.ReadPixels(new Rect(0, 0, t.width, t.height), 0, 0); read.Apply();
                            RenderTexture.active = prev; RenderTexture.ReleaseTemporary(rt);
                            byte[] px = read.GetRawTextureData();
                            ulong h = 14695981039346656037UL; int magenta = 0;
                            for (int i = 0; i < px.Length; i++) { h ^= px[i]; unchecked { h *= 1099511628211UL; } }
                            for (int i = 0; i + 3 < px.Length; i += 4) if (px[i] == 255 && px[i + 1] == 0 && px[i + 2] == 255) magenta++;
                            File.WriteAllBytes(png, read.EncodeToPNG()); UnityEngine.Object.Destroy(read);
                            w.WriteLine("dump\t" + m + "\t" + p + "\t" + png + "\tid=" + t.GetInstanceID() + "\tpixfnv=" + h.ToString("x16") + "\tmagenta_px=" + magenta + "/" + (px.Length / 4));
                            // Per channel (RGBA, the stored bytes as read back): min / max / mean, with the pixel count.
                            int n = px.Length / 4; var mn = new int[] { 255, 255, 255, 255 }; var mx = new int[4]; var sum = new long[4];
                            for (int i = 0; i + 3 < px.Length; i += 4) for (int c = 0; c < 4; c++) { int v = px[i + c]; if (v < mn[c]) mn[c] = v; if (v > mx[c]) mx[c] = v; sum[c] += v; }
                            var sb = new System.Text.StringBuilder("dumpstats\t" + m + "\t" + p + "\t" + t.width + "x" + t.height + "\tpx=" + n);
                            string[] ch = { "R", "G", "B", "A" };
                            for (int c = 0; c < 4; c++) sb.Append("\t" + ch[c] + "=" + mn[c] + ".." + mx[c] + " mean " + (n > 0 ? (sum[c] / (double)n).ToString("0.00") : "-"));
                            w.WriteLine(sb.ToString());
                        } catch (Exception e) { w.WriteLine("dump\t" + m + "\t" + p + "\tERROR " + e.GetType().Name + ": " + e.Message); }
                    }
                    try {
                        Texture a = mat.HasProperty("_NormalMap") ? mat.GetTexture("_NormalMap") : null;
                        Texture b = mat.HasProperty("_NormalMapForMatCap") ? mat.GetTexture("_NormalMapForMatCap") : null;
                        w.WriteLine("sameObject\t" + m + "\t" + (a == null || b == null ? "n/a (a=" + (a == null ? "null" : "set") + " b=" + (b == null ? "null" : "set") + ")" : (a.GetInstanceID() == b.GetInstanceID()).ToString()));
                    } catch (Exception e) { w.WriteLine("sameObject\t" + m + "\tERROR " + e.GetType().Name + ": " + e.Message); }
                }
            }
        }
    }
    // OK_KK_FACE_CREATE=1: <prefix>.facecreate.tsv, the face compose's inputs (Koikano/create_skinface, ChaControl
    // .CreateFaceTexture, ChaControl.cs:3572-3770 (KK CharaStudio)): _Color (skinMainColor) and _Color2 (skinSubColor)
    // from the live matCreate, read with GetColor and GetVector (the getter is a column), the card's own values beside
    // them; and the two textures it samples (_ColorMask, texMain), dumped the KKCardShot way (Blit into an sRGB RT, so
    // sampled = srgb_decode(stored)). CreateFaceTexture can release its inputs right after the build
    // (releaseCustomInputTexture -> ReleaseFaceCustomTexture, :3765-3767), so a texture that is no longer bound is loaded
    // again through the same list keys and _low rule the build used (:3586-3603, :3625-3642), and the line says
    // src=live or src=reloaded.
    private static void WriteFaceCreate(ChaControl cha, string output) {
        using (var w = new StreamWriter(output + ".facecreate.tsv")) {
            var flags = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic;
            var create = cha.customTexCtrlFace;
            if (create == null) { w.WriteLine("create\tnull"); return; }
            var mat = (Material)typeof(CustomTextureCreate).GetField("matCreate", flags).GetValue(create);
            var main = (Texture)typeof(CustomTextureCreate).GetField("texMain", flags).GetValue(create);
            w.WriteLine("shader\t" + (mat == null ? "null" : mat.shader.name) + "\tbase=" + create.baseW + "x" + create.baseH + "\thiPoly=" + cha.hiPoly + "\tsex=" + cha.sex + "\texType=" + cha.exType + "\treleaseInput=" + cha.releaseCustomInputTexture);
            if (mat == null) return;
            foreach (string p in new[] { "_Color", "_Color2" }) {
                Color c = mat.GetColor(p); Vector4 v = mat.GetVector(p);
                w.WriteLine("color\t" + p + "\tgetter=GetColor\t" + R(c.r) + "," + R(c.g) + "," + R(c.b) + "," + R(c.a) + "\tgetter=GetVector\t" + R(v.x) + "," + R(v.y) + "," + R(v.z) + "," + R(v.w));
            }
            Color sm = cha.fileBody.skinMainColor, ss = cha.fileBody.skinSubColor;
            w.WriteLine("card\tskinMainColor\t" + R(sm.r) + "," + R(sm.g) + "," + R(sm.b) + "," + R(sm.a));
            w.WriteLine("card\tskinSubColor\t" + R(ss.r) + "," + R(ss.g) + "," + R(ss.b) + "," + R(ss.a));
            ListInfoBase info = null;
            try { var comp = cha.objHead == null ? null : cha.objHead.GetComponent<ListInfoComponent>(); info = comp == null ? null : comp.data; } catch (Exception) { }
            if (cha.sex == 0 && cha.exType == 1) { try { info = cha.lstCtrl.GetListInfo(ChaListDefine.CategoryNo.ex_bo_head, 0); } catch (Exception) { } }
            Func<ChaListDefine.KeyType, ChaListDefine.KeyType, Texture> reload = (abKey, texKey) => {
                if (info == null) return null;
                string ab = info.GetInfo(abKey), name = info.GetInfo(texKey), man = info.GetInfo(ChaListDefine.KeyType.MainManifest);
                if ("0" != name && !cha.hiPoly) name += "_low";
                w.WriteLine("reload\t" + texKey + "\tab=" + ab + "\tname=" + name + "\tmanifest=" + man);
                return CommonLib.LoadAsset<Texture2D>(ab, name, false, man);
            };
            Texture mask = mat.GetTexture("_ColorMask");
            string maskSrc = "live";
            if (mask == null) { mask = reload(ChaListDefine.KeyType.ColorMaskAB, ChaListDefine.KeyType.ColorMaskTex); maskSrc = "reloaded"; }
            string mainSrc = "live";
            if (main == null) { main = reload(ChaListDefine.KeyType.MainTexAB, ChaListDefine.KeyType.MainTex); mainSrc = "reloaded"; }
            foreach (var e in new[] { new KeyValuePair<string, Texture>("_ColorMask", mask), new KeyValuePair<string, Texture>("texMain", main) }) {
                string src = e.Key == "_ColorMask" ? maskSrc : mainSrc;
                Texture t = e.Value;
                if (t == null) { w.WriteLine("dump\t" + e.Key + "\tsrc=" + src + "\tnull"); continue; }
                w.WriteLine("tex\t" + e.Key + "\tsrc=" + src + "\t" + TexInfo(t) + "\tst=" + (e.Key == "_ColorMask" ? (mat.GetTextureScale("_ColorMask").ToString("R") + mat.GetTextureOffset("_ColorMask").ToString("R")) : "-"));
                string png = output + ".facecreate" + e.Key + ".png";
                var rt = RenderTexture.GetTemporary(t.width, t.height, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
                var prev = RenderTexture.active;
                RenderTexture.active = rt; GL.Clear(true, true, new Color(1f, 0f, 1f, 1f));
                Graphics.Blit(t, rt);
                RenderTexture.active = rt;
                var read = new Texture2D(t.width, t.height, TextureFormat.RGBA32, false);
                read.ReadPixels(new Rect(0, 0, t.width, t.height), 0, 0); read.Apply();
                RenderTexture.active = prev; RenderTexture.ReleaseTemporary(rt);
                byte[] px = read.GetRawTextureData();
                ulong h = 14695981039346656037UL; int magenta = 0;
                for (int i = 0; i < px.Length; i++) { h ^= px[i]; unchecked { h *= 1099511628211UL; } }
                for (int i = 0; i + 3 < px.Length; i += 4) if (px[i] == 255 && px[i + 1] == 0 && px[i + 2] == 255) magenta++;
                File.WriteAllBytes(png, read.EncodeToPNG()); UnityEngine.Object.Destroy(read);
                w.WriteLine("dump\t" + e.Key + "\tsrc=" + src + "\t" + png + "\tpixfnv=" + h.ToString("x16") + "\tmagenta_px=" + magenta + "/" + (px.Length / 4));
            }
        }
    }

    private static string TexInfo(Texture tex) {
        if (tex == null) return "null";
        string s = tex.name + "\ttype=" + tex.GetType().Name + "\tid=" + tex.GetInstanceID() + "\tsize=" + tex.width + "x" + tex.height;
        var rt = tex as RenderTexture;
        if (rt != null) s += "\trt_sRGB=" + rt.sRGB + "\trt_format=" + rt.format + "\trt_mips=" + rt.useMipMap;
        var t2 = tex as Texture2D;
        if (t2 != null) s += "\tt2d_format=" + t2.format + "\tt2d_mips=" + t2.mipmapCount;
        // The sampler state Unity draws this texture with, and every texture whose sampler register it owns (a KKUTS slot
        // with no sampler of its own borrows the owner's: ERROR_LOG 264-50). Unity 5.6 has one wrapMode for both axes.
        s += "\tfilter=" + tex.filterMode + "\twrap=" + tex.wrapMode + "\taniso=" + tex.anisoLevel + "\tmipbias=" + R(tex.mipMapBias);
        return s;
    }

    // What the loaded character is wearing, as the game sees it: per clothes slot the part id in the current outfit
    // (nowCoordinate) and in the card's own outfit 0, clothesState, and whether objClothes holds an object; hair ids;
    // accessory type/id and showAccessory. Tells "the card has no clothes" from "the game did not build them".
    private static void WriteCoord(ChaControl cha, string output) {
        using (var w = new StreamWriter(output + ".coord.tsv")) {
            var st = cha.fileStatus;
            w.WriteLine("coordinateType\t" + st.coordinateType + "\tcoordinates\t" + cha.chaFile.coordinate.Length);
            var now = cha.nowCoordinate; var card0 = cha.chaFile.coordinate[0];
            for (int i = 0; i < now.clothes.parts.Length; i++) {
                GameObject o = i < cha.objClothes.Length ? cha.objClothes[i] : null;
                w.WriteLine("clothes\t" + i + "\tnow=" + now.clothes.parts[i].id + "\tcard0=" + card0.clothes.parts[i].id +
                    "\tstate=" + (i < st.clothesState.Length ? st.clothesState[i].ToString() : "-") +
                    "\tobj=" + (o == null ? "null" : o.name + (o.activeInHierarchy ? ":active" : ":inactive")));
            }
            var hair = cha.fileHair.parts;
            for (int i = 0; i < hair.Length; i++) {
                GameObject o = i < cha.objHair.Length ? cha.objHair[i] : null;
                w.WriteLine("hair\t" + i + "\tid=" + hair[i].id + "\tobj=" + (o == null ? "null" : o.name));
            }
            for (int i = 0; i < now.accessory.parts.Length; i++) {
                var a = now.accessory.parts[i];
                if (a.type == 120 && a.id == 0) continue;
                GameObject o = i < cha.objAccessory.Length ? cha.objAccessory[i] : null;
                w.WriteLine("accessory\t" + i + "\ttype=" + a.type + "\tid=" + a.id + "\tshow=" + (i < st.showAccessory.Length && st.showAccessory[i]) +
                    "\tobj=" + (o == null ? "null" : o.name));
            }
        }
    }

    // Studio.cameraLightCtrl.lightChara (private LightCalc: public light, transRoot). Every step that cannot be read prints
    // what failed, never a default.
    private static string CharaLightInfo() {
        try {
            var ctrl = Singleton<Studio.Studio>.Instance.cameraLightCtrl;
            if (ctrl == null) return "FAILED no cameraLightCtrl";
            var field = typeof(Studio.CameraLightCtrl).GetField("lightChara", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);
            if (field == null) return "FAILED no lightChara field";
            object calc = field.GetValue(ctrl);
            if (calc == null) return "FAILED lightChara null";
            var light = calc.GetType().GetField("light").GetValue(calc) as Light;
            var root = calc.GetType().GetField("transRoot").GetValue(calc) as Transform;
            if (light == null || root == null) return "FAILED light=" + (light != null) + " transRoot=" + (root != null);
            Camera main = Camera.main;
            return "light_path=" + PathOf(light.transform) + "\ttransRoot_path=" + PathOf(root) +
                "\tlight_forward=" + V(light.transform.forward) + "\ttransRoot_local_euler=" + V(root.localEulerAngles) +
                "\tlight_type=" + light.type + "\tintensity=" + R(light.intensity) +
                "\tmain_camera=" + (main == null ? "none" : PathOf(main.transform) + "\tmain_forward=" + V(main.transform.forward)) +
                "\tunder_main_camera=" + (main != null && light.transform.IsChildOf(main.transform));
        } catch (Exception ex) { return "FAILED " + ex.GetType().Name + ": " + ex.Message; }
    }

    // <prefix>.lights.tsv: every Light in the scene (enabled or not) and the ambient settings, as the shot sees them, so
    // the reader can be set to the same light (2026-12-04). Every value is read; a failure prints the exception.
    // OK_KK_SH=1: the ambient SH a character renderer gets. Raw are Unity's own numbers (RenderSettings.ambientProbe and
    // LightProbes.GetInterpolatedProbe at the body, the latter being what a renderer without light probes is given).
    // The packed unity_SHA*/SHB*/SHC rows are a computation, not a reading: each coefficient times the constant of its
    // band (0.282095, -0.325735, 0.325735, -0.325735, 0.273137, -0.273137, 0.078848, -0.273137, 0.136569, as in the
    // render pipelines' SH utility), then SHA = (c3, c1, c2, c0 - c6), SHB = (c4, c5, 3 c6, c7), SHC = (c8 r, g, b, 1).
    private static void WriteSH(ChaControl cha, string output) {
        float[] k = { 0.282095f, -0.325735f, 0.325735f, -0.325735f, 0.273137f, -0.273137f, 0.078848f, -0.273137f, 0.136569f };
        using (var w = new StreamWriter(output + ".sh.tsv")) {
            Action<string, UnityEngine.Rendering.SphericalHarmonicsL2> dump = (name, sh) => {
                for (int c = 0; c < 3; c++) {
                    var raw = new List<string>(); for (int i = 0; i < 9; i++) raw.Add(R(sh[c, i]));
                    w.WriteLine(name + "\traw\t" + "rgb"[c] + "\t" + string.Join(",", raw.ToArray()));
                }
                string[] ch = { "r", "g", "b" };
                for (int c = 0; c < 3; c++) {
                    Func<int, float> n = i => sh[c, i] * k[i];
                    w.WriteLine(name + "\tpacked\tunity_SHA" + ch[c] + "\t" + R(n(3)) + "," + R(n(1)) + "," + R(n(2)) + "," + R(n(0) - n(6)));
                    w.WriteLine(name + "\tpacked\tunity_SHB" + ch[c] + "\t" + R(n(4)) + "," + R(n(5)) + "," + R(3f * n(6)) + "," + R(n(7)));
                }
                w.WriteLine(name + "\tpacked\tunity_SHC\t" + R(sh[0, 8] * k[8]) + "," + R(sh[1, 8] * k[8]) + "," + R(sh[2, 8] * k[8]) + ",1");
            };
            try {
                w.WriteLine("ambient\tmode=" + RenderSettings.ambientMode + "\tintensity=" + R(RenderSettings.ambientIntensity) + "\tlightprobes=" + (LightmapSettings.lightProbes == null ? 0 : LightmapSettings.lightProbes.count));
                dump("ambientProbe", RenderSettings.ambientProbe);
            } catch (Exception ex) { w.WriteLine("ambientProbe\tFAILED " + ex.Message); }
            // A second read at a fixed point with no renderer: with no light probes in the scene the interpolated SH is the
            // scene's ambient whatever the position, so this one does not depend on the character at all and must equal
            // the body read below when both succeed (an exception prints its type, not only its message).
            try {
                UnityEngine.Rendering.SphericalHarmonicsL2 fixedSh;
                LightProbes.GetInterpolatedProbe(new Vector3(0f, 0.9f, 0f), null, out fixedSh);
                w.WriteLine("fixed_point\tat\t0,0.9,0\trenderer=null");
                dump("fixed_point", fixedSh);
            } catch (Exception ex) { w.WriteLine("fixed_point\tFAILED " + ex.GetType().Name + " " + ex.Message); }
            try {
                Renderer body = null;
                foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) if (r.name == "o_body_a") { body = r; break; }
                if (body == null) { w.WriteLine("interpolated\tFAILED no o_body_a"); return; }
                UnityEngine.Rendering.SphericalHarmonicsL2 sh;
                LightProbes.GetInterpolatedProbe(body.bounds.center, body, out sh);
                w.WriteLine("interpolated\tat\t" + V(body.bounds.center) + "\tlightProbeUsage=" + body.lightProbeUsage);
                dump("interpolated", sh);
            } catch (Exception ex) { w.WriteLine("interpolated\tFAILED " + ex.GetType().Name + " " + ex.Message); }
        }
    }

    // <prefix>.shrender.tsv: what the GPU actually evaluates from the SH a renderer is given (the question being which
    // unity_SHA*/SHB*/SHC Unity uploads for a SphericalHarmonicsL2). A white quad with "Legacy Shaders/Diffuse"
    // (Lambert: Albedo * light * NdotL + Albedo * ShadeSH9(n)) is drawn six times, its normal along +x -x +y -y +z -z,
    // each time head-on by its own orthographic camera into a float target, with every Light and the fog switched off
    // for the draw (restored right after; counts printed). With no light the pixel is ShadeSH9(n), gamma-encoded when
    // the colour space is Gamma (decoded here with the exact sRGB curve; Unity's own LinearToGammaSpace is its
    // approximation, so expect well under 1 % from that). For axis normals ShadeSH9 reduces to
    //   +-x: SHA.w +- SHA.x + SHC     +-y: SHA.w +- SHA.y - SHC     +-z: SHA.w +- SHA.z + SHB.z
    // so SHA.xyz = (f+ - f-)/2 and SHA.w, SHC, SHB.z come from the three averages. Those are readings of the uploaded
    // constants (as seen through Lambert), set beside two packings of the interpolated raw SH: "raw" = (c3, c1, c2,
    // c0 - c6) exactly as KKRuntimeDisplayProfile.cpp:25 packs, and "banded" = the same after each coefficient is
    // multiplied by its band constant. KKS only: Unity 2019's SphericalHarmonicsL2.Evaluate is printed as Unity's own
    // CPU answer for the same six directions.
    private static void WriteSHRender(string output) {
        using (var w = new StreamWriter(output + ".shrender.tsv")) {
            w.WriteLine("colorspace\t" + QualitySettings.activeColorSpace + "\tfog\t" + RenderSettings.fog + "\tambient\t" + RenderSettings.ambientMode + "\tintensity\t" + R(RenderSettings.ambientIntensity));
            Shader shader = Shader.Find("Legacy Shaders/Diffuse");
            if (shader == null) { w.WriteLine("FAILED no Legacy Shaders/Diffuse"); return; }
            const int layer = 31;
            var quad = GameObject.CreatePrimitive(PrimitiveType.Quad);
            UnityEngine.Object.Destroy(quad.GetComponent<Collider>());
            quad.layer = layer;
            var mat = new Material(shader); mat.color = Color.white;
            var rend = quad.GetComponent<Renderer>(); rend.sharedMaterial = mat;
            rend.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off; rend.receiveShadows = false;
            rend.reflectionProbeUsage = UnityEngine.Rendering.ReflectionProbeUsage.Off;
            var camGo = new GameObject("ok_sh_cam"); var cam = camGo.AddComponent<Camera>(); cam.enabled = false;
            cam.orthographic = true; cam.orthographicSize = 0.25f; cam.nearClipPlane = 0.1f; cam.farClipPlane = 5f;
            cam.cullingMask = 1 << layer; cam.clearFlags = CameraClearFlags.SolidColor; cam.backgroundColor = Color.black;
            cam.allowHDR = false; cam.allowMSAA = false;
            var rt = new RenderTexture(8, 8, 24, RenderTextureFormat.ARGBFloat, RenderTextureReadWrite.Linear);
            cam.targetTexture = rt;
            var tex = new Texture2D(8, 8, TextureFormat.RGBAFloat, false, true);
            var lights = new List<Light>();
            foreach (Light l in UnityEngine.Object.FindObjectsOfType<Light>()) if (l.enabled) { lights.Add(l); l.enabled = false; }
            bool fog = RenderSettings.fog; RenderSettings.fog = false;
            Vector3[] dirs = { Vector3.right, Vector3.left, Vector3.up, Vector3.down, Vector3.forward, Vector3.back };
            string[] names = { "+x", "-x", "+y", "-y", "+z", "-z" };
            var f = new Color[6];
            Vector3 at = new Vector3(0f, -200f, 0f);
            try {
                for (int i = 0; i < 6; i++) {
                    Vector3 d = dirs[i], up = Mathf.Abs(d.y) > 0.5f ? Vector3.forward : Vector3.up;
                    quad.transform.position = at; quad.transform.rotation = Quaternion.LookRotation(-d, up);
                    cam.transform.position = at + d * 1f; cam.transform.rotation = Quaternion.LookRotation(-d, up);
                    cam.Render();
                    RenderTexture.active = rt; tex.ReadPixels(new Rect(0, 0, 8, 8), 0, 0); tex.Apply(); RenderTexture.active = null;
                    Color sum = Color.clear; float min = float.MaxValue, max = float.MinValue;
                    foreach (Color c in tex.GetPixels()) { sum += c; min = Mathf.Min(min, c.r); max = Mathf.Max(max, c.r); }
                    Color raw = sum / 64f;
                    Func<float, float> dec = v => QualitySettings.activeColorSpace == ColorSpace.Gamma ? (v <= 0.04045f ? v / 12.92f : Mathf.Pow((v + 0.055f) / 1.055f, 2.4f)) : v;
                    f[i] = new Color(dec(raw.r), dec(raw.g), dec(raw.b));
                    w.WriteLine("pixel\t" + names[i] + "\traw\t" + R(raw.r) + "," + R(raw.g) + "," + R(raw.b) + "\tdecoded\t" + R(f[i].r) + "," + R(f[i].g) + "," + R(f[i].b) + "\tr_min_max\t" + R(min) + "," + R(max));
                }
            } finally {
                foreach (Light l in lights) l.enabled = true;
                RenderSettings.fog = fog;
                w.WriteLine("restored\tlights=" + lights.Count + "\tfog=" + RenderSettings.fog);
                cam.targetTexture = null; rt.Release();
                UnityEngine.Object.Destroy(camGo); UnityEngine.Object.Destroy(quad); UnityEngine.Object.Destroy(rt); UnityEngine.Object.Destroy(tex); UnityEngine.Object.Destroy(mat);
            }
            string[] ch = { "r", "g", "b" };
            for (int c = 0; c < 3; c++) {
                float px = f[0][c], nx = f[1][c], py = f[2][c], ny = f[3][c], pz = f[4][c], nz = f[5][c];
                float ax = (px + nx) / 2f, ay = (py + ny) / 2f, az = (pz + nz) / 2f;
                // ax = w + C, ay = w - C, az = w + Bz  =>  w = (ax + ay)/2, C = (ax - ay)/2, Bz = az - w
                float wv = (ax + ay) / 2f;
                w.WriteLine("measured\t" + ch[c] + "\tSHA=" + R((px - nx) / 2f) + "," + R((py - ny) / 2f) + "," + R((pz - nz) / 2f) + "," + R(wv) +
                    "\tSHB.z=" + R(az - wv) + "\tSHC=" + R((ax - ay) / 2f));
            }
            UnityEngine.Rendering.SphericalHarmonicsL2 sh;
            LightProbes.GetInterpolatedProbe(at, null, out sh);
            float[] k = { 0.282095f, -0.325735f, 0.325735f, -0.325735f, 0.273137f, -0.273137f, 0.078848f, -0.273137f, 0.136569f };
            for (int c = 0; c < 3; c++) {
                Func<int, float> a = i => sh[c, i], b = i => sh[c, i] * k[i];
                w.WriteLine("predict_raw\t" + ch[c] + "\tSHA=" + R(a(3)) + "," + R(a(1)) + "," + R(a(2)) + "," + R(a(0) - a(6)) + "\tSHB.z=" + R(3f * a(6)) + "\tSHC=" + R(a(8)));
                w.WriteLine("predict_banded\t" + ch[c] + "\tSHA=" + R(b(3)) + "," + R(b(1)) + "," + R(b(2)) + "," + R(b(0) - b(6)) + "\tSHB.z=" + R(3f * b(6)) + "\tSHC=" + R(b(8)));
            }
#if KKS
            var ev = new Color[6];
            sh.Evaluate(dirs, ev);
            for (int i = 0; i < 6; i++) w.WriteLine("unity_evaluate\t" + names[i] + "\t" + R(ev[i].r) + "," + R(ev[i].g) + "," + R(ev[i].b));
#endif
        }
    }

    private static void WriteLights(string output) {
        using (var w = new StreamWriter(output + ".lights.tsv")) {
            try {
                w.WriteLine("ambient\tmode=" + RenderSettings.ambientMode + "\tlight=" + RenderSettings.ambientLight + "\tsky=" + RenderSettings.ambientSkyColor +
                    "\tequator=" + RenderSettings.ambientEquatorColor + "\tground=" + RenderSettings.ambientGroundColor + "\tintensity=" + R(RenderSettings.ambientIntensity) +
                    "\treflection_intensity=" + R(RenderSettings.reflectionIntensity) + "\tfog=" + RenderSettings.fog);
            } catch (Exception ex) { w.WriteLine("ambient\tFAILED " + ex.Message); }
            try {
                var info = Singleton<Studio.Studio>.Instance.sceneInfo;
                w.WriteLine("sceneInfo.charaLight\tcolor=" + info.charaLight.color + "\tintensity=" + R(info.charaLight.intensity) +
                    "\trot=" + R(info.charaLight.rot[0]) + "," + R(info.charaLight.rot[1]) + "\tshadow=" + info.charaLight.shadow);
                w.WriteLine("sceneInfo.mapLight\tcolor=" + info.mapLight.color + "\tintensity=" + R(info.mapLight.intensity) +
                    "\trot=" + R(info.mapLight.rot[0]) + "," + R(info.mapLight.rot[1]) + "\tshadow=" + info.mapLight.shadow + "\ttype=" + info.mapLight.type);
            } catch (Exception ex) { w.WriteLine("sceneInfo\tFAILED " + ex.Message); }
            w.WriteLine("light\tpath\ttype\tenabled\tactive\tcolor\tintensity\tforward\tposition\trange\tspot\tshadows\tshadow_strength\tculling_mask\trender_mode\tbounce");
            foreach (Light l in Resources.FindObjectsOfTypeAll<Light>()) {
                if (l == null || l.gameObject.scene.name == null) continue;  // assets, not scene objects
                try {
                    w.WriteLine("light\t" + PathOf(l.transform) + "\t" + l.type + "\t" + l.enabled + "\t" + l.gameObject.activeInHierarchy + "\t" + l.color +
                        "\t" + R(l.intensity) + "\t" + V(l.transform.forward) + "\t" + V(l.transform.position) + "\t" + R(l.range) + "\t" + R(l.spotAngle) +
                        "\t" + l.shadows + "\t" + R(l.shadowStrength) + "\t" + l.cullingMask + "\t" + l.renderMode + "\t" + R(l.bounceIntensity));
                } catch (Exception ex) { w.WriteLine("light\t" + l.name + "\tFAILED " + ex.Message); }
            }
        }
    }

    private static void Shoot(ChaControl cha, string output) {
        Bounds b = new Bounds(cha.transform.position, Vector3.zero);
        foreach (Renderer r in cha.transform.GetComponentsInChildren<Renderer>())
            if (r.enabled && r.gameObject.activeInHierarchy) b.Encapsulate(r.bounds);
        float h = b.size.y;
        var views = new List<object[]> {
            new object[] { "full", b.center, h * 0.55f, 0f },
            new object[] { "head", new Vector3(b.center.x, b.min.y + h * 0.86f, b.center.z), h * 0.15f, 0f },
            new object[] { "torso", new Vector3(b.center.x, b.min.y + h * 0.62f, b.center.z), h * 0.2f, 0f },
            new object[] { "back", b.center, h * 0.55f, 180f } };
        // OK_KK_YAW=<deg>,<deg>: the full and torso views again with the camera turned <deg> about the vertical axis
        // through the same centre, named full-y<deg> / torso-y<deg> (2026-12-09, ERROR_LOG 264-86). Studio's character
        // light is fixed in the scene (264 of 12-04: under_main_camera=False), so n.v turns with the camera and n.l does not.
        foreach (string s in EnvList("OK_KK_YAW", new string[0])) {
            float deg;
            if (!float.TryParse(s, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out deg)) continue;
            views.Add(new object[] { "full-y" + s, b.center, h * 0.55f, deg });
            views.Add(new object[] { "torso-y" + s, new Vector3(b.center.x, b.min.y + h * 0.62f, b.center.z), h * 0.2f, deg });
        }
        Component grade = null;
        if (Camera.main != null) foreach (Component c in Camera.main.GetComponents<Component>())
            if (c != null && c.GetType().Name == "AmplifyColorEffect" || c != null && c.GetType().BaseType != null && c.GetType().BaseType.Name == "AmplifyColorBase") { grade = c; break; }
        var render = grade == null ? null : grade.GetType().GetMethod("OnRenderImage", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public);
        bool graded = grade != null && render != null && ((Behaviour)grade).enabled;
        var cameraObject = new GameObject("OpenKoikatsu KK shot camera");
        var camera = cameraObject.AddComponent<Camera>();
        if (Camera.main != null) camera.CopyFrom(Camera.main);
        camera.orthographic = true; camera.clearFlags = CameraClearFlags.SolidColor; camera.backgroundColor = Color.gray;
        camera.nearClipPlane = 0.01f; camera.farClipPlane = 100f;
        var rt = new RenderTexture(W, H, 24); camera.targetTexture = rt;
        var capture = new Texture2D(W, H, TextureFormat.RGB24, false);
        var previous = RenderTexture.active;
        // OK_KK_LADDER=1: eight unlit patches along the top 10% of every shot, linear 0, 1/8 .. 7/8, so the original's
        // output path (shader output -> this camera's RT -> ReadPixels -> PNG) is read level by level the same way
        // ours was (ERROR_LOG 264-51, 264-54). Hidden/Internal-Colored outputs vertex colour * _Color; _Color is a
        // colour property, linearised on upload in Linear space, so it is given the gamma value of k/8.
        string ladder = null;
        var ladderParts = new List<GameObject>();
        if (Environment.GetEnvironmentVariable("OK_KK_LADDER") == "1") {
            var shader = Shader.Find("Hidden/Internal-Colored");
            if (shader == null) ladder = "FAILED no Hidden/Internal-Colored";
            else {
                ladder = shader.name;
                for (int k = 0; k < 8; ++k) {
                    var m = new Mesh();
                    m.vertices = new[] { new Vector3(-0.5f, -0.5f, 0f), new Vector3(0.5f, -0.5f, 0f), new Vector3(0.5f, 0.5f, 0f), new Vector3(-0.5f, 0.5f, 0f) };
                    m.colors = new[] { Color.white, Color.white, Color.white, Color.white };
                    m.triangles = new[] { 0, 2, 1, 0, 3, 2 };
                    var mat = new Material(shader);
                    float lin = k / 8f;
                    mat.SetColor("_Color", new Color(lin, lin, lin, 1f).gamma);
                    mat.SetInt("_SrcBlend", (int)UnityEngine.Rendering.BlendMode.One);
                    mat.SetInt("_DstBlend", (int)UnityEngine.Rendering.BlendMode.Zero);
                    mat.SetInt("_ZWrite", 1); mat.SetInt("_ZTest", (int)UnityEngine.Rendering.CompareFunction.Always);
                    mat.SetInt("_Cull", 0);
                    var go = new GameObject("OpenKoikatsu KK ladder " + k);
                    go.layer = 10;
                    go.AddComponent<MeshFilter>().sharedMesh = m;
                    go.AddComponent<MeshRenderer>().sharedMaterial = mat;
                    go.transform.SetParent(cameraObject.transform, false);
                    ladderParts.Add(go);
                    ladder += "\t" + k + "/8 gamma=" + R(mat.GetColor("_Color").r);
                }
            }
        }
        using (var w = new StreamWriter(output + ".shots.tsv")) {
            if (ladder != null) w.WriteLine("ladder\t" + ladder + "\tcullingMask=" + camera.cullingMask);
            w.WriteLine("bounds_min\t" + V(b.min)); w.WriteLine("bounds_max\t" + V(b.max)); w.WriteLine("height\t" + R(h));
            w.WriteLine("graded\t" + graded + "\t" + (grade == null ? "none" : grade.GetType().Name));
            // OK_KK_LUT_DUMP=1: the display grade's own LUT texture (AmplifyColorBase.LutTexture, the one SetACE loaded for
            // sceneInfo.aceNo) to <prefix>.lut.png, raw texels, plus its name/size/format and the effect's scalar settings in
            // shots.tsv (ERROR_LOG 264-274-F add. 187: the LUT to replace ours with is this texture, not a fitted curve).
            if (grade != null && Environment.GetEnvironmentVariable("OK_KK_LUT_DUMP") == "1") {
                var bf = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic;
                foreach (string fname in new[] { "BlendAmount", "Exposure", "LinearWhitePoint", "Tonemapper", "QualityLevel", "UseDepthMask", "ApplyDithering" }) {
                    var f = grade.GetType().GetField(fname, bf); var pr = f == null ? grade.GetType().GetProperty(fname, bf) : null;
                    object val = f != null ? f.GetValue(grade) : pr != null ? pr.GetValue(grade, null) : "absent";
                    w.WriteLine("lut_setting\t" + fname + "\t" + val);
                }
                var lf = grade.GetType().GetField("LutTexture", bf);
                var lut = lf == null ? null : lf.GetValue(grade) as Texture;
                var mf = grade.GetType().GetField("MaskTexture", bf); var lbf = grade.GetType().GetField("LutBlendTexture", bf);
                w.WriteLine("lut_blend\t" + (lbf == null ? "absent" : lbf.GetValue(grade) == null ? "null" : ((Texture)lbf.GetValue(grade)).name) + "\tmask\t" + (mf == null ? "absent" : mf.GetValue(grade) == null ? "null" : ((Texture)mf.GetValue(grade)).name));
                if (lut == null) w.WriteLine("lut\tnull (defaultLut in use)");
                else {
                    var t2 = lut as Texture2D;
                    w.WriteLine("lut\t" + lut.name + "\t" + lut.width + "x" + lut.height + "\ttype=" + lut.GetType().Name + "\tformat=" + (t2 != null ? t2.format.ToString() : "n/a") +
                        "\tfilter=" + lut.filterMode + "\twrap=" + lut.wrapMode + "\tmips=" + (t2 != null ? t2.mipmapCount.ToString() : "n/a") + "\treadable=" + (t2 != null && IsReadable(t2)));
                    Texture2D read;
                    if (t2 != null && IsReadable(t2)) { read = new Texture2D(t2.width, t2.height, TextureFormat.RGBA32, false, true); read.SetPixels32(t2.GetPixels32()); read.Apply(); w.WriteLine("lut_read\tGetPixels32"); }
                    else {
                        var lrt = RenderTexture.GetTemporary(lut.width, lut.height, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.Linear);
                        Graphics.Blit(lut, lrt); var prevLut = RenderTexture.active; RenderTexture.active = lrt;
                        read = new Texture2D(lut.width, lut.height, TextureFormat.RGBA32, false, true); read.ReadPixels(new Rect(0, 0, lut.width, lut.height), 0, 0); read.Apply();
                        RenderTexture.active = prevLut; RenderTexture.ReleaseTemporary(lrt); w.WriteLine("lut_read\tBlit to linear ARGB32 (not readable)");
                    }
                    File.WriteAllBytes(output + ".lut.png", read.EncodeToPNG()); UnityEngine.Object.Destroy(read);
                }
            }
            w.WriteLine("colorSpace\t" + QualitySettings.activeColorSpace);
            foreach (var v in views) {
                string name = (string)v[0]; Vector3 c = (Vector3)v[1]; float size = (float)v[2], pitch = (float)v[3] * Mathf.Deg2Rad;
                camera.orthographicSize = size;
                for (int k = 0; k < ladderParts.Count; ++k) {
                    float width = 2f * size * W / H / 8f;
                    ladderParts[k].transform.localPosition = new Vector3(-size * W / H + width * (k + 0.5f), size * 0.9f, 0.5f);
                    ladderParts[k].transform.localRotation = Quaternion.identity;
                    ladderParts[k].transform.localScale = new Vector3(width, size * 0.2f, 1f);
                }
                camera.transform.position = c + new Vector3(0f, 0f, 3f * Mathf.Cos(pitch)) + new Vector3(3f * Mathf.Sin(pitch), 0f, 0f);
                camera.transform.LookAt(c);
                camera.Render();
                RenderTexture.active = rt; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
                File.WriteAllBytes(output + ".shot-" + name + ".png", capture.EncodeToPNG());
                if (graded) {
                    var g = RenderTexture.GetTemporary(W, H, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
                    render.Invoke(grade, new object[] { rt, g });
                    RenderTexture.active = g; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
                    File.WriteAllBytes(output + ".shot-" + name + ".graded.png", capture.EncodeToPNG());
                    RenderTexture.ReleaseTemporary(g);
                }
                w.WriteLine("view\t" + name + "\t" + V(c) + "\t" + R(size) + "\t" + R((float)v[3]));
                // The view matrix this view rendered with (UNITY_MATRIX_V = worldToCameraMatrix, row-major r0c0..r3c3),
                // so ours (cb4[9..12], built from UE's ResolvedView) can be compared value by value (ERROR_LOG 264-72).
                w.WriteLine("view_matrix\t" + name + "\t" + M(camera.worldToCameraMatrix));
                // Where Studio's character light is while this view renders: its parent chain, its world forward and
                // Studio's main camera forward (2026-12-04: is charaLight on the camera? CameraLightCtrl.cs:148 only
                // sets a local rotation). The shot camera above is this probe's own, so the main camera never moves here.
                w.WriteLine("light\t" + name + "\t" + CharaLightInfo());
            }
            // OK_KK_SHADOW_AB=1: the same head and torso again with the character light's shadows off, so a diff says
            // whether Unity's shadow map reaches the character at all (2026-12-04: is the light's shadow a component of
            // the comparison?). The light is put back as it was. Also the layer of every renderer (culling_mask 1024 is
            // layer 10 only).
            if (Environment.GetEnvironmentVariable("OK_KK_SHADOW_AB") == "1") {
                var layers = new Dictionary<int, int>();
                foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) { int n; layers.TryGetValue(r.gameObject.layer, out n); layers[r.gameObject.layer] = n + 1; }
                foreach (var kv in layers) w.WriteLine("renderer_layer\t" + kv.Key + "\t" + kv.Value);
                foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true))
                    if (r.gameObject.layer != 10) w.WriteLine("renderer_off_layer10\t" + r.gameObject.layer + "\t" + PathOf(r.transform) + "\tenabled=" + r.enabled + "\tactive=" + r.gameObject.activeInHierarchy);
                Light key = null;
                foreach (Light l in Resources.FindObjectsOfTypeAll<Light>()) if (l != null && l.gameObject.scene.name != null && l.name == "Directional Chara") key = l;
                if (key == null) w.WriteLine("shadow_ab\tFAILED no Directional Chara");
                else {
                    LightShadows was = key.shadows;
                    key.shadows = LightShadows.None;
                    foreach (var v in views) {
                        string name = (string)v[0];
                        if (name != "head" && name != "torso") continue;
                        Vector3 c = (Vector3)v[1]; float size = (float)v[2];
                        camera.orthographicSize = size;
                        camera.transform.position = c + new Vector3(0f, 0f, 3f); camera.transform.LookAt(c);
                        camera.Render();
                        RenderTexture.active = rt; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
                        File.WriteAllBytes(output + ".shot-" + name + ".noshadow.png", capture.EncodeToPNG());
                    }
                    w.WriteLine("shadow_ab\twas=" + was + "\tset=" + key.shadows);
                    key.shadows = was;
                }
            }
            // OK_KK_HIDE_AB=<renderer name>[,...]: the torso view again with those renderers disabled (shot-torso.hide.png),
            // so a profile can be taken along the reference's own silhouette; and one line per enabled renderer with its
            // material's shader, pass count, whether the OUTLINE pass is enabled and the keywords (264-98: is the outline
            // pass drawn, read directly rather than inferred from a perturbation).
            string hideAb = Environment.GetEnvironmentVariable("OK_KK_HIDE_AB");
            if (!string.IsNullOrEmpty(hideAb)) {
                // '|' separates arms (264-228: eyeball pair | lash pair); every name in any arm counts for the reads below.
                var hideNames = new HashSet<string>(hideAb.Split(',', '|'));
                foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) {
                    if (!r.enabled || !r.gameObject.activeInHierarchy) continue;
                    foreach (Material m in r.sharedMaterials) {
                        if (m == null || m.shader == null) continue;
                        w.WriteLine("renderer_pass\t" + r.name + "\t" + m.shader.name + "\tpassCount=" + m.passCount + "\toutline_enabled=" + m.GetShaderPassEnabled("OUTLINE") + "\tqueue=" + m.renderQueue + "\tkeywords=" + string.Join(" ", m.shaderKeywords));
                    }
                }
                // 264-106: the outline width's per-vertex inputs on those renderers: _DetailMask's _ST, the root bone's and
                // the renderer's lossy scale, and the normal lengths of the shared mesh and of a BakeMesh (a proxy for the
                // skinned v1 the outline vertex program reads; BakeMesh may renormalise, so all ~1.000 says nothing).
                foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) {
                    if (!r.enabled || !hideNames.Contains(r.name)) continue;
                    var m = r.sharedMaterial;
                    if (m != null && m.HasProperty("_DetailMask"))
                        w.WriteLine("detailmask_st\t" + r.name + "\tscale=" + R(m.GetTextureScale("_DetailMask").x) + "," + R(m.GetTextureScale("_DetailMask").y) + "\toffset=" + R(m.GetTextureOffset("_DetailMask").x) + "," + R(m.GetTextureOffset("_DetailMask").y) + "\twrap=" + (m.GetTexture("_DetailMask") == null ? "none" : m.GetTexture("_DetailMask").wrapMode.ToString()));
                    w.WriteLine("renderer_scale\t" + r.name + "\tlossy=" + V(r.transform.lossyScale));
                    // 264-111: the KKUTS outline vertex program's own inputs (coordinator R46/R48), as the material holds them;
                    // a property the shader does not declare prints "absent", not 0.
                    if (m != null) {
                        var ins = new List<string>();
                        foreach (string f in new[] { "_Cutoff", "_alpha_a", "_alpha_b", "_linetexon", "_OutlineAdjust", "_Farthest_Distance", "_Nearest_Distance", "_Is_BakedNormal", "_Offset_Z", "_linewidthG" })
                            ins.Add(f + "=" + (m.HasProperty(f) ? R(m.GetFloat(f)) : "absent"));
                        foreach (string t in new[] { "_Outline_Sampler", "_BakedNormal", "_OutlineTex" }) {
                            if (!m.HasProperty(t)) { ins.Add(t + "=absent"); continue; }
                            var tex = m.GetTexture(t);
                            ins.Add(t + "=" + (tex == null ? "null" : tex.name + "(" + tex.width + "x" + tex.height + ")") + " st=" + R(m.GetTextureScale(t).x) + "," + R(m.GetTextureScale(t).y) + "," + R(m.GetTextureOffset(t).x) + "," + R(m.GetTextureOffset(t).y));
                        }
                        var gs = Shader.GetGlobalTexture("_Outline_Sampler");
                        ins.Add("global_Outline_Sampler=" + (gs == null ? "null" : gs.name));
                        w.WriteLine("outline_inputs\t" + r.name + "\tshader=" + m.shader.name + "\t" + string.Join("\t", ins.ToArray()));
                        // 264-129: the alpha the outline PS tests against _Cutoff comes from these two textures through an
                        // implicit-derivative Sample; per mip level, the alpha min/mean/share below 0.5 (a GPU copy per level
                        // into a readable texture; a level that cannot be copied prints why).
                        foreach (string t in new[] { "_MainTex", "_AlphaMask" }) {
                            if (!m.HasProperty(t)) { w.WriteLine("alpha_mips\t" + r.name + "\t" + t + "\tabsent"); continue; }
                            var tx = m.GetTexture(t) as Texture2D;
                            if (tx == null) { w.WriteLine("alpha_mips\t" + r.name + "\t" + t + "\t" + (m.GetTexture(t) == null ? "null" : "not2D:" + m.GetTexture(t).GetType().Name)); continue; }
                            var lv = new List<string>();
                            for (int mip = 0; mip < tx.mipmapCount; ++mip) {
                                int mw = Math.Max(1, tx.width >> mip), mh = Math.Max(1, tx.height >> mip);
                                try {
                                    var dst = new Texture2D(mw, mh, tx.format, false);
                                    Graphics.CopyTexture(tx, 0, mip, dst, 0, 0);
                                    var px = dst.GetPixels(); float mn = 1f, sum = 0f; int lo = 0;
                                    foreach (var p in px) { if (p.a < mn) mn = p.a; sum += p.a; if (p.a < 0.5f) ++lo; }
                                    lv.Add(mip + ":" + mw + "x" + mh + " min=" + R(mn) + " mean=" + R(sum / px.Length) + " lt.5=" + R((float)lo / px.Length));
                                    UnityEngine.Object.Destroy(dst);
                                } catch (Exception e) { lv.Add(mip + ":" + mw + "x" + mh + " fail=" + e.GetType().Name); }
                            }
                            w.WriteLine("alpha_mips\t" + r.name + "\t" + t + "\t" + tx.name + "\tfmt=" + tx.format + "\tmips=" + tx.mipmapCount + "\tfilter=" + tx.filterMode + "\taniso=" + tx.anisoLevel + "\tbias=" + R(tx.mipMapBias) + "\t" + string.Join(" | ", lv.ToArray()));
                        }
                    }
                    // What else runs on the shot camera (image effects are components on its GameObject; command buffers
                    // ride on the camera itself) next to Camera.main's, which CopyFrom took its settings from (R51-1).
                    Func<Camera, string> camInfo = cam => {
                        if (cam == null) return "none";
                        var names = new List<string>();
                        foreach (var co in cam.gameObject.GetComponents<Component>()) names.Add(co.GetType().Name + ((co is Behaviour) ? ((((Behaviour)co).enabled) ? "" : "(off)") : ""));
                        return cam.name + " components=" + string.Join(",", names.ToArray()) + " cmdbufs=" + cam.commandBufferCount + " hdr=" + cam.allowHDR + " path=" + cam.actualRenderingPath;
                    };
                    w.WriteLine("camera_effects\tshot=" + camInfo(camera) + "\tmain=" + camInfo(Camera.main));
                    w.WriteLine("aa_state\tcamera_rt_aa="+ (camera.targetTexture == null ? "none" : camera.targetTexture.antiAliasing.ToString()) + "\tquality_aa=" + QualitySettings.antiAliasing + "\tallowMSAA=" + camera.allowMSAA);
                    var smr = r as SkinnedMeshRenderer;
                    if (smr == null) continue;
                    w.WriteLine("root_bone\t" + r.name + "\t" + (smr.rootBone == null ? "none" : smr.rootBone.name + "\tlossy=" + V(smr.rootBone.lossyScale)));
                    foreach (string which in new[] { "shared", "baked" }) {
                        Mesh mesh = smr.sharedMesh;
                        if (which == "baked") { mesh = new Mesh(); smr.BakeMesh(mesh); }
                        var ns = mesh.normals; var lens = new float[ns.Length];
                        for (int j = 0; j < ns.Length; ++j) lens[j] = ns[j].magnitude;
                        Array.Sort(lens);
                        Func<float, string> q = p => lens.Length == 0 ? "-" : R(lens[Math.Min(lens.Length - 1, (int)(lens.Length * p))]);
                        w.WriteLine("normal_len\t" + r.name + "\t" + which + "\tn=" + lens.Length + "\tmin=" + q(0f) + "\tp10=" + q(.1f) + "\tp50=" + q(.5f) + "\tp90=" + q(.9f) + "\tmax=" + q(.9999f));
                        // The vertices the torso view sees edge-on (|unit normal . view| < 0.2, the torso camera looks along
                        // world -Z), selected on the normalised direction so the length is not part of the selection key
                        // (coordinator R44-2); their raw lengths, and how many normals are too short to have a direction.
                        var sil = new List<float>(); int zero = 0;
                        for (int j = 0; j < ns.Length; ++j) {
                            float len = ns[j].magnitude;
                            if (len < 1e-4f) { ++zero; continue; }
                            Vector3 nw = r.transform.TransformDirection(ns[j] / len);
                            if (Mathf.Abs(Vector3.Dot(nw, new Vector3(0f, 0f, -1f))) < 0.2f) sil.Add(len);
                        }
                        sil.Sort();
                        Func<float, string> sq = p => sil.Count == 0 ? "-" : R(sil[Math.Min(sil.Count - 1, (int)(sil.Count * p))]);
                        w.WriteLine("normal_len_silhouette\t" + r.name + "\t" + which + "\tselected=" + sil.Count + "\tzero_len=" + zero + "\tp10=" + sq(.1f) + "\tp50=" + sq(.5f) + "\tp90=" + sq(.9f));
                        if (which == "baked") UnityEngine.Object.Destroy(mesh);
                    }
                }
                // OK_KK_MAT_AB_VIEW picks the view (default torso); each '|' arm is its own shot: .hide.png, .hide2.png, ...
                // plus .hide0.png, the same view with nothing hidden taken in this same pass, because hide mode changes how
                // the whole run draws lines (264-206) and an arm is only comparable with its own run.
                string hideView = Environment.GetEnvironmentVariable("OK_KK_MAT_AB_VIEW"); if (string.IsNullOrEmpty(hideView)) hideView = "torso";
                string[] hideArms = hideAb.Split('|');
                for (int ai = -1; ai < hideArms.Length; ai++) {
                    var armNames = ai < 0 ? new HashSet<string>() : new HashSet<string>(hideArms[ai].Split(','));
                    var hidden = new List<Renderer>();
                    foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true))
                        if (r.enabled && armNames.Contains(r.name)) { r.enabled = false; hidden.Add(r); }
                    string tag = ai < 0 ? "hide0" : ai == 0 ? "hide" : "hide" + (ai + 1);
                    foreach (var v in views) {
                        if ((string)v[0] != hideView) continue;
                        Vector3 c = (Vector3)v[1]; float size = (float)v[2];
                        camera.orthographicSize = size;
                        camera.transform.position = c + new Vector3(0f, 0f, 3f); camera.transform.LookAt(c);
                        camera.Render();
                        RenderTexture.active = rt; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
                        File.WriteAllBytes(output + ".shot-" + hideView + "." + tag + ".png", capture.EncodeToPNG());
                    }
                    foreach (var r in hidden) r.enabled = true;
                    w.WriteLine("hide_ab\t" + tag + "\t" + (ai < 0 ? "(none)" : hideArms[ai]) + "\tview=" + hideView + "\thidden=" + hidden.Count);
                }
                // The same triplet with every light's shadows off (shot-torso.ns.base / .ns.lw0 / .ns.hide): hiding the
                // body also removes the shadow it casts on the clothes, so "no outline vs no body" outlines the body plus
                // its shadow (264-99). Lights and _linewidthG are put back.
                var shadowed = new List<KeyValuePair<Light, LightShadows>>();
                foreach (Light l in Resources.FindObjectsOfTypeAll<Light>())
                    if (l != null && l.gameObject.scene.name != null && l.shadows != LightShadows.None) { shadowed.Add(new KeyValuePair<Light, LightShadows>(l, l.shadows)); l.shadows = LightShadows.None; }
                float lwWas = Shader.GetGlobalFloat("_linewidthG");
                // "nool": only the hidden renderers' own OUTLINE pass off (Material.SetShaderPassEnabled), every other
                // part keeps its outline; _linewidthG is global and takes every part's outline with it (264-100).
                // 264-129: oa0 (_OutlineAdjust=0, only the outline cbuffer has it), lineoff (_linetexon=0, only the surface cbuffer),
                // cut0 (_Cutoff=0, both): each as a MaterialPropertyBlock on the hidden renderers only, like nool.
                var mpbArms = new Dictionary<string, KeyValuePair<string, float>> { { "nool", new KeyValuePair<string, float>("_linewidthG", 0f) }, { "oa0", new KeyValuePair<string, float>("_OutlineAdjust", 0f) }, { "lineoff", new KeyValuePair<string, float>("_linetexon", 0f) }, { "cut0", new KeyValuePair<string, float>("_Cutoff", 0f) } };
                foreach (string arm in new[] { "base", "lw0", "nool", "oa0", "lineoff", "cut0", "hide" }) {
                    Shader.SetGlobalFloat("_linewidthG", arm == "lw0" ? 0f : lwWas);
                    // SetShaderPassEnabled goes by the LightMode tag and the OUTLINE pass has none, so it was a no-op (264-100);
                    // a MaterialPropertyBlock with _linewidthG=0 on just those renderers overrides the global for them only.
                    var passOff = new List<KeyValuePair<Renderer, MaterialPropertyBlock>>();
                    if (mpbArms.ContainsKey(arm)) foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true))
                        if (r.enabled && hideNames.Contains(r.name)) { var was = new MaterialPropertyBlock(); r.GetPropertyBlock(was); var mpb = new MaterialPropertyBlock(); r.GetPropertyBlock(mpb); mpb.SetFloat(mpbArms[arm].Key, mpbArms[arm].Value); r.SetPropertyBlock(mpb); passOff.Add(new KeyValuePair<Renderer, MaterialPropertyBlock>(r, was)); }
                    var off = new List<Renderer>();
                    if (arm == "hide") foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) if (r.enabled && hideNames.Contains(r.name)) { r.enabled = false; off.Add(r); }
                    foreach (var v in views) {
                        if ((string)v[0] != "torso") continue;
                        Vector3 c = (Vector3)v[1]; float size = (float)v[2];
                        camera.orthographicSize = size;
                        camera.transform.position = c + new Vector3(0f, 0f, 3f); camera.transform.LookAt(c);
                        camera.Render();
                        RenderTexture.active = rt; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
                        File.WriteAllBytes(output + ".shot-torso.ns." + arm + ".png", capture.EncodeToPNG());
                        // OK_KK_ALSO_SCALE=<n>: the same arm again at n x the 1x pixels in this same run and state
                        // (264-124: the 1x and 4x references came from different runs).
                        foreach (string alsoS in (Environment.GetEnvironmentVariable("OK_KK_ALSO_SCALE") ?? "").Split(new[] { ',' }, StringSplitOptions.RemoveEmptyEntries)) { int also; if (!int.TryParse(alsoS, out also) || also < 1 || also > 4) { w.WriteLine("also_scale_bad\t" + alsoS); continue; }
                            int w2 = 1600 * also, h2 = 1000 * also;
                            var rt2 = new RenderTexture(w2, h2, 24); camera.targetTexture = rt2; camera.Render();
                            RenderTexture.active = rt2; var cap2 = new Texture2D(w2, h2, TextureFormat.RGB24, false);
                            cap2.ReadPixels(new Rect(0, 0, w2, h2), 0, 0); cap2.Apply();
                            File.WriteAllBytes(output + ".shot-torso.ns." + arm + ".x" + also + ".png", cap2.EncodeToPNG());
                            camera.targetTexture = rt; RenderTexture.active = rt; UnityEngine.Object.Destroy(cap2); rt2.Release(); UnityEngine.Object.Destroy(rt2);
                        }
                    }
                    foreach (var r in off) r.enabled = true;
                    // Read back what the arm put on each renderer before restoring, and after (the arm must not leak into the next card).
                    var during = new List<string>();
                    foreach (var kv in passOff) { var now = new MaterialPropertyBlock(); kv.Key.GetPropertyBlock(now); during.Add(R(now.GetFloat(mpbArms[arm].Key))); }
                    foreach (var kv in passOff) kv.Key.SetPropertyBlock(kv.Value.isEmpty ? null : kv.Value);
                    var after = new List<string>();
                    foreach (var kv in passOff) { var now = new MaterialPropertyBlock(); kv.Key.GetPropertyBlock(now); after.Add((now.isEmpty ? "empty" : R(now.GetFloat(mpbArms[arm].Key)))); }
                    if (mpbArms.ContainsKey(arm)) w.WriteLine(arm + "_mpb\t" + mpbArms[arm].Key + "=" + R(mpbArms[arm].Value) + "\t" + passOff.Count + "\tduring=" + string.Join(",", during.ToArray()) + "\tafter=" + string.Join(",", after.ToArray()));
                }
                Shader.SetGlobalFloat("_linewidthG", lwWas);
                foreach (var kv in shadowed) kv.Key.shadows = kv.Value;
                w.WriteLine("hide_ab_noshadow\tlights_off=" + shadowed.Count + "\tlinewidth_restored=" + R(Shader.GetGlobalFloat("_linewidthG")));
            }
            // OK_KK_GLOBAL_AB=<label>:<global>=<value>[;...]: the torso view again with one shader global float set
            // (Shader.SetGlobalFloat), named shot-torso.<label>.png; the value is read back before the shot and the
            // global put back after it (ERROR_LOG 264-96: is the reference's body outline drawn at all? _linewidthG is a
            // global, the body material has no property of that name, 264-93).
            // OK_KK_MAT_AB_VIEW=<view> (default torso): which view the global and material arms re-shoot, e.g. head for the eye ring (264-218).
            string matAbView = Environment.GetEnvironmentVariable("OK_KK_MAT_AB_VIEW"); if (string.IsNullOrEmpty(matAbView)) matAbView = "torso";
            string globalAb = Environment.GetEnvironmentVariable("OK_KK_GLOBAL_AB");
            if (!string.IsNullOrEmpty(globalAb)) {
                foreach (string item in globalAb.Split(';')) {
                    int colon = item.IndexOf(':'), eq = item.IndexOf('=');
                    if (colon <= 0 || eq <= colon + 1) { w.WriteLine("global_ab\tFAILED unparsed " + item); continue; }
                    string label = item.Substring(0, colon), global = item.Substring(colon + 1, eq - colon - 1);
                    // A value with commas is a vector (Shader.SetGlobalVector, x,y,z,w), otherwise a float.
                    string[] parts = item.Substring(eq + 1).Split(',');
                    var vals = new float[parts.Length];
                    bool parsed = parts.Length == 1 || parts.Length == 4;
                    for (int j = 0; parsed && j < parts.Length; ++j)
                        parsed = float.TryParse(parts[j], System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out vals[j]);
                    if (!parsed) { w.WriteLine("global_ab\tFAILED unparsed " + item); continue; }
                    bool vec = parts.Length == 4;
                    Vector4 wasV = Shader.GetGlobalVector(global);
                    float wasF = Shader.GetGlobalFloat(global);
                    if (vec) Shader.SetGlobalVector(global, new Vector4(vals[0], vals[1], vals[2], vals[3])); else Shader.SetGlobalFloat(global, vals[0]);
                    string was = vec ? V4(wasV) : R(wasF);
                    string now = vec ? V4(Shader.GetGlobalVector(global)) : R(Shader.GetGlobalFloat(global));
                    foreach (var v in views) {
                        if ((string)v[0] != matAbView) continue;
                        Vector3 c = (Vector3)v[1]; float size = (float)v[2];
                        camera.orthographicSize = size;
                        camera.transform.position = c + new Vector3(0f, 0f, 3f); camera.transform.LookAt(c);
                        camera.Render();
                        RenderTexture.active = rt; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
                        File.WriteAllBytes(output + ".shot-" + matAbView + "." + label + ".png", capture.EncodeToPNG());
                    }
                    if (vec) Shader.SetGlobalVector(global, wasV); else Shader.SetGlobalFloat(global, wasF);
                    string restored = vec ? V4(Shader.GetGlobalVector(global)) : R(Shader.GetGlobalFloat(global));
                    w.WriteLine("global_ab\t" + label + "\t" + global + "\twas=" + was + "\tset=" + now + "\trestored=" + restored + "\trt_aa=" + rt.antiAliasing);
                }
            }
            // OK_KK_MAT_AB=<label>:<renderer>:<material index>:<property>=<value>[;...] (2026-12-11): the global A/B's
            // counterpart for one material's own property. The torso view again, shot-torso.<label>.png, with
            // renderer.materials[index] (the instance, so the shared asset is untouched) given the value (Color for
            // x,y,z,w, float otherwise), read back before the shot and restored after it. A property the material
            // does not have is reported as no-property and not shot: a material keeps serialized properties its
            // current shader may not read, so "set and read back" proves the write, not that the shader uses it.
            string matAb = Environment.GetEnvironmentVariable("OK_KK_MAT_AB");
            if (!string.IsNullOrEmpty(matAb)) {
                foreach (string item in matAb.Split(';')) {
                    string[] head = item.Split(new[] { ':' }, 4);
                    int eq = head.Length == 4 ? head[3].IndexOf('=') : -1;
                    int index;
                    if (head.Length != 4 || eq <= 0 || !int.TryParse(head[2], out index)) { w.WriteLine("mat_ab\tFAILED unparsed " + item); continue; }
                    string label = head[0], rname = head[1], prop = head[3].Substring(0, eq);
                    string[] parts = head[3].Substring(eq + 1).Split(',');
                    var vals = new float[parts.Length];
                    bool parsed = parts.Length == 1 || parts.Length == 4;
                    for (int j = 0; parsed && j < parts.Length; ++j)
                        parsed = float.TryParse(parts[j], System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out vals[j]);
                    if (!parsed) { w.WriteLine("mat_ab\tFAILED unparsed " + item); continue; }
                    Renderer target = null;
                    foreach (var r in cha.GetComponentsInChildren<Renderer>(true)) if (r.gameObject.name == rname) { target = r; break; }
                    if (target == null) { w.WriteLine("mat_ab\t" + label + "\t" + rname + "\tno-renderer"); continue; }
                    var mats = target.materials;
                    if (index < 0 || index >= mats.Length || mats[index] == null) { w.WriteLine("mat_ab\t" + label + "\t" + rname + "\tno-material " + index + "/" + mats.Length); continue; }
                    var mat = mats[index];
                    if (!mat.HasProperty(prop)) { w.WriteLine("mat_ab\t" + label + "\t" + rname + "[" + index + "] " + mat.name + "\t" + prop + "\tno-property shader=" + (mat.shader == null ? "" : mat.shader.name)); continue; }
                    bool vec = parts.Length == 4;
                    Color wasC = vec ? mat.GetColor(prop) : Color.clear;
                    float wasF = vec ? 0f : mat.GetFloat(prop);
                    if (vec) mat.SetColor(prop, new Color(vals[0], vals[1], vals[2], vals[3])); else mat.SetFloat(prop, vals[0]);
                    string was = vec ? wasC.ToString("R") : R(wasF);
                    string now = vec ? mat.GetColor(prop).ToString("R") : R(mat.GetFloat(prop));
                    foreach (var v in views) {
                        if ((string)v[0] != matAbView) continue;
                        Vector3 c = (Vector3)v[1]; float size = (float)v[2];
                        camera.orthographicSize = size;
                        camera.transform.position = c + new Vector3(0f, 0f, 3f); camera.transform.LookAt(c);
                        camera.Render();
                        RenderTexture.active = rt; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
                        File.WriteAllBytes(output + ".shot-" + matAbView + "." + label + ".png", capture.EncodeToPNG());
                    }
                    if (vec) mat.SetColor(prop, wasC); else mat.SetFloat(prop, wasF);
                    string restored = vec ? mat.GetColor(prop).ToString("R") : R(mat.GetFloat(prop));
                    w.WriteLine("mat_ab\t" + label + "\t" + rname + "[" + index + "] " + mat.name + "\t" + prop + "\tshader=" + (mat.shader == null ? "" : mat.shader.name) + "\twas=" + was + "\tset=" + now + "\trestored=" + restored);
                }
            }
        }
        RenderTexture.active = previous; camera.targetTexture = null;
        foreach (var go in ladderParts) UnityEngine.Object.Destroy(go);
        UnityEngine.Object.Destroy(capture); UnityEngine.Object.Destroy(rt); UnityEngine.Object.Destroy(cameraObject);
    }
}
