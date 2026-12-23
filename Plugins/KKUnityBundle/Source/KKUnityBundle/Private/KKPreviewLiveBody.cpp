// The body on screen follows the body page's sliders without the card opened again (Docs/READER_LIVE_EDIT_BODY.md). The
// body texture is composited again by ok-extract (live_body.rs) from what the open composited it from, on a worker, and
// its pixels go into a texture of this actor's own that stands in for the opened one in every material drawing it. Values
// of the draw material and the bone type are written the same frame.
#include "KKPreviewLiveBody.h"
#include "KKPreviewActor.h"
#include "KKTextureRuntime.h"
#include "KKRuntimeMaterial.h"
#include "ok_extract.h"
#include "Async/Async.h"
#include "Misc/ScopeExit.h"
#include "Tasks/Task.h"
#include "Components/MeshComponent.h"
#include "Engine/Texture2D.h"
#include "Misc/CoreDelegates.h"
#include "HAL/IConsoleManager.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "RHICommandList.h"
#include "RenderingThread.h"
#include "SceneView.h"
#include "SceneViewExtension.h"
#include "TextureResource.h"
#include "UObject/StrongObjectPtr.h"

namespace
{
// Test only: a live edit is taken and never drawn, so every check of "the change shows within two frames" must fail.
TAutoConsoleVariable<int32> CVarLiveBodyHold(TEXT("ok.LiveBody.Hold"),0,TEXT("Tests only: 1 takes live body edits without drawing them."));
TAutoConsoleVariable<int32> CVarLiveBodyOff(TEXT("ok.LiveBody.Off"),0,TEXT("Tests only: 1 refuses live body edits, so each opens her again as it did before there were any."));

// Which edit the scene is drawn with, on the render thread: written by the edit's own command, read when a view family
// starts to render, so "shown" is a scene that was really drawn after the new pixels or values arrived.
struct FShownBody { uint32 Serial=0,Asked=0;double AskedAt=0;const TCHAR* What=TEXT(""); };
FShownBody GBodySent,GBodyReported;
// Whole frames of the game thread, counted at their end: GFrameNumber moves in the middle of one (when the viewport draws),
// so a value set by the page and one set after the draw would count differently.
uint32 GBodyFrames=0,GBodyDrawnFrame=0;
class FLiveBodyView final : public FSceneViewExtensionBase
{
public:
	FLiveBodyView(const FAutoRegister& Register):FSceneViewExtensionBase(Register){}
	virtual void SetupViewFamily(FSceneViewFamily&) override {}
	virtual void SetupView(FSceneViewFamily&,FSceneView&) override {}
	virtual void BeginRenderViewFamily(FSceneViewFamily&) override {ENQUEUE_RENDER_COMMAND(OKLiveBodyFrame)([Frame=GBodyFrames](FRHICommandListImmediate&){GBodyDrawnFrame=Frame;});}
	virtual void PreRenderViewFamily_RenderThread(FRDGBuilder&,FSceneViewFamily&) override
	{
		if(GBodyReported.Serial==GBodySent.Serial)return;
		GBodyReported=GBodySent;
		UE_LOG(LogTemp,Display,TEXT("OK live body shown: edit=%u what=%s asked_frame=%u shown_frame=%u frames=%d ms=%.1f"),GBodySent.Serial,GBodySent.What,GBodySent.Asked,
			GBodyDrawnFrame,int32(GBodyDrawnFrame-GBodySent.Asked),(FPlatformTime::Seconds()-GBodySent.AskedAt)*1000.);
	}
};
TSharedPtr<FLiveBodyView,ESPMode::ThreadSafe> GLiveBodyView;

float LinearOf(float V){return V<=.04045f?V/12.92f:FMath::Pow((V+.055f)/1.055f,2.4f);}
const FName BodyMainNames[]={TEXT("_MainTex"),TEXT("KKAppearanceMain")};
// The pictures a picked kind brings (ok_live_body_over), by bit 3 + their place of what ok_live_body_pick answers.
const FName BodyOverNames[]={TEXT("_overtex1"),TEXT("_overtex2"),TEXT("_NormalMapDetail"),TEXT("_DetailMask")};
constexpr double StoreDelay=1.;	// after the last edit: the session's own copy of the texture is a PNG (~0.2 s of a worker)
}

