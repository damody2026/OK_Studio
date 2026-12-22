#include "KKRuntimeMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "Modules/ModuleManager.h"

// Every PNG of a card goes through the Rust decoder (2026-12-22): the pixels must be the engine wrapper's own.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKRuntimePngDecodeMatchesTheEngine,
    "OpenKoikatsu.RuntimeMaterial.PngDecodeMatchesTheEngine",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKRuntimePngDecodeMatchesTheEngine::RunTest(const FString&)
{
    auto& Images = FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
    uint32 Seed = 0x1234567u;
    for (const FIntPoint Size : { FIntPoint(64, 64), FIntPoint(37, 11), FIntPoint(1, 9), FIntPoint(300, 200) })
    {
        TArray<uint8> Pixels; Pixels.SetNumUninitialized(Size.X * Size.Y * 4);
        for (uint8& Byte : Pixels) { Seed ^= Seed << 13; Seed ^= Seed >> 17; Seed ^= Seed << 5; Byte = uint8(Seed); }
        auto Writer = Images.CreateImageWrapper(EImageFormat::PNG);
        TestTrue(TEXT("pixels accepted"), Writer->SetRaw(Pixels.GetData(), Pixels.Num(), Size.X, Size.Y, ERGBFormat::BGRA, 8));
        const TArray64<uint8> Png = Writer->GetCompressed();
        TArray<uint8> Fast, Engine; int32 W = 0, H = 0;
        TestTrue(TEXT("the fast decoder takes it"), OKDecodePngFast(Png.GetData(), int32(Png.Num()), Fast, W, H));
        auto Reader = Images.CreateImageWrapper(EImageFormat::PNG);
        TestTrue(TEXT("the engine reads it"), Reader->SetCompressed(Png.GetData(), Png.Num()) && Reader->GetRaw(ERGBFormat::BGRA, 8, Engine));
        TestTrue(TEXT("same size"), W == Size.X && H == Size.Y);
        TestTrue(TEXT("same bytes"), Fast == Engine && Fast == Pixels);
    }
    return true;
}


// A halving mip step covers whole source texels with weight one, so it does not need the general area box's four
// double divisions and eight min/max per output pixel (2026-11-25: that box was the biggest piece of a card
// reader's texture preparation). The fast path must produce the general box's own bytes -- not nearly, exactly --
// for every size, including the odd and 1xN steps it must decline to take, and for both colour spaces.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKRuntimeMipsMatchTheReferenceResize,
    "OpenKoikatsu.RuntimeMaterial.MipsMatchTheReferenceResize",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FOKRuntimeMipsMatchTheReferenceResize::RunTest(const FString&)
{
    uint32 Seed = 0x9e3779b9u;
    auto Next = [&Seed](uint32 N) { Seed ^= Seed << 13; Seed ^= Seed >> 17; Seed ^= Seed << 5; return Seed % N; };
    int32 Compared = 0;
    const int32 MaxSide = OKRuntimeTextureMaxDimension;
    // 375x187 is the size the packaged card reader died on (2026-12-17), at index 280500 into 280500 bytes
    // (375*187*4). The range is counted in integers now; these sizes run that whole chain through both paths.
    // What this test cannot see is in KKRuntimeMipRange.spec.cpp: for an odd size both runs take the general box,
    // so a defect inside the box changes both and the comparison stays green (checked by mutation, 2026-12-17).
    for (const FIntPoint Size : { FIntPoint(64, 64), FIntPoint(128, 32), FIntPoint(37, 11), FIntPoint(1, 9),
                                  FIntPoint(16, 1), FIntPoint(5, 5), FIntPoint(2, 2), FIntPoint(1, 1),
                                  FIntPoint(375, 187), FIntPoint(187, 93), FIntPoint(93, 46),
                                  FIntPoint(1024, 1), FIntPoint(1, 1024),
                                  // Over the largest side allowed: the first step is one box of 4 or more a side.
                                  FIntPoint(MaxSide * 4, 64), FIntPoint(64, MaxSide * 4), FIntPoint(MaxSide * 8, 16),
                                  FIntPoint(MaxSide * 4, 2), FIntPoint(MaxSide * 4, 5), FIntPoint(MaxSide * 2, 8) })
    {
      // Noise takes the per-texel arithmetic; blocks of one colour take the flat-box table (2026-12-22). 64x64,
      // 1024x1 and 1x1024 hold 256 blocks of 4 texels a side, so every byte value goes through every table.
      for (const bool Flat : { false, true })
      {
        for (const bool SRGB : { true, false })
        {
            for (const bool EncodedMips : { false, true })
            {
                TArray<uint8> Pixels;
                Pixels.SetNumUninitialized(Size.X * Size.Y * 4);
                for (uint8& Byte : Pixels) Byte = uint8(Next(256));
                if (Flat) for (int32 Y = 0; Y < Size.Y; ++Y) for (int32 X = 0; X < Size.X; ++X) for (int32 C = 0; C < 4; ++C)
                    Pixels[(Y * Size.X + X) * 4 + C] = uint8(X / 4 + (Y / 4) * FMath::Max(1, Size.X / 4) + C * 37);
                FKKRuntimeTextureSettings Settings;
                Settings.SRGB = SRGB;
                Settings.EncodedMips = EncodedMips;
                TArray<FKKRuntimeTextureMip> Fast, Reference;
                FString Error;
                OKForceSlowRuntimeMips(false);
                const bool FastOk = OKBuildRuntimeTextureMips(Pixels, Size.X, Size.Y, Settings, Fast, Error);
                OKForceSlowRuntimeMips(true);
                const bool ReferenceOk = OKBuildRuntimeTextureMips(Pixels, Size.X, Size.Y, Settings, Reference, Error);
                OKResetSlowRuntimeMipsOverride();
                const FString What = FString::Printf(TEXT("%dx%d srgb=%d encoded=%d flat=%d"), Size.X, Size.Y, int32(SRGB), int32(EncodedMips), int32(Flat));
                TestTrue(*FString::Printf(TEXT("fast path builds %s"), *What), FastOk);
                TestTrue(*FString::Printf(TEXT("reference builds %s"), *What), ReferenceOk);
                TestEqual(*FString::Printf(TEXT("mip count %s"), *What), Fast.Num(), Reference.Num());
                TestTrue(*FString::Printf(TEXT("no side over the limit %s"), *What), Fast.Num() > 0 && FMath::Max(Fast[0].Width, Fast[0].Height) <= MaxSide);
                for (int32 Level = 0; Level < FMath::Min(Fast.Num(), Reference.Num()); ++Level)
                {
                    TestEqual(*FString::Printf(TEXT("mip %d width %s"), Level, *What), Fast[Level].Width, Reference[Level].Width);
                    TestEqual(*FString::Printf(TEXT("mip %d height %s"), Level, *What), Fast[Level].Height, Reference[Level].Height);
                    const bool Same = Fast[Level].BGRA.Num() == Reference[Level].BGRA.Num()
                        && FMemory::Memcmp(Fast[Level].BGRA.GetData(), Reference[Level].BGRA.GetData(), Fast[Level].BGRA.Num()) == 0;
                    TestTrue(*FString::Printf(TEXT("mip %d bytes identical %s"), Level, *What), Same);
                    ++Compared;
                }
            }
        }
      }
    }
    TestTrue(TEXT("mip levels were compared"), Compared > 50);
    return true;
}

#endif
