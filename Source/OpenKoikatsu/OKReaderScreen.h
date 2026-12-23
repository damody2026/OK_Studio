#pragma once
#include "CoreMinimal.h"
#include "Core/DreamTextUserWidget.h"
#include "HAL/ThreadSafeBool.h"
#include "OKReaderScreen.generated.h"

class UOKCharacterController;
class AKKPreviewActor;
class UDreamButton;
class UDreamSlider;
class UDreamToggle;
class UDreamDropdown;
class UDreamTextInput;
class UDreamScrollBox;
class UDreamSpinBox;
class UDreamProgressBar;
class UDreamRectBlock;
class UDreamRadioButton;
class UDreamTabView;
class UDreamListView;
class UWidget;
class UPanelWidget;
class FJsonValue;
class FJsonObject;

// The options of a choice control, for a refusal ("not one of the choices: a | b | c"): a caller of ui_set／the control
// channel that names an option the control does not have learns which it has instead of guessing again. At most 40
// are written (a catalogue combo has thousands), with how many there are in all.
inline FString OKChoiceList(const TArray<FString>& Options)
{
	constexpr int32 Shown=40;
	TArray<FString> Head(Options.GetData(),FMath::Min(Options.Num(),Shown));
	FString Out=FString::Join(Head,TEXT(" | "));
	if(Options.Num()>Shown)Out+=FString::Printf(TEXT(" | ... (%d in all)"),Options.Num());
	return Options.IsEmpty()?FString(TEXT("(none)")):Out;
}

// The card reader's DreamGUI screen (DUI/Reader/ReaderScreen.dui) and its controls (DUI/Reader/Controls/*.dui).
//
// The character controller (UOKCharacterController) keeps its UMG widgets as the model: every handler, the save
// paths and the game MCP (ui_*, reader_call) read and write those. They are no longer drawn -- the controller's
// UMG root is see-through and lets the pointer through -- and this screen shows a DreamGUI control for each one:
// a value set here is set on the UMG control and its event fired, exactly what ui_set does; what the controller
// changes on its side shows here on the next frame.

// One mirrored control. The .dui file decides which of the parts below exist; the rest stay null.
UCLASS()
class OPENKOIKATSU_API UOKDreamControl : public UDreamTextUserWidget
{
	GENERATED_BODY()
public:
	UPROPERTY() TObjectPtr<UDreamWidget> Label;
	UPROPERTY() TObjectPtr<UDreamButton> Button;
	UPROPERTY() TObjectPtr<UDreamSlider> Slider;
	UPROPERTY() TObjectPtr<UDreamToggle> Toggle;
	UPROPERTY() TObjectPtr<UDreamDropdown> Choice;
	UPROPERTY() TObjectPtr<UDreamTextInput> Input;
	UPROPERTY() TObjectPtr<UDreamWidget> Picture;
	// Shown in the picture's place while there is none (UOKReaderScreen::AddPictureNote).
	TWeakObjectPtr<UOKDreamControl> PictureNote;
	void ShowPicture(UTexture* Texture,const FString& Note);
	// A drawer: the header button, its title and the body that folds away.
	UPROPERTY() TObjectPtr<UDreamButton> Header;
	UPROPERTY() TObjectPtr<UDreamWidget> Title;
	UPROPERTY() TObjectPtr<UDreamWidget> Body;
	// A drawer's fold sign (▼ open, ▶ folded).
	UPROPERTY() TObjectPtr<UDreamWidget> Arrow;
	// The kinds a mod's page has and no mirrored control does (OKReaderModPage.cpp).
	UPROPERTY() TObjectPtr<UDreamSpinBox> Spin;
	UPROPERTY() TObjectPtr<UDreamProgressBar> Progress;
	UPROPERTY() TObjectPtr<UDreamRadioButton> Radio;
	UPROPERTY() TObjectPtr<UDreamTabView> Tabs;
	UPROPERTY() TObjectPtr<UDreamListView> List;
	UPROPERTY() TObjectPtr<UDreamScrollBox> Scroll;
	UPROPERTY() TObjectPtr<UDreamWidget> Swatch;
	// A tile's own plate, behind its picture: a set may frame it to mark the item the card has on
	// (OKReaderUi::FStyle::SelectedFrame).
	UPROPERTY() TObjectPtr<UDreamWidget> Face;
	// Draw this tile as the one in use (OKReaderUi::FStyle::SelectedFrame); nothing where the set asks for nothing.
	void ShowChosen(bool bChosen);

	// The UMG control this one shows (null for a control of the screen's own).
	TWeakObjectPtr<UWidget> Source;
	// Pressed when there is no UMG source (the screen's own buttons).
	TFunction<void()> OnPressed;
	// Switched when there is no UMG source (the screen's own toggles, e.g. the hair colour settings, which are the
	// player's and belong to no card field, so there is no property row to mirror).
	TFunction<void(bool)> OnToggled;
	// A control bound to a value kept elsewhere rather than to a UMG control (a mod's control, OKReaderModPage): Pull shows
	// the value now (every Sync), Push hands on a value the person set here, as text -- a number, "1"/"0", an option's
	// index, the typed text, "#RRGGBB" -- and says why not when it is refused.
	TFunction<void(UOKDreamControl&)> Pull;
	TFunction<bool(const FString&,FString&)> Push;
	// A bound drop-down's or list's options as shown (set takes an option's text or index).
	TArray<FString> BoundOptions;
	// Pull now, as Sync does: the values it puts in fire no change of the person's.
	void PullNow(){if(Pull){TGuardValue<bool> Guard(bPushing,true);Pull(*this);}}
	// Text shown instead of the source's own (a drawer's title, a tab).
	FString FixedText;
	// What the control is called in its path (ControlPath, the game MCP's "Dream/..." key) when it shows no text of its
	// own: a text field, whose shown text is the value typed into it.
	FString PathName;
	// A drop-down: only the options matching this show (a search field above it sets it).
	FString Filter;
	// Hidden and shown with this control (its search field), and only for a list of at least SearchMinOptions entries.
	TWeakObjectPtr<UDreamWidget> Companion;
	static constexpr int32 SearchMinOptions=30;

