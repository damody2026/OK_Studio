#include "OKCharacterController.h"
#include "OKReaderText.h"
#include "OKMotionComboBox.h"
#include "OKHGShading.h"
#include "OKShapeSlider.h"
#include "KKPreviewActor.h"
#include "Blueprint/WidgetTree.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/SizeBox.h"
#include "Components/Slider.h"
#include "Components/TextBlock.h"
#include "Components/VerticalBox.h"
#include "Components/VerticalBoxSlot.h"
#include "Misc/CommandLine.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/Parse.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Styling/CoreStyle.h"
#include "OKReaderScreen.h"
#include "OKStudioCatalog.h"

// 光影風格 in the card reader's right panel: the shown character's shadow ramp (the game's graphics-setting ramps and
// mods', live through _RampG), the camera key light's direction, its brightness and the ambient. Plain UMG controls held
// by the controller, so reader_call controls / control_set and ui_widgets / ui_set read and change them like a person.
// Kept in GameUserSettings (OpenKoikatsu.ReaderLighting) between runs.
namespace
{
	constexpr const TCHAR* LightingSection = TEXT("OpenKoikatsu.ReaderLighting");
	// the first ramp row: its word only, the row itself is LightingRampKeys[0] (an empty key)
	FString CardRampLabel(){return OKReaderT(TEXT("reader.light.card_shadow"));}

	// Key: what the ini keeps and what every comparison here uses. Was: the drawn name, so a language change
	// lost the saved preset. Was the Chinese word -- see OldName, which still reads an ini written back then.
	// No ambient control (removed 2026-11-27): the reader binds _ambientshadowG with alpha 0 on skin and 1 on every other
	// family, and the Koikatsu programs blend its rgb by that alpha (2·a·rgb, or 1-(1-a)(1-rgb)), so scaling the rgb
	// never reached a pixel (1c: ambient 0..4 left both test cards unchanged). Docs/ERROR_LOG.md 2026-11-27.
	struct FLightingPreset { const TCHAR* Key; const TCHAR* OldName; const TCHAR* LabelId; const TCHAR* Ramp; float Yaw, Pitch, Intensity, Shade; };
	// Ramp keys from Content/KKPreview/Ramps/ramps.json; "" keeps each material's card ramp.
	// OK_IDENTITY below: OldName is the value an older ini kept, never drawn (LabelId is the word).
	const FLightingPreset LightingPresets[] = {
		/* OK_IDENTITY */ { TEXT("default"), TEXT("原作預設"), TEXT("reader.light.p_default"), TEXT(""), 0.f, 0.f, 1.f, 1.f },
		/* OK_IDENTITY */ { TEXT("soft"), TEXT("柔和卡通"), TEXT("reader.light.p_soft"), TEXT("kk_0"), 0.f, 40.f, 0.95f, 0.6f },
		/* OK_IDENTITY */ { TEXT("contrast"), TEXT("強對比卡通"), TEXT("reader.light.p_contrast"), TEXT("kk_1"), 35.f, 30.f, 1.15f, 1.f },
		/* OK_IDENTITY */ { TEXT("side"), TEXT("側光"), TEXT("reader.light.p_side"), TEXT(""), 90.f, 20.f, 1.f, 1.f },
		/* OK_IDENTITY */ { TEXT("back"), TEXT("逆光"), TEXT("reader.light.p_back"), TEXT(""), 180.f, 25.f, 1.f, 1.f },
		/* OK_IDENTITY */ { TEXT("flat"), TEXT("無陰影（平光）"), TEXT("reader.light.p_flat"), TEXT("kk_6"), 0.f, 40.f, 1.f, 0.f },
	};
	constexpr const TCHAR* CustomPresetKey = TEXT("custom");
	// 畫面濾鏡 rows. The key is what the ini keeps; the word comes from the text table (READER_I18N.md).
	// "" is no filter -- and that is an identity LUT, not "write nothing" and not strength 0
	// (AKKPreviewActor::ApplyDisplayFilter says why). "custom" stands for whatever PNG the player picked.
	constexpr const TCHAR* FilterNoneKey = TEXT("");
	constexpr const TCHAR* FilterDefaultKey = TEXT("default");
	constexpr const TCHAR* FilterCustomKey = TEXT("custom");
	const TCHAR* const FilterLabelIds[] = { TEXT("reader.light.filter_none"), TEXT("reader.light.filter_default"), TEXT("reader.light.filter_custom") };
	// The 原作 Studio screen filters, appended after those three. Their key is studio:<no> -- the number the
	// scenes save -- and their drawn name is the catalogue's own Japanese name: identity, so it is not in the text
	// table (Docs/READER_I18N.md). The group word in front of it is, since UOKComboBoxString has no group headers.
	/** The row text: the group word from the table, then the name AS IT IS.
	 *  Composed here instead of as an ICU argument, and that is the whole point (measured 2026-12-08): an argument
	 *  whose key contains "name" is script-converted on purpose (ok-rules locale.rs:434 -> tr::script_name), for
	 *  cards named in one script shown on a UI in the other. The first version passed the filter name as {name}
	 *  and zh-TW drew 「原作濾鏡 · 晝」 for 昼 -- a name the original never had, and one a search for 昼 misses.
	 *  Identity does not go through the words layer. */
	FString StudioFilterRow(const FString& Name)
	{
		return OKReaderT(TEXT("reader.light.filter_studio_group")) + TEXT(" · ") + Name;
	}
	constexpr const TCHAR* CustomPresetOldName = TEXT("自訂");	// OK_IDENTITY: the older ini's value
	// The render style options, in ok.RenderStyle order (0 Koikatsu, 1 HG). Ids, not words: the combo is built
	// once, so RefreshLightingLabels() writes them again on a language change (Docs/READER_I18N.md). The row the
	// player picked is its index (OnLightingStyle reads GetSelectedIndex), never the word, so translating them
	// changes nothing but what is drawn.
	constexpr const TCHAR* RenderStyleLabelIds[] = { TEXT("reader.light.style_koikatsu"), TEXT("reader.light.style_hg") };

