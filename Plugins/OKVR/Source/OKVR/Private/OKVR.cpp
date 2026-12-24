// The switch, the runtime kept out, the view, and what the scenes ask (OKVR.h).
#include "OKVR.h"
#include "OKVRState.h"
#include "OKVRPanel.h"
#include "OKVRNumberPad.h"
#include "OKVRSettings.h"
#include "Camera/PlayerCameraManager.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/World.h"
#include "Features/IModularFeatures.h"
#include "ShaderCompiler.h"
#include "DynamicRHI.h"
#include "Windows/WindowsHWrapper.h"
#include "GameFramework/PlayerController.h"
#include "HAL/IConsoleManager.h"
#include "IHeadMountedDisplayModule.h"
#include "Misc/CommandLine.h"
#include "Misc/CoreDelegates.h"
#include "Misc/Parse.h"
#include "Modules/ModuleManager.h"
#include "SceneView.h"
#include "SceneViewExtension.h"
#include "Serialization/JsonSerializer.h"
#include "IXRTrackingSystem.h"
#include "StereoRendering.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Input/SSlider.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/SWindow.h"
#include "Components/WidgetComponent.h"
#include "Widgets/Text/STextBlock.h"

DEFINE_LOG_CATEGORY_STATIC(LogOKVR,Log,All);

