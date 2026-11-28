#include "OKVideoMotionPanel.h"

#include "OKReaderText.h"

#include "Blueprint/WidgetTree.h"
#include "Components/Button.h"
#include "Components/CheckBox.h"
#include "Components/EditableTextBox.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/PanelWidget.h"
#include "Components/TextBlock.h"
#include "Components/VerticalBox.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "HAL/FileManager.h"
#include "KKGameRoot.h"
#include "KKRustExtract.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonSerializer.h"
#include "OKCharacterController.h"
#include "OKMotionComboBox.h"
#include "Styling/SlateBrush.h"
#include "Widgets/SWindow.h"
#include "Widgets/Input/SEditableText.h"
#include "Misc/ConfigCacheIni.h"
#include "OKToolPaths.h"

#if PLATFORM_WINDOWS
#include "Windows/AllowWindowsPlatformTypes.h"
#include <commdlg.h>
#include "Windows/HideWindowsPlatformTypes.h"
#endif

namespace
{
	// Row 0 of the list is a word, so it is read when the list is built (Refresh runs again on a language change).
	const TCHAR* const PlaceholderId = TEXT("reader.video.choose");

	// The panel's colours, in one place: body text, field titles, notes (status, the advanced heading), errors, and the
	// text boxes' text and hint. The hint is drawn at HintOpacity of the text colour (Slate's default 0.35 left
	// 「按『選擇影片…』…」 nearly unreadable on the dark field).
	namespace PanelStyle
	{
		const FLinearColor Body = FLinearColor::White;
		const FLinearColor FieldTitle(.85f, .9f, 1.f);
		const FLinearColor Note(1.f, .92f, .45f);
		const FLinearColor Error(1.f, .35f, .25f);
		const FLinearColor FieldText = FLinearColor::White;
		constexpr float HintOpacity = .75f;
		// Fields: white text on a dark well (the default light box under white text was unreadable).
		const FColor Field(12, 18, 26), FieldHovered(20, 30, 42), FieldFocused(16, 40, 64);
		const FColor Button(24, 82, 132), ButtonHovered(30, 100, 158), ButtonPressed(18, 60, 100);
	}

	void StyleButton(UButton* Button)
	{
		FButtonStyle Style = Button->GetStyle();
		Style.Normal = FSlateColorBrush(FLinearColor::FromSRGBColor(PanelStyle::Button));
		Style.Hovered = FSlateColorBrush(FLinearColor::FromSRGBColor(PanelStyle::ButtonHovered));
		Style.Pressed = FSlateColorBrush(FLinearColor::FromSRGBColor(PanelStyle::ButtonPressed));
		Button->SetStyle(Style);
	}

	/** The hint opacity of the SEditableText inside a text box (UMG does not expose it). */
	void SetHintOpacity(const TSharedRef<SWidget>& Widget, float Opacity)
	{
		if (Widget->GetType() == TEXT("SEditableText")) { StaticCastSharedRef<SEditableText>(Widget)->SetHintTextOpacity(Opacity); return; }
		if (FChildren* Children = Widget->GetChildren())
			for (int32 I = 0; I < Children->Num(); ++I) SetHintOpacity(Children->GetChildAt(I), Opacity);
	}

	UTextBlock* Label(UWidgetTree* Tree, const FString& Text, int32 Size = 14, FLinearColor Color = PanelStyle::Body)
	{
		UTextBlock* Block = Tree->ConstructWidget<UTextBlock>();
		Block->SetText(FText::FromString(Text));
		Block->SetColorAndOpacity(FSlateColor(Color));
		Block->SetAutoWrapText(true);
		FSlateFontInfo Font = Block->GetFont();
		Font.Size = Size;
		Block->SetFont(Font);
		return Block;
	}

	UButton* Button(UWidgetTree* Tree, const FString& Text, UTextBlock** OutLabel = nullptr)
	{
		UButton* B = Tree->ConstructWidget<UButton>();
		UTextBlock* T = Label(Tree, Text, 15);
		B->SetContent(T);
		StyleButton(B);
		if (OutLabel) *OutLabel = T;
		return B;
	}

