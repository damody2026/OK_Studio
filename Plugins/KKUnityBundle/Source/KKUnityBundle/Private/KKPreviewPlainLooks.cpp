// What the Material Editor page puts on her face and body in the frame it is pressed, besides numbers and colours
// (KKPreviewLiveMaterial.cpp; Docs/READER_LIVE_EDIT.md):
//  - a reset, or a picture cleared: her looks were opened once behind the page without any of the card's Material Editor rows of
//    hers, and what each of her materials would hold then is noted here. Going back is that one value or picture put in.
//  - a renderer turned off or drawing its shadow only, its normals recalculated, posed while off screen: the components' own.
// Her looks are made again behind every edit as before and have the last word.
#include "KKPreviewLiveBody.h"
#include "KKPreviewActor.h"
#include "KKRuntimeMaterial.h"
#include "ok_extract.h"
#include "Components/PoseableMeshComponent.h"
#include "Engine/Texture2D.h"
#include "Materials/MaterialInstanceDynamic.h"

bool OKLiveBodyOff();bool OKLiveBodyHold();uint32 OKLiveFrame();void OKSendLiveShown(uint32,double,const TCHAR*);	// KKPreviewLiveBody.cpp

namespace
{
constexpr int32 GOKTurnedSet=0x4F4B524E;	// 'OKRN': normals recalculated, a morph set of its own
int32 OKPlainPartOf(const UActorComponent* C)
{
	for(const FName& Tag:C->ComponentTags)
	{
		const FString T=Tag.ToString();
		if(T.StartsWith(TEXT("KKSessionPart_")))return FCString::Atoi(*T.Mid(14));
		if(T.StartsWith(TEXT("KKMorphPart_")))return FCString::Atoi(*T.Mid(12));
	}
	return INDEX_NONE;
}
bool OKPlainMarked(const FOkSession& Session,int32 Part,const char* Name,float Value){FLinearColor V;return Session.MaterialValue(Part,Name,V)&&V.R==Value;}
}

// Every value and picture of `From`, for hers to go back to. `Not`: what a looks open does not know (her clothes', the scene's).
void AKKPreviewActor::NotePlain(UMaterialInstanceDynamic* Hers,const UMaterialInstanceDynamic* From,TFunctionRef<bool(const FName&)> Not)
{
	if(!Hers||!From)return;
	FPlainLook Look;TArray<FMaterialParameterInfo> Infos;TArray<FGuid> Ids;
	From->GetAllTextureParameterInfo(Infos,Ids);
	for(const auto& Info:Infos){UTexture* V=nullptr;if(!Not(Info.Name)&&From->GetTextureParameterValue(Info,V)&&V){Look.Pictures.Add(Info.Name,V);PlainPictures.AddUnique(V);}}
	Infos.Reset();Ids.Reset();From->GetAllVectorParameterInfo(Infos,Ids);
	for(const auto& Info:Infos){FLinearColor V;if(!Not(Info.Name)&&From->GetVectorParameterValue(Info,V))Look.Vectors.Add(Info.Name,V);}
	Infos.Reset();Ids.Reset();From->GetAllScalarParameterInfo(Infos,Ids);
	for(const auto& Info:Infos){float V=0;if(!Not(Info.Name)&&From->GetScalarParameterValue(Info,V))Look.Scalars.Add(Info.Name,V);}
	Look.Parent=Hers->Parent;
	PlainLooks.Add(Hers,MoveTemp(Look));
}

void AKKPreviewActor::NotePlainAsShown()
{
	ForPartMaterials([&](int32 Index){OkMeshView V{};return Session.PartAt(Index,V)&&V.role&&(!FCStringAnsi::Strcmp(V.role,"head")||!FCStringAnsi::Strcmp(V.role,"body"));},
		[&](UMaterialInstanceDynamic* M,int32){NotePlain(M,M,[](const FName&){return false;});});
}

void AKKPreviewActor::ForgetPlainLooks()
{
	PlainLooks.Reset();
	TSet<UTexture2D*> Were;for(UTexture* T:PlainPictures)if(auto* Own=Cast<UTexture2D>(T))Were.Add(Own);
	PlainPictures.Reset();LetGoTextures(Were);
}

