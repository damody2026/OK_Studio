#pragma once

#include "CoreMinimal.h"
#include "Blueprint/UserWidget.h"
#include "KKCardTypes.h"
#include "KKCardWriter.h"
#include "KKModIndex.h"
#include "KKLocalMods.h"
#include "KKRustExtract.h"
#include "KKSpeech.h"
#include "Components/Button.h"
#include "OKCharacterController.generated.h"

class UOKCharacterController;
class AKKPreviewActor;
struct FOKAnimationMenuJob;
struct FOKClothingWarmJob;
struct FOKAppearanceCardJob;
struct FOKCharacterMCPState;
struct FOKMakerCoordinateLoad
{
	bool bClothes;
	bool bAccessories;
	bool bOverlays;
};
/** Whether a file found under Root is not one of the user's cards: its name, or a folder between Root and it, starts
 *  with '.' (temporary or tool files such as .okremake-*.png). Card lists skip these and do not count them. */
inline bool OKIsHiddenCardPath(const FString& Path,const FString& Root=FString())
{
	FString Rel=FPaths::ConvertRelativePathToFull(Path);
	const FString Base=Root.IsEmpty()?FString():FPaths::ConvertRelativePathToFull(Root);
	// Relative to Root when there is one (folders above Root are the user's choice, not checked); else the name alone.
	if(Base.IsEmpty()||!FPaths::MakePathRelativeTo(Rel,*(Base/TEXT(""))))Rel=FPaths::GetCleanFilename(Rel);
	TArray<FString> Parts;Rel.ParseIntoArray(Parts,TEXT("/"),true);
	for(const FString& Part:Parts)if(Part.StartsWith(TEXT("."))&&Part!=TEXT(".")&&Part!=TEXT(".."))return true;
	return false;
}
// States of one paired pose prepared in the background: the first state plays as soon as it is ready, the others
// follow on several threads, and a selected state that is not ready yet jumps the queue.
struct FOKPairProgress {
    FCriticalSection Lock;
    TArray<FString> Pending;
    TSet<FString> Ready,Failed;
    FThreadSafeBool bCancelled=false; // another pose was requested: stop (the finished states stay prepared)
    FThreadSafeBool bFinished=false;
    bool Pop(FString& Out){FScopeLock Guard(&Lock);if(Pending.IsEmpty())return false;Out=Pending[0];Pending.RemoveAt(0);return true;}
    void Finish(const FString& State,bool bOk){FScopeLock Guard(&Lock);(bOk?Ready:Failed).Add(State);}
    // 1 ready, -1 failed, 0 still pending or being prepared
    int32 StateOf(const FString& State){FScopeLock Guard(&Lock);return Ready.Contains(State)?1:Failed.Contains(State)?-1:0;}
    void Bump(const FString& State){FScopeLock Guard(&Lock);if(Pending.Remove(State))Pending.Insert(State,0);}
};
struct FOKReadyPair {
    FString Json,Label;
    TMap<FString,FString> FemaleStates,MaleStates,FemaleKeys,MaleKeys;
    TSharedPtr<FOKPairProgress,ESPMode::ThreadSafe> Progress; // null: every state prepared up front
};

UCLASS()
class OPENKOIKATSU_API UOKPartnerMaleButton : public UButton
{
	GENERATED_BODY()

public:
	int32 Index = INDEX_NONE;

	UPROPERTY()
	TObjectPtr<UOKCharacterController> Owner;

	UFUNCTION()
	void HandleClick();
};

UCLASS()
class OPENKOIKATSU_API UOKClothesStateButton : public UButton
{
	GENERATED_BODY()

public:
	// 0–8 cycles one garment. 100 wears everything, 101 half-removes the
	// four body garments, 102 takes all nine garment slots fully off.
	int32 Kind = INDEX_NONE;

	UPROPERTY()
	TObjectPtr<UOKCharacterController> Owner;

	UFUNCTION()
	void HandleClick();
};

// Title row of one collapsible category in the reader's right column (KK-style drawer).
// The open state is kept in GameUserSettings [OKGalleryDrawers] <Key>, not in any save.
UCLASS()
class OPENKOIKATSU_API UOKDrawerButton : public UButton
{
	GENERATED_BODY()

public:
	FString Key;
	FString Title;
	// The text table's id for Title, so a language change can write the header again (RefreshGalleryLabels()).
	FString TitleId;
	UPROPERTY() TObjectPtr<class UTextBlock> Label;
	UPROPERTY() TObjectPtr<class UWidget> Body;
	bool bOpen = false;

	void SetOpen(bool bNewOpen, bool bSave);
	UFUNCTION() void Toggle();
};

class USlider;

class UButton;
class UCheckBox;
class UComboBoxString;
class UTextBlock;
class UImage;
class UEditableTextBox;
class UScrollBox;
class UVerticalBox;
class UHorizontalBox;
class UOKShapeSlider;
class FJsonObject;
class USizeBox;

// What ApplyUiSetProfile found running when a maker UI set took over, put back when it lets go.
struct FOKUiSetSavedProfile{int32 ClothPx=1;int32 ClothSolver=1;bool bPhysicsEnabled=true;int32 PhysicsBackend=-1;int32 RenderStyle=0;};

UCLASS()
class OPENKOIKATSU_API UOKCharacterController : public UUserWidget
{
	GENERATED_BODY()

public:
	void TickCharacterMCP();
	void CancelCharacterMCP();
	TSharedPtr<FOKCharacterMCPState> CharacterMCP;
	virtual TSharedRef<SWidget> RebuildWidget() override;

	virtual void NativeTick(const FGeometry& Geometry, float DeltaSeconds) override;

