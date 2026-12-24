#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "KKRustExtract.h"
#include "KKFaceAnimation.h"
#include "KKSpeech.h"
#include "KKAnimationReadyClock.h"
#include "KKGpuStream.h"
#include "KKRuntimeSharedMaterial.h"
#include "RenderCommandFence.h"
#include "ProceduralMeshComponent.h"
#include "Containers/Ticker.h"
#include "Templates/PimplPtr.h"
class FOkAnimPlayer;

#include "KKLitSync.h"
#include "KKPreviewActor.generated.h"

class UProceduralMeshComponent;
class USkeletalMeshComponent;
class UPoseableMeshComponent;
class UPrimitiveComponent;
class USkeleton;
class UTexture;
class UTexture2D;
class UAnimSequence;
class ACameraActor;
class UCameraComponent;
class USceneCaptureComponent2D;
class UTextureRenderTarget2D;
class UMaterialInstanceDynamic;
struct FKKPrivateGpuDisplay;

// 攻略 R2 (one-on-one framing): who moved the studio camera. A function that places it opens a station with
// KK_CAM_WRITER(); stations nest, so a move prints the whole chain of file:line. The camera's own transform watch
// (ok.CamWriters 1) prints every move, tagged or not ("untagged" plus raw return addresses), so a path nobody named
// still shows up. Off by default; only prints, changes nothing.
struct KKUNITYBUNDLE_API FKKCamWriterScope
{
	FKKCamWriterScope(const TCHAR* File, int32 Line);
	~FKKCamWriterScope();
	static FString Chain();
};
#define KK_CAM_WRITER() FKKCamWriterScope PREPROCESSOR_JOIN(KKCamWriter_, __LINE__)(TEXT(__FILE__), __LINE__)

USTRUCT()
struct FKKPreviewMaterialSlot
{
 GENERATED_BODY()
 UPROPERTY() TObjectPtr<class UMeshComponent> Component;
 UPROPERTY() TObjectPtr<UMaterialInterface> FinalMaterial;
 UPROPERTY() TObjectPtr<UMaterialInterface> PreviewMaterial;
 int32 Slot=0;
};

UENUM()
enum class EOKMaterialOverrideKind : uint8
{
 Scalar,  // float uniform (Dim 1)
 Vector,  // float4 written as given (UV transforms, _ST)
 Color,   // Unity Color property, sRGB-authored like the card: RGB goes to linear, alpha stays
 Texture  // texture property (PNG bytes: OKCreateRuntimeTextureFromPng; pattern masks are linear, SRGB=false)
};

/** One material parameter set on matching parts (AKKPreviewActor::SetMaterialOverrides). Parameter names are the
 *  Unity shader property names (_Color, _PatternMask1, _Patternuv1 ...). Empty Role/SourceProperty/Material and
 *  Slot INDEX_NONE match any part. */
USTRUCT()
struct FOKMaterialOverride
{
 GENERATED_BODY()
 UPROPERTY() FString Role;            // FKKLoadedPart::Role ("body", "head", "accessory", ...)
 UPROPERTY() FString SourceProperty;  // the card slot an accessory came from (session part source_property)
 UPROPERTY() int32 Slot = INDEX_NONE; // session part index
 UPROPERTY() FString Material;        // source material name
 UPROPERTY() FName Parameter;
 UPROPERTY() EOKMaterialOverrideKind Kind = EOKMaterialOverrideKind::Scalar;
 UPROPERTY() float Scalar = 0.f;
 UPROPERTY() FLinearColor Vector = FLinearColor::White;
 UPROPERTY() TObjectPtr<UTexture> Texture;
 // The same image as a linear (non-sRGB) texture, used where the material's own texture is linear (its sampler reads
 // linear); empty: Texture everywhere.
 UPROPERTY() TObjectPtr<UTexture> TextureLinear;
};

/** A parameter value as it was before an override wrote it, restored when the override goes away. */
USTRUCT()
struct FOKMaterialOverrideOriginal
{
 GENERATED_BODY()
 UPROPERTY() TObjectPtr<UMaterialInstanceDynamic> Material;
 FName Parameter;
 EOKMaterialOverrideKind Kind = EOKMaterialOverrideKind::Scalar;
 float Scalar = 0.f;
 FLinearColor Vector;
 UPROPERTY() TObjectPtr<UTexture> Texture;
};

USTRUCT()
struct FKKLoadedPart
{
	GENERATED_BODY()

	UPROPERTY()
	FString Role;

	UPROPERTY()
	TObjectPtr<UProceduralMeshComponent> Comp;

	TArray<FVector> BaseVertices;
	TArray<FVector> BaseNormals;
	TArray<int32> Triangles;
	TArray<FVector2D> UVs;
	TArray<FVector2D> UV4;
	TArray<FVector2D> UV2;
	TArray<FVector2D> UV3;
	// Immutable loaded eye coordinates; live gaze changes only shader rows.
	TArray<FVector2D> GpuEyeUV[3];
	UPROPERTY()
	TObjectPtr<UMaterialInstanceDynamic> GpuEyeMaterial;
	bool bNativeFaceDraw=false;
	TArray<FColor> Colors;
	FLinearColor OverColor = FLinearColor::White;
	FLinearColor ShadowColor = FLinearColor(0.628f, 0.628f, 0.628f, 1.f);
	FLinearColor LineColor = FLinearColor::Black;
	float ShadowExtend = 1.f;
	float NormalDetailScale = 0.f;
	int32 ShaderKind = 0;
	FString TexturePath;

	UPROPERTY()
	FString Blend;

	UPROPERTY()
	bool bUnlit = false;
	FName RigidFollowBone;

	// True for cf_O_face: its normals are replaced by a sphere-normal proxy
	// (StudioEditor FaceSphereNormalProxy) so lit shading stays smooth.
	bool bFaceSphereNormals = false;

	// Non-zero for the sclera/iris layers. They sit at nearly the same depth, so
	// they are drawn as sorted translucency (StudioEditor eye render queues) to
	// stop z-fighting; sclera=1 draws before iris=2.
	int32 EyeSort = 0;

	UPROPERTY()
	TObjectPtr<UTexture2D> Texture;

	UPROPERTY()
	TObjectPtr<UTexture2D> Overtex;

	UPROPERTY()
	TObjectPtr<UTexture2D> Overtex2;

	UPROPERTY()
	TObjectPtr<UMaterialInterface> SurfaceMat;

	UPROPERTY()
	TObjectPtr<UMaterialInterface> OverMat;

	int32 SessionIndex = INDEX_NONE;
	FName AttachSocket;
	bool bSlotAttached = false;
	bool bRuntimeAccessory = false;
	// The accessory's extra outline/overlay sections share the source vertices.
	TArray<TArray<FVector>> RuntimeSectionOffsets;
	TArray<TArray<FVector>> RuntimeSectionNormals;
	TArray<FVector> RuntimeRestNormals;
    TArray<FQuat> RuntimeSourceNormalMotion;
    TArray<uint8> RuntimeNormalMotionUses;
    bool bRuntimeNormalMotionReusable=false;
    bool bRuntimeSourceNormalMotionPrepared=false;
	// Compact draw vertex -> canonical source vertex; empty means identity.
	TArray<TArray<int32>> RuntimeDrawVertices;
	TArray<FVector4f> RuntimeSourceTangents;
	// Last uploaded native streams for large non-morph renderers.
	TArray<float> RuntimeSourceGeometry;
	// The session's streams copied for a deferred stream frame (ok.Anim.PairSplitDisplay) when the snapshot above is off.
	TArray<float> RuntimeDeferredGeometry;
    // Authored rest normals are immutable for this loaded part. Built with the
    // exact legacy GetSafeNormal formula whenever RuntimeRestNormals is assigned.
    TArray<FVector> RuntimeUnitRestNormals;
    bool bNativeDisplayPrepared=false;
    TSharedPtr<FKKPrivateGpuDisplay> PrivateGpuDisplay;
    // The display last given up for a passing reason (its proxy not ready): its captured source, draw and bounds reused by
    // the next capture of the same source revision.
    TSharedPtr<FKKPrivateGpuDisplay> PrivateGpuSpare;
    uint64 PrivateGpuRejectedEpoch=0;
    uint64 PrivateGpuRejectedRevision=0;
    // Passing rejections in a row (proxy not ready): past a second's worth the part stays on the CPU (see Restore).
    int32 PrivateGpuTransientRejects=0;
};

// **一根刚性跟随骨该走哪一条路**（2026-12-11 抽出来，门才断言得了它）。
// 2026-12-11 之前：`BodySkel` 里没有、而 Rust 的私有 rig 答得出来的那根骨，
// 走的是 `Unavailable` ⇒ 挂到别的饰品骨上的刚性子画面上停在原处。
enum class EOKRigidFollowRoute : uint8
{
	Skeleton,     // 共用骨架里有这根骨 ⇒ 走 `BodySkel->GetSocketTransform`
	Session,      // 只有 Rust 的私有 rig 答得出来 ⇒ 走 `Session.BoneWorldMatrix`
	Unavailable,  // 两边都答不出来 ⇒ 保留那条点名骨头的警报
};

inline EOKRigidFollowRoute OKRigidFollowRoute(bool bInBodySkeleton, bool bSessionCanAnswer)
{
	if (bInBodySkeleton) { return EOKRigidFollowRoute::Skeleton; }
	return bSessionCanAnswer ? EOKRigidFollowRoute::Session : EOKRigidFollowRoute::Unavailable;
}

UCLASS()
class KKUNITYBUNDLE_API AKKPreviewActor : public AActor
{
	GENERATED_BODY()

public:
    /** Between scene loads with source jobs stopped: drop decoded CPU image/source caches, retaining live actor data. */
    static void ReleaseSceneCaches();
	AKKPreviewActor();

	UFUNCTION(BlueprintCallable, Category = "OpenKoikatsu")
	bool LoadConvertedPreview(FString& OutError);

	UFUNCTION(BlueprintCallable, Category = "OpenKoikatsu")
	bool LoadDirectory(const FString& Dir, FString& OutError);

	UFUNCTION(BlueprintCallable, Category = "OpenKoikatsu")
	void ApplyShapes(const TArray<float>& Face, const TArray<float>& Body);

