#pragma once

#include "CoreMinimal.h"
#include "OKSceneDocument.h"
#include "OKAudioMasterClock.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "InputCoreTypes.h"
#include "Layout/Visibility.h"
#include "Tickable.h"
#include "UObject/Object.h"
#include "OKStudioGame.generated.h"

class AOKSceneActor;
class ACameraActor;
class SOKStudioPanel;
class SWidget;

/** The studio view's camera: the scene camera's near plane (Unreal has one global near plane otherwise). */
UCLASS()
class OKSTUDIO_API UOKStudioViewCamera : public UCameraComponent
{
	GENERATED_BODY()
public:
	/** Near clipping plane (cm); <= 0: the engine's. */
	float NearClip = 0.f;
	/** Orthographic view of the active scene camera (width cm; far plane cm, <= 0: far). */
	bool bOrtho = false;
	float OrthoViewWidth = 400.f, FarClip = 0.f;
	virtual void GetCameraView(float DeltaTime, FMinimalViewInfo& DesiredView) override;
};

UCLASS()
class OKSTUDIO_API AOKStudioViewer : public ACameraActor
{
	GENERATED_BODY()
public:
	AOKStudioViewer(const FObjectInitializer& Initializer);
};

/** A seat found in the scene (U264): read from its mesh, map parts have no names to go by. */
struct FOKChair
{
	FBox Box = FBox(ForceInit);
	int32 Item = -1;
	/** The height of the seat's top; where the hips go on it; the way a person on it looks. */
	double SeatZ = 0.;
	FVector2D Hips = FVector2D::ZeroVector;
	double Yaw = 0.;
	/** How far along the way it looks the seat ends: knees go past it. */
	double Edge = 0.;
	/** A backrest told Yaw; without one, nothing but an item's turn or a desk beside it says. */
	bool bFacing = false;
};

/**
 * OK Studio inside the game: the shared scene tree shown in the running world, an orbit viewer camera and a Slate
 * panel (outliner, object properties, scene files). Started by `OKStudio.Play [scene.okscene]`.
 */
UCLASS()
class OKSTUDIO_API UOKStudioGame : public UObject, public FTickableGameObject
{
	GENERATED_BODY()

public:
	/** The running studio, if any. */
	static UOKStudioGame* Get();
	/** Starts the studio in a world (empty file: a new scene). */
	static UOKStudioGame* Start(UWorld* World, const FString& File, FString& OutError);
	void Stop();

	UPROPERTY()
	TObjectPtr<UOKSceneDocument> Document;

	UPROPERTY()
	TObjectPtr<AOKSceneActor> SceneActor;

	UPROPERTY()
	TObjectPtr<ACameraActor> Viewer;

	/** Orbit viewer (free camera): focus point, yaw / pitch / horizontal FOV (degrees) and distance (cm). */
	FVector Focus = FVector(0.f, 0.f, 90.f);
	float Yaw = -90.f;
	float Pitch = -8.f;
	float OrbitFov = 40.f;
	float Distance = 380.f;
	FVector StartFocus = FVector::ZeroVector;
	float StartDistance = -1.f;

	FString File;
	/** The primary selection: the guide's pivot and the object the detail windows show (also in Selection). */
	int32 SelectedId = -1;
	/** Every selected object (the guide, delete, duplicate, hide and copy act on all of them). */
	TArray<int32> Selection;
	bool IsSelected(int32 Id) const { return Selection.Contains(Id); }
	/** Selects these objects; Primary (default: the last) becomes SelectedId. */
	void SelectMany(const TArray<int32>& Ids, int32 Primary = -1);
	/** Adds an object to the selection or takes it out (Ctrl / Shift click). */
	void ToggleSelect(int32 Id);
	/** Selected objects that are not under another selected object (a moved parent carries its children). */
	TArray<int32> SelectionRoots() const;

