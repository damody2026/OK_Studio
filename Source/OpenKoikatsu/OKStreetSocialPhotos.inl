#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "Engine/OverlapResult.h"
// Included by OKStreetSocialScene.cpp: photos (Docs/STREET_NEW_FEATURES_PLAN.md 0-3). Every picture is filed by the rules
// (photos.rs: who took it, where, when, who is in it, whose album); here the picture is taken, shown and sent.

// A photo's picture for Slate, loaded once from its PNG (kept for the run: the album and the threads show the same ones).
const FSlateBrush* OKStreetPhotoBrush(const FString& File){
 static TMap<FString,TSharedPtr<FSlateDynamicImageBrush>> Brushes;
 if(const TSharedPtr<FSlateDynamicImageBrush>* Have=Brushes.Find(File))return Have->Get();
 TSharedPtr<FSlateDynamicImageBrush> Brush=MakeShared<FSlateDynamicImageBrush>(FName(*File),FVector2D(320,180));
 Brushes.Add(File,Brush);return Brush.Get();
}

// The names photos.rs puts in a caption: places by id, heroines by stable id.
static void OKStreetPhotoNames(const FOKStreetSceneState& S,const TSharedRef<FJsonObject>& Request){
 auto Places=MakeShared<FJsonObject>();for(const auto& P:OKStreetPlaces())Places->SetStringField(P.Id,P.Name);Request->SetObjectField(TEXT("place_names"),Places);
 auto Names=MakeShared<FJsonObject>();for(int32 I=1;I<S.Manifest.Characters.Num();++I)Names->SetStringField(OKStreetStableId(S.Manifest.Characters[I]),S.Manifest.Characters[I].Name);Request->SetObjectField(TEXT("names"),Names);
}

// Her drawing as a drawing: the view she drew turned into a pencil-and-wash sketch (fewer tones, paper colour, the
// edges drawn in). Only the look; what it is and whose is the rules'.
static bool OKStreetSketchify(const FString& Path){
 TArray<uint8> Bytes;if(!FFileHelper::LoadFileToArray(Bytes,*Path))return false;
 IImageWrapperModule& Images=FModuleManager::LoadModuleChecked<IImageWrapperModule>("ImageWrapper");
 TSharedPtr<IImageWrapper> In=Images.CreateImageWrapper(EImageFormat::PNG);TArray<uint8> Raw;
 if(!In.IsValid()||!In->SetCompressed(Bytes.GetData(),Bytes.Num())||!In->GetRaw(ERGBFormat::BGRA,8,Raw))return false;
 const int32 W=In->GetWidth(),H=In->GetHeight();if(W<3||H<3)return false;
 TArray<float> Lum;Lum.SetNumUninitialized(W*H);
 for(int32 I=0;I<W*H;++I)Lum[I]=(.114f*Raw[I*4]+.587f*Raw[I*4+1]+.299f*Raw[I*4+2])/255.f;
 TArray<uint8> Out=Raw;const FLinearColor Paper(.96f,.93f,.86f);
 for(int32 Y=0;Y<H;++Y)for(int32 X=0;X<W;++X){const int32 I=Y*W+X;
  const int32 X0=FMath::Max(X-1,0),X1=FMath::Min(X+1,W-1),Y0=FMath::Max(Y-1,0),Y1=FMath::Min(Y+1,H-1);
  const float Gx=Lum[Y*W+X1]-Lum[Y*W+X0],Gy=Lum[Y1*W+X]-Lum[Y0*W+X];const float Edge=FMath::Clamp(FMath::Sqrt(Gx*Gx+Gy*Gy)*4.f,0.f,1.f);
  for(int32 C=0;C<3;++C){float V=Raw[I*4+C]/255.f;V=FMath::RoundToFloat(V*4.f)/4.f; // a few washes of colour
   const float P=C==0?Paper.B:C==1?Paper.G:Paper.R;V=FMath::Lerp(V,P,.4f)*(1.f-.75f*Edge); // on paper, with pencil lines
   Out[I*4+C]=uint8(FMath::Clamp(V,0.f,1.f)*255.f);}
  Out[I*4+3]=255;}
 TSharedPtr<IImageWrapper> Png=Images.CreateImageWrapper(EImageFormat::PNG);
 if(!Png.IsValid()||!Png->SetRaw(Out.GetData(),Out.Num(),W,H,ERGBFormat::BGRA,8))return false;
 const TArray64<uint8>& Data=Png->GetCompressed();return FFileHelper::SaveArrayToFile(TArrayView64<const uint8>(Data.GetData(),Data.Num()),*Path);
}

// A picture was saved: filed (photo_taken), and sent to her phone thread when SendTo is a girl (she took it for him).
// Place: where it was taken; her photo far from him is filed where she is (R2-04: sent after work from her shop).
int32 AOKStreetSocialScene::PhotoFiled(const FString& File,const FString& Taker,const TArray<FString>& People,const FString& Topic,int32 SendTo,const FString& Album,const FString& Place){
 auto& S=*State;auto Request=OKRulesRequest(TEXT("photo_taken"));OKRulesPutExt(S,Request);
 const int64 Now=OKStreetMindNow(S);Request->SetNumberField(TEXT("minute"),double(Now%1440));Request->SetStringField(TEXT("file"),File);Request->SetStringField(TEXT("place"),Place.IsEmpty()?PlaceHere(S.Male):Place);
 Request->SetStringField(TEXT("taker"),Taker);Request->SetStringField(TEXT("topic"),Topic);Request->SetStringField(TEXT("album"),Album);
 TArray<TSharedPtr<FJsonValue>> In;for(const FString& P:People)In.Add(MakeShared<FJsonValueString>(P));Request->SetArrayField(TEXT("people"),In);
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return 0;
 auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);if(!CommitStore(MoveTemp(Candidate)))return 0;
 UE_LOG(LogTemp,Display,TEXT("Street photo: filed #%d by %s (%s) %s"),int32(Out->GetNumberField(TEXT("id"))),*Taker,*Topic,*File);
 if(SendTo!=INDEX_NONE)SendPhoto(Taker,SendTo,MakeShared<FJsonValueNumber>(Out->GetNumberField(TEXT("id"))));
 return int32(Out->GetNumberField(TEXT("id")));
}