	void MarkShapeDirty(const TArray<float>& Face, const TArray<float>& Body);
	void SetPoseMode(int32 Mode);
	bool SetGameAnimation(const FString& ClipName, bool bPublishFrame = true, const FString& NativeMakerRoot = FString());
	bool PreparePlaybackMaterials(bool Wait=true);
 static bool PreparePreviewMaterialParents(bool Save=false);
 // Loads the preview parents and starts their shader maps (a reader calls it while idle, so the first card's
 // progressive materials do not wait ~0.4 s for them). True once all three are ready.
 static bool PrewarmPreviewMaterialParents(UWorld* World);
 bool BeginProgressiveMaterials();
 bool TickProgressiveMaterials();
 // Her clothes changed on this model (wardrobe.rs): a donor's parts built a few milliseconds at a time beside what she
 // wears (Continue: 1 ready, 0 later, -1 failed and cancelled), then traded in one step. Nothing else about her changes.
 bool BeginWardrobeStage(FOkSession& Donor,FString& Error);
 int32 ContinueWardrobeStage(FString& Error,double Budget);
 bool CommitWardrobeStage(FString& Error);
 void CancelWardrobeStage();
 bool IsWardrobeStaging() const {return WardrobeStage.IsValid()&&!bLooksPlain;}	// (what is only noted gives way)
 // A face or body setting without the model loaded again (Docs/READER_LIVE_EDIT.md): `Now` is her changed parts alone
 // (FOkSession::OpenLooks, LookChanges). Their materials are built as a load builds them, beside her and a few
 // milliseconds a frame; what differs goes into the materials she is drawn with. 1 done, 0 later, -1 she has to be loaded.
 bool BeginLooks(TSharedPtr<FOkSession,ESPMode::ThreadSafe> Now,const TArray<int32>& Indices,FString& Error);
 int32 ContinueLooks(FString& Error,double Budget);
 // The same for another head: `Now` is her new head alone (FOkSession::HeadKeep). Its parts are built beside her and take the
 // place of hers; her body, hair and clothes stay. ContinueLooks goes on with it.
 bool BeginHead(TSharedPtr<FOkSession,ESPMode::ThreadSafe> Now,FString& Error);
 void CancelLooks();
 // Her session keeps every garment state (FOkSession::AllClothesStates): SetClothingPartsHidden shows the one asked for.
 bool bAllClothesStates=false;
 bool SetClothingHidden(bool Hidden);
 bool bClothingHidden=false;
 // Take off or put back single clothing kinds (ChaFileClothes 0..8, state 3 = off) by visibility alone, without a
 // reload: the one-on-one scene undresses her this way while the pair plays. Any kind off shows her whole body.
 void SetClothingPartsHidden(const uint8 States[9]);
 // The clothing kind (0..8) a session part role is, or INDEX_NONE.
 static int32 ClothingKindOfRole(const FString& Role);
 bool HasClothingKind(int32 Kind) const;
 uint8 DisplayClothesStates[9]={};
 /** Item colour overrides (sRGB, Unity _Color.._Color4 of item_draw materials), set before LoadSession; alpha < 0: keep the model colour. */
 TArray<FLinearColor> ItemColorOverrides;
 /** Item shadow colour override (sRGB; the item_draw materials' _ShadowColor, Studio's item shadow colour), set before LoadSession; alpha < 0: keep the model's. */
 FLinearColor ItemShadowColorOverride=FLinearColor(1.f,1.f,1.f,-1.f);
 /** Item outline colour override (sRGB; the item_draw outline's _LineColor, Studio's item line colour), set before LoadSession; alpha < 0: keep the model's. */
 FLinearColor ItemLineColorOverride=FLinearColor(1.f,1.f,1.f,-1.f);
 /** Studio item alpha (< 1: the item_draw parts blend with this opacity), set before LoadSession. */
 float ItemAlpha=1.f;
 /** false: no outline shell on any part (a Studio item made without outline, ItemComponent.defLineWidth 0). */
 bool bItemOutline=true;
 /** false (set before LoadSession): every part gets its own material graph instead of a shared parent instance
  *  (OK Studio maps: their lightmaps and emission live in those graphs). */
 bool bUseSharedParents=true;
 /** An OK Studio item (set before LoadSession): its shared parent instances (the game's own item program) shade with
  *  the toon shadow and its _ShadowColor, as Studio does, whatever the character display-shadow setting. */
 bool bStudioItemShading=false;
    /** Native map material environment; independent of Gallery world/camera ownership. */
    bool bSourceMapShading=false;
 /** Shared parent root this actor's instances come from instead of the default one (set before LoadSession; empty: the
  *  command line / manifest / editor default). OK Studio items use a root that also has M_ForgeStudioOpaque. */
 FString SharedMaterialRootOverride;
 /** Shader globals of the OK Studio scene (Unity values, as Studio's Shader.SetGlobal: _ambientshadowG, _LineColorG,
  *  _linewidthG), set before LoadSession; they go to this actor's shared parent instances. */
 TMap<FName,FLinearColor> StudioShaderGlobals;
 /** A toon ramp the host chooses instead of the character display ramp (OK Studio's scene ramp, Studio's global
  *  _RampG); set before LoadSession, kept across reloads. The texture must stay alive (OKLoadRenderRamp roots it). */
 UTexture2D* RampOverride=nullptr;
 /** Material parameter overrides for this actor's parts (replaces the whole list; empty clears and restores the
  *  original values). They are written at once to each matching part's own MID — materials are shared between parts
  *  (KKMaterialDedupe), so an override never edits a graph — and again after every rebuild and when a progressive
  *  stand-in gives way to its final material. Returns the number of parameter writes; OutUnapplied lists overrides no
  *  part material has a parameter for. In the editor a part's graph exposes an overridden uniform as a parameter only
  *  when the override is known at build time (pattern slots, Forge item colours): set those before LoadSession, or
  *  reload the actor when OutUnapplied is not empty. Cooked shared materials have every uniform as a parameter. */
 int32 SetMaterialOverrides(const TArray<FOKMaterialOverride>& Overrides, TArray<FString>* OutUnapplied = nullptr);
 int32 ApplyMaterialOverrides(TArray<FString>* OutUnapplied = nullptr);
 /** Her areolae and nipples changed by her pregnancies (OK pregnancy, after AL_Pregnancy): the body skin's _nipsize
  *  moved Amount (0..1) of the way to SizeTo and its nipple colour (_overcolor1) to ColorTo, from the values it was
  *  built with (kept the first time). Returns the materials written. */
 int32 SetNippleChange(float Amount, float SizeTo, const FLinearColor& ColorTo);
	// Live body edits (KKPreviewLiveBody.cpp, Docs/READER_LIVE_EDIT_BODY.md). SetLiveBody: a body.* property key and value
	// shown on her as she stands; -1 when it cannot be (the caller writes the card and opens it as before), 0 when this card
	// shows no difference, bit 2 when her bones moved (mark her shape dirty). PrepareLiveBody ahead of the first drag.
	bool PrepareLiveBody();
	int32 SetLiveBody(const FString& Key,float Value);
	// Another kind of the body page (detail, tan, nipples, under-hair, body paint, a paint's position preset), as PickLiveFace
	// takes the face's: Done is called before this returns when the kind has been read already. Item "=": the card's own row.
	bool PickLiveBody(const FString& Root,const FString& Opened,const FString& Cache,const FString& Target,const FString& Item,TFunction<void(AKKPreviewActor&,bool)> Done);
	bool LiveBodyValue(const FString& Key,float& Value) const;	// what a live key stands at (a preset moved four)
	bool LiveBodyKindsReading() const;
	bool LiveBodyFailed() const;
	int32 MaterialsStillQueued() const {return PendingPreviewMaterials.Num();}	// slots that show a stand-in
	void TakeLiveBodyKinds();
	bool WearLiveBodyKind(void* Kind,uint32 AskedFrame,double AskedAt);
	void StartLiveBodyOvers();
	bool ShowLiveBodyOvers(struct FOKLiveBodyOvers& Overs);
	void TickLiveBody();
	void StartLiveBody();
	void ShowLiveBodyValues();
	bool ShowLiveBodyTexture(int32 Which,struct FOKLiveBodyDraw& Draw);
	void ForLiveBodyMaterials(TFunctionRef<void(class UMaterialInstanceDynamic*,int32)> Visit,bool bHead=false);
	bool ReadLiveBody(struct FOKLiveBodyRead& Out);	// tests
	TSharedPtr<struct FOKLiveBody> LiveBody;
	// Her hair's colours (KKPreviewLiveHair.cpp): any hair.parts.<slot>.<colour>.<channel>, shown at once where the material has
	// them, a few frames later where a texture does. False, and nothing changed: only an open shows these on this hair.
	bool SetLiveHair(const TArray<TPair<FString,float>>& Edits);
	// A number or colour of her Material Editor page (KKPreviewLiveMaterial.cpp): in how many of her materials it is now; 0: none
	// uses it; -1: only an open says how it looks.
	int32 SetLiveMaterial(const FString& Material,const FString& Property,const FLinearColor& Value,bool bColor);
	// Tests (ok.MaterialEdit look): what each material that is drawn has of a colour, and what the open read for its part.
	int32 LogMaterialLook(const FString& Property);
	// KKPreviewPlainLooks.cpp. What her materials hold with none of the card's Material Editor rows of hers: her looks opened
	// without them are staged as an edit's are, but noted instead of put on (ContinueLooks). Then a reset, or a picture cleared, is
	// that value put back (as SetLiveMaterial answers). SetLiveRenderer: Mode as Material Editor's renderer property.
	bool BeginPlainLooks(TSharedPtr<FOkSession,ESPMode::ThreadSafe> Now,const TArray<int32>& Indices,FString& Error);
	void NotePlainAsShown();
	void ForgetPlainLooks();
	bool HasPlainLooks() const {return !PlainLooks.IsEmpty();}
	bool IsNotingPlain() const {return bLooksPlain;}
	int32 ResetLiveMaterial(const FString& Material,const FString& Property);
	/** A picture picked for a material of her face or body, on her as soon as it is decoded; true: it is being put on. */
	bool SetLivePicture(const FString& Material,const FString& Property,const FString& File);
	void ForgetLivePicture(const FString& Material,const FString& Property){LivePictures.Remove(LivePictureKey(Material,Property));}
	int32 SetLiveRenderer(const FString& Renderer,int32 Mode,int32 Value);
private:
	struct FPlainLook{TMap<FName,FLinearColor> Vectors;TMap<FName,float> Scalars;TMap<FName,TWeakObjectPtr<UTexture>> Pictures;TWeakObjectPtr<UMaterialInterface> Parent;};
	TMap<TWeakObjectPtr<UMaterialInstanceDynamic>,FPlainLook> PlainLooks;
	UPROPERTY() TArray<TObjectPtr<UTexture>> PlainPictures;
	bool bLooksPlain=false;
	void NotePlain(UMaterialInstanceDynamic* Hers,const UMaterialInstanceDynamic* From,TFunctionRef<bool(const FName&)> Not);
	TSet<int32> PutAwayParts,TurnedParts,BuiltTurned;TSet<TWeakObjectPtr<UPrimitiveComponent>> PutAwayComponents;
	void PutAway(int32 Part,bool bAway);
	void KeepPutAway();
	bool TurnNormals(int32 Part,const FOkSession* Now,int32 At);
	void ReadRendererModes(const FOkSession* Now,int32 Part,int32 At);
public:
	struct FLivePicture{FString File;FDateTime Written;uint32 Serial=0;TWeakObjectPtr<UTexture2D> Shown;};
	TMap<FString,FLivePicture> LivePictures;uint32 LivePictureSerial=0;
	static FString LivePictureKey(const FString& Material,const FString& Property){return (Material+TEXT("/")+(Property.StartsWith(TEXT("_"))?Property.Mid(1):Property)).ToLower();}
	int32 PutLivePicture(const FString& Material,UTexture2D* Picture);
	TMap<TPair<TWeakObjectPtr<UMaterialInstanceDynamic>,FName>,uint8> LiveMaterialHeld;	// how each keeps its value; found out anew after her looks were taken
	bool LiveHairFailed() const;
	void TickLiveHair();
	TSharedPtr<struct FOKLiveHair> LiveHair;
	// Every material her wanted session parts are drawn with, or will be once their shaders are there; each once.
	void ForPartMaterials(TFunctionRef<bool(int32)> Wanted,TFunctionRef<void(class UMaterialInstanceDynamic*,int32)> Visit);
 TMap<TWeakObjectPtr<UMaterialInstanceDynamic>, TPair<float, FLinearColor>> NippleBase;
 /** Parameter names the overrides name for one part (the editor graphs expose these as parameters). */
 TSet<FString> MaterialOverrideNames(int32 SessionIndex, const FString& PartRole, const FString& Material, const FString& SourceProperty) const;
 UPROPERTY() TArray<FOKMaterialOverride> MaterialOverrides;
 UPROPERTY() TArray<FOKMaterialOverrideOriginal> MaterialOverrideOriginals;
 /** Studio FK (bone -> Unity local Euler degrees; empty clears) and re-poses the character. */
 bool SetUserFk(const TArray<FString>& Bones, const TArray<FVector>& UnityEuler);
 bool SetUserBonePosScale(const TArray<FString>& Bones, const TArray<FVector>& UnityPos, const TArray<FVector>& UnityScale, const TArray<uint8>& Flags);
 bool SetRendererMorphOverrides(const TArray<FString>& Renderers, const TArray<int32>& MorphIndices, const TArray<FName>& MorphNames, const TArray<float>& Percents);
 /** Studio IK targets (effector index, skeleton-space Unity metres; empty clears) and re-poses the character. */
 bool SetStudioIk(const TArray<int32>& Effectors, const TArray<FVector>& UnityPositions, FString& OutError, const TArray<FQuat>& UnityRotations = {}, const TArray<uint8>& UseRotations = {});
 bool bStudioIkReady=false;
 /** Unity skeleton space (metres) <-> this actor's local space (cm), as the skeleton converter maps positions. */
 static FVector UnityToActorLocal(const FVector& U) { return FVector(-U.X, U.Z, U.Y) * 100.0; }
 static FVector ActorLocalToUnity(const FVector& L) { return FVector(-L.X, L.Z, L.Y) / 100.0; }
 bool bUserPoseDirty=false;
 UPROPERTY() TArray<FKKPreviewMaterialSlot> PendingPreviewMaterials;
 UPROPERTY() TArray<TObjectPtr<class UMeshComponent>> HiddenClothingComponents;
 UPROPERTY() TArray<TObjectPtr<UMaterialInstanceDynamic>> ClothingMaskMaterials;
 UPROPERTY() TArray<TObjectPtr<class UTexture>> ClothingOriginalMasks;
 UPROPERTY() TArray<TObjectPtr<class UMeshComponent>> PartHiddenClothingComponents;
 void OpenBodyMasks();
 void RestoreBodyMasks();
	bool bPlaybackMaterialsReady=false;
	bool bPlaybackRenderFencePending=false;
	FRenderCommandFence PlaybackRenderFence;
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Animation")
	bool SetGameAnimationTrigger(const FString& Name);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Animation")
	bool CrossFadeGameAnimation(const FString& Name,float NormalizedDuration,float NormalizedOffset=0.f);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Animation")
	bool CrossFadeGameAnimationLayer(const FString& Name,int32 Layer,float NormalizedDuration,float NormalizedOffset=0.f);
	UFUNCTION(BlueprintPure, Category="Koikatsu|Animation")
	bool IsGameAnimationTransitioning() const {return PoseMode==2&&Session.IsAnimationTransitioning();}
	UFUNCTION(BlueprintPure, Category="Koikatsu|Animation")
	bool IsGameAnimationLayerTransitioning(int32 Layer) const {return PoseMode==2&&Session.IsAnimationLayerTransitioning(Layer);}
	UFUNCTION(BlueprintPure, Category="Koikatsu|Animation")
	float GetGameAnimationLayerTransitionSourceLength(int32 Layer) const {return PoseMode==2?Session.AnimationLayerTransitionSourceLength(Layer):0.f;}
	UFUNCTION(BlueprintPure, Category="Koikatsu|Animation")
	TArray<FString> GetGameAnimationTriggers() const { return PoseMode==2?Session.AnimationTriggers():TArray<FString>(); }
	bool SetStudioAnimation(class UKKAnimationCatalog* Catalog, FName Row, FString& Error,
		float Height = 0.f, float Breast = 0.f, float Motion = 0.f);
	bool SetGameSceneMode(int32 Mode,bool bPublishFrame=true);
	void SetMouthOpen(float Open01);
	// Her mouth at least this open whatever her pattern or voice says (sucking him: OKHScene); 0 none.
	void SetMouthOpenFloor(float Open01);
	float MouthOpenFloor=0.f;
	// Her mouth held at exactly this, over her breathing and speech (her tongue out with how deep he is, OKHScene); below 0: free.
	void SetMouthOpenHeld(float Open01);
	void SetTongueLength(float Length); // how far her tongue's morphs go, 1 as the card has it
	float TongueLength=1.f;
	float MouthOpenHeld=-1.f;
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Speech")
	bool LoadGeneralSpeech(const FString& VoiceRoot,int32 Personality,float VoicePitch,FString& Error);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Speech")
	bool SpeakGeneralLine(const FString& Id,FString& Error);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Speech")
	void StopSpeech();
	bool BeginHBreath(const TArray<FKKHBreathCue>& Cues,float Pitch,FString& Error);
	void StopHBreath();
	void SetSpeechPaused(bool bPaused);
	bool PlaySpeechFile(const FString& Path,float Pitch,FString& Error);
	bool PlaySpeechPcm(TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> Pcm,float Pitch,FString& Error);
	bool bCoordinatedPlayback=false;
	/** An owner (OK Studio's scene actor) solves this actor's pose and eye look once per frame itself; its own Tick
	 *  then keeps only the rest (face clock, speech, shadow capture) instead of solving the pose a second time. */
	bool bSceneDrivenPose=false;
	/** Set by that owner once this actor's face parts tick after it (OrderSceneTicks): their pose is then evaluated by
	 *  their own tick (on a worker) instead of at once in SyncMouthPose. */
	bool bSceneTicksOrdered=false;
	/** Makes the face parts of this actor tick after `PoseOwner` (the actor posing it); true when there were any. */
	bool OrderSceneTicks(AActor* PoseOwner);
    bool bUsePrivateGpuPlayback=false; // opt in only while the interaction scene owns playback
    // Session parts drawn from their CPU-skinned vertices even then (her clothes pushed out over her skin as they are
    // skinned, belly_bulge::CoverField; the private GPU route skins its own copy of the rest mesh).
    TSet<int32> CpuSkinnedParts;
    // Her garments with their own rig over her thighs' jiggle, drawn from their CPU vertices while it is on (moved with her
    // skin as they are skinned, thigh_jiggle::follow_own); and her garments on her body skeleton showing its morph.
    TSet<int32> JiggleCpuParts;
    TSet<int32> JiggleClothShown;
    // An owner keeps her clothes over her skin itself (the H scene: belly_bulge::cover_deltas with her belly moves); this
    // actor's own cover (UpdateClothCover, ok.ClothCover) then leaves her clothes alone.
    bool bExternalClothCover=false;
    // Her clothes pushed out over her breasts and nipples after each pose (ok.ClothCover; user, 2026-11-09: however large
    // her breasts, her nipples never come through her clothes): the parts it moved, with a hash of each one's moves.
    TMap<int32,uint32> ClothCoverShown;
    void UpdateClothCover();
    void ClearClothCover();
    void KeepClothCoverCpu();
    bool bClothCoverCpu=false;
    // The card reader's shown character: its game-animation frame is solved on a worker during the previous frame
    // (drawn one frame later), so the game thread does not wait ~4-6 ms for it (ok.Animation.AsyncNativePose).
    bool bAsyncNativePose=false;bool bTickPose=false;bool bLaunchAsyncPose=false;float AsyncPoseDelta=0.f;
	bool PlayHCue(FString& Error);
	UFUNCTION(BlueprintPure, Category="Koikatsu|Speech")
	TArray<FKKSpeechLine> GetGeneralSpeechLines() const {return SpeechLines;}
	UFUNCTION(BlueprintPure, Category="Koikatsu|Speech")
	bool IsSpeaking() const {return bSpeechActive;}
	void AdvanceSpeech();
	UFUNCTION() void SpeechFinished();
	UPROPERTY() TObjectPtr<class UAudioComponent> SpeechAudio;
	UPROPERTY() TObjectPtr<UKKSpeechWave> SpeechWave;
	UPROPERTY() TArray<FKKSpeechLine> SpeechLines;
	float SpeechPitch=1.f,SpeechOpen=0.f,SpeechOpenMin=0.f,SpeechPrevious=0.f;
	// Her breaths (PlayHCue) played this many times as fast at their own pitch (KKSpeech::TimeStretch).
	float SpeechTempo=1.f;
	bool bSpeechActive=false,bHBreath=false,bSpeechPaused=false;
	bool bSpeechDrivesMouth=true;
	bool bReuseSpeechAudio=false;
 // Opt-in for a single owner publishing every poseable part's identical pose.
 // Legacy per-component bone editing keeps independent transform storage.
 bool bShareIdenticalPose=false;
	bool bManualSpeechPattern=false;
	TArray<FKKHBreathCue> HBreaths;
	TArray<FKKHBreathCue> PendingHBreaths;
	bool bHBreathQueuePending=false;
	void QueueHBreathCues(const TArray<FKKHBreathCue>& Cues){if(bHBreath){PendingHBreaths=Cues;bHBreathQueuePending=true;}}
	int32 HBreathIndex=0,SavedMouthPattern=0;
	// The face the playing breath put on (the original's FaceListCtrl.SetFace with the voice); the H scene shows it.
	// HBreathFaceSerial counts the faces given (0: none yet), so a new breath with the same face shows again.
	FKKHFace HBreathFace;int32 HBreathFaceSerial=0;
	float SavedMouthOpen=0.f;
	void SetMouthPattern(int32 Pattern, bool bBlend = true);
	int32 GetMouthPatternCount() const;
	FString GetMouthPatternLabel(int32 Pattern) const;
	// The pattern's own two morph names: identity, with no words of ours, so the caller can label it in its
	// own language. False when this pattern maps nothing.
	bool GetMouthPatternMapping(int32 Pattern, FString& OutFrom, FString& OutTo) const;
	// Manual fixed-rate controls: 1=Eyes, 2=Eyebrow. Source target mappings.
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Expression")
	bool SetFaceControl(int32 Control, int32 Pattern, float Open01, bool bBlend = false);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Expression")
	bool SetFacePattern(int32 Control, int32 Pattern, bool bBlend = true);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Expression")
	void SetAutomaticBlink(bool bEnabled);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Expression")
	void ForceBlink();
	// Normalized source EyeLookCalc rates, each in [-1,1].
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Expression")
	bool SetEyeGaze(float LeftHorizontal, float RightHorizontal, float Vertical);
	float EyeGaze[3] = {0.f,0.f,0.f};
	// The gaze as asked (EyeGaze is kept within 1, past it her eyes roll): what SetEyeDull draws again.
	float EyeGazeAsked[3] = {0.f,0.f,0.f};
	/** Her pupils PupilScale times as large and her eye highlights off (a yandere's, or worn out); 1 and false: her card's. */
	bool SetEyeDull(float PupilScale, bool bHideHighlight);
	/** Her tears (ChaControl.ChangeTearsLv): 1..3 the small / medium / large tears object, 0 none, -1 as her card's state has them. */
	bool SetTearsLevel(int32 Level);
	int32 TearsLevel = -1;
	void ApplyTears();
	/** The H scene's face list blinks or holds her eyes (FaceListCtrl.SetFace eyesblink) while her eyes are set by hand. */
	bool bHBreathFaceBlink = false, bHBreathFaceBlinkApplied = false;
	// SetEyeDull's irises without highlights made ahead off the game thread; cheap to ask again.
	void PrepareEyeDull();
	/** Her pupils drawn off their place, in iris texture units (a tremble); 0 is where they belong. */
	bool SetPupilOffset(float X, float Y);
	/** Her pupils across and down, on top of SetEyeDull's scale; 1 is as they are. */
	bool SetPupilStretch(float Across, float Down);
	/** Her iris's hue turned (degrees), its saturation and value times as much; 0, 1, 1 is as on her card. */
	bool SetIrisHsv(float Hue, float Saturation, float Value);
	FVector3f EyeIrisHsv = FVector3f(0.f,1.f,1.f);
	/** Marks of ours over the middle of her iris (OKIrisRecolored), her iris left as it is. */
	bool SetPupilMarks(const FOKIrisMarks& Marks);
	FOKIrisMarks EyePupilMarks;
	float EyePupilScale = 1.f;
	bool bEyeHighlightHidden = false;
	// Each eye material's own _isHighLight and the alphas of its highlight layers.
	TMap<TWeakObjectPtr<UMaterialInstanceDynamic>,FVector4f> EyeHighlightBase;
	// And its own iris, which may hold highlights of its own (OKIrisWithoutHighlights).
	TMap<TWeakObjectPtr<UMaterialInstanceDynamic>,TWeakObjectPtr<UTexture>> EyeIrisBase;
	// SetEyeGaze through the iris tiling of the shared display materials: each one's card tiling, kept the first time.
	TMap<TWeakObjectPtr<UMaterialInstanceDynamic>,FLinearColor> EyeTilingBase;
	bool bEyeTilingSaid = false;
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Face")
	bool SetEyeLookTarget(FVector WorldTarget, int32 Pattern, bool Enabled = true);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Face")
	void StopEyeLookTracking();
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Face")
	bool FollowEyeLookCamera(int32 Pattern = 1);
	bool AdvanceEyeLook(float DeltaSeconds);
	bool FollowHeadLookCamera(bool Enabled);
	// Her head turned to a world point instead of the camera (the H scene's gaze by state and experience,
	// OKHScene TickLook): false gives the head back to the animation. Give it again as the point moves.
	bool SetHeadLookTarget(FVector World,bool Enabled);
	/** Host solver (OKPhysXSecondary) for this character. Each user adds itself and removes itself after; with no
	 *  user the character keeps the built-in DynamicBone solver. Users: the interaction scene, a paired playback,
	 *  and the gallery physics menu (UseGalleryPhysics). Crowd and street NPCs never register. */
	void AddPairPhysics();
	void RemovePairPhysics();
	/** One permanent user so the gallery physics menu applies to this character. Idempotent. */
	void UseGalleryPhysics();
	int32 PairPhysicsUsers=0;
	bool bGalleryPhysics=false;
	void UpdateHeadLookTarget();
	/** A head target given while a pair's solve was writing the session (SetHeadLookTarget), handed to it now. */
	void FlushHeadLookTarget();
	bool bHeadLookPending=false,bHeadLookPendingEnabled=false;FVector HeadLookPendingUnity=FVector::ZeroVector;
	/** Session.EyeLookPatternCount() as last asked while no pair solve ran (it never changes for a session). */
	int32 EyeLookPatternsKnown=-1;
	bool bHeadLookFollowCamera=false;
    bool bHeadLookPoseDirty=false;
    bool bBodyReactionPoseDirty=false;
    TArray<uint8> SentHiddenParts; // SetClothingPartsHidden: the hidden parts the session was last given
	bool bEyeLookTracking = false;
	bool bEyeLookFollowCamera = false;
	int32 EyeLookPattern = 1;
	FVector EyeLookWorldTarget = FVector::ZeroVector;
	void AdvanceFaceAnimation(float DeltaSeconds);
	float EffectiveFaceRate(int32 Control) const;
	FOKFbsTransition FaceTransitions[3];
	FOKFbsBlink FaceBlink;
	float FaceClock = 0.f, BlinkEyeRate = 1.f, BlinkBrowRate = 1.f;
	bool bAutomaticBlink = false, bManualBlinkSetting = false, bBrowSyncBlink = true;
	UFUNCTION(BlueprintPure, Category="Koikatsu|Expression")
	int32 GetFacePatternCount(int32 Control) const;
	UFUNCTION(BlueprintPure, Category="Koikatsu|Expression")
	FString GetFacePatternLabel(int32 Control, int32 Pattern) const;
	float FaceOpen01[2] = {0.92f, 1.f};
	int32 FacePattern[2] = {0, 0};
	bool bManualFaceControl[2] = {false, false};
	void SetEyeOpenAsymmetric(float Left01, float Right01, float WinkLeftHappy = 0.f, float WinkRightHappy = 0.f, float ExprWeight = 1.f, float WideWeight = 0.f);
	void ClearAsymmetricEyes();
	void SetCompoundFaceWeights(float InBrowWeight, float InMouthWeight, float InMouthCornerUp, float InMouthCornerDown);
	void ResetTransientFaceOverrides(bool bRefreshDisplay = true);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Expression")
	bool SetBlush(float Rate01);
	// Live makeup edits (KKPreviewLiveFace.cpp, Docs/READER_LIVE_EDIT.md). SetLiveFace: a property key and value shown on
	// her as she stands; -1 when it cannot be (the caller writes the card and opens it as before), 0 when this card shows
	// no difference. PrepareLiveFace ahead of the first drag; StoreLiveFace once the values are final.
	bool PrepareLiveFace();
	int32 SetLiveFace(const FString& Key,float Value);
	void StoreLiveFace();
	// Another kind of makeup (cheek, lip, eyeshadow, face paint, mole, lip line, eyebrow, eye lines, a position preset)
	// put on her as she stands. Root and Cache: the picker's game folder and the appearance requests' cache. Done: whether
	// she wears it; false, and only opening the card shows it. Called before this returns when the kind has been read
	// already, else once it has (its texture is read on a worker). False: she has no live face, Done is not called.
	// Opened: the folder her card is opened from, where the list is another one's (else empty): a mod's kind is that folder's own.
	bool PickLiveFace(const FString& Root,const FString& Opened,const FString& Cache,const FString& Target,const FString& Item,TFunction<void(AKKPreviewActor&,bool)> Done);
	// The kinds of a page of the list, read behind it one after another, so that the first click on one shows as fast as the next.
	void WarmLiveKinds(bool bBody,const FString& Root,const FString& Opened,const FString& Cache,const FString& Target,const TArray<FString>& Items);
	void StopWarmingKinds();
	TSharedPtr<void,ESPMode::ThreadSafe> LiveKindHandle(bool bBody) const;
	TSharedPtr<void,ESPMode::ThreadSafe> LiveBodyHandle() const;
	TSharedPtr<struct FOKKindWarming,ESPMode::ThreadSafe> KindWarming;
	// Her nose line's shader has a material for what is wholly opaque and one for all else: whether each part still has the right
	// one. No nose line of the lists is wholly opaque (85 of them, 2026-12-23); one of a mod's would be left to an open.
	bool LiveAlphaFits();
	// Her eyes as the card has them while bOwn, then dulled, recoloured or marked again as a scene left them (SetEyeDull).
	bool EyesAreShownOtherwise() const;
	void PutBackEyes();
	int32 EyesPutBack=0;
	// The card she is shown from and how to open it: what Material Editor's textures cover on her face is read from it, on a
	// worker, the first time a pick (or WarmLiveFaceUnder, when a page of her face is opened) needs it.
	void SetLiveFaceCard(const FString& Root,const FString& Cache,const FString& Card,int32 Outfit);
	void WarmLiveFaceUnder();
	int32 CopyLiveEye(int32 From);	// one pupil's kind, gradient and colours to the other; as SetLiveFace answers
	bool ShowDoubleTeeth(bool bShow);
	bool LiveFaceValue(const FString& Key,float& Value) const;	// what a live key stands at (a preset moved four)
	bool LiveKindsReading() const;	// a picked kind that still counts is being read
	FString LiveFaceDigest();	// tests: every texture of her face and its thin parts, by size, sampling and pixels
	void ForgetLiveFace();	// her session was given another recipe (FOkSession::TakeLooks)
	void ForgetOtherLiveBody();	// her looks were taken from another open: the body's live state goes on from that one
	bool LiveFaceFailed() const;
	bool LiveFaceBusy() const;
	// tests: what her face, brows, lines and eyes draw with, by part: the main texture's pixels, the materials' values
	bool ReadLiveFace(TMap<FString,TArray<FColor>>& Pixels,TMap<FString,FLinearColor>& Values);
	void TickLiveFace();
	void StartLiveFace();
	void TakeLiveKinds();
	bool WearLiveKind(void* Kind,uint32 AskedFrame,double AskedAt);
	bool ShowLiveMoved(int32 Moved,uint32 AskedFrame,double AskedAt);
	void AddLiveFaceTextures();
	bool ShowLiveFace(struct FOKLiveFaceDraw& Draw,bool bWhole=false);
	// bNoHiddenOutlines: without the outlines she has but is not drawn with (another program draws none).
	void ForLiveFaceMaterials(TFunctionRef<void(class UMaterialInstanceDynamic*,int32)> Visit,bool bNoHiddenOutlines=false);
	TSharedPtr<struct FOKLiveFace> LiveFace;
	struct FLiveFaceCard{FString Root,Cache,Card;int32 Outfit=0;} LiveFaceCard;
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Expression")
	bool SetIrisSmall(float Rate);
	bool bAsymmetricEyes = false;
	float EyeOpenLR[2] = {1.f, 1.f};
	float EyeWinkHappyLR[2] = {0.f, 0.f};
	float EyeExprWeight = 0.f;
	float EyeWideWeight = 0.f;
	float BrowWeight = 1.f;
	float MouthWeight = 1.f;
	float MouthCornerUp = 0.f;
	float MouthCornerDown = 0.f;
	float DefaultBlushRate = 0.f;
	float BlushRate = -1.f;
	float IrisSmallRate = 0.f;
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Animation")
	bool SetHandShape(int32 Side, bool Enabled, int32 A, int32 B, float Blend);
	UFUNCTION(BlueprintPure, Category="Koikatsu|Animation")
	int32 GetHandShapeCount() const;
	void BeginHandDisplayUpdate() { ++HandDisplayBatchDepth; }
	void EndHandDisplayUpdate();
	int32 HandDisplayBatchDepth = 0;
	bool bHandDisplayPending = false;
	// Whether each hand's override is on in this session (a loaded session has both off).
	bool bHandOverrideOn[2] = {false, false};
	// OK_FIRSTLOAD=C3: final materials whose shader compile jobs are still to be submitted, a few per frame.
	TArray<TWeakObjectPtr<UMaterialInterface>> DeferredCompileSubmits;
	double ProgressiveMaterialsBegin = 0;

