#include "OKReaderText.h"
#include "OKMotionLabelZh.h"
#include "OKGalleryWidget.h"
#include "KKPreviewActor.h"
#include "KKPairedPlayback.h"
#include "Async/Async.h"
#include "Misc/ScopeExit.h"
#include "Misc/ScopeLock.h"
#include "Misc/AutomationTest.h"
#include "Components/ComboBoxString.h"
#include "Components/TextBlock.h"
#include "Components/EditableTextBox.h"
#include "Serialization/JsonSerializer.h"
#include "HAL/IConsoleManager.h"
#include "HAL/RunnableThread.h"
#include <atomic>

static TAutoConsoleVariable<int32> CVarPairPrepareThreads(TEXT("ok.Pair.PrepareThreads"),4,TEXT("Threads that prepare the remaining states of a paired pose after its first state starts playing (each keeps its own decoded-bundle cache)."));


FString UOKCharacterController::PairCategoryLabel(const FString& Key){
    if(Key==TEXT("AnimationInfo_00"))return OKReaderT(TEXT("reader.pair.cat_caress"));
    if(Key==TEXT("AnimationInfo_01"))return OKReaderT(TEXT("reader.pair.cat_service"));
    if(Key==TEXT("AnimationInfo_02"))return OKReaderT(TEXT("reader.pair.cat_insert"));
    if(Key==TEXT("AnimationInfo_03"))return OKReaderT(TEXT("reader.pair.cat_special"));
    return Key; // Preserve new source categories instead of dropping unknown groups.
}
int32 UOKCharacterController::SelectedPairCatalogueIndex() const {
    const int32 Option=PairCombo?PairCombo->GetSelectedIndex()-1:INDEX_NONE;
    return PairVisibleIndices.IsValidIndex(Option)?PairVisibleIndices[Option]:INDEX_NONE;
}
void UOKCharacterController::CancelPairCatalogue(){
    if(PairCatalogueCancelled)*PairCatalogueCancelled=true;
    ++PairCatalogueGeneration;bPairCataloguePreparing=false;
}
// The first selection of a pose parses both animation controllers (seconds per bundle, about 9 s per pose); the result
// is kept in the animation disk cache (OK_ANIM_CACHE_DIR). Parse the whole catalogue once in the background, so a pose
// picked later only reads the cache. Process-wide and once per run: later catalogue rebuilds reuse the in-memory result.
static void WarmPairCatalogue(const TArray<TSharedPtr<FJsonObject>>& Rows){
    // Same capture gate as the animation-list scan: parsing 198 controllers on a
    // worker still stalls the view (stat unitgraph steps) for several seconds.
    if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_NO_CLOTHING_WARM"))==TEXT("1"))return;
    static std::atomic<bool> GStarted{false};
    if(GStarted.exchange(true))return;
    const FString Root=FOkSession::CommonPairRoot();if(Root.IsEmpty())return;
    struct FPose{FString FemaleSource,MaleSource;int32 FemaleLayer=0,MaleLayer=0;};
    TArray<FPose> Poses;TArray<FString> Sources;
    for(const auto& Row:Rows)if(Row){
        FPose& Pose=Poses.AddDefaulted_GetRef();
        Pose.FemaleSource=Row->GetStringField(TEXT("female_source"));Pose.MaleSource=Row->GetStringField(TEXT("male_source"));
        Pose.FemaleLayer=int32(Row->GetNumberField(TEXT("female_layer")));Pose.MaleLayer=int32(Row->GetNumberField(TEXT("male_layer")));
        Sources.AddUnique(Pose.FemaleSource);Sources.AddUnique(Pose.MaleSource);
    }
    Sources.RemoveAll([](const FString& Source){return Source.IsEmpty();});
    Async(EAsyncExecution::Thread,[Root,Sources,Poses](){
        if(FRunnableThread* Thread=FRunnableThread::GetRunnableThread())Thread->SetThreadPriority(TPri_Lowest);
        FOkSession::SetThreadBackground(true);
        const double Start=FPlatformTime::Seconds();
        // 1. The controllers: what every selection needs before anything else.
        TMap<FString,TArray<FString>> Labels;
        for(const FString& Source:Sources){
            if(IsEngineExitRequested())return;
            FOkSession::BeginAnimationPreparation();
            Labels.Add(Source,FOkSession::AnimationSourceNames(Root,Source));
            FOkSession::EndAnimationPreparation();
        }
        const double Controllers=FPlatformTime::Seconds()-Start;
        // 2. The clips of the state each pose plays first (same choice as PreparePairSelection: WLoop, else Idle, else
        // the first common state), so the first state of a pose never picked before is ready at once too.
        const FString Prefix=TEXT(" / [Controller layer 0] Base Layer.");
        auto States=[&](const FString& Source){
            TMap<FString,FString> Out;
            for(const FString& Label:Labels.FindRef(Source)){const int32 At=Label.Find(Prefix);if(At==INDEX_NONE)continue;
                const FString State=Label.Mid(At+Prefix.Len());if(!State.Contains(TEXT(".")))Out.Add(State,Source+TEXT("|")+Label);}
            return Out;
        };
        int32 Clips=0;
        for(const FPose& Pose:Poses){
            if(IsEngineExitRequested())return;
            const TMap<FString,FString> Female=States(Pose.FemaleSource),Male=States(Pose.MaleSource);
            TArray<FString> Common;for(const auto& Entry:Female)if(Male.Contains(Entry.Key))Common.Add(Entry.Key);
            if(Common.IsEmpty())continue;
            Common.Sort();
            const FString First=Common.Contains(TEXT("WLoop"))?FString(TEXT("WLoop")):Common.Contains(TEXT("Idle"))?FString(TEXT("Idle")):Common[0];
            FOkSession::BeginAnimationPreparation();
            const FString FK=FOkSession::PairClipForRoot(Root,Female[First],Pose.FemaleLayer),MK=FOkSession::PairClipForRoot(Root,Male[First],Pose.MaleLayer);
            if(!FK.IsEmpty())Clips+=FOkSession::PrepareAnimationClip(Root,FK)?1:0;
            if(!MK.IsEmpty())Clips+=FOkSession::PrepareAnimationClip(Root,MK)?1:0;
            FOkSession::EndAnimationPreparation();
        }
        UE_LOG(LogTemp,Display,TEXT("OK pair catalogue warmed controllers=%d (%.1f s) first-state clips=%d seconds=%.1f"),Sources.Num(),Controllers,Clips,FPlatformTime::Seconds()-Start);
    });
}
// One pose's words: the mode in front of it and a reading of its own name. The row is the identity (category, id,
// the source data's name); nothing here is stored, so it can be written again in another language.
// The reading is taken of the name ALONE, which is what the phrase table is keyed on. Running it over the finished
// label matched pieces of it instead, and the two readings of one row came out as different words
// (繁 玩弄龜頭 / 簡 亀头玩弄), Docs/RUST_SIDE_I18N_PLAN_20261129.md.
FString OKPairCatalogueLabel(const TSharedPtr<FJsonObject>& Row)
{
    if(!Row.IsValid())return FString();
    const FString Category=Row->GetStringField(TEXT("category"));
    const FString Mode=Category==TEXT("AnimationInfo_01")?OKReaderT(TEXT("reader.pair.cat_service"))
        :Category==TEXT("AnimationInfo_02")?OKReaderT(TEXT("reader.pair.cat_insert")):Category;
    const FString Name=Row->GetStringField(TEXT("name"));
    auto Args=MakeShared<FJsonObject>();
    Args->SetStringField(TEXT("mode"),Mode);
    Args->SetNumberField(TEXT("id"),Row->GetNumberField(TEXT("id")));
    Args->SetStringField(TEXT("name"),OKMotionLabelDisplay(Name));
    return OKReaderMsg(Name.IsEmpty()?TEXT("reader.pair.pose_numbered"):TEXT("reader.pair.pose_named"),Args);
}

