#include "OKHUD.h"
#include "OKGalleryWidget.h"
#include "KKPreviewActor.h"
#include "OKReaderScreen.h"
#include "OKVR.h"
#include "OKReaderGlyphWarm.h"
#include "Blueprint/UserWidget.h"
#include "Camera/PlayerCameraManager.h"
#include "Components/SizeBox.h"
#include "Engine/Canvas.h"
#include "Engine/Engine.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "UnrealClient.h"

void AOKHUD::BeginPlay()
{
	Super::BeginPlay();
	FString Manifest;
	if(FParse::Value(FCommandLine::Get(),TEXT("StreetSocialManifest="),Manifest)||FParse::Value(FCommandLine::Get(),TEXT("CrowdRuntimeScene="),Manifest))return;
	APlayerController* PC = GetOwningPlayerController();
	if (!PC)
	{
		return;
	}
	Gallery = CreateWidget<UOKGalleryWidget>(PC, UOKGalleryWidget::StaticClass());
	if (Gallery)
	{
		Gallery->AddToViewport(100);
		// The reader's words into the glyph caches before the first card shows them (OKReaderGlyphWarm.h).
		OKStartReaderGlyphWarm();
	}
}

void AOKHUD::SetGalleryVisible(bool bVisible)
{
	if (Gallery)
	{
		Gallery->SetVisibility(bVisible ? ESlateVisibility::Visible : ESlateVisibility::Collapsed);
	}
	bShowHUD = bVisible;
}

void AOKHUD::DrawHUD()
{
	Super::DrawHUD();
	// The card reader's camera follows a character's style, so a ruler beside the character shows the height: real centimetres
	// from the ground in the character's plane, drawn here to stay out of the card captures.
	APlayerController* PC = GetOwningPlayerController();
	// A screenshot without the UI is the character alone: the character MCP's images are measured.
	if (FScreenshotRequest::IsScreenshotRequested() && !FScreenshotRequest::ShouldShowUI()) return;
	// In VR it stands beside her in the room (OKReaderVR::Beside): here it would lie flat over both eyes.
	if (OKVR::Active()) return;
	if (!Canvas || !Gallery || !PC || !PC->PlayerCameraManager || !Gallery->bModelLayout || Gallery->bOkStudioOpen || Gallery->InteractionWidget || Gallery->InteractionScene) return;
	// The ruler is drawn over the DreamGUI screen, so it would run across the colour window (KK / KKS): none while it is open.
	if (Gallery->ReaderScreen && Gallery->ReaderScreen->IsColourWindowOpen()) return;
	const AKKPreviewActor* Actor = Gallery->PreviewActor;
	if (!IsValid(Actor) || !Actor->Session.IsOpen()) return;
	const FVector Ground = Gallery->StyledActor == Actor ? Gallery->StyledActorLocation : Actor->GetActorLocation();
	const FVector Side = FRotationMatrix(FRotator(0.f, PC->PlayerCameraManager->GetCameraRotation().Yaw, 0.f)).GetUnitAxis(EAxis::Y);
	const FVector Foot = Ground + Side * (72.f * Actor->GetActorScale3D().Z);
	// Slate draws over the HUD: the ruler stays left of the right panel, its marks and numbers going left from there.
	float Right = Canvas->ClipX;
	const FGeometry& Root = Gallery->GetCachedGeometry();
	if (Gallery->MotionPanel && Gallery->MotionPanel->IsVisible() && Root.GetLocalSize().X > 0.f)
		Right *= Root.AbsoluteToLocal(Gallery->MotionPanel->GetCachedGeometry().GetAbsolutePosition()).X / Root.GetLocalSize().X;
	const FLinearColor Colour(1.f, .93f, .6f);
	UFont* Font = GEngine->GetMediumFont();
	float X = FMath::Min(Canvas->Project(Foot).X, Right - 12.f);
	// The DreamGUI reader screen (its UMG panels are hidden and no longer where it draws): the ruler stands on the
	// character's left, inside the 3D view between the panels, so it clears the right panel and the card's name plate at
	// the view's bottom right; its numbers (76 px left of the line) stay off the left panel.
	FVector Base = Foot;
	float ViewLeft = 0.f, ViewRight = 0.f, Top = 0.f, Bottom = Canvas->ClipY;
	if (Gallery->ReaderScreen && Gallery->ReaderScreen->ViewSpan(FVector2D(Canvas->ClipX, Canvas->ClipY), ViewLeft, ViewRight, Top, &Bottom))
	{
		Base = Ground - Side * (72.f * Actor->GetActorScale3D().Z);
		X = FMath::Clamp(Canvas->Project(Base).X, ViewLeft + 90.f, FMath::Max(ViewLeft + 90.f, ViewRight - 12.f));
	}
	// 臉部鏡頭不畫尺：拉近到只看得到臉的時候，那幾格刻度就壓在臉旁邊，量不到任何東西
	// （2026-12-18 走查 C3）。判斷不靠「現在是哪個鏡頭預設」—— 讀卡器沒存那件事 ——
	// 而是看畫面現在涵蓋多少公分：100 cm 投影出來比兩個畫面高還長，就是看不到 50 cm 的近鏡。
	// 兩倍是挑的，不是量出來的；全身與半身都還在尺的範圍內，臉部與眼睛的鏡頭落在外面。
	{
		const float Span = FMath::Abs(Canvas->Project(Base + FVector(0.f, 0.f, 100.f)).Y - Canvas->Project(Base).Y);
		const float ViewHeight = FMath::Max(1.f, Canvas->ClipY - Top);
		if (Span > ViewHeight * 2.f) return;
	}
	TOptional<float> LastY;
	for (int32 Height = 0; Height <= 300; Height += 10)
	{
		const FVector At = Canvas->Project(Base + FVector(0.f, 0.f, Height));
		if (At.Z <= 0.f) return;	// behind the camera
		if (At.Y < Top) return;	// above: the camera bar and the notice under it
		if (At.Y + 9.f > Bottom) continue;
		const bool bMajor = Height % 50 == 0;
		DrawLine(X - (bMajor ? 18.f : 9.f), At.Y, X, At.Y, Colour, bMajor ? 2.f : 1.f);
		if (bMajor) DrawText(FString::Printf(TEXT("%d cm"), Height), Colour, X - 76.f, At.Y - 9.f, Font);
		if (LastY) DrawLine(X, *LastY, X, At.Y, Colour, 2.f);
		LastY = At.Y;
	}
}