	UFUNCTION(BlueprintCallable, Category = "OpenKoikatsu")
	void PlayAnimSequence(UAnimSequence* Seq, float Time = 0.f);

	UFUNCTION(BlueprintCallable, Category = "OpenKoikatsu")
	void StartAnimLoop();

	void SetupStudioView(bool PreserveWorld=false);
	/** The display colour filter: one LUT and one strength, applied to every post process this reader owns
	 *  (its StudioCam's own settings and the unbound volume SetupStudioView spawns). SetupStudioView's two
	 *  branches both go through here, so there is one path instead of two that drift apart.
	 *  Scope, measured 2026-12-08: the crowd and street scenes do NOT come through here -- they write their
	 *  own grading in OKApplyRuntimeDisplayProfile (KKRuntimeDisplayProfile.cpp:58, two callers, both in
	 *  OKCrowdRuntimeScene.cpp) -- so a reader filter does not reach them.
	 *  An empty LutPath, and a strength of 0, both write OKNeutralGradeLut() at full strength -- the same
	 *  shape OKSceneDocument.cpp:2452-2453 uses, and for the same two reasons: writing nothing would leave
	 *  whatever was set before, and strength 0 is not "no filter" (it blends THIS post process out and leaves
	 *  any other one's blend standing, OKStudioGrade.cpp:104). If even that table cannot be made it writes
	 *  nothing and says so, rather than reporting that it cleared one.
	 *  It writes the settings it is handed and iterates nothing; SetDisplayFilter below is the one that reaches
	 *  every post process. Returns whether it wrote, so a caller can count instead of assuming.
	 *  OK_NO_LUT=1 is read here, in one place, and so it wins over the panel's choice: it is a debug master
	 *  switch. A2's plan had it merely default the setting to "none" instead, which would need reading in two
	 *  places (this actor's bootstrap and the panel's ini read) -- two switches is the next "I changed it and
	 *  nothing happened". Intended difference since A1: it used to be read at the general branch only. */
	bool ApplyDisplayFilter(FPostProcessSettings& Settings, const FString& LutPath, float Intensity);
	/** The same write, given a LUT that is already a texture: the Studio screen filters come from the library as
	 *  an Amplify Color strip and are converted by OKColorGradingLutFromSourceStrip (OKStudio), which this module
	 *  cannot call -- OKStudio depends on KKUnityBundle, not the other way round. So the panel resolves and this
	 *  takes the result. Label is for the log only. This is the one place that writes the grade; the path form
	 *  above loads a PNG and comes here. */
	bool ApplyDisplayFilterTexture(FPostProcessSettings& Settings, UTexture* Lut, const FString& Label, float Intensity);
	/** The filter on every post process this reader owns: its StudioCam's own settings and every unbound
	 *  APostProcessVolume in the world (SetupStudioView spawns one, and it can spawn another). Returns how
	 *  many it actually wrote -- not how many it visited, so OK_NO_LUT=1 or a missing LUT reads as 0 instead
	 *  of a denominator that lies. It also remembers the pair, so the next SetupStudioView applies the
	 *  player's choice instead of writing the default back over it.
	 *  "No filter" writes OKNeutralGradeLut() (KKRuntimePose), the one generator Studio also forwards to. */
	int32 SetDisplayFilter(const FString& LutPath, float Intensity);
	/** The texture form of the above (a Studio screen filter). Remembers the texture instead of a path, and
	 *  clears the path, so SetupStudioView re-applies the same one; a null Lut means no filter, same as an empty
	 *  path. The texture is FOKStudioCatalog's, which keeps it alive in a strong pointer, hence the weak handle. */
	int32 SetDisplayFilterTexture(UTexture* Lut, const FString& Label, float Intensity);
	/** Whichever of the two the panel last set, re-applied: SetupStudioView's two branches both call this, so
	 *  neither can forget the texture form. */
	bool ApplyRememberedDisplayFilter(FPostProcessSettings& Settings);
	/** The pair SetupStudioView applies. Defaults to the reader's own grade at full strength, which is what
	 *  the two branches wrote before A2; the panel overwrites it with the player's choice. */
	FString DisplayFilterLutPath = DefaultDisplayFilterPath();
	float DisplayFilterIntensity = 1.f;
	/** Set instead of the path when the chosen filter is already a texture (a Studio screen filter). When it is
	 *  valid it wins, and DisplayFilterLutPath is empty. */
	TWeakObjectPtr<UTexture> DisplayFilterTexture;
	FString DisplayFilterLabel;
	/** Where the reader's own default grade lives. One name for the two call sites in this actor's .cpp that
	 *  used to spell it (counted 2026-12-08; the packaging and selection scripts in Tools/ spell it too, and
	 *  they are a different list -- what to stage, not what to grade with). */
	static const TCHAR* DefaultDisplayFilterPath() { return TEXT("KKPreview/KKSDefaultSaturationLUT16.png"); }
	/** 256x16 is not a choice and not a convention: PostProcessCombineLUTs.usf samples a user LUT with 16
	 *  written into it (:208/212/216/220, the four blend slots), whatever r.LUT.Size says -- that cvar (default
	 *  32) sizes the combined output render target, a different quantity. A 1024x32 strip handed in instead is
	 *  not an error the engine reports: it reads it as if it were 16 and the colours come out wrong. Named once,
	 *  so the loader and the panel's check cannot drift. */
	static constexpr int32 DisplayFilterLutWidth = 256;
	static constexpr int32 DisplayFilterLutHeight = 16;
	/** Empty when the PNG at Path can be a colour-grading LUT; else a reason code the caller turns into words:
	 *  "missing" (no readable PNG) or "size" (OutWidth x OutHeight is not 256x16). A code, not a sentence --
	 *  this module has no text table, and the words belong to whoever is showing them. */
	static FString DisplayFilterLutProblem(const FString& Path, int32& OutWidth, int32& OutHeight);
	UFUNCTION(BlueprintCallable, Category = "OpenKoikatsu")
	void FrameCurrentPose();
	// The same framing from the current pose's joints and the meshes' bounds, without reading the skinned vertices back
	// (GetCPUSkinnedVertices flushes the render thread and CPU-skins every mesh; in a package that crashed reading freed
	// memory in FSkeletalMeshObjectCPUSkin::CacheVertices, 2026-11-19). For interactive camera buttons.
	void FrameCurrentPoseRealtime();
	void FramePairedPose(AKKPreviewActor* Partner);
	// The world box the last FramePairedPose framed (the one-on-one framing check reads it once the pose has settled).
	FBox LastPairFrameBox = FBox(ForceInit);
	/** World transform of the component that draws the skeleton (not a rigid item that follows a bone). */
	FTransform SkeletonWorldTransform() const;
	/** Points around the main joints of the current pose (head, torso, hands, knees, feet); false if the rig has none. */
	bool AppendJointFramePoints(TArray<FVector>& Points) const;
    bool AreInteractionStreamsReady() const;

