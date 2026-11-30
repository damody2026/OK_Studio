// Wires the OK mod host (Plugins/OKModding) into the game: which mode a game world runs, the /mod control route, and the
// dispatcher ok-extract uses inside this process (Docs/OK_MOD_FRAMEWORK_PLAN.md §8, item 6 of §15.4).
//
// The mode is read off each game world as it starts playing: OK Studio and the 1-on-1 scene by their game modes, the card
// reader by the plain OpenKoikatsuGameMode, the street by its scene actor. The 1-on-1 entered from the street runs in
// the street's world; its code calls FOKModHost::Get().EnterMode(TEXT("pair")) / ExitMode itself (OKModHost.h).
#include "OKModHost.h"
#include "OKControl.h"
#include "OKInteractionPairGameMode.h"
#include "OKStreetSocialScene.h"
#include "OKStudioGameMode.h"
#include "OpenKoikatsuGameMode.h"
#include "KKModMaterials.h"
#include "ok_extract.h"
#include "KKRustExtract.h"
#include "Containers/Ticker.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "HttpServerResponse.h"
#include "Misc/App.h"
#include "Misc/CoreDelegates.h"

namespace
{
FString GWorldMode;
TWeakObjectPtr<UWorld> GModeWorld;

// ok-extract's enabled-mod list (okmods::set_enabled, the open-cache key) for this module's copy and KKUnityBundle's,
// which runs the opens; set after every mode change, because each mode loads its own mods. Only mods that can change an
// open count (a hook extract.* other than the conversion-only extract.kkex / extract.kkex_keys, or material.post_texture; okmods::changes_opens):
// a street or reader mod would make every cached open miss for nothing.
void SyncExtract()
{
	FString Lines;
	if (const TSharedPtr<FJsonObject> L = FOKModHost::Get().List())
	{
		const TArray<TSharedPtr<FJsonValue>>* Mods = nullptr;
		if (L->TryGetArrayField(TEXT("mods"), Mods))
			for (const TSharedPtr<FJsonValue>& M : *Mods)
				if (const TSharedPtr<FJsonObject> O = M->AsObject(); O.IsValid() && O->GetStringField(TEXT("state")) == TEXT("enabled"))
				{
					TArray<FString> Subs;O->TryGetStringArrayField(TEXT("subscriptions"), Subs);
					// The same rule as okmods::changes_opens: material.post_texture draws into the textures an open makes
					// (skin-decal), so a cached open from before the mod lacks them.
					if (Subs.ContainsByPredicate([](const FString& S) { return (S.StartsWith(TEXT("extract.")) && S != TEXT("extract.kkex") && S != TEXT("extract.kkex_keys")) || S == TEXT("material.post_texture"); }))
						Lines += O->GetStringField(TEXT("id")) + TEXT("@") + O->GetStringField(TEXT("version")) + TEXT("\n");
				}
	}
	const FTCHARToUTF8 Utf8(*Lines);
	ok_set_enabled_mods(Utf8.Get());
	FOkSession::SetModDispatch(&FOKModHost::RustDispatch, &FOKModHost::RustFree);
	FOkSession::SetEnabledMods(Utf8.Get());
}

void Enter(UWorld* World, const FString& Mode)
{
	GWorldMode = Mode;
	GModeWorld = World;
	FOKModHost::Get().EnterMode(Mode);
	SyncExtract();
}

void BeganPlay(TWeakObjectPtr<UWorld> Weak)
{
	UWorld* World = Weak.Get();
	if (!World || !World->IsGameWorld()) return;
	AGameModeBase* GameMode = World->GetAuthGameMode();
	if (!GameMode) return;
	if (GameMode->IsA<AOKStudioGameMode>()) { Enter(World, TEXT("studio")); return; }
	if (GameMode->IsA<AOKInteractionPairGameMode>()) { Enter(World, TEXT("pair")); return; }
	if (GameMode->GetClass() == AOpenKoikatsuGameMode::StaticClass()) { Enter(World, TEXT("reader")); return; }
	// The street's scene is placed in its map or spawned while the city starts (OKCrowdScene.cpp): look for it a few
	// frames. The crowd room has none and runs no mode.
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Weak, Frames = 0](float) mutable
	{
		UWorld* W = Weak.Get();
		if (!W) return false;
		if (TActorIterator<AOKStreetSocialScene>(W)) { Enter(W, TEXT("street")); return false; }
		return ++Frames < 120;
	}));
}

