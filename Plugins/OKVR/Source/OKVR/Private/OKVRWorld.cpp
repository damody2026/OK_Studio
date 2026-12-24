// The headset and the hands of one world: poses and buttons read, the beams, and each hand the mouse of the board it points at.
#include "OKVRState.h"
#include "OKVRPanel.h"
#include "Components/InstancedStaticMeshComponent.h"
#include "Components/WidgetComponent.h"
#include "Components/WidgetInteractionComponent.h"
#include "Engine/Engine.h"
#include "Engine/StaticMesh.h"
#include "Engine/World.h"
#include "EnhancedInputSubsystems.h"
#include "EnhancedPlayerInput.h"
#include "Features/IModularFeatures.h"
#include "GameFramework/PlayerController.h"
#include "IMotionController.h"
#include "IXRTrackingSystem.h"
#include "InputAction.h"
#include "InputMappingContext.h"
#include "Materials/MaterialInstanceDynamic.h"

namespace
{
// One action per hand and use; the OpenXR input plugin gives them their values (OpenXRInput.cpp, BuildEnhancedActions).
enum EAct{Act_Trigger,Act_Grip,Act_A,Act_B,Act_Stick,Act_Menu,Act_X,Act_Y,Act_Num};
struct FMap{const TCHAR* Name;bool bAxis;const TCHAR* Touch[2];const TCHAR* Index[2];};
const FMap Maps[Act_Num]={
	{TEXT("Trigger"),true,{TEXT("OculusTouch_Left_Trigger_Axis"),TEXT("OculusTouch_Right_Trigger_Axis")},{TEXT("ValveIndex_Left_Trigger_Axis"),TEXT("ValveIndex_Right_Trigger_Axis")}},
	{TEXT("Grip"),true,{TEXT("OculusTouch_Left_Grip_Axis"),TEXT("OculusTouch_Right_Grip_Axis")},{TEXT("ValveIndex_Left_Grip_Axis"),TEXT("ValveIndex_Right_Grip_Axis")}},
	{TEXT("A"),false,{TEXT("OculusTouch_Left_X_Click"),TEXT("OculusTouch_Right_A_Click")},{TEXT("ValveIndex_Left_A_Click"),TEXT("ValveIndex_Right_A_Click")}},
	{TEXT("B"),false,{TEXT("OculusTouch_Left_Y_Click"),TEXT("OculusTouch_Right_B_Click")},{TEXT("ValveIndex_Left_B_Click"),TEXT("ValveIndex_Right_B_Click")}},
	{TEXT("Stick"),false,{TEXT("OculusTouch_Left_Thumbstick_Click"),TEXT("OculusTouch_Right_Thumbstick_Click")},{TEXT("ValveIndex_Left_Thumbstick_Click"),TEXT("ValveIndex_Right_Thumbstick_Click")}},
	{TEXT("Menu"),false,{TEXT("OculusTouch_Left_Menu_Click"),nullptr},{TEXT("ValveIndex_Left_System_Click"),nullptr}},
	{TEXT("StickX"),true,{TEXT("OculusTouch_Left_Thumbstick_X"),TEXT("OculusTouch_Right_Thumbstick_X")},{TEXT("ValveIndex_Left_Thumbstick_X"),TEXT("ValveIndex_Right_Thumbstick_X")}},
	{TEXT("StickY"),true,{TEXT("OculusTouch_Left_Thumbstick_Y"),TEXT("OculusTouch_Right_Thumbstick_Y")},{TEXT("ValveIndex_Left_Thumbstick_Y"),TEXT("ValveIndex_Right_Thumbstick_Y")}},
};
const TCHAR* SideNames[]={TEXT("Left"),TEXT("Right")};
}

bool UOKVRWorld::ShouldCreateSubsystem(UObject* Outer) const
{
	const UWorld* World=Cast<UWorld>(Outer);
	return OKVR::Wanted()&&World&&World->IsGameWorld()&&Super::ShouldCreateSubsystem(Outer);
}

