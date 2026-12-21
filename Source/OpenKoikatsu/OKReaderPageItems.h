#pragma once

#include "CoreMinimal.h"
#include "Components/Button.h"
#include "Components/CheckBox.h"
#include "Components/ComboBoxString.h"
#include "Components/EditableTextBox.h"
#include "Components/SpinBox.h"
#include "OKReaderPageItems.generated.h"

class UOKCharacterController;
class UVerticalBox;
class UWidget;

// pages.json items of kind bool／choice／color／text／button (Docs/OK_MOD_S4_READER_PREREQ.md). Each is a UMG control
// in the controller's see-through UMG layer, bound to a registry key (OKCharacterMCPRegistry, the same keys reader_call
// get／set and `ok.ReaderScreen set key=` use) or, for a button, to a reader action. The reader screen mirrors it like
// every other source, and ui_widgets／ui_set reach it as a UMG control: nothing new to expose to the MCP.
//
// Keys: any registry key of the item's kind (a card property, later `mod.<id>.*`), plus the reader's own `reader.lang`.
// A key the registry does not have yet (the card's properties are read when a page asks for them) leaves its control
// disabled until it does; an unknown key is never an error at build time for that reason.
namespace OKReaderPageItems
{
	// The kinds built here.
	bool IsItemKind(const FString& Kind);
	// One item's row (caption + control) in this page's box (made in the controller's ShapeBox on the first item,
	// collapsed until the page shows). Null and Error: why it was not built (the page says it in red).
	UWidget* Build(UOKCharacterController* G,UVerticalBox*& Box,const TSharedPtr<FJsonObject>& Spec,FString& Error);
	// Only this page's box shown (null: none). Called on every page switch before the page's own enter.
	void ShowOnly(UVerticalBox* Box);
	// Every shown item's control takes the value its key has now (a few times a second).
	void Refresh(UOKCharacterController* G,float DeltaSeconds);
	// Captions from label_id follow the reader's language.
	void Relabel();
	// Switch the reader's language and write every built-once word again (the settings dropdown and
	// ok.ReaderLang both call this). False: not one of OKReaderLanguages.
	bool ApplyLanguage(class UOKCharacterController* G,const FString& Lang);
	// The KK / KKS interface's 中文 (false) or 原文 (true), and every built-once word written again when that moved the
	// words' language (the settings item reader.maker_words and ok.ReaderLang words both call this).
	bool ApplyOriginalWords(class UOKCharacterController* G,bool bOriginal);
	// The words' language moved (a language, 中文／原文, or a switch to or from a maker set): every built-once word of
	// every gallery, panel and the screen written again.
	void WordsChanged();
	// A reader action by name: what a button item, the pages' own_buttons and (later) mods run.
	bool IsKnownAction(const FString& Action);
	bool RunAction(UOKCharacterController* G,const FString& Action,FString& Error);
	// Every item made (for the audit and `ok.ReaderScreen pageitems`): kind, key or action, and the control's path.
	void List(FOutputDevice& Out);
	// Forget every item (the pages are about to be built again).
	void Reset();
}

UCLASS()
class OPENKOIKATSU_API UOKPageItemToggle : public UCheckBox
{
	GENERATED_BODY()
public:
	TWeakObjectPtr<UOKCharacterController> Owner;
	FString Key;
	UFUNCTION() void Changed(bool bNewChecked);
};

UCLASS()
class OPENKOIKATSU_API UOKPageItemChoice : public UComboBoxString
{
	GENERATED_BODY()
public:
	TWeakObjectPtr<UOKCharacterController> Owner;
	FString Key;
	// Option label -> the value written (a registry choice's {value, label}).
	TMap<FString,FString> Values;
	bool bQuiet=false;
	UFUNCTION() void Selected(FString Option,ESelectInfo::Type SelectionType);
};

// A text item, or a colour item (#RRGGBB／#RRGGBBAA written to the key's .r/.g/.b/.a or .0-.3 components).
UCLASS()
class OPENKOIKATSU_API UOKPageItemText : public UEditableTextBox
{
	GENERATED_BODY()
public:
	TWeakObjectPtr<UOKCharacterController> Owner;
	FString Key;
	bool bColor=false;
	bool bQuiet=false;
	UFUNCTION() void Committed(const FText& Typed,ETextCommit::Type CommitType);
	// A plain text field writes as it is typed, the way the sliders write as they move. Otherwise what is typed
	// lives only in the Slate box until it loses the focus, and a save that does not move the focus writes the
	// value from before the typing (2026-12-18: neither GetText() nor clearing the focus reaches that buffer).
	// Colour boxes keep waiting for Enter: half a hex code is not a colour.
	UFUNCTION() void Typed(const FText& Now);
};

// A number item the page builds itself (kind "spin"), for a registry key that no existing control shows: the range,
// step and decimals come from the row's own metadata. "number" stays what it was -- the mirror of the control that
// already carries that key -- so adding this kind changes no page that exists.
UCLASS()
class OPENKOIKATSU_API UOKPageItemSpin : public USpinBox
{
	GENERATED_BODY()
public:
	TWeakObjectPtr<UOKCharacterController> Owner;
	FString Key;
	double DisplayScale=1.;
	bool bQuiet=false;
	// A spin box reports a value change while it is being built, before Refresh has given it the row's value: that
	// report said "the person set this to 0" and overwrote the card (2026-12-18, voiceRate; Docs/ERROR_LOG.md).
	// Nothing it says counts until it has been shown the value it is supposed to hold.
	bool bReady=false;
	UFUNCTION() void Committed(float NewValue,ETextCommit::Type CommitType);
	UFUNCTION() void Moved(float NewValue);
};

UCLASS()
class OPENKOIKATSU_API UOKPageItemButton : public UButton
{
	GENERATED_BODY()
public:
	TWeakObjectPtr<UOKCharacterController> Owner;
	FString Action;
	UFUNCTION() void Clicked();
};
