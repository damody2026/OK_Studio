// 讀卡器的即時編輯：滑桿與顏色拖曳時直接改畫面上的人物，不改寫卡片、不重新開卡、沒有讀條（使用者 2026-12-22：
// 「調整妝容位置跟身體參數要反覆讀條是不對的，應該要 2 幀內即時反應」）。
//
// 分派：`face.*` 給 OKGalleryLiveFace.cpp，`body.*` 給 OKGalleryLiveBody.cpp。處理得了就回傳 true；回傳 false 時呼叫端
// 走原來的 properties_apply。處理函式只負責畫面，**存檔全在這裡**：
//   - 每次成功的即時編輯都記進 LiveUnsaved（同一個鍵只留最後一個值）；
//   - bFinal（放開滑桿、輸入數字、按重設）後停 0.3 秒，在背景把那些值寫進一張新的工作卡，不換角色、不閃、不讀條；
//   - 另存、換服裝、換卡、別的改卡動作開始之前，先寫完再繼續（DeferForLiveEdits），值不會丟。
#include "OKCharacterController.h"
#include "OKAppearanceButton.h"
#include "Components/TextBlock.h"
#include "OKAppearanceCardJob.h"
#include "OKReaderText.h"
#include "KKGameRoot.h"
#include "KKCardWorkspace.h"
#include "KKPreviewActor.h"
#include "Dom/JsonObject.h"
#include "HAL/FileManager.h"
#include "HAL/PlatformTime.h"
#include "Misc/Paths.h"
#include "Containers/Ticker.h"
#include "HAL/IConsoleManager.h"
#include "UObject/UObjectIterator.h"

namespace
{
constexpr double LiveSaveDelay=.3;	// after the last release: a burst of drags is written once
// The keys a position preset moves, without the axis; empty for any other target.
FString LivePresetKeys(const FString& Target)
{
	if(Target==TEXT("mole_layout"))return TEXT("face.moleLayout.");
	if(Target.StartsWith(TEXT("bodypaint_layout")))return FString::Printf(TEXT("body.paintLayout.%s."),*Target.Mid(16));
	return Target.StartsWith(TEXT("facepaint_layout"))?FString::Printf(TEXT("face.baseMakeup.paintLayout.%s."),*Target.Mid(16)):FString();
}
// The targets whose kinds are put on her as she stands.
const TSet<FString>& LiveKinds(bool bBody)
{
	static const TSet<FString> Face={TEXT("face_detail"),TEXT("cheek"),TEXT("lip"),TEXT("eyeshadow"),TEXT("facepaint0"),TEXT("facepaint1"),TEXT("mole"),TEXT("lipline"),
		TEXT("facepaint_layout0"),TEXT("facepaint_layout1"),TEXT("mole_layout"),TEXT("eyebrow"),TEXT("eyeline_up"),TEXT("eyeline_down"),
		TEXT("nose"),TEXT("eye_white"),TEXT("pupil0"),TEXT("pupil1"),TEXT("gradation0"),TEXT("gradation1"),TEXT("eye_hi_up"),TEXT("eye_hi_down")};
	static const TSet<FString> Body={TEXT("body_detail"),TEXT("sunburn"),TEXT("nipple"),TEXT("underhair"),TEXT("bodypaint0"),TEXT("bodypaint1"),
		TEXT("bodypaint_layout0"),TEXT("bodypaint_layout1")};	// OKGalleryLiveBody.cpp, Docs/READER_LIVE_EDIT_BODY.md
	return bBody?Body:Face;
}
// The folder her card was opened from, where the list is another one's.
FString OpenedElsewhere(const FString& Opened,const FString& List){return Opened.IsEmpty()||FPaths::IsSamePath(Opened,List)?FString():Opened;}
}

bool UOKCharacterController::CanLiveEdit() const
{
	// The picker's catalogue being read changes nothing about her; every other appearance request writes the card.
	return bModelLayout&&!bLoadInFlight&&(!bAppearanceBusy||AppearanceCatalogStarted>0||bLooksWriting)&&(!bPropertyBusy||bLooksWriting)&&PendingProperties.IsEmpty()&&LiveDeferred.IsEmpty()
		&&IsValid(PreviewActor)&&PreviewActor->Session.IsOpen()&&Entries.IsValidIndex(SelectedIndex)&&!Selected.DeferredPreview
		&&PreviewCardPath==Entries[SelectedIndex].Path&&PreviewOutfitIndex==OutfitIndex
		&&PropertySource==PreviewCardPath&&PropertyOutfit==OutfitIndex;
}

bool UOKCharacterController::TryLiveEdit(const FString& Key,double Value,bool bFinal)
{
	return TryLiveEdits({{Key,Value}},bFinal);
}

