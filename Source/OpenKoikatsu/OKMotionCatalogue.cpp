#include "OKMotionCatalogue.h"
#include "OKReaderText.h"
#include "Dom/JsonObject.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	struct FCatalogue
	{
		TArray<FOKMotionCatalogueEntry> Entries;
		TMap<FString, int32> ByName;
	};

	const FCatalogue& Loaded()
	{
		static const FCatalogue Catalogue = []()
		{
			FCatalogue Result;
			const FString Path = FPaths::ProjectContentDir() / TEXT("IndependentResources/MotionCatalogue/MotionCatalogue.json");
			FString Text;
			TSharedPtr<FJsonObject> Root;
			if (!FFileHelper::LoadFileToString(Text, *Path)
				|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Root) || !Root.IsValid())
			{
				UE_LOG(LogTemp, Warning, TEXT("Motion catalogue missing or unreadable: %s"), *Path);
				return Result;
			}
			const TArray<TSharedPtr<FJsonValue>>* Motions = nullptr;
			if (!Root->TryGetArrayField(TEXT("motions"), Motions))
			{
				return Result;
			}
			Result.Entries.Reserve(Motions->Num());
			for (const TSharedPtr<FJsonValue>& Value : *Motions)
			{
				const TSharedPtr<FJsonObject>* Item = nullptr;
				if (!Value->TryGetObject(Item))
				{
					continue;
				}
				FOKMotionCatalogueEntry Entry;
				Entry.Key = (*Item)->GetStringField(TEXT("k"));
				Entry.Zh = (*Item)->GetStringField(TEXT("z"));
				(*Item)->TryGetStringField(TEXT("s"), Entry.Cn);
				int32 Bar = INDEX_NONE;
				if (!Entry.Key.FindChar(TEXT('|'), Bar))
				{
					continue;
				}
				Entry.Name = Entry.Key.Mid(Bar + 1);
				const FString Name = Entry.Name;
				Result.ByName.Add(Name, Result.Entries.Add(MoveTemp(Entry)));
			}
			int32 Version = 0;
			Root->TryGetNumberField(TEXT("version"), Version);
			UE_LOG(LogTemp, Display, TEXT("OK motion catalogue: %d motions, file version %d%s"), Result.Entries.Num(), Version,
				Version < 2 ? TEXT(" (no Simplified readings: a zh-CN reader sees the Traditional ones)") : TEXT(""));
			return Result;
		}();
		return Catalogue;
	}
}

const TArray<FOKMotionCatalogueEntry>& FOKMotionCatalogue::Entries()
{
	return Loaded().Entries;
}

const FString* FOKMotionCatalogue::Label(const FString& Name)
{
	return LabelIn(Name, OKReaderLanguage() == TEXT("zh-CN"));
}

const FString* FOKMotionCatalogue::LabelIn(const FString& Name, bool bSimplified)
{
	const FCatalogue& C = Loaded();
	const int32* Index = C.ByName.Find(Name);
	if (!Index)
	{
		return nullptr;
	}
	const FOKMotionCatalogueEntry& Entry = C.Entries[*Index];
	// zh-CN gets its own reading when the file has one; otherwise the Traditional one, which is still a reading
	// of the same name and better than the raw animator state.
	return bSimplified && !Entry.Cn.IsEmpty() ? &Entry.Cn : &Entry.Zh;
}
