// Prints the original game's eye bone local transforms, for A line's
// `Docs/A_EYE_TX_PROBE_SPEC_20261212.md`. Gated on OK_KK_EYEBONE=1, so it costs
// nothing in every other run that loads this plugin dll.
//
// Why a separate file: KKCardShot.cs is 127 KB and other lines edit it; this
// probe answers one question and must not collide with that work.
//
// It finds bones by Transform NAME over every loaded Transform, so it needs no
// Assembly-CSharp types (no ChaControl reference) and compiles against the same
// assembly set KKCardShot.cs already uses.
//
// Timing (spec section 2): instead of guessing the one correct hook, it dumps at
// several frames after a character's bones first appear. A reader can then see
// whether the value is STABLE (= the shape result we want to compare) or is being
// moved by animation/gaze. Every line carries the frame and the time.
//
// Output: one tab-separated line per bone per sample, on BepInEx's logger, each
// prefixed `okeyebone` so a scan can key on it. Read it with
//   Tools/lua/lua.exe Tools/dump_scan.lua --file <log> --tag okeyebone --expect <N>
// and capture the log WITHOUT PowerShell's `2>` (it wraps at the console width).

using System;
using System.Collections;
using System.Collections.Generic;
using BepInEx;
using UnityEngine;

[BepInPlugin("openkoikatsu.kk-eye-bone-probe", "OpenKoikatsu KK Eye Bone Probe", "1.0.0")]
public sealed class EyeBoneProbe : BaseUnityPlugin {
  // The bones the spec asks for. `cf_J_Eye_tx_L` is the one under test (DST_HEAD[19],
  // and `cf_customhead.txt:51` says category 30 drives its pos.Y only). The rest are
  // the parent chain and the two controls that could supply a rival input.
  private static readonly string[] Bones = {
    "cf_J_Eye_tx_L", "cf_J_Eye_tx_R",
    "cf_J_Eye_rz_L", "cf_J_Eye_rz_R",
    "cf_J_Eye_txdam_L", "cf_J_Eye_txdam_R",
    "cf_J_Eye_tz",
    "cf_J_hitomi_tx_L", "cf_J_hitomi_tx_R",
    "cf_J_FaceBase",
  };

  // Frames after the bones first appear. Spread out so a stable value and an
  // animated one look different without needing a second run.
  private static readonly int[] SampleFrames = { 1, 2, 5, 10, 30, 60, 120, 300 };

  private void Awake() {
    if (Environment.GetEnvironmentVariable("OK_KK_EYEBONE") != "1") return;
    StartCoroutine(Run());
  }

  private IEnumerator Run() {
    Logger.LogInfo("okeyebone\tstart\twaiting for cf_J_Eye_tx_L to exist");
    // Wait for a character's bones to exist at all. No timeout cap other than this
    // count, so a run that never loads a character says so instead of hanging quietly.
    int waited = 0;
    while (Find("cf_J_Eye_tx_L") == null) {
      if (++waited > 36000) {   // ~10 min at 60 fps
        Logger.LogWarning("okeyebone\tABSENT\tcf_J_Eye_tx_L never appeared -- no character loaded?");
        yield break;
      }
      yield return null;
    }
    Logger.LogInfo("okeyebone\tfound\tframe=" + Time.frameCount);

    int previous = 0;
    foreach (int target in SampleFrames) {
      for (int i = previous; i < target; ++i) yield return null;
      previous = target;
      Dump(target);
    }
    Logger.LogInfo("okeyebone\tdone\tsamples=" + SampleFrames.Length + "\tbones=" + Bones.Length);
  }

  private void Dump(int sample) {
    foreach (string name in Bones) {
      Transform tf = Find(name);
      if (tf == null) {
        // An absent bone is a reading, not a gap to paper over: KK may not have it.
        Logger.LogInfo("okeyebone\tsample=" + sample + "\tbone=" + name + "\tABSENT");
        continue;
      }
      Vector3 p = tf.localPosition;
      Vector3 s = tf.localScale;
      Vector3 e = tf.localRotation.eulerAngles;
      Logger.LogInfo(
        "okeyebone\tsample=" + sample +
        "\tframe=" + Time.frameCount +
        "\tt=" + Time.timeSinceLevelLoad.ToString("F3") +
        "\tbone=" + name +
        "\tpos=" + F(p.x) + "," + F(p.y) + "," + F(p.z) +
        "\trotEuler=" + F(e.x) + "," + F(e.y) + "," + F(e.z) +
        "\tscl=" + F(s.x) + "," + F(s.y) + "," + F(s.z) +
        "\tparents=" + Parents(tf, 3));
    }
  }

  // Seven decimals: our side's values differ in the fourth (c07 -0.000802 vs
  // c08 +0.022782), so a shorter format would hide the quantity under test.
  private static string F(float v) { return v.ToString("F7", System.Globalization.CultureInfo.InvariantCulture); }

  private static string Parents(Transform tf, int levels) {
    List<string> chain = new List<string>();
    Transform at = tf.parent;
    for (int i = 0; i < levels && at != null; ++i) { chain.Add(at.name); at = at.parent; }
    if (chain.Count == 0) return "<root>";
    return string.Join(">", chain.ToArray());
  }

  // Name lookup over every loaded Transform. Reports a duplicate name rather than
  // silently taking the first: two characters in the scene would make every reading
  // ambiguous, and that is exactly the kind of thing a probe must not hide.
  private static Transform Find(string name) {
    Transform hit = null;
    int seen = 0;
    foreach (Transform tf in UnityEngine.Object.FindObjectsOfType<Transform>()) {
      if (tf.name != name) continue;
      ++seen;
      if (hit == null) hit = tf;
    }
    if (seen > 1) Debug.LogWarning("okeyebone\tAMBIGUOUS\tbone=" + name + "\tcount=" + seen);
    return hit;
  }
}
