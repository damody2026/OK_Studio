#pragma once
#include "KKRuntimeMaterial.h"
#include "Engine/EngineTypes.h"
class UMaterialInterface;class UMaterialInstanceDynamic;
struct FKKRuntimeShaderUniform {FString Name;int32 CB=0,Offset=0,Dim=0,Type=0,Rows=0;FLinearColor Default=FLinearColor::Black;bool Gamma=false;};
struct FKKRuntimeShaderTexture {FString Name,Default;int32 Index=0,Sampler=0,Dim=2;};
struct FKKRuntimeShaderLayout {TArray<int32> Sizes;TArray<FKKRuntimeShaderUniform> Uniforms;TArray<FKKRuntimeShaderTexture> Textures;};
struct FKKRuntimeMaterialScene {FLinearColor Light=FLinearColor::White,Ambient=FLinearColor(128.f/255.f,128.f/255.f,128.f/255.f,1);FVector3f LightDirectionUnity=FVector3f(0,.6427876f,.7660446f);bool StudioShadowGlobals=true;bool EnableShadows=true;TMap<FName,FLinearColor> Uniforms;
 // Shader globals the host sets (Unity values, as Shader.SetGlobalColor / SetGlobalFloat: OK Studio's scene
 // _ambientshadowG, _LineColorG, _linewidthG); they replace whatever the binding resolved. Empty for cards.
 TMap<FName,FLinearColor> Globals;};
struct FKKRuntimeMaterialBinding {TMap<FName,float> Scalars;TMap<FName,FLinearColor> Vectors;TMap<FName,int32> Textures;};
KKRUNTIMEPOSE_API const FKKRuntimeShaderLayout& OKRuntimeForgeOpaqueLayout();
// Shared authoring recipe, independent of card values. Never compile at runtime.
KKRUNTIMEPOSE_API FString OKRuntimeForgeOpaqueProgram();
KKRUNTIMEPOSE_API bool OKPrepareRuntimeForgeOpaqueBinding(const FKKRuntimeMaterialPart&,
 const FKKRuntimeMaterialScene&,FKKRuntimeMaterialBinding&,FString& Error);
// Requires a cooked common parent with the exact schema and complete parameters.
KKRUNTIMEPOSE_API UMaterialInstanceDynamic* OKCreateRuntimeForgeOpaqueMaterial(
 const FKKRuntimeMaterialPart&,TConstArrayView<UTexture2D*>,UMaterialInterface* Parent,
 const FKKRuntimeMaterialScene&,FString& Error);

// Parent family identity is independent of authored card parameters. ForgeStudioOpaque is ForgeStudio's program
// (Shader Forge/main_item_studio) as a depth-writing masked parent for opaque Studio items: the translucent ForgeStudio
// parent writes no depth, so overlapping items were ordered by distance and showed through each other.
enum class EKKRuntimeMaterialRecipe:uint8 {None=0,ForgeOpaque=1,ForgeAlphaMasked=2,ForgeAlphaTranslucent=3,ForgeItem=4,ForgeHair=5,ForgeHairFront=6,ForgeStudioAlpha=7,ForgeEyeWhite=8,ForgeEye=9,KoikanoEyeWhite=10,KoikanoEye=11,ForgeNose=12,KoikanoSkin=13,ForgeSkin=14,KoikanoNose=15,KoikanoBrow=16,KoikanoClothesOpaque=17,KoikanoClothesColor=18,KoikanoClothesItem=19,KoikanoClothesItemAlpha=20,KoikanoClothesAlphaCull=21,KoikanoClothesAlpha=22,IBLAlpha=23,KoikanoClothesItemTranslucent=24,KoikanoClothesItemAlphaTranslucent=25,IBLDepth=26,KoikanoHairSun0=27,KoikanoHairSun1=28,KoikanoHairSun2=29,KoikanoHairSun3=30,KoikanoHairSun4=31,KoikanoHairSun5=32,KoikanoHairSun6=33,KoikanoHairSun7=34,KoikanoGlasses0=35,KoikanoGlasses1=36,KoikanoGlasses2=37,KoikanoGlasses3=38,KoikanoGlasses4=39,KoikanoGlasses5=40,KoikanoGlasses6=41,KoikanoGlasses7=42,KoikanoGlasses8=43,KoikanoGlasses9=44,KoikanoGlasses10=45,KoikanoGlasses11=46,IBLOpaque=47,KKUSSItem=48,XukmiItem=49,ForgeGlasses=50,ForgeMDK=51,Goo=52,ForgeDither=53,ForgeEmission=54,KKUSS=55,ForgeEyeWhiteLod=56,OilPainting=57,BetterMatcap=58,KoikanoLowAlphaCull=59,KoikanoLowAlpha=60,ForgeStudio=61,ForgeStudioOpaque=62,KKUTS=63,KKUTSItem=64,KKUTSAlpha=65,KKUTSHair=66,KKUTSEye=67,KKUTSEyeWhite=68,KKUSSAlpha=69,KKUSSHair=70,
 // xukmi/EyeWPlus (Vanilla Plus 1.3.1, the version the reference KK loads). In OKRuntimeSharedMaterialRecipes() with
 // parent M_XukmiEyeWhite (baked into the current roots with -MissingOnly); selected for the shader name xukmi/EyeWPlus
 // (OKRuntimeSharedMaterialRecipe). ok-extract still keeps the prefab shader for every xukmi/ switch but MainItemPlus
 // (accessories.rs me_shader_registration_derive), so no card reaches it yet (Docs/ERROR_LOG.md 2026-12-08).
 XukmiEyeWhite=71};
