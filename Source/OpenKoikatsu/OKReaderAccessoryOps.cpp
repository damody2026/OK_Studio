#include "OKReaderAccessoryOps.h"

#include "OKCharacterController.h"
#include "OKCharacterMCPRegistry.h"
#include "OKReaderText.h"
#include "KKCardWriter.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"

namespace
{
using FObject = TSharedPtr<FJsonObject>;

// The maker's own three tables (CustomAcsMoveWindow): position, rotation, scale.
const double StepTable[3][3] = { { 0.1, 1., 10. }, { 1., 5., 10. }, { 0.01, 0.1, 1. } };
// Which of the three each kind is set to. An editor preference, like the maker's customSettingSave: not card data,
// so it is not saved into the card and it survives switching slots.
int32 StepIndex[3] = { 0, 0, 0 };
// Which slot and which outfit the slot operations take from. The reader's own choice, like the step sizes: not card
// data, so it is not saved into the card and switching slots keeps it.
int32 SourceSlot = 0;
int32 SourceOutfit = 0;
// The clipboard: one correction group's position, rotation and scale (CustomBase.vecAcsClipBord).
bool bClipboardFilled = false;
double Clipboard[3][3] = { { 0, 0, 0 }, { 0, 0, 0 }, { 1, 1, 1 } };

const TCHAR* KindName(int32 Kind) { return Kind == 0 ? TEXT("pos") : Kind == 1 ? TEXT("rot") : TEXT("scl"); }
double DefaultOf(int32 Kind) { return Kind == 2 ? 1. : 0.; }

// `accessory.parts.<slot>.addMove.2.<group*3+kind>.<axis>` -- the key ok-extract's properties.rs flattens the
// two-by-three array of vectors to.
FString MoveKey(int32 Slot, int32 Group, int32 Kind, int32 Axis)
{
	return FString::Printf(TEXT("accessory.parts.%d.addMove.2.%d.%d"), Slot, Group * 3 + Kind, Axis);
}

FString ParentKeyOf(int32 Slot) { return FString::Printf(TEXT("accessory.parts.%d.parentKey"), Slot); }

TMap<FString, FObject> AccessoryRegistryRows(UOKCharacterController* G)
{
	TMap<FString, FObject> Out;
	for (const TSharedPtr<FJsonValue>& V : OKCharacterMCPRegistry::Parameters(G))
	{
		if (const FObject P = V.IsValid() ? V->AsObject() : nullptr)
		{
			FString K;
			if (P->TryGetStringField(TEXT("key"), K)) Out.Add(K, P);
		}
	}
	return Out;
}

// One edit, written the way every other edit is: through SetParameters, so it is validated and staged for 套用.
bool Write(UOKCharacterController* G, const TArray<TPair<FString, TSharedPtr<FJsonValue>>>& Edits, FString& Error)
{
	if (Edits.IsEmpty()) { Error = TEXT("nothing to write"); return false; }
	TArray<TSharedPtr<FJsonValue>> Edited;
	for (const auto& E : Edits)
	{
		auto O = MakeShared<FJsonObject>();
		O->SetStringField(TEXT("key"), E.Key);
		O->SetField(TEXT("value"), E.Value);
		Edited.Add(MakeShared<FJsonValueObject>(O));
	}
	return OKCharacterMCPRegistry::SetParameters(G, Edited, Error);
}

double Current(const TMap<FString, FObject>& All, const FString& Key, double Fallback)
{
	if (const FObject* P = All.Find(Key))
	{
		double V = 0;
		if ((*P)->TryGetNumberField(TEXT("value"), V)) return V;
	}
	return Fallback;
}

// `acc.move.<group>.<kind>.<axis>.<plus|minus>` 等。Returns false when the name is not of this shape.
bool ParseMove(const FString& Action, int32& Group, FString& Rest)
{
	TArray<FString> Parts;
	Action.ParseIntoArray(Parts, TEXT("."));
	if (Parts.Num() < 4 || Parts[0] != TEXT("acc") || Parts[1] != TEXT("move")) return false;
	Group = FCString::Atoi(*Parts[2]);
	if (Group < 0 || Group > 1) return false;
	Rest = FString::Join(TArray<FString>(Parts.GetData() + 3, Parts.Num() - 3), TEXT("."));
	return true;
}
}

