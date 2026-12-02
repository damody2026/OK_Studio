#if OK_RUNTIME_SHARED_MATERIAL_TOOL
// Shader Forge/main_alpha is ZWrite On in Unity: a garment's outer layer hides its own inner layer. The shared
// M_ForgeAlphaTranslucent writes no depth, so a part with both opaque and see-through texels draws its inner layer over
// the outer one (C056's drape, 2026-12-02). M_ForgeAlphaTranslucent_Depth is that parent's own graph made masked on the
// program's alpha, keeping texels at 1 (Unity's alpha byte 255; clip 254.5/255): drawn as the part's overlay material it
// writes depth (and colour) for the opaque texels before the translucent pass draws every texel at that depth.
//
// A copy of the translucent parent, not M_ForgeAlphaMasked: that one returns alpha 1 (opaque families never cut on the
// program's alpha), and each parent clips on its own __OK_RuntimeMaterialFamily, which the translucent instance's values
// (copied onto the depth pass, KKRuntimeSharedMaterial.cpp OKCreateForgeAlphaDepthPass) carry as ForgeAlphaTranslucent's.
// Added beside the root's parents, as the _Fg ones: a root without it simply has no depth pass.
//
//   UnrealEditor-Cmd RuntimeMaterialBake.uproject -run=GpuPoseAudit -PrepareForgeAlphaDepthMaterial -AssetRoot=<Content>
//     -MaterialRoot=/Game/IndependentResources/RuntimeMaterials/<root> -Output=<report.json>
#include "KKRuntimeSharedMaterial.h"
#include "Materials/Material.h"
#include "Materials/MaterialExpressionCustom.h"
#include "Materials/MaterialExpressionMultiply.h"
#include "UObject/SavePackage.h"
#include "UObject/StrongObjectPtr.h"
#include "Misc/FileHelper.h"
#include "Misc/PackageName.h"
#include "Json.h"
#include "MaterialShared.h"

// -SourceName=<parent>: another copy of it, <parent>_Depth (the 1-on-1 scene's M_ForgeAlphaTranslucent_Bias under the bias
// root: its world position offset toward the camera comes along with the graph, so the pass lies exactly on the part).
bool PrepareForgeAlphaDepthMaterial(const FString& AssetRoot,const FString& Root,const FString& Output,const FString& SourceName){
 if(!Root.StartsWith(TEXT("/Game/IndependentResources/RuntimeMaterials/"))||!FPackageName::IsValidLongPackageName(Root))return false;
 FPackageName::RegisterMountPoint(TEXT("/Game/"),FPaths::ConvertRelativePathToFull(AssetRoot)/TEXT(""));
 auto Report=MakeShared<FJsonObject>();Report->SetStringField(TEXT("root"),Root);
 auto Finish=[&](bool Made){Report->SetBoolField(TEXT("passed"),true);Report->SetBoolField(TEXT("made"),Made);
  FString Text;FJsonSerializer::Serialize(Report,TJsonWriterFactory<>::Create(&Text));return FFileHelper::SaveStringToFile(Text,*Output);};
 const FString Source=SourceName.IsEmpty()?OKRuntimeSharedMaterialParentName(EKKRuntimeMaterialRecipe::ForgeAlphaTranslucent):SourceName;
 const FString Name=SourceName.IsEmpty()?OKForgeAlphaDepthParentName():SourceName+TEXT("_Depth"),Path=Root/Name;
 const FString File=FPackageName::LongPackageNameToFilename(Path,FPackageName::GetAssetPackageExtension());
 Report->SetStringField(TEXT("material"),Path);
 if(IFileManager::Get().FileExists(*File)){UE_LOG(LogTemp,Display,TEXT("%s exists, kept"),*File);return Finish(false);}
 auto* Parent=LoadObject<UMaterial>(nullptr,*(Root/Source+TEXT(".")+Source));
 if(!Parent){UE_LOG(LogTemp,Error,TEXT("Alpha depth source parent missing: %s"),*(Root/Source));return false;}
 if(!IsTranslucentBlendMode(Parent->BlendMode)){UE_LOG(LogTemp,Error,TEXT("%s is not translucent"),*Source);return false;}
 TStrongObjectPtr<UMaterial> Mat(DuplicateObject<UMaterial>(Parent,CreatePackage(*Path),*Name));Mat->SetFlags(RF_Public|RF_Standalone);
 auto* Ed=Mat->GetEditorOnlyData();UMaterialExpression* Program=nullptr;
 // The family program: the emissive input, either directly or through the draw-order depth test's multiply
 // (OKAddUnityTranslucentDepthTest), whose opacity node takes the same program.
 if(Ed->EmissiveColor.Expression&&Ed->Opacity.Expression==Ed->EmissiveColor.Expression)Program=Ed->EmissiveColor.Expression;
 else if(const auto* Mul=Cast<UMaterialExpressionMultiply>(Ed->EmissiveColor.Expression)){
  if(const auto* DepthTest=Cast<UMaterialExpressionCustom>(Ed->Opacity.Expression))
   for(const FCustomInput& In:DepthTest->Inputs)if(In.InputName==TEXT("Opacity")&&Mul->A.Expression&&Mul->A.Expression==In.Input.Expression){Program=Mul->A.Expression;break;}
 }
 if(!Program){UE_LOG(LogTemp,Error,TEXT("%s: emissive / opacity are not one program"),*Source);return false;}
 // The draw-order test reads custom depth, which an opaque-pass material cannot: the program goes straight to the outputs.
 Ed->EmissiveColor.Expression=Program;Ed->EmissiveColor.OutputIndex=0;Ed->EmissiveColor.SetMask(1,1,1,1,0);
 Ed->OpacityMask.Expression=Program;Ed->OpacityMask.OutputIndex=0;Ed->OpacityMask.SetMask(1,0,0,0,1);
 Ed->Opacity.Expression=nullptr;
 Mat->BlendMode=BLEND_Masked;Mat->OpacityMaskClipValue=254.5f/255.f;Mat->AllowTranslucentCustomDepthWrites=false;
 Mat->UpdateCachedExpressionData();Mat->PostEditChange();Mat->CacheShaders(EMaterialShaderPrecompileMode::Synchronous);
 if(auto* Pending=Mat->GetMaterialResource(GMaxRHIShaderPlatform))Pending->FinishCompilation();
 const FMaterialResource* Resource=Mat->GetMaterialResource(GMaxRHIShaderPlatform);
 if(!Resource||!Resource->GetCompileErrors().IsEmpty()||!Resource->GetGameThreadShaderMap()){if(Resource)for(const FString& E:Resource->GetCompileErrors())UE_LOG(LogTemp,Error,TEXT("%s: %s"),*Name,*E);UE_LOG(LogTemp,Error,TEXT("%s did not compile"),*Name);return false;}
 FSavePackageArgs Args;Args.TopLevelFlags=RF_Public|RF_Standalone;if(!UPackage::SavePackage(Mat->GetOutermost(),Mat.Get(),*File,Args))return false;
 UE_LOG(LogTemp,Display,TEXT("Alpha depth parent %s"),*File);
 return Finish(true);
}
#endif
