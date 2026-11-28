// PregnancyPlus 7.8 BellyTemplate.cs preset values.
#pragma once
// Name: what the preset is called in the card and in BellyTemplate.cs -- never translated.
// LabelId: the text-table id of the word on the screen, resolved where it is drawn (never stored
// as a pointer into the returned FString, see Docs/READER_I18N.md).
struct FOKPregnancyPreset { const TCHAR* Name; const TCHAR* LabelId; const TCHAR* Json; };
inline const FOKPregnancyPreset OKPregnancyPresets[] = {
 {TEXT("None"), TEXT("reader.preg.p_none"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40}")},
 {TEXT("Small"), TEXT("reader.preg.p_small"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationMultiplier\":-0.1,\"inflationStretchY\":-0.05,\"inflationRoundness\":0.005,\"inflationStretchX\":-0.05,\"inflationDrop\":0.02}")},
 {TEXT("Standard"), TEXT("reader.preg.p_standard"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationMultiplier\":0.25,\"inflationStretchX\":-0.12,\"inflationStretchY\":-0.07,\"inflationTaperY\":-0.005,\"inflationTaperZ\":-0.003,\"inflationRoundness\":0.005,\"inflationDrop\":0.05}")},
 {TEXT("Standard Flat"), TEXT("reader.preg.p_standard_flat"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationStretchX\":-0.02,\"inflationStretchY\":-0.018,\"inflationShiftZ\":-0.005,\"inflationMultiplier\":0.2,\"inflationRoundness\":0.007,\"inflationTaperY\":-0.01,\"inflationTaperZ\":-0.005,\"inflationDrop\":0.05}")},
 {TEXT("Main Game"), TEXT("reader.preg.p_main_game"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationMultiplier\":0.4,\"inflationStretchX\":-0.2,\"inflationStretchY\":-0.1,\"inflationTaperZ\":-0.005,\"inflationTaperY\":-0.02,\"inflationDrop\":0.05}")},
 {TEXT("Torpedo"), TEXT("reader.preg.p_torpedo"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationRoundness\":0.05,\"inflationShiftZ\":0.02,\"inflationMoveZ\":0.01,\"inflationMultiplier\":0.4,\"inflationStretchX\":-0.35,\"inflationStretchY\":-0.35,\"inflationTaperY\":-0.01,\"inflationTaperZ\":-0.005,\"inflationDrop\":0.07}")},
 {TEXT("Multiples"), TEXT("reader.preg.p_multiples"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationMultiplier\":0.48,\"inflationRoundness\":0.1,\"inflationStretchX\":-0.22,\"inflationStretchY\":-0.2,\"inflationDrop\":0.07,\"inflationShiftZ\":0.007,\"inflationTaperY\":-0.01,\"inflationTaperZ\":-0.002}")},
 {TEXT("Hyper"), TEXT("reader.preg.p_hyper"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationMultiplier\":0.7,\"inflationRoundness\":0.14,\"inflationStretchX\":-0.25,\"inflationStretchY\":-0.25,\"inflationShiftZ\":0.015,\"inflationTaperZ\":-0.002,\"inflationDrop\":0.15}")},
 {TEXT("Chub Small"), TEXT("reader.preg.p_chub_small"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationMultiplier\":-0.17,\"inflationTaperZ\":-0.004,\"inflationFatFold\":0.9}")},
 {TEXT("Chub Standard"), TEXT("reader.preg.p_chub_standard"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationRoundness\":0.008,\"inflationStretchX\":-0.1,\"inflationFatFold\":0.9,\"inflationFatFoldGap\":-0.02}")},
 {TEXT("Fat"), TEXT("reader.preg.p_fat"), TEXT("{\"GameplayEnabled\":true,\"inflationSize\":40,\"inflationMultiplier\":0.1,\"inflationRoundness\":0.018,\"inflationStretchX\":-0.1,\"inflationTaperZ\":0.007,\"inflationFatFold\":1.0,\"inflationFatFoldGap\":-0.03}")},
};
