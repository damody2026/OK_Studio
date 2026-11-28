#include "OKGalleryWidget.h"
#include "OKReaderText.h"
#include "OKReaderMods.h"
#include "OKInteractionScene.h"
#include "KKPreviewActor.h"
#include "KKPairedPlayback.h"
#include "KKCardWorkspace.h"
#include "Dom/JsonObject.h"
#include "Components/EditableTextBox.h"
#include "Components/ComboBoxString.h"
#include "Components/Slider.h"
#include "Components/TextBlock.h"
#include "Misc/ScopeExit.h"
#include "Async/Async.h"
#include "KKSpeech.h"
#include "KKGameRoot.h"
#include "Misc/Paths.h"

namespace {
// VoiceInfo.Param.Personality for No 0–39, from abdata/etcetra/list/config/00.unity3d.
// The 40 names are in the text tables (reader.voice.c00 ... c39); the game's own order is kept.
constexpr int32 HeroineVoiceCount=40;
FString HeroineVoiceName(int32 Personality){return OKReaderT(FString::Printf(TEXT("reader.voice.c%02d"),Personality));}
}
FString UOKCharacterController::HeroineVoiceLabel(int32 Personality) {
    if(Personality>=0&&Personality<HeroineVoiceCount)
        return FString::Printf(TEXT("c%02d %s"),Personality,*HeroineVoiceName(Personality));
    auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("id"),Personality);
    return OKReaderMsg(TEXT("reader.speech.personality_n"),Args);
}
// The combo's rows: the first one is what the caller calls "no choice", then c00-c39 in the game's order. Called
// again when 設定 › 介面 › 語言 changes, which is why the row in use is kept rather than the word that was in it.
void UOKCharacterController::FillVoiceCombo(UComboBoxString* Combo,const TCHAR* FirstId)
{
    if(!Combo)return;
    const int32 Row=Combo->GetSelectedIndex();
    Combo->ClearOptions();
    Combo->AddOption(OKReaderT(FirstId));
    for(int32 I=0;I<HeroineVoiceCount;++I)Combo->AddOption(HeroineVoiceLabel(I));
    if(Row>=0)Combo->SetSelectedIndex(FMath::Clamp(Row,0,HeroineVoiceCount));
}

// The two voice combos written again in the reader's language (OKReaderPageItems calls this on a language change).
void UOKCharacterController::RefreshVoiceLabels()
{
    FillVoiceCombo(SpeechVoiceCombo,TEXT("reader.speech.card_personality"));
}

