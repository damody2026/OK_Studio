#include "OKGalleryWidget.h"
#include "Hash/xxhash.h"
#include "ProfilingDebugging/CpuProfilerTrace.h"
#include "Async/Async.h"
#include "Misc/ScopeLock.h"
#include "Misc/FileHelper.h"
#include "KKGameRoot.h"
#include "OKComboBox.h"
#include "OKShapeSlider.h"
#include "OKBoneControls.h"
#include "KKPreviewActor.h"
#include "KKCardReader.h"
#include "ok_extract.h"
#include "Blueprint/WidgetTree.h"
#include "Components/ComboBoxString.h"
#include "Components/CheckBox.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/VerticalBox.h"
#include "Components/SizeBox.h"
#include "Components/TextBlock.h"
#include "Components/EditableTextBox.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"
#include "Components/Button.h"
#include "Serialization/JsonSerializer.h"
#include "Styling/CoreStyle.h"

FString UOKCharacterController::BoneCategoryLabel(const FString& Key){
 // The drawn words only. The row's identity is the key itself (BoneCategoryKeys), so a language change
 // moves nothing: pages.json, ModCategory and the signature all name the key.
 if(Key==TEXT("game_params"))return OKReaderT(TEXT("reader.page.game_params"));
 if(Key==TEXT("bones_all"))return OKReaderT(TEXT("reader.bone.group_all"));
 if(Key==TEXT("belly"))return OKReaderT(TEXT("reader.preg.group"));
 if(Key==TEXT("style"))return OKReaderT(TEXT("reader.style.group"));
 const FString Id=TEXT("reader.bone.")+Key;
 const FString Name=OKReaderT(*Id);
 auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("name"),Name==Id?Key:Name);
 return OKReaderMsg(TEXT("reader.bone.group"),Args);
}
bool UOKCharacterController::BoneCategoryIsBones(const FString& Key){
 return Key!=TEXT("game_params")&&Key!=TEXT("bones_all")&&Key!=TEXT("belly")&&Key!=TEXT("style");
}
int32 UOKCharacterController::BoneCategoryRow(const FString& Key) const{return BoneCategoryKeys.IndexOfByKey(Key);}
FString UOKCharacterController::BoneCategoryKeyAt(int32 Row) const{return BoneCategoryKeys.IsValidIndex(Row)?BoneCategoryKeys[Row]:FString();}
FString UOKCharacterController::SelectedBoneCategory() const{return BoneCategoryKeyAt(BoneCategoryCombo?BoneCategoryCombo->GetSelectedIndex():INDEX_NONE);}
void UOKCharacterController::SelectBoneCategory(const FString& Key){
 const int32 Row=BoneCategoryRow(Key);
 if(Row!=INDEX_NONE&&BoneCategoryCombo&&BoneCategoryCombo->GetSelectedIndex()!=Row)BoneCategoryCombo->SetSelectedIndex(Row);
}
// Every slider row built once (the bust rows, the pregnancy page, the character-style page): the word in
// front of it and the word on its reset button are written again in the language now chosen. Only the text
// is touched -- the slider's value, the row's visibility and which row is chosen are not, because nothing
// here is rebuilt. A row whose name is source data (the ABMX names in OKBoneControls.h) has no RowLabelId
// and is left as it is: that dictionary is one language's reading of the original names, not our sentence.
void UOKCharacterController::RefreshSliderLabels(){
 auto Write=[](UOKShapeSlider* Slider){
  if(!IsValid(Slider))return;
  if(Slider->RowLabel&&!Slider->RowLabelId.IsEmpty())Slider->RowLabel->SetText(FText::FromString(OKReaderT(*Slider->RowLabelId)));
  if(Slider->ResetLabel&&!Slider->ResetLabelId.IsEmpty())Slider->ResetLabel->SetText(FText::FromString(OKReaderT(*Slider->ResetLabelId)));
 };
 for(UOKShapeSlider* Slider:BoneSliders)Write(Slider);
 // The side chooser on a two-sided row: its three rows are words, so the list is made again and the
 // row that was chosen is chosen again (a UComboBoxString cannot rename one row in place).
 TSet<UComboBoxString*> UpdatedSides;
 for(UOKShapeSlider* Slider:BoneSliders){
  if(!IsValid(Slider)||!Slider->ModSide||Slider->ModSide->GetOptionCount()==0)continue;
  if(UpdatedSides.Contains(Slider->ModSide))continue;
  UpdatedSides.Add(Slider->ModSide);
  const int32 Row=FMath::Max(Slider->ModSide->GetSelectedIndex(),0);
  TGuardValue<bool> Quiet(bSyncingBoneControls,true);
  Slider->ModSide->ClearOptions();
  for(const TCHAR* Side:{TEXT("reader.bone.axis_both"),TEXT("reader.bone.axis_left"),TEXT("reader.bone.axis_right")})Slider->ModSide->AddOption(OKReaderT(Side));
  Slider->ModSide->SetSelectedIndex(Row);
 }
 if(BoneAxesLabel)BoneAxesLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.bone.axis_hint"))));
 for(UOKShapeSlider* Slider:StyleSliders)Write(Slider);
}
void UOKCharacterController::RefreshBoneCategoryLabels(){
 if(!BoneCategoryCombo||BoneCategoryKeys.IsEmpty())return;
 const int32 Row=FMath::Max(BoneCategoryCombo->GetSelectedIndex(),0);
 TGuardValue<bool> Quiet(bSyncingBoneControls,true);
 BoneCategoryCombo->ClearOptions();
 for(const FString& Key:BoneCategoryKeys)BoneCategoryCombo->AddOption(BoneCategoryLabel(Key));
 BoneCategoryCombo->SetSelectedIndex(Row);
}
namespace {
TArray<TSharedPtr<FJsonValue>> Vec3(float X,float Y,float Z){return {MakeShared<FJsonValueNumber>(X),MakeShared<FJsonValueNumber>(Y),MakeShared<FJsonValueNumber>(Z)};}
FString OriginalCategory(bool Body,int32 Index){
 if(Body&&OKReaderUi::Active().Style.bMakerLayout){
  if(Index<2)return TEXT("BodyAll");
  if(Index<4||(Index>=14&&Index<=19))return TEXT("BodyUpper");
  if(Index<=13)return TEXT("BodyBreast");
  if(Index<=27)return TEXT("BodyLower");
 }
 if(Body){if(Index<2)return TEXT("BodyAll");if(Index<4||(Index>=14&&Index<=19))return TEXT("BodyUpper");if(Index<=10)return TEXT("BodyBreast2");if(Index<=13)return TEXT("BodyNipples");if(Index==21)return TEXT("BodyLower2");if(Index<=27)return TEXT("BodyLower");if(Index<=33)return TEXT("BodyThighs");if(Index<=36)return TEXT("BodyFeet");if(Index<=42)return TEXT("BodyArm2");return TEXT("BodyForearms");}
 if(Index<=5)return TEXT("FaceHead");if(Index<=13)return TEXT("FaceChin");if(Index<=18)return TEXT("FaceCheek");if(Index<=23)return TEXT("FaceEyebrow");if(Index<=37)return TEXT("FaceEyes2");if(Index<=40)return TEXT("FaceNose");if(Index<=46)return TEXT("FaceMouth2");return TEXT("FaceEar");
}
TSharedPtr<FJsonObject> DefaultData(){auto D=MakeShared<FJsonObject>();D->SetArrayField(TEXT("scale"),Vec3(1,1,1));D->SetNumberField(TEXT("length"),1);D->SetArrayField(TEXT("pos"),Vec3(0,0,0));D->SetArrayField(TEXT("rot"),Vec3(0,0,0));return D;}
}

