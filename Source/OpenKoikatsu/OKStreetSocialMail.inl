// The post office (ok-rules mail.rs; coordinator 2026-12-01, the state plan's second cut): he posts a heroine he knows a
// postcard or a gift from his bag, and it reaches her the next day. The rules keep the letters in ext.mail and say what
// can be posted; this shows the post office's rows, the "on its way" line under his wallet, and at the day change hands
// each arrived one to her through the gift rules (shop.rs gift_offer / gift_settle, items_received), as if he had given
// it to her: no favor of its own here.

// The line of what is on its way (every place), and at the post office what he can post and to whom.
void AOKStreetSocialScene::BuildMailRows(const TSharedRef<SVerticalBox>& Panel){
 auto& S=*State;TWeakObjectPtr<AOKStreetSocialScene> Weak(this);
 auto Text=[](const FString& T){return SNew(STextBlock).AutoWrapText(true).Text(FText::FromString(T));};
 auto DateOf=[](int32 Day){const FDateTime T=OKStreetCalendarDateTime(Day,12.0);return OKMsg(TEXT("ui.mail.date"),{{TEXT("month"),T.GetMonth()},{TEXT("day"),T.GetDay()}});};
 TArray<FString> Rows,Delivered;
 {auto Ask=OKRulesRequest(TEXT("mail_pending"));OKRulesPutExt(S,Ask);Ask->SetNumberField(TEXT("day"),S.Store.CalendarDay);
  if(const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Ask)){const TArray<TSharedPtr<FJsonValue>>* List=nullptr;
   // What reached its girl today (ext.mail_delivered): said all day, not only by a notice the morning replaces.
   if(Out->TryGetArrayField(TEXT("delivered"),List))for(const auto& V:*List){const auto M=V->AsObject();if(M)Delivered.Add(OKMsg(TEXT("ui.mail.delivered_row"),{{TEXT("name"),M->GetStringField(TEXT("to_name"))},{TEXT("item_name"),M->GetStringField(TEXT("item_name"))}}));}
   List=nullptr;
   if(Out->TryGetArrayField(TEXT("pending"),List))for(const auto& V:*List){const auto M=V->AsObject();if(!M)continue;
    Rows.Add(OKMsg(TEXT("ui.mail.pending_row"),{{TEXT("name"),M->GetStringField(TEXT("to_name"))},{TEXT("item_name"),M->GetStringField(TEXT("item_name"))},{TEXT("date"),DateOf(int32(M->GetNumberField(TEXT("arrive_day"))))}}));}}}
 const bool Post=S.ShopPlace==TEXT("post");
 if(!Delivered.IsEmpty())Panel->AddSlot().AutoHeight().Padding(2)[Text(OKMsg(TEXT("ui.mail.delivered_line"),{{TEXT("rows"),FString::Join(Delivered,TEXT("；"))}}))];
 if(!Rows.IsEmpty()&&!Post)Panel->AddSlot().AutoHeight().Padding(2)[Text(OKMsg(TEXT("ui.mail.panel_line"),{{TEXT("rows"),FString::Join(Rows,TEXT("；"))}}))];
 if(!Post)return;
 auto Button=[&Weak](const FString& Label,TFunction<void()> Do,bool Enabled){return SNew(SButton).ButtonStyle(OKStreetGlassButton()).IsEnabled(Enabled).Text(FText::FromString(Label)).OnClicked_Lambda([Weak,Do](){if(Weak.IsValid())Do();return FReply::Handled();});};
 Panel->AddSlot().AutoHeight().Padding(2,8,2,2)[SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",14)).Text(FText::FromString(OKT(TEXT("ui.mail.section_title"))))];
 // Who he can post to: a heroine he knows (friend or closer); the rules say the same of a stranger.
 TArray<int32> Known;
 for(int32 I=1;I<S.Manifest.Characters.Num()&&I<OKStreetCastCount;++I){
  const FOKStreetRelation R=OKStreetViewRelation(S.Store,OKStreetStableId(S.Manifest.Characters[I]),S.Manifest.TalkBudget);
  if(R.Stage!=TEXT("stranger"))Known.Add(I);}
 const TSharedPtr<FJsonObject> Can=OKRulesEval(S,BagRequest(TEXT("mail_postable")));
 const TArray<TSharedPtr<FJsonValue>>* Items=nullptr;
 if(!Can||!Can->TryGetArrayField(TEXT("items"),Items)||Items->IsEmpty())Panel->AddSlot().AutoHeight().Padding(6,2)[Text(OKT(TEXT("ui.mail.nothing")))];
 else if(Known.IsEmpty())Panel->AddSlot().AutoHeight().Padding(6,2)[Text(OKT(TEXT("ui.mail.nobody")))];
 else for(const auto& V:*Items){const auto O=V->AsObject();if(!O)continue;
  const FString Item=O->GetStringField(TEXT("item"));const bool Ok=O->GetBoolField(TEXT("ok"));
  FString Label=O->GetStringField(TEXT("name"));if(!Ok)Label+=TEXT("（")+O->GetStringField(TEXT("why"))+TEXT("）");
  auto Row=SNew(SWrapBox).UseAllottedSize(true);
  Row->AddSlot().Padding(4,2).VAlign(VAlign_Center)[SNew(STextBlock).Text(FText::FromString(Label))];
  for(const int32 Girl:Known)Row->AddSlot().Padding(1)[Button(OKMsg(TEXT("ui.mail.send_to"),{{TEXT("name"),S.Manifest.Characters[Girl].Name}}),[Weak,Girl,Item](){Weak->SendMail(Girl,Item);},Ok)];
  Panel->AddSlot().AutoHeight().Padding(2,0)[Row];}
 if(!Rows.IsEmpty()){
  Panel->AddSlot().AutoHeight().Padding(2,6,2,0)[SNew(STextBlock).Font(FCoreStyle::GetDefaultFontStyle("Bold",13)).Text(FText::FromString(OKT(TEXT("ui.mail.pending_title"))))];
  for(const FString& R:Rows)Panel->AddSlot().AutoHeight().Padding(6,1)[Text(R)];}
}

