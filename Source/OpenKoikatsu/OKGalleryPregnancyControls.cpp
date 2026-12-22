#include "OKGalleryWidget.h"
#include "OKReaderText.h"
#include "ProfilingDebugging/CpuProfilerTrace.h"
#include "OKComboBox.h"
#include "OKShapeSlider.h"
#include "OKPregnancyPresets.h"
#include "KKPreviewActor.h"
#include "Blueprint/WidgetTree.h"
#include "Components/ComboBoxString.h"
#include "Components/CheckBox.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/VerticalBox.h"
#include "Components/TextBlock.h"
#include "Components/EditableTextBox.h"
#include "Components/SizeBox.h"
#include "Components/Button.h"
#include "Serialization/JsonSerializer.h"
#include "Styling/CoreStyle.h"
#include "OKReaderMods.h"

void UOKCharacterController::BuildPregnancyControls(){
 // The row is registered with its key, like every other bone category: SelectBoneCategory("belly")
 // (the 懷孕 page's bone_category) looks the row up by key, and RefreshBoneCategoryLabels builds the
 // whole list from the keys -- a row added by word alone was not found and was dropped on a language change.
 BoneCategoryKeys.Add(TEXT("belly"));BoneCategoryCombo->AddOption(BoneCategoryLabel(TEXT("belly")));PregnancyBox=WidgetTree->ConstructWidget<UVerticalBox>();
 PregnancyEnabled=WidgetTree->ConstructWidget<UCheckBox>();auto EnabledLabel=WidgetTree->ConstructWidget<UTextBlock>();EnabledLabel->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));EnabledLabel->SetAutoWrapText(true);PregnancyEnabledLabel=EnabledLabel;EnabledLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.preg.enable"))));
 PregnancyEnabled->SetContent(EnabledLabel);PregnancyEnabled->SetIsChecked(true);PregnancyEnabled->OnCheckStateChanged.AddDynamic(this,&UOKCharacterController::OnPregnancyEnabled);PregnancyBox->AddChild(PregnancyEnabled);
 PregnancyPreset=WidgetTree->ConstructWidget<UOKComboBoxString>();for(const auto& Preset:OKPregnancyPresets)PregnancyPreset->AddOption(OKReaderT(Preset.LabelId));
 PregnancyPreset->SetSelectedIndex(0);PregnancyPreset->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPregnancyPreset);PregnancyBox->AddChild(PregnancyPreset);
 struct FControl{const TCHAR* Key;const TCHAR* LabelId;float Min;float Max;};
 const FControl Controls[]={
 {TEXT("inflationSize"),TEXT("reader.preg.inflationSize"),0,40}, {TEXT("inflationMultiplier"),TEXT("reader.preg.inflationMultiplier"),-2,2},
 {TEXT("inflationRoundness"),TEXT("reader.preg.inflationRoundness"),-.75f,.75f}, {TEXT("inflationMoveY"),TEXT("reader.preg.inflationMoveY"),-.375f,.375f},
 {TEXT("inflationMoveZ"),TEXT("reader.preg.inflationMoveZ"),-.15f,.15f}, {TEXT("inflationStretchX"),TEXT("reader.preg.inflationStretchX"),-.6f,.6f},
 {TEXT("inflationStretchY"),TEXT("reader.preg.inflationStretchY"),-.6f,.6f}, {TEXT("inflationShiftY"),TEXT("reader.preg.inflationShiftY"),-.2f,.2f},
 {TEXT("inflationShiftZ"),TEXT("reader.preg.inflationShiftZ"),-.15f,.15f}, {TEXT("inflationTaperY"),TEXT("reader.preg.inflationTaperY"),-.075f,.075f},
 {TEXT("inflationTaperZ"),TEXT("reader.preg.inflationTaperZ"),-.075f,.075f}, {TEXT("inflationDrop"),TEXT("reader.preg.inflationDrop"),0,1},
 {TEXT("inflationClothOffset"),TEXT("reader.preg.inflationClothOffset"),-20,20}, {TEXT("inflationFatFold"),TEXT("reader.preg.inflationFatFold"),0,2},
 {TEXT("inflationFatFoldHeight"),TEXT("reader.preg.inflationFatFoldHeight"),-1,1}, {TEXT("inflationFatFoldGap"),TEXT("reader.preg.inflationFatFoldGap"),-1,1}};
 for(const auto& Def:Controls){
  auto Row=WidgetTree->ConstructWidget<UHorizontalBox>();auto Box=WidgetTree->ConstructWidget<USizeBox>();Box->SetWidthOverride(128.f);Box->SetMinDesiredHeight(44.f);
  auto Label=WidgetTree->ConstructWidget<UTextBlock>();Label->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));Label->SetAutoWrapText(true);Label->SetWrapTextAt(128.f);Label->SetText(FText::FromString(OKReaderT(Def.LabelId)));Box->SetContent(Label);Row->AddChild(Box);
  auto Slider=WidgetTree->ConstructWidget<UOKShapeSlider>();Slider->Owner=this;Slider->PregnancyParameter=Def.Key;Slider->ModRow=Row;
  Slider->RowLabel=Label;Slider->RowLabelId=Def.LabelId;
  Slider->SetMinValue(Def.Min);Slider->SetMaxValue(Def.Max);Slider->SetValue(0);Slider->SetSliderBarColor(FLinearColor(.35f,.85f,.9f));
  Slider->OnValueChanged.AddDynamic(Slider,&UOKShapeSlider::OnSliderMoved);auto RowSlot=Row->AddChildToHorizontalBox(Slider);RowSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));RowSlot->SetVerticalAlignment(VAlign_Center);
  auto ValueBox=WidgetTree->ConstructWidget<USizeBox>();ValueBox->SetWidthOverride(48.f);ValueBox->SetContent(Slider->MakeValueField(WidgetTree,16,48.f));Row->AddChild(ValueBox);
  auto Reset=WidgetTree->ConstructWidget<UButton>();auto Text=WidgetTree->ConstructWidget<UTextBlock>();Text->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));Text->SetAutoWrapText(false);Text->SetText(FText::FromString(OKReaderT(TEXT("reader.ctl.reset"))));Reset->SetContent(Text);Reset->OnClicked.AddDynamic(Slider,&UOKShapeSlider::OnResetClicked);Row->AddChild(Reset);
  Slider->ResetLabel=Text;Slider->ResetLabelId=TEXT("reader.ctl.reset");
  PregnancyBox->AddChild(Row);BoneSliders.Add(Slider);Slider->RefreshValueLabel();
 }
 ShapeBox->AddChild(PregnancyBox);PregnancyBox->SetVisibility(ESlateVisibility::Collapsed);
}
void UOKCharacterController::OnPregnancyChanged(const FString& Parameter,float Value){
 if(bSyncingBoneControls||InteractionWidget||InteractionScene||bEnterInteractionAfterLoad||!FMath::IsFinite(Value))return;
 TSharedPtr<FJsonObject> Mods;if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(EditorModsJson()),Mods))return;
 const TSharedPtr<FJsonObject>* Preg=nullptr;if(!Mods->TryGetObjectField(TEXT("pregnancy"),Preg))return;
 (*Preg)->SetNumberField(Parameter,Value);CommitEditorMods(Mods);
}
void UOKCharacterController::OnPregnancyEnabled(bool Value){
 if(bSyncingBoneControls||InteractionWidget||InteractionScene||bEnterInteractionAfterLoad)return;TSharedPtr<FJsonObject> Mods;
 if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(EditorModsJson()),Mods))return;
 Mods->GetObjectField(TEXT("pregnancy"))->SetBoolField(TEXT("GameplayEnabled"),Value);CommitEditorMods(Mods);
}
void UOKCharacterController::OnPregnancyPreset(FString Value,ESelectInfo::Type Type){
 if(bSyncingBoneControls||InteractionWidget||InteractionScene||bEnterInteractionAfterLoad)return;TSharedPtr<FJsonObject> Mods;
 if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(EditorModsJson()),Mods))return;
 // Either the word on the row or the preset's own name (the MCP and ok.* commands send the name).
 for(const auto& Preset:OKPregnancyPresets)if(Value==OKReaderT(Preset.LabelId)||Value==Preset.Name){TSharedPtr<FJsonObject> Preg;
  if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(FString(Preset.Json)),Preg)){Mods->SetObjectField(TEXT("pregnancy"),Preg);CommitEditorMods(Mods);SyncBoneSliders();}break;
 }
}
void UOKCharacterController::ApplyPendingEditorMods(){
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryEditorMods);
 if(!bEditorModsDirty||!PreviewActor||!bModelLayout)return;
 // These values belong to the SELECTED card; the character here is the one that was LOADED. When the selection has
 // moved on (the user clicked another card in the list), applying them would put new numbers on the old mesh with no
 // geometry rebuild -- which is what distorted the breast and broke its physics (the user, 2026-11-23). The dirty flag
 // stays as it is: loading that card applies everything from it.
 if(PreviewIndex!=INDEX_NONE&&SelectedIndex!=PreviewIndex)return;
 PreviewActor->Session.ApplyBodyPhysics(Selected.Body.BustSoftness,Selected.Body.BustWeight);
 bool GeometryChanged=false;
 if(!PreviewActor->Session.ApplyEditorMods(EditorModsJson(),OutfitIndex,&GeometryChanged))return;
 bEditorModsDirty=false;
 if(GeometryChanged){
  // Shape is baked once into GPU source data. Animation continues from the
  // same session and elapsed time, without CPU skinning on ordinary frames.
  const float Phase=PreviewActor->AnimPhase;const int32 Mode=PreviewActor->PoseMode;
  FString Error;if(!PreviewActor->RefreshEditorGeometry())PreviewActor->LoadSession(Error);PreviewActor->AnimPhase=Phase;PreviewActor->PoseMode=Mode;
  PreviewActor->ApplyShapes(Selected.Face.ShapeValueFace,Selected.Body.ShapeValueBody);
  if(!Error.IsEmpty()&&InspectorText)InspectorText->SetText(FText::FromString(Error));
 }else PreviewActor->MarkShapeDirty(Selected.Face.ShapeValueFace,Selected.Body.ShapeValueBody);
}

