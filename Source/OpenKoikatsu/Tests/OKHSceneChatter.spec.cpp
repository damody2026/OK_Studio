#include "../OKHScene.h"
#include "Misc/AutomationTest.h"
#if WITH_DEV_AUTOMATION_TESTS

// Scan item C-1: during a transition the panel asked the rules when she next talks, the rules refused (her line needs
// the animator state, and a transition has none), and the refusing branch then pushed her idle clock forward -- every
// frame. So the window she waits out started over for the whole transition. Two things have to hold, and the second
// one is the one that bit:
//   * no state -> no question;
//   * no state -> the idle clock is left exactly where it was.
//
// Negative test (run by hand, 2026-12-02): return true for an empty state -> "A transition asks nothing" fails;
// write QuietSince inside the no-state branch -> "A transition leaves her idle clock alone" fails.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKHSceneChatterTest,"OpenKoikatsu.Interaction.HSceneChatter",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKHSceneChatterTest::RunTest(const FString&){
    const double Was=1234.5;
    double Quiet=Was;
    TestFalse(TEXT("A transition asks nothing"),OKHSceneMayAskWhenSheTalks(FString(),Quiet));
    TestEqual(TEXT("A transition leaves her idle clock alone"),Quiet,Was);

    Quiet=Was;
    TestTrue(TEXT("A settled state asks"),OKHSceneMayAskWhenSheTalks(TEXT("WLoop"),Quiet));
    TestEqual(TEXT("Asking does not move the clock either"),Quiet,Was);

    Quiet=Was;
    TestTrue(TEXT("A solo state asks"),OKHSceneMayAskWhenSheTalks(TEXT("Aibu_Touch"),Quiet));
    TestEqual(TEXT("A solo state leaves the clock alone too"),Quiet,Was);
    return !HasAnyErrors();
}
#endif