	// Orbit around the character. Yaw/pitch are degrees; wheel is notches (+ = zoom in).
	void ResetOrbit(const FVector& Focus, const FVector& CamLoc);
	// KKS button bits: left=1, right=2, middle=4; input pixels, screen Y down.
	void OrbitMouse(uint8 Buttons, float DeltaX, float DeltaY);
	void OrbitDrag(float DeltaX, float DeltaY);
	void OrbitZoom(float WheelNotches);
	void ApplyOrbitCamera();
	// Character-maker key light: parented to the camera, so the toon light and the
	// main UE directional light come from the camera side. Only the standalone
	// studio view (SetupStudioView without PreserveWorld) owns this light.
	void UpdateCameraKeyLight();
	bool bCameraKeyLight = false;
	/** Card reader lighting style. The camera key light turns KeyLightYaw degrees around the camera's up axis (positive:
	 *  toward the camera's right) at KeyLightPitch degrees of elevation (40: the maker's own). */
	float KeyLightYaw = 0.f;
	float KeyLightPitch = 40.f;
	/** Scales of the materials' _LightColor0 and of their ambient (_ambientshadowG rgb, unity_AmbientSky, unity_SHA*):
	 *  1 keeps what the binding resolved. Applied by ApplyLightingScales (idempotent; new instances pick it up). */
	float KeyLightIntensity = 1.f;
	float AmbientScale = 1.f;
	/** Card-shader (UTS2 / KKUTS) shade depth: _1st/_2nd_ShadeColor lerped from _BaseColor (0, no shade) to the card's
	 *  own colours (1). Those shaders shade with these colours and never read _RampG, so the ramp choice misses them. */
	float CardShaderShade = 1.f;
	/** Returns the number of material parameters written. */
	int32 ApplyLightingScales();
	TMap<TWeakObjectPtr<UMaterialInstanceDynamic>, TMap<FName, FLinearColor>> LightingBaseValues;
	TWeakObjectPtr<class ADirectionalLight> StudioKeyLight;
	// Face close-up: ramp (null keeps the card ramp) plus a key light that arcs from the
	// character's left, across the front, to her right. The tick runs the arc; false if one
	// is already running or no material exposes _RampG.
	bool BeginProductCloseup(const FString& RampLabel, UTexture2D* Ramp, float Seconds, FString& Error);
	void AdvanceProductSweep(float DeltaSeconds);
	int32 SetDisplayRamp(UTexture2D* Ramp);
	void LogProductLight(const TCHAR* Tag) const;
	bool bProductSweep = false;
	bool bProductLightLatched = false;
	float ProductSweepElapsed = 0.f;
	float ProductSweepSeconds = 5.f;
	float ProductBaseDistance = 0.f;
	int32 ProductRampSlots = 0;
	int32 ProductLightStage = 0;
	FString ProductRampLabel;
	TMap<TWeakObjectPtr<UMaterialInstanceDynamic>, TWeakObjectPtr<UTexture>> ProductCardRamps;

