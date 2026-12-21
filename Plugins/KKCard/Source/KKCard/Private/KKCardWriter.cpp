#include "KKCardWriter.h"
#include "KKCardReader.h"
#include "KKMsgpack.h"
#include "KKPng.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"

namespace
{
	TSharedPtr<FKKMsgValue> MakeInt(int32 V)
	{
		TSharedPtr<FKKMsgValue> N = MakeShared<FKKMsgValue>();
		N->Kind = EKKMsgKind::Int;
		N->i = V;
		return N;
	}

	TSharedPtr<FKKMsgValue> MakeStr(const FString& S)
	{
		TSharedPtr<FKKMsgValue> N = MakeShared<FKKMsgValue>();
		N->Kind = EKKMsgKind::String;
		N->s = S;
		return N;
	}

	void SetBodyPhysics(FKKMsgValue& Body,const FKKBody& Values){
  for(auto Pair:{TPair<const TCHAR*,float>(TEXT("bustSoftness"),Values.BustSoftness),TPair<const TCHAR*,float>(TEXT("bustWeight"),Values.BustWeight)}){
   auto Value=MakeShared<FKKMsgValue>();Value->Kind=EKKMsgKind::Float;Value->f=Pair.Value;Body.Map.Add(Pair.Key,Value);Body.MapKeys.AddUnique(Pair.Key);
  }
 }
 bool PackLstInfo(const TArray<FKKBlockInfo>& Blocks, const TArray<uint8>& OriginalTable, TArray<uint8>& Out, FString& Err)
	{
		FKKMsgValue Root;
		Root.Kind = EKKMsgKind::Map;
		if (OriginalTable.Num() > 0 && !UnpackMsgpackExact(OriginalTable.GetData(), OriginalTable.Num(), Root, Err)) return false;
		TMap<FString, TSharedPtr<FKKMsgValue>> OriginalItems;
		if (const FKKMsgValue* Lst = Root.Find(TEXT("lstInfo")))
		{
			for (const TSharedPtr<FKKMsgValue>& Item : Lst->Array)
				if (Item.IsValid()) if (const FKKMsgValue* Name = Item->Find(TEXT("name"))) OriginalItems.Add(Name->s, Item);
		}
		TSharedPtr<FKKMsgValue> List = MakeShared<FKKMsgValue>();
		List->Kind = EKKMsgKind::Array;
		for (const FKKBlockInfo& Block : Blocks)
		{
			TSharedPtr<FKKMsgValue> Item = MakeShared<FKKMsgValue>();
			if (const TSharedPtr<FKKMsgValue>* Existing = OriginalItems.Find(Block.Name)) *Item = *Existing->Get();
			Item->Kind = EKKMsgKind::Map;
			Item->Map.Add(TEXT("name"), MakeStr(Block.Name));
			Item->MapKeys.AddUnique(TEXT("name"));
			Item->Map.Add(TEXT("pos"), MakeInt(Block.Pos));
			Item->MapKeys.AddUnique(TEXT("pos"));
			Item->Map.Add(TEXT("size"), MakeInt(Block.Size));
			Item->MapKeys.AddUnique(TEXT("size"));
			List->Array.Add(Item);
		}
		Root.Map.Add(TEXT("lstInfo"), List);
		Root.MapKeys.AddUnique(TEXT("lstInfo"));
		return PackMsgpack(Root, Out, Err);
	}

