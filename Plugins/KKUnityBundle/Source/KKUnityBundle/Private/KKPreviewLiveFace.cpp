// The face on screen follows a makeup slider without the card opened again (Docs/READER_LIVE_EDIT.md). The new texture is
// drawn by ok-extract (live_face.rs) from what the open composited the face from, on a worker; its mips are made as every
// runtime texture's are; the pixels go into a texture of this actor's own that stands in for the opened one in every
// material that draws it. Values of the draw material (lip colour, gloss, detail) are written the same frame.
#include "KKPreviewLiveFace.h"
#include "KKPreviewActor.h"
#include "KKTextureRuntime.h"
#include "KKRuntimeMaterial.h"
#include "ok_extract.h"
#include "Tasks/Task.h"
#include "Async/ParallelFor.h"
#include "HAL/Event.h"
#include "KKRuntimeSharedMaterial.h"
#include "Misc/ScopeExit.h"
#include "Components/MeshComponent.h"
#include "Engine/Texture2D.h"
#include "HAL/IConsoleManager.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/CoreDelegates.h"
#include "RHICommandList.h"
#include "RenderingThread.h"
#include "SceneView.h"
#include "SceneViewExtension.h"
#include "TextureResource.h"
#include "UObject/StrongObjectPtr.h"

namespace
{
// Test only: a live edit is taken and never drawn, so every check of "the change shows within two frames" must fail.
TAutoConsoleVariable<int32> CVarLiveFaceHold(TEXT("ok.LiveFace.Hold"),0,TEXT("Tests only: 1 takes live face edits without drawing them, 2 loses every drawing."));

// Which edit the scene is drawn with, on the render thread: written by the upload's own command, read when a view family
// starts to render, so "shown" is a scene that was really drawn after the pixels arrived.
struct FShown { uint32 Serial=0,Asked=0; double AskedAt=0; };
FShown GUploaded,GReported;
// Whole frames of the game thread, counted at their end: GFrameNumber moves in the middle of one (when the viewport draws),
// so a value set by the page and one set after the draw would count differently.
uint32 GFrames=0,GDrawnFrame=0;
class FLiveFaceView final : public FSceneViewExtensionBase
{
public:
	FLiveFaceView(const FAutoRegister& Register):FSceneViewExtensionBase(Register){}
	virtual void SetupViewFamily(FSceneViewFamily&) override {}
	virtual void SetupView(FSceneViewFamily&,FSceneView&) override {}
	virtual void BeginRenderViewFamily(FSceneViewFamily&) override {ENQUEUE_RENDER_COMMAND(OKLiveFaceFrame)([Frame=GFrames](FRHICommandListImmediate&){GDrawnFrame=Frame;});}
	virtual void PreRenderViewFamily_RenderThread(FRDGBuilder&,FSceneViewFamily&) override
	{
		if(GReported.Serial==GUploaded.Serial&&GReported.AskedAt==GUploaded.AskedAt)return;	// another face counts from one again
		GReported=GUploaded;
		UE_LOG(LogTemp,Display,TEXT("OK live face shown: edit=%u asked_frame=%u shown_frame=%u frames=%d ms=%.1f"),GUploaded.Serial,GUploaded.Asked,
			GDrawnFrame,int32(GDrawnFrame-GUploaded.Asked),(FPlatformTime::Seconds()-GUploaded.AskedAt)*1000.);
	}
};
TSharedPtr<FLiveFaceView,ESPMode::ThreadSafe> GLiveFaceView;

// Her eyes as the card has them for as long as this stands, and then as a scene (or her own nature) left them: what is drawn
// anew is drawn over the card's, and what a scene lays over that is made of it again in the same frame.
struct FEyesOfTheCard
{
	AKKPreviewActor& Of;const bool bOtherwise;
	explicit FEyesOfTheCard(AKKPreviewActor& In):Of(In),bOtherwise(In.EyesPutBack==0&&In.EyesAreShownOtherwise()){++Of.EyesPutBack;if(bOtherwise)Of.PutBackEyes();}
	~FEyesOfTheCard(){--Of.EyesPutBack;if(bOtherwise)Of.SetEyeDull(Of.EyePupilScale>0.f?Of.EyePupilScale:1.f,Of.bEyeHighlightHidden);}
};

float Linear(float V){return V<=.04045f?V/12.92f:FMath::Pow((V+.055f)/1.055f,2.4f);}
const FName MainNames[]={TEXT("_MainTex"),TEXT("KKAppearanceMain")};
const FName OverNames[]={TEXT("_overtex1"),TEXT("_overtex3")};	// the lip's texture and the eyeshadow's
// What the editor's own graph calls a texture parameter of the source's (KKPreviewActor.cpp); None: it has no other name.
FName OtherName(const FName& Name){return Name==MainNames[0]?MainNames[1]:Name==TEXT("_overtex1")?FName(TEXT("KKAppearanceEyeUp")):Name==TEXT("_overtex2")?FName(TEXT("KKAppearanceEyeDown")):FName();}
FKKRuntimeTextureSettings SettingsOf(const int32* S){FKKRuntimeTextureSettings To;To.Filter=S[0];To.WrapU=S[1];To.WrapV=S[2];To.SRGB=S[3]!=0;To.EncodedMips=S[4]==1;return To;}
}

// Clicked kinds being read: a page read ahead stands back for them.
std::atomic<int32>& OKKindsClicked(){static std::atomic<int32> Count{0};return Count;}
struct FOKLiveFaceHandle
{
	void* Raw=nullptr;
	explicit FOKLiveFaceHandle(void* In):Raw(In){}
	~FOKLiveFaceHandle(){ok_live_face_free(Raw);}
};
// One texture an edit draws again: the face's composite, or a thin part's own (an eyebrow, an eye line, its shadow).
struct FOKLiveFaceTexture
{
	int32 Part=INDEX_NONE;						// as ok_live_face_draw counts them; none: the composite
	TArray<int32> Indices;						// the session parts that draw it
	TWeakObjectPtr<UTexture> Opened;			// the texture the open gave them
	TStrongObjectPtr<UTexture2D> Shown;			// ours, once drawn
	// A large one (a mod's eye line of 4096) is drawn small while the hand is on the slider, and whole once it rests.
	bool bCoarse=false;
	TStrongObjectPtr<UTexture2D> Other;			// the one of the two sizes that is not shown, to be drawn into again
	uint32 Drawn=0;								// how often it was drawn: a whole one of an earlier value is not shown
	bool bDirty=false,bStore=false;
	bool bRendered=false;						// an eye white or iris: a render target of the game's, mipped as one
	bool bPlain=false;							// no colour of the card is in it: only another kind draws it again
	FKKRuntimeTextureSettings Settings;			// how it is sampled and mipped
	bool bSampled=false;						// not as the opened texture: Material Editor's was taken off
};
// A kind the person picked, being read.
struct FOKLiveKind
{
	FString Target;TFunction<void(AKKPreviewActor&,bool)> Done;
	void* Kind=nullptr;FString Error;uint32 Asked=0;double AskedAt=0,ReadMs=0;
	std::atomic<bool> bRead{false};
	~FOKLiveKind(){ok_live_kind_free(Kind);}
};
struct FOKLiveFaceDraw
{
	// The lip's or the eyeshadow's picked texture; bNone: one that draws nothing.
	double LaunchedAt=0;std::atomic<int32> Started{0},Drawn{0};	// how far it is, for the alarm in TickLiveFace
	struct FOver{int32 At=0;FName Name;TArray<int32> Indices;bool bNone=false,bOk=false;FKKRuntimePreparedTexture Texture;};
	TArray<FOver> Overs;
	struct FOne{int32 Texture=0,Part=INDEX_NONE;bool bRendered=true,bCoarse=false;uint32 Drawn=0;FKKRuntimeTextureSettings Settings;TArray<FOKEncodedMip> Mips;TArray<uint8> Png;bool bOk=false;};
	TArray<FOne> Each;
	bool bOk=false;double DrawMs=0,MipMs=0;std::atomic<bool> bDone{false};
	FEventRef Done{EEventMode::ManualReset};
};
struct FOKKindWarming{std::atomic<bool> bStop{false};};
struct FOKLiveFace
{
	TSharedPtr<FOKLiveFaceHandle,ESPMode::ThreadSafe> Handle;
	OkSession* Of=nullptr;
	TArray<int32> Parts;						// the session parts edits reach
	TArray<FOKLiveFaceTexture> Textures;
	std::atomic<bool> bUnderAsked{false};		// what Material Editor's textures cover is being read, or has been
	TArray<int32> Faces;						// of Parts: those of the face itself, not its thin parts
	TArray<bool> SlotDirty;						// by the place ok_live_face_slot counts them
	TMap<int32,TStrongObjectPtr<UTexture2D>> Overs;
	TArray<TSharedPtr<FOKLiveKind,ESPMode::ThreadSafe>> Kinds;
	bool bThinMissing=false;					// a thin part shows a texture we do not know: its colours open the card again
	TSharedPtr<FOKLiveFaceDraw,ESPMode::ThreadSafe> Drawing,Encoding,Whole;	// Whole: what was shown small, at its own size
	bool bDirty=false,bWarm=false,bFailed=false,bStore=false;
	uint32 Serial=0,Asked=0,DrawnAsked=0;double AskedAt=0,DrawnAskedAt=0;
	FDelegateHandle FrameEnd;
	~FOKLiveFace(){FCoreDelegates::OnEndFrame.Remove(FrameEnd);}
};