	/** The object under a panel position (-1: none): characters by their skeleton, other objects by their bounds; the
	 *  nearest to the camera wins. */
	int32 PickObject(const FVector2D& Position) const;
	/** World bounds of an object (a character's bones, an item's meshes; a light or camera: a small box). */
	bool WorldBounds(int32 Id, FBox& Out) const;
	/** Points the free view at the selection, far enough to see all of it; bFace: at one character's face, close up (the
	 *  look, neck and expression pages edit what the face shows). */
	void FocusSelection(bool bFace = false);
	/** The view is as FocusSelection left it (nobody moved it since): it can follow the open area. */
	bool ViewStillFramed() const;
	void Reframe() { FocusSelection(bFramedFace); }
	FVector FramedFocus = FVector::ZeroVector;
	float FramedDistance = -1.f, FramedYaw = 0.f, FramedPitch = 0.f;
	bool bFramedFace = false;
	/** The whole figure of a character just added, while the view is still the initial one (U212). */
	void FrameFirstCharacter(int32 Id);
	/** The view a map just opened with: the first character may still reframe it (U262: head and feet were cut). */
	void NoteStartView() { StartFocus = Focus; StartDistance = Distance; }
	/** Pans the free view so object Id stands in the open part of it, when Covered (0..1 of the view) hides it (U263). */
	bool KeepInOpenView(int32 Id, const FBox2D& Covered);
	/** The boxes of the map and the scene's items a seat could be in. */
	void FindChairs(TArray<FBox>& Out, TArray<int32>* OutItems = nullptr) const;
	/** The seat at a point of the view, the nearest of several: on a sofa or bench the place clicked. */
	bool ChairAt(const FVector2D& Position, FOKChair& Out) const;
	/** Stands character Id at a seat, looking the way it does. */
	bool SeatAt(int32 Id, const FOKChair& Chair);
	/** With its sitting motion on: the hips on the seat, wherever the motion has them. */
	bool HipsOver(int32 Id, const FOKChair& Chair, bool* OutBehindDesk = nullptr);
	/** Where a bone of a character is now. */
	bool BoneAt(int32 Id, const TCHAR* Bone, FVector& Out) const;
	/** A new item the size of furniture goes down onto the floor and out of what stands there (U265). False while it is not built. */
	bool LandFurniture(int32 Id, bool& bMoved);
	/** The selected items and characters go onto the surface seen behind them, along the line of sight; furniture straight down. How many moved. */
	int32 DropOnSurface();
	/** The part of the view no panel covers, as fractions of the view (0..1, y down); the panel keeps it current. Framing
	 *  centres there and sizes the distance to it. */
	FBox2D ClearView = FBox2D(FVector2D(0.f, 0.f), FVector2D(1.f, 1.f));
	/** The last AddCharacter found no free spot near the view (on a map full of furniture): it stands at the focus. */
	bool bLastAddBlocked = false;
	/** Free view presets: 0 front, 1 right side, 2 top, 3 back, 4 left side, 5 the view a new scene opens with. */
	void ViewPreset(int32 Preset);
	/** View bookmarks 0..9 (kept in the scene). */
	void SaveBookmark(int32 Slot);
	bool LoadBookmark(int32 Slot);
	/** A camera object at the current view (selected); returns its id. */
	int32 CameraFromView();
	/** Moves a camera object to the current view. */
	bool StoreViewInCamera(int32 Id);
	/** Views through the next scene camera (after the last: the free view). */
	void NextCamera();

	/** Broadcast when the studio closes (the caller restores its own UI). */
	FSimpleMulticastDelegate OnStopped;
	/** Closes the studio on the next tick (safe from its own buttons). */
	void RequestStop() { bStopRequested = true; }
	/** What the system menu calls the item that closes the studio, said by whoever opened it: the card reader says
	 *  「返回讀卡器」 (that is where it goes). Empty: 「離開工作室」. It was 「返回標題」 everywhere, but no route leads to
	 *  a title screen -- from the reader it goes back to the reader, alone it closes the program (C7, 2026-12-21). */
	FString QuitLabel;
	/** Adds a character object for a card (OK card or KKS card) and selects it. */
	int32 AddCharacter(const FString& Card, int32 Outfit);
	/** After a map change: the characters at the scene's root with no map ground under them, or inside the map's
	 *  furniture, move to the nearest spot that has ground (U146). Returns how many moved. */
	int32 SettleCharactersOnMap();
	/** With nobody in the scene: the view's focus off the map's furniture onto free ground, seen past it (U156). */
	bool FrameMapStart();