	bool RebuildFileBytes(FKKCharacterFile& File, TArray<uint8>& Out, FString& Err)
	{
		TArray<FKKBlockInfo> NewBlocks;
		TArray<TArray<uint8>> NewPayloads;
		int32 Pos = 0;
		for (const FKKBlockInfo& Old : File.Blocks)
		{
			const TArray<uint8>* Raw = File.RawBlocks.Find(Old.Name);
			if (!Raw)
			{
				Err = FString::Printf(TEXT("missing raw block %s"), *Old.Name);
				return false;
			}
			FKKBlockInfo Info = Old;
			Info.Pos = Pos;
			Info.Size = Raw->Num();
			Pos += Info.Size;
			NewBlocks.Add(Info);
			NewPayloads.Add(*Raw);
		}

		TArray<uint8> HeaderBytes;
		if (!PackLstInfo(NewBlocks, File.Header.RawBlockTable, HeaderBytes, Err))
		{
			return false;
		}

		Out.Reset();
		if (File.Header.PreviewPng.Num() > 0)
		{
			Out.Append(File.Header.PreviewPng);
		}
		else if (File.OriginalBytes.Num() > 0 && File.Header.PngEndOffset > 0)
		{
			Out.Append(File.OriginalBytes.GetData(), File.Header.PngEndOffset);
		}
		else
		{
			Err = TEXT("no preview png to write");
			return false;
		}

		WriteInt32LE(Out, File.Header.ProductNo);
		Write7BitString(Out, File.Header.Marker);
		Write7BitString(Out, File.Header.Version);
		WriteInt32LE(Out, File.Header.FacePng.Num());
		Out.Append(File.Header.FacePng);
		WriteInt32LE(Out, HeaderBytes.Num());
		Out.Append(HeaderBytes);
		WriteInt64LE(Out, static_cast<int64>(Pos));
		for (const TArray<uint8>& Part : NewPayloads)
		{
			Out.Append(Part);
		}

		File.Blocks = NewBlocks;
		File.Header.RawBlockTable = HeaderBytes;
		return true;
	}
}

// One outfit written as a coordinate card the original game can read (`ChaFileCoordinate.SaveFile`):
//
//     <png>  int32 100  "【KoiKatuClothes】"  <version>  <coordinate name>  int32 len  <len bytes>
//
// and those `len` bytes are `ChaFileCoordinate.SaveBytes()`, which is
// `[len][clothes][len][accessory][bool enableMakeup][len][makeup]` -- byte for byte what our `Coordinate` block
// already holds per outfit (`appearance/properties.rs` reads it in exactly that order). So this does not rebuild the
// outfit: it takes the blob the card carries and wraps it, which is why a mod field nothing here understands comes
// along intact.
//
// The version is `ChaFileDefine.ChaFileCoordinateVersion` as the game declares it ("0.0.0"); the product number 100
// is the constant the game writes, not a guess.
bool UKKCardWriter::SaveCoordinateCard(const FKKCharacterFile& File, int32 Outfit, const FString& CoordinateName, const FString& Path, FString& OutError)
{
	const TArray<uint8>* Block = File.RawBlocks.Find(TEXT("Coordinate"));
	if (!Block)
	{
		OutError = TEXT("the card has no Coordinate block");
		return false;
	}
	FKKMsgValue Coordinate;
	if (!UnpackMsgpack(Block->GetData(), Block->Num(), Coordinate, OutError))
	{
		return false;
	}
	// A card with one outfit may store the blob directly instead of an array of them (the shape the reader falls back
	// to), and then outfit 0 is that blob.
	const FKKMsgValue* Slot = nullptr;
	if (Coordinate.Kind == EKKMsgKind::Array)
	{
		if (!Coordinate.Array.IsValidIndex(Outfit) || !Coordinate.Array[Outfit].IsValid())
		{
			OutError = FString::Printf(TEXT("the card has no outfit %d"), Outfit);
			return false;
		}
		Slot = Coordinate.Array[Outfit].Get();
	}
	else if (Outfit == 0)
	{
		Slot = &Coordinate;
	}
	if (!Slot || Slot->Kind != EKKMsgKind::Bin || Slot->Bin.Num() == 0)
	{
		OutError = FString::Printf(TEXT("outfit %d is not stored as a block of bytes"), Outfit);
		return false;
	}

	TArray<uint8> Out;
	if (File.Header.PreviewPng.Num() > 0)
	{
		Out.Append(File.Header.PreviewPng);
	}
	else if (File.OriginalBytes.Num() > 0 && File.Header.PngEndOffset > 0)
	{
		Out.Append(File.OriginalBytes.GetData(), File.Header.PngEndOffset);
	}
	else
	{
		OutError = TEXT("no preview png to write");
		return false;
	}
	WriteInt32LE(Out, 100);
	Write7BitString(Out, TEXT("【KoiKatuClothes】"));
	Write7BitString(Out, TEXT("0.0.0"));
	Write7BitString(Out, CoordinateName.IsEmpty() ? FPaths::GetBaseFilename(Path) : CoordinateName);
	WriteInt32LE(Out, Slot->Bin.Num());
	Out.Append(Slot->Bin);
	if (!FFileHelper::SaveArrayToFile(Out, *Path))
	{
		OutError = FString::Printf(TEXT("could not write %s"), *Path);
		return false;
	}
	return true;
}

