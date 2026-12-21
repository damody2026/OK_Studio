#include "OKCharacterController.h"
#include "OKReaderText.h"
#include "KKPreviewActor.h"
#include "OKComboBox.h"
#include "OKHGShading.h"
#include "OKReaderUi.h"
#include "Blueprint/WidgetTree.h"
#include "Components/VerticalBox.h"
#include "Components/ComboBoxString.h"
#include "Components/CheckBox.h"
#include "Components/Slider.h"
#include "Components/EditableTextBox.h"
#include "Components/TextBlock.h"
#include "HAL/IConsoleManager.h"
#include "Containers/Ticker.h"

TSharedRef<SWidget> UOKCharacterController::RebuildWidget(){
    if(!WidgetTree->RootWidget)InitializeInteractionControls();
    return Super::RebuildWidget();
}
void UOKCharacterController::InitializeInteractionControls(bool Bind){
    if(!WidgetTree)WidgetTree=NewObject<UWidgetTree>(this);
    auto* Root=WidgetTree->ConstructWidget<UVerticalBox>();if(!WidgetTree->RootWidget)WidgetTree->RootWidget=Root;
    auto Combo=[&](){auto* W=WidgetTree->ConstructWidget<UOKComboBoxString>();Root->AddChild(W);return W;};
    auto Text=[&](){auto* W=WidgetTree->ConstructWidget<UTextBlock>();Root->AddChild(W);return W;};
    EyeLookCameraCheck=WidgetTree->ConstructWidget<UCheckBox>();Root->AddChild(EyeLookCameraCheck);
    MouthPatternCombo=Combo();MouthOpenSlider=WidgetTree->ConstructWidget<USlider>();Root->AddChild(MouthOpenSlider);
    for(int32 I=0;I<54;++I)MouthPatternCombo->AddOption(MouthPatternLabel(I));
    MouthPatternCombo->SetSelectedIndex(SelectedMouthPattern);MouthOpenSlider->SetValue(SelectedMouthOpen);
    GameSourceCombo=Combo();GameClipCombo=Combo();GameSceneCombo=Combo();StudioCategoryCombo=Combo();StudioMotionCombo=Combo();AnimationStatus=Text();
    PartnerMaleCombo=Combo();PairCategoryCombo=Combo();PairCombo=Combo();PairStateCombo=Combo();PairSpeedSlider=WidgetTree->ConstructWidget<USlider>();Root->AddChild(PairSpeedSlider);PairSpeedSlider->SetValue(.25f);PairStatus=Text();PairPreparationStatus=Text();
    PhysicsBackendCombo=Combo();FillPhysicsBackendCombo();
    PhysicsSoftnessSlider=WidgetTree->ConstructWidget<USlider>();Root->AddChild(PhysicsSoftnessSlider);
    PhysicsTailSlider=WidgetTree->ConstructWidget<USlider>();Root->AddChild(PhysicsTailSlider);if(IConsoleVariable* Tail=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.TailBounce"))){PhysicsTailSlider->SetMinValue(0.f);PhysicsTailSlider->SetMaxValue(2.f);PhysicsTailSlider->SetStepSize(.1f);PhysicsTailSlider->SetValue(Tail->GetFloat());}PhysicsTailSlider->OnValueChanged.AddDynamic(this,&UOKCharacterController::OnPhysicsTail);
    PhysicsWeightSlider=WidgetTree->ConstructWidget<USlider>();Root->AddChild(PhysicsWeightSlider);if(IConsoleVariable* W=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Weight"))){PhysicsWeightSlider->SetMinValue(1.f);PhysicsWeightSlider->SetMaxValue(10.f);PhysicsWeightSlider->SetStepSize(1.f);PhysicsWeightSlider->SetValue(W->GetFloat());}
    if(IConsoleVariable* Soft=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Hardness"))){PhysicsSoftnessSlider->SetMinValue(1.f);PhysicsSoftnessSlider->SetMaxValue(10.f);PhysicsSoftnessSlider->SetStepSize(1.f);PhysicsSoftnessSlider->SetValue(Soft->GetFloat());}
    SpeechRootInput=WidgetTree->ConstructWidget<UEditableTextBox>();Root->AddChild(SpeechRootInput);SpeechRootInput->SetText(FText::FromString(DefaultVoiceRoot()));
    SpeechVoiceCombo=Combo();SpeechCombo=Combo();SpeechStatus=Text();
    FillVoiceCombo(SpeechVoiceCombo,TEXT("reader.speech.follow_character"));SpeechVoiceCombo->SetSelectedIndex(0);
    RefreshPartnerMales();
    if(Bind)BindInteractionControls();
}

void UOKCharacterController::BindInteractionControls(){
    EyeLookCameraCheck->OnCheckStateChanged.AddDynamic(this,&UOKCharacterController::OnEyeLookCamera);
    MouthPatternCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnMouthPatternSelected);
    MouthOpenSlider->OnValueChanged.AddDynamic(this,&UOKCharacterController::OnMouthChanged);
    PairCategoryCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPairCategorySelected);
    PairCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPairSelected);
    PairStateCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPairStateSelected);
    PairSpeedSlider->OnValueChanged.AddDynamic(this,&UOKCharacterController::OnPairSpeed);
    PartnerMaleCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPartnerMaleSelected);
    GameSourceCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnGameSourceSelected);
    GameClipCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnGameClipSelected);
    SpeechVoiceCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnSpeechVoiceSelected);
    PhysicsBackendCombo->OnSelectionChanged.AddDynamic(this,&UOKCharacterController::OnPhysicsBackendSelected);
    PhysicsSoftnessSlider->OnValueChanged.AddDynamic(this,&UOKCharacterController::OnPhysicsSoftness);
    PhysicsWeightSlider->OnValueChanged.AddDynamic(this,&UOKCharacterController::OnPhysicsWeight);

}