	// Text box with its recommended default prefilled and explained.
	UEditableTextBox* Field(UWidgetTree* Tree, UPanelWidget* Column, const FString& Title, const FString& Default, const FString& Hint, const FString& Help, UTextBlock** OutTitle = nullptr)
	{
		UTextBlock* TitleBlock = Label(Tree, Title, 13, PanelStyle::FieldTitle);
		if (OutTitle) *OutTitle = TitleBlock;
		Column->AddChild(TitleBlock);
		UEditableTextBox* Box = Tree->ConstructWidget<UEditableTextBox>();
		FEditableTextBoxStyle Style = Box->GetWidgetStyle();
		Style.SetForegroundColor(FSlateColor(PanelStyle::FieldText)).SetFocusedForegroundColor(FSlateColor(PanelStyle::FieldText));
		Style.SetBackgroundImageNormal(FSlateColorBrush(FLinearColor::FromSRGBColor(PanelStyle::Field)))
			.SetBackgroundImageHovered(FSlateColorBrush(FLinearColor::FromSRGBColor(PanelStyle::FieldHovered)))
			.SetBackgroundImageFocused(FSlateColorBrush(FLinearColor::FromSRGBColor(PanelStyle::FieldFocused)));
		Box->SetWidgetStyle(Style);
		Box->SetText(FText::FromString(Default));
		Box->SetHintText(FText::FromString(Hint));
		Box->SetToolTipText(FText::FromString(Help));
		Column->AddChild(Box);
		return Box;
	}

	FString VideoMotionFile(const FString& Name, const TCHAR* Extension)
	{
		return FOkSession::VideoMotionDirectory() / (Name + Extension);
	}
}

void UOKVideoMotionPanel::Build(UWidgetTree* Tree, UPanelWidget* Column, UOKCharacterController* InOwner)
{
	Owner = InOwner;
	Column->AddChild(Say(Label(Tree, OKReaderT(TEXT("reader.video.section")), 18), TEXT("reader.video.section")));
	Combo = Tree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("VideoMotionCombo"));
	Tip(Combo, TEXT("reader.video.list_tip"));
	Combo->OnSelectionChanged.AddDynamic(this, &UOKVideoMotionPanel::OnSelected);
	Column->AddChild(Combo);

	UHorizontalBox* Row = Tree->ConstructWidget<UHorizontalBox>();
	UTextBlock* BrowseText = nullptr;
	UButton* Browse = Button(Tree, OKReaderT(TEXT("reader.video.browse")), &BrowseText);
	Say(BrowseText, TEXT("reader.video.browse"));
	Tip(Browse, TEXT("reader.video.browse_tip"));
	Browse->OnClicked.AddDynamic(this, &UOKVideoMotionPanel::OnBrowse);
	Row->AddChildToHorizontalBox(Browse)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	UTextBlock* DeleteText = nullptr;
	UButton* Delete = Button(Tree, OKReaderT(TEXT("reader.video.delete")), &DeleteText);
	DeleteLabelId = TEXT("reader.video.delete");
	DeleteLabel = DeleteText;
	Tip(Delete, TEXT("reader.video.delete_tip"));
	Delete->OnClicked.AddDynamic(this, &UOKVideoMotionPanel::OnDelete);
	Row->AddChildToHorizontalBox(Delete)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	Column->AddChild(Row);

	PathBox = SaidField(Tree, Column, TEXT("reader.video.file_title"), FString(), TEXT("reader.video.file_hint"), TEXT("reader.video.file_help"));
	NameBox = SaidField(Tree, Column, TEXT("reader.video.name_title"), FString(), TEXT("reader.video.name_hint"), TEXT("reader.video.name_help"));
	StaticCamera = Tree->ConstructWidget<UCheckBox>();
	StaticCamera->SetIsChecked(true);
	StaticCamera->SetContent(Say(Label(Tree, OKReaderT(TEXT("reader.video.static_camera")), 13), TEXT("reader.video.static_camera")));
	Tip(StaticCamera, TEXT("reader.video.static_camera_tip"));
	Column->AddChild(StaticCamera);
	UseFlowHMR = Tree->ConstructWidget<UCheckBox>();
	UseFlowHMR->SetIsChecked(false);
	UseFlowHMR->SetContent(Say(Label(Tree, OKReaderT(TEXT("reader.video.flowhmr")), 13), TEXT("reader.video.flowhmr")));
	Tip(UseFlowHMR, TEXT("reader.video.flowhmr_tip"));
	Column->AddChild(UseFlowHMR);
	PairVideo = Tree->ConstructWidget<UCheckBox>();
	PairVideo->SetIsChecked(false);
	PairVideo->SetContent(Say(Label(Tree, OKReaderT(TEXT("reader.video.pair_video")), 13), TEXT("reader.video.pair_video")));
	Tip(PairVideo, TEXT("reader.video.pair_video_tip"));
	Column->AddChild(PairVideo);
	MaleLeft = Tree->ConstructWidget<UCheckBox>();
	MaleLeft->SetIsChecked(true);
	MaleLeft->SetContent(Say(Label(Tree, OKReaderT(TEXT("reader.video.male_left")), 13), TEXT("reader.video.male_left")));
	Tip(MaleLeft, TEXT("reader.video.male_left_tip"));
	Column->AddChild(MaleLeft);
	// 進階參數: folded away until opened (the open state is the panel's own setting, not the save).
	UTextBlock* AdvancedText = nullptr;
	UButton* AdvancedToggle = Button(Tree, FString(), &AdvancedText);
	AdvancedLabel = AdvancedText;
	AdvancedLabel->SetColorAndOpacity(FSlateColor(PanelStyle::Note));
	Tip(AdvancedToggle, TEXT("reader.video.advanced_tip"));
	AdvancedToggle->OnClicked.AddDynamic(this, &UOKVideoMotionPanel::OnToggleAdvanced);
	Column->AddChild(AdvancedToggle);
	AdvancedBox = Tree->ConstructWidget<UVerticalBox>();
	Column->AddChild(AdvancedBox);
	UPanelWidget* Advanced = AdvancedBox;
	ArmReachBox = SaidField(Tree, Advanced, TEXT("reader.video.arm_title"), TEXT("1.0"), nullptr, TEXT("reader.video.arm_help"), TEXT("1.0"));
	CollarBox = SaidField(Tree, Advanced, TEXT("reader.video.collar_title"), TEXT("0.5"), nullptr, TEXT("reader.video.collar_help"), TEXT("0.5"));
	SmoothBox = SaidField(Tree, Advanced, TEXT("reader.video.smooth_title"), TEXT("1.0"), nullptr, TEXT("reader.video.smooth_help"), TEXT("1.0"));
	FocalBox = SaidField(Tree, Advanced, TEXT("reader.video.focal_title"), FString(), TEXT("reader.video.focal_hint"), TEXT("reader.video.focal_help"));

	UTextBlock* StartText = nullptr;
	UButton* Start = Button(Tree, OKReaderT(TEXT("reader.video.start")), &StartText);
	StartLabelId = TEXT("reader.video.start");
	StartLabel = StartText;
	Tip(Start, TEXT("reader.video.start_tip"));
	Start->OnClicked.AddDynamic(this, &UOKVideoMotionPanel::OnStart);
	Column->AddChild(Start);
	Status = Label(Tree, FString(), 13, PanelStyle::Note);
	Column->AddChild(Status);
	bool bOpen = false;
	GConfig->GetBool(TEXT("OKVideoMotionPanel"), TEXT("AdvancedOpen"), bOpen, GGameUserSettingsIni);
	SetAdvancedOpen(bOpen);
	Refresh();
	const FString Exe = ImporterExe();
	// Two different cases: no ok-video.exe is a broken install; no weights is what every package is (SMPL-X and GVHMR
	// cannot be redistributed), so it says what to bring instead of looking like a bug.
	if (Exe.IsEmpty()) SetStatusId(TEXT("reader.video.no_exe"), true);
	else if (OKVideoWeights(Exe).IsEmpty()) SetStatusId(TEXT("reader.video.no_weights"), true);
	else SetStatusId(TEXT("reader.video.pick_then_start"));
}

