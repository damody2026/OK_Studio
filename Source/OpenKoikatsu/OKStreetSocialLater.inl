// Included by OKStreetSocialScene.cpp after the photos (their HerPhoto/SendPhoto). What she said she would do later
// (R2-04): "I'll send you a few after work" (雷电, conquest R2), "you'll be the first to hear it" (洛天依). The judge
// reports it (`later`, `later_kept`); the list, when each is due and how it is done are the rules' (ok-rules later.rs,
// in the save's ext); here it is done: a photo taken where she is and sent, a drawing sent, a message she writes, and
// what is face to face stays in her facts until she does it.

// One more thing she said she would do (the judge's `later`): kept with the end of her next shift for "after work".
void AOKStreetSocialScene::LaterAdd(int32 Girl,const TSharedPtr<FJsonObject>& Item){
 auto& S=*State;if(!Item.IsValid()||!S.Manifest.Characters.IsValidIndex(Girl)||Girl<=0)return;
 const int64 Now=OKStreetMindNow(S);const int32 Minute=int32(Now%1440);int64 WorkEnd=-1;FString WorkPlace;
 if(const TArray<FOKStreetPlanBlock>* Plan=S.Plans.Find(Girl))for(const auto& B:*Plan)if(B.Kind==TEXT("work")&&B.End>Minute){WorkEnd=Now-Minute+B.End;WorkPlace=B.Place;break;}
 auto Request=OKRulesRequest(TEXT("later_add"));OKRulesPutExt(S,Request);Request->SetStringField(TEXT("girl"),OKStreetStableId(S.Manifest.Characters[Girl]));
 Request->SetNumberField(TEXT("now"),double(Now));Request->SetNumberField(TEXT("work_end"),double(WorkEnd));Request->SetObjectField(TEXT("item"),Item);
 // A photo "after work" is of where she works (雷电: "the shop"): taken there before she leaves.
 if(Item->GetStringField(TEXT("when"))==TEXT("after_work"))Request->SetStringField(TEXT("place"),WorkPlace);
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return;
 const FString Result=Out->GetStringField(TEXT("result"));
 if(Result==TEXT("added")||Result==TEXT("updated")){auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);CommitStore(MoveTemp(Candidate));}
 UE_LOG(LogTemp,Display,TEXT("Street later: actor=%d %s #%d %s \"%s\" (%s, %s)"),Girl,*Result,int32(Out->GetNumberField(TEXT("id"))),*Item->GetStringField(TEXT("what")),
  *Item->GetStringField(TEXT("about")),*Item->GetStringField(TEXT("when")),*Item->GetStringField(TEXT("channel")));
}

// Done (sent, kept face to face, told it is too late) or her photo failed: closed (or open again) by the rules, and
// what she did joins her memory.
// Without an id: her first open one of that kind (her song began: what she said she would sing).
TSharedPtr<FJsonObject> AOKStreetSocialScene::LaterDone(int32 Id,const FString& Outcome,int32 Girl,const FString& What,int32 PhotoId){
 auto& S=*State;if(Id<=0&&(!S.Manifest.Characters.IsValidIndex(Girl)||Girl<=0||What.IsEmpty()))return nullptr;
 auto Request=OKRulesRequest(TEXT("later_done"));OKRulesPutExt(S,Request);Request->SetNumberField(TEXT("id"),FMath::Max(Id,0));Request->SetStringField(TEXT("outcome"),Outcome);
 if(Id<=0){Request->SetStringField(TEXT("girl"),OKStreetStableId(S.Manifest.Characters[Girl]));Request->SetStringField(TEXT("what"),What);}
 if(PhotoId>0)Request->SetNumberField(TEXT("photo_id"),PhotoId);
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return nullptr;
 auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);if(!CommitStore(MoveTemp(Candidate)))return nullptr;
 const TSharedPtr<FJsonObject>* Item=nullptr;FString Her;if(!Out->TryGetObjectField(TEXT("item"),Item)||!Item->IsValid())return nullptr; // none of that
 (*Item)->TryGetStringField(TEXT("her"),Her);
 const FString Memory=Out->GetStringField(TEXT("memory"));const int32 Who=Her.IsEmpty()?INDEX_NONE:CharacterOf(Her);
 if(!Memory.IsEmpty()&&Who!=INDEX_NONE)MindRemember(Who,TEXT("promise"),Memory,FString(),0.6f);
 UE_LOG(LogTemp,Display,TEXT("Street later: #%d %s (actor=%d)%s%s"),int32((*Item)->GetNumberField(TEXT("id"))),*Outcome,Who,Memory.IsEmpty()?TEXT(""):TEXT(": "),*Memory);
 return *Item;
}

