#include "KKPreviewDebug.h"
#include "KKPreviewActor.h"
#include "KKColliderOverlay.h"
#include "KKExactSkinning.h"
#include "KKSkeletalBuilder.h"
#include "Components/PoseableMeshComponent.h"
#include "Components/PrimitiveComponent.h"
#include "ProceduralMeshComponent.h"
#include "Materials/MaterialInterface.h"
#include "Materials/Material.h"
#include "Materials/MaterialInstance.h"
#include "Engine/Texture2D.h"
#include "TextureResource.h"
#include "ImageUtils.h"
#include "Misc/Paths.h"
#include "HAL/IConsoleManager.h"
#include "UObject/UObjectIterator.h"
#include "Misc/OutputDevice.h"
#include "Misc/FileHelper.h"
#include "DeviceProfiles/DeviceProfile.h"
#include "DeviceProfiles/DeviceProfileManager.h"
#include "Engine/TextureLODSettings.h"
#include "Engine/SkeletalMesh.h"
#include "Components/SkeletalMeshComponent.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "Rendering/SkeletalMeshLODRenderData.h"
#include "ok_extract.h"
#include "GameFramework/PlayerController.h"
#include "Camera/PlayerCameraManager.h"

namespace
{
const TCHAR* PartTagPrefix = TEXT("OKPart=");
// Set on what these controls hid, so showing again never shows what the actor itself hid.
const FName DebugHiddenTag(TEXT("OKDebugHidden"));

void ApplyAll(IConsoleVariable*);

TAutoConsoleVariable<FString> CVarHideParts(TEXT("ok.Debug.HideParts"), TEXT(""),
	TEXT("Comma-separated part names (`OK part <name>` in ok.Debug.DumpParts, e.g. Liino_top_a_0 -- not the source renderer's name) or component names (Part_15: one layer of a part drawn twice), whose drawn parts are hidden (exact match; empty shows them all)."),
	FConsoleVariableDelegate::CreateStatic(&ApplyAll), ECVF_Default);
TAutoConsoleVariable<int32> CVarOutline(TEXT("ok.Debug.Outline"), 1,
	TEXT("0 hides every character outline shell (component shells and procedural outline sections); 1 shows them."),
	FConsoleVariableDelegate::CreateStatic(&ApplyAll), ECVF_Default);

FString PartName(const UPrimitiveComponent* Component)
{
	for (const FName& Tag : Component->ComponentTags)
	{
		const FString Text = Tag.ToString();
		if (Text.StartsWith(PartTagPrefix)) return Text.Mid(FCString::Strlen(PartTagPrefix));
	}
	return FString();
}

TSet<FString> HiddenNames()
{
	TArray<FString> Names;
	FString Value = CVarHideParts.GetValueOnGameThread();
	// **量测用的 env 退路**（2026-12-14）：`ok.Debug.HideParts` 是 cvar，而
	// `Tools\shoot_card_face.lua` 只传得了 env（它没有「附加启动参數」那个选项）⇒ 藏臂
	// （一次藏一个部件、拍一张，看那片黑跟着谁消失）在那个流程里按不下去。
	// ⇒ 所以这里给它一条 env 退路 **`OK_DEBUG_HIDE_PARTS`**，而**只在 cvar 是空的时候**才读
	//   ⇒ 空 env ＝ 行为一行不变、不影响产品；cvar 一旦被设就仍然是 cvar 说了算。
	if (Value.IsEmpty()) Value = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_DEBUG_HIDE_PARTS"));
	Value.ParseIntoArray(Names, TEXT(","));
	TSet<FString> Out;
	for (FString& Name : Names) Out.Add(Name.TrimStartAndEnd());
	return Out;
}

bool IsOutlineMaterial(const UMaterialInterface* Material)
{
	if (!Material) return false;
	if (Material->GetName().Contains(TEXT("Outline"))) return true;
	const UMaterial* Base = Material->GetMaterial();
	return Base && Base->GetName().Contains(TEXT("Outline"));
}

void Apply(UPrimitiveComponent* Component, const TSet<FString>& Hidden, bool bOutline)
{
	const FString Name = PartName(Component);
	if (Name.IsEmpty()) return;
	const bool bShell = Component->ComponentHasTag(TEXT("KKPreviewOutline"));
	const bool bHide = Hidden.Contains(Name) || Hidden.Contains(Component->GetName()) || (bShell && !bOutline);
	if (bHide && !Component->bHiddenInGame)
	{
		Component->SetHiddenInGame(true);
		Component->ComponentTags.AddUnique(DebugHiddenTag);
	}
	else if (!bHide && Component->ComponentHasTag(DebugHiddenTag))
	{
		Component->SetHiddenInGame(false);
		Component->ComponentTags.Remove(DebugHiddenTag);
	}
	// A procedural part draws its outline as extra sections of its own mesh.
	if (UProceduralMeshComponent* Mesh = Cast<UProceduralMeshComponent>(Component))
		for (int32 Section = 1; Section < Mesh->GetNumSections(); ++Section)
			if (IsOutlineMaterial(Mesh->GetMaterial(Section)))
				Mesh->SetMeshSectionVisible(Section, bOutline);
}

void ApplyAll(IConsoleVariable*)
{
	const TSet<FString> Hidden = HiddenNames();
	const bool bOutline = CVarOutline.GetValueOnGameThread() != 0;
	for (TObjectIterator<AKKPreviewActor> It; It; ++It)
	{
		if (It->HasAnyFlags(RF_ClassDefaultObject) || !It->GetWorld()) continue;
		TInlineComponentArray<UPrimitiveComponent*> Components(*It);
		for (UPrimitiveComponent* Component : Components) Apply(Component, Hidden, bOutline);
	}
}

// ok.Debug.SessionVerts: for each LIVE preview actor (valid, not being destroyed, not hidden), every part the session
// delivered with its vertex count (`OK session part`), and every skeletal mesh component's LOD 0 vertex count as built
// (`OK drawn skel`). Unlike ok.Debug.DumpPartObj it does not walk AKKPreviewActor::Parts (body and head are not in that
// table) and it never picks a stale actor whose session is still open (ERROR_LOG 264-146).
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKSessionVertsCommand(TEXT("ok.Debug.SessionVerts"),
	TEXT("ok.Debug.SessionVerts: per live preview actor, each session part's n_verts and each skeletal component's LOD0 vertex count."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		int32 Actors = 0, SessionParts = 0, Skel = 0;
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World)) continue;
			if (!IsValid(*It) || It->IsActorBeingDestroyed() || It->IsHidden() || !It->Session.IsOpen()) continue;
			++Actors;
			for (int32 Index = 0; Index < It->Session.PartCount(); ++Index)
			{
				OkMeshView View{};
				if (!It->Session.PartAt(Index, View)) { Ar.Logf(TEXT("OK session part %d actor=%s unreadable"), Index, *It->GetName()); continue; }
				Ar.Logf(TEXT("OK session part %d actor=%s name=%s role=%s n_verts=%d n_idx=%d skel_kind=%d render_visible=%d"), Index, *It->GetName(),
					View.name ? UTF8_TO_TCHAR(View.name) : TEXT(""), View.role ? UTF8_TO_TCHAR(View.role) : TEXT(""), View.n_verts, View.n_idx, View.skel_kind, View.render_visible);
				++SessionParts;
			}
			TInlineComponentArray<USkeletalMeshComponent*> Components(*It);
			for (USkeletalMeshComponent* Component : Components)
			{
				const FString Name = PartName(Component);
				const USkeletalMesh* Mesh = Component ? Component->GetSkeletalMeshAsset() : nullptr;
				const FSkeletalMeshRenderData* Render = Mesh ? Mesh->GetResourceForRendering() : nullptr;
				if (Name.IsEmpty() || !Render || Render->LODRenderData.IsEmpty()) continue;
				const FSkeletalMeshLODRenderData& Lod = Render->LODRenderData[0];
				Ar.Logf(TEXT("OK drawn skel actor=%s name=%s component=%s lod0_verts=%d sections=%d"), *It->GetName(), *Name, *Component->GetName(),
					int32(Lod.GetNumVertices()), Lod.RenderSections.Num());
				++Skel;
			}
		}
		Ar.Logf(TEXT("OK session verts live_actors=%d session_parts=%d skel_components=%d"), Actors, SessionParts, Skel);
	}));

