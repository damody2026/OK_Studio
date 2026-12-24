#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "Widgets/SWidget.h"
#include "OKVR.h"
#include "OKVRPanel.generated.h"

class UWidgetComponent;

// A Slate widget on a board in the world. A hand that points at it is its mouse (each hand a user of its own: the OS cursor
// and the keyboard focus are not touched): the trigger is the left button, the stick up and down the wheel.
UCLASS(NotBlueprintable, Transient)
class OKVR_API AOKVRPanel : public AActor
{
	GENERATED_BODY()
public:
	AOKVRPanel();
	// Pixels: the size the widget is laid out at. WidthCm: how wide the board is.
	static AOKVRPanel* Open(UWorld* World, const TSharedRef<SWidget>& Widget, const FIntPoint& Pixels, float WidthCm);

	// Once, in front of the person and facing them; it does not go along with the head (sickening). It stays in the room: a
	// person moved elsewhere (StandAt, TurnBy) finds it in the same place about them. StayInWorld: where it is in the world
	// instead, a shop's board.
	void PlaceInFront(float DistanceCm = 130.f, float BelowEyesCm = 15.f);
	void StayInWorld() { bInRoom = false; }
	// At a place in the world and nowhere else, wherever the person goes. Facing: the way its front looks; without it, towards
	// the person's head as they stand now, upright.
	void PlaceAt(const FVector& Where, const FRotator& Facing);
	void PlaceAt(const FVector& Where);
	// Put there again whenever they have turned more than this away from it; 0: never.
	void FollowBeyond(float Degrees) { FollowDegrees = Degrees; }
	// On a hand, like something held; Offset from the hand, X forward.
	void HoldIn(OKVR::EHand Hand, const FTransform& Offset);
	void LetGo() { bHeld = false; }
	// Taken by a hand's grip and carried (a person puts every board where they like it; not one that is held in a hand).
	bool CanCarry() const { return !bHeld && bShown; }
	void CarryTo(const FTransform& Where);
	// Goes after this frame: safe from a button on the board itself.
	void Leave();
	// For a board that is a picture of another screen: whether a text box is being typed in there, and the keys for it
	// ('\b' back, '\r' enter). A Slate text box on the board needs neither.
	TFunction<bool()> WantsKeys;
	TFunction<void(TCHAR)> OnKey;

	// Shown or not. The scenes sweep the world when they start and hide every actor of it, so an actor's own hidden flag does
	// not last on a board: this is what counts.
	void Show(bool bOn) { bShown = bOn; }
	bool Shown() const { return bShown; }

	// Where the ray meets the board: the widget's pixels, and how far.
	bool Hit(const FVector& From, const FVector& Along, FVector2D& Pixel, float& Distance) const;
	// The pixel of the board a place in the world is seen behind, from the head: what is drawn there lies over it, and a
	// hand pointing there means it. False: not behind the board's plane. The pixel may be off the board.
	bool SeenThrough(const FVector& World, FVector2D& Pixel) const;
	const FIntPoint& PixelSize() const { return Pixels; }
	UWidgetComponent* Board() const { return Widget; }

	virtual void Tick(float DeltaSeconds) override;
	UFUNCTION() void PadGone(AActor* Gone);	// OKVRNumberPad.cpp
private:
	UPROPERTY() TObjectPtr<UWidgetComponent> Widget;
	FIntPoint Pixels = FIntPoint(100, 100);
	float FollowDegrees = 0.f, Distance = 130.f, Below = 15.f;
	bool bShown = true, bHeld = false, bPlaced = false, bInRoom = true;
	FTransform InRoom;
	OKVR::EHand HeldBy = OKVR::EHand::Left;
	FTransform HeldAt;
};
