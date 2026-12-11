#include "KKRuntimeSharedMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

// `_ShadowColor` and `_shadowcolor` are **different properties of different shader families**, and `FString`'s
// `==` cannot tell them apart. The no-shadow rule in KKRuntimeSharedMaterial.cpp is written for the first one
// (skin and hair self-shadow, 44 families); the second one (10 families, the eye shadow / eye white group) holds
// the reference's lilac as its shader default -- `ForgeEyeWhiteLodBindings.inl` declares
// (0.62982350587844849, 0.64032888412475586, 0.74699997901916504), which is exactly what the original card
// measures on `cf_m_eyeline_kage` (B line, 2026-12-11). While the comparison ignored case, that rule washed the
// lilac to white whenever shadows were off, which is our product default.
//
// This pins the behaviour, not the spelling: with shadows off, a `toon_eyew_lod0` part must keep its lilac while
// a skin part's `_ShadowColor` must still become white. Change the comparison back to `==` and the first
// assertion fails. The same hazard is recorded in that file's own comments for C024's near-black hair, where the
// card's `_shadowcolor` was *found* under a `_ShadowColor` lookup -- that half lives in the
// `TMap<FString,...>`/`FName` lookups, which hash case-insensitively, and is not what this test covers.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKShadowColorCaseTest,"OpenKoikatsu.Runtime.ShadowColor.NameCase",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::ClientContext|EAutomationTestFlags::EngineFilter)
bool FOKShadowColorCaseTest::RunTest(const FString&)
{
    // The two spellings must stay in disjoint families: one rule can never legitimately mean both, and if a
    // single family ever declared both, the binding (keyed by FName, which also ignores case) would collapse
    // them into one entry and no comparison could separate them.
    int32 Upper=0,Lower=0,Both=0;
    for(const auto Recipe:OKRuntimeSharedMaterialRecipes())
    {
        const FKKRuntimeShaderLayout* Layout=OKRuntimeSharedMaterialLayout(Recipe);
        if(!Layout)continue;
        const auto Declares=[Layout](const TCHAR* Name)
        {
            return Layout->Uniforms.ContainsByPredicate([Name](const FKKRuntimeShaderUniform& U)
                { return U.Name.Equals(Name,ESearchCase::CaseSensitive); });
        };
        const bool bUpper=Declares(TEXT("_ShadowColor")),bLower=Declares(TEXT("_shadowcolor"));
        Upper+=bUpper?1:0;Lower+=bLower?1:0;Both+=(bUpper&&bLower)?1:0;
    }
    TestTrue(TEXT("families declare _ShadowColor"),Upper>0);
    TestTrue(TEXT("families declare _shadowcolor"),Lower>0);
    TestEqual(TEXT("no family declares both spellings (FName would collapse them)"),Both,0);

    // The eye-white lod family is the one the kage runs on; its lilac is the shader's own default.
    const FKKRuntimeShaderLayout* Eye=OKRuntimeSharedMaterialLayout(EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod);
    if(!TestNotNull(TEXT("ForgeEyeWhiteLod layout"),Eye))return false;
    const FKKRuntimeShaderUniform* Lilac=Eye->Uniforms.FindByPredicate([](const FKKRuntimeShaderUniform& U)
        { return U.Name.Equals(TEXT("_shadowcolor"),ESearchCase::CaseSensitive); });
    if(!TestNotNull(TEXT("ForgeEyeWhiteLod declares _shadowcolor"),Lilac))return false;
    // **In linear, because that is the space the layout hands out.** The authored value is sRGB
    // (0.62982350, 0.64032888, 0.74699998) -- what the original's material carries and what the shoot reads --
    // and the shared rule converts every Color-type property (`KKRuntimeSharedMaterial.cpp`: Gamma ||
    // Type==0 -> sRGB to linear), so the uniform's default arrives as the numbers below. Asserting the sRGB
    // triple here would fail on a correct build, which is exactly how this test first ran.
    constexpr float LilacR=.354473f,LilacG=.367664f,LilacB=.517860f;
    TestTrue(*FString::Printf(TEXT("_shadowcolor default is the reference's lilac (linear), got %.6f,%.6f,%.6f"),
        Lilac->Default.R,Lilac->Default.G,Lilac->Default.B),
        FMath::IsNearlyEqual(Lilac->Default.R,LilacR,1e-3f)
        &&FMath::IsNearlyEqual(Lilac->Default.G,LilacG,1e-3f)
        &&FMath::IsNearlyEqual(Lilac->Default.B,LilacB,1e-3f));
    // It is not one of the skin families' `_ShadowColor`, which the no-shadow rule is written for.
    TestFalse(TEXT("ForgeEyeWhiteLod does not declare _ShadowColor"),
        Eye->Uniforms.ContainsByPredicate([](const FKKRuntimeShaderUniform& U)
            { return U.Name.Equals(TEXT("_ShadowColor"),ESearchCase::CaseSensitive); }));

    // **The behaviour.** Shadows off is the product default; the rule must reach the skin property and leave the
    // eye one alone. A part is enough to resolve a recipe and its binding (the studio material spec does the
    // same), so this needs no mesh, no parent asset and no RHI.
    const auto Bind=[this](const TCHAR* Shader,int32 ShaderKind,const TCHAR* Blend,bool Unlit,const TCHAR* Property,
        EKKRuntimeMaterialRecipe Want,FLinearColor& Out)->bool
    {
        // `Unlit` is part of how a family is selected, not decoration: the ShaderKind 1 gate requires it
        // (`KKRuntimeSharedMaterial.cpp`'s recipe resolution), and without it the hair name resolves to None.
        FKKRuntimeMaterialPart Part;Part.ShaderKind=ShaderKind;Part.Blend=Blend;Part.Unlit=Unlit?1:0;
        Part.SourceMetadataJson=FString::Printf(
            TEXT("{\"schema\":1,\"material\":{\"shader\":\"%s\",\"keywords\":[]}}"),Shader);
        const auto Recipe=OKRuntimeSharedMaterialRecipe(Part);
        if(!TestEqual(*FString::Printf(TEXT("%s resolves its recipe"),Shader),int32(Recipe),int32(Want)))return false;
        FKKRuntimeMaterialScene Scene;Scene.EnableShadows=false;
        FKKRuntimeMaterialBinding Binding;FString Error;
        if(!TestTrue(*FString::Printf(TEXT("%s binds: %s"),Shader,*Error),
            OKPrepareRuntimeSharedMaterialBinding(Part,Scene,Binding,Error)))return false;
        const FLinearColor* Value=Binding.Vectors.Find(FName(Property));
        if(!TestNotNull(*FString::Printf(TEXT("%s is bound for %s"),Property,Shader),Value))return false;
        Out=*Value;return true;
    };

    FLinearColor EyeValue=FLinearColor::Black;
    if(Bind(TEXT("Shader Forge/toon_eyew_lod0"),0,TEXT("alphacomposite"),false,TEXT("_shadowcolor"),
        EKKRuntimeMaterialRecipe::ForgeEyeWhiteLod,EyeValue))
    {
        // Not white, and the same lilac the layout declared: both halves matter, because a rule that merely
        // failed to find the property would also leave something that is not white.
        TestTrue(*FString::Printf(TEXT("with shadows off the kage keeps its lilac, got %.4f,%.4f,%.4f"),
            EyeValue.R,EyeValue.G,EyeValue.B),
            !EyeValue.Equals(FLinearColor::White,.001f)
            &&FMath::IsNearlyEqual(EyeValue.R,LilacR,1e-3f)
            &&FMath::IsNearlyEqual(EyeValue.G,LilacG,1e-3f)
            &&FMath::IsNearlyEqual(EyeValue.B,LilacB,1e-3f));
    }
    // **The control must come from a family that declares `_ShadowColor` as a uniform**, which is what the
    // binding carries; 40 families do, and the eye group's 9 declare the lowercase one instead. (Four more,
    // `Shader Forge/main_skin` among them, declare `_ShadowColor` only as a property default, so it never
    // reaches the binding at all -- using skin here is how this control first came back empty.)
    FLinearColor HairValue=FLinearColor::Black;
    if(Bind(TEXT("Shader Forge/main_hair"),1,TEXT("masked"),true,TEXT("_ShadowColor"),
        EKKRuntimeMaterialRecipe::ForgeHair,HairValue))
    {
        TestTrue(*FString::Printf(TEXT("control: with shadows off hair self-shadow is still removed, got %.4f,%.4f,%.4f"),
            HairValue.R,HairValue.G,HairValue.B),HairValue.Equals(FLinearColor::White,.001f));
    }
    // **And the delivery half: a value the part carries must reach the lower-case spelling too.**
    // Making the comparisons case-sensitive fixed the whitening (asserted above) and, in the same stroke, stopped
    // the line that hands a part's own `_ShadowColor` to these nine families -- so every brow and kage fell back
    // to the declared lilac whatever its material said. B line measured the shape of that: 12 brows and 9 kages
    // all reading the one value, right on the sixteen whose original is lilac and wrong on the four whose
    // original is not (c06 brow, c08 brow and kage, c12 kage). White is the case that matters, because c12's
    // `KKUTSeyew` material carries white and we drew lilac; and white is also what a reverse arm cannot reach by
    // accident, since the declared default is the lilac.
    {
        FKKRuntimeMaterialPart Part;Part.ShaderKind=0;Part.Blend=TEXT("alphacomposite");
        Part.SourceMetadataJson=
            TEXT("{\"schema\":1,\"material\":{\"shader\":\"Shader Forge/toon_eyew_lod0\",\"keywords\":[]}}");
        // Delivered in sRGB, as a card's material carries it; the shared rule converts Color-type properties.
        Part.Values.Add(TEXT("_ShadowColor"),FVector4f(1.f,1.f,1.f,1.f));
        FKKRuntimeMaterialScene Scene;Scene.EnableShadows=false;
        FKKRuntimeMaterialBinding Binding;FString Error;
        if(TestTrue(*FString::Printf(TEXT("eye-white part with a delivered shade colour binds: %s"),*Error),
            OKPrepareRuntimeSharedMaterialBinding(Part,Scene,Binding,Error)))
        {
            const FLinearColor* Value=Binding.Vectors.Find(FName(TEXT("_shadowcolor")));
            if(TestNotNull(TEXT("_shadowcolor is bound"),Value))
            {
                TestTrue(*FString::Printf(
                    TEXT("the material's own value reaches the lower-case spelling, got %.4f,%.4f,%.4f"),
                    Value->R,Value->G,Value->B),Value->Equals(FLinearColor::White,.001f));
                // And it is not the declared default: that is the failure this whole item is about.
                TestFalse(TEXT("it is not the layout's declared lilac"),
                    FMath::IsNearlyEqual(Value->R,LilacR,1e-3f)&&FMath::IsNearlyEqual(Value->B,LilacB,1e-3f));
            }
        }
    }
    return !HasAnyErrors();
}

#endif