bool UOKCharacterController::TryLiveEdits(const TArray<TPair<FString,double>>& Edits,bool bFinal)
{
	if(Edits.IsEmpty()||!CanLiveEdit())return false;
	// A setting her card does not have (a KK card's hair has no gloss colour) could be shown and never saved, and with it nothing
	// changed after it (klara.png, 2026-12-23).
	if(EditorProperties.Num())for(const auto& Edit:Edits)
		if(!EditorProperties.ContainsByPredicate([&Edit](const auto& P){return P->GetStringField(TEXT("key"))==Edit.Key;})){UE_LOG(LogTemp,Display,TEXT("OK live edit: her card has no %s"),*Edit.Key);return false;}
	// Her hair first and at once: all of its colours are one look at her materials, and it says no before anything is changed.
	TArray<TPair<FString,float>> Hair;
	for(const auto& Edit:Edits)if(Edit.Key.StartsWith(TEXT("hair.")))Hair.Emplace(Edit.Key,static_cast<float>(Edit.Value));
	if(Hair.Num()&&!PreviewActor->SetLiveHair(Hair))
	{
		for(const auto& Taken:Edits)LiveUnsaved.Remove(Taken.Key);
		return false;
	}
	for(const auto& Edit:Edits)
	{
		const bool bShown=Edit.Key.StartsWith(TEXT("face."))?LiveFaceEdit(Edit.Key,Edit.Value,bFinal)
			:Edit.Key.StartsWith(TEXT("body."))?LiveBodyEdit(Edit.Key,Edit.Value,bFinal):Edit.Key.StartsWith(TEXT("hair."));
		if(!bShown)
		{
			// The caller writes the whole edit the old way: what this call took is in it, so it is not saved twice.
			for(const auto& Taken:Edits)LiveUnsaved.Remove(Taken.Key);
			return false;
		}
		LiveUnsaved.Add(Edit.Key,Edit.Value);
		if(bLooksBusy||bLooksWriting)LooksReplay.Add(Edit.Key,Edit.Value);
	}
	if(!bFinal)return true;
	// The rows hold the new value from here on: a page built again shows it, and nothing reads the card back for it.
	for(const TSharedPtr<FJsonObject>& Row:EditorProperties)
	{
		const FString Key=Row->GetStringField(TEXT("key"));
		for(const auto& Edit:Edits)if(Edit.Key==Key)
		{
			// What the property page's undo goes back to: the value its rows were read with.
			if(!Row->HasField(TEXT("live_loaded")))Row->SetField(TEXT("live_loaded"),Row->Values[TEXT("value")]);
			Row->SetNumberField(TEXT("value"),Edit.Value);
			break;
		}
	}
	LiveSaveAt=FPlatformTime::Seconds()+LiveSaveDelay;
	return true;
}

bool UOKCharacterController::DeferForLiveEdits(TFunction<void(UOKCharacterController*,const FString&)> Then)
{
	if(!bLiveSaving&&!HasLiveUnsaved()&&!LivePicking())return false;
	LiveDeferred.Add(MoveTemp(Then));
	if(!bLiveSaving&&!LivePicking())StartLiveSave();	// a kind still being read: TickLiveEdit goes on once it is worn
	return true;
}

void UOKCharacterController::DropLiveEdits()
{
	LiveUnsaved.Reset();
	LivePicks.Reset();
	LiveCopies.Reset();
	LiveSaveAt=0;
	LooksReplay.Reset();
}

bool UOKCharacterController::LivePicking() const{return IsValid(PreviewActor)&&(PreviewActor->LiveKindsReading()||PreviewActor->LiveBodyKindsReading());}

