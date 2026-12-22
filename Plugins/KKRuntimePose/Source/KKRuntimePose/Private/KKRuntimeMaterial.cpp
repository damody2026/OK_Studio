#include "KKRuntimeMaterial.h"
#include "UObject/StrongObjectPtr.h"
#include "UObject/ObjectKey.h"
#include "UObject/UObjectIterator.h"
#include "Containers/Ticker.h"
#include "Components/PrimitiveComponent.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "MaterialTypes.h"
#include "KKRuntimeNativeSession.h"
#include "KKRuntimeSharedMaterial.h"
#include "KKRuntimePoseBankTypes.h"
#include "Engine/Texture2D.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "ok_raw_texture.h"
#include "Modules/ModuleManager.h"
#include "Misc/SecureHash.h"
#include "Json.h"
#include "Misc/ScopeLock.h"
#include "Misc/ScopeExit.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/Event.h"
#include "Async/ParallelFor.h"
#include "RHIGlobals.h"
#include "HAL/IConsoleManager.h"
#include "Async/TaskGraphInterfaces.h"
#include "Misc/CoreDelegates.h"
#include "RenderingThread.h"
#include "TextureResource.h"
#include "DeviceProfiles/DeviceProfile.h"
#include "DeviceProfiles/DeviceProfileManager.h"
#include "Engine/TextureLODSettings.h"
#include "ok_texture_filter.h"
#include <atomic>

