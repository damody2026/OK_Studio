// 即時編輯的身體（`body.*`），E 組實作。入口與存檔在 OKGalleryLiveEdit.cpp：這裡只把值套到畫面上的人物
// （`PreviewActor`），同一幀可能被呼叫好幾次（一個顏色是三個通道，各一次），貼圖的重畫由 KKPreviewLiveBody.cpp 合併到一幀一次。
// bFinal 只在放開滑桿、輸入數字、按重設時為 true。值不必存，回傳 true 的都會由入口寫回工作卡。
// 回傳 false＝這個鍵不能即時處理，呼叫端走原來的 properties_apply；要回傳 false 就別先改畫面。
// 哪些鍵即時、哪些還要重開卡與原因：Docs/READER_LIVE_EDIT_BODY.md。
#include "OKCharacterController.h"
#include "KKPreviewActor.h"
#include "KKGameRoot.h"
#include "OKShapeSlider.h"
#include "KKPreviewLiveBody.h"
#if __has_include("KKPreviewLiveFace.h")
#include "KKPreviewLiveFace.h"
#define OK_LIVE_SKIN_FACE 1
#else
#define OK_LIVE_SKIN_FACE 0
#endif
#include "Containers/Ticker.h"
#include "Dom/JsonObject.h"
#include "HAL/IConsoleManager.h"
#include "UObject/UObjectIterator.h"

bool UOKCharacterController::LiveBodyEdit(const FString& Key,double Value,bool bFinal)
{
	// The skin's colour is on her face too, and the two meet at her neck: both follow, or she is opened again.
	const bool bSkin=Key.StartsWith(TEXT("body.skinMainColor"))||Key.StartsWith(TEXT("body.skinSubColor"));
	if(bSkin&&!OK_LIVE_SKIN_FACE)return false;	// until the live face (KKPreviewLiveFace.h) is in this tree
	// The bust's softness and weight: the page's two sliders do these, and they show the number typed here.
	for(const TCHAR* Bust:{TEXT("bustSoftness"),TEXT("bustWeight")})if(Key==FString(TEXT("body."))+Bust)
	{
		OnBodyPhysicsChanged(Bust,static_cast<float>(Value));
		ApplyPendingEditorMods();
		for(UOKShapeSlider* Slider:BoneSliders)if(Slider&&Slider->BodyParameter==Bust){const TGuardValue<bool> Syncing(bSyncingBoneControls,true);Slider->SetValue(static_cast<float>(Value));Slider->RefreshValueLabel();}
		return !bEditorModsDirty;
	}
	const int32 Moved=PreviewActor->SetLiveBody(Key,static_cast<float>(Value));
	if(Moved<0)return WakeLivePaint(Key,Value);
#if OK_LIVE_SKIN_FACE
	if(bSkin&&PreviewActor->SetLiveFace(Key,static_cast<float>(Value))<0)return false;
#endif
	// Bones: the session has the new type; the shape as it stands is posed and drawn with it this frame.
	if(Moved&4)PreviewActor->MarkShapeDirty(Selected.Face.ShapeValueFace,Selected.Body.ShapeValueBody);
	return true;
}

bool UOKCharacterController::WakeLivePaint(const FString& Key,double Value)
{
	int32 Layer=INDEX_NONE;
	for(int32 I=0;I<2;++I)if(Key==FString::Printf(TEXT("body.paintColor.%d.3"),I))Layer=I;
	if(Layer==INDEX_NONE)return false;
	if(double* Waking=LivePaintsWaking.Find(Key);Waking&&PreviewActor->LiveBodyKindsReading()){*Waking=Value;return true;}
	LivePaintsWaking.Add(Key,Value);
	// An OK card was opened from no game: the lists are the set game folder's.
	const FString Root=!OpenedGameRoot.IsEmpty()?OpenedGameRoot:UKKGameRoot::Get()?UKKGameRoot::Get()->Root:FString();
	const int32 Selection=SelectedIndex,Generation=LoadGeneration;
	bool bRefused=false;
	const bool bStarted=PreviewActor->PickLiveBody(Root,FString(),FPaths::ProjectSavedDir()/TEXT("AppearanceEditor/cache"),FString::Printf(TEXT("bodypaint%d"),Layer),TEXT("="),
		[Weak=TWeakObjectPtr<UOKCharacterController>(this),Selection,Generation,Key,&bRefused,Began=GFrameCounter](AKKPreviewActor& Actor,bool bWorn)
	{
		UOKCharacterController* G=Weak.Get();double Now=0;
		if(!G||G->PreviewActor!=&Actor||!G->LivePaintsWaking.RemoveAndCopyValue(Key,Now)||Selection!=G->SelectedIndex||Generation!=G->LoadGeneration)return;
		if(bWorn&&Actor.SetLiveBody(Key,static_cast<float>(Now))>=0)return;
		// The picture is not to be had here: the value is written already, and only an open shows what it draws.
		UE_LOG(LogTemp,Display,TEXT("OK live body: %s needs the card opened again"),*Key);
		if(Began==GFrameCounter)bRefused=true;	// still inside the call below
		else if(!G->DeferForLiveEdits([](UOKCharacterController* Then,const FString& Error){if(Error.IsEmpty())Then->ShowEditedLooks(Then->PreviewCardPath,0);}))G->ShowEditedLooks(G->PreviewCardPath,0);
	});
	return bStarted&&!bRefused;
}