// She takes a photo (the AI said so): the view as it is, without the game's panels; filed once it is on disk.
// LaterId: what she said she would send (R2-04), taken where she is, away from him: no "she takes a photo" line here.
bool AOKStreetSocialScene::HerPhoto(int32 Girl,const FString& Topic,const FString& Subject,bool bSend,bool bDrawing,int32 LaterId){
 auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Girl)||!S.Agents.IsValidIndex(Girl-1)||FScreenshotRequest::IsScreenshotRequested())return false;
 const FString Directory=(S.Manifest.SavePath.IsEmpty()?FPaths::ProjectSavedDir()/TEXT("StreetSocial"):FPaths::GetPath(S.Manifest.SavePath))/TEXT("Photos");IFileManager::Get().MakeDirectory(*Directory,true);
 FOKStreetSceneState::FHerPhoto P;P.Girl=Girl;P.Topic=Topic;P.Subject=Subject;P.Send=bSend;P.Drawing=bDrawing;P.At=SceneTime();P.LaterId=LaterId;
 P.Path=Directory/(TEXT("Her-")+FDateTime::UtcNow().ToString(TEXT("%Y%m%d-%H%M%S"))+TEXT("-")+FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".png"));
 // What it is of (观察-18), one way for a drawing and a photo of a named thing: the things really there she sees.
 // A drawing: the one chosen when she began (and told to her), unless her own words since named another one there;
 // a photo: the things there its topic names ("the fountain"). None: her view as before.
 if(Subject==TEXT("scene")&&!P.ByHim){
  TArray<FVector> At;TArray<FString> Names,Kinds;
  if(bDrawing&&S.Draw.Girl==Girl){At=S.Draw.At;Names=S.Draw.Names;Kinds=S.Draw.Kinds;}else OKStreetSubjectsInView(this,S,Girl,At,Names,Kinds);
  if(bDrawing){P.Aims=At;P.AimNames=Names;P.AimKinds=Kinds;} // in the order she was told (her own words reorder it as she says them: HistoryAdd)
  else if(!Topic.IsEmpty())for(int32 I=0;I<Names.Num();++I)if(Topic.Contains(Names[I])){P.Aims.Add(At[I]);P.AimNames.Add(Names[I]);P.AimKinds.Add(Kinds.IsValidIndex(I)?Kinds[I]:FString());}
  if(P.Aims.Num()){UE_LOG(LogTemp,Display,TEXT("Street photo: actor=%d %s of %s"),Girl,bDrawing?TEXT("draws"):TEXT("photographs"),*FString::Join(P.AimNames,TEXT(", then ")));}
  else UE_LOG(LogTemp,Display,TEXT("Street photo: actor=%d \"%s\" names none of what she sees (%s); her view"),Girl,*Topic,*FString::Join(Names,TEXT(", ")));}
 S.HerPhotos.Add(P); // taken next frame from her view (TickPhotos)
 if(!bDrawing&&LaterId<=0){S.FreeTalkNotice=OKMsg(TEXT("ui.photos.she_takes_photo"),{{TEXT("name"),S.Manifest.Characters[Girl].Name}});RefreshUI();}
 return true;
}

// Her eyes: her head bone when it is where she is (far from him her pose is not kept up and the bone was 350 m off, the
// lens went into another building, R2-04 A), else standing height over her feet.
static FVector OKStreetHerEye(AOKStreetSocialScene* Scene,const FOKStreetSceneState& S,int32 Girl){
 FVector Her=S.Agents[Girl-1].Position+FVector(0,0,150);
 {FVector H;if(OKGetCrowdRuntimeBonePosition(Scene,Girl,TEXT("cf_j_head"),H)&&FVector::Dist2D(H,S.Agents[Girl-1].Position)<300.f)Her=H;}
 return Her;}

// The name of a thing one draws or photographs (ui.photos.subject_<kind>: the fountain, the pond); a spot that is only
// somewhere to sit or stand (seat, stair, tandem) has none.
static FString OKStreetSubjectKind(const FString& Anchor){
 FString Base=Anchor;while(Base.Len()&&(FChar::IsDigit(Base[Base.Len()-1])||Base[Base.Len()-1]==TEXT('_')))Base=Base.LeftChop(1);return Base;}
static FString OKStreetSubjectName(const FString& Anchor){
 const FString Key=TEXT("ui.photos.subject_")+OKStreetSubjectKind(Anchor);const FString Name=OKT(*Key);return Name==Key?FString():Name;}

// The thing an anchor stands for, as built (观察-18): the anchor is a spot beside it (the fountain sat at the frame's edge
// with a bicycle in front). The static mesh at it whose name says what it is, else the biggest one standing within 4 m of
// it that is neither the ground nor a whole building; none found: an invalid box (the anchor itself is aimed at).
static FBox OKStreetSubjectBox(UWorld* World,const FVector& Anchor,const FString& Kind,const UPrimitiveComponent** Mesh){
 if(Mesh)*Mesh=nullptr;if(!World)return FBox(ForceInit);
 TArray<FOverlapResult> Hits;FCollisionQueryParams Q(SCENE_QUERY_STAT(OKStreetSubjectMesh),false);
 World->OverlapMultiByObjectType(Hits,Anchor+FVector(0,0,100),FQuat::Identity,FCollisionObjectQueryParams(FCollisionObjectQueryParams::AllStaticObjects),FCollisionShape::MakeSphere(400.f),Q);
 const UPrimitiveComponent* Best=nullptr;float BestScore=-1.f;
 for(const FOverlapResult& H:Hits){const UPrimitiveComponent* C=H.GetComponent();if(!C)continue;const FBoxSphereBounds& B=C->Bounds;
  // Not flat (the paving round the fountain was picked: its middle at the ground, the lens looked straight down at it).
  if(B.BoxExtent.Z<50.f||B.BoxExtent.Z<.2f*FMath::Max(B.BoxExtent.X,B.BoxExtent.Y)||B.BoxExtent.X>1500.f||B.BoxExtent.Y>1500.f||FVector::Dist2D(B.Origin,Anchor)>400.f)continue;
  FString Named=C->GetName();if(const AActor* O=C->GetOwner())Named+=O->GetName();
  if(const UStaticMeshComponent* SM=Cast<UStaticMeshComponent>(C);SM&&SM->GetStaticMesh())Named+=SM->GetStaticMesh()->GetName();
  const float Score=(!Kind.IsEmpty()&&Named.Contains(Kind)?1e6f:0.f)+B.BoxExtent.Size();
  if(Score>BestScore){BestScore=Score;Best=C;}}
 if(!Best){
  // No mesh of its own (the park is one model, and the fountain's anchor is a spot beside it): the nearest thing built
  // round the anchor at chest height, probed in 8 directions; its middle 1.5 m in from where the ray meets it, its top
  // where a ray from above meets it there.
  FCollisionQueryParams TQ(SCENE_QUERY_STAT(OKStreetSubjectProbe),false);float BestD=601.f;FVector At0=Anchor,Dir0=FVector::ForwardVector;
  for(int32 K=0;K<8;++K){const FVector Dir=FRotator(0,K*45.f,0).Vector();FHitResult H;const FVector From=Anchor+FVector(0,0,100);
   if(World->LineTraceSingleByChannel(H,From,From+Dir*600.f,ECC_Visibility,TQ)&&H.Distance<BestD&&FMath::Abs(H.ImpactNormal.Z)<.5f){BestD=H.Distance;At0=H.ImpactPoint;Dir0=Dir;}}
  if(BestD>600.f)return FBox(ForceInit);
  FVector C=At0+Dir0*150.f;float TopZ=Anchor.Z+200.f;
  {FHitResult Top;if(World->LineTraceSingleByChannel(Top,FVector(C.X,C.Y,Anchor.Z+1000.f),FVector(C.X,C.Y,Anchor.Z),ECC_Visibility,TQ))TopZ=Top.ImpactPoint.Z;}
  const float HalfZ=FMath::Clamp((TopZ-Anchor.Z)*.5f,50.f,400.f);C.Z=Anchor.Z+HalfZ;const FBox Probed(C-FVector(200.f,200.f,HalfZ),C+FVector(200.f,200.f,HalfZ));
  {static TSet<FString> Told;const FString Key=Kind+Anchor.ToCompactString();if(!Told.Contains(Key)){Told.Add(Key);UE_LOG(LogTemp,Display,TEXT("Street photo: %s at %s probed as built at %s (%.0f cm off the anchor, top %.0f)"),*Kind,*Anchor.ToCompactString(),*C.ToCompactString(),FVector::Dist2D(C,Anchor),TopZ);}}
  return Probed;}
 if(Mesh)*Mesh=Best;
 {static TSet<FString> Told;const FString Key=Kind+Best->GetName();if(!Told.Contains(Key)){Told.Add(Key);UE_LOG(LogTemp,Display,TEXT("Street photo: %s at %s is %s (%s)"),*Kind,*Anchor.ToCompactString(),*Best->GetName(),*Best->Bounds.GetBox().ToString());}}
 return Best->Bounds.GetBox();}

