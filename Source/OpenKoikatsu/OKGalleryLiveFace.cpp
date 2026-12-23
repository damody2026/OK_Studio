// 即時編輯的臉部（`face.*`）。入口與存檔在 OKGalleryLiveEdit.cpp；回傳 false 就走原來的 properties_apply。
#include "OKCharacterController.h"
#include "KKPreviewActor.h"
#include "Dom/JsonObject.h"
#include "HAL/PlatformTime.h"
#include "Containers/Ticker.h"

bool UOKCharacterController::LiveFaceEdit(const FString& Key,double Value,bool bFinal)
{
	// 臉部合成圖、眉毛眼線、眼睛（瞳孔、眼白、高光）都在這裡；這張卡做不到的回傳 -1，照原來的寫卡重開。
	if(Key==TEXT("face.doubleTooth"))return PreviewActor->ShowDoubleTeeth(Value!=0);
	return PreviewActor->SetLiveFace(Key,static_cast<float>(Value))>=0;
}

bool UOKCharacterController::TryLiveEyeCopy(int32 From)
{
	if(From<0||From>1||!CanLiveEdit()||bLooksBusy||bLooksWriting)return false;
	// A kind still being read, or a copy not written yet: in the order they were asked for.
	if(LivePicking()||LiveCopies.Num())return DeferForLiveEdits([From](UOKCharacterController* G,const FString& Error)
	{
		if(!Error.IsEmpty()||G->TryLiveEyeCopy(From))return;
		auto Op=MakeShared<FJsonObject>();Op->SetStringField(TEXT("op"),TEXT("eye_copy"));Op->SetNumberField(TEXT("from"),From);
		const FString Refused=G->ApplyCardAction(TEXT("properties_apply"),{MakeShared<FJsonValueObject>(Op)},{{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!G->bIndependentCards)}});
		if(!Refused.IsEmpty())G->ScreenNote(71,6.f,FColor::Orange,Refused);
	});
	if(PreviewActor->CopyLiveEye(From)<0)return false;
	const FString Source=FString::Printf(TEXT("face.pupil.%d."),From),To=FString::Printf(TEXT("face.pupil.%d."),1-From);
	// The card's own numbers are copied where it is written (ops.rs); those not on it yet are said, and what the other eye had is gone.
	for(auto It=LiveUnsaved.CreateIterator();It;++It)if(It.Key().StartsWith(To))It.RemoveCurrent();
	for(const auto& Edit:TMap<FString,double>(LiveUnsaved))if(Edit.Key.StartsWith(Source))LiveUnsaved.Add(To+Edit.Key.Mid(Source.Len()),Edit.Value);
	LiveCopies.Add(From);
	for(const TSharedPtr<FJsonObject>& Row:EditorProperties)
	{
		const FString Key=Row->GetStringField(TEXT("key"));
		if(!Key.StartsWith(To))continue;
		if(const auto* Of=EditorProperties.FindByPredicate([Name=Source+Key.Mid(To.Len())](const auto& P){return P->GetStringField(TEXT("key"))==Name;}))
			Row->SetField(TEXT("value"),(*Of)->Values.FindRef(TEXT("value")));
	}
	for(const TCHAR* Kind:{TEXT("pupil"),TEXT("gradation")})if(const auto Eye=AppearanceCurrent.FindRef(FString::Printf(TEXT("%s%d"),Kind,From)))
	{
		const FString Other=FString::Printf(TEXT("%s%d"),Kind,1-From);
		FString Item;Eye->TryGetStringField(TEXT("item"),Item);
		AppearanceCurrent.Add(Other,Eye);AppearanceSelectedKeys.Add(Other,Item);
	}
	LiveSaveAt=FPlatformTime::Seconds();
	// The page is built again once she shows it: doing it now would make this very frame long.
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Weak=TWeakObjectPtr<UOKCharacterController>(this),Selection=SelectedIndex](float)
	{
		if(auto* G=Weak.Get();G&&G->SelectedIndex==Selection)G->RebuildPropertyControls();
		return false;
	}),.1f);
	return true;
}
