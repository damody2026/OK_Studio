#include "OKReaderCharaInfo.h"

#include "OKCharacterController.h"
#include "OKReaderText.h"
#include "Components/EditableTextBox.h"

namespace
{
using FObject = TSharedPtr<FJsonObject>;

// A row the page items and the MCP both understand: see OKCharacterMCPRegistry::Validate for what each kind accepts.
FObject Base(const FString& Key, const FString& LabelId, bool bSupported)
{
	auto P = MakeShared<FJsonObject>();
	P->SetStringField(TEXT("key"), Key);
	P->SetStringField(TEXT("label"), OKReaderT(LabelId));
	P->SetStringField(TEXT("category"), TEXT("chara"));
	P->SetBoolField(TEXT("supported"), bSupported);
	P->SetBoolField(TEXT("requires_apply"), false);
	return P;
}

FObject Text(const FString& Key, const FString& LabelId, const FString& Value, bool bSupported)
{
	auto P = Base(Key, LabelId, bSupported);
	P->SetStringField(TEXT("kind"), TEXT("text"));
	P->SetStringField(TEXT("value"), Value);
	return P;
}

// A choice whose value is the number written to the card, spelled as a string: the page item's dropdown reads
// {value,label} as strings and sends the value back as one, and Validate refuses anything outside `choices`.
FObject Choice(const FString& Key, const FString& LabelId, int32 Value, const TArray<TPair<int32, FString>>& Options, bool bSupported)
{
	auto P = Base(Key, LabelId, bSupported);
	P->SetStringField(TEXT("kind"), TEXT("choice"));
	P->SetStringField(TEXT("value"), FString::FromInt(Value));
	TArray<TSharedPtr<FJsonValue>> List, Values;
	for (const TPair<int32, FString>& O : Options)
	{
		auto Item = MakeShared<FJsonObject>();
		Item->SetStringField(TEXT("value"), FString::FromInt(O.Key));
		Item->SetStringField(TEXT("label"), O.Value);
		List.Add(MakeShared<FJsonValueObject>(Item));
		Values.Add(MakeShared<FJsonValueString>(FString::FromInt(O.Key)));
	}
	P->SetArrayField(TEXT("options"), List);
	P->SetArrayField(TEXT("choices"), Values);
	return P;
}

FObject Number(const FString& Key, const FString& LabelId, double Value, double Min, double Max, double Default, int32 Decimals, bool bSupported)
{
	auto P = Base(Key, LabelId, bSupported);
	P->SetStringField(TEXT("kind"), TEXT("number"));
	P->SetNumberField(TEXT("value"), Value);
	P->SetNumberField(TEXT("min"), Min);
	P->SetNumberField(TEXT("max"), Max);
	P->SetNumberField(TEXT("limit_min"), Min);
	P->SetNumberField(TEXT("limit_max"), Max);
	P->SetNumberField(TEXT("default"), Default);
	P->SetNumberField(TEXT("decimals"), Decimals);
	return P;
}

// The 40 heroine voices are this project's own names for personality 0..39 (reader.voice.cNN, already used by the
// speech panel). A male card's personality numbering is the game's own and we have no names for it, so there the
// row is a plain number instead of a made-up list.
TArray<TPair<int32, FString>> PersonalityOptions()
{
	TArray<TPair<int32, FString>> Out;
	for (int32 I = 0; I < 40; ++I)
	{
		Out.Emplace(I, UOKCharacterController::HeroineVoiceLabel(I));
	}
	return Out;
}

TArray<TPair<int32, FString>> BloodOptions()
{
	// ChaFileDefine.GetBloodTypeStr's own order when the game's text table is absent: Ａ, Ｂ, Ｏ, ＡＢ.
	return { {0, TEXT("A")}, {1, TEXT("B")}, {2, TEXT("O")}, {3, TEXT("AB")} };
}

TArray<TPair<int32, FString>> MonthOptions()
{
	TArray<TPair<int32, FString>> Out;
	for (int32 M = 1; M <= 12; ++M)
	{
		Out.Emplace(M, OKReaderMsg(TEXT("reader.chara.month_n"), OKReaderArgs(TEXT("n"), M)));
	}
	return Out;
}

TArray<TPair<int32, FString>> DayOptions(int32 Month)
{
	TArray<TPair<int32, FString>> Out;
	for (int32 D = 1; D <= OKReaderCharaInfo::DaysInMonth(Month); ++D)
	{
		Out.Emplace(D, OKReaderMsg(TEXT("reader.chara.day_n"), OKReaderArgs(TEXT("n"), D)));
	}
	return Out;
}

bool CardOpen(UOKCharacterController* G)
{
	return G && G->Entries.IsValidIndex(G->SelectedIndex);
}
}