// The things really there that she sees from her eyes (观察-18): the places' anchors with a subject name, within 70 m on
// her floor, nothing built between; nearest first, one of each name, at most four. Her drawing of "the fountain" was the
// paving in front of the bench: what is drawn is chosen from these, and she is told which.
static void OKStreetSubjectsInView(AOKStreetSocialScene* Scene,const FOKStreetSceneState& S,int32 Girl,TArray<FVector>& At,TArray<FString>& Names,TArray<FString>& Kinds){
 At.Reset();Names.Reset();Kinds.Reset();if(!Scene||!S.Agents.IsValidIndex(Girl-1))return;UWorld* World=Scene->GetWorld();if(!World)return;
 const FVector Feet=S.Agents[Girl-1].Position,Eye=OKStreetHerEye(Scene,S,Girl);
 struct FSeen{float Dist;FVector At;FString Name,Kind;};TArray<FSeen> Seen;
 FCollisionQueryParams Q(SCENE_QUERY_STAT(OKStreetSubjects),false,Scene);
 // The place she is in (its rooms hold her): the park's fountain, not the shrine's ema boards next door. Out on the
 // street, any place's within reach.
 TArray<const FOKStreetPlace*> In;for(const auto& Place:OKStreetPlaces())for(const FBox& B:Place.Rooms)if(B.ExpandBy(300.f).IsInside(Feet)){In.Add(&Place);break;}
 for(const auto& Place:OKStreetPlaces())if(In.IsEmpty()||In.Contains(&Place))for(const auto& A:Place.Anchors){
  const float Dist=FVector::Dist2D(A.Position,Feet);if(Dist>7000.f||FMath::Abs(A.Position.Z-Feet.Z)>300.f)continue;
  const FString Name=OKStreetSubjectName(A.Name);if(Name.IsEmpty())continue;
  const FVector Mid=A.Position+FVector(0,0,100);FHitResult Hit;
  // Behind a wall or a tree; the thing's own rim is not in front of it (the fountain's basin, in the park's one merged
  // model, stopped the ray 19 m off and her photo of "the fountain" fell back to her view of nothing).
  if(World->LineTraceSingleByChannel(Hit,Eye,Mid,ECC_Visibility,Q)&&Hit.Distance<FVector::Dist(Eye,Mid)-250.f){
   const FBox Own=OKStreetSubjectBox(World,A.Position,OKStreetSubjectKind(A.Name),nullptr);
   if(!(Own.IsValid?Own.ExpandBy(100.f).IsInside(Hit.ImpactPoint):FVector::Dist2D(Hit.ImpactPoint,A.Position)<600.f))continue;}
  if(const FSeen* Have=Seen.FindByPredicate([&Name](const FSeen& X){return X.Name==Name;});Have&&Have->Dist<=Dist)continue;
  Seen.RemoveAll([&Name](const FSeen& X){return X.Name==Name;});Seen.Add({Dist,A.Position,Name,OKStreetSubjectKind(A.Name)});}
 Seen.Sort([](const FSeen& L,const FSeen& R){return L.Dist<R.Dist;});
 for(int32 I=0;I<Seen.Num()&&I<4;++I){At.Add(Seen[I].At);Names.Add(Seen[I].Name);Kinds.Add(Seen[I].Kind);}}

// Where the phone is held: at her eyes looking at him (subject him), at arm's length facing both (both), along her
// gaze a little upward (the view: the sky, the moon, the street); on a photo walk or a drawing, from him to her or her view.
static void OKStreetPhotoView(AOKStreetSocialScene* Scene,const FOKStreetSceneState& S,const FOKStreetSceneState::FHerPhoto& P,FVector& Loc,FRotator& Rot){
 FVector Her=OKStreetHerEye(Scene,S,P.Girl),Him=S.Male+FVector(0,0,155);
 // Of a thing there (what she draws, a photo of a named thing, 观察-18): at her eye height, toward the middle of the thing
 // as built (its mesh; else round the anchor), from where it is about half of the 70-degree frame's width (3 to 15 m, no
 // farther than she is), aimed a little above it so the ground is under a third and it stays in the middle third.
 if(P.Aims.IsValidIndex(P.AimIndex)){FVector Target=P.Aims[P.AimIndex]+FVector(0,0,100);float Width=600.f;
  const FBox Box=OKStreetSubjectBox(Scene->GetWorld(),P.Aims[P.AimIndex],P.AimKinds.IsValidIndex(P.AimIndex)?P.AimKinds[P.AimIndex]:FString(),nullptr);
  if(Box.IsValid){Target=Box.GetCenter();Width=2.f*FMath::Max(Box.GetExtent().X,Box.GetExtent().Y);}
  // Stepping back to that distance even when she stands nearer (1.5 m from the fountain framed a corner of it).
  const float Back=FMath::Clamp(Width/(2.f*FMath::Tan(FMath::DegreesToRadians(35.f))*.5f),300.f,1500.f);
  // From her side of it, turned round it as far as needed so that neither of them stands between the lens and it
  // (stepping back put both of them in front of the fountain).
  FVector Dir=(Target-Her).GetSafeNormal2D();
  {const FVector Flat(Target.X,Target.Y,0.f);const FVector People[2]={S.Agents[P.Girl-1].Position,S.Male};
   for(const float Turn:{0.f,45.f,-45.f,90.f,-90.f,135.f,-135.f,180.f}){const FVector D=FRotator(0,Turn,0).RotateVector(Dir);const FVector Lens=Flat-D*Back;bool Clear=true;
    for(const FVector& X:People)if(FMath::PointDistToSegment(FVector(X.X,X.Y,0.f),Lens,Flat)<150.f){Clear=false;break;}
    if(Clear){Dir=D;break;}}}
  // Something standing in front (a bicycle before the fountain): a step or two aside (Step 1..4: right, left, two right,
  // two left), the same thing.
  const FVector Side=FVector(-Dir.Y,Dir.X,0.f)*(P.Step==0?0.f:(P.Step%2?1.f:-1.f)*(P.Step<=2?80.f:160.f));
  Loc=FVector(Target.X,Target.Y,Her.Z)-Dir*Back+Side;Rot=(Target+FVector(0,0,.13f*Back)-Loc).Rotation();Rot.Roll=0;return;}
 {FVector H;if(OKGetCrowdRuntimeBonePosition(Scene,0,TEXT("cm_j_head"),H)||OKGetCrowdRuntimeBonePosition(Scene,0,TEXT("cf_j_head"),H))Him=H;}
 FVector Gaze=FRotator(0,S.Rotations[P.Girl].Yaw+90.f,0).Vector(); // her forward is facing yaw + 90
 // The view (the moon, what she drew) is not him: when she is turned to him (they were talking), it is the other way.
 if(P.Subject==TEXT("scene")&&FVector::DotProduct(Gaze,(Him-Her).GetSafeNormal2D())>.5f)Gaze=(Her-Him).GetSafeNormal2D();
 // A photo of a person: from about 2.3 m, aimed at the chest so the upper body is in it (from 30 cm it was her face).
 // From 40 degrees aside: straight from the photographer's side the other one stood in the way (his back filled it).
 auto Portrait=[&](const FVector& From,const FVector& Of){const FVector Chest=Of-FVector(0,0,35);Loc=Chest+FRotator(0,40,0).RotateVector((From-Of).GetSafeNormal2D())*230.f+FVector(0,0,15);Rot=(Chest-Loc).Rotation();};
 if(P.ByHim){Portrait(Him,Her);return;}
 if(P.Subject==TEXT("him")){Portrait(Her,Him);return;}
 if(P.Subject==TEXT("both")){const FVector Mid=(Her+Him)*.5f;Loc=Mid+Gaze*90.f+FVector(0,0,15);Rot=(Mid-Loc).Rotation();return;}
 // Of a place (her shop, R2-04 A): across the room she is in, toward its far corner, a little down (it was the street
 // out of the café door).
 if(!P.Place.IsEmpty())if(const FOKStreetPlace* Pl=OKStreetFindPlace(P.Place)){const FVector Feet=S.Agents[P.Girl-1].Position;const FBox* In=nullptr;
  for(const FBox& B:Pl->Rooms)if(B.ExpandBy(50.f).IsInside(Feet)){In=&B;break;}
  if(In){FVector Far=Feet;float Best=-1.f;for(int32 C=0;C<4;++C){const FVector Corner(C&1?In->Max.X:In->Min.X,C&2?In->Max.Y:In->Min.Y,Feet.Z);const float D=FVector::Dist2D(Corner,Feet);if(D>Best){Best=D;Far=Corner;}}
   const FVector Dir=(Far-Feet).GetSafeNormal2D();Loc=Her-Dir*20.f;Rot=FRotator(-8.f,Dir.Rotation().Yaw,0);return;}}
 // Nothing named there: the view at her eyes, level for a drawing (it looked down from a seat and half of it was paving).
 Loc=Her+Gaze*30.f;Rot=FRotator(P.Drawing?2.f:15.f,Gaze.Rotation().Yaw,0);
}

