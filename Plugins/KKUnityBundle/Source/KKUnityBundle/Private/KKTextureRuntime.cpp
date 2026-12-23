#include "KKTextureRuntime.h"
#include "DeviceProfiles/DeviceProfile.h"
#include "DeviceProfiles/DeviceProfileManager.h"
#include "Engine/TextureLODSettings.h"
#include "ok_texture_filter.h"
#include "UObject/StrongObjectPtr.h"
#include "ok_extract.h"
#include "Engine/Texture2D.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "Modules/ModuleManager.h"
#include "Misc/SecureHash.h"
#include "Compression/lz4.h"
#include "Misc/ScopeLock.h"
#include "UObject/ObjectKey.h"
#include "UObject/UObjectIterator.h"
#include "ok_raw_texture.h"
#include "KKRustExtract.h"
#include "RenderingThread.h"
#include "HAL/IConsoleManager.h"
#include "Async/ParallelFor.h"
#include "RHICommandList.h"
#include "TextureResource.h"
#include "Async/Async.h"
#include "KKRuntimeMaterial.h"

static void ExtendEncodedMipChain(TArray<FOKEncodedMip>& Mips,bool bParallel=false);

// Diagnostic (log only, default off), for the GPU page fault of 2026-11-19: with D3D12.TrackAllAllocations on,
// the faulting address landed inside a RELEASED B8G8R8A8 texture named Texture2D_<n> plus the 64 MB
// "PoolAllocator Heap" behind it, about 2850 frames (~40 s, ~5 cards) before the fault. Those three clues
// (auto-named UObject, PF_B8G8R8A8, size taken from the card's own mip) fit the textures created here, but the
// name pattern alone cannot tell them apart from any other CreateTransient caller, so this prints the join key
// the D3D12 report shows -- the UObject name -- at both ends of the lifetime.
// Unlike today's other instruments this one is visible on a CLEAN trip too: the creation lines print whether or
// not anything faults, so a trip with no lines means the knob did not arrive, which is what makes it readable.
static TAutoConsoleVariable<int32> CVarOKLogTextureLifetime(
    TEXT("ok.LogTextureLifetime"), 0,
    TEXT("Log runtime card textures as they are created and as the card switch releases them (diagnostic, off by default)."),
    ECVF_Default);

// Diagnostic knob (default 1 = today's behaviour). 0 stops the card-switch sweep AND the over-budget eviction,
// so a card's textures are never let go: a deliberate leak, for one question only -- does the GPU page fault
// need this release path? It must never ship at 0; see the registered reading in the cell that uses it.
static TAutoConsoleVariable<int32> CVarOKRuntimeTextureRelease(
    TEXT("ok.RuntimeTextureRelease"), 1,
    TEXT("1 (default) releases a card's unused runtime textures at a card switch and over budget; 0 keeps every one (diagnostic leak)."),
    ECVF_Default);
// The source's own `m_Aniso` is 1 on every texture of a card, but the original does not sample with it: its
// GraphicsSettings mod sets QualitySettings.anisotropicFiltering = ForceEnable (keelhauled.graphicssettings.cfg,
// "Improves distant textures when they are being viewed from indirect angles"), which overrides every texture to
// aniso 9. Unity Bilinear therefore becomes TF_Bilinear here -- an isotropic sampler, which picks its mip from the
// LONGER screen axis and so blurs a surface seen at a slant. 1 creates those textures as TF_Default instead, which
// takes the group's anisotropic sampler (`r.MaxAnisotropy` caps it).
// On by default since 2026-12-02. All 101 CrowdAPNG cards were rendered with it off and on and compared inside the
// 3D view only (Tools/image_region_diff.lua -- the whole window is decided by the loading toast and the FPS
// read-out, not by the character). Two runs of the SAME configuration differ by at most 0.39 in the worst 24x24
// tile with no pixel past 80, so anything over 0.78 is a real change; 100 of 101 cards changed and none for the
// worse. What comes back is fine texture seen at a slant: fishnet (C027, the grazing patch keeps 24.9% -> 35.2%
// of the frontal patch's gradient), cuff stripes (C019), a ribbon's stripes that had been averaged into flat
// colour (C095), lace (C089). Skin seams, outlines, irises and hair are unchanged.
static TAutoConsoleVariable<int32> CVarOKTextureForceAniso(
    TEXT("ok.Texture.ForceAniso"), 1,
    TEXT("1 (default): card textures whose source filter is Bilinear/Trilinear are created as TF_Default so the sampler can be anisotropic (what the original's QualitySettings ForceEnable does); 0: TF_Bilinear/TF_Trilinear, an isotropic sampler."),
    ECVF_Default);
// Measurement switch for the eyeline's lower edge; see ok_texture_filter.h for what it answers and why it is off
// by default. Named for what it does to every Point-source texture, not for the eyeline: it is not part-specific.
static TAutoConsoleVariable<int32> CVarOKTexturePointAsBilinear(
    TEXT("ok.Texture.PointAsBilinear"), 0,
    TEXT("1: card textures whose source filter is Point are created as bilinear (or TF_Default with ok.Texture.ForceAniso) instead of TF_Nearest. Measurement switch, off by default."),
    ECVF_Default);
// The filter a source sampler state becomes here. `filter` is Unity's FilterMode: 0 Point, 1 Bilinear, 2 Trilinear.
static TextureFilter OKRuntimeTextureFilter(const OkTextureSettings* Settings)
{
    // One table, shared with KKRuntimePose (ok_texture_filter.h). Do not write a second copy here.
    return TOKTextureFilterTable<TextureFilter>::Resolve(Settings ? Settings->filter : 1,
        CVarOKTextureForceAniso.GetValueOnAnyThread() != 0,
        CVarOKTexturePointAsBilinear.GetValueOnAnyThread() != 0,
        TF_Nearest, TF_Bilinear, TF_Trilinear, TF_Default);
}
// `ok.Texture.LogSampler` prints what a card texture will actually be sampled with: the filter it was given,
// the sampler filter the engine resolves that to, its LOD group and that group's anisotropy override. Written
// because "r.MaxAnisotropy did nothing" is not evidence on its own -- a sampler state is built once with the
// texture, so a cvar changed afterwards cannot move it, and the texture's filter may not even be the one bound.
static TAutoConsoleVariable<int32> CVarOKTextureLogSampler(
    TEXT("ok.Texture.LogSampler"), 0,
    TEXT("1: log each card texture's filter, resolved sampler filter, LOD group and that group's MaxAniso as it is created (diagnostic, off by default)."),
    ECVF_Default);
