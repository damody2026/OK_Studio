#include "../OKEditorLabelsZh.h"
#include "../OKBoneControls.h"
#include "../OKPregnancyPresets.h"
#include "Misc/AutomationTest.h"
#if WITH_DEV_AUTOMATION_TESTS
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKEditorChineseTest,"OpenKoikatsu.Gallery.ChineseSettings",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FOKEditorChineseTest::RunTest(const FString&)
{
 for(const auto& Def:OKBoneControls){bool Chinese=false;for(TCHAR C:FString(Def.Label)){Chinese|=C>=0x3400&&C<=0x9fff;if((C>='a'&&C<='z')||(C>='A'&&C<='W')){AddError(FString(Def.Label));return false;}}if(!Chinese){AddError(TEXT("骨骼設定缺少中文"));return false;}}
 // The presets: the identity the card keeps, and the id of the word on the screen -- never the same thing.
 TSet<FString> Ids;for(const auto& Preset:OKPregnancyPresets){Ids.Add(Preset.LabelId);
  TestNotEqual(TEXT("預設顯示與來源識別碼分開"),FString(Preset.LabelId),FString(Preset.Name));
  TestTrue(TEXT("預設的顯示字是文字表的 id"),FString(Preset.LabelId).StartsWith(TEXT("reader.preg.")));}
 TestEqual(TEXT("所有預設名稱保持唯一"),Ids.Num(),int32(UE_ARRAY_COUNT(OKPregnancyPresets)));
 // The parameter labels come from the text table now, so the test checks what this header decides:
 // which id a name maps to, and the number it keeps on the end. Whether 身高校正 reads that way in a
 // given language is the table's business (Tools/tests/test_reader_text.lua).
 TestEqual(TEXT("同一個名字的不同編號各自成行"),
  OKAnimationParameterLabel(TEXT("height1"),0),OKAnimationParameterLabel(TEXT("height"),0)+TEXT(" 1"));
 TestEqual(TEXT("動畫層時間帶著它的編號"),
  OKAnimationParameterLabel(TEXT("OK.LayerStartTime.7"),0),OKAnimationParameterLabel(TEXT("OK.LayerStartTime"),0)+TEXT(" 7"));
 TestNotEqual(TEXT("不認得的名字有自己的備援字"),
  OKAnimationParameterLabel(TEXT("PluginCustomFloat"),4),OKAnimationParameterLabel(TEXT("PluginCustomFloat"),5));
 return true;
}
#endif