namespace OKVR
{
namespace
{
bool GWanted=false,GFake=false;
TAutoConsoleVariable<float> CVarTargetMs(TEXT("ok.VR.TargetMs"),1000.f/120.f,TEXT("A frame is to take no longer than this, ms (120 Hz). ok.VR state says how the last ones did."));
float Heading(const FRotator& R){return R.Yaw;}
float Heading(const FQuat& Q)
{
	// Looking nearly straight up or down, the way the top of the head points says more than the nose.
	const FVector X=Q.GetAxisX();
	const FVector F=FMath::Abs(X.Z)>.9?Q.GetAxisZ()*(X.Z>0?-1.:1.):X;
	return FMath::RadiansToDegrees(FMath::Atan2(F.Y,F.X));
}

class FView final:public FSceneViewExtensionBase
{
public:
	FView(const FAutoRegister& Register):FSceneViewExtensionBase(Register){}
	virtual void SetupViewPoint(APlayerController* Player,FMinimalViewInfo& View) override
	{
		FState& S=State();
		// What the scene's camera would show; the followed place is this frame's.
		S.Camera=View.Location;S.CameraYaw=Heading(View.Rotation);S.bCamera=true;
		const FTransform At=Head();
		View.Location=At.GetLocation();View.Rotation=At.Rotator();
	}
	virtual void SetupViewFamily(FSceneViewFamily&) override{}
	virtual void SetupView(FSceneViewFamily&,FSceneView& View) override
	{
		const FState& S=State();
		if(S.FadeNow>0.f){FLinearColor C=S.FadeColor;C.A=S.FadeNow;View.OverlayColor=C;}
		if(S.Vignette>0.f)View.FinalPostProcessSettings.VignetteIntensity=FMath::Max(View.FinalPostProcessSettings.VignetteIntensity,3.f*S.Vignette);
	}
	virtual void BeginRenderViewFamily(FSceneViewFamily&) override{}
	virtual bool IsActiveThisFrame_Internal(const FSceneViewExtensionContext& Context) const override
	{
		return Active()&&Context.Viewport&&GEngine&&GEngine->GameViewport&&Context.Viewport==GEngine->GameViewport->Viewport;
	}
};
TSharedPtr<FView,ESPMode::ThreadSafe> GView;
}

FState& State(){static FState S;return S;}
FTransform FState::Room() const
{
	const FQuat Turn(FVector::UpVector,FMath::DegreesToRadians((bFollow?CameraYaw:Yaw)-MiddleYaw));
	const FVector To=bFollow?Camera:Floor;
	// Standing: their height is their own. Sitting: from where their eyes were when they last recentred to a standing person's.
	const OKVR::FSettings Set=OKVR::Settings();const FVector From=bFollow?Middle:FVector(Middle.X,Middle.Y,Set.bSeated?Middle.Z-Set.EyeHeight:0.);
	return FTransform(Turn,To-Turn.RotateVector(From));
}

bool Wanted(){return GWanted;}
bool Fake(){return GFake;}
bool Active(){return GWanted&&GEngine&&GEngine->StereoRenderingDevice.IsValid()&&GEngine->StereoRenderingDevice->IsStereoEnabled();}
void FollowCamera(){State().bFollow=true;}
void StandAt(const FVector& Floor,float Yaw){FState& S=State();S.bFollow=false;S.Floor=Floor;S.Yaw=Yaw;}
void TurnBy(float Degrees)
{
	FState& S=State();
	const FVector Was=Head().GetLocation();
	if(S.bFollow){S.MiddleYaw-=Degrees;S.Camera+=Was-Head().GetLocation();return;}
	S.Yaw+=Degrees;
	const FVector Moved=Was-Head().GetLocation();S.Floor+=FVector(Moved.X,Moved.Y,0);
}
void Recenter(){FState& S=State();S.Middle=S.Head.GetLocation();S.MiddleYaw=Heading(S.Head.GetRotation());}
FTransform Head(){const FState& S=State();return S.Head*S.Room();}
bool Hand(EHand Which,FTransform& Out)
{
	const FState& S=State();const FHandNow& H=S.Hands[int32(Which)];
	if(!Active()||!H.bTracked)return false;
	Out=H.Room*S.Room();return true;
}
bool Down(EHand W,EButton B){return Active()&&State().Hands[int32(W)].Down[int32(B)];}
bool Pressed(EHand W,EButton B){const FHandNow& H=State().Hands[int32(W)];return Active()&&H.Down[int32(B)]&&!H.Before[int32(B)];}
bool Released(EHand W,EButton B){const FHandNow& H=State().Hands[int32(W)];return Active()&&!H.Down[int32(B)]&&H.Before[int32(B)];}
float Squeeze(EHand W,EButton B){return Active()&&(B==EButton::Trigger||B==EButton::Grip)?State().Hands[int32(W)].Squeeze[B==EButton::Grip]:0.f;}
FVector2D Stick(EHand W){return Active()?State().Hands[int32(W)].Stick:FVector2D::ZeroVector;}
FVector LightForward(const FVector& CameraForward)
{
	const FState& S=State();
	return Active()&&S.bLight?FRotator(-10.f,S.LightYaw,0.f).Vector():CameraForward;
}
void DrawRay(EHand W,TConstArrayView<FVector> Points,const FLinearColor& Color,bool bMarkEnd)
{
	if(!Active())return;
	FHandNow& H=State().Hands[int32(W)];H.Ray=TArray<FVector>(Points);H.RayColor=Color;H.bRayMark=bMarkEnd;H.bRayStays=false;
}
TArray<FVector> ArcTo(const FVector& From,const FVector& Land)
{
	const FVector Way=Land-From;TArray<FVector> Out;const double Rise=FMath::Clamp(Way.Size2D()*.2,10.,80.);
	for(int32 I=0;I<=20;++I){const double T=I/20.;Out.Add(From+Way*T+FVector(0,0,Rise*4.*T*(1.-T)));}
	return Out;
}
TArray<FVector> ArcThrown(const FVector& From,const FVector& Along,float FloorZ,float Speed)
{
	// z: from + v t - g t^2 / 2 = floor
	const FVector V=Along.GetSafeNormal()*Speed;const double G=980.,Under=V.Z*V.Z+2.*G*(From.Z-FloorZ);
	TArray<FVector> Out;if(Under<0.)return Out;
	const double End=(V.Z+FMath::Sqrt(Under))/G;
	if(End<=0.||V.Size2D()*End>2000.)return Out;
	for(int32 I=0;I<=20;++I){const double T=End*I/20.;Out.Add(From+V*T-FVector(0,0,.5*G*T*T));}
	return Out;
}
void Fade(float To,float Seconds,const FLinearColor& Color)
{
	FState& S=State();S.FadeTo=FMath::Clamp(To,0.f,1.f);S.FadeColor=Color;
	if(Seconds<=0.f)S.FadeNow=S.FadeTo;
	S.FadeSpeed=Seconds>0.f?FMath::Abs(S.FadeTo-S.FadeNow)/Seconds:0.f;
}
float Faded(){return State().FadeNow;}
void Vignette(float Amount){State().Vignette=FMath::Clamp(Amount,0.f,1.f);}
}

