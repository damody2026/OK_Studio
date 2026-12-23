// Before the gallery header, which reaches the controller header, whose inline `NoteAction` builds JSON and so needs
// the type complete; this file sends composite editor operations (`ops`) the same way.
#include "Dom/JsonObject.h"
#include "OKGalleryWidget.h"
#include "Misc/ConfigCacheIni.h"
#include "OKComboBox.h"
#include "OKPropertyInput.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"
#include "OKAppearanceCardJob.h"
#include "KKCardReader.h"
#include "KKCardWriter.h"
#include "KKGameRoot.h"
#include "KKPreviewActor.h"
#include "Blueprint/WidgetTree.h"
#include "Components/VerticalBox.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/ScrollBox.h"
#include "Components/SizeBox.h"
#include "Components/TextBlock.h"
#include "Components/Button.h"
#include "Components/Border.h"
#include "Components/Image.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"
#include "OKReaderMods.h"
#include "OKReaderUi.h"
bool OKKeywordsUnseen(const TArray<TSharedPtr<FJsonValue>>& Changes);	// OKGalleryLooks.cpp

void UOKPropertyInput::Changed(float V){if(!Owner||Generation!=Owner->PropertyGeneration)return;if(bBoolean)Owner->SetEditorProperty(Key,MakeShared<FJsonValueBoolean>(V>=.5f));else Owner->SetEditorProperty(Key,MakeShared<FJsonValueNumber>(V/DisplayScale));}
void UOKPropertyParent::Committed(const FText& V,ETextCommit::Type Type){if(Owner&&Generation==Owner->PropertyGeneration&&Type!=ETextCommit::OnCleared)Owner->SetEditorProperty(Key,MakeShared<FJsonValueString>(V.ToString()));}
void UOKPropertyReset::Reset(){
 if(!Owner)return;
 // 一整組顏色的那一顆：四個通道一起退回載入時的值（只退一個通道＝調出一個沒人選過的顏色）。
 if(!ColourPrefix.IsEmpty()){Owner->ResetEditorColour(ColourPrefix);return;}
 if(MakerDefault.IsSet()){Owner->SetEditorProperty(Key,MakeShared<FJsonValueNumber>(MakerDefault.GetValue()));Owner->RebuildPropertyControls();return;}
 Owner->ResetEditorProperty(Key);
}
void UOKPropertySwatch::Toggle(){if(Owner)Owner->ToggleColourPicker(Prefix);}
void UOKPropertyColorSlider::Changed(float NewValue){if(Owner)Owner->ColourPickerDragged(Prefix);}
// 一列顏色：`#RRGGBB` 或 `#RRGGBBAA`，寫回那一組的四個通道（和上方那個取色器同一條路，`OnPropertyColorHex`）。
void UOKPropertyColorHex::Committed(const FText& V,ETextCommit::Type Type){
 if(!Owner||Generation!=Owner->PropertyGeneration||Type==ETextCommit::OnCleared)return;
 Owner->SetEditorColourHex(Prefix,V.ToString());
}
void UOKPropertyToggle::Changed(bool bNewChecked){if(Owner&&Generation==Owner->PropertyGeneration)Owner->SetEditorProperty(Key,MakeShared<FJsonValueBoolean>(bNewChecked));}
void UOKPropertyParentChoice::Selected(FString Option,ESelectInfo::Type SelectionType){if(SelectionType==ESelectInfo::Direct)return;int32 I=FindOptionIndex(Option);if(Input&&Keys.IsValidIndex(I)){Input->SetText(FText::FromString(Keys[I]));Input->Committed(Input->GetText(),ETextCommit::OnEnter);}}
void UOKPropertyChoice::Selected(FString Option,ESelectInfo::Type SelectionType){if(SelectionType==ESelectInfo::Direct||!Owner||Generation!=Owner->PropertyGeneration)return;const int32 I=FindOptionIndex(Option);if(Values.IsValidIndex(I))Owner->SetEditorProperty(Key,MakeShared<FJsonValueString>(Values[I]));}

