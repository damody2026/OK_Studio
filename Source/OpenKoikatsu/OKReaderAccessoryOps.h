#pragma once

#include "CoreMinimal.h"
#include "Dom/JsonObject.h"

class UOKCharacterController;

// The accessory move window's operations, the ones the maker has as buttons: plus/minus by a step, the three step
// sizes, reset one axis or the whole group, copy and paste a group, the parent bone's "initialise" and "flip left and
// right", and the colour's "initialise". They are reader actions (`acc.*`), so a pages.json button, a mod's button and
// `reader_call action` all reach the same code, and the step sizes are registry rows like every other control, so the
// MCP can read and set them (AGENTS.md: a new control must be readable AND settable through the MCP).
//
// The values themselves are the card's own properties (`accessory.parts.<slot>.addMove.2.<k>.<axis>`, where k is
// group*3 + kind and kind is 0 position, 1 rotation, 2 scale). Everything here goes through
// OKCharacterMCPRegistry::SetParameters, so a value an operation writes is validated, rounded and staged for 套用
// exactly like one typed into the property row by hand -- there is no second path into the card.
//
// Behaviour is the maker's, read off ChaCustom (not invented):
//   * steps: position 0.1／1／10, rotation 1／5／10, scale 0.01／0.1／1 (CustomAcsMoveWindow.movePosValue 等三張表)
//   * reset: position 0, rotation 0, scale 1 (btnAllReset)
//   * copy／paste: one correction group's three vectors (CustomBase.vecAcsClipBord), kept across slots
//   * parent flip: ChaAccessoryDefine.GetReverseParent's 18 pairs; a key with no partner is left alone
namespace OKReaderAccessoryOps
{
	// `acc.*`: one of this file's actions.
	bool IsAction(const FString& Action);
	// Run one. False: why not (no card, no such slot, the card has no such property).
	bool Run(UOKCharacterController* G, const FString& Action, FString& Error);
	// The three step-size choices (`acc_step.pos`／`rot`／`scl`), as registry rows.
	TArray<TSharedPtr<FJsonValue>> Rows(UOKCharacterController* G);
	bool IsStepKey(const FString& Key);
	bool SetStep(UOKCharacterController* G,const FString& Key, const TSharedPtr<FJsonValue>& Value, FString& Error);
	bool HasMakerAdditions(const UOKCharacterController* G);
	bool FineStepOn(UOKCharacterController* G,int32 Group,int32 Kind);
	FString FineStepKey(int32 Group,int32 Kind);
	bool KeepParent();
	bool KeepColor();
	FString ColorKey(const UOKCharacterController* G, int32 Slot, int32 Layer, int32 Channel);
	TOptional<double> MoveValue(const UOKCharacterController* G,int32 Slot,int32 Group,int32 Kind,int32 Axis,FString* PropertyKey=nullptr,double* SavedValue=nullptr);
	bool SetMoveValue(UOKCharacterController* G,int32 Group,int32 Kind,int32 Axis,const FString& Text,FString& Error);
	// The step a kind is set to now (kind: 0 position, 1 rotation, 2 scale).
	double Step(int32 Kind);
	// The slot operations of the original's 互換／複製 window (`CvsAccessoryChange`) and of the copy between outfits
	// (`CvsAccessoryCopy`). They rewrite whole slots, so they do not go through the property rows: each one is one
	// `ops` write on the card (`UOKCharacterController::ApplyPropertyOps` -> ok-extract's `accessory_ops`), which is
	// the same path the editor's own composite actions take.
	//   acc.slot.copy     source slot -> the slot being edited
	//   acc.slot.swap     the two exchanged
	//   acc.slot.clear    the slot being edited taken off (id: null)
	//   acc.outfit.copy   the same slot from another outfit of this card
	// The source slot and source outfit are the reader's own choice, kept as registry rows like the step sizes.
	bool IsSlotAction(const FString& Action);
	bool RunSlot(UOKCharacterController* G, const FString& Action, FString& Error);

	// The other side of a parent bone, "" when it has none.
	FString ReverseParent(const FString& Key);
}
