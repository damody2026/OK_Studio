#include "OKSceneActor.h"
#include "ProceduralMeshComponent.h"
#include "Async/Async.h"
#include "Async/ParallelFor.h"
#include <atomic>
#include "Tasks/Task.h"
#include "HAL/IConsoleManager.h"
#include "OKStudioImport.h"
#include "OKStudioImport.h"
#include "OKStudioFbx.h"
#include "Camera/CameraComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/PointLightComponent.h"
#include "Components/SpotLightComponent.h"
#include "Components/RectLightComponent.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Components/SceneCaptureComponentCube.h"
#include "Engine/TextureRenderTargetCube.h"
#include "Dom/JsonObject.h"
#include "Engine/World.h"
#include "HAL/PlatformMisc.h"
#include "KKPreviewActor.h"
#include "KKOkAnimation.h"
#include "KKExactSkinning.h"
#include "KKRustExtract.h"
#include "ok_extract.h"
#include "Misc/ConfigCacheIni.h"
#include "ImageUtils.h"
#include "ImageCore.h"
#include "ImageCoreUtils.h"
#include "Hash/CityHash.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "EngineUtils.h"
#include "Camera/PlayerCameraManager.h"
#include "GameFramework/PlayerController.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Engine/Texture2D.h"
#include "Engine/TextureCube.h"
#include "Misc/Base64.h"
#include "Misc/Paths.h"
#include "Misc/SecureHash.h"
#include "OKAnimationAssets.h"
#include "KKOkAnimation.h"
#include "OKStudioCatalog.h"
#include "OKStudioCharacterStyle.h"
#include "OKStudioSky.h"
#include "OKHGShading.h"
#include "KKRuntimeDisplayProfile.h"
#include "KKRuntimeSharedMaterial.h"
#include "OKAnimationLibrary.h"
#include "NiagaraComponent.h"
#include "NiagaraSystem.h"
#include "UObject/StrongObjectPtr.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#if WITH_EDITOR
#include "Materials/Material.h"
#include "Materials/MaterialExpressionCustom.h"
#include "Materials/MaterialExpressionLightVector.h"
#include "Materials/MaterialExpressionScalarParameter.h"
#include "Materials/MaterialExpressionTextureSampleParameter2D.h"
#endif

AOKSceneActor::AOKSceneActor()
{
	PrimaryActorTick.bCanEverTick = true;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("SceneRoot"));
}

bool AOKSceneActor::AppearanceOpGroups(const FString& Json, TArray<FAppearanceGroup>& OutGroups, FString& OutError)
{
	OutGroups.Reset();
	TArray<TSharedPtr<FJsonValue>> List;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json), List)) { OutError = TEXT("appearance ops is not a JSON array: ") + Json.Left(200); return false; }
	if (List.Num() == 0) { OutError = TEXT("appearance ops is an empty array; leave the field empty for the card's own appearance"); return false; }
	// 0 一般（其他 op 與逐欄 edits 同一趟）／1 換飾品／2 複製與轉移。1 與 2 各自單獨一趟，而且不和 edits 同行。
	auto KindOf = [](const TSharedPtr<FJsonObject>& Object)
	{
		FString Name;
		if (!Object->TryGetStringField(TEXT("op"), Name)) return 0;
		if (Name == TEXT("accessory_change")) return 1;
		return Name == TEXT("accessory_transfer") || Name == TEXT("accessory_copy") ? 2 : 0;
	};
	int32 Kind = -1;
	for (const TSharedPtr<FJsonValue>& Value : List)
	{
		const TSharedPtr<FJsonObject>* Object = nullptr;
		if (!Value.IsValid() || !Value->TryGetObject(Object) || !Object) { OutError = TEXT("appearance ops has an element that is not an object"); return false; }
		const int32 This = KindOf(*Object);
		// 64 is where ok-extract stops taking them (`accessory_ops`: 「動作清單數量錯誤」) ⇒ a long list of changes
		// becomes several passes rather than one refusal.
		const bool bFull = This != 0 && OutGroups.Num() && OutGroups.Last().Ops.Num() >= 64;
		if (This != Kind || bFull) { OutGroups.AddDefaulted(); Kind = This; }
		(((*Object)->HasField(TEXT("op"))) ? OutGroups.Last().Ops : OutGroups.Last().Edits).Add(Value);
	}
	return true;
}

FString AOKSceneActor::LibraryDirectory()
{
	const FString Configured = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_BASE_LIBRARY"));
	return Configured.IsEmpty() ? FPaths::ConvertRelativePathToFull(FPaths::ProjectContentDir() / TEXT("IndependentResources/base_v1")) : Configured;
}

namespace
{
	/** One H motion variant's .okanim bytes: the loose file under the library (a conversion in progress), else its entry
	 *  in the variant pack `anims/studio_variants.okpack` (ok-extract's studio_anims::variant_pack: `OKVPACK1`, u32
	 *  count, per entry u16 name length, UTF-8 name, u64 offset, u32 length). The index is read once per pack file;
	 *  each variant is read alone at its offset. */
	bool ReadStudioVariant(const FString& Name, TArray<uint8>& Out)
	{
		const FString Lib = AOKSceneActor::LibraryDirectory();
		if (FPaths::FileExists(Lib / Name) && FFileHelper::LoadFileToArray(Out, *(Lib / Name))) return true;
		struct FPack { FString Path; FDateTime Stamp; TMap<FString, TPair<int64, int32>> Index; };
		static FPack Pack;
		static FCriticalSection Lock;
		FScopeLock Locked(&Lock);
		const FString Path = Lib / TEXT("anims/studio_variants.okpack");
		const FDateTime Stamp = IFileManager::Get().GetTimeStamp(*Path);
		if (Pack.Path != Path || Pack.Stamp != Stamp)
		{
			Pack = FPack{ Path, Stamp, {} };
			TUniquePtr<FArchive> Ar(IFileManager::Get().CreateFileReader(*Path));
			char Magic[8] = {};
			uint32 Count = 0;
			if (!Ar) return false;
			Ar->Serialize(Magic, 8);
			*Ar << Count;
			if (FMemory::Memcmp(Magic, "OKVPACK1", 8) != 0 || Ar->IsError()) return false;
			Pack.Index.Reserve(Count);
			TArray<uint8> NameBytes;
			for (uint32 I = 0; I < Count && !Ar->IsError(); ++I)
			{
				uint16 Len = 0; uint64 Offset = 0; uint32 Size = 0;
				*Ar << Len;
				NameBytes.SetNumUninitialized(Len);
				Ar->Serialize(NameBytes.GetData(), Len);
				*Ar << Offset << Size;
				Pack.Index.Add(FString(FUTF8ToTCHAR(reinterpret_cast<const ANSICHAR*>(NameBytes.GetData()), Len)), { int64(Offset), int32(Size) });
			}
		}
		const TPair<int64, int32>* At = Pack.Index.Find(Name);
		TUniquePtr<FArchive> Ar(At ? IFileManager::Get().CreateFileReader(*Path) : nullptr);
		if (!Ar) return false;
		Ar->Seek(At->Key);
		Out.SetNumUninitialized(At->Value);
		Ar->Serialize(Out.GetData(), At->Value);
		return !Ar->IsError();
	}

	/** An H motion's variants as nested 1D blends, one per Studio control (player parameter I is control I): blending
	 *  each grid line in turn is the multilinear interpolation of the sampled blend trees. Null when the variants do
	 *  not fill the grid (the plain clip plays). */
	TSharedPtr<FOkAnimPlayer> StudioBlendPlayer(const FOKStudioAnim& A, FString& OutError)
	{
		const int32 Axes = A.Controls.Num();
		int32 Points = 1;
		for (const TArray<float>& At : A.ControlValues) Points *= At.Num();
		if (Axes == 0 || Axes > 8 || A.ControlValues.Num() != Axes || Points != A.Variants.Num()) return nullptr;
		TArray<TArray<uint8>> Blobs;
		for (const FString& File : A.Variants)
		{
			TArray<uint8>& Bytes = Blobs.AddDefaulted_GetRef();
			if (!ReadStudioVariant(File, Bytes)) { OutError = TEXT("H motion variant missing: ") + File; return nullptr; }
		}
		TFunction<TSharedPtr<FJsonObject>(int32, int32)> Node = [&](int32 Axis, int32 First) -> TSharedPtr<FJsonObject>
		{
			TSharedPtr<FJsonObject> J = MakeShared<FJsonObject>();
			if (Axis == Axes) { J->SetStringField(TEXT("type"), TEXT("anim")); J->SetNumberField(TEXT("anim"), First); return J; }
			int32 Stride = 1;
			for (int32 K = Axis + 1; K < Axes; ++K) Stride *= A.ControlValues[K].Num();
			TSharedRef<FJsonObject> Range = MakeShared<FJsonObject>();
			Range->SetStringField(TEXT("name"), A.Controls[Axis]);
			Range->SetNumberField(TEXT("min"), 0.);
			Range->SetNumberField(TEXT("max"), 1.);
			Range->SetNumberField(TEXT("param"), Axis);
			TArray<TSharedPtr<FJsonValue>> Samples;
			for (int32 I = 0; I < A.ControlValues[Axis].Num(); ++I)
			{
				TSharedRef<FJsonObject> S = MakeShared<FJsonObject>();
				S->SetArrayField(TEXT("at"), { MakeShared<FJsonValueNumber>(A.ControlValues[Axis][I]) });
				S->SetObjectField(TEXT("spec"), Node(Axis + 1, First + I * Stride));
				Samples.Add(MakeShared<FJsonValueObject>(S));
			}
			J->SetStringField(TEXT("type"), TEXT("blend"));
			J->SetArrayField(TEXT("axes"), { MakeShared<FJsonValueObject>(Range) });
			J->SetArrayField(TEXT("samples"), Samples);
			J->SetBoolField(TEXT("sync"), true);
			return J;
		};
		FString Spec;
		FJsonSerializer::Serialize(Node(0, 0).ToSharedRef(), TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Spec));
		TSharedPtr<FOkAnimPlayer> Player = MakeShared<FOkAnimPlayer>();
		if (!Player->Create(Spec, Blobs)) { OutError = FOkAnimBridge::LastError(); return nullptr; }
		UOKAnimationAsset::ApplyFamilyAliases(*Player);
		return Player;
	}

	/** The motion To entered from the fade's old one, by the player's cross-fade (U236). Null when the old one cannot be
	 *  read or is more than one clip (the change is then a cut). */
	TSharedPtr<FOkAnimPlayer> StudioFadePlayer(const FOKSceneMotionFade& Fade, const UOKAnimSequence& To)
	{
		const FOKStudioAnim* Entry = FOKStudioCatalog::Get().FindAnim(Fade.Kind, Fade.Group, Fade.Category, Fade.No);
		FString Error;
		const UOKAnimSequence* From = Entry && !Entry->File.IsEmpty() ? UOKAnimationLibrary::LoadOkAnimFile(AOKSceneActor::LibraryDirectory() / Entry->File, nullptr, NAME_None, Error) : nullptr;
		TArray<TArray<uint8>> Blobs, ToBlobs;
		FString FromSpec, ToSpec;
		if (!From || !From->BuildSpec(FromSpec, Blobs, Error) || !To.BuildSpec(ToSpec, ToBlobs, Error) || Blobs.Num() != 1 || ToBlobs.Num() != 1) return nullptr;
		TSharedPtr<FJsonObject> FromNode, ToNode;
		if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(FromSpec), FromNode) || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(ToSpec), ToNode)) return nullptr;
		ToNode->SetNumberField(TEXT("anim"), 1);
		Blobs.Add(MoveTemp(ToBlobs[0]));
		TSharedRef<FJsonObject> J = MakeShared<FJsonObject>();
		J->SetStringField(TEXT("type"), TEXT("crossfade"));
		J->SetObjectField(TEXT("from"), FromNode);
		J->SetObjectField(TEXT("to"), ToNode);
		J->SetNumberField(TEXT("from_time"), Fade.FromTime);
		J->SetNumberField(TEXT("duration"), Fade.Duration);
		FString Spec;
		FJsonSerializer::Serialize(J, TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Spec));
		TSharedPtr<FOkAnimPlayer> Player = MakeShared<FOkAnimPlayer>();
		if (!Player->Create(Spec, Blobs)) { UE_LOG(LogTemp, Warning, TEXT("OK studio: motion fade not built: %s"), *FOkAnimBridge::LastError()); return nullptr; }
		UOKAnimationAsset::ApplyFamilyAliases(*Player);
		return Player;
	}

	/** `Local` then `World` as matrices: FTransform's own product applies World's non-uniform scale before Local's
	 *  rotation (the prefab root's -90 X of an FBX building took the item's Y scale as its height, 127 m instead of 37). */
	FTransform Compose(const FTransform& Local, const FTransform& World)
	{
		return FTransform(Local.ToMatrixWithScale() * World.ToMatrixWithScale());
	}

	/** The character state as ok_session_open_status takes it (empty: the card's own). */
	FString StatusJson(const FOKSceneCharacter& C)
	{
		const TSharedRef<FJsonObject> J = MakeShared<FJsonObject>();
		if (C.TearsLevel >= 0) J->SetNumberField(TEXT("tears_lv"), C.TearsLevel);
		if (C.Blush >= 0.f) J->SetNumberField(TEXT("hoho_aka_rate"), C.Blush);
		if (C.NipStand >= 0.f) J->SetNumberField(TEXT("nip_stand_rate"), C.NipStand);
		if (C.SkinGloss >= 0.f) J->SetNumberField(TEXT("skin_tuya_rate"), C.SkinGloss);
		if (C.InvisibleBody >= 0) J->SetBoolField(TEXT("invisible_body"), C.InvisibleBody != 0);
		if (C.Fluids.Num() == 5)
		{
			TArray<TSharedPtr<FJsonValue>> V;
			for (uint8 L : C.Fluids) V.Add(MakeShared<FJsonValueNumber>(L));
			J->SetArrayField(TEXT("siru_lv"), V);
		}
		if (C.AccessoriesShown.Num())
		{
			TArray<TSharedPtr<FJsonValue>> V;
			for (uint8 S : C.AccessoriesShown) V.Add(MakeShared<FJsonValueBoolean>(S != 0));
			J->SetArrayField(TEXT("show_accessory"), V);
		}
		// An eyes pattern whose eye set changes parts (gag eyes, hidden eye base / pupils) is built into the character.
		if (C.EyesPattern >= 0 && FOKStudioCatalog::Get().EyeSet(C.EyesPattern).bChangesParts) J->SetNumberField(TEXT("eyes_ptn"), C.EyesPattern);
		if (!J->Values.Num()) return FString();
		FString Out;
		const auto Writer = TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Out);
		FJsonSerializer::Serialize(J, Writer);
		return Out;
	}

	FString CardPath(const FString& Card)
	{
		return FPaths::IsRelative(Card) ? FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / Card) : Card;
	}

	FString AppearanceWorkDirectory()
	{
		return FPaths::ProjectSavedDir() / TEXT("OKStudio/AppearanceWork");
	}

	/** Every work card this scene object left behind. A person tuning one accessory makes a new key with every
	 *  change and each file is the size of her card (78 MB for C001), so the old ones go before a new one is
	 *  written -- and ok-extract refuses to write over an output that is already there, so this is not optional.
	 *  Named by object id, not only by the edits: two characters with the same card and the same edits must not
	 *  share one file, or one worker would delete what the other is reading. */
	void DropAppearanceWork(int32 ObjectId)
	{
		const FString Dir = AppearanceWorkDirectory();
		TArray<FString> Files;
		IFileManager::Get().FindFiles(Files, *(Dir / FString::Printf(TEXT("%d-*.png"), ObjectId)), true, false);
		for (const FString& File : Files) IFileManager::Get().Delete(*(Dir / File), false, true, true);
	}

	/** The card a character opens from: her own, or -- when she carries appearance edits -- a throwaway work card
	 *  those edits are applied to. Empty on failure, with the reason in `OutError`.
	 *
	 *  Empty `AppearanceOps` returns her own path and reads and writes nothing, which is what every open did before
	 *  this field existed. The edits are applied with `raw_card`, which writes the patched card as it is: an OK card
	 *  stays one, pack and `okId` included, so the work card is the same character and costs one patch instead of a
	 *  conversion (measured 2026-12-08 on C001 with one accessory parent edit: 0.30 s; stripping the OK chunks and
	 *  making the card again -- the reader's save path -- costs 16.2 s and drops the two accessories whose zipmods
	 *  this machine lacks, because the pack it strips is what carried them. Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md
	 *  §E.1a). The work card's recorded session digest goes stale by construction, and nothing on the open path reads
	 *  it -- so a work card is never the person's card and the scene never points at one.
	 *
	 *  The game root is empty, as the open below is: `properties_apply` asks for one only through the metadata of a
	 *  legacy portable card, and returns before it for an OK card and for an original card alike. */
	FString CardToOpen(int32 ObjectId, const FOKSceneCharacter& C, FString& OutError)
	{
		const FString Card = CardPath(C.Card);
		if (C.AppearanceOps.IsEmpty()) return Card;
		// Editor actions (`op`) and plain field edits go in their own lists: ok-extract expands an action into the
		// fields it writes and lets a staged field win (appearance.rs), and an action sent as an edit is simply not
		// a field, so it would come back "no such editable field" instead of doing anything. And some actions take
		// a request of their own, so this is a list of requests, not one: AOKSceneActor::AppearanceOpGroups.
		TArray<AOKSceneActor::FAppearanceGroup> Groups;
		if (!AOKSceneActor::AppearanceOpGroups(C.AppearanceOps, Groups, OutError)) return FString();
		const FString Dir = AppearanceWorkDirectory();
		IFileManager::Get().MakeDirectory(*Dir, true);
		DropAppearanceWork(ObjectId);
		const FString Stem = Dir / FString::Printf(TEXT("%d-%s"), ObjectId,
			*FMD5::HashAnsiString(*FString::Printf(TEXT("%s|%d|%s"), *Card, C.Outfit, *C.AppearanceOps)));
		FString From = Card, Work;
		for (int32 At = 0; At < Groups.Num(); ++At)
		{
			const AOKSceneActor::FAppearanceGroup& Group = Groups[At];
			// Each pass reads the one before it and writes its own file: the intermediate ones are work cards like
			// the last, and DropAppearanceWork clears them all by the object's id.
			Work = Groups.Num() == 1 ? Stem + TEXT(".png") : FString::Printf(TEXT("%s-%d.png"), *Stem, At);
			const TSharedRef<FJsonObject> Request = MakeShared<FJsonObject>();
			Request->SetStringField(TEXT("action"), TEXT("properties_apply"));
			Request->SetStringField(TEXT("card"), From);
			Request->SetNumberField(TEXT("outfit"), C.Outfit);
			Request->SetStringField(TEXT("cache"), FPaths::ProjectSavedDir() / TEXT("OKStudio/AppearanceCache"));
			Request->SetStringField(TEXT("output"), Work);
			Request->SetBoolField(TEXT("raw_card"), true);
			if (Group.Ops.Num()) Request->SetArrayField(TEXT("ops"), Group.Ops);
			if (Group.Edits.Num()) Request->SetArrayField(TEXT("edits"), Group.Edits);
			FString Json;
			const auto Writer = TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Json);
			FJsonSerializer::Serialize(Request, Writer);
			const FString RequestPath = Work + TEXT(".request.json"), ReportPath = Work + TEXT(".report.json");
			// **ForceUTF8WithoutBOM, always**: SaveStringToFile picks its own encoding by content, and a request that
			// names a Japanese accessory ("大きなリボン") goes out as UTF-16 -- which ok-extract reads as
			// `expected value at line 1 column 1` and the character then does not open at all (2026-12-11, found by
			// changing an accessory in the Studio; every request before this one happened to be plain ASCII).
			if (!FFileHelper::SaveStringToFile(Json, *RequestPath, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)) { OutError = TEXT("appearance request not written: ") + RequestPath; return FString(); }
			const double Start = FPlatformTime::Seconds();
			FString Error, Report;
			const bool bApplied = FOkSession::AppearanceRequest(FString(), RequestPath, ReportPath, Error);
			FFileHelper::LoadFileToString(Report, *ReportPath);
			IFileManager::Get().Delete(*RequestPath, false, true, true);
			IFileManager::Get().Delete(*ReportPath, false, true, true);
			// The call says whether it ran; the report says what went wrong. Both go in the message, because one of them
			// alone turns "this edit is not a field of this card" into a bare false.
			if (!bApplied || !FPaths::FileExists(Work))
			{
				OutError = FString::Printf(TEXT("appearance ops not applied (pass %d of %d, %d op(s), %d edit(s)): %s %s"),
					At + 1, Groups.Num(), Group.Ops.Num(), Group.Edits.Num(), *Error, *Report.Left(400));
				return FString();
			}
			UE_LOG(LogTemp, Display, TEXT("OK studio: appearance ops applied in %.2f s (pass %d of %d, %d op(s), %d edit(s)): %s"),
				FPlatformTime::Seconds() - Start, At + 1, Groups.Num(), Group.Ops.Num(), Group.Edits.Num(), *Report.Left(300));
			From = Work;
		}
		return Work;
	}

	FString FirstPrefab(const FString& Library, const FString& Model)
	{
		FString Prefab, Error;
		return FOkModel::FirstPrefab(Library, Model, Prefab, Error) ? Prefab : FString();
	}

	/** A Studio pattern mask (character list mt_pattern) from the OK base library, as a linear texture (cached). */
	UTexture2D* PatternTexture(int32 Id)
	{
		static TMap<int32, TStrongObjectPtr<UTexture2D>> Cache;
		if (const TStrongObjectPtr<UTexture2D>* Found = Cache.Find(Id)) return Found->Get();
		UTexture2D* Texture = nullptr;
		const FTCHARToUTF8 Lib(*AOKSceneActor::LibraryDirectory());
		const int32 Size = ok_studio_pattern_png(Lib.Get(), Id, nullptr, 0);
		TArray<uint8> Png;
		if (Size > 0) { Png.SetNumUninitialized(Size); if (ok_studio_pattern_png(Lib.Get(), Id, Png.GetData(), Size) != Size) Png.Reset(); }
		if (Png.Num()) Texture = FImageUtils::ImportBufferAsTexture2D(Png);
		if (Texture) { Texture->SRGB = false; Texture->UpdateResource(); }
		Cache.Add(Id, TStrongObjectPtr<UTexture2D>(Texture));
		return Texture;
	}

	/** A Material Editor texture (base64 PNG) as an sRGB and a linear texture (cached by content). */
	TPair<UTexture2D*, UTexture2D*> EditTexture(const FString& Base64)
	{
		// The base64 of one texture runs to megabytes and a big scene asks for the same one hundreds of times, so the key is
		// a cheap 64-bit hash plus the length (was an MD5 of an ANSI copy), and the PNG is decoded once for both textures
		// (was decoded twice, and the linear one uploaded twice). OK_EDIT_TEXTURE_OLD=1 restores the old path for A/B.
		static const bool bOld = !FPlatformMisc::GetEnvironmentVariable(TEXT("OK_EDIT_TEXTURE_OLD")).IsEmpty();
		static TMap<FString, TPair<TStrongObjectPtr<UTexture2D>, TStrongObjectPtr<UTexture2D>>> Cache;
		const FString Key = bOld ? FMD5::HashAnsiString(*Base64)
			: FString::Printf(TEXT("%d:%016llx"), Base64.Len(), CityHash64(reinterpret_cast<const char*>(*Base64), Base64.Len() * sizeof(TCHAR)));
		if (const auto* Found = Cache.Find(Key)) return { Found->Key.Get(), Found->Value.Get() };
		TArray<uint8> Png;
		UTexture2D *Srgb = nullptr, *Linear = nullptr;
		if (FBase64::Decode(Base64, Png) && Png.Num())
		{
			if (bOld)
			{
				Srgb = FImageUtils::ImportBufferAsTexture2D(Png);
				Linear = FImageUtils::ImportBufferAsTexture2D(Png);
				if (Linear) { Linear->SRGB = false; Linear->UpdateResource(); }
			}
			else
			{
				FImage Image;
				if (FImageUtils::DecompressImage(Png.GetData(), Png.Num(), Image))
				{
					auto Make = [&Image](bool bSrgb) -> UTexture2D*
					{
						ERawImageFormat::Type RawFormat;
						const EPixelFormat PixelFormat = FImageCoreUtils::GetPixelFormatForRawImageFormat(Image.Format, &RawFormat);
						UTexture2D* T = UTexture2D::CreateTransient(Image.SizeX, Image.SizeY, PixelFormat);
						if (!T) return nullptr;
						T->bNotOfflineProcessed = true;
						FTexture2DMipMap& Mip = T->GetPlatformData()->Mips[0];
						uint8* Data = static_cast<uint8*>(Mip.BulkData.Lock(LOCK_READ_WRITE));
						FImageCore::CopyImage(Image, FImageView(Data, Image.SizeX, Image.SizeY, 1, RawFormat, Image.GammaSpace));
						Mip.BulkData.Unlock();
						T->SRGB = bSrgb;
						T->UpdateResource();
						return T;
					};
					Srgb = Make(true);
					Linear = Make(false);
				}
			}
		}
		Cache.Add(Key, { TStrongObjectPtr<UTexture2D>(Srgb), TStrongObjectPtr<UTexture2D>(Linear) });
		return { Srgb, Linear };
	}

	/** Material overrides of an item's pattern slots (the item_draw / main_item_studio shader's pattern inputs). */
	TArray<FOKMaterialOverride> PatternOverrides(const FOKSceneItem& Item)
	{
		TArray<FOKMaterialOverride> Out;
		auto Add = [&Out](const FString& Name, EOKMaterialOverrideKind Kind, float Scalar, const FLinearColor& Vector, UTexture* Texture)
		{
			FOKMaterialOverride O;
			O.Parameter = FName(*Name);
			O.Kind = Kind;
			O.Scalar = Scalar;
			O.Vector = Vector;
			O.Texture = Texture;
			Out.Add(O);
		};
		for (int32 K = 0; K < Item.Patterns.Num() && K < 3; ++K)
		{
			const FOKSceneItemPattern& P = Item.Patterns[K];
			UTexture2D* Mask = P.Pattern > 0 ? PatternTexture(P.Pattern) : nullptr;
			if (!Mask) continue;
			const int32 Slot = K + 1;
			Add(FString::Printf(TEXT("_PatternMask%d"), Slot), EOKMaterialOverrideKind::Texture, 0.f, FLinearColor::White, Mask);
			Add(FString::Printf(TEXT("_Patternuv%d"), Slot), EOKMaterialOverrideKind::Vector, 0.f, FLinearColor(P.Uv.X, P.Uv.Y, P.Uv.Z, P.Uv.W), nullptr);
			Add(FString::Printf(TEXT("_patternrotator%d"), Slot), EOKMaterialOverrideKind::Scalar, P.Rotation, FLinearColor::White, nullptr);
			Add(FString::Printf(TEXT("_patternclamp%d"), Slot), EOKMaterialOverrideKind::Scalar, P.bClamp ? 1.f : 0.f, FLinearColor::White, nullptr);
			Add(FString::Printf(TEXT("_Color%d_2"), Slot), EOKMaterialOverrideKind::Color, 0.f, P.Color, nullptr);
		}
		// Studio's item emission colour / power (ItemComponent.SetLineAndEmission), on the materials that have those
		// inputs; the Material Editor edits below still win. (The outline colour goes to the item_draw outline itself.)
		if (Item.EmissionColor.A >= 0.f) Add(TEXT("_EmissionColor"), EOKMaterialOverrideKind::Color, 0.f, FLinearColor(Item.EmissionColor.R, Item.EmissionColor.G, Item.EmissionColor.B, 1.f), nullptr);
		if (Item.EmissionPower >= 0.f) Add(TEXT("_EmissionIntensity"), EOKMaterialOverrideKind::Scalar, Item.EmissionPower, FLinearColor::White, nullptr);
		// Material Editor edits: the named material's property (Material Editor drops the leading underscore). Shader and
		// renderer edits change how the item is built (ItemBuildJson).
		for (const FOKSceneMaterialEdit& E : Item.MaterialEdits)
		{
			if (E.Property.IsEmpty()) continue;
			const FString Name = E.Property.StartsWith(TEXT("_")) ? E.Property : TEXT("_") + E.Property;
			switch (E.Kind)
			{
			case EOKSceneMaterialEditKind::Float: Add(Name, EOKMaterialOverrideKind::Scalar, E.Value.R, E.Value, nullptr); break;
			case EOKSceneMaterialEditKind::Color: Add(Name, EOKMaterialOverrideKind::Color, 0.f, E.Value, nullptr); break;
			case EOKSceneMaterialEditKind::TextureST: Add(Name + TEXT("_ST"), EOKMaterialOverrideKind::Vector, 0.f, E.Value, nullptr); break;
			case EOKSceneMaterialEditKind::Vector: Add(Name, EOKMaterialOverrideKind::Vector, 0.f, E.Value, nullptr); break;
			case EOKSceneMaterialEditKind::Texture:
			{
				const TPair<UTexture2D*, UTexture2D*> Texture = EditTexture(E.Text);
				if (!Texture.Key) continue;
				Add(Name, EOKMaterialOverrideKind::Texture, 0.f, FLinearColor::White, Texture.Key);
				Out.Last().TextureLinear = Texture.Value;
				break;
			}
			default: continue;
			}
			Out.Last().Material = E.Material;
		}
		return Out;
	}

	/** The item open options with the edits that change how it is built: FK, Material Editor shaders and renderers. */
	FString ItemBuildJson(const FOKSceneItem& Item)
	{
		TArray<TSharedPtr<FJsonValue>> Fk, Shaders, Renderers;
		for (const FOKSceneFkBone& B : Item.Fk)
			Fk.Add(MakeShared<FJsonValueArray>(TArray<TSharedPtr<FJsonValue>>{ MakeShared<FJsonValueString>(B.Bone),
				MakeShared<FJsonValueArray>(TArray<TSharedPtr<FJsonValue>>{ MakeShared<FJsonValueNumber>(B.Euler.X), MakeShared<FJsonValueNumber>(B.Euler.Y), MakeShared<FJsonValueNumber>(B.Euler.Z) }) }));
		for (const FOKSceneMaterialEdit& E : Item.MaterialEdits)
		{
			if (E.Kind == EOKSceneMaterialEditKind::Shader && !E.Text.IsEmpty())
				Shaders.Add(MakeShared<FJsonValueArray>(TArray<TSharedPtr<FJsonValue>>{ MakeShared<FJsonValueString>(E.Material), MakeShared<FJsonValueString>(E.Text), MakeShared<FJsonValueNumber>(FMath::RoundToInt(E.Value.R)) }));
			else if (E.Kind == EOKSceneMaterialEditKind::Renderer && !E.Material.IsEmpty())
				Renderers.Add(MakeShared<FJsonValueArray>(TArray<TSharedPtr<FJsonValue>>{ MakeShared<FJsonValueString>(E.Material), MakeShared<FJsonValueString>(E.Property), MakeShared<FJsonValueNumber>(E.Value.R) }));
		}
		FString Json;
		const auto Writer = TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Json);
		if (Shaders.IsEmpty() && Renderers.IsEmpty() && Item.BoneOverrides.IsEmpty() && Item.LightCancel < 0.f)
		{
			if (Fk.IsEmpty()) return FString();
			FJsonSerializer::Serialize(Fk, Writer);
			return Json;
		}
		const TSharedRef<FJsonObject> Material = MakeShared<FJsonObject>();
		Material->SetArrayField(TEXT("shaders"), Shaders);
		Material->SetArrayField(TEXT("renderers"), Renderers);
		// Studio's per-item light cancel overrides _LightCancel on the materials that have it (ItemComponent.SetLineAndEmission).
		if (Item.LightCancel >= 0.f) Material->SetNumberField(TEXT("light_cancel"), Item.LightCancel);
		if (!Item.BoneOverrides.IsEmpty())
		{
			TArray<TSharedPtr<FJsonValue>> BoneTrs;
			for (const FOKSceneBoneTrs& B : Item.BoneOverrides)
			{
				if (B.Bone.IsEmpty() || (!B.bHasPos && !B.bHasRot && !B.bHasScale)) continue;
				TSharedRef<FJsonObject> Entry = MakeShared<FJsonObject>();
				Entry->SetStringField(TEXT("name"), B.Bone);
				if (B.bHasPos) Entry->SetArrayField(TEXT("pos"), { MakeShared<FJsonValueNumber>(B.Pos.X), MakeShared<FJsonValueNumber>(B.Pos.Y), MakeShared<FJsonValueNumber>(B.Pos.Z) });
				if (B.bHasRot) Entry->SetArrayField(TEXT("rot"), { MakeShared<FJsonValueNumber>(B.Euler.X), MakeShared<FJsonValueNumber>(B.Euler.Y), MakeShared<FJsonValueNumber>(B.Euler.Z) });
				if (B.bHasScale) Entry->SetArrayField(TEXT("scale"), { MakeShared<FJsonValueNumber>(B.Scale.X), MakeShared<FJsonValueNumber>(B.Scale.Y), MakeShared<FJsonValueNumber>(B.Scale.Z) });
				BoneTrs.Add(MakeShared<FJsonValueObject>(Entry));
			}
			if (!BoneTrs.IsEmpty()) Material->SetArrayField(TEXT("bone_trs"), BoneTrs);
		}
		const TSharedRef<FJsonObject> Root = MakeShared<FJsonObject>();
		Root->SetArrayField(TEXT("fk"), Fk);
		Root->SetObjectField(TEXT("material"), Material);
		FJsonSerializer::Serialize(Root, Writer);
		return Json;
	}

	// OutActorMs / OutLoadMs: where this call went, for the caller that reports it (the item spawns). Each is added to.
	AKKPreviewActor* SpawnPreview(UWorld* World, FOkSession&& Session, FString& OutError, const TArray<FLinearColor>& ItemColors = {}, const TArray<FOKMaterialOverride>& Overrides = {},
		const FOKSceneItem* Item = nullptr, bool bMap = false, const TMap<FName, FLinearColor>& ShaderGlobals = {}, int32 Ramp = -1, bool bProgressive = false,
		double* OutActorMs = nullptr, double* OutLoadMs = nullptr)
	{
		const double ActorStart = FPlatformTime::Seconds();
		FActorSpawnParameters Params;
		Params.ObjectFlags = RF_Transient;
		AKKPreviewActor* Actor = World->SpawnActor<AKKPreviewActor>(FVector::ZeroVector, FRotator::ZeroRotator, Params);
		if (!Actor) { OutError = TEXT("preview actor not spawned"); return nullptr; }
		Actor->SetActorTickEnabled(false);
		// The scene poses its characters once a frame (AdvanceCharacterFrames, UpdateLooks); loading and animation calls
		// turn the actor's Tick back on for its face clock and shadow, which must not pose them a second time.
		Actor->bSceneDrivenPose = true;
		Actor->Session = MoveTemp(Session);
		Actor->ItemColorOverrides = ItemColors;
		// Maps draw with their own material graphs (their lightmaps and emission are there). Items draw with the game's
		// own item program (the shared parents), with their colours as material overrides and Studio's toon shading.
		Actor->bUseSharedParents = !bMap;
        Actor->bSourceMapShading=bMap;
		Actor->bStudioItemShading = Item != nullptr;
		// Gallery's unshadowed display replaces material shadow colours with
		// white. Studio must retain its authored material lighting instead.
		// Items already retain their material shadows through bStudioItemShading;
		// they must not allocate a character depth capture per scene object.
		if (!bMap) Actor->CharacterDisplayShadowsOverride = Item == nullptr;
		// Items draw from the Studio root: the street's parents plus M_ForgeStudioOpaque, the depth-writing variant of the
		// game's item program (opaque items overlapping each other sort by depth, not by distance).
		if (!bMap) Actor->SharedMaterialRootOverride = TEXT("/Game/IndependentResources/RuntimeMaterials/StudioDisplay31");
		// The scene's shading globals (Studio's _ambientshadowG, _LineColorG, _linewidthG): Studio sets them for everything
		// it draws, characters as well as items.
		if (!bMap) Actor->StudioShaderGlobals = ShaderGlobals;
		// The scene's toon ramp (Studio's global _RampG, an mt_ramp of the game; OKHGShading's kk_<n>).
		if (!bMap && Ramp >= 0)
		{
			// A mod ramp keeps its own number (MoreShadowTypes' 850): its key is <mod>_<n>.
			FString RampKey = FString::Printf(TEXT("kk_%d"), Ramp);
			if (!OKRenderRamps().ContainsByPredicate([&](const FOKRenderRamp& R) { return R.Key == RampKey; }))
				if (const FOKRenderRamp* Mod = OKRenderRamps().FindByPredicate([Suffix = FString::Printf(TEXT("_%d"), Ramp)](const FOKRenderRamp& R) { return R.Key.EndsWith(Suffix); }))
					RampKey = Mod->Key;
			FString RampError;
			Actor->RampOverride = OKLoadRenderRamp(RampKey, RampError);
			if (!Actor->RampOverride) UE_LOG(LogTemp, Warning, TEXT("OK studio: scene ramp %d not loaded: %s"), Ramp, *RampError);
		}
		if (Item)
		{
			// Studio item state the materials are made with: shadow colour, fading, outline (ItemComponent defaults).
			const FOKStudioCatalogItem* Entry = Item->No >= 0 ? FOKStudioCatalog::Get().FindItem(Item->Group, Item->Category, Item->No) : nullptr;
			Actor->ItemShadowColorOverride = Item->ShadowColor;
			Actor->ItemLineColorOverride = Item->LineColor;
			Actor->ItemAlpha = !Entry || Entry->bAlpha ? Item->Alpha : 1.f;
			// The game writes the scene line width to _LineWidthS (ItemComponent.UpdateColor); 0 draws no outline.
			Actor->bItemOutline = Item->LineWidth > 0.f;
		}
		// Before the session loads: the materials are made with these parameters (AKKPreviewActor::MaterialOverrides).
		Actor->MaterialOverrides = Overrides;
		if (OutActorMs) *OutActorMs += (FPlatformTime::Seconds() - ActorStart) * 1000.;
		const double LoadStart = FPlatformTime::Seconds();
		const bool bLoaded = bProgressive ? Actor->BeginSessionLoad(OutError) : Actor->LoadSession(OutError);
		if (OutLoadMs) *OutLoadMs += (FPlatformTime::Seconds() - LoadStart) * 1000.;
		if (!bLoaded) { Actor->Destroy(); return nullptr; }
		// The preview actor's own studio camera is not part of the scene.
		TArray<UCameraComponent*> Cameras;
		Actor->GetComponents(Cameras);
		for (UCameraComponent* Cam : Cameras) Cam->DestroyComponent();
		return Actor;
	}
}

