#pragma once
#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "Templates/Function.h"
#include <source_location>
#include "Commandlets/Commandlet.h"
#include "OKStreetSocialScene.generated.h"

struct FOKStreetSceneState;

// The street UI's regions (AOKStreetSocialScene::RefreshUI): a refresh rebuilds only the regions it names; the shell (layout,
// maps, clock, lifts) is built once and again only for Shell (a language change).
namespace OKStreetUi {
 enum : uint32 { Right=1, Shop=2, Debug=4, Bottom=8, History=16, Apps=32, All=63, Shell=64 };
}

// Independent environment, with player-selected APNGs prepared at runtime.
UCLASS()
class OPENKOIKATSU_API AOKStreetSocialScene : public AActor {
 GENERATED_BODY()
public:
 AOKStreetSocialScene();
 virtual ~AOKStreetSocialScene();
 virtual void BeginPlay() override;
 virtual void Tick(float DeltaSeconds) override;
 virtual void EndPlay(const EEndPlayReason::Type Reason) override;
 // Plan §16 P12: the whole simulated state as JSON (ok.Street.Inspect).
 FString InspectJson(const FString& Only);
 // ok.Street.Test (OKStreetSocialInspector.inl): timing the tests cannot reach by hand, run now for the control channel's
 // game_exec. "touch [region]" clicks her body with the touch ray (0 head, 1 cheek, 2 hand, 4 chest); "autosave" runs the
 // background autosave now and says whether it saved or waited (a refused confession still being voiced, R16-5).
 FString TestCommand(const TArray<FString>& Args);
 // Plan §15 apps: a button press that only produced a message (refused, not enough money...) must still show it.
 FString FinMessageNow() const;
 void FinClickDone(const FString& MessageBefore);
private:
 TSharedPtr<FOKStreetSceneState> State;
 // Settings menu (OKStreetSocialSettings.inl): the API key boxes (UMG, so ok-game-mcp ui_set can fill them).
 UPROPERTY(Transient) TObjectPtr<class UEditableTextBox> SettingsDeepSeekBox;
 UPROPERTY(Transient) TObjectPtr<class UEditableTextBox> SettingsAliyunBox;
 FString PlayerSettingsPath() const; // player.json beside the save: the player's settings, keys included
 void LoadPlayerSettings();
 void SetVoiceMode(const FString& Mode); // builtin | tts | cloud | off
 void SetAsrMode(const FString& Mode); // local | cloud
 void SaveApiKeys();
 void PrepareCloudVoices(); // ok-tts /voice/prepare: design this world's cloud voices ahead (OKStreetSocialVoice.inl)
 void PushCloudSetting(bool Voice); // tell ok-tts (Voice) or ok-asr whether to use the cloud now
 void ToggleSettingsMenu();
 void RebuildSettingsPanel();
 FString VoiceModeLabel(const FString& Mode) const;
 // Conversations as galgame scenes (OKStreetSocialGalgame.inl).
 TSharedPtr<struct FOKStreetGalgame> Galgame;
 void TickGalgame(float Dt);
 void TickVR(float Dt,bool bInput);void VRPanels();void VRCamera();bool VRTalkMarker(const FVector& Head);void EndVR(); // OKStreetSocialVRScene.inl: the street through a headset
 bool GalgameShowsDialogue() const; bool GalgameHidesDialogueBox() const; float GalgameDialogueLift() const;
 bool GalgameReplays() const; // replayed history lines become galgame scene lines (OKStreetSocialGalgame.inl)
 void SkipGalgameLine(); // a click, Enter or Space during a scene: the line on screen ends now (its voice stops)
 // Rollback of a scene (OKStreetSocialGalgame.inl): a point to come back to before each of his lines, and back to the
 // line the wheel scrolled to once he says something there (her memory, mind, history and relation with it).
 void GalgameCheckpoint(int32 Character,const FString& Id); void GalgameRollBack(const TArray<FString>& Ids); // Ids: who was in the talk (all of them in a group)
 FString JudgePlanLine(int32 Character) const; // OKStreetSocialDirector.inl: her day ahead with place ids, for the judge
 void EndGalgame();
 void GalgameWalkFocus(FVector& Focus,FVector& Pivot); // the street camera between him and her while they walk and talk
 void GalgameHideForPrivate(); // the street's box off while the one-on-one scene is up (the street does not tick there)
 double SceneTime() const;
 // Marks regions dirty (OKStreetUi, all of them by default); they are rebuilt once at the start of the next tick, however
 // many handlers asked (Where: the asking call, for ok.Street.LogUiRebuilds).
 void RefreshUI(uint32 Regions=OKStreetUi::All,std::source_location Where=std::source_location::current());
 void RebuildUI(uint32 Regions=OKStreetUi::All);
 void ExecuteFreeTalkAction(int32 Character,const FString& Id,const FString& Action);
 bool PartyCanJoin(int32 Girl,FString* Why=nullptr) const;
 bool PartyJoin(int32 Girl);
 void PartyLeave(int32 Girl,const FString& Why);
 void PartyFarewell(int32 Girl);
 void PartyHandOver(int32 From);
 void PartyStartLeaving(int32 Girl,bool AskOthers);
 void PartyRetain(int32 Girl);
 // The heroines' feelings for each other (OKStreetSocialBonds.inl).
 FString OrientationOf(int32 G) const;
 void SetOrientation(int32 G,const FString& Orientation);
 float BondOf(int32 A,int32 B) const;
 FString BondStageOf(int32 A,int32 B) const;
 void BondEventIn(struct FOKStreetStore& Store,int32 A,int32 B,const FString& Event);
 void BondEvent(int32 A,int32 B,const FString& Event);
 TSharedRef<class FJsonObject> BondFacts(const struct FOKStreetStore& Store,int32 G) const;
 bool BondApply(struct FOKStreetStore& Store,const class FJsonObject& Outcome);
 void TickBonds();
 int32 BondMood(int32 Girl,const TArray<int32>& Others,int32* Who) const;
 FString BondText(const TArray<int32>& Members) const;
 FString BondPanelText(int32 G) const;
 // The card game 吹牛 with the group, indoors (OKStreetSocialBluff.inl).
 TArray<int32> BluffGroup() const;
 bool BluffCanStart(FString* Why) const;
 void StartBluff();
 FString BluffSeatName(int32 Seat) const;
 void BluffPlay(int32 Seat,const TArray<int32>& Cards,int32 Claim=-1);
 void BluffPass();
 void BluffChallenge(int32 Seat);
 void BluffNextTurn();
 void BluffToggle(int32 Card);
 void BluffPlayerPlay();
 void BluffHeroinePlay(int32 Seat);
 void TickBluff();
 void EndBluff(const FString& Why,int32 Winner);
 void BluffUI(const TSharedRef<class SVerticalBox>& Box);
 void BluffSay(const TArray<int32>& Seats,const TArray<FString>& Lines);
 bool BluffSpeaking() const;
 bool BluffHear(const FString& Text);
 TSharedPtr<class FJsonObject> BluffStep(const TSharedRef<class FJsonObject>& Action); // one action through bluff.rs bluff_step
 TSharedRef<class SWidget> BluffHandWidget(); // his hand in front of him, bottom of the screen
 void TickParty(float Dt);
 void SendPartyTalk(const FString& Text);
 void FinishPartyTalk(const FString& Text,const TArray<int32>& Members,const TSharedPtr<class FJsonObject>& Reply);
 void SpeakPartyLines(const TArray<int32>& Speakers,const TArray<FString>& Lines);
 void JudgeFreeTalk(int32 Character,const FString& Id,const FString& Said,const FString& Her,const FString& HerAction,const TArray<FString>& HerOrders);
 void JudgeHTalk(int32 Character,const FString& Said,const FString& Her);
 void JudgeNudgeLeave(int32 Character,const FString& Her,bool DryRun=false); // her answer to a silence nudge: does she leave now (R2 #31); DryRun only logs
 void SetCharacterRelationship(int32 Character,const FString& Stage);
 void SetCharacterStat(int32 Character,int32 Field,float Value);
 void RunPresentationProbe(double Now);
 bool ContactReady(int32 Character) const;
 bool ContactIdle() const;
 bool SeatedWith(int32 Girl) const;
 bool ContactLover(int32 Character) const;
 TArray<FVector> ContactRoute(const FVector& From,const FVector& To) const;
 TArray<FVector> CityRoute(const FVector& From,const FVector& To,float NearCm=0) const; // NearCm: GridRoute's
 void SelectContact(int32 Character);
 void NavigateGirl(int32 Character);
 void NavigatePoint(const FVector& Goal,const FString& Name);
 void StopNavigation(const FString& Notice);
 float StepNavigation(float Dt);
 void ToggleBigMap();
 void BeginPrivate(int32 Character,const FString& TryCard=FString(),int32 TryOutfit=-1); // TryCard: a piece being tried on, the high model only, no H scene (OKStreetSocialWardrobe.inl)
 void FinishPrivate();
 void ShowHResult(int32 Girl,const class FJsonObject& Answer);void CloseHResult(); // OKStreetSocialContacts.inl
 // Bookmarks and the time after an H scene (OKStreetSocialBookmarks.inl).
 void Bookmark(int32 Girl);FString BookmarkFacts(int32 Character,const FString& Said) const;TSharedRef<SWidget> BuildBookmarks(int32 Girl);TSharedRef<SWidget> BookmarkButton(int32 Girl);
 void BeginAfter(int32 Girl,const TSharedPtr<class FJsonObject>& Answer);void EndAfter(bool bShowResult);void TickAfter();
 void PregnancyDay();void TickPregnancy(); // OKStreetSocialPregnancy.inl
 bool TickPrivate(double Now);
 void TickContacts(float Dt,double Now);
 void RunContactsProbe(double Now);
 void ApplyMouseMode(bool Focused);
 void PickTopic(int32 Index);
 void AskHerTopic();
 void UseCollectedTopic(int32 No);
 void AdvanceCollectedTopic();
 void CompleteCollectedTopic();
 void RunCollectedTopicProbe();
 int32 TouchRay(const FVector& Origin,const FVector& Ray);
 void RunTouchReactionProbe(double Now);
 void Touch(int32 Region);
 void CompleteTouch();
 bool BeginTalk(int32 Character);
 void Topic(const FString& Category);
 void Farewell();
 void SendFreeTalk();
 // Every model call goes through the heroine mind (ok-mind, Rust): a chat job, and what to do with its answer.
 uint64 SubmitMindChat(const FString& Tag,const FString& Priority,const TArray<TSharedPtr<class FJsonValue>>& Messages,int32 MaxTokens,float Temperature,TFunction<void(bool,const FString&,const FString&)> Done);
 void FinishFreeTalk(int32 Character,const FString& Id,const FString& Text,const struct FOKFreeTalkReply* Reply,const FString& Failure);
 bool SubmitFreeTalkToMind(int32 Character,const FString& Id,const FString& System,const FString& UserMessage,const FString& Text);
 void HandleMindTalk(const TSharedPtr<class FJsonObject>& Result);
 void MindObserve(int32 Character,const FString& Kind,const FString& Summary,const FString& Place,float Importance=-1.f,const TCHAR* Type=TEXT("observation"));
 void MindEndOfDay();
 void HandleReflect(const TSharedPtr<class FJsonObject>& Result);
 FString MindRecallText(const FString& Id,const FString& PlayerText);
 void MindRequestProfiles();
 void MindSummarize(int32 Character);
 TSharedPtr<class FJsonObject> MindBiasAnswer(int32 Character,bool bStatus) const;
 void FillMindStatus(int32 Character,struct FOKFreeTalkStatus& Status);
 void ApplyMindRelation(int32 Character,const TSharedPtr<class FJsonObject>& RelDelta,const FString& Emotion);
 FString OpenChoice(int32 Heroine,const FString& Kind,const FString& Label,const TArray<FString>& Options,const FString& HerLean,float HerInsist,double Seconds,TFunction<void(const FString&)> OnResolve);
 bool ResolveChoice(const FString& Id,const FString& Option,float PlayerInsist);
 void TickChoices();
 FString MindPanelText(int32 Character) const;
 void ApplyMindExpression(int32 Character,const FString& Emotion,const struct FOKFreeTalkReply* Reply=nullptr);
 void LoadCatalog();
 FDateTime StreetNow() const;
 FString ShopPlaceHere() const;
 // OKStreetSocialServices.inl: what he can do on his own at a counter (ok-rules services.rs), as buttons under the shop rows.
 TSharedRef<FJsonObject> BagRequest(const TCHAR* Rule) const; void BuildBagRows(const TSharedRef<SVerticalBox>& Panel); void UseBagItem(const FString& Item,const FString& Action); float BikeScale() const; bool IndoorsNow() const; // OKStreetSocialBag.inl
 FString PlaceHintHere() const; // OKStreetSocialServices.inl: why a place has nothing for him alone
 FString ServicePlaceHere() const;
 TSharedRef<class FJsonObject> ServiceRequest(const TCHAR* Rule,const FString& Place) const;
 void BuildServiceRows(const TSharedRef<class SVerticalBox>& Panel);
 void DoService(const FString& Place,const FString& Id);
 FString HerCounterHere(int32 Girl) const; // the shop she works in when he is at its counter (OKStreetSocialEconomy.inl)
 void RecordPayAgreed(int32 Girl,const FString& How,const FString& Going=FString()); // OKStreetSocialEconomy.inl; Going: what they set off to do now (the judge's do_now)
 FString PayAgreed(int32 Girl) const; // OKStreetSocialEconomy.inl
 FString OutingShop(int32 Girl) const; // OKStreetSocialEconomy.inl
 FString OrderShopHere(int32 Girl) const; // OKStreetSocialEconomy.inl
 bool MindProfilesReady() const; // OKStreetSocialSchedule.inl
 int32 ShiftUntil(int32 Character) const; // OKStreetSocialInvite.inl
 bool SeesHim(int32 I) const; // OKStreetSocialEncounter.inl
 // What decides whether Viewer (a heroine slot, 0 none) at From sees To: distance, floor, sleep, walls (OKStreetCanSee).
 struct FOKStreetSightFacts SightFacts(const FVector& From,const FVector& To,int32 Viewer,float RangeCm,FString* Blocker=nullptr) const;
 void MovePromiseWith(int32 AppointmentId); // OKStreetSocialAppointments.inl
 void ToldAboutRival(int32 Character,const FString& Name); // OKStreetSocialMind.inl
 bool PlaceClosedAt(const FString& PlaceId,const FDateTime& When,FString& Why) const; // OKStreetSocialEconomy.inl
 int32 FloorHere(const FString& Place) const; // OKStreetSocialEconomy.inl
 TArray<const struct FOKStreetCatalogItem*> ItemsHere(const FString& Place) const;
 FString ResolveItemId(const FString& Id,const FString& Place) const; // OKStreetSocialEconomy.inl
 bool SoldHere(const struct FOKStreetCatalogItem& Item,const FString& Place) const;
 void SetDrinkOptions(struct FOKStreetCartLine& Line,const FString& Sweet,const FString& Ice,FString* Refused=nullptr,const struct FOKStreetCartLine* Keep=nullptr) const; // OKStreetSocialEconomy.inl
 FString DrinkMenuNote(const struct FOKStreetCatalogItem& Item) const;
 FString DishName(const struct FOKStreetCatalogItem& Item,const FString& Sweet,const FString& Ice) const;
 void ChangeDrinkOptions(int32 Girl,const FString& Said,bool ForHer,const FString& Sweet,const FString& Ice);
 bool PlaceClosedNow(const FString& PlaceId,FString& Why) const;
 bool CommitStore(struct FOKStreetStore&& Candidate);
 TSharedPtr<class FJsonObject> ProfileOf(int32 Character) const;
 // Who is around her for a confession (talk.rs shy_crowded): profile, others_near, place, hours; with Key only a cheap
 // key of those that changes when the answer may (R17-9).
 TSharedPtr<class FJsonObject> ConfessCrowdFields(int32 Girl,FString* Key=nullptr) const;
 float SatietyMax(int32 Character) const; // her appetite, profile satiety_max 50..1000, 100 ordinary (R3-269)
 float MoodNow(int32 Character) const; // her spirits now, -100..100 (relation.rs mood_at)
 void AddToCart(const FString& ItemId,bool ForHer);
 int32 CartTotal() const;
 void StartCheckout(int32 ForHer=INDEX_NONE); // ForHer: the girl whose order it is (on arrival she is not his talk partner yet)
 void FinishCheckout(const FString& Option,int32 Her,const FString& AsGirl=FString()); // AsGirl: settle that girl's dishes as hers (a group table)
 void SettleGroupOrder(int32 Partner);
 bool HasDishLike(int32 Who,const struct FOKStreetCatalogItem& Item) const;
 bool DishComing(int32 Who,const FString& ItemId) const; // this very item on the table, in the basket or carried for Who
 // Languages and regions (OKStreetSocialLocale.inl).
 FString T(const TCHAR* Key,const FStringFormatNamedArguments& Args=FStringFormatNamedArguments()) const;
 FString Money(int64 Amount) const;
 FString HomeRegion(const FString& Lang) const; // OKStreetSocialLocale.inl
 void LoadUiTexts();
 void NameCollectedTopics(); // OKStreetSocialLocale.inl
 void SetLanguage(const FString& Lang,bool FollowRegion=true);
 // The characters' look (player.json "render_style": koikatsu | hg; ok.RenderStyle, Plugins/OKHGShading). Materials
 // are made when a character loads, so a change saves "auto" and starts the map again on it.
 FString RenderStyle() const;
 void SetRenderStyle(const FString& Style);
 bool ApplyRenderStyleSetting(const FString& Style); // the cvars only (startup, from player.json)
 FString RenderStyleLabel(const FString& Style) const;
 // Lit / unlit characters (player.json "lit"; OKLitSwap.h), live.
 void SetLit(bool bOn);
 // Regions (OKStreetSocialLocale.inl; the rules decide every amount, ok-rules region.rs): an amount of the scene's own
 // in the save's region (kind: cash | wage | salary | rent | property | goods | price, or a [fixed] key), the save moved
 // to another region (all its money converted by the rules), and finance's yuan wallet amounts crossing to the region.
 int64 Local(const TCHAR* Kind,int64 Base) const;
 int64 MoneyIn(const FString& Text) const; // an amount box (major unit) -> kept amount
 FString MoneyBox(int64 Amount) const;
 void ChangeRegion(const FString& To);
 int32 FillSubtitleScripts(); // OKStreetSocialLocale.inl
 // Save slots and the start menu (OKStreetSocialSaves.inl).
 FString SaveSlotDir(const FString& Slot) const;
 FString SaveSlotName(const FString& Slot) const;
 FString SaveSlotSummary(const FString& Slot) const;
 void ApplyPendingSave();
 bool SaveToSlot(const FString& Slot,bool Background=false);
 void RestartWithSave(const FString& Action,const FString& Slot);
 void OpenSaveMenu(const FString& Mode);
 void CloseSaveMenu();
 void TickSaves();
 TSharedRef<class SWidget> BuildSaveMenu();
 // The roster menu (OKStreetSocialRoster.inl): who lives in this world, cards dropped or copied into the heroine folder
 // (original KKS cards made into OK cards), and this save's own settings and memories for each heroine.
 void OpenRoster();void CloseRoster();void RosterRebuild();TSharedRef<class SWidget> BuildRosterPanel();TSharedRef<class SWidget> RosterDropZone();
 void RosterRun(const FString& Command,const TArray<FString>& Files);void RosterApply();
 // Her voice from a WAV the player picks (a file dialog), kept in her card by the TTS server (OKStreetSocialVoicePick.inl).
 void PickVoiceWav(int32 Her,const FString& RosterPath);
 void RosterEditHer(int32 Her,const FString& Tab);void RosterSaveSettings();void RosterSaveMemory();void RosterForgetContext();
 bool ApplyRosterToManifest(const FString& ManifestPath,FString& Json);void ApplyHeroineSettings();
 FString RosterLiveDir() const;
 TSharedPtr<FJsonObject> FinWallet(const TCHAR* Dir,const FString& Op,const TSharedPtr<FJsonObject>& Value) const;
 FString CardTableOuting(const FString& Said); // the activity to walk to for cards agreed on outdoors (bluff.rs card_table_place) // the place he names in what he said (social.rs place_named), "" if none // Who (0: him) has one of these (a meal, a drink) on the table, unfinished, or in the cart
 void BuyForGift(const FString& ItemId);void HerBuys(int32 Her,const FString& ItemId);
 void StartGift(const FString& ItemId);
 void FinishGift(int32 Her,const FString& ItemId,const FString& Option,float Score);
 void BuildMailRows(const TSharedRef<class SVerticalBox>& Panel); void SendMail(int32 Girl,const FString& Item); void DeliverMail(); // OKStreetSocialMail.inl
 // The clinics and the salon (OKStreetSocialClinic.inl): offered to her, done when she says yes; her restyled card.
 TSharedPtr<class FJsonObject> ClinicRequest(int32 Her,const FString& ItemId,const FString& From,const FString& Color);
 void OfferClinic(int32 Her,const FString& ItemId,const FString& From,const FString& Color);
 void FinishClinic(int32 Her,const FString& ItemId,const FString& Option,const FString& From,const FString& Color);
 FString RestyledCard(int32 Her,FString& Error,const struct FOKStreetCatalogItem* Trying=nullptr);
 bool HairDyeable(int32 Her);
 FString ApplyAppearanceToSelection(const FString& ManifestPath,const FString& Json);
 void AddClinicRows(const TSharedRef<class SVerticalBox>& List,const struct FOKStreetCatalogItem& Item,int32 Her);
 // Her clothes (OKStreetSocialWardrobe.inl).
 TSharedPtr<class FJsonObject> WardrobeOf(int32 Her,const struct FOKStreetCatalogItem* Trying=nullptr);
 void OfferClothes(int32 Her,const FString& ItemId);
 void FinishClothes(int32 Her,const FString& ItemId,const FString& Option);
 void TryClothes(int32 Her,const FString& ItemId);
 void ChangeClothes(int32 Her,const FString& ItemId,bool On);
 void BuyForMe(const FString& ItemId); // his own clothes (catalog clothes.for him/both): ext.wardrobe.player
 FString WardrobeKey(int32 Who) const; // whose wardrobe in ext.wardrobe: 0 his ("player"), a heroine by her stable id
 FString DressedCard(int32 Her);
 void AddClothesRows(const TSharedRef<class SVerticalBox>& List,const struct FOKStreetCatalogItem& Item,int32 Her);
 void AddWardrobeRows(const TSharedRef<class SVerticalBox>& List,int32 Her);
 void StartLoan(int32 Amount);
 void InitWalletFromProfile(const FString& Id,const TSharedPtr<class FJsonObject>& Profile);
 void BuildShopPanel(const TSharedRef<class SVerticalBox>& Box);
 // The shop's menu as a paper card for the middle of the screen: its dishes by section, name ... price, the order buttons.
 TSharedRef<class SWidget> BuildMenuCard(const FString& Title, int32 Her);
 FString PlaceHere(const FVector& Where) const;
 FString SceneLine(int32 Character) const;
 void TickNeeds();
 void FeedHer(int32 Character,const TMap<FString,float>& Effects);
 float MoneyStressOf(const struct FOKStreetRelation& R,const TSharedPtr<class FJsonObject>& Profile,bool& Secret) const;
 bool DoAct(int32 Character,const FString& Act);
 float PlayerLook() const;
 float AppealOf(int32 Character) const;
 FString RollInviteStance(int32 Character);
 bool InviteAllowed(int32 Character,const FString& Action,FString& Why);
 void SetFollowMode(int32 Mode);
 float StepOutingLed(float Dt);
 void TickApproach();
 void StepApproach();
 void YandereComes(int32 Girl); // a yandere lover told the date is off comes to him (R3-268, OKStreetSocialInvite.inl)
 void CallToCancel(int32 AppointmentId); // the appointment's "call her to cancel" button (OKStreetSocialPhoneInbox.inl)
 void AddSecondSleeper(int32 First,const struct FOKStreetPlace* Place,const FString& FirstBed);
 void RequestIntimacy(int32 Character,bool bHerIdea);
 void AskIntimacyWish(int32 Character); // her wish to be close, as a choice he answers (OKStreetSocialLife.inl)
 void TickIntimacy();
 // Status "asked": her request ("can you come for me at ten?") not answered yet; a meeting he agrees to with her near
 // that time makes it a real one (pending). Unanswered, it lapses without a stood-up (social.rs appointments_tick).
 int32 AddAppointment(const FString& Kind,int32 Heroine,const FString& Place,int64 Start,int32 Grace,const FString& Label,int32 Minutes=0,const FString& Status=TEXT("pending"));
 int32 CharacterOf(const FString& Id) const;
 int32 PatienceOf(int32 Character) const;
 void KeepNowMeetingFaceToFace(int32 Character);
 void AddPromiseFromChat(int32 Character,const FString& Day,const FString& Time,const FString& Place,const FString& What,const FString& Words,const FString& His,bool bReplaces=false,float Hours=0);
 void CancelPromiseWith(int32 Character,const FString& Scope=FString());
 void KeepPromiseNow(int32 Character);
 void CancelAppointment(int32 AppointmentId); // one pending appointment, from the list (the cost: social.rs appointment_cancel)
 void BuildAppointmentRows(const TSharedRef<class SVerticalBox>& Panel);
 bool Blacklisted(const FString& Place,int32* DaysLeft=nullptr) const;
 const struct FOKStreetAppointment* AppointmentBefore(int64 UntilMinute) const;
 void TickAppointments();
 void SetAsideAbsentMeetings(); // OKStreetSocialAppointments.inl (series.rs appointments_cast)
 bool PayEntry(const FString& Place,int32 MinutesInside,bool* bRefused=nullptr); // OKStreetSocialEconomy.inl (shop.rs entry_fee); false: ask again next minute; bRefused: he could not pay
 int32 EntryCompanion(const FString& Place) const; // the girl who walks in with him (her ticket is bought with his), or INDEX_NONE
 FString TaskListText() const;
 struct FSlateColor TaskListColor() const;
 void NavigateToNextAppointment();
 bool BusyWithPlayer(int32 I) const;
 FVector SpotFor(int32 I,const FString& PlaceId,const FString& Kind,float& Yaw) const;
 void ConfessionWitnessed(int32 Girl,const TCHAR* Outcome); // the heroines near him saw him confess to her (OKStreetSocialMind.inl)
 void MakeRoomAround(int32 Partner); // heroines her plan stood at his table walk to another spot (OKStreetSocialSchedule.inl)
 void StandAtWork(const FString& PlaceId,const TArray<FString>& Stations=TArray<FString>()); // his shift starts: at his job's station, else behind the counter (OKStreetSocialJobs.inl)
 void PlanAll();
 const struct FOKStreetPlanBlock* BlockNow(int32 I,int32 Minute,int32* Index=nullptr) const;
 void TickSchedules();
 void PlanPromisesToday(int32 Heroine); // OKStreetSocialAppointments.inl
 FString PlanText(int32 I) const;
 FString SpokenName(int32 G) const; // OKStreetSocialParty.inl
 bool AtPlace(const FString& Id) const; // OKStreetSocialParty.inl
 int32 ManagerAt(const FString& Place) const;
 void ApplyJob(const FString& JobId);
 void Hire(const FString& JobId,bool Accepted);
 void BookShift(const FString& JobId,int32 Shift);
 void TickJobs();
 void EndShift(bool Early);
 void BuildJobRows(const TSharedRef<class SVerticalBox>& Panel);
 void NoteShiftChat();
 TCHAR DramaModeOf(int32 I) const;
 void RefreshDramaCast() const;
 TSharedRef<class FJsonObject> RulesListener(int32 I) const;
 int32 FoilOf() const;
 void MakeRumor(int32 About,const FString& Kind,const FString& Text,float Heat,bool bSecret,float SeenFavor=0.f);
 void ApplyJealousyNews(int32 Listener,const FString& AboutId,float Confidence);
 FString HeardText(int32 Character) const;
 void Encounter(int32 A,int32 B,bool bOverheard);
 void MindNote(int32 Character,const FString& Text);
 void RequestOverheard(int32 A,int32 B);
 void HandleOverheard(const TSharedPtr<class FJsonObject>& Result,int32 A,int32 B);
 void TickEncounters();
 bool RainingAt(int32 Day,int32 Minute) const;
 FString HolidayOn(int32 Day) const;
 bool BirthdayOf(int32 I,int32 Day) const;
 FString TodayText(int32 Character) const;
 // OK mod hooks street.* (OKStreetSocialMods.inl, Docs/OK_MOD_HOOKS.md §8).
 TSharedRef<class FJsonObject> ModsPayload() const;
 TSharedRef<class FJsonObject> ModsHeroine(int32 Character) const;
 TSharedPtr<class FJsonObject> ModsHook(const TCHAR* Name,const TSharedRef<class FJsonObject>& Payload,const TArray<FString>& Only=TArray<FString>());
 void ModsEnsureLoaded();
 void ModsHeroineEvent(const TCHAR* Name,int32 Character,const TFunction<void(class FJsonObject&)>& More=nullptr);
 void ModsDayChanged();
 TArray<FString> ModsTalkFacts(int32 Character) const;
 void ModsTick(); // street.period_change, street.arrive (OKStreetSocialMods.inl)
 void ModsFollow(const FString& Mod,const TSharedPtr<class FJsonObject>& Json); // one mod's answer (OKStreetSocialMods.inl)
 void ModsListenKeys(); // mod hotkeys (FOKModKeys, OKStreetSocialMods.inl)
 void ModsMergeStreetData(); // mods' street tables: goods into the catalog, topics into her prompt (OKStreetSocialMods.inl)
 void ModsAction(int32 Girl,const FString& ActId,const struct FOKHeroineArgs& Args,const struct FOKHeroineResult& Out,const FString& Here); // street.action (OKStreetSocialHeroine.inl)
 void TickInitiative();
 void TickDirector();
 void CheckBirthdays();
 // Plan §15 money outside the wallet: OKStreetSocialFinance.inl and OKStreetSocialFinanceApps.inl.
 TSharedPtr<class FJsonObject> Fin(const FString& Op,TSharedPtr<class FJsonObject> Args,FString& Error);
 FString FinQueryText(const FString& Op,TSharedPtr<class FJsonObject> Args);
 TSharedPtr<class FJsonObject> FinAnswer(const FString& Op,const FString& Out,FString& Error);
 void FinishFinTick(bool bOk,const FString& Out,const FString& Error,int64 Asked);
 void WaitFinQuery();
 bool SpendCash(int64 Amount,const FString& Why);
 void GainCash(int64 Amount,const FString& Why);
 void FinRelation(const FString& Id,float Admiration,float Mystique,float Trust);
 void TickFinance();
 void HandleFinanceEvent(const TSharedPtr<class FJsonObject>& E);
 void TickHeroineFinance();
 void HandleFinanceReply(int32 Character,const TSharedPtr<class FJsonObject>& Predict,const TSharedPtr<class FJsonObject>& Trade,const TSharedPtr<class FJsonObject>& Bet);
 FString ComputerHere(FString* Why=nullptr) const;
 void TickComputer();
 FString FinanceSceneText() const;
 void OpenApp(const FString& Name,bool ReadOnly);
 void CloseApp();
 void RefreshAppData(bool Full);
 void PopulateApp();
 TSharedRef<class SWidget> BuildAppOverlay();
 TSharedRef<class SWidget> BuildLotteryApp();
 TSharedRef<class SWidget> BuildScratchApp();
 TSharedRef<class SWidget> BuildWebApp();
 TSharedRef<class SWidget> BuildAtmApp();
 TSharedRef<class SWidget> BuildTerminalApp(bool Cn);
 void BuyLotto(int32 Quick);
 void PlaceBetSlip();
 void PickHerNumbers();
 void StartScratch(const FString& Theme);
 void SubmitOrder();
 void TransferMarket(bool Deposit);
 void BuildFinanceRows(const TSharedRef<class SVerticalBox>& Panel);
 // Plan §15 P10 / P11: OKStreetSocialVenture.inl.
 int32 StartEntrust(int32 Heroine,const FString& Kind,int64 Amount,int32 Days);
 void SettleEntrust(int32 EntrustId,int64 Total,const FString& Split);
 void TickVentures(struct FOKStreetStore& Candidate);
 bool FoundCompany(const FString& Name,const FString& Office);
 void OfferJob(int32 Heroine,const FString& Role,int64 Pay,bool TitlePublic,bool Exclusive);
 void FireStaff(const FString& Id);
 TSharedRef<class SWidget> BuildVentureApp();
 bool ProbePress(const FString& Label,FString& Why,int32 Nth=0);
 void StartControlServer();
 void TickControl();
 bool ProbeAction(const FString& Label,FString& Why);
 bool AtLotteryCounter() const;
 float NpcIdleTick(struct FOKStreetAgentSim& Agent,float Walk,double Now);
 void TickCommutes(float Dt);
 void TickCounterProximity();
 void FarewellCompanion();
 // Bank, net worth, alerts, heroines' own accounts: OKStreetSocialBank.inl.
 int64 NetWorthOf(const struct FOKStreetStore& C,TArray<TPair<FString,int64>>* Parts=nullptr);
 void BankDaily(struct FOKStreetStore& C);
 void RefreshFeesDue() const;
 TSharedPtr<class FJsonObject> BankRequest(const struct FOKStreetStore& C,const FString& What,int64 Amount,int32 Arg) const;
 bool PayByCard(struct FOKStreetStore& C,int64 Amount,const FString& Place,const FString& Why,const TCHAR* Category=TEXT("shopping"));
 void BankAction(const FString& What,int64 Amount,int32 Arg);
 bool PhoneCutOff(FString* Why=nullptr) const;
 bool DormLocked(FString* Why=nullptr) const;
 void TickHeroineInvest();
 void AdviseHeroine(int32 Heroine,const FString& Code,const FString& Side);
 void HandleAdviceResult(const TSharedPtr<class FJsonObject>& E);
 void BuildHerInvestRows(const TSharedRef<class SVerticalBox>& Box);
 TSharedRef<class SWidget> BuildBankTab();
 void AddAlert(const FString& Kind);
 void CheckBankruptcy();
 void GoBankrupt();
 TSharedRef<class FJsonObject> RulesLovers() const;
 void FatherRescue();
 TSharedRef<class SWidget> BuildBankruptApp();
 // Campus: OKStreetSocialCampus.inl.
 struct FOKStreetAcademic* AcademicOf(struct FOKStreetStore& Store,int32 Character);
 void TickAcademics();
 bool StudyPlaceHere(FString* Why=nullptr) const;
 int32 StudyPartner() const;
 void ToggleStudy();
 bool StairHere(int32& PlaceIndex,int32& Floor) const;
 void TakeStairs(int32 Dir);
 void TickCampusProximity();
 FString OfficeHere() const;
 FString AcademicText(int32 Character) const;
 void BuildCampusRows(const TSharedRef<class SVerticalBox>& Panel);
 TSharedRef<class SWidget> BuildCampusApp(bool bOffice);
 void CampusAction(const FString& Action,const FString& Dept);
 void TickUiProbe();
 void EatFromBag(const FString& ItemId,bool Feed);
 FString MenuText(float Satiety=-1.f,float Appetite=1.f,int32 Girl=INDEX_NONE) const; // Appetite: 100 / her satiety_max (R3-269)
 bool TooFullFor(int32 Girl,const struct FOKStreetCatalogItem& Item,bool HerChoice=false) const; // OKStreetSocialMind.inl // with her satiety: what she could not finish now is marked
 void ApplyChoiceReply(int32 Character,const struct FOKFreeTalkReply& Reply);
 void SpeakFreeTalk(int32 Character,const TArray<FString>& Lines,int64 Serial);
 void RequestFreeTalkSegment(int32 Generation,int32 Index);
 void TickFreeTalkSpeech(double Now);void TickFreeTalkHisVoice(double Now);void TickDeferredNotes();bool HerReplyUnspoken() const;bool FreeTalkHisVoiceBusy() const;bool FreeTalkHerVoiceBusy() const;void GalgameDropGroupLines();
 void ApplyFreeTalkFavor(int32 Character,int32 Delta,const FString& Reason);
 void CancelFreeTalkVoice();
 FString FreeTalkFilePath(const TCHAR* Name) const;
 void FreeTalkEnsureLog();
 int64 FreeTalkAddLine(int32 Character,bool Player,const FString& Text);
 void FreeTalkSaveLog();
 void FreeTalkSaveMemory();
 int32 FreeTalkSlotOf(const FString& CharacterId) const;
 bool FreeTalkSpeakVoice(int32 Character,const FString& Path);
 void FreeTalkReplayToggle();
 void FreeTalkPlayLine(int64 Serial);
 void TickFreeTalkReplay(double Now);
 int32 FreeTalkPartner() const;
 void FreeTalkClose();
 void FreeTalkLiveSet(bool On);
 void FreeTalkLiveConnect();
 void FreeTalkSendNudge(bool Leaving);
 void FreeTalkSilentLeave();
 void FreeTalkLeave(const FString& Message);
 void TickFarewell();
 void TickFaceTalkPartner(bool Late=false);
 void TickRetryAction();
 void TickThenAction(); // the judge's then: what they agreed to do once this is over (OKStreetSocialLiveTalk.inl)
 void TickEnsureFreeTalk();
 void TickPlaceClosing();
 void TickNoticeAlone(); // OKStreetSocialServices.inl: alone, the last notice goes to the message box
 void BeginStroll(int32 Girl,FString& Error,bool bRun=false);
 void TickLiveTalkTest(double Now);
 void TickFreeTalkLive(double Now);
 FString FreeTalkLiveStatus() const;
 void FreeTalkMicToggle();
 void FreeTalkMicRefresh();
 void FreeTalkMicSelect(const FString& Name);
 void FreeTalkSetHeadphones(bool bOn);TSharedRef<class SWidget> MicPanel();void RefreshPrivateMic(); // OKStreetSocialLiveTalk.inl
 void SpawnStreetPlaces();
 void TickPlaceTour(double Now);
 void RideElevator(int32 PlaceIndex,int32 Floor);
 // Walk-in elevators (OKStreetSocialElevator.inl).
 void SpawnElevators();
 void DestroyElevators();
 void TickElevators(float Dt);
 void PlaceElevatorParts(int32 Index);
 void SetLiftDoorBlock(int32 Index,int32 Floor,bool Closed);
 bool LiftDoorwayBusy(int32 Index) const;
 void PressElevator(int32 Index,int32 Floor);
 void ElevatorDoorButton(int32 Index,bool Open);
 void LiftWalk(int32 Girl,const TArray<FVector>& Path);
 bool InElevatorCar(int32 Index,const FVector& Point) const;
 int32 ElevatorWithMale() const;
 int32 ElevatorLanding(int32 Index,const FVector& Point) const;
 int32 ElevatorOfPlace(int32 PlaceIndex) const;
 float StepLiftRide(float Dt);
 int32 AdvanceLiftRide(struct FOKStreetLiftRide& Ride,float Dt,float& Rate); // OKStreetSocialElevator.inl
 bool PlanNavLift(const FVector& Goal);
 TArray<FVector> WalkToLanding(const FVector& From,const FVector& Landing) const; // OKStreetSocialElevator.inl
 FVector NavApproachSpot(const FVector& Her) const; // OKStreetSocialContacts.inl
 FVector PlaceInsideSpot(const struct FOKStreetPlace& Place) const; // OKStreetSocialOuting.inl
 bool NavNeedsLift(const FVector& Goal) const;
 bool NavByShopStairs(const FVector& Goal); // OKStreetSocialCampus.inl: upstairs in a shop with no lift
 void MoveFloor(const FVector& To);
 // Lover moments (OKStreetSocialLover.inl): DoAct's kiss / embrace / hand / head pat, shown.
 void PlayLoverAct(int32 Girl,const FString& Act,int32 Reaction);
 // OKStreetSocialLover.inl: a gesture of motions.toml with her words; her next two-shot pose (empty: the next one).
 void PlayGesture(int32 Girl,const FString& Gesture,const FString& Emotion=FString(),float SpeechSeconds=0.f);
 // A rules answer's "reaction" {gesture, emotion} (motions.rs event_reaction): her face and gesture for an event that is
 // not a line of hers, shown whether or not the AI or the voice runs (bug list 6/12).
 void PlayRulesReaction(int32 Girl,const FJsonObject& Answer);
 // A rules answer's "line" (motions.rs event_line, invite.rs refusal_line): her words for that event, said when no model
 // speaks for her (OKStreetSaysRulesLine). What names the event in the log. True when she said it.
 bool SayRulesLine(int32 Girl,const FJsonObject& Answer,const TCHAR* What);
 bool SwitchPhotoPose(const FString& Pose);
 // OKStreetSocialLife.inl: the loop her schedule block shows (motions.toml, life), the same for the whole block.
 FString LifeClip(int32 Actor,const struct FOKStreetPlanBlock& Block);
 void ReadMotionTable();
 void StartLoverReaction(int32 Girl,const FString& Clip,float Seconds,const FString& MaleClip=FString(),const TCHAR* FemaleRecipe=nullptr,const TCHAR* MaleRecipe=nullptr);
 void TickLover();
 bool S_ValidGirl(int32 Girl) const;
 bool HandleWorldAct(int32 Girl,const FString& Kind,const FString& Arg);
 FString FreeTalkExtras() const;
 // Each heroine's own wake-up, departures and early arrivals (OKStreetSocialRoutine.inl), after PlanAll.
 int32 HerWage(const struct FOKStreetPlanBlock& W) const;
 bool MaskBroken(int32 Character,bool bPublic) const;
 void UnknownAct(int32 Character,const FString& Kind);
 FString InitiativeNudge(int32 I,bool bInvite);
 void StopLifePose(int32 Only=-1);
 void StopStrayPoses();
 void TickFreeTalkTrace(double Now);
 void TickOrderNotice();
 void TickServes();
 void TickMeal(float Dt);
 FString DishTableText() const;
 bool EatActBlocked(int32 Girl,const FString& Act);
 void PlaceChatOrder(int32 Her,const FString& HerSaid=FString()); // HerSaid: her line that ordered it (her own offer to pay)
 void TickShopArrival();
 bool InLifePose(int32 I) const;
 bool AsleepToHim(int32 I) const; // asleep in her bed and he is not her boyfriend: E does not wake her (R16-1)
 void SpawnLifeProps(struct FOKLifePose& Pose,bool SeatOnly=false);
 void TickPartySeats();void StopPartySeat(int32 Index);
 void StudiedTogether(int32 Girl,int32 Minutes); // OKStreetSocialCampus.inl
 void TickLife(float Dt);
 bool EntrustReminderDone(const struct FOKStreetAppointment& A) const;
 bool InitiativeFree(int32 I) const;
 void ReleaseFromSchedule(int32 I);
 bool SkipConfirmed();
 int32 HerShiftPay(int32 I,const struct FOKStreetPlanBlock& W,int32 Wage,int32 Minute);
 bool NothingGoingOn() const;
 bool NothingGoingOnExcept(int32 Girl) const;
 bool DoActHers(int32 Character,const FString& Act);
 void TickIntroFriend();
 bool SelfTextAllowed(int32 Girl);
 bool LiftWalkNear(int32 Index) const;
 void AbortSleep(const FString& Why);
 void PhoneSave();
 int32 RemoteKind(int32 Character) const;
 bool PanelConsent(int32 Girl,const FString& Action,bool bNotify=true);
 bool PrivateConsent(int32 Girl);bool PrivateConsentAsked(int32 Girl);
 // The heroine interaction module (OKStreetSocialHeroine.inl, OKStreetHeroine.h): every interaction goes through Interact.
 struct FOKHeroineResult Interact(int32 Girl,const FString& ActId,const struct FOKHeroineArgs& Args);
 void HeroineRefuseGate(int32 Girl,const FString& ActId,const class FJsonObject& Answer);
 void HeroineApplyRecord(int32 Girl,const class FJsonObject& Answer,const FString& Place);
 bool ApplyRulesRelation(const FString& Id,const class FJsonObject& Answer);
 void ApplyRulesEffects(struct FOKStreetStore& Candidate,const class FJsonObject& Answer);
 void FlushRulesEffects();
 void ApplyCompanyEffect(struct FOKStreetStore& C,const class FJsonObject& Effect);
 void HeroineNote(int32 Girl,const TCHAR* ActId,const FString& Text,const FString& Place,float Importance=-1.f,const FString& RumorDetail=FString());
 void HeroineCheckoutLean(int32 Girl,int32 Total,FString& Lean,float& Insist);
 bool HerTreatPromised(int32 Girl) const;
 void BuildHeroinePanel(const TSharedRef<class SVerticalBox>& Panel,int32 Her);
 float ChastityOf(int32 Girl) const;
 void InitStrangerCap(const FString& Id,const TSharedPtr<class FJsonObject>& Profile);
 void TickAutoFriendship();
 bool AloneConsent(int32 Girl,const TCHAR* What); // one-on-one / 更親密 with someone not his lover (chastity rule)
 void ActivityAftermath(const FString& ActivityId,int32 Girl,int64 StartMinute);
 void TickActivityWatch();
 void TickLifeBlocks();
 bool StartNpcLift(int32 I,const FVector& Spot,const FString& InPlace=FString());
 void TickNpcLifts();
 struct FOKStreetBias BiasOf(int32 Girl) const;
 bool InviteAllowedBiased(int32 Character,const FString& Action,FString& Why);
 void TickBiasActions();
 void BookTable(const FString& Place);
 FString SuspicionNote(int32 Girl) const;
 // OKStreetSocialPhoneInbox.inl
 bool PrepareFreeTalk(int32 Character,const FString& Text,struct FOKFreeTalkSettings& Settings,FString& System,FString& UserMessage,FString& Error);
 TArray<struct FOKStreetHistoryEntry>& HistoryOf(const FString& Id);
 bool OnPhoneWithHim(int32 Girl) const;
 FString HistoryPath(const FString& Id) const;
 void HistoryAdd(int32 Character,const FString& Kind,const FString& Who,const FString& Text,const FString& Place=FString());
 void MindRemember(int32 Character,const FString& Kind,const FString& Summary,const FString& Place,float Importance=-1.f,const TCHAR* Type=TEXT("observation"));
 FString HistoryPromptText(int32 Character);
 bool RemoteWith(int32 Character) const;
 FString RemoteDoing(int32 Character) const;
 int32 PhoneUnread(int32 Girl);
 void PhoneLoadSeen();
 void PhoneMarkSeen(int32 Girl);
 void PhoneOpen(int32 Girl);
 void PhoneSend();
 float PhoneAnswerChance(int32 Girl) const;
 void PhoneCall(int32 Girl);
 void PhoneHangUp();
 void ReachOutByPhone(int32 Girl);
 void PhoneAnswer(bool Accept);
 void QueueHerText(int32 Girl,const FString& Why,const FString& Kind,double DelaySeconds);
 void ComposeHerText(int32 Girl,const FString& Why,const FString& Kind,int32 Tries=0);
 void TickPhone();
 void TickStageTest();
 // OKStreetSocialCompany*.inl
 void RunFindLots();
 void TickCompanyWorld();
 struct FOKStreetUnitDef UnitOf(const FString& Unit) const;
 FString HoldingPlace(const struct FOKStreetHolding& H) const;
 FString CompanyHqPlace() const;
 void CompanyEnsure(struct FOKStreetStore& Store);
 // the companies through the rules (estate.rs): the world sent, the answer replayed
 TSharedRef<class FJsonObject> CompanyWorld(const struct FOKStreetStore& C,const TCHAR* Kind) const;
 void CompanyApply(struct FOKStreetStore& C,const class FJsonObject& Answer);
 bool CompanyAct(const FString& Action,TFunctionRef<void(class FJsonObject&)> Args);
 bool CompanyActOn(struct FOKStreetStore& C,const FString& Action,TFunctionRef<void(class FJsonObject&)> Args);
 TSharedPtr<class FJsonObject> CompanyView(const struct FOKStreetStore& C) const;
 bool CompanySettleMonth(struct FOKStreetStore& C);
 bool CompanyCommit(struct FOKStreetStore&& Candidate,const FString& Message);
 void CompanyRent(const FString& UnitId);
 void CompanyBuy(const FString& UnitId,bool bLoan);
 void CompanyBuild(const FString& UnitId,const FString& BuildingId);
 void CompanySetHq(const FString& UnitId);
 void CompanyLeave(const FString& UnitId);
 void CompanySell(const FString& UnitId);
 void CompanyPayOff(const FString& UnitId);
 void CompanyHire(const FString& ApplicantId,int64 Offer,const FString& UnitId);
 void CompanyFire(const FString& WorkerId);
 void CompanyRaise(const FString& WorkerId,int64 Pay);
 void CompanyAssign(const FString& WorkerId,const FString& UnitId);
 void CompanyDaily(struct FOKStreetStore& C);
 void TickCompany();
 FString CompanyPromptLine(int32 Girl) const;
 TSharedRef<class SWidget> BuildCompanyApp();
 void BuildCompanyRow(const TSharedRef<class SVerticalBox>& Panel);
 void CompanyShowAround(int32 Girl,const FString& UnitId);
 void TickCompanyTest();
 void TickHeroCompanyTest();
 struct FOKStreetHeroCompany* HeroCompanyOf(struct FOKStreetStore& C,const FString& OwnerId);
 FString UnitUser(const struct FOKStreetStore& C,const FString& UnitId) const;
 const struct FOKStreetHolding* LotHolding(const FString& UnitId,FString* User) const;
 FString HeroCompanyPlace(int32 Girl) const;
 int32 HeroOwnerAt(const FString& Place) const;
 void SyncHeroJobs();
 struct FOKCompanyWallet HeroWallet(struct FOKStreetStore& C,struct FOKStreetHeroCompany& H);
 void HeroOfferAnswer(const FString& OwnerId,bool Accept);
 void HeroJobQuit(const FString& OwnerId);
 void HeroJobPaid(struct FOKStreetStore& C,const FString& JobId,int64 Pay,int64 Minutes);
 void CompanyLeaseOut(const FString& UnitId,int64 Rent);
 FString WithholdPlayerWage(struct FOKStreetStore& C,int64 Gross,int64 Minutes);
 // his company's money to and from him (only under a name), and the books
 void CompanyInject(int64 Amount);
 void CompanyRepayOwner(int64 Amount);
 void CompanyBonus(int64 Amount);
 void CompanyDividend(int64 Amount);
 void CompanySetOwnerPay(int64 Pay);
 void CompanyAutoFund(bool bOn);
 int64 CompanyEquity(const struct FOKStreetStore& C) const;
 FString BookPath(const FString& Book) const;
 TArray<struct FOKBookEntry>& BookOf(const FString& Book);
 void BookAppend(const FString& Book,struct FOKBookEntry&& E);
 void TickBooks();
 FString BookTitle(const FString& Book) const;
 FString ExportBook(const FString& Book);
 TSharedRef<class SWidget> BuildAccountsApp();
 TMap<FString,FString> BooksSnapshot();
 void BooksRestore(const TMap<FString,FString>& Files);
 void TickAccountsTest();
 int32 BookGaps(int64 Since);
 void BuildPhoneRow(const TSharedRef<class SVerticalBox>& Panel);
 TSharedRef<class SWidget> BuildPhoneApp();
 const struct FOKStreetPlanBlock* LifeBlock(int32 I,int32 Minute) const;
 bool NextDay();
 bool StartSleep(const struct FOKStreetModelAnchor& Bed,const struct FOKStreetPlace* Place,int32 Girl,bool bNap=false);
 void TickSleep();
 void StartCalendarAndMind();
 void TickCalendarAndMind();
 void SaveCalendar();
 int64 SkipWakeMinute() const; // OKStreetSocialLife.inl
 bool SkipToNextMorning();
 void TickSolo();
 void EndSolo();
 void TickRestroom();
 void TickArousal(float Dt); // her desire past 100: flushed, and near him dripping (OKStreetSocialArousal.inl)
 void EndRestroom(bool Returned);
 void DestroyStreetPlaces();
 TArray<FVector> PlaceRoute(const FVector& From,const FVector& To) const;
 // One walking step for him: straight, else sliding along the obstacle; never trapped inside one. Returns From if stuck.
 FVector StreetStep(const FVector& From,const FVector& Direction,float Distance) const;
 // Grid A* over the walkable street at From's floor (lazy 40 cm cells, same clearance as walking). Empty if none.
 TArray<FVector> GridRoute(const FVector& From,const FVector& To,float NearCm=0) const; // NearCm: FOKStreetGridSearch's
 // GridRoute's search a slice at a time (Deadline: FPlatformTime seconds): true once done, the route in its Route.
 bool GridSearchStep(struct FOKStreetGridSearch& G,double Deadline) const;
 // PlaceRoute's waypoint graph (another floor, or no grid way).
 TArray<FVector> PlaceRouteWaypoints(const FVector& From,const FVector& To) const;
 // A heroine's walk whose route is searched a slice a frame (TickRouteJobs) instead of all in the frame that asks.
 void QueueHeroineWalk(int32 I,const FVector& From,const FVector& To,bool Leave,bool HasFinal,const FVector& Final,const FVector& Fallback,float Yaw,const FString& Place);
 void FinishHeroineWalk(int32 I,const struct FOKStreetPendingMove& Move,TArray<FVector>&& Path);
 void TickRouteJobs();
 // His map navigation: the street route searched a slice a frame, then NavigatePointAlong.
 void TickNavSearch();
 void NavigatePointAlong(const FVector& Goal,const FString& Name,TArray<FVector>&& Path);
 // Props that are done with: hidden and without collision now, destroyed a few a frame (TickDestroyQueue).
 void DestroyLater(AActor* Actor);
 void TickDestroyQueue();
 bool NavCellFree(const FIntPoint& Cell,float Z,float Clearance=0.f) const; // Clearance 0: the planning one (OKStreetNavClearance)
 TArray<const struct FOKStreetPlace*> NearbyPlaces(float Radius) const;
 bool BeginOuting(int32 Girl,const FString& ActivityId,FString& Error);
 bool ActivitySettles(const TCHAR* Anchor) const;
 void SettleOnFloor(FVector& At,float Yaw,const TCHAR* Why) const;
 void UnstickMale(FVector& At,float Yaw,const TCHAR* Why) const;
 // activities.rs: whether an activity may start now (weather, who, what it uses up, once a day); bConsume takes the items.
 bool ActivityCheck(int32 Girl,const FString& ActivityId,FString& Why,bool bConsume,bool bAtEnd=false);
 TSharedRef<FJsonObject> ActivityContext(int32 Girl,const TCHAR* Rule) const;
 FString ActivityBlockedLine(int32 Character) const; // OKStreetSocialOuting.inl: what cannot be done here now, for her words
 FString ThingsFacts(int32 Character) const; // OKStreetSocialMind.inl: her things and what is lent between them (items.rs)
 void ReturnBorrowed(int32 Her,const FString& ItemId); // OKStreetSocialMind.inl: he gives back what he borrowed from her
 void CancelOuting(const FString& Message);
 // OKStreetSocialTransit.inl (R6-203): the bus and the taxi for a long walk (ok-rules transit.rs); the quote, its words
 // for her, and the ride itself (fare, minutes gone by, and the two of them set down where it stops).
 FString QuoteTransit(int32 Girl,float WalkCm,const FVector& Drop);
 void TellOutingWalk(int32 Girl,const FOKStreetPlace& Place,const TArray<FVector>& Route); // OKStreetSocialOuting.inl: how long the walk is, the bus and taxi for it
 bool PlanOutingRoute(const FOKStreetPlace* Place,const FVector* Spot,TArray<FVector>& Route,FString& Error); // OKStreetSocialOuting.inl: the way to it from here (and S.LiftRide up)
 bool TakeTransit(const FString& Mode,bool HerIdea);
 float StepOuting(float Dt);
 bool PlanOutingStairsDown(const struct FOKStreetPlace* Place,const FVector* Spot,TArray<FVector>& Route); // OKStreetSocialOuting.inl: a stair shop's stairs on an outing
 bool PlanOutingStairsUp(const FVector& From,const FVector& Spot,TArray<FVector>& Route);
 float StepOutingStairs();
 TArray<FVector> GridRouteOut(const FVector& From,const FVector& To) const; // the grid, else the way back turned round (from a seat)
 void ArriveOuting();
 bool StartOutingActivity(int32 Girl,const FString& ActivityId,FString& Error);
 void StartActivityFromPanel(int32 Girl,const FString& ActivityId,bool bAgreed=false);
 void ResumeTalkQuiet(int32 Girl);
 FString FreeTalkDoing() const;
 FString FreeTalkActivity() const; // FreeTalkDoing without the table
 FString FreeTalkNearby() const;
 void ToggleLanguage();
 void ToggleVoiceSource();void ToggleTtsBaseSize();
 void LoadVoiceSettings(const TSharedPtr<class FJsonObject>& Manifest);
 void SaveVoiceSettings();
 void ProbeTtsServer(int32 Attempt=0); FTimerHandle TtsProbeTimer;
 void RequestTtsLine(const FString& Text,const FString& Voice,bool Male);
 void SetMaleTone(int32 Index);
 void LoadPlayerName();
 void SetPlayerName(const FString& Name);
 void ProbeVoiceInfo();
 // Her own voice (OKStreetSocialVoicePick.inl).
 void ProbeCardVoice();
 void RequestVoiceCandidates();
 void PlayVoiceCandidate(int32 Index,bool Reference);
 void FixVoiceCandidate(int32 Index,bool AsDefault);
 void RemoveCardVoice();
 void AddVoicePickUI(TSharedRef<class SVerticalBox> Box);
 FString MaleToneLabel() const;
 // Her song event (OKStreetSocialSong.inl).
 void TickSong(double Now);
 // The inspection room (OKStreetSocialInspect.inl): one heroine alone in an empty room in the sky, the camera turning round
 // her (StreetSocial.cmd -Inspect, the control channel's /inspect).
 bool BeginInspect(int32 Slot,FString& Error);
 void EndInspect();
 void TickInspect(float Dt,class APlayerController* PC,bool bFocused);
 void BuildSongRow(TSharedRef<class SVerticalBox> Box);
 TSharedRef<class FJsonObject> SongControl(const FString& Action,int32 Girl);
 bool ResumeBehavior(int32 Character,FString& Error); // her own walk/idle again; a song she is singing goes on
 void EndLoverReaction(const TCHAR* Why,bool KeepSpeech=false); // her lover reaction ends now (ran out, or a line of hers with a gesture begins); KeepSpeech: her voice goes on
 bool IntimacyOffered(int32 Girl); // the sex talk topic is offered at her stage (talk.rs topic_open "intimacy": a lover's only)
 bool SongOwnsVoice(int32 Character) const;bool SongAtEase(int32 Girl);bool SongIsSinging() const;int32 SongLatestMemory(int32 Girl) const;float StepSongStage(float Dt);void SongListen();void SongBegin(const FString& Intro,const FString& Context);void SongCallOver(double Now);bool SongHasRoom(const FVector& Where) const;
 bool SongCameraShot(double Now,float Dt,FVector& Location,FVector& Focus);
 void SongChoreograph();
 void SongStage(const FString& Clip,const FString& Next,const TCHAR* Part);
 void SongStageTick();
 void SongUnstage();
 void SongLoad();
 void SongSave();
 void SongReset(const FString& Why,bool CancelJob);
 TSharedPtr<class FJsonObject> SongDecide(bool Override) const;
 bool SongPrepare(int32 Girl,bool Override,FString& Error,const FString& Occasion=FString());TSharedPtr<class FJsonObject> SongMilestone() const;void SongCountLines(int32 Girl,int32 Lines);void SongReplay(int32 Memory);void SongRecord(const FString& Line,const FString& Note);void SongTrackStages();
 void SongPoll();
 void SongSay(const FString& Text);
 bool SongMayOffer(int32 Girl) const;
 void SongAnswer(const FString& Answer);
 void SongSkip();
 bool QueueNode(int32 Node,const FString& Category,const FString& BranchId=FString());
 void SetSourcePlayerLine(const FString& Text);
 void AdvanceRelationshipDialogue();
 void RunDialogueContextProbe(double Now);
 void RelationshipEvent(const FString& Event,bool bHerYes=false); // bHerYes: she said yes in her own words (the judge's accepts)
 void BreakUpSaid(int32 Character); // OKStreetSocialLover.inl: she ended it in her own words
 void ApplyRelationship();
 // A refused confession whose voiced lines are still playing: its effect (favor -25) is applied now, the rest of the
 // lines cut. EndTalk and a save call it, so closing the talk or saving mid-answer does not take the refusal back.
 bool CommitDecidedRefusal(const TCHAR* Why);
 void EndTalk();
 void FailTalk(const FString& Reason);
 void RunRecoveryProbe();
 void RunVoicedPreviewProbe();
 void FinishLine();
 void RequestInvitation(int32 Character,int32 Command);
 void CompleteInvitation();
 void FinishInvitation();
 void RunInvitationProbe(double Now);
 void WriteReport(bool Passed);
 bool RunRelationshipSelfTest();
 void RunCandidateProbe();
 void RunActivityProbe();
 void BeginPhoto(int32 Character);
 void BeginPair(int32 Character,int32 Kind);
 void ResumeConversationPose(int32 Character,FString& Error);
 void RunSeatedProbe(double Now);
 void RunDrinkProbe(double Now);
 void RunPhoneUseProbe(double Now);
 void StopAmbientActivity();
 void TickAmbientActivity(double Now);
 void TickOnani(double Now);void StopOnani(bool bSettle);
 void RunAmbientActivityProbe(double Now);
 void RunMealProbe(double Now);
 void RunWatermelonProbe(double Now);
 void RunSplashProbe(double Now);
 void RunMinimapProbe(double Now);
 void TickReadingProps();
 void RunReadingProbe(double Now);
 void CapturePhoto();
 // OKStreetSocialPhotos.inl (photos.rs): a picture filed, one she takes, one sent on the phone, the album.
 int32 PhotoFiled(const FString& File,const FString& Taker,const TArray<FString>& People,const FString& Topic,int32 SendTo,const FString& Album=FString(),const FString& Place=FString()); // Place: where it was taken ("": where he is); its id (0: not filed)
 void PhotoWalkStop(int32 Girl); // a stop on a photo walk: he takes one of her there
 bool HerPhoto(int32 Girl,const FString& Topic,const FString& Subject,bool bSend,bool bDrawing=false,int32 LaterId=0); // false: not taken now (another shot pending)
 bool SendPhoto(const FString& From,int32 Girl,const TSharedPtr<FJsonValue>& Which); // false: no such photo of the sender's
 // What she said she would do later (OKStreetSocialLater.inl, ok-rules later.rs; R2-04).
 void LaterAdd(int32 Girl,const TSharedPtr<FJsonObject>& Item);
 TSharedPtr<FJsonObject> LaterDone(int32 Id,const FString& Outcome,int32 Girl=INDEX_NONE,const FString& What=FString(),int32 PhotoId=0); // the item closed (null: none); PhotoId: the one taken ahead (shot)
 void LaterReset(int32 OnlyId);
 FString LaterFacts(int32 Character,TArray<int32>* Expired=nullptr) const;
 void LaterTalkedWith(int32 Character);
 void LaterSentNote(int32 Girl,int32 Id,const TSharedPtr<FJsonObject>& Item);
 void TickLater();
 void TickPhotoShot(); // a photo by a lens of its own, the city there loaded for it (R2-04 A)
 void TickPhotos();
 TSharedRef<SWidget> BuildPhotoAlbum(int32 Girl);
 FString PhotoFacts(int32 Character) const;
 // OKStreetSocialPhotos.inl (reading.rs): his books read alone or together with her; what she is told of them.
 void ReadBooks(int32 Girl,int32 Minutes,const FString& OnlyBook);
 FString ReadingFacts(int32 Character) const;
 void HelpedHerWork(int32 Girl,const FString& Place,int32 Minutes); // OKStreetSocialPhotos.inl (work.rs help_work_end)
 // OKStreetSocialAppointments.inl (series.rs): a meeting that repeats every week, the next one booked, calling it off.
 void StartSeries(int32 Character,const FString& Place,const TSharedPtr<FJsonValue>& Repeat);
 void TickSeries();
 bool HasHerNumber(int32 Girl,bool SheReachesHim=false); // OKStreetSocialPhoneInbox.inl (contacts.rs): her number is in his phone
 void HerNumberGiven(int32 Girl,const TCHAR* What=TEXT("hers"));
 void HerErrand(int32 Character,const FString& Kind);
 void GiveMoneyNow(int32 Girl,int64 Amount);
 void PayHerBack(int32 Girl); // OKStreetSocialEconomy.inl: the bill she just paid here goes back to her
 void SettleMoneyHandover(int32 Girl,double Lend,bool bVerdict); // OKStreetSocialLover.inl (shop.rs money_handover)
 bool SecondDishOk(int32 Her,bool bForHer,const FString& ItemId); // OKStreetSocialLover.inl (shop.rs order_second_dish) // OKStreetSocialLover.inl: her act's give_money, once the judge has read the exchange // OKStreetSocialPhotos.inl (errand.rs): her student loan, her fees
 void StartEffect(const FString& Kind,int32 Girl); // OKStreetSocialPhotos.inl: an activity's effect (the explosion)
 void AfterExplosion(); // she speaks of how her spell went (R3-269)
 void TickEffect();
 void TickUmbrella(); // OKStreetSocialPhotos.inl: the umbrella on a rainy walk (weather.rs walk_style)
 void FinishPhoto(bool bKeepTalking=true); // false: the conversation ends with the activity (goodbye, Esc)
 void TickPhoto(double Now);
 void RunPhotoProbe(double Now);
 void BeginCompanion(int32 Character);
 void FinishCompanion();
 float StepCompanion(float Dt);
 void RunCompanionProbe(double Now);
 void BeginFacility(int32 Kind,int32 Character);
 void FinishFacility();
 void TickFacility(double Now);
 void RunFacilityProbe(double Now);
};

UCLASS()
class OPENKOIKATSU_API UOKBuildStreetSocialMapCommandlet : public UCommandlet {
 GENERATED_BODY()
public:
 UOKBuildStreetSocialMapCommandlet();
 virtual int32 Main(const FString& Params) override;
};
