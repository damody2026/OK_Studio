// 即時編輯的臉部（`face.*`）。入口與存檔在 OKGalleryLiveEdit.cpp；回傳 false 就走原來的 properties_apply。
#include "OKCharacterController.h"
#include "KKPreviewActor.h"

bool UOKCharacterController::LiveFaceEdit(const FString& Key,double Value,bool bFinal)
{
	// 臉部合成圖、眉毛眼線、眼睛（瞳孔、眼白、高光）都在這裡；這張卡做不到的回傳 -1，照原來的寫卡重開。
	return PreviewActor->SetLiveFace(Key,static_cast<float>(Value))>=0;
}
