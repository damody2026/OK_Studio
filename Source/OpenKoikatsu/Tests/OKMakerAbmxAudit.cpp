#include "../OKBoneControls.h"
#include "../OKCharacterController.h"
#include "../OKReaderScreen.h"
#include "../OKReaderText.h"
#include "../OKReaderUi.h"
#include "../OKShapeSlider.h"
#include "KKCardReader.h"
#include "KKCardWriter.h"
#include "KKPreviewActor.h"
#include "Components/CheckBox.h"
#include "Containers/Ticker.h"
#include "HAL/FileManager.h"
#include "HAL/IConsoleManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonSerializer.h"

#if WITH_DEV_AUTOMATION_TESTS
namespace
{
using FObject = TSharedPtr<FJsonObject>;
using FJsonRows = TArray<TSharedPtr<FJsonValue>>;

FObject ReadObject(const FString& Text)
{
	FObject Object;
	FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Object);
	return Object;
}

FVector4 ReadBone(const FObject& Mods, const FString& Bone, int32 Outfit)
{
	const FJsonRows* Rows = nullptr;
	if (Mods && !Bone.IsEmpty() && Mods->TryGetArrayField(TEXT("abm"), Rows))
		for (const auto& Row : *Rows)
		{
			const FObject Entry = Row->AsObject();
			if (!Entry || Entry->GetStringField(TEXT("name")) != Bone || Entry->GetIntegerField(TEXT("location")) >= 10) continue;
			const auto& Coordinates = Entry->GetArrayField(TEXT("coord"));
			const int32 Index = Coordinates.Num() == 1 ? 0 : Outfit;
			if (!Coordinates.IsValidIndex(Index)) break;
			const FObject Values = Coordinates[Index]->AsObject();
			if (!Values) break;
			const auto& Scale = Values->GetArrayField(TEXT("scale"));
			if (Scale.Num() != 3) break;
			return FVector4(Scale[0]->AsNumber(), Scale[1]->AsNumber(), Scale[2]->AsNumber(), Values->GetNumberField(TEXT("length")));
		}
	return FVector4(1, 1, 1, 1);
}

FJsonRows Components(const FVector4& Value)
{
	return {MakeShared<FJsonValueNumber>(Value.X), MakeShared<FJsonValueNumber>(Value.Y),
		MakeShared<FJsonValueNumber>(Value.Z), MakeShared<FJsonValueNumber>(Value.W)};
}

struct FMatrixSample
{
	bool bPresent = false;
	float Matrix[16] = {};

	FMatrixSample() = default;
	FMatrixSample(const FOkSession& Session, const FString& Bone)
	{
		bPresent = !Bone.IsEmpty() && Session.BoneWorldMatrix(Bone, Matrix);
	}
	float Delta(const FMatrixSample& Other) const
	{
		float Peak = 0.f;
		if (bPresent && Other.bPresent)
			for (int32 I = 0; I < 16; ++I) Peak = FMath::Max(Peak, FMath::Abs(Matrix[I] - Other.Matrix[I]));
		return Peak;
	}
};

struct FCase
{
	int32 Index = 0;
	bool bAxes = false;
	FString Category;
	FString Page;
	const FOKBoneControl& Def() const { return OKBoneControls[Index]; }
	FString Id() const { return FString::Printf(TEXT("%s-%d"), bAxes ? TEXT("xyz") : TEXT("uniform"), Index); }
};

bool CollectCases(TArray<FCase>& Out)
{
	FString Text;
	if (!FFileHelper::LoadFileToString(Text, *(FPaths::ProjectConfigDir() / TEXT("ReaderEditor/pages.maker.json")))) return false;
	const FObject Spec = ReadObject(Text);
	if (!Spec) return false;
	TMap<FString, TPair<FString, FString>> Pages;
	for (const auto& Section : Spec->GetArrayField(TEXT("categories")))
	{
		const auto Category = Section->AsObject();
		for (const auto& Sub : Category->GetArrayField(TEXT("subs")))
		{
			const auto Page = Sub->AsObject();
			FString Group;
			if (Page->TryGetStringField(TEXT("bone_category"), Group))
				Pages.Add(Group, {Category->GetStringField(TEXT("name")), Page->GetStringField(TEXT("name"))});
		}
	}
	TSet<FString> Uniform;
	for (int32 I = 0; I < OKMakerStandardBoneControlCount; ++I)
		if (OKBoneControls[I].Axis == -1) Uniform.Add(OKBoneControls[I].Bone);
	for (bool bAxes : {false, true})
		for (int32 I = 0; I < OKMakerStandardBoneControlCount; ++I)
		{
			const auto& Def = OKBoneControls[I];
			if (bAxes ? Def.Axis == -1 : Def.Axis >= 0 && Def.Axis < 3 && Uniform.Contains(Def.Bone)) continue;
			const auto* Page = Pages.Find(Def.Category);
			if (!Page) return false;
			Out.Add({I, bAxes, Page->Key, Page->Value});
		}
	return true;
}

