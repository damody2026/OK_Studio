#include "Misc/AutomationTest.h"
#include "KKZipManifest.h"

#if WITH_DEV_AUTOMATION_TESTS

// A manifest's `<guid>n3x7xp.bottom&amp;pantiesg02</guid>` is the GUID `n3x7xp.bottom&pantiesg02` cards name, as
// Sideloader's XDocument reads it (2026-12-02, C065's skirt). FXmlFile decodes attributes, not element text.
// Fails with OK_MANIFEST_UNESCAPE=0 (the reverse test of this guard).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKZipManifestUnescapeTest, "OpenKoikatsu.KKSideloader.ZipManifest.GuidIsXmlUnescaped",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::ClientContext | EAutomationTestFlags::EngineFilter)

bool FKKZipManifestUnescapeTest::RunTest(const FString&)
{
	TestEqual(TEXT("&amp;"), KKZip::XmlUnescape(TEXT("n3x7xp.bottom&amp;pantiesg02")), FString(TEXT("n3x7xp.bottom&pantiesg02")));
	TestEqual(TEXT("&lt; &gt;"), KKZip::XmlUnescape(TEXT("&lt;pokeb.tdi&gt;")), FString(TEXT("<pokeb.tdi>")));
	TestEqual(TEXT("&quot; &apos;"), KKZip::XmlUnescape(TEXT("&quot;a&apos;")), FString(TEXT("\"a'")));
	TestEqual(TEXT("numeric"), KKZip::XmlUnescape(TEXT("a&#38;b&#x26;c")), FString(TEXT("a&b&c")));
	TestEqual(TEXT("plain text unchanged"), KKZip::XmlUnescape(TEXT("com.mod.plain")), FString(TEXT("com.mod.plain")));
	TestEqual(TEXT("unknown entity kept"), KKZip::XmlUnescape(TEXT("a&foo;b & c")), FString(TEXT("a&foo;b & c")));
	return true;
}

#endif