// A screenshot while the window is minimized: the back buffer is 8x8 then and the engine's copy of a 3840x1978 viewport
// out of it asserts in D3D12 (the game died on 三月七's beach photo, R6-188c). Held from after the actors' ticks (every
// request of the frame is in) until the window is back, then asked for again: the photo, an MCP shot, a probe's.
static void OKStreetHoldShotsWhileMinimized(UWorld* World,ELevelTick,float){
 static TArray<TPair<FString,bool>> Held; // file, with the UI
 if(!World||!World->IsGameWorld()||!GEngine||!GEngine->GameViewport)return;
 const TSharedPtr<SWindow> Window=GEngine->GameViewport->GetWindow();
 const FViewport* Viewport=GEngine->GameViewport->Viewport;
 const bool Hidden=(Window.IsValid()&&Window->IsWindowMinimized())||!Viewport||Viewport->GetSizeXY().X<=8||Viewport->GetSizeXY().Y<=8;
 if(Hidden&&FScreenshotRequest::IsScreenshotRequested()){
  const FString File=FScreenshotRequest::GetFilename();
  if(!Held.ContainsByPredicate([&File](const TPair<FString,bool>& H){return H.Key==File;})){Held.Add({File,FScreenshotRequest::ShouldShowUI()});UE_LOG(LogTemp,Display,TEXT("Street screenshot: window minimized; %s held until it is back"),*File);}
  FScreenshotRequest::Reset();}
 else if(!Hidden&&!Held.IsEmpty()&&!FScreenshotRequest::IsScreenshotRequested()){const auto Next=Held[0];Held.RemoveAt(0); // one a frame
  FScreenshotRequest::RequestScreenshot(Next.Key,Next.Value,false);UE_LOG(LogTemp,Display,TEXT("Street screenshot: window back; %s taken"),*Next.Key);}
}

void AOKStreetSocialScene::TickPhotos(){
 {static bool Bound=false;if(!Bound){FWorldDelegates::OnWorldPostActorTick.AddStatic(&OKStreetHoldShotsWhileMinimized);Bound=true;}}
 auto& S=*State;const double Now=SceneTime();
 // Taken by a lens of its own where the phone is held (OKStreetSocialPhotoShot.inl): his view stays his.
 TickPhotoShot();
 for(int32 K=S.HerPhotos.Num()-1;K>=0;--K){const auto P=S.HerPhotos[K];if(!P.Requested||P.Path==S.ShotPhoto)continue;
  // Not taken (the city there not loaded in time, nothing in it): what she said she would send waits (for him to be
  // near); one she said she was sending now is one she will send later; never "sent" with nothing (R2-04).
  if(P.Failed){S.HerPhotos.RemoveAt(K);
   // A drawing that framed nothing she could have drawn: said as it is, she did not get one done (观察-18).
   if(P.Drawing&&S.Manifest.Characters.IsValidIndex(P.Girl)){S.FreeTalkNotice=OKMsg(TEXT("ui.photos.drawing_not_made"),{{TEXT("name"),S.Manifest.Characters[P.Girl].Name}});
    S.TellHer.Add(OKMsg(TEXT("ui.scene.game_fact_note"),{{TEXT("fact"),S.FreeTalkNotice}}));RefreshUI();UE_LOG(LogTemp,Display,TEXT("Street photo: actor=%d drew nothing that could be shown"),P.Girl);}
   if(P.LaterId>0)LaterDone(P.LaterId,TEXT("capture_failed"));
   else if(P.Send&&S.Manifest.Characters.IsValidIndex(P.Girl)){auto Item=MakeShared<FJsonObject>();Item->SetStringField(TEXT("what"),TEXT("photo"));Item->SetStringField(TEXT("about"),P.Topic.IsEmpty()?FString(OKT(TEXT("ui.photos.photo_word"))):P.Topic);
    Item->SetStringField(TEXT("when"),TEXT("unspecified"));Item->SetStringField(TEXT("channel"),TEXT("phone"));Item->SetStringField(TEXT("words"),P.Topic.IsEmpty()?FString(OKT(TEXT("ui.photos.photo_word"))):P.Topic);LaterAdd(P.Girl,Item);}
   continue;}
  if(IFileManager::Get().FileSize(*P.Path)>1000&&Now-P.At>.5){S.HerPhotos.RemoveAt(K);
   const FString HerId=OKStreetStableId(S.Manifest.Characters[P.Girl]);
   // Her drawing (sketching ended): the view she drew, hers to keep or give (photos.rs drawing_made).
   if(P.Drawing){if(!OKStreetSketchify(P.Path))UE_LOG(LogTemp,Warning,TEXT("Street photo: could not make %s a sketch"),*P.Path);const FString Place=PlaceHere(S.Male);const auto* Where=OKStreetFindPlace(Place);
    auto Request=OKRulesRequest(TEXT("drawing_made"));OKRulesPutExt(S,Request);Request->SetStringField(TEXT("girl"),HerId);Request->SetStringField(TEXT("girl_name"),S.Manifest.Characters[P.Girl].Name);
    Request->SetNumberField(TEXT("minute"),double(OKStreetMindNow(S)%1440));Request->SetStringField(TEXT("place"),Place);Request->SetStringField(TEXT("place_name"),P.Aims.IsValidIndex(P.AimIndex)?OKMsg(TEXT("ui.photos.place_and_subject"),{{TEXT("place"),Where?FString(Where->Name):FString()},{TEXT("subject"),P.AimNames[P.AimIndex]}}):Where?FString(Where->Name):FString());Request->SetStringField(TEXT("file"),P.Path); // "中央公园的喷水池"
    if(const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request)){auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);
     if(CommitStore(MoveTemp(Candidate))){S.FreeTalkNotice=OKMsg(TEXT("ui.photos.she_finished_drawing"),{{TEXT("name"),S.Manifest.Characters[P.Girl].Name}});S.TellHer.Add(OKMsg(TEXT("ui.scene.game_fact_note"),{{TEXT("fact"),S.FreeTalkNotice}}));RefreshUI();}
     UE_LOG(LogTemp,Display,TEXT("Street photo: actor=%d drew %s (%s)"),P.Girl,*Out->GetStringField(TEXT("item")),*P.Path);}
    continue;}
   // Who is in it: him, the two of them, or neither (the view itself).
   // His, on a photo walk: of her at the stop.
   if(P.ByHim){PhotoFiled(P.Path,TEXT("him"),{HerId},P.Topic,INDEX_NONE,P.Album);continue;}
   TArray<FString> People;if(P.Subject!=TEXT("scene"))People.Add(TEXT("him"));if(P.Subject==TEXT("both"))People.Add(HerId);
   const int32 Filed=PhotoFiled(P.Path,HerId,People,P.Topic,P.Send?P.Girl:INDEX_NONE,FString(),PlaceHere(S.Agents[P.Girl-1].Position));
   // What she said she would send: it went (photo_send), a line from her with it, and closed (R2-04); taken ahead of
   // time (her shop before she leaves it): kept for when it is due.
   if(P.LaterId>0&&!P.Send)LaterDone(P.LaterId,Filed>0?TEXT("shot"):TEXT("capture_failed"),INDEX_NONE,FString(),Filed);
   else if(P.LaterId>0){const TSharedPtr<FJsonObject> Item=LaterDone(P.LaterId,TEXT("sent"));LaterSentNote(P.Girl,P.LaterId,Item);}}
  else if(Now-P.At>5){S.HerPhotos.RemoveAt(K);UE_LOG(LogTemp,Warning,TEXT("Street photo: her picture was not saved (%s)"),*P.Path);if(P.LaterId>0)LaterDone(P.LaterId,TEXT("capture_failed"));}
 }
}

