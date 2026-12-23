#include "OKReaderPageItems.h"
#include "OKInteractionScene.h"
#include "OKHScene.h"
#include "UObject/UObjectIterator.h"

#include "Blueprint/WidgetTree.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/SizeBox.h"
#include "Components/TextBlock.h"
#include "Components/VerticalBox.h"
#include "Dom/JsonObject.h"
#include "OKCharacterController.h"
#include "OKCharacterMCPRegistry.h"
#include "Async/Async.h"
#include "OKReaderMods.h"
#include "OKReaderAccessoryOps.h"
#include "OKReaderScreen.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"
#include "Framework/Application/SlateApplication.h"
#include "Styling/CoreStyle.h"

namespace
{
using FRows=TArray<TSharedPtr<FJsonValue>>;

struct FItem
{
	TWeakObjectPtr<UWidget> Control;
	TWeakObjectPtr<UWidget> Row;
	TWeakObjectPtr<UTextBlock> Caption;
	TWeakObjectPtr<UVerticalBox> Box;
	FString Kind,Key,Action,Label,LabelId;
};
TArray<FItem> GItems;
TArray<TWeakObjectPtr<UVerticalBox>> GBoxes;
float GSinceRefresh=0.f;

const TCHAR* LanguageKey=TEXT("reader.lang");
// The KK / KKS interface's words, 中文 or 原文 (OKReaderSetOriginalWords): a choice of two, values chinese／original.
const TCHAR* MakerWordsKey=TEXT("reader.maker_words");
const TCHAR* MakerWordsValues[]={TEXT("chinese"),TEXT("original")};
const TCHAR* MakerWordsLabels[]={TEXT("reader.settings.maker_words_chinese"),TEXT("reader.settings.maker_words_original")};

// The colour components of a colour key: key.r／.g／.b／.a, else key.0–.3 (ok-extract's two spellings).
TArray<FString> ColorKeys(const FString& Key,const TMap<FString,TSharedPtr<FJsonObject>>& Rows)
{
	static const TCHAR* Names[]={TEXT("r"),TEXT("g"),TEXT("b"),TEXT("a")};
	TArray<FString> Out;
	for(int32 I=0;I<4;++I)
	{
		const FString Named=Key+TEXT(".")+Names[I],Numbered=Key+FString::Printf(TEXT(".%d"),I);
		Out.Add(Rows.Contains(Named)?Named:Rows.Contains(Numbered)?Numbered:FString());
	}
	return Out;
}

TMap<FString,TSharedPtr<FJsonObject>> RegistryRows(UOKCharacterController* G,const TSet<FString>& Only)
{
	TMap<FString,TSharedPtr<FJsonObject>> Rows;
	for(const TSharedPtr<FJsonValue>& V:OKCharacterMCPRegistry::Parameters(G,&Only))
		if(const TSharedPtr<FJsonObject> P=V.IsValid()?V->AsObject():nullptr){FString K;if(P->TryGetStringField(TEXT("key"),K))Rows.Add(K,P);}
	return Rows;
}

bool Write(UOKCharacterController* G,const FRows& Edits)
{
	FString Error;
	if(OKCharacterMCPRegistry::SetParameters(G,Edits,Error))return true;
	UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen page item: %s"),*Error);
	return false;
}
TSharedPtr<FJsonValue> Edit(const FString& Key,const TSharedPtr<FJsonValue>& Value)
{
	auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("key"),Key);O->SetField(TEXT("value"),Value);
	return MakeShared<FJsonValueObject>(O);
}

FString Caption(const FItem& I){return I.LabelId.IsEmpty()?I.Label:OKReaderT(I.LabelId);}

template<class T> T* Make(UOKCharacterController* G,const FString& Hint)
{
	FString Name=TEXT("PageItem_")+Hint;
	for(TCHAR& C:Name)if(!FChar::IsAlnum(C)&&C!=TEXT('_'))C=TEXT('_');
	return G->WidgetTree->ConstructWidget<T>(T::StaticClass(),MakeUniqueObjectName(G->WidgetTree,T::StaticClass(),FName(*Name)));
}

