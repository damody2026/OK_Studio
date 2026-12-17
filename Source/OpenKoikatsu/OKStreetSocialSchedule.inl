// Included by OKStreetSocialScene.cpp: plan §6.1–6.3 the heroines' own days — rule-written plans and a small
// behaviour tree per heroine. No LLM call happens here (plan §6.0).

bool AOKStreetSocialScene::BusyWithPlayer(int32 I) const{
 const auto& S=*State;
 return S.Target==I||S.Companion==I||S.OutingGirl==I||S.Pair.Partner==I||(S.Facility!=INDEX_NONE&&S.FacilityCharacter==I)||S.PrivateGirl==I
  ||S.ApproachGirl==I||S.ArriveAfterLift.Contains(I)||S.SleepGirl==I||S.SleepGirl2==I||S.RestroomGirl==I||S.SoloGirl==I||S.PendingIntimacy==I||S.Party.Contains(I)
  ||S.InspectSlot==I // in the inspection room (OKStreetSocialInspect.inl)
  ||S.OnaniGirl==I // touching herself on the street (OKStreetSocialOnani.inl): her schedule waits
  // He pressed E beside her while the cast was still loading, or called out to her: she waits for him, her plan does
  // not walk her off meanwhile (胡桃 left 13:36→13:43 while the loading line told him to wait for her, 攻略 R2 #15).
  ||S.TalkWaitGirl==I||S.TalkWaitAfter.Contains(I);
}

// Test switch: every spot taken as in furniture and no try reachable, so each ask runs SpotFor's whole search to its
// budget (the worst case, measured: "Street spot search" lines).
static TAutoConsoleVariable<int32> CVarOKStreetSpotForceSearch(TEXT("ok.street.SpotForceSearch"),0,
 TEXT("Test: heroines' spots all taken as in furniture with no try reachable, so SpotFor runs its search to the budget and logs its time."));
static TAutoConsoleVariable<float> CVarOKStreetSpotSearchMs(TEXT("ok.street.SpotSearchMs"),25.f,
 TEXT("Street: the game-thread time (ms) one SpotFor search may spend routing its tries before it stands her at the first clear one and asks again in 2 s."));

// Spots by a toilet or a shower are not where she spends her time (washing aside). 胡桃's leisure at the cafeteria was
// its 5F twin room's desk chair (seat5, the fifth seat of the place's list for the fifth heroine), and her row spot 130 cm
// to its side (rows of five, below) stood her 54 cm from that room's toilet: every talk with her there had the toilet
// stall and the sink behind her (攻略 R2 #17/#20). 0: as before (the guard's switch, ok.Street.Test spotwater).
static TAutoConsoleVariable<int32> CVarOKStreetSpotByWater(TEXT("ok.street.SpotByWater"),1,
 TEXT("Street: 1 keeps heroines' activity spots (not washing) 150 cm or more from toilets and showers; 0 as before 攻略 R2 #17."));
static constexpr float OKStreetWaterClearCm=150.f;
// The toilets and showers in and around a place (the anchor table's kinds, ok-rules anchor_find, any place's: the
// cafeteria's 5F room has its toilet listed under the cafeteria and its shower under "sc"), asked once per place.
static const TArray<FVector>& OKStreetWaterSpots(const FOKStreetSceneState& S,const FOKStreetPlace& P){
 static TMap<FString,TArray<FVector>> Known;if(const TArray<FVector>* Was=Known.Find(P.Id))return *Was;
 static const TArray<FVector> None;
 FBox Box(ForceInit);for(const FBox& R:P.Rooms)Box+=R;if(!Box.IsValid)Box=FBox(P.Door-FVector(3000),P.Door+FVector(3000));
 auto Request=OKRulesRequest(TEXT("anchor_find"));TArray<TSharedPtr<FJsonValue>> Kinds,Near;
 for(const TCHAR* K:{TEXT("toilet"),TEXT("shower")})Kinds.Add(MakeShared<FJsonValueString>(K));
 const FVector C=Box.GetCenter();for(const double V:{C.X,C.Y,C.Z})Near.Add(MakeShared<FJsonValueNumber>(V));
 Request->SetArrayField(TEXT("kinds"),Kinds);Request->SetArrayField(TEXT("near"),Near);
 Request->SetNumberField(TEXT("radius"),Box.GetExtent().Size2D()+OKStreetWaterClearCm+200.0);Request->SetNumberField(TEXT("limit"),0);
 const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request);if(!Answer.IsValid())return None; // rules not up yet: asked again next time
 TArray<FVector>& Out=Known.Add(P.Id);
 for(const auto& V:Answer->GetArrayField(TEXT("anchors"))){const TSharedPtr<FJsonObject>* Row=nullptr;if(!V->TryGetObject(Row))continue;
  const TArray<TSharedPtr<FJsonValue>>* Pos=nullptr;if((*Row)->TryGetArrayField(TEXT("pos"),Pos)&&Pos->Num()==3)Out.Add(FVector((*Pos)[0]->AsNumber(),(*Pos)[1]->AsNumber(),(*Pos)[2]->AsNumber()));}
 return Out;
}
// The nearest toilet or shower on her floor within reach of a spot (cm, xy), or a big number.
static float OKStreetWaterDistance(const TArray<FVector>& Water,const FVector& At){
 float Best=1e9f;for(const FVector& W:Water)if(FMath::Abs(W.Z-At.Z)<100.f)Best=FMath::Min(Best,float(FVector::Dist2D(W,At)));return Best;
}

// Her own room in the girls' dorm (攻略 R2 #48): she sleeps in its bed and, upstairs, takes only its anchors (the
// anchors with no room, the shared spaces, as before). Given at her first need there by ok-rules dorm_room (dorm.rs:
// the first free room in room order; all held, the room of a heroine not in this cast), kept by her stable id in the
// save. Before, the bed was the roster index's, beds[(slot-1) % beds]: another roster put her in another heroine's bed,
// and any room's desk or vanity was hers to use. 0: as before (the reverse test's switch).
static TAutoConsoleVariable<int32> CVarOKStreetDormOwnRoom(TEXT("ok.street.DormOwnRoom"),1,
 TEXT("Street: 1 each heroine has her own room in the girls' dorm (kept in the save by her stable id): its bed and its anchors only; 0 as before, the bed by roster index and any room's anchors 攻略 R2 #48."));
static bool OKStreetIsGirlsDorm(const FOKStreetPlace& P){return FCString::Strcmp(P.Id,TEXT("girls_dorm"))==0;}
// In a girls' room: an anchor with a room, upstairs in the girls' dorm. The 1F rooms are the lounge with its kitchen
// (d1-0102) and the small rooms by it, shared as before (with every room filtered, nobody went to the lounge).
static bool OKStreetInGirlsRoom(const FOKStreetPlace& P,const FOKStreetModelAnchor& A){return OKStreetIsGirlsDorm(P)&&!A.Room.IsEmpty()&&OKStreetGirlsDormRoom(P,A.Position);}
// The boys' rooms: upstairs in the boys' dorm, rooms with a room id (攻略 R2 #50). The same shape as the girls' dorm (400
// in-room seats upstairs); a heroine is brought there by a meeting he set (a promise block, SpotFor picks her spot), and
// is never given a spot in a boy's bedroom. The 1F lounge (d2-0102) is shared as before.
static TAutoConsoleVariable<int32> CVarOKStreetBoysDormRooms(TEXT("ok.street.BoysDormRooms"),1,
 TEXT("Street: 1 keeps heroines out of the boys' dorm's upstairs rooms (their anchors are never her spot); 0 as before 攻略 R2 #50."));
static bool OKStreetInBoysRoom(const FOKStreetPlace& P,const FOKStreetModelAnchor& A){
 return FCString::Strcmp(P.Id,TEXT("boys_dorm"))==0&&!A.Room.IsEmpty()&&OKStreetPlaceFloor(P,A.Position)>1;}
// A private room in a dorm: a girls' room or a boys' room (the anchors guard 3 counts).
static bool OKStreetInDormRoom(const FOKStreetPlace& P,const FOKStreetModelAnchor& A){return OKStreetInGirlsRoom(P,A)||OKStreetInBoysRoom(P,A);}
// The candidate filter SpotFor uses (and ok.Street.Test dormspots asks directly): whether a heroine whose room is Mine may
// be given this anchor. Not another heroine's room; with no room (every room held by this cast) no girls' room at all;
// never a boys' room.
static bool OKStreetDormAnchorAllowed(const FOKStreetPlace& P,const FOKStreetModelAnchor& A,const FString& Mine){
 if(OKStreetInBoysRoom(P,A))return CVarOKStreetBoysDormRooms.GetValueOnGameThread()==0;
 if(CVarOKStreetDormOwnRoom.GetValueOnGameThread()==0||!OKStreetInGirlsRoom(P,A))return true;
 return !Mine.IsEmpty()&&A.Room==Mine;}
// Which of the place's spots is hers (攻略 R2 #50): her rank among this cast's stable ids (okId / card sha), not her place
// in the roster, which a different roster changed (her seat, her bed outside the dorm, her place in the row; #49).
// 0: the roster index, as before (the reverse test).
static TAutoConsoleVariable<int32> CVarOKStreetSpotByIdentity(TEXT("ok.street.SpotByIdentity"),1,
 TEXT("Street: 1 spreads heroines over a place's spots by the order of their stable ids; 0 by roster index, as before 攻略 R2 #50."));
static int32 OKStreetCastRank(const FOKStreetSceneState& S,int32 I){
 if(CVarOKStreetSpotByIdentity.GetValueOnGameThread()==0||!S.Manifest.Characters.IsValidIndex(I))return FMath::Max(0,I-1);
 const FString Her=OKStreetStableId(S.Manifest.Characters[I]);int32 Rank=0;
 for(int32 J=1;J<S.Manifest.Characters.Num();++J)if(J!=I){const FString Id=OKStreetStableId(S.Manifest.Characters[J]);if(Id<Her||(Id==Her&&J<I))++Rank;}
 return Rank;}
