#include "OKGalleryWidget.h"
#include "OKBusyProgress.h"
#include "OKReaderText.h"
#include "OKReaderAccessoryOps.h"
#include "OKReaderUi.h"
#include "KKTextureLifetimeLog.h"
#include "OKComboBox.h"
#include "OKAppearanceButton.h"
#include "OKAppearanceCardJob.h"
#include "KKGameRoot.h"
#include "KKCardReader.h"
#include "KKCardWorkspace.h"
#include "KKPreviewActor.h"
#include "Blueprint/WidgetTree.h"

FString OKPortableSplitResources()
{
 const FString Path=FPaths::ConvertRelativePathToFull(FPaths::ProjectContentDir()/TEXT("IndependentResources/v1"));
 return FPaths::DirectoryExists(Path)?Path:FString();
}
#include "Components/WrapBox.h"
#include "Components/WrapBoxSlot.h"
#include "Components/VerticalBox.h"
#include "Components/VerticalBoxSlot.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/ScrollBox.h"
#include "Components/SizeBox.h"
#include "Components/Border.h"
#include "Components/ComboBoxString.h"
#include "Components/EditableTextBox.h"
#include "Components/TextBlock.h"
#include "Components/Image.h"
#include "Engine/Texture2D.h"
#include "Async/Async.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"
#include "Serialization/JsonSerializer.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "Misc/SecureHash.h"
#if PLATFORM_WINDOWS
#include "Windows/AllowWindowsPlatformTypes.h"
#include <windows.h>
#include "Windows/HideWindowsPlatformTypes.h"
#include "OKReaderMods.h"
#endif

FString UOKCharacterController::AppearanceWorkFolder(const FString& CardPath)
{
 // An original card opens with the zipmods lying beside it (oklib's card directory fallback). The editors write the
 // edited card here and open it again: in the one shared folder it lost them, and a card whose clothes come from its
 // own zipmod came back in underwear after 套用 (花火, 2026-11-12). Each original directory gets its own folder with
 // links to its zipmods; an edited card's next edit stays in that folder.
 const FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir()/TEXT("AppearanceEditor"));
 IFileManager& Files=IFileManager::Get();Files.MakeDirectory(*Root,true);
 const FString Directory=FPaths::GetPath(FPaths::ConvertRelativePathToFull(CardPath));
 if(Directory.IsEmpty()||FPaths::IsUnderDirectory(Directory,Root))return Directory.IsEmpty()?Root:Directory;
 TArray<FString> Zipmods;Files.FindFiles(Zipmods,*(Directory/TEXT("*.zipmod")),true,false);
 if(Zipmods.IsEmpty())return Root;
 const FString Folder=Root/(TEXT("mods_")+FMD5::HashAnsiString(*Directory.ToLower()).Left(12));Files.MakeDirectory(*Folder,true);
 for(const FString& Name:Zipmods){
  const FString From=Directory/Name,To=Folder/Name;
  if(Files.FileSize(*To)==Files.FileSize(*From)&&Files.GetTimeStamp(*To)>=Files.GetTimeStamp(*From))continue;
  Files.Delete(*To,false,true,true);
#if PLATFORM_WINDOWS
  if(::CreateHardLinkW(*To,*From,nullptr))continue;	// another drive: copied below
#endif
  if(Files.Copy(*To,*From)!=COPY_OK)UE_LOG(LogTemp,Warning,TEXT("Appearance editor: could not bring %s beside the working card"),*From);
 }
 return Folder;
}