bool Shown(const FItem& I){return I.Box.IsValid()&&I.Box->GetVisibility()!=ESlateVisibility::Collapsed&&I.Control.IsValid();}
}

bool OKReaderPageItems::IsItemKind(const FString& Kind)
{
	// "note": a line of text and nothing to operate -- what a page has to say for itself. It takes label_id like the
	// rest, so it is one of the strings that follows the language setting.
	// "spin": a number the page builds itself from the row's range metadata, for a key no existing control shows.
	return Kind==TEXT("bool")||Kind==TEXT("toggle")||Kind==TEXT("choice")||Kind==TEXT("dropdown")||Kind==TEXT("color")||Kind==TEXT("text")||Kind==TEXT("spin")||Kind==TEXT("button")||Kind==TEXT("note");
}

bool OKReaderPageItems::IsKnownAction(const FString& Action)
{
	static const TSet<FString> Known={TEXT("add_accessory_slot"),TEXT("apply_properties"),TEXT("reset_properties"),TEXT("revert_to_loaded"),TEXT("tpose"),TEXT("walk"),
		TEXT("pause"),TEXT("replay"),TEXT("blink"),TEXT("reset_left_hand"),TEXT("reset_right_hand"),TEXT("speak"),TEXT("maker_voice_reset"),TEXT("maker_voice_play"),
		TEXT("eyebrow_from_hair"),TEXT("eyebrow_from_underhair"),TEXT("eyebrow_to_hair_and_underhair"),
		TEXT("underhair_from_hair"),TEXT("underhair_from_eyebrow"),TEXT("underhair_to_hair_and_eyebrow")};
	// mod.<id>.<command>: a mod's button (its reader_ui page), run through the mod host.
	// acc.*: the accessory move window's own buttons (OKReaderAccessoryOps).
	return Known.Contains(Action)||Action.StartsWith(TEXT("mod."))||OKReaderAccessoryOps::IsAction(Action);
}

bool OKReaderPageItems::RunAction(UOKCharacterController* G,const FString& Action,FString& Error)
{
	if(!G){Error=TEXT("no reader");return false;}
	if(Action==TEXT("add_accessory_slot"))G->OnAddAccessorySlot();
	else if(Action==TEXT("apply_properties"))G->OnApplyProperties();
	else if(Action==TEXT("reset_properties"))G->OnResetProperties();
	else if(Action==TEXT("tpose"))G->OnPoseTpose();
	else if(Action==TEXT("walk"))G->OnPoseWalk();
	else if(Action==TEXT("pause"))G->OnPausePlayback();
	else if(Action==TEXT("replay"))G->OnReplayPlayback();
	else if(Action==TEXT("blink"))G->OnForceBlink();
	else if(Action==TEXT("reset_left_hand"))G->OnResetLeftHand();
	else if(Action==TEXT("reset_right_hand"))G->OnResetRightHand();
	else if(Action==TEXT("speak"))G->OnSpeak();
	else if(Action==TEXT("maker_voice_reset"))return Write(G,{Edit(TEXT("chara.voiceRate"),MakeShared<FJsonValueNumber>(.5))});
	else if(Action==TEXT("maker_voice_play"))return G->ReaderScreen&&G->ReaderScreen->PlayMakerVoiceSample(Error);
	else if((Action.StartsWith(TEXT("eyebrow_"))||Action.StartsWith(TEXT("underhair_")))&&IsKnownAction(Action))
	{
		if(G->TryLiveColourCopy(Action))return true;
		const auto Operation=MakeShared<FJsonObject>();
		Operation->SetStringField(TEXT("op"),Action);
		Error=G->ApplyCardAction(TEXT("properties_apply"),{MakeShared<FJsonValueObject>(Operation)},
			{{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!G->bIndependentCards)}});
		if(!Error.IsEmpty())G->ScreenNote(71,6.f,FColor::Orange,Error);
		return Error.IsEmpty();
	}
	// 「還原到載入時的狀態」：第一次按只武裝（回一句要再按一次），第二次才真的重讀當初那張卡。
	// 那句話要讓人看到，所以走畫面上的提示，不是只回 false。
	else if(Action==TEXT("revert_to_loaded"))
	{
		const FString Say=G->RevertToLoaded();
		G->ScreenNote(1,8.f,Say.IsEmpty()?FColor::Green:FColor::Orange,
			Say.IsEmpty()?OKReaderT(TEXT("reader.props.revert_done")):Say);
	}
	else if(Action.StartsWith(TEXT("mod.")))return OKReaderMods::RunCommand(G,Action,Error);
	else if(OKReaderAccessoryOps::IsAction(Action))return OKReaderAccessoryOps::Run(G,Action,Error);
	else{Error=TEXT("unknown action ")+Action;return false;}
	return true;
}