FAutoConsoleCommandWithWorldArgsAndOutputDevice DumpPartsCommand(TEXT("ok.Debug.DumpParts"),
	TEXT("Lists every character part (OKPart= tag): its name, component, visibility, and each material slot with its blend mode. "
		"Each preview actor first gets an `OK actor` line saying whether it is live (valid, not being destroyed, not hidden); "
		"the object iterator also finds actors already destroyed but not yet collected. `live` lists the live actors' parts only."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		const bool bLiveOnly = Args.Contains(TEXT("live"));
		int32 Count = 0, Actors = 0, LiveActors = 0;
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World)) continue;
			const bool bLive = IsValid(*It) && !It->IsActorBeingDestroyed() && !It->IsHidden();
			++Actors;
			LiveActors += bLive ? 1 : 0;
			Ar.Logf(TEXT("OK actor %s live=%d valid=%d destroying=%d hidden=%d"), *It->GetName(), int32(bLive), int32(IsValid(*It)),
				int32(It->IsActorBeingDestroyed()), int32(It->IsHidden()));
			if (bLiveOnly && !bLive) continue;
			TInlineComponentArray<UPrimitiveComponent*> Components(*It);
			for (UPrimitiveComponent* Component : Components)
			{
				const FString Name = PartName(Component);
				if (Name.IsEmpty()) continue;
				FString Slots;
				for (int32 Slot = 0; Slot < Component->GetNumMaterials(); ++Slot)
				{
					const UMaterialInterface* Material = Component->GetMaterial(Slot);
					const UMaterial* Base = Material ? Material->GetMaterial() : nullptr;
					Slots += FString::Printf(TEXT(" [%d %s base=%s blend=%d twosided=%d]"), Slot, Material ? *Material->GetName() : TEXT("none"),
						Base ? *Base->GetName() : TEXT("none"), Material ? int32(Material->GetBlendMode()) : -1, Material ? int32(Material->IsTwoSided()) : -1);
				}
				Ar.Logf(TEXT("OK part %s actor=%s component=%s class=%s visible=%d hidden_in_game=%d debug_hidden=%d outline_shell=%d sort=%d actor_live=%d%s"), *Name,
					*It->GetName(), *Component->GetName(), *Component->GetClass()->GetName(), int32(Component->IsVisible()), int32(Component->bHiddenInGame),
					int32(Component->ComponentHasTag(DebugHiddenTag)), int32(Component->ComponentHasTag(TEXT("KKPreviewOutline"))), Component->TranslucencySortPriority, int32(bLive), *Slots);
				++Count;
			}
		}
		Ar.Logf(TEXT("OK parts listed=%d actors=%d live=%d%s"), Count, Actors, LiveActors, bLiveOnly ? TEXT(" (live only)") : TEXT(""));
	}));
}

// ok.Debug.ShellPush <cm> [prefix]: moves every live character's outline shell components whose name starts with prefix
// (default SkinOutline_) <cm> back along the player camera's forward; under the reader's orthographic camera that changes
// only their depth, not where they land on screen (ERROR_LOG 264-103: does our body shell win the depth tie at the
// silhouette and eat inward?). 0 puts them back. Prints the camera forward and each shell's location before and after.
static TMap<TWeakObjectPtr<USceneComponent>, FVector> GOKShellPushOriginal;
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKShellPushCommand(TEXT("ok.Debug.ShellPush"),
	TEXT("ok.Debug.ShellPush <cm> [prefix]: move the outline shells named <prefix>* (default SkinOutline_) <cm> back along the camera forward (depth only under an orthographic camera); 0 restores."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		if (Args.Num() < 1) { Ar.Logf(TEXT("ok.Debug.ShellPush <cm> [prefix]")); return; }
		const double Cm = FCString::Atod(*Args[0]);
		const FString Prefix = Args.Num() > 1 ? Args[1] : FString(TEXT("SkinOutline_"));
		APlayerController* PC = World ? World->GetFirstPlayerController() : nullptr;
		if (!PC || !PC->PlayerCameraManager) { Ar.Logf(TEXT("OK shellpush FAILED no player camera")); return; }
		const FVector Forward = PC->PlayerCameraManager->GetCameraRotation().Vector();
		int32 Moved = 0;
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || It->GetWorld() != World || !IsValid(*It) || It->IsActorBeingDestroyed()) continue;
			TInlineComponentArray<UPrimitiveComponent*> Components(*It);
			for (UPrimitiveComponent* Component : Components)
			{
				if (!Component->ComponentHasTag(TEXT("KKPreviewOutline")) || !Component->GetName().StartsWith(Prefix)) continue;
				const FVector* Was = GOKShellPushOriginal.Find(Component);
				const FVector Origin = Was ? *Was : Component->GetComponentLocation();
				if (!Was) GOKShellPushOriginal.Add(Component, Origin);
				const FVector Before = Component->GetComponentLocation();
				Component->SetWorldLocation(Origin + Forward * Cm);
				if (Cm == 0.0) GOKShellPushOriginal.Remove(Component);
				Ar.Logf(TEXT("OK shellpush %s before=(%.3f,%.3f,%.3f) after=(%.3f,%.3f,%.3f)"), *Component->GetName(), Before.X, Before.Y, Before.Z,
					Component->GetComponentLocation().X, Component->GetComponentLocation().Y, Component->GetComponentLocation().Z);
				++Moved;
			}
		}
		Ar.Logf(TEXT("OK shellpush cm=%.3f prefix=%s forward=(%.4f,%.4f,%.4f) moved=%d"), Cm, *Prefix, Forward.X, Forward.Y, Forward.Z, Moved);
	}));

// Whether a part's vertex normals still agree with its triangles' own facing as it moves: the outline shell is pushed out
// along the vertex normals and drawn on the faces turned away, so where the two disagree the shell comes out in front.
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKNormalCheckCommand(TEXT("ok.Debug.NormalCheck"),
	TEXT("ok.Debug.NormalCheck <part>: for each character's part of that name, how many triangles' vertex normals point against the triangle's own facing (now)."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		const FString Wanted = FString::Join(Args, TEXT(" "));
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World)) continue;
			for (const FKKLoadedPart& Part : It->Parts)
			{
				if (!Part.Comp || PartName(Part.Comp) != Wanted) continue;
				const TArray<FVector>& V = Part.BaseVertices;
				const TArray<FVector>& N = Part.BaseNormals;
				// The part's own convention (UE's handedness flips the sign) is the majority; the rest are the odd ones.
				TArray<double> Means;
				TArray<FVector> Centres;
				for (int32 T = 0; T + 2 < Part.Triangles.Num(); T += 3)
				{
					const int32 A = Part.Triangles[T], B = Part.Triangles[T + 1], C = Part.Triangles[T + 2];
					if (!V.IsValidIndex(A) || !V.IsValidIndex(B) || !V.IsValidIndex(C) || !N.IsValidIndex(A) || !N.IsValidIndex(B) || !N.IsValidIndex(C)) continue;
					const FVector Face = FVector::CrossProduct(V[B] - V[A], V[C] - V[A]).GetSafeNormal();
					if (Face.IsNearlyZero()) continue;
					Means.Add(((Face | N[A].GetSafeNormal()) + (Face | N[B].GetSafeNormal()) + (Face | N[C].GetSafeNormal())) / 3.0);
					Centres.Add(Part.Comp->GetComponentTransform().TransformPosition((V[A] + V[B] + V[C]) / 3.0));
				}
				int32 Negative = 0;
				for (double Mean : Means) Negative += Mean < 0.0 ? 1 : 0;
				const bool MajorityNegative = Negative * 2 >= Means.Num();
				FBox All(ForceInit), Odd(ForceInit);
				int32 OddCount = 0;
				for (int32 I = 0; I < Means.Num(); ++I)
				{
					All += Centres[I];
					if ((Means[I] < 0.0) != MajorityNegative) { Odd += Centres[I]; ++OddCount; }
				}
				Ar.Logf(TEXT("OK normal check %s actor=%s component=%s tris=%d odd=%d all=[%s .. %s] odd=[%s .. %s] private_gpu=%d"), *Wanted,
					*It->GetName(), *Part.Comp->GetName(), Means.Num(), OddCount, *All.Min.ToCompactString(), *All.Max.ToCompactString(),
					Odd.IsValid ? *Odd.Min.ToCompactString() : TEXT("-"), Odd.IsValid ? *Odd.Max.ToCompactString() : TEXT("-"), Part.PrivateGpuDisplay ? 1 : 0);
			}
		}
	}));

