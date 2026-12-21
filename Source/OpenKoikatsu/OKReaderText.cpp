#include "OKReaderText.h"
#include "OKBusyProgress.h"
#include "OKReaderUi.h"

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

// The KK / KKS interface's 中文／原文 (OKReaderSetOriginalWords), and whether a maker set is up: together with the chosen
// language they decide the language the words are in (ApplyWordsLanguage). The original's words are the "ja" table,
// which ok-rules carries but offers no player (Tools/ok-rules/src/locale.rs TABLE_LANGS).
FString MakerWordsFile(){return FPaths::ProjectSavedDir()/TEXT("CardReader/maker_words.txt");}
const TCHAR* OriginalLang=TEXT("ja");
FString GChosen=TEXT("zh-TW");
bool GOriginalWords=false;
bool GMakerSetShown=false;

// Puts the words in the language the three above ask for. True when that changed it.
bool ApplyWordsLanguage()
{
	const FString Want=GOriginalWords&&GMakerSetShown?FString(OriginalLang):GChosen;
	if(OKStreetCppText().Lang==Want)return false;
	OKStreetUseCppLanguage(Want);++GLanguageGeneration;
	// The native library has no Japanese table: it keeps to zh-TW, and its rows carry ids the reader says in "ja".
	TellNative(Want);
	OKBusy::Relabel([](const FString& Text){return OKReaderRetranslate(Text);});
	return true;
}

void ReadLanguage()
{
	if(GLanguageRead)return;
	GLanguageRead=true;
	FString Lang;
	if(!FParse::Value(FCommandLine::Get(),TEXT("ReaderLang="),Lang))FFileHelper::LoadFileToString(Lang,*LanguageFile());
	Lang.TrimStartAndEndInline();
	GChosen=OKStreetCppText().Lang;
	for(const auto& L:OKReaderLanguages())if(L.Key==Lang)GChosen=Lang;
	FString Words;
	if(!FParse::Value(FCommandLine::Get(),TEXT("ReaderWords="),Words))FFileHelper::LoadFileToString(Words,*MakerWordsFile());
	GOriginalWords=Words.TrimStartAndEnd()==TEXT("original");
	// The set the reader opens with is known before any word is asked for (its command line or saved choice).
	GMakerSetShown=OKReaderUi::Active().Style.bMakerLayout;
	if(!ApplyWordsLanguage())TellNative(OKStreetCppText().Lang);
}

// The rules the words come from: the ones already open in this process (the street, the one-on-one), else the reader's
// own copy of the DLL, so a rules build elsewhere is not blocked by this process holding it.
FString GRulesError;	// why the rules did not open (empty: they did, or nothing has asked yet)
FString GRulesDll;	// the DLL that was tried
bool RulesReady()
{
	ReadLanguage();
	if(FOKStreetRules* Active=OKStreetActiveRules();Active&&Active->IsOpen())return true;
	static TUniquePtr<FOKStreetRules> ReaderRules;static bool bTried=false;
	if(bTried)return false;
	bTried=true;
	GRulesDll=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("Tools/ok-rules/target/release/ok_rules.dll"));
	if(!FPlatformMisc::GetEnvironmentVariable(TEXT("OK_RULES_DLL")).IsEmpty())GRulesDll=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_RULES_DLL"));
	const FString Built=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("Tools/ok-rules/target/release/ok_rules.dll"));
	const FString Copy=FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir()/TEXT("CardReader/rules")/FString::Printf(TEXT("ok_rules_%u.dll"),FPlatformProcess::GetCurrentProcessId()));
	if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_RULES_DLL")).IsEmpty()&&FPaths::FileExists(Built)&&IFileManager::Get().Copy(*Copy,*Built)==COPY_OK)
		FPlatformMisc::SetEnvironmentVar(TEXT("OK_RULES_DLL"),*Copy);
	ReaderRules=MakeUnique<FOKStreetRules>();FString Error;
	if(!ReaderRules->Open(Error))
	{
		UE_LOG(LogTemp,Error,TEXT("Card reader text: rules not open, the reader shows text ids: %s"),*Error);
		GRulesError=Error.IsEmpty()?FString(TEXT("(no reason given)")):Error;
		ReaderRules.Reset();return false;
	}
	OKStreetSetActiveRules(ReaderRules.Get());
	return true;
}
}