namespace {
// The decoded image before it is shrunk to OKRuntimeTextureMaxDimension: 16384x16384 BGRA (1 GiB, still within
// TArray's int32 count) at most, held only while its mips are built.
constexpr uint64 OKRuntimeTextureDecodeLimit=16384ull*16384*4;
// The largest runtime texture side actually used: OKRuntimeTextureMaxDimension, or OK_RUNTIME_TEXTURE_MAX=2048 / 4096
// (a measuring arm, 2026-12-04: whether shrinking 2048 sources to 1024 matters on screen). Read once per process.
int32 OKRuntimeTextureMaxSide(){
 static const int32 Side=[]{const FString V=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_RUNTIME_TEXTURE_MAX"));
  const int32 N=V.IsEmpty()?0:FCString::Atoi(*V);const int32 S=(N==2048||N==4096)?N:OKRuntimeTextureMaxDimension;
  UE_LOG(LogTemp,Display,TEXT("OK runtime texture max side %d%s"),S,S!=OKRuntimeTextureMaxDimension?TEXT(" (OK_RUNTIME_TEXTURE_MAX)"):TEXT(""));return S;}();
 return Side;
}
// Immutable prepared pixels only; each card retains its own material bindings.
struct FPreparedTextureCacheEntry {TArray<uint8> Encoded;FKKRuntimePreparedTexture Prepared;uint64 Bytes=0;};
FCriticalSection PreparedTextureCacheLock;
TMap<FString,TSharedPtr<const FPreparedTextureCacheEntry,ESPMode::ThreadSafe>> PreparedTextureCache;
TArray<FString> PreparedTextureCacheOrder;uint64 PreparedTextureCacheBytes=0;
struct FTexturePreparationFlight {
 TArray<uint8> Encoded;FKKRuntimePreparedTexture Prepared;FString Error;
 FEventRef Done{EEventMode::ManualReset};bool Passed=false;
};
TMap<FString,TSharedPtr<FTexturePreparationFlight,ESPMode::ThreadSafe>> TexturePreparationFlights;
uint64 TexturePreparationFlightBytes=0;
TAtomic<uint64> PreparedCacheHits{0},PreparedDecodeJobs{0},PreparedJoinedJobs{0};
// Where a card's material preparation goes, summed over its lanes (so these three can be larger than the capture's
// own wall time, as every "summed over threads" number in Docs/CARD_OPEN_PERF_20261117.md 第三节 is): the SHA1 of
// each texture's encoded bytes, the PNG (or raw) decode, and the mip chain. `OK_LOAD_PROFILE=1` prints them with
// `OK runtime material capture`, which was the biggest piece of a card reader's `texture_prepare_ms` (312 of 350 ms,
// 2026-11-25) with no read-out of its own.
std::atomic<uint64> CaptureHashNs{0},CaptureDecodeNs{0},CaptureMipNs{0},CaptureHashBytes{0},CaptureTexels{0};
struct FCapturePhase {
 std::atomic<uint64>& Into;const double Began=FPlatformTime::Seconds();
 explicit FCapturePhase(std::atomic<uint64>& Into):Into(Into){}
 ~FCapturePhase(){Into.fetch_add(uint64((FPlatformTime::Seconds()-Began)*1e9),std::memory_order_relaxed);}
};
FString PreparedTextureKey(const FString& Hash,const FKKRuntimeTextureSettings& S){return FString::Printf(TEXT("mips-v4:%s:%d:%d:%d:%d:%d"),*Hash,S.Filter,S.WrapU,S.WrapV,int32(S.SRGB),int32(S.EncodedMips));}
TSharedPtr<const FPreparedTextureCacheEntry,ESPMode::ThreadSafe> FindPreparedTexture(const FString& Key,const uint8* Bytes,int32 Length){FScopeLock Lock(&PreparedTextureCacheLock);const auto Found=PreparedTextureCache.FindRef(Key);return Found&&Found->Encoded.Num()==Length&&!FMemory::Memcmp(Found->Encoded.GetData(),Bytes,Length)?Found:TSharedPtr<const FPreparedTextureCacheEntry,ESPMode::ThreadSafe>{};}
void StorePreparedTexture(const FString& Key,const uint8* Bytes,int32 Length,const FKKRuntimePreparedTexture& T){auto Entry=MakeShared<FPreparedTextureCacheEntry,ESPMode::ThreadSafe>();Entry->Encoded.Append(Bytes,Length);Entry->Prepared=T;Entry->Bytes=Entry->Encoded.GetAllocatedSize();for(const auto& M:T.Mips)Entry->Bytes+=M.BGRA.GetAllocatedSize();constexpr uint64 Limit=256ull*1024*1024;if(Entry->Bytes>Limit)return;FScopeLock Lock(&PreparedTextureCacheLock);if(PreparedTextureCache.Contains(Key))return;while(PreparedTextureCacheBytes+Entry->Bytes>Limit&&!PreparedTextureCacheOrder.IsEmpty()){const FString Old=PreparedTextureCacheOrder[0];PreparedTextureCacheOrder.RemoveAt(0);if(auto Previous=PreparedTextureCache.FindRef(Old))PreparedTextureCacheBytes-=Previous->Bytes;PreparedTextureCache.Remove(Old);}PreparedTextureCacheBytes+=Entry->Bytes;PreparedTextureCacheOrder.Add(Key);PreparedTextureCache.Add(Key,Entry);}
const TArray<double>& SRGBToLinearTable(){
 static const TArray<double> L=[](){TArray<double> T;for(int32 I=0;I<256;++I)T.Add(FLinearColor::FromSRGBColor(FColor(I,I,I,255)).R);return T;}();
 return L;
}
/// OK_SLOW_MIPS=1: every mip step takes the general box below, as before 2026-11-25. The A/B switch and the way back.
/// The override is the test's (`OKForceSlowRuntimeMips`), so one process can compare the two.
std::atomic<int32> SlowMipsOverride{-1};
bool SlowMips(){
 const int32 Forced=SlowMipsOverride.load(std::memory_order_relaxed);
 if(Forced>=0)return Forced!=0;
 static const bool On=[]{return !FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SLOW_MIPS")).IsEmpty();}();
 return On;
}
/// One output pixel's channels, already divided by the box's area, written out. Shared by both paths below so they
/// cannot drift.
FORCEINLINE void WriteResizedPixel(uint8* Out,const double Mean[4],bool Decode){
 if(Decode){
  // Convert the three independent color channels once. Repeating a full RGB
  // conversion for each channel produces the same bytes with triple the work.
  const FColor Color=FLinearColor(Mean[2],Mean[1],Mean[0],1).ToFColorSRGB();
  Out[0]=Color.B;Out[1]=Color.G;Out[2]=Color.R;
 }else for(int32 C=0;C<3;++C)Out[C]=uint8(FMath::Clamp(FMath::FloorToInt(Mean[C]*255.+1e-7),0,255));
 Out[3]=uint8(FMath::Clamp(FMath::FloorToInt(Mean[3]*255.+1e-7),0,255));
}
/// The sRGB byte of a linear value, exactly as `FLinearColor::ToFColorSRGB` gives it, from the 255 values where that
/// byte changes (found once, by bisection of the engine's own function) instead of a conversion per channel.
struct FLinearToSRGBByte{
 float From[257];uint8 Near[4097];bool bKeepsBytes=true;
 static uint8 Engine(float V){return FLinearColor(V,V,V,1).ToFColorSRGB().R;}
 FLinearToSRGBByte(){
  From[0]=-1.f;From[256]=2.f;
  for(int32 B=1;B<256;++B){
   uint32 Low=0,High=0x3f800000u; // the bits of 0.f and 1.f: between them, larger bits are larger floats
   while(Low<High){const uint32 Mid=Low+(High-Low)/2;float V;FMemory::Memcpy(&V,&Mid,4);if(Engine(V)>=B)High=Mid;else Low=Mid+1;}
   FMemory::Memcpy(&From[B],&Low,4);}
  for(int32 I=0;I<=4096;++I)Near[I]=Engine(float(I)/4096.f);
  for(int32 I=0;I<256;++I)bKeepsBytes&=(*this)(float(SRGBToLinearTable()[I]))==I;
 }
 FORCEINLINE uint8 operator()(float V)const{
  int32 B=Near[FMath::Clamp(int32(V*4096.f),0,4096)];
  while(B>0&&V<From[B])--B;
  while(V>=From[B+1])++B;
  return uint8(B);}
};
const FLinearToSRGBByte& LinearToSRGBByte(){static const FLinearToSRGBByte T;return T;}
/// The first step of a picture larger than `OKRuntimeTextureMaxSide` (1024 in the reader): 4096 to 1024 is one box of
/// 4x4, not two of 2x2, so it went through the general box and was nearly all of the mip time (秋无际's 502 Mtexel,
/// 2.3 s over the lanes; 2026-12-22). Every box is whole texels of weight 1 and a power of two of them.
void ResizeWholeBoxes(const FKKRuntimeTextureMip& A,FKKRuntimeTextureMip& B,int32 KX,int32 KY,bool Decode){
 const uint32 Shift=FMath::FloorLog2(uint32(KX))+FMath::FloorLog2(uint32(KY));const double InvArea=1./double(1ull<<Shift);
 const double* Linear=SRGBToLinearTable().GetData();const FLinearToSRGBByte& Byte=LinearToSRGBByte();
 const int64 Row=int64(A.Width)*4;
 for(int32 Y=0;Y<B.Height;++Y){
  const uint8* Rows=A.BGRA.GetData()+int64(Y)*KY*Row;uint8* Out=B.BGRA.GetData()+int64(Y)*B.Width*4;
  for(int32 X=0;X<B.Width;++X,Out+=4){
   const uint8* Box=Rows+int64(X)*KX*4;
   uint32 First;FMemory::Memcpy(&First,Box,4);bool Flat=Byte.bKeepsBytes;
   for(int32 J=0;J<KY&&Flat;++J){const uint8* P=Box+J*Row;uint32 Differs=0;
    for(int32 I=0;I<KX;++I){uint32 T;FMemory::Memcpy(&T,P+I*4,4);Differs|=T^First;}
    Flat=Differs==0;}
   if(Flat){FMemory::Memcpy(Out,&First,4);continue;}
   if(Decode){
    double S0=0,S1=0,S2=0;uint64 Alpha=0;
    for(int32 J=0;J<KY;++J){const uint8* P=Box+J*Row;for(int32 I=0;I<KX;++I,P+=4){S0+=Linear[P[0]];S1+=Linear[P[1]];S2+=Linear[P[2]];Alpha+=P[3];}}
    Out[0]=Byte(float(S0*InvArea));Out[1]=Byte(float(S1*InvArea));Out[2]=Byte(float(S2*InvArea));Out[3]=uint8(Alpha>>Shift);
   }else{
    uint64 S[4]={};
    for(int32 J=0;J<KY;++J){const uint8* P=Box+J*Row;for(int32 I=0;I<KX;++I,P+=4)for(int32 C=0;C<4;++C)S[C]+=P[C];}
    for(int32 C=0;C<4;++C)Out[C]=uint8(S[C]>>Shift);
   }
  }
 }
}
/// A step whose box lands on whole source texels: each axis shrinks by exactly 1 or 2, so every covered texel has
/// weight 1 and the area is that product. Every step of a mip chain with even dimensions is one of these, and it is
/// where a card's time goes (a 2048² chain is ~5.6 M output pixels, and the general box spends four double divisions
/// and eight min/max per pixel to arrive at those same ones and twos). The sums are accumulated in the same order
/// with the same values, so the bytes are the general box's own -- `OKRuntimeMipsMatchTheReferenceResize` pins that.
FKKRuntimeTextureMip ResizeAligned(const FKKRuntimeTextureMip& A,int32 Width,int32 Height,int32 KX,int32 KY,bool Decode){
 const TArray<double>& SRGBToLinear=SRGBToLinearTable();
 FKKRuntimeTextureMip B;B.Width=Width;B.Height=Height;B.BGRA.SetNumUninitialized(B.Width*B.Height*4);
 if(KX>2||KY>2){ResizeWholeBoxes(A,B,KX,KY,Decode);return B;}
 // The area is 1, 2 or 4. A channel kept as it is encoded averages in integers: `floor(sum/area/255*255+1e-7)` is the
 // sum shifted, for every sum there is. A linear average is taken in doubles in the same order as the general box,
 // and its byte read from the table above. (2026-12-22: 秋无际's 502 Mtexel, 2.6 s of mip chains over the lanes.)
 const int32 Shift=(KX==2?1:0)+(KY==2?1:0);const double InvArea=1./double(1<<Shift);
 const double* Linear=SRGBToLinear.GetData();const FLinearToSRGBByte& Byte=LinearToSRGBByte();
 const int32 DX=KX==2?4:0;
 for(int32 Y=0;Y<Height;++Y){
  const uint8* R0=A.BGRA.GetData()+int64(Y*KY)*A.Width*4;const uint8* R1=KY==2?R0+int64(A.Width)*4:R0;
  uint8* Out=B.BGRA.GetData()+int64(Y)*Width*4;
  for(int32 X=0;X<Width;++X,Out+=4){
   const uint8* P=R0+int64(X)*KX*4;const uint8* Q=R1+int64(X)*KX*4;
   if(KX==2&&KY==2){
    // Four equal texels average to themselves (`bKeepsBytes`: for every byte): most of a large garment picture.
    uint32 T[4];FMemory::Memcpy(T,P,8);FMemory::Memcpy(T+2,Q,8);
    if(Byte.bKeepsBytes&&((T[0]^T[1])|(T[0]^T[2])|(T[0]^T[3]))==0){FMemory::Memcpy(Out,T,4);continue;}
    if(Decode)for(int32 C=0;C<3;++C)Out[C]=Byte(float((((Linear[P[C]]+Linear[P[C+4]])+Linear[Q[C]])+Linear[Q[C+4]])*InvArea));
    else for(int32 C=0;C<3;++C)Out[C]=uint8((uint32(P[C])+P[C+4]+Q[C]+Q[C+4])>>2);
    Out[3]=uint8((uint32(P[3])+P[7]+Q[3]+Q[7])>>2);
   }else{
    const uint8* S=KY==2?Q:P+DX;const bool Two=Shift==1;
    for(int32 C=0;C<4;++C){
     if(C<3&&Decode)Out[C]=Byte(float((Two?Linear[P[C]]+Linear[S[C]]:Linear[P[C]])*InvArea));
     else Out[C]=uint8((uint32(P[C])+(Two?S[C]:0))>>Shift);}
   }
  }
 }
 return B;
}
}
void OKRuntimeMipSampleRange(int32 Index,int32 SourceSide,int32 TargetSide,int32& Begin,int32& End)
{
	// `(a+b-1)/b` is the ceiling in integers. With `Index < TargetSide`, `(Index+1)*SourceSide <= TargetSide*SourceSide`,
	// so `End <= SourceSide` holds whatever the compiler does to the doubles the weights are still taken from.
	Begin=int32(int64(Index)*int64(SourceSide)/int64(TargetSide));
	End=int32((int64(Index+1)*int64(SourceSide)+int64(TargetSide)-1)/int64(TargetSide));
	if(End<=Begin)End=Begin+1; // a 1xN step down from a single texel still samples that one texel
}
namespace {
FKKRuntimeTextureMip ResizeGeneral(const FKKRuntimeTextureMip& A,const FKKRuntimeTextureSettings& S,int32 Width,int32 Height){
 const TArray<double>& SRGBToLinear=SRGBToLinearTable();
 FKKRuntimeTextureMip B;B.Width=Width;B.Height=Height;B.BGRA.SetNumUninitialized(B.Width*B.Height*4);
 for(int32 Y=0;Y<B.Height;++Y)for(int32 X=0;X<B.Width;++X){
  // Area box filter covers all texels, including odd dimensions and 1xN.
  const double X0=double(X)*A.Width/B.Width,X1=double(X+1)*A.Width/B.Width,Y0=double(Y)*A.Height/B.Height,Y1=double(Y+1)*A.Height/B.Height;
  double Sum[4]={};const double Area=(X1-X0)*(Y1-Y0);
  // **Which texels the box covers is counted in integers, not read off these doubles.** `(X+1)*A.Width/B.Width`
  // is exactly `A.Width` for the last column in strict IEEE, so `CeilToInt` gave `A.Width` and the loop stopped in
  // time -- but this module is built `/fp:fast`, and the shipped build does not divide: disassembling the staged
  // 1217d binary shows one `divsd` per axis computing `1/B.Width` outside the loop and then `mulsd` for X0 and X1
  // (same for Y). `1/187` and `1/93` are not exact, so that product can land a bit above the integer, `CeilToInt`
  // says `A.Width+1`, and the last column of the last row reads at `((A.Height-1)*A.Width+A.Width)*4`, which is
  // `A.Width*A.Height*4` -- exactly the array's length. That is the crash of 2026-12-17 (`Array index out of
  // bounds: 280500 into an array of size 280500`, 375*187*4 = 280500, Background Worker, packaged reader, opening
  // `遐蝶C1 By_Makise`). The integer ceiling `(a+b-1)/b` cannot exceed the source side whatever the compiler does
  // with the doubles. The weights below still come from X0/X1/Y0/Y1, so the bytes written are the ones this
  // resize has always written (`OKRuntimeMipsMatchTheReferenceResize` pins that, and
  // `MipSampleRangeStaysInsideTheSource` pins the range itself).
  int32 SY0=0,SY1=0,SX0=0,SX1=0;
  OKRuntimeMipSampleRange(Y,A.Height,B.Height,SY0,SY1);
  OKRuntimeMipSampleRange(X,A.Width,B.Width,SX0,SX1);
  for(int32 SY=SY0;SY<SY1;++SY)for(int32 SX=SX0;SX<SX1;++SX){
   const double Weight=(FMath::Min(X1,double(SX+1))-FMath::Max(X0,double(SX)))*(FMath::Min(Y1,double(SY+1))-FMath::Max(Y0,double(SY)));
   for(int32 C=0;C<4;++C){const uint8 V=A.BGRA[(SY*A.Width+SX)*4+C];Sum[C]+=Weight*(C<3&&S.SRGB&&!S.EncodedMips?SRGBToLinear[V]:double(V)/255.);}
  }
  const double Mean[4]={Sum[0]/Area,Sum[1]/Area,Sum[2]/Area,Sum[3]/Area};
  WriteResizedPixel(&B.BGRA[(Y*B.Width+X)*4],Mean,S.SRGB&&!S.EncodedMips);
 }return B;
}
/// **A mip whose bytes do not match its own size cannot be sampled**, and reading it is how the card reader died
/// on 2026-12-17: `Array index out of bounds: 280500 into an array of size 280500` on a Background Worker, in this
/// file, opening `遐蝶C1 By_Makise` in the packaged reader -- the index was exactly the length, so the read was one
/// whole texel past a 375x187 source (70,125 texels). The sampling arithmetic itself was cleared: the same
/// `CeilToInt((X+1)*A.Width/B.Width)` walked over every size a mip chain reaches (sides 1..4096, five aspect
/// ratios, the clamp step and every halving, 194,635 steps) without once leaving the source, in Lua and again in
/// MSVC with this build's own `/fp:fast /O2`. So the input is what is wrong, and a reader that takes the whole
/// program down over one texture is the worse half of that: the user's rule is that a missing piece is missing and
/// the character still comes out.
bool MipMatchesItsOwnSize(const FKKRuntimeTextureMip& M)

{
	return M.Width>0&&M.Height>0&&int64(M.Width)*int64(M.Height)*4==int64(M.BGRA.Num());
}

/// How many levels of the chain being built on THIS thread took the general area box. The crash of 2026-12-17 was
/// in that box, so this is the only honest way to say which textures are of that class: the condition is "a side is
/// neither the target nor twice it", and no rule about powers of two captures it (1000 -> 500 halves evenly;
/// 375 -> 187 does not). A texture is built on one thread, so a thread-local count is exact without a lock.
/// Read beside `OK_LOG_PNG_SIZE`'s line; `OKBuildRuntimeTextureMips` clears it when a chain starts.
thread_local int32 GGeneralBoxLevels=0;

FKKRuntimeTextureMip Resize(const FKKRuntimeTextureMip& A,const FKKRuntimeTextureSettings& S,int32 Width,int32 Height){
 // How many whole source texels one of the target's takes, when that is a power of two (0: the general box).
 auto Whole=[](int32 From,int32 To){const int32 K=To>0?From/To:0;return K>0&&K<=256&&To*K==From&&FMath::IsPowerOfTwo(K)?K:0;};
 const int32 KX=Whole(A.Width,Width),KY=Whole(A.Height,Height);
 if(KX&&KY&&!SlowMips())return ResizeAligned(A,Width,Height,KX,KY,S.SRGB&&!S.EncodedMips);
 ++GGeneralBoxLevels;
 return ResizeGeneral(A,S,Width,Height);
}
}

bool OKDecodePngFast(const uint8* Bytes,int32 Length,TArray<uint8>& BGRA,int32& Width,int32& Height){
 // OK_UE_PNG=1: the engine's image wrapper for every PNG, as before 2026-12-22 (the A/B switch and the way back).
 static const bool bEngine=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_UE_PNG"))==TEXT("1");
 // An 8-bit RGBA PNG only (IHDR: size at 16, depth at 24, colour type at 25, interlace at 28): what a session writes.
 if(bEngine||Length<33||Bytes[0]!=0x89||Bytes[1]!='P'||Bytes[24]!=8||Bytes[25]!=6||Bytes[28]!=0)return false;
 const uint32 W=(uint32(Bytes[16])<<24)|(uint32(Bytes[17])<<16)|(uint32(Bytes[18])<<8)|Bytes[19],H=(uint32(Bytes[20])<<24)|(uint32(Bytes[21])<<16)|(uint32(Bytes[22])<<8)|Bytes[23];
 if(!W||!H||uint64(W)*H*4>OKRuntimeTextureDecodeLimit||uint64(W)*H*4>uint64(MAX_int32))return false;
 BGRA.SetNumUninitialized(int32(W*H*4));
 if(ok_decode_png_bgra(Bytes,Length,BGRA.GetData(),BGRA.Num())!=1){BGRA.Reset();return false;}
 Width=int32(W);Height=int32(H);return true;
}
void OKForceSlowRuntimeMips(bool bSlow){SlowMipsOverride.store(bSlow?1:0,std::memory_order_relaxed);}
void OKResetSlowRuntimeMipsOverride(){SlowMipsOverride.store(-1,std::memory_order_relaxed);}

bool OKBuildRuntimeTextureMips(TArray<uint8> BGRA,int32 Width,int32 Height,const FKKRuntimeTextureSettings& Settings,TArray<FKKRuntimeTextureMip>& Out,FString& Error){
 if(Width<=0||Height<=0||int64(Width)*Height*4!=BGRA.Num()||uint64(BGRA.Num())>OKRuntimeTextureDecodeLimit){Error=TEXT("Invalid runtime texture source pixels");return false;}
 GGeneralBoxLevels=0;
 FKKRuntimeTextureMip M;M.Width=Width;M.Height=Height;M.BGRA=MoveTemp(BGRA);
 int32 TargetWidth=Width,TargetHeight=Height;const int32 MaxSide=OKRuntimeTextureMaxSide();while(TargetWidth>MaxSide||TargetHeight>MaxSide){TargetWidth=FMath::Max(1,TargetWidth/2);TargetHeight=FMath::Max(1,TargetHeight/2);}
 // Every level is checked, not only the one that came in: the crash read past a level the chain itself had made,
 // so a chain that drifts is caught where it drifts and says which step, instead of taking the reader down.
 auto Step=[&Settings,&Error](const FKKRuntimeTextureMip& From,int32 W,int32 H,FKKRuntimeTextureMip& Out)->bool{
  if(!MipMatchesItsOwnSize(From)){
   Error=FString::Printf(TEXT("Runtime mip %dx%d carries %d byte(s), not the %lld its size needs; not sampling it (step to %dx%d)"),
    From.Width,From.Height,From.BGRA.Num(),int64(From.Width)*int64(From.Height)*4,W,H);
   UE_LOG(LogTemp,Warning,TEXT("OK runtime texture: %s"),*Error);
   return false;}
  Out=Resize(From,Settings,W,H);
  return true;};
 if(TargetWidth!=Width||TargetHeight!=Height){FKKRuntimeTextureMip R;if(!Step(M,TargetWidth,TargetHeight,R))return false;M=MoveTemp(R);}
 TArray<FKKRuntimeTextureMip> Mips;Mips.Add(MoveTemp(M));
 while(Mips.Last().Width>1||Mips.Last().Height>1){
  FKKRuntimeTextureMip R;
  if(!Step(Mips.Last(),FMath::Max(1,Mips.Last().Width/2),FMath::Max(1,Mips.Last().Height/2),R))return false;
  Mips.Add(MoveTemp(R));}
 // The loop above is the old one-liner with the check in front of each step; the steps and their sizes are the same:
 //   while(Mips.Last().Width>1||Mips.Last().Height>1)Mips.Add(Resize(Mips.Last(),Settings,FMath::Max(1,Mips.Last().Width/2),FMath::Max(1,Mips.Last().Height/2)));
 Out=MoveTemp(Mips);Error.Reset();return true;
}

namespace {
FString RuntimeTextureIdentity(const FKKRuntimePreparedTexture& T);
bool PrepareSharedRuntimeTexture(const FString& Key,const FString& Hash,const uint8* Bytes,int32 Length,const FKKRuntimeTextureSettings& Settings,FKKRuntimePreparedTexture& Out,FString& Error){
 if(const auto Cached=FindPreparedTexture(Key,Bytes,Length)){++PreparedCacheHits;Out=Cached->Prepared;return true;}
 TSharedPtr<FTexturePreparationFlight,ESPMode::ThreadSafe> Flight;bool Owner=false,Registered=false;
 {
  FScopeLock Lock(&PreparedTextureCacheLock);
  // Recheck under the same lock as in-flight registration, so a just-published
  // immutable result cannot be redundantly decoded by another worker.
  const auto Cached=PreparedTextureCache.FindRef(Key);
  if(Cached&&Cached->Encoded.Num()==Length&&!FMemory::Memcmp(Cached->Encoded.GetData(),Bytes,Length)){++PreparedCacheHits;Out=Cached->Prepared;return true;}
  Flight=TexturePreparationFlights.FindRef(Key);
  if(Flight&&(Flight->Encoded.Num()!=Length||FMemory::Memcmp(Flight->Encoded.GetData(),Bytes,Length)))Flight.Reset();
  if(!Flight){Owner=true;Flight=MakeShared<FTexturePreparationFlight,ESPMode::ThreadSafe>();
   // Bound retained encoded input as well as the completed cache. Hash collisions
   // and budget pressure decode independently; they never share wrong pixels.
   const uint64 RetainedBytes=uint64(DefaultCalculateSlackReserve(Length,1,true));
   if(!TexturePreparationFlights.Contains(Key)&&RetainedBytes<=256ull*1024*1024&&TexturePreparationFlightBytes<=256ull*1024*1024-RetainedBytes){Flight->Encoded.Reserve(Length);Flight->Encoded.Append(Bytes,Length);TexturePreparationFlightBytes+=Flight->Encoded.GetAllocatedSize();TexturePreparationFlights.Add(Key,Flight);Registered=true;}
  }
 }
 if(!Owner){++PreparedJoinedJobs;if(!Flight->Done->Wait(60000)){Error=TEXT("Shared runtime texture preparation timed out");return false;}if(!Flight->Passed){Error=Flight->Error;return false;}Out=Flight->Prepared;Error.Reset();return true;}
 ON_SCOPE_EXIT{
  if(!Flight->Passed)Flight->Error=Error;
  {FScopeLock Lock(&PreparedTextureCacheLock);if(Registered&&TexturePreparationFlights.FindRef(Key)==Flight){TexturePreparationFlightBytes-=Flight->Encoded.GetAllocatedSize();TexturePreparationFlights.Remove(Key);}Flight->Done->Trigger();}
 };
 ++PreparedDecodeJobs;FKKRuntimeTextureMip M;int32 Width=0,Height=0;
 const double DecodeBegan=FPlatformTime::Seconds();
 // PNG, or ok-extract's raw LZ4 container (OK_RAW_TEXTURES=1).
 if(OKIsRawTexture(Bytes,Length)){if(!OKDecodeRawTexture(Bytes,Length,M.BGRA,Width,Height)){Error=TEXT("Runtime raw texture invalid");return false;}}
 else if(OKDecodePngFast(Bytes,Length,M.BGRA,Width,Height)){}
 else{
 // A worker still preparing when the game quits finds the image module already unloaded: it stops, the scene is gone.
 auto* Images=IsEngineExitRequested()?nullptr:FModuleManager::GetModulePtr<IImageWrapperModule>(TEXT("ImageWrapper"));
 if(!Images){Error=TEXT("Runtime texture preparation stopped: the game is quitting");return false;}
 auto W=Images->CreateImageWrapper(EImageFormat::PNG);if(!W||!W->SetCompressed(Bytes,Length)){Error=TEXT("Runtime PNG decode header failed");return false;}
 // Decoding takes up to OKRuntimeTextureDecodeLimit; OKBuildRuntimeTextureMips then shrinks anything over
 // OKRuntimeTextureMaxDimension, so a mod's 8192x8192 sheet costs a moment, not the whole character.
 Width=W->GetWidth();Height=W->GetHeight();if(Width<=0||Height<=0||uint64(Width)*Height*4>OKRuntimeTextureDecodeLimit){Error=TEXT("Runtime PNG decoded size exceeds budget");return false;}
 // A grayscale PNG is one value per pixel: every colour channel gets it, explicitly rather than through the
 // wrapper's BGRA conversion.
 if(W->GetFormat()==ERGBFormat::Gray){TArray<uint8> Gray;if(!W->GetRaw(ERGBFormat::Gray,8,Gray)||uint64(Gray.Num())!=uint64(Width)*Height){Error=TEXT("Runtime PNG gray pixels invalid");return false;}
  M.BGRA.SetNumUninitialized(Gray.Num()*4);for(int32 I=0;I<Gray.Num();++I){uint8* P=&M.BGRA[I*4];P[0]=P[1]=P[2]=Gray[I];P[3]=255;}}
 else if(!W->GetRaw(ERGBFormat::BGRA,8,M.BGRA)||uint64(M.BGRA.Num())!=uint64(Width)*Height*4){Error=TEXT("Runtime PNG pixels invalid");return false;}
 }
 if(uint64(Width)*Height*4>OKRuntimeTextureDecodeLimit){Error=TEXT("Runtime PNG decoded size exceeds budget");return false;}
 M.Width=Width;M.Height=Height;
 CaptureTexels.fetch_add(uint64(Width)*uint64(Height),std::memory_order_relaxed);
 CaptureDecodeNs.fetch_add(uint64((FPlatformTime::Seconds()-DecodeBegan)*1e9),std::memory_order_relaxed);
 auto& T=Flight->Prepared;T.SourceHash=Hash;T.Settings=Settings;T.SourceWidth=Width;T.SourceHeight=Height;
 {FCapturePhase MipPhase(CaptureMipNs);
  if(!OKBuildRuntimeTextureMips(MoveTemp(M.BGRA),Width,Height,Settings,T.Mips,Error))return false;}
 // OK_LOG_PNG_SIZE=1: what came in (the PNG's IHDR, or the raw container's size) beside the top level built from it,
 // and that top level's FNV -- the mip0_fnv ok.Debug.DumpPartMaterial prints for the texture made from it.
 static const bool bLogPngSize=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOG_PNG_SIZE"))==TEXT("1");
 if(bLogPngSize&&T.Mips.Num()){
  const bool bPng=Length>=24&&Bytes[0]==0x89&&Bytes[1]=='P'&&Bytes[2]=='N'&&Bytes[3]=='G';
  const int32 IW=bPng?int32((Bytes[16]<<24)|(Bytes[17]<<16)|(Bytes[18]<<8)|Bytes[19]):-1,IH=bPng?int32((Bytes[20]<<24)|(Bytes[21]<<16)|(Bytes[22]<<8)|Bytes[23]):-1;
  uint64 H=14695981039346656037ull;for(const uint8 C:T.Mips[0].BGRA){H^=C;H*=1099511628211ull;}
  // general_box_levels: how many levels took the area box -- the class the 2026-12-17 crash was in. Said outright
  // instead of left to be guessed from the dimensions (see GGeneralBoxLevels).
  UE_LOG(LogTemp,Display,TEXT("OK runtime texture size: in=%s decoded=%dx%d top=%dx%d srgb=%d encoded_mips=%d bytes=%d top_fnv=%016llx general_box_levels=%d %s"),
   bPng?*FString::Printf(TEXT("%dx%d"),IW,IH):TEXT("raw"),Width,Height,T.Mips[0].Width,T.Mips[0].Height,Settings.SRGB?1:0,Settings.EncodedMips?1:0,Length,H,
   GGeneralBoxLevels,
   (T.Mips[0].Width!=Width||T.Mips[0].Height!=Height)?TEXT("RESIZED"):TEXT("same"));
 }
 T.PixelIdentity=RuntimeTextureIdentity(T);
 StorePreparedTexture(Key,Bytes,Length,T);Flight->Passed=true;Out=T;Error.Reset();return true;
}
}

bool OKForgeAlphaOutlineClipped(float Outline){
 static const bool bOn=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_ALPHA_OUTLINE_CLIP"))!=TEXT("0");
 return bOn&&Outline>.5f;
}
static bool OKForgeAlphaOutlineClipped(const TSharedPtr<FJsonObject>& Metadata){
 const TSharedPtr<FJsonObject>* Mat=nullptr;const TSharedPtr<FJsonObject>* Floats=nullptr;double Outline=0;
 return Metadata&&Metadata->TryGetObjectField(TEXT("material"),Mat)&&(*Mat)->TryGetObjectField(TEXT("floats"),Floats)
  &&(*Floats)->TryGetNumberField(TEXT("_outline"),Outline)&&OKForgeAlphaOutlineClipped(float(Outline));
}

// A part's runtime material description (source metadata and the card-resolved values), without its textures.
static bool DescribePart(OkSession* Session,const OkMeshView& V,int32 NativePart,FKKRuntimeMaterialPart& P,TSharedPtr<FJsonObject>& Metadata,FString& Error){
 auto Fail=[&](const FString& Why){Error=Why;return false;};
 P=FKKRuntimeMaterialPart();P.NativePart=NativePart;P.Name=UTF8_TO_TCHAR(V.name?V.name:"");P.Role=UTF8_TO_TCHAR(V.role?V.role:"");P.Blend=UTF8_TO_TCHAR(V.blend?V.blend:"");P.ShaderKind=V.shader_kind;P.Unlit=V.unlit;P.ItemDraw=V.item_draw;P.EyeDraw=V.eye_draw;P.Outline=ok_part_outline_enabled(Session,NativePart)==1;
 // Only the opaque / clothes-colour / item-alpha families (kinds 2, 3, 9) gate their outline pass with _OUTLINE_ON;
 // the others (hair, Forge main_item with its _LineWidthS, ...) always draw it, as the card reader's own graph does
 // (KKPreviewActor bOutlinable). Their legacy materials need not serialize the keyword.
 if(P.ShaderKind!=2&&P.ShaderKind!=3&&P.ShaderKind!=9)P.Outline=true;
 const int32 Size=ok_part_material_metadata(Session,NativePart,nullptr,0);if(Size<=0||Size>1024*1024)return Fail(TEXT("Runtime material metadata size invalid"));
 TArray<uint8> Json;Json.SetNumZeroed(Size+1);if(ok_part_material_metadata(Session,NativePart,Json.GetData(),Size)!=Size)return Fail(TEXT("Runtime material metadata copy failed"));P.SourceMetadataJson=UTF8_TO_TCHAR(reinterpret_cast<const char*>(Json.GetData()));
 if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(P.SourceMetadataJson),Metadata)||Metadata->GetIntegerField(TEXT("schema"))!=1)return Fail(TEXT("Runtime material metadata schema invalid"));
 {const TSharedPtr<FJsonObject>* MatObj=nullptr;FString MatShader;if(Metadata->TryGetObjectField(TEXT("material"),MatObj)&&(*MatObj)->TryGetStringField(TEXT("shader"),MatShader)){
  if(MatShader.StartsWith(TEXT("KKUTS"),ESearchCase::IgnoreCase)){
   if(MatShader.Equals(TEXT("KKUTSalpha"),ESearchCase::IgnoreCase)||MatShader.Equals(TEXT("KKUTSalpha_Tess"),ESearchCase::IgnoreCase)||MatShader.Equals(TEXT("KKUTSeye"),ESearchCase::IgnoreCase)||MatShader.Equals(TEXT("KKUTSeyew"),ESearchCase::IgnoreCase))P.Outline=false;
   else{const TSharedPtr<FJsonObject>* MatFloats=nullptr;double Adj=3;if((*MatObj)->TryGetObjectField(TEXT("floats"),MatFloats)&&((*MatFloats)->TryGetNumberField(TEXT("_OutlineAdjust"),Adj)||(*MatFloats)->TryGetNumberField(TEXT("_outlineadjust"),Adj))&&Adj<=0)P.Outline=false;if(V.line_width<=0)P.Outline=false;}
  }else if(MatShader.StartsWith(TEXT("KKUSS"),ESearchCase::IgnoreCase)){
   if(MatShader.Equals(TEXT("KKUSSitem"),ESearchCase::IgnoreCase)||MatShader.Equals(TEXT("KKUSSalpha"),ESearchCase::IgnoreCase))P.Outline=false;
   else if(V.line_width<=0)P.Outline=false;
  }
 }}
 auto Scalar=[&](const TCHAR* N,float F){P.Values.Add(N,FVector4f(F,0,0,0));};auto Vec=[&](const TCHAR* N,const float* F){P.Values.Add(N,FVector4f(F[0],F[1],F[2],F[3]));};
 if(V.eye_draw)Scalar(TEXT("_OKEyeUVPrepared"),V.eye_sample_uvs&&V.uv2&&V.uv3?1.f:0.f);if(V.eye_draw==1||V.eye_draw==2)Scalar(TEXT("_OKEyeExpressionUVPrepared"),ok_part_eye_expression_uvs(Session,NativePart,nullptr,0)==V.n_verts?1.f:0.f);
 Scalar(TEXT("_ShadowDepth"),V.shadow_depth);Scalar(TEXT("_LineWidth"),V.line_width);Scalar(TEXT("_LineDepth"),V.line_depth);Scalar(TEXT("_VerticalShift"),V.kano_ver_shift);
 Scalar(TEXT("_ShadowExtend"),V.shadow_extend);Scalar(TEXT("_ShadowExtendAnother"),V.shadow_extend_another);Scalar(TEXT("_NormalDetailScale"),V.normal_detail_scale);Scalar(TEXT("_FaceNormal"),V.face_normal);Scalar(TEXT("_FaceShadow"),V.face_shadow);Scalar(TEXT("_LineTexOn"),V.line_tex_on);
 Scalar(TEXT("_SpecularHeight"),V.spec_height);Scalar(TEXT("_SpecularPower"),V.specular_power);Scalar(TEXT("_SpecularPowerNail"),V.specular_power_nail);Scalar(TEXT("_NoTexSpecular"),V.no_tex_specular);Scalar(TEXT("_Metallic"),V.metallic);Scalar(TEXT("_Smoothness"),V.smoothness);
 Scalar(TEXT("_NipSize"),V.nip_size);Scalar(TEXT("_NipSpecular"),V.nip_specular);Scalar(TEXT("_NipToggle"),V.nip_toggle);Scalar(TEXT("_Tex1Mask"),V.tex1_mask);Scalar(TEXT("_SkinLineWidth"),V.skin_line_width);Scalar(TEXT("_EyeHighlight"),V.eye_highlight);
 Vec(TEXT("_OverColor1"),V.overcolor);Vec(TEXT("_OverColor2"),V.overcolor2);Vec(TEXT("_ShadowColor"),V.shadow_color);Vec(TEXT("_LineColor"),V.line_color);Vec(TEXT("_SpecularColor"),V.specular_color);Vec(TEXT("_EyeColor"),V.eye_color);
 Vec(TEXT("_MainTex_ST"),V.main_tex_st);Vec(TEXT("_AlphaMask_ST"),V.alpha_mask_st);Vec(TEXT("_NormalMap_ST"),V.normal_map_st);Vec(TEXT("_NormalMask_ST"),V.normal_mask_st);Vec(TEXT("_DetailMask_ST"),V.detail_mask_st);Vec(TEXT("_LineMask_ST"),V.line_mask_st);Vec(TEXT("_HairGloss_ST"),V.hair_gloss_st);Vec(TEXT("_NormalDetail_ST"),V.normal_detail_st);Vec(TEXT("_ColorMask_ST"),V.color_mask_st);Vec(TEXT("_Texcoord2_ST"),V.texcoord2_st);Vec(TEXT("_Texcoord3_ST"),V.texcoord3_st);
 for(int32 I=0;I<4;++I)Vec(*FString::Printf(TEXT("_ItemColor%d"),I),V.item_colors[I]);for(int32 I=0;I<2;++I)Vec(*FString::Printf(TEXT("_EyeLayerColor%d"),I),V.eye_colors[I]);P.Values.Add(TEXT("_EyeRotations"),FVector4f(V.eye_rotations[0],V.eye_rotations[1],V.eye_rotations[2],0));
 if(P.ShaderKind==11&&OKForgeAlphaOutlineClipped(Metadata))P.Outline=false;
 Error.Reset();return true;
}
bool OKDescribeRuntimeMaterialPart(OkSession* Session,int32 NativePart,FKKRuntimeMaterialPart& Out,FString& Error){
 OkMeshView V{};if(!Session||OKRuntimeNativeBindings().part_at(Session,NativePart,&V)!=0){Error=TEXT("Runtime material part unavailable");return false;}
 TSharedPtr<FJsonObject> Metadata;return DescribePart(Session,V,NativePart,Out,Metadata,Error);
}

