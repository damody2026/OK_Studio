#include "OKReaderVR.h"
#include "OKGalleryWidget.h"
#include "OKReaderScreen.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"
#include "KKPreviewActor.h"
#include "OKSlateInput.h"
#include "OKVR.h"
#include "OKVRPanel.h"
#include "OKVRSettings.h"
#include "Async/Async.h"
#include "Components/ComboBoxString.h"
#include "Components/WidgetComponent.h"
#include "Containers/Ticker.h"
#include "Core/Components/DreamCanvas.h"
#include "Core/DreamScreenUISubsystem.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/TextureRenderTarget2D.h"
#include "GameFramework/PlayerController.h"
#include "UnrealClient.h"
#include "Styling/CoreStyle.h"
#include "Widgets/Images/SImage.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/SLeafWidget.h"
#include "Widgets/SOverlay.h"
#include "Widgets/Text/STextBlock.h"
#include "Widgets/SCompoundWidget.h"

namespace
{
// Which interface the reader shows, where the window has its drop-down. A list of buttons on the board itself: a drop-down
// opens a window of its own, which a board has no room for. Without the old one (legacy): it has no screen to put on a
// board, so there would be no way back.
TSharedRef<SWidget> InterfaceChoice()
{
	const auto Label=[](const OKReaderUi::FSet& Set)
	{
		const FString Id=FString::Printf(TEXT("reader.settings.uiset_%s"),*Set.Name),Text=OKReaderT(Id);
		return FText::FromString(Text==Id?Set.Label:Text);
	};
	const auto Row=[](const TAttribute<FText>& Text,FOnClicked Click)
	{
		return SNew(SButton).OnClicked(Click).ContentPadding(FMargin(10,4))[SNew(STextBlock).Text(Text).Font(FCoreStyle::GetDefaultFontStyle("Regular",11))];
	};
	const TSharedRef<SVerticalBox> List=SNew(SVerticalBox).Visibility(EVisibility::Collapsed);
	for(const OKReaderUi::FSet& Set:OKReaderUi::Sets())
	{
		if(Set.IsLegacy())continue;
		// After the click is over: the screen it was made on goes with it.
		List->AddSlot().AutoHeight()[Row(Label(Set),FOnClicked::CreateLambda([Name=Set.Name,Weak=TWeakPtr<SWidget>(List)]
		{
			if(const auto Open=Weak.Pin())Open->SetVisibility(EVisibility::Collapsed);
			AsyncTask(ENamedThreads::GameThread,[Name]{FString Note;if(!UOKReaderScreen::SwitchTo(Name,Note))UE_LOG(LogTemp,Warning,TEXT("OK VR reader: %s"),*Note);});
			return FReply::Handled();
		}))];
	}
	return SNew(SVerticalBox)
		+SVerticalBox::Slot().AutoHeight()[Row(TAttribute<FText>::CreateLambda([Label]{return Label(OKReaderUi::Active());}),FOnClicked::CreateLambda([List]
		{
			List->SetVisibility(List->GetVisibility()==EVisibility::Collapsed?EVisibility::Visible:EVisibility::Collapsed);return FReply::Handled();
		}))]
		+SVerticalBox::Slot().AutoHeight()[List];
}
// The ruler's face: 0 to 300 cm, a line with its marks and numbers to the left, as AOKHUD draws it.
class SHeightRuler:public SLeafWidget
{
public:
	static constexpr int32 PerCm=4,Wide=160,Line=150,Margin=12,Tall=300*PerCm+2*Margin;
	SLATE_BEGIN_ARGS(SHeightRuler){}SLATE_END_ARGS()
	void Construct(const FArguments&){}
	virtual FVector2D ComputeDesiredSize(float) const override{return FVector2D(Wide,Tall);}
	virtual int32 OnPaint(const FPaintArgs&,const FGeometry& G,const FSlateRect&,FSlateWindowElementList& Out,int32 Layer,const FWidgetStyle&,bool) const override
	{
		const FLinearColor Colour(1.f,.93f,.6f);const FSlateFontInfo Font=FCoreStyle::GetDefaultFontStyle("Regular",15);
		const auto Stroke=[&](FVector2f A,FVector2f B,float Width){FSlateDrawElement::MakeLines(Out,Layer,G.ToPaintGeometry(),TArray<FVector2f>{A,B},ESlateDrawEffect::None,Colour,true,Width);};
		const float Bottom=Tall-Margin;
		Stroke(FVector2f(Line,Margin),FVector2f(Line,Bottom),3.f);
		for(int32 Height=0;Height<=300;Height+=10)
		{
			const bool bMajor=Height%50==0;const float Y=Bottom-Height*PerCm;
			Stroke(FVector2f(Line-(bMajor?28.f:14.f),Y),FVector2f(Line,Y),bMajor?3.f:2.f);
			if(bMajor)FSlateDrawElement::MakeText(Out,Layer+1,G.ToPaintGeometry(FVector2f(110,24),FSlateLayoutTransform(FVector2f(24,FMath::Clamp(Y-12.f,0.f,float(Tall-24))))),
				FString::Printf(TEXT("%d cm"),Height),Font,ESlateDrawEffect::None,Colour);
		}
		return Layer+1;
	}
};
TWeakObjectPtr<AActor> GRuler;
// The flat screen's picture; the pointer on it goes to the flat screen. Handed on after the event is over: this is inside
// Slate's own handling of the hand's pointer, and the flat screen's is another one.
class SFlatScreen:public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SFlatScreen){}SLATE_ARGUMENT(UTexture*,Picture) SLATE_ARGUMENT(FIntPoint,Size) SLATE_END_ARGS()
	void Construct(const FArguments& Args)
	{
		Brush.SetResourceObject(Args._Picture);Brush.ImageSize=FVector2D(Args._Size);Brush.DrawAs=ESlateBrushDrawType::Image;
		ChildSlot[SNew(SOverlay)+SOverlay::Slot()[SNew(SImage).Image(&Brush)]
			+SOverlay::Slot().HAlign(HAlign_Right).VAlign(VAlign_Top).Padding(TAttribute<FMargin>::CreateLambda([]{return FMargin(0,8,OKReaderUi::Active().Style.UiSwitchRight,0);}))[InterfaceChoice()]];
	}
	virtual FReply OnMouseMove(const FGeometry& G,const FPointerEvent& E) override{const FVector2D P=At(G,E);return Later([P]{OKSlateInput::MouseMove(P);});}
	virtual FReply OnMouseButtonDown(const FGeometry& G,const FPointerEvent& E) override
	{
		const FVector2D P=At(G,E);const FKey K=E.GetEffectingButton();
		return Later([P,K]{OKSlateInput::MouseDown(P,K);}).CaptureMouse(SharedThis(this));	// a slider dragged off the board is still held
	}
	virtual FReply OnMouseButtonUp(const FGeometry& G,const FPointerEvent& E) override
	{
		const FVector2D P=At(G,E);const FKey K=E.GetEffectingButton();
		return Later([P,K]{OKSlateInput::MouseUp(P,K);}).ReleaseMouseCapture();
	}
	virtual FReply OnMouseButtonDoubleClick(const FGeometry& G,const FPointerEvent& E) override{return OnMouseButtonDown(G,E);}
	virtual FReply OnMouseWheel(const FGeometry& G,const FPointerEvent& E) override{const FVector2D P=At(G,E);const float N=E.GetWheelDelta();return Later([P,N]{OKSlateInput::MouseWheel(P,N);});}
