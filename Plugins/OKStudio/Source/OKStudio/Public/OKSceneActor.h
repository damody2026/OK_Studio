#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "OKSceneDocument.h"
#include "UObject/StrongObjectPtr.h"
#include "OKSceneActor.generated.h"

class FQueuedThreadPool;
class AKKPreviewActor;
class UCameraComponent;
class ULightComponent;
class UStaticMeshComponent;
class UTexture2D;

/**
 * Shows an OK scene document in a world (game or editor preview): characters from OK cards and items from OK base
 * library models as preview actors, lights and cameras as components. Sync() follows the document; objects whose
 * content changed are rebuilt, others only move.
 */
UCLASS()
class OKSTUDIO_API AOKSceneActor : public AActor
{
	GENERATED_BODY()

public:
	AOKSceneActor();

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "OK Studio")
	TObjectPtr<UOKSceneDocument> Document;

	/** Level Sequence / Movie Render Queue: the scene as .okscene JSON. With it the actor shows the scene on its own
	 *  (no OK Studio around it): its document is built from the JSON and posed at SequenceTime. */
	UPROPERTY(EditAnywhere, Category = "OK Studio")
	FString SceneJson;

	/** The scene timeline time shown (an exported sequence keys it from 0 to the scene length). */
	UPROPERTY(EditAnywhere, Interp, Category = "OK Studio")
	float SequenceTime = 0.f;

	/** Shows SequenceTime of the SceneJson scene (builds it the first time): timeline keys, character animations. */
	void ShowSequenceTime();

	/** Brings the world in line with the document. Errors of objects that could not be shown go to Errors. */
	UFUNCTION(BlueprintCallable, Category = "OK Studio")
	void Sync();

	/** Releases the complete previous scene before a replacement is built. */
	void ReleaseScene();

	/** Objects built per Sync (one frame); the rest are built on the following Ticks. */
	int32 BuildsPerFrame = 24;

	/** Whether some document objects are not built yet (a large scene being built over several frames). */
	bool HasPendingBuilds() const { return bBuildsPending; }
	/** Of the prepared characters, those whose worker has not finished. Public beside HasPendingBuilds because
	 *  waiting for a character to be rebuilt needs BOTH: that flag does not cover a session still opening on a
	 *  worker, so a wait on it alone returns while the old character is still the one in the scene. */
	int32 OpeningCharacters() const;
	/** Builds map No over the next frames, hidden, with the shown map still up; SyncMap then shows it at once (U258). */
	void PrepareMap(int32 No);
	/** A slice of that; true when the map is ready for Document->Map. */
	bool ContinueMapPrepare();
	void StopMapPrepare();
	/** The map being prepared, or -1. */
	int32 PreparingMap() const;
	/** A scene being opened: its characters open on a worker and load a part a frame instead of stopping the picture. */
	bool bProgressiveBuild = false;
	/** Objects still waiting for their turn to build. */
	int32 PendingBuilds() const { return BuildsLeft; }

	/** Scene load timings in milliseconds, for OKStudio.ProfileSceneLoad; reset when a scene starts to load. */
	struct FLoadStats
	{
		/** Game-thread Build() time by object kind. */
		double CharacterBuildMs = 0., ItemBuildMs = 0., OtherBuildMs = 0.;
		/** Worker time opening character sessions (overlaps the frames). */
		double CharacterOpenMs = 0.;
		/** Game-thread slices of ContinueSessionLoad and of the map's prepare. */
		double CharacterContinueMs = 0., MapContinueMs = 0.;
		/** Where an item's Build() time goes: its catalogue model, the Rust open, the Unreal spawn, and the two
		 *  model-only queries after it (the prefab's root transform and its render cameras). */
		double ItemModelMs = 0., ItemOpenMs = 0., ItemSpawnMs = 0., ItemNodeWorldMs = 0., ItemCamerasMs = 0.;
		/** Worker time opening item sessions ahead of their frame (overlaps the frames, unlike ItemOpenMs). */
		double ItemOpenWorkerMs = 0.;
		/** All the game-thread time inside Sync(), and the part of it spent wiring render textures. */
		double SyncMs = 0., WireMs = 0.;
		/** The parts of Sync()'s walk over every object that are not Build(): deciding whether the object still shows
		 *  the same content (SameContent), working out its world transform and whether it shows, and setting those on
		 *  the preview and the component. A loading scene walks all of its objects every frame, so these are paid by
		 *  the objects already built as well (5867 items: 62 s in Sync of which 23 s in Build). */
		double SyncSameMs = 0., SyncWorldMs = 0., SyncPlaceMs = 0.;
		/** Sync's per-object pass over what is already applied to each object (morph overrides, live material edits,
		 *  lights, effects). It runs for every object of the scene every Sync, and nothing timed it before. */
		double SyncLiveMs = 0.;
		/** SyncMap() once per Sync, the gate that asks whether an item's session is ready (PrepareItem, asked for every
		 *  unbuilt item every Sync), and the per-object loop as a whole. SyncMs minus SyncLoopMs minus SyncMapMs is
		 *  what Sync spends outside the loop. */
		double SyncMapMs = 0., SyncGateMs = 0., SyncLoopMs = 0.;
		/** Where SyncGateMs is, measured on the 8806-object scene (5867 items, ~1200 Syncs, cold, 2026-11-20): of
		 *  11 590 ms, SyncGateSpawnMs was 11 036 and the rest of SyncGateOpenMs 102, ItemPrepareKey 208 and
		 *  ItemModel 15. So it is not the gate being asked: 4.32M calls, 4.31M of them turned away by the caps, cost
		 *  about 0.2 s between them (~50 ns of map lookup each). It is the 5867 opens, at 1.88 ms each, and that is
		 *  one AsyncThread per item: the engine creates a 4 MB OS thread and waits for it to start running (Async.h,
		 *  FRunnableThread::Create), which on a machine already running eight decode workers is milliseconds.
		 *  Before changing any of this, read those five fields again on the build in hand. */
		double SyncGateModelMs = 0., SyncGateKeyMs = 0.;
		/** Starting one item's open: the whole block (its build JSON a second time for the worker, the shared state,
		 *  the thread, the map) and, inside it, only the AsyncThread call. With the count of opens started. */
		double SyncGateOpenMs = 0., SyncGateSpawnMs = 0.;
		int32 GateCalls = 0, GateCapped = 0, GateKeys = 0, GateOpens = 0;
		/** How many kinds the item spawns actually were, counted at the spawn itself (one count per item that
		 *  SpawnPreview returned an actor for, so these are the spawns ItemSpawnMs measured, not what the
		 *  document holds). Three ways of saying "the same item", from crudest to strictest:
		 *  SpawnModels by source model and prefab (what a shared mesh would have to be keyed on), SpawnSessions
		 *  by that plus the build options that change the meshes (ItemPrepareKey: FK, Material Editor shader and
		 *  renderer edits, bone overrides), and SpawnVisuals by that plus the colours and material parameters
		 *  applied at the spawn (what sharing a material instance as well would have to be keyed on). Kept only
		 *  while ok.Studio.SyncDetailTimers is on. */
		TMap<FString, int32> SpawnModels, SpawnSessions, SpawnVisuals;
		int32 Spawns = 0;
		/** ItemSpawnMs split in two: asking Unreal for the actor and its setup, and LoadSession -- the meshes,
		 *  materials and textures built from the opened item. Only the second part is what identical items could
		 *  share; the first is one actor per item whatever is shared. */
		double ItemSpawnActorMs = 0., ItemSpawnLoadMs = 0.;
		int32 Characters = 0, Items = 0, Others = 0;
		/** Syncs in all, and those that built nothing because every character was still opening. */
		int32 Syncs = 0, StarvedSyncs = 0;
	};
	FLoadStats LoadStats;
	/** What ok.Studio.SyncDetailTimers said when this Sync started: the per-item timers inside the gate read it from
	 *  here rather than asking the cvar once per item. */
	bool bSyncDetailTimers = false;
	/** Instrument self-test (2026-11-19, OK_SELFTEST_SYNC_WORLD_SLEEP_MS): this actor has taken its one injected
	 *  pause inside the section sync_world_ms times. One per actor, which is one per loaded scene. */
	bool bSelfTestSlept = false;

	/** Advances character animations (seconds). */
	UFUNCTION(BlueprintCallable, Category = "OK Studio")
	void AdvanceAnimations(float DeltaSeconds);
    /** Evaluates character poses and secondary motion once; holding the clip phase does not freeze cloth. */
    void AdvanceCharacterFrames(float DeltaSeconds, bool bAdvancePhase);
    /** Evidence capture holds the saved animation phase while rendering settles. */
    bool bPauseAnimations = false;
    /** The characters stand still (the chara.pause command, SetFrozen): no look, pose, physics or face clock step at all,
     *  as the card reader's pause turns its actor's tick off. Two shots of the same setting then match pixel for pixel; edits
     *  made meanwhile show when it is resumed. bPauseAnimations only holds the clip phase and lets cloth settle. */
    bool bFrozen = false;
    /** Freezes or resumes the characters: bFrozen, and their own actor tick (the face clock that blinks them and their
     *  shadow capture run there), turned back on for those that had it. */
    void SetFrozen(bool bFreeze);
    /** The characters whose actor tick SetFrozen turned off. */
    TArray<TWeakObjectPtr<AKKPreviewActor>> FrozenTicking;
    /** True when UOKStudioGame drives character animation time from TimelineTime / AudioMasterClock (even without keyframe tracks). */
    bool bTimelineDriven = false;
	/** Poses a character's animation at `Time` seconds of the scene timeline (its own start time and speed applied). */
	void SetAnimationTime(int32 Id, float Time);
	/** The next Sync builds the object again (after something changed its preview outside the document). */
	void Rebuild(int32 Id);
	/** Plays another Studio animation (OK animation library) on a shown character in place, without building it again;
	 *  the document object follows. */
	/** Plays an .okanim file on the live character (no rebuild); false when it is not shown or the file does not play. */
	bool SetCharacterAnimFile(int32 Id, const FString& File, FString& OutError);
	bool SetCharacterAnimation(int32 Id, int32 Kind, int32 Group, int32 Category, int32 No, FString& OutError, const FOKSceneMotionFade* Fade = nullptr);
	/** Records an active live .vmd source for a character so rebuilding (outfit / shoe on-off) re-solves ShoesDetect. */
	void SetActiveVmdSource(int32 Id, const FString& VmdFile, const FString& OkAnimRelPath);

	/** The preview actor showing a character or item object. */
	AKKPreviewActor* PreviewOf(int32 Id) const;
	/** The Studio controls (option1, option2, pattern) a shown character's H motion blends along and the values its
	 *  player has (empty: a plain clip). */
	TArray<TPair<FString, float>> BlendControlsOf(int32 Id) const;
	/** Where a shown character's motion is now: seconds played (looping motions wrap) and the motion's length (0: unknown).
	 *  False when it plays no motion. */
	bool PlayTimeOf(int32 Id, float& Seconds, float& Length) const;
	/** The shown objects' preview actors (characters and items; not the map). */
	TArray<AActor*> ObjectPreviews() const;
	USceneComponent* ComponentOf(int32 Id) const;
	/** Camera component of the active camera object, if any. */
	UCameraComponent* ActiveCamera() const;

	/** Per object id: why it could not be shown. */
	TMap<int32, FString> Errors;

	/** The scene map (Document->Map), if shown; MapError when it could not be. */
	AKKPreviewActor* MapPreview() const { return ShownMapPreviews.Num() ? ShownMapPreviews[0].Get() : nullptr; }
	int32 MapPartCount() const;
	/** World bounds of every shown part of the map (its desks, shelves, walls), to keep new characters out of them. */
	void MapPartBounds(TArray<FBox>& Out) const;
	/** The triangles (three points each, world) of the meshes inside Box: of the map, or of item Item when it is one. */
	void ChairMesh(const FBox& Box, int32 Item, TArray<FVector>& Out) const;
	/** What the scene's time of day does on this map, for the status line: a time the map lacks, a lightmapped map, the
	 *  sun's height and colour (U128: picking 夕 showed no change and said nothing). Empty without a map. */
	FString MapTimeNote() const;
	FString MapError;

	virtual void Destroyed() override;
	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Reason) override;
	virtual void OnConstruction(const FTransform& Transform) override;
	virtual void Tick(float DeltaSeconds) override;
	virtual bool ShouldTickIfViewportsOnly() const override { return true; }

	/** Where the scene is viewed from (game viewer / editor viewport camera); characters looking at the camera use it. */
	FVector ViewLocation = FVector::ZeroVector;
	bool bHasViewLocation = false;
	/** Eyes and neck of every shown character towards the view or their look point (each tick). */
	void UpdateLooks(float DeltaSeconds, bool bApplyStaticPose = true);
	/** Moves objects hung on character bones (and what hangs under them) to the bones' current pose. */
	void PlaceAttached();
	/** Studio's scene-root character light as the items' light: their shared parent instances'
	 *  _WorldSpaceLightPos0 and _LightColor0, written when the light changes. */
	void UpdateItemLighting();
	FLinearColor ItemLightDirection = FLinearColor(0.f, 0.f, 0.f, -1.f), ItemLightColor = FLinearColor(0.f, 0.f, 0.f, -1.f);
	/** The scene has had a light: from then on the characters' forward light follows the scene's lights (off when none is on). */
	bool bCharacterLightSeen = false;
	TSet<TWeakObjectPtr<AKKPreviewActor>> ItemsLit;
	/** The map/sky's full probe on characters and unlightmapped Standard surfaces: the sky pattern it was written for (-1: the
	 *  character display's own) and the characters that have it. */
	int32 AmbientSky = -1;
	int32 AmbientMap = -1;
	int32 AmbientTime = -2;
	TSet<TWeakObjectPtr<AKKPreviewActor>> AmbientLit;
	TMap<FName, FLinearColor> AppliedShaderGlobals;
	TSet<TWeakObjectPtr<AKKPreviewActor>> ShaderGlobalsLit;
	/** Stands the scene's background image (Post.Background) behind everything in the view `View` with horizontal field of
	 * view `Fov` (degrees), filling it like Studio's BackgroundCtrl; hidden without a background. */
	void PlaceBackground(const FTransform& View, float Fov, float Aspect = 16.f / 9.f);
	/** The sky pattern the dome shows (-1 none; 1000 and up: a map's own sky). */
	int32 ShownSkyPattern() const { return SkyShown; }

	/** Directory of the OK base library (items). */
	static FString LibraryDirectory();
	/** Shows or hides the scene's frame picture (a screenshot without it); it stays hidden only until shown again. */
	void SetFrameShown(bool bShown) { if (Frame.Plane.IsValid()) Frame.Plane->SetVisibility(bShown && Frame.Texture.IsValid()); }
	/** The library model and prefab an item shows (its catalogue entry's, or its own). */
	static bool ItemModel(const FOKSceneItem& Item, FString& OutModel, FString& OutPrefab, FString& OutError);

	/** One ok-extract `properties_apply` request's worth of a character's appearance edits. */
	struct FAppearanceGroup { TArray<TSharedPtr<FJsonValue>> Ops, Edits; };
	/** A character's `AppearanceOps` cut into the requests it takes, in order (false with the reason in `OutError`
	 *  for text that is not an array of objects).
	 *
	 *  **Not everything fits in one request, and ok-extract says so by refusing**: 換飾品（`accessory_change`）
	 *  與 複製／轉移（`accessory_transfer`／`accessory_copy`）**各自要單獨送出**
	 *  （`appearance.rs`「換飾品要單獨送出」／「飾品複製／轉移要單獨送出」），因為每一個都重寫一整槽；
	 *  而一般的 op 與逐欄 edits 是同一個請求裡的正常情形。一個角色會兩種都有 —— 挑了件，再調它的位移 ——
	 *  所以這一支按順序切成幾趟，每一趟都是那邊收得下的形狀，而不是讓第二種存在就整個角色開不起來。
	 *  每一組上限 64 筆（`accessory_ops::changes`／`moves` 超過就回「動作清單數量錯誤」）。 */
	static bool AppearanceOpGroups(const FString& Json, TArray<FAppearanceGroup>& OutGroups, FString& OutError);