namespace {
// The target's name in the reader's language: ok-extract sends `label_id` (plus `label_args`) and keeps `label` as
// the fallback. A target without either is ordinary (the catalog does not name every one), but GetStringField shouts
// about it: opening a material page wrote four 「Field label was not found」 plus 「Json Value of type 'Null' used as a
// 'String'」 into the log every time (2026-11-28 walkthrough UI-4). OKReaderLabelOf asks the quiet way.
FString TargetLabel(const TSharedPtr<FJsonObject>& Target){return OKReaderLabelOf(Target);}
// An accessory slot's own name without the category after it. Splitting the label on 「：」 only worked while the
// label was Traditional Chinese for everyone; the slot number is the identity, so the name is built from it.
FString AccessorySlotLabel(int32 SlotIndex){
 return OKReaderMsg(SlotIndex<20?TEXT("reader.appearance.accessory_slot"):TEXT("reader.appearance.accessory_slot_extra"),
  OKReaderArgs(TEXT("n"),SlotIndex+1));
}
// Which original accessory category a target selects (121..130), or 0.
int32 TargetCategory(const TSharedPtr<FJsonObject>& Target){
 int32 Category=0;return Target.IsValid()&&Target->TryGetNumberField(TEXT("category"),Category)?Category:0;
}
void CopyPendingHeadEdits(const FKKCharacterFile& Source,FKKCharacterFile& Destination){
 Destination.LastName=Source.LastName;Destination.FirstName=Source.FirstName;Destination.Nickname=Source.Nickname;
 Destination.Sex=Source.Sex;Destination.Personality=Source.Personality;Destination.VoiceRate=Source.VoiceRate;
 // The rest of the maker's character parameters, for the same reason as the names: these are edits the person has
 // made and not saved yet, and an appearance operation rebuilds the card under them.
 Destination.BloodType=Source.BloodType;Destination.BirthMonth=Source.BirthMonth;Destination.BirthDay=Source.BirthDay;Destination.Club=Source.Club;
 // Which of them the person changed travels with the values: the rebuilt card must still know what to write.
 Destination.EditedParameters=Source.EditedParameters;
 Destination.Face.ShapeValueFace=Source.Face.ShapeValueFace;Destination.Body=Source.Body;
}
UButton* Button(UWidgetTree* Tree,UHorizontalBox* Row,const FString& Label){auto* B=Tree->ConstructWidget<UButton>();auto* T=Tree->ConstructWidget<UTextBlock>();T->SetText(FText::FromString(Label));T->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));B->SetContent(T);Row->AddChildToHorizontalBox(B)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));return B;}
// A thumbnail's pixels: read and unpacked wherever it is called (a page of them on a worker), made a texture on the game thread.
struct FThumbPixels{int32 Width=0,Height=0;TArray64<uint8> Bgra;};
bool ReadThumbnail(const FString& Path,FThumbPixels& Out)
{
	TArray<uint8> Bytes;
	if(!FFileHelper::LoadFileToArray(Bytes,*Path))return false;
	auto Wrapper=FModuleManager::GetModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper")).CreateImageWrapper(EImageFormat::PNG);
	if(!Wrapper||!Wrapper->SetCompressed(Bytes.GetData(),Bytes.Num())||Wrapper->GetWidth()>2048||Wrapper->GetHeight()>2048||!Wrapper->GetRaw(ERGBFormat::BGRA,8,Out.Bgra))return false;
	Out.Width=Wrapper->GetWidth();Out.Height=Wrapper->GetHeight();
	return true;
}
UTexture2D* ThumbnailTexture(const FThumbPixels& Pixels)
{
	auto* Texture=UTexture2D::CreateTransient(Pixels.Width,Pixels.Height,PF_B8G8R8A8);
	if(!Texture)return nullptr;
	OKLogRuntimeTextureLife(TEXT("created(appearance-thumb)"),Texture,0);
	void* Data=Texture->GetPlatformData()->Mips[0].BulkData.Lock(LOCK_READ_WRITE);
	FMemory::Memcpy(Data,Pixels.Bgra.GetData(),Pixels.Bgra.Num());
	Texture->GetPlatformData()->Mips[0].BulkData.Unlock();
	Texture->UpdateResource();
	return Texture;
}
UTexture2D* Thumbnail(const FString& Path)
{
	FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
	FThumbPixels Pixels;
	return ReadThumbnail(Path,Pixels)?ThumbnailTexture(Pixels):nullptr;
}
}
void UOKAppearanceButton::SelectItem(){if(Owner)Owner->ApplyAppearanceItem(ItemKey);}
void UOKCharacterController::BuildAppearanceControls(UVerticalBox* Parent){auto* Row=WidgetTree->ConstructWidget<UHorizontalBox>();AppearanceOpenButton=Button(WidgetTree,Row,OKReaderT(TEXT("reader.appearance.open_picker")));AppearanceOpenButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnOpenAppearance);AddAccessoryButton=Button(WidgetTree,Row,OKReaderT(TEXT("reader.appearance.add_accessory_slot")));AddAccessoryButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnAddAccessorySlot);Parent->AddChild(Row);BuildPropertyControls(Parent);}
void UOKCharacterController::BuildAppearancePanel(){
 AppearancePanel=WidgetTree->ConstructWidget<USizeBox>();AppearancePanel->SetWidthOverride(560);AppearancePanel->SetVisibility(ESlateVisibility::Collapsed);
 auto* Border=WidgetTree->ConstructWidget<UBorder>();Border->SetBrushColor(FLinearColor(.035,.10,.14,1));AppearancePanel->SetContent(Border);auto* Col=WidgetTree->ConstructWidget<UVerticalBox>();Border->SetContent(Col);
 auto* Nav=WidgetTree->ConstructWidget<UHorizontalBox>();AppearanceRandomButton=Button(WidgetTree,Nav,OKReaderT(TEXT("reader.appearance.random")));AppearanceRandomButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnAppearanceRandom);AppearanceResetButton=Button(WidgetTree,Nav,OKReaderT(TEXT("reader.appearance.reset_type")));AppearanceResetButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnAppearanceReset);AppearanceCloseButton=Button(WidgetTree,Nav,OKReaderT(TEXT("reader.appearance.close")));AppearanceCloseButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnCloseAppearance);Col->AddChild(Nav);
 // Shown only while the picker lists one accessory slot (the reader's 飾品 page, FillAppearanceTargets); in the tree so ui_* reach it.
 AccessorySlotChoice=WidgetTree->ConstructWidget<UOKComboBoxString>();AccessorySlotChoice->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnAccessorySlotChoice);AccessorySlotChoice->SetVisibility(ESlateVisibility::Collapsed);Col->AddChild(AccessorySlotChoice);
 AppearanceTarget=WidgetTree->ConstructWidget<UOKComboBoxString>();AppearanceTarget->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnAppearanceTarget);Col->AddChild(AppearanceTarget);
 AppearanceSearch=WidgetTree->ConstructWidget<UEditableTextBox>();AppearanceSearch->SetHintText(FText::FromString(OKReaderT(TEXT("reader.appearance.search_hint"))));AppearanceSearch->OnTextChanged.AddDynamic(this,&UOKCharacterController::OnAppearanceSearch);Col->AddChild(AppearanceSearch);
 AppearanceStatus=WidgetTree->ConstructWidget<UTextBlock>();AppearanceStatus->SetAutoWrapText(true);AppearanceStatus->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));Col->AddChild(AppearanceStatus);
 {auto* RootRow=WidgetTree->ConstructWidget<UHorizontalBox>();AppearanceRootButton=Button(WidgetTree,RootRow,OKReaderT(TEXT("reader.appearance.go_game_folder")));AppearanceRootButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnAppearanceGoRoot);AppearanceRootButton->SetVisibility(ESlateVisibility::Collapsed);Col->AddChild(RootRow);}
 auto* Scroll=WidgetTree->ConstructWidget<UScrollBox>();AppearanceGrid=WidgetTree->ConstructWidget<UWrapBox>();AppearanceGrid->SetInnerSlotPadding(FVector2D(4,4));Scroll->AddChild(AppearanceGrid);Col->AddChildToVerticalBox(Scroll)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
 auto* PageNav=WidgetTree->ConstructWidget<UHorizontalBox>();AppearancePrevButton=Button(WidgetTree,PageNav,OKReaderT(TEXT("reader.appearance.prev_page")));AppearancePrevButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnAppearancePrev);AppearancePageText=WidgetTree->ConstructWidget<UTextBlock>();PageNav->AddChild(AppearancePageText);AppearanceNextButton=Button(WidgetTree,PageNav,OKReaderT(TEXT("reader.appearance.next_page")));AppearanceNextButton->OnClicked.AddDynamic(this,&UOKCharacterController::OnAppearanceNext);Col->AddChild(PageNav);
}
// 設定 › 介面 › 語言 changed: this screen's buttons and hints were written once, when it was built, so they are
// written again here. The grid and the status line are redrawn by RebuildAppearancePage.
void UOKCharacterController::RefreshAppearanceLabels()
{
 auto Say=[](UButton* B,const FString& Text){if(B)if(auto* T=Cast<UTextBlock>(B->GetContent()))T->SetText(FText::FromString(Text));};
 Say(AppearanceOpenButton,OKReaderT(TEXT("reader.appearance.open_picker")));
 Say(AddAccessoryButton,OKReaderT(TEXT("reader.appearance.add_accessory_slot")));
 Say(AppearanceRandomButton,OKReaderT(TEXT("reader.appearance.random")));
 Say(AppearanceResetButton,OKReaderT(TEXT("reader.appearance.reset_type")));
 Say(AppearanceCloseButton,OKReaderT(TEXT("reader.appearance.close")));
 Say(AppearanceRootButton,OKReaderT(TEXT("reader.appearance.go_game_folder")));
 Say(AppearancePrevButton,OKReaderT(TEXT("reader.appearance.prev_page")));
 Say(AppearanceNextButton,OKReaderT(TEXT("reader.appearance.next_page")));
 if(AppearanceSearch)AppearanceSearch->SetHintText(FText::FromString(OKReaderT(TEXT("reader.appearance.search_hint"))));
 // The target and slot names live in the same tables, so both lists are built again. The target chosen stays chosen
 // by its key -- the name it had is in the language just left, so matching on the words would lose it.
 if(AppearanceTargets.Num()){
  FString Preferred;for(auto T:AppearanceTargets)if(T->GetStringField(TEXT("key"))==AppearanceTargetKey){Preferred=TargetLabel(T);break;}
  RefreshAccessorySlots();FillAppearanceTargets(Preferred);
 }
 RebuildAppearancePage();
}
void UOKCharacterController::RunAppearanceRequest(TSharedRef<FJsonObject> Request,TFunction<void(UOKCharacterController*,TSharedPtr<FJsonObject>,const FString&)> Complete,TSharedPtr<FOKAppearanceCardJob,ESPMode::ThreadSafe> CardJob,bool bQuiet){
 // A request that rewrites or reads the whole card starts from the card with every live edit on it (OKGalleryLiveEdit.cpp).
 if(CardJob&&!bQuiet&&DeferForLiveEdits([Request,Complete,CardJob](UOKCharacterController* G,const FString& Error)
 {
  if(!Error.IsEmpty()){Complete(G,nullptr,Error);return;}
  CardJob->Card=G->Selected;
  G->RunAppearanceRequest(Request,Complete,CardJob);
 }))return;
 // The page's own reading after an edit that is on screen already: no bar (the page says it is reading).
 const bool bNoBar=Request->HasField(TEXT("no_bar"));Request->RemoveField(TEXT("no_bar"));
 const FString Action=Request->GetStringField(TEXT("action"));
 if(Action==TEXT("properties")||Action==TEXT("properties_apply"))Request->SetStringField(TEXT("maker_ui"),OKReaderUi::Active().Name);
 const FString Folder=FPaths::ProjectSavedDir()/TEXT("AppearanceEditor");IFileManager::Get().MakeDirectory(*Folder,true);const FString Id=FGuid::NewGuid().ToString(EGuidFormats::Digits),Input=Folder/(Id+TEXT(".request.json")),Output=Folder/(Id+TEXT(".report.json"));
 Request->SetStringField(TEXT("cache"),Folder/TEXT("cache"));FString Text;FJsonSerializer::Serialize(Request,TJsonWriterFactory<>::Create(&Text));
 TWeakObjectPtr<UOKCharacterController> Weak(this);FString Root=AppearanceRoot;
 if(Request->GetStringField(TEXT("action"))==TEXT("thumbnails"))
 {
  FString SnapshotRoot;
  if(Request->TryGetStringField(TEXT("thumbnail_game_root"),SnapshotRoot)&&!SnapshotRoot.IsEmpty())Root=MoveTemp(SnapshotRoot);
 }
 if(Request->GetStringField(TEXT("action"))==TEXT("maker_preview_catalog")||Request->GetStringField(TEXT("action"))==TEXT("maker_voice_sample"))
  Request->TryGetStringField(TEXT("preview_game_root"),Root);
 FString CardInput,CardOutput,RequestTarget;Request->TryGetStringField(TEXT("card"),CardInput);Request->TryGetStringField(TEXT("output"),CardOutput);Request->TryGetStringField(TEXT("target"),RequestTarget);
 const bool bCatalog=Request->GetStringField(TEXT("action"))==TEXT("catalog");
 const int32 ContextSelection=SelectedIndex,ContextGeneration=LoadGeneration;
 // Every caller of this waits on one ok-extract appearance request (the detail editor's apply, the appearance search,
 // the previews): seconds for an apply, so it owes the person a bar (Docs/READER_BUSY_PROGRESS.md). The scope is bound
 // into both lambdas, so it is released whether the request succeeds, fails, or the window is gone by then; the quick
 // ones (the catalog) finish inside the half second the bar waits before showing, so nothing flashes.
 // A kind of her face or body has none: it is written behind the picture (ApplyAppearanceItem).
 // ok-extract reports no steps inside this action, so the bar sweeps and the step name says what it is doing.
 const TSharedPtr<OKBusy::FScope,ESPMode::ThreadSafe> Busy=bQuiet||bNoBar||(CardJob&&bLooksWriting)?nullptr:MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(bCatalog?TEXT("reader.appearance.busy_catalog"):TEXT("reader.appearance.busy_apply"))).ToSharedPtr();
 // The catalogue's store (ok-extract appearance/catalog_cache.rs) is made once per installation: the first time it
 // reads every zipmod (about a minute), every later start only lists them. Said, so the first wait is not a mystery.
 const bool bFirstCatalog=bCatalog&&!FPaths::FileExists(Folder/TEXT("cache")/TEXT("catalog-v2.json"));
 if(Busy)Busy->Report(-1.f,OKReaderT(bFirstCatalog?TEXT("reader.appearance.busy_catalog_first_step"):bCatalog?TEXT("reader.appearance.busy_catalog_step"):TEXT("reader.appearance.busy_apply_step")));
 double RequestOutfit=0;Request->TryGetNumberField(TEXT("outfit"),RequestOutfit);TArray<uint8> RequestClothes;RequestClothes.Append(ClothesStates,9);
 const double Queued=FPlatformTime::Seconds();
 Async(EAsyncExecution::ThreadPool,[Weak,Input,Output,RequestText=MoveTemp(Text),Root,CardInput,CardOutput,RequestTarget,RequestOutfit,RequestClothes,CardJob,Queued,bCatalog,bQuiet,ContextSelection,ContextGeneration,Busy,Complete=MoveTemp(Complete)]() mutable {
  if(CardJob)CardJob->QueueMs=(FPlatformTime::Seconds()-Queued)*1000.;
  FString Error;TSharedPtr<FJsonObject> Result;
  auto Execute=[&](FString& Failure){
   // Written here and not by the caller: a busy disk held the game thread for 45-600 ms over this one small file.
   if(!FFileHelper::SaveStringToFile(RequestText,*Input,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)){Failure=OKReaderT(TEXT("reader.appearance.request_write_failed"));return false;}
   if(!FOkSession::AppearanceRequest(Root,Input,Output,Failure))return false;
   FString Text;if(!FFileHelper::LoadFileToString(Text,*Output)||!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Result)||!Result){Failure=OKReaderT(TEXT("reader.appearance.result_read_failed"));return false;}bool Valid=true;if(Result->TryGetBoolField(TEXT("valid"),Valid)&&!Valid){Failure=OKReaderT(TEXT("reader.appearance.result_invalid"));return false;}return true;};
  const bool Succeeded=CardJob?CardJob->Run(CardInput,CardOutput,Execute,Error):Execute(Error);
  if(!Succeeded)Result.Reset();
  TSharedPtr<FOkAppearanceContext,ESPMode::ThreadSafe> PreparedContext;
  // A quiet one is shown by its looks (OKGalleryLooks.cpp): it needs no second session and no prepared appearance.
  const bool bRebase=Succeeded&&!bQuiet&&(bCatalog||(CardJob&&!CardOutput.IsEmpty()));
  const FString ContextPath=bCatalog?CardInput:CardOutput;
  if(bRebase){
   PreparedContext=MakeShared<FOkAppearanceContext,ESPMode::ThreadSafe>();FString PrepareError;
   if(!PreparedContext->Open(Root,ContextPath,OKPortableSplitResources(),FPaths::ProjectSavedDir()/TEXT("AppearanceEditor/cache"),int32(RequestOutfit),PrepareError)){
    UE_LOG(LogTemp,Display,TEXT("Appearance context unavailable, retaining full preparation: %s"),*PrepareError);PreparedContext.Reset();
   }
  }
  if(Succeeded&&CardJob&&!bQuiet&&!CardOutput.IsEmpty()&&(RequestTarget==TEXT("eyebrow")||RequestTarget.StartsWith(TEXT("eyeline_"))||
      RequestTarget.StartsWith(TEXT("eye_hi_"))||RequestTarget==TEXT("eye_white")||RequestTarget==TEXT("nose")||
      RequestTarget.StartsWith(TEXT("pupil"))||RequestTarget.StartsWith(TEXT("gradation")))){
   const double PrepareStart=FPlatformTime::Seconds();auto Prepared=MakeShared<FOkSession,ESPMode::ThreadSafe>();FString PrepareError;
   // CardOutput is an already-built portable APNG. A game root selects the
   // original source extractor, rebuilding the character instead of loading
   // the exact snapshot we have just written.
   if(Prepared->Open(FString(),CardOutput,int32(RequestOutfit),PrepareError,RequestClothes.GetData()))CardJob->AppearanceSession=MoveTemp(Prepared);
   else UE_LOG(LogTemp,Display,TEXT("Appearance incremental preparation fallback: %s"),*PrepareError);
   CardJob->PreviewPrepareMs=(FPlatformTime::Seconds()-PrepareStart)*1000.;
  }
  if(CardJob){auto Timing=MakeShared<FJsonObject>();Timing->SetBoolField(TEXT("valid"),Succeeded);Timing->SetBoolField(TEXT("worker_thread"),!IsInGameThread());Timing->SetStringField(TEXT("card"),CardInput);Timing->SetStringField(TEXT("output"),CardOutput);Timing->SetStringField(TEXT("error"),Error);Timing->SetNumberField(TEXT("snapshot_ms"),CardJob->SnapshotMs);Timing->SetNumberField(TEXT("queue_ms"),CardJob->QueueMs);Timing->SetNumberField(TEXT("input_save_ms"),CardJob->SaveMs);Timing->SetNumberField(TEXT("native_request_ms"),CardJob->RequestMs);Timing->SetNumberField(TEXT("output_read_ms"),CardJob->ReadMs);FString Text;FJsonSerializer::Serialize(Timing,TJsonWriterFactory<>::Create(&Text));FFileHelper::SaveStringToFile(Text,*(Input+TEXT(".timing.json")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);}
  AsyncTask(ENamedThreads::GameThread,[Weak,Result,Error,CardJob,PreparedContext,bRebase,bCatalog,ContextPath,RequestOutfit,ContextSelection,ContextGeneration,Busy,Complete=MoveTemp(Complete)]() mutable {if(auto* G=Weak.Get()){
   const bool Current=ContextSelection==G->SelectedIndex&&ContextGeneration==G->LoadGeneration&&int32(RequestOutfit)==G->OutfitIndex;
   Complete(G,Result,Error);
   // A complete geometry transaction may increment LoadGeneration while
   // publishing its new working card. Rebase after that publication so later
   // texture selections never use the previous geometry/source revision.
   if(Current&&bRebase&&(bCatalog||G->Entries[G->SelectedIndex].Path==ContextPath)){
    G->AppearanceContext=PreparedContext;G->AppearanceContextPath=ContextPath;G->AppearanceContextGeneration=G->LoadGeneration;G->AppearanceContextOutfit=int32(RequestOutfit);
   }
  }});});
}
void UOKCharacterController::OnOpenAppearance(){
 if(!bModelLayout||bLoadInFlight||bAppearanceBusy||bPropertyBusy||!Entries.IsValidIndex(SelectedIndex))return;AppearancePanel->SetVisibility(ESlateVisibility::Visible);if(MotionPanel)MotionPanel->SetVisibility(ESlateVisibility::Collapsed);
 // The catalog of this card and outfit is already here (the reader's pages open the picker each time one is entered).
 if(!AppearanceTargets.IsEmpty()&&!Selected.DeferredPreview&&AppearanceCatalogPath==Entries[SelectedIndex].Path&&AppearanceCatalogOutfit==OutfitIndex){FillAppearanceTargets(AppearanceTarget->GetSelectedOption());return;}
 RefreshAppearanceCatalog();
}
void UOKCharacterController::SetAppearanceScope(const TArray<FString>& Prefixes){
 AppearanceScope=Prefixes;
 if(AppearancePanel&&AppearancePanel->GetVisibility()!=ESlateVisibility::Collapsed&&!bAppearanceBusy&&!AppearanceTargets.IsEmpty()&&Entries.IsValidIndex(SelectedIndex)&&AppearanceCatalogPath==Entries[SelectedIndex].Path&&AppearanceCatalogOutfit==OutfitIndex)FillAppearanceTargets(AppearanceTarget->GetSelectedOption());
 else OnOpenAppearance();
}
// The accessory slots the catalog lists (20 of the card, then its MoreAccessories slots), named as the targets name
// them (配件欄 1, 額外配件欄 21); AccessorySlot stays chosen while it is there.
void UOKCharacterController::RefreshAccessorySlots(){
 if(!AccessorySlotChoice)return;
 AccessorySlots.Reset();TArray<FString> Labels;
 for(auto T:AppearanceTargets){
  const FString Key=T->GetStringField(TEXT("key"));if(!Key.StartsWith(TEXT("accessory")))continue;
  int32 Under;if(!Key.FindChar(TEXT('_'),Under))continue;const FString Number=Key.Mid(9,Under-9);if(!Number.IsNumeric())continue;
  // SlotIndex, not Slot: a local named Slot hides the widget's own member and the game target fails with C4458.
  const int32 SlotIndex=FCString::Atoi(*Number);if(AccessorySlots.Contains(SlotIndex))continue;
  FString Label=AccessorySlotLabel(SlotIndex);
  // What the slot holds now (the catalog's current), so the slot list says which slots are used. A slot has one
  // target per accessory category and only the worn one carries a name; AppearanceCurrent is a TMap, so "the first
  // one under this slot" was whichever the hash put first -- often an empty category, and the slot read
  // 「配件欄 11」 with no name although she wore something there (2026-12-21, C9). The named one is taken.
  const FString Prefix=FString::Printf(TEXT("accessory%d_"),SlotIndex);for(const auto& C:AppearanceCurrent)if(C.Key.StartsWith(Prefix)&&C.Value.IsValid()){FString Name;C.Value->TryGetStringField(TEXT("name"),Name);FString Item;C.Value->TryGetStringField(TEXT("item"),Item);if(Name.IsEmpty())continue;Label+=TEXT("：")+Name.Left(24)+(Item.IsEmpty()?OKReaderT(TEXT("reader.appearance.source_missing")):FString());break;}
  AccessorySlots.Add(SlotIndex);Labels.Add(Label);
 }
 if(!AccessorySlots.Contains(AccessorySlot)&&AccessorySlots.Num())AccessorySlot=AccessorySlots[0];
 bool Same=Labels.Num()==AccessorySlotChoice->GetOptionCount();for(int32 I=0;Same&&I<Labels.Num();++I)Same=AccessorySlotChoice->GetOptionAtIndex(I)==Labels[I];
 TGuardValue<bool> Guard(bFillingAccessorySlots,true);
 if(!Same){AccessorySlotChoice->ClearOptions();for(const FString& L:Labels)AccessorySlotChoice->AddOption(L);}
 const int32 At=AccessorySlots.IndexOfByKey(AccessorySlot);
 if(At!=INDEX_NONE&&AccessorySlotChoice->GetSelectedIndex()!=At)AccessorySlotChoice->SetSelectedIndex(At);
}
// The status line's word on what the card has for the shown target: where it is, or that its mod is not here.
FString UOKCharacterController::CurrentAppearanceNote() const{
 const TSharedPtr<FJsonObject>* Current=AppearanceCurrent.Find(AppearanceTargetKey);
 if(const TSharedPtr<FJsonObject>* Before=nullptr;Current&&Current->IsValid()&&(*Current)->TryGetObjectField(TEXT("before"),Before))Current=Before;	// PickedAppearance
 FString Item,Name,Guid;if(Current&&Current->IsValid()){(*Current)->TryGetStringField(TEXT("item"),Item);(*Current)->TryGetStringField(TEXT("name"),Name);(*Current)->TryGetStringField(TEXT("guid"),Guid);}
 // An item applied since the catalogue was read (AppearanceSelectedKeys, what the ▶ marks): the working card has it,
 // and the catalogue's current is what the card had before. Say what is on her now, and what the card had.
 if(const FString* Applied=AppearanceSelectedKeys.Find(AppearanceTargetKey);Applied&&!Applied->IsEmpty()&&*Applied!=Item)
 {
  auto Shown=[](const TSharedPtr<FJsonObject>& Row){const TSharedPtr<FJsonObject>* E=nullptr;FString N;
   if(Row->TryGetObjectField(TEXT("entry"),E)&&E->IsValid()){(*E)->TryGetStringField(TEXT("name"),N);if(N.IsEmpty()){auto A=MakeShared<FJsonObject>();A->SetNumberField(TEXT("id"),(*E)->GetNumberField(TEXT("id")));N=OKReaderMsg(TEXT("reader.appearance.type_n"),A);}}
   return N;};
  FString Before;if(!Name.IsEmpty()){auto A=MakeShared<FJsonObject>();A->SetStringField(TEXT("name"),Name);Before=OKReaderMsg(TEXT("reader.appearance.before_was"),A);}
  auto Note=[&Before](const TCHAR* Id,const FString& Shown,int32 Page)
  {auto A=MakeShared<FJsonObject>();A->SetStringField(TEXT("name"),Shown);A->SetNumberField(TEXT("page"),Page);A->SetStringField(TEXT("before"),Before);return OKReaderMsg(Id,A);};
  for(int32 I=0;I<AppearanceFiltered.Num();++I){const TSharedPtr<FJsonObject>& Row=AppearanceItems[AppearanceFiltered[I]];
   if(Row->GetStringField(TEXT("key"))==*Applied)return Note(TEXT("reader.appearance.now_applied_page"),Shown(Row),I/32+1);}
  for(const TSharedPtr<FJsonObject>& Row:AppearanceItems)if(Row->GetStringField(TEXT("key"))==*Applied)return Note(TEXT("reader.appearance.now_applied_unlisted"),Shown(Row),0);
  return Note(TEXT("reader.appearance.now_applied_elsewhere"),FString(),0);
 }
 if(!Current||!Current->IsValid())return FString();
 auto Args=[&Name](int32 Page){auto A=MakeShared<FJsonObject>();A->SetStringField(TEXT("name"),Name);A->SetNumberField(TEXT("page"),Page);return A;};
 if(Item.IsEmpty()){auto A=Args(0);A->SetStringField(TEXT("guid"),Guid.IsEmpty()?OKReaderT(TEXT("reader.appearance.no_guid")):Guid);return OKReaderMsg(TEXT("reader.appearance.now_missing_mod"),A);}
 for(int32 I=0;I<AppearanceFiltered.Num();++I)if(AppearanceItems[AppearanceFiltered[I]]->GetStringField(TEXT("key"))==Item)return OKReaderMsg(TEXT("reader.appearance.now_page"),Args(I/32+1));
 return OKReaderMsg(TEXT("reader.appearance.now_unlisted"),Args(0));
}
void UOKCharacterController::OnAccessorySlotChoice(FString Value,ESelectInfo::Type Type){
 if(bFillingAccessorySlots||!AccessorySlotChoice)return;
 const int32 At=AccessorySlotChoice->FindOptionIndex(Value);if(!AccessorySlots.IsValidIndex(At))return;
 AccessorySlot=AccessorySlots[At];OKReaderMods::SetAccessorySlot(this,AccessorySlot);
 // The category stays (髮飾 of slot 1 → 髮飾 of slot 2). By its number: the words after 「：」 are a translation now.
 int32 Category=0;
 if(AppearanceTarget){const FString Shown=AppearanceTarget->GetSelectedOption();for(auto T:AppearanceTargets)if(TargetLabel(T)==Shown){Category=TargetCategory(T);break;}}
 AppearanceScope={AccessorySlotScope()};
 // The slot's own category when it holds something (current), else the category shown before.
 FString Preferred;for(const auto& C:AppearanceCurrent)if(C.Key.StartsWith(AccessorySlotScope())){for(auto T:AppearanceTargets)if(T->GetStringField(TEXT("key"))==C.Key){Preferred=TargetLabel(T);break;}break;}
 if(Preferred.IsEmpty()&&Category)for(auto T:AppearanceTargets)if(T->GetStringField(TEXT("key")).StartsWith(AccessorySlotScope())&&TargetCategory(T)==Category){Preferred=TargetLabel(T);break;}
 FillAppearanceTargets(Preferred);
}
// The target list as AppearanceScope keeps it: Preferred stays chosen when it is in the list, else the first.
void UOKCharacterController::FillAppearanceTargets(const FString& Preferred){
 if(!AppearanceTarget)return;
 if(AccessorySlotChoice)AccessorySlotChoice->SetVisibility(AppearanceScope.Num()==1&&AppearanceScope[0].StartsWith(TEXT("accessory"))?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
 TArray<FString> Labels;
 auto Offered=[this](const FString& Key)
 {
  if(!OKReaderUi::Active().Style.bMakerLayout||!EditorClothesModels||!Entries.IsValidIndex(SelectedIndex)||
   PropertySource!=Entries[SelectedIndex].Path||PropertyOutfit!=OutfitIndex||bPropertyBusy)return true;
  if(Key.StartsWith(TEXT("sub"))&&Key.Len()==6)
  {
   const TSharedPtr<FJsonObject>* Top=nullptr;
   if(!EditorClothesModels->TryGetObjectField(TEXT("0"),Top))return true;
   const int32 Kind=(*Top)->GetIntegerField(TEXT("top_kind"));
   return (Kind==1&&Key.StartsWith(TEXT("sub20")))||(Kind==2&&Key.StartsWith(TEXT("sub21")));
  }
  const FString Prefix=Key.StartsWith(TEXT("pattern"))?TEXT("pattern"):Key.StartsWith(TEXT("emblem"))?TEXT("emblem"):FString();
  if(Prefix.IsEmpty())return true;
  FString Garment,Layer;
  if(!Key.RightChop(Prefix.Len()).Split(TEXT("_"),&Garment,&Layer)||!Layer.IsNumeric())return true;
  const TSharedPtr<FJsonObject>* Model=nullptr;
  if(!EditorClothesModels->TryGetObjectField(Garment,Model))return true;
  const TArray<TSharedPtr<FJsonValue>>* Flags=nullptr;
  const int32 Index=FCString::Atoi(*Layer);
  if(!(*Model)->TryGetArrayField(Prefix==TEXT("pattern")?TEXT("use_color"):TEXT("emblem"),Flags)||!Flags->IsValidIndex(Index))return true;
  return (*Flags)[Index]->IsNull()||(*Flags)[Index]->AsBool();
 };
 // In the scope's order (頭髮: 後髮 … before 光澤), the catalog's order within each prefix.
 if(AppearanceScope.IsEmpty())for(auto T:AppearanceTargets)Labels.Add(TargetLabel(T));
 for(const FString& P:AppearanceScope)for(auto T:AppearanceTargets){
  const FString Key=T->GetStringField(TEXT("key"));
  // A leading '=' selects one key, even when another key shares its prefix (lip and lipline).
  if((P.StartsWith(TEXT("="))?Key.Equals(P.RightChop(1)):Key.StartsWith(P))&&Offered(Key))Labels.AddUnique(TargetLabel(T));
 }
 // One accessory slot: the category the slot holds (current) rather than 髮飾 first.
 FString Chosen=Labels.Contains(Preferred)?Preferred:FString();
 if(Chosen.IsEmpty()&&AppearanceScope.Num()==1&&AppearanceScope[0].StartsWith(TEXT("accessory")))for(auto T:AppearanceTargets){const FString L=TargetLabel(T);if(Labels.Contains(L)&&AppearanceCurrent.Contains(T->GetStringField(TEXT("key")))){Chosen=L;break;}}
 if(Chosen.IsEmpty()&&Labels.Num())Chosen=Labels[0];
 bool Same=Labels.Num()==AppearanceTarget->GetOptionCount();for(int32 I=0;Same&&I<Labels.Num();++I)Same=AppearanceTarget->GetOptionAtIndex(I)==Labels[I];
 if(!Same){AppearanceTarget->ClearOptions();for(const FString& L:Labels)AppearanceTarget->AddOption(L);}
 if(AppearanceTarget->GetSelectedOption()!=Chosen||!Same)AppearanceTarget->SetSelectedOption(Chosen);
 // SetSelectedOption fires OnAppearanceTarget only for a change: the page is built here otherwise.
 FString Key;for(auto T:AppearanceTargets)if(TargetLabel(T)==Chosen){Key=T->GetStringField(TEXT("key"));break;}
 if(Key!=AppearanceTargetKey||AppearanceButtons.IsEmpty())OnAppearanceTarget(Chosen,ESelectInfo::Direct);
 if(Labels.IsEmpty()&&AppearanceStatus)AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.nothing_here"))));
}
void UOKCharacterController::OnAppearanceGoRoot(){if(OnWantGameRootSettings)OnWantGameRootSettings();}
// The catalog's status while it is built: the first build reads every abdata bundle and zipmod (minutes), later ones the
// cache under Saved/AppearanceEditor/cache (seconds). Called from NativeTick; changes the text once a second.
void UOKCharacterController::TickAppearanceCatalogStatus(){
 if(AppearanceCatalogStarted<=0||!bAppearanceBusy||!AppearanceStatus)return;
 const int32 Second=int32(FPlatformTime::Seconds()-AppearanceCatalogStarted);if(Second==AppearanceCatalogShownSecond)return;AppearanceCatalogShownSecond=Second;
 auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("seconds"),Second);
 AppearanceStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.appearance.building"),Args)));
}
// A path that was set but is not there must not read as "nothing is set": the folder can be renamed or on a
// drive that is not mounted, and then every picker page is simply empty with nothing said (2026-11-19: the
// version-controlled Root pointed at a folder that no longer existed, and the pages were blank in silence).
FString UOKCharacterController::GameRootProblem() const
{
 auto* Root=UKKGameRoot::Get();const FString Dir=Root?Root->Root:FString();
 if(Dir.IsEmpty())return OKReaderT(TEXT("reader.appearance.no_game_folder"));
 auto Says=[&Dir](const TCHAR* Id){auto A=MakeShared<FJsonObject>();A->SetStringField(TEXT("path"),Dir);return OKReaderMsg(Id,A);};
 if(!IFileManager::Get().DirectoryExists(*Dir))return Says(TEXT("reader.appearance.game_folder_missing"));
 if(!IFileManager::Get().DirectoryExists(*(Dir/TEXT("abdata"))))return Says(TEXT("reader.appearance.no_abdata"));
 if(!IFileManager::Get().DirectoryExists(*(Dir/TEXT("mods"))))return Says(TEXT("reader.appearance.no_mods"));
 return FString();
}
void UOKCharacterController::RefreshAppearanceCatalog(bool bSelectNewestSlot){
 if(MaterializeAppearance([bSelectNewestSlot](UOKCharacterController* G){G->RefreshAppearanceCatalog(bSelectNewestSlot);}))return;
 auto* Root=UKKGameRoot::Get();AppearanceRoot=Root?Root->Root:FString();
 const FString Problem=GameRootProblem();
 if(!Problem.IsEmpty())
 {
  // Nothing to list without the game's abdata/ and mods/: say where to set it instead of leaving the pickers blank.
  AppearanceTargets.Reset();AppearanceItems.Reset();AppearanceFiltered.Reset();AppearanceCurrent.Reset();AppearanceCatalogPath.Reset();
  if(AppearanceTarget)AppearanceTarget->ClearOptions();if(AppearanceGrid)AppearanceGrid->ClearChildren();
  const FString Where=Problem+TEXT("。");
  UE_LOG(LogTemp,Warning,TEXT("OK appearance catalogue unavailable: %s"),*Problem);
  // Loud on the reader's own screen too, not only on the Gallery's status line: a Root that was set but is not
  // there used to leave every picker page blank with nothing said.
  ScreenNote(7,20.f,FColor::Red,Problem+OKReaderT(TEXT("reader.appearance.go_set_root")));
  AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.need_game_folder"))+Where));
  if(AppearanceRootButton)AppearanceRootButton->SetVisibility(ESlateVisibility::Visible);
  return;
 }
 if(AppearanceRootButton)AppearanceRootButton->SetVisibility(ESlateVisibility::Collapsed);
 // 上一頁的格子與縮圖先清掉：不清的話切到頭髮頁的那幾秒，左邊還掛著「配件欄 11／頭飾」和配件的縮圖，
 // 看的人以為新頁沒反應（2026-12-18 走查 C11）。清的是畫面，不是資料（失敗時原本的清單還在）。
 if(AppearanceGrid)AppearanceGrid->ClearChildren();AppearanceButtons.Reset();AppearanceTextures.Reset();
 bAppearanceBusy=true;AppearanceCatalogStarted=FPlatformTime::Seconds();AppearanceCatalogShownSecond=-1;TickAppearanceCatalogStatus();auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("catalog"));R->SetStringField(TEXT("card"),Entries[SelectedIndex].Path);R->SetNumberField(TEXT("outfit"),OutfitIndex);
 const int32 Selection=SelectedIndex,Outfit=OutfitIndex,Generation=LoadGeneration;
 RunAppearanceRequest(R,[Selection,Outfit,Generation,bSelectNewestSlot](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error){G->bAppearanceBusy=false;G->AppearanceCatalogStarted=0;if(Selection!=G->SelectedIndex||Outfit!=G->OutfitIndex||Generation!=G->LoadGeneration)return;if(!Data){G->AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.catalog_failed"))+Error));return;}
  G->AppearanceThumbPaths.Reset();
  G->AppearanceTargets.Reset();G->AppearanceItems.Reset();G->AppearanceTarget->ClearOptions();
  for(auto V:Data->GetArrayField(TEXT("targets")))G->AppearanceTargets.Add(V->AsObject());for(auto V:Data->GetArrayField(TEXT("items")))G->AppearanceItems.Add(V->AsObject());
  // What the card has now: marked in the grid; a mod not installed here is told in the status line.
  G->AppearanceCurrent.Reset();const TSharedPtr<FJsonObject>* Current=nullptr;
  if(Data->TryGetObjectField(TEXT("current"),Current))for(const auto& P:(*Current)->Values){const TSharedPtr<FJsonObject> O=P.Value.IsValid()?P.Value->AsObject():nullptr;if(!O)continue;const FString Key(P.Key);G->AppearanceCurrent.Add(Key,O);FString Item;if(O->TryGetStringField(TEXT("item"),Item)&&!Item.IsEmpty())G->AppearanceSelectedKeys.Add(Key,Item);}
  // The page opens on the eyebrow target (by its key: 「眉毛種類」 is only its Traditional Chinese name).
  FString Chosen;
  for(auto T:G->AppearanceTargets)if(T->GetStringField(TEXT("key"))==TEXT("eyebrow")){Chosen=TargetLabel(T);break;}
  for(auto T:G->AppearanceTargets){if(bSelectNewestSlot&&T->GetStringField(TEXT("key")).StartsWith(TEXT("accessory"))&&T->GetIntegerField(TEXT("category"))==121)Chosen=TargetLabel(T);}
  G->AppearanceCatalogPath=G->Entries.IsValidIndex(G->SelectedIndex)?G->Entries[G->SelectedIndex].Path:FString();G->AppearanceCatalogOutfit=G->OutfitIndex;
  G->RefreshAccessorySlots();
  // A slot just added: the reader's 飾品 page moves to it (its scope is one slot's categories).
  if(bSelectNewestSlot&&G->AccessorySlots.Num()){
   G->AccessorySlot=G->AccessorySlots.Last();
   if(G->AppearanceScope.Num()==1&&G->AppearanceScope[0].StartsWith(TEXT("accessory")))G->AppearanceScope={G->AccessorySlotScope()};
   G->RefreshAccessorySlots();
  }
  G->FillAppearanceTargets(Chosen);
  // **A catalogue that answered with nothing, while the four-case check above saw no problem.** `GameRootProblem`
  // only asks whether `abdata/` and `mods/` are there, so a half-installed game (both folders present, neither
  // answering) walks straight past it: the request comes back `valid:true` with `items: []`, every picker page
  // draws blank and, before this, nothing anywhere said the zero. ok-extract says it in the log on its side
  // (`appearance.rs` catalog_line, both to Unreal's log and to stderr); this is the half the user can see.
  if(G->AppearanceItems.IsEmpty())
  {
   const FString Problem=G->GameRootProblem();
   auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),G->AppearanceRoot);
   const FString Say=Problem.IsEmpty()
    ?OKReaderMsg(TEXT("reader.appearance.catalog_empty"),Args)
    :Problem+OKReaderT(TEXT("reader.appearance.go_set_root"));
   UE_LOG(LogTemp,Warning,TEXT("OK appearance catalogue answered with 0 items: root=%s problem=%s"),
    *G->AppearanceRoot,Problem.IsEmpty()?TEXT("(none -- abdata/ and mods/ are both there)"):*Problem);
   G->ScreenNote(7,20.f,FColor::Red,Say);
   if(G->AppearanceStatus)G->AppearanceStatus->SetText(FText::FromString(Say));
  }
 });
}
void UOKCharacterController::OnCloseAppearance(){if(MaterializeAppearance([](UOKCharacterController* G){G->OnCloseAppearance();}))return;if(AppearancePanel)AppearancePanel->SetVisibility(ESlateVisibility::Collapsed);if(MotionPanel)MotionPanel->SetVisibility(bModelLayout?ESlateVisibility::Visible:ESlateVisibility::Collapsed);WarmClothingPreviews();}
void UOKCharacterController::OnAppearanceTarget(FString Value,ESelectInfo::Type){
 const FString Previous=AppearanceTargetKey;
 for(auto T:AppearanceTargets)if(TargetLabel(T)==Value){AppearanceTargetKey=T->GetStringField(TEXT("key"));break;}
 // Maker panels with a dedicated selector are independent. A query typed
 // in an eyelash picker must not filter the hair or the fixed mole presets.
 const bool bLayoutPreset=AppearanceTargetKey==TEXT("mole_layout")||AppearanceTargetKey.StartsWith(TEXT("facepaint_layout"));
 const bool bDedicated=AppearanceScope.Num()==1&&AppearanceScope[0].StartsWith(TEXT("="));
 if(Previous!=AppearanceTargetKey&&OKReaderUi::Active().Style.MakerFace()&&(bDedicated||bLayoutPreset)
  &&AppearanceSearch&&!AppearanceSearch->GetText().IsEmpty()){
  TGuardValue<bool> Guard(bAppearanceBusy,true);
  AppearanceSearch->SetText(FText::GetEmpty());
 }
 AppearancePage=0;bAppearanceJumpToChosen=true;++AppearanceListGeneration;RebuildAppearancePage();
}
void UOKCharacterController::OnAppearanceSearch(const FText&){AppearancePage=0;RebuildAppearancePage();}
void UOKCharacterController::OnAppearancePrev(){AppearancePage=FMath::Max(0,AppearancePage-1);RebuildAppearancePage(true);}
void UOKCharacterController::OnAppearanceNext(){AppearancePage++;RebuildAppearancePage(true);}
void UOKCharacterController::OnAppearanceRandom(){if(!bAppearanceBusy&&!AppearanceFiltered.IsEmpty())ApplyAppearanceItem(AppearanceItems[AppearanceFiltered[FMath::RandRange(0,AppearanceFiltered.Num()-1)]]->GetStringField(TEXT("key")));}
void UOKCharacterController::OnAppearanceReset(){ApplyAppearanceItem(FString());}
void UOKCharacterController::OnAddAccessorySlot(){ApplyAppearanceItem(TEXT("__add_accessory_slot"));}
void UOKCharacterController::PickedAppearance(const FString& Target,const FString& Item){
 const TSharedPtr<FJsonObject> Was=AppearanceCurrent.FindRef(Target);const TSharedPtr<FJsonObject>* First=nullptr;
 auto Now=MakeShared<FJsonObject>();Now->SetStringField(TEXT("item"),Item);
 for(const auto& Row:AppearanceItems)if(Row->GetStringField(TEXT("key"))==Item){
  const TSharedPtr<FJsonObject>* Entry=nullptr;FString Name;
  if(Row->TryGetObjectField(TEXT("entry"),Entry)){(*Entry)->TryGetStringField(TEXT("name"),Name);double Id=0;if((*Entry)->TryGetNumberField(TEXT("id"),Id))Now->SetNumberField(TEXT("id"),Id);
   if(Name.IsEmpty()){auto A=MakeShared<FJsonObject>();A->SetNumberField(TEXT("id"),Id);Name=OKReaderMsg(TEXT("reader.appearance.type_n"),A);}}
  Now->SetStringField(TEXT("name"),Name);FString Guid;if(Row->TryGetStringField(TEXT("guid"),Guid))Now->SetStringField(TEXT("guid"),Guid);break;}
 // What the card had when the catalogue was read, for the status line.
 if(Was)Now->SetObjectField(TEXT("before"),Was->TryGetObjectField(TEXT("before"),First)?*First:Was);
 AppearanceCurrent.Add(Target,Now);AppearanceSelectedKeys.Add(Target,Item);
}
void UOKCharacterController::RebuildAppearancePage(bool bTurned){
 // The kinds of her face are on the page: what the first click needs is made ready.
 for(const auto& T:AppearanceTargets)if(FString Section;T->GetStringField(TEXT("key"))==AppearanceTargetKey&&T->TryGetStringField(TEXT("section"),Section)&&Section==TEXT("face")){PrepareLiveEdit(TEXT("face."));break;}
 const double T0=FPlatformTime::Seconds();
 if(!AppearanceGrid||bAppearanceBusy)return;int32 Category=-1;bool bPreset=false;
 for(auto T:AppearanceTargets)if(T->GetStringField(TEXT("key"))==AppearanceTargetKey){
  Category=T->GetIntegerField(TEXT("category"));bPreset=T->GetStringField(TEXT("block"))==TEXT("Preset");break;
 }
 if(AppearanceResetButton)AppearanceResetButton->SetIsEnabled(!bPreset);
 const FString Search=AppearanceSearch->GetText().ToString();if(!bTurned)AppearanceFiltered.Reset();if(!bTurned)for(int32 I=0;I<AppearanceItems.Num();++I){auto Item=AppearanceItems[I];auto E=Item->GetObjectField(TEXT("entry"));if(E->GetIntegerField(TEXT("category_no"))!=Category)continue;
  if(Search.IsEmpty()){AppearanceFiltered.Add(I);continue;}
  // The haystack is what the tiles show, so a search in the reader's language finds what is on screen.
  const FString Text=OKReaderT(Item->GetStringField(TEXT("source")).IsEmpty()?TEXT("reader.appearance.stock"):TEXT("reader.appearance.mod"))+TEXT(" ")+OKReaderT(TEXT("reader.appearance.type_word"))+TEXT(" ")+E->GetStringField(TEXT("name"))+TEXT(" ")+FString::FromInt(E->GetIntegerField(TEXT("id")))+TEXT(" ")+Item->GetStringField(TEXT("source"));if(!Text.Contains(Search))continue;AppearanceFiltered.Add(I);}
 // A target just chosen opens on the page of what the card has.
 if(bAppearanceJumpToChosen){bAppearanceJumpToChosen=false;const FString Chosen=AppearanceSelectedKeys.FindRef(AppearanceTargetKey);if(!Chosen.IsEmpty())for(int32 I=0;I<AppearanceFiltered.Num();++I)if(AppearanceItems[AppearanceFiltered[I]]->GetStringField(TEXT("key"))==Chosen){AppearancePage=I/32;break;}}
 AppearancePage=FMath::Clamp(AppearancePage,0,FMath::Max(0,(AppearanceFiltered.Num()-1)/32));++AppearancePageGeneration;AppearanceThumbNext=0;AppearanceButtons.Reset();AppearanceTextures.Reset();
 // The tiles stay from page to page and take the new items: making 32 of them, here and again in the DreamGUI reader that
 // mirrors them, stopped the picture for 100-250 ms at every page (2026-12-22).
 const double T1=FPlatformTime::Seconds();
 const int32 First=AppearancePage*32,Count=FMath::Clamp(AppearanceFiltered.Num()-First,0,32);
 while(AppearanceGrid->GetChildrenCount()<Count)
 {
  auto* B=WidgetTree->ConstructWidget<UOKAppearanceButton>();B->Owner=this;B->OnClicked.AddDynamic(B,&UOKAppearanceButton::SelectItem);
  auto* Box=WidgetTree->ConstructWidget<USizeBox>();Box->SetWidthOverride(124);auto* Col=WidgetTree->ConstructWidget<UVerticalBox>();Box->SetContent(Col);B->SetContent(Box);
  B->Thumbnail=WidgetTree->ConstructWidget<UImage>();B->Thumbnail->SetDesiredSizeOverride(FVector2D(104,104));
  auto* ThumbBox=WidgetTree->ConstructWidget<USizeBox>();ThumbBox->SetWidthOverride(104);ThumbBox->SetHeightOverride(104);ThumbBox->SetContent(B->Thumbnail);Col->AddChild(ThumbBox);
  B->ThumbnailStatus=WidgetTree->ConstructWidget<UTextBlock>();B->ThumbnailStatus->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",12));Col->AddChild(B->ThumbnailStatus);
  B->Caption=WidgetTree->ConstructWidget<UTextBlock>();B->Caption->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));B->Caption->SetAutoWrapText(true);Col->AddChild(B->Caption);
  AppearanceGrid->AddChild(B);
 }
 const FString Chosen=AppearanceSelectedKeys.FindRef(AppearanceTargetKey);
 for(int32 At=0;At<AppearanceGrid->GetChildrenCount();++At)
 {
  auto* B=Cast<UOKAppearanceButton>(AppearanceGrid->GetChildAt(At));if(!B)continue;
  B->SetVisibility(At<Count?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
  // No picture of the page before under the new name, not even for a frame.
  B->Thumbnail->SetBrush(FSlateNoResource());B->Thumbnail->SetDesiredSizeOverride(FVector2D(104,104));
  B->ThumbnailStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.thumb_loading"))));B->ThumbnailStatus->SetVisibility(ESlateVisibility::Visible);
  if(At>=Count){B->ItemKey.Reset();B->bChosen=false;continue;}
  auto Item=AppearanceItems[AppearanceFiltered[First+At]];auto E=Item->GetObjectField(TEXT("entry"));
  B->ItemKey=Item->GetStringField(TEXT("key"));B->bChosen=Chosen==B->ItemKey;
  B->SetBackgroundColor(B->bChosen?FLinearColor(.95f,.45f,.25f):FLinearColor::White);
  B->SetToolTipText(FText::FromString(E->GetStringField(TEXT("name"))+TEXT("\n")+Item->GetStringField(TEXT("source"))));
  auto A=MakeShared<FJsonObject>();A->SetNumberField(TEXT("id"),E->GetIntegerField(TEXT("id")));
  A->SetStringField(TEXT("source"),OKReaderT(Item->GetStringField(TEXT("source")).IsEmpty()?TEXT("reader.appearance.stock"):TEXT("reader.appearance.mod")));
  // 目錄有名字就用名字：3,546 個格子幾乎都寫「類型 N · 模組」，而套用之後狀態列寫得出真名 —— 同一份資料，
  // 只是這裡一直沒讀（提示字串早就讀了 `entry.name`）。沒有名字的才退回編號（2026-12-18 走查 B3）。
  const FString Named=E->GetStringField(TEXT("name"));A->SetStringField(TEXT("name"),Named);
  B->Caption->SetText(FText::FromString(OKReaderMsg(Named.IsEmpty()?TEXT("reader.appearance.tile_caption"):TEXT("reader.appearance.tile_caption_named"),A)));
  AppearanceButtons.Add(B);
  // Its picture is known: shown with the page, not asked for again (a pick builds the page once more).
  if(const FString* Path=AppearanceThumbPaths.Find(B->ItemKey))
  {
   if(Path->IsEmpty())B->ThumbnailStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.no_thumb"))));
   else if(AppearanceThumbCache.Contains(*Path))if(UTexture2D* T=CachedThumb(*Path)){AppearanceTextures.Add(T);B->Thumbnail->SetBrushFromTexture(T);B->ThumbnailStatus->SetText(FText::GetEmpty());B->ThumbnailStatus->SetVisibility(ESlateVisibility::Collapsed);}
  }
 }
 const double T2=FPlatformTime::Seconds();
 {auto A=MakeShared<FJsonObject>();A->SetNumberField(TEXT("page"),AppearancePage+1);A->SetNumberField(TEXT("pages"),FMath::Max(1,(AppearanceFiltered.Num()+31)/32));AppearancePageText->SetText(FText::FromString(OKReaderMsg(TEXT("reader.appearance.page_of"),A)));}
 {auto A=MakeShared<FJsonObject>();A->SetNumberField(TEXT("count"),AppearanceFiltered.Num());AppearanceStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.appearance.item_count"),A)+CurrentAppearanceNote()));}
 const double T3=FPlatformTime::Seconds();
 LoadAppearanceThumbnails();
 UE_LOG(LogTemp,Verbose,TEXT("OK picker page: turned=%d list %.1f tiles %.1f note %.1f ask %.1f ms"),bTurned,(T1-T0)*1000.,(T2-T1)*1000.,(T3-T2)*1000.,(FPlatformTime::Seconds()-T3)*1000.);
}
void UOKCharacterController::LoadAppearanceThumbnails(){
 // Eight at a time, shown as they come: a page of 32 used to stay blank until the slowest of its archives was read.
 constexpr int32 Batch=8;
 if(bAppearanceThumbBusy)return;
 const int32 Generation=AppearancePageGeneration;
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("thumbnails"));
 TArray<TSharedPtr<FJsonValue>> Keys;TArray<FString> Asked;
 for(;AppearanceThumbNext<AppearanceButtons.Num()&&Asked.Num()<Batch;++AppearanceThumbNext)
 {
  UOKAppearanceButton* B=AppearanceButtons[AppearanceThumbNext];const FString& Item=B->ItemKey;
  if(const FString* Known=AppearanceThumbPaths.Find(Item))
  {
   if(Known->IsEmpty())continue;
   // In memory: on the tile since the page was built, or only now -- the batch before this one read it for another item.
   if(AppearanceThumbCache.Contains(*Known))if(UTexture2D* T=CachedThumb(*Known)){AppearanceTextures.AddUnique(T);B->Thumbnail->SetBrushFromTexture(T);B->ThumbnailStatus->SetText(FText::GetEmpty());B->ThumbnailStatus->SetVisibility(ESlateVisibility::Collapsed);continue;}
  }
  Asked.Add(Item);Keys.Add(MakeShared<FJsonValueString>(Item));
 }
 if(Asked.IsEmpty())return;
 bAppearanceThumbBusy=true;
 R->SetArrayField(TEXT("keys"),Keys);
 RunAppearanceRequest(R,[Generation,Asked](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error){
  G->bAppearanceThumbBusy=false;
  // The page was turned meanwhile: this answer belongs to tiles that are gone.
  if(Generation!=G->AppearancePageGeneration){G->LoadAppearanceThumbnails();return;}
  if(!Data)G->AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.thumb_failed"))+Error));
  TMap<FString,FString> Paths;
  if(Data)for(auto V:Data->GetArrayField(TEXT("thumbnails"))){auto Row=V->AsObject();FString Path;Row->TryGetStringField(TEXT("path"),Path);Paths.Add(Row->GetStringField(TEXT("key")),Path);G->AppearanceThumbPaths.Add(Row->GetStringField(TEXT("key")),Path);}
  // The pictures not in memory yet are unpacked on a worker: eight of them here were 20-70 ms of one frame.
  TArray<FString> Fresh;
  for(const auto& Each:Paths)if(!Each.Value.IsEmpty()&&!G->AppearanceThumbCache.Contains(Each.Value))Fresh.AddUnique(Each.Value);
  G->bAppearanceThumbBusy=true;
  FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
  Async(EAsyncExecution::ThreadPool,[Weak=TWeakObjectPtr<UOKCharacterController>(G),Generation,Asked,Paths=MoveTemp(Paths),Fresh=MoveTemp(Fresh)]() mutable
  {
   TMap<FString,FThumbPixels> Read;
   for(const FString& Path:Fresh){FThumbPixels Pixels;if(ReadThumbnail(Path,Pixels))Read.Add(Path,MoveTemp(Pixels));}
   AsyncTask(ENamedThreads::GameThread,[Weak,Generation,Asked=MoveTemp(Asked),Paths=MoveTemp(Paths),Read=MoveTemp(Read)]
   {
    UOKCharacterController* G=Weak.Get();if(!G)return;
    G->bAppearanceThumbBusy=false;
    const double T0=FPlatformTime::Seconds();
    if(Generation==G->AppearancePageGeneration)for(UOKAppearanceButton* B:G->AppearanceButtons)
    {
     if(!B||!Asked.Contains(B->ItemKey))continue;
     const FString Path=Paths.FindRef(B->ItemKey);
     if(const FThumbPixels* Pixels=Read.Find(Path);Pixels&&!G->AppearanceThumbCache.Contains(Path))
      if(UTexture2D* Made=ThumbnailTexture(*Pixels)){G->AppearanceThumbCache.Add(Path,Made);++G->AppearanceThumbDecodes;}
     if(UTexture2D* T=G->CachedThumb(Path)){G->AppearanceTextures.Add(T);B->Thumbnail->SetBrushFromTexture(T);B->ThumbnailStatus->SetText(FText::GetEmpty());B->ThumbnailStatus->SetVisibility(ESlateVisibility::Collapsed);}
     else B->ThumbnailStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.no_thumb"))));
    }
    const double T1=FPlatformTime::Seconds();
    G->LoadAppearanceThumbnails();
    UE_LOG(LogTemp,Verbose,TEXT("OK picker pictures: %d new, shown %.1f ask %.1f ms"),Read.Num(),(T1-T0)*1000.,(FPlatformTime::Seconds()-T1)*1000.);
   });
  });
 },nullptr,true);	// no bar: each tile says it is reading

}
bool UOKCharacterController::MaterializeAppearance(TFunction<void(UOKCharacterController*)> Complete){
 // Saving, opening and leaving the card all pass here: live edits are written first. When they cannot be, the person is
 // told (FinishLiveSave) and the step does not run without them.
 if(DeferForLiveEdits([Complete](UOKCharacterController* G,const FString& Error){if(Error.IsEmpty())Complete(G);}))return true;
 if(!Selected.DeferredPreview)return false;
 if(bAppearanceBusy||bPropertyBusy||bLoadInFlight||!Entries.IsValidIndex(SelectedIndex))return true;
 auto Job=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 const FString Output=AppearanceWorkFolder(Entries[SelectedIndex].Path)/(FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".png"));
 const FString Before=Entries[SelectedIndex].Path;const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 bAppearanceBusy=true;SetIsEnabled(false);TWeakObjectPtr<UOKCharacterController> Weak(this);
 const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.appearance.busy_write_card")));
 Async(EAsyncExecution::ThreadPool,[Weak,Job,Output,Before,Selection,Generation,Outfit,Busy,Complete=MoveTemp(Complete)]() mutable {
  FString Error;const bool Saved=UKKCardWriter::SaveWithEdits(Job->Card,Output,Error);
  AsyncTask(ENamedThreads::GameThread,[Weak,Job,Output,Before,Selection,Generation,Outfit,Saved,Error,Busy,Complete=MoveTemp(Complete)]() mutable {
   auto* G=Weak.Get();if(!G)return;G->bAppearanceBusy=false;G->SetIsEnabled(true);
   if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;
   if(!Saved){if(G->AppearanceStatus)G->AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.save_failed"))+Error));return;}
   G->Selected=MoveTemp(Job->Card);G->SetWorkingCardPath(Output);
   if(G->PreviewCardPath==Before)G->PreviewCardPath=Output;
   if(G->AppearanceContextPath==Before)G->AppearanceContextPath=Output;
   G->ResetClothingPreviews(PortableGallerySignature(Output)+TEXT("|outfit=")+FString::FromInt(Outfit)+TEXT("|mode=portable"));
   Complete(G);
  });
 });
 return true;
}
bool UOKCharacterController::ApplyPreparedAppearance(const FString& Key){
 const FString Target=AppearanceTargetKey;
 if(ApplyPreparedGeometry(Key))return true;
 const bool Supported=Target==TEXT("eyebrow")||Target==TEXT("eyeline_up")||Target==TEXT("eyeline_down")||Target==TEXT("eye_white")||Target==TEXT("eye_hi_up")||Target==TEXT("eye_hi_down")||Target==TEXT("nose")||
  Target==TEXT("pupil0")||Target==TEXT("pupil1")||Target==TEXT("gradation0")||Target==TEXT("gradation1");
 if(!Supported||!AppearanceContext||AppearanceContextPath!=Entries[SelectedIndex].Path||AppearanceContextGeneration!=LoadGeneration||AppearanceContextOutfit!=OutfitIndex||!IsValid(PreviewActor.Get())||!PreviewActor->Session.IsPortable())return false;
 const FString Folder=FPaths::ProjectSavedDir()/TEXT("AppearanceEditor");IFileManager::Get().MakeDirectory(*Folder,true);
 const double SnapshotAt=FPlatformTime::Seconds();
 auto Job=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>();auto Context=AppearanceContext;
 // Candidate metadata/checkpoint owns the complete next card. Only these
 // pending typed edits are merged back; copying the old 100MB APNG on the
 // game thread serves no purpose on this path.
 CopyPendingHeadEdits(Selected,Job->Card);Job->SnapshotMs=(FPlatformTime::Seconds()-SnapshotAt)*1000.;
 const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 bAppearanceBusy=true;if(ShapePanel)ShapePanel->SetIsEnabled(false);AppearanceTarget->SetIsEnabled(false);AppearanceSearch->SetIsEnabled(false);
 AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.applying"))));
 TWeakObjectPtr<UOKCharacterController> Weak(this);
 const double Queued=FPlatformTime::Seconds();
 const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.appearance.busy_apply")));
 Async(EAsyncExecution::ThreadPool,[Weak,Context,Job,Selection,Generation,Outfit,Target,Key,Queued,Busy]{
  Job->QueueMs=(FPlatformTime::Seconds()-Queued)*1000.;
  FString Error;double Start=FPlatformTime::Seconds();auto Candidate=Context->Prepare(Target,Key,Error);
  Job->RequestMs=(FPlatformTime::Seconds()-Start)*1000.;
  TSharedPtr<FJsonObject> Preparation;FString PreparationText;
  if(Candidate&&Candidate->Info(PreparationText))FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PreparationText),Preparation);
  TSharedPtr<FOkAppearanceCheckpoint,ESPMode::ThreadSafe> Checkpoint;
  if(Candidate)Checkpoint=Context->Capture(*Candidate,Error);
  Start=FPlatformTime::Seconds();
  // Interactive edits own their exact metadata and immutable all-outfit
  // resources. Complete APNG I/O belongs to save/reload/navigation barriers,
  // rather than the click-to-render critical path.
  TArray<uint8> Raw;
  bool Ready=Checkpoint&&Candidate&&Candidate->CardMetadata(Raw);
  const double MetadataCopyMs=(FPlatformTime::Seconds()-Start)*1000.;
  if(Ready){
   FKKCharacterFile Loaded;Start=FPlatformTime::Seconds();Ready=UKKCardReader::LoadFromBytes(Raw,Loaded,Error);Job->ReadMs=(FPlatformTime::Seconds()-Start)*1000.;
   if(Ready){
    CopyPendingHeadEdits(Job->Card,Loaded);
    Loaded.DeferredPreview=MakeShared<FOKAppearanceDeferredPreview,ESPMode::ThreadSafe>(Checkpoint);
    Job->Card=MoveTemp(Loaded);
   }
  }
  AsyncTask(ENamedThreads::GameThread,[Weak,Context,Job,Candidate,Ready,Error,MetadataCopyMs,Preparation,Selection,Generation,Outfit,Target,Key,Busy]{
   auto* G=Weak.Get();if(!G)return;
   G->bAppearanceBusy=false;if(G->ShapePanel)G->ShapePanel->SetIsEnabled(true);G->AppearanceTarget->SetIsEnabled(true);G->AppearanceSearch->SetIsEnabled(true);
   if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;
   FString Failure=Error;const double Start=FPlatformTime::Seconds();
   const bool Applied=Ready&&Candidate&&IsValid(G->PreviewActor.Get())&&G->PreviewActor->ApplyHeadTextureCandidate(*Context,*Candidate,Failure);
   if(!Applied){
    // No partial candidate is published. A changed source program, layout or
    // pending shape edit uses the established complete transaction instead.
    UE_LOG(LogTemp,Display,TEXT("Appearance prepared transaction fallback target=%s error=%s"),*Target,*Failure);
    G->AppearanceContext.Reset();G->ApplyAppearanceItem(Key);return;
   }
   G->Selected=MoveTemp(Job->Card);G->bIndependentCards=true;
   G->AppearanceSelectedKeys.Add(Target,Key);G->PreviewResourceSignature.Empty();G->ResetClothingPreviews();
   G->AppearanceLastTiming=MakeShared<FJsonObject>();G->AppearanceLastTiming->SetBoolField(TEXT("owned_candidate"),true);G->AppearanceLastTiming->SetBoolField(TEXT("durable_before_commit"),false);G->AppearanceLastTiming->SetBoolField(TEXT("pinned_save_revision"),true);
   G->AppearanceLastTiming->SetBoolField(TEXT("incremental_preview"),true);G->AppearanceLastTiming->SetNumberField(TEXT("native_request_ms"),Job->RequestMs);
   G->AppearanceLastTiming->SetNumberField(TEXT("selected_snapshot_ms"),Job->SnapshotMs);G->AppearanceLastTiming->SetNumberField(TEXT("queue_ms"),Job->QueueMs);
   if(Preparation)G->AppearanceLastTiming->SetObjectField(TEXT("native_preparation"),Preparation);
   G->AppearanceLastTiming->SetNumberField(TEXT("metadata_copy_ms"),MetadataCopyMs);G->AppearanceLastTiming->SetNumberField(TEXT("output_read_ms"),Job->ReadMs);
   G->AppearanceLastTiming->SetNumberField(TEXT("output_save_ms"),Job->SaveMs);G->AppearanceLastTiming->SetNumberField(TEXT("preview_commit_ms"),(FPlatformTime::Seconds()-Start)*1000.);
   // Selection does not change the catalog or thumbnails. Keep existing
   // widgets/textures rather than decoding and uploading the entire page.
   for(UOKAppearanceButton* B:G->AppearanceButtons)B->bChosen=B->ItemKey==Key,B->SetBackgroundColor(B->ItemKey==Key?FLinearColor(.95f,.45f,.25f):FLinearColor::White);
   G->AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.applied"))));
  });
 });
 return true;
}
bool UOKCharacterController::ApplyPreparedGeometry(const FString& Key){
 // Exact-slot accessory geometry. Enabled only after real-display acceptance.
 if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APPEARANCE_GEOMETRY"))!=TEXT("1"))return false;
 const FString Target=AppearanceTargetKey;int32 Category=-1;
 for(auto T:AppearanceTargets)if(T->GetStringField(TEXT("key"))==Target)Category=T->GetIntegerField(TEXT("category"));
 if(!Target.StartsWith(TEXT("accessory"))||Category<121||Category>130)return false;
 if(!AppearanceContext||AppearanceContextPath!=Entries[SelectedIndex].Path||AppearanceContextGeneration!=LoadGeneration||AppearanceContextOutfit!=OutfitIndex||!IsValid(PreviewActor.Get())||!PreviewActor->Session.IsPortable())return false;
 const double SnapshotAt=FPlatformTime::Seconds();
 auto Job=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>();auto Context=AppearanceContext;
 CopyPendingHeadEdits(Selected,Job->Card);Job->SnapshotMs=(FPlatformTime::Seconds()-SnapshotAt)*1000.;
 const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 bAppearanceBusy=true;if(ShapePanel)ShapePanel->SetIsEnabled(false);AppearanceTarget->SetIsEnabled(false);AppearanceSearch->SetIsEnabled(false);
 AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.applying"))));
 TWeakObjectPtr<UOKCharacterController> Weak(this);const double Queued=FPlatformTime::Seconds();
 const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.appearance.busy_apply")));
 Async(EAsyncExecution::ThreadPool,[Weak,Context,Job,Selection,Generation,Outfit,Target,Key,Queued,Busy]{
  Job->QueueMs=(FPlatformTime::Seconds()-Queued)*1000.;
  FString Error;double Start=FPlatformTime::Seconds();auto Candidate=Context->PrepareGeometry(Target,Key,Error);
  Job->RequestMs=(FPlatformTime::Seconds()-Start)*1000.;
  TSharedPtr<FJsonObject> Preparation;FString PreparationText;
  if(Candidate&&Candidate->Info(PreparationText))FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PreparationText),Preparation);
  TSharedPtr<FOkAppearanceCheckpoint,ESPMode::ThreadSafe> Checkpoint;if(Candidate)Checkpoint=Context->Capture(*Candidate,Error);
  TArray<uint8> Raw;Start=FPlatformTime::Seconds();bool Ready=Checkpoint&&Candidate&&Candidate->CardMetadata(Raw);
  const double MetadataCopyMs=(FPlatformTime::Seconds()-Start)*1000.;
  if(Ready){
   FKKCharacterFile Loaded;Start=FPlatformTime::Seconds();Ready=UKKCardReader::LoadFromBytes(Raw,Loaded,Error);Job->ReadMs=(FPlatformTime::Seconds()-Start)*1000.;
   if(Ready){CopyPendingHeadEdits(Job->Card,Loaded);Loaded.DeferredPreview=MakeShared<FOKAppearanceDeferredPreview,ESPMode::ThreadSafe>(Checkpoint);Job->Card=MoveTemp(Loaded);}
  }
  AsyncTask(ENamedThreads::GameThread,[Weak,Context,Job,Candidate,Ready,Error,MetadataCopyMs,Preparation,Selection,Generation,Outfit,Target,Key,Busy]{
   auto* G=Weak.Get();if(!G)return;
   G->bAppearanceBusy=false;if(G->ShapePanel)G->ShapePanel->SetIsEnabled(true);G->AppearanceTarget->SetIsEnabled(true);G->AppearanceSearch->SetIsEnabled(true);
   if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;
   FString Failure=Error;const double Start=FPlatformTime::Seconds();auto Publication=MakeShared<FJsonObject>();
   const bool Applied=Ready&&Candidate&&IsValid(G->PreviewActor.Get())&&G->PreviewActor->ApplyAccessoryGeometryCandidate(*Context,*Candidate,Failure,Publication);
   if(!Applied){
    // Nothing was published. Legacy cards without exact accessory provenance
    // and any rejected candidate use the established complete transaction.
    UE_LOG(LogTemp,Display,TEXT("Appearance geometry transaction fallback target=%s error=%s"),*Target,*Failure);
    G->AppearanceContext.Reset();G->ApplyAppearanceItem(Key);return;
   }
   G->Selected=MoveTemp(Job->Card);G->bIndependentCards=true;
   G->AppearanceSelectedKeys.Add(Target,Key);G->PreviewResourceSignature.Empty();G->ResetClothingPreviews();
   G->AppearanceLastTiming=MakeShared<FJsonObject>();G->AppearanceLastTiming->SetBoolField(TEXT("owned_candidate"),true);G->AppearanceLastTiming->SetBoolField(TEXT("geometry_transaction"),true);
   G->AppearanceLastTiming->SetBoolField(TEXT("durable_before_commit"),false);G->AppearanceLastTiming->SetBoolField(TEXT("pinned_save_revision"),true);
   G->AppearanceLastTiming->SetBoolField(TEXT("incremental_preview"),true);G->AppearanceLastTiming->SetNumberField(TEXT("native_request_ms"),Job->RequestMs);
   G->AppearanceLastTiming->SetNumberField(TEXT("selected_snapshot_ms"),Job->SnapshotMs);G->AppearanceLastTiming->SetNumberField(TEXT("queue_ms"),Job->QueueMs);
   if(Preparation)G->AppearanceLastTiming->SetObjectField(TEXT("native_preparation"),Preparation);
   G->AppearanceLastTiming->SetObjectField(TEXT("geometry_publication"),Publication);
   G->AppearanceLastTiming->SetNumberField(TEXT("metadata_copy_ms"),MetadataCopyMs);G->AppearanceLastTiming->SetNumberField(TEXT("output_read_ms"),Job->ReadMs);
   G->AppearanceLastTiming->SetNumberField(TEXT("output_save_ms"),Job->SaveMs);G->AppearanceLastTiming->SetNumberField(TEXT("preview_commit_ms"),(FPlatformTime::Seconds()-Start)*1000.);
   for(UOKAppearanceButton* B:G->AppearanceButtons)B->bChosen=B->ItemKey==Key,B->SetBackgroundColor(B->ItemKey==Key?FLinearColor(.95f,.45f,.25f):FLinearColor::White);
   G->AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.applied"))));
  });
 });
 return true;
}
FString UOKCharacterController::ShownAppearanceKey(const FString& Target){
 if(!bAppearanceBusy)AppearancePending={};
 return !AppearancePending.Key.IsEmpty()&&AppearancePending.Key==Target?AppearancePending.Value:AppearanceSelectedKeys.FindRef(Target);
}
void UOKCharacterController::ApplyAppearanceItem(const FString& Key){
 const bool bAddSlot=Key==TEXT("__add_accessory_slot");
 const bool bFacePreset=Key==TEXT("__reset_face_preset");
 if(bAppearanceBusy||bPropertyBusy||bLoadInFlight||bAnimationPreparing||PendingAnimationKind>=0||!Entries.IsValidIndex(SelectedIndex)||(!bAddSlot&&!bFacePreset&&AppearanceTargetKey.IsEmpty()))return;
 if(!bAddSlot&&!bFacePreset)AppearancePending={AppearanceTargetKey,Key};
 const bool bAccessoryReplacement=OKReaderUi::Active().Style.bMakerLayout&&AppearanceTargetKey.StartsWith(TEXT("accessory"))&&!bAddSlot&&!Key.IsEmpty();
 const bool bLinkEyes=!MakerLinkedEyeAsset.IsEmpty()&&MakerLinkedEyeAsset==AppearanceTargetKey;
 const bool bKeepParent=!bAccessoryReplacement||OKReaderAccessoryOps::KeepParent();
 const bool bKeepColor=!bAccessoryReplacement||OKReaderAccessoryOps::KeepColor();
 // Shown in the next frame where the face can (OKGalleryLiveEdit.cpp); what it cannot goes on below, and no kind of her
 // face or body loads her model again.
 if(!bAddSlot&&!bFacePreset&&TryLivePick(AppearanceTargetKey,Key))
 {
  // Both eyes at once: the other one's is the same row of the same list. One that cannot goes on below by itself.
  if(bLinkEyes){const TGuardValue<FString> Of(AppearanceTargetKey,AppearanceTargetKey.LeftChop(1)+(AppearanceTargetKey.EndsWith(TEXT("0"))?TEXT("1"):TEXT("0")));if(!TryLivePick(AppearanceTargetKey,Key)){const TGuardValue<bool> OldWay(bPickOldWay,true);ApplyAppearanceItem(Key);}}
  return;
 }
 // A kind of her face or body changes how she looks, not her model: written and shown behind the picture, with no bar.
 bool bLooks=bFacePreset;int32 Scope=bFacePreset;
 for(const auto& T:AppearanceTargets)if(!bAddSlot&&!bFacePreset&&T->GetStringField(TEXT("key"))==AppearanceTargetKey){
  FString Section;T->TryGetStringField(TEXT("section"),Section);Scope=Section==TEXT("face");bLooks=Scope||Section==TEXT("body");}
 if(bLooks&&DeferForLiveEdits([Key,Target=AppearanceTargetKey,bOld=bPickOldWay](UOKCharacterController* G,const FString& Error){
  if(!Error.IsEmpty())return;
  const TGuardValue<FString> Of(G->AppearanceTargetKey,Target);const TGuardValue<bool> OldWay(G->bPickOldWay,bOld);
  G->ApplyAppearanceItem(Key);}))return;
 const FString Before=Entries[SelectedIndex].Path;
 if(!bLooks&&!bAddSlot&&!bLinkEyes&&bKeepParent&&bKeepColor&&ApplyPreparedAppearance(Key))return;
 if(bAddSlot){auto* Root=UKKGameRoot::Get();AppearanceRoot=Root?Root->Root:FString();}
 const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Id=FGuid::NewGuid().ToString(EGuidFormats::Digits),Input=Folder/(Id+TEXT(".input.png")),Output=Folder/(Id+TEXT(".png"));IFileManager::Get().MakeDirectory(*Folder,true);
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 // The page says at once what was picked; her face follows when it is made. Put back when it cannot be.
 const auto WasCurrent=AppearanceCurrent;const auto WasKeys=AppearanceSelectedKeys;
 const auto Picked=[Key,bLinkEyes](UOKCharacterController* G,const FString& Target){G->PickedAppearance(Target,Key);
  if(bLinkEyes&&(Target.StartsWith(TEXT("pupil"))||Target.StartsWith(TEXT("gradation"))))G->PickedAppearance(Target.LeftChop(1)+(Target.EndsWith(TEXT("0"))?TEXT("1"):TEXT("0")),Key);};
 if(bLooks&&!bFacePreset){Picked(this,AppearanceTargetKey);RebuildAppearancePage();}
 bAppearanceBusy=true;if(ShapePanel)ShapePanel->SetIsEnabled(false);AppearancePanel->SetVisibility(ESlateVisibility::Visible);AppearanceTarget->SetIsEnabled(false);AppearanceSearch->SetIsEnabled(false);AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.applying_assets"))));auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),bFacePreset?TEXT("reset_face_preset"):bAddSlot?TEXT("accessory_slot_add"):TEXT("apply"));R->SetStringField(TEXT("card"),Input);R->SetStringField(TEXT("output"),Output);R->SetStringField(TEXT("resources"),OKPortableSplitResources());R->SetStringField(TEXT("target"),bFacePreset?TEXT("head"):AppearanceTargetKey);R->SetStringField(TEXT("item"),Key);R->SetNumberField(TEXT("outfit"),OutfitIndex);
 // 原作卡（沒有可攜快照）的預覽：**只把改好的卡寫出來**，照原作卡那條路開一次就好。
 // 不這樣做的話 `export_edited` 會退回 `portable::shared`，那是「每一套服裝各開一次整張卡」——
 // 走查 B2 量到換一件上衣要 25～28 秒，log 裡 `OKCARD mods named=39` 連出現七次（2026-12-18）。
 // OK 卡與已經是可攜的卡本來就有自己的快路（`export_edited` 開頭那兩個分支），不動它們。
 const bool bRawPreview=!bIndependentCards;
 if(bRawPreview)R->SetBoolField(TEXT("raw_card"),true);
 if(bLinkEyes)R->SetBoolField(TEXT("link_pupils"),true);
 if(!bKeepParent)R->SetBoolField(TEXT("keep_accessory_parent"),false);
 if(!bKeepColor)R->SetBoolField(TEXT("keep_accessory_color"),false);
 const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;const FString Target=AppearanceTargetKey;
 bLooksWriting=bLooks;if(!bLooksBusy)LooksReplay.Reset();
 RunAppearanceRequest(R,[Selection,Generation,Outfit,Target,Key,Output,CardJob,bRawPreview,bFacePreset,bLooks,Scope,Picked,WasCurrent,WasKeys,Before,Asked=FPlatformTime::Seconds()](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Failure){G->bAppearanceBusy=false;G->bLooksWriting=false;if(G->ShapePanel)G->ShapePanel->SetIsEnabled(true);G->AppearanceTarget->SetIsEnabled(true);G->AppearanceSearch->SetIsEnabled(true);if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex)return;if(!Data){G->AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.apply_failed"))+Failure));if(bFacePreset)G->ScreenNote(72,6.f,FColor::Orange,Failure);else if(bLooks){G->AppearanceCurrent=WasCurrent;G->AppearanceSelectedKeys=WasKeys;G->RebuildAppearancePage();}return;}
  G->AppearanceLastTiming=MakeShared<FJsonObject>();
  G->AppearanceLastTiming->SetNumberField(TEXT("input_save_ms"),CardJob->SaveMs);G->AppearanceLastTiming->SetNumberField(TEXT("native_request_ms"),CardJob->RequestMs);
  G->AppearanceLastTiming->SetNumberField(TEXT("output_read_ms"),CardJob->ReadMs);G->AppearanceLastTiming->SetNumberField(TEXT("preview_session_prepare_ms"),CardJob->PreviewPrepareMs);
  // 可攜卡才改旗標：raw_card 寫出來的是**一張原作卡**，要照原作卡那條路開（旗標設成可攜就找不到快照）。
  G->Selected=MoveTemp(CardJob->Card);G->SetWorkingCardPath(Output);if(!bRawPreview)G->bIndependentCards=true;
  if(bFacePreset)
  {
   G->PreviewResourceSignature.Empty();
   G->SyncShapeSliders();
   G->ShowEditedLooks(Before,Scope);
   G->RefreshAppearanceCatalog(true);
   return;
  }
  if(Key!=TEXT("__add_accessory_slot"))G->AppearanceSelectedKeys.Add(Target,Key);
  if(bLooks){Picked(G,Target);UE_LOG(LogTemp,Display,TEXT("OK looks: %s written in %.0f ms"),*Target,(FPlatformTime::Seconds()-Asked)*1000.);}
  // reader.accessory_change: the slot from the target ("accessory<slot>_<category>"); a new slot has none yet.
  if(Key==TEXT("__add_accessory_slot"))OKReaderMods::AccessoryChanged(G,-1,FString(),true);
  else if(Target.StartsWith(TEXT("accessory"))){int32 Slot=0,At=9;while(At<Target.Len()&&FChar::IsDigit(Target[At]))Slot=Slot*10+(Target[At++]-'0');if(At>9)OKReaderMods::AccessoryChanged(G,Slot,Key);}if(Key==TEXT("__add_accessory_slot")){G->RefreshAppearanceCatalog(true);}else{
   const double CommitStart=FPlatformTime::Seconds();
   FString UpdateError;const bool Incremental=CardJob->AppearanceSession&&IsValid(G->PreviewActor.Get())&&G->PreviewActor->ApplyHeadTextureSession(*CardJob->AppearanceSession,UpdateError);
   G->PreviewResourceSignature.Empty();
   if(Incremental){G->PreviewCardPath=Output;UE_LOG(LogTemp,Display,TEXT("Appearance preview committed without model reload target=%s"),*Target);}
   else{if(CardJob->AppearanceSession)UE_LOG(LogTemp,Display,TEXT("Appearance incremental commit fallback: %s"),*UpdateError);if(bLooks)G->ShowEditedLooks(Before,Scope);else G->StartLoad3D(Target.StartsWith(TEXT("accessory"))||Target.StartsWith(TEXT("clothes")));}
   G->AppearanceLastTiming->SetBoolField(TEXT("incremental_preview"),Incremental);G->AppearanceLastTiming->SetNumberField(TEXT("preview_commit_ms"),(FPlatformTime::Seconds()-CommitStart)*1000.);
   // 換一個款式要幾秒，一直只有「總共幾秒」這一個數字（2026-12-18 走查 B2）。這些分段本來就量著，
   // 只是沒人看得到：印出來，才知道下一刀該切哪裡。`load3d` 自己的秒數在它那兩行之間。
   UE_LOG(LogTemp,Display,TEXT("OK appearance apply timings target=%s queue=%.0f input_save=%.0f native=%.0f output_read=%.0f preview_prepare=%.0f commit=%.0f ms incremental=%d"),
    *Target,CardJob->QueueMs,CardJob->SaveMs,CardJob->RequestMs,CardJob->ReadMs,CardJob->PreviewPrepareMs,(FPlatformTime::Seconds()-CommitStart)*1000.,Incremental?1:0);
   ++G->AppearanceListGeneration;G->RebuildAppearancePage();
  }
 },CardJob,bLooks);
}