struct FOKLiveBodyHandle
{
	void* Raw=nullptr;
	explicit FOKLiveBodyHandle(void* In):Raw(In){}
	~FOKLiveBodyHandle(){ok_live_body_free(Raw);}
};
struct FOKLiveBodyDraw
{
	TArray<FOKEncodedMip> Mips;TArray<uint8> Png;
	bool bOk=false,bCovered=false;double DrawMs=0,MipMs=0;std::atomic<bool> bDone{false};	// covered: Material Editor's texture is drawn
	FEventRef Done{EEventMode::ManualReset};
};
// A kind the person picked, being read, and the pictures it brings, being decoded.
struct FOKLiveBodyKind
{
	FString Target;TFunction<void(AKKPreviewActor&,bool)> Done;
	void* Kind=nullptr;FString Error;uint32 Asked=0;double AskedAt=0,ReadMs=0;
	std::atomic<bool> bRead{false};
	~FOKLiveBodyKind(){ok_live_body_kind_free(Kind);}
};
struct FOKLiveBodyOvers
{
	struct FOne{int32 Part=0,At=0;bool bNone=false,bOk=false;FKKRuntimePreparedTexture Texture;};
	TArray<FOne> Each;uint32 Asked=0;double AskedAt=0;std::atomic<bool> bDone{false};
};
struct FOKLiveBodyTexture
{
	TWeakObjectPtr<UTexture> Opened;			// what the open gave the part
	TStrongObjectPtr<UTexture2D> Shown;			// ours, once drawn
	TSharedPtr<FOKLiveBodyDraw,ESPMode::ThreadSafe> Drawing,Encoding;
	bool bDirty=false,bWarm=false,bStore=false;
	uint32 Asked=0,DrawnAsked=0;double AskedAt=0,DrawnAskedAt=0;
};
struct FOKLiveBody
{
	TSharedPtr<FOKLiveBodyHandle,ESPMode::ThreadSafe> Handle;
	OkSession* Of=nullptr;
	TArray<TPair<int32,int32>> Parts;			// session part, its texture (-1: none that follows)
	TArray<FOKLiveBodyTexture> Textures;
	TArray<TSharedPtr<FOKLiveBodyKind,ESPMode::ThreadSafe>> Kinds;
	TSharedPtr<FOKLiveBodyOvers,ESPMode::ThreadSafe> Overs;
	TMap<TPair<int32,int32>,TStrongObjectPtr<UTexture2D>> Worn;	// (session part, picture)
	int32 OversDirty=0;uint32 OversAsked=0;double OversAskedAt=0;	// the bits picked since the last decoding started
	bool bFailed=false,bStoreValues=false;
	uint32 Serial=0;double StoreAt=0;
	FDelegateHandle FrameEnd;
	~FOKLiveBody(){FCoreDelegates::OnEndFrame.Remove(FrameEnd);}
	TSet<int32> Copies;	// her garments drawn with the body's own material, as of the last look (ForLiveBodyMaterials)
	int32 PartAt(int32 Index) const {return Copies.Contains(Index)?0:Parts.IndexOfByPredicate([Index](const auto& P){return P.Key==Index;});}
};

void OKKeepLiveBodies(bool bKeep){ok_live_body_keep(bKeep?1:0);}

void OKSendLiveShown(uint32 Asked,double AskedAt,const TCHAR* What);
static void SendShown(FOKLiveBody& Live,uint32 Asked,double AskedAt,const TCHAR* What)
{
	++Live.Serial;OKSendLiveShown(Asked,AskedAt,What);
}
void OKSendLiveShown(uint32 Asked,double AskedAt,const TCHAR* What)
{
	static uint32 Edits=0;	// over every character: the next one's first edit must not be numbered as the last one's
	FShownBody Shown;Shown.Serial=++Edits;Shown.Asked=Asked;Shown.AskedAt=AskedAt;Shown.What=What;
	ENQUEUE_RENDER_COMMAND(OKLiveBodyShown)([Shown](FRHICommandListImmediate&){GBodySent=Shown;});
}

static void WatchLiveFrames()
{
	if(GLiveBodyView)return;
	GLiveBodyView=FSceneViewExtensions::NewExtension<FLiveBodyView>();
	FCoreDelegates::OnEndFrame.AddLambda([](){++GBodyFrames;});
}
// For her hair (KKPreviewLiveHair.cpp): the same switches, the same report of the frame an edit is seen in.
bool OKLiveBodyOff(){return CVarLiveBodyOff.GetValueOnGameThread()!=0;}
bool OKLiveBodyHold(){return CVarLiveBodyHold.GetValueOnGameThread()!=0;}
uint32 OKLiveFrame(){WatchLiveFrames();return GBodyFrames;}

static TSharedPtr<FOKLiveBodyDraw,ESPMode::ThreadSafe> StartBodyDraw(const TSharedPtr<FOKLiveBodyHandle,ESPMode::ThreadSafe>& Handle,int32 Texture,bool bPng)
{
	auto Draw=MakeShared<FOKLiveBodyDraw,ESPMode::ThreadSafe>();
	Async(EAsyncExecution::ThreadPool,[Handle,Draw,Texture,bPng]()
	{
		struct FTaken{TArray<uint8> Bytes;int32 Width=0,Height=0;} Taken;
		const double Begin=FPlatformTime::Seconds();
		const int32 State=ok_live_body_draw(Handle->Raw,Texture,bPng?1:0,[](void* User,const uint8_t* Bytes,int64_t Length,int32_t Width,int32_t Height)
		{
			auto& Out=*static_cast<FTaken*>(User);Out.Bytes.Append(Bytes,Length);Out.Width=Width;Out.Height=Height;
		},&Taken);
		const double Drawn=FPlatformTime::Seconds();
		Draw->DrawMs=(Drawn-Begin)*1000.;
		Draw->bCovered=State==-2;
		if(State==0&&bPng){Draw->Png=MoveTemp(Taken.Bytes);Draw->bOk=Draw->Png.Num()>0;}
		else if(State==0){Draw->Mips=OKBuildEncodedMipChain(Taken.Bytes,Taken.Width,Taken.Height,true);Draw->bOk=Draw->Mips.Num()>0;}
		Draw->MipMs=(FPlatformTime::Seconds()-Drawn)*1000.;
		Draw->bDone.store(true,std::memory_order_release);
		Draw->Done->Trigger();
	});
	return Draw;
}

