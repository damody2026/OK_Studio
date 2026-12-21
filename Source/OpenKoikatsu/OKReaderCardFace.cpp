#include "OKReaderScreen.h"

#include "OKCardPreviewCapture.h"
#include "Components/StaticMeshComponent.h"
#include "OKCharacterController.h"
#include "KKPreviewActor.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"
#include "OKReaderAccessoryOps.h"
#include "OKReaderPageItems.h"
#include "OKAppearanceCardJob.h"
#include "KKGameRoot.h"
#include "HAL/FileManager.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "ImageUtils.h"
#include "Modules/ModuleManager.h"

// The original Maker writes two PNGs: the 252 × 352 card and the 240 × 320 avatar.
//
// The picture comes from the capture that already exists for the APNG export (`OKCardPreviewCapture::Begin` gives
// four views: face close-up, front, side, back), so this is not a second camera -- it is the first two of those four,
// resized. The capture is 768 x 1024; the resize is the only arithmetic here.
namespace
{
// PNG bytes -> PNG bytes at the card's size. Empty on failure, with why in `Error`.
bool ResizeCardPicture(const TArray<uint8>& Png, FIntPoint Size, TArray<uint8>& Out, FString& Error)
{
	IImageWrapperModule& Images = FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
	const TSharedPtr<IImageWrapper> Reader = Images.CreateImageWrapper(EImageFormat::PNG);
	TArray<uint8> Raw;
	if (!Reader.IsValid() || !Reader->SetCompressed(Png.GetData(), Png.Num()) || !Reader->GetRaw(ERGBFormat::BGRA, 8, Raw))
	{
		Error = TEXT("the captured picture could not be read back");
		return false;
	}
	const int32 Width = Reader->GetWidth(), Height = Reader->GetHeight();
	if (Width <= 0 || Height <= 0 || Raw.Num() != Width * Height * 4)
	{
		Error = TEXT("the captured picture has an unexpected size");
		return false;
	}
	TArray<FColor> Source;
	Source.SetNumUninitialized(Width * Height);
	FMemory::Memcpy(Source.GetData(), Raw.GetData(), Raw.Num());
	const int32 CardWidth = Size.X, CardHeight = Size.Y;
	TArray<FColor> Scaled;
	Scaled.SetNumUninitialized(CardWidth * CardHeight);
	FImageUtils::ImageResize(Width, Height, Source, CardWidth, CardHeight, Scaled, false);
	for (FColor& C : Scaled) { C.A = 255; }
	const TSharedPtr<IImageWrapper> Writer = Images.CreateImageWrapper(EImageFormat::PNG);
	if (!Writer.IsValid() || !Writer->SetRaw(Scaled.GetData(), Scaled.Num() * sizeof(FColor), CardWidth, CardHeight, ERGBFormat::BGRA, 8))
	{
		Error = TEXT("the card picture could not be encoded");
		return false;
	}
	Out = Writer->GetCompressed(100);
	if (Out.Num() == 0) { Error = TEXT("the card picture came out empty"); return false; }
	return true;
}
}

void UOKReaderScreen::BuildMakerFiles(UDreamWidget* Page)
{
	UOKCharacterController* Gallery = Controller.Get();
	if (!Gallery) return;
	const TWeakObjectPtr<UOKCharacterController> Weak(Gallery);
	auto Button = [this, Page](const TCHAR* Label, const TCHAR* Path, TFunction<void()> Action)
	{
		if (auto* Made = OwnLabel(Label, MakeOwnButton(Page, OKReaderT(Label), MoveTemp(Action))))
			Made->PathName = Path;
	};
	Button(TEXT("reader.page.maker_load_character"), TEXT("maker.files.character.load"), [this]()
	{
		bMakerCharacterLoadWindow=Controller.IsValid()&&Controller->Entries.IsValidIndex(Controller->SelectedIndex);
		MakerCharacterParts=AllMakerCharacterParts;
		ShowTab(1);
	});
	if (!Gallery->Entries.IsValidIndex(Gallery->SelectedIndex)) return;
	Button(TEXT("reader.page.maker_save_character"), TEXT("maker.files.character.save"), [this]()
	{
		CaptureCardPicture(1, [](UOKCharacterController& Active, TArray<uint8> Picture)
		{
			Active.Selected.Header.PngEndOffset = Picture.Num();
			Active.Selected.Header.PreviewPng = MoveTemp(Picture);
			Active.OnSaveKks();
		});
	});
	Button(TEXT("reader.page.maker_load_coordinate"), TEXT("maker.files.coordinate.load"), [this]() { ShowTab(2); });
	Button(TEXT("reader.page.maker_save_coordinate"), TEXT("maker.files.coordinate.save"), [this]()
	{
		CaptureCardPicture(1, [](UOKCharacterController& Active, TArray<uint8> Picture)
		{
			TGuardValue<TArray<uint8>> TemporaryPicture(Active.Selected.Header.PreviewPng, MoveTemp(Picture));
			FString Error;
			const bool Saved = OKReaderAccessoryOps::Run(&Active, TEXT("outfit.write_coordinate_card"), Error);
			Active.ScreenNote(1, 8.f, Saved ? FColor::Green : FColor::Orange,
				Saved ? Active.AccessoryOpStatus : Error);
		});
	});
	Button(TEXT("reader.props.revert"), TEXT("maker.files.character.restore"), [Weak]()
	{
		FString Error;
		if (Weak.IsValid()) OKReaderPageItems::RunAction(Weak.Get(), TEXT("revert_to_loaded"), Error);
	});
}

