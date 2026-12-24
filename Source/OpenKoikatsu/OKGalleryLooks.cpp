// 讀卡器：改了臉或身體的種類、位置預設、開關之後，不重新載入模型（使用者 2026-12-23：「臉跟身體的所有設定都不應該重新
// 載入模型才對」）。卡片已經寫好；這裡在背景只把她的頭和身體再做一次（ok-extract looks.rs，和開卡同一段程式），和畫面上
// 的她逐部件比，只換不一樣的貼圖與數值。模型、骨架、動作、視線、相機都不動，沒有讀條。真的換了網格的設定（頭型）或
// 換不了的，才走原來的載入。說明見 Docs/READER_LIVE_EDIT.md。
#include "OKCharacterController.h"
#include "OKAppearanceCardJob.h"
#include "OKReaderUi.h"
#include "KKPreviewActor.h"
#include "KKCardWorkspace.h"
#include "Async/Async.h"
#include "Dom/JsonObject.h"
#include "Framework/Application/SlateApplication.h"
#include "HAL/FileManager.h"
#include "HAL/IConsoleManager.h"
#include "HAL/PlatformTime.h"
#include "Misc/Paths.h"
#include "UObject/UObjectIterator.h"

void OKBackgroundWorkerPriority();
static TAutoConsoleVariable<int32> CVarLooks(TEXT("ok.Looks"),1,TEXT("0: a kind, preset or switch of her face or body loads the model again (what the smoke test must notice)"));

namespace
{
// Her changed parts, ready to be put on; one at a time, the newest edit's.
struct FLooks
{
	TWeakObjectPtr<AKKPreviewActor> Actor;
	int32 Serial=0,Load=0;
	TSharedPtr<FOkSession,ESPMode::ThreadSafe> Now;
	TArray<int32> Indices;
	bool bStaged=false,bHead=false,bMore=false,bMaterials=false;	// bMore: her other looks follow (a material copied on her body)
	double Begin=0,OpenMs=0,TextureMs=0,StageMs=0,StageMost=0;
};
TMap<TWeakObjectPtr<UOKCharacterController>,TSharedPtr<FLooks,ESPMode::ThreadSafe>> GLooks;
// Two readings of the Material Editor page that differ in nothing but the values of its fields (whose controls show them already).
bool SameButValues(const TSharedPtr<FJsonValue>& A,const TSharedPtr<FJsonValue>& B)
{
	if(!A||!B||A->Type!=B->Type)return false;
	if(A->Type==EJson::Array)
	{
		const auto &X=A->AsArray(),&Y=B->AsArray();
		if(X.Num()!=Y.Num())return false;
		for(int32 I=0;I<X.Num();++I)if(!SameButValues(X[I],Y[I]))return false;
		return true;
	}
	if(A->Type==EJson::Object)
	{
		const auto &X=A->AsObject()->Values,&Y=B->AsObject()->Values;
		if(X.Num()!=Y.Num())return false;
		for(const auto& One:X)
		{
			const auto* Other=Y.Find(One.Key);
			if(!Other||(One.Key!=TEXT("value")&&One.Key!=TEXT("saved")&&!SameButValues(One.Value,*Other)))return false;
		}
		return true;
	}
	return FJsonValue::CompareEqual(*A,*B);
}
}

bool UOKCharacterController::IsLooksEdit(const TSharedRef<FJsonObject>& Request,int32& Scope)
{
	Scope=0;
	const FString Action=Request->GetStringField(TEXT("action"));
	int32 Known=0,Body=0,Hair=0;
	const TArray<TSharedPtr<FJsonValue>>* List=nullptr;
	// Material Editor's rows of the character itself (ObjectType 4): her body and head, never a garment, hair or an accessory.
	const auto Hers=[](const TSharedPtr<FJsonObject>& Row){double Object=0;return Row&&Row->TryGetNumberField(TEXT("object"),Object)&&int32(Object)==4;};
	if(Action==TEXT("material_ui_apply"))
	{
		if(Request->TryGetArrayField(TEXT("changes"),List))for(const auto& Value:*List){if(!Hers(Value->AsObject()))return false;++Known;}
		return Known>0;
	}
	if(Action==TEXT("textures_apply"))
	{
		if(Request->TryGetArrayField(TEXT("changes"),List))for(const auto& Value:*List){if(!Hers(Value->AsObject()))return false;++Known;}
		return Known>0;
	}
	if(Action!=TEXT("properties_apply"))return false;
	if(Request->TryGetArrayField(TEXT("edits"),List))for(const auto& Value:*List)
	{
		const auto Edit=Value->AsObject();FString Key;
		if(Edit&&Edit->TryGetStringField(TEXT("key"),Key)&&Key.StartsWith(TEXT("plugins.MaterialEditor."))&&Hers(Edit)){++Known;++Body;continue;}
		if(!Edit||!Edit->TryGetStringField(TEXT("key"),Key)||(!Key.StartsWith(TEXT("face."))&&!Key.StartsWith(TEXT("body."))&&!Key.StartsWith(TEXT("makeup."))))return false;	// makeup.: her outfit's own, on her face
		++Known;Body+=Key.StartsWith(TEXT("body."));
	}
	if(Request->TryGetArrayField(TEXT("ops"),List))for(const auto& Value:*List)
	{
		const auto Op=Value->AsObject();FString Name;
		if(!Op||!Op->TryGetStringField(TEXT("op"),Name)||(Name!=TEXT("eye_copy")&&!Name.StartsWith(TEXT("eyebrow_"))&&!Name.StartsWith(TEXT("underhair_"))))return false;
		// The colour of her brows or underhair taken from, or given to, her hair (ops.rs).
		Hair+=Name.Contains(TEXT("_to_hair"));Body+=Name.Contains(TEXT("underhair"));
		++Known;
	}
	Scope=Hair?2:Known>0&&Body==0?1:0;
	return Known>0;
}

