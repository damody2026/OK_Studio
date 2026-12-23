// Her hair's colours without opening her again (Docs/READER_LIVE_EDIT_BODY.md, live_hair.rs). Most hair reads its colours from
// the material: those are set there and then. Where an open bakes them into the texture, that texture is baked again off the
// game thread, by the same code, and put in the old one's place. General: any `hair.parts.*` colour, for whichever page asks.
#include "KKPreviewLiveBody.h"
#include "KKPreviewActor.h"
#include "KKTextureRuntime.h"
#include "KKRuntimeMaterial.h"
#include "ok_extract.h"
#include "Tasks/Task.h"
#include "Components/MeshComponent.h"
#include "Engine/Texture2D.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "UObject/StrongObjectPtr.h"

bool OKLiveBodyOff();bool OKLiveBodyHold();uint32 OKLiveFrame();void OKSendLiveShown(uint32,double,const TCHAR*);	// KKPreviewLiveBody.cpp

namespace
{
float LinearOfHair(float V){return V<=.04045f?V/12.92f:FMath::Pow((V+.055f)/1.055f,2.4f);}
const FName HairMainNames[]={TEXT("_MainTex"),TEXT("KKAppearanceMain")};
struct FHairDraw
{
	void* Raw=nullptr;TArray<uint8> Png;FKKRuntimePreparedTexture Texture;bool bOk=false;std::atomic<bool> bDone{false};
	~FHairDraw(){ok_live_hair_free(Raw);}
};
// `To` with the size, the sampling and the number of mips of the texture it takes the place of (a baked one can have just the
// one mip, a low-memory PC starts at a smaller one). Not through the shared cache: a drag makes one for every colour.
UTexture2D* HairTextureLike(const UTexture2D* Was,const FKKRuntimePreparedTexture& To)
{
	const FTexturePlatformData* Has=Was?Was->GetPlatformData():nullptr;
	if(!Has||To.Mips.IsEmpty())return nullptr;
	const int32 First=To.Mips.IndexOfByPredicate([Was](const FKKRuntimeTextureMip& M){return M.Width==Was->GetSizeX()&&M.Height==Was->GetSizeY();});
	if(First==INDEX_NONE)return nullptr;
	const int32 Count=FMath::Min(Has->Mips.Num(),To.Mips.Num()-First);
	UTexture2D* Texture=UTexture2D::CreateTransient(To.Mips[First].Width,To.Mips[First].Height,PF_B8G8R8A8);
	if(!Texture)return nullptr;
	for(int32 I=0;I<Count;++I)
	{
		const FKKRuntimeTextureMip& From=To.Mips[First+I];
		FTexture2DMipMap* Mip=I==0?&Texture->GetPlatformData()->Mips[0]:new FTexture2DMipMap();
		if(I>0)Texture->GetPlatformData()->Mips.Add(Mip);
		Mip->SizeX=From.Width;Mip->SizeY=From.Height;Mip->SizeZ=1;
		Mip->BulkData.Lock(LOCK_READ_WRITE);
		FMemory::Memcpy(Mip->BulkData.Realloc(From.BGRA.Num()),From.BGRA.GetData(),From.BGRA.Num());
		Mip->BulkData.Unlock();
	}
	Texture->SRGB=Was->SRGB;Texture->Filter=Was->Filter;Texture->AddressX=Was->AddressX;Texture->AddressY=Was->AddressY;
	Texture->LODGroup=Was->LODGroup;Texture->NeverStream=true;Texture->UpdateResource();
	return Texture;
}
struct FHairTexture
{
	TSharedPtr<FHairDraw,ESPMode::ThreadSafe> Drawing;TStrongObjectPtr<UTexture2D> Shown;
	bool bDirty=false;uint32 Asked=0,DrawnAsked=0;double AskedAt=0,DrawnAskedAt=0;
};
}
struct FOKLiveHair
{
	OkSession* Of=nullptr;int32 Count=0;
	TMap<int32,FHairTexture> Textures;	// by session part
	bool bFailed=false;
};

void OKLiveColourShift(double* Rgb,double By){ok_live_colour_shift(Rgb,By);}