	void BeginAnimationPreparation(int32 Kind, const FString& Item, ESelectInfo::Type Type);
	void LaunchAnimationPreparation();
	void FinishAnimationPreparation(TSharedRef<FOKAnimationMenuJob> Job);
	void ShowAnimationStatus(const FString& Text, bool bError = false);
	// A fixed line from the table (not a report about what just happened): kept by id, so a language change
	// writes it again instead of leaving the last language's words on screen.
	void ShowAnimationStatusId(const TCHAR* Id);
	void OnFaceFlattenLabel(float Value);
	FString AnimationStatusId;
	// "影片動作 名稱  t=1.23s / 10.37s  第 37 幀" while a video clip plays; empty otherwise.
	FString VideoClipTimeLabel() const;
	// Plays a user video motion (`video:|name`) from the video motion panel.
	bool PlayVideoMotion(const FString& Key, const FString& Label);
	// Two-person video motion: female clip on the female, male clip on the loaded
	// partner, same origin and clock. Returns the status text.
	FString PlayVideoPair(const FString& FemaleKey, const FString& MaleKey, const FString& Label);
	// {female key, male key, label} waiting for an auto-loaded partner.
	TArray<FString> PendingVideoPair;
	// The partner is playing the male half of a video pair (cleared by any other selection).
	bool bVideoPairActive = false;
	// Same-card reloads (clothes, outfit) keep the partner; 1 = resync video pair, 2 = restart native pair state.
	int32 PairRestoreKind = 0;
	void KeepPartnerForReload();
	void RestorePairAfterReload();
	UPROPERTY() TObjectPtr<class UOKVideoMotionPanel> VideoMotionPanel;
	double VideoClipLabelAt = 0.;
	void PopulateGameClips(const TArray<FString>& Clips, const FString& Selection = FString());
 void BuildAppearanceControls(class UVerticalBox* Parent);
 void BuildPropertyControls(class UVerticalBox* Parent);
 void RebuildPropertyControls();
 void RefreshPropertyFixedLabels();
 void SetEditorProperty(const FString& Key,TSharedPtr<FJsonValue> Value);
 void ResetEditorProperty(const FString& Key);
	// A body row of the property list shown live (OKGalleryLiveBody.cpp) is not staged: what each held before, for 還原.
	bool LiveBodyRow(const FString& Key,const TSharedPtr<FJsonValue>& Value);
	TMap<FString,TSharedPtr<FJsonValue>> LiveRowStart;int32 LiveRowSelection=INDEX_NONE;
 /** 一整組顏色（`<prefix>.0..3`）：四個通道一起丟掉暫存的編輯。 */
 void ResetEditorColour(const FString& Prefix);
 /** 一整組顏色：`#RRGGBB`／`#RRGGBBAA` 寫回四個通道；格式不對時在狀態列說為什麼，不寫。 */
 void SetEditorColourHex(const FString& Prefix,const FString& Text,bool bRebuild=true);
 /** 那一組顏色現在的四個通道（暫存的編輯優先），`#RRGGBBAA` 與色塊共用。 */
 FColor EditorColour(const FString& Prefix) const;
 /** 色盤：按色塊開關那一組的三條滑桿。 */
 void ToggleColourPicker(const FString& Prefix);
 /** 色盤拖動中：只改色塊與 #碼；停下來之後由 NativeTick 寫進待套用的修改。 */
 void ColourPickerDragged(const FString& Prefix);
 void TickColourPicker(bool bFlush=false);
 FString PropertyColorOpen;	// 現在開著色盤的那一組（空＝沒開）
 UPROPERTY() TObjectPtr<class UImage> OpenColourSwatch;
 UPROPERTY() TObjectPtr<class UOKPropertyColorHex> OpenColourHex;
 UPROPERTY() TArray<TObjectPtr<class UOKPropertyColorSlider>> OpenColourSliders;
 double ColourDragAt=0;	// 最後一次拖動的時間；停了 0.2 秒就寫回
 UFUNCTION() void OnOpenProperties();
 UFUNCTION() void OnApplyProperties();
 // The original's four hair-colour settings (`CustomBase.CustomSettingSave`), **all true in a fresh install**: the
 // main colour goes to every slot, and the gradient, outline and gloss follow from it. They are the player's
 // settings, not the card's, so they live where the reader's other display settings do (GConfig,
 // GGameUserSettingsIni) and not in the card. Docs/CHARACTER_EDITOR_PARITY_HAIR_EYES.md §7.1.
 bool bHairSameSetting=true,bHairAutoSetting=true,bHairOutlineSetting=true,bHairGlossSetting=true;
 void LoadHairColourSettings();
 void SetHairColourSetting(const FString& Name,bool Value);
 // The staged hair main-colour rows turned into the action they imply, so applying them writes what the original
 // writes. Empty when nothing staged touches a slot's `baseColor`.
 TArray<TSharedPtr<FJsonValue>> HairColourOpsForStagedEdits() const;
 // One action of the original editor, applied as one write: the hair colour with its four settings writes every
 // slot's base/gradient/outline/gloss, "copy the left eye" writes seven pupil fields. The expansion is in
 // ok-extract (`appearance/ops.rs`), so the UI, the MCP and the CLI cannot drift apart on what a button means.
 // Returns the reason it did not start, or an empty string. Docs/CHARACTER_EDITOR_PARITY_HAIR_EYES.md §7.
 FString ApplyPropertyOps(const TArray<TSharedPtr<FJsonValue>>& Ops);
 // One card-rewriting request (OKGalleryProperties.cpp): the op list, or an action with its own fields.
 FString ApplyCardAction(const FString& Action,const TArray<TSharedPtr<FJsonValue>>& Ops,const TMap<FString,TSharedPtr<FJsonValue>>& Fields);
 // Live edits (OKGalleryLiveEdit.cpp): a slider or colour changes the character on screen within two frames, no card
 // rewrite, no reopen, no progress bar. True when it is shown; false and the caller goes through ApplyCardAction.
 // bFinal is the release (or a typed number, a reset): the values are then written to the working card in the background.
 bool TryLiveEdit(const FString& Key,double Value,bool bFinal);
 void SayLiveFaceCard();	// the card her face is read from again when a pick needs what Material Editor covers
 bool TryLiveEdits(const TArray<TPair<FString,double>>& Edits,bool bFinal);	// one edit of several fields: all or nothing
 bool LiveFaceEdit(const FString& Key,double Value,bool bFinal);	// OKGalleryLiveFace.cpp
 bool LiveBodyEdit(const FString& Key,double Value,bool bFinal);	// OKGalleryLiveBody.cpp
	// A paint worn at no opacity was not read when she was opened: raising it reads the picture first (false: not that case).
	bool WakeLivePaint(const FString& Key,double Value);
	TMap<FString,double> LivePaintsWaking;
	// The skin overlay page wrote Card (the working card already): what it changed on her body is drawn without an open. False,
	// or later from the reading (then she is opened): the overlays of her head changed too.
	bool TryLiveOverlays(const FString& Card);
	FString LiveOverlaysOf;	// the working card that page read before it wrote the new one
	// 「使用眉毛顏色」這類把一個顏色抄到另一處的按鈕。false＝要重開卡才看得到（頭髮也跟著變的那幾顆）。
	bool TryLiveColourCopy(const FString& Action);
	bool TryLiveEyeCopy(int32 From);	// one eye's pupil to the other, on her at once and saved behind it (OKGalleryLiveFace.cpp)
	TArray<int32> LiveCopies,LiveCopiesSaving;
 bool CanLiveEdit() const;
 TSharedPtr<FJsonValue> LiveLoadedValue(const FString& Key) const;	// what the row was read with, once a live edit moved it
 // Before anything that reads or replaces the card: true when live values are not on it yet, and Then runs once they
 // are (its FString is why they could not be written, empty when they were). False: nothing waits, go on.
 bool DeferForLiveEdits(TFunction<void(UOKCharacterController*,const FString&)> Then);
 void DropLiveEdits();	// 還原到載入時的狀態
 void TickLiveEdit();
	// The card was written again with a setting of her face or body (`Before`: the card she is shown from): only what it
	// changes of her is made and put on, behind the picture (OKGalleryLooks.cpp). Where that cannot be, she is loaded.
	void ShowEditedLooks(const FString& Before,int32 Scope,bool bMaterials=false,bool bUnseen=false);	// bMaterials: what the material page lists changed too; bUnseen: nothing that is drawn
	void ReadMaterialCatalogAgain();
	// One setting of the Material Editor page. While the one before it is still being written or loaded it waits (the newest
	// value of each setting) instead of being refused.
	FString ApplyMaterialEdit(const TSharedPtr<FJsonObject>& Edit);
	// A slider of the material page still being dragged: on her at once, in the card when it is let go (ApplyMaterialEdit).
	void DragMaterialEdit(const TSharedPtr<FJsonObject>& Edit);
	bool ShowMaterialEdit(const TSharedPtr<FJsonObject>& Edit);
	void ShowMaterialEditsAgain();	// over looks made from a card that does not have them yet
	TSharedPtr<FJsonObject> MaterialDragging;
	// What a number or colour is with no row of the card's for it, as the page last listed it unchanged. (A row that came with the
	// card names an "original" too: her maker's, which an open here need not come to.)
	void NoteMaterialBase(const FString& Material,const TSharedPtr<FJsonObject>& Field);
	TMap<FString,TSharedPtr<FJsonValue>> MaterialBase;int32 MaterialBaseLoad=INDEX_NONE;
	FString WriteMaterialEdits(const TArray<TSharedPtr<FJsonObject>>& Edits);
	// Behind the material page, once: her looks without any Material Editor row of hers, for a reset or a cleared picture to go
	// back to at once (KKPreviewPlainLooks.cpp). Wanted from the page's building until something else of her is edited.
	void TickPlainLooks();
	void ForgetPlainLooks(bool bWanted);
	bool bPlainWanted=false,bPlainReading=false;double PlainAt=0;int32 PlainRefused=INDEX_NONE;
	// Being written, or written and her looks with them (Serial) not on her yet.
	struct FMaterialWriting{TSharedPtr<FJsonObject> Edit;int32 Serial=INDEX_NONE,Load=0;};
	TArray<FMaterialWriting> MaterialWriting;
	void TickMaterialEdits();
	double LooksTicked=0;	// nothing goes on her while the window is not drawn (minimized)
	FString LooksState() const;
	TArray<TSharedPtr<FJsonObject>> MaterialEdits;
	int32 MaterialEditsOf=INDEX_NONE,MaterialEditsOutfit=INDEX_NONE;
	TSharedPtr<FJsonObject> MaterialCatalogRead;	// read again, put on the page once no mouse button is down
	int32 MaterialCatalogReadLoad=0;
	bool bMaterialPageOld=false;	// a reset, a rename...: the page does not say yet what the card has
	void TickLooks();
	void ReadPropertyRowsAgain();	// the page keeps the rows it has until the new ones are there
	static bool IsLooksEdit(const TSharedRef<class FJsonObject>& Request,int32& Scope);	// Scope: 0 her face and body, 1 her face alone, 2 her hair and accessories too
	void PickedAppearance(const FString& Target,const FString& Item);	// what the pages say she has now, without reading the catalogue again
	TMap<FString,FString> AppearanceThumbPaths;	// item -> its picture's file: a page built again shows its pictures at once
	int32 LooksScope=0;	// of the edit being shown (IsLooksEdit)
	bool bLooksWriting=false;	// the card is being written for ShowEditedLooks: her sliders go on, their values are put on again after
	bool bLooksBusy=false;
	bool IsMakingLooks() const{return bLooksWriting||bLooksBusy||MaterialEdits.Num()>0;}	// her new looks are not on her yet (scripts wait for it)
	int32 LooksSerial=0;
	TMap<FString,double> LooksReplay;	// live values moved meanwhile: the new looks do not have them
	void PrepareLiveEdit(const FString& Key);	// a page with this slider is up: what a drag needs is made ready
	TWeakObjectPtr<AKKPreviewActor> LiveFailedOn;
 void StartLiveSave();
 void FinishLiveSave(const FString& Error);
 // Another kind of makeup picked (cheek, lip, eyeshadow, paint, mole, lip line, eyebrow, eye lines, position presets):
 // worn at once, saved behind like a slider's value. False: nothing was started, apply it the old way.
 bool TryLivePick(const FString& Target,const FString& Item);
 bool LivePicking() const;	// one is still being read
 bool HasLiveUnsaved() const {return !LiveUnsaved.IsEmpty()||!LivePicks.IsEmpty()||!LiveCopies.IsEmpty();}
 TMap<FString,double> LiveUnsaved,LiveSaving;
 TArray<TPair<FString,FString>> LivePicks,LivePicksSaving;	// target, item ("" for none)
 // Numbers a position preset moved, for sliders already on the page (they hold a draft of their own).
 TMap<FString,double> LivePlaced;
 void WarmPageOfKinds();int32 LiveWarmedPage=INDEX_NONE;TWeakObjectPtr<AKKPreviewActor> LiveWarmedOn;	// the page of kinds read ahead (OKGalleryLiveEdit.cpp)
 int32 LivePlacedSerial=0;
 bool bPickOldWay=false;	// this apply is a pick her face could not show live
 TArray<TFunction<void(UOKCharacterController*,const FString&)>> LiveDeferred;
 bool bLiveSaving=false;
 double LiveSaveAt=0;	// when the released values go to the card; 0: nothing released
 FString LiveCardPath;	// the working card the last live save made
 // 材質貼圖（MaterialEditor）。和 EditorProperties 分开：一张 PNG 不是属性值，ok-extract 那边也是另外两个动作
 // （`textures`／`textures_apply`，Docs/READER_UI_APPEARANCE_API.md §11）。每一列带着自己的 5 个身分栏位
 // （object／coordinate／slot／material／property），界面不记列号 —— 清单的顺序是每张卡自己的事。
 TArray<TSharedPtr<FJsonObject>> EditorTextures;
 FString TextureSource,TextureNote;
 int32 TextureOutfit=INDEX_NONE;
 // 读完、写完都 ++：读卡器的页面用它当 Signature，所以非同步读回来之后页面会自己重建。
 int32 TextureGeneration=0;
 bool bTextureBusy=false;
 void LoadTextureRows();
 void LoadMaterialCatalog();
 TSharedPtr<FJsonObject> EditorMaterialCatalog;
 FString MaterialCatalogCard;
 int32 MaterialCatalogOutfit=INDEX_NONE;
 bool bMaterialCatalogBusy=false;
 // 一批贴图修改一次写回（指派／清除／偏移／缩放）。回传没有开始的理由，或空字串。
 FString ApplyTextureChanges(const TArray<TSharedPtr<FJsonValue>>& Changes);
 UFUNCTION() void OnResetProperties();
 // 「還原到載入時的狀態」（原作系統選單的「元に戻す」那一格）：丟掉暫存的屬性編輯、丟掉套用過的
 // 工作卡，重讀**當初選的那個檔**（`CardSources` 一直留著原始路徑，`SelectIndex` 讀的就是它），再載回 3D。
 // **會丟掉尚未存檔的修改**，所以第一次按只是武裝並回報要再按一次；第二次（8 秒內）才真的做。
 // 回傳要說給人看的那句話，空字串代表「做了」。原作那顆是 defChaInfo 的預設角色值，我們沒有那張表
 // （屬性清單沒有 `default` 欄），所以這裡是「回到載入時」而不是「回到預設角色」——名字就照這個意思寫。
 FString RevertToLoaded();
 double RevertArmedAt=0;
 UFUNCTION() void OnPropertySearch(const FText& Value);
 /** 按部位／欄位篩選（衣服九個部位、配件二十欄）。空字串＝全部。 */
 UFUNCTION() void OnPropertySlot(FString Option,ESelectInfo::Type SelectionType);
 /** 把「這一頁有哪些部位／欄位」重新填進選單（頁面換了、卡換了都要重填）。 */
 void RebuildPropertySlots();
 UPROPERTY() TObjectPtr<class UComboBoxString> PropertySlotCombo;
 FString PropertySlotFilter;
 TMap<FString,FString> PropertySlotPrefixes;	// 選項文字 → 鍵前綴（`clothes.parts.0`、`accessory.parts.11`）
 UFUNCTION() void OnPropertyPrev();
 UFUNCTION() void OnPropertyNext();
 int32 PropertyPage=0;
 int32 PropertyMatches=0;
 UPROPERTY() TObjectPtr<class UTextBlock> PropertyPageText;
 // The property page's own buttons and hints, built once: said again when the language changes (they used to
 // stay in the language just left -- RefreshGalleryLabels rebuilds the rows, not these). Id, then the widget.
 TArray<TPair<FString, TObjectPtr<class UTextBlock>>> PropertyFixedLabels;
 UFUNCTION() void OnPropertyColorTarget(FString Option,ESelectInfo::Type SelectionType);
 UFUNCTION() void OnPropertyColorHex(const FText& Text,ETextCommit::Type CommitType);
 void RefreshPropertyColor();
 UPROPERTY() TObjectPtr<class UComboBoxString> PropertyColorTarget;
 UPROPERTY() TObjectPtr<class UEditableTextBox> PropertyColorHex;
 UPROPERTY() TObjectPtr<class UBorder> PropertyColorSwatch;
 TMap<FString,TArray<FString>> PropertyColorGroups;
 TMap<FString,FString> PropertyColorLabels;
 FString PropertyColorKey;
 UPROPERTY() TObjectPtr<class UVerticalBox> PropertyPanel;
 UPROPERTY() TObjectPtr<class UVerticalBox> PropertyRows;
 UPROPERTY() TObjectPtr<class UTextBlock> PropertyStatus;
 UPROPERTY() TObjectPtr<class UEditableTextBox> PropertySearch;
 TArray<TSharedPtr<FJsonObject>> EditorProperties;
 TSharedPtr<FJsonObject> EditorClothesModels;
 TArray<TPair<int32,FString>> MakerClubOptions;
 TArray<TPair<int32,FString>> MakerPersonalityOptions;
 TArray<TSharedPtr<FJsonObject>> EditorPropertyParents;
 /// KKEx sections this card carries that ok-extract does not know (its `unknown_plugin_sections`). They are not
 /// walked — we do not know their shape — but they are named here and in the property panel's status, because a
 /// section dropped without a word goes unnoticed: that is how KoiSkinOverlayX's `KSOX` stayed unreachable until
 /// someone read the code (2026-11-19). A key showing up here is the signal to add it to `PLUGIN_SECTIONS`.
 TArray<FString> EditorUnknownPluginSections;
 /// Which card and outfit `EditorUnknownPluginSections` was read for, and whether ok-extract's reply carried the field
 /// at all. An empty list then means "this build knows every section of this card", never "no card" or "not read":
 /// a list left over from the previous card is not this card's, and a producer without the field is missing support.
 FString EditorUnknownPluginSectionsCard;int32 EditorUnknownPluginSectionsOutfit=-1;bool bEditorUnknownPluginSectionsReported=false;
 /// `unknown_plugin_sections_status`, in one place for everyone who shows it (reader_call state, the reader audit's
 /// KKEx column): no_card, not_read, unsupported, read. Only on "read" is EditorUnknownPluginSections this card's.
 const TCHAR* UnknownPluginSectionsStatus() const
 {
  if(!Entries.IsValidIndex(SelectedIndex))return TEXT("no_card");
  if(EditorUnknownPluginSectionsCard!=Entries[SelectedIndex].Path||EditorUnknownPluginSectionsOutfit!=OutfitIndex)return TEXT("not_read");
  return bEditorUnknownPluginSectionsReported?TEXT("read"):TEXT("unsupported");
 }
 TMap<FString,TSharedPtr<FJsonValue>> PendingProperties;
 bool bPropertyBusy=false;
 FString PropertySource;
 int32 PropertyOutfit=INDEX_NONE;
 int32 PropertyGeneration=0;
 void BuildAppearancePanel();
 // Another catalogue or target in the picker, as opposed to another page of it (AppearancePageGeneration): what the pages
 // round the picker are built again for.
 int32 AppearanceListGeneration=0;
 // bTurned: another page of the same list, which is not searched again.
 void RebuildAppearancePage(bool bTurned=false);
 void LoadAppearanceThumbnails();
 // The first tile of the page whose picture has not been asked for (they are asked for a few at a time).
 int32 AppearanceThumbNext=0;
 void ApplyAppearanceItem(const FString& Key);
 FString MakerLinkedEyeAsset;
 // The pupil overlay page (eye_overlays / eye_overlay_set): what the card has, read on request; set writes a new work card.
 TSharedPtr<class FJsonObject> EyeOverlayData; FString EyeOverlayStatus,EyeOverlayCard; int32 EyeOverlayGeneration=0; bool bEyeOverlayBusy=false; bool bEyeOverlayReread=false;
 int32 EyeOverlayOutfit=INDEX_NONE, EyeOverlayScopeSelection=INDEX_NONE;
 TOptional<bool> EyeOverlayOutfitScope;
 bool bWatchEyeOverlayFiles=false;
 struct FOverlayFileWatch
 {
  FString File,Card;
  int32 Selection=INDEX_NONE,Outfit=INDEX_NONE,Type=INDEX_NONE;
  FDateTime AppliedTime,PendingTime;
  int64 AppliedSize=-1,PendingSize=-1;
  int32 Attempts=0;
  double CheckAt=0;
 } EyeOverlayWatch;
 void RequestEyeOverlays();
 bool SetEyeOverlay(const FString& Material,const FString& Property,const FString& Candidate,int32 SkinType=INDEX_NONE,TOptional<bool> PerOutfit={},const TArray<int32>& Destinations={},bool bWatched=false);
 void WatchEyeOverlayFile(const FString& File,int32 Type);
 void TickEyeOverlayWatch();
 void ExportEyeOverlay(int32 Type);
 void ExportEyeOverlayTemplate(const TCHAR* Name);
 class UTexture2D* EyeOverlayThumb(const FString& Png);
 void RunAppearanceRequest(TSharedRef<FJsonObject> Request,TFunction<void(UOKCharacterController*,TSharedPtr<FJsonObject>,const FString&)> Complete,TSharedPtr<FOKAppearanceCardJob,ESPMode::ThreadSafe> CardJob=nullptr,bool bQuiet=false);	// bQuiet: a live edit's save, no progress bar
 UFUNCTION() void OnOpenAppearance();
 UFUNCTION() void OnCloseAppearance();
 UFUNCTION() void OnAppearanceTarget(FString Value,ESelectInfo::Type Type);
 UFUNCTION() void OnAppearanceSearch(const FText& Value);
 UFUNCTION() void OnAppearancePrev();
 UFUNCTION() void OnAppearanceNext();
 UFUNCTION() void OnAppearanceRandom();
 UFUNCTION() void OnAppearanceReset();
 UFUNCTION() void OnAddAccessorySlot();
 void RefreshAppearanceCatalog(bool bSelectNewestSlot=false);
 UPROPERTY() TObjectPtr<class USizeBox> AppearancePanel;
 UPROPERTY() TObjectPtr<class UWrapBox> AppearanceGrid;
 UPROPERTY() TObjectPtr<class UComboBoxString> AppearanceTarget;
 UPROPERTY() TObjectPtr<class UEditableTextBox> AppearanceSearch;
 UPROPERTY() TObjectPtr<class UTextBlock> AppearanceStatus;
 UPROPERTY() TObjectPtr<class UTextBlock> AppearancePageText;
 UPROPERTY() TArray<TObjectPtr<class UOKAppearanceButton>> AppearanceButtons;
 UPROPERTY() TArray<TObjectPtr<class UTexture2D>> AppearanceTextures;
 // Every picker thumbnail made so far, by file: kept while the controller lives (the DreamGUI reader draws them through
 // its own tiles, whose draw data may outlive a page change), so turning pages or targets reuses them instead of
 // leaving the collector to free textures still drawn.
 UPROPERTY() TMap<FString,TObjectPtr<class UTexture2D>> AppearanceThumbCache;
 // Least recently used first; ok.AppearanceThumbCacheMax > 0 keeps at most that many (0: no limit).
 TArray<FString> AppearanceThumbOrder;
 // Thumbnails decoded from their files (cache misses), for ok.ReaderScreen resources: a limit too small shows here as
 // pages decoded again on every visit.
 int32 AppearanceThumbDecodes=0;
 // The thumbnail for Path from the cache, made and cached when missing.
 class UTexture2D* CachedThumb(const FString& Path);
 TArray<TSharedPtr<FJsonObject>> AppearanceTargets,AppearanceItems;
 TSharedPtr<FJsonObject> AppearanceLastTiming;
 TArray<int32> AppearanceFiltered;
 TMap<FString,FString> AppearanceSelectedKeys;
 // The item pressed for a target while it is being put on (seconds, on some cards): a kind row's frame shows it at once
 // and goes back to the selected one if it fails.
 TPair<FString,FString> AppearancePending;
 FString ShownAppearanceKey(const FString& Target);
 FString AppearanceRoot,AppearanceTargetKey;
 TSharedPtr<FOkAppearanceContext,ESPMode::ThreadSafe> AppearanceContext;
 FString AppearanceContextPath;
 int32 AppearanceContextGeneration=INDEX_NONE,AppearanceContextOutfit=INDEX_NONE;
 // The DreamGUI reader's pages each show their part of the picture picker and of the detailed editor (眉毛, 眼睛,
 // 頭髮, 配件 ...): target-key prefixes and property tokens (found in a property's key or label). Empty shows all.
 TArray<FString> AppearanceScope,PropertyScope;
 void SetAppearanceScope(const TArray<FString>& Prefixes);
 void SetPropertyScope(const TArray<FString>& Tokens);
 bool PropertyInScope(const TSharedPtr<FJsonObject>& Property) const;
 // The accessory slots the coordinate itself holds (accessory.parts.N), read from EditorProperties: a MoreAccessories
 // XML row for one of them is the legacy copy and is not shown (PropertyInScope). Rebuilt when EditorProperties changes.
 mutable TSet<int32> BaseAccessorySlots;mutable const void* BaseAccessorySlotsOf=nullptr;mutable int32 BaseAccessorySlotsNum=-1;
 void FillAppearanceTargets(const FString& Preferred);
 // The reader's 配件 › 飾品 page picks the slot first (配件欄 1 … 額外配件欄 N), then the category in AppearanceTarget:
 // the slots the catalog has, inside the picker panel and shown only on that page (the old picker lists every slot's
 // every category in one list).
 UPROPERTY() TObjectPtr<class UComboBoxString> AccessorySlotChoice;
 TArray<int32> AccessorySlots;
 int32 AccessorySlot=0;
 bool bAccessoryMakerAdditions=false;
 FIntVector AccessoryFineStepContext=FIntVector(-1);
 bool bAccessoryFineStep[2][2]={};
 bool bFillingAccessorySlots=false;
 // The catalog's `current` (Docs/READER_UI_APPEARANCE_API.md): per target key what the card has now; an empty item is a mod
 // this machine does not have (its guid and name still say what it was).
 TMap<FString,TSharedPtr<FJsonObject>> AppearanceCurrent;
 bool bAppearanceJumpToChosen=false;
 FString CurrentAppearanceNote() const;
 FString AccessorySlotScope() const {return FString::Printf(TEXT("accessory%d_"),AccessorySlot);}
 void RefreshAccessorySlots();
 /** Empty when the source game folder is usable; otherwise which of the four cases it is, for the status line
  *  and for the picker pages' unsupported_reason: not set, set but absent, no abdata/, no mods/. */
 FString GameRootProblem() const;
 UFUNCTION() void OnAccessorySlotChoice(FString Value,ESelectInfo::Type Type);
 // The picker's 關閉 (the reader's pages show the picker as part of the page: it is not mirrored there).
 UPROPERTY() TObjectPtr<class UButton> AppearanceCloseButton;
 // The picker's other buttons, kept so 設定 › 介面 › 語言 can write their words again (RefreshAppearanceLabels).
 UPROPERTY() TObjectPtr<class UButton> AppearanceOpenButton;
 UPROPERTY() TObjectPtr<class UButton> AddAccessoryButton;
 UPROPERTY() TObjectPtr<class UButton> AppearanceRandomButton;
 UPROPERTY() TObjectPtr<class UButton> AppearanceResetButton;
 UPROPERTY() TObjectPtr<class UButton> AppearancePrevButton;
 UPROPERTY() TObjectPtr<class UButton> AppearanceNextButton;
 void RefreshAppearanceLabels();
 /** 女角聲音 c00-c39: the combo's rows, written in the reader's language (the row in use is kept). */
 void FillVoiceCombo(class UComboBoxString* Combo,const TCHAR* FirstId);
 void RefreshVoiceLabels();
 // The animation combos' row 0 (and the pair groups) are drawn words too: written again on a language change.
 void RefreshAnimationLabels();
 // The bone category drop-down: the row's identity is its key (pages.json's bone_category, ModCategory,
 // the page signature); only the word shown comes from the text table.
 static FString BoneCategoryLabel(const FString& Key);
 static bool BoneCategoryIsBones(const FString& Key);
 int32 BoneCategoryRow(const FString& Key) const;
 FString BoneCategoryKeyAt(int32 Row) const;
 FString SelectedBoneCategory() const;
 void SelectBoneCategory(const FString& Key);
 void RefreshBoneCategoryLabels();
 // The lighting preset drop-down: the ini keeps the row's key, never the word on screen.
 static FString LightingPresetKey(const FString& Saved);
 FString SelectedLightingPreset() const;
 void SetLightingPresetQuietly(const FString& Key);
 void RefreshLightingLabels();
 void RefreshLightingFilterStatus();
 // The legacy UMG panel's words: every one is built once in RebuildWidget, so each is remembered with its id
 // and written again when the language changes (Docs/READER_I18N.md).
 class UTextBlock* OKSay(class UTextBlock* Which,const TCHAR* Id);
 void OKTip(class UWidget* Which,const TCHAR* Id);
 void RefreshGalleryLabels();
 TArray<TPair<FString, TWeakObjectPtr<class UWidget>>> GalleryTexts;
 TArray<TPair<FString, TWeakObjectPtr<class UWidget>>> GalleryTips;
 void RefreshDisplayLabels();
 TArray<FString> LightingPresetKeys;
 // Each lighting row's label and the id it was written from, so a language change can write it again.
 TArray<TPair<FString, TObjectPtr<class UTextBlock>>> LightingRowLabels;
 TArray<TPair<FString, TObjectPtr<class UTextBlock>>> DisplayRowLabels;
 TArray<FString> BoneCategoryKeys;
 static FString PairCategoryLabel(const FString& Key);
 UPROPERTY(Transient) class UTextBlock* OutfitPrevLabel = nullptr;
 UPROPERTY(Transient) class UTextBlock* OutfitNextLabel = nullptr;
 // Which card and outfit AppearanceTargets were read for: a page entered again does not read the catalog again.
 FString AppearanceCatalogPath;
 int32 AppearanceCatalogOutfit=INDEX_NONE;
 // No game folder (no abdata/ under it): the pickers have nothing to list. The picker says so and offers this button,
 // which goes to the reader's 設定 › 遊戲目錄 page (OnWantGameRootSettings, set by the DreamGUI reader).
 UPROPERTY() TObjectPtr<class UButton> AppearanceRootButton;
 TFunction<void()> OnWantGameRootSettings;
 UFUNCTION() void OnAppearanceGoRoot();
 // While the catalog is built (the first time takes minutes, later reads come from the cache) the status counts the
 // seconds (NativeTick).
 double AppearanceCatalogStarted=0;
 int32 AppearanceCatalogShownSecond=-1;
 void TickAppearanceCatalogStatus();
 bool ApplyPreparedAppearance(const FString& Key);
 bool ApplyPreparedGeometry(const FString& Key);
 // Returns true when the requested action must wait for resource persistence.
 bool MaterializeAppearance(TFunction<void(UOKCharacterController*)> Complete);
 static FString PortableGallerySignature(const FString& CardPath);
 int32 AppearancePage=0,AppearancePageGeneration=0;
 bool bAppearanceBusy=false,bAppearanceThumbBusy=false;
 void BuildEditorDisplayControls(class UVerticalBox* Parent);
 void ApplyEditorDisplaySettings();
 void SaveEditorDisplaySettings();
 UFUNCTION() void OnEditorPanelWidthChanged(float Value);
 UFUNCTION() void OnEditorFontSizeChanged(float Value);
 UPROPERTY() TObjectPtr<class UScaleBox> EditorContentScale;
 UPROPERTY() TObjectPtr<class UScaleBox> MotionContentScale;
 UPROPERTY() TObjectPtr<class USpinBox> EditorWidthInput;
 UPROPERTY() TObjectPtr<class USpinBox> EditorFontInput;
 float EditorPanelWidth=360.f,EditorFontSize=8.f;
 bool bEditorDisplayDirty=false;
 double EditorDisplayChangedAt=0.;
	void BuildAnimationLookup();
	void AddDemoAnimations();
	void AddAnimationSourceClips(const FString& Source, const TArray<FString>& Clips);
	FString AnimationOptionForSelection() const;
	void ApplyStudioMotion(FName Row, const FString& Label);
	void ScanAndShow();
	/** The second half of ScanAndShow (the wall, the males, the first card), once the cards are known: a folder of OK
	 *  cards is read on a worker thread, because every card is opened to see what it is. CardScanGeneration drops a
	 *  read that lands after another folder was asked for; bCardScanInFlight is true while one is on the way. */
	void FinishScan(const FString& Folder);
	/** The card the reader was started with (OK_AUTO_CARD), opened in 3D once the wall knows its cards. */
	void OpenAutoCard();
	bool bAutoOpenPending = false;
	int32 CardScanGeneration = 0;
	bool bCardScanInFlight = false;
	void RefreshCardList();
 void TickCardListMetadata();
	void SelectIndex(int32 Index);
 void BuildBoneControls();
 void BuildPregnancyControls();
 void BuildStyleControls();
 void OnStyleChanged(const FString& Parameter,float Value);
 float StyleDefault(const FString& Parameter) const;
 void OnStyleReset(UOKShapeSlider* Slider);
 void ApplyCharacterStyle();
 float CharacterStyle=0.f,CharacterFaceStyle=0.f;
 FVector StyledActorLocation=FVector::ZeroVector;
 float StyledScale=1.f;
 UPROPERTY() TObjectPtr<AKKPreviewActor> StyledActor;
 UPROPERTY() TObjectPtr<UVerticalBox> StyleBox;
 UPROPERTY() TArray<TObjectPtr<UOKShapeSlider>> StyleSliders;
 // 光影風格 (right panel, OKGalleryLightingControls.cpp): the shown character's shadow ramp, key light and ambient.
 void BuildLightingControls(class UVerticalBox* Parent);
 void ApplyLighting(bool bForce);
 void SyncLightingWidgets();
 UFUNCTION() void OnLightingPreset(FString Value,ESelectInfo::Type Type);
 UFUNCTION() void OnLightingRamp(FString Value,ESelectInfo::Type Type);
 UFUNCTION() void OnLightingStyle(FString Value,ESelectInfo::Type Type);
 UFUNCTION() void OnLightingSlider(float Value);
 // 畫面濾鏡: the colour LUT the reader's own post processes use. The row's key is what the ini keeps ("" = none,
 // "default" = the reader's own grade, anything else = a PNG path the player picked), never the word on screen.
 UFUNCTION() void OnLightingFilter(FString Value,ESelectInfo::Type Type);
 /** The PNG for a row's key; empty for "none". Keyed on the key, so a language change cannot move it. */
 FString LightingFilterPath(const FString& Key) const;
 FString SelectedLightingFilter() const;
 // A 畫面濾鏡 key that names an 原作 Studio screen filter: "studio:<no>", the number the scenes save. Parsed in
 // one place and static, so the panel, the ini check and the test all ask the same function instead of three
 // copies of a prefix comparison.
 static constexpr const TCHAR* StudioFilterKeyPrefix = TEXT("studio:");
 /** The filter number a key names, or INDEX_NONE when the key is not a Studio one. Does not say whether this
  *  library has that filter -- FOKStudioCatalog::FindFilter answers that. */
 static int32 StudioFilterNoForKey(const FString& Key);
 /** The LUT that key means (256x16, converted by OKStudio from the library's 1024x32 Amplify strip), or null
  *  when the key is not a Studio one or this library has no such filter. */
 static class UTexture* StudioFilterLutForKey(const FString& Key);
 // 渲染風格: the shared render style (ok.RenderStyle, OKHGShading), 原作 or HG. HG has its own cooked parents, so a
 // change reloads the shown card; the ramp below is the same ok.RenderRamp the street and the render studio use.
 UPROPERTY() TObjectPtr<class UComboBoxString> LightingStyleCombo;
 // The style came from -OKRenderStyle= on the command line: it is not saved to GameUserSettings.
 bool bLightingStyleFromCommandLine = false;
 // The style a maker UI set forced (ApplyUiSetProfile): not the player's choice, so not saved either.
 bool bLightingStyleFromUiSet = false;
 UPROPERTY() TObjectPtr<class UComboBoxString> LightingPresetCombo;
 UPROPERTY() TObjectPtr<class UComboBoxString> LightingRampCombo;
 UPROPERTY() TObjectPtr<class USlider> LightingYawSlider;
 UPROPERTY() TObjectPtr<class USlider> LightingPitchSlider;
 UPROPERTY() TObjectPtr<class USlider> LightingIntensitySlider;
 UPROPERTY() TObjectPtr<class USlider> LightingShadeSlider;
 UPROPERTY() TObjectPtr<class UComboBoxString> LightingFilterCombo;
 UPROPERTY() TObjectPtr<class USlider> LightingFilterIntensitySlider;
 TArray<FString> LightingFilterKeys;	// parallel to LightingFilterCombo's options; "" = no filter
 // The PNG behind the 自訂 row. Kept even while another row is picked, so going back to 自訂 does not reopen
 // the file dialog; the ini keeps it as the Filter value whenever that row is the chosen one.
 FString LightingFilterCustomPath;
 FString LightingFilterRowKey;	// the key of the row last put on: where a cancelled file dialog goes back to
 // Shown only when a key from the ini had to be dropped (a Studio filter that is not in this library, a custom
 // PNG that is gone or is not 256x16): the row falls back to 原作預設 and this says which one and why. Empty
 // otherwise. Read back by reader_call as filter_status, which is how the fallback is measured.
 UPROPERTY() TObjectPtr<class UTextBlock> LightingFilterStatus;
 FString LightingFilterDropped;
 FIntPoint LightingFilterDroppedSize = FIntPoint::ZeroValue;
 TArray<TPair<class USlider*,class UOKValueField*>> LightingValueLabels;
 TArray<FString> LightingRampKeys;	// parallel to LightingRampCombo's options; "" = the card's own ramp
 UPROPERTY() TObjectPtr<AKKPreviewActor> LitActor;
 double LightingAppliedAt=0.;
 // Card PNGs dragged from Explorer onto the reader window load (OKGalleryCardDrop.cpp).
 bool CanAcceptDroppedCard() const;
 bool OpenDroppedCard(const FString& Path);
 // HairDeck hair (OKGalleryHairDeck.cpp): replace her hair with a generated cards_seed<s>.json and rebuild her meshes.
 bool ApplyHairDeckHair(const FString& CardsJson,const FString& OptsJson,FString& OutReport);
 // Keeps the HairDeck hair she wears in her card (Out empty: the card itself); bRemove: the card's own hair back.
 bool SaveHairDeckToCard(const FString& Out,bool bRemove,FString& OutReport);
 // Generates hair from a reference picture with ok-hairdeck (a worker thread) and puts it on her; the reader's
 // HairDeck page shows HairDeckStatus. HairDeckImage is the picture last used (the page's field).
 void GenerateHairDeckHair(const FString& Image);
 FString HairDeckImage, HairDeckStatus;
 // Why the accessory move window's last button did nothing ("" when it worked); shown on that page.
 FString AccessoryOpStatus;
 // Re-shooting the card picture (OKReaderCardFace.cpp): what the last shot did, and whether one is in flight.
 FString CardFaceStatus;
 bool bCardFaceBusy=false;
 bool bHairDeckBusy = false;
 bool HasPreviewCharacter() const { return PreviewActor!=nullptr; }
 void StartCardDrop();
 void StopCardDrop();
 TSharedPtr<class IInputProcessor> CardDropProcessor;
 bool bApplyingLightingPreset=false;	// a preset sets the other controls: their callbacks keep the preset
 void OnBodyPhysicsChanged(const FString& Parameter,float Value);
 void OnPregnancyChanged(const FString& Parameter,float Value);
 UFUNCTION() void OnPregnancyEnabled(bool Value);
 UFUNCTION() void OnPregnancyPreset(FString Value,ESelectInfo::Type Type);
 UPROPERTY() TObjectPtr<UCheckBox> PregnancyEnabled;
 // The check box's own word and the preset list: built once, so RefreshGalleryLabels writes them again.
 UPROPERTY() TObjectPtr<UTextBlock> PregnancyEnabledLabel;
 UPROPERTY() TObjectPtr<UComboBoxString> PregnancyPreset;
 void RefreshPregnancyLabels();
 void RefreshSliderLabels();
 UPROPERTY() TObjectPtr<UTextBlock> BoneAxesLabel;
 UPROPERTY() TObjectPtr<UVerticalBox> PregnancyBox;
 bool bEditorModsDirty=false;

