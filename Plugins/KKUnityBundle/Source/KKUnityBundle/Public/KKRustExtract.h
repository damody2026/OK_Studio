#pragma once

#include "CoreMinimal.h"
#include "Tasks/Task.h"

struct OkSession;
struct OkMeshView;
struct OkClothSceneShape;
using FOkPrivateSkinCallback=void(*)(void*,int32,int32,int32,const float*,const float*,const float*);
struct OkSkinPaletteView;
struct OkTextureSettings;
struct OkBoneView;
struct OkMorphView;
struct OkBodyPose;
struct FReferenceSkeleton;
class UAnimSequence;
class UTexture;

/** This iris texture with the highlights painted into it taken out (a card's overlay can hold them; the eye material's own
 *  gate does not reach those). Iris itself when it has none. Made once per texture, on the game thread. */
KKUNITYBUNDLE_API UTexture* OKIrisWithoutHighlights(UTexture* Iris);
/** OKIrisWithoutHighlights made ahead without waiting on the game thread (read back on the render thread, painted on a
 *  worker); nothing when it is made or on its way. */
KKUNITYBUNDLE_API void OKPrepareIrisWithoutHighlights(UTexture* Iris);
/** What was made from Iris is made again when next asked for: its own pixels changed (a live edit). */
KKUNITYBUNDLE_API void OKForgetIris(UTexture* Iris);
/** Marks of ours over the middle of an iris, the first under the second: Shape (x; 0 none), across, down, opacity, and each one's
 *  Colour (hue in degrees, saturation, value). */
struct FOKIrisMarks
{
	FVector4f Shape[2]={FVector4f(0.f,0.f,0.f,0.f),FVector4f(0.f,0.f,0.f,0.f)};
	FVector3f Colour[2]={FVector3f(0.f,0.f,0.f),FVector3f(0.f,0.f,0.f)};
	bool Any() const {return Shape[0].X>0.f||Shape[1].X>0.f;}
	bool operator==(const FOKIrisMarks& O) const {return Shape[0]==O.Shape[0]&&Shape[1]==O.Shape[1]&&Colour[0]==O.Colour[0]&&Colour[1]==O.Colour[1];}
};
/** Iris with its hue turned (degrees), its saturation and value times as much, and Marks laid over it; one image per iris, made
 *  again on a change, the iris itself left as it is. */
KKUNITYBUNDLE_API UTexture* OKIrisRecolored(UTexture* Iris,float Hue,float Saturation,float Value,const FOKIrisMarks& Marks=FOKIrisMarks());
/** One clear pixel: an eye layer with nothing on it. */
KKUNITYBUNDLE_API UTexture* OKClearEyeLayer();

bool KKUNITYBUNDLE_API OKExtractCard(
	const FString& GameRoot,
	const FString& CardPath,
	const FString& OutDir,
	FString& OutError,
	int32 OutfitIndex = 0);

/** 来源的 renderer 没有材质时，这个部件该不该不画 —— `FOkSession::PartNoMaterialReason` 的答案进来，
 *  一个 yes／no 出去。抽成函式只为了一件事：**守门测得到它**。写在回圈里的那三个分支没有人测得了，
 *  而这里要挡的正是一种「错了也不会报错」的改法（少画东西，画面不会抱怨）。
 *
 *  `1`（renderer 没列材质）与 `2`（列了、是 null 参照）是**资产作者的意思**：原作画它也是空的 ⇒ 不画。
 *  `3`（列了真参照、我们解不到）是**我们读不到**，不是作者的意思 ⇒ 照旧给替代材质，否则一批 mod 件会消失。
 *  `0`（什麼都没说）**不是「它有材质」**：基础库在 2026-12-17 之前录好的来源没有这个分类，一律回 `0`
 *  ⇒ 维持今天的行为。把 `0` 併进「不画」会让一批旧纪录的件突然消失。 */
inline bool OKPartLeftUndrawnForNoMaterial(int32 NoMaterialReason)
{
	return NoMaterialReason == 1 || NoMaterialReason == 2;
}

/** The native session of an FOkSession. A character may solve its next game-animation frame on a worker
 *  (FOkSession::LaunchAsyncAnimFrame) while the game thread draws the current one; every other use of the handle
 *  (passing it to the native library, testing it) first waits for that solve, except on the solving thread itself. */
struct KKUNITYBUNDLE_API FOkSessionHandle
{
	OkSession* Raw = nullptr;
	mutable UE::Tasks::TTask<bool> Async;
	/** A solve of several sessions together (the pair frame): waited for the same way, except inside FOkSharedSolveScope. */
	mutable UE::Tasks::FTask Shared;
	FOkSessionHandle() = default;
	FOkSessionHandle(OkSession* P) : Raw(P) {}
	FOkSessionHandle(const FOkSessionHandle& Other) : Raw(Other.Get()) {}
	FOkSessionHandle& operator=(const FOkSessionHandle& Other) { OkSession* P = Other.Get(); Sync(); Raw = P; return *this; }
	FOkSessionHandle& operator=(OkSession* P) { Sync(); Raw = P; return *this; }
	operator OkSession*() const { return Get(); }
	OkSession* Get() const { Sync(); return Raw; }
	void Sync() const;
};

// One rigid collider of the squeeze (OkSqueezeCollider): her skeleton space, Unity metres. Kind 1 a box with rounded
// edges (Half its outer half extents), 2 a capsule along its own y (Half.Y its half length).
struct FOkSqueezeCollider
{
	int32 Kind=0,Id=0;
	FVector3f Center=FVector3f::ZeroVector;
	FQuat4f Rotation=FQuat4f::Identity;
	FVector3f Half=FVector3f::ZeroVector;
	float Radius=0.f;
};
// PressTau / ReleaseTau / Creep: 0 the solver's own (0.03 s, 0.03 + 0.02 x softness, 0.15); PressTau below 0 no lag at all.
// Friction below 0: the actor's own (ok.Squeeze.Friction). Cloth below 0: her clothes do not go along with her skin.
struct FOkSqueezeParams { float VolumeKeep=.9f,Softness=-1.f,Friction=-1.f,SoftnessScale=1.f,PressTau=0.f,ReleaseTau=0.f,Creep=0.f,Cloth=0.f; };
// OkSqueezeStats, and what drawing the moves cost here.
struct FOkSqueezeStats
{
	int32 BodyPart=-1;
	uint32 BodyVerts=0,Colliders=0,Solves=0,Revision=0,ContactVerts=0,MovedVerts=0;
	uint32 RegionVerts[8]={},RegionMoved[8]={};
	float MaxDepth=0.f,MaxMove=0.f,ResidualDepth=0.f,Cap=0.f,DentVolume=0.f,BulgeVolume=0.f;
	float RegionVolume[8]={},RegionRest[8]={};
	float PrepareMs=0.f,SolveMs=0.f,Softness=0.f,FilteredMove=0.f,CreepCharge=0.f,TangentMean=0.f,TangentMax=0.f;
	uint32 SlippingVerts=0;
	float UploadMs=0.f;
	int32 Uploads=0;
	// Her clothes over her pressed skin (OkSqueezeStats cloth_*), and the garments whose moves are drawn here.
	uint32 ClothParts=0,ClothMovedVerts=0,ClothUnfollowed=0,ClothPoke=0,ClothPokeRest=0;
	float ClothMs=0.f;
	int32 ClothShown=0;
	bool bSetShown=false,bNoBody=false;
};

/** Around the work of a shared solve: this thread is the one using the sessions. */
struct KKUNITYBUNDLE_API FOkSharedSolveScope
{
	FOkSharedSolveScope();
	~FOkSharedSolveScope();
};

/** Around display work moved past the launch of the pair's next solve (it runs beside the solve, from copies): any read
 *  of a session that has a shared solve on its way, on this thread, logs an error naming `What` instead of waiting
 *  without a word (FOkSessionHandle::Sync). The safety net for moving work past the launch (2026-12-16). */
