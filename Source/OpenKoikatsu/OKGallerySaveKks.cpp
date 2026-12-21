#include "Misc/ScopeExit.h"
#include "OKReaderText.h"
#include "OKCharacterController.h"
#include "OKReaderMods.h"
#include "OKStudioCharacterStyle.h"
#include "KKCardWriter.h"
#include "KKCardWorkspace.h"
#include "KKRustExtract.h"
#include "Components/EditableTextBox.h"
#include "Components/TextBlock.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "HAL/FileManager.h"
#include "Misc/Paths.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"

// 存成 KKS 卡: the shown character back as a plain KKS card, the way the game reads it.
namespace
{
	/** The card image without what only OK reads: the APNG frames (acTL/fcTL/fdAT, the game shows the default image) and
	 *  the OK chunks (ok*: snapshots, the card's own resources). */
	TArray<uint8> PlainCardPng(const TArray<uint8>& Png)
	{
		if (Png.Num() < 8) return Png;
		TArray<uint8> Out(Png.GetData(), 8);
		for (int64 Pos = 8; Pos + 12 <= Png.Num();)
		{
			const uint8* At = Png.GetData() + Pos;
			const int64 Size = 12 + ((int64(At[0]) << 24) | (int64(At[1]) << 16) | (int64(At[2]) << 8) | int64(At[3]));
			if (Pos + Size > Png.Num()) return Png;
			const bool bOkOnly = FMemory::Memcmp(At + 4, "acTL", 4) == 0 || FMemory::Memcmp(At + 4, "fcTL", 4) == 0
				|| FMemory::Memcmp(At + 4, "fdAT", 4) == 0 || (At[4] == 'o' && At[5] == 'k');
			if (!bOkOnly) Out.Append(At, int32(Size));
			Pos += Size;
			if (FMemory::Memcmp(At + 4, "IEND", 4) == 0) break;
		}
		return Out;
	}

	TArray<TSharedPtr<FJsonValue>> Numbers(const FVector& V)
	{
		return { MakeShared<FJsonValueNumber>(V.X), MakeShared<FJsonValueNumber>(V.Y), MakeShared<FJsonValueNumber>(V.Z) };
	}

	FVector Vector(const TSharedPtr<FJsonObject>& Data, const TCHAR* Field, float Default)
	{
		const TArray<TSharedPtr<FJsonValue>>* A = nullptr;
		if (!Data->TryGetArrayField(Field, A) || A->Num() != 3) return FVector(Default);
		return FVector((*A)[0]->AsNumber(), (*A)[1]->AsNumber(), (*A)[2]->AsNumber());
	}

	/** The style's bone modifiers on the card's (as the session shows them, `set_style_bones`): scales and lengths
	 *  multiply, offsets and turns add, a bone the card leaves alone is added. */
	void MergeStyleBones(TArray<TSharedPtr<FJsonValue>>& Card, const TArray<TSharedPtr<FJsonValue>>& Style)
	{
		for (const TSharedPtr<FJsonValue>& StyleValue : Style)
		{
			const TSharedPtr<FJsonObject> Bone = StyleValue->AsObject();
			const TArray<TSharedPtr<FJsonValue>>& StyleCoords = Bone->GetArrayField(TEXT("coord"));
			if (StyleCoords.IsEmpty()) continue;
			const TSharedPtr<FJsonObject> S = StyleCoords[0]->AsObject();
			const FVector Scale = Vector(S, TEXT("scale"), 1.f), Pos = Vector(S, TEXT("pos"), 0.f), Rot = Vector(S, TEXT("rot"), 0.f);
			const double Length = S->GetNumberField(TEXT("length"));
			TSharedPtr<FJsonObject> Found;
			for (const TSharedPtr<FJsonValue>& Value : Card)
			{
				const TSharedPtr<FJsonObject> Existing = Value->AsObject();
				if (Existing.IsValid() && Existing->GetStringField(TEXT("name")) == Bone->GetStringField(TEXT("name")) && Existing->GetIntegerField(TEXT("location")) < 10) { Found = Existing; break; }
			}
			if (!Found) { Card.Add(StyleValue); continue; }
			for (const TSharedPtr<FJsonValue>& Value : Found->GetArrayField(TEXT("coord")))
			{
				const TSharedPtr<FJsonObject> D = Value->AsObject();
				D->SetArrayField(TEXT("scale"), Numbers(Vector(D, TEXT("scale"), 1.f) * Scale));
				D->SetArrayField(TEXT("pos"), Numbers(Vector(D, TEXT("pos"), 0.f) + Pos));
				D->SetArrayField(TEXT("rot"), Numbers(Vector(D, TEXT("rot"), 0.f) + Rot));
				D->SetNumberField(TEXT("length"), D->GetNumberField(TEXT("length")) * Length);
			}
		}
	}
}