	virtual void Tick(float DeltaSeconds) override;
	virtual void TickActor(float DeltaSeconds, ELevelTick TickType, FActorTickFunction& ThisTickFunction) override;
	/** Frames ok.Anim.Step still has to advance while ok.Anim.Pause holds her clocks (1/60 s each, one per tick). */
	int32 PendingAnimSteps = 0;
	/** ok.Anim.SetTime: her dynamics back to rest, then her animation replayed from 0 to Seconds in 1/60 s steps, so the
	 *  same time gives the same pose and cloth. False without a playing animation. */
	bool ReplayAnimationTo(float Seconds);
	virtual void EndPlay(const EEndPlayReason::Type EndPlayReason) override;
	virtual void Destroyed() override;
	// Render the frozen pose's depth without advancing animation/face/physics.
	bool RefreshShotShadow(bool bDeferred = false);
#if WITH_DEV_AUTOMATION_TESTS
    bool VerifyDeferredShadowTarget(FString& Error);
#endif
    // Inactive editor previews retain resources without automatically ticking renderers.
    // Repeated suspension includes renderers added by incremental loading.
    void SuspendDisplayTicks(bool bSuspend);
    TMap<TWeakObjectPtr<UActorComponent>,bool> SuspendedDisplayTicks;
    void SetCoordinatedPlayback(bool bEnabled);
    TMap<TWeakObjectPtr<UActorComponent>,bool> CoordinatedComponentTicks;

