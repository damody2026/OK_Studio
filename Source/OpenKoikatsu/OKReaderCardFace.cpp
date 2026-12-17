#include "OKReaderScreen.h"

#include "OKCardPreviewCapture.h"
#include "OKCharacterController.h"
#include "KKPreviewActor.h"
#include "OKReaderText.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "ImageUtils.h"
#include "Modules/ModuleManager.h"

// Re-shooting the card's own picture before a save. The original's maker takes it at 252 x 352 from the character as
// she stands, and that is the size written here: a card is read by the game's own list, which draws it at that size.
//
// The picture comes from the capture that already exists for the APNG export (`OKCardPreviewCapture::Begin` gives
// four views: face close-up, front, side, back), so this is not a second camera -- it is the first two of those four,
// resized. The capture is 768 x 1024; the resize is the only arithmetic here.
namespace
{
// PNG bytes -> PNG bytes at the card's size. Empty on failure, with why in `Error`.
bool ResizeToCardFace(const TArray<uint8>& Png, TArray<uint8>& Out, FString& Error)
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
	// 252 x 352 is the original's card picture (ChaCustom's capture). Keeping to it means a card saved here sits in
	// the game's own list the same size as one the game wrote.
	const int32 CardWidth = 252, CardHeight = 352;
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

void UOKReaderScreen::BuildCardFacePage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!Page)return;
	TWeakObjectPtr<UOKCharacterController> Weak(G);
	auto Label=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);}
		return C;
	};
	Label(Page,OKReaderT(TEXT("reader.card_face.about")));
	if(!G->CardFaceStatus.IsEmpty())Label(Page,G->CardFaceStatus);
	// Which of the four views: 0 is the face close-up, 1 the front of the whole figure.
	auto Shoot=[Weak](int32 View)
	{
		if(!Weak.IsValid())return;
		UOKCharacterController* C=Weak.Get();
		AKKPreviewActor* Actor=C->PreviewActor.Get();
		if(!IsValid(Actor)){C->CardFaceStatus=OKReaderT(TEXT("reader.card_face.no_model"));return;}
		if(C->bCardFaceBusy)return;
		C->bCardFaceBusy=true;
		C->CardFaceStatus=OKReaderT(TEXT("reader.card_face.shooting"));
		OKCardPreviewCapture::Begin(Actor,[Weak,View](TArray<TArray<uint8>> Views,FString Failure)
		{
			if(!Weak.IsValid())return;
			UOKCharacterController* C=Weak.Get();
			C->bCardFaceBusy=false;
			if(!Failure.IsEmpty()||!Views.IsValidIndex(View)||Views[View].Num()==0)
			{
				C->CardFaceStatus=OKReaderMsg(TEXT("reader.card_face.failed"),OKReaderArgs(TEXT("why"),Failure.IsEmpty()?OKReaderT(TEXT("reader.card_face.no_view")):Failure));
				return;
			}
			TArray<uint8> Picture;FString Error;
			if(!ResizeToCardFace(Views[View],Picture,Error))
			{
				C->CardFaceStatus=OKReaderMsg(TEXT("reader.card_face.failed"),OKReaderArgs(TEXT("why"),Error));
				return;
			}
			// The card keeps it from here: 另存 writes `Header.PreviewPng` as the file's picture, so nothing else has
			// to know this happened.
			C->Selected.Header.PreviewPng=MoveTemp(Picture);
			C->Selected.Header.PngEndOffset=C->Selected.Header.PreviewPng.Num();
			C->CardFaceStatus=OKReaderT(TEXT("reader.card_face.ready"));
		});
	};
	UDreamWidget* Row=MakeWrapPanel(Page,4.f);
	MakeOwnButton(Row,OKReaderT(TEXT("reader.card_face.shoot_face")),[Shoot](){Shoot(0);});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.card_face.shoot_body")),[Shoot](){Shoot(1);});
}