 void ApplyPendingEditorMods();
 void SyncBoneSliders();
 void OnBoneChanged(UOKShapeSlider* Slider,float Value,bool bReset=false);
 FString EditorModsJson() const;
 // Her card's mods decoded ahead on a worker, for EditorModsJson.
 void PrepareEditorModsJson() const;
 bool CommitEditorMods(const TSharedPtr<FJsonObject>& Mods);
 UFUNCTION() void OnBoneCategoryChanged(FString Value,ESelectInfo::Type Type);
 UPROPERTY() TObjectPtr<UComboBoxString> BoneCategoryCombo;
 UPROPERTY() TObjectPtr<UCheckBox> BoneAxesCheck;
 UFUNCTION() void OnBoneAxesChanged(bool Value);
 UPROPERTY() TArray<TObjectPtr<UOKShapeSlider>> BoneSliders;
 bool bSyncingBoneControls=false;
 // Bone rows the current model cannot use, as last applied to ShapeBox (they are moved to the end).
 FString BoneUnusableOrder;
 FString MakerBoneConfigSource;
 TMap<FString,bool> BoneAxesByInterface;
 bool bMakerBoneRaisedLimits=false;
 bool bMakerBoneResetToSaved=true;



	UFUNCTION()
	void OnSave();
	UFUNCTION()
	void OnSaveApng();
	/** The shown character as a plain KKS card (OKGallerySaveKks.cpp): her sliders and bone edits, the character style
	 *  baked into the sliders and ABMX bones, the preview without the OK card's frames and chunks. */
	UFUNCTION()
	void OnSaveKks();
	/** Opens the folder 另存新檔 and 存成 KKS 卡 write into (the save folder box, or DefaultCardFolder). */
	UFUNCTION()
	void OnOpenCardSaveFolder();
	/** Where saved cards go when the player has not chosen a folder: MyCards in the package's root (the folder with
	 *  PACKAGE.json and OKStudio.cmd, which the player unpacked), or Saved/MyCards in a checkout. Not inside the stage:
	 *  an update replaces it, and nobody looks for their cards there (C5, 2026-12-21). */
	static FString DefaultCardFolder();
	/** What OnSaveKks does, with a line in front of the result saying why this route was taken (empty: the button
	 *  itself). 另存新檔 uses it for a card that cannot become an APNG — Docs/READER_WALKTHROUGH_FINDINGS_20261128.md
	 *  UI-2: the save button must save, not send the person to the button next to it. */
	void SaveKksCard(const FString& Lead);
	/** OK clothes (.okclothes, OKGalleryClothing.cpp): export the shown outfit, wear one as the shown outfit (a new
	 *  card in the save folder), or turn a game coordinate card into one. */
	UFUNCTION()
	void OnExportOkClothes();
	UFUNCTION()
	void OnWearOkClothes();
	/** As OnWearOkClothes, keeping her own accessories (hair ornaments etc.): only the clothes change. */
	UFUNCTION()
	void OnWearOkClothesOnly();
	UFUNCTION()
	void OnImportClothesCard();
	/** Export the shown outfit to an outfit card (Out empty: the save folder, else UserData/okclothes), pictured as she
	 *  wears it now; Done gets (ok, path or error). Wear an outfit card on the shown character as her shown outfit: made
	 *  into a work card (Saved/OKClothes/Worn, sealed when she is an OK card) on a worker thread and opened at once. */
	void ExportOkClothesTo(const FString& Out, TFunction<void(bool, const FString&)> Done = nullptr);
	void WearOkClothesFrom(const FString& Clothes, bool bClothesOnly, TFunction<void(bool, const FString&)> Done = nullptr,
		TOptional<FOKMakerCoordinateLoad> MakerParts = {});
	/** A wear on a worker thread is running (its card opens when it ends). */
	bool bWearingOkClothes = false;
	/** The action on the progress bar now takes its step and fraction from the native job (FOkSession::JobProgress)
	 *  when it said it follows it (OKBusy::Begin's bFollowsExtract); polled from the tick at ~10 Hz.
	 *  WearProgressBegan is when the outfit-card thumbnail was pressed. */
	void TickBusyProgress();
	double WearProgressBegan = 0., BusyProgressAt = 0.;
	/** WearOkClothesFrom with what happened told in the inspector and on screen (the outfit-card list's tiles). */
	void WearOkClothesReported(const FString& Clothes, bool bClothesOnly, TOptional<FOKMakerCoordinateLoad> MakerParts = {});
	/** The outfit cards the reader lists (衣服卡總欄): *.okclothes in the folder 匯出服裝卡 writes to (the save folder, else
	 *  UserData/okclothes) and in UserData/okclothes, plus the game's own coordinate cards (*.png marked
	 *  【KoiKatuClothes】) dropped into those folders, newest first. */
	TArray<FString> OkClothesFiles() const;
	/** The folders OkClothesFiles reads (the save folder is a field on screen, so this is the game thread's part), and
	 *  the reading itself, which any thread may do: the reader lists them on a worker thread with a progress bar, since
	 *  every PNG in the folder is opened to see whether it is a coordinate card. OnProgress gets (read, to read). */
	TArray<FString> OkClothesFolders() const;
	static TArray<FString> ScanOkClothesFiles(const TArray<FString>& Folders, TFunction<void(int32, int32)> OnProgress = nullptr);
	/** The folder 匯出服裝卡 writes to and 開啟資料夾 opens: the save folder when one is typed, else UserData/okclothes.
	 *  Made when it does not exist, so the button always opens something. */
	FString OkClothesFolderPath() const;
	/** Raised when an outfit card is written (exported, converted): the list reads its folders again. */
	int32 OkClothesVersion = 0;
	/** Breeding (配種, OKGalleryBreed.cpp): the parents chosen (card paths), what the last breeding said, and whether one
	 *  runs. A child is a new card in UserData/okbreed, opened at once and then pictured as she looks. */
	FString BreedMother, BreedFather, BreedStatus;
	bool bBreeding = false;
	/** Raised when a card's picture changes on disk (a child pictured): the card wall reads its pictures again. */
	int32 CardPicturesVersion = 0;
	/** The selected card (or Path) as the father (bFather) or the mother; false when there is none. */
	bool SetBreedParent(bool bFather, const FString& Path = FString());
	/** The child of the two parents from Seed (0: a new one): made on a worker thread, opened, then pictured. */
	void BreedChild(uint64 Seed = 0, TFunction<void(bool, const FString&)> Done = nullptr);
	/** A card's name as the list shows it, else its file name. */
	FString BreedParentName(const FString& Path) const;
	/** Her front face picture (the card capture's face view), the reference HairDeck mixes a child's hair from:
	 *  Saved/OKBreed/faces/<hash of the path>.png, current while it is newer than the card. */
	static FString BreedFacePath(const FString& Card);
	static bool BreedFaceCurrent(const FString& Card);
	/** Card's face picture kept (BreedFacePath): she is opened and pictured unless a current one is there. Next(true)
	 *  once there is one. */
	void EnsureBreedFace(const FString& Card, TFunction<void(bool)> Next);
	/** The child at Output, shown now, pictured by the front view of the card capture (her own picture on the wall). */
	void PictureBredChild(const FString& Output, TFunction<void(bool, const FString&)> Done);
	/** A child carries only what her parents' cards do not and opens with theirs: the selected card (or Path) written as
	 *  a whole card to UserData/okbreed/export (opens without her parents), on a worker thread. */
	void ExportBredChild(const FString& Path = FString(), TFunction<void(bool, const FString&)> Done = nullptr);
	UFUNCTION()
	void OnOpenCardFolder();
	UFUNCTION()
	void OnUseGameCards();
	UFUNCTION()
	void OnCardSourceChanged(FString SelectedItem, ESelectInfo::Type SelectionType);
	FString CurrentCardDirectory;
	/** The folder the card wall is listing now, for File Explorer: the chosen card folder, or the game's own
	 *  UserData/chara/female when no folder is chosen (empty when there is no game folder either). */
	FString ListedCardFolder() const;
	/** Use this folder for the card wall from now on: saved as the user's own setting (GameUserSettings.ini, where
	 *  設定 › 遊戲目錄 keeps its folders too), then rescanned. False with Error when the folder is not usable. */
	bool UseCardDirectory(const FString& Directory,FString& Error);
	bool bCardDirectoryInitialized=false;
	UPROPERTY()
	TObjectPtr<UComboBoxString> CardSourceCombo;
	/** The three rows of 卡片來源, in the order the combo holds them. The combo can only carry strings and those
	 *  strings change with 設定 › 介面 › 語言, so every comparison is made on this kind (the row's own position) and
	 *  the words are only ever what is drawn (reader.cards.source_*). */
	enum class ECardSource : int32 { Apng = 0, Street = 1, Game = 2 };
	/** Which source the folder listed now came from. */
	ECardSource CardSourceOf(const FString& Directory) const;
	/** The combo's rows, the folder hint and the two buttons beside them, written again in the reader's language. */
	void RefreshCardSourceLabels();
	UPROPERTY() TObjectPtr<UTextBlock> OpenCardsText;
	UPROPERTY() TObjectPtr<UTextBlock> GameCardsText;
	UFUNCTION()
	void OnEditShapes();