void UOKCharacterController::SyncSpeechVoiceToCard() {
    SelectedSpeechVoice=Selected.Sex==1&&Selected.Personality>=0&&Selected.Personality<=39?Selected.Personality:-1;
    if(!SpeechVoiceCombo)return;
    bSuppressSpeechVoice=true;
    SpeechVoiceCombo->SetSelectedIndex(SelectedSpeechVoice<0?0:SelectedSpeechVoice+1);
    bSuppressSpeechVoice=false;
}
void UOKCharacterController::OnSpeechVoiceSelected(FString,ESelectInfo::Type) {
    if(bSuppressSpeechVoice||!SpeechVoiceCombo)return;
    if(InteractionWidget)InteractionWidget->OnStopSpeech();
    const int32 Index=SpeechVoiceCombo->GetSelectedIndex();
    SelectedSpeechVoice=Index>=1&&Index<=40?Index-1:-1;
    OnLoadSpeech();
    if(IsValid(PairedPlayback))StartPairBreath();
}
void UOKCharacterController::OnLoadSpeech() {
    // The catalog is read on the game thread; timed so the log says whether it crosses half a second (the threshold
    // at which the reader owes the person a progress bar -- Docs/READER_BUSY_PROGRESS.md).
    const double LoadBegan=FPlatformTime::Seconds();
    ON_SCOPE_EXIT{UE_LOG(LogTemp,Verbose,TEXT("General speech catalog load (game thread): %.2fs, %d lines"),FPlatformTime::Seconds()-LoadBegan,SpeechIds.Num());};
    bSpeechWasPlaying=false;SpeechIds.Reset();if(SpeechCombo)SpeechCombo->ClearOptions();
    if(!IsValid(PreviewActor)||!SpeechRootInput){
        if(SpeechStatus)SpeechStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.speech.need_3d"))));return;
    }
    // Card mode keeps the native rule: this common-topic catalog has no male bank,
    // including Voice.infoTable[-100]. An explicit c00–c39 pick is the user's choice.
    const bool bCardVoice=SelectedSpeechVoice<0;
    if(bCardVoice&&Selected.Sex!=1){
        PreviewActor->StopSpeech();
        if(SpeechStatus)SpeechStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.speech.no_male_voice"))));return;
    }
    const int32 Personality=bCardVoice?Selected.Personality:SelectedSpeechVoice;
    if(InteractionWidget){InteractionWidget->PrepareSpeechCatalog(SpeechRootInput->GetText().ToString(),Personality,FMath::Lerp(.94f,1.06f,Selected.VoiceRate));return;}
    FString Error;
    if(!PreviewActor->LoadGeneralSpeech(SpeechRootInput->GetText().ToString(),Personality,
        FMath::Lerp(.94f,1.06f,Selected.VoiceRate),Error)){
        if(SpeechStatus)SpeechStatus->SetText(FText::FromString(Error));return;
    }
    for(const FKKSpeechLine& Line:PreviewActor->GetGeneralSpeechLines()){
        SpeechIds.Add(Line.Id);if(SpeechCombo)SpeechCombo->AddOption(Line.Text.IsEmpty()?Line.Id:Line.Text);
    }
    if(SpeechCombo&&!SpeechIds.IsEmpty())SpeechCombo->SetSelectedIndex(0);
    if(SpeechStatus){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("name"),HeroineVoiceLabel(Personality));Args->SetNumberField(TEXT("count"),SpeechIds.Num());
    SpeechStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.speech.lines"),Args)));}
    if(InteractionWidget)InteractionWidget->PreloadSpeech();
}
void UOKCharacterController::OnSpeak() {
    if(!IsValid(PreviewActor)||!SpeechCombo)return;
    const int32 Index=SpeechCombo->GetSelectedIndex();if(!SpeechIds.IsValidIndex(Index))return;
    FString Error;
    if(!PreviewActor->SpeakGeneralLine(SpeechIds[Index],Error)){
        if(SpeechStatus)SpeechStatus->SetText(FText::FromString(Error));
    }else {bSpeechWasPlaying=true;if(SpeechStatus)SpeechStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.speech.speaking"))));OKReaderMods::Speech(this,SpeechCombo->GetSelectedOption());}
}
void UOKCharacterController::OnStopSpeech() {
    bSpeechWasPlaying=false;
    if(IsValid(PreviewActor)){PreviewActor->SetSpeechPaused(false);PreviewActor->StopHBreath();}
    if(IsValid(PartnerActor)){PartnerActor->SetSpeechPaused(false);PartnerActor->StopHBreath();}
    if(SpeechStatus)SpeechStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.speech.stopped"))));
}
FString UOKCharacterController::DefaultVoiceRoot(){
    static FString Found;if(!Found.IsEmpty())return Found;
    TArray<FString> Candidates;const FString Env=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VOICE_ROOT"));if(!Env.IsEmpty())Candidates.Add(Env);
    // The H voices converted into the base library (ok-extract --oklib h-voices, Tools/original_data.lua); a voice dump beside the game after it.
    if(const FString Library=UKKCardWorkspace::LibraryRoot();!Library.IsEmpty())Candidates.Add(Library/TEXT("h/voice"));
    if(const UKKGameRoot* Game=UKKGameRoot::Get();Game&&!Game->Root.IsEmpty())Candidates.Add(Game->Root/TEXT("voice_extract"));
    // Beside the program itself, for a dump kept with this checkout or package.
    Candidates.Add(FPaths::ProjectSavedDir()/TEXT("voice_extract"));
    // Everything here is relative to something this machine knows (the library, the folder the user named, this
    // program's own): no drive letters. "C:/portable/..." and friends were one developer's machine and nobody else's
    // (the user, 2026-11-24: 「每台電腦都不一樣」「你應該用相對路徑去找」).
    // Both indexes decide this, not just the H one: the base library's h/voice carries only the H breath
    // (h_breath_index.json), while the general dialogue index comm_lines.json lives in <game>/voice_extract.
    // Picking on h_breath_index.json alone always chose the library, so 「載入語音」 said it could not find
    // comm_lines.json although the dump was right there (2026-11-28 walkthrough UI-1; Docs/ERROR_LOG.md has the
    // same thing with OK_VOICE_ROOT as a workaround). Prefer a folder that has both, then one with the general
    // index, then one with only the breath index; OK_VOICE_ROOT wins outright, it is the folder the user named.
    auto Score=[](const FString& Dir){
        const int32 Comm=FPaths::FileExists(Dir/TEXT("comm_lines.json"))?2:0;
        const int32 Breath=FPaths::FileExists(Dir/TEXT("h_breath_index.json"))?1:0;
        return Comm+Breath;
    };
    if(!Env.IsEmpty()&&Score(Env)>0)Found=Env;
    if(Found.IsEmpty()){
        int32 Best=0;
        for(const FString& C:Candidates)if(const int32 S=Score(C);S>Best){Best=S;Found=C;}
    }
    if(Found.IsEmpty())Found=Candidates.IsEmpty()?FString():Candidates[0];
    UE_LOG(LogTemp,Display,TEXT("Voice root: %s"),*Found);return Found;
}
void UOKCharacterController::StartPairBreath() {
    if(!IsValid(PairedPlayback)||!IsValid(PreviewActor)||!IsValid(PartnerActor)||!SpeechRootInput)return;
    AKKPreviewActor* Female=Selected.Sex==1?PreviewActor.Get():PartnerActor.Get();
    Female->BeginFaceDisplayUpdate();ON_SCOPE_EXIT{Female->EndFaceDisplayUpdate();};
    const bool bMoving=!PairedPlayback->IsPaused()&&PairSpeedSlider&&PairSpeedSlider->GetValue()*4.f>0.01f;
    bPairBreathMoving=bMoving;bPairBreathArmed=true;
    // In the room a cry or a line of hers is playing (her climax): the breathing waits for it (OKHScene restarts it).
    if(bHScene&&Female->IsSpeaking()&&!Female->bHBreath)return;
    Female->SetSpeechPaused(PairedPlayback->IsPaused());
    const int32 PairIndex=PairCombo?PairCombo->GetSelectedIndex()-1:-1;
    const TSharedPtr<FJsonObject> Pair=NativePairs.IsValidIndex(PairIndex)?NativePairs[PairIndex]:nullptr;
    const FString Category=Pair.IsValid()?Pair->GetStringField(TEXT("category")):FString();
    const FString State=PairStateCombo?PairStateCombo->GetSelectedOption():FString();
    int32 Mode=-1;
    if(Category.StartsWith(TEXT("AnimationInfo_")))Mode=FCString::Atoi(*Category.Mid(15));
    const int32 Personality=SelectedSpeechVoice>=0?SelectedSpeechVoice:(Selected.Sex==1?Selected.Personality:PartnerPersonality);
    const float Rate=Selected.Sex==1?Selected.VoiceRate:PartnerVoiceRate;
    FString Error,MovingError,StillError;const FString Root=SpeechRootInput->GetText().ToString();const int32 AnimId=Pair.IsValid()?int32(Pair->GetNumberField(TEXT("id"))):-1;
    PairMovingBreaths.Reset();PairStillBreaths.Reset();
    FKKHBreathContext Moving=HBreath,Still=HBreath;Moving.bMoving=true;Still.bMoving=false;
    const bool MovingReady=Mode>=0&&(bHScene?KKSpeech::CollectHBreath(Root,Personality,Mode,State,AnimId,Moving,PairMovingBreaths,MovingError):KKSpeech::CollectHBreath(Root,Personality,Mode,State,AnimId,true,PairMovingBreaths,MovingError));
    const bool StillReady=Mode>=0&&(bHScene?KKSpeech::CollectHBreath(Root,Personality,Mode,State,AnimId,Still,PairStillBreaths,StillError):KKSpeech::CollectHBreath(Root,Personality,Mode,State,AnimId,false,PairStillBreaths,StillError));
    const auto& Cues=bMoving?PairMovingBreaths:PairStillBreaths;Error=bMoving?MovingError:StillError;
    // Both sets decoded off the game thread into the speech cache (KKSpeech::DecodeOgg): the next cry of the loop, and the
    // set a change of speed switches to, then start without a decode in the frame (2026-11-12).
    {TArray<FString> Paths;for(const auto* Set:{&PairMovingBreaths,&PairStillBreaths})for(const FKKHBreathCue& C:*Set)Paths.AddUnique(C.Path);
     Async(EAsyncExecution::ThreadPool,[Paths=MoveTemp(Paths)](){for(const FString& P:Paths){TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> Pcm;FString Why;KKSpeech::DecodeOgg(P,Pcm,Why);}});}
    // A state with no breathing of its own (the insertion, OLoop before her climax): in the room she goes on as she was
    // (stopped first, it went silent there); elsewhere it stops as before.
    if(!(bMoving?MovingReady:StillReady)&&bHScene){UE_LOG(LogTemp,Display,TEXT("Pair breath: none for mode %d %s, she goes on as before: %s"),Mode,*State,*Error);return;}
    Female->StopHBreath();
    if(!(bMoving?MovingReady:StillReady)||!Female->BeginHBreath(Cues,FMath::Lerp(.94f,1.06f,Rate),Error)){
        if(SpeechStatus)SpeechStatus->SetText(FText::FromString(Error.IsEmpty()?OKReaderT(TEXT("reader.speech.no_breath")):Error));
        UE_LOG(LogTemp,Display,TEXT("Pair breath: none for mode %d %s moving=%d: %s"),Mode,*State,bMoving,*Error);
        return;
    }
    bSpeechWasPlaying=true;
    UE_LOG(LogTemp,Display,TEXT("Pair breath: mode %d %s moving=%d cues=%d playing (gauge %.0f fast %d experience %d: %s)"),Mode,*State,bMoving,Cues.Num(),HBreath.Gauge,HBreath.bFast,HBreath.Experience,*FString::JoinBy(Cues,TEXT(" "),[](const FKKHBreathCue& C){return C.Name;}));
    if(SpeechStatus){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("pose"),HeroineVoiceLabel(Personality));Args->SetStringField(TEXT("state"),State);Args->SetNumberField(TEXT("count"),Cues.Num());
    SpeechStatus->SetText(FText::FromString(OKReaderMsg(TEXT("reader.speech.breath"),Args)));}
}