namespace
{
bool IsKksMakerTransform(const FString& Key)
{
 return Key==TEXT("face.hlUpX")||Key==TEXT("face.hlDownX")||
  (Key.StartsWith(TEXT("clothes.parts."))&&Key.Contains(TEXT(".colorInfo."))&&
   (Key.Contains(TEXT(".offset."))||Key.EndsWith(TEXT(".rotate"))));
}
}
namespace {
// Which channel of a colour a key is (0..3: r, g, b, a) and the colour it belongs to (Prefix), or INDEX_NONE. Three
// spellings: the card's own `….color.0.2` (last part 0..3), named channels `….r`, and MoreAccessories' XML attributes
// `….xml.20.color0r` (layer and channel in one name). Without the third, an XML-only extra slot's sixteen channels were
// sixteen bare number rows instead of four colours like the first twenty slots (2026-12-21, B6).
int32 ColourChannelOf(const FString& Key,FString& Prefix){
 int32 Dot;if(!Key.FindLastChar(TEXT('.'),Dot))return INDEX_NONE;
 const FString Component=Key.Mid(Dot+1);
 static const TCHAR Channels[]=TEXT("rgba");
 if(Component.Len()==1&&Component[0]>=TEXT('0')&&Component[0]<=TEXT('3')){Prefix=Key.Left(Dot);return Component[0]-TEXT('0');}
 for(int32 I=0;I<4;++I)if(Component.Len()==1&&Component[0]==Channels[I]){Prefix=Key.Left(Dot);return I;}
 if(Component.Len()==7&&Component.StartsWith(TEXT("color"))&&Component[5]>=TEXT('0')&&Component[5]<=TEXT('3'))
  for(int32 I=0;I<4;++I)if(Component[6]==Channels[I]){Prefix=Key.LeftChop(1);return I;}
 return INDEX_NONE;
}
// The property's name in the reader's language: ok-extract sends `label_ids`, one id per path segment, and keeps the
// composed `label` as the fallback. Same reason as OKGalleryAppearance.cpp's TargetLabel for asking the quiet way: a
// property without a "label" is ordinary, but GetStringField writes 「Field label was not found」 plus 「Json Value of
// type 'Null' used as a 'String'」 into the log for each one — three lines every time the 顏色與設定 page is opened
// (walkthrough UI-4). It also draws an option that has only a `label_id` (the sleeve and H-group choices), which read
// as blank before this.
FString PropertyLabel(const TSharedPtr<FJsonObject>& Property){return OKReaderLabelOf(Property);}
UButton* PropertyButton(UWidgetTree* Tree,UHorizontalBox* Row,const FString& Label,UTextBlock** Said=nullptr){auto* B=Tree->ConstructWidget<UButton>();auto* T=Tree->ConstructWidget<UTextBlock>();T->SetText(FText::FromString(Label));T->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));B->SetContent(T);Row->AddChildToHorizontalBox(B)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));if(Said)*Said=T;return B;}
}
void UOKCharacterController::BuildPropertyControls(UVerticalBox* Parent){
 PropertyFixedLabels.Reset();
 // Each of these is built once; Remember keeps its id so RefreshPropertyFixedLabels can say it again.
 UTextBlock* Said=nullptr;
 auto Remember=[this,&Said](const TCHAR* Id){if(Said)PropertyFixedLabels.Add(TPair<FString,TObjectPtr<UTextBlock>>(Id,Said));Said=nullptr;};
 auto* Nav=WidgetTree->ConstructWidget<UHorizontalBox>();PropertyButton(WidgetTree,Nav,OKReaderT(TEXT("reader.props.title")),&Said)->OnClicked.AddDynamic(this,&UOKCharacterController::OnOpenProperties);Remember(TEXT("reader.props.title"));Parent->AddChild(Nav);
 PropertyPanel=WidgetTree->ConstructWidget<UVerticalBox>();PropertyPanel->SetVisibility(ESlateVisibility::Collapsed);Parent->AddChild(PropertyPanel);
 auto* Actions=WidgetTree->ConstructWidget<UHorizontalBox>();PropertyButton(WidgetTree,Actions,OKReaderT(TEXT("reader.props.apply")),&Said)->OnClicked.AddDynamic(this,&UOKCharacterController::OnApplyProperties);Remember(TEXT("reader.props.apply"));PropertyButton(WidgetTree,Actions,OKReaderT(TEXT("reader.props.undo_all")),&Said)->OnClicked.AddDynamic(this,&UOKCharacterController::OnResetProperties);Remember(TEXT("reader.props.undo_all"));PropertyPanel->AddChild(Actions);
 PropertySearch=WidgetTree->ConstructWidget<UEditableTextBox>();PropertySearch->SetHintText(FText::FromString(OKReaderT(TEXT("reader.props.search"))));PropertySearch->OnTextChanged.AddDynamic(this,&UOKCharacterController::OnPropertySearch);PropertyPanel->AddChild(PropertySearch);
 // 按部位／欄位篩選：衣服有九個部位、配件有二十欄，整頁列出來是 492 與 759 列（2026-12-18 走查），
 // 要找「上衣的花紋」得先翻八頁。選單的內容由現在這一頁真正有的列決定，不是寫死的清單。
 PropertySlotCombo=WidgetTree->ConstructWidget<UOKComboBoxString>();PropertySlotCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPropertySlot);PropertyPanel->AddChild(PropertySlotCombo);
 auto* Pages=WidgetTree->ConstructWidget<UHorizontalBox>();PropertyButton(WidgetTree,Pages,OKReaderT(TEXT("reader.props.prev_page")),&Said)->OnClicked.AddDynamic(this,&UOKCharacterController::OnPropertyPrev);Remember(TEXT("reader.props.prev_page"));PropertyPageText=WidgetTree->ConstructWidget<UTextBlock>();Pages->AddChild(PropertyPageText);PropertyButton(WidgetTree,Pages,OKReaderT(TEXT("reader.props.next_page")),&Said)->OnClicked.AddDynamic(this,&UOKCharacterController::OnPropertyNext);Remember(TEXT("reader.props.next_page"));PropertyPanel->AddChild(Pages);
 PropertyStatus=WidgetTree->ConstructWidget<UTextBlock>();PropertyStatus->SetAutoWrapText(true);PropertyPanel->AddChild(PropertyStatus);
 PropertyColorTarget=WidgetTree->ConstructWidget<UOKComboBoxString>();PropertyColorTarget->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPropertyColorTarget);PropertyPanel->AddChild(PropertyColorTarget);
 auto* ColorRow=WidgetTree->ConstructWidget<UHorizontalBox>();PropertyColorHex=WidgetTree->ConstructWidget<UEditableTextBox>();PropertyColorHex->SetHintText(FText::FromString(OKReaderT(TEXT("reader.props.hex_hint"))));PropertyColorHex->OnTextCommitted.AddDynamic(this,&UOKCharacterController::OnPropertyColorHex);ColorRow->AddChildToHorizontalBox(PropertyColorHex)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));auto* SwatchSize=WidgetTree->ConstructWidget<USizeBox>();SwatchSize->SetWidthOverride(42);SwatchSize->SetHeightOverride(28);PropertyColorSwatch=WidgetTree->ConstructWidget<UBorder>();SwatchSize->SetContent(PropertyColorSwatch);ColorRow->AddChild(SwatchSize);PropertyPanel->AddChild(ColorRow);
 auto* Height=WidgetTree->ConstructWidget<USizeBox>();Height->SetHeightOverride(420);PropertyPanel->AddChild(Height);auto* Scroll=WidgetTree->ConstructWidget<UScrollBox>();Height->SetContent(Scroll);PropertyRows=WidgetTree->ConstructWidget<UVerticalBox>();Scroll->AddChild(PropertyRows);
}
// The property page's fixed words, said again after a language change (the rows go through RebuildPropertyRows).
void UOKCharacterController::RefreshPropertyFixedLabels(){
 for(const auto& Pair:PropertyFixedLabels)if(Pair.Value)Pair.Value->SetText(FText::FromString(OKReaderT(Pair.Key)));
 if(PropertySearch)PropertySearch->SetHintText(FText::FromString(OKReaderT(TEXT("reader.props.search"))));
 if(PropertyColorHex)PropertyColorHex->SetHintText(FText::FromString(OKReaderT(TEXT("reader.props.hex_hint"))));
}
void UOKCharacterController::OnOpenProperties(){
 if(MaterializeAppearance([](UOKCharacterController* G){G->OnOpenProperties();}))return;
 if(bPropertyBusy||bAppearanceBusy||bLoadInFlight||!Entries.IsValidIndex(SelectedIndex))return;
 if(PropertyPanel->GetVisibility()!=ESlateVisibility::Collapsed&&!EditorProperties.IsEmpty()){++PropertyGeneration;PropertyPanel->SetVisibility(ESlateVisibility::Collapsed);return;}
 if(!EditorProperties.IsEmpty()&&PropertySource==Entries[SelectedIndex].Path&&PropertyOutfit==OutfitIndex){PropertyPanel->SetVisibility(ESlateVisibility::Visible);RebuildPropertyControls();return;}
 PropertyPanel->SetVisibility(ESlateVisibility::Visible);++PropertyGeneration;PendingProperties.Reset();LiveRowStart.Reset();EditorProperties.Reset();bAccessoryMakerAdditions=false;PropertyRows->ClearChildren();PropertySource=Entries[SelectedIndex].Path;PropertyOutfit=OutfitIndex;
 const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Input=Folder/(FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".properties.png"));IFileManager::Get().MakeDirectory(*Folder,true);
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 if(!OpenedGameRoot.IsEmpty())AppearanceRoot=OpenedGameRoot;
 else if(auto* Root=UKKGameRoot::Get())AppearanceRoot=Root->Root;
 const auto& Ui=OKReaderUi::Active().Name;
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("properties"));R->SetStringField(TEXT("card"),Input);R->SetNumberField(TEXT("outfit"),OutfitIndex);
 R->SetBoolField(TEXT("maker_defaults"),Ui==TEXT("kk")||Ui==TEXT("kks"));
 bPropertyBusy=true;PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.reading"))));const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 RunAppearanceRequest(R,[Selection,Generation,Outfit](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error){G->bPropertyBusy=false;if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;if(!Data){G->PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.read_failed"))+Error));return;}for(auto V:Data->GetArrayField(TEXT("properties")))G->EditorProperties.Add(V->AsObject());G->EditorPropertyParents.Reset();for(auto V:Data->GetArrayField(TEXT("parents")))G->EditorPropertyParents.Add(V->AsObject());
  // Sections ok-extract does not know: named, never silently dropped (see EditorUnknownPluginSections).
  G->EditorUnknownPluginSections.Reset();const TArray<TSharedPtr<FJsonValue>>* Unknown=nullptr;
  G->bEditorUnknownPluginSectionsReported=Data->TryGetArrayField(TEXT("unknown_plugin_sections"),Unknown);
  G->EditorUnknownPluginSectionsCard=G->Entries.IsValidIndex(G->SelectedIndex)?G->Entries[G->SelectedIndex].Path:FString();G->EditorUnknownPluginSectionsOutfit=G->OutfitIndex;
  if(Unknown)for(auto V:*Unknown){const FString S=V->AsString();if(!S.IsEmpty())G->EditorUnknownPluginSections.Add(S);}
  G->bAccessoryMakerAdditions=Data->GetBoolField(TEXT("accessory_additions"));
  G->EditorClothesModels.Reset();
  const TSharedPtr<FJsonObject>* Models=nullptr;
  const TSharedPtr<FJsonObject>* Clothes=nullptr;
  if(Data->TryGetObjectField(TEXT("model"),Models)&&Models->IsValid()&&(*Models)->TryGetObjectField(TEXT("clothes"),Clothes))
   G->EditorClothesModels=*Clothes;
  G->RebuildPropertyControls();
  if(OKReaderUi::Active().Style.bMakerLayout&&G->AppearancePanel&&G->AppearanceTarget&&
   G->AppearancePanel->GetVisibility()!=ESlateVisibility::Collapsed)
   G->FillAppearanceTargets(G->AppearanceTarget->GetSelectedOption());
  if(!G->EditorUnknownPluginSections.IsEmpty())G->PropertyStatus->SetText(FText::FromString(
   OKReaderMsg(TEXT("reader.props.unknown_sections"),OKReaderArgs(
    TEXT("count"),G->EditorUnknownPluginSections.Num(),
    TEXT("names"),FString::Join(G->EditorUnknownPluginSections,TEXT("、"))))));},CardJob);
}
void UOKCharacterController::OnPropertySearch(const FText& Value){PropertyPage=0;RebuildPropertyControls();}
void UOKCharacterController::OnPropertyPrev(){PropertyPage=FMath::Max(0,PropertyPage-1);RebuildPropertyControls();}
void UOKCharacterController::OnPropertyNext(){PropertyPage=FMath::Min(FMath::Max(0,(PropertyMatches-1)/64),PropertyPage+1);RebuildPropertyControls();}
void UOKCharacterController::SetEditorProperty(const FString& Key,TSharedPtr<FJsonValue> Value){if(bPropertyBusy)return;
 auto Equal=[](const TSharedPtr<FJsonValue>& A,const TSharedPtr<FJsonValue>& B){if(!A.IsValid()||!B.IsValid()||A->Type!=B->Type)return false;if(A->Type==EJson::Number)return FMath::Abs(A->AsNumber()-B->AsNumber())<1.e-7;if(A->Type==EJson::Boolean)return A->AsBool()==B->AsBool();if(A->Type==EJson::String)return A->AsString()==B->AsString();return false;};
 TSharedPtr<FJsonValue> BaseValue;for(auto P:EditorProperties)if(P->GetStringField(TEXT("key"))==Key){BaseValue=P->Values[TEXT("value")];break;}
 // reader.property_change only for a value that changed: the page writes every row's value back when it is built.
 {const TSharedPtr<FJsonValue>* Was=PendingProperties.Find(Key);if(!Equal(Was?*Was:BaseValue,Value))OKReaderMods::PropertyChanged(this,Key);}
 const bool Same=Equal(BaseValue,Value);
 // A number she can show at once is shown and saved behind her (OKGalleryLiveEdit.cpp); only the rest waits for 套用, which
 // opens the card again.
 if(!Same&&BaseValue.IsValid()&&BaseValue->Type==EJson::Number&&Value->Type==EJson::Number&&!PendingProperties.Contains(Key)&&TryLiveEdit(Key,Value->AsNumber(),true)){
  RefreshPropertyColor();PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.applied"))));return;}
 if(!Same&&LiveBodyRow(Key,Value)){RefreshPropertyColor();return;}	// a switch of her body: on her already, and saved behind it
 if(Same)PendingProperties.Remove(Key);else PendingProperties.Add(Key,Value);RefreshPropertyColor();PropertyStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.props.changed"),OKReaderArgs(TEXT("count"),PendingProperties.Num()))));}
TSharedPtr<FJsonValue> UOKCharacterController::LiveLoadedValue(const FString& Key) const{
 for(const auto& P:EditorProperties)if(P->GetStringField(TEXT("key"))==Key){if(const auto Loaded=P->Values.FindRef(TEXT("live_loaded")))return Loaded;break;}
 return LiveRowStart.FindRef(Key);
}
void UOKCharacterController::OnResetProperties(){if(bPropertyBusy)return;PendingProperties.Reset();
 TArray<TPair<FString,TSharedPtr<FJsonValue>>> Back;
 for(const auto& P:EditorProperties)if(const TSharedPtr<FJsonValue> Loaded=P->Values.FindRef(TEXT("live_loaded")))Back.Emplace(P->GetStringField(TEXT("key")),Loaded);
 for(const auto& Was:TMap<FString,TSharedPtr<FJsonValue>>(LiveRowStart))if(!Back.ContainsByPredicate([&](const auto& One){return One.Key==Was.Key;}))Back.Emplace(Was.Key,Was.Value);
 for(const auto& One:Back)SetEditorProperty(One.Key,One.Value);
 RebuildPropertyControls();}
FString UOKCharacterController::RevertToLoaded(){
 if(bPropertyBusy||bAppearanceBusy||bLoadInFlight||bAnimationPreparing)return OKReaderT(TEXT("reader.props.busy_retry"));
 if(!Entries.IsValidIndex(SelectedIndex))return OKReaderT(TEXT("reader.props.no_card"));
 const double Now=FPlatformTime::Seconds();
 // 第一次按只武裝：這一步會丟掉尚未存檔的修改，而按鈕按錯是很容易的事。
 if(RevertArmedAt<=0||Now-RevertArmedAt>8.){RevertArmedAt=Now;return OKReaderT(TEXT("reader.props.revert_confirm"));}
 RevertArmedAt=0;
 DropLiveEdits();
 PendingProperties.Reset();EditorProperties.Reset();PropertySource.Empty();PropertyOutfit=INDEX_NONE;
 // SelectIndex 讀的是 CardSources 記著的原始路徑，並把 Entries 的路徑與 bIndependentCards 一起還原；
 // 套用過的那些工作卡就此不再被指到（它們留在工作資料夾裡，和平常一樣）。
 PreviewResourceSignature.Empty();
 SelectIndex(SelectedIndex);
 OnLoad3D();
 return FString();
}

void UOKCharacterController::ResetEditorProperty(const FString& Key){if(bPropertyBusy)return;PendingProperties.Remove(Key);if(const auto Loaded=LiveLoadedValue(Key))SetEditorProperty(Key,Loaded);RebuildPropertyControls();}

void UOKCharacterController::OnPropertySlot(FString Option,ESelectInfo::Type SelectionType){
 if(SelectionType==ESelectInfo::Direct)return;
 PropertySlotFilter=PropertySlotPrefixes.FindRef(Option);	// 「全部」沒有前綴，FindRef 回空字串
 PropertyPage=0;
 RebuildPropertyControls();
}

/// 這一頁的列裡有哪些部位／欄位。鍵長這樣：`clothes.parts.<i>.…`、`accessory.parts.<i>.…`；
/// 名字取那一列標籤的第一截（「上衣／花紋 1／紅」→「上衣」），所以三語都跟著文字表走。
void UOKCharacterController::RebuildPropertySlots(){
 if(!PropertySlotCombo)return;
 const FString Previous=PropertySlotFilter;
 PropertySlotPrefixes.Reset();PropertySlotCombo->ClearOptions();
 TMap<FString,FString> Names;	// 前綴 → 名字
 for(auto P:EditorProperties){
  if(!PropertyInScope(P))continue;
  const FString Key=P->GetStringField(TEXT("key"));
  // A slot that only MoreAccessories' XML holds (PropertyInScope lets its rows in, B6) is a part of its own here too,
  // named like the others, so 配件欄 21 can be picked on a card that keeps it the old way.
  if(Key.StartsWith(TEXT("plugins.MoreAccessories."))){
   const int32 At=Key.Find(TEXT(".xml."));const FString Rest=At==INDEX_NONE?FString():Key.Mid(At+5);int32 Dot;
   if(Rest.FindChar(TEXT('.'),Dot)&&Rest.Left(Dot).IsNumeric()&&!BaseAccessorySlots.Contains(FCString::Atoi(*Rest.Left(Dot)))){
    const FString Prefix=Key.Left(At+5+Dot);
    if(!Names.Contains(Prefix)){auto A=MakeShared<FJsonObject>();A->SetNumberField(TEXT("n"),FCString::Atoi(*Rest.Left(Dot))+1);Names.Add(Prefix,OKReaderMsg(TEXT("reader.appearance.accessory_slot_extra"),A));}
   }
   continue;
  }
  for(const TCHAR* Section:{TEXT("clothes.parts."),TEXT("accessory.parts.")}){
   if(!Key.StartsWith(Section))continue;
   const FString Rest=Key.Mid(FCString::Strlen(Section));
   int32 Dot;if(!Rest.FindChar(TEXT('.'),Dot))continue;
   const FString Number=Rest.Left(Dot);if(Number.IsEmpty()||!Number.IsNumeric())continue;
   const FString Prefix=FString(Section)+Number;
   if(Names.Contains(Prefix))break;
   // 名字用原作的部位名（上衣／下裝／…、配件欄 N），不要拿屬性標籤的第一截 ——
   // 那一截是「衣物」，九個部位全都叫「衣物」（2026-12-18 第一版就是這樣，選單變成「衣物 1…8」）。
   const bool bClothes=FCString::Strcmp(Section,TEXT("clothes.parts."))==0;
   static const TCHAR* ClothesIds[]={TEXT("reader.appearance.part_top"),TEXT("reader.appearance.part_bottom"),TEXT("reader.appearance.part_bra"),TEXT("reader.appearance.part_shorts"),TEXT("reader.appearance.part_gloves"),TEXT("reader.appearance.part_pantyhose"),TEXT("reader.appearance.part_socks"),TEXT("reader.appearance.part_shoes_inner"),TEXT("reader.appearance.part_shoes_outer")};
   const int32 SlotNo=FCString::Atoi(*Number);
   FString Name;
   if(bClothes)Name=(SlotNo>=0&&SlotNo<=8)?OKReaderT(ClothesIds[SlotNo]):FString();
   else{auto A=MakeShared<FJsonObject>();A->SetNumberField(TEXT("n"),SlotNo+1);Name=OKReaderMsg(TEXT("reader.appearance.accessory_slot"),A);}
   Names.Add(Prefix,Name.IsEmpty()?Prefix:Name);
   break;
  }
 }
 if(Names.IsEmpty()){PropertySlotCombo->SetVisibility(ESlateVisibility::Collapsed);PropertySlotFilter.Empty();return;}
 PropertySlotCombo->SetVisibility(ESlateVisibility::Visible);
 TArray<FString> Prefixes;Names.GetKeys(Prefixes);Prefixes.Sort([](const FString& A,const FString& B){
  // `parts.10` 要排在 `parts.9` 後面：比數字，不比字串。
  auto Num=[](const FString& S){int32 Dot;return S.FindLastChar(TEXT('.'),Dot)?FCString::Atoi(*S.Mid(Dot+1)):0;};
  return Num(A)<Num(B);
 });
 const FString All=OKReaderT(TEXT("reader.props.slot_all"));
 PropertySlotCombo->AddOption(All);
 FString ShownSlot=All;
 for(const FString& Prefix:Prefixes){
  FString Option=Names[Prefix];
  // 同名的兩欄（配件常常好幾欄都叫「頭飾」）後面帶上欄號，不然選了也不知道選到哪一欄。
  if(PropertySlotPrefixes.Contains(Option)){int32 Dot;Prefix.FindLastChar(TEXT('.'),Dot);Option+=FString::Printf(TEXT(" %s"),*Prefix.Mid(Dot+1));}
  PropertySlotPrefixes.Add(Option,Prefix);
  PropertySlotCombo->AddOption(Option);
  if(Prefix==Previous)ShownSlot=Option;
 }
 if(ShownSlot==All)PropertySlotFilter.Empty();
 PropertySlotCombo->SetSelectedOption(ShownSlot);
}

FColor UOKCharacterController::EditorColour(const FString& Prefix) const{
 uint8 Channels[4]={0,0,0,255};
 for(int32 I=0;I<4;++I){
  const FString Key=FString::Printf(TEXT("%s.%d"),*Prefix,I);
  double Value=I==3?1.:0.;
  if(const TSharedPtr<FJsonValue>* V=PendingProperties.Find(Key))Value=(*V)->AsNumber();
  else for(auto P:EditorProperties)if(P->GetStringField(TEXT("key"))==Key){Value=P->GetNumberField(TEXT("value"));break;}
  Channels[I]=uint8(FMath::RoundToInt(FMath::Clamp(Value,0.,1.)*255.));
 }
 return FColor(Channels[0],Channels[1],Channels[2],Channels[3]);
}

void UOKCharacterController::ToggleColourPicker(const FString& Prefix){
 if(bPropertyBusy)return;
 TickColourPicker(true);
 PropertyColorOpen=PropertyColorOpen==Prefix?FString():Prefix;
 RebuildPropertyControls();
}

/// 拖動中只動畫面：色塊與 #碼。待套用的修改由 TickColourPicker 在停下來之後寫，
/// 因為每一下都寫會對每個 mod 廣播一次 property_change，而拖一次有上百下。
void UOKCharacterController::ColourPickerDragged(const FString& Prefix){
 if(Prefix!=PropertyColorOpen||OpenColourSliders.Num()!=3)return;
 float H=0,S=0,V=0;
 for(auto Slider:OpenColourSliders)if(Slider){if(Slider->Channel==0)H=Slider->GetValue();else if(Slider->Channel==1)S=Slider->GetValue();else V=Slider->GetValue();}
 const FLinearColor Linear=FLinearColor(H*360.f,S,V).HSVToLinearRGB();
 const FColor Now=EditorColour(Prefix);
 const FColor Shown=FLinearColor(Linear.R,Linear.G,Linear.B,Now.A/255.f).ToFColor(true);
 if(OpenColourSwatch)OpenColourSwatch->SetBrushTintColor(FSlateColor(FLinearColor::FromSRGBColor(Shown)));
 if(OpenColourHex)OpenColourHex->SetText(FText::FromString(TEXT("#")+Shown.ToHex()));
 // On her while the hand moves, where it can be; the write below makes it the row's value.
 if(PendingProperties.IsEmpty()){
  const uint8 Rgb[3]={Shown.R,Shown.G,Shown.B};TArray<TPair<FString,double>> Live;
  for(int32 I=0;I<3;++I)Live.Emplace(FString::Printf(TEXT("%s.%d"),*Prefix,I),Rgb[I]/255.);
  TryLiveEdits(Live,false);
 }
 ColourDragAt=FPlatformTime::Seconds();
}

/// 停了 0.2 秒才把那一組的四個通道寫進待套用的修改（放開滑鼠這件事從 DreamGUI 這邊看不到：
/// 它只把值丟進 UMG 的 OnValueChanged，沒有 capture end，2026-12-18）。
void UOKCharacterController::TickColourPicker(bool bFlush){
 if(ColourDragAt<=0||(!bFlush&&FPlatformTime::Seconds()-ColourDragAt<.2))return;
 ColourDragAt=0;
 if(PropertyColorOpen.IsEmpty()||!OpenColourHex)return;
 SetEditorColourHex(PropertyColorOpen,OpenColourHex->GetText().ToString(),false);
}

void UOKCharacterController::ResetEditorColour(const FString& Prefix){
 if(bPropertyBusy)return;
 const bool bMakerClothes=OKReaderUi::Active().Style.bMakerLayout&&!PropertyScope.IsEmpty()&&Prefix.StartsWith(TEXT("clothes.parts."));
 for(int32 I=0;I<4;++I){
  const FString Key=FString::Printf(TEXT("%s.%d"),*Prefix,I);
  double Default;
  const TSharedPtr<FJsonObject>* Row=bMakerClothes?EditorProperties.FindByPredicate([&Key](const auto& P){return P->GetStringField(TEXT("key"))==Key;}):nullptr;
  if(Row&&(*Row)->TryGetNumberField(TEXT("maker_default"),Default))SetEditorProperty(Key,MakeShared<FJsonValueNumber>(Default));
  else{PendingProperties.Remove(Key);if(const auto Loaded=LiveLoadedValue(Key))SetEditorProperty(Key,Loaded);}
 }
 RebuildPropertyControls();
}

void UOKCharacterController::SetEditorColourHex(const FString& Prefix,const FString& Text,bool bRebuild){
 if(bPropertyBusy)return;
 FString Hex=Text.TrimStartAndEnd();Hex.RemoveFromStart(TEXT("#"));
 if(Hex.Len()!=6&&Hex.Len()!=8){PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.hex_len"))));if(bRebuild)RebuildPropertyControls();return;}
 for(TCHAR C:Hex)if(!FChar::IsHexDigit(C)){PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.hex_chars"))));if(bRebuild)RebuildPropertyControls();return;}
 const FColor C=FColor::FromHex(Hex);const uint8 Values[4]={C.R,C.G,C.B,C.A};
 // 六碼不動透明度：卡片上大部分顏色的 A 是 1，打六碼的人沒有在說「把它變透明」。
 const bool bMakerClothes=OKReaderUi::Active().Style.bMakerLayout&&Prefix.StartsWith(TEXT("clothes.parts."));
 for(int32 I=0;I<(!bMakerClothes&&Hex.Len()==8?4:3);++I)SetEditorProperty(FString::Printf(TEXT("%s.%d"),*Prefix,I),MakeShared<FJsonValueNumber>(Values[I]/255.));
 if(bRebuild)RebuildPropertyControls();
}
void UOKCharacterController::OnPropertyColorTarget(FString Option,ESelectInfo::Type SelectionType){PropertyColorKey=PropertyColorLabels.FindRef(Option);RefreshPropertyColor();}
void UOKCharacterController::RefreshPropertyColor(){
 auto* Keys=PropertyColorGroups.Find(PropertyColorKey);if(!Keys||Keys->Num()!=4)return;uint8 Channels[4]={0,0,0,255};
 for(int32 I=0;I<4;++I){double Value=I==3?1.:0.;if(auto* V=PendingProperties.Find((*Keys)[I]))Value=(*V)->AsNumber();else for(auto P:EditorProperties)if(P->GetStringField(TEXT("key"))==(*Keys)[I]){Value=P->GetNumberField(TEXT("value"));break;}Channels[I]=FMath::RoundToInt(FMath::Clamp(Value,0.,1.)*255.);}
 const FColor C(Channels[0],Channels[1],Channels[2],Channels[3]);PropertyColorHex->SetText(FText::FromString(TEXT("#")+C.ToHex()));PropertyColorSwatch->SetBrushColor(FLinearColor::FromSRGBColor(C));
}
void UOKCharacterController::OnPropertyColorHex(const FText& Text,ETextCommit::Type CommitType){
 if(CommitType!=ETextCommit::OnEnter||bPropertyBusy)return;FString Hex=Text.ToString().TrimStartAndEnd();Hex.RemoveFromStart(TEXT("#"));if(Hex.Len()!=6&&Hex.Len()!=8){PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.hex_len"))));return;}for(TCHAR C:Hex)if(!FChar::IsHexDigit(C)){PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.hex_chars"))));return;}
 auto* Keys=PropertyColorGroups.Find(PropertyColorKey);if(!Keys||Keys->Num()!=4)return;const TArray<FString> Copy=*Keys;const FColor C=FColor::FromHex(Hex);const uint8 Values[4]={C.R,C.G,C.B,C.A};for(int32 I=0;I<(Hex.Len()==8?4:3);++I)SetEditorProperty(Copy[I],MakeShared<FJsonValueNumber>(Values[I]/255.));RebuildPropertyControls();
}
void UOKCharacterController::RebuildPropertyControls(){
 if(!PropertyRows||bPropertyBusy)return;++PropertyGeneration;PropertyRows->ClearChildren();const FString Search=PropertySearch->GetText().ToString();int32 Count=0;
 const FString PreviousColor=PropertyColorKey;PropertyColorGroups.Reset();PropertyColorLabels.Reset();PropertyColorTarget->ClearOptions();PropertyColorKey=PreviousColor;TMap<FString,FString> GroupLabels;
 for(auto P:EditorProperties)if(PropertyInScope(P)&&P->GetStringField(TEXT("kind"))==TEXT("color")){const FString Key=P->GetStringField(TEXT("key"));FString Prefix;const int32 Index=ColourChannelOf(Key,Prefix);if(Index==INDEX_NONE)continue;auto& Keys=PropertyColorGroups.FindOrAdd(Prefix);Keys.SetNum(4);Keys[Index]=Key;FString L=PropertyLabel(P);int32 Slash;if(L.FindLastChar(TEXT('／'),Slash))L=L.Left(Slash);GroupLabels.Add(Prefix,L);}
 TArray<FString> ColorKeys;PropertyColorGroups.GetKeys(ColorKeys);ColorKeys.Sort();FString CurrentOption;for(const FString& Key:ColorKeys){const auto& Keys=PropertyColorGroups[Key];if(Keys.Num()!=4||Keys.Contains(FString()))continue;const FString L=GroupLabels[Key];PropertyColorLabels.Add(L,Key);PropertyColorTarget->AddOption(L);if(Key==PropertyColorKey)CurrentOption=L;}if(CurrentOption.IsEmpty()&&PropertyColorTarget->GetOptionCount()>0)CurrentOption=PropertyColorTarget->GetOptionAtIndex(0);PropertyColorTarget->SetSelectedOption(CurrentOption);OnPropertyColorTarget(CurrentOption,ESelectInfo::Direct);
 // 一組顏色一列：紅綠藍透明度四條數值合成「色塊＋#碼」。`.1`／`.2`／`.3` 那三條不再各佔一列，
 // 數列數與分頁的時候也要一起跳過，不然 64 列一頁會留下空洞（2026-12-18 走查：頭髮頁 192 列裡
 // 一半以上是顏色通道，人要調的是「顏色」不是「紅色的 0.88」）。
 // 四個通道沒湊齊的那種（少一條的卡）照舊一條一條顯示 —— 合不起來就不要假裝合得起來。
 auto ColourGroupOf=[this](const TSharedPtr<FJsonObject>& P,int32& Index)->FString{
  Index=INDEX_NONE;
  if(P->GetStringField(TEXT("kind"))!=TEXT("color"))return FString();
  const FString Key=P->GetStringField(TEXT("key"));FString Prefix;Index=ColourChannelOf(Key,Prefix);
  if(Index==INDEX_NONE)return FString();
  const TArray<FString>* Keys=PropertyColorGroups.Find(Prefix);
  if(!Keys||Keys->Num()!=4||Keys->Contains(FString())){Index=INDEX_NONE;return FString();}
  return Prefix;
 };
 auto MergedAway=[&ColourGroupOf](const TSharedPtr<FJsonObject>& P){int32 Index;return !ColourGroupOf(P,Index).IsEmpty()&&Index>0;};
 RebuildPropertySlots();
 // 篩選掉不屬於選中部位的列（選「全部」時 PropertySlotFilter 是空的，什麼都不掉）。
 auto OutOfSlot=[this](const TSharedPtr<FJsonObject>& P){return !PropertySlotFilter.IsEmpty()&&!P->GetStringField(TEXT("key")).StartsWith(PropertySlotFilter+TEXT("."));};
 PropertyMatches=0;for(auto P:EditorProperties)if(PropertyInScope(P)&&!MergedAway(P)&&!OutOfSlot(P)&&(Search.IsEmpty()||PropertyLabel(P).Contains(Search)||P->GetStringField(TEXT("key")).Contains(Search)))++PropertyMatches;
 PropertyPage=FMath::Clamp(PropertyPage,0,FMath::Max(0,(PropertyMatches-1)/64));
 // A plugin's rows (plugins.<id>.*, ok-extract plugins.rs) under a heading: its section's title (group_id, a text id of
 // the reader's language) and how many rows it has here, an ICU message (reader.properties.plugin_group_rows).
 TMap<FString,int32> GroupRows;for(auto P:EditorProperties){FString GroupId;if(PropertyInScope(P)&&P->TryGetStringField(TEXT("group_id"),GroupId)&&!GroupId.IsEmpty())++GroupRows.FindOrAdd(GroupId);}
 FString ShownGroup;
 for(auto P:EditorProperties){const FString Key=P->GetStringField(TEXT("key")),Label=PropertyLabel(P),Kind=P->GetStringField(TEXT("kind"));if(!PropertyInScope(P))continue;if(MergedAway(P)||OutOfSlot(P))continue;if(!Search.IsEmpty()&&!Label.Contains(Search)&&!Key.Contains(Search))continue;const int32 Match=Count++;if(Match<PropertyPage*64||Match>=(PropertyPage+1)*64)continue;
  int32 ChannelIndex=INDEX_NONE;const FString ColourPrefix=ColourGroupOf(P,ChannelIndex);
  if(FString GroupId;P->TryGetStringField(TEXT("group_id"),GroupId)&&!GroupId.IsEmpty()&&GroupId!=ShownGroup){
   ShownGroup=GroupId;auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("group"),OKReaderT(GroupId));Args->SetNumberField(TEXT("count"),GroupRows.FindRef(GroupId));
   FString Heading=OKReaderMsg(TEXT("reader.properties.plugin_group_rows"),Args);if(Heading==TEXT("reader.properties.plugin_group_rows"))Heading=OKReaderT(GroupId);
   auto* Header=WidgetTree->ConstructWidget<UTextBlock>();Header->SetText(FText::FromString(Heading));Header->SetToolTipText(FText::FromString(GroupId));Header->SetFont(FCoreStyle::GetDefaultFontStyle("Bold",15));PropertyRows->AddChild(Header);}
  // 合起來的那一列：標籤去掉「／紅」那一截（四個通道共用一個名字）。
  const FString ShownLabel=[&]{if(ColourPrefix.IsEmpty())return Label;FString L=Label;int32 Slash;if(L.FindLastChar(TEXT('／'),Slash))L=L.Left(Slash);return L;}();
  const bool bMakerTiling=OKReaderUi::Active().Style.bMakerLayout&&Key.StartsWith(TEXT("clothes.parts."))&&Key.Contains(TEXT(".tiling."));
  const bool bMakerTransform=!PropertyScope.IsEmpty()&&(bMakerTiling||(OKReaderUi::Active().Name==TEXT("kks")&&IsKksMakerTransform(Key)));
  auto* Row=WidgetTree->ConstructWidget<UHorizontalBox>();auto* Text=WidgetTree->ConstructWidget<UTextBlock>();Text->SetText(FText::FromString(ShownLabel));Text->SetAutoWrapText(true);Text->SetToolTipText(FText::FromString(Key));Text->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));Row->AddChildToHorizontalBox(Text)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
  auto V=PendingProperties.Contains(Key)?PendingProperties[Key]:P->Values[TEXT("value")];
  auto* Width=WidgetTree->ConstructWidget<USizeBox>();Width->SetWidthOverride(130);Row->AddChild(Width);
  if(!ColourPrefix.IsEmpty())
  {
   // 色塊＋#碼：色塊是那一組現在的顏色，框裡打 `#RRGGBB` 或 `#RRGGBBAA` 按 Enter 寫回四個通道。
   const FColor Now=EditorColour(ColourPrefix);
   auto* Col=WidgetTree->ConstructWidget<UHorizontalBox>();Width->SetWidthOverride(190);Width->SetContent(Col);
   auto* Swatch=WidgetTree->ConstructWidget<UImage>();Swatch->SetDesiredSizeOverride(FVector2D(22,22));
   Swatch->SetBrushTintColor(FSlateColor(FLinearColor::FromSRGBColor(Now)));
   // 色塊是一顆按鈕：按下去那一列底下長出色盤（色相／彩度／明度）。再按一次收起來。
   auto* SwatchButton=WidgetTree->ConstructWidget<UOKPropertySwatch>();SwatchButton->Owner=this;SwatchButton->Prefix=ColourPrefix;
   SwatchButton->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.props.swatch_tip"))));
   SwatchButton->OnClicked.AddDynamic(SwatchButton,&UOKPropertySwatch::Toggle);
   SwatchButton->AddChild(Swatch);
   if(auto* SwatchSlot=Col->AddChildToHorizontalBox(SwatchButton)){SwatchSlot->SetPadding(FMargin(0,0,6,0));SwatchSlot->SetVerticalAlignment(VAlign_Center);}
   if(ColourPrefix==PropertyColorOpen){OpenColourSwatch=Swatch;OpenColourSliders.Reset();}
   auto* Hex=WidgetTree->ConstructWidget<UOKPropertyColorHex>();Hex->Owner=this;Hex->Prefix=ColourPrefix;Hex->Generation=PropertyGeneration;
   Hex->SetText(FText::FromString(TEXT("#")+Now.ToHex()));
   Hex->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.props.hex_hint"))));
   Hex->OnTextCommitted.AddDynamic(Hex,&UOKPropertyColorHex::Committed);
   if(auto* HexSlot=Col->AddChildToHorizontalBox(Hex))HexSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
   if(ColourPrefix==PropertyColorOpen)OpenColourHex=Hex;
  }
  else if(Kind==TEXT("bool")){auto* Toggle=WidgetTree->ConstructWidget<UOKPropertyToggle>();Toggle->Owner=this;Toggle->Key=Key;Toggle->Generation=PropertyGeneration;Toggle->SetIsChecked(V->AsBool());Toggle->OnCheckStateChanged.AddDynamic(Toggle,&UOKPropertyToggle::Changed);Width->SetContent(Toggle);}
  else if(Kind==TEXT("choice")){auto* Choice=WidgetTree->ConstructWidget<UOKPropertyChoice>();Choice->Owner=this;Choice->Key=Key;Choice->Generation=PropertyGeneration;const TArray<TSharedPtr<FJsonValue>>* Options=nullptr;const TArray<TSharedPtr<FJsonValue>>* Mask=nullptr;
   if(OKReaderUi::Active().Style.bMakerLayout&&!PropertyScope.IsEmpty())P->TryGetArrayField(TEXT("maker_options"),Mask);
   if(P->TryGetArrayField(TEXT("options"),Options))for(auto O:*Options){
    const auto Option=O->AsObject();const FString Value=Option->GetStringField(TEXT("value")),L=PropertyLabel(Option);
    const int32 Index=FCString::Atoi(*Value);
    if(Mask&&Mask->IsValidIndex(Index)&&!(*Mask)[Index]->AsBool())continue;
    Choice->Values.Add(Value);Choice->AddOption(L);if(Value==V->AsString())Choice->SetSelectedOption(L);
   }
   Choice->OnSelectionChanged.AddDynamic(Choice,&UOKPropertyChoice::Selected);Width->SetWidthOverride(220);Width->SetContent(Choice);}
  else if(Kind==TEXT("parent")){auto* Col=WidgetTree->ConstructWidget<UVerticalBox>();Width->SetContent(Col);auto* Input=WidgetTree->ConstructWidget<UOKPropertyParent>();Input->Owner=this;Input->Key=Key;Input->Generation=PropertyGeneration;Input->SetText(FText::FromString(V->AsString()));Input->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.props.rig_hint"))));Input->OnTextCommitted.AddDynamic(Input,&UOKPropertyParent::Committed);Col->AddChild(Input);auto* Choice=WidgetTree->ConstructWidget<UOKPropertyParentChoice>();Choice->Input=Input;for(auto ParentOption:EditorPropertyParents){const FString K=ParentOption->GetStringField(TEXT("key")),L=PropertyLabel(ParentOption);Choice->Keys.Add(K);Choice->AddOption(L);if(K==V->AsString())Choice->SetSelectedOption(L);}Choice->OnSelectionChanged.AddDynamic(Choice,&UOKPropertyParentChoice::Selected);Col->AddChild(Choice);}
  else
  {
   auto* Input=WidgetTree->ConstructWidget<UOKPropertyInput>();
   Input->Owner=this;Input->Key=Key;Input->Generation=PropertyGeneration;
   Input->DisplayScale=bMakerTransform?100.f:1.f;
   Input->SetMinValue(bMakerTransform||Kind==TEXT("color")?0.f:-1000000.f);
   Input->SetMaxValue(bMakerTransform?100.f:Kind==TEXT("color")?1.f:1000000.f);
   Input->SetDelta(bMakerTransform?1.f:.01f);
   Input->SetValue(V->AsNumber()*Input->DisplayScale);
   Input->OnValueChanged.AddDynamic(Input,&UOKPropertyInput::Changed);
   Width->SetContent(Input);
  }
  auto* Reset=WidgetTree->ConstructWidget<UOKPropertyReset>();Reset->Owner=this;Reset->Key=Key;Reset->ColourPrefix=ColourPrefix;
  double NativeDefault=0.0;
  const bool bClothesDefault=OKReaderUi::Active().Style.bMakerLayout&&!PropertyScope.IsEmpty()&&Key.StartsWith(TEXT("clothes.parts."))&&P->TryGetNumberField(TEXT("maker_default"),NativeDefault);
  if(bClothesDefault&&ColourPrefix.IsEmpty())Reset->MakerDefault=NativeDefault;
  else if(bMakerTransform&&!Key.StartsWith(TEXT("clothes.parts.")))Reset->MakerDefault=.5f;
  const bool bMakerReset=bClothesDefault||Reset->MakerDefault.IsSet();
  auto* ResetText=WidgetTree->ConstructWidget<UTextBlock>();ResetText->SetText(FText::FromString(OKReaderT(bMakerReset?TEXT("reader.ctl.reset"):TEXT("reader.props.undo"))));Reset->SetContent(ResetText);
  if(!bMakerReset)Reset->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.props.undo_tip"))));
  Reset->OnClicked.AddDynamic(Reset,&UOKPropertyReset::Reset);Row->AddChild(Reset);PropertyRows->AddChild(Row);
  // 開著色盤的那一列：底下三條滑桿（色相／彩度／明度）。拖的時候只改色塊與 #碼。
  if(!ColourPrefix.IsEmpty()&&ColourPrefix==PropertyColorOpen)
  {
   const FLinearColor Hsv=FLinearColor(EditorColour(ColourPrefix)).LinearRGBToHSV();
   const float Start[3]={Hsv.R/360.f,Hsv.G,Hsv.B};
   static const TCHAR* Ids[3]={TEXT("reader.props.hue"),TEXT("reader.props.saturation"),TEXT("reader.props.value")};
   for(int32 Channel=0;Channel<3;++Channel)
   {
    auto* PickRow=WidgetTree->ConstructWidget<UHorizontalBox>();
    auto* Name=WidgetTree->ConstructWidget<UTextBlock>();Name->SetText(FText::FromString(OKReaderT(Ids[Channel])));Name->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",13));
    if(auto* NameSlot=PickRow->AddChildToHorizontalBox(Name))NameSlot->SetPadding(FMargin(18,0,8,0));
    auto* Slider=WidgetTree->ConstructWidget<UOKPropertyColorSlider>();Slider->Owner=this;Slider->Prefix=ColourPrefix;Slider->Channel=Channel;
    Slider->SetMinValue(0.f);Slider->SetMaxValue(1.f);Slider->SetValue(FMath::Clamp(Start[Channel],0.f,1.f));
    Slider->OnValueChanged.AddDynamic(Slider,&UOKPropertyColorSlider::Changed);
    if(auto* SliderSlot=PickRow->AddChildToHorizontalBox(Slider))SliderSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
    OpenColourSliders.Add(Slider);
    PropertyRows->AddChild(PickRow);
   }
  }
 }
 PropertyPageText->SetText(FText::FromString(OKReaderMsg(TEXT("reader.props.page_of"),OKReaderArgs(TEXT("page"),PropertyPage+1,TEXT("total"),FMath::Max(1,(PropertyMatches+63)/64)))));
 PropertyStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.props.matched"),OKReaderArgs(TEXT("count"),Count,TEXT("total"),EditorProperties.Num()))));
}
void UOKCharacterController::OnApplyProperties(){
 TickColourPicker(true);
 if(bPropertyBusy||bAppearanceBusy||bLoadInFlight||bAnimationPreparing||PendingProperties.IsEmpty()||!Entries.IsValidIndex(SelectedIndex))return;
 if(PropertySource!=Entries[SelectedIndex].Path||PropertyOutfit!=OutfitIndex){PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.switched"))));return;}
 const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Id=FGuid::NewGuid().ToString(EGuidFormats::Digits),Input=Folder/(Id+TEXT(".input.png")),Output=Folder/(Id+TEXT(".png"));
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 TArray<TSharedPtr<FJsonValue>> Edits;bool bMaterials=false;for(auto& E:PendingProperties){auto V=MakeShared<FJsonObject>();V->SetStringField(TEXT("key"),E.Key);V->SetField(TEXT("value"),E.Value);
  // A Material Editor value: whose material it is (IsLooksEdit).
  if(E.Key.StartsWith(TEXT("plugins.MaterialEditor."))){bMaterials=true;double Object=0;
   if(const auto* Row=EditorProperties.FindByPredicate([&E](const auto& P){return P->GetStringField(TEXT("key"))==E.Key;}))if((*Row)->TryGetNumberField(TEXT("object"),Object))V->SetNumberField(TEXT("object"),Object);}
  Edits.Add(MakeShared<FJsonValueObject>(V));}
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("properties_apply"));R->SetStringField(TEXT("card"),Input);R->SetStringField(TEXT("output"),Output);R->SetStringField(TEXT("resources"),OKPortableSplitResources());R->SetNumberField(TEXT("outfit"),OutfitIndex);R->SetArrayField(TEXT("edits"),Edits);
 // 原作卡的預覽只寫出改好的卡（見 OKGalleryAppearance.cpp 的同一條註解：退回 portable::shared 等於每套服裝各開一次整張卡）。
 const bool bRawPreview=!bIndependentCards;
 if(bRawPreview)R->SetBoolField(TEXT("raw_card"),true);
 // A staged hair main colour carries the original's whole action with it (every slot, the gradient, the outline and
 // the gloss, as the four settings say). The staged rows go along and win over the action's own fields, so the colour
 // the person is looking at is the colour that lands; the rest of what the original writes comes from the action.
 LoadHairColourSettings();
 const TArray<TSharedPtr<FJsonValue>> HairOps=HairColourOpsForStagedEdits();
 if(!HairOps.IsEmpty())R->SetArrayField(TEXT("ops"),HairOps);
 int32 Scope=0;const bool bLooks=IsLooksEdit(R,Scope);const FString Before=Entries[SelectedIndex].Path;
 if(bLooks&&DeferForLiveEdits([](UOKCharacterController* G,const FString& Error){if(Error.IsEmpty())G->OnApplyProperties();}))return;
 bPropertyBusy=true;bAppearanceBusy=true;PropertyPanel->SetIsEnabled(false);if(ShapePanel)ShapePanel->SetIsEnabled(false);PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.making"))));const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;const bool bActionApplied=!HairOps.IsEmpty();
 bLooksWriting=bLooks;if(!bLooksBusy)LooksReplay.Reset();
 RunAppearanceRequest(R,[Selection,Generation,Outfit,Output,CardJob,bActionApplied,bRawPreview,bLooks,Scope,Before,bMaterials](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Failure){G->bLooksWriting=false;G->bPropertyBusy=false;G->bAppearanceBusy=false;G->PropertyPanel->SetIsEnabled(true);if(G->ShapePanel)G->ShapePanel->SetIsEnabled(true);if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;
  if(!Data){G->PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.make_failed"))+Failure));return;}
  if(bActionApplied)G->EditorProperties.Reset();	// the action wrote fields no staged row asked for: read them back rather than show stale ones
  else for(auto P:G->EditorProperties)if(auto* V=G->PendingProperties.Find(P->GetStringField(TEXT("key")))){P->SetField(TEXT("value"),*V);P->RemoveField(TEXT("live_loaded"));}
  G->PendingProperties.Reset();G->Selected=MoveTemp(CardJob->Card);G->SetWorkingCardPath(Output);G->PropertySource=Output;if(!bRawPreview)G->bIndependentCards=true;G->PreviewResourceSignature.Empty();if(bLooks)G->ShowEditedLooks(Before,Scope,bMaterials);else G->OnLoad3D();G->PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.applied"))));
 },CardJob,bLooks);
}
namespace { constexpr const TCHAR* HairColourSection=TEXT("OpenKoikatsu.HairEditor"); }

// Where the reader's other display settings live (GConfig, GGameUserSettingsIni under Saved/): one place for the
// reader's settings, not a file of our own. Saved/ is discardable -- clearing it returns these to the original's
// defaults, which are all four on.
void UOKCharacterController::LoadHairColourSettings()
{
 for(const TPair<const TCHAR*,bool*> Pair:{TPair<const TCHAR*,bool*>(TEXT("HairSameSetting"),&bHairSameSetting),
   {TEXT("HairAutoSetting"),&bHairAutoSetting},{TEXT("HairOutlineSetting"),&bHairOutlineSetting},{TEXT("HairGlossSetting"),&bHairGlossSetting}})
  GConfig->GetBool(HairColourSection,Pair.Key,*Pair.Value,GGameUserSettingsIni);
}

void UOKCharacterController::SetHairColourSetting(const FString& Name,bool Value)
{
 bool* Target=Name==TEXT("same")?&bHairSameSetting:Name==TEXT("auto")?&bHairAutoSetting:Name==TEXT("outline")?&bHairOutlineSetting:Name==TEXT("gloss")?&bHairGlossSetting:nullptr;
 if(!Target||*Target==Value)return;
 *Target=Value;
 const FString Key=FString(TEXT("Hair"))+(Name==TEXT("same")?TEXT("Same"):Name==TEXT("auto")?TEXT("Auto"):Name==TEXT("outline")?TEXT("Outline"):TEXT("Gloss"))+TEXT("Setting");
 GConfig->SetBool(HairColourSection,*Key,Value,GGameUserSettingsIni);
 GConfig->Flush(false,GGameUserSettingsIni);
}

// Dragging the main hair colour is not one field in the original: with the four settings on it writes every slot's
// base, gradient start and end, outline and gloss (parity doc §7.1). The rows the person dragged stay as they are --
// they are what is on screen -- and this adds the action those rows imply, so one apply writes the whole thing.
// Manual gradient, outline and gloss edits share the slot switch without recomputing the other colours.
TArray<TSharedPtr<FJsonValue>> UOKCharacterController::HairColourOpsForStagedEdits() const
{
 TArray<TSharedPtr<FJsonValue>> Ops;
 TSet<FString> Pickers;
 for(const TPair<FString,TSharedPtr<FJsonValue>>& Edit:PendingProperties)
 {
  if(!Edit.Key.StartsWith(TEXT("hair.parts.")))continue;
  FString Number, Tail, Field, Channel;
  if(!Edit.Key.RightChop(11).Split(TEXT("."),&Number,&Tail)||!Number.IsNumeric()||
   !Tail.Split(TEXT("."),&Field,&Channel)||!(Channel==TEXT("0")||Channel==TEXT("1")||Channel==TEXT("2")))continue;
  if(Field==TEXT("baseColor")||Field==TEXT("startColor")||Field==TEXT("endColor")||
   Field==TEXT("outlineColor")||Field==TEXT("glossColor"))Pickers.Add(Number+TEXT(".")+Field);
 }
 TArray<FString> Ordered=Pickers.Array();
 Ordered.Sort([](const FString& A,const FString& B)
 {
  const bool bBaseA=A.EndsWith(TEXT(".baseColor")),bBaseB=B.EndsWith(TEXT(".baseColor"));
  return bBaseA!=bBaseB?bBaseA:A<B;
 });
 for(const FString& Picker:Ordered)
 {
  FString Number,Field;Picker.Split(TEXT("."),&Number,&Field);
  // The colour sent is the one the rows will hold after this apply: the staged channels, and for a channel not
  // dragged the value the row shows now. Reading only the staged ones would send a colour nobody chose.
  double Channels[3]={0,0,0};bool Known[3]={false,false,false};
  for(int32 Channel=0;Channel<3;++Channel)
  {
   const FString Key=FString::Printf(TEXT("hair.parts.%s.%d"),*Picker,Channel);
   if(const TSharedPtr<FJsonValue>* Staged=PendingProperties.Find(Key)){Channels[Channel]=(*Staged)->AsNumber();Known[Channel]=true;continue;}
   for(const TSharedPtr<FJsonObject>& Row:EditorProperties)if(Row->GetStringField(TEXT("key"))==Key){Channels[Channel]=Row->GetNumberField(TEXT("value"));Known[Channel]=true;break;}
  }
  if(!Known[0]||!Known[1]||!Known[2])continue;	// an incomplete colour is not an action; the staged rows still apply
  auto Op=MakeShared<FJsonObject>();Op->SetStringField(TEXT("op"),TEXT("hair_base_color"));
  TArray<TSharedPtr<FJsonValue>> Rgba;for(double V:Channels)Rgba.Add(MakeShared<FJsonValueNumber>(FMath::Clamp(V,0.,1.)));
  Op->SetArrayField(TEXT("rgba"),Rgba);Op->SetNumberField(TEXT("slot"),FCString::Atoi(*Number));
  Op->SetStringField(TEXT("field"),Field);
  Op->SetBoolField(TEXT("same"),bHairSameSetting);Op->SetBoolField(TEXT("auto"),bHairAutoSetting);
  Op->SetBoolField(TEXT("outline"),bHairOutlineSetting);Op->SetBoolField(TEXT("gloss"),bHairGlossSetting);
  Ops.Add(MakeShared<FJsonValueObject>(Op));
 }
 return Ops;
}

// Deliberately beside OnApplyProperties rather than folded into it: that function is being edited by other sessions
// this week, and the two differ in what they know afterwards. An `edits` apply knows every new value (it sent them,
// so it patches the rows in place); an `ops` apply does not -- the expansion happens in Rust and can touch fields no
// row asked for -- so it drops the rows and lets the panel read them back from the card it just wrote.
// One card-rewriting action, the way the composite actions go: a request to ok-extract, one write, the rows re-read
// after. `Action` is `properties_apply` for an op list; the outfit windows send their own actions (`coordinate_copy`,
// `coordinate_add`), which carry fields instead of ops. Everything else about the round trip -- the work card, the
// busy flags, the status line, the re-read -- is the same, so it is one function rather than three copies.
FString UOKCharacterController::ApplyCardAction(const FString& Action,const TArray<TSharedPtr<FJsonValue>>& Ops,const TMap<FString,TSharedPtr<FJsonValue>>& Fields){
 if(Ops.IsEmpty()&&Fields.IsEmpty())return TEXT("No operation given");
 if(bPropertyBusy||bAppearanceBusy||bLoadInFlight||bAnimationPreparing)return TEXT("Busy; retry when the current work finishes");
 if(!Entries.IsValidIndex(SelectedIndex))return TEXT("No character loaded");
 if(!PendingProperties.IsEmpty())return TEXT("Apply or discard the staged property edits first");
 // Batch copy identifies both outfits in the operation and reads the current saved card, without a property-table selection.
 const auto First=Ops.Num()==1?Ops[0]->AsObject():nullptr;
 const bool bBatchCopy=Action==TEXT("properties_apply")&&First&&First->GetStringField(TEXT("op"))==TEXT("accessory_copy")&&First->HasField(TEXT("to_outfit"));
 if(!bBatchCopy&&Action!=TEXT("material_ui_apply")&&(PropertySource!=Entries[SelectedIndex].Path||PropertyOutfit!=OutfitIndex))return TEXT("Character or outfit changed; reopen the detailed editor");
 const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Id=FGuid::NewGuid().ToString(EGuidFormats::Digits),Input=Folder/(Id+TEXT(".input.png")),Output=Folder/(Id+TEXT(".png"));
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),Action);R->SetStringField(TEXT("card"),Input);R->SetStringField(TEXT("output"),Output);R->SetStringField(TEXT("resources"),OKPortableSplitResources());R->SetNumberField(TEXT("outfit"),OutfitIndex);if(!Ops.IsEmpty())R->SetArrayField(TEXT("ops"),Ops);for(const auto& F:Fields)R->SetField(F.Key,F.Value);
 bool bRawCard=false;
 R->TryGetBoolField(TEXT("raw_card"),bRawCard);
 int32 Scope=0;const bool bLooks=IsLooksEdit(R,Scope);const FString Before=Entries[SelectedIndex].Path;
 const TArray<TSharedPtr<FJsonValue>>* Changes=nullptr;const bool bUnseen=bLooks&&Action==TEXT("material_ui_apply")&&R->TryGetArrayField(TEXT("changes"),Changes)&&OKKeywordsUnseen(*Changes);
 if(bLooks&&!bIndependentCards&&!bRawCard){bRawCard=true;R->SetBoolField(TEXT("raw_card"),true);}
 if(bLooks&&DeferForLiveEdits([Action,Ops,Fields](UOKCharacterController* G,const FString& Error){
  const FString Refused=Error.IsEmpty()?G->ApplyCardAction(Action,Ops,Fields):Error;
  if(!Refused.IsEmpty()&&G->PropertyStatus)G->PropertyStatus->SetText(FText::FromString(Refused));}))return FString();
 bPropertyBusy=true;bAppearanceBusy=true;if(PropertyPanel)PropertyPanel->SetIsEnabled(false);if(ShapePanel)ShapePanel->SetIsEnabled(false);
 if(PropertyStatus)PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.act_making"))));
 const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 bLooksWriting=bLooks;if(!bLooksBusy)LooksReplay.Reset();
 RunAppearanceRequest(R,[Selection,Generation,Outfit,Output,CardJob,Ops,bRawCard,bLooks,bUnseen,Scope,Before,bMaterials=Action==TEXT("material_ui_apply")](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Failure){
  G->bLooksWriting=false;G->bPropertyBusy=false;G->bAppearanceBusy=false;if(G->PropertyPanel)G->PropertyPanel->SetIsEnabled(true);if(G->ShapePanel)G->ShapePanel->SetIsEnabled(true);
  if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;
  if(!Data){
   // Not in the card: what was put on her at once goes back to what the card has.
   if(bMaterials){++G->TextureGeneration;G->MaterialWriting.RemoveAll([](const FMaterialWriting& One){return One.Serial==INDEX_NONE;});if(bLooks)G->ShowEditedLooks(G->PreviewCardPath,Scope,true);}
   if(G->PropertyStatus)G->PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.act_failed"))+Failure));return;}	// the page says what the card has
  FString Refused;if(bMaterials&&Data->TryGetStringField(TEXT("refused"),Refused))G->ScreenNote(72,6.f,FColor::Orange,Refused);
  OKReaderMods::AccessoriesMoved(G,Ops);	// reader.accessory_copy／accessory_transfer (other ops are ignored there)
  // The rows are stale in a way we cannot repair from here, so they are re-read rather than guessed.
  if(!bLooks)G->EditorProperties.Reset();
  G->Selected=MoveTemp(CardJob->Card);G->SetWorkingCardPath(Output);G->PropertySource=Output;if(!bRawCard)G->bIndependentCards=true;G->PreviewResourceSignature.Empty();
  if(bLooks)for(const auto& Value:Ops){	// one eye copied to the other (IsLooksEdit lets no other through)
   int32 From=0;if(!Value->AsObject()->TryGetNumberField(TEXT("from"),From))continue;
   for(const TCHAR* Kind:{TEXT("pupil"),TEXT("gradation")})if(const auto Eye=G->AppearanceCurrent.FindRef(FString::Printf(TEXT("%s%d"),Kind,From))){
    FString Item;Eye->TryGetStringField(TEXT("item"),Item);G->PickedAppearance(FString::Printf(TEXT("%s%d"),Kind,1-From),Item);}}
  if(bLooks)G->ShowEditedLooks(Before,Scope,bMaterials,bUnseen);else G->OnLoad3D();
  // (Her material page is built again when it has been read again: with the old rows its sliders jumped back meanwhile.)
  if(!bLooks||!bMaterials)++G->TextureGeneration;
  if(G->PropertyStatus)G->PropertyStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.props.act_applied"))));
 },CardJob,bLooks);
 return FString();
}