// The pupil overlay page: Material Editor texture overrides on the eye materials (eye_overlays / eye_overlay_set,
// Docs/READER_UI_APPEARANCE_API.md 9.3). Read from the card as it is now (the edit snapshot), written to a new work card.
void UOKCharacterController::RequestEyeOverlays(){
 if(bEyeOverlayBusy||bAppearanceBusy||bLoadInFlight||!Entries.IsValidIndex(SelectedIndex))return;
 const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Id=FGuid::NewGuid().ToString(EGuidFormats::Digits),Input=Folder/(Id+TEXT(".input.png"));IFileManager::Get().MakeDirectory(*Folder,true);
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("eye_overlays"));R->SetStringField(TEXT("card"),Input);R->SetNumberField(TEXT("outfit"),OutfitIndex);
 if(auto* GameRoot=UKKGameRoot::Get())AppearanceRoot=GameRoot->Root;	// as the catalog: the request reads the game's abdata
 if(bEyeOverlayReread)R->SetBoolField(TEXT("no_bar"),true);
 bEyeOverlayReread=false;
 bEyeOverlayBusy=true;EyeOverlayStatus=OKReaderT(TEXT("reader.appearance.pupil_reading"));++EyeOverlayGeneration;
 const int32 Selection=SelectedIndex,Outfit=OutfitIndex;
 RunAppearanceRequest(R,[Selection,Outfit](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Failure){
  G->bEyeOverlayBusy=false;++G->EyeOverlayGeneration;
  if(Selection!=G->SelectedIndex||Outfit!=G->OutfitIndex){G->EyeOverlayStatus.Reset();return;}
  bool bValid=false;if(Data)Data->TryGetBoolField(TEXT("valid"),bValid);
  G->EyeOverlayStatus.Reset();
  if(!Data||!bValid){G->EyeOverlayData.Reset();FString Why=Failure;if(Data)Data->TryGetStringField(TEXT("error"),Why);G->EyeOverlayStatus=OKReaderT(TEXT("reader.appearance.pupil_read_failed"))+Why;return;}
  G->EyeOverlayData=Data;G->EyeOverlayOutfit=Outfit;G->EyeOverlayCard=G->Entries.IsValidIndex(G->SelectedIndex)?G->Entries[G->SelectedIndex].Path:FString();G->EyeOverlayStatus.Reset();
  UE_LOG(LogTemp,Display,TEXT("Eye overlays read: slots=%d candidates=%d"),Data->GetArrayField(TEXT("slots")).Num(),Data->GetArrayField(TEXT("candidates")).Num());
 },CardJob);
}
bool UOKCharacterController::SetEyeOverlay(const FString& Material,const FString& Property,const FString& Candidate,int32 SkinType,TOptional<bool> PerOutfit,const TArray<int32>& Destinations,bool bWatched){
 const bool bKsox=SkinType!=INDEX_NONE||PerOutfit.IsSet();
 if(bEyeOverlayBusy||bAppearanceBusy||bPropertyBusy||bLoadInFlight||!Entries.IsValidIndex(SelectedIndex)||(!bKsox&&(Material.IsEmpty()||Property.IsEmpty())))return false;
 if(!PendingProperties.IsEmpty()){ScreenNote(72,6.f,FColor::Orange,OKReaderT(TEXT("reader.eyeover.pending_edits")));return false;}
 // Live values not on the card yet move the working card on when they are written: this waits, or its answer would be for a card gone by.
 if(DeferForLiveEdits([=](UOKCharacterController* G,const FString& Error){if(Error.IsEmpty())G->SetEyeOverlay(Material,Property,Candidate,SkinType,PerOutfit,Destinations,bWatched);}))return true;
 const FString CardPath=Entries[SelectedIndex].Path;LiveOverlaysOf=CardPath;
 const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Id=FGuid::NewGuid().ToString(EGuidFormats::Digits),Input=Folder/(Id+TEXT(".input.png")),Output=Folder/(Id+TEXT(".png"));IFileManager::Get().MakeDirectory(*Folder,true);
 auto CardJob=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),bKsox?TEXT("overlays_apply"):TEXT("eye_overlay_set"));R->SetStringField(TEXT("card"),Input);R->SetStringField(TEXT("output"),Output);
 R->SetStringField(TEXT("resources"),OKPortableSplitResources());R->SetNumberField(TEXT("outfit"),OutfitIndex);
 if(bKsox)
 {
  auto Change=MakeShared<FJsonObject>();
  Change->SetStringField(TEXT("plugin"),TEXT("KSOX"));
  if(SkinType!=INDEX_NONE)
  {
   Change->SetNumberField(TEXT("type"),SkinType);
   if(!Destinations.IsEmpty())
   {
    TArray<TSharedPtr<FJsonValue>> Targets;
    for(int32 Target:Destinations)Targets.Add(MakeShared<FJsonValueNumber>(Target));
    Change->SetArrayField(TEXT("copy_to"),Targets);
   }
   else if(Candidate.IsEmpty())Change->SetBoolField(TEXT("clear"),true);
   else Change->SetStringField(TEXT("png"),Candidate);
  }
  if(PerOutfit.IsSet())Change->SetBoolField(TEXT("per_outfit"),PerOutfit.GetValue());
  if(bWatched||(!Candidate.IsEmpty()&&bWatchEyeOverlayFiles))Change->SetBoolField(TEXT("watched"),true);
  R->SetArrayField(TEXT("changes"),{MakeShared<FJsonValueObject>(Change)});
  if(!bIndependentCards)R->SetBoolField(TEXT("raw_card"),true);
 }
 else
 {
  R->SetStringField(TEXT("material"),Material);R->SetStringField(TEXT("property"),Property);
  if(!Candidate.IsEmpty())R->SetStringField(TEXT("candidate"),Candidate);
 }
 AppearanceRoot=OpenedGameRoot.IsEmpty()?UKKGameRoot::UserOrDefaultRoot():OpenedGameRoot;
 if(bKsox&&!bWatched&&SkinType!=INDEX_NONE&&Destinations.IsEmpty())
 {
  EyeOverlayWatch={};
  if(bWatchEyeOverlayFiles&&!Candidate.IsEmpty())WatchEyeOverlayFile(Candidate,SkinType);
 }
 bEyeOverlayBusy=true;bAppearanceBusy=true;
 const bool bShapeEnabled=ShapePanel&&ShapePanel->GetIsEnabled(),bPropertyEnabled=PropertyPanel&&PropertyPanel->GetIsEnabled();
 if(ShapePanel)ShapePanel->SetIsEnabled(false);
 if(PropertyPanel)PropertyPanel->SetIsEnabled(false);
 EyeOverlayStatus=Candidate.IsEmpty()&&Destinations.IsEmpty()?OKReaderT(TEXT("reader.appearance.overlay_clearing")):OKReaderT(TEXT("reader.appearance.overlay_applying"));++EyeOverlayGeneration;
 UE_LOG(LogTemp,Display,TEXT("Eye overlay set material=%s property=%s skin_type=%d candidate=%s"),*Material,*Property,SkinType,Candidate.IsEmpty()?TEXT("(clear)"):*Candidate);
 const int32 Selection=SelectedIndex,Generation=LoadGeneration,Outfit=OutfitIndex;
 const bool bTrack=bWatched||(bKsox&&Destinations.IsEmpty()&&!Candidate.IsEmpty()&&EyeOverlayWatch.File==Candidate);
 const FString WatchedFile=bTrack?EyeOverlayWatch.File:FString();
 const FDateTime WatchedTime=EyeOverlayWatch.PendingTime;
 const int64 WatchedSize=EyeOverlayWatch.PendingSize;
 const bool bRawCard=bKsox&&!bIndependentCards;
 RunAppearanceRequest(R,[Selection,Generation,Outfit,CardPath,Output,CardJob,bRawCard,bWatched,Candidate,WatchedFile,WatchedTime,WatchedSize,bShapeEnabled,bPropertyEnabled,bKsox,bOnBody=SkinType==1||SkinType==3](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Failure){
  if(bWatched)IFileManager::Get().Delete(*Candidate);
  G->bEyeOverlayBusy=false;G->bAppearanceBusy=false;++G->EyeOverlayGeneration;
  if(G->ShapePanel)G->ShapePanel->SetIsEnabled(bShapeEnabled);
  if(G->PropertyPanel)G->PropertyPanel->SetIsEnabled(bPropertyEnabled);
  if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||Outfit!=G->OutfitIndex||!G->Entries.IsValidIndex(Selection)||G->Entries[Selection].Path!=CardPath){G->EyeOverlayStatus.Reset();return;}
  bool bValid=false;if(Data)Data->TryGetBoolField(TEXT("valid"),bValid);
  auto& Watch=G->EyeOverlayWatch;
  if(!WatchedFile.IsEmpty()&&Watch.File==WatchedFile&&Watch.Selection==Selection&&Watch.Outfit==Outfit
    &&Watch.PendingTime==WatchedTime&&Watch.PendingSize==WatchedSize)
  {
   if(bValid){Watch.AppliedTime=WatchedTime;Watch.AppliedSize=WatchedSize;Watch.Attempts=0;}
   else{++Watch.Attempts;Watch.CheckAt=FPlatformTime::Seconds()+3.;}
  }
  if(!Data||!bValid){FString Why=Failure;if(Data)Data->TryGetStringField(TEXT("error"),Why);G->EyeOverlayStatus=OKReaderT(TEXT("reader.appearance.overlay_failed"))+Why;return;}
  // As an appearance item: the new work card becomes the selection, the head textures follow it.
  G->Selected=MoveTemp(CardJob->Card);G->SetWorkingCardPath(Output);if(!bRawCard)G->bIndependentCards=true;
  FString UpdateError;const bool Incremental=CardJob->AppearanceSession&&IsValid(G->PreviewActor.Get())&&G->PreviewActor->ApplyHeadTextureSession(*CardJob->AppearanceSession,UpdateError);
  G->PreviewResourceSignature.Empty();
  if(Incremental)G->PreviewCardPath=Output;else if(!bKsox||!G->TryLiveOverlays(Output))G->ShowEditedLooks(CardPath,bOnBody?0:1);	// KSOX 1 and 3 lie on her body
  // Read again from the new card: the page asks once the reload is done (it waits while a load is in flight).
  G->EyeOverlayStatus.Reset();G->EyeOverlayData.Reset();G->EyeOverlayCard.Reset();G->bEyeOverlayReread=true;
 },CardJob);
 return true;
}

