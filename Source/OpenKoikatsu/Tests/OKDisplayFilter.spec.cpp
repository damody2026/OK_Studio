#include "Misc/AutomationTest.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "KKPreviewActor.h"
#include "Engine/PostProcessVolume.h"
#include "EngineUtils.h"
#include "Engine/Engine.h"
#include "Engine/World.h"
#include "OKStudioCatalog.h"
#include "KKRuntimeDisplayProfile.h"
#include "Engine/Texture2D.h"
#include "Misc/SecureHash.h"
#include "ImageCore.h"
#if WITH_DEV_AUTOMATION_TESTS

// A1's property is one the compiler cannot see: that the reader's two post-process branches both go through
// AKKPreviewActor::ApplyDisplayFilter, instead of each writing the grade itself and drifting apart. So it is
// a source scan, and it asserts shapes rather than counting a literal -- a count cannot tell a consumer that
// hardcoded it from a test exercising it (2026-12-08). Comments are stripped first: the .cpp still mentions
// the LUT's filename in prose, and a scan that reads its own explanation is as useless red as it is green.

namespace
{
FString StripComments(const FString& In)
{
	FString Out;
	Out.Reserve(In.Len());
	bool bLine = false, bBlock = false, bString = false;
	for (int32 I = 0; I < In.Len(); ++I)
	{
		const TCHAR C = In[I], N = I + 1 < In.Len() ? In[I + 1] : TEXT('\0');
		if (bLine) { if (C == TEXT('\n')) { bLine = false; Out.AppendChar(C); } continue; }
		if (bBlock) { if (C == TEXT('*') && N == TEXT('/')) { bBlock = false; ++I; } continue; }
		if (!bString && C == TEXT('/') && N == TEXT('/')) { bLine = true; ++I; continue; }
		if (!bString && C == TEXT('/') && N == TEXT('*')) { bBlock = true; ++I; continue; }
		if (C == TEXT('"') && (I == 0 || In[I - 1] != TCHAR(0x5C))) bString = !bString;
		Out.AppendChar(C);
	}
	return Out;
}

int32 Count(const FString& Haystack, const FString& Needle)
{
	int32 N = 0;
	for (int32 At = Haystack.Find(Needle); At != INDEX_NONE; At = Haystack.Find(Needle, ESearchCase::CaseSensitive, ESearchDir::FromStart, At + Needle.Len())) ++N;
	return N;
}
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKDisplayFilterOnePathTest, "OpenKoikatsu.Reader.DisplayFilterOnePath",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKDisplayFilterOnePathTest::RunTest(const FString&)
{
	const FString Root = FPaths::ProjectDir() / TEXT("Plugins/KKUnityBundle/Source/KKUnityBundle/");
	FString Cpp, Header;
	if (!FFileHelper::LoadFileToString(Cpp, *(Root + TEXT("Private/KKPreviewActor.cpp")))
		|| !FFileHelper::LoadFileToString(Header, *(Root + TEXT("Public/KKPreviewActor.h"))))
	{ AddError(TEXT("could not read KKPreviewActor; this scan's silence would mean nothing")); return false; }
	// Denominator: a scan over a file it failed to read, or over a file that lost the function entirely,
	// is silent in exactly the way a passing scan is.
	TestTrue(TEXT("the .cpp was read whole"), Cpp.Len() > 100000);
	const FString Code = StripComments(Cpp);
	TestTrue(TEXT("stripping comments removed something"), Code.Len() < Cpp.Len() - 1000);

	// 1. The write happens in one place. Every other site must go through the function.
	const int32 Writes = Count(Code, TEXT("bOverride_ColorGradingLUT"));
	TestEqual(TEXT("the grade is written in exactly one place in this file"), Writes, 1);
	const int32 Calls = Count(Code, TEXT("ApplyDisplayFilter("));
	// SetupStudioView's two branches, SetDisplayFilter's two (the camera and the volumes), plus the definition.
	// It was 3 until A2 added SetDisplayFilter -- the iterating entry point A1's header deferred.
	TestEqual(TEXT("every branch calls it, and it is defined once"), Calls, 5);

	// 2. The filename is spelled once, in DefaultDisplayFilterPath, and not in the .cpp's code at all.
	TestEqual(TEXT("the .cpp's code does not spell the LUT path"), Count(Code, TEXT("KKSDefaultSaturationLUT16")), 0);
	TestTrue(TEXT("but its prose still does, so the comment stripping is load-bearing"),
		Count(Cpp, TEXT("KKSDefaultSaturationLUT16")) > 0);
	TestEqual(TEXT("the header names it once"), Count(StripComments(Header), TEXT("KKSDefaultSaturationLUT16")), 1);

	// 3. OK_NO_LUT is read once, inside the function, not per branch.
	TestEqual(TEXT("the escape hatch is read once"), Count(Code, TEXT("OK_NO_LUT")), 1);

	UE_LOG(LogTemp, Display, TEXT("OK display filter one path writes=%d calls=%d cpp_bytes=%d code_bytes=%d valid=%d"),
		Writes, Calls, Cpp.Len(), Code.Len(), HasAnyErrors() ? 0 : 1);
	return !HasAnyErrors();
}

// A2's own two properties, and both are ones the compiler cannot see:
//  * the panel does not grade anything itself -- it hands a key and a strength to SetDisplayFilter;
//  * "none" and "strength 0" are the neutral table, from the one generator, not a second copy of it.
// Plus the words: every id the panel draws has to exist in all three text tables, or the row shows its id
// (Docs/READER_I18N.md). That half is a value gate, not a scan -- it reads the tables.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKDisplayFilterPanelTest, "OpenKoikatsu.Reader.DisplayFilterPanel",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKDisplayFilterPanelTest::RunTest(const FString&)
{
	FString Panel;
	if (!FFileHelper::LoadFileToString(Panel, *(FPaths::ProjectDir() / TEXT("Source/OpenKoikatsu/OKGalleryLightingControls.cpp"))))
	{ AddError(TEXT("could not read OKGalleryLightingControls.cpp; this scan's silence would mean nothing")); return false; }
	TestTrue(TEXT("the panel was read whole"), Panel.Len() > 10000);
	const FString PanelCode = StripComments(Panel);
	TestTrue(TEXT("stripping comments removed something"), PanelCode.Len() < Panel.Len() - 1000);

	// 1. The panel asks; it does not grade. (A second writer here is how the two would drift apart again.)
	TestEqual(TEXT("the panel writes no grade of its own"), Count(PanelCode, TEXT("bOverride_ColorGrading")), 0);
	TestEqual(TEXT("it hands the pair to the actor, once"), Count(PanelCode, TEXT("SetDisplayFilter(")), 1);

	// 2. One neutral table for every module: the panel must not make its own, and the only generator is
	// KKRuntimePose's. Studio's old name has to forward, not generate (OKStudioGrade.cpp).
	TestEqual(TEXT("the panel makes no LUT of its own"), Count(PanelCode, TEXT("CreateTransient")), 0);
	FString Grade;
	if (FFileHelper::LoadFileToString(Grade, *(FPaths::ProjectDir() / TEXT("Plugins/OKStudio/Source/OKStudio/Private/OKStudioGrade.cpp"))))
	{
		const FString GradeCode = StripComments(Grade);
		const int32 At = GradeCode.Find(TEXT("OKStudioIdentityGradeLut()"));
		TestTrue(TEXT("Studio's identity LUT is still there"), At != INDEX_NONE);
		if (At != INDEX_NONE)
		{
			// Its body, to the next closing brace at the line start: it must forward and not fill a table.
			const FString Body = GradeCode.Mid(At, 400);
			TestTrue(TEXT("Studio's identity LUT forwards to the shared one"), Body.Contains(TEXT("OKNeutralGradeLut()")));
			TestFalse(TEXT("and does not fill a second table"), Body.Contains(TEXT("CreateTransient")));
		}
	}
	else AddError(TEXT("could not read OKStudioGrade.cpp"));
	FString Profile;
	int32 Generators = 0;
	if (FFileHelper::LoadFileToString(Profile, *(FPaths::ProjectDir() / TEXT("Plugins/KKRuntimePose/Source/KKRuntimePose/Private/KKRuntimeDisplayProfile.cpp"))))
		Generators = Count(StripComments(Profile), TEXT("CreateTransient(256,16"));
	else AddError(TEXT("could not read KKRuntimeDisplayProfile.cpp"));
	// 2: the display LUT loader's table and the neutral one (moved here 2026-12-08 from OKStudioGrade.cpp).
	// A third 256x16 table in this module would be the copy this knife exists to avoid.
	TestEqual(TEXT("the shared module makes the two tables and no third"), Generators, 2);

	// 3. Every word the panel draws exists in all three text tables.
	const TCHAR* const Ids[] = { TEXT("filter"), TEXT("filter_intensity"), TEXT("filter_none"),
		TEXT("filter_default"), TEXT("filter_custom"), TEXT("filter_tip"), TEXT("filter_pick") };
	const TCHAR* const Langs[] = { TEXT("zh-TW"), TEXT("zh-CN"), TEXT("en") };
	int32 Found = 0;
	for (const TCHAR* Lang : Langs)
	{
		FString Table;
		const FString At = FPaths::ProjectContentDir() / TEXT("IndependentResources/StreetSocialData/Localization/") / Lang / TEXT("ui_text.toml");
		if (!FFileHelper::LoadFileToString(Table, *At)) { AddError(FString::Printf(TEXT("could not read %s"), *At)); continue; }
		// Only inside [reader.light]: the same key exists in other sections (reader.clothes has filter_ok).
		const int32 Section = Table.Find(TEXT("[reader.light]"));
		TestTrue(TEXT("the table has a [reader.light] section"), Section != INDEX_NONE);
		if (Section == INDEX_NONE) continue;
		int32 End = Table.Find(TEXT("\n["), ESearchCase::CaseSensitive, ESearchDir::FromStart, Section + 1);
		if (End == INDEX_NONE) End = Table.Len();
		const FString Light = Table.Mid(Section, End - Section);
		for (const TCHAR* Id : Ids)
		{
			const FString Line = FString::Printf(TEXT("%s = \""), Id);
			if (Count(Light, Line) == 1) ++Found;
			else AddError(FString::Printf(TEXT("%s: [reader.light] %s is not there exactly once"), Lang, Id));
		}
	}
	TestEqual(TEXT("seven ids in three languages"), Found, 21);

	UE_LOG(LogTemp, Display, TEXT("OK display filter panel grades=%d hands=%d generators=%d ids=%d of 21 panel_bytes=%d code_bytes=%d valid=%d"),
		Count(PanelCode, TEXT("bOverride_ColorGrading")), Count(PanelCode, TEXT("SetDisplayFilter(")), Generators, Found,
		Panel.Len(), PanelCode.Len(), HasAnyErrors() ? 0 : 1);
	return !HasAnyErrors();
}

// The denominator is the gate (2026-12-08): SetupStudioView used to spawn an APostProcessVolume on every call and
// destroy none, so SetDisplayFilter counted 2 -> 3 -> 4 -> 5 post processes over four card opens with no bound. Four
// calls, because that is the growth that was measured. Asserting "one of ours" rather than a total: the map's own
// volumes are not ours and must be left alone, and a total would also pass if we destroyed theirs instead.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStudioPostProcessDenominator, "OpenKoikatsu.Reader.StudioPostProcessDenominator",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStudioPostProcessDenominator::RunTest(const FString&)
{
	const auto Values = UWorld::InitializationValues().AllowAudioPlayback(false).CreateNavigation(false).CreateAISystem(false);
	UWorld* World = UWorld::CreateWorld(EWorldType::Game, false, NAME_None, nullptr, true, ERHIFeatureLevel::Num, &Values);
	GEngine->CreateNewWorldContext(EWorldType::Game).SetCurrentWorld(World);
	AKKPreviewActor* Actor = World->SpawnActor<AKKPreviewActor>();
	if (!Actor) { AddError(TEXT("no preview actor")); return false; }

	auto CountOurs = [World]
	{
		int32 Ours = 0, All = 0;
		for (TActorIterator<APostProcessVolume> It(World); It; ++It)
		{
			++All;
			if (It->ActorHasTag(TEXT("OKStudioPostProcess"))) ++Ours;
		}
		return TPair<int32, int32>(Ours, All);
	};

	TArray<int32> OursPerCall, AllPerCall;
	for (int32 Call = 1; Call <= 4; ++Call)
	{
		Actor->SetupStudioView();
		const TPair<int32, int32> N = CountOurs();   // TActorIterator skips actors Destroy() has marked
		OursPerCall.Add(N.Key);
		AllPerCall.Add(N.Value);
		TestEqual(FString::Printf(TEXT("one of our post processes after call %d"), Call), N.Key, 1);
	}
	// Not "the first equals the last": that passes if it dips and comes back. Every call, against the first.
	for (int32 Call = 1; Call < AllPerCall.Num(); ++Call)
		TestEqual(FString::Printf(TEXT("post processes constant at call %d"), Call + 1), AllPerCall[Call], AllPerCall[0]);

	UE_LOG(LogTemp, Display, TEXT("OK studio post process denominator calls=%d ours=%s all=%s valid=%d"),
		OursPerCall.Num(), *FString::JoinBy(OursPerCall, TEXT(","), [](int32 N) { return FString::FromInt(N); }),
		*FString::JoinBy(AllPerCall, TEXT(","), [](int32 N) { return FString::FromInt(N); }), HasAnyErrors() ? 0 : 1);

	GEngine->DestroyWorldContext(World);
	World->DestroyWorld(false);
	return !HasAnyErrors();
}

namespace
{
/** SHA-1 of a transient texture's mip 0, so "the same LUT" is an identity and not "a LUT came back". */
FString Mip0Sha(UTexture* Tex)
{
	UTexture2D* T = Cast<UTexture2D>(Tex);
	if (!T || !T->GetPlatformData() || T->GetPlatformData()->Mips.IsEmpty()) return TEXT("(none)");
	FTexture2DMipMap& Mip = T->GetPlatformData()->Mips[0];
	const int64 Bytes = Mip.BulkData.GetBulkDataSize();
	const void* Data = Mip.BulkData.LockReadOnly();
	uint8 Digest[20] = {};
	FSHA1::HashBuffer(Data, Bytes, Digest);
	Mip.BulkData.Unlock();
	FString Hex;
	for (uint8 B : Digest) Hex += FString::Printf(TEXT("%02x"), B);
	return FString::Printf(TEXT("%dx%d:%s"), T->GetSizeX(), T->GetSizeY(), *Hex);
}
}

// The split of FilterLut into "load the strip" + "strip -> 256x16" has to be a pure refactor, and the comparison
// object is seventeen hashes, not one: a single LUT would also pass when the new path happens to be right for that
// one. The table below was produced by this very test on 2026-12-08 against FilterLut as it stood at f398b1d16
// (E tree, Content/IndependentResources/base_v1) -- that provenance is the point, since a hash identity assertion
// whose comparison object has no date is the trap of comparing against something an older build wrote.
// A machine without the library has no LUTs to hash: that prints SKIPPED and says so, and the evidence that this
// test ran is that it did NOT print it.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStudioFilterLutIdentity, "OpenKoikatsu.Reader.StudioFilterLutIdentity",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStudioFilterLutIdentity::RunTest(const FString&)
{
	static const TCHAR* Expected[] = {
		TEXT("256x16:b320ec57c8716054de7237c6e957ce6c0385c751"),   // 0  Lut_Amount
		TEXT("256x16:56b9138600d02c20af0f2edcfd6a8a0aac6c6802"),   // 1  Lut_TimeSunset1
		TEXT("256x16:22e8170a29ed1aec62667ac08885e11b59201658"),   // 2  Lut_TimeNight1
		TEXT("256x16:45279f38b63db33b03df44570249612eb6ce2279"),   // 3  Lut_Live_st
		TEXT("256x16:564efcc2b042fc674149fe270f311d64d36754df"),   // 4  Lut_Vibrance_D
		TEXT("256x16:85b3bfc430c8b7be65f18d7625266c2c85d10dff"),   // 5  Lut_OldPoster2
		TEXT("256x16:bdf701f491fad6bcbea6c500520a5556d5143fb0"),   // 6  Lut_Retro
		TEXT("256x16:3835412c004f68e7f14fc40722e2a4d75a0558b7"),   // 7  Lut_Flat
		TEXT("256x16:97ae9a409d59861e83b86ee33a89c54155a21d49"),   // 8  Lut_Illust2
		TEXT("256x16:a7a3077e0a2814b1596d1bdab31e17c549219f98"),   // 9  Lut_Comic
		TEXT("256x16:ae2a469f25686b3582f0efcb8b78ea6350333bf6"),   // 10 Lut_Mono
		TEXT("256x16:abc278c092e0ecdfa142d66889f667f579df83af"),   // 11 Lut_Sepia
		TEXT("256x16:90d4477cd7b7329623f75dd3620cb9c8c94d5455"),   // 12 Lut_MonoReverse
		TEXT("256x16:be97624c2b2e76fed3ab75d69309108210789d3d"),   // 13 Lut_Invert
		TEXT("256x16:ced62a14c377f20bccf40a3d6a711661a0c46243"),   // 14 Lut_MonoRed
		TEXT("256x16:4e61278f6675400894e65921b69fe6ceff6ae92c"),   // 15 Lut_MonoBlue
		TEXT("256x16:78f90985b24890f4d79f4b4a667f818f46613eb9"),   // 16 Lut_MonoGreen
	};
	const FOKStudioCatalog& Catalog = FOKStudioCatalog::Get();
	if (Catalog.Filters.Num() == 0)
	{
		UE_LOG(LogTemp, Display, TEXT("OK studio filter lut identity SKIPPED: no filters in the studio catalogue"));
		return true;
	}
	int32 Hashed = 0;
	for (const FOKStudioFilter& F : Catalog.Filters)
	{
		const FString Sha = Mip0Sha(Catalog.FilterLut(F.No));
		UE_LOG(LogTemp, Display, TEXT("OK studio filter lut no=%d file=%s sha=%s"), F.No, *F.File, *Sha);
		if (Sha == TEXT("(none)")) continue;
		++Hashed;
		if (F.No >= 0 && F.No < int32(UE_ARRAY_COUNT(Expected)))
			TestEqual(FString::Printf(TEXT("filter %d (%s) unchanged"), F.No, *F.File), Sha, FString(Expected[F.No]));
		else
			AddError(FString::Printf(TEXT("filter %d is outside the recorded table (%d entries): record it"), F.No, int32(UE_ARRAY_COUNT(Expected))));
	}
	if (Hashed == 0)
	{
		UE_LOG(LogTemp, Display, TEXT("OK studio filter lut identity SKIPPED: the library served no filter LUT"));
		return true;
	}
	UE_LOG(LogTemp, Display, TEXT("OK studio filter lut identity hashed=%d of %d valid=%d"),
		Hashed, Catalog.Filters.Num(), HasAnyErrors() ? 0 : 1);
	return !HasAnyErrors();
}

// The positive control for the converter the display filter borrows (2026-12-08): an identity strip has to come out
// bit-identical to OKNeutralGradeLut(), the table the reader already writes for "no filter". Synthesised, because
// none of the 17 catalogue filters is an identity -- and that is exactly why the split of FilterLut into "load the
// strip" + "strip -> 256x16" was needed: the catalogue-number form cannot be fed anything.
// The arm is in the test rather than beside it: one tap nudged by one step must change the result. Without it,
// "bit-identical" would also pass when both sides are empty, and the arithmetic in between would be unguarded.
// Worked out before building: a 32-step ramp quantised to 8 bits is not exactly linear, so this is not free --
// the interpolated value lands 0.4/255 at worst from the exact 17*R, which rounds to it on all 16 steps.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStudioStripConverter, "OpenKoikatsu.Reader.StudioStripConverter",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStudioStripConverter::RunTest(const FString&)
{
	auto IdentityStrip = []
	{
		FImage Strip;
		Strip.Init(1024, 32, ERawImageFormat::BGRA8, EGammaSpace::sRGB);
		TArrayView64<FColor> Px = Strip.AsBGRA8();
		for (int32 B = 0; B < 32; ++B)
			for (int32 G = 0; G < 32; ++G)
				for (int32 R = 0; R < 32; ++R)
					Px[int64(G) * 1024 + B * 32 + R] = FColor(
						uint8(FMath::RoundToInt(R * 255.f / 31.f)),
						uint8(FMath::RoundToInt(G * 255.f / 31.f)),
						uint8(FMath::RoundToInt(B * 255.f / 31.f)), 255);
		return Strip;
	};

	const FString Neutral = Mip0Sha(OKNeutralGradeLut());
	FImage Strip = IdentityStrip();
	const FString Converted = Mip0Sha(OKColorGradingLutFromSourceStrip(Strip));
	TestEqual(TEXT("an identity strip converts to the neutral LUT, bit for bit"), Converted, Neutral);
	TestNotEqual(TEXT("the neutral LUT is not an empty hash"), Neutral, FString(TEXT("(none)")));

	// Two arms, and the first draft of the first one did not fire -- worth writing down, because the edit had applied:
	// the tap it nudged, (r,g,b) = (5,9,7), is read only at fractional positions, with total weight
	// 0.1333 * 0.2667 * 0.2 = 0.0071, so one step of 1/255 moves the output by 0.007/255 and QuantizeRound eats it.
	// An arm whose effect is below the quantisation is not a weak arm, it is no arm: it cannot tell a broken
	// converter from a working one. So arm A nudges a tap the sampler reads with weight 1 (an exact grid corner,
	// R*31/15 = 0 at R = 0), and arm B nudges a tap that is only ever read fractionally, by enough to clear the
	// rounding (weight 0.4667^3 = 0.102, so 8 steps move it 0.8/255).
	Strip.AsBGRA8()[0].R += 1;   // arm A: (r,g,b) = (0,0,0), weight 1 in the sample at (0,0,0)
	const FString NudgedCorner = Mip0Sha(OKColorGradingLutFromSourceStrip(Strip));
	TestNotEqual(TEXT("arm A: one step at a tap read with weight 1 changes the result"), NudgedCorner, Neutral);

	Strip = IdentityStrip();
	Strip.AsBGRA8()[int64(15) * 1024 + 15 * 32 + 15].R += 8;   // arm B: read only at f = 0.4667 on all three axes
	const FString NudgedInner = Mip0Sha(OKColorGradingLutFromSourceStrip(Strip));
	TestNotEqual(TEXT("arm B: eight steps at an interpolated tap changes the result"), NudgedInner, Neutral);

	// What this control does NOT pin: an identity ramp is invariant under any convex resampling, so matching
	// OKNeutralGradeLut() bit for bit says the indexing, the size, the flags and the rounding are right -- it says
	// nothing about the interpolation weights. Those are guarded by StudioFilterLutIdentity instead: its seventeen
	// inputs are not linear, and its comparison object is what the pre-split code produced.

	// A strip that is not 1024x32 must come back null rather than be read as if it were (the reader's PNG loader
	// does not check the size, so this is the one place that does).
	FImage Wrong;
	Wrong.Init(256, 16, ERawImageFormat::BGRA8, EGammaSpace::sRGB);
	TestNull(TEXT("a 256x16 input is refused"), OKColorGradingLutFromSourceStrip(Wrong));

	UE_LOG(LogTemp, Display, TEXT("OK studio strip converter neutral=%s identity=%s armA=%s armB=%s valid=%d"),
		*Neutral, *Converted, *NudgedCorner, *NudgedInner, HasAnyErrors() ? 0 : 1);
	return !HasAnyErrors();
}
#endif
