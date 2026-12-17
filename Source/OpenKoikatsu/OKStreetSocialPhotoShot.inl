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

// A picture of a thing there (观察-18) frames it. 0: it does. 1: something stands in front of it (a bicycle before the
// fountain): the lens moves a step aside, and taken as it is when every step is blocked too (the same thing, not
// another). 2: not a picture of it (outside the frame's middle third, behind a wall, mostly ground): the next thing.
// The thing is its mesh's bounds at the anchor when found (OKStreetSubjectBox), else round the anchor; the ground under
// the lens no more than three tenths of the picture (a 16 x 9 grid of rays through the frame, level ground at its foot).
static int32 OKStreetShotFramesAim(AOKStreetSocialScene* Scene,const FOKStreetSceneState::FHerPhoto& P,const FVector& Loc,const FRotator& Rot,FString& Why){
 if(!P.Aims.IsValidIndex(P.AimIndex))return 0;
 UWorld* World=Scene->GetWorld();FCollisionQueryParams Q(SCENE_QUERY_STAT(OKStreetShotAim),false,Scene);
 const FVector Foot=P.Aims[P.AimIndex];const FString& Name=P.AimNames[P.AimIndex];
 const UPrimitiveComponent* Mesh=nullptr;const FBox Box=OKStreetSubjectBox(World,Foot,P.AimKinds.IsValidIndex(P.AimIndex)?P.AimKinds[P.AimIndex]:FString(),&Mesh);
 const FVector Target=Box.IsValid?Box.GetCenter():Foot+FVector(0,0,100);const FVector Half=Box.IsValid?Box.GetExtent():FVector(300.f,300.f,100.f);
 const float HalfH=35.f,HalfV=FMath::RadiansToDegrees(FMath::Atan(FMath::Tan(FMath::DegreesToRadians(HalfH))*float(OKStreetShotH)/float(OKStreetShotW)));
 // Its middle in the middle third of the picture.
 const FVector Local=Rot.UnrotateVector(Target-Loc);
 if(Local.X<=0.f||FMath::Abs(Local.Y/Local.X)>FMath::Tan(FMath::DegreesToRadians(HalfH))/3.f||FMath::Abs(Local.Z/Local.X)>FMath::Tan(FMath::DegreesToRadians(HalfV))/3.f){Why=Name+TEXT(" is not in the middle third of the frame");return 2;}
 // In sight: its middle and four points round it (a third of its size out); what stops a ray short of it, other than
 // the thing itself, stands in front. Its middle hidden by a wall far bigger than clutter: not a picture of it.
 const FVector Right=Rot.RotateVector(FVector(0,1,0)),Up=FVector(0,0,1);int32 Blocked=0;FString By;
 const FVector Points[5]={Target,Target+Right*Half.Y*.66f,Target-Right*Half.Y*.66f,Target+Up*Half.Z*.66f,Target-Up*Half.Z*.5f};
 for(int32 I=0;I<5;++I){FHitResult Hit;const float Dist=FVector::Dist(Loc,Points[I]);
  if(World->LineTraceSingleByChannel(Hit,Loc,Points[I],ECC_Visibility,Q)&&Hit.Distance<Dist-100.f&&(!Mesh||Hit.GetComponent()!=Mesh)&&!(Box.IsValid&&Box.ExpandBy(50.f).IsInside(Hit.ImpactPoint))){++Blocked; /* not the thing itself (its probed box when it has no mesh) */
   if(By.IsEmpty()&&Hit.GetActor())By=Hit.GetActor()->GetName();
   if(I==0&&Hit.Distance<Dist-400.f&&Hit.GetComponent()&&Hit.GetComponent()->Bounds.BoxExtent.Size()>1500.f){ /* a wall well before it; nearer (a bicycle beside it, even in one merged model) is only in front */Why=FString::Printf(TEXT("%s is behind %s"),*Name,*By);return 2;}}}
 if(Blocked>=2){Why=FString::Printf(TEXT("%s: %d of 5 rays stopped by %s in front"),*Name,Blocked,*By);return 1;}
 int32 Ground=0,All=0;
 for(int32 Y=0;Y<9;++Y)for(int32 X=0;X<16;++X){const float Yaw=(-1.f+(X+.5f)/8.f)*HalfH,Pitch=(1.f-(Y+.5f)/4.5f)*HalfV;++All;
  FHitResult Hit;const FVector Dir=Rot.RotateVector(FRotator(Pitch,Yaw,0).Vector());
  if(World->LineTraceSingleByChannel(Hit,Loc,Loc+Dir*8000.f,ECC_Visibility,Q)&&Hit.ImpactNormal.Z>.85f&&Hit.ImpactPoint.Z<Foot.Z+80.f)++Ground;}
 const float Share=All?float(Ground)/All:0.f;
 if(Share>.3f){Why=FString::Printf(TEXT("%s, but %.0f%% of it is ground"),*Name,Share*100.f);return 2;}
 Why=FString::Printf(TEXT("%s in the middle of the frame (%s), %.0f%% ground"),*Name,Box.IsValid?TEXT("its mesh"):TEXT("its anchor"),Share*100.f);return 0;}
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
 // Of a thing there (观察-18): neither of them in it, hidden again each frame until it is taken (her meshes may be made
 // anew meanwhile: she stood in front of the fountain in the picture though hidden when the lens was set up).
 if(P->Aims.IsValidIndex(P->AimIndex))if(auto* Lens=Rig->FindComponentByClass<USceneCaptureComponent2D>()){TArray<UPrimitiveComponent*> Hide;
  OKGetCrowdRuntimeCharacterComponents(this,P->Girl,Hide);OKGetCrowdRuntimeCharacterComponents(this,0,Hide);for(UPrimitiveComponent* H:Hide)Lens->HiddenComponents.AddUnique(H);}
 if(Now-S.ShotLoaded<.6)return;
 FString Why;
 // Of a thing there (观察-18): something in front of it moves the lens a step aside (four tries, then taken as it is);
 // not a picture of it: the next thing she sees; only when none is it not taken.
 auto Again=[&](){P->Requested=false;if(S.ShotAway)S.ShotUnloadUntil=Now+20.0;Rig->Destroy();S.ShotRig.Reset();S.ShotPhoto.Reset();};
 const int32 Frame=!OKStreetShotHasSubject(this,S,*P,S.ShotLoc,S.ShotRot,Why)?2:OKStreetShotFramesAim(this,*P,S.ShotLoc,S.ShotRot,Why);
 if(Frame==1&&P->Step<4){UE_LOG(LogTemp,Display,TEXT("Street photo shot: %s; a step aside (%d)"),*Why,P->Step+1);++P->Step;Again();return;}
 if(Frame==1)UE_LOG(LogTemp,Display,TEXT("Street photo shot: %s at every step aside; taken as it is"),*Why);
 if(Frame==2){
  if(P->AimIndex+1<P->Aims.Num()){UE_LOG(LogTemp,Display,TEXT("Street photo shot: %s; trying %s"),*Why,*P->AimNames[P->AimIndex+1]);++P->AimIndex;P->Step=0;Again();return;}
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