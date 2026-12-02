#pragma once
#include "KKPreviewActor.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"

// The lens the card reader renders through: the player's view target is the preview actor's StudioCam (a separate
// ACameraActor that ApplyOrbitCamera moves), not the actor's own StudioLens component. The MCP camera action used to
// write projection/ortho_width to StudioLens and read them back from it, so the call "succeeded", the state echoed the
// values, and every screenshot stayed perspective (2026-12-02, Docs/ERROR_LOG.md).
inline UCameraComponent* OKReaderViewLens(const AKKPreviewActor* Actor)
{
	return Actor && Actor->StudioCam ? Actor->StudioCam->GetCameraComponent() : nullptr;
}

// Sets projection ("" keeps it, "orthographic", "perspective") and the ortho width on the view lens. Returns an error
// text when there is no lens to set, so a caller never reports success for a value nothing renders with.
inline FString OKApplyReaderLens(const AKKPreviewActor* Actor, const FString& Projection, double OrthoWidth)
{
	UCameraComponent* Lens = OKReaderViewLens(Actor);
	if (!Lens) return TEXT("No view camera to set projection/ortho_width on");
	if (!Projection.IsEmpty())
		Lens->SetProjectionMode(Projection == TEXT("orthographic") ? ECameraProjectionMode::Orthographic : ECameraProjectionMode::Perspective);
	Lens->SetOrthoWidth(OrthoWidth);
	return FString();
}
