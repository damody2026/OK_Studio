#include "OKGalleryWidget.h"
#include "OKReaderText.h"
#include "OKShapeSlider.h"
#include "OKStudioCharacterStyle.h"
#include "KKPreviewActor.h"
#include "Blueprint/WidgetTree.h"
#include "Components/Button.h"
#include "Components/ComboBoxString.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/SizeBox.h"
#include "Components/TextBlock.h"
#include "Components/EditableTextBox.h"
#include "Components/VerticalBox.h"
#include "Styling/CoreStyle.h"
#include "Dom/JsonObject.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

// The Studio's character style in the card reader: the shown character only, the card keeps its values.
namespace
{
	using T = FOKStudioStyleTuning;
	struct FStyleControl { const TCHAR* Key; const TCHAR* LabelId; float Min; float Max; float T::* Field; };
	const FStyleControl StyleControls[] = {
		{ TEXT("style"), TEXT("reader.style.style"), -1.f, 1.f, nullptr },
		{ TEXT("face_style"), TEXT("reader.style.face_style"), -1.f, 1.f, nullptr },
		{ TEXT("heads"), TEXT("reader.style.heads"), 7.f, 15.f, &T::Heads },
		{ TEXT("head_size"), TEXT("reader.style.head_size"), 0.8f, 1.5f, &T::HeadSize },
		{ TEXT("shoulders"), TEXT("reader.style.shoulders"), 0.7f, 2.f, &T::Shoulders },
		{ TEXT("upper"), TEXT("reader.style.upper"), 0.7f, 2.f, &T::Upper },
		{ TEXT("waist"), TEXT("reader.style.waist"), 0.6f, 2.f, &T::Waist },
		{ TEXT("hips"), TEXT("reader.style.hips"), 0.7f, 2.2f, &T::Hips },
		{ TEXT("upper_arm"), TEXT("reader.style.upper_arm"), 0.7f, 2.5f, &T::UpperArm },
		{ TEXT("forearm"), TEXT("reader.style.forearm"), 0.7f, 2.5f, &T::Forearm },
		{ TEXT("thigh"), TEXT("reader.style.thigh"), 0.7f, 2.5f, &T::Thigh },
		{ TEXT("calf"), TEXT("reader.style.calf"), 0.7f, 2.5f, &T::Calf },
		{ TEXT("arm_growth"), TEXT("reader.style.arm_growth"), 0.f, 1.2f, &T::ArmGrowth },
		{ TEXT("leg_length"), TEXT("reader.style.leg_length"), 0.7f, 1.3f, &T::LegLength },
		{ TEXT("bust"), TEXT("reader.style.bust"), 0.6f, 2.f, &T::Bust },
		{ TEXT("breast_scale"), TEXT("reader.style.breast_scale"), 1.f, 2.f, &T::BreastScale },
		{ TEXT("bust_height"), TEXT("reader.style.bust_height"), 1.f, 2.f, &T::BustHeight },
		{ TEXT("hem"), TEXT("reader.style.hem"), 0.6f, 1.5f, &T::Hem },
		{ TEXT("real_jaw"), TEXT("reader.style.real_jaw"), 0.f, 1.f, &T::RealJaw },
		{ TEXT("real_face"), TEXT("reader.style.real_face"), 0.f, 1.f, &T::RealFace },
		{ TEXT("real_eye"), TEXT("reader.style.real_eye"), 0.f, 1.f, &T::RealEye },
		{ TEXT("real_chin"), TEXT("reader.style.real_chin"), 0.f, 1.f, &T::RealChin },
		{ TEXT("chibi_chin"), TEXT("reader.style.chibi_chin"), 0.f, 1.f, &T::ChibiChin },
		{ TEXT("chibi_head"), TEXT("reader.style.chibi_head"), 0.5f, 1.2f, &T::ChibiHead },
		{ TEXT("chibi_jaw"), TEXT("reader.style.chibi_jaw"), 0.f, 0.6f, &T::ChibiJaw },
	};
	/** The sliders' numbers, kept between runs and readable from outside. */
	FString TuningFile()
	{
		return FPaths::ProjectSavedDir() / TEXT("OKStyleTuning.json");
	}