double OKReaderAccessoryOps::Step(int32 Kind)
{
	Kind = FMath::Clamp(Kind, 0, 2);
	return StepTable[Kind][FMath::Clamp(StepIndex[Kind], 0, 2)];
}

FString OKReaderAccessoryOps::ReverseParent(const FString& Key)
{
	// ChaAccessoryDefine.GetReverseParent's 18 pairs, both ways. `a_n_hair_pin` is the odd one out: its partner is
	// `a_n_hair_pin_R`, so it is not a plain `_L`／`_R` swap and a rule would get it wrong.
	static const TMap<FString, FString> Pairs = {
		{ TEXT("a_n_hair_twin_L"), TEXT("a_n_hair_twin_R") }, { TEXT("a_n_hair_pin"), TEXT("a_n_hair_pin_R") },
		{ TEXT("a_n_earrings_L"), TEXT("a_n_earrings_R") }, { TEXT("a_n_nip_L"), TEXT("a_n_nip_R") },
		{ TEXT("a_n_back_L"), TEXT("a_n_back_R") }, { TEXT("a_n_waist_L"), TEXT("a_n_waist_R") },
		{ TEXT("a_n_leg_L"), TEXT("a_n_leg_R") }, { TEXT("a_n_knee_L"), TEXT("a_n_knee_R") },
		{ TEXT("a_n_ankle_L"), TEXT("a_n_ankle_R") }, { TEXT("a_n_heel_L"), TEXT("a_n_heel_R") },
		{ TEXT("a_n_shoulder_L"), TEXT("a_n_shoulder_R") }, { TEXT("a_n_elbo_L"), TEXT("a_n_elbo_R") },
		{ TEXT("a_n_arm_L"), TEXT("a_n_arm_R") }, { TEXT("a_n_wrist_L"), TEXT("a_n_wrist_R") },
		{ TEXT("a_n_hand_L"), TEXT("a_n_hand_R") }, { TEXT("a_n_ind_L"), TEXT("a_n_ind_R") },
		{ TEXT("a_n_mid_L"), TEXT("a_n_mid_R") }, { TEXT("a_n_ring_L"), TEXT("a_n_ring_R") },
	};
	if (const FString* Found = Pairs.Find(Key)) return *Found;
	for (const TPair<FString, FString>& P : Pairs) if (P.Value == Key) return P.Key;
	return FString();
}

bool OKReaderAccessoryOps::IsAction(const FString& Action)
{
	return Action.StartsWith(TEXT("acc."));
}

bool OKReaderAccessoryOps::IsStepKey(const FString& Key)
{
	return Key.StartsWith(TEXT("acc_step.")) || Key.StartsWith(TEXT("acc_source."));
}

bool OKReaderAccessoryOps::SetStep(const FString& Key, const TSharedPtr<FJsonValue>& Value, FString& Error)
{
	if (Key == TEXT("acc_source.slot") || Key == TEXT("acc_source.outfit"))
	{
		double Number = 0;
		if (!Value.IsValid() || !Value->TryGetNumber(Number) || Number < 0 || Number != FMath::TruncToDouble(Number))
		{
			Error = TEXT("the source is a whole slot or outfit number");
			return false;
		}
		(Key.EndsWith(TEXT("slot")) ? SourceSlot : SourceOutfit) = int32(Number);
		return true;
	}
	// After "acc_step.": pos, rot or scl.
	const FString Kind = Key.Mid(9);
	const int32 Which = Kind == TEXT("pos") ? 0 : Kind == TEXT("rot") ? 1 : Kind == TEXT("scl") ? 2 : -1;
	if (Which < 0) { Error = TEXT("unknown step kind: ") + Kind; return false; }
	FString Str;
	if (!Value.IsValid() || !Value->TryGetString(Str)) { Error = TEXT("step wants one of the three sizes"); return false; }
	for (int32 I = 0; I < 3; ++I)
	{
		if (FMath::IsNearlyEqual(FCString::Atod(*Str), StepTable[Which][I], 1e-9)) { StepIndex[Which] = I; return true; }
	}
	Error = TEXT("not one of this kind's three step sizes: ") + Str;
	return false;
}

