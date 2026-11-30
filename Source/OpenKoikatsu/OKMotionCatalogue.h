#pragma once

#include "CoreMinimal.h"

// One list of every solo motion with a Chinese reading of its name, read from
// Content/IndependentResources/MotionCatalogue/MotionCatalogue.json (made by `ok-extract motion-catalogue`).
// The name itself is the source data's and never changes; only the reading beside it does (Docs/READER_I18N.md).
struct FOKMotionCatalogueEntry
{
	FString Key;   // "<source>|<name>": what the animation loader takes
	FString Name;  // original animator state name, unique across the list
	FString Zh;    // Traditional reading
	FString Cn;    // Simplified reading (file version 2; empty in a version 1 file, where Zh stands in)
};

class OPENKOIKATSU_API FOKMotionCatalogue
{
public:
	static const TArray<FOKMotionCatalogueEntry>& Entries();
	// The reading of an original motion name in the reader's language, or null when the name is not in the
	// catalogue. A zh-CN reader falls back to the Traditional reading while the installed file is still version 1.
	static const FString* Label(const FString& Name);
};