KKRUNTIMEPOSE_API EKKRuntimeMaterialRecipe OKRuntimeSharedMaterialRecipe(const FKKRuntimeMaterialPart&);
// The family to draw a part with when `OKRuntimeSharedMaterialRecipe` knows none, so that a packaged build never drops
// it. **A cooked build has no own-graph path**: before 2026-12-17 a part with no recipe was simply left out
// (KKPreviewRuntimeMaterials.inl), which on a head meant a face missing thirteen of its parts -- black, with the eyes
// and mouth cut out of it. The user's rule is that a character always shows: missing accessories are acceptable,
// a missing face is not. Returns None when the part is better left undrawn than drawn wrong (see the .cpp).
KKRUNTIMEPOSE_API EKKRuntimeMaterialRecipe OKRuntimeSharedMaterialSubstituteRecipe(const FKKRuntimeMaterialPart&);
KKRUNTIMEPOSE_API const FKKRuntimeShaderLayout* OKRuntimeSharedMaterialLayout(EKKRuntimeMaterialRecipe);
KKRUNTIMEPOSE_API FString OKRuntimeSharedMaterialProgram(EKKRuntimeMaterialRecipe);
KKRUNTIMEPOSE_API bool OKPrepareRuntimeSharedMaterialBinding(const FKKRuntimeMaterialPart&,const FKKRuntimeMaterialScene&,FKKRuntimeMaterialBinding&,FString& Error,bool Outline=false);
KKRUNTIMEPOSE_API UMaterialInstanceDynamic* OKCreateRuntimeSharedMaterial(const FKKRuntimeMaterialPart&,TConstArrayView<UTexture2D*>,UMaterialInterface*,const FKKRuntimeMaterialScene&,FString& Error,bool Outline=false);