void UOKVRWorld::Initialize(FSubsystemCollectionBase& Collection)
{
	Super::Initialize(Collection);
	Started=FWorldDelegates::OnWorldTickStart.AddUObject(this,&UOKVRWorld::StartFrame);
}
void UOKVRWorld::Deinitialize(){FWorldDelegates::OnWorldTickStart.Remove(Started);Super::Deinitialize();}

// Before anything of the world ticks: every scene sees the same poses, and a press in one frame, once.
void UOKVRWorld::StartFrame(UWorld* World,ELevelTick,float DeltaTime)
{
	if(World!=GetWorld())return;
	// Said once each way: the first thing to look for in the log when a headset stays dark.
	static int32 Said=-1;const int32 Now=OKVR::Active();
	if(Said!=Now){Said=Now;UE_LOG(LogTemp,Display,TEXT("OK VR: both eyes %s"),Now?TEXT("are drawn"):TEXT("are not drawn"));}
	if(!Now)return;
	for(auto& H:OKVR::State().Hands)
	{
		FMemory::Memcpy(H.Before,H.Down,sizeof(H.Before));
		if(OKVR::Fake())FMemory::Memcpy(H.Down,H.Said,sizeof(H.Down));
	}
	if(!OKVR::Fake())ReadHeadset(World->GetFirstPlayerController());
	// The light starts to follow at 50 degrees off and stops when it has caught up: never with the small turns of a head.
	auto& S=OKVR::State();const float Yaw=OKVR::Head().Rotator().Yaw,Off=FMath::FindDeltaAngleDegrees(S.LightYaw,Yaw);
	if(!S.bLight){S.LightYaw=Yaw;S.bLight=true;return;}
	if(FMath::Abs(Off)>50.f)S.bLightTurns=true;else if(FMath::Abs(Off)<2.f)S.bLightTurns=false;
	if(S.bLightTurns)S.LightYaw=FRotator::NormalizeAxis(S.LightYaw+Off*FMath::Min(1.f,DeltaTime*1.5f));
}

void UOKVRWorld::ReadHeadset(APlayerController* Player)
{
	OKVR::FState& S=OKVR::State();
	auto* System=GEngine->XRSystem.Get();
	if(!System||!Player)return;
	FQuat Q;FVector L;
	if(System->GetCurrentPose(IXRTrackingSystem::HMDDeviceId,Q,L))S.Head=FTransform(Q,L);
	auto Motions=IModularFeatures::Get().GetModularFeatureImplementations<IMotionController>(IMotionController::GetModularFeatureName());
	if(!Context)
	{
		System->SetTrackingOrigin(EHMDTrackingOrigin::Stage);	// the floor at 0
		Context=NewObject<UInputMappingContext>(this,TEXT("OKVRHands"));
		for(int32 Side=0;Side<2;++Side)for(const FMap& Map:Maps)
		{
			auto* Action=NewObject<UInputAction>(this,*FString::Printf(TEXT("OKVR%s%s"),SideNames[Side],Map.Name));
			Action->ValueType=Map.bAxis?EInputActionValueType::Axis1D:EInputActionValueType::Boolean;
			Action->ActionDescription=FText::FromString(FString::Printf(TEXT("%s %s"),SideNames[Side],Map.Name));
			Actions.Add(Action);
			for(const TCHAR* Key:{Map.Touch[Side],Map.Index[Side]})if(Key)Context->MapKey(Action,FKey(Key));
		}
		for(auto* M:Motions)bAttached|=M->AttachInputMappingContexts({Context});
		if(!bAttached)UE_LOG(LogTemp,Warning,TEXT("OK VR: the hands' buttons could not be given to OpenXR"));
	}
	auto* Input=ULocalPlayer::GetSubsystem<UEnhancedInputLocalPlayerSubsystem>(Player->GetLocalPlayer());
	if(Input&&!Input->HasMappingContext(Context))Input->AddMappingContext(Context,0);
	const auto* Values=Input?Input->GetPlayerInput():nullptr;
	for(int32 Side=0;Side<2;++Side)
	{
		OKVR::FHandNow& H=S.Hands[Side];H.bTracked=false;
		for(auto* M:Motions)for(const TCHAR* Kind:{TEXT("Aim"),TEXT("")})
		{
			FRotator R;FVector P;
			if(H.bTracked||!M->GetControllerOrientationAndPosition(0,*FString::Printf(TEXT("%s%s"),SideNames[Side],Kind),R,P,100.f))continue;
			H.Room=FTransform(R,P);H.bTracked=true;
		}
		const auto Value=[&](EAct A){return Values?Values->GetActionValue(Actions[Side*Act_Num+A]).Get<FInputActionValue::Axis1D>():0.f;};
		H.Squeeze[0]=Value(Act_Trigger);H.Squeeze[1]=Value(Act_Grip);
		// Let go lower than taken: a finger resting at the edge would click on and off.
		for(int32 B=0;B<2;++B)H.Down[B]=H.Squeeze[B]>(H.Down[B]?.4f:.6f);
		for(int32 B=Act_A;B<=Act_Menu;++B)H.Down[B]=Values&&Values->GetActionValue(Actions[Side*Act_Num+B]).Get<bool>();
		H.Stick=FVector2D(Value(Act_X),Value(Act_Y));
	}
}

