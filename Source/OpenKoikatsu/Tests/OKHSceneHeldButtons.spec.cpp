#include "../OKHScene.h"
#include "Blueprint/WidgetTree.h"
#include "Components/WrapBox.h"
#include "Misc/AutomationTest.h"
#if WITH_DEV_AUTOMATION_TESTS

// Scan item 7: after a climax the whole row of action buttons disappeared for the several seconds the finish chain
// plays. The early return that caused it is right (nobody should press "faster" mid-transition); what was wrong was
// showing nothing. This holds the replacement: during a transition the last settled set is STILL IN THE LIST, and
// every one of those buttons is disabled.
//
// Negative test (run by hand, 2026-12-02): empty the body of OKHSceneAddHeldStateButtons -> "the held set is still in
// the list" fails; drop the SetIsEnabled(false) -> "every held button is disabled" fails.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKHSceneHeldButtonsTest,"OpenKoikatsu.Interaction.HSceneHeldButtons",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKHSceneHeldButtonsTest::RunTest(const FString&){
    // When the state's own buttons may not be rebuilt.
    TestFalse(TEXT("A settled pose with a state rebuilds its own buttons"),OKHSceneHoldsStateButtons(INDEX_NONE,false,false,false));
    TestTrue(TEXT("A finish chain still playing holds them"),OKHSceneHoldsStateButtons(INDEX_NONE,true,false,false));
    TestTrue(TEXT("A pose still loading holds them"),OKHSceneHoldsStateButtons(3,false,false,false));
    TestTrue(TEXT("No state yet holds them"),OKHSceneHoldsStateButtons(INDEX_NONE,false,true,false));
    TestTrue(TEXT("The condom-in-mouth detour holds them"),OKHSceneHoldsStateButtons(INDEX_NONE,false,false,true));

    // What is on the panel while it holds: the same kinds, in order, disabled.
    UWidgetTree* Tree=NewObject<UWidgetTree>(GetTransientPackage());
    UWrapBox* Box=Tree->ConstructWidget<UWrapBox>();
    const TArray<TPair<int32,FString>> Kept={{11,TEXT("ui.hscene.act_faster")},{12,TEXT("ui.hscene.act_slower")},{13,TEXT("ui.hscene.act_stop")}};
    OKHSceneAddHeldStateButtons(Tree,Box,nullptr,Kept);
    TestEqual(TEXT("The held set is still in the list"),Box->GetChildrenCount(),Kept.Num());
    for(int32 I=0;I<Box->GetChildrenCount();++I){
        UOKHSceneButton* B=Cast<UOKHSceneButton>(Box->GetChildAt(I));
        if(!B){AddError(FString::Printf(TEXT("held child %d is not an H scene button"),I));continue;}
        TestEqual(TEXT("A held button keeps its kind"),B->Kind,Kept[I].Key);
        TestFalse(TEXT("Every held button is disabled"),B->GetIsEnabled());
    }
    return !HasAnyErrors();
}
#endif
