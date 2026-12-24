// What is set once for VR, and the board it is set on (OKVRSettings.h).
#include "OKVRSettings.h"
#include "OKVRPanel.h"
#include "OKVRState.h"
#include "HAL/IConsoleManager.h"
#include "Misc/ConfigCacheIni.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
OKVR::FSettings GNow;bool GRead=false;
TFunction<FString(const FString&)> GWords;
TWeakObjectPtr<AOKVRPanel> GBoard;
const TCHAR* Section=TEXT("OKVR");

void Clamp(OKVR::FSettings& S){S.Canvas=FMath::Clamp(S.Canvas,.5f,2.f);S.EyeHeight=FMath::Clamp(S.EyeHeight,100.f,220.f);}
void Save()
{
	GConfig->SetFloat(Section,TEXT("Canvas"),GNow.Canvas,GGameUserSettingsIni);GConfig->SetFloat(Section,TEXT("EyeHeight"),GNow.EyeHeight,GGameUserSettingsIni);
	GConfig->SetBool(Section,TEXT("Light"),GNow.bLight,GGameUserSettingsIni);GConfig->SetBool(Section,TEXT("Seated"),GNow.bSeated,GGameUserSettingsIni);
	GConfig->SetBool(Section,TEXT("LeftHanded"),GNow.bLeftHanded,GGameUserSettingsIni);GConfig->Flush(false,GGameUserSettingsIni);
}
void Read()
{
	if(GRead||!GConfig)return;
	GRead=true;
	GConfig->GetFloat(Section,TEXT("Canvas"),GNow.Canvas,GGameUserSettingsIni);GConfig->GetFloat(Section,TEXT("EyeHeight"),GNow.EyeHeight,GGameUserSettingsIni);
	GConfig->GetBool(Section,TEXT("Light"),GNow.bLight,GGameUserSettingsIni);GConfig->GetBool(Section,TEXT("Seated"),GNow.bSeated,GGameUserSettingsIni);
	GConfig->GetBool(Section,TEXT("LeftHanded"),GNow.bLeftHanded,GGameUserSettingsIni);Clamp(GNow);
}
// One command a setting: without a value it says it, with one it sets and keeps it.
void Setting(const TArray<FString>& Args,FOutputDevice& Out,const TCHAR* Name,TFunctionRef<void(OKVR::FSettings&,float)> Put,TFunctionRef<float(const OKVR::FSettings&)> Get)
{
	OKVR::FSettings S=OKVR::Settings();
	if(Args.Num()){Put(S,FCString::Atof(*Args[0]));OKVR::SetSettings(S);S=OKVR::Settings();}
	Out.Logf(TEXT("%s = %g"),Name,Get(S));
}
#define OK_VR_SETTING(Name,Field,Help) FAutoConsoleCommandWithWorldArgsAndOutputDevice G##Field(TEXT(Name),TEXT(Help),\
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& A,UWorld*,FOutputDevice& Out){\
	Setting(A,Out,TEXT(Name),[](OKVR::FSettings& S,float V){S.Field=decltype(S.Field)(V);},[](const OKVR::FSettings& S){return float(S.Field);});}))
OK_VR_SETTING("ok.VR.Canvas",Canvas,"0.5..2: pixels to an eye, each way, of what the headset asks for. Kept.");
OK_VR_SETTING("ok.VR.EyeHeight",EyeHeight,"cm: where the eyes of a person who sits are above the scene's floor. Kept.");
OK_VR_SETTING("ok.VR.Light",bLight,"1: no ambient occlusion, glow or reflections, the cheapest anti-aliasing. Kept.");
OK_VR_SETTING("ok.VR.Seated",bSeated,"1: the person sits; their eyes are lifted to ok.VR.EyeHeight. Kept.");
OK_VR_SETTING("ok.VR.LeftHanded",bLeftHanded,"1: the left hand is the main one. Kept.");

// The engine's own variables while VR draws. A mode sets some of them itself when it starts (the reader draws at 200 %, four
// times the pixels): what it set is remembered and given back, not fought over once.
struct FForced{const TCHAR* Name;bool bLight;float Value;IConsoleVariable* Var=nullptr;float Theirs=0.f,Ours=0.f;bool bHeld=false;};
FForced GForced[]={
	{TEXT("r.ScreenPercentage"),false,100.f},
	{TEXT("r.AmbientOcclusionLevels"),true,0.f},{TEXT("r.BloomQuality"),true,0.f},{TEXT("r.SSR.Quality"),true,0.f},
	{TEXT("r.LensFlareQuality"),true,0.f},{TEXT("r.SceneColorFringeQuality"),true,0.f},{TEXT("r.DepthOfFieldQuality"),true,0.f},{TEXT("r.AntiAliasingMethod"),true,1.f}};
}

OKVR::FSettings OKVR::Settings(){Read();return GNow;}
void OKVR::SetSettings(const FSettings& New){Read();GNow=New;Clamp(GNow);Save();ApplySettings();}
OKVR::EHand OKVR::Main(){return Settings().bLeftHanded?EHand::Left:EHand::Right;}
OKVR::EHand OKVR::Other(){return Settings().bLeftHanded?EHand::Right:EHand::Left;}
void OKVR::SetWords(TFunction<FString(const FString&)> LookUp){GWords=MoveTemp(LookUp);}
FString OKVR::Word(const TCHAR* Id){return GWords?GWords(Id):FString(Id);}