// Shader keywords nothing of her is drawn by. The skin, eye and lash programs of the game and of xukmi's Vanilla Plus are one
// compiled program each, whatever these say (Docs/READER_LIVE_EDIT.md lists what was looked at): the card keeps them, the picture
// does not follow. The ones below are read by the open.
bool OKKeywordsUnseen(const TArray<TSharedPtr<FJsonValue>>& Changes)
{
	static const TSet<FString> Seen={TEXT("OUTLINE_ON"),TEXT("ALPHABLEND_ON"),TEXT("ALPHAPREMULTIPLY_ON"),TEXT("ALPHATEST_ON"),TEXT("EMISSION"),TEXT("NORMALMAP"),TEXT("METALLICGLOSSMAP"),TEXT("DETAIL_MULX2"),TEXT("OLDHAIR_ON"),TEXT("REVERSECOLOR01_ON")};
	for(const auto& Value:Changes)
	{
		const auto Edit=Value->AsObject();FString Kind,Property;
		if(!Edit||!Edit->TryGetStringField(TEXT("kind"),Kind)||Kind!=TEXT("keyword")||!Edit->TryGetStringField(TEXT("property"),Property))return false;
		Property=Property.ToUpper();while(Property.RemoveFromStart(TEXT("_"))){}
		if(Seen.Contains(Property)||Property.StartsWith(TEXT("COLORMASKUSE")))return false;
	}
	return Changes.Num()>0;
}

void UOKCharacterController::ShowEditedLooks(const FString& Before,int32 Scope,bool bMaterials,bool bUnseen)
{
	check(IsInGameThread());
	const bool bHers=Entries.IsValidIndex(SelectedIndex)&&IsValid(PreviewActor)&&PreviewActor->Session.IsOpen()&&PreviewActor->IsSessionLoadComplete()
		&&PreviewCardPath==Before&&PreviewOutfitIndex==OutfitIndex&&!bLoadInFlight&&!PreviewActor->IsWardrobeStaging()&&CVarLooks.GetValueOnGameThread()!=0;
	const bool bAgain=bHers||(bLooksBusy&&PreviewCardPath==Before);	// another pick while the last one is still being made
	if(!bAgain||!IsValid(PreviewActor))
	{
		UE_LOG(LogTemp,Display,TEXT("OK looks: she is loaded instead (shown from %s, edited %s, outfit %d of %d, loading %d, actor %d)"),*PreviewCardPath,*Before,PreviewOutfitIndex,OutfitIndex,bLoadInFlight,IsValid(PreviewActor)?PreviewActor->IsSessionLoadComplete():-1);
		OnLoad3D();return;
	}
	const FString Output=Entries[SelectedIndex].Path;
	// The same character in the same clothes: every list read for the card before is still this card's.
	for(FString* Of:{&PreviewCardPath,&PropertySource,&AppearanceCatalogPath,&TextureSource,&MaterialCatalogCard,&EyeOverlayCard,
		&EditorUnknownPluginSectionsCard})if(*Of==Before)*Of=Output;
	PreviewResourceSignature.Empty();
	if(bUnseen)
	{
		// She is as she was. (Looks still being made are of the card before, which differs in nothing drawn: they come as they would.)
		MaterialWriting.RemoveAll([](const FMaterialWriting& One){return One.Serial==INDEX_NONE;});
		UE_LOG(LogTemp,Display,TEXT("OK looks shown: parts=0 total=0 ms, a keyword nothing is drawn by: in the card only"));
		if(bMaterials)ReadMaterialCatalogAgain();
		return;
	}
	ResetClothingPreviews();	// the outfits warmed ahead have her old face
	PreviewActor->CancelLooks();
	if(!bMaterials)ForgetPlainLooks(false);
	const auto Looks=MakeShared<FLooks,ESPMode::ThreadSafe>();
	Looks->bMaterials=bMaterials;
	Looks->Actor=PreviewActor;Looks->Serial=++LooksSerial;Looks->Load=LoadGeneration;Looks->Begin=FPlatformTime::Seconds();
	if(bMaterials)for(auto& One:MaterialWriting)One.Serial=Looks->Serial;	// (one card is written at a time)
	GLooks.Add(this,nullptr);
	// A pick still being made is in this card too.
	LooksScope=!bLooksBusy||LooksScope==Scope?Scope:FMath::Max(LooksScope,Scope)==2?2:0;
	bLooksBusy=true;
	LooksReplay.Append(LiveUnsaved);
	const FString Card=bIndependentCards?UKKCardWorkspace::LoadableSourcePath(Output):Output,Root=bIndependentCards?FString():OpenedGameRoot;
	TArray<uint8> Clothes;Clothes.Append(LoadedClothesStates,9);
	const int32 Outfit=OutfitIndex;
	Async(EAsyncExecution::Thread,[Weak=TWeakObjectPtr<UOKCharacterController>(this),Looks,Card,Root,Outfit,Clothes,Asked=LooksScope]()
	{
		OKBackgroundWorkerPriority();
		FOkSession::InitBindings();
		Looks->Now=MakeShared<FOkSession,ESPMode::ThreadSafe>();
		FString Error;const bool bOpen=Looks->Now->OpenLooks(Root,Card,Outfit,Error,Clothes.GetData(),Asked);
		Looks->OpenMs=(FPlatformTime::Seconds()-Looks->Begin)*1000.;
		AsyncTask(ENamedThreads::GameThread,[Weak,Looks,bOpen,Error]()
		{
			auto* G=Weak.Get();
			if(!G||Looks->Serial!=G->LooksSerial)return;
			AKKPreviewActor* Her=Looks->Actor.Get();
			if(Looks->Load!=G->LoadGeneration||!Her||Her!=G->PreviewActor||!Her->Session.IsOpen()){G->bLooksBusy=false;G->LooksReplay.Reset();return;}
			FString Why=Error,WhyHead;
			const bool bChanges=bOpen&&Her->Session.LookChanges(*Looks->Now,G->LooksScope,Looks->Indices,Why);
			// Another mesh or another program: another head, which can be put on her as she stands.
			Looks->bHead=bOpen&&!bChanges&&Her->Session.HeadFits(*Looks->Now,G->LooksScope==1,WhyHead,&Looks->bMore);
			if(Looks->bHead)UE_LOG(LogTemp,Display,TEXT("OK looks: her head is put on (%s)"),*Why);
			if(!bChanges&&!Looks->bHead)
			{
				if(!WhyHead.IsEmpty())Why+=TEXT("; ")+WhyHead;
				UE_LOG(LogTemp,Display,TEXT("OK looks: she is loaded instead (%s)"),*Why);
				G->bLooksBusy=false;G->LooksReplay.Reset();G->OnLoad3D();return;
			}
			// Their textures are decoded off the game thread, as an open's are.
			Async(EAsyncExecution::Thread,[Weak,Looks]()
			{
				OKBackgroundWorkerPriority();
				const double At=FPlatformTime::Seconds();
				FString Kept;if(Looks->bHead&&!Looks->Now->HeadKeep(Kept))UE_LOG(LogTemp,Warning,TEXT("OK looks: %s"),*Kept);
				if(Looks->Indices.Num()||Looks->bHead)AKKPreviewActor::PrecacheSessionTextures(*Looks->Now,true,true);
				Looks->TextureMs=(FPlatformTime::Seconds()-At)*1000.;
				AsyncTask(ENamedThreads::GameThread,[Weak,Looks](){auto* G=Weak.Get();if(G&&Looks->Serial==G->LooksSerial)GLooks.Add(G,Looks);});
			});
		});
	});
	ReadPropertyRowsAgain();
	if(bMaterials)ReadMaterialCatalogAgain();
}