// Shader Forge/main_alpha is ZWrite On in Unity: a garment's outer layer hides its own inner layer. UE's translucency writes
// no depth, so a part that is not wholly opaque draws its inner layer over the outer one (C056's drape, 2026-12-02). Its
// depth pass: the same program masked on its own alpha, keeping texels at 1 (Unity's 255), drawn as the component's
// overlay material: depth (and colour) for the opaque texels, then the translucent pass draws every texel at that depth.
// So far only the editor's own graph has one (KKForgeAlpha.cpp): no shared parent cuts on the program's alpha
// (M_ForgeAlphaMasked returns alpha 1, and every parent clips on its own __OK_RuntimeMaterialFamily), so the shared
// parents (reader, crowd, street) need a parent of their own first. OK_FORGE_ALPHA_DEPTH=0 / ok.ForgeAlphaDepth 0: off.
// The pass is kept alive, and found again by OKForgeAlphaDepthPassFor, as long as `Translucent` lives.
KKRUNTIMEPOSE_API UMaterialInterface* OKForgeAlphaDepthPassFor(const UMaterialInterface* Translucent);
// Whether `Material` is a registered depth pass (any translucent's).
KKRUNTIMEPOSE_API bool OKIsForgeAlphaDepthPass(const UMaterialInterface* Material);
// The overlay a part's proxy draws: the component's overlay, except a depth pass that is not its material(0)'s (the
// material was swapped since: H scene ghost / occluder glass / lighting variant), which is then left out. Game thread.
KKRUNTIMEPOSE_API UMaterialInterface* OKOverlayToDraw(const class UMeshComponent* Comp);
KKRUNTIMEPOSE_API void OKRegisterForgeAlphaDepthPass(const UMaterialInterface* Translucent,UMaterialInterface* Depth);
// A component drawing `Material` (slot 0) gets its depth pass as overlay material, when it has one.
KKRUNTIMEPOSE_API void OKApplyForgeAlphaDepthPass(class UMeshComponent*,const UMaterialInterface* Material);
KKRUNTIMEPOSE_API bool OKForgeAlphaDepthEnabled();
// The shared parents' depth pass: M_ForgeAlphaTranslucent_Depth beside a root's parents (Tools/GpuPoseAudit
// PrepareAlphaDepthMaterial.cpp, generated by Tools/prepare_face_materials.lua). Null for a root without it.
// Whether a main_alpha part gets the depth pass: it has both opaque and see-through texels where its UVs sample (the
// extractor's _OKNativeAlphaDepth, session.rs). A wholly opaque part is masked already, a wholly see-through one stays
// translucent only; both are left as they were. False also when the pass is off (OKForgeAlphaDepthEnabled).
KKRUNTIMEPOSE_API bool OKForgeAlphaWantsDepthPass(const FKKRuntimeMaterialPart&);
// The same mixed verdict without the reader's switch (main_alpha whose sampled texels are both 255 and < 255).
KKRUNTIMEPOSE_API bool OKForgeAlphaPartIsMixed(const FKKRuntimeMaterialPart&);
// The depth pass instance for a translucent shared instance (the depth parent with its values), registered for it.
KKRUNTIMEPOSE_API UMaterialInstanceDynamic* OKCreateForgeAlphaDepthPass(UMaterialInstanceDynamic* Translucent,UMaterialInterface* DepthParent);
KKRUNTIMEPOSE_API FString OKForgeAlphaDepthParentName();
KKRUNTIMEPOSE_API UMaterialInterface* OKLoadForgeAlphaDepthParent(const FString& Root);
// <ParentName>_Depth beside a root's parents, whatever the family (PrepareAlphaDepthMaterial's -SourceName). Null, with
// one warning per root and name, where the root has none: that root draws as it did before the pass existed.
KKRUNTIMEPOSE_API UMaterialInterface* OKLoadRuntimeDepthParent(const FString& Root,const FString& ParentName);

// **The eye white's depth pass** (ok.EyeWhiteDepth, OK_EYE_WHITE_DEPTH sets the starting value; live, as
// ok.ForgeAlphaDepth is). **Off by default and not yet a fix**: at 1 the pass is made and applied, and the picture does
// not move (the overlay never reaches the depth buffer) -- see the cvar in KKRuntimeSharedMaterial.cpp. The sclera and the iris are both translucent, so neither writes main depth and no per-pixel
// depth test between them can happen (KKPreviewActor.cpp:6276): the iris wins the whole overlap by draw priority. The
// original's sclera writes depth (`_AlphaOptionZWrite` 1) and its iris, recessed about 0.8 mm at the rim, fails the test
// outside the white's opening -- which is what hides the opaque black ring the iris texture carries outside its disc
// (c07's black crescent, Docs/KK_CARD_COMPAT_DECISION_PACK_20261212.md 四之三). A depth-only pass beside the eye white's
// parent restores that, and it is a pass, not a blend mode: making the sclera opaque let the bangs cover the eyes.
KKRUNTIMEPOSE_API bool OKEyeWhiteDepthEnabled();
// The eye white's depth pass instance (the <parent>_Depth with the white's values), registered for `Translucent` and
// marked as an eye white's, so ok.EyeWhiteDepth switches it and ok.ForgeAlphaDepth leaves it alone.
KKRUNTIMEPOSE_API UMaterialInstanceDynamic* OKCreateEyeWhiteDepthPass(UMaterialInstanceDynamic* Translucent,UMaterialInterface* DepthParent);