	/** zh-TW names of the ramps (the street's ui.toml, [ui.settings] ramp_<key>); the game's own name otherwise. */
	TMap<FString, FString> RampNames()
	{
		TMap<FString, FString> Names;
		TArray<FString> Lines;
		FFileHelper::LoadFileToStringArray(Lines, *(FPaths::ProjectContentDir() / TEXT("IndependentResources/StreetSocialData/Localization/zh-TW/ui.toml")));
		for (const FString& Line : Lines)
		{
			FString Key, Value;
			if (!Line.StartsWith(TEXT("ramp_")) || !Line.Split(TEXT("="), &Key, &Value)) continue;
			Value.TrimStartAndEndInline();
			Names.Add(Key.TrimStartAndEnd().Mid(5), Value.TrimQuotes());
		}
		return Names;
	}

	FString FormatLighting(const UOKCharacterController* G, const USlider* S)
	{
		const float V = S->GetValue();
		if (S == G->LightingYawSlider || S == G->LightingPitchSlider) return FString::Printf(TEXT("%.0f°"), V);
		return FString::Printf(TEXT("%.2f"), V);
	}
}

void UOKCharacterController::BuildLightingControls(UVerticalBox* Parent)
{
	auto Text = [&](const FString& S, int32 Size)
	{
		UTextBlock* T = WidgetTree->ConstructWidget<UTextBlock>();
		T->SetText(FText::FromString(S));
		T->SetFont(FCoreStyle::GetDefaultFontStyle("Regular", Size));
		T->SetColorAndOpacity(FSlateColor(FLinearColor::White));
		return T;
	};
	auto Labeled = [&](const FString& Label, UWidget* Control, UWidget* Value, const TCHAR* LabelId = nullptr)
	{
		UHorizontalBox* Row = WidgetTree->ConstructWidget<UHorizontalBox>();
		USizeBox* Box = WidgetTree->ConstructWidget<USizeBox>();
		// One line per row: a long label (主光水平角（0 鏡頭方向、正值往右）) wrapped into three lines; it is cut with
		// an ellipsis instead and shown whole as the tooltip. The text keeps the full label (MCP reads it).
		Box->SetWidthOverride(120.f);
		Box->SetMinDesiredHeight(36.f);
		UTextBlock* T = Text(Label, 15);
		T->SetTextOverflowPolicy(ETextOverflowPolicy::Ellipsis);
		T->SetClipping(EWidgetClipping::ClipToBounds);	// the ellipsis needs the text clipped to the box
		Box->SetClipping(EWidgetClipping::ClipToBounds);
		T->SetToolTipText(FText::FromString(Label));
		T->SetVisibility(ESlateVisibility::Visible);	// hit-testable, so its tooltip shows
		Box->SetContent(T);
		Row->AddChild(Box);
		UHorizontalBoxSlot* S = Row->AddChildToHorizontalBox(Control);
		S->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
		S->SetVerticalAlignment(VAlign_Center);
		if (Value)
		{
			USizeBox* ValueBox = WidgetTree->ConstructWidget<USizeBox>();
			ValueBox->SetWidthOverride(52.f);
			ValueBox->SetContent(Value);
			Row->AddChildToHorizontalBox(ValueBox)->SetVerticalAlignment(VAlign_Center);
		}
		Control->SetToolTipText(FText::FromString(Label));
		if (LabelId) LightingRowLabels.Add({ LabelId, T });
		Parent->AddChildToVerticalBox(Row)->SetPadding(FMargin(0.f, 1.f));
	};
	auto Slider = [&](const TCHAR* LabelId, const TCHAR* Name, float Min, float Max, float Step, float Value)
	{
		USlider* S = WidgetTree->ConstructWidget<USlider>(USlider::StaticClass(), Name);
		S->SetMinValue(Min);
		S->SetMaxValue(Max);
		S->SetStepSize(Step);
		S->SetValue(Value);
		S->SetSliderBarColor(FLinearColor(.95f, .8f, .45f));
		S->OnValueChanged.AddDynamic(this, &UOKCharacterController::OnLightingSlider);
		// The number after the slider can be typed into, in the shown format (40°, 1.00).
		UOKValueField* V = nullptr;
		UWidget* Field = UOKValueField::Make(WidgetTree, S, 14, 52.f, &V);
		V->Format = [this, S](float) { return FormatLighting(this, S); };
		Labeled(OKReaderT(LabelId), S, Field, LabelId);
		LightingValueLabels.Add({ S, V });
		return S;
	};
	// The title is the drawer's (OKGalleryWidget.cpp).

	auto Float = [&](const TCHAR* Key, float Default)
	{
		float V = Default;
		if (GConfig) GConfig->GetFloat(LightingSection, Key, V, GGameUserSettingsIni);
		return FMath::IsFinite(V) ? V : Default;
	};
	FString Preset = LightingPresets[0].Key, Ramp, Style = TEXT("koikatsu");
	if (GConfig)
	{
		GConfig->GetString(LightingSection, TEXT("Preset"), Preset, GGameUserSettingsIni);
		GConfig->GetString(LightingSection, TEXT("Ramp"), Ramp, GGameUserSettingsIni);
		GConfig->GetString(LightingSection, TEXT("Style"), Style, GGameUserSettingsIni);
	}
	// -OKRenderStyle=hg|koikatsu (2026-11-27): this reader only, never written back to GameUserSettings, so a run that
	// needs HG (reader_jump_check --style hg) does not hand HG to the next reader someone else opens in this checkout.
	FString CommandLineStyle;
	if (FParse::Value(FCommandLine::Get(), TEXT("-OKRenderStyle="), CommandLineStyle))
	{
		Style = CommandLineStyle.ToLower();
		bLightingStyleFromCommandLine = true;
		UE_LOG(LogTemp, Display, TEXT("OK reader render style=%s from the command line (not saved)"), *Style);
	}
	// Set before the first card is built: the cooked-parent root is chosen when her materials are made.
	OKSetRenderStyle(Style == TEXT("hg") ? 1 : 0);

	LightingStyleCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("LightingStyleCombo"));
	for (const TCHAR* Id : RenderStyleLabelIds) LightingStyleCombo->AddOption(OKReaderT(Id));
	LightingStyleCombo->SetSelectedIndex(OKRenderStyle() == 1 ? 1 : 0);
	LightingStyleCombo->OnSelectionChanged.AddDynamic(this, &UOKCharacterController::OnLightingStyle);
	Labeled(OKReaderT(TEXT("reader.light.style")), LightingStyleCombo, nullptr, TEXT("reader.light.style"));

	LightingPresetCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("LightingPresetCombo"));
	LightingPresetKeys.Reset();
	for (const FLightingPreset& P : LightingPresets) { LightingPresetKeys.Add(P.Key); LightingPresetCombo->AddOption(OKReaderT(P.LabelId)); }
	LightingPresetKeys.Add(CustomPresetKey);
	LightingPresetCombo->AddOption(OKReaderT(TEXT("reader.light.p_custom")));
	LightingPresetCombo->SetSelectedIndex(FMath::Max(0, LightingPresetKeys.IndexOfByKey(LightingPresetKey(Preset))));
	LightingPresetCombo->OnSelectionChanged.AddDynamic(this, &UOKCharacterController::OnLightingPreset);
	Labeled(OKReaderT(TEXT("reader.light.preset")), LightingPresetCombo, nullptr, TEXT("reader.light.preset"));

	LightingRampCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("LightingRampCombo"));
	LightingRampKeys.Reset();
	LightingRampCombo->AddOption(CardRampLabel());
	LightingRampKeys.Add(FString());
	const TMap<FString, FString> Names = RampNames();
	for (const FOKRenderRamp& R : OKRenderRamps())
	{
		FString Label = Names.FindRef(R.Key);
		if (Label.IsEmpty()) Label = R.Name.IsEmpty() ? R.Key : R.Name;
		while (LightingRampCombo->FindOptionIndex(Label) >= 0) Label += TEXT(" ");	// options are matched by text
		LightingRampCombo->AddOption(Label);
		LightingRampKeys.Add(R.Key);
	}
	const int32 RampIndex = FMath::Max(0, LightingRampKeys.IndexOfByKey(Ramp));
	LightingRampCombo->SetSelectedIndex(RampIndex);
	LightingRampCombo->OnSelectionChanged.AddDynamic(this, &UOKCharacterController::OnLightingRamp);
	Labeled(OKReaderT(TEXT("reader.light.ramp_style")), LightingRampCombo, nullptr, TEXT("reader.light.ramp_style"));

	// 畫面濾鏡: the colour LUT the reader's own post processes use. The ini keeps a key, not the word; a key that
	// is neither "" nor "default" is the custom PNG's path, and the row shown for it is 自訂.
	// No Filter key yet means an ini written before this row existed: it has to land on 原作預設, which is what
	// the reader applied unconditionally until now. Starting at 無 would quietly change the default picture --
	// A.0 says 預設值不動, and the first run of this row did exactly that (caught by reading the control back).
	FString Filter = FilterDefaultKey;
	if (GConfig) GConfig->GetString(LightingSection, TEXT("Filter"), Filter, GGameUserSettingsIni);
	LightingFilterCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("LightingFilterCombo"));
	LightingFilterKeys.Reset();
	for (const TCHAR* Id : FilterLabelIds) LightingFilterCombo->AddOption(OKReaderT(Id));
	LightingFilterKeys.Append({ FString(FilterNoneKey), FString(FilterDefaultKey), FString(FilterCustomKey) });
	for (const FOKStudioFilter& F : FOKStudioCatalog::Get().Filters)
	{
		FString Row = StudioFilterRow(F.Name);
		while (LightingFilterCombo->FindOptionIndex(Row) >= 0) Row += TEXT(" ");	// options are matched by text
		LightingFilterCombo->AddOption(Row);
		LightingFilterKeys.Add(FString(UOKCharacterController::StudioFilterKeyPrefix) + FString::FromInt(F.No));
	}
	// A key the ini holds but this build cannot honour (a filter renamed or gone from the library, a custom PNG
	// deleted or the wrong size, or a hand-edited line) falls back to 原作預設 -- NOT to 無, which would quietly
	// turn the grading off and read as "we never did this" -- and says which one it dropped. Silently landing on
	// a different row is the same trap as the default value this row started with.
	FString Dropped;
	if (const int32 No = StudioFilterNoForKey(Filter); No != INDEX_NONE)
	{
		if (!FOKStudioCatalog::Get().FindFilter(No)) { Dropped = Filter; Filter = FilterDefaultKey; }
	}
	else if (Filter != FilterNoneKey && Filter != FilterDefaultKey)
	{
		int32 W = 0, H = 0;
		const FString Problem = AKKPreviewActor::DisplayFilterLutProblem(Filter, W, H);
		if (Problem == TEXT("missing")) { Dropped = Filter; Filter = FilterDefaultKey; }
		else if (Problem == TEXT("size"))
		{
			LightingFilterDroppedSize = FIntPoint(W, H);
			Dropped = Filter;
			Filter = FilterDefaultKey;
		}
	}
	LightingFilterDropped = Dropped;
	LightingFilterCustomPath = (Filter != FilterNoneKey && Filter != FilterDefaultKey && StudioFilterNoForKey(Filter) == INDEX_NONE) ? Filter : FString();
	const int32 FilterRow = FMath::Max(0, LightingFilterKeys.IndexOfByKey(LightingFilterCustomPath.IsEmpty() ? Filter : FString(FilterCustomKey)));
	LightingFilterCombo->SetSelectedIndex(FilterRow);
	LightingFilterRowKey = LightingFilterKeys[FilterRow];
	LightingFilterCombo->OnSelectionChanged.AddDynamic(this, &UOKCharacterController::OnLightingFilter);
	Labeled(OKReaderT(TEXT("reader.light.filter")), LightingFilterCombo, nullptr, TEXT("reader.light.filter"));
	// What it does NOT reach is product-visible, so it is a sentence on screen, not only a comment
	// (measured 2026-12-08: the crowd, street and Studio scenes write their own grading).
	LightingFilterCombo->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.light.filter_tip"))));
	LightingFilterIntensitySlider = Slider(TEXT("reader.light.filter_intensity"), TEXT("LightingFilterIntensity"), 0.f, 1.f, 0.01f, Float(TEXT("FilterIntensity"), 1.f));
	// Empty unless a key was dropped: a line the player can read, not only a log line they never see.
	LightingFilterStatus = WidgetTree->ConstructWidget<UTextBlock>();
	LightingFilterStatus->SetAutoWrapText(true);
	LightingFilterStatus->SetFont(FCoreStyle::GetDefaultFontStyle("Regular", 14));
	Parent->AddChildToVerticalBox(LightingFilterStatus);
	RefreshLightingFilterStatus();

	// The named default adopts the current camera alignment even if its old angles were saved.
	const FLightingPreset& Default = LightingPresets[0];
	const bool bDefaultPreset = SelectedLightingPreset() == Default.Key;
	LightingYawSlider = Slider(TEXT("reader.light.yaw"), TEXT("LightingYaw"), -180.f, 180.f, 1.f,
		bDefaultPreset ? Default.Yaw : Float(TEXT("Yaw"), Default.Yaw));
	LightingPitchSlider = Slider(TEXT("reader.light.pitch"), TEXT("LightingPitch"), -30.f, 89.f, 1.f,
		bDefaultPreset ? Default.Pitch : Float(TEXT("Pitch"), Default.Pitch));
	LightingIntensitySlider = Slider(TEXT("reader.light.intensity"), TEXT("LightingIntensity"), 0.f, 2.f, 0.01f, Float(TEXT("Intensity"), 1.f));
	// Clothes etc. on a card shader (UTS2) shade with their own colours, which the ramp above never reaches.
	LightingShadeSlider = Slider(TEXT("reader.light.shade"), TEXT("LightingShade"), 0.f, 1.f, 0.01f, Float(TEXT("Shade"), 1.f));
	for (const auto& L : LightingValueLabels) L.Value->Refresh(true);
	Parent->AddChildToVerticalBox(WidgetTree->ConstructWidget<USizeBox>())->SetPadding(FMargin(0.f, 0.f, 0.f, 10.f));
}