// ok.Street.Test dormspots: every in-room anchor SpotFor gives while it is set (actor, anchor, her room, the anchor's).
struct FOKStreetDormGiven{int32 Actor=0;FString Anchor,Mine,Room;};
static TArray<FOKStreetDormGiven>* GOKStreetDormRecord=nullptr;
// Her room in the dorm, or empty (not a heroine, no rooms in the data, or every room held by a heroine of this cast).
// Overflow: with no room, which of the beds outside the rooms is hers (ok-rules dorm.rs overflow_rank, by stable id).
static FString OKStreetDormRoomOf(FOKStreetSceneState& S,const FOKStreetPlace& Dorm,int32 I,int32* Overflow=nullptr){
 if(Overflow)*Overflow=0;
 if(I<=0||!S.Manifest.Characters.IsValidIndex(I))return FString();
 const FString Id=OKStreetStableId(S.Manifest.Characters[I]);
 TArray<FString> Rooms;for(const auto& A:Dorm.Anchors)if(A.Name.StartsWith(TEXT("bed"))&&!A.Room.IsEmpty()&&OKStreetGirlsDormRoom(Dorm,A.Position))Rooms.AddUnique(A.Room);
 static TMap<int32,FString> Told; // once per heroine and room
 if(const FString* Have=S.Store.DormRooms.Find(Id);Have&&Rooms.Contains(*Have)){
  if(Told.FindRef(I)!=*Have){Told.Add(I,*Have);UE_LOG(LogTemp,Display,TEXT("Street dorm room: actor=%d id=%s room=%s (kept)"),I,*Id,**Have);}
  return *Have;}
 auto Request=OKRulesRequest(TEXT("dorm_room"));TArray<TSharedPtr<FJsonValue>> R,Present;
 for(const FString& Room:Rooms)R.Add(MakeShared<FJsonValueString>(Room));
 for(int32 K=1;K<S.Manifest.Characters.Num();++K)Present.Add(MakeShared<FJsonValueString>(OKStreetStableId(S.Manifest.Characters[K])));
 auto Assigned=MakeShared<FJsonObject>();for(const auto& Pair:S.Store.DormRooms)Assigned->SetStringField(Pair.Key,Pair.Value);
 Request->SetArrayField(TEXT("rooms"),R);Request->SetArrayField(TEXT("present"),Present);Request->SetObjectField(TEXT("assigned"),Assigned);Request->SetStringField(TEXT("her"),Id);
 const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request);if(!Answer.IsValid())return FString(); // rules not up yet: asked again next time
 const TSharedPtr<FJsonObject>* Back=nullptr;
 if(Answer->TryGetObjectField(TEXT("assigned"),Back)){S.Store.DormRooms.Reset();for(const auto& Pair:(*Back)->Values){FString V;if(Pair.Value.IsValid()&&Pair.Value->TryGetString(V)&&!V.IsEmpty())S.Store.DormRooms.Add(FString(*Pair.Key),V);}}
 FString Room,Reclaimed;Answer->TryGetStringField(TEXT("room"),Room);Answer->TryGetStringField(TEXT("reclaimed"),Reclaimed);
 {double Rank=0;if(Overflow&&Answer->TryGetNumberField(TEXT("overflow"),Rank))*Overflow=FMath::Max(0,int32(Rank));}
 Told.Add(I,Room);
 UE_LOG(LogTemp,Display,TEXT("Street dorm room: actor=%d id=%s room=%s (%s) rooms=%d held=%d"),I,*Id,Room.IsEmpty()?TEXT("-"):*Room,
  Room.IsEmpty()?TEXT("none: every room held by this cast"):Reclaimed.IsEmpty()?TEXT("assigned"):*(TEXT("reclaimed from ")+Reclaimed),Rooms.Num(),S.Store.DormRooms.Num());
 // Guard 2: no room held by two heroines (the rules' own count, and the store's as it is now).
 TMap<FString,int32> Count;for(const auto& Pair:S.Store.DormRooms)++Count.FindOrAdd(Pair.Value);
 const TArray<TSharedPtr<FJsonValue>>* Shared=nullptr;const int32 RulesShared=Answer->TryGetArrayField(TEXT("shared"),Shared)?Shared->Num():0;
 for(const auto& Pair:Count)if(Pair.Value>1||RulesShared>0){UE_LOG(LogTemp,Warning,TEXT("Street dorm room: SHARED room=%s held by %d heroines (rules shared=%d)"),*Pair.Key,Pair.Value,RulesShared);}
 return Room;
}

