// A number or a colour of her face's or body's Material Editor page, put into the materials she is drawn with in the frame it is
// set (Docs/READER_LIVE_EDIT.md, live_material.rs). Material Editor's property is the shader's, and so is the parameter of ours:
// what stands in it now is compared with the card's value first, which says how it is kept (as authored, or a colour made
// linear) -- and where neither fits (an open works something out from it), nothing is guessed. Her looks are opened behind it as
// before and have the last word; "OK looks taken: values=" says how much they still had to put right.
#include "KKPreviewLiveBody.h"
#include "KKPreviewActor.h"
#include "ok_extract.h"
#include "Materials/MaterialInstanceDynamic.h"

bool OKLiveBodyOff();bool OKLiveBodyHold();uint32 OKLiveFrame();void OKSendLiveShown(uint32,double,const TCHAR*);	// KKPreviewLiveBody.cpp

namespace
{
enum EOKHeld:uint8{OKHeldNot,OKHeldAuthored,OKHeldLinear};
float OKHeldLinearOf(float V){return V<=.04045f?V/12.92f:FMath::Pow((V+.055f)/1.055f,2.4f);}
FLinearColor OKHeldLinearOf(const FLinearColor& C){return FLinearColor(OKHeldLinearOf(C.R),OKHeldLinearOf(C.G),OKHeldLinearOf(C.B),C.A);}
bool OKHeldNear(float A,float B){return FMath::Abs(A-B)<=1.e-4f*FMath::Max(1.f,FMath::Abs(B));}
bool OKHeldNear3(const FLinearColor& A,const FLinearColor& B){return OKHeldNear(A.R,B.R)&&OKHeldNear(A.G,B.G)&&OKHeldNear(A.B,B.B);}
}

int32 AKKPreviewActor::LogMaterialLook(const FString& Property)
{
	const FString Full=Property.StartsWith(TEXT("_"))?Property:TEXT("_")+Property;const auto ByName=StringCast<ANSICHAR>(*Full);int32 Rows=0;
	ForPartMaterials([](int32){return true;},[&](UMaterialInstanceDynamic* M,int32 Index)
	{
		FLinearColor Has,Card(-1,-1,-1,-1);OkMeshView View{};
		if(!M->GetVectorParameterValue(FMaterialParameterInfo(FName(*Full)),Has)||!Session.PartAt(Index,View))return;
		Session.MaterialValue(Index,ByName.Get(),Card);++Rows;
		UE_LOG(LogTemp,Display,TEXT("OK material look: part=%d role=%s name=%s has=%.4f,%.4f,%.4f card=%.4f,%.4f,%.4f"),Index,UTF8_TO_TCHAR(View.role),UTF8_TO_TCHAR(View.name),Has.R,Has.G,Has.B,Card.R,Card.G,Card.B);
	});
	return Rows;
}