// Named for this file: OKGameControl.cpp has its own `WorldReady` in its own anonymous namespace, and a unity build
// puts both in one translation unit, where the two names collide (整合 2026-11-30).
void ModModesWorldReady(UWorld* World, const UWorld::InitializationValues)
{
	if (!World || !World->IsGameWorld()) return;
	World->OnWorldBeginPlay.AddLambda([Weak = TWeakObjectPtr<UWorld>(World)] { BeganPlay(Weak); });
}

void WorldGone(UWorld* World, bool, bool)
{
	if (World && GModeWorld.Get() == World && !GWorldMode.IsEmpty())
	{
		FOKModHost::Get().ExitMode(GWorldMode);
		GWorldMode.Empty();
		GModeWorld = nullptr;
		SyncExtract();
	}
}
}

void OKModStart()
{
	if (!FApp::IsGame() || IsRunningCommandlet()) return;
	FOKModHost::Get().Startup();
	if (FOKModHost::Get().IsTurnedOff()) return;
	// KKUnityBundle's ok-extract (the one that opens cards), not this module's own copy of the static library.
	KKModMaterials::SetExtractDispatch(&FOKModHost::RustDispatch, &FOKModHost::RustFree);
	// ok-mod-pack install refuses to change a Mods folder a running game uses (Saved/OKControl/<pid>.json).
	OKControl::Publish(TEXT("mods_dir"), FOKModHost::ModsDir());
	FWorldDelegates::OnPostWorldInitialization.AddStatic(&ModModesWorldReady);
	// A mode entered or left by other code (the street hands over to the 1-on-1 scene with EnterMode("pair") in its own
	// world, E's OKInteraction): the enabled list is sent again whenever the host's mode changes, whoever changed it.
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Last = FString()](float) mutable
	{
		const FString& Now = FOKModHost::Get().CurrentMode();
		if (Now != Last) { Last = Now; if (FOKModHost::Get().IsOpen()) SyncExtract(); }
		return true;
	}), 0.5f);
	FWorldDelegates::OnWorldCleanup.AddStatic(&WorldGone);
	FCoreDelegates::OnEnginePreExit.AddLambda([]
	{
		KKModMaterials::SetExtractDispatch(nullptr, nullptr);
		ok_set_mod_dispatch(nullptr, nullptr);
		FOkSession::SetModDispatch(nullptr, nullptr);
		FOKModHost::Get().Close();
	});
}

// POST /mod on the UI channel: the body is one mod host request ({"op":"list"}, {"op":"command",...}; ok_mod_host.h),
// the answer is the host's. ok-game-mcp's mod_call.
void OKModControlRoutes()
{
	OKControl::Bind(TEXT("ui"), TEXT("/mod"), EHttpServerRequestVerbs::VERB_POST, [](const FHttpServerRequest& Req, const FHttpResultCallback& Done)
	{
		const FUTF8ToTCHAR Utf8(reinterpret_cast<const ANSICHAR*>(Req.Body.GetData()), Req.Body.Num());
		const FString Request(Utf8.Length(), Utf8.Get());
		FString Answer, Error;
		if (!FOKModHost::Get().Dispatch(Request.IsEmpty() ? FString(TEXT("{\"op\":\"list\"}")) : Request, Answer, Error))
		{
			FString Escaped = Error.ReplaceCharWithEscapedChar();
			Answer = FString::Printf(TEXT("{\"ok\":false,\"error\":\"%s\"}"), *Escaped);
		}
		Done(FHttpServerResponse::Create(Answer, TEXT("application/json; charset=utf-8")));
	});
}