	/** Adds an object under the selected folder (or next to the selected object) and selects it. */
	int32 Add(EOKSceneObjectKind Kind);
	/** A new scene's 主光: Studio's character light, on the characters and items only. */
	int32 AddMainLight();
	void Select(int32 Id);
	bool Save(const FString& Path, FString& OutError);
	bool Load(const FString& Path, FString& OutError);
	/** Drop the current scene and its source/image caches before another independent load. */
	void ReleaseSceneResources();
	/** Whether the scene's clock follows the timeline (else motions run on their own, as Studio's do). */
	void UpdateTimelineDriven();
	/** The timeline was used in this scene: from then on a file motion (a VMD) stays where it put it. */
	bool bTimelineUsed = false;
	/** The self test reads what it just added: SyncNow builds everything before it returns. */
	bool bSyncBuildsAll = false;
	/** Goes up each time the scene is replaced: work started on the old scene must not land on the new one (U251). */
	int32 SceneSerial = 0;
	/** Cards the character picker offers (Content/CharacterCards). */
	static TArray<FString> AvailableCards();
	/** Scene files of the in-game list: UserData/Studio/scene/*.okscene, newest first. */
	static FString SceneDirectory();
	static TArray<FString> SceneFiles();
	/** The picture saved beside an .okscene (a PNG without scene data, so the lists leave it out). */
	static FString ScenePictureFile(const FString& Scene);

	/** Guide object (gizmo) of the selection: 0 move, 1 rotate, 2 scale. */
	int32 GuideMode = 0;
	/** The transform bar's 主軸 switch: false hides the guide (and its handles cannot be dragged). */
	bool bShowGuide = true;
	/** HS2Studio6 視窗格線: a 10 m ground grid (50 cm cells) on the scene's floor. */
	bool bShowGrid = false;
	/** 隱藏全部輔助: no gizmo, pose points, look point, light reach, selection boxes or grid (and the gizmo cannot be grabbed). */
	bool bHideHelpers = false;

	/** The studio panel (null before the viewport has one). */
	SOKStudioPanel* GetPanel() const { return Panel.Get(); }
	/** The studio UI's command table (buttons, shortcuts and OKStudio.Cmd run the same commands). */
	bool RunUiCommand(const FString& Id, const FString& Arg);
	/** Open windows, menus, toggles, selection and the command ids, as JSON (OKStudio.UiState). */
	FString UiStateJson() const;
	/** The studio UI's widget rects in canvas units, as JSON comparable with the HS2Studio6 layout dumps (OKStudio.UiLayout). */
	FString UiLayoutJson() const;
	/** FK bone the guide turns (empty: the selected object). A bone guide is always the rotate rings on the bone's own
	 *  local axes; dragging writes the bone's FK rotation. */
	FString GuideBone;
	/** IK effector whose target the guide moves (-1: none); a move guide in world axes at the target. */
	int32 GuideIk = -1;
	/** World position of an IK target of the selected character (false: no such target). */
	bool IkTargetWorld(int32 Effector, FVector& Out) const;