void AKKPreviewActor::ForLiveBodyMaterials(TFunctionRef<void(UMaterialInstanceDynamic*,int32)> Visit,bool bHead)
{
	LiveBody->Copies.Reset();
	if(LiveBody->Of==Session.RawForLiveBody())for(int32 I=0,Index;(Index=ok_session_live_body_copy(LiveBody->Of,I))>=0;++I)LiveBody->Copies.Add(Index);
	TMap<int32,bool> Head;
	auto Wanted=[&](int32 Index)
	{
		if(LiveBody->PartAt(Index)!=INDEX_NONE)return true;
		if(!bHead)return false;
		if(char Name[32];true){float V[4];if(ok_session_live_hair_value(LiveBody->Of,Index,0,Name,V))return true;}	// (bHead: the tests' reading, all of her that edits reach)
		if(void* Texture=ok_session_live_hair_texture(LiveBody->Of,Index)){ok_live_hair_free(Texture);return true;}
		if(const bool* Known=Head.Find(Index))return *Known;
		OkMeshView View{};bool bIs=false;
		if(Session.PartAt(Index,View)&&View.name)for(const char* Name:{"cf_O_face","cf_O_eyeline_kage","cf_O_eyeline","cf_O_mayuge"})bIs|=FCStringAnsi::Stricmp(View.name,Name)==0;
		return Head.Add(Index,bIs);
	};
	ForPartMaterials([&](int32 Index){return Wanted(Index);},Visit);
}

void AKKPreviewActor::ForPartMaterials(TFunctionRef<bool(int32)> Wanted,TFunctionRef<void(UMaterialInstanceDynamic*,int32)> Visit)
{
	TSet<UMaterialInstanceDynamic*> Seen;
	auto One=[&](UMaterialInterface* Material,int32 Index)
	{
		auto* M=Cast<UMaterialInstanceDynamic>(Material);
		if(M&&Index!=INDEX_NONE&&Wanted(Index)&&!Seen.Contains(M)){Seen.Add(M);Visit(M,Index);}
	};
	for(const auto* List:{&CookedRoleMaterials,&CookedRoleOutlines})for(int32 I=0;I<List->Num();++I)One((*List)[I].Get(),I);
	for(const FKKLoadedPart& Part:Parts)One(Part.SurfaceMat.Get(),Part.SessionIndex);
	TInlineComponentArray<UMeshComponent*> Meshes(this);
	TMap<const UActorComponent*,int32> Of;
	for(UMeshComponent* Mesh:Meshes)
	{
		int32 Index=INDEX_NONE;
		for(const FName& Tag:Mesh->ComponentTags)
		{
			const FString Name=Tag.ToString();
			if(Name.StartsWith(TEXT("KKSessionPart_"))){Index=FCString::Atoi(*Name.Mid(14));break;}
			if(Name.StartsWith(TEXT("KKMorphPart_"))){Index=FCString::Atoi(*Name.Mid(12));break;}
		}
		// Hair drawn as a plain mesh has no tag: whose it is stands in the list of parts.
		if(Index==INDEX_NONE)for(const FKKLoadedPart& Part:Parts)if(Part.Comp==Mesh){Index=Part.SessionIndex;break;}
		Of.Add(Mesh,Index);
		for(int32 Slot=0;Slot<Mesh->GetNumMaterials();++Slot)One(Mesh->GetMaterial(Slot),Index);
	}
	// A slot still showing its progressive stand-in: the final material it will swap to.
	for(const FKKPreviewMaterialSlot& Slot:PendingPreviewMaterials)
	{
		const int32* Index=Of.Find(Slot.Component);
		One(Slot.FinalMaterial,Index?*Index:INDEX_NONE);
	}
}

void AKKPreviewActor::ForgetOtherLiveBody()
{
	if(!LiveBody||!LiveBody->Handle)return;
	const FOKLiveBodyHandle Now(ok_session_live_body(Session.RawForLiveBody()));
	if(Now.Raw!=LiveBody->Handle->Raw)LiveBody.Reset();
}

