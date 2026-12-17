// **Two layers live in this file, and they are changed in different ways. Check which one you are editing
// before you rebuild and look at the picture.**
//
//   BAKED -- goes into the shared material assets under /Game/IndependentResources/RuntimeMaterials/ when
//   Tools/GpuPoseAudit/.../PrepareRuntimeSharedMaterial.cpp runs. Editing one of these and rebuilding the
//   game changes NOTHING on screen until those assets are baked again:
//     OKRuntimeSharedMaterialVaryings, ...Program, ...Layout, OKRuntimeOutline{Program,Layout,
//     VertexProgram,VertexLayout}, ...ParentName, ...BlendMode, ...Translucent, ...TwoSided,
//     ...UsesVertexAmbient
//
//   RUNTIME -- read while a character loads, so a rebuild is enough:
//     OKRuntimeSharedMaterialRecipe (which recipe a part takes; lever OK_FORGE_ALPHA_MASKED),
//     OKRuntimeFlatFaceParent (which asset is parented; lever OK_NO_FLAT_FACE_PARENT),
//     OKPrepareRuntimeSharedMaterialBinding (the values pushed into the MID; levers OK_SHARED_DBG,
//     OK_MATERIAL_BINDING_AUDIT, OK_MATERIAL_KEY_FOLD, OK_ARM_AMBSHADOW), the MID itself, and everything
//     `ok.Mat` does.
//
// **And the trap: the same function can be in both columns, depending on who calls it.** The three baked
// ones above are baked for the reader's parts, and runtime for KKNativeSkin.cpp (the skin shadow material)
// and the crowd probes. So "I changed it, built both targets, the picture did not move" is expected on one
// path and a defect on the other. B 線 lost a pair of runs to this on 2026-12-12 (OK_HAIR_UV2).
#include "KKRuntimeSharedMaterial.h"
#include "KKRuntimeMaterial.h"
#include "Engine/Texture2D.h"
#include "Engine/TextureCube.h"
#include "Engine/VolumeTexture.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Json.h"
#include "Misc/PackageName.h"
#include "Engine/StreamableManager.h"
#include "Engine/AssetManager.h"
#include "Misc/Paths.h"
// **A shader property name is matched case-sensitively here, and that is not pedantry.** `FString::operator==`
// ignores case, and across the 55 transcribed families these spellings all exist side by side as *different*
// properties: `_ShadowColor` (44 families) and `_shadowcolor` (10), `_Cutoff`/`_cutoff`, `_Matcap`/`_MatCap`,
// `_outline`/`_Outline`/`_OUTLINE`, `_rimpower`/`_RimPower`, `_alpha`/`_Alpha`. So a rule written for one of a
// pair silently applied to the other: the no-shadow wash below is written for skin/hair self-shadow
// (`_ShadowColor`) and was also washing the eye-shadow families' `_shadowcolor`, whose shader default is the
// reference's lilac (`ForgeEyeWhiteLodBindings.inl:19`), to white. This file already carries the first instance
// of the same cause in its own comments (C024's near-black hair, where `_shadowcolor` was bound as
// `_ShadowColor`), so the fix belongs on the comparison, not on one of its victims.
// Checked before the switch: every literal compared here has an exactly-spelled declaration, so no match in
// this file depended on the case-insensitive behaviour; the only comparison whose outcome changes is the
// `_ShadowColor` pair. The map lookups (`P.Values`, `TMap<FString,...>`) hash case-insensitively too -- that is
// a second surface, and C024's instance lives there, not here.
// Both key types need it: the layout's names are FString, while the binding's maps are keyed by FName, and
// FName comparison ignores case as well. An FName keeps the case it was created with (the comparison index is
// what is case-folded), so going through its string is a faithful read of the name that was bound.
static FORCEINLINE bool OKNameIs(const FString& Name,const TCHAR* Literal){return Name.Equals(Literal,ESearchCase::CaseSensitive);}
static FORCEINLINE bool OKNameIs(const FName& Name,const TCHAR* Literal){return Name.ToString().Equals(Literal,ESearchCase::CaseSensitive);}
#if !WITH_EDITOR
#include "ShaderCodeLibrary.h"
#else
#include "Materials/Material.h"
#include "Materials/MaterialExpressionCustom.h"
#include "ShaderCompiler.h"
#endif
#include "HAL/IConsoleManager.h"
#include "UObject/WeakObjectPtrTemplates.h"
#include "UObject/Package.h"
#include "Components/MeshComponent.h"
#include "UObject/UObjectIterator.h"
struct FOKForgeOpaqueUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeOpaqueTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeOpaqueProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeOpaqueDefaultTexture;};
#include "SharedShaders/ForgeOpaqueBindings.inl"
#include "SharedShaders/ForgeOpaqueProgram.inl"
struct FOKForgeAlphaUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeAlphaTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeAlphaProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeAlphaDefaultTexture;};
#include "SharedShaders/ForgeAlphaBindings.inl"
#include "SharedShaders/ForgeAlphaProgram.inl"
struct FOKForgeUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeDefaultTexture;};
#include "SharedShaders/ForgeItemBindings.inl"
#include "SharedShaders/ForgeItemProgram.inl"
struct FOKForgeHairUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeHairTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeHairProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeHairDefaultTexture;};
#include "SharedShaders/ForgeHairBindings.inl"
#include "SharedShaders/ForgeHairProgram.inl"

struct FOKForgeHairFrontUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeHairFrontTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeHairFrontProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeHairFrontDefaultTexture;};
#include "SharedShaders/ForgeHairFrontBindings.inl"
#include "SharedShaders/ForgeHairFrontProgram.inl"
struct FOKForgeStudioAlphaUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeStudioAlphaTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeStudioAlphaProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeStudioAlphaDefaultTexture;};
#include "SharedShaders/ForgeStudioAlphaBindings.inl"
#include "SharedShaders/ForgeStudioAlphaProgram.inl"
struct FOKForgeEyeWhiteUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeEyeWhiteTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeEyeWhiteProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeEyeWhiteDefaultTexture;};
#include "SharedShaders/ForgeEyeWhiteBindings.inl"
#include "SharedShaders/ForgeEyeWhiteProgram.inl"
struct FOKForgeEyeUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeEyeTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeEyeProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeEyeDefaultTexture;};
#include "SharedShaders/ForgeEyeBindings.inl"
#include "SharedShaders/ForgeEyeProgram.inl"
struct FOKKoikanoEyeWhiteUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKKoikanoEyeWhiteTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKKoikanoEyeWhiteProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* KoikanoEyeWhiteDefaultTexture;};
#include "SharedShaders/KoikanoEyeWhiteBindings.inl"
#include "SharedShaders/KoikanoEyeWhiteProgram.inl"
struct FOKForgeNoseUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKForgeNoseTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKForgeNoseProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* ForgeNoseDefaultTexture;};
#include "SharedShaders/ForgeNoseBindings.inl"
#include "SharedShaders/ForgeNoseProgram.inl"
struct FOKAdditionalUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKAdditionalTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKAdditionalProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* DefaultTexture;};
#include "SharedShaders/AdditionalMaterialPrograms.inl"

struct FOKKoikanoEyeUniform {const TCHAR* Name;int32 CB,Offset,Dim,Type,Rows;};
struct FOKKoikanoEyeTexture {const TCHAR* Name;int32 Index,Sampler,Dim;};
struct FOKKoikanoEyeProperty {const TCHAR* Name;int32 Type;bool Gamma;FLinearColor Default;const TCHAR* KoikanoEyeDefaultTexture;};
#include "SharedShaders/KoikanoEyeBindings.inl"
#include "SharedShaders/KoikanoEyeProgram.inl"