	void SetText(const FString& Text);
	void SetOpen(bool bOpen);
	bool IsOpen() const { return bOpen; }
	// Copy the UMG control's state into this one. Cheap when nothing changed.
	void Sync();
	// A click on it, as the pointer would (ok.ReaderScreen press): false when it is not a shown, enabled button or toggle
	// (a toggle flips).
	bool Press();
	// Set its value as a person would (ok.ReaderScreen set): a slider's number, a toggle's on／off／1／0, a drop-down's
	// option text or index, an input's text. False when it is not shown, enabled, or the value does not fit.
	bool SetValue(const FString& Value,FString* OutNote=nullptr);
	// The UMG control behind it takes input (a header always does): press/set say "disabled" instead of doing nothing.
	bool IsOperable() const;
	// On screen now: itself and every parent shown and active. GetShown is only its own flag, and a control on a
	// hidden tab or in a folded drawer keeps it (e-cardload 2026-11-19: no control was ever marked [not shown]).
	bool IsOnScreen() const;
	// A control of the screen's own that a person operates, with no UMG behind it (a mod page's): number, bool, choice,
	// text or button; empty for any other. The game MCP's ui_widgets lists these with the UMG controls.
	FString BoundKind() const;
	void DescribeBound(FJsonObject& Out) const;
	const FString& GetShownText() const { return ShownText; }

protected:
	virtual void NativeOnInitialized() override;
	UFUNCTION() void HandleClicked();
	UFUNCTION() void HandleHeader();
	UFUNCTION() void HandleSlider(float Value);
	UFUNCTION() void HandleToggle(bool bOn);
	/** A press on a toggle's caption: flips it as a press on its box does (the whole row is the switch). */
	void FlipFromCaption();
	UFUNCTION() void HandleChoice(int32 Index);
	UFUNCTION() void HandleInputCommitted(const FString& Text);
	UFUNCTION() void HandleSpin(float Value);
	UFUNCTION() void HandleRadio(bool bOn);
	UFUNCTION() void HandleList(int32 Index);
	bool PushValue(const FString& Value,FString* OutNote);

private:
	bool bPushing=false;
	bool bOpen=true;
	// The opacity Sync last set for "takes no input" (OKReaderUi::FStyle::DisabledDim); -1 before it set any.
	float ShownDim=-1.f;
	// A picture-picker tile: the quiet frame its .dui drew (width, colour) and whether it is drawn as the chosen one.
	TOptional<TPair<float,FColor>> QuietFrame;
	int32 ShownChosen=-1;
	bool bCaptionFitted=false;
	FString ShownText;
	TArray<FString> ShownOptions;
	// Shown option -> the UMG option index; the filter and option count it was made for.
	TArray<int32> OptionMap;
	FString ShownFilter;
	int32 ShownSourceCount=-1;
	// The UMG selection the filtered list was made for (it is kept in that list; see Sync).
	int32 ShownSelected=INDEX_NONE;
	TWeakObjectPtr<class UTexture> ShownTexture;
};

// A row or column holding mirrored children, kept in step with the UMG panel it shows.
struct FOKDreamMirrorPanel
{
	TWeakObjectPtr<UPanelWidget> Source;
	TWeakObjectPtr<UDreamWidget> Target;
	int32 Children=-1;
	// Which UMG children it was mirrored from: a list rebuilt with as many new widgets (a page of the picture picker, of the
	// detailed editor) is mirrored again too.
	TArray<TWeakObjectPtr<UWidget>> Kids;
	bool bHorizontal=false;
};