bool AKKPreviewActor::PrepareLiveBody()
{
	check(IsInGameThread());
	if(CVarLiveBodyOff.GetValueOnGameThread()!=0)return false;
	OkSession* Raw=Session.RawForLiveBody();
	if(LiveBody&&LiveBody->Of==Raw)return !LiveBody->bFailed;
	LiveBody.Reset();
	if(!Raw)return false;
	LiveBody=MakeShared<FOKLiveBody>();LiveBody->Of=Raw;LiveBody->bFailed=true;
	void* Handle=ok_session_live_body(Raw);
	if(!Handle)return false;
	LiveBody->Handle=MakeShared<FOKLiveBodyHandle,ESPMode::ThreadSafe>(Handle);
	int32 Texture=-1;
	for(int32 I=0,Index;(Index=ok_live_body_part(Handle,I,&Texture))>=0;++I)LiveBody->Parts.Emplace(Index,Texture);
	LiveBody->Textures.SetNum(ok_live_body_textures(Handle));
	bool bMaterial=false;
	ForLiveBodyMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		bMaterial=true;
		const int32 Of=LiveBody->Parts[LiveBody->PartAt(Index)].Value;
		if(!LiveBody->Textures.IsValidIndex(Of)||LiveBody->Textures[Of].Opened.IsValid())return;
		UTexture* Main=nullptr;
		for(const FName& Name:BodyMainNames)if(M->GetTextureParameterValue(FMaterialParameterInfo(Name),Main)&&Cast<UTexture2D>(Main)){LiveBody->Textures[Of].Opened=Main;break;}
	});
	const int32 Lacking=LiveBody->Textures.IndexOfByPredicate([](const auto& T){return !T.Opened.IsValid();});
	if(!bMaterial||Lacking!=INDEX_NONE)
	{
		UE_LOG(LogTemp,Display,TEXT("OK live body: none, her body's material takes no new values (material=%d texture without a material=%d)"),bMaterial,Lacking);
		LiveBody.Reset();	// asked again later: a load may still be putting her materials on
		return false;
	}
	LiveBody->bFailed=false;
	WatchLiveFrames();
	LiveBody->FrameEnd=FCoreDelegates::OnEndFrame.AddWeakLambda(this,[this](){if(LiveBody)StartLiveBody();});
	// Drawn once as it is: the inputs are decoded and our texture is in the materials before the first drag.
	for(int32 I=0;I<LiveBody->Textures.Num();++I){LiveBody->Textures[I].bWarm=true;LiveBody->Textures[I].Drawing=StartBodyDraw(LiveBody->Handle,I,false);}
	return true;
}

int32 AKKPreviewActor::SetLiveBody(const FString& Key,float Value)
{
	if(!PrepareLiveBody())return -1;
	FOKLiveBody& Live=*LiveBody;
	const int32 Moved=ok_live_body_set(Live.Handle->Raw,TCHAR_TO_UTF8(*Key),Value);
	if(Moved<=0||CVarLiveBodyHold.GetValueOnGameThread()!=0)return Moved;
	Live.StoreAt=FPlatformTime::Seconds()+StoreDelay;
	if(Moved&1)
	{
		for(auto& T:Live.Textures){if(!T.bDirty){T.Asked=GBodyFrames;T.AskedAt=FPlatformTime::Seconds();}T.bDirty=T.bStore=true;}
	}
	if(Moved&2)
	{
		ShowLiveBodyValues();
		Live.bStoreValues=true;
		SendShown(Live,GBodyFrames,FPlatformTime::Seconds(),TEXT("values"));
	}
	if(Moved&4)
	{
		// The session works her shape out again now; the pose pass of this frame draws it (the caller marks the shape dirty).
		ok_session_live_type_bone(Live.Of,Live.Handle->Raw);
		SendShown(Live,GBodyFrames,FPlatformTime::Seconds(),TEXT("bones"));
	}
	return Moved;
}

void AKKPreviewActor::ShowLiveBodyValues()
{
	FOKLiveBody& Live=*LiveBody;
	ForLiveBodyMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		char Name[32]={};float V[4]={};
		for(int32 I=0,Kind;(Kind=ok_live_body_material(Live.Handle->Raw,Live.PartAt(Index),I,Name,V))!=-1;++I)
		{
			if(Kind<0)continue;
			const FName Parameter(UTF8_TO_TCHAR(Name)),Alpha(*(FString(UTF8_TO_TCHAR(Name))+TEXT("__A")));
			// As the shared materials are bound: a colour property is authored sRGB, its alpha is not; float4 uniforms
			// carry their alpha in <name>__A as well (KKRuntimeSharedMaterial.cpp).
			float Scalar=0;FLinearColor Now;
			if(M->GetVectorParameterValue(FMaterialParameterInfo(Parameter),Now))
				M->SetVectorParameterValue(Parameter,Kind==1?FLinearColor(LinearOf(V[0]),LinearOf(V[1]),LinearOf(V[2]),V[3]):FLinearColor(V[0],Now.G,Now.B,Now.A));
			else if(M->GetScalarParameterValue(FMaterialParameterInfo(Parameter),Scalar))M->SetScalarParameterValue(Parameter,V[0]);
			if(Kind==1&&M->GetScalarParameterValue(FMaterialParameterInfo(Alpha),Scalar))M->SetScalarParameterValue(Alpha,V[3]);
		}
	});
}