// Where she stands in a place: an anchor that suits what she is doing, spread out so heroines do not overlap.
FVector AOKStreetSocialScene::SpotFor(int32 I,const FString& PlaceId,const FString& Kind,float& Yaw) const{QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_SpotFor);
 const auto* P=OKStreetFindPlace(PlaceId);Yaw=0;if(!P)return State->Agents[I-1].Position;
 static const TMap<FString,TArray<FString>> Wanted={
  {TEXT("work"),{TEXT("counter"),TEXT("stand"),TEXT("shelf"),TEXT("bar"),TEXT("lobby"),TEXT("food"),TEXT("pets"),TEXT("seat")}},
  {TEXT("meal"),{TEXT("table"),TEXT("food"),TEXT("seat"),TEXT("counter")}},
  {TEXT("class"),{TEXT("seat"),TEXT("class2")}},
  {TEXT("study"),{TEXT("seat"),TEXT("class2"),TEXT("shelf"),TEXT("lounge")}},
  {TEXT("leisure"),{TEXT("seat"),TEXT("bench"),TEXT("shelf"),TEXT("tank"),TEXT("pets"),TEXT("fountain"),TEXT("counter")}},
  {TEXT("encounter"),{TEXT("seat"),TEXT("counter"),TEXT("table")}},
  {TEXT("rest"),{TEXT("lounge"),TEXT("seat")}},{TEXT("sleep"),{TEXT("lounge"),TEXT("seat")}},
  {TEXT("errand"),{TEXT("counter"),TEXT("shelf"),TEXT("food"),TEXT("stand")}},{TEXT("social"),{TEXT("seat"),TEXT("table"),TEXT("bench"),TEXT("counter")}},
  {TEXT("bath"),{TEXT("bath"),TEXT("lounge"),TEXT("seat")}},{TEXT("promise"),{TEXT("seat"),TEXT("table"),TEXT("bench"),TEXT("fountain"),TEXT("counter")}}};
 const FOKStreetModelAnchor* Found=nullptr;
 // Not by a toilet or a shower (OKStreetWaterSpots, above), unless she is washing or asleep (a bed's own room).
 const bool AwayFromWater=CVarOKStreetSpotByWater.GetValueOnGameThread()!=0&&Kind!=TEXT("bath")&&Kind!=TEXT("sleep");
 static const TArray<FVector> NoWater;const TArray<FVector>& Water=AwayFromWater?OKStreetWaterSpots(*State,*P):NoWater;
 auto ByWater=[&](const FVector& At){return AwayFromWater&&OKStreetWaterDistance(Water,At)<OKStreetWaterClearCm;};
 // The girls' dorm: her own room (OKStreetDormRoomOf, 攻略 R2 #48). Guard 3: every in-room anchor she is given is in it.
 const bool OwnRoom=OKStreetIsGirlsDorm(*P)&&CVarOKStreetDormOwnRoom.GetValueOnGameThread()!=0;
 int32 Overflow=0;const FString Mine=OKStreetIsGirlsDorm(*P)?OKStreetDormRoomOf(*State,*P,I,&Overflow):FString();
 const int32 Rank=OKStreetCastRank(*State,I); // her place among this cast's spots (OKStreetCastRank, 攻略 R2 #50)
 auto InGirlsRoom=[&](const FOKStreetModelAnchor& A){return OKStreetInGirlsRoom(*P,A);};
 auto Others=[&](const FOKStreetModelAnchor& A){return !OKStreetDormAnchorAllowed(*P,A,Mine);};
 auto Given=[&](const FOKStreetModelAnchor& A){
  if(GOKStreetDormRecord)GOKStreetDormRecord->Add({I,A.Name,Mine,A.Room}); // every anchor given (dormspots sorts them)
  if(!InGirlsRoom(A))return;
  static TSet<FString> Seen;const FString Key=FString::Printf(TEXT("%d %s %s"),I,*A.Name,*Mine);if(Seen.Contains(Key))return;Seen.Add(Key);
  if(A.Room==Mine){UE_LOG(LogTemp,Display,TEXT("Street dorm spot: actor=%d her_room=%s anchor=%s anchor_room=%s ok"),I,*Mine,*A.Name,*A.Room);}
  else{UE_LOG(LogTemp,Warning,TEXT("Street dorm spot: actor=%d her_room=%s anchor=%s anchor_room=%s VIOLATION"),I,Mine.IsEmpty()?TEXT("-"):*Mine,*A.Name,*A.Room);}};
 // Asleep in the girls' dorm: her room's bed; no room (every room held by this cast), a bed outside the girls' rooms (the
 // two by the 1F lounge, #23's, only then); none, the lounge below.
 if(Kind==TEXT("sleep")&&OwnRoom){
  TArray<const FOKStreetModelAnchor*> Beds;for(const auto& A:P->Anchors)if(A.Name.StartsWith(TEXT("bed"))&&(Mine.IsEmpty()?!OKStreetGirlsDormRoom(*P,A.Position):InGirlsRoom(A)&&A.Room==Mine))Beds.Add(&A);
  Beds.Sort([](const FOKStreetModelAnchor& X,const FOKStreetModelAnchor& Y){return X.Name<Y.Name;});
  // No room: the heroines of this cast without one take those beds one each in the order of their stable ids (the
  // rules' overflow rank, dorm.rs overflow_rank, cargo-tested on a reordered cast of 20), not the roster's (another
  // roster would have moved her, #49); more of them than beds, the rest sleep in the lounge (below), not two in one bed.
  const int32 K=Mine.IsEmpty()?Overflow:0;
  if(Beds.IsValidIndex(K)){const auto* Bed=Beds[K];Yaw=Bed->Yaw;Given(*Bed);
   static TMap<int32,FString> Told;if(Told.FindRef(I)!=Bed->Name){Told.Add(I,Bed->Name);
    UE_LOG(LogTemp,Display,TEXT("Street sleep: actor %d sleeps in %s %s (floor %d, girls' room %d, her room %s)"),I,P->Id,*Bed->Name,OKStreetPlaceFloor(*P,Bed->Position),int32(OKStreetGirlsDormRoom(*P,Bed->Position)),Mine.IsEmpty()?TEXT("-"):*Mine);}
   return Bed->Position;}
 }
 // Asleep: in a bed of the place, each heroine in her own, the lower floors first; in the girls' dorm in the girls' rooms
 // upstairs, not the two by the 1F lounge (OKStreetSleepBeds, 攻略 R2 #23). No bed: the lounge.
 else if(Kind==TEXT("sleep")){
  const TArray<const FOKStreetModelAnchor*> Beds=OKStreetSleepBeds(*P,[P](const FVector& At){return OKStreetGirlsDormRoom(*P,At);});
  if(!Beds.IsEmpty()){const auto* Bed=Beds[Rank%Beds.Num()];Yaw=Bed->Yaw;Given(*Bed);
   // Which bed, once each time it changes (her room or not: where he may or may not go).
   static TMap<int32,FString> Told;if(Told.FindRef(I)!=Bed->Name){Told.Add(I,Bed->Name);
    UE_LOG(LogTemp,Display,TEXT("Street sleep: actor %d sleeps in %s %s (floor %d, girls' room %d)"),I,P->Id,*Bed->Name,OKStreetPlaceFloor(*P,Bed->Position),int32(OKStreetGirlsDormRoom(*P,Bed->Position)));}
   return Bed->Position;}
 }
 // Campus classes name their room exactly ("class3_2": floor 3, room 2).
 if(Kind.StartsWith(TEXT("class"))&&Kind.Contains(TEXT("_")))Found=P->Anchors.FindByPredicate([&](const FOKStreetModelAnchor& A){return A.Name==Kind;});
 // Every anchor of the first kind the place has (all its tables, not only the first), less those by him (the table he
 // eats at: three heroines stood pressed behind his chair), spread over the heroines.
 if(!Found)if(const auto* Names=Wanted.Find(Kind.StartsWith(TEXT("class"))?FString(TEXT("class")):Kind))for(const FString& N:*Names){
  // Only anchors inside the place (the cafe's street-side counter left a heroine "on shift" out on the street).
  // In the girls' dorm not another heroine's room (攻略 R2 #48).
  TArray<const FOKStreetModelAnchor*> All,Free;for(const auto& A:P->Anchors)if(A.Name.StartsWith(N)&&OKStreetInsidePlace(*P,A.Position)&&!ByWater(A.Position)&&!Others(A)){All.Add(&A);if(FVector::Dist2D(A.Position,State->Male)>250.f)Free.Add(&A);}
  TArray<const FOKStreetModelAnchor*> Use=Free.IsEmpty()?All:Free;
  // Her own time in the girls' dorm (leisure, study, rest): her own room's spots first (攻略 R2 #50: picked by roster
  // index from ~450 seats, the first ten were always the shared ones and her room's never came up). Not for what she
  // does with him there (a promise, an encounter): he may not go upstairs.
  if(OwnRoom&&!Mine.IsEmpty()&&(Kind==TEXT("leisure")||Kind==TEXT("study")||Kind==TEXT("rest"))){
   TArray<const FOKStreetModelAnchor*> Hers;for(const auto* A:Use)if(InGirlsRoom(*A)&&A->Room==Mine)Hers.Add(A);
   if(!Hers.IsEmpty())Use=MoveTemp(Hers);}
  if(!Use.IsEmpty()){Found=Use[Rank%Use.Num()];break;}}
 if(Found)Given(*Found);
 FVector Spot=Found?Found->Position:(P->Rooms.IsEmpty()?P->Door:P->Rooms[0].GetCenter());
 if(!Found&&!P->Rooms.IsEmpty())Spot.Z=P->Rooms[0].Min.Z;
 Yaw=Found?Found->Yaw:0;
 // The only such spot is where he is (the restaurant has one table anchor, and he eats at it): three metres further
 // from him, inside the room, instead of pressed behind his chair.
 if(Found&&FVector::Dist2D(Spot,State->Male)<250.f&&!P->Rooms.IsEmpty()){
  FVector Away=Spot-State->Male;Away.Z=0;if(!Away.Normalize())Away=FRotator(0,Yaw,0).Vector();
  const FBox& Room=P->Rooms[0];Spot+=Away*300.f;
  Spot.X=FMath::Clamp(Spot.X,Room.Min.X+60.f,FMath::Max(Room.Min.X+60.f,Room.Max.X-60.f));Spot.Y=FMath::Clamp(Spot.Y,Room.Min.Y+60.f,FMath::Max(Room.Min.Y+60.f,Room.Max.Y-60.f));}
 // Side by side in rows of five (65 cm apart), a second row behind for heroines 6..10.
 // A row spot inside furniture is moved: the drink shop's work fell back to a seat, the second row 70 cm behind it was
 // in its table, and the ground snap stood 爱丽丝 on the tabletop for her whole shift (round 7, 2026-11-14). The row
 // in front, then the line without a row, then the anchor itself; nothing clear (or the world not loaded there): as before.
 const FRotator Turn(0,Yaw,0);const float Side=((Rank%5)-2)*65.f,Row=(Rank/5)*70.f; // by her rank, not the roster (#50)
 const FVector RowSpot=Spot+Turn.RotateVector(FVector(-Row,Side,0));
 // Her row spot is still in the place: the convenience store's table is 13 cm inside its west wall, and heroine 10's row
 // spot (1.3 m to the side, 70 cm back) stood her outside it on the second floor; she dropped to the street, was "not at
 // conveni" and missed her breakfast (c-conquest conq1118g, 2026-11-18). A place without rooms (outdoors) takes any.
 auto InPlace=[&](const FVector& At){return P->Rooms.IsEmpty()||OKStreetInsidePlace(*P,At);};
 if(!InPlace(RowSpot)){static TSet<FString> Told; // asked every 2 s: said once per heroine and place
  if(!Told.Contains(FString::Printf(TEXT("%d %s"),I,*PlaceId))){Told.Add(FString::Printf(TEXT("%d %s"),I,*PlaceId));UE_LOG(LogTemp,Display,TEXT("Street spot: actor %d at %s, row spot %s is outside the place"),I,*PlaceId,*RowSpot.ToCompactString());}}
 if(OKStreetCityMode()&&GetWorld()){
  // What keeps her off a spot, or nullptr when she can stand there. The checks and their order are Clear()'s own; each
  // says which one failed, for the log (one "is blocked" sent the next reader to the map's furniture for a heroine that
  // stood in another's place).
  auto Blocker=[&](const FVector& At)->const TCHAR*{FCollisionQueryParams Q(SCENE_QUERY_STAT(StreetSpotClear),false,this);
   if(ByWater(At))return TEXT("is by a toilet or a shower");
   // Not where another heroine already stands (刻晴 and 爱丽丝 were both moved to the same free spot by the booth).
   for(const auto& Other:State->Agents)if(Other.Slot!=I&&FVector::Dist2D(Other.Position,At)<50.f&&FMath::Abs(Other.Position.Z-At.Z)<100.f)return TEXT("is taken by another heroine");
   // A seat or a tabletop under her feet, traced from above her head (the ground snap's 70 cm start is under a table's top).
   {FHitResult Top;if(GetWorld()->LineTraceSingleByChannel(Top,At+FVector(0,0,150),At-FVector(0,0,30),ECC_WorldStatic,Q)&&Top.ImpactPoint.Z>At.Z+20.f)return TEXT("has a seat or a tabletop under her feet");}
   return GetWorld()->OverlapAnyTestByChannel(At+FVector(0,0,OKStreetBodyLift()),FQuat::Identity,ECC_WorldStatic,FCollisionShape::MakeCapsule(25,OKStreetBodyHalf()),Q)?TEXT("puts her body into furniture or a wall"):nullptr;};
  auto Clear=[&](const FVector& At){return Blocker(At)==nullptr;};
  // The anchor may be the seat itself (the drink shop's booth: work fell back to a seat, the bench is under every one of
  // the three): then round it, 80 then 140 cm out, still inside the place.
  TArray<FVector> Tries;for(const FVector& Try:{Spot+Turn.RotateVector(FVector(Row,Side,0)),Spot+Turn.RotateVector(FVector(0,Side,0))})if(InPlace(Try))Tries.Add(Try);Tries.Add(Spot);
  for(const float R:{80.f,140.f})for(int32 K=0;K<8;++K){const FVector Try=Spot+Turn.RotateVector(FRotator(0,K*45.f,0).RotateVector(FVector(R,0,0)));if(OKStreetInsidePlace(*P,Try))Tries.Add(Try);}
  // Only a spot he can walk to from inside the door: 雷电将军's was moved into the cafe's corner behind a row of chairs
  // and a stub of wall, and he walked into that wall 30 times (round 12, 2026-11-15). Chosen once per heroine, place
  // and spot (asked every 2 s); none reachable: the first clear one, as before.
  const bool Forced=CVarOKStreetSpotForceSearch.GetValueOnGameThread()!=0;
  // Why the row spot was given up, said as it is: every move used to read "is in furniture", also for a row spot
  // outside the place (c-conquest conq1127b: 安可's spot 2 cm outside the convenience store's west wall).
  const bool Outside=!InPlace(RowSpot);const TCHAR* BlockedBy=Outside?nullptr:Blocker(RowSpot);const bool Blocked=BlockedBy!=nullptr;
  const TCHAR* Why=Outside?TEXT("is outside the place"):Blocked?BlockedBy:TEXT("was searched again (ok.street.SpotForceSearch)");
  if(Forced||Outside||Blocked){
   static TMap<FString,FVector> Chosen;const FString Key=FString::Printf(TEXT("%d %s %.0f %.0f"),I,*PlaceId,RowSpot.X,RowSpot.Y);
   if(const FVector* Was=Chosen.Find(Key);Was&&!Forced)return *Was;
   // None reachable: the first clear one, kept 30 s and then asked again (the world there may not have been loaded;
   // asked every 2 s it searched the grid and logged 30 times a minute for two heroines in the cafe, round 13).
   static TMap<FString,TPair<FVector,double>> Retry;
   if(const auto* Held=Retry.Find(Key);Held&&FPlatformTime::Seconds()<Held->Value)return Held->Key;
   // Upstairs: from that floor's stair landing, where she comes out (from the 1F door the grid never reaches a floor above).
   FVector Inside=PlaceInsideSpot(*P);const FVector* First=nullptr;
   if(const int32 Floor=OKStreetPlaceFloor(*P,RowSpot);Floor>1)if(const auto* Landing=OKStreetStairLanding(*P,Floor,RowSpot))Inside=Landing->Position;
   // One budget for all the tries, not 25 ms each (GridRoute's cap inside a place): up to 19 tries, and a heroine's new
   // place took the game thread 86 ms in one frame on a low-memory walk (department, 10731 cells tested, 2026-11-18).
   // Out of time: the first clear one for now, asked again in 2 s; the cells tested stay known, so it gets further.
   const double SearchStart=FPlatformTime::Seconds(),SearchUntil=SearchStart+FMath::Max(0.f,CVarOKStreetSpotSearchMs.GetValueOnGameThread())/1000.0;bool OutOfTime=false;int32 Routed=0;
   auto Measured=[&]{if(Forced)UE_LOG(LogTemp,Display,TEXT("Street spot search: actor %d at %s %.1f ms, %d of %d tries routed, out of time %d"),I,*PlaceId,(FPlatformTime::Seconds()-SearchStart)*1000.0,Routed,Tries.Num(),int32(OutOfTime));};
   for(const FVector& Try:Tries)if(Clear(Try)){if(!First)First=&Try;
    if(FPlatformTime::Seconds()>SearchUntil){OutOfTime=true;break;}
    const TArray<FVector> Way=GridRoute(Inside,Try,0.f);++Routed;if(Forced||Way.Num()<2||FVector::Dist2D(Way.Last(),Try)>60.f)continue;
    UE_LOG(LogTemp,Display,TEXT("Street spot: actor %d at %s, %s %s, %s instead"),I,*PlaceId,*RowSpot.ToCompactString(),Why,*Try.ToCompactString());
    Chosen.Add(Key,Try);return Try;}
   Measured();
   if(First&&OutOfTime){Retry.Add(Key,TPair<FVector,double>(*First,FPlatformTime::Seconds()+2.0));return *First;}
   if(First){Retry.Add(Key,TPair<FVector,double>(*First,FPlatformTime::Seconds()+30.0));UE_LOG(LogTemp,Display,TEXT("Street spot: actor %d at %s, %s %s, %s instead (none walkable from the door; asked again in 30 s)"),I,*PlaceId,*RowSpot.ToCompactString(),Why,*First->ToCompactString());return *First;}}}
 return InPlace(RowSpot)?RowSpot:Spot;
}