class FAbmxRun
{
public:
	TWeakObjectPtr<UOKCharacterController> Owner;
	FString SourceCard;
	FString Records;
	FString Checkpoint;
	TArray<FCase> Cases;
	int32 Limit = 0;
	int32 Completed = 0;

	bool Tick();

private:
	enum class EPhase { Start, Prepare, BeforeEdit, Edited, Reset };
	EPhase Phase = EPhase::Start;
	uint64 SampleFrame = 0;
	FString Page;
	FString Slider;
	FString Target;
	FString OtherSide;
	FString Error;
	FVector4 Before;
	FVector4 OtherBefore;
	FVector4 Expected;
	FVector4 Changed;
	FMatrixSample BeforePose;
	FMatrixSample EditedPose;
	float TypedValue = 0.f;
	bool bUsedInput = false;
	bool bSaved = false;
	bool bStopAfterRecord = false;
	FString PendingLine;
	double WriteBlockedAt = 0.;
	double LastProgress = FPlatformTime::Seconds();

	bool Record(const FCase& Test, const TCHAR* Status, const FVector4& Reset = FVector4(1, 1, 1, 1), float PoseResetDelta = 0.f);
	bool FlushRecord();
};

bool FAbmxRun::Record(const FCase& Test, const TCHAR* Status, const FVector4& Reset, float PoseResetDelta)
{
	auto Row = MakeShared<FJsonObject>();
	Row->SetStringField(TEXT("id"), Test.Id());
	Row->SetStringField(TEXT("category"), Test.Def().Category);
	Row->SetStringField(TEXT("card"), SourceCard);
	Row->SetStringField(TEXT("control"), Slider);
	Row->SetStringField(TEXT("bone"), Target);
	Row->SetStringField(TEXT("other"), OtherSide);
	Row->SetNumberField(TEXT("axis"), Test.Def().Axis);
	Row->SetStringField(TEXT("status"), Status);
	Row->SetStringField(TEXT("error"), Error);
	Row->SetBoolField(TEXT("xyz"), Test.bAxes);
	Row->SetBoolField(TEXT("typed"), bUsedInput);
	Row->SetBoolField(TEXT("saved_reopened"), bSaved);
	Row->SetBoolField(TEXT("bone_present"), BeforePose.bPresent);
	Row->SetNumberField(TEXT("pose_delta"), BeforePose.Delta(EditedPose));
	Row->SetNumberField(TEXT("reset_pose_delta"), PoseResetDelta);
	Row->SetArrayField(TEXT("before"), Components(Before));
	Row->SetArrayField(TEXT("expected"), Components(Expected));
	Row->SetArrayField(TEXT("changed"), Components(Changed));
	Row->SetArrayField(TEXT("reset"), Components(Reset));
	FString Text;
	FJsonSerializer::Serialize(Row, TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Text));
	PendingLine = Text + TEXT("\n");
	return FlushRecord();
}

bool FAbmxRun::FlushRecord()
{
	if (!FFileHelper::SaveStringToFile(PendingLine, *Records, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append | FILEWRITE_AllowRead))
	{
		if (WriteBlockedAt == 0.) WriteBlockedAt = FPlatformTime::Seconds();
		if (FPlatformTime::Seconds() - WriteBlockedAt < 10.) return true;
		UE_LOG(LogTemp, Error, TEXT("ABMX audit could not write %s"), *Records);
		return false;
	}
	PendingLine.Reset();
	WriteBlockedAt = 0.;
	++Completed;
	Phase = EPhase::Prepare;
	return !bStopAfterRecord;
}