UWidget* OKReaderPageItems::Build(UOKCharacterController* G,UVerticalBox*& Box,const TSharedPtr<FJsonObject>& Spec,FString& Error)
{
	if(!G||!G->WidgetTree||!G->ShapeBox||!Spec.IsValid()){Error=TEXT("讀卡器還沒準備好");return nullptr;}
	FItem I;
	Spec->TryGetStringField(TEXT("kind"),I.Kind);Spec->TryGetStringField(TEXT("key"),I.Key);Spec->TryGetStringField(TEXT("action"),I.Action);
	Spec->TryGetStringField(TEXT("label"),I.Label);Spec->TryGetStringField(TEXT("label_id"),I.LabelId);
	if(I.Kind==TEXT("toggle"))I.Kind=TEXT("bool");
	if(I.Kind==TEXT("dropdown"))I.Kind=TEXT("choice");
	if(!IsItemKind(I.Kind)){Error=TEXT("不認得的 kind ")+I.Kind;return nullptr;}
	if(I.Kind==TEXT("note"))
	{
		if(I.Label.IsEmpty()&&I.LabelId.IsEmpty()){Error=TEXT("note 要有 label 或 label_id");return nullptr;}
	}
	else if(I.Kind==TEXT("button"))
	{
		if(I.Action.IsEmpty()){Error=TEXT("button 要有 action");return nullptr;}
		if(!IsKnownAction(I.Action)){Error=TEXT("不認得的 action ")+I.Action;return nullptr;}
		if(I.Label.IsEmpty()&&I.LabelId.IsEmpty()){Error=TEXT("button 要有 label 或 label_id");return nullptr;}
	}
	else
	{
		if(I.Key.IsEmpty()){Error=I.Kind+TEXT(" 要有 key");return nullptr;}
		if(I.Key==LanguageKey&&I.Kind!=TEXT("choice")){Error=TEXT("reader.lang 只能是 choice");return nullptr;}
		if(I.Key==MakerWordsKey&&I.Kind!=TEXT("choice")){Error=TEXT("reader.maker_words 只能是 choice");return nullptr;}
		if(I.Label.IsEmpty()&&I.LabelId.IsEmpty())I.Label=I.Key;
	}
	if(!Box)
	{
		Box=Make<UVerticalBox>(G,TEXT("Box"));
		G->ShapeBox->AddChild(Box);
		Box->SetVisibility(ESlateVisibility::Collapsed);
		GBoxes.Add(Box);
	}
	I.Box=Box;
	if(I.Kind==TEXT("note"))
	{
		// Straight into the column, not into a row: a row sizes itself to the text and the sentence then runs off the
		// panel's right edge instead of wrapping (seen on the first try, 2026-11-28).
		auto* T=Make<UTextBlock>(G,(I.LabelId.IsEmpty()?I.Label:I.LabelId)+TEXT("_Note"));
		T->SetText(FText::FromString(Caption(I)));T->SetAutoWrapText(true);
		T->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",13));
		T->SetColorAndOpacity(FSlateColor(FLinearColor(.72f,.76f,.82f)));
		I.Caption=T;I.Control=T;
		Box->AddChild(T);
		GItems.Add(I);
		return T;
	}
	auto* Row=Make<UHorizontalBox>(G,I.Key.IsEmpty()?(I.Action.IsEmpty()?I.LabelId:I.Action):I.Key);
	I.Row=Row;
	if(I.Kind==TEXT("button"))
	{
		auto* B=Make<UOKPageItemButton>(G,I.Action);B->Owner=G;B->Action=I.Action;
		auto* T=Make<UTextBlock>(G,I.Action+TEXT("_Text"));T->SetText(FText::FromString(Caption(I)));T->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));
		B->SetContent(T);B->OnClicked.AddDynamic(B,&UOKPageItemButton::Clicked);
		Row->AddChildToHorizontalBox(B);
		I.Caption=T;I.Control=B;
	}
	else
	{
		auto* T=Make<UTextBlock>(G,I.Key+TEXT("_Caption"));T->SetText(FText::FromString(Caption(I)));T->SetAutoWrapText(true);
		T->SetToolTipText(FText::FromString(I.Key));T->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));
		Row->AddChildToHorizontalBox(T)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
		auto* Width=Make<USizeBox>(G,I.Key+TEXT("_Width"));Width->SetWidthOverride(170);Row->AddChild(Width);
		UWidget* Control=nullptr;
		if(I.Kind==TEXT("bool")){auto* C=Make<UOKPageItemToggle>(G,I.Key);C->Owner=G;C->Key=I.Key;C->OnCheckStateChanged.AddDynamic(C,&UOKPageItemToggle::Changed);Control=C;}
		else if(I.Kind==TEXT("choice")){auto* C=Make<UOKPageItemChoice>(G,I.Key);C->Owner=G;C->Key=I.Key;C->OnSelectionChanged.AddDynamic(C,&UOKPageItemChoice::Selected);Control=C;}
		else if(I.Kind==TEXT("spin")){auto* C=Make<UOKPageItemSpin>(G,I.Key);C->Owner=G;C->Key=I.Key;C->OnValueCommitted.AddDynamic(C,&UOKPageItemSpin::Committed);C->OnValueChanged.AddDynamic(C,&UOKPageItemSpin::Moved);Control=C;}
		else{auto* C=Make<UOKPageItemText>(G,I.Key);C->Owner=G;C->Key=I.Key;C->bColor=I.Kind==TEXT("color");
			if(C->bColor)C->SetHintText(FText::FromString(TEXT("#RRGGBBAA")));C->OnTextCommitted.AddDynamic(C,&UOKPageItemText::Committed);
			if(!C->bColor)C->OnTextChanged.AddDynamic(C,&UOKPageItemText::Typed);Control=C;}
		Width->SetContent(Control);
		I.Caption=T;I.Control=Control;
		// Disabled until the key has a value (Refresh).
		Control->SetIsEnabled(false);
	}
	Box->AddChild(Row);
	GItems.Add(I);
	return Row;
}

