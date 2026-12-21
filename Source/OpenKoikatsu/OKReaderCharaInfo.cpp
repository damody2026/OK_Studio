#include "OKReaderCharaInfo.h"

#include "OKCharacterController.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"
#include "KKGameRoot.h"
#include "HAL/FileManager.h"
#include "Components/EditableTextBox.h"
#include "Containers/StringConv.h"

namespace
{
using FObject = TSharedPtr<FJsonObject>;

bool ShowKksAddonInterest(const UOKCharacterController& G)
{
	const FString Root=G.OpenedGameRoot.IsEmpty()?UKKGameRoot::UserOrDefaultRoot():G.OpenedGameRoot;
	if(Root.IsEmpty())return true;
	IFileManager& Files=IFileManager::Get();
	// A full KKS installation exposes the add01 manifest. A standalone card or resource subset has no manifest inventory.
	const bool bFullInstall=Files.FileExists(*(Root/TEXT("KoikatsuSunshine.exe")))||Files.FileExists(*(Root/TEXT("KoikatuSunshine.exe")));
	return !bFullInstall||Files.FileExists(*(Root/TEXT("abdata/add01")));
}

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

FObject Flag(const FString& Field,const FString& LabelId,bool bValue,bool bSupported)
{
	auto P=Base(TEXT("chara.")+Field,LabelId,bSupported);
	P->SetStringField(TEXT("kind"),TEXT("bool"));
	P->SetBoolField(TEXT("value"),bValue);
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

int32 OKReaderCharaInfo::TextLimit(const UOKCharacterController* G,const FString& Key)
{
	if(!G||!OKReaderUi::Active().Style.bMakerLayout)return 0;
	const EKKCardKind Kind=G->Selected.Header.Kind;
	if(Kind!=EKKCardKind::KK&&Kind!=EKKCardKind::KKS)return 0;
	// CustomInputNameWindow and CustomInputNickNameWindow bind Unity InputFields in the Maker scene.
	if(Key==TEXT("chara.lastname")||Key==TEXT("chara.firstname"))return 8;
	if(Key==TEXT("chara.nickname"))return Kind==EKKCardKind::KK?6:8;
	return 0;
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
	const bool bMaker=OKReaderUi::Active().Style.bMakerLayout;
	const bool bFemale=C.Sex==1;
	auto Add = [&Rows](FObject P) { Rows.Add(MakeShared<FJsonValueObject>(P)); };

	auto AddFemaleOption=[&](FObject P)
	{
		if(bMaker&&!bFemale)P->SetBoolField(TEXT("visible"),false);
		Add(P);
	};
	for(const auto& Entry:{TPair<const TCHAR*,FString>(TEXT("lastname"),C.LastName),
		{TEXT("firstname"),C.FirstName},{TEXT("nickname"),C.Nickname}})
	{
		const FString Key=FString(TEXT("chara."))+Entry.Key;
		auto P=Text(Key,FString(TEXT("reader."))+Key,Entry.Value,bOpen);
		if(const int32 Limit=TextLimit(G,Key);Limit>0)P->SetNumberField(TEXT("max_length"),Limit);
		if(Key==TEXT("chara.nickname"))AddFemaleOption(P);
		else Add(P);
	}

	if (C.Sex == 1)
	{
		auto Options=bMaker&&!G->MakerPersonalityOptions.IsEmpty()?G->MakerPersonalityOptions:PersonalityOptions();
		if(!Options.ContainsByPredicate([&](const auto& Choice){return Choice.Key==C.Personality;}))
			Options.Emplace(C.Personality,FString::Printf(TEXT("#%d"),C.Personality));
		Add(Choice(TEXT("chara.personality"), TEXT("reader.chara.personality"), C.Personality, Options, bOpen));
	}
	else
	{
		auto P = Number(TEXT("chara.personality"), TEXT("reader.chara.personality"), C.Personality, 0, 39, 0, 0, bOpen);
		P->SetStringField(TEXT("note"), OKReaderT(TEXT("reader.chara.personality_male_note")));
		AddFemaleOption(P);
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
		TArray<TPair<int32,FString>> Options=G->MakerClubOptions;
		if(bMaker&&bFemale&&!Options.IsEmpty())
		{
			if(!Options.ContainsByPredicate([&](const auto& Choice){return Choice.Key==C.Club;}))
				Options.Emplace(C.Club,FString::Printf(TEXT("#%d"),C.Club));
			Add(Choice(TEXT("chara.club"),TEXT("reader.chara.club"),C.Club,Options,Carried(C.Club)));
		}
		else
		{
			auto P = Number(TEXT("chara.club"), TEXT("reader.chara.club"), FMath::Max(C.Club, 0), 0, 255, 0, 0, Carried(C.Club));
			P->SetStringField(TEXT("note"), OKReaderT(TEXT("reader.chara.club_note")));
			if (bOpen && C.Club < 0) P->SetStringField(TEXT("unsupported_reason"), OKReaderT(TEXT("reader.chara.absent")));
			if(bMaker)P->SetBoolField(TEXT("visible"),false);
			Add(P);
		}
	}
	{
		auto P = Number(TEXT("chara.voiceRate"), TEXT("reader.chara.voice_rate"), C.VoiceRate, 0, 1, .5, 2, bOpen);
		P->SetNumberField(TEXT("display_scale"), 100);
		P->SetStringField(TEXT("unit"), TEXT("%"));
		AddFemaleOption(P);
	}
	for(const TCHAR* Name:{TEXT("aggressive"),TEXT("diligence"),TEXT("kindness")})
	{
		const int32* Value=C.MakerNumbers.Find(Name);
		Add(Number(FString(TEXT("chara."))+Name,FString(TEXT("reader.chara."))+Name,Value?*Value:0,-5,5,0,0,bOpen&&!bFemale&&Value));
	}
	const int32* WeakPoint=C.MakerNumbers.Find(TEXT("weakPoint"));
	TArray<TPair<int32,FString>> WeakPoints;
	for(int32 I=-1;I<=5;++I)
		WeakPoints.Emplace(I,OKReaderT(*FString::Printf(TEXT("reader.chara.weak_point_%d"),I+1)));
	Add(Choice(TEXT("chara.weakPoint"),TEXT("reader.chara.weak_point"),WeakPoint?*WeakPoint:-1,WeakPoints,bOpen&&bFemale&&WeakPoint));
	auto AddFlags=[&](const TCHAR* Group,std::initializer_list<const TCHAR*> Fields)
	{
		for(const TCHAR* Field:Fields)
		{
			const FString Key=FString(Group)+TEXT(".")+Field;
			const bool* Value=C.MakerFlags.Find(Key);
			Add(Flag(Key,FString(TEXT("reader.chara."))+Field,Value&&*Value,bOpen&&bFemale&&Value));
		}
	};
	AddFlags(TEXT("denial"),{TEXT("kiss"),TEXT("aibu"),TEXT("anal"),TEXT("massage"),TEXT("notCondom")});
	AddFlags(TEXT("awnser"),{TEXT("animal"),TEXT("eat"),TEXT("cook"),TEXT("exercise"),TEXT("study"),TEXT("fashionable"),TEXT("blackCoffee"),TEXT("spicy"),TEXT("sweet")});
	AddFlags(TEXT("attribute"),{TEXT("hinnyo"),TEXT("harapeko"),TEXT("donkan"),TEXT("choroi"),TEXT("bitch"),TEXT("mutturi"),
		TEXT("dokusyo"),TEXT("ongaku"),TEXT("kappatu"),TEXT("ukemi"),TEXT("friendly"),TEXT("kireizuki"),TEXT("taida"),
		TEXT("sinsyutu"),TEXT("hitori"),TEXT("undo"),TEXT("majime"),TEXT("likeGirls"),TEXT("okute"),TEXT("active"),TEXT("info"),
		TEXT("love"),TEXT("talk"),TEXT("nakama"),TEXT("nonbiri"),TEXT("lonely")});
	const bool bAddonInterest=C.Header.Kind!=EKKCardKind::KKS||ShowKksAddonInterest(*G);
	const int32 ShownInterestCount=bAddonInterest?5:4;
	bool bFreeInterestSlot=false;
	for(int32 Value:C.MakerInterests)bFreeInterestSlot|=Value==INDEX_NONE||(!bAddonInterest&&Value==4);
	for(int32 I=0;I<5;++I)
	{
		const bool bOn=C.MakerInterests.Contains(I);
		auto P=Flag(FString::Printf(TEXT("interest.%d"),I),FString::Printf(TEXT("reader.chara.interest_%d"),I),
			bOn,bOpen&&bFemale&&C.Header.Kind==EKKCardKind::KKS&&I<ShownInterestCount&&(bOn||bFreeInterestSlot));
		if(I>=ShownInterestCount)P->SetBoolField(TEXT("visible"),false);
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
	if(const int32 Limit=TextLimit(G,Key);Limit>0&&Str.Len()>Limit)
	{
		const bool bSplitPair=sizeof(TCHAR)==2&&StringConv::IsHighSurrogate(Str[Limit-1]);
		Str.LeftInline(bSplitPair?Limit-1:Limit);
	}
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
		// CvsChara selects the first entry when the old day falls outside the new list.
		if(C.BirthDay<1||C.BirthDay>DaysInMonth(C.BirthMonth))C.BirthDay=1;
		// The day moved with the month, so it is an edit too, even though nobody asked for it directly.
		Mark(EKKParameterEdit::BirthMonth); Mark(EKKParameterEdit::BirthDay);
	}
	else if (Field == TEXT("birthDay")) { C.BirthDay = FMath::Clamp(Int, 1, DaysInMonth(FMath::Clamp(C.BirthMonth, 1, 12))); Mark(EKKParameterEdit::BirthDay); }
	else if (Field == TEXT("club")) { C.Club = FMath::Clamp(Value->Type==EJson::String?Int:int32(Value->AsNumber()), 0, 255); Mark(EKKParameterEdit::Club); }
	else if (Field == TEXT("voiceRate")) { C.VoiceRate = FMath::Clamp(float(Value->AsNumber()), 0.f, 1.f); Mark(EKKParameterEdit::VoiceRate); }
	else if(int32* Number=C.MakerNumbers.Find(Field))
	{
		*Number=Field==TEXT("weakPoint")?Int:FMath::RoundToInt32(Value->AsNumber());
		C.EditedMakerFields.Add(Field);
	}
	else if(bool* FlagValue=C.MakerFlags.Find(Field))
	{
		if(!Value->TryGetBool(*FlagValue)){Error=TEXT("Expected a boolean maker setting");return false;}
		C.EditedMakerFields.Add(Field);
	}
	else if(Field.StartsWith(TEXT("interest.")))
	{
		int32 Interest=INDEX_NONE;
		bool bOn=false;
		const int32 ShownInterestCount=ShowKksAddonInterest(*G)?5:4;
		if(C.Header.Kind!=EKKCardKind::KKS||!LexTryParseString(Interest,*Field.RightChop(9))||Interest<0||Interest>=ShownInterestCount||!Value->TryGetBool(bOn))
		{
			Error=TEXT("Unknown interest setting");
			return false;
		}
		const int32 Existing=C.MakerInterests.IndexOfByKey(Interest);
		if(bOn==(Existing!=INDEX_NONE))return true;
		const int32 Slot=bOn?C.MakerInterests.IndexOfByPredicate([ShownInterestCount](int32 Value){return Value==INDEX_NONE||(ShownInterestCount==4&&Value==4);}):Existing;
		if(Slot==INDEX_NONE){Error=OKReaderT(TEXT("reader.chara.interest_limit"));return false;}
		C.MakerInterests[Slot]=bOn?Interest:INDEX_NONE;
		C.bMakerInterestsEdited=true;
	}
	else
	{
		Error = TEXT("unknown character field: ") + Field;
		return false;
	}
	return true;
}
