#include "OKReaderText.h"

#include "HAL/FileManager.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "OKStreetRules.h"
#include "OKStreetSocialText.h"
#include "KKRustExtract.h"

namespace
{
FString LanguageFile(){return FPaths::ProjectSavedDir()/TEXT("CardReader/language.txt");}
int32 GLanguageGeneration=0;
bool GLanguageRead=false;

// The native library puts a few sentences on the screen itself (an open it refuses, an appearance edit it cannot
// do). It is linked into us and cannot know what language we are showing, so we tell it -- here at start and again
// on every change (Tools/ok-extract/src/tr.rs, Docs/RUST_SIDE_I18N_PLAN_20261129.md).
void TellNative(const FString& Lang)
{
	const bool bKnown=FOkSession::SetLanguage(Lang);
	UE_LOG(LogTemp,Display,TEXT("Card reader text: native language <- %s (%s)"),*Lang,bKnown?TEXT("known"):TEXT("fell back to zh-TW"));
}

void ReadLanguage()
{
	if(GLanguageRead)return;
	GLanguageRead=true;
	FString Lang;
	if(!FParse::Value(FCommandLine::Get(),TEXT("ReaderLang="),Lang))FFileHelper::LoadFileToString(Lang,*LanguageFile());
	Lang.TrimStartAndEndInline();
	for(const auto& L:OKReaderLanguages())if(L.Key==Lang){OKStreetUseCppLanguage(Lang);TellNative(Lang);return;}
	TellNative(OKStreetCppText().Lang);
}

// The rules the words come from: the ones already open in this process (the street, the one-on-one), else the reader's
// own copy of the DLL, so a rules build elsewhere is not blocked by this process holding it.
bool RulesReady()
{
	ReadLanguage();
	if(FOKStreetRules* Active=OKStreetActiveRules();Active&&Active->IsOpen())return true;
	static TUniquePtr<FOKStreetRules> ReaderRules;static bool bTried=false;
	if(bTried)return false;
	bTried=true;
	const FString Built=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("Tools/ok-rules/target/release/ok_rules.dll"));
	const FString Copy=FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir()/TEXT("CardReader/rules")/FString::Printf(TEXT("ok_rules_%u.dll"),FPlatformProcess::GetCurrentProcessId()));
	if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_RULES_DLL")).IsEmpty()&&FPaths::FileExists(Built)&&IFileManager::Get().Copy(*Copy,*Built)==COPY_OK)
		FPlatformMisc::SetEnvironmentVar(TEXT("OK_RULES_DLL"),*Copy);
	ReaderRules=MakeUnique<FOKStreetRules>();FString Error;
	if(!ReaderRules->Open(Error)){UE_LOG(LogTemp,Warning,TEXT("Card reader text: rules not open, the reader shows text ids: %s"),*Error);ReaderRules.Reset();return false;}
	OKStreetSetActiveRules(ReaderRules.Get());
	return true;
}
}

const TArray<TPair<FString,FString>>& OKReaderLanguages()
{
	static const TArray<TPair<FString,FString>> Languages={{TEXT("zh-TW"),/* OK_ENDONYM */ TEXT("繁體中文")},{TEXT("zh-CN"),/* OK_ENDONYM */ TEXT("简体中文")},{TEXT("en"),TEXT("English")}};
	return Languages;
}

FString OKReaderLanguage(){ReadLanguage();return OKStreetCppText().Lang;}

bool OKReaderSetLanguage(const FString& Lang)
{
	ReadLanguage();
	bool bKnown=false;for(const auto& L:OKReaderLanguages())bKnown|=L.Key==Lang;
	if(!bKnown)return false;
	TellNative(Lang);	// even when nothing else changes: the native side may not have been told yet
	if(OKStreetCppText().Lang==Lang)return true;
	OKStreetUseCppLanguage(Lang);++GLanguageGeneration;
	FFileHelper::SaveStringToFile(Lang,*LanguageFile());
	return true;
}

int32 OKReaderLanguageGeneration(){return GLanguageGeneration;}

namespace
{
// Ids the table does not have: OKT hands the id back, so the screen shows the id. Each one is said once, and the
// running count goes with it -- that number is the work left on the id side, and it must go to zero as the reader's
// words move into the tables (Docs/READER_WALKTHROUGH_FINDINGS_20261128.md UI-7). It does not count the words still
// written into the C++ as literals: those never ask for an id at all, and Tools/count_reader_text.lua counts those.
TSet<FString> GMissingIds;
void NoteMissing(const FString& Id)
{
	if(GMissingIds.Contains(Id))return;
	GMissingIds.Add(Id);
	UE_LOG(LogTemp,Warning,TEXT("Card reader text: the %s table has no id %s (%d missing so far)"),*OKReaderLanguage(),*Id,GMissingIds.Num());
}
}