bool UOKCharacterController::TryLivePick(const FString& Target,const FString& Item)
{
	const bool bBody=LiveKinds(true).Contains(Target);
	// While her looks are made again for another pick, this one joins it (ShowEditedLooks): what is worn now is about to go.
	if(bPickOldWay||bLooksBusy||bLooksWriting||(!bBody&&!LiveKinds(false).Contains(Target))||!CanLiveEdit())return false;
	// One eye was copied to the other and is not on the card yet: a kind of either comes after it there too.
	if(LiveCopies.Num()&&(Target.StartsWith(TEXT("pupil"))||Target.StartsWith(TEXT("gradation"))))return DeferForLiveEdits([Target,Item](UOKCharacterController* G,const FString& Error)
		{if(Error.IsEmpty()){const TGuardValue<FString> Of(G->AppearanceTargetKey,Target);G->ApplyAppearanceItem(Item);}});
	if(!bBody)SayLiveFaceCard();
	// The preset she has: choosing it again writes nothing into the card, so the place the person has moved it to stands.
	if(bBody&&!LivePresetKeys(Target).IsEmpty()&&AppearanceSelectedKeys.Contains(Target)&&AppearanceSelectedKeys.FindRef(Target)==Item)return true;
	// The list and its keys are the set game folder's (RefreshAppearanceCatalog), wherever the card itself was opened from.
	// Opened from another game's folder she has only that one's mods: a mod's kind is read there (live_kind.rs, where_opened).
	const FString ListRoot=UKKGameRoot::Get()?UKKGameRoot::Get()->Root:FString();
	const FString Opened=OpenedElsewhere(OpenedGameRoot,ListRoot);
	const FString Had=AppearanceSelectedKeys.FindRef(Target);const bool bHad=AppearanceSelectedKeys.Contains(Target);
	const TSharedPtr<FJsonObject> HadRow=AppearanceCurrent.FindRef(Target);
	const auto Mark=[Target](UOKCharacterController* G,const FString& Key)
	{
		if(G->AppearanceTargetKey!=Target)return;
		for(UOKAppearanceButton* B:G->AppearanceButtons)if(B){B->bChosen=B->ItemKey==Key;B->SetBackgroundColor(B->bChosen?FLinearColor(.95f,.45f,.25f):FLinearColor::White);}
	};
	const int32 Selection=SelectedIndex,Generation=LoadGeneration;
	const auto Pick=bBody?&AKKPreviewActor::PickLiveBody:&AKKPreviewActor::PickLiveFace;
	const bool bStarted=(PreviewActor->*Pick)(ListRoot,Opened,FPaths::ProjectSavedDir()/TEXT("AppearanceEditor/cache"),Target,Item,
		[bBody,Weak=TWeakObjectPtr<UOKCharacterController>(this),Selection,Generation,Target,Item,Had,bHad,HadRow,Mark](AKKPreviewActor& Actor,bool bWorn)
	{
		UOKCharacterController* G=Weak.Get();
		if(!G||G->PreviewActor!=&Actor)return;
		if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration)return;
		if(!bWorn)
		{
			// Only an open shows this one (Material Editor's picture is in its place, ...): as it always was.
			if(bHad)G->AppearanceSelectedKeys.Add(Target,Had);else G->AppearanceSelectedKeys.Remove(Target);
			if(HadRow)G->AppearanceCurrent.Add(Target,HadRow);else G->AppearanceCurrent.Remove(Target);
			Mark(G,Had);
			const TGuardValue<bool> OldWay(G->bPickOldWay,true);
			const TGuardValue<FString> Of(G->AppearanceTargetKey,Target);
			G->ApplyAppearanceItem(Item);
			return;
		}
		G->LivePicks.RemoveAll([&](const auto& P){return P.Key==Target;});
		G->LivePicks.Emplace(Target,Item);
		if(const FString Place=LivePresetKeys(Target);!Place.IsEmpty())
		{
			// The four numbers are the preset's from here on: in the save (written after it), in the rows and on the sliders.
			for(int32 Axis=0;Axis<4;++Axis)
			{
				const FString Key=Place+FString::FromInt(Axis);float Value=0;
				if(!(bBody?Actor.LiveBodyValue(Key,Value):Actor.LiveFaceValue(Key,Value)))continue;
				// The game's own preset, chosen again after another in between, writes no numbers of its own: these are said.
				if(bBody)G->LiveUnsaved.Add(Key,Value);else G->LiveUnsaved.Remove(Key);
				G->LivePlaced.Add(Key,Value);
				for(const TSharedPtr<FJsonObject>& Row:G->EditorProperties)if(Row->GetStringField(TEXT("key"))==Key){Row->SetNumberField(TEXT("value"),Value);break;}
			}
			++G->LivePlacedSerial;
		}
		G->LiveSaveAt=FPlatformTime::Seconds()+LiveSaveDelay;
	});
	if(!bStarted)return false;
	// Already refused and on its way through the old path: that one says what is chosen.
	if(bAppearanceBusy||bLooksWriting||!LiveDeferred.IsEmpty())return true;
	PickedAppearance(Target,Item);
	Mark(this,Item);
	// No new list generation: the page's own name and picture of it follow by themselves (MakeKindRow), and building the page
	// again took 200-500 ms of the very frame this is to be seen in.
	if(AppearanceStatus)AppearanceStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.appearance.applied"))));
	return true;
}

void UOKCharacterController::SayLiveFaceCard()
{
	if(IsValid(PreviewActor))PreviewActor->SetLiveFaceCard(bIndependentCards?FString():OpenedGameRoot,FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir()/TEXT("AppearanceEditor/cache")),
		FPaths::ConvertRelativePathToFull(bIndependentCards?UKKCardWorkspace::LoadableSourcePath(PreviewCardPath):PreviewCardPath),OutfitIndex);
}

