// Read and change the materials a character is actually drawn with, from the live game.
//
// Why this exists: twice now a material question was answered by reading the code that builds materials, and twice
// the screen turned out to be drawn by the other path (Docs/ERROR_LOG.md 2026-11-27 ambient light, 2026-11-30 the
// male's black hair). The way out is to measure the thing on screen: which parent, which textures, which values --
// and then change one of them in the running game and look, instead of rebuilding once per guess.
//
//   ok.Mat list [filter]                 the mesh components whose name contains `filter`, with their material slots,
//                                        and what each hands the renderer: verts, tris, bounds extent, visible
//   ok.Mat show <filter> [param-filter]  every parameter of those materials: parent, vectors, scalars, textures
//   ok.Mat set <filter> <param> <v...>   1 value sets a scalar, 3 or 4 set a vector; prints what it changed
//   ok.Mat hide|unhide <filter>          stops drawing those components, so "which layer draws this" is one
//                                        command instead of a diagnostic plus a rebuild (debug only)
//
// `filter` matches the component's name (the part name, e.g. cf_hair_b_03_00), case-insensitively; an empty filter
// is every mesh component in the world, which is a lot, so `list` is the one to start from.

#include "CoreMinimal.h"
#include "Components/MeshComponent.h"
#include "Engine/Engine.h"
#include "Engine/Texture.h"
#include "Engine/Texture2D.h"
#include "Engine/TextureLODSettings.h"
#include "DeviceProfiles/DeviceProfile.h"
#include "DeviceProfiles/DeviceProfileManager.h"
#include "HAL/IConsoleManager.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "ProceduralMeshComponent.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "UObject/UObjectIterator.h"