	UFUNCTION()
	void OnLoad3D();
	void StartLoad3D(bool bAppearanceGeometryOnly);
	int32 AppearanceGeometryLoadGeneration = INDEX_NONE;

	UFUNCTION()
	void OnBackToGallery();
	UFUNCTION() void OnEnterInteraction();
	// Studio scene (Docs/STUDIO_SCENE.md): timeline keys, guide object and video import on the loaded characters.
	// OK Studio (Plugins/OKStudio): the scene tree with the loaded card as its first character; the gallery returns when it closes.
	UFUNCTION() void OnEnterOkStudio();
	/** The gallery's 動作時間軸: OK Studio with the card and its timeline window open. */
	UFUNCTION() void OnEnterOkStudioTimeline();
	void OnOkStudioStopped();
	bool bOkStudioOpen = false;
	ESlateVisibility VisibilityBeforeOkStudio = ESlateVisibility::Visible;
	// While the studio is open the partner belongs to the studio: stopping a pair keeps it.
	bool bStudioMode = false;
	// Card file of the loaded PartnerActor (studio scenes record it).
	FString PartnerCardPath;
	UFUNCTION() void OnExitInteraction();
    // Shared interaction services; no card browser is constructed by this class.
    FString InteractionReturnLabel;	// reader.editor.back_to_editor, filled in by the constructor and on a language change
    TFunction<void()> InteractionReturned;
    // What the player chose in the interaction scene (pair, state, clip, scene, motion) with the seconds since the
    // scene opened: returned with the interaction's result so her memory keeps the whole session (StreetSocial).
    TArray<TSharedPtr<FJsonValue>> ActionLog; double ActionLogStart=0;
    void NoteAction(const TCHAR* Kind,const FString& Label){
        if(Label.IsEmpty())return;const double Now=FPlatformTime::Seconds();if(ActionLog.IsEmpty()&&ActionLogStart<=0)ActionLogStart=Now;
        TSharedRef<FJsonObject> O=MakeShared<FJsonObject>();O->SetStringField(TEXT("kind"),Kind);O->SetStringField(TEXT("label"),Label);O->SetNumberField(TEXT("seconds"),FMath::RoundToDouble(Now-ActionLogStart));
        ActionLog.Add(MakeShared<FJsonValueObject>(O));
    }
    bool bInteractionOnly=false;
    // The street's one-on-one: the original-style H panel (OKHScene.h) instead of the test panel, with her experience
    // (ok-rules h_experience) and name; what happened comes back in HResult (the scene's result "h").
    bool bHScene=false;
    TSharedPtr<class FJsonObject> HExperience,HResult;
    FString HHeroineName,HHeroineStage,HPlayerName;
    UPROPERTY() TObjectPtr<class UOKHScenePanel> HPanel;
    void InitializeInteractionControls(bool Bind=true);
    void BindInteractionControls();
    void ActivateInteraction();
	UPROPERTY() TObjectPtr<class UOKInteractionWidget> InteractionWidget;
	UPROPERTY() TObjectPtr<class AOKInteractionScene> InteractionScene;
	bool bInteractionInPlace=false; // AOKInteractionMode::Enter InPlace: the scene keeps the world's ground and light
 bool bInteractionPreviousPoseSharing=false;
	bool bEnterInteractionAfterLoad=false;