// The row's key. An ini written before this change holds the Chinese name instead; it reads once, and the
// next SyncLightingWidgets writes the key back.
FString UOKCharacterController::LightingPresetKey(const FString& Saved)
{
	for (const FLightingPreset& P : LightingPresets) if (Saved == P.Key || Saved == P.OldName) return P.Key;
	if (Saved == CustomPresetKey || Saved == CustomPresetOldName) return CustomPresetKey;
	return LightingPresets[0].Key;
}
FString UOKCharacterController::SelectedLightingPreset() const
{
	const int32 Row = LightingPresetCombo ? LightingPresetCombo->GetSelectedIndex() : INDEX_NONE;
	return LightingPresetKeys.IsValidIndex(Row) ? LightingPresetKeys[Row] : FString();
}
void UOKCharacterController::SetLightingPresetQuietly(const FString& Key)
{
	const int32 Row = LightingPresetKeys.IndexOfByKey(Key);
	if (Row == INDEX_NONE || !LightingPresetCombo) return;
	auto Changed = LightingPresetCombo->OnSelectionChanged;
	LightingPresetCombo->OnSelectionChanged.Clear();
	LightingPresetCombo->SetSelectedIndex(Row);
	LightingPresetCombo->OnSelectionChanged = Changed;
}
// 設定 › 介面 › 語言: the preset drop-down is built once, so its words are written again here.
void UOKCharacterController::RefreshLightingLabels()
{
	for (const auto& Row : LightingRowLabels)
		if (Row.Value)
		{
			const FString Word = OKReaderT(*Row.Key);
			Row.Value->SetText(FText::FromString(Word));
			Row.Value->SetToolTipText(FText::FromString(Word));
		}
	if (LightingStyleCombo && LightingStyleCombo->GetOptionCount() > 0)
	{
		// Keep the row the player is on: it is the style's index, not its name (OKRenderStyle's own order).
		const int32 Style = FMath::Max(LightingStyleCombo->GetSelectedIndex(), 0);
		auto StyleChanged = LightingStyleCombo->OnSelectionChanged;
		LightingStyleCombo->OnSelectionChanged.Clear();
		LightingStyleCombo->ClearOptions();
		for (const TCHAR* Id : RenderStyleLabelIds) LightingStyleCombo->AddOption(OKReaderT(Id));
		LightingStyleCombo->SetSelectedIndex(Style);
		LightingStyleCombo->OnSelectionChanged = StyleChanged;
	}
	if (LightingFilterCombo && LightingFilterCombo->GetOptionCount() > 0)
	{
		const int32 Row = FMath::Max(LightingFilterCombo->GetSelectedIndex(), 0);
		auto FilterChanged = LightingFilterCombo->OnSelectionChanged;
		LightingFilterCombo->OnSelectionChanged.Clear();
		LightingFilterCombo->ClearOptions();
		for (const TCHAR* Id : FilterLabelIds) LightingFilterCombo->AddOption(OKReaderT(Id));
		// The Studio names themselves are identity and do not change with the language; the group word in front
		// of them comes from the table, so the rows are rebuilt too and the keys stay as they were.
		for (const FOKStudioFilter& F : FOKStudioCatalog::Get().Filters)
		{
			FString Studio = StudioFilterRow(F.Name);
			while (LightingFilterCombo->FindOptionIndex(Studio) >= 0) Studio += TEXT(" ");
			LightingFilterCombo->AddOption(Studio);
		}
		LightingFilterCombo->SetSelectedIndex(Row);
		LightingFilterCombo->OnSelectionChanged = FilterChanged;
		LightingFilterCombo->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.light.filter_tip"))));
		RefreshLightingFilterStatus();
	}
	if (!LightingPresetCombo || LightingPresetKeys.IsEmpty()) return;
	const int32 Row = FMath::Max(LightingPresetCombo->GetSelectedIndex(), 0);
	auto Changed = LightingPresetCombo->OnSelectionChanged;
	LightingPresetCombo->OnSelectionChanged.Clear();
	LightingPresetCombo->ClearOptions();
	for (const FLightingPreset& P : LightingPresets) LightingPresetCombo->AddOption(OKReaderT(P.LabelId));
	LightingPresetCombo->AddOption(OKReaderT(TEXT("reader.light.p_custom")));
	LightingPresetCombo->SetSelectedIndex(Row);
	LightingPresetCombo->OnSelectionChanged = Changed;
	if (LightingRampCombo && LightingRampCombo->GetOptionCount() > 0 && LightingRampCombo->GetOptionAtIndex(0) != CardRampLabel())
	{
		TArray<FString> Options;
		for (int32 I = 0; I < LightingRampCombo->GetOptionCount(); ++I) Options.Add(LightingRampCombo->GetOptionAtIndex(I));
		Options[0] = CardRampLabel();
		const int32 Ramp = FMath::Max(LightingRampCombo->GetSelectedIndex(), 0);
		auto RampChanged = LightingRampCombo->OnSelectionChanged;
		LightingRampCombo->OnSelectionChanged.Clear();
		LightingRampCombo->ClearOptions();
		for (const FString& Option : Options) LightingRampCombo->AddOption(Option);
		LightingRampCombo->SetSelectedIndex(Ramp);
		LightingRampCombo->OnSelectionChanged = RampChanged;
	}
}