namespace
{
// Every (component, slot, material) whose component name contains `Filter`. Components are iterated rather than
// walked from an actor: the preview builds its meshes under several owners and this has to see all of them.
//
// **What the filter matches, so that a 0 can be told apart from "cannot reach it".** Two things, both
// case-insensitive substrings: the **component's name** (`Part_12`, `Mouth_2`, `Skel_2`) and the **part name in
// its `OKPart=` tag** (`cf_O_noseline`). It does **not** match the material instance's name (`MID_M_ForgeHair_0`)
// and it does **not** match the **parent** material (`M_KKUTS_Outline_Flat`), which is why
// `ok.Mat hide KKUTS_Outline` reaches nothing while `ok.Mat hide SkinOutline` reaches the same four components
// through their `OKPart=` tag (B 線 2026-12-12). `ok.Mat list <filter>` prints both names next to each parent,
// so it is the way to find the string that does reach a part.
void ForEachMaterial(UWorld* World, const FString& Filter,
	TFunctionRef<void(UMeshComponent&, int32, UMaterialInterface&)> Fn)
{
	for (TObjectIterator<UMeshComponent> It; It; ++It)
	{
		UMeshComponent* Component = *It;
		if (!IsValid(Component) || (World && Component->GetWorld() != World)) continue;
		// The filter also matches a part's name tag (OKPart=<name>, KKPreviewDebug.cpp): the reader's components are
		// named Part_<n>, so `ok.Mat show o_body_a` found nothing by component name alone (2026-12-08).
		bool bTagged = false;
		if (!Filter.IsEmpty())
			for (const FName& Tag : Component->ComponentTags)
			{
				const FString Text = Tag.ToString();
				if (Text.StartsWith(TEXT("OKPart=")) && Text.Mid(7).Contains(Filter, ESearchCase::IgnoreCase)) { bTagged = true; break; }
			}
		if (!Filter.IsEmpty() && !bTagged && !Component->GetName().Contains(Filter, ESearchCase::IgnoreCase)) continue;
		for (int32 Slot = 0; Slot < Component->GetNumMaterials(); ++Slot)
			if (UMaterialInterface* Material = Component->GetMaterial(Slot)) Fn(*Component, Slot, *Material);
	}
}

// The geometry a component hands the renderer: vertices, triangles, the local bounds' extent, and whether it is
// visible at all. `?` where the component kind is one this does not read (it covers the two the reader builds,
// skeletal and procedural); a part drawn through another kind still prints its visibility and bounds.
FString GeometrySummary(const UMeshComponent& C)
{
	int32 Verts = -1, Tris = -1;
	if (const USkeletalMeshComponent* Skel = Cast<USkeletalMeshComponent>(&C))
	{
		if (const USkeletalMesh* Mesh = Skel->GetSkeletalMeshAsset())
			if (const FSkeletalMeshRenderData* Data = Mesh->GetResourceForRendering())
				if (Data->LODRenderData.Num() > 0)
				{
					const FSkeletalMeshLODRenderData& LOD = Data->LODRenderData[0];
					Verts = LOD.GetNumVertices();
					Tris = int32(LOD.GetTotalFaces());
				}
	}
	// `GetProcMeshSection` is non-const (UE 5.8), so this reads through a non-const pointer and changes nothing.
	else if (UProceduralMeshComponent* Proc = Cast<UProceduralMeshComponent>(const_cast<UMeshComponent*>(&C)))
	{
		Verts = 0; Tris = 0;
		for (int32 Section = 0; Section < Proc->GetNumSections(); ++Section)
			if (const FProcMeshSection* S = Proc->GetProcMeshSection(Section))
			{
				Verts += S->ProcVertexBuffer.Num();
				Tris += S->ProcIndexBuffer.Num() / 3;
			}
	}
	const FBoxSphereBounds Bounds = C.Bounds;
	return FString::Printf(TEXT(" verts=%s tris=%s extent=(%.2f %.2f %.2f) visible=%d"),
		Verts < 0 ? TEXT("?") : *FString::FromInt(Verts), Tris < 0 ? TEXT("?") : *FString::FromInt(Tris),
		Bounds.BoxExtent.X, Bounds.BoxExtent.Y, Bounds.BoxExtent.Z, C.IsVisible() ? 1 : 0);
}

// The sampler state a Custom node's `<param>Sampler` gets for this texture: a TextureObjectParameter compiles with
// SSM_FromTextureAsset (MaterialExpressions.cpp UMaterialExpressionTextureObjectParameter::Compile, the default of
// FMaterialCompiler::TextureParameter), so the bound texture's own Filter / Address / LODBias are the state, and the
// device profile resolves Filter to the sampler filter it actually builds (Default -> the LOD group's, which is where
// anisotropy comes from). 2026-12-08, ERROR_LOG 264-52.
FString SamplerState(const UTexture* Texture)
{
	static const TCHAR* Filters[] = { TEXT("Nearest"), TEXT("Bilinear"), TEXT("Trilinear"), TEXT("Default") };
	static const TCHAR* Addresses[] = { TEXT("Wrap"), TEXT("Clamp"), TEXT("Mirror") };
	static const TCHAR* Resolved[] = { TEXT("Point"), TEXT("Bilinear"), TEXT("Trilinear"), TEXT("AnisotropicPoint"), TEXT("AnisotropicLinear") };
	FString Out = FString::Printf(TEXT(" filter=%s lodbias=%d group=%d"),
		Filters[FMath::Clamp(int32(Texture->Filter), 0, 3)], Texture->LODBias, int32(Texture->LODGroup));
	if (const UTexture2D* Tex2D = Cast<UTexture2D>(Texture))
		Out += FString::Printf(TEXT(" address=%s,%s"), Addresses[FMath::Clamp(int32(Tex2D->AddressX), 0, 2)],
			Addresses[FMath::Clamp(int32(Tex2D->AddressY), 0, 2)]);
	if (UDeviceProfile* Profile = UDeviceProfileManager::Get().GetActiveProfile())
	{
		const UTextureLODSettings* Lod = Profile->GetTextureLODSettings();
		if (!Lod) Lod = Profile;
		Out += FString::Printf(TEXT(" resolved=%s groupMaxAniso=%d"),
			Resolved[FMath::Clamp(int32(Lod->GetSamplerFilter(Texture)), 0, 4)], Lod->GetTextureLODGroup(Texture->LODGroup).MaxAniso);
	}
	else Out += TEXT(" resolved=unread(no device profile)");
	return Out;
}

FString TextureName(UTexture* Texture)
{
	if (!Texture) return TEXT("null");
	const UTexture2D* Tex2D = Cast<UTexture2D>(Texture);
	return (Tex2D ? FString::Printf(TEXT("%s(%dx%d%s)"), *Tex2D->GetName(), Tex2D->GetSizeX(), Tex2D->GetSizeY(),
		Tex2D->SRGB ? TEXT(" sRGB") : TEXT("")) : Texture->GetName()) + SamplerState(Texture);
}

void Show(FOutputDevice& Out, UMeshComponent& Component, int32 Slot, UMaterialInterface& Material,
	const FString& ParamFilter)
{
	const auto Wanted = [&ParamFilter](const FName& Name)
	{
		return ParamFilter.IsEmpty() || Name.ToString().Contains(ParamFilter, ESearchCase::IgnoreCase);
	};
	Out.Logf(TEXT("%s[%d] material=%s parent=%s"), *Component.GetName(), Slot, *Material.GetName(),
		Material.GetBaseMaterial() ? *Material.GetBaseMaterial()->GetName() : TEXT("none"));
	TArray<FMaterialParameterInfo> Infos; TArray<FGuid> Ids;
	Material.GetAllVectorParameterInfo(Infos, Ids);
	for (const FMaterialParameterInfo& Info : Infos)
	{
		FLinearColor Value;
		if (Wanted(Info.Name) && Material.GetVectorParameterValue(Info, Value))
			Out.Logf(TEXT("    v %s = %.6f %.6f %.6f %.6f"), *Info.Name.ToString(), Value.R, Value.G, Value.B, Value.A);
	}
	Material.GetAllScalarParameterInfo(Infos, Ids);
	for (const FMaterialParameterInfo& Info : Infos)
	{
		float Value = 0.f;
		if (Wanted(Info.Name) && Material.GetScalarParameterValue(Info, Value))
			Out.Logf(TEXT("    s %s = %.6f"), *Info.Name.ToString(), Value);
	}
	Material.GetAllTextureParameterInfo(Infos, Ids);
	for (const FMaterialParameterInfo& Info : Infos)
	{
		UTexture* Value = nullptr;
		if (Wanted(Info.Name) && Material.GetTextureParameterValue(Info, Value))
			Out.Logf(TEXT("    t %s = %s"), *Info.Name.ToString(), *TextureName(Value));
	}
}

FAutoConsoleCommandWithWorldArgsAndOutputDevice GMatCommand(TEXT("ok.Mat"),
	TEXT("ok.Mat list [filter] | show <filter> [param] | set <filter> <param> <v [v v [v]]>: the materials a part is drawn with now"),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda(
		[](const TArray<FString>& Args, UWorld* World, FOutputDevice& Out)
{
	const FString Verb = Args.Num() > 0 ? Args[0] : TEXT("list");
	const FString Filter = Args.Num() > 1 ? Args[1] : FString();
	if (Verb == TEXT("list"))
	{
		int32 Count = 0;
		ForEachMaterial(World, Filter, [&Out, &Count](UMeshComponent& C, int32 Slot, UMaterialInterface& M)
		{
			++Count;
			// What the component actually hands the renderer, next to the material. A part can have a material
			// whose every parameter matches a part that draws and still write no pixel, because its mesh carries
			// no triangles or its bounds are a point: HK416's hair came in as seven parts, four drew, and the
			// three silent ones had byte-identical material parameters to a drawing one (2026-12-17). Without
			// these two numbers the next person re-runs that whole elimination.
			Out.Logf(TEXT("%s[%d] %s parent=%s%s"), *C.GetName(), Slot, *M.GetName(),
				M.GetBaseMaterial() ? *M.GetBaseMaterial()->GetName() : TEXT("none"), *GeometrySummary(C));
		});
		Out.Logf(TEXT("ok %d material slot(s)"), Count);
		return;
	}
	if (Verb == TEXT("show"))
	{
		if (Filter.IsEmpty()) { Out.Log(TEXT("failed show <filter> [param]")); return; }
		const FString ParamFilter = Args.Num() > 2 ? Args[2] : FString();
		int32 Count = 0;
		ForEachMaterial(World, Filter, [&](UMeshComponent& C, int32 Slot, UMaterialInterface& M)
		{
			++Count; Show(Out, C, Slot, M, ParamFilter);
		});
		Out.Logf(TEXT("ok %d material slot(s)"), Count);
		return;
	}
	if (Verb == TEXT("set"))
	{
		if (Args.Num() < 4) { Out.Log(TEXT("failed set <filter> <param> <v [v v [v]]>")); return; }
		const FName Param(*Args[2]);
		TArray<float> Values;
		for (int32 i = 3; i < Args.Num(); ++i) Values.Add(FCString::Atof(*Args[i]));
		// **A parameter the material does not have must say so, not be counted as set.** `SetScalarParameterValue`
		// on an unknown name is silent, so `ok.Mat set <part> _Cutoff 0` on a material with no `_Cutoff` reported
		// "set on 24 slots" and moved 0 px -- which reads exactly like "the threshold is already right" and cost
		// another arm to find out otherwise (B 線 2026-12-12). The same shape as the kage diagnostic: **print what
		// the container does have**, because a bare failure cannot tell "no such parameter" from "it had no effect".
		int32 Changed = 0, Absent = 0;
		ForEachMaterial(World, Filter, [&](UMeshComponent& C, int32 Slot, UMaterialInterface& M)
		{
			UMaterialInstanceDynamic* Mid = Cast<UMaterialInstanceDynamic>(&M);
			if (!Mid) { Out.Logf(TEXT("%s[%d] is not a dynamic instance, not changed"), *C.GetName(), Slot); return; }
			const bool bScalar = Values.Num() == 1;
			float Probe = 0.f; FLinearColor VProbe = FLinearColor::Black;
			const FHashedMaterialParameterInfo Info(Param);
			if (!(bScalar ? Mid->GetScalarParameterValue(Info, Probe) : Mid->GetVectorParameterValue(Info, VProbe)))
			{
				++Absent;
				TArray<FMaterialParameterInfo> Infos; TArray<FGuid> Ids; FString Has;
				if (bScalar) Mid->GetAllScalarParameterInfo(Infos, Ids); else Mid->GetAllVectorParameterInfo(Infos, Ids);
				for (int32 i = 0; i < Infos.Num() && i < 24; ++i) Has += (i ? TEXT(" ") : TEXT("")) + Infos[i].Name.ToString();
				if (Infos.Num() > 24) Has += FString::Printf(TEXT(" (+%d more)"), Infos.Num() - 24);
				Out.Logf(TEXT("%s[%d] %s has no %s parameter %s; it has: %s"), *C.GetName(), Slot, *M.GetName(),
					bScalar ? TEXT("scalar") : TEXT("vector"), *Param.ToString(),
					Infos.Num() ? *Has : TEXT("(none)"));
				return;
			}
			if (bScalar) Mid->SetScalarParameterValue(Param, Values[0]);
			else Mid->SetVectorParameterValue(Param, FLinearColor(Values[0], Values[1], Values[2],
				Values.Num() > 3 ? Values[3] : 1.f));
			++Changed;
		});
		if (Absent > 0)
			Out.Logf(TEXT("ok %s set on %d material slot(s), NO SUCH PARAMETER on %d -- a 0 px result from those says nothing"),
				*Param.ToString(), Changed, Absent);
		else Out.Logf(TEXT("ok %s set on %d material slot(s)"), *Param.ToString(), Changed);
		return;
	}
	if (Verb == TEXT("hide") || Verb == TEXT("unhide"))
	{
		// **Visibility is not a parameter, so it cannot be ignored -- that is the whole point of this arm.**
		// The substitute was "set the layer's colour red and see what moves", and it fails silently when the
		// material does not consume the parameter: `M_ForgeNose_Flat` ignores `_Color`, so
		// `ok.Mat set noseline _Color 1 0 0 1` changed 0 px on a card that visibly has a smudge there, and
		// that 0 px reads exactly like "it draws nothing" (2026-12-12). Hiding cannot lie that way.
		//
		// **But it is an EXCLUDING arm, not an identifying one.** Our head details are merged into grouped
		// components (`ok.Mat hide noseline` hides a component called `Mouth_2`), so a reading says "nothing
		// in this group draws that" or "something in it does" -- never "that layer draws it". And a 0 px
		// result needs its framing: in a full-body view hiding that whole group changed 0 px, because the
		// face is a few dozen pixels there. Put the camera on the head first.
		//
		// **"Hide a layer and see what disappears" -- the one arm the original side has had all along and we
		// did not.** On the reference machine that arm settled three questions in one evening (whether the
		// original draws its nose line, its eye line, its kage), while on this side the same question needed a
		// new diagnostic, a rebuild and a reopen each time -- and twice the substitute arm said nothing at all,
		// because the material does not consume the parameter we set (`M_ForgeNose_Flat` ignores `_Color`, so
		// `set noseline _Color 1 0 0 1` changed 0 px on a card that visibly has that smudge). Visibility is not
		// a parameter, so it cannot be ignored that way: whatever the layer draws, hiding it removes it.
		//
		// Per component, not per slot: our parts are separate components (the `OKPart=` tag), which is exactly
		// the granularity "which layer draws this" asks about. Debug only -- nothing calls it, it is not read
		// by any default path, and it does not touch `render_visible` on the session (that is the extractor's
		// field; this is the component the reader is drawing right now).
		if (Filter.IsEmpty()) { Out.Log(TEXT("failed hide|unhide <filter>")); return; }
		const bool bHide = Verb == TEXT("hide");
		TSet<UMeshComponent*> Seen;
		ForEachMaterial(World, Filter, [&](UMeshComponent& C, int32, UMaterialInterface&)
		{
			if (Seen.Contains(&C)) return;
			Seen.Add(&C);
			const bool bWas = C.IsVisible();
			C.SetVisibility(!bHide, false);
			Out.Logf(TEXT("%s visible %s -> %s"), *C.GetName(), bWas ? TEXT("true") : TEXT("false"),
				C.IsVisible() ? TEXT("true") : TEXT("false"));
		});
		Out.Logf(TEXT("ok %d component(s) %s"), Seen.Num(), bHide ? TEXT("hidden") : TEXT("shown"));
		return;
	}
	Out.Log(TEXT("ok.Mat list [filter] | show <filter> [param] | set <filter> <param> <v [v v [v]]> | hide|unhide <filter>"));
	Out.Log(TEXT("  filter = substring of the component name or of its OKPart= tag; NOT the material or its parent"));
}));
}