namespace {
bool Automatic(const FKKRuntimeShaderUniform& U){return U.Rows||OKNameIs(U.Name,TEXT("_Time"))||OKNameIs(U.Name,TEXT("_WorldSpaceCameraPos"));}
// Unity Color properties are sRGB-authored even without [Gamma].
// [Gamma] additionally marks float/vector properties; alpha is never converted.
float Linear(float V){return V<=.04045f?V/12.92f:FMath::Pow((V+.055f)/1.055f,2.4f);}
FLinearColor Convert(FLinearColor C,bool Gamma){if(Gamma){C.R=Linear(C.R);C.G=Linear(C.G);C.B=Linear(C.B);}return C;}
FKKRuntimeShaderLayout BuildAdditionalLayout(TConstArrayView<int32> Sizes,TConstArrayView<FOKAdditionalUniform> Uniforms,TConstArrayView<FOKAdditionalTexture> Textures,TConstArrayView<FOKAdditionalProperty> Properties,EKKRuntimeMaterialRecipe Recipe){
 FKKRuntimeShaderLayout O;O.Sizes.Append(Sizes.GetData(),Sizes.Num());
 for(const auto& U:Uniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;
  for(const auto& P:Properties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);
 }
 for(const auto& T:Textures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:Properties)if(V.Name==P.Name){V.Default=P.DefaultTexture;break;}O.Textures.Add(V);}
 // These transforms belong to the original vertex stage, so pixel-only
 // reflection does not list them. Keep them in a separate common parameter CB.
 TArray<FString> VertexST;if((int32(Recipe)>=17&&int32(Recipe)<=22)||Recipe==EKKRuntimeMaterialRecipe::KoikanoLowAlphaCull||Recipe==EKKRuntimeMaterialRecipe::KoikanoLowAlpha)VertexST={TEXT("_texcoord_ST"),TEXT("_texcoord2_ST")};
 if(int32(Recipe)>=27&&int32(Recipe)<=34)VertexST={TEXT("_texcoord_ST"),TEXT("_texcoord2_ST")};
 if(int32(Recipe)>=35&&int32(Recipe)<=46)VertexST={TEXT("_texcoord_ST")};
 if(Recipe==EKKRuntimeMaterialRecipe::Goo||Recipe==EKKRuntimeMaterialRecipe::BetterMatcap)VertexST={TEXT("_texcoord_ST")};
 if(Recipe==EKKRuntimeMaterialRecipe::OilPainting)VertexST={TEXT("_MainTex_ST")};
 if(Recipe==EKKRuntimeMaterialRecipe::KKUSSItem||Recipe==EKKRuntimeMaterialRecipe::KKUSSAlpha)VertexST={TEXT("_MainTex_ST"),TEXT("_overtex1_ST"),TEXT("_overtex2_ST"),TEXT("_overtex3_ST")};
 if(Recipe==EKKRuntimeMaterialRecipe::IBLAlpha||Recipe==EKKRuntimeMaterialRecipe::IBLOpaque)VertexST={TEXT("_MainTex_ST"),TEXT("_NormalMap_ST"),TEXT("_NormalMap2_ST"),TEXT("_overtex1_ST"),TEXT("_overtex2_ST"),TEXT("_overtex3_ST")};
 if(!VertexST.IsEmpty()){const int32 CB=O.Sizes.Num();O.Sizes.Add(VertexST.Num());for(int32 I=0;I<VertexST.Num();++I){FKKRuntimeShaderUniform U;U.Name=VertexST[I];U.CB=CB;U.Offset=I*16;U.Dim=4;U.Default=FLinearColor(1,1,0,0);O.Uniforms.Add(U);}}
 return O;
}
#include "SharedShaders/OutlinePrograms.inl"
const FKKRuntimeShaderLayout* AdditionalLayout(EKKRuntimeMaterialRecipe Recipe){
 if(Recipe==EKKRuntimeMaterialRecipe::IBLDepth)return &OKRuntimeForgeOpaqueLayout();
 if(Recipe==EKKRuntimeMaterialRecipe::ForgeStudioOpaque)Recipe=EKKRuntimeMaterialRecipe::ForgeStudio;
 if(Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItemTranslucent)Recipe=EKKRuntimeMaterialRecipe::KoikanoClothesItem;
 if(Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItemAlphaTranslucent)Recipe=EKKRuntimeMaterialRecipe::KoikanoClothesItemAlpha;
#define OK_ADDITIONAL_LAYOUT(Name) case EKKRuntimeMaterialRecipe::Name:{static const auto L=BuildAdditionalLayout(MakeArrayView(G##Name##CBSize),MakeArrayView(G##Name##Uniforms),MakeArrayView(G##Name##Textures),MakeArrayView(G##Name##Properties),Recipe);return &L;}
 switch(Recipe){OK_ADDITIONAL_LAYOUT(KoikanoSkin) OK_ADDITIONAL_LAYOUT(ForgeSkin) OK_ADDITIONAL_LAYOUT(KoikanoNose) OK_ADDITIONAL_LAYOUT(KoikanoBrow) OK_ADDITIONAL_LAYOUT(KoikanoClothesOpaque) OK_ADDITIONAL_LAYOUT(KoikanoClothesColor) OK_ADDITIONAL_LAYOUT(KoikanoClothesItem) OK_ADDITIONAL_LAYOUT(KoikanoClothesItemAlpha) OK_ADDITIONAL_LAYOUT(KoikanoClothesAlphaCull) OK_ADDITIONAL_LAYOUT(KoikanoClothesAlpha) OK_ADDITIONAL_LAYOUT(IBLAlpha) OK_ADDITIONAL_LAYOUT(KoikanoHairSun0) OK_ADDITIONAL_LAYOUT(KoikanoHairSun1) OK_ADDITIONAL_LAYOUT(KoikanoHairSun2) OK_ADDITIONAL_LAYOUT(KoikanoHairSun3) OK_ADDITIONAL_LAYOUT(KoikanoHairSun4) OK_ADDITIONAL_LAYOUT(KoikanoHairSun5) OK_ADDITIONAL_LAYOUT(KoikanoHairSun6) OK_ADDITIONAL_LAYOUT(KoikanoHairSun7) OK_ADDITIONAL_LAYOUT(KoikanoGlasses0) OK_ADDITIONAL_LAYOUT(KoikanoGlasses1) OK_ADDITIONAL_LAYOUT(KoikanoGlasses2) OK_ADDITIONAL_LAYOUT(KoikanoGlasses3) OK_ADDITIONAL_LAYOUT(KoikanoGlasses4) OK_ADDITIONAL_LAYOUT(KoikanoGlasses5) OK_ADDITIONAL_LAYOUT(KoikanoGlasses6) OK_ADDITIONAL_LAYOUT(KoikanoGlasses7) OK_ADDITIONAL_LAYOUT(KoikanoGlasses8) OK_ADDITIONAL_LAYOUT(KoikanoGlasses9) OK_ADDITIONAL_LAYOUT(KoikanoGlasses10) OK_ADDITIONAL_LAYOUT(KoikanoGlasses11) OK_ADDITIONAL_LAYOUT(IBLOpaque) OK_ADDITIONAL_LAYOUT(KKUSSItem) OK_ADDITIONAL_LAYOUT(XukmiItem) OK_ADDITIONAL_LAYOUT(ForgeGlasses) OK_ADDITIONAL_LAYOUT(ForgeMDK) OK_ADDITIONAL_LAYOUT(Goo) OK_ADDITIONAL_LAYOUT(ForgeDither) OK_ADDITIONAL_LAYOUT(ForgeEmission) OK_ADDITIONAL_LAYOUT(KKUSS) OK_ADDITIONAL_LAYOUT(ForgeEyeWhiteLod) OK_ADDITIONAL_LAYOUT(XukmiEyeWhite)OK_ADDITIONAL_LAYOUT(OilPainting) OK_ADDITIONAL_LAYOUT(BetterMatcap) OK_ADDITIONAL_LAYOUT(KoikanoLowAlphaCull) OK_ADDITIONAL_LAYOUT(KoikanoLowAlpha) OK_ADDITIONAL_LAYOUT(ForgeStudio) OK_ADDITIONAL_LAYOUT(KKUTS) OK_ADDITIONAL_LAYOUT(KKUTSItem) OK_ADDITIONAL_LAYOUT(KKUTSAlpha) OK_ADDITIONAL_LAYOUT(KKUTSHair) OK_ADDITIONAL_LAYOUT(KKUTSEye) OK_ADDITIONAL_LAYOUT(KKUTSEyeWhite) OK_ADDITIONAL_LAYOUT(KKUSSAlpha) OK_ADDITIONAL_LAYOUT(KKUSSHair) default:return nullptr;}
#undef OK_ADDITIONAL_LAYOUT
}
FString AdditionalProgram(EKKRuntimeMaterialRecipe Recipe){
 if(Recipe==EKKRuntimeMaterialRecipe::IBLDepth)return TEXT("return float4(1,1,1,1);\n");
 if(Recipe==EKKRuntimeMaterialRecipe::ForgeStudioOpaque)Recipe=EKKRuntimeMaterialRecipe::ForgeStudio;
 if(Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItemTranslucent)Recipe=EKKRuntimeMaterialRecipe::KoikanoClothesItem;
 if(Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItemAlphaTranslucent)Recipe=EKKRuntimeMaterialRecipe::KoikanoClothesItemAlpha;
#define OK_ADDITIONAL_PROGRAM(Name) case EKKRuntimeMaterialRecipe::Name:return G##Name##Program;
 switch(Recipe){OK_ADDITIONAL_PROGRAM(KoikanoSkin) OK_ADDITIONAL_PROGRAM(ForgeSkin) OK_ADDITIONAL_PROGRAM(KoikanoNose) OK_ADDITIONAL_PROGRAM(KoikanoBrow) OK_ADDITIONAL_PROGRAM(KoikanoClothesOpaque) OK_ADDITIONAL_PROGRAM(KoikanoClothesColor) OK_ADDITIONAL_PROGRAM(KoikanoClothesItem) OK_ADDITIONAL_PROGRAM(KoikanoClothesItemAlpha) OK_ADDITIONAL_PROGRAM(KoikanoClothesAlphaCull) OK_ADDITIONAL_PROGRAM(KoikanoClothesAlpha) OK_ADDITIONAL_PROGRAM(IBLAlpha) OK_ADDITIONAL_PROGRAM(KoikanoHairSun0) OK_ADDITIONAL_PROGRAM(KoikanoHairSun1) OK_ADDITIONAL_PROGRAM(KoikanoHairSun2) OK_ADDITIONAL_PROGRAM(KoikanoHairSun3) OK_ADDITIONAL_PROGRAM(KoikanoHairSun4) OK_ADDITIONAL_PROGRAM(KoikanoHairSun5) OK_ADDITIONAL_PROGRAM(KoikanoHairSun6) OK_ADDITIONAL_PROGRAM(KoikanoHairSun7) OK_ADDITIONAL_PROGRAM(KoikanoGlasses0) OK_ADDITIONAL_PROGRAM(KoikanoGlasses1) OK_ADDITIONAL_PROGRAM(KoikanoGlasses2) OK_ADDITIONAL_PROGRAM(KoikanoGlasses3) OK_ADDITIONAL_PROGRAM(KoikanoGlasses4) OK_ADDITIONAL_PROGRAM(KoikanoGlasses5) OK_ADDITIONAL_PROGRAM(KoikanoGlasses6) OK_ADDITIONAL_PROGRAM(KoikanoGlasses7) OK_ADDITIONAL_PROGRAM(KoikanoGlasses8) OK_ADDITIONAL_PROGRAM(KoikanoGlasses9) OK_ADDITIONAL_PROGRAM(KoikanoGlasses10) OK_ADDITIONAL_PROGRAM(KoikanoGlasses11) OK_ADDITIONAL_PROGRAM(IBLOpaque) OK_ADDITIONAL_PROGRAM(KKUSSItem) OK_ADDITIONAL_PROGRAM(XukmiItem) OK_ADDITIONAL_PROGRAM(ForgeGlasses) OK_ADDITIONAL_PROGRAM(ForgeMDK) OK_ADDITIONAL_PROGRAM(Goo) OK_ADDITIONAL_PROGRAM(ForgeDither) OK_ADDITIONAL_PROGRAM(ForgeEmission) OK_ADDITIONAL_PROGRAM(KKUSS) OK_ADDITIONAL_PROGRAM(ForgeEyeWhiteLod) OK_ADDITIONAL_PROGRAM(XukmiEyeWhite)OK_ADDITIONAL_PROGRAM(OilPainting) OK_ADDITIONAL_PROGRAM(BetterMatcap) OK_ADDITIONAL_PROGRAM(KoikanoLowAlphaCull) OK_ADDITIONAL_PROGRAM(KoikanoLowAlpha) OK_ADDITIONAL_PROGRAM(ForgeStudio) OK_ADDITIONAL_PROGRAM(KKUTS) OK_ADDITIONAL_PROGRAM(KKUTSItem) OK_ADDITIONAL_PROGRAM(KKUTSAlpha) OK_ADDITIONAL_PROGRAM(KKUTSHair) OK_ADDITIONAL_PROGRAM(KKUTSEye) OK_ADDITIONAL_PROGRAM(KKUTSEyeWhite) OK_ADDITIONAL_PROGRAM(KKUSSAlpha) OK_ADDITIONAL_PROGRAM(KKUSSHair) default:return {};}
#undef OK_ADDITIONAL_PROGRAM
}
}
const FKKRuntimeShaderLayout& OKRuntimeForgeOpaqueLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeOpaqueForwardCBSize,UE_ARRAY_COUNT(GForgeOpaqueForwardCBSize));
  for(const auto& U:GForgeOpaqueForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeOpaqueProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeOpaqueForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeOpaqueProperties)if(V.Name==P.Name){V.Default=P.ForgeOpaqueDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& AlphaLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeAlphaForwardCBSize,UE_ARRAY_COUNT(GForgeAlphaForwardCBSize));
  for(const auto& U:GForgeAlphaForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeAlphaProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeAlphaForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeAlphaProperties)if(V.Name==P.Name){V.Default=P.ForgeAlphaDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& ItemLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeForwardCBSize,UE_ARRAY_COUNT(GForgeForwardCBSize));
  for(const auto& U:GForgeForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeProperties)if(V.Name==P.Name){V.Default=P.ForgeDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& HairLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeHairForwardCBSize,UE_ARRAY_COUNT(GForgeHairForwardCBSize));
  for(const auto& U:GForgeHairForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeHairProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeHairForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeHairProperties)if(V.Name==P.Name){V.Default=P.ForgeHairDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& HairFrontLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeHairFrontForwardCBSize,UE_ARRAY_COUNT(GForgeHairFrontForwardCBSize));
  for(const auto& U:GForgeHairFrontForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeHairFrontProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeHairFrontForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeHairFrontProperties)if(V.Name==P.Name){V.Default=P.ForgeHairFrontDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& StudioAlphaLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeStudioAlphaForwardCBSize,UE_ARRAY_COUNT(GForgeStudioAlphaForwardCBSize));
  for(const auto& U:GForgeStudioAlphaForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeStudioAlphaProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeStudioAlphaForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeStudioAlphaProperties)if(V.Name==P.Name){V.Default=P.ForgeStudioAlphaDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& EyeWhiteLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeEyeWhiteForwardCBSize,UE_ARRAY_COUNT(GForgeEyeWhiteForwardCBSize));
  for(const auto& U:GForgeEyeWhiteForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeEyeWhiteProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeEyeWhiteForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeEyeWhiteProperties)if(V.Name==P.Name){V.Default=P.ForgeEyeWhiteDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& NoseLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeNoseForwardCBSize,UE_ARRAY_COUNT(GForgeNoseForwardCBSize));
  for(const auto& U:GForgeNoseForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeNoseProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeNoseForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeNoseProperties)if(V.Name==P.Name){V.Default=P.ForgeNoseDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& KoikanoEyeWhiteLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GKoikanoEyeWhiteForwardCBSize,UE_ARRAY_COUNT(GKoikanoEyeWhiteForwardCBSize));
  for(const auto& U:GKoikanoEyeWhiteForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GKoikanoEyeWhiteProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GKoikanoEyeWhiteForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GKoikanoEyeWhiteProperties)if(V.Name==P.Name){V.Default=P.KoikanoEyeWhiteDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& KoikanoEyeLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GKoikanoEyeForwardCBSize,UE_ARRAY_COUNT(GKoikanoEyeForwardCBSize));
  for(const auto& U:GKoikanoEyeForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GKoikanoEyeProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GKoikanoEyeForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GKoikanoEyeProperties)if(V.Name==P.Name){V.Default=P.KoikanoEyeDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout& EyeLayout(){
 static const FKKRuntimeShaderLayout L=[](){FKKRuntimeShaderLayout O;O.Sizes.Append(GForgeEyeForwardCBSize,UE_ARRAY_COUNT(GForgeEyeForwardCBSize));
  for(const auto& U:GForgeEyeForwardUniforms){FKKRuntimeShaderUniform V;V.Name=U.Name;V.CB=U.CB;V.Offset=U.Offset;V.Dim=U.Dim;V.Type=U.Type;V.Rows=U.Rows;V.Default=V.Name.EndsWith(TEXT("_ST"))?FLinearColor(1,1,0,0):FLinearColor(0,0,0,0);
   if(V.Name==TEXT("Epsilon"))V.Default.R=1e-10f;for(const auto& P:GForgeEyeProperties)if(V.Name==P.Name){V.Default=P.Default;V.Gamma=P.Gamma||P.Type==0;break;}V.Default=Convert(V.Default,V.Gamma);O.Uniforms.Add(V);}
  for(const auto& T:GForgeEyeForwardTextures){FKKRuntimeShaderTexture V;V.Name=T.Name;V.Index=T.Index;V.Sampler=T.Sampler;V.Dim=T.Dim;V.Default=TEXT("white");for(const auto& P:GForgeEyeProperties)if(V.Name==P.Name){V.Default=P.ForgeEyeDefaultTexture;break;}O.Textures.Add(V);}return O;
 }();return L;
}
const FKKRuntimeShaderLayout* OKRuntimeSharedMaterialLayout(EKKRuntimeMaterialRecipe Recipe){
 if(const auto* L=AdditionalLayout(Recipe))return L;
 if(Recipe==EKKRuntimeMaterialRecipe::ForgeNose)return &NoseLayout();if(Recipe==EKKRuntimeMaterialRecipe::KoikanoEye)return &KoikanoEyeLayout();if(Recipe==EKKRuntimeMaterialRecipe::KoikanoEyeWhite)return &KoikanoEyeWhiteLayout();if(Recipe==EKKRuntimeMaterialRecipe::ForgeEye)return &EyeLayout();if(Recipe==EKKRuntimeMaterialRecipe::ForgeEyeWhite)return &EyeWhiteLayout();if(Recipe==EKKRuntimeMaterialRecipe::ForgeStudioAlpha)return &StudioAlphaLayout();if(Recipe==EKKRuntimeMaterialRecipe::ForgeHair)return &HairLayout();if(Recipe==EKKRuntimeMaterialRecipe::ForgeHairFront)return &HairFrontLayout();if(Recipe==EKKRuntimeMaterialRecipe::ForgeItem)return &ItemLayout();if(Recipe==EKKRuntimeMaterialRecipe::ForgeOpaque)return &OKRuntimeForgeOpaqueLayout();
 if(Recipe==EKKRuntimeMaterialRecipe::ForgeAlphaMasked||Recipe==EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent)return &AlphaLayout();return nullptr;
}
FString OKRuntimeSharedMaterialProgram(EKKRuntimeMaterialRecipe Recipe){
 if(int32(Recipe)>=13)return AdditionalProgram(Recipe);
 return Recipe==EKKRuntimeMaterialRecipe::ForgeNose?GForgeNoseForwardProgram:Recipe==EKKRuntimeMaterialRecipe::KoikanoEye?GKoikanoEyeForwardProgram:Recipe==EKKRuntimeMaterialRecipe::KoikanoEyeWhite?GKoikanoEyeWhiteForwardProgram:Recipe==EKKRuntimeMaterialRecipe::ForgeEye?GForgeEyeForwardProgram:Recipe==EKKRuntimeMaterialRecipe::ForgeEyeWhite?GForgeEyeWhiteForwardProgram:Recipe==EKKRuntimeMaterialRecipe::ForgeStudioAlpha?GForgeStudioAlphaForwardProgram:Recipe==EKKRuntimeMaterialRecipe::ForgeHair?GForgeHairForwardProgram:Recipe==EKKRuntimeMaterialRecipe::ForgeHairFront?GForgeHairFrontForwardProgram:Recipe==EKKRuntimeMaterialRecipe::ForgeItem?GForgeForwardProgram:Recipe==EKKRuntimeMaterialRecipe::ForgeOpaque?GForgeOpaqueForwardProgram:
 (Recipe==EKKRuntimeMaterialRecipe::ForgeAlphaMasked||Recipe==EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent)?GForgeAlphaForwardProgram:FString();
}
// The Shader Forge shader a material's shader stands for (Rust shader_family): xukmi's KKShadersPlus replace them under
// CamelCase names with a "Plus" suffix ("xukmi/MainItemStudioAlphaPlus" for "Shader Forge/main_item_studio_alpha"),
// with the same blend state, _alpha and properties. The extractor already draws them as that family (shader kind 4).
static FString ShaderFamily(const FString& Shader){
 if(!Shader.StartsWith(TEXT("xukmi/"),ESearchCase::IgnoreCase))return Shader;
 FString Name=Shader.Mid(6);if(Name.EndsWith(TEXT("Plus"),ESearchCase::IgnoreCase))Name.LeftChopInline(4);
 FString Snake=TEXT("Shader Forge/");for(int32 I=0;I<Name.Len();++I){if(I>0&&FChar::IsUpper(Name[I]))Snake+=TEXT('_');Snake+=FChar::ToLower(Name[I]);}
 return Snake;
}
// The family to fall back to when no recipe knows this part's shader, so a packaged build draws it instead of leaving
// it out. Keyed on the part's role and its original name, because the parts this happens to usually have **no shader
// name at all**: of the thirteen a 2026-12-17 card lost, eleven came through as an empty shader with kind 0, and only
// `eye_l_02`/`eye_r_02` named one (`Shader Forge/toon_eye_lod0`).
//
// Koikano (Sunshine) or Shader Forge (KK1): a part with no shader name carries no evidence of either, and one card
// holds parts of both families, so "this character's family" is not a thing one can read off the card. The constant
// below is therefore **a default chosen without evidence, not a measurement** -- it is one place to change, and every
// fallback logs the part and the family it got so the choice stays reviewable. The criterion to replace it with is the
// *named siblings in the same prefab* (that card's `eye_l_02` names a Forge shader, so its head is probably Forge
// throughout), which needs the prefab's parts together; the recipe is decided one part at a time, so that is a later
// change, not this one.
static constexpr bool GOKFallbackUsesKoikano=true;
// Does the part carry a picture of its own? A line over the skin with none draws as a flat rectangle across her face.
// The count of `Textures` does not answer it: a part can carry a ramp or a mask and still have no `_MainTex`.
// A 1x1 stand-in is the same thing as none -- on 2026-12-17 a card's eye sockets came out as solid black blocks
// because a missing eye texture resolved to an opaque 1x1 `T_black` -- but the size is not visible from here
// (`FKKRuntimeMaterialTexture` holds a property name and an index into the build's textures, nothing else), so that
// half is checked where the textures are, in `KKPreviewRuntimeMaterials.inl`.
static bool OKPartHasPicture(const FKKRuntimeMaterialPart& P){
 for(const auto& T:P.Textures)
  if(T.Property.Equals(TEXT("_MainTex"),ESearchCase::IgnoreCase))return T.Texture!=INDEX_NONE;
 return false;
}
EKKRuntimeMaterialRecipe OKRuntimeSharedMaterialSubstituteRecipe(const FKKRuntimeMaterialPart& P){
 const FString Name=P.Name.ToLower();const FString Role=P.Role.ToLower();
 const bool K=GOKFallbackUsesKoikano;
 auto Has=[&Name](const TCHAR* S){return Name.Contains(S);};
 const bool Translucent=P.Blend.Equals(TEXT("translucent"),ESearchCase::IgnoreCase);
 // **The head table is copied from what a working card actually resolves to, not reasoned out.** Reasoning gave four
 // wrong answers out of nine: the eyeline is not the brow family (it is the eye white's shader, as the original uses
 // `Koikano/main_eyew` for `cf_m_eyeline_00_up`), `cf_Ohitomi_L/R` is the white and only `..._L02/R02` is the iris,
 // the tears are the glasses family, and the teeth and tongue are clothes-item families -- nothing like skin.
 // Measured 2026-12-17 by opening a card with OK_SHARED_DUMP and reading the parent each part was given.
 if(Role==TEXT("head")){
  const bool Line=Has(TEXT("eyeline"))||Has(TEXT("matuge"))||Has(TEXT("mayuge"))||Has(TEXT("noseline"));
  if(Line&&!OKPartHasPicture(P))return EKKRuntimeMaterialRecipe::None; // the one part still better left undrawn
  if(Has(TEXT("face")))return K?EKKRuntimeMaterialRecipe::KoikanoSkin:EKKRuntimeMaterialRecipe::ForgeSkin;
  if(Has(TEXT("mayuge")))return EKKRuntimeMaterialRecipe::KoikanoBrow;
  if(Has(TEXT("noseline")))return K?EKKRuntimeMaterialRecipe::KoikanoNose:EKKRuntimeMaterialRecipe::ForgeNose;
  if(Has(TEXT("namida")))return EKKRuntimeMaterialRecipe::KoikanoGlasses0;
  if(Has(TEXT("tooth"))||Has(TEXT("canine")))return EKKRuntimeMaterialRecipe::KoikanoClothesItemTranslucent;
  if(Has(TEXT("tang")))return EKKRuntimeMaterialRecipe::KoikanoClothesItem;
  // `..._02` is the iris laid over the eye; the bare `hitomi` underneath takes the eye white's family. `eye_l_02` /
  // `eye_r_02` are the same `_02` layer under KK1's naming -- read across from the table, not measured, because the
  // card measured was a Sunshine one and had no such part.
  // `02`, not `_02`: the Sunshine parts are `cf_Ohitomi_L02` / `_R02`, where the digits follow the side letter.
  // KK1's are `eye_l_02`. The first spelling of this test expected `_02` and the test caught it.
  // **Only when the part can meet the iris family's contract.** That family samples the iris through UVs something
  // upstream must prepare, and says so by setting `_OKEyeUVPrepared` (checked at `:487`, with
  // `_OKEyeExpressionUVPrepared` as well for Koikano). An eye from a mod that carries neither is refused there --
  // which is how Haruno Chika's `eye_l_02` / `eye_r_02` stayed dropped after the substitute started working: the
  // reason in the log merely changed from "Unsupported shared material family" to "Runtime iris sampling UV
  // contract missing". In the white's family the eye is a flat eye; dropped, it is a hole in her face.
  if(Name.EndsWith(TEXT("02"))&&(Has(TEXT("hitomi"))||Name.StartsWith(TEXT("eye_"))))
  {
   const auto* Prepared=P.Values.Find(TEXT("_OKEyeUVPrepared"));
   const auto* Expression=P.Values.Find(TEXT("_OKEyeExpressionUVPrepared"));
   const bool bIrisReady=Prepared&&Prepared->X==1&&(!K||(Expression&&Expression->X==1));
   if(bIrisReady)return K?EKKRuntimeMaterialRecipe::KoikanoEye:EKKRuntimeMaterialRecipe::ForgeEye;
   return K?EKKRuntimeMaterialRecipe::KoikanoEyeWhite:EKKRuntimeMaterialRecipe::ForgeEyeWhite;
  }
  if(Has(TEXT("hitomi"))||Has(TEXT("eyew"))||Has(TEXT("sirome"))||Has(TEXT("shirome"))||Has(TEXT("eyeline"))||Has(TEXT("matuge")))
   return K?EKKRuntimeMaterialRecipe::KoikanoEyeWhite:EKKRuntimeMaterialRecipe::ForgeEyeWhite;
  // Anything else on the head, including a part some mod invented: her skin rather than a hole in her face.
  return K?EKKRuntimeMaterialRecipe::KoikanoSkin:EKKRuntimeMaterialRecipe::ForgeSkin;
 }
 if(Role==TEXT("body"))return K?EKKRuntimeMaterialRecipe::KoikanoSkin:EKKRuntimeMaterialRecipe::ForgeSkin;
 // Clothes, hair and accessories reach here when they carry no shader name at all, so the recipe's own fallback for
 // them (which needs one to read) never fires: a succubus skirt went missing that way the same day. A garment drawn
 // in the wrong family is still a garment; a missing one is a naked character.
 if(Role.StartsWith(TEXT("clothes")))
  return Translucent?(K?EKKRuntimeMaterialRecipe::KoikanoClothesAlpha:EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent)
                    :(K?EKKRuntimeMaterialRecipe::KoikanoClothesOpaque:EKKRuntimeMaterialRecipe::ForgeOpaque);
 if(Role==TEXT("hair"))return EKKRuntimeMaterialRecipe::ForgeHair;
 if(Role==TEXT("accessory"))return EKKRuntimeMaterialRecipe::ForgeItem;
 return EKKRuntimeMaterialRecipe::None;
}
EKKRuntimeMaterialRecipe OKRuntimeSharedMaterialRecipe(const FKKRuntimeMaterialPart& P){
 TSharedPtr<FJsonObject> AdditionalRoot;const TSharedPtr<FJsonObject>* AdditionalMat=nullptr;FString AdditionalShader;
 if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),AdditionalRoot)&&AdditionalRoot&&AdditionalRoot->TryGetObjectField(TEXT("material"),AdditionalMat)&&(*AdditionalMat)->TryGetStringField(TEXT("shader"),AdditionalShader)){
  const TArray<TSharedPtr<FJsonValue>>* Keywords=nullptr;TSet<FString> Enabled;if((*AdditionalMat)->TryGetArrayField(TEXT("keywords"),Keywords))for(const auto& K:*Keywords)Enabled.Add(K->AsString());
  if(AdditionalShader==TEXT("Koikano/main_skin"))return EKKRuntimeMaterialRecipe::KoikanoSkin;
  if(AdditionalShader==TEXT("Shader Forge/main_skin"))return EKKRuntimeMaterialRecipe::ForgeSkin;
  if(AdditionalShader==TEXT("Koikano/main_nose"))return EKKRuntimeMaterialRecipe::KoikanoNose;
  if(AdditionalShader==TEXT("Koikano/main_eyeb"))return EKKRuntimeMaterialRecipe::KoikanoBrow;
  if(AdditionalShader==TEXT("Koikano/main_clothes_opaque"))return Enabled.Contains(TEXT("_COLORMASKUSE_COLORON"))?EKKRuntimeMaterialRecipe::KoikanoClothesColor:EKKRuntimeMaterialRecipe::KoikanoClothesOpaque;
  if(AdditionalShader==TEXT("Koikano/main_clothes_item")){const bool Alpha=Enabled.Contains(TEXT("_MULTYCOLORALPHA_ON"));if(P.Blend==TEXT("translucent"))return Alpha?EKKRuntimeMaterialRecipe::KoikanoClothesItemAlphaTranslucent:EKKRuntimeMaterialRecipe::KoikanoClothesItemTranslucent;return Alpha?EKKRuntimeMaterialRecipe::KoikanoClothesItemAlpha:EKKRuntimeMaterialRecipe::KoikanoClothesItem;}
  if(AdditionalShader==TEXT("Koikano/main_clothes_alpha"))return Enabled.Contains(TEXT("_BACKCULLSWITCH_CULLON"))?EKKRuntimeMaterialRecipe::KoikanoClothesAlphaCull:EKKRuntimeMaterialRecipe::KoikanoClothesAlpha;
  if(AdditionalShader==TEXT("Koikano/low_clothes_alpha"))return Enabled.Contains(TEXT("_BACKCULLSWITCH_CULLON"))?EKKRuntimeMaterialRecipe::KoikanoLowAlphaCull:EKKRuntimeMaterialRecipe::KoikanoLowAlpha;
  // IBL requires a separate opaque depth-only component in scene integration.
  if(AdditionalShader==TEXT("IBL_Shader_alpha"))return EKKRuntimeMaterialRecipe::IBLAlpha;
  if(AdditionalShader==TEXT("IBL_Shader"))return EKKRuntimeMaterialRecipe::IBLOpaque;
  if(AdditionalShader.Equals(TEXT("KKUSSitem"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUSSItem;
  if(AdditionalShader==TEXT("xukmi/MainItemPlus"))return EKKRuntimeMaterialRecipe::XukmiItem;
  if(AdditionalShader==TEXT("Shader Forge/toon_glasses_lod0"))return EKKRuntimeMaterialRecipe::ForgeGlasses;
  // The installed MDK pixel program clips MainTex.a against _Cutoff
  // unconditionally, and ForgeMDK already uses a masked parent. Its keyword
  // list does not disable that instruction: guard and body share the program.
  if(AdditionalShader==TEXT("Shader Forge/main_StandardMDK_studio"))return EKKRuntimeMaterialRecipe::ForgeMDK;
  // main_item_studio blends but writes depth: every item draws with the depth-writing parent (its P.Blend is always
  // "translucent" for the shader's blend state), except one the host fades (_OKItemAlpha < 1: OK Studio's item alpha),
  // which keeps the blending parent.
  if(AdditionalShader==TEXT("Shader Forge/main_item_studio")){const auto* Faded=P.Values.Find(TEXT("_OKItemAlpha"));return Faded&&Faded->X<1.f?EKKRuntimeMaterialRecipe::ForgeStudio:EKKRuntimeMaterialRecipe::ForgeStudioOpaque;}
  // The school tops' emblem (o_emblem_*, catalog_textures.rs apply_clothes_emblems gives it its picture): no parent
  // of its own, so a cooked game refused every card wearing one (2026-11-17, the Studio package). The picture with its
  // alpha over the garment, like a translucent studio item.
  if(AdditionalShader==TEXT("Koikano/main_clothes_emblem"))return EKKRuntimeMaterialRecipe::ForgeStudioAlpha;
  if(AdditionalShader==TEXT("Goo"))return EKKRuntimeMaterialRecipe::Goo;
  if(AdditionalShader==TEXT("Shader Forge/main_item_ditherd"))return EKKRuntimeMaterialRecipe::ForgeDither;
  if(AdditionalShader==TEXT("Shader Forge/main_item_emission"))return EKKRuntimeMaterialRecipe::ForgeEmission;
  if(AdditionalShader.Equals(TEXT("KKUSS"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUSS;
  if(AdditionalShader.Equals(TEXT("KKUSSalpha"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUSSAlpha;
  if(AdditionalShader.Equals(TEXT("KKUSShair"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUSSHair;
  if(AdditionalShader==TEXT("Shader Forge/toon_eyew_lod0"))return EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod;
  // Material Editor's xukmi/EyeWPlus (Vanilla Plus 1.3.1) by its own program, not the Forge eye white it replaces
  // (ambient _CustomAmbient, One/Zero). Only that name: EyewPlusTess also displaces and is not this program.
  if(AdditionalShader.Equals(TEXT("xukmi/EyeWPlus"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::XukmiEyeWhite;
  if(AdditionalShader==TEXT("DA/Chara/Oil Painting"))return EKKRuntimeMaterialRecipe::OilPainting;
  if(AdditionalShader==TEXT("BetterMatcap"))return EKKRuntimeMaterialRecipe::BetterMatcap;
  if(AdditionalShader.Equals(TEXT("KKUTS"),ESearchCase::IgnoreCase)||AdditionalShader.Equals(TEXT("KKUTS_Tess"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUTS;
  if(AdditionalShader.Equals(TEXT("KKUTSitem"),ESearchCase::IgnoreCase)||AdditionalShader.Equals(TEXT("KKUTSitem_Tess"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUTSItem;
  if(AdditionalShader.Equals(TEXT("KKUTSalpha"),ESearchCase::IgnoreCase)||AdditionalShader.Equals(TEXT("KKUTSalpha_Tess"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUTSAlpha;
  if(AdditionalShader.Equals(TEXT("KKUTShair"),ESearchCase::IgnoreCase)||AdditionalShader.Equals(TEXT("KKUTShair_Tess"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUTSHair;
  if(AdditionalShader.Equals(TEXT("KKUTSeye"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUTSEye;
  if(AdditionalShader.Equals(TEXT("KKUTSeyew"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KKUTSEyeWhite;
  if((AdditionalShader==TEXT("Koikano/hair_main_sun")||AdditionalShader==TEXT("Koikano/hair_main_sun_front"))){const int32 Variant=int32(Enabled.Contains(TEXT("_GLOSSINSHADOWONOFF_ON")))+2*int32(Enabled.Contains(TEXT("_OLDHAIR_ON")))+4*int32(Enabled.Contains(TEXT("_REVERSECOLOR01_ON")));return EKKRuntimeMaterialRecipe(27+Variant);}
  if(AdditionalShader==TEXT("Koikano/main_clothes_item_glasses")){const int32 Setting=Enabled.Contains(TEXT("_MATCAPSETTING_LINEAR"))?2:Enabled.Contains(TEXT("_MATCAPSETTING_MULTIPLY"))?1:0;const int32 Variant=2*Setting+int32(Enabled.Contains(TEXT("_MATCAP_ON")))+6*int32(Enabled.Contains(TEXT("_CULLOFF_ON")));return EKKRuntimeMaterialRecipe(35+Variant);}

 }
 if(P.ShaderKind==0){TSharedPtr<FJsonObject> Root;const TSharedPtr<FJsonObject>* Mat=nullptr;FString Shader;
  if(P.Blend.Equals(TEXT("translucent"),ESearchCase::IgnoreCase)&&P.Unlit&&P.EyeDraw==1&&FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetStringField(TEXT("shader"),Shader)&&Shader.Equals(TEXT("Koikano/main_eye"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KoikanoEye;
  if(P.Blend.Equals(TEXT("translucent"),ESearchCase::IgnoreCase)&&P.Unlit&&P.EyeDraw==2&&FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetStringField(TEXT("shader"),Shader)&&Shader.Equals(TEXT("Shader Forge/toon_eye_lod0"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::ForgeEye;
  if(P.Blend.Equals(TEXT("translucent"),ESearchCase::IgnoreCase)&&P.Unlit&&P.EyeDraw==0&&FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetStringField(TEXT("shader"),Shader)&&Shader.Equals(TEXT("Koikano/main_eyew"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::KoikanoEyeWhite;
  if(P.Blend.Equals(TEXT("translucent"),ESearchCase::IgnoreCase)&&P.Unlit&&P.EyeDraw==0&&FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetStringField(TEXT("shader"),Shader)&&Shader.Equals(TEXT("Shader Forge/toon_nose_lod0"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::ForgeNose;
  if(P.Blend.Equals(TEXT("translucent"),ESearchCase::IgnoreCase)&&P.Unlit&&P.EyeDraw==0&&FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetStringField(TEXT("shader"),Shader)&&Shader.Equals(TEXT("Shader Forge/toon_eyew_lod0"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::ForgeEyeWhite;
  // An accessory or a garment in a mod shader no recipe knows (DA/Chara/TextureScroll on Luo Tianyi cards, 2026-11-12):
  // drawn as a plain studio item (_MainTex x _Color) rather than losing the whole character over it.
  // Head and body parts return None here and are caught instead by `OKRuntimeSharedMaterialSubstituteRecipe`, which
  // gives them their own family (skin, eye, eye white, nose, brow). Until 2026-12-17 they simply failed, with the
  // reason "drawn wrong they would be the character's own skin" -- true of the plain studio item, but what the
  // failure actually bought was worse: a cooked build has no own-graph path, so the part was dropped and the face
  // came out black with holes where the eyes and mouth should be. Approximating her skin beats deleting her face.
  if((P.Role==TEXT("accessory")||P.Role.StartsWith(TEXT("clothes")))&&FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetStringField(TEXT("shader"),Shader)&&!Shader.IsEmpty())return EKKRuntimeMaterialRecipe::ForgeStudioOpaque;
  return EKKRuntimeMaterialRecipe::None;
 }
 if(P.ShaderKind==4){TSharedPtr<FJsonObject> Root;const TSharedPtr<FJsonObject>* Mat=nullptr;FString Shader;
  if(P.Blend.Equals(TEXT("translucent"),ESearchCase::IgnoreCase)&&P.Unlit&&FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetStringField(TEXT("shader"),Shader)&&ShaderFamily(Shader).Equals(TEXT("Shader Forge/main_item_studio_alpha"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::ForgeStudioAlpha;return EKKRuntimeMaterialRecipe::None;
 }
 if(P.ShaderKind==1){TSharedPtr<FJsonObject> Root;const TSharedPtr<FJsonObject>* Mat=nullptr;FString Shader;
  if(!P.Blend.Equals(TEXT("masked"),ESearchCase::IgnoreCase)||!P.Unlit||!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)||!Root||!Root->TryGetObjectField(TEXT("material"),Mat)||!(*Mat)->TryGetStringField(TEXT("shader"),Shader))return EKKRuntimeMaterialRecipe::None;
  if(Shader.Equals(TEXT("Shader Forge/main_hair"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::ForgeHair;
  if(Shader.Equals(TEXT("Shader Forge/main_hair_front"),ESearchCase::IgnoreCase))return EKKRuntimeMaterialRecipe::ForgeHairFront;return EKKRuntimeMaterialRecipe::None;
 }
 if(P.ShaderKind==8)return EKKRuntimeMaterialRecipe::ForgeItem;if(P.ShaderKind==2)return EKKRuntimeMaterialRecipe::ForgeOpaque;if(P.ShaderKind!=11)return EKKRuntimeMaterialRecipe::None;
 TSharedPtr<FJsonObject> Root;const TSharedPtr<FJsonObject>* Mat=nullptr,*Floats=nullptr;double Opaque=0;
 if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)||!Root||!Root->TryGetObjectField(TEXT("material"),Mat))return EKKRuntimeMaterialRecipe::None;
 if((*Mat)->TryGetObjectField(TEXT("floats"),Floats)&&(*Floats)->TryGetNumberField(TEXT("_OKNativeAlphaOpaque"),Opaque)&&Opaque==1)return EKKRuntimeMaterialRecipe::ForgeAlphaMasked;
 // Diagnostic OK_FORGE_ALPHA_MASKED=1: every MainAlpha part on the masked, depth-writing recipe. This is the recipe the
 // reader's parts actually use (M_ForgeAlpha*); the switch of the same name in KKForgeAlpha.cpp alone reached nothing
 // here and measured "no change" for C056 (2026-12-02, ERROR_LOG).
 static const bool bForceMasked=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_FORGE_ALPHA_MASKED"))==TEXT("1");
 if(bForceMasked)return EKKRuntimeMaterialRecipe::ForgeAlphaMasked;
 return EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent;
}
FString OKRuntimeForgeOpaqueProgram(){return GForgeOpaqueForwardProgram;}
// The recipe to **draw** a part with, as opposed to the one that answers "does a recipe know this part".
//
// Only the two functions that build a material use this. `OKRuntimeSharedMaterialRecipe` keeps returning None for a
// part nothing knows, because `None` is how a dozen other callers ask that question -- the crowd scene refuses a card
// over it (`OKCrowdRuntimeScene.cpp:998`) and the GPU probe asserts particular parts resolve to None. Making the
// recipe itself substitute would quietly change all of them.
//
// 2026-12-17: the first version of this change only picked a parent material for the dropped part and left the recipe
// alone. The binding below derives its own recipe, got None, and failed with "Unsupported shared material family" --
// so the part was **still dropped, and now logged twice**: once as "drawn with M_KoikanoEye instead" and once as
// "left out". A substitute that stops at the parent is not a substitute.
static EKKRuntimeMaterialRecipe OKRuntimeDrawRecipe(const FKKRuntimeMaterialPart& P)
{
    const auto Recipe=OKRuntimeSharedMaterialRecipe(P);
#if !WITH_EDITOR
    // Only a cooked build: the editor draws such a part with its own graph, which is closer to the original than any
    // substitute, so it must keep seeing None and take that path.
    if(Recipe==EKKRuntimeMaterialRecipe::None)return OKRuntimeSharedMaterialSubstituteRecipe(P);
#endif
    return Recipe;
}
bool OKPrepareRuntimeSharedMaterialBinding(const FKKRuntimeMaterialPart& P,const FKKRuntimeMaterialScene& Scene,FKKRuntimeMaterialBinding& Out,FString& Error,bool Outline){
 auto Fail=[&](const TCHAR* Why){Error=Why;return false;};const auto Recipe=OKRuntimeDrawRecipe(P);const auto*Layout=Outline?OKRuntimeOutlineLayout(Recipe):OKRuntimeSharedMaterialLayout(Recipe);if(!Layout){FString Shader;TSharedPtr<FJsonObject> Meta;const TSharedPtr<FJsonObject>* MetaMat=nullptr;if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Meta)&&Meta&&Meta->TryGetObjectField(TEXT("material"),MetaMat))(*MetaMat)->TryGetStringField(TEXT("shader"),Shader);Error=FString::Printf(TEXT("Unsupported shared material family: part %s (%s%s, shader %s)"),*P.Name,*P.Role,Outline?TEXT(", outline"):TEXT(""),Shader.IsEmpty()?TEXT("?"):*Shader);return false;}
 TSharedPtr<FJsonObject> Root;double Schema=0;if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)||!Root||!Root->TryGetNumberField(TEXT("schema"),Schema)||Schema!=1)return Fail(TEXT("Shared material source metadata invalid"));
 // Unity property names are case sensitive: hair prefabs carry a stale
 // `_shadowcolor` that main_hair never reads, and FString's default
 // case-insensitive map bound it as _ShadowColor (C024's near-black hair).
 struct FCaseSensitiveKeys:BaseKeyFuncs<TPair<FString,FLinearColor>,FString,false>{static const FString& GetSetKey(const TPair<FString,FLinearColor>& E){return E.Key;}static bool Matches(const FString& A,const FString& B){return A.Equals(B,ESearchCase::CaseSensitive);}static uint32 GetKeyHash(const FString& K){return FCrc::StrCrc32(*K);}};
 TMap<FString,FLinearColor,FDefaultSetAllocator,FCaseSensitiveKeys> Values;const TSharedPtr<FJsonObject>* Mat=nullptr,*Colors=nullptr,*Floats=nullptr;
 // **No `material` object at all means the family's own defaults, not a missing garment.** The line that used to
 // `return Fail("Shared material source properties missing")` here was asking the very question the `if` below
 // already asks tolerantly: with no properties, `Values` stays empty and every lookup falls back to what the parent
 // material was authored with. 尼托克丽丝's `clothes_bot` was dropped by it on 2026-12-17 -- the cloth in front of
 // her hips was simply absent, which is a worse answer than drawing it in the family's default colours.
 // A property that is present but broken is still a failure; that is the checks below, and they say which.
 // **One broken value costs that value, not the garment.** Each of the checks below used to `return Fail(...)`, so
 // a single NaN in one of a card's hundreds of properties deleted the whole part from the character. What a value
 // falls back to is never picked here: skipping it leaves the parent material's own authored default in place, and
 // those were written per property (white for a picture, a flat normal for a normal, whatever each mask wants).
 // Every skip is counted and the count is said out loud at the end -- a defect that disappears from the picture must
 // not also disappear from the record.
 int32 Defaults=0;TArray<FString> DefaultedNames;
 auto UseDefault=[&](const FString& Name,const TCHAR* Why)
 {
  ++Defaults;
  if(DefaultedNames.Num()<8)DefaultedNames.Add(FString::Printf(TEXT("%s (%s)"),*Name,Why));
 };
 if(Root->TryGetObjectField(TEXT("material"),Mat)){
  if((*Mat)->TryGetObjectField(TEXT("floats"),Floats))for(const auto& F:(*Floats)->Values){double X;if(!F.Value->TryGetNumber(X)||!FMath::IsFinite(X)){UseDefault(FString(F.Key),TEXT("scalar not a finite number"));continue;}Values.Add(FString(F.Key),FLinearColor(X,0,0,0));}
  if((*Mat)->TryGetObjectField(TEXT("colors"),Colors))for(const auto& F:(*Colors)->Values){const TArray<TSharedPtr<FJsonValue>>* A=nullptr;if(!F.Value->TryGetArray(A)||A->Num()!=4){UseDefault(FString(F.Key),TEXT("colour is not four numbers"));continue;}FLinearColor V;bool bOk=true;for(int32 C=0;C<4;++C){double X;if(!(*A)[C]->TryGetNumber(X)||!FMath::IsFinite(X)){bOk=false;break;}(&V.R)[C]=X;}if(!bOk){UseDefault(FString(F.Key),TEXT("colour has a non-finite channel"));continue;}Values.Add(FString(F.Key),V);}
  // Measures this hop, not its shadow downstream: FJsonObject's `Values` compares keys case-insensitively
  // (`JsonObject.cpp:68-70`/`:159-161`, and `SparseSet.h.inl:496-512` replaces the whole element, so the
  // later key *and* value win), and the case-sensitive map above is filled by iterating that already-folded
  // object -- it cannot undo it. `sent` is what the extractor put in (`ffi.rs`), `folded` is what we got.
  // Unlike OK_MATERIAL_BINDING_AUDIT this needs no layout to declare the key and runs in the outline pass
  // too. A missing count prints `?`, never 0: a parse failure must not read as "nothing was folded".
  if(!FPlatformMisc::GetEnvironmentVariable(TEXT("OK_MATERIAL_KEY_FOLD")).IsEmpty()){
   double SentC=-1,SentF=-1;const bool bHasC=Root->TryGetNumberField(TEXT("colors_n"),SentC),bHasF=Root->TryGetNumberField(TEXT("floats_n"),SentF);
   const int32 GotC=Colors?(*Colors)->Values.Num():0,GotF=Floats?(*Floats)->Values.Num():0;
   auto Num=[](bool bHas,int32 N){return bHas?FString::Printf(TEXT("%d"),N):FString(TEXT("?"));};
   UE_LOG(LogTemp,Display,TEXT("OK key fold part=%s role=%s outline=%d colors sent=%s folded=%d lost=%s floats sent=%s folded=%d lost=%s"),
    *P.Name,*P.Role,Outline?1:0,*Num(bHasC,int32(SentC)),GotC,*Num(bHasC,int32(SentC)-GotC),
    *Num(bHasF,int32(SentF)),GotF,*Num(bHasF,int32(SentF)-GotF));
  }
 }
 // Koikatsu's ChaControl writes the liquid amounts (_liquid*, the character's siru state) over every material each
 // frame, so the values saved in a material asset never show in the game. A host passes them as overrides when it has
 // that state; otherwise the character has none (the saved values drew liquid stains over Alice's bodysuit).
 for(const TCHAR* Liquid:{TEXT("_liquidftop"),TEXT("_liquidfbot"),TEXT("_liquidbtop"),TEXT("_liquidbbot"),TEXT("_liquidface")})Values.Add(Liquid,FLinearColor(0,0,0,0));
 // main_item_studio_alpha draws MainTex.a * _alpha. The extractor already multiplied _alpha into the part texture
 // (scale_studio_item_alpha for accessories, studio_alpha_texture for the rest and xukmi's ...StudioAlphaPlus), so
 // the program's own factor is 1 here: a 0.6 hair-shadow overlay otherwise drew at 0.36.
 if(Recipe==EKKRuntimeMaterialRecipe::ForgeStudioAlpha)Values.Add(TEXT("_alpha"),FLinearColor(1,0,0,0));
 // Host overrides (FKKRuntimeMaterialPart::Overrides: OK Studio item colours) replace the source material's values.
 for(const auto& O:P.Overrides){if(!FMath::IsFinite(O.Value.R)||!FMath::IsFinite(O.Value.G)||!FMath::IsFinite(O.Value.B)||!FMath::IsFinite(O.Value.A)){UseDefault(O.Key,TEXT("override has a non-finite channel"));continue;}Values.Add(O.Key,O.Value);}
 // Eye streams own native neutral-gaze affine transforms; do not apply
 // their rotation/overlay ST twice in the source pixel program.
 const auto* EyeUVPrepared=P.Values.Find(TEXT("_OKEyeUVPrepared"));const bool bUsesEyeDraw=P.EyeDraw!=0||EyeUVPrepared!=nullptr;
 if(Recipe==EKKRuntimeMaterialRecipe::ForgeEye||Recipe==EKKRuntimeMaterialRecipe::KoikanoEye||(Recipe==EKKRuntimeMaterialRecipe::KKUTSEye&&bUsesEyeDraw)){
  const auto* Prepared=P.Values.Find(TEXT("_OKEyeUVPrepared"));if(!Prepared||Prepared->X!=1)return Fail(TEXT("Runtime iris sampling UV contract missing"));
  if(Recipe!=EKKRuntimeMaterialRecipe::KKUTSEye){const auto* Expression=P.Values.Find(TEXT("_OKEyeExpressionUVPrepared"));if(!Expression||Expression->X!=1)return Fail(TEXT("Runtime expression UV contract missing"));}
  if(Recipe==EKKRuntimeMaterialRecipe::KoikanoEye){const auto* Color=P.Values.Find(TEXT("_EyeColor"));if(!Color||Color->ContainsNaN())UseDefault(TEXT("_EyeColor"),TEXT("iris colour missing or non-finite"));else Values.Add(TEXT("_Color"),FLinearColor(Color->X,Color->Y,Color->Z,Color->W));Values.Add(TEXT("_rotation1"),FLinearColor(.5,0,0,0));Values.Add(TEXT("_rotation2"),FLinearColor(.5,0,0,0));}
  Values.Add(TEXT("_rotation"),FLinearColor(0,0,0,0));Values.Add(TEXT("_overtex1_ST"),FLinearColor(1,1,0,0));Values.Add(TEXT("_overtex2_ST"),FLinearColor(1,1,0,0));
  const TCHAR* Keys[]={TEXT("_MainTex_ST"),TEXT("_EyeLayerColor0"),TEXT("_EyeLayerColor1"),TEXT("_EyeHighlight")};const TCHAR* Targets[]={TEXT("_MainTex_ST"),TEXT("_overcolor1"),TEXT("_overcolor2"),TEXT("_isHighLight")};
  for(int32 I=0;I<4;++I){const auto* V=P.Values.Find(Keys[I]);if(!V||V->ContainsNaN()){UseDefault(Keys[I],TEXT("iris value missing or non-finite"));continue;}Values.Add(Targets[I],FLinearColor(V->X,V->Y,V->Z,V->W));}
 }
 // Skin's legacy transport contains card-resolved properties; source metadata
 // is the prefab before character customization. Resolve before color conversion.
 if(Recipe==EKKRuntimeMaterialRecipe::KoikanoSkin||Recipe==EKKRuntimeMaterialRecipe::ForgeSkin||((Recipe==EKKRuntimeMaterialRecipe::KKUTS||Recipe==EKKRuntimeMaterialRecipe::KKUTSAlpha||Recipe==EKKRuntimeMaterialRecipe::KKUSS||Recipe==EKKRuntimeMaterialRecipe::KKUSSAlpha)&&(P.Role==TEXT("body")||P.Role==TEXT("head")))){
  const TCHAR* Keys[]={TEXT("_OverColor1"),TEXT("_OverColor2"),TEXT("_SpecularColor"),TEXT("_ShadowExtend"),TEXT("_NormalDetailScale"),TEXT("_FaceNormal"),TEXT("_FaceShadow"),TEXT("_LineTexOn"),TEXT("_SpecularHeight"),TEXT("_SpecularPower"),TEXT("_SpecularPowerNail"),TEXT("_NoTexSpecular"),TEXT("_NipSize"),TEXT("_NipSpecular"),TEXT("_NormalDetail_ST")};
  const TCHAR* Targets[]={TEXT("_overcolor1"),TEXT("_overcolor2"),TEXT("_SpecularColor"),TEXT("_ShadowExtend"),TEXT("_DetailNormalMapScale"),TEXT("_FaceNormalG"),TEXT("_FaceShadowG"),TEXT("_linetexon"),TEXT("_SpeclarHeight"),TEXT("_SpecularPower"),TEXT("_SpecularPowerNail"),TEXT("_notusetexspecular"),TEXT("_nipsize"),TEXT("_nip_specular"),TEXT("_NormalMapDetail_ST")};
  for(int32 I=0;I<UE_ARRAY_COUNT(Keys);++I)if(const auto* V=P.Values.Find(Keys[I])){if(V->ContainsNaN()){UseDefault(Keys[I],TEXT("skin property non-finite"));continue;}Values.Add(Targets[I],FLinearColor(V->X,V->Y,V->Z,V->W));}
 }
 FKKRuntimeMaterialBinding B;B.Scalars.Add(TEXT("__OK_RuntimeMaterialSchema"),1);B.Scalars.Add(TEXT("__OK_RuntimeMaterialFamily"),float(Recipe)+(Outline?128:0));if(Outline)B.Scalars.Add(TEXT("__OK_OutlineApprox"),OKRuntimeOutlineApprox());
 // Cards lower-case MaterialEditor's property names, and writing one takes the real property's place (`_color` for
 // `_Color` on her tongue), as OK cards have it saved. Only `_Color`: the other lower-case keys are old shaders' leftovers
 // the game never reads (`_shadowcolor` drew hair's shadow near black).
 const bool bKoikanoTongue=P.Name.Equals(TEXT("o_tang"),ESearchCase::IgnoreCase)&&(Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItem||Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItemAlpha||Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItemTranslucent||Recipe==EKKRuntimeMaterialRecipe::KoikanoClothesItemAlphaTranslucent);
 const bool bKKUTSOrKKUSS=Recipe==EKKRuntimeMaterialRecipe::KKUTS||Recipe==EKKRuntimeMaterialRecipe::KKUTSItem||Recipe==EKKRuntimeMaterialRecipe::KKUTSAlpha||Recipe==EKKRuntimeMaterialRecipe::KKUTSHair||Recipe==EKKRuntimeMaterialRecipe::KKUTSEye||Recipe==EKKRuntimeMaterialRecipe::KKUTSEyeWhite||Recipe==EKKRuntimeMaterialRecipe::KKUSS||Recipe==EKKRuntimeMaterialRecipe::KKUSSItem||Recipe==EKKRuntimeMaterialRecipe::KKUSSAlpha||Recipe==EKKRuntimeMaterialRecipe::KKUSSHair;
 auto FindValue=[&](const FString& Key)->const FLinearColor*{if(const auto* Exact=Values.Find(Key))return Exact;return (Key==TEXT("_Color")||(bKKUTSOrKKUSS&&Key!=TEXT("_ShadowColor")))?Values.Find(Key.ToLower()):nullptr;};
 for(const auto& U:Layout->Uniforms){
  if(U.Rows&&OKNameIs(U.Name,TEXT("unity_ProbeVolumeWorldToObject"))){if(U.Rows!=4)return Fail(TEXT("Probe volume matrix shape unsupported"));for(int32 Row=0;Row<4;++Row){const FString Name=U.Name+FString::Printf(TEXT("_Row%d"),Row);FLinearColor V(0,0,0,0);(&V.R)[Row]=1;if(const auto* Override=Scene.Uniforms.Find(*Name))V=*Override;for(int32 C=0;C<4;++C)if(!FMath::IsFinite((&V.R)[C]))return Fail(TEXT("Probe volume matrix nonfinite"));B.Vectors.Add(*Name,V);B.Scalars.Add(*(Name+TEXT("__A")),V.A);}continue;}
  if(Automatic(U))continue;FLinearColor V=U.Default;
  if(const auto* Authored=FindValue(U.Name))V=Convert(*Authored,U.Gamma);
  else if(bKoikanoTongue&&OKNameIs(U.Name,TEXT("_Color")))V=Convert(FLinearColor(.94f,.7551464f,.7179444f,1.f),U.Gamma); // the game's own tongue pink (user 2026-11-05), not the shader's white
  else if(U.Name.EndsWith(TEXT("_ST"))){const TCHAR* Axes[]={TEXT("x"),TEXT("y"),TEXT("z"),TEXT("w")};for(int32 C=0;C<4;++C)if(const auto* X=FindValue(U.Name+TEXT("_")+Axes[C]))(&V.R)[C]=X->R;}
  if(OKNameIs(U.Name,TEXT("_LightColor0")))V=Scene.Light;
  if(OKNameIs(U.Name,TEXT("_WorldSpaceLightPos0")))V=FLinearColor(Scene.LightDirectionUnity.X,Scene.LightDirectionUnity.Y,Scene.LightDirectionUnity.Z,0);
  // Portable sessions retain Studio's inverted ambient-shadow alpha. Character
  // maker restores GraphicData.shadowDepth. Koikano/main_skin turns alpha 1
  // into a white indirect, so it keeps that raw depth while cast shadows are
  // off. Other families still use alpha 1 in that mode; their self-shadow is
  // removed with _ShadowColor, and alpha 0 would darken them anyway.
  if(OKNameIs(U.Name,TEXT("_ambientshadowG"))){V=Scene.Ambient;if(const auto* X=P.Values.Find(TEXT("_ShadowDepth")))V.A=Scene.StudioShadowGlobals?X->X:1-X->X;if(!Scene.EnableShadows&&Recipe!=EKKRuntimeMaterialRecipe::KoikanoSkin)V.A=1;
   // Measurement arm, off unless OK_ARM_AMBSHADOW=studio; the product default does not change. It feeds CharaStudio's
   // global instead of the maker's: KK Studio/SystemButtonCtrl.cs:1143 SetGlobalColor(_ambientshadowG, ambientShadow
   // with a = 1 - ambientShadowG), rgb the 128 grey default (SceneInfo.cs:163) taken linear as Unity binds a Color, alpha
   // the session's _ShadowDepth (= 1 - shadowDepth). Only with cast shadows on, as Studio draws. A temporary copy of this
   // arm was reverted after ledger 264-18 while six later entries still named it in their base (264-37): it lives here so
   // it cannot vanish silently again.
   // OK_ARM_AMBSHADOW=studio_raw: the same arm with rgb the raw 128/255, the "source does not convert" branch (ERROR_LOG
   // 264-73: the studio arm's span 0.019 -> 0.216 does not bound 0.216 -> 0.502, the path being non-linear).
   // OK_ARM_AMBSHADOW_POISON=1 (negative arm of kk_reader_shots' set-vs-landed guard): after the log line, rgb gets
   // +0.01, so what lands differs from the logged "set" and the guard must FAIL with a nonzero exit.
   static const FString ArmMode=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_ARM_AMBSHADOW"));
   static const bool bArmStudio=ArmMode==TEXT("studio")||ArmMode==TEXT("studio_raw");
   static const bool bArmPoison=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_ARM_AMBSHADOW_POISON"))==TEXT("1");
   if(bArmStudio&&Scene.EnableShadows){const FLinearColor Before=V;const bool bRaw=ArmMode==TEXT("studio_raw");const float G=bRaw?128.f/255.f:Linear(128.f/255.f);V.R=V.G=V.B=G;const auto* Depth=P.Values.Find(TEXT("_ShadowDepth"));if(Depth)V.A=Depth->X;
    // Requested (what the arm asks for), before (what this uniform held without it) and set (what goes into the
    // parameter): kk_reader_shots checks "set" against the MID read back on every card (ERROR_LOG 264-71).
    static bool bSaid=false;if(!bSaid){bSaid=true;UE_LOG(LogTemp,Display,TEXT("OK arm OK_ARM_AMBSHADOW=%s: _ambientshadowG requested rgb=%s=%.7f a=_ShadowDepth=%s; before rgb=%.7f,%.7f,%.7f a=%.7f; set rgb=%.7f,%.7f,%.7f a=%.7f"),
     *ArmMode,bRaw?TEXT("raw 128/255"):TEXT("Linear(128/255)"),G,Depth?*FString::Printf(TEXT("%.7f"),Depth->X):TEXT("absent (alpha kept)"),Before.R,Before.G,Before.B,Before.A,V.R,V.G,V.B,V.A);
     if(bArmPoison)UE_LOG(LogTemp,Display,TEXT("OK arm OK_ARM_AMBSHADOW_POISON=1: rgb +0.01 after the 'set' line (negative arm of the set-vs-landed guard)"));}
    if(bArmPoison){V.R+=0.01f;V.G+=0.01f;V.B+=0.01f;}}}
  // The card-resolved _ShadowColor (ME overrides, the 0.628 shader default)
  // is what the character renderer uses; the prefab value is only its seed.
  // **Delivery takes either spelling; the whitening rule on the next line still takes only the upper-case one.**
  // Nine families spell this uniform `_shadowcolor` (the eye and brow ones: Forge/KKUTS/Koikano/Xukmi eyes and
  // whites, `KoikanoBrow`), forty spell it `_ShadowColor`, and no family declares both. Making these comparisons
  // case-sensitive stopped the `:433` rule from whitening the nine -- which was the point, and it is verified --
  // but it also stopped *this* line from handing those nine the material's own value, so every brow and kage
  // fell back to its layout's declared default. That is why 12 brows and 9 kages all read the same
  // (0.3545, 0.3677, 0.5179): it is `ForgeEyeWhiteLod`'s declared 0.62982… in linear, not a per-material value
  // (B line, 2026-12-11: the four cards whose original is *not* that lilac -- c06's brow, c08's brow and kage,
  // c12's kage -- are exactly the four we got wrong, and the sixteen whose original *is* lilac we got right).
  // The value itself is read and delivered correctly (`session.rs:1240`, per material, confirmed part by part
  // on klara), so what was missing was the mapping, not the read.
  //
  // **A MID's parameter keys do not distinguish case, so one MID must never be written under both spellings.**
  // `B.Vectors` is a `TMap<FName,…>` and `:512` sets the MID from it, so two spellings would collapse into one
  // slot and the last write would win (B line proved it on c04: setting `_ShadowColor` on a MID that stores
  // `_shadowcolor` turned the ring red). Today that cannot happen -- `:457` is the only writer of this slot and
  // it uses the uniform's own spelling, nothing in the tree sets either spelling by hand, and no family declares
  // both -- and the last of those is asserted by `OpenKoikatsu.Runtime.ShadowColor.NameCase`, which is what keeps
  // this condition true without anyone remembering it. Add a second writer and that invariant is gone.
  if((OKNameIs(U.Name,TEXT("_ShadowColor"))||OKNameIs(U.Name,TEXT("_shadowcolor")))&&Recipe!=EKKRuntimeMaterialRecipe::KoikanoSkin)if(const auto* X=P.Values.Find(TEXT("_ShadowColor")))if(!X->ContainsNaN())V=Convert(FLinearColor(X->X,X->Y,X->Z,X->W),U.Gamma);
  // **This rule is deliberate, and it is the reason a delivered `_ShadowColor` reads 1,1,1 at runtime.**
  // `EnableShadows=False` sits in `Config/DefaultGame.ini`, so on the shipped default every family that
  // declares `_ShadowColor` (the skin and hair self-shadow group) has it replaced by white here, whatever the
  // card or the asset delivered. It is not a value getting lost: `OK_SHADOWCOLOR_RULE=1` prints what arrived
  // and what replaced it, because the rule was invisible at runtime and cost an evening on 2026-12-12 --
  // Rust delivered 0.830,0.866,0.941 (byte-identical to the original's), the reader showed 1,1,1, and nothing
  // said why. Off by default: one line per material slot would drown the log.
  if(!Scene.EnableShadows&&OKNameIs(U.Name,TEXT("_ShadowColor")))
  {
   static const bool bSay=!FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SHADOWCOLOR_RULE")).IsEmpty();
   if(bSay)UE_LOG(LogTemp,Display,TEXT("OK shadowcolor rule part=%s recipe=%d delivered=%s -> white (EnableShadows=0)"),
    *P.Name,int32(Recipe),*V.ToString());
   V=FLinearColor::White;
  }
  // The card reader's item outline (KKMainItemPlus, kinds 2/8/9/11) also scales by the material's own _LineWidthS.
  if(OKNameIs(U.Name,TEXT("__OK_OutlineWidth"))){V.R=1;if(const auto* X=P.Values.Find(TEXT("_LineWidth")))V.R=X->X;if(P.ShaderKind==2||P.ShaderKind==8||P.ShaderKind==9||P.ShaderKind==11)if(const auto* S=FindValue(TEXT("_LineWidthS")))V.R*=S->R;if(Recipe==EKKRuntimeMaterialRecipe::KKUTS||Recipe==EKKRuntimeMaterialRecipe::KKUTSItem||Recipe==EKKRuntimeMaterialRecipe::KKUTSHair)if(const auto* Adj=FindValue(TEXT("_OutlineAdjust")))V.R*=Adj->R/3.f;}
  if(OKNameIs(U.Name,TEXT("__OK_OutlineSkinWidth"))){V.R=1;if(const auto* X=P.Values.Find(TEXT("_SkinLineWidth")))V.R=X->X;}
  if(OKNameIs(U.Name,TEXT("_linewidthG"))){if(const auto* X=P.Values.Find(TEXT("_LineWidth")))V.R=X->X;}
  if(OKNameIs(U.Name,TEXT("_LineColorG"))){float Depth=0;if(const auto* X=P.Values.Find(TEXT("_LineDepth")))Depth=X->X;V=FLinearColor(.5,.5,.5,1-Depth);}
  if(OKNameIs(U.Name,TEXT("_KanoVerShift")))if(const auto* X=P.Values.Find(TEXT("_VerticalShift")))V.R=X->X;
  if(OKNameIs(U.Name,TEXT("unity_OcclusionMaskSelector")))V=FLinearColor(1,0,0,0);
  if(OKNameIs(U.Name,TEXT("unity_AmbientSky")))V=Scene.Ambient;if(OKNameIs(U.Name,TEXT("unity_WorldTransformParams")))V=FLinearColor(0,0,0,1);if((OKNameIs(U.Name,TEXT("unity_SpecCube0_HDR"))||OKNameIs(U.Name,TEXT("unity_SpecCube1_HDR"))))V=FLinearColor(1,1,0,1);
  if(U.Name.StartsWith(TEXT("unity_")))if(const auto* Override=Scene.Uniforms.Find(*U.Name))V=*Override;
  // Host shader globals (FKKRuntimeMaterialScene::Globals) win, converted like an authored value.
  if(const auto* Global=Scene.Globals.Find(*U.Name))V=Convert(*Global,U.Gamma);
  for(int32 C=0;C<4;++C)if(!FMath::IsFinite((&V.R)[C]))return Fail(TEXT("Shared material resolved uniform nonfinite"));
  if(U.Dim==1)B.Scalars.Add(*U.Name,V.R);else{B.Vectors.Add(*U.Name,V);if(U.Dim==4)B.Scalars.Add(*(U.Name+TEXT("__A")),V.A);}
 }
 TSet<FString> Seen;for(const auto& Slot:P.Textures){if(Seen.Contains(Slot.Property)||Slot.Texture<0)return Fail(TEXT("Shared material source slot invalid"));Seen.Add(Slot.Property);for(const auto& T:Layout->Textures)if(T.Name==Slot.Property){if(T.Dim!=2)return Fail(TEXT("Shared material source texture dimension unsupported"));B.Textures.Add(*T.Name,Slot.Texture);}}
 if(Recipe==EKKRuntimeMaterialRecipe::ForgeEye||Recipe==EKKRuntimeMaterialRecipe::KoikanoEye||(Recipe==EKKRuntimeMaterialRecipe::KKUTSEye&&bUsesEyeDraw)){for(int32 Layer=0;Layer<2;++Layer){const FName Target=Layer?TEXT("_overtex2"):TEXT("_overtex1");B.Textures.Remove(Target);for(const auto& Slot:P.Textures)if(Slot.Property==FString::Printf(TEXT("_EyeLayer%d"),Layer))B.Textures.Add(Target,Slot.Texture);}}
 if(!Outline && !FPlatformMisc::GetEnvironmentVariable(TEXT("OK_MATERIAL_BINDING_AUDIT")).IsEmpty()){
  FString Audit;
  for(const auto& V:B.Vectors)
   if(OKNameIs(V.Key,TEXT("_ambientshadowG"))||OKNameIs(V.Key,TEXT("_ShadowColor"))||OKNameIs(V.Key,TEXT("_Color"))||OKNameIs(V.Key,TEXT("_LightColor0"))
    ||OKNameIs(V.Key,TEXT("_GlossColor"))||OKNameIs(V.Key,TEXT("_LineColor"))||OKNameIs(V.Key,TEXT("_Color2"))||OKNameIs(V.Key,TEXT("_Color3")))
    Audit+=FString::Printf(TEXT(" %s=%s"),*V.Key.ToString(),*V.Value.ToString());
  Audit+=FString::Printf(TEXT(" _KanoVerShift=%.3f"),B.Scalars.FindRef(TEXT("_KanoVerShift")));
  // KKUTS (UTS2) decides lit / shade from these and the textures it was given (2026-11-28, C039's tops all in shade).
  if(bKKUTSOrKKUSS){
   for(const TCHAR* Name:{TEXT("_1st_ShadeColor_Step"),TEXT("_1st_ShadeColor_Feather"),TEXT("_2nd_ShadeColor_Step"),TEXT("_2nd_ShadeColor_Feather"),TEXT("_Set_SystemShadowsToBase"),TEXT("_Tweak_SystemShadowsLevel"),TEXT("_Tweak_ShadingGradeMapLevel"),TEXT("_ShadowExtend"),TEXT("_FaceShadowG"),TEXT("_DetailNormalMapScale"),TEXT("_Is_BLD"),TEXT("_Use_BaseAs1st"),TEXT("_Use_1stAs2nd")})
    if(const float* S=B.Scalars.Find(Name))Audit+=FString::Printf(TEXT(" %s=%.3f"),Name,*S);
   for(const TCHAR* Name:{TEXT("_BaseColor"),TEXT("_1st_ShadeColor"),TEXT("_2nd_ShadeColor"),TEXT("_WorldSpaceLightPos0")})
    if(const FLinearColor* V=B.Vectors.Find(Name))Audit+=FString::Printf(TEXT(" %s=%s"),Name,*V->ToString());
   Audit+=TEXT(" textures=");for(const auto& T:B.Textures)Audit+=T.Key.ToString()+TEXT(",");
  }
  if(!bKKUTSOrKKUSS){Audit+=TEXT(" textures=");for(const auto& T:B.Textures)Audit+=T.Key.ToString()+TEXT(",");}
  UE_LOG(LogTemp,Display,TEXT("OK material binding part=%s recipe=%d%s"),*P.Name,int32(Recipe),*Audit);
 }
 if(!Outline&&OKRuntimeSharedMaterialUsesVertexAmbient(Recipe))
  for(const TCHAR* Name:{TEXT("unity_SHBr"),TEXT("unity_SHBg"),TEXT("unity_SHBb"),TEXT("unity_SHC")}){
   // Older maker/street parents predate vertex ambient. Only explicit scene
   // overrides require these parameters; new parents keep zero defaults otherwise.
   if(const FLinearColor* V=Scene.Uniforms.Find(Name)){B.Vectors.Add(Name,*V);B.Scalars.Add(FName(FString(Name)+TEXT("__A")),V->A);}
  }
 // OK_SHARED_DBG=<part name part>;<texture or scalar=value>;... (diagnostic): for that part, a texture named is left to
 // the parent's default and a scalar named takes the value given. A part name starting with @ acts on its outline
 // instead. Off unless set.
 {static const FString Dbg=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SHARED_DBG"));
  TArray<FString> Items;if(!Dbg.IsEmpty())Dbg.ParseIntoArray(Items,TEXT(";"));
  const bool bDbgOutline=Items.Num()>0&&Items[0].StartsWith(TEXT("@"));const FString DbgPart=bDbgOutline?Items[0].Mid(1):Items.Num()>0?Items[0]:FString();
  if(Items.Num()>1&&Outline==bDbgOutline&&P.Name.Contains(DbgPart))for(int32 I=1;I<Items.Num();++I){FString K,V;
   if(Items[I].Split(TEXT("="),&K,&V)){const float X=FCString::Atof(*V);if(float* S=B.Scalars.Find(*K))*S=X;else if(FLinearColor* C=B.Vectors.Find(*K))*C=FLinearColor(X,X,X,X);}
   else B.Textures.Remove(*Items[I]);
   UE_LOG(LogTemp,Display,TEXT("OK shared dbg part=%s %s"),*P.Name,*Items[I]);}}
 // One line per part that had to fall back, so a card that quietly drifts towards defaults is visible in a sweep of
 // 500 rather than only in whoever happens to look at that character. Silence here means nothing was defaulted.
 if(Defaults>0)
  UE_LOG(LogTemp,Warning,TEXT("Shared material: part %s (%s) used the material's own default in %d place(s): %s%s"),
   *P.Name,*P.Role,Defaults,*FString::Join(DefaultedNames,TEXT(", ")),
   Defaults>DefaultedNames.Num()?TEXT(", ..."):TEXT(""));
 Out=MoveTemp(B);Error.Reset();return true;
}
UMaterialInstanceDynamic* OKCreateRuntimeSharedMaterial(const FKKRuntimeMaterialPart& P,TConstArrayView<UTexture2D*> Textures,UMaterialInterface* Parent,const FKKRuntimeMaterialScene& Scene,FString& Error,bool Outline){
 check(IsInGameThread());FKKRuntimeMaterialBinding B;if(!OKPrepareRuntimeSharedMaterialBinding(P,Scene,B,Error,Outline))return nullptr;
 auto Fail=[&](const TCHAR* Why)->UMaterialInstanceDynamic*{Error=Why;return nullptr;};if(!Parent)return Fail(TEXT("Shared cooked material parent missing"));
 auto Recipe=OKRuntimeDrawRecipe(P);float Family=0;
 if(!Parent->GetScalarParameterValue(FMaterialParameterInfo(TEXT("__OK_RuntimeMaterialFamily")),Family))return Fail(TEXT("Shared material parent family differs"));
 // A root baked before this recipe gives its fallback's parent (OKLoadRuntimeSharedMaterialParent): that parent's
 // recipe is checked and named instead (same program and layout).
 for(auto Fallback=OKRuntimeSharedMaterialFallback(Recipe);Family!=float(Recipe)+(Outline?128:0)&&Fallback!=EKKRuntimeMaterialRecipe::None;Fallback=OKRuntimeSharedMaterialFallback(Fallback))
  if(Family==float(Fallback)+(Outline?128:0)){Recipe=Fallback;B.Scalars.Add(TEXT("__OK_RuntimeMaterialFamily"),Family);}
 if(Family!=float(Recipe)+(Outline?128:0))return Fail(TEXT("Shared material parent family differs"));
 const auto* Layout=Outline?OKRuntimeOutlineLayout(Recipe):OKRuntimeSharedMaterialLayout(Recipe);
 // main_alpha's depth parent (a masked copy of the translucent one, Family unchanged) is a valid parent for its recipe
 // too: checked against the recipe's translucent blend, a shared material made on it failed every heroine with a mixed
 // part (2026-12-02, 64 of the crowd's 100, "parent schema/render state differs").
 const bool AlphaDepthParent=!Outline&&Recipe==EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent&&Parent->GetName()==OKForgeAlphaDepthParentName();
 float Schema=0;if(!Parent->GetScalarParameterValue(FMaterialParameterInfo(TEXT("__OK_RuntimeMaterialSchema")),Schema)||Schema!=1||Parent->GetBlendMode()!=(Outline||AlphaDepthParent?BLEND_Masked:OKRuntimeSharedMaterialBlendMode(Recipe))||Parent->IsTwoSided()!=(Outline?true:OKRuntimeSharedMaterialTwoSided(Recipe)))return Fail(TEXT("Shared material parent schema/render state differs"));
 // Outline parents authored before the installed outline vertex program (StreetDisplay23 and older) have neither its
 // inputs nor __OK_OutlineApprox; they extrude by the approximate width and never read them, so those are skipped.
 const auto VertexOnly=[&](const FString& N){if(!Outline)return false;if(N==TEXT("__OK_OutlineApprox"))return true;const auto* V=OKRuntimeOutlineVertexLayout(Recipe);const auto* S=OutlineLayout(Recipe);
  return V&&S&&(V->Uniforms.ContainsByPredicate([&](const auto& U){return U.Name==N;})||V->Textures.ContainsByPredicate([&](const auto& T){return T.Name==N;}))
   &&!S->Uniforms.ContainsByPredicate([&](const auto& U){return U.Name==N;})&&!S->Textures.ContainsByPredicate([&](const auto& T){return T.Name==N;});};
 for(auto It=B.Scalars.CreateIterator();It;++It){float X;if(!Parent->GetScalarParameterValue(FMaterialParameterInfo(It.Key()),X)){if(VertexOnly(It.Key().ToString())){It.RemoveCurrent();continue;}return Fail(TEXT("Shared parent scalar parameter absent"));}}
 for(auto It=B.Vectors.CreateIterator();It;++It){FLinearColor X;if(!Parent->GetVectorParameterValue(FMaterialParameterInfo(It.Key()),X)){if(VertexOnly(It.Key().ToString())){It.RemoveCurrent();continue;}return Fail(TEXT("Shared parent vector parameter absent"));}}
 for(const auto& T:Layout->Textures){UTexture* X=nullptr;if(!Parent->GetTextureParameterValue(FMaterialParameterInfo(*T.Name),X)||!X){if(VertexOnly(T.Name)){B.Textures.Remove(*T.Name);continue;}return Fail(TEXT("Shared parent texture/default absent"));}if((T.Dim==2&&!Cast<UTexture2D>(X))||(T.Dim==3&&!Cast<UVolumeTexture>(X))||(T.Dim==4&&!Cast<UTextureCube>(X)))return Fail(TEXT("Shared parent texture dimension differs"));}
 // **A texture that never arrived leaves that one parameter at the parent's authored default; the part is still
 // drawn.** This used to `return Fail("Shared material prepared texture absent")`, which dropped the whole part --
 // a garment gone because one of its maps would not decode.
 //
 // The default is deliberately not one we invent. The check a few lines above has already established that the
 // parent carries a default for every texture the layout names, and those were authored per property: white for a
 // picture, a flat normal for a normal, whatever each mask wants. A single stand-in colour would be right for one
 // of them and wrong for the rest -- white into a mask slot makes the whole garment glow or disappear.
 for(auto It=B.Textures.CreateIterator();It;++It)
 {
  if(It.Value()>=0&&It.Value()<Textures.Num()&&Textures[It.Value()])continue;
  UE_LOG(LogTemp,Warning,TEXT("Shared material: part %s has no texture for %s, the material's own default is used"),
   *P.Name,*It.Key().ToString());
  It.RemoveCurrent();
 }
 auto* M=UMaterialInstanceDynamic::Create(Parent,GetTransientPackage());if(!M)return Fail(TEXT("Runtime material instance allocation failed"));
 for(const auto& V:B.Scalars)M->SetScalarParameterValue(V.Key,V.Value);for(const auto& V:B.Vectors)M->SetVectorParameterValue(V.Key,V.Value);for(const auto& T:B.Textures){M->SetTextureParameterValue(T.Key,Textures[T.Value]);OKRecordRuntimeTextureHandoff(Textures[T.Value],M,T.Key);}
 // OK_OUTLINE_DUMP=1: each outline instance's width inputs (diagnostic).
 static const bool OutlineDump=!FPlatformMisc::GetEnvironmentVariable(TEXT("OK_OUTLINE_DUMP")).IsEmpty();
 if(Outline&&OutlineDump){FString S;for(const TCHAR* N:{TEXT("__OK_OutlineApprox"),TEXT("_linewidthG"),TEXT("_LineWidthS"),TEXT("__OK_OutlineWidth"),TEXT("__OK_OutlineSkinWidth")}){float X=0;S+=FString::Printf(TEXT(" %s=%s"),N,M->GetScalarParameterValue(FMaterialParameterInfo(N),X)?*FString::SanitizeFloat(X):TEXT("-"));}
  // _LineColorG is a vector (:388), so a scalar read would answer nothing for it (ledger 264-29).
  {FLinearColor C;S+=FString::Printf(TEXT(" _LineColorG=%s"),M->GetVectorParameterValue(FMaterialParameterInfo(TEXT("_LineColorG")),C)?*FString::Printf(TEXT("%g,%g,%g,%g"),C.R,C.G,C.B,C.A):TEXT("-"));}
  UE_LOG(LogTemp,Display,TEXT("OK outline instance %s recipe=%d parent=%s%s"),*P.Name,int32(Recipe),*Parent->GetPathName(),*S);}
 Error.Reset();return M;
}

bool OKPrepareRuntimeForgeOpaqueBinding(const FKKRuntimeMaterialPart& P,const FKKRuntimeMaterialScene& S,FKKRuntimeMaterialBinding& B,FString& E){
 if(P.ShaderKind!=2){E=TEXT("Unsupported opaque material family");return false;}return OKPrepareRuntimeSharedMaterialBinding(P,S,B,E);
}
UMaterialInstanceDynamic* OKCreateRuntimeForgeOpaqueMaterial(const FKKRuntimeMaterialPart& P,TConstArrayView<UTexture2D*> T,UMaterialInterface* M,const FKKRuntimeMaterialScene& S,FString& E){
 if(P.ShaderKind!=2){E=TEXT("Unsupported opaque material family");return nullptr;}return OKCreateRuntimeSharedMaterial(P,T,M,S,E);
}

TConstArrayView<EKKRuntimeMaterialRecipe> OKRuntimeSharedMaterialRecipes(){
 static const TArray<EKKRuntimeMaterialRecipe> Recipes=[](){TArray<EKKRuntimeMaterialRecipe> R;for(int32 I=1;I<=int32(EKKRuntimeMaterialRecipe::XukmiEyeWhite);++I)R.Add(EKKRuntimeMaterialRecipe(I));return R;}();return MakeArrayView(Recipes);
}
EKKRuntimeMaterialRecipe OKRuntimeSharedMaterialFallback(EKKRuntimeMaterialRecipe R){
 return R==EKKRuntimeMaterialRecipe::ForgeStudioOpaque?EKKRuntimeMaterialRecipe::ForgeStudio:EKKRuntimeMaterialRecipe::None;
}
static TAutoConsoleVariable<float> CVarOkFaceFlatten(TEXT("ok.FaceFlatten"),0.f,
 TEXT("The face pressed flat along the view, as Wuthering Waves draws toon faces: 0 off .. 0.9 (the most; 1 would put the face, eyes and mouth at one depth). ")
 TEXT("Live; a street scene started at 0 draws the head with the plain parents (no vertex offset); the card reader always can."));
static TAutoConsoleVariable<int32> CVarOkFaceFlattenLock(TEXT("ok.FaceFlattenLock"),0,
 TEXT("1: the direction the face is pressed along stays where it was (turn the camera to see from the side that it is flat)."));
static TAutoConsoleVariable<float> CVarOkFaceFlattenForward(TEXT("ok.FaceFlattenForward"),2.f,
 TEXT("Where the face is pressed to: cm in front of the head bone, toward the camera."));
float OKFaceFlattenStrength(){
 static bool Parsed=false;if(!Parsed){Parsed=true;float V=0;if(FParse::Value(FCommandLine::Get(),TEXT("FaceFlatten="),V))CVarOkFaceFlatten->Set(V,ECVF_SetByCommandline);}
 // At 1 everything in front of the head lands on one plane: face, eyes, mouth and teeth at one depth fight (black
 // patches). Kept below it so their order survives.
 return FMath::Clamp(CVarOkFaceFlatten.GetValueOnGameThread(),0.f,.9f);
}
UMaterialInterface* OKRuntimeFlatFaceParent(UMaterialInterface* Parent,bool bLive){
 // Off when the program started at 0 (the default; the street): the head keeps the plain parents, no vertex offset.
 // Turned to 0 later it stays on the _Flat parents at strength 0, so turning it up again needs no reload. The card
 // reader asks live: its slider turns it on whenever (with the default 0 it never could).
 static const bool StartedOff=OKFaceFlattenStrength()<=0;
 // **`OK_NO_FLAT_FACE_PARENT=1`: keep the plain parent, for diagnosis only.** The reader asks live, so every head
 // part is drawn through the `_Flat` parent even at strength 0 -- which means every "ours against the original"
 // reading taken in the reader went through it. That it changes nothing at strength 0 was an inference until this
 // switch let the two parents be photographed on the same card and subtracted (2026-12-12). An environment
 // variable rather than a cvar because the parent is chosen while the materials are built, before a console
 // command could run; read once, so it costs one `getenv` per process.
 static const bool Plain=!FPlatformMisc::GetEnvironmentVariable(TEXT("OK_NO_FLAT_FACE_PARENT")).IsEmpty();
 if(Plain)return nullptr;
 if(!Parent||(StartedOff&&!bLive))return nullptr;
 static TMap<TWeakObjectPtr<UMaterialInterface>,TWeakObjectPtr<UMaterialInterface>> Cache;static TSet<TWeakObjectPtr<UMaterialInterface>> Absent;
 if(const auto* Hit=Cache.Find(Parent))if(Hit->IsValid())return Hit->Get();
 if(Absent.Contains(Parent))return nullptr;
 const FString Package=Parent->GetOutermost()->GetName()+TEXT("_Flat");const FString Name=FPackageName::GetShortName(Package);
 UMaterialInterface* Flat=FPackageName::DoesPackageExist(Package)?LoadObject<UMaterialInterface>(nullptr,*(Package+TEXT(".")+Name)):nullptr;
 if(!Flat){Absent.Add(Parent);UE_LOG(LogTemp,Display,TEXT("Face flatten: %s has no %s, the head draws unflattened"),*Parent->GetName(),*Name);return nullptr;}
 Cache.Add(Parent,Flat);return Flat;
}
bool OKFaceFlattenChanged(FKKFaceFlattenState& S,const FVector& Head,const FVector& Camera){
 const float Strength=OKFaceFlattenStrength();FVector Dir=Camera-Head;if(!Dir.Normalize())Dir=FVector::ZeroVector;
 // Locked (ok.FaceFlattenLock): the direction it had; only the head moves the plane.
 if(CVarOkFaceFlattenLock.GetValueOnGameThread()!=0&&!S.Dir.IsZero())Dir=S.Dir;
 const FVector Pivot=Head+Dir*CVarOkFaceFlattenForward.GetValueOnGameThread();
 if(Strength==S.Strength&&FVector::DistSquared(Pivot,S.Pivot)<.25&&(Dir|S.Dir)>.99996f)return false;
 S.Pivot=Pivot;S.Dir=Dir;S.Strength=Strength;return true;
}
void OKApplyFaceFlatten(UMaterialInstanceDynamic* M,const FKKFaceFlattenState& S){
 if(!M)return;
 M->SetScalarParameterValue(TEXT("__OK_FaceFlatten"),S.Strength);
 M->SetVectorParameterValue(TEXT("__OK_FaceFlatPivot"),FLinearColor(S.Pivot.X,S.Pivot.Y,S.Pivot.Z,0));
 M->SetVectorParameterValue(TEXT("__OK_FaceFlatDir"),FLinearColor(S.Dir.X,S.Dir.Y,S.Dir.Z,0));
}
#if WITH_EDITOR
// OK_KKUTS_DEBUG=<mode> (diagnostic, editor -game only): the KKUTS parent (M_KKUTS, not its outline) is replaced, in
// memory, by a transient copy whose program writes a diagnostic value instead of the shaded colour (the asset on disk
// is untouched). Modes: ugrad (r=frac(u), g=frac(v): the positive control), ddxu (r=|ddx u|*K, g=|ddy u|*K, b=|ddx v|*K;
// K=OK_KKUTS_DEBUG_K, default 256), lod17 / lod6 / lod16 (CalculateLevelOfDetail of _NormalMap with the sampler the
// program uses (Texture20Sampler), of _NormalMapForMatCap, of _MainTex; r=lod/4, g=lod17 with its own sampler/4),
// tan / bit / nrm (v5 / v6 / v4 .xyz*.5+.5), nm (r,g = _NormalMap .w,.y through the program's sampler, b = through its
// own sampler's .w), or a verbatim statement starting with "o0" (e.g. o0.xyz=v2.xyz;). 2026-12-04, F group.
static UMaterialInterface* OKKKUTSDebugParent(UMaterialInterface* Parent){
 static const FString Mode=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_KKUTS_DEBUG"));
 if(Mode.IsEmpty()||!Parent)return Parent;
 static TMap<TWeakObjectPtr<UMaterialInterface>,TWeakObjectPtr<UMaterial>> Made;
 if(const auto* Hit=Made.Find(Parent))if(Hit->IsValid())return Hit->Get();
 UMaterial* Source=Cast<UMaterial>(Parent);
 if(!Source){UE_LOG(LogTemp,Warning,TEXT("OK kkuts debug: %s is not a UMaterial, left as is"),*Parent->GetPathName());return Parent;}
 static const float K=[]{const FString V=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_KKUTS_DEBUG_K"));return V.IsEmpty()?256.f:FCString::Atof(*V);}();
 const FString UV17=TEXT("float2(mad(v1.xy,cb0[48].xy,cb0[48].zw).x,lerp(mad(v1.xy,cb0[48].xy,cb0[48].zw).y,1.0-mad(v1.xy,cb0[48].xy,cb0[48].zw).y,UVFlip))");
 FString Stmt;
 // Intermediate values: (anchor, float3 expression). The expression is captured right after the program line that
 // starts with the anchor (registers are reused later), and written out at the end. Mode "at" takes them from
 // OK_KKUTS_DEBUG_AFTER / OK_KKUTS_DEBUG_EXPR (no ';' in either: the launcher splits on it).
 FString After,Expr;
 if(Mode==TEXT("fmc")){After=TEXT("r7.xyzw=(Texture6.Sample(");Expr=TEXT("float3(r7.w,r7.y,0)");}          // _NormalMapForMatCap .w/.y
 else if(Mode==TEXT("matuv")){After=TEXT("r3.xyzw=(Texture7.SampleLevel(");Expr=TEXT("float3(r1.z,r1.w,0)");} // matcap UV
 else if(Mode==TEXT("mcap")){After=TEXT("r3.xyzw=(Texture7.SampleLevel(");Expr=TEXT("r3.xyz");}             // _MatCap_Sampler colour
 else if(Mode==TEXT("mmask")){After=TEXT("r5.xyzw=(Texture8.Sample(");Expr=TEXT("r5.xyz");}                // _Set_MatcapMask
 else if(Mode==TEXT("detm")){After=TEXT("r3.xyzw=(Texture19.Sample(");Expr=TEXT("r3.xyz");}                // _DetailMask at v1.xy
 else if(Mode==TEXT("at")){After=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_KKUTS_DEBUG_AFTER"));Expr=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_KKUTS_DEBUG_EXPR"));
  if(After.IsEmpty()||Expr.IsEmpty()){UE_LOG(LogTemp,Warning,TEXT("OK kkuts debug: mode at needs OK_KKUTS_DEBUG_AFTER and OK_KKUTS_DEBUG_EXPR, left as is"));return Parent;}}
 if(!After.IsEmpty())Stmt=TEXT("o0.xyz=okdbg;");
 else if(Mode==TEXT("vcol"))Stmt=TEXT("o0.xyz=v8.xyz;");
 else if(Mode==TEXT("uv34"))Stmt=TEXT("o0.xyz=float3(frac(v2.x),frac(v2.y),frac(v2.z));");
 else if(Mode==TEXT("ugrad"))Stmt=TEXT("o0.xyz=float3(frac(v1.x),frac(v1.y),0);");
 else if(Mode==TEXT("saw16"))Stmt=TEXT("o0.xyz=float3(frac(v1.x*16),0,frac(v1.y*16));"); // jumps at every u=k/16 (tonemap-proof position)
 else if(Mode==TEXT("ddxu"))Stmt=FString::Printf(TEXT("o0.xyz=saturate(float3(abs(ddx(v1.x)),abs(ddy(v1.x)),abs(ddx(v1.y)))*%f);"),K);
 else if(Mode==TEXT("lod17"))Stmt=FString::Printf(TEXT("o0.xyz=float3(Texture17.CalculateLevelOfDetail(Texture20Sampler,%s)/4,Texture17.CalculateLevelOfDetail(Texture17Sampler,%s)/4,0);"),*UV17,*UV17);
 else if(Mode==TEXT("lod6"))Stmt=TEXT("o0.xyz=float3(Texture6.CalculateLevelOfDetail(Texture6Sampler,v1.xy)/4,0,0);");
 else if(Mode==TEXT("lod16"))Stmt=TEXT("o0.xyz=float3(Texture16.CalculateLevelOfDetail(Texture16Sampler,v1.xy)/4,0,0);");
 else if(Mode==TEXT("tan"))Stmt=TEXT("o0.xyz=v5.xyz*.5+.5;");
 else if(Mode==TEXT("bit"))Stmt=TEXT("o0.xyz=v6.xyz*.5+.5;");
 else if(Mode==TEXT("nrm"))Stmt=TEXT("o0.xyz=v4.xyz*.5+.5;");
 else if(Mode==TEXT("nm"))Stmt=FString::Printf(TEXT("o0.xyz=float3(Texture17.Sample(Texture20Sampler,%s).wy,Texture17.Sample(Texture17Sampler,%s).w);"),*UV17,*UV17);
 else if(Mode.StartsWith(TEXT("o0")))Stmt=Mode.EndsWith(TEXT(";"))?Mode:Mode+TEXT(";"); // launch-env splits on ';'
 else if(Mode==TEXT("keep"))Stmt=TEXT("");                                   // output unchanged (with a patch below)
 else {UE_LOG(LogTemp,Warning,TEXT("OK kkuts debug: unknown mode '%s', left as is"),*Mode);return Parent;}
 UMaterial* Copy=DuplicateObject<UMaterial>(Source,GetTransientPackage(),Source->GetFName());
 // The parent builder (PrepareRuntimeSharedMaterial) rewrites the program's last "return o0;" by blend mode
 // ("return float4(o0.rgb,1.0);" for the masked M_KKUTS); the statement goes right before that return.
 UMaterialExpressionCustom* Custom=nullptr;int32 At=INDEX_NONE;
 for(UMaterialExpression* E:Copy->GetExpressions())if(auto* C=Cast<UMaterialExpressionCustom>(E);C&&!Custom)
  for(const TCHAR* Anchor:{TEXT("return float4(o0.rgb,1.0);"),TEXT("return o0;"),TEXT("return float4(o0.rgb,o0.a*RevealOpacity);"),TEXT("return o0*RevealOpacity;")}){
   const int32 Found=C->Code.Find(Anchor,ESearchCase::CaseSensitive,ESearchDir::FromEnd);if(Found!=INDEX_NONE){Custom=C;At=Found;break;}}
 if(!Custom){UE_LOG(LogTemp,Warning,TEXT("OK kkuts debug: no program return of o0 in %s, left as is"),*Parent->GetPathName());return Parent;}
 Custom->Code.InsertAt(At,Stmt+TEXT("\n"));
 if(!After.IsEmpty()){
  // The capture goes after the end of the anchor's line; the anchor must be found exactly once before the return.
  const int32 A=Custom->Code.Find(After,ESearchCase::CaseSensitive);
  const int32 A2=A==INDEX_NONE?INDEX_NONE:Custom->Code.Find(After,ESearchCase::CaseSensitive,ESearchDir::FromStart,A+1);
  const int32 Eol=A==INDEX_NONE?INDEX_NONE:Custom->Code.Find(TEXT("\n"),ESearchCase::CaseSensitive,ESearchDir::FromStart,A);
  if(A==INDEX_NONE||A2!=INDEX_NONE||Eol==INDEX_NONE||Eol>At){UE_LOG(LogTemp,Warning,TEXT("OK kkuts debug: anchor '%s' found %s, left as is"),*After,A==INDEX_NONE?TEXT("0 times"):A2!=INDEX_NONE?TEXT("more than once"):TEXT("after the return"));return Parent;}
  Custom->Code.InsertAt(Eol+1,TEXT("okdbg=")+Expr+TEXT(";\n"));
  Custom->Code.InsertAt(0,TEXT("float3 okdbg=float3(1,0,1);\n")); // magenta = the capture line never ran
  Stmt=FString::Printf(TEXT("after '%s': okdbg=%s"),*After,*Expr);
 }
 // OK_KKUTS_PATCH_AFTER / OK_KKUTS_PATCH (intervention arm): one statement inserted after the program line starting
 // with the anchor (exactly once), before any capture on that same line. E.g. sRGB-decode a sample's channels.
 static const FString PatchAfter=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_KKUTS_PATCH_AFTER"));
 static const FString Patch=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_KKUTS_PATCH"));
 if(!PatchAfter.IsEmpty()&&!Patch.IsEmpty()){
  const int32 A=Custom->Code.Find(PatchAfter,ESearchCase::CaseSensitive);
  const int32 A2=A==INDEX_NONE?INDEX_NONE:Custom->Code.Find(PatchAfter,ESearchCase::CaseSensitive,ESearchDir::FromStart,A+1);
  const int32 Eol=A==INDEX_NONE?INDEX_NONE:Custom->Code.Find(TEXT("\n"),ESearchCase::CaseSensitive,ESearchDir::FromStart,A);
  if(A==INDEX_NONE||A2!=INDEX_NONE||Eol==INDEX_NONE){UE_LOG(LogTemp,Warning,TEXT("OK kkuts patch: anchor '%s' found %s, left as is"),*PatchAfter,A==INDEX_NONE?TEXT("0 times"):TEXT("more than once"));return Parent;}
  Custom->Code.InsertAt(Eol+1,Patch+(Patch.EndsWith(TEXT(";"))?TEXT("\n"):TEXT(";\n")));
  Stmt+=FString::Printf(TEXT(" | patch after '%s': %s"),*PatchAfter,*Patch);
 }
 Copy->PreEditChange(nullptr);Copy->PostEditChange();
 if(GShaderCompilingManager)GShaderCompilingManager->FinishAllCompilation();
 Made.Add(Parent,Copy);Copy->AddToRoot();
 UE_LOG(LogTemp,Display,TEXT("OK kkuts debug parent: %s -> transient copy, mode=%s stmt=%s"),*Parent->GetPathName(),*Mode,*Stmt);
 return Copy;
}
#endif
UMaterialInterface* OKLoadRuntimeSharedMaterialParent(const FString& Root,EKKRuntimeMaterialRecipe R,bool Outline){
 for(EKKRuntimeMaterialRecipe Try=R;Try!=EKKRuntimeMaterialRecipe::None;Try=OKRuntimeSharedMaterialFallback(Try)){
  const FString Base=OKRuntimeSharedMaterialParentName(Try);if(Base.IsEmpty())break;
  const FString Name=Base+(Outline?TEXT("_Outline"):TEXT(""));
  const FString Path=Root/Name+TEXT(".")+Name;
  if(!FPackageName::DoesPackageExist(Root/Name))continue;
  if(auto* Parent=LoadObject<UMaterialInterface>(nullptr,*Path)){
#if WITH_EDITOR
   if(Try==EKKRuntimeMaterialRecipe::KKUTS&&!Outline)return OKKKUTSDebugParent(Parent);
#endif
   return Parent;
  }
 }
 return nullptr;
}
bool OKOpenRuntimeMaterialShaderLibrary(const FString& Library){
#if WITH_EDITOR
 return true;
#else
 static TMap<FString,bool> Opened;
 if(const bool* Was=Opened.Find(Library))return *Was;
 const bool bOpen=FShaderCodeLibrary::OpenLibrary(Library,FPaths::ProjectContentDir());
 if(!bOpen)UE_LOG(LogTemp,Warning,TEXT("High model shader library %s not found; cooked parents may lack shaders"),*Library);
 Opened.Add(Library,bOpen);
 return bOpen;
#endif
}
void OKPreloadRuntimeSharedMaterialParents(const FString& Root,const FString& Library){
 if(Root.IsEmpty())return;
 // OK_NO_MATERIAL_PRELOAD=1: the first card loads each parent itself again (to compare with the preload).
 static const bool bOff=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_NO_MATERIAL_PRELOAD"))==TEXT("1");
 if(bOff)return;
 if(!UAssetManager::IsInitialized())return;
 // A cooked parent takes its shaders from the library open when it is serialized: loaded before RuntimeMaterialBake
 // is open, every parent fell back to the default material for the whole run and the cards drew black (the Studio
 // package, 2026-11-17). No library, no preload: the first card then reports it.
 if(!OKOpenRuntimeMaterialShaderLibrary(Library))return;
 // One request per root; the handles are kept for the process so the parents stay resident.
 static TMap<FString,TSharedPtr<FStreamableHandle>> Requested;
 if(Requested.Contains(Root))return;
 TArray<FSoftObjectPath> Paths;
 for(const EKKRuntimeMaterialRecipe R:OKRuntimeSharedMaterialRecipes()){
  const FString Base=OKRuntimeSharedMaterialParentName(R);if(Base.IsEmpty())continue;
  // The outline variant as well (a part with an outline loads it through the same call), and the `_Flat` ones the
  // head's parts load through OKRuntimeFlatFaceParent — the reader asks for those live, and they are timed into the
  // same parent_load_ms.
  for(const bool Outline:{false,true})for(const bool Flat:{false,true}){
   const FString Name=Base+(Outline?TEXT("_Outline"):TEXT(""))+(Flat?TEXT("_Flat"):TEXT(""));
   if(!FPackageName::DoesPackageExist(Root/Name))continue;
   Paths.AddUnique(FSoftObjectPath(Root/Name+TEXT(".")+Name));
  }
 }
 if(Paths.IsEmpty()){Requested.Add(Root,nullptr);return;}
 Requested.Add(Root,UAssetManager::GetStreamableManager().RequestAsyncLoad(Paths,FStreamableDelegate(),FStreamableManager::DefaultAsyncLoadPriority,/*bManageActiveHandle*/false,/*bStartStalled*/false,TEXT("OKRuntimeSharedMaterialParents")));
 UE_LOG(LogTemp,Display,TEXT("OKCARD_PROFILE preload shared parents root=%s asked=%d"),*Root,Paths.Num());
}

FString OKRuntimeSharedMaterialParentName(EKKRuntimeMaterialRecipe R){
 if(int32(R)>=13){static const TCHAR* Names[]={TEXT("M_KoikanoSkin"),TEXT("M_ForgeSkin"),TEXT("M_KoikanoNose"),TEXT("M_KoikanoBrow"),TEXT("M_KoikanoClothesOpaque"),TEXT("M_KoikanoClothesColor"),TEXT("M_KoikanoClothesItem"),TEXT("M_KoikanoClothesItemAlpha"),TEXT("M_KoikanoClothesAlphaCull"),TEXT("M_KoikanoClothesAlpha"),TEXT("M_IBLAlpha"),TEXT("M_KoikanoClothesItemTranslucent"),TEXT("M_KoikanoClothesItemAlphaTranslucent"),TEXT("M_IBLDepth"),TEXT("M_KoikanoHairSun0"),TEXT("M_KoikanoHairSun1"),TEXT("M_KoikanoHairSun2"),TEXT("M_KoikanoHairSun3"),TEXT("M_KoikanoHairSun4"),TEXT("M_KoikanoHairSun5"),TEXT("M_KoikanoHairSun6"),TEXT("M_KoikanoHairSun7"),TEXT("M_KoikanoGlasses0"),TEXT("M_KoikanoGlasses1"),TEXT("M_KoikanoGlasses2"),TEXT("M_KoikanoGlasses3"),TEXT("M_KoikanoGlasses4"),TEXT("M_KoikanoGlasses5"),TEXT("M_KoikanoGlasses6"),TEXT("M_KoikanoGlasses7"),TEXT("M_KoikanoGlasses8"),TEXT("M_KoikanoGlasses9"),TEXT("M_KoikanoGlasses10"),TEXT("M_KoikanoGlasses11"),TEXT("M_IBLOpaque"),TEXT("M_KKUSSItem"),TEXT("M_XukmiItem"),TEXT("M_ForgeGlasses"),TEXT("M_ForgeMDK"),TEXT("M_Goo"),TEXT("M_ForgeDither"),TEXT("M_ForgeEmission"),TEXT("M_KKUSS"),TEXT("M_ForgeEyeWhiteLod"),TEXT("M_OilPainting"),TEXT("M_BetterMatcap"),TEXT("M_KoikanoLowAlphaCull"),TEXT("M_KoikanoLowAlpha"),TEXT("M_ForgeStudio"),TEXT("M_ForgeStudioOpaque"),TEXT("M_KKUTS"),TEXT("M_KKUTSItem"),TEXT("M_KKUTSAlpha"),TEXT("M_KKUTSHair"),TEXT("M_KKUTSEye"),TEXT("M_KKUTSEyeWhite"),TEXT("M_KKUSSAlpha"),TEXT("M_KKUSSHair"),TEXT("M_XukmiEyeWhite")};static_assert(UE_ARRAY_COUNT(Names)==int32(EKKRuntimeMaterialRecipe::XukmiEyeWhite)-12,"one parent name per recipe 13..XukmiEyeWhite");return int32(R)<=int32(EKKRuntimeMaterialRecipe::XukmiEyeWhite)?FString(Names[int32(R)-13]):FString();}
 switch(R){case EKKRuntimeMaterialRecipe::ForgeOpaque:return TEXT("M_ForgeOpaque");case EKKRuntimeMaterialRecipe::ForgeAlphaMasked:return TEXT("M_ForgeAlphaMasked");case EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent:return TEXT("M_ForgeAlphaTranslucent");case EKKRuntimeMaterialRecipe::ForgeItem:return TEXT("M_ForgeItem");case EKKRuntimeMaterialRecipe::ForgeHair:return TEXT("M_ForgeHair");case EKKRuntimeMaterialRecipe::ForgeHairFront:return TEXT("M_ForgeHairFront");case EKKRuntimeMaterialRecipe::ForgeStudioAlpha:return TEXT("M_ForgeStudioAlpha");case EKKRuntimeMaterialRecipe::ForgeEyeWhite:return TEXT("M_ForgeEyeWhite");case EKKRuntimeMaterialRecipe::ForgeEye:return TEXT("M_ForgeEye");case EKKRuntimeMaterialRecipe::KoikanoEyeWhite:return TEXT("M_KoikanoEyeWhite");case EKKRuntimeMaterialRecipe::KoikanoEye:return TEXT("M_KoikanoEye");case EKKRuntimeMaterialRecipe::ForgeNose:return TEXT("M_ForgeNose");default:return FString();}
}

bool OKRuntimeSharedMaterialIsEyeWhite(EKKRuntimeMaterialRecipe R){using E=EKKRuntimeMaterialRecipe;return R==E::KoikanoEyeWhite||R==E::ForgeEyeWhite||R==E::ForgeEyeWhiteLod||R==E::KKUTSEyeWhite||R==E::XukmiEyeWhite;}
bool OKRuntimeSharedMaterialIsIris(EKKRuntimeMaterialRecipe R){using E=EKKRuntimeMaterialRecipe;return R==E::KoikanoEye||R==E::ForgeEye||R==E::KKUTSEye;}
bool OKRuntimeSharedMaterialTranslucent(EKKRuntimeMaterialRecipe R){return (R>=EKKRuntimeMaterialRecipe::KoikanoGlasses0&&R<=EKKRuntimeMaterialRecipe::KoikanoGlasses11)||R==EKKRuntimeMaterialRecipe::KKUSSAlpha||R==EKKRuntimeMaterialRecipe::KKUTSAlpha||R==EKKRuntimeMaterialRecipe::KKUTSEye||R==EKKRuntimeMaterialRecipe::KKUTSEyeWhite||R==EKKRuntimeMaterialRecipe::ForgeStudio||R==EKKRuntimeMaterialRecipe::KoikanoLowAlphaCull||R==EKKRuntimeMaterialRecipe::KoikanoLowAlpha||R==EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod||R==EKKRuntimeMaterialRecipe::Goo||R==EKKRuntimeMaterialRecipe::BetterMatcap||R==EKKRuntimeMaterialRecipe::XukmiItem||R==EKKRuntimeMaterialRecipe::ForgeGlasses||R==EKKRuntimeMaterialRecipe::IBLAlpha||R==EKKRuntimeMaterialRecipe::KoikanoClothesItemTranslucent||R==EKKRuntimeMaterialRecipe::KoikanoClothesItemAlphaTranslucent||R==EKKRuntimeMaterialRecipe::KoikanoNose||R==EKKRuntimeMaterialRecipe::KoikanoBrow||R==EKKRuntimeMaterialRecipe::KoikanoClothesAlphaCull||R==EKKRuntimeMaterialRecipe::KoikanoClothesAlpha||R==EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent||R==EKKRuntimeMaterialRecipe::ForgeStudioAlpha||R==EKKRuntimeMaterialRecipe::ForgeEyeWhite||R==EKKRuntimeMaterialRecipe::ForgeEye||R==EKKRuntimeMaterialRecipe::KoikanoEyeWhite||R==EKKRuntimeMaterialRecipe::KoikanoEye||R==EKKRuntimeMaterialRecipe::ForgeNose||R==EKKRuntimeMaterialRecipe::XukmiEyeWhite;}
bool OKRuntimeSharedMaterialTwoSided(EKKRuntimeMaterialRecipe R){return R!=EKKRuntimeMaterialRecipe::KKUSSAlpha&&R!=EKKRuntimeMaterialRecipe::KKUTSEye&&R!=EKKRuntimeMaterialRecipe::KKUTSEyeWhite&&R!=EKKRuntimeMaterialRecipe::KoikanoLowAlphaCull&&R!=EKKRuntimeMaterialRecipe::Goo&&R!=EKKRuntimeMaterialRecipe::BetterMatcap&&R!=EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod&&R!=EKKRuntimeMaterialRecipe::ForgeGlasses&&R!=EKKRuntimeMaterialRecipe::ForgeMDK&&R!=EKKRuntimeMaterialRecipe::IBLDepth&&R!=EKKRuntimeMaterialRecipe::IBLAlpha&&R!=EKKRuntimeMaterialRecipe::KoikanoSkin&&R!=EKKRuntimeMaterialRecipe::KoikanoNose&&R!=EKKRuntimeMaterialRecipe::KoikanoBrow&&R!=EKKRuntimeMaterialRecipe::KoikanoClothesAlphaCull&&R!=EKKRuntimeMaterialRecipe::ForgeStudioAlpha&&R!=EKKRuntimeMaterialRecipe::ForgeEyeWhite&&R!=EKKRuntimeMaterialRecipe::ForgeEye&&R!=EKKRuntimeMaterialRecipe::KoikanoEyeWhite&&R!=EKKRuntimeMaterialRecipe::KoikanoEye&&R!=EKKRuntimeMaterialRecipe::ForgeNose&&R!=EKKRuntimeMaterialRecipe::XukmiEyeWhite;}
/// **Read this first: this function does not run while the game runs.** The varyings it returns are baked into
/// the shared material assets under `/Game/IndependentResources/RuntimeMaterials/` by
/// `Tools/GpuPoseAudit/.../PrepareRuntimeSharedMaterial.cpp:263`, and the reader then instances those assets
/// (`MID_M_ForgeHair_* parent=M_ForgeHair`). The one runtime caller is `KKPreviewActor.cpp:6957`, and that is the
/// skin shadow material, not hair. **So an environment switch here takes effect when the PREPARE TOOL runs and
/// the assets are regenerated -- never by rebuilding the game and relaunching.** Setting it on the reader and
/// measuring 0 px measures nothing: B 線 lost a pair of runs to exactly that on 2026-12-12, and `ok.Mat list`
/// showing an asset parent rather than a generated material was the clue that said so.
///
/// **`OK_HAIR_UV2=1`: an arm, not a fix.** `ForgeHair` has no varyings case of its own, so it falls to `Packed`,
/// which sets `v2/v3/v4` and leaves `v1.zw` at 0 -- while `ForgeHairProgram.inl:96` reads it
/// (`r2.x = mad(r0.w, 0.005, v1.z)`), so that term is inert on every hair part and the deep-hair region does not
/// darken (ours 49.0 against the original's 12.9; A 線/B 線 2026-12-12). Every other family that reads `v1.zw`
/// writes it: `ForgeSkin`, `KKUTSEye`, `ForgeGlasses` and `KoikanoSkin` put UV2 there.
///
/// **The original does write UV2 there -- that is now read, not guessed.** `Tools/dump_shader_stage.lua`
/// disassembles the installed vertex program beside the pixel one we already ship, and both hair shaders say the
/// same thing (`--shader "Shader Forge/main_hair" --stage vertex --keywords DIRECTIONAL`, and `main_hair_front`):
///     Input  TEXCOORD1 -> v4        (the mesh's second UV set)
///     mov o1.xy, v3.xyxx            (TEXCOORD0 = UV0, untouched; the `_ST` scaling is in the pixel program)
///     mov o1.zw, v4.xxxy            (TEXCOORD1 = UV2, untouched)
/// The reading mattered: `KKUTSEyeWhite` writes the literal `float2(1,0)` into the same slot, so "the others use
/// UV2" would not have implied hair does.
///
/// **It is still off by default, and the remaining doubt is the v flip, not the channel.** Our `1-SecondaryUV.y`
/// is a convention argument -- our import flips V, and `ForgeSkin`/`KKUTSEye`/`KoikanoSkin` all compensate the
/// same way -- while the original copies straight. That argument is consistent but unmeasured, and this term
/// feeds the deep-hair shadow on every card, so it waits for a picture. **And one card cannot settle it either**:
/// hair parts differ in whether they carry UV2 at all (vanilla `cf_hair_*` do, mod-added hair does not), so on a
/// card whose hair has no UV2 this arm is 0 px by construction -- that 0 says nothing.
static bool OKHairSecondaryUVArm()
{
 static const bool On = !FPlatformMisc::GetEnvironmentVariable(TEXT("OK_HAIR_UV2")).IsEmpty();
 // Say so where it engages -- which is inside whatever process bakes the material, so the line lands in the
 // prepare tool's log, not the reader's. A silent arm is how the last pair of runs was wasted; and an arm that
 // prints only when it is on also tells the other side, by its absence, that it did not engage.
 if (On)
 {
  static bool Said = false;
  if (!Said) { Said = true; UE_LOG(LogTemp, Display, TEXT("OK hair UV2 arm ENGAGED (OK_HAIR_UV2): ForgeHair/ForgeHairFront get v1.zw=UV2; this is baked into the material asset")); }
 }
 return On;
}

FString OKRuntimeSharedMaterialVaryings(EKKRuntimeMaterialRecipe R){
 if(R==EKKRuntimeMaterialRecipe::ForgeStudioOpaque)R=EKKRuntimeMaterialRecipe::ForgeStudio;
 if(int32(R)<13||int32(R)>int32(EKKRuntimeMaterialRecipe::XukmiEyeWhite)||R==EKKRuntimeMaterialRecipe::IBLDepth)return {};
 if(R==EKKRuntimeMaterialRecipe::KoikanoClothesItemTranslucent)R=EKKRuntimeMaterialRecipe::KoikanoClothesItem;
 if(R==EKKRuntimeMaterialRecipe::KoikanoClothesItemAlphaTranslucent)R=EKKRuntimeMaterialRecipe::KoikanoClothesItemAlpha;
 const FString Common=TEXT("float3 wp=float3(-Position.x,Position.z,Position.y)*.01;float3 wn=normalize(float3(-Normal.x,Normal.z,Normal.y));float4 v7=0,v8=0,v9=0,v10=0,v11=0,v12=0,v13=0,v14=0,v15=0;float front=asfloat(FaceSign>0?0xffffffffu:0u);v7.x=v8.x=v9.x=front;\n");
 if(R==EKKRuntimeMaterialRecipe::ForgeSkin)return Common+TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y);v2=float4(ThirdUV.x,1-ThirdUV.y,FourthUV.x,1-FourthUV.y);v3=float4(wp,1);v4=float4(wn,0);v5=float4(normalize(t),0);v6=float4(normalize(b),0);v7=VertexColor;\n");
 if(R==EKKRuntimeMaterialRecipe::KoikanoNose)return Common+TEXT("v2=float4(wn,0);v3=float4(wp,1);\n");
 if(R==EKKRuntimeMaterialRecipe::IBLAlpha||R==EKKRuntimeMaterialRecipe::IBLOpaque){const int32 CB=AdditionalLayout(R)->Sizes.Num()-1;FString Code=Common;const TCHAR* Dest[]={TEXT("v1.xy"),TEXT("v1.zw"),TEXT("v2.xy"),TEXT("v2.zw"),TEXT("v3.xy"),TEXT("v3.zw")};for(int32 I=0;I<6;++I)Code+=FString::Printf(TEXT("%s=float2(UV.x,1-UV.y)*cb%d[%d].xy+cb%d[%d].zw;\n"),Dest[I],CB,I,CB,I);return Code+TEXT("v4=float4(t.x,b.x,wn.x,wp.x);v5=float4(t.y,b.y,wn.y,wp.y);v6=float4(t.z,b.z,wn.z,wp.z);v7=0;\n");}
 if(int32(R)>=27&&int32(R)<=46){const int32 CB=AdditionalLayout(R)->Sizes.Num()-1;FString Code=Common+TEXT("v2=float4(t.x,b.x,wn.x,wp.x);v3=float4(t.y,b.y,wn.y,wp.y);v4=float4(t.z,b.z,wn.z,wp.z);v5=0;v6=0;\n");Code+=FString::Printf(TEXT("v1.xy=float2(UV.x,1-UV.y)*cb%d[0].xy+cb%d[0].zw;\n"),CB,CB);if(int32(R)<=34)Code+=FString::Printf(TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y)*cb%d[1].xy+cb%d[1].zw;\n"),CB,CB);if(OKRuntimeSharedMaterialUsesVertexAmbient(R))Code+=TEXT("v5.xyz=VertexAmbient;\n");return Code;}
 if(R==EKKRuntimeMaterialRecipe::KKUSSItem||R==EKKRuntimeMaterialRecipe::KKUSSAlpha){const int32 CB=AdditionalLayout(R)->Sizes.Num()-1;FString Code=Common;const TCHAR* Inputs[]={TEXT("UV"),TEXT("SecondaryUV"),TEXT("ThirdUV"),TEXT("FourthUV")};const TCHAR* Dest[]={TEXT("v1.xy"),TEXT("v1.zw"),TEXT("v2.xy"),TEXT("v2.zw")};for(int32 I=0;I<4;++I)Code+=FString::Printf(TEXT("%s=float2(%s.x,1-%s.y)*cb%d[%d].xy+cb%d[%d].zw;\n"),Dest[I],Inputs[I],Inputs[I],CB,I,CB,I);return Code+TEXT("v3=float4(t.x,b.x,wn.x,wp.x);v4=float4(t.y,b.y,wn.y,wp.y);v5=float4(t.z,b.z,wn.z,wp.z);v6=VertexColor;v7=0;v8=0;v9=0;\n");}
 if(R==EKKRuntimeMaterialRecipe::XukmiItem||R==EKKRuntimeMaterialRecipe::ForgeMDK)return Common+TEXT("v2=float4(wp,1);v3=float4(wn,0);v4=float4(normalize(t),sign(dot(cross(wn,t),b)));v5=float4(normalize(b),0);v6=0;\n");
 if(R==EKKRuntimeMaterialRecipe::Goo||R==EKKRuntimeMaterialRecipe::BetterMatcap){const int32 CB=AdditionalLayout(R)->Sizes.Num()-1;return Common+FString::Printf(TEXT("v1.xy=float2(UV.x,1-UV.y)*cb%d[0].xy+cb%d[0].zw;v2=float4(wn,0);v3=float4(wp,1);v4=0;v5=0;\n"),CB,CB);}
 if(R==EKKRuntimeMaterialRecipe::OilPainting){const int32 CB=AdditionalLayout(R)->Sizes.Num()-1;return Common+FString::Printf(TEXT("v1.xy=float2(UV.x,1-UV.y)*cb%d[0].xy+cb%d[0].zw;\n"),CB,CB);}
 if(R==EKKRuntimeMaterialRecipe::ForgeStudio)return Common+TEXT("v2=float4(wp,1);v3=float4(wn,0);v4=float4(normalize(t),0);v5=float4(normalize(b),0);\n");
 if(R==EKKRuntimeMaterialRecipe::ForgeEmission)return Common+TEXT("v2=float4(wp,1);v3=float4(wn,0);v4=float4(normalize(t),0);v5=float4(normalize(b),0);v6=float4(front,0,0,0);\n");
 // **`v3` is the world normal this family shades with, not a spare slot.** Its program normalizes `v3`
 // (`ForgeEyeWhiteLodProgram.inl:33-35` `rsqrt(dot(v3,v3))*v3`) and dots it with `_WorldSpaceLightPos0` to get
 // the `_RampG` lookup -- the family's only shading term. Handing it a literal 0 makes `rsqrt(0)` infinite and
 // `inf*0` a NaN, so the ramp is sampled at a NaN coordinate and every vertex comes out on the shade end: the
 // whole eyebrow lilac instead of the reference's thin lower band (B line measured 21/21 painted pixels on c12
 // against the original's 3/20, and the source-end model predicts 0% upper / 88.9% lower -- which is the
 // original's picture, not ours). `OpenKoikatsu.Runtime.Varyings.NormalizedSlots` now fails on any recipe that
 // hands 0 to a slot its program normalizes.
 // **The parents already baked still carry the old code**: this string is only read by the offline generator
 // (`PrepareRuntimeSharedMaterial.cpp:263`), which refuses a root that exists (`:175`), so every
 // `M_ForgeEyeWhiteLod*` under `Content/IndependentResources/RuntimeMaterials/` keeps `v3=0` until it is re-baked.
 if(R==EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod)return Common+TEXT("v2=float4(wp,1);v3=float4(wn,0);\n");
 // xukmi/EyeWPlus 1.3.1 vertex program: o3 = world position, o4 = normalized world normal (pixel reads v1.xy and v4.xyz).
 if(R==EKKRuntimeMaterialRecipe::XukmiEyeWhite)return Common+TEXT("v3=float4(wp,1);v4=float4(wn,0);\n");
 if(R==EKKRuntimeMaterialRecipe::KKUSS)return Common+TEXT("v1=float4(t.x,b.x,wn.x,wp.x);v2=float4(t.y,b.y,wn.y,wp.y);v3=float4(t.z,b.z,wn.z,wp.z);v4=VertexColor;v6=float4(UV.x,1-UV.y,SecondaryUV.x,1-SecondaryUV.y);v7=float4(ThirdUV.x,1-ThirdUV.y,FourthUV.x,1-FourthUV.y);v8=float4(wp,1);v9=float4(wn,0);v10=float4(normalize(t),0);v11=float4(normalize(b),0);v13=0;\n");
 if(R==EKKRuntimeMaterialRecipe::KKUSSHair)return Common+TEXT("v1=float4(t.x,b.x,wn.x,wp.x);v2=float4(t.y,b.y,wn.y,wp.y);v3=float4(t.z,b.z,wn.z,wp.z);v4=float4(UV.x,1-UV.y,SecondaryUV.x,1-SecondaryUV.y);v5=float4(wp,1);v6=float4(wn,0);v7=float4(normalize(t),0);v8=float4(normalize(b),0);v10=0;\n");
 if(R==EKKRuntimeMaterialRecipe::KKUTS||R==EKKRuntimeMaterialRecipe::KKUTSItem||R==EKKRuntimeMaterialRecipe::KKUTSAlpha)return Common+TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y);v2=float4(ThirdUV.x,1-ThirdUV.y,FourthUV.x,1-FourthUV.y);v3=float4(wp,1);v4=float4(wn,1);v5=float4(normalize(t),0);v6=float4(normalize(b),0);v7=0;v8=VertexColor;v9=float4(wp,1);v10=float4(wn,0);v11=float4(normalize(t),0);v12=float4(normalize(b),0);v13=float4(front,0,0,0);\n");
 if(R==EKKRuntimeMaterialRecipe::KKUTSHair)return Common+TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y);v2=float4(wp,1);v3=float4(wn,1);v4=float4(normalize(t),0);v5=float4(normalize(b),0);v6=VertexColor;v7=float4(wp,1);v8=float4(wn,0);v9=float4(normalize(t),0);v10=float4(normalize(b),0);v11=float4(front,0,0,0);\n");
 if(R==EKKRuntimeMaterialRecipe::KKUTSEye)return Common+TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y);v2=float4(ThirdUV.x,1-ThirdUV.y,1,0);v3=float4(wp,1);v4=float4(wn,0);v5=float4(normalize(t),0);v6=float4(normalize(b),0);v7=float4(wp,1);v8=float4(wn,0);v9=float4(normalize(t),0);v10=float4(normalize(b),0);\n");
 if(R==EKKRuntimeMaterialRecipe::KKUTSEyeWhite)return Common+TEXT("v1.zw=float2(1,0);v2=float4(wp,1);v3=float4(wn,0);v4=float4(wp,1);v5=float4(wn,0);v6=float4(normalize(t),0);v7=float4(normalize(b),0);\n");
 if(R==EKKRuntimeMaterialRecipe::ForgeDither)return Common+TEXT("float2 ndc=(Parameters.SvPosition.xy-ResolvedView.ViewRectMin.xy)*ResolvedView.ViewSizeAndInvSize.zw*2-1;v2=float4(ndc.x,-ndc.y,0,1);\n");
 if(R==EKKRuntimeMaterialRecipe::ForgeGlasses)return Common+TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y);v2=float4(ThirdUV.x,1-ThirdUV.y,0,0);v3=float4(wp,1);v4=float4(wn,0);v5=float4(normalize(t),0);v6=float4(normalize(b),0);v7=0;\n");
 FString Packed=Common+TEXT("v2=float4(t.x,b.x,wn.x,wp.x);v3=float4(t.y,b.y,wn.y,wp.y);v4=float4(t.z,b.z,wn.z,wp.z);v5=0;v6=0;\n");
 if(R==EKKRuntimeMaterialRecipe::KoikanoSkin)Packed=Common+TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y);v2=float4(ThirdUV.x,1-ThirdUV.y,FourthUV.x,1-FourthUV.y);v3=float4(t.x,b.x,wn.x,wp.x);v4=float4(t.y,b.y,wn.y,wp.y);v5=float4(t.z,b.z,wn.z,wp.z);v6=VertexColor;v7=0;\n");
 if((int32(R)>=17&&int32(R)<=22)||R==EKKRuntimeMaterialRecipe::KoikanoLowAlphaCull||R==EKKRuntimeMaterialRecipe::KoikanoLowAlpha){const int32 CB=AdditionalLayout(R)->Sizes.Num()-1;Packed+=FString::Printf(TEXT("v1.xy=float2(UV.x,1-UV.y)*cb%d[0].xy+cb%d[0].zw;\n"),CB,CB);if(R!=EKKRuntimeMaterialRecipe::KoikanoClothesItem&&R!=EKKRuntimeMaterialRecipe::KoikanoClothesItemAlpha)Packed+=FString::Printf(TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y)*cb%d[1].xy+cb%d[1].zw;\n"),CB,CB);}
 // The hair arm (`OK_HAIR_UV2`, off by default -- see `OKHairSecondaryUVArm`). `ForgeHairFront` is in scope
 // because its vertex program writes `o1.zw` from the second UV set exactly as `main_hair` does.
 if((R==EKKRuntimeMaterialRecipe::ForgeHair||R==EKKRuntimeMaterialRecipe::ForgeHairFront)&&OKHairSecondaryUVArm())Packed+=TEXT("v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y);\n");
 if(OKRuntimeSharedMaterialUsesVertexAmbient(R))Packed+=R==EKKRuntimeMaterialRecipe::KoikanoSkin?TEXT("v7.xyz=VertexAmbient;\n"):(R==EKKRuntimeMaterialRecipe::KoikanoClothesItem||R==EKKRuntimeMaterialRecipe::KoikanoClothesItemAlpha)?TEXT("v6.xyz=VertexAmbient;\n"):TEXT("v5.xyz=VertexAmbient;\n");
 return Packed;
}

EBlendMode OKRuntimeSharedMaterialBlendMode(EKKRuntimeMaterialRecipe R){if(R==EKKRuntimeMaterialRecipe::KKUSSAlpha||R==EKKRuntimeMaterialRecipe::ForgeStudio||R==EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod||R==EKKRuntimeMaterialRecipe::Goo||R==EKKRuntimeMaterialRecipe::BetterMatcap||R==EKKRuntimeMaterialRecipe::XukmiItem||R==EKKRuntimeMaterialRecipe::ForgeGlasses)return BLEND_AlphaComposite;return OKRuntimeSharedMaterialTranslucent(R)?BLEND_Translucent:BLEND_Masked;}

const FKKRuntimeShaderLayout* OKRuntimeOutlineLayout(EKKRuntimeMaterialRecipe R){
 static TMap<EKKRuntimeMaterialRecipe,FKKRuntimeShaderLayout> Layouts;
 const auto* Source=OutlineLayout(R);if(!Source)return nullptr;
 if(const auto* Found=Layouts.Find(R))return Found;
 auto L=*Source;const int32 CB=L.Sizes.Num();int32 Offset=0;
 for(const TCHAR* N:{TEXT("__OK_OutlineWidth"),TEXT("__OK_OutlineSkinWidth"),TEXT("_DetailMask_ST"),TEXT("_AlphaMask_ST"),TEXT("_MainTex_ST"),TEXT("_texcoord_ST"),TEXT("_texcoord2_ST"),TEXT("_texcoord3_ST"),TEXT("_texcoord4_ST"),TEXT("_LineMask_ST")}){
  if(L.Uniforms.ContainsByPredicate([&](const auto& U){return U.Name==N;}))continue;
  FKKRuntimeShaderUniform U;U.Name=N;U.CB=CB;U.Offset=Offset++*16;U.Dim=U.Name.StartsWith(TEXT("__OK"))?1:4;U.Default=FLinearColor(1,1,0,0);L.Uniforms.Add(U);
 }
 // The installed outline vertex program's material inputs (_linewidthG, _LineWidthS, _alpha_a, ...): parameters of
 // the outline parent like the fragment's, so the hull extrudes exactly as the game's. Engine values (camera,
 // matrices) are supplied by the parent itself.
 if(const auto* Vertex=OutlineVertexLayout(R)){
  for(const auto& V:Vertex->Uniforms){
   if(Automatic(V)||V.Name.StartsWith(TEXT("unity_"))||L.Uniforms.ContainsByPredicate([&](const auto& U){return U.Name==V.Name;}))continue;
   FKKRuntimeShaderUniform U=V;U.CB=CB;U.Offset=Offset++*16;L.Uniforms.Add(U);
  }
  for(const auto& V:Vertex->Textures)if(!L.Textures.ContainsByPredicate([&](const auto& T){return T.Name==V.Name;})){FKKRuntimeShaderTexture T=V;T.Index=0;for(const auto& E:L.Textures)T.Index=FMath::Max(T.Index,E.Index+1);T.Sampler=T.Index;L.Textures.Add(T);}
 }
 if(Offset)L.Sizes.Add(Offset);
 for(const TCHAR* N:{TEXT("_DetailMask"),TEXT("_AlphaMask")})if(!L.Textures.ContainsByPredicate([&](const auto& T){return T.Name==N;})){FKKRuntimeShaderTexture T;T.Name=N;T.Default=TEXT("white");T.Index=0;for(const auto& V:L.Textures)T.Index=FMath::Max(T.Index,V.Index+1);T.Sampler=T.Index;L.Textures.Add(T);}
 return &Layouts.Add(R,MoveTemp(L));
}
FString OKRuntimeOutlineProgram(EKKRuntimeMaterialRecipe R){return OutlineProgram(R);}
const FKKRuntimeShaderLayout* OKRuntimeOutlineVertexLayout(EKKRuntimeMaterialRecipe R){return OutlineVertexLayout(R);}
FString OKRuntimeOutlineVertexProgram(EKKRuntimeMaterialRecipe R){return OutlineVertexProgram(R);}
// ok.OutlineApprox 1: outlines extrude by the earlier hand-written per-family width (and the hair minimum pixel
// width) instead of the installed outline vertex program. Read when a material instance is bound.
static TAutoConsoleVariable<int32> CVarOKOutlineApprox(TEXT("ok.OutlineApprox"),0,
 TEXT("0: outline hull width from the game's outline vertex program (default). 1: the earlier approximate per-family width."));
float OKRuntimeOutlineApprox(){
 static const int32 Env=[]{const FString V=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_OUTLINE_APPROX"));return V.IsEmpty()?-1:FCString::Atoi(*V);}();
 return (Env>=0?Env:CVarOKOutlineApprox.GetValueOnAnyThread())!=0?1.f:0.f;
}

// Shader Forge/main_alpha's depth pass (OKRegisterForgeAlphaDepthPass). Read when a part's materials are made: reopen the
// card after changing it.
static void OKForgeAlphaDepthLiveSwitch(IConsoleVariable*);
// OK_FORGE_ALPHA_DEPTH only sets the starting value: it used to override the cvar for good, so in a reader started with
// it `ok.ForgeAlphaDepth 0` switched nothing and an on/off comparison measured on against on (2026-12-02, C045/C056).
static int32 OKForgeAlphaDepthStart(){const FString V=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_FORGE_ALPHA_DEPTH"));return V.IsEmpty()?1:FCString::Atoi(*V);}
static TAutoConsoleVariable<int32> CVarOKForgeAlphaDepth(TEXT("ok.ForgeAlphaDepth"),OKForgeAlphaDepthStart(),
 TEXT("1: a main_alpha part with opaque and see-through texels also draws its opaque ones in a depth-writing masked pass, as Unity's ZWrite On (default). 0: translucent only, as before 2026-12-02. Live for the parts made while it was 1 (their overlay goes and comes back); parts made while it was 0 get none until reopened. OK_FORGE_ALPHA_DEPTH sets the starting value."),
 FConsoleVariableDelegate::CreateStatic(&OKForgeAlphaDepthLiveSwitch));
bool OKForgeAlphaDepthEnabled(){return CVarOKForgeAlphaDepth.GetValueOnAnyThread()!=0;}
bool OKForgeAlphaWantsDepthPass(const FKKRuntimeMaterialPart& P){return OKForgeAlphaDepthEnabled()&&OKForgeAlphaPartIsMixed(P);}
bool OKForgeAlphaPartIsMixed(const FKKRuntimeMaterialPart& P){
 if(P.ShaderKind!=11)return false;
 TSharedPtr<FJsonObject> Root;const TSharedPtr<FJsonObject>* Mat=nullptr,*Floats=nullptr;double Depth=0;
 return FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Root)&&Root&&Root->TryGetObjectField(TEXT("material"),Mat)&&
  (*Mat)->TryGetObjectField(TEXT("floats"),Floats)&&(*Floats)->TryGetNumberField(TEXT("_OKNativeAlphaDepth"),Depth)&&Depth==1;
}
UMaterialInstanceDynamic* OKCreateForgeAlphaDepthPass(UMaterialInstanceDynamic* Translucent,UMaterialInterface* DepthParent){
 check(IsInGameThread());if(!Translucent||!DepthParent)return nullptr;
 // The same values (the family check included: the depth parent is a copy of the translucent one); its colour is drawn
 // over by the translucent pass at the same depth, so later light / ramp changes there need no copy here.
 auto* M=UMaterialInstanceDynamic::Create(DepthParent,GetTransientPackage());M->CopyParameterOverrides(Translucent);
 OKRegisterForgeAlphaDepthPass(Translucent,M);return M;
}
FString OKForgeAlphaDepthParentName(){return OKRuntimeSharedMaterialParentName(EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent)+TEXT("_Depth");}
UMaterialInterface* OKLoadRuntimeDepthParent(const FString& Root,const FString& ParentName){
 if(Root.IsEmpty()||ParentName.IsEmpty())return nullptr;const FString Name=ParentName;
 UMaterialInterface* Parent=Cast<UMaterialInterface>(StaticLoadObject(UMaterialInterface::StaticClass(),nullptr,*(Root/Name+TEXT(".")+Name),nullptr,LOAD_NoWarn|LOAD_Quiet));
 // A root without it draws main_alpha as before 2026-12-02 (inner layers through outer ones). Said once per root: OK
 // Studio's StudioDisplay31 silently had none until 2026-12-02 (Tools/prepare_face_materials.lua makes it per root).
 if(!Parent){static FCriticalSection Lock;static TSet<FString> Warned;FScopeLock Scope(&Lock);bool Seen=false;Warned.Add(Root+TEXT("|")+Name,&Seen);
  if(!Seen)UE_LOG(LogTemp,Warning,TEXT("OK depth pass: material root %s has no %s, its parts draw without it (Tools/prepare_face_materials.lua)"),*Root,*Name);}
 return Parent;
}
UMaterialInterface* OKLoadForgeAlphaDepthParent(const FString& Root){return OKLoadRuntimeDepthParent(Root,OKForgeAlphaDepthParentName());}
namespace {
 // Translucent material -> its depth pass, rooted while the translucent one lives (nothing else holds the pass until a
 // component takes it); unrooted when an entry is pruned. Raw pointers: nothing to destroy after the UObject system.
 TMap<TWeakObjectPtr<const UMaterialInterface>,UMaterialInterface*>& ForgeAlphaDepthPasses(){static TMap<TWeakObjectPtr<const UMaterialInterface>,UMaterialInterface*> M;return M;}
 // Which of those passes is an eye white's: the two kinds share one registry (so every call site that applies or draws a
 // pass needs no second path) but their switches are separate, or ok.ForgeAlphaDepth 0 would also take the eye whites'
 // away and an on/off comparison of one would measure the other too.
 TSet<TWeakObjectPtr<const UMaterialInterface>>& EyeWhiteDepthPasses(){static TSet<TWeakObjectPtr<const UMaterialInterface>> S;return S;}
 bool IsEyeWhiteDepthPass(const UMaterialInterface* Pass){return Pass&&EyeWhiteDepthPasses().Contains(Pass);}
}
static void OKEyeWhiteDepthLiveSwitch(IConsoleVariable*);
// **Default 0, and that is a measurement, not caution** (2026-12-14): at 1 the pass is made, registered and set as the
// eye parts' overlay (`ok.EyeWhiteDepth 0` moves 12 of them on c07) -- and the picture does not change by one pixel, in
// the face shot or with OK_FORGE_ALPHA_DEPTH_ONLY=1, which draws a part's overlay INSTEAD of the part. So the overlay
// never reaches the depth buffer: these components' proxy does not draw it. Until that is found, 1 costs a dozen
// overlay assignments and buys nothing, so it is off and the default picture is the one measured before it existed.
static int32 OKEyeWhiteDepthStart(){const FString V=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_EYE_WHITE_DEPTH"));return V.IsEmpty()?0:FCString::Atoi(*V);}
static TAutoConsoleVariable<int32> CVarOKEyeWhiteDepth(TEXT("ok.EyeWhiteDepth"),OKEyeWhiteDepthStart(),
 TEXT("1: the eye white also draws in a depth-writing masked pass, as the original's sclera does (ZWrite On), so the iris's recessed rim -- and the opaque black ring its texture carries outside the iris disc -- would be hidden by it. 0 (default): the iris wins the whole overlap by draw priority, as before 2026-12-14. At 1 the pass is made and applied but does not yet reach the depth buffer (measured 0 px), so this is a lever for that work, not a fix. Live for the parts made while it was 1. OK_EYE_WHITE_DEPTH sets the starting value."),
 FConsoleVariableDelegate::CreateStatic(&OKEyeWhiteDepthLiveSwitch));
bool OKEyeWhiteDepthEnabled(){return CVarOKEyeWhiteDepth.GetValueOnAnyThread()!=0;}
UMaterialInstanceDynamic* OKCreateEyeWhiteDepthPass(UMaterialInstanceDynamic* Translucent,UMaterialInterface* DepthParent){
 UMaterialInstanceDynamic* M=OKCreateForgeAlphaDepthPass(Translucent,DepthParent);
 if(M)EyeWhiteDepthPasses().Add(M);
 return M;
}
void OKRegisterForgeAlphaDepthPass(const UMaterialInterface* Translucent,UMaterialInterface* Depth){
 check(IsInGameThread());if(!Translucent||!Depth)return;
 auto& Passes=ForgeAlphaDepthPasses();
 for(auto It=Passes.CreateIterator();It;++It)if(!It.Key().IsValid()){if(It.Value())It.Value()->RemoveFromRoot();It.RemoveCurrent();}
 if(UMaterialInterface** Old=Passes.Find(Translucent);Old&&*Old&&*Old!=Depth)(*Old)->RemoveFromRoot();
 // A deduplicated own graph (KKMaterialDedupe) can stand for two translucent keys: when one is pruned it is unrooted,
 // and the components that took it as overlay (OverlayMaterial is a UPROPERTY) still hold it.
 Depth->AddToRoot();Passes.Add(Translucent,Depth);
}
UMaterialInterface* OKForgeAlphaDepthPassFor(const UMaterialInterface* Translucent){
 if(!Translucent)return nullptr;UMaterialInterface* const* Hit=ForgeAlphaDepthPasses().Find(Translucent);return Hit?*Hit:nullptr;
}
bool OKIsForgeAlphaDepthPass(const UMaterialInterface* Material){
 if(!Material)return false;for(const auto& Pair:ForgeAlphaDepthPasses())if(Pair.Value==Material)return true;return false;
}
UMaterialInterface* OKOverlayToDraw(const UMeshComponent* Comp){
 // A depth pass is drawn only over the translucent material it was made for: the H scene swaps a part's material(0) to
 // its see-through ghost, its occluder glass or a lighting variant (SetMaterial), and the old pass left as overlay drew
 // the part's opaque texels solid where it should have been see-through (2026-12-02, C056 one-on-one: a black block
 // behind her legs). The swap recreates the proxy, so the pass returns with the material. Other overlays are drawn.
 if(!Comp)return nullptr;UMaterialInterface* Overlay=Comp->GetOverlayMaterial();
 if(!Overlay||!OKIsForgeAlphaDepthPass(Overlay))return Overlay;
 const bool Keep=Comp->GetNumMaterials()>0&&OKForgeAlphaDepthPassFor(Comp->GetMaterial(0))==Overlay;
 // A dropped pass says nothing today: a part's overlay silently stops being drawn and the only sign is that nothing
 // changes (2026-12-14, the eye whites' pass -- every count said "attached" while the picture did not move by a pixel).
 // One line per component, Display: a pass exists on at most a handful of parts.
 if(!Keep)UE_LOG(LogTemp,Display,TEXT("OK depth pass dropped on %s: overlay=%s material(0)=%s (the pass was made for another material)"),
  *Comp->GetName(),*Overlay->GetName(),Comp->GetNumMaterials()>0&&Comp->GetMaterial(0)?*Comp->GetMaterial(0)->GetName():TEXT("none"));
 return Keep?Overlay:nullptr;
}
// Every live component drawing a translucent material that has a depth pass: overlay off (0) or back on (1). Same frame,
// same pose: the switch the regression compares across (ok.ForgeAlphaDepth 1 / 0 between two shots).
// bEyeWhite: the eye whites' passes, not main_alpha's (the two switches are separate, see EyeWhiteDepthPasses).
static void OKDepthPassLiveSwitch(bool bEyeWhite,bool On,const TCHAR* Cvar){
 if(!IsInGameThread())return;int32 Count=0;
 for(TObjectIterator<UMeshComponent> It;It;++It){UMeshComponent* Comp=*It;if(!IsValid(Comp)||Comp->GetNumMaterials()==0)continue;
  // Off: every depth pass of this kind goes, also one left on a part whose material was swapped since (H scene ghost / glass).
  if(!On){UMaterialInterface* Overlay=Comp->GetOverlayMaterial();
   if(OKIsForgeAlphaDepthPass(Overlay)&&IsEyeWhiteDepthPass(Overlay)==bEyeWhite){Comp->SetOverlayMaterial(nullptr);++Count;}continue;}
  UMaterialInterface* Depth=OKForgeAlphaDepthPassFor(Comp->GetMaterial(0));
  if(Depth&&IsEyeWhiteDepthPass(Depth)==bEyeWhite&&Comp->GetOverlayMaterial()!=Depth){Comp->SetOverlayMaterial(Depth);++Count;}}
 UE_LOG(LogTemp,Display,TEXT("%s %d: %d part overlays switched"),Cvar,On?1:0,Count);
}
static void OKForgeAlphaDepthLiveSwitch(IConsoleVariable*){OKDepthPassLiveSwitch(false,OKForgeAlphaDepthEnabled(),TEXT("ok.ForgeAlphaDepth"));}
static void OKEyeWhiteDepthLiveSwitch(IConsoleVariable*){OKDepthPassLiveSwitch(true,OKEyeWhiteDepthEnabled(),TEXT("ok.EyeWhiteDepth"));}
void OKApplyForgeAlphaDepthPass(UMeshComponent* Comp,const UMaterialInterface* Material){
 if(!Comp)return;
 if(UMaterialInterface* Pass=OKForgeAlphaDepthPassFor(Material);Pass&&!(IsEyeWhiteDepthPass(Pass)?OKEyeWhiteDepthEnabled():OKForgeAlphaDepthEnabled()))return;
 // **OK_DEPTH_PASS_DEBUG=1 (diagnosis only): the engine's default material as the pass**, so that "is this component's
 // overlay drawn at all?" has an answer that does not depend on the pass's own graph: anything it covers turns grey.
 // Without it, a pass that draws and a pass that is never drawn look the same -- both leave the picture untouched.
 static const bool DebugOverlay=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_DEPTH_PASS_DEBUG"))==TEXT("1");
 if(UMaterialInterface* Depth=DebugOverlay?UMaterial::GetDefaultMaterial(MD_Surface):OKForgeAlphaDepthPassFor(Material)){
  if(DebugOverlay&&!OKForgeAlphaDepthPassFor(Material))return; // only the parts that would have had one
  Comp->SetOverlayMaterial(Depth);
  // Display, not Verbose: "it was attached" is the half that was already visible; what was missing is which component
  // took it, so that it can be matched against OKOverlayToDraw's own line above (2026-12-14).
  UE_LOG(LogTemp,Display,TEXT("OK depth pass on %s (%s) material=%s pass=%s"),*Comp->GetName(),*Comp->GetClass()->GetName(),*Material->GetName(),*Depth->GetName());}
}