// One sends a photo to the other (photo_send): it goes into her phone thread as a picture with its caption. From her:
// he sees it. From him: she reads its caption as his message and answers it.
bool AOKStreetSocialScene::SendPhoto(const FString& From,int32 Girl,const TSharedPtr<FJsonValue>& Which){
 auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Girl)||Girl<=0)return false;
 const FString HerId=OKStreetStableId(S.Manifest.Characters[Girl]);const bool FromHim=From==TEXT("him");
 auto Request=OKRulesRequest(TEXT("photo_send"));OKRulesPutExt(S,Request);OKStreetPhotoNames(S,Request);
 Request->SetField(TEXT("which"),Which.IsValid()?Which:MakeShared<FJsonValueString>(TEXT("latest")));Request->SetStringField(TEXT("from"),From);Request->SetStringField(TEXT("to"),FromHim?HerId:FString(TEXT("him")));
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);
 if(!Out.IsValid()||!Out->GetBoolField(TEXT("ok"))){UE_LOG(LogTemp,Display,TEXT("Street photo: %s has no photo to send"),*From);return false;}
 auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);if(!CommitStore(MoveTemp(Candidate)))return false;
 const FString Caption=Out->GetStringField(TEXT("caption"));
 HistoryAdd(Girl,TEXT("photo"),FromHim?TEXT("him"):TEXT("her"),FString::Printf(TEXT("%d|%s|%s"),int32(Out->GetNumberField(TEXT("id"))),*Out->GetStringField(TEXT("file")),*Caption),FromHim?FString():PlaceHere(S.Agents.IsValidIndex(Girl-1)?S.Agents[Girl-1].Position:S.Male));
 UE_LOG(LogTemp,Display,TEXT("Street photo: %s sends #%d to %s: %s"),*From,int32(Out->GetNumberField(TEXT("id"))),FromHim?*HerId:TEXT("him"),*Caption);
 if(FromHim){S.PhoneThread=Girl;S.PhoneDraft=OKMsg(TEXT("ui.photos.sent_photo_text"),{{TEXT("caption"),Caption}});PhoneSend();}
 else{S.FreeTalkNotice=OKMsg(TEXT("ui.photos.she_sent_photo"),{{TEXT("name"),S.Manifest.Characters[Girl].Name},{TEXT("caption"),Caption}});RefreshUI();}
 return true;
}

// For her words and the judge: the photos she took lately and how many of the two of them there are.
FString AOKStreetSocialScene::PhotoFacts(int32 Character) const{
 const auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Character)||Character<=0)return FString();
 auto Request=OKRulesRequest(TEXT("photos_facts"));OKRulesPutExt(S,Request);Request->SetStringField(TEXT("girl"),OKStreetStableId(S.Manifest.Characters[Character])); // none on her phone is said too (R2-04)
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);return Out.IsValid()?Out->GetStringField(TEXT("text")):FString();
}

// His album on the phone: newest first, the ones she sent him marked; each can be sent to the girl whose thread is open.
TSharedRef<SWidget> AOKStreetSocialScene::BuildPhotoAlbum(int32 Girl){
 auto& S=*State;TWeakObjectPtr<AOKStreetSocialScene> Weak(this);
 auto Request=OKRulesRequest(TEXT("photos_view"));OKRulesPutExt(S,Request);OKStreetPhotoNames(S,Request);Request->SetStringField(TEXT("owner"),TEXT("him"));
 auto Grid=SNew(SWrapBox).UseAllottedSize(true);int32 Shown=0;
 if(const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request))for(const auto& V:Out->GetArrayField(TEXT("photos"))){const auto O=V->AsObject();if(++Shown>60)break;
  const int32 PhotoId=int32(O->GetNumberField(TEXT("id")));const FString File=O->GetStringField(TEXT("file"));const bool Sent=O->GetBoolField(TEXT("sent"));
  Grid->AddSlot().Padding(4)[SNew(SBorder).BorderImage(OKFinSolid()).BorderBackgroundColor(Sent?FLinearColor(.3f,.22f,.3f):FLinearColor(.22f,.22f,.28f)).Padding(4)[SNew(SVerticalBox)
   +SVerticalBox::Slot().AutoHeight()[SNew(SBox).WidthOverride(240).HeightOverride(135)[SNew(SImage).Image(OKStreetPhotoBrush(File))]]
   +SVerticalBox::Slot().AutoHeight().Padding(0,3)[SNew(SBox).WidthOverride(240)[OKFinText(O->GetStringField(TEXT("caption")),FLinearColor(.85f,.85f,.9f),9,false,true)]]
   +SVerticalBox::Slot().AutoHeight()[OKFinButton(Weak,OKMsg(TEXT("ui.photos.send_to_her"),{{TEXT("name"),S.Manifest.Characters[Girl].Name}}),[Weak,Girl,PhotoId](){if(Weak.IsValid())Weak->SendPhoto(TEXT("him"),Girl,MakeShared<FJsonValueNumber>(PhotoId));},!Sent)]]];}
 if(Shown==0)Grid->AddSlot().Padding(6)[OKFinText(OKT(TEXT("ui.photos.album_empty")),FLinearColor(.7f,.7f,.7f),11)];
 return Grid;
}