private:
	/** A picture shown in the view (background or frame): its plane, texture and the file shown. */
	struct FScenePicture
	{
		TStrongObjectPtr<UStaticMeshComponent> Plane;
		TStrongObjectPtr<UTexture2D> Texture;
		FString Shown;
	};
	FScenePicture Background, Frame;
	/** Studio's sky: a dome around the view with the pattern's material (OKStudioSky), and the pattern shown (-1 none). */
	TStrongObjectPtr<UStaticMeshComponent> SkyDome;
	int32 SkyShown = -1;
	void PlaceSky(const FTransform& View);
	/** The shown items' sky dome parts (OKSkyDome), found again after the shown objects change. */
	TArray<TWeakObjectPtr<UPrimitiveComponent>> SkyDomeParts;
	/** The shown items' blended parts (AKKPreviewActor::BlendedParts), ranked every frame in Unity's draw order for their
	 *  materials' depth test (RankBlendedParts); Rank is what each was last given. */
	struct FRankedPart
	{
		TWeakObjectPtr<UPrimitiveComponent> Part;
		int32 Queue = 3000;
		bool bZWrite = false;
		int32 Renderer = -1;
		int32 Submesh = 0;
		int32 Rank = -1;
		/** Its own sort priority when first seen (OKSceneActor adds its queue's place to it). */
		int32 BasePriority = 0;
	};
	TArray<FRankedPart> BlendedParts;
	void RankBlendedParts(const FVector& Eye);
	/** The shown objects' and map's parts Unity's camera depth texture holds (AKKPreviewActor::DepthTexturePresentParts):
	 *  while something reads that texture (SunShafts, StylizedWater) they draw into custom depth (stencil 0, below every
	 *  blended part's rank), which stands in for it (OKStudioPost, the water's depth). */
	TArray<TWeakObjectPtr<UPrimitiveComponent>> DepthTexturePresentParts;
	bool bDepthTextureMarked = false;
	/** A shown item reads Unity's depth texture itself (AKKPreviewActor::bReadsUnityDepthTexture: StylizedWater). */
	bool bDepthTextureReaders = false;
	void MarkDepthTexture();
	void EnableCustomDepthStencil();
	bool bCustomDepthStencil = false;
	FVector RankEye = FVector(NAN);
	bool bSkyDomesDirty = true;
	bool bBuildsPending = false;
	int32 BuildsLeft = 0;
	/** Previews destroyed since the last forced garbage collection. */
	int32 ReleasedSinceCollect = 0;
	float ShownSequenceTime = -1.f;
	/** GFrameCounter of the last Sync that built an object. */
	uint64 LastBuildFrame = 0;
	/** Item opens in flight, counted once a frame instead of once per unbuilt item (see PrepareItem), and the frame
	 *  the count belongs to. */
	uint64 OpeningItemsFrame = 0;
	int32 OpeningItems = 0;
	/** t.MaxFPS as it was before a loading scene capped it (-1: not capped). See SetLoadThrottle. */
	float SavedMaxFps = -1.f;
	/** The viewport's bDisableWorldRendering as it was before a loading scene turned drawing off (-1: not touched). */
	int8 SavedWorldRendering = -1;
	/** While a scene builds, caps the frame rate (ok.Studio.LoadMaxFps) and/or stops drawing the world
	 *  (ok.Studio.LoadSkipDraw), and puts both back afterwards. A loading scene is paced by the workers that open its
	 *  items, and the game thread pays for drawing the half-built scene once per frame, so frames spent waiting cost
	 *  real time (2026-11-18: 80 ms each, 919 of them). */
	void SetLoadThrottle(bool bOn);

	struct FShown
	{
		EOKSceneObjectKind Kind = EOKSceneObjectKind::Folder;
		FOKSceneCharacter Character;
		/** The fade its player is built with (U236). */
		FOKSceneMotionFade Fade;
		FOKSceneItem Item;
		FOKSceneLight Light;
		/** The shown effect's id (another id rebuilds it; speed, intensity and colour apply in place). */
		FString Effect;
		/** The shown outside model (another file rebuilds it). */
		FOKSceneModel Model;
		TWeakObjectPtr<AKKPreviewActor> Preview;
		/** Studio's guide replaces the prefab root TRS; undo the root baked into model vertices. */
		FTransform RenderCorrection = FTransform::Identity;
		TWeakObjectPtr<USceneComponent> Component;
		/** Where the component sits in the object (a camera item's capture at its camera node); identity for the rest. */
		FTransform ComponentOffset = FTransform::Identity;
		/** A camera item's RenderTexture key (its capture is `Component`); 0 for the rest. */
		int32 RenderCameraKey = 0;
		float Time = 0.f;
		/** FK bones the preview currently has. */
		TArray<FOKSceneFkBone> AppliedFk;
		TArray<FOKSceneBoneTrs> AppliedBoneOverrides;
		TArray<FOKSceneMorphOverride> AppliedMorphOverrides;
		TArray<FOKSceneMaterialEdit> AppliedLiveMaterialEdits;
		TArray<FOKSceneIkTarget> AppliedIk;
		int32 AppliedFkPartsOff = 0, AppliedIkPartsOff = 0;
		float AppliedIkWeight = 1.f;
		/** The joint correction categories the preview session runs (-1: not set yet, the session runs all). */
		int32 AppliedJointCorrection = -1;
        TArray<FQuat> AppliedFixedNeck;
		/** Studio animation loaded from the OK animation library (kept alive while shown). */
		TStrongObjectPtr<UObject> StudioAnim;
		/** The Studio controls the shown animation blends along (player parameter I is control I), their defaults and
		 *  the values the player has. */
		TArray<FString> BlendControls;
		TArray<float> BlendDefaults, AppliedBlend;
		int32 AppliedHands[2] = { -1, -1 };
		float AppliedStyle = 0.f;
		float AppliedFaceStyle = 0.f;
		int32 AppliedStyleTuning = 0;
		bool bEyesTracking = false;
		bool bFixedEyesApplied = false;
		TArray<float> AppliedFixedEyes;
		int32 AppliedFixedEyesPattern = -1;
		bool bNeckLooking = false;
		/** The character's eye opening before the scene set one (-1: the scene never did). */
		float EyesOpenBefore = -1.f;
		bool bEyesManualBefore = false;
		float EyebrowsOpenBefore = -1.f;
		bool bEyebrowsManualBefore = false;
		/** PlaceAttached's placement generation this object was last placed at (static placements skip until it changes). */
		uint32 PlacedGeneration = 0;
	};
	/** Bumped when what static placements depend on may have changed (a sync, the scene actor moving). */
	uint32 PlaceGeneration = 1;
	FTransform PlacedActorTransform;
	TMap<int32, FShown> Shown;
	struct FActiveVmdSource
	{
		FString VmdFile;
		FString OkAnimRelPath;
	};
	TMap<int32, FActiveVmdSource> ActiveVmdSources;
	int32 ShownMap = -1;
	TArray<TWeakObjectPtr<AKKPreviewActor>> ShownMapPreviews;
	void SyncMap();
	// The map's time of day (SunLightInfo.Set): which time its parts show and its own sun light then.
	UPROPERTY(Transient)
	TObjectPtr<class UDirectionalLightComponent> MapSun;
	/** The part of the sun its shadows keep (Light.shadowStrength < 1), as a light that casts none: virtual shadow maps
	 *  ignore ShadowAmount (U271). Only while the map's sun has such a strength. */
	UPROPERTY(Transient)
	TObjectPtr<class UDirectionalLightComponent> MapSunFill;
	int32 ShownMapTime = -2;
	/** The times of day the map has (bit per time) and whether its light is baked into its lightmaps. */
	int32 MapTimes = 0;
	bool bMapSunBaked = false;
	/** The map sun as the items' forward light (Unity: the brightest directional light whose culling mask has the
	 *  item's layer; the map's own sun lights layer 11, where landscape items are authored): towards-light direction,
	 *  linear colour and culling mask (0: no sun). */
	FLinearColor MapSunItemDirection = FLinearColor::Black, MapSunItemColor = FLinearColor::Black;
	uint32 MapSunMask = 0;
	/** The map's own realtime lamps (ok_okmodel_map_lights) with the times of day they show at (0: always). */
	TArray<TPair<TWeakObjectPtr<class ULightComponent>, uint32>> MapLights;
	// The map's "..._water" lights (their linear colour and SunLightInfo times): they light Lux Water only.
	TArray<TPair<FLinearColor, uint32>> MapWaterLights;
	void AddMapLights(class AKKPreviewActor* Map, const FString& Model, const FString& Root);
	int32 ShownMapComponents = 0;
	FTransform ShownMapSunPlace;
	void ApplyMapTime(const FTransform& MapPlace);

	bool Build(const FOKSceneObject& Object, FShown& Out, FString& OutError);
	/** A character on its way in while a scene opens (U255). */
	struct FPreparedMap;
	TSharedPtr<FPreparedMap> PreparedMap;
	/** The opening scene's map is not ready yet: Sync goes on next frame. */
	bool bMapPending = false;
	/** Given up while their thread still opens: only the thread holds them up, not the frame. */
	TArray<TSharedPtr<FPreparedMap>> DroppedMaps;
	struct FPreparedCharacter;
	TMap<int32, TSharedPtr<FPreparedCharacter>> Prepared;
	/** How many character sessions may open on the workers at once (ok.Studio.CharacterOpensAhead). */
	static int32 CharacterOpensAhead();
	/** How long a frame may spend taking a character's or the map's session a step further while a scene opens
	 *  (ok.Studio.OpenSliceMs). The frames themselves cost 20 ms or more each, so small slices stretch the load. */
	static double OpenSliceSeconds();
	/** Objects one Sync may build (ok.Studio.BuildsPerFrame; 0 keeps BuildsPerFrame) and how long it may take. */
	static int32 ObjectBuildBudget();
	static double BuildSliceSeconds();
	/** An item whose session opens on a worker while the frames build the ones already open (F-sceneload: 634 items
	 *  cost a 21-character scene 9 of its 37 seconds in OpenOkModelFk on the game thread). */
	struct FPreparedItem;
	TMap<int32, TSharedPtr<FPreparedItem>> PreparedItems;
	/** The threads those opens run on, made when the first item opens and kept until EndPlay. One AsyncThread
	 *  per item was 11.0 of the 11.6 s of SyncGateMs on the 8806-object scene (1.88 ms a time: the engine
	 *  creates a 4 MB OS thread and waits for it to start running, which is milliseconds while eight decode
	 *  workers are on the machine). The pool is ItemOpensAhead threads of that same 4 MB stack, so as many
	 *  opens run at once as the cap allows; raising ok.Studio.ItemOpensAhead after the first item has opened
	 *  does not grow it, and the opens past its size queue instead of running. ok.Studio.ItemOpenPool 0 goes
	 *  back to a thread per item. An open writes into the session it holds, so EndPlay waits for them all
	 *  before this goes away. */
	FQueuedThreadPool* ItemOpenPool = nullptr;
	FQueuedThreadPool* ItemOpenThreads();
	/** Starts or keeps the item's session opening; true when Build can have it (or should open it itself). */
	bool PrepareItem(const FOKSceneObject& Object);
	void DropPreparedItem(int32 Id);
	/** The item's prepared session, keyed by model, prefab and build options. */
	FString ItemPrepareKey(const FOKSceneItem& Item, const FString& Model, const FString& Prefab) const;
	/** How many item sessions may open on the workers at once (ok.Studio.ItemOpensAhead; 0 opens them in the frame). */
	static int32 ItemOpensAhead();
	void StartCharacterOpen(const FOKSceneObject& Object);
	/** Takes the character a step further; true when Build can have it (or should try by itself). */
	bool PrepareCharacter(const FOKSceneObject& Object);
	void DropPrepared(int32 Id);
	/** A Studio camera item (a camera drawing into a RenderTexture, e.g. HarvexARC's CH1-Camera): its capture as `Out.Component`. */
	void AddRenderCamera(const FString& Model, const FString& Prefab, FShown& Out);
	/** Gives each screen item showing a camera item's RenderTexture that camera's target (the first camera item of a
	 *  key, hidden or not: Studio hides only an item's renderers), and captures every frame only the cameras some shown
	 *  screen shows. */
	void WireRenderTextures();
	/** OK_RT_DUMP=1: the shown camera items' pictures and poses (debugging). */
	void DumpRenderTextures();
	/** The camera items' targets by RenderTexture key (shared by every camera and screen of that key). */
	UPROPERTY(Transient)
	TMap<int32, TObjectPtr<class UTextureRenderTarget2D>> SharedRenderTargets;
	/** Draws each shown mirror part's reflection (AKKPreviewActor::MirrorParts) as Unity's MirrorReflection script does:
	 *  the main view mirrored in the part's plane, clipped at the plane by an oblique near plane, without image effects. */
	void UpdateMirrors();
	UPROPERTY(Transient)
	TArray<TObjectPtr<class USceneCaptureComponent2D>> MirrorCaptures;
	/** A map's realtime reflection probes (Unity renders them at run time; no cubemap in the bundle): a cube capture at
	 *  each probe's node, bound as unity_SpecCube0 of the renderers it serves (U272: map 53's harbour). */
	UPROPERTY(Transient)
	TArray<TObjectPtr<class USceneCaptureComponentCube>> RealtimeProbes;
	TArray<TPair<TWeakObjectPtr<class AKKPreviewActor>, int32>> RealtimeProbeNodes;
	/** Frames the realtime probes still capture (after a map part or the time of day changed). */
	int32 RealtimeProbeFrames = 0;
	int32 RealtimeProbeTime = -2;
	/** The realtime probe of this map node (made on first use); its HDR decode is (intensity, 1, 0, 0). */
	class UTexture* RealtimeProbe(class AKKPreviewActor* Map, int32 Node, int32 Size, const FVector& UnityPosition);
	void UpdateRealtimeProbes();
	TArray<TWeakObjectPtr<class UMaterialInstanceDynamic>> MirrorCaptureMaterials;
	void Release(FShown& Item);
	/** A motion changed by the timeline, on the live character (U230); anything else the next step rebuilds. */
	void SwapKeyedMotion(const FOKSceneObject& Object, FShown& Item);
	void ApplyCharacterState(const FOKSceneObject& Object, FShown& Item);
	void SolveConstraints();
};