void UOKCharacterController::WatchEyeOverlayFile(const FString& File,int32 Type)
{
 if(!Entries.IsValidIndex(SelectedIndex))return;
 const FFileStatData Stat=IFileManager::Get().GetStatData(*File);
 if(!Stat.bIsValid||Stat.bIsDirectory)return;
 const auto* Original=CardSources.Find(SelectedIndex);
 EyeOverlayWatch.File=File;EyeOverlayWatch.Card=Original?Original->Key:Entries[SelectedIndex].Path;
 EyeOverlayWatch.Selection=SelectedIndex;EyeOverlayWatch.Outfit=OutfitIndex;EyeOverlayWatch.Type=Type;
 EyeOverlayWatch.PendingTime=Stat.ModificationTime;EyeOverlayWatch.PendingSize=Stat.FileSize;
}

void UOKCharacterController::TickEyeOverlayWatch()
{
 auto& Watch=EyeOverlayWatch;
 if(Watch.File.IsEmpty())return;
 const auto* Original=CardSources.Find(SelectedIndex);
 if(!bWatchEyeOverlayFiles||Watch.Selection!=SelectedIndex||Watch.Outfit!=OutfitIndex||!Entries.IsValidIndex(SelectedIndex)
   ||Watch.Card!=(Original?Original->Key:Entries[SelectedIndex].Path)){Watch={};return;}
 const double Now=FPlatformTime::Seconds();
 if(Now<Watch.CheckAt||bLoadInFlight||bEyeOverlayBusy||bAppearanceBusy||bPropertyBusy||!PendingProperties.IsEmpty())return;
 Watch.CheckAt=Now+.5;
 const FFileStatData Stat=IFileManager::Get().GetStatData(*Watch.File);
 if(!Stat.bIsValid||Stat.bIsDirectory){Watch={};++EyeOverlayGeneration;return;}
 if(Watch.AppliedTime==Stat.ModificationTime&&Watch.AppliedSize==Stat.FileSize)return;
 if(Watch.PendingTime!=Stat.ModificationTime||Watch.PendingSize!=Stat.FileSize)
 {
  Watch.PendingTime=Stat.ModificationTime;Watch.PendingSize=Stat.FileSize;Watch.Attempts=0;return;
 }
 if(Watch.Attempts>=2||Stat.FileSize<24||Stat.FileSize>64*1024*1024)return;
 TArray<uint8> Bytes;
 if(!FFileHelper::LoadFileToArray(Bytes,*Watch.File)||Bytes.Num()!=Stat.FileSize)return;
 const FFileStatData ReadStat=IFileManager::Get().GetStatData(*Watch.File);
 if(ReadStat.ModificationTime!=Stat.ModificationTime||ReadStat.FileSize!=Stat.FileSize)return;
 const FString Stage=FPaths::ProjectSavedDir()/TEXT("AppearanceEditor")/(FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".watch.png"));
 if(!FFileHelper::SaveArrayToFile(Bytes,*Stage))return;
 if(!SetEyeOverlay(FString(),FString(),Stage,Watch.Type,EyeOverlayOutfitScope,{},true))IFileManager::Get().Delete(*Stage);
}