void UOKCharacterController::PrepareLiveEdit(const FString& Key)
{
	if((Key.StartsWith(TEXT("face."))||Key.StartsWith(TEXT("body.skin")))&&CanLiveEdit()){PreviewActor->PrepareLiveFace();if(Key.StartsWith(TEXT("face."))){SayLiveFaceCard();PreviewActor->WarmLiveFaceUnder();}}	// the skin's colour is on both
	if(Key.StartsWith(TEXT("body."))&&CanLiveEdit())PreviewActor->PrepareLiveBody();
}

// The page of the list in view, read ahead: its first click then shows as fast as every later one.
void UOKCharacterController::WarmPageOfKinds()
{
	if((LiveWarmedPage==AppearancePageGeneration&&LiveWarmedOn==PreviewActor)||bAppearanceBusy||AppearanceButtons.IsEmpty()||!CanLiveEdit())return;
	LiveWarmedPage=AppearancePageGeneration;LiveWarmedOn=PreviewActor;
	const bool bBody=LiveKinds(true).Contains(AppearanceTargetKey);
	if(!bBody&&!LiveKinds(false).Contains(AppearanceTargetKey)){PreviewActor->StopWarmingKinds();return;}
	TArray<FString> Items;
	for(const UOKAppearanceButton* B:AppearanceButtons)if(B&&!B->ItemKey.IsEmpty())Items.Add(B->ItemKey);
	const FString ListRoot=UKKGameRoot::Get()?UKKGameRoot::Get()->Root:FString();
	PreviewActor->WarmLiveKinds(bBody,ListRoot,OpenedElsewhere(OpenedGameRoot,ListRoot),FPaths::ProjectSavedDir()/TEXT("AppearanceEditor/cache"),AppearanceTargetKey,Items);
}

void UOKCharacterController::TickLiveEdit()
{
	WarmPageOfKinds();
	LooksTicked=FPlatformTime::Seconds();
	TickLooks();
	TickMaterialEdits();
	TickPlainLooks();
	// A texture that could not be drawn (the GPU was lost): what was moved is saved, and she is opened again as before.
	if(IsValid(PreviewActor)&&(PreviewActor->LiveFaceFailed()||PreviewActor->LiveBodyFailed()||PreviewActor->LiveHairFailed())&&LiveFailedOn.Get()!=PreviewActor)
	{
		LiveFailedOn=PreviewActor;
		const auto Again=[](UOKCharacterController* G,const FString&){G->OnLoad3D();};
		if(!DeferForLiveEdits(Again))Again(this,FString());
		return;
	}
	// What waited for a kind to be read goes on once it is worn, or once she is gone.
	if(!LiveDeferred.IsEmpty()&&!bLiveSaving&&!LivePicking()&&!bLoadInFlight&&!bAppearanceBusy&&!bPropertyBusy)
	{
		if(HasLiveUnsaved())StartLiveSave();else FinishLiveSave(FString());
		return;
	}
	if(LiveSaveAt>0&&!bLiveSaving&&HasLiveUnsaved()&&FPlatformTime::Seconds()>=LiveSaveAt
		&&!bLoadInFlight&&!bAppearanceBusy&&!bPropertyBusy)StartLiveSave();
}

void UOKCharacterController::FinishLiveSave(const FString& Error)
{
	bLiveSaving=false;
	LiveSaving.Reset();
	LivePicksSaving.Reset();
	LiveCopiesSaving.Reset();
	if(!Error.IsEmpty())
	{
		UE_LOG(LogTemp,Warning,TEXT("OK live edit: not saved to the working card: %s"),*Error);
		ScreenNote(72,8.f,FColor::Orange,OKReaderT(TEXT("reader.props.act_failed"))+Error);
	}
	else if(HasLiveUnsaved()&&!LiveDeferred.IsEmpty())
	{
		StartLiveSave();	// moved again while the card was written: what waits gets the newest values
		return;
	}
	TArray<TFunction<void(UOKCharacterController*,const FString&)>> Waiting=MoveTemp(LiveDeferred);
	LiveDeferred.Reset();
	for(auto& Then:Waiting)Then(this,Error);
}