void UOKCharacterController::TickLooks()
{
	const auto* Found=GLooks.Find(this);
	if(!bLooksBusy||!Found||!Found->IsValid())return;
	const TSharedPtr<FLooks,ESPMode::ThreadSafe> Looks=*Found;
	AKKPreviewActor* Her=Looks->Actor.Get();
	if(Looks->Load!=LoadGeneration||!Her||Her!=PreviewActor){GLooks.Remove(this);bLooksBusy=false;LooksReplay.Reset();return;}
	FString Error;int32 Step=1;
	const double At=FPlatformTime::Seconds();
	if(!Looks->bHead&&Looks->Indices.IsEmpty())Her->Session.TakeLooks(*Looks->Now,Looks->Indices);	// a kind that looks like the one before
	else if(!Looks->bStaged)
	{
		Looks->bStaged=true;
		Step=(Looks->bHead?Her->BeginHead(Looks->Now,Error):Her->BeginLooks(Looks->Now,Looks->Indices,Error))?0:-1;
	}
	else Step=Her->ContinueLooks(Error,.004);
	const double Ms=(FPlatformTime::Seconds()-At)*1000.;Looks->StageMs+=Ms;Looks->StageMost=FMath::Max(Looks->StageMost,Ms);
	if(Step==0)return;
	GLooks.Remove(this);bLooksBusy=false;
	const TMap<FString,double> Replay=MoveTemp(LooksReplay);LooksReplay.Reset();
	if(Step<0)
	{
		UE_LOG(LogTemp,Warning,TEXT("OK looks: she is loaded instead (%s)"),*Error);
		OnLoad3D();return;
	}
	if(!Looks->bHead&&Looks->Indices.IsEmpty())Her->ForgetLiveFace();
	MaterialWriting.RemoveAll([&](const FMaterialWriting& One){return One.Load!=LoadGeneration||(One.Serial!=INDEX_NONE&&One.Serial<=Looks->Serial);});
	ShowMaterialEditsAgain();
	// Numbers the same edit can hold that are not looks: her shape and how her body moves.
	Her->Session.ApplyBodyPhysics(Selected.Body.BustSoftness,Selected.Body.BustWeight);
	if(Selected.Face.ShapeValueFace!=Her->Session.ShapeFace()||Selected.Body.ShapeValueBody!=Her->Session.ShapeBody())Her->ApplyShapes(Selected.Face.ShapeValueFace,Selected.Body.ShapeValueBody);
	TArray<TPair<FString,float>> Hair;
	for(const auto& Edit:Replay)
		if(Edit.Key.StartsWith(TEXT("hair.")))Hair.Emplace(Edit.Key,static_cast<float>(Edit.Value));
		else if(Edit.Key.StartsWith(TEXT("body.")))Her->SetLiveBody(Edit.Key,Edit.Value);
		else Her->SetLiveFace(Edit.Key,Edit.Value);
	if(Hair.Num())Her->SetLiveHair(Hair);
	UE_LOG(LogTemp,Display,TEXT("OK looks shown: parts=%d open=%.0f textures=%.0f staged=%.1f most=%.1f total=%.0f ms replayed=%d"),Looks->Indices.Num(),
		Looks->OpenMs,Looks->TextureMs,Looks->StageMs,Looks->StageMost,(FPlatformTime::Seconds()-Looks->Begin)*1000.,Replay.Num());
	// (The page's own reading goes with the looks it was started for: the next ones read it again.)
	if(Looks->bMore)ShowEditedLooks(PreviewCardPath,LooksScope,Looks->bMaterials);
}