void UOKCharacterController::ExportEyeOverlay(int32 Type)
{
 if(bEyeOverlayBusy||bLoadInFlight||!Entries.IsValidIndex(SelectedIndex))return;
 const FString Folder=FPaths::ProjectSavedDir()/TEXT("OverlayExports");
 IFileManager::Get().MakeDirectory(*Folder,true);
 const FString Output=Folder/FString::Printf(TEXT("KSOX-%d-%s.png"),Type,*FGuid::NewGuid().ToString(EGuidFormats::Digits));
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("ksox_export"));
 R->SetStringField(TEXT("card"),Entries[SelectedIndex].Path);R->SetStringField(TEXT("export"),Output);
 R->SetNumberField(TEXT("outfit"),OutfitIndex);R->SetNumberField(TEXT("type"),Type);
 AppearanceRoot=OpenedGameRoot.IsEmpty()?UKKGameRoot::UserOrDefaultRoot():OpenedGameRoot;
 RunAppearanceRequest(R,[Output](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error)
 {
  G->ScreenNote(72,8.f,Data?FColor::Green:FColor::Orange,Data?Output:Error);
 });
}

void UOKCharacterController::ExportEyeOverlayTemplate(const TCHAR* Name)
{
 const bool bKks=Selected.Header.Kind==EKKCardKind::KKS;
 const FString Relative=FString(bKks?TEXT("kks_decomp/plugins/KKS_OverlayMods"):TEXT("kk_decomp/plugins/KK_OverlayMods"))
  /FString::Printf(TEXT("OverlayMods.Resources.%s.png"),Name);
 const FString Folder=FPaths::ProjectSavedDir()/TEXT("OverlayExports");
 const FString Output=Folder/FString::Printf(TEXT("%s-template-%s.png"),Name,*FGuid::NewGuid().ToString(EGuidFormats::Digits));
 IFileManager::Get().MakeDirectory(*Folder,true);
 for(const FString& Root:{OpenedGameRoot,UKKGameRoot::UserOrDefaultRoot(),UKKGameRoot::DefaultRoot()})
 {
  if(!Root.IsEmpty()&&IFileManager::Get().Copy(*Output,*(Root/Relative),false)==COPY_OK)
  {ScreenNote(72,8.f,FColor::Green,Output);return;}
 }
 ScreenNote(72,8.f,FColor::Orange,OKReaderT(TEXT("reader.eyeover.template_missing"))+TEXT(" ")+Relative);
}
UTexture2D* UOKCharacterController::EyeOverlayThumb(const FString& Png){
 if(Png.IsEmpty())return nullptr;
 return CachedThumb(Png);
}
// A limit for the picker thumbnail cache: kept by file path, it only grew (88 thumbnails after the first card, 448 and
// 102 MiB after thirty, 2026-11-19). 128 is four picker pages of 32. An evicted texture is only dropped from the cache:
// tiles still showing it keep it (their brushes, DreamGUI's draw holds), and the next request for that file makes a new
// one.
static TAutoConsoleVariable<int32> CVarAppearanceThumbCacheMax(TEXT("ok.AppearanceThumbCacheMax"),128,TEXT("Picker thumbnails kept in the cache: N the N most recently used (default 128, four pages), 0 no limit."));
UTexture2D* UOKCharacterController::CachedThumb(const FString& Path){
 // An item with no thumbnail comes back with an empty path. Reading "" wrote "LogStreaming: Warning: Failed to read
 // file '' error." once per such tile, eleven times a page (walkthrough C8, still there 2026-12-21).
 if(Path.IsEmpty())return nullptr;
 UTexture2D* T=nullptr;
 if(TObjectPtr<UTexture2D>* Cached=AppearanceThumbCache.Find(Path))T=Cached->Get();
 if(!T&&(T=Thumbnail(Path))!=nullptr){AppearanceThumbCache.Add(Path,T);++AppearanceThumbDecodes;}
 if(!T)return nullptr;
 AppearanceThumbOrder.Remove(Path);AppearanceThumbOrder.Add(Path);
 const int32 Max=CVarAppearanceThumbCacheMax.GetValueOnGameThread();
 while(Max>0&&AppearanceThumbOrder.Num()>Max){AppearanceThumbCache.Remove(AppearanceThumbOrder[0]);AppearanceThumbOrder.RemoveAt(0);}
 return T;
}
