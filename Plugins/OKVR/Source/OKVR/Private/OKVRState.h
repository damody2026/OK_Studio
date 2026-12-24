#pragma once
#include "OKVR.h"
#include "Subsystems/WorldSubsystem.h"
#include "OKVRState.generated.h"

class AOKVRPanel;class UWidgetInteractionComponent;class UInstancedStaticMeshComponent;class UMaterialInstanceDynamic;class UInputAction;class UInputMappingContext;

namespace OKVR
{
	struct FHandNow
	{
		FTransform Room=FTransform::Identity;	// in the room: cm, its floor at 0
		bool bTracked=false;
		float Squeeze[2]={0.f,0.f};				// trigger, grip
		bool Down[int32(EButton::Num)]={},Before[int32(EButton::Num)]={},Said[int32(EButton::Num)]={};	// Said: by ok.VR, taken with the next frame
		FVector2D Stick=FVector2D::ZeroVector;
		TArray<FVector> Ray;FLinearColor RayColor=FLinearColor::White;bool bRayMark=false,bRayStays=false;	// DrawRay; stays: ok.VR arc
		int32 RayShown=0;	// pieces drawn last
	};
	struct FState
	{
		FTransform Head=FTransform(FRotator::ZeroRotator,FVector(0,0,160));	// in the room
		FHandNow Hands[2];
		// The room in the world: a heading and the place of its floor. What is laid there is `Middle`, a place in the room.
		bool bFollow=true;FVector Camera=FVector::ZeroVector;float CameraYaw=0.f;bool bCamera=false;
		FVector Floor=FVector::ZeroVector;float Yaw=0.f;
		FVector Middle=FVector(0,0,160);float MiddleYaw=0.f;
		float FadeNow=0.f,FadeTo=0.f,FadeSpeed=0.f,Vignette=0.f;FLinearColor FadeColor=FLinearColor::Black;
		float LightYaw=0.f;bool bLight=false,bLightTurns=false;	// see LightForward
		FTransform Room() const;	// room to world
	};
	FState& State();
	void ApplySettings();	// OKVRSettings.cpp: the engine's variables while VR draws
	bool IsKeyboard(const AOKVRPanel* Panel);
}

// The hands in a world: a beam each, and the mouse of whatever board it points at.
UCLASS()
class UOKVRWorld:public UTickableWorldSubsystem
{
	GENERATED_BODY()
public:
	virtual bool ShouldCreateSubsystem(UObject* Outer) const override;
	virtual void Initialize(FSubsystemCollectionBase& Collection) override;
	virtual void Deinitialize() override;
	virtual void Tick(float DeltaTime) override;
	virtual bool IsTickableWhenPaused() const override{return true;}
	virtual TStatId GetStatId() const override{RETURN_QUICK_DECLARE_CYCLE_STAT(UOKVRWorld,STATGROUP_Tickables);}
	void ReadHeadset(APlayerController* Player);
	// The letters were put away by hand: the box may still be in use, and they come back only when it is pressed again.
	void ForgetTyped(){Typed.Reset();bKeys=false;}
	UWidgetInteractionComponent* MouseOf(OKVR::EHand Hand) const{return Mice.IsValidIndex(int32(Hand))?Mice[int32(Hand)].Get():nullptr;}
	// The last frames, ms, for ok.VR state.
	TArray<float> Frames;int32 FrameNext=0;double FrameAt=0.;
	bool HandsSeen() const;	// drawn in the last half second, not only asked for
	UPROPERTY() TArray<TObjectPtr<AOKVRPanel>> Panels;
	struct FAt{TWeakObjectPtr<AOKVRPanel> Panel;FVector2D Pixel=FVector2D::ZeroVector;float Distance=0.f;};
	FAt At[2];
private:
	// A board taken by the grip: with one hand it goes along, with both it also grows and shrinks.
	struct FGrab{TWeakObjectPtr<AOKVRPanel> Panel;FTransform Offset;};
	FGrab Grab[2];
	float GrabApart=0.f,GrabScale=1.f;
	void Carry(float DeltaTime);void Keys(float DeltaTime);
	float MenuHeld=0.f,KeysNext=0.f;
	TWeakObjectPtr<AOKVRPanel> Typed;
	int32 TypedBy=1;
	bool bKeys=false;
	void StartFrame(UWorld* World,ELevelTick,float DeltaTime);
	FDelegateHandle Started;
	void MakeHands();
	void DrawLine(int32 Side,TConstArrayView<FVector> Points,const FLinearColor& Color,bool bMark);
	UPROPERTY() TObjectPtr<AActor> Hands;
	UPROPERTY() TArray<TObjectPtr<UWidgetInteractionComponent>> Mice;
	UPROPERTY() TArray<TObjectPtr<UInstancedStaticMeshComponent>> Beams;	// a line is pieces of one mesh
	UPROPERTY() TArray<TObjectPtr<UMaterialInstanceDynamic>> BeamColors;
	UPROPERTY() TObjectPtr<UInputMappingContext> Context;
	UPROPERTY() TArray<TObjectPtr<UInputAction>> Actions;	// Left then Right, by EAct
	bool bAttached=false;
};
