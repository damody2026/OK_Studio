// Copyright 2026-Present TypeDreamMoon. All Rights Reserved.

#include "Core/Text/DreamGlyphRasterizer.h"
#include "Async/Async.h"
#include "HAL/IConsoleManager.h"
#include "HAL/PlatformProcess.h"
#include "HAL/PlatformTime.h"
#include "Tasks/Task.h"

#if WITH_FREETYPE
THIRD_PARTY_INCLUDES_START
#include <ft2build.h>
#include FT_FREETYPE_H
THIRD_PARTY_INCLUDES_END
#endif

FDreamGlyphRasterizer::FDreamGlyphRasterizer()
{
}

FDreamGlyphRasterizer::~FDreamGlyphRasterizer()
{
	// Runs on whichever thread drops the last reference; by then no task is using the faces (each task holds a reference),
	// so every context is idle.
	IdleContexts.Empty();
}

FDreamGlyphRasterizer::FWorkerContext::~FWorkerContext()
{
#if WITH_FREETYPE
	for (auto& Pair : Faces)
	{
		if (Pair.Value != nullptr)
		{
			FT_Done_Face(Pair.Value);
		}
	}
	Faces.Empty();
	if (Library != nullptr)
	{
		FT_Done_FreeType(Library);
		Library = nullptr;
	}
#endif
}

void FDreamGlyphRasterizer::SetFaceSource(int32 FaceIndex, const TSharedRef<const TArray<uint8>, ESPMode::ThreadSafe>& Bytes, int32 FaceIndexInFile)
{
	FScopeLock ScopeLock(&Lock);
	FFaceSource& Source = FaceSources.FindOrAdd(FaceIndex);
	Source.Bytes = Bytes;
	Source.FaceIndexInFile = FaceIndexInFile;
}

bool FDreamGlyphRasterizer::HasFaceSource(int32 FaceIndex) const
{
	FScopeLock ScopeLock(&Lock);
	const FFaceSource* Source = FaceSources.Find(FaceIndex);
	return Source != nullptr && Source->Bytes.IsValid() && Source->Bytes->Num() > 0;
}

namespace DreamGlyphRasterizerLocal
{
	int32 GGlyphWorkers = 4;
	FAutoConsoleVariableRef CVarGlyphWorkers(
		TEXT("DreamGUI.Text.GlyphWorkers"),
		GGlyphWorkers,
		TEXT("How many tasks rasterize one font's glyphs at once, each with FreeType faces of its own (default 4). A page that ")
		TEXT("shows hundreds of glyphs nobody asked for before sends them all off thread at once, and one task at a time took ")
		TEXT("them one after another -- 700 distance-field glyphs at about 6 ms each, 4.5 s with the last letters missing. ")
		TEXT("1: one task, as before."),
		ECVF_Default);

	int32 GGlyphWorkerPriority = 1;
	FAutoConsoleVariableRef CVarGlyphWorkerPriority(
		TEXT("DreamGUI.Text.GlyphWorkerPriority"),
		GGlyphWorkerPriority,
		TEXT("Where the off-thread glyph rasterizer runs. 1 (default): a high-priority task of the task scheduler, so a glyph is not ")
		TEXT("queued behind long jobs other code put on the shared thread pool. 0: the shared thread pool (GThreadPool), as before -- ")
		TEXT("while long jobs fill that pool (an application's own file or network work) the glyphs wait for them too."),
		ECVF_Default);
}

void FDreamGlyphRasterizer::Enqueue(const FJob& Job)
{
	int32 Launch = 0;
	{
		FScopeLock ScopeLock(&Lock);
		FJob& Queued = Queue.Add_GetRef(Job);
		Queued.EnqueuedAt = FPlatformTime::Seconds();
		// Another task while there is more queued than the running ones are about to take, up to the limit.
		const int32 Limit = FMath::Clamp(DreamGlyphRasterizerLocal::GGlyphWorkers, 1, 8);
		if (RunningTasks < Limit && Queue.Num() > RunningTasks)
		{
			++RunningTasks;
			Launch = 1;
		}
	}
	if (Launch == 0)
	{
		return;
	}
	TSharedRef<FDreamGlyphRasterizer, ESPMode::ThreadSafe> Self = AsShared();
	// The shared thread pool is first come, first served, and applications park long jobs on it (a reader that opens a
	// character card there for seconds): a glyph queued behind them waits as long. The task scheduler's high priority runs on
	// workers of its own.
	if (DreamGlyphRasterizerLocal::GGlyphWorkerPriority != 0)
	{
		UE::Tasks::Launch(TEXT("DreamGlyphRasterizer"), [Self]()
		{
			Self->RunWorker();
		}, LowLevelTasks::ETaskPriority::High);
	}
	else
	{
		Async(EAsyncExecution::ThreadPool, [Self]()
		{
			Self->RunWorker();
		});
	}
}