// Back to open: a message that could not be written, a photo that could not be taken now, or after a load (keep: the
// ones whose message is still queued to go with the phone's own save).
void AOKStreetSocialScene::LaterReset(int32 OnlyId){
 auto& S=*State;auto Request=OKRulesRequest(TEXT("later_reset"));OKRulesPutExt(S,Request);
 if(OnlyId>0)Request->SetNumberField(TEXT("id"),OnlyId);
 else{TArray<TSharedPtr<FJsonValue>> Keep;for(const auto& T:S.PendingTexts)if(T.Kind.StartsWith(TEXT("later:")))Keep.Add(MakeShared<FJsonValueNumber>(FCString::Atoi(*T.Kind.Mid(6))));Request->SetArrayField(TEXT("keep"),Keep);}
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return;
 auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);CommitStore(MoveTemp(Candidate));
}

// Her facts (for her and the judge): what she said she would do and has not yet, numbered. Facts only.
FString AOKStreetSocialScene::LaterFacts(int32 Character,TArray<int32>* Expired) const{
 const auto& S=*State;if(!S.Manifest.Characters.IsValidIndex(Character)||Character<=0)return FString();
 auto Request=OKRulesRequest(TEXT("later_facts"));OKRulesPutExt(S,Request);Request->SetStringField(TEXT("girl"),OKStreetStableId(S.Manifest.Characters[Character]));
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return FString();
 if(Expired)for(const auto& V:Out->GetArrayField(TEXT("expired")))Expired->Add(int32(V->AsNumber()));
 return Out->GetStringField(TEXT("text"));
}

// After a talk with her face to face: what was too late was in her facts this once (she could say so), closed as told.
void AOKStreetSocialScene::LaterTalkedWith(int32 Character){
 TArray<int32> Expired;LaterFacts(Character,&Expired);for(const int32 Id:Expired)LaterDone(Id,TEXT("told"));
}

