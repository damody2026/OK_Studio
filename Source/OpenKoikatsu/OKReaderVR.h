#pragma once
#include "CoreMinimal.h"

class APlayerController;
class UOKCharacterController;

// The card reader in VR (-OKVR): its whole flat screen on a board in front of the person. The screen is drawn as it always
// is, into a texture; what a hand does at a pixel of the board is done at the same pixel of the flat screen, with the
// game's own cursor (OKSlateInput), so every control of every page works without being told about VR.
namespace OKReaderVR
{
	// Every frame of the reader. Nothing without -OKVR. bShown: the reader's screen is up (another mode may have it).
	void Tick(APlayerController* Player, bool bShown);
	// Every frame too: the two things the reader draws on the flat window beside its screen. The height ruler stands in the
	// room next to her, real centimetres (AOKHUD draws none in VR); the choice of interface is on the board (Tick), so the
	// window's own is put away.
	void Beside(UOKCharacterController* Reader, bool bShown);
}