bool UOKCharacterController::TryLiveOverlays(const FString& Card)
{
	// As CanLiveEdit, but the working card has moved on to Card already: what she wears is the one before it.
	if(bLooksBusy||bLooksWriting||!bModelLayout||bLoadInFlight||bAppearanceBusy||bPropertyBusy||!PendingProperties.IsEmpty()||!IsValid(PreviewActor)||!PreviewActor->Session.IsOpen()
		||Selected.DeferredPreview||PreviewOutfitIndex!=OutfitIndex||LiveOverlaysOf!=PreviewCardPath)return false;
	const int32 Selection=SelectedIndex,Generation=LoadGeneration;
	// Both read the card just written (never read already, so never answered inside the call): her skin's two and her face's two.
	const auto Done=[Weak=TWeakObjectPtr<UOKCharacterController>(this),Selection,Generation](AKKPreviewActor& Actor,bool bWorn)
	{
		UOKCharacterController* G=Weak.Get();
		if(!G||G->PreviewActor!=&Actor||Selection!=G->SelectedIndex||Generation!=G->LoadGeneration||bWorn||G->bLoadInFlight)return;
		if(!G->DeferForLiveEdits([](UOKCharacterController* Then,const FString& Error){if(Error.IsEmpty())Then->ShowEditedLooks(Then->PreviewCardPath,0);}))G->ShowEditedLooks(G->PreviewCardPath,0);
	};
	const FString Target=FString::Printf(TEXT("overlays:%d"),OutfitIndex),NoCache=TEXT("-");
	if(!PreviewActor->PickLiveBody(OpenedGameRoot,FString(),NoCache,Target,Card,Done)||!PreviewActor->PickLiveFace(OpenedGameRoot,FString(),NoCache,Target,Card,Done))return false;
	// The card differs from hers in its overlays only: its rows stand, and she is that card from here on.
	const FString Before=PreviewCardPath;
	for(FString* Of:{&PreviewCardPath,&PropertySource,&AppearanceCatalogPath,&TextureSource,&MaterialCatalogCard,&EditorUnknownPluginSectionsCard})if(*Of==Before)*Of=Card;
	return true;
}
bool UOKCharacterController::TryLiveColourCopy(const FString& Action)
{
	static const TMap<FString,TPair<const TCHAR*,const TCHAR*>> Copies={
		{TEXT("underhair_from_eyebrow"),{TEXT("face.eyebrowColor"),TEXT("body.underhairColor")}},{TEXT("underhair_from_hair"),{TEXT("hair.parts.0.baseColor"),TEXT("body.underhairColor")}},
		{TEXT("eyebrow_from_underhair"),{TEXT("body.underhairColor"),TEXT("face.eyebrowColor")}},{TEXT("eyebrow_from_hair"),{TEXT("hair.parts.0.baseColor"),TEXT("face.eyebrowColor")}},
		{TEXT("underhair_to_hair_and_eyebrow"),{TEXT("body.underhairColor"),TEXT("face.eyebrowColor")}},{TEXT("eyebrow_to_hair_and_underhair"),{TEXT("face.eyebrowColor"),TEXT("body.underhairColor")}}};
	const auto* Copy=Copies.Find(Action);
	if(!Copy||!CanLiveEdit())return false;
	// As ok-extract's `ops.rs` writes it: the colour and its opacity, where the card has them. The rows hold what she wears now.
	const auto Row=[this](const FString& Key){return EditorProperties.FindByPredicate([&Key](const auto& P){return P->GetStringField(TEXT("key"))==Key;});};
	TArray<TPair<FString,double>> Edits;
	for(int32 Channel=0;Channel<4;++Channel)
	{
		const FString From=FString::Printf(TEXT("%s.%d"),Copy->Key,Channel),To=FString::Printf(TEXT("%s.%d"),Copy->Value,Channel);
		const auto* Source=Row(From);
		if(!Row(To)){if(Channel<3)return false;continue;}
		if(!Source&&Channel<3)return false;
		double Value=Source?(*Source)->GetNumberField(TEXT("value")):1.;
		if(float Live=0;PreviewActor->LiveBodyValue(From,Live))Value=Live;
		if(const double* Unsaved=LiveUnsaved.Find(From))Value=*Unsaved;
		Edits.Emplace(To,Value);
	}
	if(Action.Contains(TEXT("_to_hair_and_")))
	{
		// And every hair she has: the colour, its start a step darker and its end a step lighter.
		const double Alpha=Edits.Num()>3?Edits[3].Value:1.;
		for(int32 Which=0;Row(FString::Printf(TEXT("hair.parts.%d.baseColor.0"),Which));++Which)
			for(const auto& [Field,By]:{TPair<const TCHAR*,double>(TEXT("baseColor"),0.),TPair<const TCHAR*,double>(TEXT("startColor"),-.2),TPair<const TCHAR*,double>(TEXT("endColor"),.1)})
			{
				double Colour[4]={Edits[0].Value,Edits[1].Value,Edits[2].Value,By==0.?Alpha:1.};
				if(By!=0.)OKLiveColourShift(Colour,By);
				for(int32 Channel=0;Channel<4;++Channel)
					if(const FString Key=FString::Printf(TEXT("hair.parts.%d.%s.%d"),Which,Field,Channel);Row(Key))Edits.Emplace(Key,Colour[Channel]);
			}
	}
	if(!TryLiveEdits(Edits,true))return false;
	for(const auto& Edit:Edits)if(const auto* To=Row(Edit.Key))(*To)->SetNumberField(TEXT("value"),Edit.Value);
	RebuildPropertyControls();	// the page shows the colour it has now
	return true;
}

