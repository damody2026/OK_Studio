#pragma once

#include "CoreMinimal.h"
#include "Camera/CameraModifier.h"
#include "OKViewCenterModifier.generated.h"

// Moves the picture, not the camera: an off-centre projection that puts the middle of the view in the middle of the part of
// the window the reader's panels leave open (UOKReaderScreen::ViewSpan), for a UI set that asks (FStyle::bCenterInView).
// The orbit still turns about her and the framing distance is unchanged; only where the image lands on screen moves.
// Clicks into the 3D view, the HUD's height ruler and DeprojectScreenToWorld all use the same projection.
UCLASS()
class OPENKOIKATSU_API UOKViewCenterModifier : public UCameraModifier
{
	GENERATED_BODY()
public:
	virtual bool ModifyCamera(float DeltaTime, FMinimalViewInfo& InOutPOV) override;
	// Put one on this player's camera manager, once.
	static void Install(APlayerController* Player);
};