	void FinishLoad3D(int32 Generation, FOkSession Session, bool bOk, const FString& Err, const FString& PreparedMods, FVector2D PreparedPhysics, const FString& PreparedPairs);
	void TickPreviewPreparation();
	void FinishPreparedPreview(AKKPreviewActor* Actor, bool bOk, const FString& Err);
	// The card reader is a character maker screen: its limb corrections stay the maker's whatever animation is
	// picked (ok.Reader.PinLimbScene, OKGalleryWidget.cpp).
	void PinReaderLimbScene(AKKPreviewActor* Actor);
	UPROPERTY(Transient) TObjectPtr<AKKPreviewActor> PreparingPreview;
	int32 PreparingPreviewGeneration = 0;
	FString PendingLoadPairJson;
	int32 PendingLoadPairGeneration = INDEX_NONE;

	UFUNCTION()
	void OnOutfitPrev();

	UFUNCTION()
	void OnOutfitNext();

	UFUNCTION()
	void OnOutfitSelected(FString SelectedItem, ESelectInfo::Type SelectionType);

	void RefreshOutfitList();

	/** Which physics moves her skirts, sleeves and drapes: the original DynamicBones, PhysX cloth or NVIDIA FleX cloth. */
	UFUNCTION()
	void OnPhysicsSelected(FString SelectedItem, ESelectInfo::Type SelectionType);
	UPROPERTY()
	TObjectPtr<UComboBoxString> PhysicsCombo;