void UOKCharacterController::OnBodyPhysicsChanged(const FString& Parameter,float NewValue){
 if(bSyncingBoneControls||InteractionWidget||InteractionScene||bEnterInteractionAfterLoad||!FMath::IsFinite(NewValue))return;
 if(Parameter==TEXT("bustSoftness"))Selected.Body.BustSoftness=NewValue;else if(Parameter==TEXT("bustWeight"))Selected.Body.BustWeight=NewValue;else return;
 bEditorModsDirty=true;OKReaderMods::PropertyChanged(this,TEXT("physics.")+Parameter);
}

// Built once in BuildPregnancyControls: the check box's own word and the preset rows are written
// again when the language changes (RefreshGalleryLabels). A UComboBoxString cannot rename one row,
// so the list is made again and the row that was chosen is chosen again.
void UOKCharacterController::RefreshPregnancyLabels()
{
 if(PregnancyEnabledLabel)PregnancyEnabledLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.preg.enable"))));
 if(!PregnancyPreset||PregnancyPreset->GetOptionCount()==0)return;
 const int32 Row=FMath::Max(PregnancyPreset->GetSelectedIndex(),0);
 // Filling the list again is not a choice: without this the row chosen again ran OnPregnancyPreset and wrote that preset
 // (inflationSize 40) over what her card says -- every language or 中文／原文 switch gave her a belly (2026-12-22).
 TGuardValue<bool> Syncing(bSyncingBoneControls,true);
 PregnancyPreset->ClearOptions();
 for(const auto& Preset:OKPregnancyPresets)PregnancyPreset->AddOption(OKReaderT(Preset.LabelId));
 PregnancyPreset->SetSelectedIndex(FMath::Min(Row,PregnancyPreset->GetOptionCount()-1));
}
