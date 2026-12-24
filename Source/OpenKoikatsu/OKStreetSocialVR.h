#pragma once
// The street in VR, what needs neither the headset nor the shared VR viewer (Docs/VR_SUPPORT_PLAN.md): how he turns and moves
// by the sticks, where a teleport may land, the player's comfort settings, which hand button is which street key, and where a
// panel stands in the world. Turning about his head, the dark, and panels that come along are OKVR's. No engine calls here: the
// scene gives the hands, the ground and his steps, so all of it is tested without a map (Tests/OKStreetVR.spec.cpp).
#include "CoreMinimal.h"
#include "Dom/JsonObject.h"
#include "InputCoreTypes.h"

namespace OKStreetVR {

// ---- The player's settings: section "vr" of player.json (his machine's, not a save's).
struct FSettings {
 bool Teleport = true;        // false: the left stick walks him (smooth), which makes some people sick
 bool HandSteers = false;     // smooth walking goes where the left hand points instead of where he looks
 float SnapDegrees = 30.f;    // 0: turning is smooth, at SmoothTurnSpeed
 float SmoothTurnSpeed = 90.f;// degrees a second
 float Vignette = 0.7f;       // 0 none .. 1 strong: the edges darkened while something else than his own head moves him
 float PanelScale = 1.f;      // text and panels, 0.75 .. 1.5
 bool LeftHanded = false;     // the phone and the pointer change hands
 bool Seated = false;         // his eyes are put at standing height
};
inline FSettings Clamped(FSettings V) {
 auto Finite = [](float X, float Else) { return FMath::IsFinite(X) ? X : Else; };
 V.SnapDegrees = Finite(V.SnapDegrees, 30.f); V.SnapDegrees = V.SnapDegrees < 7.5f ? 0.f : FMath::Clamp(V.SnapDegrees, 15.f, 90.f);
 V.SmoothTurnSpeed = FMath::Clamp(Finite(V.SmoothTurnSpeed, 90.f), 30.f, 180.f);
 V.Vignette = FMath::Clamp(Finite(V.Vignette, .7f), 0.f, 1.f); V.PanelScale = FMath::Clamp(Finite(V.PanelScale, 1.f), .75f, 1.5f);
 return V;
}
// Fields that are missing or of another kind keep what V had.
inline FSettings ReadSettings(const FJsonObject& J, FSettings V = FSettings()) {
 auto Bool = [&J](const TCHAR* Name, bool& Out) { bool B; if (J.HasTypedField<EJson::Boolean>(Name) && J.TryGetBoolField(Name, B)) Out = B; };
 auto Number = [&J](const TCHAR* Name, float& Out) { double D; if (J.HasTypedField<EJson::Number>(Name) && J.TryGetNumberField(Name, D)) Out = float(D); };
 Bool(TEXT("teleport"), V.Teleport); Bool(TEXT("hand_steers"), V.HandSteers); Bool(TEXT("left_handed"), V.LeftHanded); Bool(TEXT("seated"), V.Seated);
 Number(TEXT("snap_degrees"), V.SnapDegrees); Number(TEXT("smooth_turn_speed"), V.SmoothTurnSpeed); Number(TEXT("vignette"), V.Vignette); Number(TEXT("panel_scale"), V.PanelScale);
 return Clamped(V);
}
inline void WriteSettings(const FSettings& In, FJsonObject& J) {
 const FSettings V = Clamped(In);
 J.SetBoolField(TEXT("teleport"), V.Teleport); J.SetBoolField(TEXT("hand_steers"), V.HandSteers); J.SetBoolField(TEXT("left_handed"), V.LeftHanded); J.SetBoolField(TEXT("seated"), V.Seated);
 J.SetNumberField(TEXT("snap_degrees"), V.SnapDegrees); J.SetNumberField(TEXT("smooth_turn_speed"), V.SmoothTurnSpeed); J.SetNumberField(TEXT("vignette"), V.Vignette); J.SetNumberField(TEXT("panel_scale"), V.PanelScale);
}

// ---- Turning. X: the right stick, -1 left .. 1 right. Returns the degrees to turn him this frame. A snap needs the stick back
// near its middle before the next one, so a stick held over turns him once.
struct FTurn {
 bool Held = false;
 float Step(float X, float Dt, const FSettings& V) {
  if (!FMath::IsFinite(X)) X = 0.f;
  if (V.SnapDegrees <= 0.f) { Held = false; const float A = FMath::Abs(X); return A < .2f ? 0.f : FMath::Sign(X) * FMath::Min((A - .2f) / .8f, 1.f) * V.SmoothTurnSpeed * FMath::Clamp(Dt, 0.f, .05f); }
  if (Held) { if (FMath::Abs(X) < .35f) Held = false; return 0.f; }
  if (FMath::Abs(X) < .7f) return 0.f;
  Held = true; return FMath::Sign(X) * V.SnapDegrees;
 }
};

// ---- Smooth walking. Stick: X right, Y forward. Look: the head's (or the hand's) rotation; looking straight down or up the way
// is what the top of the head faces, so he does not stop or turn round. Length 0..1 is the share of his walking pace.
inline FVector WalkDirection(const FVector2D& Stick, const FQuat& Look) {
 const float L = float(Stick.Size()); if (!FMath::IsFinite(L) || L < .15f) return FVector::ZeroVector;
 FVector F = Look.GetForwardVector(); const FVector Up = Look.GetUpVector();
 if (FMath::Abs(F.Z) > .9f) F = F.Z < 0.f ? Up : -Up;
 F.Z = 0.f; if (!F.Normalize()) return FVector::ZeroVector;
 const FVector R(-F.Y, F.X, 0.f);
 return (F * Stick.Y + R * Stick.X).GetSafeNormal() * FMath::Min((L - .15f) / .85f, 1.f);
}

// ---- Teleport. The arc from the hand, the first surface it meets, and whether he may stand there.
enum class ELanding : uint8 { None, Ok, TooFar, TooSteep, Blocked, NoWay };
struct FArcHit { bool Hit = false; FVector Point = FVector::ZeroVector, Normal = FVector::UpVector; };
inline constexpr float TeleportReach = 600.f; // the low setting streams 96 m of city: farther in one go would show streets not there yet
// Trace(From, To) -> FArcHit. Out gets the arc's points (for drawing it), the last one where it ends.
template <typename FTrace> FArcHit TraceArc(const FVector& Hand, const FVector& Forward, TArray<FVector>& Out, FTrace&& Trace) {
 Out.Reset(); Out.Add(Hand); FVector P = Hand, V = Forward.GetSafeNormal() * 700.f;
 for (int32 I = 0; I < 40; ++I) {
  const FVector N = P + V * .05f + FVector(0, 0, -.5f * 980.f * .05f * .05f); V.Z -= 980.f * .05f;
  const FArcHit H = Trace(P, N); Out.Add(H.Hit ? H.Point : N); if (H.Hit) return H;
  P = N; if (P.Z < Hand.Z - 1500.f) break;
 }
 return FArcHit();
}
// Step(From, Direction, Distance) -> where his step ends (AOKStreetSocialScene::StreetStep). He may land where he could have
// walked in a straight line: walls, heroines, lift shafts, counters and other floors are then refused by the same rule that
// stops his feet, with nothing of its own to keep in step with it. A step that slid along something is not straight on.
// At gets the ground he really stands on there.
template <typename FStep> ELanding CheckLanding(const FVector& Male, const FArcHit& Hit, FVector& At, FStep&& Step) {
 At = Male; if (!Hit.Hit) return ELanding::None;
 if (Hit.Normal.Z < .7f) return ELanding::TooSteep;
 FVector Way(Hit.Point.X - Male.X, Hit.Point.Y - Male.Y, 0.f); const float Far = float(Way.Size());
 if (Far > TeleportReach) return ELanding::TooFar;
 if (Far < 1.f) return ELanding::Ok;
 Way /= Far; const FVector Side(-Way.Y, Way.X, 0.f); FVector P = Male;
 for (float Left = Far; Left > 1.f;) {
  const float Length = FMath::Min(Left, 20.f); const FVector N = Step(P, Way, Length); // a stair is at most 21 cm a step (StreetStep)
  if (FVector::Dist2D(N, P) < Length * .5f) return Left < 40.f ? ELanding::Blocked : ELanding::NoWay;
  if (FMath::Abs((N - Male) | Side) > 10.f) return ELanding::NoWay;
  const float Gone = float((N - P) | Way); if (Gone < Length * .5f) return ELanding::NoWay;
  Left -= Gone; P = N;
 }
 // The arc met a table top or an awning over the ground he walked to.
 if (FMath::Abs(P.Z - Hit.Point.Z) > 40.f) return ELanding::Blocked;
 At = P; return ELanding::Ok;
}
// Aim while the stick is pushed forward, go when it is let go; the view is dark while he is put there.
struct FTeleport {
 enum class EPhase : uint8 { Idle, Aiming, Out, In };
 static constexpr float FadeOut = .1f, FadeIn = .15f;
 EPhase Phase = EPhase::Idle; float Time = 0.f; FVector To = FVector::ZeroVector;
 bool Busy() const { return Phase == EPhase::Out || Phase == EPhase::In; }
 // 0 clear .. 1 dark.
 float Dark() const { return Phase == EPhase::Out ? FMath::Clamp(Time / FadeOut, 0.f, 1.f) : Phase == EPhase::In ? 1.f - FMath::Clamp(Time / FadeIn, 0.f, 1.f) : 0.f; }
 // StickY: forward 1. Allowed: he may move himself now (not talking, seated, in a menu). True in the one frame he is to be put at To.
 bool Step(float StickY, bool Allowed, ELanding Landing, const FVector& At, float Dt) {
  if (!FMath::IsFinite(StickY)) StickY = 0.f;
  switch (Phase) {
  case EPhase::Idle: if (Allowed && StickY > .7f) Phase = EPhase::Aiming; return false;
  case EPhase::Aiming:
   if (!Allowed) { Phase = EPhase::Idle; return false; }
   if (StickY > .35f) return false;
   if (Landing == ELanding::Ok) { Phase = EPhase::Out; Time = 0.f; To = At; } else Phase = EPhase::Idle;
   return false;
  case EPhase::Out: Time += Dt; if (Time < FadeOut) return false; Phase = EPhase::In; Time = 0.f; return true;
  case EPhase::In: Time += Dt; if (Time >= FadeIn) Phase = EPhase::Idle; return false;
  }
  return false;
 }
};
// The edges darkened (0..1) while he is moved by anything but his own head: in quickly, out slowly.
inline float VignetteStep(float Now, bool Moved, float Dt, const FSettings& V) { return FMath::FInterpTo(Now, Moved ? V.Vignette : 0.f, Dt, Moved ? 12.f : 5.f); }

// ---- The hands' buttons as the street's keys (OKKeyDown / OKKeyPressed read them like the keyboard's).
enum class EButton : uint8 { MainTrigger, OffTrigger, OffStick, A, B, X, Y, Menu };
// Key of a button; Pointing: the main hand's ray is on a panel, whose click the trigger then is.
inline FKey KeyOf(EButton Button, bool Pointing) {
 switch (Button) {
 case EButton::MainTrigger: return Pointing ? EKeys::Invalid : EKeys::E;
 case EButton::OffTrigger: return EKeys::Tab;
 case EButton::OffStick: return EKeys::LeftShift;
 case EButton::A: return EKeys::Enter;
 case EButton::B: return EKeys::Escape;
 case EButton::Y: return EKeys::M;
 default: return EKeys::Invalid; // X: the phone, Menu: the system panel; neither is a key of the street's
 }
}

// ---- Panels in the world. Sizes in cm at PanelScale 1; Pixels: the widget's own size it is drawn at.
enum class EPanel : uint8 { Talk, Phone, Shop, Map, System };
struct FPanelLayout { FVector2D Size, Pixels; float Distance, Drop; bool OnHand; };
inline FPanelLayout LayoutOf(EPanel Panel) {
 switch (Panel) {
 case EPanel::Talk: return {FVector2D(110, 48), FVector2D(1320, 576), 135.f, 32.f, false};
 case EPanel::Phone: return {FVector2D(16, 30), FVector2D(576, 1080), 0.f, 0.f, true};
 case EPanel::Shop: return {FVector2D(140, 88), FVector2D(1680, 1056), 150.f, 12.f, false};
 case EPanel::Map: return {FVector2D(120, 90), FVector2D(1440, 1080), 150.f, 12.f, false};
 default: return {FVector2D(120, 80), FVector2D(1440, 960), 150.f, 8.f, false};
 }
}
// How tall a letter of Points looks to him, in degrees: under about 0.6 it is hard to read in today's headsets.
inline float LetterDegrees(const FPanelLayout& L, float Points, float Distance, float Scale = 1.f) {
 return L.Pixels.Y <= 0 || Distance <= 0.f ? 0.f : FMath::RadiansToDegrees(FMath::Atan2(float(L.Size.Y / L.Pixels.Y) * Points * Scale, Distance));
}
// Where a standing panel is put: in front of him toward Toward (her, the counter), a little below his eyes, upright, its face
// (+X) to him. With nobody to face (Toward at his head) it goes where he looks.
inline FTransform PlacePanel(const FVector& Head, const FQuat& Look, const FVector& Toward, const FPanelLayout& L) {
 FVector D(Toward.X - Head.X, Toward.Y - Head.Y, 0.f); const float Room = float(D.Size());
 if (Room < 1.f) D = WalkDirection(FVector2D(0, 1), Look);
 if (!D.Normalize()) D = FVector::ForwardVector;
 // Before her, not in her: she stands nearer than the panel's own distance when they talk.
 const float Distance = Room < 1.f ? L.Distance : FMath::Clamp(Room - 35.f, 55.f, L.Distance);
 return FTransform((-D).ToOrientationQuat(), Head + D * Distance - FVector(0, 0, L.Drop));
}
}
