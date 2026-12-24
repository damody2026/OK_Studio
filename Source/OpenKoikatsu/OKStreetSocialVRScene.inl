// The street seen through a headset (OKVR, Docs/VR_SUPPORT_PLAN.md): he is the person. Their head is his eyes, the sticks turn
// and move him, a board in the world has the street's panels. The rules of it are in OKStreetSocialVR.h (tested without a map);
// here they meet the hands, the ground and the scene. Without -OKVR nothing here runs: TickVR returns at once.
// Touching her (TouchRay, the mouse's) is not given to the hands.
struct FOKStreetVRRun{
 OKStreetVR::FSettings Settings;OKStreetVR::FTurn Turn;OKStreetVR::FTeleport Teleport;OKStreetVR::ELanding Landing=OKStreetVR::ELanding::None;
 // Floor, Yaw: where the middle of their room lies in the street and how it is turned (OKVR::StandAt). Not where he stands:
 // someone a metre off the middle of the room is a metre off it in the street too. Last: where he stood when it was laid.
 FVector Floor=FVector::ZeroVector,Last=FVector::ZeroVector,Spot=FVector::ZeroVector,AimedAt=FVector(FLT_MAX);float Yaw=0,Edge=0;
 TArray<FVector> Arc;TWeakObjectPtr<AOKVRPanel> Panel;TWeakPtr<SWidget> Overlay,Talk;TArray<TWeakObjectPtr<UPrimitiveComponent>> Unseen;
 float Reach=150.f;double RoomAt=0; // how far off the board hangs, and when that was looked at last
 bool Began=false,Told=false;
};
static FOKStreetVRRun& OKStreetVRRun(){static FOKStreetVRRun Run;return Run;}
// The scene's camera is his eyes: no following shot, no framing, nobody hidden for standing near the lens.
static bool OKStreetVRView(){return OKVR::Active()&&OKStreetVRRun().Began;}

void AOKStreetSocialScene::EndVR(){
 auto& V=OKStreetVRRun();OKStreetVRKeys()=FOKStreetVRKeys();if(!V.Began)return;
 if(auto* PC=GetWorld()?GetWorld()->GetFirstPlayerController():nullptr)PC->HiddenPrimitiveComponents.RemoveAll([&V](const TWeakObjectPtr<UPrimitiveComponent>& P){return V.Unseen.Contains(P);});
 if(V.Panel.IsValid())V.Panel->Destroy();
 // The panels go back to the window they were taken from.
 if(GEngine&&GEngine->GameViewport){if(auto O=V.Overlay.Pin())GEngine->GameViewport->AddViewportWidgetContent(O.ToSharedRef(),10);if(auto T=V.Talk.Pin())GEngine->GameViewport->AddViewportWidgetContent(T.ToSharedRef(),9);}
 OKVR::Vignette(0);OKVR::Fade(0,0);OKVR::FollowCamera();V=FOKStreetVRRun();
}

