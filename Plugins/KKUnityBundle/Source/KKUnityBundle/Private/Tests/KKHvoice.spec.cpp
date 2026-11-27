#include "KKSpeech.h"
#include "Async/Async.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"
#include "Misc/AutomationTest.h"
#include "KKTestPaths.h"
#if WITH_DEV_AUTOMATION_TESTS && WITH_EDITOR
// The voice dump this machine has (KKTestPaths.h), asked for when a test runs: not a file-scope
// constant, which would be built before the config is loaded.
namespace {FString BreathRoot(){return KKTest::VoiceRoot();}}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKHBreathSelection,"OpenKoikatsu.Speech.HBreath",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKHBreathSelection::RunTest(const FString&){KKTEST_SKIP_WITHOUT_VOICES();
    TArray<FKKHBreathCue> Cues;FString Error;
    if(!TestTrue(TEXT("sonyu WLoop breath"),KKSpeech::CollectHBreath(BreathRoot(),0,2,TEXT("WLoop"),0,true,Cues,Error))){AddError(Error);return false;}
    if(!TestEqual(TEXT("two normal-speed moans"),Cues.Num(),2))return false;
    TestEqual(TEXT("first moan"),Cues[0].Name,TEXT("h_ko_00_00_075"));
    TestEqual(TEXT("second moan"),Cues[1].Name,TEXT("h_ko_00_00_076"));
    TestEqual(TEXT("mouth pattern"),Cues[0].Mouths.Num()?Cues[0].Mouths[0]:-1,14);
    TestTrue(TEXT("open floor"),Cues[0].OpenMins.Num()&&FMath::IsNearlyEqual(Cues[0].OpenMins[0],.3f,1e-4f));
    TestTrue(TEXT("personality path"),Cues[0].Path.Contains(TEXT("audio/c00/h/")));
    TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> Pcm;
    if(!TestTrue(TEXT("moan decodes"),KKSpeech::DecodeOgg(Cues[0].Path,Pcm,Error))){AddError(Error);return false;}
    TestTrue(TEXT("moan samples"),Pcm->Samples.Num()>0);
    TestFalse(TEXT("animation filter"),KKSpeech::CollectHBreath(BreathRoot(),0,2,TEXT("WLoop"),5,true,Cues,Error));
    TestFalse(TEXT("unknown state"),KKSpeech::CollectHBreath(BreathRoot(),0,2,TEXT("NotAState"),0,true,Cues,Error));
    if(!TestTrue(TEXT("idle breath"),KKSpeech::CollectHBreath(BreathRoot(),0,2,TEXT("Idle"),0,true,Cues,Error))){AddError(Error);return false;}
    TestTrue(TEXT("idle is not the thrust moan"),Cues.Num()>0&&Cues[0].Name!=TEXT("h_ko_00_00_075"));
    if(!TestTrue(TEXT("other heroine"),KKSpeech::CollectHBreath(BreathRoot(),30,2,TEXT("WLoop"),0,true,Cues,Error))){AddError(Error);return false;}
    TestTrue(TEXT("c30 bank"),Cues.Num()>0&&Cues[0].Path.Contains(TEXT("audio/c30/h/")));
    return true;
}
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKHBreathCache,"OpenKoikatsu.Speech.HBreathCache",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKHBreathCache::RunTest(const FString&){
    const FString Root=FPaths::ProjectSavedDir()/TEXT("Tests/HBreathCache")/FGuid::NewGuid().ToString();
    IFileManager::Get().MakeDirectory(*(Root/TEXT("audio/c00/h")),true);
    const FString IndexPath=Root/TEXT("h_breath_index.json");
    auto Write=[&](const FString& Name){const FString Json=FString::Printf(TEXT("{\"patterns\":[{\"m\":2,\"anim\":\"WLoop\",\"info\":[{\"ids\":[-1],\"cond\":[],\"voices\":[75]}]}],\"clips\":[{\"p\":0,\"m\":2,\"id\":75,\"file\":\"%s\",\"faces\":[]}]}"),*Name);
        return FFileHelper::SaveStringToFile(TEXT("fixture"),*(Root/TEXT("audio/c00/h")/(Name+TEXT(".ogg"))))&&FFileHelper::SaveStringToFile(Json,*IndexPath);};
    if(!TestTrue(TEXT("Write first index revision"),Write(TEXT("sample_a"))))return false;
    TArray<TFuture<bool>> Jobs;
    for(int32 I=0;I<8;++I)Jobs.Add(Async(EAsyncExecution::ThreadPool,[Root](){FString Error;TArray<FKKHBreathCue> Cues;
        return KKSpeech::PrepareHBreathIndex(Root,Error)&&KKSpeech::CollectHBreath(Root,0,2,TEXT("WLoop"),0,true,Cues,Error)&&Cues.Num()==1&&Cues[0].Name==TEXT("sample_a");}));
    for(auto& Job:Jobs)TestTrue(TEXT("Concurrent preparation and lookup retain immutable index"),Job.Get());
    TestTrue(TEXT("Write new index revision"),Write(TEXT("sample_b_long")));
    FString Error;TArray<FKKHBreathCue> Cues;
    TestTrue(TEXT("Changed source invalidates shared index"),KKSpeech::CollectHBreath(Root,0,2,TEXT("WLoop"),0,true,Cues,Error)&&Cues.Num()==1&&Cues[0].Name==TEXT("sample_b_long"));
    return true;
}
// The whole face of the face list comes with a breath (FaceListCtrl.SetFace); an index without it gives Eye -1.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKHBreathFace,"OpenKoikatsu.Speech.HBreathFace",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKHBreathFace::RunTest(const FString&){
    const FString Root=FPaths::ProjectSavedDir()/TEXT("Tests/HBreathFace")/FGuid::NewGuid().ToString();
    IFileManager::Get().MakeDirectory(*(Root/TEXT("audio/c00/h")),true);
    auto Write=[&](const TCHAR* Face){const FString Json=FString::Printf(TEXT("{\"patterns\":[{\"m\":2,\"anim\":\"WLoop\",\"info\":[{\"ids\":[-1],\"cond\":[],\"voices\":[75]}]}],\"clips\":[{\"p\":0,\"m\":2,\"id\":75,\"file\":\"moan\",\"faces\":[3]}],\"mouths\":[%s]}"),Face);
        return FFileHelper::SaveStringToFile(TEXT("fixture"),*(Root/TEXT("audio/c00/h/moan.ogg")))&&FFileHelper::SaveStringToFile(Json,*(Root/TEXT("h_breath_index.json")));};
    if(!TestTrue(TEXT("Write index with the whole face"),Write(TEXT("{\"p\":0,\"m\":2,\"id\":3,\"mouth\":10,\"open\":0.5,\"eye\":4,\"brow\":2,\"eyeOpen\":0.9,\"tears\":1,\"cheek\":0.75,\"highlight\":false,\"blink\":true}"))))return false;
    TArray<FKKHBreathCue> Cues;FString Error;
    if(!TestTrue(TEXT("Breath found"),KKSpeech::CollectHBreath(Root,0,2,TEXT("WLoop"),0,true,Cues,Error)&&Cues.Num()==1&&Cues[0].Faces.Num()==1)){AddError(Error);return false;}
    const FKKHFace& F=Cues[0].Faces[0];
    TestEqual(TEXT("eye"),F.Eye,4);TestEqual(TEXT("brow"),F.Brow,2);TestEqual(TEXT("mouth"),F.Mouth,10);TestEqual(TEXT("tears"),F.Tears,1);
    TestTrue(TEXT("eye open"),FMath::IsNearlyEqual(F.EyeOpen,.9f,1e-4f));TestTrue(TEXT("cheek"),FMath::IsNearlyEqual(F.Cheek,.75f,1e-4f));TestFalse(TEXT("highlight"),F.bHighlight);
    if(!TestTrue(TEXT("Write index with only the mouth"),Write(TEXT("{\"p\":0,\"m\":2,\"id\":3,\"mouth\":10,\"open\":0.5}"))))return false;
    TestTrue(TEXT("Old index: no face"),KKSpeech::CollectHBreath(Root,0,2,TEXT("WLoop"),0,true,Cues,Error)&&Cues.Num()==1&&Cues[0].Faces.Num()==1&&Cues[0].Faces[0].Eye==-1&&Cues[0].Mouths[0]==10);
    return true;
}
// A voice-table line brings the face of the bank it plays from (VoiceInfo.face -> HFaceList_cNN_01_03).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKHVoiceFace,"OpenKoikatsu.Speech.HVoiceFace",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKHVoiceFace::RunTest(const FString&){
    const FString Root=FPaths::ProjectSavedDir()/TEXT("Tests/HVoiceFace")/FGuid::NewGuid().ToString();
    IFileManager::Get().MakeDirectory(*(Root/TEXT("audio/c00/h")),true);
    const FString Json=TEXT("{\"patterns\":[{\"m\":2,\"anim\":\"WLoop\",\"info\":[{\"ids\":[-1],\"cond\":[],\"voices\":[75]}]}],\"clips\":[{\"p\":0,\"m\":2,\"id\":75,\"file\":\"moan\",\"faces\":[]}],")
        TEXT("\"voices\":[{\"t\":3,\"id\":7,\"info\":[{\"ids\":[-1],\"cond\":[14],\"voices\":[14],\"state\":0}]}],")
        TEXT("\"voiceClips\":[{\"p\":0,\"t\":3,\"id\":14,\"files\":[\"first\",\"unused\",\"used\",\"lewd\"],\"faces\":[20,21,22,23]}],")
        TEXT("\"voiceFaces\":[{\"p\":0,\"m\":3,\"id\":20,\"mouth\":5,\"open\":0.2,\"eye\":13,\"brow\":1,\"eyeOpen\":0.4,\"tears\":2,\"cheek\":1,\"highlight\":true,\"blink\":false}]}");
    if(!TestTrue(TEXT("Write index"),FFileHelper::SaveStringToFile(TEXT("fixture"),*(Root/TEXT("audio/c00/h/first.ogg")))&&FFileHelper::SaveStringToFile(Json,*(Root/TEXT("h_breath_index.json")))))return false;
    FKKHBreathContext Context;Context.bVirginFirst=true;Context.Experience=0;
    TArray<FKKHBreathCue> Cues;FString Error;
    if(!TestTrue(TEXT("First-time insert line found"),KKSpeech::CollectHVoice(Root,0,7,0,Context,Cues,Error)&&Cues.Num()==1&&Cues[0].Faces.Num()==1)){AddError(Error);return false;}
    const FKKHFace& F=Cues[0].Faces[0];
    TestEqual(TEXT("eye"),F.Eye,13);TestEqual(TEXT("tears"),F.Tears,2);TestFalse(TEXT("blink"),F.bBlink);TestEqual(TEXT("mouth"),Cues[0].Mouths[0],5);
    return true;
}
// The breath and voice tables' conditions the one-on-one scene knows and the gallery never did (HVoiceCtrl's
// IsBreathPtnConditions 2/3 hands, 8/9 kiss; IsPtnConditionsSonyu 2/11 hands, 5/6 kiss, 9/10 her day, 3/12 her anus
// past 100): each pair must pick exactly the row that matches, and the other pair's row stays out.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKHBreathConditions,"OpenKoikatsu.Speech.HBreathConditions",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKHBreathConditions::RunTest(const FString&){
    const FString Root=FPaths::ProjectSavedDir()/TEXT("Tests/HBreathConditions")/FGuid::NewGuid().ToString();
    IFileManager::Get().MakeDirectory(*(Root/TEXT("audio/c00/h")),true);
    // One breath row per condition, so the chosen file names which one answered; the voice table the same for the
    // intercourse conditions. Every clip has its own file, and the row with no condition is always allowed.
    const FString Json=TEXT("{\"patterns\":[{\"m\":2,\"anim\":\"WLoop\",\"info\":[")
        TEXT("{\"ids\":[-1],\"cond\":[2],\"voices\":[2]},{\"ids\":[-1],\"cond\":[3],\"voices\":[3]},")
        TEXT("{\"ids\":[-1],\"cond\":[8],\"voices\":[8]},{\"ids\":[-1],\"cond\":[9],\"voices\":[9]}]}],")
        TEXT("\"clips\":[{\"p\":0,\"m\":2,\"id\":2,\"file\":\"hand\",\"faces\":[]},{\"p\":0,\"m\":2,\"id\":3,\"file\":\"nohand\",\"faces\":[]},")
        TEXT("{\"p\":0,\"m\":2,\"id\":8,\"file\":\"kiss\",\"faces\":[]},{\"p\":0,\"m\":2,\"id\":9,\"file\":\"nokiss\",\"faces\":[]}],")
        TEXT("\"voices\":[{\"t\":3,\"id\":7,\"info\":[")
        TEXT("{\"ids\":[-1],\"cond\":[2],\"voices\":[2],\"state\":0},{\"ids\":[-1],\"cond\":[11],\"voices\":[11],\"state\":0},")
        TEXT("{\"ids\":[-1],\"cond\":[5],\"voices\":[5],\"state\":0},{\"ids\":[-1],\"cond\":[6],\"voices\":[6],\"state\":0},")
        TEXT("{\"ids\":[-1],\"cond\":[9],\"voices\":[9],\"state\":0},{\"ids\":[-1],\"cond\":[10],\"voices\":[10],\"state\":0},")
        TEXT("{\"ids\":[-1],\"cond\":[3],\"voices\":[3],\"state\":0},{\"ids\":[-1],\"cond\":[12],\"voices\":[12],\"state\":0}]}],")
        TEXT("\"voiceClips\":[{\"p\":0,\"t\":3,\"id\":2,\"files\":[\"v_hand\"],\"faces\":[]},{\"p\":0,\"t\":3,\"id\":11,\"files\":[\"v_nohand\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"t\":3,\"id\":5,\"files\":[\"v_kiss\"],\"faces\":[]},{\"p\":0,\"t\":3,\"id\":6,\"files\":[\"v_nokiss\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"t\":3,\"id\":9,\"files\":[\"v_danger\"],\"faces\":[]},{\"p\":0,\"t\":3,\"id\":10,\"files\":[\"v_safe\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"t\":3,\"id\":3,\"files\":[\"v_anal_learning\"],\"faces\":[]},{\"p\":0,\"t\":3,\"id\":12,\"files\":[\"v_anal_used\"],\"faces\":[]}]}");
    for(const TCHAR* Name:{TEXT("hand"),TEXT("nohand"),TEXT("kiss"),TEXT("nokiss"),
        TEXT("v_hand"),TEXT("v_nohand"),TEXT("v_kiss"),TEXT("v_nokiss"),TEXT("v_danger"),TEXT("v_safe"),TEXT("v_anal_learning"),TEXT("v_anal_used")})
        if(!TestTrue(TEXT("Write clip fixture"),FFileHelper::SaveStringToFile(TEXT("fixture"),*(Root/TEXT("audio/c00/h")/(FString(Name)+TEXT(".ogg"))))))return false;
    if(!TestTrue(TEXT("Write index"),FFileHelper::SaveStringToFile(Json,*(Root/TEXT("h_breath_index.json")))))return false;
    TArray<FKKHBreathCue> Cues;FString Error;
    auto Names=[&Cues](){TArray<FString> N;for(const FKKHBreathCue& C:Cues)N.Add(C.Name);N.Sort();return FString::Join(N,TEXT(","));};
    auto Breath=[&](const FKKHBreathContext& C){return KKSpeech::CollectHBreath(Root,0,2,TEXT("WLoop"),0,C,Cues,Error)?Names():FString(TEXT("-"));};
    auto Voice=[&](const FKKHBreathContext& C){return KKSpeech::CollectHVoice(Root,0,7,0,C,Cues,Error)?Names():FString(TEXT("-"));};
    {FKKHBreathContext C;                                      // his hands off her, no kiss
        TestEqual(TEXT("breath: hands off, no kiss"),Breath(C),TEXT("nohand,nokiss"));}
    {FKKHBreathContext C;C.bHand=true;C.bKiss=true;
        TestEqual(TEXT("breath: his hands on her and the kiss"),Breath(C),TEXT("hand,kiss"));}
    {FKKHBreathContext C;C.bHand=true;                         // touched but not kissed
        TestEqual(TEXT("breath: touched, not kissed"),Breath(C),TEXT("hand,nokiss"));}
    {FKKHBreathContext C;                                      // a safe day, her anus still learning
        TestEqual(TEXT("voice: hands off, no kiss, safe day, anus learning"),Voice(C),TEXT("v_anal_learning,v_nohand,v_nokiss,v_safe"));}
    {FKKHBreathContext C;C.bHand=true;C.bKiss=true;C.bDanger=true;C.AnalDev=100.f;
        TestEqual(TEXT("voice: his hands, the kiss, her fertile day, her anus used to him"),Voice(C),TEXT("v_anal_used,v_danger,v_hand,v_kiss"));}
    {FKKHBreathContext C;C.AnalDev=99.9f;                      // the original's split is at 100, not near it
        TestEqual(TEXT("voice: just under 100 is still learning"),Voice(C),TEXT("v_anal_learning,v_nohand,v_nokiss,v_safe"));}
    return true;
}
// Her short gasps (HVoiceCtrl's short breath): the area he touched picks the pattern, the pattern's conditions pick
// the row (the service pose's posture, this pose's voice kind, whether a line was the last thing out of her), and the
// row's own `state` picks her bank (the first one until she has had anything there).
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FKKHShortBreath,"OpenKoikatsu.Speech.HShortBreath",EAutomationTestFlags::EditorContext|EAutomationTestFlags::EngineFilter)
bool FKKHShortBreath::RunTest(const FString&){
    // The areas the panel knows, in its own order, into the original's patterns (HAibu {-1,0,1,2,3,4,5}, 6 the rest).
    TestEqual(TEXT("her lips have no gasp"),KKSpeech::HShortPatternForArea(0),-1);
    TestEqual(TEXT("her chest"),KKSpeech::HShortPatternForArea(1),0);
    TestEqual(TEXT("her crotch"),KKSpeech::HShortPatternForArea(2),2);
    TestEqual(TEXT("her anus"),KKSpeech::HShortPatternForArea(3),3);
    TestEqual(TEXT("her buttocks"),KKSpeech::HShortPatternForArea(4),4);
    TestEqual(TEXT("her nipples"),KKSpeech::HShortPatternForArea(5),1);
    TestEqual(TEXT("her head"),KKSpeech::HShortPatternForArea(6),6);
    TestEqual(TEXT("her foot"),KKSpeech::HShortPatternForArea(10),6);
    const FString Root=FPaths::ProjectSavedDir()/TEXT("Tests/HShortBreath")/FGuid::NewGuid().ToString();
    IFileManager::Get().MakeDirectory(*(Root/TEXT("audio/c00/h")),true);
    // Pattern 0: one row per condition pair, so the file names which one answered. Its banks are the four experience
    // banks of one voice; row "state" 2 asks for her chest, so bank 0 until she has had anything there.
    const FString Json=TEXT("{\"patterns\":[{\"m\":0,\"anim\":\"M_Idle\",\"info\":[{\"ids\":[-1],\"cond\":[],\"voices\":[9]}]}],")
        TEXT("\"clips\":[{\"p\":0,\"m\":0,\"id\":9,\"file\":\"breath\",\"faces\":[]}],")
        TEXT("\"shorts\":[{\"id\":0,\"info\":[")
        TEXT("{\"cond\":[0,5,3,7],\"voices\":[1],\"state\":2},")
        TEXT("{\"cond\":[1,3,7],\"voices\":[2],\"state\":2},")
        TEXT("{\"cond\":[2,3,7],\"voices\":[3],\"state\":2},")
        TEXT("{\"cond\":[4],\"voices\":[4],\"state\":2},")
        TEXT("{\"cond\":[6],\"voices\":[5],\"state\":2},")
        TEXT("{\"cond\":[8],\"voices\":[6],\"state\":2},")
        TEXT("{\"cond\":[9],\"voices\":[7],\"state\":2}]},")
        TEXT("{\"id\":6,\"info\":[{\"cond\":[],\"voices\":[8],\"state\":0}]}],")
        TEXT("\"shortClips\":[")
        TEXT("{\"p\":0,\"id\":1,\"files\":[\"plain_first\",\"plain_b1\",\"plain_b2\",\"plain_lewd\"],\"faces\":[30,31,32,33]},")
        TEXT("{\"p\":0,\"id\":2,\"files\":[\"taii1\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"id\":3,\"files\":[\"taii2\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"id\":4,\"files\":[\"weak\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"id\":5,\"files\":[\"kind_not_0\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"id\":6,\"files\":[\"oral\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"id\":7,\"files\":[\"after_line\"],\"faces\":[]},")
        TEXT("{\"p\":0,\"id\":8,\"files\":[\"reaction\"],\"faces\":[]}],")
        TEXT("\"shortFaces\":[{\"p\":0,\"m\":0,\"id\":30,\"mouth\":14,\"open\":0.5,\"eye\":3,\"brow\":4,\"eyeOpen\":1,\"tears\":0,\"cheek\":0.5,\"highlight\":true,\"blink\":false}]}");
    for(const TCHAR* Name:{TEXT("breath"),TEXT("plain_first"),TEXT("plain_b1"),TEXT("plain_b2"),TEXT("plain_lewd"),TEXT("taii1"),TEXT("taii2"),
        TEXT("weak"),TEXT("kind_not_0"),TEXT("oral"),TEXT("after_line"),TEXT("reaction")})
        if(!TestTrue(TEXT("Write clip fixture"),FFileHelper::SaveStringToFile(TEXT("fixture"),*(Root/TEXT("audio/c00/h")/(FString(Name)+TEXT(".ogg"))))))return false;
    if(!TestTrue(TEXT("Write index"),FFileHelper::SaveStringToFile(Json,*(Root/TEXT("h_breath_index.json")))))return false;
    TArray<FKKHBreathCue> Cues;FString Error;
    auto Gasp=[&](int32 Pattern,int32 Mode,const TCHAR* State,const FKKHBreathContext& C){
        if(!KKSpeech::CollectHShortBreath(Root,0,Pattern,Mode,State,C,Cues,Error))return FString(TEXT("-"));
        TArray<FString> N;for(const FKKHBreathCue& Cue:Cues)N.Add(Cue.Name);N.Sort();return FString::Join(N,TEXT(","));};
    // Caressed: not a service posture, her voice kind 0, no oral loop, no line just said.
    {FKKHBreathContext C;C.VoiceKind=0;
        TestEqual(TEXT("caress: only the plain row (the one that wants a line just said stays out)"),Gasp(0,0,TEXT("M_Idle"),C),TEXT("plain_first"));}
    // The service poses' postures (conditions 1 / 2) only in the loop states.
    {FKKHBreathContext C;C.VoiceKind=0;C.SysTaii=1;
        TestEqual(TEXT("service posture 1 in WLoop"),Gasp(0,1,TEXT("WLoop"),C),TEXT("taii1"));}
    {FKKHBreathContext C;C.VoiceKind=0;C.SysTaii=2;
        TestEqual(TEXT("service posture 2 in WLoop"),Gasp(0,1,TEXT("WLoop"),C),TEXT("taii2"));}
    {FKKHBreathContext C;C.VoiceKind=0;C.SysTaii=1;
        TestEqual(TEXT("out of the loops the postures say nothing"),Gasp(0,1,TEXT("Idle"),C),TEXT("plain_first"));}
    // A weak spot, her voice kind, her mouth round him, and a line just said.
    {FKKHBreathContext C;C.VoiceKind=0;C.bWeakTouch=true;
        TestEqual(TEXT("a weak spot"),Gasp(0,0,TEXT("M_Idle"),C),TEXT("weak"));}
    {FKKHBreathContext C;C.VoiceKind=1;
        TestEqual(TEXT("her voice kind 1 drops the plain row and takes the other"),Gasp(0,0,TEXT("M_Idle"),C),TEXT("kind_not_0"));}
    {FKKHBreathContext C;C.VoiceKind=2;
        TestEqual(TEXT("her mouth round him in his oral loop"),Gasp(0,2,TEXT("OLoop"),C),TEXT("kind_not_0,oral"));}
    {FKKHBreathContext C;C.VoiceKind=0;C.bAfterLine=true;
        TestEqual(TEXT("a line was the last thing out of her"),Gasp(0,0,TEXT("M_Idle"),C),TEXT("after_line,plain_first"));}
    // The row's bank: her chest untouched keeps the first bank whatever her experience; developed, it follows her.
    {FKKHBreathContext C;C.VoiceKind=0;C.Experience=2;
        TestEqual(TEXT("her chest untouched: the first bank"),Gasp(0,0,TEXT("M_Idle"),C),TEXT("plain_first"));
        C.ChestDev=30.f;TestEqual(TEXT("her chest developed: her own bank"),Gasp(0,0,TEXT("M_Idle"),C),TEXT("plain_b2"));
        C.Experience=3;TestEqual(TEXT("淫乱 always the last bank"),Gasp(0,0,TEXT("M_Idle"),C),TEXT("plain_lewd"));}
    // The hit reaction's own pattern, and the face it brings.
    {FKKHBreathContext C;C.VoiceKind=0;
        TestEqual(TEXT("the rest of her body"),Gasp(6,0,TEXT("Idle"),C),TEXT("reaction"));
        TestEqual(TEXT("an area with no pattern"),Gasp(-1,0,TEXT("Idle"),C),TEXT("-"));
        Gasp(0,0,TEXT("M_Idle"),C);
        const FKKHBreathCue* Plain=Cues.FindByPredicate([](const FKKHBreathCue& Cue){return Cue.Name==TEXT("plain_first");});
        if(TestTrue(TEXT("the plain gasp is there"),Plain!=nullptr&&Plain->Faces.Num()==1)){
            TestEqual(TEXT("its face's eyes"),Plain->Faces[0].Eye,3);TestEqual(TEXT("its mouth"),Plain->Mouths[0],14);}}
    return true;
}
#endif
