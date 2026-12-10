#include "KKRuntimeSharedMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"
#include "Materials/MaterialInterface.h"

// xukmi/EyeWPlus (Vanilla Plus 1.3.1) recipe: catalogued, parents baked, selected by shader name (Docs/ERROR_LOG.md 2026-12-08).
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
 // Catalogued with its parent (baked into the current roots with -MissingOnly, Docs/ERROR_LOG.md 2026-12-08).
 TestTrue(TEXT("in OKRuntimeSharedMaterialRecipes()"),OKRuntimeSharedMaterialRecipes().Contains(R));
 TestEqual(TEXT("parent name"),OKRuntimeSharedMaterialParentName(R),FString(TEXT("M_XukmiEyeWhite")));
 return !HasAnyErrors();
}

// Selected by the material's shader name: xukmi/EyeWPlus (any case) -> XukmiEyeWhite. Controls: the Forge eye white
// keeps its own recipe, and EyewPlusTess (also a vertex displacement, another program) is not taken for it.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKRuntimeXukmiEyeWhiteDispatchTest,"OpenKoikatsu.Runtime.XukmiEyeWhite.Dispatch",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKRuntimeXukmiEyeWhiteDispatchTest::RunTest(const FString&){
 auto RecipeOf=[](const TCHAR* Shader){FKKRuntimeMaterialPart P;P.ShaderKind=0;P.Unlit=1;P.EyeDraw=0;P.Blend=TEXT("translucent");P.Role=TEXT("head");
  P.SourceMetadataJson=FString::Printf(TEXT("{\"schema\":1,\"material\":{\"shader\":\"%s\"}}"),Shader);return int32(OKRuntimeSharedMaterialRecipe(P));};
 const int32 X=int32(EKKRuntimeMaterialRecipe::XukmiEyeWhite);
 TestEqual(TEXT("xukmi/EyeWPlus"),RecipeOf(TEXT("xukmi/EyeWPlus")),X);
 TestEqual(TEXT("xukmi/eyewplus (case)"),RecipeOf(TEXT("xukmi/eyewplus")),X);
 TestEqual(TEXT("control: Shader Forge/toon_eyew_lod0 stays ForgeEyeWhiteLod"),RecipeOf(TEXT("Shader Forge/toon_eyew_lod0")),int32(EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod));
 TestNotEqual(TEXT("control: xukmi/EyewPlusTess is not this program"),RecipeOf(TEXT("xukmi/EyewPlusTess")),X);
 return !HasAnyErrors();
}

// The crowd/street order (eyeball white just before the iris) asks OKRuntimeSharedMaterialIsEyeWhite/IsIris. Checked
// against every catalogued recipe's parent name, so the next eye-white or iris recipe cannot be left out of them the way
// XukmiEyeWhite first was: a parent named M_*EyeWhite or M_*EyeWhiteLod is an eye white, M_*Eye an iris, and nothing
// else is either. Control: the rule finds some of each (a name change that matched nothing would pass otherwise).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKRuntimeEyeRecipeListsTest,"OpenKoikatsu.Runtime.XukmiEyeWhite.EyeRecipeLists",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKRuntimeEyeRecipeListsTest::RunTest(const FString&){
 int32 Whites=0,Irises=0;
 for(const auto R:OKRuntimeSharedMaterialRecipes()){
  const FString Name=OKRuntimeSharedMaterialParentName(R);
  const bool White=Name.EndsWith(TEXT("EyeWhite"))||Name.EndsWith(TEXT("EyeWhiteLod")),Iris=Name.EndsWith(TEXT("Eye"));
  Whites+=White;Irises+=Iris;
  TestEqual(*FString::Printf(TEXT("%s is an eye white"),*Name),OKRuntimeSharedMaterialIsEyeWhite(R),White);
  TestEqual(*FString::Printf(TEXT("%s is an iris"),*Name),OKRuntimeSharedMaterialIsIris(R),Iris);
 }
 TestEqual(TEXT("eye-white parents found"),Whites,5);
 TestEqual(TEXT("iris parents found"),Irises,3);
 return !HasAnyErrors();
}

// The parent is baked into every root that draws now (street, HG, Studio). Asserted by name: the loader walks the
// recipe's fallback chain, so a missing M_XukmiEyeWhite could come back as another parent. Control: a root that does
// not exist gives none, so a pass is not the loader answering for any root.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKRuntimeXukmiEyeWhiteParentsTest,"OpenKoikatsu.Runtime.XukmiEyeWhite.ParentsBaked",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKRuntimeXukmiEyeWhiteParentsTest::RunTest(const FString&){
 const auto R=EKKRuntimeMaterialRecipe::XukmiEyeWhite;
 for(const TCHAR* Root:{TEXT("/Game/IndependentResources/RuntimeMaterials/StreetDisplay27"),TEXT("/Game/IndependentResources/RuntimeMaterials/StreetHG06"),TEXT("/Game/IndependentResources/RuntimeMaterials/StudioDisplay31")})
{UMaterialInterface* P=OKLoadRuntimeSharedMaterialParent(Root,R,false);TestEqual(*FString::Printf(TEXT("%s parent"),Root),P?P->GetName():FString(TEXT("(none)")),FString(TEXT("M_XukmiEyeWhite")));}
 TestNull(TEXT("control: no parent under a root that does not exist"),OKLoadRuntimeSharedMaterialParent(TEXT("/Game/IndependentResources/RuntimeMaterials/ZzNoSuchRoot"),R,false));
 return !HasAnyErrors();
}
#endif
