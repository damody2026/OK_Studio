// **One broken value costs that value, not the garment.**
//
// Every check in `OKPrepareRuntimeSharedMaterialBinding` that reads a number off the card used to
// `return Fail(...)`, and a part whose binding fails is dropped (`KKPreviewRuntimeMaterials.inl`). So a single NaN
// among a card's hundreds of properties deleted a whole garment -- and the user's rule is the opposite: the
// character is always shown, an accessory may be missing.
//
// What each of these pins is that the part still binds. What it falls back to is deliberately not asserted here,
// because nothing in this layer chooses it: the skipped value simply never reaches the material instance, so the
// parent's own authored default stands.
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"
#include "KKRuntimeSharedMaterial.h"

namespace
{
    // A plain opaque garment, the kind that binds without anything special.
    FKKRuntimeMaterialPart Garment(const FString& MaterialJson)
    {
        FKKRuntimeMaterialPart P;P.Name=TEXT("o_bot");P.Role=TEXT("clothes_bot");P.Blend=TEXT("opaque");
        P.ShaderKind=0;
        P.SourceMetadataJson=FString::Printf(TEXT("{\"schema\":1,\"material\":%s}"),*MaterialJson);
        FKKRuntimeMaterialTexture M;M.Property=TEXT("_MainTex");M.Texture=0;P.Textures.Add(M);
        return P;
    }
    bool Binds(const FKKRuntimeMaterialPart& P,FString& Error)
    {
        FKKRuntimeMaterialBinding B;
        return OKPrepareRuntimeSharedMaterialBinding(P,FKKRuntimeMaterialScene{},B,Error);
    }
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKMaterialDefaultsKeepThePart,"OpenKoikatsu.Runtime.MaterialDefaults.ABrokenValueDoesNotDropThePart",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKMaterialDefaultsKeepThePart::RunTest(const FString&)
{
    struct FCase{const TCHAR* What;const TCHAR* Json;};
    // Each of these was a `return Fail(...)` before 2026-12-17, and each therefore deleted the garment.
    const FCase Cases[]={
        {TEXT("a scalar that is not a number"),TEXT("{\"shader\":\"Shader Forge/main_opaque\",\"floats\":{\"_Shine\":\"NaN\"}}")},
        {TEXT("a colour that is not four numbers"),TEXT("{\"shader\":\"Shader Forge/main_opaque\",\"colors\":{\"_Color\":[1,0,0]}}")},
        {TEXT("a colour with a non-numeric channel"),TEXT("{\"shader\":\"Shader Forge/main_opaque\",\"colors\":{\"_Color\":[1,0,\"x\",1]}}")},
        // Note what is *not* in this list: a part with no `material` object at all, which is what 尼托克丽丝's
        // clothes_bot carried. It cannot be asked here, and finding that out was worth the failed run: the family
        // check runs *before* any of these, and with no `material` there is no shader, so an editor build answers
        // "Unsupported shared material family" and never reaches the value checks at all. In a cooked build the
        // substitute recipe supplies a family first (`MaterialFallback.CoversHead` covers that), and the editor
        // draws such a part with its own graph instead, so neither is broken -- but this test cannot see either.
    };
    for(const auto& C:Cases)
    {
        FString Error;
        const bool bBound=Binds(Garment(C.Json),Error);
        TestTrue(*FString::Printf(TEXT("%s still binds (error was: %s)"),C.What,Error.IsEmpty()?TEXT("none"):*Error),bBound);
    }
    return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKMaterialDefaultsStillRefuseTheUnknown,"OpenKoikatsu.Runtime.MaterialDefaults.StillRefusesWhatItCannotRead",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKMaterialDefaultsStillRefuseTheUnknown::RunTest(const FString&)
{
    // **The reverse of the one above, and the reason it is not simply "never fail".** A broken *value* is survivable
    // because the parent knows what that property should default to. Metadata that will not parse at all is not:
    // nothing downstream knows what this part even is, and drawing it in some other family would be a part that
    // looks right and is wrong -- harder to notice than a missing one.
    FKKRuntimeMaterialPart P;P.Name=TEXT("o_bot");P.Role=TEXT("clothes_bot");P.Blend=TEXT("opaque");
    P.SourceMetadataJson=TEXT("{ this is not json");
    FString Error;
    TestFalse(TEXT("metadata that will not parse is still refused"),Binds(P,Error));
    TestTrue(TEXT("and it says something"),!Error.IsEmpty());

    // A schema nobody knows, with a shader that does resolve to a family -- so this one really does reach the schema
    // check rather than being turned away earlier for having no family. (The first spelling of this test had no
    // shader and was refused for that instead, which would have left the schema check untested while looking green.)
    FKKRuntimeMaterialPart Wrong=P;
    Wrong.SourceMetadataJson=TEXT("{\"schema\":99,\"material\":{\"shader\":\"Shader Forge/main_opaque\"}}");
    TestFalse(TEXT("a schema we do not know is still refused"),Binds(Wrong,Error));
    TestTrue(TEXT("and it is refused for the schema, not for the family"),Error.Contains(TEXT("metadata")));
    return true;
}
#endif