TArray<UOKVideoMotionPanel::FPair> UOKVideoMotionPanel::ReadPairs(TArray<FString>* Problems)
{
	TArray<FPair> Out;
	const FString Dir = FOkSession::VideoMotionDirectory();
	TArray<FString> Files;
	IFileManager::Get().FindFiles(Files, *(Dir / TEXT("*.json")), true, false);
	Files.Sort();
	for (const FString& File : Files)
	{
		if (!File.EndsWith(TEXT(".pair.json"))) continue;
		FString Json;
		TSharedPtr<FJsonObject> Info;
		if (!FFileHelper::LoadFileToString(Json, *(Dir / File))) { if (Problems) Problems->Add(File + TEXT(": cannot read")); continue; }
		if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json), Info) || !Info.IsValid()) { if (Problems) Problems->Add(File + TEXT(": invalid JSON")); continue; }
		FPair Pair;
		Info->TryGetStringField(TEXT("name"), Pair.Name);
		Info->TryGetStringField(TEXT("female"), Pair.Female);
		Info->TryGetStringField(TEXT("male"), Pair.Male);
		Info->TryGetStringField(TEXT("work"), Pair.Work);
		if (Pair.Name.IsEmpty() || Pair.Female.IsEmpty() || Pair.Male.IsEmpty()) { if (Problems) Problems->Add(File + TEXT(": missing name/female/male")); continue; }
		Out.Add(Pair);
	}
	UE_LOG(LogTemp, Display, TEXT("OK video motion pairs=%d dir=%s"), Out.Num(), *Dir);
	return Out;
}