void UOKCharacterController::ReadMaterialCatalogAgain()
{
	if(!EditorMaterialCatalog||bMaterialCatalogBusy||!Entries.IsValidIndex(SelectedIndex)||MaterialCatalogCard!=Entries[SelectedIndex].Path||MaterialCatalogOutfit!=OutfitIndex)return;
	auto Request=MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("action"),TEXT("material_ui"));Request->SetStringField(TEXT("card"),MaterialCatalogCard);Request->SetNumberField(TEXT("outfit"),OutfitIndex);
	RunAppearanceRequest(Request,[Serial=LooksSerial,Load=LoadGeneration](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error)
	{
		if(Serial!=G->LooksSerial||Load!=G->LoadGeneration)return;
		if(Data){G->MaterialCatalogRead=Data;G->MaterialCatalogReadLoad=Load;return;}	// TickMaterialEdits
		G->MaterialCatalogCard.Reset();++G->TextureGeneration;
	},nullptr,true);
}

static TAutoConsoleVariable<int32> CVarLiveMaterial(TEXT("ok.LiveMaterial"),1,TEXT("1: numbers and colours of her material page are put on her at once; 0: when her looks are made again (tests)"));
void UOKCharacterController::NoteMaterialBase(const FString& Material,const TSharedPtr<FJsonObject>& Field)
{
	if(MaterialBaseLoad!=LoadGeneration){MaterialBase.Reset();MaterialBaseLoad=LoadGeneration;}
	// (Not told by its value: a row can say just what its "original" is.)
	const auto Now=Field->TryGetField(TEXT("value"));bool bSaved=true;
	bPlainWanted=true;
	if(Now&&Field->TryGetBoolField(TEXT("saved"),bSaved)&&!bSaved)MaterialBase.Add(Material+TEXT("/")+Field->GetStringField(TEXT("property")),Now);
}

bool UOKCharacterController::ShowMaterialEdit(const TSharedPtr<FJsonObject>& Edit)
{
	FString Kind,Material,Property;double Object=0;
	if(!Edit||!CVarLiveMaterial.GetValueOnGameThread()||!IsValid(PreviewActor)||!PreviewActor->IsSessionLoadComplete()||!Edit->TryGetStringField(TEXT("kind"),Kind)
		||!Edit->TryGetStringField(TEXT("property"),Property)||!Edit->TryGetNumberField(TEXT("object"),Object)||Object!=4)return false;
	const bool bReset=Edit->HasField(TEXT("reset"));
	if(Kind==TEXT("renderer")||Kind==TEXT("renderer_state"))
	{
		const auto To=Edit->TryGetField(bReset?TEXT("original"):TEXT("value"));double Mode=0;Edit->TryGetNumberField(TEXT("renderer_property"),Mode);
		const int32 Value=!To?1:To->Type==EJson::Boolean?int32(To->AsBool()):FMath::RoundToInt(To->AsNumber());	// (one that is only listed as off has no original: on)
		return PreviewActor->SetLiveRenderer(Property,FMath::RoundToInt(Mode),Value)>=0;
	}
	if(!Edit->TryGetStringField(TEXT("material"),Material))return false;
	if(Kind==TEXT("texture"))
	{
		if(FString File;!bReset&&Edit->TryGetStringField(TEXT("png"),File))return PreviewActor->SetLivePicture(Material,Property,File);	// (what it cannot show is read behind her)
		if(!bReset&&!Edit->HasField(TEXT("clear")))return false;
		PreviewActor->ForgetLivePicture(Material,Property);
		return PreviewActor->ResetLiveMaterial(Material,Property)>=0;
	}
	if(bReset&&(Kind==TEXT("float")||Kind==TEXT("color"))&&PreviewActor->ResetLiveMaterial(Material,Property)>=0)return true;
	const auto Value=!Edit->HasField(TEXT("reset"))?Edit->TryGetField(TEXT("value")):MaterialBaseLoad==LoadGeneration?MaterialBase.FindRef(Material+TEXT("/")+Property):nullptr;
	if(!Value)return false;	// (a reset to what only an open knows)
	if(Kind==TEXT("float")&&Value->Type==EJson::Number)return PreviewActor->SetLiveMaterial(Material,Property,FLinearColor(Value->AsNumber(),0,0,0),false)>=0;
	if(Kind!=TEXT("color")||Value->Type!=EJson::Array||Value->AsArray().Num()!=4)return false;
	const auto& C=Value->AsArray();
	return PreviewActor->SetLiveMaterial(Material,Property,FLinearColor(C[0]->AsNumber(),C[1]->AsNumber(),C[2]->AsNumber(),C[3]->AsNumber()),true)>=0;
}