void OKKeepLiveFaces(bool bKeep){ok_live_face_keep(bKeep?1:0);}

// `Which`: the textures to draw, by their place in FOKLiveFace::Textures.
static TSharedPtr<FOKLiveFaceDraw,ESPMode::ThreadSafe> StartDraw(FOKLiveFace& Live,const TArray<int32>& Which,bool bPng,bool bWhole=false)
{
	auto Draw=MakeShared<FOKLiveFaceDraw,ESPMode::ThreadSafe>();
	for(int32 Index:Which){auto& One=Draw->Each.AddDefaulted_GetRef();One.Texture=Index;One.Part=Live.Textures[Index].Part;One.bRendered=One.Part==INDEX_NONE||Live.Textures[Index].bRendered;One.Settings=Live.Textures[Index].Settings;One.Drawn=bPng||bWhole?Live.Textures[Index].Drawn:++Live.Textures[Index].Drawn;}
	if(!bPng&&!bWhole)for(int32 At=0;At<Live.SlotDirty.Num();++At)if(Live.SlotDirty[At])
	{
		Live.SlotDirty[At]=false;
		char Name[32]={};int32 Moved=0;const int32 Count=ok_live_face_slot(Live.Handle->Raw,At,Name,&Moved);
		if(Count<=0)continue;	// its parts have another now
		auto& Over=Draw->Overs.AddDefaulted_GetRef();Over.At=At;Over.Name=UTF8_TO_TCHAR(Name);
		for(int32 K=0;K<Count;++K)Over.Indices.Add(ok_live_face_slot_part(Live.Handle->Raw,At,K));
	}
	Draw->LaunchedAt=FPlatformTime::Seconds();
	// Ahead of the thread pool's work (a catalogue, a card being written) while the hand is on the slider.
	const int32 As=bPng?1:bWhole||Live.bWarm?0:2;
	UE::Tasks::Launch(TEXT("OKLiveFaceDraw"),[Handle=Live.Handle,Draw,bPng,As]()
	{
		Draw->Started.store(1,std::memory_order_release);
		if(CVarLiveFaceHold.GetValueOnAnyThread()==2)return;	// tests: the drawing that never comes back
		struct FTaken{TArray<uint8> Bytes;int32 Width=0,Height=0;};
		const double Begin=FPlatformTime::Seconds();
		const int32 Textures=Draw->Each.Num(),Jobs=Textures+Draw->Overs.Num();
		ParallelFor(Jobs,[&](int32 I)
		{
			if(I>=Textures)
			{
				auto& Over=Draw->Overs[I-Textures];TArray<uint8> Png;int32 S[5]={};FString Error;
				const int32 Has=ok_live_face_over(Handle->Raw,Over.At,S,[](void* User,const uint8_t* Bytes,int64_t Length,int32_t,int32_t){static_cast<TArray<uint8>*>(User)->Append(Bytes,Length);},&Png);
				Over.bNone=Has==0;Over.bOk=Over.bNone||(Has==1&&OKPrepareRuntimeTexture(Png,SettingsOf(S),Over.Texture,Error));
				return;
			}
			FOKLiveFaceDraw::FOne& One=Draw->Each[I];FTaken Taken;
			const int32 Said=ok_live_face_draw(Handle->Raw,One.Part,As,[](void* User,const uint8_t* Bytes,int64_t Length,int32_t Width,int32_t Height)
			{
				auto& Out=*static_cast<FTaken*>(User);Out.Bytes.Append(Bytes,Length);Out.Width=Width;Out.Height=Height;
			},&Taken);
			if(Said<0)return;
			One.bCoarse=Said==1;
			Draw->Drawn.fetch_add(1,std::memory_order_acq_rel);
			if(bPng){One.Png=MoveTemp(Taken.Bytes);One.bOk=One.Png.Num()>0;return;}
			if(I==0)Draw->DrawMs=(FPlatformTime::Seconds()-Begin)*1000.;
			if(One.bRendered){One.Mips=OKBuildEncodedMipChain(Taken.Bytes,Taken.Width,Taken.Height,true);One.bOk=One.Mips.Num()>0;return;}
			// A thin part's picture is no render target of the game's: its mips are the ones an open makes for it.
			TArray<FKKRuntimeTextureMip> Mips;FString Error;
			if(!OKBuildRuntimeTextureMips(MoveTemp(Taken.Bytes),Taken.Width,Taken.Height,One.Settings,Mips,Error))return;
			for(auto& Mip:Mips){auto& To=One.Mips.AddDefaulted_GetRef();To.Width=Mip.Width;To.Height=Mip.Height;To.Bytes=MoveTemp(Mip.BGRA);}
			One.bOk=true;
		},Jobs<2);
		Draw->MipMs=(FPlatformTime::Seconds()-Begin)*1000.-Draw->DrawMs;
		Draw->bOk=Jobs>0&&!Draw->Each.ContainsByPredicate([](const auto& One){return !One.bOk;})&&!Draw->Overs.ContainsByPredicate([](const auto& Over){return !Over.bOk;});
		Draw->bDone.store(true,std::memory_order_release);
		Draw->Done->Trigger();
	},bPng||bWhole?UE::Tasks::ETaskPriority::BackgroundNormal:UE::Tasks::ETaskPriority::High);
	return Draw;
}

void AKKPreviewActor::ForLiveFaceMaterials(TFunctionRef<void(UMaterialInstanceDynamic*,int32)> Visit,bool bNoHiddenOutlines)
{
	const auto Hidden=[bNoHiddenOutlines](const UPrimitiveComponent* Mesh){return bNoHiddenOutlines&&Mesh&&!Mesh->IsVisible()&&Mesh->ComponentHasTag(TEXT("KKPreviewOutline"));};
	TSet<UMaterialInstanceDynamic*> Seen;
	auto One=[&](UMaterialInterface* Material,int32 Index){if(auto* M=Cast<UMaterialInstanceDynamic>(Material))if(!Seen.Contains(M)){Seen.Add(M);Visit(M,Index);}};
	for(const auto* List:{&CookedRoleMaterials,&CookedRoleOutlines})if(List==&CookedRoleMaterials||!bNoHiddenOutlines)for(int32 I=0;I<List->Num();++I)One((*List)[I].Get(),I);
	for(const FKKLoadedPart& Part:Parts)One(Part.SurfaceMat.Get(),Part.SessionIndex);
	TInlineComponentArray<UMeshComponent*> Meshes(this);
	TMap<const UActorComponent*,int32> Of;
	for(UMeshComponent* Mesh:Meshes)if(!Hidden(Mesh))
	{
		int32 Index=INDEX_NONE;
		for(const FName& Tag:Mesh->ComponentTags)
		{
			const FString Name=Tag.ToString();
			if(Name.StartsWith(TEXT("KKSessionPart_"))){Index=FCString::Atoi(*Name.Mid(14));break;}
			if(Name.StartsWith(TEXT("KKMorphPart_"))){Index=FCString::Atoi(*Name.Mid(12));break;}
		}
		Of.Add(Mesh,Index);
		for(int32 Slot=0;Slot<Mesh->GetNumMaterials();++Slot)One(Mesh->GetMaterial(Slot),Index);
	}
	// A slot still showing its stand-in while shaders compile: the final material it will swap to, by its part's number. Those of
	// C050.png are all in the lists above already (measured 2026-12-23); one that is in none of them is numbered here.
	for(const FKKPreviewMaterialSlot& Slot:PendingPreviewMaterials)if(!Hidden(Slot.Component.Get())){const int32* Index=Of.Find(Slot.Component);One(Slot.FinalMaterial.Get(),Index?*Index:INDEX_NONE);}
}

