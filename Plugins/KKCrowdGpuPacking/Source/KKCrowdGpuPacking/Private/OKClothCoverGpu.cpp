#include "OKClothCoverGpu.h"
#include "OKRuntimeGpuDeform.h"
#include "GlobalShader.h"
#include "ShaderParameterStruct.h"
#include "RenderGraphUtils.h"
#include "RenderingThread.h"
#include "RHIGPUReadback.h"
#include "HAL/IConsoleManager.h"

// One shader type: ClothCover.usf MainCS runs the step it is given (EStep, its switch).
enum class EOKClothStep:uint32 {Skin=0,Follow,Rise,ClearCandidates,Clear,RiseHeld,Grow,RiseRing,PushAt,PushRing,FlipSet,FlipCheck,FlipApply,Result,ClearHits};
class FOKClothCoverCS:public FGlobalShader {
 DECLARE_GLOBAL_SHADER(FOKClothCoverCS);
 SHADER_USE_PARAMETER_STRUCT(FOKClothCoverCS,FGlobalShader);
 BEGIN_SHADER_PARAMETER_STRUCT(FParameters,)
  SHADER_PARAMETER_RDG_BUFFER_SRV(StructuredBuffer<FSource>,Sources)
  SHADER_PARAMETER_RDG_BUFFER_SRV(StructuredBuffer<float4>,PaletteRows)
  SHADER_PARAMETER(uint32,PaletteCount)
  SHADER_PARAMETER(uint32,FallbackSlot)
  SHADER_PARAMETER(uint32,HasPostSkinCorrection)
  SHADER_PARAMETER(FVector4f,PostSkinRow0)
  SHADER_PARAMETER(FVector4f,PostSkinRow1)
  SHADER_PARAMETER(FVector4f,PostSkinRow2)
  SHADER_PARAMETER_RDG_BUFFER_SRV(ByteAddressBuffer,Field)
  SHADER_PARAMETER_RDG_BUFFER_SRV(ByteAddressBuffer,Garment)
  SHADER_PARAMETER(uint32,VertexCount)
  SHADER_PARAMETER(uint32,TriangleCount)
  SHADER_PARAMETER(uint32,Round)
  SHADER_PARAMETER(uint32,Step)
  // ok.ClothGpuVerifyInject: the GPU's finished move multiplied by 1+this, to put a known error in on purpose and see
  // whether the gate catches it at the band it claims. 0 (default) nothing.
  SHADER_PARAMETER(float,Inject)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float4>,Pos)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float4>,Follow)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float>,Rise)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float>,RiseWas)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float4>,Push)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float4>,PushWas)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,Taken)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,Counts)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,Changed)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,TriFlag)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,Flags)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float4>,Moves)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,TriHits)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,TriStart)
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<float4>,Hits)
  SHADER_PARAMETER(uint32,HitCapacity)
  // ok.ClothGpuVerify only: 10 words a vertex (ClothCover.usf's DIAG). It all rides in this one buffer because a compute
  // shader gets 16 UAVs and the garment's own work already takes 15: a second diagnostic buffer failed to compile with
  // "Shader is using too many UAVs: 17 (only 16 supported)" (2026-12-16).
  SHADER_PARAMETER_RDG_BUFFER_UAV(RWStructuredBuffer<uint>,Diag)
 END_SHADER_PARAMETER_STRUCT()
 static bool ShouldCompilePermutation(const FGlobalShaderPermutationParameters& P){return IsFeatureLevelSupported(P.Platform,ERHIFeatureLevel::SM5);}
};
IMPLEMENT_GLOBAL_SHADER(FOKClothCoverCS,"/Plugin/KKCrowdGpuPacking/ClothCover.usf","MainCS",SF_Compute);

bool OKClothCoverAvailable(){auto* Map=GetGlobalShaderMap(GMaxRHIFeatureLevel);return Map&&Map->HasShader(&FOKClothCoverCS::GetStaticType(),0);}

bool OKMakeClothCoverJob(FOKClothCoverJob& Job){
 Job.bCover=Job.bFollow=Job.bLift=false;Job.VertexCount=Job.TriangleCount=0;
 if(!Job.Field.IsValid()||!Job.Garment.IsValid())return false;
 const TArray<uint32>& F=*Job.Field;const TArray<uint32>& G=*Job.Garment;
 if(F.Num()<16||G.Num()<16)return false;
 Job.VertexCount=G[0];Job.TriangleCount=G[4];
 if(F[0]!=0xFFFFFFFFu){
  if(uint64(F[0])+40>uint64(F.Num()))return false;
  const uint32 Flags=F[F[0]+1];Job.bCover=true;Job.bLift=(Flags&4)!=0;Job.bFollow=(Flags&2)!=0&&G[6]!=0;
 }
 return Job.VertexCount>0;
}

// The blobs uploaded once each (the same shared array: the same buffer), render thread.
struct FOKClothBlob {TSharedPtr<const TArray<uint32>,ESPMode::ThreadSafe> Data;TRefCountPtr<FRDGPooledBuffer> Buffer;};
static TArray<FOKClothBlob> GOKClothBlobs;
static FRDGBufferRef OKClothBlob(FRDGBuilder& G,const TSharedPtr<const TArray<uint32>,ESPMode::ThreadSafe>& Data,const TCHAR* Name){
 for(int32 I=0;I<GOKClothBlobs.Num();++I)if(GOKClothBlobs[I].Data==Data){FOKClothBlob Hit=GOKClothBlobs[I];GOKClothBlobs.RemoveAt(I);GOKClothBlobs.Add(Hit);return G.RegisterExternalBuffer(Hit.Buffer);}
 const uint32 Bytes=FMath::Max<uint32>(16,uint32(Data->Num())*4);
 auto* Buffer=G.CreateBuffer(FRDGBufferDesc::CreateByteAddressDesc(Bytes),Name);
 // Not copied: the array stays held by GOKClothBlobs (and the job) past this graph's execution.
 G.QueueBufferUpload(Buffer,Data->GetData(),uint64(Data->Num())*4,ERDGInitialDataFlags::NoCopy);
 FOKClothBlob Entry{Data,G.ConvertToExternalBuffer(Buffer)};GOKClothBlobs.Add(Entry);
 // A field a frame per heroine and each garment's still data: the oldest go.
 while(GOKClothBlobs.Num()>96)GOKClothBlobs.RemoveAt(0);
 return Buffer;
}

