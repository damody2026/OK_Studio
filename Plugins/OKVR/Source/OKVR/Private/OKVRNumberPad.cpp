// The shared pad of digits (OKVRNumberPad.h).
#include "OKVRNumberPad.h"
#include "OKVRPanel.h"
#include "Containers/Ticker.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SUniformGridPanel.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/SCompoundWidget.h"
#include "Widgets/Text/STextBlock.h"

namespace
{
struct FOpen{TWeakObjectPtr<AOKVRPanel> Board;OKVR::FNumberPad Pad;FString Text;bool bFresh=true,bAnswered=false;};
TSharedPtr<FOpen> GOpen;

bool Fits(const FOpen& O){double V=0.;return LexTryParseString(V,*O.Text)&&V>=O.Pad.Min&&V<=O.Pad.Max;}
// Answered once. After the click is over: the board is not taken away under the button that was pressed.
void Finish(const TSharedPtr<FOpen>& O,bool bDone)
{
	if(!O||O->bAnswered)return;
	O->bAnswered=true;
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([O,bDone](float)
	{
		if(O->Board.IsValid())O->Board->Destroy();
		if(GOpen==O)GOpen.Reset();
		if(bDone){if(O->Pad.OnDone)O->Pad.OnDone(FCString::Atod(*O->Text));}
		else if(O->Pad.OnCancel)O->Pad.OnCancel();
		return false;
	}));
}
void Press(FOpen& O,TCHAR Key)
{
	FString& T=O.Text;
	if(Key==TEXT('<')){if(O.bFresh)T.Reset();else T.LeftChopInline(1);}
	else if(Key==TEXT('-')){if(!T.RemoveFromStart(TEXT("-")))T=TEXT("-")+T;}
	else
	{
		if(O.bFresh)T.Reset();
		int32 Point=INDEX_NONE;T.FindChar(TEXT('.'),Point);
		if(Key==TEXT('.')){if(Point==INDEX_NONE)T+=T.IsEmpty()||T==TEXT("-")?TEXT("0."):TEXT(".");}
		else if(T.Len()<15&&(Point==INDEX_NONE||T.Len()-Point-1<O.Pad.Decimals)){if(T==TEXT("0"))T.Reset();T.AppendChar(Key);}
	}
	O.bFresh=false;
}
}

AOKVRPanel* OKVR::OpenNumberPad(UWorld* World,FNumberPad Pad)
{
	CloseNumberPad();
	const TSharedRef<FOpen> O=MakeShared<FOpen>();
	O->Pad=MoveTemp(Pad);O->Text=FString::SanitizeFloat(O->Pad.Value,0);
	if(O->Pad.Decimals<=0)O->Text=FString::Printf(TEXT("%.0f"),O->Pad.Value);
	const FSlateFontInfo Font=FCoreStyle::GetDefaultFontStyle("Regular",36);
	const auto Key=[&](const TCHAR* Shown,TFunction<void()> Do,TAttribute<bool> bOn=true)
	{
		return SNew(SButton).HAlign(HAlign_Center).VAlign(VAlign_Center).IsEnabled(bOn).IsFocusable(false)
			.OnClicked_Lambda([Do=MoveTemp(Do)]{Do();return FReply::Handled();})[SNew(STextBlock).Font(Font).Text(FText::FromString(Shown))];
	};
	const TSharedRef<SUniformGridPanel> Grid=SNew(SUniformGridPanel).SlotPadding(6);
	const TCHAR* Digits=TEXT("789456123");
	for(int32 I=0;I<9;++I){const TCHAR C=Digits[I];const TCHAR Word[2]={C,0};Grid->AddSlot(I%3,I/3)[Key(Word,[O,C]{Press(*O,C);})];}
	Grid->AddSlot(1,3)[Key(TEXT("0"),[O]{Press(*O,TEXT('0'));})];
	if(O->Pad.Decimals>0)Grid->AddSlot(2,3)[Key(TEXT("."),[O]{Press(*O,TEXT('.'));})];
	if(O->Pad.Min<0.)Grid->AddSlot(0,3)[Key(TEXT("+/-"),[O]{Press(*O,TEXT('-'));})];
	Grid->AddSlot(3,0)[Key(TEXT("<"),[O]{Press(*O,TEXT('<'));})];
	Grid->AddSlot(3,1)[Key(TEXT("X"),[O]{Finish(O,false);})];
	Grid->AddSlot(3,3)[Key(TEXT("OK"),[O]{if(Fits(*O))Finish(O,true);},TAttribute<bool>::CreateLambda([O]{return Fits(*O);}))];
	AOKVRPanel* Board=AOKVRPanel::Open(World,SNew(SBorder).Padding(20).BorderImage(FCoreStyle::Get().GetBrush("WhiteBrush")).BorderBackgroundColor(FLinearColor(.02f,.03f,.05f,1.f))
	[
		SNew(SVerticalBox)
		+SVerticalBox::Slot().AutoHeight()[SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Regular",22)).Text(O->Pad.Title)]
		+SVerticalBox::Slot().AutoHeight().Padding(0,6,0,14)[SNew(STextBlock).Font(Font).Justification(ETextJustify::Right)
			.Text_Lambda([O]{return FText::FromString(O->Text.IsEmpty()?TEXT(" "):*O->Text);})
			.ColorAndOpacity_Lambda([O]{return FSlateColor(Fits(*O)?FLinearColor::White:FLinearColor(1.f,.35f,.3f));})]
		+SVerticalBox::Slot().FillHeight(1)[Grid]
	],FIntPoint(480,600),32.f);
	if(!Board)return nullptr;
	Board->PlaceInFront(60.f,20.f);
	O->Board=Board;GOpen=O;
	Board->OnDestroyed.AddDynamic(Board,&AOKVRPanel::PadGone);
	return Board;
}
void OKVR::CloseNumberPad(){if(const auto O=GOpen){GOpen.Reset();Finish(O,false);}}
// Its world went, or a scene took the board away: that is an answer too.
void AOKVRPanel::PadGone(AActor* Gone){if(const auto O=GOpen;O&&O->Board.Get(true)==Gone){GOpen.Reset();Finish(O,false);}}
