// The parts an OK card was converted without: its `okAb` chunk (Tools/ok-extract/src/oklib.rs ABSENT_CHUNK, one
// strict-open gap a line, e.g. "GAMEFS zip-entry mods/.../[xne]swimset01.zipmod|abdata/chara/xne/xne_co_bot_spats_s.unity3d"),
// grouped by the zipmod the converting machine did not find. Those parts never show on any machine (2026-11-27: a
// scene's characters bald, the zipmods on this machine in another installation all along). The resource window (U280)
// and the load report (U281) both list them. Tools/ok_card_absent.lua reads the same chunk for ok_cards.lua verify.
#pragma once

#include "CoreMinimal.h"
#include "HAL/FileManager.h"
#include "Misc/DateTime.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"

namespace OKCardAbsent
{
	/** Zipmod file name -> parts; OtherParts: gaps naming no zipmod. Read once per card file version (game thread). */
	inline const TMap<FString, int32>& Parts(const FString& Card, int32& OtherParts)
	{
		struct FEntry { FDateTime Stamp; TMap<FString, int32> Zipmods; int32 Other = 0; };
		static TMap<FString, FEntry> Cache;
		const FDateTime Stamp = IFileManager::Get().GetTimeStamp(*Card);
		FEntry& E = Cache.FindOrAdd(Card);
		if (E.Stamp != Stamp)
		{
			E = FEntry();
			E.Stamp = Stamp;
			TArray<uint8> Png;
			if (FFileHelper::LoadFileToArray(Png, *Card) && Png.Num() > 8)
			{
				for (int64 At = 8; At + 12 <= Png.Num();)
				{
					const uint8* H = Png.GetData() + At;
					const int64 Len = (int64(H[0]) << 24) | (int64(H[1]) << 16) | (int64(H[2]) << 8) | int64(H[3]);
					if (At + 12 + Len > Png.Num() || FMemory::Memcmp(H + 4, "IEND", 4) == 0) break;
					if (FMemory::Memcmp(H + 4, "okAb", 4) == 0)
					{
						FString Text;
						FFileHelper::BufferToString(Text, H + 8, int32(Len));
						TArray<FString> Gaps;
						Text.ParseIntoArrayLines(Gaps);
						for (const FString& Gap : Gaps)
						{
							FString Zip;
							const int32 Entry = Gap.Find(TEXT("zip-entry "));
							if (Entry != INDEX_NONE) Zip = Gap.Mid(Entry + 10);
							int32 Bar;
							if (!Zip.IsEmpty() && Zip.FindChar(TEXT('|'), Bar)) Zip = FPaths::GetCleanFilename(Zip.Left(Bar));
							if (Zip.IsEmpty()) ++E.Other; else ++E.Zipmods.FindOrAdd(Zip);
						}
						break;
					}
					At += 12 + Len;
				}
			}
		}
		OtherParts = E.Other;
		return E.Zipmods;
	}

	/** "轉卡時缺 zipmod a、b（N 個部件不顯示；要拿到後重新轉卡）", or empty when the card has no okAb. */
	inline FString Describe(const FString& Card)
	{
		int32 Other = 0;
		const TMap<FString, int32>& Zipmods = Parts(Card, Other);
		int32 Count = Other;
		for (const TPair<FString, int32>& Z : Zipmods) Count += Z.Value;
		if (Count == 0) return FString();
		TArray<FString> Names;
		Zipmods.GetKeys(Names);
		Names.Sort();
		return FString::Printf(TEXT("轉卡時缺 zipmod %s（%d 個部件不顯示；要拿到後重新轉卡）"), *FString::Join(Names, TEXT("、")), Count);
	}
}