void OKLogRuntimeTextureSampler(const UTexture2D* Tex,const TCHAR* Where)
{
    if (CVarOKTextureLogSampler.GetValueOnAnyThread() == 0 || Tex == nullptr) return;
    const UTextureLODSettings& Lod = UDeviceProfileManager::Get().GetActiveProfile()->GetTextureLODSettings()
        ? *UDeviceProfileManager::Get().GetActiveProfile()->GetTextureLODSettings()
        : *UDeviceProfileManager::Get().GetActiveProfile();
    const ETextureSamplerFilter Resolved = Lod.GetSamplerFilter(Tex);
    const FTextureLODGroup& Group = Lod.GetTextureLODGroup(Tex->LODGroup);
    static const TCHAR* Names[] = {TEXT("Point"), TEXT("Bilinear"), TEXT("Trilinear"), TEXT("AnisotropicPoint"), TEXT("AnisotropicLinear")};
    const int32 R = int32(Resolved);
    UE_LOG(LogTemp, Display, TEXT("OK texture sampler [%s]: %dx%d filter=%d resolved=%s group=%d groupMaxAniso=%d r.MaxAnisotropy=%d"),
        Where, Tex->GetSizeX(), Tex->GetSizeY(), int32(Tex->Filter),
        (R >= 0 && R < UE_ARRAY_COUNT(Names)) ? Names[R] : TEXT("?"),
        int32(Tex->LODGroup), Group.MaxAniso,
        IConsoleManager::Get().FindConsoleVariable(TEXT("r.MaxAnisotropy")) ? IConsoleManager::Get().FindConsoleVariable(TEXT("r.MaxAnisotropy"))->GetInt() : -1);
}
KKUNITYBUNDLE_API void OKLogRuntimeTextureLife(const TCHAR* Event, const UTexture2D* Tex, int64 Bytes)
{
    if (CVarOKLogTextureLifetime.GetValueOnAnyThread() == 0 || Tex == nullptr) return;
    const FTexturePlatformData* Data = Tex->GetPlatformData();
    const int32 W = Data && Data->Mips.Num() ? Data->Mips[0].SizeX : 0;
    const int32 H = Data && Data->Mips.Num() ? Data->Mips[0].SizeY : 0;
    UE_LOG(LogTemp, Display, TEXT("OK texture lifetime: %s name=%s %dx%d mips=%d bytes=%lld frame=%u"),
        Event, *Tex->GetFName().ToString(), W, H, Data ? Data->Mips.Num() : 0, Bytes, GFrameNumber);
}
TArray<FOKEncodedMip> OKBuildEncodedMipChain(const TArray<uint8>& BGRA, int32 Width, int32 Height, bool bParallel)
{
    TArray<FOKEncodedMip> Mips;
    if (Width <= 0 || Height <= 0 || int64(Width) * Height * 4 != BGRA.Num()) return Mips;
    FOKEncodedMip Top; Top.Width=Width; Top.Height=Height; Top.Bytes=BGRA; Mips.Add(MoveTemp(Top));
    ExtendEncodedMipChain(Mips,bParallel);
    return Mips;
}

// The chain below Mips[0] (the top level already in place, moved in by the caller).
static void ExtendEncodedMipChain(TArray<FOKEncodedMip>& Mips,bool bParallel)
{
    while (Mips.Last().Width > 1 || Mips.Last().Height > 1) {
        const FOKEncodedMip& Src=Mips.Last();
        FOKEncodedMip Dst; Dst.Width=FMath::Max(1, Src.Width/2); Dst.Height=FMath::Max(1, Src.Height/2);
        Dst.Bytes.SetNumUninitialized(Dst.Width*Dst.Height*4);
        if(Src.Width==Dst.Width*2 && Src.Height==Dst.Height*2){
            // For an exact 2:1 reduction, normalized bilinear sampling is
            // the four encoded texels' mean. Integer division preserves the
            // native floor rule, including alpha=127 at a half-coverage edge.
            ParallelFor(Dst.Height,[&](int32 Y){for(int32 X=0;X<Dst.Width;++X){
                const int32 A=(Y*2*Src.Width+X*2)*4,B=A+Src.Width*4,D=(Y*Dst.Width+X)*4;
                for(int32 C=0;C<4;++C)Dst.Bytes[D+C]=uint8((uint32(Src.Bytes[A+C])+Src.Bytes[A+4+C]+Src.Bytes[B+C]+Src.Bytes[B+4+C])/4);
            }},!bParallel||Dst.Height<64);
            Mips.Add(MoveTemp(Dst));continue;
        }
        for (int32 Y=0; Y<Dst.Height; ++Y) for (int32 X=0; X<Dst.Width; ++X) {
            // Texel centers also handle odd and 1xN textures, matching a
            // normalized-UV linear minification blit instead of cropping edges.
            const float SX=(X+0.5f)*Src.Width/Dst.Width-0.5f, SY=(Y+0.5f)*Src.Height/Dst.Height-0.5f;
            const int32 X0=FMath::Clamp(FMath::FloorToInt(SX),0,Src.Width-1), X1=FMath::Min(X0+1,Src.Width-1);
            const int32 Y0=FMath::Clamp(FMath::FloorToInt(SY),0,Src.Height-1), Y1=FMath::Min(Y0+1,Src.Height-1);
            const float FX=SX-FMath::FloorToFloat(SX), FY=SY-FMath::FloorToFloat(SY);
            for (int32 C=0; C<4; ++C) {
                auto P=[&](int32 PX,int32 PY){return float(Src.Bytes[(PY*Src.Width+PX)*4+C]);};
                const float V=FMath::Lerp(FMath::Lerp(P(X0,Y0),P(X1,Y0),FX),FMath::Lerp(P(X0,Y1),P(X1,Y1),FX),FY);
                // The native D3D11 RenderTexture mip1 writes the encoded
                // 127.5 average as 127. Rounding to 128 changes the result
                // of a 0.5 alpha clip on masked hair and clothing.
                Dst.Bytes[(Y*Dst.Width+X)*4+C]=uint8(FMath::Clamp(FMath::FloorToInt(V),0,255));
            }
        }
        Mips.Add(MoveTemp(Dst));
    }
}

static void OKApplyRuntimeTextureSettings(UTexture2D* Tex,const OkTextureSettings* Settings,bool bFallbackClamp)
{
    auto Wrap=[](int32 Mode){return Mode==1?TA_Clamp:Mode==2?TA_Mirror:TA_Wrap;};
    Tex->SRGB=Settings?Settings->srgb!=0:true;
    Tex->Filter=OKRuntimeTextureFilter(Settings);
    Tex->AddressX=Settings?Wrap(Settings->wrap_u):(bFallbackClamp?TA_Clamp:TA_Wrap);
    Tex->AddressY=Settings?Wrap(Settings->wrap_v):(bFallbackClamp?TA_Clamp:TA_Wrap);
    Tex->NeverStream=true;
    const double UploadStart=FPlatformTime::Seconds();Tex->UpdateResource();OKTextureCreateStats().UploadSeconds+=FPlatformTime::Seconds()-UploadStart;
    OKLogRuntimeTextureSampler(Tex,TEXT("create"));
}