// The skinned component of that name (Mouth_<n>, Skel_<n>, SkinOutline_<n>) as the GPU skins it now: LOD 0 through
// GetCurrentRefToLocalMatrices, which honours the runtime affine ref-pose override and a leader's pose, morphs not
// added. Unity metres and axes like DumpPartObj, so it sits beside a native BakeMesh (2026-12-22, the bust through the
// jacket: the CPU body matched the original, the question was whether the drawn one did).
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKDumpSkinDrawnCommand(TEXT("ok.Debug.DumpSkinDrawn"),
	TEXT("ok.Debug.DumpSkinDrawn <component> <file.obj>: the first character's skinned component of that name, LOD 0 as the GPU skins it now (no morphs), Unity metres and axes."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		if (Args.Num() < 2) { Ar.Logf(TEXT("ok.Debug.DumpSkinDrawn <component> <file.obj>")); return; }
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World)) continue;
			TInlineComponentArray<USkinnedMeshComponent*> Skins(*It);
			for (USkinnedMeshComponent* Skin : Skins)
			{
				if (!Skin || Skin->GetName() != Args[0] || !Skin->GetSkinnedAsset()) continue;
				FSkeletalMeshRenderData* RD = Skin->GetSkinnedAsset()->GetResourceForRendering();
				if (!RD || RD->LODRenderData.IsEmpty()) { Ar.Logf(TEXT("OK skin drawn %s: no render data"), *Args[0]); return; }
				FSkeletalMeshLODRenderData& LOD = RD->LODRenderData[0];
				TArray<FMatrix44f> Matrices; Skin->GetCurrentRefToLocalMatrices(Matrices, 0);
				TArray<FVector3f> Positions; USkinnedMeshComponent::ComputeSkinnedPositions(Skin, Positions, Matrices, LOD, LOD.SkinWeightVertexBuffer);
				const FTransform Transform = Skin->GetComponentTransform();
				FString Text = FString::Printf(TEXT("# %s %s vertices=%d leader=%d override=%d\n"), *It->GetName(), *Skin->GetName(), Positions.Num(),
					Skin->LeaderPoseComponent.IsValid() ? 1 : 0, Skin->GetRefPoseOverride().IsValid() ? 1 : 0);
				for (const FVector3f& P : Positions)
				{
					const FVector W = Transform.TransformPosition(FVector(P));
					Text += FString::Printf(TEXT("v %.6f %.6f %.6f\n"), -W.X / 100.0, W.Z / 100.0, W.Y / 100.0);
				}
				// Each used bone's GPU matrix against the source's exact one (rest and pose locals composed as full matrices,
				// reference bone b = session skeleton bone b, as OKReaderRegressionAudit's skin_matrix row reads them).
				{
					const FReferenceSkeleton& Ref = Skin->GetSkinnedAsset()->GetRefSkeleton();
					TSet<int32> Used; for (const auto& Section : LOD.RenderSections) for (auto Bone : Section.BoneMap) Used.Add(Bone);
					TArray<FMatrix44f> RestWorld, PoseWorld; RestWorld.SetNum(Ref.GetNum()); PoseWorld.SetNum(Ref.GetNum());
					TArray<TPair<float, int32>> Errors;
					for (int32 B = 0; B < Ref.GetNum(); ++B)
					{
						OkBoneView Bone{}; if (!It->Session.SkelBoneAt(B, Bone)) continue;
						const int32 Parent = Ref.GetParentIndex(B);
						RestWorld[B] = FMatrix44f(OKUnityLocalToUnreal(Bone.rest_pos, Bone.rest_rot, Bone.rest_scl).ToMatrixWithScale());
						PoseWorld[B] = FMatrix44f(OKUnityLocalToUnreal(Bone.pose_pos, Bone.pose_rot, Bone.pose_scl).ToMatrixWithScale());
						if (Parent >= 0) { RestWorld[B] = RestWorld[B] * RestWorld[Parent]; PoseWorld[B] = PoseWorld[B] * PoseWorld[Parent]; }
						if (!Used.Contains(B) || !Matrices.IsValidIndex(B)) continue;
						const FMatrix44f Exact = RestWorld[B].Inverse() * PoseWorld[B];
						// How far the two move a point 10 cm out along each axis (cm).
						float Worst = 0.f;
						for (const FVector3f P : { FVector3f::ZeroVector, FVector3f(10, 0, 0), FVector3f(0, 10, 0), FVector3f(0, 0, 10) })
							Worst = FMath::Max(Worst, (Matrices[B].TransformPosition(P) - Exact.TransformPosition(P)).Size());
						Errors.Add({ Worst, B });
					}
					Errors.Sort([](const auto& A, const auto& C) { return A.Key > C.Key; });
					Text += FString::Printf(TEXT("# used_bones=%d\n"), Errors.Num());
					for (int32 K = 0; K < FMath::Min(16, Errors.Num()); ++K)
					{
						Text += FString::Printf(TEXT("# bone %s gpu_vs_exact_cm=%.4f\n"), *Ref.GetBoneName(Errors[K].Value).ToString(), Errors[K].Key);
						if (K < 6) Ar.Logf(TEXT("OK skin drawn bone %s gpu_vs_exact_cm=%.4f"), *Ref.GetBoneName(Errors[K].Value).ToString(), Errors[K].Key);
					}
				}
				const bool Ok = FFileHelper::SaveStringToFile(Text, *Args.Last());
				Ar.Logf(TEXT("OK skin drawn %s actor=%s vertices=%d leader=%d override=%d file=%s ok=%d"), *Args[0], *It->GetName(), Positions.Num(),
					Skin->LeaderPoseComponent.IsValid() ? 1 : 0, Skin->GetRefPoseOverride().IsValid() ? 1 : 0, *Args.Last(), Ok ? 1 : 0);
				return;
			}
		}
		Ar.Logf(TEXT("OK skin drawn %s: none"), *Args[0]);
	}));

// The part as drawn now (her CPU-side vertices through the component), in Unity's metres and axes, to set beside a
// native capture's baked mesh or ok-extract --posed-objs.
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKDumpPartObjCommand(TEXT("ok.Debug.DumpPartObj"),
	TEXT("ok.Debug.DumpPartObj <part> <file.obj>: the first character's part of that name, vertices now, as an OBJ in Unity metres and axes."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		if (Args.Num() < 2) { Ar.Logf(TEXT("ok.Debug.DumpPartObj <part> <file.obj>")); return; }
		const FString File = Args.Last();
		const FString Wanted = FString::Join(TArrayView<const FString>(Args.GetData(), Args.Num() - 1), TEXT(" "));
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World) || !It->Session.IsOpen()) continue;
			for (const FKKLoadedPart& Part : It->Parts)
			{
				if (!Part.Comp || PartName(Part.Comp) != Wanted) continue;
				FString Text = FString::Printf(TEXT("# %s %s\n"), *It->GetName(), *Part.Comp->GetName());
				const FTransform Transform = Part.Comp->GetComponentTransform();
				for (const FVector& Vertex : Part.BaseVertices)
				{
					const FVector W = Transform.TransformPosition(Vertex);
					Text += FString::Printf(TEXT("v %.6f %.6f %.6f\n"), -W.X / 100.0, W.Z / 100.0, W.Y / 100.0);
				}
				const bool Ok = FFileHelper::SaveStringToFile(Text, *File);
				Ar.Logf(TEXT("OK dump part %s actor=%s vertices=%d file=%s ok=%d"), *Wanted, *It->GetName(), Part.BaseVertices.Num(), *File, Ok ? 1 : 0);
				return;
			}
		}
		Ar.Logf(TEXT("OK dump part %s: none"), *Wanted);
	}));

