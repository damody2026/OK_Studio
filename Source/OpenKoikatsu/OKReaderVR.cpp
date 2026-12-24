#include "OKReaderVR.h"
#include "OKReaderText.h"
#include "OKSlateInput.h"
#include "OKVR.h"
#include "OKVRPanel.h"
#include "OKVRSettings.h"
#include "Containers/Ticker.h"
#include "Core/Components/DreamCanvas.h"
#include "Core/DreamScreenUISubsystem.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/TextureRenderTarget2D.h"
#include "GameFramework/PlayerController.h"
#include "UnrealClient.h"
#include "Widgets/Images/SImage.h"
#include "Widgets/SCompoundWidget.h"

namespace
{
// The flat screen's picture; the pointer on it goes to the flat screen. Handed on after the event is over: this is inside
// Slate's own handling of the hand's pointer, and the flat screen's is another one.
class SFlatScreen:public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SFlatScreen){}SLATE_ARGUMENT(UTexture*,Picture) SLATE_ARGUMENT(FIntPoint,Size) SLATE_END_ARGS()
	void Construct(const FArguments& Args)
	{
		Brush.SetResourceObject(Args._Picture);Brush.ImageSize=FVector2D(Args._Size);Brush.DrawAs=ESlateBrushDrawType::Image;
		ChildSlot[SNew(SImage).Image(&Brush)];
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