void AOKStreetSocialScene::SendMail(int32 Girl,const FString& Item){
 auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Girl))return;
 const FString Id=OKStreetStableId(S.Manifest.Characters[Girl]);
 auto Request=BagRequest(TEXT("mail_send"));
 // Her relation (her stage: a stranger's address he does not know), the same as every heroine rule gets it.
 {const auto Hers=OKRulesHeroineRequest(S,TEXT("mail_send"),Id);const TSharedPtr<FJsonObject>* Rel=nullptr;if(Hers->TryGetObjectField(TEXT("relation"),Rel))Request->SetObjectField(TEXT("relation"),*Rel);}
 Request->SetStringField(TEXT("girl"),Id);Request->SetStringField(TEXT("girl_name"),S.Manifest.Characters[Girl].Name);Request->SetStringField(TEXT("item"),Item);
 const TSharedPtr<FJsonObject> Answer=OKRulesEval(S,Request);if(!Answer){UE_LOG(LogTemp,Warning,TEXT("Street mail: %s to actor %d: no answer"),*Item,Girl);return;}
 if(Answer->GetBoolField(TEXT("ok"))){
  auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Answer);
  const TArray<TSharedPtr<FJsonValue>>* Out=nullptr;if(Answer->TryGetArrayField(TEXT("remove"),Out))for(const auto& V:*Out)Candidate.Inventory.RemoveSingle(V->AsString());
  if(!CommitStore(MoveTemp(Candidate)))return;
  UE_LOG(LogTemp,Display,TEXT("Street mail: posted %s to actor %d (%s), arrives day %d (today %d)"),*Item,Girl,*Id,int32(Answer->GetNumberField(TEXT("arrive_day"))),S.Store.CalendarDay);}
 else UE_LOG(LogTemp,Display,TEXT("Street mail: %s to actor %d refused: %s"),*Item,Girl,*Answer->GetStringField(TEXT("reason")));
 S.FreeTalkNotice=Answer->GetStringField(TEXT("fact"));S.UiShopKey.Reset();RefreshUI();
}