void UOKCharacterController::RebuildPairCatalogueLabels(){
    PairCatalogueLabels.Reset();PairCatalogueLabels.Reserve(NativePairs.Num());
    TMap<FString,int32> Counts;
    for(const TSharedPtr<FJsonObject>& Row:NativePairs){const FString Label=OKPairCatalogueLabel(Row);Counts.FindOrAdd(Label)++;PairCatalogueLabels.Add(Label);}
    // Two poses whose words come out the same are told apart by their own id, as they were before.
    for(int32 I=0;I<PairCatalogueLabels.Num();++I)
        if(Counts.FindRef(PairCatalogueLabels[I])>1)
        {
            auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("id"),NativePairs[I]->GetNumberField(TEXT("id")));
            PairCatalogueLabels[I]+=OKReaderMsg(TEXT("reader.pair.pose_duplicate"),Args);
        }
}

void UOKCharacterController::PreparePairCatalogue(const TArray<TSharedPtr<FJsonObject>>& Rows){
    WarmPairCatalogue(Rows);
    PairCatalogueJsonRows.Reset();RebuildPairCatalogueLabels();PairCatalogueProcessed=0;ReadyPairs.SetNum(Rows.Num());
    // The combo's rows, not its words, pick the group: row 0 is every pose, row N the key kept here.
    PairCategoryKeys.Reset();PairCategoryKeys.Add(FString());
    for(const auto& Row:Rows){FString Json;FJsonSerializer::Serialize(Row.ToSharedRef(),TJsonWriterFactory<>::Create(&Json));PairCatalogueJsonRows.Add(MoveTemp(Json));PairCategoryKeys.AddUnique(Row->GetStringField(TEXT("category")));}
    if(PairCategoryCombo){PairCategoryCombo->ClearOptions();PairCategoryCombo->AddOption(OKReaderT(TEXT("reader.pair.all")));for(int32 I=1;I<PairCategoryKeys.Num();++I)PairCategoryCombo->AddOption(PairCategoryLabel(PairCategoryKeys[I]));PairCategoryCombo->SetSelectedIndex(0);}
}
void UOKCharacterController::OnPairCategorySelected(FString Item,ESelectInfo::Type){
    if(bSuppressPairControls||!PairCombo)return;
    const int32 Row=PairCategoryCombo?FMath::Max(PairCategoryCombo->GetSelectedIndex(),0):0;
    const FString Key=PairCategoryKeys.IsValidIndex(Row)?PairCategoryKeys[Row]:FString();
    CancelPairCatalogue();CancelPairPreparation();
    const int32 Previous=SelectedPairCatalogueIndex();
    bSuppressPairControls=true;PairCombo->ClearOptions();PairCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_motion")));PairVisibleIndices.Reset();
    for(int32 I=0;I<NativePairs.Num();++I)if(Key.IsEmpty()||NativePairs[I]->GetStringField(TEXT("category"))==Key){PairVisibleIndices.Add(I);PairCombo->AddOption(PairCatalogueLabels[I]);}
    const int32 PriorOption=PairVisibleIndices.Find(Previous);PairCombo->SetSelectedIndex(PriorOption==INDEX_NONE?0:PriorOption+1);
    if(PriorOption==INDEX_NONE&&PairStateCombo){PairStateCombo->ClearOptions();PairStateCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_stage")));PairStateCombo->SetSelectedIndex(0);}
    bSuppressPairControls=false;
    if(PairPreparationStatus){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("category"),PairCategoryCombo?PairCategoryCombo->GetOptionAtIndex(Row):Item);Args->SetNumberField(TEXT("count"),PairVisibleIndices.Num());
        PairPreparationStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.pair.category_count"),Args)));}
    if(!PairedPlayback&&PartnerActor&&!PairVisibleIndices.IsEmpty()){bPairAutoStartPending=true;TryStartPreparedPair();}
}
void UOKCharacterController::ResumePairCatalogue(){
    if(!IsValid(PartnerActor)||bPairCataloguePreparing||PairedPlayback)return;
    bPairAutoStartPending=true;TryStartPreparedPair();
}
void UOKCharacterController::PreparePairSelection(int32 I){
    if(!NativePairs.IsValidIndex(I)||!PreviewActor||!PartnerActor)return;
    CancelPairCatalogue();const int32 Gen=PairCatalogueGeneration,Request=++PairPrepareGeneration;
    const FString Root=FOkSession::CommonPairRoot();if(Root.IsEmpty()){ShowPairStatus(OKReaderT(TEXT("reader.pair.no_shared_library")),true);return;}
    if(ActivePairProgress)ActivePairProgress->bCancelled=true; // the previous pose stops completing its other states
    PairCatalogueCancelled=MakeShared<FThreadSafeBool,ESPMode::ThreadSafe>(false);auto Cancelled=PairCatalogueCancelled;
    auto Progress=MakeShared<FOKPairProgress,ESPMode::ThreadSafe>();ActivePairProgress=Progress;
    PairCatalogueFinished=MakeShared<FThreadSafeBool,ESPMode::ThreadSafe>(false);auto Finished=PairCatalogueFinished;
    bPairCataloguePreparing=true;bPairPreparing=true;
    auto Prepared=MakeShared<FOKReadyPair,ESPMode::ThreadSafe>();Prepared->Json=PairCatalogueJsonRows[I];Prepared->Label=PairCatalogueLabels[I];
    TWeakObjectPtr<UOKCharacterController> Weak(this);TWeakObjectPtr<AKKPreviewActor> Actor=PreviewActor,Partner=PartnerActor;
    ShowPairStatus(OKReaderT(TEXT("reader.pair.loading_prefix"))+Prepared->Label+OKReaderT(TEXT("reader.pair.keeps_playing2")),false);
    if(PairPreparationStatus)PairPreparationStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.pair.loading_short"))+Prepared->Label));
    const FString SpeechRoot=SpeechRootInput?SpeechRootInput->GetText().ToString():FString();
    Async(EAsyncExecution::Thread,[Weak,Actor,Partner,Cancelled,Finished,Prepared,Progress,Root,SpeechRoot,Gen,Request,I](){
        ON_SCOPE_EXIT{*Finished=true;};
        const double T0=FPlatformTime::Seconds();
        static FCriticalSection PreparationLock;FScopeLock Guard(&PreparationLock);if(*Cancelled)return;
        const double T1=FPlatformTime::Seconds();
        if(!SpeechRoot.IsEmpty()){FString Error;KKSpeech::PrepareHBreathIndex(SpeechRoot,Error);}
        const double T2=FPlatformTime::Seconds();
        FOkSession::BeginAnimationPreparation();ON_SCOPE_EXIT{FOkSession::EndAnimationPreparation();};
        TSharedPtr<FJsonObject> Row;
        if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Prepared->Json),Row)&&Row){
            const FString FS=Row->GetStringField(TEXT("female_source")),MS=Row->GetStringField(TEXT("male_source"));
            auto Collect=[&](const FString& Source,TMap<FString,FString>& Out){
                TSet<FString> Duplicates;
                for(const auto& Label:FOkSession::AnimationSourceNames(Root,Source)){
                    const FString Prefix=TEXT(" / [Controller layer 0] Base Layer.");const int32 At=Label.Find(Prefix);if(At==INDEX_NONE)continue;
                    FString State=Label.Mid(At+Prefix.Len());if(State.Contains(TEXT(".")))continue;
                    if(Out.Contains(State))Duplicates.Add(State);else Out.Add(State,Source+TEXT("|")+Label);
                }
                for(const auto& State:Duplicates)Out.Remove(State);
            };
            // The two controllers are separate bundles: parse them at the same time.
            TFuture<void> MaleCollect=Async(EAsyncExecution::Thread,[&Collect,&MS,Prepared](){
                FOkSession::BeginAnimationPreparation();ON_SCOPE_EXIT{FOkSession::EndAnimationPreparation();};
                Collect(MS,Prepared->MaleStates);
            });
            Collect(FS,Prepared->FemaleStates);
            MaleCollect.Wait();
            const double T3=FPlatformTime::Seconds();
            // Resolving the clip keys is cheap; decoding the clips and building the paired IK setup is what takes
            // seconds per state. Resolve every key, prepare the state that plays first, hand the pose to the game
            // thread, then prepare the others in parallel while it plays.
            TArray<FString> States;Prepared->FemaleStates.GetKeys(States);States.Sort();
            for(const FString& State:States){
                if(*Cancelled)break;if(!Prepared->MaleStates.Contains(State))continue;
                const FString FK=FOkSession::PairClipForRoot(Root,Prepared->FemaleStates[State],int32(Row->GetNumberField(TEXT("female_layer"))));
                const FString MK=FOkSession::PairClipForRoot(Root,Prepared->MaleStates[State],int32(Row->GetNumberField(TEXT("male_layer"))));
                if(FK.IsEmpty()||MK.IsEmpty())continue;
                Prepared->FemaleKeys.Add(State,FK);Prepared->MaleKeys.Add(State,MK);
            }
            for(const auto& State:States)if(!Prepared->FemaleKeys.Contains(State)){Prepared->FemaleStates.Remove(State);Prepared->MaleStates.Remove(State);}
            const FString FemaleMotion=Row->GetStringField(TEXT("female_motion")),MaleMotion=Row->GetStringField(TEXT("male_motion"));
            UE_LOG(LogTemp,Display,TEXT("OK pair preparation index=%d lock_wait=%.2f speech=%.2f states=%.2f keys=%.2f"),I,T1-T0,T2-T1,T3-T2,FPlatformTime::Seconds()-T3);
            // Reads only immutable data (keys are fixed from here on); safe on any thread.
            auto PrepareOne=[Root,Prepared,FemaleMotion,MaleMotion](const FString& State,const FThreadSafeBool& Stop){
                const FString& FK=Prepared->FemaleKeys[State];const FString& MK=Prepared->MaleKeys[State];
                return FOkSession::PrepareAnimationClip(Root,FK)&&!Stop&&FOkSession::PrepareAnimationClip(Root,MK)&&!Stop
                    &&FOkSession::PrepareAnimationPair(Root,State,FemaleMotion,MaleMotion);
            };
            TArray<FString> Order;Prepared->FemaleKeys.GetKeys(Order);Order.Sort();
            // Same default as OnPairSelected: WLoop, else Idle, else the first state.
            const FString First=Order.Contains(TEXT("WLoop"))?FString(TEXT("WLoop")):Order.Contains(TEXT("Idle"))?FString(TEXT("Idle")):Order.IsEmpty()?FString():Order[0];
            Order.Remove(First);Progress->Pending=Order;Prepared->Progress=Progress;
            const double Start=FPlatformTime::Seconds();
            bool bAnyReady=false;
            for(FString Candidate=First;!Candidate.IsEmpty()&&!*Cancelled;){
                const bool bOk=PrepareOne(Candidate,*Cancelled);Progress->Finish(Candidate,bOk);
                if(bOk){bAnyReady=true;break;}
                if(!Progress->Pop(Candidate))break; // the default state failed: play the next one that works
            }
            const double FirstSeconds=FPlatformTime::Seconds()-Start;
            if(*Cancelled)return;
            if(!bAnyReady){Prepared->FemaleKeys.Reset();}
            // Hand the pose over now; the remaining states complete below.
            AsyncTask(ENamedThreads::GameThread,[Weak,Actor,Partner,Cancelled,Prepared,Gen,Request,I,FirstSeconds](){
                auto* G=Weak.Get();if(!G||*Cancelled||Gen!=G->PairCatalogueGeneration||Request!=G->PairPrepareGeneration||!Actor.IsValid()||!Partner.IsValid()||G->PreviewActor!=Actor.Get()||G->PartnerActor!=Partner.Get())return;
                G->bPairCataloguePreparing=false;G->bPairPreparing=false;
                if(Prepared->FemaleKeys.IsEmpty()){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.motion_failed")),true);if(G->PairPreparationStatus)G->PairPreparationStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.pair.load_failed_prefix"))+Prepared->Label));return;}
                G->ReadyPairs[I]=Prepared;++G->PairCatalogueProcessed;
                if(G->PairPreparationStatus){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("label"),Prepared->Label);Args->SetNumberField(TEXT("count"),Prepared->FemaleKeys.Num()-1);
                    G->PairPreparationStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.pair.prepared_rest"),Args)));}
                if(G->SelectedPairCatalogueIndex()==I)G->OnPairSelected(G->PairCombo->GetSelectedOption(),ESelectInfo::Direct);
                UE_LOG(LogTemp,Display,TEXT("OK pair first state ready index=%d states=%d first_seconds=%.2f"),I,Prepared->FemaleKeys.Num(),FirstSeconds);
            });
            if(!bAnyReady)return;
            // The pose is playing: the next selection need not wait for its other states (they stop once cancelled).
            Guard.Unlock();
            // The other states, in parallel. Each thread keeps its own decoded-bundle cache for its run.
            const int32 Threads=FMath::Clamp(CVarPairPrepareThreads.GetValueOnAnyThread(),1,16);
            auto Work=[Progress,PrepareOne](){
                FOkSession::BeginAnimationPreparation();ON_SCOPE_EXIT{FOkSession::EndAnimationPreparation();};
                FString State;
                while(!Progress->bCancelled&&Progress->Pop(State))Progress->Finish(State,PrepareOne(State,Progress->bCancelled));
            };
            TArray<TFuture<void>> Helpers;
            for(int32 T=1;T<Threads;++T)Helpers.Add(Async(EAsyncExecution::Thread,Work));
            Work();
            for(TFuture<void>& Helper:Helpers)Helper.Wait();
            const double AllSeconds=FPlatformTime::Seconds()-Start;
            if(Progress->bCancelled)return;
            Progress->bFinished=true;
            AsyncTask(ENamedThreads::GameThread,[Weak,Prepared,Progress,I,AllSeconds,Threads](){
                auto* G=Weak.Get();if(!G)return;
                TArray<FString> Failed;{FScopeLock Guard(&Progress->Lock);Failed=Progress->Failed.Array();}
                for(const FString& State:Failed){Prepared->FemaleKeys.Remove(State);Prepared->MaleKeys.Remove(State);Prepared->FemaleStates.Remove(State);Prepared->MaleStates.Remove(State);}
                if(!Failed.IsEmpty()&&G->SelectedPairCatalogueIndex()==I&&G->PairStateCombo){
                    // Drop the states that could not be prepared from the menu, keeping the current selection.
                    G->bSuppressPairControls=true;for(const FString& State:Failed)G->PairStateCombo->RemoveOption(State);G->bSuppressPairControls=false;
                }
                if(G->PairPreparationStatus&&G->SelectedPairCatalogueIndex()==I)G->PairPreparationStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.pair.prepared_prefix"))+Prepared->Label));
                UE_LOG(LogTemp,Display,TEXT("OK pair demand prepared index=%d states=%d failed=%d all_seconds=%.2f threads=%d"),I,Prepared->FemaleKeys.Num(),Failed.Num(),AllSeconds,Threads);
            });
            return;
        }
        if(*Cancelled)return;
        AsyncTask(ENamedThreads::GameThread,[Weak,Actor,Partner,Cancelled,Prepared,Gen,Request,I](){
            auto* G=Weak.Get();if(!G||*Cancelled||Gen!=G->PairCatalogueGeneration||Request!=G->PairPrepareGeneration||!Actor.IsValid()||!Partner.IsValid()||G->PreviewActor!=Actor.Get()||G->PartnerActor!=Partner.Get())return;
            G->bPairCataloguePreparing=false;G->bPairPreparing=false;
            if(Prepared->FemaleKeys.IsEmpty()){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.motion_failed")),true);if(G->PairPreparationStatus)G->PairPreparationStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.pair.load_failed_prefix"))+Prepared->Label));return;}
            G->ReadyPairs[I]=Prepared;++G->PairCatalogueProcessed;
            if(G->PairPreparationStatus)G->PairPreparationStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.pair.prepared_prefix"))+Prepared->Label));
            if(G->SelectedPairCatalogueIndex()==I)G->OnPairSelected(G->PairCombo->GetSelectedOption(),ESelectInfo::Direct);
            UE_LOG(LogTemp,Display,TEXT("OK pair demand prepared index=%d states=%d"),I,Prepared->FemaleKeys.Num());
        });
    });
}