// One board with everything the window had, until the talk, the phone and the shops have their own.
void AOKStreetSocialScene::VRPanels(){
 auto& S=*State;auto& V=OKStreetVRRun();const TSharedPtr<SWidget> Talk=Galgame?Galgame->ViewHost:nullptr;
 if(!S.Overlay.IsValid()||!GEngine||!GEngine->GameViewport)return;
 const float Wide=190.f*V.Settings.PanelScale;
 if(V.Panel.IsValid()&&V.Overlay.Pin()==S.Overlay&&V.Talk.Pin()==Talk){ // (else: the shell is made anew on a language change)
  // A wall or a counter in front of the board hid it: nearer then, and as much smaller, so that it looks the same.
  const double Now=FPlatformTime::Seconds();if(Now<V.RoomAt+.5)return;V.RoomAt=Now;
  const FVector Eye=OKVR::Head().GetLocation(),Ahead=(V.Panel->GetActorLocation()-Eye).GetSafeNormal(),Side=FVector::CrossProduct(FVector::UpVector,Ahead).GetSafeNormal();
  FCollisionQueryParams Q(SCENE_QUERY_STAT(StreetVRBoard),false,this);Q.AddIgnoredActor(V.Panel.Get());float Room=150.f;
  for(const float Along:{-.45f,0.f,.45f}){const FVector To=Eye+Ahead*150.f+Side*(Along*Wide);FHitResult Hit;
   if(GetWorld()->LineTraceSingleByChannel(Hit,Eye,To,ECC_Visibility,Q))Room=FMath::Min(Room,float((Hit.ImpactPoint-Eye)|Ahead)-8.f);}
  Room=FMath::Clamp(Room,45.f,150.f);
  if(Room<V.Reach-3.f||Room>V.Reach+15.f){V.Reach=Room;V.Panel->SetActorScale3D(FVector(Wide/1920.f*Room/150.f));V.Panel->PlaceInFront(Room,12.f*Room/150.f);}
  return;
 }
 if(V.Panel.IsValid())V.Panel->Destroy();
 GEngine->GameViewport->RemoveViewportWidgetContent(S.Overlay.ToSharedRef());if(Talk)GEngine->GameViewport->RemoveViewportWidgetContent(Talk.ToSharedRef());
 TSharedRef<SOverlay> All=SNew(SOverlay);if(Talk)All->AddSlot()[Talk.ToSharedRef()];All->AddSlot()[S.Overlay.ToSharedRef()];
 V.Panel=AOKVRPanel::Open(GetWorld(),All,FIntPoint(1920,1080),Wide);V.Reach=150.f;V.Overlay=S.Overlay;V.Talk=Talk;
 if(V.Panel.IsValid()){V.Panel->PlaceInFront(150.f,12.f);V.Panel->FollowBeyond(50.f);}
 UE_LOG(LogTemp,Display,TEXT("Street VR: panels on a board (%d, talk %d)"),V.Panel.IsValid(),Talk.IsValid());
}