FString UOKCharacterController::ApplyPropertyOps(const TArray<TSharedPtr<FJsonValue>>& Ops){
 return ApplyCardAction(TEXT("properties_apply"),Ops,{});
}
bool UOKCharacterController::PropertyInScope(const TSharedPtr<FJsonObject>& P) const{
 if(PropertyScope.IsEmpty())return true;
 const FString Key=P->GetStringField(TEXT("key")),Label=PropertyLabel(P);
 if(OKReaderUi::Active().Style.bMakerLayout)
 {
  bool bAvailable=true;
  if(P->TryGetBoolField(TEXT("available"),bAvailable)&&!bAvailable)return false;
 }
 if(OKReaderUi::Active().Name==TEXT("kk"))
 {
  const bool bHairGloss=Key.StartsWith(TEXT("hair.parts."))&&Key.Contains(TEXT(".glossColor."));
  if(IsKksMakerTransform(Key)||bHairGloss)return false;
 }
 // The slots past the twentieth: a card whose coordinate holds them (MoreAccessories 2, `accessory.parts.20…`) has
 // rows that say "accessory"; a card that keeps them only in MoreAccessories' XML (`plugins.MoreAccessories.….xml.<slot>.
 // <field>`, the older format) has rows whose keys do not, and the only thing that let those through was a label
 // containing 「飾品」 -- which the Simplified and English screens do not show. Every accessory scope dropped them, and
 // slot 21's colours could not be found or set there (2026-12-21, B6). "accessory" now takes the XML rows too, but only
 // for a slot the coordinate does not hold: where both exist the XML is the legacy copy, and showing it would put two
 // rows for one colour on the page, one of which the game does not read.
 bool bExtraSlot=false;
 if(Key.StartsWith(TEXT("plugins.MoreAccessories."))){
  const void* Of=EditorProperties.Num()?EditorProperties[0].Get():nullptr;
  if(Of!=BaseAccessorySlotsOf||EditorProperties.Num()!=BaseAccessorySlotsNum){
   BaseAccessorySlots.Reset();BaseAccessorySlotsOf=Of;BaseAccessorySlotsNum=EditorProperties.Num();
   for(const auto& Row:EditorProperties){const FString K=Row->GetStringField(TEXT("key"));if(!K.StartsWith(TEXT("accessory.parts.")))continue;
    const FString Rest=K.Mid(16);int32 Dot;if(Rest.FindChar(TEXT('.'),Dot)&&Rest.Left(Dot).IsNumeric())BaseAccessorySlots.Add(FCString::Atoi(*Rest.Left(Dot)));}
  }
  const int32 At=Key.Find(TEXT(".xml."));
  if(At!=INDEX_NONE){const FString Rest=Key.Mid(At+5);int32 Dot;
   if(Rest.FindChar(TEXT('.'),Dot)&&Rest.Left(Dot).IsNumeric())bExtraSlot=!BaseAccessorySlots.Contains(FCString::Atoi(*Rest.Left(Dot)));}
 }
 for(const FString& Token:PropertyScope)
 {
  // `group:<text id>`: one plugin's section (its rows' group_id, ok-extract plugins.rs) -- the editor shell's
  // new-features pages, one per plugin (pages.swisseditor.json, 2026-12-21).
  if(Token.StartsWith(TEXT("group:"))){FString GroupId;if(P->TryGetStringField(TEXT("group_id"),GroupId)&&GroupId==Token.RightChop(6))return true;continue;}
  if(Key.Contains(Token,ESearchCase::IgnoreCase)||Label.Contains(Token))return true;
  if(bExtraSlot&&Token.Equals(TEXT("accessory"),ESearchCase::IgnoreCase))return true;
 }
 return false;
}
void UOKCharacterController::SetPropertyScope(const TArray<FString>& Tokens){
 if(PropertyScope!=Tokens){PropertyScope=Tokens;PropertyPage=0;}
 if(bPropertyBusy)return;	// the rows being read are built with this scope
 // Loaded for this card and outfit: only the rows change. Otherwise opened (OnOpenProperties folds an open panel away).
 if(PropertyPanel&&PropertyPanel->GetVisibility()!=ESlateVisibility::Collapsed&&!EditorProperties.IsEmpty()&&Entries.IsValidIndex(SelectedIndex)&&PropertySource==Entries[SelectedIndex].Path&&PropertyOutfit==OutfitIndex)RebuildPropertyControls();
 else{if(PropertyPanel&&PropertyPanel->GetVisibility()!=ESlateVisibility::Collapsed)PropertyPanel->SetVisibility(ESlateVisibility::Collapsed);OnOpenProperties();}
}