struct KKUNITYBUNDLE_API FOkNoSessionReadScope
{
	explicit FOkNoSessionReadScope(const TCHAR* What);
	~FOkNoSessionReadScope();
	/** Reads caught since start (for tests and the probe). */
	static int32 Caught();
private:
	const TCHAR* Was;
};

class KKUNITYBUNDLE_API FOkSession
{
public:
	/** Task has this session in a solve with others: from here every use of the session waits for it. */
	void SetSharedSolve(const UE::Tasks::FTask& Task) { Handle.Shared = Task; }
	/** A solve with others is writing this session now (asked without waiting for it): a use now waits for the whole solve. */
	bool IsSharedSolveRunning() const { return Handle.Shared.IsValid() && !Handle.Shared.IsCompleted(); }
	/** Solve the game-animation frame at Time on a worker; the game thread keeps drawing meanwhile. The next use of
	 *  this session waits for it; FinishAsyncAnimFrame takes its result (false: none pending, or the frame failed). */
	void LaunchAsyncAnimFrame(float Time, float DeltaSeconds);
	bool HasAsyncAnimFrame() const { return Handle.Async.IsValid(); }
	bool FinishAsyncAnimFrame();
	FOkSession() = default;
	~FOkSession();
	FOkSession(const FOkSession&) = delete;
	FOkSession& operator=(const FOkSession&) = delete;
	FOkSession(FOkSession&& Other) noexcept;
	FOkSession& operator=(FOkSession&& Other) noexcept;

	static bool InitBindings();
	/** Close() frees native sessions on a background task when called on the game thread; module shutdown waits here. */
	static void WaitForBackgroundCloses();
 static bool AppearanceRequest(const FString& Root,const FString& Request,const FString& Report,FString& Error);
 static bool ClothingTransition(const FString& Root,const FString& Card,int32 Outfit,const uint8 Previous[9],int32 Kind,uint8 Out[9],FString& Error);
 /** OK clothes (.okclothes): one outfit with its plugin data; the shared models stay in the OK base library.
  *  Import a coordinate card, export outfit Outfit of a character card, or wear one as outfit Outfit (a new card at Out).
  *  Summary gets a one-line result (with plugin data that could not be converted), or the error. */
 static bool ClothesImport(const FString& CoordinateCard,const FString& Out,FString& Summary);
 static bool ClothesExport(const FString& Card,int32 Outfit,const FString& Out,FString& Summary);
 // As ClothesExport, pictured by Picture (a PNG of the outfit as worn) instead of the card's picture.
 static bool ClothesExportPictured(const FString& Card,int32 Outfit,const FString& Picture,const FString& Out,FString& Summary);
 /** What the long native job running right now is doing, for a UI to show while it waits (ok-extract's progress.rs):
  *  true while one runs, with Label (what it is doing), Done (0..1 of the whole job) and Generation (raised on every
  *  change, so an unchanged text can be told from a stalled job). Cheap: call it once a frame, from any thread. */
 static bool JobProgress(FString& Label,float& Done,int64& Generation);
 static bool ClothesWear(const FString& Card,const FString& OkClothes,int32 Outfit,const FString& Out,FString& Summary);
 // Only the clothes worn: the character keeps that outfit's accessories and makeup (the maker's coordinate load with its
 // accessories unticked).
 static bool ClothesWearClothesOnly(const FString& Card,const FString& OkClothes,int32 Outfit,const FString& Out,FString& Summary);
 static bool ClothesWearMaker(const FString& Card,const FString& OkClothes,int32 Outfit,const FString& Out,
  bool bLoadClothes,bool bLoadAccessories,bool bLoadOverlays,FString& Summary);
 /** Breeding (ok-extract breed.rs): the child of the cards Mother and Father from Seed, written to Out (an OK card when
  *  either parent is one: both packs, sealed). BreedPicture: Card shown by Picture (a PNG), written to Out. */
 static bool Breed(const FString& Mother,const FString& Father,uint64 Seed,const FString& Out,FString& Summary);
 static bool BreedPicture(const FString& Card,const FString& Picture,const FString& Out,FString& Summary);
 /** A child that depends on her parents' cards (okDn depends) written as a whole card to Out (opens without them). */
 static bool BreedExport(const FString& Card,const FString& Out,FString& Summary);
 /** Card with HairDeck hair kept in it (okHk; every open puts it on, children inherit it with the hair), written to Out
  * (may be Card). CardsJson empty: the card's own hair back. */
 static bool CardHairDeck(const FString& Card,const FString& CardsJson,const FString& OptsJson,const FString& Out,FString& Summary);
 /** OK card at Out from an original KKS card (zipmods from the KKS installation) or an edited OK card (made again so
  *  its models list and pack match the card data). Summary gets "digest parts pack" or the error. */
 static bool MakeOkCard(const FString& Card,const FString& Out,FString& Summary);
 /** An OK card just written, opened from itself alone in another program that gives way to this one (a minute or more):
  *  what it lacks, as JSON (ok_okcard_check). Empty on failure. Off the game thread. */
 static FString CheckOkCard(const FString& Card);
 // The game's mod host for this module's ok-extract (ok_set_mod_dispatch): in a modular (editor) build each module links
 // its own copy, so the opens and conversions run from here need it set here too (Docs/OK_MOD_S7_READER_API.md).
 static void SetModDispatch(const char*(*Dispatch)(const char*),void(*Free)(const char*));
 // ok_set_enabled_mods for this module's copy: "id@version" lines, or null to ask the host.
 static void SetEnabledMods(const char* Lines);
 static bool MakeOkCardForOutfit(const FString& Card,const FString& Out,int32 Outfit,FString& Summary,const FString& GameRoot=FString());
 /** The mods an original card names that opening it would not find (base library, zipmods beside the card, the KKS
  *  installation). Empty for OK cards. Reads manifests: call off the game thread. */
 static bool AbsentCardMods(const FString& Card,TArray<FString>& Absent,FString& Error);
 /** AbsentCardMods against the installation the open used (StartLoad3D's effective game root; empty: OK_GAME_ROOT).
  *  Use this one: the card's own game and the folder in the settings are not always the same tree, and the answer is
  *  about whichever was opened. Reads manifests: call off the game thread. */
 static bool AbsentCardModsIn(const FString& Game,const FString& Card,TArray<FString>& Absent,FString& Error);
 /** Where the player's game is when the game-directory setting does not say: the card's own folder, else the folder
  *  this library's mod index was built from. Searches no disk. How is the step that answered, for the screen.
  *  Current is the folder the settings hold now: a real installation (abdata + UserData) answers false with
  *  "nothing to find", anything else -- gone, moved, or never an installation -- is searched past and replaced. */
 static bool DiscoverInstallation(const FString& Card,const FString& Current,FString& Game,FString& How,FString& Error);
 /** One mod's section of a card's okMx (the mod host's card data): bFound false when the card has none for the mod.
  *  Set (or bRemove) rewrites the card file in place, every other section and the card's identity kept. */
 static bool CardModSection(const FString& Card,const FString& ModId,bool& bFound,int32& Version,TArray<uint8>& Data,FString& Error);
 static bool SetCardModSection(const FString& Card,const FString& ModId,int32 Version,TConstArrayView<uint8> Data,bool bRemove,FString& Error);
 static bool CopyPortableClothingStates(const FString& Source,const FString& Output,FString& Error);
 static TArray<FString> AnimationSourceNames(const FString& Root,const FString& Source);
 static bool PrepareStudioAnimation(const FString& Root,const FString& Key,const FString& Source,const FString& Owner);
 static bool PrepareAnimationSource(const FString& Root,const FString& Source);
 static bool PrepareAnimationClip(const FString& Root,const FString& Key);
 static void BeginAnimationPreparation();
 static void EndAnimationPreparation();
 static bool PrepareAnimationPair(const FString& Root,const FString& State,const FString& FemaleMotion,const FString& MaleMotion);
 bool HasAnimationClip(const FString& Key) const;
 static FString CommonPairRoot();
 /** Pair metadata of the shared PairedAnimations root (what portable/OK sessions list); memoized natively. */
 static FString CommonAnimationPairs();
 /** Builds the native per-process memos card opens share (lists, mods scans, pair metadata) for a KKS folder, or the OK
  *  base library when GameRoot is empty. Blocking: call from a background thread before the first open. */
 static bool Prewarm(const FString& GameRoot);
 /** Marks the calling thread's opens as background work that yields to foreground opens (fails while one runs). */
 static void SetThreadBackground(bool bBackground);
 /** The son gate for the calling thread's opens: true = a Studio add (a man added in Studio has no son), false =
  *  anywhere else (default: the card's DisplayPenis; kk_decomp UncensorSelector.cs:468). Only that one gate. Use
  *  FSonGateStudioScope around the open, on the thread that calls it: it clears on every way out. */
 static void SetSonGateStudio(bool bStudio);
 /** What language the native side's on-screen sentences come back in ("zh-TW", "zh-CN", "en"); false when it does
  *  not know that one and fell back to zh-TW. The reader sets this at start and on every language change. */
 static bool SetLanguage(const FString& Language);
 /** Whether opening this OK card (outfit, 9 clothes states or null = all worn) is served by the open cache:
  *  1 yes, 0 no, -1 not an OK library card (no open cache). Cheap: hashes the card, opens nothing. */
 static int32 CacheReady(const FString& CardPath,int32 Outfit,const uint8* Clothes);
  /** Call between scene loads with no source open/prepare jobs running. Keeps live sessions and disk caches. */
  static void ReleaseSourceCaches();
 static FString CommonInteractionPoses();
 // What each outfit of her card asks for and nothing provides, as JSON (outfit_gaps.rs). Slow: not on the game thread.
 static FString CardOutfitGaps(const FString& Root,const FString& Card);
 // The base library's mods index as guid<TAB>version<TAB>path lines (<library>/mods_index.db): what the reader's own
 // installed-mods index is built from, instead of the installation's 7,296 manifests.
 static FString LibraryModGuids(const FString& Library);
 static FString InstalledModGuids(const FString& Mods);
 static FString PrepareInstalledMods(const FString& Mods, bool bForce);
 static int64 InstalledModsBuiltAt(const FString& Mods);
 // Rebuilds <Library>/mods_index.db from <Mods> in this process, so a mod installed while the reader is open can
 // be used without restarting it. Returns JSON: {"archives","guid_rows","override_rows","millis"} or {"error"}.
 // Slow (21 s on 7,296 packages): a worker, never the game thread. The database cannot be replaced while this
 // process reads it, so the caller must not run it during a card open (UOKCharacterController::ReindexInstalledMods).
 static FString ReindexMods(const FString& Library,const FString& Mods);
 // When that index was built (seconds since the epoch); 0 when it does not say, -1 when there is no database.
 static int64 ModsIndexBuiltAt(const FString& Library);
 // bAhead: by the thread that opened the session; the next call (not ahead) takes what it made as it is, once.
 bool PrepareBodyReaction(const TArray<uint8>& Definition,FString& Error,bool bAhead=false);
 bool BodyReactionHit(int32 Id,TConstArrayView<FVector3f> Forces,float Weight,uint8 ReleaseMask=0);
 void ClearBodyReaction();
 bool IsBodyReactionPlaying() const;
 static FString PairClipForRoot(const FString& Root,const FString& Key,int32 Layer);
 /** Key with the controller's override layer Layer switched on (bOn: SetLayerWeight 1, as HandCtrl does with her body layer
  *  of the place his hand is on) or off; empty when it does not compose. Root: an animation root (CommonPairRoot). */
 static FString KeyWithLayer(const FString& Root,const FString& Key,int32 Layer,bool bOn);
 /** A card's skin colour (skinMainColor, sRGB as the card stores it); false without a card. */
 static bool CardSkinColor(const FString& Card,FLinearColor& OutColor);