// Low-memory PC (OKRuntimeLowMemory, KKRuntimeMaterial.h): the first mip within kk.RuntimeTextureLowMemoryMaxSize, and
// the CPU copy of the pixels dropped at the end of the frame it was uploaded in (OKDropRuntimeTexturePixelsAfterFrame;
// a caller that changes the texture's settings later calls OKRestoreRuntimeTexturePixels first) (Docs/STREET_CITY_STREAMING_LOWSPEC_20261114.md: ten
// heroines held 1.9 GB of uncompressed 1024x1024 textures in VRAM and the same again in RAM).
template<typename TMipArray,typename TSize>
static int32 OKLowMemoryFirstMip(const TMipArray& Mips,TSize Size){
    if(!OKRuntimeLowMemory())return 0;
    static IConsoleVariable* Cap=IConsoleManager::Get().FindConsoleVariable(TEXT("kk.RuntimeTextureLowMemoryMaxSize"));
    const int32 Max=FMath::Max(16,Cap?Cap->GetInt():512);int32 First=0;
    while(First+1<Mips.Num()&&Size(Mips[First])>Max)++First;
    return First;
}
static UTexture2D* CreatePreparedTexture(const TArray<FOKEncodedMip>& Mips,
    const OkTextureSettings* Settings,bool bFallbackClamp)
{
    if(Mips.IsEmpty())return nullptr;
    const int32 First=OKLowMemoryFirstMip(Mips,[](const FOKEncodedMip& M){return FMath::Max(M.Width,M.Height);});
    UTexture2D* Tex=UTexture2D::CreateTransient(Mips[First].Width,Mips[First].Height,PF_B8G8R8A8);
    if(!Tex)return nullptr;
    OKLogRuntimeTextureLife(TEXT("created(prepared)"), Tex, 0);
    for (int32 I=First; I<Mips.Num(); ++I) {
        FTexture2DMipMap* Mip=I==First ? &Tex->GetPlatformData()->Mips[0] : new FTexture2DMipMap();
        if (I>First) Tex->GetPlatformData()->Mips.Add(Mip);
        Mip->SizeX=Mips[I].Width;Mip->SizeY=Mips[I].Height;Mip->SizeZ=1;
        Mip->BulkData.Lock(LOCK_READ_WRITE);
        void* Data=Mip->BulkData.Realloc(Mips[I].Bytes.Num());
        FMemory::Memcpy(Data,Mips[I].Bytes.GetData(),Mips[I].Bytes.Num());Mip->BulkData.Unlock();
    }
    OKApplyRuntimeTextureSettings(Tex,Settings,bFallbackClamp);OKDropRuntimeTexturePixelsAfterFrame(Tex);return Tex;
}

namespace {TArray<TPair<TObjectKey<UTexture>,TArray<FColor>>> GIrisGiven;}	// the last few, each read once
void OKGiveIrisPixels(UTexture* Iris,const TArray<uint8>& BGRA)
{
    check(IsInGameThread());
    GIrisGiven.RemoveAll([Iris](const auto& G){return G.Key==TObjectKey<UTexture>(Iris);});
    if(GIrisGiven.Num()>=4)GIrisGiven.RemoveAt(0);
    GIrisGiven.Emplace(Iris,TArray<FColor>(reinterpret_cast<const FColor*>(BGRA.GetData()),BGRA.Num()/sizeof(FColor)));
}
// The pixels come back from the GPU: a runtime texture keeps none here, on the street nothing else holds them either.
static bool OKReadIris(UTexture2D* Source,TArray<FColor>& Pixels)
{
    FTextureResource* Resource=Source?Source->GetResource():nullptr;
    if(!Resource)return false;
    const int32 Width=Source->GetSizeX(),Height=Source->GetSizeY();
    if(const int32 At=GIrisGiven.IndexOfByPredicate([Source](const auto& G){return G.Key==TObjectKey<UTexture>(Source);});At!=INDEX_NONE)
    {
        Pixels=MoveTemp(GIrisGiven[At].Value);GIrisGiven.RemoveAt(At);
        if(Pixels.Num()==Width*Height)return true;
    }
    FlushRenderingCommands();
    ENQUEUE_RENDER_COMMAND(OKReadIris)([Resource,Width,Height,&Pixels](FRHICommandListImmediate& Commands){
        if(FRHITexture* Texture=Resource->GetTexture2DRHI())Commands.ReadSurfaceData(Texture,FIntRect(0,0,Width,Height),Pixels,FReadSurfaceDataFlags(RCM_UNorm));});
    FlushRenderingCommands();
    UE_LOG(LogTemp,Display,TEXT("Iris read: %s %dx%d format=%d read=%d"),*Source->GetName(),Width,Height,int32(Source->GetPixelFormat()),Pixels.Num());
    return Pixels.Num()==Width*Height;
}
static UTexture* OKIrisLike(UTexture2D* Source,const TArray<FColor>& Pixels)
{
    TArray<uint8> BGRA;BGRA.Append(reinterpret_cast<const uint8*>(Pixels.GetData()),Pixels.Num()*sizeof(FColor));
    const TArray<FOKEncodedMip> Mips=OKBuildEncodedMipChain(BGRA,Source->GetSizeX(),Source->GetSizeY());
    UTexture2D* Made=CreatePreparedTexture(Mips,nullptr,true);
    if(Made){Made->SRGB=Source->SRGB;Made->Filter=Source->Filter;Made->AddressX=Source->AddressX;Made->AddressY=Source->AddressY;Made->UpdateResource();OKGiveIrisPixels(Made,BGRA);}
    return Made;
}
namespace {struct FRecolored{TArray<FColor> Pixels;FVector3f Asked=FVector3f(0.f,1.f,1.f);FOKIrisMarks Marked;TStrongObjectPtr<UTexture> Shown;};TMap<TObjectKey<UTexture>,FRecolored> GIrisRecolored;}
UTexture* OKIrisRecolored(UTexture* Iris,float Hue,float Saturation,float Value,const FOKIrisMarks& Marks)
{
    check(IsInGameThread());
    TMap<TObjectKey<UTexture>,FRecolored>& Made=GIrisRecolored;
    UTexture2D* Source=Cast<UTexture2D>(Iris);const FVector3f Asked(Hue,Saturation,Value);
    if(!Source||(Asked==FVector3f(0.f,1.f,1.f)&&!Marks.Any()))return Iris;
    FRecolored& R=Made.FindOrAdd(Iris);
    if(R.Pixels.IsEmpty()&&!OKReadIris(Source,R.Pixels)){R.Pixels.Reset();return Iris;}
    if(R.Shown&&R.Asked==Asked&&R.Marked==Marks)return R.Shown.Get();
    TArray<FColor> Pixels=R.Pixels;
    if(ok_iris_recolor(reinterpret_cast<uint8_t*>(Pixels.GetData()),Source->GetSizeX(),Source->GetSizeY(),Hue,Saturation,Value)!=0)return Iris;
    for(int32 I=0;I<2;++I){const FVector4f& M=Marks.Shape[I];const FVector3f& C=Marks.Colour[I];
        if(M.X>0.f&&ok_iris_mark(reinterpret_cast<uint8_t*>(Pixels.GetData()),Source->GetSizeX(),Source->GetSizeY(),int32(M.X),M.Y,M.Z,M.W,C.X,C.Y,C.Z)!=0)return Iris;}
    UTexture* Shown=OKIrisLike(Source,Pixels);if(!Shown)return Iris;
    R.Asked=Asked;R.Marked=Marks;R.Shown.Reset(Shown);return Shown;
}
// Each iris's own without its highlights, once (OKIrisWithoutHighlights, or OKPrepareIrisWithoutHighlights ahead).
static TMap<TObjectKey<UTexture>,TStrongObjectPtr<UTexture>> GIrisWithoutHighlights;
static TSet<TObjectKey<UTexture>> GIrisPreparing;
void OKForgetIris(UTexture* Iris){check(IsInGameThread());GIrisWithoutHighlights.Remove(Iris);GIrisRecolored.Remove(Iris);GIrisGiven.RemoveAll([Iris](const auto& G){return G.Key==TObjectKey<UTexture>(Iris);});}
// Every iris made again on its next ask (to measure the irises' first making, ahead or not).
static FAutoConsoleCommand GIrisCacheClear(TEXT("ok.IrisCacheClear"),TEXT("Forget the irises made without highlights"),
    FConsoleCommandDelegate::CreateLambda([](){UE_LOG(LogTemp,Display,TEXT("Iris cache cleared: %d"),GIrisWithoutHighlights.Num());GIrisWithoutHighlights.Reset();}));
