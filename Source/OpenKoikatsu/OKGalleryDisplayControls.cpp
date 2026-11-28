#include "OKGalleryWidget.h"
#include "OKReaderText.h"
#include "Blueprint/WidgetTree.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/VerticalBox.h"
#include "Components/TextBlock.h"
#include "Components/SpinBox.h"
#include "Components/SizeBox.h"
#include "Components/ScaleBox.h"
#include "Misc/ConfigCacheIni.h"

namespace { constexpr const TCHAR* DisplaySection=TEXT("OpenKoikatsu.EditorDisplay"); }

void UOKCharacterController::BuildEditorDisplayControls(UVerticalBox* Parent)
{
 GConfig->GetFloat(DisplaySection,TEXT("PanelWidth"),EditorPanelWidth,GGameUserSettingsIni);
 GConfig->GetFloat(DisplaySection,TEXT("PanelFontSize"),EditorFontSize,GGameUserSettingsIni);
 // Each row keeps its id so a language change can rewrite the label: these two are built once at
 // startup (RefreshDisplayLabels(), Docs/READER_I18N.md).
 auto Row=[&](const TCHAR* LabelId,const TCHAR* Name,float Minimum,float Maximum,float Value){
  UHorizontalBox* Box=WidgetTree->ConstructWidget<UHorizontalBox>();
  UTextBlock* Text=WidgetTree->ConstructWidget<UTextBlock>();
  Text->SetText(FText::FromString(OKReaderT(LabelId)));Text->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));
  DisplayRowLabels.Add(TPair<FString,TObjectPtr<UTextBlock>>(LabelId,Text));
  Box->AddChildToHorizontalBox(Text)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
  USpinBox* Input=WidgetTree->ConstructWidget<USpinBox>(USpinBox::StaticClass(),Name);
  Input->SetMinValue(Minimum);Input->SetMaxValue(Maximum);
  Input->SetMinSliderValue(Minimum);Input->SetMaxSliderValue(Maximum);Input->SetDelta(1.f);
  Input->SetMinFractionalDigits(0);Input->SetMaxFractionalDigits(0);Input->SetValue(Value);
  Input->SetMinDesiredWidth(100.f);Box->AddChild(Input);Parent->AddChild(Box);return Input;
 };
 EditorWidthInput=Row(TEXT("reader.display.editor_width"),TEXT("EditorPanelWidth"),320,960,EditorPanelWidth);
 EditorFontInput=Row(TEXT("reader.display.font_size"),TEXT("EditorFontSize"),6,24,EditorFontSize);
 EditorWidthInput->OnValueChanged.AddDynamic(this,&UOKCharacterController::OnEditorPanelWidthChanged);
 EditorFontInput->OnValueChanged.AddDynamic(this,&UOKCharacterController::OnEditorFontSizeChanged);
 EditorFontInput->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.display.font_tip"))));
}

void UOKCharacterController::RefreshDisplayLabels()
{
 for(const TPair<FString,TObjectPtr<UTextBlock>>& Row:DisplayRowLabels)
  if(Row.Value)Row.Value->SetText(FText::FromString(OKReaderT(*Row.Key)));
 if(EditorFontInput)EditorFontInput->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.display.font_tip"))));
}

void UOKCharacterController::ApplyEditorDisplaySettings()
{
 EditorFontSize=FMath::IsFinite(EditorFontSize)?FMath::Clamp(EditorFontSize,6.f,24.f):8.f;
 const float Scale=EditorFontSize/16.f;
 EditorPanelWidth=FMath::IsFinite(EditorPanelWidth)?FMath::Clamp(EditorPanelWidth,320.f*FMath::Max(1.f,Scale),960.f):360.f;
 if(ShapePanel)ShapePanel->SetWidthOverride(EditorPanelWidth);
 // Layout scaling also scales hit targets, wrapping, row heights and popup anchors.
 // The scroll box receives the inverse-scaled available height and remains scrollable.
 if(EditorContentScale)EditorContentScale->SetUserSpecifiedScale(Scale);
 if(MotionContentScale)MotionContentScale->SetUserSpecifiedScale(Scale);
 if(EditorWidthInput&&!FMath::IsNearlyEqual(EditorWidthInput->GetValue(),EditorPanelWidth))EditorWidthInput->SetValue(EditorPanelWidth);
 if(EditorFontInput&&!FMath::IsNearlyEqual(EditorFontInput->GetValue(),EditorFontSize))EditorFontInput->SetValue(EditorFontSize);
}

void UOKCharacterController::OnEditorPanelWidthChanged(float Value)
{
 EditorPanelWidth=Value;ApplyEditorDisplaySettings();
 bEditorDisplayDirty=true;EditorDisplayChangedAt=FPlatformTime::Seconds();
}

void UOKCharacterController::OnEditorFontSizeChanged(float Value)
{
 EditorFontSize=Value;ApplyEditorDisplaySettings();
 bEditorDisplayDirty=true;EditorDisplayChangedAt=FPlatformTime::Seconds();
}

void UOKCharacterController::SaveEditorDisplaySettings()
{
 GConfig->SetFloat(DisplaySection,TEXT("PanelWidth"),EditorPanelWidth,GGameUserSettingsIni);
 GConfig->SetFloat(DisplaySection,TEXT("PanelFontSize"),EditorFontSize,GGameUserSettingsIni);
 GConfig->Flush(false,GGameUserSettingsIni);bEditorDisplayDirty=false;
}