UCLASS()
class OPENKOIKATSU_API UOKReaderScreen : public UDreamTextUserWidget
{
	GENERATED_BODY()
public:
	UPROPERTY() TObjectPtr<UDreamWidget> LeftPanel;
	UPROPERTY() TObjectPtr<UDreamWidget> CameraBar;
	UPROPERTY() TObjectPtr<UDreamWidget> NamePlate;
	UPROPERTY() TObjectPtr<UDreamWidget> RightPanel;
	// The frosted glass behind each panel and the frame over it: only the Swiss set has these nodes, so every other
	// set is left exactly as it was (UOKReaderScreen::ApplyGlass).
	UPROPERTY() TObjectPtr<UDreamWidget> LeftGlass;
	UPROPERTY() TObjectPtr<UDreamWidget> RightGlass;
	UPROPERTY() TObjectPtr<UDreamWidget> LeftFace;
	UPROPERTY() TObjectPtr<UDreamWidget> RightFace;
	UPROPERTY() TObjectPtr<UDreamButton> BackToLauncher;
	UPROPERTY() TObjectPtr<UDreamButton> Tab0;
	UPROPERTY() TObjectPtr<UDreamButton> Tab1;
	UPROPERTY() TObjectPtr<UDreamButton> Tab2;
	UPROPERTY() TObjectPtr<UDreamButton> Tab3;
	// The .dui's own words (the tab bar, the back button, the plugin heading): the screen writes them from the
	// text table at start-up and again on a language change, so a UI set's file keeps only a readable default.
	UPROPERTY() TObjectPtr<UDreamWidget> BackLabel;
	UPROPERTY() TObjectPtr<UDreamWidget> Tab0Label;
	UPROPERTY() TObjectPtr<UDreamWidget> Tab1Label;
	UPROPERTY() TObjectPtr<UDreamWidget> Tab2Label;
	UPROPERTY() TObjectPtr<UDreamWidget> Tab3Label;
	UPROPERTY() TObjectPtr<UDreamWidget> PluginTitle;
	// The character editor shell (FStyle::bEditorShell, DUI/Custom/ReaderScreen.dui, OKReaderEditorShell.cpp): the
	// handoff's WBP_CustomEditor / WBP_CustomFacePage / WBP_CustomNewFeatures instances and the column the reader's
	// controls sit in. Null in every other set.
	UPROPERTY() TObjectPtr<UDreamWidget> Editor;
	UPROPERTY() TObjectPtr<UDreamWidget> FacePage;
	UPROPERTY() TObjectPtr<UDreamWidget> NewFeatures;
	UPROPERTY() TObjectPtr<UDreamWidget> ReaderColumn;
	// Whether the shell's eighth tile (new features) is up: it has no category of the reader's behind it.
	bool bShellNewFeatures=false;
	// The face page's tab last chosen (0-17): several tabs open the same reader page, so the page alone cannot say it.
	int32 ShellFaceTab=0;
	// The outfit name last written into the shell's outfit field.
	FString ShellOutfitShown;
	void SetupEditorShell();
	// The shell's state from the reader's: which tile is lit, which tab, which of the page's parts shows.
	void SyncEditorShell();
	void RefreshEditorShellLabels();
	void TickEditorShell();
	UFUNCTION() void HandleShellRoute(const FString& Route);
	UFUNCTION() void HandleShellFaceTab(int32 FaceTab);
	UFUNCTION() void HandleShellBack();
	UFUNCTION() void HandleShellOutfit();
	class UOKDreamControl* OwnLabel(const TCHAR* Id,class UOKDreamControl* Made);
	// The search fields above the motion lists: their placeholder is set once when the panel is built, so the
	// language change writes it again (Docs/READER_I18N.md).
	TArray<TPair<FString, TWeakObjectPtr<class UOKDreamControl>>> OwnPlaceholders;
	// A mirrored UMG field and the Dream control showing it: the placeholder is copied from the UMG hint.
	TArray<TPair<TWeakObjectPtr<class UEditableTextBox>, TWeakObjectPtr<class UOKDreamControl>>> MirroredHints;
	void RefreshChromeLabels();
	// Built once at startup, so a language change has to write them again: the framing bar over the 3D view and
	// the editor's own drawer on the right (Docs/READER_I18N.md).
	TArray<TPair<FString, TWeakObjectPtr<class UOKDreamControl>>> OwnLabels;
	UPROPERTY() TObjectPtr<UDreamWidget> RailHost;
	UPROPERTY() TObjectPtr<UDreamWidget> SubMenuHost;
	// The windows a FStyle::bFloatingLeft set floats the list and the page in (null in every other set), and the
	// heights FitFloatingWindows last gave them.
	UPROPERTY() TObjectPtr<UDreamWidget> SubMenuWindow;
	UPROPERTY() TObjectPtr<UDreamWidget> PageWindow;
	float FittedSubMenuHeight=-1.f,FittedPageHeight=-1.f;
	// The colour window of the sets that have one (KK / KKS: the original's CvsColor, 400 x 312 at (632, 752)): the open
	// colour's hue / saturation / value go there instead of under its row on the page (BuildMakerRgb).
	UPROPERTY() TObjectPtr<UDreamWidget> ColourWindow;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourHost;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourTitle;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourSquare;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourHue;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourSquareMark;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourHueMark;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourPreview;
	UPROPERTY() TObjectPtr<UDreamWidget> ColourHexHost;
	// The open colour as hue (0-360) / saturation / value, and what writes it to the card. The square and bar only move
	// the marks while dragged; the colour is written when the button comes up (as the sliders are).
	TSharedPtr<FLinearColor> ColourHsv;
	TFunction<bool(const FLinearColor&,FString&,bool)> ColourSubmit;	// the last: released (false while dragged)
	TWeakObjectPtr<class UOKDreamControl> ColourHexInput;
	int32 ColourDrag=0;	// 0 none, 1 the square, 2 the hue bar
	bool bColourMouseWasDown=false;
	void RefreshColourWindow();
	void ListColourWindow(FOutputDevice& Out) const;	// ok.ReaderScreen colourwindow
	void TickColourWindow();
	// Where a page puts what belongs in the colour window (a colour's transparency): the window while it is open, else Page.
	UDreamWidget* ColourRowsInto(UDreamWidget* Page) const{return ColourHost&&ColourWindow&&ColourWindow->GetShown()?ColourHost.Get():Page;}
	// The kind window of the sets that have one (swisseditor: the original maker's type-select window, beside the page
	// over the view): a picker opened from a page row (head kind, eyebrow, eyeline...) lists its kinds there instead of
	// under the row. Every other set has none and the kinds go on the page as before.
	UPROPERTY() TObjectPtr<UDreamWidget> KindWindow;
	UPROPERTY() TObjectPtr<UDreamWidget> KindTitle;
	UPROPERTY() TObjectPtr<UDreamScrollBox> KindScroll;
	UDreamWidget* KindRowsInto(UDreamWidget* Page,const FString& Title);
	void FitFloatingWindows();
	UPROPERTY() TObjectPtr<UDreamScrollBox> MakerSubMenu;
	// The viewport size Layout() last ran for (FStyle::CameraBarEnd depends on the canvas's width).
	FIntPoint LaidOutViewport = FIntPoint::ZeroValue;
	// The rail's slot after the icons where its text entries stack (FStyle::MakerRailTextSlot).
	UPROPERTY() TObjectPtr<UDreamWidget> MakerRailStack;
	FString MakerFacePicker;
	FString MakerEyePicker;
	FString MakerEyeColour;
	int32 MakerEyeSide=0;
	FString MakerFaceMaterialScope;
	FString MakerMaterialName;
	FString MakerMaterialClipboard;
	bool bMakerMaterialClipboardBusy=false;
	FString KsoxImportPath;
	TMap<FString,FString> MakerFaceThumbPaths;
	FString MakerFaceThumbRoot;
	// Asks for the pictures of what the card has in Targets, those not asked for yet (one request for them all).
	void LoadMakerFaceThumbs(const TArray<FString>& Targets);
	// A kind row as the original maker lays it: the picture of the kind in use in a frame that is always there (empty for
	// 「なし」), and the button that opens the kinds. Pressing the frame opens them too.
	class UOKDreamControl* MakeKindRow(UDreamWidget* Page,const FString& Target,const FString& Label,TFunction<void()> Press);
	// The frame alone. TargetNow is asked at every sync, so a kind just chosen shows without the page being built again.
	class UOKDreamControl* MakeKindPreview(UDreamWidget* Into,TFunction<FString()> TargetNow,TFunction<void()> Press);
	// Label with the name of what the card has in Target now.
	FString KindCaption(const FString& Label,const FString& Target) const;
	// The words over a tile that has no picture (being read, or none to show).
	void AddPictureNote(class UOKDreamControl* Tile);
	// ok.ReaderScreen pictures: how many picker tiles show a picture, say there is none, are being read or are blank, and
	// each kind frame of the page (Tools/tests/reader_pictures_smoke.lua).
	FString DescribePictures() const;
	int32 MakerCategorySex = INDEX_NONE;
	UPROPERTY() TObjectPtr<UDreamWidget> CategoryTitle;
	UPROPERTY() TObjectPtr<UDreamScrollBox> LeftScroll;
	UPROPERTY() TObjectPtr<UDreamWidget> LeftResizeHandle;
	UPROPERTY() TObjectPtr<UDreamWidget> CameraBarHost;
	UPROPERTY() TObjectPtr<UDreamWidget> FileBarHost;
	UPROPERTY() TObjectPtr<UDreamWidget> OutfitBar;
	UPROPERTY() TObjectPtr<UDreamWidget> OutfitBarHost;
	UPROPERTY(Transient) TMap<FString, TObjectPtr<UTexture2D>> MakerIcons;
	UPROPERTY() TObjectPtr<UDreamWidget> CardName;
	UPROPERTY() TObjectPtr<UDreamScrollBox> RightScroll;
	UPROPERTY() TObjectPtr<UDreamWidget> PluginHost;
	UPROPERTY() TObjectPtr<UDreamWidget> Notice;
	UPROPERTY() TObjectPtr<UDreamWidget> NoticeText;
	UPROPERTY() TObjectPtr<UDreamWidget> Busy;
	UPROPERTY() TObjectPtr<UDreamWidget> BusyText;
	UPROPERTY() TObjectPtr<UDreamProgressBar> BusyBar;

