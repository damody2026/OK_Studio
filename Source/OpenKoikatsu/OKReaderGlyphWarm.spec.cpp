#include "OKReaderGlyphWarm.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

// The characters the reader warms: every character of its tables once, printable ASCII always, no control
// characters, a character outside the BMP as one code point. Reverse: drop the surrogate join -- 😀 comes out as
// two halves and the last assertion goes red.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKReaderGlyphWarmCodepoints,
    "OpenKoikatsu.Reader.GlyphWarmTakesEachCharacterOnce",
    EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)

bool FOKReaderGlyphWarmCodepoints::RunTest(const FString&)
{
    const TArray<uint32> C = OKReaderGlyphWarmCodepoints(FString(TEXT("title = \"读卡器 读卡\"\n\tx\r")) + FString(TEXT("\xD83D\xDE00")));
    TestTrue(TEXT("ASCII is always there"), C.Contains(uint32('A')) && C.Contains(uint32('~')) && C.Contains(uint32(' ')));
    TestTrue(TEXT("the table's own characters"), C.Contains(0x8BFBu) && C.Contains(0x5361u) && C.Contains(0x5668u));
    TestFalse(TEXT("no control characters"), C.Contains(uint32('\n')) || C.Contains(uint32('\t')) || C.Contains(uint32('\r')));
    TestEqual(TEXT("each once: 95 ASCII + 读 卡 器 + one emoji"), C.Num(), 95 + 3 + 1);
    TestTrue(TEXT("a character outside the BMP is one code point"), C.Contains(0x1F600u) && !C.Contains(0xD83Du));
    return true;
}
#endif
