// 讀卡器的即時編輯：滑桿與顏色拖曳時直接改畫面上的人物，不改寫卡片、不重新開卡、沒有讀條（使用者 2026-12-22：
// 「調整妝容位置跟身體參數要反覆讀條是不對的，應該要 2 幀內即時反應」）。
//
// 分派：`face.*` 給 OKGalleryLiveFace.cpp，`body.*` 給 OKGalleryLiveBody.cpp。處理得了就回傳 true；回傳 false 時呼叫端
// 走原來的 properties_apply。處理函式只負責畫面，**存檔全在這裡**：
//   - 每次成功的即時編輯都記進 LiveUnsaved（同一個鍵只留最後一個值）；
//   - bFinal（放開滑桿、輸入數字、按重設）後停 0.3 秒，在背景把那些值寫進一張新的工作卡，不換角色、不閃、不讀條；
//   - 另存、換服裝、換卡、別的改卡動作開始之前，先寫完再繼續（DeferForLiveEdits），值不會丟。
#include "OKCharacterController.h"
#include "OKAppearanceCardJob.h"
#include "OKReaderText.h"
#include "KKGameRoot.h"
#include "KKPreviewActor.h"
#include "Dom/JsonObject.h"
#include "HAL/FileManager.h"
#include "HAL/PlatformTime.h"
#include "Misc/Paths.h"

namespace
{
constexpr double LiveSaveDelay=.3;	// after the last release: a burst of drags is written once
}

bool UOKCharacterController::CanLiveEdit() const
{
	return bModelLayout&&!bLoadInFlight&&!bAppearanceBusy&&!bPropertyBusy&&PendingProperties.IsEmpty()&&LiveDeferred.IsEmpty()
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
	for(const auto& Edit:Edits)
	{
		const bool bShown=Edit.Key.StartsWith(TEXT("face."))?LiveFaceEdit(Edit.Key,Edit.Value,bFinal)
			:Edit.Key.StartsWith(TEXT("body."))?LiveBodyEdit(Edit.Key,Edit.Value,bFinal):false;
		if(!bShown)
		{
			// The caller writes the whole edit the old way: what this call took is in it, so it is not saved twice.
			for(const auto& Taken:Edits)LiveUnsaved.Remove(Taken.Key);
			return false;
		}
		LiveUnsaved.Add(Edit.Key,Edit.Value);
	}
	if(!bFinal)return true;
	// The rows hold the new value from here on: a page built again shows it, and nothing reads the card back for it.
	for(const TSharedPtr<FJsonObject>& Row:EditorProperties)
	{
		const FString Key=Row->GetStringField(TEXT("key"));
		for(const auto& Edit:Edits)if(Edit.Key==Key){Row->SetNumberField(TEXT("value"),Edit.Value);break;}
	}
	LiveSaveAt=FPlatformTime::Seconds()+LiveSaveDelay;
	return true;
}

bool UOKCharacterController::DeferForLiveEdits(TFunction<void(UOKCharacterController*,const FString&)> Then)
{
	if(!bLiveSaving&&LiveUnsaved.IsEmpty())return false;
	LiveDeferred.Add(MoveTemp(Then));
	if(!bLiveSaving)StartLiveSave();
	return true;
}

void UOKCharacterController::DropLiveEdits()
{
	LiveUnsaved.Reset();
	LiveSaveAt=0;
}

void UOKCharacterController::PrepareLiveEdit(const FString& Key)
{
	if(Key.StartsWith(TEXT("body."))&&CanLiveEdit())PreviewActor->PrepareLiveBody();
}

void UOKCharacterController::TickLiveEdit()
{
	// A texture that could not be drawn: what was moved is saved, and she is opened again as before.
	if(IsValid(PreviewActor)&&PreviewActor->LiveBodyFailed()&&LiveFailedOn.Get()!=PreviewActor)
	{
		LiveFailedOn=PreviewActor;
		const auto Again=[](UOKCharacterController* G,const FString&){G->OnLoad3D();};
		if(!DeferForLiveEdits(Again))Again(this,FString());
		return;
	}
	if(LiveSaveAt>0&&!bLiveSaving&&!LiveUnsaved.IsEmpty()&&FPlatformTime::Seconds()>=LiveSaveAt
		&&!bLoadInFlight&&!bAppearanceBusy&&!bPropertyBusy)StartLiveSave();
}

void UOKCharacterController::FinishLiveSave(const FString& Error)
{
	bLiveSaving=false;
	LiveSaving.Reset();
	if(!Error.IsEmpty())
	{
		UE_LOG(LogTemp,Warning,TEXT("OK live edit: not saved to the working card: %s"),*Error);
		ScreenNote(72,8.f,FColor::Orange,OKReaderT(TEXT("reader.props.act_failed"))+Error);
	}
	else if(!LiveUnsaved.IsEmpty()&&!LiveDeferred.IsEmpty())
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
	if(!bIndependentCards)Request->SetBoolField(TEXT("raw_card"),true);
	if(!OpenedGameRoot.IsEmpty())AppearanceRoot=OpenedGameRoot;
	const int32 Selection=SelectedIndex,Generation=LoadGeneration;
	RunAppearanceRequest(Request,[Before,Input,Output,Selection,Generation,Extended,Job](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error)
	{
		IFileManager::Get().Delete(*Input,false,true,true);
		if(Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||!G->Entries.IsValidIndex(Selection)||G->Entries[Selection].Path!=Before)
		{
			G->FinishLiveSave(FString());	// another card or another open owns the reader now
			return;
		}
		const auto TakeBack=[G]{for(const auto& Edit:G->LiveSaving)if(!G->LiveUnsaved.Contains(Edit.Key))G->LiveUnsaved.Add(Edit.Key,Edit.Value);};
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
		if(!G->LiveCardPath.IsEmpty()&&G->LiveCardPath==Before)IFileManager::Get().Delete(*Before,false,true,true);
		G->LiveCardPath=Output;
		UE_LOG(LogTemp,Display,TEXT("OK live edit: %d values saved to the working card (snapshot %.1f ms on the game thread, request %.0f ms)"),
			G->LiveSaving.Num(),Job->SnapshotMs,Job->SaveMs+Job->RequestMs+Job->ReadMs);
		G->FinishLiveSave(FString());
	},Job,true);
}
