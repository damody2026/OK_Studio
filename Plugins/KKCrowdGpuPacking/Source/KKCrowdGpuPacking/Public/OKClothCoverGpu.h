#pragma once
#include "RenderGraphBuilder.h"

// Her garment pushed out over her skin and moved with her thighs' jiggle on the GPU (ok.ClothGpu 2; ClothCover.usf):
// the same steps as the CPU route (Rust belly_bulge/cover.rs, thigh_jiggle.rs follow_own). Field: this pose's skin of
// her (Rust cloth_gpu.rs build_field), Garment: the garment's still data (cloth_gpu.rs garment). Both are 32-bit words.
struct FOKClothCoverJob {
 TSharedPtr<const TArray<uint32>,ESPMode::ThreadSafe> Field,Garment;
 uint32 VertexCount=0,TriangleCount=0;
 bool bCover=false,bFollow=false,bLift=false; // read off the field / garment headers (OKMakeClothCoverJob)
 // ok.ClothGpuVerify (diagnosis, default off): what the CPU route worked out for this garment **in this same frame**
 // (Rust ok_cloth_gpu_verify_moves, dense per source vertex, the same space as the GPU's moves). Set: the passes copy
 // their moves back and compare them vertex by vertex (OKClothVerifyStats). Label names the garment in the report.
 TSharedPtr<const TArray<FVector4f>,ESPMode::ThreadSafe> Verify;
 // And the positions those moves are measured from (Rust ok_cloth_gpu_verify_base). The push lands the cloth on her skin,
 // so a different baseline gives a different move and the **same** drawn position: the gate reports the baselines' own
 // difference apart from the drawn (baseline + move) one.
 TSharedPtr<const TArray<FVector3f>,ESPMode::ThreadSafe> VerifyBase;
 // And how often the CPU route halved each vertex's push in the flip rounds (Rust ok_cloth_gpu_verify_halvings): set, the
 // passes keep their own count and the gate puts the two side by side.
 TSharedPtr<const TArray<uint32>,ESPMode::ThreadSafe> VerifyHalvings;
 // And the stage the push works from (Rust ok_cloth_gpu_verify_lift): the cloth's follow and the lift, per source vertex.
 TSharedPtr<const TArray<FVector3f>,ESPMode::ThreadSafe> VerifyFollow,VerifyLift;
 // Which of those two the CPU route ran at all (bit 0 follow, bit 1 lift): a stage that never ran leaves zeroes, which
 // reads exactly like "it ran and moved nothing". And the field serial it ran against, to put beside the field this job
 // carries (header word [3]): with it, "the two are a frame apart" is a reading, not a guess.
 uint32 VerifyRan=0,VerifySerial=0;
 int32 Label=-1;
 bool IsValid() const {return Field.IsValid()&&Garment.IsValid()&&VertexCount>0;}
};
// Fills the flags from the blobs; false when they do not fit together.
KKCROWDGPUPACKING_API bool OKMakeClothCoverJob(FOKClothCoverJob& Job);
KKCROWDGPUPACKING_API bool OKClothCoverAvailable();
// The passes: each source vertex's move (float4, native metres after the post correction), or nullptr when rejected.
// Source / Palette / Post as the resident deform has them.
KKCROWDGPUPACKING_API FRDGBufferRef OKAddClothCoverPasses(FRDGBuilder& G,FRDGBufferRef Source,FRDGBufferRef Palette,
 uint32 PaletteCount,uint32 FallbackSlot,const FMatrix44f* PostSkinCorrection,const FOKClothCoverJob& Job);