void UOKCharacterController::StartLiveSave()
{
	check(IsInGameThread()&&!bLiveSaving);
	LiveSaveAt=0;
	if(!Entries.IsValidIndex(SelectedIndex)){DropLiveEdits();FinishLiveSave(FString());return;}
	LiveSaving=MoveTemp(LiveUnsaved);
	LiveUnsaved.Reset();
	LivePicksSaving=MoveTemp(LivePicks);
	LivePicks.Reset();
	LiveCopiesSaving=MoveTemp(LiveCopies);
	LiveCopies.Reset();
	bLiveSaving=true;
	const FString Before=Entries[SelectedIndex].Path,Folder=AppearanceWorkFolder(Before),Id=FGuid::NewGuid().ToString(EGuidFormats::Digits);
	const FString Input=Folder/(Id+TEXT(".input.png")),Output=Folder/(Id+TEXT(".png"));
	auto Job=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
	const auto Extended=MakeShared<TArray<uint8>>(Selected.RawBlocks.FindRef(TEXT("KKEx")));
	TArray<TSharedPtr<FJsonValue>> Edits;
	for(const auto& Edit:LiveSaving)
	{
		auto Row=MakeShared<FJsonObject>();
		Row->SetStringField(TEXT("key"),Edit.Key);
		Row->SetNumberField(TEXT("value"),Edit.Value);
		Edits.Add(MakeShared<FJsonValueObject>(Row));
	}
	auto Request=MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("action"),TEXT("properties_apply"));
	Request->SetStringField(TEXT("card"),Input);
	Request->SetStringField(TEXT("output"),Output);
	Request->SetStringField(TEXT("resources"),OKPortableSplitResources());
	// The outfit she is in: OutfitIndex may already be the one being changed to, which waits for this.
	Request->SetNumberField(TEXT("outfit"),PreviewOutfitIndex!=INDEX_NONE?PreviewOutfitIndex:OutfitIndex);
	Request->SetArrayField(TEXT("edits"),Edits);
	TArray<TSharedPtr<FJsonValue>> Picks;
	for(const auto& Pick:LivePicksSaving)
	{
		auto Row=MakeShared<FJsonObject>();
		Row->SetStringField(TEXT("target"),Pick.Key);
		Row->SetStringField(TEXT("item"),Pick.Value);
		Picks.Add(MakeShared<FJsonValueObject>(Row));
	}
	if(Picks.Num())Request->SetArrayField(TEXT("picks"),Picks);
	TArray<TSharedPtr<FJsonValue>> Ops;
	for(const int32 From:LiveCopiesSaving)
	{
		auto Op=MakeShared<FJsonObject>();
		Op->SetStringField(TEXT("op"),TEXT("eye_copy"));
		Op->SetNumberField(TEXT("from"),From);
		Ops.Add(MakeShared<FJsonValueObject>(Op));
	}
	if(Ops.Num())Request->SetArrayField(TEXT("ops"),Ops);
	if(!bIndependentCards)Request->SetBoolField(TEXT("raw_card"),true);
	if(!OpenedGameRoot.IsEmpty())AppearanceRoot=OpenedGameRoot;
	if(LivePicksSaving.Num()&&UKKGameRoot::Get())AppearanceRoot=UKKGameRoot::Get()->Root;	// the picked keys are of that folder's list
	const int32 Selection=SelectedIndex,Generation=LoadGeneration;
	RunAppearanceRequest(Request,[Before,Input,Output,Selection,Generation,Extended,Job](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error)
	{
		IFileManager::Get().Delete(*Input,false,true,true);
		if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||!G->Entries.IsValidIndex(Selection)||G->Entries[Selection].Path!=Before)
		{
			G->FinishLiveSave(FString());	// another card or another open owns the reader now
			return;
		}
		const auto TakeBack=[G]
		{
			// What was chosen or moved since stands; a preset chosen since stands over the numbers of before it.
			const auto Placed=[G](const FString& Key){return G->LivePicks.ContainsByPredicate([&](const auto& P){const FString Of=LivePresetKeys(P.Key);return !Of.IsEmpty()&&Key.StartsWith(Of);});};
			for(const auto& Edit:G->LiveSaving)if(!G->LiveUnsaved.Contains(Edit.Key)&&!Placed(Edit.Key))G->LiveUnsaved.Add(Edit.Key,Edit.Value);
			TArray<TPair<FString,FString>> All;
			for(const auto& Pick:G->LivePicksSaving)if(!G->LivePicks.ContainsByPredicate([&](const auto& P){return P.Key==Pick.Key;}))All.Add(Pick);
			All.Append(G->LivePicks);G->LivePicks=MoveTemp(All);
			if(G->LiveCopies.IsEmpty())G->LiveCopies=G->LiveCopiesSaving;	// a later one stands over it
		};
		if(!Data){TakeBack();G->FinishLiveSave(Error.IsEmpty()?FString(TEXT("no answer")):Error);return;}
		if(G->Selected.RawBlocks.FindRef(TEXT("KKEx"))!=*Extended)
		{
			// Bones or other plugin data were edited while this was written: write again, from the card as it is now.
			TakeBack();
			IFileManager::Get().Delete(*Output,false,true,true);
			G->bLiveSaving=false;
			G->StartLiveSave();
			return;
		}
		// The new card's data; everything the person can still be changing (names, sliders) stays as it is on screen.
		FKKCharacterFile& Card=Job->Card;
		Card.Face.ShapeValueFace=G->Selected.Face.ShapeValueFace;
		Card.Body.ShapeValueBody=G->Selected.Body.ShapeValueBody;
		Card.Body.BustSoftness=G->Selected.Body.BustSoftness;
		Card.Body.BustWeight=G->Selected.Body.BustWeight;
		FKKCharacterFile& Mine=G->Selected;
		Mine.Header=MoveTemp(Card.Header);
		Mine.Blocks=MoveTemp(Card.Blocks);
		Mine.Face=MoveTemp(Card.Face);
		Mine.Body=MoveTemp(Card.Body);
		Mine.RawBlocks=MoveTemp(Card.RawBlocks);
		Mine.OriginalBytes=MoveTemp(Card.OriginalBytes);
		G->SetWorkingCardPath(Output);
		// The same character in the same clothes: every list read for the card before is still this card's.
		for(FString* Of:{&G->PreviewCardPath,&G->PropertySource,&G->AppearanceCatalogPath,&G->TextureSource,&G->MaterialCatalogCard,
			&G->EyeOverlayCard,&G->EditorUnknownPluginSectionsCard})if(*Of==Before)*Of=Output;
		G->PreviewResourceSignature.Empty();	// a later 載入 3D opens the card, not the character kept in memory
		// The card this replaces was one of these too: a day of dragging would otherwise leave gigabytes behind.
		if(!G->LiveCardPath.IsEmpty()&&G->LiveCardPath==Before&&!G->bLooksBusy)IFileManager::Get().Delete(*Before,false,true,true);
		G->LiveCardPath=Output;
		UE_LOG(LogTemp,Display,TEXT("OK live edit: %d values saved to the working card (%d kinds, snapshot %.1f ms on the game thread, request %.0f ms)"),
			G->LiveSaving.Num(),G->LivePicksSaving.Num(),Job->SnapshotMs,Job->SaveMs+Job->RequestMs+Job->ReadMs);
		if(IsValid(G->PreviewActor))G->PreviewActor->StoreLiveFace();
		G->FinishLiveSave(FString());
	},Job,true);
}