void UOKCharacterController::DragMaterialEdit(const TSharedPtr<FJsonObject>& Edit){MaterialDragging=Edit;ShowMaterialEdit(Edit);}

void UOKCharacterController::ShowMaterialEditsAgain()
{
	for(const auto& One:MaterialWriting)if(One.Load==LoadGeneration)ShowMaterialEdit(One.Edit);
	for(const auto& Edit:MaterialEdits)ShowMaterialEdit(Edit);
	if(MaterialDragging)ShowMaterialEdit(MaterialDragging);
}

FString UOKCharacterController::ApplyMaterialEdit(const TSharedPtr<FJsonObject>& Edit)
{
	if(!Edit)return FString();
	MaterialDragging.Reset();
	ShowMaterialEdit(Edit);
	// Only a value put into its own control is on the page already.
	const FString Kind=Edit->GetStringField(TEXT("kind"));
	if(Kind==TEXT("shader")||Kind==TEXT("rename")||Kind==TEXT("copy"))ForgetPlainLooks(true);
	bMaterialPageOld|=Edit->HasField(TEXT("reset"))||(Kind!=TEXT("float")&&Kind!=TEXT("color")&&Kind!=TEXT("queue")&&Kind!=TEXT("keyword")&&Kind!=TEXT("renderer_state"));
	if(MaterialEdits.IsEmpty()&&!bPropertyBusy&&!bAppearanceBusy&&!bLoadInFlight&&!bAnimationPreparing)
		return WriteMaterialEdits({Edit});
	if(MaterialEditsOf!=SelectedIndex||MaterialEditsOutfit!=OutfitIndex)MaterialEdits.Reset();
	MaterialEditsOf=SelectedIndex;MaterialEditsOutfit=OutfitIndex;
	const auto Same=[&Edit](const TSharedPtr<FJsonObject>& Other)
	{
		for(const TCHAR* Key:{TEXT("kind"),TEXT("material"),TEXT("property")}){FString A,B;Edit->TryGetStringField(Key,A);Other->TryGetStringField(Key,B);if(A!=B)return false;}
		for(const TCHAR* Key:{TEXT("object"),TEXT("coordinate"),TEXT("slot"),TEXT("renderer_property")}){double A=0,B=0;Edit->TryGetNumberField(Key,A);Other->TryGetNumberField(Key,B);if(A!=B)return false;}
		return true;
	};
	MaterialEdits.RemoveAll(Same);
	MaterialEdits.Add(Edit);
	return FString();
}

void UOKCharacterController::ForgetPlainLooks(bool bWanted)
{
	bPlainWanted=bWanted;
	if(IsValid(PreviewActor)&&(PreviewActor->HasPlainLooks()||PreviewActor->IsNotingPlain())){if(PreviewActor->IsNotingPlain())PreviewActor->CancelLooks();PreviewActor->ForgetPlainLooks();}
}