void OKPrepareIrisWithoutHighlights(UTexture* Iris)
{
    // OKIrisWithoutHighlights' work without its waits (it flushed rendering twice, read the iris back and built its mips
    // on the game thread: 140 ms of the frame her one-on-one opened, 2026-11-12). Read back on the render thread, painted
    // and its mips made on a worker, the texture made on the game thread; till then OKIrisWithoutHighlights does it all
    // itself, as before.
    check(IsInGameThread());
    UTexture2D* Source=Cast<UTexture2D>(Iris);FTextureResource* Resource=Source?Source->GetResource():nullptr;
    if(!Resource||GIrisWithoutHighlights.Contains(Iris)||GIrisPreparing.Contains(Iris))return;
    GIrisPreparing.Add(Iris);UE_LOG(LogTemp,Display,TEXT("Iris highlights preparing: %s"),*Iris->GetName());
    const int32 Width=Source->GetSizeX(),Height=Source->GetSizeY();const TWeakObjectPtr<UTexture2D> Weak(Source);
    ENQUEUE_RENDER_COMMAND(OKPrepareIris)([Resource,Width,Height,Weak](FRHICommandListImmediate& Commands){
        TArray<FColor> Pixels;if(FRHITexture* Texture=Resource->GetTexture2DRHI())Commands.ReadSurfaceData(Texture,FIntRect(0,0,Width,Height),Pixels,FReadSurfaceDataFlags(RCM_UNorm));
        Async(EAsyncExecution::ThreadPool,[Pixels=MoveTemp(Pixels),Width,Height,Weak]()mutable{
            const bool bRead=Pixels.Num()==Width*Height;
            const bool bPainted=bRead&&ok_iris_without_highlights(reinterpret_cast<uint8_t*>(Pixels.GetData()),Width,Height)!=0;
            TArray<FOKEncodedMip> Mips;
            if(bPainted){TArray<uint8> BGRA;BGRA.Append(reinterpret_cast<const uint8*>(Pixels.GetData()),Pixels.Num()*sizeof(FColor));Mips=OKBuildEncodedMipChain(BGRA,Width,Height);}
            AsyncTask(ENamedThreads::GameThread,[Mips=MoveTemp(Mips),bRead,bPainted,Weak](){
                UTexture2D* Source=Weak.Get();if(Source)GIrisPreparing.Remove(Source);
                if(!Source||!bRead||GIrisWithoutHighlights.Contains(Source))return;
                UTexture* Result=Source;
                if(bPainted)if(UTexture2D* Made=CreatePreparedTexture(Mips,nullptr,true)){Made->SRGB=Source->SRGB;Made->Filter=Source->Filter;Made->AddressX=Source->AddressX;Made->AddressY=Source->AddressY;Made->UpdateResource();Result=Made;}
                UE_LOG(LogTemp,Display,TEXT("Iris highlights prepared: %s painted out=%d"),*Source->GetName(),int32(bPainted));
                GIrisWithoutHighlights.Add(Source,TStrongObjectPtr<UTexture>(Result));});
        });
    });
}
UTexture* OKIrisWithoutHighlights(UTexture* Iris)
{
    check(IsInGameThread());
    auto& Made=GIrisWithoutHighlights;
    if(!Iris)return nullptr;
    if(const auto* Known=Made.Find(Iris))return Known->Get();
    UTexture2D* Source=Cast<UTexture2D>(Iris);TArray<FColor> Pixels;
    if(!OKReadIris(Source,Pixels))return Iris;
    const int32 Width=Source->GetSizeX(),Height=Source->GetSizeY();
    UTexture* Result=Iris;
    const bool bPainted=ok_iris_without_highlights(reinterpret_cast<uint8_t*>(Pixels.GetData()),Width,Height)!=0;
    UE_LOG(LogTemp,Display,TEXT("Iris highlights: %s painted out=%d"),*Iris->GetName(),int32(bPainted));
    if(bPainted)if(UTexture* Clean=OKIrisLike(Source,Pixels))Result=Clean;
    Made.Add(Iris,TStrongObjectPtr<UTexture>(Result));return Result;
}

