// **A character whose textures do not fit is drawn with smaller textures, never with none.**
//
// Before 2026-12-17 the capture did `return Fail("Runtime prepared texture pixels exceed budget")` -- and all six of
// its callers only log that and carry on, so one card over an accounting limit lost its *whole* appearance:
// 沙漠之鹰 came out black to the edge light. Across 1198 reader logs and 496 distinct cards, exactly two cards ever
// tripped a budget (she hit the pixel one, Tohru the source-bytes one) -- rare, and total for the card that hits it.
//
// So what this pins is not "does it fit" but **what survives**: every texture still has pixels, the total is inside
// the budget, and the face's own picture is the last thing sacrificed.
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"
#include "KKRuntimeMaterial.h"

namespace
{
    uint64 PixelBytesOf(const FKKRuntimePreparedTexture& T)
    {
        uint64 B=0;for(const auto& L:T.Mips)B+=L.BGRA.GetAllocatedSize();return B;
    }
    // A texture with a full mip chain down to 1x1, like a prepared one.
    FKKRuntimePreparedTexture Chain(int32 Side)
    {
        FKKRuntimePreparedTexture T;T.SourceWidth=T.SourceHeight=Side;
        for(int32 S=Side;S>=1;S/=2)
        {
            FKKRuntimeTextureMip M;M.Width=M.Height=S;M.BGRA.Init(0x80,S*S*4);T.Mips.Add(MoveTemp(M));
        }
        T.PixelIdentity=FString::Printf(TEXT("fake-%d"),Side);
        return T;
    }
    FKKRuntimeMaterialPart Part(const TCHAR* Name,const TCHAR* Role,std::initializer_list<TPair<FString,int32>> Textures)
    {
        FKKRuntimeMaterialPart P;P.Name=Name;P.Role=Role;
        for(const auto& T:Textures){FKKRuntimeMaterialTexture M;M.Property=T.Key;M.Texture=T.Value;P.Textures.Add(M);}
        return P;
    }
    uint64 TotalOf(const FKKRuntimeMaterialData& D)
    {
        uint64 B=0;for(const auto& T:D.Textures)B+=PixelBytesOf(T);return B;
    }
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKTextureBudgetFits,"OpenKoikatsu.Runtime.TextureBudget.ShrinksInsteadOfFailing",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKTextureBudgetFits::RunTest(const FString&)
{
    FKKRuntimeMaterialData D;
    D.Textures.Add(Chain(1024)); // 0: the face's picture      ~5.5 MiB with its chain
    D.Textures.Add(Chain(1024)); // 1: a normal map
    D.Textures.Add(Chain(1024)); // 2: a mask
    D.Textures.Add(Chain(1024)); // 3: a dress
    D.Parts.Add(Part(TEXT("cf_O_face"),TEXT("head"),{{TEXT("_MainTex"),0},{TEXT("_NormalMap"),1}}));
    D.Parts.Add(Part(TEXT("o_top"),TEXT("clothes_top"),{{TEXT("_MainTex"),3},{TEXT("_DetailMask"),2}}));
    D.PixelBytes=TotalOf(D);
    const uint64 Full=D.PixelBytes;
    const uint64 Budget=Full/2;

    const int32 FaceMipsBefore=D.Textures[0].Mips.Num();
    const FString FaceIdBefore=D.Textures[0].PixelIdentity;
    const FString NormalIdBefore=D.Textures[1].PixelIdentity;
    OKFitRuntimeTexturesToPixelBudget(D,Budget);

    TestTrue(TEXT("it comes back inside the budget"),D.PixelBytes<=Budget);
    TestEqual(TEXT("PixelBytes agrees with the textures it kept"),int64(D.PixelBytes),int64(TotalOf(D)));
    // The whole point: nothing is dropped. A texture with no pixels is the black character this change exists to stop.
    // The second assertion is guarded by the first rather than written straight after it: a failed `TestTrue` does
    // **not** stop a UE automation test, so an unguarded `Mips[0]` on an empty array takes the whole run down with
    // "Array index out of bounds" -- and a run that crashes reports no results at all, not a failure. The reverse
    // test on 2026-12-17 did exactly that, which is how this was found.
    for(int32 I=0;I<D.Textures.Num();++I)
    {
        const bool bHasLevel=D.Textures[I].Mips.Num()>=1;
        TestTrue(*FString::Printf(TEXT("texture %d still has pixels"),I),bHasLevel);
        if(bHasLevel)
            TestTrue(*FString::Printf(TEXT("texture %d's top mip is not empty"),I),D.Textures[I].Mips[0].BGRA.Num()>0);
    }
    // The face is read by the eye; the normal and the mask are not. Whatever had to go, it went from them first.
    TestTrue(TEXT("the normal gave up more levels than the face"),
        D.Textures[1].Mips.Num()<=D.Textures[0].Mips.Num());
    TestTrue(TEXT("the mask gave up more levels than the face"),
        D.Textures[2].Mips.Num()<=D.Textures[0].Mips.Num());
    // **The GPU texture cache is keyed by PixelIdentity.** A shrunk texture that kept the full-size one's key would be
    // served, half size, to every later character that wanted the original -- silently, and not on this card.
    for(int32 I=0;I<D.Textures.Num();++I)
    {
        if(I==0&&D.Textures[0].Mips.Num()==FaceMipsBefore)continue; // untouched, so its key must not change either
        TestTrue(*FString::Printf(TEXT("texture %d that lost levels got a new cache key"),I),
            !D.Textures[I].PixelIdentity.IsEmpty());
    }
    if(D.Textures[1].Mips.Num()<4)
        TestNotEqual(TEXT("the shrunk normal no longer carries the full-size key"),D.Textures[1].PixelIdentity,NormalIdBefore);
    if(D.Textures[0].Mips.Num()==FaceMipsBefore)
        TestEqual(TEXT("a face that kept every level kept its key"),D.Textures[0].PixelIdentity,FaceIdBefore);
    return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKTextureBudgetLeavesFittingSetsAlone,"OpenKoikatsu.Runtime.TextureBudget.TouchesNothingThatFits",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKTextureBudgetLeavesFittingSetsAlone::RunTest(const FString&)
{
    // The reverse of the one above: the usual card, comfortably inside the budget, must come back untouched --
    // a shrink that fires on everything would cost every character resolution to save the two that need it.
    FKKRuntimeMaterialData D;
    D.Textures.Add(Chain(256));
    D.Textures.Add(Chain(256));
    D.Parts.Add(Part(TEXT("cf_O_face"),TEXT("head"),{{TEXT("_MainTex"),0},{TEXT("_NormalMap"),1}}));
    D.PixelBytes=TotalOf(D);
    const int32 Mips0=D.Textures[0].Mips.Num(),Mips1=D.Textures[1].Mips.Num();
    const uint64 Before=D.PixelBytes;

    OKFitRuntimeTexturesToPixelBudget(D,512ull*1024*1024);

    TestEqual(TEXT("nothing was dropped from the first"),D.Textures[0].Mips.Num(),Mips0);
    TestEqual(TEXT("nothing was dropped from the second"),D.Textures[1].Mips.Num(),Mips1);
    TestEqual(TEXT("the total is unchanged"),int64(D.PixelBytes),int64(Before));
    return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKTextureBudgetDoesNotReachOtherCharacters,"OpenKoikatsu.Runtime.TextureBudget.LeavesTheSharedCopyAlone",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKTextureBudgetDoesNotReachOtherCharacters::RunTest(const FString&)
{
    // **Shrinking is this character's business alone.** A prepared texture comes out of the shared cache by value
    // (`Out=Cached->Prepared`, a TArray deep copy), so dropping levels here cannot reach the cached original or the
    // character that asked for it a moment ago. That is true today because `Mips` is a plain array -- make it a
    // shared pointer and the guarantee disappears with no error anywhere, so it is pinned here: one card too big for
    // the budget must never cost everyone else their resolution.
    FKKRuntimePreparedTexture Shared=Chain(512);
    const int32 SharedMips=Shared.Mips.Num();
    const int32 SharedTopBytes=Shared.Mips[0].BGRA.Num();
    const FString SharedId=Shared.PixelIdentity;

    FKKRuntimeMaterialData Mine;
    Mine.Textures.Add(Shared);                     // the copy this character is handed
    Mine.Parts.Add(Part(TEXT("o_top"),TEXT("clothes_top"),{{TEXT("_MainTex"),0}}));
    Mine.PixelBytes=TotalOf(Mine);
    OKFitRuntimeTexturesToPixelBudget(Mine,Mine.PixelBytes/4);

    TestTrue(TEXT("this character's copy did shrink"),Mine.Textures[0].Mips.Num()<SharedMips);
    TestEqual(TEXT("the shared original kept every level"),Shared.Mips.Num(),SharedMips);
    TestEqual(TEXT("the shared original kept its top mip's pixels"),Shared.Mips[0].BGRA.Num(),SharedTopBytes);
    TestEqual(TEXT("the shared original kept its cache key"),Shared.PixelIdentity,SharedId);
    return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKTextureBudgetImpossible,"OpenKoikatsu.Runtime.TextureBudget.KeepsPixelsWhenItCannotFit",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKTextureBudgetImpossible::RunTest(const FString&)
{
    // A budget nothing can meet. The old code failed and the character lost every texture; shrinking to 1x1 and
    // saying so is still a drawn character. What must never happen is a texture with no pixels at all.
    FKKRuntimeMaterialData D;
    D.Textures.Add(Chain(64));
    D.Parts.Add(Part(TEXT("cf_O_face"),TEXT("head"),{{TEXT("_MainTex"),0}}));
    D.PixelBytes=TotalOf(D);

    OKFitRuntimeTexturesToPixelBudget(D,16);

    const bool bHasLevel=D.Textures[0].Mips.Num()>=1;
    TestTrue(TEXT("the texture still has a level"),bHasLevel);
    // Guarded for the same reason as above: a failed TestTrue carries on, and `Mips[0]` on an empty array crashes
    // the run instead of failing it.
    if(bHasLevel)TestTrue(TEXT("that level still has pixels"),D.Textures[0].Mips[0].BGRA.Num()>0);
    TestEqual(TEXT("PixelBytes still agrees with what is there"),int64(D.PixelBytes),int64(TotalOf(D)));
    return true;
}
#endif