void UOKCharacterController::TickPlainLooks()
{
	if(!bPlainWanted||!IsValid(PreviewActor))return;
	const double Now=FPlatformTime::Seconds();
	if(PreviewActor->IsNotingPlain())
	{
		FString Error;
		if(PreviewActor->ContinueLooks(Error,.003)<0){PlainRefused=LoadGeneration;UE_LOG(LogTemp,Display,TEXT("OK plain looks: none (%s)"),*Error);}
		return;
	}
	// A skin colour moved, a kind picked: what she goes back to is other than was noted.
	if(HasLiveUnsaved()||bLiveSaving){if(PreviewActor->HasPlainLooks())ForgetPlainLooks(true);PlainAt=Now+.5;return;}
	if(PreviewActor->HasPlainLooks()||bPlainReading||PlainRefused==LoadGeneration)return;
	if(bLooksBusy||bLooksWriting||!MaterialEdits.IsEmpty()||MaterialDragging||bPropertyBusy||bAppearanceBusy||bTextureBusy||bLoadInFlight||bAnimationPreparing||bMaterialCatalogBusy
		||!PreviewActor->IsSessionLoadComplete()||PreviewActor->IsWardrobeStaging()||!Entries.IsValidIndex(SelectedIndex)||PreviewOutfitIndex!=OutfitIndex||!CVarLiveMaterial.GetValueOnGameThread()){PlainAt=Now+.3;return;}
	if(Now<PlainAt)return;
	bPlainReading=true;
	const FString Card=Entries[SelectedIndex].Path,Plain=AppearanceWorkFolder(Card)/(FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".plain.png"));
	auto Request=MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("action"),TEXT("material_ui_plain"));Request->SetStringField(TEXT("card"),Card);Request->SetStringField(TEXT("output"),Plain);Request->SetNumberField(TEXT("outfit"),OutfitIndex);
	RunAppearanceRequest(Request,[Plain,Serial=LooksSerial,Load=LoadGeneration,Begin=Now](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString& Error)
	{
		// An edit made meanwhile is on her: noted as she is shown, it would be taken for what she goes back to. Once more, later.
		const auto Still=[Serial,Load](UOKCharacterController* C){return Serial==C->LooksSerial&&Load==C->LoadGeneration&&C->bPlainWanted&&IsValid(C->PreviewActor)&&!C->bLooksBusy&&!C->bLooksWriting&&C->MaterialEdits.IsEmpty()
			&&!C->MaterialDragging&&!C->HasLiveUnsaved()&&!C->bLiveSaving&&!C->bLoadInFlight&&C->PreviewActor->Session.IsOpen()&&!C->PreviewActor->IsWardrobeStaging();};
		if(!Data){G->bPlainReading=false;G->PlainRefused=Load;UE_LOG(LogTemp,Display,TEXT("OK plain looks: none (%s)"),*Error);return;}
		if(Data->HasField(TEXT("nothing"))||!Still(G))
		{
			G->bPlainReading=false;
			if(Data->HasField(TEXT("nothing"))){if(Still(G)){G->PreviewActor->NotePlainAsShown();UE_LOG(LogTemp,Display,TEXT("OK plain looks: ready, the card has none of its own"));}}
			else IFileManager::Get().Delete(*Plain,false,true,true);
			return;
		}
		const FString Root=G->bIndependentCards?FString():G->OpenedGameRoot;TArray<uint8> Clothes;Clothes.Append(G->LoadedClothesStates,9);
		Async(EAsyncExecution::Thread,[Weak=TWeakObjectPtr<UOKCharacterController>(G),Plain,Root,Outfit=G->OutfitIndex,Clothes,Still,Load,Begin]()
		{
			OKBackgroundWorkerPriority();FOkSession::InitBindings();
			const auto Made=MakeShared<FOkSession,ESPMode::ThreadSafe>();
			FString Error;const bool bOpen=Made->OpenLooks(Root,Plain,Outfit,Error,Clothes.GetData(),0);
			IFileManager::Get().Delete(*Plain,false,true,true);
			AsyncTask(ENamedThreads::GameThread,[Weak,Made,bOpen,Error,Still,Load,Begin]()
			{
				auto* G=Weak.Get();if(!G)return;
				if(!Still(G)){G->bPlainReading=false;return;}
				FString Why=Error;TArray<int32> Indices;
				if(!bOpen||!G->PreviewActor->Session.LookChanges(*Made,0,Indices,Why))
				{
					G->bPlainReading=false;
					if(bOpen&&Why.IsEmpty()){G->PreviewActor->NotePlainAsShown();UE_LOG(LogTemp,Display,TEXT("OK plain looks: ready, nothing of hers differs"));return;}
					G->PlainRefused=Load;UE_LOG(LogTemp,Display,TEXT("OK plain looks: none (%s)"),*Why);return;
				}
				Async(EAsyncExecution::Thread,[Weak,Made,Indices,Still,Load,Begin]()
				{
					OKBackgroundWorkerPriority();
					if(Indices.Num())AKKPreviewActor::PrecacheSessionTextures(*Made,true,true);
					AsyncTask(ENamedThreads::GameThread,[Weak,Made,Indices,Still,Load,Begin]()
					{
						auto* G=Weak.Get();if(!G)return;
						G->bPlainReading=false;
						if(!Still(G))return;
						FString Error;
						if(Indices.IsEmpty()){G->PreviewActor->NotePlainAsShown();UE_LOG(LogTemp,Display,TEXT("OK plain looks: ready, nothing of hers differs"));}
						else if(!G->PreviewActor->BeginPlainLooks(Made,Indices,Error)){G->PlainRefused=Load;UE_LOG(LogTemp,Display,TEXT("OK plain looks: none (%s)"),*Error);}
						UE_LOG(LogTemp,Display,TEXT("OK plain looks: made in %.0f ms"),(FPlatformTime::Seconds()-Begin)*1000.);
					});
				});
			});
		});
	},nullptr,true);
}