// Reading (reading.rs): he reads a book of his for a while (alone: the clock moves on by it), or they read together
// (Girl set: his current book and hers from the things she owns).
void AOKStreetSocialScene::ReadBooks(int32 Girl,int32 Minutes,const FString& OnlyBook){
 auto& S=*State;auto Request=OKRulesRequest(TEXT("reading_read"));OKRulesPutExt(S,Request);Request->SetNumberField(TEXT("minutes"),Minutes);
 TArray<TSharedPtr<FJsonValue>> Readers;
 {auto Him=MakeShared<FJsonObject>();Him->SetStringField(TEXT("who"),TEXT("him"));TArray<TSharedPtr<FJsonValue>> Books;
  if(!OnlyBook.IsEmpty())Books.Add(MakeShared<FJsonValueString>(OnlyBook));else for(const FString& I:S.Store.Inventory)Books.Add(MakeShared<FJsonValueString>(I));
  Him->SetArrayField(TEXT("books"),Books);Readers.Add(MakeShared<FJsonValueObject>(Him));}
 if(S.Manifest.Characters.IsValidIndex(Girl)&&Girl>0){auto Her=MakeShared<FJsonObject>();Her->SetStringField(TEXT("who"),OKStreetStableId(S.Manifest.Characters[Girl]));Readers.Add(MakeShared<FJsonValueObject>(Her));}
 Request->SetArrayField(TEXT("readers"),Readers);
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return;
 auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);if(!CommitStore(MoveTemp(Candidate)))return;
 // Alone, the hour goes by (never past the day's end); together the activity already took its time. Also with the
 // clock stopped (the phone just closed, the menu open): the book moved on an hour and the clock stayed at 07:12 (R6-263).
 if(Girl==INDEX_NONE){const double Hours=S.ClockPaused?S.ClockStartHours:OKStreetClockHours(S.ClockStartHours,FPlatformTime::Seconds()-S.ClockStartWall);const double Add=FMath::Min(Minutes/60.0,FMath::Max(0.0,23.75-Hours));if(Add>0){S.ClockStartHours+=Add;S.NextSunUpdate=0;for(auto& Due:S.Serves)Due.At=FMath::Min(Due.At,SceneTime());}}
 const FString Notice=Out->GetStringField(TEXT("notice"));if(!Notice.IsEmpty())S.FreeTalkNotice=Notice;
 UE_LOG(LogTemp,Display,TEXT("Street reading: %d min, girl=%d: %d readers moved on (%s)"),Minutes,Girl,Out->GetArrayField(TEXT("read")).Num(),*Notice);RefreshUI();
}

FString AOKStreetSocialScene::ReadingFacts(int32 Character) const{
 const auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Character)||Character<=0)return FString();
 auto Request=OKRulesRequest(TEXT("reading_facts"));OKRulesPutExt(S,Request);Request->SetStringField(TEXT("girl"),OKStreetStableId(S.Manifest.Characters[Character]));
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);return Out.IsValid()?Out->GetStringField(TEXT("text")):FString();
}

// He helped her with her own work (help_her_work): how it went is counted by the rules from the crowd and the weather
// (work.rs); she hears the counts and says what she thinks.
void AOKStreetSocialScene::HelpedHerWork(int32 Girl,const FString& Place,int32 Minutes){
 auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Girl)||Girl<=0)return;
 const FString Id=OKStreetStableId(S.Manifest.Characters[Girl]);const TSharedPtr<FJsonObject> Profile=S.MindProfiles.FindRef(Id);
 FString Task;if(Profile.IsValid()){const TSharedPtr<FJsonObject>* Occ=nullptr;if(Profile->TryGetObjectField(TEXT("occupation"),Occ))(*Occ)->TryGetStringField(TEXT("side_task"),Task);}
 const FDateTime Now=StreetNow();const auto* Where=OKStreetFindPlace(Place);
 auto Request=OKRulesRequest(TEXT("help_work_end"));OKRulesPutExt(S,Request);Request->SetStringField(TEXT("girl"),Id);Request->SetStringField(TEXT("task"),Task);
 Request->SetStringField(TEXT("place_name"),Where?FString(Where->Name):Place);Request->SetNumberField(TEXT("minutes"),Minutes);
 Request->SetNumberField(TEXT("crowd"),OKRulesCrowdAt(S,Place,Now.GetHour()+Now.GetMinute()/60.0));Request->SetBoolField(TEXT("raining"),RainingAt(S.Store.CalendarDay,Now.GetHour()*60+Now.GetMinute()));Request->SetNumberField(TEXT("seed"),FMath::Rand());
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return;
 auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);if(!CommitStore(MoveTemp(Candidate)))return;
 const FString Fact=Out->GetStringField(TEXT("fact"));S.TellHer.Add(OKMsg(TEXT("ui.scene.game_fact_note"),{{TEXT("fact"),Fact}}));S.FreeTalkNotice=Fact;RefreshUI();
 MindRemember(Girl,TEXT("activity"),Fact,Where?FString(Where->Name):Place,0.6f);
 UE_LOG(LogTemp,Display,TEXT("Street work: actor=%d helped (%s) %d min: handed %d, stopped %d, total %d"),Girl,*Task,Minutes,int32(Out->GetNumberField(TEXT("handed"))),int32(Out->GetNumberField(TEXT("stopped"))),int32(Out->GetNumberField(TEXT("progress"))));
}

// A stop on a photo walk: they stand a moment and he takes one of her where they are (the place, or the street), filed
// in the walk's album (photos.rs).
void AOKStreetSocialScene::PhotoWalkStop(int32 Girl){
 auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Girl)||FScreenshotRequest::IsScreenshotRequested())return;
 const FString Directory=(S.Manifest.SavePath.IsEmpty()?FPaths::ProjectSavedDir()/TEXT("StreetSocial"):FPaths::GetPath(S.Manifest.SavePath))/TEXT("Photos");IFileManager::Get().MakeDirectory(*Directory,true);
 FOKStreetSceneState::FHerPhoto P;P.Girl=Girl;P.ByHim=true;P.Album=S.PhotoWalkAlbum;P.At=SceneTime();
 const auto* Where=OKStreetFindPlace(PlaceHere(S.Male));P.Topic=Where?FString(Where->Name):FString(OKT(TEXT("ui.etiquette.street_location")));
 P.Path=Directory/(TEXT("Walk-")+FDateTime::UtcNow().ToString(TEXT("%Y%m%d-%H%M%S"))+TEXT("-")+FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".png"));
 // Her face to the camera for it: she turns to him.
 if(S.Agents.IsValidIndex(Girl-1))S.Rotations[Girl]=FRotator(0,(S.Male-S.Agents[Girl-1].Position).Rotation().Yaw-90.f,0);
 S.HerPhotos.Add(P);++S.PhotoWalkStops; // taken next frame from his view of her (TickPhotos)
 S.FreeTalkNotice=OKMsg(TEXT("ui.photos.walk_stop"),{{TEXT("n"),S.PhotoWalkStops}});RefreshUI();
 UE_LOG(LogTemp,Display,TEXT("Street photo walk: stop %d (%s)"),S.PhotoWalkStops,*P.Topic);
}