void OKVR::ApplySettings()
{
	Read();
	for(FForced& F:GForced)
	{
		if(!F.Var)F.Var=IConsoleManager::Get().FindConsoleVariable(F.Name);
		if(!F.Var)continue;
		const bool bWant=Active()&&(!F.bLight||GNow.bLight);
		const float Value=F.bLight?F.Value:FMath::RoundToFloat(GNow.Canvas*100.f),Now=F.Var->GetFloat();
		if(bWant)
		{
			if(!F.bHeld||Now!=F.Ours)F.Theirs=Now;	// the mode set it since
			F.bHeld=true;F.Ours=Value;if(Now!=Value)F.Var->SetWithCurrentPriority(Value);
		}
		else if(F.bHeld){F.bHeld=false;F.Var->SetWithCurrentPriority(F.Theirs);}
	}
}

AOKVRPanel* OKVR::OpenSettings(UWorld* World)
{
	if(GBoard.IsValid()){GBoard->PlaceInFront(75.f,10.f);return GBoard.Get();}
	const FSlateFontInfo Font=FCoreStyle::GetDefaultFontStyle("Regular",24);
	const auto Text=[&](const TCHAR* Id){return SNew(STextBlock).Font(Font).Text_Lambda([Id=FString(Id)]{return FText::FromString(OKVR::Word(*Id));});};
	const auto Key=[&](TAttribute<FText> Shown,TFunction<void()> Do)
	{
		return SNew(SButton).IsFocusable(false).HAlign(HAlign_Center).VAlign(VAlign_Center).ContentPadding(FMargin(18,8)).OnClicked_Lambda([Do=MoveTemp(Do)]{Do();return FReply::Handled();})[SNew(STextBlock).Font(Font).Text(Shown)];
	};
	const auto Change=[](TFunction<void(FSettings&)> Do){return [Do=MoveTemp(Do)]{FSettings S=Settings();Do(S);SetSettings(S);};};
	const TSharedRef<SVerticalBox> Rows=SNew(SVerticalBox);
	const auto Row=[&](const TCHAR* Id,TSharedRef<SWidget> What){Rows->AddSlot().AutoHeight().Padding(0,7)[SNew(SHorizontalBox)+SHorizontalBox::Slot().FillWidth(1).VAlign(VAlign_Center)[Text(Id)]+SHorizontalBox::Slot().AutoWidth()[What]];};
	const auto Steps=[&](TFunction<void()> Less,TFunction<FString()> Shown,TFunction<void()> More)
	{
		return SNew(SHorizontalBox)+SHorizontalBox::Slot().AutoWidth()[Key(FText::FromString(TEXT("-")),MoveTemp(Less))]
			+SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(12,0)[SNew(STextBlock).Font(Font).MinDesiredWidth(90).Justification(ETextJustify::Center).Text_Lambda([Shown=MoveTemp(Shown)]{return FText::FromString(Shown());})]
			+SHorizontalBox::Slot().AutoWidth()[Key(FText::FromString(TEXT("+")),MoveTemp(More))];
	};
	const auto Switch=[&](bool FSettings::*Field,const TCHAR* Off,const TCHAR* On){return Key(TAttribute<FText>::CreateLambda([Field,Off=FString(Off),On=FString(On)]{const FSettings S=Settings();return FText::FromString(OKVR::Word(S.*Field?*On:*Off));}),Change([Field](FSettings& S){S.*Field=!(S.*Field);}));};
	Rows->AddSlot().AutoHeight().Padding(0,0,0,10)[SNew(SHorizontalBox)+SHorizontalBox::Slot().FillWidth(1).VAlign(VAlign_Center)[Text(TEXT("vr.settings"))]+SHorizontalBox::Slot().AutoWidth()[Key(FText::FromString(TEXT("X")),[]{GBoard->Leave();})]];
	Row(TEXT("vr.canvas"),Steps(Change([](FSettings& S){S.Canvas-=.1f;}),[]{return FString::Printf(TEXT("%.0f%%"),Settings().Canvas*100.f);},Change([](FSettings& S){S.Canvas+=.1f;})));
	Row(TEXT("vr.quality"),Switch(&FSettings::bLight,TEXT("vr.full"),TEXT("vr.light")));
	Row(TEXT("vr.posture"),Switch(&FSettings::bSeated,TEXT("vr.stand"),TEXT("vr.sit")));
	Row(TEXT("vr.eye_height"),Steps(Change([](FSettings& S){S.EyeHeight-=5.f;}),[]{return FString::Printf(TEXT("%.0f cm"),Settings().EyeHeight);},Change([](FSettings& S){S.EyeHeight+=5.f;})));
	Row(TEXT("vr.hand"),Switch(&FSettings::bLeftHanded,TEXT("vr.right"),TEXT("vr.left")));
	Rows->AddSlot().AutoHeight().Padding(0,16,0,0)[Key(TAttribute<FText>::CreateLambda([]{return FText::FromString(OKVR::Word(TEXT("vr.recenter")));}),[]{OKVR::Recenter();if(GBoard.IsValid())GBoard->PlaceInFront(75.f,10.f);})];
	GBoard=AOKVRPanel::Open(World,SNew(SBorder).Padding(26).BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush")).BorderBackgroundColor(FLinearColor(.02f,.03f,.05f,1.f))[Rows],FIntPoint(680,540),50.f);
	if(GBoard.IsValid())GBoard->PlaceInFront(75.f,10.f);
	return GBoard.Get();
}