struct AOKSceneActor::FPreparedCharacter
{
	/** What it was opened for: a character changed meanwhile starts over. */
	FString Key;
	FOkSession Session;
	FString Error;
	bool bOpened = false;
	std::atomic<bool> bDone{ false };
	TFuture<void> Opening;
	TWeakObjectPtr<AKKPreviewActor> Actor;
	/** Worker seconds spent opening it, and whether LoadStats has them already. */
	double OpenSeconds = 0.;
	bool bAccounted = false;
};

namespace
{
	FString PrepareKey(const FOKSceneCharacter& C)
	{
		// The appearance edits as a hash, not as their text: this key is printed into the log and used as a cache
		// key, and the edits are a JSON array that grows with every change the person makes.
		return FString::Printf(TEXT("%s|%d|%s|%s|%s|%s|%s"), *C.Card, C.Outfit, *BytesToHex(C.ClothesStates.GetData(), C.ClothesStates.Num()), *StatusJson(C), *C.HairDeck, *C.HairDeckOpts,
			C.AppearanceOps.IsEmpty() ? TEXT("") : *FMD5::HashAnsiString(*C.AppearanceOps));
	}

	/** The character's HairDeck hair in place of the card's (before the session's meshes are made). */
	void ApplyHairDeck(FOkSession& Session, const FOKSceneCharacter& C, const FString& Name)
	{
		if (C.HairDeck.IsEmpty()) return;
		const FString Path = FPaths::IsRelative(C.HairDeck) ? FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / C.HairDeck) : C.HairDeck;
		FString Report;
		if (Session.ApplyHairDeck(Path, C.HairDeckOpts, Report)) { UE_LOG(LogTemp, Display, TEXT("OK studio: %s HairDeck hair %s"), *Name, *Report); }
		else { UE_LOG(LogTemp, Warning, TEXT("OK studio: %s HairDeck hair not applied (%s): %s"), *Name, *Path, *Report); }
	}
}

struct AOKSceneActor::FPreparedMap
{
	struct FRoot
	{
		FString Root, Error;
		FOkSession Session;
		bool bOpened = false;
		TWeakObjectPtr<AKKPreviewActor> Actor;
	};
	int32 No = -1;
	TArray<FRoot> Roots;
	/** The roots opened so far, in order: the frame builds one while the thread opens the next. */
	std::atomic<int32> Opened{ 0 };
	std::atomic<bool> bStop{ false };
	std::atomic<bool> bDone{ false };
	TFuture<void> Opening;
	int32 Next = 0;
};

/** A frame's share of taking the map's roots and the characters' sessions a step further while a scene opens. It used
 *  to be 30 ms, which kept each frame short but made the load wait for hundreds of them: a frame of the opening scene
 *  costs 20 ms or more on its own (the renderer, the engine's tick), so most of a map-heavy scene's load was that
 *  overhead, not the work. Nothing can be worked on until the scene is up, so the slices are longer now. */
static TAutoConsoleVariable<int32> CVarOkStudioOpenSliceMs(TEXT("ok.Studio.OpenSliceMs"), 120,
	TEXT("Milliseconds a frame may spend loading a character's or the map's session while a scene opens (30 was the old behaviour)."));

double AOKSceneActor::OpenSliceSeconds()
{
	return FMath::Clamp(CVarOkStudioOpenSliceMs.GetValueOnGameThread(), 5, 2000) / 1000.;
}

/** Objects built per Sync, and the time one Sync may spend building. 24 objects a frame was right when every item
 *  opened its own session in the frame; with the sessions opened on workers an item costs a few milliseconds, so a
 *  scene of thousands waited on hundreds of frames whose own cost (the renderer, and the Sync loop over every object)
 *  was most of the load. 0 keeps the actor's BuildsPerFrame. */
static TAutoConsoleVariable<int32> CVarOkStudioBuildsPerFrame(TEXT("ok.Studio.BuildsPerFrame"), 96,
	TEXT("Objects built per Sync while a scene opens (0: the scene actor's own BuildsPerFrame, 24)."));
static TAutoConsoleVariable<int32> CVarOkStudioBuildSliceMs(TEXT("ok.Studio.BuildSliceMs"), 250,
	TEXT("Milliseconds one Sync may spend building objects before the rest wait for the next frame."));
/** Tick opens the id index (FFindScope) for the passes below Sync, but Sync itself runs above that scope and so looked
 *  every object and every one of its parents up with a linear scan of Objects. In a scene of thousands that is
 *  quadratic, and Sync runs once per frame for as many frames as the build budget needs. 0 goes back to the scan. */
/*  Measured on 2026-11-18 (Docs/OK_STUDIO_SCENE_LOAD_PERF_20261117.md): with the index the lookups cost 1.2 s instead
 *  of 24.5 s and Sync itself 16 s less, but the whole open took 24.7% LONGER, because a cheaper Sync means shorter
 *  frames, an item is built in the frame its worker has it ready, and every frame redraws the half-built scene for
 *  80 ms. So this stays off: Sync being faster is measured, the open being faster is not.
 *  A single run with ok.Studio.LoadSkipDraw on then said 86.3 s without the index against 86.9 s with it, and I wrote
 *  that down as "the index wins nothing". Three interleaved pairs later the same day say the opposite, and they do not
 *  overlap at all: 72.9 / 76.1 / 78.3 s with it against 86.5 / 87.7 / 93.0 s without, -13.2% on the median, Sync itself
 *  -30%. The one run was the noise, not the answer.
 *  Why it needed the other switch: the index makes Sync cheap, which makes frames short, which doubles their number
 *  (408 -> 866); while each frame also redrew the half-built scene for 80 ms that cost more than the index saved.
 *  With the drawing skipped a frame costs ~24 ms, and the saving survives. The two only pay off together.
 *  Correctness is verified by OpenKoikatsu.Studio.SceneFindIndex (indexed answers against scanned ones for every
 *  object, a hidden parent, an id that is not there, nested scopes, and objects added or removed inside and between
 *  scopes). 0 goes back to the scan. */
static TAutoConsoleVariable<int32> CVarOkStudioSyncFindIndex(TEXT("ok.Studio.SyncFindIndex"), 1,
	TEXT("Sync looks objects up through the id index instead of scanning (0: scan, as before)."));
/** While a scene builds, cap the frame rate to this (0: no cap). The load is paced by the workers opening items, so
 *  the frames in between only redraw the half-built scene; drawing it fewer times leaves the workers more of the CPU. */
static TAutoConsoleVariable<int32> CVarOkStudioLoadMaxFps(TEXT("ok.Studio.LoadMaxFps"), 0,
	TEXT("Frame rate cap while a scene is building (0: no cap). Put back as the scene finishes."));
/** The more direct form of the same idea: while a scene builds, do not draw the world at all. A capped frame rate
 *  still draws the half-built scene, just less often, and it also slows the Tick that builds the next objects; this
 *  skips only the drawing, so the game thread keeps building at full rate and the frames cost what Sync costs.
 *  What the viewport shows while this is on is NOT the frame before the load: UGameViewportClient::Draw clears the
 *  scene canvas every frame when world rendering is off (GameViewportClient.cpp:1985), so the world goes blank and
 *  only what draws after it (the UI, and the on-screen progress below) is left. A blank viewport for a minute and a
 *  half reads as a hang, so this default depends on SOKStudioLoadOverlay showing progress while the scene builds
 *  (photographed at 1920x1080 and 1280x720 on 2026-11-18). If that overlay goes away, this goes back to 0.
 *  Measured 2026-11-18 on a scene of 8806 objects, cold, one run per cell (Docs/OK_STUDIO_SCENE_LOAD_PERF_20261117.md):
 *  122.8 s drawing against 86.3 s not drawing, -29.7%, and the cost of a build frame outside Sync falls from 75.5 ms to
 *  22.7 ms, which is the 36 s. It costs the live picture of the scene assembling: until it is built the viewport holds
 *  the frame before the load. 0 draws it as before. */
/** Sync's per-object timers (sync_same_ms, sync_gate_ms, sync_live_ms, sync_world_ms, sync_place_ms). They are two
 *  clock reads per object per Sync each, tens of millions on a big scene, so they are measurable themselves: set this
 *  to 0 and compare sync_ms to find out how much of a reading is the reading. */
static TAutoConsoleVariable<int32> CVarOkStudioSyncDetailTimers(TEXT("ok.Studio.SyncDetailTimers"), 1,
	TEXT("Sync's per-object timers (0: only the totals, no per-object clock reads)."));
static TAutoConsoleVariable<int32> CVarOkStudioLoadSkipDraw(TEXT("ok.Studio.LoadSkipDraw"), 1,
	TEXT("Do not draw the world while a scene is building (0: draw, as before; the scene then appears piece by piece)."));
int32 AOKSceneActor::ObjectBuildBudget()
{
	return FMath::Clamp(CVarOkStudioBuildsPerFrame.GetValueOnGameThread(), 0, 4096);
}

double AOKSceneActor::BuildSliceSeconds()
{
	return FMath::Clamp(CVarOkStudioBuildSliceMs.GetValueOnGameThread(), 10, 5000) / 1000.;
}

int32 AOKSceneActor::PreparingMap() const { return PreparedMap ? PreparedMap->No : -1; }

void AOKSceneActor::PrepareMap(int32 No)
{
	if (PreparingMap() == No) return;
	StopMapPrepare();
	const FOKStudioCatalogMap* Entry = FOKStudioCatalog::Get().FindMap(No);
	if (!Entry) return;
	TSharedPtr<FPreparedMap> M = MakeShared<FPreparedMap>();
	M->No = No;
	for (const FString& Root : Entry->Roots) M->Roots.AddDefaulted_GetRef().Root = Root;
	M->Opening = AsyncThread([M, Library = LibraryDirectory(), Model = Entry->Model]
	{
		for (int32 I = 0; I < M->Roots.Num() && !M->bStop; ++I)
		{
			FPreparedMap::FRoot& R = M->Roots[I];
			R.bOpened = R.Session.OpenOkModel(Library, Model, R.Root, false, R.Error);
			M->Opened = I + 1;
		}
		M->bDone = true;
	}, 16 * 1024 * 1024);
	PreparedMap = M;
}

void AOKSceneActor::StopMapPrepare()
{
	if (!PreparedMap) return;
	PreparedMap->bStop = true;
	for (FPreparedMap::FRoot& R : PreparedMap->Roots) if (R.Actor.IsValid()) R.Actor->Destroy();
	if (!PreparedMap->bDone) DroppedMaps.Add(PreparedMap);
	PreparedMap.Reset();
}

bool AOKSceneActor::ContinueMapPrepare()
{
	DroppedMaps.RemoveAll([](const TSharedPtr<FPreparedMap>& M) { return M->bDone.load(); });
	if (!PreparedMap) return false;
	FPreparedMap& M = *PreparedMap;
	const double Start = FPlatformTime::Seconds();
	// However this returns, the slice's game-thread time is the map's share of the load (OKStudio.ProfileSceneLoad).
	struct FAccount { double* Out; double Start; ~FAccount() { *Out += (FPlatformTime::Seconds() - Start) * 1000.; } } Account{ &LoadStats.MapContinueMs, Start };
	while (M.Next < M.Opened.load())
	{
		FPreparedMap::FRoot& R = M.Roots[M.Next];
		FString Error;
		if (R.bOpened && !R.Actor.IsValid())
		{
			AKKPreviewActor* Spawned = SpawnPreview(GetWorld(), MoveTemp(R.Session), Error, {}, {}, nullptr, true, {}, -1, true);
			R.bOpened = Spawned != nullptr;
			if (Spawned) { Spawned->SetActorHiddenInGame(true); R.Actor = Spawned; }
		}
		// A root that did not open or start: SyncMap tries it by itself and says why.
		AKKPreviewActor* Actor = R.Actor.Get();
		while (Actor && !Actor->IsSessionLoadComplete())
		{
			if (FPlatformTime::Seconds() - Start >= OpenSliceSeconds()) return false;
			if (!Actor->ContinueSessionLoad(Error)) { Actor->Destroy(); R.Actor = nullptr; Actor = nullptr; R.bOpened = false; }
		}
		++M.Next;
		if (FPlatformTime::Seconds() - Start >= OpenSliceSeconds()) break;
	}
	return M.bDone && M.Next == M.Roots.Num();
}

/** Characters opening at once while a scene is built. One at a time left the game thread waiting on a single worker
 *  (a scene of 21 characters spent 10 of its 42 seconds there); more than a few hold more sessions in memory at once. */
static TAutoConsoleVariable<int32> CVarOkStudioCharacterOpensAhead(TEXT("ok.Studio.CharacterOpensAhead"), 3,
	TEXT("Character sessions opened on the workers at once while a scene is built (1 is one after another)."));

int32 AOKSceneActor::CharacterOpensAhead()
{
	return FMath::Clamp(CVarOkStudioCharacterOpensAhead.GetValueOnGameThread(), 1, 8);
}

int32 AOKSceneActor::OpeningCharacters() const
{
	int32 Opening = 0;
	for (const auto& Pair : Prepared) if (!Pair.Value->bDone) ++Opening;
	return Opening;
}

struct AOKSceneActor::FPreparedItem
{
	/** What it was opened for: an item changed meanwhile starts over. */
	FString Key;
	FOkSession Session;
	FString Error;
	bool bOpened = false;
	std::atomic<bool> bDone{ false };
	TFuture<void> Opening;
	double OpenSeconds = 0.;
};

/** Item sessions opening at once while a scene is built. The game thread used to call OpenOkModelFk itself for every
 *  item in the frame that showed it; the workers open them ahead instead, and the frame only makes the Unreal meshes.
 *  Memory: an opened item session carries its decoded material textures until its frame builds it, and up to
 *  `Ahead * 3` of them wait at once (that cap does not grow with the scene). Measured on a 634-item scene: 8 peaked at
 *  16.5 GB and loaded in 27.4 s, 4 peaked at 16.4 GB and took 40.7 s, and the same scene with none of this pipelining
 *  peaked at 16.1 GB. Lowering it buys almost nothing and costs a third of the load, so it is a way out for a machine
 *  that actually runs out, not a setting to turn down by default (Docs/OK_STUDIO_SCENE_LOAD_PERF_20261117.md). */
static TAutoConsoleVariable<int32> CVarOkStudioItemOpensAhead(TEXT("ok.Studio.ItemOpensAhead"), 8,
	TEXT("Item sessions opened on the workers at once while a scene is built (lower only to save memory: 4 costs a third of the load for 0.1 GB; 0: opened in the frame that builds them)."));

int32 AOKSceneActor::ItemOpensAhead()
{
	return FMath::Clamp(CVarOkStudioItemOpensAhead.GetValueOnGameThread(), 0, 32);
}

/** 0 opens each item on a thread of its own, the way this worked before 2026-11-20. That cost 1.88 ms of the game
 *  thread per item -- 11.0 of the 11.6 s SyncGateMs on the 8806-object scene -- because FRunnableThread::Create
 *  waits for the new thread to start running and eight decode workers were already on the machine. It is here to
 *  measure that difference again; the open itself is the same work either way. */
static TAutoConsoleVariable<int32> CVarOkStudioItemOpenPool(TEXT("ok.Studio.ItemOpenPool"), 1,
	TEXT("Open item sessions on a kept pool of threads (0: a new thread per item, as before 2026-11-20)."));

FQueuedThreadPool* AOKSceneActor::ItemOpenThreads()
{
	if (ItemOpenPool) return ItemOpenPool;
	FQueuedThreadPool* Pool = FQueuedThreadPool::Allocate();
	// The stack an item open had on its own thread, and as many threads as the cap lets open at once.
	if (!Pool->Create(FMath::Max(ItemOpensAhead(), 1), 4 * 1024 * 1024, TPri_Normal, TEXT("OKStudioItemOpen")))
	{
		delete Pool;
		return nullptr;
	}
	ItemOpenPool = Pool;
	return ItemOpenPool;
}

FString AOKSceneActor::ItemPrepareKey(const FOKSceneItem& Item, const FString& Model, const FString& Prefab) const
{
	return Model + TEXT("|") + Prefab + TEXT("|") + ItemBuildJson(Item);
}

void AOKSceneActor::DropPreparedItem(int32 Id)
{
	TSharedPtr<FPreparedItem> P;
	if (!PreparedItems.RemoveAndCopyValue(Id, P)) return;
	if (P->Opening.IsValid()) P->Opening.Wait();
}

bool AOKSceneActor::PrepareItem(const FOKSceneObject& Object)
{
	const int32 Ahead = ItemOpensAhead();
	if (Ahead <= 0) return true;
	if (bSyncDetailTimers) ++LoadStats.GateCalls;
	TSharedPtr<FPreparedItem> P = PreparedItems.FindRef(Object.Id);
	if (!P)
	{
		// No room: told before the item's model and build options are worked out, because a Sync of a scene with
		// thousands of items asks for every one of them. The caps are the opens in flight and the sessions opened but
		// not built yet (the frames build far fewer than the workers can open).
		// Counting the opens in flight used to be this loop, run for every unbuilt item of every Sync: on a scene of
		// 6816 items over ~850 frames that is 5.8M scans of the map, and sync_gate_ms measured it at 20.5-23.8 s of
		// an 85 s open (2026-11-18). The count changes in exactly two ways: this function starts an open (counted
		// below), or a worker finishes one (bDone, on its own thread). So it is recomputed once a frame and kept
		// exact for the first; the second only makes the number one frame stale, which can delay an item's open by a
		// frame and nothing else.
		if (OpeningItemsFrame != GFrameCounter)
		{
			OpeningItemsFrame = GFrameCounter;
			OpeningItems = 0;
			for (const auto& Pair : PreparedItems) if (!Pair.Value->bDone) ++OpeningItems;
		}
		if (OpeningItems >= Ahead || PreparedItems.Num() >= Ahead * 3)
		{
			if (bSyncDetailTimers) ++LoadStats.GateCapped;
			return false;
		}
	}
	FString Model, Prefab, ModelError;
	// Not a model this build can find: Build says why, in the frame, as it did before.
	const double ModelStart = bSyncDetailTimers ? FPlatformTime::Seconds() : 0.;
	const bool bHasModel = ItemModel(Object.Item, Model, Prefab, ModelError);
	if (bSyncDetailTimers) LoadStats.SyncGateModelMs += (FPlatformTime::Seconds() - ModelStart) * 1000.;
	if (!bHasModel) return true;
	const double KeyStart = bSyncDetailTimers ? FPlatformTime::Seconds() : 0.;
	const FString Key = ItemPrepareKey(Object.Item, Model, Prefab);
	if (bSyncDetailTimers) { LoadStats.SyncGateKeyMs += (FPlatformTime::Seconds() - KeyStart) * 1000.; ++LoadStats.GateKeys; }
	if (P && P->Key != Key) { DropPreparedItem(Object.Id); P.Reset(); }
	if (P) return P->bDone;
	const double OpenStart = bSyncDetailTimers ? FPlatformTime::Seconds() : 0.;
	P = MakeShared<FPreparedItem>();
	P->Key = Key;
	auto OpenWork = [P, Library = LibraryDirectory(), Model, Prefab, Json = ItemBuildJson(Object.Item)]
	{
		const double Start = FPlatformTime::Seconds();
		P->bOpened = P->Session.OpenOkModelFk(Library, Model, Prefab, Json, P->Error);
		// The material bytes as well, as a character's open does. The frame that builds the item would otherwise call
		// PrepareRuntimeMaterials itself from OKPrepareCookedRole: 7.8 of the 10.1 seconds the 634 items of a scene
		// cost the game thread were that one call (F-sceneload, 2026-11-17).
		FString MaterialError;
		if (P->bOpened && !P->Session.PrepareRuntimeMaterials(MaterialError, true)) UE_LOG(LogTemp, Warning, TEXT("OK studio: item materials not prepared: %s"), *MaterialError);
		P->OpenSeconds = FPlatformTime::Seconds() - Start;
		P->bDone = true;
	};
	const double SpawnStart = bSyncDetailTimers ? FPlatformTime::Seconds() : 0.;
	// A pool thread where there is one: asking the engine for a thread per item is what SyncGateMs mostly was.
	FQueuedThreadPool* const Pool = CVarOkStudioItemOpenPool.GetValueOnGameThread() != 0 ? ItemOpenThreads() : nullptr;
	P->Opening = Pool ? AsyncPool(*Pool, MoveTemp(OpenWork)) : AsyncThread(MoveTemp(OpenWork), 4 * 1024 * 1024);
	if (bSyncDetailTimers) LoadStats.SyncGateSpawnMs += (FPlatformTime::Seconds() - SpawnStart) * 1000.;
	PreparedItems.Add(Object.Id, P);
	if (bSyncDetailTimers) { LoadStats.SyncGateOpenMs += (FPlatformTime::Seconds() - OpenStart) * 1000.; ++LoadStats.GateOpens; }
	// This frame's count knows about the open it just started, so the cap still holds within one Sync.
	if (OpeningItemsFrame == GFrameCounter) ++OpeningItems;
	return false;
}

void AOKSceneActor::StartCharacterOpen(const FOKSceneObject& Object)
{
	const FOKSceneCharacter& C = Object.Character;
	TSharedPtr<FPreparedCharacter> P = MakeShared<FPreparedCharacter>();
	P->Key = PrepareKey(C);
	TArray<uint8> States = C.ClothesStates;
	States.SetNumZeroed(9);
	// The work card for a character who carries appearance edits is made on this worker too: it is one patch of her
	// card (0.30 s), and this is the path that opens ahead of the frame, so the game thread must not pay for it.
	P->Opening = AsyncThread([P, Id = Object.Id, Character = Object.Character, Outfit = C.Outfit, States = MoveTemp(States), Status = StatusJson(C)]
	{
		const double OpenStart = FPlatformTime::Seconds();
		const FString Card = CardToOpen(Id, Character, P->Error);
		if (Card.IsEmpty()) { P->bOpened = false; P->OpenSeconds = FPlatformTime::Seconds() - OpenStart; P->bDone = true; return; }
		// A Studio add: his son gate is closed (Studio/AddObjectMale.cs:133). Set on this worker, the thread that opens,
		// and cleared by the scope on every way out: the worker is pooled (FSonGateStudioScope).
		FSonGateStudioScope SonGate(true);
		P->bOpened = P->Session.Open(FString(), Card, Outfit, P->Error, States.GetData(), Status);
		// The material bytes as well, as the one-to-one scene does: on the game thread this was the 1 to 6 s frame left.
		FString MaterialError;
		if (P->bOpened && !P->Session.PrepareRuntimeMaterials(MaterialError, true)) UE_LOG(LogTemp, Warning, TEXT("OK studio: materials not prepared: %s"), *MaterialError);
		P->OpenSeconds = FPlatformTime::Seconds() - OpenStart;
		P->bDone = true;
	}, 16 * 1024 * 1024);
	Prepared.Add(Object.Id, P);
}

void AOKSceneActor::DropPrepared(int32 Id)
{
	TSharedPtr<FPreparedCharacter> P;
	if (!Prepared.RemoveAndCopyValue(Id, P)) return;
	if (P->Opening.IsValid()) P->Opening.Wait();
	if (AKKPreviewActor* Actor = P->Actor.Get()) Actor->Destroy();
	// After the wait, never before it: the worker above may still be reading the work card it wrote.
	DropAppearanceWork(Id);
}

bool AOKSceneActor::PrepareCharacter(const FOKSceneObject& Object)
{
	TSharedPtr<FPreparedCharacter> P = Prepared.FindRef(Object.Id);
	if (P && P->Key != PrepareKey(Object.Character)) { DropPrepared(Object.Id); P.Reset(); }
	if (!P)
	{
		// Room on the workers (ok.Studio.CharacterOpensAhead); otherwise the ones already opening come first.
		if (OpeningCharacters() >= CharacterOpensAhead()) return false;
		StartCharacterOpen(Object);
		return false;
	}
	if (!P->bDone) return false;
	if (!P->bAccounted) { P->bAccounted = true; LoadStats.CharacterOpenMs += P->OpenSeconds * 1000.; }
	FString Error;
	AKKPreviewActor* Actor = P->Actor.Get();
	if (P->bOpened && !Actor)
	{
		ApplyHairDeck(P->Session, Object.Character, Object.Name);
		Actor = SpawnPreview(GetWorld(), MoveTemp(P->Session), Error, {}, {}, nullptr, false,
			Document ? Document->Post.ShaderGlobals() : TMap<FName, FLinearColor>(), Document ? Document->Post.RampG : -1, true);
		if (Actor) { Actor->SetActorHiddenInGame(true); P->Actor = Actor; }
	}
	// It did not open or start: Build tries by itself and says why.
	if (!Actor) { DropPrepared(Object.Id); return true; }
	const double Start = FPlatformTime::Seconds();
	while (!Actor->IsSessionLoadComplete() && FPlatformTime::Seconds() - Start < OpenSliceSeconds())
		if (!Actor->ContinueSessionLoad(Error)) { LoadStats.CharacterContinueMs += (FPlatformTime::Seconds() - Start) * 1000.; DropPrepared(Object.Id); return true; }
	LoadStats.CharacterContinueMs += (FPlatformTime::Seconds() - Start) * 1000.;
	return Actor->IsSessionLoadComplete();
}