KKRUNTIMEPOSE_API TConstArrayView<EKKRuntimeMaterialRecipe> OKRuntimeSharedMaterialRecipes();
KKRUNTIMEPOSE_API FString OKRuntimeSharedMaterialParentName(EKKRuntimeMaterialRecipe);
// The recipe whose parent stands in when a material root was baked before this recipe existed (ForgeStudioOpaque →
// ForgeStudio, same program and layout); None for a recipe every root has. Loaders that require every parent should
// accept the stand-in instead of failing on an older root.
KKRUNTIMEPOSE_API EKKRuntimeMaterialRecipe OKRuntimeSharedMaterialFallback(EKKRuntimeMaterialRecipe);
// Root/<parent>, or the fallback recipe's parent when the root lacks it; null when neither is there.
KKRUNTIMEPOSE_API UMaterialInterface* OKLoadRuntimeSharedMaterialParent(const FString& Root,EKKRuntimeMaterialRecipe,bool Outline=false);
// Asks for every shared parent of `Root` in the background and keeps them loaded, so the first card does not pay the
// synchronous `LoadObject` of each one on the game thread (measured with OK_LOAD_PROFILE: the reader's first card
// spent ~164 ms in cooked_role parent_load_ms, later cards ~1 ms). Call it once, on the game thread, as early as
// there is a root; it does nothing on a second call for the same root, with no root, or with OK_NO_MATERIAL_PRELOAD=1.
// These are engine assets, not card data: nothing an open reads or produces changes.
// A cooked game first opens Library, the shader library holding the parents' shaders (RuntimeMaterialBake, cooked by
// Tools/rebuild_street_social_patch.lua): parents loaded before it is open keep the default material for good.
KKRUNTIMEPOSE_API void OKPreloadRuntimeSharedMaterialParents(const FString& Root,const FString& Library);
// Opens the cooked parents' shader library once per process (later calls return the first result); true in the
// editor, whose parents compile their own shaders.
KKRUNTIMEPOSE_API bool OKOpenRuntimeMaterialShaderLibrary(const FString& Library);
// The face pressed flat along the view (Wuthering Waves' toon faces; Tools/GpuPoseAudit PrepareFlatFaceMaterial.cpp):
// a parent's <Name>_Flat variant beside it (null when the root has none, or ok.FaceFlatten was 0 when the scene started:
// then the head draws with the plain parent). The head parts (Role "head") draw with it. Live (the card reader, whose
// slider turns it on at any time): the _Flat parent whatever the strength was (at 0 it does not move anything).
KKRUNTIMEPOSE_API UMaterialInterface* OKRuntimeFlatFaceParent(UMaterialInterface* Parent,bool bLive=false);
// ok.FaceFlatten (0 off .. 0.9 the most; -FaceFlatten= on the command line): how far the face is pressed.
KKRUNTIMEPOSE_API float OKFaceFlattenStrength();
// Per character, every frame: the head (world cm) and the player camera give the plane the face is pressed to (only
// the part in front of the head moves). OKFaceFlattenChanged is true when it moved enough to show (0.5 cm, ~0.5
// degrees, or the strength): only then are the character's head instances given it (OKApplyFaceFlatten), so a still
// scene sets no material parameters.
struct FKKFaceFlattenState{FVector Pivot=FVector(NAN);FVector Dir=FVector::ZeroVector;float Strength=-1;};
KKRUNTIMEPOSE_API bool OKFaceFlattenChanged(FKKFaceFlattenState& State,const FVector& Head,const FVector& Camera);
KKRUNTIMEPOSE_API void OKApplyFaceFlatten(UMaterialInstanceDynamic* Material,const FKKFaceFlattenState& State);