	/** StatusJson (optional): an OK Studio character state (tears, blush, nipples, skin gloss, fluids, accessory slots; see ok_session_open_status). */
	bool Open(const FString& GameRoot, const FString& CardPath, int32 Outfit, FString& OutError, const uint8* Clothes = nullptr, const FString& StatusJson = FString());
	/** One prefab of an OK base library model (.okmodel) as a preview session (parts at their authored geometry). */
	bool OpenOkModel(const FString& Library, const FString& ModelId, const FString& Prefab, bool bIncludeDisabled, FString& OutError);
	/** OpenOkModel with Studio item FK: FkJson = [[bone, [x, y, z]], …] (local Unity Euler degrees) turned before the meshes are baked. */
	bool OpenOkModelFk(const FString& Library, const FString& ModelId, const FString& Prefab, const FString& FkJson, FString& OutError);
	/** Bones a model prefab's skinned meshes follow (what Studio item FK can turn). */
	static TArray<FString> OkModelFkBones(const FString& Library, const FString& ModelId, const FString& Prefab);
	/** Render-to-texture cameras of a model prefab (a Studio camera item) as JSON (`ok_okmodel_render_cameras`); empty when none. */
	static FString OkModelRenderCameras(const FString& Library, const FString& ModelId, const FString& Prefab);
	/** Realtime lamps of a model prefab (a Studio map's unbaked lights) as JSON (`ok_okmodel_map_lights`); empty when none. */
	static FString OkModelMapLights(const FString& Library, const FString& ModelId, const FString& Prefab);
	/** True when a map prefab's times are a KK-era map's (0, 1, 2 = day, evening, night), which OK numbers one higher. */
	static bool OkModelSunTimesShifted(const FString& Library, const FString& ModelId, const FString& Prefab);
	/** A map lamp's cookie texture (PNG; `ok_okmodel_map_light_cookie`), by the lamp's node; false when none. */
	static bool OkModelMapLightCookie(const FString& Library, const FString& ModelId, const FString& Prefab, int32 Node, TArray<uint8>& OutPng);
	/** Prefab-space transform of a named node of a library model (Unity: metres, quaternion, scale); false when not recorded. */
	static bool OkModelNodeWorld(const FString& Library, const FString& ModelId, const FString& Prefab, const FString& Node, FVector& OutPosition, FQuat& OutRotation, FVector& OutScale);
 bool ExportAnimationSnapshot(TArray<uint8>& Out) const;
 bool OpenAnimationSnapshot(const TArray<uint8>& Bytes);
 bool CloneForInteraction(FOkSession& Destination) const;
 bool PrepareRuntimeMaterials(FString& Error,bool bParallel=false); // bParallel: textures decoded in parallel (OKCaptureRuntimeMaterialsParallel)
 // One part's runtime material description (OKDescribeRuntimeMaterialPart: source metadata, resolved values), no textures.
 bool DescribeRuntimeMaterialPart(int32 Index,struct FKKRuntimeMaterialPart& Out,FString& Error) const;
 bool HeadTextureChanges(const FOkSession& Source,TArray<int32>& Parts,bool Apply,FString& Error);
 TSharedPtr<struct FKKRuntimeMaterialData> RuntimeMaterials;
 bool ExportSharedClip(const FString& Key,TArray<uint8>& Out) const;
 bool InstallSharedClip(const TArray<uint8>& Bytes);
 static TArray<FString> ImportedSharedClipNames(const FString& Source=FString());
 static TArray<uint8> ImportedSharedClipBytes(const FString& Key);
 static bool PrepareSharedClipBytes(const TArray<uint8>& Bytes);
 bool SelectImportedSharedClip(const FString& Key);
 // Video-derived OKCLIP01 files (Tools/video_motion) in Saved/VideoMotions.
 // Keys are "video:|<file stem>" and play through SetAnimClip like any clip.
 static FString VideoMotionDirectory();
 static bool IsVideoClipKey(const FString& Key){return Key.StartsWith(TEXT("video:|"));}
 static TArray<FString> VideoClipNames();
 static bool LoadVideoClip(const FString& Key,TArray<uint8>& Out);
	void Close();
	// The raw pointer: `Handle != nullptr` converts through Get(), which waits for a pair frame being solved in the
	// background, and the one-on-one scene asks this every frame while the next frame solves.
	bool IsOpen() const { return Handle.Raw != nullptr; }
	/** The id the mods' per-frame calls know this character by (ok-extract mod_frame `character`: the session's
	 *  address), so a mode can tell a mod which of its objects a frame is about; 0 when not open. */
	uint64 ModFrameId() const { return uint64(UPTRINT(Handle.Raw)); }
	bool IsPortable() const { return bPortable; }
	/** Identity of this native session for the PhysX secondary-dynamics groups (the native session address). */
	uint64 PhysicsGroup() const { return reinterpret_cast<uint64>(Handle.Raw); }
	/** PhysX secondary dynamics (OKPhysXSecondary) for this character. Off by default. The gallery physics menu,
	 *  one-to-one interaction and paired playback turn it on (AKKPreviewActor::AddPairPhysics); crowd and street
	 *  NPCs keep the built-in solver. Kept across reopening the card (outfit change, snapshot, clone). */
	bool SetPhysXSecondary(bool bOn);
	/** Her clothes changed on the same model (wardrobe.rs). WardrobePrepare: as she opens, her worn parts to the end of
	 *  her parts. WardrobeStrip: a session opened in another outfit, cut down to what it puts on her. WardrobeFirst: the
	 *  first worn part. WardrobeSwap: she wears the donor's parts and the donor holds what she took off. */
	int32 WardrobePrepare();
	int32 WardrobeStrip();
	int32 WardrobeFirst() const;
	/** For Open's clothes argument: every garment state kept, shown and hidden by ClothesPartsShown. */
	static const uint8 AllClothesStates[9];
	/** One byte per part: whether these garment states show it. */
	bool ClothesPartsShown(const uint8 States[9],TArray<uint8>& Out) const;
	/** The PNG mask her body takes with her top in this state (empty: none). */
	bool WardrobeBodyMask(int32 TopState,TArray<uint8>& Out) const;
	// WardrobeBodyMask from her body's own mask (WardrobeBodyMask(0, ...)), no session: any thread.
	static bool BodyMaskForTopState(const TArray<uint8>& Mask,int32 TopState,TArray<uint8>& Out);
	// The parts the display hides (one byte a session part): their chains are not solved or skinned while hidden.
	bool SetPartsHidden(TConstArrayView<uint8> Hidden);
	static bool WardrobeSwap(FOkSession& Live,FOkSession& Donor,FString& Error);
	bool IsPhysXSecondary() const { return bPhysXSecondary; }
	/** Whether an Unreal animation drives this body instead of the session's game animation. Per character: the
	 *  OK_UE_ANIM environment switch is process-wide, and another actor loading (a clothing warm-up) flipped it under
	 *  the visible character, which then stopped sampling its animation and showed the T-pose. Kept like the PhysX switch. */
	bool SetExternalAnimation(bool bExternal);