FString OKEditorModsJsonOf(const TArray<uint8>& Block);
FString UOKCharacterController::EditorModsJson() const {
 // Decoding the card's KKEx block (ABMX, MaterialEditor, ...) took up to ~40 ms, and every load, clothing warm-up and
 // cached preview asks for it: the last result is kept for identical bytes.
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryEditorModsJson);
 static const TArray<uint8> Empty;const TArray<uint8>* Block=Selected.RawBlocks.Find(TEXT("KKEx"));if(!Block)Block=&Empty;
 return OKEditorModsJsonOf(*Block);
}
namespace{FCriticalSection GEditorModsLock;TMap<FXxHash64,FString> GEditorModsMade;}
// A few cards' decoded mods, by their bytes; any thread (PrepareEditorModsJson makes one ahead on a worker).
FString OKEditorModsJsonOf(const TArray<uint8>& Block){
 const FXxHash64 Hash=FXxHash64::HashBuffer(Block.GetData(),Block.Num());
 {FScopeLock Lock(&GEditorModsLock);if(const FString* Known=GEditorModsMade.Find(Hash))return *Known;}
 FString Json=FOkSession::DecodeEditorMods(Block);
 FScopeLock Lock(&GEditorModsLock);if(GEditorModsMade.Num()>=8)GEditorModsMade.Reset();GEditorModsMade.Add(Hash,Json);return Json;
}
void UOKCharacterController::PrepareEditorModsJson() const{
 // The first decode of her card's mods took 70 to 90 ms of the frame her one-on-one opened (2026-11-12).
 const TArray<uint8>* Block=Selected.RawBlocks.Find(TEXT("KKEx"));if(!Block)return;
 Async(EAsyncExecution::Thread,[Copy=*Block](){OKEditorModsJsonOf(Copy);});
}
void UOKCharacterController::BuildBoneControls(){
 BoneSliders.Reset();
 BoneCategoryCombo=WidgetTree->ConstructWidget<UOKComboBoxString>();
 BoneCategoryKeys.Reset();
 for(const TCHAR* Key:{TEXT("game_params"),TEXT("bones_all")}){BoneCategoryKeys.Add(Key);BoneCategoryCombo->AddOption(BoneCategoryLabel(Key));}
 BoneAxesCheck=WidgetTree->ConstructWidget<UCheckBox>();auto AxesText=WidgetTree->ConstructWidget<UTextBlock>();AxesText->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));AxesText->SetAutoWrapText(true);
 AxesText->SetText(FText::FromString(OKReaderT(TEXT("reader.bone.axis_hint"))));BoneAxesCheck->SetContent(AxesText);BoneAxesLabel=AxesText;
 BoneAxesCheck->OnCheckStateChanged.AddDynamic(this,&UOKCharacterController::OnBoneAxesChanged);
 for(const auto& Pair:{TPair<FString,FString>(TEXT("bustSoftness"),OKReaderT(TEXT("reader.bone.bust_softness"))),TPair<FString,FString>(TEXT("bustWeight"),OKReaderT(TEXT("reader.bone.bust_weight")))}){
  auto Row=WidgetTree->ConstructWidget<UHorizontalBox>();auto Box=WidgetTree->ConstructWidget<USizeBox>();Box->SetWidthOverride(128.f);Box->SetMinDesiredHeight(44.f);
  auto Label=WidgetTree->ConstructWidget<UTextBlock>();Label->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));Label->SetAutoWrapText(true);Label->SetWrapTextAt(128.f);Label->SetText(FText::FromString(Pair.Value));Box->SetContent(Label);Row->AddChild(Box);
  auto Slider=WidgetTree->ConstructWidget<UOKShapeSlider>();Slider->Owner=this;Slider->BodyParameter=Pair.Key;Slider->ModCategory=TEXT("BodyBreast2");Slider->ModRow=Row;
  Slider->RowLabel=Label;Slider->RowLabelId=Pair.Key==TEXT("bustSoftness")?TEXT("reader.bone.bust_softness"):TEXT("reader.bone.bust_weight");
  Slider->SetMinValue(0);Slider->SetMaxValue(1);Slider->SetValue(.5f);Slider->OnValueChanged.AddDynamic(Slider,&UOKShapeSlider::OnSliderMoved);
  auto PhysicsSlot=Row->AddChildToHorizontalBox(Slider);PhysicsSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));PhysicsSlot->SetVerticalAlignment(VAlign_Center);
  {auto ValueSlot=Row->AddChildToHorizontalBox(Slider->MakeValueField(WidgetTree,16,48.f));ValueSlot->SetVerticalAlignment(VAlign_Center);}
  auto Reset=WidgetTree->ConstructWidget<UButton>();auto Text=WidgetTree->ConstructWidget<UTextBlock>();Text->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));Text->SetAutoWrapText(false);Text->SetText(FText::FromString(OKReaderT(TEXT("reader.ctl.reset"))));Reset->SetContent(Text);Reset->OnClicked.AddDynamic(Slider,&UOKShapeSlider::OnResetClicked);Row->AddChild(Reset);
  Slider->ResetLabel=Text;Slider->ResetLabelId=TEXT("reader.ctl.reset");
  ShapeBox->AddChild(Row);BoneSliders.Add(Slider);Slider->RefreshValueLabel();
 }
 TMap<FString,UComboBoxString*> EarSides;
 for(const auto& Def:OKBoneControls){
  const FString Category=Def.Category;
  if(BoneCategoryRow(Category)==INDEX_NONE){BoneCategoryKeys.Add(Category);BoneCategoryCombo->AddOption(BoneCategoryLabel(Category));}
  auto Row=WidgetTree->ConstructWidget<UHorizontalBox>();
  auto LabelBox=WidgetTree->ConstructWidget<USizeBox>();LabelBox->SetWidthOverride(128.f);LabelBox->SetMinDesiredHeight(44.f);
  auto Label=WidgetTree->ConstructWidget<UTextBlock>();Label->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));Label->SetAutoWrapText(true);Label->SetWrapTextAt(128.f);Label->SetText(FText::FromString(Def.Label));
  Label->SetColorAndOpacity(FSlateColor(FLinearColor(1.f,.72f,.35f)));LabelBox->SetContent(Label);Row->AddChild(LabelBox);
  auto Slider=WidgetTree->ConstructWidget<UOKShapeSlider>();Slider->Owner=this;Slider->ModBone=Def.Bone;Slider->ModRight=Def.Right;
  Slider->ModAxis=Def.Axis;Slider->ModCategory=Category;Slider->ModCoordinateSpecific=FString(Def.Category)==TEXT("BodySkirtScl");
  Slider->ModBaseMax=Def.Max;
  Slider->bMakerCategoryBone=&Def < OKBoneControls+OKMakerStandardBoneControlCount||
   (Def.Axis<=3&&Category==TEXT("BodyHands"));
  Slider->ModRow=Row;Slider->SetMinValue(Def.Min);Slider->SetMaxValue(Def.Max);Slider->SetValue(Def.Axis>=4?0.f:1.f);
  Slider->SetSliderBarColor(FLinearColor(.35f,.85f,.9f));Slider->SetSliderHandleColor(FLinearColor(.45f,.92f,1));
  Slider->OnValueChanged.AddDynamic(Slider,&UOKShapeSlider::OnSliderMoved);
  auto RowSlot=Row->AddChildToHorizontalBox(Slider);RowSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));RowSlot->SetVerticalAlignment(VAlign_Center);
  auto ValueBox=WidgetTree->ConstructWidget<USizeBox>();ValueBox->SetWidthOverride(42.f);ValueBox->SetContent(Slider->MakeValueField(WidgetTree,16,42.f));
  Row->AddChild(ValueBox);
  if(!Slider->ModRight.IsEmpty()){
   if(Category==TEXT("FaceEar"))Slider->ModSide=EarSides.FindRef(Slider->ModBone);
   if(!Slider->ModSide)
   {
    Slider->ModSide=WidgetTree->ConstructWidget<UOKComboBoxString>();for(const TCHAR* Side:{TEXT("reader.bone.axis_both"),TEXT("reader.bone.axis_left"),TEXT("reader.bone.axis_right")})Slider->ModSide->AddOption(OKReaderT(Side));
    Slider->ModSide->SetSelectedIndex(0);Slider->ModSide->OnSelectionChanged.AddDynamic(Slider,&UOKShapeSlider::OnModSideChanged);
    if(Category==TEXT("FaceEar"))
    {
     EarSides.Add(Slider->ModBone,Slider->ModSide.Get());
     ShapeBox->AddChild(Slider->ModSide);
    }
    else Row->AddChild(Slider->ModSide);
   }
  }
  auto Reset=WidgetTree->ConstructWidget<UButton>();auto Text=WidgetTree->ConstructWidget<UTextBlock>();Text->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));Text->SetAutoWrapText(false);Text->SetText(FText::FromString(OKReaderT(TEXT("reader.ctl.reset"))));Reset->SetContent(Text);
  Slider->ModReset=Reset;Slider->ResetLabel=Text;Slider->ResetLabelId=TEXT("reader.ctl.reset");
  Reset->OnClicked.AddDynamic(Slider,&UOKShapeSlider::OnResetClicked);Row->AddChild(Reset);
  ShapeBox->AddChild(Row);BoneSliders.Add(Slider);Row->SetVisibility(ESlateVisibility::Collapsed);
 }
 BuildPregnancyControls();
 BuildStyleControls();
 BoneCategoryCombo->SetSelectedIndex(0);BoneCategoryCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnBoneCategoryChanged);
}
void UOKCharacterController::OnBoneAxesChanged(bool Value){OnBoneCategoryChanged(FString(),ESelectInfo::Direct);}
void UOKCharacterController::OnBoneCategoryChanged(FString Value,ESelectInfo::Type Type){
 FString Category=SelectedBoneCategory();if(Category.IsEmpty())Category=TEXT("game_params");
 for(UWidget* Line:ShapeSeparators)if(Line)Line->SetVisibility(Category==TEXT("game_params")?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
 for(UOKShapeSlider* Slider:ShapeSliders)if(Slider&&Slider->GetParent())Slider->GetParent()->SetVisibility((Category==TEXT("game_params")||Category==OriginalCategory(Slider->bBody,Slider->Index))?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
 for(UOKShapeSlider* Slider:BoneSliders){
  if(!Slider->PregnancyParameter.IsEmpty())continue;
  if(!Slider->BodyParameter.IsEmpty()){Slider->ModRow->SetVisibility((Category==TEXT("game_params")||Category==Slider->ModCategory||Category==TEXT("BodyBreast"))?ESlateVisibility::Visible:ESlateVisibility::Collapsed);continue;}
  const bool Group=Category==TEXT("bones_all")||Slider->ModCategory==Category;
  const bool Axes=BoneAxesCheck&&BoneAxesCheck->IsChecked();
  bool HasUniform=false;if(Slider->ModAxis>=0&&Slider->ModAxis<3)for(UOKShapeSlider* Other:BoneSliders)if(Other->ModBone==Slider->ModBone&&Other->ModAxis==-1){HasUniform=true;break;}
  const bool Show=Group&&(Slider->ModAxis==3||(Axes?Slider->ModAxis!=-1:Slider->ModAxis==-1||(Slider->ModAxis<3&&!HasUniform)));
  Slider->ModRow->SetVisibility(Show?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
  if(Slider->ModCategory==TEXT("FaceEar")&&Slider->ModAxis==-1&&Slider->ModSide&&Slider->ModSide->GetParent()==ShapeBox)
   Slider->ModSide->SetVisibility(Group?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
 }
 if(PregnancyBox)PregnancyBox->SetVisibility(Category==TEXT("belly")?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
 if(StyleBox)StyleBox->SetVisibility(Category==TEXT("style")?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
 SyncBoneSliders();
}
void UOKCharacterController::SyncBoneSliders(){
 if(bSyncingBoneControls)return;TGuardValue<bool> Guard(bSyncingBoneControls,true);
 const FString& UiName=OKReaderUi::Active().Name;
 const bool bMaker=UiName==TEXT("kk")||UiName==TEXT("kks");
 const FString Root=bMaker?(OpenedGameRoot.IsEmpty()?UKKGameRoot::Get()->Root:OpenedGameRoot):FString();
 const FString Source=bMaker?UiName+TEXT("|")+Root:UiName;
 if(MakerBoneConfigSource!=Source){
  if(BoneAxesCheck&&!MakerBoneConfigSource.IsEmpty())BoneAxesByInterface.Add(MakerBoneConfigSource,BoneAxesCheck->IsChecked());
  MakerBoneConfigSource=Source;
  FString Settings;
  if(!Root.IsEmpty())FFileHelper::LoadFileToString(Settings,*(Root/TEXT("BepInEx/config/KKABMX.Core.cfg")));
  TArray<FString> Lines;Settings.ParseIntoArrayLines(Lines);
  bool bInMaker=false,bUseAxes=false,bRaiseLimits=false,bResetToSaved=true;
  for(FString& Line:Lines){
   Line.TrimStartAndEndInline();
   if(Line.StartsWith(TEXT("[")))bInMaker=Line==TEXT("[Maker]");
   FString Key,Value;
   if(!bInMaker||Line.StartsWith(TEXT("#"))||!Line.Split(TEXT("="),&Key,&Value))continue;
   Key.TrimStartAndEndInline();Value.TrimStartAndEndInline();
   if(Key==TEXT("Use XYZ scale sliders"))bUseAxes=Value.Equals(TEXT("true"),ESearchCase::IgnoreCase);
   if(Key==TEXT("Increase slider limits 2x"))bRaiseLimits=Value.Equals(TEXT("true"),ESearchCase::IgnoreCase);
   if(Key==TEXT("Reset button restores saved card value"))bResetToSaved=!Value.Equals(TEXT("false"),ESearchCase::IgnoreCase);
  }
  bMakerBoneRaisedLimits=bRaiseLimits;
  bMakerBoneResetToSaved=bResetToSaved;
  if(const bool* SavedAxes=BoneAxesByInterface.Find(Source))bUseAxes=*SavedAxes;
  if(BoneAxesCheck)BoneAxesCheck->SetIsChecked(bUseAxes);
  for(UOKShapeSlider* Slider:BoneSliders)
   if(Slider&&Slider->bMakerCategoryBone)Slider->SetMaxValue(Slider->ModBaseMax*(bRaiseLimits?2.f:1.f));
  OnBoneCategoryChanged(FString(),ESelectInfo::Direct);
 }
 TSharedPtr<FJsonObject> Mods;if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(EditorModsJson()),Mods))return;
 const TArray<TSharedPtr<FJsonValue>>* Bones=nullptr;if(!Mods->TryGetArrayField(TEXT("abm"),Bones))return;
 const TSharedPtr<FJsonObject>* Preg=nullptr;Mods->TryGetObjectField(TEXT("pregnancy"),Preg);
 if(Preg&&PregnancyEnabled){bool Enabled=true;(*Preg)->TryGetBoolField(TEXT("GameplayEnabled"),Enabled);PregnancyEnabled->SetIsChecked(Enabled);}
 TSet<FString> Available;
 if(PreviewActor&&PreviewActor->Session.IsOpen()){for(int32 I=0;I<PreviewActor->Session.SkelBoneCount();++I){OkBoneView Bone{};if(PreviewActor->Session.SkelBoneAt(I,Bone)&&Bone.name)Available.Add(UTF8_TO_TCHAR(Bone.name));}}
 const bool bExplicitAxes=BoneAxesCheck&&BoneAxesCheck->IsChecked();
 const FString Category=SelectedBoneCategory();
 TSet<FString> UniformBones;
 if(bMaker)for(const UOKShapeSlider* Slider:BoneSliders)
  if(Slider->ModAxis==-1&&!Slider->ModBone.IsEmpty())UniformBones.Add(Slider->ModBone);
 TArray<UOKShapeSlider*> Usable,Unusable;
 for(UOKShapeSlider* Slider:BoneSliders){
  if(!Slider->BodyParameter.IsEmpty()){Slider->SetValue(Slider->BodyParameter==TEXT("bustSoftness")?Selected.Body.BustSoftness:Selected.Body.BustWeight);Slider->RefreshValueLabel();continue;}
  if(!Slider->PregnancyParameter.IsEmpty()){double Value=0.;if(Preg)(*Preg)->TryGetNumberField(Slider->PregnancyParameter,Value);Slider->SetValue(Value);Slider->RefreshValueLabel();continue;}
  const FString Name=Slider->ModSide&&Slider->ModSide->GetSelectedIndex()==2?Slider->ModRight:Slider->ModBone;
  const bool Both=Slider->ModSide&&Slider->ModSide->GetSelectedIndex()==0;
  const bool Supported=Available.IsEmpty()||(Available.Contains(Name)&&(!Both||Available.Contains(Slider->ModRight)));
  if(Slider->ModRow){
   const bool AnySide=Available.IsEmpty()||Available.Contains(Slider->ModBone)||(!Slider->ModRight.IsEmpty()&&Available.Contains(Slider->ModRight));
   // Keep the side selector usable when only one side exists in a custom rig.
   Slider->ModRow->SetIsEnabled(AnySide);Slider->SetIsEnabled(Supported);if(Slider->ModReset)Slider->ModReset->SetIsEnabled(Supported);
   (AnySide?Usable:Unusable).Add(Slider);
   if(auto Row=Cast<UPanelWidget>(Slider->ModRow))if(auto LabelBox=Cast<USizeBox>(Row->GetChildAt(0)))if(auto Label=Cast<UTextBlock>(LabelBox->GetContent()))
    Label->SetColorAndOpacity(FSlateColor(AnySide?FLinearColor(1.f,.72f,.35f):FLinearColor(.45f,.45f,.45f)));
   Slider->ModRow->SetToolTipText(FText::FromString(OKReaderT(Supported?TEXT("reader.bone.both_sides_tip") : AnySide?TEXT("reader.bone.one_side_tip") : TEXT("reader.bone.missing_tip"))));
  }
  const int32 Axis=Slider->ModAxis;
  float Value=Axis>=4?0.f:1.f;
  bool bUnevenScale=false;
  for(const auto& B:*Bones){auto Bone=B->AsObject();if(!Bone.IsValid()||Bone->GetStringField(TEXT("name"))!=Name||Bone->GetIntegerField(TEXT("location"))>=10)continue;
   const auto& Coordinates=Bone->GetArrayField(TEXT("coord"));const int32 Coord=Coordinates.Num()==1?0:OutfitIndex;
   if(!Coordinates.IsValidIndex(Coord))break;auto D=Coordinates[Coord]->AsObject();if(!D.IsValid())break;
   if(Axis==3)Value=D->GetNumberField(TEXT("length"));
   else{
    const TCHAR* Field=Axis>=7?TEXT("rot"):Axis>=4?TEXT("pos"):TEXT("scale");
    const auto& Components=D->GetArrayField(Field);
    if(Components.Num()==3){
     const float X=Components[0]->AsNumber(),Y=Components[1]->AsNumber(),Z=Components[2]->AsNumber();
     bUnevenScale=!FMath::IsNearlyEqual(X,Y)||!FMath::IsNearlyEqual(X,Z);
     Value=bMaker&&Axis==-1?(X+Y+Z)/3.f:Components[Axis>=4?(Axis-4)%3:FMath::Max(0,Axis)]->AsNumber();
    }
   }
   break;
  }
  if(bMaker&&Slider->ModRow&&Axis<3){
   const bool bUseAxes=bExplicitAxes||bUnevenScale||!UniformBones.Contains(Slider->ModBone);
   const bool bVisible=(Category==TEXT("bones_all")||Category==Slider->ModCategory)&&(bUseAxes?Axis!=-1:Axis==-1);
   Slider->ModRow->SetVisibility(bVisible?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
  }
  Slider->SetValue(Value);Slider->RefreshValueLabel();
 }
 // Rows for bones this model lacks change nothing: keep them greyed out after the usable ones.
 FString Order;for(UOKShapeSlider* Slider:Unusable)Order+=FString::Printf(TEXT("%s|%s|%d;"),*Slider->ModBone,*Slider->ModRight,Slider->ModAxis);
 if(ShapeBox&&Order!=BoneUnusableOrder){
  BoneUnusableOrder=Order;
  for(UOKShapeSlider* Slider:Usable)ShapeBox->RemoveChild(Slider->ModRow);for(UOKShapeSlider* Slider:Unusable)ShapeBox->RemoveChild(Slider->ModRow);if(PregnancyBox)ShapeBox->RemoveChild(PregnancyBox);
  for(UOKShapeSlider* Slider:Usable)ShapeBox->AddChild(Slider->ModRow);for(UOKShapeSlider* Slider:Unusable)ShapeBox->AddChild(Slider->ModRow);if(PregnancyBox)ShapeBox->AddChild(PregnancyBox);
 }
}
bool UOKCharacterController::CommitEditorMods(const TSharedPtr<FJsonObject>& Mods){
 FString Json;FJsonSerializer::Serialize(Mods.ToSharedRef(),TJsonWriterFactory<>::Create(&Json));TArray<uint8> Extended;
 if(!FOkSession::EncodeEditorMods(Selected.RawBlocks.FindRef(TEXT("KKEx")),Json,Extended)){
  if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.bone.mod_unsupported"))));
  SyncBoneSliders();return false;
 }
 Selected.RawBlocks.Add(TEXT("KKEx"),MoveTemp(Extended));
 if(!Selected.Blocks.ContainsByPredicate([](const FKKBlockInfo& B){return B.Name==TEXT("KKEx");})){FKKBlockInfo B;B.Name=TEXT("KKEx");Selected.Blocks.Add(B);}
 bEditorModsDirty=true;
 return true;
}
void UOKCharacterController::OnBoneChanged(UOKShapeSlider* Slider,float Value,bool bReset){
 if(bSyncingBoneControls||!Slider||!FMath::IsFinite(Value)||InteractionWidget||InteractionScene||bEnterInteractionAfterLoad)return;
 TSharedPtr<FJsonObject> Mods;if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(EditorModsJson()),Mods))return;
 const FString& UiName=OKReaderUi::Active().Name;
 TSharedPtr<FJsonObject> SavedMods;
 const TArray<TSharedPtr<FJsonValue>>* SavedBones=nullptr;
 const bool bRestoreSaved=bReset&&(UiName==TEXT("kk")||UiName==TEXT("kks"))&&
  (Slider->ModAxis>3||bMakerBoneResetToSaved)&&Entries.IsValidIndex(SelectedIndex);
 if(bRestoreSaved){
  FKKCharacterFile Saved;FString Error;
  if(!UKKCardReader::LoadFromFile(Entries[SelectedIndex].Path,Saved,Error)){
   ScreenNote(1,8.f,FColor::Red,Error);return;
  }
  if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(OKEditorModsJsonOf(Saved.RawBlocks.FindRef(TEXT("KKEx")))),SavedMods)&&SavedMods)
   SavedMods->TryGetArrayField(TEXT("abm"),SavedBones);
 }
 auto Bones=Mods->GetArrayField(TEXT("abm"));TArray<FString> Names;
 const int32 Side=Slider->ModSide?Slider->ModSide->GetSelectedIndex():1;
 if(Side!=2)Names.Add(Slider->ModBone);if(Side!=1&&!Slider->ModRight.IsEmpty())Names.Add(Slider->ModRight);
 for(const auto& Name:Names){
  TSharedPtr<FJsonObject> Bone;for(const auto& B:Bones)if(B->AsObject()->GetStringField(TEXT("name"))==Name&&B->AsObject()->GetIntegerField(TEXT("location"))<10){Bone=B->AsObject();break;}
  if(!Bone.IsValid()){Bone=MakeShared<FJsonObject>();Bone->SetStringField(TEXT("name"),Name);Bone->SetNumberField(TEXT("location"),1);Bone->SetArrayField(TEXT("coord"),{MakeShared<FJsonValueObject>(DefaultData())});Bones.Add(MakeShared<FJsonValueObject>(Bone));}
  auto Coordinates=Bone->GetArrayField(TEXT("coord"));
  if(Slider->ModCoordinateSpecific&&Coordinates.Num()==1){const auto Initial=Coordinates[0];while(Coordinates.Num()<FMath::Max(7,OutfitIndex+1)){
    auto Copy=MakeShared<FJsonObject>();Copy->Values=Initial->AsObject()->Values;Coordinates.Add(MakeShared<FJsonValueObject>(Copy));}}
  const int32 Coord=Coordinates.Num()==1?0:OutfitIndex;while(Coordinates.Num()<=Coord)Coordinates.Add(MakeShared<FJsonValueObject>(DefaultData()));
  auto Data=Coordinates[Coord]->AsObject();
  const int32 Axis=Slider->ModAxis;
  TSharedPtr<FJsonObject> Restore;
  if(bRestoreSaved){
   Restore=DefaultData();
   if(SavedBones)
    for(const auto& Entry:*SavedBones){
     const auto Saved=Entry->AsObject();
     if(!Saved||Saved->GetStringField(TEXT("name"))!=Name||Saved->GetIntegerField(TEXT("location"))>=10)continue;
     const auto& SavedCoordinates=Saved->GetArrayField(TEXT("coord"));
     const int32 SavedCoord=SavedCoordinates.Num()==1?0:OutfitIndex;
     if(SavedCoordinates.IsValidIndex(SavedCoord))Restore=SavedCoordinates[SavedCoord]->AsObject();
     if(!Restore)Restore=DefaultData();
     break;
    }
  }
  if(Axis==3)Data->SetNumberField(TEXT("length"),Restore?Restore->GetNumberField(TEXT("length")):Value);
  else{
   const TCHAR* Field=Axis>=7?TEXT("rot"):Axis>=4?TEXT("pos"):TEXT("scale");
   auto Values=Data->GetArrayField(Field);
   if(Axis==-1)Values=Restore?Restore->GetArrayField(Field):Vec3(Value,Value,Value);
   else{
    const int32 Component=Axis>=4?(Axis-4)%3:Axis;
    Values[Component]=Restore?Restore->GetArrayField(Field)[Component]:MakeShared<FJsonValueNumber>(Value);
   }
   Data->SetArrayField(Field,Values);
  }
  Bone->SetArrayField(TEXT("coord"),Coordinates);
 }
 Mods->SetArrayField(TEXT("abm"),Bones);if(CommitEditorMods(Mods))SyncBoneSliders();
}