// A garment drawn in several sections installs its whole source in each one, all with this frame's same field, palette and
// garment: worked out once (the first section), the others take that result. The field is a new array every frame, so its
// pointer (with the garment's) names the frame's result.
// Held by the arrays themselves (not their addresses): a freed field's address may come back as the next frame's.
// Diagnosis only (the moves come out wrong): steps left out, a bit each (1<<EOKClothStep), to find what costs the GPU.
static TAutoConsoleVariable<int32> CVarOkClothGpuSkip(TEXT("ok.ClothGpuSkip"),0,TEXT("Diagnosis: ok.ClothGpu 2 steps not run, bit per step (Skin 0 .. Result 13; e.g. 16 leaves out the lift's sequential clear). 0 (default) all"),ECVF_RenderThreadSafe);
// The gate's own reverse test: a known error put into the GPU's finished move on purpose. Without it a PASS only says
// "the two numbers are close", never "this would have shouted had they not been" -- and a check nobody has seen fail is
// a check nobody knows the reach of (MEASUREMENT_RULES). It is printed in the report line, so a run with an injection
// can never be read as a clean one.
// **Metres added, not a ratio**: the bands are absolute, so a ratio cannot be aimed at them (a 1e-5 ratio on a move of
// about a millimetre is 1e-8 m, five hundred times under the soft band -- the gate said PASS with the injection on,
// which was the test's fault, not the gate's).
static TAutoConsoleVariable<float> CVarOkClothGpuVerifyInject(TEXT("ok.ClothGpuVerifyInject"),0.f,TEXT("Reverse test for ok.ClothGpuVerify: this many metres added to the GPU's finished cloth move (e.g. 0.0011 to clear the hard band, 0.00002 the soft one). 0 (default) off"),ECVF_RenderThreadSafe);
static TAutoConsoleVariable<int32> CVarOkClothGpuOnePass(TEXT("ok.ClothGpuOnePass"),1,TEXT("ok.ClothGpu 2: 1 (default) a garment's steps in one RDG pass with UAV barriers between them; 0 one RDG pass a step (the same work)"),ECVF_RenderThreadSafe);
struct FOKClothResult {TSharedPtr<const TArray<uint32>,ESPMode::ThreadSafe> Field,Garment;TRefCountPtr<FRDGPooledBuffer> Moves;};
static TArray<FOKClothResult> GOKClothResults;

// ---- ok.ClothGpuVerify: the moves the GPU worked out, read back and compared with the CPU route's for the same frame
// (Docs/H_SCENE_120FPS_PLAN: 2026-11-14 proved the two the same by screenshot pixels, which cannot see "a little off but
// consistently off"). Both are each source vertex's move in native metres after the post correction, so they are compared
// as they are: no space to convert, nothing to guess. Dense: a vertex the CPU did not move must be exactly 0 on the GPU,
// and only a dense comparison sees "the CPU did not move it, the GPU did".
static TAutoConsoleVariable<float> CVarOkClothGpuVerifySoft(TEXT("ok.ClothGpuVerifySoft"),1e-5f,TEXT("ok.ClothGpuVerify: a vertex's move differing by more than this (metres) is counted as over the gate. 1e-5 (10 um) is ~80x float32's ULP at the metre scale the solve works in"),ECVF_RenderThreadSafe);
static TAutoConsoleVariable<float> CVarOkClothGpuVerifyHard(TEXT("ok.ClothGpuVerifyHard"),1e-3f,TEXT("ok.ClothGpuVerify: a vertex differing by more than this (metres, 1 mm) is not float noise; one over it fails the gate"),ECVF_RenderThreadSafe);
struct FOKClothVerifyWorst {int32 Label=-1;uint32 Vertex=0;float Delta=0.f;FVector3f Gpu=FVector3f::ZeroVector,Cpu=FVector3f::ZeroVector;uint32 Flags=0;int32 Skip=0;};
// Three readings, kept apart on purpose:
// * **drawn**: (baseline + move) against (baseline + move) -- where the cloth ends up, which is what anybody sees.
// * **base**: the two skinned baselines against each other -- diagnosis. ok.ClothGpu 1 has always assumed these agree
//   (it adds the CPU route's move to the GPU's skinned position); nobody had measured it.
// * **move**: the moves themselves. Only meaningful where base agrees: the push lands the cloth on her skin, so from a
//   different baseline the move differs and the drawn position does not.
struct FOKClothVerifyBand {
 // Samples: vertices where at least one of the two routes had something here at all. **A stage that never ran reads as
 // "no difference"**, which is not the same as "the two agree": a band with no samples says NOT-EXERCISED and takes no
 // part in the verdict (2026-12-16; `follow`/`lift` read 0 over 160 garments because every one of them had those stages
 // switched off -- `cover=1 follow=0 lift=0`).
 uint64 Samples=0,OverSoft=0,OverHard=0;float Worst=0.f;FOKClothVerifyWorst WorstAt;TArray<FOKClothVerifyWorst> Top;
 void See(const FOKClothVerifyWorst& W,float Soft,float Hard){
  if(!W.Gpu.IsZero()||!W.Cpu.IsZero())++Samples;
  if(W.Delta>Soft){++OverSoft;if(W.Delta>Hard)++OverHard;}
  if(W.Delta>Worst){Worst=W.Delta;WorstAt=W;}
 }
 void Keep(const FOKClothVerifyWorst& W,float Soft){
  if(W.Delta<=Soft)return;Top.Add(W);Top.Sort([](const FOKClothVerifyWorst& A,const FOKClothVerifyWorst& B){return A.Delta>B.Delta;});
  if(Top.Num()>8)Top.SetNum(8);
 }
};
struct FOKClothVerifyStats {
 uint64 Garments=0,Vertices=0,Moved=0,GpuOnly=0,CpuOnly=0,NoBase=0,NoLift=0;
 // How many of those garments had the follow / the lift switched on at all. A state where these are 0 cannot say anything
 // about those two stages, however many frames it runs (2026-12-16: 160 garments, every one with both off).
 uint64 WithFollow=0,WithLift=0;
 // Garments whose follow / lift the CPU route never worked out (so there is nothing to compare, and comparing anyway
 // would read as "agrees to zero"), and garments whose two sides were worked out against different fields.
 uint64 FollowAbsent=0,LiftAbsent=0,Stale=0;
 // The injection the window's frames were actually run with (per frame, not the cvar's value at report time: a window the
 // cvar changed inside of holds frames of both, and printing either number alone makes a mixed window look pure --
 // measured 2026-12-16, a window with 0.002 frames in it printed inject=2e-05). Lo!=Hi ⇒ mixed ⇒ the window is INVALID.
 float InjectLo=FLT_MAX,InjectHi=-FLT_MAX;
 // And garments where one route ran a stage and the other did not: not a difference in what they work out, but worth
 // its own column -- the two disagreeing about whether a stage happens at all is a finding of its own.
 uint64 OneSided=0;
 FOKClothVerifyBand Drawn,Base,Move,Follow,Lift;int32 Loud=0;
};
static FOKClothVerifyStats GOKClothVerify; // render thread
struct FOKClothVerifyPending {
 TSharedPtr<FRHIGPUBufferReadback,ESPMode::ThreadSafe> Readback,BaseReadback,DiagReadback;
 TSharedPtr<const TArray<FVector4f>,ESPMode::ThreadSafe> Expected;
 TSharedPtr<const TArray<FVector3f>,ESPMode::ThreadSafe> ExpectedBase,ExpectedFollow,ExpectedLift;
 TSharedPtr<const TArray<uint32>,ESPMode::ThreadSafe> ExpectedHalvings;
 uint32 Count=0;int32 Label=-1;uint32 Flags=0;int32 Skip=0;float Inject=0.f;
 // Which of the two middle stages the CPU route ran (bit 0 follow, bit 1 lift), and the field serials of the two sides.
 uint32 Ran=0,CpuSerial=0,GpuSerial=0;
};
static TArray<FOKClothVerifyPending> GOKClothVerifyPending;