	int32 PartCount() const;
	bool PartAt(int32 Index, OkMeshView& Out) const;
	// 一个部件为什麼没有材质，由算得出这件事的那一个地方作答（`ok_part_no_material_reason`，2026-12-17）：
	//   0 什麼都没说   1 renderer 没列材质   2 列了、而那是 null 参照(0:0)   3 列了真参照、我们解不到   -1 无此部件
	// **`0` 是「没人说」，不是「它有材质」**：基础库在那个日期之前录好的来源没有这个分类，一律回 `0`。
	// 所以呼叫端看到 `0` 要**维持今天的行为**，不可以把它併进 `1`／`2` 那一类 ——
	// 併进去会让一批旧纪录的件**突然消失**，而那看起来会像「修好了」（少画东西，画面不会报错）。
	// 这个分类不走 `OkRustBindings` 那张函式指标表，是直接连结的独立匯出（`ok_part_material_metadata` 的先例），
	// 所以它是纯加法：C／E／F 三组不必同时重编。
	int32 PartNoMaterialReason(int32 Index) const;
	bool PartAccessoryCategories(const FString& Card, int32 Outfit, TArray<int32>& Categories) const;
 int32 SkinPalette(int32 Index,OkSkinPaletteView& Out,TArray<float>& Matrices) const;
 // Private GPU input uses skin then placement/normal correction separately.
 int32 PrivateSkinStages(int32 Index,OkSkinPaletteView& Out,TArray<float>& Matrices,TArray<float>& PostCorrection) const;
 uint64 PrivateSkinSourceRevision(int32 Index) const;
 int32 PrivateSkinStagesRevision(int32 Index,uint64 ExpectedRevision,OkSkinPaletteView& Out,TArray<float>& Matrices,TArray<float>& PostCorrection) const;
 bool PrivateSkinStagesBatch(TConstArrayView<int32> Parts,TConstArrayView<uint64> Revisions,TConstArrayView<int32> Counts,TArray<float>& Matrices,TArray<float>& Posts) const;
 bool BoneWorldMatrix(const FString& Name,float Out[16]) const;
 FString SkinSourceHash(int32 Part) const;
 FString SkinSourceHashV2(int32 Part) const;
 bool RawMorph(int32 Part,int32 Morph,FString& Name,TArray<uint32>& Indices,TArray<float>& Deltas) const;
	bool TextureSettings(int32 Index, const char* Property, OkTextureSettings& Out) const;
	bool OutlineEnabled(int32 Index) const;
	bool MaterialKeyword(int32 Index, const char* Keyword) const;
	bool MaterialValue(int32 Index, const char* Property, FLinearColor& Out) const;
	FString MaterialShaderName(int32 Index) const;
    FString MaterialMetadataJson(int32 Index) const;
	bool ShaderTexture(int32 Index, const char* Property, const uint8*& Out, int32& Length) const;
	/** An eye part's expression texture coordinates (Unity, one per vertex); false when the part has none. */
	bool EyeExpressionUVs(int32 Index, TArray<FVector2f>& Out) const;
	static FString DecodeEditorMods(const TArray<uint8>& Extended);
 static bool EncodeEditorMods(const TArray<uint8>& Extended,const FString& Json,TArray<uint8>& Out);
 bool ApplyBodyPhysics(float Softness,float Weight);
 // Its body dynamics built again with the bust / hip settings now (ok.Physics.Bust*, ok.Physics.Hip*).
 bool RefreshBodyPhysics();
 // Her dynamics back to rest (built again on the next step), for a replay from a known start (ok.Anim.SetTime).
 bool ResetDynamics();
 /** ChaControl.playDynamicBoneBust: her bust or hip dynamics of Kind (0 bust L, 1 bust R, 2 hip L, 3 hip R) on, or held
  *  still on the animated pose (HandCtrl while his hand is there). */
 bool SetBodyDynamicEnabled(int32 Kind,bool bEnabled);
 // Her dynamic chains as read (owner, component, root, parameters, colliders), JSON, for ok.Debug.DynamicChains.
 FString DynamicChainsJson() const;
 /** 挂到别的饰品那一格（okAp）：这一套的条目数、其中真的拿到父饰品解算後挂点的数目、条目本身。
  * 与画面独立的读数 —— 「画面上看得到」若是唯一证据，那一格就只有一个证据。 */
 FString AccessoryParentsJson() const;
 /// 静止时套用 okAp 的挂点；回传写进去的 part 数，-1 表示 session 无效。
 int32 ApplyAccessoryParentsAtRest() const;
 /// 刚性子换父的 neutral：旧父的世界矩阵。false = 这根骨不是换父来的。
 bool RigidReparentNeutral(const FString& FollowBone, float* Out16) const;
 // Her posed colliders, JSON, for the read-only overlay (ok.Reader.ShowColliders): the authored fields and the
 // capsule the solver collides against, in her Unity space, plus the four groups' counts and the flags this
 // installation resolved. Read-only -- it configures nothing and changes no collision.
 FString BodyCollidersJson() const;
 // Her skin where he lifts it cut finer (one-on-one): once, after Open, before her mesh is built. The vertices added.
 int32 RefineBelly();
 bool ApplyEditorMods(const FString& Json,int32 Coordinate,bool* GeometryChanged=nullptr);
	// A style's bone modifiers on top of the card's, from the next shape or pose on (ok_set_style_bones).
	bool SetStyleBones(const FString& Json);
 // ApplyEditorMods followed by ApplyShape(Body,Face), the shape built once (a card's load: its mods, then its sliders).
 bool ApplyEditorModsAndShape(const FString& Json,int32 Coordinate,const TArray<float>& Body,const TArray<float>& Face,bool* GeometryChanged=nullptr);
 bool ApplyShape(const TArray<float>& Body, const TArray<float>& Face);
	bool ApplyShapeLive(const TArray<float>& Body,const TArray<float>& Face,bool DeferDynamics=false);
	bool SetHeadLook(const FVector& UnityTarget,int32 Mode);
	/** Studio FK: these bones take these local rotations (Unity Euler degrees) instead of the animated ones; empty clears. */
	bool SetFk(const TArray<FString>& Bones,const TArray<FVector>& UnityEuler);
	bool SetBonePosScale(const TArray<FString>& Bones,const TArray<FVector>& UnityPos,const TArray<FVector>& UnityScale,const TArray<uint8>& Flags);
	bool FindRendererParts(const FString& Renderer,TArray<int32>& OutParts) const;
	/** Local rotation (Unity Euler degrees) of a body bone in the current pose. */
	bool BoneEuler(const FString& Bone,FVector& OutUnityEuler) const;
	/** Studio IK (FullBodyBipedIK): effectors 0 body, 1/2 L/R shoulder, 3/4 L/R thigh, 5/6 L/R hand, 7/8 L/R foot.
	 *  Positions are skeleton space (Unity metres). */
	bool PrepareStudioIk(FString& OutError);
	bool SetStudioIk(const TArray<int32>& Effectors,const TArray<FVector>& UnityPositions);
    bool SetStudioIkPose(const TArray<int32>& Effectors,const TArray<FVector>& UnityPositions,const TArray<FQuat>& UnityRotations,const TArray<uint8>& UseRotations);
	/** Weights 0..1 for the targets just set, in their order (empty: all 1). */
	bool SetStudioIkWeights(const TArray<float>& Weights);
	// Whether a hand target drags the body (FBBIK arm pull): >= 0 sets both arms (0: the arm alone reaches), < 0 the authored values.
	bool SetStudioIkArmPull(float Pull);
	/** Studio joint correction: ExpressionBone categories to run (bit i = category i, 0..9; 0x3ff all). */
	bool SetExpressionMask(uint32 Mask);
    bool SetStudioFixedNeck(const TArray<FQuat>& UnityRotations);
    bool SetStudioFixedEyes(const TArray<float>& Values, int32 Pattern, FVector& Rates);
	bool IkEffectorPosition(int32 Effector,FVector& OutUnity) const;
	// Last head-look check in degrees: face vs its limited goal, goal vs the target. False when not looking.
	bool HeadLookError(float& Residual,float& Excess) const;
	// The end of his penis mesh now, skeleton space (Unity metres).
	bool PenisTip(FVector& OutUnity) const;
	// How far a point (skeleton space, Unity metres) is outside her skin now, unswollen (metres; negative inside), how far
	// the skin vertex that says so is, and the belly.bulge swell that moves it most with how far it does at weight 100.
	bool BellyBulgePast(const FVector& UnityTip,float& OutPast,float& OutNear,FName& OutTarget,float& OutMoves) const;
	// How her body's skin moves this frame to wrap his penis in her (ok_belly_wrap_deltas): From her entrance, To his glans
	// (her skeleton space, Unity metres), RadiusM his and a margin; body vertex indices and moves in the mesh's own space (Unity metres), and the turns of their normals.
	// This frame's wrap and clothes on the wrap worker, the session idle (ok_belly_wrap_start): as BellyWrapDeltas, bWrap false
	// her skin left alone, bCover false her clothes left alone.
	bool BellyWrapStart(bool bWrap,const FVector& From,const FVector& To,const FVector& Up,float RadiusM,bool bCover);
	// Her wrap's vertex table built ahead off the game thread, the session idle (ok_belly_wrap_prepare): cheap to ask again.
	void BellyWrapPrepare();
	// The shaped baselines StaticInteractionFrame would make first, made now (ok_session_prepare_shaped_baselines).
	void PrepareShapedBaselines();
	// The finished job, the session idle: false when none is ready. Her body's moves as BellyWrapDeltas, her garments' as
	// ClothCoverDeltas, the garments to draw from their CPU vertices as SetClothCover.
	bool BellyWrapTake(bool bCover,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas,TArray<FVector3f>& OutNormalDeltas,TArray<int32>& OutClothParts,TArray<uint32>& OutClothIndices,TArray<FVector3f>& OutClothDeltas,TArray<int32>& OutCpuParts);
	bool BellyWrapDeltas(const FVector& From,const FVector& To,const FVector& Up,float RadiusM,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas,TArray<FVector3f>* OutNormalDeltas=nullptr,bool bBellyBones=false) const;
	// bBellyBones: moved by her belly bones his penis pushes instead (ok_belly_bone_deltas).
	// Where the line From her entrance To his glans comes out of her through her back (ok_back_exit; Up the way her belly
	// faces, her skeleton space, Unity metres): the place and her skin's outward normal there. False when it does not.
	bool BackExit(const FVector& From,const FVector& To,const FVector& Up,FVector& OutAt,FVector& OutNormal) const;
	// Her clothes kept over her skin this frame (ok_cover_deltas): her body's skin moves (as BellyWrapDeltas gave them; may be
	// empty) in, each garment vertex's move out (session part index, vertex index, move in the mesh's own space, Unity metres).
	// Her garments with their own rig kept over her skin as they are skinned on the CPU (ok_set_cover), or no longer; her
	// body's skin moves now as for ClothCoverDeltas. OutParts: the garments it moves (to be drawn from their CPU vertices).
	bool SetClothCover(bool bOn,const TArray<uint32>& BodyIndices,const TArray<FVector3f>& BodyDeltas,const TArray<FVector3f>& BodyNormalDeltas,TArray<int32>& OutParts);
	// On: SetClothCover / the wrap job name only the garments that reach her pushing skin (the rest stay on the GPU route);
	// off (default): all of her garments once one reaches (ok_cover_split, every session).
	static void SetClothCoverSplit(bool bOn);
	bool ClothCoverDeltas(const TArray<uint32>& BodyIndices,const TArray<FVector3f>& BodyDeltas,const TArray<FVector3f>& BodyNormalDeltas,TArray<int32>& OutParts,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas) const;
	// Her thighs' and buttocks' jiggle DeltaSeconds on (ok_thigh_jiggle; Gain scales the swing limits, 0 off): her body's
	// session part index and its vertices' moves (the mesh's own space, Unity metres). False: none (no female body).
	bool ThighJiggle(float DeltaSeconds,float Gain,int32& OutPart,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas) const;
	// Her soft tissue pressed by rigid colliders (ok_squeeze_*, Docs/SOFT_BODY_SQUEEZE_PLAN.md section 11), her skeleton
	// space, Unity metres. SqueezeSolve gives her body's part and its vertices' moves and normals' turns: their count, 0
	// none, -2 no female body. SqueezeProbe: a region's apex and outward axis, its radius across and depth along it.
	bool SqueezeSet(const TArray<struct FOkSqueezeCollider>& Colliders,const struct FOkSqueezeParams& Params);
	int32 SqueezeSolve(float DeltaSeconds,int32& OutPart,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas,TArray<FVector3f>& OutNormalDeltas,uint32& OutRevision);
	bool SqueezeStats(struct FOkSqueezeStats& Out) const;
	bool SqueezeProbe(int32 Region,FVector& OutApex,FVector& OutAxis,float& OutRadius,float& OutDepth) const;
	// Her clothes' share of the last SqueezeSolve: garment part, vertex, move in the garment mesh's own space. Their count.
	int32 SqueezeCloth(TArray<int32>& OutParts,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas) const;
	// Her garments with their own rig that follow her pressed skin now (moved in the session's garment solve).
	void SqueezeClothOwn(TArray<int32>& OutParts) const;
	// Her clothes' share of the jiggle now (ok_thigh_jiggle_cloth): the garments with their own rig to draw from their CPU
	// vertices, and per vertex of her garments on her body skeleton (part, vertex, move in the mesh's own space).
	bool ThighJiggleCloth(TArray<int32>& OutCpuParts,TArray<int32>& OutParts,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas) const;
	// ok.ClothGpu (ok_cloth_gpu_set / ok_cloth_gpu_moves): her garments with their own rig stay on the GPU route under the
	// push and the jiggle; this pose's moves of one, dense per source vertex (native metres after the post correction),
	// empty when none moved. False: bad input.
	static void SetClothPx(int32 Mode); // ok.ClothPx: skirts/sleeves as PhysX cloth, 0 off (DynamicBone), 1 both, 2 skirts, 3 sleeves
	static void SetClothSolver(int32 Solver); // ok.ClothSolver: 0 PhysX, 1 NVIDIA FleX
	bool ClothPxPart(int32 Part) const; // this garment is PhysX cloth now (drawn from its CPU vertices)
	void SetClothScene(const OkClothSceneShape* Shapes, int32 Num) const; // ok_cloth_px_scene: the furniture round her (her skeleton space) her cloth stays out of
	static int32 ClothPxStats(float* Out, int32 Max); // [cloths, particles, free, steps, mean step ms, max offset mm, clamped, pushed]
	static void SetClothGpu(int32 Mode); // ok.ClothGpu: 0 CPU, 1 moves added on the GPU, 2 worked out on the GPU
	int32 ClothGpuJob(int32 Part) const; // -1 not this route, 0 moves (ClothGpuMoves), >0 on the GPU (garment revision)
	bool ClothGpuField(TArray<uint32>& Out) const; // this pose's skin field for ClothCover.usf
	bool ClothGpuGarment(int32 Part,TArray<uint32>& Out) const; // a garment's still data for ClothCover.usf
	bool ClothGpuMoves(int32 Part,int32 SourceCount,TArray<FVector4f>& OutPerSource,float& OutLongest,bool bVerify=false) const;
	// ok.ClothGpuVerify (diagnosis, default off): with ok.ClothGpu 2 the garment stays the GPU's and the CPU route's moves
	// are worked out as well, so the gate compares the two in the one frame (ClothGpuMoves with bVerify reads them).
	static void SetClothGpuVerify(bool bOn);
	// And the positions those moves are measured from (ok_cloth_gpu_verify_base), one per source vertex: the GPU pushes
	// from its own skinned positions, so the moves agree only where the baselines do.
	bool ClothGpuVerifyBase(int32 Part,int32 SourceCount,TArray<FVector3f>& Out) const;
	// And how often the flip rounds halved each vertex's push (ok_cloth_gpu_verify_halvings): halving is the only `* 0.5`
	// either route does, so a move 2^k times the other's means the two counted k different flipped triangles.
	bool ClothGpuVerifyHalvings(int32 Part,int32 SourceCount,TArray<uint32>& Out) const;
	// And the stage the push works from (ok_cloth_gpu_verify_lift): the cloth's follow and the lift, per source vertex.
	// OutRan: bit 0 the follow ran this pose, bit 1 the lift did (a stage that never ran leaves zeroes, which reads just
	// like "it ran and moved nothing"). OutSerial: the field it was worked out against, to put beside the GPU's.
	bool ClothGpuVerifyLift(int32 Part,int32 SourceCount,TArray<FVector3f>& OutFollow,TArray<FVector3f>& OutLift,uint32& OutRan,uint32& OutSerial) const;
	// His penis past her skin folded under it (ok_penis_clip_deltas, his skeleton space): At where he comes out, Normal
	// her skin's outward normal there, Axis the way he points, InsetM how much further under her skin; his penis vertex
	// indices and moves in the mesh's own space.
	bool PenisClipDeltas(const FVector& At,const FVector& Normal,const FVector& Axis,TArray<uint32>& OutIndices,TArray<FVector3f>& OutDeltas,float InsetM=0.f) const;
	// Her hair hangs under its weight (true) or keeps the card's DynamicBone parameters: the chains changed now.
	int32 HangHair(bool bOn);
	/** Replaces her hair with a HairDeck result (cards_seed<s>.json, chains beside it); rebuild the meshes after. */
	bool ApplyHairDeck(const FString& CardsJson,const FString& OptsJson,FString& OutReport);
	/** The HairDeck hair her card keeps (okHk) put on: 0 put on, 2 the card keeps none, 1 error (OutReport). */
	int32 ApplyCardHairDeck(FString& OutReport);
	/** Session part indices of her accessories that are not her hair (bunny ears, hats...), left out of a HairDeck face picture. */
	TArray<int32> NonHairAccessories() const;
	// His penis root turned so his penis points along UnityDir (his skeleton space): written as his FK, applied after the
	// pair contacts. False: no penis. OutDegrees: turned now.
	bool AimPenis(const FVector& UnityDir,float& OutDegrees);
	// His penis length (times along his dan bones) and size (his penis root scale) from the next frame (ok_set_penis_size).
	bool SetPenisSize(float Length,float Scale);
	// For points in her skeleton space (Unity metres): how far out of her skin near her entrance (metres, below 0 inside, 1e9
	// with no skin near), the way out of her there and the nearest skin's distance from her entrance at rest (ok_skin_check):
	// five floats a point.
	bool SkinCheck(const TArray<FVector>& UnityAt,TArray<float>& Out) const;
	// Her tear's way down her face as she is posed now (Unity, her skeleton space): points and her skin's normal at each.
	bool FaceTearPath(const FVector& UnityFrom,const FVector& UnityDown,float StepM,float LiftM,int32 Count,TArray<FVector>& OutPoints,TArray<FVector>& OutNormals) const;
	bool StaticInteractionFrame(float Delta);
	bool Skin();
	TArray<float> ShapeBody() const;
	TArray<float> ShapeFace() const;
	int32 CoordinateCount() const;
	int32 SkelBoneCount();
	bool SkelBoneAt(int32 Index, OkBoneView& Out);
	int32 MorphCount(int32 PartIndex) const;
	bool MorphAt(int32 PartIndex, int32 MorphIndex, OkMorphView& Out) const;
	bool MouthPair(int32 PartIndex, int32 Pattern, int32& Close, int32& Open) const;
	int32 MouthPatternCount(int32 PartIndex) const;
	int32 FacePatternCount(int32 PartIndex, int32 Control) const;
	bool FacePair(int32 PartIndex, int32 Control, int32 Pattern, int32& Close, int32& Open) const;
	float FaceBaselineWeight(int32 PartIndex, int32 Morph) const;
	float FaceDefaultRate(int32 Control) const;
	float FaceRuntimeSetting(int32 Setting) const;
	float EyeMaterialSetting(int32 PartIndex, int32 Setting) const;
	bool SetEyeGaze(float LeftH, float RightH, float Vertical);
	bool SetBlush(float Rate);
	// For AKKPreviewActor's live face (KKPreviewLiveFace.cpp), on the game thread.
	OkSession* RawForLiveFace() const { return Handle.Get(); }
	/** Her head and body of a card alone, as Open opens them (looks.rs): what a face or body setting can change. */
	bool OpenLooks(const FString& GameRoot, const FString& CardPath, int32 Outfit, FString& OutError, const uint8* Clothes, int32 Scope);
	/** `Now` (from OpenLooks) keeps the parts this session draws differently; Indices: theirs here. False: she has to be loaded. */
	bool LookChanges(FOkSession& Now, int32 Scope, TArray<int32>& Indices, FString& Why) const;
	void TakeLooks(const FOkSession& Now, const TArray<int32>& Indices);
	/** When LookChanges says no: whether only her head is another. HeadKeep cuts `this` down to its head (any thread), HeadTake
	    puts it on `this`: its parts come last, Gone are the numbers of those that are no more. */
	bool HeadFits(FOkSession& Now, bool bFaceOnly, FString& Why, bool* bMore = nullptr) const;	// bMore: her other looks are to be asked for once more after it
	bool HeadKeep(FString& Why);
	bool HeadTake(FOkSession& Now, TArray<int32>& Gone, FString& Why);
	bool SetIrisSmall(float Rate);
	// For AKKPreviewActor's live body (KKPreviewLiveBody.cpp), on the game thread.
	OkSession* RawForLiveBody() const { return Handle.Get(); }
	/** Her pupils drawn Scale times as large; 1 is as on her card. */
	bool SetPupilScale(float Scale);
	/** Her pupils drawn off their place, in iris texture units. */
	bool SetPupilOffset(float X, float Y);
	/** Her pupils across and down, on top of their scale. */
	bool SetPupilStretch(float Across, float Down);
	int32 EyeLookPatternCount() const;
	bool StepEyeLook(const FVector& UnityTarget, int32 Pattern, float DeltaSeconds, bool Enabled, float* Rates);
	bool ApplyAnimTime(float Time);
	bool ApplyAnimFrame(float Time, float DeltaSeconds);
    bool SkinDisplayExceptPrivate(TConstArrayView<int32> Parts,TConstArrayView<uint64> Revisions);
    /** The parts drawn on the GPU from their palettes from now on: playback no longer skins them on the CPU. */
    bool SetSceneGpuParts(TConstArrayView<int32> Parts,TConstArrayView<uint64> Revisions);
    bool QueryPrivateSkinGeometry(int32 Part);
	bool QueryPrivateSkinGeometryBatch(TConstArrayView<int32> Parts);
	bool ExternalBodyPoseAt(int32 Bone, OkBodyPose& Out);
	bool ApplyExternalBodyFrame(float Time, float DeltaSeconds, const TArray<OkBodyPose>& Poses);
	bool BuildUnrealBodyFrame(const FReferenceSkeleton& Ref, UAnimSequence* Sequence, float Time, TArray<OkBodyPose>& Out);
	bool ApplyUnrealFrame(const FReferenceSkeleton& Ref, UAnimSequence* Sequence, float Time, float DeltaSeconds);
	float AnimDuration();
	bool SetStudioAnimation(const FString& Key, bool IsH, float Height, float Breast, bool IsMotion, float Motion,
		const FString& YureSource=FString(), const FString& YureOwner=FString(), int32 PVMask=15);
	int32 StudioYureFlag(int32 Index) const;
	bool SetStudioPV(int32 Mask, bool FK);
	int32 StudioPVFlag(int32 Index) const;
	int32 StudioPVBone(int32 Index, bool Source);
	bool IsAnimLooping();
	TArray<FString> ClipNames() const;
	TArray<FString> ClipSources() const;
	TArray<FString> ClipNamesForSource(const FString& Source) const;
	// Successful selection enters source Animator playback after Open's T-pose.
	bool SetAnimClip(const FString& Name, const FString& NativeMakerRoot = FString());
	bool SetAnimSceneMode(int32 Mode);
	// Pins only the limb size corrections' scene (0 clears, 1..=4 as SetAnimSceneMode); every other per-scene
	// decision, the ExpressionBone above all, keeps following SetAnimSceneMode / the clip (ok_extract.h).
	bool SetLimbSceneMode(int32 Mode);
	int32 AnimationFloatCount() const;
	bool AnimationFloatAt(int32 Index, FString& Name, float& Value, float& Min, float& Max) const;
	bool SetPairThird(FOkSession* Third,const FString& Motion,bool bSwapped); // ok_animation_pair_set_third
	bool SetAnimationFloat(const FString& Name, float Value);
	TArray<FString> AnimationTriggers() const;
	bool SetAnimationTrigger(const FString& Name);
	bool CrossFadeAnimation(const FString& Name,float NormalizedDuration,float NormalizedOffset);
	bool CrossFadeAnimationLayer(const FString& Name,int32 Layer,float NormalizedDuration,float NormalizedOffset);
	float AnimationElapsed() const;
	float AnimationTransitionSourceLength() const;
	float AnimationLayerTransitionSourceLength(int32 Layer) const;
	bool IsAnimationLayerTransitioning(int32 Layer) const;
	bool IsAnimationTransitioning() const;
	int32 HandShapeCount() const;
	bool SetHandShape(int32 Side, bool Enabled, int32 A, int32 B, float Blend);
	FString NativeAnimationPairs() const;
	FString NativePairClip(const FString& Key,int32 Layer) const;
	static bool ApplyPairedFrame(FOkSession& Female, FOkSession& Male,float Time,float Delta,
		const FString& State,const FString& FemaleMotion,const FString& MaleMotion,FString& Error,
        FOkPrivateSkinCallback Callback=nullptr,void* Context=nullptr);
    static bool ApplyPairedFrameGpu(FOkSession& Female,FOkSession& Male,float Time,float Delta,const FString& State,const FString& FemaleMotion,const FString& MaleMotion,
        TConstArrayView<int32> FemaleParts,TConstArrayView<uint64> FemaleRevisions,TConstArrayView<int32> MaleParts,TConstArrayView<uint64> MaleRevisions,FString& Error);

private:
	friend class FOkAppearanceContext;
	friend class FOkLowPoly;
	friend class FOkAnimBridge;
	friend class FOkAnimPlayer;
	friend class FOkAnimBatch;
	friend class FOkSkinnedItem;
	FOkSessionHandle Handle;
	// Capacity hints only: native validates and solves the current pose on every read.
	mutable TMap<int32, int32> SkinPaletteCapacityHints;
	mutable TMap<int32, int32> PrivateSkinStageCapacityHints;
	bool bPortable = false;
 bool bSharedAnimation = false;
 bool bPhysXSecondary = false;
 int8 ExternalAnimation = -1;
 /** Sends bPhysXSecondary and ExternalAnimation to a newly adopted native session. */
 void ApplyPhysXSecondary() const;
};