UTexture* OKClearEyeLayer()
{
    check(IsInGameThread());
    static TStrongObjectPtr<UTexture> Clear;
    if(!Clear){TArray<uint8> Pixel;Pixel.SetNumZeroed(4);Clear.Reset(OKCreateRuntimeTexture(Pixel,1,1,nullptr,true));}
    return Clear.Get();
}

UTexture2D* OKCreateRuntimeTexture(const TArray<uint8>& BGRA,int32 Width,int32 Height,
    const OkTextureSettings* Settings,bool bFallbackClamp)
{
 if(Width<=0||Height<=0||int64(Width)*Height*4!=BGRA.Num())return nullptr;
 TArray<FOKEncodedMip> Mips;
 if(Settings&&Settings->mip_policy==1)Mips=OKBuildEncodedMipChain(BGRA,Width,Height);
 else {FOKEncodedMip Top;Top.Width=Width;Top.Height=Height;Top.Bytes=BGRA;Mips.Add(MoveTemp(Top));}
 return CreatePreparedTexture(Mips,Settings,bFallbackClamp);
}
namespace {
struct FPackedMip {int32 Width=0,Height=0,RawBytes=0;bool Compressed=false;TArray<uint8> Payload;};
struct FPreparedPng {
 TArray<uint8> Source;TArray<FPackedMip> Mips;int64 Bytes=0;uint64 LastUse=0;FString Key;
};
// Kept uncompressed: LZ4 on every mip cost the worker its compression and the game thread a decompression plus an
// extra copy per texture (~15 ms for a 2048 map with mips), and memory is not what bounds the card reader.
TArray<FPackedMip> PackMips(TArray<FOKEncodedMip>&& Mips){
 TArray<FPackedMip> Packed;
 for(auto& Mip:Mips){FPackedMip P;P.Width=Mip.Width;P.Height=Mip.Height;P.RawBytes=Mip.Bytes.Num();
  P.Payload=MoveTemp(Mip.Bytes);P.Payload.Shrink();
  Packed.Add(MoveTemp(P));
 }
 return Packed;
}
UTexture2D* CreatePackedTexture(const FPreparedPng& Entry,const OkTextureSettings* Settings,bool Clamp){
 if(Entry.Mips.IsEmpty())return nullptr;
 // Uncompressed mips go straight into the texture's bulk data (one copy).
 if(!Entry.Mips.ContainsByPredicate([](const FPackedMip& P){return P.Compressed;})){
  // OK_FIRSTLOAD=C2: the top level goes in with the texture's creation (CreateTransient's image data) instead of
  // a zero-filled allocation that is then reallocated and overwritten.
  static const bool bDirectTop=[]{TArray<FString> O;FPlatformMisc::GetEnvironmentVariable(TEXT("OK_FIRSTLOAD")).ParseIntoArray(O,TEXT(","));for(FString& S:O)S.TrimStartAndEndInline();return O.Contains(TEXT("C2"))||O.Contains(TEXT("all"));}();
  // Low-memory PC: the first mip within the cap (OKLowMemoryFirstMip), so the direct top-level path is for full chains only.
  const int32 First=OKLowMemoryFirstMip(Entry.Mips,[](const FPackedMip& M){return FMath::Max(M.Width,M.Height);});
  const bool bDirect=bDirectTop&&First==0;
  UTexture2D* Tex=bDirect
   ?UTexture2D::CreateTransient(Entry.Mips[0].Width,Entry.Mips[0].Height,PF_B8G8R8A8,NAME_None,TConstArrayView64<uint8>(Entry.Mips[0].Payload.GetData(),Entry.Mips[0].Payload.Num()))
   :UTexture2D::CreateTransient(Entry.Mips[First].Width,Entry.Mips[First].Height,PF_B8G8R8A8);
  if(!Tex)return nullptr;
  OKLogRuntimeTextureLife(TEXT("created(packed)"), Tex, 0);
  for(int32 I=bDirect?1:First;I<Entry.Mips.Num();++I){
   FTexture2DMipMap* Mip=I==First?&Tex->GetPlatformData()->Mips[0]:new FTexture2DMipMap();
   if(I>First)Tex->GetPlatformData()->Mips.Add(Mip);
   Mip->SizeX=Entry.Mips[I].Width;Mip->SizeY=Entry.Mips[I].Height;Mip->SizeZ=1;
   Mip->BulkData.Lock(LOCK_READ_WRITE);
   FMemory::Memcpy(Mip->BulkData.Realloc(Entry.Mips[I].Payload.Num()),Entry.Mips[I].Payload.GetData(),Entry.Mips[I].Payload.Num());
   Mip->BulkData.Unlock();
  }
  OKApplyRuntimeTextureSettings(Tex,Settings,Clamp);OKDropRuntimeTexturePixelsAfterFrame(Tex);
  return Tex;
 }
 TArray<FOKEncodedMip> Mips;
 for(const auto& P:Entry.Mips){FOKEncodedMip M;M.Width=P.Width;M.Height=P.Height;
  if(P.Compressed){M.Bytes.SetNumUninitialized(P.RawBytes);if(LZ4_decompress_safe(reinterpret_cast<const char*>(P.Payload.GetData()),reinterpret_cast<char*>(M.Bytes.GetData()),P.Payload.Num(),P.RawBytes)!=P.RawBytes)return nullptr;}
  else M.Bytes=P.Payload;
  Mips.Add(MoveTemp(M));
 }
 return CreatePreparedTexture(Mips,Settings,Clamp);
}
TMap<FString,TSharedPtr<FPreparedPng,ESPMode::ThreadSafe>> PreparedPngs;
FCriticalSection PngMutex;
FOKPngCacheStats PngStats;uint64 PngClock=0;
// Uncompressed mips (a heavy card holds ~2 GiB of 2048 maps with their chains): an eighth of the physical memory,
// 1..8 GiB. A budget below one card makes its own textures evict each other and decode again on the game thread.
// Low-memory PC (OKRuntimeLowMemory): 512 MiB; the street decodes each heroine once, the reload cost is the card reader's.
static int64 PngCacheBudgetBytes(){return OKRuntimeLowMemory()?(512ll<<20):FMath::Clamp<int64>(int64(FPlatformMemory::GetConstants().TotalPhysical/8),1ll<<30,8ll<<30);}
}
FOKTextureCreateStats& OKTextureCreateStats(){static FOKTextureCreateStats Stats;return Stats;}
FOKPngCacheStats OKRuntimePngCacheStats(){check(IsInGameThread());FScopeLock Lock(&PngMutex);auto Stats=PngStats;Stats.Entries=PreparedPngs.Num();return Stats;}
void OKClearRuntimePngCache(){check(IsInGameThread());FScopeLock Lock(&PngMutex);PreparedPngs.Reset();PngStats={};PngClock=0;}
static void TrimPngCacheLocked(int64 MaxBytes){
 MaxBytes=FMath::Max<int64>(0,MaxBytes);
 while(PngStats.Bytes>MaxBytes&&!PreparedPngs.IsEmpty()){
  FString Oldest;uint64 Age=MAX_uint64;for(const auto& Pair:PreparedPngs)if(Pair.Value->LastUse<Age){Age=Pair.Value->LastUse;Oldest=Pair.Key;}
  PngStats.Bytes-=PreparedPngs.FindChecked(Oldest)->Bytes;PreparedPngs.Remove(Oldest);
 }
}
void OKTrimRuntimePngCache(int64 MaxBytes){check(IsInGameThread());FScopeLock Lock(&PngMutex);TrimPngCacheLocked(MaxBytes);}
static TSharedPtr<FPreparedPng,ESPMode::ThreadSafe> PreparePng(TConstArrayView<uint8> Png,bool Mipmapped,
 bool& bCacheHit,double& DecodeSeconds)
{
 bCacheHit=false;DecodeSeconds=0.;if(Png.Num()<16)return nullptr;
 FSHAHash Hash;FSHA1::HashBuffer(Png.GetData(),Png.Num(),Hash.Hash);
 const FString Key=Hash.ToString()+FString::Printf(TEXT("/%d/%d"),Png.Num(),Mipmapped?1:0);
 {FScopeLock Lock(&PngMutex);
  auto Cached=PreparedPngs.FindRef(Key);
  // Full compressed-byte equality preserves identity on hash collisions.
  if(Cached&&Cached->Source.Num()==Png.Num()&&!FMemory::Memcmp(Cached->Source.GetData(),Png.GetData(),Png.Num())){bCacheHit=true;++PngStats.Hits;Cached->LastUse=++PngClock;return Cached;}
  ++PngStats.Misses;
 }
 const double Begin=FPlatformTime::Seconds();
 // The caller loads the module on the game thread before dispatching work.
 // PNG, or the raw LZ4 container with OK_RAW_TEXTURES=1.
 TArray<uint8> Raw;int32 Width=0,Height=0;
 if(!OKDecodeSessionTexture(Png.GetData(),Png.Num(),Raw,Width,Height))return nullptr;
 DecodeSeconds=FPlatformTime::Seconds()-Begin;
 // OK_LOG_PNG_SIZE=1: what came in (the PNG's IHDR) beside what the decode made, and the decoded pixels' FNV, which is
 // the mip0_fnv that ok.Debug.DumpPartMaterial prints for the texture built from them (so a line can be tied to a part).
 static const bool bLogPngSize=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOG_PNG_SIZE"))==TEXT("1");
 if(bLogPngSize){
  const uint8* B=Png.GetData();const bool bPng=Png.Num()>=24&&B[0]==0x89&&B[1]=='P'&&B[2]=='N'&&B[3]=='G';
  const int32 IW=bPng?int32((B[16]<<24)|(B[17]<<16)|(B[18]<<8)|B[19]):-1,IH=bPng?int32((B[20]<<24)|(B[21]<<16)|(B[22]<<8)|B[23]):-1;
  uint64 H=14695981039346656037ull;for(const uint8 C:Raw){H^=C;H*=1099511628211ull;}
  UE_LOG(LogTemp,Display,TEXT("OK png size: ihdr=%s decoded=%dx%d png_bytes=%d raw_bytes=%d raw_fnv=%016llx %s"),
   bPng?*FString::Printf(TEXT("%dx%d"),IW,IH):TEXT("?x?(not png)"),Width,Height,Png.Num(),Raw.Num(),H,(bPng&&(IW!=Width||IH!=Height))?TEXT("CHANGED"):TEXT("same"));
 }
 auto Entry=MakeShared<FPreparedPng,ESPMode::ThreadSafe>();Entry->Source=TArray<uint8>(Png.GetData(),Png.Num());Entry->Key=Key;
 // The decoded pixels become the top level as they are (no copy), the chain is built under it.
 TArray<FOKEncodedMip> Mips;
 {FOKEncodedMip Top;Top.Width=Width;Top.Height=Height;Top.Bytes=MoveTemp(Raw);Mips.Add(MoveTemp(Top));}
 if(Mipmapped)ExtendEncodedMipChain(Mips);
 Entry->Mips=PackMips(MoveTemp(Mips));
 Entry->Bytes=Entry->Source.Num();for(const auto& Mip:Entry->Mips)Entry->Bytes+=Mip.Payload.Num();
 if(Entry->Bytes<=PngCacheBudgetBytes()){
  FScopeLock Lock(&PngMutex);Entry->LastUse=++PngClock;
  // Collision replacement and LRU eviction account for all retained pixel bytes.
  if(auto Previous=PreparedPngs.FindRef(Key)){PngStats.Bytes-=Previous->Bytes;PreparedPngs.Remove(Key);}
  TrimPngCacheLocked(PngCacheBudgetBytes()-Entry->Bytes);
  PreparedPngs.Add(Key,Entry);PngStats.Bytes+=Entry->Bytes;
 }
 return Entry;
}
void OKPrecacheRuntimePng(const TArray<uint8>& Png,bool Mipmapped){bool Hit=false;double Decode=0;PreparePng(Png,Mipmapped,Hit,Decode);}
void OKPrecacheRuntimePngView(const uint8* Bytes,int32 Length,bool Mipmapped){bool Hit=false;double Decode=0;if(Bytes&&Length>0)PreparePng(TConstArrayView<uint8>(Bytes,Length),Mipmapped,Hit,Decode);}
namespace {
// Texture -> what it was made from (source bytes and sampler settings), for content-keyed material reuse.
TMap<FObjectKey,FString> OKRuntimeTextureContentKeys;
}
FString OKRuntimeTextureContentKey(const UTexture* Texture){
 check(IsInGameThread());const FString* Key=Texture?OKRuntimeTextureContentKeys.Find(FObjectKey(Texture)):nullptr;return Key?*Key:FString();
}
UTexture2D* OKCreateRuntimeTextureFromPng(const TArray<uint8>& Png,const OkTextureSettings* Settings,
 bool bFallbackClamp,bool& bCacheHit,double& DecodeSeconds){
 check(IsInGameThread());FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
 const double LookupStart=FPlatformTime::Seconds();
 auto Entry=PreparePng(Png,Settings&&Settings->mip_policy==1,bCacheHit,DecodeSeconds);
 const double CreateStart=FPlatformTime::Seconds();
 UTexture2D* Tex=Entry?CreatePackedTexture(*Entry,Settings,bFallbackClamp):nullptr;
 auto& Stats=OKTextureCreateStats();Stats.LookupSeconds+=CreateStart-LookupStart;Stats.CreateSeconds+=FPlatformTime::Seconds()-CreateStart;++Stats.Count;
 if(Tex){
  if(OKRuntimeTextureContentKeys.Num()>16384)for(auto It=OKRuntimeTextureContentKeys.CreateIterator();It;++It)if(!It.Key().ResolveObjectPtr())It.RemoveCurrent();
  OKRuntimeTextureContentKeys.Add(FObjectKey(Tex),FString::Printf(TEXT("%s|%d|%d|%d|%d|%d"),*Entry->Key,int32(Tex->SRGB),int32(Tex->Filter),int32(Tex->AddressX),int32(Tex->AddressY),Tex->GetPlatformData()->Mips.Num()));
 }
 return Tex;
}

