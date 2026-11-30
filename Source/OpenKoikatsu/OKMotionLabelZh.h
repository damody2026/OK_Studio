#pragma once

#include "CoreMinimal.h"

// Traditional Chinese for display. The Japanese phrase table in the cpp is the
// catalog cross-reference; playback and combo values keep the original text.
OPENKOIKATSU_API FString OKMotionLabelDisplay(const FString& Source);
// The same reading, asked for by name rather than by the reader's language: the motion-catalogue dump writes both
// readings into one TSV, so it cannot go through the language. English never reaches here (the original name stands).
OPENKOIKATSU_API FString OKMotionLabelDisplayIn(const FString& Source, bool bSimplified);
// This table alone, without the motion catalogue in front of it. The catalogue is BUILT from a dump that calls
// this, so the dump must not read the catalogue it is about to replace: with the lookup in front, a rebuild keeps
// whatever the previous file said and the two readings end up coming from different places (seen 2026-12-01, the
// pair layer read 機寢位 in Traditional and 桌上躺位 in Simplified from the same row).
OPENKOIKATSU_API FString OKMotionLabelFromPhrases(const FString& Source, bool bSimplified);
