#include "Misc/AutomationTest.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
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
	// Two call sites plus the definition.
	TestEqual(TEXT("both branches call it, and it is defined once"), Calls, 3);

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
#endif
