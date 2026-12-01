#include "Misc/AutomationTest.h"
#include "Engine/Texture.h"
#include "ok_texture_filter.h"

#if WITH_DEV_AUTOMATION_TESTS

// The source-filter -> TextureFilter table used to be written out twice, once in KKUnityBundle and once here, and the
// card reader only ever ran this one. A switch added to the other copy measured "no change" for a whole round
// (2026-12-02, Docs/ERROR_LOG.md). There is one table now (ok_texture_filter.h); this pins what it answers, so a
// future edit that changes one answer has to change it here and both modules move together.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKRuntimeTextureFilterSpec, "OpenKoikatsu.Texture.SourceFilterTable",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::ClientContext | EAutomationTestFlags::EngineFilter)

bool FKKRuntimeTextureFilterSpec::RunTest(const FString&)
{
    using Table = TOKTextureFilterTable<TextureFilter>;
    const auto Resolve = [](int Source, bool Aniso)
    { return Table::Resolve(Source, Aniso, TF_Nearest, TF_Bilinear, TF_Trilinear, TF_Default); };

    TestEqual(TEXT("Point stays nearest"), Resolve(0, false), TF_Nearest);
    TestEqual(TEXT("Bilinear"), Resolve(1, false), TF_Bilinear);
    TestEqual(TEXT("Trilinear"), Resolve(2, false), TF_Trilinear);

    // ForceAniso only has an effect through TF_Default, which is the only filter that resolves through the LOD
    // group; if this ever answers TF_Bilinear again, the switch is back to reaching nothing.
    TestEqual(TEXT("ForceAniso makes bilinear sources TF_Default"), Resolve(1, true), TF_Default);
    TestEqual(TEXT("ForceAniso makes trilinear sources TF_Default"), Resolve(2, true), TF_Default);
    // Point is the source saying "do not interpolate", so it is not swept up by the switch.
    TestEqual(TEXT("ForceAniso leaves point sources alone"), Resolve(0, true), TF_Nearest);

    // An unknown source value must not silently become nearest or default.
    TestEqual(TEXT("Unknown source filters fall back to bilinear"), Resolve(7, false), TF_Bilinear);
    return true;
}

#endif