int32 AKKPreviewActor::SetLiveMaterial(const FString& Material,const FString& Property,const FLinearColor& Value,bool bColor)
{
	check(IsInGameThread());
	OkSession* Raw=Session.RawForLiveBody();
	if(!Raw||OKLiveBodyOff())return -1;
	int32 Found[64];const int32 Count=FMath::Min(64,ok_session_live_material_parts(Raw,TCHAR_TO_UTF8(*Material),Found,64));
	if(!Count)return -1;
	const TArrayView<const int32> Hers(Found,Count);
	const uint32 Asked=OKLiveFrame();const double AskedAt=FPlatformTime::Seconds();
	FString Full=Property.StartsWith(TEXT("_"))?Property:TEXT("_")+Property;
	// How wet she is belongs to the moment: what a card says of it is never drawn (KKRuntimeSharedMaterial.cpp).
	for(const TCHAR* Liquid:{TEXT("_liquidftop"),TEXT("_liquidfbot"),TEXT("_liquidbtop"),TEXT("_liquidbbot"),TEXT("_liquidface")})if(Full.Equals(Liquid,ESearchCase::IgnoreCase))return 0;
	// A tiling is four numbers of one property.
	int32 Axis=INDEX_NONE;
	if(!bColor&&Full.Len()>5&&Full.Mid(Full.Len()-5,4).Equals(TEXT("_ST_"),ESearchCase::IgnoreCase)&&FString(TEXT("xyzw")).FindChar(FChar::ToLower(Full[Full.Len()-1]),Axis))Full.LeftChopInline(2);
	// Material Editor lists it as a colour; it is four numbers, and every shader takes them as they are (`*Bindings.inl`).
	const bool bHue=bColor&&!Full.Equals(TEXT("_LiquidTiling"),ESearchCase::IgnoreCase);
	const FName Name(*Full),Alpha(*(Full+TEXT("__A")));const FMaterialParameterInfo Info(Name),AlphaInfo(Alpha);
	const auto ByName=StringCast<ANSICHAR>(*Full);
	int32 Set=0,Unsure=0;
	ForPartMaterials([&](int32 Index){return Hers.Contains(Index);},[&](UMaterialInstanceDynamic* M,int32 Index)
	{
		FLinearColor Vector;float Scalar=0;
		const bool bVector=M->GetVectorParameterValue(Info,Vector),bScalar=!bVector&&M->GetScalarParameterValue(Info,Scalar);
		if(!bVector&&!bScalar)return;	// her program does not use it
		uint8* How=LiveMaterialHeld.Find({M,Name});
		if(!How)
		{
			FLinearColor Card;uint8 Is=OKHeldNot;
			if(Session.MaterialValue(Index,ByName.Get(),Card))
			{
				if(bScalar)Is=OKHeldNear(Scalar,Card.R)?OKHeldAuthored:OKHeldNear(Scalar,OKHeldLinearOf(Card.R))?OKHeldLinear:OKHeldNot;
				// Black and white are the same either way: a colour is kept linear, a tiling is not.
				else{const bool bAs=OKHeldNear3(Vector,Card),bLin=OKHeldNear3(Vector,OKHeldLinearOf(Card));Is=bHue?(bLin?OKHeldLinear:bAs?OKHeldAuthored:OKHeldNot):(bAs?OKHeldAuthored:bLin?OKHeldLinear:OKHeldNot);}
			}
			// With shadows off a shade colour is drawn white whatever the card says: white in both tells nothing.
			if(Full.Equals(TEXT("_ShadowColor"),ESearchCase::IgnoreCase)&&OKHeldNear3(Vector,FLinearColor::White))Is=OKHeldNot;
			How=&LiveMaterialHeld.Add({M,Name},Is);
			if(Is==OKHeldNot)UE_LOG(LogTemp,Display,TEXT("OK live material: %s %s waits for an open (part %d has %s, the card %s)"),*Material,*Full,Index,bVector?*Vector.ToString():*FString::SanitizeFloat(Scalar),*Card.ToString());
		}
		if(*How==OKHeldNot){++Unsure;return;}
		if(OKLiveBodyHold()){++Set;return;}
		if(bScalar)M->SetScalarParameterValue(Name,*How==OKHeldLinear?OKHeldLinearOf(Value.R):Value.R);
		else
		{
			FLinearColor To=Value;
			if(!bColor)
			{
				To=Vector;if(Axis==INDEX_NONE)return;
				To.Component(Axis)=Value.R;
				if(float Was=0;Axis!=3&&M->GetScalarParameterValue(AlphaInfo,Was))To.A=Was;
			}
			else if(*How==OKHeldLinear)To=OKHeldLinearOf(Value);
			M->SetVectorParameterValue(Name,To);
			if(float Was=0;M->GetScalarParameterValue(AlphaInfo,Was))M->SetScalarParameterValue(Alpha,To.A);
		}
		++Set;
	});
	if(Set&&!OKLiveBodyHold())OKSendLiveShown(Asked,AskedAt,TEXT("material"));
	UE_LOG(LogTemp,Verbose,TEXT("OK live material: %s %s in %d materials, %d unsure"),*Material,*Property,Set,Unsure);
	return Set?Set:Unsure?-1:0;
}