TArray<TSharedPtr<FJsonValue>> OKReaderAccessoryOps::Rows(UOKCharacterController* G)
{
	TArray<TSharedPtr<FJsonValue>> Out;
	for (int32 Kind = 0; Kind < 3; ++Kind)
	{
		auto P = MakeShared<FJsonObject>();
		P->SetStringField(TEXT("key"), FString(TEXT("acc_step.")) + KindName(Kind));
		// The ids are written out, not built from pieces: the text-table check reads them out of the source, and a
		// concatenated id is one it cannot see (Docs/READER_I18N.md).
		P->SetStringField(TEXT("label"), OKReaderT(Kind == 0 ? TEXT("reader.acc.step_pos") : Kind == 1 ? TEXT("reader.acc.step_rot") : TEXT("reader.acc.step_scl")));
		P->SetStringField(TEXT("kind"), TEXT("choice"));
		P->SetStringField(TEXT("category"), TEXT("accessory"));
		P->SetBoolField(TEXT("supported"), true);
		P->SetBoolField(TEXT("requires_apply"), false);
		P->SetStringField(TEXT("value"), FString::SanitizeFloat(Step(Kind)));
		TArray<TSharedPtr<FJsonValue>> Options, Choices;
		for (int32 I = 0; I < 3; ++I)
		{
			const FString V = FString::SanitizeFloat(StepTable[Kind][I]);
			auto Item = MakeShared<FJsonObject>();
			Item->SetStringField(TEXT("value"), V);
			Item->SetStringField(TEXT("label"), V);
			Options.Add(MakeShared<FJsonValueObject>(Item));
			Choices.Add(MakeShared<FJsonValueString>(V));
		}
		P->SetArrayField(TEXT("options"), Options);
		P->SetArrayField(TEXT("choices"), Choices);
		Out.Add(MakeShared<FJsonValueObject>(P));
	}
	// The slot operations' source slot and source outfit.
	{
		auto P = MakeShared<FJsonObject>();
		P->SetStringField(TEXT("key"), TEXT("acc_source.slot"));
		P->SetStringField(TEXT("label"), OKReaderT(TEXT("reader.acc.source_slot")));
		P->SetStringField(TEXT("kind"), TEXT("number"));
		P->SetStringField(TEXT("category"), TEXT("accessory"));
		P->SetBoolField(TEXT("supported"), true);
		P->SetBoolField(TEXT("requires_apply"), false);
		P->SetBoolField(TEXT("integer"), true);
		P->SetNumberField(TEXT("value"), SourceSlot);
		P->SetNumberField(TEXT("min"), 0);
		P->SetNumberField(TEXT("max"), 20 + 4095);
		P->SetNumberField(TEXT("decimals"), 0);
		P->SetNumberField(TEXT("step"), 1);
		Out.Add(MakeShared<FJsonValueObject>(P));
	}
	{
		auto P = MakeShared<FJsonObject>();
		P->SetStringField(TEXT("key"), TEXT("acc_source.outfit"));
		P->SetStringField(TEXT("label"), OKReaderT(TEXT("reader.acc.source_outfit")));
		P->SetStringField(TEXT("kind"), TEXT("number"));
		P->SetStringField(TEXT("category"), TEXT("accessory"));
		P->SetBoolField(TEXT("supported"), true);
		P->SetBoolField(TEXT("requires_apply"), false);
		P->SetBoolField(TEXT("integer"), true);
		P->SetNumberField(TEXT("value"), SourceOutfit);
		P->SetNumberField(TEXT("min"), 0);
		P->SetNumberField(TEXT("max"), FMath::Max(0, G ? G->Selected.Outfits.Num() - 1 : 0));
		P->SetNumberField(TEXT("decimals"), 0);
		P->SetNumberField(TEXT("step"), 1);
		Out.Add(MakeShared<FJsonValueObject>(P));
	}
	return Out;
}

bool OKReaderAccessoryOps::IsSlotAction(const FString& Action)
{
	return Action == TEXT("acc.slot.copy") || Action == TEXT("acc.slot.swap") || Action == TEXT("acc.slot.clear")
		|| Action == TEXT("acc.outfit.copy") || Action == TEXT("outfit.clothes.copy")
		|| Action == TEXT("outfit.clothes.copy_with_accessories") || Action == TEXT("outfit.add")
		|| Action == TEXT("outfit.write_coordinate_card");
}