static uint64 OKPreparedPixelBytes(const FKKRuntimePreparedTexture& T)
{
    uint64 Bytes=0;for(const auto& L:T.Mips)Bytes+=L.BGRA.GetAllocatedSize();return Bytes;
}

// **A character whose textures do not fit is drawn with smaller textures, never with none.**
//
// This used to `return Fail(...)`, which made `PrepareRuntimeMaterials` return false for the *whole* character -- and
// every one of its six callers only logs that and carries on, so the result was a figure with no prepared textures at
// all: 沙漠之鹰 came out black to the edge light. One card over the budget cost her entire appearance.
//
// Dropping the top mip of the largest texture halves its footprint and costs resolution, which is the kind of loss a
// player can live with. The order is deliberate: normals and masks first, anything else next, and the face's or
// body's own picture last, because that is the one the eye reads.
//
// Two things this must not break: `StorePreparedTexture` has already cached the full-size texture by then, so a later
// load with more headroom still gets it; and `PixelIdentity` is the GPU texture cache's key, so it is recomputed --
// otherwise a half-size texture would be served under the full-size one's key to every later character.
void OKFitRuntimeTexturesToPixelBudget(FKKRuntimeMaterialData& D,uint64 Budget)
{
    if(D.PixelBytes<=Budget)return;
    const uint64 Before=D.PixelBytes;
    // 0 = a normal or a mask, 1 = anything else, 2 = the skin's own picture. A texture several parts share keeps the
    // highest guard any of them asks for.
    TArray<int32> Guard;Guard.Init(1,D.Textures.Num());
    for(const auto& P:D.Parts)
    {
        const FString Role=P.Role.ToLower();
        const bool bSkin=Role.Contains(TEXT("head"))||Role.Contains(TEXT("body"))||Role.Contains(TEXT("face"));
        for(const auto& Tex:P.Textures)
        {
            if(!D.Textures.IsValidIndex(Tex.Texture))continue;
            const FString Prop=Tex.Property.ToLower();
            int32 Want=1;
            if(Prop.Contains(TEXT("normal"))||Prop.Contains(TEXT("mask"))||Prop.Contains(TEXT("bump")))Want=0;
            else if(bSkin&&Prop.Contains(TEXT("maintex")))Want=2;
            Guard[Tex.Texture]=FMath::Max(Guard[Tex.Texture],Want);
        }
    }
    TSet<int32> Touched;int32 Levels=0;
    for(int32 Tier=0;Tier<=2&&D.PixelBytes>Budget;++Tier)
    {
        for(;;)
        {
            int32 Pick=INDEX_NONE;uint64 PickBytes=0;
            for(int32 I=0;I<D.Textures.Num();++I)
            {
                if(Guard[I]!=Tier||D.Textures[I].Mips.Num()<=1)continue;
                const uint64 Bytes=OKPreparedPixelBytes(D.Textures[I]);
                if(Bytes>PickBytes){Pick=I;PickBytes=Bytes;}
            }
            if(Pick==INDEX_NONE||D.PixelBytes<=Budget)break;
            auto& T=D.Textures[Pick];
            const uint64 Was=OKPreparedPixelBytes(T);
            T.Mips.RemoveAt(0);
            T.PixelIdentity=RuntimeTextureIdentity(T);
            D.PixelBytes=D.PixelBytes-Was+OKPreparedPixelBytes(T);
            Touched.Add(Pick);++Levels;
        }
    }
    UE_LOG(LogTemp,Warning,
        TEXT("Runtime prepared textures did not fit: %llu MiB over a %llu MiB budget across %d textures; dropped %d level(s) from %d of them, now %llu MiB%s"),
        Before/(1024ull*1024),Budget/(1024ull*1024),D.Textures.Num(),Levels,Touched.Num(),D.PixelBytes/(1024ull*1024),
        D.PixelBytes>Budget?TEXT(" -- still over, nothing left to drop"):TEXT(""));
}

