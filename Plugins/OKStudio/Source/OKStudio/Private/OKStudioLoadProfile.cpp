// Measures what opening a scene costs, from the file to a scene that is completely built and can be worked on:
// OKStudio.ProfileSceneLoad [repeats] [exit]. The scenes come from the file named by OK_SCENE_PROFILE_LIST (one path a
// line, # comments), each loaded `repeats` times in a row (the first is this process's cold open of it, the rest hot),
// and the rows go to Saved/Reports/scene-load/<OK_SCENE_PROFILE_TAG or the time>.json.
//
// Stages (milliseconds): load_call (FOKSceneCard::Open plus releasing the last scene, one blocking call), build (the
// frames after it until nothing is pending: characters, items, the map), and ready = the two together. The scene
// actor's own LoadStats say where the build time went (character open on the worker, Build() by kind, the map).
#include "OKStudioGame.h"

#include "OKSceneActor.h"
#include "KKPreviewLoadProfile.h"
#include "OKSceneDocument.h"
#include "KKPreviewActor.h"
#include "Components/SkinnedMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Containers/Ticker.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/World.h"
#include "HAL/FileManager.h"
#include "HAL/PlatformTime.h"
#include "Misc/CommandLine.h"
#include "Misc/DateTime.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Serialization/JsonSerializer.h"
#include "UnrealClient.h"
#include "ShaderCompiler.h"
#include "RHIStats.h"
#include "DynamicRHI.h"
#include "SOKStudioLoadOverlay.h"

namespace
{
	struct FSceneLoadProfile
	{
		TArray<FString> Scenes;
		int32 Repeats = 3;
		bool bExit = false;
		FString Out;

		int32 Scene = 0, Pass = 0;
		bool bLoading = false;
		double Start = 0., LoadCallMs = 0.;
		/** Window paints the loading box forced during the load call (SOKStudioLoadOverlay steps). */
		int32 StagePaints = 0;
		int32 Frames = 0, ShotWait = 0, ShotExtra = 0;
		/** OK_SCENE_PROFILE_SHOT_LOADING: the build frame to photograph the screen on (0: none). */
		int32 LoadingShotFrame = 0;
		FString ShotPath;
		/** The row of the scene that is settling, the clock since it was ready, and how long the shader compiler has
		 *  been idle. ready_ms stops when no object is waiting to be built, which is not when the user can look at the
		 *  scene: not drawing the world while it builds (ok.Studio.LoadSkipDraw) can push the first frame's shader and
		 *  material work past that line, and a metric that stops earlier would call that an improvement. */
		TSharedPtr<FJsonObject> SettleRow;
		double SettleStart = 0.;
		int32 SettleIdle = 0, SettleFrames = 0;
		double PeakUsedGb = 0., PeakCommitGb = 0., PeakVramGb = 0., VramBudgetGb = 0.;
		bool bVramOverBudget = false;
		TArray<TSharedPtr<FJsonValue>> Rows;