void OKReaderPageItems::ShowOnly(UVerticalBox* Box)
{
	for(const TWeakObjectPtr<UVerticalBox>& B:GBoxes)if(B.IsValid())B->SetVisibility(B.Get()==Box?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
	GSinceRefresh=1.f;	// the page shows its values at once
}

void OKReaderPageItems::Refresh(UOKCharacterController* G,float DeltaSeconds)
{
	GSinceRefresh+=DeltaSeconds;
	if(!G||GSinceRefresh<.25f)return;
	GSinceRefresh=0.f;
	bool bAny=false,bRegistry=false;
	TSet<FString> Asked{TEXT("chara.voiceRate")};
	for(const FItem& I:GItems)if(Shown(I)){if(!I.Key.IsEmpty())Asked.Add(I.Key);bAny=true;bRegistry|=I.Action.StartsWith(TEXT("maker_voice_"))||(I.Kind!=TEXT("button")&&I.Kind!=TEXT("note")&&I.Key!=LanguageKey&&I.Key!=MakerWordsKey);}
	if(!bAny)return;
	const TMap<FString,TSharedPtr<FJsonObject>> Rows=bRegistry?RegistryRows(G,Asked):TMap<FString,TSharedPtr<FJsonObject>>();
	for(const FItem& I:GItems)
	{
		if(!Shown(I)||I.Kind==TEXT("note"))continue;
		UWidget* W=I.Control.Get();
		if(I.Kind==TEXT("button"))
		{
			if(I.Action.StartsWith(TEXT("maker_voice_")))
			{
				const auto* Voice=Rows.Find(TEXT("chara.voiceRate"));
				bool bVisible=Voice!=nullptr,bSupported=false;
				if(Voice)
				{
					(*Voice)->TryGetBoolField(TEXT("visible"),bVisible);
					(*Voice)->TryGetBoolField(TEXT("supported"),bSupported);
				}
				if(I.Row.IsValid())I.Row->SetVisibility(bVisible?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
				W->SetIsEnabled(bSupported);
			}
			continue;
		}
		if(I.Key==LanguageKey)
		{
			auto* C=Cast<UOKPageItemChoice>(W);if(!C)continue;
			C->bQuiet=true;
			if(C->GetOptionCount()!=OKReaderLanguages().Num()){C->ClearOptions();C->Values.Reset();for(const auto& L:OKReaderLanguages()){C->AddOption(L.Value);C->Values.Add(L.Value,L.Key);}}
			for(const auto& L:OKReaderLanguages())if(L.Key==OKReaderChosenLanguage()&&C->GetSelectedOption()!=L.Value)C->SetSelectedOption(L.Value);
			C->bQuiet=false;C->SetIsEnabled(true);
			continue;
		}
		if(I.Key==MakerWordsKey)
		{
			// Its two options are words of the table themselves (中文／原文, or 中文／オリジナル in 原文): rebuilt when the
			// words' language changed, the value they stand for kept beside them.
			auto* C=Cast<UOKPageItemChoice>(W);if(!C)continue;
			C->bQuiet=true;
			const FString First=OKReaderT(MakerWordsLabels[0]);
			if(C->GetOptionCount()!=2||C->GetOptionAtIndex(0)!=First)
			{
				C->ClearOptions();C->Values.Reset();
				for(int32 N=0;N<2;++N){const FString Said=OKReaderT(MakerWordsLabels[N]);C->AddOption(Said);C->Values.Add(Said,MakerWordsValues[N]);}
			}
			const int32 Want=OKReaderOriginalWords()?1:0;
			if(C->GetSelectedIndex()!=Want)C->SetSelectedIndex(Want);
			C->bQuiet=false;C->SetIsEnabled(true);
			continue;
		}
		if(I.Kind==TEXT("color"))
		{
			auto* T=Cast<UOKPageItemText>(W);if(!T)continue;
			const TArray<FString> Keys=ColorKeys(I.Key,Rows);
			const bool bHave=!Keys[0].IsEmpty()&&!Keys[1].IsEmpty()&&!Keys[2].IsEmpty();
			T->SetIsEnabled(bHave);
			if(!bHave||T->HasKeyboardFocus())continue;
			uint8 C[4]={0,0,0,255};
			for(int32 K=0;K<4;++K)if(!Keys[K].IsEmpty()){double V=0;if(Rows[Keys[K]]->TryGetNumberField(TEXT("value"),V))C[K]=uint8(FMath::RoundToInt(FMath::Clamp(V,0.,1.)*255.));}
			const FString Hex=TEXT("#")+FColor(C[0],C[1],C[2],C[3]).ToHex();
			if(T->GetText().ToString()!=Hex)T->SetText(FText::FromString(Hex));
			continue;
		}
		const TSharedPtr<FJsonObject>* Row=Rows.Find(I.Key);
		bool bSupported=true;if(Row)(*Row)->TryGetBoolField(TEXT("supported"),bSupported);
		bool bVisible=true;if(Row)(*Row)->TryGetBoolField(TEXT("visible"),bVisible);
		if(I.Row.IsValid())I.Row->SetVisibility(bVisible?ESlateVisibility::Visible:ESlateVisibility::Collapsed);
		W->SetIsEnabled(Row&&bSupported);
		if(!Row)continue;
		const TSharedPtr<FJsonValue> Value=(*Row)->TryGetField(TEXT("value"));
		if(auto* B=Cast<UOKPageItemToggle>(W)){bool bOn=false;if(Value.IsValid()&&Value->TryGetBool(bOn)&&B->IsChecked()!=bOn)B->SetIsChecked(bOn);}
		else if(auto* C=Cast<UOKPageItemChoice>(W))
		{
			// The options: {value, label} (card properties) or plain strings (choices).
			TArray<TPair<FString,FString>> Options;
			const TArray<TSharedPtr<FJsonValue>>* List=nullptr;
			if((*Row)->TryGetArrayField(TEXT("options"),List))for(const auto& O:*List){const TSharedPtr<FJsonObject> Ob=O->AsObject();if(Ob.IsValid())Options.Emplace(Ob->GetStringField(TEXT("label")),Ob->GetStringField(TEXT("value")));}
			else if((*Row)->TryGetArrayField(TEXT("choices"),List))for(const auto& O:*List)Options.Emplace(O->AsString(),O->AsString());
			C->bQuiet=true;
			bool bOptionsChanged=C->GetOptionCount()!=Options.Num();
			for(int32 Index=0;!bOptionsChanged&&Index<Options.Num();++Index)
			{
				const auto& Option=Options[Index];
				bOptionsChanged=C->GetOptionAtIndex(Index)!=Option.Key||C->Values.FindRef(Option.Key)!=Option.Value;
			}
			if(bOptionsChanged)
			{
				C->ClearOptions();
				C->Values.Reset();
				for(const auto& Option:Options){C->AddOption(Option.Key);C->Values.Add(Option.Key,Option.Value);}
			}
			FString Now;if(Value.IsValid())Value->TryGetString(Now);
			for(const auto& O:Options)if(O.Value==Now&&C->GetSelectedOption()!=O.Key)C->SetSelectedOption(O.Key);
			C->bQuiet=false;
		}
		else if(auto* T=Cast<UOKPageItemText>(W))
		{
			FString Now;
			if(Value.IsValid()&&Value->TryGetString(Now)&&!T->HasKeyboardFocus()&&T->GetText().ToString()!=Now)
			{
				TGuardValue<bool> Quiet(T->bQuiet,true);
				T->SetText(FText::FromString(Now));
			}
		}
		else if(auto* S=Cast<UOKPageItemSpin>(W))
		{
			// The range is the row's own (min／max／decimals, as the registry hands them over), so a key whose data
			// says 0..1 in hundredths and one that says 0..255 whole both get the control their data describes.
			double Lo=0,Hi=1,Decimals=2,Now=0;
			(*Row)->TryGetNumberField(TEXT("min"),Lo);(*Row)->TryGetNumberField(TEXT("max"),Hi);(*Row)->TryGetNumberField(TEXT("decimals"),Decimals);
			double Scale=1.;
			if(S->Key==TEXT("chara.voiceRate")&&OKReaderUi::Active().Style.bMakerLayout)
				(*Row)->TryGetNumberField(TEXT("display_scale"),Scale);
			S->DisplayScale=Scale;
			const double DisplayStep=Scale*FMath::Pow(10.,-Decimals);
			const int32 DisplayDecimals=FMath::Clamp(FMath::RoundToInt(-FMath::LogX(10.,DisplayStep)),0,6);
			S->bQuiet=true;
			S->SetMinValue(Lo*Scale);S->SetMaxValue(Hi*Scale);S->SetMinSliderValue(Lo*Scale);S->SetMaxSliderValue(Hi*Scale);
			S->SetMinFractionalDigits(0);S->SetMaxFractionalDigits(DisplayDecimals);
			S->SetDelta(DisplayStep);
			if(Value.IsValid()&&Value->TryGetNumber(Now)&&!S->HasKeyboardFocus()&&!FMath::IsNearlyEqual(S->GetValue(),float(Now*Scale),1e-6f))
				S->SetValue(Now*Scale);
			S->bQuiet=false;
			// From here on it holds the row's own value, so what it reports is the person's doing.
			S->bReady=true;
		}
	}
}

void OKReaderPageItems::Relabel()
{
	for(const FItem& I:GItems)if(I.Caption.IsValid())I.Caption->SetText(FText::FromString(Caption(I)));
}

void OKReaderPageItems::List(FOutputDevice& Out)
{
	for(const FItem& I:GItems)Out.Logf(TEXT("%-6s %-40s %s%s"),*I.Kind,I.Key.IsEmpty()?*I.Action:*I.Key,I.Control.IsValid()?*I.Control->GetName():TEXT("(gone)"),Shown(I)?TEXT(""):TEXT(" [not shown]"));
	Out.Logf(TEXT("%d page items"),GItems.Num());
}

void OKReaderPageItems::Reset()
{
	for(const TWeakObjectPtr<UVerticalBox>& B:GBoxes)if(B.IsValid())B->RemoveFromParent();
	GBoxes.Reset();GItems.Reset();
}

void UOKPageItemToggle::Changed(bool bNewChecked)
{
	if(UOKCharacterController* G=Owner.Get())Write(G,{Edit(Key,MakeShared<FJsonValueBoolean>(bNewChecked))});
}

// Dragging writes as it moves (the character follows the hand, like every other slider in the reader); typing a number
// writes when it is committed. Refresh's own SetValue is quiet so it never writes back what it just read.
void UOKPageItemSpin::Moved(float NewValue)
{
	if(bQuiet||!bReady)return;
	if(UOKCharacterController* G=Owner.Get())Write(G,{Edit(Key,MakeShared<FJsonValueNumber>(NewValue/DisplayScale))});
}

void UOKPageItemSpin::Committed(float NewValue,ETextCommit::Type CommitType)
{
	if(bQuiet||!bReady||CommitType==ETextCommit::Default)return;
	if(UOKCharacterController* G=Owner.Get())Write(G,{Edit(Key,MakeShared<FJsonValueNumber>(NewValue/DisplayScale))});
}

// Everything the reader has to write again when the language changes, in one place: the settings page's own
// dropdown and ok.ReaderLang both come here. False: not one of the languages the tables carry.
bool OKReaderPageItems::ApplyLanguage(UOKCharacterController* G,const FString& Lang)
{
	if(!G||!OKReaderSetLanguage(Lang))return false;
	WordsChanged();
	return true;
}

bool OKReaderPageItems::ApplyOriginalWords(UOKCharacterController* G,bool bOriginal)
{
	if(!G)return false;
	if(OKReaderSetOriginalWords(bOriginal))WordsChanged();
	return true;
}

void OKReaderPageItems::WordsChanged()
{
	OKReaderPageItems::Relabel();
	// Every gallery alive, not just the one the command reached: in the one-on-one scene the gallery that answers
	// is not the one hosting the scene, so writing only G left the scene's own controls in the language just left
	// (measured 2026-12-01 -- its mouth list and physics list stayed behind, Docs/ERROR_LOG.md).
	for(TObjectIterator<UOKCharacterController> It;It;++It)
	{
		UOKCharacterController* Each=*It;
		if(!IsValid(Each)||!Each->GetWorld())continue;
		Each->RebuildPropertyControls();
		Each->RefreshCardSourceLabels();Each->RefreshAppearanceLabels();Each->RefreshVoiceLabels();Each->RefreshAnimationLabels();
		Each->RefreshBoneCategoryLabels();Each->RefreshLightingLabels();Each->RefreshDisplayLabels();Each->FillPhysicsBackendCombo();
		Each->RefreshGalleryLabels();
		// The eye and brow pattern lists (「眉型 0」…) are written from the table when they are filled, and filled again
		// only when the model changes: without this they stayed in the language before (seen in KKS 原文, 2026-12-21).
		Each->RefreshFaceControls();
	}
	// The two scenes that draw their own panel beside the reader's: the one-on-one and the H scene. Both build
	// their words once, so both are told (Docs/ERROR_LOG.md 2026-12-01).
	// The two scenes that draw their own panel: the one-on-one and the H scene. They are NOT reached through G --
	// the gallery that answers the language command is not always the one hosting the scene (measured 2026-12-01:
	// G->InteractionWidget and G->HPanel were both null while both panels were on screen). The panels on screen are
	// what has to be written again, so they are asked for directly.
	for(TObjectIterator<UOKInteractionWidget> It;It;++It)
		if(IsValid(*It)&&It->GetWorld()&&It->IsInViewport())It->RefreshLabels();
	for(TObjectIterator<UOKHScenePanel> It;It;++It)
		if(IsValid(*It)&&It->GetWorld()&&It->IsInViewport())It->RefreshLabels();
	// The screen's own words (rail, titles, the pages it draws) wait for the next frame: showing the page again
	// destroys the dropdown this can be called from, and that call is still inside its own callback.
	AsyncTask(ENamedThreads::GameThread,[](){if(UOKReaderScreen* S=UOKReaderScreen::Shown())S->LanguageChanged();});
}

void UOKPageItemChoice::Selected(FString Option,ESelectInfo::Type SelectionType)
{
	UOKCharacterController* G=Owner.Get();const FString* Value=Values.Find(Option);
	if(bQuiet||!G||!Value)return;
	if(Key==LanguageKey)
	{
		OKReaderPageItems::ApplyLanguage(G,*Value);
		return;
	}
	if(Key==MakerWordsKey)
	{
		OKReaderPageItems::ApplyOriginalWords(G,*Value==TEXT("original"));
		return;
	}
	Write(G,{Edit(Key,MakeShared<FJsonValueString>(*Value))});
}

void UOKPageItemText::Typed(const FText& Now)
{
	if(bQuiet)return;
	if(UOKCharacterController* G=Owner.Get())Write(G,{Edit(Key,MakeShared<FJsonValueString>(Now.ToString()))});
}

void UOKPageItemText::Committed(const FText& Typed,ETextCommit::Type CommitType)
{
	UOKCharacterController* G=Owner.Get();
	if(!G||(CommitType!=ETextCommit::OnEnter&&CommitType!=ETextCommit::OnUserMovedFocus))return;
	if(!bColor){Write(G,{Edit(Key,MakeShared<FJsonValueString>(Typed.ToString()))});return;}
	FString Hex=Typed.ToString().TrimStartAndEnd();Hex.RemoveFromStart(TEXT("#"));
	bool bHex=Hex.Len()==6||Hex.Len()==8;for(TCHAR C:Hex)bHex&=FChar::IsHexDigit(C);
	if(!bHex){UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen page item %s: %s is not #RRGGBB or #RRGGBBAA"),*Key,*Typed.ToString());return;}
	const FColor C=FColor::FromHex(Hex);const uint8 Channels[4]={C.R,C.G,C.B,C.A};
	const TArray<FString> Keys=ColorKeys(Key,RegistryRows(G,{Key}));
	FRows Edits;
	for(int32 I=0;I<(Hex.Len()==8?4:3);++I)if(!Keys[I].IsEmpty())Edits.Add(Edit(Keys[I],MakeShared<FJsonValueNumber>(Channels[I]/255.)));
	if(Edits.Num())Write(G,Edits);
}

void UOKPageItemButton::Clicked()
{
	FString Error;
	if(!OKReaderPageItems::RunAction(Owner.Get(),Action,Error))UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen page item: %s"),*Error);
}
