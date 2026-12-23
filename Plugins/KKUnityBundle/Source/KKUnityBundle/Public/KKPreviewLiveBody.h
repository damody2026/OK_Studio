#pragma once
#include "CoreMinimal.h"
// From now on this process's opens leave what they composited the body from, for AKKPreviewActor::SetLiveBody. The card
// reader asks for it; the street does not (it would hold every heroine's body textures).
KKUNITYBUNDLE_API void OKKeepLiveBodies(bool bKeep);
// The colour (RGB, 0..1) with its HSV value moved by By, as ok-extract's ops.rs writes a hair's start and end colour.
KKUNITYBUNDLE_API void OKLiveColourShift(double* Rgb,double By);
// Tests: what her body's materials draw with (AKKPreviewActor::ReadLiveBody).
struct FOKLiveBodyRead { TMap<FString,FLinearColor> Values;TMap<FString,TArray<FColor>> Pixels; };