static bool CaptureRuntimeMaterials(OkSession* Session,TConstArrayView<FKKRuntimePalettePart> Parts,FKKRuntimeMaterialData& Out,FString& Error,bool bParallel){
 const double Start=FPlatformTime::Seconds();FKKRuntimeMaterialData D;D.WorkerThread=!IsInGameThread();
 const uint64 HashNs0=CaptureHashNs.load(),DecodeNs0=CaptureDecodeNs.load(),MipNs0=CaptureMipNs.load(),HashBytes0=CaptureHashBytes.load(),Texels0=CaptureTexels.load();
 const uint64 EncodedBudget=256ull*1024*1024,PixelBudget=512ull*1024*1024;
 // OK_FIRSTLOAD=C5: the card's distinct textures are decoded and mipped in parallel after all parts are read
 // (one at a time on the calling worker was ~1.8 s of a packaged card reader's first load).
 static const bool ParallelDefault=[]{TArray<FString> Options;FString Value=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_FIRSTLOAD"));Value.ParseIntoArray(Options,TEXT(","));for(FString& O:Options)O.TrimStartAndEndInline();return Options.Contains(TEXT("C5"))||Options.Contains(TEXT("all"));}();
 const bool Parallel=bParallel||ParallelDefault;
 struct FPendingTexture{int32 Index;FString Key,Hash;FKKRuntimeTextureSettings Settings;};TArray<FPendingTexture> Pending;
 TArray<TArray<uint8>> Sources;
 // Index-aligned with Sources and D.Textures. A texture past the source-bytes budget keeps no copy of its bytes, so
 // its Sources entry is empty while its length still has to be known: that length, the SHA-1 and the settings are
 // what recognise it again.
 TArray<int32> SourceLengths;
 const auto& Bind=OKRuntimeNativeBindings();
 auto Fail=[&](const FString& Why){Error=Why;return false;};
 bool bSourceBudgetSaid=false;
 for(const auto& Part:Parts){OkMeshView V{};if(Bind.part_at(Session,Part.NativePart,&V)!=0)return Fail(TEXT("Runtime material part unavailable"));
  FKKRuntimeMaterialPart P;TSharedPtr<FJsonObject> Metadata;if(!DescribePart(Session,V,Part.NativePart,P,Metadata,Error))return false;
  // 第一个写入者赢，而**第二个被吃掉时一声都没有**：`Add` 直接 `return true`，和「绑好了」长得一模一样。
  // 这不是理论上的顾虑 —— `shader_textures` 那一圈跑在 `_MainTex` 的 `Add` **之前**（见下方的绑定顺序），
  // 所以一个部件自己的 png **可能根本没绑上去**，而 log 里没有任何一行说过这件事。
  // ⇒ 两份 bytes 不同时印一行。**相同就不印**：同一张图被送两次是常态，不是问题。
  // 「有没有 alpha」直接读 PNG 的 IHDR colour type（6=RGBA、4=灰阶+alpha），不解码。
  // 为什麼要印 alpha：一张没有 alpha 的图绑进 `_MainTex`，会让 `min(_MainTex.a,mask)>_Cutoff` 这类裁切
  // **处处通过**，整片网格被材质的颜色画满。
  //
  // 这条诊断本来是为辉夜眼周那块黑加的，而**那一题不是这个原因**：2026-12-17 查到是
  // `[DEF] Kaguya Eye Set.zipmod` 被「这张卡的 open 没点名它」挡掉（log 里的 `refused to open`），
  // 眼线因此没有贴图、虹膜退成预设蓝。假设被推翻了，诊断留下来是因为它**自己量到了东西**：
  // 第一次跑就在三件眼泪的 `_MainTex` 上响了。别再把这行 log 读成「辉夜那块黑的解释」。
  TMap<FString,TPair<uint64,int32>> AddedSource;
  // 留下那张的 PNG colour type。**第一版只印了被丢那张有没有 alpha，这是个假读数的温床**：
  // 「丢掉的有 alpha」单独看像坏事，但留下的那张也可能有 —— 两边都要印，才判断得出这是不是问题。
  TMap<FString,int32> AddedColourType;
  auto SourceFnv=[](const uint8* B,int32 N){uint64 H=14695981039346656037ull;for(int32 I=0;I<N;++I){H^=B[I];H*=1099511628211ull;}return H;};
  auto PngFacts=[](const uint8* B,int32 N,int32& W,int32& H,int32& ColourType){
   W=H=ColourType=-1;
   if(N<26||B[0]!=0x89||B[1]!='P'||B[2]!='N'||B[3]!='G')return false;
   W=int32((B[16]<<24)|(B[17]<<16)|(B[18]<<8)|B[19]);H=int32((B[20]<<24)|(B[21]<<16)|(B[22]<<8)|B[23]);ColourType=B[25];
   return true;};
  auto Add=[&](const FString& Property,const uint8* Bytes,int32 Length,bool Linear=false,bool Clamp=false){
   if(!Bytes&&Length==0)return true;if(!Bytes||Length<=0)return Fail(TEXT("Runtime texture stream invalid"));
   for(const auto& Existing:P.Textures)if(Existing.Property==Property){
    const uint64 Incoming=SourceFnv(Bytes,Length);
    const TPair<uint64,int32>* Kept=AddedSource.Find(Property);
    if(Kept&&(Kept->Key!=Incoming||Kept->Value!=Length)){
     int32 IW=-1,IH=-1,ICT=-1;const bool bPngIn=PngFacts(Bytes,Length,IW,IH,ICT);
     auto AlphaWord=[](int32 CT){return (CT==6||CT==4)?TEXT("alpha"):(CT<0?TEXT("not-png"):TEXT("NO-ALPHA"));};
     const int32* KeptCT=AddedColourType.Find(Property);
     UE_LOG(LogTemp,Warning,
      TEXT("OK texture binding: part=%s property=%s kept the first writer (fnv=%016llx bytes=%d %s), dropped the second (fnv=%016llx bytes=%d %dx%d %s) -- the two differ"),
      *P.Name,*Property,Kept->Key,Kept->Value,AlphaWord(KeptCT?*KeptCT:-1),
      Incoming,Length,bPngIn?IW:-1,bPngIn?IH:-1,AlphaWord(ICT));
    }
    return true;}
   AddedSource.Add(Property,TPair<uint64,int32>(SourceFnv(Bytes,Length),Length));
   {int32 KW=-1,KH=-1,KCT=-1;PngFacts(Bytes,Length,KW,KH,KCT);AddedColourType.Add(Property,KCT);}
   FKKRuntimeTextureSettings S;S.SRGB=!Linear;S.WrapU=S.WrapV=Clamp?1:0;OkTextureSettings Raw{};
   // Static source wrap settings live on the material; runtime replacements
   // additionally provide per-axis wrapping, sRGB, filter and mip provenance.
   const TSharedPtr<FJsonObject>* SourceMaterial=nullptr;const TSharedPtr<FJsonObject>* Wraps=nullptr;double StaticWrap=0;
   if(Metadata->TryGetObjectField(TEXT("material"),SourceMaterial)&&(*SourceMaterial)->TryGetObjectField(TEXT("tex_wraps"),Wraps)&&(*Wraps)->TryGetNumberField(Property,StaticWrap))S.WrapU=S.WrapV=int32(StaticWrap);
   if(ok_part_texture_settings(Session,Part.NativePart,TCHAR_TO_UTF8(*Property),&Raw)==0){S.Filter=Raw.filter;S.WrapU=Raw.wrap_u;S.WrapV=Raw.wrap_v;S.SRGB=Raw.srgb!=0;S.EncodedMips=Raw.mip_policy==1;}
   if(S.Filter<0||S.Filter>2||S.WrapU<0||S.WrapU>2||S.WrapV<0||S.WrapV>2)return Fail(TEXT("Runtime texture settings unsupported"));
   // OK_MATERIAL_BINDING_AUDIT: each texture's sRGB flag, and the encoded bytes under Saved/MaterialAudit (2026-11-28,
   // which normal map C039's KKUTS tops sample).
   static const bool bAudit=!FPlatformMisc::GetEnvironmentVariable(TEXT("OK_MATERIAL_BINDING_AUDIT")).IsEmpty();
   if(bAudit){
    UE_LOG(LogTemp,Display,TEXT("OK material texture part=%s property=%s srgb=%d bytes=%d"),*P.Name,*Property,S.SRGB?1:0,Length);
    FString Safe=P.Name+TEXT("__")+Property;for(TCHAR& C:Safe)if(!FChar::IsAlnum(C)&&C!=TEXT('_'))C=TEXT('_');
    // **一趟一个资料夹**（2026-12-14）：档名只有「部件＋属性」，所以**下一趟会把上一趟盖掉**
    // —— 而两趟常常是**两张不同的卡**（量测时正是如此）⇒ 一个 c01 的档躺在那里，看起来像 c07 的。
    // 今晚就因为这个少掉一个读數，得重跑一趟才拿回来。**器具不该让两次量测互相污染。**
    // 用这个行程的启动时间当资料夹名：同一趟的档在一起，跨趟永不覆盖，而且时间就说明它是哪一趟。
    static const FString AuditRun=FDateTime::Now().ToString(TEXT("%Y%m%d-%H%M%S"));
    FFileHelper::SaveArrayToFile(TArrayView<const uint8>(Bytes,Length),*(FPaths::ProjectSavedDir()/TEXT("MaterialAudit")/AuditRun/(Safe+TEXT(".png"))));
   }
   FString Hash;{FCapturePhase HashPhase(CaptureHashNs);CaptureHashBytes.fetch_add(uint64(Length),std::memory_order_relaxed);
    Hash=FSHA1::HashBuffer(Bytes,Length).ToString();}
   int32 Index=INDEX_NONE;
   // Two textures are the same one when the SHA-1 of their bytes, their length and their settings all match. The
   // byte-for-byte comparison is kept wherever the copy is still around, but a texture past the source-bytes budget
   // has no copy -- and failing to recognise it would prepare it again *and count its pixels twice*, pushing the
   // pixel budget further over on exactly the card that was already too big.
   for(int32 I=0;I<D.Textures.Num();++I){
    if(D.Textures[I].SourceHash!=Hash||!(D.Textures[I].Settings==S)||SourceLengths[I]!=Length)continue;
    if(Sources[I].Num()==Length&&FMemory::Memcmp(Sources[I].GetData(),Bytes,Length)!=0)continue;
    Index=I;break;}
   if(Index==INDEX_NONE){const uint64 EncodedSize=uint64(DefaultCalculateSlackReserve(Length,1,true))*1;
    // **Over the source-bytes budget: prepare this one here and keep no copy, instead of abandoning the character.**
    // This used to `return Fail(...)`, and Tohru's card is the one in 496 that tripped it -- for her the whole figure
    // lost its textures over an accounting limit. These bytes are held only so the parallel pass below can read them
    // (`Sources[Job.Index]`), so the one thing that cannot be done is drop them and still queue the work: preparing
    // it on the spot is what keeps the peak where the budget wants it. The cost is this texture's decode on the
    // calling thread, and that a later texture with identical bytes no longer dedups against it (the comparison at
    // `:444` needs the copy), so at worst it is prepared twice.
    const bool bKeepSource=D.EncodedBytes+EncodedSize<=EncodedBudget;
    if(!bKeepSource&&!bSourceBudgetSaid)
    {
     bSourceBudgetSaid=true;
     UE_LOG(LogTemp,Warning,TEXT("Runtime texture source bytes reached the %llu MiB budget at %d textures: the rest are prepared one at a time and not kept"),
      EncodedBudget/(1024ull*1024),D.Textures.Num());
    }
    const FString PreparedKey=PreparedTextureKey(Hash,S);FKKRuntimePreparedTexture T;uint64 Pixels=0;
    if(Parallel&&bKeepSource){T.SourceHash=Hash;T.Settings=S;Pending.Add({D.Textures.Num(),PreparedKey,Hash,S});}
    else{
     // A texture that will not decode costs that texture, not the character (the same reason as the parallel pass).
     if(!PrepareSharedRuntimeTexture(PreparedKey,Hash,Bytes,Length,S,T,Error))
     {
      UE_LOG(LogTemp,Warning,TEXT("Runtime texture not prepared (%s %s): %s -- no texture, the material's own default for that property is used"),
       *P.Name,*Property,*Error);
      Error.Reset();T.SourceHash=Hash;T.Settings=S;T.Mips.Reset();
      T.SourceWidth=T.SourceHeight=0;T.PixelIdentity.Reset();
     }
     // No budget check here: the parts are still being read, so there is nothing to choose between yet. Both paths
     // are fitted together once every texture is in, below.
     for(const auto& L:T.Mips)Pixels+=L.BGRA.GetAllocatedSize();
    }
    Index=D.Textures.Num();D.Textures.Add(MoveTemp(T));
    TArray<uint8> Encoded;
    if(bKeepSource){Encoded.Reserve(Length);Encoded.Append(Bytes,Length);D.EncodedBytes+=Encoded.GetAllocatedSize();}
    Sources.Add(MoveTemp(Encoded));SourceLengths.Add(Length);D.PixelBytes+=Pixels;
   }P.Textures.Add({Property,Index});return true;
  };
  // The toon ramp is the character's (Koikatsu gives all of her materials one ramp, and the editor's own path always bound
  // it): a material's stale _RampG of its own (a hair accessory's red-only ramp drew black) does not take its place.
  if(V.ramp_png&&V.ramp_png_len>0&&!Add(TEXT("_RampG"),V.ramp_png,V.ramp_png_len,true,true))return false;
  // Exact shader inputs take precedence over the legacy preview streams,
  // which can contain color baking or normal conversion for another renderer.
  for(const auto& Name:Metadata->GetArrayField(TEXT("shader_textures"))){const FString Property=Name->AsString();const uint8* Bytes=nullptr;int32 Length=0;if(ok_part_shader_texture(Session,Part.NativePart,TCHAR_TO_UTF8(*Property),&Bytes,&Length)!=0||!Add(Property,Bytes,Length))return Fail(TEXT("Runtime extra shader texture unavailable"));}
  // Item programs (Forge opaque/item/alpha, MainItemPlus: the editor's native item draw) sample their own _MainTex; the
  // part png can be another image (a hair accessory's came out black-purple). Theirs first, the png only without one.
  if(P.ShaderKind==2||P.ShaderKind==8||P.ShaderKind==9||P.ShaderKind==11){const uint8* ItemBytes=nullptr;int32 ItemLength=0;if(ok_part_shader_texture(Session,Part.NativePart,"_MainTex",&ItemBytes,&ItemLength)==0&&ItemBytes&&ItemLength>0&&!Add(TEXT("_MainTex"),ItemBytes,ItemLength))return false;}
  // `_NormalMapDetail`, not `_NormalDetail`: the detail normal's dedicated field was bound under a name
  // **no binding table declares**, while every skin program samples `_NormalMapDetail`
  // (`KKUTSBindings.inl:167`, `KKUSSBindings.inl:80`, `ForgeSkinBindings.inl:54`,
  // `KoikanoSkinBindings.inl:70`). So the linear copy did arrive, and reached no shader.
  // This is half of one cut: the other half drops the duplicate the Rust side inserted into
  // `shader_textures` to work around it (`extract.rs`, the body landing). They cannot land apart --
  // `Add` is first-writer-wins (`:286`) and the `shader_textures` loop runs first (`:321`), so with only
  // the Rust half these bytes would travel under the dead name alone again, on every card.
  if(!Add(TEXT("_MainTex"),V.png,V.png_len)||!Add(TEXT("_AlphaMask"),V.alpha_mask,V.alpha_mask_len,true)||!Add(TEXT("_HairGloss"),V.hair_gloss,V.hair_gloss_len,true)||!Add(TEXT("_DetailMask"),V.detail_mask,V.detail_mask_len,true)||!Add(TEXT("_LineMask"),V.line_mask,V.line_mask_len,true)||!Add(TEXT("_NormalMap"),V.normal_map,V.normal_map_len,true)||!Add(TEXT("_NormalMask"),V.normal_mask,V.normal_mask_len,true)||!Add(TEXT("_RampG"),V.ramp_png,V.ramp_png_len,true,true)||!Add(TEXT("_overtex1"),V.overtex_png,V.overtex_png_len)||!Add(TEXT("_overtex2"),V.overtex2_png,V.overtex2_png_len)||!Add(TEXT("_NormalMapDetail"),V.normal_detail,V.normal_detail_len,true)||!Add(TEXT("_ColorMask"),V.color_mask,V.color_mask_len,true))return false;
  for(int32 I=0;I<2;++I)if(!Add(FString::Printf(TEXT("_EyeLayer%d"),I),V.eye_textures[I],V.eye_texture_lens[I],false,true))return false;
  for(const auto& Value:P.Values)if(Value.Value.ContainsNaN())return Fail(TEXT("Runtime material resolved value nonfinite"));D.Parts.Add(MoveTemp(P));
 }
 if(!Pending.IsEmpty()){
  // Each pending texture has its own key (distinct hash/settings), so no two jobs join one flight here.
  // A few lanes at background priority, each taking the next texture: on every worker, March 7th's decoding (about 30 s
  // of CPU in 1 s, memory bound: 10 s on one thread) held the game thread's end-of-tick tasks for 1.4 s and, at
  // background priority alone, the render graph's tasks for 0.6 s while her 1-on-1 scene loaded behind the street.
  TArray<FString> Errors;Errors.SetNum(Pending.Num());std::atomic<int32> Next{0};
  const int32 Lanes=FMath::Min(Pending.Num(),FMath::Clamp(FTaskGraphInterface::Get().GetNumWorkerThreads()/4,2,8));
  ParallelFor(Lanes,[&](int32){for(int32 J=Next++;J<Pending.Num();J=Next++){const auto& Job=Pending[J];const auto& Source=Sources[Job.Index];FKKRuntimePreparedTexture T;
   if(PrepareSharedRuntimeTexture(Job.Key,Job.Hash,Source.GetData(),Source.Num(),Job.Settings,T,Errors[J]))D.Textures[Job.Index]=MoveTemp(T);else if(Errors[J].IsEmpty())Errors[J]=TEXT("Runtime texture preparation failed");}},EParallelForFlags::Unbalanced|EParallelForFlags::BackgroundPriority);
  // **One texture that will not decode costs that texture, not the character.** This used to `return Fail(E)`, which
  // left the whole figure with no prepared textures at all -- and the callers only log that.
  //
  // It is left with no mips rather than filled with a stand-in of our choosing, because the right stand-in is not
  // ours to pick: a mask handed a white image makes the whole garment glow or vanish, and a normal map handed white
  // is not a flat normal. The parent material was authored with the correct default for every one of its texture
  // parameters, so the binding simply does not bind this one and that default stands (`OKCreateRuntimeSharedMaterial`).
  for(int32 J=0;J<Errors.Num();++J)
  {
   if(Errors[J].IsEmpty())continue;
   const auto& Job=Pending[J];
   FKKRuntimePreparedTexture& T=D.Textures[Job.Index];
   T.SourceHash=Job.Hash;T.Settings=Job.Settings;T.Mips.Reset();T.SourceWidth=T.SourceHeight=0;T.PixelIdentity.Reset();
   FString Where;
   for(const auto& P:D.Parts)for(const auto& Tex:P.Textures)if(Tex.Texture==Job.Index){Where=FString::Printf(TEXT("%s %s"),*P.Name,*Tex.Property);break;}
   UE_LOG(LogTemp,Warning,TEXT("Runtime texture not prepared (%s): %s -- no texture, the material's own default for that property is used"),
    Where.IsEmpty()?TEXT("not referenced by any part"):*Where,*Errors[J]);
  }
  for(const auto& Job:Pending){for(const auto& L:D.Textures[Job.Index].Mips)D.PixelBytes+=L.BGRA.GetAllocatedSize();}
 }
 // Both paths meet here, with every part read and every texture prepared: the only point where there is enough to
 // choose what to shrink and what to protect.
 OKFitRuntimeTexturesToPixelBudget(D,PixelBudget);
 D.PrepareMs=(FPlatformTime::Seconds()-Start)*1000;
 if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1"))
  UE_LOG(LogTemp,Display,TEXT("OK runtime material phases textures=%d parallel=%d hash_ms=%.1f (%.1f MiB) decode_ms=%.1f (%.1f Mtexel) mips_ms=%.1f (summed over lanes, capture_ms=%.1f)"),
   D.Textures.Num(),Parallel?1:0,(CaptureHashNs.load()-HashNs0)/1e6,double(CaptureHashBytes.load()-HashBytes0)/1048576.,
   (CaptureDecodeNs.load()-DecodeNs0)/1e6,double(CaptureTexels.load()-Texels0)/1e6,(CaptureMipNs.load()-MipNs0)/1e6,D.PrepareMs);
 Out=MoveTemp(D);Error.Reset();return true;
}
bool OKCaptureRuntimeMaterials(OkSession* Session,TConstArrayView<FKKRuntimePalettePart> Parts,FKKRuntimeMaterialData& Out,FString& Error){return CaptureRuntimeMaterials(Session,Parts,Out,Error,false);}
bool OKCaptureRuntimeMaterialsParallel(OkSession* Session,TConstArrayView<FKKRuntimePalettePart> Parts,FKKRuntimeMaterialData& Out,FString& Error){return CaptureRuntimeMaterials(Session,Parts,Out,Error,true);}
namespace {
TMap<FString,TWeakObjectPtr<UTexture2D>> RuntimeTextureCache;
// Recently used textures stay alive for a while after their last material is gone: the card reader switching back to an
// outfit or card made them all again. Bounded by their GPU size.
// This is the only thing holding them: RuntimeTextureCache above is weak, and the materials of the card just left are
// gone. They are held by refcount (TStrongObjectPtr), which GC cannot take, so a reference chain search reads
// "not currently reachable but it does have 1 refcount set" and the textures of every card opened so far pile up
// (measured 2026-11-19: 91 MB at the card wall, 1376 MB by the seventh card). Another card never hits them -- a
// different card means different pixels, so a different identity -- so a card switch releases the ones its own load
// did not touch, at a point we choose on the game thread. Switching outfit inside one card still hits them.

// Diagnostic (log only, default off), for the GPU page fault of 2026-11-19: the page-fault report names the
// released allocation by its UObject name, and these are the textures that name belongs to. Prints at creation,
// at entry into the kept cache, and at every point the cache lets one go. Visible on a clean run too.
static TAutoConsoleVariable<int32> CVarOKLogKeptTextureLife(TEXT("ok.LogKeptTextureLife"), 0,
 TEXT("Log character textures as they are created, kept, and let go (diagnostic, off by default)."), ECVF_Default);
static void OKLogKeptTextureLife(const TCHAR* Event, const UTexture2D* Tex, int64 Bytes)
{
 if(CVarOKLogKeptTextureLife.GetValueOnAnyThread()==0||Tex==nullptr)return;
 UE_LOG(LogTemp,Display,TEXT("OK kept texture life: %s name=%s %dx%d bytes=%lld frame=%u"),
  Event,*Tex->GetFName().ToString(),Tex->GetSizeX(),Tex->GetSizeY(),Bytes,GFrameNumber);
}
// Who was this texture handed to? Recorded at the SetTextureParameterValue that binds it (see
// OKRecordRuntimeTextureHandoff below), read back at the moment the kept cache lets the texture go. Only populated
// while ok.LogKeptTextureLife is on, so it costs one cvar read when off.
struct FOKTextureHandoff{TWeakObjectPtr<UMaterialInstanceDynamic> Material;FName Parameter;uint32 Frame=0;};
TMap<FObjectKey,TArray<FOKTextureHandoff>> RuntimeTextureHandoffs;
// Which live primitive component, if any, still has that material in a slot? Built once per sweep so the per-texture
// lookups below cost a map find instead of another iteration. This is the column that separates the two paths: an
// ordinary part is DestroyComponent'd at a card switch (its proxy goes with it), while BodyMesh/HeadMesh are
// persistent and only have their sections cleared, so a material left in one of THEIR slots keeps being drawn.
// "<no live component>" therefore means the material is not in any component's slot any more.
TMap<FObjectKey,FString> MidOwners;uint32 MidOwnersFrame=0xFFFFFFFFu;
// Frame-cached: the sweep lets go of over a thousand textures in one frame and the over-budget path lets go at any
// time, so the index is rebuilt at most once per frame, by whoever needs it first. Without the cache the first
// version of this would have iterated every primitive component once per released texture.
void OKBuildMidOwnerIndex()
{
 if(CVarOKLogKeptTextureLife.GetValueOnAnyThread()==0){MidOwners.Reset();MidOwnersFrame=0xFFFFFFFFu;return;}
 if(MidOwnersFrame==GFrameNumber)return;
 MidOwnersFrame=GFrameNumber;
 MidOwners.Reset();
 for(TObjectIterator<UPrimitiveComponent> It;It;++It)
 {
  UPrimitiveComponent* C=*It;
  if(!C||!IsValid(C))continue;
  const int32 Num=C->GetNumMaterials();
  for(int32 Slot=0;Slot<Num;++Slot)
   if(const UMaterialInterface* M=C->GetMaterial(Slot))
    MidOwners.Add(FObjectKey(M),FString::Printf(TEXT("%s/%s[%d]"),C->GetOwner()?*C->GetOwner()->GetName():TEXT("noactor"),*C->GetName(),Slot));
 }
}
// Every texture parameter of a material that is still alive when one of its textures is let go. The reason this is
// worth printing: the handoff log measured that no (mid, param) pair is ever given a second texture on this path, so
// a parameter never changes after the frame it is set -- which means an old card's material, for as long as it is
// alive, points at the old card's textures in EVERY slot, not just the one we happened to look up.
// Deduped per frame, since one sweep looks up thousands of textures across far fewer materials.
TSet<FObjectKey> ParamDumpDone;uint32 ParamDumpFrame=0xFFFFFFFFu;
void OKDumpMidTextureParams(const UMaterialInstanceDynamic* M)
{
 if(!M)return;
 if(ParamDumpFrame!=GFrameNumber){ParamDumpFrame=GFrameNumber;ParamDumpDone.Reset();}
 const FObjectKey Key(M);
 if(ParamDumpDone.Contains(Key))return;
 ParamDumpDone.Add(Key);
 TArray<FMaterialParameterInfo> Infos;TArray<FGuid> Ids;
 M->GetAllTextureParameterInfo(Infos,Ids);
 FString Line;
 for(const FMaterialParameterInfo& Info:Infos)
 {
  UTexture* Value=nullptr;
  if(const_cast<UMaterialInstanceDynamic*>(M)->GetTextureParameterValue(Info,Value))
   Line+=FString::Printf(TEXT(" %s=%s"),*Info.Name.ToString(),Value?*Value->GetFName().ToString():TEXT("null"));
 }
 UE_LOG(LogTemp,Display,TEXT("OK mid params: mid=%s params=%d%s frame=%u"),*M->GetFName().ToString(),Infos.Num(),*Line,GFrameNumber);
}
// Printed where the strong reference is dropped. Note what "ALIVE" does and does not mean: the UObject still exists
// at that moment, but a UObject that is unreachable and merely not collected yet also reads ALIVE. That is why the
// owner column matters -- ALIVE plus a live component slot is a real reference; ALIVE with no slot is a corpse.
void OKReportRuntimeTextureHandoff(const UTexture2D* Tex)
{
 if(CVarOKLogKeptTextureLife.GetValueOnAnyThread()==0||!Tex)return;
 const FObjectKey Key(Tex);
 OKBuildMidOwnerIndex();
 const TArray<FOKTextureHandoff>* List=RuntimeTextureHandoffs.Find(Key);
 if(!List||List->Num()==0){UE_LOG(LogTemp,Display,TEXT("OK handoff lookup: tex=%s handoffs=0 frame=%u"),*Tex->GetFName().ToString(),GFrameNumber);RuntimeTextureHandoffs.Remove(Key);return;}
 for(const FOKTextureHandoff& H:*List)
 {
  const UMaterialInstanceDynamic* M=H.Material.Get();
  if(!M){UE_LOG(LogTemp,Display,TEXT("OK handoff lookup: tex=%s mid=GONE param=%s bound_frame=%u frame=%u"),*Tex->GetFName().ToString(),*H.Parameter.ToString(),H.Frame,GFrameNumber);continue;}
  UTexture* Now=nullptr;const bool bGot=const_cast<UMaterialInstanceDynamic*>(M)->GetTextureParameterValue(FMaterialParameterInfo(H.Parameter),Now);
  const FString* Owner=MidOwners.Find(FObjectKey(M));
  UE_LOG(LogTemp,Display,TEXT("OK handoff lookup: tex=%s mid=%s ALIVE param=%s now=%s same=%d owner=%s outer=%s bound_frame=%u frame=%u"),
   *Tex->GetFName().ToString(),*M->GetFName().ToString(),*H.Parameter.ToString(),
   bGot?(Now?*Now->GetFName().ToString():TEXT("null")):TEXT("<absent>"),Now==static_cast<const UTexture*>(Tex)?1:0,
   Owner?**Owner:TEXT("<no live component>"),M->GetOuter()?*M->GetOuter()->GetName():TEXT("none"),H.Frame,GFrameNumber);
  OKDumpMidTextureParams(M);
 }
 RuntimeTextureHandoffs.Remove(Key);
}
// Was the memory freed by GC, or by someone releasing the resource explicitly while the UObject lived on? The
// exclusion of "a live material still points at it" rests on the first being true, so it is measured, not assumed:
// watch each texture after its strong reference goes and print the frame it actually becomes unreachable. Compare
// that against the frame D3D12 reports the allocation released -- if the object outlives the release, it was not GC.
struct FOKLetGoWatch{TWeakObjectPtr<UTexture2D> Texture;FString Name;uint32 Frame=0;};
TArray<FOKLetGoWatch> LetGoWatch;
void OKPollLetGoWatch();
// Polled every frame, not only during loads. The first version polled from KeepRecentRuntimeTexture and the sweep,
// which both cluster around a card load, so thousands of frames could pass between two polls and "after=" was only
// an upper bound -- too coarse to tell whether the allocation was released before or after the object became
// unreachable, which is exactly what says whether GC did the releasing.
FTSTicker::FDelegateHandle LetGoTicker;
void OKEnsureLetGoTicker()
{
 if(LetGoTicker.IsValid())return;
 LetGoTicker=FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([](float)->bool{OKPollLetGoWatch();return true;}),0.f);
}
void OKWatchLetGo(const UTexture2D* Tex)
{
 if(CVarOKLogKeptTextureLife.GetValueOnAnyThread()==0||!Tex)return;
 OKEnsureLetGoTicker();
 LetGoWatch.Add(FOKLetGoWatch{TWeakObjectPtr<UTexture2D>(const_cast<UTexture2D*>(Tex)),Tex->GetFName().ToString(),GFrameNumber});
}
void OKPollLetGoWatch()
{
 if(LetGoWatch.Num()==0)return;
 if(CVarOKLogKeptTextureLife.GetValueOnAnyThread()==0){LetGoWatch.Reset();return;}
 for(int32 I=LetGoWatch.Num()-1;I>=0;--I)
  if(!LetGoWatch[I].Texture.IsValid())
  {
   UE_LOG(LogTemp,Display,TEXT("OK let-go watch: name=%s unreachable_at_frame=%u let_go_frame=%u after=%u"),
    *LetGoWatch[I].Name,GFrameNumber,LetGoWatch[I].Frame,GFrameNumber-LetGoWatch[I].Frame);
   LetGoWatch.RemoveAt(I);
  }
}
struct FRecentRuntimeTexture{TStrongObjectPtr<UTexture2D> Texture;int64 Bytes=0;bool bTouched=true;};
TArray<FRecentRuntimeTexture> RecentRuntimeTextures;int64 RecentRuntimeTextureBytes=0;
void KeepRecentRuntimeTexture(UTexture2D* Tex){
 if(!Tex)return;
 OKPollLetGoWatch();
 const int32 Index=RecentRuntimeTextures.IndexOfByPredicate([Tex](const FRecentRuntimeTexture& E){return E.Texture.Get()==Tex;});
 if(Index!=INDEX_NONE){auto Entry=MoveTemp(RecentRuntimeTextures[Index]);Entry.bTouched=true;RecentRuntimeTextures.RemoveAt(Index);RecentRuntimeTextures.Add(MoveTemp(Entry));return;}
 const int64 Bytes=int64(Tex->GetSizeX())*Tex->GetSizeY()*4*4/3;
 RecentRuntimeTextures.Add(FRecentRuntimeTexture{TStrongObjectPtr<UTexture2D>(Tex),Bytes,true});RecentRuntimeTextureBytes+=Bytes;
 OKLogKeptTextureLife(TEXT("kept"),Tex,Bytes);
 while(RecentRuntimeTextureBytes>512ll*1024*1024&&RecentRuntimeTextures.Num()>1){
  OKLogKeptTextureLife(TEXT("let go(over budget)"),RecentRuntimeTextures[0].Texture.Get(),RecentRuntimeTextures[0].Bytes);
  OKReportRuntimeTextureHandoff(RecentRuntimeTextures[0].Texture.Get());
  OKWatchLetGo(RecentRuntimeTextures[0].Texture.Get());
  RecentRuntimeTextureBytes-=RecentRuntimeTextures[0].Bytes;RecentRuntimeTextures.RemoveAt(0);}
}
FKKRuntimeTextureCacheStats RuntimeTextureStats;
FString RuntimeTextureIdentity(const FKKRuntimePreparedTexture& T){
 // Hash explicit fields, never struct padding or the source PNG identity alone:
 // two decoders/quality policies can produce different pixels from one source.
 FSHA1 Hash;
 const uint32 Header[]={1,uint32(T.Settings.Filter),uint32(T.Settings.WrapU),uint32(T.Settings.WrapV),uint32(T.Settings.SRGB),uint32(T.Settings.EncodedMips),uint32(T.Mips.Num())};
 Hash.Update(reinterpret_cast<const uint8*>(Header),sizeof(Header));
 for(const auto& M:T.Mips){const uint32 Shape[]={uint32(M.Width),uint32(M.Height),uint32(M.BGRA.Num())};Hash.Update(reinterpret_cast<const uint8*>(Shape),sizeof(Shape));Hash.Update(M.BGRA.GetData(),M.BGRA.Num());}
 Hash.Final();FSHAHash Digest;Hash.GetHash(Digest.Hash);return Digest.ToString();
}
}
FKKRuntimeTextureKeepStats OKRuntimeTextureKeepStats()
{
 check(IsInGameThread());FKKRuntimeTextureKeepStats Stats;Stats.Entries=RecentRuntimeTextures.Num();Stats.Bytes=RecentRuntimeTextureBytes;
 for(const FRecentRuntimeTexture& Entry:RecentRuntimeTextures)if(!Entry.bTouched){++Stats.StaleEntries;Stats.StaleBytes+=Entry.Bytes;}
 return Stats;
}
void OKRecordRuntimeTextureHandoff(const UTexture2D* Texture,const UMaterialInstanceDynamic* Material,FName Parameter)
{
 if(CVarOKLogKeptTextureLife.GetValueOnAnyThread()==0||!Texture||!Material)return;
 check(IsInGameThread());
 RuntimeTextureHandoffs.FindOrAdd(FObjectKey(Texture)).Add(FOKTextureHandoff{TWeakObjectPtr<UMaterialInstanceDynamic>(const_cast<UMaterialInstanceDynamic*>(Material)),Parameter,GFrameNumber});
 UE_LOG(LogTemp,Display,TEXT("OK handoff: tex=%s -> mid=%s param=%s frame=%u"),
  *Texture->GetFName().ToString(),*Material->GetFName().ToString(),*Parameter.ToString(),GFrameNumber);
}
void OKMarkKeptRuntimeTexturesStale()
{check(IsInGameThread());for(FRecentRuntimeTexture& Entry:RecentRuntimeTextures)Entry.bTouched=false;}
int32 OKReleaseStaleKeptRuntimeTextures(int64* OutBytes)
{
 check(IsInGameThread());int32 Released=0;int64 Bytes=0;
 OKPollLetGoWatch();
 OKBuildMidOwnerIndex();
 for(int32 Index=RecentRuntimeTextures.Num()-1;Index>=0;--Index)
 {
  const FRecentRuntimeTexture& Entry=RecentRuntimeTextures[Index];
  if(Entry.bTouched&&Entry.Texture.IsValid())continue;
  // The strong reference goes here: after this the texture is collectable, and the next GC frees its memory.
  OKLogKeptTextureLife(TEXT("let go(stale on card switch)"),Entry.Texture.Get(),Entry.Bytes);
  OKReportRuntimeTextureHandoff(Entry.Texture.Get());
  OKWatchLetGo(Entry.Texture.Get());
  Bytes+=Entry.Bytes;RecentRuntimeTextureBytes-=Entry.Bytes;RecentRuntimeTextures.RemoveAt(Index);++Released;
 }
 if(OutBytes)*OutBytes=Bytes;
 return Released;
}
void OKReleaseKeptRuntimeTextures()
{check(IsInGameThread());
 for(const FRecentRuntimeTexture& Entry:RecentRuntimeTextures)OKLogKeptTextureLife(TEXT("let go(cache cleared)"),Entry.Texture.Get(),Entry.Bytes);
 RecentRuntimeTextures.Reset();RecentRuntimeTextureBytes=0;}
