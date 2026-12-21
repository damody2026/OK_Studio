#pragma once

#include "CoreMinimal.h"
#include "Dom/JsonObject.h"

// The card reader's words from the shared text tables (Content/IndependentResources/StreetSocialData/Localization/
// <lang>/*.toml, ICU MessageFormat, formatted by ok-rules as the street's OKT/OKMsg are). The reader opens the rules
// itself when nothing has (a private copy of the DLL, as the one-on-one does), on the first word asked for.
// Without the rules the id itself is shown, so a missing table never hides a control.

// The language the words are in now: the chosen one (OKReaderChosenLanguage), or "ja" -- the original games' Japanese --
// while the KK / KKS interface shows 原文 (OKReaderOriginalWords). Code that picks words or readings by language asks this.
FString OKReaderLanguage();
// The language the person chose: -ReaderLang=<lang>, else what was last chosen (Saved/CardReader/language.txt), else
// zh-TW. Always one of OKReaderLanguages: the settings' language list and ok.ReaderLang show this one.
FString OKReaderChosenLanguage();
// Sets (and keeps) the reader's language; the words asked for afterwards are in it. False: not one of OKReaderLanguages.
bool OKReaderSetLanguage(const FString& Lang);
// The KK / KKS interface's words: 中文 (the chosen language, false) or 原文 (true: the original maker's Japanese, the
// "ja" table). Kept in Saved/CardReader/maker_words.txt. It only takes effect while a maker set (FStyle::bMakerLayout) is
// up; every other set keeps the chosen language. True from the setter: the language the words are in changed, so the
// screen has to be written again (OKReaderPageItems::Relabel*).
bool OKReaderOriginalWords();
bool OKReaderSetOriginalWords(bool bOriginal);
// The reader switched to or away from a maker set (UOKReaderScreen::SwitchTo). True: the words' language changed.
bool OKReaderSetMakerSetShown(bool bMakerSet);
// The languages the tables have: code and the language's own name.
const TArray<TPair<FString, FString>>& OKReaderLanguages();
// Changes each time the language does (callers rebuild text they cached).
int32 OKReaderLanguageGeneration();

// Empty while the rules are open. Otherwise what failed, why, and the command that fixes it, in the reader's language
// (written in the C++: the tables are what failed). The reader screen keeps it on screen in red.
FString OKReaderRulesProblem();

// A message without arguments in the reader's language; Id when the rules or the id are missing.
FString OKReaderT(const FString& Id);
// A word OKReaderT handed out earlier (in any language) said again in the reader's language now; anything else as it
// is. For sentences kept as text that outlive a language change (the busy notice's label and step).
FString OKReaderRetranslate(const FString& Text);
// How many ids the table did not have this run (each one is also logged once, with the id). The words still written
// into the C++ as literals are not in here -- they never ask for an id; Tools/count_reader_text.lua counts those.
int32 OKReaderMissingTextIds();
// A message with ICU arguments ({name} / {count, plural, ...}); Id when the rules or the id are missing.
FString OKReaderMsg(const FString& Id, const TSharedPtr<FJsonObject>& Args);
// The words of a row ok-extract (or any other data source) handed over: its `label_id` from the table, with
// `label_args` as the ICU arguments -- an argument whose own value is an id ("reader.…") is resolved first, so
// 「配件欄 3：髮飾」 is one row per table instead of two hundred. Falls back to the row's `label` when the table has
// not got the id, which is why the Rust side still sends one. `label_ids` instead of `label_id` is a chain of
// segments joined with 「／」 (the property pages, whose name is a path): a segment that is not an id is its own word.
FString OKReaderLabelOf(const TSharedPtr<FJsonObject>& Row);


// The argument object in one expression: OKReaderMsg(TEXT("…"), OKReaderArgs(TEXT("name"), Who, TEXT("count"), N)).
// Numbers go in as numbers, so {count, plural, …} picks the right branch; everything else as a string.
inline void OKReaderArgPut(const TSharedRef<FJsonObject>& A, const TCHAR* Name, const FString& Value) { A->SetStringField(Name, Value); }
inline void OKReaderArgPut(const TSharedRef<FJsonObject>& A, const TCHAR* Name, const TCHAR* Value) { A->SetStringField(Name, Value); }
// One overload for every number (int32, float, …): two of them would be ambiguous for the types that convert to both.
template<typename NumberType>
typename TEnableIf<TIsArithmetic<NumberType>::Value>::Type
OKReaderArgPut(const TSharedRef<FJsonObject>& A, const TCHAR* Name, NumberType Value) { A->SetNumberField(Name, double(Value)); }
inline void OKReaderArgsFill(const TSharedRef<FJsonObject>&) {}
template<typename ValueType, typename... RestType>
void OKReaderArgsFill(const TSharedRef<FJsonObject>& A, const TCHAR* Name, const ValueType& Value, RestType&&... Rest)
{
	OKReaderArgPut(A, Name, Value);
	OKReaderArgsFill(A, Forward<RestType>(Rest)...);
}
template<typename... PairType>
TSharedPtr<FJsonObject> OKReaderArgs(PairType&&... Pairs)
{
	const TSharedRef<FJsonObject> A = MakeShared<FJsonObject>();
	OKReaderArgsFill(A, Forward<PairType>(Pairs)...);
	return A;
}