void FDreamGlyphRasterizer::Drain(TArray<FResult>& OutResults)
{
	FScopeLock ScopeLock(&Lock);
	OutResults.Append(MoveTemp(Results));
	Results.Reset();
}

void FDreamGlyphRasterizer::WaitForAll()
{
	for (;;)
	{
		{
			FScopeLock ScopeLock(&Lock);
			if (Queue.Num() == 0 && RunningTasks == 0)
			{
				return;
			}
		}
		FPlatformProcess::Sleep(0.001f);
	}
}

int32 FDreamGlyphRasterizer::NumQueued() const
{
	FScopeLock ScopeLock(&Lock);
	return Queue.Num();
}

bool FDreamGlyphRasterizer::HasResults() const
{
	FScopeLock ScopeLock(&Lock);
	return Results.Num() > 0;
}

FT_FaceRec_* FDreamGlyphRasterizer::GetWorkerFace(FWorkerContext& Context, int32 FaceIndex)
{
#if WITH_FREETYPE
	if (FT_FaceRec_** Found = Context.Faces.Find(FaceIndex))
	{
		return *Found;
	}
	FFaceSource Source;
	{
		FScopeLock ScopeLock(&Lock);
		if (const FFaceSource* Found = FaceSources.Find(FaceIndex))
		{
			Source = *Found;
		}
	}
	FT_FaceRec_* Face = nullptr;
	if (Source.Bytes.IsValid() && Source.Bytes->Num() > 0)
	{
		if (Context.Library == nullptr)
		{
			if (FT_Init_FreeType(&Context.Library) != 0)
			{
				Context.Library = nullptr;
			}
		}
		if (Context.Library != nullptr)
		{
			if (FT_New_Memory_Face(Context.Library, Source.Bytes->GetData(), Source.Bytes->Num(), Source.FaceIndexInFile, &Face) != 0)
			{
				Face = nullptr;
			}
		}
	}
	// Remember failures too, so a missing face is not retried per glyph. The bytes stay referenced
	// by FaceSources for as long as the face may read them.
	Context.Faces.Add(FaceIndex, Face);
	return Face;
#else
	return nullptr;
#endif
}

void FDreamGlyphRasterizer::RunWorker()
{
	// A context of this task's own for as long as it runs: an idle one if there is one (its faces already open), else new.
	TUniquePtr<FWorkerContext> Context;
	{
		FScopeLock ScopeLock(&Lock);
		if (IdleContexts.Num() > 0)
		{
			Context = IdleContexts.Pop(EAllowShrinking::No);
		}
	}
	if (!Context.IsValid())
	{
		Context = MakeUnique<FWorkerContext>();
	}
	for (;;)
	{
		FJob Job;
		{
			FScopeLock ScopeLock(&Lock);
			if (Queue.Num() == 0)
			{
				--RunningTasks;
				IdleContexts.Add(MoveTemp(Context));
				return;
			}
			Job = Queue[0];
			Queue.RemoveAt(0, 1, EAllowShrinking::No);
		}
		FResult Result;
		Result.Job = Job;
		Result.StartedAt = FPlatformTime::Seconds();
#if WITH_FREETYPE
		if (FT_FaceRec_* Face = GetWorkerFace(*Context, Job.Key.FaceIndex))
		{
			// Each kind fills its own payload and leaves the other two empty.
			switch (Job.Kind)
			{
			case EDreamGlyphJobKind::Field:
				Result.bSucceeded = FDreamGlyphSdf::GenerateMTSDF(Face, Job.Key.GlyphIndex, Job.PixelsPerEm, Job.SpreadPixels, Job.BoldPixels, Result.Sdf);
				break;
			case EDreamGlyphJobKind::Coverage:
				Result.bSucceeded = FDreamGlyphCoverage::Rasterize(Face, Job.Key.GlyphIndex, Job.Coverage, Result.Coverage);
				break;
			case EDreamGlyphJobKind::Color:
				Result.bSucceeded = FDreamGlyphColor::Rasterize(Face, Job.Key.GlyphIndex, Job.Color, Result.Color);
				break;
			}
		}
#endif
		{
			FScopeLock ScopeLock(&Lock);
			Results.Add(MoveTemp(Result));
		}
	}
}