bool AOKSceneActor::ItemModel(const FOKSceneItem& Item, FString& OutModel, FString& OutPrefab, FString& OutError)
{
	OutModel = Item.Model;
	OutPrefab = Item.Prefab;
	// A catalogue item names its library model and prefab.
	if (Item.No >= 0)
	{
		const FOKStudioCatalogItem* Entry = FOKStudioCatalog::Get().FindItem(Item.Group, Item.Category, Item.No);
		if (!Entry) { OutError = FString::Printf(TEXT("no studio item %d/%d/%d (%s)"), Item.Group, Item.Category, Item.No, *FOKStudioCatalog::Get().Error); return false; }
		OutModel = Entry->Model;
		OutPrefab = Entry->Prefab;
	}
	if (OutPrefab.IsEmpty()) OutPrefab = FirstPrefab(LibraryDirectory(), OutModel);
	if (OutPrefab.IsEmpty()) { OutError = TEXT("model has no prefab: ") + OutModel; return false; }
	return true;
}


bool AOKSceneActor::Build(const FOKSceneObject& Object, FShown& Out, FString& OutError)
{
	Out.Kind = Object.Kind;
	Out.Character = Object.Character;
	Out.Item = Object.Item;
	Out.Light = Object.Light;
	Out.Time = Object.Character.Time;
	UWorld* World = GetWorld();
	if (!World) { OutError = TEXT("no world"); return false; }
	switch (Object.Kind)
	{
	case EOKSceneObjectKind::Character:
	{
		if (Object.Character.Card.IsEmpty()) { OutError = TEXT("no card"); return false; }
		AKKPreviewActor* Actor = nullptr;
		const TSharedPtr<FPreparedCharacter> Ready = Prepared.FindRef(Object.Id);
		if (Ready && Ready->Actor.IsValid() && Ready->Actor->IsSessionLoadComplete() && Ready->Key == PrepareKey(Object.Character))
		{
			Actor = Ready->Actor.Get();
			Actor->SetActorHiddenInGame(false);
			Prepared.Remove(Object.Id);
		}
		else
		{
			DropPrepared(Object.Id);
			TArray<uint8> States = Object.Character.ClothesStates;
			States.SetNumZeroed(9);
			FOkSession Session;
			// An OK card opens from the OK base library and its pack; an original KKS card from the library plus its zipmods.
			const double OpenStart = FPlatformTime::Seconds();
			const FString Card = CardToOpen(Object.Id, Object.Character, OutError);
			if (Card.IsEmpty()) return false;
			bool bOpenedHere;
			{
				// A Studio add, on the thread that opens (here the game thread); the scope clears it at the brace.
				FSonGateStudioScope SonGate(true);
				bOpenedHere = Session.Open(FString(), Card, Object.Character.Outfit, OutError, States.GetData(), StatusJson(Object.Character));
			}
			if (!bOpenedHere) return false;
			UE_LOG(LogTemp, Display, TEXT("OK studio: %s session opened in %.2f s"), *Object.Name, FPlatformTime::Seconds() - OpenStart);
			ApplyHairDeck(Session, Object.Character, Object.Name);
			Actor = SpawnPreview(World, MoveTemp(Session), OutError, {}, {}, nullptr, false,
				Document ? Document->Post.ShaderGlobals() : TMap<FName, FLinearColor>(), Document ? Document->Post.RampG : -1);
			if (!Actor) return false;
		}
		Out.Preview = Actor;
		// Private-rig parts (hair, skirts, accessories) skinned on the GPU as in the one-to-one interaction scene: their
		// streams cost the game thread a third of the CPU path (OK_STUDIO_GPU_PLAYBACK=0 keeps the CPU path).
		static const bool bGpuPlayback = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_STUDIO_GPU_PLAYBACK")) != TEXT("0");
		Actor->bUsePrivateGpuPlayback = bGpuPlayback;
		if (Object.Character.StudioAnimeNo >= 0)
		{
			ActiveVmdSources.Remove(Object.Id);
			// A Studio animation of the OK animation library (no Unity bundles).
			const FOKSceneCharacter& C = Object.Character;
			const FOKStudioAnim* Entry = FOKStudioCatalog::Get().FindAnim(C.StudioAnimeKind, C.StudioAnimeGroup, C.StudioAnimeCategory, C.StudioAnimeNo);
			FString AnimError;
			UOKAnimSequence* Seq = Entry && !Entry->File.IsEmpty() ? UOKAnimationLibrary::LoadOkAnimFile(LibraryDirectory() / Entry->File, nullptr, NAME_None, AnimError) : nullptr;
			// An H motion with variants blends them at the character's Studio controls (ApplyCharacterState sets them).
			TSharedPtr<FOkAnimPlayer> Player = Seq && !Entry->Variants.IsEmpty() ? StudioBlendPlayer(*Entry, AnimError) : nullptr;
			const bool bBlend = Player.IsValid();
			if (!Player && Seq) Player = Seq->CreatePlayer(AnimError);
			if (Player && Actor->SetOkAnimation(Player, false))
			{
				Actor->PoseMode = 3;
				Out.StudioAnim.Reset(Seq);
				if (bBlend) { Out.BlendControls = Entry->Controls; Out.BlendDefaults = Entry->ControlDefaults; Out.AppliedBlend.Init(-1.f, Entry->Controls.Num()); }
			}
			else Errors.Add(Object.Id, FString::Printf(TEXT("studio animation %d/%d/%d/%d not playable: %s"), C.StudioAnimeKind, C.StudioAnimeGroup, C.StudioAnimeCategory, C.StudioAnimeNo, Entry ? (Entry->File.IsEmpty() ? TEXT("not converted") : *AnimError) : TEXT("not in the library")));
		}
		else if (!Object.Character.AnimFile.IsEmpty())
		{
			if (const FActiveVmdSource* VmdSrc = ActiveVmdSources.Find(Object.Id))
			{
				if (Object.Character.AnimFile == VmdSrc->OkAnimRelPath && FPaths::FileExists(VmdSrc->VmdFile))
				{
					const float ObjScaleY = FMath::Max(float(Object.Transform.GetScale3D().Z), 0.001f);
					const FString ParamsJson = FString::Printf(TEXT("{\"obj_scale_y\":%.6f}"), ObjScaleY);
					TArray<uint8> ReSolvedBytes;
					if (FOkAnimBridge::FromVmd(&Actor->Session, VmdSrc->VmdFile, ParamsJson, ReSolvedBytes))
					{
						const FString AbsOut = FPaths::IsRelative(Object.Character.AnimFile) ? FPaths::ProjectDir() / Object.Character.AnimFile : Object.Character.AnimFile;
						IFileManager::Get().MakeDirectory(*FPaths::GetPath(AbsOut), true);
						FFileHelper::SaveArrayToFile(ReSolvedBytes, *AbsOut);
					}
				}
				else
				{
					ActiveVmdSources.Remove(Object.Id);
				}
			}
			// An .okanim file of its own (a video motion, an exported timeline).
			const FString File = FPaths::IsRelative(Object.Character.AnimFile) ? FPaths::ProjectDir() / Object.Character.AnimFile : Object.Character.AnimFile;
			FString AnimError;
			// A video motion (Tools/video_motion) is a session clip (OKCLIP01), played by the character's own session
			// under its "video:|<name>" key; the OK animation library's files (OKANIM) play through an anim player.
			TArray<uint8> Magic;
			const bool bVideo = FFileHelper::LoadFileToArray(Magic, *File, FILEREAD_Silent) && Magic.Num() >= 8 && FMemory::Memcmp(Magic.GetData(), "OKCLIP01", 8) == 0;
			if (bVideo)
			{
				const bool bInVideoDir = FPaths::IsSamePath(FPaths::GetPath(FPaths::ConvertRelativePathToFull(File)), FPaths::ConvertRelativePathToFull(FOkSession::VideoMotionDirectory()));
				if (!bInVideoDir || !Actor->SetGameAnimation(TEXT("video:|") + FPaths::GetBaseFilename(File)))
					Errors.Add(Object.Id, FString::Printf(TEXT("video motion %s not playable%s"), *Object.Character.AnimFile, bInVideoDir ? TEXT("") : TEXT(" (only Saved/VideoMotions plays)")));
			}
			else
			{
				UOKAnimSequence* Seq = UOKAnimationLibrary::LoadOkAnimFile(File, nullptr, NAME_None, AnimError);
				const TSharedPtr<FOkAnimPlayer> Player = Seq ? Seq->CreatePlayer(AnimError) : nullptr;
				if (Player && Actor->SetOkAnimation(Player, false)) { Actor->PoseMode = 3; Out.StudioAnim.Reset(Seq); }
				else Errors.Add(Object.Id, FString::Printf(TEXT("animation file %s not playable: %s"), *Object.Character.AnimFile, *AnimError));
			}
			if (Errors.Contains(Object.Id)) UE_LOG(LogTemp, Warning, TEXT("OK studio: %s: %s"), *Object.Name, *Errors[Object.Id]);
		}
		else if (Object.Character.Animation.IsValid())
		{
			ActiveVmdSources.Remove(Object.Id);
			const UOKAnimationAsset* Anim = Cast<UOKAnimationAsset>(Object.Character.Animation.TryLoad());
			FString AnimError;
			const TSharedPtr<FOkAnimPlayer> Player = Anim ? Anim->CreatePlayer(AnimError) : nullptr;
			if (Player && Actor->SetOkAnimation(Player, false)) Actor->PoseMode = 3;
			else Errors.Add(Object.Id, TEXT("animation not playable: ") + (Anim ? AnimError : Object.Character.Animation.ToString()));
		}
		return true;
	}
	case EOKSceneObjectKind::Item:
	{
		FString Model, Prefab;
		const double ModelStart = FPlatformTime::Seconds();
		if (!ItemModel(Object.Item, Model, Prefab, OutError)) return false;
		const double OpenStart = FPlatformTime::Seconds();
		LoadStats.ItemModelMs += (OpenStart - ModelStart) * 1000.;
		// Item FK turns the item's bones before its meshes are baked; Material Editor shader and renderer edits apply then too.
		FOkSession Session;
		bool bOpened = false;
		// Opened ahead on a worker (PrepareItem) while earlier frames built the items before it.
		const TSharedPtr<FPreparedItem> ReadyItem = PreparedItems.FindRef(Object.Id);
		if (ReadyItem && ReadyItem->bDone && ReadyItem->Key == ItemPrepareKey(Object.Item, Model, Prefab))
		{
			Session = MoveTemp(ReadyItem->Session);
			bOpened = ReadyItem->bOpened;
			OutError = ReadyItem->Error;
			LoadStats.ItemOpenWorkerMs += ReadyItem->OpenSeconds * 1000.;
			PreparedItems.Remove(Object.Id);
		}
		else
		{
			DropPreparedItem(Object.Id);
			bOpened = Session.OpenOkModelFk(LibraryDirectory(), Model, Prefab, ItemBuildJson(Object.Item), OutError);
		}
		if (!bOpened)
		{
			LoadStats.ItemOpenMs += (FPlatformTime::Seconds() - OpenStart) * 1000.;
			// Studio's helper items draw nothing in the game either (a turning pivot "obj無し", a 3D sound emitter): only a
			// place for their children, which the document already keeps. Not an error.
			if (OutError.Contains(TEXT("has no meshes")))
			{
				OutError.Reset();
				const double CamerasStart = FPlatformTime::Seconds();
				AddRenderCamera(Model, Prefab, Out);
				LoadStats.ItemCamerasMs += (FPlatformTime::Seconds() - CamerasStart) * 1000.;
				return true;
			}
			return false;
		}
		LoadStats.ItemOpenMs += (FPlatformTime::Seconds() - OpenStart) * 1000.;
		// A mod item made entirely with Unity's Standard shader (buildings, ground pieces) is lit as Standard is: the
		// item program's toon shading ignores its _Color, _Metallic and the light's angle (83283571_p1's concrete ground
		// under the water drew 1.8 times the native brightness). It draws with the map materials' Standard graph instead,
		// still on the items' lighting channel (Studio's character light).
		bool bStandardItem = Session.PartCount() > 0;
		for (int32 Part = 0; Part < Session.PartCount() && bStandardItem; ++Part)
			bStandardItem = Session.MaterialShaderName(Part).StartsWith(TEXT("Standard"), ESearchCase::IgnoreCase);
		const TArray<FOKMaterialOverride> Overrides = PatternOverrides(Object.Item);
		const double SpawnStart = FPlatformTime::Seconds();
		AKKPreviewActor* Actor = SpawnPreview(World, MoveTemp(Session), OutError, Object.Item.Colors, Overrides, &Object.Item, bStandardItem,
			Document ? Document->Post.ShaderGlobals() : TMap<FName, FLinearColor>(), Document ? Document->Post.RampG : -1, false,
			&LoadStats.ItemSpawnActorMs, &LoadStats.ItemSpawnLoadMs);
		LoadStats.ItemSpawnMs += (FPlatformTime::Seconds() - SpawnStart) * 1000.;
		if (!Actor) return false;
		// What kind of item this was, for the question of how much two spawns could share. Outside the timer above,
		// and only while the detail timers are on.
		if (bSyncDetailTimers)
		{
			++LoadStats.Spawns;
			const FString ModelKey = Model + TEXT("|") + Prefab;
			++LoadStats.SpawnModels.FindOrAdd(ModelKey);
			const FString SessionKey = ItemPrepareKey(Object.Item, Model, Prefab);
			++LoadStats.SpawnSessions.FindOrAdd(SessionKey);
			FString Visual = SessionKey;
			for (const FLinearColor& C : Object.Item.Colors) Visual += TEXT("|") + C.ToString();
			for (const FOKMaterialOverride& O : Overrides)
				Visual += FString::Printf(TEXT("|%s/%s/%d/%g/%s/%s"), *O.Material, *O.Parameter.ToString(), int32(O.Kind),
					O.Scalar, *O.Vector.ToString(), O.Texture ? *O.Texture->GetName() : TEXT("-"));
			++LoadStats.SpawnVisuals.FindOrAdd(Visual);
		}
		Out.Preview = Actor;
		FVector RootPosition, RootScale;
		FQuat RootRotation;
		const double NodeStart = FPlatformTime::Seconds();
		const bool bNodeWorld = FOkSession::OkModelNodeWorld(LibraryDirectory(), Model, Prefab, Prefab, RootPosition, RootRotation, RootScale);
		LoadStats.ItemNodeWorldMs += (FPlatformTime::Seconds() - NodeStart) * 1000.;
		if (bNodeWorld)
		{
			const FTransform Root(FQuat(-RootRotation.X, RootRotation.Z, RootRotation.Y, RootRotation.W).GetNormalized(),
				FVector(-RootPosition.X, RootPosition.Z, RootPosition.Y) * 100.0, FVector(RootScale.X, RootScale.Z, RootScale.Y));
			Out.RenderCorrection = Root.Inverse();
		}
		const double CamerasStart = FPlatformTime::Seconds();
		AddRenderCamera(Model, Prefab, Out);
		LoadStats.ItemCamerasMs += (FPlatformTime::Seconds() - CamerasStart) * 1000.;
		return true;
	}
	case EOKSceneObjectKind::Light:
	{
		ULightComponent* Light = nullptr;
		switch (Object.Light.Type)
		{
		case EOKSceneLightType::Directional: { UDirectionalLightComponent* Sun = NewObject<UDirectionalLightComponent>(this); Sun->ForwardShadingPriority = 2000 + Object.Id; Light = Sun; break; }
		case EOKSceneLightType::Spot:
		{
			USpotLightComponent* Spot = NewObject<USpotLightComponent>(this);
			Spot->SetOuterConeAngle(Object.Light.SpotAngle);
			Spot->SetInnerConeAngle(Object.Light.InnerConeAngle());
			Spot->SetAttenuationRadius(Object.Light.Range);
			Light = Spot;
			break;
		}
		case EOKSceneLightType::Area:
		{
			URectLightComponent* Rect = NewObject<URectLightComponent>(this);
			Rect->SetSourceWidth(Object.Light.AreaWidth);
			Rect->SetSourceHeight(Object.Light.AreaHeight);
			Rect->SetAttenuationRadius(Object.Light.Range);
			Light = Rect;
			break;
		}
		default:
		{
			UPointLightComponent* Point = NewObject<UPointLightComponent>(this);
			Point->SetAttenuationRadius(Object.Light.Range);
			Light = Point;
		}
		}
		Light->SetMobility(EComponentMobility::Movable);
		Light->SetupAttachment(RootComponent);
		Light->SetIntensity(Object.Light.Intensity);
		Light->SetLightColor(Object.Light.Color);
		Light->SetCastShadows(Object.Light.bShadows);
		// Shadow softness is the light's size: a point or spot light's radius (up to 30 cm), the sun's angle (up to 10°).
		const float Soft = FMath::Clamp(Object.Light.ShadowSoftness, 0.f, 1.f);
		if (UDirectionalLightComponent* Sun = Cast<UDirectionalLightComponent>(Light)) Sun->LightSourceAngle = FMath::Lerp(0.5357f, 10.f, Soft);
		else if (UPointLightComponent* Point = Cast<UPointLightComponent>(Light)) Point->SourceRadius = Soft * 30.f;
		// Lighting channel 2 is the map's: every light but Studio's character light reaches it; channel 0 is the items'.
		Light->LightingChannels.bChannel0 = !Object.Light.bMapOnly;
		Light->LightingChannels.bChannel2 = !Object.Light.bCharactersOnly;
		Light->RegisterComponent();
		Out.Component = Light;
		return true;
	}
	case EOKSceneObjectKind::Effect:
	{
		Out.Effect = Object.Effect.Effect;
		const FOKStudioEffect* Entry = FOKStudioCatalog::Get().FindEffect(Object.Effect.Effect);
		if (!Entry) { OutError = TEXT("no effect ") + Object.Effect.Effect + TEXT(" in effects.json"); return false; }
		UNiagaraSystem* System = LoadObject<UNiagaraSystem>(nullptr, *Entry->Asset);
		if (!System) { OutError = TEXT("effect asset missing (make it with OKStudio.MakeEffects in the editor): ") + Entry->Asset; return false; }
		UNiagaraComponent* Effect = NewObject<UNiagaraComponent>(this);
		Effect->SetupAttachment(RootComponent);
		Effect->SetAsset(System);
		Effect->SetAutoActivate(true);
		Effect->RegisterComponent();
		Effect->Activate(true);
		// The entry's layers: other effects of the library under it, each tagged with its effect for its colour.
		for (const FOKStudioEffect::FLayer& Layer : Entry->Layers)
		{
			const FOKStudioEffect* LayerEntry = FOKStudioCatalog::Get().FindEffect(Layer.Effect);
			UNiagaraSystem* LayerSystem = LayerEntry ? LoadObject<UNiagaraSystem>(nullptr, *LayerEntry->Asset) : nullptr;
			if (!LayerSystem) { UE_LOG(LogTemp, Warning, TEXT("OK studio: effect %s layer %s missing"), *Entry->Id, *Layer.Effect); continue; }
			UNiagaraComponent* Sub = NewObject<UNiagaraComponent>(this);
			Sub->SetupAttachment(Effect);
			Sub->SetRelativeLocation(Layer.Offset);
			Sub->ComponentTags.Add(*(TEXT("OKEffectLayer:") + Layer.Effect));
			Sub->SetAsset(LayerSystem);
			Sub->SetAutoActivate(true);
			Sub->RegisterComponent();
			Sub->Activate(true);
		}
		Out.Component = Effect;
		return true;
	}
	case EOKSceneObjectKind::Model:
	{
		// U277: an outside FBX, its meshes in one procedural mesh; its materials take the object's live material edits.
		Out.Model = Object.Model;
		UProceduralMeshComponent* Mesh = OKStudioFbx::Spawn(this, RootComponent, Object.Model.File, OutError);
		if (!Mesh) return false;
		Out.Component = Mesh;
		return true;
	}
	case EOKSceneObjectKind::Camera:
	{
		UCameraComponent* Camera = NewObject<UCameraComponent>(this);
		Camera->SetupAttachment(RootComponent);
		Camera->SetFieldOfView(Object.Camera.Fov);
		Camera->RegisterComponent();
		Out.Component = Camera;
		return true;
	}
	default:
		return true;
	}
}

void AOKSceneActor::AddRenderCamera(const FString& Model, const FString& Prefab, FShown& Out)
{
	const FString Json = FOkSession::OkModelRenderCameras(LibraryDirectory(), Model, Prefab);
	TArray<TSharedPtr<FJsonValue>> Cameras;
	if (Json.IsEmpty() || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json), Cameras) || Cameras.IsEmpty()) return;
	const TSharedPtr<FJsonObject> C = Cameras[0]->AsObject();
	if (!C || Out.Component.IsValid()) return;
	auto Floats = [&C](const TCHAR* Field, int32 N)
	{
		TArray<float> V;
		const TArray<TSharedPtr<FJsonValue>>* List = nullptr;
		if (C->TryGetArrayField(Field, List)) for (const TSharedPtr<FJsonValue>& X : *List) V.Add(X->AsNumber());
		V.SetNumZeroed(N);
		return V;
	};
	const TArray<float> P = Floats(TEXT("pos"), 3), R = Floats(TEXT("rot"), 4);
	const int32 Key = C->GetIntegerField(TEXT("key"));
	const int32 W = FMath::Clamp(int32(C->GetIntegerField(TEXT("width"))), 16, 2048), H = FMath::Clamp(int32(C->GetIntegerField(TEXT("height"))), 16, 2048);
	TObjectPtr<UTextureRenderTarget2D>& Target = SharedRenderTargets.FindOrAdd(Key);
	if (!Target)
	{
		Target = NewObject<UTextureRenderTarget2D>(this);
		Target->RenderTargetFormat = RTF_RGBA8_SRGB;
		Target->ClearColor = FLinearColor::Black;
		Target->InitAutoFormat(W, H);
		Target->UpdateResourceImmediate(true);
	}
	USceneCaptureComponent2D* Capture = NewObject<USceneCaptureComponent2D>(this);
	Capture->SetupAttachment(RootComponent);
	const float Aspect = float(Target->SizeX) / float(FMath::Max<int32>(Target->SizeY, 1));
	if (C->GetBoolField(TEXT("orthographic")))
	{
		Capture->ProjectionType = ECameraProjectionMode::Orthographic;
		Capture->OrthoWidth = 2.f * float(C->GetNumberField(TEXT("ortho_size"))) * Aspect * 100.f;
	}
	else // Unity's field of view is vertical, Unreal's horizontal.
		Capture->FOVAngle = FMath::RadiansToDegrees(2.f * FMath::Atan(FMath::Tan(FMath::DegreesToRadians(float(C->GetNumberField(TEXT("fov")))) * 0.5f) * Aspect));
	Capture->bOverride_CustomNearClippingPlane = true;
	Capture->CustomNearClippingPlane = FMath::Max(float(C->GetNumberField(TEXT("near"))) * 100.f, 0.1f);
	Capture->MaxViewDistanceOverride = float(C->GetNumberField(TEXT("far"))) * 100.f;
	Capture->CaptureSource = SCS_FinalColorLDR;
	// Studio's image effects sit on the main camera only: this camera draws the shaders' colours as they are (no film
	// curve, fixed exposure, no bloom, filter, fog or vignette). Without it the capture fell back to Unreal's auto
	// exposure and the feeds came out white.
	FOKScenePost Plain;
	Plain.bBloom = Plain.bVignette = Plain.bDepthOfField = Plain.bFog = Plain.bAmbientOcclusion = Plain.bSunShafts = false;
	Plain.ColorFilter = -1;
	Plain.Exposure = 0.f;
	Plain.ApplyTo(Capture->PostProcessSettings);
	Capture->PostProcessBlendWeight = 1.f;
	// WireRenderTextures captures it every frame while a shown screen shows it.
	Capture->bCaptureEveryFrame = false;
	Capture->bCaptureOnMovement = false;
	Capture->TextureTarget = Target;
	Capture->RegisterComponent();
	// The camera node in the item (Unity prefab space, the prefab root undone as for the meshes), looking along Unity's +Z
	// (Unreal +Y) with +Y (Unreal +Z) up.
	FTransform RootInverse = FTransform::Identity;
	FVector RootPosition, RootScale;
	FQuat RootRotation;
	if (FOkSession::OkModelNodeWorld(LibraryDirectory(), Model, Prefab, Prefab, RootPosition, RootRotation, RootScale))
		RootInverse = FTransform(FQuat(-RootRotation.X, RootRotation.Z, RootRotation.Y, RootRotation.W).GetNormalized(), FVector(-RootPosition.X, RootPosition.Z, RootPosition.Y) * 100.0).Inverse();
	const FTransform Node(FQuat(-R[0], R[2], R[1], R[3]).GetNormalized(), FVector(-P[0], P[2], P[1]) * 100.0);
	const FTransform Look(FRotationMatrix::MakeFromXZ(FVector(0, 1, 0), FVector(0, 0, 1)).ToQuat());
	Out.ComponentOffset = Look * Node * RootInverse;
	Out.Component = Capture;
	Out.RenderCameraKey = Key;
	UE_LOG(LogTemp, Display, TEXT("OK studio: camera item %s key=%d %dx%d fov=%.1f"), *Prefab, Key, Target->SizeX, Target->SizeY, float(C->GetNumberField(TEXT("fov"))));
}

void AOKSceneActor::WireRenderTextures()
{
	// The first camera item of each key draws it (Unity: every camera of a RenderTexture draws in turn, the last one stays).
	TMap<int32, USceneCaptureComponent2D*> Live;
	TArray<USceneCaptureComponent2D*> All;
	bool bAnyScreen = false;
	for (const TPair<int32, FShown>& It : Shown)
	{
		if (It.Value.RenderCameraKey == 0) { bAnyScreen = bAnyScreen || (It.Value.Preview.IsValid() && It.Value.Preview->SharedRenderTextureScreens.Num()); continue; }
		USceneCaptureComponent2D* Capture = Cast<USceneCaptureComponent2D>(It.Value.Component.Get());
		if (!Capture) continue;
		All.Add(Capture);
		// Studio hides an item by turning its renderers off (OCIItem.visible): a hidden camera item still draws.
		if (!Live.Contains(It.Value.RenderCameraKey)) Live.Add(It.Value.RenderCameraKey, Capture);
	}
	if (!bAnyScreen && All.IsEmpty()) return;
	static UTexture* Black = LoadObject<UTexture2D>(nullptr, TEXT("/Engine/EngineResources/Black.Black"));
	TSet<int32> Watched;
	for (const TPair<int32, FShown>& It : Shown)
	{
		AKKPreviewActor* Preview = It.Value.Preview.Get();
		if (!Preview) continue;
		const bool bShown = !Document || Document->IsShown(It.Key);
		for (const AKKPreviewActor::FSharedRenderTextureScreen& Screen : Preview->SharedRenderTextureScreens)
		{
			UMaterialInstanceDynamic* Material = Screen.Material.Get();
			if (!Material) continue;
			USceneCaptureComponent2D* const* Capture = Live.Find(Screen.Key);
			UTexture* Want = Capture ? (*Capture)->TextureTarget.Get() : Black;
			UTexture* Has = nullptr;
			if (!Material->GetTextureParameterValue(FName(TEXT("Screen")), Has) || Has != Want) Material->SetTextureParameterValue(TEXT("Screen"), Want);
			if (!Capture || !bShown) continue;
			Watched.Add(Screen.Key);
			// Not filmed by its own camera: the unlit screen showing itself feeds back to white.
			if (UPrimitiveComponent* Comp = Screen.Component.Get()) (*Capture)->HideComponent(Comp);
		}
	}
	for (USceneCaptureComponent2D* Capture : All)
	{
		const bool bWatched = Live.FindKey(Capture) && Watched.Contains(*Live.FindKey(Capture));
		Capture->bCaptureEveryFrame = bWatched;
	}
	// OK_RT_DUMP=1 (debugging): 5 s after the first camera item shows, each shown camera item's picture to
	// Saved/OKStudio/studio_rt_<key>.png and its pose (Unity metres, view direction) to the log.
	static const bool bDump = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_RT_DUMP")) == TEXT("1");
	static bool bDumpScheduled = false;
	if (bDump && Live.Num() && !bDumpScheduled)
	{
		bDumpScheduled = true;
		TWeakObjectPtr<AOKSceneActor> Weak(this);
		FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Weak](float) { if (Weak.IsValid()) Weak->DumpRenderTextures(); return false; }), 5.f);
	}
}

void AOKSceneActor::DumpRenderTextures()
{
	TMap<int32, USceneCaptureComponent2D*> Live;
	for (const TPair<int32, FShown>& It : Shown)
		if (USceneCaptureComponent2D* Capture = It.Value.RenderCameraKey ? Cast<USceneCaptureComponent2D>(It.Value.Component.Get()) : nullptr)
			if (!Live.Contains(It.Value.RenderCameraKey)) Live.Add(It.Value.RenderCameraKey, Capture);
	for (const TPair<int32, USceneCaptureComponent2D*>& It : Live)
	{
			UTextureRenderTarget2D* Target = It.Value->TextureTarget.Get();
			FTextureRenderTargetResource* Resource = Target ? Target->GameThread_GetRenderTargetResource() : nullptr;
			TArray<FColor> Pixels;
			if (!Resource || !Resource->ReadPixels(Pixels)) continue;
			for (FColor& P : Pixels) P.A = 255;
			TArray64<uint8> Png;
			FImageUtils::PNGCompressImageArray(Target->SizeX, Target->SizeY, Pixels, Png);
			const FString Path = FPaths::ProjectSavedDir() / FString::Printf(TEXT("OKStudio/studio_rt_%d.png"), It.Key);
			FFileHelper::SaveArrayToFile(Png, *Path);
			const FVector L = It.Value->GetComponentLocation() / 100.0, F = It.Value->GetForwardVector();
			UE_LOG(LogTemp, Display, TEXT("OK studio: camera item key=%d at unity (%.3f,%.3f,%.3f) looking (%.3f,%.3f,%.3f) fov=%.1f -> %s"), It.Key, -L.X, L.Z, L.Y, -F.X, F.Z, F.Y, It.Value->FOVAngle, *Path);
		}
}

void AOKSceneActor::Release(FShown& Item)
{
	if (Item.Preview.IsValid()) { Item.Preview->Destroy(); ++ReleasedSinceCollect; }
	if (Item.Component.IsValid()) Item.Component->DestroyComponent();
	Item.Preview = nullptr;
	Item.bFixedEyesApplied = false;
	Item.AppliedFixedEyes.Reset();
	Item.AppliedBoneOverrides.Reset();
	Item.AppliedMorphOverrides.Reset();
	Item.AppliedLiveMaterialEdits.Reset();
	Item.EyebrowsOpenBefore = -1.f;
	Item.AppliedFixedEyesPattern = -1;
	Item.EyesOpenBefore = -1.f;
	Item.Component = nullptr;
}