namespace
{
using namespace OKVR;

TArray<TSharedPtr<FJsonValue>> List(std::initializer_list<double> Values){TArray<TSharedPtr<FJsonValue>> L;for(double V:Values)L.Add(MakeShared<FJsonValueNumber>(FMath::RoundToDouble(V*1000.)/1000.));return L;}
TSharedRef<FJsonObject> Pose(const FTransform& T)
{
	auto J=MakeShared<FJsonObject>();const FVector L=T.GetLocation();const FRotator R=T.Rotator();
	J->SetArrayField(TEXT("at"),List({L.X,L.Y,L.Z}));J->SetArrayField(TEXT("turned"),List({R.Pitch,R.Yaw,R.Roll}));return J;
}
const TCHAR* ButtonNames[]={TEXT("trigger"),TEXT("grip"),TEXT("a"),TEXT("b"),TEXT("stick"),TEXT("menu")};
FString Say(UWorld* World)
{
	auto J=MakeShared<FJsonObject>();const FState& S=State();
	J->SetBoolField(TEXT("wanted"),Wanted());J->SetBoolField(TEXT("fake"),Fake());J->SetBoolField(TEXT("active"),Active());
	J->SetStringField(TEXT("system"),GEngine&&GEngine->XRSystem.IsValid()?GEngine->XRSystem->GetSystemName().ToString():TEXT("none"));
	// The engine's own HeadMountedDisplay module stands in this list too, as "Default": it is no headset.
	bool bReachable=false;for(auto* Module:IModularFeatures::Get().GetModularFeatureImplementations<IHeadMountedDisplayModule>(IHeadMountedDisplayModule::GetModularFeatureName()))bReachable|=Module->GetModuleKeyName()!=TEXT("Default");
	J->SetBoolField(TEXT("openxr_reachable"),bReachable);
	J->SetBoolField(TEXT("openxr_loaded"),::GetModuleHandleW(L"openxr_loader.dll")!=nullptr);	// the machine's runtime comes with it
#if WITH_EDITOR
	J->SetNumberField(TEXT("shaders_left"),GShaderCompilingManager?GShaderCompilingManager->GetNumRemainingJobs():0);
#endif
	static const auto* Instanced=IConsoleManager::Get().FindConsoleVariable(TEXT("vr.InstancedStereo"));
	J->SetBoolField(TEXT("instanced_stereo"),Instanced&&Instanced->GetInt()!=0);
	J->SetStringField(TEXT("stands"),S.bFollow?TEXT("with the camera"):TEXT("where the scene said"));
	J->SetObjectField(TEXT("head"),Pose(Head()));J->SetObjectField(TEXT("head_in_room"),Pose(S.Head));
	auto* Of=World?World->GetSubsystem<UOKVRWorld>():nullptr;
	for(int32 I=0;I<2;++I)
	{
		auto H=MakeShared<FJsonObject>();const FHandNow& N=S.Hands[I];
		H->SetBoolField(TEXT("tracked"),N.bTracked);
		if(N.bTracked)H->SetObjectField(TEXT("pose"),Pose(N.Room*S.Room()));
		TArray<TSharedPtr<FJsonValue>> D;for(int32 B=0;B<int32(EButton::Num);++B)if(N.Down[B])D.Add(MakeShared<FJsonValueString>(ButtonNames[B]));
		H->SetArrayField(TEXT("down"),D);H->SetArrayField(TEXT("stick"),List({N.Stick.X,N.Stick.Y}));
		H->SetNumberField(TEXT("ray_pieces"),Of&&Of->HandsSeen()?N.RayShown:0);
		if(Of&&Of->At[I].Panel.IsValid())H->SetArrayField(TEXT("points_at_pixel"),List({Of->At[I].Pixel.X,Of->At[I].Pixel.Y}));
		J->SetObjectField(I?TEXT("right"):TEXT("left"),H);
	}
	{const FSettings Set=Settings();auto O=MakeShared<FJsonObject>();O->SetNumberField(TEXT("canvas"),Set.Canvas);O->SetBoolField(TEXT("light"),Set.bLight);O->SetBoolField(TEXT("seated"),Set.bSeated);O->SetNumberField(TEXT("eye_height"),Set.EyeHeight);O->SetBoolField(TEXT("left_handed"),Set.bLeftHanded);J->SetObjectField(TEXT("settings"),O);}
	if(const auto* Timed=World?World->GetSubsystem<UOKVRWorld>():nullptr;Timed&&Timed->Frames.Num()>30)
	{
		// The last 300 frames. Meant only with nothing else on the machine, and without a cap: max_fps 0, vsync 0. In a headset
		// the runtime paces the frames, so the middle one is the display's own and late_share is what tells.
		TArray<float> F=Timed->Frames;F.Sort();const float Target=CVarTargetMs.GetValueOnGameThread(),Middle=F[F.Num()/2];
		int32 Late=0;for(const float Ms:F)Late+=Ms>Target*1.1f;
		const auto Var=[](const TCHAR* Name){const auto* V=IConsoleManager::Get().FindConsoleVariable(Name);return V?V->GetFloat():0.f;};
		auto O=MakeShared<FJsonObject>();
		O->SetNumberField(TEXT("median_ms"),Middle);O->SetNumberField(TEXT("p95_ms"),F[F.Num()*95/100]);O->SetNumberField(TEXT("target_ms"),Target);
		O->SetNumberField(TEXT("late_share"),float(Late)/F.Num());O->SetBoolField(TEXT("within"),Middle<=Target);
		O->SetNumberField(TEXT("gpu_ms"),FPlatformTime::ToMilliseconds(RHIGetGPUFrameCycles()));
		O->SetNumberField(TEXT("max_fps"),Var(TEXT("t.MaxFPS")));O->SetNumberField(TEXT("vsync"),Var(TEXT("r.VSync")));O->SetNumberField(TEXT("screen_percentage"),Var(TEXT("r.ScreenPercentage")));
		if(Fake()&&GEngine&&GEngine->GameViewport&&GEngine->GameViewport->Viewport){const FIntPoint P=GEngine->GameViewport->Viewport->GetSizeXY();O->SetNumberField(TEXT("eye_width"),P.X/2);O->SetNumberField(TEXT("eye_height"),P.Y);}
		J->SetObjectField(TEXT("frame"),O);
	}
	J->SetNumberField(TEXT("panels"),Of?Of->Panels.Num():0);
	J->SetNumberField(TEXT("light_yaw"),S.LightYaw);J->SetNumberField(TEXT("faded"),Faded());J->SetNumberField(TEXT("vignette"),S.Vignette);
	FString Out;FJsonSerializer::Serialize(J,TJsonWriterFactory<>::Create(&Out));return Out;
}

// A board to try the hands on: what was pressed and where the slider is are said back by `ok.VR panel`.
struct FTrial{int32 Pressed=0;float Slider=0.f;TWeakObjectPtr<AOKVRPanel> Panel;}GTrial;
void OpenTrial(UWorld* World)
{
	if(GTrial.Panel.IsValid())return;
	GTrial.Pressed=0;GTrial.Slider=0.f;
	auto Font=FCoreStyle::GetDefaultFontStyle("Regular",28);
	GTrial.Panel=AOKVRPanel::Open(World,SNew(SBorder).Padding(24).BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush")).BorderBackgroundColor(FLinearColor(.02f,.03f,.05f,1.f))
	[
		SNew(SVerticalBox)
		+SVerticalBox::Slot().AutoHeight().Padding(0,0,0,20)[SNew(STextBlock).Font(Font).Text_Lambda([]{return FText::FromString(FString::Printf(TEXT("VR  %d  %.2f"),GTrial.Pressed,GTrial.Slider));})]
		+SVerticalBox::Slot().FillHeight(1)[SNew(SButton).OnClicked_Lambda([]{++GTrial.Pressed;return FReply::Handled();})[SNew(STextBlock).Font(Font).Text(FText::FromString(TEXT("OK")))]]
		+SVerticalBox::Slot().AutoHeight().Padding(0,20,0,0)[SNew(SSlider).OnValueChanged_Lambda([](float V){GTrial.Slider=V;})]
	],FIntPoint(600,400),60.f);
	if(GTrial.Panel.IsValid())GTrial.Panel->PlaceInFront(100.f,10.f);
}

void Command(const TArray<FString>& Args,UWorld* World,FOutputDevice& Out)
{
	FState& S=State();
	const FString What=Args.Num()?Args[0].ToLower():TEXT("state");
	const auto Number=[&Args](int32 I,double Else=0.){return Args.IsValidIndex(I)?FCString::Atod(*Args[I]):Else;};
	const auto SideOf=[&Args](int32 I){return Args.IsValidIndex(I)&&Args[I].ToLower()==TEXT("left")?0:1;};
	const auto PoseAt=[&](int32 I){return FTransform(FRotator(Number(I+3),Number(I+4),Number(I+5)),FVector(Number(I),Number(I+1),Number(I+2)));};
	const bool bSets=What==TEXT("head")||What==TEXT("hand")||What==TEXT("button")||What==TEXT("stick");
	if(bSets&&!Fake()){Out.Log(TEXT("only with -OKVR=fake: a headset says its own poses"));return;}
	if(What==TEXT("head")){if(Args.Num()<4){Out.Log(TEXT("head X Y Z [pitch yaw roll], in the room, cm"));return;}S.Head=PoseAt(1);}
	else if(What==TEXT("hand")){if(Args.Num()<3){Out.Log(TEXT("hand left|right X Y Z [pitch yaw roll], or: hand left|right lost"));return;}auto& H=S.Hands[SideOf(1)];H.bTracked=Args[2].ToLower()!=TEXT("lost");if(H.bTracked)H.Room=PoseAt(2);}
	else if(What==TEXT("aim")){if(!Fake()||Args.Num()<5){Out.Log(TEXT("aim left|right X Y Z, a place in the world the hand is turned to"));return;}
		auto& H=S.Hands[SideOf(1)];H.bTracked=true;const FTransform Room=S.Room();const FVector To=Room.InverseTransformPosition(FVector(Number(2),Number(3),Number(4)));H.Room.SetRotation((To-H.Room.GetLocation()).Rotation().Quaternion());}
	else if(What==TEXT("point")){  // at a pixel of the newest board
		auto* Of=World?World->GetSubsystem<UOKVRWorld>():nullptr;AOKVRPanel* Panel=Of&&Of->Panels.Num()?Of->Panels.Last().Get():nullptr;
		if(!Fake()||!Panel||Args.Num()<4){Out.Log(TEXT("point left|right PIXEL_X PIXEL_Y, at the newest board"));return;}
		auto& H=S.Hands[SideOf(1)];H.bTracked=true;const FVector2D P(Number(2),Number(3));
		const FVector At=Panel->GetActorTransform().TransformPosition(FVector(0,Panel->PixelSize().X*.5-P.X,Panel->PixelSize().Y*.5-P.Y));
		H.Room.SetRotation((S.Room().InverseTransformPosition(At)-H.Room.GetLocation()).Rotation().Quaternion());}
	else if(What==TEXT("button"))
	{
		int32 B=INDEX_NONE;for(int32 I=0;I<int32(EButton::Num);++I)if(Args.IsValidIndex(2)&&Args[2].ToLower()==ButtonNames[I])B=I;
		if(B==INDEX_NONE||Args.Num()<4){Out.Log(TEXT("button left|right trigger|grip|a|b|stick|menu 0..1"));return;}
		auto& H=S.Hands[SideOf(1)];const float V=Number(3);H.Said[B]=V>=.5f;if(B<2)H.Squeeze[B]=V;
	}
	else if(What==TEXT("stick"))S.Hands[SideOf(1)].Stick=FVector2D(Number(2),Number(3));
	else if(What==TEXT("stand")){if(Args.Num()<4){Out.Log(TEXT("stand X Y Z [yaw]: the floor under the person, in the world"));return;}StandAt(FVector(Number(1),Number(2),Number(3)),Number(4));}
	else if(What==TEXT("follow"))FollowCamera();
	else if(What==TEXT("turn"))TurnBy(Number(1));
	else if(What==TEXT("recenter"))Recenter();
	else if(What==TEXT("fade"))Fade(Number(1),Number(2,.25));
	else if(What==TEXT("vignette"))Vignette(Number(1));
	else if(What==TEXT("panel"))
	{
		if(Args.IsValidIndex(1)&&Args[1]==TEXT("0")){if(GTrial.Panel.IsValid())GTrial.Panel->Destroy();}
		else if(Active()&&World)OpenTrial(World);
		Out.Logf(TEXT("trial panel: open=%d pressed=%d slider=%.2f"),GTrial.Panel.IsValid(),GTrial.Pressed,GTrial.Slider);return;
	}
	else if(What==TEXT("arc"))
	{
		if(!Fake()||Args.Num()<2){Out.Log(TEXT("arc left|right X Y Z (a landing place), arc left|right (thrown to the floor under the person), arc left|right off"));return;}
		const EHand W=EHand(SideOf(1));FHandNow& H=S.Hands[int32(W)];FTransform At;
		if(Args.IsValidIndex(2)&&Args[2].ToLower()==TEXT("off"))H.Ray.Reset();
		else if(OKVR::Hand(W,At))
		{
			const double Floor=S.Room().GetLocation().Z;
			DrawRay(W,Args.Num()>4?ArcTo(At.GetLocation(),FVector(Number(2),Number(3),Number(4))):ArcThrown(At.GetLocation(),At.GetUnitAxis(EAxis::X),Floor),FLinearColor(.1f,.6f,1.f),true);H.bRayStays=true;
		}
	}
	else if(What==TEXT("board"))	// where the oldest board is, and how wide
	{
		auto* Of=World?World->GetSubsystem<UOKVRWorld>():nullptr;if(!Of||Of->Panels.IsEmpty()){Out.Log(TEXT("none"));return;}
		const AOKVRPanel* P=Of->Panels[0];const FVector L=P->GetActorLocation();Out.Logf(TEXT("at %.2f %.2f %.2f wide %.2f"),L.X,L.Y,L.Z,P->GetActorScale3D().X*P->PixelSize().X);return;
	}
	else if(What==TEXT("settings")){Out.Logf(TEXT("settings board: %d"),OpenSettings(World)!=nullptr);return;}
	else if(What==TEXT("place")) // the newest board, somewhere in the world
	{
		auto* Of=World?World->GetSubsystem<UOKVRWorld>():nullptr;if(!Of||Of->Panels.IsEmpty()||Args.Num()<4){Out.Log(TEXT("place X Y Z [yaw]: the newest board"));return;}
		AOKVRPanel* Panel=Of->Panels.Last();const FVector Where(Number(1),Number(2),Number(3));
		if(Args.Num()>4)Panel->PlaceAt(Where,FRotator(0,Number(4),0));else Panel->PlaceAt(Where);
		Out.Logf(TEXT("placed at %s turned %s"),*Panel->GetActorLocation().ToString(),*Panel->GetActorRotation().ToString());return;
	}
	else if(What==TEXT("seen")||What==TEXT("where")||What==TEXT("words")) // the newest board's pixels: of a place behind it, of the words on it
	{
		auto* Of=World?World->GetSubsystem<UOKVRWorld>():nullptr;if(!Of||Of->Panels.IsEmpty()||(Args.Num()<2&&What!=TEXT("words"))){Out.Log(TEXT("seen X Y Z | where TEXT (combo: a drop-down list) | words"));return;}
		AOKVRPanel* Panel=Of->Panels.Last();
		if(What==TEXT("seen")){FVector2D P;if(Panel->SeenThrough(FVector(Number(1),Number(2),Number(3)),P))Out.Logf(TEXT("at %.0f %.0f of %d %d"),P.X,P.Y,Panel->PixelSize().X,Panel->PixelSize().Y);else Out.Log(TEXT("not behind it"));return;}
		TArray<FString> Rest=Args;Rest.RemoveAt(0);const FString Words=FString::Join(Rest,TEXT(" "));int32 Found=0,Shown=0;
		TFunction<void(const TSharedRef<SWidget>&)> Walk=[&](const TSharedRef<SWidget>& W)
		{
			if(!W->GetVisibility().IsVisible())return;
			const bool bText=W->GetType()==TEXT("STextBlock");Shown+=bText;
			if(What==TEXT("where")&&(bText?StaticCastSharedRef<STextBlock>(W)->GetText().ToString().Equals(Words):Words==TEXT("combo")&&W->GetType().ToString().StartsWith(TEXT("SComboBox"))))
			{
				const FGeometry& G=W->GetTickSpaceGeometry();const FVector2D At(G.LocalToAbsolute(G.GetLocalSize()*.5f));
				if(++Found<=12)Out.Logf(TEXT("at %.0f %.0f of %d %d"),At.X,At.Y,Panel->PixelSize().X,Panel->PixelSize().Y);
			}
			if(FChildren* Children=W->GetAllChildren())for(int32 I=0;I<Children->Num();++I)Walk(Children->GetChildAt(I));
		};
		if(const TSharedPtr<SWindow> Window=Panel->Board()->GetSlateWindow())Walk(Window.ToSharedRef());
		if(What==TEXT("words"))Out.Logf(TEXT("words=%d"),Shown);
		else if(!Found)Out.Log(TEXT("no such words on it"));
		return;
	}
	else if(What==TEXT("pad"))
	{
		static FString Said=TEXT("nothing");
		if(!Args.IsValidIndex(1)||Args[1]!=TEXT("said"))
		{
			FNumberPad P;P.Title=FText::FromString(TEXT("VR"));P.Value=Number(1);P.Min=Number(2,0.);P.Max=Number(3,100000.);P.Decimals=int32(Number(4));
			P.OnDone=[](double V){Said=FString::Printf(TEXT("done %g"),V);};P.OnCancel=[]{Said=TEXT("cancelled");};
			Said=OpenNumberPad(World,MoveTemp(P))?TEXT("open"):TEXT("no VR");
		}
		Out.Logf(TEXT("pad: %s"),*Said);return;
	}
	else if(What!=TEXT("state")){Out.Log(TEXT("ok.VR state | head | hand | aim | point | button | stick | stand | follow | turn | recenter | fade | vignette | panel [0] | place | arc | seen | where | words | pad | board | settings"));return;}
	Out.Log(Say(World));
}
FAutoConsoleCommandWithWorldArgsAndOutputDevice GCommand(TEXT("ok.VR"),TEXT("The VR modes' shared base: state (JSON), and with -OKVR=fake the poses and buttons of a headset that is not there."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateStatic(Command));

class FOKVRModule final:public IModuleInterface
{
public:
	virtual void StartupModule() override
	{
		FString Form;
		const TCHAR* Line=FCommandLine::Get();
		if(FParse::Value(Line,TEXT("-OKVR="),Form)){GWanted=true;GFake=Form.Equals(TEXT("fake"),ESearchCase::IgnoreCase);}
		else GWanted=FParse::Param(Line,TEXT("OKVR"));
		// Choosing the graphics card already asks OpenXR which one it wants (D3D12's device creation), and that loads the
		// machine's runtime, headset or not and -nohmd or not. Nobody who did not ask for VR gets that: the engine finds no
		// headset module. This module is loaded in the same phase, before the graphics card is chosen.
		if(!GWanted||GFake)
		{
			FModuleManager::Get().LoadModule(TEXT("OpenXRHMD"));
			auto& Features=IModularFeatures::Get();const FName Type=IHeadMountedDisplayModule::GetModularFeatureName();
			for(auto* Module:Features.GetModularFeatureImplementations<IHeadMountedDisplayModule>(Type))Features.UnregisterModularFeature(Type,Module);
		}
		if(!GWanted)return;
		if(GFake&&!FParse::Param(Line,TEXT("emulatestereo")))FCommandLine::Append(TEXT(" -emulatestereo"));
		// A headset is found, but both eyes are drawn only when the engine was told to start in VR.
		if(!GFake&&!FParse::Param(Line,TEXT("vr")))FCommandLine::Append(TEXT(" -vr"));
		// Both eyes in one go: shaders are made for it, so it is decided here, before any of them is asked for.
		if(auto* Instanced=IConsoleManager::Get().FindConsoleVariable(TEXT("vr.InstancedStereo")))Instanced->Set(FParse::Param(Line,TEXT("OKVREyesApart"))?0:1,ECVF_SetByCommandline);
		FCoreDelegates::OnPostEngineInit.AddLambda([]
		{
			GView=FSceneViewExtensions::NewExtension<FView>();
			UE_LOG(LogOKVR,Display,TEXT("OK VR: %s, stereo=%d system=%s"),GFake?TEXT("fake"):TEXT("headset"),Active(),GEngine&&GEngine->XRSystem.IsValid()?*GEngine->XRSystem->GetSystemName().ToString():TEXT("none"));
		});
	}
	virtual void ShutdownModule() override{GView.Reset();}
};
}
IMPLEMENT_MODULE(FOKVRModule,OKVR)