bool AKKPreviewActor::SetLiveHair(const TArray<TPair<FString,float>>& Edits)
{
	check(IsInGameThread());
	OkSession* Raw=Session.RawForLiveBody();
	if(!Raw||Edits.IsEmpty()||OKLiveBodyOff()||(LiveHair&&LiveHair->Of==Raw&&LiveHair->bFailed))return false;
	const auto Refuse=[](const FString& Why){UE_LOG(LogTemp,Display,TEXT("OK live hair: opened again (%s)"),*Why);return false;};
	const int32 Count=Session.PartCount();
	char Name[32]={};float V[4]={};
	TArray<FTCHARToUTF8> Keys;Keys.Reserve(Edits.Num());TArray<const char*> Pointers;TArray<float> Values;
	for(const auto& Edit:Edits){Keys.Emplace(*Edit.Key);Values.Add(Edit.Value);}
	for(const auto& Key:Keys)Pointers.Add(Key.Get());
	TMap<TPair<int32,FName>,FLinearColor> Before;	// (session part, property)
	for(int32 Index=0;Index<Count;++Index)for(int32 I=0;ok_session_live_hair_value(Raw,Index,I,Name,V);++I)Before.Add({Index,FName(Name)},FLinearColor(V[0],V[1],V[2],V[3]));
	char Error[512]={};
	if(ok_session_live_hair_set(Raw,Pointers.GetData(),Values.GetData(),Edits.Num(),Error,sizeof(Error))!=0)return Refuse(UTF8_TO_TCHAR(Error));
	// A part with a graph of its own, not a shared material, may have a colour built in: one of those that changes has to be a
	// parameter of it. (What a shared material does not take, its program does not use.)
	FString Built;
	ForPartMaterials([&](int32 Index){return !(CookedRoleMaterials.IsValidIndex(Index)&&CookedRoleMaterials[Index])&&ok_session_live_hair_value(Raw,Index,0,Name,V);},[&](UMaterialInstanceDynamic* M,int32 Index)
	{
		OkMeshView View{};if(!Session.PartAt(Index,View)||!View.render_visible)return;
		for(int32 I=0;Built.IsEmpty()&&ok_session_live_hair_value(Raw,Index,I,Name,V);++I)
		{
			const FLinearColor* Was=Before.Find({Index,FName(Name)});FLinearColor Now;
			if(Was&&*Was!=FLinearColor(V[0],V[1],V[2],V[3])&&!M->GetVectorParameterValue(FMaterialParameterInfo(FName(Name)),Now))
				Built=FString::Printf(TEXT("part %d %s has %s built into %s"),Index,View.name?UTF8_TO_TCHAR(View.name):TEXT("?"),UTF8_TO_TCHAR(Name),*GetNameSafe(M->Parent));
		}
	});
	if(!Built.IsEmpty()){ok_session_live_hair_undo(Raw);return Refuse(Built);}
	if(OKLiveBodyHold())return true;
	const uint32 Asked=OKLiveFrame();const double AskedAt=FPlatformTime::Seconds();
	int32 Set=0;
	ForPartMaterials([&](int32 Index){return ok_session_live_hair_value(Raw,Index,0,Name,V)!=0;},[&](UMaterialInstanceDynamic* M,int32 Index)
	{
		for(int32 I=0;ok_session_live_hair_value(Raw,Index,I,Name,V);++I)
		{
			// As the shared materials are bound (KKRuntimeSharedMaterial.cpp): the colour authored sRGB, its alpha also in <name>__A.
			const FName Parameter(UTF8_TO_TCHAR(Name)),Alpha(*(FString(UTF8_TO_TCHAR(Name))+TEXT("__A")));
			FLinearColor Now;float Scalar=0;
			if(M->GetVectorParameterValue(FMaterialParameterInfo(Parameter),Now)){M->SetVectorParameterValue(Parameter,FLinearColor(LinearOfHair(V[0]),LinearOfHair(V[1]),LinearOfHair(V[2]),V[3]));++Set;}
			if(M->GetScalarParameterValue(FMaterialParameterInfo(Alpha),Scalar))M->SetScalarParameterValue(Alpha,V[3]);
		}
	});
	ok_session_store_live_hair(Raw,-1,nullptr,0);
	for(FKKLoadedPart& Part:Parts)if(OkMeshView View{};ok_session_live_hair_value(Raw,Part.SessionIndex,0,Name,V)&&Session.PartAt(Part.SessionIndex,View))
		Part.LineColor=FLinearColor(View.line_color[0],View.line_color[1],View.line_color[2],View.line_color[3]);
	if(Set)OKSendLiveShown(Asked,AskedAt,TEXT("hair"));
	if(!LiveHair||LiveHair->Of!=Raw||LiveHair->Count!=Count){LiveHair=MakeShared<FOKLiveHair>();LiveHair->Of=Raw;LiveHair->Count=Count;}
	for(int32 Index=0;Index<Count;++Index)if(void* Has=ok_session_live_hair_texture(Raw,Index))
	{
		ok_live_hair_free(Has);
		FHairTexture& T=LiveHair->Textures.FindOrAdd(Index);
		if(!T.bDirty){T.Asked=Asked;T.AskedAt=AskedAt;}
		T.bDirty=true;
	}
	TickLiveHair();
	return true;
}

