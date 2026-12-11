#include "KKRuntimeSharedMaterial.h"
#include "KKRuntimeMaterial.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"

// **Where a body's `_linetexon` is lost.** The extract writes 0 for the body (the line belongs to the
// original's composite, not to its renderer) and `OKDescribeRuntimeMaterialPart` puts it in the part as
// `_LineTexOn` (KKRuntimeMaterial.cpp's `Scalar(TEXT("_LineTexOn"),V.line_tex_on)`), while the shader families
// declare the uniform as `_linetexon` with a **declared default of 1**. The card reader measured every body MID
// at 1 after the extract wrote 0 (B line, 2026-12-11), so the value is lost between the part and the binding --
// and the only two candidates are the name's case and the default.
//
// This test asks the binding directly: a part that carries `_LineTexOn` 0 must bind `_linetexon` 0. It needs no
// reader, no card and no RHI. If it reports 1, the part's value never reaches the uniform and the fix belongs
// here, not in the extract.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKLineTexOnDeliveryTest,"OpenKoikatsu.Runtime.LineTexOn.Delivery",
    EAutomationTestFlags::EditorContext|EAutomationTestFlags::ClientContext|EAutomationTestFlags::EngineFilter)
bool FOKLineTexOnDeliveryTest::RunTest(const FString&)
{
    // The body's own family: the reader reports `shader_kind=0` and a KKUTS shader for `o_body_a`.
    FKKRuntimeMaterialPart Part;Part.ShaderKind=0;Part.Blend=TEXT("opaque");Part.Role=TEXT("body");
    Part.SourceMetadataJson=TEXT("{\"schema\":1,\"material\":{\"shader\":\"KKUTS\",\"keywords\":[]}}");
    const auto Recipe=OKRuntimeSharedMaterialRecipe(Part);
    if(!TestEqual(TEXT("KKUTS body resolves its recipe"),int32(Recipe),int32(EKKRuntimeMaterialRecipe::KKUTS)))return false;

    const FKKRuntimeShaderLayout* Layout=OKRuntimeSharedMaterialLayout(Recipe);
    if(!TestNotNull(TEXT("KKUTS layout"),Layout))return false;
    const FKKRuntimeShaderUniform* Flag=Layout->Uniforms.FindByPredicate([](const FKKRuntimeShaderUniform& U)
        { return U.Name.Equals(TEXT("_linetexon"),ESearchCase::CaseSensitive); });
    if(!TestNotNull(TEXT("KKUTS declares _linetexon (lowercase)"),Flag))return false;
    // The default is what wins when nothing is sent, and it is why "stop writing the key" is not a way to turn
    // the pass off: absent means on.
    TestEqual(TEXT("declared default is 1 (absent means the line is drawn)"),Flag->Default.R,1.f);

    const auto Bound=[this,&Part](float Sent,float& Out)->bool
    {
        Part.Values.Add(TEXT("_LineTexOn"),FVector4f(Sent,0,0,0));
        FKKRuntimeMaterialScene Scene;FKKRuntimeMaterialBinding Binding;FString Error;
        if(!TestTrue(*FString::Printf(TEXT("binds with _LineTexOn %g: %s"),Sent,*Error),
            OKPrepareRuntimeSharedMaterialBinding(Part,Scene,Binding,Error)))return false;
        const float* Value=Binding.Scalars.Find(FName(TEXT("_linetexon")));
        if(!TestNotNull(TEXT("_linetexon is bound"),Value))return false;
        Out=*Value;return true;
    };

    float Off=-1.f;
    if(Bound(0.f,Off))
    {
        TestEqual(TEXT("a part sending _LineTexOn 0 binds _linetexon 0 (the body's line pass is off)"),Off,0.f);
    }
    // Control, so a pass cannot come from the binding ignoring the part and the default happening to agree:
    // sending 1 must bind 1, and sending 0 must not.
    float On=-1.f;
    if(Bound(1.f,On))
    {
        TestEqual(TEXT("control: a part sending 1 binds 1"),On,1.f);
    }
    return !HasAnyErrors();
}

#endif
