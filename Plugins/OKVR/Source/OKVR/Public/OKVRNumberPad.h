#pragma once
#include "CoreMinimal.h"

class AOKVRPanel;

// Digits on a board, for the number boxes of a flat screen that a hand cannot type in.
namespace OKVR
{
	struct FNumberPad
	{
		FText Title;			// what the number is, in the player's language; the pad has no words of its own
		double Value = 0.;		// shown first; the first digit pressed replaces it
		double Min = 0., Max = 1e9;	// a negative Min gives a sign key; OK is off while the number is outside
		int32 Decimals = 0;		// more than 0 gives a point key
		TFunction<void(double)> OnDone;	// hold what they use weakly: the scene may be gone by then
		TFunction<void()> OnCancel;	// also when another pad is opened over it, or its world goes
	};
	// In front of the person, within reach and nearer than the boards behind it. One at a time. Null: no VR here.
	OKVR_API AOKVRPanel* OpenNumberPad(UWorld* World, FNumberPad Pad);
	OKVR_API void CloseNumberPad();
}