namespace {
struct FReadonlyTextureEntry {
    TWeakObjectPtr<UTexture2D> Texture;
    TArray<uint8> Source;
    uint64 LastUse=0;
    int32 Mips=0,Width=0,Height=0;
};
TMap<FString,FReadonlyTextureEntry> ReadonlyTextures;
FOKReadonlyTextureCacheStats ReadonlyStats;
uint64 ReadonlyClock=0;
constexpr int64 ReadonlySourceBudget=192ll*1024*1024;
// The textures of the characters just left (the other outfit, the previous card) are kept for a while: switching back
// made each of them again (its mip upload took 35-45 ms of the game thread). Bounded by their GPU size.
// They hold a refcount (TStrongObjectPtr), so GC cannot take them: a reference chain search reads
// "not currently reachable but it does have 1 refcount set". Another card never hits them (a different card
// means different PNG keys), so a card switch releases the ones its own load did not touch, at a known point
// on the game thread, instead of leaving them for whichever frame GC happens to land in.
struct FRecentTexture{TStrongObjectPtr<UTexture2D> Texture;int64 Bytes=0;bool bTouched=true;};
TArray<FRecentTexture> RecentTextures;
int64 RecentTextureBytes=0;
constexpr int64 RecentTextureBudget=768ll*1024*1024;
void KeepRecentTexture(UTexture2D* Tex)
{
    if(!Tex)return;
    const int32 Index=RecentTextures.IndexOfByPredicate([Tex](const FRecentTexture& E){return E.Texture.Get()==Tex;});
    if(Index!=INDEX_NONE){auto Entry=MoveTemp(RecentTextures[Index]);Entry.bTouched=true;RecentTextures.RemoveAt(Index);RecentTextures.Add(MoveTemp(Entry));return;}
    const int64 Bytes=int64(Tex->GetSizeX())*Tex->GetSizeY()*4*4/3;
    RecentTextures.Add(FRecentTexture{TStrongObjectPtr<UTexture2D>(Tex),Bytes,true});RecentTextureBytes+=Bytes;
    while(CVarOKRuntimeTextureRelease.GetValueOnAnyThread()!=0&&RecentTextureBytes>RecentTextureBudget&&RecentTextures.Num()>1){
        OKLogRuntimeTextureLife(TEXT("released(over budget)"), RecentTextures[0].Texture.Get(), RecentTextures[0].Bytes);
        RecentTextureBytes-=RecentTextures[0].Bytes;RecentTextures.RemoveAt(0);}
}
void TrimReadonlyTextures(int64 IncomingBytes)
{
    for(auto It=ReadonlyTextures.CreateIterator();It;++It) if(!It.Value().Texture.IsValid())
    {ReadonlyStats.SourceBytes-=It.Value().Source.Num();It.RemoveCurrent();}
    while(!ReadonlyTextures.IsEmpty() && (ReadonlyStats.SourceBytes+IncomingBytes>ReadonlySourceBudget || ReadonlyTextures.Num()>=4096))
    {
        FString Oldest;uint64 Age=MAX_uint64;
        for(const auto& Pair:ReadonlyTextures) if(Pair.Value.LastUse<Age){Age=Pair.Value.LastUse;Oldest=Pair.Key;}
        ReadonlyStats.SourceBytes-=ReadonlyTextures.FindChecked(Oldest).Source.Num();ReadonlyTextures.Remove(Oldest);
    }
}
}
FOKRecentTextureCacheStats OKRecentRuntimeTextureCacheStats()
{
    check(IsInGameThread());FOKRecentTextureCacheStats Stats;Stats.Entries=RecentTextures.Num();Stats.Bytes=RecentTextureBytes;
    for(const FRecentTexture& Entry:RecentTextures)if(!Entry.bTouched){++Stats.StaleEntries;Stats.StaleBytes+=Entry.Bytes;}
    return Stats;
}

