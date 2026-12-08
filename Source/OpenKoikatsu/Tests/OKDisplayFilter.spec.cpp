#include "Misc/AutomationTest.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "KKPreviewActor.h"
#include "Engine/PostProcessVolume.h"
#include "EngineUtils.h"
#include "Engine/Engine.h"
#include "Engine/World.h"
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
#endif
