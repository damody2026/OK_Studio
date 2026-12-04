#pragma once
#include "CoreMinimal.h"
#include "HAL/PlatformTime.h"
#include "Misc/Paths.h"
#include "Misc/ScopeLock.h"

// 攻略 R2 #12: which site writes a rigid accessory's follow transform. Each call site logs its own file:line (the macro
// expands __FILE__/__LINE__ where it is written, not here), the bone and what it wrote, at most once per 10 s per site
// and bone, so a scene that switches to another site shows it. "Rigid bind" lines (the inverse bind taken) log every time.
#define OK_RIGID_WRITER_TAG(Bone,Fmt,...) do{ \
  static FCriticalSection OKRigidTagLock; static TMap<FString,double> OKRigidTagLast; \
  const FString OKRigidTagBone(Bone); const double OKRigidTagNow=FPlatformTime::Seconds(); bool OKRigidTagLog=false; \
  { FScopeLock OKRigidTagScope(&OKRigidTagLock); double& OKRigidTagAt=OKRigidTagLast.FindOrAdd(OKRigidTagBone,-1.e9); \
    if(OKRigidTagNow-OKRigidTagAt>=10.0){OKRigidTagAt=OKRigidTagNow;OKRigidTagLog=true;} } \
  if(OKRigidTagLog)UE_LOG(LogTemp,Display,TEXT("Rigid writer %s:%d bone=%s ") Fmt,*FPaths::GetCleanFilename(ANSI_TO_TCHAR(__FILE__)),__LINE__,*OKRigidTagBone,##__VA_ARGS__); \
 }while(0)
#define OK_RIGID_BIND_TAG(Bone,Fmt,...) UE_LOG(LogTemp,Display,TEXT("Rigid bind %s:%d bone=%s ") Fmt,*FPaths::GetCleanFilename(ANSI_TO_TCHAR(__FILE__)),__LINE__,*FString(Bone),##__VA_ARGS__)
