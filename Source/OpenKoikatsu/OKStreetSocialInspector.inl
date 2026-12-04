// Included by OKStreetSocialScene.cpp: plan §16 P12 full Inspector. `ok.Street.Inspect` writes the whole simulated
// state (calendar, wallet, finance, company, every heroine's axes, needs, plan and money) to
// Saved/StreetSocial/inspect.json and logs a short summary; `ok.Street.Inspect <name>` logs one heroine in detail.

FString AOKStreetSocialScene::InspectJson(const FString& Only){
 auto& S=*State;auto Root=MakeShared<FJsonObject>();FString Error;
 const int64 Now=OKStreetMindNow(S);
 Root->SetStringField(TEXT("calendar"),OKStreetCalendarLabel(S.Store.CalendarDay,double(Now%1440)/60.0));
 Root->SetNumberField(TEXT("day"),S.Store.CalendarDay);
 Root->SetNumberField(TEXT("cash"),double(S.Store.PlayerCash));Root->SetNumberField(TEXT("bank"),double(S.Store.PlayerBank));
 Root->SetStringField(TEXT("drama_mode"),FString::Chr(S.DramaMode));Root->SetNumberField(TEXT("look"),PlayerLook());
 if(S.Mind){FString Status;if(S.Mind->Query(TEXT("{\"kind\":\"status\"}"),Status,Error)){TSharedPtr<FJsonObject> O;if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Status),O)&&O)Root->SetObjectField(TEXT("mind"),O);}
  if(const auto F=Fin(TEXT("summary"),nullptr,Error))Root->SetObjectField(TEXT("finance"),F);}
 {auto C=MakeShared<FJsonObject>();const auto& Co=S.Store.Company;C->SetStringField(TEXT("name"),Co.Name);C->SetNumberField(TEXT("founded"),Co.Founded);C->SetNumberField(TEXT("staff"),Co.Staff.Num());C->SetNumberField(TEXT("last_profit"),double(Co.LastProfit));Root->SetObjectField(TEXT("company"),C);}
 {auto Ac=MakeShared<FJsonObject>();Ac->SetObjectField(TEXT("player"),OKStreetAcademicJson(S.Store.PlayerAcademic));auto Hs=MakeShared<FJsonObject>();for(const auto& P:S.Store.Academics)Hs->SetObjectField(P.Key,OKStreetAcademicJson(P.Value));Ac->SetObjectField(TEXT("heroines"),Hs);
  EOKStreetTermPhase Phase;const FOKStreetTerm Term=OKRulesTermAt(S,StreetNow(),Phase);Ac->SetStringField(TEXT("term"),Term.Key);Ac->SetNumberField(TEXT("phase"),int32(Phase));Root->SetObjectField(TEXT("academics"),Ac);}
 TArray<TSharedPtr<FJsonValue>> Entrusts;for(const auto& E:S.Store.Entrusts){auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("heroine"),E.Heroine);O->SetStringField(TEXT("kind"),E.Kind);O->SetNumberField(TEXT("principal"),double(E.Principal));O->SetStringField(TEXT("status"),E.Status);O->SetNumberField(TEXT("due"),E.Due);O->SetBoolField(TEXT("overdue"),E.Overdue);Entrusts.Add(MakeShared<FJsonValueObject>(O));}
 Root->SetArrayField(TEXT("entrusts"),Entrusts);
 TArray<TSharedPtr<FJsonValue>> Heroines;
 for(int32 I=1;I<S.Manifest.Characters.Num();++I){
  if(!Only.IsEmpty()&&!S.Manifest.Characters[I].Name.Contains(Only))continue;
  const FString Id=OKStreetStableId(S.Manifest.Characters[I]);FOKStreetRelation R=OKStreetViewRelation(S.Store,Id,S.Manifest.TalkBudget);
  auto H=MakeShared<FJsonObject>();H->SetStringField(TEXT("name"),S.Manifest.Characters[I].Name);H->SetStringField(TEXT("id"),Id);H->SetStringField(TEXT("stage"),R.Stage);
  auto Axes=MakeShared<FJsonObject>();for(const auto& A:OKStreetAxisFields(R))Axes->SetNumberField(A.Key,*A.Value);H->SetObjectField(TEXT("axes"),Axes);
  H->SetNumberField(TEXT("admiration_stage"),OKRulesAdmirationStage(S,R));H->SetNumberField(TEXT("cash"),double(R.Cash));H->SetNumberField(TEXT("treat_balance"),R.TreatBalance);
  bool Secret=false;H->SetNumberField(TEXT("money_stress"),MoneyStressOf(R,ProfileOf(I),Secret));
  auto Needs=MakeShared<FJsonObject>();Needs->SetNumberField(TEXT("satiety"),R.Satiety);Needs->SetNumberField(TEXT("energy"),R.Energy);Needs->SetNumberField(TEXT("fun"),R.Fun);Needs->SetNumberField(TEXT("social"),R.Social);Needs->SetNumberField(TEXT("hygiene"),R.Hygiene);H->SetObjectField(TEXT("needs"),Needs);
  H->SetStringField(TEXT("emotion"),R.Emotion);H->SetNumberField(TEXT("mood"),BiasOf(I).Mood);
  TArray<TSharedPtr<FJsonValue>> Flags;for(const FString& F:R.Flags)Flags.Add(MakeShared<FJsonValueString>(F));H->SetArrayField(TEXT("flags"),Flags);
  if(const auto* B=BlockNow(I,int32(Now%1440)))H->SetStringField(TEXT("now"),OKMsg(TEXT("ui.inspector.inspector_label"), {{TEXT("kind"), *B->Kind}, {TEXT("place"), *B->Place}, {TEXT("source"), *B->Source}}));
  H->SetStringField(TEXT("plan"),PlanText(I));H->SetStringField(TEXT("heard"),HeardText(I));H->SetStringField(TEXT("today"),TodayText(I));
  if(S.Agents.IsValidIndex(I-1))H->SetNumberField(TEXT("distance_m"),FVector::Dist2D(S.Agents[I-1].Position,S.Male)/100.0);
  Heroines.Add(MakeShared<FJsonValueObject>(H));
 }
 Root->SetArrayField(TEXT("heroines"),Heroines);
 FString Text;FJsonSerializer::Serialize(Root,TJsonWriterFactory<>::Create(&Text));return Text;
}