#if WITH_DEV_AUTOMATION_TESTS
// A pose's words must come out of the language showing now, not the one that was showing when the catalogue was
// read: the list used to keep the translated strings, so a language change left the whole pose list behind
// (2026-12-01, Docs/ERROR_LOG.md). This exercises the one function those words are written by.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKPairCatalogueLabelLanguageTest, "OpenKoikatsu.Pair.CatalogueLabelLanguage", EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKPairCatalogueLabelLanguageTest::RunTest(const FString&)
{
	const FString Was=OKReaderChosenLanguage();
	auto Row=MakeShared<FJsonObject>();
	Row->SetStringField(TEXT("category"),TEXT("AnimationInfo_01"));
	Row->SetNumberField(TEXT("id"),7);
	// A name whose reading differs between the two: 亀頭いじり is 玩弄龜頭 / 玩弄龟头.
	Row->SetStringField(TEXT("name"),TEXT("亀頭いじり"));	// OK_IDENTITY: the source animation's own name
	TMap<FString,FString> Said;
	for(const TCHAR* Lang:{TEXT("zh-TW"),TEXT("zh-CN"),TEXT("en")})
		if(OKReaderSetLanguage(Lang))Said.Add(Lang,OKPairCatalogueLabel(Row));
	OKReaderSetLanguage(Was);
	TestEqual(TEXT("every language answered"),Said.Num(),3);
	// The word in front of the pose comes from the text table and nowhere else: 奉仕 / 侍奉 / Service. It is what
	// tells a label written now from one kept since the language before -- ok-rules runs every {…name…} argument
	// through zhconv into the showing script (Tools/ok-rules/src/tr.rs script_name), so the pose name itself comes
	// out right even when the label is stale, and asserting on it would prove nothing.
	TestTrue(TEXT("zh-TW says the mode its own way"),Said.FindRef(TEXT("zh-TW")).StartsWith(TEXT("奉仕")));
	TestTrue(TEXT("zh-CN says the mode its own way"),Said.FindRef(TEXT("zh-CN")).StartsWith(TEXT("侍奉")));
	TestTrue(TEXT("en says the mode its own way"),Said.FindRef(TEXT("en")).StartsWith(TEXT("Service")));
	// The reading is taken of the name alone, so each Chinese side is the whole phrase, not a piecewise assembly.
	TestTrue(TEXT("zh-TW reads the whole phrase"),Said.FindRef(TEXT("zh-TW")).Contains(TEXT("玩弄龜頭")));
	TestTrue(TEXT("zh-CN reads the whole phrase"),Said.FindRef(TEXT("zh-CN")).Contains(TEXT("玩弄龟头")));
	// English keeps the source data's own name: this table is a Chinese reading, not a translation.
	TestTrue(TEXT("en keeps the source name"),Said.FindRef(TEXT("en")).Contains(TEXT("亀頭いじり")));
	return true;
}
#endif
