#include "../OKHScene.h"
#include "Misc/AutomationTest.h"
#if WITH_DEV_AUTOMATION_TESTS

// Scan item C-2: 自慰, 偷窺 and 女女 kept saying "還沒開始動" at the top of the panel however far along they were --
// the words only ever looked at TouchArea / a kiss / an orgasm, all of which belong to his hands. The symptom this
// holds: once one of those three modes is running, the words are NOT the idle ones; and they are the words of the
// state that mode is really in.
//
// Negative test (run by hand, 2026-12-02): let peeping fall through to the idle words -> the 偷窺 case fails;
// drop the MLoop row -> the 自慰 case fails. Both messages name the mode.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKHSceneSoloStateWordsTest,"OpenKoikatsu.Interaction.HSceneSoloStateWords",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKHSceneSoloStateWordsTest::RunTest(const FString&){
    const TCHAR* Idle=TEXT("ui.hscene.state_idle");
    auto Words=[](int32 Info,const TCHAR* State){return FString(OKHSceneSoloStateWords(Info,State,false));};

    // The two chains, as TickSolo walks them.
    struct FStep { const TCHAR* State; const TCHAR* Id; };
    const FStep Chain[]={
        {TEXT("WLoop"),TEXT("ui.hscene.state_slow")},
        {TEXT("MLoop"),TEXT("ui.hscene.state_faster")},
        {TEXT("SLoop"),TEXT("ui.hscene.state_fast")},
        {TEXT("OLoop"),TEXT("ui.hscene.state_near")},
        {TEXT("Orgasm"),TEXT("ui.hscene.state_finishing")},
        {TEXT("Orgasm_A"),TEXT("ui.hscene.state_after")},
        {TEXT("Orgasm_B"),TEXT("ui.hscene.state_after")},
    };
    for(int32 Info:{3,5}){
        const TCHAR* Mode=Info==3?TEXT("herself (自慰)"):TEXT("the two women (女女)");
        for(const FStep& S:Chain){
            TestNotEqual(FString::Printf(TEXT("%s in %s no longer says it has not started"),Mode,S.State),Words(Info,S.State),FString(Idle));
            TestEqual(FString::Printf(TEXT("%s in %s says its own state"),Mode,S.State),Words(Info,S.State),FString(S.Id));
        }
    }
    for(const TCHAR* State:{TEXT("In"),TEXT("Loop"),TEXT("Out")}){
        TestNotEqual(FString::Printf(TEXT("him watching (偷窺) in %s no longer says it has not started"),State),Words(4,State),FString(Idle));
        TestEqual(FString::Printf(TEXT("him watching (偷窺) in %s says she is by herself"),State),Words(4,State),FString(TEXT("ui.hscene.state_alone")));
    }
    // Nothing loaded yet is still "it has not started", in every mode.
    for(int32 Info:{0,3,4,5})TestEqual(FString::Printf(TEXT("mode %d with no state yet"),Info),Words(Info,TEXT("")),FString(Idle));

    // His hands on her (Info 0) is untouched.
    TestEqual(TEXT("his hands: a kiss"),Words(0,TEXT("K_Loop")),FString(TEXT("ui.hscene.state_kiss")));
    TestEqual(TEXT("his hands: her climax playing out"),Words(0,TEXT("Orgasm_A")),FString(TEXT("ui.hscene.state_after")));
    TestEqual(TEXT("his hands: an orgasm is still the afterglow words it always was"),Words(0,TEXT("Orgasm")),FString(TEXT("ui.hscene.state_after")));
    TestEqual(TEXT("his hands somewhere on her"),FString(OKHSceneSoloStateWords(0,TEXT(""),true)),FString(TEXT("ui.hscene.state_caress")));
    return !HasAnyErrors();
}
#endif