// He sits down with her (a meal, a drink, a seat) where other heroines' plans already stood them: the cafeteria's table
// had five of them in a row around his chair. Each walks to her own spot away from him (SpotFor leaves out the anchors
// by him); one whose only spot is by him stays.
void AOKStreetSocialScene::MakeRoomAround(int32 Partner){
 auto& S=*State;const FString Here=PlaceHere(S.Male);if(Here.IsEmpty())return;
 const int32 Minute=int32(OKStreetMindNow(S)%1440);
 for(int32 I=1;I<S.Manifest.Characters.Num();++I){
  if(I==Partner||I==S.Companion||!S.ScheduleHeld.Contains(I)||!S.Agents.IsValidIndex(I-1))continue;
  // On her way in, she counts by where she will stop (two came in after he sat down and stood by his chair).
  const auto& A=S.Agents[I-1];const auto* Way=S.Commutes.Find(I);
  const FVector Stop=S.CommuteFinal.Contains(I)?S.CommuteFinal[I]:Way&&!Way->IsEmpty()?Way->Last():A.Position;
  if(FVector::Dist2D(Stop,S.Male)>=250.f)continue;
  const auto* B=BlockNow(I,Minute);if(!B||B->Place!=Here)continue;
  float Yaw=0;const FVector Spot=SpotFor(I,B->Place,B->Kind==TEXT("class")&&!B->Activity.IsEmpty()?B->Activity:B->Kind,Yaw);
  if(FVector::Dist2D(Spot,S.Male)<250.f)continue;
  auto Path=PlaceRoute(A.Position,Spot);if(Path.IsEmpty())continue;
  S.Commutes.Add(I,MoveTemp(Path));S.CommuteFinal.Remove(I);S.StairHops.Remove(I);
  UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d makes room at %s (%.0f from him, walks %.0f)"),I,*Here,FVector::Dist2D(A.Position,S.Male),FVector::Dist2D(A.Position,Spot));
 }
}

// The street's plans for the day come from the rules (Tools/ok-rules src/plan.rs plan_all): each heroine's day, her own
// morning and pace, errands, friends meeting, leaving in time, rain, pickups. Here only the facts go in and the plans,
// the best friends' shared morning, pickup appointments and texts come back.
void AOKStreetSocialScene::PlanAll(){
 PregnancyDay(); // her pregnancy today goes into her plan (the birth, heavy)
 auto& S=*State;S.PlanDay=S.Store.CalendarDay;S.PlanBlock.Reset();S.PlanEaten.Reset();S.MorningPair={INDEX_NONE,INDEX_NONE};S.LifePairRoute.Reset();S.PlanWas.Reset();
 // His most frequented place (for jealous heroines who "happen" to be there).
 FString Haunt;int32 Most=0;for(const auto& P:S.PlayerPlaceMinutes)if(P.Value>Most){Most=P.Value;Haunt=P.Key;}
 auto Request=OKRulesRequest(TEXT("plan_all"));
 Request->SetNumberField(TEXT("day"),S.Store.CalendarDay);Request->SetNumberField(TEXT("now"),double(OKStreetMindNow(S)));Request->SetStringField(TEXT("haunt"),Haunt);Request->SetNumberField(TEXT("seed"),FMath::Rand());
 TArray<TSharedPtr<FJsonValue>> Heroines;
 for(int32 I=1;I<S.Manifest.Characters.Num();++I){
  const FString Id=OKStreetStableId(S.Manifest.Characters[I]);
  auto H=MakeShared<FJsonObject>();H->SetNumberField(TEXT("actor"),I);H->SetStringField(TEXT("id"),Id);H->SetStringField(TEXT("name"),S.Manifest.Characters[I].Name);
  const TSharedPtr<FJsonObject> Profile=S.MindProfiles.FindRef(Id);H->SetObjectField(TEXT("profile"),Profile.IsValid()?Profile.ToSharedRef():MakeShared<FJsonObject>());
  H->SetObjectField(TEXT("relation"),OKRulesRelationJson(OKStreetViewRelation(S.Store,Id,S.Manifest.TalkBudget)));
  if(I<OKStreetCastCount&&S.PregView[I].IsValid())H->SetObjectField(TEXT("pregnancy"),S.PregView[I]);
  H->SetNumberField(TEXT("invest_total"),double(S.HerInvestTotal.FindRef(Id)));H->SetStringField(TEXT("intent"),S.Intents.FindRef(Id));
  if(const auto* A=S.Store.Academics.Find(Id))H->SetObjectField(TEXT("academic"),OKStreetAcademicJson(*A));
  TArray<TSharedPtr<FJsonValue>> Promises;
  for(const auto& A:S.Store.Appointments)if(A.Status==TEXT("pending")&&A.Heroine==Id&&A.Start/1440==S.Store.CalendarDay){auto B=MakeShared<FJsonObject>();B->SetNumberField(TEXT("start"),double(A.Start%1440));B->SetStringField(TEXT("place"),A.Place);if(A.Minutes>0)B->SetNumberField(TEXT("end"),double(A.Start%1440+A.Minutes));Promises.Add(MakeShared<FJsonValueObject>(B));}
  H->SetArrayField(TEXT("promises"),Promises);
  for(const auto& E:S.Store.Company.Staff)if(E.Heroine==Id){H->SetStringField(TEXT("company_place"),CompanyHqPlace());H->SetStringField(TEXT("company_role"),E.Role);}
  {const FString Own=HeroCompanyPlace(I);if(!Own.IsEmpty()){H->SetStringField(TEXT("company_place"),Own);H->SetStringField(TEXT("company_role"),TEXT("owner"));}} // her own company
  Heroines.Add(MakeShared<FJsonValueObject>(H));
 }
 Request->SetArrayField(TEXT("heroines"),Heroines);
 TArray<TSharedPtr<FJsonValue>> Bonds;for(const auto& Bond:S.Store.BondHeat)Bonds.Add(MakeShared<FJsonValueArray>(TArray<TSharedPtr<FJsonValue>>{MakeShared<FJsonValueString>(Bond.Key),MakeShared<FJsonValueNumber>(Bond.Value)}));
 Request->SetArrayField(TEXT("bond_heat"),Bonds);
 Request->SetObjectField(TEXT("doors"),OKRulesDoors());
 {auto Names=MakeShared<FJsonObject>();for(const auto& P:OKStreetPlaces())Names->SetStringField(P.Id,P.Name);Request->SetObjectField(TEXT("place_names"),Names);}
 // His meetings still ahead: a pickup is not asked for on top of one (plan.rs).
 {TArray<TSharedPtr<FJsonValue>> Meet;for(const auto& A:S.Store.Appointments)if(A.Status==TEXT("pending")||A.Status==TEXT("asked"))Meet.Add(MakeShared<FJsonValueNumber>(double(A.Start)));Request->SetArrayField(TEXT("his_meetings"),Meet);}
 const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request);if(!Answer)return;
 const TSharedPtr<FJsonObject>* Plans=nullptr;
 if(Answer->TryGetObjectField(TEXT("plans"),Plans))for(const auto& P:(*Plans)->Values){
  TArray<FOKStreetPlanBlock> Day;for(const auto& V:P.Value->AsArray())if(V->AsObject())Day.Add(OKRulesReadBlock(*V->AsObject()));
  S.Plans.Add(FCString::Atoi(*FString(*P.Key)),MoveTemp(Day));
 }
 const TArray<TSharedPtr<FJsonValue>>* Pair=nullptr;
 if(Answer->TryGetArrayField(TEXT("morning_pair"),Pair)&&Pair->Num()==2)S.MorningPair={int32((*Pair)[0]->AsNumber()),int32((*Pair)[1]->AsNumber())}; // walking side by side (OKStreetSocialLife.inl)
 const TArray<TSharedPtr<FJsonValue>>* Pickups=nullptr;
 if(Answer->TryGetArrayField(TEXT("pickups"),Pickups))for(const auto& V:*Pickups){const auto O=V->AsObject();if(!O)continue;
  AddAppointment(TEXT("pickup"),int32(O->GetNumberField(TEXT("actor"))),O->GetStringField(TEXT("place")),int64(O->GetNumberField(TEXT("start"))),int32(O->GetNumberField(TEXT("grace"))),O->GetStringField(TEXT("label")),0,TEXT("asked"));} // her request: a meeting once he says yes
 ApplyRulesEffects(S.Store,*Answer);
}

const FOKStreetPlanBlock* AOKStreetSocialScene::BlockNow(int32 I,int32 Minute,int32* Index) const{
 const auto* Plan=State->Plans.Find(I);if(!Plan)return nullptr;
 for(int32 B=0;B<Plan->Num();++B)if(Minute>=(*Plan)[B].Start&&Minute<(*Plan)[B].End){if(Index)*Index=B;return &(*Plan)[B];}
 return nullptr;
}

bool AOKStreetSocialScene::MindProfilesReady() const{
 const auto& S=*State;for(int32 I=1;I<S.Manifest.Characters.Num();++I)if(!S.MindProfiles.Contains(OKStreetStableId(S.Manifest.Characters[I])))return false;return true;
}