void UOKVideoMotionPanel::Refresh(const FString& Select)
{
	if (!Combo) return;
	TGuardValue<bool> Guard(bRefreshing, true);
	OptionKeys.Reset();
	Pairs.Reset();
	Combo->ClearOptions();
	Combo->AddOption(OKReaderT(PlaceholderId));
	// Pair motions (<name>.pair.json) are one entry; their two clips are not listed alone.
	TSet<FString> Members;
	TArray<FString> Problems;
	for (const FPair& Pair : ReadPairs(&Problems))
	{
		const FString Option = OKReaderMsg(TEXT("reader.video.pair_prefix"), OKReaderArgs(TEXT("name"), Pair.Name));
		OptionKeys.Add(Option, TEXT("pair:|") + Pair.Name);
		Pairs.Add(Pair.Name, Pair);
		Members.Add(Pair.Female);
		Members.Add(Pair.Male);
		Combo->AddOption(Option);
	}
	for (const FString& Problem : Problems) UE_LOG(LogTemp, Warning, TEXT("OK video motion pair skipped: %s"), *Problem);
	for (const FString& Key : FOkSession::VideoClipNames())
	{
		const FString Name = Key.Mid(7);
		if (Members.Contains(Name)) continue;
		OptionKeys.Add(Name, Key);
		Combo->AddOption(Name);
	}
	int32 Index = Select.IsEmpty() ? INDEX_NONE : Combo->FindOptionIndex(Select);
	if (Index < 0 && !Select.IsEmpty()) Index = Combo->FindOptionIndex(TEXT("【雙人】") + Select);	// OK_IDENTITY: the prefix a pair motion's own name carries
	Combo->SetSelectedIndex(Index > 0 ? Index : 0);
}

bool UOKVideoMotionPanel::SelectItem(const FString& Item)
{
	if (!Combo || !OptionKeys.Contains(Item)) return false;
	{
		TGuardValue<bool> Guard(bRefreshing, true);
		Combo->SetSelectedOption(Item);
	}
	OnSelected(Item, ESelectInfo::OnMouseClick);
	return true;
}

FString UOKVideoMotionPanel::StatusText() const
{
	return Status ? Status->GetText().ToString() : FString();
}

FString UOKVideoMotionPanel::SelectedKey() const
{
	return Combo ? OptionKeys.FindRef(Combo->GetSelectedOption()) : FString();
}

UTextBlock* UOKVideoMotionPanel::Say(UTextBlock* Which, const TCHAR* Id)
{
	if (Which) Texts.Add(TPair<FString, TWeakObjectPtr<UWidget>>(Id, Which));
	return Which;
}

void UOKVideoMotionPanel::Tip(UWidget* Which, const TCHAR* Id)
{
	if (!Which) return;
	Which->SetToolTipText(FText::FromString(OKReaderT(Id)));
	Tips.Add(TPair<FString, TWeakObjectPtr<UWidget>>(Id, Which));
}

// Field() with the three words given as ids: the title block, the hint and the help are all remembered.
// Hint is the literal hint for the boxes whose hint is a number (the suggested value), not a sentence.
UEditableTextBox* UOKVideoMotionPanel::SaidField(UWidgetTree* Tree, UPanelWidget* Column, const TCHAR* TitleId,
	const FString& Default, const TCHAR* HintId, const TCHAR* HelpId, const TCHAR* Hint)
{
	UTextBlock* Title = nullptr;
	UEditableTextBox* Box = Field(Tree, Column, OKReaderT(TitleId), Default,
		HintId ? OKReaderT(HintId) : FString(Hint ? Hint : TEXT("")), OKReaderT(HelpId), &Title);
	Say(Title, TitleId);
	if (HintId) Hints.Add(TPair<FString, TWeakObjectPtr<UWidget>>(HintId, Box));
	Tips.Add(TPair<FString, TWeakObjectPtr<UWidget>>(HelpId, Box));
	return Box;
}

void UOKVideoMotionPanel::SetStatusId(const TCHAR* Id, bool bError)
{
	SetStatus(OKReaderT(Id), bError);
	StatusId = Id;
	bStatusError = bError;
}

void UOKVideoMotionPanel::RefreshLabels()
{
	for (const TPair<FString, TWeakObjectPtr<UWidget>>& Each : Texts)
		if (UTextBlock* Text = Cast<UTextBlock>(Each.Value.Get())) Text->SetText(FText::FromString(OKReaderT(*Each.Key)));
	for (const TPair<FString, TWeakObjectPtr<UWidget>>& Each : Tips)
		if (UWidget* Which = Each.Value.Get()) Which->SetToolTipText(FText::FromString(OKReaderT(*Each.Key)));
	for (const TPair<FString, TWeakObjectPtr<UWidget>>& Each : Hints)
		if (UEditableTextBox* Box = Cast<UEditableTextBox>(Each.Value.Get())) Box->SetHintText(FText::FromString(OKReaderT(*Each.Key)));
	if (AdvancedLabel) AdvancedLabel->SetText(FText::FromString(OKReaderT(bAdvancedOpen ? TEXT("reader.video.advanced_open") : TEXT("reader.video.advanced_closed"))));
	if (DeleteLabel && !DeleteLabelId.IsEmpty()) DeleteLabel->SetText(FText::FromString(OKReaderT(*DeleteLabelId)));
	if (StartLabel && !StartLabelId.IsEmpty()) StartLabel->SetText(FText::FromString(OKReaderT(*StartLabelId)));
	// A copy: SetStatusId writes StatusId, so a pointer into that same string would be read after it was freed.
	if (!StatusId.IsEmpty()) { const FString Keep = StatusId; SetStatusId(*Keep, bStatusError); }
	// The list carries 【雙人】 on the pair entries, so it is built again with the row that was chosen kept.
	Refresh(Combo ? Combo->GetSelectedOption() : FString());
}

