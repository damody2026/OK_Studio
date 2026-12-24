#include "OKVRPanel.h"
#include "OKVRState.h"
#include "Components/WidgetComponent.h"
#include "Engine/World.h"
#include "Containers/Ticker.h"

AOKVRPanel::AOKVRPanel()
{
	PrimaryActorTick.bCanEverTick=true;PrimaryActorTick.TickGroup=TG_PostUpdateWork;
	Widget=CreateDefaultSubobject<UWidgetComponent>(TEXT("Board"));SetRootComponent(Widget);
	Widget->SetCollisionEnabled(ECollisionEnabled::NoCollision);Widget->SetCastShadow(false);
	Widget->SetBlendMode(EWidgetBlendMode::Transparent);Widget->SetTwoSided(false);
	Widget->SetWindowFocusable(false);
}
AOKVRPanel* AOKVRPanel::Open(UWorld* World,const TSharedRef<SWidget>& Of,const FIntPoint& Size,float WidthCm)
{
	auto* Hands=World?World->GetSubsystem<UOKVRWorld>():nullptr;
	if(!Hands)return nullptr;	// no VR here
	FActorSpawnParameters P;P.ObjectFlags|=RF_Transient;
	auto* Panel=World->SpawnActor<AOKVRPanel>(P);
	if(!Panel)return nullptr;
	Panel->Pixels=Size.ComponentMax(FIntPoint(1,1));
	Panel->Widget->SetDrawSize(FVector2D(Panel->Pixels));Panel->Widget->SetSlateWidget(Of);
	Panel->SetActorScale3D(FVector(WidthCm/Panel->Pixels.X));
	Hands->Panels.Add(Panel);
	Panel->PlaceInFront();
	return Panel;
}
void AOKVRPanel::PlaceInFront(float DistanceCm,float BelowEyesCm)
{
	bHeld=false;bPlaced=bInRoom=true;Distance=DistanceCm;Below=BelowEyesCm;
	const FTransform Head=OKVR::Head();
	const FRotator Ahead(0,Head.Rotator().Yaw,0);
	const FVector At=Head.GetLocation()+Ahead.Vector()*Distance-FVector(0,0,Below);
	SetActorLocationAndRotation(At,(Head.GetLocation()-At).Rotation());	// its face is along X
	InRoom=FTransform(GetActorQuat(),At)*OKVR::State().Room().Inverse();
}
void AOKVRPanel::PlaceAt(const FVector& Where,const FRotator& Facing)
{
	bHeld=bPlaced=bInRoom=false;
	SetActorLocationAndRotation(Where,Facing);
}
void AOKVRPanel::PlaceAt(const FVector& Where)
{
	const FVector To=OKVR::Head().GetLocation()-Where;
	PlaceAt(Where,FRotator(0,FMath::RadiansToDegrees(FMath::Atan2(To.Y,To.X)),0));
}
void AOKVRPanel::HoldIn(OKVR::EHand Hand,const FTransform& Offset){bHeld=true;HeldBy=Hand;HeldAt=Offset;}
void AOKVRPanel::CarryTo(const FTransform& Where)
{
	const FRotator Turned=Where.Rotator();
	SetActorTransform(FTransform(FRotator(Turned.Pitch,Turned.Yaw,0.f),Where.GetLocation(),Where.GetScale3D()));	// never tilted
	FollowDegrees=0.f;bPlaced=bInRoom;	// one of the world's stays the world's
	if(bInRoom)InRoom=FTransform(GetActorQuat(),GetActorLocation())*OKVR::State().Room().Inverse();
}
void AOKVRPanel::Leave()
{
	Show(false);
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Weak=TWeakObjectPtr<AOKVRPanel>(this)](float){if(Weak.IsValid())Weak->Destroy();return false;}));
}
bool AOKVRPanel::Hit(const FVector& From,const FVector& Along,FVector2D& Pixel,float& Out) const
{
	if(!bShown)return false;
	const FTransform T=Widget->GetComponentTransform();
	const FVector Face=T.GetUnitAxis(EAxis::X);
	const double Toward=Along|Face;
	if(Toward>-1e-3)return false;	// along it, or from behind
	const double D=((T.GetLocation()-From)|Face)/Toward;
	if(D<=0.)return false;
	const FVector L=T.InverseTransformPosition(From+Along*D);
	Pixel=FVector2D(Pixels.X*.5-L.Y,Pixels.Y*.5-L.Z);Out=D;
	return Pixel.X>=0&&Pixel.Y>=0&&Pixel.X<Pixels.X&&Pixel.Y<Pixels.Y;
}
bool AOKVRPanel::SeenThrough(const FVector& World,FVector2D& Pixel) const
{
	const FTransform T=Widget->GetComponentTransform();const FVector Head=OKVR::Head().GetLocation(),Face=T.GetUnitAxis(EAxis::X),To=World-Head;
	const double Toward=To|Face,Near=(T.GetLocation()-Head)|Face;
	if(Near>-1e-3||Toward>-1e-3)return false;	// the head is not in front of it, or the place is not that way
	const FVector L=T.InverseTransformPosition(Head+To*(Near/Toward));
	Pixel=FVector2D(Pixels.X*.5-L.Y,Pixels.Y*.5-L.Z);return true;
}
void AOKVRPanel::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	if(bHeld)
	{
		FTransform Hand;
		if(OKVR::Hand(HeldBy,Hand)){const FTransform At=HeldAt*Hand;SetActorLocationAndRotation(At.GetLocation(),At.GetRotation());}
	}
	else if(bPlaced)
	{
		if(bInRoom){const FTransform Now=InRoom*OKVR::State().Room();SetActorLocationAndRotation(Now.GetLocation(),Now.GetRotation());}
		if(FollowDegrees<=0.f)return;
		const FTransform Head=OKVR::Head();const FVector To=GetActorLocation()-Head.GetLocation();
		if(FMath::Abs(FMath::FindDeltaAngleDegrees(Head.Rotator().Yaw,To.Rotation().Yaw))>FollowDegrees||FMath::Abs(To.Size2D()-Distance)>Distance)PlaceInFront(Distance,Below);
	}
}