	bool LoadSession(FString& OutError);
	/** HairDeck hair (cards_seed<s>.json, chains beside it) put on every session this actor loads; empty: the card's. */
	FString HairDeckCards;
	FString HairDeckOpts;
	bool ApplyHairDeckToSession(FString* OutReport = nullptr);
    bool ApplyHeadTextureSession(const FOkSession& Source,FString& Error);
    bool ApplyHeadTextureCandidate(class FOkAppearanceContext& Context,class FOkAppearanceCandidate& Candidate,FString& Error);
    // Exact-slot accessory transaction: stages unregistered renderers, then
    // publishes native state and UE components together. Fails without change.
    bool ApplyAccessoryGeometryCandidate(class FOkAppearanceContext& Context,class FOkAppearanceGeometryCandidate& Candidate,FString& Error,TSharedPtr<class FJsonObject> Timing=nullptr);
	// Engine objects stay on the game thread; worker threads prepare source bytes.
	// Hidden previews consume one renderer per tick and publish only when complete.
	bool BeginSessionLoad(FString& OutError);
	bool ContinueSessionLoad(FString& OutError);
	static constexpr int32 SessionLoadSetupStages = 5;
	bool IsSessionLoadComplete() const { return bSessionLoadComplete; }
	/** Parts built so far, out of the session's own part count: a real fraction for a progress bar over a
	 *  progressive load (`ContinueSessionLoad`), so the caller does not have to sweep a marquee. The five setup
	 *  stages are not counted -- they all run inside the first batch and cost under a millisecond together -- so
	 *  the fraction sits at 0 through that first batch and then moves once per part. 0/0 before a load starts. */
	int32 SessionLoadPartsDone() const { return SessionLoadNextPart; }
	int32 SessionLoadPartCount() const { return Session.IsOpen() ? Session.PartCount() : 0; }
private:
	struct FSessionLoadState;
    struct FPartBuildOutput;
    struct FWardrobeStage;
    TSharedPtr<FWardrobeStage> WardrobeStage;
    TSharedPtr<FOkSession,ESPMode::ThreadSafe> LooksNow;TArray<int32> LooksIndices;
    bool bLooksHead=false;
    bool TakeStagedLooks(FString& Error);
    bool TakeStagedHead(FString& Error);
    void LetGoTextures(TSet<UTexture2D*>& Were); // those nothing of hers is drawn with any more
    UPROPERTY() TArray<TObjectPtr<UObject>> WardrobeStaged; // what a stage made, until she wears it
    UPROPERTY() TArray<TObjectPtr<UTexture2D>> WornTextures; // the textures only her current clothes use
    void SetBodyMask(UTexture* Mask);
    UTexture* WornBodyMask(int32 TopState);
public:
    // WornBodyMask's masks made and decoded ahead off the game thread (call with the session idle, once it is open).
    void PrepareWornBodyMasks();
private:
    UPROPERTY() TMap<int32,TObjectPtr<UTexture2D>> WornBodyMasks; // by clothes_alpha_state's three cases, for what she wears
    bool BuildSessionPartRange(FOkSession& Source,FPartBuildOutput& Output,int32 Begin,int32 End,FString& OutError);
	TSharedPtr<FSessionLoadState> SessionLoadState;
	bool LoadSessionBatch(FString& OutError, int32 PartLimit, bool bContinue);
	int32 SessionLoadNextPart = 0, SessionLoadExtra = 0;
	bool bSessionLoadComplete = false;
	TSet<FString> SessionLoadSeenHead;
	TMap<FString, int32> SessionLoadTranslucentDepth;
	UPROPERTY(Transient) TObjectPtr<UTexture2D> SessionLoadWhiteRamp;
public:
	// Call on the session's owning worker before publishing it to the renderer.
	// The caller captures the renderer mode before handing exclusive session
	// ownership to a worker. Preparing reference data does not advance playback.
	// bParallelMaterials: the shared-parent materials' textures prepared in parallel (OKCaptureRuntimeMaterialsParallel),
	// for a load the player waits on; background loads (neighbour preloads, the street) keep the one-at-a-time form.
	static void PrecacheSessionTextures(FOkSession& Source, bool bPrepareSkeleton = false, bool bParallelMaterials = false);
	// The same in two steps: collect the session's textures (copies, so the session may change meanwhile), then
	// decode them (any thread). A load decodes while it applies the card's mods and shape (OK_FIRSTLOAD=B1).
	static TSharedRef<struct FOKSessionTextureJobs, ESPMode::ThreadSafe> CollectSessionTextures(FOkSession& Source, bool bPrepareSkeleton = false, bool bParallelMaterials = false);
	static void PrecacheTextureJobs(const struct FOKSessionTextureJobs& Jobs);
	// First-load speed options (OK_FIRSTLOAD, comma list or "all"; read once): A1 A2 A3 B1 C2 C3 C4.
	static bool FirstLoadOption(const TCHAR* Name);

	// Destroy the previously loaded part components (keeping the persistent
	// BodyMesh/HeadMesh) so loading another outfit in the same process does not
	// stack meshes on top of each other.
	void DestroyAllParts();
	// Separate penis/scrotum renderers. Hidden until the gallery asks.
	void SetGenitalVisible(bool bVisible);
	bool IsGenitalVisible() const { return bGenitalVisible; }
	bool bGenitalVisible = false;
	TArray<TObjectPtr<UPrimitiveComponent>> GenitalPrimitives;
	void ApplyGenitalVisibility();

	FOkSession Session;
	UPROPERTY()
	TObjectPtr<UTexture2D> ToonRampTex;
    bool bCharacterDisplayShadows=true;
    // A scene host can preserve authored shading independently of Gallery's
    // display preference. Unset keeps the normal character viewer policy.
    TOptional<bool> CharacterDisplayShadowsOverride;

	UPROPERTY(VisibleAnywhere)
	TObjectPtr<UProceduralMeshComponent> BodyMesh;

	UPROPERTY(VisibleAnywhere)
	TObjectPtr<UProceduralMeshComponent> HeadMesh;

	UPROPERTY(VisibleAnywhere)
	TObjectPtr<UPoseableMeshComponent> BodySkel;

	UPROPERTY()
	TObjectPtr<USkeleton> SharedSkel;

	UPROPERTY()
	TArray<TObjectPtr<UPoseableMeshComponent>> SkelFollowers;

	UPROPERTY()
	TArray<TObjectPtr<UProceduralMeshComponent>> SkelPmcs;

	UPROPERTY()
	TObjectPtr<UAnimSequence> WalkSeq;

	UFUNCTION(BlueprintCallable, Category = "OpenKoikatsu|Animation")
	bool SetUnrealAnimation(UAnimSequence* Sequence, bool bLoop = true);
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Animation")
	bool SetGameAnimationFloat(const FString& Name, float Value);

	UPROPERTY()
	TObjectPtr<ACameraActor> StudioCam;

	UPROPERTY()
	TObjectPtr<UCameraComponent> StudioLens;

	float WalkTime = 0.f;

	FVector OrbitFocus = FVector::ZeroVector;
	float OrbitYaw = 0.f;
	float OrbitPitch = 0.f;
	float OrbitDistance = 800.f;

	// 0 neutral/static, 1 Unreal AnimSequence, 2 native KK Animator, 3 own OK animation player (OkPlayer, one role),
	// 4 posed externally every frame (an OK group player drives several characters; this actor only shows them).
	int32 PoseMode = 0;
	TSharedPtr<FOkAnimPlayer> OkPlayer;
	FString OkReport;
	/** Plays an OK spec on this character alone (PoseMode 3); the player's role 0 is this character. */
	bool SetOkAnimation(TSharedPtr<FOkAnimPlayer> Player, bool bPublishFrame = true);
	/** PoseMode 4 on, or back to the neutral pose. */
	void SetExternalPoseDriver(bool bExternal);
	// FBSCtrlMouth pattern 0 at 80% open. GPU skin leaves kuti_* for these morphs.
	float MouthOpen01 = 0.f;
	int32 MouthPattern = 0;
	bool bShapeDirty = false;
	double ShapeRequestedAt=0.,ShapeUpdateTotalMs=0.,ShapeUpdateMaxMs=0.,ShapeLatencyMaxMs=0.;
	uint64 ShapeUpdateSamples=0;
	TArray<float> PendingFace;
	TArray<float> PendingBody;

	struct FOkMouthSlot
	{
		class USkeletalMeshComponent* Comp = nullptr;
		class USkeletalMeshComponent* OutlineComp = nullptr;
		UProceduralMeshComponent* CpuComp = nullptr;
		int32 PartArrayIndex = INDEX_NONE;
		int32 SessionPartIndex = INDEX_NONE;
		TArray<TPair<FName, FName>> Patterns;
		TArray<TPair<FName, FName>> EyePatterns;
		TArray<TPair<FName, FName>> BrowPatterns;
		TMap<FName, float> BaselineWeights;
        TArray<FName> MorphNames;
		FName WinkLeftOpen = NAME_None;
		FName WinkRightOpen = NAME_None;
		FName HappyWinkLeftOpen = NAME_None;
		FName HappyWinkRightOpen = NAME_None;
		FName HappyBothClosed = NAME_None;
		FName MouthCornerUp = NAME_None;
		FName MouthCornerDown = NAME_None;
		bool bHideWhenClosed = false;
		// Which inside of her mouth it is (HiddenMouthInside): 1 her teeth, 2 her canines, 4 her tongue; 0 none.
		uint8 InsideBit = 0;
	};
	TArray<FOkMouthSlot> MouthSlots;
	// The insides of her mouth hidden even while it is open (FOkMouthSlot::InsideBit), e.g. her teeth while her lips are
	// drawn forward round him (they came out through her upper lip).
	uint8 HiddenMouthInside = 0;
	// Native renderer morph weights, in Unity's percent units. Runtime only;
	// reload/destroy clears them so one character cannot inherit another's.
	TMap<int32, TMap<FName, float>> PartMorphWeights;
	TMap<int32, TSet<FName>> SceneMorphOverrideKeys;
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Morph")
	TArray<FName> GetPartMorphNames(int32 SessionPartIndex) const;
	UFUNCTION(BlueprintCallable, Category="Koikatsu|Morph")
	bool SetPartMorphWeight(int32 SessionPartIndex, FName Name, float Percent);
	// A part's skin moved this frame by per-vertex moves (vertex index, Unity metres in the mesh's own space; belly_bulge::
	// wrap_deltas), drawn as an external morph set on its renderers and rebuilt on each call. Empty clears it.
	bool SetPartWrapDeltas(int32 SessionPartIndex, const TArray<uint32>& Indices, const TArray<FVector3f>& UnityDeltas, const TArray<FVector3f>& UnityNormalDeltas = TArray<FVector3f>(), int32 SetId = 0x4F4B5752);
	// Her thighs' and buttocks' jiggle (thigh_jiggle, ref/zzz_thigh_jiggle.md) DeltaSeconds on, drawn as its own morph set
	// of her body (ok.ThighJiggle scales it, 0 off). The paired playback (the one-on-one scene, the H scene) calls it each
	// frame it shows; ClearThighJiggle takes it away and forgets her springs.
	void UpdateThighJiggle(float DeltaSeconds);
	void ClearThighJiggle();
	void UpdateThighJiggleCloth();
	// Her soft tissue pressed by rigid colliders, each frame after her pose (Docs/SOFT_BODY_SQUEEZE_PLAN.md).
	void UpdateSqueeze(float DeltaSeconds);
	// One solve DeltaSeconds on, drawn unless told not to. StepSqueeze: that many solves of DeltaSeconds each, the last one
	// drawn (a test's own clock, under ok.Squeeze.Manual 1 where the tick solves nothing); the solves it ran.
	void SolveSqueeze(float DeltaSeconds,bool bDraw=true);
	int32 StepSqueeze(float DeltaSeconds,int32 Steps);
	// Her colliders from now on (none: an empty list), solved at the next UpdateSqueeze under ok.Squeeze 1 and drawn
	// (ok.Squeeze.Show). SqueezeTicks counts the UpdateSqueeze calls: a caller waits for one more to read what it did.
	void SetSqueezeColliders(const TArray<struct FOkSqueezeCollider>& Colliders,const struct FOkSqueezeParams& Params);
	bool GetSqueezeStats(struct FOkSqueezeStats& Out) const;
	uint64 SqueezeTicks=0;
	TArray<struct FOkSqueezeCollider> SqueezeColliders;
	// As they were given, and the ok.Squeeze.Softness they were last sent with (it multiplies their SoftnessScale).
	FOkSqueezeParams SqueezeParams;
	float SqueezeSoftnessSent=1.f,SqueezeFrictionSent=0.f;
	// Her garments whose moves under the press are drawn (UpdateSqueezeCloth).
	TSet<int32> SqueezeClothShown;
	// Her garments with their own rig over her pressed skin: drawn from the session's garment solve (as JiggleCpuParts).
	TSet<int32> SqueezeCpuParts;
	void UpdateSqueezeCloth();
	int32 SqueezePart=INDEX_NONE,SqueezeUploads=0;
	float SqueezeUploadMs=0.f;
	uint32 SqueezeRevision=0;
	bool bSqueezeAsk=false,bSqueezeNoBody=false,bSqueezeShapesStale=false;
	TArray<TWeakObjectPtr<class UStaticMeshComponent>> SqueezeShapes;
	void DrawSqueezeColliders();
	void ClearSqueeze();
	bool SqueezeSetShown() const;
	void UpdateSqueezeFake(int32 Fake);
	int32 ThighJigglePart=INDEX_NONE;
	// The external morph sets a renderer draws now (SetPartWrapDeltas, by set id: the belly wrap, the thighs' jiggle; each
	// at weight 1, mesh-local), for code that skins it on the CPU
	// (the water gun's coating) instead of reading the vertices back (GetCPUSkinnedVertices waits for the render thread).
	static const TMap<int32,TArray<struct FMorphTargetDelta>>* OwnMorphDeltas(const class USkinnedMeshComponent* Mesh);
	// External morph sets replaced, kept until the render thread is past them.
	struct FOkWrapRelease { TSharedPtr<struct FExternalMorphSet> Set; FRenderCommandFence Fence; uint64 Frame=0; bool bReleased=false; };
	TArray<TUniquePtr<FOkWrapRelease>> WrapReleases;
	// Her skin wraps the segment From..To (UE world cm) in the material instead (ok.HScene.Wrap 2): her skin instances
	// (parents M_ForgeSkin, M_KoikanoSkin and their outlines, not the HG ones) drawn with their <name>_Wrap parents under
	// WrapRoot, whose world position offset pushes the skin within RadiusCm (falling off to 3x) of the segment out to it.
	// Each call refreshes them from her own instances; off puts her own instances back. False when none was found.
	bool SetWrapLine(bool bOn, const FVector& From, const FVector& To, float RadiusCm, const FString& WrapRoot);
	UPROPERTY(Transient) TMap<TObjectPtr<class UMaterialInstanceDynamic>, TObjectPtr<class UMaterialInstanceDynamic>> WrapInstanceOf;
	UPROPERTY(Transient) TMap<TObjectPtr<class UMaterialInstanceDynamic>, TObjectPtr<class UMaterialInstanceDynamic>> WrapOriginalOf;
	bool bWrapParentMissingLogged = false;
	// Her lit by the scene (the 1-on-1 scene's switch): every instance whose parent has a _Lit one swapped for one under
	// LitRoot (Tools/prepare_runtime_shared_material.lua --lit-only), their values copied from hers on every call; false
	// gives hers back. The _Lit parents carry the wrap offset too (SetWrapLine sets it on them in place).
	bool SetSkinLit(bool bOn, const FString& LitRoot);
	UPROPERTY(Transient) TMap<TObjectPtr<class UMaterialInstanceDynamic>, TObjectPtr<class UMaterialInstanceDynamic>> LitInstanceOf;
	UPROPERTY(Transient) TMap<TObjectPtr<class UMaterialInstanceDynamic>, TObjectPtr<class UMaterialInstanceDynamic>> LitOriginalOf;
	TSet<TWeakObjectPtr<class UMaterialInstanceDynamic>> LitWrapped;
	TMap<TWeakObjectPtr<class UMaterialInstanceDynamic>,FKKLitSnapshot> LitSnapshots; // KKLitSync.h
	TSet<FString> LitParentMissing;
	// Her clothes drawn BiasCm toward the camera along each view ray (the 1-on-1 scene: skin a few millimetres through a
	// tight garment stays under it on screen): every garment instance swapped for one of its <name>_Bias parent under
	// BiasRoot (Tools/prepare_runtime_shared_material.lua --bias-only), its values copied from hers on every call; each
	// layer StepCm further out than the one under it (panst/socks, bra/shorts, gloves, bottoms, tops, the rest), so two
	// garments laid on the same surface no longer fight for depth. 0 gives hers back. False when none was found.
	// InflateCm: each garment also pushed out along its surface by up to that at her silhouette (its edge seen side-on).
	bool SetClothViewBias(float BiasCm, float StepCm, const FString& BiasRoot, float InflateCm=0.f);
	UPROPERTY(Transient) TMap<TObjectPtr<class UMaterialInstanceDynamic>, TObjectPtr<class UMaterialInstanceDynamic>> BiasInstanceOf;
	UPROPERTY(Transient) TMap<TObjectPtr<class UMaterialInstanceDynamic>, TObjectPtr<class UMaterialInstanceDynamic>> BiasOriginalOf;
	TSet<FString> BiasParentMissing;
	TMap<TWeakObjectPtr<class UMaterialInstanceDynamic>,FKKLitSnapshot> BiasSnapshots; // KKLitSync.h
	// A _Bias instance's main_alpha depth pass (on <bias root>/M_ForgeAlphaTranslucent_Bias_Depth): the bias instance's
	// values when last copied over, so a moved value (her clothes' alpha, the view bias) reaches the pass too.
	TMap<TWeakObjectPtr<class UMaterialInstanceDynamic>,FKKLitSnapshot> BiasDepthSnapshots;
	// Insertion depth within the current pose. Authored vagina.open only; bone
	// spread is used when that morph is absent. Range is owned by paired playback.
	void DriveVaginaOpening(const AKKPreviewActor& Male, float& RangeMin, float& RangeMax, bool& bRange);
	void CloseVaginaOpening();
	void ResolveVaginaMorph();
	int32 VaginaMorphPart=INDEX_NONE;
	FName VaginaMorphName;
	bool bVaginaMorphResolved=false;
	bool bVaginaOpeningLogged=false;
	// How open she is (0..1), set by whoever knows he is in her (the one-on-one H scene, UOKHScenePanel::BulgeBelly):
	// DriveVaginaOpening uses it instead of its own guess from his tip. Below 0: its own guess.
	float VaginaOpenOverride=-1.f;
	TMap<FName, FTransform> RigidNeutralBones;
	// Every leader bone at the same load-time capture, so an exact-slot
	// accessory can adopt its socket's neutral without a mid-animation capture.
	TMap<FName, FTransform> RigidNeutralAllBones;
	TMap<FName, FMatrix> CpuRigidNeutralBones;