FString UOKCharacterController::DefaultCardFolder()
{
	// A package: the folder the player unpacked is the one with PACKAGE.json and OKStudio.cmd, found by walking up from
	// the stage (RootDir is <stage>\\Windows\\). The stage sits at <root>\\Saved\\StreetSocial\\Build\\Studio.stage, so
	// "the stage's parent" was Build\\MyCards, where nobody looks (f-studio-ui, 2026-12-21) -- asking for the markers
	// does not depend on how deep the stage is. A checkout has neither: Saved/MyCards.
	FString Dir = FPaths::ConvertRelativePathToFull(FPaths::RootDir());
	if (Dir.EndsWith(TEXT("/"))) Dir.LeftChopInline(1);
	for (int32 Up = 0; Up < 8 && !Dir.IsEmpty(); ++Up)
	{
		if (FPaths::FileExists(Dir / TEXT("PACKAGE.json")) && FPaths::FileExists(Dir / TEXT("OKStudio.cmd"))) return Dir / TEXT("MyCards");
		const FString Parent = FPaths::GetPath(Dir);
		if (Parent == Dir) break;
		Dir = Parent;
	}
	return FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("MyCards"));
}

void UOKCharacterController::OnOpenCardSaveFolder()
{
	FString Folder = OutputDirectoryInput ? OutputDirectoryInput->GetText().ToString().TrimStartAndEnd() : FString();
	if (Folder.IsEmpty()) Folder = DefaultCardFolder();
	Folder = FPaths::ConvertRelativePathToFull(Folder);
	IFileManager::Get().MakeDirectory(*Folder, true);
	// ExploreFolder hands the path to ILCreateFromPath, which refuses forward slashes; the log line is the only evidence
	// a check can see (no automated check sees an Explorer window).
	FPaths::MakePlatformFilename(Folder);
	UE_LOG(LogTemp, Display, TEXT("OK card save folder opened: %s"), *Folder);
	FPlatformProcess::ExploreFolder(*Folder);
}