bool FAbmxRun::Tick()
{
	auto* G = Owner.Get();
	auto* S = UOKReaderScreen::Shown();
	if (!G || !S || !G->Entries.IsValidIndex(G->SelectedIndex) || G->Entries[G->SelectedIndex].Path != SourceCard)
	{
		UE_LOG(LogTemp, Error, TEXT("ABMX audit stopped because the selected card or screen changed"));
		return false;
	}
	if (!PendingLine.IsEmpty()) return FlushRecord();
	if (Completed >= Cases.Num() || Completed >= Limit)
	{
		UE_LOG(LogTemp, Display, TEXT("ABMX audit wrote %d cases to %s"), Completed, *Records);
		return false;
	}
	if (FPlatformTime::Seconds() - LastProgress > 60.)
	{
		UE_LOG(LogTemp, Error, TEXT("ABMX audit stalled at %s frame %llu dirty %d"), *Cases[Completed].Id(), GFrameCounter, G->bEditorModsDirty);
		return false;
	}
	auto* Actor = G->PreviewActor.Get();
	if (!Actor || G->bLoadInFlight || G->PreviewIndex != G->SelectedIndex || G->bEditorModsDirty || Actor->bShapeDirty
		|| !Actor->bPlaybackMaterialsReady || GFrameCounter < SampleFrame) return true;
	LastProgress = FPlatformTime::Seconds();
	const FCase& Test = Cases[Completed];
	const auto& Def = Test.Def();
	const FString Left = Def.Bone;
	const FString Right = Def.Right;
	const FString NextPage = Test.Category + TEXT("›") + Test.Page;
	if (Phase == EPhase::Start)
	{
		G->OnPoseTpose();
		Phase = EPhase::Prepare;
		SampleFrame = GFrameCounter + 4;
		return true;
	}
	if (Phase == EPhase::Prepare)
	{
		Slider = NextPage + TEXT("›") + Def.MakerLabel;
		Target = !Right.IsEmpty() && Test.bAxes ? Right : Left;
		OtherSide = Right.IsEmpty() ? FString() : Target == Left ? Right : Left;
		Error.Reset();
		Before = OtherBefore = Expected = Changed = FVector4(1, 1, 1, 1);
		BeforePose = EditedPose = FMatrixSample();
		bSaved = false;
		bUsedInput = Test.Index % 3 == 0;
		if (Page != NextPage || G->BoneAxesCheck->IsChecked() != Test.bAxes)
		{
			G->BoneAxesCheck->SetIsChecked(Test.bAxes);
			G->OnBoneAxesChanged(Test.bAxes);
			if (!S->SelectCategory(Test.Category) || !S->SelectSub(Test.Page))
			{
				Error = TEXT("The standard category could not be opened");
				return Record(Test, TEXT("page_missing"));
			}
			Page = NextPage;
		}
		if (!OtherSide.IsEmpty() && !S->PressControl(Page + TEXT("›Side to edit›") + Left + TEXT(".side.") +
			(Target == Left ? TEXT("Left") : TEXT("Right")), INDEX_NONE, &Error))
			return Record(Test, TEXT("side_missing"));
		Error.Reset();
		Phase = EPhase::BeforeEdit;
		SampleFrame = GFrameCounter + 1;
		return true;
	}
	const FObject Mods = ReadObject(G->EditorModsJson());
	const FVector4 Current = ReadBone(Mods, Target, G->OutfitIndex);
	const FVector4 CurrentOther = ReadBone(Mods, OtherSide, G->OutfitIndex);
	const FMatrixSample Pose(Actor->Session, Target);
	if (Phase == EPhase::BeforeEdit)
	{
		Before = Expected = Current;
		OtherBefore = CurrentOther;
		BeforePose = Pose;
		if (!Pose.bPresent) return Record(Test, TEXT("bone_missing"));
		const float Old = Def.Axis < 0 ? float(Current.X) : float(Current[Def.Axis]);
		const float Upper = FMath::Min(Def.Max, 1.4f);
		TypedValue = FMath::IsNearlyEqual(Upper, Old, .025f) ? FMath::Max(Def.Min, .75f) : Upper;
		if (Def.Axis < 0) Expected.X = Expected.Y = Expected.Z = TypedValue;
		else Expected[Def.Axis] = TypedValue;
		const FString Input = FString::SanitizeFloat(bUsedInput ? TypedValue * 100.f : TypedValue);
		if (!S->PressControl(Slider + (bUsedInput ? TEXT("›Input") : TEXT("›Slider")), INDEX_NONE, &Error, &Input))
			return Record(Test, TEXT("control_refused"));
		Error.Reset();
		Phase = EPhase::Edited;
		SampleFrame = GFrameCounter + 3;
		return true;
	}
	if (Phase == EPhase::Edited)
	{
		EditedPose = Pose;
		Changed = Current;
		if (!Current.Equals(Expected, .0001) || !CurrentOther.Equals(OtherBefore, .0001))
			Error = TEXT("Axis or opposite side differs from the expected value");
		FKKCharacterFile Reopened;
		FString SaveError;
		if (UKKCardWriter::SaveWithEdits(G->Selected, Checkpoint, SaveError) && UKKCardReader::LoadFromFile(Checkpoint, Reopened, SaveError))
		{
			const FObject Read = ReadObject(FOkSession::DecodeEditorMods(Reopened.RawBlocks.FindRef(TEXT("KKEx"))));
			bSaved = Read && ReadBone(Read, Target, G->OutfitIndex).Equals(Expected, .0001)
				&& ReadBone(Read, OtherSide, G->OutfitIndex).Equals(OtherBefore, .0001);
		}
		if (!bSaved && Error.IsEmpty()) Error = SaveError.IsEmpty() ? TEXT("Saved card does not contain the expected axes") : SaveError;
		FString ResetError;
		if (!S->PressControl(Slider + TEXT("›") + OKReaderT(TEXT("reader.ctl.reset")), INDEX_NONE, &ResetError))
		{
			Error += TEXT(" Reset: ") + ResetError;
			bStopAfterRecord = true;
			return Record(Test, TEXT("reset_refused"));
		}
		Phase = EPhase::Reset;
		SampleFrame = GFrameCounter + 3;
		return true;
	}
	if (!Current.Equals(Before, .0001) || !CurrentOther.Equals(OtherBefore, .0001)) Error += TEXT(" Reset did not restore the loaded values");
	const float PoseDelta = BeforePose.Delta(EditedPose);
	const TCHAR* Status = !Error.IsEmpty() ? TEXT("failed") : PoseDelta > 1.e-5f ? TEXT("passed") : TEXT("bone_static");
	return Record(Test, Status, Current, BeforePose.Delta(Pose));
}

