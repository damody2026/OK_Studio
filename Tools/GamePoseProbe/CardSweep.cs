using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using UnityEngine;
using UnityEngine.Rendering;

// OK_PROBE_CARD_LIST=<file>: several cards in one CharaStudio instance. Each line is
//   <card path> TAB <output prefix> [TAB tpose]
// For each card the scene is cleared, the card added in outfit 0 and left 8 s to load, then written next to its prefix:
//   .json (Dump, error empty on success), .lights.tsv/.shader-globals.tsv (WriteSceneLightSnapshot),
//   .material-props.tsv (every renderer: the SH it is lit with, every material's keywords and every shader property),
//   .colliders.tsv (every DynamicBoneCollider and DynamicBone of the character), .world.tsv (world TRS of every transform).
// With "tpose" the body's cf_j_* joints are then held at the p_cf_body_bone prefab's locals (Animator, neck and eye look off)
// for 6 s while hair and accessory DynamicBones settle, and .tpose-world.tsv/.tpose-colliders.tsv are written.
// Only reads: no card, scene or configuration is saved. <list>.done is written when every card is finished.
public sealed partial class GamePoseProbe {
    private IEnumerator RunCardSweep() {
        string list = Environment.GetEnvironmentVariable("OK_PROBE_CARD_LIST");
        var studio = Singleton<Studio.Studio>.Instance;
        GameObject prefab = CommonLib.LoadAsset<GameObject>("chara/oo_base.unity3d", "p_cf_body_bone", false);
        var rest = new Dictionary<string, Transform>();
        if (prefab != null) foreach (Transform t in prefab.GetComponentsInChildren<Transform>(true)) if (!rest.ContainsKey(t.name)) rest[t.name] = t;
        try { WriteMaterialEditorShaders(list + ".me-shaders.tsv"); }
        catch (Exception ex) { File.WriteAllText(list + ".me-shaders.tsv", "error\t" + ex); }
        foreach (string line in File.ReadAllLines(list)) {
            if (line.Trim().Length == 0) continue;
            string[] cols = line.Split('\t');
            string card = cols[0];
            Environment.SetEnvironmentVariable("OK_GAME_POSE_OUTPUT", cols[1]);
            bool tpose = cols.Length > 2 && cols[2] == "tpose";
            ChaControl cha = null; Studio.OCIChar oci = null; string error = null;
            try {
                studio.InitScene(false);
                var file = new ChaFileControl();
                if (!file.LoadCharaFile(card, byte.MaxValue, noLoadPng: true)) throw new Exception("Cannot read source character card: " + card);
                oci = file.parameter.sex == 0 ? (Studio.OCIChar)Studio.AddObjectMale.Add(card) : Studio.AddObjectFemale.Add(card);
                cha = oci.charInfo;
                if (cha.expression != null) cha.expression.enabled = false;
                if (cha.fileStatus.coordinateType != 0 && !cha.ChangeCoordinateTypeAndReload((ChaFileDefine.CoordinateType)0)) throw new Exception("Outfit 0 reload rejected");
            } catch (Exception ex) { error = ex.ToString(); }
            if (error != null) { Save(new Dump { error = error }); continue; }
            yield return new WaitForSecondsRealtime(8f);
            // OK_PROBE_COORD=<n>: switch to outfit n the way Studio's outfit buttons do, then let plugins reapply.
            int coord;
            if (int.TryParse(Environment.GetEnvironmentVariable("OK_PROBE_COORD"), out coord) && coord != 0) {
                oci.SetCoordinateInfo((ChaFileDefine.CoordinateType)coord);
                yield return new WaitForSecondsRealtime(8f);
            }
            // OK_PROBE_BAREFOOT=1: both shoe slots (7 inner, 8 outer) to state 3 (off), as the reader's clothing
            // buttons do, so a barefoot reader shot has an original to compare with.
            if (Environment.GetEnvironmentVariable("OK_PROBE_BAREFOOT") == "1") {
                cha.SetClothesState(7, 3); cha.SetClothesState(8, 3);
                yield return new WaitForSecondsRealtime(2f);
            }
            // OK_PROBE_SET_FLOAT="<renderer name regex>|<property>|<value>;...": set a float on every material of the
            // matching renderers before anything is written (one material property changed against the original).
            string setFloats = Environment.GetEnvironmentVariable("OK_PROBE_SET_FLOAT");
            if (!string.IsNullOrEmpty(setFloats)) {
                using (var w = new StreamWriter(Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT") + ".set-float.tsv"))
                    foreach (string entry in setFloats.Split(';')) {
                        string[] f = entry.Split('|'); float value;
                        if (f.Length != 3 || !float.TryParse(f[2], System.Globalization.NumberStyles.Float, CultureInfo.InvariantCulture, out value)) { w.WriteLine("bad\t" + entry); continue; }
                        var re = new System.Text.RegularExpressions.Regex(f[0]);
                        foreach (Renderer r in cha.transform.GetComponentsInChildren<Renderer>(true)) {
                            if (!re.IsMatch(r.name)) continue;
                            foreach (Material m in r.materials) {
                                if (!m.HasProperty(f[1])) { w.WriteLine("missing\t" + r.name + "\t" + m.name + "\t" + f[1]); continue; }
                                w.WriteLine("set\t" + r.name + "\t" + m.name + "\t" + f[1] + "\t" + m.GetFloat(f[1]).ToString("R") + "\t" + value.ToString("R"));
                                m.SetFloat(f[1], value);
                            }
                        }
                    }
                yield return new WaitForSecondsRealtime(1f);
            }
            float deadline = Time.realtimeSinceStartup + 60f;
            while (!cha.loadEnd && Time.realtimeSinceStartup < deadline) yield return null;
            yield return new WaitForEndOfFrame();
            try {
                WriteSceneLightSnapshot();
                WriteAllMaterialProperties(cha, ".material-props.tsv");
                WriteCollidersAndBones(cha, ".colliders.tsv");
                WriteWorldTransforms(cha, ".world.tsv");
                WriteClothesSlots(cha, ".clothes.tsv");
                if (Environment.GetEnvironmentVariable("OK_PROBE_SHOT") == "1") ShootFront(cha);
            } catch (Exception ex) { error = ex.ToString(); }
            if (tpose && error == null) {
                if (prefab == null) error = "p_cf_body_bone prefab missing";
                else {
                    cha.animBody.enabled = false;
                    if (cha.neckLookCtrl != null) cha.neckLookCtrl.enabled = false;
                    if (cha.eyeLookCtrl != null) cha.eyeLookCtrl.enabled = false;
                    int held = 0;
                    // Coroutines resume after Update and before LateUpdate: DynamicBone solves every frame on the held pose.
                    for (float until = Time.realtimeSinceStartup + 6f; Time.realtimeSinceStartup < until; ) {
                        held += HoldTPose(cha, rest);
                        yield return null;
                    }
                    yield return new WaitForEndOfFrame();
                    try {
                        WriteWorldTransforms(cha, ".tpose-world.tsv");
                        WriteCollidersAndBones(cha, ".tpose-colliders.tsv");
                        if (held == 0) error = "no cf_j_ joint was held";
                        // OK_PROBE_TPOSE_SHOT=1: the same views again on the held T-pose, as <prefix>.tpose.shot-*.png, so a
                        // reader shot in T-pose has an original in the same pose (the views above are of Studio's loaded
                        // pose; HsinHead1202's fur-ball reference was, and the reader's idle frame is not that pose).
                        else if (Environment.GetEnvironmentVariable("OK_PROBE_SHOT") == "1" && Environment.GetEnvironmentVariable("OK_PROBE_TPOSE_SHOT") == "1") {
                            string prefix = Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT");
                            Environment.SetEnvironmentVariable("OK_GAME_POSE_OUTPUT", prefix + ".tpose");
                            try { ShootFront(cha); } finally { Environment.SetEnvironmentVariable("OK_GAME_POSE_OUTPUT", prefix); }
                        }
                    } catch (Exception ex) { error = ex.ToString(); }
                }
            }
            Save(new Dump { error = error ?? "", clip = "card sweep" + (tpose ? " + T-pose" : "") });
        }
        try { studio.InitScene(false); } catch (Exception) { }
        File.WriteAllText(list + ".done", "done");
    }

    // The joints the Animator drives, back to the prefab's locals. cf_s_* (shape) bones stay ChaControl's.
    private static int HoldTPose(ChaControl cha, Dictionary<string, Transform> rest) {
        int n = 0;
        foreach (Transform t in cha.objBodyBone.GetComponentsInChildren<Transform>(true)) {
            if (!t.name.StartsWith("cf_j_", StringComparison.Ordinal)) continue;
            Transform r;
            if (!rest.TryGetValue(t.name, out r)) continue;
            t.localPosition = r.localPosition; t.localRotation = r.localRotation; ++n;
        }
        return n;
    }

    private static string R(float v) { return v.ToString("R", CultureInfo.InvariantCulture); }

    // Which list row each clothes slot really loaded, and the flags ChaControl derived from them (notShorts comes from
    // the bra row's Coordinate, ChaControl.ChangeClothesBra): what the reader's clothes rules must agree with.
    private static void WriteClothesSlots(ChaControl cha, string suffix) {
        using (var w = new StreamWriter(Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT") + suffix)) {
            w.WriteLine("flags\tnotBra=" + cha.notBra + "\tnotBot=" + cha.notBot + "\tnotShorts=" + cha.notShorts);
            w.WriteLine("kind\tcard_id\tinfo_id\tinfo_name\tcoordinate\tmain_ab\tmain_data\tobj_active\tstate");
            for (int k = 0; k < cha.objClothes.Length; ++k) {
                var info = k < cha.infoClothes.Length ? cha.infoClothes[k] : null;
                var obj = cha.objClothes[k];
                w.WriteLine(k + "\t" + cha.nowCoordinate.clothes.parts[k].id + "\t" + (info == null ? "" : info.Id.ToString()) + "\t" + (info == null ? "" : info.Name)
                    + "\t" + (info == null ? "" : info.GetInfo(ChaListDefine.KeyType.Coordinate)) + "\t" + (info == null ? "" : info.GetInfo(ChaListDefine.KeyType.MainAB))
                    + "\t" + (info == null ? "" : info.GetInfo(ChaListDefine.KeyType.MainData)) + "\t" + (obj == null ? "null" : obj.activeSelf.ToString())
                    + "\t" + (k < cha.fileStatus.clothesState.Length ? cha.fileStatus.clothesState[k].ToString() : ""));
            }
        }
    }

    private static void WriteWorldTransforms(ChaControl cha, string suffix) {
        using (var w = new StreamWriter(Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT") + suffix)) {
            w.WriteLine("name\tpath\tposition\trotation\tlossyScale");
            foreach (Transform t in cha.transform.GetComponentsInChildren<Transform>(true))
                w.WriteLine(t.name + "\t" + PathOf(t) + "\t" + t.position.ToString("R") + "\t" + t.rotation.ToString("R") + "\t" + t.lossyScale.ToString("R"));
        }
    }

    private static void WriteCollidersAndBones(ChaControl cha, string suffix) {
        using (var w = new StreamWriter(Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT") + suffix)) {
            w.WriteLine("collider\tname\tpath\tenabled\tcenter\tradius\theight\tdirection\tbound\tworldCenter\tposition\trotation\tlossyScale");
            foreach (DynamicBoneCollider c in cha.GetComponentsInChildren<DynamicBoneCollider>(true)) {
                var t = c.transform;
                w.WriteLine("collider\t" + c.name + "\t" + PathOf(t) + "\t" + c.enabled + "\t" + c.m_Center.ToString("R") + "\t" + R(c.m_Radius) + "\t" + R(c.m_Height) + "\t" +
                    c.m_Direction + "\t" + c.m_Bound + "\t" + t.TransformPoint(c.m_Center).ToString("R") + "\t" + t.position.ToString("R") + "\t" + t.rotation.ToString("R") + "\t" + t.lossyScale.ToString("R"));
            }
            w.WriteLine("dynamicbone\tpath\tenabled\troot\tgravity\tforce\tradius\tcolliders");
            foreach (DynamicBone d in cha.GetComponentsInChildren<DynamicBone>(true)) {
                var names = new List<string>();
                if (d.m_Colliders != null) foreach (var c in d.m_Colliders) names.Add(c == null ? "null" : c.name);
                w.WriteLine("dynamicbone\t" + PathOf(d.transform) + "\t" + d.enabled + "\t" + (d.m_Root == null ? "" : PathOf(d.m_Root)) + "\t" +
                    d.m_Gravity.ToString("R") + "\t" + d.m_Force.ToString("R") + "\t" + R(d.m_Radius) + "\t" + string.Join(",", names.ToArray()));
            }
        }
    }

    private static void WriteAllMaterialProperties(ChaControl cha, string suffix) {
        using (var w = new StreamWriter(Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT") + suffix)) {
            w.WriteLine("ambient\tmode\t" + RenderSettings.ambientMode + "\tintensity\t" + R(RenderSettings.ambientIntensity) + "\tlight\t" + RenderSettings.ambientLight.ToString("R") +
                "\tsky\t" + RenderSettings.ambientSkyColor.ToString("R") + "\tequator\t" + RenderSettings.ambientEquatorColor.ToString("R") + "\tground\t" + RenderSettings.ambientGroundColor.ToString("R") +
                "\tcolorSpace\t" + QualitySettings.activeColorSpace);
            w.WriteLine("ambientProbe\t" + SH(RenderSettings.ambientProbe));
            // OK_PROBE_DUMP_TEX=<regex on material name>: also write those materials' textures as PNG (alpha kept as stored).
            string pattern = Environment.GetEnvironmentVariable("OK_PROBE_DUMP_TEX");
            var dump = string.IsNullOrEmpty(pattern) ? null : new System.Text.RegularExpressions.Regex(pattern);
            foreach (Renderer r in cha.GetComponentsInChildren<Renderer>(true)) {
                var skin = r as SkinnedMeshRenderer; var filter = r.GetComponent<MeshFilter>();
                var mesh = skin != null ? skin.sharedMesh : filter != null ? filter.sharedMesh : null;
                string path = PathOf(r.transform);
                SphericalHarmonicsL2 sh;
                LightProbes.GetInterpolatedProbe(r.bounds.center, r, out sh);
                w.WriteLine("renderer\t" + path + "\t" + (mesh == null ? "" : mesh.name) + "\t" + r.enabled + "\t" + r.gameObject.activeInHierarchy + "\t" + r.lightProbeUsage + "\t" + SH(sh));
                var mats = r.sharedMaterials;
                for (int m = 0; m < mats.Length; ++m) {
                    var mat = mats[m];
                    if (mat == null) { w.WriteLine("material\t" + path + "\t" + m + "\tnull"); continue; }
                    var shader = mat.shader;
                    w.WriteLine("material\t" + path + "\t" + m + "\t" + mat.name + "\t" + (shader == null ? "" : shader.name) + "\t" + mat.renderQueue + "\t" + string.Join(" ", mat.shaderKeywords));
                    if (shader == null) continue;
                    int count = shader.GetPropertyCount();
                    for (int i = 0; i < count; ++i) {
                        string name = shader.GetPropertyName(i); var type = shader.GetPropertyType(i); string value;
                        switch (type) {
                            case ShaderPropertyType.Color: value = mat.GetColor(name).ToString("R"); break;
                            case ShaderPropertyType.Vector: value = mat.GetVector(name).ToString("R"); break;
                            case ShaderPropertyType.Float: case ShaderPropertyType.Range: value = R(mat.GetFloat(name)); break;
                            case ShaderPropertyType.Texture:
                                var tex = mat.GetTexture(name);
                                value = (tex == null ? "null" : tex.name + ":" + tex.width + "x" + tex.height) + "\t" + mat.GetTextureScale(name).ToString("R") + "\t" + mat.GetTextureOffset(name).ToString("R");
                                if (tex != null && dump != null && dump.IsMatch(mat.name)) value += "\t" + DumpTexture(tex, suffix + "." + r.name + "." + m + name + ".png");
                                break;
                            default: value = "?"; break;
                        }
                        w.WriteLine("prop\t" + path + "\t" + m + "\t" + name + "\t" + type + "\t" + value);
                    }
                }
            }
        }
    }

    // MaterialEditor's LoadedShaders after its LoadXML: every registered name and whether MaterialAPI.SetShader can use it
    // (a null Shader is "Could not load shader:"). The ground truth for which ME shader switches the game applies.
    private static void WriteMaterialEditorShaders(string file) {
        System.Type baseType = null;
        foreach (var asm in AppDomain.CurrentDomain.GetAssemblies()) {
            baseType = asm.GetType("MaterialEditorAPI.MaterialEditorPluginBase", false);
            if (baseType != null) break;
        }
        if (baseType == null) throw new Exception("MaterialEditorPluginBase not found");
        var field = baseType.GetField("LoadedShaders", System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Static);
        var dict = (IDictionary)field.GetValue(null);
        using (var w = new StreamWriter(file)) {
            w.WriteLine("name\tloaded\tshaderName\tisSupported\trenderQueue");
            foreach (DictionaryEntry e in dict) {
                object data = e.Value; Shader shader = null; object queue = null;
                if (data != null) {
                    var t = data.GetType();
                    var sp = t.GetProperty("Shader"); var sf = t.GetField("Shader");
                    shader = (sp != null ? sp.GetValue(data, null) : sf != null ? sf.GetValue(data) : null) as Shader;
                    var qp = t.GetProperty("RenderQueue"); var qf = t.GetField("RenderQueue");
                    queue = qp != null ? qp.GetValue(data, null) : qf != null ? qf.GetValue(data) : null;
                }
                bool loaded = shader != null;
                w.WriteLine(e.Key + "\t" + loaded + "\t" + (loaded ? shader.name : "") + "\t" + (loaded ? shader.isSupported.ToString() : "") + "\t" + (queue ?? ""));
            }
        }
    }

    private static void ShootLegsPerspective(ChaControl cha, Bounds bounds) {
        float span;
        if (!float.TryParse(Environment.GetEnvironmentVariable("OK_PROBE_LEGS_SPAN"), System.Globalization.NumberStyles.Float, CultureInfo.InvariantCulture, out span)) span = 0.92f;
        // OK_PROBE_LEGS_PITCHES="0,55,65": the pitches (default 0 and 55, named front / oblique; others by number).
        // OK_PROBE_LEGS_TARGET_Y=f: aim at f of the figure's height above its soles instead of the bounds centre, to put
        // the camera where the card reader's orbit camera was (focus height, distance from span).
        var pitches = new List<float>();
        foreach (string p in (Environment.GetEnvironmentVariable("OK_PROBE_LEGS_PITCHES") ?? "0,55").Split(',')) {
            float v; if (float.TryParse(p.Trim(), System.Globalization.NumberStyles.Float, CultureInfo.InvariantCulture, out v)) pitches.Add(v);
        }
        Vector3 target = bounds.center; float ty;
        if (float.TryParse(Environment.GetEnvironmentVariable("OK_PROBE_LEGS_TARGET_Y"), System.Globalization.NumberStyles.Float, CultureInfo.InvariantCulture, out ty))
            target = new Vector3(bounds.center.x, bounds.min.y + bounds.size.y * ty, bounds.center.z);
        ShootPerspective(bounds, target, span, pitches.ToArray(), ".shot-legs-", ".legs.tsv");
    }

    // OK_PROBE_FEET=1: the feet alone (visible height 0.22 of the figure, aimed 5% of its height above the soles),
    // level and from 40 / 55 / 65 degrees above: .shot-feet-<pitch>.png.
    private static void ShootFeetPerspective(ChaControl cha, Bounds bounds) {
        var feet = new Vector3(bounds.center.x, bounds.min.y + bounds.size.y * 0.05f, bounds.center.z);
        ShootPerspective(bounds, feet, 0.22f, new[] { 0f, 40f, 55f, 65f }, ".shot-feet-", ".feet.tsv");
    }

    private static void ShootPerspective(Bounds bounds, Vector3 target, float span, float[] pitches, string prefix, string table) {
        string output = Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT");
        const int W = 1600, H = 1000; const float fov = 30f;
        float dist = span * bounds.size.y * 0.5f / Mathf.Tan(fov * 0.5f * Mathf.Deg2Rad);
        AmplifyColorBase grade = Camera.main == null ? null : Camera.main.GetComponent<AmplifyColorBase>();
        var render = typeof(AmplifyColorBase).GetMethod("OnRenderImage", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);
        var cameraObject = new GameObject("OpenKoikatsu legs camera");
        var camera = cameraObject.AddComponent<Camera>();
        if (Camera.main != null) camera.CopyFrom(Camera.main);
        camera.orthographic = false; camera.fieldOfView = fov; camera.clearFlags = CameraClearFlags.SolidColor; camera.backgroundColor = Color.gray;
        // OK_PROBE_LEGS_ORTHO=1: orthographic (visible height span x figure height), so only the pitch decides what is
        // in front: compares with the card reader's orthographic camera without matching positions or lenses.
        if (Environment.GetEnvironmentVariable("OK_PROBE_LEGS_ORTHO") == "1") { camera.orthographic = true; camera.orthographicSize = span * bounds.size.y * 0.5f; }
        camera.nearClipPlane = 0.05f; camera.farClipPlane = 100f;
        var rt = new RenderTexture(W, H, 24); camera.targetTexture = rt;
        var capture = new Texture2D(W, H, TextureFormat.RGB24, false);
        var previous = RenderTexture.active;
        using (var w = new StreamWriter(output + table)) {
            w.WriteLine("fov\t" + fov); w.WriteLine("span\t" + span.ToString("R")); w.WriteLine("distance\t" + dist.ToString("R"));
            w.WriteLine("figure_height\t" + bounds.size.y.ToString("R")); w.WriteLine("graded\t" + (grade != null && grade.enabled));
        }
        foreach (float pitchDeg in pitches) {
            float pitch = pitchDeg * Mathf.Deg2Rad;
            camera.transform.position = target + new Vector3(0f, dist * Mathf.Sin(pitch), dist * Mathf.Cos(pitch)); camera.transform.LookAt(target);
            camera.Render();
            string name = output + prefix + (prefix == ".shot-legs-" && pitchDeg == 0f ? "front" : prefix == ".shot-legs-" && pitchDeg == 55f ? "oblique" : ((int)pitchDeg).ToString());
            RenderTexture src = rt;
            RenderTexture graded = null;
            if (grade != null && grade.enabled) {
                graded = RenderTexture.GetTemporary(W, H, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
                render.Invoke(grade, new object[] { rt, graded }); src = graded; name += ".graded";
            }
            RenderTexture.active = src; capture.ReadPixels(new Rect(0, 0, W, H), 0, 0); capture.Apply();
            File.WriteAllBytes(name + ".png", capture.EncodeToPNG());
            if (graded != null) RenderTexture.ReleaseTemporary(graded);
        }
        RenderTexture.active = previous; camera.targetTexture = null;
        UnityEngine.Object.Destroy(capture); UnityEngine.Object.Destroy(rt); UnityEngine.Object.Destroy(cameraObject);
    }

    private sealed class ShotView {
        public readonly string name; public readonly Vector3 center; public readonly float size, pitch, yaw;
        public ShotView(string name, Vector3 center, float size, float pitch, float yaw = 0f) { this.name = name; this.center = center; this.size = size; this.pitch = pitch; this.yaw = yaw; }
    }

    // OK_PROBE_SHOT=1: orthographic front views on gray with the scene's lights, .shot-full.png and .shot-torso.png (900x1080).
    private static void ShootFront(ChaControl cha) {
        Bounds bounds = new Bounds(cha.transform.position, Vector3.zero);
        foreach (Renderer r in cha.transform.GetComponentsInChildren<Renderer>())
            if (r.enabled && r.gameObject.activeInHierarchy) bounds.Encapsulate(r.bounds);
        var views = new List<ShotView> {
            new ShotView("full", bounds.center, bounds.size.y * 0.55f, 0f),
            new ShotView("torso", new Vector3(bounds.center.x, bounds.min.y + bounds.size.y * 0.62f, bounds.center.z), bounds.size.y * 0.2f, 0f) };
        // OK_PROBE_SHIN=1: the shins alone, level and from 55 degrees above (the socks' weave seen at a grazing angle).
        // Same render, lights and frame size; only the camera's pitch differs.
        if (Environment.GetEnvironmentVariable("OK_PROBE_SHIN") == "1") {
            var shin = new Vector3(bounds.center.x, bounds.min.y + bounds.size.y * 0.16f, bounds.center.z);
            views.Add(new ShotView("shin-front", shin, bounds.size.y * 0.12f, 0f));
            views.Add(new ShotView("shin-oblique", shin, bounds.size.y * 0.12f, 55f));
        }
        // OK_PROBE_LEGS=1: perspective 1600x1000 (vertical FOV 30), the whole figure in frame, level and from 55 degrees
        // above. OK_PROBE_LEGS_SPAN = visible height at the figure as a fraction of its height (default 0.92: a sock
        // about 32 px wide, what a 1-on-1 scene gives the same sock). Matches how the reader's own camera sees a leg.
        // OK_PROBE_BACK=1: the torso view again from behind and from both sides (shot-torso-back/-left/-right.png), the
        // camera turned about the vertical axis through the same centre (clothes through the breast seen from the side,
        // 2026-12-21). Yaw 90 looks from the character's left (+x), 270 from her right.
        if (Environment.GetEnvironmentVariable("OK_PROBE_BACK") == "1") {
            var torso = views[1];
            views.Add(new ShotView("torso-back", torso.center, torso.size, 0f, 180f));
            views.Add(new ShotView("torso-left", torso.center, torso.size, 0f, 90f));
            views.Add(new ShotView("torso-right", torso.center, torso.size, 0f, 270f));
        }
        // OK_PROBE_FACE=1: the head alone, from the front, turned 35 degrees, from 15 degrees below, and from the front with every directional light turned 70 degrees, then the same four
        // with the face's _LineMask and _NormalMapDetail taken off (.shot-face*-nodetail): what differs between the two is
        // what the card's face detail draws. The cameras go to .face-views.tsv (Unity metres, half the visible height).
        Dictionary<Transform, Quaternion> turned = null;
        Material faceMaterial = null; Texture faceLine = null, faceNormal = null;
        if (Environment.GetEnvironmentVariable("OK_PROBE_FACE") == "1" && cha.rendFace != null) {
            faceMaterial = cha.rendFace.material; faceLine = faceMaterial.GetTexture("_LineMask"); faceNormal = faceMaterial.GetTexture("_NormalMapDetail");
            // The skinned face's bounds are the whole figure's (its centre is at the hips): the head's own joint.
            Vector3 head = Vector3.zero; bool found = false;
            foreach (Transform t in cha.GetComponentsInChildren<Transform>(true)) if (t.name == "cf_J_FaceBase") { head = t.position; found = true; break; }
            if (!found) throw new Exception("no cf_J_FaceBase to aim the face views at");
            using (var w = new StreamWriter(Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT") + ".face-views.tsv"))
                foreach (string bare in new[] { "", "-nodetail" })
                    foreach (var turn in new[] { new { name = "face", pitch = 0f, yaw = 0f }, new { name = "face-side", pitch = 0f, yaw = 35f }, new { name = "face-low", pitch = -15f, yaw = 0f }, new { name = "face-lit", pitch = 0f, yaw = 0f } }) {
                        views.Add(new ShotView(turn.name + bare, head, 0.17f, turn.pitch, turn.yaw));
                        w.WriteLine("view\t" + turn.name + bare + "\t" + R(head.x) + "," + R(head.y) + "," + R(head.z) + "\t" + R(0.17f) + "\t" + R(turn.pitch) + "\t" + R(turn.yaw));
                    }
        }
        // OK_PROBE_BAKE=<renderer name>[;...]: each such SkinnedMeshRenderer's BakeMesh (blend shapes + skinning) as
        // world points, .baked-<name>.tsv (header: shared mesh name and vertex count). The numeric side of the shots:
        // which mesh's vertices differ when two renders do (2026-12-21, the jacket and the body under it).
        string bake = Environment.GetEnvironmentVariable("OK_PROBE_BAKE");
        if (!string.IsNullOrEmpty(bake)) {
            string bakeOut = Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT");
            var wanted = bake.Split(';');
            foreach (var skin in cha.transform.GetComponentsInChildren<SkinnedMeshRenderer>(true)) {
                if (Array.IndexOf(wanted, skin.name) < 0 || skin.sharedMesh == null) continue;
                var baked = new Mesh(); skin.BakeMesh(baked);
                Vector3[] bp = baked.vertices; Transform tr = skin.transform;
                using (var w = new StreamWriter(bakeOut + ".baked-" + skin.name + ".tsv")) {
                    w.WriteLine("# mesh=" + skin.sharedMesh.name + " vertices=" + bp.Length + " shared=" + skin.sharedMesh.vertexCount + " active=" + skin.gameObject.activeInHierarchy + " lossyScale=" + tr.lossyScale.ToString("R") +
                        " quality=" + skin.quality + " qualitySettings.skinWeights=" + QualitySettings.skinWeights + " qualityLevel=" + QualitySettings.GetQualityLevel() + " updateWhenOffscreen=" + skin.updateWhenOffscreen);
                    for (int i = 0; i < bp.Length; i++) {
                        Vector3 wp = tr.position + tr.rotation * bp[i];
                        w.WriteLine(i + "\t" + wp.x.ToString("R") + "\t" + wp.y.ToString("R") + "\t" + wp.z.ToString("R"));
                    }
                }
                UnityEngine.Object.Destroy(baked);
            }
        }
        if (Environment.GetEnvironmentVariable("OK_PROBE_LEGS") == "1") ShootLegsPerspective(cha, bounds);
        if (Environment.GetEnvironmentVariable("OK_PROBE_FEET") == "1") ShootFeetPerspective(cha, bounds);
        var cameraObject = new GameObject("OpenKoikatsu sweep camera");
        var camera = cameraObject.AddComponent<Camera>();
        if (Camera.main != null) camera.CopyFrom(Camera.main);
        camera.orthographic = true; camera.clearFlags = CameraClearFlags.SolidColor; camera.backgroundColor = Color.gray;
        camera.nearClipPlane = 0.01f; camera.farClipPlane = 100f;
        var target = new RenderTexture(900, 1080, 24); camera.targetTexture = target;
        var capture = new Texture2D(900, 1080, TextureFormat.RGB24, false);
        var previous = RenderTexture.active;
        string output = Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT");
        // Camera.CopyFrom does not copy components: this camera has no AmplifyColorEffect, so .shot-*.png is the
        // scene before Studio's display grade. .shot-*.graded.png runs the main camera's own grade (OnRenderImage)
        // over the same frame: what the Studio screen shows. Its LUT and the numeric oracle go to .grade.tsv and
        // .grade-linear-*.rgba32f (StudioVisualAudit.cs WriteStudioGradeSamples).
        AmplifyColorBase grade = Camera.main == null ? null : Camera.main.GetComponent<AmplifyColorBase>();
        if (grade != null) {
            using (var w = new StreamWriter(output + ".grade.tsv")) {
                w.WriteLine("enabled\t" + grade.enabled); w.WriteLine("blend\t" + grade.BlendAmount.ToString("R"));
                w.WriteLine("exposure\t" + grade.Exposure.ToString("R")); w.WriteLine("tonemapper\t" + grade.Tonemapper);
                w.WriteLine("lut\t" + (grade.LutTexture == null ? "null" : grade.LutTexture.name));
                w.WriteLine("lut_blend\t" + (grade.LutBlendTexture == null ? "null" : grade.LutBlendTexture.name));
            }
            if (grade.enabled) WriteStudioGradeSamples(grade, output);
        }
        var render = typeof(AmplifyColorBase).GetMethod("OnRenderImage", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);
        foreach (var v in views) {
            camera.orthographicSize = v.size;
            if (faceMaterial != null) {
                bool lit = v.name.StartsWith("face-lit", StringComparison.Ordinal);
                if (turned == null) { turned = new Dictionary<Transform, Quaternion>(); foreach (var l in UnityEngine.Object.FindObjectsOfType<Light>()) if (l.type == LightType.Directional) turned[l.transform] = l.transform.rotation; }
                foreach (var l in turned) l.Key.rotation = lit ? Quaternion.AngleAxis(70f, Vector3.up) * l.Value : l.Value;
                bool bare = v.name.EndsWith("-nodetail", StringComparison.Ordinal);
                faceMaterial.SetTexture("_LineMask", bare ? null : faceLine); faceMaterial.SetTexture("_NormalMapDetail", bare ? null : faceNormal);
            }
            float pitch = v.pitch * Mathf.Deg2Rad;
            float yaw = v.yaw * Mathf.Deg2Rad;
            camera.transform.position = v.center + new Vector3(3f * Mathf.Cos(pitch) * Mathf.Sin(yaw), 3f * Mathf.Sin(pitch), 3f * Mathf.Cos(pitch) * Mathf.Cos(yaw)); camera.transform.LookAt(v.center);
            camera.Render(); RenderTexture.active = target;
            capture.ReadPixels(new Rect(0, 0, 900, 1080), 0, 0); capture.Apply();
            File.WriteAllBytes(output + ".shot-" + v.name + ".png", capture.EncodeToPNG());
            if (grade != null && grade.enabled) {
                var graded = RenderTexture.GetTemporary(900, 1080, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
                render.Invoke(grade, new object[] { target, graded });
                RenderTexture.active = graded;
                capture.ReadPixels(new Rect(0, 0, 900, 1080), 0, 0); capture.Apply();
                File.WriteAllBytes(output + ".shot-" + v.name + ".graded.png", capture.EncodeToPNG());
                RenderTexture.active = target; RenderTexture.ReleaseTemporary(graded);
            }
        }
        if (turned != null) foreach (var l in turned) l.Key.rotation = l.Value;
        if (faceMaterial != null) { faceMaterial.SetTexture("_LineMask", faceLine); faceMaterial.SetTexture("_NormalMapDetail", faceNormal); }
        RenderTexture.active = previous; camera.targetTexture = null;
        UnityEngine.Object.Destroy(capture); UnityEngine.Object.Destroy(target); UnityEngine.Object.Destroy(cameraObject);
    }

    // Linear blit: RGB of an sRGB texture comes out linear, alpha is the stored value either way.
    private static string DumpTexture(Texture tex, string suffix) {
        string file = Environment.GetEnvironmentVariable("OK_GAME_POSE_OUTPUT") + suffix;
        var rt = RenderTexture.GetTemporary(tex.width, tex.height, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.Linear);
        var prev = RenderTexture.active;
        Graphics.Blit(tex, rt); RenderTexture.active = rt;
        var png = new Texture2D(tex.width, tex.height, TextureFormat.RGBA32, false, true);
        png.ReadPixels(new Rect(0, 0, tex.width, tex.height), 0, 0); png.Apply();
        File.WriteAllBytes(file, png.EncodeToPNG());
        RenderTexture.active = prev; UnityEngine.Object.Destroy(png); RenderTexture.ReleaseTemporary(rt);
        return Path.GetFileName(file);
    }

    private static string SH(SphericalHarmonicsL2 sh) {
        var parts = new List<string>();
        for (int c = 0; c < 3; ++c) for (int k = 0; k < 9; ++k) parts.Add(R(sh[c, k]));
        return string.Join(",", parts.ToArray());
    }
}