/** The son gate's Studio case for the opens made while this is alive, on the thread that made it. The destructor
 *  clears it on every way out (early return, a failed open): the opens run on pooled threads, and one left in the
 *  Studio case would take a later card's son away only now and then. A no-op when bStudio is false. */
struct FSonGateStudioScope
{
	explicit FSonGateStudioScope(bool bInStudio) : bStudio(bInStudio) { if (bStudio) FOkSession::SetSonGateStudio(true); }
	~FSonGateStudioScope() { if (bStudio) FOkSession::SetSonGateStudio(false); }
	FSonGateStudioScope(const FSonGateStudioScope&) = delete;
	FSonGateStudioScope& operator=(const FSonGateStudioScope&) = delete;
private:
	bool bStudio;
};

struct SkinnedItem;
/** A prefab with an Animator of its own (the H caress hands, fingers, tongue, toys): its skinned meshes on its own bones,
 *  posed by states of its controller. It is drawn by a FOkSession of the same library prefab (OpenOkModel), whose parts
 *  PoseSession rewrites; the caller refreshes the actor that shows that session (AKKPreviewActor::RefreshEditorGeometry). */
class KKUNITYBUNDLE_API FOkSkinnedItem
{
public:
	FOkSkinnedItem() = default;
	~FOkSkinnedItem() { Close(); }
	FOkSkinnedItem(const FOkSkinnedItem&) = delete;
	FOkSkinnedItem& operator=(const FOkSkinnedItem&) = delete;
	bool Open(const FString& Library, const FString& ModelId, const FString& Prefab, FString& OutError);
	void Close();
	bool IsOpen() const { return Item != nullptr; }
	/** Takes Other's open item (Other is left closed): an item opened on a worker handed to the one that draws it. */
	void TakeFrom(FOkSkinnedItem& Other) { if (this != &Other) { Close(); Item = Other.Item; Other.Item = nullptr; } }
	/** Poses the item Seconds into State (a key of AnimRoot, e.g. ControllerLayerState) with the controller's float
	 *  parameters and writes its vertices into Session's parts of the same names: the parts written, -1 on error. */
	int32 PoseSession(FOkSession& Session, const FString& AnimRoot, const FString& State, float Seconds, const TMap<FString, float>& Values);
	/** A controller's state in a states: source: on override layer Layer (> 0, its index in the controller) or its base
	 *  state (Layer <= 0); empty when it has none. */
	static FString ControllerLayerState(const FString& AnimRoot, const FString& Source, const FString& Owner, int32 Layer);
private:
	SkinnedItem* Item = nullptr;
};