void AOKStreetSocialScene::TickSchedules(){
 auto& S=*State;if(S.SelfTest||!S.Mind)return;
 const double Wall=FPlatformTime::Seconds();if(Wall<S.ScheduleTickAt)return;S.ScheduleTickAt=Wall+0.5;
 // The day is planned from the heroines' profiles (student: classes, the cafeteria at noon), which the mind sends a
 // moment after the map starts: planned before they came, every heroine had a day of "leisure street" and lunch in
 // the department store, all ten at once, the whole day after a load. Wait for them (30 s at most).
 // Loaded into a day already planned (SaveCalendar keeps it): that day as it was, not planned again (R6-145).
 if(S.PlanDay!=S.Store.CalendarDay&&!S.Store.Ext.IsEmpty()){TSharedPtr<FJsonObject> E;const TSharedPtr<FJsonObject>* Day=nullptr;const TSharedPtr<FJsonObject>* Actors=nullptr;
  if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(S.Store.Ext),E)&&E.IsValid()&&E->TryGetObjectField(TEXT("day_plan"),Day)&&int32((*Day)->GetNumberField(TEXT("day")))==S.Store.CalendarDay&&(*Day)->TryGetObjectField(TEXT("actors"),Actors)){
   TMap<int32,TArray<FOKStreetPlanBlock>> Kept;
   for(const auto& P:(*Actors)->Values){const int32 I=CharacterOf(FString(*P.Key));if(I<=0)continue;TArray<FOKStreetPlanBlock> Blocks;for(const auto& V:P.Value->AsArray())if(V->AsObject())Blocks.Add(OKRulesReadBlock(*V->AsObject()));Kept.Add(I,MoveTemp(Blocks));}
   // A day planned before the at-home limit (plan.rs OUT_OF_REACH_MAX) is kept too: plan_reach splits what is over it,
   // as plan_all does for a new day (c-conquest slot 29: her shift turned into five hours in her room, kept on load).
   if(Kept.Num()==S.Manifest.Characters.Num()-1){
    auto Reach=OKRulesRequest(TEXT("plan_reach"));Reach->SetNumberField(TEXT("day"),S.Store.CalendarDay);Reach->SetObjectField(TEXT("actors"),*Actors);
    auto Favorites=MakeShared<FJsonObject>();for(const auto& P:(*Actors)->Values){const TSharedPtr<FJsonObject> Profile=S.MindProfiles.FindRef(FString(*P.Key));const TArray<TSharedPtr<FJsonValue>>* Fav=nullptr;if(Profile.IsValid()&&Profile->TryGetArrayField(TEXT("favorite_places"),Fav))Favorites->SetArrayField(FString(*P.Key),*Fav);}
    Reach->SetObjectField(TEXT("favorites"),Favorites);
    const TSharedPtr<FJsonObject> Fixed=OKRulesEval(S,Reach);const TSharedPtr<FJsonObject>* Changed=nullptr;
    if(Fixed.IsValid()&&Fixed->TryGetObjectField(TEXT("actors"),Changed)){for(const auto& P:(*Changed)->Values){const int32 I=CharacterOf(FString(*P.Key));if(I<=0)continue;TArray<FOKStreetPlanBlock> Blocks;for(const auto& V:P.Value->AsArray())if(V->AsObject())Blocks.Add(OKRulesReadBlock(*V->AsObject()));Kept.Add(I,MoveTemp(Blocks));}
     ApplyRulesEffects(S.Store,*Fixed);}}
   if(Kept.Num()==S.Manifest.Characters.Num()-1){S.Plans=MoveTemp(Kept);S.PlanDay=S.Store.CalendarDay;S.PlanBlock.Reset();S.PlanEaten.Reset();S.MorningPair={INDEX_NONE,INDEX_NONE};S.LifePairRoute.Reset();S.PlanWas.Reset();
    UE_LOG(LogTemp,Display,TEXT("Street plan: day %d as saved (%d heroines), not planned again"),S.PlanDay,S.Plans.Num());}}}
 if(S.PlanDay!=S.Store.CalendarDay){
  const bool Ready=MindProfilesReady();
  if(!Ready&&S.PlanWaitSince==0)S.PlanWaitSince=Wall;
  if(!Ready&&Wall-S.PlanWaitSince<30)return;
  if(!Ready)UE_LOG(LogTemp,Warning,TEXT("Street plan: profiles still missing after 30 s; planning without them"));
  S.PlanWaitSince=0;S.PlannedWithoutProfiles=!Ready;{QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_SchedulePlanAll);PlanAll();}
 }
 // The basket saved unpaid (R3-257): its bill again once he talks with her in that shop; left elsewhere, it is dropped.
 if(!S.ResumeCartPlace.IsEmpty()){
  if(S.Cart.IsEmpty()){S.ResumeCartPlace.Reset();}
  else if(PlaceHere(S.Male)!=S.ResumeCartPlace){UE_LOG(LogTemp,Display,TEXT("Street load: the saved basket is dropped, he left %s"),*S.ResumeCartPlace);S.Cart.Reset();S.ResumeCartPlace.Reset();}
  else if(PlaceHere(S.Male)==S.ResumeCartPlace&&S.ResumeCartHer!=INDEX_NONE&&FreeTalkPartner()==S.ResumeCartHer&&!S.FreeTalkBusy){
   UE_LOG(LogTemp,Display,TEXT("Street load: the saved basket's bill (%d lines) with actor %d"),S.Cart.Num(),S.ResumeCartHer);S.ResumeCartPlace.Reset();StartCheckout(S.ResumeCartHer);}}
 // Walking with him when the game was saved: once both are drawn, the walk goes on (R3-238).
 // The others of the group follow him again once the walk is on (or there was none to resume).
 if(S.ResumeFollow==INDEX_NONE&&!S.ResumeParty.IsEmpty()){
  for(int32 K=S.ResumeParty.Num()-1;K>=0;--K){const int32 G=S.ResumeParty[K];
   if(S.Party.Contains(G)||PartyCanJoin(G)){if(!S.Party.Contains(G))PartyJoin(G);UE_LOG(LogTemp,Display,TEXT("Street load: actor %d follows him again"),G);S.ResumeParty.RemoveAt(K);}}
  if(Wall>S.ResumeFollowUntil){S.ResumeParty.Reset();}}
 if(S.ResumeFollow!=INDEX_NONE){
  if(S.Companion==INDEX_NONE)BeginCompanion(S.ResumeFollow);
  if(S.Companion==S.ResumeFollow||Wall>S.ResumeFollowUntil){UE_LOG(LogTemp,Display,TEXT("Street load: actor %d %s"),S.ResumeFollow,S.Companion==S.ResumeFollow?TEXT("walks with him again"):TEXT("could not walk with him again; waits beside him"));
   if(S.Companion==S.ResumeFollow)S.WaitsForHim.Remove(S.ResumeFollow);S.ResumeFollow=INDEX_NONE;}}
 // Sitting with her: whoever comes to stand by his table moves on (R3-140).
 if(S.Pair.Partner!=INDEX_NONE&&S.Pair.Conversation())MakeRoomAround(S.Pair.Partner);
 const int64 Now=OKStreetMindNow(S);const int32 Minute=int32(Now%1440);
 if(Now!=S.PlaceCountMinute){S.PlaceCountMinute=Now;const FString Here=PlaceHere(S.Male);if(!Here.IsEmpty())++S.PlayerPlaceMinutes.FindOrAdd(Here);
  // Walked into another place: its admission, if it has one (shop.rs entry_fee).
  // Where a game or a save starts him is free; elsewhere the rules ask each minute until they settle it (passing the door is not going in).
  // Waiting at the door, or there while it is closed, is not going in: waiting for 胡桃 at the aquarium's door from 08:27,
  // he was charged ¥74 the minute it opened at nine, alone (R6-110).
  const FOKStreetPlace* HerePlace=Here.IsEmpty()?nullptr:OKStreetFindPlace(Here);FString ClosedWhy;
  const bool NotIn=HerePlace&&((!HerePlace->Door.IsNearlyZero()&&FVector::Dist2D(S.Male,HerePlace->Door)<300.f)||PlaceClosedNow(Here,ClosedWhy));
  if(Here!=S.EntryPlace){S.EntryPlace=Here;S.EntryMinutes=0;S.bEntrySettled=Here.IsEmpty()||!S.bEntryPlaceKnown;}else if(NotIn)S.EntryMinutes=0;else ++S.EntryMinutes;
  // She joined him inside (he bought his ticket alone, she met him in the hall): asked again, and the rules charge
  // only the ticket not bought yet today (R3-110).
  const int32 WithHer=EntryCompanion(Here);
  if(S.bEntrySettled&&!Here.IsEmpty()&&S.bEntryPlaceKnown&&WithHer>0&&WithHer!=S.EntryHer)S.bEntrySettled=false;
  if(!S.bEntrySettled)S.bEntrySettled=PayEntry(Here,S.EntryMinutes);
  // A minute without her on the way from meeting her to the activity with her is not another girl joining him: 胡桃
  // met him at the aquarium door, they started looking at the fish, and both tickets were bought again (R3-267).
  if(S.bEntrySettled&&(WithHer>0||Here!=S.EntryHerPlace)){S.EntryHer=WithHer;S.EntryHerPlace=Here;}S.bEntryPlaceKnown=true;}
 // Urgent needs (hungry, worn out, grimy) cut in before the plan: the rules decide (plan.rs schedule_tick).
 TMap<int32,TPair<int32,FOKStreetPlanBlock>> Urgents;
 {
  auto Request=OKRulesRequest(TEXT("schedule_tick"));Request->SetNumberField(TEXT("minute"),Minute);
  {FString Why;Request->SetBoolField(TEXT("cafeteria_open"),!PlaceClosedNow(TEXT("cafeteria"),Why));}
  TArray<TSharedPtr<FJsonValue>> Rows;
  for(int32 I=1;I<S.Manifest.Characters.Num();++I){
   if(!S.Agents.IsValidIndex(I-1)||BusyWithPlayer(I))continue;
   const FString Id=OKStreetStableId(S.Manifest.Characters[I]);const FOKStreetRelation R=OKStreetViewRelation(S.Store,Id,S.Manifest.TalkBudget);
   auto H=MakeShared<FJsonObject>();H->SetNumberField(TEXT("actor"),I);H->SetNumberField(TEXT("satiety"),R.Satiety);H->SetNumberField(TEXT("energy"),R.Energy);H->SetNumberField(TEXT("hygiene"),R.Hygiene);
   if(const FOKStreetPlanBlock* B=BlockNow(I,Minute))H->SetObjectField(TEXT("block"),OKRulesBlockJson(*B));
   H->SetNumberField(TEXT("previous"),S.PlanBlock.FindRef(I,INDEX_NONE));H->SetBoolField(TEXT("bathing"),S.LifeUrgent.FindRef(I)==TEXT("bath"));
   H->SetStringField(TEXT("home"),OKStreetProfileString(S.MindProfiles.FindRef(Id),nullptr,TEXT("home_place_id")));
   Rows.Add(MakeShared<FJsonValueObject>(H));
  }
  Request->SetArrayField(TEXT("heroines"),Rows);
  TSharedPtr<FJsonObject> Answer;{QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_ScheduleRules);Answer=OKRulesEval(S,Request);}
  if(Answer)for(const auto& V:Answer->GetArrayField(TEXT("heroines"))){
   const auto O=V->AsObject();if(!O)continue;const int32 I=int32(O->GetNumberField(TEXT("actor")));
   if(O->GetBoolField(TEXT("bathing")))S.LifeUrgent.Add(I,TEXT("bath"));else if(S.LifeUrgent.FindRef(I)==TEXT("bath"))S.LifeUrgent.Remove(I);
   const TSharedPtr<FJsonObject>* U=nullptr;if(!O->TryGetObjectField(TEXT("urgent"),U))continue;
   Urgents.Add(I,{int32((*U)->GetNumberField(TEXT("index"))),OKRulesReadBlock(*(*U)->GetObjectField(TEXT("block")))});
   bool Starts=false;if((*U)->TryGetBoolField(TEXT("starts"),Starts)&&Starts){UE_LOG(LogTemp,Display,TEXT("Street life: actor %d goes home for a bath"),I);}
  }
 }
 // Block changes are spread over frames: each costs a route (a grid or waypoint search with sweeps) and a memory, and
 // a clock jump or the hour changed all ten heroines in one frame (25-34 ms). Once this tick has spent its share, the
 // rest change on the next frame (the tick then runs again right away).
 const double ChangeBudget=FPlatformTime::Seconds()+.002;int32 Changes=0;
 for(int32 I=1;I<S.Manifest.Characters.Num();++I){
  if(!S.Agents.IsValidIndex(I-1)||BusyWithPlayer(I))continue;
  const FString Id=OKStreetStableId(S.Manifest.Characters[I]);
  const int32 Rel=OKStreetRelationIndex(S.Store,Id,S.Manifest.TalkBudget,true);if(!S.Store.Relations.IsValidIndex(Rel))continue;
  auto& R=S.Store.Relations[Rel];
  int32 Index=INDEX_NONE;const FOKStreetPlanBlock* Block=BlockNow(I,Minute,&Index);const int32 PlanIndex=Index;
  FOKStreetPlanBlock Urgent;
  if(const auto* U=Urgents.Find(I)){Urgent=U->Value;Block=&Urgent;Index=U->Key;}
  // A class or shift somewhere else next: she sets out in time for it, by the way there at the outing's pace (the way
  // 1.3 times the straight line, 4 m a game minute) and ten minutes more. 刻晴 left the dorm at her 09:00 class's start
  // and walked into it at 10:43, the campus 284 m away (round 14, 2026-11-15). Not from a class, shift or promise, nor
  // from a meal she has not eaten yet (taken away, the hunger rule put her back at the table each tick).
  else if(const auto* Plan=S.Plans.Find(I);Plan&&!OKStreetFixedBlock(Block)){
   // Set out already: that stays until it starts. Arrived (or placed there, far from him) the way left is short and the
   // lead with it; taken back, actor 3 was placed at the dorm and at the cafe each tick, 13:27-13:31 (round 14 nh1115v).
   // Before the meal check: setting out clears what she ate, and her breakfast took her back each tick (08:25-08:28 w).
   const int32 Was=S.PlanBlock.FindRef(I,INDEX_NONE);
   if(Plan->IsValidIndex(Was)&&(*Plan)[Was].Start>Minute&&(*Plan)[Was].Start<=Minute+150&&((*Plan)[Was].Kind==TEXT("class")||(*Plan)[Was].Kind==TEXT("work"))){Block=&(*Plan)[Was];Index=Was;}
   else if(!(Block&&Block->Kind==TEXT("meal")&&!S.PlanEaten.Contains(I)))for(int32 K=0;K<Plan->Num();++K){const FOKStreetPlanBlock& Next=(*Plan)[K];
    if(Next.Start<=Minute||Next.Start>Minute+150)continue;
    if(Next.Kind!=TEXT("class")&&Next.Kind!=TEXT("work"))continue;
    const FOKStreetPlace* To=OKStreetFindPlace(Next.Place);if(!To||To->Door.IsNearlyZero()||(Block&&Block->Place==Next.Place))break;
    const FVector& At=S.Agents[I-1].Position;if(OKStreetInsidePlace(*To,At))break;
    const int32 Lead=FMath::CeilToInt(FVector::Dist2D(At,To->Door)/100.f*1.3f/OKStreetOutingWalkMPerMin)+10;
    if(Minute>=Next.Start-Lead){Block=&Next;Index=K;}
    break;}}
  const int32 Previous=S.PlanBlock.FindRef(I,INDEX_NONE);
  // Nothing recorded yet: the day (or the game) just started, she is put where her block is. A gap in her plan
  // (INDEX_NONE recorded: no block then) is not a start; from it she walks on like from any block.
  bool Fresh=!S.PlanBlock.Contains(I);
  // She was with him when the game was saved: back where she was, not where her plan puts her (R3-238). Walking or out
  // with him she follows him again; otherwise she waits there for him a while (the rules: places.rs resume_with_him).
  if(Fresh&&!S.ResumeWithHim.IsEmpty())if(const FOKStreetStore::FWithHim* W=S.ResumeWithHim.Find(Id);W&&W->Mode!=TEXT("near")){
   auto Ask=OKRulesRequest(TEXT("resume_with_him"));Ask->SetStringField(TEXT("mode"),W->Mode);Ask->SetBoolField(TEXT("fixed"),OKStreetFixedBlock(Block));
   Ask->SetStringField(TEXT("kind"),Block?Block->Kind:FString());Ask->SetNumberField(TEXT("minute"),Minute);
   const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Ask);
   if(Out&&Out->GetBoolField(TEXT("keep"))){auto& A=S.Agents[I-1];
    A.Position=W->Spot;S.Rotations[I]=FRotator(0,W->Yaw,0);A.Held=true;S.ScheduleHeld.Add(I);S.PendingMoves.Remove(I);S.Commutes.Remove(I);
    // Her plan's block, not an urgent one (hungry: the cafeteria): that is still to come and waits like any change. Taken
    // as hers already, 惠惠 "ate at the cafeteria" on the spot, standing by him in the aquarium (R3-272).
    S.PlanBlock.Add(I,PlanIndex);S.PlanBlockSince.Add(I,Minute);S.WaitsForHim.Add(I,Now+int64(Out->GetNumberField(TEXT("wait_minutes"))));
    // The first who walked with him walks with him again; the others who followed him join the group again (R3-252).
    if(Out->GetBoolField(TEXT("follow"))){if(S.ResumeFollow==INDEX_NONE)S.ResumeFollow=I;else S.ResumeParty.AddUnique(I);S.ResumeFollowUntil=FPlatformTime::Seconds()+30;}
    else if(W->Mode==TEXT("party")){S.ResumeParty.AddUnique(I);S.ResumeFollowUntil=FPlatformTime::Seconds()+30;}
    UE_LOG(LogTemp,Display,TEXT("Street load: actor %d was with him (%s), put back at %s"),I,*W->Mode,*W->Spot.ToCompactString());
    S.ResumeWithHim.Remove(Id);continue;}
   UE_LOG(LogTemp,Display,TEXT("Street load: actor %d was with him (%s), her %s block takes her"),I,*W->Mode,Block?*Block->Kind:TEXT("-"));
   S.ResumeWithHim.Remove(Id);}
  if((Fresh||Index!=Previous)&&Changes>0&&FPlatformTime::Seconds()>ChangeBudget){S.ScheduleTickAt=0;continue;} // her change waits for the next frame
  // In his sight when the game was saved, not with him (R2-02, SaveCalendar "near"): back where she stood, and from
  // there her block takes her like a block change he sees (she walks to it), not put at its place. With no block now
  // (a gap in her plan: the cafe closed at 22:00) she is put back too and roams from there -- out of the place's door
  // first, walked, since he is by her. Put back only with a block, Lan roamed off from where the load had put her and
  // was 233 m away (R2-02 live check, 2026-12-17). After the frame budget: put back and then deferred, the next frame
  // saw her fresh again and put her at her block's place.
  if(Fresh)if(const FOKStreetStore::FWithHim* W=S.ResumeWithHim.Find(Id);W&&W->Mode==TEXT("near")){
   S.Agents[I-1].Position=W->Spot;S.Rotations[I]=FRotator(0,W->Yaw,0);S.PendingMoves.Remove(I);S.Commutes.Remove(I);if(Block)Fresh=false;
   UE_LOG(LogTemp,Display,TEXT("Street load: actor %d was in his sight, put back at %s; %s from there"),I,*W->Spot.ToCompactString(),Block?*FString::Printf(TEXT("her %s block"),*Block->Kind):TEXT("no block now, she roams"));
   S.ResumeWithHim.Remove(Id);}
  // Walked home by him (Outing.inl): in for the rest of that block. A class, shift or the night still takes her, and so
  // does a meeting with him that starts after she got home; the one she came home from does not (R6-102).
  if(const FIntPoint* Home=S.HomeAfterWalk.Find(I)){
   if(Home->Y<=OKStreetMindNow(S))S.HomeAfterWalk.Remove(I);
   else if(!Fresh&&Index!=Previous&&(!OKStreetFixedBlock(Block)||Block->Kind==TEXT("promise")&&OKStreetMindNow(S)-Minute+Block->Start<=Home->X))continue;}
  // She wrote him where she is ("at the bookstore out of the rain, a bit bored"): she waits there a while for him, not
  // off home nine seconds later (R3-230); a class, shift, promise or the night still takes her.
  if(!Fresh&&Index!=Previous&&S.WaitsForHim.FindRef(I,0)>OKStreetMindNow(S)&&!OKStreetFixedBlock(Block)){
   static TMap<int32,int32> Told;if(Told.FindRef(I,-2)!=Index){Told.Add(I,Index);UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d stays where she wrote him from (%s waits) until %02d:%02d"),I,Block?*Block->Kind:TEXT("-"),int32(S.WaitsForHim[I]%1440)/60,int32(S.WaitsForHim[I]%60));}
   continue;}
  if(Fresh||Index!=Previous){QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_ScheduleBlockChange);++Changes;
   // Leaving a work block: her wage for the hours.
   if(const auto* Plan=S.Plans.Find(I))if(Plan->IsValidIndex(Previous)&&(*Plan)[Previous].Kind==TEXT("work")){QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_BlockPay);
    const auto& W=(*Plan)[Previous];const int32 Wage=HerWage(W);const int32 Pay=HerShiftPay(I,W,Wage,Minute);
    {QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_BlockPayNet);if(R.Cash>=0)R.Cash+=OKRulesNetPay(S,Pay,float(Pay)/float(FMath::Max(1,Wage))/176.f);}
    QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_BlockPayObserve);MindObserve(I,TEXT("shared_shift"),OKMsg(TEXT("ui.schedule.worked_part_time"), {{TEXT("place"), OKStreetFindPlace(W.Place)?OKStreetFindPlace(W.Place)->Name:*W.Place}, {TEXT("hours"), (W.End-W.Start)/60}, {TEXT("pay"), Pay}}),W.Place,0.2f);}
   if(Block&&Index>=0&&Block->Start>Minute)UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d sets out %d min early for her %02d:%02d %s at %s"),I,Block->Start-Minute,Block->Start/60,Block->Start%60,*Block->Kind,*Block->Place);
   S.PlanBlock.Add(I,Index);S.PlanBlockSince.Add(I,Minute);S.PlanEaten.Remove(I);
   auto& A=S.Agents[I-1];
   // Seen by him: within 40 m of him, or the one his auto-approach is going to (R2-01). Placed out of his sight while he
   // walked after her, 洛天依 was put in the dorm and then in the restaurant, and the approach turned after each spot: 97
   // game minutes, 239 m short (R2 segment 9). The girl he is after walks to her next block, late or not; once he stops
   // approaching her the 40 m rule is back.
   const bool Sought=S.NavGirl==I&&!S.NavPointActive;
   const bool Seen=FVector::Dist2D(A.Position,S.Male)<4000||Sought;
   // Nowhere in particular (the street): let go to roam. Inside a place she first goes out of its door (she stayed in the
   // closed library and the restaurant for hours, roaming inside them).
   if(!Block||Block->Place.IsEmpty()){
    const FOKStreetPlace* In=OKStreetFindPlace(PlaceHere(A.Position));
    if(In&&!In->Rooms.IsEmpty()&&S.ScheduleHeld.Contains(I)){
     if(Seen){QueueHeroineWalk(I,A.Position,In->Door,true,false,FVector::ZeroVector,In->Door,0,In->Id);continue;} // routed a slice a frame
     A.Position=In->Door;S.PendingMoves.Remove(I);}
    if(S.ScheduleHeld.Contains(I)){A.Held=false;S.ScheduleHeld.Remove(I);S.Commutes.Remove(I);}S.PendingMoves.Remove(I);continue;}
   FString Why;FOKStreetPlanBlock Alt;
   QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_BlockPlace);
   // The block the day changed is a fact of hers, not just a plan overwritten: 克拉拉 said at noon she would draw in the
   // park, could not get there in time, stayed at the cafeteria, and asked where she had drawn said the park (R2-04,
   // observation 16). Need: the walk in minutes (-1: the place was closed).
   auto PlanChanged=[&](const FOKStreetPlanBlock& Was,const FOKStreetPlanBlock& To,int32 Need){
    if(Was.Place.IsEmpty()||Was.Place==To.Place)return;
    const FOKStreetPlace* From=OKStreetFindPlace(Was.Place);const FOKStreetPlace* Into=OKStreetFindPlace(To.Place);
    const FString FromName=From?FString(From->Name):Was.Place;
    MindRemember(I,TEXT("plan_changed"),OKMsg(TEXT("ui.memory.plan_changed"),{{TEXT("start"),FString::Printf(TEXT("%02d:%02d"),Was.Start/60%24,Was.Start%60)},{TEXT("from"),FromName},
     {TEXT("why"),Need<0?TEXT("closed"):TEXT("far")},{TEXT("minutes"),FMath::Max(Need,0)},{TEXT("to"),Into?FString(Into->Name):To.Place}}),To.Place,0.4f);
    S.PlanWas.FindOrAdd(I).Add(Was.Start,FromName);};
   if(PlaceClosedNow(Block->Place,Why)&&Block->Kind!=TEXT("sleep")&&Block->Kind!=TEXT("rest")){ // closed: the nearest open place like it, else home (plan.rs plan_alternative)
    auto Request=OKRulesRequest(TEXT("plan_alternative"));Request->SetObjectField(TEXT("block"),OKRulesBlockJson(*Block));Request->SetObjectField(TEXT("doors"),OKRulesDoors());
    Request->SetArrayField(TEXT("from"),{MakeShared<FJsonValueNumber>(A.Position.X),MakeShared<FJsonValueNumber>(A.Position.Y)});
    {const FDateTime T=StreetNow();Request->SetNumberField(TEXT("hours"),T.GetHour()+T.GetMinute()/60.0);Request->SetNumberField(TEXT("weekday"),int32(T.GetDayOfWeek()));}
    Request->SetStringField(TEXT("home"),OKStreetProfileString(S.MindProfiles.FindRef(Id),nullptr,TEXT("home_place_id")));
    TSharedPtr<FJsonObject> Answer;{QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_PlanAlternative);Answer=OKRulesEval(S,Request);}if(!Answer)continue;Alt=OKRulesReadBlock(*Answer->GetObjectField(TEXT("block")));
    UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d finds %s closed, goes to %s (%s) instead"),I,*Block->Place,*Alt.Place,*Alt.Kind);
    PlanChanged(*Block,Alt,-1);
    if(auto* Plan=S.Plans.Find(I);Plan&&Plan->IsValidIndex(Index)){(*Plan)[Index]=Alt;Block=&(*Plan)[Index];}else Block=&Alt;}
   // Walked (seen by him): too far to get there before the block ends, a meal at the nearest place she eats at and
   // anything else where she is (plan.rs plan_reachable). Out of his sight she is simply there.
   else if(!Fresh&&Seen&&!OKStreetFixedBlock(Block)){
    auto Request=OKRulesRequest(TEXT("plan_reachable"));Request->SetObjectField(TEXT("block"),OKRulesBlockJson(*Block));Request->SetObjectField(TEXT("doors"),OKRulesDoors());
    Request->SetArrayField(TEXT("from"),{MakeShared<FJsonValueNumber>(A.Position.X),MakeShared<FJsonValueNumber>(A.Position.Y)});
    {const FDateTime T=StreetNow();Request->SetNumberField(TEXT("hours"),T.GetHour()+T.GetMinute()/60.0);Request->SetNumberField(TEXT("weekday"),int32(T.GetDayOfWeek()));}
    Request->SetNumberField(TEXT("minute"),Minute);Request->SetStringField(TEXT("here"),PlaceHere(A.Position));Request->SetNumberField(TEXT("pace"),OKStreetOutingWalkMPerMin);
    Request->SetStringField(TEXT("home"),OKStreetProfileString(S.MindProfiles.FindRef(Id),nullptr,TEXT("home_place_id")));
    if(const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request);Answer&&Answer->GetBoolField(TEXT("changed"))){
     Alt=OKRulesReadBlock(*Answer->GetObjectField(TEXT("block")));
     UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d cannot reach %s before %02d:%02d, %s at %s instead (%d min away)"),I,*Block->Place,Block->End/60%24,Block->End%60,*Alt.Kind,*Alt.Place,int32(Answer->GetNumberField(TEXT("minutes"))));
     PlanChanged(*Block,Alt,Answer->HasField(TEXT("need"))?int32(Answer->GetNumberField(TEXT("need"))):0);
     if(auto* Plan=S.Plans.Find(I);Plan&&Plan->IsValidIndex(Index)){(*Plan)[Index]=Alt;Block=&(*Plan)[Index];}else Block=&Alt;}}
   // Her own day, block by block, is hers to remember (with its time); meal, work, errand and social write their own.
   if(Block->Kind!=TEXT("meal")&&Block->Kind!=TEXT("work")&&Block->Kind!=TEXT("errand")&&Block->Kind!=TEXT("social")){
    const FOKStreetPlace* P=OKStreetFindPlace(Block->Place);
    MindRemember(I,TEXT("life"),OKMsg(TEXT("ui.memory.life_block"),{{TEXT("kind"),Block->Kind},{TEXT("place"),P?FString(P->Name):Block->Place},{TEXT("activity"),Block->Activity},
     {TEXT("has_activity"),Block->Activity.IsEmpty()||Block->Kind!=TEXT("class")?TEXT("no"):TEXT("yes")},{TEXT("start"),FString::Printf(TEXT("%02d:%02d"),Block->Start/60%24,Block->Start%60)},{TEXT("end"),FString::Printf(TEXT("%02d:%02d"),Block->End/60%24,Block->End%60)}}),Block->Place,0.1f);}
   float Yaw=0;const FVector Spot=SpotFor(I,Block->Place,Block->Kind==TEXT("class")&&!Block->Activity.IsEmpty()?Block->Activity:Block->Kind,Yaw);
   UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d %02d:%02d %s at %s (%s, %.0f from him)"),I,Minute/60,Minute%60,*Block->Kind,*Block->Place,!Fresh&&Seen?(Sought&&FVector::Dist2D(A.Position,S.Male)>=4000?TEXT("walks, he is after her"):TEXT("walks")):TEXT("placed"),FVector::Dist2D(A.Position,S.Male));
   A.Held=true;S.ScheduleHeld.Add(I);
   // Seen by him: she walks there. Out of sight: she is simply there (plan §6.3).
   // An upper floor: she walks to the building's door, then goes up (no walking through floors).
   const auto* Dest=OKStreetFindPlace(Block->Place);const bool Upstairs=OKStreetUpstairs(Spot)&&Dest;
   // The day's first block (the game just started) puts her there directly too: no crowd leaving at once.
   if(!Fresh&&Seen){QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_BlockQueueWalk);QueueHeroineWalk(I,A.Position,Upstairs?Dest->Door:Spot,false,Upstairs,Spot,Spot,Yaw,Block->Place);continue;} // routed a slice a frame
   S.PendingMoves.Remove(I);
   A.Position=Spot;S.Rotations[I]=FRotator(0,Yaw,0);S.Commutes.Remove(I);
   if(Block->Kind==TEXT("class")||Block->Kind==TEXT("study"))UE_LOG(LogTemp,Display,TEXT("Street %s: actor %d at %s %s z=%.0f"),*Block->Kind,I,*Block->Place,*Block->Activity,Spot.Z);
  }
  // Walking along her route: advanced every frame by TickCommutes (a 0.5 s step here made her walk-stop-walk).
  if(S.Commutes.Contains(I)||S.PendingMoves.Contains(I))continue; // still walking there, or her way still being routed
  // At a meal: she orders what she likes within her budget and pays for it (plan §6.2 自主消費).
  // Only there: put back beside him in the park after a load, her lunch at the department store fed her where she stood.
  if(Block&&Block->Kind==TEXT("meal")&&!S.PlanEaten.Contains(I)&&!Block->Place.IsEmpty()&&PlaceHere(S.Agents[I-1].Position)==Block->Place){
   S.PlanEaten.Add(I);
   auto Request=OKRulesRelationRequest(TEXT("plan_meal"),R,S.MindProfiles.FindRef(Id));Request->SetStringField(TEXT("place"),Block->Place);Request->SetNumberField(TEXT("month"),StreetNow().GetMonth());
   Request->SetNumberField(TEXT("budget"),Block->Budget);Request->SetNumberField(TEXT("seed"),int32(Now)+I);
   if(const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request);Answer&&Answer->HasField(TEXT("item"))){
    OKRulesPatchRelation(R,*Answer->GetObjectField(TEXT("relation")));
    MindObserve(I,TEXT("meal"),OKMsg(TEXT("ui.schedule.ate_at_place"), {{TEXT("place"), OKStreetFindPlace(Block->Place)?OKStreetFindPlace(Block->Place)->Name:*Block->Place}, {TEXT("food"), *Answer->GetStringField(TEXT("name"))}, {TEXT("price"), int32(Answer->GetNumberField(TEXT("price")))}}),Block->Place,0.15f);
   }
  }
 }
}