	/** One guide handle in panel coordinates: axis 0..2 (X, Y, Z), 3 uniform scale, 4..6 the planes XY, YZ, XZ (move),
	 *  10..12 the character's own move axes shown small beside a bone or IK guide. */
	struct FGuideHandle
	{
		int32 Axis = 0;
		TArray<FVector2D> Points;
		bool bClosed = false;
		/** A filled plane square. */
		bool bFilled = false;
	};
	/** Handles of the selected object (false when nothing is selected or it is off screen). */
	bool GuideHandles(TArray<FGuideHandle>& Out, FVector2D& Center, double& CmPerPixel) const;
	/** Handle under a panel position (-1: none). */
	int32 HitGuide(const FVector2D& Position) const;
	/** Drags a handle by a mouse movement (panel units): moves along, rotates about or scales the selection. */
	bool ApplyGuideDrag(int32 Axis, const FVector2D& Delta);
	/** A handle drag from mouse down to up: the whole movement so far is applied to where the selection started, snapped
	 *  to the settings' steps while bSnap is on or Ctrl is held. */
	void BeginGuideDrag(int32 Axis);
	bool DragGuide(const FVector2D& Delta, bool bCtrl);
	void EndGuideDrag();
	bool IsGuideDragging() const { return DragAxis >= 0; }
	/** Blender's G / R / S (U279): the selection follows the mouse with no button held; X / Y / Z lock that axis (the same
	 *  key again frees it), a left click or Enter keeps the change, a right click or Esc puts the selection back. Kind 0
	 *  moves (free: on the plane facing the view), 1 turns (free: about the axis nearest the view), 2 scales (free: all
	 *  three). Objects only: with a bone or IK guide shown it does not start. */
	bool BeginModal(int32 Kind);
	void ModalDrag(const FVector2D& Delta);
	void SetModalAxis(int32 Axis);
	void EndModal(bool bKeep);
	bool IsModal() const { return ModalKind >= 0; }
	int32 ModalKind = -1;
	int32 ModalAxis = -1;
	/** The guide's axes: the world's, or the object's own (local). */
	bool bLocalAxes = false;
	/** Snap moves, turns and scales to the settings' steps (Ctrl does it while held). */
	bool bSnap = false;
	/** What the drag changes now ("移動 X +12.0 cm"), for the status line. */
	FString GuideReadout;
	/** The user is dragging something in the UI (a slider, the view): outside edits wait. */
	bool bUserDragging = false;
	/** Free-fly keys held while the right button is down in the view (W A S D Q E). */
	TSet<FKey> FlyKeys;
	bool bFlying = false;
	/** Turns the free view about the camera itself (fly mode) instead of around its focus. */
	void Look(float DeltaYaw, float DeltaPitch);

	/** Unsaved changes since the scene was saved or opened. */
	bool bDirty = false;
	/** Why edits from outside (the control channel) wait now (empty: they need not). */
	FString BusyReason() const;
	/** Auto backup (Saved/OKStudio/Backup): writes one now unless the scene is unchanged since the last (bForce: always). */
	FString BackupNow(bool bForce);
	static FString BackupDirectory();
	/** Backups, newest first. */
	static TArray<FString> BackupFiles();
	/** Objects the last open could not show (id, name, why). */
	TArray<FString> LoadReport() const;

	/** Timeline time (seconds) and playback (keyed objects follow while playing or when the time is moved). */
	float TimelineTime = 0.f;
	bool bTimelinePlaying = false;
	/** Playback speed and the loop range (LoopEnd <= LoopStart: the whole timeline). */
	float TimelineSpeed = 1.f;
	float LoopStart = 0.f, LoopEnd = 0.f;
	void SetTimelineTime(float Time);
	FOKStudioVngeRuntime& Vnge();
	const FOKStudioVngeRuntime* GetVnge() const { return VngeRuntime.Get(); }