	// Rebuild edited body vertex buffers while retaining materials and playback.
 bool RefreshEditorGeometry();
	void RefreshSkinnedDisplay();
	void RefreshRuntimeAccessories();
	/** The two halves of RefreshRuntimeAccessories: the session read on the game thread, and the conversion, generation
	 *  and upload from copies, which the pair runs after launching its next solve (ok.Anim.PairSplitDisplay). */
	void PrepareRuntimeAccessories();
	void FinishRuntimeAccessories();
	TPimplPtr<struct FKKAccessoryStreamFrame> PendingStreams;
    // Refresh CPU query vertices from the already solved native pose without
    // publishing CPU render streams over an installed GPU generation.
    void EnsurePrivateGpuQueryGeometry(UProceduralMeshComponent* Component=nullptr,int32 Section=INDEX_NONE);
    void PreparePrivateGpuQueryGeometry(TConstArrayView<UProceduralMeshComponent*> Components);
    bool QueryPrivateGpuSurfaceVertices(UProceduralMeshComponent* Component,int32 Section,TConstArrayView<int32> Vertices,TArray<FVector>& Out) const;
    bool CapturePrivateGpuSurface(UProceduralMeshComponent* Component,int32 Section,struct FKKPrivateGpuSurfaceView& Out) const;
    void SkinPrivateDisplay();
    bool UpdatePrivateGpuDisplay(FKKLoadedPart& Part,bool AllowPrepare,TArray<FKKGpuStreamSectionRequest>& Requests);
    void PreparePrivateGpuDisplayPoses();
    bool bNativeSkinReady=false;
    /** Publishes where this character's skeleton space sits in the world to the PhysX secondary dynamics (every pose update). */
    void PublishPhysicsFrame() const;
    /** Gives the FleX cloth the simple collision of the scene round her (ok.ClothScene), every few frames. */
    void PublishFlexScene();
    uint64 FlexSceneGroup=0;int32 FlexSceneCountSent=-1,FlexSceneCountdown=0,FlexSceneNoSimple=0;FTransform FlexSceneFrame;
    static bool ApplyPairedFrameWithDisplay(AKKPreviewActor& Female,AKKPreviewActor& Male,float Time,float Delta,
        const FString& State,const FString& FemaleMotion,const FString& MaleMotion,FString& Error);
    /** The GPU-owned parts of a pair, when ApplyPairedFrameWithDisplay would solve it with the GPU path only (a Rust call
     *  that can run off the game thread, AKKPairedPlayback); marks both displays stale for the frame it will show. */
    static bool PairedFrameGpuParts(AKKPreviewActor& Female,AKKPreviewActor& Male,TArray<int32>& FemaleParts,TArray<uint64>& FemaleRevisions,
        TArray<int32>& MaleParts,TArray<uint64>& MaleRevisions);
	void CaptureRigidFollowerNeutral();
	// 私有 rig（Rust 每帧作答）那条刚性跟随；回传真的套到了几个 part。
	int32 ApplyRigidFollowersFromSession();
	/// **刚性跟随的那把不变量尺**（2026-12-11）：这个 part 的 component 原点
	/// （**网格上的一个材料点**，不是包围盒）在**跟随骨的局部座标系**里的位置，公分。
	/// 包围盒中心会随姿势变形 ⇒ 它对骨的距离不是不变量（见 Docs/MEASUREMENT_RULES.md）；
	/// **而这一个量在跟随正确时，跨帧与跨载入都应该恒定。**
	/// **同一根骨、两个取样时刻**（2026-12-11 第三候选）：
	/// `ApplyRigidFollowersFromSession` 算 delta 时用的那一份骨矩阵，存下来。
	/// 尺读到的是**报告那一刻**的骨矩阵 ⇒ 若那根动态骨在两刻之间动了，
	/// **尺量到的「漂」就是两个时刻的差，而不是跟随的误差。**
	TMap<FName, FMatrix> LastRigidFollowBoneWorld;
	bool RigidFollowLocalOffset(const FKKLoadedPart& Part, FVector& OutLocalCm) const;
	/// 同上，而用 `LastRigidFollowBoneWorld` 那一份骨矩阵（apply 当时用的）。
	bool RigidFollowLocalOffsetStored(const FKKLoadedPart& Part, FVector& OutLocalCm) const;
	/// 同一个点、同一份骨矩阵，而参考系用**完整矩阵的逆**（不经过 `FTransform`，所以不丢 shear）。
	bool RigidFollowLocalOffsetStoredExact(const FKKLoadedPart& Part, FVector& OutLocalCm) const;
	void UpdateRigidFollowers();
	void SyncMouthPose();
	/** The pair's display work that reads nothing of the session (ok.Anim.PairLateDisplay): her face parts' pose and the
	 *  thigh jiggle's morph uploads, held while GKKDeferLateDisplay and done here, after the next solve is launched. */
	void FinishLateDisplay();
	bool bLateMouthPending=false;
	TArray<TFunction<void()>> LateDisplay;
	/** Work that reads nothing of the session (a morph upload): held for FinishLateDisplay while the pair is between its
	 *  display and the launch of its next solve with the late display on (the H scene's reads, OnSessionsIdle), else now. */
	void RunLate(TFunction<void()> Do){if(GLateDisplayWindow)LateDisplay.Add(MoveTemp(Do));else Do();}
	static bool GLateDisplayWindow;
	// Defer display rebuilds while native face setters still update their state.
	void BeginFaceDisplayUpdate() { ++FaceDisplayBatchDepth; }
	void EndFaceDisplayUpdate();
	int32 FaceDisplayBatchDepth = 0;
	bool bFaceDisplayPending = false;
	void ApplyMouth();
	void InitializeFaceControls();
	void ApplyPoseFrame(float DeltaSeconds,bool bAdvanceAnimation=true);
	/** ApplyPoseFrame in two halves for an owner posing many actors: the native solve (any thread, one actor per thread;
	 *  false: this pose needs ApplyPoseFrame on the game thread instead), then the display on the game thread. */
	bool SolveScenePose(float DeltaSeconds,bool bAdvanceAnimation);
	void FinishScenePose();
	bool bPendingSceneDisplay=false,bPendingSceneFaceCurves=false,bPendingSceneFailed=false;
	TMap<FString,float> PendingSceneFaceCurves;
	/** SolveScenePose's time so far (diagnostics: OKStudio.PerfKStudio). */
	double SceneSolveTotalMs=0.;int32 SceneSolveSamples=0;
	/** This actor's place in the toon shadow capture turns (ok.ShadowCaptureStagger). */
	uint32 ShadowCapturePhase=MAX_uint32;
	// The frame whose private GPU palettes SolveScenePose already read on its worker (RefreshRuntimeAccessories then skips the read).
	uint64 GpuPosesPreparedFrame=MAX_uint64;
	// ok.ClothGpu 2: this frame's skin field for ClothCover.usf, read once for all her garments.
	uint64 ClothFieldFrame=MAX_uint64;TSharedPtr<const TArray<uint32>,ESPMode::ThreadSafe> ClothField;
	bool AuditBodyDynamicsDisplay(const FString& TracePath, bool bExternal = false);
	bool AuditStudioPVDisplay();