KKRUNTIMEPOSE_API bool OKRuntimeSharedMaterialTranslucent(EKKRuntimeMaterialRecipe);
// The eye recipes the crowd/street draw order singles out (OKCrowdRuntimeScene: the eyeball's white just before the
// iris). One list, not one per caller; KKRuntimeXukmiEyeWhite.spec.cpp checks it against every catalogued parent name.
KKRUNTIMEPOSE_API bool OKRuntimeSharedMaterialIsEyeWhite(EKKRuntimeMaterialRecipe);
KKRUNTIMEPOSE_API bool OKRuntimeSharedMaterialIsIris(EKKRuntimeMaterialRecipe);
KKRUNTIMEPOSE_API bool OKRuntimeSharedMaterialTwoSided(EKKRuntimeMaterialRecipe);
// Additional installed shader families construct their own native varyings.
KKRUNTIMEPOSE_API FString OKRuntimeSharedMaterialVaryings(EKKRuntimeMaterialRecipe);
// Installed Koikano forward vertex programs supply the L2 probe term as an
// interpolated varying; it must be evaluated before rasterization.
KKRUNTIMEPOSE_API bool OKRuntimeSharedMaterialUsesVertexAmbient(EKKRuntimeMaterialRecipe);
class UMaterial;class UMaterialExpression;
KKRUNTIMEPOSE_API UMaterialExpression* OKMakeRuntimeVertexAmbient(UMaterial*,const FKKRuntimeMaterialScene&);
// Standard indirect diffuse: native vertex L2 plus pixel normal L0/L1.
KKRUNTIMEPOSE_API UMaterialExpression* OKMakeRuntimeProbeAmbient(UMaterial*);
// Unity draws the transparent queue in order and a ZWrite-on translucent shader writes depth, so a later part is depth
// rejected where an earlier, nearer one drew (a moon billboard drawn first hides the sky dome behind its whole quad).
// UE translucency writes no depth. This wraps a translucent graph's opacity in that test: each part carries its Unity
// draw rank in custom primitive data OKUnityDrawRankIndex (1..255; 0, the default, is no test), the depth-writing
// parts also render custom depth with their rank as stencil (the material allows translucent custom depth writes),
// and a pixel is dropped where the custom depth there is nearer and its stencil rank earlier than the part's own.
// Indices OKUnityDrawRankIndex+1..+3 hold the camera the ranks were made for: other views (scene captures) test nothing.
// Editor only (graph authoring); the host ranks the parts (OKSceneActor). Needs r.CustomDepth 3 (stencil).
constexpr int32 OKUnityDrawRankIndex=0;
KKRUNTIMEPOSE_API void OKAddUnityTranslucentDepthTest(UMaterial*);

// Shader Forge/main_alpha's Outline pass is Cull Front, and its fragment keeps a back face only where 1-_outline >= .5:
// a material with _outline 1 draws no outline at all (its shell would otherwise stand in front of a double-layer
// garment's surface, C059's panties drawn black, 2026-12-02). OK_ALPHA_OUTLINE_CLIP=0 keeps the outline.
KKRUNTIMEPOSE_API bool OKForgeAlphaOutlineClipped(float Outline);

KKRUNTIMEPOSE_API EBlendMode OKRuntimeSharedMaterialBlendMode(EKKRuntimeMaterialRecipe);

KKRUNTIMEPOSE_API const FKKRuntimeShaderLayout* OKRuntimeOutlineLayout(EKKRuntimeMaterialRecipe);
KKRUNTIMEPOSE_API FString OKRuntimeOutlineProgram(EKKRuntimeMaterialRecipe);
// The installed outline pass's vertex program (Tools/generate_runtime_outlines.lua) and its own constant layout.
KKRUNTIMEPOSE_API const FKKRuntimeShaderLayout* OKRuntimeOutlineVertexLayout(EKKRuntimeMaterialRecipe);
KKRUNTIMEPOSE_API FString OKRuntimeOutlineVertexProgram(EKKRuntimeMaterialRecipe);
// 1 when outlines use the earlier approximate width (ok.OutlineApprox / OK_OUTLINE_APPROX), else 0.
KKRUNTIMEPOSE_API float OKRuntimeOutlineApprox();
// Own-graph outline materials (OK_SHARED_PARENTS=0, OK Studio items and maps): the installed outline vertex program of
// the part's family as the graph's world position offset, the part's resolved values (OKPrepareRuntimeSharedMaterialBinding)
// written into the program, as the shared outline parents extrude. Texture(property) gives the part's texture (null: the
// property's default). Editor only (graph authoring); null with Error when the family has no installed vertex program
// or the program reads something an own graph cannot supply.
class UMaterial;class UMaterialExpression;class UTexture;
KKRUNTIMEPOSE_API UMaterialExpression* OKMakeRuntimeOutlineVertexOffset(UMaterial*,const FKKRuntimeMaterialPart&,const FKKRuntimeMaterialScene&,
 TFunctionRef<UTexture*(const FString&)> Texture,FString& Error);
