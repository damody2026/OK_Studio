#include "KKRustExtract.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

// **三種「沒有材質」，不能用同一條規則處理。**（2026-12-17）
//
// 起因是 `cf_bot_succubus_n_base`：它的材質在原作資產裡就是 null 參照（`m_FileID:0, m_PathID:0`），
// 也就是**原作畫它也是空的**。這一輪把「材質配不到共用家族就丟件」改成「給一個替代材質」之後，
// 這一類部件會被畫出來 —— 一件原作畫不出東西的部件，我們拿別人的材質把它畫成了實心。
//
// **這裡不寫它對應畫面上的哪一塊。** 同一天我們一度把尼托克麗絲畫面上一塊黑板歸給這個部件，依據是
// log 裡那行「沒有共用材質家族」的警告，而**那行來自另一次開卡**（讀卡器在背景預備別的穿著狀態），
// 不是畫面上那一次。一行 log 和一個畫面同在一份檔案裡，不代表它們屬於同一件事。
//
// 而「沒有材質」在到 UE 之前長得一模一樣（`"material": null`），其實有三種來源，必須分開：
//   1 renderer 沒列任何材質          → 作者的意思，原作畫它也是空的 → **不畫**
//   2 列了一個，而那是 null 參照      → 同上 → **不畫**
//   3 列了真參照，我們解不到（缺 CAB）→ **我們**讀不到，不是作者的意思 → **仍要替代**
//   0 什麼都沒說                      → **不是「它有材質」** → 維持今天的行為（替代）
//
// 第 ③ 條（`0` 仍替代）是這三條裡最容易被「順手簡化」掉的：把 `0` 併進不畫看起來更乾淨，
// 而基礎庫在 2026-12-17 之前錄好的來源**全部**回 `0` ⇒ 併掉會讓一大批部件突然消失。
// 而那種錯**不會報錯，只會少畫東西** —— 看起來和「修好了」沒有分別。
//
// **反面測試就在這支裡面，不是一次做過就算的手動動作。**
//
// 一支「跑過就綠」的測試不證明它擋得住什麼 —— 它可能把每一種輸入都讀成通過。所以這裡把規則
// 當參數傳進同一張表：真正的 `OKPartLeftUndrawnForNoMaterial` 必須**整張表都符合**，而兩種
// 「看起來更乾淨」的錯寫法必須**各自至少錯一格**。兩者在同一次編譯、同一次執行裡一起驗，
// 所以沒有人能把產品規則改壞而測試還是綠的（改壞了，第一段就紅）。
//
// 兩種錯寫法是真的有人會寫的那兩種：
//   `Reason != 0`：把「我們解不到」(`3`) 和「無此部件」(`-1`) 也一起不畫 —— 一批 mod 件會消失。
//   `Reason != 3`：把「沒人說」(`0`) 也一起不畫 —— 基礎庫 2026-12-17 之前錄的來源**全部**回 `0`。
//
// 附帶一條這支測試自己踩過的坑（2026-12-17）：第一次跑它時 UE 回 **exit 0**，而實際是
// `No automation tests matched` / `0 tests performed` —— `-TestExit=Automation Test Queue Empty`
// 對一個從未進佇列的測試永遠成立。**判斷跑沒跑要看 log 裡的 `N tests performed`，不是結束碼。**
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKPartNoMaterialReasonTest,
	"OpenKoikatsu.Runtime.PartNoMaterial.ThreeKindsStayApart",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::ClientContext | EAutomationTestFlags::EngineFilter)
bool FOKPartNoMaterialReasonTest::RunTest(const FString&)
{
	struct FCase { int32 Reason; bool bUndrawn; const TCHAR* Why; };
	const FCase Cases[] = {
		{ 1, true,  TEXT("the renderer listed no material at all -- the original draws nothing either") },
		{ 2, true,  TEXT("it listed a null reference (0:0) -- cf_bot_succubus_n_base, the black slab") },
		{ 3, false, TEXT("a real reference we could not resolve -- ours to fail, so keep substituting") },
		{ 0, false, TEXT("nobody said: every answer recorded before 2026-12-17 comes back 0") },
		{ -1, false, TEXT("no such part: not a classification, so it must not decide anything") },
	};
	// 正面：真正的規則必須整張表都符合。
	for (const FCase& C : Cases)
	{
		const bool bGot = OKPartLeftUndrawnForNoMaterial(C.Reason);
		TestEqual(FString::Printf(TEXT("reason %d: %s"), C.Reason, C.Why), bGot, C.bUndrawn);
	}

	// 反面：兩種錯寫法必須**各自至少錯一格**。若有一種也「全對」，表示這張表分辨不出它們，
	// 那這支測試就擋不住把規則改成那樣 —— 所以這裡是對「表的分辨力」下的斷言，不是對規則下的。
	struct FWrongRule { const TCHAR* What; TFunction<bool(int32)> Rule; };
	const FWrongRule Wrong[] = {
		{ TEXT("Reason != 0 (would also stop drawing 3 and -1)"), [](int32 R) { return R != 0; } },
		{ TEXT("Reason != 3 (would also stop drawing 0, every answer recorded before 2026-12-17)"),
		  [](int32 R) { return R != 3; } },
	};
	for (const FWrongRule& W : Wrong)
	{
		int32 Mismatches = 0;
		for (const FCase& C : Cases) if (W.Rule(C.Reason) != C.bUndrawn) ++Mismatches;
		TestTrue(FString::Printf(TEXT("the table must catch a wrong rule: %s"), W.What), Mismatches > 0);
	}
	return true;
}

#endif