// An activity's effect while it runs (activities.toml effect). "explosion": Megumin chants for a few seconds, then far
// out in the direction she faces a fireball swells and fades, a hard orange flash lights the field, the camera shakes.
void AOKStreetSocialScene::StartEffect(const FString& Kind,int32 Girl){
 auto& S=*State;if(!S.Agents.IsValidIndex(Girl-1))return;
 S.EffectKind=Kind;S.EffectAt=SceneTime()+4.0;S.EffectGirl=Girl;S.EffectFizzle=false; // the chant first
 const FVector Facing=FRotator(0,S.Rotations[Girl].Yaw+90.f,0).Vector();S.EffectWhere=S.Agents[Girl-1].Position+Facing*3500.f+FVector(0,0,900); // above the roofs between
 // The spell takes all she has (social.rs explosion_cast): satiety to 0, and how full she was decides whether it comes
 // off; her spirits go with it (R3-269).
 if(Kind==TEXT("explosion")){auto Request=OKRulesHeroineRequest(S,TEXT("explosion_cast"),OKStreetStableId(S.Manifest.Characters[Girl]));Request->SetNumberField(TEXT("seed"),FMath::Rand());Request->SetNumberField(TEXT("now"),double(OKStreetMindNow(S)));
  if(const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request)){auto Candidate=S.Store;ApplyRulesEffects(Candidate,*Answer);if(CommitStore(MoveTemp(Candidate)))FlushRulesEffects();
   S.EffectFizzle=!Answer->GetBoolField(TEXT("success"));UE_LOG(LogTemp,Display,TEXT("Street effect: explosion by actor=%d %s (chance %.0f%%)"),Girl,S.EffectFizzle?TEXT("fizzles"):TEXT("comes off"),Answer->GetNumberField(TEXT("chance"))*100.0);}}
 UE_LOG(LogTemp,Display,TEXT("Street effect: %s by actor=%d at %s in 4 s"),*Kind,Girl,*S.EffectWhere.ToCompactString());
}

// After her spell (R3-269): she speaks first, of how it went (a fact for her; the words are hers).
void AOKStreetSocialScene::AfterExplosion(){
 auto& S=*State;const int32 Girl=S.EffectGirl;S.EffectGirl=INDEX_NONE;if(!S.Manifest.Characters.IsValidIndex(Girl)||Girl<=0)return;
 if(S.Target!=INDEX_NONE&&S.Target!=Girl)return;
 if(S.Target==INDEX_NONE){S.SkipGreeting=true;BeginTalk(Girl);S.SkipGreeting=false;}
 if(S.Target!=Girl)return;
 S.SystemNote=true;S.FreeTalkDraft=OKT(S.EffectFizzle?TEXT("ui.photos.explosion_fizzled_prompt"):TEXT("ui.photos.explosion_came_off_prompt"));SendFreeTalk();
 UE_LOG(LogTemp,Display,TEXT("Street effect: actor=%d speaks of her spell (%s)"),Girl,S.EffectFizzle?TEXT("fizzled"):TEXT("came off"));
}

