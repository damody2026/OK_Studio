#pragma once
#include "CoreMinimal.h"

// Her posed character colliders, turned into the drawing the original authored, for a read-only overlay
// (pain point 5, "collisions have no visualisation"). The shape comes from FOkSession::BodyCollidersJson,
// which hands over the capsule the solver itself collides against -- so this file never computes geometry
// of its own, and the overlay cannot drift away from the collision.
//
// A development tool, not a product feature: the drawing lives behind ENABLE_DRAW_DEBUG, which is 0 in
// Shipping and in Test. There the cvar is still accepted and nothing is ever drawn -- so "the overlay does
// nothing in the package" is the build, not a defect, and no packaged smoke may assert the overlay (that
// gate would be green in the checkout and red in the package forever).

/** One wire sphere, in world space. The original's gizmo draws one or two of these per collider; it never
 *  draws a capsule's outline (DynamicBoneCollider.cs:186-226, KK), so neither do we. */
struct FKKColliderSphere
{
	FVector Center = FVector::ZeroVector;
	double Radius = 0.0;
};

/** One collider as it is drawn. Colour follows m_Bound exactly as the authored gizmo does: Outside yellow,
 *  Inside magenta. Group says who sees this collider, not where on the body it sits. */
struct FKKColliderShape
{
	FString Group;
	FString Bone;
	TArray<FKKColliderSphere, TInlineAllocator<2>> Spheres;
	/** The first centre before any of it: the row's `a`, in her Unity space. Kept so a calibration can ask
	 *  the same question with the Unity->UE conversion left out, which is that comparison's negative control. */
	FVector UnityA = FVector::ZeroVector;
	/** Her bone's own origin in that space (the row's world matrix translation). The sphere centre is that
	 *  plus an authored offset, and the floor collider's offset is 100 m by design -- so a calibration that
	 *  compares the *centre* against the bone has the authored offset inside it and reads like a failure.
	 *  This is the quantity both paths actually share. */
	FVector UnityBone = FVector::ZeroVector;
	bool bInside = false;
	FLinearColor Color() const { return bInside ? FLinearColor(1.f, 0.f, 1.f) : FLinearColor(1.f, 1.f, 0.f); }
};

struct FKKColliderOverlay
{
	/** "posed", or why there was nothing to pose. An empty Shapes with a status of its own is not "no colliders". */
	FString Status;
	int32 Declared = 0, Native = 0, OrdinaryOther = 0, OrdinaryBottomExtra = 0, Breast = 0;
	bool bInstalled = false, bBreastFlag = false, bFloor = false, bSkirt = false;
	/** Each collider once. ordinary_bottom is a superset of ordinary_other (the floor collider is in both),
	 *  so the bottom garment's set is kept as the difference: only the capsules it alone gets. Drawing both
	 *  groups whole would draw the shared one twice, and that looks merely brighter. */
	TArray<FKKColliderShape> Shapes;
	/** Every row that went in but is not in Shapes, one line each with why. "11 of 12 drawn" and "she has
	 *  only 11 colliders" look the same, so the rows that fell out are named instead of counted away. */
	TArray<FString> Dropped;
	/** Of Shapes, how many have an authored radius of 0. The original's gizmo issues a wire sphere of
	 *  radius 0 for them -- nothing visible at all -- so the count has to be said out loud. */
	int32 ZeroRadius = 0;
	KKUNITYBUNDLE_API FString CountLine() const;
	/** Said beside the counts. The flags are this installation's resolved settings, never the card's own:
	 *  on every path but Studio the card's overrides are not asked at all (game_colliders.rs:66-76). */
	static KKUNITYBUNDLE_API TArray<FString> Legend();
};

/** Reads BodyCollidersJson into world-space shapes. ActorToWorld is the character actor's transform; the
 *  rows are in her Unity space, so each point goes through AKKPreviewActor::UnityToActorLocal and then that
 *  transform. Returns false with Error set when the JSON cannot be read -- never an empty overlay that
 *  reads like "she has no colliders". */
KKUNITYBUNDLE_API bool KKParseColliderOverlay(const FString& Json, const FTransform& ActorToWorld,
	FKKColliderOverlay& Out, FString& Error);

class AKKPreviewActor;
/** Called from AKKPreviewActor::Tick after the pose and face are applied. Does nothing unless
 *  ok.Reader.ShowColliders is 1; in a build without debug drawing it is empty. */
KKUNITYBUNDLE_API void KKTickColliderOverlay(AKKPreviewActor& Actor);