bool AKKPreviewActor::PrepareLiveFace()
{
	check(IsInGameThread());
	OkSession* Raw=Session.RawForLiveFace();
	if(LiveFace&&LiveFace->Of==Raw)return !LiveFace->bFailed;
	LiveFace.Reset();
	if(!Raw)return false;
	const FEyesOfTheCard Eyes(*this);	// what the open gave them, not what a scene made of it
	ok_live_kind_budget(OKRuntimeLowMemory()?48ll<<20:192ll<<20);
	LiveFace=MakeShared<FOKLiveFace>();LiveFace->Of=Raw;LiveFace->bFailed=true;
	void* Handle=ok_session_live_face(Raw);
	if(!Handle)return false;
	LiveFace->Handle=MakeShared<FOKLiveFaceHandle,ESPMode::ThreadSafe>(Handle);
	int32 Kind=0;
	const bool bComposite=ok_live_face_size(Handle)>0;
	if(bComposite)LiveFace->Textures.AddDefaulted();
	for(int32 I=0,Index;(Index=ok_live_face_part(Handle,I,&Kind))>=0;++I)
	{
		LiveFace->Parts.Add(Index);
		if(Kind<=1)LiveFace->Faces.Add(Index);
		if(Kind==1&&bComposite)LiveFace->Textures[0].Indices.Add(Index);
		else if(Kind==2||Kind==3||Kind==5){auto& Own=LiveFace->Textures.AddDefaulted_GetRef();Own.Part=I;Own.Indices.Add(Index);Own.bPlain=Kind==3;Own.bRendered=Kind==5;}
	}
	for(FOKLiveFaceTexture& Own:LiveFace->Textures){int32 Sampled[5]={1,0,0,1,0};ok_live_face_sampling(Handle,Own.Part,Sampled);Own.Settings=SettingsOf(Sampled);}
	bool bMaterial=false;
	ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		if(!LiveFace->Parts.Contains(Index))return;
		bMaterial=true;
		for(FOKLiveFaceTexture& Own:LiveFace->Textures)
		{
			if(Own.Opened.IsValid()||!Own.Indices.Contains(Index))continue;
			UTexture* Main=nullptr;
			for(const FName& Name:MainNames)if(M->GetTextureParameterValue(FMaterialParameterInfo(Name),Main)&&Cast<UTexture2D>(Main)){Own.Opened=Main;break;}
		}
	});
	if(!bMaterial||(bComposite&&!LiveFace->Textures[0].Opened.IsValid()))
	{
		UE_LOG(LogTemp,Display,TEXT("OK live face: none, her face's material takes no new values (material=%d textures=%d)"),bMaterial,LiveFace->Textures.Num());
		LiveFace.Reset();	// asked again later: a load may still be putting her materials on
		return false;
	}
	LiveFace->Textures.RemoveAll([](const auto& T){return T.bPlain&&!T.Opened.IsValid();});	// added again when it is drawn (AddLiveFaceTextures)
	for(const auto& T:LiveFace->Textures)if(T.Part!=INDEX_NONE&&!T.Opened.IsValid())for(int32 Index:T.Indices)
	{
		OkMeshView View{};FString Materials;
		ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 At){UTexture* Main=nullptr;if(At==Index)Materials+=TEXT(" ")+M->GetMaterial()->GetName()+TEXT("=")+(M->GetTextureParameterValue(FMaterialParameterInfo(MainNames[0]),Main)?GetNameSafe(Main):FString(TEXT("no such parameter")));});
		if(Session.PartAt(Index,View))UE_LOG(LogTemp,Display,TEXT("OK live face: part %d %s shows no texture of its own:%s"),Index,UTF8_TO_TCHAR(View.name),*Materials);
	}
	LiveFace->bThinMissing=LiveFace->Textures.RemoveAll([](const auto& T){return T.Part!=INDEX_NONE&&!T.Opened.IsValid();})>0;
	LiveFace->bFailed=false;
	if(!GLiveFaceView)
	{
		GLiveFaceView=FSceneViewExtensions::NewExtension<FLiveFaceView>();
		FCoreDelegates::OnEndFrame.AddLambda([](){++GFrames;});
	}
	if(!LiveFace->FrameEnd.IsValid())LiveFace->FrameEnd=FCoreDelegates::OnEndFrame.AddWeakLambda(this,[this](){if(LiveFace)StartLiveFace();});
	// Drawn once as it is: the shader and textures are on the GPU and our texture is in the materials before the first drag.
	TArray<int32> All;for(int32 I=0;I<LiveFace->Textures.Num();++I)if(!LiveFace->Textures[I].bPlain)All.Add(I);
	if(All.Num())
	{
		LiveFace->bWarm=true;LiveFace->Drawing=StartDraw(*LiveFace,All,false);
	}
	return true;
}

int32 AKKPreviewActor::SetLiveFace(const FString& Key,float Value)
{
	if(!PrepareLiveFace())return -1;
	FOKLiveFace& Live=*LiveFace;
	if(Live.bThinMissing&&(Key.StartsWith(TEXT("face.eyebrowColor."))||Key.StartsWith(TEXT("face.eyelineColor."))||Key.StartsWith(TEXT("body.skinMainColor."))))return -1;
	const int32 Moved=ok_live_face_set(Live.Handle->Raw,TCHAR_TO_UTF8(*Key),Value);
	if(Moved<=0||CVarLiveFaceHold.GetValueOnGameThread()==1)return Moved;
	return ShowLiveMoved(Moved,GFrames,FPlatformTime::Seconds())?Moved:-1;
}

// Material Editor's texture was taken off a part, or one that drew nothing draws now: its texture joins the ones drawn here.
void AKKPreviewActor::AddLiveFaceTextures()
{
	FOKLiveFace& Live=*LiveFace;void* Handle=Live.Handle->Raw;
	const auto Take=[&](int32 Part,int32 Index,int32 Kind)
	{
		FOKLiveFaceTexture* Own=Live.Textures.FindByPredicate([Part](const auto& T){return T.Part==Part;});
		int32 S[5]={1,0,0,1,0};const int32 Says=ok_live_face_sampling(Handle,Part,S);
		if(!Own)
		{
			if(Says!=1)return;	// opened with a texture of no such parameter
			Own=&Live.Textures.AddDefaulted_GetRef();Own->Part=Part;
		}
		Own->Indices.AddUnique(Index);
		Own->bPlain=Kind==3;Own->bRendered=Kind==5;
		if(Says==1&&(!Own->bSampled||!(Own->Settings==SettingsOf(S)))){Own->bSampled=true;Own->Settings=SettingsOf(S);Own->Shown.Reset();Own->Other.Reset();Own->bCoarse=false;}
	};
	for(int32 I=0,Index,Kind=0;(Index=ok_live_face_part(Handle,I,&Kind))>=0;++I)
		if(Kind==1){if(ok_live_face_size(Handle)>0)Take(INDEX_NONE,Index,Kind);}
		else if(Kind==2||Kind==3||Kind==5)Take(I,Index,Kind);
}

