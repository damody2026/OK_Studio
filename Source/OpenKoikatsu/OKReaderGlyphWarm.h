#pragma once

#include "CoreMinimal.h"

// **The reader's words are rasterized before they are first shown** (2026-12-22). The first card a reader run
// opens shows the model pages for the first time, and their few hundred CJK glyphs were all asked for in that
// frame: 256 of them waited for DreamGUI's rasterizer worker, up to 254 ms, and those frames ran 330-450 ms.
//
// Started by the reader's HUD (never the street). Each frame, while the reader is not busy, it asks every DreamGUI
// font for the glyphs of the current language's reader text tables (`ui_text.toml`, `ui.toml`) plus printable ASCII,
// only through the worker (the synchronous budget is set to 0 for those calls), and never with more than a few of
// its own glyphs waiting on a font's worker, so a glyph the screen does need waits behind at most those. It only
// fills the glyph caches: what the text lays out to is the same with or without it. Again after a language change.
// `OK_READER_GLYPH_WARM=0` turns it off (to compare).
void OKStartReaderGlyphWarm();

// The characters warmed for one language: the code points of its reader tables plus printable ASCII, sorted, no
// duplicates, no control characters. Public for the automation test.
TArray<uint32> OKReaderGlyphWarmCodepoints(const FString& TableText);