// Tests (Tools/tests/reader_looks_smoke.lua --only resets): the page's own way without looking for its controls.
//   ok.MaterialEdit list                                              her rows, the card's own ones marked
//   ok.MaterialEdit <kind>|<material>|<property>|<mode>|<value>       value: a number, r,g,b,a, a PNG, or reset
//   ... |<object>|<slot>                                              what she wears: clothes 1, accessories 2, hair 3
//   ok.MaterialEdit worn                                              the colours of what she wears
//   ok.MaterialEdit look|<property>                                   the value every material that is drawn has of it
static FAutoConsoleCommand MaterialEditCmd(TEXT("ok.MaterialEdit"),TEXT("list, or <kind>|<material>|<property>|<renderer mode>|<value or reset>: one setting of the Material Editor page of her face and body (tests)"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
{
	UOKCharacterController* G=nullptr;
	for(TObjectIterator<UOKCharacterController> It;It;++It)if(It->HasPreviewCharacter()){G=*It;break;}
	if(!G||Args.IsEmpty()){UE_LOG(LogTemp,Display,TEXT("OK material edit: no character"));return;}
	G->LoadMaterialCatalog();
	const TArray<TSharedPtr<FJsonValue>>* Materials=nullptr;
	if(!G->EditorMaterialCatalog||!G->EditorMaterialCatalog->TryGetArrayField(TEXT("materials"),Materials)){UE_LOG(LogTemp,Display,TEXT("OK material edit: being read"));return;}
	TArray<FString> Want;FString::Join(Args,TEXT(" ")).ParseIntoArray(Want,TEXT("|"),false);
	if(Want.Num()==2&&Want[0]==TEXT("look")){UE_LOG(LogTemp,Display,TEXT("OK material look: %d of %s"),G->PreviewActor->LogMaterialLook(Want[1]),*Want[1]);return;}
	const bool bWorn=Args[0]==TEXT("worn");const int32 Of=Want.Num()==7?FCString::Atoi(*Want[5]):4,Slot=Want.Num()==7?FCString::Atoi(*Want[6]):INDEX_NONE;
	int32 Rows=0;
	for(const auto& Value:*Materials)
	{
		const auto Material=Value->AsObject();
		if(!Material||Material->GetBoolField(TEXT("shared")))continue;
		if(bWorn?Material->GetIntegerField(TEXT("object"))==4:(Material->GetIntegerField(TEXT("object"))!=Of||(Slot!=INDEX_NONE&&Material->GetIntegerField(TEXT("slot"))!=Slot)))continue;
		const FString Name=Material->GetStringField(TEXT("name"));
		for(const auto& Item:Material->GetArrayField(TEXT("fields")))
		{
			const auto Field=Item->AsObject();const FString Kind=Field->GetStringField(TEXT("kind")),Property=Field->GetStringField(TEXT("property"));
			int32 Mode=0;Field->TryGetNumberField(TEXT("renderer_property"),Mode);bool bSaved=false;Field->TryGetBoolField(TEXT("saved"),bSaved);
			if(bWorn)
			{
				if(Kind==TEXT("color")){++Rows;UE_LOG(LogTemp,Display,TEXT("OK material worn: %d|%d|%s|%s"),Material->GetIntegerField(TEXT("object")),Material->GetIntegerField(TEXT("slot")),*Name,*Property);}
				continue;
			}
			if(Args[0]==TEXT("list"))
			{
				if(Kind==TEXT("float")||Kind==TEXT("color"))G->NoteMaterialBase(Name,Field);
				if(bSaved||Kind.StartsWith(TEXT("renderer"))){++Rows;UE_LOG(LogTemp,Display,TEXT("OK material row: %s|%s|%s|%d saved=%d"),*Kind,*Name,*Property,Mode,bSaved);}
				continue;
			}
			if((Want.Num()!=5&&Want.Num()!=7)||Kind!=Want[0]||Name!=Want[1]||Property!=Want[2]||Mode!=FCString::Atoi(*Want[3]))continue;
			auto Edit=MakeShared<FJsonObject>(*Field);Edit->SetStringField(TEXT("material"),Name);
			for(const TCHAR* Key:{TEXT("object"),TEXT("coordinate"),TEXT("slot")})Edit->SetNumberField(Key,Material->GetNumberField(Key));
			if(Want[4]==TEXT("reset")){Edit->SetBoolField(TEXT("reset"),true);if(Kind==TEXT("texture"))Edit->SetBoolField(TEXT("clear"),true);}
			else if(Kind==TEXT("texture"))Edit->SetStringField(TEXT("png"),Want[4]);
			else if(Kind==TEXT("renderer")||Kind==TEXT("keyword"))Edit->SetBoolField(TEXT("value"),Want[4]==TEXT("1"));
			else if(Kind==TEXT("color")){TArray<FString> C;Want[4].ParseIntoArray(C,TEXT(","));TArray<TSharedPtr<FJsonValue>> All;for(const FString& One:C)All.Add(MakeShared<FJsonValueNumber>(FCString::Atod(*One)));Edit->SetArrayField(TEXT("value"),All);}
			else Edit->SetNumberField(TEXT("value"),FCString::Atod(*Want[4]));
			const FString Error=G->ApplyMaterialEdit(Edit);
			UE_LOG(LogTemp,Display,TEXT("OK material edit: sent %s"),*Error);
			return;
		}
	}
	UE_LOG(LogTemp,Display,TEXT("OK material edit: %s"),bWorn||Args[0]==TEXT("list")?*FString::Printf(TEXT("%d rows"),Rows):TEXT("no such row"));
}));

FString UOKCharacterController::LooksState() const
{
	if(!IsMakingLooks())return TEXT("0");
	return FString::Printf(TEXT("1 (writing %d, making %d, waiting %d, last tick %.1f s ago)"),bLooksWriting,bLooksBusy,MaterialEdits.Num(),FPlatformTime::Seconds()-LooksTicked);
}

FString UOKCharacterController::WriteMaterialEdits(const TArray<TSharedPtr<FJsonObject>>& Edits)
{
	TArray<TSharedPtr<FJsonValue>> Changes;
	for(const auto& Edit:Edits){Changes.Add(MakeShared<FJsonValueObject>(Edit));MaterialWriting.Add({Edit,INDEX_NONE,LoadGeneration});}
	const FString Error=ApplyCardAction(TEXT("material_ui_apply"),{},{{TEXT("changes"),MakeShared<FJsonValueArray>(Changes)},{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!bIndependentCards)}});
	if(!Error.IsEmpty())MaterialWriting.RemoveAll([&](const FMaterialWriting& One){return Edits.Contains(One.Edit);});
	return Error;
}