int32 AKKPreviewActor::ResetLiveMaterial(const FString& Material,const FString& Property)
{
	check(IsInGameThread());
	OkSession* Raw=Session.RawForLiveBody();
	if(!Raw||OKLiveBodyOff()||PlainLooks.IsEmpty())return -1;
	int32 Found[64];const int32 Count=FMath::Min(64,ok_session_live_material_parts(Raw,TCHAR_TO_UTF8(*Material),Found,64));
	if(!Count)return -1;
	const TArrayView<const int32> Hers(Found,Count);
	const uint32 Asked=OKLiveFrame();const double AskedAt=FPlatformTime::Seconds();
	FString Full=Property.StartsWith(TEXT("_"))?Property:TEXT("_")+Property;
	int32 Axis=INDEX_NONE;	// a tiling is four numbers of one property
	if(Full.Len()>5&&Full.Mid(Full.Len()-5,4).Equals(TEXT("_ST_"),ESearchCase::IgnoreCase)&&FString(TEXT("xyzw")).FindChar(FChar::ToLower(Full[Full.Len()-1]),Axis))Full.LeftChopInline(2);
	const FName Name(*Full),Alpha(*(Full+TEXT("__A")));
	int32 Set=0,Unsure=0;
	ForPartMaterials([&](int32 Index){return Hers.Contains(Index);},[&](UMaterialInstanceDynamic* M,int32)
	{
		FLinearColor Vector;float Scalar=0;UTexture* Picture=nullptr;
		const bool bVector=M->GetVectorParameterValue(Name,Vector),bScalar=!bVector&&M->GetScalarParameterValue(Name,Scalar),bPicture=!bVector&&!bScalar&&M->GetTextureParameterValue(Name,Picture);
		if(!bVector&&!bScalar&&!bPicture)return;	// her program does not use it
		const FPlainLook* Look=PlainLooks.Find(M);
		// Another program since (a shader picked, an outline taken off): noted anew before long.
		if(!Look||Look->Parent!=M->Parent){++Unsure;return;}
		if(OKLiveBodyHold()){++Set;return;}
		if(bPicture)
		{
			const auto* To=Look->Pictures.Find(Name);
			if(!To||!To->IsValid()){++Unsure;return;}
			if(To->Get()!=Picture)M->SetTextureParameterValue(Name,To->Get());
		}
		else if(bScalar){const float* To=Look->Scalars.Find(Name);if(!To){++Unsure;return;}M->SetScalarParameterValue(Name,*To);}
		else
		{
			const FLinearColor* To=Look->Vectors.Find(Name);if(!To){++Unsure;return;}
			FLinearColor V=*To;if(Axis!=INDEX_NONE){V=Vector;V.Component(Axis)=To->Component(Axis);}
			M->SetVectorParameterValue(Name,V);
			if(const float* A=Look->Scalars.Find(Alpha);A&&(Axis==INDEX_NONE||Axis==3))M->SetScalarParameterValue(Alpha,*A);
		}
		++Set;
	});
	if(Set&&!OKLiveBodyHold())OKSendLiveShown(Asked,AskedAt,TEXT("material"));
	return Set?Set:Unsure?-1:0;
}

// The parts put away are hidden after everything else that shows or hides a part of her has had its say.
void AKKPreviewActor::KeepPutAway()
{
	if(PutAwayParts.IsEmpty()&&PutAwayComponents.IsEmpty())return;
	for(auto It=PutAwayComponents.CreateIterator();It;++It)
	{
		UPrimitiveComponent* C=It->Get();
		if(C&&PutAwayParts.Contains(OKPlainPartOf(C)))continue;
		if(C)C->SetHiddenInGame(false);
		It.RemoveCurrent();
	}
	if(PutAwayParts.IsEmpty())return;
	TInlineComponentArray<UPrimitiveComponent*> All(this);
	for(UPrimitiveComponent* C:All)if(!C->bHiddenInGame&&PutAwayParts.Contains(OKPlainPartOf(C))){C->SetHiddenInGame(true);PutAwayComponents.Add(C);}
}

void AKKPreviewActor::PutAway(int32 Part,bool bAway)
{
	if(PutAwayParts.Contains(Part)==bAway)return;
	if(bAway)PutAwayParts.Add(Part);else PutAwayParts.Remove(Part);
	KeepPutAway();
	if(!bAway){ApplyMouth();ApplyGenitalVisibility();ApplyTears();}
}