void AOKSceneActor::ApplyCharacterState(const FOKSceneObject& Object, FShown& Item)
{
	AKKPreviewActor* Actor = Item.Preview.Get();
	if (!Actor) return;
	const FOKSceneCharacter& C = Object.Character;
	// The eyes pattern is a cha_eyeset row: its FaceBlendShape pattern is the row's EyesPtn (ChaControl.ChangeEyesPtn).
	const TMap<FString, float> InitCurves = Actor->OkPlayer ? Actor->OkPlayer->Curves(0, 0.f) : TMap<FString, float>();
	const bool bHasAnimFace = InitCurves.Contains(TEXT("face.mouth_open")) || InitCurves.Contains(TEXT("face.eye_open")) || InitCurves.Contains(TEXT("face.eye_open_l"));
	if (!bHasAnimFace && C.EyesPattern >= 0)
	{
		const int32 Blend = FOKStudioCatalog::Get().EyeSet(C.EyesPattern).BlendPattern;
		Actor->SetFacePattern(1, Blend >= 0 ? Blend : C.EyesPattern, false);
	}
	if (!bHasAnimFace && C.EyebrowPattern >= 0) Actor->SetFacePattern(2, C.EyebrowPattern, false);
	if (!bHasAnimFace && C.MouthPattern >= 0) Actor->SetMouthPattern(C.MouthPattern, false);
	if (!bHasAnimFace && C.MouthOpen >= 0.f) Actor->SetMouthOpen(C.MouthOpen);
	// Eye opening: the eye control's fixed open rate on its current pattern (ChaControl.ChangeEyesOpenMax).
	if (!bHasAnimFace && C.EyesOpen >= 0.f)
	{
		if (Item.EyesOpenBefore < 0.f) { Item.EyesOpenBefore = Actor->FaceOpen01[0]; Item.bEyesManualBefore = Actor->bManualFaceControl[0]; }
		Actor->SetFaceControl(1, Actor->FacePattern[0], C.EyesOpen, false);
	}
	else if (Item.EyesOpenBefore >= 0.f)
	{
		// Back to the character's own opening.
		Actor->FaceOpen01[0] = Item.EyesOpenBefore;
		Actor->bManualFaceControl[0] = Item.bEyesManualBefore;
		Item.EyesOpenBefore = -1.f;
	}
	if (!bHasAnimFace && C.EyebrowsOpen >= 0.f)
	{
		if (Item.EyebrowsOpenBefore < 0.f) { Item.EyebrowsOpenBefore = Actor->FaceOpen01[1]; Item.bEyebrowsManualBefore = Actor->bManualFaceControl[1]; }
		Actor->SetFaceControl(2, Actor->FacePattern[1], C.EyebrowsOpen, false);
	}
	else if (Item.EyebrowsOpenBefore >= 0.f)
	{
		Actor->FaceOpen01[1] = Item.EyebrowsOpenBefore;
		Actor->bManualFaceControl[1] = Item.bEyebrowsManualBefore;
		Item.EyebrowsOpenBefore = -1.f;
	}
	if (!InitCurves.Contains(TEXT("face.blush")) && C.Blush >= 0.f && !FMath::IsNearlyEqual(C.Blush, Actor->BlushRate, 1.e-3f))
	{
		Actor->SetBlush(C.Blush);
	}
	// The style is the card's sliders moved: the shown character takes them on its next pose, as the maker's sliders.
	if (!FMath::IsNearlyEqual(C.Style, Item.AppliedStyle, 1.e-3f) || !FMath::IsNearlyEqual(C.ShownFaceStyle(), Item.AppliedFaceStyle, 1.e-3f) || Item.AppliedStyleTuning != OKStudioStyleTuning().Revision)
	{
		TArray<float> Body = Actor->ShapeBody, Face = Actor->ShapeFace;
		OKStudioStyleSliders(C.Style, C.ShownFaceStyle(), Body, Face);
		const float Scale = OKStudioStyleScale(C.Style, Actor->ShapeBody, Body);
		Actor->Session.SetStyleBones(OKStudioStyleBones(C.Style, Scale));
		Item.RenderCorrection.SetScale3D(FVector(Scale));
		Item.RenderCorrection.SetTranslation(FVector(0.f, 0.f, OKStudioStyleLift(C.Style, Scale, Actor->ShapeBody.IsValidIndex(0) ? Actor->ShapeBody[0] : 0.5f)));
		Actor->MarkShapeDirty(Face, Body);
		Item.AppliedStyle = C.Style;
		Item.AppliedFaceStyle = C.ShownFaceStyle();
		Item.AppliedStyleTuning = OKStudioStyleTuning().Revision;
	}
	if (bHasAnimFace) { if (Actor->bAutomaticBlink) Actor->SetAutomaticBlink(false); } else if (C.Blink >= 0 && Actor->bAutomaticBlink != (C.Blink == 1)) Actor->SetAutomaticBlink(C.Blink == 1);
	// Studio controls of a blended H motion (option 1 height, option 2 breast, pattern): the scene's value, else the
	// controller's own.
	for (int32 I = 0; I < Item.BlendControls.Num() && Actor->OkPlayer; ++I)
	{
		const FOKSceneAnimFloat* Want = C.AnimFloats.FindByPredicate([&Item, I](const FOKSceneAnimFloat& F) { return F.Name == Item.BlendControls[I]; });
		const float Value = FMath::Clamp(Want ? Want->Value : Item.BlendDefaults[I], 0.f, 1.f);
		if (Item.AppliedBlend[I] != Value) { Actor->OkPlayer->SetParam(I, Value); Item.AppliedBlend[I] = Value; }
	}
	// Hand shapes: a pattern overrides the animated fingers of that hand (-1 gives them back).
	const int32 Hands[2] = { C.HandLeft, C.HandRight };
	const int32 Count = Actor->GetHandShapeCount();
	for (int32 Side = 0; Side < 2; ++Side)
	{
		const int32 Pattern = Count > 0 ? FMath::Clamp(Hands[Side], -1, Count - 1) : -1;
		if (Pattern == Item.AppliedHands[Side]) continue;
		if (Actor->SetHandShape(Side, Pattern >= 0, FMath::Max(Pattern, 0), FMath::Max(Pattern, 0), 0.f)) Item.AppliedHands[Side] = Pattern;
	}
	// FK re-poses the character (no rebuild); a fresh character starts without FK.
	if (C.Fk != Item.AppliedFk || C.FkPartsOff != Item.AppliedFkPartsOff || C.BoneOverrides != Item.AppliedBoneOverrides)
	{
		Item.AppliedFkPartsOff = C.FkPartsOff;
		TArray<FString> Bones;
		TArray<FVector> Euler;
		// A switched-off part's bones follow the animation (their values are kept for when it comes back on).
		for (const FOKSceneFkBone& B : C.Fk) if (C.FkPartOn(FOKSceneCharacter::FkPartOf(B.Bone))) { Bones.Add(B.Bone); Euler.Add(B.Euler); }
		for (const FOKSceneBoneTrs& B : C.BoneOverrides)
		{
			if (!B.bHasRot || B.Bone.IsEmpty()) continue;
			const int32 Existing = Bones.IndexOfByKey(B.Bone);
			if (Existing != INDEX_NONE) Euler[Existing] = B.Euler;
			else { Bones.Add(B.Bone); Euler.Add(B.Euler); }
		}
		TArray<FString> PsBones;
		TArray<FVector> PsPos, PsScale;
		TArray<uint8> PsFlags;
		for (const FOKSceneBoneTrs& B : C.BoneOverrides)
		{
			if ((!B.bHasPos && !B.bHasScale) || B.Bone.IsEmpty()) continue;
			PsBones.Add(B.Bone);
			PsPos.Add(B.Pos);
			PsScale.Add(B.Scale);
			PsFlags.Add((B.bHasPos ? 1u : 0u) | (B.bHasScale ? 2u : 0u));
		}
		const bool bPsOk = Actor->SetUserBonePosScale(PsBones, PsPos, PsScale, PsFlags);
		if (Actor->SetUserFk(Bones, Euler) && bPsOk) { Item.AppliedFk = C.Fk; Item.AppliedBoneOverrides = C.BoneOverrides; }
		else Errors.Add(Object.Id, TEXT("FK not applied"));
	}
	if (C.Ik != Item.AppliedIk || C.IkPartsOff != Item.AppliedIkPartsOff || C.IkWeight != Item.AppliedIkWeight)
	{
		Item.AppliedIkPartsOff = C.IkPartsOff;
		Item.AppliedIkWeight = C.IkWeight;
		const float Whole = FMath::Clamp(C.IkWeight, 0.f, 1.f);
		TArray<float> TurnWeights;
		TArray<int32> Effectors;
		TArray<FVector> Positions;
		TArray<FQuat> Rotations;
        TArray<uint8> UseRotations;
		TArray<float> Weights;
        for (const FOKSceneIkTarget& T : C.Ik)
        {
            // A switched-off part's targets are kept but do not pull.
            if (!C.IkPartOn(FOKSceneCharacter::IkPartOf(T.Effector))) continue;
            Effectors.Add(T.Effector);
            Weights.Add(FMath::Clamp(T.Weight, 0.f, 1.f) * Whole);
            TurnWeights.Add(FMath::Clamp(T.RotationWeight, 0.f, 1.f) * Whole);
            Positions.Add(AKKPreviewActor::ActorLocalToUnity(T.Position));
            const FQuat U = FOKStudioImport::UnityToUe(FVector::ZeroVector,T.Euler,FVector::OneVector).GetRotation();
            Rotations.Add(FQuat(-U.X,U.Z,U.Y,U.W));
            UseRotations.Add(T.bUseRotation ? 1 : 0);
        }
		FString Error;
		if (Actor->SetStudioIk(Effectors, Positions, Error, Rotations, UseRotations))
		{
			// Weights after the targets (setting targets resets them to 1); all-1 needs no call. Rotation weights apart from
			// the position ones go after them (twice as many weights as targets).
			if (TurnWeights != Weights) { Weights.Append(TurnWeights); Actor->Session.SetStudioIkWeights(Weights); }
			else if (Weights.ContainsByPredicate([](float W) { return W < 1.f; })) Actor->Session.SetStudioIkWeights(Weights);
			Item.AppliedIk = C.Ik;
		}
		else Errors.Add(Object.Id, TEXT("IK not applied: ") + Error);
	}
	// Joint correction: the eight Studio categories, bust (8) and accessory follow (9) always on.
	const int32 Joints = (C.JointCorrection & 0xff) | 0x300;
	if (Joints != Item.AppliedJointCorrection)
	{
		if (Actor->Session.SetExpressionMask(uint32(Joints)))
		{
			Item.AppliedJointCorrection = Joints;
			Actor->bUserPoseDirty = true;
		}
		else Errors.Add(Object.Id, TEXT("joint correction not applied"));
	}
	if (C.MorphOverrides != Item.AppliedMorphOverrides)
	{
		TArray<FString> Renderers;
		TArray<FName> Names;
		TArray<int32> Indices;
		TArray<float> Weights;
		Renderers.Reserve(C.MorphOverrides.Num());
		Indices.Reserve(C.MorphOverrides.Num());
		Names.Reserve(C.MorphOverrides.Num());
		Weights.Reserve(C.MorphOverrides.Num());
		for (const FOKSceneMorphOverride& M : C.MorphOverrides)
		{
			Renderers.Add(M.Renderer);
			Indices.Add(M.Index);
			Names.Add(M.Name.IsEmpty() ? NAME_None : FName(*M.Name));
			Weights.Add(M.Weight);
		}
		Actor->SetRendererMorphOverrides(Renderers, Indices, Names, Weights);
		Item.AppliedMorphOverrides = C.MorphOverrides;
	}
    const TArray<FQuat> Neck = C.NeckLook == EOKSceneLook::Fixed ? C.FixedNeck : TArray<FQuat>();
    if (Neck != Item.AppliedFixedNeck)
    {
        if (Actor->Session.SetStudioFixedNeck(Neck))
        {
            Item.AppliedFixedNeck = Neck;
            Actor->bUserPoseDirty = true;
            Actor->ApplyPoseFrame(0.f,false);
        }
        else Errors.Add(Object.Id,TEXT("fixed neck not applied"));
    }
}

void AOKSceneActor::Sync()
{
	const double SyncStart = FPlatformTime::Seconds();
	struct FAccount { double* Out; double Start; ~FAccount() { *Out += (FPlatformTime::Seconds() - Start) * 1000.; } } SyncAccount{ &LoadStats.SyncMs, SyncStart };
	bSkyDomesDirty = true;
	++PlaceGeneration;
	if (!Document) { for (auto& Pair : Shown) Release(Pair.Value); Shown.Reset(); return; }
	// Every WorldTransform and IsShown below walks an object's parent chain, and each step looks an id up: with no
	// scope open that is a linear scan of Objects, so the walk over every object is quadratic in the scene's size.
	// Nothing under here adds to or removes from Objects: Sync reads it, and the loop below holds a reference into the
	// array, so mutating it inside Sync would already be undefined. Objects change through the document's own
	// Add/Remove/Duplicate and the load paths, all outside Sync. Should that ever stop being true, the index notices:
	// FindIndexed builds it again when the array's storage or size changed, or when an entry's object no longer
	// carries the id it was indexed under.
	// A null document is what the scope takes to mean "off", so the switch needs no second code path.
	const UOKSceneDocument::FFindScope FindScope(CVarOkStudioSyncFindIndex.GetValueOnGameThread() != 0 ? Document : nullptr);
	// Three timers added on 2026-11-18 to corner the 22-24 s of Sync that no timer accounted for: the map pass, the
	// gate that asks whether an item's session is ready, and the per-object loop as a whole. Whatever is left after
	// these is outside the loop, and that is a different place to look.
	const double MapStart = FPlatformTime::Seconds();
	SyncMap();
	LoadStats.SyncMapMs += (FPlatformTime::Seconds() - MapStart) * 1000.;
	if (!Document->BoneFrame)
		Document->BoneFrame = [Self = TWeakObjectPtr<AOKSceneActor>(this)](int32 Character, const FString& Bone, FTransform& Out)
		{
			const FShown* S = Self.IsValid() ? Self->Shown.Find(Character) : nullptr;
			AKKPreviewActor* Preview = S ? S->Preview.Get() : nullptr;
			float M[16];
			if (!Preview || !Preview->Session.BoneWorldMatrix(Bone, M)) return false;
			Out = FTransform(OKSkinPaletteToUnreal(M));
			return true;
		};
	// Objects are built a batch per frame: a scene of thousands built in one frame never lets the renderer upload and
	// free what it queued (memory ran past 28 GB). The rest waits for the next Tick (bBuildsPending).
	int32 Built = 0;
	// Objects this Sync may build: the field unless ok.Studio.BuildsPerFrame overrides it.
	const int32 Budget = FMath::Max(1, ObjectBuildBudget() > 0 ? ObjectBuildBudget() : BuildsPerFrame);
	bool bPrepareBusy = false;
	++LoadStats.Syncs;
	const int32 BuiltBefore = LoadStats.Characters + LoadStats.Items + LoadStats.Others;
	bBuildsPending = false;
	BuildsLeft = 0;
	TSet<int32> Present;
	// The five per-object timers below (same, gate, live, world, place) each call FPlatformTime::Seconds() twice for
	// every object of every Sync: on this scene that is 10 calls x 8806 objects x ~1100 Syncs, about 97 million. That
	// is instrumentation heavy enough to be worth its own measurement, which is what this switch is for: run the same
	// scene with it on and off and the difference in sync_ms is what the timers themselves cost. 1 keeps the detail.
	const bool bDetail = CVarOkStudioSyncDetailTimers.GetValueOnGameThread() != 0;
	bSyncDetailTimers = bDetail;
	const double LoopStart = FPlatformTime::Seconds();
	for (const FOKSceneObject& Object : Document->Objects)
	{
		Present.Add(Object.Id);
		FShown* Item = Shown.Find(Object.Id);
		// Content changes rebuild the object; transform and visibility only move it.
		// An eyes pattern is set on the live face, unless its eye set changes parts (gag eyes): then it is built in.
		auto PartsEyes = [](int32 Ptn) { return Ptn >= 0 && FOKStudioCatalog::Get().EyeSet(Ptn).bChangesParts ? Ptn : -1; };
		if (Item) SwapKeyedMotion(Object, *Item);
		const double SameStart = bDetail ? FPlatformTime::Seconds() : 0.;
		const bool bSame = Item && Item->Kind == Object.Kind && Item->Character.SameContent(Object.Character) && Item->Item.SameContent(Object.Item) && Item->Light == Object.Light
			&& (Object.Kind != EOKSceneObjectKind::Effect || Item->Effect == Object.Effect.Effect)
			&& (Object.Kind != EOKSceneObjectKind::Model || Item->Model == Object.Model)
			&& (Object.Kind != EOKSceneObjectKind::Character || PartsEyes(Item->Character.EyesPattern) == PartsEyes(Object.Character.EyesPattern));
		if (bDetail) LoadStats.SyncSameMs += (FPlatformTime::Seconds() - SameStart) * 1000.;
		// A scene opening: the character is got ready over the frames, Build only finishes it. The next one opens meanwhile.
		if (!bSame && bProgressiveBuild && Object.Kind == EOKSceneObjectKind::Character)
		{
			if (bPrepareBusy)
			{
				// Several characters open at once (F-sceneload): a scene of 21 opened them one after another, and the
				// game thread waited on the worker for most of the load. The cap bounds the sessions held at once.
				const int32 Ahead = CharacterOpensAhead();
				if (!Prepared.Contains(Object.Id) && Prepared.Num() < Ahead + 1 && OpeningCharacters() < Ahead) StartCharacterOpen(Object);
			}
			else if (!PrepareCharacter(Object))
			{
				bPrepareBusy = true;
				Built = FMath::Max(Built, Budget);
			}
		}
		// An item's session opens on a worker; it is built in the frame it is ready in, not the one that asked for it.
		// Timed because every item that is not built yet asks this every Sync: thousands of items times hundreds of
		// frames, and PrepareItem does map work (and, when there is room, builds the item's key) on each one.
		// Skipping the call once the cap is reached (the answer is the same for every remaining item of the Sync) was
		// tried on 2026-11-18 and measured nothing: sync_gate_ms 16.4 -> 16.3 s, ready_ms within the noise. So the
		// cost is not in that early path, and the code stays as it was.
		const double GateStart = bDetail ? FPlatformTime::Seconds() : 0.;
		const bool bItemWaiting = !bSame && bProgressiveBuild && Object.Kind == EOKSceneObjectKind::Item && !PrepareItem(Object);
		if (bDetail) LoadStats.SyncGateMs += (FPlatformTime::Seconds() - GateStart) * 1000.;
		// Also not past this Sync's share of the frame: an item is a few milliseconds now that its session is opened on a
		// worker, so the count alone would let one Sync build for a second.
		const bool bOverSlice = Built > 0 && FPlatformTime::Seconds() - SyncStart >= BuildSliceSeconds();
		if (!bSame && (bItemWaiting || bOverSlice || Built >= Budget))
		{
			// Over this frame's budget: an object already shown keeps its old look until its turn, a new one waits.
			bBuildsPending = true;
			++BuildsLeft;
			if (!Item) continue;
		}
		else if (!bSame)
		{
			// A character takes seconds: one a frame, so the status line can say how far the scene is (U251).
			Built += Object.Kind == EOKSceneObjectKind::Character ? Budget : 1;
			if (Item) Release(*Item);
			FShown Fresh;
			FString Error;
			Errors.Remove(Object.Id);
			UE_LOG(LogTemp, Display, TEXT("OK studio: building %s (%d)"), *Object.Name, Object.Id);
			LastBuildFrame = GFrameCounter;
			const double BuildStart = FPlatformTime::Seconds();
			if (!Build(Object, Fresh, Error))
			{
				Errors.Add(Object.Id, Error);
				UE_LOG(LogTemp, Warning, TEXT("OK studio: %s (%d) not shown: %s"), *Object.Name, Object.Id, *Error);
			}
			const double BuildMs = (FPlatformTime::Seconds() - BuildStart) * 1000.;
			if (Object.Kind == EOKSceneObjectKind::Character) { LoadStats.CharacterBuildMs += BuildMs; ++LoadStats.Characters; }
			else if (Object.Kind == EOKSceneObjectKind::Item) { LoadStats.ItemBuildMs += BuildMs; ++LoadStats.Items; }
			else { LoadStats.OtherBuildMs += BuildMs; ++LoadStats.Others; }
			UE_LOG(LogTemp, Display, TEXT("OK studio: %s (%d) built in %.2f s"), *Object.Name, Object.Id, BuildMs / 1000.);
			Item = &Shown.Add(Object.Id, Fresh);
			if (Object.Kind == EOKSceneObjectKind::Character) { ApplyCharacterState(Object, *Item); SetAnimationTime(Object.Id, 0.f); }
		}
		else if (Object.Kind == EOKSceneObjectKind::Character)
		{
			ApplyCharacterState(Object, *Item);
			// A stopped animation (speed 0) shows the frame at its time: the UI and timeline keys scrub it.
			if (Object.Character.Speed == 0.f && Item->Time != Object.Character.Time) SetAnimationTime(Object.Id, 0.f);
		}
		// From here to the world transform below, every object of the scene is checked against what is already applied
		// to it - morph overrides, live material edits, lights, effects - once per object per Sync. Nothing timed this,
		// and on a scene of 8806 objects over ~400 Syncs it was the 18.5-19.5 s that the other timers did not add up to
		// (2026-11-18, Docs/OK_STUDIO_SCENE_LOAD_PERF_20261117.md).
		const double LiveStart = bDetail ? FPlatformTime::Seconds() : 0.;
		if (Object.Kind == EOKSceneObjectKind::Item && Item->AppliedMorphOverrides != Object.Item.MorphOverrides)
		{
			if (AKKPreviewActor* Preview = Item->Preview.Get())
			{
				TArray<FString> Renderers;
				TArray<FName> Names;
				TArray<int32> Indices;
				TArray<float> Weights;
				for (const FOKSceneMorphOverride& M : Object.Item.MorphOverrides)
				{
					Renderers.Add(M.Renderer);
					Indices.Add(M.Index);
					Names.Add(M.Name.IsEmpty() ? NAME_None : FName(*M.Name));
					Weights.Add(M.Weight);
				}
				Preview->SetRendererMorphOverrides(Renderers, Indices, Names, Weights);
			}
			Item->AppliedMorphOverrides = Object.Item.MorphOverrides;
			Item->Item.MorphOverrides = Object.Item.MorphOverrides;
		}
		if (Object.Kind != EOKSceneObjectKind::Model && Item->AppliedLiveMaterialEdits != Object.LiveMaterialEdits)
		{
			if (AKKPreviewActor* Preview = Item->Preview.Get())
			{
				TArray<FOKMaterialOverride> Overrides = Object.Kind == EOKSceneObjectKind::Item ? PatternOverrides(Object.Item) : TArray<FOKMaterialOverride>();
				for (const FOKSceneMaterialEdit& E : Object.LiveMaterialEdits)
				{
					if (E.Kind == EOKSceneMaterialEditKind::Renderer && E.Property == TEXT("Enabled") && !E.Material.IsEmpty())
					{
						TInlineComponentArray<UMeshComponent*> Meshes(Preview);
						for (UMeshComponent* M : Meshes)
							if (M && M->GetName().Contains(E.Material, ESearchCase::IgnoreCase))
								M->SetVisibility(E.Value.R > 0.5f, false);
						continue;
					}
					if (E.Property.IsEmpty()) continue;
					const FString ParamName = E.Property.StartsWith(TEXT("_")) ? E.Property : TEXT("_") + E.Property;
					FOKMaterialOverride Ov;
					Ov.Material = E.Material;
					Ov.Parameter = FName(*ParamName);
					if (E.Kind == EOKSceneMaterialEditKind::Float) { Ov.Kind = EOKMaterialOverrideKind::Scalar; Ov.Scalar = E.Value.R; }
					else if (E.Kind == EOKSceneMaterialEditKind::Color) { Ov.Kind = EOKMaterialOverrideKind::Color; Ov.Vector = E.Value; }
					else if (E.Kind == EOKSceneMaterialEditKind::Vector) { Ov.Kind = EOKMaterialOverrideKind::Vector; Ov.Vector = E.Value; }
					else if (E.Kind == EOKSceneMaterialEditKind::TextureST) { Ov.Parameter = FName(*(ParamName + TEXT("_ST"))); Ov.Kind = EOKMaterialOverrideKind::Vector; Ov.Vector = E.Value; }
					else continue;
					Overrides.Add(MoveTemp(Ov));
				}
				Preview->SetMaterialOverrides(Overrides);
			}
			Item->AppliedLiveMaterialEdits = Object.LiveMaterialEdits;
		}
		if (Object.Kind == EOKSceneObjectKind::Model && Item->AppliedLiveMaterialEdits != Object.LiveMaterialEdits)
		{
			if (UProceduralMeshComponent* Mesh = Cast<UProceduralMeshComponent>(Item->Component.Get())) OKStudioFbx::ApplyEdits(Mesh, Object.Model.File, Object.LiveMaterialEdits);
			Item->AppliedLiveMaterialEdits = Object.LiveMaterialEdits;
		}
		if (Object.Kind == EOKSceneObjectKind::Camera)
		{
			if (UCameraComponent* Camera = Cast<UCameraComponent>(Item->Component.Get())) Camera->SetFieldOfView(Object.Camera.Fov);
		}
		if (Object.Kind == EOKSceneObjectKind::Effect)
		{
			if (UNiagaraComponent* Effect = Cast<UNiagaraComponent>(Item->Component.Get()))
			{
				Effect->SetCustomTimeDilation(FMath::Max(Object.Effect.Speed, 0.f));
				Effect->SetVariableFloat(TEXT("User.Intensity"), Object.Effect.Intensity);
				// The particles' colour (the effect's own unless the object sets one), brightened by the intensity.
				const FOKStudioEffect* Def = FOKStudioCatalog::Get().FindEffect(Object.Effect.Effect);
				FLinearColor Color = Object.Effect.Color.A >= 0.f ? Object.Effect.Color : (Def ? Def->Color : FLinearColor::White);
				const float Intensity = FMath::Max(Object.Effect.Intensity, 0.f);
				const float Alpha = Def ? Def->Color.A : 1.f;
				Effect->SetVariableLinearColor(TEXT("User.Color"), FLinearColor(Color.R * Intensity, Color.G * Intensity, Color.B * Intensity, Alpha));
				// Layers keep their own effect's colour, with the object's speed and intensity.
				for (USceneComponent* Child : Effect->GetAttachChildren())
					if (UNiagaraComponent* Sub = Cast<UNiagaraComponent>(Child))
						for (const FName& Tag : Sub->ComponentTags)
							if (const FString T = Tag.ToString(); T.StartsWith(TEXT("OKEffectLayer:")))
								if (const FOKStudioEffect* LayerDef = FOKStudioCatalog::Get().FindEffect(T.Mid(14)))
								{
									const FLinearColor L = LayerDef->Color;
									Sub->SetCustomTimeDilation(FMath::Max(Object.Effect.Speed, 0.f));
									Sub->SetVariableLinearColor(TEXT("User.Color"), FLinearColor(L.R * Intensity, L.G * Intensity, L.B * Intensity, L.A));
								}
			}
		}
		const double WorldStart = bDetail ? FPlatformTime::Seconds() : 0.;
		if (bDetail) LoadStats.SyncLiveMs += (WorldStart - LiveStart) * 1000.;
		const FTransform World = Document->WorldTransform(Object.Id) * GetActorTransform();
		// OK_STUDIO_ITEM_DUMP=<group/category/no>: that item's world transform (Unreal), to compare with Studio's.
		static const FString ItemDump = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_STUDIO_ITEM_DUMP"));
		if (!ItemDump.IsEmpty() && Object.Kind == EOKSceneObjectKind::Item
			&& (ItemDump == TEXT("all") || ItemDump == FString::Printf(TEXT("%d/%d/%d"), Object.Item.Group, Object.Item.Category, Object.Item.No)))
		{
			const FVector Y = World.GetRotation().RotateVector(FVector(0, 0, 1)), Z = World.GetRotation().RotateVector(FVector(0, 1, 0));
			UE_LOG(LogTemp, Display, TEXT("OK studio item dump %d/%d/%d id=%d c1=(%.2f,%.2f,%.2f) unity pos=(%.3f,%.3f,%.3f) axisY=(%.3f,%.3f,%.3f) axisZ=(%.3f,%.3f,%.3f) scale=(%.3f,%.3f,%.3f)"), Object.Item.Group, Object.Item.Category, Object.Item.No, Object.Id,
				Object.Item.Colors.Num() ? Object.Item.Colors[0].R : -1.f, Object.Item.Colors.Num() ? Object.Item.Colors[0].G : -1.f, Object.Item.Colors.Num() ? Object.Item.Colors[0].B : -1.f,
				-World.GetLocation().X / 100.0, World.GetLocation().Z / 100.0, World.GetLocation().Y / 100.0,
				-Y.X * World.GetScale3D().Z, Y.Z * World.GetScale3D().Z, Y.Y * World.GetScale3D().Z, -Z.X * World.GetScale3D().Y, Z.Z * World.GetScale3D().Y, Z.Y * World.GetScale3D().Y,
				World.GetScale3D().X, World.GetScale3D().Z, World.GetScale3D().Y);
		}
		const bool bShown = Document->IsShown(Object.Id);
		// OK_SELFTEST_SYNC_WORLD_SLEEP_MS: instrument self-test (2026-11-19). One injected pause inside the section
		// sync_world_ms times, once per load, so a known-positive run must move that counter by about this much and a
		// run without the variable (same executable) must not. Unset, this costs one comparison against a cached 0.
		if (bDetail)
		{
			static const double SelfTestSleepMs = FCString::Atod(*FPlatformMisc::GetEnvironmentVariable(TEXT("OK_SELFTEST_SYNC_WORLD_SLEEP_MS")));
			// Not the startup Sync of the empty scene: that one runs on frame 0, before the load being measured, and
			// a one-shot taken there is spent outside the window (seen on 2026-11-19: 2000 ms slept, sync_world_ms
			// unmoved). The pause has to land in a Sync of the loaded scene.
			if (SelfTestSleepMs > 0. && !bSelfTestSlept && Document->Objects.Num() > 10)
			{
				bSelfTestSlept = true;
				const double Before = FPlatformTime::Seconds();
				FPlatformProcess::Sleep(float(SelfTestSleepMs / 1000.));
				UE_LOG(LogTemp, Display, TEXT("OK selftest sync_world sleep asked=%.0f ms actually=%.0f ms"),
					SelfTestSleepMs, (FPlatformTime::Seconds() - Before) * 1000.);
			}
		}
		if (bDetail) LoadStats.SyncWorldMs += (FPlatformTime::Seconds() - WorldStart) * 1000.;
		// Writing the placement every Sync is not what a loading scene spends its time on: of the 63.4 s one 8806
		// object scene spends in Sync, this is 2.0 s, and a switch that left an object alone when its transform was
		// already the one to write skipped 19 992 of 1 231 243 placements and made the load no faster (88.0 s against
		// 87.6 s without it, F-sceneload 2026-11-17). The 23.5 s above it, working out that transform, is the cost.
		const double PlaceStart = bDetail ? FPlatformTime::Seconds() : 0.;
		if (AKKPreviewActor* Preview = Item->Preview.Get())
		{
			Preview->SetActorTransform(Compose(Item->RenderCorrection, World));
			Preview->SetActorHiddenInGame(!bShown);
			if (USceneComponent* Root = Preview->GetRootComponent()) Root->SetVisibility(bShown, true);
		}
		if (USceneComponent* Component = Item->Component.Get())
		{
			Component->SetWorldTransform(Item->ComponentOffset * World);
			// A camera item's capture keeps drawing while the item is hidden (Studio hides only renderers).
			if (Item->RenderCameraKey == 0) Component->SetVisibility(bShown, true);
		}
		if (bDetail) LoadStats.SyncPlaceMs += (FPlatformTime::Seconds() - PlaceStart) * 1000.;
	}
	LoadStats.SyncLoopMs += (FPlatformTime::Seconds() - LoopStart) * 1000.;
	for (auto It = Shown.CreateIterator(); It; ++It)
	{
		if (!Present.Contains(It.Key())) { Release(It.Value()); Errors.Remove(It.Key()); It.RemoveCurrent(); }
	}
	TArray<int32> PreparedIds;
	Prepared.GetKeys(PreparedIds);
	for (int32 Id : PreparedIds) if (!bBuildsPending || !Present.Contains(Id)) DropPrepared(Id);
	TArray<int32> PreparedItemIds;
	PreparedItems.GetKeys(PreparedItemIds);
	for (int32 Id : PreparedItemIds) if (!bBuildsPending || !Present.Contains(Id)) DropPreparedItem(Id);
	bBuildsPending |= bMapPending;
	if (bBuildsPending && BuiltBefore == LoadStats.Characters + LoadStats.Items + LoadStats.Others) ++LoadStats.StarvedSyncs;
	if (!bBuildsPending) bProgressiveBuild = false;
	const double WireStart = FPlatformTime::Seconds();
	WireRenderTextures();
	LoadStats.WireMs += (FPlatformTime::Seconds() - WireStart) * 1000.;
	// A destroyed preview's meshes, textures and materials are freed by garbage collection, which the engine runs only
	// now and then: after another scene is loaded (or many objects go) collect now, or scenes opened one after another
	// pile up gigabytes.
	if (ReleasedSinceCollect >= 32 && GEngine)
	{
		ReleasedSinceCollect = 0;
		GEngine->ForceGarbageCollection(true);
	}
}

