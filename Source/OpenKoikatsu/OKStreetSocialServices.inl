// What he can do on his own at a counter, with no talk (ok-rules services.rs; places audit 2026-11-28: every place
// needs something one player can do without the AI): the bank's cash in and out, the police box's lost-property desk,
// a check-up at the clinic, a cleaning at the dentist, a coin in the arcade's machines, the bus from the station. The
// rules say what can be done and what it costs; this shows them as buttons under the shop rows and applies the answer:
// money through the books, his record in ext, what he gets into his bag, and for the bus, where he is and the clock.

// What a place is for when there is nothing he can do there alone (a view, a room for her, the restroom): one line
// (ui.place_hint.<place>) so arriving says why, not a blank panel (merged walkthrough, 2026-11-29). A shop where part of
// what it sells cannot be used yet (glasses not worn, nothing posted) says what works and what not (2026-12-01). Alone
// only, and not in a room with her; empty where there is no line.
FString AOKStreetSocialScene::PlaceHintHere() const{
 const auto& S=*State;if(S.Facility!=INDEX_NONE||FreeTalkPartner()!=INDEX_NONE)return FString();
 const FString Place=PlaceHere(S.Male);if(Place.IsEmpty())return FString();
 const FString Key=TEXT("ui.place_hint.")+Place;const FString Line=OKT(*Key);
 return Line==Key?FString():Line;
}

// Alone, the notice of what he just did (a counter, a purchase, the bag) is shown in the message box: it was only drawn
// inside the free-talk box with her, so a bowling score, "not enough money" or "too late" alone showed nothing on screen
// (merged walkthrough, 2026-11-29). With her it stays in the free-talk box as before. Every new notice counts, the same
// words too: a second "not enough money" was not shown, its text had not changed (screen check, 2026-11-29).
void AOKStreetSocialScene::TickNoticeAlone(){
 auto& S=*State;
 // Somewhere else alone: the last place's result goes ("bought a magazine" stayed up on the hill), and a place with
 // nothing to do alone says what it is for in the message box too, not only in the small panel line (screen check,
 // 2026-11-30). Checked once a second.
 if(const double Wall=FPlatformTime::Seconds();Wall>=S.NoticePlaceAt){S.NoticePlaceAt=Wall+1.0;
  const FString Here=PlaceHere(S.Male);
  if(Here!=S.NoticePlace){S.NoticePlace=Here;
   if(FreeTalkPartner()==INDEX_NONE){bool Changed=false;
    if(!S.NoticeMirrored.IsEmpty()){if(S.Message==S.NoticeMirrored){S.Message.Reset();Changed=true;}if(S.DialogueText==S.NoticeMirrored){S.DialogueText.Reset();Changed=true;}S.NoticeMirrored.Reset();}
    if(const FString Hint=PlaceHintHere();!Hint.IsEmpty()){S.Message=Hint;S.NoticeMirrored=Hint;Changed=true;}
    if(Changed)RefreshUI();}}}
 if(S.FreeTalkNotice.Serial==S.NoticeShown)return;S.NoticeShown=S.FreeTalkNotice.Serial;
 if(S.FreeTalkNotice.IsEmpty()||FreeTalkPartner()!=INDEX_NONE)return;
 S.Message=S.FreeTalkNotice;S.NoticeMirrored=S.FreeTalkNotice;RefreshUI();
}
// The places that have services (the rules' list, asked once).
static const TSet<FString>& OKStreetServicePlaces(const FOKStreetSceneState& S){
 static TSet<FString> Ids;static bool Asked=false;
 if(!Asked){Asked=true;if(const TSharedPtr<FJsonObject> Out=OKRulesEval(S,OKRulesRequest(TEXT("service_places")))){
  const TArray<TSharedPtr<FJsonValue>>* A=nullptr;if(Out->TryGetArrayField(TEXT("places"),A))for(const auto& V:*A)Ids.Add(V->AsString());}}
 return Ids;
}

FString AOKStreetSocialScene::ServicePlaceHere() const{
 const FString Place=PlaceHere(State->Male);
 return OKStreetServicePlaces(*State).Contains(Place)?Place:FString();
}

