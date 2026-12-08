#include "KKColliderOverlay.h"
#include "KKPreviewActor.h"
#include "Dom/JsonObject.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
bool ReadVector(const TSharedPtr<FJsonObject>& Row, const FString& Field, FVector& Out)
{
	const TArray<TSharedPtr<FJsonValue>>* Values = nullptr;
	if (!Row->TryGetArrayField(Field, Values) || Values->Num() != 3) return false;
	Out = FVector((*Values)[0]->AsNumber(), (*Values)[1]->AsNumber(), (*Values)[2]->AsNumber());
	return true;
}

/** What makes two rows the same collider. The shared ones really are the same row twice -- both groups come
 *  out of one ordinary_colliders() call with different flags -- so the authored fields identify them. */
FString Identity(const TSharedPtr<FJsonObject>& Row)
{
	FVector Center = FVector::ZeroVector;
	ReadVector(Row, TEXT("center"), Center);
	return FString::Printf(TEXT("%lld|%.9g|%.9g|%.9g|%.9g|%.9g|%d|%d"),
		(long long)Row->GetIntegerField(TEXT("transform")), Center.X, Center.Y, Center.Z,
		Row->GetNumberField(TEXT("radius")), Row->GetNumberField(TEXT("height")),
		Row->GetIntegerField(TEXT("direction")), Row->GetBoolField(TEXT("inside")) ? 1 : 0);
}
}

FString FKKColliderOverlay::CountLine() const
{
	return FString::Printf(TEXT("OK colliders status=%s declared=%d native=%d ordinary_other=%d bottom_extra=%d breast=%d drawn=%d flags=installed:%d,breast:%d,floor:%d,skirt:%d"),
		*Status, Declared, Native, OrdinaryOther, OrdinaryBottomExtra, Breast, Shapes.Num(),
		bInstalled ? 1 : 0, bBreastFlag ? 1 : 0, bFloor ? 1 : 0, bSkirt ? 1 : 0)
		+ FString::Printf(TEXT(" zero_radius=%d dropped=%d"), ZeroRadius, Dropped.Num());
}

TArray<FString> FKKColliderOverlay::Legend()
{
	return {
		TEXT("yellow = Outside (pushes particles out), magenta = Inside (keeps them in)"),
		TEXT("native = the card's own, given to every ordinary chain; ordinary_other = floor only;"),
		TEXT("bottom_extra = what the bottom garment's chains alone get; breast = the body Ver02 breast chains'"),
		TEXT("flags are the settings of this installation, not this card's flags"),
		TEXT("a radius of 0 is authored (cf_hit_spine02_L): the original's gizmo shows nothing for it,"),
		TEXT("so zero_radius of them are drawn as a segment or a point instead -- our addition, not its drawing"),
		TEXT("dropped lists every row that went in and is not drawn, with why: never counted away silently"),
		TEXT("DynamicBone_Ver01 and body-component chains get no character collider at all: not drawn"),
		TEXT("we carry no enabled field, so colliders the original would skip are drawn here too"),
	};
}

