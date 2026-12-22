// The gallery's way into OK Studio (Plugins/OKStudio): the loaded card becomes the scene's first character; the gallery
// hides while the studio runs and comes back when it closes. The 動作時間軸 button opens the timeline window too.
#include "OKCharacterController.h"
#include "OKReaderText.h"
#include "KKPreviewActor.h"
#include "OKSceneActor.h"
#include "OKStudioGame.h"
#include "OpenKoikatsuPlayerController.h"

void UOKCharacterController::OnEnterOkStudio()
{
	if (bOkStudioOpen || InteractionWidget || InteractionScene) return;
	if (!IsValid(PreviewActor) || !PreviewActor->Session.IsOpen() || bLoadInFlight)
	{
		ShowAnimationStatus(OKReaderT(TEXT("reader.studio.load_first")), true);
		return;
	}
	// The studio reads the card file: live edits go to it first.
	if (DeferForLiveEdits([](UOKCharacterController* G, const FString& Error) { if (Error.IsEmpty()) G->OnEnterOkStudio(); })) return;
	ApplyPendingEditorMods();
	const FString Card = !PreviewCardPath.IsEmpty() ? PreviewCardPath : (Entries.IsValidIndex(SelectedIndex) ? Entries[SelectedIndex].Path : FString());
	FString Error;
	UOKStudioGame* Game = Card.IsEmpty() ? nullptr : UOKStudioGame::Start(GetWorld(), FString(), Error);
	if (!Game) { ShowAnimationStatus(OKReaderT(TEXT("reader.studio.cannot_open")) + (Card.IsEmpty() ? FString(OKReaderT(TEXT("reader.studio.no_card"))) : Error), true); return; }
	bOkStudioOpen = true;
	OnStopPair();
	// The studio scene stands where the gallery character stood; the gallery hides until the studio closes.
	const FVector Origin = PreviewActor->GetActorLocation();
	Game->SceneActor->SetActorLocation(Origin);
	Game->Focus = Origin + FVector(0.f, 0.f, 90.f);
	Game->AddCharacter(Card, PreviewOutfitIndex != INDEX_NONE ? PreviewOutfitIndex : OutfitIndex);
	for (AKKPreviewActor* A : { PreviewActor.Get(), PartnerActor.Get() }) if (IsValid(A)) A->SetActorHiddenInGame(true);
	if (auto* PC = Cast<AOpenKoikatsuPlayerController>(GetOwningPlayer())) { PC->SetPaintPreviewActive(false); PC->bExternalMouseOwner = false; }
	VisibilityBeforeOkStudio = GetVisibility();
	SetVisibility(ESlateVisibility::Collapsed);
	TWeakObjectPtr<UOKCharacterController> Self(this);
	Game->QuitLabel = OKReaderT(TEXT("reader.studio.back_to_reader"));
	Game->OnStopped.AddLambda([Self] { if (Self.IsValid()) Self->OnOkStudioStopped(); });
	UE_LOG(LogTemp, Display, TEXT("OK studio (scene tree) open card=%s"), *Card);
}

void UOKCharacterController::OnEnterOkStudioTimeline()
{
	OnEnterOkStudio();
	if (UOKStudioGame* Game = bOkStudioOpen ? UOKStudioGame::Get() : nullptr) Game->RunUiCommand(TEXT("window.open"), TEXT("timeline"));
}

void UOKCharacterController::OnOkStudioStopped()
{
	if (!bOkStudioOpen) return;
	bOkStudioOpen = false;
	for (AKKPreviewActor* A : { PreviewActor.Get(), PartnerActor.Get() }) if (IsValid(A)) A->SetActorHiddenInGame(false);
	SetVisibility(VisibilityBeforeOkStudio);
	SetModelLayout(bModelLayout);
	ApplyClickInputMode();
	UE_LOG(LogTemp, Display, TEXT("OK studio (scene tree) closed"));
}