bool AKKPreviewActor::LiveHairFailed() const{return LiveHair&&LiveHair->bFailed;}

void AKKPreviewActor::TickLiveHair()
{
	if(!LiveHair||LiveHair->bFailed)return;
	OkSession* Raw=Session.RawForLiveBody();
	if(LiveHair->Of!=Raw||LiveHair->Count!=Session.PartCount()){LiveHair.Reset();return;}	// her clothes, or she, changed
	for(auto& Each:LiveHair->Textures)
	{
		const int32 Index=Each.Key;FHairTexture& T=Each.Value;
		if(T.Drawing&&T.Drawing->bDone.load(std::memory_order_acquire))
		{
			const auto Draw=MoveTemp(T.Drawing);T.Drawing.Reset();
			UTexture* Was=nullptr;
			ForPartMaterials([Index](int32 I){return I==Index;},[&](UMaterialInstanceDynamic* M,int32)
			{for(const FName& Main:HairMainNames)if(UTexture* Now=nullptr;!Was&&M->GetTextureParameterValue(FMaterialParameterInfo(Main),Now))Was=Cast<UTexture2D>(Now);});
			FString Error;UTexture2D* Texture=Draw->bOk?HairTextureLike(Cast<UTexture2D>(Was),Draw->Texture):nullptr;
			// (Its material is not there yet: a stand-in is up.)
			if(!Texture&&Draw->bOk)Texture=OKCreateRuntimePreparedTexture(Draw->Texture,Error);
			if(!Texture)
			{
				LiveHair->bFailed=true;
				UE_LOG(LogTemp,Warning,TEXT("OK live hair: the texture of part %d could not be drawn; the hair's colours are written and opened as before"),Index);
				return;
			}
			ForPartMaterials([Index](int32 I){return I==Index;},[&](UMaterialInstanceDynamic* M,int32)
			{UTexture* Now=nullptr;for(const FName& Main:HairMainNames)if(M->GetTextureParameterValue(FMaterialParameterInfo(Main),Now)&&Now!=Texture)M->SetTextureParameterValue(Main,Texture);});
			for(FKKLoadedPart& Part:Parts)if(Part.SessionIndex==Index)Part.Texture=Texture;
			T.Shown.Reset(Texture);
			ok_session_store_live_hair(Raw,Index,Draw->Png.GetData(),Draw->Png.Num());
			OKSendLiveShown(T.DrawnAsked,T.DrawnAskedAt,TEXT("hair texture"));
		}
		if(!T.bDirty||T.Drawing)continue;
		T.bDirty=false;T.DrawnAsked=T.Asked;T.DrawnAskedAt=T.AskedAt;
		auto Draw=MakeShared<FHairDraw,ESPMode::ThreadSafe>();
		Draw->Raw=ok_session_live_hair_texture(Raw,Index);
		if(!Draw->Raw)continue;
		// Sampled as the open sampled it.
		FKKRuntimeTextureSettings S;OkTextureSettings Of{};
		if(ok_part_texture_settings(Raw,Index,"_MainTex",&Of)==0){S.Filter=Of.filter;S.WrapU=Of.wrap_u;S.WrapV=Of.wrap_v;S.SRGB=Of.srgb!=0;S.EncodedMips=Of.mip_policy==1;}
		else ForPartMaterials([Index](int32 I){return I==Index;},[&](UMaterialInstanceDynamic* M,int32)
		{
			// A texture of a bundle: its sampling is on the one the open made.
			UTexture* Now=nullptr;const auto Wrap=[](TextureAddress A){return A==TA_Clamp?1:A==TA_Mirror?2:0;};
			for(const FName& Main:HairMainNames)if(M->GetTextureParameterValue(FMaterialParameterInfo(Main),Now))if(const auto* Was=Cast<UTexture2D>(Now))
			{S.WrapU=Wrap(Was->AddressX);S.WrapV=Wrap(Was->AddressY);S.SRGB=Was->SRGB;S.Filter=Was->Filter==TF_Nearest?0:Was->Filter==TF_Trilinear?2:1;}
		});
		T.Drawing=Draw;
		UE::Tasks::Launch(TEXT("OKLiveHair"),[Draw,S]()
		{
			FString Error;
			const int32 State=ok_live_hair_draw(Draw->Raw,[](void* User,const uint8_t* Bytes,int64_t Length){static_cast<TArray<uint8>*>(User)->Append(Bytes,Length);},&Draw->Png);
			Draw->bOk=State==0&&OKPrepareRuntimeTexture(Draw->Png,S,Draw->Texture,Error);
			Draw->bDone.store(true,std::memory_order_release);
		},UE::Tasks::ETaskPriority::High);
	}
}