namespace
{
    // Menu option -> OKPhysXSecondary.Backend (-1 = per component, -2 = the built-in Verlet: OKPhysXSecondary.Enabled 0).
    // Backend 3 (Bullet) is not shipped; its number stays reserved, so the menu skips it.
    // The row keeps the id, not the word: this array lives for the whole run, so a pointer into an
    // FString that OKReaderT returned would dangle (2026-11-28: the menu drew whatever was at that
    // address). FillPhysicsBackendCombo() resolves the id, and runs again on a language change.
    struct FOKPhysicsBackendOption{const TCHAR* LabelId;int32 Backend;};
    // Jolt and MuJoCo are comparison backends, not in Shipping builds (OKPhysXSecondary.Build.cs).
    const FOKPhysicsBackendOption PhysicsBackendOptions[]={{TEXT("reader.phys.per_component"),-1},{TEXT("reader.phys.verlet"),-2},{TEXT("reader.phys.dynamicbone"),6},{TEXT("reader.phys.physx"),0},{TEXT("reader.phys.kawaii"),1},{TEXT("reader.phys.chaos"),2}
#if !UE_BUILD_SHIPPING
        ,{TEXT("reader.phys.jolt"),4},{TEXT("reader.phys.mujoco"),5}
#endif
    };
}
void UOKCharacterController::ApplyStartupPhysicsBackend(){
    // The card reader starts on 原始 Verlet (使用者 2026-11-18): the host solver is off and every chain -- hair,
    // clothes, accessories, bust and hips alike -- is stepped by ok-extract's own DynamicBone update (px.rs
    // Solver::Verlet / FLAG_BUILTIN). The launcher says so with -OKPhysics=<mode>; -ExecCmds would run after this
    // widget is built, so the menu would have shown the wrong entry while Verlet was already running.
    FString Mode;
    if(!FParse::Value(FCommandLine::Get(),TEXT("OKPhysics="),Mode))return;
    Mode.TrimStartAndEndInline();
    // verlet: Enabled 0 (the menu's 原始 Verlet). The rest leave the host on and pick its Backend.
    int32 Backend=-1;
    if(Mode.Equals(TEXT("verlet"),ESearchCase::IgnoreCase))Backend=-2;
    else if(Mode.Equals(TEXT("component"),ESearchCase::IgnoreCase))Backend=-1;
    else if(Mode.Equals(TEXT("dynbone"),ESearchCase::IgnoreCase))Backend=6;
    else if(Mode.Equals(TEXT("physx"),ESearchCase::IgnoreCase))Backend=0;
    else if(Mode.Equals(TEXT("kawaii"),ESearchCase::IgnoreCase))Backend=1;
    else if(Mode.Equals(TEXT("chaos"),ESearchCase::IgnoreCase))Backend=2;
    else{UE_LOG(LogTemp,Warning,TEXT("-OKPhysics=%s is not a solver name; leaving the physics settings alone"),*Mode);return;}
    IConsoleVariable* Enabled=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Enabled"));
    IConsoleVariable* BackendVar=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Backend"));
    if(!Enabled||!BackendVar)return;
    if(Backend>=-1)BackendVar->Set(Backend,ECVF_SetByConsole);
    Enabled->Set(Backend>=-1?1:0,ECVF_SetByConsole);
    UE_LOG(LogTemp,Display,TEXT("Card reader physics: %s (OKPhysXSecondary.Enabled %d, Backend %d)"),*Mode,Backend>=-1?1:0,BackendVar->GetInt());
}
void UOKCharacterController::FillPhysicsBackendCombo(){
    if(!PhysicsBackendCombo)return;
    PhysicsBackendCombo->ClearOptions();
    for(const FOKPhysicsBackendOption& Option:PhysicsBackendOptions)PhysicsBackendCombo->AddOption(OKReaderT(Option.LabelId));
    IConsoleVariable* Enabled=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Enabled"));
    IConsoleVariable* Backend=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Backend"));
    const int32 Current=(!Enabled||!Enabled->GetBool())?-2:(Backend?Backend->GetInt():-1);
    int32 Index=3;// an unknown or reserved number runs as PhysX (OKPhysXSecondary falls back to 0)
    for(int32 I=0;I<UE_ARRAY_COUNT(PhysicsBackendOptions);++I)if(PhysicsBackendOptions[I].Backend==Current)Index=I;
    PhysicsBackendCombo->SetSelectedIndex(Index);
    PhysicsBackendCombo->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.phys.backend_tip"))));
}
void UOKCharacterController::ApplyUiSetProfile(){
    const FString UiName=OKReaderUi::Active().Name;
    const bool bMaker=UiName==TEXT("kk")||UiName==TEXT("kks");
    if(bMaker==UiSetSavedProfile.IsSet())return;
    IConsoleVariable* Px=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothPx"));
    IConsoleVariable* Solver=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothSolver"));
    IConsoleVariable* Enabled=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Enabled"));
    IConsoleVariable* Backend=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Backend"));
    if(!Px||!Solver||!Enabled||!Backend)return;
    const int32 OldPx=Px->GetInt(),OldSolver=Solver->GetInt(),OldStyle=OKRenderStyle();
    if(bMaker)
    {
        FOKUiSetSavedProfile Saved;
        Saved.ClothPx=OldPx;Saved.ClothSolver=OldSolver;Saved.bPhysicsEnabled=Enabled->GetBool();
        Saved.PhysicsBackend=Backend->GetInt();Saved.RenderStyle=OldStyle;
        UiSetSavedProfile=Saved;
        // The original maker: every chain on its DynamicBone (原始 Verlet is ok-extract's port of it, the host
        // solver off), no host cloth, the 原作 render style.
        Px->Set(0,ECVF_SetByConsole);
        Enabled->Set(0,ECVF_SetByConsole);
        // -OKRenderStyle= on the command line is a run that asked for one style on purpose: it stays.
        if(!bLightingStyleFromCommandLine){OKSetRenderStyle(0);bLightingStyleFromUiSet=true;}
    }
    else
    {
        const FOKUiSetSavedProfile Saved=UiSetSavedProfile.GetValue();
        UiSetSavedProfile.Reset();
        Px->Set(Saved.ClothPx,ECVF_SetByConsole);
        Solver->Set(Saved.ClothSolver,ECVF_SetByConsole);
        Backend->Set(Saved.PhysicsBackend,ECVF_SetByConsole);
        Enabled->Set(Saved.bPhysicsEnabled?1:0,ECVF_SetByConsole);
        OKSetRenderStyle(Saved.RenderStyle);
        bLightingStyleFromUiSet=false;
    }
    // What the menus show follows what runs now (Direct: their handlers stay quiet).
    if(PhysicsCombo)PhysicsCombo->SetSelectedIndex(Px->GetInt()==0?0:(Solver->GetInt()==1?2:1));
    FillPhysicsBackendCombo();
    if(LightingStyleCombo)LightingStyleCombo->SetSelectedIndex(OKRenderStyle()==1?1:0);
    if(IsValid(PreviewActor))PreviewActor->UseGalleryPhysics();
    if(IsValid(PartnerActor))PartnerActor->UseGalleryPhysics();
    UE_LOG(LogTemp,Display,TEXT("OK reader UI set %s: %s the original maker profile (cloth %d->%d solver %d, physics enabled %d backend %d, style %d->%d)"),
        *UiName,bMaker?TEXT("enters"):TEXT("leaves"),OldPx,Px->GetInt(),Solver->GetInt(),Enabled->GetInt(),Backend->GetInt(),OldStyle,OKRenderStyle());
    // Host cloth is cut to its solver's mesh size as she loads, and the render style picks her cooked parents when her
    // materials are built: either change on a shown character builds her again. Cloth turned off needs no reload
    // (OKClothPxMode hands the new mode to the session the next frame), so only turning it on, or a style change, does.
    const bool bClothOn=Px->GetInt()!=0&&(OldPx==0||OldSolver!=Solver->GetInt());
    if(!(bClothOn||OldStyle!=OKRenderStyle())||!IsValid(PreviewActor))return;
    // The set that just came up starts its own work (its appearance catalogue), and a load asked for meanwhile is
    // dropped without a word (StartLoad3D returns while bAppearanceBusy): wait until she can be built, then build her.
    // Up to 60 s; a card opened by hand in between is built with the new settings anyway.
    const double Until=FPlatformTime::Seconds()+60.;
    FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateWeakLambda(this,[this,Until](float)
    {
        if(!IsValid(PreviewActor)||FPlatformTime::Seconds()>Until)return false;
        if(bLoadInFlight||bAppearanceBusy||bPropertyBusy)return true;
        UE_LOG(LogTemp,Display,TEXT("OK reader UI set profile: rebuilding the shown character"));
        OnLoad3D();
        return false;
    }),.2f);
}
void UOKCharacterController::OnPhysicsTail(float Value){
    if(!FMath::IsFinite(Value))return;
    if(IConsoleVariable* Tail=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.TailBounce")))Tail->Set(FMath::Clamp(FMath::RoundToFloat(Value*10.f)/10.f,0.f,2.f),ECVF_SetByConsole);
}
void UOKCharacterController::OnPhysicsWeight(float Value){
    if(!FMath::IsFinite(Value))return;
    if(IConsoleVariable* W=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Weight")))W->Set(FMath::Clamp(FMath::RoundToFloat(Value),1.f,10.f),ECVF_SetByConsole);
}
void UOKCharacterController::OnPhysicsSoftness(float Value){
    if(!FMath::IsFinite(Value))return;
    if(IConsoleVariable* Hard=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Hardness")))Hard->Set(FMath::Clamp(FMath::RoundToFloat(Value),1.f,10.f),ECVF_SetByConsole);
}
void UOKCharacterController::OnPhysicsBackendSelected(FString Item,ESelectInfo::Type Type){
    if(Type==ESelectInfo::Direct||!PhysicsBackendCombo)return;
    const int32 Index=PhysicsBackendCombo->FindOptionIndex(Item);
    if(Index<0||Index>=UE_ARRAY_COUNT(PhysicsBackendOptions))return;
    IConsoleVariable* Enabled=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Enabled"));
    IConsoleVariable* Backend=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Backend"));
    if(!Enabled||!Backend)return;
    // SetByConsole: same priority as -ExecCmds / the console, so the menu always wins over earlier settings.
    const int32 Chosen=PhysicsBackendOptions[Index].Backend;
    if(Chosen>=-1)Backend->Set(Chosen,ECVF_SetByConsole);
    Enabled->Set(Chosen>=-1?1:0,ECVF_SetByConsole);
    // The CVars only reach a character whose session allows the host solver. Arm the ones this menu is showing.
    if(IsValid(PreviewActor))PreviewActor->UseGalleryPhysics();
    if(IsValid(PartnerActor))PartnerActor->UseGalleryPhysics();
    UE_LOG(LogTemp,Display,TEXT("Gallery physics backend %d (%s)"),Chosen,*Item);
}