int32 UOKCharacterController::StudioFilterNoForKey(const FString& Key)
{
	if (!Key.StartsWith(StudioFilterKeyPrefix)) return INDEX_NONE;
	const FString Digits = Key.RightChop(FCString::Strlen(StudioFilterKeyPrefix));
	// "studio:" with nothing after it, or with something that is not a number, is not a filter number: Atoi
	// would answer 0 and quietly mean 昼.
	if (Digits.IsEmpty() || !Digits.IsNumeric()) return INDEX_NONE;
	return FCString::Atoi(*Digits);
}

UTexture* UOKCharacterController::StudioFilterLutForKey(const FString& Key)
{
	const int32 No = StudioFilterNoForKey(Key);
	return No == INDEX_NONE ? nullptr : FOKStudioCatalog::Get().FilterLut(No);
}

// The dropped-key line. Empty is the normal state; when it is not empty the row on screen is 原作預設 and this
// says which key was dropped and why, in words from the table (the reason code comes from KKUnityBundle, which
// has no table of its own). reader_call reads it back as filter_status: that read, not a screenshot, is what the
// fallback is measured by -- a picture of 原作預設 and a picture of "it was always 原作預設" are the same picture.
void UOKCharacterController::RefreshLightingFilterStatus()
{
	if (!LightingFilterStatus) return;
	if (LightingFilterDropped.IsEmpty()) { LightingFilterStatus->SetText(FText::GetEmpty()); return; }
	const bool bSize = LightingFilterDroppedSize.X > 0 || LightingFilterDroppedSize.Y > 0;
	LightingFilterStatus->SetText(FText::FromString(bSize
		? OKReaderMsg(TEXT("reader.light.filter_bad_size"), OKReaderArgs(TEXT("which"), LightingFilterDropped,
			TEXT("width"), LightingFilterDroppedSize.X, TEXT("height"), LightingFilterDroppedSize.Y,
			TEXT("want_width"), AKKPreviewActor::DisplayFilterLutWidth, TEXT("want_height"), AKKPreviewActor::DisplayFilterLutHeight))
		: OKReaderMsg(TEXT("reader.light.filter_missing"), OKReaderArgs(TEXT("which"), LightingFilterDropped))));
}

