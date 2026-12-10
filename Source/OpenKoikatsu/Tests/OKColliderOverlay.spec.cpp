#include "KKColliderOverlay.h"
#include "Misc/AutomationTest.h"
#include "../OKBoneControls.h"
#if WITH_DEV_AUTOMATION_TESTS

// The collider overlay's shape, away from a loaded card: the Unity->UE conversion, the difference set the
// bottom garment's group is drawn as, the authored gizmo's colour and sphere count, and that a failure never
// reads like "she has no colliders". The registered gate that the overlay lands on the right bone still
// needs a card in the reader -- this file cannot stand in for it and does not claim to.

namespace
{
// One row of BodyCollidersJson. a/b/draw_radius/sphere are what the Rust side derives from the solver's own
// PreparedCollision and gates against the authored gizmo (dbone.rs collider_rows_match_the_authored_gizmo).
FString Row(const TCHAR* Group, int64 Transform, const TCHAR* Bone, const FVector& Center, double Radius,
	double Height, int32 Direction, bool bInside, const FVector& A, const FVector& B, double DrawRadius, bool bSphere)
{
	return FString::Printf(TEXT("{\"group\":\"%s\",\"bone\":\"%s\",\"transform\":%lld,")
		TEXT("\"center\":[%.9g,%.9g,%.9g],\"radius\":%.9g,\"height\":%.9g,\"direction\":%d,\"inside\":%s,")
		TEXT("\"world\":[[1,0,0,%.9g],[0,1,0,%.9g],[0,0,1,%.9g],[0,0,0,1]],\"scale_z\":1,")
		TEXT("\"a\":[%.9g,%.9g,%.9g],\"b\":[%.9g,%.9g,%.9g],\"draw_radius\":%.9g,\"sphere\":%s}"),
		Group, Bone, (long long)Transform, Center.X, Center.Y, Center.Z, Radius, Height, Direction,
		bInside ? TEXT("true") : TEXT("false"),
		A.X, A.Y, A.Z,   // world: the bone's own origin, which here is a
		A.X, A.Y, A.Z, B.X, B.Y, B.Z, DrawRadius,
		bSphere ? TEXT("true") : TEXT("false"));
}

FString Report(const TArray<FString>& Rows, int32 Declared, int32 Native, int32 Other, int32 Bottom, int32 Breast,
	const TCHAR* Status = TEXT("posed"))
{
	return FString::Printf(TEXT("{\"status\":\"%s\",\"colliders\":[%s],")
		TEXT("\"flags\":{\"installed\":true,\"breast\":true,\"floor\":true,\"skirt\":true},")
		TEXT("\"counts\":{\"native\":%d,\"ordinary_other\":%d,\"ordinary_bottom\":%d,\"breast\":%d},")
		TEXT("\"native_declared\":%d}"),
		Status, *FString::Join(Rows, TEXT(",")), Native, Other, Bottom, Breast, Declared);
}

// The conversion written out here instead of calling AKKPreviewActor::UnityToActorLocal, so the assertion is
// a second transcription of it and not the same code compared with itself.
FVector Expected(const FVector& Unity, const FTransform& ActorToWorld)
{
	return ActorToWorld.TransformPosition(FVector(-Unity.X, Unity.Z, Unity.Y) * 100.0);
}
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKColliderOverlayTest, "OpenKoikatsu.Reader.ColliderOverlay",
	EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKColliderOverlayTest::RunTest(const FString&)
{
	// A rotated, moved, non-unit actor: with an identity transform the axis swap below would be invisible.
	const FTransform ActorToWorld(FRotator(0, 37, 0), FVector(120, -45, 8), FVector(1.0, 1.0, 1.0));
	const FVector Floor(0.0f, -0.9f, 0.0f), LegA(0.1f, -0.4f, 0.0f), LegB(0.1f, -0.7f, 0.0f);

	// The floor collider is in both ordinary sets: the same row, once per group. Six more belong to the
	// bottom garment's chains alone.
	TArray<FString> Rows;
	Rows.Add(Row(TEXT("native"), 11, TEXT("cf_hit_head"), FVector(0, 0, 0), 0.1, 0.0, 1, false,
		FVector(0.2f, 1.4f, 0.05f), FVector(0.2f, 1.4f, 0.05f), 0.1, true));
	Rows.Add(Row(TEXT("native"), 12, TEXT("cf_hit_spine02_L"), FVector(0, 0, 0), 0.0, 0.3, 1, false,
		FVector(0.1f, 1.0f, 0.0f), FVector(0.1f, 1.2f, 0.0f), 0.0, false));
	Rows.Add(Row(TEXT("native"), 13, TEXT("cf_hit_berry"), FVector(0, 0, 0), 0.15, 0.0, 1, true,
		FVector(0.0f, 1.1f, 0.03f), FVector(0.0f, 1.1f, 0.03f), 0.15, true));
	const FString FloorRowOther = Row(TEXT("ordinary_other"), 21, TEXT("cf_j_root"), Floor, 0.5, 0.0, 1, false,
		Floor, Floor, 0.5, true);
	const FString FloorRowBottom = Row(TEXT("ordinary_bottom"), 21, TEXT("cf_j_root"), Floor, 0.5, 0.0, 1, false,
		Floor, Floor, 0.5, true);
	Rows.Add(FloorRowOther);
	Rows.Add(FloorRowBottom);
	for (int32 I = 0; I < 6; ++I)
		Rows.Add(Row(TEXT("ordinary_bottom"), 30 + I, *FString::Printf(TEXT("cf_j_thigh%02d"), I),
			FVector(0, 0, 0), 0.08, 0.3, 2, false, LegA + FVector(0, 0, I * 0.01f), LegB, 0.08, false));
	Rows.Add(Row(TEXT("breast"), 40, TEXT("cf_j_arm"), FVector(0, 0, 0), 0.07, 0.0, 0, false,
		FVector(0.3f, 1.2f, 0.0f), FVector(0.3f, 1.2f, 0.0f), 0.07, true));

	FKKColliderOverlay Overlay;
	FString Error;
	TestTrue(TEXT("the report parses"), KKParseColliderOverlay(Report(Rows, 3, 3, 1, 7, 1), ActorToWorld, Overlay, Error));
	TestEqual(TEXT("no error on success"), Error, FString());
	TestEqual(TEXT("status carried"), Overlay.Status, FString(TEXT("posed")));
	TestEqual(TEXT("declared carried"), Overlay.Declared, 3);
	TestEqual(TEXT("flags are the installation's"), Overlay.bInstalled && Overlay.bFloor && Overlay.bSkirt, true);

	// The difference set: twelve rows in, eleven drawn -- the floor collider once, not twice.
	TestEqual(TEXT("rows in"), Rows.Num(), 12);
	TestEqual(TEXT("each collider drawn once"), Overlay.Shapes.Num(), 11);
	TestEqual(TEXT("the bottom garment's own six"), Overlay.OrdinaryBottomExtra, 6);
	int32 FloorDrawn = 0, BottomExtra = 0, Native = 0, Breast = 0;
	for (const FKKColliderShape& Shape : Overlay.Shapes)
	{
		if (Shape.Bone == TEXT("cf_j_root")) ++FloorDrawn;
		if (Shape.Group == TEXT("bottom_extra")) ++BottomExtra;
		if (Shape.Group == TEXT("native")) ++Native;
		if (Shape.Group == TEXT("breast")) ++Breast;
	}
	TestEqual(TEXT("the shared floor collider is drawn once"), FloorDrawn, 1);
	// Q1 (coordinator, 2026-12-08): "12 rows in, 11 drawn" must say which row fell out and why. One row
	// does -- the duplicate of the shared floor collider -- and it is named, not counted away. Nothing is
	// dropped for an authored radius of 0: those stay in Shapes and are counted, because the original's
	// gizmo shows nothing for them and "drawn" would otherwise hide a whole class (101 of 101 OK cards).
	TestEqual(TEXT("exactly one row fell out"), Overlay.Dropped.Num(), 1);
	if (Overlay.Dropped.Num() == 1)
	{
		TestTrue(TEXT("and it names the collider"), Overlay.Dropped[0].Contains(TEXT("cf_j_root")));
		TestTrue(TEXT("and says why"), Overlay.Dropped[0].Contains(TEXT("already in ordinary_other")));
	}
	TestEqual(TEXT("rows in == drawn + dropped"), Overlay.Shapes.Num() + Overlay.Dropped.Num(), Rows.Num());
	TestEqual(TEXT("the authored zero radius is counted, not dropped"), Overlay.ZeroRadius, 1);
	TestTrue(TEXT("and the count line says both"), Overlay.CountLine().Contains(TEXT("zero_radius=1"))
		&& Overlay.CountLine().Contains(TEXT("dropped=1")));
	TestEqual(TEXT("bottom_extra group size"), BottomExtra, 6);
	TestEqual(TEXT("native group size"), Native, 3);
	TestEqual(TEXT("breast group size"), Breast, 1);

	// The Unity->UE conversion. Dropping it, or any of its three parts (the x sign, the y/z swap, the
	// centimetre scale), moves every one of these points by metres.
	const FKKColliderShape* Head = Overlay.Shapes.FindByPredicate(
		[](const FKKColliderShape& S) { return S.Bone == TEXT("cf_hit_head"); });
	if (!Head) { AddError(TEXT("the head collider was dropped")); return false; }
	const FVector WantHead = Expected(FVector(0.2f, 1.4f, 0.05f), ActorToWorld);
	TestEqual(TEXT("the drawn centre is the actor transform over the Unity->UE conversion"),
		Head->Spheres[0].Center, WantHead, 0.01);
	TestTrue(TEXT("and that conversion is not the identity, so the gate has teeth"),
		(WantHead - ActorToWorld.TransformPosition(FVector(0.2f, 1.4f, 0.05f))).Length() > 10.0);
	TestEqual(TEXT("one sphere when the row says sphere"), Head->Spheres.Num(), 1);
	// The radius goes through the same transform: metres become centimetres there too.
	TestEqual(TEXT("the radius is carried by the same transform"), Head->Spheres[0].Radius, 10.0, 0.01);
	TestEqual(TEXT("Outside is the gizmo's yellow"), Head->Color(), FLinearColor(1.f, 1.f, 0.f));
	// UnityBone comes out of the row's world matrix (its translation column), not out of a/b: it is the one
	// quantity the posed skeleton also has, and a calibration that compares the sphere centre instead has
	// the authored center offset inside it (the floor collider's is 100 m by design).
	TestEqual(TEXT("the bone origin is read from the world matrix"), Head->UnityA, Head->UnityBone);
	TestTrue(TEXT("and it is not left at zero"), Head->UnityBone.Length() > 0.1);

	const FKKColliderShape* Berry = Overlay.Shapes.FindByPredicate(
		[](const FKKColliderShape& S) { return S.Bone == TEXT("cf_hit_berry"); });
	if (!Berry) { AddError(TEXT("the inside collider was dropped")); return false; }
	TestEqual(TEXT("Inside is the gizmo's magenta"), Berry->Color(), FLinearColor(1.f, 0.f, 1.f));

	// A radius of 0 is authored and must survive: it is a line segment, not bad data (101 of 101 OK cards).
	const FKKColliderShape* Spine = Overlay.Shapes.FindByPredicate(
		[](const FKKColliderShape& S) { return S.Bone == TEXT("cf_hit_spine02_L"); });
	if (!Spine) { AddError(TEXT("the authored zero-radius collider was dropped")); return false; }
	TestEqual(TEXT("a zero radius stays zero"), Spine->Spheres[0].Radius, 0.0);
	TestEqual(TEXT("two centres when the row is a capsule"), Spine->Spheres.Num(), 2);
	TestTrue(TEXT("its two centres are apart, so it draws as a segment"),
		(Spine->Spheres[1].Center - Spine->Spheres[0].Center).Length() > 1.0);

	// Negative control: a card with no colliders draws nothing, and says why -- while a binding failure
	// (declared > 0, bound 0) is a different state in the same empty list.
	FKKColliderOverlay Empty;
	TestTrue(TEXT("a card without colliders parses"),
		KKParseColliderOverlay(Report({}, 0, 0, 0, 0, 0), ActorToWorld, Empty, Error));
	TestEqual(TEXT("and draws nothing"), Empty.Shapes.Num(), 0);
	TestEqual(TEXT("and says nothing was declared"), Empty.Declared, 0);
	FKKColliderOverlay Unbound;
	TestTrue(TEXT("an unbound card parses"),
		KKParseColliderOverlay(Report({}, 24, 0, 0, 0, 0, TEXT("no_body_skeleton")), ActorToWorld, Unbound, Error));
	TestEqual(TEXT("a binding failure is not a card without colliders"), Unbound.Declared, 24);
	TestEqual(TEXT("and its status says so"), Unbound.Status, FString(TEXT("no_body_skeleton")));

	// A failure is a failure, never an empty overlay.
	FKKColliderOverlay Broken;
	TestFalse(TEXT("no JSON fails"), KKParseColliderOverlay(FString(), ActorToWorld, Broken, Error));
	TestFalse(TEXT("and says why"), Error.IsEmpty());
	TestFalse(TEXT("unparsable JSON fails"), KKParseColliderOverlay(TEXT("{\"status\":"), ActorToWorld, Broken, Error));
	TestFalse(TEXT("a row without a/b fails"), KKParseColliderOverlay(
		TEXT("{\"status\":\"posed\",\"colliders\":[{\"group\":\"native\",\"transform\":1,\"center\":[0,0,0],")
		TEXT("\"radius\":0.1,\"height\":0,\"direction\":1,\"inside\":false,\"draw_radius\":0.1,\"sphere\":true}],")
		TEXT("\"native_declared\":1}"), ActorToWorld, Broken, Error));

	// The legend must say whose flags those are: on every path but Studio the card's overrides are never asked.
	const TArray<FString> Legend = FKKColliderOverlay::Legend();
	TestTrue(TEXT("the legend names the installation, not the card"),
		Legend.ContainsByPredicate([](const FString& L) { return L.Contains(TEXT("this installation")); }));
	TestTrue(TEXT("the legend says we do not know which colliders are disabled"),
		Legend.ContainsByPredicate([](const FString& L) { return L.Contains(TEXT("no enabled field")); }));

	UE_LOG(LogTemp, Display, TEXT("OK collider overlay rows=%d drawn=%d dropped=%d zero_radius=%d bottom_extra=%d floor_once=%d legend=%d valid=%d"),
		Rows.Num(), Overlay.Shapes.Num(), Overlay.Dropped.Num(), Overlay.ZeroRadius, Overlay.OrdinaryBottomExtra,
		FloorDrawn, Legend.Num(), HasAnyErrors() ? 0 : 1);
	return !HasAnyErrors();
}

// The seven collider bones ABMX's basic interface leaves out now have sliders. The overlay draws 39
// colliders and only 17 had one (`dbone::collider_slider_diag`); these seven were among the 22 that
// did not, and they are the ones the original reaches through its *advanced* GUI
// (KKABMX_AdvancedGUI.cs:243 walks every bone). Their ABMX values were always applied -- the Rust gate
// `pose::abm_any_bone_tests` holds that half -- so this gate is about the user being able to change
// them at all. Table generated by Tools/generate_bone_controls.lua; drop its block and this goes red.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKColliderBonesHaveSliders,
    "OpenKoikatsu.Reader.ColliderBonesHaveSliders", EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKColliderBonesHaveSliders::RunTest(const FString&)
{
    const TCHAR* Bones[] = { TEXT("cf_hit_bust00"), TEXT("cf_hit_neck"), TEXT("cf_hit_spine02"),
        TEXT("cf_hit_spine03"), TEXT("cf_hit_spine03_2"), TEXT("cf_hit_waist01"), TEXT("cf_hit_waist02") };
    for (const TCHAR* Bone : Bones)
    {
        int32 Rows = 0;
        TSet<int32> Axes;
        for (const FOKBoneControl& Def : OKBoneControls)
        {
            if (FString(Def.Bone) == Bone) { ++Rows; Axes.Add(Def.Axis); }
        }
        TestTrue(FString::Printf(TEXT("%s has sliders"), Bone), Rows > 0);
        // Scale plus each axis, same as the eleven that ABMX labels itself.
        for (int32 Axis : { -1, 0, 1, 2 })
        {
            TestTrue(FString::Printf(TEXT("%s has axis %d"), Bone, Axis), Axes.Contains(Axis));
        }
    }
    // Liveness for the shape of this ruler: a bone ABMX does label is found the same way.
    int32 Labelled = 0;
    for (const FOKBoneControl& Def : OKBoneControls) { if (FString(Def.Bone) == TEXT("cf_hit_head")) { ++Labelled; } }
    TestTrue(TEXT("the ruler finds a bone ABMX labels itself"), Labelled > 0);
    return !HasAnyErrors();
}
#endif