// What ok_live_face_set, _pick or _copy_eye said moved, into the materials now or into the next drawing. False: a material of
// hers does not take it, and only an open shows it.
bool AKKPreviewActor::ShowLiveMoved(int32 Moved,uint32 AskedFrame,double AskedAt)
{
	FOKLiveFace& Live=*LiveFace;
	TOptional<FEyesOfTheCard> Eyes;if(Moved&(2|8))Eyes.Emplace(*this);
	if((Moved&16)&&!LiveAlphaFits()){UE_LOG(LogTemp,Display,TEXT("OK live face: a part asks for another material"));return false;}
	if(Moved&5)
	{
		// Which part's own texture a value is in is Rust's to know (one eye, both, an eyebrow).
		if(Moved&4)for(int32 Part=0;Part<Live.Parts.Num();++Part)if(ok_live_face_moved(Live.Handle->Raw,Part))
		{
			auto* Own=Live.Textures.FindByPredicate([Part](const auto& T){return T.Part==Part;});
			if(!Own){UE_LOG(LogTemp,Display,TEXT("OK live face: the texture of part %d is not one this can draw"),Live.Parts[Part]);return false;}
			Own->bDirty=Own->bStore=true;
		}
		if(Moved&1)if(auto* Own=Live.Textures.FindByPredicate([](const auto& T){return T.Part==INDEX_NONE;}))Own->bDirty=Own->bStore=true;
	}
	if(Moved&128)
	{
		char Name[32]={};int32 Said=0;
		for(int32 At=0,Count;(Count=ok_live_face_slot(Live.Handle->Raw,At,Name,&Said))>=0;++At)
		{
			if(!Live.SlotDirty.IsValidIndex(At))Live.SlotDirty.SetNumZeroed(At+1);
			if(!Said||Count==0)continue;
			TSet<int32> Indices,Taking;for(int32 K=0;K<Count;++K)Indices.Add(ok_live_face_slot_part(Live.Handle->Raw,At,K));
			// Every material of these parts has to take the texture as a parameter, or it is not all of her face.
			const FName Own(UTF8_TO_TCHAR(Name)),Other=OtherName(Own);bool bAll=true;
			ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
			{
				UTexture* Now=nullptr;
				if(!Indices.Contains(Index))return;
				if(M->GetTextureParameterValue(FMaterialParameterInfo(Own),Now)||(!Other.IsNone()&&M->GetTextureParameterValue(FMaterialParameterInfo(Other),Now)))Taking.Add(Index);
				else bAll&=CookedRoleOutlines.Contains(M);
			});
			if(!bAll||Taking.Num()!=Indices.Num()){UE_LOG(LogTemp,Display,TEXT("OK live face: her material takes no %s"),*Own.ToString());return false;}
			Live.SlotDirty[At]=true;
		}
	}
	if(Moved&(1|4|128))
	{
		if(!Live.bDirty){Live.Asked=AskedFrame;Live.AskedAt=AskedAt;}
		Live.bDirty=true;
	}
	if(Moved&2)ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		const int32 Part=Live.Parts.IndexOfByKey(Index);
		if(Part==INDEX_NONE)return;
		char Name[32]={};float V[4]={};
		for(int32 I=0,Kind;(Kind=ok_live_face_material(Live.Handle->Raw,Part,I,Name,V))!=-1;++I)
		{
			if(Kind<0)continue;
			const FName Parameter(UTF8_TO_TCHAR(Name)),Alpha(*(FString(UTF8_TO_TCHAR(Name))+TEXT("__A")));
			// As the shared materials are bound: a colour property is authored sRGB, its alpha is not; float4 uniforms
			// carry their alpha in <name>__A as well (KKRuntimeSharedMaterial.cpp).
			const FLinearColor Vector=Kind==1?FLinearColor(Linear(V[0]),Linear(V[1]),Linear(V[2]),V[3]):FLinearColor(V[0],V[0],V[0],V[0]);
			float Scalar=0;FLinearColor Now;
			if(M->GetVectorParameterValue(FMaterialParameterInfo(Parameter),Now))M->SetVectorParameterValue(Parameter,Kind==1?Vector:FLinearColor(V[0],Now.G,Now.B,Now.A));
			else if(M->GetScalarParameterValue(FMaterialParameterInfo(Parameter),Scalar))M->SetScalarParameterValue(Parameter,V[0]);
			if(Kind==1&&M->GetScalarParameterValue(FMaterialParameterInfo(Alpha),Scalar))M->SetScalarParameterValue(Alpha,V[3]);
		}
	});
	// The place and size of her irises and highlights: the session's look, drawn again where she is looking now.
	if(Moved&8){ok_session_place_live_eyes(Live.Of,Live.Handle->Raw);SetEyeGaze(EyeGazeAsked[0],EyeGazeAsked[1],EyeGazeAsked[2]);}
	// Values of the materials are in the very next scene drawn; reported as the drawn textures are.
	if((Moved&10)&&!(Moved&(1|4|128)))
	{
		++Live.Serial;
		ENQUEUE_RENDER_COMMAND(OKLiveFaceValues)([Shown=FShown{Live.Serial,AskedFrame,AskedAt}](FRHICommandListImmediate&){GUploaded=Shown;});
	}
	return true;
}

int32 AKKPreviewActor::CopyLiveEye(int32 From)
{
	if(!PrepareLiveFace())return -1;
	const int32 Moved=ok_live_face_copy_eye(LiveFace->Handle->Raw,From);
	if(Moved<=0||CVarLiveFaceHold.GetValueOnGameThread()==1)return Moved;
	return ShowLiveMoved(Moved,GFrames,FPlatformTime::Seconds())?Moved:-1;
}

bool AKKPreviewActor::ShowDoubleTeeth(bool bShow)
{
	OkSession* Raw=Session.RawForLiveFace();
	if(!Raw)return false;
	if(CVarLiveFaceHold.GetValueOnGameThread()==1)return true;
	// None on this head: the setting shows nothing there, opened again or not.
	if(ok_session_show_double_teeth(Raw,bShow?1:0)>0)ApplyTears();
	if(PrepareLiveFace()){++LiveFace->Serial;ENQUEUE_RENDER_COMMAND(OKLiveTeeth)([Shown=FShown{LiveFace->Serial,GFrames,FPlatformTime::Seconds()}](FRHICommandListImmediate&){GUploaded=Shown;});}
	return true;
}

void AKKPreviewActor::SetLiveFaceCard(const FString& Root,const FString& Cache,const FString& Card,int32 Outfit){LiveFaceCard={Root,Cache,Card,Outfit};}

static void ReadUnder(const TSharedPtr<FOKLiveFaceHandle,ESPMode::ThreadSafe>& Handle,const FString& Root,const FString& Cache,const FString& Card,int32 Outfit)
{
	char Error[512]={};const double Begin=FPlatformTime::Seconds();
	const int32 State=ok_live_face_bare(Handle->Raw,TCHAR_TO_UTF8(*Root),TCHAR_TO_UTF8(*Cache),TCHAR_TO_UTF8(*Card),Outfit,Error,sizeof(Error));
	UE_LOG(LogTemp,Display,TEXT("OK live face: what lies under Material Editor's textures read in %.0f ms (%d) %s"),(FPlatformTime::Seconds()-Begin)*1000.,State,UTF8_TO_TCHAR(Error));
}

void AKKPreviewActor::WarmLiveFaceUnder()
{
	if(LiveFaceCard.Card.IsEmpty()||!PrepareLiveFace()||LiveFace->bUnderAsked.load()||!ok_live_face_covered(LiveFace->Handle->Raw,nullptr))return;
	LiveFace->bUnderAsked=true;
	UE::Tasks::Launch(TEXT("OKLiveFaceUnder"),[Handle=LiveFace->Handle,Of=LiveFaceCard](){ReadUnder(Handle,Of.Root,Of.Cache,Of.Card,Of.Outfit);},UE::Tasks::ETaskPriority::BackgroundNormal);
}

bool AKKPreviewActor::LiveFaceValue(const FString& Key,float& Value) const
{
	return LiveFace&&LiveFace->Handle&&ok_live_face_value(LiveFace->Handle->Raw,TCHAR_TO_UTF8(*Key),&Value)!=0;
}

