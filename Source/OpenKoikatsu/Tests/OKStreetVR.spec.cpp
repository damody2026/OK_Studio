// The street's VR logic without a headset or a map (OKStreetSocialVR.h).
#include "../OKStreetSocialVR.h"
#include "Misc/AutomationTest.h"

#if WITH_DEV_AUTOMATION_TESTS
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetVRTest, "OpenKoikatsu.StreetSocial.VR", EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetVRTest::RunTest(const FString&)
{
 using namespace OKStreetVR;
 // Settings: what is written is read back; nonsense and other kinds of values do not come in.
 {FSettings V; V.Teleport = false; V.SnapDegrees = 45.f; V.Vignette = .25f; V.LeftHanded = true; FJsonObject J; WriteSettings(V, J); const FSettings B = ReadSettings(J);
  TestTrue(TEXT("settings kept"), !B.Teleport && B.LeftHanded && B.SnapDegrees == 45.f && FMath::IsNearlyEqual(B.Vignette, .25f));
  FJsonObject Bad; Bad.SetStringField(TEXT("teleport"), TEXT("no")); Bad.SetNumberField(TEXT("snap_degrees"), 4000); Bad.SetNumberField(TEXT("panel_scale"), 0); const FSettings D = ReadSettings(Bad);
  TestTrue(TEXT("bad settings held in range"), D.Teleport && D.SnapDegrees == 90.f && D.PanelScale == .75f);}
 // A stick held over turns once; let go, it turns again.
 {FSettings V; FTurn T; float Sum = 0; for (int32 I = 0; I < 90; ++I) Sum += T.Step(1.f, 1 / 90.f, V); TestEqual(TEXT("one snap while held"), Sum, 30.f);
  T.Step(.5f, 1 / 90.f, V); TestEqual(TEXT("half back is still held"), T.Step(1.f, 1 / 90.f, V), 0.f); T.Step(0.f, 1 / 90.f, V); TestEqual(TEXT("again, left"), T.Step(-1.f, 1 / 90.f, V), -30.f);
  V.SnapDegrees = 0; Sum = 0; for (int32 I = 0; I < 90; ++I) Sum += T.Step(1.f, 1 / 90.f, V); TestTrue(TEXT("smooth: its speed in a second"), FMath::IsNearlyEqual(Sum, 90.f, .1f));}
 // Forward is where he looks, looking at the ground too.
 for (const float Pitch : {0.f, -60.f, -89.f, 80.f}) {const FVector D = WalkDirection(FVector2D(0, 1), FRotator(Pitch, 90, 0).Quaternion()); TestTrue(FString::Printf(TEXT("forward at pitch %.0f"), Pitch), D.Equals(FVector(0, 1, 0), .02f));}
 TestTrue(TEXT("right is right"), WalkDirection(FVector2D(1, 0), FQuat::Identity).Equals(FVector(0, 1, 0), .01f)); TestTrue(TEXT("a stick at rest"), WalkDirection(FVector2D(.1, 0), FQuat::Identity).IsZero());
 // The arc meets the ground in front of him.
 {TArray<FVector> Arc; const auto Floor = [](const FVector& A, const FVector& B) { FArcHit H; if (A.Z > 0 && B.Z <= 0) { H.Hit = true; H.Point = FMath::Lerp(A, B, A.Z / (A.Z - B.Z)); } return H; };
  const FArcHit H = TraceArc(FVector(0, 0, 120), FVector(1, 0, 0), Arc, Floor); TestTrue(TEXT("lands ahead"), H.Hit && H.Point.X > 200 && H.Point.X < 600 && FMath::Abs(H.Point.Y) < .1f && Arc.Last().Equals(H.Point));
  TestFalse(TEXT("nothing under it"), TraceArc(FVector(0, 0, 120), FVector(1, 0, 0), Arc, [](const FVector&, const FVector&) { return FArcHit(); }).Hit);}
 // Landing: only where his feet could have gone straight.
 {const auto Open = [](const FVector& P, const FVector& D, float L) { return P + D * L; };
  const auto Wall = [](const FVector& P, const FVector& D, float L) { const FVector N = P + D * L; return N.X > 200 ? P : N; };
  const auto Slides = [](const FVector& P, const FVector& D, float L) { const FVector N = P + D * L; return N.X > 200 ? P + FVector(0, L, 0) : N; };
  const auto Stairs = [](const FVector& P, const FVector& D, float L) { FVector N = P + D * L; N.Z = N.X * .5; return N; };
  FVector At; auto Hit = [](FVector P) { FArcHit H; H.Hit = true; H.Point = P; return H; };
  TestTrue(TEXT("open ground"), CheckLanding(FVector::ZeroVector, Hit(FVector(400, 0, 0)), At, Open) == ELanding::Ok && At.Equals(FVector(400, 0, 0), 1.5f));
  TestTrue(TEXT("behind a wall"), CheckLanding(FVector::ZeroVector, Hit(FVector(400, 0, 0)), At, Wall) == ELanding::NoWay && At.IsZero());
  TestTrue(TEXT("up against it"), CheckLanding(FVector::ZeroVector, Hit(FVector(215, 0, 0)), At, Wall) == ELanding::Blocked);
  TestTrue(TEXT("sliding along is no way"), CheckLanding(FVector::ZeroVector, Hit(FVector(400, 0, 0)), At, Slides) == ELanding::NoWay);
  TestTrue(TEXT("too far"), CheckLanding(FVector::ZeroVector, Hit(FVector(700, 0, 0)), At, Open) == ELanding::TooFar);
  TestTrue(TEXT("up the stairs"), CheckLanding(FVector::ZeroVector, Hit(FVector(300, 0, 150)), At, Stairs) == ELanding::Ok && FMath::IsNearlyEqual(At.Z, 150.0, 1.0));
  TestTrue(TEXT("on a table"), CheckLanding(FVector::ZeroVector, Hit(FVector(300, 0, 75)), At, Open) == ELanding::Blocked);
  FArcHit Side = Hit(FVector(100, 0, 100)); Side.Normal = FVector(1, 0, 0); TestTrue(TEXT("a wall's face"), CheckLanding(FVector::ZeroVector, Side, At, Open) == ELanding::TooSteep);
  TestTrue(TEXT("nothing met"), CheckLanding(FVector::ZeroVector, FArcHit(), At, Open) == ELanding::None);}
 // Teleport: he is put there once, in the dark; not at a bad spot, not when he may not move.
 {FTeleport T; int32 Moves = 0; const FVector Spot(300, 0, 0); auto Go = [&](float Y, bool Allowed, ELanding L) { const bool M = T.Step(Y, Allowed, L, Spot, 1 / 90.f); if (M) { ++Moves; TestEqual(TEXT("dark when moved"), T.Dark(), 1.f); } };
  for (int32 I = 0; I < 30; ++I) Go(1, true, ELanding::Ok); TestTrue(TEXT("aiming moves nothing"), Moves == 0 && T.Phase == FTeleport::EPhase::Aiming);
  for (int32 I = 0; I < 90; ++I) Go(0, true, ELanding::Ok); TestTrue(TEXT("once"), Moves == 1 && T.Phase == FTeleport::EPhase::Idle && T.Dark() == 0.f && T.To == Spot);
  for (int32 I = 0; I < 9; ++I) Go(1, true, ELanding::NoWay); for (int32 I = 0; I < 90; ++I) Go(0, true, ELanding::NoWay); TestEqual(TEXT("not to a bad spot"), Moves, 1);
  for (int32 I = 0; I < 9; ++I) Go(1, true, ELanding::Ok); for (int32 I = 0; I < 90; ++I) Go(1, false, ELanding::Ok); for (int32 I = 0; I < 90; ++I) Go(0, false, ELanding::Ok); TestEqual(TEXT("not once a talk began"), Moves, 1);}
 // The panel stands before her and faces him.
 {const FPanelLayout L = LayoutOf(EPanel::Talk); const FVector Head(0, 0, 160), Her(150, 0, 0); const FTransform P = PlacePanel(Head, FQuat::Identity, Her, L);
  TestTrue(TEXT("between them"), P.GetLocation().X > 55 && P.GetLocation().X < 120 && P.GetLocation().Z < 160); TestTrue(TEXT("faces him"), P.GetRotation().GetForwardVector().Equals(FVector(-1, 0, 0), .01f));
 }
 // The talk's 28 point text is large enough at its own distance; the phone's at reading distance.
 TestTrue(TEXT("talk letters"), LetterDegrees(LayoutOf(EPanel::Talk), 28, 135) >= .6f); TestTrue(TEXT("phone letters"), LetterDegrees(LayoutOf(EPanel::Phone), 28, 40) >= .6f);
 TestTrue(TEXT("on a panel the trigger is its click"), KeyOf(EButton::MainTrigger, true) == EKeys::Invalid && KeyOf(EButton::MainTrigger, false) == EKeys::E);
 return true;
}
#endif
