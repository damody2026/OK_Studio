#pragma once

#include "CoreMinimal.h"
#include "KKCardTypes.generated.h"

// The card's personality 病嬌 (ok-rules traits.rs).
constexpr int32 KKPersonalityYandere = 24;

UENUM(BlueprintType)
enum class EKKCardKind : uint8
{
	Unknown UMETA(DisplayName = "Unknown"),
	KK UMETA(DisplayName = "KK"),
	KKSP UMETA(DisplayName = "KKSP"),
	KKS UMETA(DisplayName = "KKS"),
	Coordinate UMETA(DisplayName = "Coordinate"),
	Scene UMETA(DisplayName = "Scene")
};

// Which maker parameters an edit touched (FKKCharacterFile::EditedParameters). A bit set means "the person asked
// for this value"; everything else is written back from the card's own block.
enum class EKKParameterEdit : int32
{
	None = 0,
	Personality = 1 << 0,
	BloodType = 1 << 1,
	BirthMonth = 1 << 2,
	BirthDay = 1 << 3,
	Club = 1 << 4,
	VoiceRate = 1 << 5,
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKCardHeader
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 ProductNo = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString Marker;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString Version;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	EKKCardKind Kind = EKKCardKind::Unknown;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 PngEndOffset = 0;

	TArray<uint8> PreviewPng;
	TArray<uint8> FacePng;
	TArray<uint8> RawBlockTable;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKBlockInfo
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString Name;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Pos = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Size = 0;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKFace
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	TArray<float> ShapeValueFace;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 HeadId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 SkinId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 DetailId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 EyebrowId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 NoseId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 HlUpId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 HlDownId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 EyelineUpId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 EyelineDownId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 WhiteId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 MoleId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 LipLineId = 0;

	// ChaFileFace.foregroundEyes / foregroundEyebrow: 0 follows the game setting (Config.EtcData), 1 off, 2 on. On draws
	// the eyes / eyebrows through the front hair (ChaControl.SetForegroundEyesAndEyebrow).
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 ForegroundEyes = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 ForegroundEyebrow = 0;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKBody
{
	GENERATED_BODY()

 UPROPERTY(BlueprintReadOnly, Category="KKCard") float BustSoftness=0.5f;
 UPROPERTY(BlueprintReadOnly, Category="KKCard") float BustWeight=0.5f;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	TArray<float> ShapeValueBody;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 SkinId = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 DetailId = 0;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKHairPart
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Id = 0;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKHair
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKHairPart Front;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKHairPart Back;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKHairPart Side;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKHairPart Extension;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKClothesPart
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Id = 0;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKAccessoryPart
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Type = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Id = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	bool bUsed = false;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKCoordinateSlot
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	TArray<FKKClothesPart> Clothes;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	TArray<FKKAccessoryPart> Accessories;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKResolveInfo
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString ModID;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Slot = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 LocalSlot = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString Property;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 CategoryNo = 0;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString Author;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString Name;
};

// A pinned immutable preview revision. Parameter edits stay in the card;
// resource materialization is deferred until a consumer needs a portable PNG.
// Implementations must support copies of a card and concurrent save workers.
class KKCARD_API IKKDeferredCardPreview
{
public:
    virtual ~IKKDeferredCardPreview() = default;
    virtual bool BuildPreviewPng(TArray<uint8>& OutPreview, FString& OutError) const = 0;
};

USTRUCT(BlueprintType)
struct KKCARD_API FKKCharacterFile
{
	GENERATED_BODY()

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKCardHeader Header;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	TArray<FKKBlockInfo> Blocks;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKFace Face;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKBody Body;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FKKHair Hair;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	TArray<FKKCoordinateSlot> Outfits;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString LastName;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString FirstName;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	FString Nickname;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Sex = 1;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Personality = 0;
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	float VoiceRate = 0.5f;

	// The rest of the maker's character parameters (ChaFileParameter: bloodType, birthMonth, birthDay,
	// clubActivities). The game stores them as bytes; -1 here means the card's Parameter block did not carry the
	// field, and the writer then leaves it out instead of inventing a value.
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 BloodType = 0;
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 BirthMonth = 1;
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 BirthDay = 1;
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 Club = 0;

	// Which of those parameters the person actually changed in this editing session (EKKParameterEdit bits).
	// The writer writes a field only when its bit is set, so a value that went wrong in memory can never land on
	// the card: an untouched field is written back exactly as the block carried it. 2026-12-18 is why this exists
	// -- opening one OK card left VoiceRate at 0 in the reader while the card carried 0.7032, and an untouched
	// save then wrote the 0 over it (Docs/ERROR_LOG.md).
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	int32 EditedParameters = 0;
	// The original maker stores these settings as integers or boolean maps. Only explicitly edited
	// paths are repacked, and any fields this reader does not know stay in the original block.
	TMap<FString,int32> MakerNumbers;
	TMap<FString,bool> MakerFlags;
	TSet<FString> EditedMakerFields;
	TArray<int32> MakerInterests;
	bool bMakerInterestsEdited = false;

	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	TArray<FKKResolveInfo> Resolves;

	// KK_SkinEffects card settings (KKEx "Marco.SkinEffects"): her hymen grows back after each time, it is already
	// stretched (no blood the first time), she bleeds easily (陰部脆弱).
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	bool bHymenRegen = false;
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	bool bStretchedHymen = false;
	UPROPERTY(BlueprintReadOnly, Category = "KKCard")
	bool bFragileVag = false;

	TMap<FString, TArray<uint8>> RawBlocks;
	TArray<uint8> OriginalBytes;
    TSharedPtr<const IKKDeferredCardPreview, ESPMode::ThreadSafe> DeferredPreview;
};