void AOKSceneActor::SyncMap()
{
	// The map stands at the scene's map transform (Studio's map position / rotation).
	const FTransform MapPlace = Document->MapTransform * GetActorTransform();
	if (Document->Map == ShownMap)
	{
		for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews)
			if (P.IsValid() && !P->GetActorTransform().Equals(MapPlace)) P->SetActorTransform(MapPlace);
		ApplyMapTime(MapPlace);
		return;
	}
	// A scene opens over many frames, its map with it: the biggest held one frame 28 s (U259).
	bMapPending = false;
	if (bProgressiveBuild && Document->Map >= 0)
	{
		if (PreparingMap() != Document->Map) PrepareMap(Document->Map);
		if (PreparingMap() == Document->Map && !ContinueMapPrepare()) { bMapPending = true; return; }
	}
	// Built ahead for this map, or for one nobody wants any more.
	TSharedPtr<FPreparedMap> Ready;
	if (PreparedMap && PreparedMap->No == Document->Map && PreparedMap->bDone && PreparedMap->Next == PreparedMap->Roots.Num()) Ready = MoveTemp(PreparedMap);
	else StopMapPrepare();
	ShownMapTime = -2;
	for (const TPair<TWeakObjectPtr<ULightComponent>, uint32>& L : MapLights) if (L.Key.IsValid()) L.Key->DestroyComponent();
	MapLights.Reset();
	MapWaterLights.Reset();
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews) if (P.IsValid()) { P->Destroy(); ReleasedSinceCollect += 32; }
	ShownMapPreviews.Reset();
	ShownMap = Document->Map;
	MapError.Reset();
	if (ShownMap < 0) { ApplyMapTime(MapPlace); return; }
	const FOKStudioCatalogMap* Entry = FOKStudioCatalog::Get().FindMap(ShownMap);
	if (!Entry) { MapError = FString::Printf(TEXT("no studio map %d (%s)"), ShownMap, *FOKStudioCatalog::Get().Error); return; }
	UE_LOG(LogTemp, Display, TEXT("OK studio: building map %s (%d) at %s"), *Entry->Name, ShownMap, *Document->MapTransform.ToString());
	// A scene map shows each scene root that has meshes (controllers without renderers are skipped).
	TArray<FString> Failed;
	double OpenSeconds = 0, SpawnSeconds = 0;
	const double MapStart = FPlatformTime::Seconds();
	for (const FString& Root : Entry->Roots)
	{
		FOkSession Session;
		FString Error;
		const double RootStart = FPlatformTime::Seconds();
		const FPreparedMap::FRoot* Built = Ready ? Ready->Roots.FindByPredicate([&](const FPreparedMap::FRoot& R) { return R.Root == Root && R.Actor.IsValid(); }) : nullptr;
		AKKPreviewActor* Actor = Built ? Built->Actor.Get() : nullptr;
		if (Actor) Actor->SetActorHiddenInGame(false);
		const bool bOpened = Actor || Session.OpenOkModel(LibraryDirectory(), Entry->Model, Root, false, Error);
		const double Opened = FPlatformTime::Seconds();
		OpenSeconds += Opened - RootStart;
		if (!Actor && bOpened) Actor = SpawnPreview(GetWorld(), MoveTemp(Session), Error, {}, {}, nullptr, true);
		SpawnSeconds += FPlatformTime::Seconds() - Opened;
		if (!Actor) { Failed.Add(Root + TEXT(": ") + Error); continue; }
		Actor->SetActorTransform(MapPlace);
        Actor->Tags.Add(FName(*(TEXT("OKStudioMapRoot=")+Root)));
		// The map is on its own lighting channel: Studio's character light (it turns with the camera) does not light it.
		TInlineComponentArray<UPrimitiveComponent*> Primitives(Actor);
		for (UPrimitiveComponent* P : Primitives) P->SetLightingChannels(false, false, !P->ComponentHasTag(TEXT("OKSunExcluded")));
		// The Funly sky's controller: Studio draws the sky from its skybox material (OKStudioSky); the meshes under the
		// controller are its helpers, not scenery (U160: one drew as a black disc over the lighthouse's lawn, with a
		// shadow). Its lights stay.
		if (Root == TEXT("SkySystemController"))
			for (UPrimitiveComponent* P : Primitives) { P->SetVisibility(false, true); P->SetCastShadow(false); }
		ShownMapPreviews.Add(Actor);
		AddMapLights(Actor, Entry->Model, Root);
	}
	if (ShownMapPreviews.IsEmpty()) MapError = FString::Join(Failed, TEXT("; "));
	ApplyMapTime(MapPlace);
	UE_LOG(LogTemp, Display, TEXT("OK studio: map %d built in %.2f s (%d roots, open %.2f, spawn %.2f)"), ShownMap, FPlatformTime::Seconds() - MapStart, Entry->Roots.Num(), OpenSeconds, SpawnSeconds);
}

// Preserve the source renderer shadow policy, including invisible room occluders,
// before applying the authored sun. Fully baked lights do not add a dynamic term.
static TAutoConsoleVariable<int32> CVarOkStudioMapSun(TEXT("ok.Studio.MapSun"), 1,
	TEXT("1: light a Studio map with its own sun (SunLightInfo._targetLight at the scene's time of day, casting shadows); 0: maps show only their lightmaps and emission."));

// Diagnostics: which of the map's own lamps light what (a colour difference against the game, map 55's shadows).
static TAutoConsoleVariable<int32> CVarOkStudioMapLampsOff(TEXT("ok.Studio.MapLampsOff"), 0,
	TEXT("Bit i hides the map's i-th lamp (load order, see the 'map lamp' log lines); -1 hides them all. Applied when the map's time is shown again."));
static int32 GShownMapLampsOff = 0;

/** The map sun's Light.shadowStrength, where it is not 1: what is left of the sun in its shadows. The library does not record
 *  it (its records are binary, a new field means converting every map again); read from the game with
 *  `run_map_tour.lua --lights-only` over every map (U269). */
static float OKStudioMapSunShadow(int32 Map)
{
	switch (Map)
	{
	case 5: return .85f;
	case 11: return .897f;
	case 16: return .116f;
	case 40: return .5f;
	case 50: case 51: case 52: case 54: case 57: return .807f;
	case 53: return .9f;
	case 55: return .85f;
	case 56: return .857f;
	case 58: return .87f;
	case 73: return .439f;
	default: return 1.f;
	}
}

void AOKSceneActor::ApplyMapTime(const FTransform& MapPlace)
{
	AKKPreviewActor* Map = MapPreview();
	// The map's times (okmodel_view: `_OKSun<t>Color` on its parts). Map.RangeTimeZone: the scene's time when the map
	// has it, else its first.
	FLinearColor Color, Angle;
	auto Value = [&](const TCHAR* Suffix, int32 T, FLinearColor& Out)
	{
		if (!Map || Map->Session.PartCount() <= 0) return false;
		const FTCHARToUTF8 Name(*FString::Printf(TEXT("_OKSun%d%s"), T, Suffix));
		return Map->Session.MaterialValue(0, Name.Get(), Out);
	};
	int32 Time = -1;
	if (Value(TEXT("Color"), Document->Post.SunType, Color)) Time = Document->Post.SunType;
	for (int32 T = 0; T < 4 && Time < 0; ++T) if (Value(TEXT("Color"), T, Color)) Time = T;
	int32 Components = 0;
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews) if (P.IsValid()) Components += P->GetComponents().Num();
	FLinearColor Lightmapping;
	const bool bBakedSun = Map && Map->Session.MaterialValue(0, "_OKSunLightmapping", Lightmapping) && FMath::RoundToInt(Lightmapping.R) == 2;
	const bool bSun = Time >= 0 && !bBakedSun && CVarOkStudioMapSun.GetValueOnGameThread() != 0;
	MapTimes = 0;
	for (int32 T = 0; T < 4; ++T) { FLinearColor Probe; if (Value(TEXT("Color"), T, Probe)) MapTimes |= 1 << T; }
	bMapSunBaked = bBakedSun;
	const int32 LampsOff = CVarOkStudioMapLampsOff.GetValueOnGameThread();
	if (Time == ShownMapTime && Components == ShownMapComponents && (MapSun != nullptr) == bSun && (!bSun || ShownMapSunPlace.Equals(GetActorTransform())) && LampsOff == GShownMapLampsOff) return;
	GShownMapLampsOff = LampsOff;
	ShownMapTime = Time;
	ShownMapComponents = Components;
	ShownMapSunPlace = GetActorTransform();
	// SunLightInfo.Set: every time's visibleList hidden, then the current time's shown (okmodel_view::mark_sun_visible).
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews)
	{
		if (!P.IsValid()) continue;
		TInlineComponentArray<UPrimitiveComponent*> Primitives(P.Get());
		for (UPrimitiveComponent* C : Primitives)
		{
			for (const FName& Tag : C->ComponentTags)
			{
				const FString S = Tag.ToString();
				if (S.StartsWith(TEXT("OKSunVisible"))) C->SetVisibility(Time >= 0 && ((FCString::Atoi(*S.Mid(12)) >> Time) & 1) != 0);
			}
			// The sun casts shadows (Unity: soft shadows), so the map shades itself: indoors it comes in by the windows.
			C->SetCastShadow(bSun && !C->ComponentHasTag(TEXT("OKShadowOff")));
			if (C->ComponentHasTag(TEXT("OKRendererDisabled"))) C->SetVisibility(false);
		}
	}
	// The map's lamps of a time of day show with that time's list (SunLightInfo.Set), the others always.
	int32 LampIndex = 0;
	for (const TPair<TWeakObjectPtr<ULightComponent>, uint32>& L : MapLights)
	{
		const bool bOff = LampsOff == -1 || (LampIndex < 31 && ((LampsOff >> LampIndex) & 1) != 0);
		++LampIndex;
		if (L.Key.IsValid()) L.Key->SetVisibility(!bOff && (L.Value == 0 || (Time >= 0 && ((L.Value >> Time) & 1) != 0)));
	}
	ItemsLit.Reset();
	MapSunMask = 0;
	if (!bSun)
	{
		if (MapSun) { MapSun->DestroyComponent(); MapSun = nullptr; }
		if (MapSunFill) { MapSunFill->DestroyComponent(); MapSunFill = nullptr; }
		return;
	}
	Value(TEXT("Color"), Time, Color);
	Value(TEXT("Angle"), Time, Angle);
	if (!MapSun)
	{
		MapSun = NewObject<UDirectionalLightComponent>(this, TEXT("MapSun"));
		MapSun->ForwardShadingPriority = 1000;
		MapSun->SetMobility(EComponentMobility::Movable);
		MapSun->SetupAttachment(RootComponent);
		MapSun->SetCastShadows(true);
		// The sun's culling mask is the map's layer: it lights the map (lighting channel 2), not the characters.
		MapSun->LightingChannels.bChannel0 = false;
		MapSun->LightingChannels.bChannel2 = true;
		MapSun->RegisterComponent();
	}
	// SetLight: the light's world Euler angles (Unity's light shines along its +Z, an Unreal light along +X), colour,
	// intensity. Unity Standard's Lambert diffuse is light * albedo; UE's physical
	// Lambert BRDF divides irradiance by pi. Authored Unity light Color is sRGB.
	const FQuat Turn(FVector::UpVector, UE_HALF_PI);
	MapSun->SetWorldRotation(GetActorQuat() * FOKStudioImport::UnityToUe(FVector::ZeroVector, FVector(Angle.R, Angle.G, Angle.B), FVector::OneVector).GetRotation() * Turn);
    const FLinearColor Irradiance=OKStudioLinearLightColor(FLinearColor(Color.R,Color.G,Color.B,1),Color.A);
    // ULightComponent stores an sRGB FColor; move HDR energy into intensity
    // before that quantization, preserving the source spectral ratios.
    const float Energy=FMath::Max3(Irradiance.R,Irradiance.G,Irradiance.B);
    MapSun->SetLightColor(Energy>0 ? FLinearColor(Irradiance.R/Energy,Irradiance.G/Energy,Irradiance.B/Energy,1) : FLinearColor::Black);
    // Light.shadowStrength s < 1 leaves 1 - s of the sun in its shadows. UE's ShadowAmount does that, but virtual shadow
    // maps (the project's shadows) ignore it: the shadows stayed fully dark and map 55's turned blue under its blue lamp
    // (U271). So the sun is split: s of it casts the shadows, 1 - s lights everything as a light that casts none.
    const float ShadowStrength = FMath::Clamp(OKStudioMapSunShadow(Document->Map), 0.f, 1.f);
    MapSun->SetIntensity(Energy*UE_PI*ShadowStrength);
    if (ShadowStrength < 1.f)
    {
        if (!MapSunFill)
        {
            MapSunFill = NewObject<UDirectionalLightComponent>(this, TEXT("MapSunFill"));
            MapSunFill->ForwardShadingPriority = 999;
            MapSunFill->SetMobility(EComponentMobility::Movable);
            MapSunFill->SetupAttachment(RootComponent);
            MapSunFill->SetCastShadows(false);
            MapSunFill->LightingChannels.bChannel0 = false;
            MapSunFill->LightingChannels.bChannel2 = true;
            MapSunFill->RegisterComponent();
        }
        MapSunFill->SetWorldRotation(MapSun->GetComponentQuat());
        MapSunFill->SetLightColor(MapSun->GetLightColor());
        MapSunFill->SetIntensity(Energy*UE_PI*(1.f-ShadowStrength));
    }
    else if (MapSunFill) { MapSunFill->DestroyComponent(); MapSunFill = nullptr; }
	// The items' forward light when it reaches their layer (UpdateItemLighting): Unity (-x, z, y) towards the light.
	FLinearColor Lo, Hi, Low24;
	if (Map->Session.MaterialValue(0, "_OKSunCullingLo", Lo) && Map->Session.MaterialValue(0, "_OKSunCullingHi", Hi))
		MapSunMask = uint32(FMath::RoundToInt(Lo.R)) | (uint32(FMath::RoundToInt(Hi.R)) << 16);
	else if (Map->Session.MaterialValue(0, "_OKSunCulling", Low24)) MapSunMask = uint32(FMath::RoundToInt(Low24.R));
	const FVector SunForward = MapSun->GetForwardVector();
	const FVector Towards = FVector(SunForward.X, -SunForward.Z, -SunForward.Y).GetSafeNormal();
	MapSunItemDirection = FLinearColor(Towards.X, Towards.Y, Towards.Z, 0.f);
	MapSunItemColor = FLinearColor(Irradiance.R, Irradiance.G, Irradiance.B, 1.f);
	// The map's water (StylizedWater, the lighthouse's Lux Water sea) is lit by the map's sun as Unity's ForwardBase
	// gives it: _LightColor0 the sun's colour times intensity, from the sun's direction (U166: the sea kept the same
	// colour at every time). Lux Water also takes the time's ambient (U169).
	FLinearColor Ambient;
	const bool bAmbient = OKStudioMapTimeAmbient(Document->Map, Time, Ambient);
	int32 SkyPattern = -1;
	const FLinearColor SkyLight = OKStudioMapSky(Document->Map, Time, SkyPattern) ? OKStudioSkyLight(SkyPattern) : FLinearColor::Black;
	FLinearColor WaterLight = FLinearColor::Black;
	for (const TPair<FLinearColor, uint32>& L : MapWaterLights)
		if (L.Value == 0 || (Time >= 0 && ((L.Value >> Time) & 1) != 0)) WaterLight += L.Key;
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews)
	{
		if (!P.IsValid()) continue;
		TInlineComponentArray<UMeshComponent*> Meshes(P.Get());
		for (UMeshComponent* Mesh : Meshes)
			for (int32 Slot = 0; Slot < Mesh->GetNumMaterials(); ++Slot)
			{
				UMaterialInstanceDynamic* Water = Cast<UMaterialInstanceDynamic>(Mesh->GetMaterial(Slot));
				float Speed = 0.f;
				if (Water && Water->GetScalarParameterValue(FMaterialParameterInfo(TEXT("_Wavesspeed")), Speed))
				{
					Water->SetVectorParameterValue(TEXT("_LightColor0"), MapSunItemColor);
					Water->SetVectorParameterValue(TEXT("_OKLightDir"), FLinearColor(MapSunItemDirection.R, MapSunItemDirection.G, MapSunItemDirection.B, 1.f));
					if (bAmbient) Water->SetVectorParameterValue(TEXT("_OKAmbient"), Ambient);
					Water->SetVectorParameterValue(TEXT("_OKWaterLight"), WaterLight);
					Water->SetVectorParameterValue(TEXT("_OKSkyLight"), SkyLight);
				}
			}
	}
	UE_LOG(LogTemp, Display, TEXT("OK studio: map time %d sun angle=(%.1f,%.1f,%.1f) colour=(%.2f,%.2f,%.2f) intensity=%.2f"), Time, Angle.R, Angle.G, Angle.B, Color.R, Color.G, Color.B, Color.A);
}

// A Studio map's realtime lamps (point, spot and extra directional lights the map scene keeps unbaked): Unreal lights
// on the map's lighting channel, at their node of the map prefab. Unity's point / spot attenuation (its falloff
// texture, 1 / (1 + 25 (d / range)^2), cut at the range) is approximated by Unreal's non-inverse-squared falloff.
namespace
{
	// Unity's directional cookie: the lamp's local (x, y) / cookie size + 0.5 reads the cookie's alpha. A UE light
	// function sees the light-space position swizzled to (local z, local y, local x) over LightFunctionScale (1 here);
	// this lamp's local y and z are Unity's x and y (AddMapLights' rotation), in centimetres.
	UMaterialInterface* OKMapCookieLightFunction()
	{
#if WITH_EDITOR
		static TStrongObjectPtr<UMaterial> Cached;
		if (Cached) return Cached.Get();
		UMaterial* Mat = NewObject<UMaterial>(GetTransientPackage(), NAME_None, RF_Transient);
		UMaterialEditorOnlyData* Ed = Mat ? Mat->GetEditorOnlyData() : nullptr;
		if (!Ed) return nullptr;
		Mat->MaterialDomain = MD_LightFunction;
		Mat->SetShadingModel(MSM_Unlit);
		auto Register = [Mat](UMaterialExpression* E) { E->Material = Mat; Mat->GetExpressionCollection().AddExpression(E); };
		auto* Light = NewObject<UMaterialExpressionLightVector>(Mat); Register(Light);
		auto* InvSize = NewObject<UMaterialExpressionScalarParameter>(Mat); InvSize->ParameterName = TEXT("InvSize"); InvSize->DefaultValue = 0.f; Register(InvSize);
		auto* Uv = NewObject<UMaterialExpressionCustom>(Mat); Uv->OutputType = CMOT_Float2; Uv->Description = TEXT("Unity directional cookie UV");
		Uv->Code = TEXT("return float2(L.y*S+.5,.5-L.x*S);");
		{ FCustomInput& I = Uv->Inputs.AddDefaulted_GetRef(); I.InputName = TEXT("L"); I.Input.Expression = Light; }
		{ FCustomInput& I = Uv->Inputs.AddDefaulted_GetRef(); I.InputName = TEXT("S"); I.Input.Expression = InvSize; }
		Register(Uv);
		auto* Cookie = NewObject<UMaterialExpressionTextureSampleParameter2D>(Mat); Cookie->ParameterName = TEXT("Cookie");
		Cookie->SamplerType = SAMPLERTYPE_LinearColor; Cookie->Coordinates.Expression = Uv; Register(Cookie);
		// The parameter's default must be a linear texture too: with the engine's sRGB DefaultTexture the material fails to
		// compile ("should be Color") and UE lights with the default light function, the whole map lit.
		static TStrongObjectPtr<UTexture2D> LinearWhite;
		if (!LinearWhite)
		{
			UTexture2D* White = UTexture2D::CreateTransient(1, 1, PF_B8G8R8A8);
			if (!White) return nullptr;
			White->SRGB = false;
			uint8* Texel = static_cast<uint8*>(White->GetPlatformData()->Mips[0].BulkData.Lock(LOCK_READ_WRITE));
			FMemory::Memset(Texel, 0xFF, 4);
			White->GetPlatformData()->Mips[0].BulkData.Unlock();
			White->UpdateResource();
			LinearWhite.Reset(White);
		}
		Cookie->Texture = LinearWhite.Get();
		Ed->EmissiveColor.Expression = Cookie; Ed->EmissiveColor.OutputIndex = 4; // alpha
		Mat->PreEditChange(nullptr);
		Mat->PostEditChange();
		Cached.Reset(Mat);
		return Mat;
#else
		return nullptr;
#endif
	}
}

void AOKSceneActor::AddMapLights(AKKPreviewActor* Map, const FString& Model, const FString& Root)
{
	const FString Json = FOkSession::OkModelMapLights(LibraryDirectory(), Model, Root);
	TArray<TSharedPtr<FJsonValue>> Lights;
	if (!Map || Json.IsEmpty() || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json), Lights)) return;
	// Each directional light gets its own forward shading priority (the editor build reports equal ones on screen): the
	// map's lights in order, under the map sun (1000) and the scene's own lights (2000 + id).
	int32 DirectionalPriority = 0;
	for (const TSharedPtr<FJsonValue>& V : Lights)
	{
		const TSharedPtr<FJsonObject> L = V->AsObject();
		if (!L) continue;
		auto Floats = [&L](const TCHAR* Field, int32 N)
		{
			TArray<float> Out;
			const TArray<TSharedPtr<FJsonValue>>* List = nullptr;
			if (L->TryGetArrayField(Field, List)) for (const TSharedPtr<FJsonValue>& X : *List) Out.Add(X->AsNumber());
			Out.SetNumZeroed(N);
			return Out;
		};
		const TArray<float> P = Floats(TEXT("pos"), 3), R = Floats(TEXT("rot"), 4), C = Floats(TEXT("color"), 4);
		const int32 Kind = L->GetIntegerField(TEXT("kind"));
		bool bCookie = false;
		L->TryGetBoolField(TEXT("cookie"), bCookie);
		const FLinearColor Irradiance = OKStudioLinearLightColor(FLinearColor(C[0], C[1], C[2], 1), float(L->GetNumberField(TEXT("intensity"))));
		// Lit from its height (Unity forward y, Unity's light shines along +Z), against the lighthouse's by day (0.6): the
		// night's low light gave its sea too much blue, map 50's high one too little foam.
		const float Height = FMath::Max(2.f * (R[3] * R[0] - R[1] * R[2]), 0.f) / .6f;
		if (L->GetStringField(TEXT("name")).Contains(TEXT("_water"))) MapWaterLights.Emplace(Irradiance * Height, uint32(L->GetNumberField(TEXT("times"))));
		// A directional light's cookie lights one tile of the map: without its texture the whole map got the light (map 50's
		// night ground, far over native's), so a cookie lamp is made only with it, as a light function (U272: map 53's shop).
		bool bCookieMap = false;
		L->TryGetBoolField(TEXT("cookie_map"), bCookieMap);
		TArray<uint8> CookiePng;
		UTexture2D* CookieTexture = nullptr;
		if (Kind == 1 && bCookie && bCookieMap && FOkSession::OkModelMapLightCookie(LibraryDirectory(), Model, Root, L->GetIntegerField(TEXT("node")), CookiePng))
			CookieTexture = FImageUtils::ImportBufferAsTexture2D(CookiePng);
		const double CookieSize = L->HasTypedField<EJson::Number>(TEXT("cookie_size")) ? L->GetNumberField(TEXT("cookie_size")) : 0.;
		UMaterialInterface* CookieFunction = CookieTexture && CookieSize > 0. ? OKMapCookieLightFunction() : nullptr;
		if (Kind == 1 && bCookie && !CookieFunction) continue;
		const float Range = float(L->GetNumberField(TEXT("range"))) * 100.f;
		ULightComponent* Light = nullptr;
		if (Kind == 1) { UDirectionalLightComponent* Sun = NewObject<UDirectionalLightComponent>(Map); Sun->ForwardShadingPriority = DirectionalPriority++; Light = Sun; }
		else if (Kind == 0)
		{
			USpotLightComponent* Spot = NewObject<USpotLightComponent>(Map);
			const float Half = float(L->GetNumberField(TEXT("spot_angle"))) * 0.5f;
			Spot->SetOuterConeAngle(Half);
			Spot->SetInnerConeAngle(Half * 0.8f);
			Light = Spot;
		}
		else Light = NewObject<UPointLightComponent>(Map);
		if (UPointLightComponent* Local = Cast<UPointLightComponent>(Light))
		{
			Local->SetAttenuationRadius(Range);
			Local->bUseInverseSquaredFalloff = false;
			Local->LightFalloffExponent = 8.f;
		}
		Light->SetMobility(EComponentMobility::Movable);
		Light->SetupAttachment(Map->GetRootComponent());
		// Unity prefab space (-x, z, y); a Unity light shines along its +Z, an Unreal light along +X.
		const FQuat Node = FQuat(-R[0], R[2], R[1], R[3]).GetNormalized();
		Light->SetRelativeLocation(FVector(-P[0], P[2], P[1]) * 100.0);
		Light->SetRelativeRotation(Node * FRotationMatrix::MakeFromXZ(FVector(0, 1, 0), FVector(0, 0, 1)).ToQuat());
		const float Energy = FMath::Max3(Irradiance.R, Irradiance.G, Irradiance.B);
		Light->SetLightColor(Energy > 0 ? FLinearColor(Irradiance.R / Energy, Irradiance.G / Energy, Irradiance.B / Energy, 1) : FLinearColor::Black);
		Light->SetIntensity(Energy * UE_PI);
		Light->SetCastShadows(L->GetIntegerField(TEXT("shadows")) != 0);
		// The culling mask: the map layer (11) is the map's lighting channel, the Chara layer (10) the characters'.
		const uint32 Mask = uint32(L->GetNumberField(TEXT("culling_mask")));
		Light->LightingChannels.bChannel0 = (Mask & (1u << 10)) != 0;
		Light->LightingChannels.bChannel2 = (Mask & (1u << 11)) != 0;
		if (CookieFunction)
		{
			bool bClamp = false;
			L->TryGetBoolField(TEXT("cookie_clamp"), bClamp);
			CookieTexture->AddressX = CookieTexture->AddressY = bClamp ? TA_Clamp : TA_Wrap;
			CookieTexture->SRGB = false;
			CookieTexture->UpdateResource();
			UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(CookieFunction, Light);
			Mid->SetTextureParameterValue(TEXT("Cookie"), CookieTexture);
			Mid->SetScalarParameterValue(TEXT("InvSize"), float(1. / (CookieSize * 100.)));
			Light->LightFunctionMaterial = Mid;
			Light->LightFunctionScale = FVector::OneVector;
			// Unity's cookie has no fade: it holds at any distance, and nothing is lit where it is off.
			Light->LightFunctionFadeDistance = 1e9f;
			Light->DisabledBrightness = 0.f;
		}
		Light->RegisterComponent();
		MapLights.Emplace(Light, uint32(L->GetNumberField(TEXT("times"))));
		UE_LOG(LogTemp, Display, TEXT("OK studio: map lamp %s kind=%d intensity=%.2f range=%.1f mask=%u times=%u"), *L->GetStringField(TEXT("name")), Kind,
			float(L->GetNumberField(TEXT("intensity"))), Range / 100.f, Mask, uint32(L->GetNumberField(TEXT("times"))));
	}
}

int32 AOKSceneActor::MapPartCount() const
{
	int32 Parts = 0;
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews) if (P.IsValid()) Parts += P->Session.PartCount();
	return Parts;
}

void AOKSceneActor::AdvanceAnimations(float DeltaSeconds)
{
    AdvanceCharacterFrames(DeltaSeconds, true);
}

namespace
{
	TAutoConsoleVariable<int32> CVarParallelPose(TEXT("ok.Studio.ParallelPose"), 1,
		TEXT("1: OK Studio solves its characters' poses (animation, hair and cloth) on worker threads at once, then refreshes their display on the game thread. 0: one after another on the game thread."));
	TAutoConsoleVariable<int32> CVarPipelinePose(TEXT("ok.Studio.PipelinePose"), 1,
		TEXT("With ok.Studio.ParallelPose: 1 refreshes each character's display as soon as its own solve is done (solves as tasks); 0 solves all (ParallelFor, the game thread helping) then refreshes. 1 by default: 5065 (9 characters) 67 -> 74 fps in A/B, 6964 the same."));
	TAutoConsoleVariable<int32> CVarSharePose(TEXT("ok.Studio.SharePose"), 1,
		TEXT("1: a Studio character's skeletal parts take the body's pose as their leader instead of each copying it."));
}

