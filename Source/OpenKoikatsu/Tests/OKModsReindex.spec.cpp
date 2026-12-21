#include "Misc/AutomationTest.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Engine/World.h"
#include "KKRustExtract.h"
#include "KKModIndex.h"
#include "../OKCharacterController.h"
#include "../OKReaderText.h"
#if WITH_DEV_AUTOMATION_TESTS

// D2's constraint, and the reason it is a gate rather than a note in the plan: a mods-index rebuild cannot run while
// this process has the index open, because Windows will not let a file be replaced by the process reading it -- the
// rebuild ends in "access denied" having done nothing (measured 2026-12-08, Docs/ERROR_LOG.md). A card open is
// exactly when it is held. So the button has to REFUSE and SAY SO, and the difference between refusing and failing is
// the whole point: a failure reads as a fault in the program, a refusal tells the person to press it again in a
// moment. Nothing but a test keeps those two apart, because both end with the button not having rebuilt anything.

namespace
{
// Not "StripComments": OKDisplayFilter.spec.cpp has one in its own anonymous namespace, and when the unity build puts
// both test files in one blob the two collide (C2084／C2264, 2026-12-21).
FString ReindexStripComments(const FString& In)
{
	FString Out;
	Out.Reserve(In.Len());
	bool bLine = false, bBlock = false, bString = false;
	for (int32 I = 0; I < In.Len(); ++I)
	{
		const TCHAR C = In[I], N = I + 1 < In.Len() ? In[I + 1] : TEXT('\0');
		if (bLine) { if (C == TEXT('\n')) { bLine = false; Out.AppendChar(C); } continue; }
		if (bBlock) { if (C == TEXT('*') && N == TEXT('/')) { bBlock = false; ++I; } continue; }
		if (!bString && C == TEXT('/') && N == TEXT('/')) { bLine = true; ++I; continue; }
		if (!bString && C == TEXT('/') && N == TEXT('*')) { bBlock = true; ++I; continue; }
		if (C == TEXT('"') && (I == 0 || In[I - 1] != TCHAR(0x5C))) bString = !bString;
		Out.AppendChar(C);
	}
	return Out;
}

/// The ids this page owns, in the order the person meets them.
const TCHAR* const ReindexIds[] = {
	TEXT("reader.settings.mods_reindex"),
	TEXT("reader.settings.mods_reindex_never"),
	TEXT("reader.settings.mods_reindex_at"),
	TEXT("reader.settings.mods_reindex_done"),
	TEXT("reader.settings.mods_reindex_failed"),
	TEXT("reader.settings.mods_reindex_running"),
	TEXT("reader.settings.mods_reindex_busy_card"),
	TEXT("reader.settings.mods_reindex_no_game"),
	TEXT("reader.settings.busy_mods_reindex"),
};
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKModsReindexRefusesDuringACardOpenTest, "OpenKoikatsu.Reader.ModsReindexRefusesDuringACardOpen",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKModsReindexRefusesDuringACardOpenTest::RunTest(const FString&)
{
	UOKCharacterController* G = NewObject<UOKCharacterController>(GetTransientPackage());
	if (!G) { AddError(TEXT("no controller; this test's silence would mean nothing")); return false; }

	// What the index says now. It must say the same afterwards: a refusal that rebuilt anything is not a refusal,
	// and "it said no" on its own cannot tell the two apart.
	const FString Library = FKKModIndex::DefaultLibraryDir();
	const int64 BuiltBefore = FOkSession::ModsIndexBuiltAt(Library);

	const FString Expected = OKReaderT(TEXT("reader.settings.mods_reindex_busy_card"));
	TestTrue(TEXT("the refusal has words of its own"), Expected.Len() > 4);
	TestNotEqual(TEXT("and they are not the id itself (an id with no row reads back as the id)"), Expected, FString(TEXT("reader.settings.mods_reindex_busy_card")));

	G->bLoadInFlight = true;
	FString Said;
	int32 Answers = 0;
	G->ReindexInstalledMods([&Said, &Answers](const FString& Line) { Said = Line; ++Answers; });
	TestEqual(TEXT("it answered, once"), Answers, 1);
	TestEqual(TEXT("and what it said is the refusal, not a failure"), Said, Expected);
	TestFalse(TEXT("no rebuild was started"), G->bModReindexInFlight);
	TestEqual(TEXT("and the index on disk is the one it was"), FOkSession::ModsIndexBuiltAt(Library), BuiltBefore);

	// The positive control: a different refusal for a different reason, so the assertions above are about this flag
	// and not about the function saying one constant thing. It is the already-running flag deliberately, and not
	// "no card loading" -- that path reaches the worker, and on a machine with a game folder set (this one) it
	// starts a real 21 s rebuild of the user's library from a test. Tried on 2026-12-08: the index came out
	// unharmed, because the write is atomic and the process left before it finished, which is luck and not a
	// design. A control must not be able to do the work it is controlling for.
	G->bLoadInFlight = false;
	G->bModReindexInFlight = true;
	FString Other;
	int32 OtherAnswers = 0;
	G->ReindexInstalledMods([&Other, &OtherAnswers](const FString& Line) { Other = Line; ++OtherAnswers; });
	TestEqual(TEXT("the control answered, once"), OtherAnswers, 1);
	TestEqual(TEXT("already running says so"), Other, OKReaderT(TEXT("reader.settings.mods_reindex_running")));
	TestNotEqual(TEXT("and that is not the card refusal"), Other, Expected);
	TestEqual(TEXT("still no rebuild of anything"), FOkSession::ModsIndexBuiltAt(Library), BuiltBefore);
	UE_LOG(LogTemp, Display, TEXT("OK mods reindex gate: refusal=\"%s\" control=\"%s\" built_at=%lld valid=1"), *Said, *Other, BuiltBefore);
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKModsReindexWordsTest, "OpenKoikatsu.Reader.ModsReindexWords",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKModsReindexWordsTest::RunTest(const FString&)
{
	// Every id in every language. An id with no row reads back as the id, so that is what is checked for -- and the
	// count is printed as its own denominator, because a loop over an empty list passes.
	const TCHAR* const Languages[] = { TEXT("zh-TW"), TEXT("zh-CN"), TEXT("en") };
	const FString Was = OKReaderLanguage();
	int32 Checked = 0;
	for (const TCHAR* Lang : Languages)
	{
		OKReaderSetLanguage(Lang);
		for (const TCHAR* Id : ReindexIds)
		{
			const FString Line = OKReaderT(Id);
			TestNotEqual(FString::Printf(TEXT("%s has a row in %s"), Id, Lang), Line, FString(Id));
			TestTrue(FString::Printf(TEXT("%s says something in %s"), Id, Lang), Line.Len() > 1);
			++Checked;
		}
	}
	OKReaderSetLanguage(Was);
	TestEqual(TEXT("ids x languages"), Checked, int32(UE_ARRAY_COUNT(ReindexIds)) * int32(UE_ARRAY_COUNT(Languages)));
	UE_LOG(LogTemp, Display, TEXT("OK mods reindex words checked=%d of %d valid=1"), Checked,
		int32(UE_ARRAY_COUNT(ReindexIds)) * int32(UE_ARRAY_COUNT(Languages)));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKModsReindexRefusesBeforeItWorksTest, "OpenKoikatsu.Reader.ModsReindexRefusesBeforeItWorks",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKModsReindexRefusesBeforeItWorksTest::RunTest(const FString&)
{
	// The order the compiler cannot see: both refusals come before the worker is started. Refusing afterwards would
	// still print the same words while a walk of 7,296 packages was already under way against a database this
	// process holds open -- the exact state the refusal exists to prevent, and the behaviour test above would still
	// pass, because it only sees what was said.
	FString Cpp;
	const FString Path = FPaths::ProjectDir() / TEXT("Source/OpenKoikatsu/OKGalleryWidget.cpp");
	if (!FFileHelper::LoadFileToString(Cpp, *Path)) { AddError(TEXT("could not read OKGalleryWidget.cpp; this scan's silence would mean nothing")); return false; }
	TestTrue(TEXT("the file was read whole"), Cpp.Len() > 100000);
	const FString Code = ReindexStripComments(Cpp);
	TestTrue(TEXT("stripping comments removed something"), Code.Len() < Cpp.Len() - 1000);

	const int32 Begin = Code.Find(TEXT("void UOKCharacterController::ReindexInstalledMods"));
	if (Begin == INDEX_NONE) { AddError(TEXT("ReindexInstalledMods is not in this file any more; the scan reads as a pass")); return false; }
	const int32 End = Code.Find(TEXT("\nvoid UOKCharacterController::"), ESearchCase::CaseSensitive, ESearchDir::FromStart, Begin + 40);
	const FString Body = Code.Mid(Begin, (End == INDEX_NONE ? Code.Len() : End) - Begin);
	TestTrue(TEXT("the body was found and is not a sliver"), Body.Len() > 400);

	const int32 Loading = Body.Find(TEXT("bLoadInFlight"));
	const int32 InFlightAt = Body.Find(TEXT("bModReindexInFlight"));
	const int32 Worker = Body.Find(TEXT("Async(EAsyncExecution"));
	TestTrue(TEXT("it looks at whether a card is loading"), Loading != INDEX_NONE);
	TestTrue(TEXT("it looks at whether a rebuild is already running"), InFlightAt != INDEX_NONE);
	TestTrue(TEXT("and it starts a worker"), Worker != INDEX_NONE);
	TestTrue(FString::Printf(TEXT("the card-open refusal comes before the worker (%d < %d)"), Loading, Worker), Loading < Worker);
	TestTrue(FString::Printf(TEXT("so does the already-running one (%d < %d)"), InFlightAt, Worker), InFlightAt < Worker);
	// And the folder is forgotten before the index is re-read, or the reader keeps answering from the table it read
	// at startup while the numbers on screen say the rebuild worked (StartInstalledModIndex returns at once when it
	// is given the folder it already indexed).
	const int32 Forget = Body.Find(TEXT("ModIndexDir.Reset()"));
	const int32 Reread = Body.Find(TEXT("StartInstalledModIndex("));
	TestTrue(TEXT("the indexed folder is forgotten"), Forget != INDEX_NONE);
	TestTrue(TEXT("and the index is re-read"), Reread != INDEX_NONE);
	TestTrue(FString::Printf(TEXT("forgotten before re-read (%d < %d)"), Forget, Reread), Forget != INDEX_NONE && Reread != INDEX_NONE && Forget < Reread);
	UE_LOG(LogTemp, Display, TEXT("OK mods reindex order loading=%d running=%d worker=%d forget=%d reread=%d body=%d valid=1"),
		Loading, InFlightAt, Worker, Forget, Reread, Body.Len());
	return true;
}

#endif
