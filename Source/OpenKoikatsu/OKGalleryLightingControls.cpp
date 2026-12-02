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
		/* OK_IDENTITY */ { TEXT("default"), TEXT("原作預設"), TEXT("reader.light.p_default"), TEXT(""), 0.f, 40.f, 1.f, 1.f },
		/* OK_IDENTITY */ { TEXT("soft"), TEXT("柔和卡通"), TEXT("reader.light.p_soft"), TEXT("kk_0"), 0.f, 40.f, 0.95f, 0.6f },
		/* OK_IDENTITY */ { TEXT("contrast"), TEXT("強對比卡通"), TEXT("reader.light.p_contrast"), TEXT("kk_1"), 35.f, 30.f, 1.15f, 1.f },
		/* OK_IDENTITY */ { TEXT("side"), TEXT("側光"), TEXT("reader.light.p_side"), TEXT(""), 90.f, 20.f, 1.f, 1.f },
		/* OK_IDENTITY */ { TEXT("back"), TEXT("逆光"), TEXT("reader.light.p_back"), TEXT(""), 180.f, 25.f, 1.f, 1.f },
		/* OK_IDENTITY */ { TEXT("flat"), TEXT("無陰影（平光）"), TEXT("reader.light.p_flat"), TEXT("kk_6"), 0.f, 40.f, 1.f, 0.f },
	};
	constexpr const TCHAR* CustomPresetKey = TEXT("custom");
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

	LightingYawSlider = Slider(TEXT("reader.light.yaw"), TEXT("LightingYaw"), -180.f, 180.f, 1.f, Float(TEXT("Yaw"), 0.f));
	LightingPitchSlider = Slider(TEXT("reader.light.pitch"), TEXT("LightingPitch"), -30.f, 89.f, 1.f, Float(TEXT("Pitch"), 40.f));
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
	if (!bLightingStyleFromCommandLine)
		GConfig->SetString(LightingSection, TEXT("Style"), OKRenderStyle() == 1 ? TEXT("hg") : TEXT("koikatsu"), GGameUserSettingsIni);
	GConfig->SetFloat(LightingSection, TEXT("Shade"), LightingShadeSlider->GetValue(), GGameUserSettingsIni);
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
	if (bNewActor || bForce)
		UE_LOG(LogTemp, Display, TEXT("OK reader lighting style=%s preset=%s ramp=%s yaw=%.0f pitch=%.0f light=%.2f shade=%.2f scaled=%d"),
			OKRenderStyle() == 1 ? TEXT("hg") : TEXT("koikatsu"), *LightingPresetCombo->GetSelectedOption(), Key.IsEmpty() ? TEXT("card") : *Key,
			A->KeyLightYaw, A->KeyLightPitch, A->KeyLightIntensity, A->CardShaderShade, Scaled);
	LitActor = PreviewActor;
}
