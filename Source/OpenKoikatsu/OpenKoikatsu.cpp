#include "OpenKoikatsu.h"
#include "OKGameControl.h"
#include "Modules/ModuleManager.h"
#include "NiagaraModule.h"
#include "HAL/IConsoleManager.h"
#include "Misc/CoreDelegates.h"
#include "WorldPartition/WorldPartitionSubsystem.h"
#include "KKRuntimeMaterial.h"
#include "Engine/Engine.h"
#include "Engine/World.h"
#include "GameFramework/GameUserSettings.h"
#include "Misc/ConfigCacheIni.h"
#include "UObject/UnrealType.h"

void OKHSceneInstallPrecacheAhead(); // OKHScene.h
void OKStartMemoryDiagnostics(); // OKMemoryDiagnostics.cpp
void OKStartNavCollisionTrim(); // OKLowMemoryNavCollision.cpp
void OKModStart(); // OKModModes.cpp

// Every packaged start emptied GameUserSettings.ini -- the language, the lighting, the editor panel, the drawers, the
// game folder, OK Studio's windows, everything the game keeps there (2026-12-18, rehearsal package: a probe section
// planted in it was gone on the next start). The engine's GameEngine::Init runs ApplyNonResolutionSettings ->
// ValidateSettings, which deletes the whole branch when the file's [/Script/Engine.GameUserSettings] Version is not
// the engine's; it then puts the right version in memory, but only SaveSettings() writes it, and nothing here ever
// calls that, so the next start found no version again and wiped again. Written here once the engine has validated:
// the version key alone -- not SaveSettings(), which would also pin the window size and scalability levels the
// launcher's command line happened to give this start. The editor validates already (its settings live elsewhere).
static void OKKeepGameUserSettings()
{
    if (!GEngine || !GConfig) return;
    UGameUserSettings* Settings = GEngine->GetGameUserSettings();
    if (!Settings) return;
    const FUInt32Property* Prop = FindFProperty<FUInt32Property>(UGameUserSettings::StaticClass(), TEXT("Version"));
    if (!Prop) return;
    const uint32 Want = Prop->GetPropertyValue_InContainer(Settings);  // the engine's version, after ValidateSettings
    const FString Section = Settings->GetClass()->GetPathName();         // where LoadConfig reads it
    int32 OnDisk = -1;
    GConfig->GetInt(*Section, TEXT("Version"), OnDisk, GGameUserSettingsIni);
    if (OnDisk == static_cast<int32>(Want)) return;
    GConfig->SetInt(*Section, TEXT("Version"), static_cast<int32>(Want), GGameUserSettingsIni);
    GConfig->Flush(false, GGameUserSettingsIni);
    UE_LOG(LogTemp, Display, TEXT("OK GameUserSettings: wrote Version=%u to %s (was %d), so the next start keeps the settings in it"), Want, *GGameUserSettingsIni, OnDisk);
}

class FOpenKoikatsuModule final : public FDefaultGameModuleImpl {
public:
    virtual void StartupModule() override {
        FDefaultGameModuleImpl::StartupModule();
        // Gameplay-owned effects need Niagara's template and world lifecycle
        // registrations before any World is created, including minimal runtime stages.
        FModuleManager::LoadModuleChecked<INiagaraModule>(TEXT("Niagara"));
        OKGameControl::Start();
        OKModStart(); // OK mod host (Plugins/OKModding): opens when the first game mode starts; -NoMods keeps it off
        // OKMachine / OKMem lines in game.log (machine, memory and VRAM every 30 s, out-of-memory), so a tester's crash
        // can be read from the log.
        OKStartMemoryDiagnostics();
        // Low-memory PC: the navigation collision streamed-in meshes carry is freed (no navigation mesh is ever built).
        OKStartNavCollisionTrim();
        // Every mode (street, card reader, studio): shaders never compile in a frame that waits for them. A draw whose PSO
        // is still compiling (precached late, a cold driver cache) is left out of that frame instead of the frame waiting,
        // 100-200 ms each at the one-on-one's start (user 2026-11-12: a one-off event must not hold up frame generation).
        // Command line and console still override. And the H scene's _Bias twins precached as a high model loads.
        FCoreDelegates::GetOnPostEngineInit().AddLambda([]() {
            OKKeepGameUserSettings();
            if (auto* V = IConsoleManager::Get().FindConsoleVariable(TEXT("r.SkipDrawOnPSOPrecaching"))) V->Set(1, ECVF_SetByProjectSetting);
            OKHSceneInstallPrecacheAhead();
        });
        // Streamed map (UniversityCityWP): -StreetCityLoadingRange=N (cm), or 96 m on a low-memory PC (OKRuntimeLowMemory),
        // in place of the map's 256 m. 96 m, not 128 m: walking to the department store the dense shop street held commit
        // at 12.4 GB with 128 m and 10.9 GB with 96 m, no hole or pop-in near by (2026-11-15). Set as each partitioned game
        // world starts: the engine forgets the override whenever a world goes (a save loaded reopens the map), so a console
        // command at launch only held until then (Docs/STREET_CITY_STREAMING_LOWSPEC_20261114.md).
        UWorldPartitionSubsystem::OnWorldPartitionSubsystemInitialized.AddLambda([](UWorldPartitionSubsystem*, UWorld* World) {
            if (!World || !World->IsGameWorld() || !GEngine) return;
            int32 Range = OKRuntimeLowMemory() ? 9600 : 0;
            FParse::Value(FCommandLine::Get(), TEXT("StreetCityLoadingRange="), Range);
            if (Range <= 0) return;
            GEngine->Exec(World, *FString::Printf(TEXT("wp.Runtime.OverrideRuntimeSpatialHashLoadingRange -grid=0 -range=%d"), Range));
            UE_LOG(LogTemp, Display, TEXT("Streamed map loading range %d cm"), Range);
        });
    }
};
// Primary module of this project (OK_Demo had its own primary module and used IMPLEMENT_GAME_MODULE here).
IMPLEMENT_PRIMARY_GAME_MODULE(FOpenKoikatsuModule, OpenKoikatsu, "OpenKoikatsu");
