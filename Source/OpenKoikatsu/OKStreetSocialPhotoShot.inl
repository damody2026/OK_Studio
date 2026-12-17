// Included by OKStreetSocialScene.cpp after the photos (their OKStreetPhotoView). A photo is taken by a lens of its own
// where the phone is held (R2-04, A): the player's view no longer jumps there for 0.6 s, and away from him the city
// there is loaded for it first by a streaming source of its own (雷电's photo 550 m off was bare ground and a white sky:
// none of that street was loaded). One at a time, not begun while he talks or runs; it is taken once the cells are in
// and the exposure has settled, checked (she is in it or something built stands in front of the lens, and the picture
// is not mostly flat white) and only then written; the rig and its source go at once, and the cells it brought in are
// seen to go again (memory logged before, at the peak and after).

static TStrongObjectPtr<UTextureRenderTarget2D> GOKStreetShotTarget;
static constexpr int32 OKStreetShotW=1024,OKStreetShotH=576;

static void OKStreetShotMemory(int64& Physical,int64& Textures){
 Physical=int64(FPlatformMemory::GetStats().UsedPhysical);FTextureMemoryStats T;RHIGetTextureMemoryStats(T);Textures=int64(T.StreamingMemorySize+T.NonStreamingMemorySize);}

// What the picture is of, by the world (not the pixels alone): she is in it with nothing between, or something built
// stands in front of the lens within 60 m (not the ground).
static bool OKStreetShotHasSubject(AOKStreetSocialScene* Scene,const FOKStreetSceneState& S,const FOKStreetSceneState::FHerPhoto& P,const FVector& Loc,const FRotator& Rot,FString& Why){
 UWorld* World=Scene->GetWorld();FCollisionQueryParams Q(SCENE_QUERY_STAT(OKStreetShot),false,Scene);
 if(S.Agents.IsValidIndex(P.Girl-1)&&(P.Subject!=TEXT("scene")||P.ByHim)){
  const FVector Her=S.Agents[P.Girl-1].Position+FVector(0,0,120);const FVector To=Her-Loc;
  FHitResult Hit;const bool Blocked=World->LineTraceSingleByChannel(Hit,Loc,Her,ECC_Visibility,Q)&&Hit.Distance<To.Size()-80.f;
  if(FVector::DotProduct(To.GetSafeNormal(),Rot.Vector())>FMath::Cos(FMath::DegreesToRadians(30.f))&&!Blocked){Why=TEXT("her in it");return true;}}
 for(const float Yaw:{0.f,-15.f,15.f}){FHitResult Hit;const FVector Dir=(Rot+FRotator(0,Yaw,0)).Vector();
  if(World->LineTraceSingleByChannel(Hit,Loc,Loc+Dir*6000.f,ECC_Visibility,Q)){const AActor* A=Hit.GetActor();
   if(A&&!A->GetClass()->GetName().Contains(TEXT("Landscape"))){Why=FString::Printf(TEXT("%s %.0f m ahead"),*A->GetName(),Hit.Distance/100.f);return true;}}}
 Why=TEXT("nothing built within 60 m ahead and she is not in it");return false;}

