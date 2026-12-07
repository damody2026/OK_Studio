#include "KKRuntimeSharedMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

// xukmi/EyeWPlus (Vanilla Plus 1.3.1) recipe, before it is catalogued and selectable (Docs/ERROR_LOG.md 2026-12-08).
// Its two differences from Shader Forge/toon_eyew_lod0 are guarded separately, because on screen (a) is ~0.002:
//  (a) the ambient is the property _CustomAmbient (Color, [Gamma], 0.6667), converted by the shared rule
//      (Gamma || Type==0 -> sRGB to linear) to 0.40198 -- asserted as the value sent, never judged from a picture;
//  (b) the program writes alpha 1 under Blend One Zero: drawn translucent with opacity 1 (One Zero, no depth write,
//      queue Transparent-1), not AlphaComposite as the Forge eye white.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKRuntimeXukmiEyeWhiteAmbientTest,"OpenKoikatsu.Runtime.XukmiEyeWhite.CustomAmbient",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKRuntimeXukmiEyeWhiteAmbientTest::RunTest(const FString&){
 const FKKRuntimeShaderLayout* L=OKRuntimeSharedMaterialLayout(EKKRuntimeMaterialRecipe::XukmiEyeWhite);
 if(!TestNotNull(TEXT("XukmiEyeWhite layout"),L))return false;
 const FKKRuntimeShaderUniform* Ambient=L->Uniforms.FindByPredicate([](const FKKRuntimeShaderUniform& U){return U.Name==TEXT("_CustomAmbient");});
 if(!TestNotNull(TEXT("_CustomAmbient is a uniform of the program"),Ambient))return false;
 // Where the program reads it: r1.xyz=mad(cb0[2].xyz,0.6,cb0[13].xyz) (_LightColor0*0.6+_CustomAmbient).
 TestEqual(TEXT("_CustomAmbient cb"),Ambient->CB,0);
 TestEqual(TEXT("_CustomAmbient offset"),Ambient->Offset,208);
 TestTrue(TEXT("program reads _CustomAmbient (cb0[13]) in the ambient term"),OKRuntimeSharedMaterialProgram(EKKRuntimeMaterialRecipe::XukmiEyeWhite).Contains(TEXT("r1.xyz=mad(cb0[2].xyz,float3(asfloat(0x3f19999au),asfloat(0x3f19999au),asfloat(0x3f19999au)),cb0[13].xyz);")));
 TestTrue(TEXT("_CustomAmbient converted ([Gamma] Color)"),Ambient->Gamma);
 // Linear(0.6666667) = ((0.6666667+0.055)/1.055)^2.4 = 0.4019778; the Forge literal 0.4 must not pass.
 constexpr float Want=0.4019778f;
 const bool Value=FMath::IsNearlyEqual(Ambient->Default.R,Want,2e-6f)&&FMath::IsNearlyEqual(Ambient->Default.G,Want,2e-6f)&&FMath::IsNearlyEqual(Ambient->Default.B,Want,2e-6f);
 TestTrue(*FString::Printf(TEXT("_CustomAmbient sent %.7f,%.7f,%.7f, want %.7f"),Ambient->Default.R,Ambient->Default.G,Ambient->Default.B,Want),Value);
 return !HasAnyErrors();
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKRuntimeXukmiEyeWhiteBlendTest,"OpenKoikatsu.Runtime.XukmiEyeWhite.BlendOneZero",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKRuntimeXukmiEyeWhiteBlendTest::RunTest(const FString&){
 const auto R=EKKRuntimeMaterialRecipe::XukmiEyeWhite;
 const EBlendMode Blend=OKRuntimeSharedMaterialBlendMode(R);
 TestEqual(TEXT("XukmiEyeWhite blend mode is Translucent"),int32(Blend),int32(BLEND_Translucent));
 TestNotEqual(TEXT("XukmiEyeWhite is not AlphaComposite (the Forge eye white is)"),int32(Blend),int32(BLEND_AlphaComposite));
 TestEqual(TEXT("control: Forge eye white lod stays AlphaComposite"),int32(OKRuntimeSharedMaterialBlendMode(EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod)),int32(BLEND_AlphaComposite));
 // Translucent equals One Zero only when the opacity written is the constant 1.
 const FString Program=OKRuntimeSharedMaterialProgram(R);
 TestTrue(TEXT("program writes alpha 1"),Program.Contains(TEXT("o0.w=asfloat(0x3f800000u);")));
 int32 AlphaWrites=0;for(int32 At=Program.Find(TEXT("o0.w"));At!=INDEX_NONE;At=Program.Find(TEXT("o0.w"),ESearchCase::CaseSensitive,ESearchDir::FromStart,At+4))++AlphaWrites;
 TestEqual(TEXT("o0.w is written once"),AlphaWrites,1);
 TestFalse(TEXT("Cull Back: one-sided"),OKRuntimeSharedMaterialTwoSided(R));
 TestTrue(TEXT("varyings give v4 (world normal)"),OKRuntimeSharedMaterialVaryings(R).Contains(TEXT("v4=float4(wn,0);")));
 // Not selectable yet: kept out of the catalogue the crowd/street parent check walks.
 TestFalse(TEXT("not in OKRuntimeSharedMaterialRecipes() until its parents are baked"),OKRuntimeSharedMaterialRecipes().Contains(R));
 TestTrue(TEXT("no parent name until its parents are baked"),OKRuntimeSharedMaterialParentName(R).IsEmpty());
 return !HasAnyErrors();
}
#endif
