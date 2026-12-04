#include "../OKStreetSocialRules.h"
#include "../OKStreetSocialPlaces.h"
#include "Misc/AutomationTest.h"
#include "../OKStreetSocialExpression.h"
#include "../OKStreetSocialPresentation.h"
#include "../OKStreetSocialTopics.h"
#include "../OKStreetSocialDialogueContext.h"
#include "../OKReaderText.h"
#include "../OKStreetSocialFreeTalk.h"

#if WITH_DEV_AUTOMATION_TESTS
// The words come from the text tables through the rules DLL (OKT/OKMsg). With no scene open nothing opened them, so each
// comparison of two texts compared two different ids and "saved feedback uses the actual favor delta" had failed since
// the tables (found 12-02, bug list 4). Open them as the card reader does, in one language.
static void OKStreetTestOpenText(){OKReaderT(TEXT("ui.saves.load"));OKStreetUseCppLanguage(TEXT("zh-CN"));}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetExpressionCatalogueTest,
 "OpenKoikatsu.StreetSocial.SourceExpressions",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetExpressionCatalogueTest::RunTest(const FString& Parameters){
 const auto Partial=OKStreetParseExpressions(TEXT("{\"schema\":1,\"profiles\":{\"0\":{\"test\":{\"values\":{\"eyes\":{\"pattern\":3},\"eyes_open\":0.4,\"blink\":false}}}}}"));
 TestTrue(TEXT("Partial source expression parses"),Partial.Error.IsEmpty());
 const auto* Expression=Partial.Find(0,TEXT("test"));TestNotNull(TEXT("Exact personality lookup"),Expression);
 if(Expression){TestEqual(TEXT("Selected eye pattern"),Expression->Face.EyePattern,3);TestEqual(TEXT("Absent brow preserves card"),Expression->Face.BrowPattern,-1);TestEqual(TEXT("Absent mouth preserves card"),Expression->Face.MouthPattern,-1);TestFalse(TEXT("Source blink disabled"),Expression->Blink);TestTrue(TEXT("Absent blend defaults true"),Expression->Face.EyeBlend);TestFalse(TEXT("Skipped brow does not blend"),Expression->Face.BrowBlend);TestFalse(TEXT("Skipped mouth does not blend"),Expression->Face.MouthBlend);}
 const auto Held=OKStreetParseExpressions(TEXT("{\"schema\":1,\"profiles\":{\"2\":{\"held\":{\"values\":{\"mouth\":{\"pattern\":4,\"blend\":false},\"brow\":{\"pattern\":1}}}}}}"));
 TestTrue(TEXT("Explicit blend parses"),Held.Error.IsEmpty());const auto* HeldExpression=Held.Find(2,TEXT("held"));
 if(HeldExpression){TestFalse(TEXT("Explicit mouth blend is immediate"),HeldExpression->Face.MouthBlend);TestTrue(TEXT("Present brow without blend flag blends"),HeldExpression->Face.BrowBlend);TestEqual(TEXT("Held mouth pattern"),HeldExpression->Face.MouthPattern,4);TestEqual(TEXT("Held eyes stay absent"),HeldExpression->Face.EyePattern,-1);TestFalse(TEXT("Absent eyes do not blend"),HeldExpression->Face.EyeBlend);}
 const auto BadBlend=OKStreetParseExpressions(TEXT("{\"schema\":1,\"profiles\":{\"0\":{\"bad\":{\"values\":{\"eyes\":{\"pattern\":1,\"blend\":1}}}}}}"));
 TestFalse(TEXT("Non-bool blend rejected"),BadBlend.Error.IsEmpty());
 TestNull(TEXT("Other personality cannot borrow expression"),Partial.Find(1,TEXT("test")));
 const auto Invalid=OKStreetParseExpressions(TEXT("{\"schema\":1,\"profiles\":{\"0\":{\"bad\":{\"values\":{\"eyes\":{\"pattern\":-1}}}}}}"));
 TestFalse(TEXT("Invalid source pattern rejected"),Invalid.Error.IsEmpty());
 FString Body;TestTrue(TEXT("Common expression catalogue exists"),FFileHelper::LoadFileToString(Body,*(FPaths::ProjectContentDir()/TEXT("IndependentResources/StreetSocialData/RuntimeV2/expressions.json"))));
 const auto Actual=OKStreetParseExpressions(Body);TestTrue(TEXT("Common expression schema"),Actual.Error.IsEmpty());TestEqual(TEXT("All original named expressions"),Actual.Items.Num(),3440);
 FString Dialogue;const FString Path=FPaths::ProjectContentDir()/TEXT("IndependentResources/StreetSocialData/TestFixtures/IntegrationCompletion02/dialogue.runtime.json");TestTrue(TEXT("Real dialogue exists"),FFileHelper::LoadFileToString(Dialogue,*Path));const auto Catalogue=OKStreetParseCatalogue(Dialogue,Path);
 int32 Covered=0;for(const auto& Node:Catalogue.Nodes){if(Node.FacialExpression.IsEmpty())continue;++Covered;TestNotNull(TEXT("Every dialogue expression resolves its own personality"),Actual.Find(Node.PersonalityId,Node.FacialExpression));}
 TestTrue(TEXT("Actual source nodes exercised"),Covered>0);return true;
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetSocialRulesTest,
 "OpenKoikatsu.StreetSocial.RulesAndRealCatalogue",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetSocialRulesTest::RunTest(const FString& Parameters){
 TArray<FString> Failures;OKStreetTestOpenText();
 OKStreetRunScenarios(Failures);
 // The rules on the real catalogues (lines, branches, farewells, events) are cargo tests: Tools/ok-rules tests/talk_data.rs.
 for(const FString& Failure:Failures)AddError(Failure);
 return Failures.IsEmpty();
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetIdentityRetargetTest,
 "OpenKoikatsu.StreetSocial.IdentityRetarget",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetIdentityRetargetTest::RunTest(const FString& Parameters){
 TArray<FString> Failures;
 OKStreetCheckIdentityRetarget(Failures);
 for(const FString& Failure:Failures)AddError(Failure);
 return Failures.IsEmpty();
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetTalkCandidateEligibilityTest,
 "OpenKoikatsu.StreetSocial.TalkCandidateEligibility",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetTalkCandidateEligibilityTest::RunTest(const FString& Parameters){
 TArray<FString> Failures;OKStreetTestOpenText();
 OKStreetCheckTalkCandidateEligibility(Failures);
 for(const FString& Failure:Failures)AddError(Failure);
 return Failures.IsEmpty();
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetTalkCandidateCameraTest,
 "OpenKoikatsu.StreetSocial.TalkCandidateCamera",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetTalkCandidateCameraTest::RunTest(const FString& Parameters){
 TArray<FString> Failures;
 OKStreetCheckTalkCandidateCamera(Failures);
 for(const FString& Failure:Failures)AddError(Failure);
 return Failures.IsEmpty();
}
// 攻略 R2 #39, #15, #40: who counts as people around her for a confession (walls, floors, sleep), calling to a girl
// walking past, and E while she walks with him. The layouts are the facts the scene measures (SightFacts).
// Her words at an event when no model speaks for her (攻略 R2 #5 refused to be closer, #12 a gift taken, #22 his friend
// now): the rules give the line (cargo test --test her_words), the street says it in these situations and leaves it to the
// model with AI talk.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetHerWordsWithoutAiTest,
 "OpenKoikatsu.StreetSocial.HerWordsWithoutAi",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetHerWordsWithoutAiTest::RunTest(const FString& Parameters){
 // (has line, talking with him, AI talk, reply pending) -> said by the street
 struct FCase{const TCHAR* Situation;bool Line,Talking,Ai,Pending,Says;};
 const FCase Cases[]={
  {TEXT("No AI, she refuses to be closer while talking with him: she says why"),true,true,false,false,true},
  {TEXT("No AI, she takes his gift while talking with him: she thanks him"),true,true,false,false,true},
  {TEXT("No AI, she becomes his friend while talking with him: she says she is glad"),true,true,false,false,true},
  {TEXT("AI talk: the model says it in her next turn, not the street"),true,true,true,false,false},
  {TEXT("Not talking with him (her favor reached her cap elsewhere): nothing said to nobody"),true,false,false,false,false},
  {TEXT("A reply of hers still being written: not talked over"),true,true,false,true,false},
  {TEXT("No line for the event: nothing to say"),false,true,false,false,false},
 };
 for(const FCase& C:Cases)TestEqual(C.Situation,OKStreetSaysRulesLine(C.Line,C.Talking,C.Ai,C.Pending),C.Says);
 return true;
}

// His silence in a talk with no AI talk (攻略 R2 #16, #40): nothing he says reaches her, so the silence clock does not run,
// costs no favor, she does not nudge and does not leave. With AI talk all four still work.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetSilenceNoAiTest,
 "OpenKoikatsu.StreetSocial.SilenceWithoutAi",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetSilenceNoAiTest::RunTest(const FString& Parameters){
 // 惠惠 after three topics and a refused photo, -NoCloud: 95 s silent (three 30 s steps), her nudge due.
 const FOKStreetSilenceStep NoAi=OKStreetSilenceStep(false,false,95.0,1.0,0,false,true);
 TestFalse(TEXT("No AI: his silence clock does not run"),NoAi.Counts);
 TestFalse(TEXT("No AI: no favor lost for keeping silent"),NoAi.Penalty);
 TestFalse(TEXT("No AI: she does not nudge him to speak"),NoAi.Nudge);
 // Her leaving after the third lost favor: even had it been pending (AI talk switched off mid-talk), she stays.
 TestFalse(TEXT("No AI: she does not leave over his silence"),OKStreetSilenceStep(false,false,200.0,1.0,3,true,true).Leave);
 // A walk together with no AI (攻略 R2 #40): 90 s of it, still nothing.
 const FOKStreetSilenceStep Walk=OKStreetSilenceStep(false,false,90.0,1.0,2,false,false);
 TestFalse(TEXT("No AI, a walk together: no favor lost after 90 s"),Walk.Penalty||Walk.Counts);
 // With AI talk the rule itself is kept.
 const FOKStreetSilenceStep Ai=OKStreetSilenceStep(false,true,95.0,1.0,0,false,true);
 TestTrue(TEXT("AI talk: his silence clock runs"),Ai.Counts);
 TestTrue(TEXT("AI talk: 30 s of silence costs 1 favor"),Ai.Penalty);
 TestTrue(TEXT("AI talk: she nudges him"),Ai.Nudge);
 TestTrue(TEXT("AI talk: after the third she leaves"),OKStreetSilenceStep(false,true,95.0,1.0,3,true,false).Leave);
 TestFalse(TEXT("AI talk: under 30 s costs nothing yet"),OKStreetSilenceStep(false,true,29.0,1.0,0,false,false).Penalty);
 TestFalse(TEXT("AI talk, the second penalty waits for 60 s"),OKStreetSilenceStep(false,true,45.0,1.0,1,false,false).Penalty);
 // Waiting (she is speaking, a scene playing, a walk on its way): nothing, as before.
 const FOKStreetSilenceStep Busy=OKStreetSilenceStep(true,true,95.0,1.0,0,true,true);
 TestFalse(TEXT("Waiting: nothing counts, nobody leaves"),Busy.Counts||Busy.Penalty||Busy.Nudge||Busy.Leave);
 return true;
}

// The girls' dorm (攻略 R2 #23): every heroine asleep there sleeps in the girls' rooms upstairs, where he may not go; none
// by the 1F lounge, where he walked up to 雷電's bed while 優香 upstairs was "where men cannot go". The layout is the
// dorm's in city_places.json: six floors of rooms, the lounge and two beds on 1F, the rest upstairs.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetDormBedsTest,
 "OpenKoikatsu.StreetSocial.GirlsDormBeds",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetDormBedsTest::RunTest(const FString& Parameters){
 FOKStreetPlace Dorm;Dorm.Id=TEXT("girls_dorm");
 for(int32 F=0;F<6;++F){const float Z0=F==0?1170.f:1590.f+360.f*(F-1);Dorm.Rooms.Add(FBox(FVector(90700,31968.4,Z0),FVector(95700,42031.6,F==0?1590.f:Z0+360.f)));Dorm.RoomLevels.Add(F+1);}
 auto Anchor=[&Dorm](const TCHAR* Name,float X,float Y,float Z){FOKStreetModelAnchor A;A.Name=Name;A.Position=FVector(X,Y,Z);Dorm.Anchors.Add(A);};
 Anchor(TEXT("lounge"),93721.92f,35275.51f,1200);Anchor(TEXT("bed1_00"),92725,38962,1200);Anchor(TEXT("bed1_01"),92725,39846,1200);
 const float Y2[]={33110,35234,36358,37982,39606};for(int32 K=0;K<5;++K)Anchor(*FString::Printf(TEXT("bed2_%02d"),2+K),93675,Y2[K],1620);
 const float Y2b[]={33610,34734,36358,37982,40106};for(int32 K=0;K<5;++K)Anchor(*FString::Printf(TEXT("bed2_%02d"),7+K),92725,Y2b[K],1620);
 const float Y3[]={33610,35234,36358,37982};for(int32 K=0;K<4;++K)Anchor(*FString::Printf(TEXT("bed3_%02d"),12+K),93675,Y3[K],1980);
 // Upstairs in this dorm, as the city has it (OKStreetUpstairs: a place floor above 1).
 auto HerRoom=[&Dorm](const FVector& At){return OKStreetPlaceFloor(Dorm,At)>1;};
 TestFalse(TEXT("The 1F lounge is open to visitors: not the girls' rooms"),HerRoom(FVector(93721.92,35275.51,1200)));
 const TArray<const FOKStreetModelAnchor*> Beds=OKStreetSleepBeds(Dorm,HerRoom);
 if(!TestTrue(TEXT("The dorm has beds for its heroines"),Beds.Num()>=10))return false;
 for(int32 Slot=1;Slot<=10;++Slot){const FOKStreetModelAnchor& Bed=*Beds[(Slot-1)%Beds.Num()];
  TestTrue(*FString::Printf(TEXT("Heroine %d asleep in the girls' dorm sleeps in the girls' rooms upstairs, where he may not go (%s, floor %d)"),Slot,*Bed.Name,OKStreetPlaceFloor(Dorm,Bed.Position)),HerRoom(Bed.Position));}
 // A place without such rooms (a hotel, the boys' dorm) keeps every bed.
 TestEqual(TEXT("No girls' rooms: every bed is slept in"),OKStreetSleepBeds(Dorm,[](const FVector&){return false;}).Num(),16);
 return true;
}

// 攻略 R2 #42 (B), guarded at the rule (its symptom needs a takeover within 0.4 s of her own last step, which in play only
// a talk begun on a walking girl gives, and the LiftWalks case only that talk begun while he is in a car): taken over by
// a pair, a talk or a lift walk, the walk of her last step is not shown; her own stalls and the companion still hold it.
// The same cases under the old rule (HoldWhileHeld, -OKStreetIdleHoldWhileHeld) must be told apart: 1 of them changes.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetIdleHoldTest,
 "OpenKoikatsu.StreetSocial.IdleHoldOnlyHerOwnWalk",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetIdleHoldTest::RunTest(const FString& Parameters){
 struct FCase{const TCHAR* What;bool Held,Companion;double Since;bool Want;};
 const FCase Cases[]={
  {TEXT("Her own stall 0.3 s after a step: the walk holds"),false,false,.3,true},
  {TEXT("Her own stop 0.5 s after a step: the idle"),false,false,.5,false},
  {TEXT("Taken over (a talk, a pair, a lift walk) 0.3 s after her own step: not her walk"),true,false,.3,false},
  {TEXT("Taken over 0.5 s after: not her walk"),true,false,.5,false},
  {TEXT("The companion 0.3 s after a step: the walk holds (she walks with him)"),true,true,.3,true},
  {TEXT("The companion 0.5 s after: the idle"),true,true,.5,false}};
 int32 OldDiffers=0;
 for(const FCase& C:Cases){
  TestEqual(C.What,OKStreetIdleKeepsLastWalk(C.Held,C.Companion,false,true,C.Since),C.Want);
  if(OKStreetIdleKeepsLastWalk(C.Held,C.Companion,true,true,C.Since)!=C.Want)++OldDiffers;}
 TestFalse(TEXT("No step yet: nothing to hold"),OKStreetIdleKeepsLastWalk(false,false,false,false,0.0));
 // The reverse test: the old rule fails this guard on the taken-over case at 0.3 s, and only there.
 TestEqual(TEXT("The old rule (held over while taken over) is caught: 1 case of 6 differs"),OldDiffers,1);
 return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetOnlookersCallWalkTest,
 "OpenKoikatsu.StreetSocial.OnlookersCallingAndWalkTalk",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetOnlookersCallWalkTest::RunTest(const FString& Parameters){
 const float R=OKStreetOnlookerRangeCm;
 auto Facts=[](float D,float Dz,bool Same,bool Rooms,bool Clear,bool AIn,bool BIn,bool Asleep=false){FOKStreetSightFacts F;F.Distance2D=D;F.HeightGap=Dz;F.SamePlace=Same;F.PlaceHasRooms=Rooms;F.TraceClear=Clear;F.AIndoors=AIn;F.BIndoors=BIn;F.Asleep=Asleep;return F;};
 // The case seen in play: 雷電 in the drink shop; 貞德·Alter in the cafe next door 8 m away (another building, both indoors)
 // and 刻晴 out on the street 9 m away (she is indoors, the street is not): nobody sees her.
 const FOKStreetSightFacts Cafe=Facts(800,0,false,false,false,true,true),Street=Facts(900,0,false,false,false,false,true);
 TestFalse(TEXT("A girl in the next shop, through the wall, is not around her"),OKStreetCanSee(Cafe,R));
 TestFalse(TEXT("A girl out on the street is not around her inside a shop"),OKStreetCanSee(Street,R));
 TestFalse(TEXT("Same building, a wall between (the trace hits it): not around her"),OKStreetCanSee(Facts(400,0,true,true,false,true,true),R));
 TestFalse(TEXT("Right above her on another floor: not around her"),OKStreetCanSee(Facts(200,320,true,true,true,true,true),R));
 TestFalse(TEXT("Asleep in the same room: sees nothing"),OKStreetCanSee(Facts(300,0,true,true,true,true,true,true),R));
 TestTrue(TEXT("Same room, nothing between: she is seen"),OKStreetCanSee(Facts(500,0,true,true,true,true,true),R));
 TestTrue(TEXT("Same place without inner walls: she is seen"),OKStreetCanSee(Facts(500,0,true,false,false,false,false),R));
 TestTrue(TEXT("Both out in the open: she is seen"),OKStreetCanSee(Facts(900,0,false,false,false,false,false),R));
 TestFalse(TEXT("Beyond the range: not around her"),OKStreetCanSee(Facts(1050,0,true,false,false,false,false),R));
 // Calling: a girl walking past he sees, beyond talk range and within call range, stops; the nearest of two.
 auto Walker=[](int32 Slot,float D,bool Clear,bool Walking){FOKStreetTalkCandidateSample Sm;Sm.Slot=Slot;Sm.DistanceCm=D;Sm.Queried=Sm.Ready=Sm.Visible=Sm.ActionsReady=Sm.Female=true;Sm.LineOfSightClear=Clear;Sm.Walking=Walking;return Sm;};
 TestEqual(TEXT("A walking girl 5 m away in sight is called"),OKStreetCallTarget({Walker(4,500,true,true)}),4);
 TestEqual(TEXT("Of two, the nearer is called"),OKStreetCallTarget({Walker(4,600,true,true),Walker(9,400,true,true)}),9);
 TestEqual(TEXT("Behind a wall she does not hear him"),OKStreetCallTarget({Walker(4,500,false,true)}),INDEX_NONE);
 TestEqual(TEXT("Standing (not walking) is not called"),OKStreetCallTarget({Walker(4,500,true,false)}),INDEX_NONE);
 TestEqual(TEXT("Too far to call"),OKStreetCallTarget({Walker(4,OKStreetCallRangeCm+50,true,true)}),INDEX_NONE);
 // E while she walks with him: they stop and talk, unless something else is on.
 TestEqual(TEXT("E on a walk talks with her"),OKStreetCompanionTalkSlot(2,INDEX_NONE,false,false,false),2);
 TestEqual(TEXT("Already talking"),OKStreetCompanionTalkSlot(2,2,false,false,false),INDEX_NONE);
 TestEqual(TEXT("Paused by him"),OKStreetCompanionTalkSlot(2,INDEX_NONE,true,false,false),INDEX_NONE);
 TestEqual(TEXT("A line playing"),OKStreetCompanionTalkSlot(2,INDEX_NONE,false,false,true),INDEX_NONE);
 TestEqual(TEXT("No walk"),OKStreetCompanionTalkSlot(INDEX_NONE,INDEX_NONE,false,false,false),INDEX_NONE);
 return true;
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetActivityStopsTest,
 "OpenKoikatsu.StreetSocial.ActivityStops",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetActivityStopsTest::RunTest(const FString& Parameters){
 TArray<FString> Failures;OKStreetCheckActivityStops(Failures);
 for(const FString& Failure:Failures)AddError(Failure);
 return Failures.IsEmpty();
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetRelationshipVoiceConfirmationTest,
 "OpenKoikatsu.StreetSocial.RelationshipVoiceConfirmation",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetRelationshipVoiceConfirmationTest::RunTest(const FString& Parameters){
 TestFalse(TEXT("Queued voice cannot confirm"),OKStreetRelationshipMayCommit(true,true,true,true,false));
 TestFalse(TEXT("Aborted incomplete voice cannot confirm even without a node"),OKStreetRelationshipMayCommit(true,true,false,true,false));
 TestFalse(TEXT("Active line cannot confirm a previously completed voice"),OKStreetRelationshipMayCommit(true,true,true,true,true));
 TestFalse(TEXT("Cancelled event cannot confirm"),OKStreetRelationshipMayCommit(false,true,false,true,true));
 TestFalse(TEXT("Released actor cannot confirm"),OKStreetRelationshipMayCommit(true,false,false,true,true));
 TestTrue(TEXT("Complete voiced preview can commit automatically while idle"),OKStreetRelationshipMayCommit(true,true,false,true,true));
 TestTrue(TEXT("Original text ADV preview still can commit automatically"),OKStreetRelationshipMayCommit(true,true,false,false,false));
 return true;
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetPresentationTest,
 "OpenKoikatsu.StreetSocial.MovementFacingAndPlayerPrompts",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetPresentationTest::RunTest(const FString& Parameters){
 for(const FVector Direction:{FVector(1,0,0),FVector(-1,0,0),FVector(0,1,0),FVector(0,-1,0),FVector(1,1,0),FVector(-1,-1,0)}){
  const auto Facing=OKStreetFacingMovement(Direction,FRotator::ZeroRotator);
  TestTrue(TEXT("APNG local +Y faces actual horizontal travel"),FVector::DotProduct(Facing.RotateVector(FVector::YAxisVector),Direction.GetSafeNormal())>.999f);
  TestTrue(TEXT("Travel does not pitch or roll the actor"),Facing.Pitch==0&&Facing.Roll==0);
 }
 for(float Dt:{0.f,.001f,1.f/120.f,1.f/60.f,.5f,4.f})for(float Start:{-179.f,-90.f,0.f,179.f})for(float Target:{-179.f,-90.f,0.f,179.f}){
  const auto Next=OKStreetLimitFemaleFacing(FRotator(0,Start,0),FRotator(0,Target,0),Dt);
  TestTrue(TEXT("Female angular speed is capped independently of frame rate"),FMath::Abs(FMath::FindDeltaAngleDegrees(Start,Next.Yaw))<=45.f*Dt+.001f);
  TestTrue(TEXT("Female takes shortest route towards target"),FMath::Abs(FMath::FindDeltaAngleDegrees(Next.Yaw,Target))<=FMath::Abs(FMath::FindDeltaAngleDegrees(Start,Target))+.001f);
 }
 TestEqual(TEXT("Horizontal mouse gain doubled"),OKStreetMouseYawSensitivity,.5f);
 TestEqual(TEXT("Vertical mouse gain unchanged"),OKStreetMousePitchSensitivity,.2f);
 const FRotator Previous(0,47,0);TestTrue(TEXT("Idle preserves facing"),OKStreetFacingMovement(FVector::ZeroVector,Previous).Equals(Previous));
 TestTrue(TEXT("Vertical-only delta preserves facing"),OKStreetFacingMovement(FVector(0,0,4),Previous).Equals(Previous));
 FOKStreetCatalogue Empty;TestTrue(TEXT("No source line does not invent a player prompt"),OKStreetSourcePlayerPrompt(Empty,0).IsEmpty());
 TestFalse(TEXT("Idle conversation may switch language or play farewell"),OKStreetConversationBusy(false,false,false,false));
 TestTrue(TEXT("Waiting answer or silent collected sentence locks language and shows cancel"),OKStreetConversationBusy(false,true,false,false));
 TestTrue(TEXT("Unconfirmed relationship remains busy without audio"),OKStreetConversationBusy(false,false,true,false));
 TestTrue(TEXT("Playing voice remains busy"),OKStreetConversationBusy(true,false,false,false));
 TestTrue(TEXT("Touch preparing remains busy without a line"),OKStreetConversationBusy(false,false,false,true));
 return true;
}

IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetCollectedTopicsTest,
 "OpenKoikatsu.StreetSocial.CollectedTopicInventoryAndEffects",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetCollectedTopicsTest::RunTest(const FString& Parameters){
 FString Json,Error;FOKStreetTopics Data;
 TestTrue(TEXT("Shared source topic catalogue exists"),FFileHelper::LoadFileToString(Json,*(FPaths::ProjectContentDir()/TEXT("IndependentResources/StreetSocialData/RuntimeV2/topics.json"))));
 if(!TestTrue(TEXT("48 source topics and five independent personality profiles parse"),OKStreetReadTopics(Json,Data,Error)&&Data.Topics.Num()==48&&Data.Profiles.Num()==5))return false;
 // What answers are worth and the daily pickup are rules (Tools/ok-rules talk.rs, cargo test invitations_and_topics).
 FOKStreetStore Store;Store.TopicStock.Add(0,1);Store.TopicClaims.Add(0,Store.TopicDay);Store.TopicStock.Add(3,99);
 auto& Relation=Store.Relations.AddDefaulted_GetRef();Relation.Id=TEXT("topic-test");Relation.ListenRecent={0,3};Relation.SexDesire=10;Relation.TopicPoints=7;
 // Field by field (2026-12-04): comparing the whole written text was red, and a text that only differs in its order is red
 // the same way as one that lost a field. Each field says itself; the whole text is only a note.
 FOKStreetStore Reloaded;const bool Parsed=OKStreetParseSave(OKStreetWriteSave(Store),Reloaded,Error)==EOKStreetLoad::Ok;
 TestTrue(TEXT("A save with topic data parses"),Parsed);
 if(Parsed){
  TestTrue(TEXT("Topic stock roundtrips"),Reloaded.TopicStock.OrderIndependentCompareEqual(Store.TopicStock));
  TestTrue(TEXT("Daily claims roundtrip"),Reloaded.TopicClaims.OrderIndependentCompareEqual(Store.TopicClaims));
  const FOKStreetRelation* Back=Reloaded.Relations.FindByPredicate([](const FOKStreetRelation& R){return R.Id==TEXT("topic-test");});
  if(TestNotNull(TEXT("Her relation roundtrips"),Back)){
   TestEqual(TEXT("ListenRecent roundtrips"),Back->ListenRecent,Relation.ListenRecent);
   TestEqual(TEXT("SexDesire roundtrips"),Back->SexDesire,Relation.SexDesire);
   TestEqual(TEXT("TopicPoints roundtrips"),Back->TopicPoints,Relation.TopicPoints);
   // The one field the whole text differed in (2026-12-04: talks_remaining 0 -> 5): on purpose, with the talk limit off a
   // load gives at least the default budget (OKStreetParseSave, "a save made with the limit on is not stuck at 0").
   TestEqual(TEXT("TalksRemaining loads as the talk limit says"),Back->TalksRemaining,GOKStreetTalkLimit?Relation.TalksRemaining:FMath::Max(Relation.TalksRemaining,OKStreetDefaultTalkBudget));
  }
  // Where the whole text differs, so the field checks above can be shown to cover it (or a check is missing).
  const FString W0=OKStreetWriteSave(Store),W1=OKStreetWriteSave(Reloaded);
  if(W0!=W1){int32 At=0;while(At<W0.Len()&&At<W1.Len()&&W0[At]==W1[At])++At;const int32 From=FMath::Max(0,At-120);
   AddInfo(FString::Printf(TEXT("The written save text differs after a roundtrip at %d of %d/%d: before [%s] after [%s]"),At,W0.Len(),W1.Len(),*W0.Mid(From,240).ReplaceCharWithEscapedChar(),*W1.Mid(From,240).ReplaceCharWithEscapedChar()));}
 }
 FString Invalid;TSharedPtr<FJsonObject> InvalidRoot;FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(OKStreetWriteSave(Store)),InvalidRoot);InvalidRoot->GetObjectField(TEXT("topic_inventory"))->GetObjectField(TEXT("stock"))->SetNumberField(TEXT("3"),100);FJsonSerializer::Serialize(InvalidRoot.ToSharedRef(),TJsonWriterFactory<>::Create(&Invalid));TestTrue(TEXT("Invalid inventory count rejects the save"),OKStreetParseSave(Invalid,Reloaded,Error)==EOKStreetLoad::Invalid);
 TestTrue(TEXT("Old empty save loads without inventory"),OKStreetParseSave(TEXT("{\"schema\":1,\"relations\":[]}"),Reloaded,Error)==EOKStreetLoad::Ok&&Reloaded.TopicStock.IsEmpty());
 return true;
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetTouchAndDropTest,
 "OpenKoikatsu.StreetSocial.TouchMappingAndDialogueDrops",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetTouchAndDropTest::RunTest(const FString& Parameters){
 FString Json,Error;FOKStreetTopics Data;
 if(!TestTrue(TEXT("Shared topics and source touch parse"),FFileHelper::LoadFileToString(Json,*(FPaths::ProjectContentDir()/TEXT("IndependentResources/StreetSocialData/RuntimeV2/topics.json")))&&OKStreetReadTopics(Json,Data,Error)))return false;
 TestEqual(TEXT("All original dialogue drop rows"),Data.Drops.Num(),48);
 TestTrue(TEXT("World touch allowed only in focused conversation cursor mode"),OKStreetWorldTouchAllowed(true,true,true,false,false));
 TestFalse(TEXT("UI click must never trigger world touch"),OKStreetWorldTouchAllowed(true,true,true,false,true));
 TestFalse(TEXT("Background window cannot touch"),OKStreetWorldTouchAllowed(false,true,true,false,false));
 TestFalse(TEXT("Camera mode cannot touch"),OKStreetWorldTouchAllowed(true,false,true,false,false));
 TestFalse(TEXT("No conversation target cannot touch"),OKStreetWorldTouchAllowed(true,true,false,false,false));
 TestFalse(TEXT("Active touch cannot overlap another"),OKStreetWorldTouchAllowed(true,true,true,true,false));
 TestEqual(TEXT("Left/right hand share touch reaction"),OKStreetTouchPart(2,false),OKStreetTouchPart(3,false));
 TestEqual(TEXT("Left/right chest share touch reaction"),OKStreetTouchPart(4,false),OKStreetTouchPart(5,false));
 TestEqual(TEXT("See mode never targets hands"),OKStreetTouchPart(2,true),INDEX_NONE);
 TestEqual(TEXT("Invalid part cannot target another body part"),OKStreetTouchPart(6,false),INDEX_NONE);
 TestEqual(TEXT("First reaction"),OKStreetTouchRepeat(1),0);TestEqual(TEXT("Second reaction"),OKStreetTouchRepeat(2),2);TestEqual(TEXT("Repeated reaction"),OKStreetTouchRepeat(3),1);
 TestEqual(TEXT("Long sessions saturate at repeated reaction without overflow"),OKStreetNextTouchCount(MAX_int32),3);TestEqual(TEXT("New session starts at first reaction"),OKStreetNextTouchCount(0),1);
 for(const auto& Profile:Data.Profiles){TestEqual(TEXT("All 54 source reactions retained including explicit unavailable row"),Profile.Touch.Num(),54);for(int32 Stage=0;Stage<3;++Stage)for(int32 Part=0;Part<4;++Part)for(int32 Repeat=0;Repeat<3;++Repeat){const auto* Reaction=OKStreetFindTouch(Profile,Stage,Part,false,Repeat);if(!TestNotNull(TEXT("Source touch metadata retained"),Reaction))continue;if(Stage==2&&Part==3&&Repeat==2){TestFalse(TEXT("Missing source second cheek must not use another voice"),Reaction->Available);TestTrue(TEXT("Unavailable source never carries replacement audio"),Reaction->Parts.IsEmpty());const auto* Next=OKStreetFindTouch(Profile,Stage,Part,false,OKStreetTouchRepeat(OKStreetNextTouchCount(2)));TestTrue(TEXT("Next repeat has exact available source after gap"),Next&&Next->Available);}else TestTrue(TEXT("Available touch relation/part/repeat has exact voiced reaction"),Reaction->Available);}}
 // Dialogue drops and the topic a line carries are rules (Tools/ok-rules talk.rs, cargo test invitations_and_topics).
 return true;
}
// What one heroine said last goes into her own topic requests only (攻略 R2 #10, cut 11): with one pair for the whole
// scene, 三月七's question k17 went into 安可's request and took it from her choice. Played as in the street: two of one
// personality, one after the other, two rounds each; the scene records her question when it is chosen and her line when
// it is finished (OKStreetSocialScene.cpp Topic, the line commit).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetSaidLastPerHeroineTest,
 "OpenKoikatsu.StreetSocial.SaidLastPerHeroine",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetSaidLastPerHeroineTest::RunTest(const FString& Parameters){
 struct FTurn{const TCHAR* Who;const TCHAR* Name;const TCHAR* Branch;const TCHAR* Node;};
 const FTurn Turns[]={
  {TEXT("march7"),TEXT("三月七"),TEXT("p8_s0_Talk_c0_k14"),TEXT("p8_r20_daily")},
  {TEXT("ankou"),TEXT("安可"),TEXT("street_p8_s0_Talk_c0_k9001"),TEXT("street_p8_r9004_daily")},
  {TEXT("march7"),TEXT("三月七"),TEXT("p8_s0_Talk_c0_k17"),TEXT("p8_r19_daily")},
  {TEXT("ankou"),TEXT("安可"),TEXT("p8_s0_Talk_c0_k14"),TEXT("p8_r16_daily")}};
 FOKStreetSaidLastMap Said;TMap<FString,FOKStreetSaidLast> Own;const TCHAR* LastName=nullptr;FOKStreetSaidLast LastSaid;
 for(const FTurn& T:Turns){
  // Her request: what she said herself, nothing of the one who spoke just before her.
  FJsonObject Request;OKStreetPutSaidLast(Request,Said,T.Who);
  const FOKStreetSaidLast Expected=Own.FindRef(T.Who);
  const FString Node=Request.GetStringField(TEXT("previous_node")),Branch=Request.GetStringField(TEXT("last_branch"));
  if(LastName&&FCString::Strcmp(LastName,T.Name)!=0&&((!LastSaid.Branch.IsEmpty()&&Branch==LastSaid.Branch&&Branch!=Expected.Branch)||(!LastSaid.Node.IsEmpty()&&Node==LastSaid.Node&&Node!=Expected.Node)))
   AddError(FString::Printf(TEXT("%s 的请求带着 %s 刚说的 %s"),T.Name,LastName,Branch==LastSaid.Branch?*LastSaid.Branch:*LastSaid.Node));
  else if(Node!=Expected.Node||Branch!=Expected.Branch)
   AddError(FString::Printf(TEXT("%s 的请求是 %s／%s，她自己上次说的是 %s／%s"),T.Name,*Node,*Branch,*Expected.Node,*Expected.Branch));
  OKStreetSaidBy(Said,T.Who).Branch=T.Branch;OKStreetSaidBy(Said,T.Who).Node=T.Node;
  Own.FindOrAdd(T.Who)={T.Node,T.Branch};LastName=T.Name;LastSaid={T.Node,T.Branch};
 }
 return true;
}
// The questions he has been through today are his: one list for the whole scene, every round and every heroine
// (攻略 R2 #10, cut 12: 三月七 asked k14, and the next round 安可 asked him k14 again). Played as the scene records it
// (OKStreetSocialScene.cpp Topic: the question when it is chosen): two of one personality, one after the other, two
// rounds each, then the next day. Each request must carry every question asked before it that day, by anyone.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetHeAnsweredSharedTest,
 "OpenKoikatsu.StreetSocial.HeAnsweredShared",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetHeAnsweredSharedTest::RunTest(const FString& Parameters){
 struct FTurn{const TCHAR* Who;const TCHAR* Name;int32 Day;const TCHAR* Branch;};
 const FTurn Turns[]={
  {TEXT("march7"),TEXT("三月七"),3,TEXT("p8_s0_Talk_c0_k14")},
  {TEXT("ankou"),TEXT("安可"),3,TEXT("street_p8_s0_Talk_c0_k9001")},
  {TEXT("march7"),TEXT("三月七"),3,TEXT("p8_s0_Talk_c0_k17")},
  {TEXT("ankou"),TEXT("安可"),3,TEXT("p8_s0_Talk_c0_k14")},
  {TEXT("march7"),TEXT("三月七"),4,TEXT("p8_s0_Talk_c0_k14")}};
 FOKStreetHeAnsweredMap He;TArray<TPair<FString,FString>> Before;int32 BeforeDay=INDEX_NONE;int32 Round=0;
 for(const FTurn& T:Turns){
  ++Round;
  if(T.Day!=BeforeDay){Before.Reset();BeforeDay=T.Day;}
  FJsonObject Request;OKStreetPutHeAnswered(Request,He,T.Who,T.Day);
  TSet<FString> Carried;for(const auto& V:Request.GetArrayField(TEXT("answered")))Carried.Add(V->AsString());
  for(const auto& B:Before)
   if(!Carried.Contains(B.Value))AddError(FString::Printf(TEXT("第 %d 次（%s）的请求没带上 %s 已问过他的 %s"),Round,T.Name,*B.Key,*B.Value));
  if(Carried.Num()!=Before.Num())AddError(FString::Printf(TEXT("第 %d 次（%s）的请求带了 %d 题，当天之前问过 %d 题（换日要清空）"),Round,T.Name,Carried.Num(),Before.Num()));
  OKStreetHeAnsweredRecord(He,T.Who,T.Day,T.Branch);Before.Add({T.Name,T.Branch});
 }
 return true;
}
// His answered topics live in the save (攻略 R2 #10, cut 13): kept only in the scene, a save and load emptied them, and
// another girl asked him again what he had answered before the save (her own cooling, in her relation, is hers only).
// Played as the street does it: questions asked, the save written (relationships.json, OKStreetWriteSave), read back
// (OKStreetParseSave), the next heroine's request built from what was read. And an old save, without the field: it
// must load, and with nothing answered (not everything, which would leave her with no topic at all).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetHeAnsweredSavedTest,
 "OpenKoikatsu.StreetSocial.HeAnsweredSaved",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetHeAnsweredSavedTest::RunTest(const FString& Parameters){
 const int32 Day=3;
 struct FAsked{const TCHAR* Who;const TCHAR* Name;const TCHAR* Branch;};
 const FAsked Asked[]={{TEXT("march7"),TEXT("三月七"),TEXT("p8_s0_Talk_c0_k14")},{TEXT("ankou"),TEXT("安可"),TEXT("street_p8_s0_Talk_c0_k9001")},{TEXT("march7"),TEXT("三月七"),TEXT("p8_s0_Talk_c0_k17")}};
 FOKStreetStore Store;Store.CalendarDay=Day;
 for(const FAsked& A:Asked)OKStreetHeAnsweredRecord(Store.HeAnswered,A.Who,Day,A.Branch);
 const FString Json=OKStreetWriteSave(Store);
 {FOKStreetStore Loaded;FString Error;
  if(OKStreetParseSave(Json,Loaded,Error)!=EOKStreetLoad::Ok){AddError(TEXT("存档读不回来：")+Error);return true;}
  // The next turns after the load: 安可, then 三月七. Each must still know every question asked before the save.
  const TCHAR* After[][2]={{TEXT("ankou"),TEXT("安可")},{TEXT("march7"),TEXT("三月七")}};
  int32 Turn=0;
  for(const auto& W:After){
   ++Turn;FJsonObject Request;OKStreetPutHeAnswered(Request,Loaded.HeAnswered,W[0],Loaded.CalendarDay);
   TSet<FString> Carried;for(const auto& V:Request.GetArrayField(TEXT("answered")))Carried.Add(V->AsString());
   for(const FAsked& A:Asked)if(!Carried.Contains(A.Branch))AddError(FString::Printf(TEXT("读档后第 %d 次（%s）的请求没带上 存档前 %s 问过他的 %s，她会重问"),Turn,W[1],A.Name,A.Branch));
  }
  // The next day: nothing answered yet.
  if(OKStreetHeAnsweredOn(Loaded.HeAnswered,TEXT("ankou"),Day+1).Num()!=0)AddError(TEXT("读档后换日，他答过的题没有清空"));}
 // An old save: the same file without the field.
 {TSharedPtr<FJsonObject> Root;FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Root);
  if(!Root.IsValid()||!Root->HasField(TEXT("he_answered"))){AddError(TEXT("存档里没有 he_answered 栏位（存档没写进去）"));}
  else{Root->RemoveField(TEXT("he_answered"));FString Old;
   {auto W=TJsonWriterFactory<>::Create(&Old);FJsonSerializer::Serialize(Root.ToSharedRef(),W);}
   FOKStreetStore Loaded;FString Error;const EOKStreetLoad R=OKStreetParseSave(Old,Loaded,Error);
   if(R!=EOKStreetLoad::Ok)AddError(TEXT("没有 he_answered 的旧存档读不起来：")+Error);
   else{FJsonObject Request;OKStreetPutHeAnswered(Request,Loaded.HeAnswered,TEXT("ankou"),Loaded.CalendarDay);
    const int32 N=Request.GetArrayField(TEXT("answered")).Num();
    if(N!=0)AddError(FString::Printf(TEXT("没有 he_answered 的旧存档读出 %d 题答过（应为 0：当天还没答过任何题）"),N));}}}
 return true;
}

// Cut 14: the history lists every line said, topic buttons included, and the button counts what the window lists.
// The R2 run talked ~30 lines with the topic buttons and the button stayed at 「历史记录（0）」 the whole time.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetHistoryEveryLineTest,
 "OpenKoikatsu.StreetSocial.HistoryEveryLine",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetHistoryEveryLineTest::RunTest(const FString& Parameters){
 TArray<FOKFreeTalkLine> Log;int64 Serial=0;FOKStreetPendingLineLog Pending;
 TArray<FString> Expected; // what a player saw said, in order ("him:"/"her:" + text)
 auto Said=[&](const TCHAR* Him,const TCHAR* Her){ // queued (QueueNode), then said (FinishLine)
  Pending.Him=Him;Pending.Her=Her;
  OKStreetHistoryCommitLine(Log,Serial,Pending,TEXT("hutao"),TEXT("金城武"),TEXT("胡桃"),TEXT("12-04 02:20"));
  if(FCString::Strlen(Him))Expected.Add(FString(TEXT("him:"))+Him);Expected.Add(FString(TEXT("her:"))+Her);};
 Said(TEXT(""),TEXT("哟，是你啊。"));                                  // greeting: hers only
 Said(TEXT("你知道这样的事情吗？"),TEXT("当、当然了！那是常识吧"));          // daily
 // Queued, then the voice failed (FailTalk clears it): never said, no entry.
 Pending.Him=TEXT("失败那句");Pending.Her=TEXT("没说出口");Pending={};
 // Queued, then replaced by another line before it was said: only the second one.
 Pending.Him=TEXT("被换掉那句");Pending.Her=TEXT("被换掉的回答");
 // His source line comes quoted; the window quotes it again, so it is kept without the outer 「」.
 Pending.Him=TEXT("「主动的男生怎么样？」");Pending.Her=TEXT("嗯嗯，讨厌。优柔寡断的男人靠不住嘛");
 OKStreetHistoryCommitLine(Log,Serial,Pending,TEXT("hutao"),TEXT("金城武"),TEXT("胡桃"),TEXT("12-04 02:21"));
 Expected.Add(TEXT("him:主动的男生怎么样？"));Expected.Add(TEXT("her:嗯嗯，讨厌。优柔寡断的男人靠不住嘛")); // romance
 Said(TEXT(""),TEXT("那下次见。"));                                       // farewell
 // Recording side: every said line is there, in order, nothing else.
 TArray<FString> Got;for(const auto& L:Log)Got.Add((L.Player?TEXT("him:"):TEXT("her:"))+L.Text);
 for(int32 I=0;I<Expected.Num();++I)if(!Got.Contains(Expected[I]))AddError(FString::Printf(TEXT("历史少了第 %d 笔：%s"),I+1,*Expected[I]));
 for(const FString& G:Got)if(!Expected.Contains(G))AddError(TEXT("历史多了没说出口的一笔：")+G);
 if(Got.Num()==Expected.Num())for(int32 I=0;I<Got.Num();++I)if(Got[I]!=Expected[I]){AddError(FString::Printf(TEXT("历史顺序错：第 %d 笔是「%s」，应为「%s」"),I+1,*Got[I],*Expected[I]));break;}
 for(const auto& L:Log)if(L.Speaker!=(L.Player?TEXT("金城武"):TEXT("胡桃"))||L.CharacterId!=TEXT("hutao"))AddError(TEXT("历史这一笔的说话人／女角不对：")+L.Text);
 // Reading side: the button shows what the window lists.
 const int32 Shown=OKStreetHistoryCount(Log);
 if(Shown!=Log.Num())AddError(FString::Printf(TEXT("记录里有 %d 笔，按钮却读到 %d（读的一侧断了，不是记录的一侧）"),Log.Num(),Shown));
 if(Shown!=Expected.Num())AddError(FString::Printf(TEXT("说了 %d 句，「历史记录」显示 %d"),Expected.Num(),Shown));
 return true;
}

// 攻略 R2 #29: past the day's fade (talk.rs talk_gain_today) an answer she liked gave +0.2 and the box showed "+0", the
// same as an answer she had no interest in. A change that is not 0 is never shown as "+0"; 0 stays "+0"; whole points
// stay whole.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKStreetFavorDeltaNeverHidesTest,
 "OpenKoikatsu.StreetSocial.FavorDeltaNeverHides",
 EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKStreetFavorDeltaNeverHidesTest::RunTest(const FString& Parameters){
 OKStreetTestOpenText(); // the fading hint is a text-table message: without the tables it is its id, the number gone
 struct FCase{float Before,After;const TCHAR* Has;bool Zero;const TCHAR* Why;};
 const FCase Cases[]={
  {6.f,6.2f,TEXT("+0.2"),false,TEXT("递减后的 success（+3 只剩 +0.2）")},
  {6.f,6.f,TEXT("+0"),true,TEXT("no_interested 的 0")},
  {6.f,9.f,TEXT("+3"),false,TEXT("满额的 success")},
  {6.4f,9.4f,TEXT("+3"),false,TEXT("带小数的好感上满额的 +3")},
  {46.f,46.7f,TEXT("+0.7"),false,TEXT("小于一点但会进位的增量")},
  {20.f,15.f,TEXT("-5"),false,TEXT("扣分")}};
 for(const auto& C:Cases){
  const FString Shown=OKStreetFormatFavorDelta(C.Before,C.After);
  if(!Shown.Contains(C.Has))AddError(FString::Printf(TEXT("%s：%.1f → %.1f 显示「%s」，应含「%s」"),C.Why,C.Before,C.After,*Shown,C.Has));
  if(!C.Zero&&Shown==TEXT("+0"))AddError(FString::Printf(TEXT("%s：增量不是 0 却显示成「+0」"),C.Why));
  if(C.Zero&&Shown!=TEXT("+0"))AddError(FString::Printf(TEXT("%s：0 显示成「%s」，看起来像有涨"),C.Why,*Shown));
  if(FMath::Abs(C.After-C.Before)>=1.f&&Shown.Contains(TEXT(".")))AddError(FString::Printf(TEXT("%s：满额的整数被改成「%s」"),C.Why,*Shown));
 }
 return true;
}
#endif