// The rules are where every word on the screen comes from, so when they do not open the screen is a wall of ids that
// looks like an unfinished interface rather than a failed load (2026-11-30: an ok_rules.dll older than a field added
// to rules/acts.toml). This sentence cannot come from the tables -- they are what failed -- so it is written here, in
// the three languages the reader has. The screen keeps it in red for as long as the run lasts (UOKReaderScreen).
FString OKReaderRulesProblem()
{
	if(RulesReady()||GRulesError.IsEmpty())return FString();
	const FString Lang=OKStreetCppText().Lang;
	const bool bParse=GRulesError.Contains(TEXT("parse error"))||GRulesError.Contains(TEXT("unknown field"))||GRulesError.Contains(TEXT("missing field"))||GRulesError.Contains(TEXT("unknown variant"));
	const bool bNoDll=!FPaths::FileExists(GRulesDll)||GRulesError.Contains(TEXT("LoadLibrary"))||GRulesError.Contains(TEXT("ok_rules not open"));
	const TCHAR* Fix=TEXT("cargo build --release -j 8 --manifest-path Tools\\ok-rules\\Cargo.toml");
	// The reason itself, a few lines of it: the file and line the rules stopped at, and what they could not read.
	TArray<FString> Lines;GRulesError.ParseIntoArrayLines(Lines);
	FString Reason;for(int32 I=0;I<Lines.Num()&&I<6;++I)if(!Lines[I].TrimStartAndEnd().IsEmpty())Reason+=TEXT("\n  ")+Lines[I].TrimEnd();
	FString Head,Why,Do;
	if(Lang==TEXT("en"))
	{
		Head=TEXT("The rules did not load: every word on this screen comes from them, so what you see are text ids, not the interface.");
		Why=bNoDll?FString::Printf(TEXT("The rules library could not be opened: %s"),*GRulesDll):bParse?TEXT("A rules file has something this ok_rules.dll cannot read -- usually the DLL is older than the rules files."):TEXT("Reason:");
		Do=FString::Printf(TEXT("Rebuild it from the project folder, then restart the reader:\n  %s"),Fix);
	}
	else if(Lang==TEXT("zh-CN"))
	{
		Head=TEXT("规则没有载入：画面上的字都从规则来，所以现在看到的是文字 id，不是界面本来的样子。");
		Why=bNoDll?FString::Printf(TEXT("打不开规则库：%s"),*GRulesDll):bParse?TEXT("有一个规则档里有这份 ok_rules.dll 读不懂的东西，多半是 DLL 比规则档旧。"):TEXT("原因：");
		Do=FString::Printf(TEXT("在专案资料夹重建后重开读卡器：\n  %s"),Fix);
	}
	else
	{
		Head=TEXT("規則沒有載入：畫面上的字都從規則來，所以現在看到的是文字 id，不是介面本來的樣子。");
		Why=bNoDll?FString::Printf(TEXT("打不開規則庫：%s"),*GRulesDll):bParse?TEXT("有一個規則檔裡有這份 ok_rules.dll 讀不懂的東西，多半是 DLL 比規則檔舊。"):TEXT("原因：");
		Do=FString::Printf(TEXT("在專案資料夾重建後重開讀卡器：\n  %s"),Fix);
	}
	return Head+TEXT("\n")+Why+Reason+TEXT("\n")+Do;
}

const TArray<TPair<FString,FString>>& OKReaderLanguages()
{
	static const TArray<TPair<FString,FString>> Languages={{TEXT("zh-TW"),/* OK_ENDONYM */ TEXT("繁體中文")},{TEXT("zh-CN"),/* OK_ENDONYM */ TEXT("简体中文")},{TEXT("en"),TEXT("English")}};
	return Languages;
}

FString OKReaderLanguage(){ReadLanguage();return OKStreetCppText().Lang;}

FString OKReaderChosenLanguage(){ReadLanguage();return GChosen;}

bool OKReaderSetLanguage(const FString& Lang)
{
	ReadLanguage();
	bool bKnown=false;for(const auto& L:OKReaderLanguages())bKnown|=L.Key==Lang;
	if(!bKnown)return false;
	if(GChosen!=Lang){GChosen=Lang;FFileHelper::SaveStringToFile(Lang,*LanguageFile());}
	// Even when nothing else changes the native side may not have been told yet.
	if(!ApplyWordsLanguage())TellNative(OKStreetCppText().Lang);
	return true;
}

bool OKReaderOriginalWords(){ReadLanguage();return GOriginalWords;}

bool OKReaderSetOriginalWords(bool bOriginal)
{
	ReadLanguage();
	if(GOriginalWords!=bOriginal){GOriginalWords=bOriginal;FFileHelper::SaveStringToFile(FString(bOriginal?TEXT("original"):TEXT("chinese")),*MakerWordsFile());}
	return ApplyWordsLanguage();
}

bool OKReaderSetMakerSetShown(bool bMakerSet)
{
	ReadLanguage();
	GMakerSetShown=bMakerSet;
	return ApplyWordsLanguage();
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
// Every word handed out, in every language it was shown in, back to its id: kept across language changes (the cache
// above is not), so a sentence already on the screen -- a busy notice's 「整理外觀選項」 -- can be said again in the new
// language (OKReaderRetranslate). Only plain ids: a message with arguments cannot be read back.
TMap<FString,FString> GTextIds;
}

FString OKReaderRetranslate(const FString& Text)
{
	if(Text.IsEmpty())return Text;
	FString Id;
	{
		FScopeLock Lock(&GTextCacheLock);
		const FString* Had=GTextIds.Find(Text);
		if(!Had)return Text;
		Id=*Had;
	}
	return OKReaderT(Id);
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
	if(Text!=Id)GTextIds.Add(Text,Id);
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