// Owned handles are kept alive by worker captures. Join all calls before
// destruction; commit may access the live session only on the game thread.
class KKUNITYBUNDLE_API FOkAppearanceCandidate
{
public:
 ~FOkAppearanceCandidate();
 FOkAppearanceCandidate(const FOkAppearanceCandidate&)=delete;
 FOkAppearanceCandidate& operator=(const FOkAppearanceCandidate&)=delete;
 bool Info(FString& Json) const;
 bool Texture(int32 Part,int32 Slot,TArray<uint8>& Bytes) const;
 bool CardMetadata(TArray<uint8>& Bytes) const;
private:
 friend class FOkAppearanceContext;
 FOkAppearanceCandidate()=default;
 void* Handle=nullptr;
};
class KKUNITYBUNDLE_API FOkAppearanceCheckpoint
{
public:
 ~FOkAppearanceCheckpoint();
 FOkAppearanceCheckpoint(const FOkAppearanceCheckpoint&)=delete;
 FOkAppearanceCheckpoint& operator=(const FOkAppearanceCheckpoint&)=delete;
 uint64 Revision() const;
 bool Export(const FString& Path,FString& Error) const;
private:
 friend class FOkAppearanceContext;
 FOkAppearanceCheckpoint()=default;
 void* Handle=nullptr;
};
// Exact-slot accessory transaction. Owns its prepared renderers; nothing is
// published until Commit. Not yet exposed as a supported UI target.
class KKUNITYBUNDLE_API FOkAppearanceGeometryCandidate
{
public:
 ~FOkAppearanceGeometryCandidate();
 FOkAppearanceGeometryCandidate(const FOkAppearanceGeometryCandidate&)=delete;
 FOkAppearanceGeometryCandidate& operator=(const FOkAppearanceGeometryCandidate&)=delete;
 bool Info(FString& Json) const;
 bool CardMetadata(TArray<uint8>& Bytes) const;
private:
 friend class FOkAppearanceContext;
 FOkAppearanceGeometryCandidate()=default;
 void* Handle=nullptr;
};
// Low-poly companion of an exported card: each renderer remeshed with
// instant-meshes, skin carried over onto the shared rig, written as binary
// glTF beside the card. Capture copies the session on the game thread; the
// handle owns no session state, so Export may run on a worker thread.
class KKUNITYBUNDLE_API FOkLowPoly
{
public:
 ~FOkLowPoly();
 FOkLowPoly(const FOkLowPoly&)=delete;
 FOkLowPoly& operator=(const FOkLowPoly&)=delete;
 static TSharedPtr<FOkLowPoly,ESPMode::ThreadSafe> Capture(FOkSession& Session,FString& Error);
 // Writes <card>.lowpoly.glb and <card>.lowpoly.json. Budget<=0: default.
 bool Export(const FString& CardPath,int32 Budget,FString& Summary,FString& Error) const;
 static FString GlbPath(const FString& CardPath);
private:
 FOkLowPoly()=default;
 void* Handle=nullptr;
};
class KKUNITYBUNDLE_API FOkAppearanceContext
{
public:
 FOkAppearanceContext()=default;
 ~FOkAppearanceContext();
 FOkAppearanceContext(const FOkAppearanceContext&)=delete;
 FOkAppearanceContext& operator=(const FOkAppearanceContext&)=delete;
 bool Open(const FString& Root,const FString& Card,const FString& Resources,const FString& Cache,int32 Outfit,FString& Error);
 TSharedPtr<FOkAppearanceCandidate,ESPMode::ThreadSafe> Prepare(const FString& Target,const FString& Item,FString& Error);
 bool Commit(FOkAppearanceCandidate& Candidate,FOkSession& Session,bool Apply,FString& Error);
 TSharedPtr<FOkAppearanceCheckpoint,ESPMode::ThreadSafe> Capture(FString& Error);
 TSharedPtr<FOkAppearanceCheckpoint,ESPMode::ThreadSafe> Capture(FOkAppearanceCandidate& Candidate,FString& Error);
 TSharedPtr<FOkAppearanceGeometryCandidate,ESPMode::ThreadSafe> PrepareGeometry(const FString& Target,const FString& Item,FString& Error);
 // Independent owned session (added renderers + global rig) for unregistered
 // UE staging. It is never a publication input; Commit uses the candidate.
 bool StageGeometry(const FOkAppearanceGeometryCandidate& Candidate,FOkSession& Destination,FString& Error);
 TSharedPtr<FOkAppearanceCheckpoint,ESPMode::ThreadSafe> Capture(FOkAppearanceGeometryCandidate& Candidate,FString& Error);
 // Apply=false validates only. A rejected commit retains the candidate.
 bool CommitGeometry(FOkAppearanceGeometryCandidate& Candidate,FOkSession& Session,bool Apply,FString& Error);
private:
 void* Handle=nullptr;
};

/** OK base library models (.okmodel): contents, edits (overlay applied whenever the model is read) and textures. */
struct KKUNITYBUNDLE_API FOkModel
{
	/** <library>/models/xx/<id>.okmodel -> library and id. */
	static bool Locate(const FString& ModelPath, FString& OutLibrary, FString& OutId);
	static bool Info(const FString& Library, const FString& ModelId, FString& OutJson, FString& OutError);
	static bool GetEdits(const FString& Library, const FString& ModelId, FString& OutJson);
	static bool SetEdits(const FString& Library, const FString& ModelId, const FString& Json, FString& OutError);
	/** First prefab of the model with shown meshes (cheap; Info lists the whole model). */
	static bool FirstPrefab(const FString& Library, const FString& ModelId, FString& OutPrefab, FString& OutError);
	// Save the model with its current edits as a new library model; OutModelId is the new id.
	static bool SaveAs(const FString& Library, const FString& ModelId, FString& OutModelId, FString& OutError);
	static bool TexturePng(const FString& Library, const FString& ModelId, const FString& Texture, TArray<uint8>& OutPng);
};