bool KKParseColliderOverlay(const FString& Json, const FTransform& ActorToWorld,
	FKKColliderOverlay& Out, FString& Error)
{
	Out = FKKColliderOverlay();
	if (Json.IsEmpty()) { Error = TEXT("no JSON: the session gave nothing"); return false; }
	TSharedPtr<FJsonObject> Root;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json), Root) || !Root.IsValid())
	{ Error = TEXT("JSON did not parse"); return false; }
	if (!Root->TryGetStringField(TEXT("status"), Out.Status)) { Error = TEXT("no status field"); return false; }
	Out.Declared = Root->GetIntegerField(TEXT("native_declared"));
	if (const TSharedPtr<FJsonObject>* Counts; Root->TryGetObjectField(TEXT("counts"), Counts))
	{
		Out.Native = (*Counts)->GetIntegerField(TEXT("native"));
		Out.OrdinaryOther = (*Counts)->GetIntegerField(TEXT("ordinary_other"));
		Out.Breast = (*Counts)->GetIntegerField(TEXT("breast"));
	}
	if (const TSharedPtr<FJsonObject>* Flags; Root->TryGetObjectField(TEXT("flags"), Flags))
	{
		Out.bInstalled = (*Flags)->GetBoolField(TEXT("installed"));
		Out.bBreastFlag = (*Flags)->GetBoolField(TEXT("breast"));
		Out.bFloor = (*Flags)->GetBoolField(TEXT("floor"));
		Out.bSkirt = (*Flags)->GetBoolField(TEXT("skirt"));
	}
	const TArray<TSharedPtr<FJsonValue>>* Rows = nullptr;
	if (!Root->TryGetArrayField(TEXT("colliders"), Rows)) { Error = TEXT("no colliders array"); return false; }

	// Pass one: which colliders the non-bottom ordinary chains already see, so the bottom garment's group is
	// drawn as the difference.
	TSet<FString> Shared;
	for (const TSharedPtr<FJsonValue>& Value : *Rows)
	{
		const TSharedPtr<FJsonObject> Row = Value->AsObject();
		if (Row.IsValid() && Row->GetStringField(TEXT("group")) == TEXT("ordinary_other")) Shared.Add(Identity(Row));
	}
	for (const TSharedPtr<FJsonValue>& Value : *Rows)
	{
		const TSharedPtr<FJsonObject> Row = Value->AsObject();
		if (!Row.IsValid()) { Error = TEXT("a collider row is not an object"); return false; }
		FString Group = Row->GetStringField(TEXT("group"));
		if (Group == TEXT("ordinary_bottom"))
		{
			if (Shared.Contains(Identity(Row)))
			{
				FString Bone; Row->TryGetStringField(TEXT("bone"), Bone);
				Out.Dropped.Add(FString::Printf(
					TEXT("ordinary_bottom %s: the same collider is already in ordinary_other (the shared set)"),
					*Bone));
				continue;
			}
			Group = TEXT("bottom_extra");
			++Out.OrdinaryBottomExtra;
		}
		FVector A, B;
		if (!ReadVector(Row, TEXT("a"), A) || !ReadVector(Row, TEXT("b"), B))
		{ Error = FString::Printf(TEXT("collider row of %s has no a/b"), *Group); return false; }
		FKKColliderShape Shape;
		Shape.Group = Group;
		Row->TryGetStringField(TEXT("bone"), Shape.Bone);
		Shape.bInside = Row->GetBoolField(TEXT("inside"));
		Shape.UnityA = A;
		// The world matrix's translation column: rows of four, so [r][3].
		if (const TArray<TSharedPtr<FJsonValue>>* Mat; Row->TryGetArrayField(TEXT("world"), Mat) && Mat->Num() == 4)
		{
			double Xyz[3] = { 0, 0, 0 };
			bool bGood = true;
			for (int32 R = 0; R < 3 && bGood; ++R)
			{
				const TArray<TSharedPtr<FJsonValue>>* MatRow = nullptr;
				if ((*Mat)[R]->TryGetArray(MatRow) && MatRow->Num() == 4) Xyz[R] = (*MatRow)[3]->AsNumber();
				else bGood = false;
			}
			if (bGood) Shape.UnityBone = FVector(Xyz[0], Xyz[1], Xyz[2]);
			else { Error = FString::Printf(TEXT("collider row of %s has a malformed world matrix"), *Group); return false; }
		}
		const double Radius = Row->GetNumberField(TEXT("draw_radius"));
		// The same transform carries the radius, measured along her Unity x. Under a non-uniform actor scale
		// the real surface is an ellipsoid and the wire sphere approximates it; nothing scales the radius by
		// a number picked here.
		const auto ToWorld = [&ActorToWorld](const FVector& Unity)
		{ return ActorToWorld.TransformPosition(AKKPreviewActor::UnityToActorLocal(Unity)); };
		const double WorldRadius = Radius == 0.0 ? 0.0
			: (ToWorld(A + FVector(Radius, 0, 0)) - ToWorld(A)).Length();
		Shape.Spheres.Add({ ToWorld(A), WorldRadius });
		if (!Row->GetBoolField(TEXT("sphere"))) Shape.Spheres.Add({ ToWorld(B), WorldRadius });
		if (WorldRadius <= 0.0) ++Out.ZeroRadius;
		Out.Shapes.Add(MoveTemp(Shape));
	}
	Error.Reset();
	return true;
}