std::atomic<int32>& OKKindsClicked();	// KKPreviewLiveFace.cpp
TSharedPtr<void,ESPMode::ThreadSafe> AKKPreviewActor::LiveBodyHandle() const{return TSharedPtr<void,ESPMode::ThreadSafe>(LiveBody->Handle->Raw,[Held=LiveBody->Handle](void*){});}
bool AKKPreviewActor::PickLiveBody(const FString& Root,const FString& Opened,const FString& Cache,const FString& Target,const FString& Item,TFunction<void(AKKPreviewActor&,bool)> Done)
{
	if(!PrepareLiveBody())return false;
	FOKLiveBody& Live=*LiveBody;
	const uint32 Asked=GBodyFrames;const double AskedAt=FPlatformTime::Seconds();
	// Another click on the same target: only the last one counts, however long the earlier one takes to read.
	for(auto& Earlier:Live.Kinds)if(Earlier->Target==Target)Earlier->Done=nullptr;
	if(void* Kind=ok_live_body_kind_read(Live.Handle->Raw,TCHAR_TO_UTF8(*Root),TCHAR_TO_UTF8(*Opened),TCHAR_TO_UTF8(*Cache),TCHAR_TO_UTF8(*Target),TCHAR_TO_UTF8(*Item),0,nullptr,0))
	{
		const bool bWorn=WearLiveBodyKind(Kind,Asked,AskedAt);
		ok_live_body_kind_free(Kind);
		Done(*this,bWorn);
		return true;
	}
	auto Read=MakeShared<FOKLiveBodyKind,ESPMode::ThreadSafe>();
	Read->Target=Target;Read->Done=MoveTemp(Done);Read->Asked=Asked;Read->AskedAt=AskedAt;
	Live.Kinds.Add(Read);
	UE::Tasks::Launch(TEXT("OKLiveBodyKind"),[Read,Handle=Live.Handle,Root,Opened,Cache,Target,Item]()
	{
		++OKKindsClicked();ON_SCOPE_EXIT{--OKKindsClicked();};
		char Error[512]={};
		Read->Kind=ok_live_body_kind_read(Handle->Raw,TCHAR_TO_UTF8(*Root),TCHAR_TO_UTF8(*Opened),TCHAR_TO_UTF8(*Cache),TCHAR_TO_UTF8(*Target),TCHAR_TO_UTF8(*Item),1,Error,sizeof(Error));
		Read->Error=UTF8_TO_TCHAR(Error);Read->ReadMs=(FPlatformTime::Seconds()-Read->AskedAt)*1000.;
		Read->bRead.store(true,std::memory_order_release);
	},UE::Tasks::ETaskPriority::High);
	return true;
}

bool AKKPreviewActor::LiveBodyKindsReading() const{return LiveBody&&LiveBody->Kinds.ContainsByPredicate([](const auto& K){return bool(K->Done);});}
bool AKKPreviewActor::LiveBodyValue(const FString& Key,float& Value) const
{
	return LiveBody&&LiveBody->Handle&&ok_live_body_value(LiveBody->Handle->Raw,TCHAR_TO_UTF8(*Key),&Value)!=0;
}

void AKKPreviewActor::TakeLiveBodyKinds()
{
	const TSharedPtr<FOKLiveBody> Keep=LiveBody;	// a Done may open another card
	for(int32 I=0;I<Keep->Kinds.Num();)
	{
		const auto Read=Keep->Kinds[I];
		if(!Read->bRead.load(std::memory_order_acquire)){++I;continue;}
		Keep->Kinds.RemoveAt(I);
		if(!Read->Done)continue;
		// Counted from here: what is asked of the drawing is the frames after the kind is read (`read` says how long that took).
		const bool bWorn=Read->Kind&&WearLiveBodyKind(Read->Kind,GBodyFrames,FPlatformTime::Seconds());
		UE_LOG(LogTemp,Display,TEXT("OK live body kind: target=%s read %.1f ms worn=%d %s"),*Read->Target,Read->ReadMs,bWorn,*Read->Error);
		const auto Done=MoveTemp(Read->Done);
		Done(*this,bWorn);
		if(LiveBody!=Keep)return;
	}
}

bool AKKPreviewActor::WearLiveBodyKind(void* Kind,uint32 AskedFrame,double AskedAt)
{
	FOKLiveBody& Live=*LiveBody;
	const int32 Moved=ok_live_body_pick(Live.Handle->Raw,Kind);
	if(Moved<0)return false;
	const int32 Overs=(Moved>>3)&15;
	for(int32 At=0;At<UE_ARRAY_COUNT(BodyOverNames);++At)if(Overs&(1<<At))
	{
		// Some material of her body has to take the picture as a parameter.
		bool bAny=false;
		ForLiveBodyMaterials([&](UMaterialInstanceDynamic* M,int32){UTexture* Now=nullptr;bAny|=M->GetTextureParameterValue(FMaterialParameterInfo(BodyOverNames[At]),Now);});
		if(!bAny){UE_LOG(LogTemp,Display,TEXT("OK live body: her material takes no %s"),*BodyOverNames[At].ToString());return false;}
	}
	if(!Moved||CVarLiveBodyHold.GetValueOnGameThread()!=0)return true;
	Live.StoreAt=FPlatformTime::Seconds()+StoreDelay;Live.bStoreValues=true;
	if(Moved&1)for(auto& T:Live.Textures){if(!T.bDirty){T.Asked=AskedFrame;T.AskedAt=AskedAt;}T.bDirty=T.bStore=true;}
	if(Moved&2)ShowLiveBodyValues();
	if(Overs)
	{
		if(!Live.OversDirty){Live.OversAsked=AskedFrame;Live.OversAskedAt=AskedAt;}
		Live.OversDirty|=Overs;
	}
	return true;
}