// The drawn mesh of a part as it is this frame (the procedural sections' vertex buffer: skinned positions and normals
// on the CPU skinning route, -CpuSkin), and how many triangles' vertex normals point against the triangle: the outline
// shell extrudes along the vertex normal, so those triangles' shell lands on the camera side (C000 sitting, 11-18).
// The winding convention is not assumed: the larger group is "along", the smaller "against".
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKDumpPartDrawnCommand(TEXT("ok.Debug.DumpPartDrawn"),
	TEXT("ok.Debug.DumpPartDrawn <part> <file.obj>: the first character's part of that name as drawn now (positions, normals, triangles of every section, component space, cm) and the count of triangles whose vertex normals point against the face."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		if (Args.Num() < 2) { Ar.Logf(TEXT("ok.Debug.DumpPartDrawn <part> <file.obj>")); return; }
		const FString File = Args.Last();
		const FString Wanted = FString::Join(TArrayView<const FString>(Args.GetData(), Args.Num() - 1), TEXT(" "));
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World) || !It->Session.IsOpen()) continue;
			for (const FKKLoadedPart& Part : It->Parts)
			{
				if (!Part.Comp || PartName(Part.Comp) != Wanted) continue;
				FString Text = FString::Printf(TEXT("# %s %s\n"), *It->GetName(), *Part.Comp->GetName());
				int32 Base = 1, Along = 0, Against = 0, Flat = 0;
				for (int32 Section = 0; Section < Part.Comp->GetNumSections(); ++Section)
				{
					const FProcMeshSection* Mesh = Part.Comp->GetProcMeshSection(Section);
					if (!Mesh) continue;
					Text += FString::Printf(TEXT("o section%d\n"), Section);
					for (const FProcMeshVertex& V : Mesh->ProcVertexBuffer) Text += FString::Printf(TEXT("v %.4f %.4f %.4f\n"), V.Position.X, V.Position.Y, V.Position.Z);
					for (const FProcMeshVertex& V : Mesh->ProcVertexBuffer) Text += FString::Printf(TEXT("vn %.4f %.4f %.4f\n"), V.Normal.X, V.Normal.Y, V.Normal.Z);
					const TArray<uint32>& I = Mesh->ProcIndexBuffer;
					int32 A = 0, G = 0, F = 0;
					for (int32 T = 0; T + 2 < I.Num(); T += 3)
					{
						const FProcMeshVertex& P0 = Mesh->ProcVertexBuffer[I[T]]; const FProcMeshVertex& P1 = Mesh->ProcVertexBuffer[I[T + 1]]; const FProcMeshVertex& P2 = Mesh->ProcVertexBuffer[I[T + 2]];
						const FVector Face = FVector::CrossProduct(P1.Position - P0.Position, P2.Position - P0.Position);
						const double D = FVector::DotProduct(Face.GetSafeNormal(), (P0.Normal + P1.Normal + P2.Normal).GetSafeNormal());
						if (FMath::Abs(D) < 0.05) ++F; else if (D > 0) ++A; else ++G;
						Text += FString::Printf(TEXT("f %d//%d %d//%d %d//%d\n"), Base + I[T], Base + I[T], Base + I[T + 1], Base + I[T + 1], Base + I[T + 2], Base + I[T + 2]);
					}
					Ar.Logf(TEXT("OK drawn part %s section=%d vertices=%d triangles=%d positive=%d negative=%d edge_on=%d"), *Wanted, Section, Mesh->ProcVertexBuffer.Num(), I.Num() / 3, A, G, F);
					Along += FMath::Max(A, G); Against += FMath::Min(A, G); Flat += F;
					Base += Mesh->ProcVertexBuffer.Num();
				}
				const bool Ok = FFileHelper::SaveStringToFile(Text, *File);
				Ar.Logf(TEXT("OK drawn part %s actor=%s along=%d against=%d edge_on=%d file=%s ok=%d"), *Wanted, *It->GetName(), Along, Against, Flat, *File, Ok ? 1 : 0);
				return;
			}
		}
		Ar.Logf(TEXT("OK drawn part %s: none"), *Wanted);
	}));