	// Show this screen for the controller, whose UMG tree must already be built.
	static UOKReaderScreen* Open(UOKCharacterController* Controller);
	// The reader screen up now, or null.
	static UOKReaderScreen* Shown();
	// 設定 › 介面 › 語言 changed: the words this screen builds itself (the rail, the title, the second-level menu
	// and the page up) are put up again in the new language, so the page need not be reopened.
	void LanguageChanged();
	// Its controls a person operates that no UMG control stands behind (BoundKind), on screen now.
	TArray<UOKDreamControl*> BoundControls() const;
	// Every frame from the controller's tick.
	void Tick(float DeltaSeconds);
	// The screen's own state, for the game MCP's reader state.
	FString CurrentTab() const;
	FString CurrentCategory() const;
	bool SelectCategory(const FString& Name);
	bool SelectSub(const FString& Name);
	// For ok.ReaderSweep (OKReaderSweep.cpp): a category's pages, and what is on the page up now or in the windows it opens.
	TArray<FString> SubsOf(const FString& Name) const;
	void PageControls(TArray<UOKDreamControl*>& Out,TArray<FString>& Paths) const;
	// Press the shown control named by Text: its path ("動作與表情›眼睛：面向前方", ControlPath) or its text. A text
	// several shown controls have (exactly, or failing that, containing it) is ambiguous: nothing is pressed unless
	// Index (>=0, "#N") picks one, and OutNote lists the candidates' paths.
	bool PressControl(const FString& Text,int32 Index,FString* OutNote=nullptr,const FString* SetTo=nullptr);
	// "set key=<registry key> = <value>": the control showing that key (OKCharacterMCPRegistry::Parameters), on whatever
	// page has it (the page is opened first), set as a person would. Property rows (paged, per card) are not reached yet.
	bool SetByKey(const FString& Key,const FString& To,FString* OutNote=nullptr);
	// Where a control is: region or drawer or category›sub, then the text it shows. Stable while the layout is.
	FString ControlPath(const UOKDreamControl* C) const;
	// Every shown control, path per line (ok.ReaderScreen controls).
	void ListControls(FOutputDevice& Out,const FString& Filter) const;
	void WhereControls(FOutputDevice& Out,const FString& Filter) const;	// where to put a real mouse: each shown control's middle, in window pixels
	// The controls a mouse reaches now: where each is on ui_screenshot's picture ("x y w h  path"), so a script can click it.
	void ListPlaces(FOutputDevice& Out,const FString& Filter) const;
	// One line of what the screen and the controller hold and of the live textures (ok.ReaderScreen resources): run it
	// after each card of a long session to see whether anything only grows.
	void ListResources(FOutputDevice& Out) const;
	// The control audit (ok.ReaderScreen audit): every page shown in turn, then each operable UMG control of the old
	// screen said to be mirrored on some page or not, and the short names a page shows twice. Written to
	// Saved/Reports/reader-control-audit.txt too. Returns to the page it was on.
	void AuditControls(FOutputDevice& Out);
	// Shown only while the controller's UMG layer is (the one-on-one and the studio collapse it): see Open.
	void FollowController();
	// "pages": where the pages come from and what was wrong; "pages builtin|file" / "reloadpages": build them again from
	// there (the file read anew) and show the first tab.
	void ReloadPages(const FString& Mode,FOutputDevice& Out);
	// The card list: its N-th tile clicked as the pointer would, and that card's file (ok.ReaderScreen card).
	bool PressCard(int32 Index){return CardButtons.IsValidIndex(Index)&&IsValid(CardButtons[Index])&&CardButtons[Index]->Press();}
	FString CardFile(int32 Index) const {return CardPaths.IsValidIndex(Index)?CardPaths[Index]:FString();}
	// The card a tile opens (its index in the controller's Entries; INDEX_NONE for an outfit card or no tile).
	int32 CardEntry(int32 Index) const {return CardEntries.IsValidIndex(Index)?CardEntries[Index]:INDEX_NONE;}
	void ScrollLeftPage(float Progress);
	// "pagefit": the shown page's height against the left scroll box (its view, how far it lets you scroll): a page
	// taller than the view must scroll to its end (MISMATCH otherwise). Read a few frames after the page opens.
	FString PageFit() const;
	FString DescribeMakerPreview() const;
	// Space takes the two panels away and brings them back, where the set asks for it
	// (OKReaderUi::FStyle::bSpaceHides); "ok.ReaderScreen panels [0|1]" does the same from a script.
	void ShowPanels(bool bShow);
	bool PanelsShown()const{return bPanelsShown;}
	// Show another UI set now (ok.ReaderUI use <name>, or 設定／介面 › 介面風格): the screen that is up comes down,
	// the other set's screen opens over the same UMG model, and the choice is saved for the next start. OutNote says
	// what happened, for the console and the notice. False when no set has that name, or when the other screen would
	// not open -- then the reader is left on the legacy UMG controls, which is said in OutNote.
	static bool SwitchTo(const FString& Name,FString& OutNote);
	void ShowTabPublic(int32 Index){ShowTab(Index);}
	void SetLeftWidth(float Width);
	// 設定 › 遊戲目錄 from outside the page (ok.ReaderScreen gameroot/library): saved as the page saves it, and the page,
	// when shown, shows it and what is found there. bForget: back to the default.
	void ApplyFolderSetting(bool bLibrary,const FString& Folder,bool bForget);
	/** The card wall again from the controller's list: after the listed folder changed (the wall is only refilled on
	 *  its own when the number of cards changed). */
	void FillCardGrid();
	// The game folder was changed from somewhere else (a card that brought its own installation): show what is set now.
	void RefreshGameRootPage();
	// A report from the controller (UOKCharacterController::ScreenNote), shown under the camera bar for Seconds; a report
	// with the same key replaces the one shown. The engine's own on-screen messages would draw over the left panel.
	void ShowNotice(int32 Key,float Seconds,const FColor& Color,const FString& Text);
	// The reports shown now, one per line (for the game MCP and tests).
	FString NoticeState() const;
	// Every long action running now, for `ok.ReaderScreen` and the game MCP: "載入3D 2.4s 0.62 建立顯示", "-" for none.
	FString BusyState() const;
	// The card list's pictures held now, of how many tiles ("12/101"; "-" with no card list shown).
	FString ThumbState() const;
	float GetLeftWidth() const { return LeftWidth; }
	// 顯示字級 (the controller's EditorFontSize, 設定／介面›介面): the whole screen drawn this much larger, 1 at the default 8.
	float GetUiScale() const { return UiScale; }
	static float UiScaleOf(const class UOKCharacterController* Controller);
	// The render settings that keep the reader's GPU fault away (Docs/CARD_READER_DREAMGUI.md, PageFault), for the whole
	// process from Open on: never given back (switching them while running was measured not to protect).
	static void ReaderRenderSettings();
	class UOKCharacterController* GetController() const;
	// The 3D view between the two panels in viewport pixels (the screen canvas is 1080 design pixels high): what the HUD
	// draws there (the height ruler) stays clear of the panels. False before the screen is laid out.
	bool ViewSpan(const FVector2D& ViewportSize,float& OutLeft,float& OutRight,float& OutTop,float* OutBottom=nullptr) const;
	// The colour window (KK / KKS) or the kind window (swisseditor) is open: the HUD's height ruler, which DreamGUI does
	// not draw over, stays off it.
	bool IsColourWindowOpen() const{return (ColourWindow&&ColourWindow->GetShown())||(KindWindow&&KindWindow->GetShown());}

protected:
	virtual void NativeOnInitialized() override;
	UFUNCTION() void HandleBackToLauncher();
	UFUNCTION() void HandleTab0();
	UFUNCTION() void HandleTab1();
	UFUNCTION() void HandleTab2();
	UFUNCTION() void HandleTab3();

private:
	// Sources: UMG widgets mirrored onto the page; Build: a page of the screen's own (no UMG counterpart).
	// bShownOnly: only the sources shown now are mirrored (the bone rows: hundreds, most folded away by the category);
	// Signature: the page is built again when it changes (the bone category and the X／Y／Z switch).
	// Name is the page's identity (its path, the console's `category`/`sub`, the layout tests): it stays as written in
	// the page definition. NameId is what the person reads, from the text table, so the rail, the title and the sub
	// buttons follow 設定 › 介面 › 語言 (Docs/READER_WALKTHROUGH_FINDINGS_20261128.md UI-7).
	struct FGroup {FString Name;FString NameId;TArray<TWeakObjectPtr<UWidget>> Sources;TFunction<void()> OnEnter;TFunction<void(UDreamWidget*)> Build;bool bShownOnly=false;TFunction<FString()> Signature;};
	FString ShownSignature;
	struct FCategory {FString Name;FString NameId;int32 Tab=0;TArray<FGroup> Groups;TFunction<void()> OnEnter;};