	void OnShapeChanged(bool bBody, int32 Index, float Value);
	float ShapeDefault(bool bBody,int32 Index) const;
	void ResetShape(bool bBody, int32 Index);
	UFUNCTION()
	void OnResetAllShapes();
	void OnInteractionBellyChanged(float Value);
	private:
	void ApplyShapeValue(bool bBody, int32 Index, float Value);
	public:
	void OnGameAnimationParameter(const FString& Name, float Value);
	void RefreshGameAnimationParameters();
    void SyncGameAnimationSelection(const FString& Key);
	UPROPERTY()
	TObjectPtr<UVerticalBox> GameAnimationParameters;

	UFUNCTION()
	void OnMouthChanged(float NewValue);
	UFUNCTION()
	void OnMouthPatternSelected(FString SelectedItem, ESelectInfo::Type SelectionType);
	UFUNCTION() void OnLoadSpeech();
	UFUNCTION() void OnSpeak();
	UFUNCTION() void OnStopSpeech();
	UFUNCTION() void OnSpeechVoiceSelected(FString Item, ESelectInfo::Type Type);
	void SyncSpeechVoiceToCard();
	static FString HeroineVoiceLabel(int32 Personality);
	UPROPERTY() TObjectPtr<UEditableTextBox> SpeechRootInput;
	UPROPERTY() TObjectPtr<UComboBoxString> SpeechVoiceCombo;
	UPROPERTY() TObjectPtr<UComboBoxString> SpeechCombo;
	UPROPERTY() TObjectPtr<UTextBlock> SpeechStatus;
	TArray<FString> SpeechIds;
	// -1 follows the loaded card. 0–39 is an explicit heroine voice (c00–c39).
	int32 SelectedSpeechVoice=-1;
	bool bSuppressSpeechVoice=false;
    bool bSpeechWasPlaying=false;
	UFUNCTION()
	void OnEyesPattern(FString Item, ESelectInfo::Type Type);
	UFUNCTION()
	void OnBrowPattern(FString Item, ESelectInfo::Type Type);
	UFUNCTION()
	void OnEyesOpen(float Value);
	UFUNCTION()
	void OnBrowOpen(float Value);
	void RefreshFaceControls();
	void UpdateFaceControl(int32 Index, bool bBlend = false);
	void SetManualFaceOpening(int32 Index, float Value);
	UFUNCTION()
	void OnAutomaticBlink(bool bEnabled);
	UFUNCTION()
	void OnForceBlink();
	UFUNCTION()
	void OnGazeLeft(float Value);
	UFUNCTION()
	void OnGazeRight(float Value);
	UFUNCTION()
	void OnGazeVertical(float Value);
	void UpdateGaze();
	UFUNCTION()
	void OnEyeLookCamera(bool Enabled);
	// Where her eyes go in the reader (user 2026-11-04): 0 ahead, 1 the mouse, 2 the camera; the button cycles them and the
	// choice stays from card to card. EyeMousePixel >= 0 stands in for the cursor (the eye audit).
	UFUNCTION()
	void OnEyeModeNext();
	void SetEyeMode(int32 Mode);
	void TickEyeMode();
	int32 EyeMode=0;
	FVector2D EyeMousePixel=FVector2D(-1,-1);
	TWeakObjectPtr<AKKPreviewActor> EyeModeActor;
	UPROPERTY()
	TObjectPtr<class UTextBlock> EyeModeLabel;
	// The face pressed flat along the view (ok.FaceFlatten, ok.FaceFlattenLock): its strength, and the direction held
	// still so the camera can turn round and see that it is flat.
	UFUNCTION()
	void OnFaceFlatten(float Value);
	UFUNCTION()
	void OnFaceFlattenLock(bool Locked);
	UPROPERTY()
	TObjectPtr<class UTextBlock> FaceFlattenLabel;
	UPROPERTY()
	TObjectPtr<class UCheckBox> EyeLookCameraCheck;
	UPROPERTY()
	TArray<TObjectPtr<USlider>> GazeSliders;
	UPROPERTY()
	TObjectPtr<UCheckBox> AutomaticBlinkCheck;
	UFUNCTION()
	void OnLeftHandA(FString Item, ESelectInfo::Type Type);
	UFUNCTION()
	void OnLeftHandB(FString Item, ESelectInfo::Type Type);
	UFUNCTION()
	void OnRightHandA(FString Item, ESelectInfo::Type Type);
	UFUNCTION()
	void OnRightHandB(FString Item, ESelectInfo::Type Type);
	UFUNCTION()
	void OnLeftHandBlend(float Value);
	UFUNCTION()
	void OnRightHandBlend(float Value);
    UFUNCTION() void OnOpenHandControls();
    UFUNCTION() void OnResetLeftHand();
    UFUNCTION() void OnResetRightHand();
    UPROPERTY() TObjectPtr<class UScrollBox> HandMotionScroll;
    /** The right column's category drawers (動作與表情, 光影風格, 左右手動作, 衣服, 選擇動畫). */
    UPROPERTY() TArray<TObjectPtr<UOKDrawerButton>> MotionDrawers;
    UOKDrawerButton* MotionDrawer(const FString& Key) const;
	void RefreshHandControls();
	void ApplyHandControl(int32 Side);
    UFUNCTION() void OnPairSpeed(float Value);
    UFUNCTION() void OnPausePlayback();
    UFUNCTION() void OnReplayPlayback();
    UFUNCTION() void OnLoadPartner();
    void LoadPartnerFromPath(const FString& Path);
    int32 PartnerLoadGeneration=0;
    bool bPartnerLoadInFlight=false;
    int32 PartnerLoadsPending=0;
    FString PendingPartnerPath;
    void RefreshPartnerMales();
    void RebuildPartnerMaleButtons();
    void SelectPartnerMale(int32 Index);
    void ShowPairStatus(const FString& Text, bool bOnScreen);
    UFUNCTION() void OnPartnerMaleSelected(FString Item, ESelectInfo::Type Type);
    UFUNCTION() void OnPairPosePrev();
    UFUNCTION() void OnPairPoseNext();
    void StepPairPose(int32 Delta);
    void TryStartPreparedPair();
    UFUNCTION() void OnStopPair();
    UFUNCTION() void OnPenisVisible(bool bEnabled);
    void ApplyPenisVisible();
    void OnClothesState(int32 Kind);
    void RefreshClothesStateLabels();
    uint8 ClothesStates[9] = {};
    uint8 LoadedClothesStates[9] = {};
    UPROPERTY() TMap<FString,TObjectPtr<class AKKPreviewActor>> ClothingPreviews;
    TArray<FString> ClothingPreviewOrder,ClothingWarmQueue;
    TMap<FString,FString> ClothingPreviewMods;
    FString ClothingPreviewContext;
    int32 ClothingWarmGeneration=0;
    bool bClothingWarmInFlight=false;
    TSharedPtr<FOKClothingWarmJob,ESPMode::ThreadSafe> ClothingWarmReady;
    bool bClothingRulesPending=false;
    // A new background open waits for this: a user flipping through cards opens the next one within seconds, and an
    // original card open cannot start while a speculative one holds the process-wide source lock.
    double ClothingWarmNotBefore=0.;
    double LastClothingSwitchMs=0.;
    bool bLastClothingSwitchCached=false;
    void ResetClothingPreviews(const FString& Context=FString());
    void CacheClothingPreview(AKKPreviewActor* Actor,const FString& Key);
    bool TryClothingPreview(const FString& Key);
    void WarmClothingPreviews();
    void TickClothingPreviews();
    // Product close-ups must not spend the game thread building hidden outfit actors.
    void SuspendClothingWarmForCapture();
    bool bClothingWarmHeld=false;
    // The next card in the list, opened and built hidden while the reader is idle (OK_PRELOAD_NEIGHBOR=1), so
    // loading it only swaps the display (OKGalleryNeighbor.cpp).
    UPROPERTY() TObjectPtr<class AKKPreviewActor> NeighborActor;
    TSharedPtr<struct FOKNeighborJob,ESPMode::ThreadSafe> NeighborJob;
    FString NeighborPath;
    int32 NeighborGeneration=0;
    bool bNeighborInFlight=false;
    void ResetNeighborPreload();
    void TickNeighborPreload();
    bool TryNeighborPreload();
    // The neighbor is being prepared: clothing previews of the shown card wait for it.
    bool NeighborPreloadPending() const;
    UPROPERTY() TArray<TObjectPtr<UTextBlock>> ClothesStateLabels;
    UPROPERTY() TArray<TObjectPtr<UButton>> ClothesStateButtons;
    void StartPairBreath();
    // The original H voices (h_breath_index.json): OK_VOICE_ROOT, the base library's h/voice, beside the configured game, or a usual install.
    static FString DefaultVoiceRoot();
    int32 PartnerPersonality=-1;
    float PartnerVoiceRate=.5f;
    bool bPairBreathArmed=false,bPairBreathMoving=false;
    // In the one-on-one room her breathing follows the scene (OKHScene: her gauge, his speed, her experience), as the
    // original's HVoiceCtrl picks it; elsewhere the first-time scene-start bank.
    FKKHBreathContext HBreath;
    TArray<FKKHBreathCue> PairMovingBreaths,PairStillBreaths;
    UFUNCTION() void OnPairSelected(FString Item,ESelectInfo::Type Type);
    UFUNCTION() void OnPairStateSelected(FString Item,ESelectInfo::Type Type);
    void RefreshPairs();
    virtual void NativeDestruct() override;
    UPROPERTY() TObjectPtr<class AKKPreviewActor> PartnerActor;
    UPROPERTY() TObjectPtr<class AKKPairedPlayback> PairedPlayback;
    UPROPERTY() TObjectPtr<UComboBoxString> PartnerMaleCombo;
    UPROPERTY() TObjectPtr<UVerticalBox> PartnerMaleList;
    UPROPERTY() TObjectPtr<UTextBlock> PairStatus;
    TArray<FString> PartnerMalePaths;
    TArray<FString> PartnerMaleLabels;
    int32 SelectedPartnerMale = INDEX_NONE;
    bool bSuppressPartnerMale = false;
    UPROPERTY() TObjectPtr<USlider> PairSpeedSlider;
    // Runtime switch of the hair/cloth/breast solver (OKPhysXSecondary CVars): Verlet, PhysX, KawaiiPhysics, Chaos.
    UPROPERTY() TObjectPtr<UComboBoxString> PhysicsBackendCombo;
    void FillPhysicsBackendCombo();
    // -OKPhysics=<verlet|component|dynbone|physx|kawaii|chaos> on the command line: which solver this process starts
    // with. Only the card reader's launcher passes it (run_card_reader_development.lua -Physics, default 原始 Verlet),
    // so no other mode is touched. Call it before FillPhysicsBackendCombo so the menu shows what is running.
    static void ApplyStartupPhysicsBackend();
    // The KK and KKS UI sets show her as the original maker does (使用者 2026-12-21): its DynamicBone physics on every
    // chain, skirts and sleeves included (FleX/PhysX cloth simulates the outer layer and its lining apart, and the two
    // cut through each other: jagged dark patches on the 旗袍), and the 原作 render style. Called whenever the
    // active set may have changed; entering a maker set keeps what was running, leaving it puts that back.
    void ApplyUiSetProfile();
    TOptional<FOKUiSetSavedProfile> UiSetSavedProfile;
    UFUNCTION() void OnPhysicsBackendSelected(FString Item,ESelectInfo::Type Type);
    // Hair/cloth hardness (OKPhysXSecondary.Hardness, 1 = softest .. 10 = as authored).
    UPROPERTY() TObjectPtr<USlider> PhysicsSoftnessSlider;
    UFUNCTION() void OnPhysicsSoftness(float Value);
    // Hair/cloth weight (OKPhysXSecondary.Weight, 1 = the card's gravity .. 10 = plus full real gravity).
    UPROPERTY() TObjectPtr<USlider> PhysicsWeightSlider;
    UFUNCTION() void OnPhysicsWeight(float Value);
    // Tail springiness (OKPhysXSecondary.TailBounce, 0 = as authored .. 1 default .. 2 springiest).
    UPROPERTY() TObjectPtr<USlider> PhysicsTailSlider;
    UFUNCTION() void OnPhysicsTail(float Value);
    UPROPERTY() TObjectPtr<UComboBoxString> PairCategoryCombo;
    UPROPERTY() TObjectPtr<UComboBoxString> PairCombo;
    TArray<int32> PairVisibleIndices;
    // The pair category combo's rows, in its own order: row 0 empty (every pose), row N a source category key.
    TArray<FString> PairCategoryKeys;
    int32 SelectedPairCatalogueIndex() const;
    UFUNCTION() void OnPairCategorySelected(FString Item,ESelectInfo::Type Type);
    void PreparePairSelection(int32 Index);
    UPROPERTY() TObjectPtr<UComboBoxString> PairStateCombo;
    UPROPERTY() TObjectPtr<UCheckBox> PenisCheck;
    TArray<TSharedPtr<class FJsonObject>> NativePairs;
    FString ActiveBodyPairKey;
    TArray<TSharedPtr<FOKReadyPair,ESPMode::ThreadSafe>> ReadyPairs;
    TSharedPtr<FThreadSafeBool,ESPMode::ThreadSafe> PairCatalogueCancelled;
    TSharedPtr<FThreadSafeBool,ESPMode::ThreadSafe> PairCatalogueFinished;
    TSharedPtr<FOKPairProgress,ESPMode::ThreadSafe> ActivePairProgress; // background completion of the selected pose
    int32 PairCatalogueGeneration=0;
    bool bPairCataloguePreparing=false;
    TArray<FString> PairCatalogueJsonRows,PairCatalogueLabels;
    int32 PairCatalogueProcessed=0;
    UPROPERTY() TObjectPtr<UTextBlock> PairPreparationStatus;
    void CancelPairCatalogue();
    void PreparePairCatalogue(const TArray<TSharedPtr<FJsonObject>>& Rows);
    // Every pose's words, written from the rows kept in NativePairs. The rows are the identity; the words are
    // never stored translated, so a language change just calls this again (RefreshAnimationLabels).
    void RebuildPairCatalogueLabels();
    void ResumePairCatalogue();
    void RefreshInteractionMotionSources();
    // The 54 mouth patterns' words; the card's own morph names come from the actor (identity).
    FString MouthPatternLabel(int32 Pattern) const;
    void RefreshMouthPatterns();
    TMap<FString,FString> InteractionMotionSources;
    double PairRequestAt=0.,LastPairSwitchMs=0.;
    // The request's first commit and how many commits it has had: a second commit in the same frame (the H scene's own
    // opening state) measured from 0 again once the first had cleared PairRequestAt, and reported 58 ms of a 294 ms wait.
    double PairFirstCommitAt=0.;int32 PairCommitsInRequest=0;
    // His pick of a pose (OnPairSelected) or of a state (by hand): what click_to_play measures from. PairRequestAt is cleared by
    // CancelPairPreparation, which the H panel's own opening state calls in between (the second commit then measured 50 ms).
    double PairClickAt=0.;
    TMap<FString,FString> FemalePairStates,MalePairStates;
    bool bSuppressPairControls=false;
    int32 PairPrepareGeneration=0;
    // 攻略 R2: the pair is framed once its pose and the Studio style's scale have settled (read back each frame), not right
    // after Start, when the first frame of the pose was not on them yet (a 90 cm box framed her from the waist down).
    int32 PairFrameGeneration=0;
    void FramePairWhenSettled();
    bool bPairCataloguePrepared=false;
    bool bPairClipPrepared=false;
    bool bPairPreparing=false;
    bool bPairAutoStartPending=false;
    void CancelPairPreparation();
	UFUNCTION()
	void OnGameClipSelected(FString SelectedItem, ESelectInfo::Type SelectionType);
	UFUNCTION()
	void OnGameSourceSelected(FString SelectedItem, ESelectInfo::Type SelectionType);
	UFUNCTION()
	void OnGameSceneSelected(FString SelectedItem, ESelectInfo::Type SelectionType);
	UFUNCTION()
	void OnLoadGameSource();
	UFUNCTION()
	void OnStudioCategorySelected(FString SelectedItem, ESelectInfo::Type SelectionType);
	UFUNCTION()
	void OnStudioMotionSelected(FString SelectedItem, ESelectInfo::Type SelectionType);
	void RefreshStudioCatalog();