// The shader keeps the two "how near the knife edge" readings as asuint of a non-negative float, so InterlockedMin orders
// them exactly; read back the same way.
static float OKClothAsFloat(uint32 U){float F=0.f;FMemory::Memcpy(&F,&U,sizeof(F));return F;}
// Words a vertex in ClothCover.usf's Diag (its DIAG): [0] halvings, [1] flip-test margin, [2] cell fraction,
// [3] triangles with no area, [4..6] the cloth's follow, [7..9] the lift.
static constexpr uint32 OK_CLOTH_DIAG_WORDS=10;
static FVector3f OKClothDiagVector(const uint32* Diag,uint32 Vertex,uint32 At){
 return FVector3f(OKClothAsFloat(Diag[Vertex*OK_CLOTH_DIAG_WORDS+At]),OKClothAsFloat(Diag[Vertex*OK_CLOTH_DIAG_WORDS+At+1]),OKClothAsFloat(Diag[Vertex*OK_CLOTH_DIAG_WORDS+At+2]));
}
// What is ready is compared and dropped; the rest waits (a readback is ready a frame or three later).
static void OKClothVerifyPoll(){
 check(IsInRenderingThread());
 const float Soft=FMath::Max(CVarOkClothGpuVerifySoft.GetValueOnRenderThread(),0.f);
 const float Hard=FMath::Max(CVarOkClothGpuVerifyHard.GetValueOnRenderThread(),Soft);
 for(int32 I=GOKClothVerifyPending.Num()-1;I>=0;--I){
  FOKClothVerifyPending& P=GOKClothVerifyPending[I];
  if(!P.Readback.IsValid()||!P.Expected.IsValid()||P.Count==0||uint32(P.Expected->Num())<P.Count){GOKClothVerifyPending.RemoveAt(I);continue;}
  const bool bBase=P.BaseReadback.IsValid()&&P.ExpectedBase.IsValid()&&uint32(P.ExpectedBase->Num())>=P.Count;
  const bool bDiag=P.DiagReadback.IsValid();
  if(!P.Readback->IsReady()||(bBase&&!P.BaseReadback->IsReady())||(bDiag&&!P.DiagReadback->IsReady()))continue;
  const uint32 Bytes=P.Count*sizeof(FVector4f);
  const FVector4f* Gpu=static_cast<const FVector4f*>(P.Readback->Lock(Bytes));
  const FVector4f* GpuBase=bBase?static_cast<const FVector4f*>(P.BaseReadback->Lock(Bytes)):nullptr;
  const uint32* Diag=bDiag?static_cast<const uint32*>(P.DiagReadback->Lock(P.Count*OK_CLOTH_DIAG_WORDS*sizeof(uint32))):nullptr;
  // The lift stage rides in Diag, and only means anything when the CPU route's own two halves came with the job.
  // A stage the CPU route never ran has nothing to compare: P.Ran says which ran, and a stage that did not is counted
  // as absent rather than compared against zeroes (which would read as perfect agreement).
  const bool bSameField=P.CpuSerial!=0&&P.CpuSerial==P.GpuSerial;
  const bool bHave=Diag!=nullptr&&P.ExpectedFollow.IsValid()&&P.ExpectedLift.IsValid()
   &&uint32(P.ExpectedFollow->Num())>=P.Count&&uint32(P.ExpectedLift->Num())>=P.Count;
  // Both sides must have run the stage: the job's own flags say whether the GPU ran it (bFollow / bLift), P.Ran whether
  // the CPU route did. One side skipping it is not a difference in what they work out, and must not read as one.
  const bool bFollow=bHave&&bSameField&&(P.Ran&1)!=0&&(P.Flags&2)!=0;
  const bool bLiftRan=bHave&&bSameField&&(P.Ran&2)!=0&&(P.Flags&4)!=0;
  const bool bLift=bFollow||bLiftRan;
  const bool bOneSided=bHave&&bSameField&&((((P.Ran&1)!=0)!=((P.Flags&2)!=0))||(((P.Ran&2)!=0)!=((P.Flags&4)!=0)));
  if(Gpu){
   FOKClothVerifyWorst Drawn,Base,Move,Follow,Lift;
   for(FOKClothVerifyWorst* W:{&Drawn,&Base,&Move,&Follow,&Lift}){W->Label=P.Label;W->Flags=P.Flags;W->Skip=P.Skip;}
   ++GOKClothVerify.Garments;GOKClothVerify.Vertices+=P.Count;
 GOKClothVerify.InjectLo=FMath::Min(GOKClothVerify.InjectLo,P.Inject);GOKClothVerify.InjectHi=FMath::Max(GOKClothVerify.InjectHi,P.Inject);
   if(!GpuBase)++GOKClothVerify.NoBase;
   if(!bHave)++GOKClothVerify.NoLift;
   if(bHave&&!bSameField)++GOKClothVerify.Stale;
   if(bHave&&bSameField&&(P.Ran&1)==0)++GOKClothVerify.FollowAbsent;
   if(bHave&&bSameField&&(P.Ran&2)==0)++GOKClothVerify.LiftAbsent;
   if(bOneSided)++GOKClothVerify.OneSided;
   if(P.Flags&2)++GOKClothVerify.WithFollow;
   if(P.Flags&4)++GOKClothVerify.WithLift;
   for(uint32 V=0;V<P.Count;++V){
    const FVector3f A(Gpu[V].X,Gpu[V].Y,Gpu[V].Z);const FVector4f& E=(*P.Expected)[V];const FVector3f B(E.X,E.Y,E.Z);
    const bool bMovedCpu=!B.IsZero(),bMovedGpu=!A.IsZero();
    if(bMovedCpu)++GOKClothVerify.Moved;
    FOKClothVerifyWorst W;W.Label=P.Label;W.Flags=P.Flags;W.Skip=P.Skip;W.Vertex=V;W.Gpu=A;W.Cpu=B;W.Delta=(A-B).Size();
    GOKClothVerify.Move.See(W,Soft,Hard);
    if(W.Delta>Move.Delta)Move=W;
    if(W.Delta>Soft){
     if(!bMovedCpu&&bMovedGpu)++GOKClothVerify.GpuOnly;
     if(bMovedCpu&&!bMovedGpu)++GOKClothVerify.CpuOnly;
    }
    if(GpuBase){
     const FVector3f PA(GpuBase[V].X,GpuBase[V].Y,GpuBase[V].Z),PB=(*P.ExpectedBase)[V];
     FOKClothVerifyWorst WB=W;WB.Gpu=PA;WB.Cpu=PB;WB.Delta=(PA-PB).Size();
     GOKClothVerify.Base.See(WB,Soft,Hard);if(WB.Delta>Base.Delta)Base=WB;
     FOKClothVerifyWorst WD=W;WD.Gpu=PA+A;WD.Cpu=PB+B;WD.Delta=((PA+A)-(PB+B)).Size();
     GOKClothVerify.Drawn.See(WD,Soft,Hard);if(WD.Delta>Drawn.Delta)Drawn=WD;
    }
    // The stage in between, each half on its own: the push works from `position + follow + lift`.
    // **These two bands are wired up but their readings are not settled** (2026-12-16): with her clothes' follow reading
    // 5 cm apart while the drawn cloth agrees to 0.2 um, the two sides cannot be the same quantity -- most likely a frame
    // apart (ok.HScene.WrapAsync 1 works the cover out on its own thread and takes it the next frame, while `drawn` and
    // `base` both come from one job). **Until that is settled they take no part in the verdict and their numbers are not
    // to be quoted**; `drawn` and `base` are the two that can be read.
    if(bFollow){
     FOKClothVerifyWorst WF=W;WF.Gpu=OKClothDiagVector(Diag,V,4);WF.Cpu=(*P.ExpectedFollow)[V];WF.Delta=(WF.Gpu-WF.Cpu).Size();
     GOKClothVerify.Follow.See(WF,Soft,Hard);if(WF.Delta>Follow.Delta)Follow=WF;
    }
    if(bLiftRan){
     FOKClothVerifyWorst WL=W;WL.Gpu=OKClothDiagVector(Diag,V,7);WL.Cpu=(*P.ExpectedLift)[V];WL.Delta=(WL.Gpu-WL.Cpu).Size();
     GOKClothVerify.Lift.See(WL,Soft,Hard);if(WL.Delta>Lift.Delta)Lift=WL;
    }
   }
   // Why they differ, vertex by vertex, for the ones over the hard band: the two halving counts (a move 2^k times the
   // other's should mean the counts differ by k), how near the flip test came to its knife edge, how near the push_at
   // place came to a cell edge, and how many triangles with no area touch it. Printed, not judged: the prediction has to
   // be able to come out wrong.
   // Only for a garment whose two baselines agree: in a window where they do not (her pose moved between the two), every
   // vertex differs and the "why" would be pages of the gate's own problem.
   if(Diag&&P.ExpectedHalvings.IsValid()&&uint32(P.ExpectedHalvings->Num())>=P.Count&&(!GpuBase||Base.Delta<=Soft)){
    int32 Told=0;
    for(uint32 V=0;V<P.Count&&Told<8;++V){
     const FVector3f A(Gpu[V].X,Gpu[V].Y,Gpu[V].Z);const FVector4f& E=(*P.Expected)[V];const FVector3f B(E.X,E.Y,E.Z);
     if((A-B).Size()<=Hard)continue;
     ++Told;
     const uint32* D=Diag+V*OK_CLOTH_DIAG_WORDS;
     const uint32 NG=D[0],NC=(*P.ExpectedHalvings)[V];
     const float Edge=OKClothAsFloat(D[1]),Cell=OKClothAsFloat(D[2]);const uint32 Flat=D[3];
     const float LenG=A.Size(),LenC=B.Size();
     // flip_edge keeps its sentinel (FLT_MAX) when no triangle round this vertex ever entered the flip test: that is
     // "never asked", not "asked and the margin was zero", and the two must not look alike (MEASUREMENT_RULES 2026-12-16).
     const bool bAsked=Edge<3.e38f;
     UE_LOG(LogTemp,Warning,TEXT("ok.ClothGpuVerify why: part=%d vertex=%u halvings gpu=%u cpu=%u (diff=%d) ratio_cpu_over_gpu=%.6f expected_2pow=%.6f flip_edge=%s cell_fraction=%.3e flat_triangles=%u gpu_len=%.3e cpu_len=%.3e"),
      P.Label,V,NG,NC,int32(NG)-int32(NC),LenG>0.f?LenC/LenG:-1.f,FMath::Pow(2.f,float(int32(NG)-int32(NC))),
      bAsked?*FString::Printf(TEXT("%.3e"),Edge):TEXT("not-asked"),Cell,Flat,LenG,LenC);
    }
   }
   P.Readback->Unlock();if(GpuBase)P.BaseReadback->Unlock();if(Diag)P.DiagReadback->Unlock();
   GOKClothVerify.Move.Keep(Move,Soft);
   if(GpuBase){GOKClothVerify.Base.Keep(Base,Soft);GOKClothVerify.Drawn.Keep(Drawn,Soft);}
   if(bLift){GOKClothVerify.Follow.Keep(Follow,Soft);GOKClothVerify.Lift.Keep(Lift,Soft);}
   // A garment whose **drawn** position is over the hard band says so at once, so a failure does not wait for anybody to
   // ask for the stats; capped so it cannot drown the log (23 garments x 60 frames). Without a baseline there is no drawn
   // reading, and the move alone is not a verdict: it says so instead of shouting about a difference nobody can see.
   // And only while this garment's baselines agree, for the same reason.
   if(GOKClothVerify.Loud<20&&(!GpuBase||Base.Delta<=Soft)&&((GpuBase&&Drawn.Delta>Hard)||(!GpuBase&&Move.Delta>Hard))){
    ++GOKClothVerify.Loud;
    const FOKClothVerifyWorst& W=GpuBase?Drawn:Move;
    UE_LOG(LogTemp,Warning,TEXT("ok.ClothGpuVerify: part=%d vertex=%u %s differs by %.9f m (over hard %.9f): gpu=(%.9f %.9f %.9f) cpu=(%.9f %.9f %.9f) base_delta=%.9f cover=%d follow=%d lift=%d skip=%d"),
     W.Label,W.Vertex,GpuBase?TEXT("drawn"):TEXT("move (no baseline)"),W.Delta,Hard,W.Gpu.X,W.Gpu.Y,W.Gpu.Z,W.Cpu.X,W.Cpu.Y,W.Cpu.Z,
     GpuBase?Base.Delta:-1.f,int32(W.Flags&1),int32((W.Flags>>1)&1),int32((W.Flags>>2)&1),W.Skip);
   }
  }
  else {if(GpuBase)P.BaseReadback->Unlock();if(Diag)P.DiagReadback->Unlock();} // the moves could not be read: let the rest go
  GOKClothVerifyPending.RemoveAt(I);
 }
}
static void OKClothVerifyReport(bool bReset){
 check(IsInRenderingThread());
 const float Soft=FMath::Max(CVarOkClothGpuVerifySoft.GetValueOnRenderThread(),0.f);
 const float Hard=FMath::Max(CVarOkClothGpuVerifyHard.GetValueOnRenderThread(),Soft);
 const FOKClothVerifyStats& S=GOKClothVerify;
 // The verdict is the **drawn** reading: where the cloth ends up is what anybody can see. No garment compared is **not** a
 // pass (ok.ClothGpuVerify or ok.ClothGpu 2 off, or no garment on the GPU), and neither is a run with no baseline: the
 // moves alone cannot say whether the drawn cloth agrees. A window whose **baselines** differ is the gate's own problem,
 // not the product's: its move / drawn numbers are printed but take no part (her pose moved between the two -- pressing a
 // pose does it, and so does her orgasm: 1.999 m and 0.1516 m in two such windows, both of which this once said FAIL).
 // A window the injection changed inside of is as unreadable as one her pose moved inside of: some of its frames carry a
 // known error of one size and some another, so neither its numbers nor a verdict mean anything. Say so instead.
 const bool bMixedInject=S.Garments>0&&S.InjectLo!=S.InjectHi;
 const TCHAR* Verdict=S.Garments==0?TEXT("NO-DATA"):
  (S.NoBase==S.Garments?TEXT("NO-BASELINE"):
   (bMixedInject||S.Base.OverSoft>0?TEXT("INVALID"):
    (S.Drawn.Samples==0?TEXT("NOT-EXERCISED"):
     (S.Drawn.OverHard==0&&(S.Moved==0||double(S.Drawn.OverSoft)<=double(S.Moved)*.001)?TEXT("PASS"):TEXT("FAIL")))));
 // What the window's frames were actually run with, never the cvar's value now: a mixed window says so in the reading
 // itself, so no later reader can take one of its two injections for the whole of it.
 const FString InjectSaid=S.Garments==0?FString(TEXT("0.000e+00")):
  (bMixedInject?FString::Printf(TEXT("MIXED(%.3e..%.3e)"),S.InjectLo,S.InjectHi):FString::Printf(TEXT("%.3e"),S.InjectLo));
 // Which stages this window never put to the test: a band with no samples cannot pass or fail, and saying so is the point.
 FString Idle;
 {
  const TCHAR* Of[5]={TEXT("base"),TEXT("follow"),TEXT("lift"),TEXT("move"),TEXT("drawn")};
  const FOKClothVerifyBand* Which[5]={&S.Base,&S.Follow,&S.Lift,&S.Move,&S.Drawn};
  for(int32 K=0;K<5;++K)if(Which[K]->Samples==0)Idle+=(Idle.IsEmpty()?TEXT(""):TEXT(","))+FString(Of[K]);
  if(Idle.IsEmpty())Idle=TEXT("none");
 }
 // garments / vertices are **added up over the frames since the last reset**, not one frame's.
 // Every stage on its own, in the order the solve does them (skin -> follow -> lift -> push -> flip): comparing only the
 // two ends says that they differ, never which stage they part at.
 UE_LOG(LogTemp,Display,TEXT("ok.ClothGpuVerify: garments=%llu vertices=%llu moved=%llu (all added up over frames) no_baseline=%llu no_lift=%llu with_follow=%llu with_lift=%llu follow_absent=%llu lift_absent=%llu one_sided=%llu stale=%llu gpu_only=%llu cpu_only=%llu | drawn samples=%llu max_m=%.3e over_soft=%llu over_hard=%llu at_part=%d at_vertex=%u | base samples=%llu max_m=%.3e over_soft=%llu over_hard=%llu | follow samples=%llu max_m=%.3e over_soft=%llu over_hard=%llu | lift samples=%llu max_m=%.3e over_soft=%llu over_hard=%llu | move samples=%llu max_m=%.3e over_soft=%llu over_hard=%llu | not_exercised=%s cover=%d follow_flag=%d lift_flag=%d skip=%d inject=%s soft=%.3e hard=%.3e verdict=%s"),
  S.Garments,S.Vertices,S.Moved,S.NoBase,S.NoLift,S.WithFollow,S.WithLift,S.FollowAbsent,S.LiftAbsent,S.OneSided,S.Stale,S.GpuOnly,S.CpuOnly,
  S.Drawn.Samples,S.Drawn.Worst,S.Drawn.OverSoft,S.Drawn.OverHard,S.Drawn.WorstAt.Label,S.Drawn.WorstAt.Vertex,
  S.Base.Samples,S.Base.Worst,S.Base.OverSoft,S.Base.OverHard,
  S.Follow.Samples,S.Follow.Worst,S.Follow.OverSoft,S.Follow.OverHard,
  S.Lift.Samples,S.Lift.Worst,S.Lift.OverSoft,S.Lift.OverHard,
  S.Move.Samples,S.Move.Worst,S.Move.OverSoft,S.Move.OverHard,*Idle,
  int32(S.Drawn.WorstAt.Flags&1),int32((S.Drawn.WorstAt.Flags>>1)&1),int32((S.Drawn.WorstAt.Flags>>2)&1),S.Drawn.WorstAt.Skip,*InjectSaid,Soft,Hard,Verdict);
 // The worst vertices one line each: `clear` runs in triangle order and `flip` multiplies by 0.5 per flipped triangle, so
 // a hair's difference can flip a discrete decision and one vertex can differ a lot and still be right. That has to be
 // read, not averaged away.
 const TCHAR* Names[5]={TEXT("drawn"),TEXT("base"),TEXT("follow"),TEXT("lift"),TEXT("move")};
 const FOKClothVerifyBand* Bands[5]={&S.Drawn,&S.Base,&S.Follow,&S.Lift,&S.Move};
 for(int32 K=0;K<5;++K)for(const FOKClothVerifyWorst& W:Bands[K]->Top)
  UE_LOG(LogTemp,Display,TEXT("ok.ClothGpuVerify worst %s: part=%d vertex=%u delta_m=%.3e gpu=(%.9f %.9f %.9f) cpu=(%.9f %.9f %.9f) cover=%d follow=%d lift=%d skip=%d"),
   Names[K],W.Label,W.Vertex,W.Delta,W.Gpu.X,W.Gpu.Y,W.Gpu.Z,W.Cpu.X,W.Cpu.Y,W.Cpu.Z,int32(W.Flags&1),int32((W.Flags>>1)&1),int32((W.Flags>>2)&1),W.Skip);
 if(bReset)GOKClothVerify=FOKClothVerifyStats();
}
static FAutoConsoleCommand GOKClothGpuVerifyStats(TEXT("ok.ClothGpuVerifyStats"),
 TEXT("ok.ClothGpuVerify: log the GPU-vs-CPU cloth move comparison since the last call (and start over)"),
 FConsoleCommandDelegate::CreateLambda([]{ENQUEUE_RENDER_COMMAND(OKClothVerifyStats)([](FRHICommandListImmediate&){OKClothVerifyPoll();OKClothVerifyReport(true);});}));