void UOKCharacterController::SyncLightingWidgets()
{
	for (const auto& L : LightingValueLabels) if (L.Key && L.Value) L.Value->Refresh();
	if (!GConfig || !LightingPresetCombo) return;
	GConfig->SetString(LightingSection, TEXT("Preset"), *SelectedLightingPreset(), GGameUserSettingsIni);
	const int32 Ramp = LightingRampCombo ? LightingRampCombo->GetSelectedIndex() : 0;
	GConfig->SetString(LightingSection, TEXT("Ramp"), *(LightingRampKeys.IsValidIndex(Ramp) ? LightingRampKeys[Ramp] : FString()), GGameUserSettingsIni);
	GConfig->SetFloat(LightingSection, TEXT("Yaw"), LightingYawSlider->GetValue(), GGameUserSettingsIni);
	GConfig->SetFloat(LightingSection, TEXT("Pitch"), LightingPitchSlider->GetValue(), GGameUserSettingsIni);
	GConfig->SetFloat(LightingSection, TEXT("Intensity"), LightingIntensitySlider->GetValue(), GGameUserSettingsIni);
	if (!bLightingStyleFromCommandLine && !bLightingStyleFromUiSet)
		GConfig->SetString(LightingSection, TEXT("Style"), OKRenderStyle() == 1 ? TEXT("hg") : TEXT("koikatsu"), GGameUserSettingsIni);
	GConfig->SetFloat(LightingSection, TEXT("Shade"), LightingShadeSlider->GetValue(), GGameUserSettingsIni);
	// The filter's key, and the custom row's own PNG path as that key: nothing on screen, so a language change
	// cannot lose it (the same reason Preset keeps a key, see LightingPresetKey).
	GConfig->SetString(LightingSection, TEXT("Filter"), *SelectedLightingFilter(), GGameUserSettingsIni);
	if (LightingFilterIntensitySlider)
		GConfig->SetFloat(LightingSection, TEXT("FilterIntensity"), LightingFilterIntensitySlider->GetValue(), GGameUserSettingsIni);
	GConfig->Flush(false, GGameUserSettingsIni);
}