// A picture of a thing there (观察-18) frames it: inside the lens with nothing between, and the ground under the lens no
// more than three tenths of the picture (a 16 x 9 grid of rays through the frame; level ground near the thing's foot).
static bool OKStreetShotFramesAim(AOKStreetSocialScene* Scene,const FOKStreetSceneState::FHerPhoto& P,const FVector& Loc,const FRotator& Rot,FString& Why){
 if(!P.Aims.IsValidIndex(P.AimIndex))return true;
 UWorld* World=Scene->GetWorld();FCollisionQueryParams Q(SCENE_QUERY_STAT(OKStreetShotAim),false,Scene);
 const FVector Foot=P.Aims[P.AimIndex],Target=Foot+FVector(0,0,100);const FString& Name=P.AimNames[P.AimIndex];
 const float HalfH=35.f,HalfV=FMath::RadiansToDegrees(FMath::Atan(FMath::Tan(FMath::DegreesToRadians(HalfH))*float(OKStreetShotH)/float(OKStreetShotW)));
 const FVector To=Target-Loc,Local=Rot.UnrotateVector(To);
 if(Local.X<=0.f||FMath::Abs(FMath::RadiansToDegrees(FMath::Atan2(Local.Y,Local.X)))>HalfH*.85f||FMath::Abs(FMath::RadiansToDegrees(FMath::Atan2(Local.Z,Local.X)))>HalfV*.85f){Why=Name+TEXT(" is not in the frame");return false;}
 {FHitResult Hit;if(World->LineTraceSingleByChannel(Hit,Loc,Target,ECC_Visibility,Q)&&Hit.Distance<To.Size()-250.f){Why=FString::Printf(TEXT("%s is hidden by %s"),*Name,Hit.GetActor()?*Hit.GetActor()->GetName():TEXT("something"));return false;}}
 int32 Ground=0,All=0;
 for(int32 Y=0;Y<9;++Y)for(int32 X=0;X<16;++X){const float Yaw=(-1.f+(X+.5f)/8.f)*HalfH,Pitch=(1.f-(Y+.5f)/4.5f)*HalfV;++All;
  FHitResult Hit;const FVector Dir=Rot.RotateVector(FRotator(Pitch,Yaw,0).Vector());
  if(World->LineTraceSingleByChannel(Hit,Loc,Loc+Dir*8000.f,ECC_Visibility,Q)&&Hit.ImpactNormal.Z>.85f&&Hit.ImpactPoint.Z<Foot.Z+80.f)++Ground;}
 const float Share=All?float(Ground)/All:0.f;
 if(Share>.3f){Why=FString::Printf(TEXT("%s, but %.0f%% of it is ground"),*Name,Share*100.f);return false;}
 Why=FString::Printf(TEXT("%s in the frame, %.0f%% ground"),*Name,Share*100.f);return true;}

// Mostly flat white (an unloaded street under the sky) is not a picture of anything.
static bool OKStreetShotNotBlank(const TArray<FColor>& Px,float& White){
 int32 N=0;for(const FColor& C:Px){const int32 Hi=FMath::Max3(C.R,C.G,C.B),Lo=FMath::Min3(C.R,C.G,C.B);if(Lo>225&&Hi-Lo<14)++N;}
 White=Px.Num()?float(N)/Px.Num():1.f;return White<.5f;}

