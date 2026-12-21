#include "OKGalleryWidget.h"
#include "OKReaderText.h"
#include "OKBusyProgress.h"
#include "KKPreviewActor.h"
#include "HAL/IConsoleManager.h"
#include "Engine/Engine.h"
#include "UObject/UObjectIterator.h"
#include "KKRustExtract.h"
#include "HAL/FileManager.h"
#include "Misc/Paths.h"
#include "Misc/DateTime.h"
#include "Async/Async.h"
#include "HAL/PlatformProcess.h"
#include "OKToolPaths.h"

// HairDeck hair on the reader's character: a generated cards_seed<s>.json (chains_seed<s>.json beside it) replaces her
// hair in the open session, then her meshes are rebuilt like an editor geometry change.
bool UOKCharacterController::ApplyHairDeckHair(const FString& CardsJson,const FString& OptsJson,FString& OutReport)
{
	if(!PreviewActor){OutReport=OKReaderT(TEXT("reader.hair.no_character"));return false;}
	// Every session this character loads from now on (clothing variants, reopened outfits) gets it too.
	const FString OldCards=PreviewActor->HairDeckCards,OldOpts=PreviewActor->HairDeckOpts;
	PreviewActor->HairDeckCards=CardsJson;PreviewActor->HairDeckOpts=OptsJson;
	if(!PreviewActor->ApplyHairDeckToSession(&OutReport)){PreviewActor->HairDeckCards=OldCards;PreviewActor->HairDeckOpts=OldOpts;return false;}
	const float Phase=PreviewActor->AnimPhase;const int32 Mode=PreviewActor->PoseMode;
	FString Error;
	// A full rebuild: the hair slot gets a new material and texture, which RefreshEditorGeometry (geometry only) keeps.
	if(!PreviewActor->LoadSession(Error)){OutReport=Error;return false;}
	PreviewActor->AnimPhase=Phase;PreviewActor->PoseMode=Mode;
	PreviewActor->ApplyShapes(Selected.Face.ShapeValueFace,Selected.Body.ShapeValueBody);
	return true;
}

// ok-hairdeck (Tools/ok-hairdeck, Docs/HAIRDECK.md) as OK Studio finds it; breeding (OKGalleryBreed.cpp) uses it too.
// A package carries it (CPU build) and its weights (HairDeckData at the package's root, which ok-hairdeck finds itself).
FString OKHairDeckExe()
{
	return OKFindTool(TEXT("ok-hairdeck"));
}

void UOKCharacterController::GenerateHairDeckHair(const FString& ImageIn)
{
	const FString Image=FPaths::ConvertRelativePathToFull(ImageIn.TrimStartAndEnd().TrimQuotes());
	HairDeckImage=Image;
	if(bHairDeckBusy){HairDeckStatus=OKReaderT(TEXT("reader.hair.still_running"));return;}
	if(!PreviewActor){HairDeckStatus=OKReaderT(TEXT("reader.hair.open_a_card"));return;}
	// 沒填與填錯是兩件事：沒填的時候把「現在的資料夾」當成找不到的檔案路徑貼出來，看的人以為程式壞了
 // （2026-12-18 走查 C12：訊息是「找不到參考圖：C:/…/Binaries/Win64/」）。沒填就說請先選一張。
 // 空字串不夠：讀卡器的按鈕傳的是 HairDeckImage，沒填時它早已被轉成「現在的資料夾」的完整路徑，上面那行空值
 // 檢查永遠過得去，12-21 複驗訊息照舊。所以一個資料夾也算沒選。
 if(ImageIn.TrimStartAndEnd().TrimQuotes().TrimStartAndEnd().IsEmpty()||FPaths::DirectoryExists(Image)){HairDeckImage.Empty();HairDeckStatus=OKReaderT(TEXT("reader.hair.pick_reference"));return;}
 if(!FPaths::FileExists(Image)){HairDeckStatus=OKReaderT(TEXT("reader.hair.no_reference"))+Image;return;}
	const FString Exe=OKHairDeckExe();
	if(Exe.IsEmpty()){TArray<FString> Tried;OKFindTool(TEXT("ok-hairdeck"),&Tried);HairDeckStatus=OKReaderT(TEXT("reader.hair.no_exe"))+FString::Join(Tried,TEXT("\n"));return;}
	const FString Out=FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir()/TEXT("HairDeck")/FDateTime::Now().ToString(TEXT("%Y%m%d_%H%M%S")));
	const FString Args=FString::Printf(TEXT("generate --image \"%s\" --out \"%s\""),*Image,*Out);
	bHairDeckBusy=true;
	HairDeckStatus=OKReaderT(TEXT("reader.hair.busy"));
	TWeakObjectPtr<UOKCharacterController> Weak(this);
	const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.hair.generate")));
	Async(EAsyncExecution::Thread,[Weak,Exe,Args,Out,Busy]()
	{
		int32 Code=-1;FString StdOut,StdErr;
		FPlatformProcess::ExecProcess(*Exe,*Args,&Code,&StdOut,&StdErr);
		AsyncTask(ENamedThreads::GameThread,[Weak,Out,Code,StdErr,Busy]()
		{
			UOKCharacterController* Self=Weak.Get();
			if(!Self)return;
			Self->bHairDeckBusy=false;
			const FString Cards=Out/TEXT("cards_seed0.json");
			if(Code!=0||!FPaths::FileExists(Cards)){Self->HairDeckStatus=OKReaderT(TEXT("reader.hair.failed"))+StdErr.TrimStartAndEnd().Right(1200);UE_LOG(LogTemp,Warning,TEXT("OK HairDeck generate failed (%d): %s"),Code,*StdErr);return;}
			FString Report;const bool bOk=Self->ApplyHairDeckHair(Cards,FString(),Report);
			UE_LOG(LogTemp,Display,TEXT("OK HairDeck generated %s: %s"),*Cards,*Report);
			Self->HairDeckStatus=bOk?OKReaderT(TEXT("reader.hair.worn_unsaved"))+Cards:OKReaderT(TEXT("reader.hair.cannot_wear"))+Report;
		});
	});
}