int32 OKReaderCharaInfo::DaysInMonth(int32 Month)
{
	static const int32 Days[12] = { 31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31 };
	return Days[FMath::Clamp(Month, 1, 12) - 1];
}

bool OKReaderCharaInfo::IsKey(const FString& Key)
{
	return Key.StartsWith(TEXT("chara."));
}

TArray<TSharedPtr<FJsonValue>> OKReaderCharaInfo::Rows(UOKCharacterController* G)
{
	TArray<TSharedPtr<FJsonValue>> Rows;
	if (!G)
	{
		return Rows;
	}
	const bool bOpen = CardOpen(G);
	const FKKCharacterFile& C = G->Selected;
	auto Add = [&Rows](FObject P) { Rows.Add(MakeShared<FJsonValueObject>(P)); };

	Add(Text(TEXT("chara.lastname"), TEXT("reader.chara.lastname"), C.LastName, bOpen));
	Add(Text(TEXT("chara.firstname"), TEXT("reader.chara.firstname"), C.FirstName, bOpen));
	Add(Text(TEXT("chara.nickname"), TEXT("reader.chara.nickname"), C.Nickname, bOpen));

	if (C.Sex == 1)
	{
		Add(Choice(TEXT("chara.personality"), TEXT("reader.chara.personality"), C.Personality, PersonalityOptions(), bOpen));
	}
	else
	{
		auto P = Number(TEXT("chara.personality"), TEXT("reader.chara.personality"), C.Personality, 0, 39, 0, 0, bOpen);
		P->SetStringField(TEXT("note"), OKReaderT(TEXT("reader.chara.personality_male_note")));
		Add(P);
	}

	// A field the card did not carry is read as -1 and is not written back; the row then says it is not there instead
	// of offering an edit that would add a parameter the game never wrote.
	auto Carried = [bOpen](int32 Value) { return bOpen && Value >= 0; };
	{
		auto P = Choice(TEXT("chara.bloodType"), TEXT("reader.chara.blood_type"), FMath::Max(C.BloodType, 0), BloodOptions(), Carried(C.BloodType));
		if (bOpen && C.BloodType < 0) P->SetStringField(TEXT("unsupported_reason"), OKReaderT(TEXT("reader.chara.absent")));
		Add(P);
	}
	{
		auto P = Choice(TEXT("chara.birthMonth"), TEXT("reader.chara.birth_month"), FMath::Clamp(C.BirthMonth, 1, 12), MonthOptions(), Carried(C.BirthMonth));
		if (bOpen && C.BirthMonth < 0) P->SetStringField(TEXT("unsupported_reason"), OKReaderT(TEXT("reader.chara.absent")));
		Add(P);
	}
	{
		// The day list follows the month, as it does in the maker: a 31st disappears when the month becomes April.
		const int32 Month = FMath::Clamp(C.BirthMonth, 1, 12);
		auto P = Choice(TEXT("chara.birthDay"), TEXT("reader.chara.birth_day"), FMath::Clamp(C.BirthDay, 1, DaysInMonth(Month)), DayOptions(Month), Carried(C.BirthDay));
		if (bOpen && C.BirthDay < 0) P->SetStringField(TEXT("unsupported_reason"), OKReaderT(TEXT("reader.chara.absent")));
		Add(P);
	}
	{
		// The number the card stores. The maker shows a name for it from the game's club table, which the reader does
		// not read; the note says so rather than listing clubs we would have to invent.
		auto P = Number(TEXT("chara.club"), TEXT("reader.chara.club"), FMath::Max(C.Club, 0), 0, 255, 0, 0, Carried(C.Club));
		P->SetStringField(TEXT("note"), OKReaderT(TEXT("reader.chara.club_note")));
		if (bOpen && C.Club < 0) P->SetStringField(TEXT("unsupported_reason"), OKReaderT(TEXT("reader.chara.absent")));
		Add(P);
	}
	{
		auto P = Number(TEXT("chara.voiceRate"), TEXT("reader.chara.voice_rate"), C.VoiceRate, 0, 1, .5, 2, bOpen);
		P->SetNumberField(TEXT("display_scale"), 100);
		P->SetStringField(TEXT("unit"), TEXT("%"));
		Add(P);
	}
	return Rows;
}

