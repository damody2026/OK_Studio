#pragma once
// The one mapping from a source (Unity) texture filter to a UE TextureFilter.
//
// It used to exist twice, written out identically in KKUnityBundle (OKCreateRuntimeTexture*) and in KKRuntimePose
// (OKCreateRuntimePreparedTexture). The card reader runs the KKRuntimePose one; a switch added to the other measured
// "no change" for a whole round, because the code it was in is never reached (2026-12-02, Docs/ERROR_LOG.md). Both
// modules include Tools/ok-extract/include, so the table lives here and neither module keeps a copy.
//
// Source values are Unity's FilterMode: 0 Point, 1 Bilinear, 2 Trilinear.
//
// bForceAniso makes the texture TF_Default, which resolves through its LOD group; that is the only way a card texture
// can get an anisotropic sampler at all, because TF_Bilinear/TF_Trilinear are isotropic and r.MaxAnisotropy cannot
// reach them. The original game runs with QualitySettings.anisotropicFiltering = ForceEnable (aniso 9), so this is
// what matching it looks like on our side.

// bPointAsBilinear (`ok.Texture.PointAsBilinear`, off by default) overrides the Point row below, for measuring
// one question: our eyeline's lower edge runs about 1.3-1.8 px further than the original's while the ink differs
// by +4%, both sides' textures are identical per column and both blend the same way, and that texture's own soft
// edge is asymmetric (1.90 rows above the arc, 8.86 below). A point sampler keeps those partly-transparent rows
// as they are; a bilinear one blends them. So this says whether the sampler is what spreads that edge. It is a
// measurement switch, not a policy: if it turns out to be the cause, changing the default is a separate decision
// with its own blast radius. It does NOT add mips -- a runtime texture here is created from one level, and at
// this near-1:1 texel density mip 0 is the one sampled anyway, so mips are not the lever for a 1.3-1.8 px edge.
//
// It is a REQUIRED parameter, not an optional one with a default: a call site that forgot it would keep the old
// answer silently, which is exactly the failure this file exists to prevent (a switch added to one of the two
// copies measured "no change" for a whole round because the copy it was in is never reached).

enum class EOKSourceTextureFilter : int
{
    Point = 0,
    Bilinear = 1,
    Trilinear = 2,
};

template <typename TTextureFilter>
struct TOKTextureFilterTable
{
    // Point stays point whatever else is asked for -- it is the source saying "do not interpolate" -- unless
    // bPointAsBilinear asks for it, which is the measurement switch described above.
    static TTextureFilter Resolve(int SourceFilter, bool bForceAniso, bool bPointAsBilinear,
        TTextureFilter Nearest, TTextureFilter Bilinear, TTextureFilter Trilinear, TTextureFilter Default)
    {
        if (SourceFilter == int(EOKSourceTextureFilter::Point))
            return bPointAsBilinear ? (bForceAniso ? Default : Bilinear) : Nearest;
        if (bForceAniso) return Default;
        return SourceFilter == int(EOKSourceTextureFilter::Trilinear) ? Trilinear : Bilinear;
    }
};