	/** Prevents mouse orbit/pan/zoom/fly in the viewport from clearing Document->ActiveCamera = -1 while following an MMD/scene camera. */
	bool bLockActiveCamera = false;
	/** Live non-destructive calibration offset applied to the active scene/MMD camera in UpdateViewer. */
	FVector MmdCameraOffset = FVector::ZeroVector;
	float MmdCameraYawOffset = 0.f;
	float MmdCameraFovOffset = 0.f;
	/** Finds the MMD system camera id in Document (-1 if none). When bOnlyMmdScene is true, only matches cameras named MMD/MMDD or tracked cameras in a VMD scene. */
	int32 FindMmdCameraId(bool bOnlyMmdScene = false) const;
	bool bMuteSound = false;
	float SoundVolume = 1.f;
	FOKAudioMasterClock AudioMasterClock;
	void StopSceneAudio();
	void UpdateSceneAudio();
	/** Resolved path of Document->SoundFile (relative to the scene file's folder or project root when not absolute); empty when missing. */
	FString SceneSoundFile() const;
	/** The sound menu's files: the scene's BGM (the library's Ogg) and its outside sound (relative to the scene file's
	 *  folder when not absolute); empty when there is none or the file is missing. */
	FString BgmFile() const;
	FString OutsideSoundFile() const;
	/** Whether the BGM / outside sound is audible now (still loading or ended: false). */
	bool IsBgmPlaying() const;
	bool IsOutsideSoundPlaying() const;
	/** The voice list entry character `Id` is speaking (-1: none, still loading or ended). */
	int32 VoicePlayingIndex(int32 Id) const;
	/** How long the scene's sound runs (0: none, or it cannot be read). */
	float SceneSoundSeconds();
	/** Voices on the timeline (U233): the clip's sound file (empty: not there), its label and length (1 s until decoded). */
	FString VoiceClipFile(const FOKSceneVoiceClip& Clip) const;
	FString VoiceClipName(const FOKSceneVoiceClip& Clip) const;
	float VoiceClipSeconds(const FOKSceneVoiceClip& Clip) const;
	/** How open the voice clips hold character `Id`'s mouth at Time: playback, scrubbing and exports all read this. */
	float VoiceMouth(int32 Id, float Time) const;
	/** Voice clips audible now. */
	int32 VoiceClipsSounding() const;
	/** Lays a clip on the character and lengthens the timeline to hold it. */
	void AddVoiceClip(int32 Id, const FOKSceneVoiceClip& Clip);

	/** Screenshot through the current view into UserData/Studio/screenshot (returns the file; empty on failure). */
	FString Screenshot(int32 Width, int32 Height, bool bTransparent = false);
	/** Renders the current view (camera, FOV, scene post-processing) at a resolution and writes a PNG, synchronously. */
	/** bTransparent: only the scene's characters and items, the rest (map, sky) transparent. */
	/** A map's picture for the map window: the view as it stands, or from inside the map if that sees next to nothing. */
	bool CaptureMapPicture(const FString& Path, FString& OutError);
	bool CaptureToPng(const FString& Path, int32 Width, int32 Height, FString& OutError, bool bTransparent = false);

	/** Exports the timeline as numbered PNG frames (UserData/Studio/movie/<time>/frame_00000.png), one per Tick. */
	FString ExportFrames(float Fps, int32 Width, int32 Height, bool bMp4 = false, float From = 0.f, float To = -1.f, const FString& Folder = FString());
	/** Stops a frame export: the frames written so far stay, no movie is made. */
	void CancelExport();
	int32 ExportFrameIndex() const { return ExportFrame; }
	/** The folder of the last frame export. */
	FString ExportFolder() const { return ExportDir; }
	/** A character's pose over the timeline (animation, FK, IK, keys) as an OK animation in UserData/Studio/anim
	 *  (returns the file; empty on failure). */
	FString ExportOkAnim(int32 Id, float Fps, FString& OutError);
	/** Encodes a PNG frame folder (frame_00000.png…) into an H.264 mp4 with Tools/ffmpeg (the first encoder that works:
	 *  NVENC, AMF, Media Foundation, OpenH264). OutEncoder: the encoder used. Audio: sound files mixed in from the
	 *  movie's start (true: looped), cut at Seconds. */
	static bool EncodeMp4(const FString& FramesDir, float Fps, const FString& OutFile, FString& OutEncoder, FString& OutError,
		const TArray<TPair<FString, bool>>& Audio = {}, float Seconds = 0.f);
	/** A movie export takes the scene's BGM and outside sound that play (U129: the mp4 had no sound). */
	bool bExportAudio = true;
	/** A PNG sequence with only the characters and items, the rest transparent (U247; a movie has no alpha). */
	bool bExportTransparent = false;
	/** The ffmpeg the movie export uses (not under version control; downloaded into Tools/ffmpeg). */
	static FString FfmpegPath();
	/** Movie export: the last mp4 written, or why it was not; LastMovieNote says when it came out without sound though
	 *  sound was asked for (U148: nothing playing gave a silent movie without a word). */
	FString LastMovie, LastMovieError, LastMovieNote;
	bool IsExporting() const { return ExportFrame >= 0; }
	int32 ExportFrameCount() const { return ExportTotal; }