// The HairDeck hair she wears kept in her card (okHk): every open of the card puts it on (reader, street, OK Studio),
// and bred children inherit it with the hairstyle. Written to the card itself unless Out names another file.
bool UOKCharacterController::SaveHairDeckToCard(const FString& OutIn,bool bRemove,FString& OutReport)
{
	if(!PreviewActor||PreviewCardPath.IsEmpty()){OutReport=OKReaderT(TEXT("reader.hair.no_character"));return false;}
	if(!bRemove&&PreviewActor->HairDeckCards.IsEmpty()){OutReport=OKReaderT(TEXT("reader.hair.no_hairdeck"));return false;}
	const FString Card=PreviewCardPath;
	const FString Out=OutIn.IsEmpty()?Card:FPaths::ConvertRelativePathToFull(OutIn);
	if(Out!=Card)IFileManager::Get().MakeDirectory(*FPaths::GetPath(Out),true);
	FString Summary;
	if(!FOkSession::CardHairDeck(Card,bRemove?FString():PreviewActor->HairDeckCards,PreviewActor->HairDeckOpts,Out,Summary)){OutReport=Summary;return false;}
	// The card itself now carries it (or not): her later opens follow the card, not the reader's choice.
	if(Out==Card){PreviewActor->HairDeckCards.Reset();PreviewActor->HairDeckOpts.Reset();}
	OutReport=FString::Printf(TEXT("%s -> %s"),*Summary,*Out);
	return true;
}

static FAutoConsoleCommand ReaderHairDeckSaveCmd(TEXT("ok.ReaderHairDeckSave"),
	TEXT("ok.ReaderHairDeckSave [out card | -]: keep the HairDeck hair the reader character wears in her card (the card itself, or out); - takes it out of the card"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		const FString Arg=Args.IsEmpty()?FString():Args[0].TrimQuotes();
		const bool bRemove=Arg==TEXT("-");
		for(TObjectIterator<UOKCharacterController> It;It;++It)
		{
			if(!It->HasPreviewCharacter())continue;
			FString Report;const bool bOk=It->SaveHairDeckToCard(bRemove?FString():Arg,bRemove,Report);
			UE_LOG(LogTemp,Display,TEXT("OK HairDeck save %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*Report);
			It->ScreenNote(2,8.f,bOk?FColor::Cyan:FColor::Orange,bOk?(bRemove?OKReaderT(TEXT("reader.hair.taken_out")):OKReaderT(TEXT("reader.hair.saved"))):Report);
			return;
		}
	}));

static FAutoConsoleCommand ReaderHairDeckCmd(TEXT("ok.ReaderHairDeck"),
	TEXT("ok.ReaderHairDeck <cards_seed0.json> [opts json]: replace the reader character's hair with a HairDeck result"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		if(Args.IsEmpty())return;
		const FString Cards=Args[0].TrimQuotes();
		const FString Opts=Args.Num()>1?FString::Join(TArrayView<const FString>(Args).RightChop(1),TEXT(" ")):FString();
		for(TObjectIterator<UOKCharacterController> It;It;++It)
		{
			if(!It->HasPreviewCharacter())continue;
			FString Report;const bool bOk=It->ApplyHairDeckHair(Cards,Opts,Report);
			UE_LOG(LogTemp,Display,TEXT("OK HairDeck %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*Report);
			It->ScreenNote(2,8.f,bOk?FColor::Cyan:FColor::Orange,bOk?OKReaderT(TEXT("reader.hair.worn")):Report);
			return;
		}
	}));