// The tangent basis a part's skeletal mesh actually holds (its LOD0 StaticMeshVertexBuffer, CPU copy) beside what the
// builder was handed across the ABI (OkMeshView reference_normals / rest_tangents, the same axis change as
// KKSkeletalBuilder.cpp OkSkelToUeDir): max / mean angle of N and of T (T against the Gram-Schmidt of the source, as the
// builder writes it), how many signs agree with the source w (w<0 => -1), and the source's own |t.n| before
// Gram-Schmidt -- the one place our tangent differs from the original's o11, which is not orthogonalised. 2026-12-09,
// ERROR_LOG 264-56: a readback of the buffer the body is drawn from, not of the code that fills it.
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKTbnReadbackCommand(TEXT("ok.Debug.TbnReadback"),
	TEXT("ok.Debug.TbnReadback <part>: for each live character's skeletal component of that part, the vertex buffer's N / T / sign against the source the builder was given."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		const FString Wanted = FString::Join(Args, TEXT(" "));
		if (Wanted.IsEmpty()) { Ar.Logf(TEXT("ok.Debug.TbnReadback <part>")); return; }
		int32 Reported = 0;
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World) || !It->Session.IsOpen()) continue;
			if (!IsValid(*It) || It->IsActorBeingDestroyed() || It->IsHidden()) continue;
			OkMeshView View; FMemory::Memzero(View); int32 SessionIndex = -1;
			for (int32 I = 0; I < It->Session.PartCount(); ++I)
			{
				OkMeshView Candidate; FMemory::Memzero(Candidate);
				if (It->Session.PartAt(I, Candidate) && Candidate.name && Wanted == UTF8_TO_TCHAR(Candidate.name)) { View = Candidate; SessionIndex = I; break; }
			}
			if (SessionIndex < 0) { Ar.Logf(TEXT("OK tbn %s actor=%s FAILED no session part of that name"), *Wanted, *It->GetName()); continue; }
			const float* SrcN = View.reference_normals ? View.reference_normals : View.normals;
			const float* SrcT = View.rest_tangents;
			Ar.Logf(TEXT("OK tbn %s actor=%s session_part=%d n_verts=%d ref_normals=%d normals=%d rest_tangents=%d"), *Wanted, *It->GetName(), SessionIndex,
				View.n_verts, View.reference_normals ? 1 : 0, View.normals ? 1 : 0, SrcT ? 1 : 0);
			TInlineComponentArray<USkeletalMeshComponent*> Components(*It);
			for (USkeletalMeshComponent* Component : Components)
			{
				if (PartName(Component) != Wanted || Component->ComponentHasTag(TEXT("KKPreviewOutline"))) continue;
				const USkeletalMesh* Mesh = Component->GetSkeletalMeshAsset();
				const FSkeletalMeshRenderData* Render = Mesh ? Mesh->GetResourceForRendering() : nullptr;
				if (!Render || Render->LODRenderData.IsEmpty()) { Ar.Logf(TEXT("OK tbn %s component=%s FAILED no render data"), *Wanted, *Component->GetName()); continue; }
				const FStaticMeshVertexBuffer& Buffer = Render->LODRenderData[0].StaticVertexBuffers.StaticMeshVertexBuffer;
				const int32 NV = int32(Buffer.GetNumVertices());
				const bool bCpu = Buffer.GetTangentData() != nullptr;
				Ar.Logf(TEXT("OK tbn %s component=%s class=%s visible=%d mesh=%s buffer_verts=%d cpu_copy=%d high_precision=%d"), *Wanted, *Component->GetName(),
					*Component->GetClass()->GetName(), int32(Component->IsVisible()), *Mesh->GetName(), NV, int32(bCpu), int32(Buffer.GetUseHighPrecisionTangentBasis()));
				if (!bCpu) { Ar.Logf(TEXT("OK tbn %s component=%s FAILED no CPU copy of the tangent buffer"), *Wanted, *Component->GetName()); continue; }
				if (NV != View.n_verts || !SrcN) { Ar.Logf(TEXT("OK tbn %s component=%s FAILED buffer_verts=%d source n_verts=%d normals=%d: not one-to-one, not compared"), *Wanted, *Component->GetName(), NV, View.n_verts, SrcN ? 1 : 0); continue; }
				double NMax = 0, NSum = 0, TMax = 0, TSum = 0, TnMax = 0, TnSum = 0; int32 TnOver01 = 0, TCount = 0;
				int32 SignAgree = 0, SignDiffer = 0, SrcPos = 0, SrcNeg = 0, ReadPos = 0, ReadNeg = 0, NonUnit = 0;
				for (int32 V = 0; V < NV; ++V)
				{
					const FVector4f RX = Buffer.VertexTangentX(V), RZ = Buffer.VertexTangentZ(V);
					const FVector RN = FVector(RZ.X, RZ.Y, RZ.Z), RT = FVector(RX.X, RX.Y, RX.Z);
					const float ReadSign = RZ.W < 0.f ? -1.f : 1.f;
					(ReadSign < 0.f ? ReadNeg : ReadPos)++;
					if (FMath::Abs(RN.Size() - 1.0) > 0.02) ++NonUnit;
					const float* Ns = SrcN + V * 3;
					FVector EN = FVector(-Ns[0], Ns[2], Ns[1]).GetSafeNormal();
					if (EN.IsNearlyZero()) EN = FVector(0, 0, 1);
					const double NAngle = FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(EN | RN.GetSafeNormal(), -1.0, 1.0)));
					NMax = FMath::Max(NMax, NAngle); NSum += NAngle;
					if (!SrcT) continue;
					const float* Ts = SrcT + V * 4;
					const FVector Raw = FVector(-Ts[0], Ts[2], Ts[1]).GetSafeNormal();
					const double Tn = FMath::Abs(Raw | EN);
					TnMax = FMath::Max(TnMax, Tn); TnSum += Tn; TnOver01 += Tn > 0.1 ? 1 : 0;
					FVector ET = Raw - EN * (EN | Raw);
					if (ET.SizeSquared() < 1e-8) continue;
					ET.Normalize();
					const double TAngle = FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(ET | RT.GetSafeNormal(), -1.0, 1.0)));
					TMax = FMath::Max(TMax, TAngle); TSum += TAngle; ++TCount;
					const float SrcSign = Ts[3] < 0.f ? -1.f : 1.f;
					(SrcSign < 0.f ? SrcNeg : SrcPos)++;
					(SrcSign == ReadSign ? SignAgree : SignDiffer)++;
				}
				Ar.Logf(TEXT("OK tbn %s component=%s N_angle_deg max=%.4f mean=%.4f non_unit=%d/%d"), *Wanted, *Component->GetName(), NMax, NV ? NSum / NV : 0.0, NonUnit, NV);
				if (SrcT)
				{
					Ar.Logf(TEXT("OK tbn %s component=%s T_angle_deg(vs Gram-Schmidt of source) max=%.4f mean=%.4f over=%d"), *Wanted, *Component->GetName(), TMax, TCount ? TSum / TCount : 0.0, TCount);
					Ar.Logf(TEXT("OK tbn %s component=%s sign source(+%d,-%d) read(+%d,-%d) agree=%d differ=%d"), *Wanted, *Component->GetName(), SrcPos, SrcNeg, ReadPos, ReadNeg, SignAgree, SignDiffer);
					Ar.Logf(TEXT("OK tbn %s component=%s source |t.n| before Gram-Schmidt max=%.6f mean=%.6f over_0.1=%d/%d"), *Wanted, *Component->GetName(), TnMax, NV ? TnSum / NV : 0.0, TnOver01, NV);
				}
				else Ar.Logf(TEXT("OK tbn %s component=%s no rest_tangents: T and sign not compared"), *Wanted, *Component->GetName());
				++Reported;
			}
		}
		Ar.Logf(TEXT("OK tbn %s reported=%d"), *Wanted, Reported);
	}));

// Her body bones' local rotations in the current pose (Unity Euler degrees), from the session: a shape-driven helper
// (cf_d_sk_04_00, the qipao's back flare) can be checked against the native capture's transforms.tsv.
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKBoneLocalCommand(TEXT("ok.Debug.BoneLocal"),
	TEXT("ok.Debug.BoneLocal <bone>...: each character's local rotation (Unity Euler degrees) of those body bones now."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World) || !It->Session.IsOpen()) continue;
			for (const FString& Bone : Args)
			{
				FVector Euler;
				if (It->Session.BoneEuler(Bone, Euler))
					Ar.Logf(TEXT("OK bone local %s actor=%s pose_mode=%d euler=(%.4f, %.4f, %.4f)"), *Bone, *It->GetName(), It->PoseMode, Euler.X, Euler.Y, Euler.Z);
				else
					Ar.Logf(TEXT("OK bone local %s actor=%s: none"), *Bone, *It->GetName());
			}
		}
	}));

static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKBoneWorldCommand(TEXT("ok.Debug.BoneWorld"),
	TEXT("ok.Debug.BoneWorld <bone>...: world position and axes of each named posed bone."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World) || !It->Session.IsOpen()) continue;
			const FTransform WorldTransform=It->SkeletonWorldTransform();
			for (const FString& Bone : Args)
			{
				float Matrix[16];
				if (!It->Session.BoneWorldMatrix(Bone, Matrix))
				{
					Ar.Logf(TEXT("OK bone world %s: none"), *Bone);
					continue;
				}
				const FMatrix Posed=OKSkinPaletteToUnreal(Matrix);
				const FVector P=WorldTransform.TransformPosition(Posed.GetOrigin());
				const FVector X=WorldTransform.TransformVector(Posed.GetScaledAxis(EAxis::X));
				const FVector Y=WorldTransform.TransformVector(Posed.GetScaledAxis(EAxis::Y));
				const FVector Z=WorldTransform.TransformVector(Posed.GetScaledAxis(EAxis::Z));
				Ar.Logf(TEXT("OK bone world %s pos=%s x=%s y=%s z=%s"), *Bone, *P.ToString(), *X.ToString(), *Y.ToString(), *Z.ToString());
			}
		}
	}));

static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKDynamicChainsCommand(TEXT("ok.Debug.DynamicChains"),
	TEXT("ok.Debug.DynamicChains <file>: each character's dynamic chains as read (owner, component, root, parameters, colliders) written as JSON to <file> (actor name appended)."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		if (Args.Num() < 1) { Ar.Logf(TEXT("usage: ok.Debug.DynamicChains <file>")); return; }
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World) || !It->Session.IsOpen()) continue;
			const FString Path = FPaths::GetBaseFilename(Args[0], false) + TEXT("_") + It->GetName() + TEXT(".json");
			const FString Json = It->Session.DynamicChainsJson();
			const bool bOk = !Json.IsEmpty() && FFileHelper::SaveStringToFile(Json, *Path, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
			Ar.Logf(TEXT("OK dynamic chains actor=%s %s %s"), *It->GetName(), bOk ? TEXT("->") : TEXT("failed"), *Path);
		}
	}));

