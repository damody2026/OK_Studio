#pragma once

#include "CoreMinimal.h"
#include "Dom/JsonObject.h"

class UOKCharacterController;

// The maker's 角色資訊 page as registry rows: the fields of the card's Parameter block a person edits by hand
// (ChaFileParameter -- lastname, firstname, nickname, personality, bloodType, birthMonth, birthDay, clubActivities,
// voiceRate). They join OKCharacterMCPRegistry::Parameters like every other row, so one implementation serves all
// three readers of them: the pages.json items (both UI sets), `reader_call parameters/get/set`, and
// `ok.ReaderScreen set`. Writing goes into the controller's own FKKCharacterFile, which is what the save writes,
// so "edit then 另存" persists without a second path.
//
// What is NOT here, on purpose: 興趣, 問答 and the H settings (the task does not ask for them), and the club's NAME --
// the maker reads that from the game's own club table (Game.ClubInfos), which the reader does not have, so the row
// carries the number the card stores and says so instead of inventing a list.
namespace OKReaderCharaInfo
{
	// `chara.*`: one of this page's keys.
	bool IsKey(const FString& Key);
	// The rows, appended to Parameters(). Empty when no card is open.
	TArray<TSharedPtr<FJsonValue>> Rows(UOKCharacterController* G);
	// Apply one edit (already validated against the row). False: why not.
	bool Set(UOKCharacterController* G, const FString& Key, const TSharedPtr<FJsonValue>& Value, FString& Error);
	// Days in a birth month, the maker's own table (February is 29 there).
	int32 DaysInMonth(int32 Month);
}