static void OKStreetInspectCommand(const TArray<FString>& Args,UWorld* World){
 if(!World)return;
 for(TActorIterator<AOKStreetSocialScene> It(World);It;++It){
  const FString Text=It->InspectJson(Args.Num()?Args[0]:FString());
  const FString Path=FPaths::ProjectSavedDir()/TEXT("StreetSocial/inspect.json");
  FFileHelper::SaveStringToFile(Text,*Path,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
  UE_LOG(LogTemp,Display,TEXT("Street inspect written to %s (%d chars)"),*Path,Text.Len());
  if(Args.Num())UE_LOG(LogTemp,Display,TEXT("%s"),*Text.Left(4000));
  return;
 }
 UE_LOG(LogTemp,Warning,TEXT("ok.Street.Inspect: no StreetSocial scene in this world"));
}
FString AOKStreetSocialScene::TestCommand(const TArray<FString>& Args){
 if(!State)return TEXT("no state");auto& S=*State;const FString What=Args.Num()?Args[0].ToLower():FString();
 // nudgejudge <girl> <line...>: the R2 #31 judge on a line of ours, verdict logged only ("Street nudge judge: … (dry run)"),
 // so lines close to a goodbye but not one can be put to the real model and prompt.
 // spotwater [place]: every heroine's spot for every daytime activity in every place with a toilet or a shower (or the
 // one named), each one 150 cm or more from them (攻略 R2 #17/#20); "Street spotwater:" lines name the ones that are not.
 // With ok.street.SpotByWater 0 it measures the old choice: 胡桃 (5) at the cafeteria for leisure is one of them.
 if(What==TEXT("spotwater")){
  const FString Only=Args.Num()>1?Args[1]:FString();int32 Spots=0,Wet=0,Places=0;
  for(const FOKStreetPlace& P:OKStreetPlaces()){if(!Only.IsEmpty()&&Only!=P.Id)continue;
   const TArray<FVector>& Water=OKStreetWaterSpots(S,P);if(Water.IsEmpty())continue;++Places;
   for(const TCHAR* Kind:{TEXT("leisure"),TEXT("meal"),TEXT("social"),TEXT("study"),TEXT("work"),TEXT("errand"),TEXT("rest"),TEXT("encounter"),TEXT("promise")})
    for(int32 I=1;I<S.Manifest.Characters.Num()&&I<=S.Agents.Num();++I){float Yaw=0;const FVector At=SpotFor(I,P.Id,Kind,Yaw);++Spots;
     const float Dist=OKStreetWaterDistance(Water,At);if(Dist>=OKStreetWaterClearCm)continue;++Wet;
     UE_LOG(LogTemp,Display,TEXT("Street spotwater: actor %d %s %s at %s, %.0f cm from a toilet or shower"),I,P.Id,Kind,*At.ToCompactString(),Dist);}}
  return FString::Printf(TEXT("spotwater: %d of %d spots by a toilet or shower (%d places with them, SpotByWater=%d)"),Wet,Spots,Places,CVarOKStreetSpotByWater.GetValueOnGameThread());}
 // dormspots [place]: the dorms, 攻略 R2 #37/#48/#50. Two layers, each with its denominator:
 //  given: SpotFor for every heroine and every kind, the anchors it gives in a dorm room (a girls' room upstairs in the
 //   girls' dorm, a boys' room upstairs in the boys' dorm; seats and beds apart), and how many are not in her own room
 //   (guard 3: a boys' room is never hers). Every pick is also listed by her stable id ("pick id=…"), so two rosters in
 //   another order can be compared (the reorder test: none may change).
 //  candidates: every anchor in a dorm room put to SpotFor's candidate filter (OKStreetDormAnchorAllowed) for every
 //   heroine: how many it lets through, of those seats in her own room, and how many in another's room.
 // ok.street.DormOwnRoom 0 / BoysDormRooms 0 / SpotByIdentity 0 are the reverse tests.
 if(What==TEXT("dormspots")){
  const FString Where=Args.Num()>1?Args[1]:FString(TEXT("girls_dorm"));
  const FOKStreetPlace* Dorm=OKStreetFindPlace(Where);if(!Dorm)return TEXT("dormspots: no such place");
  TArray<FOKStreetDormGiven> Given;GOKStreetDormRecord=&Given;int32 Asked=0;
  for(const TCHAR* Kind:{TEXT("leisure"),TEXT("social"),TEXT("study"),TEXT("rest"),TEXT("encounter"),TEXT("promise"),TEXT("meal"),TEXT("work"),TEXT("errand"),TEXT("sleep")})
   for(int32 I=1;I<S.Manifest.Characters.Num()&&I<=S.Agents.Num();++I){float Yaw=0;const int32 Before=Given.Num();const FVector At=SpotFor(I,Dorm->Id,Kind,Yaw);++Asked;
    // The anchor she was given and her place in the row (what the choice is; "at" is after the step round furniture,
    // a search with a time budget and caches by slot, not part of the choice).
    UE_LOG(LogTemp,Display,TEXT("Street dormspots pick: id=%s kind=%s anchor=%s rank=%d at=%.0f,%.0f,%.0f"),*OKStreetStableId(S.Manifest.Characters[I]),Kind,
     Given.Num()>Before?*Given.Last().Anchor:TEXT("-"),OKStreetCastRank(S,I),At.X,At.Y,At.Z);}
  GOKStreetDormRecord=nullptr;
  // Given in a dorm room apart from any other room (the 1F lounges): only the first are guard 3's.
  int32 GivenSeats=0,GivenBeds=0,GivenOther=0,GivenElsewhere=0;
  for(const auto& G:Given){const FOKStreetModelAnchor* A=Dorm->Anchors.FindByPredicate([&](const FOKStreetModelAnchor& X){return X.Name==G.Anchor;});
   if(!A||!OKStreetInDormRoom(*Dorm,*A)){if(!G.Room.IsEmpty()){++GivenElsewhere;UE_LOG(LogTemp,Display,TEXT("Street dormspots: given actor=%d %s in %s (not a dorm room)"),G.Actor,*G.Anchor,*G.Room);}continue;}
   (G.Anchor.StartsWith(TEXT("bed"))?GivenBeds:GivenSeats)++;
   // His bed (the boys' dorm has one, in his room): a night there with him is the sleep-over, by design; listed apart.
   if(OKStreetInBoysRoom(*Dorm,*A)&&G.Anchor.StartsWith(TEXT("bed"))){UE_LOG(LogTemp,Display,TEXT("Street dormspots: given actor=%d %s in %s (his bed: the sleep-over)"),G.Actor,*G.Anchor,*G.Room);continue;}
   if(G.Room!=G.Mine){++GivenOther;UE_LOG(LogTemp,Warning,TEXT("Street dormspots: given actor=%d %s in %s, her room %s"),G.Actor,*G.Anchor,*G.Room,G.Mine.IsEmpty()?TEXT("-"):*G.Mine);}}
  int32 InRooms=0,Checked=0,Let=0,LetSeatsMine=0,LetOther=0;
  for(const auto& A:Dorm->Anchors)if(OKStreetInDormRoom(*Dorm,A))++InRooms;
  if(InRooms>0)for(int32 I=1;I<S.Manifest.Characters.Num()&&I<=S.Agents.Num();++I){
   const FString Mine=OKStreetIsGirlsDorm(*Dorm)?OKStreetDormRoomOf(S,*Dorm,I):FString();int32 Her=0;
   for(const auto& A:Dorm->Anchors){if(!OKStreetInDormRoom(*Dorm,A))continue;++Checked;if(!OKStreetDormAnchorAllowed(*Dorm,A,Mine))continue;++Let;
    if(!Mine.IsEmpty()&&A.Room==Mine){if(A.Name.StartsWith(TEXT("seat")))++LetSeatsMine,++Her;}else ++LetOther;}
   if(!Mine.IsEmpty())UE_LOG(LogTemp,Display,TEXT("Street dormspots: actor=%d room=%s, %d seats of her room let through"),I,*Mine,Her);}
  return FString::Printf(TEXT("dormspots %s (DormOwnRoom=%d BoysDormRooms=%d SpotByIdentity=%d): given %d in dorm rooms of %d asked (%d seats, %d beds), %d not in her room, %d in other rooms; candidates %d of %d checked let through (%d in-room anchors x heroines), %d seats in her own room, %d in another's room"),
   *Where,CVarOKStreetDormOwnRoom.GetValueOnGameThread(),CVarOKStreetBoysDormRooms.GetValueOnGameThread(),CVarOKStreetSpotByIdentity.GetValueOnGameThread(),
   GivenSeats+GivenBeds,Asked,GivenSeats,GivenBeds,GivenOther,GivenElsewhere,Let,Checked,InRooms,LetSeatsMine,LetOther);}
 if(What==TEXT("nudgejudge")){
  const int32 Girl=Args.Num()>1?FCString::Atoi(*Args[1]):0;if(!S.Manifest.Characters.IsValidIndex(Girl)||Girl==0)return TEXT("nudgejudge: no such girl");
  TArray<FString> Words;for(int32 I=2;I<Args.Num();++I)Words.Add(Args[I]);const FString Line=FString::Join(Words,TEXT(" "));if(Line.IsEmpty())return TEXT("nudgejudge: no line");
  JudgeNudgeLeave(Girl,Line,true);return FString::Printf(TEXT("nudgejudge: sent for actor %d: %s"),Girl,*Line);}
 if(What==TEXT("touch")){
  const int32 Girl=S.Target;if(!S.Manifest.Characters.IsValidIndex(Girl)||!S.RenderedRotations.IsValidIndex(Girl))return TEXT("touch: not talking with anyone");
  const int32 Region=Args.Num()>1?FCString::Atoi(*Args[1]):0;
  const FName Bones[]={TEXT("cf_j_head"),TEXT("cf_j_head"),TEXT("cf_j_hand_L"),TEXT("cf_j_hand_L"),TEXT("cf_j_bust02_L"),TEXT("cf_j_bust02_L")};
  FVector Point;if(!OKGetCrowdRuntimeBonePosition(this,Girl,Bones[FMath::Clamp(Region,0,5)],Point))return TEXT("touch: bone missing");
  const FVector Forward=FRotationMatrix(S.RenderedRotations[Girl]).GetUnitAxis(EAxis::Y);
  if(Region<2)Point+=FVector(0,0,Region==0?13:3)+Forward*(Region==0?0:7); // as RunTouchReactionProbe aims
  const bool PendingBefore=S.RelationshipPending;const int32 Hit=TouchRay(Point+Forward*35,-Forward);
  return FString::Printf(TEXT("touch: actor=%d region=%d hit=%d pending %d->%d touch_active=%d"),Girl,Region,Hit,PendingBefore?1:0,S.RelationshipPending?1:0,S.TouchActive?1:0);
 }
 if(What==TEXT("autosave")){
  const double Before=S.NextAutoSave;const bool Pending=S.RelationshipPending;SaveToSlot(TEXT("auto"),true);
  return FString::Printf(TEXT("autosave: %s (relationship pending=%d, her line playing=%d)"),S.NextAutoSave!=Before?TEXT("saved"):TEXT("waited"),Pending?1:0,S.Node!=INDEX_NONE?1:0);
 }
 // confess [accept|refuse]: her personality's scripted confession lines through the real playback, nothing committed.
 if(What==TEXT("confess")){
  const int32 Girl=S.Target;if(!S.Manifest.Characters.IsValidIndex(Girl)||S.Node!=INDEX_NONE||S.RelationshipPending)return TEXT("confess: talk with her first, while nothing is playing");
  const int32 Personality=S.Manifest.Characters[Girl].PersonalityId;const auto* D=S.RelationshipDialogues.FindByPredicate([&](const FOKStreetRelationshipDialogue& X){return X.Personality==Personality;});
  if(!D)return FString::Printf(TEXT("confess: no lines for personality %d"),Personality);
  const bool Refuse=Args.Num()>1&&Args[1].ToLower()==TEXT("refuse");
  S.PendingEffect={};S.RelationshipPending=true;S.RelationshipDryRun=true;S.RelationshipEventName=TEXT("confession");S.BranchLine=false;S.RelationshipVoiceRequired=true;S.RelationshipVoiceCompleted=false;S.RelationshipVoices=0;
  S.PlayerLine.Reset();S.RelationshipSilentUntil=0;S.RelationshipSequence=Refuse?D->Refuse:D->Accept;S.RelationshipPart=0;const int32 Parts=S.RelationshipSequence.Num();AdvanceRelationshipDialogue();
  return FString::Printf(TEXT("confess: actor=%d personality=%d %s parts=%d (dry run)"),Girl,Personality,Refuse?TEXT("refuse"):TEXT("accept"),Parts);
 }
 // offer: tell her a topic whose original lines have two of his in a row (R16-7), through UseCollectedTopic.
 if(What==TEXT("offer")){
  const int32 Girl=S.Target;if(!S.Manifest.Characters.IsValidIndex(Girl))return TEXT("offer: talk with her first");
  const auto* Profile=S.CollectedTopics.Profile(S.Manifest.Characters[Girl].PersonalityId);if(!Profile)return TEXT("offer: no topic profile");
  // offer jp: one with a line of his that has only Japanese (R16-8) instead
  const bool JpOnly=Args.Num()>1&&Args[1].ToLower()==TEXT("jp");
  auto Runs=[JpOnly](const TArray<FOKStreetTopicPart>& Seq){
   if(JpOnly){for(const auto& P:Seq)if(!P.MaleJp.IsEmpty()&&P.MaleText==P.MaleJp)return true;return false;}
   for(int32 I=0;I+1<Seq.Num();++I)if(Seq[I].Node==INDEX_NONE&&!Seq[I].MaleText.IsEmpty()&&!Seq[I+1].MaleText.IsEmpty())return true;return false;};
  int32 Best=INDEX_NONE,BestRuns=0,BestTotal=0;
  for(const auto& O:Profile->Offers){int32 N=0;for(const auto& Seq:O.Value)if(Runs(Seq))++N;if(N&&(Best==INDEX_NONE||N*BestTotal>BestRuns*O.Value.Num())){Best=O.Key;BestRuns=N;BestTotal=O.Value.Num();}}
  if(Best==INDEX_NONE)return FString::Printf(TEXT("offer: personality %d has no topic with two of his lines in a row"),S.Manifest.Characters[Girl].PersonalityId);
  S.Store.TopicStock.FindOrAdd(Best)+=1;UseCollectedTopic(Best);
  return FString::Printf(TEXT("offer: topic %d (%d of %d choices have his two lines) active=%d"),Best,BestRuns,BestTotal,S.CollectedActive?1:0);
 }
 return TEXT("ok.Street.Test touch [region] | autosave | confess [accept|refuse] | offer [jp]");
}

static void OKStreetTestCommand(const TArray<FString>& Args,UWorld* World){
 if(!World)return;
 for(TActorIterator<AOKStreetSocialScene> It(World);It;++It){UE_LOG(LogTemp,Display,TEXT("ok.Street.Test %s"),*It->TestCommand(Args));return;}
 UE_LOG(LogTemp,Warning,TEXT("ok.Street.Test: no StreetSocial scene in this world"));
}
static FAutoConsoleCommandWithWorldAndArgs GOKStreetTest(TEXT("ok.Street.Test"),TEXT("Test-only: touch [region] clicks her with the touch ray; autosave runs the background autosave now and logs saved/waited"),FConsoleCommandWithWorldAndArgsDelegate::CreateStatic(&OKStreetTestCommand));
static FAutoConsoleCommandWithWorldAndArgs GOKStreetInspect(TEXT("ok.Street.Inspect"),TEXT("Write the StreetSocial simulation state to Saved/StreetSocial/inspect.json; optional heroine name logs her"),FConsoleCommandWithWorldAndArgsDelegate::CreateStatic(&OKStreetInspectCommand));