void UOKVideoMotionPanel::SetStatus(const FString& Text, bool bError)
{
	StatusId.Reset();
	if (!Status) return;
	Status->SetText(FText::FromString(Text));
	Status->SetColorAndOpacity(FSlateColor(bError ? PanelStyle::Error : PanelStyle::Note));
}

void UOKVideoMotionPanel::OnSelected(FString Item, ESelectInfo::Type Type)
{
	// UOKMotionComboBox commits clicks through SetSelectedOption (ESelectInfo::Direct),
	// so only this panel's own list rebuilds are ignored.
	if (bRefreshing || !Owner) return;
	const FString Key = OptionKeys.FindRef(Item);
	if (Key.IsEmpty()) return;
	DeleteArmedUntil = 0.;
	if (DeleteLabel) { DeleteLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.video.delete")))); DeleteLabelId = TEXT("reader.video.delete"); }
	if (Key.StartsWith(TEXT("pair:|")))
	{
		if (const FPair* Pair = Pairs.Find(Key.Mid(6)); Pair && PlayOverride)
			PlayOverride(TEXT("video:|") + Pair->Female, TEXT("video:|") + Pair->Male, Pair->Name);
		else if (Pair)
			SetStatus(Owner->PlayVideoPair(TEXT("video:|") + Pair->Female, TEXT("video:|") + Pair->Male, Pair->Name));
		return;
	}
	if (PlayOverride) { PlayOverride(Key, FString(), Item); return; }
	if (!Owner->PlayVideoMotion(Key, Item)) SetStatus(OKReaderMsg(TEXT("reader.video.cannot_play"), OKReaderArgs(TEXT("name"), Item)), true);
}

void UOKVideoMotionPanel::OnBrowse()
{
#if PLATFORM_WINDOWS
	TCHAR File[4096] = {0};
	OPENFILENAMEW Dialog{};
	Dialog.lStructSize = sizeof(Dialog);
	if (GEngine && GEngine->GameViewport)
		if (TSharedPtr<SWindow> Window = GEngine->GameViewport->GetWindow())
			if (Window->GetNativeWindow().IsValid()) Dialog.hwndOwner = (HWND)Window->GetNativeWindow()->GetOSWindowHandle();
	// The filter is one string with NUL between its parts, so it is kept whole and handed over as it is.
	const FString Filter = OKReaderT(TEXT("reader.video.file_filter"));
	Dialog.lpstrFilter = *Filter;
	Dialog.lpstrFile = File;
	Dialog.nMaxFile = UE_ARRAY_COUNT(File);
	const FString DialogTitle = OKReaderT(TEXT("reader.video.pick_video_title"));
	Dialog.lpstrTitle = *DialogTitle;
	Dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
	if (!GetOpenFileNameW(&Dialog)) return;
	const FString Path(File);
	PathBox->SetText(FText::FromString(Path));
	NameBox->SetText(FText::FromString(FPaths::GetBaseFilename(Path)));
	SetStatusId(TEXT("reader.video.check_then_start"));
#else
	SetStatusId(TEXT("reader.video.paste_path"), true);
#endif
}

FString UOKVideoMotionPanel::ImporterExe()
{
	// Rust converter (Docs/VIDEO_MOTION_NATIVE_PLAN.md): no Python. The checkout's build, or a package's (above its stage).
	return OKFindTool(TEXT("ok-video"));
}

bool UOKVideoMotionPanel::StartImport(const FString& Path, const FString& Name, bool bStatic, bool bPair, bool bMaleLeft, const FString& Method)
{
	if (Proc.IsValid() || !PathBox || !NameBox) return false;
	if (!Method.IsEmpty() && !Method.Equals(TEXT("gvhmr"), ESearchCase::IgnoreCase) && !Method.Equals(TEXT("flowhmr"), ESearchCase::IgnoreCase))
	{ SetStatus(OKReaderMsg(TEXT("reader.video.bad_method"), OKReaderArgs(TEXT("method"), Method)), true); return false; }
	PathBox->SetText(FText::FromString(Path));
	NameBox->SetText(FText::FromString(Name));
	if (StaticCamera) StaticCamera->SetIsChecked(bStatic);
	if (UseFlowHMR && !Method.IsEmpty()) UseFlowHMR->SetIsChecked(Method.Equals(TEXT("flowhmr"), ESearchCase::IgnoreCase));
	if (PairVideo) PairVideo->SetIsChecked(bPair);
	if (MaleLeft) MaleLeft->SetIsChecked(bMaleLeft);
	OnStart();
	return Proc.IsValid();
}

void UOKVideoMotionPanel::OnStart()
{
	if (Proc.IsValid())
	{
		// Second press while running cancels.
		FPlatformProcess::TerminateProc(Proc, true);
		FinishImport();
		SetStatusId(TEXT("reader.video.cancelled"), true);
		return;
	}
	FString Path = PathBox->GetText().ToString().TrimStartAndEnd().TrimQuotes();
	if (!FPaths::FileExists(Path)) { SetStatusId(TEXT("reader.video.no_video_file"), true); return; }
	FString Name = NameBox->GetText().ToString().TrimStartAndEnd();
	if (Name.IsEmpty()) Name = FPaths::GetBaseFilename(Path);
	for (const TCHAR* Bad : {TEXT("\\"), TEXT("/"), TEXT(":"), TEXT("*"), TEXT("?"), TEXT("\""), TEXT("<"), TEXT(">"), TEXT("|"), TEXT("..")})
		if (Name.Contains(Bad)) { SetStatusId(TEXT("reader.video.bad_name"), true); return; }
	const FString Exe = ImporterExe();
	if (Exe.IsEmpty())
	{ SetStatusId(TEXT("reader.video.no_tool"), true); return; }
	{
		TArray<FString> Tried;
		if (OKVideoWeights(Exe, &Tried).IsEmpty())
		{ SetStatus(OKReaderMsg(TEXT("reader.video.no_weights_looked"), OKReaderArgs(TEXT("message"), OKReaderT(TEXT("reader.video.no_weights")), TEXT("paths"), FString::Join(Tried, TEXT("；")))), true); return; }
	}
	auto Number = [](UEditableTextBox* Box, float Default, float Lo, float Hi)
	{
		const FString Text = Box->GetText().ToString().TrimStartAndEnd();
		return Text.IsNumeric() ? FMath::Clamp(FCString::Atof(*Text), Lo, Hi) : Default;
	};
	FString Args = FString::Printf(TEXT("import \"%s\" --name \"%s\" --arm-reach %.3f --collar-scale %.3f --smooth %.3f"),
		*Path, *Name, Number(ArmReachBox, 1.f, 0.f, 1.f), Number(CollarBox, .5f, 0.f, 1.f), Number(SmoothBox, 1.f, 0.f, 2.5f));
	if (StaticCamera->IsChecked()) Args += TEXT(" -s");
	if (UseFlowHMR && UseFlowHMR->IsChecked())
	{
		if (PairVideo && PairVideo->IsChecked())
		{ SetStatusId(TEXT("reader.video.pair_gvhmr_only"), true); return; }
		Args += TEXT(" --method flowhmr");
	}
	const UKKGameRoot* Game = UKKGameRoot::Get();
	const FString Root = Game ? Game->Root : FString();
	if (PairVideo && PairVideo->IsChecked())
	{
		if (Root.IsEmpty() || !FPaths::DirectoryExists(Root / TEXT("UserData/chara/male")))
		{ SetStatusId(TEXT("reader.video.pair_needs_male"), true); return; }
		Args += FString::Printf(TEXT(" --pair --left %s"), MaleLeft->IsChecked() ? TEXT("male") : TEXT("female"));
	}
	// The game root also supplies a validation card when the bundled one has no portable snapshot.
	if (!Root.IsEmpty()) Args += FString::Printf(TEXT(" --game \"%s\""), *Root);
	const FString Focal = FocalBox->GetText().ToString().TrimStartAndEnd();
	if (Focal.IsNumeric() && FCString::Atoi(*Focal) > 0) Args += FString::Printf(TEXT(" --f_mm %d"), FCString::Atoi(*Focal));
	if (!FPlatformProcess::CreatePipe(ReadPipe, WritePipe))
	{ SetStatus(OKReaderMsg(TEXT("reader.video.no_pipe"), OKReaderArgs(TEXT("code"), int32(FPlatformMisc::GetLastError()))), true); return; }
	Proc = FPlatformProcess::CreateProc(*Exe, *Args, false, true, true, nullptr, 0, *FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()), WritePipe);
	if (!Proc.IsValid())
	{
		const uint32 Error = FPlatformMisc::GetLastError();
		FinishImport();
		SetStatus(OKReaderMsg(TEXT("reader.video.no_start"), OKReaderArgs(TEXT("code"), int32(Error), TEXT("command"), Exe)), true);
		return;
	}
	RunningName = Name;
	Pending.Reset();
	LastLine.Reset();
	ErrorLines.Reset();
	if (StartLabel) { StartLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.video.cancel")))); StartLabelId = TEXT("reader.video.cancel"); }
	SetStatus(OKReaderMsg(TEXT("reader.video.converting"), OKReaderArgs(TEXT("name"), Name)));
}

void UOKVideoMotionPanel::ParseOutput(bool bFinal)
{
	Pending += FPlatformProcess::ReadPipe(ReadPipe);
	// tqdm redraws with \r; treat it as a line break.
	Pending.ReplaceInline(TEXT("\r"), TEXT("\n"));
	TArray<FString> Lines;
	Pending.ParseIntoArray(Lines, TEXT("\n"), true);
	if (!bFinal && !Pending.EndsWith(TEXT("\n")) && Lines.Num() > 0) Pending = Lines.Pop(); else Pending.Reset();
	for (const FString& Line : Lines)
	{
		const FString Clean = Line.TrimStartAndEnd();
		// Importer protocol: [步驟]/[資訊]/[1/2]/[2/2] progress, [錯誤] causes
		// (API exception type and message, likely reason, log path), "round N"
		// repair loop. Library logs, warnings and tqdm bars are ignored.
		if (Clean.StartsWith(TEXT("[錯誤]"))) { ErrorLines.Add(Clean.Mid(4).TrimStart()); continue; }	// OK_IDENTITY: ok-video's own output
		const bool Stage = Clean.Len() > 4 && Clean[0] == TCHAR('[') && FChar::IsDigit(Clean[1]) && Clean[2] == TCHAR('/');  // [1/3]
		const bool Progress = Stage || Clean.StartsWith(TEXT("[步驟]")) || Clean.StartsWith(TEXT("[資訊]"))	// OK_IDENTITY: ok-video's own output
			|| Clean.StartsWith(TEXT("round ")) || Clean.StartsWith(TEXT("wrote ")) || Clean.StartsWith(TEXT("pair fit"));
		if (!Progress) continue;
		LastLine = Clean.Left(200);
		if (!bFinal) SetStatus(OKReaderMsg(TEXT("reader.video.converting_line"), OKReaderArgs(TEXT("name"), RunningName, TEXT("line"), LastLine)));
	}
}

void UOKVideoMotionPanel::SetAdvancedOpen(bool bOpen)
{
	bAdvancedOpen = bOpen;
	if (AdvancedBox) AdvancedBox->SetVisibility(bOpen ? ESlateVisibility::Visible : ESlateVisibility::Collapsed);
	if (AdvancedLabel) AdvancedLabel->SetText(FText::FromString(OKReaderT(bOpen ? TEXT("reader.video.advanced_open") : TEXT("reader.video.advanced_closed"))));
	GConfig->SetBool(TEXT("OKVideoMotionPanel"), TEXT("AdvancedOpen"), bOpen, GGameUserSettingsIni);
}

void UOKVideoMotionPanel::OnToggleAdvanced()
{
	SetAdvancedOpen(!bAdvancedOpen);
	GConfig->Flush(false, GGameUserSettingsIni);
}

void UOKVideoMotionPanel::Tick()
{
	// The text boxes' hint opacity, once per Slate widget (it is made again when the panel is shown again).
	const UEditableTextBox* Boxes[] = { PathBox, NameBox, ArmReachBox, CollarBox, SmoothBox, FocalBox };
	HintApplied.SetNum(UE_ARRAY_COUNT(Boxes));
	for (int32 I = 0; I < UE_ARRAY_COUNT(Boxes); ++I)
	{
		const TSharedPtr<SWidget> Slate = Boxes[I] ? Boxes[I]->GetCachedWidget() : nullptr;
		if (Slate.IsValid() && HintApplied[I].Pin() != Slate) { SetHintOpacity(Slate.ToSharedRef(), PanelStyle::HintOpacity); HintApplied[I] = Slate; }
	}
	if (!Proc.IsValid()) return;
	ParseOutput(false);
	if (FPlatformProcess::IsProcRunning(Proc)) return;
	int32 Code = -1;
	FPlatformProcess::GetProcReturnCode(Proc, &Code);
	ParseOutput(true);  // the causes are usually the last lines before exit
	const FString Name = RunningName;
	FinishImport();
	if (Code == 0 && (FPaths::FileExists(VideoMotionFile(Name, TEXT(".okanim"))) || FPaths::FileExists(VideoMotionFile(Name, TEXT(".pair.json")))))
	{
		Refresh(Name);
		SetStatus(OKReaderMsg(TEXT("reader.video.done"), OKReaderArgs(TEXT("name"), Name, TEXT("line"), LastLine)));
		if (PlayOverride)
		{
			if (const FPair* Pair = Pairs.Find(Name)) PlayOverride(TEXT("video:|") + Pair->Female, TEXT("video:|") + Pair->Male, Name);
			else PlayOverride(TEXT("video:|") + Name, FString(), Name);
		}
		else if (Owner)
		{
			if (const FPair* Pair = Pairs.Find(Name)) Owner->PlayVideoPair(TEXT("video:|") + Pair->Female, TEXT("video:|") + Pair->Male, Name);
			else Owner->PlayVideoMotion(TEXT("video:|") + Name, Name);
		}
		return;
	}
	const FString Detail = ErrorLines.IsEmpty()
		? OKReaderMsg(TEXT("reader.video.no_reason"), OKReaderArgs(TEXT("line"), LastLine))
		: FString::Join(ErrorLines, TEXT("\n"));
	SetStatus(OKReaderMsg(TEXT("reader.video.failed"), OKReaderArgs(TEXT("code"), Code, TEXT("name"), Name, TEXT("line"), Detail)), true);
}

void UOKVideoMotionPanel::FinishImport()
{
	if (Proc.IsValid()) FPlatformProcess::CloseProc(Proc);
	Proc.Reset();
	if (ReadPipe || WritePipe) FPlatformProcess::ClosePipe(ReadPipe, WritePipe);
	ReadPipe = WritePipe = nullptr;
	RunningName.Reset();
	if (StartLabel) { StartLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.video.start")))); StartLabelId = TEXT("reader.video.start"); }
}

void UOKVideoMotionPanel::OnDelete()
{
	const FString Key = SelectedKey();
	if (Key.IsEmpty()) { SetStatusId(TEXT("reader.video.pick_to_delete"), true); return; }
	const bool bPair = Key.StartsWith(TEXT("pair:|"));
	const FString Name = Key.Mid(bPair ? 6 : 7);
	const double Now = FPlatformTime::Seconds();
	if (Now > DeleteArmedUntil)
	{
		DeleteArmedUntil = Now + 4.;
		if (DeleteLabel) { DeleteLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.video.delete_again")))); DeleteLabelId = TEXT("reader.video.delete_again"); }
		SetStatus(OKReaderMsg(TEXT("reader.video.delete_confirm"), OKReaderArgs(TEXT("name"), Name)), true);
		return;
	}
	DeleteArmedUntil = 0.;
	if (DeleteLabel) { DeleteLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.video.delete")))); DeleteLabelId = TEXT("reader.video.delete"); }
	IFileManager& Files = IFileManager::Get();
	auto SafeDir = [](const FString& Dir) { return !Dir.IsEmpty() && !Dir.Contains(TEXT("..")) && !Dir.Contains(TEXT("/")) && !Dir.Contains(TEXT("\\")); };
	if (const FPair* Pair = bPair ? Pairs.Find(Name) : nullptr)
	{
		bool Ok = Files.Delete(*VideoMotionFile(Name, TEXT(".pair.json")), false, true, true);
		for (const FString& Clip : {Pair->Female, Pair->Male})
			for (const TCHAR* Extra : {TEXT(".okanim"), TEXT(".json"), TEXT(".validation.json")}) Files.Delete(*VideoMotionFile(Clip, Extra), false, true, true);
		if (SafeDir(Pair->Work)) Files.DeleteDirectory(*(FOkSession::VideoMotionDirectory() / TEXT("work") / Pair->Work), false, true);
		Refresh();
		SetStatus(OKReaderMsg(Ok ? TEXT("reader.video.deleted_pair") : TEXT("reader.video.delete_failed"), OKReaderArgs(TEXT("name"), Name)), !Ok);
		return;
	}
	// The importer records its ASCII working directory (GVHMR cannot use
	// non-ASCII paths) in <name>.json.
	FString Work = Name, Json;
	TSharedPtr<FJsonObject> Info;
	if (FFileHelper::LoadFileToString(Json, *VideoMotionFile(Name, TEXT(".json"))) &&
		FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json), Info) && Info.IsValid())
		Info->TryGetStringField(TEXT("work"), Work);
	bool Ok = Files.Delete(*VideoMotionFile(Name, TEXT(".okanim")), false, true, true);
	for (const TCHAR* Extra : {TEXT(".json"), TEXT(".validation.json")}) Files.Delete(*VideoMotionFile(Name, Extra), false, true, true);
	if (!Work.IsEmpty() && !Work.Contains(TEXT("..")) && !Work.Contains(TEXT("/")) && !Work.Contains(TEXT("\\")))
		Files.DeleteDirectory(*(FOkSession::VideoMotionDirectory() / TEXT("work") / Work), false, true);
	Refresh();
	SetStatus(OKReaderMsg(Ok ? TEXT("reader.video.deleted") : TEXT("reader.video.delete_failed"), OKReaderArgs(TEXT("name"), Name)), !Ok);
}

void UOKVideoMotionPanel::BeginDestroy()
{
	if (Proc.IsValid()) FPlatformProcess::TerminateProc(Proc, true);
	FinishImport();
	Super::BeginDestroy();
}