void AKKPreviewActor::StartLiveBodyOvers()
{
	FOKLiveBody& Live=*LiveBody;
	auto Overs=MakeShared<FOKLiveBodyOvers,ESPMode::ThreadSafe>();
	Overs->Asked=Live.OversAsked;Overs->AskedAt=Live.OversAskedAt;
	for(int32 Part=0;Part<Live.Parts.Num();++Part)for(int32 At=0;At<UE_ARRAY_COUNT(BodyOverNames);++At)
		if(Live.OversDirty&(1<<At)){auto& One=Overs->Each.AddDefaulted_GetRef();One.Part=Part;One.At=At;}
	Live.OversDirty=0;Live.Overs=Overs;
	UE::Tasks::Launch(TEXT("OKLiveBodyOvers"),[Handle=Live.Handle,Overs]()
	{
		for(auto& One:Overs->Each)
		{
			TArray<uint8> Png;int32 S[5]={};FString Error;
			const int32 Has=ok_live_body_over(Handle->Raw,One.Part,One.At,S,[](void* User,const uint8_t* Bytes,int64_t Length,int32_t,int32_t){static_cast<TArray<uint8>*>(User)->Append(Bytes,Length);},&Png);
			if(Has<0){One.Part=INDEX_NONE;One.bOk=true;continue;}	// not a picture of this part
			FKKRuntimeTextureSettings Settings;Settings.Filter=S[0];Settings.WrapU=S[1];Settings.WrapV=S[2];Settings.SRGB=S[3]!=0;Settings.EncodedMips=S[4]==1;
			One.bNone=Has==0;One.bOk=One.bNone||OKPrepareRuntimeTexture(Png,Settings,One.Texture,Error);
		}
		Overs->bDone.store(true,std::memory_order_release);
	},UE::Tasks::ETaskPriority::High);
}

bool AKKPreviewActor::ShowLiveBodyOvers(FOKLiveBodyOvers& Overs)
{
	FOKLiveBody& Live=*LiveBody;
	for(auto& One:Overs.Each)
	{
		if(!One.bOk)return false;
		if(One.Part==INDEX_NONE)continue;
		// As an open binds it: the texture from the shared cache, or without one the material's own default.
		FString Error;UTexture2D* Texture=One.bNone?nullptr:OKCreateRuntimePreparedTexture(One.Texture,Error);
		if(!Texture&&!One.bNone)return false;
		const int32 Index=Live.Parts[One.Part].Key;
		Live.Worn.FindOrAdd({Index,One.At}).Reset(Texture);
		const FMaterialParameterInfo Name(BodyOverNames[One.At]);
		ForLiveBodyMaterials([&](UMaterialInstanceDynamic* M,int32 Of)
		{
			UTexture* Now=nullptr;UTexture* To=Texture;
			if(Live.PartAt(Of)!=One.Part||!M->GetTextureParameterValue(Name,Now))return;
			if(!To&&(!M->Parent||!M->Parent->GetTextureParameterValue(Name,To)))return;
			M->SetTextureParameterValue(Name.Name,To);
		});
	}
	SendShown(Live,Overs.Asked,Overs.AskedAt,TEXT("kind"));
	return true;
}

bool AKKPreviewActor::LiveBodyFailed() const{return LiveBody&&LiveBody->Handle&&LiveBody->bFailed&&LiveBody->Serial>0;}

void AKKPreviewActor::TickLiveBody()
{
	if(!LiveBody||LiveBody->bFailed)return;
	FOKLiveBody& Live=*LiveBody;
	if(Live.Of!=Session.RawForLiveBody()){LiveBody.Reset();return;}
	if(Live.Kinds.Num())
	{
		const TSharedPtr<FOKLiveBody> Keep=LiveBody;
		TakeLiveBodyKinds();
		if(LiveBody!=Keep||Live.bFailed)return;
	}
	if(Live.Overs&&Live.Overs->bDone.load(std::memory_order_acquire))
	{
		const auto Overs=MoveTemp(Live.Overs);Live.Overs.Reset();
		if(!ShowLiveBodyOvers(*Overs))
		{
			Live.bFailed=true;++Live.Serial;
			UE_LOG(LogTemp,Warning,TEXT("OK live body: a picked kind's picture could not be made; this card's skin is written and opened as before"));
			return;
		}
	}
	const bool bStore=Live.StoreAt>0&&FPlatformTime::Seconds()>=Live.StoreAt;
	for(int32 I=0;I<Live.Textures.Num();++I)
	{
		FOKLiveBodyTexture& T=Live.Textures[I];
		// A frame's values are drawn once, from its end (StartLiveBody), and the frame after it shows them: what is left of
		// the drawing is waited for, so dragging the skin's colour runs at the drawing's pace instead of falling behind the hand. Never for long: a worker pool full of
		// other work must not stop the picture. The first drawing (decoding) is waited for only by an edit.
		const bool bDue=T.Drawing&&(!T.bWarm||T.bDirty);
		if(bDue&&!T.Drawing->bDone.load(std::memory_order_acquire))T.Drawing->Done->Wait(T.bWarm?250:60);
		if(T.Drawing&&T.Drawing->bDone.load(std::memory_order_acquire))
		{
			const auto Draw=MoveTemp(T.Drawing);T.Drawing.Reset();
			if(Draw->bCovered)T.bWarm=false;
			else if(!Draw->bOk||!ShowLiveBodyTexture(I,*Draw))
			{
				Live.bFailed=true;++Live.Serial;
				UE_LOG(LogTemp,Warning,TEXT("OK live body: the texture could not be drawn; this card's skin is written and opened as before"));
				return;
			}
		}
		// The session keeps what is shown (what is built from it later starts there), once the hand has left the slider.
		if(T.Encoding&&T.Encoding->bDone.load(std::memory_order_acquire))
		{
			if(T.Encoding->bOk)ok_session_store_live_body(Live.Of,Live.Handle->Raw,I,T.Encoding->Png.GetData(),T.Encoding->Png.Num());
			T.Encoding.Reset();
		}
		if(bStore&&T.bStore&&!T.bDirty&&!T.Drawing&&!T.Encoding){T.bStore=false;T.Encoding=StartBodyDraw(Live.Handle,I,true);}
	}
	if(bStore)
	{
		if(Live.bStoreValues)ok_session_store_live_body(Live.Of,Live.Handle->Raw,-1,nullptr,0);
		Live.bStoreValues=false;
		Live.StoreAt=Live.Textures.ContainsByPredicate([](const auto& T){return T.bStore;})?Live.StoreAt:0;
	}
}