// 材質貼圖（MaterialEditor 的 TextureDictionary／MaterialTexturePropertyList）。和 EditorProperties 分开，因为
// 一张 PNG 不是属性值：ok-extract 那边也是另外两个动作（Docs/READER_UI_APPEARANCE_API.md §11）。
// 一列的身分是 5 个栏位（object／coordinate／slot／material／property），不是列号 —— 清单的顺序是每张卡自己的事，
// 所以界面拿到什么就送回什么，从不自己记「第几列」。
void UOKCharacterController::LoadTextureRows(){
 if(bTextureBusy||bPropertyBusy||bAppearanceBusy||bLoadInFlight||!Entries.IsValidIndex(SelectedIndex))return;
 const FString Card=Entries[SelectedIndex].Path;
 if(TextureSource==Card&&TextureOutfit==OutfitIndex)return;	// 已经是这张卡这套服装的，别重读
 const FString Folder=AppearanceWorkFolder(Card),Input=Folder/(FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".textures.png"));
 IFileManager::Get().MakeDirectory(*Folder,true);
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 if(auto* Root=UKKGameRoot::Get())AppearanceRoot=Root->Root;
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("textures"));R->SetStringField(TEXT("card"),Input);R->SetNumberField(TEXT("outfit"),OutfitIndex);
 bTextureBusy=true;EditorTextures.Reset();TextureSource=Card;TextureOutfit=OutfitIndex;TextureNote=OKReaderT(TEXT("reader.props.tex_reading"));++TextureGeneration;
 const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 RunAppearanceRequest(R,[Selection,Generation,Outfit](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error){
  G->bTextureBusy=false;++G->TextureGeneration;
  if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;
  if(!Data){G->TextureSource.Empty();G->TextureOutfit=INDEX_NONE;G->TextureNote=OKReaderT(TEXT("reader.props.tex_failed"))+Error;return;}
  for(auto V:Data->GetArrayField(TEXT("textures")))G->EditorTextures.Add(V->AsObject());
  G->TextureNote=G->EditorTextures.IsEmpty()?OKReaderT(TEXT("reader.props.tex_none"))
   :OKReaderMsg(TEXT("reader.props.tex_count"),OKReaderArgs(TEXT("count"),G->EditorTextures.Num()));
 },CardJob);
}

