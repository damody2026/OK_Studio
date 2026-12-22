#pragma once
#include "CoreMinimal.h"
#include "Dom/JsonObject.h"
class UOKCharacterController;
class UWidget;
namespace OKCharacterMCPRegistry
{
 using FRows=TArray<TSharedPtr<FJsonValue>>;
 FString Label(UWidget* W);
 // `Only`: just these keys and what is under them (key.r, key.0), without making the thousands of others -- a page asking
 // for its own few four times a second (OKReaderPageItems::Refresh) stopped every fourth of a second for 55 ms.
 FRows Parameters(UOKCharacterController* G,const TSet<FString>* Only=nullptr);
 FRows Controls(UOKCharacterController* G,TMap<FString,UWidget*>* Widgets=nullptr);
 bool SetParameters(UOKCharacterController* G,const FRows& Edits,FString& Error);
 bool SetControl(UOKCharacterController* G,const FString& Key,TSharedPtr<FJsonValue> Value,FString& Error);
 bool Validate(const TSharedPtr<FJsonObject>& Descriptor,const TSharedPtr<FJsonValue>& Value,FString& Error);
}
