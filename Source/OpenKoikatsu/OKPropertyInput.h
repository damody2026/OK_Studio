#pragma once
#include "CoreMinimal.h"
#include "Components/SpinBox.h"
#include "Components/EditableTextBox.h"
#include "OKComboBox.h"
#include "Components/Button.h"
#include "Components/CheckBox.h"
#include "Components/Slider.h"
#include "OKPropertyInput.generated.h"
class UOKCharacterController;
UCLASS()
class OPENKOIKATSU_API UOKPropertyInput : public USpinBox {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Key;
 int32 Generation=0;
 bool bBoolean=false;
 float DisplayScale=1.f;
 UFUNCTION() void Changed(float NewValue);
};
UCLASS()
class OPENKOIKATSU_API UOKPropertyParent : public UEditableTextBox {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Key;
 int32 Generation=0;
 UFUNCTION() void Committed(const FText& Value,ETextCommit::Type Type);
};
UCLASS()
class OPENKOIKATSU_API UOKPropertyReset : public UButton {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Key;
 /** 一整組顏色（`<prefix>.0..3`）的重設：四個通道一起退回卡片的值，空字串代表這顆只管 `Key`。 */
 FString ColourPrefix;
 TOptional<float> MakerDefault;
 UFUNCTION() void Reset();
};
/**
 * 一組顏色的一列：色塊與 `#RRGGBBAA`。原本一個顏色佔四列（紅綠藍透明度各一條數值），
 * 192 列的頭髮頁有一半以上是這種列，而人要調的是「顏色」不是「紅色的 0.88」（2026-12-18 走查）。
 * `Prefix` 是那一組的鍵前綴（例如 `hair.parts.0.baseColor`），四個通道的鍵是 `<prefix>.0..3`。
 */
UCLASS()
class OPENKOIKATSU_API UOKPropertyColorHex : public UEditableTextBox {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Prefix;
 int32 Generation=0;
 UFUNCTION() void Committed(const FText& Value,ETextCommit::Type Type);
};
UCLASS()
class OPENKOIKATSU_API UOKPropertyParentChoice : public UOKComboBoxString {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKPropertyParent> Input;
 TArray<FString> Keys;
 UFUNCTION() void Selected(FString Option,ESelectInfo::Type SelectionType);
};
/** A fixed list of string values (kind "choice", e.g. the per-component physics solver); Values[i] belongs to option i. */
UCLASS()
class OPENKOIKATSU_API UOKPropertyChoice : public UOKComboBoxString {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Key;
 int32 Generation=0;
 TArray<FString> Values;
 UFUNCTION() void Selected(FString Option,ESelectInfo::Type SelectionType);
};
/** 色塊本身是一顆按鈕：按下去那一列底下長出色盤（色相／彩度／明度三條）。 */
UCLASS()
class OPENKOIKATSU_API UOKPropertySwatch : public UButton {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Prefix;
 UFUNCTION() void Toggle();
};
/** 色盤的一條：0=色相 1=彩度 2=明度。拖的時候只改色塊與 #碼，停下來才寫進待套用的修改。 */
UCLASS()
class OPENKOIKATSU_API UOKPropertyColorSlider : public USlider {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Prefix;
 int32 Channel=0;
 UFUNCTION() void Changed(float NewValue);
};
UCLASS()
class OPENKOIKATSU_API UOKPropertyToggle : public UCheckBox {
 GENERATED_BODY()
public:
 UPROPERTY() TObjectPtr<UOKCharacterController> Owner;
 FString Key;
 int32 Generation=0;
 UFUNCTION() void Changed(bool bNewChecked);
};
