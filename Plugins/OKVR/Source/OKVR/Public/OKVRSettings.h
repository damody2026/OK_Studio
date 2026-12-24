#pragma once
#include "CoreMinimal.h"
#include "OKVR.h"
class AOKVRPanel;

// What a person sets once for VR, in whatever mode: kept in GameUserSettings.ini, on a board of their own (hold the menu
// button, or OpenSettings), and as console variables a control channel reads and writes:
//   ok.VR.Canvas 0.5..2     pixels to an eye, each way, of what the headset asks for
//   ok.VR.Light 0|1         no ambient occlusion, glow, reflections; the cheapest anti-aliasing
//   ok.VR.Seated 0|1        their eyes are lifted to ok.VR.EyeHeight (cm) above the floor the scene gives them
//   ok.VR.LeftHanded 0|1    see Main()
namespace OKVR
{
	struct FSettings
	{
		float Canvas = 1.f, EyeHeight = 160.f;
		bool bLight = false, bSeated = false, bLeftHanded = false;
	};
	OKVR_API FSettings Settings();
	OKVR_API void SetSettings(const FSettings& New);

	// The hand a scene gives its main use to (point, choose), and the one that holds things.
	OKVR_API EHand Main();
	OKVR_API EHand Other();

	OKVR_API AOKVRPanel* OpenSettings(UWorld* World);
	// The base's own words ("vr.canvas", ...) in the player's language: a mode gives its text table's look-up. Until one does,
	// the ids show.
	OKVR_API void SetWords(TFunction<FString(const FString& Id)> LookUp);
	OKVR_API FString Word(const TCHAR* Id);

	// Letters on a board for whatever text box was pressed: opens by itself when a hand presses one on a board, goes when it is
	// left. For a board that draws no Slate box of its own, see AOKVRPanel::WantsKeys.
	OKVR_API AOKVRPanel* OpenKeyboard(UWorld* World, EHand For, AOKVRPanel* Of);
	OKVR_API void CloseKeyboard();
}