// What a part's materials actually hold at run time, as opposed to what the extractor wrote (B line 2026-12-04: "the
// asset says -0.765" is not "the shader gets -0.765"). Per texture parameter: the object's unique id (two parameters
// bound to one object print the same uid), size, SRGB, compression, and the FNV-1a of mip 0's bytes when the CPU copy
// is still resident -- "cpu=gone" when it is not, never a made-up value.
// Whether what the collider overlay draws is where that collider actually is. The two numbers come down
// two independent paths that meet only in world space: the overlay's (the collider's a/b in her Unity space
// -> UnityToActorLocal -> the actor transform) and the body's posed skeleton (UPoseableMeshComponent's own
// world transform for that bone, which never sees that conversion). A per-collider delta between them is
// the calibration; d_raw on the same line is the free negative control -- the same comparison with the
// Unity->UE conversion left out, which must be metres off. Nothing is read from pixels.
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKCollidersCommand(TEXT("ok.Debug.Colliders"),
	TEXT("ok.Debug.Colliders: each character's posed colliders as the overlay draws them -- group, bone, the drawn world centre, and against the body skeleton's own world position of that bone (d_cm), plus d_raw_cm for the same comparison without the Unity->UE conversion."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>&, UWorld* World, FOutputDevice& Ar)
	{
		int32 Actors = 0;
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World) || !It->Session.IsOpen()) continue;
			++Actors;
			FKKColliderOverlay Overlay;
			FString Error;
			if (!KKParseColliderOverlay(It->Session.BodyCollidersJson(), It->GetActorTransform(), Overlay, Error))
			{ Ar.Logf(TEXT("OK colliders actor=%s FAILED: %s"), *It->GetName(), *Error); continue; }
			Ar.Logf(TEXT("%s actor=%s"), *Overlay.CountLine(), *It->GetName());
			for (const FString& Line : Overlay.Dropped) Ar.Logf(TEXT("  not drawn: %s"), *Line);
			const UPoseableMeshComponent* Body = It->BodySkel;
			int32 Compared = 0, NoBone = 0, Worst = 0, RawAtOrigin = 0;
			double WorstDelta = 0.0, WorstRaw = TNumericLimits<double>::Max();
			for (int32 I = 0; I < Overlay.Shapes.Num(); ++I)
			{
				const FKKColliderShape& Shape = Overlay.Shapes[I];
				const FVector Drawn = Shape.Spheres[0].Center;
				// A collider hangs on a cf_hit_* node, which is collision-only on many cards and then is not
				// a bone of the drawn mesh at all. Those say so instead of being left out of the count.
				const int32 Bone = Body && !Shape.Bone.IsEmpty() ? Body->GetBoneIndex(FName(*Shape.Bone)) : INDEX_NONE;
				if (Bone == INDEX_NONE)
				{
					++NoBone;
					Ar.Logf(TEXT("  %s %s drawn=(%.2f, %.2f, %.2f) r=%.2f spheres=%d no_ue_bone"),
						*Shape.Group, *Shape.Bone, Drawn.X, Drawn.Y, Drawn.Z, Shape.Spheres[0].Radius, Shape.Spheres.Num());
					continue;
				}
				const FVector Posed = Body->GetBoneTransform(Bone).GetLocation();
				// The calibration is on the bone's own origin, the one quantity both paths share. Comparing
				// the sphere *centre* instead puts the authored center offset inside the reading, and the
				// floor collider's offset is 100 m by design -- that version printed worst=10001 cm and read
				// like a catastrophe (2026-12-08: two readings have to measure the same quantity).
				const FVector BoneDrawn = It->GetActorTransform().TransformPosition(
					AKKPreviewActor::UnityToActorLocal(Shape.UnityBone));
				const double Delta = (BoneDrawn - Posed).Length();
				// The same question with the Unity->UE conversion left out: the free negative control, on the
				// same line as the reading it controls.
				const double Raw = (It->GetActorTransform().TransformPosition(Shape.UnityBone) - Posed).Length();
				const double CentreOffset = (Drawn - Posed).Length();
				++Compared;
				if (Delta > WorstDelta) { WorstDelta = Delta; Worst = I; }
				// A bone sitting at her Unity origin (cf_j_root) is a fixed point of the conversion, so the
				// control cannot fire there and its 0 is not a failed control. Those are counted out of the
				// minimum and said, rather than dragging it to 0.
				if (Shape.UnityBone.Length() > 0.01) WorstRaw = FMath::Min(WorstRaw, Raw);
				else ++RawAtOrigin;
				Ar.Logf(TEXT("  %s %s bone_drawn=(%.2f, %.2f, %.2f) posed=(%.2f, %.2f, %.2f) d_bone_cm=%.4f d_raw_cm=%.3f centre_off_cm=%.2f r=%.2f spheres=%d"),
					*Shape.Group, *Shape.Bone, BoneDrawn.X, BoneDrawn.Y, BoneDrawn.Z, Posed.X, Posed.Y, Posed.Z,
					Delta, Raw, CentreOffset, Shape.Spheres[0].Radius, Shape.Spheres.Num());
			}
			Ar.Logf(TEXT("OK colliders actor=%s compared=%d no_ue_bone=%d of %d worst_d_bone_cm=%.4f worst=%s min_d_raw_cm=%.3f over=%d at_origin=%d"),
				*It->GetName(), Compared, NoBone, Overlay.Shapes.Num(), WorstDelta,
				Overlay.Shapes.IsValidIndex(Worst) ? *Overlay.Shapes[Worst].Bone : TEXT("-"),
				Compared > RawAtOrigin ? WorstRaw : 0.0, Compared - RawAtOrigin, RawAtOrigin);
		}
		if (Actors == 0) Ar.Logf(TEXT("OK colliders: no character with an open session"));
	}));