void UOKCharacterController::OnLightingPreset(FString Value, ESelectInfo::Type Type)
{
	const FString Chosen = SelectedLightingPreset();
	for (const FLightingPreset& P : LightingPresets)
	{
		if (Chosen != P.Key) continue;
		// Set the controls quietly (their own callbacks would call the look custom), then apply once.
		TGuardValue<bool> Guard(bApplyingLightingPreset, true);
		LightingRampCombo->SetSelectedIndex(FMath::Max(0, LightingRampKeys.IndexOfByKey(FString(P.Ramp))));
		LightingYawSlider->SetValue(P.Yaw);
		LightingPitchSlider->SetValue(P.Pitch);
		LightingIntensitySlider->SetValue(P.Intensity);
		LightingShadeSlider->SetValue(P.Shade);
		break;
	}
	ApplyLighting(true);
	SyncLightingWidgets();
}

void UOKCharacterController::OnLightingRamp(FString Value, ESelectInfo::Type Type)
{
	if (bApplyingLightingPreset) return;
	// Only a person's (or MCP's) pick makes the look custom.
	if (SelectedLightingPreset() != CustomPresetKey) SetLightingPresetQuietly(CustomPresetKey);
	ApplyLighting(true);
	SyncLightingWidgets();
}

void UOKCharacterController::OnLightingStyle(FString Value, ESelectInfo::Type Type)
{
	const int32 Style = LightingStyleCombo ? FMath::Max(0, LightingStyleCombo->GetSelectedIndex()) : 0;
	if (Style == OKRenderStyle()) return;
	OKSetRenderStyle(Style);
	SyncLightingWidgets();
	UE_LOG(LogTemp, Display, TEXT("OK reader render style=%s: reloading the shown card"), Style == 1 ? TEXT("hg") : TEXT("koikatsu"));
	// The cooked parents are picked when her materials are built (KKPreviewRuntimeMaterials.inl): build her again.
	if (IsValid(PreviewActor)) OnLoad3D();
}