// The end of a frame, when the page has said all it had to in it: a colour is three values, and a slider sends its own more
// than once a frame.
void AKKPreviewActor::StartLiveBody()
{
	FOKLiveBody& Live=*LiveBody;
	if(Live.bFailed||Live.Of!=Session.RawForLiveBody())return;
	if(Live.OversDirty&&!Live.Overs)StartLiveBodyOvers();
	for(int32 I=0;I<Live.Textures.Num();++I)
	{
		FOKLiveBodyTexture& T=Live.Textures[I];
		if(!T.bDirty||T.Drawing)continue;
		T.bDirty=false;T.DrawnAsked=T.Asked;T.DrawnAskedAt=T.AskedAt;
		T.Drawing=StartBodyDraw(Live.Handle,I,false);
	}
}

bool AKKPreviewActor::ShowLiveBodyTexture(int32 Which,FOKLiveBodyDraw& Draw)
{
	FOKLiveBody& Live=*LiveBody;FOKLiveBodyTexture& Of=Live.Textures[Which];
	const double Begin=FPlatformTime::Seconds();
	UTexture2D* Texture=Of.Shown.Get();
	if(!Texture)
	{
		auto* Opened=Cast<UTexture2D>(Of.Opened.Get());
		if(!Opened)return false;
		// The opened texture's size (a low-memory PC starts at a smaller mip) and its sampling, this one's pixels.
		const int32 First=FMath::Max(0,Draw.Mips.IndexOfByPredicate([Opened](const FOKEncodedMip& M){return M.Width==Opened->GetSizeX();}));
		const int32 Count=Opened->GetPlatformData()&&Opened->GetPlatformData()->Mips.Num()==1?1:Draw.Mips.Num()-First;
		Texture=UTexture2D::CreateTransient(Draw.Mips[First].Width,Draw.Mips[First].Height,PF_B8G8R8A8);
		if(!Texture)return false;
		for(int32 I=0;I<Count;++I)
		{
			const FOKEncodedMip& From=Draw.Mips[First+I];
			FTexture2DMipMap* Mip=I==0?&Texture->GetPlatformData()->Mips[0]:new FTexture2DMipMap();
			if(I>0)Texture->GetPlatformData()->Mips.Add(Mip);
			Mip->SizeX=From.Width;Mip->SizeY=From.Height;Mip->SizeZ=1;
			Mip->BulkData.Lock(LOCK_READ_WRITE);
			FMemory::Memcpy(Mip->BulkData.Realloc(From.Bytes.Num()),From.Bytes.GetData(),From.Bytes.Num());
			Mip->BulkData.Unlock();
		}
		Texture->SRGB=Opened->SRGB;Texture->Filter=Opened->Filter;Texture->AddressX=Opened->AddressX;Texture->AddressY=Opened->AddressY;
		Texture->LODGroup=Opened->LODGroup;Texture->NeverStream=true;Texture->UpdateResource();
		Of.Shown.Reset(Texture);
	}
	else if(FTextureResource* Resource=Texture->GetResource())
	{
		const int32 First=Draw.Mips.IndexOfByPredicate([Texture](const FOKEncodedMip& M){return M.Width==Texture->GetSizeX();});
		if(First==INDEX_NONE)return false;
		ENQUEUE_RENDER_COMMAND(OKLiveBodyUpload)([Resource,First,Count=Texture->GetNumMips(),Mips=MoveTemp(Draw.Mips)](FRHICommandListImmediate& Commands)
		{
			FRHITexture* RHI=Resource->GetTexture2DRHI();
			if(RHI)for(int32 I=0;I<Count&&Mips.IsValidIndex(First+I);++I)
			{
				const FOKEncodedMip& Mip=Mips[First+I];
				Commands.UpdateTexture2D(RHI,I,FUpdateTextureRegion2D(0,0,0,0,Mip.Width,Mip.Height),Mip.Width*4,Mip.Bytes.GetData());
			}
		});
	}
	ForLiveBodyMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		if(Live.Parts[Live.PartAt(Index)].Value!=Which)return;
		UTexture* Main=nullptr;
		for(const FName& Name:BodyMainNames)if(M->GetTextureParameterValue(FMaterialParameterInfo(Name),Main)&&Main!=Texture)M->SetTextureParameterValue(Name,Texture);
	});
	for(FKKLoadedPart& Part:Parts){const int32 At=Live.PartAt(Part.SessionIndex);if(At!=INDEX_NONE&&Live.Parts[At].Value==Which)Part.Texture=Texture;}
	if(Of.bWarm)
	{
		Of.bWarm=false;
		UE_LOG(LogTemp,Display,TEXT("OK live body ready: texture %d %dx%d, draw %.1f ms, mips %.1f ms"),Which,Texture->GetSizeX(),Texture->GetSizeY(),Draw.DrawMs,Draw.MipMs);
		return true;
	}
	SendShown(Live,Of.DrawnAsked,Of.DrawnAskedAt,TEXT("texture"));
	UE_LOG(LogTemp,Verbose,TEXT("OK live body drawn: edit=%u draw %.1f ms, mips %.1f ms, game thread %.2f ms"),Live.Serial,Draw.DrawMs,Draw.MipMs,(FPlatformTime::Seconds()-Begin)*1000.);
	return true;
}

