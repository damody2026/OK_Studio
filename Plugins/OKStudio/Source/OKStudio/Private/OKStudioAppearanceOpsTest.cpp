#include "Misc/AutomationTest.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "OKSceneDocument.h"
#if WITH_DEV_AUTOMATION_TESTS

// E1 (Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md §E.1a): a scene character carries her appearance edits, and the build
// applies them to a throwaway work card it opens instead of her own. These gates hold the three things nothing else
// would notice: that the edits are part of the state that rebuilds her, that they survive the scene file, and that
// every path that opens a character goes through the work card -- a second open site that forgot it would show the
// unedited card and say nothing at all.

namespace
{
/** Comments stripped: a scan that reads the paragraph explaining what it forbids is as useless red as it is green. */
FString OKStripComments(const FString& In)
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

bool OKReadSource(const FString& Relative, FString& Out, FString& OutWhy)
{
	const FString Path = FPaths::ProjectDir() / Relative;
	if (!FFileHelper::LoadFileToString(Out, *Path)) { OutWhy = TEXT("could not read ") + Path; return false; }
	return true;
}

/** The body of one function: from its definition to the first line that is just a closing brace, at column 0 or one
 *  tab in (a function inside an anonymous namespace is indented).
 *
 *  These sources are CRLF, so a terminator spelled "\n}\n" matches nothing at all and the body runs to the end of
 *  the file -- and then a scan that looks for a name finds it somewhere else entirely and passes while guarding
 *  nothing. That is exactly what the first version of this file did: it read 145,465 characters of "PrepareKey"
 *  (2026-12-08), and it was green. Which is why every caller asserts the body's length against the file's. */
FString OKFunctionBody(const FString& Code, const FString& Signature)
{
	const int32 Begin = Code.Find(Signature);
	if (Begin == INDEX_NONE) return FString();
	int32 End = INDEX_NONE;
	for (const TCHAR* Close : { TEXT("\r\n}"), TEXT("\r\n\t}"), TEXT("\n}"), TEXT("\n\t}") })
	{
		const int32 At = Code.Find(Close, ESearchCase::CaseSensitive, ESearchDir::FromStart, Begin + Signature.Len());
		if (At != INDEX_NONE && (End == INDEX_NONE || At < End)) End = At;
	}
	return Code.Mid(Begin, (End == INDEX_NONE ? Code.Len() : End) - Begin);
}

int32 OKCount(const FString& Haystack, const FString& Needle)
{
	int32 N = 0;
	for (int32 At = Haystack.Find(Needle); At != INDEX_NONE; At = Haystack.Find(Needle, ESearchCase::CaseSensitive, ESearchDir::FromStart, At + 1)) ++N;
	return N;
}
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceOpsStateTest, "OpenKoikatsu.Studio.AppearanceOpsIsPartOfTheState",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceOpsStateTest::RunTest(const FString&)
{
	// A field the rebuild key does not know about is a field whose change never reaches the character: the panel
	// would show the edit, the scene would hold it, and she would keep standing there as she was.
	FOKSceneCharacter A, B;
	TestTrue(TEXT("two untouched characters have the same state"), A.SameState(B));
	B.AppearanceOps = TEXT("[{\"key\":\"accessory.parts.0.parentKey\",\"value\":\"a_n_hand_L\"}]");
	TestFalse(TEXT("an appearance edit is a different state"), A.SameState(B));
	A.AppearanceOps = B.AppearanceOps;
	TestTrue(TEXT("and the same edit is the same state again"), A.SameState(B));
	// The control: the field is not simply making SameState always false, and the rest of the state still counts.
	FOKSceneCharacter C = A, D = A;
	TestTrue(TEXT("two copies of an edited character are the same state"), C.SameState(D));
	D.Blush = 0.5f;
	TestFalse(TEXT("and another state field still counts"), C.SameState(D));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceOpsSceneTest, "OpenKoikatsu.Studio.AppearanceOpsSurvivesTheScene",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceOpsSceneTest::RunTest(const FString&)
{
	UOKSceneDocument* Doc = NewObject<UOKSceneDocument>(GetTransientPackage());
	if (!Doc) { AddError(TEXT("no document; this test's silence would mean nothing")); return false; }
	const FString Ops = TEXT("[{\"key\":\"accessory.parts.3.parentKey\",\"value\":\"a_n_hand_L\"},{\"key\":\"accessory.parts.3.addMove.0.0.0\",\"value\":1.5}]");
	FOKSceneObject O;
	O.Id = 7;
	O.Kind = EOKSceneObjectKind::Character;
	O.Character.Card = TEXT("Content/CharacterCards/CrowdAPNG/C001.png");
	O.Character.AppearanceOps = Ops;
	Doc->Objects.Add(O);
	const FString Json = Doc->ToJson();
	// In the file as well as in the struct: a field pruned on the way out would still round-trip through a document
	// that holds it in memory, and this test would pass while the scene on disk had lost her edits.
	TestTrue(TEXT("the edits are in the scene text"), Json.Contains(TEXT("ppearanceOps")));
	TestTrue(TEXT("and so is the value"), Json.Contains(TEXT("a_n_hand_L")));
	UOKSceneDocument* Back = NewObject<UOKSceneDocument>(GetTransientPackage());
	FString Error;
	if (!Back || !Back->FromJson(Json, Error)) { AddError(FString::Printf(TEXT("the scene did not read back: %s"), *Error)); return false; }
	const FOKSceneObject* R = Back->Objects.FindByPredicate([](const FOKSceneObject& X) { return X.Id == 7; });
	if (!R) { AddError(TEXT("the character did not read back")); return false; }
	TestEqual(TEXT("the edits read back exactly"), R->Character.AppearanceOps, Ops);
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance ops scene: chars=%d json=%d ops=%d valid=1"), Back->Objects.Num(), Json.Len(), R->Character.AppearanceOps.Len());
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceOpsReachesEveryOpenTest, "OpenKoikatsu.Studio.AppearanceOpsReachesEveryOpen",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceOpsReachesEveryOpenTest::RunTest(const FString&)
{
	// Measured, not remembered (2026-12-08): a character's session is opened from a card in exactly two places --
	// the worker that opens ahead of the frame, and the synchronous build that runs when nothing was prepared. Both
	// must go through the work card; one that did not would draw the person's unedited card and report success.
	// The count is asserted so a third open site added later cannot slip past as "both of the two I know about".
	FString Cpp, Why;
	if (!OKReadSource(TEXT("Plugins/OKStudio/Source/OKStudio/Private/OKSceneActor.cpp"), Cpp, Why)) { AddError(Why + TEXT("; this scan's silence would mean nothing")); return false; }
	TestTrue(TEXT("the file was read whole"), Cpp.Len() > 100000);
	const FString Code = OKStripComments(Cpp);
	TestTrue(TEXT("stripping comments removed something"), Code.Len() < Cpp.Len() - 1000);

	const int32 Opens = OKCount(Code, TEXT("Session.Open(FString()"));
	const int32 Through = OKCount(Code, TEXT("CardToOpen("));
	TestEqual(TEXT("a character's card is opened in two places"), Opens, 2);
	// One definition plus one call at each open: three. Fewer means an open that does not go through it.
	TestEqual(TEXT("and every one of them goes through the work card"), Through, 1 + Opens);
	// The empty case is the path that must not change: her own card, nothing read, nothing written.
	TestTrue(TEXT("empty edits return her own card"), Code.Contains(TEXT("if (C.AppearanceOps.IsEmpty()) return Card;")));
	// The work card's upper bound, asserted as the two things that make it a constant rather than as a file count
	// (a count would be trivially true on a scene with one character): named by object id, and the old ones dropped
	// before the request is written. Together they mean one file per character however many times she is rebuilt --
	// the denominator does not grow with the number of opens, which is the difference between a bound and a leak.
	const FString Resolve = OKFunctionBody(Code, TEXT("FString CardToOpen(int32 ObjectId, const FOKSceneCharacter& C, FString& OutError)"));
	TestTrue(TEXT("the work card resolver was found"), Resolve.Len() > 500);
	TestTrue(FString::Printf(TEXT("and it is one function, not the rest of the file (%d of %d)"), Resolve.Len(), Code.Len()), Resolve.Len() < Code.Len() / 8);
	const int32 Drop = Resolve.Find(TEXT("DropAppearanceWork(ObjectId)"));
	const int32 Write = Resolve.Find(TEXT("SaveStringToFile"));
	TestTrue(TEXT("the old work cards are dropped"), Drop != INDEX_NONE);
	TestTrue(TEXT("and the request is written"), Write != INDEX_NONE);
	TestTrue(FString::Printf(TEXT("dropped before the request is written (%d < %d)"), Drop, Write), Drop != INDEX_NONE && Write != INDEX_NONE && Drop < Write);
	TestTrue(TEXT("and the work card is named by object id"), Resolve.Contains(TEXT("%d-%s.png")) && Resolve.Contains(TEXT("ObjectId,")));
	// The rebuild key: the hash, not the text (the key is printed into the log and used as a cache key).
	const FString Key = OKFunctionBody(Code, TEXT("FString PrepareKey(const FOKSceneCharacter& C)"));
	TestTrue(TEXT("the rebuild key was found"), Key.Len() > 100);
	TestTrue(FString::Printf(TEXT("and it is one function, not the rest of the file (%d of %d)"), Key.Len(), Code.Len()), Key.Len() < Code.Len() / 8);
	TestTrue(TEXT("the rebuild key knows the edits"), Key.Contains(TEXT("AppearanceOps")));
	TestTrue(TEXT("as a hash, not as their text"), Key.Contains(TEXT("FMD5::HashAnsiString(*C.AppearanceOps)")));
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance ops opens=%d through=%d key=%d code=%d valid=1"), Opens, Through, Key.Len(), Code.Len());
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceOpsCopiesTest, "OpenKoikatsu.Studio.AppearanceOpsIsNamedAtEveryCopy",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceOpsCopiesTest::RunTest(const FString&)
{
	// The two places that copy a character's state field by field at document level. A new field is dropped at each
	// of them in silence, and only when somebody replaces a card or pastes a status -- which is why they get one
	// assertion each and not one between them.
	//
	// The VNGE patch language (the timeline's own character state) is deliberately NOT one of them: a keyframe that
	// changed appearance would rebuild the character mid-animation, and whether a timeline may do that is a product
	// decision, not plumbing. Its hand-written keyed state leaves `AccessoriesShown` out for the same reason, so
	// this field is in the company it belongs to (OKSceneDocument.cpp `KeyedState`).
	FString Cpp, Why;
	if (!OKReadSource(TEXT("Plugins/OKStudio/Source/OKStudio/Private/OKStudioVnge.cpp"), Cpp, Why)) { AddError(Why + TEXT("; this scan's silence would mean nothing")); return false; }
	TestTrue(TEXT("the file was read whole"), Cpp.Len() > 100000);
	const FString Code = OKStripComments(Cpp);
	TestTrue(TEXT("stripping comments removed something"), Code.Len() < Cpp.Len() - 1000);

	const FString Replace = OKFunctionBody(Code, TEXT("int32 FOKStudioVngeRuntime::BatchReplaceCharacterCards"));
	const FString Paste = OKFunctionBody(Code, TEXT("int32 FOKStudioVngeRuntime::PasteCharacterStatus"));
	TestTrue(TEXT("the card replacement was found"), Replace.Len() > 200);
	TestTrue(TEXT("the status paste was found"), Paste.Len() > 200);
	// Each is one function, not the rest of the file: a runaway body would find these names somewhere else.
	TestTrue(FString::Printf(TEXT("the card replacement is one function (%d of %d)"), Replace.Len(), Code.Len()), Replace.Len() < Code.Len() / 20);
	TestTrue(FString::Printf(TEXT("the status paste is one function (%d of %d)"), Paste.Len(), Code.Len()), Paste.Len() < Code.Len() / 20);
	// Replacing the card clears them: they name this card's slots and fields, and the new card's slot 3 is not hers.
	TestTrue(TEXT("replacing the card says what happens to the edits"), Replace.Contains(TEXT("AppearanceOps")));
	TestTrue(TEXT("and clears them"), Replace.Contains(TEXT("AppearanceOps.Reset()")));
	// Pasting carries them, under the same condition as the accessories they are mostly about.
	TestTrue(TEXT("pasting a status carries the edits"), Paste.Contains(TEXT("Dst.AppearanceOps = Src.AppearanceOps")));
	TestTrue(TEXT("under the accessory condition"), Paste.Contains(TEXT("bKeepAccessories")));
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance ops copies replace=%d paste=%d valid=1"), Replace.Len(), Paste.Len());
	return true;
}

#endif