bool OKReaderAccessoryOps::RunSlot(UOKCharacterController* G, const FString& Action, FString& Error)
{
	if (!G) { Error = TEXT("no reader"); return false; }
	const int32 Slot = G->AccessorySlot;
	if (Slot < 0) { Error = TEXT("no accessory slot chosen"); return false; }
	auto Op = [](const TCHAR* Name) { auto O = MakeShared<FJsonObject>(); O->SetStringField(TEXT("op"), Name); return O; };
	TSharedPtr<FJsonObject> O;
	if (Action == TEXT("acc.slot.copy") || Action == TEXT("acc.slot.swap"))
	{
		if (SourceSlot == Slot) { Error = OKReaderT(TEXT("reader.acc.same_slot")); return false; }
		O = Op(Action == TEXT("acc.slot.copy") ? TEXT("accessory_transfer") : TEXT("accessory_swap"));
		if (Action == TEXT("acc.slot.copy")) { O->SetNumberField(TEXT("from"), SourceSlot); O->SetNumberField(TEXT("to"), Slot); }
		else { O->SetNumberField(TEXT("a"), SourceSlot); O->SetNumberField(TEXT("b"), Slot); }
	}
	else if (Action == TEXT("acc.outfit.copy"))
	{
		if (SourceOutfit == G->OutfitIndex) { Error = OKReaderT(TEXT("reader.acc.same_outfit")); return false; }
		// The original copies the slots that are ticked; the reader copies the slot being edited, one at a time, so
		// the person sees each one land. The op takes a list either way.
		O = Op(TEXT("accessory_copy"));
		O->SetNumberField(TEXT("from_outfit"), SourceOutfit);
		TArray<TSharedPtr<FJsonValue>> Slots;
		Slots.Add(MakeShared<FJsonValueNumber>(Slot));
		O->SetArrayField(TEXT("slots"), Slots);
	}
	else if (Action == TEXT("acc.slot.clear"))
	{
		// Taking a slot off is `accessory_change` with no id (ok-extract writes type = 120, the original's "none").
		// The category still has to be named, and the one that is right is the slot's own: the card's `type`.
		const TMap<FString, FObject> All = AccessoryRegistryRows(G);
		const FString TypeKey = FString::Printf(TEXT("accessory.parts.%d.type"), Slot);
		const FObject* Row = All.Find(TypeKey);
		if (!Row) { Error = OKReaderMsg(TEXT("reader.acc.no_type_row"), OKReaderArgs(TEXT("key"), TypeKey)); return false; }
		double Type = 0;
		(*Row)->TryGetNumberField(TEXT("value"), Type);
		if (int32(Type) == 120) { Error = OKReaderT(TEXT("reader.acc.already_empty")); return false; }
		O = Op(TEXT("accessory_change"));
		O->SetNumberField(TEXT("slot"), Slot);
		O->SetNumberField(TEXT("category"), Type);
		O->SetField(TEXT("id"), MakeShared<FJsonValueNull>());
	}
	else if (Action == TEXT("outfit.clothes.copy") || Action == TEXT("outfit.clothes.copy_with_accessories"))
	{
		// Copying one outfit's clothes onto the one being edited (the original's 服裝複製 window). Not an op: it is
		// its own action on the card, because it replaces whole sections rather than fields.
		if (SourceOutfit == G->OutfitIndex) { Error = OKReaderT(TEXT("reader.acc.same_outfit")); return false; }
		TMap<FString, TSharedPtr<FJsonValue>> Fields;
		Fields.Add(TEXT("from"), MakeShared<FJsonValueNumber>(SourceOutfit));
		Fields.Add(TEXT("accessories"), MakeShared<FJsonValueBoolean>(Action.EndsWith(TEXT("accessories"))));
		const FString Refused = G->ApplyCardAction(TEXT("coordinate_copy"), {}, Fields);
		if (!Refused.IsEmpty()) { Error = Refused; return false; }
		return true;
	}
	else if (Action == TEXT("outfit.add"))
	{
		// A new outfit at the end, copied from the source outfit (MoreOutfits). Appended, never inserted: the outfit
		// number is part of the identity of MaterialEditor's and MoreAccessories' rows, so inserting would renumber
		// them onto the wrong clothes (coordinate_ops.rs says this at length).
		TMap<FString, TSharedPtr<FJsonValue>> Fields;
		Fields.Add(TEXT("from"), MakeShared<FJsonValueNumber>(SourceOutfit));
		const FString Refused = G->ApplyCardAction(TEXT("coordinate_add"), {}, Fields);
		if (!Refused.IsEmpty()) { Error = Refused; return false; }
		return true;
	}
	else if (Action == TEXT("outfit.write_coordinate_card"))
	{
		// The outfit written as a card the original game reads. Not the `.okclothes` export, which carries its own
		// resources: this is the original's own format, so it is the card plus this outfit's bytes and nothing else.
		if (!G->Entries.IsValidIndex(G->SelectedIndex)) { Error = OKReaderT(TEXT("reader.clothes.pick_card_first")); return false; }
		const FString Folder = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("UserData/coordinate"));
		IFileManager::Get().MakeDirectory(*Folder, true);
		const FString Out = Folder / FString::Printf(TEXT("%s_outfit%d.png"), *FPaths::GetBaseFilename(G->Entries[G->SelectedIndex].Path), G->OutfitIndex);
		FString Why;
		if (!UKKCardWriter::SaveCoordinateCard(G->Selected, G->OutfitIndex, FPaths::GetBaseFilename(Out), Out, Why))
		{
			Error = OKReaderMsg(TEXT("reader.acc.coordinate_card_failed"), OKReaderArgs(TEXT("why"), Why));
			return false;
		}
		G->AccessoryOpStatus = OKReaderMsg(TEXT("reader.acc.coordinate_card_written"), OKReaderArgs(TEXT("path"), Out));
		return true;
	}
	else { Error = TEXT("unknown accessory action: ") + Action; return false; }

	TArray<TSharedPtr<FJsonValue>> Ops;
	Ops.Add(MakeShared<FJsonValueObject>(O.ToSharedRef()));
	// One write on the card, like every other composite action: the card never stops half-copied.
	const FString Refused = G->ApplyPropertyOps(Ops);
	if (!Refused.IsEmpty()) { Error = Refused; return false; }
	return true;
}

