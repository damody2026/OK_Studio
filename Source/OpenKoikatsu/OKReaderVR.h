#pragma once
#include "CoreMinimal.h"

class APlayerController;

// The card reader in VR (-OKVR): its whole flat screen on a board in front of the person. The screen is drawn as it always
// is, into a texture; what a hand does at a pixel of the board is done at the same pixel of the flat screen, with the
// game's own cursor (OKSlateInput), so every control of every page works without being told about VR.
namespace OKReaderVR
{
	// Every frame of the reader. Nothing without -OKVR. bShown: the reader's screen is up (another mode may have it).
	void Tick(APlayerController* Player, bool bShown);
}