bool AKKPreviewActor::EyesAreShownOtherwise() const{return bEyeHighlightHidden||EyeIrisHsv!=FVector3f(0.f,1.f,1.f)||EyePupilMarks.Any();}
// What SetEyeDull kept of each eye material goes back, and is kept anew the next time.
void AKKPreviewActor::PutBackEyes()
{
	for(const auto& Kept:EyeHighlightBase)if(auto* M=Kept.Key.Get())
	{
		M->SetScalarParameterValue(TEXT("_isHighLight"),Kept.Value.X);
		if(const auto* Iris=EyeIrisBase.Find(M))if(UTexture* Own=Iris->Get())M->SetTextureParameterValue(TEXT("_MainTex"),Own);
		static const TCHAR* const Shines[]={TEXT("_overcolor1"),TEXT("_overcolor2"),TEXT("_overcolor3")};
		for(int32 I=0;I<3;++I)
		{
			FLinearColor V;
			if(!M->GetVectorParameterValue(FHashedMaterialParameterInfo(Shines[I]),V))continue;
			V.A=Kept.Value[I+1];M->SetVectorParameterValue(Shines[I],V);M->SetScalarParameterValue(*(FString(Shines[I])+TEXT("__A")),V.A);
		}
	}
	EyeHighlightBase.Reset();EyeIrisBase.Reset();
}

bool AKKPreviewActor::LiveAlphaFits()
{
	bool bAll=true;
	for(int32 I=0;I<LiveFace->Parts.Num();++I)
	{
		const int32 Asks=ok_live_face_alpha(LiveFace->Handle->Raw,I);
		if(Asks<0)continue;
		ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
		{
			if(Index!=LiveFace->Parts[I]||!M->Parent)return;
			const FString Name=M->Parent->GetName();
			const bool bOpaque=Name.StartsWith(TEXT("M_ForgeAlphaMasked"));
			// The head's flat parents have no depth pass; where there is one (KKPreviewRuntimeMaterials.inl) an open builds it.
			bAll&=(bOpaque||Name.StartsWith(TEXT("M_ForgeAlphaTranslucent")))&&bOpaque==((Asks&1)!=0)&&(Name.Contains(TEXT("_Flat"))||!((Asks&2)||OKForgeAlphaDepthPassFor(M)));
		});
	}
	return bAll;
}

TSharedPtr<void,ESPMode::ThreadSafe> AKKPreviewActor::LiveKindHandle(bool bBody) const
{
	if(bBody)return LiveBodyHandle();
	return TSharedPtr<void,ESPMode::ThreadSafe>(LiveFace->Handle->Raw,[Held=LiveFace->Handle](void*){});
}
void AKKPreviewActor::StopWarmingKinds(){if(KindWarming){KindWarming->bStop=true;KindWarming.Reset();}}
void AKKPreviewActor::WarmLiveKinds(bool bBody,const FString& Root,const FString& Opened,const FString& Cache,const FString& Target,const TArray<FString>& Items)
{
	StopWarmingKinds();
	if(Items.IsEmpty()||!(bBody?PrepareLiveBody():PrepareLiveFace()))return;
	KindWarming=MakeShared<FOKKindWarming,ESPMode::ThreadSafe>();
	// What it may keep: less than all of the budget, so the start of the page is still there at its end.
	const int64 Room=(OKRuntimeLowMemory()?48ll<<20:192ll<<20)*6/10;
	UE::Tasks::Launch(TEXT("OKLiveKindsAhead"),[Warm=KindWarming,Handle=LiveKindHandle(bBody),bBody,Root,Opened,Cache,Target,Items,Room]()
	{
		const double Begin=FPlatformTime::Seconds();int64 Bytes=0;int32 Read=0,Refused=0;
		const FTCHARToUTF8 A(*Root),B(*Opened),C(*Cache),D(*Target);
		for(const FString& Item:Items)
		{
			// One at a time and never in a click's way: both read under the lock an original card is opened with.
			while(OKKindsClicked().load()>0&&!Warm->bStop.load())FPlatformProcess::Sleep(.004f);
			if(Warm->bStop.load()||Bytes>=Room)break;
			char Error[256]={};
			void* Kind=bBody?ok_live_body_kind_read(Handle.Get(),A.Get(),B.Get(),C.Get(),D.Get(),TCHAR_TO_UTF8(*Item),1,Error,sizeof(Error))
				:ok_live_kind_read(Handle.Get(),A.Get(),B.Get(),C.Get(),D.Get(),TCHAR_TO_UTF8(*Item),1,Error,sizeof(Error));
			if(!Kind){++Refused;continue;}
			++Read;Bytes+=bBody?ok_live_body_kind_bytes(Kind):ok_live_kind_bytes(Kind);
			if(bBody)ok_live_body_kind_free(Kind);else ok_live_kind_free(Kind);
		}
		UE_LOG(LogTemp,Display,TEXT("OK live kinds ready: target=%s %d of %d (%d only an open shows) %.1f MB in %.0f ms%s"),*Target,Read,Items.Num(),Refused,Bytes/1048576.,(FPlatformTime::Seconds()-Begin)*1000.,Warm->bStop.load()?TEXT(", stopped"):TEXT(""));
	},UE::Tasks::ETaskPriority::BackgroundNormal);
}

bool AKKPreviewActor::PickLiveFace(const FString& Root,const FString& Opened,const FString& Cache,const FString& Target,const FString& Item,TFunction<void(AKKPreviewActor&,bool)> Done)
{
	if(!PrepareLiveFace())return false;
	FOKLiveFace& Live=*LiveFace;
	const uint32 Asked=GFrames;const double AskedAt=FPlatformTime::Seconds();
	const bool bUnder=ok_live_face_covered(Live.Handle->Raw,TCHAR_TO_UTF8(*Target))!=0;
	if(bUnder&&LiveFaceCard.Card.IsEmpty())return false;
	// Another click on the same target: only the last one counts, however long the earlier one takes to read.
	for(auto& Earlier:Live.Kinds)if(Earlier->Target==Target)Earlier->Done=nullptr;
	if(void* Kind=bUnder?nullptr:ok_live_kind_read(Live.Handle->Raw,TCHAR_TO_UTF8(*Root),TCHAR_TO_UTF8(*Opened),TCHAR_TO_UTF8(*Cache),TCHAR_TO_UTF8(*Target),TCHAR_TO_UTF8(*Item),0,nullptr,0))
	{
		const bool bWorn=WearLiveKind(Kind,Asked,AskedAt);
		ok_live_kind_free(Kind);
		UE_LOG(LogTemp,Display,TEXT("OK live kind: target=%s read already worn=%d"),*Target,bWorn);
		Done(*this,bWorn);
		return true;
	}
	auto Read=MakeShared<FOKLiveKind,ESPMode::ThreadSafe>();
	Read->Target=Target;Read->Done=MoveTemp(Done);Read->Asked=Asked;Read->AskedAt=AskedAt;
	Live.Kinds.Add(Read);
	UE::Tasks::Launch(TEXT("OKLiveKind"),[Read,Handle=Live.Handle,Root,Opened,Cache,Target,Item,bUnder,Of=LiveFaceCard]()
	{
		++OKKindsClicked();ON_SCOPE_EXIT{--OKKindsClicked();};
		if(bUnder)ReadUnder(Handle,Of.Root,Of.Cache,Of.Card,Of.Outfit);	// waits for the one a page asked for
		char Error[512]={};
		Read->Kind=ok_live_kind_read(Handle->Raw,TCHAR_TO_UTF8(*Root),TCHAR_TO_UTF8(*Opened),TCHAR_TO_UTF8(*Cache),TCHAR_TO_UTF8(*Target),TCHAR_TO_UTF8(*Item),1,Error,sizeof(Error));
		Read->Error=UTF8_TO_TCHAR(Error);Read->ReadMs=(FPlatformTime::Seconds()-Read->AskedAt)*1000.;
		Read->bRead.store(true,std::memory_order_release);
	},UE::Tasks::ETaskPriority::High);
	return true;
}

void AKKPreviewActor::TakeLiveKinds()
{
	const TSharedPtr<FOKLiveFace> Keep=LiveFace;	// a Done may open another card
	for(int32 I=0;I<Keep->Kinds.Num();)
	{
		const auto Read=Keep->Kinds[I];
		if(!Read->bRead.load(std::memory_order_acquire)){++I;continue;}
		Keep->Kinds.RemoveAt(I);
		if(!Read->Done)continue;
		const bool bWorn=Read->Kind&&WearLiveKind(Read->Kind,Read->Asked,Read->AskedAt);
		UE_LOG(LogTemp,Display,TEXT("OK live kind: target=%s read %.1f ms worn=%d %s"),*Read->Target,Read->ReadMs,bWorn,*Read->Error);
		const auto Done=MoveTemp(Read->Done);
		Done(*this,bWorn);
		if(LiveFace!=Keep)return;
	}
}

