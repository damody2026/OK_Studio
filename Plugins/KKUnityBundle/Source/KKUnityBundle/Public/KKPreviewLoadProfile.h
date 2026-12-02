#pragma once
#include "CoreMinimal.h"

// Where AKKPreviewActor::LoadSession spends its time, added up across loads instead of per card.
//
// A card reader opens one card and OK_LOAD_PROFILE=1 prints that one load's stages. An OK Studio scene opens
// thousands of items, and the question there is which part of building a part costs the scene its seconds, so these
// totals keep accumulating until they are reset: turn them on, load the scene, read them (F-sceneload 2026-12-01,
// Docs/OK_STUDIO_ITEM_SPAWN_KINDS_20261201.md).
//
// Off by default and the timers cost nothing while off: each one is a scope that is handed a null pointer.
struct FKKPreviewLoadTotals
{
	/** Parts built, and the mesh sections filled for them (CreateMeshSection: the vertex buffers of one component). */
	int32 Parts = 0;
	int32 MeshSections = 0;
	double MeshSectionSeconds = 0.;
	/** Making the component that holds a part, attaching and registering it. */
	double ComponentSeconds = 0.;
	/** The per-part "material input identity" log line, which CRCs each of the part's source images. */
	double IdentityLogSeconds = 0.;
	/** The existing per-load stages, added up the same way. */
	double TextureSeconds = 0., TextureDecodeSeconds = 0., MaterialSeconds = 0., MaterialFinalizeSeconds = 0.;
	/** The three blocks a full load is made of (the per-part figures above are inside PartRangeSeconds), and the
	 *  named stages that have their own cost: the display ramp texture, the shared-parent role, the skeleton. */
	double SetupSeconds = 0., PartRangeSeconds = 0., FinalizeSeconds = 0.;
	/** PartRangeSeconds in three: the session's mesh turned into UE arrays, the part's textures and material
	 *  inputs worked out, and ApplyPartMaterial. The mesh section and the component are counted above. */
	double PartGeometrySeconds = 0., PartSetupSeconds = 0., PartMaterialApplySeconds = 0.;
	/** The rest of one part: before the geometry (reading the part out of the session and its flags) and
	 *  after ApplyPartMaterial (tagging, the skeletal and GPU paths, the mouth slots). */
	double PartHeadSeconds = 0., PartTailSeconds = 0.;
	double RampSeconds = 0., CookedRoleSeconds = 0., SkeletonSeconds = 0.;
	/** CookedRoleSeconds in three: its textures, the shared parents it opens, and the per-part instances. */
	double RoleTextureSeconds = 0., RoleParentSeconds = 0., RoleInstanceSeconds = 0.;
	int32 TextureCount = 0, MaterialCount = 0;
};

/** What the part loop asks the open session for, counted the same way. MaterialShaderName parses the part's
 *  whole material metadata JSON on every call, and the loop asks for it many times per part, so the calls
 *  matter as much as the seconds (F-sceneload 2026-12-01). */
struct FKKSessionQueryStats
{
	bool bOn = false;
	int64 ShaderNameCalls = 0, MaterialValueCalls = 0, MetadataJsonCalls = 0, MetadataBytes = 0;
	/** Parts whose shader name was not the session's answer any more when the part finished. Always 0,
	 *  unless OK_POISON_PART_SHADER_NAME proves the check works. */
	int64 ShaderNameMismatches = 0;
	double ShaderNameSeconds = 0., MaterialValueSeconds = 0., MetadataJsonSeconds = 0.;
};
KKUNITYBUNDLE_API FKKSessionQueryStats& OKSessionQueryStats();

/** Start or stop accumulating. Starting also stops the per-load reset that OK_LOAD_PROFILE does. */
KKUNITYBUNDLE_API void OKSetPreviewLoadProfiling(bool bOn);
KKUNITYBUNDLE_API void OKResetPreviewLoadTotals();
KKUNITYBUNDLE_API FKKPreviewLoadTotals OKPreviewLoadTotals();
