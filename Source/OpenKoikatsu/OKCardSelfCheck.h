#pragma once
#include "CoreMinimal.h"
class UOKCharacterController;
// An OK card the reader has just made, opened from itself alone before anyone relies on it (2026-12-24). The conversion
// runs in this process, where what it kept in memory answers what the card does not carry, so it cannot tell itself.
// Done in the background by another program that gives way to this one, one card at a time, with no progress bar; the
// file stays as it is either way, and what it lacks is said in words.
namespace OKCardSelfCheck
{
	/** Game thread. Saved: the notice the save put up; the outcome is added to it. */
	void Begin(UOKCharacterController* Reader,const FString& Card,const FString& Saved);
	/** What the report (FOkSession::CheckOkCard) means on screen; empty for a card not made to stand alone. bLacks: it lacks something. */
	FString Words(const FString& Report,const FString& Card,bool& bLacks);
}