bool AKKPreviewActor::ReadLiveBody(FOKLiveBodyRead& Out)
{
	Out=FOKLiveBodyRead();
	if(!PrepareLiveBody())return false;
	FlushRenderingCommands();
	ForLiveBodyMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		OkMeshView View{};
		const FString Part=FString::Printf(TEXT("%s#%d/%s"),Session.PartAt(Index,View)&&View.name?UTF8_TO_TCHAR(View.name):TEXT("?"),Index,
			// (A graph made for this open is numbered: another number the next time.)
			M->Parent&&M->Parent->GetOutermost()==GetTransientPackage()?TEXT("made"):*GetNameSafe(M->Parent));
		TArray<FMaterialParameterInfo> Infos;TArray<FGuid> Ids;
		M->GetAllScalarParameterInfo(Infos,Ids);
		// (Not the stencil number: every actor is given the next one.)
		for(const auto& Info:Infos){float V=0;if(Info.Name!=TEXT("__OK_ForegroundStencil")&&M->GetScalarParameterValue(Info,V))Out.Values.Add(Part+TEXT(" ")+Info.Name.ToString(),FLinearColor(V,0,0,0));}
		Infos.Reset();Ids.Reset();M->GetAllVectorParameterInfo(Infos,Ids);
		// (Nor where her head is and looks this instant, that is the pose's.)
		for(const auto& Info:Infos){FLinearColor V;if(!Info.Name.ToString().StartsWith(TEXT("__OK_FaceFlat"))&&M->GetVectorParameterValue(Info,V))Out.Values.Add(Part+TEXT(" ")+Info.Name.ToString(),V);}
		UTexture* Main=nullptr;
		for(const FName& Name:BodyMainNames)if(M->GetTextureParameterValue(FMaterialParameterInfo(Name),Main)&&Cast<UTexture2D>(Main))break;
		TArray<TPair<FString,UTexture*>> All={{FString::Printf(TEXT("part %d %s"),Index,View.name?UTF8_TO_TCHAR(View.name):TEXT("?")),Main}};
		for(const FName& Slot:BodyOverNames){UTexture* Now=nullptr;if(M->GetTextureParameterValue(FMaterialParameterInfo(Slot),Now))All.Emplace(FString::Printf(TEXT("part %d %s"),Index,*Slot.ToString()),Now);}
		for(const auto& One:All)
		{
		auto* Texture=Cast<UTexture2D>(One.Value);FTextureResource* Resource=Texture?Texture->GetResource():nullptr;
		const FString& Key=One.Key;
		if(!Resource||Out.Pixels.Contains(Key))continue;
		Out.Values.Add(Key+TEXT(" sampling"),FLinearColor(Texture->GetNumMips(),Texture->SRGB,int32(Texture->Filter),int32(Texture->AddressX)*8+int32(Texture->AddressY)));
		TArray<FColor> Pixels;
		const FIntPoint Size(Texture->GetSizeX(),Texture->GetSizeY());
		ENQUEUE_RENDER_COMMAND(OKReadLiveBody)([Resource,Size,&Pixels](FRHICommandListImmediate& Commands)
		{if(FRHITexture* RHI=Resource->GetTexture2DRHI())Commands.ReadSurfaceData(RHI,FIntRect(FIntPoint::ZeroValue,Size),Pixels,FReadSurfaceDataFlags(RCM_UNorm));});
		FlushRenderingCommands();
		Out.Pixels.Add(Key,MoveTemp(Pixels));
		}
	},true);
	return Out.Values.Num()>0;
}