private:
	static FVector2D At(const FGeometry& G,const FPointerEvent& E){return FVector2D(G.AbsoluteToLocal(E.GetScreenSpacePosition()));}
	static FReply Later(TFunction<void()> Do)
	{
		FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Do=MoveTemp(Do)](float){Do();return false;}));
		return FReply::Handled();
	}
	FSlateBrush Brush;
};
struct FScreen
{
	TStrongObjectPtr<UTextureRenderTarget2D> Picture;TWeakObjectPtr<AOKVRPanel> Board;TWeakObjectPtr<UDreamCanvas> Canvas;
}GFlat;
}

void OKReaderVR::Tick(APlayerController* Player,bool bShown)
{
	if(!OKVR::Active()||!Player||!GEngine||!GEngine->GameViewport||!GEngine->GameViewport->Viewport)return;
	auto* Screens=UDreamScreenUISubsystem::Get(Player->GetWorld());
	UDreamCanvas* Canvas=Screens?Screens->GetScreenCanvas(Player):nullptr;
	const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();
	if(!Canvas||Size.X<=0||Size.Y<=0)return;
	if(GFlat.Canvas!=Canvas||!GFlat.Board.IsValid()||!GFlat.Picture||GFlat.Picture->SizeX!=Size.X||GFlat.Picture->SizeY!=Size.Y)
	{
		if(GFlat.Board.IsValid())GFlat.Board->Destroy();
		GFlat.Picture.Reset(NewObject<UTextureRenderTarget2D>());
		GFlat.Picture->ClearColor=FLinearColor::Transparent;GFlat.Picture->InitCustomFormat(Size.X,Size.Y,PF_B8G8R8A8,false);
		// As many pixels as the flat screen, so that a pixel of the one is the same place on the other.
		Canvas->SetRenderTargetSizeMode(EDreamCanvasRenderTargetSizeMode::CanvasFitToRenderTarget);
		Canvas->SetRenderTarget(GFlat.Picture.Get());Canvas->SetRenderMode(EDreamRenderMode::RenderTarget);
		GFlat.Canvas=Canvas;
		// The middle of the reader's screen is empty: she is seen through the board, as through a frame.
		GFlat.Board=AOKVRPanel::Open(Player->GetWorld(),SNew(SFlatScreen).Picture(GFlat.Picture.Get()).Size(Size),Size,150.f);
		OKVR::SetWords([](const FString& Id){return OKReaderT(Id);});
		if(GFlat.Board.IsValid())
		{
			GFlat.Board->PlaceInFront(110.f,0.f);
			GFlat.Board->WantsKeys=[]{return OKSlateInput::IsEditing();};
			GFlat.Board->OnKey=[](TCHAR C){if(C==TEXT('\b'))OKSlateInput::TapKey(EKeys::BackSpace,{});else if(C==TEXT('\r'))OKSlateInput::TapKey(EKeys::Enter,{});else OKSlateInput::TypeText(FString::Chr(C),true);};
		}
		UE_LOG(LogTemp,Display,TEXT("OK VR reader: the screen is on a board, %dx%d, board=%d"),Size.X,Size.Y,GFlat.Board.IsValid());
	}
	if(GFlat.Board.IsValid())
	{
		GFlat.Board->Show(bShown);
		// The menu button brings the board back in front.
		if(bShown&&(OKVR::Pressed(OKVR::EHand::Left,OKVR::EButton::Menu)))GFlat.Board->PlaceInFront(110.f,0.f);
	}
}