		/** OK_SCENE_PROFILE_DUMP=1: what the built scene is, so two runs can be compared object by object. Opening a
		 *  card is not bit-for-bit repeatable (Docs/ERROR_LOG.md I-014), so this is the object list, the world
		 *  transforms, the parts and components of each preview, and the errors: what an optimisation must not change. */
		static void Dump(const UOKStudioGame& Game, const FString& Path)
		{
			const AOKSceneActor* Actor = Game.SceneActor;
			if (!Actor || !Game.Document) return;
			TArray<TSharedPtr<FJsonValue>> Objects;
			for (const FOKSceneObject& O : Game.Document->Objects)
			{
				const FTransform World = Game.Document->WorldTransform(O.Id) * Actor->GetActorTransform();
				auto J = MakeShared<FJsonObject>();
				J->SetNumberField(TEXT("id"), O.Id);
				J->SetNumberField(TEXT("kind"), int32(O.Kind));
				J->SetStringField(TEXT("name"), O.Name);
				J->SetStringField(TEXT("world"), World.ToString());
				if (const FString* Error = Actor->Errors.Find(O.Id)) J->SetStringField(TEXT("error"), *Error);
				if (const AKKPreviewActor* Preview = Actor->PreviewOf(O.Id))
				{
					J->SetNumberField(TEXT("parts"), Preview->Session.PartCount());
					int32 Skinned = 0, Static = 0, Hidden = 0;
					TInlineComponentArray<UPrimitiveComponent*> Primitives(Preview);
					for (const UPrimitiveComponent* C : Primitives)
					{
						if (!C->IsVisible()) { ++Hidden; continue; }
						if (C->IsA<USkinnedMeshComponent>()) ++Skinned; else if (C->IsA<UStaticMeshComponent>()) ++Static;
					}
					J->SetNumberField(TEXT("skinned"), Skinned);
					J->SetNumberField(TEXT("static"), Static);
					J->SetNumberField(TEXT("hidden"), Hidden);
					J->SetStringField(TEXT("preview_world"), Preview->GetActorTransform().ToString());
				}
				Objects.Add(MakeShared<FJsonValueObject>(J));
			}
			auto Root = MakeShared<FJsonObject>();
			Root->SetNumberField(TEXT("map"), Game.Document->Map);
			Root->SetNumberField(TEXT("map_parts"), Actor->MapPartCount());
			Root->SetStringField(TEXT("map_error"), Actor->MapError);
			Root->SetArrayField(TEXT("objects"), Objects);
			FString Json;
			FJsonSerializer::Serialize(Root, TJsonWriterFactory<>::Create(&Json));
			IFileManager::Get().MakeDirectory(*FPaths::GetPath(Path), true);
			FFileHelper::SaveStringToFile(Json, *Path, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
			UE_LOG(LogTemp, Display, TEXT("OK studio scene load: dump %s"), *Path);
		}

		/** True when the scene is completely built: no object or map waiting for a later frame. */
		static bool Ready(const UOKStudioGame& Game)
		{
			const AOKSceneActor* Actor = Game.SceneActor;
			return Actor && !Actor->HasPendingBuilds() && Actor->PreparingMap() < 0;
		}

		void Finish()
		{
			// The per-part timers were only for this run.
			OKSetPreviewLoadProfiling(false);
			FString Json;
			FJsonSerializer::Serialize(Rows, TJsonWriterFactory<>::Create(&Json));
			IFileManager::Get().MakeDirectory(*FPaths::GetPath(Out), true);
			FFileHelper::SaveStringToFile(Json, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
			UE_LOG(LogTemp, Display, TEXT("OK studio scene load: RESULT %d rows into %s"), Rows.Num(), *Out);
		}

		/** One tick of the run; false when every scene is measured. */
		bool Tick(UOKStudioGame& Game)
		{
			// OK_SCENE_PROFILE_SHOT=1: a few frames after the scene is up, a picture of it beside the rows, so two runs
			// can be looked at as well as compared number by number.
			if (ShotWait > 0)
			{
				// Still settling; the shader compiler is given its time too, then the picture, then a few frames for it
				// to be written before the next scene replaces what is on screen.
				if (--ShotWait > 0 || (GShaderCompilingManager && GShaderCompilingManager->IsCompiling() && ++ShotExtra < 600)) { if (ShotWait <= 0) ShotWait = 1; return true; }
				if (!ShotPath.IsEmpty()) { FScreenshotRequest::RequestScreenshot(ShotPath, false, false); ShotPath.Reset(); ShotWait = 5; }
				return true;
			}
			// Ready, but is it done? The world draws again from here, so the work the build deferred lands in these
			// frames. Settled means the shader compiler has been idle for 30 frames in a row (settle_timeout=1 if it
			// never was within a minute of frames).
			if (SettleRow.IsValid())
			{
				++SettleFrames;
				SettleIdle = (GShaderCompilingManager && GShaderCompilingManager->IsCompiling()) ? 0 : SettleIdle + 1;
				if (SettleIdle < 30 && SettleFrames < 3600) return true;
				SettleRow->SetNumberField(TEXT("settle_ms"), (FPlatformTime::Seconds() - SettleStart) * 1000.);
				SettleRow->SetNumberField(TEXT("settle_frames"), SettleFrames);
				SettleRow->SetNumberField(TEXT("settle_timeout"), SettleFrames >= 3600 ? 1 : 0);
				UE_LOG(LogTemp, Display, TEXT("OK studio scene load: settled %.0f ms after ready over %d frames%s"),
					(FPlatformTime::Seconds() - SettleStart) * 1000., SettleFrames, SettleFrames >= 3600 ? TEXT(" (gave up waiting)") : TEXT(""));
				SettleRow.Reset();
			}
			if (bLoading)
			{
				++Frames;
				// OK_SCENE_PROFILE_SHOT_LOADING=<frame>: a picture of the screen WHILE the scene builds, which is the
				// only way to see what the user is looking at when ok.Studio.LoadSkipDraw stops the world being drawn.
				// bShowUI must be true: the first version of this passed false, which leaves the UI and the on-screen
				// progress line out of the capture - exactly the part this picture exists to check (2026-11-18, the
				// capture came back black for the drawn run too, so it proved nothing either way).
				if (Frames == LoadingShotFrame && LoadingShotFrame > 0)
					FScreenshotRequest::RequestScreenshot(FPaths::GetPath(Out) / FPaths::GetBaseFilename(Out) + FString::Printf(TEXT("_%s_loading.png"), *FPaths::GetBaseFilename(Scenes[Scene])), true, false);
				// A bigger per-frame budget builds more at once: the memory the renderer has not freed yet is the risk.
				// Three numbers, because they run out separately and the target machine is 16 GB RAM / 8 GB VRAM:
				// the working set (what this process holds in RAM), the commit charge (what it has asked the OS to
				// back, which is what fails first on a small page file), and the GPU's own local memory.
				const FPlatformMemoryStats Mem = FPlatformMemory::GetStats();
				PeakUsedGb = FMath::Max(PeakUsedGb, Mem.UsedPhysical / double(1 << 30));
				PeakCommitGb = FMath::Max(PeakCommitGb, Mem.UsedVirtual / double(1 << 30));
				FRHIMemoryStats Vram;
				RHIGetMemoryStats(Vram);
				if (Vram.IsValid())
				{
					PeakVramGb = FMath::Max(PeakVramGb, Vram.UsedLocal / double(1 << 30));
					VramBudgetGb = Vram.BudgetLocal / double(1 << 30);
					if (Vram.IsOverBudget()) bVramOverBudget = true;
				}
				if (!Ready(Game)) return true;
				const double ReadyMs = (FPlatformTime::Seconds() - Start) * 1000.;
				const AOKSceneActor::FLoadStats& S = Game.SceneActor->LoadStats;
				auto Row = MakeShared<FJsonObject>();
				Row->SetStringField(TEXT("scene"), FPaths::GetCleanFilename(Scenes[Scene]));
				Row->SetNumberField(TEXT("pass"), Pass); // 0 is this process's first open of the scene
				Row->SetNumberField(TEXT("ready_ms"), ReadyMs);
				Row->SetNumberField(TEXT("load_call_ms"), LoadCallMs);
				Row->SetNumberField(TEXT("stage_paints"), StagePaints);
				Row->SetNumberField(TEXT("build_ms"), ReadyMs - LoadCallMs);
				Row->SetNumberField(TEXT("build_frames"), Frames);
				Row->SetNumberField(TEXT("peak_used_gb"), PeakUsedGb);
				Row->SetNumberField(TEXT("peak_commit_gb"), PeakCommitGb);
				Row->SetNumberField(TEXT("peak_vram_gb"), PeakVramGb);
				Row->SetNumberField(TEXT("vram_budget_gb"), VramBudgetGb);
				Row->SetNumberField(TEXT("vram_over_budget"), bVramOverBudget ? 1 : 0);
				Row->SetNumberField(TEXT("character_open_ms"), S.CharacterOpenMs);
				Row->SetNumberField(TEXT("character_continue_ms"), S.CharacterContinueMs);
				Row->SetNumberField(TEXT("character_build_ms"), S.CharacterBuildMs);
				Row->SetNumberField(TEXT("item_build_ms"), S.ItemBuildMs);
				Row->SetNumberField(TEXT("item_model_ms"), S.ItemModelMs);
				Row->SetNumberField(TEXT("item_open_ms"), S.ItemOpenMs);
				Row->SetNumberField(TEXT("item_open_worker_ms"), S.ItemOpenWorkerMs);
				Row->SetNumberField(TEXT("item_spawn_ms"), S.ItemSpawnMs);
				Row->SetNumberField(TEXT("item_node_world_ms"), S.ItemNodeWorldMs);
				Row->SetNumberField(TEXT("item_cameras_ms"), S.ItemCamerasMs);
				Row->SetNumberField(TEXT("other_build_ms"), S.OtherBuildMs);
				Row->SetNumberField(TEXT("map_continue_ms"), S.MapContinueMs);
				Row->SetNumberField(TEXT("sync_ms"), S.SyncMs);
				Row->SetNumberField(TEXT("wire_ms"), S.WireMs);
				Row->SetNumberField(TEXT("sync_same_ms"), S.SyncSameMs);
				Row->SetNumberField(TEXT("sync_world_ms"), S.SyncWorldMs);
				Row->SetNumberField(TEXT("sync_place_ms"), S.SyncPlaceMs);
				Row->SetNumberField(TEXT("sync_live_ms"), S.SyncLiveMs);
				Row->SetNumberField(TEXT("sync_map_ms"), S.SyncMapMs);
				Row->SetNumberField(TEXT("sync_gate_ms"), S.SyncGateMs);
				Row->SetNumberField(TEXT("sync_loop_ms"), S.SyncLoopMs);
				Row->SetNumberField(TEXT("characters"), S.Characters);
				Row->SetNumberField(TEXT("items"), S.Items);
				Row->SetNumberField(TEXT("others"), S.Others);
				Row->SetNumberField(TEXT("syncs"), S.Syncs);
				Row->SetNumberField(TEXT("starved_syncs"), S.StarvedSyncs);
				Row->SetNumberField(TEXT("objects"), Game.Document ? Game.Document->Objects.Num() : 0);
				// Inside the gate: where its milliseconds are, and how many items reached each part of it.
				Row->SetNumberField(TEXT("sync_gate_model_ms"), S.SyncGateModelMs);
				Row->SetNumberField(TEXT("sync_gate_key_ms"), S.SyncGateKeyMs);
				Row->SetNumberField(TEXT("gate_calls"), S.GateCalls);
				Row->SetNumberField(TEXT("gate_capped"), S.GateCapped);
				Row->SetNumberField(TEXT("gate_keys"), S.GateKeys);
				Row->SetNumberField(TEXT("sync_gate_open_ms"), S.SyncGateOpenMs);
				Row->SetNumberField(TEXT("sync_gate_spawn_ms"), S.SyncGateSpawnMs);
				Row->SetNumberField(TEXT("gate_opens"), S.GateOpens);
				// How many kinds the item spawns were, and the biggest repeats of each kind of key.
				Row->SetNumberField(TEXT("spawns"), S.Spawns);
				Row->SetNumberField(TEXT("distinct_models"), S.SpawnModels.Num());
				Row->SetNumberField(TEXT("distinct_sessions"), S.SpawnSessions.Num());
				Row->SetNumberField(TEXT("distinct_visuals"), S.SpawnVisuals.Num());
				Row->SetNumberField(TEXT("item_spawn_actor_ms"), S.ItemSpawnActorMs);
				Row->SetNumberField(TEXT("item_spawn_load_ms"), S.ItemSpawnLoadMs);
				// Inside that load: what building a part costs, added up over every part of every item.
				const FKKPreviewLoadTotals Totals = OKPreviewLoadTotals();
				Row->SetNumberField(TEXT("parts"), Totals.Parts);
				Row->SetNumberField(TEXT("mesh_sections"), Totals.MeshSections);
				Row->SetNumberField(TEXT("mesh_section_ms"), Totals.MeshSectionSeconds * 1000.);
				Row->SetNumberField(TEXT("component_ms"), Totals.ComponentSeconds * 1000.);
				Row->SetNumberField(TEXT("identity_log_ms"), Totals.IdentityLogSeconds * 1000.);
				Row->SetNumberField(TEXT("part_texture_ms"), Totals.TextureSeconds * 1000.);
				Row->SetNumberField(TEXT("part_texture_decode_ms"), Totals.TextureDecodeSeconds * 1000.);
				Row->SetNumberField(TEXT("part_material_ms"), Totals.MaterialSeconds * 1000.);
				Row->SetNumberField(TEXT("part_material_finalize_ms"), Totals.MaterialFinalizeSeconds * 1000.);
				Row->SetNumberField(TEXT("part_textures"), Totals.TextureCount);
				Row->SetNumberField(TEXT("part_materials"), Totals.MaterialCount);
				Row->SetNumberField(TEXT("load_setup_ms"), Totals.SetupSeconds * 1000.);
				Row->SetNumberField(TEXT("load_part_range_ms"), Totals.PartRangeSeconds * 1000.);
				Row->SetNumberField(TEXT("part_geometry_ms"), Totals.PartGeometrySeconds * 1000.);
				Row->SetNumberField(TEXT("part_setup_ms"), Totals.PartSetupSeconds * 1000.);
				Row->SetNumberField(TEXT("part_material_apply_ms"), Totals.PartMaterialApplySeconds * 1000.);
				Row->SetNumberField(TEXT("part_head_ms"), Totals.PartHeadSeconds * 1000.);
				Row->SetNumberField(TEXT("part_tail_ms"), Totals.PartTailSeconds * 1000.);
				// What those parts asked the session for. The shader name parses the part's material metadata JSON
				// on every call, so its call count is as much the point as its milliseconds.
				const FKKSessionQueryStats& Queries = OKSessionQueryStats();
				Row->SetNumberField(TEXT("shader_name_calls"), double(Queries.ShaderNameCalls));
				Row->SetNumberField(TEXT("shader_name_mismatches"), double(Queries.ShaderNameMismatches));
				Row->SetNumberField(TEXT("shader_name_ms"), Queries.ShaderNameSeconds * 1000.);
				Row->SetNumberField(TEXT("material_value_calls"), double(Queries.MaterialValueCalls));
				Row->SetNumberField(TEXT("material_value_ms"), Queries.MaterialValueSeconds * 1000.);
				Row->SetNumberField(TEXT("metadata_json_calls"), double(Queries.MetadataJsonCalls));
				Row->SetNumberField(TEXT("metadata_json_ms"), Queries.MetadataJsonSeconds * 1000.);
				Row->SetNumberField(TEXT("metadata_bytes"), double(Queries.MetadataBytes));
				Row->SetNumberField(TEXT("load_finalize_ms"), Totals.FinalizeSeconds * 1000.);
				Row->SetNumberField(TEXT("load_ramp_ms"), Totals.RampSeconds * 1000.);
				Row->SetNumberField(TEXT("load_cooked_role_ms"), Totals.CookedRoleSeconds * 1000.);
				Row->SetNumberField(TEXT("role_texture_ms"), Totals.RoleTextureSeconds * 1000.);
				Row->SetNumberField(TEXT("role_parent_ms"), Totals.RoleParentSeconds * 1000.);
				Row->SetNumberField(TEXT("role_instance_ms"), Totals.RoleInstanceSeconds * 1000.);
				Row->SetNumberField(TEXT("load_skeleton_ms"), Totals.SkeletonSeconds * 1000.);
				auto TopOf = [](const TMap<FString, int32>& Tally, int32 Count)
				{
					TArray<TPair<FString, int32>> Sorted;
					for (const TPair<FString, int32>& Pair : Tally) Sorted.Add(Pair);
					Sorted.Sort([](const TPair<FString, int32>& A, const TPair<FString, int32>& B) { return A.Value > B.Value; });
					TArray<TSharedPtr<FJsonValue>> Out;
					for (int32 I = 0; I < Sorted.Num() && I < Count; ++I)
					{
						const TSharedRef<FJsonObject> Entry = MakeShared<FJsonObject>();
						// The key itself can be a whole build JSON; the head of it is enough to tell the kinds apart.
						Entry->SetStringField(TEXT("key"), Sorted[I].Key.Left(160));
						Entry->SetNumberField(TEXT("count"), Sorted[I].Value);
						Out.Add(MakeShared<FJsonValueObject>(Entry));
					}
					return Out;
				};
				Row->SetArrayField(TEXT("top_models"), TopOf(S.SpawnModels, 15));
				Row->SetArrayField(TEXT("top_sessions"), TopOf(S.SpawnSessions, 10));
				Row->SetArrayField(TEXT("top_visuals"), TopOf(S.SpawnVisuals, 10));
				// One per Sync is what the scope costs; many more would mean the saving moved into rebuilding the index.
				Row->SetNumberField(TEXT("find_index_builds"), Game.Document ? Game.Document->FindIndexBuilds() : 0);
				Rows.Add(MakeShared<FJsonValueObject>(Row));
				UE_LOG(LogTemp, Display, TEXT("OK studio scene load: %s pass=%d ready=%.0f ms (open+release=%.0f build=%.0f over %d frames) chars=%d (open=%.0f continue=%.0f build=%.0f) items=%d (build=%.0f: model=%.0f open=%.0f worker_open=%.0f spawn=%.0f node=%.0f cameras=%.0f) map=%.0f starved=%d/%d"),
					*FPaths::GetCleanFilename(Scenes[Scene]), Pass, ReadyMs, LoadCallMs, ReadyMs - LoadCallMs, Frames,
					S.Characters, S.CharacterOpenMs, S.CharacterContinueMs, S.CharacterBuildMs, S.Items, S.ItemBuildMs,
					S.ItemModelMs, S.ItemOpenMs, S.ItemOpenWorkerMs, S.ItemSpawnMs, S.ItemNodeWorldMs, S.ItemCamerasMs, S.MapContinueMs, S.StarvedSyncs, S.Syncs);
				UE_LOG(LogTemp, Display, TEXT("OK studio scene load: %s pass=%d sync=%.0f ms of %.0f (wire=%.0f, outside Sync %.0f); walk: same=%.0f world=%.0f place=%.0f"),
					*FPaths::GetCleanFilename(Scenes[Scene]), Pass, S.SyncMs, ReadyMs, S.WireMs, ReadyMs - LoadCallMs - S.SyncMs,
					S.SyncSameMs, S.SyncWorldMs, S.SyncPlaceMs);
				UE_LOG(LogTemp, Display, TEXT("OK studio scene load: %s pass=%d peak memory %.1f GB"), *FPaths::GetCleanFilename(Scenes[Scene]), Pass, PeakUsedGb);
				if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SCENE_PROFILE_SHOT")) == TEXT("1"))
				{
					// Not the frame the build ends on: the runtime materials are still being made then, and a picture of
					// that compares how far they got, not the scene. OK_SCENE_PROFILE_SHOT_FRAMES sets the wait.
					const int32 Wait = FCString::Atoi(*FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SCENE_PROFILE_SHOT_FRAMES")));
					ShotWait = Wait > 1 ? Wait : 240;
					ShotPath = FPaths::GetPath(Out) / FPaths::GetBaseFilename(Out) + FString::Printf(TEXT("_%s_pass%d.png"), *FPaths::GetBaseFilename(Scenes[Scene]), Pass);
				}
				if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SCENE_PROFILE_DUMP")) == TEXT("1"))
					Dump(Game, FPaths::GetPath(Out) / FPaths::GetBaseFilename(Out) + FString::Printf(TEXT("_%s_pass%d.json"), *FPaths::GetBaseFilename(Scenes[Scene]), Pass));
				bLoading = false;
				// Measured after ready, unless a picture is being taken: that wait has its own shader-compiler loop and
				// would be counted as settling.
				if (ShotWait <= 0)
				{
					SettleRow = Row;
					SettleStart = FPlatformTime::Seconds();
					SettleIdle = 0;
					SettleFrames = 0;
				}
				if (++Pass >= Repeats) { Pass = 0; ++Scene; }
				if (ShotWait > 0 || SettleRow.IsValid()) return true; // the picture, or the settle, needs the next frames
			}
			if (Scene >= Scenes.Num()) { Finish(); return false; }
			// The stats belong to this load alone; the clock starts with the blocking call a click makes.
			if (Game.SceneActor) Game.SceneActor->LoadStats = AOKSceneActor::FLoadStats();
			// The preview totals belong to this load as well. On while a scene is profiled, so the per-part timers
			// record; the whole run turns them off again in Finish().
			OKSetPreviewLoadProfiling(true);
			OKResetPreviewLoadTotals();
			FString Error;
			Frames = 0;
			PeakUsedGb = PeakCommitGb = PeakVramGb = VramBudgetGb = 0.;
			bVramOverBudget = false;
			ShotExtra = 0;
			ShotPath.Reset();
			Start = FPlatformTime::Seconds();
			const int32 PaintsBefore = SOKStudioLoadOverlay::StagePaints();
			const bool bOpened = Game.Load(Scenes[Scene], Error);
			StagePaints = SOKStudioLoadOverlay::StagePaints() - PaintsBefore;
			LoadCallMs = (FPlatformTime::Seconds() - Start) * 1000.;
			if (!bOpened)
			{
				UE_LOG(LogTemp, Warning, TEXT("OK studio scene load: %s not opened: %s"), *Scenes[Scene], *Error);
				Pass = 0;
				++Scene;
				return true;
			}
			bLoading = true;
			return true;
		}
	};

	FAutoConsoleCommand ProfileSceneLoadCommand(TEXT("OKStudio.ProfileSceneLoad"),
		TEXT("OKStudio.ProfileSceneLoad [repeats] [exit]: how long each scene of OK_SCENE_PROFILE_LIST takes from the file to a built scene (Saved/Reports/scene-load; OK_SCENE_PROFILE_TAG names the file)."),
		FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
		{
			const FString ListFile = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SCENE_PROFILE_LIST"));
			TArray<FString> Lines;
			if (ListFile.IsEmpty() || !FFileHelper::LoadFileToStringArray(Lines, *ListFile))
			{
				UE_LOG(LogTemp, Error, TEXT("OKStudio.ProfileSceneLoad: OK_SCENE_PROFILE_LIST must name a readable list of scenes (%s)"), *ListFile);
				return;
			}
			TSharedRef<FSceneLoadProfile> Run = MakeShared<FSceneLoadProfile>();
			for (const FString& Line : Lines)
			{
				const FString Path = Line.TrimStartAndEnd();
				if (!Path.IsEmpty() && !Path.StartsWith(TEXT("#"))) Run->Scenes.Add(Path);
			}
			if (Run->Scenes.IsEmpty()) { UE_LOG(LogTemp, Error, TEXT("OKStudio.ProfileSceneLoad: %s lists no scene"), *ListFile); return; }
			Run->Repeats = Args.Num() > 0 && Args[0].IsNumeric() ? FMath::Clamp(FCString::Atoi(*Args[0]), 1, 20) : 3;
			Run->bExit = Args.Contains(TEXT("exit"));
			Run->LoadingShotFrame = FCString::Atoi(*FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SCENE_PROFILE_SHOT_LOADING")));
			FString Tag = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SCENE_PROFILE_TAG"));
			if (Tag.IsEmpty()) Tag = FDateTime::Now().ToString(TEXT("%Y%m%d_%H%M%S"));
			Run->Out = FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("Reports/scene-load") / (Tag + TEXT(".json")));
			UE_LOG(LogTemp, Display, TEXT("OK studio scene load: %d scenes x %d passes -> %s"), Run->Scenes.Num(), Run->Repeats, *Run->Out);
			// The studio game mode (SceneEditor.cmd) runs its own studio; a few frames first so it is up.
			TSharedRef<int32> Frames = MakeShared<int32>(0);
			FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Run, Frames](float)
			{
				if (++*Frames < 30) return true;
				UOKStudioGame* Game = UOKStudioGame::Get();
				if (!Game)
				{
					UWorld* World = GEngine && GEngine->GameViewport ? GEngine->GameViewport->GetWorld() : nullptr;
					FString Error;
					Game = UOKStudioGame::Start(World, FString(), Error);
					if (!Game)
					{
						UE_LOG(LogTemp, Error, TEXT("OK studio scene load: %s"), *Error);
						if (Run->bExit) FPlatformMisc::RequestExit(false);
						return false;
					}
				}
				if (Run->Tick(*Game)) return true;
				if (Run->bExit) { Game->ReleaseSceneResources(); FPlatformMisc::RequestExit(false); }
				return false;
			}), 0.f);
		}));
}