// The request for a place's services: his wallet, savings, the day, his record; at the station the bus stops (m).
TSharedRef<FJsonObject> AOKStreetSocialScene::ServiceRequest(const TCHAR* Rule,const FString& Place) const{
 const auto& S=*State;auto R=OKRulesRequest(Rule);R->SetStringField(TEXT("place"),Place);
 R->SetNumberField(TEXT("cash"),double(S.Store.PlayerCash));R->SetNumberField(TEXT("bank"),double(S.Store.PlayerBank));
 R->SetNumberField(TEXT("day"),S.Store.CalendarDay);R->SetNumberField(TEXT("seed"),FMath::Rand());
 OKRulesPutExt(S,R);
 if(Place==TEXT("station"))if(const FOKStreetPlace* Here=OKStreetFindPlace(Place)){
  TArray<TSharedPtr<FJsonValue>> From;From.Add(MakeShared<FJsonValueNumber>(Here->Door.X/100.0));From.Add(MakeShared<FJsonValueNumber>(Here->Door.Y/100.0));
  R->SetArrayField(TEXT("from"),From);
  TArray<TSharedPtr<FJsonValue>> Stops;
  if(const TSharedPtr<FJsonObject> Out=OKRulesEval(S,OKRulesRequest(TEXT("transit_stops")))){const TArray<TSharedPtr<FJsonValue>>* A=nullptr;
   if(Out->TryGetArrayField(TEXT("stops"),A))for(const auto& V:*A)if(const FOKStreetPlace* P=OKStreetFindPlace(V->AsString())){
    auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("id"),P->Id);O->SetStringField(TEXT("name"),P->Name);
    O->SetNumberField(TEXT("x"),P->Door.X/100.0);O->SetNumberField(TEXT("y"),P->Door.Y/100.0);Stops.Add(MakeShared<FJsonValueObject>(O));}}
  R->SetArrayField(TEXT("stops"),Stops);
 }
 return R;
}

void AOKStreetSocialScene::BuildServiceRows(const TSharedRef<SVerticalBox>& Panel){
 auto& S=*State;const FString Place=ServicePlaceHere();if(Place.IsEmpty())return;
 // Closed: no counter (the closing notice says so, as for the shops).
 {FString Why;if(PlaceClosedNow(Place,Why))return;}
 const TSharedPtr<FJsonObject> List=OKRulesEval(S,ServiceRequest(TEXT("place_services"),Place));if(!List)return;
 const TArray<TSharedPtr<FJsonValue>>* Items=nullptr;if(!List->TryGetArrayField(TEXT("services"),Items)||Items->IsEmpty())return;
 TWeakObjectPtr<AOKStreetSocialScene> Weak(this);auto Row=SNew(SWrapBox).UseAllottedSize(true);
 for(const auto& V:*Items){const TSharedPtr<FJsonObject> O=V->AsObject();if(!O)continue;const FString Id=O->GetStringField(TEXT("id"));
  Row->AddSlot().Padding(1)[SNew(SButton).ButtonStyle(OKStreetGlassButton()).Text(FText::FromString(O->GetStringField(TEXT("label"))))
   .OnClicked_Lambda([Weak,Place,Id](){if(Weak.IsValid())Weak->DoService(Place,Id);return FReply::Handled();})];}
 Panel->AddSlot().AutoHeight().Padding(2)[Row];
}