int32 OKReaderMissingTextIds(){return GMissingIds.Num();}

namespace
{
// The same handful of words is asked for thousands of times in one screen build: every one of the 4,384 detail
// property rows is a chain of three or four ids, and the page resolves them for all of them to filter and page.
// Formatting each id once per language turns that back into a few hundred calls into the rules.
FCriticalSection GTextCacheLock;
TMap<FString,FString> GTextCache;
int32 GTextCacheGeneration=-1;
}

FString OKReaderT(const FString& Id)
{
	if(Id.IsEmpty()||!RulesReady())return Id;
	{
		FScopeLock Lock(&GTextCacheLock);
		if(GTextCacheGeneration!=GLanguageGeneration){GTextCache.Reset();GTextCacheGeneration=GLanguageGeneration;}
		if(const FString* Had=GTextCache.Find(Id))return *Had;
	}
	const FString Text=FString(OKT(*Id));
	if(Text==Id)NoteMissing(Id);
	FScopeLock Lock(&GTextCacheLock);
	GTextCache.Add(Id,Text);
	return Text;
}

FString OKReaderMsg(const FString& Id,const TSharedPtr<FJsonObject>& Args)
{
	FString Out;
	if(Id.IsEmpty()||!RulesReady()||!OKStreetRulesText(*Id,Args,Out)){if(!Id.IsEmpty())NoteMissing(Id);return Id;}
	if(Out==Id)NoteMissing(Id);
	return Out;
}

namespace {
FString OneLabel(const FString& Id,const TSharedPtr<FJsonObject>* Args)
{
	if(Id.IsEmpty())return Id;
	if(!Args||!(*Args).IsValid())return OKReaderT(Id);
	const TSharedRef<FJsonObject> Resolved=MakeShared<FJsonObject>();
	for(const auto& Pair:(*Args)->Values)
	{
		FString Text;
		if(Pair.Value.IsValid()&&Pair.Value->TryGetString(Text)&&Text.StartsWith(TEXT("reader.")))Resolved->SetStringField(Pair.Key,OKReaderT(Text));
		else Resolved->SetField(Pair.Key,Pair.Value);
	}
	return OKReaderMsg(Id,Resolved);
}
}

FString OKReaderLabelOf(const TSharedPtr<FJsonObject>& Row)
{
	if(!Row.IsValid())return FString();
	FString Fallback;Row->TryGetStringField(TEXT("label"),Fallback);
	const TSharedPtr<FJsonObject>* Args=nullptr;
	if(!Row->TryGetObjectField(TEXT("label_args"),Args))Args=nullptr;
	const TArray<TSharedPtr<FJsonValue>>* Chain=nullptr;
	if(Row->TryGetArrayField(TEXT("label_ids"),Chain)&&Chain&&Chain->Num())
	{
		TArray<FString> Parts;bool bAnyMissing=false;
		for(const TSharedPtr<FJsonValue>& Value:*Chain)
		{
			if(!Value.IsValid())continue;
			// A segment is its id, or {"id":…,"args":{…}} when it takes one of its own (「第 2 組」).
			FString Segment;TSharedPtr<FJsonObject> Own;
			if(const TSharedPtr<FJsonObject>* Object=nullptr;Value->TryGetObject(Object)&&Object&&(*Object).IsValid())
			{
				if(!(*Object)->TryGetStringField(TEXT("id"),Segment))continue;
				const TSharedPtr<FJsonObject>* OwnArgs=nullptr;
				if((*Object)->TryGetObjectField(TEXT("args"),OwnArgs)&&OwnArgs)Own=*OwnArgs;
			}
			else if(!Value->TryGetString(Segment))continue;
			if(!Segment.StartsWith(TEXT("reader."))){Parts.Add(Segment);continue;}
			const FString Said=OneLabel(Segment,Own.IsValid()?&Own:Args);
			if(Said==Segment)bAnyMissing=true;
			Parts.Add(Said);
		}
		// One missing segment would read as a bare id in the middle of a name: the whole chain falls back instead.
		if(bAnyMissing&&!Fallback.IsEmpty())return Fallback;
		return FString::Join(Parts,TEXT("／"));
	}
	FString Id;
	if(!Row->TryGetStringField(TEXT("label_id"),Id)||Id.IsEmpty())return Fallback;
	const FString Said=OneLabel(Id,Args);
	return Said==Id&&!Fallback.IsEmpty()?Fallback:Said;
}
