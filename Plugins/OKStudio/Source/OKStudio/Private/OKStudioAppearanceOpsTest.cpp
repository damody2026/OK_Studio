#include "Misc/AutomationTest.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "OKSceneDocument.h"
#include "SOKStudioPanel.h"
#include "OKSceneActor.h"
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
	// And every one is a Studio add for the son gate (a man added in Studio has no son, AddObjectMale.cs:133): an open
	// without the scope would give him the reader's answer, his son, and nothing else would notice (2026-12-16).
	TestEqual(TEXT("and every one of them closes the son gate"), OKCount(Code, TEXT("FSonGateStudioScope SonGate(true);")), Opens);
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
	// E2c-b: one character can need more than one pass (ok-extract refuses a change op beside edits), so the name
	// is a stem plus the pass number, and the one-pass case keeps the old name. The bound is still the two things
	// that make it a constant -- named by object id, old ones dropped before anything is written -- but the
	// constant moved: up to one file per pass, and the passes come from the edits the person made, not from how
	// many times she is rebuilt.
	TestTrue(TEXT("and the work card is named by object id"), Resolve.Contains(TEXT("%d-%s")) && Resolve.Contains(TEXT("ObjectId,")));
	TestTrue(TEXT("and each pass has its own file"), Resolve.Contains(TEXT("%s-%d.png")));
	TestTrue(TEXT("the passes are the groups"), Resolve.Contains(TEXT("AppearanceOpGroups(")));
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
	// 件**還是不走 `edits`**（送進去會被逐字拒絕，`找不到可編輯欄位`），而 E2c-b 之後它走的是一筆
	// `accessory_change` op ⇒ 這兩條守的東西沒有變，變的是怎麼寫：這一段讀素材時出現的 `"id"` 是 op 的
	// 欄位名，不是暫存的鍵。所以斷言的是**沒有一個暫存的鍵叫 type 或 id**，而件只從 `AccessoryChangeOp`
	// 出去（換上一件與脫下各一處），而那一筆也是暫存的：按「套用」才寫。
	TestEqual(TEXT("no accessory type is staged as a field"), OKCount(Rows, TEXT("TEXT(\"type\")")), 0);
	TestEqual(TEXT("no accessory id is staged as a field"), OKCount(Rows, TEXT("AccKey(Slot, TEXT(\"id\")")), 0);
	TestEqual(TEXT("the item leaves through the change op, once"), OKCount(Rows, TEXT("AccessoryChangeOp(Slot, AccPickCategory, AccPickItems[AccPickAt])")), 1);
	TestEqual(TEXT("and taking it off through the same one"), OKCount(Rows, TEXT("AccessoryChangeOp(Slot, AccPickCategory, nullptr)")), 1);
	TestEqual(TEXT("the change is staged too, not written"), OKCount(Apply, TEXT("MergeAccessoryChanges")), 1);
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

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearancePickableOtherTest, "OpenKoikatsu.Studio.AppearanceSourceDefaultIsPickable",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearancePickableOtherTest::RunTest(const FString&)
{
	// 來源下拉的預設值要**在清單裡**。失效模式是只 `Clamp`：預設 0 落在被排除掉的目的本身上
	// ⇒ 下拉顯示「槽 0」而清單從「槽 1」開始，第一次按「排進來」一定無效。
	// **這一條是實機按出來的**（§Q.2 ③）：守門與 automation 當時全綠，因為沒有一道在問那個預設值。
	TestEqual(TEXT("the default skips the destination"), SOKStudioPanel::PickableOther(0, 51, 0), 1);
	TestEqual(TEXT("and skips it from the other side too"), SOKStudioPanel::PickableOther(3, 7, 3), 0);
	TestEqual(TEXT("a value that is already pickable is kept"), SOKStudioPanel::PickableOther(2, 7, 3), 2);
	// 越界先夾回範圍（99 → 6），而 6 不是被排除的那一個 ⇒ 就用 6；跳過只在夾完**正好等於**它時才發生。
	TestEqual(TEXT("out of range is brought back in"), SOKStudioPanel::PickableOther(99, 7, 3), 6);
	TestEqual(TEXT("and when the clamp lands on the excluded one, it moves"), SOKStudioPanel::PickableOther(99, 7, 6), 0);
	TestEqual(TEXT("and a negative one too"), SOKStudioPanel::PickableOther(-5, 7, 3), 0);
	// 一套／一槽的卡：清單是空的，那兩列不畫，回的就是被排除的那一個（不假裝有別的可挑）。
	TestEqual(TEXT("nothing else to pick"), SOKStudioPanel::PickableOther(0, 1, 0), 0);
	TestEqual(TEXT("and none at all"), SOKStudioPanel::PickableOther(0, 0, 0), 0);
	// 而那個值真的是下拉用的：這一段裡沒有別的地方再算一次。
	FString Why, Source;
	if (!OKReadSource(TEXT("Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h"), Source, Why)) { AddError(Why); return false; }
	const FString Rows = OKFunctionBody(OKStripComments(Source), TEXT("void CharacterAccessoryEdits(FOKSceneObject* O)"));
	TestEqual(TEXT("both source defaults go through it"), OKCount(Rows, TEXT("PickableOther(")), 2);
	TestEqual(TEXT("and neither is clamped on its own any more"), OKCount(Rows, TEXT("AccMoveFrom = FMath::Clamp")), 0);
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance source default rows=%d uses=%d valid=1"), Rows.Len(), OKCount(Rows, TEXT("PickableOther(")));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceOutfitCountTest, "OpenKoikatsu.Studio.AppearanceOutfitCountIsTheCards",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceOutfitCountTest::RunTest(const FString&)
{
	// 「從第幾套複製」那一列要用**卡片自己的套數**。失效模式是寫死一個 7（原作的固定套數）：那在七套的卡上
	// 看起來完全正常，而我們的卡沒有上限（`coordinate_ops`：`coordinate_count = arr.len()`）⇒ 八套的卡
	// 第八套永遠列不出來，七套以下的卡列出不存在的套。這道門守的是「那個數字是讀來的，而且是從報告讀的」。
	FString Why, Source;
	if (!OKReadSource(TEXT("Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h"), Source, Why)) { AddError(Why); return false; }
	const FString Stripped = OKStripComments(Source);
	const FString Read = OKFunctionBody(Stripped, TEXT("void ReadAccessoryRows(int32 Id, const FString& Card, int32 Outfit)"));
	TestTrue(TEXT("the read body is one function"), Read.Len() > 1500 && Read.Len() < Source.Len() / 20);
	TestEqual(TEXT("the outfit count comes from the report"), OKCount(Read, TEXT("TEXT(\"outfits\")")), 1);
	// 两处：成员的初值（一套）与这一次读。多出第三处就是有人在别的地方猜这个数。
	TestEqual(TEXT("the report is the only thing that sets it"), OKCount(Stripped, TEXT("AccOutfits = Data->TryGetNumberField")), 1);
	TestEqual(TEXT("and nothing else assigns it but the member initialiser"), OKCount(Stripped, TEXT("AccOutfits =")), 2);
	// 而那個數字真的走到那一列：下拉的上限是它，不是常數。
	const FString Rows = OKFunctionBody(Stripped, TEXT("void CharacterAccessoryEdits(FOKSceneObject* O)"));
	TestTrue(TEXT("the rows body is one function"), Rows.Len() > 3000);
	TestEqual(TEXT("the outfit combo counts to AccOutfits"), OKCount(Rows, TEXT("I < AccOutfits")), 1);
	TestEqual(TEXT("and the staged copy/transfer set is cleared wherever the change set is"),
		OKCount(Stripped, TEXT("AccChangeStaged.Reset()")), OKCount(Stripped, TEXT("AccMoveStaged.Reset()")));
	// 一槽只排一件事：排複製的那兩個按鈕都在 `bChangeHere` 的否定下面。
	TestEqual(TEXT("a slot that already has a staged change is not offered a copy"), OKCount(Rows, TEXT("!bChangeHere")), 2);
	// **這一條是畫面上抓到的**（2026-12-11，§Q 的實機那一趟）：三個暫存集，而「套用」的早退只問了兩個
	// ⇒ 只排了複製時按套用**什麼都不會發生**，而那時這一檔的另外兩道門全是綠的（它們考的是純函數與
	// 原始碼計數，不是那一條 return）。所以這裡數的是「早退問到幾個暫存集」。
	const FString Apply = OKFunctionBody(Stripped, TEXT("void ApplyStagedAccessoryEdits(FOKSceneObject& X)"));
	TestTrue(TEXT("the apply body is one function"), Apply.Len() > 400 && Apply.Len() < 3000);
	TestEqual(TEXT("the early return asks about every staged set"), OKCount(Apply, TEXT(".IsEmpty()) return;")), 1);
	TestEqual(TEXT("and the copy/transfer set is one of them"), OKCount(Apply, TEXT("AccMoveStaged.IsEmpty()")), 2);
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance outfits rows=%d resets=%d valid=1"),
		Rows.Len(), OKCount(Stripped, TEXT("AccMoveStaged.Reset()")));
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

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceMovesMergeTest, "OpenKoikatsu.Studio.AppearanceMovesMerge",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceMovesMergeTest::RunTest(const FString&)
{
	// 複製／轉移（§Q）併進 `AppearanceOps` 的那一支。兩種 op 寫的是同一個東西 —— 目的那一槽 —— 所以
	// 它們共用一個暫存集，而「目的槽」在兩種 op 裡是不同的欄位（`to` 與 `slots[0]`）。失效模式：
	// ①同一槽留下兩筆（哪一筆贏看順序）②只認得其中一種 op，另一種的舊紀錄留著
	// ③把逐欄 edits、換件或別槽的複製一起丟掉 ④既有文字不是陣列時照樣寫出去。
	const FString Existing = TEXT("[{\"key\":\"accessory.parts.3.addMove.2.0.0\",\"value\":1.5},")
		TEXT("{\"op\":\"accessory_change\",\"slot\":9,\"category\":121,\"id\":22,\"name\":\"Ribbon\"},")
		TEXT("{\"op\":\"accessory_transfer\",\"from\":1,\"to\":3},")
		TEXT("{\"op\":\"accessory_copy\",\"from_outfit\":0,\"slots\":[4]},")
		TEXT("{\"op\":\"accessory_copy\",\"from_outfit\":2,\"slots\":[8]}]");
	TMap<int32, TSharedPtr<FJsonObject>> Staged;
	Staged.Add(3, SOKStudioPanel::AccessoryCopyOp(5, 3));        // 覆蓋一筆舊的 transfer：目的槽同一個
	Staged.Add(4, SOKStudioPanel::AccessoryTransferOp(6, 4));    // 覆蓋一筆舊的 copy：另一種 op，同一個目的槽
	FString Out;
	if (!SOKStudioPanel::MergeAccessoryMoves(Existing, Staged, Out)) { AddError(TEXT("the merge refused a good input")); return false; }
	TArray<TSharedPtr<FJsonValue>> Rows;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Out), Rows)) { AddError(TEXT("the merge did not write a JSON array: ") + Out.Left(200)); return false; }
	auto Destination = [](const TSharedPtr<FJsonObject>& O) -> int32
	{
		FString Name;
		double To = 0;
		if (!O.IsValid() || !O->TryGetStringField(TEXT("op"), Name)) return -1;
		if (Name == TEXT("accessory_transfer")) return O->TryGetNumberField(TEXT("to"), To) ? int32(To) : -1;
		if (Name != TEXT("accessory_copy")) return -1;
		const TArray<TSharedPtr<FJsonValue>>* Slots = nullptr;
		return O->TryGetArrayField(TEXT("slots"), Slots) && Slots && Slots->Num() > 0 ? int32((*Slots)[0]->AsNumber()) : -1;
	};
	auto MovesTo = [&Rows, &Destination](int32 Slot)
	{
		TArray<TSharedPtr<FJsonObject>> Found;
		for (const TSharedPtr<FJsonValue>& V : Rows)
		{
			const TSharedPtr<FJsonObject>* O = nullptr;
			if (V.IsValid() && V->TryGetObject(O) && O && Destination(*O) == Slot) Found.Add(*O);
		}
		return Found;
	};
	TestEqual(TEXT("five rows: the edit, the change, the other outfit's copy, and the two staged moves"), Rows.Num(), 5);
	TestEqual(TEXT("slot 3 is written once, not twice"), MovesTo(3).Num(), 1);
	TestEqual(TEXT("slot 4 is written once, not twice"), MovesTo(4).Num(), 1);
	TestEqual(TEXT("another slot's copy is kept"), MovesTo(8).Num(), 1);
	if (MovesTo(3).Num() == 1)
	{
		FString Name;
		double FromOutfit = 0;
		MovesTo(3)[0]->TryGetStringField(TEXT("op"), Name);
		TestEqual(TEXT("slot 3's surviving row is the staged copy, not the old transfer"), Name, FString(TEXT("accessory_copy")));
		TestTrue(TEXT("and it names the staged source outfit"), MovesTo(3)[0]->TryGetNumberField(TEXT("from_outfit"), FromOutfit) && int32(FromOutfit) == 5);
	}
	if (MovesTo(4).Num() == 1)
	{
		FString Name;
		MovesTo(4)[0]->TryGetStringField(TEXT("op"), Name);
		TestEqual(TEXT("slot 4's surviving row is the staged transfer, not the old copy"), Name, FString(TEXT("accessory_transfer")));
	}
	// The rows that are nobody's destination must all still be there.
	int32 Edits = 0, Changes = 0;
	for (const TSharedPtr<FJsonValue>& V : Rows)
	{
		const TSharedPtr<FJsonObject>* O = nullptr;
		if (!(V.IsValid() && V->TryGetObject(O) && O)) continue;
		FString Key, Name;
		if ((*O)->TryGetStringField(TEXT("key"), Key)) ++Edits;
		if ((*O)->TryGetStringField(TEXT("op"), Name) && Name == TEXT("accessory_change")) ++Changes;
	}
	TestEqual(TEXT("the per-field edit is kept"), Edits, 1);
	TestEqual(TEXT("and so is the staged change for another slot"), Changes, 1);
	// Empty staging writes nothing (an empty array is what the consumer refuses), and a non-array is not touched.
	FString Untouched;
	TMap<int32, TSharedPtr<FJsonObject>> Nothing;
	TestFalse(TEXT("an empty staging set does not write"), SOKStudioPanel::MergeAccessoryMoves(Existing, Nothing, Untouched));
	TestFalse(TEXT("a non-array is refused"), SOKStudioPanel::MergeAccessoryMoves(TEXT("{\"not\":\"an array\"}"), Staged, Untouched));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceChangesMergeTest, "OpenKoikatsu.Studio.AppearanceChangesMerge",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceChangesMergeTest::RunTest(const FString&)
{
	// 換件（E2c-b）併進 `AppearanceOps` 的那一支。失效模式四個，而每一個在「換一次件」上都正常：
	// ①同一槽留下兩筆（舊的那一筆可能贏，使用者看到的是上一件）②把別槽的換件一起丟掉
	// ③把逐欄 edits 或別的 op 丟掉（E2a 調好的位移就不見了）④既有文字不是陣列時照樣寫出去。
	const FString Existing = TEXT("[{\"key\":\"accessory.parts.3.addMove.2.0.0\",\"value\":1.5},")
		TEXT("{\"op\":\"accessory_change\",\"slot\":3,\"category\":122,\"id\":11,\"name\":\"Old Hat\"},")
		TEXT("{\"op\":\"accessory_change\",\"slot\":7,\"category\":121,\"id\":22,\"name\":\"Ribbon\"},")
		TEXT("{\"op\":\"accessory_copy\",\"from_outfit\":0,\"slots\":[1]}]");
	TMap<int32, TSharedPtr<FJsonObject>> Staged;
	Staged.Add(3, SOKStudioPanel::AccessoryChangeOp(3, 122, nullptr));
	FString Out;
	if (!SOKStudioPanel::MergeAccessoryChanges(Existing, Staged, Out)) { AddError(TEXT("the merge refused a good input")); return false; }
	TArray<TSharedPtr<FJsonValue>> Rows;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Out), Rows)) { AddError(TEXT("the merge did not write a JSON array: ") + Out.Left(200)); return false; }
	auto Changes = [&Rows](int32 Slot)
	{
		TArray<TSharedPtr<FJsonObject>> Found;
		for (const TSharedPtr<FJsonValue>& V : Rows)
		{
			const TSharedPtr<FJsonObject>* O = nullptr;
			FString Name;
			double At = 0;
			if (V.IsValid() && V->TryGetObject(O) && O && (*O)->TryGetStringField(TEXT("op"), Name) && Name == TEXT("accessory_change")
				&& (*O)->TryGetNumberField(TEXT("slot"), At) && int32(At) == Slot) Found.Add(*O);
		}
		return Found;
	};
	TestEqual(TEXT("four rows: the edit, the other slot, the copy op, and the one change"), Rows.Num(), 4);
	TestEqual(TEXT("slot 3 is named once, not twice"), Changes(3).Num(), 1);
	TestEqual(TEXT("another slot's change is kept"), Changes(7).Num(), 1);
	TestTrue(TEXT("the plain edit survives"), Out.Contains(TEXT("addMove.2.0.0")));
	TestTrue(TEXT("and so does another kind of op"), Out.Contains(TEXT("accessory_copy")));
	TestFalse(TEXT("the replaced change is gone"), Out.Contains(TEXT("Old Hat")));
	// 脫下那一筆要帶著分類（target key 是 `accessory<槽>_<分類>`），而 `id` 要是 null，不是 0。
	const TArray<TSharedPtr<FJsonObject>> Off = Changes(3);
	if (Off.Num() == 1)
	{
		double Category = 0;
		TestTrue(TEXT("a take-off still carries its category"), Off[0]->TryGetNumberField(TEXT("category"), Category) && int32(Category) == 122);
		const TSharedPtr<FJsonValue> Id = Off[0]->Values.FindRef(TEXT("id"));
		TestTrue(TEXT("and its id is null, not zero"), Id.IsValid() && Id->Type == EJson::Null);
	}
	// 換上一件：六個欄位一個不多一個不少（`accessory_ops::changes` 讀的那幾個）。
	const TSharedRef<FJsonObject> Item = MakeShared<FJsonObject>();
	Item->SetStringField(TEXT("key"), TEXT("mod:test.mod:122:77"));
	Item->SetNumberField(TEXT("id"), 77);
	Item->SetStringField(TEXT("name"), TEXT("Test Hat"));
	Item->SetStringField(TEXT("guid"), TEXT("test.mod"));
	Item->SetStringField(TEXT("parent"), TEXT("a_n_headtop"));
	Item->SetBoolField(TEXT("hide_hair"), true);
	const TSharedPtr<FJsonObject> On = SOKStudioPanel::AccessoryChangeOp(5, 122, Item);
	TArray<FString> Fields;
	for (const TPair<FString, TSharedPtr<FJsonValue>>& Pair : On->Values) Fields.Add(Pair.Key);
	Fields.Sort();
	TestEqual(TEXT("the op carries exactly what patch needs"), FString::Join(Fields, TEXT(",")),
		FString(TEXT("category,guid,hide_hair,id,name,op,parent,slot")));
	// 累積：第二次只送別槽，前一次那一筆要還在。
	TMap<int32, TSharedPtr<FJsonObject>> Again;
	Again.Add(5, On);
	FString Twice;
	if (!SOKStudioPanel::MergeAccessoryChanges(Out, Again, Twice)) { AddError(TEXT("the second merge refused")); return false; }
	TArray<TSharedPtr<FJsonValue>> Rows2;
	FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Twice), Rows2);
	TestEqual(TEXT("applying twice accumulates, it does not cover"), Rows2.Num(), 5);
	// 不用字串比對找那一筆：預設的 writer 是有空白的（`"slot": 3`），而那會讓這一條在程式沒壞時就紅
	// （2026-12-10 真的紅過一次，而紅的是這一條自己）⇒ 解析完再數。
	int32 StillThere = 0;
	for (const TSharedPtr<FJsonValue>& V : Rows2)
	{
		const TSharedPtr<FJsonObject>* O = nullptr;
		FString Name;
		double At = 0;
		if (V.IsValid() && V->TryGetObject(O) && O && (*O)->TryGetStringField(TEXT("op"), Name) && Name == TEXT("accessory_change")
			&& (*O)->TryGetNumberField(TEXT("slot"), At) && int32(At) == 3) ++StillThere;
	}
	TestEqual(TEXT("the first apply's change is still there, once"), StillThere, 1);
	// 空的暫存集：那會寫出 `[]`，而消費者正是拒絕它的（OKSceneActor.cpp 的 AppearanceOpGroups）。
	FString Empty = TEXT("untouched");
	const TMap<int32, TSharedPtr<FJsonObject>> None;
	TestFalse(TEXT("an empty staged set is refused"), SOKStudioPanel::MergeAccessoryChanges(Existing, None, Empty));
	TestEqual(TEXT("and it did not write anything"), Empty, FString(TEXT("untouched")));
	FString Kept = TEXT("untouched");
	TestFalse(TEXT("a non-array existing value is refused"), SOKStudioPanel::MergeAccessoryChanges(TEXT("not an array"), Staged, Kept));
	TestEqual(TEXT("and that one is not written either"), Kept, FString(TEXT("untouched")));
	UE_LOG(LogTemp, Display, TEXT("OK studio accessory changes merge rows=%d twice=%d fields=%s valid=1"),
		Rows.Num(), Rows2.Num(), *FString::Join(Fields, TEXT(",")));
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceOpGroupsTest, "OpenKoikatsu.Studio.AppearanceOpsAreCutIntoRequests",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceOpGroupsTest::RunTest(const FString&)
{
	// ok-extract **拒絕**把換件（`accessory_change`）或複製／轉移和別的東西放在同一個請求裡
	// （「換飾品要單獨送出」／「飾品複製／轉移要單獨送出」）⇒ 一個角色只要同時有「挑了件」與「調了位移」，
	// 一趟就開不起來，而畫面上看到的是她整個不出現。這道門守的是那個切法：順序不變、換件與複製各自一趟、
	// 一般 op 與 edits 同一趟、每組不超過 64 筆。
	auto Of = [this](const FString& Json, int32 Expected, const FString& What)
	{
		TArray<AOKSceneActor::FAppearanceGroup> Groups;
		FString Error;
		if (!AOKSceneActor::AppearanceOpGroups(Json, Groups, Error)) { AddError(What + TEXT(" was refused: ") + Error); return TArray<AOKSceneActor::FAppearanceGroup>(); }
		TestEqual(What, Groups.Num(), Expected);
		return Groups;
	};
	// 一筆逐欄 edit：一趟，和這個欄位還不存在之前一樣。
	const TArray<AOKSceneActor::FAppearanceGroup> One = Of(TEXT("[{\"key\":\"accessory.parts.0.parentKey\",\"value\":\"a_n_head\"}]"), 1, TEXT("one edit is one request"));
	if (One.Num() == 1) { TestEqual(TEXT("and it is an edit, not an op"), One[0].Edits.Num(), 1); TestEqual(TEXT("with no ops"), One[0].Ops.Num(), 0); }
	// 挑了件 ＋ 調了位移：兩趟，順序照寫下來的順序。
	const FString Mixed = TEXT("[{\"op\":\"accessory_change\",\"slot\":3,\"category\":122,\"id\":77},")
		TEXT("{\"key\":\"accessory.parts.3.addMove.2.0.0\",\"value\":1.5},")
		TEXT("{\"op\":\"hair_color\",\"key\":\"x\"}]");
	const TArray<AOKSceneActor::FAppearanceGroup> Two = Of(Mixed, 2, TEXT("a change and an edit are two requests"));
	if (Two.Num() == 2)
	{
		TestEqual(TEXT("the change goes alone"), Two[0].Ops.Num(), 1);
		TestEqual(TEXT("with no edit beside it"), Two[0].Edits.Num(), 0);
		// 一般 op 和 edits 本來就是同一趟（ok-extract 把 op 展開成它寫的欄位，而暫存的欄位贏）。
		TestEqual(TEXT("the plain op and the edit share the second"), Two[1].Ops.Num(), 1);
		TestEqual(TEXT("and the edit is in it"), Two[1].Edits.Num(), 1);
	}
	// 複製／轉移也是自己一趟，而它和換件不可以併在一起（那邊兩個分支互斥）。
	const FString Three = TEXT("[{\"op\":\"accessory_change\",\"slot\":1,\"category\":121,\"id\":5},")
		TEXT("{\"op\":\"accessory_copy\",\"from_outfit\":0,\"slots\":[1]},")
		TEXT("{\"op\":\"accessory_change\",\"slot\":2,\"category\":121,\"id\":6}]");
	const TArray<AOKSceneActor::FAppearanceGroup> Split = Of(Three, 3, TEXT("a copy between two changes splits into three"));
	if (Split.Num() == 3) TestEqual(TEXT("and each carries one op"), Split[0].Ops.Num() + Split[1].Ops.Num() + Split[2].Ops.Num(), 3);
	// 連著的換件可以同一趟（`changes` 收一個清單），但 64 是那邊的上限 ⇒ 65 筆要切成兩趟。
	FString Many = TEXT("[");
	for (int32 I = 0; I < 65; ++I) Many += FString::Printf(TEXT("%s{\"op\":\"accessory_change\",\"slot\":%d,\"category\":121,\"id\":%d}"), I ? TEXT(",") : TEXT(""), I, I + 1);
	Many += TEXT("]");
	const TArray<AOKSceneActor::FAppearanceGroup> Capped = Of(Many, 2, TEXT("65 changes are two requests, not one refusal"));
	if (Capped.Num() == 2) { TestEqual(TEXT("64 in the first"), Capped[0].Ops.Num(), 64); TestEqual(TEXT("and one in the second"), Capped[1].Ops.Num(), 1); }
	// 壞輸入：不是陣列、空陣列、元素不是物件 ⇒ 回 false 並說原因（呼叫端據此不開這個角色，而不是開錯的那一張）。
	TArray<AOKSceneActor::FAppearanceGroup> Groups;
	FString Error;
	TestFalse(TEXT("a non-array is refused"), AOKSceneActor::AppearanceOpGroups(TEXT("not an array"), Groups, Error));
	TestTrue(TEXT("and it says so"), Error.Contains(TEXT("not a JSON array")));
	TestFalse(TEXT("an empty array is refused"), AOKSceneActor::AppearanceOpGroups(TEXT("[]"), Groups, Error));
	TestFalse(TEXT("an element that is not an object is refused"), AOKSceneActor::AppearanceOpGroups(TEXT("[1]"), Groups, Error));
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance op groups one=%d two=%d three=%d capped=%d valid=1"),
		One.Num(), Two.Num(), Split.Num(), Capped.Num());
	return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKAppearanceRequestEncodingTest, "OpenKoikatsu.Studio.AppearanceRequestsAreUtf8",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKAppearanceRequestEncodingTest::RunTest(const FString&)
{
	// 2026-12-11，在 Studio 里真的换了一件饰品才看见的：`SaveStringToFile` **按内容自己挑编码**，
	// 而一笔带日文名字的换件（「大きなリボン」）写出去就是 UTF-16 ⇒ ok-extract 那边
	// `expected value at line 1 column 1`，角色整个不出现。在这之前每一个请求刚好都是纯 ASCII，
	// 所以三道纯函数守门、七条反面臂全绿 —— **这个失效模式按构造不在它们守的范围里**。
	// 这道门数的是：这两个档里每一个 `SaveStringToFile` 都带 `ForceUTF8WithoutBOM`。
	const TCHAR* Files[] = { TEXT("Plugins/OKStudio/Source/OKStudio/Private/OKSceneActor.cpp"),
		TEXT("Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h") };
	int32 Writes = 0;
	for (const TCHAR* Relative : Files)
	{
		FString Source, Why;
		if (!OKReadSource(Relative, Source, Why)) { AddError(Why + TEXT("; this scan's silence would mean nothing")); return false; }
		const FString Code = OKStripComments(Source);
		TestTrue(FString::Printf(TEXT("%s was read whole"), Relative), Source.Len() > 50000);
		TestTrue(FString::Printf(TEXT("%s: stripping comments removed something"), Relative), Code.Len() < Source.Len() - 1000);
		const int32 Saves = OKCount(Code, TEXT("SaveStringToFile("));
		const int32 Utf8 = OKCount(Code, TEXT("ForceUTF8WithoutBOM"));
		TestTrue(FString::Printf(TEXT("%s writes at least one request"), Relative), Saves > 0);
		TestEqual(FString::Printf(TEXT("%s: every write names the encoding (%d writes)"), Relative, Saves), Utf8, Saves);
		Writes += Saves;
	}
	UE_LOG(LogTemp, Display, TEXT("OK studio appearance request writes=%d utf8=%d valid=1"), Writes, Writes);
	return true;
}

#endif