	UFUNCTION()
	void OnPoseTpose();

	UFUNCTION()
	void OnPoseWalk();

	UPROPERTY()
	TObjectPtr<UHorizontalBox> RootBox;

	UPROPERTY() TObjectPtr<class UOKCardListView> CardListView;
	UPROPERTY() TObjectPtr<UTextBlock> CardCountLabel;
 // Working appearance cards must not replace the identity of a listed source card.
 TMap<int32, TPair<FString, bool>> CardSources;
 void SetWorkingCardPath(const FString& Path);
 int32 CardListGeneration=0;
 bool bCardMetadataBusy=false;
 TSet<int32> CardMetadataAttempts;

	UPROPERTY()
	TObjectPtr<UTextBlock> InspectorText;

	/** The legacy UMG right panel's notice line (its top row). Without it ScreenNote fell back to the engine's
	 *  on-screen debug messages, which paint across the model and the left column
	 *  (Docs/READER_WALKTHROUGH_FINDINGS_20261128.md UI-3). classic/swiss use the reader screen's own notice. */
	UPROPERTY()
	TObjectPtr<UTextBlock> LegacyNotice;

	UPROPERTY()
	TObjectPtr<UImage> PreviewImage;
	UPROPERTY() TArray<TObjectPtr<class UTexture2D>> AnimatedPreviewTextures;
	TArray<double> AnimatedPreviewDurations;
	double AnimatedPreviewElapsed = 0;
	uint32 AnimatedPreviewPlays = 0;
	// APNG preview frames after the first: decoded on a worker (the first frame shows for 3 s on OK cards);
	// the generation drops a decode that finishes after another card was selected.
	int32 AnimatedPreviewGeneration = 0;
	TArray<TArray<uint8>> PendingPreviewFrames;
	void DecodeRemainingPreviewFramesNow();
	int32 AnimatedPreviewFrame = INDEX_NONE;
	bool bApngCaptureInFlight = false;
	// OnSave re-entered after the OK card APNG views were captured.
	bool bOkCardPreviewCaptured = false;
	// Puts back the clip / Studio animation / walk the preview had before a T-pose capture.
	void RestoreAnimationAfterCapture(int32 PoseBefore);
 bool bPortableSaveInFlight = false;
 void FinishPortableSave(const FString& Source,const FString& Output,const FString& Message,bool CopyStates);
 void FinishOkCardSave(const FString& Output,const FString& Message);
 static bool OKPngHasChunk(const FString& Path,const ANSICHAR* Type);
 /** Where the appearance and property editors write the working cards of `CardPath` (OKGalleryAppearance.cpp): a folder
  *  per original card directory holding links to that directory's zipmods, since a card's loose zipmods are found
  *  beside it. Saved/AppearanceEditor itself when the card has none. */
 static FString AppearanceWorkFolder(const FString& CardPath);
	FString PreviewCardPath;
	// The installation the last open actually read (StartLoad3D's effective game root, empty for portable cards):
	// what the questions asked after an open must use, not the folder in the settings -- the two differ whenever a
	// card opens from its own game (2026-12-17).
	FString OpenedGameRoot;
	/**
	 * Which list entry the character ON SCREEN came from, INDEX_NONE when none is loaded. Selecting a card moves
	 * SelectedIndex at once, while the character stays until it is loaded, so "the selected card" and "the card being
	 * shown" are two different things and the edit path has to ask for the second one (see ApplyPendingEditorMods).
	 */
	int32 PreviewIndex = INDEX_NONE;
	void RestoreStaleAfterFailedLoad(bool bSameCharacter);
	FString PreviewResourceSignature,PendingPreviewResourceSignature;
	int32 PreviewOutfitIndex = INDEX_NONE;