	void LoadTuning()
	{
		FString Text;
		TSharedPtr<FJsonObject> Json;
		if (!FFileHelper::LoadFileToString(Text, *TuningFile()) || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Json) || !Json) return;
		for (const FStyleControl& C : StyleControls)
		{
			double V;
			if (C.Field && Json->TryGetNumberField(C.Key, V)) OKStudioStyleTuning().*C.Field = float(V);
		}
	}

	void SaveTuning()
	{
		FString Text = TEXT("{\n");
		for (const FStyleControl& C : StyleControls)
			if (C.Field) Text += FString::Printf(TEXT("%s  \"%s\": %.2f"), Text.Len() > 2 ? TEXT(",\n") : TEXT(""), C.Key, OKStudioStyleTuning().*C.Field);
		FFileHelper::SaveStringToFile(Text + TEXT("\n}\n"), *TuningFile(), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	}

	const FStyleControl* FindControl(const FString& Key)
	{
		for (const FStyleControl& C : StyleControls) if (Key == C.Key) return &C;
		return nullptr;
	}
}

void UOKCharacterController::BuildStyleControls()
{
	// Second in the list: the bone categories run long.
	const FString Shown = SelectedBoneCategory();
	BoneCategoryKeys.Insert(TEXT("style"), FMath::Min(1, BoneCategoryKeys.Num()));
	BoneCategoryCombo->ClearOptions();
	for (const FString& Key : BoneCategoryKeys) BoneCategoryCombo->AddOption(BoneCategoryLabel(Key));
	SelectBoneCategory(Shown);
	LoadTuning();
	StyleBox = WidgetTree->ConstructWidget<UVerticalBox>();
	for (const FStyleControl& Def : StyleControls)
	{
		auto Row = WidgetTree->ConstructWidget<UHorizontalBox>();
		auto Box = WidgetTree->ConstructWidget<USizeBox>();
		Box->SetWidthOverride(128.f);
		Box->SetMinDesiredHeight(44.f);
		auto Label = WidgetTree->ConstructWidget<UTextBlock>();
		Label->SetFont(FCoreStyle::GetDefaultFontStyle("Regular", 16));
		Label->SetAutoWrapText(true);
		Label->SetWrapTextAt(128.f);
		Label->SetText(FText::FromString(OKReaderT(Def.LabelId)));
		Box->SetContent(Label);
		Row->AddChild(Box);
		auto Slider = WidgetTree->ConstructWidget<UOKShapeSlider>();
		Slider->Owner = this;
		Slider->StyleParameter = Def.Key;
		Slider->RowLabel = Label;
		Slider->RowLabelId = Def.LabelId;
		Slider->ModAxis = 7;	// the label shows the value as it is
		Slider->ModRow = Row;
		Slider->SetMinValue(Def.Min);
		Slider->SetMaxValue(Def.Max);
		Slider->SetStepSize(0.01f);
		Slider->SetValue(Def.Field ? OKStudioStyleTuning().*Def.Field : 0.f);
		Slider->SetSliderBarColor(FLinearColor(.95f, .7f, .35f));
		Slider->OnValueChanged.AddDynamic(Slider, &UOKShapeSlider::OnSliderMoved);
		auto RowSlot = Row->AddChildToHorizontalBox(Slider);
		RowSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
		RowSlot->SetVerticalAlignment(VAlign_Center);
		auto ValueBox = WidgetTree->ConstructWidget<USizeBox>();
		ValueBox->SetWidthOverride(56.f);
		ValueBox->SetContent(Slider->MakeValueField(WidgetTree, 16, 56.f));
		Row->AddChild(ValueBox);
		auto Reset = WidgetTree->ConstructWidget<UButton>();
		auto Text = WidgetTree->ConstructWidget<UTextBlock>();
		Text->SetFont(FCoreStyle::GetDefaultFontStyle("Regular", 14));
		Text->SetAutoWrapText(false);
		Text->SetText(FText::FromString(OKReaderT(TEXT("reader.ctl.reset"))));
		Reset->SetContent(Text);
		Reset->OnClicked.AddDynamic(Slider, &UOKShapeSlider::OnResetClicked);
		Row->AddChild(Reset);
		Slider->ResetLabel = Text;
		Slider->ResetLabelId = TEXT("reader.ctl.reset");
		StyleBox->AddChild(Row);
		StyleSliders.Add(Slider);
		Slider->RefreshValueLabel();
	}
	ShapeBox->AddChild(StyleBox);
	StyleBox->SetVisibility(ESlateVisibility::Collapsed);
	// The body's start moves the face too unless the face has its own.
	float Start = 0.f;
	if (FParse::Value(FCommandLine::Get(), TEXT("-CharacterStyle="), Start))
	{
		StyleSliders[0]->SetValue(Start);
		StyleSliders[1]->SetValue(Start);
		CharacterStyle = CharacterFaceStyle = Start;
	}
	if (FParse::Value(FCommandLine::Get(), TEXT("-CharacterFaceStyle="), Start))
	{
		StyleSliders[1]->SetValue(Start);
		CharacterFaceStyle = Start;
	}
}

