#include "OKViewCenterModifier.h"
#include "OKReaderScreen.h"
#include "OKReaderUi.h"
#include "Camera/PlayerCameraManager.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "GameFramework/PlayerController.h"
#include "UnrealClient.h"

bool UOKViewCenterModifier::ModifyCamera(float DeltaTime, FMinimalViewInfo& InOutPOV)
{
	Super::ModifyCamera(DeltaTime, InOutPOV);
	if (!OKReaderUi::Active().Style.bCenterInView) return false;
	UOKReaderScreen* Screen = UOKReaderScreen::Shown();
	if (!Screen || !GEngine || !GEngine->GameViewport || !GEngine->GameViewport->Viewport) return false;
	const FIntPoint Size = GEngine->GameViewport->Viewport->GetSizeXY();
	if (Size.X <= 0 || Size.Y <= 0) return false;
	float Left = 0.f, Right = 0.f, Top = 0.f, Bottom = 0.f;
	if (!Screen->ViewSpan(FVector2D(Size), Left, Right, Top, &Bottom) || Right <= Left || Bottom <= Top) return false;
	// The view's middle drawn at the open span's middle, across only: the span's top moves while a notice shows, and the
	// picture would jump with it. In the projection the window runs from -1 + o to 1 + o (2 is the whole width), so a point
	// straight ahead lands at -o: o is minus where the span's middle is, in those units.
	const double CentreX = (Left + Right) * .5;
	InOutPOV.OffCenterProjectionOffset = FVector2D(1.0 - 2.0 * CentreX / Size.X, 0.0);
	return false;
}

void UOKViewCenterModifier::Install(APlayerController* Player)
{
	APlayerCameraManager* Camera = Player ? Player->PlayerCameraManager.Get() : nullptr;
	if (!Camera || Camera->FindCameraModifierByClass(UOKViewCenterModifier::StaticClass())) return;
	Camera->AddNewCameraModifier(UOKViewCenterModifier::StaticClass());
}