// 量測與守門用（Tools/tests/reader_live_edit_smoke.lua）：
//   ok.LiveEdit drag <key> <from> <to> <frames>   每一幀改一次值，最後一幀放開；先量同樣幀數的閒置幀時間
//   ok.LiveEdit keep | diff                       記下她臉、眉、眼線、眼睛的貼圖像素與材質數值；之後（重新開卡後）再讀一次比
static FAutoConsoleCommand LiveEditCmd(TEXT("ok.LiveEdit"),
	TEXT("ok.LiveEdit drag <key> <from> <to> <frames> | keep | diff | reopen | digest [keep] | pick <target> <n> | copy <eye> | tooth <0|1> | overlay <kind> <png|->: tests of the reader's live edits"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		static TMap<FString,TArray<FColor>> Kept;static TMap<FString,FLinearColor> KeptValues;
		TArray<FString> KeptLines;
		UOKCharacterController* G=nullptr;
		for(TObjectIterator<UOKCharacterController> It;It;++It)if(It->HasPreviewCharacter()){G=*It;break;}
		if(!G||Args.IsEmpty()){UE_LOG(LogTemp,Display,TEXT("OK live edit test: no character"));return;}
		if(Args[0]==TEXT("keep")){const bool bOk=G->PreviewActor->ReadLiveFace(Kept,KeptValues);UE_LOG(LogTemp,Display,TEXT("OK live edit keep: ok=%d"),bOk);return;}
		if(Args[0]==TEXT("diff"))
		{
			TMap<FString,TArray<FColor>> Now;TMap<FString,FLinearColor> Values;
			if(!G->PreviewActor->ReadLiveFace(Now,Values)||Kept.IsEmpty()){UE_LOG(LogTemp,Display,TEXT("OK live edit diff: not comparable (%d parts, kept %d)"),Now.Num(),Kept.Num());return;}
			int32 Worst=0,Pixels=0,Total=0,Different=0,Unmatched=0;FString Where;
			const auto Lone=[&](const FString& Key,const TCHAR* Which){++Unmatched;UE_LOG(LogTemp,Display,TEXT("OK live edit picture: %s %s"),*Key,Which);};
			for(const auto& One:Kept)if(!Now.Contains(One.Key))Lone(One.Key,TEXT("was there before only"));
			for(const auto& One:Now)
			{
				const auto* Before=Kept.Find(One.Key);
				if(!Before||Before->Num()!=One.Value.Num()){Lone(One.Key,Before?TEXT("has another size"):TEXT("is there now only"));continue;}
				int32 Mine=0;
				for(int32 I=0;I<One.Value.Num();++I)
				{
					const FColor A=One.Value[I],B=(*Before)[I];
					const int32 D=FMath::Max(FMath::Max(FMath::Abs(A.R-B.R),FMath::Abs(A.G-B.G)),FMath::Max(FMath::Abs(A.B-B.B),FMath::Abs(A.A-B.A)));
					Worst=FMath::Max(Worst,D);Mine+=D>0;
				}
				Pixels+=Mine;Total+=One.Value.Num();
				if(Mine)Where+=TEXT(" ")+One.Key;
			}
			for(const auto& One:KeptValues)
			{
				const FLinearColor* After=Values.Find(One.Key);
				if(After&&After->Equals(One.Value,1.e-5f))continue;
				++Different;
				UE_LOG(LogTemp,Display,TEXT("OK live edit value: %s %s -> %s"),*One.Key,*One.Value.ToString(),After?*After->ToString():TEXT("none"));
			}
			UE_LOG(LogTemp,Display,TEXT("OK live edit diff: max_error=%d pixels=%d of %d values=%d of %d unmatched=%d in%s"),Worst,Pixels,Total,Different,KeptValues.Num(),Unmatched,Where.IsEmpty()?TEXT(" none"):*Where);
			return;
		}
		if(Args[0]==TEXT("digest"))
		{
			// Every texture of her face: `digest keep`, then `digest` after a reopen says whether anything differs.
			static FString KeptDigest;
			const FString Now=G->PreviewActor->LiveFaceDigest();
			if(Args.Num()>1){KeptDigest=Now;UE_LOG(LogTemp,Display,TEXT("OK live edit digest kept\n%s"),*Now);return;}
			UE_LOG(LogTemp,Display,TEXT("OK live edit digest: same=%d lines=%d\n%s"),Now==KeptDigest&&!Now.IsEmpty(),Now.IsEmpty()?0:Now.ParseIntoArrayLines(KeptLines),*Now);
			return;
		}
		// pick <target> <n> <n>...: the nth item of the target's list (0: none), as a click on its tile, however the picker
		// stands; more than one: that many clicks before the first is read.
		if(Args[0]==TEXT("pick")&&Args.Num()>2)for(int32 Click=2;Click<Args.Num();++Click)
		{
			if(G->AppearanceItems.IsEmpty()){if(!G->bAppearanceBusy)G->RefreshAppearanceCatalog();UE_LOG(LogTemp,Display,TEXT("OK live edit pick: the list is being read"));return;}
			int32 Category=-1,N=FCString::Atoi(*Args[Click]);FString Key;bool bFound=N==0;
			for(const auto& T:G->AppearanceTargets)if(T->GetStringField(TEXT("key"))==Args[1])Category=T->GetIntegerField(TEXT("category"));
			for(const auto& Item:G->AppearanceItems)if(!bFound&&Item->GetObjectField(TEXT("entry"))->GetIntegerField(TEXT("category_no"))==Category&&--N==0){Key=Item->GetStringField(TEXT("key"));bFound=true;}
			if(Category<0||!bFound){UE_LOG(LogTemp,Display,TEXT("OK live edit pick: no such item (targets %d, items %d)"),G->AppearanceTargets.Num(),G->AppearanceItems.Num());return;}
			const TGuardValue<FString> Of(G->AppearanceTargetKey,Args[1]);
			const double Began=FPlatformTime::Seconds();
			G->ApplyAppearanceItem(Key);
			UE_LOG(LogTemp,Display,TEXT("OK live edit pick: target=%s item=%s old_way=%d game thread %.1f ms"),*Args[1],*Key,G->bAppearanceBusy||G->bLoadInFlight,(FPlatformTime::Seconds()-Began)*1000.);
			if(Click+1==Args.Num())return;
		}
		// What has no tile of its own: one eye copied to the other, her double teeth, an overlay laid on or taken off (-).
			// eyes <scale> <hide> <hue> <saturation> <value> [<mark>]: hers as a scene leaves them (SetEyeDull, SetIrisHsv, SetPupilMarks).
			if(Args[0]==TEXT("eyes")&&Args.Num()>5)
			{
				FOKIrisMarks Marks;if(Args.Num()>6&&FCString::Atoi(*Args[6])>0){Marks.Shape[0]=FVector4f(FCString::Atof(*Args[6]),.5f,.5f,.8f);Marks.Colour[0]=FVector3f(.9f,.8f,1.f);}
				AKKPreviewActor* A=G->PreviewActor;A->EyePupilMarks=Marks;A->EyeIrisHsv=FVector3f(FCString::Atof(*Args[3]),FCString::Atof(*Args[4]),FCString::Atof(*Args[5]));
				UE_LOG(LogTemp,Display,TEXT("OK live edit eyes: %d"),A->SetEyeDull(FCString::Atof(*Args[1]),FCString::Atoi(*Args[2])!=0));return;
			}
		if(Args[0]==TEXT("copy")&&Args.Num()>1){UE_LOG(LogTemp,Display,TEXT("OK live edit copy: live=%d"),G->TryLiveEyeCopy(FCString::Atoi(*Args[1])));return;}
		if(Args[0]==TEXT("tooth")&&Args.Num()>1){UE_LOG(LogTemp,Display,TEXT("OK live edit tooth: live=%d"),G->LiveBodyRow(TEXT("face.doubleTooth"),MakeShared<FJsonValueBoolean>(Args[1]!=TEXT("0"))));return;}
		if(Args[0]==TEXT("overlay")&&Args.Num()>2)
		{
			const bool bAsked=G->SetEyeOverlay(FString(),FString(),Args[2]==TEXT("-")?FString():Args[2],FCString::Atoi(*Args[1]),{},{},false);
			UE_LOG(LogTemp,Display,TEXT("OK live edit overlay: asked=%d"),bAsked);return;
		}
		if(Args[0]==TEXT("reopen"))
		{
			G->OnLoad3D();
			FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Weak=TWeakObjectPtr<UOKCharacterController>(G),Seen=false](float) mutable
			{
				if(!Weak.IsValid())return false;
				if(Weak->bLoadInFlight){Seen=true;return true;}
				if(!Seen||!IsValid(Weak->PreviewActor))return true;
				UE_LOG(LogTemp,Display,TEXT("OK live edit reopen: done"));
				return false;
			}),.5f);
			return;
		}
		if(Args[0]!=TEXT("drag")||Args.Num()<5)return;
		struct FDrag{FString Key;double From=0,To=0;int32 Frames=0,At=0,Taken=0,Busy=0;TArray<double> Idle,Moving;double Last=0;};
		const auto D=MakeShared<FDrag>();
		D->Key=Args[1];D->From=FCString::Atod(*Args[2]);D->To=FCString::Atod(*Args[3]);D->Frames=FMath::Clamp(FCString::Atoi(*Args[4]),2,600);
		G->PrepareLiveEdit(D->Key);	// as the page with this slider does when it is built
		FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([D,Weak=TWeakObjectPtr<UOKCharacterController>(G)](float)
		{
			if(!Weak.IsValid())return false;
			const double Now=FPlatformTime::Seconds(),Ms=D->Last>0?(Now-D->Last)*1000.:0;D->Last=Now;
			const int32 I=D->At++;
			if(I>0&&I<=D->Frames)D->Idle.Add(Ms);
			if(I>D->Frames+1&&I<=2*D->Frames+1)D->Moving.Add(Ms);
			if(I<=D->Frames)return true;
			const int32 Step=I-D->Frames-1;
			if(Step<D->Frames)
			{
				// Twice a frame, as a slider's change and its label's do: the first value must not cost the second a frame.
				const double Near=FMath::Lerp(D->From,D->To,FMath::Max(0.,Step-.5)/(D->Frames-1));
				Weak->TryLiveEdit(D->Key,Near,false);
				D->Taken+=Weak->TryLiveEdit(D->Key,FMath::Lerp(D->From,D->To,double(Step)/(D->Frames-1)),Step==D->Frames-1);
				D->Busy+=Weak->bLoadInFlight||Weak->bAppearanceBusy;
				return true;
			}
			D->Idle.Sort();D->Moving.Sort();
			const auto At=[](const TArray<double>& V,double P){return V.IsEmpty()?0.:V[FMath::Min(V.Num()-1,int32(V.Num()*P))];};
			UE_LOG(LogTemp,Display,TEXT("OK live edit drag: key=%s frames=%d taken=%d busy=%d idle_ms p50=%.1f p95=%.1f moving_ms p50=%.1f p95=%.1f max=%.1f"),
				*D->Key,D->Frames,D->Taken,D->Busy,At(D->Idle,.5),At(D->Idle,.95),At(D->Moving,.5),At(D->Moving,.95),At(D->Moving,1.));
			return false;
		}));
	}));