void OKReaderVR::Beside(UOKCharacterController* Reader,bool bShown)
{
	if(!OKVR::Active()||!Reader)return;
	if(Reader->ReaderUiChoice)if(UWidget* Box=Reader->ReaderUiChoice->GetParent())if(Box->GetVisibility()!=ESlateVisibility::Collapsed)Box->SetVisibility(ESlateVisibility::Collapsed);
	const AKKPreviewActor* Her=Reader->PreviewActor;
	const bool bRuler=bShown&&Reader->bModelLayout&&!Reader->bOkStudioOpen&&!Reader->InteractionWidget&&!Reader->InteractionScene&&IsValid(Her)&&Her->Session.IsOpen();
	if(!bRuler){if(GRuler.IsValid())GRuler->SetActorHiddenInGame(true);return;}
	if(!GRuler.IsValid()||GRuler->GetWorld()!=Reader->GetWorld())
	{
		FActorSpawnParameters P;P.ObjectFlags|=RF_Transient;
		AActor* Ruler=Reader->GetWorld()->SpawnActor<AActor>(P);if(!Ruler)return;
		auto* Face=NewObject<UWidgetComponent>(Ruler);Ruler->SetRootComponent(Face);
		Face->SetCollisionEnabled(ECollisionEnabled::NoCollision);Face->SetCastShadow(false);Face->SetBlendMode(EWidgetBlendMode::Transparent);
		Face->SetTwoSided(false);Face->SetWindowFocusable(false);
		Face->SetDrawSize(FVector2D(SHeightRuler::Wide,SHeightRuler::Tall));Face->SetSlateWidget(SNew(SHeightRuler));Face->RegisterComponent();
		Ruler->SetActorScale3D(FVector(1.f/SHeightRuler::PerCm));GRuler=Ruler;
	}
	// On her left as she is seen, from where the person is and not from where they look: a turn of the head does not swing it.
	const FVector Ground=Reader->StyledActor==Her?Reader->StyledActorLocation:Her->GetActorLocation();
	const FVector Ahead=(Ground-OKVR::Head().GetLocation()).GetSafeNormal2D();
	if(!Ahead.IsNearlyZero())
	{
		const FVector Right(-Ahead.Y,Ahead.X,0.);
		const FVector Line=Ground-Right*(72.*Her->GetActorScale3D().Z);
		GRuler->SetActorLocationAndRotation(Line-Right*((SHeightRuler::Line-SHeightRuler::Wide*.5)/SHeightRuler::PerCm)+FVector(0,0,150),(-Ahead).Rotation());
	}
	GRuler->SetActorHiddenInGame(false);
}
