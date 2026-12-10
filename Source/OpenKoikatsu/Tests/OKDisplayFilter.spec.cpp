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
#include "../OKCharacterController.h"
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
// A count that says what it counted when it fails. These assertions are text-over-source, which is a fragile
// family (an unrelated refactor reddens or greens them, and a bare "expected 1, was 2" does not say what moved).
// Where the property can be read off the code's *shape* instead, it is -- see the guard checks below; where it
// cannot, at least the failure names the needle and both numbers.
FString Counted(const FString& Needle, int32 Got, int32 Want)
{
	return FString::Printf(TEXT("%s appears %d time(s), expected %d"), *Needle, Got, Want);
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

	// 1. The grade is written in two named places since the 2026-12-11 F-line integration (992115d8a):
	//    ApplyDisplayFilterTexture (what the user picked) and SetupStudioView's fallback (the shipped
	//    default KKS saturation LUT). The two trees had one each and they are not the same thing. So the
	//    property is no longer "written once" -- it is "the fallback cannot overrule the user's choice",
	//    which is read off the shape below rather than from this count.
	const int32 Writes = Count(Code, TEXT("bOverride_ColorGradingLUT"));
	TestEqual(*Counted(TEXT("bOverride_ColorGradingLUT"), Writes, 2), Writes, 2);
	// The shape: the fallback write sits inside `else if (!ApplyRememberedDisplayFilter(`, so a remembered
	// filter short-circuits it. Behaviour, not spelling: renaming the LUT field or the env var leaves this
	// standing, and deleting the guard fails it.
	const int32 FallbackGuard = Count(Code, TEXT("else if (!ApplyRememberedDisplayFilter("));
	TestEqual(*Counted(TEXT("else if (!ApplyRememberedDisplayFilter("), FallbackGuard, 1), FallbackGuard, 1);
	// Named, not one magic total: three functions, and which number moved says which one drifted. A3 split the
	// writer in two (a LUT can now arrive as a texture, because the Studio filters are converted by OKStudio
	// and this module cannot call it), and SetupStudioView calls neither directly any more -- it calls the
	// helper that re-applies whichever was remembered, so the texture form cannot be forgotten in one branch.
	const int32 Calls = Count(Code, TEXT("ApplyDisplayFilter("));				// definition + SetDisplayFilter x2 + the helper
	const int32 TextureCalls = Count(Code, TEXT("ApplyDisplayFilterTexture("));	// definition + the path form + SetDisplayFilterTexture x2 + the helper
	const int32 RememberedCalls = Count(Code, TEXT("ApplyRememberedDisplayFilter("));	// definition + SetupStudioView x2
	TestEqual(TEXT("the path form: defined once, called by SetDisplayFilter and the helper"), Calls, 4);
	TestEqual(TEXT("the texture form: defined once, called by the path form, SetDisplayFilterTexture and the helper"), TextureCalls, 5);
	TestEqual(TEXT("SetupStudioView goes through the remembered-filter helper, both branches"), RememberedCalls, 3);

	// 2. The filename is spelled in the header (DefaultDisplayFilterPath) and, since the integration, once
	//    more in the Studio fallback -- that path is the shipped default, not the user's choice, and it is
	//    the only other spelling allowed. More than one here means a third place learned the filename.
	const int32 PathInCode = Count(Code, TEXT("KKSDefaultSaturationLUT16"));
	TestEqual(*Counted(TEXT("KKSDefaultSaturationLUT16 (in code)"), PathInCode, 1), PathInCode, 1);
	TestTrue(TEXT("but its prose still does, so the comment stripping is load-bearing"),
		Count(Cpp, TEXT("KKSDefaultSaturationLUT16")) > 0);
	TestEqual(TEXT("the header names it once"), Count(StripComments(Header), TEXT("KKSDefaultSaturationLUT16")), 1);

	// 3. OK_NO_LUT is read in two named places: inside ApplyDisplayFilterTexture (every user path reaches
	//    it) and in SetupStudioView's arm, which logs "OK arm OK_NO_LUT=1" and skips the fallback. One
	//    read per *write site*, so neither site can apply a grade the arm asked to take out.
	//    Counting the bare name is NOT the ruler: StripComments keeps string literals, so the arm's own log
	//    line ("OK arm OK_NO_LUT=1: ...") is a third occurrence that means nothing. Count the *read sites*.
	//    (This is how the first version of this check failed: "appears 3 time(s), expected 2" -- and the
	//    number pointed at a log message, not at a path that could forget the hatch.)
	TestEqual(*Counted(TEXT("GetEnvironmentVariable(TEXT(\"OK_NO_LUT\"))"),
		Count(Code, TEXT("GetEnvironmentVariable(TEXT(\"OK_NO_LUT\"))")), 2),
		Count(Code, TEXT("GetEnvironmentVariable(TEXT(\"OK_NO_LUT\"))")), 2);

	UE_LOG(LogTemp, Display, TEXT("OK display filter one path writes=%d calls=%d texture=%d remembered=%d cpp_bytes=%d code_bytes=%d valid=%d"),
		Writes, Calls, TextureCalls, RememberedCalls, Cpp.Len(), Code.Len(), HasAnyErrors() ? 0 : 1);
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
		TEXT("filter_default"), TEXT("filter_custom"), TEXT("filter_tip"), TEXT("filter_pick"),
		// A3: the group word in front of the 原作 names -- the names themselves are identity, composed outside the
		// message (see 4 below); and the two sentences a dropped key shows, because a fallback nobody can read is a
		// fallback nobody knows about.
		TEXT("filter_studio_group"), TEXT("filter_missing"), TEXT("filter_bad_size") };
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
	TestEqual(TEXT("ten ids in three languages"), Found, 30);

	// 4. Identity does not go through the words layer. Measured 2026-12-08, and the reason this is a gate and not a
	// comment: ok-rules locale.rs:434 passes any ICU argument whose KEY CONTAINS "name" through tr::script_name
	// (zhconv), on purpose, so a card named in one script reads naturally on a UI in the other. The first A3 draft
	// handed the filter name in as {name}; zh-TW then drew 「原作濾鏡 · 晝」 for a filter the 原作 calls 昼 -- a name it
	// never had, and one a search for 昼 does not find. So the row is composed as OKReaderT(group) + name, and no
	// argument in this panel is called "name". The compiler cannot see either property.
	TestEqual(TEXT("no ICU argument here is called \"name\""), Count(PanelCode, TEXT("OKReaderArgs(TEXT(\"name\")")), 0);
	TestEqual(TEXT("the group word is a plain lookup"), Count(PanelCode, TEXT("OKReaderT(TEXT(\"reader.light.filter_studio_group\"))")), 1);
	TestEqual(TEXT("and no message is built from it"), Count(PanelCode, TEXT("OKReaderMsg(TEXT(\"reader.light.filter_studio_group\")")), 0);

	UE_LOG(LogTemp, Display, TEXT("OK display filter panel grades=%d hands=%d generators=%d ids=%d of 30 panel_bytes=%d code_bytes=%d valid=%d"),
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
/** One table for both tests below (the hashes, in filter-number order). */
const TCHAR* const ExpectedFilterSha[] = {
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
		if (F.No >= 0 && F.No < int32(UE_ARRAY_COUNT(ExpectedFilterSha)))
			TestEqual(FString::Printf(TEXT("filter %d (%s) unchanged"), F.No, *F.File), Sha, FString(ExpectedFilterSha[F.No]));
		else
			AddError(FString::Printf(TEXT("filter %d is outside the recorded table (%d entries): record it"), F.No, int32(UE_ARRAY_COUNT(ExpectedFilterSha))));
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

// The key the panel keeps is studio:<no>, and the row the player sees is a different thing entirely. What has to
// hold is the pairing: the LUT a key resolves to must be the one recorded for that number -- an off-by-one in the
// parsing, or a row list and a key list that drifted apart, both come out as "a filter, just not that one", and no
// screenshot of seventeen pictures would say which. So this is seventeen hashes and two pictures (the pictures are
// taken by hand: Lut_Invert as the activity control, Lut_Flat as the subtle one).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStudioFilterKeys, "OpenKoikatsu.Reader.StudioFilterKeys",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStudioFilterKeys::RunTest(const FString&)
{
	// Not a Studio key at all: these must not resolve to filter 0 (昼). "studio:" on its own would, if the
	// parsing used Atoi without asking whether there were digits.
	for (const TCHAR* Key : { TEXT(""), TEXT("default"), TEXT("custom"), TEXT("C:/x.png"), TEXT("studio:"), TEXT("studio:x"), TEXT("studio:-1x") })
	{
		TestEqual(FString::Printf(TEXT("%s is not a studio filter key"), Key), UOKCharacterController::StudioFilterNoForKey(Key), int32(INDEX_NONE));
		TestNull(FString::Printf(TEXT("%s resolves to no LUT"), Key), UOKCharacterController::StudioFilterLutForKey(Key));
	}

	const FOKStudioCatalog& Catalog = FOKStudioCatalog::Get();
	if (Catalog.Filters.Num() == 0)
	{
		UE_LOG(LogTemp, Display, TEXT("OK studio filter keys SKIPPED: no filters in the studio catalogue"));
		return !HasAnyErrors();
	}
	int32 Paired = 0;
	for (const FOKStudioFilter& F : Catalog.Filters)
	{
		const FString Key = FString(UOKCharacterController::StudioFilterKeyPrefix) + FString::FromInt(F.No);
		TestEqual(FString::Printf(TEXT("%s parses back to %d"), *Key, F.No), UOKCharacterController::StudioFilterNoForKey(Key), F.No);
		UTexture* Lut = UOKCharacterController::StudioFilterLutForKey(Key);
		const FString Sha = Mip0Sha(Lut);
		if (Sha == TEXT("(none)")) continue;
		++Paired;
		if (F.No >= 0 && F.No < int32(UE_ARRAY_COUNT(ExpectedFilterSha)))
			TestEqual(FString::Printf(TEXT("%s resolves to filter %d (%s)"), *Key, F.No, *F.File), Sha, FString(ExpectedFilterSha[F.No]));
	}
	if (Paired == 0)
	{
		UE_LOG(LogTemp, Display, TEXT("OK studio filter keys SKIPPED: the library served no filter LUT"));
		return !HasAnyErrors();
	}
	UE_LOG(LogTemp, Display, TEXT("OK studio filter keys paired=%d of %d valid=%d"),
		Paired, Catalog.Filters.Num(), HasAnyErrors() ? 0 : 1);
	return !HasAnyErrors();
}
// What the coordinator actually asked for, and it is not the same assertion as the one above: not "the key
// resolves to the catalogue's LUT" but "the LUT THE POST PROCESS GOT is the catalogue's". Those differ exactly
// where a defect would live -- the panel resolving one filter and the actor writing another, or the write going
// to the camera and not to the volume. Seventeen pictures would also answer it; seventeen hashes answer it
// without a renderer, and a picture of two similar LUTs is the same picture.
// The boundary, because it is the kind that gets forgotten: this hash guards THE TABLE HANDED IN, not what
// the picture looks like. Anything after the write -- a recipe that does not read ColorGradingLUT, a second
// post process blended over this one, an intensity somewhere else -- passes this gate untouched. Same family
// as "bound into a cbuffer is not the same as the shader reading it". The picture half is two shots and a
// diff, and it was measured by hand on 2026-12-08 for two of the seventeen (Lut_Invert mean 71.960 against a
// floor of 0.089, Lut_Flat 1.762); nothing here re-measures it.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStudioFilterReachesPostProcess, "OpenKoikatsu.Reader.StudioFilterReachesPostProcess",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStudioFilterReachesPostProcess::RunTest(const FString&)
{
	// The seventeen hashes must be seventeen, or "every post process got filter 0" would pass row by row.
	TSet<FString> Distinct;
	for (const TCHAR* Sha : ExpectedFilterSha) Distinct.Add(Sha);
	TestEqual(TEXT("the expected hashes are all different"), Distinct.Num(), int32(UE_ARRAY_COUNT(ExpectedFilterSha)));

	const auto Values = UWorld::InitializationValues().AllowAudioPlayback(false).CreateNavigation(false).CreateAISystem(false);
	UWorld* World = UWorld::CreateWorld(EWorldType::Game, false, NAME_None, nullptr, true, ERHIFeatureLevel::Num, &Values);
	GEngine->CreateNewWorldContext(EWorldType::Game).SetCurrentWorld(World);
	AKKPreviewActor* Actor = World->SpawnActor<AKKPreviewActor>();
	if (!Actor) { AddError(TEXT("no preview actor")); return false; }
	Actor->SetupStudioView();   // this is what makes the post processes there is anything to write to

	const FOKStudioCatalog& Catalog = FOKStudioCatalog::Get();
	int32 Checked = 0, Wrote = 0;
	for (const FOKStudioFilter& F : Catalog.Filters)
	{
		if (F.No < 0 || F.No >= int32(UE_ARRAY_COUNT(ExpectedFilterSha))) continue;
		const FString Key = FString(UOKCharacterController::StudioFilterKeyPrefix) + FString::FromInt(F.No);
		UTexture* Lut = UOKCharacterController::StudioFilterLutForKey(Key);
		if (!Lut) continue;   // no library on this machine: the SKIPPED line below says so
		const int32 N = Actor->SetDisplayFilterTexture(Lut, Key, 1.f);
		Wrote += N;
		TestTrue(FString::Printf(TEXT("%s was written to at least one post process"), *Key), N > 0);
		int32 Seen = 0;
		for (TActorIterator<APostProcessVolume> It(World); It; ++It)
		{
			if (!It->ActorHasTag(TEXT("OKStudioPostProcess"))) continue;   // the map's own volumes are not ours
			++Seen;
			TestTrue(FString::Printf(TEXT("%s: the volume overrides the LUT"), *Key), It->Settings.bOverride_ColorGradingLUT);
			TestEqual(FString::Printf(TEXT("%s: the volume got filter %d (%s)"), *Key, F.No, *F.File),
				Mip0Sha(It->Settings.ColorGradingLUT), FString(ExpectedFilterSha[F.No]));
			TestEqual(FString::Printf(TEXT("%s: at full strength"), *Key), It->Settings.ColorGradingIntensity, 1.f);
		}
		TestEqual(FString::Printf(TEXT("%s: one of our volumes to check"), *Key), Seen, 1);
		++Checked;
	}
	// Braces, because UE_LOG is a block: an if/else over two of them does not compile (C2181).
	if (Checked == 0)
	{
		UE_LOG(LogTemp, Display, TEXT("OK studio filter reach SKIPPED: the library served no filter LUT"));
	}
	else
	{
		UE_LOG(LogTemp, Display, TEXT("OK studio filter reach checked=%d of %d wrote=%d distinct=%d valid=%d"),
			Checked, Catalog.Filters.Num(), Wrote, Distinct.Num(), HasAnyErrors() ? 0 : 1);
	}

	GEngine->DestroyWorldContext(World);
	World->DestroyWorld(false);
	return !HasAnyErrors();
}
#endif