bool OKReaderCharaInfo::Set(UOKCharacterController* G, const FString& Key, const TSharedPtr<FJsonValue>& Value, FString& Error)
{
	if (!CardOpen(G) || !Value.IsValid())
	{
		Error = TEXT("no card open");
		return false;
	}
	FKKCharacterFile& C = G->Selected;
	// Say which field this edit touched. The writer writes only the marked ones, so a value that is wrong in memory
	// (2026-12-18: voiceRate read back as 0 on one OK card) cannot overwrite what the card carries.
	auto Mark=[&C](EKKParameterEdit Bit){C.EditedParameters |= int32(Bit);};
	const FString Field = Key.Mid(6);
	FString Str;
	Value->TryGetString(Str);
	const int32 Int = FCString::Atoi(*Str);

	if (Field == TEXT("lastname")) C.LastName = Str;
	else if (Field == TEXT("firstname")) C.FirstName = Str;
	else if (Field == TEXT("nickname"))
	{
		C.Nickname = Str;
		// The gallery's own nickname box is what 另存 reads on that path; keep the two from disagreeing.
		if (G->NicknameBox && G->NicknameBox->GetText().ToString() != Str) G->NicknameBox->SetText(FText::FromString(Str));
	}
	else if (Field == TEXT("personality"))
	{
		C.Personality = C.Sex == 1 ? Int : int32(Value->AsNumber());
		// Her voice follows her personality in the game; the speech panel picks it from the card on load, so point it
		// at the new one now instead of waiting for the next open.
		G->SyncSpeechVoiceToCard();
		Mark(EKKParameterEdit::Personality);
	}
	else if (Field == TEXT("bloodType")) { C.BloodType = Int; Mark(EKKParameterEdit::BloodType); }
	else if (Field == TEXT("birthMonth"))
	{
		C.BirthMonth = FMath::Clamp(Int, 1, 12);
		// 31 February is not a date the maker can produce either: the day list shortens and the day follows it.
		C.BirthDay = FMath::Clamp(C.BirthDay, 1, DaysInMonth(C.BirthMonth));
		// The day moved with the month, so it is an edit too, even though nobody asked for it directly.
		Mark(EKKParameterEdit::BirthMonth); Mark(EKKParameterEdit::BirthDay);
	}
	else if (Field == TEXT("birthDay")) { C.BirthDay = FMath::Clamp(Int, 1, DaysInMonth(FMath::Clamp(C.BirthMonth, 1, 12))); Mark(EKKParameterEdit::BirthDay); }
	else if (Field == TEXT("club")) { C.Club = FMath::Clamp(int32(Value->AsNumber()), 0, 255); Mark(EKKParameterEdit::Club); }
	else if (Field == TEXT("voiceRate")) { C.VoiceRate = FMath::Clamp(float(Value->AsNumber()), 0.f, 1.f); Mark(EKKParameterEdit::VoiceRate); }
	else
	{
		Error = TEXT("unknown character field: ") + Field;
		return false;
	}
	return true;
}