bool AKKPreviewActor::TurnNormals(int32 Part,const FOkSession* Now,int32 At)
{
	const OkSession* Raw=Session.RawForLiveBody();
	const OkSession* Other=Now?const_cast<FOkSession*>(Now)->RawForLiveBody():nullptr;
	const int32 Count=ok_session_live_normals(Raw,Part,Other,At,nullptr,0);
	if(Count<=0)return false;
	TArray<FVector3f> Moves;Moves.SetNumUninitialized(Count);
	ok_session_live_normals(Raw,Part,Other,At,&Moves[0].X,Count*3);
	TArray<uint32> Indices;TArray<FVector3f> Turns;
	for(int32 I=0;I<Count;++I)if(Moves[I].SizeSquared()>1.e-8f){Indices.Add(I);Turns.Add(Moves[I]);}
	TArray<FVector3f> Still;Still.SetNumZeroed(Indices.Num());
	if(!SetPartWrapDeltas(Part,Indices,Still,Turns,GOKTurnedSet))return false;
	if(Indices.IsEmpty())TurnedParts.Remove(Part);else TurnedParts.Add(Part);
	return true;
}

// What the card says of the renderers of her face and body: when she was opened (`Now` null), and part `At` of her looks as the
// card has them now, before they are taken over.
void AKKPreviewActor::ReadRendererModes(const FOkSession* Now,int32 Part,int32 At)
{	// (`Now` null: `Part` is the first of those just built)
	const auto Away=[](const FOkSession& S,int32 I){return OKPlainMarked(S,I,"_OKRendererEnabled",0.f)||OKPlainMarked(S,I,"_OKRendererShadowMode",3.f);};
	if(!Now)
	{
		if(Part==0){PutAwayParts.Reset();TurnedParts.Reset();BuiltTurned.Reset();}
		for(int32 I=Part;I<Session.PartCount();++I)
		{
			OkMeshView V{};if(!Session.PartAt(I,V)||!V.role||(FCStringAnsi::Strcmp(V.role,"head")&&FCStringAnsi::Strcmp(V.role,"body")))continue;
			if(Away(Session,I))PutAwayParts.Add(I);
			if(OKPlainMarked(Session,I,"_OKRendererRecalculateNormals",1.f))BuiltTurned.Add(I);
		}
		KeepPutAway();return;
	}
	PutAway(Part,Away(*Now,At));
	const bool bTurned=OKPlainMarked(*Now,At,"_OKRendererRecalculateNormals",1.f);
	if(bTurned!=(BuiltTurned.Contains(Part)!=TurnedParts.Contains(Part)))TurnNormals(Part,Now,At);
}

int32 AKKPreviewActor::SetLiveRenderer(const FString& Renderer,int32 Mode,int32 Value)
{
	check(IsInGameThread());
	const OkSession* Raw=Session.RawForLiveBody();
	if(!Raw||OKLiveBodyOff())return -1;
	int32 Found[64];const int32 Count=FMath::Min(64,ok_session_live_renderer_parts(Raw,TCHAR_TO_UTF8(*Renderer),Found,64));
	const uint32 Asked=OKLiveFrame();const double AskedAt=FPlatformTime::Seconds();
	int32 Set=0,Unsure=0;
	for(int32 K=0;K<Count;++K)
	{
		const int32 Part=Found[K];
		if(OKLiveBodyHold()){++Set;continue;}
		// Off, or its shadow only: two rows of the card that put the same thing away. The other one is asked as she stands.
		if(Mode==0){PutAway(Part,Value==0||OKPlainMarked(Session,Part,"_OKRendererShadowMode",3.f));++Set;}
		else if(Mode==1){PutAway(Part,Value==3||OKPlainMarked(Session,Part,"_OKRendererEnabled",0.f));++Set;}
		else if(Mode==3)
		{
			if((Value==1)==BuiltTurned.Contains(Part)){SetPartWrapDeltas(Part,{},{},{},GOKTurnedSet);TurnedParts.Remove(Part);++Set;}	// as her mesh was made
			else if(Value==1&&TurnNormals(Part,nullptr,0))++Set;
			else ++Unsure;	// made with them: what they were is in her looks only
		}
		else if(Mode==4)
		{
			TInlineComponentArray<UPoseableMeshComponent*> All(this);
			for(UPoseableMeshComponent* C:All)if(OKPlainPartOf(C)==Part)C->VisibilityBasedAnimTickOption=Value==0?EVisibilityBasedAnimTickOption::OnlyTickPoseWhenRendered:EVisibilityBasedAnimTickOption::AlwaysTickPoseAndRefreshBones;
			++Set;
		}
	}
	if(Set&&!OKLiveBodyHold())OKSendLiveShown(Asked,AskedAt,TEXT("renderer"));
	return Set?Set:Unsure?-1:0;
}