static FAutoConsoleCommand GOKKeptRuntimeTextureReport(TEXT("ok.KeptTextures"),
 TEXT("Report the character textures kept for a switch back (they hold a refcount, so GC cannot take them)"),
 FConsoleCommandDelegate::CreateLambda([]
 {
  if(!IsInGameThread())return;
  const FKKRuntimeTextureKeepStats Keep=OKRuntimeTextureKeepStats();
  UE_LOG(LogTemp,Display,TEXT("OK kept character textures: %d (%.1f MB); not touched by the current card: %d (%.1f MB)"),
   Keep.Entries,double(Keep.Bytes)/1048576.0,Keep.StaleEntries,double(Keep.StaleBytes)/1048576.0);
 }));
static FAutoConsoleCommand GOKKeptRuntimeTextureClear(TEXT("ok.KeptTexturesClear"),
 TEXT("Release every kept character texture now (a switch back to that card pays for its textures again)"),
 FConsoleCommandDelegate::CreateLambda([]
 {
  if(!IsInGameThread())return;
  const FKKRuntimeTextureKeepStats Before=OKRuntimeTextureKeepStats();OKReleaseKeptRuntimeTextures();
  UE_LOG(LogTemp,Display,TEXT("OK kept character textures: released %d (%.1f MB)"),Before.Entries,double(Before.Bytes)/1048576.0);
 }));
