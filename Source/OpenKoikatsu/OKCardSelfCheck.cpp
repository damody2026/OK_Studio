#include "OKCardSelfCheck.h"
#include "OKCharacterController.h"
#include "OKReaderText.h"
#include "KKRustExtract.h"
#include "Async/Async.h"
#include "Components/TextBlock.h"
#include "UObject/UObjectIterator.h"
#include "Dom/JsonObject.h"
#include "HAL/FileManager.h"
#include "HAL/IConsoleManager.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

// The part names of okcard_check.rs.
static FString PartWord(const FString& Part)
{
	static const TPair<const TCHAR*,const TCHAR*> Words[]={
		{TEXT("top"),TEXT("reader.save.check_part_top")},
		{TEXT("bottom"),TEXT("reader.save.check_part_bottom")},
		{TEXT("bra"),TEXT("reader.save.check_part_bra")},
		{TEXT("shorts"),TEXT("reader.save.check_part_shorts")},
		{TEXT("gloves"),TEXT("reader.save.check_part_gloves")},
		{TEXT("pantyhose"),TEXT("reader.save.check_part_pantyhose")},
		{TEXT("socks"),TEXT("reader.save.check_part_socks")},
		{TEXT("shoes_outer"),TEXT("reader.save.check_part_shoes_outer")},
		{TEXT("hair"),TEXT("reader.save.check_part_hair")},
		{TEXT("accessory"),TEXT("reader.save.check_part_accessory")},
		{TEXT("face"),TEXT("reader.save.check_part_face")},
	};
	for(const auto& W:Words)if(Part==W.Key)return OKReaderT(W.Value);
	return Part;
}

FString OKCardSelfCheck::Words(const FString& Report,const FString& Card,bool& bLacks)
{
	bLacks=false;
	TSharedPtr<FJsonObject> Root;
	if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Report),Root)||!Root.IsValid())return OKReaderT(TEXT("reader.save.check_unknown"));
	const FString State=Root->GetStringField(TEXT("state"));
	if(State==TEXT("opens"))return OKReaderT(TEXT("reader.save.check_ok"));
	if(State==TEXT("other"))return FString();	// not a card that stands alone: nothing to say
	if(State!=TEXT("lacks"))return OKReaderT(TEXT("reader.save.check_unknown"));
	bLacks=true;
	const auto Fill=[](const TCHAR* Id,std::initializer_list<TPair<const TCHAR*,FString>> Values)
	{auto Args=MakeShared<FJsonObject>();for(const auto& V:Values)Args->SetStringField(V.Key,V.Value);return OKReaderMsg(Id,Args);};
	FString Text=Fill(TEXT("reader.save.check_lacks"),{{TEXT("path"),Card}});
	const TSharedPtr<FJsonObject>* Outfits=nullptr;
	if(Root->TryGetObjectField(TEXT("outfits"),Outfits))
	{
		TArray<int32> Order;for(const auto& Row:(*Outfits)->Values)Order.Add(FCString::Atoi(*FString(Row.Key)));Order.Sort();
		for(const int32 Outfit:Order)
		{
			const auto Row=(*Outfits)->GetObjectField(FString::FromInt(Outfit));TArray<FString> Parts;
			for(const auto& Part:Row->GetArrayField(TEXT("parts")))Parts.Add(PartWord(Part->AsString()));
			// Colours, shaders, models: nothing a player has a name for, so how many.
			if(const int32 Other=Row->GetIntegerField(TEXT("other"))){auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("count"),Other);Parts.Add(OKReaderMsg(TEXT("reader.save.check_other"),Args));}
			Text+=Fill(TEXT("reader.save.check_outfit"),{{TEXT("n"),FString::FromInt(Outfit+1)},{TEXT("parts"),FString::Join(Parts,*OKReaderT(TEXT("reader.save.check_and")))}});
		}
	}
	return Text+OKReaderT(TEXT("reader.save.check_advice"));
}

void OKCardSelfCheck::Begin(UOKCharacterController* Reader,const FString& Card,const FString& Saved)
{
	check(IsInGameThread());
	static FCriticalSection OneAtATime;
	const TWeakObjectPtr<UOKCharacterController> Weak(Reader);
	Async(EAsyncExecution::Thread,[Weak,Card,Saved]
	{
		const auto Stamp=[&Card]{return TPair<FDateTime,int64>(IFileManager::Get().GetTimeStamp(*Card),IFileManager::Get().FileSize(*Card));};
		const auto Asked=Stamp();
		FScopeLock Lock(&OneAtATime);
		// Saved again since: that save has its own check behind this one.
		if(Stamp()!=Asked){UE_LOG(LogTemp,Display,TEXT("OK card self-check left out, the file changed: %s"),*Card);return;}
		const double Start=FPlatformTime::Seconds();
		const FString Report=FOkSession::CheckOkCard(Card);
		const bool bChanged=Stamp()!=Asked;
		UE_LOG(LogTemp,Display,TEXT("OK card self-check seconds=%.1f changed=%d card=%s report=%s"),FPlatformTime::Seconds()-Start,bChanged,*Card,Report.IsEmpty()?TEXT("(none)"):*Report);
		if(bChanged)return;
		AsyncTask(ENamedThreads::GameThread,[Weak,Card,Saved,Report]
		{
			auto* Reader=Weak.Get();if(!Reader)return;
			bool bLacks=false;const FString Outcome=Words(Report,Card,bLacks);
			// The line the save left, unless something else has been written there since.
			// (What came after it on the same line, the low-poly file's, stays.)
			const FString Before=Saved+OKReaderT(TEXT("reader.save.checking"));
			if(Reader->InspectorText&&Reader->InspectorText->GetText().ToString().StartsWith(Before))
				Reader->InspectorText->SetText(FText::FromString(Saved+(Outcome.IsEmpty()?FString():TEXT("\n")+Outcome)+Reader->InspectorText->GetText().ToString().Mid(Before.Len())));
			// Not looked at after all (a child who depends on her parents): the notice stops saying it is.
			if(Outcome.IsEmpty()){if(!Saved.IsEmpty())Reader->ScreenNote(1,8.f,FColor::Green,Saved);return;}
			// A notice of its own: the next save must not write over what this card lacks.
			Reader->ScreenNote(bLacks?7101:7100,bLacks?60.f:6.f,bLacks?FColor::Red:Report.Contains(TEXT("\"opens\""))?FColor::Green:FColor::Yellow,Outcome);
		});
	});
}

// The check on any card, for the tests: the outcome is in the log and, when it lacks something, on screen.
static FAutoConsoleCommand GOKCardSelfCheck(TEXT("ok.CardSelfCheck"),TEXT("ok.CardSelfCheck <OK card.png>: opens the card from itself alone, in the background, and says what it lacks"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		if(!Args.Num())return;
		for(TObjectIterator<UOKCharacterController> It;It;++It)if(It->GetWorld()&&It->GetWorld()->IsGameWorld()){OKCardSelfCheck::Begin(*It,FString::Join(Args,TEXT(" ")),FString());return;}
	}));