void AOKStreetSocialScene::TickPhotoShot(){
 auto& S=*State;const double Now=SceneTime();UWorld* World=GetWorld();if(!World)return;
 const double DtMs=FApp::GetDeltaTime()*1000.0;
 const float HisSpeed=DtMs>0?float(FVector::Dist2D(S.Male,S.ShotLastMale)/(DtMs/1000.0)):0.f;S.ShotLastMale=S.Male;
 // The cells the last one brought in go again (its source is gone): logged once streaming settles.
 if(S.ShotUnloadUntil>0){auto* WP=World->GetSubsystem<UWorldPartitionSubsystem>();
  if((WP&&WP->IsStreamingCompleted())||Now>S.ShotUnloadUntil){int64 Phys,Tex;OKStreetShotMemory(Phys,Tex);
   UE_LOG(LogTemp,Display,TEXT("Street photo shot: its cells %s; memory %.0f MB (%.0f before, peak %.0f), textures %.0f MB (%.0f before, peak %.0f)"),Now>S.ShotUnloadUntil?TEXT("not settled in 20 s"):TEXT("unloaded"),
    Phys/1048576.0,S.ShotMemBase/1048576.0,S.ShotMemPeak/1048576.0,Tex/1048576.0,S.ShotTexBase/1048576.0,S.ShotTexPeak/1048576.0);S.ShotUnloadUntil=0;}
  else return;}
 AActor* Rig=S.ShotRig.Get();
 if(!Rig){
  for(auto& P:S.HerPhotos){if(P.Requested||!S.Agents.IsValidIndex(P.Girl-1))continue;
   const bool Away=!P.ByHim&&!P.Drawing&&FVector::Dist2D(S.Agents[P.Girl-1].Position,S.Male)>2000.f;
   if(Away&&(S.Target!=INDEX_NONE||HisSpeed>250.f))return; // not while he talks or runs: its loading and capture cost frames
   FVector Loc;FRotator Rot;OKStreetPhotoView(this,S,P,Loc,Rot);
   FActorSpawnParameters SP;SP.SpawnCollisionHandlingOverride=ESpawnActorCollisionHandlingMethod::AlwaysSpawn;SP.ObjectFlags|=RF_Transient;
   Rig=World->SpawnActor<AActor>(AActor::StaticClass(),FTransform(Rot,Loc),SP);if(!Rig)return;
   auto* Root=NewObject<USceneComponent>(Rig,TEXT("Root"));Root->SetMobility(EComponentMobility::Movable);Rig->SetRootComponent(Root);Root->RegisterComponent();Rig->SetActorLocationAndRotation(Loc,Rot);
   if(Away){auto* Src=NewObject<UWorldPartitionStreamingSourceComponent>(Rig,TEXT("Source"));
    // What the lens looks at (a 120-degree sector out to 70 m) and round where she stands.
    FStreamingSourceShape Ahead;Ahead.bUseGridLoadingRange=false;Ahead.Radius=7000.f;Ahead.bIsSector=true;Ahead.SectorAngle=120.f;Src->Shapes.Add(Ahead);
    FStreamingSourceShape Round;Round.bUseGridLoadingRange=false;Round.Radius=1500.f;Src->Shapes.Add(Round);
    Src->Priority=EStreamingSourcePriority::High;Src->TargetState=EStreamingSourceTargetState::Activated;Src->EnableStreamingSource();Src->RegisterComponent();}
   S.ShotRig=Rig;S.ShotPhoto=P.Path;S.ShotAway=Away;S.ShotStarted=Now;S.ShotLoaded=0;S.ShotFrameMax=0;S.ShotLoc=Loc;S.ShotRot=Rot;
   OKStreetShotMemory(S.ShotMemBase,S.ShotTexBase);S.ShotMemPeak=S.ShotMemBase;S.ShotTexPeak=S.ShotTexBase;
   P.Requested=true;P.At=Now;
   UE_LOG(LogTemp,Display,TEXT("Street photo shot: actor=%d \"%s\" from %s%s"),P.Girl,*P.Topic,*Loc.ToCompactString(),Away?TEXT(", the city there loading"):TEXT(""));
   return;}
  return;}
 FOKStreetSceneState::FHerPhoto* P=S.HerPhotos.FindByPredicate([&](const FOKStreetSceneState::FHerPhoto& X){return X.Path==S.ShotPhoto;});
 auto End=[&](bool Ok,const FString& Why){
  if(P){P->Failed=!Ok;P->At=Now;}
  if(!Ok)UE_LOG(LogTemp,Warning,TEXT("Street photo shot: not taken (%s)"),*Why);
  UE_LOG(LogTemp,Display,TEXT("Street photo shot: %.1f s, longest frame %.1f ms"),Now-S.ShotStarted,S.ShotFrameMax);
  if(S.ShotAway)S.ShotUnloadUntil=Now+20.0;
  Rig->Destroy();S.ShotRig.Reset();S.ShotPhoto.Reset();};
 if(!P){End(false,TEXT("its photo is gone"));return;}
 if(Now-S.ShotStarted>.05)S.ShotFrameMax=FMath::Max(S.ShotFrameMax,DtMs);
 {int64 Phys,Tex;OKStreetShotMemory(Phys,Tex);S.ShotMemPeak=FMath::Max(S.ShotMemPeak,Phys);S.ShotTexPeak=FMath::Max(S.ShotTexPeak,Tex);}
 if(Now-S.ShotStarted>20.0){End(false,TEXT("the city there was not loaded in 20 s"));return;}
 if(S.ShotLoaded<=0){
  if(auto* Src=Rig->FindComponentByClass<UWorldPartitionStreamingSourceComponent>();Src&&!Src->IsStreamingCompleted())return;
  S.ShotLoaded=Now;
  // The lens: the game's look, its exposure settling over the next 0.6 s (captured each frame meanwhile).
  if(!GOKStreetShotTarget){GOKStreetShotTarget.Reset(NewObject<UTextureRenderTarget2D>(GetTransientPackage()));GOKStreetShotTarget->RenderTargetFormat=RTF_RGBA8;
   GOKStreetShotTarget->bForceLinearGamma=true;GOKStreetShotTarget->TargetGamma=2.2f;GOKStreetShotTarget->InitAutoFormat(OKStreetShotW,OKStreetShotH);GOKStreetShotTarget->UpdateResourceImmediate(true);}
  auto* C=NewObject<USceneCaptureComponent2D>(Rig,TEXT("Lens"));C->SetupAttachment(Rig->GetRootComponent());C->CaptureSource=SCS_FinalColorLDR;C->FOVAngle=70.f;C->TextureTarget=GOKStreetShotTarget.Get();
  C->bCaptureEveryFrame=true;C->bCaptureOnMovement=false;C->bAlwaysPersistRenderingState=true;
  if(S.Camera.IsValid())C->PostProcessSettings=S.Camera->GetCameraComponent()->PostProcessSettings;C->PostProcessBlendWeight=1.f;
  C->PostProcessSettings.bOverride_AutoExposureSpeedUp=true;C->PostProcessSettings.AutoExposureSpeedUp=12.f;C->PostProcessSettings.bOverride_AutoExposureSpeedDown=true;C->PostProcessSettings.AutoExposureSpeedDown=12.f;
  // Not in the way: the one holding the phone (in a view of hers, her own raised arm filled the frame) and anyone
  // within 2 m of the lens; the people a portrait is of stay.
  {TArray<UPrimitiveComponent*> Hide;
   for(int32 I=1;I<S.Manifest.Characters.Num();++I)if(S.Agents.IsValidIndex(I-1)){
    const bool Subject=I==P->Girl&&(P->Subject!=TEXT("scene")||P->ByHim);
    if(!Subject&&(I==P->Girl||FVector::Dist2D(S.Agents[I-1].Position,S.ShotLoc)<200.f))OKGetCrowdRuntimeCharacterComponents(this,I,Hide);}
   if(!P->ByHim&&P->Subject==TEXT("scene")&&FVector::Dist2D(S.Male,S.ShotLoc)<200.f)OKGetCrowdRuntimeCharacterComponents(this,0,Hide);
   for(UPrimitiveComponent* H:Hide)C->HiddenComponents.Add(H);}
  C->RegisterComponent();return;}
 if(Now-S.ShotLoaded<.6)return;
 FString Why;
 if(!OKStreetShotHasSubject(this,S,*P,S.ShotLoc,S.ShotRot,Why)||!OKStreetShotFramesAim(this,*P,S.ShotLoc,S.ShotRot,Why)){
  // Of a thing there that did not frame: the next one she sees; only when none does is it not taken (观察-18).
  if(P->AimIndex+1<P->Aims.Num()){UE_LOG(LogTemp,Display,TEXT("Street photo shot: %s; trying %s"),*Why,*P->AimNames[P->AimIndex+1]);
   ++P->AimIndex;P->Requested=false;if(S.ShotAway)S.ShotUnloadUntil=Now+20.0;Rig->Destroy();S.ShotRig.Reset();S.ShotPhoto.Reset();return;}
  End(false,Why);return;}
 TArray<FColor> Px;const double T0=FPlatformTime::Seconds();
 FTextureRenderTargetResource* Res=GOKStreetShotTarget->GameThread_GetRenderTargetResource();
 if(!Res||!Res->ReadPixels(Px)||Px.Num()!=OKStreetShotW*OKStreetShotH){End(false,TEXT("the picture could not be read"));return;}
 const double ReadMs=(FPlatformTime::Seconds()-T0)*1000.0;
 float White=0;if(!OKStreetShotNotBlank(Px,White)){End(false,FString::Printf(TEXT("%.0f%% of it flat white"),White*100.f));return;}
 for(FColor& C:Px)C.A=255;TArray64<uint8> Png;FImageUtils::PNGCompressImageArray(OKStreetShotW,OKStreetShotH,TArrayView64<const FColor>(Px.GetData(),Px.Num()),Png);
 if(!FFileHelper::SaveArrayToFile(Png,*P->Path)){End(false,TEXT("the file could not be written"));return;}
 UE_LOG(LogTemp,Display,TEXT("Street photo shot: taken (%s; %.0f%% flat white; read %.1f ms) %s"),*Why,White*100.f,ReadMs,*P->Path);
 End(true,FString());}