FKKRuntimeTextureCacheStats OKRuntimeTextureCacheStats(){check(IsInGameThread());auto Result=RuntimeTextureStats;Result.Entries=RuntimeTextureCache.Num();Result.PreparedCacheHits=PreparedCacheHits.Load();Result.PreparedDecodeJobs=PreparedDecodeJobs.Load();Result.PreparedJoinedJobs=PreparedJoinedJobs.Load();return Result;}
static TAutoConsoleVariable<int32> CVarOKRuntimeTextureLowMemoryMaxSize(TEXT("kk.RuntimeTextureLowMemoryMaxSize"),512,
 TEXT("Largest runtime character texture (pixels) on a low-memory PC (OKRuntimeLowMemory); larger ones start at a smaller mip."));
bool OKRuntimeLowMemory(){
 // Decided once, after the RHI knows the adapter: the street's 10 heroines took 1.9 GB of uncompressed 1024x1024 textures
 // in VRAM and the same again in RAM (2026-11-14, a 64 GB / 16 GB VRAM laptop could not run the city).
 // Kept once the adapter's VRAM is known (before the RHI starts it is 0 and only the RAM and the switches decide).
 static std::atomic<int32> Decided{-1};
 const int32 Known=Decided.load();if(Known>=0)return Known!=0;
 bool L;bool Final=true;const TCHAR* Why=TEXT("RAM / VRAM");
 if(FParse::Param(FCommandLine::Get(),TEXT("OKNoLowMemory"))){L=false;Why=TEXT("-OKNoLowMemory");}
 else if(FParse::Param(FCommandLine::Get(),TEXT("OKLowMemory"))){L=true;Why=TEXT("-OKLowMemory");}
 else{const uint64 Vram=GRHIGlobals.GpuInfo.DedicatedVideoMemory;Final=Vram>0;
  L=FPlatformMemory::GetConstants().TotalPhysical<48ull*1024*1024*1024||(Vram>0&&Vram<20ull*1024*1024*1024);}
 if(Final&&Decided.exchange(L?1:0)<0)
  UE_LOG(LogTemp,Display,TEXT("Runtime low-memory mode %s (%s; RAM %.1f GB, VRAM %.1f GB)"),L?TEXT("on"):TEXT("off"),Why,FPlatformMemory::GetConstants().TotalPhysical/1073741824.0,GRHIGlobals.GpuInfo.DedicatedVideoMemory/1073741824.0);
 return L;
}
namespace {
TArray<TWeakObjectPtr<UTexture2D>> GDropPixelsQueue;
// The texture's render resource took its own copy of the mips when it was made (FTexture2DResource's constructor, on
// the game thread), so the CPU pixels can go once this frame's code is done with the texture.
void DropQueuedRuntimeTexturePixels(){
 TArray<TWeakObjectPtr<UTexture2D>> Queue=MoveTemp(GDropPixelsQueue);GDropPixelsQueue.Reset();
 for(const auto& Weak:Queue)if(UTexture2D* T=Weak.Get()){
  if(!T->GetResource()){GDropPixelsQueue.Add(Weak);continue;}
  if(FTexturePlatformData* Data=T->GetPlatformData())for(FTexture2DMipMap& Mip:Data->Mips)Mip.BulkData.RemoveBulkData();
 }
}
}
// Positive control for the checks that are to catch an empty re-upload (ok.VerifyEyeDull's "iris still there", the
// reader full run's reader_jump_compare): 1 drops the pixels right at the upload again, as before 2026-11-18, so a later
// settings change uploads an empty texture (the black LUT, the white eyes). Tests only.
// It does what BULKDATA_SingleUse did at that upload: the internal copy is taken and freed and the size kept, so the next
// upload asks to load it from disk ("Attempting to load a BulkData object that cannot be loaded from disk") and gets
// nothing. RemoveBulkData instead left 0-sized mips, and the editor build asserted building them (Array index out of
// bounds, 11-18) before any check ran.
static TAutoConsoleVariable<int32> CVarOKRuntimeTextureDropAtUpload(TEXT("kk.RuntimeTextureDropAtUpload"),0,
 TEXT("Test only (low-memory mode): 1 drops a runtime texture's pixels right at its upload, the pre-11-18 behaviour, so a later settings change uploads an empty texture."));