void AOKSceneActor::AdvanceCharacterFrames(float DeltaSeconds, bool bAdvancePhase)
{
    if (!Document || !FMath::IsFinite(DeltaSeconds) || DeltaSeconds < 0.f) return;
    const bool bUseTimelineClock = Document->Tracks.Num() > 0 || Document->TimelineTracks.Num() > 0 || bTimelineDriven;
    if (bAdvancePhase && !bUseTimelineClock) Document->ItemAnimationSeconds += DeltaSeconds;
    TArray<AKKPreviewActor*, TInlineAllocator<16>> Actors;
    const bool bSharePose = CVarSharePose.GetValueOnGameThread() != 0;
    for (auto& Pair : Shown)
    {
        AKKPreviewActor* Actor = Pair.Value.Preview.Get();
        const FOKSceneObject* Object = Document->Find(Pair.Key);
        if (!Actor || !Object || Object->Kind != EOKSceneObjectKind::Character) continue;
        // An anim player or a session clip (a video motion, PoseMode 2) runs on the scene's clock.
        if (Actor->OkPlayer || Actor->PoseMode == 2)
        {
            if (bUseTimelineClock)
                Pair.Value.Time = Object->Character.Time + Document->ItemAnimationSeconds * Object->Character.Speed;
            else if (bAdvancePhase)
                Pair.Value.Time += DeltaSeconds * Object->Character.Speed;
            // Forced looping starts a motion that ends over again (one that loops by itself wraps anyway).
            const float Length = Object->Character.bForceLoop && Actor->OkPlayer ? Actor->OkPlayer->Duration() : 0.f;
            Actor->AnimPhase = Length > 0.f ? FMath::Fmod(Pair.Value.Time, Length) : Pair.Value.Time;
        }
        // Scene actors have their own Tick disabled. A static FK pose still needs
        // a finishing pass so cloth receives the current limb pose and elapsed time.
        if (Actor->PoseMode == 0) Actor->bUserPoseDirty = true;
        Actor->bShareIdenticalPose = bSharePose;
        // Its face parts tick after this actor, so their own (worker) anim update takes the pose set below this frame.
        if (!Actor->bSceneTicksOrdered) Actor->OrderSceneTicks(this);
        Actors.Add(Actor);
    }
    // Each character's native solve touches only its own session: solved together on worker threads, then each
    // display refreshed here. A pose the split does not cover (a shape edit, other pose modes) runs whole here.
    // Each solve is its own task; a character's display is refreshed as soon as its solve is done, while the others
    // are still solving (the game thread's display work overlaps the workers' solves instead of following them all).
    if (CVarParallelPose.GetValueOnGameThread() != 0 && Actors.Num() > 0 && CVarPipelinePose.GetValueOnGameThread() == 0)
    {
        QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_ParallelSolve);
        TArray<uint8, TInlineAllocator<16>> Split;
        Split.SetNumZeroed(Actors.Num());
        ParallelFor(Actors.Num(), [&](int32 I) { Split[I] = Actors[I]->SolveScenePose(DeltaSeconds, false) ? 1 : 0; });
        for (int32 I = 0; I < Actors.Num(); ++I)
        {
            if (Split[I]) Actors[I]->FinishScenePose();
            else Actors[I]->ApplyPoseFrame(DeltaSeconds, false);
        }
        return;
    }
    if (CVarParallelPose.GetValueOnGameThread() != 0 && Actors.Num() > 0)
    {
        QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_PipelinedSolve);
        TArray<uint8, TInlineAllocator<16>> Split;
        Split.SetNumZeroed(Actors.Num());
        TArray<UE::Tasks::FTask, TInlineAllocator<16>> Solves;
        for (int32 I = 0; I < Actors.Num(); ++I)
            Solves.Add(UE::Tasks::Launch(UE_SOURCE_LOCATION, [Actor = Actors[I], &Split, I, DeltaSeconds] { Split[I] = Actor->SolveScenePose(DeltaSeconds, false) ? 1 : 0; }));
        TArray<bool, TInlineAllocator<16>> Done;
        Done.SetNumZeroed(Actors.Num());
        for (int32 Left = Actors.Num(); Left > 0;)
        {
            int32 Next = INDEX_NONE;
            for (int32 I = 0; I < Actors.Num() && Next == INDEX_NONE; ++I) if (!Done[I] && Solves[I].IsCompleted()) Next = I;
            if (Next == INDEX_NONE)
            {
                for (int32 I = 0; I < Actors.Num(); ++I) if (!Done[I]) { Solves[I].Wait(); Next = I; break; }
            }
            Done[Next] = true;
            --Left;
            if (Split[Next]) Actors[Next]->FinishScenePose();
            else Actors[Next]->ApplyPoseFrame(DeltaSeconds, false);
        }
        return;
    }
    for (AKKPreviewActor* Actor : Actors) Actor->ApplyPoseFrame(DeltaSeconds, false);
}

void AOKSceneActor::SetAnimationTime(int32 Id, float Time)
{
	FShown* Item = Shown.Find(Id);
	const FOKSceneObject* Object = Document ? Document->Find(Id) : nullptr;
	AKKPreviewActor* Actor = Item ? Item->Preview.Get() : nullptr;
	if (!Actor || !Object || Object->Kind != EOKSceneObjectKind::Character) return;
	if (Actor->OkPlayer || Actor->PoseMode == 2)
	{
		Item->Time = Object->Character.Time + Time * Object->Character.Speed;
		const float Length = Object->Character.bForceLoop && Actor->OkPlayer ? Actor->OkPlayer->Duration() : 0.f;
		Actor->AnimPhase = Length > 0.f ? FMath::Fmod(Item->Time, Length) : Item->Time;
	}
	Actor->ApplyPoseFrame(0.f, false);
}

void AOKSceneActor::Rebuild(int32 Id)
{
	if (FShown* Item = Shown.Find(Id)) Item->Kind = EOKSceneObjectKind::Folder == Item->Kind ? EOKSceneObjectKind::Character : EOKSceneObjectKind::Folder;
}

void AOKSceneActor::SetActiveVmdSource(int32 Id, const FString& VmdFile, const FString& OkAnimRelPath)
{
	if (VmdFile.IsEmpty() || OkAnimRelPath.IsEmpty()) ActiveVmdSources.Remove(Id);
	else ActiveVmdSources.Add(Id, FActiveVmdSource{ VmdFile, OkAnimRelPath });
}

void AOKSceneActor::SwapKeyedMotion(const FOKSceneObject& Object, FShown& Item)
{
	if (Object.Kind != EOKSceneObjectKind::Character || Item.Kind != EOKSceneObjectKind::Character || Object.Character.StudioAnimeNo < 0) return;
	const FOKSceneCharacter& C = Object.Character;
	FOKSceneCharacter Was = Item.Character;
	FOKSceneMotionFade Fade;
	Document->MotionFadeAt(Object.Id, Document->ItemAnimationSeconds, Fade);
	if (Was.StudioAnimeKind == C.StudioAnimeKind && Was.StudioAnimeGroup == C.StudioAnimeGroup && Was.StudioAnimeCategory == C.StudioAnimeCategory && Was.StudioAnimeNo == C.StudioAnimeNo && Item.Fade == Fade) return;
	// Only the motion differs: the timeline changing it, on the live character. Rebuilding stopped the picture for a moment.
	Was.StudioAnimeKind = C.StudioAnimeKind; Was.StudioAnimeGroup = C.StudioAnimeGroup; Was.StudioAnimeCategory = C.StudioAnimeCategory; Was.StudioAnimeNo = C.StudioAnimeNo;
	if (!Was.SameContent(C)) return;
	// An H motion with variants is blended at build.
	const FOKStudioAnim* Entry = FOKStudioCatalog::Get().FindAnim(C.StudioAnimeKind, C.StudioAnimeGroup, C.StudioAnimeCategory, C.StudioAnimeNo);
	if (!Entry || !Entry->Variants.IsEmpty()) return;
	const float Time = C.Time, Speed = C.Speed;
	FString Error;
	if (!SetCharacterAnimation(Object.Id, C.StudioAnimeKind, C.StudioAnimeGroup, C.StudioAnimeCategory, C.StudioAnimeNo, Error, &Fade))
	{
		UE_LOG(LogTemp, Warning, TEXT("OK studio: keyed motion of %s rebuilt: %s"), *Object.Name, *Error);
		return;
	}
	Item.Fade = Fade;
	// It starts its motion at 0; the key said when.
	if (FOKSceneObject* Doc = Document->Find(Object.Id)) { Doc->Character.Time = Time; Doc->Character.Speed = Speed; }
	Item.Character.Time = Time;
	SetAnimationTime(Object.Id, Document->ItemAnimationSeconds);
}

bool AOKSceneActor::SetCharacterAnimFile(int32 Id, const FString& File, FString& OutError)
{
	FShown* Item = Shown.Find(Id);
	FOKSceneObject* Object = Document ? Document->Find(Id) : nullptr;
	AKKPreviewActor* Actor = Item ? Item->Preview.Get() : nullptr;
	if (!Object || !Actor || Item->Kind != EOKSceneObjectKind::Character) { OutError = TEXT("no shown character"); return false; }
	UOKAnimSequence* Seq = UOKAnimationLibrary::LoadOkAnimFile(FPaths::IsRelative(File) ? FPaths::ProjectDir() / File : File, nullptr, NAME_None, OutError);
	const TSharedPtr<FOkAnimPlayer> Player = Seq ? Seq->CreatePlayer(OutError) : nullptr;
	if (!Player || !Actor->SetOkAnimation(Player, true)) { if (OutError.IsEmpty()) OutError = TEXT("animation not playable"); return false; }
	Actor->PoseMode = 3;
	Item->StudioAnim.Reset(Seq);
	Item->Time = 0.f;
	Item->Fade = FOKSceneMotionFade();
	// Both copies agree, so the next Sync keeps the character as it is.
	for (FOKSceneCharacter* C : { &Object->Character, &Item->Character })
	{
		C->StudioAnimeNo = -1; C->Animation.Reset(); C->AnimFile = File; C->Time = 0.f;
	}
	return true;
}

bool AOKSceneActor::SetCharacterAnimation(int32 Id, int32 Kind, int32 Group, int32 Category, int32 No, FString& OutError, const FOKSceneMotionFade* Fade)
{
	ActiveVmdSources.Remove(Id);
	FShown* Item = Shown.Find(Id);
	FOKSceneObject* Object = Document ? Document->Find(Id) : nullptr;
	AKKPreviewActor* Actor = Item ? Item->Preview.Get() : nullptr;
	if (!Object || !Actor || Item->Kind != EOKSceneObjectKind::Character) { OutError = TEXT("no shown character"); return false; }
	const FOKStudioAnim* Entry = FOKStudioCatalog::Get().FindAnim(Kind, Group, Category, No);
	if (!Entry || Entry->File.IsEmpty()) { OutError = FString::Printf(TEXT("studio animation %d/%d/%d/%d %s"), Kind, Group, Category, No, Entry ? TEXT("not converted") : TEXT("not in the library")); return false; }
	UOKAnimSequence* Seq = UOKAnimationLibrary::LoadOkAnimFile(LibraryDirectory() / Entry->File, nullptr, NAME_None, OutError);
	TSharedPtr<FOkAnimPlayer> Player = Seq && Fade && Fade->Duration > 0.f ? StudioFadePlayer(*Fade, *Seq) : nullptr;
	if (!Player && Seq) Player = Seq->CreatePlayer(OutError);
	if (!Player || !Actor->SetOkAnimation(Player, true)) { if (OutError.IsEmpty()) OutError = TEXT("animation not playable"); return false; }
	Actor->PoseMode = 3;
	Item->StudioAnim.Reset(Seq);
	Item->Time = 0.f;
	// Both copies agree, so the next Sync keeps the character as it is.
	for (FOKSceneCharacter* C : { &Object->Character, &Item->Character })
	{
		C->StudioAnimeKind = Kind; C->StudioAnimeGroup = Group; C->StudioAnimeCategory = Category; C->StudioAnimeNo = No;
		C->Animation.Reset(); C->Time = 0.f;
	}
	return true;
}

TArray<AActor*> AOKSceneActor::ObjectPreviews() const
{
	TArray<AActor*> Out;
	for (const auto& Pair : Shown) if (AKKPreviewActor* P = Pair.Value.Preview.Get()) Out.Add(P);
	return Out;
}

FString AOKSceneActor::MapTimeNote() const
{
	if (!Document || Document->Map < 0 || !MapPreview()) return FString();
	static const TCHAR* Names[] = { TEXT("朝"), TEXT("昼"), TEXT("夕"), TEXT("夜") };
	const int32 Want = FMath::Clamp(Document->Post.SunType, 0, 3);
	TArray<FString> Notes;
	if (!MapTimes) Notes.Add(TEXT("地圖沒有時段資料"));
	else if (!((MapTimes >> Want) & 1) && ShownMapTime >= 0 && ShownMapTime < 4) Notes.Add(FString::Printf(TEXT("地圖沒有「%s」，顯示「%s」"), Names[Want], Names[ShownMapTime]));
	// A map may give every time the same sun and show the same parts (the park): the buttons then change nothing, as in the
	// original. Said, or it reads as a broken button (U267).
	bool bSameTimes = MapTimes != 0 && !bMapSunBaked;
	AKKPreviewActor* Map = MapPreview();
	FLinearColor FirstColor, FirstAngle;
	bool bFirst = true;
	for (int32 T = 0; T < 4 && bSameTimes; ++T)
	{
		if (!((MapTimes >> T) & 1)) continue;
		FLinearColor Color, Angle;
		const FTCHARToUTF8 ColorName(*FString::Printf(TEXT("_OKSun%dColor"), T)), AngleName(*FString::Printf(TEXT("_OKSun%dAngle"), T));
		Map->Session.MaterialValue(0, ColorName.Get(), Color);
		Map->Session.MaterialValue(0, AngleName.Get(), Angle);
		if (bFirst) { FirstColor = Color; FirstAngle = Angle; bFirst = false; }
		else bSameTimes = Color.Equals(FirstColor) && Angle.Equals(FirstAngle);
	}
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews)
	{
		if (!bSameTimes || !P.IsValid()) continue;
		TInlineComponentArray<UPrimitiveComponent*> Primitives(P.Get());
		for (const UPrimitiveComponent* C : Primitives) for (const FName& Tag : C->ComponentTags) if (Tag.ToString().StartsWith(TEXT("OKSunVisible"))) bSameTimes = false;
	}
	if (bSameTimes) Notes.Add(TEXT("這張地圖各時段的光與物件都相同，換時段畫面不變，和原作一樣；要變暗用畫面設定的色調"));
	if (bMapSunBaked) Notes.Add(TEXT("光照烘焙在地圖貼圖裡，時段只換顯示的物件與天空"));
	else if (MapSun)
	{
		const FColor C = MapSun->GetLightColor().ToFColor(true);
		Notes.Add(FString::Printf(TEXT("太陽仰角 %.0f°、顏色 #%02X%02X%02X"), -MapSun->GetComponentRotation().Pitch, C.R, C.G, C.B));
	}
	return FString::Join(Notes, TEXT("；"));
}

void AOKSceneActor::MapPartBounds(TArray<FBox>& Out) const
{
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews)
	{
		if (!P.IsValid()) continue;
		TInlineComponentArray<UPrimitiveComponent*> Primitives(P.Get());
		for (const UPrimitiveComponent* C : Primitives)
			if (C && C->IsRegistered() && C->IsVisible()) Out.Add(C->Bounds.GetBox());
	}
}

void AOKSceneActor::ChairMesh(const FBox& Box, int32 Item, TArray<FVector>& Out) const
{
	const FBox Around = Box.ExpandBy(1.);
	const auto Read = [&](const AKKPreviewActor* Preview)
	{
		TInlineComponentArray<UProceduralMeshComponent*> Meshes(Preview);
		for (UProceduralMeshComponent* M : Meshes)
		{
			if (!M || !M->IsRegistered() || !M->IsVisible() || !Around.IsInside(M->Bounds.GetBox())) continue;
			const FMatrix ToWorld = M->GetRenderMatrix();
			for (int32 I = 0; I < M->GetNumSections(); ++I)
				if (const FProcMeshSection* Section = M->GetProcMeshSection(I))
					for (const uint32 Index : Section->ProcIndexBuffer)
						if (Section->ProcVertexBuffer.IsValidIndex(Index)) Out.Add(ToWorld.TransformPosition(Section->ProcVertexBuffer[Index].Position));
		}
	};
	if (Item >= 0) { if (const AKKPreviewActor* Preview = PreviewOf(Item)) Read(Preview); }
	else for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews) if (P.IsValid()) Read(P.Get());
}

AKKPreviewActor* AOKSceneActor::PreviewOf(int32 Id) const
{
	const FShown* Item = Shown.Find(Id);
	return Item ? Item->Preview.Get() : nullptr;
}

TArray<TPair<FString, float>> AOKSceneActor::BlendControlsOf(int32 Id) const
{
	TArray<TPair<FString, float>> Out;
	if (const FShown* Item = Shown.Find(Id))
		for (int32 I = 0; I < Item->BlendControls.Num(); ++I) Out.Emplace(Item->BlendControls[I], Item->AppliedBlend.IsValidIndex(I) ? Item->AppliedBlend[I] : -1.f);
	return Out;
}

bool AOKSceneActor::PlayTimeOf(int32 Id, float& Seconds, float& Length) const
{
	const FShown* Item = Shown.Find(Id);
	const AKKPreviewActor* Actor = Item ? Item->Preview.Get() : nullptr;
	if (!Actor || !(Actor->OkPlayer || Actor->PoseMode == 2)) return false;
	Length = Actor->OkPlayer ? Actor->OkPlayer->Duration() : 0.f;
	Seconds = Length > 0.f ? FMath::Fmod(FMath::Max(Item->Time, 0.f), Length) : Item->Time;
	return true;
}

USceneComponent* AOKSceneActor::ComponentOf(int32 Id) const
{
	const FShown* Item = Shown.Find(Id);
	return Item ? Item->Component.Get() : nullptr;
}

UCameraComponent* AOKSceneActor::ActiveCamera() const
{
	return Document ? Cast<UCameraComponent>(ComponentOf(Document->ActiveCamera)) : nullptr;
}

void AOKSceneActor::UpdateLooks(float DeltaSeconds, bool bApplyStaticPose)
{
	if (!Document) return;
	for (auto& Pair : Shown)
	{
		AKKPreviewActor* Actor = Pair.Value.Preview.Get();
		const FOKSceneObject* Object = Document->Find(Pair.Key);
		if (!Actor || !Object || Object->Kind != EOKSceneObjectKind::Character) continue;
		const FOKSceneCharacter& C = Object->Character;
		auto Target = [&](EOKSceneLook Mode, FVector& Out)
		{
			if (Mode == EOKSceneLook::Camera && bHasViewLocation) { Out = ViewLocation; return true; }
			if (Mode == EOKSceneLook::Point) { Out = Actor->GetActorTransform().TransformPosition(C.LookPoint); return true; }
			// Front and away in the character's space at head height (the default look point's: 140 cm, forward +Y).
			if (Mode == EOKSceneLook::Front) { Out = Actor->GetActorTransform().TransformPosition(FVector(0.f, 1000.f, 140.f)); return true; }
			if (Mode == EOKSceneLook::Away && bHasViewLocation) { Out = 2.f * Actor->GetActorTransform().TransformPosition(FVector(0.f, 0.f, 140.f)) - ViewLocation; return true; }
			return false;
		};
		FVector Look;
		if (C.EyesLook == EOKSceneLook::Fixed && (!Pair.Value.bFixedEyesApplied || Pair.Value.AppliedFixedEyes != C.FixedEyes || Pair.Value.AppliedFixedEyesPattern != C.FixedEyesPattern))
		{
			FVector Rates;
			if (Actor->Session.SetStudioFixedEyes(C.FixedEyes, C.FixedEyesPattern, Rates))
			{
				Actor->SetEyeGaze(Rates.X, Rates.Y, Rates.Z);
				Pair.Value.bFixedEyesApplied = true;
				Pair.Value.AppliedFixedEyes = C.FixedEyes;
				Pair.Value.AppliedFixedEyesPattern = C.FixedEyesPattern;
			}
			else Errors.Add(Pair.Key, TEXT("fixed eyes not applied"));
		}
		else if (C.EyesLook != EOKSceneLook::Fixed && Pair.Value.bFixedEyesApplied)
		{
			Actor->SetEyeGaze(0.f, 0.f, 0.f);
			Pair.Value.bFixedEyesApplied = false;
		}
		if (Target(C.EyesLook, Look)) { Actor->SetEyeLookTarget(Look, 1, true); Pair.Value.bEyesTracking = true; }
		else if (Pair.Value.bEyesTracking) { Actor->StopEyeLookTracking(); Pair.Value.bEyesTracking = false; }
		Actor->AdvanceEyeLook(DeltaSeconds);
		// Head look runs in the pose frame: a static character re-poses for it, an animated one gets it on its next frame.
		const bool bNeck = Target(C.NeckLook, Look);
		// Follow strength: the target's direction from the head turned only that far from straight ahead.
		if (bNeck && C.NeckFollow < 1.f)
		{
			const FTransform& T = Actor->GetActorTransform();
			const FVector Head = T.TransformPosition(FVector(0.f, 0.f, 140.f));
			const FVector Ahead = T.TransformVectorNoScale(FVector(0.f, 1.f, 0.f));
			const FVector To = Look - Head;
			const FQuat Turn = FQuat::FindBetweenNormals(Ahead, To.GetSafeNormal());
			Look = Head + FQuat::Slerp(FQuat::Identity, Turn, FMath::Clamp(C.NeckFollow, 0.f, 1.f)).RotateVector(Ahead) * FMath::Max(To.Size(), 100.f);
		}
		if (bNeck || Pair.Value.bNeckLooking)
		{
			const FVector Local = Actor->GetActorTransform().InverseTransformPosition(Look);
			Actor->Session.SetHeadLook(AKKPreviewActor::ActorLocalToUnity(Local), bNeck);
			Pair.Value.bNeckLooking = bNeck;
			Actor->bHeadLookPoseDirty = true;
			if (bApplyStaticPose && Actor->PoseMode == 0) Actor->ApplyPoseFrame(DeltaSeconds, false);
		}
	}
}

void AOKSceneActor::SetLoadThrottle(bool bOn)
{
	static IConsoleVariable* const MaxFps = IConsoleManager::Get().FindConsoleVariable(TEXT("t.MaxFPS"));
	const int32 Cap = FMath::Clamp(CVarOkStudioLoadMaxFps.GetValueOnGameThread(), 0, 240);
	if (MaxFps)
	{
		if (bOn && Cap > 0)
		{
			// Remember what it was, once: the cap is set every frame of the build, and reading it back after the first
			// frame would remember the cap itself.
			if (SavedMaxFps < 0.f) SavedMaxFps = MaxFps->GetFloat();
			if (MaxFps->GetFloat() != (float)Cap) MaxFps->Set((float)Cap, ECVF_SetByCode);
		}
		else if (SavedMaxFps >= 0.f)
		{
			MaxFps->Set(SavedMaxFps, ECVF_SetByCode);
			SavedMaxFps = -1.f;
		}
	}
	// Both are restored by what was saved rather than by the cvar, so turning the cvar off mid-load, or the scene
	// going away while it builds (EndPlay), still leaves the viewport drawing again.
	UGameViewportClient* Viewport = GEngine ? GEngine->GameViewport : nullptr;
	if (!Viewport) return;
	if (bOn && CVarOkStudioLoadSkipDraw.GetValueOnGameThread() != 0)
	{
		if (SavedWorldRendering < 0) SavedWorldRendering = Viewport->bDisableWorldRendering ? 1 : 0;
		Viewport->bDisableWorldRendering = true;
		// What tells the user the scene is coming is SOKStudioLoadOverlay (Slate, ZOrder 30, shown while
		// HasPendingBuilds()), photographed at 1920x1080 and 1280x720 on 2026-11-18. It has to exist: the world area
		// is blank, not the old frame, so without it a minute and a half of loading reads as a hang. If that overlay
		// ever goes away, this default goes back to 0.
		// (An AddOnScreenDebugMessage line stood here first. It could never draw: AOKStudioGameMode::StartPlay turns
		// engine screen messages off on purpose - OKStudioGameMode.cpp:27 - so it was a safety net in name only.)
	}
	else if (SavedWorldRendering >= 0)
	{
		Viewport->bDisableWorldRendering = SavedWorldRendering != 0;
		SavedWorldRendering = -1;
	}
}

void AOKSceneActor::SetFrozen(bool bFreeze)
{
	if (bFreeze == bFrozen) return;
	bFrozen = bFreeze;
	if (bFreeze)
	{
		// Their own tick advances the face clock (blinks) even though the scene poses them: off too, as the reader's pause.
		for (auto& Pair : Shown)
		{
			AKKPreviewActor* Actor = Pair.Value.Preview.Get();
			const FOKSceneObject* Object = Document ? Document->Find(Pair.Key) : nullptr;
			if (Actor && Object && Object->Kind == EOKSceneObjectKind::Character && Actor->IsActorTickEnabled()) { Actor->SetActorTickEnabled(false); FrozenTicking.Add(Actor); }
		}
	}
	else
	{
		for (const TWeakObjectPtr<AKKPreviewActor>& Actor : FrozenTicking) if (Actor.IsValid()) Actor->SetActorTickEnabled(true);
		FrozenTicking.Reset();
	}
}

void AOKSceneActor::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	// The throttle goes on while objects are still being built and comes off the moment they are not, so a finished
	// scene draws and runs at its own rate again. Sync clears bBuildsPending when it has built the last one.
	SetLoadThrottle(bBuildsPending && Document != nullptr);
	if (bBuildsPending && Document) Sync();
	// A sequence-driven scene shows SequenceTime instead of playing on its own.
    if (!SceneJson.IsEmpty()) ShowSequenceTime();
    // The passes below only read the scene: its objects by id through an index (they look every object and its
    // parents up each frame; a linear Find made that quadratic in a scene of thousands of items).
    const UOKSceneDocument::FFindScope FindScope(Document);
    // Prepare targets before the single pose/physics frame; UpdateLooks' direct
    // callers retain its standalone behavior without double-stepping static cloth.
    // Frozen (chara.pause): the characters take no step at all; the passes after this still place and light them.
    if (!bFrozen)
    {
    {QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_UpdateLooks);UpdateLooks(DeltaSeconds, false);}
    {QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_CharacterFrames);AdvanceCharacterFrames(DeltaSeconds, SceneJson.IsEmpty() && !bPauseAnimations);}
    }
	{QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_PlaceAttached);PlaceAttached();}
	{QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_ItemLighting);UpdateItemLighting();}
	{QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_Mirrors);UpdateMirrors();}
	{QUICK_SCOPE_CYCLE_COUNTER(STAT_OKScene_RealtimeProbes);UpdateRealtimeProbes();}
}

UTexture* AOKSceneActor::RealtimeProbe(AKKPreviewActor* Map, int32 Node, int32 Size, const FVector& UnityPosition)
{
	if (!Map) return nullptr;
	for (int32 I = 0; I < RealtimeProbeNodes.Num(); ++I)
		if (RealtimeProbeNodes[I].Key.Get() == Map && RealtimeProbeNodes[I].Value == Node && RealtimeProbes.IsValidIndex(I) && RealtimeProbes[I])
			return RealtimeProbes[I]->TextureTarget;
	UTextureRenderTargetCube* Target = NewObject<UTextureRenderTargetCube>(this);
	Target->bHDR = true;
	// Unity's realtime probe: a full mip chain, which the Standard shader's roughness picks from.
	Target->bAutoGenerateMips = true;
	Target->MipsSamplerFilter = TF_Trilinear;
	Target->Init(FMath::Clamp(FMath::RoundUpToPowerOfTwo(uint32(FMath::Max(Size, 16))), 16u, 256u), PF_FloatRGBA);
	Target->ClearColor = FLinearColor::Black;
	USceneCaptureComponentCube* Capture = NewObject<USceneCaptureComponentCube>(this);
	Capture->TextureTarget = Target;
	Capture->bCaptureEveryFrame = false;
	Capture->bCaptureOnMovement = false;
	Capture->SetupAttachment(Map->GetRootComponent());
	// Unity prefab space (-x, z, y), metres; the probe renders from its node.
	Capture->SetRelativeLocation(FVector(-UnityPosition.X, UnityPosition.Z, UnityPosition.Y) * 100.0);
	Capture->RegisterComponent();
	RealtimeProbes.Add(Capture);
	RealtimeProbeNodes.Emplace(Map, Node);
	RealtimeProbeFrames = FMath::Max(RealtimeProbeFrames, 30);
	UE_LOG(LogTemp, Display, TEXT("OK studio: realtime reflection probe node=%d size=%d at unity (%.2f, %.2f, %.2f)"), Node, Target->SizeX, UnityPosition.X, UnityPosition.Y, UnityPosition.Z);
	return Target;
}

void AOKSceneActor::UpdateRealtimeProbes()
{
	for (int32 I = RealtimeProbes.Num() - 1; I >= 0; --I)
	{
		if (RealtimeProbeNodes.IsValidIndex(I) && RealtimeProbeNodes[I].Key.IsValid() && RealtimeProbes[I]) continue;
		if (RealtimeProbes[I]) RealtimeProbes[I]->DestroyComponent();
		RealtimeProbes.RemoveAt(I);
		if (RealtimeProbeNodes.IsValidIndex(I)) RealtimeProbeNodes.RemoveAt(I);
	}
	if (RealtimeProbes.IsEmpty()) return;
	// Captured again for a while after the map changes (parts still arriving, another time of day): the map stands still.
	if (ShownMapTime != RealtimeProbeTime || bBuildsPending) { RealtimeProbeTime = ShownMapTime; RealtimeProbeFrames = FMath::Max(RealtimeProbeFrames, 30); }
	if (RealtimeProbeFrames <= 0) return;
	--RealtimeProbeFrames;
	for (USceneCaptureComponentCube* Capture : RealtimeProbes) if (Capture) Capture->CaptureScene();
}

void AOKSceneActor::UpdateMirrors()
{
	TArray<const AKKPreviewActor::FMirrorPart*> Mirrors;
	for (TActorIterator<AKKPreviewActor> It(GetWorld()); It; ++It)
		for (const AKKPreviewActor::FMirrorPart& M : It->MirrorParts)
			if (M.Material.IsValid() && M.Component.IsValid()) Mirrors.Add(&M);
	// Captures of mirrors that are gone.
	for (int32 C = MirrorCaptures.Num() - 1; C >= 0; --C)
		if (!MirrorCaptureMaterials[C].IsValid() || !Mirrors.ContainsByPredicate([&](const AKKPreviewActor::FMirrorPart* M) { return M->Material == MirrorCaptureMaterials[C]; }))
		{
			if (MirrorCaptures[C]) MirrorCaptures[C]->DestroyComponent();
			MirrorCaptures.RemoveAt(C);
			MirrorCaptureMaterials.RemoveAt(C);
		}
	if (Mirrors.IsEmpty()) return;
	APlayerController* Controller = GetWorld()->GetFirstPlayerController();
	if (!Controller || !Controller->PlayerCameraManager) return;
	const FMinimalViewInfo View = Controller->PlayerCameraManager->GetCameraCacheView();
	FVector2D ViewportSize(1280.0, 720.0);
	if (GEngine && GEngine->GameViewport) GEngine->GameViewport->GetViewportSize(ViewportSize);
	const double Aspect = ViewportSize.Y > 0.0 ? ViewportSize.X / ViewportSize.Y : 16.0 / 9.0;
	// MirrorReflection.m_TextureSize (1024 in every yamadamod mirror): the reflection's resolution, stretched over the view.
	const int32 TextureSize = 1024;
	const int32 W = FMath::Clamp(FMath::Min(int32(ViewportSize.X), TextureSize), 16, TextureSize), H = FMath::Clamp(FMath::Min(int32(ViewportSize.Y), TextureSize), 16, TextureSize);
	const FMatrix Rotation = FRotationMatrix(View.Rotation);
	const FVector Forward = Rotation.GetUnitAxis(EAxis::X), Up = Rotation.GetUnitAxis(EAxis::Z);
	const double TanX = FMath::Tan(FMath::DegreesToRadians(double(View.FOV)) * 0.5), TanY = TanX / Aspect;
	for (const AKKPreviewActor::FMirrorPart* M : Mirrors)
	{
		UPrimitiveComponent* Comp = M->Component.Get();
		const int32 Index = MirrorCaptureMaterials.IndexOfByKey(M->Material);
		USceneCaptureComponent2D* Capture = Index == INDEX_NONE ? nullptr : MirrorCaptures[Index].Get();
		if (!Capture)
		{
			UTextureRenderTarget2D* Target = NewObject<UTextureRenderTarget2D>(this);
			Target->RenderTargetFormat = RTF_RGBA8_SRGB;
			Target->ClearColor = FLinearColor::Black;
			Target->InitAutoFormat(W, H);
			Target->UpdateResourceImmediate(true);
			Capture = NewObject<USceneCaptureComponent2D>(this);
			Capture->SetupAttachment(RootComponent);
			Capture->CaptureSource = SCS_FinalColorLDR;
			// The reflection camera is a copy of the main camera without its image effects (see AddRenderCamera).
			FOKScenePost Plain;
			Plain.bBloom = Plain.bVignette = Plain.bDepthOfField = Plain.bFog = Plain.bAmbientOcclusion = Plain.bSunShafts = false;
			Plain.ColorFilter = -1;
			Plain.Exposure = 0.f;
			Plain.ApplyTo(Capture->PostProcessSettings);
			Capture->PostProcessBlendWeight = 1.f;
			Capture->bCaptureOnMovement = false;
			Capture->bUseCustomProjectionMatrix = true;
			Capture->TextureTarget = Target;
			Capture->HideComponent(Comp);
			Capture->RegisterComponent();
			M->Material->SetTextureParameterValue(TEXT("_ReflectionTex"), Target);
			MirrorCaptures.Add(Capture);
			MirrorCaptureMaterials.Add(M->Material);
			UE_LOG(LogTemp, Display, TEXT("OK studio: mirror %s %dx%d"), *Comp->GetName(), W, H);
		}
		Capture->bCaptureEveryFrame = Comp->IsVisible();
		if (!Capture->bCaptureEveryFrame) continue;
		// The plane in world space (normals take the inverse scale), facing the camera.
		const FTransform& T = Comp->GetComponentTransform();
		const FVector Point = T.TransformPosition(M->LocalPoint);
		FVector Normal = T.GetRotation().RotateVector(M->LocalNormal / T.GetScale3D()).GetSafeNormal();
		if (FVector::DotProduct(View.Location - Point, Normal) < 0.0) Normal = -Normal;
		const auto Reflect = [&Normal](const FVector& V) { return V - 2.0 * FVector::DotProduct(V, Normal) * Normal; };
		const FVector Location = View.Location - 2.0 * FVector::DotProduct(View.Location - Point, Normal) * Normal;
		// A right-handed camera along the mirrored forward and up: its picture is the reflection flipped left to right
		// (the mirror material samples at 1 - u).
		const FMatrix Axes = FRotationMatrix::MakeFromXZ(Reflect(Forward), Reflect(Up));
		Capture->SetWorldLocationAndRotation(Location, Axes.Rotator());
		// Unity's CalculateObliqueMatrix in Unreal's reversed-Z projection: clip z = w - k * d, with d the signed distance
		// to the mirror plane (view space x right, y up, z forward), so points behind the mirror fall in front of the near
		// plane. k keeps the depth of every visible point at or above 0 (the far end of the frustum's corner rays).
		const FVector Right = Axes.GetUnitAxis(EAxis::Y), CamUp = Axes.GetUnitAxis(EAxis::Z), CamForward = Axes.GetUnitAxis(EAxis::X);
		const double A = FVector::DotProduct(Normal, Right), B = FVector::DotProduct(Normal, CamUp), C = FVector::DotProduct(Normal, CamForward);
		const double E = FVector::DotProduct(Location - Point, Normal);
		double MaxRatio = 0.0;
		for (const double SX : { -1.0, 1.0 }) for (const double SY : { -1.0, 1.0 }) MaxRatio = FMath::Max(MaxRatio, A * SX * TanX + B * SY * TanY + C);
		const double K = MaxRatio > 1e-6 ? 0.999 / MaxRatio : 1.0;
		FMatrix Projection(FPlane(1.0 / TanX, 0.0, -K * A, 0.0), FPlane(0.0, 1.0 / TanY, -K * B, 0.0), FPlane(0.0, 0.0, 1.0 - K * C, 1.0), FPlane(0.0, 0.0, -K * E, 0.0));
		Capture->CustomProjectionMatrix = Projection;
	}
}