	/** A story plays (OKStoryPlayer): the studio panel is hidden and the view is the story's (the orbit viewer and the
	 *  scene's active camera no longer move it). */
	void SetStoryMode(bool bOn);
	bool IsStoryMode() const { return bStoryMode; }
	/** Builds what changed in the document now (small scenes complete on return). */
	void SyncDocumentNow() { SyncNow(); }

	void Orbit(float DeltaYaw, float DeltaPitch);
	void Pan(float Right, float Up);
	void Zoom(float Steps);

	/** Undo history of the document: a change becomes one step once the document has been still for a moment (a drag or
	 *  a slider is one step); loading a scene starts a new history. Not recorded while the timeline plays. */
	void Undo();
	void Redo();
	bool CanUndo() const { return !UndoStack.IsEmpty() || bHistoryDirty; }
	bool CanRedo() const { return !RedoStack.IsEmpty(); }
	int32 UndoSteps() const { return UndoStack.Num() + (bHistoryDirty ? 1 : 0); }
	/** Records a pending change now (otherwise done on the next still tick). */
	void CommitHistory();
	/** What changed since the last step belongs to that step: one Ctrl+Z takes both back. */
	void AmendHistory();
	/** Ends the undo step a pending change is in, so a command or control op is a step of its own (changes within 0.4 s
	 *  otherwise join one step, which a drag needs). */
	void EndHistoryStep() { if (bHistoryDirty) CommitHistory(); }
	/** Around a command or control op: only the outermost one ends steps (an op that runs commands is one step). */
	void BeginStep() { if (StepDepth++ == 0) EndHistoryStep(); }
	void EndStep() { if (StepDepth > 0 && --StepDepth == 0) EndHistoryStep(); }
	int32 StepDepth = 0;
	void ResetHistory();
	/** Objects the last undo or redo left as they were (not rebuilt). */
	int32 LastHistoryKept = 0;

	/** Self test of the in-game studio; results in Saved/OKStudio/game_selftest.txt. */
	void RunSelfTest(bool bExit);
	/** Effect colour over real frames (OKStudio.EffectColorTest). */
	void RunEffectColorTest(bool bExit);
	/** Item pattern over real frames (OKStudio.PatternTest). */
	void RunPatternTest(bool bExit);
	/** OKStudio.EyeSetTest: a character's eyes patterns through their eye sets (gag eyes, pupil expression, blend shape). */
	void RunEyeSetTest(bool bExit);
	/** OKStudio.SkyTest: every Studio sky pattern on the view (up and towards the horizon), then the sky off. */
	void RunSkyTest(bool bExit);
	/** OKStudio.PostTest: Studio's fog, ambient occlusion and sun shafts (OKStudioPost) each change the picture. */
	void RunPostTest(bool bExit);
	/** Adds `Count` copies of one catalogue item (`Item`: group/category/no, default the houseplant 3/18/188 repeated in the big
	 * official scene) in batches, logging process memory and live object counts per batch (OKStudio.StressItems). */
	void RunStressItems(int32 Count, const FString& Item, bool bExit);
	/** KStudio scenes pictured from their Studio camera beside the scene card picture (OKStudio.CompareKStudio). */
	void RunKStudioCompare(const TArray<FString>& Scenes, int32 WaitFrames, bool bExit);
	/** Frame times of KStudio scenes once loaded, animations playing, no frame cap (OKStudio.PerfKStudio, OKStudioPerf.cpp). */
	void RunKStudioPerf(const TArray<FString>& Scenes, int32 SettleFrames, float Seconds, bool bExit);