void UOKCharacterController::OnLightingSlider(float Value)
{
	if (bApplyingLightingPreset) return;
	if (SelectedLightingPreset() != CustomPresetKey)
	{
		// A slider moved off its preset's value makes the look custom.
		const FString Chosen = SelectedLightingPreset();
		for (const FLightingPreset& P : LightingPresets)
			if (Chosen == P.Key &&
				(!FMath::IsNearlyEqual(LightingYawSlider->GetValue(), P.Yaw, .5f) || !FMath::IsNearlyEqual(LightingPitchSlider->GetValue(), P.Pitch, .5f) ||
				 !FMath::IsNearlyEqual(LightingIntensitySlider->GetValue(), P.Intensity, .005f) || !FMath::IsNearlyEqual(LightingShadeSlider->GetValue(), P.Shade, .005f)))
				SetLightingPresetQuietly(CustomPresetKey);
	}
	ApplyLighting(true);
	SyncLightingWidgets();
}

// The chosen row's key: "" / "default" / the custom PNG's own path. The path itself is the key for the 自訂
// row, so the ini needs no second field and reading it back needs no guess about which row it meant.
FString UOKCharacterController::SelectedLightingFilter() const
{
	const int32 Row = LightingFilterCombo ? LightingFilterCombo->GetSelectedIndex() : INDEX_NONE;
	if (!LightingFilterKeys.IsValidIndex(Row)) return FString();
	return LightingFilterKeys[Row] == FilterCustomKey ? LightingFilterCustomPath : LightingFilterKeys[Row];
}
// The PNG a key means. Empty for 無 -- and that is not "write nothing": ApplyDisplayFilter turns it into the
// neutral table, because a null or zero LUT leaves an earlier grade standing.
FString UOKCharacterController::LightingFilterPath(const FString& Key) const
{
	if (Key == FilterDefaultKey) return AKKPreviewActor::DefaultDisplayFilterPath();
	if (Key == FilterNoneKey) return FString();
	return Key;	// a custom PNG's absolute path
}

// What answers in the file dialog's place (empty: the dialog itself), for a test that must not wait for a person.
static TFunction<FString()> FilterFilePick;
static FAutoConsoleCommand LightingFilterPickCmd(TEXT("ok.LightingFilterPick"),
	TEXT("ok.LightingFilterPick dialog | cancel | <png>: what the card reader's filter row 自訂 PNG… is answered with instead of the file dialog"),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld*, FOutputDevice& Out)
	{
		const FString Answer = FString::Join(Args, TEXT(" "));
		if (Answer == TEXT("dialog")) FilterFilePick = nullptr;
		else if (!Answer.IsEmpty()) FilterFilePick = [Path = Answer == TEXT("cancel") ? FString() : Answer] { return Path; };
		Out.Logf(TEXT("OK lighting filter pick: %s"), FilterFilePick ? TEXT("answered by the test") : TEXT("the file dialog"));
	}));

void UOKCharacterController::OnLightingFilter(FString Value, ESelectInfo::Type Type)
{
	const int32 Row = LightingFilterCombo ? LightingFilterCombo->GetSelectedIndex() : INDEX_NONE;
	if (LightingFilterKeys.IsValidIndex(Row) && LightingFilterKeys[Row] == FilterCustomKey)
	{
		// Picking 自訂 with nothing chosen yet asks for the file; going back to it keeps the one from before,
		// so the dialog does not reopen every time the row is touched.
		if (LightingFilterCustomPath.IsEmpty())
		{
			const FString Chosen = FilterFilePick ? FilterFilePick() : UOKReaderScreen::PickFile(OKReaderT(TEXT("reader.light.filter_pick")), LightingFilterCustomPath);
			if (Chosen.IsEmpty())
			{
				// Cancelled: go back to the row that was on before, quietly (this callback must not re-enter). By key: the
				// next tick puts on whatever row is chosen here, so any other row changes her picture, and then the ini.
				auto Changed = LightingFilterCombo->OnSelectionChanged;
				LightingFilterCombo->OnSelectionChanged.Clear();
				LightingFilterCombo->SetSelectedIndex(FMath::Max(0, LightingFilterKeys.IndexOfByKey(LightingFilterRowKey)));
				LightingFilterCombo->OnSelectionChanged = Changed;
				return;
			}
			// Checked here, not after it is already graded with: a PNG of the wrong size is not an error the
			// engine reports -- a user LUT is sampled as 16 slices whatever its own size is, so a 1024x32 strip
			// would just come out as wrong colours.
			int32 W = 0, H = 0;
			const FString Problem = AKKPreviewActor::DisplayFilterLutProblem(Chosen, W, H);
			if (!Problem.IsEmpty())
			{
				LightingFilterDropped = Chosen;
				LightingFilterDroppedSize = Problem == TEXT("size") ? FIntPoint(W, H) : FIntPoint::ZeroValue;
				auto Changed = LightingFilterCombo->OnSelectionChanged;
				LightingFilterCombo->OnSelectionChanged.Clear();
				LightingFilterCombo->SetSelectedIndex(1);	// 原作預設, not 無
				LightingFilterCombo->OnSelectionChanged = Changed;
				LightingFilterRowKey = FilterDefaultKey;
				RefreshLightingFilterStatus();
				ApplyLighting(true);
				SyncLightingWidgets();
				return;
			}
			LightingFilterCustomPath = Chosen;
		}
	}
	if (LightingFilterKeys.IsValidIndex(Row)) LightingFilterRowKey = LightingFilterKeys[Row];
	// Picking any row the panel can honour clears the notice.
	LightingFilterDropped.Empty();
	LightingFilterDroppedSize = FIntPoint::ZeroValue;
	RefreshLightingFilterStatus();
	ApplyLighting(true);
	SyncLightingWidgets();
}