void AOKSceneActor::UpdateItemLighting()
{
	if (!Document) return;
	// Studio's character light (CameraLightCtrl: a scene-root light, turned by charaLight.rot) lights the Chara layer,
	// where Studio's characters and items are: its direction towards the light in Unity space, and its colour times
	// intensity (a dim character light leaves the characters in their toon shadow, as in Studio).
	// The toon shaders take one forward light: the shown character light, else the first shown directional light. A
	// hidden (switched off) light gives none; once the scene has had a light, no light on leaves the characters in
	// their toon shadow, so switching lights on and off shows on them.
	const ULightComponent* Light = nullptr;
	const FOKSceneLight* SourceLight = nullptr;
	float Intensity = 1.f;
	bool bAnyLight = false;
	for (const int32 Pass : { 0, 1 })
	{
		for (const FOKSceneObject& Object : Document->Objects)
		{
			if (Object.Kind != EOKSceneObjectKind::Light) continue;
			bAnyLight = true;
			if (Object.Light.Type != EOKSceneLightType::Directional || Object.Light.bMapOnly || (Pass == 0 && !Object.Light.bCharactersOnly) || !Document->IsShown(Object.Id)) continue;
			if (const FShown* S = Shown.Find(Object.Id); S && S->Component.IsValid())
				if ((Light = Cast<ULightComponent>(S->Component.Get()))) { Intensity = Object.Light.Intensity / 4.f; SourceLight = &Object.Light; break; }
		}
		if (Light) break;
	}
	bCharacterLightSeen = bCharacterLightSeen || bAnyLight;
	// The sky's ambient (Studio's ambient mode is Skybox: the sky controller updates the ambient probe) on the
	// scene renderers' unity_SHA*. Without a map or sky, native Studio's
	// empty environment is zero, rather than the Maker display environment.
	if (SkyShown != AmbientSky || Document->Map != AmbientMap || ShownMapTime != AmbientTime) { AmbientSky = SkyShown; AmbientMap = Document->Map; AmbientTime = ShownMapTime; AmbientLit.Reset(); }
	FLinearColor SH[3];
	TArray<FLinearColor> Higher = { FLinearColor(0,0,0,0), FLinearColor(0,0,0,0), FLinearColor(0,0,0,0), FLinearColor(0,0,0,1) };
	// A loaded map's scene is the active one: its RenderSettings give the ambient. Only with ambient mode Skybox does the
	// Studio sky's controller replace it (DynamicGI.UpdateEnvironment from the sky); a Trilight or Flat map keeps its
	// colours under the sky (native bath, map 62: sky on, ambient still its trilight).
	int32 MapMode = -1;
	FLinearColor MapSH[3];
	TArray<FLinearColor> MapHigher = Higher;
	const bool bMapAmbient = Document->Map >= 0 && OKStudioMapAmbient(Document->Map, MapSH[0], MapSH[1], MapSH[2], &MapHigher, &MapMode);
	const bool bSkyLit = AmbientSky >= 0 && !(bMapAmbient && (MapMode == 1 || MapMode == 3));
	// A Trilight map's colours change with the time of day (SunLightInfo sets them; U176: one colour at every time).
	if (bMapAmbient && MapMode == 1 && OKStudioMapTimeTrilight(Document->Map, ShownMapTime, SH[0], SH[1], SH[2])) {}
	else if (!bSkyLit && bMapAmbient) { for (int32 I = 0; I < 3; ++I) SH[I] = MapSH[I]; Higher = MapHigher; }
	else if (!(bSkyLit && OKStudioSkyAmbient(AmbientSky, SH[0], SH[1], SH[2]))
		&& !OKStudioMapAmbient(Document->Map, SH[0], SH[1], SH[2], &Higher))
	{
		FKKRuntimeMaterialScene Maker;
		OKApplyCharacterMakerLighting(Maker);
		SH[0] = Maker.Uniforms.FindRef(TEXT("unity_SHAr"));
		SH[1] = Maker.Uniforms.FindRef(TEXT("unity_SHAg"));
		SH[2] = Maker.Uniforms.FindRef(TEXT("unity_SHAb"));
	}
    TArray<AKKPreviewActor*> AmbientPreviews;
    for (const TPair<int32,FShown>& It:Shown)
        if ((It.Value.Kind==EOKSceneObjectKind::Character || It.Value.Kind==EOKSceneObjectKind::Item) && It.Value.Preview.IsValid())
            AmbientPreviews.Add(It.Value.Preview.Get());
    for (const auto& MapPreview:ShownMapPreviews) if(MapPreview.IsValid()) AmbientPreviews.Add(MapPreview.Get());
    for (AKKPreviewActor* Preview:AmbientPreviews)
    {
        if (AmbientLit.Contains(Preview)) continue;
		Preview->SetSharedVectorParameter(TEXT("unity_SHAr"), SH[0]);
		Preview->SetSharedVectorParameter(TEXT("unity_SHAg"), SH[1]);
		Preview->SetSharedVectorParameter(TEXT("unity_SHAb"), SH[2]);
		const FName Names[] = { TEXT("unity_SHBr"), TEXT("unity_SHBg"), TEXT("unity_SHBb"), TEXT("unity_SHC") };
		for (int32 I=0; I<4; ++I) Preview->SetSharedVectorParameter(Names[I], Higher[I]);
		// The legacy ambient (glstate_lightmodel_ambient = linear RenderSettings.ambientSkyColor / 2), which Shader Forge
		// main_StandardMDK_studio adds twice of whatever lights it. Native probe: Studio's empty scene has the sky colour
		// (0.318, 0.3405, 0.3885, 1.5); maps 15, 26 and 28 run with 0.1698 grey (Studio's SunLightInfo sets it per time
		// of day; the other maps' values are not recorded yet).
		Preview->SetSharedVectorParameter(TEXT("glstate_lightmodel_ambient"), Document->Map < 0
			? FLinearColor(0.0412349328f, 0.0474586822f, 0.0624753758f, 0.75f) : FLinearColor(0.01223285f, 0.01223285f, 0.01223285f, 0.5f));
		FLinearColor ReflectionHDR(1,1,0,0);
		// A map without a baked default reflection reflects Unity's black cube (native probe: reflection_default UnityBlackCube), not UE's sky.
		UTextureCube* Reflection = !bSkyLit ? OKStudioMapReflection(Document->Map,ReflectionHDR) : nullptr;
		if (!Reflection && !bSkyLit) Reflection = OKStudioBlackReflection();
		for(const FName Name:{FName(TEXT("unity_SpecCube0")),FName(TEXT("unity_SpecCube1"))})Preview->SetSharedTextureParameter(Name,Reflection);
		Preview->SetSharedVectorParameter(TEXT("unity_SpecCube0_HDR"),ReflectionHDR);
		Preview->SetSharedVectorParameter(TEXT("unity_SpecCube1_HDR"),ReflectionHDR);
        if(!Preview->bUseSharedParents)
        {
            FString Root;
            for(const FName Tag:Preview->Tags){const FString T=Tag.ToString();const FString Prefix=TEXT("OKStudioMapRoot=");if(T.StartsWith(Prefix))Root=T.Mid(Prefix.Len());}
            // Realtime probes (no cubemap in the bundle): the renderers they serve carry their node, face size, intensity
            // and place; the scene is captured there (native map 53: with its probes off the container's red falls from
            // 141 to 42, OK's dark; U272).
            struct FRealtime { int32 Size = 0; float Intensity = 1.f; FVector Place = FVector::ZeroVector; };
            TMap<int32,FRealtime> Realtime;
            TInlineComponentArray<UMeshComponent*> Meshes(Preview);
            for(UMeshComponent* Mesh:Meshes)for(const FName Tag:Mesh->ComponentTags)
            {
                const FString T=Tag.ToString(),Prefix=TEXT("OKReflectionRealtime=");if(!T.StartsWith(Prefix))continue;
                TArray<FString> F;T.Mid(Prefix.Len()).ParseIntoArray(F,TEXT(";"));if(F.Num()!=6)continue;
                FRealtime& R=Realtime.FindOrAdd(FCString::Atoi(*F[0]));R.Size=FCString::Atoi(*F[1]);R.Intensity=FCString::Atof(*F[2]);
                R.Place=FVector(FCString::Atof(*F[3]),FCString::Atof(*F[4]),FCString::Atof(*F[5]));
            }
            Preview->BindSourceReflectionProbes([&](int32 Node,FLinearColor& HDR)->UTexture*{
                if(const FRealtime* R=Realtime.Find(Node);R&&R->Size>0){HDR=FLinearColor(R->Intensity,1,0,0);if(UTexture* Cube=RealtimeProbe(Preview,Node,R->Size,R->Place))return Cube;}
                if(Node<0&&bSkyLit)return nullptr;UTexture* Cube=OKStudioMapReflection(Document->Map,HDR,Root,Node);return Cube||bSkyLit?Cube:OKStudioBlackReflection();});
        }
		AmbientLit.Add(Preview);
	}
	{
		const TMap<FName, FLinearColor> Globals = Document->Post.ShaderGlobals();
		bool bGlobalsChanged = Globals.Num() != AppliedShaderGlobals.Num();
		if (!bGlobalsChanged)
		{
			for (const TPair<FName, FLinearColor>& Pair : Globals)
			{
				const FLinearColor* Prev = AppliedShaderGlobals.Find(Pair.Key);
				if (!Prev || !Prev->Equals(Pair.Value, 1e-4f)) { bGlobalsChanged = true; break; }
			}
		}
		if (bGlobalsChanged) { AppliedShaderGlobals = Globals; ShaderGlobalsLit.Reset(); }
		for (const TPair<int32, FShown>& It : Shown)
		{
			if (It.Value.Kind != EOKSceneObjectKind::Character && It.Value.Kind != EOKSceneObjectKind::Item) continue;
			AKKPreviewActor* Preview = It.Value.Preview.Get();
			if (!Preview || ShaderGlobalsLit.Contains(Preview)) continue;
			Preview->StudioShaderGlobals = Globals;
			for (const TPair<FName, FLinearColor>& Pair : Globals)
				Preview->SetSharedVectorParameter(Pair.Key, Pair.Value);
			ShaderGlobalsLit.Add(Preview);
		}
	}
	{
		const FVector WorldTowards = Light ? (-Light->GetForwardVector()).GetSafeNormal() : FVector::ZeroVector;
		for (const TPair<int32, FShown>& It : Shown)
		{
			if (It.Value.Kind != EOKSceneObjectKind::Character) continue;
			AKKPreviewActor* Preview = It.Value.Preview.Get();
			if (!Preview) continue;
			const bool bCast = Document->Post.bShadow && Light && SourceLight && SourceLight->bShadows
				&& SourceLight->ShadowStrength > KINDA_SMALL_NUMBER && Intensity > KINDA_SMALL_NUMBER
				&& !Preview->IsOutsideLayerMask(1u << 10);
			Preview->SetToonShadowLight(WorldTowards, bCast ? FMath::Clamp(SourceLight->ShadowStrength, 0.f, 1.f) : 0.f);
		}
	}
	if (!Light && !bCharacterLightSeen && MapSunMask == 0) return;
	FLinearColor Direction = ItemLightDirection.A < 0.f ? FLinearColor(0.f, 0.f, -1.f, 0.f) : ItemLightDirection;
	FLinearColor Color(0.f, 0.f, 0.f, 0.f);
	if (Light)
	{
		const FVector F = Light->GetForwardVector();
		// Unreal (x, y, z) is Unity (-x, z, y); towards the light is against the light's forward.
		const FVector Towards = FVector(F.X, -F.Z, -F.Y).GetSafeNormal();
		Direction = FLinearColor(Towards.X, Towards.Y, Towards.Z, 0.f);
		// Unity's linear renderer converts the final gamma-space light colour,
		// including intensity; values above one use its GammaToLinearSpace HDR tail.
		Color = OKStudioLinearLightColor(SourceLight->Color, Intensity);
	}
	if (!Direction.Equals(ItemLightDirection, 1e-4f) || !Color.Equals(ItemLightColor, 1e-4f)) { ItemLightDirection = Direction; ItemLightColor = Color; ItemsLit.Reset(); }
	for (const TPair<int32, FShown>& It : Shown)
	{
		const bool bLit = It.Value.Kind == EOKSceneObjectKind::Item || It.Value.Kind == EOKSceneObjectKind::Character;
		AKKPreviewActor* Preview = bLit ? It.Value.Preview.Get() : nullptr;
		if (!Preview || (It.Value.Kind == EOKSceneObjectKind::Item && !Preview->bStudioItemShading) || ItemsLit.Contains(Preview)) continue;
		Preview->SetSharedVectorParameter(TEXT("_WorldSpaceLightPos0"), ItemLightDirection);
		// The character light's culling mask is the Chara layer (10) alone: items on another layer (the landscape
		// pieces on Map, 11) get no forward light, _LightColor0 is black for them (native probe: hiding the light
		// leaves them unchanged).
		const bool bUnreached = It.Value.Kind == EOKSceneObjectKind::Item && Preview->IsOutsideLayerMask(1u << 10);
		// Unity forward rendering gives an object the brightest directional light whose culling mask has its layer:
		// items authored on the map layer (11: sand, grass, landscape pieces) are lit by the map's own sun.
		const bool bSun = It.Value.Kind == EOKSceneObjectKind::Item && MapSunMask != 0 && !Preview->IsOutsideLayerMask(MapSunMask)
			&& (bUnreached || MapSunItemColor.GetLuminance() > ItemLightColor.GetLuminance());
		if (bSun) Preview->SetSharedVectorParameter(TEXT("_WorldSpaceLightPos0"), MapSunItemDirection);
		if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_STUDIO_LIGHTING_AUDIT")) == TEXT("1"))
		{
			FString LayerTags; TInlineComponentArray<UMeshComponent*> Meshes(Preview);
			for (const UMeshComponent* M : Meshes) for (const FName& T : M->ComponentTags) if (T.ToString().StartsWith(TEXT("OKLayer"))) { LayerTags += T.ToString() + TEXT(" "); break; }
			UE_LOG(LogTemp, Display, TEXT("OK studio item light %s item=%d/%d/%d unreached=%d layers=%s"), *Preview->GetName(), Document->Find(It.Key) ? Document->Find(It.Key)->Item.Group : -1, Document->Find(It.Key) ? Document->Find(It.Key)->Item.Category : -1, Document->Find(It.Key) ? Document->Find(It.Key)->Item.No : -1, int32(bUnreached), *LayerTags.Left(60));
		}
		Preview->SetSharedVectorParameter(TEXT("_LightColor0"), bSun ? FLinearColor(MapSunItemColor.R, MapSunItemColor.G, MapSunItemColor.B, ItemLightColor.A)
			: bUnreached ? FLinearColor(0.f, 0.f, 0.f, ItemLightColor.A) : ItemLightColor);
		ItemsLit.Add(Preview);
	}
}

void AOKSceneActor::PlaceAttached()
{
	if (!Document) return;
	// A placement that hangs on no character bone and under no animated item (Studio's child animations) is the same
	// until the scene changes: placed once per placement generation (a sync, the scene actor moving) instead of every
	// frame (a scene of thousands of items spent ~1.7 ms here).
	if (!GetActorTransform().Equals(PlacedActorTransform, 0.)) { PlacedActorTransform = GetActorTransform(); ++PlaceGeneration; }
	struct FDeferConstraints { AOKSceneActor* Self; ~FDeferConstraints() { Self->SolveConstraints(); } } DeferConstraints{ this };
	const FOKStudioCatalog& Catalog = FOKStudioCatalog::Get();
	for (const FOKSceneObject& Object : Document->Objects)
	{
		bool bAttached = false, bMoving = false;
		for (int32 Steps = 0, Cur = Object.Id; Cur >= 0 && Steps < UOKSceneDocument::MaxDepth; ++Steps)
		{
			const FOKSceneObject* O = Document->Find(Cur);
			if (!O) break;
			bAttached = bAttached || !O->AttachBone.IsEmpty() || O->Kind == EOKSceneObjectKind::Item;
			const FOKSceneObject* P = Document->Find(O->Parent);
			bMoving = bMoving || !O->AttachBone.IsEmpty() || (P && P->Kind == EOKSceneObjectKind::Character)
				|| (P && P->Kind == EOKSceneObjectKind::Item && Catalog.HasChildAnimation(P->Item.Group, P->Item.Category, P->Item.No, P->Item.AnimePattern));
			Cur = O->Parent;
		}
		FShown* Item = bAttached ? Shown.Find(Object.Id) : nullptr;
		if (!Item) continue;
		if (!bMoving && Item->PlacedGeneration == PlaceGeneration) continue;
		Item->PlacedGeneration = PlaceGeneration;
		const FTransform World = Document->WorldTransform(Object.Id) * GetActorTransform();
		if (AKKPreviewActor* Preview = Item->Preview.Get()) Preview->SetActorTransform(Compose(Item->RenderCorrection, World));
		if (USceneComponent* Component = Item->Component.Get()) Component->SetWorldTransform(Compose(Item->ComponentOffset, World));
	}
}

void AOKSceneActor::SolveConstraints()
{
	if (!Document || Document->Constraints.IsEmpty()) return;
	const FQuat CamTurn(FVector::UpVector, UE_HALF_PI);
	const FQuat CamTurnInv(FVector::UpVector, -UE_HALF_PI);
	auto SceneUeToUnity = [&](const FTransform& T, bool bCamOrLight, FVector& OutPos, FQuat& OutRot, FVector& OutScale)
	{
		const FVector L = T.GetLocation() * 0.01;
		OutPos = FVector(-L.X, L.Z, L.Y);
		const FQuat Q = (bCamOrLight ? (T.GetRotation() * CamTurnInv) : T.GetRotation()).GetNormalized();
		OutRot = FQuat(-Q.X, Q.Z, Q.Y, Q.W).GetNormalized();
		const FVector S = T.GetScale3D();
		OutScale = FVector(S.X, S.Z, S.Y);
	};
	auto UnityToSceneUe = [&](const FVector& UPos, const FQuat& URot, const FVector& UScale, bool bCamOrLight) -> FTransform
	{
		FQuat Q(-URot.X, URot.Z, URot.Y, URot.W);
		Q.Normalize();
		if (bCamOrLight) Q = (Q * CamTurn).GetNormalized();
		return FTransform(Q, FVector(-UPos.X, UPos.Z, UPos.Y) * 100.0, FVector(UScale.X, UScale.Z, UScale.Y));
	};

	TMap<int32, FTransform> ConstrainedSceneWorld;
	TMap<int32, AKKPreviewActor*> DirtyConstraintChars;
	auto FlushDirtyChar = [&](int32 CharId)
	{
		if (AKKPreviewActor* Pending = DirtyConstraintChars.FindRef(CharId))
		{
			DirtyConstraintChars.Remove(CharId);
			Pending->ApplyPoseFrame(0.f, false);
		}
	};
	auto GetSceneWorld = [&](int32 ObjId) -> FTransform
	{
		if (const FTransform* Direct = ConstrainedSceneWorld.Find(ObjId)) return *Direct;
		for (int32 Steps = 0, Cur = ObjId; Cur >= 0 && Steps < UOKSceneDocument::MaxDepth; ++Steps)
		{
			const FOKSceneObject* O = Document->Find(Cur);
			if (!O) break;
			if (O->Parent >= 0)
				if (const FTransform* AncWorld = ConstrainedSceneWorld.Find(O->Parent))
				{
					const FTransform OrigAncWorld = Document->WorldTransform(O->Parent);
					const FTransform Rel = Document->WorldTransform(ObjId).GetRelativeTransform(OrigAncWorld);
					return Compose(Rel, *AncWorld);
				}
			Cur = O->Parent;
		}
		return Document->WorldTransform(ObjId);
	};

	for (const FOKSceneConstraint& Con : Document->Constraints)
	{
		if (!Con.bEnabled) continue;
		const FOKSceneObject* ChildObj = Document->Find(Con.ChildId);
		FShown* ChildShown = Shown.Find(Con.ChildId);
		if (!ChildObj || !ChildShown) continue;

		FVector ParentPos = FVector::ZeroVector, ParentScale = FVector::OneVector;
		FQuat ParentRot = FQuat::Identity;
		if (Con.ParentId == -2)
		{
			const int32 CamId = Document->ActiveCamera >= 0 ? Document->ActiveCamera : Document->StudioCameraId;
			const FOKSceneObject* CamObj = Document->Find(CamId);
			if (!CamObj) continue;
			SceneUeToUnity(GetSceneWorld(CamId), true, ParentPos, ParentRot, ParentScale);
		}
		else
		{
			const FOKSceneObject* ParentObj = Document->Find(Con.ParentId);
			if (!ParentObj) continue;
			FlushDirtyChar(Con.ParentId);
			const FTransform ParentObjWorld = GetSceneWorld(Con.ParentId);
			if (Con.ParentBone.IsEmpty())
			{
				const bool bParentCamLight = ParentObj->Kind == EOKSceneObjectKind::Camera || ParentObj->Kind == EOKSceneObjectKind::Light;
				SceneUeToUnity(ParentObjWorld, bParentCamLight, ParentPos, ParentRot, ParentScale);
			}
			else if (ParentObj->Kind == EOKSceneObjectKind::Character)
			{
				auto ParentIkEff = [](const FString& B) -> int32
				{
					if (B == TEXT("cf_t_hips") || B == TEXT("cm_t_hips")) return 0;
					if (B == TEXT("cf_t_shoulder_L") || B == TEXT("cm_t_shoulder_L")) return 1;
					if (B == TEXT("cf_t_shoulder_R") || B == TEXT("cm_t_shoulder_R")) return 2;
					if (B == TEXT("cf_t_waist_L") || B == TEXT("cm_t_waist_L")) return 3;
					if (B == TEXT("cf_t_waist_R") || B == TEXT("cm_t_waist_R")) return 4;
					if (B == TEXT("cf_t_hand_L") || B == TEXT("cm_t_hand_L")) return 5;
					if (B == TEXT("cf_t_hand_R") || B == TEXT("cm_t_hand_R")) return 6;
					if (B == TEXT("cf_t_leg_L") || B == TEXT("cm_t_leg_L")) return 7;
					if (B == TEXT("cf_t_leg_R") || B == TEXT("cm_t_leg_R")) return 8;
					if (B == TEXT("cf_t_elbo_L") || B == TEXT("cm_t_elbo_L")) return 9;
					if (B == TEXT("cf_t_elbo_R") || B == TEXT("cm_t_elbo_R")) return 10;
					if (B == TEXT("cf_t_knee_L") || B == TEXT("cm_t_knee_L")) return 11;
					if (B == TEXT("cf_t_knee_R") || B == TEXT("cm_t_knee_R")) return 12;
					return -1;
				};
				const int32 Eff = ParentIkEff(Con.ParentBone);
				const FShown* ParentShown = Shown.Find(Con.ParentId);
				const TArray<FOKSceneIkTarget>* ActiveParentIk = ParentShown && ParentShown->AppliedIk.Num() ? &ParentShown->AppliedIk : &ParentObj->Character.Ik;
				const FOKSceneIkTarget* ExistingIk = (Eff >= 0 && ActiveParentIk) ? ActiveParentIk->FindByPredicate([Eff](const FOKSceneIkTarget& T) { return T.Effector == Eff; }) : nullptr;
				if (ExistingIk)
				{
					const FTransform RelUe(FOKStudioImport::UnityToUe(FVector::ZeroVector, ExistingIk->Euler, FVector::OneVector).GetRotation(), ExistingIk->Position, FVector::OneVector);
					SceneUeToUnity(Compose(RelUe, ParentObjWorld), false, ParentPos, ParentRot, ParentScale);
				}
				else
				{
					FTransform BoneRel;
					if (!Document->BoneFrame || !Document->BoneFrame(Con.ParentId, Con.ParentBone, BoneRel)) continue;
					SceneUeToUnity(Compose(BoneRel, ParentObjWorld), false, ParentPos, ParentRot, ParentScale);
				}
			}
			else if (ParentObj->Kind == EOKSceneObjectKind::Item)
			{
				FString Model, Prefab, DummyErr;
				FVector NodePos = FVector::ZeroVector, NodeScale = FVector::OneVector;
				FQuat NodeRot = FQuat::Identity;

				if (ItemModel(ParentObj->Item, Model, Prefab, DummyErr)
					&& FOkSession::OkModelNodeWorld(LibraryDirectory(), Model, Prefab, Con.ParentBone, NodePos, NodeRot, NodeScale))
				{
					const FTransform NodeUe(FQuat(-NodeRot.X, NodeRot.Z, NodeRot.Y, NodeRot.W).GetNormalized(),
						FVector(-NodePos.X, NodePos.Z, NodePos.Y) * 100.0, FVector(NodeScale.X, NodeScale.Z, NodeScale.Y));
					const FShown* ParentShown = Shown.Find(Con.ParentId);
					const FTransform Corr = ParentShown ? ParentShown->RenderCorrection : FTransform::Identity;
					SceneUeToUnity(Compose(Compose(NodeUe, Corr), ParentObjWorld), false, ParentPos, ParentRot, ParentScale);
				}
				else
				{
					SceneUeToUnity(ParentObjWorld, false, ParentPos, ParentRot, ParentScale);
				}
			}
			else
			{
				SceneUeToUnity(ParentObjWorld, false, ParentPos, ParentRot, ParentScale);
			}
		}

		FVector OutPos = FVector::ZeroVector, OutScale = FVector::OneVector;
		FQuat OutRot = FQuat::Identity;
		const bool bChildCamLight = ChildObj->Kind == EOKSceneObjectKind::Camera || ChildObj->Kind == EOKSceneObjectKind::Light;
		const FTransform ChildObjWorld = GetSceneWorld(Con.ChildId);
		if (ChildObj->Kind == EOKSceneObjectKind::Character && Con.ChildIkEffector >= 0)
		{
			const TArray<FOKSceneIkTarget>& ActiveIk = ChildShown->AppliedIk.Num() ? ChildShown->AppliedIk : ChildObj->Character.Ik;
			if (const FOKSceneIkTarget* Existing = ActiveIk.FindByPredicate([&](const FOKSceneIkTarget& T) { return T.Effector == Con.ChildIkEffector; }))
			{
				const FTransform RelUe(FOKStudioImport::UnityToUe(FVector::ZeroVector, Existing->Euler, FVector::OneVector).GetRotation(), Existing->Position, FVector::OneVector);
				SceneUeToUnity(Compose(RelUe, ChildObjWorld), false, OutPos, OutRot, OutScale);
			}
			else
			{
				SceneUeToUnity(ChildObjWorld, false, OutPos, OutRot, OutScale);
			}
		}
		else if (ChildObj->Kind == EOKSceneObjectKind::Character && !Con.ChildBone.IsEmpty())
		{
			FlushDirtyChar(Con.ChildId);
			FTransform BoneRel;
			if (Document->BoneFrame && Document->BoneFrame(Con.ChildId, Con.ChildBone, BoneRel))
				SceneUeToUnity(Compose(BoneRel, ChildObjWorld), false, OutPos, OutRot, OutScale);
			else
				SceneUeToUnity(ChildObjWorld, false, OutPos, OutRot, OutScale);
		}
		else
		{
			SceneUeToUnity(ChildObjWorld, bChildCamLight, OutPos, OutRot, OutScale);
		}

		if (Con.bPosition)
		{
			const FVector Movement = ParentPos - Con.OrigParentPos;
			const FVector LocalPt = (!Con.bMirrorPosition ? Movement * (Con.PosFactor - 1.f) : -Movement * (Con.PosFactor + 1.f)) + Con.PositionOffset;
			const FVector ValPos = ParentPos + ParentRot.RotateVector(ParentScale * LocalPt);
			if (Con.bLockPosX) OutPos.X = ValPos.X;
			if (Con.bLockPosY) OutPos.Y = ValPos.Y;
			if (Con.bLockPosZ) OutPos.Z = ValPos.Z;
		}
		if (Con.bRotation)
		{
			FQuat ValRot = OutRot;
			if (!Con.bLookAt)
			{
				FQuat RotChange = Con.OrigParentRot.Inverse() * ParentRot;
				if (!FMath::IsNearlyEqual(Con.RotFactor, 1.f, 1e-4f))
					RotChange = FQuat::Slerp(FQuat::Identity, RotChange, Con.RotFactor).GetNormalized();
				ValRot = (!Con.bMirrorRotation ? (Con.OrigParentRot * RotChange) : (Con.OrigParentRot * RotChange.Inverse())) * Con.RotationOffset;
				ValRot.Normalize();
			}
			else
			{
				const FVector ToParentScene = UnityToSceneUe(ParentPos, FQuat::Identity, FVector::OneVector, false).GetLocation()
					- UnityToSceneUe(OutPos, FQuat::Identity, FVector::OneVector, false).GetLocation();
				if (ToParentScene.SizeSquared() > 1e-6)
				{
					const FQuat LookUe = FRotationMatrix::MakeFromYZ(ToParentScene.GetSafeNormal(), FVector::UpVector).ToQuat();
					const FQuat LookUnity(-LookUe.X, LookUe.Z, LookUe.Y, LookUe.W);
					ValRot = (LookUnity.GetNormalized() * Con.RotationOffset).GetNormalized();
				}
			}
			if (Con.bLockRotX && Con.bLockRotY && Con.bLockRotZ)
			{
				OutRot = ValRot;
			}
			else if (Con.bLockRotX || Con.bLockRotY || Con.bLockRotZ)
			{
				float CurE[3] = { 0.f, 0.f, 0.f }, ValE[3] = { 0.f, 0.f, 0.f };
				const float CurQ[4] = { float(OutRot.X), float(OutRot.Y), float(OutRot.Z), float(OutRot.W) };
				const float ValQ[4] = { float(ValRot.X), float(ValRot.Y), float(ValRot.Z), float(ValRot.W) };
				ok_unity_quat_to_euler(CurQ, CurE);
				ok_unity_quat_to_euler(ValQ, ValE);
				const FVector MergedEuler(
					Con.bLockRotX ? ValE[0] : CurE[0],
					Con.bLockRotY ? ValE[1] : CurE[1],
					Con.bLockRotZ ? ValE[2] : CurE[2]);
				const FQuat MergedUe = FOKStudioImport::UnityToUe(FVector::ZeroVector, MergedEuler, FVector::OneVector).GetRotation();
				OutRot = FQuat(-MergedUe.X, MergedUe.Z, MergedUe.Y, MergedUe.W).GetNormalized();
			}
		}
		if (Con.bScale)
		{
			const FVector SafeOrig(
				FMath::Abs(Con.OrigParentScale.X) > 1e-5f ? Con.OrigParentScale.X : 1.f,
				FMath::Abs(Con.OrigParentScale.Y) > 1e-5f ? Con.OrigParentScale.Y : 1.f,
				FMath::Abs(Con.OrigParentScale.Z) > 1e-5f ? Con.OrigParentScale.Z : 1.f);
			FVector Ratio = ParentScale / SafeOrig;
			if (Con.bMirrorScale)
			{
				Ratio = FVector(
					FMath::Abs(Ratio.X) > 1e-5f ? 1.f / Ratio.X : 1.f,
					FMath::Abs(Ratio.Y) > 1e-5f ? 1.f / Ratio.Y : 1.f,
					FMath::Abs(Ratio.Z) > 1e-5f ? 1.f / Ratio.Z : 1.f);
			}
			const FVector ValScale = Con.OrigParentScale * FMath::Lerp(FVector::OneVector, Ratio, Con.ScaleFactor) * Con.ScaleOffset;
			if (Con.bLockScaleX) OutScale.X = ValScale.X;
			if (Con.bLockScaleY) OutScale.Y = ValScale.Y;
			if (Con.bLockScaleZ) OutScale.Z = ValScale.Z;
		}

		if (ChildObj->Kind == EOKSceneObjectKind::Character && Con.ChildIkEffector >= 0)
		{
			AKKPreviewActor* ChildActor = ChildShown->Preview.Get();
			if (!ChildActor) continue;
			const FTransform TargetSceneUe = UnityToSceneUe(OutPos, OutRot, FVector::OneVector, false);
			const FTransform RelUe = TargetSceneUe.GetRelativeTransform(ChildObjWorld);
			const FQuat RelQ = RelUe.GetRotation().GetNormalized();
			const float QArr[4] = { float(-RelQ.X), float(RelQ.Z), float(RelQ.Y), float(RelQ.W) };
			float EArr[3] = { 0.f, 0.f, 0.f };
			ok_unity_quat_to_euler(QArr, EArr);

			TArray<FOKSceneIkTarget> NextIk = ChildShown->AppliedIk.Num() ? ChildShown->AppliedIk : ChildObj->Character.Ik;
			FOKSceneIkTarget* Entry = NextIk.FindByPredicate([&](const FOKSceneIkTarget& T) { return T.Effector == Con.ChildIkEffector; });
			if (!Entry)
			{
				Entry = &NextIk.AddDefaulted_GetRef();
				Entry->Effector = Con.ChildIkEffector;
				Entry->Weight = 1.f;
			}
			if (Con.bPosition) Entry->Position = RelUe.GetLocation();
			if (Con.bRotation)
			{
				Entry->bUseRotation = (Con.ChildIkEffector >= 5 && Con.ChildIkEffector <= 8);
				Entry->Euler = FVector(EArr[0], EArr[1], EArr[2]);
			}
			TArray<int32> Effectors;
			TArray<FVector> Positions;
			TArray<FQuat> Rotations;
			TArray<uint8> UseRotations;
			TArray<float> Weights;
			for (const FOKSceneIkTarget& T : NextIk)
			{
				Effectors.Add(T.Effector);
				Weights.Add(T.Weight);
				Positions.Add(AKKPreviewActor::ActorLocalToUnity(T.Position));
				const FQuat U = FOKStudioImport::UnityToUe(FVector::ZeroVector, T.Euler, FVector::OneVector).GetRotation();
				Rotations.Add(FQuat(-U.X, U.Z, U.Y, U.W));
				UseRotations.Add(T.bUseRotation ? 1 : 0);
			}
			FString IkErr;
			if (ChildActor->SetStudioIk(Effectors, Positions, IkErr, Rotations, UseRotations))
			{
				if (Weights.ContainsByPredicate([](float W) { return W < 1.f; })) ChildActor->Session.SetStudioIkWeights(Weights);
				ChildShown->AppliedIk = MoveTemp(NextIk);
				DirtyConstraintChars.Add(Con.ChildId, ChildActor);
			}
		}
		else if (ChildObj->Kind == EOKSceneObjectKind::Character && !Con.ChildBone.IsEmpty())
		{
			// Object root fallback if ChildBone is character root; otherwise local FK rotation if constrained.
			if (Con.ChildBone == TEXT("cf_j_root") || Con.ChildBone == TEXT("cm_j_root") || Con.ChildBone == TEXT("BodyTop"))
			{
				const FTransform NewSceneWorld = UnityToSceneUe(OutPos, OutRot, OutScale, false);
				ConstrainedSceneWorld.Add(Con.ChildId, NewSceneWorld);
				ChildShown->PlacedGeneration = 0;
				const FTransform FinalWorld = Compose(NewSceneWorld, GetActorTransform());
				if (AKKPreviewActor* Preview = ChildShown->Preview.Get()) Preview->SetActorTransform(Compose(ChildShown->RenderCorrection, FinalWorld));
			}
			else if (Con.bRotation)
			{
				AKKPreviewActor* ChildActor = ChildShown->Preview.Get();
				FTransform BoneRel;
				FVector CurLocalEuler = FVector::ZeroVector;
				if (ChildActor && Document->BoneFrame && Document->BoneFrame(Con.ChildId, Con.ChildBone, BoneRel)
					&& ChildActor->Session.BoneEuler(Con.ChildBone, CurLocalEuler))
				{
					const FTransform BoneSceneWorld = Compose(BoneRel, ChildObjWorld);
					const FTransform CurLocalUe = FOKStudioImport::UnityToUe(FVector::ZeroVector, CurLocalEuler, FVector::OneVector);
					const FTransform ParentBoneSceneWorld = Compose(CurLocalUe.Inverse(), BoneSceneWorld);
					const FTransform TargetSceneUe = UnityToSceneUe(OutPos, OutRot, FVector::OneVector, false);
					const FQuat NewLocalQ = TargetSceneUe.GetRelativeTransform(ParentBoneSceneWorld).GetRotation().GetNormalized();
					const float QArr[4] = { float(-NewLocalQ.X), float(NewLocalQ.Z), float(NewLocalQ.Y), float(NewLocalQ.W) };
					float EArr[3] = { 0.f, 0.f, 0.f };
					ok_unity_quat_to_euler(QArr, EArr);
					TArray<FOKSceneFkBone> NextFk = ChildShown->AppliedFk.Num() ? ChildShown->AppliedFk : ChildObj->Character.Fk;
					if (FOKSceneFkBone* ExistingFk = NextFk.FindByPredicate([&](const FOKSceneFkBone& B) { return B.Bone == Con.ChildBone; }))
						ExistingFk->Euler = FVector(EArr[0], EArr[1], EArr[2]);
					else
						NextFk.Add({ Con.ChildBone, FVector(EArr[0], EArr[1], EArr[2]) });
					TArray<FString> FkBones;
					TArray<FVector> FkEulers;
					for (const FOKSceneFkBone& B : NextFk) { FkBones.Add(B.Bone); FkEulers.Add(B.Euler); }
					if (ChildActor->SetUserFk(FkBones, FkEulers))
					{
						ChildShown->AppliedFk = MoveTemp(NextFk);
						DirtyConstraintChars.Add(Con.ChildId, ChildActor);
					}
				}
			}
		}
		else
		{
			const FTransform NewSceneWorld = UnityToSceneUe(OutPos, OutRot, OutScale, bChildCamLight);
			ConstrainedSceneWorld.Add(Con.ChildId, NewSceneWorld);
			ChildShown->PlacedGeneration = 0;
			const FTransform FinalWorld = Compose(NewSceneWorld, GetActorTransform());
			if (AKKPreviewActor* Preview = ChildShown->Preview.Get()) Preview->SetActorTransform(Compose(ChildShown->RenderCorrection, FinalWorld));
			if (USceneComponent* Component = ChildShown->Component.Get()) Component->SetWorldTransform(Compose(ChildShown->ComponentOffset, FinalWorld));
		}
	}

	for (const TPair<int32, AKKPreviewActor*>& Pair : DirtyConstraintChars)
	{
		if (Pair.Value) Pair.Value->ApplyPoseFrame(0.f, false);
	}
}