// The day change (NextDay, once per new day): what arrives today reaches her as a gift from him. The letters leave ext.mail
// in the same store commit as the gift's effects, so neither a later save nor a load of it brings one twice.
void AOKStreetSocialScene::DeliverMail(){
 auto& S=*State;
 auto Ask=OKRulesRequest(TEXT("mail_arrive"));OKRulesPutExt(S,Ask);Ask->SetNumberField(TEXT("day"),S.Store.CalendarDay);
 {TArray<TSharedPtr<FJsonValue>> Present;for(int32 I=1;I<S.Manifest.Characters.Num()&&I<OKStreetCastCount;++I)Present.Add(MakeShared<FJsonValueString>(OKStreetStableId(S.Manifest.Characters[I])));Ask->SetArrayField(TEXT("present"),Present);}
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Ask);if(!Out)return;
 const TArray<TSharedPtr<FJsonValue>>* Arrived=nullptr;if(!Out->TryGetArrayField(TEXT("arrived"),Arrived)||Arrived->IsEmpty())return;
 auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);TArray<FString> Notices;
 for(const auto& V:*Arrived){const auto M=V->AsObject();if(!M)continue;
  const FString Id=M->GetStringField(TEXT("to")),Item=M->GetStringField(TEXT("item"));const int32 Girl=CharacterOf(Id);
  if(Girl==INDEX_NONE||!S.Catalog.Find(Item))continue;
  // The gift rules, as when he hands it to her: how much it means to her (her birthday counts), then her taking it.
  auto Offer=OKRulesHeroineRequest(S,TEXT("gift_offer"),Id);Offer->SetStringField(TEXT("item"),Item);Offer->SetBoolField(TEXT("birthday"),BirthdayOf(Girl,S.Store.CalendarDay));
  const TSharedPtr<FJsonObject> Lean=OKRulesEval(S,Offer);
  auto Settle=OKRulesHeroineRequest(S,TEXT("gift_settle"),Id);Settle->SetStringField(TEXT("item"),Item);Settle->SetStringField(TEXT("option"),TEXT("accept"));Settle->SetNumberField(TEXT("score"),Lean?Lean->GetNumberField(TEXT("score")):0.0);
  const TSharedPtr<FJsonObject> Took=OKRulesEval(S,Settle);if(!Took)continue;
  ApplyRulesEffects(Candidate,*Took);
  // It is hers now (items.rs), from the ext this commit carries (the letters already out of it).
  {auto Got=OKRulesRequest(TEXT("items_received"));TSharedPtr<FJsonObject> Ext;const auto Reader=TJsonReaderFactory<>::Create(Candidate.Ext.IsEmpty()?FString(TEXT("{}")):Candidate.Ext);
   if(FJsonSerializer::Deserialize(Reader,Ext)&&Ext.IsValid())Got->SetObjectField(TEXT("ext"),Ext);
   Got->SetStringField(TEXT("girl"),Id);Got->SetStringField(TEXT("item"),Item);
   if(const TSharedPtr<FJsonObject> Kept=OKRulesEval(S,Got))OKRulesTakeExt(Candidate,*Kept);}
  UE_LOG(LogTemp,Display,TEXT("Street mail: %s reached actor %d (%s) on day %d, posted day %d"),*Item,Girl,*Id,S.Store.CalendarDay,int32(M->GetNumberField(TEXT("sent_day"))));
  Notices.Add(OKMsg(TEXT("ui.mail.arrived_notice"),{{TEXT("name"),S.Manifest.Characters[Girl].Name},{TEXT("item_name"),M->GetStringField(TEXT("item_name"))}}));}
 if(!CommitStore(MoveTemp(Candidate)))return;
 FlushRulesEffects();
 if(!Notices.IsEmpty()){S.FreeTalkNotice=FString::Join(Notices,TEXT(" "));RefreshUI();}
}