// ok.LogTextureLifetime=2 adds a census: every live UTexture2D with its identity, written where a card switch
// releases textures. The point is the OUTER: a CreateTransient texture sits in the transient package, while one
// made by NewObject(SomeOuter) names its owner, so a faulting name can be traced even when no creation site we
// instrumented printed it. Game thread only, and it walks every texture object, so it is for diagnosis runs.
void OKCensusRuntimeTextures(const TCHAR* When)
{
    if (CVarOKLogTextureLifetime.GetValueOnAnyThread() < 2) return;
    int32 Count = 0;
    for (TObjectIterator<UTexture2D> It; It; ++It)
    {
        const UTexture2D* Tex = *It;
        if (!Tex) continue;
        const FTexturePlatformData* Data = Tex->GetPlatformData();
        const int32 W = Data && Data->Mips.Num() ? Data->Mips[0].SizeX : 0;
        const int32 H = Data && Data->Mips.Num() ? Data->Mips[0].SizeY : 0;
        const UObject* Outer = Tex->GetOuter();
        UE_LOG(LogTemp, Display, TEXT("OK texture census(%s): name=%s %dx%d fmt=%d outer=%s outerclass=%s flags=%x frame=%u"),
            When, *Tex->GetFName().ToString(), W, H,
            int32(Data ? Data->PixelFormat : PF_Unknown),
            Outer ? *Outer->GetName() : TEXT("-"),
            Outer ? *Outer->GetClass()->GetName() : TEXT("-"),
            uint32(Tex->GetFlags()), GFrameNumber);
        ++Count;
    }
    UE_LOG(LogTemp, Display, TEXT("OK texture census(%s): %d live UTexture2D, frame=%u"), When, Count, GFrameNumber);
}
void OKMarkRecentRuntimeTexturesStale()
{check(IsInGameThread());for(FRecentTexture& Entry:RecentTextures)Entry.bTouched=false;}
int32 OKReleaseStaleRecentRuntimeTextures(int64* OutBytes)
{
    check(IsInGameThread());int32 Released=0;int64 Bytes=0;
    OKCensusRuntimeTextures(TEXT("before release"));
    if(CVarOKRuntimeTextureRelease.GetValueOnAnyThread()==0){if(OutBytes)*OutBytes=0;return 0;}
    for(int32 Index=RecentTextures.Num()-1;Index>=0;--Index)
    {
        const FRecentTexture& Entry=RecentTextures[Index];
        if(Entry.bTouched&&Entry.Texture.IsValid())continue;
        // The strong reference goes here, so this is where the texture becomes collectable.
        OKLogRuntimeTextureLife(TEXT("released(stale on card switch)"), Entry.Texture.Get(), Entry.Bytes);
        Bytes+=Entry.Bytes;RecentTextureBytes-=Entry.Bytes;RecentTextures.RemoveAt(Index);++Released;
    }
    if(OutBytes)*OutBytes=Bytes;
    return Released;
}
void OKReleaseRecentRuntimeTextures()
{check(IsInGameThread());
 for(const FRecentTexture& Entry:RecentTextures)OKLogRuntimeTextureLife(TEXT("released(cache cleared)"),Entry.Texture.Get(),Entry.Bytes);
 RecentTextures.Reset();RecentTextureBytes=0;}
