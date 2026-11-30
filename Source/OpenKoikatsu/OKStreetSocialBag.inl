// His bag (ok-rules bag.rs; user 2026-11-29: what he buys has to be usable, without a needs system): the list of what he
// carries, each with what he can do with it here — eat or drink it, feed the cat café's cats, ride his bike. The rules
// say what can be done and what it changes; this shows the list under the wallet line and applies the answer (items out
// of the bag, his record in ext, riding on or off). Riding makes his walking twice as fast outdoors; walking into a
// place he leaves the bike at its door (TickPlaceClosing). There is no bike model: the button says so.

// What is in the bag and whether he is indoors, for the rules.
TSharedRef<FJsonObject> AOKStreetSocialScene::BagRequest(const TCHAR* Rule) const{
 const auto& S=*State;auto R=OKRulesRequest(Rule);OKRulesPutExt(S,R);
 TArray<TSharedPtr<FJsonValue>> Bag;for(const FString& Id:S.Store.Inventory)Bag.Add(MakeShared<FJsonValueString>(Id));R->SetArrayField(TEXT("bag"),Bag);
 R->SetStringField(TEXT("place"),PlaceHere(S.Male));R->SetNumberField(TEXT("day"),S.Store.CalendarDay);R->SetBoolField(TEXT("riding"),S.Riding);
 R->SetBoolField(TEXT("indoors"),IndoorsNow());
 return R;
}

void AOKStreetSocialScene::BuildBagRows(const TSharedRef<SVerticalBox>& Panel){
 auto& S=*State;if(S.Store.Inventory.IsEmpty()&&!S.Riding){S.BagOpen=false;return;}
 TWeakObjectPtr<AOKStreetSocialScene> Weak(this);
 auto Button=[&Weak](const FString& Text,TFunction<void()> Do,bool Enabled=true){return SNew(SButton).ButtonStyle(OKStreetGlassButton()).IsEnabled(Enabled).Text(FText::FromString(Text)).OnClicked_Lambda([Weak,Do](){if(Weak.IsValid())Do();return FReply::Handled();});};
 Panel->AddSlot().AutoHeight().Padding(2)[Button(OKMsg(S.BagOpen?TEXT("ui.bag.close_button"):TEXT("ui.bag.open_button"),{{TEXT("count"),S.Store.Inventory.Num()}}),[Weak](){Weak->State->BagOpen=!Weak->State->BagOpen;Weak->RefreshUI();})];
 if(!S.BagOpen)return;
 const TSharedPtr<FJsonObject> List=OKRulesEval(S,BagRequest(TEXT("bag_uses")));if(!List)return;
 const TArray<TSharedPtr<FJsonValue>>* Rows=nullptr;if(!List->TryGetArrayField(TEXT("rows"),Rows))return;
 for(const auto& V:*Rows){const TSharedPtr<FJsonObject> O=V->AsObject();if(!O)continue;
  // A row with no button says why it only sits in the bag: wrapped, its reason was cut at the panel edge.
  const TArray<TSharedPtr<FJsonValue>>* None=nullptr;
  if(!O->TryGetArrayField(TEXT("actions"),None)||None->IsEmpty()){Panel->AddSlot().AutoHeight().Padding(6,2)[SNew(STextBlock).AutoWrapText(true).Text(FText::FromString(O->GetStringField(TEXT("label"))))];continue;}
  auto Row=SNew(SWrapBox).UseAllottedSize(true);
  Row->AddSlot().Padding(4,2).VAlign(VAlign_Center)[SNew(STextBlock).Text(FText::FromString(O->GetStringField(TEXT("label"))))];
  const TArray<TSharedPtr<FJsonValue>>* Acts=nullptr;
  if(O->TryGetArrayField(TEXT("actions"),Acts))for(const auto& A:*Acts){const TSharedPtr<FJsonObject> X=A->AsObject();if(!X)continue;
   const FString Item=O->GetStringField(TEXT("item")),Act=X->GetStringField(TEXT("id"));const bool On=X->GetBoolField(TEXT("enabled"));
   FString Label=X->GetStringField(TEXT("label"));FString Why;if(!On&&X->TryGetStringField(TEXT("why"),Why)&&!Why.IsEmpty())Label+=TEXT("（")+Why+TEXT("）");
   Row->AddSlot().Padding(1)[Button(Label,[Weak,Item,Act](){Weak->UseBagItem(Item,Act);},On)];}
  Panel->AddSlot().AutoHeight().Padding(2,0)[Row];}
}

void AOKStreetSocialScene::UseBagItem(const FString& Item,const FString& Action){
 auto& S=*State;auto Request=BagRequest(TEXT("bag_use"));Request->SetStringField(TEXT("item"),Item);Request->SetStringField(TEXT("action"),Action);
 const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request);if(!Answer){UE_LOG(LogTemp,Warning,TEXT("Street bag: %s %s: no answer"),*Item,*Action);return;}
 const FString Notice=Answer->GetStringField(TEXT("notice"));
 if(Answer->GetBoolField(TEXT("ok"))){
  auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Answer);
  const TArray<TSharedPtr<FJsonValue>>* Out=nullptr;if(Answer->TryGetArrayField(TEXT("remove"),Out))for(const auto& V:*Out)Candidate.Inventory.RemoveSingle(V->AsString());
  if(!CommitStore(MoveTemp(Candidate)))return;FlushRulesEffects();
  bool Ride=S.Riding;if(Answer->TryGetBoolField(TEXT("riding"),Ride))S.Riding=Ride;
 }
 UE_LOG(LogTemp,Display,TEXT("Street bag: %s %s ok=%d riding=%d bag=%d: %s"),*Item,*Action,Answer->GetBoolField(TEXT("ok"))?1:0,S.Riding?1:0,S.Store.Inventory.Num(),*Notice);
 S.FreeTalkNotice=Notice;S.UiShopKey.Reset();RefreshUI();
}

// In a place's rooms, not an open-air one (the park, the beach, the playground are ridden through).
bool AOKStreetSocialScene::IndoorsNow() const{
 for(const auto& P:OKStreetPlaces())if(!P.Outdoor&&OKStreetInsidePlace(P,State->Male))return true;
 return false;
}

// Riding: twice his walking pace (the keys and walking to a place alike); never indoors (TickPlaceClosing parks it).
float AOKStreetSocialScene::BikeScale() const{return State->Riding?2.f:1.f;}