bool AKKPreviewActor::WearLiveKind(void* Kind,uint32 AskedFrame,double AskedAt)
{
	FOKLiveFace& Live=*LiveFace;
	const int32 Moved=ok_live_face_pick(Live.Handle->Raw,Kind);
	if(Moved<0)return false;
	if(!Moved||CVarLiveFaceHold.GetValueOnGameThread()==1)return true;
	AddLiveFaceTextures();
	return ShowLiveMoved(Moved,AskedFrame,AskedAt);
}

void AKKPreviewActor::ForgetLiveFace(){LiveFace.Reset();}
void AKKPreviewActor::StoreLiveFace(){if(LiveFace&&!LiveFace->bFailed)LiveFace->bStore=true;}
bool AKKPreviewActor::LiveFaceFailed() const{return LiveFace&&LiveFace->Handle&&LiveFace->bFailed&&LiveFace->Serial>0;}
bool AKKPreviewActor::LiveKindsReading() const{return LiveFace&&!LiveFace->bFailed&&LiveFace->Kinds.ContainsByPredicate([](const auto& Kind){return bool(Kind->Done);});}
bool AKKPreviewActor::LiveFaceBusy() const{return LiveFace&&!LiveFace->bFailed&&(LiveFace->bDirty||LiveFace->Drawing||LiveFace->Kinds.Num()||LiveFace->Whole||LiveFace->Textures.ContainsByPredicate([](const auto& T){return T.bCoarse;}));}

void AKKPreviewActor::TickLiveFace()
{
	if(!LiveFace||LiveFace->bFailed)return;
	FOKLiveFace& Live=*LiveFace;
	if(Live.Of!=Session.RawForLiveFace()){LiveFace.Reset();return;}
	if(Live.Kinds.Num()){TakeLiveKinds();if(LiveFace.Get()!=&Live||Live.bFailed)return;}
	// A frame's values are drawn once, from its end (StartLiveFace), and are mostly on screen in the next. Where a frame is
	// shorter than a drawing they get a second one, and only what is still missing then is waited for: waiting at once made
	// every frame of a drag as long as a frame and a drawing together (6 ms -> 14). Never for long: a machine full of other
	// work must not stop the picture.
	if(Live.Drawing&&!Live.bWarm&&GFrames>=Live.DrawnAsked+2&&!Live.Drawing->bDone.load(std::memory_order_acquire))Live.Drawing->Done->Wait(12);
	if(Live.Drawing&&Live.Drawing->bDone.load(std::memory_order_acquire))
	{
		const auto Draw=MoveTemp(Live.Drawing);Live.Drawing.Reset();
		if(!Draw->bOk)
		{
			if(!Live.bWarm)++Live.Serial;
			Live.bFailed=true;
			UE_LOG(LogTemp,Warning,TEXT("OK live face: the texture could not be drawn; this card's makeup is written and opened as before"));
			return;
		}
		if(!ShowLiveFace(*Draw)){Live.bFailed=true;if(!Live.bWarm)++Live.Serial;return;}
		// What an earlier frame said while this was drawn: its two frames are running.
		if(Live.bDirty&&Live.Asked<GFrames)StartLiveFace();
	}
	// What was drawn small is drawn whole once no value has come for a moment; one a newer value has overtaken is thrown away.
	if(Live.Whole&&Live.Whole->bDone.load(std::memory_order_acquire))
	{
		const auto Draw=MoveTemp(Live.Whole);Live.Whole.Reset();
		if(!Draw->bOk){Live.bFailed=true;UE_LOG(LogTemp,Warning,TEXT("OK live face: the large texture could not be drawn; this card's makeup is written and opened as before"));return;}
		Draw->Each.RemoveAll([&Live](const auto& One){const auto& Own=Live.Textures[One.Texture];return One.Drawn!=Own.Drawn||Own.bDirty;});
		if(Draw->Each.Num()&&!ShowLiveFace(*Draw,true)){Live.bFailed=true;return;}
	}
	if(!Live.Whole&&!Live.bDirty&&!Live.Drawing&&FPlatformTime::Seconds()-Live.DrawnAskedAt>.15)
	{
		TArray<int32> Which;
		for(int32 I=0;I<Live.Textures.Num();++I)if(Live.Textures[I].bCoarse)Which.Add(I);
		if(Which.Num())Live.Whole=StartDraw(Live,Which,false,true);
	}
	// Seen once in many runs (2026-12-23), cause unknown: a drawing that never came back, and every edit after it taken with
	// nothing on screen. Say where it is, and let the card be written and opened as before.
	if(Live.Drawing&&(Live.bDirty||!Live.bWarm)&&FPlatformTime::Seconds()-Live.Drawing->LaunchedAt>5.)
	{
		UE_LOG(LogTemp,Warning,TEXT("OK live face: a drawing has not come back for 5 s (started=%d drawn=%d of %d warm=%d); this card's makeup is written and opened as before"),
			Live.Drawing->Started.load(),Live.Drawing->Drawn.load(),Live.Drawing->Each.Num(),Live.bWarm);
		++Live.Serial;Live.bFailed=true;
		return;
	}
	// The session keeps what is shown (what is built from it later starts there), once the hand has left the slider.
	if(Live.Encoding&&Live.Encoding->bDone.load(std::memory_order_acquire))
	{
		ok_session_store_live_face(Live.Of,Live.Handle->Raw,-1,nullptr,0);
		for(const auto& One:Live.Encoding->Each)if(One.bOk)ok_session_store_live_face(Live.Of,Live.Handle->Raw,One.Part,One.Png.GetData(),One.Png.Num());
		Live.Encoding.Reset();
	}
	if(Live.bStore&&!Live.bDirty&&!Live.Drawing&&!Live.Encoding)
	{
		Live.bStore=false;
		TArray<int32> Which;
		for(int32 I=0;I<Live.Textures.Num();++I)if(Live.Textures[I].bStore){Which.Add(I);Live.Textures[I].bStore=false;}
		if(Which.Num())Live.Encoding=StartDraw(Live,Which,true);
		else ok_session_store_live_face(Live.Of,Live.Handle->Raw,-1,nullptr,0);
	}
}

// The end of a frame, when the page has said all it had to in it (a slider sends a value more than once a frame).
void AKKPreviewActor::StartLiveFace()
{
	FOKLiveFace& Live=*LiveFace;
	if(Live.bFailed||!Live.bDirty||Live.Drawing||Live.Of!=Session.RawForLiveFace())return;
	Live.bDirty=false;Live.DrawnAsked=Live.Asked;Live.DrawnAskedAt=Live.AskedAt;
	TArray<int32> Which;
	for(int32 I=0;I<Live.Textures.Num();++I)if(Live.Textures[I].bDirty){Which.Add(I);Live.Textures[I].bDirty=false;}
	if(Which.IsEmpty()&&!Live.SlotDirty.Contains(true)){UE_LOG(LogTemp,Warning,TEXT("OK live face: a value moved and no texture of hers draws it (%d textures)"),Live.Textures.Num());Live.bFailed=true;return;}
	Live.Drawing=StartDraw(Live,Which,false);
}