// For the stats panel: today's plan with the current block marked.
FString AOKStreetSocialScene::PlanText(int32 I) const{
 const auto* Plan=State->Plans.Find(I);if(!Plan)return FString();
 const int32 Minute=int32(OKStreetMindNow(*State)%1440);TArray<FString> Parts;
 for(const auto& B:*Plan){const auto* P=OKStreetFindPlace(B.Place);Parts.Add(FString::Printf(TEXT("%s%02d:%02d %s@%s"),Minute>=B.Start&&Minute<B.End?TEXT("▶"):TEXT(""),B.Start/60,B.Start%60,*B.Kind,P?P->Name:OKT(TEXT("ui.etiquette.street_location"))));}
 return OKT(TEXT("ui.schedule.today_schedule_label"))+FString::Join(Parts,OKT(TEXT("ui.bank.list_separator")));
}

// Commutes move every frame at walking speed, so she walks continuously from place to place.
// A heroine's walk: on the same floor its grid route is searched a slice a frame (TickRouteJobs), so ten heroines changing
// blocks at once, or one route through streets not searched before (a physics test per new cell), no longer hold a frame
// 20-37 ms. Another floor takes the waypoint graph at once (PlaceRoute does the same). Asked again before it is done,
// the newer walk replaces the older.
// Destroying a prop actor costs ~1.6 ms (its components unregistered, render and physics state torn down): six props of
// a pose ending in one frame held it 10 ms. Hidden at once, they go a few a frame, within 1 ms.
void AOKStreetSocialScene::DestroyLater(AActor* Actor){
 if(!IsValid(Actor))return;
 Actor->SetActorHiddenInGame(true);Actor->SetActorEnableCollision(false);Actor->SetActorTickEnabled(false);
 if(State)State->DestroyQueue.Add(Actor);else Actor->Destroy();
}
void AOKStreetSocialScene::TickDestroyQueue(){
 if(!State)return;auto& Q=State->DestroyQueue;const double Deadline=FPlatformTime::Seconds()+0.001;
 while(!Q.IsEmpty()){AActor* Actor=Q[0].Get();Q.RemoveAt(0);
  // One that took long (6 props took 10 ms before this queue; one alone took 10 ms in Sched34E): which, and how big.
  if(IsValid(Actor)){const double T0=FPlatformTime::Seconds();const FString Name=Actor->GetName();const int32 Parts=Actor->GetComponents().Num();Actor->Destroy();
   const double Ms=(FPlatformTime::Seconds()-T0)*1000.0;if(Ms>3.0)UE_LOG(LogTemp,Display,TEXT("Street destroy slow: %s (%d components) %.1f ms"),*Name,Parts,Ms);}
  if(FPlatformTime::Seconds()>Deadline)break;}
}
void AOKStreetSocialScene::QueueHeroineWalk(int32 I,const FVector& From,const FVector& To,bool Leave,bool HasFinal,const FVector& Final,const FVector& Fallback,float Yaw,const FString& Place){
 auto& S=*State;FOKStreetPendingMove Move;Move.Leave=Leave;Move.HasFinal=HasFinal;Move.Final=Final;Move.Fallback=Fallback;Move.Yaw=Yaw;Move.Place=Place;
 S.PendingMoves.Remove(I);S.StairHops.Remove(I);
 // A shop whose floors only its stairs join (landings "stairN", no lift): she walks to the landing on her floor, comes
 // out on the other floor's and walks on from there. She used to walk to its door and be put on her seat upstairs, and
 // down from it there was no way at all (2026-11-16, the shops given stairs). Down first when she is upstairs in one;
 // then up from the 1F landing of the one she is going to.
 {const FVector Goal=HasFinal?Final:To;
  const FOKStreetPlace* FromShop=OKStreetStairShop(From);const int32 FromF=FromShop?OKStreetPlaceFloor(*FromShop,From):0;
  const FOKStreetPlace* ToShop=OKStreetStairShop(Goal);const int32 ToF=ToShop?OKStreetPlaceFloor(*ToShop,Goal):0;
  const bool Same=FromShop&&FromShop==ToShop&&FromF==ToF;
  const FOKStreetModelAnchor* At=nullptr;const FOKStreetModelAnchor* Out=nullptr;int32 OutF=0;
  if(FromShop&&FromF>1&&!Same){OutF=FromShop==ToShop&&ToF>0?ToF:1;At=OKStreetStairLanding(*FromShop,FromF,From);Out=At?OKStreetStairLanding(*FromShop,OutF,At->Position):nullptr;}
  else if(ToShop&&ToF>1&&!Same){OutF=ToF;Out=OKStreetStairLanding(*ToShop,ToF,Goal);At=Out?OKStreetStairLanding(*ToShop,FromShop==ToShop&&FromF>0?FromF:1,Out->Position):nullptr;}
  if(At&&Out){
   // Out on her goal's floor: on to the goal itself (the schedule's walk goes to the shop's door, her seat upstairs its Final).
   const FVector ThenTo=ToShop&&OKStreetPlaceFloor(*ToShop,Out->Position)==ToF&&OKStreetInsidePlace(*ToShop,Out->Position)?Goal:To;
   UE_LOG(LogTemp,Display,TEXT("Street stairs: actor %d takes the stairs at %s to %dF (%s)"),I,*At->Name,OutF,*Place);
   if(FVector::Dist2D(From,At->Position)<60.f&&FMath::Abs(From.Z-At->Position.Z)<100.f){ // at the landing already: up (or down) now
    if(S.Agents.IsValidIndex(I-1))S.Agents[I-1].Position=Out->Position;
    QueueHeroineWalk(I,Out->Position,ThenTo,Leave,HasFinal,Final,Fallback,Yaw,Place);return;}
   QueueHeroineWalk(I,From,At->Position,false,false,At->Position,Fallback,Yaw,Place);
   // Still on her way to it (not put at her spot because no way was found): the rest when she gets there (TickCommutes).
   if(S.Commutes.Contains(I)||S.PendingMoves.Contains(I)||S.NpcLifts.Contains(I)){
    FOKStreetStairHop Hop;Hop.At=At->Position;Hop.Landing=Out->Position;Hop.To=ThenTo;Hop.Then=Move;S.StairHops.Add(I,MoveTemp(Hop));}
   return;}}
 if(FMath::Abs(From.Z-To.Z)>=150.f){TArray<FVector> Path=PlaceRouteWaypoints(From,To);
  // Upstairs with no route down (雷电将军 on the department store's 8F, 1.3 m from him, off to the park): she was put in
  // the park at once, gone before his eyes (R6-101). Seen by him, she rides the lift down to the door, then walks on.
  if(Path.Num()<2&&!Leave&&OKStreetUpstairs(From)){const FString Here=PlaceHere(From);
   if(const FOKStreetPlace* P=Here.IsEmpty()?nullptr:OKStreetFindPlace(Here);P&&FMath::Abs(P->Door.Z-From.Z)>100.f&&StartNpcLift(I,P->Door,Here)){
    auto& L=S.NpcLifts[I];L.Onward=true;L.OnTo=To;L.OnHasFinal=HasFinal;L.OnFinal=Final;L.OnFallback=Fallback;L.OnYaw=Yaw;L.OnPlace=Place;
    UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d rides down from %s before walking to %s"),I,*Here,*Place);return;}}
  FinishHeroineWalk(I,Move,MoveTemp(Path));return;}
 Move.Search=MakeShared<FOKStreetGridSearch>();Move.Search->From=From;Move.Search->To=To;
 S.PendingMoves.Add(I,MoveTemp(Move));
}
// What a found (or missing) route does, as the schedule did when it searched in place.
void AOKStreetSocialScene::FinishHeroineWalk(int32 I,const FOKStreetPendingMove& Move,TArray<FVector>&& Path){
 auto& S=*State;if(!S.Agents.IsValidIndex(I-1))return;auto& A=S.Agents[I-1];
 // Taken by him (a talk, a call, an elevator) while it was being routed: the walk is dropped like a commute.
 if(BusyWithPlayer(I)||S.LiftWalks.Contains(I)||S.LiftPins.Contains(I)){UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d is taken (with him or a lift); the walk to %s is dropped"),I,*Move.Place);return;}
 // Waiting for him (she said so, or wrote him where she is): a walk routed before she said it does not take her off.
 // 三月七 said "I'll wait here" and the route found a moment later walked her out of the library (R6-121).
 if(S.WaitsForHim.FindRef(I,0)>OKStreetMindNow(S)){int32 Ix=INDEX_NONE;
  if(!OKStreetFixedBlock(BlockNow(I,int32(OKStreetMindNow(S)%1440),&Ix))){UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d waits for him; the walk to %s is dropped"),I,*Move.Place);return;}}
 if(Path.Num()>=2){
  S.Commutes.Add(I,MoveTemp(Path));
  if(Move.Leave){S.CommuteFinal.Remove(I);S.ReleaseAtDoor.Add(I);UE_LOG(LogTemp,Display,TEXT("Street plan: actor %d leaves %s for the street"),I,*Move.Place);}
  else if(Move.HasFinal)S.CommuteFinal.Add(I,Move.Final);else S.CommuteFinal.Remove(I);
  return;
 }
 S.StairHops.Remove(I); // no way to the stairs: put at her spot, as any walk without a way
 if(Move.Leave){A.Position=Move.Fallback;if(S.ScheduleHeld.Contains(I)){A.Held=false;S.ScheduleHeld.Remove(I);S.Commutes.Remove(I);}
  else A.Held=false; // off her street walk inside a place (Tick): at the door, the street walk again
  return;}
 A.Position=Move.Fallback;S.Rotations[I]=FRotator(0,Move.Yaw,0);S.Commutes.Remove(I);
}
// The pending walks' route searches, 2 ms a frame between them; each that is done starts its walk.
void AOKStreetSocialScene::TickRouteJobs(){
 auto& S=*State;if(S.PendingMoves.IsEmpty())return;
 const double Deadline=FPlatformTime::Seconds()+.002;TArray<int32> Done;
 for(auto& Pair:S.PendingMoves){
  if(FPlatformTime::Seconds()>Deadline)break;
  auto& Search=*Pair.Value.Search;
  if(!GridSearchStep(Search,Deadline))continue;
  Done.Add(Pair.Key);
 }
 for(const int32 I:Done){
  FOKStreetPendingMove Move=S.PendingMoves.FindAndRemoveChecked(I);
  TArray<FVector> Path=MoveTemp(Move.Search->Route);
  // No way on the grid: the waypoint graph, as PlaceRoute falls back to.
  if(Path.Num()<2)Path=PlaceRouteWaypoints(Move.Search->From,Move.Search->To);
  FinishHeroineWalk(I,Move,MoveTemp(Path));
 }
}

void AOKStreetSocialScene::TickCommutes(float Dt){
 auto& S=*State;Dt=FMath::Min(Dt,.05f);
 // Called out to on her own route and he did not come to talk: she walks on (a talk or a walk with him holds her itself).
 for(auto It=S.CalledHeld.CreateIterator();It;++It){const int32 G=It.Key();
  if(SceneTime()<It.Value()){if(S.Agents.IsValidIndex(G-1)&&S.Target!=G&&S.Companion!=G)S.Agents[G-1].Held=true;continue;} // still waiting for him
  if(S.Target!=G&&S.Companion!=G&&S.Agents.IsValidIndex(G-1)){S.Agents[G-1].Held=false;UE_LOG(LogTemp,Display,TEXT("Street call: actor %d waited for him and walks on"),G);}It.RemoveCurrent();}
 // Waited for him while the cast loaded and the 12 s after it are over: her own hold comes back (攻略 R2 #15).
 for(auto It=S.TalkWaitAfter.CreateIterator();It;++It){const int32 G=It.Key();if(SceneTime()<It.Value())continue;
  if(S.Target!=G&&S.Companion!=G&&S.Agents.IsValidIndex(G-1)){if(const bool* Was=S.TalkWaitWasHeld.Find(G))S.Agents[G-1].Held=*Was;
   UE_LOG(LogTemp,Display,TEXT("Street talk wait: actor %d waited for him and goes on with her day"),G);}
  S.TalkWaitWasHeld.Remove(G);It.RemoveCurrent();}
 TArray<int32> Done;
 for(auto& Pair:S.Commutes){
  const int32 I=Pair.Key;TArray<FVector>& Path=Pair.Value;if(!S.Agents.IsValidIndex(I-1)){Done.Add(I);continue;}
  auto& A=S.Agents[I-1];
  // She noticed him coming up to her: she waits a moment before walking on.
  if(const double* Until=S.CommutePausedUntil.Find(I)){if(SceneTime()<*Until)continue;S.CommutePausedUntil.Remove(I);}
  while(Path.Num()>1&&FVector::Dist2D(A.Position,Path[1])<15)Path.RemoveAt(0);
  if(Path.Num()<2){Done.Add(I);continue;}
  const FVector Delta=Path[1]-A.Position;const FVector Step=Delta.GetSafeNormal2D()*FMath::Min(float(Delta.Size2D()),OKStreetWalkSpeed*Dt);
  A.Position+=Step;A.Position.Z=Path[1].Z;S.Rotations[I]=OKStreetFacingMovement(Step,S.Rotations[I]);
 }
 for(const int32 I:Done){S.Commutes.Remove(I);
  // At a shop's stair landing (QueueHeroineWalk): out on the other floor's, and on with the rest of her walk.
  if(const FOKStreetStairHop* Hop=S.StairHops.Find(I)){const FOKStreetStairHop H=*Hop;S.StairHops.Remove(I);
   if(S.Agents.IsValidIndex(I-1)&&FVector::Dist2D(S.Agents[I-1].Position,H.At)<150.f&&FMath::Abs(S.Agents[I-1].Position.Z-H.At.Z)<100.f){
    S.Agents[I-1].Position=H.Landing;UE_LOG(LogTemp,Display,TEXT("Street stairs: actor %d up/down the stairs, z %.0f -> %.0f"),I,H.At.Z,H.Landing.Z);
    QueueHeroineWalk(I,H.Landing,H.To,H.Then.Leave,H.Then.HasFinal,H.Then.Final,H.Then.Fallback,H.Then.Yaw,H.Then.Place);continue;}}
  if(S.ReleaseAtDoor.Remove(I)&&S.Agents.IsValidIndex(I-1)){S.Agents[I-1].Held=false;S.ScheduleHeld.Remove(I);}if(const FVector* F=S.CommuteFinal.Find(I)){QUICK_SCOPE_CYCLE_COUNTER(STAT_Street_CommuteLift);if(S.Agents.IsValidIndex(I-1)&&!StartNpcLift(I,*F))S.Agents[I-1].Position=*F;S.CommuteFinal.Remove(I);}} // seen: up by lift (Life.inl)
}