	UPROPERTY(BlueprintReadOnly, Category = "OpenKoikatsu")
	TArray<FString> MissingMods;

	UPROPERTY(BlueprintReadOnly, Category = "OpenKoikatsu")
	TArray<FString> MappedSliders;

	UPROPERTY(BlueprintReadOnly, Category = "OpenKoikatsu")
	TArray<int32> UnmappedFace;

	UPROPERTY(BlueprintReadOnly, Category = "OpenKoikatsu")
	TArray<int32> UnmappedBody;

	UPROPERTY(BlueprintReadOnly, Category = "OpenKoikatsu")
	TArray<float> ShapeFace;

	UPROPERTY(BlueprintReadOnly, Category = "OpenKoikatsu")
	TArray<float> ShapeBody;

	bool bLoadBodyHeadOnly = false;
    bool bPreserveSourceWorld=false;
    // Shown scaled or lifted by a style (the H scene): the two of a pair still share this origin. Unset, the actor itself.
    bool bPairOriginSet=false;FTransform PairOrigin;
    FTransform PairFrame() const{return bPairOriginSet?PairOrigin:GetActorTransform();}

	UPROPERTY()
	TArray<FKKLoadedPart> Parts;

	// Per-actor scratch streams retain capacity between animation frames.
	// UpdateMeshSection copies them into its own render command before reuse.
	TArray<TArray<FVector>> RuntimeMutableVertices, RuntimeMutableNormals;
	TArray<TArray<FProcMeshTangent>> RuntimeMutableTangents;

	UPROPERTY()
	TArray<TObjectPtr<UTexture2D>> LoadedTextures;
    UPROPERTY() TArray<TObjectPtr<class UMaterialInstanceDynamic>> CookedRoleMaterials;
    // Progress of the shared-parent instances while a load builds them over several batches (KKPreviewRuntimeMaterials.inl).
    TSharedPtr<struct FOKCookedRoleBuild> CookedRoleBuild;
    UPROPERTY() TArray<TObjectPtr<class UMaterialInstanceDynamic>> CookedRoleOutlines;
    // The head instances on their _Flat parents (ok.FaceFlatten): given the head and the camera every tick.
    TArray<TWeakObjectPtr<class UMaterialInstanceDynamic>> FlatFaceMaterials;FKKFaceFlattenState FlatFaceState;
    // Eyes, eyelines and eyebrows mixed with her hair (KKPreviewRuntimeMaterials.inl): their instances on the
    // <Parent>_Fg parents (her hair meshes draw into custom depth / stencil ForegroundStencil),
    // and what UpdateForegroundHair last saw (component count, ok.ForegroundThrough / ok.ForegroundNear).
    TArray<TWeakObjectPtr<class UMaterialInstanceDynamic>> ForegroundFaceMaterials;TSet<int32> ForegroundHairParts;
    TSet<TWeakObjectPtr<class UMaterialInstanceDynamic>> ForegroundBrowMaterials;
    bool bForegroundEyesEnabled=true,bForegroundBrowsEnabled=true;
    uint8 ForegroundStencil=0;int32 ForegroundSeenComponents=-1;float ForegroundSeenThrough=-1.f,ForegroundSeenNear=-1.f;
    void SetMakerFaceForeground(bool bEyes,bool bBrows);
    void UpdateForegroundHair();
    // The occlusion depth the _Fg parents ask "is the thing in front of this eye really hair?" with
    // (__OK_ForegroundOcclusion): her own body from the player camera with her hair left out, so an eye shows through
    // hair but not through a thigh. Distance alone cannot tell those apart (Docs/FOREGROUND_EYES_NEAR.md).
    TArray<TWeakObjectPtr<class UPrimitiveComponent>> ForegroundOccluders;
    TWeakObjectPtr<class UTextureRenderTarget2D> ForegroundDepth;
    TWeakObjectPtr<class USceneCaptureComponent2D> ForegroundCapture;
    int32 ForegroundOccluderEpoch=0,ForegroundSeenOccluderEpoch=-1,ForegroundSeenOcclusionOn=-1;
    void UpdateForegroundCapture();
    /** Sets a vector parameter (a Unity uniform such as _WorldSpaceLightPos0) on every shared parent instance of this
     *  actor, outlines included; instances without it are left alone. */
    void SetSharedVectorParameter(FName Name, const FLinearColor& Value);
    void SetSharedTextureParameter(FName Name,UTexture* Value);
    void SetToonShadowLight(const FVector& WorldTowardsLight, float ShadowStrength);
    /** True when every renderer with a recorded Unity layer (component tag OKLayer<n>) is on a layer outside LayerMask
     *  (a light with that culling mask does not reach this actor); false without recorded layers. */
    bool IsOutsideLayerMask(uint32 LayerMask) const;
    void BindSourceReflectionProbes(TFunctionRef<UTexture*(int32,FLinearColor&)> Resolve);

	UPROPERTY()
	TObjectPtr<USceneCaptureComponent2D> ToonShadowCapture;
	UPROPERTY()
	TArray<TObjectPtr<UTextureRenderTarget2D>> ToonShadowTargets;
	// Studio map cameras drawing into a RenderTexture (okmodel_view::mark_render_texture), by the prefab's camera index:
	// captured when built and then every ok.RenderTextureInterval seconds (not every frame).
	UPROPERTY()
	TMap<int32, TObjectPtr<USceneCaptureComponent2D>> RenderTextureCaptures;
	FTSTicker::FDelegateHandle RenderTextureTicker;
	/** Screen parts sampling a RenderTexture another object's camera draws (a Studio screen item; okmodel_view `_OKRTShared`):
	 *  the RenderTexture's key and size, and the screen's material ("Screen" is black until the scene gives it a target). */
	struct FSharedRenderTextureScreen
	{
		int32 Key = 0;
		FIntPoint Size = FIntPoint(0, 0);
		TWeakObjectPtr<UMaterialInstanceDynamic> Material;
		TWeakObjectPtr<UPrimitiveComponent> Component;
	};
	TArray<FSharedRenderTextureScreen> SharedRenderTextureScreens;
	/** Mirror parts (Unity's FX/MirrorReflection shaders: a script draws the scene mirrored in the part's plane into
	 *  _ReflectionTex, sampled at the screen position): the part's material ("_ReflectionTex" is black until the scene gives
	 *  it a capture) and its plane in component space (a point on it and its front normal). */
	struct FMirrorPart
	{
		TWeakObjectPtr<UMaterialInstanceDynamic> Material;
		TWeakObjectPtr<UPrimitiveComponent> Component;
		FVector LocalPoint = FVector::ZeroVector;
		FVector LocalNormal = FVector::UpVector;
	};
	TArray<FMirrorPart> MirrorParts;
	/** Blended parts outside characters (translucent, additive, modulate), with the material's Unity render queue and
	 *  whether its shader writes depth (ZWrite On). Unity's depth test keeps a later part from covering a nearer
	 *  depth-writing one drawn before it; UE's blended parts write no depth, so the scene ranks them in Unity's draw
	 *  order for their materials' test (OKAddUnityTranslucentDepthTest). */
	struct FBlendedPart
	{
		TWeakObjectPtr<UPrimitiveComponent> Component;
		int32 Queue = 3000;
		bool bZWrite = false;
		/** The source renderer (numbered within the actor; -1 unknown) and the part's submesh in it: Unity sorts a
		 *  renderer's submeshes as one object and draws them in submesh order. */
		int32 Renderer = -1;
		int32 Submesh = 0;
	};
	TArray<FBlendedPart> BlendedParts;
	/** A host ranks these parts with everything else it shows (OK Studio's scene sets it each time it gathers them). */
	bool bBlendedPartsRankedByHost = false;
	/** Without a host, an actor with a depth-writing blended part ranks its own (the card reader: C087's qipao, given
	 *  main_item_studio_alpha by Material Editor, hides the garter stockings drawn after it). The ranks last given. */
	TMap<TWeakObjectPtr<UPrimitiveComponent>, int32> OwnBlendedRanks;
	FVector OwnBlendedRankEye = FVector(TNumericLimits<double>::Max());
	void RankOwnBlendedParts();
	/** The parts Unity's camera depth texture holds (opaque up to queue 2500, and StylizedWater, which writes it at 2500):
	 *  the scene draws them into custom depth, which then stands in for that texture (what lies behind an absent part). */
	TArray<TWeakObjectPtr<UPrimitiveComponent>> DepthTexturePresentParts;
	/** A part's material reads Unity's depth texture (StylizedWater's depth): the scene draws the present parts for it. */
	bool bReadsUnityDepthTexture = false;
	UTextureRenderTarget2D* RenderTextureFor(FOkSession& Source, int32 PartIndex);
	void StopRenderTextureCaptures();
	UPROPERTY()
	TArray<TObjectPtr<UMaterialInstanceDynamic>> ToonShadowMaterials;
	int32 ToonShadowReadIndex = 0;
    int32 ToonShadowBoundIndex = INDEX_NONE;
    int32 ToonShadowBoundMaterialCount = 0;
    void BindToonShadowTarget(int32 Index);
    void UpdateToonShadowProjection();
	FVector ToonShadowCenter = FVector(0.f, 0.f, 90.f);
	FVector ToonShadowLightDir = FVector(-0.25f, 0.85f, 0.45f);
	FVector ToonShadowRight = FVector::RightVector;
	FVector ToonShadowUp = FVector::UpVector;
	float ToonShadowWidth = 260.f;
	float ToonShadowStrength = 0.f;
	bool bExplicitToonShadowLight = false;
	FVector ToonShadowAppliedCenter = FVector(NAN);
	FVector ToonShadowAppliedLightDir = FVector::ZeroVector;
	float ToonShadowAppliedWidth = -1.f;
	float ToonShadowAppliedStrength = -1.f;
	int32 ToonShadowAppliedMaterialCount = 0;

	bool bAnimLoop = false;
	// Game sampler elapsed time is never wrapped by the base layer duration.
	// Each source state owns its loop/clamp and independent layer epoch.
	float AnimPhase = 0.f;
    float AnimationPlaybackSpeed = 1.f;
	FKKAnimationReadyClock AnimationReadyClock;
	bool bWorldPoseTick=false;
	float WorldPoseDelta=0.f;
	// Measured actor work, excluding rendering and asynchronous clip loading.
	double AnimationTickTotalMs=0.,AnimationTickMaxMs=0.;
	uint64 AnimationTickSamples=0;
	// Fixed 1 ms bins; last bin includes all ticks >=255 ms. No growing history.
	uint64 AnimationTickHistogram[256]{};
	uint64 AnimationUploadedVertices=0,AnimationSkippedVertices=0;
	bool AuditAnimatorElapsedClockDisplay();
	bool AuditAnimatorTriggerDisplay();
	bool AuditAnimatorLayerFadeDisplay(const FString& Source);
	bool AuditAnimatorParallelFadeDisplay(const FString& Source);
	bool AuditAnimatorCrossFadeDisplay(const FString& Source,const FString& Destination);
	float AnimDuration = 1.f;
	bool bGameAnimLooping = true;
};