static bool ShowTexture(FOKLiveFaceTexture& Own,TArray<FOKEncodedMip>& Mips,bool bCoarse)
{
	if(Own.bCoarse!=bCoarse)Swap(Own.Shown,Own.Other);
	else if(!bCoarse)Own.Other.Reset();	// another kind, or one that is never drawn small
	Own.bCoarse=bCoarse;
	UTexture2D* Texture=Own.Shown.Get();
	// What an open gave this part, or ours after it: nothing holds the opened one once ours is in the materials, and it is
	// gone with the next collection (the first lower eye line of another size then loaded her again, 2026-12-23).
	auto* Opened=Cast<UTexture2D>(Own.Opened.Get());
	if(!Opened)Opened=Texture?Texture:Own.Other.Get();
	const auto Address=[](int32 Wrap){return Wrap==1?TA_Clamp:Wrap==2?TA_Mirror:TA_Wrap;};
	// The mip to start at. The composite: the opened texture's size (a low-memory PC starts at a smaller one). A thin part's
	// other kind can come in any size -- a lower eye line of none is 16x16 -- so there it is what an open makes of this one.
	int32 Start=0;
	if(!Own.bSampled&&(Own.Part==INDEX_NONE||Own.bRendered))Start=Opened?FMath::Max(0,Mips.IndexOfByPredicate([Opened](const FOKEncodedMip& M){return M.Width==Opened->GetSizeX();})):0;
	else if(OKRuntimeLowMemory())
	{
		static IConsoleVariable* Cap=IConsoleManager::Get().FindConsoleVariable(TEXT("kk.RuntimeTextureLowMemoryMaxSize"));
		while(Start+1<Mips.Num()&&FMath::Max(Mips[Start].Width,Mips[Start].Height)>FMath::Max(16,Cap?Cap->GetInt():512))++Start;
	}
	if(Texture&&(Mips[Start].Width!=Texture->GetSizeX()||Mips[Start].Height!=Texture->GetSizeY()))Texture=nullptr;
	if(!Texture)
	{
		if(!Opened&&!Own.bSampled)return false;
		// The opened texture's sampling, this one's pixels.
		const int32 First=Start;
		const int32 Count=!Own.bSampled&&Opened->GetPlatformData()&&Opened->GetPlatformData()->Mips.Num()==1?1:Mips.Num()-First;
		Texture=UTexture2D::CreateTransient(Mips[First].Width,Mips[First].Height,PF_B8G8R8A8);
		if(!Texture)return false;
		for(int32 I=0;I<Count;++I)
		{
			const FOKEncodedMip& From=Mips[First+I];
			FTexture2DMipMap* Mip=I==0?&Texture->GetPlatformData()->Mips[0]:new FTexture2DMipMap();
			if(I>0)Texture->GetPlatformData()->Mips.Add(Mip);
			Mip->SizeX=From.Width;Mip->SizeY=From.Height;Mip->SizeZ=1;
			Mip->BulkData.Lock(LOCK_READ_WRITE);
			FMemory::Memcpy(Mip->BulkData.Realloc(From.Bytes.Num()),From.Bytes.GetData(),From.Bytes.Num());
			Mip->BulkData.Unlock();
		}
		if(Own.bSampled){Texture->SRGB=Own.Settings.SRGB;Texture->Filter=OKRuntimeSourceFilter(Own.Settings.Filter);Texture->AddressX=Address(Own.Settings.WrapU);Texture->AddressY=Address(Own.Settings.WrapV);}
		else{Texture->SRGB=Opened->SRGB;Texture->Filter=Opened->Filter;Texture->AddressX=Opened->AddressX;Texture->AddressY=Opened->AddressY;Texture->LODGroup=Opened->LODGroup;}
		Texture->NeverStream=true;Texture->UpdateResource();
		Own.Shown.Reset(Texture);
		return true;
	}
	FTextureResource* Resource=Texture->GetResource();
	const int32 First=Start;
	if(!Resource)return false;
	ENQUEUE_RENDER_COMMAND(OKLiveFaceUpload)([Resource,First,Count=Texture->GetNumMips(),Mips=MoveTemp(Mips)](FRHICommandListImmediate& Commands)
	{
		FRHITexture* RHI=Resource->GetTexture2DRHI();
		if(RHI)for(int32 I=0;I<Count&&Mips.IsValidIndex(First+I);++I)
		{
			const FOKEncodedMip& Mip=Mips[First+I];
			Commands.UpdateTexture2D(RHI,I,FUpdateTextureRegion2D(0,0,0,0,Mip.Width,Mip.Height),Mip.Width*4,Mip.Bytes.GetData());
		}
	});
	return true;
}

bool AKKPreviewActor::ShowLiveFace(FOKLiveFaceDraw& Draw,bool bWhole)
{
	FOKLiveFace& Live=*LiveFace;const double Begin=FPlatformTime::Seconds();
	const FEyesOfTheCard Eyes(*this);
	for(auto& One:Draw.Each)
	{
		FOKLiveFaceTexture& Own=Live.Textures[One.Texture];
		if(Own.Shown)OKForgetIris(Own.Shown.Get());
		TArray<TArray<uint8>> Iris;	// what she is dulled from below; uploading takes the mips away
		if(Eyes.bOtherwise&&Own.bRendered)for(int32 I=0;I<FMath::Min(One.Mips.Num(),3);++I)Iris.Add(One.Mips[I].Bytes);
		if(!ShowTexture(Own,One.Mips,One.bCoarse))
		{
			UE_LOG(LogTemp,Warning,TEXT("OK live face: no texture could be made for part %d (%d mips); this card's makeup is written and opened as before"),Own.Part,One.Mips.Num());
			return false;
		}
		for(const TArray<uint8>& Bytes:Iris)if(Bytes.Num()==Own.Shown->GetSizeX()*Own.Shown->GetSizeY()*4){OKGiveIrisPixels(Own.Shown.Get(),Bytes);break;}
	}
	ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		for(const auto& One:Draw.Each)
		{
			const FOKLiveFaceTexture& Own=Live.Textures[One.Texture];
			// A material of no part we know (one waiting to be put on) is hers by the texture it draws. Two thin parts can
			// have been opened with one texture between them, so a known part is asked for by its number alone.
			const bool bMine=Own.Indices.Contains(Index);
			if(!bMine&&Index!=INDEX_NONE&&Own.Part!=INDEX_NONE)continue;
			for(const FName& Name:MainNames)
			{
				UTexture* Main=nullptr;
				if(M->GetTextureParameterValue(FMaterialParameterInfo(Name),Main)&&Main!=Own.Shown.Get()&&(bMine||Main==Own.Opened.Get()||(Main&&Main==Own.Other.Get())))M->SetTextureParameterValue(Name,Own.Shown.Get());
			}
		}
	});
	for(auto& Over:Draw.Overs)
	{
		// As an open binds it: the texture from the shared cache, or without one the material's own default.
		FString Error;UTexture2D* Texture=Over.bNone?nullptr:OKCreateRuntimePreparedTexture(Over.Texture,Error);
		if(!Texture&&!Over.bNone)return false;
		Live.Overs.FindOrAdd(Over.At).Reset(Texture);
		ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
		{
			if(!Over.Indices.Contains(Index))return;
			for(const FName& Name:{Over.Name,OtherName(Over.Name)})
			{
				UTexture* Now=nullptr;
				if(Name.IsNone()||!M->GetTextureParameterValue(FMaterialParameterInfo(Name),Now))continue;
				UTexture* To=Texture;
				if(!To&&(!M->Parent||!M->Parent->GetTextureParameterValue(FMaterialParameterInfo(Name),To)))continue;
				M->SetTextureParameterValue(Name,To);
			}
		});
	}
	for(FKKLoadedPart& Part:Parts)for(const auto& One:Draw.Each)if(Live.Textures[One.Texture].Indices.Contains(Part.SessionIndex))Part.Texture=Live.Textures[One.Texture].Shown.Get();
	if(Live.bWarm){Live.bWarm=false;UE_LOG(LogTemp,Display,TEXT("OK live face ready: %d textures (%s), draw %.1f ms, mips %.1f ms"),Draw.Each.Num(),*FString::JoinBy(Live.Textures,TEXT(" "),[](const auto& T){return FString::FromInt(T.Indices.Num()?T.Indices[0]:-1);}),Draw.DrawMs,Draw.MipMs);return true;}
	if(bWhole)return true;	// the same values, already said to be shown
	++Live.Serial;
	ENQUEUE_RENDER_COMMAND(OKLiveFaceShown)([Shown=FShown{Live.Serial,Live.DrawnAsked,Live.DrawnAskedAt}](FRHICommandListImmediate&){GUploaded=Shown;});
	UE_LOG(LogTemp,Verbose,TEXT("OK live face drawn: edit=%u draw %.1f ms, mips %.1f ms, game thread %.2f ms"),Live.Serial,Draw.DrawMs,Draw.MipMs,(FPlatformTime::Seconds()-Begin)*1000.);
	return true;
}