	// FTickableGameObject
	virtual void Tick(float DeltaTime) override;
	virtual TStatId GetStatId() const override { RETURN_QUICK_DECLARE_CYCLE_STAT(UOKStudioGame, STATGROUP_Tickables); }
	virtual bool IsTickable() const override { return SceneActor != nullptr; }
	virtual UWorld* GetTickableGameObjectWorld() const override;

private:
	TSharedPtr<SOKStudioPanel> Panel;
	TSharedPtr<SWidget> PanelHost;
	TWeakObjectPtr<class AOKVRPanel> VrBoard;	// what PanelHost is on in VR (-OKVR)
	/** The loading box over the viewport while a scene builds (SOKStudioLoadOverlay), above the panel. */
	TSharedPtr<SWidget> LoadOverlay;
	bool bSyncPending = false;
	bool bStopRequested = false;
	bool bStoryMode = false;
	EVisibility PanelVisibility = EVisibility::Visible;
	/** Earlier document states (oldest first), undone states, and the state the history last recorded. */
	TArray<FString> UndoStack, RedoStack;
	FString HistoryState;
	/** The document as last saved or opened: undoing back to it leaves the scene unchanged (U130). */
	FString SavedState;
	/** The selection each history state was left with (restored with it; the view is not). */
	TArray<TArray<int32>> UndoSelections, RedoSelections;
	TArray<int32> HistorySelection;
	/** The timeline is posing the scene (not an edit: no history step, no unsaved mark). */
	bool bEvaluatingTimeline = false;
	/** The guide drag: its axis, the movement so far, the selection's world transforms when it started, a bone's turn. */
	int32 DragAxis = -1;
	FVector2D DragTotal = FVector2D::ZeroVector;
	/** The mouse movement since a modal G / R / S began (kept when its axis changes). */
	FVector2D ModalTotal = FVector2D::ZeroVector;
	/** Starts the guide drag for the modal kind and axis and applies ModalTotal from where the selection began. */
	bool RestartModalDrag();
	/** Puts the selection back where the modal G / R / S found it. */
	void RestoreModalStart();
	TMap<int32, FTransform> DragStart;
	float DragBoneApplied = 0.f;
	double LastBackupSeconds = 0.;
	uint32 LastBackupHash = 0;
	bool bFirstSync = true;
	bool bHistoryDirty = false;
	bool bHistoryRestoring = false;
	double LastChangeSeconds = 0.;
	void RestoreHistory(const FString& State);
	FString ExportDir;
	float ExportFps = 30.f;
	float ExportFrom = 0.f;
	float ExportReturnTime = 0.f;
	int32 ExportFrame = -1, ExportTotal = 0, ExportWidth = 1920, ExportHeight = 1080;
	bool bExportMp4 = false;
	bool bExportShotPending = false;
	void TickExport();
	TWeakObjectPtr<AActor> PreviousViewTarget;
	/** The world's own actors (the gallery's floor, sky, lights, character) hidden and its post-process volumes off while
	 *  the studio runs: a scene shows only itself, as in Studio and on the empty Entry map. Restored on Stop. */
	TArray<TWeakObjectPtr<AActor>> HiddenWorldActors;
	/** Hidden world actors whose tick was paused while the studio runs (restored on Stop). */
	TArray<TWeakObjectPtr<AActor>> PausedWorldActors;
	TArray<TWeakObjectPtr<USceneComponent>> HiddenWorldComponents;
	/** Every other mode's UI on the game viewport (the gallery's UMG, street / interaction / paint panels, HUD layers)
	 *  collapsed while the studio runs, with the visibility each had; the HUD's drawing too. Restored by Stop. */
	TArray<TPair<TWeakPtr<SWidget>, EVisibility>> HiddenViewportWidgets;
	TArray<TWeakObjectPtr<class AHUD>> HiddenHUDs;
	TArray<TWeakObjectPtr<class APostProcessVolume>> DisabledWorldVolumes;
	/** r.AllowOcclusionQueries before the studio turned it off (restored on Stop; INDEX_NONE: not changed). */
	int32 SavedOcclusionQueries = INDEX_NONE;
	TWeakObjectPtr<class UAudioComponent> SceneAudio;
	TWeakObjectPtr<class UKKSpeechWave> SceneAudioWave;
	TSharedPtr<const struct FKKSpeechPcm, ESPMode::ThreadSafe> SceneAudioPcm;
	FString LoadedSoundFile;
	bool bSteppingTimelineFromClock = false;
	bool EnsureSceneAudioPcmLoaded();
	void PollSceneAudioHardwareClock();
	/** A sound of the sound menu (FOKSceneSound): plays on its own, apart from the timeline; decoded on a worker. */
	struct FStudioSound
	{
		FString File;
		TSharedPtr<const struct FKKSpeechPcm, ESPMode::ThreadSafe> Pcm;
		/** The decode in flight (its result is taken once done). */
		TSharedPtr<struct FOKStudioSoundLoad, ESPMode::ThreadSafe> Load;
		TWeakObjectPtr<class UAudioComponent> Audio;
		bool bStarted = false;
		bool bEnded = false;
	};
	FStudioSound StudioBgm, StudioOutside;
	void UpdateStudioSound(FStudioSound& Sound, const FString& File, bool bPlay, bool bRepeat);
	void StopStudioSounds();
	/** A character's voice list playing (FOKSceneCharacter::Voices): the entry, its decoded sound and whether the
	 *  character has started saying it. */
	struct FCharacterVoice
	{
		int32 Index = 0;
		int32 Start = 0;
		FString File;
		TSharedPtr<const struct FKKSpeechPcm, ESPMode::ThreadSafe> Pcm;
		TSharedPtr<struct FOKStudioSoundLoad, ESPMode::ThreadSafe> Load;
		TWeakObjectPtr<class AKKPreviewActor> Speaker;
		bool bStarted = false;
		bool bEnded = false;
	};
	TMap<int32, FCharacterVoice> CharacterVoices;
	void UpdateCharacterVoices();
	/** Voice clips: sounds by file and the file of each clip (kept across calls from const getters). */
	mutable TMap<FString, TSharedPtr<struct FOKStudioVoiceSound, ESPMode::ThreadSafe>> VoiceSounds;
	mutable TMap<FString, FString> VoiceClipPaths;
	/** The clips sounding now, by character, start and file. */
	TMap<FString, TWeakObjectPtr<class UAudioComponent>> VoiceClipAudio;
	TSet<int32> VoiceMouthIds;
	FString VoiceClipScene;
	float VoiceClipTime = 0.f;
	const struct FOKStudioVoiceSound* VoiceClipSound(const FOKSceneVoiceClip& Clip, bool bWait) const;
	void UpdateVoiceClips();
	void StopVoiceClipAudio();
	void ApplyVoiceMouth(float Time);
	void LoadVoiceClips() const;
	/** The voice clips and the scene's sound over the export's range as a WAV (false: none sound there). */
	bool WriteExportMix(const FString& Wav);
	void UpdateViewer();
	TSharedPtr<FOKStudioVngeRuntime> VngeRuntime;
	void SyncNow();
	/** Whether a shown preview still draws stand-in materials or runtime shaders are compiling (pictures would miss it). */
	bool MaterialsPending() const;
};