static FAutoConsoleCommand GOKRuntimeTextureCacheReport(TEXT("ok.RuntimeTextureCache"),
    TEXT("Report the runtime texture caches (the kept textures hold a refcount, so GC cannot take them)"),
    FConsoleCommandDelegate::CreateLambda([]
    {
        if(!IsInGameThread())return;
        const FOKRecentTextureCacheStats Recent=OKRecentRuntimeTextureCacheStats();
        const FOKReadonlyTextureCacheStats Readonly=OKReadonlyRuntimeTextureCacheStats();
        UE_LOG(LogTemp,Display,TEXT("OK runtime texture cache: kept %d textures %.1f MB (not touched by this card: %d / %.1f MB); identity entries %d %.1f MB hits=%llu misses=%llu"),
            Recent.Entries,double(Recent.Bytes)/1048576.,Recent.StaleEntries,double(Recent.StaleBytes)/1048576.,
            Readonly.Entries,double(Readonly.SourceBytes)/1048576.,Readonly.Hits,Readonly.Misses);
    }));
static FAutoConsoleCommand GOKRuntimeTextureCacheClear(TEXT("ok.RuntimeTextureCacheClear"),
    TEXT("Release every kept runtime texture now (a switch back to that card pays for its textures again)"),
    FConsoleCommandDelegate::CreateLambda([]
    {
        if(!IsInGameThread())return;
        const FOKRecentTextureCacheStats Before=OKRecentRuntimeTextureCacheStats();
        OKReleaseRecentRuntimeTextures();
        UE_LOG(LogTemp,Display,TEXT("OK runtime texture cache: released %d textures %.1f MB"),Before.Entries,double(Before.Bytes)/1048576.);
    }));
FOKReadonlyTextureCacheStats OKReadonlyRuntimeTextureCacheStats()
{check(IsInGameThread());auto Stats=ReadonlyStats;Stats.Entries=ReadonlyTextures.Num();return Stats;}
void OKClearReadonlyRuntimeTextureCache()
{check(IsInGameThread());ReadonlyTextures.Reset();ReadonlyStats={};ReadonlyClock=0;}
UTexture2D* OKAcquireReadonlyRuntimeTextureFromPng(const TArray<uint8>& Png,
    const OkTextureSettings* Settings,bool Clamp,bool& Hit,double& Decode)
{
    check(IsInGameThread());Hit=false;Decode=0.;if(Png.Num()<16)return nullptr;
    const auto Wrap=[](int32 Mode){return Mode==1?TA_Clamp:Mode==2?TA_Mirror:TA_Wrap;};
    const bool SRGB=Settings?Settings->srgb!=0:true;
    const TextureFilter Filter=OKRuntimeTextureFilter(Settings);
    const TextureAddress U=Settings?Wrap(Settings->wrap_u):(Clamp?TA_Clamp:TA_Wrap);
    const TextureAddress V=Settings?Wrap(Settings->wrap_v):(Clamp?TA_Clamp:TA_Wrap);
    const bool Mipmapped=Settings&&Settings->mip_policy==1;
    FSHAHash Hash;FSHA1::HashBuffer(Png.GetData(),Png.Num(),Hash.Hash);
    const FString Key=Hash.ToString()+FString::Printf(TEXT("/%d/%d/%d/%d/%d/%d"),Png.Num(),SRGB,int32(Filter),int32(U),int32(V),Mipmapped);
    if(auto* Entry=ReadonlyTextures.Find(Key)) if(Entry->Source==Png) if(auto* Tex=Entry->Texture.Get())
    {
        // Defensive check: a legacy mutable caller must not poison later loads.
        if(Tex->SRGB==SRGB&&Tex->Filter==Filter&&Tex->AddressX==U&&Tex->AddressY==V&&Tex->NeverStream
            &&Tex->GetPlatformData()&&Tex->GetPlatformData()->Mips.Num()==Entry->Mips
            &&Tex->GetSizeX()==Entry->Width&&Tex->GetSizeY()==Entry->Height)
        {Entry->LastUse=++ReadonlyClock;++ReadonlyStats.Hits;Hit=true;KeepRecentTexture(Tex);return Tex;}
        ++ReadonlyStats.MetadataRejections;
    }
    ++ReadonlyStats.Misses;
    bool DecodeHit=false;
    auto* Tex=OKCreateRuntimeTextureFromPng(Png,Settings,Clamp,DecodeHit,Decode);
    if(Tex&&Png.Num()<=ReadonlySourceBudget)
    {
        if(auto* Previous=ReadonlyTextures.Find(Key)){ReadonlyStats.SourceBytes-=Previous->Source.Num();ReadonlyTextures.Remove(Key);}
        TrimReadonlyTextures(Png.Num());
        FReadonlyTextureEntry Entry;Entry.Texture=Tex;Entry.Source=Png;Entry.LastUse=++ReadonlyClock;
        Entry.Mips=Tex->GetPlatformData()->Mips.Num();Entry.Width=Tex->GetSizeX();Entry.Height=Tex->GetSizeY();
        ReadonlyStats.SourceBytes+=Entry.Source.Num();ReadonlyTextures.Add(Key,MoveTemp(Entry));
        KeepRecentTexture(Tex);
    }
    return Tex;
}