// bInput: he may be moved and worked by the player now (GameInput). Before the walking of the same tick.
// True while something other than his own legs in the room moved him this frame.
void AOKStreetSocialScene::TickVR(float Dt,bool bInput){
 auto& S=*State;auto& V=OKStreetVRRun();auto& Keys=OKStreetVRKeys();
 if(!OKVR::Active()){EndVR();return;}
 using namespace OKStreetVR;const auto Main=V.Settings.LeftHanded?OKVR::EHand::Left:OKVR::EHand::Right,Off=V.Settings.LeftHanded?OKVR::EHand::Right:OKVR::EHand::Left;
 if(!V.Began){V.Began=true;V.Settings=ReadSettings(*OKStreetPlayerSection(OKStreetReadPlayerFile(PlayerSettingsPath()),TEXT("vr")));
  V.Floor=V.Last=S.Male;V.Yaw=float(S.Rotations[0].Yaw+90);OKVR::StandAt(V.Floor,V.Yaw);
  UE_LOG(LogTemp,Display,TEXT("Street VR: standing at %s, %s"),*S.Male.ToCompactString(),V.Settings.Teleport?TEXT("teleport"):TEXT("walking by the stick"));}
 VRPanels();
 // What the scene did with him since (the autopilot, a lift, a warp): the room comes along. A long way at once is in the dark.
 const FVector Carried=S.Male-V.Last;const bool Far=Carried.Size()>150.f;V.Floor+=Carried;
 if(Far){OKVR::Fade(1,0);OKVR::Fade(0,.3f);}
 bool Moved=!Carried.IsNearlyZero(.1f);
 const bool Free=bInput&&S.Target==INDEX_NONE&&S.Pair.Partner==INDEX_NONE&&S.SleepPhase==0&&(S.OutingGirl==INDEX_NONE||S.FollowMode!=1);
 // Turning, about the head: the room is laid so that the eyes stay where they were.
 if(const float Degrees=V.Turn.Step(float(OKVR::Stick(Main).X),Dt,V.Settings);Degrees!=0){const FVector Was=OKVR::Head().GetLocation();V.Yaw+=Degrees;OKVR::StandAt(V.Floor,V.Yaw);
  const FVector Gone=Was-OKVR::Head().GetLocation();V.Floor+=FVector(Gone.X,Gone.Y,0);if(V.Settings.SnapDegrees<=0)Moved=true;}
 V.Floor.Z=S.Male.Z;OKVR::StandAt(V.Floor,V.Yaw);
 // His body under their head: steps taken in the room are steps in the street. A wall stops him, not them.
 if(Free){const FVector Head=OKVR::Head().GetLocation();const FVector To(Head.X-S.Male.X,Head.Y-S.Male.Y,0);if(const float Way=float(To.Size());Way>4.f){S.Male=StreetStep(S.Male,To/Way,FMath::Min(Way,20.f));}}
 V.Last=S.Male;
 FTransform Hand;const bool Seen=OKVR::Hand(Main,Hand);
 if(V.Settings.Teleport){
  const float Push=float(OKVR::Stick(Main).Y);
  if(V.Teleport.Phase==FTeleport::EPhase::Aiming&&Seen){FCollisionQueryParams Q(SCENE_QUERY_STAT(StreetVRAim),false,this);
   const FArcHit Hit=TraceArc(Hand.GetLocation(),Hand.GetUnitAxis(EAxis::X),V.Arc,[&](const FVector& A,const FVector& B){FHitResult H;FArcHit R;if(GetWorld()->LineTraceSingleByChannel(H,A,B,ECC_WorldStatic,Q)){R.Hit=true;R.Point=H.ImpactPoint;R.Normal=H.ImpactNormal;}return R;});
   // Up to thirty steps of his are tried for one landing: again only when the hand points somewhere else.
   if(!Hit.Hit)V.Landing=ELanding::None;
   else if(FVector::DistSquared(Hit.Point,V.AimedAt)>25.f){V.AimedAt=Hit.Point;V.Landing=CheckLanding(S.Male,Hit,V.Spot,[this](const FVector& P,const FVector& D,float L){return StreetStep(P,D,L);});}
   // The line everything in VR has, ending where he would stand and not where the hand's line met the ground.
   const bool Good=V.Landing==ELanding::Ok;TArray<FVector> Line=V.Arc;if(Good&&Line.Num())Line.Last()=V.Spot;
   OKVR::DrawRay(Main,Line,Good?FLinearColor(.2f,.9f,1):FLinearColor(1,.25f,.2f),Good);
  }else if(V.Teleport.Phase!=FTeleport::EPhase::Aiming)V.AimedAt=FVector(FLT_MAX);
  const bool Was=V.Teleport.Busy();
  if(V.Teleport.Step(Push,Free&&Seen,V.Landing,V.Spot,Dt)){
   // His feet to the spot, and the room so that their head is over them.
   const FVector Head=OKVR::Head().GetLocation();V.Floor+=FVector(V.Teleport.To.X-Head.X,V.Teleport.To.Y-Head.Y,V.Teleport.To.Z-S.Male.Z);S.Male=V.Last=V.Teleport.To;OKVR::StandAt(V.Floor,V.Yaw);
   if(S.NavGirl!=INDEX_NONE||S.NavPointActive||S.OutingGirl!=INDEX_NONE){S.ManualMoveAt=SceneTime();S.ManualReplan=true;}
   UE_LOG(LogTemp,Display,TEXT("Street VR: teleported to %s"),*S.Male.ToCompactString());
  }
  if(Was||V.Teleport.Busy())OKVR::Fade(V.Teleport.Dark(),0);
 }else if(Free){
  FTransform Way=OKVR::Head();if(V.Settings.HandSteers)OKVR::Hand(Off,Way);
  const FVector D=WalkDirection(OKVR::Stick(Off),Way.GetRotation());
  if(const float Share=float(D.Size());Share>0){const float Pace=OKVR::Down(Off,OKVR::EButton::Stick)?OKStreetMaleRunSpeed:OKStreetMaleWalkSpeed;
   const FVector Next=StreetStep(S.Male,D/Share,Share*Pace*OKStreetMoveScale()*FMath::Min(Dt,.05f));V.Floor+=Next-S.Male;S.Male=V.Last=Next;OKVR::StandAt(V.Floor,V.Yaw);Moved=true;
   if(S.NavGirl!=INDEX_NONE||S.NavPointActive||S.OutingGirl!=INDEX_NONE){S.ManualMoveAt=SceneTime();S.ManualReplan=true;}}
 }
 V.Edge=VignetteStep(V.Edge,Moved,Dt,V.Settings);OKVR::Vignette(V.Edge);
 // Where he looks is the way the street reads: who he may talk to, which way a walk with her goes.
 S.Yaw=float(OKVR::Head().Rotator().Yaw);S.Pitch=0;if(Free)S.Rotations[0]=FRotator(0,S.Yaw-90,0);
 // The hands' buttons as the street's keys, for this tick.
 FVector2D Pixel;float Away=0;const bool Points=Seen&&V.Panel.IsValid()&&V.Panel->Hit(Hand.GetLocation(),Hand.GetUnitAxis(EAxis::X),Pixel,Away);
 Keys=FOKStreetVRKeys();const auto Take=[&](OKVR::EHand H,OKVR::EButton B,EButton As){const FKey K=KeyOf(As,Points);if(!K.IsValid())return;if(OKVR::Down(H,B))Keys.Down.Add(K);if(OKVR::Pressed(H,B))Keys.Pressed.Add(K);};
 using B=OKVR::EButton;Take(Main,B::Trigger,EButton::MainTrigger);Take(Off,B::Trigger,EButton::OffTrigger);Take(OKVR::EHand::Right,B::A,EButton::A);Take(OKVR::EHand::Right,B::B,EButton::B);Take(OKVR::EHand::Left,B::B,EButton::Y);
 // He is not drawn for his own eyes. (His parts are made as he loads and when he changes: asked each tick, added once.)
 if(auto* PC=GetWorld()->GetFirstPlayerController()){TArray<UPrimitiveComponent*> His;OKGetCrowdRuntimeCharacterComponents(this,0,His);for(auto* P:His)if(P&&!V.Unseen.Contains(P)){V.Unseen.Add(P);PC->HiddenPrimitiveComponents.AddUnique(P);}}
}