bool OKReaderAccessoryOps::Run(UOKCharacterController* G, const FString& Action, FString& Error)
{
	if (!G) { Error = TEXT("no reader"); return false; }
	const int32 Slot = G->AccessorySlot;
	if (Slot < 0) { Error = TEXT("no accessory slot chosen"); return false; }
	const TMap<FString, FObject> All = AccessoryRegistryRows(G);
	auto Have = [&All](const FString& Key) { return All.Contains(Key); };

	if (IsSlotAction(Action)) return RunSlot(G, Action, Error);

	int32 Group = 0;
	FString Rest;
	if (ParseMove(Action, Group, Rest))
	{
		TArray<FString> Parts;
		Rest.ParseIntoArray(Parts, TEXT("."));
		// acc.move.<g>.reset -- the whole group back to 0／0／1 (btnAllReset).
		if (Parts.Num() == 1 && Parts[0] == TEXT("reset"))
		{
			TArray<TPair<FString, TSharedPtr<FJsonValue>>> Edits;
			for (int32 Kind = 0; Kind < 3; ++Kind)
				for (int32 Axis = 0; Axis < 3; ++Axis)
				{
					const FString Key = MoveKey(Slot, Group, Kind, Axis);
					if (Have(Key)) Edits.Emplace(Key, MakeShared<FJsonValueNumber>(DefaultOf(Kind)));
				}
			if (Edits.IsEmpty()) { Error = TEXT("this slot has no correction values"); return false; }
			return Write(G, Edits, Error);
		}
		// acc.move.<g>.copy／paste -- the three vectors of one group, kept across slots.
		if (Parts.Num() == 1 && Parts[0] == TEXT("copy"))
		{
			bool bAny = false;
			for (int32 Kind = 0; Kind < 3; ++Kind)
				for (int32 Axis = 0; Axis < 3; ++Axis)
				{
					const FString Key = MoveKey(Slot, Group, Kind, Axis);
					if (Have(Key)) { Clipboard[Kind][Axis] = Current(All, Key, DefaultOf(Kind)); bAny = true; }
				}
			if (!bAny) { Error = TEXT("this slot has no correction values"); return false; }
			bClipboardFilled = true;
			return true;
		}
		if (Parts.Num() == 1 && Parts[0] == TEXT("paste"))
		{
			if (!bClipboardFilled) { Error = TEXT("nothing copied yet"); return false; }
			TArray<TPair<FString, TSharedPtr<FJsonValue>>> Edits;
			for (int32 Kind = 0; Kind < 3; ++Kind)
				for (int32 Axis = 0; Axis < 3; ++Axis)
				{
					const FString Key = MoveKey(Slot, Group, Kind, Axis);
					if (Have(Key)) Edits.Emplace(Key, MakeShared<FJsonValueNumber>(Clipboard[Kind][Axis]));
				}
			if (Edits.IsEmpty()) { Error = TEXT("this slot has no correction values"); return false; }
			return Write(G, Edits, Error);
		}
		// acc.move.<g>.<kind>.reset ／ acc.move.<g>.<kind>.<axis>.<plus|minus>
		const int32 Kind = Parts.Num() >= 1 ? (Parts[0] == TEXT("pos") ? 0 : Parts[0] == TEXT("rot") ? 1 : Parts[0] == TEXT("scl") ? 2 : -1) : -1;
		if (Kind < 0) { Error = TEXT("unknown accessory action: ") + Action; return false; }
		if (Parts.Num() == 2 && Parts[1] == TEXT("reset"))
		{
			TArray<TPair<FString, TSharedPtr<FJsonValue>>> Edits;
			for (int32 Axis = 0; Axis < 3; ++Axis)
			{
				const FString Key = MoveKey(Slot, Group, Kind, Axis);
				if (Have(Key)) Edits.Emplace(Key, MakeShared<FJsonValueNumber>(DefaultOf(Kind)));
			}
			if (Edits.IsEmpty()) { Error = TEXT("this slot has no correction values"); return false; }
			return Write(G, Edits, Error);
		}
		if (Parts.Num() == 3)
		{
			const int32 Axis = Parts[1] == TEXT("x") ? 0 : Parts[1] == TEXT("y") ? 1 : Parts[1] == TEXT("z") ? 2 : FCString::Atoi(*Parts[1]);
			if (Axis < 0 || Axis > 2) { Error = TEXT("axis must be x, y or z"); return false; }
			const bool bPlus = Parts[2] == TEXT("plus") || Parts[2] == TEXT("+");
			if (!bPlus && Parts[2] != TEXT("minus") && Parts[2] != TEXT("-")) { Error = TEXT("direction must be plus or minus"); return false; }
			const FString Key = MoveKey(Slot, Group, Kind, Axis);
			if (!Have(Key)) { Error = TEXT("this slot has no ") + Key; return false; }
			// Rounding and the rotation's wrap are the row's own (properties.rs range metadata), applied by
			// SetParameters -- 359.6 + 1 becomes 0.6 there, not here.
			const double Now = Current(All, Key, DefaultOf(Kind));
			const double Next = Now + (bPlus ? 1. : -1.) * Step(Kind);
			return Write(G, { { Key, MakeShared<FJsonValueNumber>(Next) } }, Error);
		}
		// acc.move.<g>.reset handled above; anything else is a name we do not know.
		Error = TEXT("unknown accessory action: ") + Action;
		return false;
	}

	if (Action == TEXT("acc.parent.init"))
	{
		// The maker's 父骨初期化 puts the key back to "", which means "whatever the item itself says" -- not a bone
		// name of our choosing (CLOTHES §10.3: "" is the material's own default, not an invalid value).
		const FString Key = ParentKeyOf(Slot);
		if (!Have(Key)) { Error = TEXT("this slot has no parent bone"); return false; }
		return Write(G, { { Key, MakeShared<FJsonValueString>(FString()) } }, Error);
	}
	if (Action == TEXT("acc.parent.reverse"))
	{
		const FString Key = ParentKeyOf(Slot);
		const FObject* P = All.Find(Key);
		if (!P) { Error = TEXT("this slot has no parent bone"); return false; }
		FString Now;
		(*P)->TryGetStringField(TEXT("value"), Now);
		const FString Other = ReverseParent(Now);
		if (Other.IsEmpty()) { Error = OKReaderMsg(TEXT("reader.acc.no_mirror"), OKReaderArgs(TEXT("parent"), Now)); return false; }
		return Write(G, { { Key, MakeShared<FJsonValueString>(Other) } }, Error);
	}
	if (Action == TEXT("acc.color.init"))
	{
		// 顏色初期化 wants the model's own default colours (GetAccessoryDefaultColor). The data side does not output
		// them yet (CLOTHES §10.3 marks it B: `model.accessories.n` needs `default_colors`), so rather than put back
		// white -- which is NOT the maker's answer for most items -- this says so instead of quietly doing the wrong
		// thing.
		Error = OKReaderT(TEXT("reader.acc.color_init_missing"));
		return false;
	}
	Error = TEXT("unknown accessory action: ") + Action;
	return false;
}
