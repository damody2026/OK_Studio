// 即時編輯的身體（`body.*`），E 組實作。入口與存檔在 OKGalleryLiveEdit.cpp：這裡只把值套到畫面上的人物
// （`PreviewActor`），同一幀可能被呼叫好幾次（一個顏色是三個通道，各一次），昂貴的重算請合併到一幀一次。
// bFinal 只在放開滑桿、輸入數字、按重設時為 true。值不必存，回傳 true 的都會由入口寫回工作卡。
// 回傳 false＝這個鍵不能即時處理，呼叫端走原來的 properties_apply；要回傳 false 就別先改畫面。
#include "OKCharacterController.h"

bool UOKCharacterController::LiveBodyEdit(const FString& Key,double Value,bool bFinal)
{
	return false;
}
