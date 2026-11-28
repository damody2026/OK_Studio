#pragma once
#include "KKMainItemPlus.h"

// xukmi/MainOpaquePlus, the installed Vanilla Plus program (Tools/generate_mainopaqueplus.lua), drawn like MainItemPlus.
// The card reader uses it for a Forge main_opaque stand-in part whose material carries __OK_MainOpaquePlus (Rust
// accessories::mark_main_opaque_plus: MaterialEditor switched it to MainOpaquePlus with its own _ReflectCol).
TArray<FString> OKMainOpaquePlusUniformNames();
TArray<FString> OKMainOpaquePlusTextureNames();
bool OKMainOpaquePlusTextureIsColor(const FString& Property);
UMaterial* OKMakeMainOpaquePlusMaterial(const FOKNativeItemDraw& Draw,bool bOutline);