	TWeakObjectPtr<UOKCharacterController> Controller;
	TArray<FCategory> Categories;
	int32 Tab=0;
	int32 Category=0;
	int32 Sub=0;
	float LeftWidth=560.f;
	float RightWidth=440.f;
	float UiScale=1.f;
	// The camera bar's buttons at their natural widths, plus its padding: the 3D view between the panels keeps this much.
	float CameraBarWidth=0.f;
	bool bBuilt=false;
	bool bShownModelLayout=false;
	int32 ShownEntries=-1;
	bool bResizing=false,bResizeMouseWasDown=false;
	float ResizeStartX=0.f,ResizeStartWidth=0.f;

	UPROPERTY() TArray<TObjectPtr<UOKDreamControl>> Controls;
	UPROPERTY() TArray<TObjectPtr<UOKDreamControl>> RailButtons;
	UPROPERTY() TArray<TObjectPtr<UDreamWidget>> RailSpacers;
	UPROPERTY() TArray<TObjectPtr<UOKDreamControl>> SubButtons;
	UPROPERTY() TArray<TObjectPtr<UOKDreamControl>> Drawers;
	UPROPERTY() TArray<TObjectPtr<UDreamWidget>> PageWidgets;
	// The card list's buttons, their texts, and the card they last marked as the current one.
	UPROPERTY() TArray<TObjectPtr<UOKDreamControl>> CardButtons;
	TArray<FString> CardTexts;
	// Each tile's card (its index in the controller's Entries; INDEX_NONE for an outfit card): a search shows only some.
	TArray<int32> CardEntries;
	// The grid the tiles sit in, rebuilt alone when the search changes (the search field keeps the keyboard), whether it
	// lists outfit cards (衣服卡總欄) rather than characters, and what the count line under the search says.
	UPROPERTY() TObjectPtr<UDreamWidget> CardGrid;
	TWeakObjectPtr<UOKDreamControl> GridCount,ClothesModeButton;
	bool bClothesGrid=false;
	// The searches (kept while the reader runs), the outfit-card list it last read (OkClothesVersion), and whether a tile
	// wears the outfit card whole or only its clothes.
	FString CardFilter,ClothesFilter;
	int32 ShownClothesVersion=-1;
	// The outfit-card list is read on a worker thread (every PNG in the folder is opened to see whether it is a
	// coordinate card), so the window keeps drawing and the progress bar can move. The grid fills from ClothesListed;
	// ClothesListFor is the OkClothesVersion it was read at (-1: must be read again), and a 重新整理 that lands while a
	// read is on the way marks it stale instead of starting a second one.
	TArray<FString> ClothesListed;
	int32 ClothesListFor=-1;
	bool bClothesListInFlight=false,bClothesListStale=false;
	void BeginClothesListScan();
	bool bWearClothesOnly=false;
	bool bMakerLoadCoordinateClothes=true;
	bool bMakerLoadCoordinateAccessories=true;
	bool bMakerLoadCoordinateOverlays=true;
	int32 ShownCardSelection=INDEX_NONE;
	// How many cards were marked as not opening when the list was last marked.
	int32 ShownUnopenable=0;
	struct FNote{FString Text;FColor Color;double Until=0;uint64 Order=0;};
	TMap<int32,FNote> Notes;
	uint64 NoteOrder=0;
	bool bRulesProblemSaid=false;	// the rules-did-not-load notice is up (OKReaderRulesProblem)
	// The text the notice shows, and whether it is shown (as laid out until the first frame hides it).
	FString ShownNotice;bool bNoticeShown=true;
	void TickNotice();
	// The progress bar for every action over half a second (OKBusyProgress.h). NoticeTop is where the notice sits
	// with no bar up; with one it moves down below it.
	FString ShownBusy;bool bBusyShown=true;float ShownBusyPercent=-1.f;float NoticeTop=-76.f;double NextBusyAt=0.;
	void TickBusy();
	// The card list's pictures, one per tile (null until it scrolls into view; dropped again far out of it), and which
	// tiles have a decode on the way. ThumbGeneration discards a decode finishing after the list was rebuilt.
	UPROPERTY() TArray<TObjectPtr<class UTexture2D>> CardThumbs;
	TArray<FString> CardPaths;
	TArray<bool> CardThumbLoading;
	int32 ThumbsInFlight=0;
	int32 ThumbGeneration=0;
	// Raised when the list is rebuilt: decodes still on workers stop and never report back (a destroyed screen is caught by
	// the weak pointer the report holds).
	TSharedRef<FThreadSafeBool> ThumbCancel=MakeShared<FThreadSafeBool>(false);
	// Every picture texture the list ever made, kept for the screen's life and reused (FreeThumbs: the ones no tile shows):
	// none is collected while DreamGUI may still draw it.
	UPROPERTY() TArray<TObjectPtr<class UTexture2D>> ThumbPool;
	TArray<class UTexture2D*> FreeThumbs;
	void GiveBackThumb(class UTexture2D* Texture);
	class UTexture2D* PutThumb(int32 Width,int32 Height,const TArray<uint8>& Bgra);
	// The 遊戲目錄 page's fields and what they report (the folder count runs on a worker).
	TWeakObjectPtr<UOKDreamControl> RootInput,RootStatus,LibraryInput,LibraryStatus;
	/** 設定 › 遊戲目錄: what the last mods-index rebuild said, and when the index was last built. */
	TWeakObjectPtr<UOKDreamControl> ModReindexStatus,ModReindexBuilt;
	/** Redraws those two. `Line` non-empty replaces the first; the second is read from the database either way. */
	void RefreshModReindexStatus(const FString& Line);
	int32 RootCheckGeneration=0;
	// Whether the hidden UMG layer held the keyboard focus last frame (it is logged when it starts to).
	bool bUmgHadFocus=false;
	TArray<FOKDreamMirrorPanel> Panels;
	// The page's part of the picture picker and of the detailed editor (target prefixes, property tokens), asked for again
	// while the controller is busy (reading the catalog it opens neither): see SyncAll.
	TOptional<TArray<FString>> WantedTargets,WantedProperties;