void UOKCharacterController::ApplyLighting(bool bForce)
{
	if (!IsValid(PreviewActor) || !LightingRampCombo) return;
	const bool bNewActor = LitActor != PreviewActor;
	const double Now = FPlatformTime::Seconds();
	// Materials of the same character are rebuilt by outfit changes and progressive loads: catch up a few times a second.
	if (!bForce && !bNewActor && Now - LightingAppliedAt < .25) return;
	LightingAppliedAt = Now;
	AKKPreviewActor* A = PreviewActor;
	A->KeyLightYaw = LightingYawSlider->GetValue();
	A->KeyLightPitch = LightingPitchSlider->GetValue();
	A->KeyLightIntensity = LightingIntensitySlider->GetValue();
	A->AmbientScale = 1.f;
	A->CardShaderShade = LightingShadeSlider ? LightingShadeSlider->GetValue() : 1.f;
	const int32 RampIndex = LightingRampCombo->GetSelectedIndex();
	const FString Key = LightingRampKeys.IsValidIndex(RampIndex) ? LightingRampKeys[RampIndex] : FString();
	OKSetRenderRampKey(Key);	// the shared ok.RenderRamp, as the street and the render studio keep it
	UTexture2D* Ramp = nullptr;
	if (!Key.IsEmpty())
	{
		FString Error;
		Ramp = OKLoadRenderRamp(Key, Error);
		if (!Ramp) UE_LOG(LogTemp, Warning, TEXT("OK reader lighting: ramp %s: %s"), *Key, *Error);
	}
	// The card's own ramp needs no write until a ramp was chosen on this character (SetDisplayRamp gives every
	// material it touches its own instance; ProductCardRamps remembers the card ramps it replaced).
	if (Ramp || A->ProductCardRamps.Num() > 0) A->SetDisplayRamp(Ramp);
	const int32 Scaled = A->ApplyLightingScales();
	A->UpdateCameraKeyLight();
	// The colour filter goes to every post process this reader owns, and SetDisplayFilter remembers the pair so
	// the next SetupStudioView does not write the default back over the player's choice.
	const FString FilterKey = SelectedLightingFilter();
	const float FilterStrength = LightingFilterIntensitySlider ? LightingFilterIntensitySlider->GetValue() : 1.f;
	// A Studio screen filter arrives as a texture, not a path: the library holds it as a 1024x32 Amplify Color
	// strip and FOKStudioCatalog converts it to the 256x16 UE wants. That converter is OKStudio's, and
	// KKUnityBundle cannot call it (OKStudio depends on it, not the other way round), so this panel -- the one
	// place that reaches both -- resolves and hands the result over. Not a second copy of the arithmetic.
	int32 Filtered = 0;
	if (StudioFilterNoForKey(FilterKey) != INDEX_NONE)
	{
		UTexture* Lut = StudioFilterLutForKey(FilterKey);
		if (!Lut) UE_LOG(LogTemp, Warning, TEXT("OK reader lighting: %s has no LUT in the library"), *FilterKey);
		Filtered = A->SetDisplayFilterTexture(Lut, FilterKey, FilterStrength);
	}
	else
	{
		Filtered = A->SetDisplayFilter(LightingFilterPath(FilterKey), FilterStrength);
	}
	if (bNewActor || bForce)
		UE_LOG(LogTemp, Display, TEXT("OK reader lighting style=%s preset=%s ramp=%s yaw=%.0f pitch=%.0f light=%.2f shade=%.2f scaled=%d filter=%s strength=%.2f posts=%d"),
			OKRenderStyle() == 1 ? TEXT("hg") : TEXT("koikatsu"), *LightingPresetCombo->GetSelectedOption(), Key.IsEmpty() ? TEXT("card") : *Key,
			A->KeyLightYaw, A->KeyLightPitch, A->KeyLightIntensity, A->CardShaderShade, Scaled,
			FilterKey.IsEmpty() ? TEXT("(none)") : *FilterKey, A->DisplayFilterIntensity, Filtered);
	LitActor = PreviewActor;
}
