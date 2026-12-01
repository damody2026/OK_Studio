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
            ChaControl cha = null; string error = null;
            try {
                studio.InitScene(false);
                var file = new ChaFileControl();
                if (!file.LoadCharaFile(card, byte.MaxValue, noLoadPng: true)) throw new Exception("Cannot read source character card: " + card);
                cha = file.parameter.sex == 0 ? Studio.AddObjectMale.Add(card).charInfo : Studio.AddObjectFemale.Add(card).charInfo;
                if (cha.expression != null) cha.expression.enabled = false;
                if (cha.fileStatus.coordinateType != 0 && !cha.ChangeCoordinateTypeAndReload((ChaFileDefine.CoordinateType)0)) throw new Exception("Outfit 0 reload rejected");
            } catch (Exception ex) { error = ex.ToString(); }
            if (error != null) { Save(new Dump { error = error }); continue; }
            yield return new WaitForSecondsRealtime(8f);
            float deadline = Time.realtimeSinceStartup + 60f;
            while (!cha.loadEnd && Time.realtimeSinceStartup < deadline) yield return null;
            yield return new WaitForEndOfFrame();
            try {
                WriteSceneLightSnapshot();
                WriteAllMaterialProperties(cha, ".material-props.tsv");
                WriteCollidersAndBones(cha, ".colliders.tsv");
                WriteWorldTransforms(cha, ".world.tsv");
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

    private static string SH(SphericalHarmonicsL2 sh) {
        var parts = new List<string>();
        for (int c = 0; c < 3; ++c) for (int k = 0; k < 9; ++k) parts.Add(R(sh[c, k]));
        return string.Join(",", parts.ToArray());
    }
}