void UOKReaderScreen::LoadMakerCharacterParts(const FString& Source)
{
	UOKCharacterController* Gallery=Controller.Get();
	if(!Gallery||MakerCharacterParts==0||!Gallery->Entries.IsValidIndex(Gallery->SelectedIndex))return;
	if(Gallery->bLoadInFlight||Gallery->bAppearanceBusy||Gallery->bPropertyBusy||Gallery->bCardFaceBusy)return;
	if(!Gallery->PendingProperties.IsEmpty())
	{
		Gallery->ScreenNote(1,5.f,FColor::Orange,OKReaderT(TEXT("reader.cards.maker_character_apply_pending")));
		return;
	}
	const int32 Selection=Gallery->SelectedIndex, Outfit=Gallery->OutfitIndex, Generation=Gallery->LoadGeneration;
	const FString Target=Gallery->Entries[Selection].Path;
	if(FPaths::IsSamePath(Target,Source))return;
	const FString Output=Gallery->AppearanceWorkFolder(Target)/(FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".png"));
	const FString Input=FPaths::ChangeExtension(Output,TEXT("input.png"));
	const auto Request=MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("action"),TEXT("maker_character_load"));
	Request->SetStringField(TEXT("card"),Input);
	Request->SetStringField(TEXT("source"),Source);
	Request->SetStringField(TEXT("output"),Output);
	Request->SetNumberField(TEXT("parts"),MakerCharacterParts);
	Request->SetNumberField(TEXT("outfit"),Outfit);
	const auto Job=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Gallery->Selected);
	Gallery->AppearanceRoot=Gallery->OpenedGameRoot.IsEmpty()?UKKGameRoot::UserOrDefaultRoot():Gallery->OpenedGameRoot;
	Gallery->bAppearanceBusy=true;
	Gallery->RunAppearanceRequest(Request,[Weak=TWeakObjectPtr<UOKReaderScreen>(this),Selection,Generation,Outfit,Target,Input,Output,Job]
		(UOKCharacterController* Active,TSharedPtr<FJsonObject> Data,const FString& Error)
	{
		Active->bAppearanceBusy=false;
		IFileManager::Get().Delete(*Input,false,true);
		if(Active->SelectedIndex!=Selection||Active->LoadGeneration!=Generation||Active->OutfitIndex!=Outfit
			||!Active->Entries.IsValidIndex(Selection)||!FPaths::IsSamePath(Active->Entries[Selection].Path,Target))return;
		if(!Data)
		{
			Active->ScreenNote(1,8.f,FColor::Orange,OKReaderT(TEXT("reader.clothes.apply_failed"))+Error);
			return;
		}
		Active->Selected=MoveTemp(Job->Card);
		Active->SetWorkingCardPath(Output);
		Active->bIndependentCards=Data->GetBoolField(TEXT("independent"));
		Active->OutfitIndex=FMath::Clamp(Outfit,0,FMath::Max(0,Active->Selected.Outfits.Num()-1));
		Active->EditorProperties.Reset();
		Active->PreviewResourceSignature.Empty();
		Active->RefreshOutfitList();
		// The loaded parts' face / body numbers into the shape rows (the face-preset load does the same): without it the
		// rows kept showing the card loaded before while the character had the new numbers (2026-12-21, swisseditor).
		Active->SyncShapeSliders();
		Active->OnLoad3D();
		if(auto* Screen=Weak.Get())Screen->ShowTab(0);
	},Job);
}