	UPROPERTY()
	TObjectPtr<UEditableTextBox> NicknameBox;
	UPROPERTY()
	TObjectPtr<UEditableTextBox> CardDirectoryInput;
	UPROPERTY()
	TObjectPtr<UEditableTextBox> OutputDirectoryInput;
	UPROPERTY()
	TObjectPtr<UCheckBox> CopyZipmodsCheck;
	bool bIndependentCards = false;
	bool bEditShapes = false;
	FKKLocalModIndex LocalMods;

	TArray<FKKCardListEntry> Entries;
	FKKCharacterFile Selected;
	/** The installed mods' GUID index, read from the base library's own mods_index.db (StartInstalledModIndex):
	 *  never built from the tree's manifests, never kept in a cache of its own (2026-11-24).
	 *  Nothing on the game thread may scan mods/ itself: it holds thousands of packages. */
	FKKModIndex ModIndex;
	void StartInstalledModIndex(const FString& Mods);
	/** Rebuilds the library's mods index from the installation on a worker, then re-reads it, so a mod installed
	 *  while the reader is open can be used without restarting it (痛点 1). Hands `OnDone` the line to show.
	 *  Refuses, and says why, while a card open is in flight: the database cannot be replaced while this process is
	 *  reading it (Windows gives "access denied" and nothing is rebuilt), so this is a refusal and not a failure. */
	void ReindexInstalledMods(TFunction<void(const FString&)> OnDone, const FString& ModsOverride = FString(), bool bForce = true);
	/** True between the worker starting and its answer: a second press must not start a second walk. */
	bool bModReindexInFlight = false;
	/** The mods/ folder the index is for, or is being built for. */
	FString ModIndexDir;
	TSet<FString> AttemptedModIndexDirs;
	FString UpdatingModIndexDir;
	TFunction<void()> PendingModIndexOpen;
	int32 SelectedIndex = INDEX_NONE;
	int32 OutfitIndex = 0;
	int32 LoadGeneration = 0;
	bool bLoadInFlight = false;
	// OK_LOAD_PROFILE: wall time of each busy load; OK_AUTO_SEQUENCE drives timed card/outfit steps.
	double LoadBusyAt = 0;
	/** 載入3D's entry on the progress bar while it runs (OKBusyProgress.h); 0 when nothing is loading. */
	int64 LoadBusyId = 0;
	bool bAnimationCatalogPrewarmed = false;
	bool bPreviewParentsPrewarmed = false;
	bool bSharedClipsPrewarmed = false;
	TArray<FString> AutoSequence;
	bool bAutoSequenceInit = false;
	double AutoSequenceAt = 0;
	void TickAutoSequence();

	UPROPERTY()
	TObjectPtr<class AKKPreviewActor> PreviewActor;

	// The shown character kept while the next one loads. A UPROPERTY so a retired (destroyed) actor reads as null: an
	// untracked pointer that a failed load put back as PreviewActor crashed IsValid (UObjectArray Index >= 0).
	UPROPERTY(Transient)
	TObjectPtr<class AKKPreviewActor> StalePreview;

	UPROPERTY()
	TObjectPtr<UTextBlock> OutfitLabel;

	UPROPERTY()
	TObjectPtr<UComboBoxString> OutfitCombo;
	UPROPERTY()
	TObjectPtr<UHorizontalBox> OutfitNav;
	UPROPERTY()
	TObjectPtr<UComboBoxString> GameClipCombo;
	UPROPERTY()
	TObjectPtr<UComboBoxString> GameSourceCombo;
	UPROPERTY()
	TObjectPtr<UTextBlock> AnimationStatus;
	UPROPERTY()
	TObjectPtr<UComboBoxString> GameSceneCombo;
	UPROPERTY()
	TObjectPtr<UEditableTextBox> GameSourceInput;
	UPROPERTY()
	TObjectPtr<UComboBoxString> MouthPatternCombo;
	UPROPERTY()
	TObjectPtr<class USlider> MouthOpenSlider;
	UPROPERTY()
	TObjectPtr<class UKKAnimationCatalog> AnimationCatalog;
	UPROPERTY()
	TObjectPtr<UComboBoxString> StudioCategoryCombo;
	UPROPERTY()
	TObjectPtr<UComboBoxString> StudioMotionCombo;
	TMap<FString, TArray<FName>> StudioCategoryRows;
	TArray<FName> StudioMotionRows;
	TMap<FString,FName> GameMotionRows;
	TMap<FString,FString> GameRawClipKeys;
	TMap<FString,FString> GameClipLabels;
	TArray<FString> DemoAnimationOptions;
	int32 AnimationLookupGeneration = 0;
	bool bAnimationLookupBuilding = false;
	TArray<FString> GameMotionOptions;
 double LastAnimationCommitMs=0.;
 int32 AnimationPrepareGeneration=0;
 bool bAnimationPreparing=false,bAnimationPrepared=false;
 int32 PendingAnimationKind=-1;
 FString PendingAnimationItem;
 ESelectInfo::Type PendingAnimationType=ESelectInfo::Direct;
 TArray<FString> PreparedAnimationNames,PreparedAnimationStateNames;
	bool bSuppressClipCombo = false;
	FString SelectedGameClip;
	TMap<FString,FString> NativeMakerAnimationRoots;
	FString SelectedGameSource;
	FName SelectedStudioRow = NAME_None;
	FVector SavedStudioOptions = FVector::ZeroVector;
	int32 SelectedGameSceneMode = 0;
	int32 SelectedMouthPattern = 0;
	float SelectedMouthOpen = 0.f;
	UPROPERTY()
	TArray<TObjectPtr<UComboBoxString>> FaceCombos;
	UPROPERTY()
	TArray<TObjectPtr<class USlider>> FaceOpenSliders;
	int32 SelectedFacePattern[2] = {0, 0};
	float SelectedFaceOpen[2] = {-1.f, -1.f}; // -1 uses the loaded card's default.
	bool bSuppressFaceControls = false;
	UPROPERTY()
	TArray<TObjectPtr<UComboBoxString>> HandCombos;
	UPROPERTY()
	TArray<TObjectPtr<class USlider>> HandBlendSliders;
	int32 SelectedHandA[2] = {-1, -1}; // -1 follows the current animation.
	int32 SelectedHandB[2] = {0, 0};
	float SelectedHandBlend[2] = {0.f, 0.f};
	bool bSuppressHandControls = false;

	bool bSuppressOutfitCombo = false;

	UPROPERTY()
	TObjectPtr<UScrollBox> ShapeScroll;
	UPROPERTY()
	TObjectPtr<USizeBox> ShapePanel;
	UPROPERTY()
	TObjectPtr<USizeBox> MotionPanel;
	UPROPERTY()
	TObjectPtr<USizeBox> PreviewSpace;
	/** FPS / ms at the preview's top right; the engine's stat fps sat on top of the right column's sliders. */
	UPROPERTY() TObjectPtr<UTextBlock> FpsText;
	// The DreamGUI screen that shows these UMG controls (OKReaderScreen.h); null keeps the UMG controls on screen.
	UPROPERTY() TObjectPtr<class UOKReaderScreen> ReaderScreen;
	UPROPERTY() TObjectPtr<UComboBoxString> ReaderUiChoice;
	UFUNCTION() void OnReaderUiSelected(FString Choice, ESelectInfo::Type SelectInfo);
	void RefreshReaderSwitch();
	// Take this screen as the one drawing the interface (null: none, so these UMG controls are the interface again).
	// Both the reader's startup and a switch between UI sets (UOKReaderScreen::SwitchTo) go through here, so what it
	// takes to hide or restore this layer is written once.
	void AdoptReaderScreen(class UOKReaderScreen* Screen);
	// A report for the user (loaded, saved, a mod missing): on the DreamGUI screen's notice when it is shown, else the
	// engine's on-screen messages (those draw at the top left, over the screen's left panel). Key replaces a report
	// with the same key, as AddOnScreenDebugMessage does.
	void ScreenNote(int32 Key, float Seconds, const FColor& Color, const FString& Text);
	/** After a load: the mods the card names that its open found nowhere, on screen (worker; OKBusy while it runs). */
	void CheckAbsentMods(const FString& Card,int32 Generation,const FString& Game);
	// Cards in the list that could not be read or opened: the list marks them instead of leaving them out.
	TMap<FString, FString> UnopenableCards;
	double FpsShownAt = 0.;
	void TickFpsText();
	bool bModelLayout = false;
	void SetModelLayout(bool bEnabled);

	UPROPERTY()
	TObjectPtr<UVerticalBox> ShapeBox;

	UPROPERTY()
	TArray<TObjectPtr<UOKShapeSlider>> ShapeSliders;
 UPROPERTY() TArray<TObjectPtr<UWidget>> ShapeSeparators;

	UPROPERTY()
	TObjectPtr<UVerticalBox> CardCol;

	UPROPERTY()
	TObjectPtr<UVerticalBox> InspectCol;

	UPROPERTY()
	TObjectPtr<UButton> Load3DButton;

	UPROPERTY()
	TObjectPtr<UButton> ShapeLoadButton;

	UPROPERTY()
	TObjectPtr<UTextBlock> Load3DLabel;

	void SyncShapeSliders();
	void SetLoadBusy(bool bBusy);
	void ApplyClickInputMode();
};
