#pragma once
#include "CoreMinimal.h"
#include "Sound/SoundWaveProcedural.h"
#include "Sound/SoundGenerator.h"
#include <atomic>
#include "KKSpeech.generated.h"

USTRUCT(BlueprintType)
struct FKKSpeechLine {
    GENERATED_BODY()
    UPROPERTY(BlueprintReadOnly) FString Id;
    UPROPERTY(BlueprintReadOnly) FString Text;
    UPROPERTY(BlueprintReadOnly) FString AudioPath;
    UPROPERTY(BlueprintReadOnly) int32 Personality=0;
};

struct FKKSpeechPcm {
    TArray<int16> Samples;
    int32 SampleRate=0,Channels=0;
};
struct FKKSpeechMeter {
    TAtomic<float> Rms{0.f};
    TAtomic<int32> RenderedFrames{0};
    std::atomic<uint32> ClockSeq{0};
    std::atomic<double> BlockAudioSeconds{0.0};
    std::atomic<double> BlockWallSeconds{0.0};
    std::atomic<bool> bFinished{false};

    void WriteClockAnchor(double InAudioSeconds, double InWallSeconds, bool bInFinished) {
        const uint32 Seq = ClockSeq.load(std::memory_order_relaxed);
        ClockSeq.store(Seq + 1u, std::memory_order_release);
        BlockAudioSeconds.store(InAudioSeconds, std::memory_order_relaxed);
        BlockWallSeconds.store(InWallSeconds, std::memory_order_relaxed);
        bFinished.store(bInFinished, std::memory_order_relaxed);
        ClockSeq.store(Seq + 2u, std::memory_order_release);
    }