// Every ten game minutes: what is due now (the rules), and doing it.
void AOKStreetSocialScene::TickLater(){
 auto& S=*State;if(S.SelfTest||!S.Rules)return;
 const int64 Now=OKStreetMindNow(S);
 if(!S.LaterLoaded){S.LaterLoaded=true;PhoneLoadSeen();LaterReset(-1);} // busy ones of the save are open again (its queued messages kept)
 if(Now<S.LaterNext)return;S.LaterNext=Now+10;
 const int32 Minute=int32(Now%1440);
 auto Girls=MakeShared<FJsonObject>();
 for(int32 I=1;I<S.Manifest.Characters.Num();++I){if(!S.Agents.IsValidIndex(I-1))continue;
  const FOKStreetPlanBlock* B=LifeBlock(I,Minute);const bool Busy=B&&(B->Kind==TEXT("class")||B->Kind==TEXT("work")||B->Kind==TEXT("sleep"));
  const bool Near=S.Target==I||FreeTalkPartner()==I||S.Companion==I||FVector::Dist2D(S.Agents[I-1].Position,S.Male)<2000.f;
  // The city around her is loaded near him; farther, a photo is taken by its own lens with the city there loaded for
  // it, and when that failed it waits for him to be within this (R2-04).
  const bool InRange=FVector::Dist2D(S.Agents[I-1].Position,S.Male)<10000.f&&FMath::Abs(S.Agents[I-1].Position.Z-S.Male.Z)<400.f;
  auto G=MakeShared<FJsonObject>();G->SetBoolField(TEXT("free"),!Busy);G->SetBoolField(TEXT("near_him"),Near);G->SetBoolField(TEXT("in_range"),InRange);G->SetBoolField(TEXT("has_number"),HasHerNumber(I,true));G->SetStringField(TEXT("at"),PlaceHere(S.Agents[I-1].Position));
  Girls->SetObjectField(OKStreetStableId(S.Manifest.Characters[I]),G);}
 auto Request=OKRulesRequest(TEXT("later_due"));OKRulesPutExt(S,Request);Request->SetNumberField(TEXT("now"),double(Now));Request->SetObjectField(TEXT("girls"),Girls);
 const TSharedPtr<FJsonObject> Out=OKRulesEval(S,Request);if(!Out.IsValid())return;
 if(!Out->GetBoolField(TEXT("changed")))return;
 {auto Candidate=S.Store;OKRulesTakeExt(Candidate,*Out);if(!CommitStore(MoveTemp(Candidate)))return;}
 for(const auto& V:Out->GetArrayField(TEXT("actions"))){const TSharedPtr<FJsonObject> A=V->AsObject();if(!A.IsValid())continue;
  const int32 Id=int32(A->GetNumberField(TEXT("id")));const int32 Girl=CharacterOf(A->GetStringField(TEXT("girl")));const FString Action=A->GetStringField(TEXT("action"));
  if(Girl==INDEX_NONE){LaterReset(Id);continue;}
  UE_LOG(LogTemp,Display,TEXT("Street later: #%d due, actor=%d %s (%s)"),Id,Girl,*Action,*A->GetStringField(TEXT("about")));
  if(Action==TEXT("shoot")){ // the place she works, before she leaves it: kept until it is due (TickPhotos)
   if(!HerPhoto(Girl,A->GetStringField(TEXT("about")),TEXT("scene"),false,false,Id))LaterReset(Id);else S.HerPhotos.Last().Place=A->GetStringField(TEXT("place"));}
  else if(Action==TEXT("photo")){ // taken where she is now and sent (TickPhotos closes it once it went)
   // Of what is there: not where she said (her shop) if she is somewhere else by now.
   FString Topic=A->GetStringField(TEXT("about"));const FString Here=PlaceHere(S.Agents[Girl-1].Position),Meant=A->GetStringField(TEXT("place"));
   if(!Meant.IsEmpty()&&Here!=Meant){const auto* Where=OKStreetFindPlace(Here);Topic=OKMsg(TEXT("ui.photos.view_of"),{{TEXT("place"),Where?FString(Where->Name):FString(OKT(TEXT("ui.etiquette.street_location")))}});}
   if(!HerPhoto(Girl,Topic,TEXT("scene"),true,false,Id))LaterReset(Id);else if(!Meant.IsEmpty()&&Here==Meant)S.HerPhotos.Last().Place=Meant;}
  else if(Action==TEXT("send")){ // her drawing, or the photo she took ahead
   if(SendPhoto(OKStreetStableId(S.Manifest.Characters[Girl]),Girl,MakeShared<FJsonValueNumber>(A->GetNumberField(TEXT("photo_id"))))){LaterSentNote(Girl,Id,A);LaterDone(Id,TEXT("sent"));}
   else LaterDone(Id,TEXT("photo_failed"));}
  else if(A->HasField(TEXT("not_taken"))&&A->GetBoolField(TEXT("not_taken"))) // never got it taken in time: she says so, and it is closed as told
   QueueHerText(Girl,OKMsg(TEXT("ui.phone_inbox.later_not_taken_why"),{{TEXT("words"),A->GetStringField(TEXT("words"))},{TEXT("about"),A->GetStringField(TEXT("about"))}}),FString::Printf(TEXT("later:%d:told"),Id),1.0);
  else QueueHerText(Girl,OKMsg(TEXT("ui.phone_inbox.later_text_why"),{{TEXT("words"),A->GetStringField(TEXT("words"))},{TEXT("about"),A->GetStringField(TEXT("about"))}}),FString::Printf(TEXT("later:%d"),Id),1.0);
 }
}

// The line she writes with a photo or drawing she sent as she said she would (not counted as the thing itself: that
// was the picture).
void AOKStreetSocialScene::LaterSentNote(int32 Girl,int32 Id,const TSharedPtr<FJsonObject>& Item){
 auto& S=*State;FString Caption;
 for(const auto& E:HistoryOf(OKStreetStableId(S.Manifest.Characters[Girl])))if(E.Kind==TEXT("photo")&&E.Who==TEXT("her")){FString Head,File;E.Text.Split(TEXT("|"),&Head,&File);File.Split(TEXT("|"),nullptr,&Caption);}
 QueueHerText(Girl,OKMsg(TEXT("ui.phone_inbox.later_photo_why"),{{TEXT("words"),Item.IsValid()?Item->GetStringField(TEXT("words")):FString()},{TEXT("caption"),Caption}}),TEXT("later_note"),2.0);
}
