#pragma once
#include "CoreMinimal.h"
#include "OKReaderText.h"

// Display labels only. Callers keep the original source parameter as the key.
// The words live in the text tables (reader.animparam.*); this header only decides which id a
// controller's parameter name maps to, so the name a mod invented keeps its own spelling.
inline FString OKAnimationParameterLabel(const FString& Key,int32 Index)
{
 static const TMap<FString,FString> Ids={
  {TEXT("height"),TEXT("reader.animparam.height")},{TEXT("breast"),TEXT("reader.animparam.breast")},
  {TEXT("speed"),TEXT("reader.animparam.speed")},{TEXT("motion"),TEXT("reader.animparam.motion")},
  {TEXT("option"),TEXT("reader.animparam.option")},{TEXT("blend"),TEXT("reader.animparam.blend")},
  {TEXT("weight"),TEXT("reader.animparam.weight")},{TEXT("size"),TEXT("reader.animparam.size")},
  {TEXT("angle"),TEXT("reader.animparam.angle")},{TEXT("yaw"),TEXT("reader.animparam.yaw")},
  {TEXT("pitch"),TEXT("reader.animparam.pitch")},{TEXT("roll"),TEXT("reader.animparam.roll")}};
 FString Name=Key.ToLower(),Suffix;
 while(!Name.IsEmpty()&&FChar::IsDigit(Name[Name.Len()-1])){Suffix=Name.Right(1)+Suffix;Name.LeftChopInline(1);}
 if(const FString* Id=Ids.Find(Name))return OKReaderT(**Id)+(Suffix.IsEmpty()?FString():TEXT(" ")+Suffix);
 for(const auto& Pair:{TPair<FString,FString>(TEXT("OK.LayerWeight"),TEXT("reader.animparam.layer_weight")),
  TPair<FString,FString>(TEXT("OK.LayerStartTime"),TEXT("reader.animparam.layer_start")),
  TPair<FString,FString>(TEXT("OK.LayerStartPhase"),TEXT("reader.animparam.layer_phase"))}){
  if(Key==Pair.Key)return OKReaderT(*Pair.Value);
  if(Key.StartsWith(Pair.Key+TEXT(".")))return OKReaderT(*Pair.Value)+TEXT(" ")+Key.Mid(Pair.Key.Len()+1);
 }
 // Custom controllers may declare arbitrary identifiers without descriptions.
 // Keep every control available and distinguish it by its stable source order.
 return OKReaderMsg(TEXT("reader.animparam.custom"),OKReaderArgs(TEXT("n"),Index+1));
}
