#include "KKRuntimeSharedMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

// **A varying slot that its own program normalizes must carry a direction, never a literal 0.**
//
// `ForgeEyeWhiteLod` shipped with `v3=0` in its varyings while its program does
// `rsqrt(dot(v3.xyz,v3.xyz))*v3.xyz` and dots the result with `_WorldSpaceLightPos0` to look up `_RampG` --
// that family's only shading term. With a zero slot, `rsqrt(0)` is infinite, `inf*0` is NaN, the ramp is sampled
// at a NaN coordinate and every vertex lands on the shade end. On screen that was the whole eyebrow in the
// shadow colour where the original draws a thin band along its lower edge (B line, 2026-12-11: 21 of 21 painted
// pixels on c12 against the original's 3 of 20; and the source-end N·L model predicts 0% upper / 88.9% lower,
// which is the original's picture).
//
// This checks the class, not that one line: for every recipe, every slot the program normalizes must be
// assigned something that is not a constant. It is a cheap check over generated strings -- no parent asset, no
// RHI, no mesh -- and it is the check that would have caught the defect when the string was written.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKVaryingsNormalizedSlotsTest,"OpenKoikatsu.Runtime.Varyings.NormalizedSlots",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::ClientContext|EAutomationTestFlags::EngineFilter)
bool FOKVaryingsNormalizedSlotsTest::RunTest(const FString&)
{
    int32 Checked=0;
    for(const auto Recipe:OKRuntimeSharedMaterialRecipes())
    {
        const FString Varyings=OKRuntimeSharedMaterialVaryings(Recipe);
        const FString Program=OKRuntimeSharedMaterialProgram(Recipe);
        if(Varyings.IsEmpty()||Program.IsEmpty())continue;
        for(int32 Slot=1;Slot<=7;++Slot)
        {
            // The program's own tell that it treats this slot as a direction: it takes its length.
            const FString Normalizes=FString::Printf(TEXT("dot(v%d.xyz,v%d.xyz)"),Slot,Slot);
            if(!Program.Contains(Normalizes,ESearchCase::CaseSensitive))continue;
            const FString Assign=FString::Printf(TEXT("v%d="),Slot);
            int32 At=Varyings.Find(Assign,ESearchCase::CaseSensitive);
            if(!TestTrue(*FString::Printf(TEXT("recipe %d normalizes v%d, so its varyings must assign it"),
                int32(Recipe),Slot),At!=INDEX_NONE))continue;
            const FString Rest=Varyings.Mid(At+Assign.Len());
            const FString Value=Rest.Left(Rest.Find(TEXT(";"))==INDEX_NONE?Rest.Len():Rest.Find(TEXT(";")));
            ++Checked;
            // A constant has no direction. `0`, `float4(0,0,0,0)` and the like all fail; anything built from the
            // vertex's own normal/tangent/bitangent passes.
            const bool bDirection=Value.Contains(TEXT("wn"),ESearchCase::CaseSensitive)
                ||Value.Contains(TEXT("normalize("),ESearchCase::CaseSensitive)
                ||Value.Contains(TEXT("Normal"),ESearchCase::CaseSensitive);
            TestTrue(*FString::Printf(
                TEXT("recipe %d hands v%d a direction, not a constant (got \"%s\")"),int32(Recipe),Slot,*Value),
                bDirection);
        }
    }
    // If nothing was checked the test is vacuous, and a vacuous pass is the failure mode this guards against.
    TestTrue(TEXT("at least one normalized slot was checked"),Checked>0);
    return !HasAnyErrors();
}

#endif