static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKDumpPartMaterialCommand(TEXT("ok.Debug.DumpPartMaterial"),
	TEXT("ok.Debug.DumpPartMaterial <part>: every material slot of each character's part of that name: texture parameters (including resident mip-0 FNV), scalar values and vector values."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		// An optional last argument naming an existing folder writes every resident BGRA8 texture as
		// <folder>/<actor>.<slot>.<param>.png, so its content can be set beside the original's dump.
		TArray<FString> Words = Args;
		FString PngDir;
		if (Words.Num() >= 2 && FPaths::DirectoryExists(Words.Last())) PngDir = Words.Pop();
		// A last word that looks like a folder but does not exist used to be joined into the part name, which then
		// matched nothing and printed found=0 -- a false "no such part" (2026-12-04, six cards). Say it instead.
		else if (Words.Num() >= 2 && (Words.Last().Contains(TEXT("/")) || Words.Last().Contains(TEXT("\\")) || Words.Last().Contains(TEXT(":"))))
		{
			Ar.Logf(TEXT("OK part material FAILED: folder does not exist: %s (create it first; nothing was looked up)"), *Words.Last());
			return;
		}
		const FString Wanted = FString::Join(Words, TEXT(" "));
		if (Wanted.IsEmpty()) { Ar.Logf(TEXT("ok.Debug.DumpPartMaterial <part> [existing folder for PNGs]")); return; }
		int32 Found = 0;
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World)) continue;
			TInlineComponentArray<UPrimitiveComponent*> Components(*It);
			for (UPrimitiveComponent* Component : Components)
			{
				if (PartName(Component) != Wanted) continue;
				++Found;
				for (int32 Slot = 0; Slot < Component->GetNumMaterials(); ++Slot)
				{
					UMaterialInterface* Material = Component->GetMaterial(Slot);
					if (!Material) { Ar.Logf(TEXT("OK part material %s actor=%s component=%s slot=%d none"), *Wanted, *It->GetName(), *Component->GetName(), Slot); continue; }
					Ar.Logf(TEXT("OK part material %s actor=%s component=%s slot=%d material=%s"), *Wanted, *It->GetName(), *Component->GetName(), Slot, *Material->GetName());
					TArray<FMaterialParameterInfo> Infos; TArray<FGuid> Ids;
					Material->GetAllTextureParameterInfo(Infos, Ids);
					for (const FMaterialParameterInfo& Info : Infos)
					{
						UTexture* Value = nullptr;
						// "Not bound" must not read like "bound to another object": a parameter this instance (or a
						// parent instance) never set reads back the base material's default, a different uid like
						// any other. source= says which: self (set on this instance), parent:<name> (set on a
						// parent instance), default (nobody set it).
						FString Source = TEXT("default");
						for (const UMaterialInterface* At = Material; const UMaterialInstance* Inst = Cast<UMaterialInstance>(At); At = Inst->Parent)
							if (Inst->TextureParameterValues.ContainsByPredicate([&Info](const FTextureParameterValue& P) { return P.ParameterInfo.Name == Info.Name; }))
							{ Source = Inst == Material ? FString(TEXT("self")) : TEXT("parent:") + Inst->GetName(); break; }
						if (!Material->GetTextureParameterValue(Info, Value)) { Ar.Logf(TEXT("  t %s <unreadable> source=%s"), *Info.Name.ToString(), *Source); continue; }
						if (!Value) { Ar.Logf(TEXT("  t %s null source=%s"), *Info.Name.ToString(), *Source); continue; }
						FString Pixels = TEXT("cpu=gone");
						int32 W = 0, H = 0;
						if (UTexture2D* T2 = Cast<UTexture2D>(Value))
						{
							W = T2->GetSizeX(); H = T2->GetSizeY();
							if (FTexturePlatformData* Data = T2->GetPlatformData())
								if (Data->Mips.Num() > 0 && Data->Mips[0].BulkData.IsBulkDataLoaded() && Data->Mips[0].BulkData.GetBulkDataSize() > 0)
								{
									const uint8* Bytes = static_cast<const uint8*>(Data->Mips[0].BulkData.LockReadOnly());
									const int64 Size = Data->Mips[0].BulkData.GetBulkDataSize();
									uint64 Hash = 14695981039346656037ull;
									for (int64 I = 0; I < Size; ++I) { Hash ^= Bytes[I]; Hash *= 1099511628211ull; }
									FString Written;
									if (!PngDir.IsEmpty() && Data->PixelFormat == PF_B8G8R8A8 && Size == int64(W) * H * 4)
									{
										TArray<FColor> Colors; Colors.SetNumUninitialized(W * H);
										FMemory::Memcpy(Colors.GetData(), Bytes, Size);
										TArray64<uint8> Png; FImageUtils::PNGCompressImageArray(W, H, TArrayView64<const FColor>(Colors.GetData(), Colors.Num()), Png);
										const FString File = FPaths::Combine(PngDir, FString::Printf(TEXT("%s.%d.%s.png"), *It->GetName(), Slot, *Info.Name.ToString()));
										Written = FFileHelper::SaveArrayToFile(Png, *File) ? TEXT(" png=") + File : TEXT(" png=FAILED ") + File;
									}
									else if (!PngDir.IsEmpty()) Written = TEXT(" png=skipped(format)");
									Data->Mips[0].BulkData.Unlock();
									Pixels = FString::Printf(TEXT("mips=%d mip0_bytes=%lld mip0_fnv=%016llx format=%s%s"), Data->Mips.Num(), Size, Hash, GetPixelFormatString(Data->PixelFormat), *Written);
								}
								else Pixels = FString::Printf(TEXT("mips=%d cpu=gone"), Data->Mips.Num());
						}
						// The sampler this texture brings (2026-12-04): a program slot without its own sampler borrows
						// another slot's (KKUTSBindings sampler -1), so the borrowed slot's texture decides filter/address.
						// Filter / Address* / LODGroup / LODBias are the UTexture's own properties (UE enums
						// TextureFilter, TextureAddress: TA_Wrap=0 TA_Clamp=1 TA_Mirror=2); sampler_filter is what the
						// active device profile's texture-group settings resolve it to (ESamplerFilter: 0 point,
						// 1 bilinear, 2 trilinear, 3 aniso-point, 4 aniso-linear).
						FString SamplerInfo;
						{
							int32 Resolved = -1;
							if (UDeviceProfile* Profile = UDeviceProfileManager::Get().GetActiveProfile())
								if (const UTextureLODSettings* Lod = Profile->GetTextureLODSettings()) Resolved = int32(Lod->GetSamplerFilter(Value));
							SamplerInfo = FString::Printf(TEXT(" filter=%s address=%s,%s lodgroup=%s lodbias=%d sampler_filter=%d"),
								*UEnum::GetValueAsString(Value->Filter.GetValue()), *UEnum::GetValueAsString(Value->GetTextureAddressX()),
								*UEnum::GetValueAsString(Value->GetTextureAddressY()), *UEnum::GetValueAsString(Value->LODGroup.GetValue()), Value->LODBias, Resolved);
						}
						Ar.Logf(TEXT("  t %s = %s uid=%u source=%s class=%s size=%dx%d srgb=%d compression=%d %s%s"), *Info.Name.ToString(), *Value->GetName(), Value->GetUniqueID(),
							*Source, *Value->GetClass()->GetName(), W, H, int32(Value->SRGB), int32(Value->CompressionSettings.GetValue()), *Pixels, *SamplerInfo);
					}
					Infos.Reset(); Ids.Reset();
					Material->GetAllScalarParameterInfo(Infos, Ids);
					for (const FMaterialParameterInfo& Info : Infos)
					{
						float Value = 0.f;
						if (Material->GetScalarParameterValue(Info, Value)) Ar.Logf(TEXT("  s %s = %.7g"), *Info.Name.ToString(), Value);
						else Ar.Logf(TEXT("  s %s <unreadable>"), *Info.Name.ToString());
					}
					Infos.Reset(); Ids.Reset();
					Material->GetAllVectorParameterInfo(Infos, Ids);
					for(const FMaterialParameterInfo& Info:Infos)
					{
						FLinearColor Value;
						if(Material->GetVectorParameterValue(Info,Value))
							Ar.Logf(TEXT("  v %s = %.7g %.7g %.7g %.7g"),*Info.Name.ToString(),Value.R,Value.G,Value.B,Value.A);
					}
				}
			}
		}
		Ar.Logf(TEXT("OK part material %s found=%d"), *Wanted, Found);
	}));