void UOKCharacterController::LoadMaterialCatalog()
{
 if(bMaterialCatalogBusy||bAppearanceBusy||bPropertyBusy||bLoadInFlight||!Entries.IsValidIndex(SelectedIndex))return;
 const FString Card=Entries[SelectedIndex].Path;
 const int32 Outfit=OutfitIndex,Generation=LoadGeneration;
 if(MaterialCatalogCard==Card&&MaterialCatalogOutfit==Outfit)return;
 bMaterialCatalogBusy=true;MaterialCatalogCard=Card;MaterialCatalogOutfit=Outfit;EditorMaterialCatalog.Reset();
 AppearanceRoot=OpenedGameRoot.IsEmpty()?UKKGameRoot::UserOrDefaultRoot():OpenedGameRoot;
 auto Request=MakeShared<FJsonObject>();Request->SetStringField(TEXT("action"),TEXT("material_ui"));
 Request->SetStringField(TEXT("card"),Card);Request->SetNumberField(TEXT("outfit"),Outfit);
 RunAppearanceRequest(Request,[Card,Outfit,Generation](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error)
 {
  G->bMaterialCatalogBusy=false;++G->TextureGeneration;
  if(Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex||!G->Entries.IsValidIndex(G->SelectedIndex)||G->Entries[G->SelectedIndex].Path!=Card)
  {G->MaterialCatalogCard.Reset();return;}
  G->EditorMaterialCatalog=Data;
  if(!Data)G->ScreenNote(72,7.f,FColor::Orange,Error);
 });
}
// 一批修改一次送出，和 ApplyPropertyOps 同一个理由：卡片不会停在半套用的状态，开卡也只发生一次。
FString UOKCharacterController::ApplyTextureChanges(const TArray<TSharedPtr<FJsonValue>>& Changes){
 if(Changes.IsEmpty())return TEXT("No texture change given");
 if(bTextureBusy||bPropertyBusy||bAppearanceBusy||bLoadInFlight||bAnimationPreparing)return TEXT("Busy; retry when the current work finishes");
 if(!Entries.IsValidIndex(SelectedIndex))return TEXT("No character loaded");
 if(!PendingProperties.IsEmpty())return TEXT("Apply or discard the staged property edits first");
 const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Id=FGuid::NewGuid().ToString(EGuidFormats::Digits),
  Input=Folder/(Id+TEXT(".input.png")),Output=Folder/(Id+TEXT(".png"));
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("textures_apply"));R->SetStringField(TEXT("card"),Input);
 R->SetStringField(TEXT("output"),Output);R->SetStringField(TEXT("resources"),OKPortableSplitResources());
 R->SetNumberField(TEXT("outfit"),OutfitIndex);R->SetArrayField(TEXT("changes"),Changes);
 int32 Scope=0;const bool bLooks=IsLooksEdit(R,Scope);const FString Before=Entries[SelectedIndex].Path;
 if(bLooks&&DeferForLiveEdits([Changes](UOKCharacterController* G,const FString& Error){const FString Refused=Error.IsEmpty()?G->ApplyTextureChanges(Changes):Error;if(!Refused.IsEmpty())G->TextureNote=Refused;}))return FString();
 bTextureBusy=true;bAppearanceBusy=true;if(PropertyPanel)PropertyPanel->SetIsEnabled(false);
 UE_LOG(LogTemp,Display,TEXT("OK card pictures: %d changes sent looks=%d"),Changes.Num(),bLooks);
 TextureNote=OKReaderT(TEXT("reader.props.tex_writing"));++TextureGeneration;
 // A picture put on or taken off is so at once (and stays so when looks made before this come), the card behind it.
 if(bLooks)for(const auto& Value:Changes)if(Value->AsObject()->HasField(TEXT("clear"))||Value->AsObject()->HasField(TEXT("png"))){
  const auto Edit=MakeShared<FJsonObject>(*Value->AsObject());Edit->SetStringField(TEXT("kind"),TEXT("texture"));
  MaterialWriting.Add({Edit,INDEX_NONE,LoadGeneration});ShowMaterialEdit(Edit);}
 const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 bLooksWriting=bLooks;if(!bLooksBusy)LooksReplay.Reset();
 RunAppearanceRequest(R,[Selection,Generation,Outfit,Output,CardJob,bLooks,Scope,Before](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Failure){
  G->bLooksWriting=false;G->bTextureBusy=false;G->bAppearanceBusy=false;++G->TextureGeneration;if(G->PropertyPanel)G->PropertyPanel->SetIsEnabled(true);
  if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;
  UE_LOG(LogTemp,Display,TEXT("OK card pictures: %s"),Data?TEXT("written"):*(TEXT("not written: ")+Failure));
  if(!Data){G->TextureNote=OKReaderT(TEXT("reader.props.tex_write_failed"))+Failure;
   if(bLooks&&G->MaterialWriting.RemoveAll([](const FMaterialWriting& One){return One.Serial==INDEX_NONE;}))G->ShowEditedLooks(G->PreviewCardPath,Scope,true);
   return;}
  // 清单与属性都已经不是这张卡的了（purge 会丢掉没人引用的字典项），重读而不是猜。
  G->EditorTextures.Reset();G->TextureSource.Empty();G->TextureOutfit=INDEX_NONE;if(!bLooks)G->EditorProperties.Reset();
  G->Selected=MoveTemp(CardJob->Card);G->SetWorkingCardPath(Output);G->PropertySource=Output;G->bIndependentCards=true;
  G->PreviewResourceSignature.Empty();if(bLooks)G->ShowEditedLooks(Before,Scope,true);else G->OnLoad3D();
  G->TextureNote=OKReaderT(TEXT("reader.props.tex_written"));
 },CardJob,bLooks);
 return FString();
}