bool UKKCardWriter::SaveUnchanged(const FKKCharacterFile& File, const FString& Path, FString& OutError)
{
	if (File.OriginalBytes.Num() == 0)
	{
		OutError = TEXT("no original bytes to write");
		return false;
	}
    if (File.DeferredPreview)
    {
        // SaveUnchanged preserves the serialized parameter baseline rather than
        // applying pending typed controls, but must still resolve its preview.
        FKKCharacterFile Unchanged;
        if (!UKKCardReader::LoadFromBytes(File.OriginalBytes, Unchanged, OutError)) return false;
        Unchanged.DeferredPreview = File.DeferredPreview;
        return SaveWithEdits(Unchanged, Path, OutError);
    }
	if (!FFileHelper::SaveArrayToFile(File.OriginalBytes, *Path))
	{
		OutError = FString::Printf(TEXT("failed to write %s"), *Path);
		return false;
	}
	return true;
}

bool UKKCardWriter::SaveWithEdits(FKKCharacterFile& SourceFile, const FString& Path, FString& OutError)
{
    OutError.Reset();
    FKKCharacterFile File = SourceFile;
    // Work on the transaction copy: an export or write failure must leave the
    // source card's pinned revision available for retry. Never replace current
    // parameter blocks or typed edits with metadata from an older checkpoint.
    if (File.DeferredPreview)
    {
        TArray<uint8> Preview;
        if (!File.DeferredPreview->BuildPreviewPng(Preview, OutError)) return false;
        static const uint8 Signature[] = {137,80,78,71,13,10,26,10};
        if (Preview.Num() < UE_ARRAY_COUNT(Signature) ||
            FMemory::Memcmp(Preview.GetData(), Signature, UE_ARRAY_COUNT(Signature)) != 0)
        { OutError = TEXT("Deferred preview did not produce a PNG"); return false; }
        File.Header.PreviewPng = MoveTemp(Preview);
        File.Header.PngEndOffset = File.Header.PreviewPng.Num();
        File.DeferredPreview.Reset();
    }
    if(!FMath::IsFinite(File.Body.BustSoftness)||!FMath::IsFinite(File.Body.BustWeight)){OutError=TEXT("Nonfinite body physics value");return false;}
    for (const TArray<float>* Values : { &File.Body.ShapeValueBody, &File.Face.ShapeValueFace })
    {
        for (float Value : *Values) if (!FMath::IsFinite(Value))
        { OutError = TEXT("Nonfinite shape value"); return false; }
    }
    FKKCharacterFile Original;
    bool bBodyChanged = File.Body.ShapeValueBody.Num() > 0;
    bool bFaceChanged = File.Face.ShapeValueFace.Num() > 0;
    if (File.OriginalBytes.Num() > 0)
    {
        if (!UKKCardReader::LoadFromBytes(File.OriginalBytes, Original, OutError)) return false;
        bBodyChanged = File.Body.ShapeValueBody != Original.Body.ShapeValueBody || File.Body.BustSoftness!=Original.Body.BustSoftness || File.Body.BustWeight!=Original.Body.BustWeight;
        bFaceChanged = File.Face.ShapeValueFace != Original.Face.ShapeValueFace;
    }
	FKKMsgValue Parameter;
	const TArray<uint8>* RawParam = File.RawBlocks.Find(TEXT("Parameter"));
	if (RawParam)
	{
		if (!UnpackMsgpackExact(RawParam->GetData(), RawParam->Num(), Parameter, OutError))
		{
			return false;
		}
	}
	else
	{
		Parameter.Kind = EKKMsgKind::Map;
	}

	// What the block already says. If this save changes none of it, the block is written back as it came, without
	// being re-packed at all: a card nobody edited the parameters of must come out of here byte for byte, and an
	// in-memory value that went wrong then cannot reach it even by accident (2026-12-18, Docs/ERROR_LOG.md).
	auto Same=[&Parameter](const TCHAR* Key, const FString& Value){const FKKMsgValue* V=Parameter.Find(Key);return V && V->s == Value;};
	const bool bNamesUnchanged = Same(TEXT("lastname"), File.LastName) && Same(TEXT("firstname"), File.FirstName) && Same(TEXT("nickname"), File.Nickname);

	MsgSetString(Parameter, TEXT("lastname"), File.LastName);
	MsgSetString(Parameter, TEXT("firstname"), File.FirstName);
	MsgSetString(Parameter, TEXT("nickname"), File.Nickname);
	// The rest of the maker's character parameters. A field the card did not carry stays absent (the reader leaves
	// it at -1): opening and saving a card never adds a parameter the game did not write, and every other field of
	// the block -- the ones nothing here parses, answers, interest, attribute -- is written back from the block that
	// was read, untouched.
	// personality is the one field the reader does not read as -1 when it is absent (it has always been read as a
	// plain int, and code elsewhere compares it to KKPersonalityYandere), so presence is asked of the block itself:
	// a card that never carried a personality does not gain one from being opened and saved here either.
	// ...and only the ones this edit actually asked for. An in-memory value that went wrong -- stale, zeroed by a
	// path that rebuilt the card, never filled in -- then cannot reach the card: an untouched field is written back
	// byte for byte from the block that was read. (2026-12-18: an untouched save wrote voiceRate 0 over a card that
	// carried 0.7032, because the reader's copy held 0. See Docs/ERROR_LOG.md.)
	auto Edited=[&File](EKKParameterEdit Bit){return (File.EditedParameters & int32(Bit)) != 0;};

	if (Edited(EKKParameterEdit::Personality) && Parameter.Find(TEXT("personality")) && File.Personality >= 0) MsgSetInt(Parameter, TEXT("personality"), File.Personality);
	if (Edited(EKKParameterEdit::BloodType) && File.BloodType >= 0) MsgSetInt(Parameter, TEXT("bloodType"), File.BloodType);
	if (Edited(EKKParameterEdit::BirthMonth) && File.BirthMonth >= 0) MsgSetInt(Parameter, TEXT("birthMonth"), File.BirthMonth);
	if (Edited(EKKParameterEdit::BirthDay) && File.BirthDay >= 0) MsgSetInt(Parameter, TEXT("birthDay"), File.BirthDay);
	if (Edited(EKKParameterEdit::Club) && File.Club >= 0) MsgSetInt(Parameter, TEXT("clubActivities"), File.Club);
	// Same for voiceRate: present in every card the game writes, so the guard costs nothing, and a card that
	// somehow lacks it keeps lacking it. It is written only when the person moved it.
	if (Edited(EKKParameterEdit::VoiceRate) && Parameter.Find(TEXT("voiceRate"))) MsgSetFloat(Parameter, TEXT("voiceRate"), File.VoiceRate);
	for(const FString& Path:File.EditedMakerFields)
	{
		if(const int32* Number=File.MakerNumbers.Find(Path))
		{
			if(const FKKMsgValue* Value=Parameter.Find(*Path);Value&&Value->Kind==EKKMsgKind::Int)
				MsgSetInt(Parameter,*Path,*Number);
			continue;
		}
		FString Section,Key;
		const bool* Flag=File.MakerFlags.Find(Path);
		if(!Flag||!Path.Split(TEXT("."),&Section,&Key))continue;
		const TSharedPtr<FKKMsgValue> Fields=Parameter.Map.FindRef(Section);
		const TSharedPtr<FKKMsgValue> Value=Fields?Fields->Map.FindRef(Key):nullptr;
		if(Value&&Value->Kind==EKKMsgKind::Bool)Value->b=*Flag;
	}
	if(File.bMakerInterestsEdited)
	{
		const TSharedPtr<FKKMsgValue> Interest=Parameter.Map.FindRef(TEXT("interest"));
		const TSharedPtr<FKKMsgValue> Answers=Interest?Interest->Map.FindRef(TEXT("answer")):nullptr;
		if(Answers&&Answers->Kind==EKKMsgKind::Array&&Answers->Array.Num()==File.MakerInterests.Num())
			for(int32 Index=0;Index<Answers->Array.Num();++Index)
				if(TSharedPtr<FKKMsgValue>& Answer=Answers->Array[Index];Answer&&Answer->Kind==EKKMsgKind::Int)
					Answer->i=File.MakerInterests[Index];
	}

    if (bBodyChanged || bFaceChanged)
    {
        const TArray<uint8>* CustomRaw = File.RawBlocks.Find(TEXT("Custom"));
        if (!CustomRaw) { OutError = TEXT("Missing Custom block for shape edits"); return false; }
        FKKMsgValue Custom;
        FString ParseError;
        bool bWrapped = false;
        bool bNested = UnpackMsgpackExact(CustomRaw->GetData(), CustomRaw->Num(), Custom, ParseError)
            && Custom.Kind == EKKMsgKind::Map && Custom.Find(TEXT("face"));
        if (!bNested && CustomRaw->Num() > 4)
        {
            const uint8* D = CustomRaw->GetData();
            const uint32 Length = uint32(D[0]) | (uint32(D[1]) << 8) | (uint32(D[2]) << 16) | (uint32(D[3]) << 24);
            bWrapped = Length == uint32(CustomRaw->Num() - 4) &&
                UnpackMsgpackExact(D + 4, CustomRaw->Num() - 4, Custom, ParseError) &&
                Custom.Kind == EKKMsgKind::Map && Custom.Find(TEXT("face"));
            bNested = bWrapped;
        }
        TArray<uint8> PackedCustom;
        if (bNested)
        {
            for (const TCHAR* Key : { TEXT("face"), TEXT("body") })
            {
                const bool bBody = FCString::Strcmp(Key, TEXT("body")) == 0;
                if (!(bBody ? bBodyChanged : bFaceChanged)) continue;
                TSharedPtr<FKKMsgValue>* Part = Custom.Map.Find(Key);
                if (!Part || !Part->IsValid() || (*Part)->Kind != EKKMsgKind::Map)
                { OutError = TEXT("Unsupported Custom shape map"); return false; }
                MsgSetFloatArray(*Part->Get(), bBody ? TEXT("shapeValueBody") : TEXT("shapeValueFace"),
                    bBody ? File.Body.ShapeValueBody : File.Face.ShapeValueFace);
                if(bBody)SetBodyPhysics(*Part->Get(),File.Body);
            }
            TArray<uint8> Payload;
            if (!PackMsgpack(Custom, Payload, OutError)) return false;
            if (bWrapped) WriteInt32LE(PackedCustom, Payload.Num());
            PackedCustom.Append(Payload);
        }
        else
        {
            TArray<FKKMsgValue> Parts;
            int32 At=0;
            while (At<CustomRaw->Num())
            {
                if (CustomRaw->Num()-At<4) {OutError=TEXT("Unsupported trailing Custom data");return false;}
                const uint8* D=CustomRaw->GetData()+At;
                const uint32 Length=uint32(D[0])|(uint32(D[1])<<8)|(uint32(D[2])<<16)|(uint32(D[3])<<24);
                if (Length==0 || Length>uint32(CustomRaw->Num()-At-4)) {OutError=TEXT("Invalid Custom part length");return false;}
                FKKMsgValue Part;
                if (!UnpackMsgpackExact(D+4,int32(Length),Part,OutError)||Part.Kind!=EKKMsgKind::Map) return false;
                Parts.Add(MoveTemp(Part));At+=4+int32(Length);
            }
            if (Parts.Num() < 3 || Parts[0].Kind != EKKMsgKind::Map || Parts[1].Kind != EKKMsgKind::Map)
            { OutError = TEXT("Unsupported Custom layout; shape edits were not saved"); return false; }
            if (bFaceChanged) MsgSetFloatArray(Parts[0], TEXT("shapeValueFace"), File.Face.ShapeValueFace);
            if (bBodyChanged){ MsgSetFloatArray(Parts[1], TEXT("shapeValueBody"), File.Body.ShapeValueBody);SetBodyPhysics(Parts[1],File.Body);}
            if (!PackLenPrefixedMaps(Parts, PackedCustom, OutError)) return false;
        }
        File.RawBlocks.Add(TEXT("Custom"), MoveTemp(PackedCustom));
    }

	if (RawParam && bNamesUnchanged && File.EditedParameters == 0 && File.EditedMakerFields.IsEmpty() && !File.bMakerInterestsEdited)
	{
		// Nothing in the Parameter block was edited: leave the bytes that were read exactly where they were.
	}
	else
	{
		TArray<uint8> PackedParam;
		if (!PackMsgpack(Parameter, PackedParam, OutError))
		{
			return false;
		}
		File.RawBlocks.Add(TEXT("Parameter"), MoveTemp(PackedParam));
	}
	if (!File.Blocks.ContainsByPredicate([](const FKKBlockInfo& B) { return B.Name == TEXT("Parameter"); }))
	{
		FKKBlockInfo Info;
		Info.Name = TEXT("Parameter");
		File.Blocks.Add(Info);
	}

	TArray<uint8> OutBytes;
	if (!RebuildFileBytes(File, OutBytes, OutError))
	{
		return false;
	}
	if (!FFileHelper::SaveArrayToFile(OutBytes, *Path))
	{
		OutError = FString::Printf(TEXT("failed to write %s"), *Path);
		return false;
	}
	File.OriginalBytes = OutBytes;
	SourceFile = MoveTemp(File);
	return true;
}

TArray<FKKCardListEntry> UKKCardLibrary::ScanFolder(const FString& Folder)
{
	TArray<FKKCardListEntry> Result;
	TArray<FString> Files;
	IFileManager::Get().FindFilesRecursive(Files, *Folder, TEXT("*.png"), true, false);
	Files.Sort();
	for (const FString& Path : Files)
	{
		FKKCharacterFile File;
		FString Err;
		if (!UKKCardReader::LoadFromFile(Path, File, Err))
		{
			continue;
		}
		if (File.Header.Kind != EKKCardKind::KK
			&& File.Header.Kind != EKKCardKind::KKS
			&& File.Header.Kind != EKKCardKind::KKSP)
		{
			continue;
		}
		FKKCardListEntry Entry;
		Entry.Path = Path;
		Entry.FileName = FPaths::GetCleanFilename(Path);
		Entry.Kind = File.Header.Kind;
		Entry.LastName = File.LastName;
		Entry.FirstName = File.FirstName;
		Entry.Nickname = File.Nickname;
		Entry.Sex = File.Sex;
		Entry.Personality = File.Personality;
		Result.Add(MoveTemp(Entry));
	}
	return Result;
}
