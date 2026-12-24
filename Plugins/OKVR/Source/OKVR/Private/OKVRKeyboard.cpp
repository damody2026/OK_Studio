// The shared board of letters (OKVRSettings.h, OpenKeyboard).
#include "OKVRSettings.h"
#include "OKVRPanel.h"
#include "OKVRState.h"
#include "Components/WidgetInteractionComponent.h"
#include "Engine/World.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
struct{TWeakObjectPtr<AOKVRPanel> Board,Of;OKVR::EHand For=OKVR::EHand::Right;bool bShift=false,bSigns=false;}GKeys;
const TCHAR* Letters[]={TEXT("1234567890"),TEXT("qwertyuiop"),TEXT("asdfghjkl"),TEXT("zxcvbnm,.")};
const TCHAR* Signs[]={TEXT("1234567890"),TEXT("!@#$%^&*()"),TEXT("-_=+[]{}/"),TEXT(":;'\"?<>\\|")};

TCHAR At(int32 Row,int32 I){const TCHAR* L=(GKeys.bSigns?Signs:Letters)[Row];const TCHAR C=I<FCString::Strlen(L)?L[I]:TEXT(' ');return GKeys.bShift?FChar::ToUpper(C):C;}
void Send(TCHAR C)
{
	AOKVRPanel* Of=GKeys.Of.Get();if(!Of)return;
	if(Of->OnKey){Of->OnKey(C);return;}
	auto* Hands=Of->GetWorld()->GetSubsystem<UOKVRWorld>();auto* Mouse=Hands?Hands->MouseOf(GKeys.For):nullptr;if(!Mouse)return;
	if(C==TEXT('\b'))Mouse->PressAndReleaseKey(EKeys::BackSpace);else if(C==TEXT('\r'))Mouse->PressAndReleaseKey(EKeys::Enter);else Mouse->SendKeyChar(FString::Chr(C));
}
}
bool OKVR::IsKeyboard(const AOKVRPanel* Panel){return Panel&&GKeys.Board.Get()==Panel;}
void OKVR::CloseKeyboard()
{
	if(GKeys.Board.IsValid())if(auto* Hands=GKeys.Board->GetWorld()->GetSubsystem<UOKVRWorld>())Hands->ForgetTyped();
	if(GKeys.Board.IsValid())GKeys.Board->Leave();GKeys.Board.Reset();GKeys.Of.Reset();
}
AOKVRPanel* OKVR::OpenKeyboard(UWorld* World,EHand For,AOKVRPanel* Of)
{
	GKeys.For=For;GKeys.Of=Of;
	if(GKeys.Board.IsValid())return GKeys.Board.Get();
	GKeys.bShift=GKeys.bSigns=false;
	const FSlateFontInfo Font=FCoreStyle::GetDefaultFontStyle("Regular",28);
	const auto Key=[&](TAttribute<FText> Shown,TFunction<void()> Do,float Wide=70.f)
	{
		return SNew(SBox).WidthOverride(Wide).HeightOverride(66).Padding(3)[SNew(SButton).IsFocusable(false).HAlign(HAlign_Center).VAlign(VAlign_Center).OnClicked_Lambda([Do=MoveTemp(Do)]{Do();return FReply::Handled();})[SNew(STextBlock).Font(Font).Text(Shown)]];
	};
	const auto Fixed=[](const TCHAR* Shown){return TAttribute<FText>(FText::FromString(Shown));};
	const TSharedRef<SVerticalBox> Rows=SNew(SVerticalBox);
	for(int32 R=0;R<4;++R)
	{
		const TSharedRef<SHorizontalBox> Row=SNew(SHorizontalBox);
		for(int32 I=0;I<FCString::Strlen(Letters[R]);++I)Row->AddSlot().AutoWidth()[Key(TAttribute<FText>::CreateLambda([R,I]{return FText::FromString(FString::Chr(At(R,I)));}),[R,I]{Send(At(R,I));GKeys.bShift=false;})];
		if(R==2)Row->AddSlot().AutoWidth()[Key(Fixed(TEXT("<")),[]{Send(TEXT('\b'));})];
		if(R==3)Row->AddSlot().AutoWidth()[Key(Fixed(TEXT("^")),[]{GKeys.bShift=!GKeys.bShift;})];
		Rows->AddSlot().AutoHeight().HAlign(HAlign_Center)[Row];
	}
	Rows->AddSlot().AutoHeight().HAlign(HAlign_Center)[SNew(SHorizontalBox)
		+SHorizontalBox::Slot().AutoWidth()[Key(TAttribute<FText>::CreateLambda([]{return FText::FromString(GKeys.bSigns?TEXT("abc"):TEXT("#+="));}),[]{GKeys.bSigns=!GKeys.bSigns;},110.f)]
		+SHorizontalBox::Slot().AutoWidth()[Key(Fixed(TEXT(" ")),[]{Send(TEXT(' '));},350.f)]
		+SHorizontalBox::Slot().AutoWidth()[Key(Fixed(TEXT("OK")),[]{Send(TEXT('\r'));CloseKeyboard();},130.f)]
		+SHorizontalBox::Slot().AutoWidth()[Key(Fixed(TEXT("X")),[]{CloseKeyboard();},90.f)]];
	GKeys.Board=AOKVRPanel::Open(World,SNew(SBorder).Padding(14).BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush")).BorderBackgroundColor(FLinearColor(.02f,.03f,.05f,1.f))[Rows],FIntPoint(740,370),56.f);
	if(GKeys.Board.IsValid())GKeys.Board->PlaceInFront(65.f,38.f);
	return GKeys.Board.Get();
}