void UOKCharacterController::OnStyleChanged(const FString& Parameter, float Value)
{
	const FStyleControl* Def = FindControl(Parameter);
	if (!Def || !FMath::IsFinite(Value)) return;
	Value = FMath::RoundToFloat(Value * 100.f) / 100.f;
	if (Def->Field)
	{
		OKStudioStyleTuning().*Def->Field = Value;
		++OKStudioStyleTuning().Revision;
		SaveTuning();
	}
	else (Parameter == TEXT("face_style") ? CharacterFaceStyle : CharacterStyle) = Value;
	ApplyCharacterStyle();
}

float UOKCharacterController::StyleDefault(const FString& Parameter) const
{
	const FStyleControl* Def = FindControl(Parameter);
	return Def && Def->Field ? FOKStudioStyleTuning().*Def->Field : 0.f;
}

void UOKCharacterController::OnStyleReset(UOKShapeSlider* Slider)
{
	const FStyleControl* Def = Slider ? FindControl(Slider->StyleParameter) : nullptr;
	if (Def) Slider->SetValue(Def->Field ? FOKStudioStyleTuning().*Def->Field : 0.f);
	if (Slider) Slider->OnSliderMoved(Slider->GetValue());
}

void UOKCharacterController::ApplyCharacterStyle()
{
	if (!IsValid(PreviewActor) || !bModelLayout) return;
	if (StyledActor != PreviewActor)
	{
		StyledActorLocation = PreviewActor->GetActorLocation();
		StyledScale = 1.f;
	}
	StyledActor = PreviewActor;
	TArray<float> Body = Selected.Body.ShapeValueBody, Face = Selected.Face.ShapeValueFace;
	OKStudioStyleSliders(CharacterStyle, CharacterFaceStyle, Body, Face);
	const float Scale = OKStudioStyleScale(CharacterStyle, Selected.Body.ShapeValueBody, Body);
	PreviewActor->Session.SetStyleBones(OKStudioStyleBones(CharacterStyle, Scale));
	PreviewActor->SetActorScale3D(FVector(Scale));
	const float Height = Selected.Body.ShapeValueBody.IsValidIndex(0) ? Selected.Body.ShapeValueBody[0] : 0.5f;
	PreviewActor->SetActorLocation(StyledActorLocation + FVector(0.f, 0.f, OKStudioStyleLift(CharacterStyle, Scale, Height)));
	PreviewActor->MarkShapeDirty(Face, Body);
	// The view keeps the character's framing as it grows.
	const float Growth = Scale / StyledScale;
	StyledScale = Scale;
	PreviewActor->OrbitFocus = StyledActorLocation + (PreviewActor->OrbitFocus - StyledActorLocation) * Growth;
	PreviewActor->OrbitDistance *= Growth;
	PreviewActor->ApplyOrbitCamera();
}

static FAutoConsoleCommand GalleryStyleCmd(TEXT("ok.GalleryStyle"), TEXT("ok.GalleryStyle <key> <value>: a slider of the card reader's 角色風格 (keys: style, face_style, heads, hips, ...)"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		if (Args.Num() < 2) return;
		for (TObjectIterator<UOKCharacterController> It; It; ++It)
			for (UOKShapeSlider* Slider : It->StyleSliders)
				if (Slider && Slider->StyleParameter == Args[0]) Slider->SetValue(FCString::Atof(*Args[1])), Slider->OnSliderMoved(Slider->GetValue());
	}));
