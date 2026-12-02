#include "../OKHScene.h"
#include "Misc/AutomationTest.h"
#if WITH_DEV_AUTOMATION_TESTS

// Scan item C-3: in the three modes where she is doing it herself -- 自慰 (Info 3), 偷窺 (Info 4) and 女女 (Info 5) --
// the panel offered no way to end the scene, and peeping offered nothing at all. The symptom this holds:
//   * all three can end the scene once something has happened ("結束，事後溫存");
//   * peeping's row is not empty.
// 女女 is its own case because the two women set bGirlsPlayed, not bPlayed: reading bPlayed alone is exactly how the
// button went missing there.
//
// Negative test (run by hand, 2026-12-02): drop bGirlsPlayed from the or -> the 女女 case fails; make peeping's
// afterglow false -> the peeping case fails, and the message names which mode it was.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKHSceneSoloActionsTest,"OpenKoikatsu.Interaction.HSceneSoloActions",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKHSceneSoloActionsTest::RunTest(const FString&){
    struct FCase { int32 Info; const TCHAR* Mode; bool bPlayed; bool bGirls; };
    const FCase Cases[]={
        {3,TEXT("herself (自慰)"),true,false},
        {4,TEXT("him watching (偷窺)"),true,false},
        {5,TEXT("the two women (女女)"),false,true},
    };
    for(const FCase& C:Cases){
        const FOKHSoloActions Solo=OKHSceneSoloActions(C.Info,C.bPlayed,C.bGirls,false);
        TestTrue(FString::Printf(TEXT("%s can end the scene"),C.Mode),Solo.bAfterglow);
        TestTrue(FString::Printf(TEXT("%s offers at least one action"),C.Mode),Solo.bAfterglow||Solo.bLockHer);
    }
    // Peeping has no gauge to hold, so its one action is the ending: that is what makes its row not empty.
    const FOKHSoloActions Peeping=OKHSceneSoloActions(4,true,false,false);
    TestFalse(TEXT("Peeping holds no gauge"),Peeping.bLockHer);
    TestTrue(TEXT("Peeping's row is not empty"),Peeping.bAfterglow);

    // Nothing has happened yet, and the scene already in its afterglow: no button either way.
    TestFalse(TEXT("Nothing has happened yet"),OKHSceneSoloActions(3,false,false,false).bAfterglow);
    TestFalse(TEXT("Already in the afterglow"),OKHSceneSoloActions(3,true,true,true).bAfterglow);
    return !HasAnyErrors();
}
#endif