// In place of the following shot (Tick): what reads the scene's camera (mirrors, sound, who stands in view) has his eyes.
void AOKStreetSocialScene::VRCamera(){
 auto& S=*State;const FTransform Head=OKVR::Head();FRotator Look=Head.Rotator();Look.Roll=0;
 S.Camera->SetActorLocationAndRotation(Head.GetLocation(),Look);OKUpdateCrowdRuntimeDisplayLighting(this,-OKVR::LightForward(Look.Vector()));
}

// The mark over the head of the one he would talk to: over her head in the street, not on the board. False: no VR, the overlay's.
bool AOKStreetSocialScene::VRTalkMarker(const FVector& Head){
 if(!OKStreetVRView())return false;
 if(auto* Lines=GetWorld()->GetLineBatcher(UWorld::ELineBatcherType::World)){
  const FVector Tip=Head+FVector(0,0,26);const FVector Side=FVector::CrossProduct(FVector::UpVector,OKVR::Head().GetLocation()-Tip).GetSafeNormal()*5;const FVector A=Tip+Side+FVector(0,0,8),B=Tip-Side+FVector(0,0,8);
  const FLinearColor C(1,.85f,.3f);const float Life=FMath::Max(GetWorld()->GetDeltaSeconds(),.01f)*1.5f;Lines->DrawLine(Tip,A,C,SDPG_World,.8f,Life);Lines->DrawLine(A,B,C,SDPG_World,.8f,Life);Lines->DrawLine(B,Tip,C,SDPG_World,.8f,Life);}
 return true;
}