void AOKSceneActor::PlaceBackground(const FTransform& View, float Fov, float Aspect)
{
	// A picture path is relative to the OK base library (the game's own pictures there) or a file of the scene.
	auto Resolve = [](const FString& Path) { return Path.IsEmpty() || !FPaths::IsRelative(Path) ? Path : LibraryDirectory() / Path; };
	// One unlit plane per picture (the pass-through materials of 3D widgets): the background opaque, the frame blended.
	auto Show = [this](FScenePicture& P, const FString& File, const TCHAR* Name, const TCHAR* Material)
	{
		if (File == P.Shown) return;
		P.Shown = File;
		if (File.StartsWith(TEXT("color:")))
		{
			// A solid colour (sRGB hex): a tiny texture of it.
			const FColor Color = FColor::FromHex(File.Mid(6));
			UTexture2D* Solid = UTexture2D::CreateTransient(4, 4, PF_B8G8R8A8);
			FColor* Texels = static_cast<FColor*>(Solid->GetPlatformData()->Mips[0].BulkData.Lock(LOCK_READ_WRITE));
			for (int32 K = 0; K < 16; ++K) Texels[K] = Color;
			Solid->GetPlatformData()->Mips[0].BulkData.Unlock();
			Solid->SRGB = true;
			Solid->UpdateResource();
			P.Texture.Reset(Solid);
		}
		else P.Texture.Reset(File.IsEmpty() || !FPaths::FileExists(File) ? nullptr : FImageUtils::ImportFileAsTexture2D(File));
		if (!File.IsEmpty() && !P.Texture.IsValid()) UE_LOG(LogTemp, Warning, TEXT("OK studio: picture %s not readable"), *File);
		if (P.Texture.IsValid() && !P.Plane.IsValid())
		{
			P.Plane.Reset(NewObject<UStaticMeshComponent>(this, Name));
			P.Plane->SetStaticMesh(LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Plane.Plane")));
			P.Plane->SetCollisionEnabled(ECollisionEnabled::NoCollision);
			P.Plane->SetCastShadow(false);
			P.Plane->bReceivesDecals = false;
			P.Plane->SetupAttachment(GetRootComponent());
			P.Plane->SetUsingAbsoluteLocation(true);
			P.Plane->SetUsingAbsoluteRotation(true);
			P.Plane->SetUsingAbsoluteScale(true);
			P.Plane->RegisterComponent();
		}
		if (!P.Plane.IsValid()) return;
		UMaterialInterface* Base = LoadObject<UMaterialInterface>(nullptr, Material);
		UMaterialInstanceDynamic* Mid = Base && P.Texture.IsValid() ? UMaterialInstanceDynamic::Create(Base, this) : nullptr;
		if (Mid) Mid->SetTextureParameterValue(TEXT("SlateUI"), P.Texture.Get());
		P.Plane->SetMaterial(0, Mid);
		P.Plane->SetVisibility(P.Texture.IsValid());
	};
	FString BackgroundSource = Resolve(Document ? Document->Post.Background : FString());
	if (BackgroundSource.IsEmpty() && Document && Document->Post.BackgroundColor.A >= 0.f)
		BackgroundSource = TEXT("color:") + Document->Post.BackgroundColor.ToFColor(false).ToHex();
	Show(Background, BackgroundSource, TEXT("Background"), TEXT("/Engine/EngineMaterials/Widget3DPassThrough_Opaque.Widget3DPassThrough_Opaque"));
	Show(Frame, Resolve(Document ? Document->Post.Frame : FString()), TEXT("Frame"), TEXT("/Engine/EngineMaterials/Widget3DPassThrough_Translucent.Widget3DPassThrough_Translucent"));
	// Square to the view and exactly as large as the frame at its distance: the background far behind the scene, the
	// frame just past the near plane, drawn over everything.
	const FVector Forward = View.GetRotation().GetForwardVector(), Up = View.GetRotation().GetUpVector();
	const FRotator Facing = FRotationMatrix::MakeFromZX(-Forward, Up).Rotator();
	const double Span = 2.0 * FMath::Tan(FMath::DegreesToRadians(FMath::Clamp(Fov, 1.f, 170.f)) * 0.5);
	for (TPair<FScenePicture*, double> P : { TPair<FScenePicture*, double>(&Background, 100000.0), TPair<FScenePicture*, double>(&Frame, 12.0) })
	{
		if (!P.Key->Plane.IsValid() || !P.Key->Texture.IsValid()) continue;
		const double Width = Span * P.Value;
		P.Key->Plane->SetWorldLocationAndRotation(View.GetLocation() + Forward * P.Value, Facing);
		// The plane is 100 cm square in its XY (X up, Y right here); its texture runs right to left along Y, so Y is
		// mirrored to show the picture as Studio does (BackgroundCtrl: the picture's left on the screen's left).
		P.Key->Plane->SetWorldScale3D(FVector(Width / FMath::Max(Aspect, 0.1f) / 100.0, -Width / 100.0, 1.0));
	}
	if (Frame.Plane.IsValid()) Frame.Plane->SetTranslucentSortPriority(1000);
	// Sky dome items (Skybox/Cubemap on a mesh) draw before everything else translucent, without depth: Unity draws them
	// front to back by their bounds' centre, so of overlapping domes the farthest shows. Order ours the same way. The
	// domes are found again only after the shown objects change (every component of thousands of items each frame cost
	// ~2.5 ms).
	if (bSkyDomesDirty)
	{
		bSkyDomesDirty = false;
		SkyDomeParts.Reset();
		TMap<TWeakObjectPtr<UPrimitiveComponent>, TPair<int32, int32>> Ranks;
		for (const FRankedPart& Ranked : BlendedParts) if (Ranked.Part.IsValid()) Ranks.Add(Ranked.Part, {Ranked.Rank, Ranked.BasePriority});
		BlendedParts.Reset();
		if (bDepthTextureMarked)
			for (const TWeakObjectPtr<UPrimitiveComponent>& Part : DepthTexturePresentParts)
				if (UPrimitiveComponent* P = Part.Get()) P->SetRenderCustomDepth(false);
		DepthTexturePresentParts.Reset();
		bDepthTextureMarked = false;
		bDepthTextureReaders = false;
		for (const auto& MapPreview : ShownMapPreviews)
			if (AKKPreviewActor* Preview = MapPreview.Get()) DepthTexturePresentParts.Append(Preview->DepthTexturePresentParts);
		for (const TPair<int32, FShown>& It : Shown)
			if (AKKPreviewActor* Preview = It.Value.Preview.Get())
			{
				TInlineComponentArray<UPrimitiveComponent*> Primitives(Preview);
				for (UPrimitiveComponent* P : Primitives) if (P->ComponentHasTag(TEXT("OKSkyDome"))) SkyDomeParts.Add(P);
				DepthTexturePresentParts.Append(Preview->DepthTexturePresentParts);
				bDepthTextureReaders |= Preview->bReadsUnityDepthTexture;
				Preview->bBlendedPartsRankedByHost = true;
				for (const AKKPreviewActor::FBlendedPart& Blended : Preview->BlendedParts)
					if (Blended.Component.IsValid())
					{
						const TPair<int32, int32>* Rank = Ranks.Find(Blended.Component);
						BlendedParts.Add({Blended.Component, Blended.Queue, Blended.bZWrite, Blended.Renderer, Blended.Submesh, Rank ? Rank->Key : -1,
							Rank ? Rank->Value : Blended.Component->TranslucencySortPriority});
					}
			}
		// UE orders blended parts by sort priority, then distance; Unity by queue, then distance. The parts keep their own
		// priority (stacked copies of one surface) within their queue, and each queue above or below 3000 moves them a
		// hundred priorities (queues in order) after or before the characters and the rest, which draw at about 3000.
		TArray<int32> Queues;
		for (const FRankedPart& Ranked : BlendedParts) Queues.AddUnique(Ranked.Queue);
		Queues.AddUnique(3000);
		Queues.Sort();
		const int32 Zero = Queues.IndexOfByKey(3000);
		for (const FRankedPart& Ranked : BlendedParts)
			if (UPrimitiveComponent* P = Ranked.Part.Get())
			{
				const int32 Priority = FMath::Clamp(Ranked.BasePriority + (Queues.IndexOfByKey(Ranked.Queue) - Zero) * 100, -20000, 20000);
				if (!P->ComponentHasTag(TEXT("OKSkyDome")) && P->TranslucencySortPriority != Priority) P->SetTranslucentSortPriority(Priority);
			}
	}
	for (const TWeakObjectPtr<UPrimitiveComponent>& Part : SkyDomeParts)
		if (UPrimitiveComponent* P = Part.Get())
			P->SetTranslucentSortPriority(-30000 + FMath::Clamp(int32(FVector::Dist(View.GetLocation(), P->Bounds.Origin) / 100.0), 0, 20000));
	RankBlendedParts(View.GetLocation());
	MarkDepthTexture();
	PlaceSky(View);
}

void AOKSceneActor::MarkDepthTexture()
{
	// Only while something reads Unity's depth texture (SunShafts, StylizedWater's depth): a custom depth pass more.
	const bool bWant = Document && (Document->Post.bSunShafts || bDepthTextureReaders) && DepthTexturePresentParts.Num();
	if (bWant == bDepthTextureMarked) return;
	bDepthTextureMarked = bWant;
	if (bWant) EnableCustomDepthStencil();
	for (const TWeakObjectPtr<UPrimitiveComponent>& Part : DepthTexturePresentParts)
		if (UPrimitiveComponent* P = Part.Get())
		{
			P->SetRenderCustomDepth(bWant);
			// Stencil 0: the blended parts' test (a rank 1-255 below their own) never takes these for a blended part drawn
			// before them; where these are nearer, the scene depth hides the blended part anyway.
			if (bWant) P->SetCustomDepthStencilValue(0);
		}
}

void AOKSceneActor::EnableCustomDepthStencil()
{
	if (bCustomDepthStencil) return;
	// The stencil half of custom depth (r.CustomDepth 3) is off by default.
	bCustomDepthStencil = true;
	if (IConsoleVariable* V = IConsoleManager::Get().FindConsoleVariable(TEXT("r.CustomDepth")))
		if (V->GetInt() != 3) V->Set(3, ECVF_SetByCode);
}

void AOKSceneActor::RankBlendedParts(const FVector& Eye)
{
	// Unity draws the blended queues after the opaque ones: by queue, and within a queue back to front by the distance
	// to the bounds' centre (up to queue 2500 front to back). A depth-writing blended part (ZWrite On) then hides what is
	// behind it from every part drawn after it, such as a night-sky shell around the view (drawn last, its centre being
	// near) behind a moon billboard drawn before it. UE's blended parts write no depth: each part gets its rank in that
	// order (1..255, spread in order when there are more), and the depth-writing ones draw their rank into custom depth
	// and stencil, which the parts' materials test (OKAddUnityTranslucentDepthTest).
	// A renderer's submeshes (parts of one source renderer) sort as one object, at the renderer's bounds' centre, and
	// draw in submesh order (a night-sky shell, then the moon billboard of the same mesh, over it).
	// OK_UNITY_DEPTH_TEST=0 (diagnostic): no ranks, so the materials test nothing.
	static const bool bOff = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_UNITY_DEPTH_TEST")) == TEXT("0");
	if (bOff) return;
	TMap<TPair<const AActor*, int32>, FBox> Renderers;
	for (const FRankedPart& Ranked : BlendedParts)
		if (const UPrimitiveComponent* P = Ranked.Part.Get())
			if (Ranked.Renderer >= 0 && P->IsVisible())
				Renderers.FindOrAdd({P->GetOwner(), Ranked.Renderer}, FBox(ForceInit)) += P->Bounds.GetBox();
	struct FKey { int32 Index; int32 Queue; double Order; int32 Submesh; };
	TArray<FKey, TInlineAllocator<256>> Keys;
	for (int32 I = 0; I < BlendedParts.Num(); ++I)
		if (UPrimitiveComponent* P = BlendedParts[I].Part.Get())
			if (P->IsVisible())
			{
				const FRankedPart& Ranked = BlendedParts[I];
				const FBox* Renderer = Ranked.Renderer >= 0 ? Renderers.Find({P->GetOwner(), Ranked.Renderer}) : nullptr;
				const FVector Centre = Renderer ? Renderer->GetCenter() : P->Bounds.Origin;
				const double Distance = FVector::Dist(Eye, Centre);
				Keys.Add({I, Ranked.Queue, Ranked.Queue <= 2500 ? Distance : -Distance, Ranked.Submesh});
				// UE sorts blended parts back to front by each one's own bounds' centre: shift the submeshes of one
				// renderer to the renderer's distance, later submeshes a centimetre nearer, so they draw as Unity's do.
				if (Renderer)
				{
					const float Offset = float(Distance - FVector::Dist(Eye, P->Bounds.Origin)) - float(Ranked.Submesh);
					if (FMath::Abs(P->TranslucencySortDistanceOffset - Offset) > FMath::Max(0.5f, float(Distance) * 1e-4f))
						P->SetTranslucencySortDistanceOffset(Offset);
				}
			}
	if (!Keys.Num()) return;
	Keys.Sort([](const FKey& A, const FKey& B)
	{
		return A.Queue != B.Queue ? A.Queue < B.Queue : A.Order != B.Order ? A.Order < B.Order : A.Submesh < B.Submesh;
	});
	EnableCustomDepthStencil();
	const bool bEyeMoved = !RankEye.Equals(Eye, 0.25);
	if (bEyeMoved) RankEye = Eye;
	for (int32 K = 0; K < Keys.Num(); ++K)
	{
		FRankedPart& Ranked = BlendedParts[Keys[K].Index];
		const int32 Rank = Keys.Num() <= 255 ? K + 1 : 1 + int32(int64(K) * 254 / (Keys.Num() - 1));
		UPrimitiveComponent* P = Ranked.Part.Get();
		// The view the ranks are for: the materials test only there (not in mirror or screen captures).
		if (bEyeMoved || Ranked.Rank != Rank) P->SetCustomPrimitiveDataVector3(OKUnityDrawRankIndex + 1, Eye);
		if (Ranked.Rank == Rank) continue;
		Ranked.Rank = Rank;
		P->SetCustomPrimitiveDataFloat(OKUnityDrawRankIndex, float(Rank));
		if (Ranked.bZWrite)
		{
			P->SetRenderCustomDepth(true);
			P->SetCustomDepthStencilValue(Rank);
		}
	}
}

void AOKSceneActor::PlaceSky(const FTransform& View)
{
	// Studio's sky (SystemButtonCtrl.SkyInfo): with it on the camera clears to the skybox, behind the map and the
	// background picture. A sphere around the view, far past the background plane; its material draws by direction.
	// A map with its own sky (MapSkyInfo) always shows it, for the scene's time of day; the scene's sky setting only
	// counts on the other maps (Map.Reserve, SkyInfo.Apply).
	int32 MapPattern = -1;
	const int32 Want = !Document ? -1
		: OKStudioMapSky(Document->Map, Document->Post.SunType, MapPattern) ? MapPattern
		: Document->Post.bSky ? Document->Post.SkyPattern : -1;
	if (Want != SkyShown)
	{
		SkyShown = Want;
		UMaterialInterface* Material = nullptr;
		if (Want >= 0)
		{
			FString Error;
			Material = OKStudioSkyMaterial(Want, Error);
			if (!Material) UE_LOG(LogTemp, Warning, TEXT("OK studio: sky %d not shown: %s"), Want, *Error);
		}
		if (Material && !SkyDome.IsValid())
		{
			SkyDome.Reset(NewObject<UStaticMeshComponent>(this, TEXT("SkyDome")));
			SkyDome->SetStaticMesh(LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Sphere.Sphere")));
			SkyDome->SetCollisionEnabled(ECollisionEnabled::NoCollision);
			SkyDome->SetCastShadow(false);
			SkyDome->bReceivesDecals = false;
			SkyDome->SetupAttachment(GetRootComponent());
			SkyDome->SetUsingAbsoluteLocation(true);
			SkyDome->SetUsingAbsoluteRotation(true);
			SkyDome->SetUsingAbsoluteScale(true);
			// The basic sphere is 100 cm across: a 10 km radius.
			SkyDome->SetWorldScale3D(FVector(20000.0));
			SkyDome->SetBoundsScale(1.f);
			SkyDome->RegisterComponent();
		}
		if (SkyDome.IsValid())
		{
			SkyDome->SetMaterial(0, Material);
			SkyDome->SetVisibility(Material != nullptr);
		}
	}
	if (SkyDome.IsValid() && SkyShown >= 0) SkyDome->SetWorldLocation(View.GetLocation());
}

void AOKSceneActor::EndPlay(const EEndPlayReason::Type Reason)
{
	// Whatever the load throttle turned off goes back on: a scene that goes away mid-build must not leave the viewport
	// not drawing, or the frame rate capped, for whatever comes next.
	SetLoadThrottle(false);
	// Leaving while a scene opens: the card being opened on its thread must not outlive the world it was opened for.
	for (const auto& Pair : Prepared) if (Pair.Value->Opening.IsValid()) Pair.Value->Opening.Wait();
	Prepared.Reset();
	// The item opens as well, and only then the threads they run on: a pool must not be destroyed under work
	// still writing into the session it holds. (Nothing waited for these before the pool, so an item open could
	// outlive the world it was opened for.)
	for (const auto& Pair : PreparedItems) if (Pair.Value->Opening.IsValid()) Pair.Value->Opening.Wait();
	PreparedItems.Reset();
	if (ItemOpenPool)
	{
		ItemOpenPool->Destroy();
		delete ItemOpenPool;
		ItemOpenPool = nullptr;
	}
	StopMapPrepare();
	for (const TSharedPtr<FPreparedMap>& M : DroppedMaps) if (M->Opening.IsValid()) M->Opening.Wait();
	DroppedMaps.Reset();
	Super::EndPlay(Reason);
}

void AOKSceneActor::BeginPlay()
{
	Super::BeginPlay();
	// The shader states (cull, outline, depth write by shader name) are read again in the background when the base
	// library's copy is missing, older, or read from other game files than the configured game has.
	FString GameRoot;
	GConfig->GetString(TEXT("/Script/KKSideloader.KKGameRoot"), TEXT("Root"), GameRoot, GGameIni);
	if (!GameRoot.IsEmpty()) ok_studio_shader_states_ensure(TCHAR_TO_UTF8(*FPaths::ConvertRelativePathToFull(GameRoot)), TCHAR_TO_UTF8(*LibraryDirectory()));
	if (!SceneJson.IsEmpty() || GetWorld()->IsPlayInEditor()) UE_LOG(LogTemp, Display, TEXT("OK studio: scene actor %s begins play (scene %d chars, document %d)"), *GetName(), SceneJson.Len(), Document ? 1 : 0);
	ShowSequenceTime();
}

void AOKSceneActor::OnConstruction(const FTransform& Transform)
{
	Super::OnConstruction(Transform);
	ShowSequenceTime();
}

void AOKSceneActor::ShowSequenceTime()
{
	if (SceneJson.IsEmpty() || !GetWorld() || HasAnyFlags(RF_ClassDefaultObject | RF_ArchetypeObject)) return;
	if (!Document)
	{
		UE_LOG(LogTemp, Display, TEXT("OK studio: sequence scene %s in %s (%d chars of scene)"), *GetName(), *GetWorld()->GetName(), SceneJson.Len());
		UOKSceneDocument* Doc = NewObject<UOKSceneDocument>(this, NAME_None, RF_Transient);
		FString Error;
		if (!Doc->FromJson(SceneJson, Error)) { UE_LOG(LogTemp, Warning, TEXT("OK studio: sequence scene not readable: %s"), *Error); return; }
		Document = Doc;
		ShownSequenceTime = -1.f;
	}
	if (ShownSequenceTime == SequenceTime) return;
	ShownSequenceTime = SequenceTime;
	Document->ItemAnimationSeconds = SequenceTime;
	Document->EvaluateTimeline(SequenceTime);
	Sync();
	// Characters built this frame keep their first pose until the next one (posed once per frame, like the game).
	if (LastBuildFrame == GFrameCounter) { ShownSequenceTime = -1.f; return; }
	for (const FOKSceneObject& O : Document->Objects) if (O.Kind == EOKSceneObjectKind::Character) SetAnimationTime(O.Id, SequenceTime);
}

void AOKSceneActor::ReleaseScene()
{
	TArray<int32> PreparedIds;
	Prepared.GetKeys(PreparedIds);
	for (int32 Id : PreparedIds) DropPrepared(Id);
	TArray<int32> PreparedItemIds;
	PreparedItems.GetKeys(PreparedItemIds);
	for (int32 Id : PreparedItemIds) DropPreparedItem(Id);
	StopMapPrepare();
	bMapPending = false;
	bProgressiveBuild = false;
	bSkyDomesDirty = true;
	for (auto& Pair : Shown) Release(Pair.Value);
	Shown.Reset();
	ActiveVmdSources.Reset();
	for (const TWeakObjectPtr<AKKPreviewActor>& P : ShownMapPreviews) if (P.IsValid()) P->Destroy();
	ShownMapPreviews.Reset();
	ShownMap = -1;
	ShownMapTime = -2;
	ShownMapComponents = 0;
	if (MapSun) { MapSun->DestroyComponent(); MapSun = nullptr; }
	if (MapSunFill) { MapSunFill->DestroyComponent(); MapSunFill = nullptr; }
	for (USceneCaptureComponentCube* Capture : RealtimeProbes) if (Capture) Capture->DestroyComponent();
	RealtimeProbes.Reset();
	RealtimeProbeNodes.Reset();
	RealtimeProbeFrames = 0;
	for (FScenePicture* Picture : { &Background, &Frame })
	{
		if (Picture->Plane) Picture->Plane->DestroyComponent();
		Picture->Plane.Reset();
		Picture->Texture.Reset();
		Picture->Shown.Reset();
	}
	if (SkyDome) SkyDome->DestroyComponent();
	SkyDome.Reset();
	SkyShown = -1;
	ItemsLit.Reset();
	AmbientLit.Reset();
	AmbientSky = -1;
	AmbientMap = -1;
	Errors.Reset();
	MapError.Reset();
	bBuildsPending = false;
	ReleasedSinceCollect = 0;
}

void AOKSceneActor::Destroyed()
{
	ReleaseScene();
	Super::Destroyed();
}
