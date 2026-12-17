#include "KKRuntimeMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

// **A resize must not read past the texture it is reading.** The packaged card reader died on 2026-12-17 with
// `Array index out of bounds: 280500 into an array of size 280500` on a Background Worker, inside the mip chain,
// opening `遐蝶C1 By_Makise`: 280500 is exactly 375*187*4, so the read was one whole row past a well-formed
// 375x187 mip -- the sampling range had said `End == SourceSide + 1`. It came from
// `CeilToInt(double(Index+1)*SourceSide/TargetSide)`, which is exactly `SourceSide` for the last output texel in
// strict IEEE; this module is built `/fp:fast` (`/Ox /Ob2 /Oi /Ot`), where a bit above that integer makes the
// ceiling one larger.
//
// Why this test and not the one next door: `MipsMatchTheReferenceResize` compares the fast halving path against
// the general area box, and for an odd size like 375x187 *both* runs take the general box -- change the box and
// both change together, so it stays green. (Checked, 2026-12-17: breaking the integer ceiling there still passed.)
// This one asserts the range itself, in the same build as the resize, so it fails on the defect rather than on a
// difference between two paths that share it.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKRuntimeMipSampleRangeStaysInsideTheSource,
    "OpenKoikatsu.RuntimeMaterial.MipSampleRangeStaysInsideTheSource",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FOKRuntimeMipSampleRangeStaysInsideTheSource::RunTest(const FString&)
{
    int32 Steps = 0, Texels = 0;
    // Every step a mip chain takes: the clamp down to the maximum side, then halving to 1x1. Both sides of the
    // crash's own chain (375x187 -> 187x93 -> ...) are in here, with the odd sizes either side of them.
    auto CheckStep = [this, &Steps, &Texels](int32 SourceSide, int32 TargetSide, const TCHAR* Axis)
    {
        int32 Covered = 0, Previous = 0;
        for (int32 Index = 0; Index < TargetSide; ++Index)
        {
            int32 Begin = -1, End = -1;
            OKRuntimeMipSampleRange(Index, SourceSide, TargetSide, Begin, End);
            const FString What = FString::Printf(TEXT("%s %d of %d from %d"), Axis, Index, TargetSide, SourceSide);
            // The one that matters: the last texel read is inside the source.
            TestTrue(*FString::Printf(TEXT("end within source, %s (end %d, source %d)"), *What, End, SourceSide), End <= SourceSide);
            TestTrue(*FString::Printf(TEXT("begin within source, %s (begin %d)"), *What, Begin), Begin >= 0 && Begin < SourceSide);
            TestTrue(*FString::Printf(TEXT("range not empty, %s"), *What), End > Begin);
            // And the box still covers the source: no texel skipped between one output texel and the next, so
            // a range that merely stayed in bounds by shrinking would not pass here.
            TestTrue(*FString::Printf(TEXT("no gap before, %s (begin %d, previous end %d)"), *What, Begin, Previous), Begin <= Previous);
            Covered = FMath::Max(Covered, End);
            Previous = End;
            ++Steps;
        }
        TestEqual(*FString::Printf(TEXT("%s covers all %d source texel(s) of a %d step"), Axis, SourceSide, TargetSide), Covered, SourceSide);
        Texels += Covered;
    };

    for (int32 Side = 1; Side <= 2048; ++Side)
    {
        for (const int32 Other : { Side, FMath::Max(1, Side / 2), FMath::Max(1, Side / 3), FMath::Max(1, (Side * 3) / 4) })
        {
            int32 W = Side, H = Other;
            const int32 MaxSide = 1024;
            int32 TW = W, TH = H;
            while (TW > MaxSide || TH > MaxSide) { TW = FMath::Max(1, TW / 2); TH = FMath::Max(1, TH / 2); }
            if (TW != W || TH != H) { CheckStep(W, TW, TEXT("x")); CheckStep(H, TH, TEXT("y")); W = TW; H = TH; }
            while (W > 1 || H > 1)
            {
                const int32 NW = FMath::Max(1, W / 2), NH = FMath::Max(1, H / 2);
                if (NW != W) CheckStep(W, NW, TEXT("x"));
                if (NH != H) CheckStep(H, NH, TEXT("y"));
                W = NW; H = NH;
            }
        }
    }
    TestTrue(TEXT("the sweep actually ran"), Steps > 100000);
    AddInfo(FString::Printf(TEXT("%d output texel range(s) checked over %d source texel(s)"), Steps, Texels));
    return true;
}

#endif