void UOKReaderScreen::BuildCardFacePage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!Page)return;
	auto Label=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);}
		return C;
	};
	Label(Page,OKReaderT(OKReaderUi::Active().Style.bMakerLayout?TEXT("reader.card_face.about_maker"):TEXT("reader.card_face.about")));
	if(!G->CardFaceStatus.IsEmpty())Label(Page,G->CardFaceStatus);
	// Which of the four views: 0 is the face close-up, 1 the front of the whole figure.
	auto Shoot=[this](int32 View)
	{
		const bool bAvatar = View == 0 && OKReaderUi::Active().Style.bMakerLayout;
		CaptureCardPicture(View, [bAvatar](UOKCharacterController& Active, TArray<uint8> Picture)
		{
			if (bAvatar) Active.Selected.Header.FacePng = MoveTemp(Picture);
			else
			{
				Active.Selected.Header.PngEndOffset = Picture.Num();
				Active.Selected.Header.PreviewPng = MoveTemp(Picture);
			}
		});
	};
	UDreamWidget* Row=MakeWrapPanel(Page,4.f);
	MakeOwnButton(Row,OKReaderT(TEXT("reader.card_face.shoot_face")),[Shoot](){Shoot(0);});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.card_face.shoot_body")),[Shoot](){Shoot(1);});
}

void UOKReaderScreen::CaptureCardPicture(int32 View, TFunction<void(UOKCharacterController&, TArray<uint8>)> Apply)
{
	UOKCharacterController* Gallery = Controller.Get();
	if (!Gallery || Gallery->bCardFaceBusy) return;
	AKKPreviewActor* Actor = Gallery->PreviewActor.Get();
	if (!IsValid(Actor) || Gallery->PreviewIndex != Gallery->SelectedIndex || Gallery->PreviewOutfitIndex != Gallery->OutfitIndex ||
		!Gallery->Entries.IsValidIndex(Gallery->SelectedIndex) || Gallery->PreviewCardPath != Gallery->Entries[Gallery->SelectedIndex].Path)
	{
		Gallery->CardFaceStatus = OKReaderT(TEXT("reader.card_face.no_model"));
		Gallery->ScreenNote(1, 8.f, FColor::Orange, Gallery->CardFaceStatus);
		return;
	}
	const FString Card = Gallery->PreviewCardPath;
	const int32 Outfit = Gallery->OutfitIndex;
	const int32 Generation = Gallery->LoadGeneration;
	const bool bAvatar = View == 0 && OKReaderUi::Active().Style.bMakerLayout;
	Gallery->bCardFaceBusy = true;
	Gallery->CardFaceStatus = OKReaderT(TEXT("reader.card_face.shooting"));
	const TWeakObjectPtr<UOKCharacterController> Weak(Gallery);
	OKCardPreviewCapture::BeginFramed(Actor, [Weak, View, Card, Outfit, Generation, bAvatar, Apply = MoveTemp(Apply)]
		(TArray<TArray<uint8>> Views, FString Failure)
	{
		UOKCharacterController* Active = Weak.Get();
		if (!Active) return;
		Active->bCardFaceBusy = false;
		if (Active->LoadGeneration != Generation || !Active->Entries.IsValidIndex(Active->SelectedIndex) ||
			Active->Entries[Active->SelectedIndex].Path != Card || Active->OutfitIndex != Outfit)
		{
			Active->CardFaceStatus.Reset();
			return;
		}
		if (Failure.IsEmpty() && (!Views.IsValidIndex(View) || Views[View].IsEmpty()))
			Failure = OKReaderT(TEXT("reader.card_face.no_view"));
		TArray<uint8> Picture;
		if (Failure.IsEmpty()) ResizeCardPicture(Views[View], bAvatar ? FIntPoint(240, 320) : FIntPoint(252, 352), Picture, Failure);
		if (!Failure.IsEmpty())
		{
			Active->CardFaceStatus = OKReaderMsg(TEXT("reader.card_face.failed"), OKReaderArgs(TEXT("why"), Failure));
			Active->ScreenNote(1, 8.f, FColor::Orange, Active->CardFaceStatus);
			return;
		}
		Active->CardFaceStatus = OKReaderT(TEXT("reader.card_face.ready"));
		Apply(*Active, MoveTemp(Picture));
	}, bAvatar ? FString() : MakerFrameFile(0), bAvatar ? FString() : MakerFrameFile(1),
		MakerBackdropPlane.IsValid() && MakerBackdropPlane->IsVisible() ? MakerBackdropSource : FString());
}