// Fill mips >= <from> of one texture parameter of a part with magenta (BGRA 255,0,255,255) and re-upload, to tell
// whether a region of the picture samples those mips at all (B line 2026-12-04: mottle and the matcap landing's
// encoded-space mips). Each mip's FNV is printed before and after, so "mip 0 untouched" is a reading, and with
// <from> = 0 the same command is the positive control that the re-upload reaches the screen. A texture bound in
// several materials is changed once (by uid). Nothing is printed as changed unless its bytes really were.
static FAutoConsoleCommandWithWorldArgsAndOutputDevice GOKPoisonMipsCommand(TEXT("ok.Debug.PoisonMips"),
	TEXT("ok.Debug.PoisonMips <part> <texture parameter> <first mip>: fill that texture's mips from <first mip> on with magenta and re-upload; prints every mip's FNV before and after."),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args, UWorld* World, FOutputDevice& Ar)
	{
		// A trailing "grid" paints a UV ruler instead of magenta: 16 bands in u (cycling magenta, cyan, yellow, blue),
		// a red stripe at u = 0.5, and a black line every 1/8 in v (row 0 = v 0 of the uploaded texture).
		// A trailing "code" paints a ruler whose bands carry their own number: band b = floor(16u) has a light (even b)
		// or dark (odd b) gray background, and down its middle half, every 1/16 in v, four cells top to bottom holding
		// b's bits from bit 3 to bit 0 (red square = 1, blue square = 0). Band 0's background is yellow instead of gray,
		// so left and right cannot be swapped.
		// "codeu" is the same ruler on one uniform mid-gray background (no step at any band edge, so whatever step the
		// screen shows at a band edge is the renderer's), with band 0's squares green instead of a yellow background.
		TArray<FString> Words = Args;
		const bool bUniform = Words.Num() > 0 && Words.Last().Equals(TEXT("codeu"), ESearchCase::IgnoreCase);
		const bool bCode = bUniform || (Words.Num() > 0 && Words.Last().Equals(TEXT("code"), ESearchCase::IgnoreCase));
		if (bCode) Words.Pop();
		const bool bGrid = bCode || (Words.Num() > 0 && Words.Last().Equals(TEXT("grid"), ESearchCase::IgnoreCase));
		if (bGrid && !bCode) Words.Pop();
		if (Words.Num() < 3 || !Words.Last().IsNumeric()) { Ar.Logf(TEXT("ok.Debug.PoisonMips <part> <texture parameter> <first mip> [grid|code]")); return; }
		const int32 From = FCString::Atoi(*Words.Last());
		const FName Param(*Words[Words.Num() - 2]);
		const FString Wanted = FString::Join(TArrayView<const FString>(Words.GetData(), Words.Num() - 2), TEXT(" "));
		auto Fnv = [](const uint8* B, int64 N) { uint64 H = 14695981039346656037ull; for (int64 I = 0; I < N; ++I) { H ^= B[I]; H *= 1099511628211ull; } return H; };
		TSet<uint32> Done; int32 Changed = 0;
		for (TObjectIterator<AKKPreviewActor> It; It; ++It)
		{
			if (It->HasAnyFlags(RF_ClassDefaultObject) || (World && It->GetWorld() != World)) continue;
			TInlineComponentArray<UPrimitiveComponent*> Components(*It);
			for (UPrimitiveComponent* Component : Components)
			{
				if (PartName(Component) != Wanted) continue;
				for (int32 Slot = 0; Slot < Component->GetNumMaterials(); ++Slot)
				{
					UMaterialInterface* Material = Component->GetMaterial(Slot);
					UTexture* Value = nullptr;
					if (!Material || !Material->GetTextureParameterValue(FMaterialParameterInfo(Param), Value) || !Value) continue;
					UTexture2D* T2 = Cast<UTexture2D>(Value);
					if (!T2 || Done.Contains(T2->GetUniqueID())) continue;
					Done.Add(T2->GetUniqueID());
					FTexturePlatformData* Data = T2->GetPlatformData();
					if (!Data || Data->PixelFormat != PF_B8G8R8A8) { Ar.Logf(TEXT("OK poison mips %s %s: %s not BGRA8 or no platform data, not changed"), *Wanted, *Param.ToString(), *T2->GetName()); continue; }
					FString Line;
					bool bAll = true;
					for (int32 M = 0; M < Data->Mips.Num(); ++M)
					{
						FByteBulkData& Bulk = Data->Mips[M].BulkData;
						if (!Bulk.IsBulkDataLoaded() || Bulk.GetBulkDataSize() <= 0) { Line += FString::Printf(TEXT(" m%d=gone"), M); if (M >= From) bAll = false; continue; }
						const int64 Size = Bulk.GetBulkDataSize();
						uint8* Bytes = static_cast<uint8*>(Bulk.Lock(LOCK_READ_WRITE));
						const uint64 Before = Fnv(Bytes, Size);
						const int32 MW = FMath::Max(1, T2->GetSizeX() >> M), MH = FMath::Max(1, T2->GetSizeY() >> M);
						if (M >= From && !bGrid) for (int64 I = 0; I + 3 < Size; I += 4) { Bytes[I] = 255; Bytes[I + 1] = 0; Bytes[I + 2] = 255; Bytes[I + 3] = 255; }
						else if (M >= From && Size == int64(MW) * MH * 4)
						{
							// BGRA. Bands: magenta, cyan, yellow, blue.
							static const uint8 Palette[4][3] = { {255, 0, 255}, {255, 255, 0}, {0, 255, 255}, {255, 0, 0} };
							for (int32 Y = 0; Y < MH; ++Y) for (int32 X = 0; X < MW; ++X)
							{
								const double U = (X + 0.5) / MW, V = (Y + 0.5) / MH;
								uint8* P = Bytes + (int64(Y) * MW + X) * 4;
								if (bCode)
								{
									const int32 Band = FMath::Clamp(int32(U * 16), 0, 15);
									const double BU = U * 16 - Band; // 0..1 across the band
									const uint8 G = bUniform ? 150 : ((Band % 2) ? 90 : 200);
									const bool bYellow = Band == 0 && !bUniform;
									P[0] = bYellow ? 0 : G; P[1] = bYellow ? 255 : G; P[2] = bYellow ? 255 : G; P[3] = 255;
									const double CV = V * 64 - FMath::FloorToDouble(V * 64); // 0..1 down one cell (1/64 in v)
									const int32 Cell = int32(FMath::FloorToDouble(V * 64)) % 4; // 0 = bit 3
									if (BU > 0.25 && BU < 0.75 && CV > 0.2 && CV < 0.8)
									{
										const bool bOne = ((Band >> (3 - Cell)) & 1) != 0;
										P[0] = bOne ? 0 : 255; P[1] = 0; P[2] = bOne ? 255 : 0;
										if (bUniform && Band == 0) { P[0] = 0; P[1] = 255; P[2] = 0; } // green: band 0
									}
									continue;
								}
								const uint8* C = Palette[FMath::Clamp(int32(U * 16), 0, 15) % 4];
								P[0] = C[0]; P[1] = C[1]; P[2] = C[2]; P[3] = 255;
								if (FMath::Abs(U - 0.5) < 0.004) { P[0] = 0; P[1] = 0; P[2] = 255; }
								const double VF = V * 8 - FMath::RoundToDouble(V * 8);
								if (FMath::Abs(VF) < 0.03) { P[0] = 0; P[1] = 0; P[2] = 0; }
							}
						}
						const uint64 After = Fnv(Bytes, Size);
						Bulk.Unlock();
						Line += FString::Printf(TEXT(" m%d:%016llx->%016llx%s"), M, Before, After, Before == After ? TEXT("=") : TEXT("*"));
					}
					// <first mip> past the last mip = read only: nothing written, nothing re-uploaded (an upload would put the
					// CPU copy back on the GPU and hide a streamer that had dropped it).
					const bool bReadOnly = From >= Data->Mips.Num();
					if (!bReadOnly) { T2->UpdateResource(); ++Changed; }
					// gpu_resident / streamable: what the GPU side holds and whether the streamer may drop or reload mips.
					Ar.Logf(TEXT("OK poison mips %s %s tex=%s uid=%u size=%dx%d mips=%d from=%d %s all_resident=%d gpu_resident=%d streamable=%d never_stream=%d%s"), *Wanted, *Param.ToString(), *T2->GetName(),
						T2->GetUniqueID(), T2->GetSizeX(), T2->GetSizeY(), Data->Mips.Num(), From, bReadOnly ? TEXT("read") : TEXT("written"), bAll ? 1 : 0,
						T2->GetNumResidentMips(), T2->IsStreamable() ? 1 : 0, T2->NeverStream ? 1 : 0, *Line);
				}
			}
		}
		Ar.Logf(TEXT("OK poison mips %s %s textures=%d"), *Wanted, *Param.ToString(), Changed);
	}));

void OKTagPreviewPart(UPrimitiveComponent* Component, const FString& Name)
{
	if (!Component || Name.IsEmpty()) return;
	// A pooled component drawing another part now: only its current part's name.
	Component->ComponentTags.RemoveAll([](const FName& Tag) { return Tag.ToString().StartsWith(PartTagPrefix); });
	Component->ComponentTags.Add(FName(*(FString(PartTagPrefix) + Name)));
	const TSet<FString> Hidden = HiddenNames();
	// **藏臂的诊断**（2026-12-14）：藏 `cf_Ohitomi_L`（虹膜本身）拍出来 `changed_px` ＝ 0
	// ⇒ **阳性对照不过 ⇒ 那些 0 不是读數**。而成因有三种，长得一模一样：
	//   ①那个名字对不上这里的标签 ②env 根本没传进来 ③藏到了，但那个部件由**另一个
	//   component** 画（部件常有 poseable ＋ procedural 两份）⇒ 藏一份看不出来。
	// ⇒ 这一行把三者分开：它印出**这个标签叫什麼**、**这一组要藏的是什麼**、**有没有命中**。
	if (!Hidden.IsEmpty())
	{
		UE_LOG(LogTemp, Display, TEXT("OK hide-arm tag=%s comp=%s hidden={%s} match=%d"),
			*Name, *Component->GetName(), *FString::Join(Hidden.Array(), TEXT(",")), Hidden.Contains(Name) ? 1 : 0);
	}
	Apply(Component, Hidden, CVarOutline.GetValueOnGameThread() != 0);
}