void OKDropRuntimeTexturePixelsAfterFrame(UTexture2D* Texture){
 check(IsInGameThread());if(!Texture||!OKRuntimeLowMemory())return;
 if(CVarOKRuntimeTextureDropAtUpload.GetValueOnGameThread()!=0){
  if(Texture->GetResource())if(FTexturePlatformData* Data=Texture->GetPlatformData())for(FTexture2DMipMap& Mip:Data->Mips){
   Mip.BulkData.SetBulkDataFlags(BULKDATA_SingleUse);void* Copy=nullptr;Mip.BulkData.GetCopy(&Copy,true);FMemory::Free(Copy);}
  return;}
 static const FDelegateHandle Hook=FCoreDelegates::OnEndFrame.AddStatic(&DropQueuedRuntimeTexturePixels);(void)Hook;
 GDropPixelsQueue.AddUnique(Texture);
}
bool OKRestoreRuntimeTexturePixels(UTexture2D* Texture){
 check(IsInGameThread());FTexturePlatformData* Data=Texture?Texture->GetPlatformData():nullptr;
 if(!Data||Data->Mips.IsEmpty())return false;
 if(Data->Mips[0].BulkData.GetBulkDataSize()>0)return true;
 FTextureResource* Resource=Texture->GetResource();if(!Resource){UE_LOG(LogTemp,Warning,TEXT("Runtime texture %s has neither pixels nor a GPU copy"),*Texture->GetName());return false;}
 TArray<FIntPoint> Sizes;for(const FTexture2DMipMap& Mip:Data->Mips)Sizes.Add(FIntPoint(Mip.SizeX,Mip.SizeY));
 TArray<TArray<FColor>> Read;Read.SetNum(Sizes.Num());
 FlushRenderingCommands();
 ENQUEUE_RENDER_COMMAND(OKRestoreRuntimeTexturePixels)([Resource,Sizes,&Read](FRHICommandListImmediate& Commands){
  if(FRHITexture* RHI=Resource->GetTexture2DRHI())for(int32 L=0;L<Sizes.Num();++L){
   FReadSurfaceDataFlags Flags(RCM_UNorm);Flags.SetMip(L);Commands.ReadSurfaceData(RHI,FIntRect(0,0,Sizes[L].X,Sizes[L].Y),Read[L],Flags);}});
 FlushRenderingCommands();
 for(int32 L=0;L<Sizes.Num();++L)if(Read[L].Num()!=Sizes[L].X*Sizes[L].Y){
  UE_LOG(LogTemp,Warning,TEXT("Runtime texture %s: mip %d read back %d of %d texels"),*Texture->GetName(),L,Read[L].Num(),Sizes[L].X*Sizes[L].Y);return false;}
 for(int32 L=0;L<Sizes.Num();++L){FByteBulkData& Bulk=Data->Mips[L].BulkData;const int64 Bytes=int64(Read[L].Num())*sizeof(FColor);
  Bulk.Lock(LOCK_READ_WRITE);FMemory::Memcpy(Bulk.Realloc(Bytes),Read[L].GetData(),Bytes);Bulk.Unlock();}
 UE_LOG(LogTemp,Display,TEXT("Low-memory mode: %s's pixels read back from the GPU for a settings change (%dx%d, %d mips)"),*Texture->GetName(),Sizes[0].X,Sizes[0].Y,Sizes.Num());
 OKDropRuntimeTexturePixelsAfterFrame(Texture);return true;
}