    bool ReadClockAnchor(uint32& InOutSeq, double& OutAudioSeconds, double& OutWallSeconds, bool& OutFinished) const {
        for (int32 Attempt = 0; Attempt < 4; ++Attempt) {
            const uint32 Seq1 = ClockSeq.load(std::memory_order_acquire);
            if (Seq1 == 0u || (Seq1 & 1u) != 0u) continue;
            const double AudioSec = BlockAudioSeconds.load(std::memory_order_relaxed);
            const double WallSec = BlockWallSeconds.load(std::memory_order_relaxed);
            const bool bFin = bFinished.load(std::memory_order_relaxed);
            std::atomic_thread_fence(std::memory_order_acquire);
            const uint32 Seq2 = ClockSeq.load(std::memory_order_relaxed);
            if (Seq1 == Seq2) {
                const bool bChanged = (Seq1 != InOutSeq);
                InOutSeq = Seq1;
                OutAudioSeconds = AudioSec;
                OutWallSeconds = WallSec;
                OutFinished = bFin;
                return bChanged;
            }
        }
        return false;
    }
};
// One face of the original's H face list (HFaceList_cNN_KK_AA, FaceListCtrl.SetFace): Eye -1 in an index exported before
// the whole face was (only the mouth then).
struct FKKHFace {
    int32 Eye=-1,Brow=-1,Mouth=0,Tears=0;
    float EyeOpen=1.f,MouthOpen=0.f,Cheek=0.f;
    bool bHighlight=true,bBlink=true;
};
struct FKKHBreathCue {
    FString Path;
    FString Name;
    TArray<int32> Mouths;
    TArray<float> OpenMins;
    TArray<FKKHFace> Faces; // as Mouths, the whole face
};
// What HVoiceCtrl.IsBreathPtnConditions and GetStateSelect read when they pick her breathing: her pleasure gauge (0..100;
// conditions 0 / 1 split at 50), his fast motion (voice.speedMotion, conditions 4 / 5), whether they move (12 / 13), and
// her HExperience (0 初めて .. 3 淫乱; the bank of files) with whether she has had him in her / in her behind before
// (state 8 / 9 use bank 0 until then). No hands, kiss, items or gentleness in the scenes that ask.
struct FKKHBreathContext {
    float Gauge=0.f;
    bool bFast=false;
    bool bMoving=false;
    int32 Experience=0;
    bool bHadVaginal=false;
    bool bHadAnal=false;
    // The intercourse voice table's conditions (HVoiceCtrl.IsPtnConditionsSonyu): in her anus, his condom, and her first
    // time there this scene while still a virgin (isVirgin && !count.isInsertKokan; the anal one likewise).
    bool bAnal=false;
    bool bCondom=false;
    bool bVirginFirst=false;
    bool bAnalVirginFirst=false;
    // What the one-on-one scene knows and the gallery does not (HVoiceCtrl's own flags, so the rows that ask for them
    // can play at all): his hands on her (hand.IsAction), the kiss (hand.IsKissAction), her fertile day
    // (HFlag.GetMenstruation == 危険日) and how used to her anus she is (hAreaExps[3], whose 100 splits two of the
    // intercourse table's conditions). flags.voice.gentles is NOT the panel's 強弱: HVoiceCtrl sets it from a voice
    // link chain this project does not keep, so it stays false, as it does in the original before any link plays.
    bool bHand=false;
    bool bKiss=false;
    bool bDanger=false;
    float AnalDev=0.f;
    // Her other areas' development, for the banks a row's `state` asks for (HVoiceCtrl.GetStateSelect 1-7 and 10: the
    // first bank until she has had anything there). massageExps (7 / 10) have no counterpart here and stay 0, so those
    // rows read the first bank unless she is 淫乱, which takes the last bank whatever the row asks.
    bool bKissed=false;
    float ChestDev=0.f;
    float CrotchDev=0.f;
    float ButtDev=0.f;
    float NippleDev=0.f;
    // What her short gasps (HVoiceCtrl.IsShortPtnConditions) ask beyond the pose and state: this pose's sysTaii,
    // numVoiceKindID and houshiLoopActionW / S (h_poses.json), whether this touch is on a weak spot
    // (isShortsPlayTouchWeak) and whether a spoken line or start voice was the last thing out of her (conditions 9 / 10).
    int32 SysTaii=0;
    int32 VoiceKind=-1;
    int32 HoushiLoopW=-1;
    int32 HoushiLoopS=-1;
    bool bWeakTouch=false;
    bool bAfterLine=false;
};
namespace KKSpeech {
    // A voice's general lines, parsed once per index file (comm_lines.json) and voice; waits for a running prefetch.
    KKUNITYBUNDLE_API bool LoadLines(const FString& Root,int32 Personality,TArray<FKKSpeechLine>& Lines,FString& Error);
    // LoadLines started on the thread pool (a card load names the voice before its speech panel asks for it).
    KKUNITYBUNDLE_API void PrefetchLines(const FString& Root,int32 Personality);
    KKUNITYBUNDLE_API bool DecodeOgg(const FString& Path,TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe>& Out,FString& Error);
    // DecodeOgg without its cache of decoded clips (a file read once, e.g. one of her spoken lines).
    KKUNITYBUNDLE_API bool DecodeOggUncached(const FString& Path,TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe>& Out,FString& Error);
    KKUNITYBUNDLE_API float MouthRate(float Rms,float& Previous);
    KKUNITYBUNDLE_API ISoundGeneratorPtr MakeGenerator(TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> Pcm,TSharedPtr<FKKSpeechMeter,ESPMode::ThreadSafe> Meter,float StartSeconds=0.f,int32 OutputRate=0);
    // First-time H breath (experience bucket 0) for one animator state.
    KKUNITYBUNDLE_API bool CollectHBreath(const FString& Root,int32 Personality,int32 Mode,const FString& State,int32 AnimId,bool bMoving,TArray<FKKHBreathCue>& Out,FString& Error);
    // Her breathing for one animator state as the original picks it now (gauge, speed, her experience bank).
    KKUNITYBUNDLE_API bool CollectHBreath(const FString& Root,int32 Personality,int32 Mode,const FString& State,int32 AnimId,const FKKHBreathContext& Context,TArray<FKKHBreathCue>& Out,FString& Error);
    // Her short gasp when he touches her (HVoiceCtrl.ShortBreathProc): the pattern is the area he touched
    // (0 her left breast, 1 right, 2 her crotch, 3 her anus, 4 / 5 her buttocks, 6 the rest of her as a hit reaction,
    // 7 him entering her, 8 her anus), and the pose's mode and animator state decide which of its rows may play.
    KKUNITYBUNDLE_API bool CollectHShortBreath(const FString& Root,int32 Personality,int32 Pattern,int32 Mode,const FString& State,const FKKHBreathContext& Context,TArray<FKKHBreathCue>& Out,FString& Error);
    // The short-gasp pattern for an area of her in the panel's own order (0 kiss, 1 chest, 2 crotch, 3 anal, 4 butt,
    // 5 nipples, 6.. the rest of her body): -1 where the original has no gasp for it (her lips).
    KKUNITYBUNDLE_API int32 HShortPatternForArea(int32 Area);
    KKUNITYBUNDLE_API bool PrepareHBreathIndex(const FString& Root,FString& Error);
    // Her cries for one row of the intercourse voice table (HSonyu plays 300 + row: 25 her climax in the slow loop, 26 in
    // the fast one) for this animation, from her experience bank (h_breath_index version 2 "voices").
    // The same sound played Tempo times as fast at its own pitch (WSOLA: overlapped windows taken further apart, each
    // matched to the last by its waveform). Tempo 1 or less returns In.
    KKUNITYBUNDLE_API TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> TimeStretch(const TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe>& In,float Tempo);
    KKUNITYBUNDLE_API bool CollectHVoice(const FString& Root,int32 Personality,int32 Row,int32 AnimId,const FKKHBreathContext& Context,TArray<FKKHBreathCue>& Out,FString& Error);
}

UCLASS()
class KKUNITYBUNDLE_API UKKSpeechWave : public USoundWaveProcedural {
    GENERATED_BODY()
public:
    void Init(TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> InPcm,int32 PlaybackSampleRate);
    virtual ISoundGeneratorPtr CreateSoundGenerator(const FSoundGeneratorInitParams& Params) override;
    TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> Pcm;
    TSharedPtr<FKKSpeechMeter,ESPMode::ThreadSafe> Meter;
};