static FAutoConsoleCommand GOKClothGpuVerifyPeek(TEXT("ok.ClothGpuVerifyPeek"),
 TEXT("ok.ClothGpuVerify: log the comparison so far without starting over"),
 FConsoleCommandDelegate::CreateLambda([]{ENQUEUE_RENDER_COMMAND(OKClothVerifyPeek)([](FRHICommandListImmediate&){OKClothVerifyPoll();OKClothVerifyReport(false);});}));

FRDGBufferRef OKAddClothCoverPasses(FRDGBuilder& G,FRDGBufferRef Source,FRDGBufferRef Palette,uint32 PaletteCount,uint32 FallbackSlot,const FMatrix44f* Post,const FOKClothCoverJob& Job){
 check(IsInRenderingThread());
 OKClothVerifyPoll(); // ok.ClothGpuVerify: whatever came back since the last garment
 if(!OKClothCoverAvailable()||!Job.IsValid()||!Source||!Palette||Source->Desc.NumElements<Job.VertexCount||FallbackSlot>=PaletteCount)return nullptr;
 const uint32 N=Job.VertexCount,T=FMath::Max<uint32>(Job.TriangleCount,1);
 if(FMath::DivideAndRoundUp(FMath::Max(N,T),64u)>65535)return nullptr;
 for(const FOKClothResult& Done:GOKClothResults)if(Done.Field==Job.Field&&Done.Garment==Job.Garment)return G.RegisterExternalBuffer(Done.Moves);
 auto* Field=OKClothBlob(G,Job.Field,TEXT("ClothCover.Field"));auto* Garment=OKClothBlob(G,Job.Garment,TEXT("ClothCover.Garment"));
 auto F4=[&](const TCHAR* Name,uint32 Count){return G.CreateBuffer(FRDGBufferDesc::CreateStructuredDesc(sizeof(FVector4f),Count),Name);};
 auto F1=[&](const TCHAR* Name,uint32 Count){return G.CreateBuffer(FRDGBufferDesc::CreateStructuredDesc(sizeof(float),Count),Name);};
 auto U1=[&](const TCHAR* Name,uint32 Count){return G.CreateBuffer(FRDGBufferDesc::CreateStructuredDesc(sizeof(uint32),Count),Name);};
 auto* Pos=F4(TEXT("ClothCover.Pos"),N);auto* Follow=F4(TEXT("ClothCover.Follow"),N);auto* Rise=F1(TEXT("ClothCover.Rise"),N);auto* RiseWas=F1(TEXT("ClothCover.RiseWas"),N);
 auto* Push=F4(TEXT("ClothCover.Push"),N);auto* PushWas=F4(TEXT("ClothCover.PushWas"),N);auto* Taken=U1(TEXT("ClothCover.Taken"),N*2);
 auto* Counts=U1(TEXT("ClothCover.Counts"),N);auto* Changed=U1(TEXT("ClothCover.Changed"),N);auto* TriFlag=U1(TEXT("ClothCover.TriFlag"),T);
 auto* Flags=U1(TEXT("ClothCover.Flags"),8);auto* Moves=F4(TEXT("ClothCover.Moves"),N);
 TArray<FVector4f> Correction;FString Error;const FMatrix44f& Placement=Post?*Post:FMatrix44f::Identity;
 if(!OKPrepareGpuDeformPalette(MakeArrayView(&Placement,1),Correction,Error))return nullptr;
 TShaderMapRef<FOKClothCoverCS> Shader(GetGlobalShaderMap(GMaxRHIFeatureLevel));
 // The views made once, every pass a copy of these parameters with its own step (a view per buffer per pass cost the render
 // thread ~30 ms a frame over her garments).
 FOKClothCoverCS::FParameters Base;
 Base.Sources=G.CreateSRV(Source);Base.PaletteRows=G.CreateSRV(Palette);Base.PaletteCount=PaletteCount;Base.FallbackSlot=FallbackSlot;
 Base.HasPostSkinCorrection=Post?1:0;Base.PostSkinRow0=Correction[0];Base.PostSkinRow1=Correction[1];Base.PostSkinRow2=Correction[2];
 Base.Field=G.CreateSRV(Field);Base.Garment=G.CreateSRV(Garment);Base.VertexCount=N;Base.TriangleCount=Job.TriangleCount;Base.Round=0;Base.Step=0;
 Base.Pos=G.CreateUAV(Pos);Base.Follow=G.CreateUAV(Follow);Base.Rise=G.CreateUAV(Rise);Base.RiseWas=G.CreateUAV(RiseWas);Base.Push=G.CreateUAV(Push);Base.PushWas=G.CreateUAV(PushWas);
 Base.Taken=G.CreateUAV(Taken);Base.Counts=G.CreateUAV(Counts);Base.Changed=G.CreateUAV(Changed);Base.TriFlag=G.CreateUAV(TriFlag);Base.Flags=G.CreateUAV(Flags);Base.Moves=G.CreateUAV(Moves);
 // The lift's clear: each candidate triangle's samples, found in parallel (more than this: the shader's long way, still exact).
 const uint32 HitCapacity=FMath::Max<uint32>(T*4,16384);
 Base.TriHits=G.CreateUAV(U1(TEXT("ClothCover.TriHits"),T));Base.TriStart=G.CreateUAV(U1(TEXT("ClothCover.TriStart"),T));
 Base.Hits=G.CreateUAV(F4(TEXT("ClothCover.Hits"),HitCapacity));Base.HitCapacity=HitCapacity;
 auto* Diag=U1(TEXT("ClothCover.Diag"),N*OK_CLOTH_DIAG_WORDS);Base.Diag=G.CreateUAV(Diag);
 const int32 Skip=CVarOkClothGpuSkip.GetValueOnRenderThread();
 Base.Inject=CVarOkClothGpuVerifyInject.GetValueOnRenderThread();
 struct FStep {uint32 Step,Groups,Round;};TArray<FStep> Steps;
 auto Pass=[&](EOKClothStep Step,uint32 Count,uint32 Round=0){
  if(Skip&(1<<uint32(Step)))return;
  Steps.Add({uint32(Step),FMath::DivideAndRoundUp(FMath::Max(Count,1u),64u),Round});
 };
 Pass(EOKClothStep::Skin,N);
 if(Job.bFollow)Pass(EOKClothStep::Follow,N);
 if(Job.bLift&&Job.TriangleCount){
  Pass(EOKClothStep::Rise,N);Pass(EOKClothStep::ClearCandidates,Job.TriangleCount);Pass(EOKClothStep::ClearHits,Job.TriangleCount);Pass(EOKClothStep::Clear,64);Pass(EOKClothStep::RiseHeld,N);
  for(uint32 R=0;R<6;++R)Pass(EOKClothStep::RiseRing,N,R); // grows and averages in one pass (ClothCover.usf)
 }
 if(Job.bCover){
  Pass(EOKClothStep::PushAt,N);
  for(uint32 R=0;R<6;++R)Pass(EOKClothStep::PushRing,N,R);
  if(Job.TriangleCount){Pass(EOKClothStep::FlipSet,Job.TriangleCount);for(uint32 R=0;R<6;++R){Pass(EOKClothStep::FlipCheck,Job.TriangleCount,R);Pass(EOKClothStep::FlipApply,N,R);}}
 }
 Pass(EOKClothStep::Result,N);
 if(CVarOkClothGpuOnePass.GetValueOnRenderThread()==0){
  for(const FStep& S:Steps){auto* P=G.AllocParameters<FOKClothCoverCS::FParameters>();*P=Base;P->Round=S.Round;P->Step=S.Step;
   FComputeShaderUtils::AddPass(G,RDG_EVENT_NAME("ClothCover.Step%u",S.Step),Shader,P,FIntVector(S.Groups,1,1));}
 }else{
  // One RDG pass for the garment: the steps dispatched in order inside it, a UAV barrier on every buffer between them (the
  // same work on the GPU; RDG's per-pass bookkeeping over ~30 steps x her garments cost the render thread ~4 ms a frame).
  auto* P=G.AllocParameters<FOKClothCoverCS::FParameters>();*P=Base;
  G.AddPass(RDG_EVENT_NAME("ClothCover"),P,ERDGPassFlags::Compute,[P,Shader,Steps=MoveTemp(Steps)](FRHIComputeCommandList& RHICmdList){
   const FRDGBufferUAVRef Uavs[]={P->Pos,P->Follow,P->Rise,P->RiseWas,P->Push,P->PushWas,P->Taken,P->Counts,P->Changed,P->TriFlag,P->Flags,P->Moves,P->TriHits,P->TriStart,P->Hits,P->Diag};
   TArray<FRHITransitionInfo,TInlineAllocator<16>> Barrier;
   for(FRDGBufferUAVRef U:Uavs)Barrier.Add(FRHITransitionInfo(U->GetRHI(),ERHIAccess::UAVCompute,ERHIAccess::UAVCompute));
   for(int32 I=0;I<Steps.Num();++I){
    FOKClothCoverCS::FParameters Each=*P;Each.Round=Steps[I].Round;Each.Step=Steps[I].Step;
    FComputeShaderUtils::Dispatch(RHICmdList,Shader,Each,FIntVector(Steps[I].Groups,1,1));
    if(I+1<Steps.Num())RHICmdList.Transition(MakeArrayView(Barrier));
   }
  });
 }
 // ok.ClothGpuVerify: this garment's moves copied back for the gate. Only where they are worked out (a garment's later
 // sections take the cached result above), so one comparison a garment a frame.
 if(Job.Verify.IsValid()&&uint32(Job.Verify->Num())>=N){
  FOKClothVerifyPending P;
  P.Readback=MakeShared<FRHIGPUBufferReadback,ESPMode::ThreadSafe>(TEXT("ClothCover.Verify"));
  P.Expected=Job.Verify;P.Count=N;P.Label=Job.Label;P.Skip=Skip;P.Inject=Base.Inject;
  P.Flags=uint32(Job.bCover)|(uint32(Job.bFollow)<<1)|(uint32(Job.bLift)<<2);
  // The two middle stages are only comparable when the CPU route ran them against the same field this job carries
  // (header word [3]); both serials travel with the readback so the gate can say so instead of reporting a difference.
  P.Ran=Job.VerifyRan;P.CpuSerial=Job.VerifySerial;
  P.GpuSerial=(Job.Field.IsValid()&&Job.Field->Num()>3)?(*Job.Field)[3]:0u;
  AddEnqueueCopyPass(G,P.Readback.Get(),Moves,N*sizeof(FVector4f));
  // And the skinned positions the GPU pushes from (Pos, written only by the Skin step), against the CPU route's own.
  if(Job.VerifyBase.IsValid()&&uint32(Job.VerifyBase->Num())>=N){
   P.ExpectedBase=Job.VerifyBase;
   P.BaseReadback=MakeShared<FRHIGPUBufferReadback,ESPMode::ThreadSafe>(TEXT("ClothCover.VerifyBase"));
   AddEnqueueCopyPass(G,P.BaseReadback.Get(),Pos,N*sizeof(FVector4f));
  }
  // And why they differ, where they do: the halvings and how near the two discrete decisions came to their knife edge.
  if(Job.VerifyHalvings.IsValid()&&uint32(Job.VerifyHalvings->Num())>=N){
   P.ExpectedHalvings=Job.VerifyHalvings;
   P.DiagReadback=MakeShared<FRHIGPUBufferReadback,ESPMode::ThreadSafe>(TEXT("ClothCover.Diag"));
   AddEnqueueCopyPass(G,P.DiagReadback.Get(),Diag,N*OK_CLOTH_DIAG_WORDS*sizeof(uint32));
   // And the stage between the skinned positions and the push, which rides in the same buffer: comparing only the two
   // ends cannot say which stage broke.
   if(Job.VerifyFollow.IsValid()&&Job.VerifyLift.IsValid()&&uint32(Job.VerifyFollow->Num())>=N&&uint32(Job.VerifyLift->Num())>=N){
    P.ExpectedFollow=Job.VerifyFollow;P.ExpectedLift=Job.VerifyLift;
   }
  }
  GOKClothVerifyPending.Add(MoveTemp(P));
  // The gate is a diagnosis: if nobody reads them, they are dropped rather than piling up.
  while(GOKClothVerifyPending.Num()>64)GOKClothVerifyPending.RemoveAt(0);
 }
 GOKClothResults.Add({Job.Field,Job.Garment,G.ConvertToExternalBuffer(Moves)});
 // A frame's garments of every heroine: the oldest go.
 while(GOKClothResults.Num()>32)GOKClothResults.RemoveAt(0);
 return Moves;
}