	void BuildCategories();
	// The pages without the mods' (pages.json, else the built-in ones).
	void BuildBaseCategories();
	// A "Mods" category after the others when the mod host runs in the reader (OKReaderMods): each mod's reader_ui
	// pages, and one page of "apply this mod's data when a card loads" switches.
	void AddModCategory();
	// One mod page's items (OKReaderModPage.cpp, Docs/OK_MOD_HOOKS.md §4): DreamGUI controls made here, bound to the mod's
	// values (OKReaderMods::Value／Set) with no UMG behind them. Returns the height it took, roughly (a tab view is as
	// tall as its tallest page).
	float BuildModItems(UDreamWidget* Into,const TArray<TSharedPtr<FJsonValue>>& Items,const FString& Where,bool bRow);
	float BuildModItem(UDreamWidget* Into,const TSharedPtr<FJsonObject>& Item,const FString& Where,bool bRow);
	// A caption beside a value control: the row and the caption (null when the item has no label).
	UDreamWidget* ModRow(UDreamWidget* Into,const TSharedPtr<FJsonObject>& Item,bool bRow);
	// The pictures mod pages show, by file: kept for the screen's life (never collected while DreamGUI may draw one).
	UPROPERTY() TMap<FString,TObjectPtr<class UTexture2D>> ModPictures;
	// The pages from Config/ReaderEditor/pages.json (-ReaderPages=<file> overrides; Docs/READER_DATA_DRIVEN_PAGES_DESIGN.md).
	// A file that cannot be read keeps the built-in pages (BuildCategories' own) with the error in red; a bad entry is
	// left out and named. Never the old UMG screen.
	FString PagesFile() const;
	// "file <path>" or "builtin"; what was wrong with the file (shown in red on every page and in the notice).
	FString PagesSource;
	TArray<FString> PagesErrors;
	// The registry keys the definition file names (items' "key"): the audit's data-side column.
	TArray<FString> PageKeys;
	// ok.ReaderScreen pages builtin: build the hand-written pages even when the file reads (to compare audits).
	bool bBuiltinPages=false;
	void ShowPagesErrors(UDreamWidget* Page);
	void BuildDrawers();
	void BuildCameraBar();
	void BuildPluginTools();
	void ShowTab(int32 Index);
	void ShowCategory(int32 Index,int32 SubIndex=0);
	void ClearPage();
	void MarkCurrentCard();
	void TickThumbnails();
	// The card wall (bClothes false) or the outfit-card list: a search field and a grid of tiles under it (FillCardGrid).
	void BuildCardGrid(UDreamWidget* Page,bool bClothes);
	// 人物卡總欄 › 配種: the parents, the buttons and what the last breeding said (BreedLabel, kept current by SyncAll);
	// the card wall under it picks the cards.
	void BuildBreedPage(UDreamWidget* Page);
	TWeakObjectPtr<UOKDreamControl> BreedLabel;
	int32 ShownPicturesVersion=-1;
	// The tiles let go of their pictures and go, decodes still on the way are dropped.
	void ClearCardTiles();
	void BuildEyeOverlayPage(UDreamWidget* Page,bool bSkin=false);
	void BuildGameRootPage(UDreamWidget* Page);
	// 設定 › 介面更新率: how many times a second the DreamGUI interface updates (DreamUI.UpdateRate), apart from the 3D view.
	void BuildUIRatePage(UDreamWidget* Page);
	// 設定／介面 › 介面風格: which UI set the reader shows (OKReaderUi.h), switched here and saved.
	void BuildUiSetPage(UDreamWidget* Page);
	void CheckGameRoot(const FString& Root);
	void CheckLocalLibrary(const FString& Library);
public:
	// The system dialogs, public since 2026-12-08: 光影風格 › 畫面濾鏡 (OKGalleryLightingControls.cpp) picks its
	// own PNG with this one instead of this module growing a second picker. They touch nothing on this screen.
	static FString PickFolder(const FString& Title,const FString& Start);
	// 同一个系统对话框，挑一个 PNG（材質貼圖那页用）。
	static FString PickFile(const FString& Title,const FString& Start);
	static FString PickPath(const FString& Title,const FString& Start,bool bFolder,const TCHAR* TypeName=TEXT("PNG"),const TCHAR* TypePattern=TEXT("*.png"));
	bool TryMakerShapeDefault(bool bBody,int32 Index,float& Out) const;
	bool PlayMakerVoiceSample(FString& Error);
private:
	// 頭髮 › HairDeck 生成: a reference picture to generate hair from, a HairDeck hair file, keeping it in the card
	// (HairDeckLabel says what the last step did, kept current by SyncAll).
	void BuildHairDeckPage(UDreamWidget* Page);
	// The accessory move window (OKReaderAccessoryPage.cpp).
	void BuildAccessoryMovePage(UDreamWidget* Page);
	void BuildMakerAccessoryColors(UDreamWidget* Page);
	// The outfit copy window (OKReaderAccessoryPage.cpp).
	void BuildOutfitCopyPage(UDreamWidget* Page);
	void BuildMakerAccessoryCopyPage(UDreamWidget* Page);
	// Re-shooting the card picture (OKReaderCardFace.cpp).
	void BuildCardFacePage(UDreamWidget* Page);
	void BuildMakerFiles(UDreamWidget* Page);
	void LoadMakerCharacterParts(const FString& Source);
	bool bMakerCharacterLoadWindow=false;
	static constexpr uint16 AllMakerCharacterParts=(1u<<9)-1;
	uint16 MakerCharacterParts=AllMakerCharacterParts;
	void CaptureCardPicture(int32 View, TFunction<void(UOKCharacterController&, TArray<uint8>)> Apply);
	TWeakObjectPtr<UOKDreamControl> HairDeckLabel;
	// 原作編輯器那幾頁自己的按鈕與開關（OKReaderPageBuilders.cpp）。手寫的 BuildCategories 與
	// Config/ReaderEditor/pages.json 的 `builder` 兩條路都呼叫同一份，所以兩條路上的那一頁長得一樣：
	// 2026-11-19 `a1377c52b` 只加在手寫那條，於是預設走 pages.json 的畫面整頁都沒有（2026-12-18）。
	void BuildPupilCopyButtons(UDreamWidget* Page);		// 瞳：左右眼互相複製（eye_copy）
	void BuildHairSlotSettings(UDreamWidget* Page);		// 四個髮槽頁共通：四個開關與五顆按鈕
	void BuildTexturesPage(UDreamWidget* Page,const FString& CharacterScope=FString());
	void BuildMakerMaterialPage(UDreamWidget* Page,const FString& Scope);
	void BuildMakerRate(UDreamWidget* Page,const FString& Key,const FString& LabelId,const FString& OtherKey=FString());
	void BuildMakerFaceAsset(UDreamWidget* Page,const FString& Target,const FString& Caption);
	void BuildMakerMakeup(UDreamWidget* Page);
	void BuildMakerAllFaceShapes(UDreamWidget* Page);
	void BuildMakerEyePage(UDreamWidget* Page);
	void BuildMakerForeground(UDreamWidget* Page,const FString& Key,const FString& LabelId,const FString& Path);
	void BuildMakerDoubleTooth(UDreamWidget* Page);
	void EnterMakerEyePage();
	FString MakerEyeSignature() const;
	void BuildMakerRgb(UDreamWidget* Page,const FString& Key,const FString& OtherKey,const FString& LabelId,
		const TArray<FString>& FieldKeys={},const FString& Caption={});
	// 這三頁要的進頁動作與重建判準，兩條路共用（builder 只給 Build，這兩個要另外掛）。
	void TexturesEnter();
	FString TexturesSignature() const;
	// 材質貼圖那页输入框里的路径，页面重建时留着（非同步读回来会重建一次）。
	FString TexturePath;
	void Layout();
	void TickResize();
	void SyncAll();
	void ApplyWantedScopes();
	void BuildMakerPreviewPanel();
	void CompactMakerRight(UDreamWidget* Node);
	void BuildMakerSceneChoice(UDreamWidget* Panel, int32 Slot, const TCHAR* Label, const TCHAR* Key);
	void BuildMakerLookRate(UDreamWidget* Panel, int32 Slot, const TCHAR* Key);
	void TickMakerSceneControls();
	void TickMakerVoice(bool bMaker);
	TWeakObjectPtr<AKKPreviewActor> MakerVoiceActor;
	TWeakObjectPtr<class UKKSpeechWave> MakerVoiceWave;
	TFunction<void(AKKPreviewActor&)> RestoreMakerVoiceFace;
	TArray<int32> MakerVoiceSamples;
	bool bMakerVoiceLoading=false;
	void ApplyMakerSceneChoice(int32 Slot);
	void ApplyMakerLook(int32 Slot);
	TArray<TSharedPtr<FJsonValue>> MakerSceneRows[6];
	int32 MakerSceneSelection[6] = {};
	float MakerLookRate[2] = {0.5f, 0.5f};
	FString MakerSceneCatalogKey;
	FString MakerForegroundConfigRoot;
	bool bMakerConfigForegroundEyes=false,bMakerConfigForegroundBrows=false;
	TArray<float> MakerBodyDefaults;
	TArray<float> MakerFaceDefaults;
	FString MakerSceneCard;
	int32 MakerSceneRevision = 0;
	bool bMakerSceneCatalogBusy = false;
	bool bMakerResetPoseOnCard = false;
	bool bMakerResetExpressionOnCard = false;
	TWeakObjectPtr<AKKPreviewActor> MakerSceneActor;
	void BuildMakerBackground(UDreamWidget* Panel);
	void RefreshMakerBackgroundFiles();
	void RefreshMakerBackgroundLabels();
	void ApplyMakerBackground();
	void PlaceMakerBackground();
	void BuildMakerFrame(UDreamWidget* Panel, int32 Index);
	FString MakerFrameFile(int32 Index) const;
	void ApplyMakerPreviewDisplay();
	void RestoreMakerPreviewDisplay();
	TWeakObjectPtr<AKKPreviewActor> MakerDisplayActor;
	float MakerPreviewRefreshDelay = 0.f;
	TSet<TWeakObjectPtr<USceneComponent>> MakerHiddenAccessories;
	TArray<int32> MakerAccessoryCategories;
	FString MakerAccessoryCard;
	int32 MakerAccessoryOutfit = INDEX_NONE;
	int32 MakerAccessoryLoad = INDEX_NONE;
	TSet<TWeakObjectPtr<AActor>> MakerHiddenBackdrops;
	bool bMakerShowAccessoryMain = true;
	bool bMakerShowAccessorySub = true;
	bool bMakerShowBackdrop = true;
	bool bMakerImageBackdrop = true;
	bool bMakerBackdropReady = false;
	FColor MakerBackdropColor = FColor(143, 151, 148);
	FString MakerBackdropRoot;
	FString MakerBackdropSource;
	TArray<FString> MakerBackgroundFiles;
	int32 MakerBackgroundIndex = 0;
	TWeakObjectPtr<class UProceduralMeshComponent> MakerBackdropPlane;
	TWeakObjectPtr<UOKDreamControl> MakerBackdropPicker;
	TWeakObjectPtr<UOKDreamControl> MakerBackdropMode;
	struct FMakerFrame
	{
		TArray<FString> Files;
		int32 Index = 0;
		bool bShow = false;
		FString ShownFile;
		TWeakObjectPtr<class UProceduralMeshComponent> Plane;
		TWeakObjectPtr<UOKDreamControl> Position;
	};
	FMakerFrame MakerFrames[2];

