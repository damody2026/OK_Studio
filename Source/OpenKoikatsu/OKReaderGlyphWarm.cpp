#include "OKReaderGlyphWarm.h"
#include "OKReaderText.h"
#include "OKBusyProgress.h"
#include "Core/DreamUIFontData_FreeTypeRender.h"
#include "Core/DreamUISettings.h"
#include "Containers/Ticker.h"
#include "HAL/PlatformMisc.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "UObject/UObjectIterator.h"

TArray<uint32> OKReaderGlyphWarmCodepoints(const FString& TableText)
{
	TSet<uint32> Seen;
	for (uint32 C = 0x20; C < 0x7F; ++C)Seen.Add(C);
	const TCHAR* S = *TableText;
	for (int32 I = 0; I < TableText.Len(); ++I)
	{
		uint32 C = uint32(S[I]);
		// UTF-16 surrogate pairs (TCHAR is 16-bit on Windows): one code point.
		if (C >= 0xD800 && C < 0xDC00 && I + 1 < TableText.Len() && uint32(S[I + 1]) >= 0xDC00 && uint32(S[I + 1]) < 0xE000)
		{
			C = 0x10000 + ((C - 0xD800) << 10) + (uint32(S[I + 1]) - 0xDC00);
			++I;
		}
		if (C < 0x20 || (C >= 0x7F && C < 0xA0))continue;
		Seen.Add(C);
	}
	TArray<uint32> Out = Seen.Array();
	Out.Sort();
	return Out;
}

namespace
{
	// Glyphs of our own waiting on one font's worker at most: a glyph the screen does need waits behind these.
	constexpr int32 MaxOwnPending = 16;
	constexpr int32 PerFontPerFrame = 16;

	struct FReaderGlyphWarm
	{
		int32 Generation = INDEX_NONE;
		TArray<uint32> Codepoints;
		TMap<TWeakObjectPtr<UDreamUIFontData_FreeTypeRender>, int32> Next;
		bool bSaidDone = false;
		double Began = 0;

		void Rebuild()
		{
			Generation = OKReaderLanguageGeneration();
			const FString Lang = OKReaderLanguage();
			const FString Dir = FPaths::ProjectContentDir() / TEXT("IndependentResources/StreetSocialData/Localization") / Lang;
			FString All;
			for (const TCHAR* Name : { TEXT("ui_text.toml"), TEXT("ui.toml") })
			{
				FString Text;
				if (FFileHelper::LoadFileToString(Text, *(Dir / Name)))All += Text;
			}
			Codepoints = OKReaderGlyphWarmCodepoints(All);
			Next.Reset();
			bSaidDone = false;
			Began = FPlatformTime::Seconds();
		}

		bool Tick(float)
		{
			if (OKReaderLanguageGeneration() != Generation)Rebuild();
			// The reader is doing something the person asked for: no glyphs of ours in front of its own.
			OKBusy::FJob Busy;
			if (OKBusy::Current(Busy))return true;
			bool bAllDone = true;
			int32 Fonts = 0;
			UDreamUIFontData_FreeTypeRender::SetAsyncGlyphSyncBudgetOverride(0);
			for (TObjectIterator<UDreamUIFontData_FreeTypeRender> It; It; ++It)
			{
				UDreamUIFontData_FreeTypeRender* Font = *It;
				if (!IsValid(Font) || Font->HasAnyFlags(RF_ClassDefaultObject | RF_ArchetypeObject))continue;
				++Fonts;
				int32& At = Next.FindOrAdd(Font);
				if (At >= Codepoints.Num())continue;
				bAllDone = false;
				if (Font->GetPendingAsyncGlyphCount() >= MaxOwnPending)continue;
				for (int32 K = 0; K < PerFontPerFrame && At < Codepoints.Num(); ++K)Font->GetCharData(Codepoints[At++], 16.f, false);
			}
			UDreamUIFontData_FreeTypeRender::SetAsyncGlyphSyncBudgetOverride(-1);
			if (bAllDone && Fonts > 0 && !bSaidDone)
			{
				bSaidDone = true;
				UE_LOG(LogTemp, Display, TEXT("OK reader glyph warm lang=%s glyphs=%d fonts=%d in %.0f ms"),
					*OKReaderLanguage(), Codepoints.Num(), Fonts, (FPlatformTime::Seconds() - Began) * 1000.);
			}
			return true;
		}
	};
}

void OKStartReaderGlyphWarm()
{
	// A glyph not seen before is about 4 ms of field making, and the frame's default share of 24 of them made each new
	// picker page (mod names in every script) one 100 ms frame. Three keep a short label whole; the workers do the rest.
	UDreamUISettings* Settings = GetMutableDefault<UDreamUISettings>();
	Settings->AsyncGlyphSyncBudgetPerFrame = FMath::Min(Settings->AsyncGlyphSyncBudgetPerFrame, 3);
	static bool bStarted = false;
	if (bStarted || FPlatformMisc::GetEnvironmentVariable(TEXT("OK_READER_GLYPH_WARM")) == TEXT("0"))return;
	bStarted = true;
	static FReaderGlyphWarm Warm;
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([](float Dt) { return Warm.Tick(Dt); }));
}
