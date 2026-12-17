#include "KKRuntimeSharedMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"
// **A cooked build must never drop a head or body part.** Until 2026-12-17 a part whose shader no recipe knew was
// simply left out of a packaged build (`KKPreviewRuntimeMaterials.inl`: the editor falls back to the part's own
// graph, a cooked build has no such path). One card lost thirteen head parts that way -- face, both irises, both
// eyelines, brows, nose line, teeth, tongue -- and what the user saw was a black face with holes where the eyes and
// mouth belong. Nothing failed, nothing was refused: the parts were quietly not there.
//
// So this asks `OKRuntimeSharedMaterialSubstituteRecipe` the question the cooked path asks it: given a part whose
// shader is unknown -- or, as is usual for these, **has no name at all** -- does it get a family to draw with?
//
// The thirteen below are the real ones, copied from that card's `crowd-check` output (`part:shader:kind:blend`),
// eleven of them with an empty shader name.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKMaterialFallbackCoversHeadTest,"OpenKoikatsu.Runtime.MaterialFallback.CoversHead",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::ClientContext|EAutomationTestFlags::EngineFilter)
bool FOKMaterialFallbackCoversHeadTest::RunTest(const FString&)
{
    auto Part=[](const TCHAR* Name,const TCHAR* Role,const TCHAR* Blend,const TCHAR* Shader)
    {
        FKKRuntimeMaterialPart P;P.ShaderKind=0;P.Name=Name;P.Role=Role;P.Blend=Blend;
        P.SourceMetadataJson=FString::Printf(TEXT("{\"schema\":1,\"material\":{\"shader\":\"%s\",\"keywords\":[]}}"),Shader);
        // A picture of its own: the lines below are only left undrawn when they have none, so every case here
        // carries one except the one that is meant to test that.
        FKKRuntimeMaterialTexture Main;Main.Property=TEXT("_MainTex");Main.Texture=0;P.Textures.Add(Main);
        return P;
    };
    struct FCase {const TCHAR* Name;const TCHAR* Role;const TCHAR* Blend;const TCHAR* Shader;};
    const FCase Cases[]={
        {TEXT("cf_O_face"),TEXT("head"),TEXT("opaque"),TEXT("")},
        {TEXT("cf_Ohitomi_L"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_Ohitomi_R"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_Ohitomi_L02"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_Ohitomi_R02"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_O_eyeline"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_O_eyeline_low"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_O_mayuge"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_O_noseline"),TEXT("head"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_O_tooth"),TEXT("head"),TEXT("opaque"),TEXT("")},
        {TEXT("o_tang"),TEXT("head"),TEXT("opaque"),TEXT("")},
        {TEXT("eye_l_02"),TEXT("head"),TEXT("translucent"),TEXT("Shader Forge/toon_eye_lod0")},
        {TEXT("eye_r_02"),TEXT("head"),TEXT("translucent"),TEXT("Shader Forge/toon_eye_lod0")},
        // A head part nobody recognises at all still gets the skin family rather than a hole in her face.
        {TEXT("cf_O_something_a_mod_invented"),TEXT("head"),TEXT("opaque"),TEXT("Some/Unknown/Shader")},
        {TEXT("o_body_a"),TEXT("body"),TEXT("opaque"),TEXT("Some/Unknown/Shader")},
        // Clothes, hair and accessories with **no shader name at all**: the recipe's own fallback for them needs a
        // name to read, so these reached nothing and were dropped. `cf_bot_succubus_n_base` is the real one -- a
        // skirt that went missing on 2026-12-17. A garment in the wrong family is still a garment; a missing one is
        // a naked character.
        {TEXT("cf_bot_succubus_n_base"),TEXT("clothes_bot"),TEXT("opaque"),TEXT("")},
        {TEXT("cf_top_whatever"),TEXT("clothes_top"),TEXT("translucent"),TEXT("")},
        {TEXT("cf_hair_b_mod"),TEXT("hair"),TEXT("opaque"),TEXT("")},
        {TEXT("ca_slot00_thing"),TEXT("accessory"),TEXT("translucent"),TEXT("")},
    };
    for(const FCase& C:Cases)
    {
        const FKKRuntimeMaterialPart P=Part(C.Name,C.Role,C.Blend,C.Shader);
        // The state the bug is about: no recipe knows it.
        if(OKRuntimeSharedMaterialRecipe(P)!=EKKRuntimeMaterialRecipe::None)continue;
        const auto Fallback=OKRuntimeSharedMaterialSubstituteRecipe(P);
        TestTrue(FString::Printf(TEXT("%s (%s) gets a family to draw with instead of being dropped"),C.Name,C.Role),
            Fallback!=EKKRuntimeMaterialRecipe::None);
        // A family is only worth having if something can be built from it.
        if(Fallback!=EKKRuntimeMaterialRecipe::None)
            TestTrue(FString::Printf(TEXT("%s's family has a parent material"),C.Name),
                !OKRuntimeSharedMaterialParentName(Fallback).IsEmpty());
    }
    return true;
}
// The one case where leaving a part out is still right, and the reason the test above is not simply "everything gets
// a family": a line laid over the skin with no picture of its own draws as a flat rectangle of colour across her
// face. The same day, a card's eye sockets came out as solid black blocks exactly because a missing texture fell
// back to an opaque 1x1 black one. Not drawing the line loses a line; drawing it loses the face.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKMaterialFallbackSkipsPicturelessLineTest,"OpenKoikatsu.Runtime.MaterialFallback.SkipsPicturelessLine",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::ClientContext|EAutomationTestFlags::EngineFilter)
bool FOKMaterialFallbackSkipsPicturelessLineTest::RunTest(const FString&)
{
    FKKRuntimeMaterialPart Line;Line.ShaderKind=0;Line.Name=TEXT("cf_O_eyeline");Line.Role=TEXT("head");
    Line.Blend=TEXT("translucent");
    Line.SourceMetadataJson=TEXT("{\"schema\":1,\"material\":{\"shader\":\"\",\"keywords\":[]}}");
    TestEqual(TEXT("an eyeline with no picture of its own is left undrawn"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Line)),int32(EKKRuntimeMaterialRecipe::None));
    // Carrying *a* texture is not carrying a picture: a ramp is not what the line draws from. Counting textures
    // instead of looking for `_MainTex` would call this one covered and paint a rectangle over her face.
    FKKRuntimeMaterialTexture Ramp;Ramp.Property=TEXT("_RampG");Ramp.Texture=3;Line.Textures.Add(Ramp);
    TestEqual(TEXT("an eyeline with a ramp but no _MainTex is still left undrawn"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Line)),int32(EKKRuntimeMaterialRecipe::None));
    FKKRuntimeMaterialTexture Main;Main.Property=TEXT("_MainTex");Main.Texture=7;Line.Textures.Add(Main);
    TestTrue(TEXT("the same eyeline with a picture is drawn"),
        OKRuntimeSharedMaterialSubstituteRecipe(Line)!=EKKRuntimeMaterialRecipe::None);
    // The head table is copied from what a working card resolves to, not reasoned out, so these pin the four that
    // reasoning got wrong: the eyeline is the eye white's family (the original draws `cf_m_eyeline_00_up` with
    // `Koikano/main_eyew`), the bare iris layer is the white and only `_02` is the iris, the tears are the glasses
    // family, and the teeth and tongue are clothes-item families -- not skin, which is what "they are part of her
    // face" would suggest.
    auto Head=[](const TCHAR* Name,const TCHAR* Blend)
    {
        FKKRuntimeMaterialPart P;P.ShaderKind=0;P.Name=Name;P.Role=TEXT("head");P.Blend=Blend;
        P.SourceMetadataJson=TEXT("{\"schema\":1,\"material\":{\"shader\":\"\",\"keywords\":[]}}");
        FKKRuntimeMaterialTexture M;M.Property=TEXT("_MainTex");M.Texture=0;P.Textures.Add(M);
        return P;
    };
    TestEqual(TEXT("cf_O_eyeline takes the eye white's family, not the brow's"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Head(TEXT("cf_O_eyeline"),TEXT("translucent")))),
        int32(EKKRuntimeMaterialRecipe::KoikanoEyeWhite));
    TestEqual(TEXT("cf_Ohitomi_L is the eye white layer"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Head(TEXT("cf_Ohitomi_L"),TEXT("translucent")))),
        int32(EKKRuntimeMaterialRecipe::KoikanoEyeWhite));
    // The iris family is only for a part that can meet its contract. `OKPrepareRuntimeSharedMaterialBinding` refuses
    // one that has not had its eye UVs prepared ("Runtime iris sampling UV contract missing"), so handing such a part
    // to the iris family is not a substitution at all -- it is the same drop with a different reason in the log, which
    // is exactly what Haruno Chika's two eyes did on 2026-12-17.
    auto Iris=[&Head](const TCHAR* Name,bool bPrepared)
    {
        FKKRuntimeMaterialPart P=Head(Name,TEXT("translucent"));
        if(bPrepared)
        {
            P.Values.Add(TEXT("_OKEyeUVPrepared"),FVector4f(1,0,0,0));
            P.Values.Add(TEXT("_OKEyeExpressionUVPrepared"),FVector4f(1,0,0,0));
        }
        return P;
    };
    TestEqual(TEXT("cf_Ohitomi_L02 is the iris once its UVs are prepared"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Iris(TEXT("cf_Ohitomi_L02"),true))),
        int32(EKKRuntimeMaterialRecipe::KoikanoEye));
    TestEqual(TEXT("an iris with no prepared UVs falls to the white, not to the iris family"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Iris(TEXT("cf_Ohitomi_L02"),false))),
        int32(EKKRuntimeMaterialRecipe::KoikanoEyeWhite));
    TestEqual(TEXT("KK1's eye_l_02 with no prepared UVs is drawn too, as the white"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Iris(TEXT("eye_l_02"),false))),
        int32(EKKRuntimeMaterialRecipe::KoikanoEyeWhite));
    TestEqual(TEXT("the tears take the glasses family"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Head(TEXT("cf_O_namida_L"),TEXT("translucent")))),
        int32(EKKRuntimeMaterialRecipe::KoikanoGlasses0));
    TestEqual(TEXT("the tongue takes a clothes-item family, not skin"),
        int32(OKRuntimeSharedMaterialSubstituteRecipe(Head(TEXT("o_tang"),TEXT("opaque")))),
        int32(EKKRuntimeMaterialRecipe::KoikanoClothesItem));
    // The face itself is not a line: it is drawn whether or not this part carries a texture, because a head with no
    // face part is the hole this whole change exists to prevent.
    FKKRuntimeMaterialPart Face;Face.ShaderKind=0;Face.Name=TEXT("cf_O_face");Face.Role=TEXT("head");
    Face.Blend=TEXT("opaque");
    Face.SourceMetadataJson=TEXT("{\"schema\":1,\"material\":{\"shader\":\"\",\"keywords\":[]}}");
    TestTrue(TEXT("a face with no texture is still drawn"),
        OKRuntimeSharedMaterialSubstituteRecipe(Face)!=EKKRuntimeMaterialRecipe::None);
    return true;
}
#endif