#if ENABLE_DRAW_DEBUG
#include "DrawDebugHelpers.h"
#include "Engine/Engine.h"

static TAutoConsoleVariable<int32> CVarOkReaderShowColliders(TEXT("ok.Reader.ShowColliders"), 0,
	TEXT("1: draw each character's posed DynamicBone colliders the way the original's own gizmo draws them, ")
	TEXT("with the group counts and the legend on screen. Read-only; it changes no collision."),
	ECVF_Default);

namespace
{
/** Line weight per group, so the four are told apart without a second colour axis (colour is m_Bound's). */
float GroupThickness(const FString& Group)
{
	if (Group == TEXT("native")) return 0.4f;
	if (Group == TEXT("ordinary_other")) return 1.2f;
	if (Group == TEXT("bottom_extra")) return 2.0f;
	return 2.8f; // breast
}
}

void KKDrawColliderOverlay(const AKKPreviewActor& Actor, const FKKColliderOverlay& Overlay, int32 MessageKey)
{
	const UWorld* World = Actor.GetWorld();
	if (!World) return;
	for (const FKKColliderShape& Shape : Overlay.Shapes)
	{
		const FColor Color = Shape.Color().ToFColor(false);
		const float Thickness = GroupThickness(Shape.Group);
		// A zero radius is authored, and the authored gizmo then draws a sphere of radius zero -- nothing at
		// all. Ours is a line through the two centres instead, so those colliders are visible rather than
		// silently missing; it is our addition, not the original's drawing.
		const bool bDegenerate = Shape.Spheres[0].Radius <= KINDA_SMALL_NUMBER;
		if (bDegenerate)
		{
			const FVector End = Shape.Spheres.Last().Center;
			if ((End - Shape.Spheres[0].Center).IsNearlyZero())
				DrawDebugPoint(World, Shape.Spheres[0].Center, 6.f, Color, false, -1.f, 0);
			else
				DrawDebugLine(World, Shape.Spheres[0].Center, End, Color, false, -1.f, 0, Thickness);
			continue;
		}
		for (const FKKColliderSphere& Sphere : Shape.Spheres)
			DrawDebugSphere(World, Sphere.Center, Sphere.Radius, 16, Color, false, -1.f, 0, Thickness);
	}
	if (GEngine)
	{
		// The on-screen lines are AddOnScreenDebugMessage's, which draws over the whole viewport: at
		// 1600x1000 they run across the reader's left panel. Expected, not a defect -- this is debug output
		// and the legend moves into the text table if a reader checkbox is ever added (Docs/READER_I18N.md).
		GEngine->AddOnScreenDebugMessage(MessageKey, 0.f, FColor::White, Overlay.CountLine());
		int32 Key = MessageKey + 1;
		for (const FString& Line : Overlay.Dropped)
			GEngine->AddOnScreenDebugMessage(Key++, 0.f, FColor::Yellow, TEXT("not drawn: ") + Line);
		for (const FString& Line : FKKColliderOverlay::Legend())
			GEngine->AddOnScreenDebugMessage(Key++, 0.f, FColor::Silver, Line);
	}
}

void KKTickColliderOverlay(AKKPreviewActor& Actor)
{
	if (CVarOkReaderShowColliders.GetValueOnGameThread() == 0 || !Actor.Session.IsOpen()) return;
	FKKColliderOverlay Overlay;
	FString Error;
	if (!KKParseColliderOverlay(Actor.Session.BodyCollidersJson(), Actor.GetActorTransform(), Overlay, Error))
	{
		// A failure must not look like "she has no colliders".
		if (GEngine) GEngine->AddOnScreenDebugMessage(int32(GetTypeHash(Actor.GetName())), 0.f, FColor::Red,
			FString::Printf(TEXT("OK colliders FAILED: %s"), *Error));
		return;
	}
	KKDrawColliderOverlay(Actor, Overlay, int32(GetTypeHash(Actor.GetName())) & 0x0fffffff);
}
#else
void KKTickColliderOverlay(AKKPreviewActor&) {}
#endif