// The reader's character textures are created here, not in KKUnityBundle's OKCreateRuntimeTexture* path. Both map the
// source filter the same way, so a switch wired to only one of them measures "no change" while never reaching the parts
// on screen (2026-12-02: `ok.Texture.ForceAniso` looked excluded for exactly that reason). Keep them in step.
// `Fallback` is the value when the cvar is not registered -- this module does not own it (KKUnityBundle does), and a
// texture built before that module is up would otherwise silently take 0, which for ForceAniso is "off" and looks
// exactly like the feature not working (2026-12-02). It must be kept equal to the cvar's own default.
static int32 OKRuntimeTextureCVar(const TCHAR* Name,int32 Fallback=0)
{
    // The textures are cached by pixel identity, which does not carry the filter, so a cvar flipped after the first
    // load reaches nothing. An environment variable of the same name is read too, so the switch and the readout can be
    // on from process start: OK_TEXTURE_FORCEANISO / OK_TEXTURE_LOGSAMPLER.
    // The environment wins over the cvar when it is set, including when it says 0. It used to be the other way round
    // ("a non-zero cvar first"), which worked only while the cvar's default was 0: once the default became 1 that
    // branch would have swallowed OK_TEXTURE_FORCEANISO=0 and the two legs of an A/B would both have been "on"
    // (2026-12-02 -- the same shape as the OK_FORGE_ALPHA_DEPTH mistake, where an override made the comparison
    // on-against-on).
    FString Env=FString(Name).Replace(TEXT("."),TEXT("_")).ToUpper();
    if(!Env.StartsWith(TEXT("OK_")))Env=TEXT("OK_")+Env;
    const FString Value=FPlatformMisc::GetEnvironmentVariable(*Env);
    if(!Value.IsEmpty())return FCString::Atoi(*Value);
    const IConsoleVariable* Var=IConsoleManager::Get().FindConsoleVariable(Name);
    return Var?Var->GetInt():Fallback;
}
static TextureFilter OKRuntimeSourceFilter(int32 SourceFilter)
{
    return TOKTextureFilterTable<TextureFilter>::Resolve(SourceFilter,
        OKRuntimeTextureCVar(TEXT("ok.Texture.ForceAniso"),1)!=0,
        // `ok.Texture.PointAsBilinear` (off by default; OK_TEXTURE_POINTASBILINEAR also works, and the environment
        // wins over the cvar above). This is the copy the card reader actually runs.
        OKRuntimeTextureCVar(TEXT("ok.Texture.PointAsBilinear"),0)!=0,
        TF_Nearest,TF_Bilinear,TF_Trilinear,TF_Default);
}
// `ok.Texture.LogSampler`: what this texture is actually sampled with. A readout, so that "the cvar did nothing" is
// never the evidence on its own: it names the texture size, its filter, the sampler filter the engine resolves that
// to, its LOD group and that group's anisotropy override.
static void OKLogRuntimeMaterialSampler(const UTexture2D* Tex,const FString& Identity)
{
    if(Tex==nullptr||OKRuntimeTextureCVar(TEXT("ok.Texture.LogSampler"))==0)return;
    UDeviceProfile* Profile=UDeviceProfileManager::Get().GetActiveProfile();
    if(Profile==nullptr)return;
    const UTextureLODSettings& Lod=Profile->GetTextureLODSettings()?*Profile->GetTextureLODSettings():*Profile;
    const ETextureSamplerFilter Resolved=Lod.GetSamplerFilter(Tex);
    const TCHAR* Names[]={TEXT("Point"),TEXT("Bilinear"),TEXT("Trilinear"),TEXT("AnisotropicPoint"),TEXT("AnisotropicLinear")};
    const int32 GroupAniso=Lod.GetTextureLODGroup(Tex->LODGroup).MaxAniso;
    UE_LOG(LogTemp,Display,TEXT("OK runtime material sampler: %dx%d filter=%d resolved=%s group=%d groupMaxAniso=%d r.MaxAnisotropy=%d id=%s"),
        Tex->GetSizeX(),Tex->GetSizeY(),int32(Tex->Filter),
        Names[FMath::Clamp(int32(Resolved),0,4)],int32(Tex->LODGroup),GroupAniso,
        OKRuntimeTextureCVar(TEXT("r.MaxAnisotropy")),*Identity.Left(24));
}

bool OKPrepareRuntimeTexture(const TArray<uint8>& Bytes,const FKKRuntimeTextureSettings& S,FKKRuntimePreparedTexture& Out,FString& Error){
 if(S.Filter<0||S.Filter>2||S.WrapU<0||S.WrapU>2||S.WrapV<0||S.WrapV>2){Error=TEXT("Runtime texture settings unsupported");return false;}
 const FString Hash=FSHA1::HashBuffer(Bytes.GetData(),Bytes.Num()).ToString();
 return PrepareSharedRuntimeTexture(PreparedTextureKey(Hash,S),Hash,Bytes.GetData(),Bytes.Num(),S,Out,Error);
}

UTexture2D* OKCreateRuntimePreparedTexture(const FKKRuntimePreparedTexture& T,FString& Error){
 check(IsInGameThread());if(T.Settings.Filter<0||T.Settings.Filter>2||T.Settings.WrapU<0||T.Settings.WrapU>2||T.Settings.WrapV<0||T.Settings.WrapV>2){Error=TEXT("Runtime texture sampler invalid");return nullptr;}if(T.Mips.IsEmpty()){Error=TEXT("Runtime texture mips absent");return nullptr;}
 int32 Width=T.Mips[0].Width,Height=T.Mips[0].Height;
 int32 Expected=1;for(int32 W=Width,H=Height;W>1||H>1;W=FMath::Max(1,W/2),H=FMath::Max(1,H/2))++Expected;if(T.Mips.Num()!=Expected){Error=TEXT("Runtime texture mip count invalid");return nullptr;}
 for(const auto& M:T.Mips){if(M.Width!=Width||M.Height!=Height||Width<=0||Height<=0||Width>OKRuntimeTextureMaxSide()||Height>OKRuntimeTextureMaxSide()||int64(Width)*Height*4!=M.BGRA.Num()){Error=TEXT("Runtime texture mip chain invalid");return nullptr;}Width=FMath::Max(1,Width/2);Height=FMath::Max(1,Height/2);}
 if(T.Mips.Last().Width!=1||T.Mips.Last().Height!=1){Error=TEXT("Runtime texture mip chain incomplete");return nullptr;}
 const FString Identity=T.PixelIdentity.IsEmpty()?RuntimeTextureIdentity(T):T.PixelIdentity;++RuntimeTextureStats.Requests;
 if(auto* Existing=RuntimeTextureCache.Find(Identity))if(auto* Texture=Existing->Get()){KeepRecentRuntimeTexture(Texture);++RuntimeTextureStats.Hits;for(const auto& M:T.Mips)RuntimeTextureStats.AvoidedPixelBytes+=M.BGRA.Num();Error.Reset();return Texture;}
 // Weak ownership permits collection after the last material leaves a scene.
 // Amortized pruning bounds stale metadata without a full scan every frame.
 if(RuntimeTextureStats.Requests%256==0)for(auto It=RuntimeTextureCache.CreateIterator();It;++It)if(!It.Value().IsValid())It.RemoveCurrent();
 // Low-memory PC: start at the first mip within the cap (the identity above stays the full chain's, so the cache is one
 // per source either way), and the CPU copy of the pixels goes once the GPU has them.
 const bool Low=OKRuntimeLowMemory();int32 First=0;
 if(Low){const int32 Cap=FMath::Max(16,CVarOKRuntimeTextureLowMemoryMaxSize.GetValueOnGameThread());while(First+1<T.Mips.Num()&&FMath::Max(T.Mips[First].Width,T.Mips[First].Height)>Cap)++First;}
 auto* Tex=UTexture2D::CreateTransient(T.Mips[First].Width,T.Mips[First].Height,PF_B8G8R8A8);if(!Tex){Error=TEXT("Runtime texture allocation failed");return nullptr;}
 OKLogKeptTextureLife(TEXT("created"),Tex,0);
 for(int32 I=First;I<T.Mips.Num();++I){auto* M=I>First?new FTexture2DMipMap():&Tex->GetPlatformData()->Mips[0];if(I>First)Tex->GetPlatformData()->Mips.Add(M);M->SizeX=T.Mips[I].Width;M->SizeY=T.Mips[I].Height;M->SizeZ=1;M->BulkData.Lock(LOCK_READ_WRITE);void* Bytes=M->BulkData.Realloc(T.Mips[I].BGRA.Num());FMemory::Memcpy(Bytes,T.Mips[I].BGRA.GetData(),T.Mips[I].BGRA.Num());M->BulkData.Unlock();
 }
 auto Wrap=[](int32 V){return V==1?TA_Clamp:V==2?TA_Mirror:TA_Wrap;};Tex->SRGB=T.Settings.SRGB;Tex->Filter=OKRuntimeSourceFilter(T.Settings.Filter);Tex->AddressX=Wrap(T.Settings.WrapU);Tex->AddressY=Wrap(T.Settings.WrapV);
 // Transient textures own their complete small mip chain; this is not cooked streaming.
 Tex->NeverStream=true;Tex->UpdateResource();OKLogRuntimeMaterialSampler(Tex,Identity);if(Low)OKDropRuntimeTexturePixelsAfterFrame(Tex);RuntimeTextureCache.Add(Identity,Tex);KeepRecentRuntimeTexture(Tex);++RuntimeTextureStats.Created;Error.Reset();return Tex;
}