void AOKStreetSocialScene::TickEffect(){
 auto& S=*State;if(S.EffectKind.IsEmpty())return;const double T=SceneTime()-S.EffectAt;if(T<0)return;
 // Fizzled (too hungry, R3-269): no fireball, no flash or shaking ground; a little grey puff over the field, then nothing.
 if(S.EffectKind==TEXT("explosion")&&S.EffectFizzle){
  if(S.EffectActors.IsEmpty()){UMaterialInterface* Tint=LoadObject<UMaterialInterface>(nullptr,TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"));
   auto* Mesh=LoadObject<UStaticMesh>(nullptr,TEXT("/Engine/BasicShapes/Sphere.Sphere"));if(!Mesh){S.EffectKind.Reset();AfterExplosion();return;}
   if(auto* A=GetWorld()->SpawnActor<AStaticMeshActor>(S.EffectWhere-FVector(0,0,600),FRotator::ZeroRotator)){A->SetOwner(this);auto* M=A->GetStaticMeshComponent();M->SetMobility(EComponentMobility::Movable);M->SetStaticMesh(Mesh);M->SetCollisionEnabled(ECollisionEnabled::NoCollision);M->SetCastShadow(false);
    if(Tint){auto* D=UMaterialInstanceDynamic::Create(Tint,A);D->SetVectorParameterValue(TEXT("Color"),FLinearColor(.45f,.43f,.4f));M->SetMaterial(0,D);}S.EffectActors.Add(A);}
   {const FVector Toward=(S.EffectWhere-S.Male).GetSafeNormal2D();S.PhotoViewLoc=S.Male-Toward*450.f+FVector(0,0,260);S.PhotoViewRot=(S.EffectWhere-S.PhotoViewLoc).Rotation();S.PhotoViewUntil=SceneTime()+3.0;}
   UE_LOG(LogTemp,Display,TEXT("Street effect: explosion fizzles"));}
  for(auto& W:S.EffectActors)if(AActor* A=W.Get()){const float R=FMath::Max(.01f,1.5f*FMath::Sqrt(FMath::Clamp(float(T/1.0),0.f,1.f))*FMath::Clamp(float((2.5-T)/1.5),0.f,1.f));A->SetActorScale3D(FVector(R));A->SetActorLocation(S.EffectWhere-FVector(0,0,600)+FVector(0,0,float(T)*80.f));}
  if(T>2.5){for(auto& A:S.EffectActors)DestroyLater(A.Get());S.EffectActors.Reset();S.EffectKind.Reset();AfterExplosion();}
  return;
 }
 if(S.EffectKind==TEXT("explosion")){
  // The fireball: three nested spheres (white core, orange, red smoke), growing for 1.5 s, gone by 4 s.
  if(S.EffectActors.IsEmpty()){UMaterialInterface* Tint=LoadObject<UMaterialInterface>(nullptr,TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"));
   auto* Mesh=LoadObject<UStaticMesh>(nullptr,TEXT("/Engine/BasicShapes/Sphere.Sphere"));if(!Mesh){S.EffectKind.Reset();return;}
   for(const FLinearColor& C:{FLinearColor(1.f,.95f,.7f),FLinearColor(1.f,.45f,.05f),FLinearColor(.35f,.08f,.03f)}){
    auto* A=GetWorld()->SpawnActor<AStaticMeshActor>(S.EffectWhere,FRotator::ZeroRotator);if(!A)continue;A->SetOwner(this);
    auto* M=A->GetStaticMeshComponent();M->SetMobility(EComponentMobility::Movable);M->SetStaticMesh(Mesh);M->SetCollisionEnabled(ECollisionEnabled::NoCollision);M->SetCastShadow(false);
    if(Tint){auto* D=UMaterialInstanceDynamic::Create(Tint,A);D->SetVectorParameterValue(TEXT("Color"),C);M->SetMaterial(0,D);}S.EffectActors.Add(A);}
   auto* L=NewObject<UPointLightComponent>(this);L->SetMobility(EComponentMobility::Movable);L->SetCastShadows(false);L->SetAttenuationRadius(12000.f);L->SetLightColor(FLinearColor(1.f,.55f,.2f));
   L->SetWorldLocation(S.EffectWhere);L->RegisterComponent();AddInstanceComponent(L);S.EffectLight=L;
   if(APlayerController* PC=GetWorld()->GetFirstPlayerController())if(PC->PlayerCameraManager)PC->PlayerCameraManager->StartCameraFade(0.f,.6f,.25f,FLinearColor(1.f,.85f,.6f),false,false); // the flash
   // The camera from behind and above them, looking out at it, for as long as it lasts.
   {const FVector Toward=(S.EffectWhere-S.Male).GetSafeNormal2D();S.PhotoViewLoc=S.Male-Toward*450.f+FVector(0,0,260);S.PhotoViewRot=(S.EffectWhere-S.PhotoViewLoc).Rotation();S.PhotoViewUntil=SceneTime()+4.5;}
   UE_LOG(LogTemp,Display,TEXT("Street effect: explosion goes off"));}
  const float Grow=FMath::Clamp(float(T/1.5),0.f,1.f),Fade=FMath::Clamp(float((4.0-T)/2.5),0.f,1.f);
  for(int32 K=0;K<S.EffectActors.Num();++K)if(AActor* A=S.EffectActors[K].Get()){const float R=(6.f+K*3.f)*FMath::Sqrt(Grow)*(K==2?1.f+.4f*float(T/4.0):Fade);A->SetActorScale3D(FVector(FMath::Max(R,.01f)));A->SetActorLocation(S.EffectWhere+FVector(0,0,K==2?float(T)*120.f:0.f));}
  if(UPointLightComponent* L=S.EffectLight.Get())L->SetIntensity(5.0e7f*Fade*Fade);
  // The ground shakes under them for the first second.
  if(T<1.0)S.PhotoViewRot+=FRotator(FMath::FRandRange(-.6f,.6f),FMath::FRandRange(-.6f,.6f),0); // the camera looking out at it shakes
  if(T>4.0){for(auto& A:S.EffectActors)DestroyLater(A.Get());S.EffectActors.Reset();if(UPointLightComponent* L=S.EffectLight.Get())L->DestroyComponent();S.EffectLight.Reset();S.EffectKind.Reset();AfterExplosion();}
 }
}

// On a walk together in the rain (an outing or a stroll): the rules say whether they walk under an umbrella and whose
// (weather.rs walk_style; asked when the walk starts); she hears it as a fact. Shown as an umbrella over him, over the two
// of them when they share it. Gone when the walk is over or the rain stops.
void AOKStreetSocialScene::TickUmbrella(){
 auto& S=*State;const int32 Girl=S.OutingGirl!=INDEX_NONE?S.OutingGirl:S.Companion;
 const int64 Now=OKStreetMindNow(S);const bool Walking=Girl!=INDEX_NONE&&S.Agents.IsValidIndex(Girl-1)&&PlaceHere(S.Male).IsEmpty();
 const bool Raining=Walking&&RainingAt(S.Store.CalendarDay,int32(Now%1440));
 // Asked once per walk (the rain, the hour); the umbrella goes when the walk ends or the rain stops.
 if(!Walking){if(AActor* U=S.Umbrella.Get())U->Destroy();S.Umbrella.Reset();S.WalkStyle.Reset();S.WalkFact.Reset();return;}
 if(!Raining){if(AActor* U=S.Umbrella.Get())U->Destroy();S.Umbrella.Reset();}
 if(S.WalkStyle.IsEmpty()){
  auto Request=OKRulesRequest(TEXT("walk_style"));Request->SetBoolField(TEXT("raining"),Raining);Request->SetNumberField(TEXT("minute"),double(Now%1440));
  TArray<TSharedPtr<FJsonValue>> His;for(const FString& I:S.Store.Inventory)His.Add(MakeShared<FJsonValueString>(I));Request->SetArrayField(TEXT("his_items"),His);
  Request->SetStringField(TEXT("stage"),OKStreetViewRelation(S.Store,OKStreetStableId(S.Manifest.Characters[Girl]),S.Manifest.TalkBudget).Stage);
  // Her umbrella: her things (ext) or the folding one she brought today (items.rs she_has_umbrella).
  Request->SetStringField(TEXT("girl"),OKStreetStableId(S.Manifest.Characters[Girl]));Request->SetNumberField(TEXT("day"),S.Store.CalendarDay);OKRulesPutExt(S,Request);
  {int32 Company=0;for(const int32 G:S.Party)if(G!=Girl)++Company;Request->SetNumberField(TEXT("company"),Company);} // the others walking with them
  const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return;
  S.WalkStyle=Out->GetStringField(TEXT("style"));const FString Fact=Out->GetStringField(TEXT("fact"));if(!Fact.IsEmpty())S.WalkFact=OKMsg(TEXT("ui.scene.game_fact_note"),{{TEXT("fact"),Fact}}); // a note of the game, not his words; about the way, so only while on it (TickOrderNotice)
  UE_LOG(LogTemp,Display,TEXT("Street rain walk: actor=%d %s"),Girl,*S.WalkStyle);
  if(Raining&&S.WalkStyle!=TEXT("none")){
   // A dark canopy (a flattened sphere) on a thin shaft.
   auto* Mesh=LoadObject<UStaticMesh>(nullptr,TEXT("/Engine/BasicShapes/Sphere.Sphere"));UMaterialInterface* Tint=LoadObject<UMaterialInterface>(nullptr,TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"));
   if(Mesh)if(auto* A=GetWorld()->SpawnActor<AStaticMeshActor>(S.Male,FRotator::ZeroRotator)){A->SetOwner(this);auto* M=A->GetStaticMeshComponent();M->SetMobility(EComponentMobility::Movable);M->SetStaticMesh(Mesh);M->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    if(Tint){auto* D=UMaterialInstanceDynamic::Create(Tint,A);D->SetVectorParameterValue(TEXT("Color"),FLinearColor(.05f,.08f,.2f));M->SetMaterial(0,D);}
    A->SetActorScale3D(S.WalkStyle==TEXT("umbrella_shared")?FVector(1.6f,1.6f,.35f):FVector(1.1f,1.1f,.3f));S.Umbrella=A;}}
 }
 if(AActor* U=S.Umbrella.Get()){const FVector Over=S.WalkStyle==TEXT("umbrella_shared")?(S.Male+S.Agents[Girl-1].Position)*.5f:S.Male;U->SetActorLocation(Over+FVector(0,0,180));}
}

// Her own business at the student affairs office (errand.rs her_errand): what it does to her money and her loan is the
// rules'; she hears how it went as a fact and says the rest in her own words.
void AOKStreetSocialScene::HerErrand(int32 Character,const FString& Kind){
 auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Character)||Character<=0)return;
 const FString Id=OKStreetStableId(S.Manifest.Characters[Character]);auto Request=OKRulesHeroineRequest(S,TEXT("her_errand"),Id);OKRulesPutExt(S,Request);
 Request->SetStringField(TEXT("kind"),Kind);Request->SetStringField(TEXT("place"),PlaceHere(S.Male));
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return;
 const FString Fact=Out->GetStringField(TEXT("fact"));
 if(Out->GetBoolField(TEXT("ok"))){auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);ApplyRulesEffects(Candidate,*Out);if(!CommitStore(MoveTemp(Candidate)))return;FlushRulesEffects();}
 if(!Fact.IsEmpty()){S.TellHer.Add(OKMsg(TEXT("ui.scene.game_fact_note"),{{TEXT("fact"),Fact}}));S.FreeTalkNotice=Fact;}
 UE_LOG(LogTemp,Display,TEXT("Street errand: actor=%d %s ok=%d (%s)"),Character,*Kind,int32(Out->GetBoolField(TEXT("ok"))),*Fact);RefreshUI();
}