void UOKCharacterController::TickMaterialEdits()
{
	// The page is built again with what was read: never under a slider being dragged.
	if(MaterialCatalogRead&&(MaterialCatalogReadLoad!=LoadGeneration||!MaterialEdits.IsEmpty()))MaterialCatalogRead.Reset();	// the next one says it
	if(MaterialCatalogRead&&(!FSlateApplication::IsInitialized()||FSlateApplication::Get().GetPressedMouseButtons().IsEmpty()))
	{
		const bool bSame=!bMaterialPageOld&&EditorMaterialCatalog&&SameButValues(MakeShared<FJsonValueObject>(EditorMaterialCatalog),MakeShared<FJsonValueObject>(MaterialCatalogRead));
		EditorMaterialCatalog=MoveTemp(MaterialCatalogRead);MaterialCatalogRead.Reset();bMaterialPageOld=false;
		if(!bSame)++TextureGeneration;	// building it takes most of a second
	}
	if(MaterialEdits.IsEmpty())return;
	if(MaterialEditsOf!=SelectedIndex||MaterialEditsOutfit!=OutfitIndex){MaterialEdits.Reset();return;}
	if(bPropertyBusy||bAppearanceBusy||bLoadInFlight||bAnimationPreparing)return;
	// What gathered while the last card was written goes into one card: hers together, a garment's (a load) by itself.
	const auto Hers=[](const TSharedPtr<FJsonObject>& Edit){double Object=0;return Edit->TryGetNumberField(TEXT("object"),Object)&&int32(Object)==4;};
	int32 Count=1;if(Hers(MaterialEdits[0]))while(Count<MaterialEdits.Num()&&Hers(MaterialEdits[Count]))++Count;
	const TArray<TSharedPtr<FJsonObject>> Now(MaterialEdits.GetData(),Count);MaterialEdits.RemoveAt(0,Count);
	const FString Error=WriteMaterialEdits(Now);
	if(!Error.IsEmpty())ScreenNote(72,6.f,FColor::Orange,Error);
}

void UOKCharacterController::ReadPropertyRowsAgain()
{
	if(EditorProperties.IsEmpty()||!Entries.IsValidIndex(SelectedIndex)||PropertySource!=Entries[SelectedIndex].Path||PropertyOutfit!=OutfitIndex||!PendingProperties.IsEmpty())return;
	const FString Folder=AppearanceWorkFolder(Entries[SelectedIndex].Path),Input=Folder/(FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".properties.png"));
	auto Job=MakeShared<FOKAppearanceCardJob,ESPMode::ThreadSafe>(Selected);
	auto Request=MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("action"),TEXT("properties"));Request->SetStringField(TEXT("card"),Input);Request->SetNumberField(TEXT("outfit"),OutfitIndex);
	const FString& Ui=OKReaderUi::Active().Name;
	Request->SetBoolField(TEXT("maker_defaults"),Ui==TEXT("kk")||Ui==TEXT("kks"));
	const int32 Serial=LooksSerial,Load=LoadGeneration;
	RunAppearanceRequest(Request,[Serial,Load,Input](UOKCharacterController* G,TSharedPtr<FJsonObject> Data,const FString&)
	{
		IFileManager::Get().Delete(*Input,false,true,true);
		if(Serial!=G->LooksSerial||Load!=G->LoadGeneration||!Data||!G->PendingProperties.IsEmpty()||G->bPropertyBusy)return;
		const TArray<TSharedPtr<FJsonValue>>* Rows=nullptr;
		if(!Data->TryGetArrayField(TEXT("properties"),Rows)||Rows->IsEmpty())return;
		TMap<FString,TSharedPtr<FJsonObject>> Was;
		for(const auto& Row:G->EditorProperties)Was.Add(Row->GetStringField(TEXT("key")),Row);
		TArray<TSharedPtr<FJsonObject>> Next;int32 Moved=0;
		for(const auto& Value:*Rows)
		{
			const auto Row=Value->AsObject();if(!Row)continue;
			const FString Key=Row->GetStringField(TEXT("key"));
			const TSharedPtr<FJsonObject> Old=Was.FindRef(Key);
			// Moved since the card was read: the row says what is on screen.
			const double* Live=G->LiveUnsaved.Find(Key);if(!Live)Live=G->LiveSaving.Find(Key);
			if(Live)Row->SetNumberField(TEXT("value"),*Live);
			if(Old)if(const auto Loaded=Old->Values.FindRef(TEXT("live_loaded")))Row->SetField(TEXT("live_loaded"),Loaded);
			const auto A=Old?Old->Values.FindRef(TEXT("value")):nullptr,B=Row->Values.FindRef(TEXT("value"));
			Moved+=!A||!B||!FJsonValue::CompareEqual(*A,*B);
			Next.Add(Row);
		}
		Moved+=Next.Num()!=G->EditorProperties.Num();
		G->EditorProperties=MoveTemp(Next);
		UE_LOG(LogTemp,Display,TEXT("OK looks: property rows read again, %d changed"),Moved);
		if(Moved&&!G->bLiveSaving&&G->LiveUnsaved.IsEmpty())G->RebuildPropertyControls();	// the pages are built again only when a row says something else
	},Job,true);
}
