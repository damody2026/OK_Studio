#pragma once
#include "CoreMinimal.h"

// The shared base of the VR modes (Docs/VR_SUPPORT_PLAN.md). Everything here is quiet without -OKVR: Active() is false, no
// view, input or shader is touched, and the OpenXR runtime of the machine is never loaded.
//
//   -OKVR        the headset, through OpenXR
//   -OKVR=fake   no headset and no runtime: both eyes side by side in the window, poses set by `ok.VR` (tests, the MCP)
//
// Where she stands: the room's floor is laid into the world by StandAt; the head and hands below are in the world already.
// Units are cm, 1 to 1 with the characters' (WorldToMeters 100). Game thread only.
namespace OKVR
{
	enum class EHand : uint8 { Left, Right };
	enum class EButton : uint8 { Trigger, Grip, A, B, Stick, Menu, Num };	// A, B: X and Y on the left hand

	OKVR_API bool Wanted();		// -OKVR was given, in either form
	OKVR_API bool Fake();		// ... as -OKVR=fake
	OKVR_API bool Active();		// both eyes are being drawn now

	// "Is the window in front, so that input counts?" -- in VR the window is behind others and it counts all the same.
	inline bool HasFocus(bool bWindowInFront) { return bWindowInFront || Active(); }

	// The view. By default it follows the scene's own camera: looking ahead shows what the flat screen would (the camera's
	// place and heading; its pitch and roll are left out). A scene that lets the person stand says where: the floor under
	// them and the way they face; their own height is then the real one.
	OKVR_API void FollowCamera();
	OKVR_API void StandAt(const FVector& Floor, float Yaw);
	OKVR_API void TurnBy(float Degrees);	// about the head, so that turning never moves the person
	OKVR_API void Recenter();				// the way they look and where they are now becomes the front and the middle

	OKVR_API FTransform Head();
	OKVR_API bool Hand(EHand Which, FTransform& Out);	// where it points: X forward. False: not tracked
	OKVR_API bool Down(EHand Which, EButton Button);
	OKVR_API bool Pressed(EHand Which, EButton Button);	// went down in this frame
	OKVR_API bool Released(EHand Which, EButton Button);
	OKVR_API float Squeeze(EHand Which, EButton Button);	// 0..1, trigger and grip
	OKVR_API FVector2D Stick(EHand Which);

	// The way the toon light looks (the characters are lit from the viewer's side). Flat: the camera's own forward, given back
	// as it is. In VR: one direction for both eyes that stays while the head moves about and comes along only when the person
	// has turned well away from it. The characters' materials take the same one.
	OKVR_API FVector LightForward(const FVector& CameraForward);

	// The one way a hand's line is drawn, straight or bent. By itself a hand shows a straight one to the board it points at. A
	// scene that calls this has its own shown instead, for that frame: call it every frame while it is wanted.
	OKVR_API void DrawRay(EHand Which, TConstArrayView<FVector> Points, const FLinearColor& Color = FLinearColor::White, bool bMarkEnd = false);
	// Points for it. To a place already known (a step to there), and as something thrown from the hand falls, down to the
	// height of a floor (its last point is where it lands; empty: it never comes down within 20 m).
	OKVR_API TArray<FVector> ArcTo(const FVector& From, const FVector& Land);
	OKVR_API TArray<FVector> ArcThrown(const FVector& From, const FVector& Along, float FloorZ, float Speed = 600.f);

	// Over both eyes: a colour laid over everything (0 none, 1 only it) within Seconds, and dark edges while something other
	// than the head moves the person.
	OKVR_API void Fade(float To, float Seconds, const FLinearColor& Color = FLinearColor::Black);
	OKVR_API float Faded();
	OKVR_API void Vignette(float Amount);	// 0..1
}