	UOKDreamControl* MakeControl(const TCHAR* Kind,UDreamWidget* Into);
	UOKDreamControl* MakeOwnButton(UDreamWidget* Into,const FString& Text,TFunction<void()> Press);
	/** What a page is called on screen: the text table's words for NameId, or Name when it has no id yet (the
	 *  pages still waiting to be moved into the tables -- walkthrough UI-7). */
	static FString PageText(const FString& Name,const FString& NameId);
	// A row of buttons that wraps instead of running off the panel (the labels' width changes with the language).
	UDreamWidget* MakeWrapPanel(UDreamWidget* Into,float Spacing);
	// A toggle of the screen's own, for a setting that is the player's and not a field of the card.
	UOKDreamControl* MakeOwnToggle(UDreamWidget* Into,const FString& Text,bool bOn,TFunction<void(bool)> Switched);
	UDreamWidget* MakePanel(UDreamWidget* Into,bool bHorizontal,float Spacing);
	void Mirror(UWidget* Source,UDreamWidget* Into,bool bInRow);
	bool InPropertyPanel(UWidget* W) const;
	static bool IsRowCaption(UWidget* W);
	float CaptionWidth() const;
	// The left page's measured height when the scroll box last took its extent (it measures only when content is added,
	// and a page is added empty and filled after).
	float ShownPageHeight=-1.f;
	float ShownRightHeight=-1.f;
	int32 RightMeasureFrame=0;
	int32 PageMeasureFrame=0;
	void MirrorRows(const TArray<UWidget*>& Kids,UDreamWidget* Target,bool bHorizontal);
	// The page coming in, and the one-shot that makes sure nothing it hid stays hidden (OKReaderUi::FStyle::bMotion).
	void PlayPageIn(UDreamWidget* Page);
	void TickPageIn();
	void TickPanels(float DeltaSeconds);
	// The glass on or off (ok.ReaderGlass): off, the panels are paper at 96% with nothing blurred behind them.
	void ApplyGlass();
	int32 ShownGlass=-1;
	bool bPanelsShown=true;
	float HidePanelsAt=-1.f;
	float EdgeHold=0.f;
	float PageInDeadline=-1.f;
	// Three frames over 12 ms in a row and the page animation stops until the next page opens.
	bool bMotionOff=false;
	int32 SlowFrames=0;
	void MirrorChildren(UPanelWidget* Source,UDreamWidget* Target,bool bHorizontal);
	void AddToHost(UDreamWidget* Host,UDreamWidget* Child,bool bFill);
};
