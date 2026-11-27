#include "KKSpeech.h"
#include "Dom/JsonObject.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Misc/ScopeLock.h"
#include "HAL/FileManager.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace {
struct FBreathInfo {TArray<int32> Ids,Cond,Voices;int32 State=0;};
struct FBreathPattern {int32 Mode=0;FString Anim;TArray<FBreathInfo> Info;};
struct FBreathIndex {
    FString Root;
    TArray<FBreathPattern> Patterns;
    TMap<FString,FString> Files;
    TMap<FString,TArray<FString>> Banks; // the file in each HExperience bank (h_breath_index version 2, ok-hbreath)
    TMap<FString,TArray<int32>> Faces;
    TMap<FString,int32> Mouths;
    TMap<FString,float> OpenMins;
    TMap<FString,FKKHFace> FaceRows; // the whole face of each face id
    TMap<FString,int32> MainVoice;
    TMap<int32,TArray<FBreathInfo>> Voices; // the intercourse voice table's rows (voice_03_00)
    TMap<FString,TArray<FString>> VoiceFiles; // personality|id: its file in each bank
    TMap<FString,TArray<int32>> VoiceFaceIds; // personality|id: the face each bank puts on (VoiceInfo.face)
    TMap<FString,FKKHFace> VoiceFaceRows;     // personality|face: HFaceList_cNN_01_03 (the voices' faces)
    TMap<int32,TArray<FBreathInfo>> Shorts;   // the short-gasp patterns (shortbreath_00), keyed by the touched area
    TMap<FString,TArray<FString>> ShortFiles; // personality|id: its file in each bank
    TMap<FString,TArray<int32>> ShortFaceIds; // personality|id: the face each bank puts on (ShortBreathInfo.face)
    TMap<FString,FKKHFace> ShortFaceRows;     // personality|face: HFaceList_cNN_02_00
};
bool ReadFace(const TSharedPtr<FJsonObject>& Row,FKKHFace& Face){
    double Mouth=0.,Open=0.,V=0.;
    if(!Row->TryGetNumberField(TEXT("mouth"),Mouth)||!Row->TryGetNumberField(TEXT("open"),Open))return false;
    Face.Mouth=int32(Mouth);Face.MouthOpen=float(Open);
    if(Row->TryGetNumberField(TEXT("eye"),V)){Face.Eye=int32(V);if(Row->TryGetNumberField(TEXT("brow"),V))Face.Brow=int32(V);
        if(Row->TryGetNumberField(TEXT("eyeOpen"),V))Face.EyeOpen=float(V);if(Row->TryGetNumberField(TEXT("tears"),V))Face.Tears=int32(V);
        if(Row->TryGetNumberField(TEXT("cheek"),V))Face.Cheek=float(V);Row->TryGetBoolField(TEXT("highlight"),Face.bHighlight);Row->TryGetBoolField(TEXT("blink"),Face.bBlink);}
    return true;
}
FString Key3(int32 A,int32 B,int32 C){return FString::Printf(TEXT("%d|%d|%d"),A,B,C);}
FString Key2(int32 A,int32 B){return FString::Printf(TEXT("%d|%d"),A,B);}
bool ReadInts(const TSharedPtr<FJsonObject>& Row,const TCHAR* Field,TArray<int32>& Out){
    const TArray<TSharedPtr<FJsonValue>>* Values=nullptr;if(!Row->TryGetArrayField(Field,Values))return false;
    for(const TSharedPtr<FJsonValue>& Value:*Values){double Number=0.;if(!Value.IsValid()||!Value->TryGetNumber(Number))return false;Out.Add(int32(Number));}
    return true;
}
bool LoadIndex(const FString& Root,TSharedPtr<const FBreathIndex,ESPMode::ThreadSafe>& Index,FString& Error){
    struct FEntry {int64 Size;FDateTime Modified;TSharedPtr<const FBreathIndex,ESPMode::ThreadSafe> Value;};
    static FCriticalSection Lock;static TMap<FString,FEntry> Cache;
    FString CachePath=FPaths::ConvertRelativePathToFull(Root/TEXT("h_breath_index.json"));FPaths::NormalizeFilename(CachePath);
    const int64 Size=IFileManager::Get().FileSize(*CachePath);const auto Modified=IFileManager::Get().GetTimeStamp(*CachePath);
    {FScopeLock Guard(&Lock);if(const auto* Entry=Cache.Find(CachePath);Entry&&Entry->Size==Size&&Entry->Modified==Modified){Index=Entry->Value;return true;}}
    FString Source;TSharedPtr<FJsonObject> Json;
    const FString Path=Root/TEXT("h_breath_index.json");
    if(!FFileHelper::LoadFileToString(Source,*Path)||!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Source),Json)||!Json.IsValid()){
        Error=TEXT("找不到性愛喘息索引 h_breath_index.json");return false;
    }
    FBreathIndex Fresh;Fresh.Root=Root;
    const TArray<TSharedPtr<FJsonValue>>* Patterns=nullptr;
    if(!Json->TryGetArrayField(TEXT("patterns"),Patterns)){Error=TEXT("性愛喘息索引沒有動作表");return false;}
    for(const TSharedPtr<FJsonValue>& Value:*Patterns){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        FBreathPattern Pattern;double Mode=0.;FString Anim;
        if(!Row->TryGetNumberField(TEXT("m"),Mode)||!Row->TryGetStringField(TEXT("anim"),Anim))continue;
        Pattern.Mode=int32(Mode);Pattern.Anim=Anim;
        const TArray<TSharedPtr<FJsonValue>>* Info=nullptr;if(!Row->TryGetArrayField(TEXT("info"),Info))continue;
        for(const TSharedPtr<FJsonValue>& InfoValue:*Info){
            const TSharedPtr<FJsonObject> InfoRow=InfoValue.IsValid()?InfoValue->AsObject():nullptr;if(!InfoRow.IsValid())continue;
            FBreathInfo Item;if(!ReadInts(InfoRow,TEXT("ids"),Item.Ids)||!ReadInts(InfoRow,TEXT("cond"),Item.Cond)||!ReadInts(InfoRow,TEXT("voices"),Item.Voices))continue;
            double State=0.;if(InfoRow->TryGetNumberField(TEXT("state"),State))Item.State=int32(State);
            Pattern.Info.Add(MoveTemp(Item));
        }
        Fresh.Patterns.Add(MoveTemp(Pattern));
    }
    const TArray<TSharedPtr<FJsonValue>>* Clips=nullptr;
    if(!Json->TryGetArrayField(TEXT("clips"),Clips)){Error=TEXT("性愛喘息索引沒有音檔表");return false;}
    for(const TSharedPtr<FJsonValue>& Value:*Clips){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double P=0.,M=0.,Id=0.;FString File;
        if(!Row->TryGetNumberField(TEXT("p"),P)||!Row->TryGetNumberField(TEXT("m"),M)||!Row->TryGetNumberField(TEXT("id"),Id)||!Row->TryGetStringField(TEXT("file"),File))continue;
        const FString Key=Key3(int32(P),int32(M),int32(Id));
        Fresh.Files.Add(Key,File);
        const TArray<TSharedPtr<FJsonValue>>* Banks=nullptr;if(Row->TryGetArrayField(TEXT("files"),Banks)){TArray<FString>& Bank=Fresh.Banks.Add(Key);for(const auto& B:*Banks)Bank.Add(B.IsValid()?B->AsString():FString());}
        TArray<int32> FaceIds;ReadInts(Row,TEXT("faces"),FaceIds);Fresh.Faces.Add(Key,MoveTemp(FaceIds));
    }
    const TArray<TSharedPtr<FJsonValue>>* Mouths=nullptr;
    if(Json->TryGetArrayField(TEXT("mouths"),Mouths))for(const TSharedPtr<FJsonValue>& Value:*Mouths){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double P=0.,M=0.,Id=0.;FKKHFace Face;
        if(!Row->TryGetNumberField(TEXT("p"),P)||!Row->TryGetNumberField(TEXT("m"),M)||!Row->TryGetNumberField(TEXT("id"),Id)||!ReadFace(Row,Face))continue;
        const FString Key=Key3(int32(P),int32(M),int32(Id));Fresh.Mouths.Add(Key,Face.Mouth);Fresh.OpenMins.Add(Key,Face.MouthOpen);
        Fresh.FaceRows.Add(Key,Face);
    }
    const TArray<TSharedPtr<FJsonValue>>* VoiceFaces=nullptr;
    if(Json->TryGetArrayField(TEXT("voiceFaces"),VoiceFaces))for(const TSharedPtr<FJsonValue>& Value:*VoiceFaces){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double P=0.,Id=0.;FKKHFace Face;
        if(Row->TryGetNumberField(TEXT("p"),P)&&Row->TryGetNumberField(TEXT("id"),Id)&&ReadFace(Row,Face))Fresh.VoiceFaceRows.Add(Key2(int32(P),int32(Id)),Face);
    }
    const TArray<TSharedPtr<FJsonValue>>* Voices=nullptr;
    if(Json->TryGetArrayField(TEXT("mainVoice"),Voices))for(const TSharedPtr<FJsonValue>& Value:*Voices){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double M=0.,Id=0.,Voice=-1.;
        if(!Row->TryGetNumberField(TEXT("m"),M)||!Row->TryGetNumberField(TEXT("id"),Id)||!Row->TryGetNumberField(TEXT("v"),Voice))continue;
        Fresh.MainVoice.Add(Key2(int32(M),int32(Id)),int32(Voice));
    }
    const TArray<TSharedPtr<FJsonValue>>* VoiceRows=nullptr;
    if(Json->TryGetArrayField(TEXT("voices"),VoiceRows))for(const TSharedPtr<FJsonValue>& Value:*VoiceRows){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double Id=0.;const TArray<TSharedPtr<FJsonValue>>* Info=nullptr;if(!Row->TryGetNumberField(TEXT("id"),Id)||!Row->TryGetArrayField(TEXT("info"),Info))continue;
        TArray<FBreathInfo>& Infos=Fresh.Voices.Add(int32(Id));
        for(const TSharedPtr<FJsonValue>& InfoValue:*Info){const TSharedPtr<FJsonObject> InfoRow=InfoValue.IsValid()?InfoValue->AsObject():nullptr;if(!InfoRow.IsValid())continue;
            FBreathInfo Item;ReadInts(InfoRow,TEXT("ids"),Item.Ids);ReadInts(InfoRow,TEXT("cond"),Item.Cond);ReadInts(InfoRow,TEXT("voices"),Item.Voices);double State=0.;if(InfoRow->TryGetNumberField(TEXT("state"),State))Item.State=int32(State);Infos.Add(MoveTemp(Item));}
    }
    const TArray<TSharedPtr<FJsonValue>>* VoiceClips=nullptr;
    if(Json->TryGetArrayField(TEXT("voiceClips"),VoiceClips))for(const TSharedPtr<FJsonValue>& Value:*VoiceClips){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double P=0.,Id=0.;const TArray<TSharedPtr<FJsonValue>>* Files=nullptr;if(!Row->TryGetNumberField(TEXT("p"),P)||!Row->TryGetNumberField(TEXT("id"),Id)||!Row->TryGetArrayField(TEXT("files"),Files))continue;
        TArray<FString>& Bank=Fresh.VoiceFiles.Add(Key2(int32(P),int32(Id)));for(const auto& F:*Files)Bank.Add(F.IsValid()?F->AsString():FString());
        TArray<int32> FaceIds;if(ReadInts(Row,TEXT("faces"),FaceIds))Fresh.VoiceFaceIds.Add(Key2(int32(P),int32(Id)),MoveTemp(FaceIds));
    }
    const TArray<TSharedPtr<FJsonValue>>* ShortRows=nullptr;
    if(Json->TryGetArrayField(TEXT("shorts"),ShortRows))for(const TSharedPtr<FJsonValue>& Value:*ShortRows){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double Id=0.;const TArray<TSharedPtr<FJsonValue>>* Info=nullptr;if(!Row->TryGetNumberField(TEXT("id"),Id)||!Row->TryGetArrayField(TEXT("info"),Info))continue;
        TArray<FBreathInfo>& Infos=Fresh.Shorts.Add(int32(Id));
        for(const TSharedPtr<FJsonValue>& InfoValue:*Info){const TSharedPtr<FJsonObject> InfoRow=InfoValue.IsValid()?InfoValue->AsObject():nullptr;if(!InfoRow.IsValid())continue;
            FBreathInfo Item;ReadInts(InfoRow,TEXT("cond"),Item.Cond);ReadInts(InfoRow,TEXT("voices"),Item.Voices);
            double State=0.;if(InfoRow->TryGetNumberField(TEXT("state"),State))Item.State=int32(State);Infos.Add(MoveTemp(Item));}
    }
    const TArray<TSharedPtr<FJsonValue>>* ShortClips=nullptr;
    if(Json->TryGetArrayField(TEXT("shortClips"),ShortClips))for(const TSharedPtr<FJsonValue>& Value:*ShortClips){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double P=0.,Id=0.;const TArray<TSharedPtr<FJsonValue>>* Files=nullptr;if(!Row->TryGetNumberField(TEXT("p"),P)||!Row->TryGetNumberField(TEXT("id"),Id)||!Row->TryGetArrayField(TEXT("files"),Files))continue;
        TArray<FString>& Bank=Fresh.ShortFiles.Add(Key2(int32(P),int32(Id)));for(const auto& F:*Files)Bank.Add(F.IsValid()?F->AsString():FString());
        TArray<int32> FaceIds;if(ReadInts(Row,TEXT("faces"),FaceIds))Fresh.ShortFaceIds.Add(Key2(int32(P),int32(Id)),MoveTemp(FaceIds));
    }
    const TArray<TSharedPtr<FJsonValue>>* ShortFaces=nullptr;
    if(Json->TryGetArrayField(TEXT("shortFaces"),ShortFaces))for(const TSharedPtr<FJsonValue>& Value:*ShortFaces){
        const TSharedPtr<FJsonObject> Row=Value.IsValid()?Value->AsObject():nullptr;if(!Row.IsValid())continue;
        double P=0.,Id=0.;FKKHFace Face;
        if(Row->TryGetNumberField(TEXT("p"),P)&&Row->TryGetNumberField(TEXT("id"),Id)&&ReadFace(Row,Face))Fresh.ShortFaceRows.Add(Key2(int32(P),int32(Id)),Face);
    }
    if(Fresh.Patterns.IsEmpty()||Fresh.Files.IsEmpty()){Error=TEXT("性愛喘息索引是空的");return false;}
    Index=MakeShared<FBreathIndex,ESPMode::ThreadSafe>(MoveTemp(Fresh));
    {FScopeLock Guard(&Lock);if(Cache.Num()>=8)Cache.Reset();Cache.Add(CachePath,FEntry{Size,Modified,Index});}return true;
}
// HVoiceCtrl.IsBreathPtnConditions with what a scene knows (FKKHBreathContext); no hands, kiss, items or gentleness.
bool AllowsNow(int32 Condition,const FKKHBreathContext& C,int32 MainVoice){
    if(Condition<0)return true; // -1: no condition (the after-climax rows; IsBreathPtnConditions has no case for it)
    if(Condition>=90)return false;
    switch(Condition){
    case 0:return C.Gauge>=50.f;
    case 1:return C.Gauge<50.f;
    // No items (speedItem, IsItemTouch), the main girl, and gentles false (no link chain here, as at a scene's start).
    case 6:case 10:case 15:case 16:return true;
    case 7:case 11:case 14:case 17:return false;
    case 2:return C.bHand;                // hand.IsAction: his hands on her
    case 3:return !C.bHand;
    case 8:return C.bKiss;                 // hand.IsKissAction
    case 9:return !C.bKiss;
    case 4:return !C.bFast;
    case 5:return C.bFast;
    case 12:return C.bMoving;
    case 13:return !C.bMoving;
    case 18:return MainVoice<0||MainVoice==0;
    case 19:return MainVoice<0||MainVoice==1;
    default:return false;
    }
}
// HVoiceCtrl.GetStateSelect: her bank, 淫乱 always the last; states 8 / 9 the first bank until she has had it there.
int32 BankFor(int32 State,const FKKHBreathContext& C){
    const int32 Experience=FMath::Clamp(C.Experience,0,3);if(Experience==3)return 3;
    // Every row's own gate, as the original has it: her experience, but the first bank until she has had anything there
    // (the original's 0.05 on hAreaExps / countKokanH / countAnalH). massageExps (7 / 10) are not kept here, so those
    // rows stay on the first bank unless she is 淫乱, which the line above already answered.
    switch(State){
    case 0:return Experience;
    case 1:return C.bKissed?FMath::Max(Experience,1):0; // isKiss: her first time still moves up a bank
    case 2:return C.ChestDev>=.05f?Experience:0;
    case 3:return C.CrotchDev>=.05f?Experience:0;
    case 4:return C.AnalDev>=.05f?Experience:0;
    case 5:return C.ButtDev>=.05f?Experience:0;
    case 6:return C.NippleDev>=.05f?Experience:0;
    case 8:return C.bHadVaginal?Experience:0;
    case 9:return C.bHadAnal?Experience:0;
    default:return 0; // 7 / 10: her massage experience, which this project does not keep
    }
}
// HVoiceCtrl.IsShortPtnConditions for the one-on-one's own modes (0 caress, 1 service, 2 intercourse; no 3P here, so the
// 3P branches of 0 / 1 / 2 are left out and those conditions reduce to what the original does for a plain scene).
bool ShortAllows(int32 Condition,int32 Mode,const FString& State,const FKKHBreathContext& C){
    const bool bLoop=State==TEXT("WLoop")||State==TEXT("SLoop")||State==TEXT("OLoop")||State==TEXT("IN_Start")||State==TEXT("IN_Loop");
    switch(Condition){
    case 0:return !(Mode==1&&(C.SysTaii==1||C.SysTaii==2)&&bLoop);
    case 1:return bLoop&&Mode==1&&C.SysTaii==1;
    case 2:return bLoop&&Mode==1&&C.SysTaii==2;
    case 3:return !C.bWeakTouch;
    case 4:return C.bWeakTouch;
    case 5:return C.VoiceKind!=1;
    case 6:return C.VoiceKind!=0;
    // Her mouth round him: the service pose's loop action 7, or a pose whose voices are the oral ones in its oral loops.
    case 7:case 8:{const bool bOral=(Mode==1&&((C.HoushiLoopW==7&&State==TEXT("WLoop"))||(C.HoushiLoopS==7&&State==TEXT("SLoop"))))
            ||(C.VoiceKind==2&&(State==TEXT("OLoop")||State==TEXT("IN_Start")||State==TEXT("IN_Loop")));
        return Condition==7?!bOral:bOral;}
    case 9:return C.bAfterLine;
    case 10:return !C.bAfterLine;
    default:return true; // the original's switch has no other case: an unknown condition does not refuse the row
    }
}
// HVoiceCtrl.IsPtnConditionsSonyu with what the one-on-one scene knows. Items are off, so the rows that ask whether an
// item is stuck anywhere (3 / 12) are left with only their other half, her anus' 100; 4 and 13 read her weak point,
// which this project does not keep, so they behave as the original's weakPoint == -1 (4 never, 13 whenever he touches).
bool SonyuAllows(int32 Condition,const FKKHBreathContext& C){
    if(Condition>=90)return false;
    switch(Condition){
    case 0:return !C.bAnal;
    case 1:return C.bAnal;
    case 2:return C.bHand;
    case 11:return !C.bHand;
    case 3:return C.AnalDev<100.f;
    case 12:return C.AnalDev>=100.f;
    case 5:return C.bKiss;
    case 6:return !C.bKiss;
    case 7:return C.bCondom;
    case 8:return !C.bCondom;
    case 9:return C.bDanger;
    case 10:return !C.bDanger;
    case 13:return C.bHand;
    case 14:return C.bVirginFirst;
    case 15:return !C.bVirginFirst;
    case 16:return C.bAnalVirginFirst;
    case 17:return !C.bAnalVirginFirst;
    default:return false;                          // 4 (her weak point), 18, 19
    }
}
bool Allows(int32 Condition,bool bMoving,int32 MainVoice){
    // Gallery has no pleasure gauge, hand, kiss or speed-motion toggle.
    // Those stay at the scene-start defaults HVoiceCtrl uses before any of them are set.
    if(Condition>=90)return false;
    switch(Condition){
    case 0:return false;
    case 1:case 3:case 4:case 6:case 9:case 10:case 15:case 16:return true;
    case 2:case 5:case 7:case 8:case 11:case 14:case 17:return false;
    case 12:return bMoving;
    case 13:return !bMoving;
    case 18:return MainVoice<0||MainVoice==0;
    case 19:return MainVoice<0||MainVoice==1;
    default:return false;
    }
}
}
bool KKSpeech::PrepareHBreathIndex(const FString& Root,FString& Error){
    TSharedPtr<const FBreathIndex,ESPMode::ThreadSafe> Index;Error.Reset();return LoadIndex(Root,Index,Error);
}
namespace {
// Both pickers: Allow is the condition test, Bank which file bank an info row's state reads (0: the first-time file).
bool CollectBreath(const FString& Root,int32 Personality,int32 Mode,const FString& State,int32 AnimId,TFunctionRef<bool(int32 Condition,int32 MainVoice)> Allow,TFunctionRef<int32(int32 InfoState)> Bank,TArray<FKKHBreathCue>& Out,FString& Error){
    Out.Reset();Error.Reset();
    if(Personality<0||Personality>39||Mode<0||Mode>7||State.IsEmpty()){Error=TEXT("沒有對應的女角性愛喘息");return false;}
    TSharedPtr<const FBreathIndex,ESPMode::ThreadSafe> SharedIndex;if(!LoadIndex(Root,SharedIndex,Error))return false;const FBreathIndex& Index=*SharedIndex;
    const FBreathPattern* Pattern=Index.Patterns.FindByPredicate([&](const FBreathPattern& Item){return Item.Mode==Mode&&Item.Anim==State;});
    if(!Pattern){Error=FString::Printf(TEXT("動作 %s 沒有喘息表"),*State);return false;}
    const int32* MainVoiceValue=Index.MainVoice.Find(Key2(Mode,AnimId));
    const int32 MainVoice=MainVoiceValue?*MainVoiceValue:-1;
    // Modes 6 and 7 reuse the houshi / sonyu clip banks. Face lists stay on the real mode.
    const int32 ClipMode=Mode==6?1:Mode==7?2:Mode;
    TSet<int32> Seen;
    for(const FBreathInfo& Info:Pattern->Info){
        if(Info.Ids.Num()&&!Info.Ids.Contains(-1)&&!Info.Ids.Contains(AnimId))continue;
        bool bAllowed=true;for(const int32 Condition:Info.Cond)if(!Allow(Condition,MainVoice)){bAllowed=false;break;}
        if(!bAllowed)continue;
        for(const int32 Voice:Info.Voices){
            if(Seen.Contains(Voice))continue;
            const FString* File=Index.Files.Find(Key3(Personality,ClipMode,Voice));if(!File)continue;
            const int32 B=Bank(Info.State);if(const TArray<FString>* Banks=Index.Banks.Find(Key3(Personality,ClipMode,Voice));B>0&&Banks&&Banks->IsValidIndex(B)&&!(*Banks)[B].IsEmpty())File=&(*Banks)[B];
            FKKHBreathCue Cue;Cue.Name=*File;Cue.Path=Root/FString::Printf(TEXT("audio/c%02d/h/%s.ogg"),Personality,**File);
            if(!IFileManager::Get().FileExists(*Cue.Path))continue;
            if(const TArray<int32>* FaceIds=Index.Faces.Find(Key3(Personality,ClipMode,Voice)))for(const int32 Face:*FaceIds){
                const FString FaceKey=Key3(Personality,Mode,Face);
                if(const int32* Mouth=Index.Mouths.Find(FaceKey)){Cue.Mouths.Add(*Mouth);Cue.OpenMins.Add(Index.OpenMins.FindRef(FaceKey));Cue.Faces.Add(Index.FaceRows.FindRef(FaceKey));}
            }
            Seen.Add(Voice);Out.Add(MoveTemp(Cue));
        }
    }
    Out.Sort([](const FKKHBreathCue& A,const FKKHBreathCue& B){return A.Name<B.Name;});
    if(Out.IsEmpty()){Error=FString::Printf(TEXT("%s 在這個條件下沒有已擷取的喘息"),*State);return false;}
    return true;
}
}
bool KKSpeech::CollectHBreath(const FString& Root,int32 Personality,int32 Mode,const FString& State,int32 AnimId,bool bMoving,TArray<FKKHBreathCue>& Out,FString& Error){
    return CollectBreath(Root,Personality,Mode,State,AnimId,[bMoving](int32 Condition,int32 MainVoice){return Allows(Condition,bMoving,MainVoice);},[](int32){return 0;},Out,Error);
}
bool KKSpeech::CollectHVoice(const FString& Root,int32 Personality,int32 Row,int32 AnimId,const FKKHBreathContext& Context,TArray<FKKHBreathCue>& Out,FString& Error){
    Out.Reset();Error.Reset();
    TSharedPtr<const FBreathIndex,ESPMode::ThreadSafe> SharedIndex;if(!LoadIndex(Root,SharedIndex,Error))return false;const FBreathIndex& Index=*SharedIndex;
    const TArray<FBreathInfo>* Infos=Index.Voices.Find(Row);if(!Infos){Error=FString::Printf(TEXT("性愛語音表沒有第 %d 列（舊索引：用 ok-hbreath 重新匯出）"),Row);return false;}
    TSet<FString> Seen;
    for(const FBreathInfo& Info:*Infos){
        if(Info.Ids.Num()&&!Info.Ids.Contains(-1)&&!Info.Ids.Contains(AnimId))continue;
        bool bAllowed=true;for(const int32 Condition:Info.Cond)if(!SonyuAllows(Condition,Context)){bAllowed=false;break;}
        if(!bAllowed)continue;
        const int32 B=BankFor(Info.State,Context);
        for(const int32 Voice:Info.Voices){const TArray<FString>* Banks=Index.VoiceFiles.Find(Key2(Personality,Voice));if(!Banks||Banks->IsEmpty())continue;
            const int32 Used=Banks->IsValidIndex(B)&&!(*Banks)[B].IsEmpty()?B:0;const FString& File=(*Banks)[Used];if(Seen.Contains(File))continue;
            FKKHBreathCue Cue;Cue.Name=File;Cue.Path=Root/FString::Printf(TEXT("audio/c%02d/h/%s.ogg"),Personality,*File);
            if(!IFileManager::Get().FileExists(*Cue.Path))continue;
            // The face this bank's line puts on (FaceListCtrl.SetFace(voiceInfo.face, kind 1, action 3)): one, as the voice.
            if(const TArray<int32>* FaceIds=Index.VoiceFaceIds.Find(Key2(Personality,Voice));FaceIds&&FaceIds->IsValidIndex(Used))
                if(const FKKHFace* Face=Index.VoiceFaceRows.Find(Key2(Personality,(*FaceIds)[Used]))){Cue.Mouths.Add(Face->Mouth);Cue.OpenMins.Add(Face->MouthOpen);Cue.Faces.Add(*Face);}
            Seen.Add(File);Out.Add(MoveTemp(Cue));}
    }
    if(Out.IsEmpty()){Error=FString::Printf(TEXT("第 %d 列沒有已擷取的叫聲"),Row);return false;}
    return true;
}
// HandCtrl's AibuColliderKind - 1 into HAibu's short-gasp patterns {-1,0,1,2,3,4,5} (her lips have none), and anything
// past her six touched areas is the hit reaction's own pattern 6 (HandCtrl.cs:1411).
int32 KKSpeech::HShortPatternForArea(int32 Area){
    switch(Area){
    case 0:return -1;  // her lips (the kiss): the original plays no short gasp
    case 1:return 0;   // her chest (muneL)
    case 2:return 2;   // her crotch (kokan)
    case 3:return 3;   // her anus
    case 4:return 4;   // her buttocks (siriL)
    case 5:return 1;   // her nipples: the breast's other side (muneR)
    default:return Area>5?6:-1;
    }
}
bool KKSpeech::CollectHShortBreath(const FString& Root,int32 Personality,int32 Pattern,int32 Mode,const FString& State,const FKKHBreathContext& Context,TArray<FKKHBreathCue>& Out,FString& Error){
    Out.Reset();Error.Reset();
    if(Pattern<0){Error=TEXT("這個部位沒有短喘");return false;}
    TSharedPtr<const FBreathIndex,ESPMode::ThreadSafe> SharedIndex;if(!LoadIndex(Root,SharedIndex,Error))return false;const FBreathIndex& Index=*SharedIndex;
    const TArray<FBreathInfo>* Infos=Index.Shorts.Find(Pattern);
    if(!Infos){Error=FString::Printf(TEXT("短喘表沒有第 %d 組（舊索引：用 ok-hbreath 重新匯出）"),Pattern);return false;}
    TSet<FString> Seen;
    for(const FBreathInfo& Info:*Infos){
        bool bAllowed=true;for(const int32 Condition:Info.Cond)if(!ShortAllows(Condition,Mode,State,Context)){bAllowed=false;break;}
        if(!bAllowed)continue;
        const int32 B=BankFor(Info.State,Context);
        for(const int32 Voice:Info.Voices){
            const TArray<FString>* Banks=Index.ShortFiles.Find(Key2(Personality,Voice));if(!Banks||Banks->IsEmpty())continue;
            const int32 Used=Banks->IsValidIndex(B)&&!(*Banks)[B].IsEmpty()?B:0;const FString& File=(*Banks)[Used];
            if(File.IsEmpty()||Seen.Contains(File))continue;
            FKKHBreathCue Cue;Cue.Name=File;Cue.Path=Root/FString::Printf(TEXT("audio/c%02d/h/%s.ogg"),Personality,*File);
            if(!IFileManager::Get().FileExists(*Cue.Path))continue;
            // The face the gasp puts on (SetFace(shortInfo.face, kind 2, action 0)): one, as the gasp.
            if(const TArray<int32>* FaceIds=Index.ShortFaceIds.Find(Key2(Personality,Voice));FaceIds&&FaceIds->IsValidIndex(Used))
                if(const FKKHFace* Face=Index.ShortFaceRows.Find(Key2(Personality,(*FaceIds)[Used]))){Cue.Mouths.Add(Face->Mouth);Cue.OpenMins.Add(Face->MouthOpen);Cue.Faces.Add(*Face);}
            Seen.Add(File);Out.Add(MoveTemp(Cue));
        }
    }
    if(Out.IsEmpty()){Error=FString::Printf(TEXT("第 %d 組短喘在這個條件下沒有已擷取的音檔"),Pattern);return false;}
    return true;
}
bool KKSpeech::CollectHBreath(const FString& Root,int32 Personality,int32 Mode,const FString& State,int32 AnimId,const FKKHBreathContext& Context,TArray<FKKHBreathCue>& Out,FString& Error){
    return CollectBreath(Root,Personality,Mode,State,AnimId,[&Context](int32 Condition,int32 MainVoice){return AllowsNow(Condition,Context,MainVoice);},[&Context](int32 InfoState){return BankFor(InfoState,Context);},Out,Error);
}