bool UOKCharacterController::LiveBodyRow(const FString& Key,const TSharedPtr<FJsonValue>& Value)
{
	if(LiveRowSelection!=SelectedIndex){LiveRowStart.Reset();LiveRowSelection=SelectedIndex;}
	if((!Key.StartsWith(TEXT("body."))&&Key!=TEXT("face.doubleTooth"))||!Value.IsValid()||(Value->Type!=EJson::Number&&Value->Type!=EJson::Boolean))return false;
	const TSharedPtr<FJsonObject>* Row=EditorProperties.FindByPredicate([&Key](const auto& P){return P->GetStringField(TEXT("key"))==Key;});
	if(!Row)return false;
	const TSharedPtr<FJsonValue> Was=(*Row)->TryGetField(TEXT("value"));
	if(!TryLiveEdit(Key,Value->Type==EJson::Boolean?double(Value->AsBool()):Value->AsNumber(),true))return false;
	(*Row)->SetField(TEXT("value"),Value);	// a switch stays a switch
	if(Was.IsValid()&&!LiveRowStart.Contains(Key))LiveRowStart.Add(Key,Was);
	return true;
}

// 量測與守門用（Tools/tests/reader_live_body_smoke.lua）：
//   ok.LiveBody drag <key> <from> <to> <frames>   每一幀改一次值，最後一幀放開；先量同樣幀數的閒置幀時間
//   ok.LiveBody set <key> <value>                 改一次並放開（開關、骨架種類）
//   ok.LiveBody keep | diff                       記下身體材質的所有數值與貼圖像素；之後（重新開卡後）再讀一次比最大誤差
//   ok.LiveBody reopen                            重新開現在的工作卡
//   ok.LiveBody outfit                            換下一套服裝，和介面的「下一套」同一個函式
//   ok.LiveBody early <key> <value> [<key> <value>…]  下一個開出來的角色一能改就改（reader_live_early_smoke.lua）
static FAutoConsoleCommand LiveBodyCmd(TEXT("ok.LiveBody"),
	TEXT("ok.LiveBody drag <key> <from> <to> <frames> | set <key> <value> | keep | diff | reopen: tests of the reader's live body edits"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		static FOKLiveBodyRead Kept;
		if(Args.Num()>2&&Args[0]==TEXT("early"))
		{
			// The first frame that takes it on the next character shown.
			int32 Was=0;for(TObjectIterator<UOKCharacterController> It;It;++It)Was=FMath::Max(Was,It->LoadGeneration);
			FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Args,Was](float)
			{
				UOKCharacterController* G=nullptr;
				for(TObjectIterator<UOKCharacterController> It;It;++It)if(It->LoadGeneration>Was&&It->HasPreviewCharacter()&&!It->bLoadInFlight){G=*It;break;}
				if(!G)return true;
				for(int32 At=1;At+1<Args.Num();At+=2)if(!G->TryLiveEdit(Args[At],FCString::Atod(*Args[At+1]),true))return true;
				UE_LOG(LogTemp,Display,TEXT("OK live body early: taken with queued=%d"),G->PreviewActor->MaterialsStillQueued());
				return false;
			}));
			return;
		}
		UOKCharacterController* G=nullptr;
		for(TObjectIterator<UOKCharacterController> It;It;++It)if(It->HasPreviewCharacter()){G=*It;break;}
		if(!G||Args.IsEmpty()){UE_LOG(LogTemp,Display,TEXT("OK live body test: no character"));return;}
		if(Args[0]==TEXT("keep")){const bool bOk=G->PreviewActor->ReadLiveBody(Kept);UE_LOG(LogTemp,Display,TEXT("OK live body keep: ok=%d values=%d textures=%d"),bOk,Kept.Values.Num(),Kept.Pixels.Num());return;}
		if(Args[0]==TEXT("diff"))
		{
			FOKLiveBodyRead Now;
			if(!G->PreviewActor->ReadLiveBody(Now)||Now.Values.Num()!=Kept.Values.Num()||Now.Pixels.Num()!=Kept.Pixels.Num())
			{UE_LOG(LogTemp,Display,TEXT("OK live body diff: not comparable (values %d/%d textures %d/%d)"),Now.Values.Num(),Kept.Values.Num(),Now.Pixels.Num(),Kept.Pixels.Num());return;}
			int32 Worst=0,Pixels=0,Total=0,Moved=0,Lacking=0;float Apart=0;
			for(const auto& Of:Now.Pixels)
			{
				const TArray<FColor>* Was=Kept.Pixels.Find(Of.Key);
				if(!Was||Was->Num()!=Of.Value.Num()){++Lacking;continue;}
				int32 Here=0;
				for(int32 I=0;I<Of.Value.Num();++I)
				{
					const FColor A=Of.Value[I],B=(*Was)[I];
					const int32 D=FMath::Max(FMath::Max(FMath::Abs(A.R-B.R),FMath::Abs(A.G-B.G)),FMath::Max(FMath::Abs(A.B-B.B),FMath::Abs(A.A-B.A)));
					Worst=FMath::Max(Worst,D);Pixels+=D>0;Here+=D>0;++Total;
				}
				if(Here)UE_LOG(LogTemp,Display,TEXT("OK live body picture: %s differs in %d of %d pixels"),*Of.Key,Here,Of.Value.Num());
			}
			for(const auto& Of:Now.Values)
			{
				const FLinearColor* Was=Kept.Values.Find(Of.Key);
				if(!Was){++Lacking;UE_LOG(LogTemp,Display,TEXT("OK live body value: %s was not there, now %s"),*Of.Key,*Of.Value.ToString());continue;}
				const FLinearColor D=Of.Value-*Was;const float By=FMath::Max(FMath::Max(FMath::Abs(D.R),FMath::Abs(D.G)),FMath::Max(FMath::Abs(D.B),FMath::Abs(D.A)));
				if(By>1e-6f){++Moved;UE_LOG(LogTemp,Display,TEXT("OK live body value: %s was %s now %s"),*Of.Key,*Was->ToString(),*Of.Value.ToString());}
				Apart=FMath::Max(Apart,By);
			}
			UE_LOG(LogTemp,Display,TEXT("OK live body diff: max_error=%d pixels=%d of %d values=%d of %d value_error=%g lacking=%d"),Worst,Pixels,Total,Moved,Now.Values.Num(),Apart,Lacking);
			return;
		}
		if(Args[0]==TEXT("reopen"))
		{
			const int32 Before=G->LoadGeneration;
			G->OnLoad3D();
			FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Weak=TWeakObjectPtr<UOKCharacterController>(G),Before](float)
			{
				if(!Weak.IsValid())return false;
				if(Weak->bLoadInFlight||Weak->LoadGeneration==Before||!IsValid(Weak->PreviewActor))return true;
				UE_LOG(LogTemp,Display,TEXT("OK live body reopen: done"));
				return false;
			}),.5f);
			return;
		}
		if(Args[0]==TEXT("outfit")){G->OnOutfitNext();UE_LOG(LogTemp,Display,TEXT("OK live body outfit: now %d"),G->OutfitIndex);return;}
		if(Args[0]==TEXT("set")&&Args.Num()>2)
		{
			const bool bTaken=G->TryLiveEdit(Args[1],FCString::Atod(*Args[2]),true);
			UE_LOG(LogTemp,Display,TEXT("OK live body set: key=%s taken=%d busy=%d"),*Args[1],bTaken,G->bLoadInFlight||G->bAppearanceBusy);
			return;
		}
		if(Args[0]!=TEXT("drag")||Args.Num()<5)return;
		struct FDrag{FString Key;double From=0,To=0;int32 Frames=0,At=0,Taken=0,Busy=0;TArray<double> Idle,Moving;double Last=0;};
		const auto D=MakeShared<FDrag>();
		D->Key=Args[1];D->From=FCString::Atod(*Args[2]);D->To=FCString::Atod(*Args[3]);D->Frames=FMath::Clamp(FCString::Atoi(*Args[4]),2,600);
		G->PrepareLiveEdit(D->Key);	// as the page with this slider does when it is built
		FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([D,Weak=TWeakObjectPtr<UOKCharacterController>(G)](float)
		{
			if(!Weak.IsValid())return false;
			const double Now=FPlatformTime::Seconds(),Ms=D->Last>0?(Now-D->Last)*1000.:0;D->Last=Now;
			const int32 I=D->At++;
			if(I>0&&I<=D->Frames)D->Idle.Add(Ms);
			if(I>D->Frames+1&&I<=2*D->Frames+1)D->Moving.Add(Ms);
			if(I<=D->Frames)return true;
			const int32 Step=I-D->Frames-1;
			if(Step<D->Frames)
			{
				// As a real slider or colour wheel: the value more than once a frame, a colour (`body.skinMainColor.*`) as its
				// three channels.
				bool bTaken=true;
				for(const double Late:{.5,0.})
				{
					const double V=FMath::Lerp(D->From,D->To,FMath::Max(0.,Step-Late)/(D->Frames-1));
					TArray<TPair<FString,double>> Edits;
					if(D->Key.EndsWith(TEXT("*")))for(int32 C=0;C<3;++C)Edits.Emplace(D->Key.LeftChop(1)+FString::FromInt(C),FMath::Clamp(V-.1*C,0.,1.));
					else Edits.Emplace(D->Key,V);
					bTaken&=Weak->TryLiveEdits(Edits,Late==0.&&Step==D->Frames-1);
				}
				D->Taken+=bTaken;
				D->Busy+=Weak->bLoadInFlight||Weak->bAppearanceBusy;
				return true;
			}
			D->Idle.Sort();D->Moving.Sort();
			const auto At=[](const TArray<double>& V,double P){return V.IsEmpty()?0.:V[FMath::Min(V.Num()-1,int32(V.Num()*P))];};
			UE_LOG(LogTemp,Display,TEXT("OK live body drag: key=%s frames=%d taken=%d busy=%d idle_ms p50=%.1f p95=%.1f moving_ms p50=%.1f p95=%.1f max=%.1f"),
				*D->Key,D->Frames,D->Taken,D->Busy,At(D->Idle,.5),At(D->Idle,.95),At(D->Moving,.5),At(D->Moving,.95),At(D->Moving,1.));
			return false;
		}));
	}));