void AOKStreetSocialScene::DoService(const FString& Place,const FString& Id){
 auto& S=*State;
 {FString Why;if(PlaceClosedNow(Place,Why)){S.FreeTalkNotice=Why;RefreshUI();return;}}
 // With her on the way somewhere, the ride is the walk's own bus button (TakeTransit): she is not left at the station.
 if(Id.StartsWith(TEXT("bus:"))&&S.OutingGirl!=INDEX_NONE){S.FreeTalkNotice=OKT(TEXT("ui.services.bus_with_her"));RefreshUI();return;}
 auto Request=ServiceRequest(TEXT("place_service"),Place);Request->SetStringField(TEXT("id"),Id);
 const TSharedPtr<FJsonObject> First=OKRulesEval(S,Request);if(!First){UE_LOG(LogTemp,Warning,TEXT("Street service: %s %s: no answer"),*Place,*Id);return;}
 FString Notice=First->GetStringField(TEXT("notice"));
 // Not past closing: picking strawberries for 40 minutes began at 16:44 at an orchard closing at 17:00 (batch 5).
 {double Takes=0;FString Why;if(First->GetBoolField(TEXT("ok"))&&!Id.StartsWith(TEXT("bus:"))&&First->TryGetNumberField(TEXT("minutes"),Takes)&&Takes>1
   &&PlaceClosedAt(Place,StreetNow()+FTimespan::FromMinutes(Takes-1),Why)){
  const FOKStreetPlace* P=OKStreetFindPlace(Place);
  S.FreeTalkNotice=OKMsg(TEXT("ui.services.closes_first"),{{TEXT("place"),P?FString(P->Name):Place},{TEXT("minutes"),int32(Takes)}});
  UE_LOG(LogTemp,Display,TEXT("Street service: %s %s refused, %d min would run past closing"),*Place,*Id,int32(Takes));RefreshUI();return;}}
 // Admission first (the onsen's ¥74): pressed at the door, where walking past is not going in, he soaked in the
 // public bath "included in admission" with no ticket bought (re-sweep 2026-11-29). Can't pay: no bath.
 TSharedPtr<FJsonObject> Answer=First;
 if(First->GetBoolField(TEXT("ok"))&&!Id.StartsWith(TEXT("bus:"))){bool bRefused=false;const int64 Before=S.Store.PlayerCash;
  if(PayEntry(Place,2,&bRefused)){S.EntryPlace=Place;S.EntryMinutes=2;S.bEntrySettled=true;}
  if(bRefused){UE_LOG(LogTemp,Display,TEXT("Street service: %s %s refused, admission not paid"),*Place,*Id);return;}
  // The ticket changed his wallet and his record (ext.entries): the service is asked again on top of them, or its
  // ext would drop today's ticket and the door charge him once more.
  if(S.Store.PlayerCash!=Before){auto Again=ServiceRequest(TEXT("place_service"),Place);Again->SetStringField(TEXT("id"),Id);
   Answer=OKRulesEval(S,Again);if(!Answer){UE_LOG(LogTemp,Warning,TEXT("Street service: %s %s: no answer"),*Place,*Id);RefreshUI();return;}
   Notice=S.FreeTalkNotice+TEXT(" ")+Answer->GetStringField(TEXT("notice"));}} // the ticket's line, then the bath's
 if(Answer->GetBoolField(TEXT("ok"))){
  auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Answer);ApplyRulesEffects(Candidate,*Answer);
  const TArray<TSharedPtr<FJsonValue>>* Give=nullptr;if(Answer->TryGetArrayField(TEXT("give"),Give))for(const auto& V:*Give)Candidate.Inventory.Add(V->AsString());
  if(!CommitStore(MoveTemp(Candidate)))return;FlushRulesEffects();
  // The bus: set down at the stop's door.
  FString To;if(Answer->TryGetStringField(TEXT("move_to"),To))if(const FOKStreetPlace* Stop=OKStreetFindPlace(To)){StopNavigation(FString());S.Male=Stop->Door;}
  // What it takes (the ride, a game of bowling, an hour at the gym): the clock goes on by it, not past the day's end
  // (as TakeTransit and an activity's time).
  double Minutes=0;if(Answer->TryGetNumberField(TEXT("minutes"),Minutes)&&Minutes>0){
   const double Hours=S.ClockPaused?S.ClockStartHours:OKStreetClockHours(S.ClockStartHours,FPlatformTime::Seconds()-S.ClockStartWall);
   const double Add=FMath::Min(Minutes/60.0,FMath::Max(0.0,23.75-Hours));if(Add>0){S.ClockStartHours+=Add;S.NextSunUpdate=0;}}
  // The realty's listings are the company app's units.
  FString App;if(Answer->TryGetStringField(TEXT("open_app"),App)&&!App.IsEmpty()){S.FreeTalkNotice=Notice;OpenApp(App,false);}
 }
 UE_LOG(LogTemp,Display,TEXT("Street service: %s %s ok=%d cash=%lld bank=%lld: %s"),*Place,*Id,Answer->GetBoolField(TEXT("ok"))?1:0,S.Store.PlayerCash,S.Store.PlayerBank,*Notice);
 S.FreeTalkNotice=Notice;S.UiShopKey.Reset();RefreshUI();
}
