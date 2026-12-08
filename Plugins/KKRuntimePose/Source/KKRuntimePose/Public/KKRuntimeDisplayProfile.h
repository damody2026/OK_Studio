#pragma once
#include "CoreMinimal.h"
#include "KKRuntimeSharedMaterial.h"
class UTexture2D;
struct FPostProcessSettings;
// Scene preferences independent of character/APNG source data.
KKRUNTIMEPOSE_API bool OKCharacterDisplayShadowsEnabled();
// Character maker lighting from ChaShader / Manager.Character, not Studio.
// _ShadowDepth stays in the session's Studio encoding; the binder restores
// GraphicData.shadowDepth. Does not change EnableShadows.
KKRUNTIMEPOSE_API void OKApplyCharacterMakerLighting(FKKRuntimeMaterialScene& Scene);
KKRUNTIMEPOSE_API FString OKCharacterDisplayRampPath();
// The same authored display LUT as CardReader. No card-specific correction.
KKRUNTIMEPOSE_API UTexture2D* OKLoadRuntimeDisplayLUT(const FString& Path,FString& Error);
// The neutral (identity) colour LUT, 256x16 and sRGB=false, as a post process's ColorGradingLUT wants it.
// It is what "no filter" has to write: a null LUT is rejected by SceneView's IF_PP and a ColorGradingIntensity
// of 0 leaves any other post process's blend standing, so neither of those clears an earlier grade
// (OKSceneDocument.cpp:2458-2461). One generator for every module: OKStudioIdentityGradeLut() forwards here.
KKRUNTIMEPOSE_API UTexture2D* OKNeutralGradeLut();
KKRUNTIMEPOSE_API void OKApplyRuntimeDisplayProfile(FPostProcessSettings& Settings,UTexture2D* LUT);