TWeakPtr<FAbmxRun> Running;
FAutoConsoleCommand GAbmxAudit(TEXT("ok.AuditMakerAbmx"),
	TEXT("ok.AuditMakerAbmx <limit>: verify Maker controls on the loaded fixture and append one result per control under Saved/ReaderUiFix/Abmx."),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		auto* Screen = UOKReaderScreen::Shown();
		auto* Owner = Screen ? Screen->GetController() : nullptr;
		const FString Variant = OKReaderUi::ActiveName();
		if (!Owner || Running.IsValid() || !Owner->BoneAxesCheck || !Owner->Entries.IsValidIndex(Owner->SelectedIndex)
			|| (Variant != TEXT("kk") && Variant != TEXT("kks"))) return;
		const FString Card = FPaths::ConvertRelativePathToFull(Owner->Entries[Owner->SelectedIndex].Path);
		const FString FixtureRoot = FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("ReaderUiFix/"));
		if (!FPaths::IsUnderDirectory(Card, FixtureRoot))
		{
			UE_LOG(LogTemp, Error, TEXT("ABMX audit requires a copy of the card under %s"), *FixtureRoot);
			return;
		}
		const auto Run = MakeShared<FAbmxRun>();
		if (!CollectCases(Run->Cases)) return;
		Run->Owner = Owner;
		Run->SourceCard = Owner->Entries[Owner->SelectedIndex].Path;
		Run->Limit = Args.IsEmpty() ? Run->Cases.Num() : FMath::Max(1, FCString::Atoi(*Args[0]));
		const FString Directory = FixtureRoot / TEXT("Abmx") / Variant;
		IFileManager::Get().MakeDirectory(*Directory, true);
		Run->Records = Directory / TEXT("controls.jsonl");
		Run->Checkpoint = Directory / TEXT("checkpoint.png");
		TArray<FString> Lines;
		FFileHelper::LoadFileToStringArray(Lines, *Run->Records);
		TSet<FString> Done;
		for (const FString& Line : Lines)
			if (const auto Row = ReadObject(Line); Row && Row->GetStringField(TEXT("card")) == Run->SourceCard)
			{
				const FString Status = Row->GetStringField(TEXT("status"));
				if (Status == TEXT("passed") || Status == TEXT("bone_static") || Status == TEXT("bone_missing"))
					Done.Add(Row->GetStringField(TEXT("id")));
			}
		Run->Cases.RemoveAll([&Done](const FCase& Test) { return Done.Contains(Test.Id()); });
		Running = Run;
		UE_LOG(LogTemp, Display, TEXT("ABMX audit %s: %d already written, %d remaining"), *Variant, Done.Num(), Run->Cases.Num());
		FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Run](float) { return Run->Tick(); }));
	}));
}
#endif