bool UOKVRWorld::HandsSeen() const{for(const auto& Beam:Beams)if(Beam->IsVisible()&&Beam->WasRecentlyRendered(.5f))return true;return false;}

void UOKVRWorld::MakeHands()
{
	FActorSpawnParameters P;P.ObjectFlags|=RF_Transient;
	Hands=GetWorld()->SpawnActor<AActor>(P);
	auto* Root=NewObject<USceneComponent>(Hands);Hands->SetRootComponent(Root);Root->RegisterComponent();
	auto* Shape=LoadObject<UStaticMesh>(nullptr,TEXT("/Engine/BasicShapes/Cylinder.Cylinder"));
	for(int32 Side=0;Side<2;++Side)
	{
		auto* Mouse=NewObject<UWidgetInteractionComponent>(Hands);
		Mouse->VirtualUserIndex=8+Side;Mouse->PointerIndex=Side;Mouse->InteractionSource=EWidgetInteractionSource::Custom;Mouse->bShowDebug=false;
		Mouse->SetupAttachment(Root);Mouse->RegisterComponent();Mice.Add(Mouse);
		auto* Beam=NewObject<UInstancedStaticMeshComponent>(Hands);Beam->SetStaticMesh(Shape);
		auto* Color=UMaterialInstanceDynamic::Create(LoadObject<UMaterialInterface>(nullptr,TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial")),this);
		Beam->SetMaterial(0,Color);BeamColors.Add(Color);
		Beam->SetCollisionEnabled(ECollisionEnabled::NoCollision);Beam->SetCastShadow(false);
		Beam->SetupAttachment(Root);Beam->RegisterComponent();Beams.Add(Beam);
	}
}

// The cylinder is 100 cm along its Z and 100 cm across: a piece of the line, or laid flat the ring where it lands.
void UOKVRWorld::DrawLine(int32 Side,TConstArrayView<FVector> Points,const FLinearColor& Color,bool bMark)
{
	auto* Beam=Beams[Side].Get();TArray<FTransform> Pieces;
	for(int32 I=1;I<Points.Num();++I)
	{
		const FVector Way=Points[I]-Points[I-1];const double Long=Way.Size();
		if(Long>.01)Pieces.Emplace(FRotationMatrix::MakeFromZ(Way).ToQuat(),(Points[I]+Points[I-1])*.5,FVector(.006,.006,Long*.01));
	}
	if(bMark&&Points.Num())Pieces.Emplace(FQuat::Identity,Points.Last()+FVector(0,0,1),FVector(.45,.45,.005));
	OKVR::State().Hands[Side].RayShown=Pieces.Num();
	Beam->SetVisibility(Pieces.Num()>0);
	if(Pieces.IsEmpty())return;
	if(Beam->GetInstanceCount()==Pieces.Num())Beam->BatchUpdateInstancesTransforms(0,Pieces,true,true,true);
	else{Beam->ClearInstances();Beam->AddInstances(Pieces,false,true);}
	BeamColors[Side]->SetVectorParameterValue(TEXT("Color"),Color);
}

void UOKVRWorld::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);
	OKVR::FState& S=OKVR::State();
	if(!OKVR::Active())return;
	if(!Hands)MakeHands();
	if(S.FadeNow!=S.FadeTo)S.FadeNow=FMath::FInterpConstantTo(S.FadeNow,S.FadeTo,FMath::Min(DeltaTime,.1f),S.FadeSpeed);
	Panels.RemoveAll([](const TObjectPtr<AOKVRPanel>& P){return !IsValid(P);});
	// What a scene's sweep of the world hid or put to sleep is brought back (AOKVRPanel::Show).
	const auto Keep=[](AActor* Actor,bool bShow){if(Actor->IsHidden()==bShow)Actor->SetActorHiddenInGame(!bShow);};
	Keep(Hands,true);
	for(AOKVRPanel* Panel:Panels){Keep(Panel,Panel->Shown());if(!Panel->IsActorTickEnabled())Panel->SetActorTickEnabled(true);if(!Panel->Board()->IsVisible())Panel->Board()->SetVisibility(true);}
	for(int32 Side=0;Side<2;++Side)
	{
		const auto Which=OKVR::EHand(Side);
		FTransform Hand;const bool bHand=OKVR::Hand(Which,Hand);
		FAt Now;Now.Distance=300.f;
		const FVector From=Hand.GetLocation(),Along=Hand.GetUnitAxis(EAxis::X);
		if(bHand)for(AOKVRPanel* Panel:Panels)
		{
			FVector2D Pixel;float Far;
			if(Panel->Hit(From,Along,Pixel,Far)&&Far<Now.Distance){Now.Panel=Panel;Now.Pixel=Pixel;Now.Distance=Far;}
		}
		At[Side]=Now;
		auto* Mouse=Mice[Side].Get();
		FHitResult Hit;Hit.TraceStart=From;Hit.TraceEnd=From+Along*Now.Distance;
		if(auto* Panel=Now.Panel.Get()){Hit.bBlockingHit=true;Hit.Component=Panel->Board();Hit.HitObjectHandle=FActorInstanceHandle(Panel);Hit.Location=Hit.ImpactPoint=Hit.TraceEnd;Hit.Distance=Now.Distance;}
		Mouse->SetCustomHitResult(Hit);
		if(OKVR::Pressed(Which,OKVR::EButton::Trigger)&&Now.Panel.IsValid())Mouse->PressPointerKey(EKeys::LeftMouseButton);
		if(OKVR::Released(Which,OKVR::EButton::Trigger))Mouse->ReleasePointerKey(EKeys::LeftMouseButton);
		if(Now.Panel.IsValid()&&FMath::Abs(OKVR::Stick(Which).Y)>.3f)Mouse->ScrollWheel(OKVR::Stick(Which).Y*DeltaTime*8.f);
		OKVR::FHandNow& H=S.Hands[Side];
		const bool bOwn=H.Ray.Num()<2;
		if(bOwn&&bHand)H.Ray={From,Hit.TraceEnd};
		DrawLine(Side,bHand?TConstArrayView<FVector>(H.Ray):TConstArrayView<FVector>(),bOwn?FLinearColor::White:H.RayColor,!bOwn&&H.bRayMark);
		if(bOwn||!H.bRayStays)H.Ray.Reset();
	}
}
