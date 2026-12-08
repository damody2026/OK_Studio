#include "Misc/AutomationTest.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "OKSceneDocument.h"
#include "SOKStudioPanel.h"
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

// E2a (§E.2a): the Studio panel's accessory edit rows. Four columns stage into `AccStaged`, and ONE apply writes
// them into `AppearanceOps`. The two gates below hold the two things nothing else would notice.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceEditsMergeTest, "OpenKoikatsu.Studio.AppearanceEditsMerge",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceEditsMergeTest::RunTest(const FString&)
{
	// 套用一批暫存的 edits 是這一段裡唯一會動到別人資料的地方。失效模式有四個，而每一個在「單獨套用一次」
	// 上都看起來完全正常：①覆蓋而不是累積 ②同 key 留下兩列（舊的那一列可能贏）③把 `op` 列一起丟掉
	// ④既有的文字不是陣列時照樣寫出去（那會把別人的東西換成我們的）。
	const FString Existing = TEXT("[{\"key\":\"accessory.parts.0.parentKey\",\"value\":\"a_n_head\"},")
		TEXT("{\"op\":\"accessory_copy\",\"from\":1,\"to\":2},{\"key\":\"accessory.parts.5.noShake\",\"value\":true}]");
	TMap<FString, TSharedPtr<FJsonValue>> Staged;
	Staged.Add(TEXT("accessory.parts.0.parentKey"), MakeShared<FJsonValueString>(TEXT("a_n_hand_L")));
	Staged.Add(TEXT("accessory.parts.0.addMove.2.0.0"), MakeShared<FJsonValueNumber>(3.5));
	FString Out;
	if (!SOKStudioPanel::MergeAppearanceEdits(Existing, Staged, Out)) { AddError(TEXT("the merge refused a good input")); return false; }
	TArray<TSharedPtr<FJsonValue>> Rows;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Out), Rows)) { AddError(TEXT("the merge did not write a JSON array: ") + Out.Left(200)); return false; }
	// 一列一個 key（`op` 列沒有 key），所以這張表同時答「幾列」與「同 key 有沒有留下兩列」。
	auto Keyed = [&Rows](const FString& Key)
	{
		TArray<TSharedPtr<FJsonObject>> Found;
		for (const TSharedPtr<FJsonValue>& V : Rows)
		{
			const TSharedPtr<FJsonObject>* O = nullptr;
			FString K;
			if (V.IsValid() && V->TryGetObject(O) && O && (*O)->TryGetStringField(TEXT("key"), K) && K == Key) Found.Add(*O);
		}
		return Found;
	};
	TestEqual(TEXT("two kept, one replaced, one new"), Rows.Num(), 4);
	TestEqual(TEXT("the replaced key is there once, not twice"), Keyed(TEXT("accessory.parts.0.parentKey")).Num(), 1);
	const TArray<TSharedPtr<FJsonObject>> Parent = Keyed(TEXT("accessory.parts.0.parentKey"));
	FString Bone;
	if (Parent.Num() == 1 && Parent[0]->TryGetStringField(TEXT("value"), Bone)) TestEqual(TEXT("and it holds the new value"), Bone, FString(TEXT("a_n_hand_L")));
	else AddError(TEXT("the replaced row has no value"));
	TestEqual(TEXT("the untouched row is kept"), Keyed(TEXT("accessory.parts.5.noShake")).Num(), 1);
	TestEqual(TEXT("the new row is there"), Keyed(TEXT("accessory.parts.0.addMove.2.0.0")).Num(), 1);
	TestTrue(TEXT("and the op row survives verbatim"), Out.Contains(TEXT("accessory_copy")));
	// 累積：第二次套用別的 key，前一次的那兩列要還在。
	TMap<FString, TSharedPtr<FJsonValue>> Again;
	Again.Add(TEXT("accessory.parts.5.noShake"), MakeShared<FJsonValueBoolean>(false));
	FString Twice;
	if (!SOKStudioPanel::MergeAppearanceEdits(Out, Again, Twice)) { AddError(TEXT("the second merge refused")); return false; }
	TArray<TSharedPtr<FJsonValue>> Rows2;
	FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Twice), Rows2);
	TestEqual(TEXT("applying twice accumulates, it does not cover"), Rows2.Num(), 4);
	TestTrue(TEXT("the first apply's new row is still there"), Twice.Contains(TEXT("addMove.2.0.0")));
	TestTrue(TEXT("and the op row still is"), Twice.Contains(TEXT("accessory_copy")));
	// 空的暫存集：那會寫出 `[]`，而消費者正是拒絕它的（OKSceneActor.cpp:284）⇒ 這一支不可以做得出那個值。
	FString Empty = TEXT("untouched");
	const TMap<FString, TSharedPtr<FJsonValue>> None;
	TestFalse(TEXT("an empty staged set is refused"), SOKStudioPanel::MergeAppearanceEdits(Existing, None, Empty));
	TestEqual(TEXT("and it did not write anything"), Empty, FString(TEXT("untouched")));
	// 既有的文字壞掉時：回 false，而且一個字都不動（呼叫端據此不碰 `AppearanceOps`）。
	FString Kept = TEXT("untouched");
	TestFalse(TEXT("a non-array existing value is refused"), SOKStudioPanel::MergeAppearanceEdits(TEXT("not an array"), Staged, Kept));
	TestEqual(TEXT("and that one is not written either"), Kept, FString(TEXT("untouched")));
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance edits merge rows=%d twice=%d valid=1"), Rows.Num(), Rows2.Num());
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceEditsStagedOnlyTest, "OpenKoikatsu.Studio.AppearanceEditsAreStagedOnly",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceEditsStagedOnlyTest::RunTest(const FString&)
{
	// 這一頁的兩條不變式，編譯器兩條都看不見：
	//  ① 四列（掛點／位移／顏色／停止擺動）都**暫存**，沒有一列直接寫 `AppearanceOps` —— 直接寫的那一列
	//     會在每拖一下滑桿時重建一次角色（套用 0.3 秒 ＋ 一次完整開卡），而它在畫面上只是「比較慢」。
	//  ② 件（`type`／`id`）不在這裡 —— 那是外觀挑選器，送進 `edits` 會被逐字拒絕（`找不到可編輯欄位`，
	//     2026-12-08 兩臂量過）⇒ 它會長成一句使用者看不懂的錯誤訊息，而下一個人會去找一個不存在的屬性。
	FString Why, Source;
	if (!OKReadSource(TEXT("Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h"), Source, Why)) { AddError(Why); return false; }
	const FString Code = OKStripComments(Source);
	// 剝註解要證明它真的剝掉了東西（一個把自己的解釋讀成它所禁止的東西的掃描，紅得和綠得一樣沒有價值）。
	TestTrue(TEXT("the source was read whole"), Source.Len() > 100000);
	TestTrue(TEXT("and stripping comments took something out"), Code.Len() < Source.Len() - 20000);
	const FString Rows = OKFunctionBody(Code, TEXT("void CharacterAccessoryEdits(FOKSceneObject* O)"));
	const FString Apply = OKFunctionBody(Code, TEXT("void ApplyStagedAccessoryEdits(FOKSceneObject& X)"));
	// 兩個本體都要是一個函式，不是檔案的其餘部分（2026-12-08：CRLF 讓 "\n}\n" 一個都不匹配，
	// 於是一個 300 字元的函式被讀成 145,465 字元而掃描是綠的）。量到的是 6,121 與 354，檔案 263,557。
	TestTrue(TEXT("the rows body is one function, not the rest of the file"), Rows.Len() > 3000 && Rows.Len() < Code.Len() / 20);
	TestTrue(TEXT("the apply body is one function too"), Apply.Len() > 150 && Apply.Len() < 2000);
	// 量到的數字（2026-12-08，剝註解之後）：四列各一次 `AccStaged.Add(`，而那一頁裡 `AppearanceOps`
	// 只出現在「清掉全部外觀編輯」那個按鈕的兩處。加了第五個暫存欄位、或讓某一列直接寫 `AppearanceOps`，
	// 這兩個數就對不上 —— 而那正是要有人回來看一眼的時候。
	TestEqual(TEXT("exactly four columns stage"), OKCount(Rows, TEXT("AccStaged.Add(")), 4);
	TestEqual(TEXT("and the rows touch AppearanceOps only in the clear button"), OKCount(Rows, TEXT("AppearanceOps")), 2);
	TestEqual(TEXT("one apply writes it, through the merge"), OKCount(Apply, TEXT("MergeAppearanceEdits")), 1);
	TestEqual(TEXT("and one rebuild per apply"), OKCount(Apply, TEXT("Changed()")), 1);
	// 件不在這裡：這一段裡沒有任何 type／id 的欄位名。`"id"` 帶引號，因為 `Id`（物件編號）到處都是。
	TestEqual(TEXT("no accessory type is staged"), OKCount(Rows, TEXT("type")), 0);
	TestEqual(TEXT("no accessory id is staged"), OKCount(Rows, TEXT("\"id\"")), 0);
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance edits staged rows=%d apply=%d code=%d valid=1"), Rows.Len(), Apply.Len(), Code.Len());
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceCardPathTest, "OpenKoikatsu.Studio.AppearanceCardPathIsResolved",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceCardPathTest::RunTest(const FString&)
{
	// 場景存的卡片路徑可以是相對專案的 ⇒ 不解析就送出去，請求在 Rust 那一側以
	// 「系統找不到指定的路徑。(os error 3)」失敗，而 FFI 那一支在 Err 時**不寫報告**
	// （ffi.rs:207 的 `?`；CLI 的 main 會寫一份 valid:false 的）⇒ 面板只拿得到一句話。
	// 2026-12-08 這一頁第一次按下去就是這樣，而兩道守門（純函數 ＋ 源碼掃描）全綠。
	const FString Relative = SOKStudioPanel::AppearanceCardPath(TEXT("Content/CharacterCards/CrowdAPNG/C001.png"));
	TestFalse(TEXT("a relative card path is resolved"), FPaths::IsRelative(Relative));
	TestTrue(TEXT("and it is resolved against the project"), Relative.EndsWith(TEXT("Content/CharacterCards/CrowdAPNG/C001.png")));
	// 正控：已經是絕對路徑的那一個原樣留著（照 OKSceneActor.cpp:240 的 CardPath）。
	const FString Absolute = TEXT("E:/OpenKoikatsu/Content/CharacterCards/CrowdAPNG/C001.png");
	TestEqual(TEXT("an absolute one is left alone"), SOKStudioPanel::AppearanceCardPath(Absolute), Absolute);
	// 而那一跳真的在請求的路上：這一段裡送出去的 card 欄位是解析過的那一個。
	FString Why, Source;
	if (!OKReadSource(TEXT("Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h"), Source, Why)) { AddError(Why); return false; }
	const FString Read = OKFunctionBody(OKStripComments(Source), TEXT("void ReadAccessoryRows(int32 Id, const FString& Card, int32 Outfit)"));
	TestTrue(TEXT("the read body is one function"), Read.Len() > 1500 && Read.Len() < Source.Len() / 20);
	TestEqual(TEXT("and the card it sends is the resolved one"), OKCount(Read, TEXT("AppearanceCardPath(Card)")), 1);
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance card path read=%d valid=1"), Read.Len());
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceReadSecondsTest, "OpenKoikatsu.Studio.AppearanceReadSecondsAreMeasured",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceReadSecondsTest::RunTest(const FString&)
{
	// 那一頁印的秒數要是量到的。報告裡的 `elapsed_seconds` 是 CLI 的 main 加的
	// （bin/ok-appearance.rs:28-29），`appearance::request` 自己不寫 ⇒ 走 FFI 這條路它不存在
	// ⇒ 讀它只會拿到 TryGetNumberField 留下的 0，而頁面會印出一個看起來是讀數的「0.0 秒」
	// （2026-12-08 真的印出來過）。這道門守的是「它不再讀那個欄位，而且自己量了」。
	FString Why, Source;
	if (!OKReadSource(TEXT("Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h"), Source, Why)) { AddError(Why); return false; }
	const FString Stripped = OKStripComments(Source);
	TestTrue(TEXT("stripping comments removed something"), Source.Len() - Stripped.Len() > 20000);
	const FString Read = OKFunctionBody(Stripped, TEXT("void ReadAccessoryRows(int32 Id, const FString& Card, int32 Outfit)"));
	TestTrue(TEXT("the read body is one function"), Read.Len() > 1500 && Read.Len() < Source.Len() / 20);
	TestEqual(TEXT("the report's elapsed_seconds is not read"), OKCount(Read, TEXT("elapsed_seconds")), 0);
	TestEqual(TEXT("the span is measured on both ends"), OKCount(Read, TEXT("FPlatformTime::Seconds()")), 2);
	// 量到的那個值要真的走到那一行字：算出來、帶過執行緒、印出來。
	TestTrue(TEXT("and the measured value reaches the note"), OKCount(Read, TEXT("Took")) >= 3);
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance seconds read=%d took=%d valid=1"),
		Read.Len(), OKCount(Read, TEXT("Took")));
	return true;
}

#endif