void UOKCharacterController::OnSaveKks() { SaveKksCard(FString()); }
void UOKCharacterController::SaveKksCard(const FString& Lead)
{
	if (bAppearanceBusy || bPropertyBusy || bLoadInFlight) return;
	if (MaterializeAppearance([Lead](UOKCharacterController* G) { G->SaveKksCard(Lead); })) return;
	if (bApngCaptureInFlight || bPortableSaveInFlight) return;
	if (Selected.OriginalBytes.Num() == 0 || !Entries.IsValidIndex(SelectedIndex)) return;
	const auto Report = [this, Lead](const FString& Text)
	{
		const FString Shown = Lead.IsEmpty() ? Text : Lead + LINE_TERMINATOR + Text;
		if (InspectorText) InspectorText->SetText(FText::FromString(Shown));
		ScreenNote(1, 10.f, FColor::Green, Shown);
	};
	if (NicknameBox) Selected.Nickname = NicknameBox->GetText().ToString();
	FString Directory = OutputDirectoryInput ? OutputDirectoryInput->GetText().ToString().TrimStartAndEnd() : FString();
	// No folder chosen: the visible default (DefaultCardFolder), not a refusal.
	if (Directory.IsEmpty()) Directory = DefaultCardFolder();

	FKKCharacterFile Card = Selected;
	FString Note;
	// The style is the shown character's only (the card keeps its values): here it goes into the card. The sliders take the
	// styled values; what sliders do not reach (widths, head, fingers, the whole size and the lift that keeps her feet on
	// the ground) goes into the ABMX bone modifiers, on top of the card's own.
	if (CharacterStyle != 0.f || CharacterFaceStyle != 0.f)
	{
		TArray<float> Body = Card.Body.ShapeValueBody, Face = Card.Face.ShapeValueFace;
		OKStudioStyleSliders(CharacterStyle, CharacterFaceStyle, Body, Face);
		const float Scale = OKStudioStyleScale(CharacterStyle, Card.Body.ShapeValueBody, Body);
		const float Height = Card.Body.ShapeValueBody.IsValidIndex(0) ? Card.Body.ShapeValueBody[0] : 0.5f;
		const float Lift = OKStudioStyleLift(CharacterStyle, Scale, Height);
		Card.Body.ShapeValueBody = MoveTemp(Body);
		Card.Face.ShapeValueFace = MoveTemp(Face);
		if (CharacterStyle != 0.f)
		{
			TSharedPtr<FJsonObject> Mods;
			TArray<TSharedPtr<FJsonValue>> Style;
			if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(EditorModsJson()), Mods) || !Mods.IsValid()
				|| !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(OKStudioStyleBones(CharacterStyle, Scale)), Style))
			{ Report(OKReaderT(TEXT("reader.save.no_bones"))); return; }
			// The whole character's size: the reader scales the actor, the card scales its height bone (feet at the root),
			// and lifts it (Unity metres) by what the longer legs sink.
			auto HeightBone = MakeShared<FJsonObject>();
			HeightBone->SetStringField(TEXT("name"), TEXT("cf_n_height"));
			HeightBone->SetNumberField(TEXT("location"), 0);
			auto Data = MakeShared<FJsonObject>();
			Data->SetArrayField(TEXT("scale"), Numbers(FVector(Scale)));
			Data->SetNumberField(TEXT("length"), 1.);
			Data->SetArrayField(TEXT("pos"), Numbers(FVector(0., Lift / 100.f, 0.)));
			Data->SetArrayField(TEXT("rot"), Numbers(FVector::ZeroVector));
			HeightBone->SetArrayField(TEXT("coord"), { MakeShared<FJsonValueObject>(Data) });
			Style.Add(MakeShared<FJsonValueObject>(HeightBone));
			TArray<TSharedPtr<FJsonValue>> Bones = Mods->GetArrayField(TEXT("abm"));
			MergeStyleBones(Bones, Style);
			Mods->SetArrayField(TEXT("abm"), Bones);
			FString Json;
			FJsonSerializer::Serialize(Mods.ToSharedRef(), TJsonWriterFactory<>::Create(&Json));
			TArray<uint8> Extended;
			if (!FOkSession::EncodeEditorMods(Card.RawBlocks.FindRef(TEXT("KKEx")), Json, Extended))
			{ Report(OKReaderT(TEXT("reader.save.mod_data_unsupported"))); return; }
			Card.RawBlocks.Add(TEXT("KKEx"), MoveTemp(Extended));
			if (!Card.Blocks.ContainsByPredicate([](const FKKBlockInfo& B) { return B.Name == TEXT("KKEx"); })) { FKKBlockInfo B; B.Name = TEXT("KKEx"); Card.Blocks.Add(B); }
			{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("style"),FString::Printf(TEXT("%.2f"),CharacterStyle));
			Args->SetStringField(TEXT("face"),FString::Printf(TEXT("%.2f"),CharacterFaceStyle));Args->SetStringField(TEXT("scale"),FString::Printf(TEXT("%.2f"),Scale));
			Note = OKReaderMsg(TEXT("reader.save.style_written"),Args);}
		}
		else {auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("face"),FString::Printf(TEXT("%.2f"),CharacterFaceStyle));
		Note = OKReaderMsg(TEXT("reader.save.face_style_written"),Args);}
	}
	Card.Header.PreviewPng = PlainCardPng(Card.Header.PreviewPng);
	Card.Header.PngEndOffset = Card.Header.PreviewPng.Num();

	// Stays on the game thread, measured: 0.05 s for a 37 MB OK card (2026-11-28). The "tens of megabytes" this
	// comment used to claim was wrong -- PlainCardPng above strips the APNG frames and the ok* chunks first, so what
	// is written is the plain card (9.4 MB out of that 37), and the cost does not follow the source card's size.
	// The timing stays as a Verbose line so a future card shape that does cross half a second shows up.
	// Docs/READER_BUSY_PROGRESS.md.
	const double WriteBegan = FPlatformTime::Seconds();
	ON_SCOPE_EXIT{ UE_LOG(LogTemp, Verbose, TEXT("KKS card save (game thread): %.2fs"), FPlatformTime::Seconds() - WriteBegan); };
	const FString Source = Entries[SelectedIndex].Path;
	// The file is named after her (「姓 名」 as the card has it), then a number that never meets an existing file: a
	// library card's own file name is its hash, and the player could not find the card they had just saved (C5).
	FString Stem = (Card.LastName + TEXT(" ") + Card.FirstName).TrimStartAndEnd();
	if (Stem.IsEmpty()) Stem = FPaths::GetBaseFilename(Source);
	for (const TCHAR Bad : FString(TEXT("\\/:*?\"<>|"))) Stem.ReplaceCharInline(Bad, TEXT('_'));
	const FString Folder = FPaths::ConvertRelativePathToFull(Directory);
	FString OutPath;
	for (int32 Number = 1; OutPath.IsEmpty() || IFileManager::Get().FileExists(*OutPath); ++Number)
		OutPath = Folder / FString::Printf(TEXT("%s_KKS_%02d.png"), *Stem, Number);
	IFileManager::Get().MakeDirectory(*FPaths::GetPath(OutPath), true);
	FString Error;
	if (!UKKCardWriter::SaveWithEdits(Card, OutPath, Error)) { Report(OKReaderT(TEXT("reader.save.kks_failed")) + Error); return; }
	// The mods' card data rides along (okMx; the original game ignores the chunk).
	OKReaderMods::Saved(this, OutPath);
	UE_LOG(LogTemp, Display, TEXT("KKS card saved: %s style=%.2f face_style=%.2f"), *OutPath, CharacterStyle, CharacterFaceStyle);
	{FString Shown=OutPath;FPaths::MakePlatformFilename(Shown);
	auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Shown);Args->SetNumberField(TEXT("outfits"),Card.Outfits.Num());
	Report(OKReaderMsg(TEXT("reader.save.kks_saved"),Args) + Note);}
}
