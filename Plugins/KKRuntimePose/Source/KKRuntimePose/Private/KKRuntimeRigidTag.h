#pragma once
#include "CoreMinimal.h"
#include "HAL/PlatformTime.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Misc/ScopeLock.h"

// 攻略 R2 #12: which site writes a rigid accessory's follow transform. Each call site logs its own file:line (the macro
// expands __FILE__/__LINE__ where it is written, not here), whose rig it is, the bone and what it wrote, at most once per
// 10 s per site, rig and bone, so a scene that switches to another site shows it. "Rigid bind" lines (the inverse bind
// taken) log every time. Whose: the first 12 characters of the rig identity (the snapshot's SHA1); the character open
// logs "Rigid who <rig> = <card> outfit <n>" once, so a line can be traced to its card. The writers run synchronously on
// a worker thread, so the entry point of each job sets it for that thread (FOKRigidTagScope); "?" when none did.
inline FString& OKRigidTagWho(){static thread_local FString Who;return Who;}
struct FOKRigidTagScope {
 FString Saved;
 explicit FOKRigidTagScope(const FString& Who):Saved(OKRigidTagWho()){OKRigidTagWho()=Who;}
 ~FOKRigidTagScope(){OKRigidTagWho()=Saved;}
};
inline const TCHAR* OKRigidTagWhoText(){const FString& W=OKRigidTagWho();return W.IsEmpty()?TEXT("?"):*W;}
// -OKRigidSamples=<bone>[,<bone>...]: the pose bank also logs those bones' follow at their first, middle and last sample,
// how many of its samples recomputed it, and how far it drifts in the head's frame; it bakes again instead of loading
// the disk cache (off by default).
inline const FString& OKRigidSampleWant(){static const FString Want=[]{FString V;FParse::Value(FCommandLine::Get(),TEXT("OKRigidSamples="),V,false);return V;}();return Want;}
inline bool OKRigidSamplesOn(){return !OKRigidSampleWant().IsEmpty();}
inline bool OKRigidSampleBone(const FString& Bone){ // a comma list: -OKRigidSamples=a_n_headside,a_n_neck
 static const TArray<FString> Bones=[]{TArray<FString> B;OKRigidSampleWant().ParseIntoArray(B,TEXT(","));return B;}();return Bones.Contains(Bone);}
// -OKRigidSamplesInject=<cm>: the ruler's positive control. Only the copy of the follow the head-frame reading is taken
// from gets moved along world Y, from 0 at the first sample to <cm> at the last (what is drawn is not touched), so the
// reading has to come out near <cm> divided by the head's scale; 0 (the default) injects nothing.
inline float OKRigidSampleInjectCm(){static const float Cm=[]{float V=0;FParse::Value(FCommandLine::Get(),TEXT("OKRigidSamplesInject="),V);return V;}();return Cm;}
#define OK_RIGID_WRITER_TAG(Bone,Fmt,...) do{ \
  static FCriticalSection OKRigidTagLock; static TMap<FString,double> OKRigidTagLast; \
  const FString OKRigidTagBone(Bone); const FString OKRigidTagKey=OKRigidTagWho()+TEXT("|")+OKRigidTagBone; \
  const double OKRigidTagNow=FPlatformTime::Seconds(); bool OKRigidTagLog=false; \
  { FScopeLock OKRigidTagScope(&OKRigidTagLock); double& OKRigidTagAt=OKRigidTagLast.FindOrAdd(OKRigidTagKey,-1.e9); \
    if(OKRigidTagNow-OKRigidTagAt>=10.0){OKRigidTagAt=OKRigidTagNow;OKRigidTagLog=true;} } \
  if(OKRigidTagLog)UE_LOG(LogTemp,Display,TEXT("Rigid writer %s:%d who=%s bone=%s ") Fmt,*FPaths::GetCleanFilename(ANSI_TO_TCHAR(__FILE__)),__LINE__,OKRigidTagWhoText(),*OKRigidTagBone,##__VA_ARGS__); \
 }while(0)
#define OK_RIGID_BIND_TAG(Bone,Fmt,...) UE_LOG(LogTemp,Display,TEXT("Rigid bind %s:%d who=%s bone=%s ") Fmt,*FPaths::GetCleanFilename(ANSI_TO_TCHAR(__FILE__)),__LINE__,OKRigidTagWhoText(),*FString(Bone),##__VA_ARGS__)