// Tests: one picture of all her face and thin parts draw with -- main, lip and eyeshadow -- as numbers to compare after a reopen.
FString AKKPreviewActor::LiveFaceDigest()
{
	TArray<FString> Lines;
	FlushRenderingCommands();
	ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		if(!CookedRoleMaterials.Contains(M)&&!Parts.ContainsByPredicate([M](const FKKLoadedPart& P){return P.SurfaceMat==M;}))return;
		OkMeshView View{};
		if(!Session.PartAt(Index,View)||!View.name)return;
		const FString Name=FString(UTF8_TO_TCHAR(View.name)).ToLower();
		const bool bFace=Name.StartsWith(TEXT("cf_o_face"));
		const bool bEye=Name.Contains(TEXT("hitomi"));
		if(!bFace&&!bEye&&!Name.Contains(TEXT("mayuge"))&&!Name.Contains(TEXT("eyeline"))&&!Name.Contains(TEXT("noseline"))&&!Name.Contains(TEXT("sirome")))return;
		for(const FName& Slot:{MainNames[0],MainNames[1],OverNames[0],OverNames[1],FName(TEXT("_overtex2")),FName(TEXT("KKAppearanceEyeUp")),FName(TEXT("KKAppearanceEyeDown")),FName(TEXT("_DetailMask")),FName(TEXT("_NormalMap")),FName(TEXT("_LineMask")),FName(TEXT("_NormalMapDetail"))})
		{
			UTexture* Now=nullptr;UTexture2D* Texture=nullptr;
			if((!bFace&&!bEye&&(Slot==OverNames[0]||Slot==OverNames[1]))||!M->GetTextureParameterValue(FMaterialParameterInfo(Slot),Now)||!(Texture=Cast<UTexture2D>(Now))||!Texture->GetResource())continue;
			FString Line=FString::Printf(TEXT("%s %s %dx%d mips=%d srgb=%d filter=%d wrap=%d,%d"),*Name,*Slot.ToString(),Texture->GetSizeX(),Texture->GetSizeY(),Texture->GetNumMips(),Texture->SRGB,int32(Texture->Filter),int32(Texture->AddressX),int32(Texture->AddressY));
			for(int32 Mip=0;Mip<FMath::Min(Texture->GetNumMips(),3);++Mip)
			{
				TArray<FColor> Pixels;
				ENQUEUE_RENDER_COMMAND(OKReadLiveDigest)([Resource=Texture->GetResource(),Mip,&Pixels](FRHICommandListImmediate& Commands)
				{if(FRHITexture* RHI=Resource->GetTexture2DRHI()){const FIntPoint Size(FMath::Max(1,int32(RHI->GetSizeX()>>Mip)),FMath::Max(1,int32(RHI->GetSizeY()>>Mip)));FReadSurfaceDataFlags Flags(RCM_UNorm);Flags.SetMip(Mip);Commands.ReadSurfaceData(RHI,FIntRect(FIntPoint::ZeroValue,Size),Pixels,Flags);}});
				FlushRenderingCommands();
				Line+=FString::Printf(TEXT(" %08x"),FCrc::MemCrc32(Pixels.GetData(),Pixels.Num()*sizeof(FColor)));
			}
			Lines.AddUnique(Line);
		}
	});
	Lines.Sort();
	return FString::Join(Lines,TEXT("\n"));
}

bool AKKPreviewActor::ReadLiveFace(TMap<FString,TArray<FColor>>& Pixels,TMap<FString,FLinearColor>& Values)
{
	Pixels.Reset();Values.Reset();
	TMap<FString,UTexture2D*> Textures;
	ForLiveFaceMaterials([&](UMaterialInstanceDynamic* M,int32 Index)
	{
		OkMeshView View{};
		if(Index<0||!Session.PartAt(Index,View)||!View.name||!View.role||(FCStringAnsi::Stricmp(View.role,"head")!=0&&FCStringAnsi::Stricmp(View.role,"body")!=0))return;
		const FString Part=UTF8_TO_TCHAR(View.name);
		// Every picture the part draws with, whoever made it; one that is not ours to read (compressed, an asset) by its name.
		TArray<FMaterialParameterInfo> Slots;TArray<FGuid> SlotIds;
		M->GetAllTextureParameterInfo(Slots,SlotIds);
		for(const auto& Info:Slots)
		{
			UTexture* Value=nullptr;
			if(!M->GetTextureParameterValue(Info,Value))continue;
			auto* Picture=Cast<UTexture2D>(Value);
			if(!Picture)continue;	// her shadow's targets
			FString Slot=Part+TEXT("/")+M->GetMaterial()->GetName()+TEXT("/")+Info.Name.ToString();
			// Several materials of a part (its surface, its outline, what it was cooked from) can be the same program.
			for(int32 N=2;Textures.Contains(Slot)||Values.Contains(Slot);++N)Slot=Slot.Left(Slot.Find(TEXT("#"))==INDEX_NONE?Slot.Len():Slot.Find(TEXT("#")))+FString::Printf(TEXT("#%d"),N);
			if(Picture->GetPixelFormat()==PF_B8G8R8A8&&Picture->GetOutermost()==GetTransientPackage())Textures.Add(Slot,Picture);
			else Values.Add(Slot,FLinearColor(float(GetTypeHash(Picture->GetPathName())&0xffffff),0,0,0));
		}
		// The source's own properties; where an iris is sampled follows her look, which never stands still (compared in Rust).
		const bool bGazed=EyeTilingBase.Contains(M);
		const auto Own=[bGazed](const FName& Name){const FString Text=Name.ToString();return Text.StartsWith(TEXT("_"))&&!Text.StartsWith(TEXT("__"))&&(!bGazed||!Text.StartsWith(TEXT("_MainTex_ST")))&&!Text.Contains(TEXT("Shadow"))&&!Text.StartsWith(TEXT("_World"))&&!Text.StartsWith(TEXT("_Light"));};
		TArray<FMaterialParameterInfo> Infos;TArray<FGuid> Ids;
		M->GetAllVectorParameterInfo(Infos,Ids);
		for(const auto& Info:Infos){FLinearColor V;if(Own(Info.Name)&&M->GetVectorParameterValue(Info,V))Values.Add(Part+TEXT("/")+M->GetMaterial()->GetName()+TEXT("/")+Info.Name.ToString(),V);}
		Infos.Reset();Ids.Reset();M->GetAllScalarParameterInfo(Infos,Ids);
		for(const auto& Info:Infos){float V=0;if(Own(Info.Name)&&M->GetScalarParameterValue(Info,V))Values.Add(Part+TEXT("/")+M->GetMaterial()->GetName()+TEXT("/")+Info.Name.ToString(),FLinearColor(V,V,V,V));}
	},true);
	FlushRenderingCommands();
	int32 Ours=0;
	Pixels.Reserve(Textures.Num());
	TMap<UTexture2D*,FString> Read;	// one picture in several materials is read once
	for(const auto& One:Textures)
	{
		FTextureResource* Resource=One.Value->GetResource();
		if(!Resource)return false;
		if(const FString* Same=Read.Find(One.Value)){TArray<FColor> Copy=Pixels[*Same];Pixels.Add(One.Key,MoveTemp(Copy));continue;}
		Read.Add(One.Value,One.Key);
		const FIntPoint Size(One.Value->GetSizeX(),One.Value->GetSizeY());TArray<FColor>& Into=Pixels.Add(One.Key);
		if(LiveFace)for(const auto& Own:LiveFace->Textures)Ours+=Own.Shown.Get()==One.Value;
		ENQUEUE_RENDER_COMMAND(OKReadLiveFace)([Resource,Size,&Into](FRHICommandListImmediate& Commands)
		{if(FRHITexture* RHI=Resource->GetTexture2DRHI())Commands.ReadSurfaceData(RHI,FIntRect(FIntPoint::ZeroValue,Size),Into,FReadSurfaceDataFlags(RCM_UNorm));});
		FlushRenderingCommands();
	}
	UE_LOG(LogTemp,Display,TEXT("OK live face read: %d textures, %d values, ours=%d"),Pixels.Num(),Values.Num(),Ours);
	return Pixels.Num()>0;
}
