#include "OKReaderScreen.h"
#include "OKReaderUi.h"
#include "Algo/AllOf.h"
#include "UObject/UObjectIterator.h"
#include "Engine/Texture.h"
#include "ImageUtils.h"
#include "RHIStats.h"
#include "DynamicRHI.h"
#include "Misc/FileHelper.h"
#include "HAL/PlatformProcess.h"
bool OKReaderPicturesShown();	// ok.ReaderPictures (below)
#include "DreamUIRender/DreamUIShaderGate.h"
// Before the controller's header, which has inline code building JSON (`NoteAction`) and so needs the type complete;
// the pages' own buttons here send composite editor operations the same way (`ApplyPropertyOps`).
#include "Dom/JsonObject.h"
#include "OKCharacterController.h"
#include "OKCardListView.h"
#include "OKMotionComboBox.h"
#include "KKShapeRows.h"
#include "OKBoneControls.h"
#include "OKShapeSlider.h"
#include "Framework/Application/SlateApplication.h"
#include "OKAppearanceButton.h"
#include "OKPropertyInput.h"
#include "Components/VerticalBox.h"
#include "KKPreviewActor.h"
#include "Components/PoseableMeshComponent.h"
#include "Core/Components/DreamWidget.h"
#include "Core/DreamUIBehaviour.h"
#include "Core/DreamWidgetTree.h"
#include "Core/Components/DreamText.h"
#include "Core/Components/DreamImage.h"
#include "Core/Components/DreamRectBlock.h"
#include "Extensions/Effects/DreamBackgroundBlur.h"
#include "DreamTweener.h"
#include "Core/Components/DreamCanvas.h"
#include "OKReaderVR.h"
#include "Core/Components/DreamPanelLayouts.h"
#include "Core/Components/DreamPanelSlot.h"
#include "Core/Components/DreamLayout.h"
#include "Core/DreamScreenUISubsystem.h"
#include "Core/DreamUIFontData_FreeTypeRender.h"
#include "DreamUIBPLibrary.h"
#include "Controls/DreamButton.h"
#include "Controls/DreamSlider.h"
#include "Controls/DreamToggle.h"
#include "Controls/DreamDropdown.h"
#include "Controls/DreamTextInput.h"
#include "Controls/DreamScrollBox.h"
#include "Controls/DreamSpinBox.h"
#include "Controls/DreamProgressBar.h"
#include "OKBusyProgress.h"
#include "Controls/DreamRadioButton.h"
#include "Controls/DreamListView.h"
#include "Controls/DreamTabView.h"
#include "Event/DreamEventSystem.h"
#include "OKViewCenterModifier.h"
#include "Event/DreamPointerEventData.h"
#include "Interaction/UIEventTrigger.h"
#include "Event/DreamUIInputTypes.h"
#include "Components/Button.h"
#include "Components/Slider.h"
#include "Components/CheckBox.h"
#include "Components/ComboBoxString.h"
#include "Components/EditableTextBox.h"
#include "Components/SpinBox.h"
#include "Components/TextBlock.h"
#include "Components/Image.h"
#include "Components/PanelWidget.h"
#include "Components/HorizontalBox.h"
#include "Components/WrapBox.h"
#include "Components/SizeBox.h"
#include "Components/ListView.h"
#include "Components/ContentWidget.h"
#include "Blueprint/UserWidget.h"
#include "Blueprint/WidgetTree.h"
#include "Engine/GameViewportClient.h"
#include "Engine/Engine.h"
#include "GameFramework/PlayerController.h"
#include "KKGameRoot.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "HAL/PlatformFileManager.h"
#include "HAL/FileManager.h"
#include "Async/Async.h"
#include "Serialization/JsonSerializer.h"
#include "Misc/ScopeExit.h"
#include "Containers/Ticker.h"
#include "OKCharacterMCPRegistry.h"
#include "OKReaderMods.h"
#include "OKReaderText.h"
#include "OKReaderPageItems.h"
#include "OKReaderCharaInfo.h"
#include "OKReaderAccessoryOps.h"
#include "Dom/JsonValue.h"
#include "Tasks/Task.h"
#include "Engine/Texture2D.h"
#if PLATFORM_WINDOWS
// The folder picker. winnls.h's surrogate macros broke DreamUITextData.h in a unity file after this one (ERROR_LOG
// 2026-11-18): they are put back as they were around the system headers.
#pragma push_macro("HIGH_SURROGATE_START")
#pragma push_macro("HIGH_SURROGATE_END")
#pragma push_macro("LOW_SURROGATE_START")
#pragma push_macro("LOW_SURROGATE_END")
#include "Windows/AllowWindowsPlatformTypes.h"
#include <shobjidl.h>
#include "Windows/HideWindowsPlatformTypes.h"
#pragma pop_macro("LOW_SURROGATE_END")
#pragma pop_macro("LOW_SURROGATE_START")
#pragma pop_macro("HIGH_SURROGATE_END")
#pragma pop_macro("HIGH_SURROGATE_START")
#endif

namespace
{
// The screen and the control assets of the UI set the reader was opened with (OKReaderUi.h): the set names the folder
// they were compiled into, so a second set is a second .dui tree rather than a copy of this class.
FString ScreenAssetPath()
{
	return FString::Printf(TEXT("/Game/UI/%s/WBP_ReaderScreen.WBP_ReaderScreen_C"),*OKReaderUi::Active().Content);
}
// The notice key for "Space 顯示面板" (ShowPanels).
constexpr int32 OKReaderPanelsNote=0x5350;
// The frosted glass behind the two panels, off for a measurement or where real-time blur is not to be had.
static TAutoConsoleVariable<int32> GReaderGlass(TEXT("ok.ReaderGlass"),1,
	TEXT("1: the reader's two panels are frosted glass over the 3D view (the sets that have it). 0: paper at 96%, nothing blurred."),
	ECVF_Default);
TWeakObjectPtr<UOKReaderScreen> GScreen;
TOptional<FDreamButtonStyle> GTabOnStyle, GTabOffStyle, GEntryStyle;

// Who moved the reader's camera last (ok.ReaderScreen look): the player controller says so when the mouse turns, pans or
// zooms it (OKNoteCameraChange); a change nobody announced came from elsewhere (a view button, the MCP, a load).
namespace OKReaderCameraWatch
{
	FString NotedWho;uint64 NotedFrame=0;
	FString LastWho;double LastAt=0;FString LastButtons;
	bool bHave=false;float Yaw=0,Pitch=0,Distance=0;FVector Focus=FVector::ZeroVector;
	FString PressedButtons()
	{
		if(!FSlateApplication::IsInitialized())return TEXT("-");
		FString Out;for(const FKey& K:FSlateApplication::Get().GetPressedMouseButtons()){if(!Out.IsEmpty())Out+=TEXT("+");Out+=K.ToString();}
		return Out.IsEmpty()?TEXT("none"):Out;
	}
}

UDreamText* TextOf(UDreamWidget* W){return W?Cast<UDreamText>(W->GetVisual()):nullptr;}
// A cell kept at the original's width (the sldTemp reset is 54) says its word on one line, smaller if it must: 原文's
// 「Reset」 broke into Res／et at 54, and widening the cell instead took 12 from the slider (2026-12-21).
static void FitOneLine(UDreamWidget* W)
{
	if(!W)return;
	if(UDreamText* T=TextOf(W)){T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::Ellipsis);T->SetBestFit(true);T->SetBestFitMinSize(8.f);}
	for(UDreamWidget* Child:W->GetChildren())FitOneLine(Child);
}

// The text a UMG control shows: its own (a text block) or the first text inside it (a button's label).
FString TextIn(UWidget* W)
{
	if(!W)return FString();
	if(auto* T=Cast<UTextBlock>(W))return T->GetText().ToString();
	if(auto* C=Cast<UContentWidget>(W))return TextIn(C->GetContent());
	if(auto* P=Cast<UPanelWidget>(W))for(int32 I=0;I<P->GetChildrenCount();++I){FString S=TextIn(P->GetChildAt(I));if(!S.IsEmpty())return S;}
	if(auto* U=Cast<UUserWidget>(W))return TextIn(U->GetRootWidget());
	return FString();
}
bool IsUmgShown(UWidget* W)
{
	if(!W)return false;const ESlateVisibility V=W->GetVisibility();
	return V!=ESlateVisibility::Collapsed&&V!=ESlateVisibility::Hidden;
}
// The UMG children a mirror shows: a panel's, or a user widget's root.
TArray<UWidget*> ChildrenOf(UWidget* W)
{
	TArray<UWidget*> Out;
	if(auto* P=Cast<UPanelWidget>(W))for(int32 I=0;I<P->GetChildrenCount();++I)Out.Add(P->GetChildAt(I));
	else if(auto* U=Cast<UUserWidget>(W)){if(U->GetRootWidget())Out.Add(U->GetRootWidget());}
	return Out;
}
float TextWidth(const FString& S,float PerChar){float W=0;for(TCHAR C:S)W+=C<128?PerChar*.55f:PerChar;return W;}
}
void OKNoteCameraChange(const FString& Who){OKReaderCameraWatch::NotedWho=Who;OKReaderCameraWatch::NotedFrame=GFrameCounter;}

// ------------------------------------------------------------------------------------------------- UOKDreamControl

void UOKDreamControl::NativeOnInitialized()
{
	Super::NativeOnInitialized();
	if(Button)Button->OnClicked.AddDynamic(this,&UOKDreamControl::HandleClicked);
	if(Header)Header->OnClicked.AddDynamic(this,&UOKDreamControl::HandleHeader);
	if(Slider)Slider->OnValueChanged.AddDynamic(this,&UOKDreamControl::HandleSlider);
	if(Toggle)Toggle->OnToggleChanged.AddDynamic(this,&UOKDreamControl::HandleToggle);
	if(Choice)Choice->OnSelectionChanged.AddDynamic(this,&UOKDreamControl::HandleChoice);
	if(Input)Input->OnTextCommitted.AddDynamic(this,&UOKDreamControl::HandleInputCommitted);
	if(Spin)Spin->OnValueCommitted.AddDynamic(this,&UOKDreamControl::HandleSpin);
	if(Radio)Radio->OnToggleChanged.AddDynamic(this,&UOKDreamControl::HandleRadio);
	if(List)List->OnSelectionChanged.AddDynamic(this,&UOKDreamControl::HandleList);
	// A check box's caption is part of the switch, as in the original editor and in UMG's CheckBox with content: a press on
	// the words flips it too, not only one on the 18px box (user, 2026-12-21). Every set's Toggle.dui puts the caption
	// beside the box as a text of its own, so it is made a hit target with a click of its own here, once for all sets.
	if(Toggle&&Label)
	{
		if(UDreamText* Caption=TextOf(Label))Caption->SetRaycastTarget(true);
		if(UUIEventTrigger* Trigger=Label->AddComponent<UUIEventTrigger>())
			Trigger->GetOnPointerClickEvent().AddWeakLambda(this,[this](UDreamPointerEventData*){FlipFromCaption();});
	}
}

void UOKDreamControl::FlipFromCaption()
{
	if(!Toggle||!Toggle->GetIsEnabled())return;
	if(auto* U=Cast<UCheckBox>(Source.Get()))if(!U->GetIsEnabled())return;
	const bool bOn=!Toggle->GetIsOn();
	{TGuardValue<bool> Guard(bPushing,true);Toggle->SetIsOn(bOn);}
	HandleToggle(bOn);
}

void UOKDreamControl::SetText(const FString& Text)
{
	if(Text==ShownText)return;ShownText=Text;
	if(auto* T=TextOf(Title?Title.Get():Label.Get()))T->SetText(FText::FromString(Text));
}

void UOKDreamControl::SetOpen(bool bNewOpen)
{
	bOpen=bNewOpen;if(Body)Body->SetShown(bOpen);
	if(auto* T=TextOf(Arrow))T->SetText(FText::FromString(bOpen?TEXT("▼"):TEXT("▶")));
}

// The frame round a tile that is the one in use -- the item the card has on, the card the wall has selected -- where
// the set asks for one (OKReaderUi::FStyle::SelectedFrame): 2px of its ink, and the tile's own hairline back when it
// is not the one (kept from the first call, so the .dui stays the one place that says what a quiet tile looks like).
// A set that leaves the colour transparent draws nothing here and keeps the mark in front of the caption alone.
//
// Face is a UDreamWidget, as every node field is: the element itself is its GetVisual() (declared as a
// UDreamRectBlock it is always null -- that compiles and draws nothing).
void UOKDreamControl::ShowChosen(bool bChosen)
{
	const FColor Frame=OKReaderUi::Active().Style.SelectedFrame;if(Frame.A==0||!Face)return;
	UDreamRectBlock* Rect=Cast<UDreamRectBlock>(Face->GetVisual());if(!Rect)return;
	if(!QuietFrame.IsSet())QuietFrame=TPair<float,FColor>(Rect->GetBorderWidth(),Rect->GetBorderColor());
	if(ShownChosen==(bChosen?1:0))return;
	ShownChosen=bChosen?1:0;
	Rect->SetBorderWidth(bChosen?2.f:QuietFrame->Key);
	Rect->SetBorderColor(bChosen?Frame:QuietFrame->Value);
}

void UOKDreamControl::ShowPicture(UTexture* Texture,const FString& Note)
{
	if(!OKReaderPicturesShown())Texture=nullptr;
	if(Picture&&(Texture!=ShownTexture.Get()||Picture->GetShown()!=(Texture!=nullptr)))
	{
		ShownTexture=Texture;
		if(auto* Image=Cast<UDreamImage>(Picture->GetVisual())){FDreamUIImageBrush Brush=Image->GetBrush();Brush.SetResourceObject(Texture);Image->SetBrush(Brush);}
		Picture->SetShown(Texture!=nullptr);
	}
	if(UOKDreamControl* Words=PictureNote.Get())
	{
		const FString Say=Texture?FString():Note;
		if(Words->FixedText!=Say){Words->FixedText=Say;Words->SetText(Say);}
		if(Words->GetShown()!=!Say.IsEmpty())Words->SetShown(!Say.IsEmpty());
	}
}

void UOKDreamControl::Sync()
{
	UWidget* S=Source.Get();
	if(!S)
	{
		if(Pull){TGuardValue<bool> Guard(bPushing,true);Pull(*this);}
		else if(!FixedText.IsEmpty())SetText(FixedText);
		return;
	}
	SetShown(IsUmgShown(S));
	// The search field only for a list long enough to need one (the lighting presets are OKMotionComboBoxes of a few
	// entries, and showed "搜尋動作" over them), and while it holds a filter.
	if(Companion.IsValid())
	{
		const UComboBoxString* Combo=Cast<UComboBoxString>(S);
		const bool bWant=GetShown()&&(!Combo||Combo->GetOptionCount()>=SearchMinOptions||!Filter.IsEmpty());
		if(Companion->GetShown()!=bWant)Companion->SetShown(bWant);
	}
	if(!GetShown())return;
	// Dimmed while it takes no input, for a set that asks for it (OKReaderUi::FStyle::DisabledDim).
	//
	// Whether it takes input is asked of the whole chain, not of the control alone: the reader hardly ever disables a
	// single widget -- it disables a panel (ShapePanel while appearance work runs) or the controller itself, and UMG
	// leaves each child's own flag true, so S->GetIsEnabled() says "fine" for every control on a frozen page. The walk
	// ends at the controller, which is a UUserWidget and so is not in GetParent()'s chain.
	//
	// This is the look only. IsOperable(), and with it what the game MCP reports and refuses, still asks the control's
	// own flag as it always has: widening that would change what ui_press and ok.ReaderScreen do during those windows,
	// which other sessions' scripts drive.
	if(const float Dim=OKReaderUi::Active().Style.DisabledDim;Dim<1.f)
	{
		bool bLive=true;
		for(UWidget* W=S;W&&bLive;W=W->GetParent())bLive=W->GetIsEnabled();
		if(bLive)if(UUserWidget* Owner=S->GetTypedOuter<UUserWidget>())bLive=Owner->GetIsEnabled();
		const float Want=bLive?1.f:Dim;
		if(!FMath::IsNearlyEqual(ShownDim,Want)){ShownDim=Want;SetRenderOpacity(Want);}
	}
	TGuardValue<bool> Guard(bPushing,true);
	if(auto* Drawer=Cast<UOKDrawerButton>(S))
	{
		SetText(FixedText.IsEmpty()?Drawer->Title:FixedText);
		if(Drawer->bOpen!=bOpen)SetOpen(Drawer->bOpen);
		return;
	}
	// A picture-picker tile: its thumbnail over its caption, the item the card has marked.
	if(auto* A=Cast<UOKAppearanceButton>(S))
	{
		SetText((A->bChosen?TEXT("▶ "):TEXT(""))+TextIn(A->Caption));
		if(Button)Button->SetIsEnabled(A->GetIsEnabled());
		ShowChosen(A->bChosen);
		UTexture* Texture=A->Thumbnail?Cast<UTexture>(A->Thumbnail->GetBrush().GetResourceObject()):nullptr;
		ShowPicture(Texture,TextIn(A->ThumbnailStatus));
		return;
	}
	if(Button)
	{
		SetText(FixedText.IsEmpty()?TextIn(S):FixedText);
		Button->SetIsEnabled(S->GetIsEnabled());
		if(const UOKPropertySwatch* SourceSwatch=Cast<UOKPropertySwatch>(S))
		{
			if(const UImage* Image=Cast<UImage>(SourceSwatch->GetContent()))
			{
				const FColor Colour=Image->GetBrush().TintColor.GetSpecifiedColor().ToFColor(true).WithAlpha(255);
				FDreamButtonStyle Style=Button->GetStyle();
				if(Style.Normal!=Colour)
				{
					Style.Normal=Colour;
					const FLinearColor Linear=FLinearColor::FromSRGBColor(Colour);
					Style.Hovered=FMath::Lerp(Linear,FLinearColor::White,.18f).ToFColor(true);
					Style.Pressed=FMath::Lerp(Linear,FLinearColor::Black,.18f).ToFColor(true);
					Button->SetStyle(Style);
				}
			}
		}
	}
	else if(Label&&!Toggle){SetText(TextIn(S));}
	if(auto* U=Cast<USlider>(S))if(Slider)
	{
		if(Slider->GetMinValue()!=U->GetMinValue())Slider->SetMinValue(U->GetMinValue());
		if(Slider->GetMaxValue()!=U->GetMaxValue())Slider->SetMaxValue(U->GetMaxValue());
		if(!FMath::IsNearlyEqual(Slider->GetValue(),U->GetValue(),1e-4f))Slider->SetValue(U->GetValue());
		Slider->SetIsEnabled(U->GetIsEnabled());
	}
	if(auto* U=Cast<UCheckBox>(S))if(Toggle)
	{
		SetText(TextIn(U));
		if(Toggle->GetIsOn()!=U->IsChecked())Toggle->SetIsOn(U->IsChecked());
		Toggle->SetIsEnabled(U->GetIsEnabled());
	}
	if(auto* U=Cast<UComboBoxString>(S))if(Choice)
	{
		// The chosen option on one line, cut with "..." (a long one wrapped to three lines over the next row).
		if(!bCaptionFitted&&Choice->CaptionNode)if(UDreamText* T=TextOf(Choice->CaptionNode)){T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::Ellipsis);bCaptionFitted=true;}
		// The options the filter keeps (all without one), each mapped to its UMG index. Built again when the filter, the
		// option count or (unfiltered) any option changed.
		const int32 Count=U->GetOptionCount();
		const int32 Selected=U->GetSelectedIndex();
		bool Same=ShownSourceCount==Count&&ShownFilter==Filter&&(Filter.IsEmpty()||ShownSelected==Selected);
		for(int32 I=0;Same&&Filter.IsEmpty()&&I<ShownOptions.Num();++I)Same=ShownOptions[I]==U->GetOptionAtIndex(I);
		if(!Same)
		{
			ShownSourceCount=Count;ShownFilter=Filter;ShownSelected=Selected;ShownOptions.Reset();OptionMap.Reset();
			if(Filter.IsEmpty())for(int32 I=0;I<Count;++I){ShownOptions.Add(U->GetOptionAtIndex(I));OptionMap.Add(I);}
			// The motion list searches its labels as its own popup does (names, ids, the display label; words ANDed).
			else if(auto* M=Cast<UOKMotionComboBox>(U))
			{
				M->SetSearchText(FText::FromString(Filter));
				for(const FString& O:M->GetFilteredOptions()){const int32 I=U->FindOptionIndex(O);if(I>=0){ShownOptions.Add(O);OptionMap.Add(I);}}
			}
			else for(int32 I=0;I<Count;++I)if(U->GetOptionAtIndex(I).Contains(Filter)){ShownOptions.Add(U->GetOptionAtIndex(I));OptionMap.Add(I);}
			// What is chosen stays shown: a filter that left it out (or matched nothing) blanked the drop-down, as if
			// the setting had been cleared (walkthrough C19, 2026-12-21: 「kk」 in the shadow-style search).
			if(!Filter.IsEmpty()&&Selected>=0&&Selected<Count&&!OptionMap.Contains(Selected)){ShownOptions.Insert(U->GetOptionAtIndex(Selected),0);OptionMap.Insert(Selected,0);}
			TArray<FText> Options;for(const FString& O:ShownOptions)Options.Add(FText::FromString(O));
			Choice->SetOptions(Options);
		}
		const int32 Index=OptionMap.IndexOfByKey(U->GetSelectedIndex());if(Choice->GetSelectedIndex()!=Index)Choice->SetSelectedIndex(Index);
		Choice->SetIsEnabled(U->GetIsEnabled());
	}
	if(Input)
	{
		FString Value;
		if(auto* U=Cast<UEditableTextBox>(S))Value=U->GetText().ToString();
		else if(auto* N=Cast<USpinBox>(S))Value=FString::SanitizeFloat(N->GetValue(),0);
		// Only what the controller changed: text typed here and not yet committed stays.
		if(Value!=ShownText){ShownText=Value;Input->SetText(Value);}
		Input->SetIsEnabled(S->GetIsEnabled());
	}
	if(auto* U=Cast<UImage>(S))if(Picture)
	{
		UTexture* Texture=OKReaderPicturesShown()?Cast<UTexture>(U->GetBrush().GetResourceObject()):nullptr;
		if(Texture!=ShownTexture.Get())
		{
			ShownTexture=Texture;
			if(auto* Image=Cast<UDreamImage>(Picture->GetVisual())){FDreamUIImageBrush Brush=Image->GetBrush();Brush.SetResourceObject(Texture);Image->SetBrush(Brush);}
		}
	}
}

void UOKDreamControl::HandleClicked()
{
	if(bPushing)return;
	if(auto* B=Cast<UButton>(Source.Get())){if(B->GetIsEnabled())B->OnClicked.Broadcast();}
	else if(OnPressed)OnPressed();
	if(auto* G=Source.IsValid()?Source->GetTypedOuter<UOKCharacterController>():nullptr)G->ApplyPendingEditorMods();
}
// ok.ReaderPictures 0: no picture tile or mirrored image draws its texture (a comparison run for the open GPU page
// fault, Docs/CARD_READER_DREAMGUI.md): the tiles and their captions stay, the pictures do not.
static TAutoConsoleVariable<int32> CVarReaderPictures(TEXT("ok.ReaderPictures"),1,TEXT("Pictures in the reader's DreamGUI screen (picker tiles, mirrored images, card list): 1 drawn (default), 0 none (for comparison runs)."));
bool OKReaderPicturesShown(){return CVarReaderPictures.GetValueOnGameThread()!=0;}

bool UOKDreamControl::IsOnScreen() const
{
	if(!GetWidgetActiveInHierarchy())return false;
	TArray<const UDreamWidget*> Up;
	for(const UDreamWidget* At=this;At;At=At->GetParent()){if(!At->GetShown())return false;Up.Add(At);}
	// A tab view keeps its other pages shown and only switches which one it draws: under one, the open page must be ours.
	for(const UDreamWidget* At:Up)if(const auto* View=Cast<UDreamTabView>(At))if(const UDreamWidget* Open=View->GetActivePage())if(!Up.Contains(Open))return false;
	return true;
}
// A control of the screen's own that a person operates (no UMG behind it): a mod page's value controls and buttons.
FString UOKDreamControl::BoundKind() const
{
	if(Source.IsValid())return FString();
	if(Push)
	{
		if(Slider||Spin)return TEXT("number");
		if(Toggle||Radio)return TEXT("bool");
		if(Choice||List)return TEXT("choice");
		if(Input)return TEXT("text");
	}
	if(Button&&OnPressed)return TEXT("button");
	// The screen's own fields and switches (設定 › 遊戲目錄 and 本機模型庫, the card searches, MakeOwnToggle): no UMG behind
	// them and no Push, but a person types or flips them all the same, so the game MCP lists and sets them too.
	if(Input)return TEXT("text");
	if(Toggle&&OnToggled)return TEXT("bool");
	return FString();
}
void UOKDreamControl::DescribeBound(FJsonObject& Out) const
{
	const FString Kind=BoundKind();Out.SetStringField(TEXT("kind"),Kind==TEXT("button")?TEXT("button"):Kind);
	Out.SetBoolField(TEXT("enabled"),GetIsEnabled());
	if(Slider){Out.SetNumberField(TEXT("value"),Slider->GetValue());Out.SetNumberField(TEXT("min"),Slider->GetMinValue());Out.SetNumberField(TEXT("max"),Slider->GetMaxValue());}
	else if(Spin){Out.SetNumberField(TEXT("value"),Spin->GetValue());Out.SetNumberField(TEXT("min"),Spin->GetMinValue());Out.SetNumberField(TEXT("max"),Spin->GetMaxValue());}
	else if(Radio)Out.SetBoolField(TEXT("value"),Radio->GetIsOn());
	else if(Toggle)Out.SetBoolField(TEXT("value"),Toggle->GetIsOn());
	else if(Choice||List)
	{
		const int32 I=Choice?Choice->GetSelectedIndex():List->GetSelectedIndex();
		Out.SetStringField(TEXT("value"),BoundOptions.IsValidIndex(I)?BoundOptions[I]:FString());
		TArray<TSharedPtr<FJsonValue>> Choices;for(const FString& O:BoundOptions)Choices.Add(MakeShared<FJsonValueString>(O));Out.SetArrayField(TEXT("choices"),Choices);
	}
	else if(Input)Out.SetStringField(TEXT("value"),Input->GetText());
}
bool UOKDreamControl::IsOperable() const
{
	UWidget* S=Source.Get();
	if(Header)return true;
	return S?S->GetIsEnabled():!Button||Button->GetIsEnabled();
}
bool UOKDreamControl::Press()
{
	if(!IsOnScreen())return false;
	if(Header){HandleHeader();return true;}
	// A bound control (a mod's): a toggle flips, a radio option is chosen.
	if(!Source.IsValid()&&Push&&GetIsEnabled())
	{
		if(Radio){HandleRadio(true);return true;}
		if(Toggle){HandleToggle(!Toggle->GetIsOn());return true;}
	}
	if(auto* U=Cast<UCheckBox>(Source.Get()))
	{
		if(!Toggle||!U->GetIsEnabled())return false;
		HandleToggle(!U->IsChecked());return true;
	}
	if(!Button||!Button->GetIsEnabled())return false;
	HandleClicked();return true;
}
bool UOKDreamControl::SetValue(const FString& Value,FString* OutNote)
{
	auto Fail=[OutNote](const FString& Why){if(OutNote)*OutNote=Why;return false;};
	if(!IsOnScreen())return Fail(TEXT("not shown now"));
	UWidget* S=Source.Get();
	// A control bound to a value elsewhere (a mod's): checked as its kind takes values, then handed on.
	if(!S&&Push)
	{
		if(!GetIsEnabled())return Fail(TEXT("disabled"));
		if(Slider||Spin)
		{
			if(!Value.IsNumeric())return Fail(TEXT("it takes a number"));
			const float V=FCString::Atof(*Value);
			const float Lo=Slider?Slider->GetMinValue():Spin->GetMinValue(),Hi=Slider?Slider->GetMaxValue():Spin->GetMaxValue();
			if(V<Lo-1e-4f||V>Hi+1e-4f)return Fail(FString::Printf(TEXT("out of range %g..%g"),Lo,Hi));
			return PushValue(Value,OutNote);
		}
		if(Toggle||Radio)
		{
			const FString L=Value.ToLower();
			const bool bOn=L==TEXT("1")||L==TEXT("on")||L==TEXT("true");
			if(!bOn&&L!=TEXT("0")&&L!=TEXT("off")&&L!=TEXT("false"))return Fail(TEXT("a toggle takes on/off/1/0"));
			if(Radio&&!bOn)return Fail(TEXT("a radio option is turned off by choosing another"));
			return PushValue(bOn?TEXT("1"):TEXT("0"),OutNote);
		}
		if(Choice||List)
		{
			int32 Index=BoundOptions.IndexOfByKey(Value);
			if(Index==INDEX_NONE&&Value.IsNumeric())Index=FCString::Atoi(*Value);
			if(!BoundOptions.IsValidIndex(Index))return Fail(TEXT("no option ")+Value+TEXT("; the choices: ")+OKChoiceList(BoundOptions));
			return PushValue(FString::FromInt(Index),OutNote);
		}
		if(Input)return PushValue(Value,OutNote);
		return Fail(TEXT("it takes no value"));
	}
	// The screen's own field (the card and outfit-card searches): no UMG control behind it, set as typed and committed.
	if(!S&&Input){Input->SetText(Value);Input->GetOnTextChangedEvent().Broadcast(Value);Input->GetOnTextCommittedEvent().Broadcast(Value);return true;}
	// The screen's own switch (MakeOwnToggle): flipped the way a click flips it.
	if(!S&&Toggle&&OnToggled)
	{
		const FString L=Value.ToLower();
		const bool bOn=L==TEXT("1")||L==TEXT("on")||L==TEXT("true");
		if(!bOn&&L!=TEXT("0")&&L!=TEXT("off")&&L!=TEXT("false"))return Fail(TEXT("a toggle takes on/off/1/0"));
		{TGuardValue<bool> Guard(bPushing,true);Toggle->SetIsOn(bOn);}
		HandleToggle(bOn);return true;
	}
	if(!S||!S->GetIsEnabled())return Fail(TEXT("no enabled control behind it"));
	if(auto* U=Cast<USlider>(S))
	{
		if(!Value.IsNumeric())return Fail(TEXT("a slider takes a number"));
		const float V=FCString::Atof(*Value);
		if(V<U->GetMinValue()-1e-4f||V>U->GetMaxValue()+1e-4f)return Fail(FString::Printf(TEXT("out of range %g..%g"),U->GetMinValue(),U->GetMaxValue()));
		HandleSlider(V);return true;
	}
	if(Cast<UCheckBox>(S))
	{
		const FString L=Value.ToLower();
		const bool bOn=L==TEXT("1")||L==TEXT("on")||L==TEXT("true");
		if(!bOn&&L!=TEXT("0")&&L!=TEXT("off")&&L!=TEXT("false"))return Fail(TEXT("a toggle takes on/off/1/0"));
		HandleToggle(bOn);return true;
	}
	if(auto* U=Cast<UComboBoxString>(S))
	{
		int32 Index=U->FindOptionIndex(Value);
		if(Index==INDEX_NONE&&Value.IsNumeric())Index=FCString::Atoi(*Value);
		if(Index<0||Index>=U->GetOptionCount())
		{
			TArray<FString> Options;for(int32 I=0;I<U->GetOptionCount();++I)Options.Add(U->GetOptionAtIndex(I));
			return Fail(TEXT("no option ")+Value+TEXT("; the choices: ")+OKChoiceList(Options));
		}
		const int32 ShownIndex=OptionMap.IsEmpty()?Index:OptionMap.IndexOfByKey(Index);
		if(ShownIndex==INDEX_NONE)return Fail(TEXT("option hidden by the filter: ")+Value);
		HandleChoice(ShownIndex);return true;
	}
	if(Cast<UEditableTextBox>(S)){HandleInputCommitted(Value);return true;}
	// A number box (顯示字級): a number in its range, committed as typed.
	if(auto* U=Cast<USpinBox>(S))
	{
		if(!Value.IsNumeric())return Fail(TEXT("a number box takes a number"));
		const float V=FCString::Atof(*Value);
		if(V<U->GetMinValue()-1e-4f||V>U->GetMaxValue()+1e-4f)return Fail(FString::Printf(TEXT("out of range %g..%g"),U->GetMinValue(),U->GetMaxValue()));
		HandleInputCommitted(Value);return true;
	}
	return Fail(TEXT("it takes no value"));
}
void UOKDreamControl::HandleHeader()
{
	if(auto* Drawer=Cast<UOKDrawerButton>(Source.Get())){Drawer->SetOpen(!Drawer->bOpen,true);SetOpen(Drawer->bOpen);}
	else SetOpen(!bOpen);
}
// The same steps as ui_set (OKGameControl SetValue): what a person's change on the UMG control would fire.
void UOKDreamControl::HandleSlider(float Value)
{
	if(bPushing)return;
	if(!Source.IsValid()&&Push){PushValue(FString::SanitizeFloat(Value,0),nullptr);return;}
	if(auto* U=Cast<USlider>(Source.Get())){U->SetValue(Value);U->OnValueChanged.Broadcast(Value);}
	if(auto* G=Source.IsValid()?Source->GetTypedOuter<UOKCharacterController>():nullptr)G->ApplyPendingEditorMods();
}
void UOKDreamControl::HandleSpin(float Value){if(!bPushing&&Push)PushValue(FString::SanitizeFloat(Value,0),nullptr);}
// A radio option: on is the choice (the group's others go off when the value comes back, Pull); a click on the one
// already on turns nothing off.
void UOKDreamControl::HandleRadio(bool bOn)
{
	if(bPushing||!Push)return;
	if(bOn)PushValue(TEXT("1"),nullptr);
	else{TGuardValue<bool> Guard(bPushing,true);Radio->SetIsOn(true);}
}
void UOKDreamControl::HandleList(int32 Index){if(!bPushing&&Push&&Index>=0)PushValue(FString::FromInt(Index),nullptr);}
bool UOKDreamControl::PushValue(const FString& Value,FString* OutNote)
{
	FString Why;
	const bool bOk=Push(Value,Why);
	if(!bOk)UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen: %s refused %s: %s"),*GetName(),*Value,*Why);
	if(OutNote&&!bOk)*OutNote=Why;
	// What the mod keeps now (it may have changed or refused the value): shown at once, not on the next frame.
	if(Pull){TGuardValue<bool> Guard(bPushing,true);Pull(*this);}
	return bOk;
}
void UOKDreamControl::HandleToggle(bool bOn)
{
	if(bPushing)return;
	// The screen's own toggle (no UMG source to mirror): its own handler is the whole behaviour.
	if(OnToggled){OnToggled(bOn);return;}
	if(!Source.IsValid()&&Push){PushValue(bOn?TEXT("1"):TEXT("0"),nullptr);return;}
	if(auto* U=Cast<UCheckBox>(Source.Get())){U->SetIsChecked(bOn);U->OnCheckStateChanged.Broadcast(bOn);}
	if(auto* G=Source.IsValid()?Source->GetTypedOuter<UOKCharacterController>():nullptr)G->ApplyPendingEditorMods();
}
void UOKDreamControl::HandleChoice(int32 Index)
{
	if(bPushing)return;
	if(!Source.IsValid()&&Push){if(Index>=0)PushValue(FString::FromInt(Index),nullptr);return;}
	if(OptionMap.IsValidIndex(Index))Index=OptionMap[Index];
	if(auto* U=Cast<UComboBoxString>(Source.Get()))if(Index>=0&&Index<U->GetOptionCount())
	{
		const FString Option=U->GetOptionAtIndex(Index);
		auto Changed=U->OnSelectionChanged;U->OnSelectionChanged.Clear();U->SetSelectedOption(Option);U->OnSelectionChanged=Changed;
		U->OnSelectionChanged.Broadcast(Option,ESelectInfo::OnMouseClick);
	}
	if(auto* G=Source.IsValid()?Source->GetTypedOuter<UOKCharacterController>():nullptr)G->ApplyPendingEditorMods();
}
void UOKDreamControl::HandleInputCommitted(const FString& Text)
{
	if(bPushing)return;
	if(!Source.IsValid()&&Push){PushValue(Text,nullptr);return;}
	if(auto* U=Cast<UEditableTextBox>(Source.Get()))
	{
		auto Changed=U->OnTextChanged;U->OnTextChanged.Clear();U->SetText(FText::FromString(Text));U->OnTextChanged=Changed;
		U->OnTextChanged.Broadcast(U->GetText());U->OnTextCommitted.Broadcast(U->GetText(),ETextCommit::OnEnter);
	}
	else if(auto* N=Cast<USpinBox>(Source.Get()))
	{
		if(!Text.IsNumeric())return;const float V=FCString::Atof(*Text);
		N->SetValue(V);N->OnValueChanged.Broadcast(N->GetValue());N->OnValueCommitted.Broadcast(N->GetValue(),ETextCommit::OnEnter);
	}
	ShownText.Reset();
	if(auto* G=Source.IsValid()?Source->GetTypedOuter<UOKCharacterController>():nullptr)G->ApplyPendingEditorMods();
}

// The interface's own update rate (DreamUI.UpdateRate, DreamUIManager_Tick.cpp), kept as the user's setting.
namespace OKReaderUIRate
{
	const TCHAR* Section=TEXT("OK.Reader");
	const TCHAR* Key=TEXT("UIUpdateRate");
	float Saved(){float Value=0.f;if(GConfig)GConfig->GetFloat(Section,Key,Value,GGameUserSettingsIni);return FMath::Max(0.f,Value);}
	void Apply(float Value){if(IConsoleVariable* Rate=IConsoleManager::Get().FindConsoleVariable(TEXT("DreamUI.UpdateRate")))Rate->Set(Value,ECVF_SetByGameSetting);}
	void Save(float Value){if(GConfig){GConfig->SetFloat(Section,Key,Value,GGameUserSettingsIni);GConfig->Flush(false,GGameUserSettingsIni);}Apply(Value);}
	// The page shows this, so it comes out of the text table and follows 設定 › 介面 › 語言 (reader.settings.rate_status*).
	FString Describe(float Value)
	{
		if(Value<=0.f)return OKReaderT(TEXT("reader.settings.rate_status_frame"));
		auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("count"),FMath::RoundToInt(Value));
		return OKReaderMsg(TEXT("reader.settings.rate_status"),Args);
	}
}

// ------------------------------------------------------------------------------------------------- UOKReaderScreen

UOKReaderScreen* UOKReaderScreen::Open(UOKCharacterController* Controller)
{
	if(!Controller)return nullptr;
	// A stage on a base cooked before DreamGUI has none of its global shaders (startup no longer requires them,
	// DreamUIShaderGate.h): drawing the screen there would fail on the GPU, so the reader says what to rebuild and
	// keeps its UMG controls instead of stopping.
	{
		FString Why;
		if(!DreamGUIGlobalShadersReady(&Why))
		{
			UE_LOG(LogTemp,Error,TEXT("ok.ReaderScreen: %s"),*Why);
			if(GEngine)GEngine->AddOnScreenDebugMessage(-1,600.f,FColor::Red,Why);
			return nullptr;
		}
	}
	const FString ScreenPath=ScreenAssetPath();
	UClass* Class=LoadClass<UOKReaderScreen>(nullptr,*ScreenPath);
	if(!Class){UE_LOG(LogTemp,Warning,TEXT("Reader screen %s missing: the reader keeps its UMG controls"),*ScreenPath);return nullptr;}
	// D3D12 moves textures to compact its texture pool (after a collection frees many, a card switch); with the reader's
	// DreamGUI screen up, a draw then sampled a moved texture's old place: a GPU page fault ("DefragFree: 1" on the
	// released texture in the D3D12 tracking log). 2026-11-19: eight rounds of card loads + source switches + obj gc with
	// the defrag off, none crashed; with it on, every run crashed in round 1-3. Which draw keeps the stale binding is not
	// found yet: the defrag stays off while the reader screen runs (the other modes keep it).
	// That and the serial render graph the launcher gives: ReaderRenderSettings.
	ReaderRenderSettings();
	// The interface's own update rate, as the user last chose it (設定 › 介面更新率).
	OKReaderUIRate::Apply(OKReaderUIRate::Saved());
	// Design pixels on a 1080-high screen, whatever the window.
	if(auto* Screens=UDreamScreenUISubsystem::Get(Controller->GetWorld()))if(UDreamCanvas* Canvas=Screens->GetScreenCanvas(Controller->GetOwningPlayer()))
	{
		Canvas->SetScaleMode(EDreamCanvasScaleMode::ScaleWithScreenSize);Canvas->SetReferenceResolution(FVector2D(1920,1080)/UiScaleOf(Controller));Canvas->SetMatchFromWidthToHeight(1.f);
	}
	// The reader's pages fill five slices of these two fonts' atlases in the ten seconds after its first card, each a frame of 50
	// to 150 ms, often under the first slider dragged (2026-12-23). They are made that large here, before anything is shown.
	for(const TCHAR* Font:{TEXT("/DreamGUI/DefaultFont_DistanceField.DefaultFont_DistanceField"),TEXT("/DreamGUI/DefaultFont_DistanceField_CJK.DefaultFont_DistanceField_CJK")})
		if(auto* Atlas=LoadObject<UDreamUIFontData_FreeTypeRender>(nullptr,Font))Atlas->ReserveAtlasSlices(6);
	GTabOnStyle.Reset();
	GTabOffStyle.Reset();
	GEntryStyle.Reset();
	auto* Screen=Cast<UOKReaderScreen>(UDreamUIBPLibrary::AddWidgetOfClassToViewport(Controller,Class,10));
	if(!Screen)return nullptr;
	Screen->Controller=Controller;GScreen=Screen;Screen->UiScale=UiScaleOf(Controller);
	// The panel widths and the bar over the view are the set's (OKReaderUi::FStyle): the .dui lays its own tree out, but
	// the C++ is what keeps the panels against the viewport and the 3D view between them.
	{
		const OKReaderUi::FStyle& Style=OKReaderUi::Active().Style;
		Screen->LeftWidth=Style.LeftWidth;Screen->RightWidth=Style.RightWidth;Screen->NoticeTop=Style.NoticeTop;
	}
	// The one-on-one and the studio collapse the controller's UMG layer, and with it its NativeTick, which is what ticks
	// this screen: nothing hid it, and it went on drawing under those modes (screenshots 2026-11-19) while press reported
	// its controls not shown. Its own ticker follows the controller instead (FollowController).
	FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Weak=TWeakObjectPtr<UOKReaderScreen>(Screen)](float)
	{
		UOKReaderScreen* Self=Weak.Get();if(!IsValid(Self))return false;
		Self->FollowController();return true;
	}));
	// The picker's 前往 設定 › 遊戲目錄 (shown when there is no game folder): the page switch waits for the next frame, as
	// the switch destroys the very button whose click asked for it.
	Controller->OnWantGameRootSettings=[Weak=TWeakObjectPtr<UOKReaderScreen>(Screen)]()
	{
		AsyncTask(ENamedThreads::GameThread,[Weak]()
		{
			UOKReaderScreen* Self=Weak.Get();if(!IsValid(Self))return;
						// a page is found by its own Name from pages.json, never by the word drawn on the rail
			for(int32 I=0;I<Self->Categories.Num();++I)if(Self->Categories[I].Name==TEXT("設定／介面"))	// OK_IDENTITY
			{
				const int32 Sub=Self->Categories[I].Groups.IndexOfByPredicate([](const FGroup& Each){return Each.Name==TEXT("遊戲目錄");});	// OK_IDENTITY: the sub-page's own Name
				Self->ShowCategory(I,FMath::Max(0,Sub));return;
			}
		});
	};
	if(auto* Screens=UDreamScreenUISubsystem::Get(Controller->GetWorld()))if(UDreamCanvas* Canvas=Screens->GetScreenCanvas(Controller->GetOwningPlayer()))
	{
		Canvas->SetScaleMode(EDreamCanvasScaleMode::ScaleWithScreenSize);Canvas->SetReferenceResolution(FVector2D(1920,1080)/UiScaleOf(Controller));Canvas->SetMatchFromWidthToHeight(1.f);
	}
	return Screen;
}

static FString SetWord(const FString& Set,const TCHAR* Suffix,const FString& Fallback);	// below, with the UI set page

bool UOKReaderScreen::SwitchTo(const FString& Name,FString& OutNote)
{
	const OKReaderUi::FSet* Wanted=OKReaderUi::Find(Name);
	if(!Wanted)
	{
		FString Names;for(const OKReaderUi::FSet& Each:OKReaderUi::Sets())Names+=(Names.IsEmpty()?TEXT(""):TEXT(", "))+Each.Name;
		OutNote=OKReaderMsg(TEXT("reader.chrome.uiset_unknown"),OKReaderArgs(TEXT("name"),Name,TEXT("names"),Names));return false;
	}
	UOKReaderScreen* Up=GScreen.Get();
	// The controller is the model under every set, and it outlives the screens: with the legacy set up there is no
	// screen to ask, so it is found the way the rest of the project finds it.
	UOKCharacterController* G=Up?Up->GetController():nullptr;
	if(!G)for(TObjectIterator<UOKCharacterController> It;It;++It)if(IsValid(*It)&&It->GetWorld()){G=*It;break;}
	if(!G){OutNote=OKReaderT(TEXT("reader.chrome.reader_not_up"));return false;}
	if(Wanted->Name==OKReaderUi::ActiveName()&&((Up!=nullptr)!=Wanted->IsLegacy()))
	{
		G->RefreshReaderSwitch();
		OutNote=OKReaderMsg(TEXT("reader.chrome.uiset_already"),OKReaderArgs(TEXT("name"),SetWord(Wanted->Name,TEXT(""),Wanted->Label)));OKReaderUi::Save(Wanted->Name);return true;
	}
	// Building the other set's screen is a page build per tab plus the card tiles: over half a second on a full folder,
	// so it says what it is doing (Docs/READER_BUSY_PROGRESS.md).
	OKBusy::FScope Busy(OKReaderMsg(TEXT("reader.chrome.switching_ui"),OKReaderArgs(TEXT("name"),SetWord(Wanted->Name,TEXT(""),Wanted->Label))));
	if(Up)
	{
		// Decodes on worker threads stop reporting to a screen that is going away, and its tiles let go of the pictures.
		Up->ClearCardTiles();
		Up->RestoreMakerPreviewDisplay();
		G->AdoptReaderScreen(nullptr);
		Up->RemoveFromParent();
		GScreen.Reset();
	}
	else G->AdoptReaderScreen(nullptr);
	OKReaderUi::Use(Wanted->Name);
	// The KK / KKS sets may show the original's words (原文) and the others never do: the words' language moves with the
	// set, before the new screen is built, so it is built in it and the controller's own controls follow.
	if(OKReaderSetMakerSetShown(Wanted->Style.bMakerLayout))OKReaderPageItems::WordsChanged();
	G->SyncBoneSliders();
	OKReaderUi::Save(Wanted->Name);
	if(Wanted->IsLegacy())
	{
		// Detaching DreamGUI refreshed the dropdown while the outgoing set was still active.
		G->RefreshReaderSwitch();
		OutNote=OKReaderMsg(TEXT("reader.chrome.uiset_switched"),OKReaderArgs(TEXT("name"),SetWord(Wanted->Name,TEXT(""),Wanted->Label)));
		return true;
	}
	UOKReaderScreen* Opened=UOKReaderScreen::Open(G);
	G->AdoptReaderScreen(Opened);
	if(!Opened)
	{
		OutNote=OKReaderMsg(TEXT("reader.chrome.uiset_open_failed"),OKReaderArgs(TEXT("name"),SetWord(Wanted->Name,TEXT(""),Wanted->Label),TEXT("content"),Wanted->Content));
		return false;
	}
	OutNote=OKReaderMsg(TEXT("reader.chrome.uiset_switched"),OKReaderArgs(TEXT("name"),SetWord(Wanted->Name,TEXT(""),Wanted->Label)));
	return true;
}

void UOKReaderScreen::NativeOnInitialized()
{
	Super::NativeOnInitialized();
	// Off-centre projection for the sets that centre her in the open view (FStyle::bCenterInView; inert for the others).
	if(UWorld* World=GetWorld())UOKViewCenterModifier::Install(World->GetFirstPlayerController());
	// The maker preview's background picture is a plane held in front of the camera, so it is placed from the camera of the
	// frame being drawn: after the world's tick, where the camera has been updated (LevelTick: UpdateCameraManager before
	// TG_PostUpdateWork) and before the scene is sent to render. Placed from this widget's tick -- Slate's, after the scene
	// went -- it stood where the camera was the frame before, and shook while a left drag turned the view (user, 2026-12-21).
	FWorldDelegates::OnWorldPostActorTick.AddWeakLambda(this,[this](UWorld* World,ELevelTick,float)
	{
		if(World&&World==GetWorld()&&OKReaderUi::Active().Style.bMakerLayout&&Controller.IsValid()&&GetShown())PlaceMakerBackground();
	});
	if(OKReaderUi::Active().Style.bMakerLayout&&SubMenuHost&&LeftScroll)
	{
		MakerSubMenu=Cast<UDreamScrollBox>(UDreamUIBPLibrary::CreateDreamWidgetOfClass(this,UDreamScrollBox::StaticClass()));
		if(MakerSubMenu)
		{
			MakerSubMenu->SetDisplayName(TEXT("MakerSubMenu"));
			MakerSubMenu->SetSizeDelta(FVector2D::ZeroVector);
			AddToHost(SubMenuHost,MakerSubMenu,true);
			if(auto* Slot=MakerSubMenu->GetPanelSlot())Slot->SetVerticalAlignment(EDreamPanelVerticalAlignment::Fill);
			MakerSubMenu->SetStyleSource(EDreamUIStyleSource::Inline);
			MakerSubMenu->SetStyle(LeftScroll->GetStyle());
		}
	}
	if(BackToLauncher)BackToLauncher->OnClicked.AddDynamic(this,&UOKReaderScreen::HandleBackToLauncher);
	if(Tab0)Tab0->OnClicked.AddDynamic(this,&UOKReaderScreen::HandleTab0);
	if(Tab1)Tab1->OnClicked.AddDynamic(this,&UOKReaderScreen::HandleTab1);
	if(Tab2)Tab2->OnClicked.AddDynamic(this,&UOKReaderScreen::HandleTab2);
	if(Tab3)Tab3->OnClicked.AddDynamic(this,&UOKReaderScreen::HandleTab3);
	SetupEditorShell();
	RefreshChromeLabels();
}

// The words written into the UI set's .dui: the four tabs, the back button and the plugin heading.
UOKDreamControl* UOKReaderScreen::OwnLabel(const TCHAR* Id,UOKDreamControl* Made)
{
	if(Made)OwnLabels.Add(TPair<FString,TWeakObjectPtr<UOKDreamControl>>(Id,Made));
	return Made;
}

void UOKReaderScreen::RefreshChromeLabels()
{
	for(const TPair<FString,TWeakObjectPtr<UOKDreamControl>>& Each:OwnLabels)
		if(UOKDreamControl* C=Each.Value.Get()){C->FixedText=OKReaderT(*Each.Key);C->SetText(C->FixedText);}
	for(const TPair<TWeakObjectPtr<UEditableTextBox>,TWeakObjectPtr<UOKDreamControl>>& Each:MirroredHints)
		if(UEditableTextBox* Box=Each.Key.Get())if(UOKDreamControl* C=Each.Value.Get())if(C->Input)C->Input->SetPlaceholder(Box->GetHintText());
	for(const TPair<FString,TWeakObjectPtr<UOKDreamControl>>& Each:OwnPlaceholders)
		if(UOKDreamControl* C=Each.Value.Get())if(C->Input)C->Input->SetPlaceholder(FText::FromString(OKReaderT(*Each.Key)));
	auto Say=[](UDreamWidget* W,const TCHAR* Id)
	{
		if(!W)return;
		if(UDreamText* T=Cast<UDreamText>(W->GetVisual()))T->SetText(FText::FromString(OKReaderT(Id)));
	};
	Say(BackLabel,TEXT("reader.chrome.back"));
	Say(Tab0Label,TEXT("reader.chrome.tab_edit"));
	Say(Tab1Label,TEXT("reader.chrome.tab_cards"));
	Say(Tab2Label,TEXT("reader.chrome.tab_clothes"));
	Say(Tab3Label,TEXT("reader.chrome.tab_settings"));
	// PluginTitle is left to its .dui: written from here the CjkOverline heading keeps the width it was
	// measured at and clips to one glyph. It needs the dui side to re-measure; not in this batch.
	RefreshEditorShellLabels();
	RefreshMakerBackgroundLabels();
}

void UOKReaderScreen::HandleBackToLauncher()
{
	// No separate launcher program: the card wall is where a card is picked and opened.
	if(auto* G=Controller.Get())if(G->bModelLayout)G->OnBackToGallery();
	ShowTab(1);
}
void UOKReaderScreen::HandleTab0(){ShowTab(0);}
void UOKReaderScreen::HandleTab1(){ShowTab(1);}
void UOKReaderScreen::HandleTab2(){ShowTab(2);}
void UOKReaderScreen::HandleTab3(){ShowTab(3);}

UOKDreamControl* UOKReaderScreen::MakeControl(const TCHAR* Kind,UDreamWidget* Into)
{
	const FString& Content=OKReaderUi::Active().Content;
	UClass* Class=LoadClass<UOKDreamControl>(nullptr,*FString::Printf(TEXT("/Game/UI/%s/Controls/WBP_OK%s.WBP_OK%s_C"),*Content,Kind,Kind));
	if(!Class){UE_LOG(LogTemp,Warning,TEXT("Reader control %s/WBP_OK%s missing"),*Content,Kind);return nullptr;}
	auto* C=Cast<UOKDreamControl>(UDreamUIBPLibrary::CreateDreamWidgetOfClass(this,Class));
	if(!C)return nullptr;
	// The .dui gives its root the control's natural size: the control takes that size and its root fills it, so a panel that
	// stretches the control stretches what is drawn.
	float Height=0;
	if(UDreamWidget* Root=C->GetWidgetTree()?C->GetWidgetTree()->GetRootWidget():nullptr)
	{
		const FVector2D Natural=Root->GetSizeDelta();C->SetSizeDelta(Natural);Height=Natural.Y;
		Root->SetAnchorMin(FVector2D(0,0));Root->SetAnchorMax(FVector2D(1,1));Root->SetAnchoredPosition(FVector2D::ZeroVector);Root->SetSizeDelta(FVector2D::ZeroVector);
	}
	if(Into)AddToHost(Into,C,false);
	// Its height is the designed one: a slider measures itself 100 high and stretched every row to that.
	if(Height>0)if(UDreamPanelSlot* Slot=C->GetPanelSlot()){Slot->SetMinDesiredSize(FVector2D(0,Height));Slot->SetMaxDesiredSize(FVector2D(0,Height));}
	Controls.Add(C);return C;
}

FString UOKReaderScreen::PageText(const FString& Name,const FString& NameId)
{
	if(NameId.IsEmpty())return Name;
	const FString Text=OKReaderT(NameId);
	return Text==NameId?Name:Text;	// a missing id shows the page's own name, not the id (OKReaderT logs it)
}

UOKDreamControl* UOKReaderScreen::MakeOwnButton(UDreamWidget* Into,const FString& Text,TFunction<void()> Press)
{
	UOKDreamControl* C=MakeControl(TEXT("Button"),Into);if(!C)return nullptr;
	C->FixedText=Text;C->OnPressed=MoveTemp(Press);C->SetText(Text);
	C->SetWidth(FMath::Max(64.f,TextWidth(Text,20.f)+36.f));
	return C;
}

UOKDreamControl* UOKReaderScreen::MakeOwnToggle(UDreamWidget* Into,const FString& Text,bool bOn,TFunction<void(bool)> Switched)
{
	UOKDreamControl* C=MakeControl(TEXT("Toggle"),Into);if(!C)return nullptr;
	C->FixedText=Text;C->SetText(Text);
	// The current value is shown BEFORE the handler exists, so being told its state cannot look like the person
	// switching it (there is nothing to call yet, and the mirror path finds no source).
	if(C->Toggle)C->Toggle->SetIsOn(bOn);
	C->OnToggled=MoveTemp(Switched);
	C->SetWidth(FMath::Max(80.f,TextWidth(Text,18.f)+56.f));
	return C;
}

// A row whose buttons move to the next line when they do not fit the panel's width. Every label on this screen comes
// out of the text table now, so a word's width changes with the language: English "Choose the card folder" is wider
// than 選擇人物卡目錄 and used to be cut off by the left panel's edge (2026-11-28). A row that wraps costs nothing
// where the labels do fit -- it draws exactly as the horizontal row did.
UDreamWidget* UOKReaderScreen::MakeWrapPanel(UDreamWidget* Into,float Spacing)
{
	UDreamWidget* W=UDreamUIBPLibrary::ConstructWidget(this,TEXT("Row"),nullptr);
	if(!W)return nullptr;
	if(auto* L=W->CreateNewLayoutContainer<UDreamLayoutContainerWrapBox>())L->SetSpacing(FVector2D(Spacing,Spacing));
	W->SetSizeDelta(FVector2D::ZeroVector);
	if(Into)AddToHost(Into,W,false);
	return W;
}

UDreamWidget* UOKReaderScreen::MakePanel(UDreamWidget* Into,bool bHorizontal,float Spacing)
{
	UDreamWidget* W=UDreamUIBPLibrary::ConstructWidget(this,bHorizontal?TEXT("Row"):TEXT("Column"),nullptr);
	if(!W)return nullptr;
	// A panel is a widget with a layout container (CreateNewLayoutContainer, not AddComponent: a container is no behaviour).
	if(bHorizontal){if(auto* L=W->CreateNewLayoutContainer<UDreamLayoutContainerHorizontalBox>())L->SetSpacing(Spacing);}
	else if(auto* L=W->CreateNewLayoutContainer<UDreamLayoutContainerVerticalBox>())L->SetSpacing(Spacing);
	// No size of its own: a panel left at the default 100 x 100 kept rows 100 high whatever they held.
	W->SetSizeDelta(FVector2D::ZeroVector);
	if(Into)AddToHost(Into,W,false);
	return W;
}

UOKReaderScreen* UOKReaderScreen::Shown(){UOKReaderScreen* S=GScreen.Get();return IsValid(S)?S:nullptr;}
TArray<UOKDreamControl*> UOKReaderScreen::BoundControls() const
{
	TArray<UOKDreamControl*> Out;
	for(UOKDreamControl* C:Controls)if(IsValid(C)&&!C->BoundKind().IsEmpty()&&C->IsOnScreen())Out.Add(C);
	// The second-level menu (設定 › 遊戲目錄／光影／…, 臉 › 臉型／下巴／…) is kept out of Controls, but a person presses it
	// like any button: listed too, or ui_press could not reach a page under it.
	for(UOKDreamControl* C:SubButtons)if(IsValid(C)&&!C->BoundKind().IsEmpty()&&C->IsOnScreen())Out.AddUnique(C);
	return Out;
}

void UOKReaderScreen::AddToHost(UDreamWidget* Host,UDreamWidget* Child,bool bFill)
{
	if(!Host||!Child)return;
	if(auto* Scroll=Cast<UDreamScrollBox>(Host)){Scroll->AddContent(Child);return;}
	if(UDreamPanelSlot* Slot=Host->AddChild(Child))
	{
		Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Fill);
		Slot->SetVerticalAlignment(EDreamPanelVerticalAlignment::Center);
		if(bFill)Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
	}
}

// A path of "" is "no picture", this one "asked for".
static const TCHAR* const KindPictureAsked=TEXT("?");

void UOKReaderScreen::LoadMakerFaceThumbs(const TArray<FString>& Targets)
{
	UOKCharacterController* Owner=Controller.Get();
	if(!Owner||!Owner->bModelLayout||Owner->bAppearanceBusy)return;
	const FString Root=Owner->OpenedGameRoot.IsEmpty()?Owner->AppearanceRoot:Owner->OpenedGameRoot;
	if(Root.IsEmpty())return;
	if(MakerFaceThumbRoot!=Root)
	{
		MakerFaceThumbRoot=Root;
		MakerFaceThumbPaths.Reset();
	}
	TArray<TSharedPtr<FJsonValue>> Keys;
	TArray<FString> Asked;
	for(const FString& Target:Targets)
	{
		const FString Key=Owner->AppearanceSelectedKeys.FindRef(Target);
		if(Key.IsEmpty()||MakerFaceThumbPaths.Contains(Key))continue;
		MakerFaceThumbPaths.Add(Key,KindPictureAsked);
		Asked.Add(Key);
		Keys.Add(MakeShared<FJsonValueString>(Key));
	}
	if(Keys.IsEmpty())return;
	auto Request=MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("action"),TEXT("thumbnails"));
	Request->SetStringField(TEXT("thumbnail_game_root"),Root);
	Request->SetArrayField(TEXT("keys"),Keys);
	Owner->RunAppearanceRequest(Request,[Weak=TWeakObjectPtr<UOKReaderScreen>(this),Root,Asked](UOKCharacterController*,TSharedPtr<FJsonObject> Result,const FString& Error)
	{
		if(!Weak.IsValid()||Weak->MakerFaceThumbRoot!=Root)return;
		// A key the answer leaves out (or no answer at all) has no picture: asked once, not at every sync.
		for(const FString& Key:Asked)Weak->MakerFaceThumbPaths.Add(Key,FString());
		if(!Result){UE_LOG(LogTemp,Warning,TEXT("OK reader kind pictures: %s"),*Error);return;}
		for(const TSharedPtr<FJsonValue>& Thumb:Result->GetArrayField(TEXT("thumbnails")))
			if(const TSharedPtr<FJsonObject> Row=Thumb->AsObject())
			{
				FString Path;Row->TryGetStringField(TEXT("path"),Path);
				Weak->MakerFaceThumbPaths.Add(Row->GetStringField(TEXT("key")),Path);
			}
	},nullptr,true);	// no bar: the frame says it is reading
}

void UOKReaderScreen::AddPictureNote(UOKDreamControl* Tile)
{
	UDreamWidget* Root=Tile&&Tile->Picture?Tile->Picture->GetParent():nullptr;
	if(!Root)return;
	UOKDreamControl* Note=MakeControl(TEXT("Label"),Root);
	if(!Note)return;
	const UDreamPanelSlot* At=Tile->Picture->GetPanelSlot();
	const float Side=At?At->MinDesiredSize.X:78.f;
	if(UDreamPanelSlot* Slot=Note->GetPanelSlot())
	{
		Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Center);
		Slot->SetVerticalAlignment(EDreamPanelVerticalAlignment::Top);
		Slot->SetPadding(FMargin(0.f,At?At->Padding.Top:3.f,0.f,0.f));
		Slot->SetMinDesiredSize(FVector2D(Side,Side));Slot->SetMaxDesiredSize(FVector2D(Side,Side));
	}
	if(UDreamText* Text=Note->Label?Cast<UDreamText>(Note->Label->GetVisual()):nullptr)
	{
		Text->SetAutoWrapText(true);
		Text->SetParagraphHorizontalAlignment(EDreamUITextParagraphHorizontalAlign::Center);
		Text->SetParagraphVerticalAlignment(EDreamUITextParagraphVerticalAlign::Middle);
		Text->SetFontSize(12.f);
	}
	Note->SetShown(false);
	Tile->PictureNote=Note;
}

UOKDreamControl* UOKReaderScreen::MakeKindPreview(UDreamWidget* Into,TFunction<FString()> TargetNow,TFunction<void()> Press)
{
	// The picker's own tile without its caption: the same plate, and the whole of it takes the click.
	UOKDreamControl* Frame=MakeControl(TEXT("PickTile"),Into);
	if(!Frame)return nullptr;
	constexpr float Side=60.f,Inside=52.f;
	Frame->SetSizeDelta(FVector2D(Side,Side));
	if(UDreamPanelSlot* Slot=Frame->GetPanelSlot())
	{
		Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Left);
		Slot->SetMinDesiredSize(FVector2D(Side,Side));Slot->SetMaxDesiredSize(FVector2D(Side,Side));
	}
	if(UDreamPanelSlot* Slot=Frame->Picture?Frame->Picture->GetPanelSlot():nullptr)
	{
		Slot->SetPadding(FMargin((Side-Inside)*.5f,(Side-Inside)*.5f,(Side-Inside)*.5f,0.f));
		Slot->SetMinDesiredSize(FVector2D(Inside,Inside));Slot->SetMaxDesiredSize(FVector2D(Inside,Inside));
		Frame->Picture->SetShown(false);
	}
	if(Frame->Label)Frame->Label->SetShown(false);
	AddPictureNote(Frame);
	Frame->OnPressed=MoveTemp(Press);
	const auto Shown=MakeShared<FString>(TEXT("-"));
	Frame->Pull=[Weak=TWeakObjectPtr<UOKReaderScreen>(this),TargetNow=MoveTemp(TargetNow),Shown](UOKDreamControl& Tile)
	{
		UOKReaderScreen* Screen=Weak.Get();
		UOKCharacterController* Owner=Screen?Screen->Controller.Get():nullptr;
		if(!Owner)return;
		const FString Target=TargetNow(),Key=Owner->ShownAppearanceKey(Target);
		if(!Key.IsEmpty()&&Key!=Owner->AppearanceSelectedKeys.FindRef(Target))
		{
			// Just pressed and not on her yet: the picture its tile already has.
			const FString Want=TEXT("pressed|")+Key;
			if(*Shown==Want)return;
			const TObjectPtr<UOKAppearanceButton>* Pressed=Owner->AppearanceButtons.FindByPredicate([&](const auto& B){return B&&B->ItemKey==Key;});
			UTexture* Texture=Pressed&&(*Pressed)->Thumbnail?Cast<UTexture>((*Pressed)->Thumbnail->GetBrush().GetResourceObject()):nullptr;
			*Shown=Want;
			Tile.ShowPicture(Texture,OKReaderT(TEXT("reader.appearance.no_thumb")));
			return;
		}
		if(!Key.IsEmpty())Screen->LoadMakerFaceThumbs({Target});
		const FString* Path=Key.IsEmpty()?nullptr:Screen->MakerFaceThumbPaths.Find(Key);
		// The texture is asked of the cache only when what is shown changes: this runs at every sync.
		const FString Want=Key+TEXT("|")+(Path?*Path:FString(TEXT("-")))+(OKReaderPicturesShown()?TEXT("|1"):TEXT("|0"));
		if(*Shown==Want)return;
		*Shown=Want;
		const bool bAsked=!Key.IsEmpty()&&(!Path||*Path==KindPictureAsked);
		UTexture2D* Texture=Path&&!bAsked?Owner->EyeOverlayThumb(*Path):nullptr;
		Tile.ShowPicture(Texture,Key.IsEmpty()?FString():OKReaderT(bAsked?TEXT("reader.appearance.thumb_loading"):TEXT("reader.appearance.no_thumb")));
	};
	Frame->PullNow();
	return Frame;
}

FString UOKReaderScreen::DescribePictures() const
{
	int32 Pictures=0,None=0,Reading=0,Blank=0;
	FString Frames;
	const FString NoPicture=OKReaderT(TEXT("reader.appearance.no_thumb"));
	for(const auto& C:Controls)
	{
		if(!IsValid(C)||!C->PictureNote.IsValid()||!C->GetParent()||!C->GetShown())continue;
		const bool bPicture=C->Picture&&C->Picture->GetShown();
		const FString Note=C->PictureNote->GetShown()?C->PictureNote->FixedText:FString();
		if(C->Source.IsValid()){++(bPicture?Pictures:Note==NoPicture?None:Note.IsEmpty()?Blank:Reading);continue;}
		Frames+=FString::Printf(TEXT("\nframe %s picture=%d note=%s"),*C->PathName,bPicture,*Note);
	}
	return FString::Printf(TEXT("tiles picture=%d none=%d reading=%d blank=%d"),Pictures,None,Reading,Blank)+Frames;
}

FString UOKReaderScreen::KindCaption(const FString& Label,const FString& Target) const
{
	UOKCharacterController* Owner=Controller.Get();
	if(!Owner)return Label;
	FString Name,Item;
	if(const auto Current=Owner->AppearanceCurrent.FindRef(Target))
	{
		Current->TryGetStringField(TEXT("name"),Name);
		Current->TryGetStringField(TEXT("item"),Item);
	}
	// Chosen since the catalogue was read: AppearanceCurrent still names what the card had before.
	if(const FString Chosen=Owner->ShownAppearanceKey(Target);Chosen!=Item&&(!Chosen.IsEmpty()||Owner->AppearanceSelectedKeys.Contains(Target)))
	{
		Name.Reset();
		if(!Chosen.IsEmpty())
			for(const TSharedPtr<FJsonObject>& Row:Owner->AppearanceItems)
				if(Row->GetStringField(TEXT("key"))==Chosen){Row->GetObjectField(TEXT("entry"))->TryGetStringField(TEXT("name"),Name);break;}
	}
	return Name.IsEmpty()?Label:Label+TEXT(" — ")+Name;
}

UOKDreamControl* UOKReaderScreen::MakeKindRow(UDreamWidget* Page,const FString& Target,const FString& Label,TFunction<void()> Press)
{
	UDreamWidget* Row=MakePanel(Page,true,4.f);
	if(!Row)return nullptr;
	if(UOKDreamControl* Frame=MakeKindPreview(Row,[Target](){return Target;},Press))Frame->PathName=TEXT("maker.preview.")+Target;
	UOKDreamControl* Button=MakeOwnButton(Row,KindCaption(Label,Target),MoveTemp(Press));
	if(!Button)return nullptr;
	if(auto* Slot=Button->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
	// The name goes with the picture: both name the pressed item at once, not when she has it.
	const auto Named=MakeShared<FString>(Controller.IsValid()?Controller->ShownAppearanceKey(Target):FString());
	Button->Pull=[Weak=TWeakObjectPtr<UOKReaderScreen>(this),Target,Label,Named](UOKDreamControl& Row)
	{
		const UOKReaderScreen* Screen=Weak.Get();
		UOKCharacterController* Owner=Screen?Screen->Controller.Get():nullptr;
		if(!Owner)return;
		const FString Key=Owner->ShownAppearanceKey(Target);
		if(*Named==Key)return;
		*Named=Key;
		Row.FixedText=Screen->KindCaption(Label,Target);
		if(Screen->KindWindow&&Screen->KindWindow->GetShown()&&Screen->Controller->AppearanceTargetKey==Target)
			if(UDreamText* Title=Screen->KindTitle?Cast<UDreamText>(Screen->KindTitle->GetVisual()):nullptr)Title->SetText(FText::FromString(Row.FixedText));
		Row.SetText(Row.FixedText);
	};
	return Button;
}

// Whether a UMG widget sits in the property editor (配件／屬性).
bool UOKReaderScreen::InPropertyPanel(UWidget* W) const
{
	const UOKCharacterController* G=Controller.Get();
	UWidget* Panel=G?G->PropertyPanel.Get():nullptr;
	for(UWidget* At=W;At&&Panel;At=At->GetParent())if(At==Panel)return true;
	return false;
}

// A row's caption: the first child of a row of several, a text followed by a value control (a slider, drop-down, field
// or tick box, maybe in a size box).
bool UOKReaderScreen::IsRowCaption(UWidget* W)
{
	UWidget* Cell=W;UPanelWidget* Row=W?W->GetParent():nullptr;
	if(Row&&Row->IsA<USizeBox>()&&Row->GetChildrenCount()==1){Cell=Row;Row=Row->GetParent();}
	if(!Row||!Row->IsA<UHorizontalBox>()||Row->GetChildIndex(Cell)!=0||Row->GetChildrenCount()<2)return false;
	UWidget* Next=Row->GetChildAt(1);
	if(auto* Size=Cast<USizeBox>(Next);Size&&Size->GetChildrenCount()==1)Next=Size->GetChildAt(0);
	return Next&&(Next->IsA<USlider>()||Next->IsA<UComboBoxString>()||Next->IsA<UEditableTextBox>()||Next->IsA<USpinBox>()||Next->IsA<UCheckBox>());
}

// The name column's width: one rule for every page, a share of the page between the rail and the panel's edge.
float UOKReaderScreen::CaptionWidth() const
{
	if(const float Fixed=OKReaderUi::Active().Style.CaptionWidth;Fixed>0.f)return Fixed;
	return FMath::RoundToFloat(FMath::Clamp((LeftWidth-204.f)*0.32f,110.f,240.f));
}

// One UMG widget, and everything under it, as DreamGUI controls under Parent. bInRow: Parent lays out across.
// A row of three or more buttons and nothing else (匯出這套服裝 / 穿上 OK 服裝 / 轉換服裝) at their natural widths ran past
// the column's right edge: such a row shares the width equally, each label on one line, shrunk when long.
static void FitButtonRow(UDreamWidget* Target)
{
	const TArray<UDreamWidget*> Row(Target->GetChildren());
	int32 Buttons=0;
	for(UDreamWidget* Child:Row){const UOKDreamControl* C=Cast<UOKDreamControl>(Child);if(!C||!C->Button)return;if(C->GetShown())++Buttons;}
	if(Buttons<3)return;
	for(UDreamWidget* Child:Row)
	{
		Child->SetWidth(0);
		if(auto* Slot=Child->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
		if(UDreamText* T=TextOf(Cast<UOKDreamControl>(Child)->Label)){T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::HorizontalOverflow);T->SetBestFit(true);T->SetBestFitMinSize(12.f);}
	}
}

// The first text down a row, for its group heading: the caption is the row's first text block, sometimes inside a size
// box or a box of its own.
static FString OKFirstText(UWidget* W,int32 Depth)
{
	if(const auto* T=Cast<UTextBlock>(W))return T->GetText().ToString();
	if(Depth<=0)return FString();
	if(const auto* P=Cast<UPanelWidget>(W))
		for(int32 I=0;I<P->GetChildrenCount();++I)
			if(const FString S=OKFirstText(P->GetChildAt(I),Depth-1);!S.IsEmpty())return S;
	return FString();
}

// A row's group: the name before the first ／ in its caption (物理／飾品 1 -> 物理), empty when the caption has none or
// the name is too long to be one (a caption that happens to contain a slash). OKReaderUi::FStyle::bGroupHeadings.
static FString OKRowGroup(UWidget* Row)
{
	const FString Caption=OKFirstText(Row,3);int32 At=INDEX_NONE;
	if(!Caption.FindChar(TCHAR(0xFF0F),At))return FString();	// ／, the full-width slash the captions use
	const FString Name=Caption.Left(At).TrimStartAndEnd();
	return Name.Len()>=1&&Name.Len()<=6?Name:FString();
}

void UOKReaderScreen::Mirror(UWidget* Source,UDreamWidget* Into,bool bInRow)
{
	if(!Source||!Into)return;
	if(Source->IsA<UOKDrawerButton>())return;	// the right panel's drawers show these
	const FString& UiName=OKReaderUi::Active().Name;
	const bool bMaker=UiName==TEXT("kk")||UiName==TEXT("kks");
	const auto SetCellWidth=[](UDreamWidget* Cell,float Width)
	{
		Cell->SetWidth(Width);
		if(auto* Slot=Cell->GetPanelSlot())
		{
			Slot->SetMinDesiredSize(FVector2D(Width,Slot->MinDesiredSize.Y));
			Slot->SetMaxDesiredSize(FVector2D(Width,Slot->MaxDesiredSize.Y));
		}
	};
	UOKCharacterController* Owner=Controller.Get();
	if(Owner&&bMaker
		&&(Source->GetParent()==Owner->ShapeBox||Source->IsA<UComboBoxString>()))
	{
		const auto* Binding=Owner->BoneSliders.FindByPredicate([Source](const UOKShapeSlider* Slider)
		{
			return Slider&&Slider->ModSide&&(Slider->ModSide==Source||Slider->ModRow==Source);
		});
		if(Binding)
		{
			const UOKShapeSlider* Bone=Binding->Get();
			UComboBoxString* Side=Bone->ModSide.Get();
			const bool bCombo=Side==Source;
			if(bCombo&&Side->GetParent()!=Owner->ShapeBox)return;
			const FString Path=Bone->ModBone+TEXT(".side.");
			const FString BothPath=Path+TEXT("Both");
			bool bGroupShown=false;
			for(const UDreamWidget* Child:Into->GetChildren())
			{
				if(!Child)continue;
				for(const UDreamWidget* Cell:Child->GetChildren())
					if(const UOKDreamControl* Control=Cast<UOKDreamControl>(Cell);Control&&Control->PathName==BothPath)
					{
						bGroupShown=true;
						break;
					}
				if(bGroupShown)break;
			}
			if(!bGroupShown&&IsUmgShown(Source))
			{
				TArray<TWeakObjectPtr<UComboBoxString>> Axes;
				for(const UOKShapeSlider* Slider:Owner->BoneSliders)
					if(Slider&&Slider->ModSide&&Slider->ModCategory==Bone->ModCategory&&
						Slider->ModBone==Bone->ModBone&&Slider->ModRight==Bone->ModRight)Axes.AddUnique(Slider->ModSide.Get());
				UDreamWidget* Row=MakePanel(Into,true,6.f);
				if(UOKDreamControl* Caption=MakeControl(TEXT("Label"),Row))
				{
					Caption->FixedText=TEXT("Side to edit");
					Caption->SetText(Caption->FixedText);
					SetCellWidth(Caption,FMath::Max(132.f,CaptionWidth()));
				}
				const TCHAR* Names[]={TEXT("Both"),TEXT("Left"),TEXT("Right")};
				for(int32 Index=0;Index<UE_ARRAY_COUNT(Names);++Index)
					if(UOKDreamControl* Option=MakeControl(TEXT("Radio"),Row);Option&&Option->Radio)
					{
						Option->FixedText=Names[Index];
						Option->SetText(Names[Index]);
						Option->SetWidth(0);
						if(auto* Slot=Option->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
						Option->PathName=Path+Names[Index];
						Option->Pull=[Weak=TWeakObjectPtr<UComboBoxString>(Side),Index](UOKDreamControl& Control)
						{
							if(!Weak.IsValid())return;
							const bool bSelected=Weak->GetSelectedIndex()==Index;
							if(Control.Radio->GetIsOn()!=bSelected)Control.Radio->SetIsOn(bSelected);
						};
						Option->Push=[Weak=TWeakObjectPtr<UOKCharacterController>(Owner),Axes,Index](const FString&,FString&)
						{
							if(!Weak.IsValid())return false;
							{
								TGuardValue<bool> Guard(Weak->bSyncingBoneControls,true);
								for(const auto& Axis:Axes)if(Axis.IsValid())Axis->SetSelectedIndex(Index);
							}
							Weak->SyncBoneSliders();
							return true;
						};
						Option->PullNow();
					}
			}
			if(bCombo)return;
		}
	}
	if(bMaker&&Owner&&Source->GetParent()==Owner->ShapeBox)
	{
		auto* ShapeRow=Cast<UHorizontalBox>(Source);
		if(ShapeRow&&ShapeRow->GetChildrenCount()>=4)
		{
			auto* Shape=Cast<UOKShapeSlider>(ShapeRow->GetChildAt(1));
			auto* Reset=Cast<UButton>(ShapeRow->GetChildAt(ShapeRow->GetChildrenCount()-1));
			if(Shape&&Shape->ValueLabel&&Reset)
			{
				// The cells' widths and the gaps between them are the set's (FStyle::Row*; KK / KKS lay the original's sldTemp).
				const auto& RowStyle=OKReaderUi::Active().Style;
				UDreamWidget* Row=MakePanel(Into,true,RowStyle.RowGap);
				if(!Row)return;
				Row->SetShown(IsUmgShown(ShapeRow));
				auto AddFixedCell=[this,Row,SetCellWidth](UWidget* Widget,float Width,const FMargin& Pad)->UDreamWidget*
				{
					const int32 Before=Row->GetChildren().Num();
					Mirror(Widget,Row,true);
					if(Row->GetChildren().Num()==Before)return nullptr;
					UDreamWidget* Cell=Row->GetChildren().Last();
					SetCellWidth(Cell,Width);
					if(Pad.Left>0.f||Pad.Right>0.f)if(auto* Slot=Cell->GetPanelSlot())Slot->SetPadding(Pad);
					return Cell;
				};
				AddFixedCell(ShapeRow->GetChildAt(0),FMath::Max(132.f,CaptionWidth()),FMargin(RowStyle.RowInset,0,0,0));
				Mirror(Shape,Row,true);
				AddFixedCell(Shape->ValueLabel.Get(),RowStyle.RowValueWidth,FMargin(RowStyle.RowValueGap,0,0,0));
				FitOneLine(AddFixedCell(Reset,RowStyle.RowResetWidth,FMargin(RowStyle.RowResetGap,0,RowStyle.RowInset,0)));
				return;
			}
		}
	}
	// The picker's 關閉 would fold the picker away out of the page it is part of.
	if(Owner&&Source==Owner->AppearanceCloseButton)return;
	if(Source->IsA<UListView>())return;	// the card list has a page of its own
	// The picker's kind list: what the card has of that kind in a frame above it, as every kind row of the original has.
	// (Not where a kind row opened the picker: its own frame is right above.)
	const auto OpenedByRow=[this,Owner]()
	{
		const FString Name=TEXT("maker.preview.")+Owner->AppearanceTargetKey;
		return Controls.ContainsByPredicate([&](const auto& C){return IsValid(C)&&C->PathName==Name&&C->GetParent();});
	};
	if(Owner&&!bInRow&&Source==Owner->AppearanceTarget.Get()&&!OpenedByRow())
		if(UOKDreamControl* Frame=MakeKindPreview(Into,[Weak=TWeakObjectPtr<UOKCharacterController>(Owner)](){return Weak.IsValid()?Weak->AppearanceTargetKey:FString();},nullptr))
			Frame->PathName=TEXT("picker.preview");
	auto Place=[&](UOKDreamControl* C,float RowWidth,bool bFill)
	{
		if(!C)return;C->Source=Source;C->Sync();
		if(bInRow){if(RowWidth>0)C->SetWidth(RowWidth);if(bFill)if(auto* Slot=C->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);}
	};
	// The picture picker's items: a tile with the item's thumbnail (the button's own label is only its caption).
	// Every tile the same size (a long caption such as 類型 1806 · 模組 widened its tile, so rows held two or three).
	if(Source->IsA<UOKAppearanceButton>()){if(UOKDreamControl* C=MakeControl(TEXT("PickTile"),Into)){C->Source=Source;if(C->Picture)C->Picture->SetShown(false);AddPictureNote(C);if(UDreamPanelSlot* Slot=C->GetPanelSlot()){const FVector2D Tile=OKReaderUi::Active().Style.PickTile;Slot->SetMinDesiredSize(Tile);Slot->SetMaxDesiredSize(Tile);}C->Sync();}return;}
	if(const UOKPropertySwatch* Swatch=Cast<UOKPropertySwatch>(Source))
	{
		UOKDreamControl* C=MakeControl(TEXT("Button"),Into);
		if(C)C->PathName=TEXT("color_picker.")+Swatch->Prefix;
		Place(C,42.f,false);
		return;
	}
	if(Source->IsA<UButton>()){UOKDreamControl* C=MakeControl(TEXT("Button"),Into);const FString T=TextIn(Source);Place(C,FMath::Max(56.f,TextWidth(T,20.f)+36.f),false);return;}
	if(Source->IsA<USlider>()){Place(MakeControl(TEXT("Slider"),Into),0,true);return;}
	if(auto* Check=Cast<UCheckBox>(Source))
	{
		const auto* Item=Cast<UOKPageItemToggle>(Check);
		if(bMaker&&Item&&(Item->Key.StartsWith(TEXT("chara.awnser."))||Item->Key.StartsWith(TEXT("chara.denial."))))
		{
			const TWeakObjectPtr<UCheckBox> Weak(Check);
			for(const bool bValue:{true,false})
			{
				const TCHAR* Label=bValue?TEXT("reader.chara.answer_yes"):TEXT("reader.chara.answer_no");
				auto* Choice=OwnLabel(Label,MakeControl(TEXT("Radio"),Into));
				if(!Choice||!Choice->Radio)continue;
				Choice->PathName=Item->Key+(bValue?TEXT(".yes"):TEXT(".no"));
				Choice->FixedText=OKReaderT(Label);
				Choice->SetText(Choice->FixedText);
				Choice->SetWidth(64.f);
				Choice->Pull=[Weak,bValue](UOKDreamControl& Current)
				{
					if(auto* Target=Weak.Get())
					{
						Current.SetIsEnabled(Target->GetIsEnabled());
						const bool bSelected=Target->IsChecked()==bValue;
						if(Current.Radio->GetIsOn()!=bSelected)Current.Radio->SetIsOn(bSelected);
					}
				};
				Choice->Push=[Weak,bValue](const FString&,FString&)
				{
					auto* Target=Weak.Get();
					if(!Target||!Target->GetIsEnabled())return false;
					if(Target->IsChecked()!=bValue)
					{
						Target->SetIsChecked(bValue);
						Target->OnCheckStateChanged.Broadcast(bValue);
					}
					return true;
				};
			}
			return;
		}
		Place(MakeControl(TEXT("Toggle"),Into),FMath::Max(80.f,TextWidth(TextIn(Source),18.f)+56.f),false);
		return;
	}
	// The motion lists run to tens of thousands of entries: a search field above the drop-down narrows it, as the UMG
	// popup's own search box did.
	if(Source->IsA<UOKMotionComboBox>())
	{
		UDreamWidget* Box=MakePanel(Into,false,4.f);if(!Box)return;
		if(bInRow)if(auto* Slot=Box->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
		UOKDreamControl* Search=MakeControl(TEXT("Input"),Box);
		UOKDreamControl* C=MakeControl(TEXT("Choice"),Box);if(!C)return;
		C->Source=Source;C->Companion=Search;
		if(Search&&Search->Input)
		{
			// 這個搜尋框掛在**每一個** OKMotionComboBox 上，不只動作清單（光影頁的陰影風格也是一個），
			// 所以字不能寫「搜尋動作」—— 走查 C14 在光影頁看到的就是那一句，跟那頁無關。
			Search->Input->SetPlaceholder(FText::FromString(OKReaderT(TEXT("reader.ui.search_list"))));
			OwnPlaceholders.Add(TPair<FString,TWeakObjectPtr<UOKDreamControl>>(TEXT("reader.ui.search_list"),Search));
			// Not kept across a rebuild of its panel: measured 2026-11-18 (ui_type while playing motions, switching outfit,
			// drawers, tabs and cards) and no panel holding it was mirrored again; SyncAll logs it if one ever is.
			Search->Input->GetOnTextChangedEvent().AddWeakLambda(C,[C](const FString& Text){C->Filter=Text.TrimStartAndEnd();C->Sync();});
		}
		C->Sync();return;
	}
	// The property editor's rows (caption, value, 撤銷): the caption a fixed column on one line, the value filling the rest,
	// so the rows line up whatever their caption's length (2026-11-18: captions of every length pushed the values about,
	// a "0" field shrank to its digit and long choices wrapped over the next row).
	const bool bPropertyRow=bInRow&&InPropertyPanel(Source);
	if(Source->IsA<UComboBoxString>()){Place(MakeControl(TEXT("Choice"),Into),0,true);return;}
	if(const auto* Pitch=Cast<UOKPageItemSpin>(Source);bMaker&&Pitch&&Pitch->Key==TEXT("chara.voiceRate"))
	{
		if(auto* Control=MakeControl(TEXT("Slider"),Into);Control&&Control->Slider)
		{
			Control->PathName=TEXT("chara.voiceRate.slider");
			Control->Slider->SetMinValue(0.f);
			Control->Slider->SetMaxValue(100.f);
			Control->Slider->SetStepSize(1.f);
			if(auto* Slot=Control->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
			const TWeakObjectPtr<UOKPageItemSpin> Weak(Cast<UOKPageItemSpin>(Source));
			Control->Pull=[Weak](UOKDreamControl& Current)
			{
				if(auto* Spin=Weak.Get())
				{
					Current.SetIsEnabled(Spin->GetIsEnabled());
					if(!FMath::IsNearlyEqual(Current.Slider->GetValue(),Spin->GetValue()))
						Current.Slider->SetValue(Spin->GetValue());
				}
			};
			Control->Push=[Weak](const FString& Text,FString&)
			{
				auto* Spin=Weak.Get();
				float Value;
				if(!Spin||!Spin->GetIsEnabled()||!LexTryParseString(Value,*Text)||!FMath::IsFinite(Value))return false;
				Value=FMath::RoundToFloat(FMath::Clamp(Value,0.f,100.f));
				if(!FMath::IsNearlyEqual(Spin->GetValue(),Value))
				{
					{
						TGuardValue<bool> Guard(Spin->bQuiet,true);
						Spin->SetValue(Value);
					}
					Spin->Moved(Value);
				}
				return true;
			};
			Control->Slider->GetOnMouseCaptureEndEvent().AddWeakLambda(this,[this]()
			{
				if(!MakerVoiceWave.IsValid())
				{
					FString Error;
					PlayMakerVoiceSample(Error);
				}
			});
		}
	}
	if(Source->IsA<UEditableTextBox>()||Source->IsA<USpinBox>()){UOKDreamControl* C=MakeControl(TEXT("Input"),Into);Place(C,bPropertyRow?0.f:bInRow?84.f:0.f,bPropertyRow);
		// The UMG field's hint (搜尋名稱、編號或模組來源 ...) as the placeholder: an empty box said nothing.
		// Copied once, so it keeps the language it was mirrored in: the pair is remembered and copied again
		// when the language changes (RefreshChromeLabels).
		if(auto* E=Cast<UEditableTextBox>(Source))if(C&&C->Input&&!E->GetHintText().IsEmpty()){C->Input->SetPlaceholder(E->GetHintText());MirroredHints.Add(TPair<TWeakObjectPtr<UEditableTextBox>,TWeakObjectPtr<UOKDreamControl>>(E,C));}
		if(const auto* Item=Cast<UOKPageItemText>(Source);C&&C->Input&&Item)
		{
			const int32 Limit=OKReaderCharaInfo::TextLimit(Controller.Get(),Item->Key);
			C->Input->SetMaxLength(Limit);
			if(Limit>0)
				if(auto* Slot=C->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
		}
		// 點進一個「值」的框就選起整個值：色碼、數值、路徑都是整個換掉，不是在舊字後面接著打
		// （2026-12-18 走查 C10：要改色碼得先自己全選刪掉）。
		if(C&&C->Input)C->Input->SetSelectAllWhenActivateInput(true);
		return;}
	if(Source->IsA<UTextBlock>())
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		const bool bCaption=bInRow&&IsRowCaption(Source);
		// The original's 160-wide caption is its page window's (FStyle::CaptionWidth); the right panel of those sets is
		// 192 / 230 wide, where 160 left the slider beside it no room at all (2026-12-21): a short caption there.
		// A row is on the page when one of its panels is a page ShowCategory put in the left scroll box.
		bool bShortCaption=false;
		if(bCaption&&OKReaderUi::Active().Style.CaptionWidth>0.f)
		{
			bShortCaption=true;
			for(UDreamWidget* At=Into;At;At=At->GetParent())if(PageWidgets.Contains(At)){bShortCaption=false;break;}
		}
		Place(C,bCaption?(bShortCaption?64.f:CaptionWidth()):FMath::Min(200.f,TextWidth(TextIn(Source),18.f)+12.f),false);
		if(!C)return;
		if(bCaption&&OKReaderUi::Active().Style.MakerFace())
		{
			const UPanelWidget* Row=Source->GetParent();
			if(Row->IsA<USizeBox>())Row=Row->GetParent();
			const UWidget* Value=Row->GetChildAt(1);
			if(const auto* Size=Cast<USizeBox>(Value))Value=Size->GetChildAt(0);
			if(const auto* Shape=Cast<UOKShapeSlider>(Value);Shape&&!Shape->bBody&&
				((Shape->Index>=0&&Shape->Index<6)||(Shape->Index>=47&&Shape->Index<52)))
			{
				const FString Id=FString::Printf(TEXT("reader.maker_shape.face_%d"),Shape->Index);
				C->Source.Reset();
				C->FixedText=OKReaderT(*Id);
				C->SetText(C->FixedText);
				OwnLabel(*Id,C);
			}
			else if(Shape&&!Shape->ModBone.IsEmpty())
			{
				const bool bOriginalMaker=UiName==TEXT("kk")||UiName==TEXT("kks")||OKReaderUi::Active().Style.bMakerFacePages;
				if(bOriginalMaker)
				{
					for(const FOKBoneControl& Def:OKBoneControls)
					{
						if(Shape->ModCategory!=Def.Category||Shape->ModBone!=Def.Bone
							||Shape->ModRight!=Def.Right||Shape->ModAxis!=Def.Axis)continue;
						C->Source.Reset();
						C->FixedText=Def.MakerLabel;
						C->SetText(C->FixedText);
						break;
					}
				}
			}
		}
		// A caption is the row's name column: the same width on every page (臉, 身子, 屬性, 光影 ...), so the values
		// start at one x whichever page is shown. A longer name wraps (and the row grows) rather than lose its end --
		// "物理／頭髮（後髮）" and "（前髮）" differ only there.
		UDreamPanelSlot* Slot=C->GetPanelSlot();
		if(bCaption&&Slot)
		{
			const float Width=bShortCaption?64.f:CaptionWidth();
			Slot->SetMinDesiredSize(FVector2D(Width,Slot->MinDesiredSize.Y));Slot->SetMaxDesiredSize(FVector2D(Width,0));
			if(UDreamText* T=TextOf(C->Label))T->SetAutoWrapText(true);
		}
		// Down a column a long text wraps: the line grows with it instead of keeping the designed 30 and drawing over the
		// row under it.
		else if(!bInRow&&Slot)Slot->SetMaxDesiredSize(FVector2D::ZeroVector);
		return;
	}
	if(Source->IsA<UImage>()){Place(MakeControl(TEXT("Image"),Into),0,false);return;}
	// A size box in a row only gives its child a width: keep the width, drop the box.
	if(auto* Size=Cast<USizeBox>(Source);Size&&bInRow&&Size->GetChildrenCount()==1)
	{
		const int32 Before=Into->GetChildren().Num();Mirror(Size->GetChildAt(0),Into,true);
		// (Not a caption's: the name column has its own width.)
		if(Into->GetChildren().Num()>Before&&Size->GetWidthOverride()>0&&!IsRowCaption(Size->GetChildAt(0)))Into->GetChildren().Last()->SetWidth(Size->GetWidthOverride());
		return;
	}
	if(Source->IsA<UPanelWidget>()||Source->IsA<UUserWidget>())
	{
		// The picture picker's grid wraps its tiles into rows as wide as the page (one row of 32 ran off the panel).
		UOKCharacterController* G=Controller.Get();
		const bool bWrap=G&&Source==G->AppearanceGrid;
		const bool bHorizontal=!bWrap&&(Source->IsA<UHorizontalBox>()||Source->IsA<UWrapBox>());
		UDreamWidget* Target=nullptr;
		if(bWrap)
		{
			Target=UDreamUIBPLibrary::ConstructWidget(this,TEXT("PickGrid"),nullptr);
			if(Target)
			{
				if(auto* Wrap=Target->CreateNewLayoutContainer<UDreamLayoutContainerWrapBox>())Wrap->SetSpacing(FVector2D(6,6));
				Target->SetSizeDelta(FVector2D::ZeroVector);AddToHost(Into,Target,false);
			}
		}
		else Target=MakePanel(Into,bHorizontal,bHorizontal?6.f:6.f);
		if(!Target)return;
		if(bInRow)if(auto* Slot=Target->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
		FOKDreamMirrorPanel Panel;Panel.Source=Cast<UPanelWidget>(Source);Panel.Target=Target;Panel.bHorizontal=bHorizontal;
		const TArray<UWidget*> Kids=ChildrenOf(Source);Panel.Children=Kids.Num();for(UWidget* K:Kids)Panel.Kids.Add(K);
		Target->SetShown(IsUmgShown(Source));
		MirrorRows(Kids,Target,bHorizontal);
		// A page's own slider row copied from the UMG (特殊表現強度 ...): laid as the shape rows are in a set that lays
		// the original's sldTemp (FStyle::Row*), name, slider, value, reset.
		if(bHorizontal&&!bInRow&&Kids.Num()>=3&&IsRowCaption(Kids[0])&&OKReaderUi::Active().Style.RowInset>0.f
			&&Target->GetChildren().Num()==Kids.Num())
		{
			bool bOnPage=false;
			for(UDreamWidget* At=Into;At;At=At->GetParent())if(PageWidgets.Contains(At)){bOnPage=true;break;}
			UWidget* Second=Kids[1];
			if(auto* Size=Cast<USizeBox>(Second);Size&&Size->GetChildrenCount()==1)Second=Size->GetChildAt(0);
			if(bOnPage&&Second&&Second->IsA<USlider>())
			{
				const auto& RowStyle=OKReaderUi::Active().Style;
				if(auto* Box=Cast<UDreamLayoutContainerHorizontalBox>(Target->GetLayoutContainer()))Box->SetSpacing(RowStyle.RowGap);
				const TArray<UDreamWidget*> Cells=Target->GetChildren();
				auto Fix=[](UDreamWidget* Cell,float Width,const FMargin& Pad)
				{
					if(!Cell)return;
					if(Width>0.f)Cell->SetWidth(Width);
					if(auto* Slot=Cell->GetPanelSlot())
					{
						if(Width>0.f){Slot->SetMinDesiredSize(FVector2D(Width,Slot->MinDesiredSize.Y));Slot->SetMaxDesiredSize(FVector2D(Width,Slot->MaxDesiredSize.Y));}
						Slot->SetPadding(Pad);
					}
				};
				Fix(Cells[0],CaptionWidth(),FMargin(RowStyle.RowInset,0,0,0));
				const bool bReset=Kids.Last()->IsA<UButton>();
				const int32 LastValue=Cells.Num()-(bReset?2:1);
				for(int32 I=2;I<=LastValue;++I)Fix(Cells[I],RowStyle.RowValueWidth,FMargin(I==2?RowStyle.RowValueGap:0.f,0,0,0));
				if(bReset){Fix(Cells.Last(),RowStyle.RowResetWidth,FMargin(RowStyle.RowResetGap,0,RowStyle.RowInset,0));FitOneLine(Cells.Last());}
			}
		}
		if(bHorizontal)FitButtonRow(Target);
		if(Panel.Source.IsValid())Panels.Add(Panel);
	}
}

void UOKReaderScreen::MirrorChildren(UPanelWidget* Source,UDreamWidget* Target,bool bHorizontal)
{
	if(!Source||!Target)return;
	for(UDreamWidget* Child:TArray<UDreamWidget*>(Target->GetChildren()))if(Child)Child->DestroyWidget();
	TArray<UWidget*> Kids;for(int32 I=0;I<Source->GetChildrenCount();++I)Kids.Add(Source->GetChildAt(I));
	MirrorRows(Kids,Target,bHorizontal);
	if(bHorizontal)FitButtonRow(Target);
}

// The rows of one mirrored column or row, with the group headings a set asks for (FStyle::bGroupHeadings).
//
// Both ways in come through here: a page is built once with Mirror, and SyncAll mirrors a panel again whenever its
// children change -- which is how the 全部屬性 page gets its rows at all (they are filled in after the page opens), so
// headings put in by Mirror alone were thrown away again a frame later (2026-11-28).
void UOKReaderScreen::MirrorRows(const TArray<UWidget*>& Kids,UDreamWidget* Target,bool bHorizontal)
{
	// The rows' captions carry their group in front of a ／ (物理／飾品 1, then 臉部／眉毛顏色／紅): 96 pages of them
	// running into each other read as one wall. Only a run of three or more gets a heading, and only where the column
	// holds more than one such run, so an ordinary panel whose two rows happen to share a prefix is left alone.
	TArray<FString> Heads;
	if(OKReaderUi::Active().Style.bGroupHeadings&&!bHorizontal&&Kids.Num()>=6)
	{
		TArray<FString> Groups;Groups.Reserve(Kids.Num());
		for(UWidget* Child:Kids)Groups.Add(OKRowGroup(Child));
		Heads.SetNum(Kids.Num());int32 Runs=0;
		for(int32 I=0;I<Groups.Num();)
		{
			int32 J=I;while(J<Groups.Num()&&Groups[J]==Groups[I])++J;
			if(!Groups[I].IsEmpty()&&J-I>=3){Heads[I]=Groups[I];++Runs;}
			I=J;
		}
		if(Runs<2)Heads.Reset();
	}
	for(int32 I=0;I<Kids.Num();++I)
	{
		if(Heads.IsValidIndex(I)&&!Heads[I].IsEmpty())
			if(UOKDreamControl* Head=MakeControl(TEXT("Section"),Target)){Head->FixedText=Heads[I];Head->SetText(Heads[I]);}
		Mirror(Kids[I],Target,bHorizontal);
	}
}

static UWidget* OKRegistryControl(UOKCharacterController* G,const TSharedPtr<FJsonObject>& P);	// below, with the audit

void UOKReaderScreen::BuildCategories()
{
	if(!Controller.IsValid())return;
	// The pages' own UMG controls (bool／choice／color／text／button items) are made again with the pages.
	OKReaderPageItems::Reset();
	BuildBaseCategories();
	AddModCategory();
}

// AddModCategory: OKReaderModPage.cpp, with the mod pages' own controls.

void UOKReaderScreen::BuildBaseCategories()
{
	UOKCharacterController* G=Controller.Get();if(!G)return;
	MakerCategorySex=G->Selected.Sex;
	Categories.Reset();
	// Body and face sliders, grouped as the separators in KKShapeRows group them.
	auto ShapeGroups=[&](bool bBody,const TArray<FString>& Names)
	{
		TArray<FGroup> Groups;FGroup Current;int32 Next=0;
		const TConstArrayView<FKKShapeRow> Rows=KKShapeRows();
		for(int32 I=0;I<Rows.Num()&&I<G->ShapeSliders.Num();++I)
		{
			if(Rows[I].bBody!=bBody)continue;
			if(UWidget* Row=G->ShapeSliders[I]?G->ShapeSliders[I]->GetParent():nullptr)Current.Sources.Add(Row);
			if(Rows[I].bSep){Current.Name=Names.IsValidIndex(Next)?Names[Next]:FString::Printf(TEXT("%d"),Next+1);++Next;Groups.Add(MoveTemp(Current));Current=FGroup();}
		}
		if(Current.Sources.Num()){Current.Name=Names.IsValidIndex(Next)?Names[Next]:FString::Printf(TEXT("%d"),Next+1);Groups.Add(MoveTemp(Current));}
		return Groups;
	};
	auto Group=[](const FString& Name,const TArray<UWidget*>& Sources){FGroup Out;Out.Name=Name;for(UWidget* W:Sources)if(W)Out.Sources.Add(W);return Out;};
	auto Named=[G](const TCHAR* Name){return G->WidgetTree?G->WidgetTree->FindWidget(FName(Name)):nullptr;};
	// A UMG drawer body shows (and so mirrors) only while its drawer is open; the appearance panel only once opened.
	auto OpenDrawer=[](UOKDrawerButton* D){return TFunction<void()>([Weak=TWeakObjectPtr<UOKDrawerButton>(D)](){if(Weak.IsValid()&&!Weak->bOpen)Weak->SetOpen(true,false);});};

	// A page's part of the picture picker (target-key prefixes) and of the detailed editor (tokens in a property's key or
	// label), both under the page's own sliders: 眉毛 lists the eyebrow kinds and colours, not every target of the card.
	// Asked for again by SyncAll while the controller is busy: reading the catalog, it opens neither panel.
	auto Pickers=[this,G](FGroup& Into,const TArray<FString>& Targets,const TArray<FString>& Properties)
	{
		if(!Targets.IsEmpty()&&G->AppearancePanel)Into.Sources.AddUnique(G->AppearancePanel.Get());
		if(!Properties.IsEmpty()&&G->PropertyPanel)Into.Sources.AddUnique(G->PropertyPanel.Get());
		// Without a character in 3D the picker and the detailed editor have nothing to read (both work on the loaded card):
		// the page says so, and is built again once a character is in (the signature changes).
		TFunction<void(UDreamWidget*)> BeforeBuild=MoveTemp(Into.Build);
		Into.Build=[this,BeforeBuild](UDreamWidget* Page)
		{
			if(BeforeBuild)BeforeBuild(Page);
			UOKCharacterController* C=Controller.Get();
			if(C&&!C->bModelLayout)if(UOKDreamControl* L=MakeControl(TEXT("Label"),Page))
			{
				const FString Say=OKReaderT(TEXT("reader.page.need_card_for_edit"));
				L->FixedText=Say;L->SetText(Say);
				if(UDreamPanelSlot* Slot=L->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);
			}
		};
		TFunction<FString()> BeforeSignature=MoveTemp(Into.Signature);
		Into.Signature=[this,BeforeSignature]()
		{
			const UOKCharacterController* C=Controller.Get();
			return (C&&C->bModelLayout?TEXT("3d|"):TEXT("none|"))+(BeforeSignature?BeforeSignature():FString());
		};
		TFunction<void()> Before=MoveTemp(Into.OnEnter);
		Into.OnEnter=[this,Targets,Properties,Before]()
		{
			if(Before)Before();
			if(!Targets.IsEmpty())WantedTargets=Targets;
			if(!Properties.IsEmpty())WantedProperties=Properties;
			ApplyWantedScopes();
		};
	};
	// The bone category drop-down decides which rows of the shared slider column show: anything but 原遊戲參數 folds the
	// face and body sliders away (they are the same UMG rows the 臉 and 身子 pages mirror). Each page sets the one it needs.
	auto BoneCategory=[G](const FString& Want)
	{
		return TFunction<void()>([Weak=TWeakObjectPtr<UOKCharacterController>(G),Want]()
		{
			if(!Weak.IsValid())return;
			Weak->SelectBoneCategory(Want);
		});
	};
	// 胸部柔軟度／胸部重量 (shown under 原遊戲參數) go with the breast sliders; the bone rows are what follows the last
	// slider row in the same column (the category drop-down, the X／Y／Z switch, then the rows of the chosen category).
	TArray<UWidget*> BustRows;
	for(UOKShapeSlider* S:G->BoneSliders)if(S&&!S->BodyParameter.IsEmpty()&&S->ModRow)BustRows.Add(S->ModRow);
	TArray<UWidget*> BoneRows;
	TArray<UWidget*> MakerBoneRows;
	if(OKReaderUi::Active().Style.bMakerLayout)
	{
		// The original Maker keeps the registered order even for bones absent from a custom rig.
		for(const UOKShapeSlider* Slider:G->BoneSliders)
			if(Slider&&Slider->ModRow&&!Slider->ModBone.IsEmpty())
			{
				if(Slider->ModSide&&Slider->ModSide->GetParent()==G->ShapeBox)BoneRows.AddUnique(Slider->ModSide.Get());
				BoneRows.Add(Slider->ModRow.Get());
				if(Slider->bMakerCategoryBone)
				{
					if(Slider->ModSide&&Slider->ModSide->GetParent()==G->ShapeBox)MakerBoneRows.AddUnique(Slider->ModSide.Get());
					MakerBoneRows.Add(Slider->ModRow.Get());
				}
			}
	}
	else if(G->ShapeBox&&G->ShapeSliders.Num())
	{
		const int32 Last=G->ShapeBox->GetChildIndex(G->ShapeSliders.Last()?G->ShapeSliders.Last()->GetParent():nullptr);
		for(int32 I=Last+1;Last>=0&&I<G->ShapeBox->GetChildrenCount();++I)
		{
			UWidget* W=G->ShapeBox->GetChildAt(I);
			if(!G->ShapeSeparators.Contains(W)&&!BustRows.Contains(W)&&W!=G->PregnancyBox&&W!=G->StyleBox&&W!=G->BoneCategoryCombo&&W!=G->BoneAxesCheck)BoneRows.Add(W);
		}
	}

	// The pages from the definition file (Config/ReaderEditor/pages.json). Step 1 of Docs/READER_DATA_DRIVEN_PAGES_DESIGN.md:
	// the file describes the hand-written pages below one for one (mirrored UMG sources and the screen's own pages), and
	// the audit must come out the same either way. What the file cannot say right is said in red, never the old screen.
	// NEVER fall back to the old UMG reader from here (the user, 2026-11-19: the old UI must not appear again). A file
	// that does not read builds the hand-written pages below with the reason in red; a wrong page is left out and named.
	// Do not add a "safer" path that gives up this screen on a bad file: say what is wrong instead. The old reader shows
	// only with -LegacyReader (OKGalleryWidget.cpp). Tools/tests/test_reader_pages.lua checks this in the source.
	PagesErrors.Reset();PageKeys.Reset();PagesSource=TEXT("builtin");
	ON_SCOPE_EXIT
	{
		for(const FString& E:PagesErrors)UE_LOG(LogTemp,Error,TEXT("ok.ReaderScreen pages: %s"),*E);
		FString Say;
		if(PagesErrors.Num())
		{
			Say=FString::Printf(TEXT("頁面定義檔有 %d 個問題（ok.ReaderScreen pages 列出全部）："),PagesErrors.Num());
			for(int32 I=0;I<PagesErrors.Num()&&I<6;++I)Say+=TEXT("\n")+PagesErrors[I];
		}
		ShowNotice(7301,1.0e6f,FColor::Red,Say);
	};
	if(!bBuiltinPages)
	{
		const FString File=PagesFile();
		FString Text;TSharedPtr<FJsonObject> Root;double Version=0;
		const TArray<TSharedPtr<FJsonValue>>* CategoryList=nullptr;
		if(!FFileHelper::LoadFileToString(Text,*File))PagesErrors.Add(FString::Printf(TEXT("讀不到頁面定義檔 %s，暫用內建頁面"),*File));
		else if(const TSharedRef<TJsonReader<>> Parse=TJsonReaderFactory<>::Create(Text);!FJsonSerializer::Deserialize(Parse,Root)||!Root.IsValid())
			PagesErrors.Add(FString::Printf(TEXT("頁面定義檔 %s 不是有效的 JSON（%s），暫用內建頁面"),*File,*Parse->GetErrorMessage()));
		else if(!Root->TryGetNumberField(TEXT("version"),Version)||Version!=1)PagesErrors.Add(FString::Printf(TEXT("頁面定義檔 %s 的 version 不是 1，暫用內建頁面"),*File));
		else if(!Root->TryGetArrayField(TEXT("categories"),CategoryList))PagesErrors.Add(FString::Printf(TEXT("頁面定義檔 %s 沒有 categories 陣列，暫用內建頁面"),*File));
		else
		{
			PagesSource=TEXT("file ")+File;
			const TArray<FGroup> FaceShapes=ShapeGroups(false,{}),BodyShapes=ShapeGroups(true,{});
			TArray<UWidget*> PhysicsRows;
			for(UWidget* W:{static_cast<UWidget*>(G->PhysicsBackendCombo.Get()),static_cast<UWidget*>(G->PhysicsSoftnessSlider.Get()),static_cast<UWidget*>(G->PhysicsWeightSlider.Get()),static_cast<UWidget*>(G->PhysicsTailSlider.Get())})
			{
				if(!W)continue;
				if(UPanelWidget* P=W->GetParent()){const int32 I=P->GetChildIndex(W);if(I>0&&Cast<UTextBlock>(P->GetChildAt(I-1)))PhysicsRows.Add(P->GetChildAt(I-1));}
				PhysicsRows.Add(W);
			}
			const TWeakObjectPtr<UOKCharacterController> Weak(G);
			auto BoneSignature=[Weak]()
			{
				if(!Weak.IsValid()||!Weak->BoneCategoryCombo)return FString();
				const FString Category=Weak->SelectedBoneCategory();
				FString Signature=Category+(Weak->BoneAxesCheck&&Weak->BoneAxesCheck->IsChecked()?TEXT("|axes"):TEXT(""));
				const FString& UiName=OKReaderUi::Active().Name;
				if(UiName==TEXT("kk")||UiName==TEXT("kks"))
					for(const UOKShapeSlider* Slider:Weak->BoneSliders)
						if(Slider&&Slider->ModRow&&(Category==TEXT("bones_all")||Slider->ModCategory==Category))
							Signature.AppendChar(IsUmgShown(Slider->ModRow)?TCHAR('1'):TCHAR('0'));
				return Signature;
			};
			static const TSet<FString> CategoryFields={TEXT("name"),TEXT("name_id"),TEXT("tab"),TEXT("subs")};
			static const TSet<FString> SubFields={TEXT("name"),TEXT("name_id"),TEXT("sources"),TEXT("pickers"),TEXT("bone_category"),TEXT("enter"),TEXT("signature"),TEXT("shown_only"),TEXT("builder"),TEXT("own_buttons"),TEXT("needs"),TEXT("items"),TEXT("maker_ui"),TEXT("maker_sex"),TEXT("material_scope"),TEXT("material_scope_kks")};
			TArray<FCategory> Built;TSet<FString> CategoryNames;
			TMap<FString,TSharedPtr<FJsonObject>> Registry;	// OKCharacterMCPRegistry::Parameters by key, read when an item first needs it
			for(int32 CI=0;CI<CategoryList->Num();++CI)
			{
				const TSharedPtr<FJsonObject>* CO=nullptr;FCategory Cat;
				FString CatWhere=FString::Printf(TEXT("categories[%d]"),CI);
				if(!(*CategoryList)[CI]->TryGetObject(CO)){PagesErrors.Add(CatWhere+TEXT("：不是物件"));continue;}
				if(!(*CO)->TryGetStringField(TEXT("name"),Cat.Name)||Cat.Name.IsEmpty()){PagesErrors.Add(CatWhere+TEXT("：沒有 name"));continue;}
				(*CO)->TryGetStringField(TEXT("name_id"),Cat.NameId);
				CatWhere=Cat.Name;
				if(CategoryNames.Contains(Cat.Name)){PagesErrors.Add(CatWhere+TEXT("：分類名稱重複（路徑會重複），略過"));continue;}
				CategoryNames.Add(Cat.Name);
				for(const auto& F:(*CO)->Values)if(const FString Field(F.Key);!CategoryFields.Contains(Field))PagesErrors.Add(CatWhere+TEXT("：不認得的欄位 ")+Field);
				double TabValue=0;
				if((*CO)->TryGetNumberField(TEXT("tab"),TabValue))
				{
					if(TabValue<0||TabValue>3||TabValue!=FMath::FloorToDouble(TabValue))PagesErrors.Add(CatWhere+TEXT("：tab 要是 0–3 的整數"));
					else Cat.Tab=static_cast<int32>(TabValue);
				}
				const TArray<TSharedPtr<FJsonValue>>* SubList=nullptr;
				if(!(*CO)->TryGetArrayField(TEXT("subs"),SubList))PagesErrors.Add(CatWhere+TEXT("：沒有 subs 陣列"));
				TSet<FString> SubNames;
				for(int32 SI=0;SubList&&SI<SubList->Num();++SI)
				{
					const TSharedPtr<FJsonObject>* SO=nullptr;FGroup Out;
					FString Where=FString::Printf(TEXT("%s›subs[%d]"),*CatWhere,SI);
					if(!(*SubList)[SI]->TryGetObject(SO)){PagesErrors.Add(Where+TEXT("：不是物件"));continue;}
					const TSharedPtr<FJsonObject>& S=*SO;
					if(FString MakerUi;S->TryGetStringField(TEXT("maker_ui"),MakerUi)&&MakerUi!=OKReaderUi::Active().Name)continue;
					if(double Sex;S->TryGetNumberField(TEXT("maker_sex"),Sex)&&Sex!=MakerCategorySex)continue;
					if(!S->TryGetStringField(TEXT("name"),Out.Name)||Out.Name.IsEmpty()){PagesErrors.Add(Where+TEXT("：沒有 name"));continue;}
					S->TryGetStringField(TEXT("name_id"),Out.NameId);
					Where=CatWhere+TEXT("›")+Out.Name;
					if(SubNames.Contains(Out.Name)){PagesErrors.Add(Where+TEXT("：子頁名稱重複（路徑會重複），略過"));continue;}
					SubNames.Add(Out.Name);
					// A wrong entry leaves this page out and says what; the other pages are built.
					bool bBad=false;
					auto Bad=[&](const FString& What){PagesErrors.Add(Where+TEXT("：")+What+TEXT("，這頁不建"));bBad=true;};
					for(const auto& F:S->Values)if(const FString Field(F.Key);!SubFields.Contains(Field))Bad(TEXT("不認得的欄位 ")+Field);
					TArray<TFunction<void()>> Enter;
					// A page's rows are one ordered list, shown in the list's order: "items" (step 2), whose entries are a
					// registry key ({"key": "shape.face.0"}) or any source ({"rows": "bust"}, {"widget": ...}), or the
					// step-1 "sources". A page has one of the two; with both, nothing would say which comes first.
					const bool bItems=S->HasField(TEXT("items"));const TCHAR* ListName=bItems?TEXT("items"):TEXT("sources");
					if(bItems&&S->HasField(TEXT("sources")))Bad(TEXT("sources 與 items 只能有一個（列的順序寫在 items 裡）"));
					const TArray<TSharedPtr<FJsonValue>>* Sources=nullptr;
					UVerticalBox* ItemBox=nullptr;	// this page's own controls (OKReaderPageItems), made on its first such item
					if(S->HasField(ListName)&&!S->TryGetArrayField(ListName,Sources))Bad(FString(ListName)+TEXT(" 要是陣列"));
					for(int32 K=0;Sources&&K<Sources->Num();++K)
					{
						const TSharedPtr<FJsonObject>* Spec=nullptr;FString Value;double Number=0;
						if(!(*Sources)[K]->TryGetObject(Spec)){Bad(FString::Printf(TEXT("%s[%d] 不是物件"),ListName,K));continue;}
						// bool／choice／color／text／button: a control of the page's own, bound to a registry key or a
						// reader action, made in the see-through UMG layer so ui_widgets／ui_set reach it as they reach
						// every mirrored control (OKReaderPageItems.h).
						if(FString ItemKind;bItems&&(*Spec)->TryGetStringField(TEXT("kind"),ItemKind)&&OKReaderPageItems::IsItemKind(ItemKind))
						{
							FString Error;
							if(UWidget* Row=OKReaderPageItems::Build(G,ItemBox,*Spec,Error))Out.Sources.Add(Row);
							else PagesErrors.Add(Where+FString::Printf(TEXT("：items[%d] %s，這一項不建"),K,*Error));
							continue;
						}
						if(bItems&&(*Spec)->HasField(TEXT("key")))
						{
							// For now a number item shows the row of the control that carries that key (its mirror, as the
							// page had), so the page and its audit stay the same while the file names keys instead of
							// widgets; the screen's own control for a key (range and decimals from the registry's metadata)
							// replaces the mirror later without the file changing. A key the registry lacks is said in red
							// and left out; the rest of the page is built.
							FString Key,Kind;
							if(!(*Spec)->TryGetStringField(TEXT("key"),Key)||Key.IsEmpty()){PagesErrors.Add(Where+FString::Printf(TEXT("：items[%d] 的 key 要是字串，這一項不建"),K));continue;}
							if(!(*Spec)->TryGetStringField(TEXT("kind"),Kind))Kind=TEXT("number");
							if(Kind!=TEXT("number")){PagesErrors.Add(Where+FString::Printf(TEXT("：items[%d] %s 的 kind %s 不認得（number、bool、choice、color、text、button），這一項不建"),K,*Key,*Kind));continue;}
							if(Registry.IsEmpty())for(const TSharedPtr<FJsonValue>& Row:OKCharacterMCPRegistry::Parameters(G))
								if(const TSharedPtr<FJsonObject> P=Row.IsValid()?Row->AsObject():nullptr){FString RowKey;if(P->TryGetStringField(TEXT("key"),RowKey))Registry.Add(RowKey,P);}
							const TSharedPtr<FJsonObject>* P=Registry.Find(Key);
							if(!P){PagesErrors.Add(Where+TEXT("：登錄裡沒有鍵 ")+Key+TEXT("（資料端缺），這一項不建"));continue;}
							UWidget* W=OKRegistryControl(G,*P);
							if(!W){PagesErrors.Add(Where+TEXT("：沒有控制項顯示鍵 ")+Key+TEXT("，這一項不建"));continue;}
							// A slider's row (caption, slider, number, reset) is what the page mirrored.
							if(W->IsA<UOKShapeSlider>()&&W->GetParent())W=W->GetParent();
							Out.Sources.Add(W);
						}
						else if((*Spec)->TryGetStringField(TEXT("shape"),Value))
						{
							if(Value!=TEXT("face")&&Value!=TEXT("body")){Bad(TEXT("shape 要是 face 或 body"));continue;}
							if(!(*Spec)->TryGetNumberField(TEXT("group"),Number)||Number<0){Bad(TEXT("shape 要有 group（0 起）"));continue;}
							const TArray<FGroup>& Shapes=Value==TEXT("body")?BodyShapes:FaceShapes;
							if(Shapes.IsValidIndex(static_cast<int32>(Number)))Out.Sources.Append(Shapes[static_cast<int32>(Number)].Sources);
						}
						else if((*Spec)->TryGetStringField(TEXT("rows"),Value))
						{
							const FString& UiName=OKReaderUi::Active().Name;
							const bool bStandardMakerPage=(UiName==TEXT("kk")||UiName==TEXT("kks"))&&S->HasField(TEXT("bone_category"));
							const TArray<UWidget*>* Rows=Value==TEXT("bones")?(bStandardMakerPage?&MakerBoneRows:&BoneRows):Value==TEXT("bust")?&BustRows:Value==TEXT("physics")?&PhysicsRows:nullptr;
							if(!Rows){Bad(TEXT("不認得的 rows ")+Value+TEXT("（bones／bust／physics）"));continue;}
							for(UWidget* W:*Rows)Out.Sources.Add(W);
						}
						else if((*Spec)->TryGetStringField(TEXT("widget"),Value))
						{
							UWidget* W=nullptr;bool bKnown=true;
							if(Value==TEXT("bone_category"))W=G->BoneCategoryCombo.Get();
							else if(Value==TEXT("bone_axes"))W=G->BoneAxesCheck.Get();
							else if(Value==TEXT("pregnancy_box"))W=G->PregnancyBox.Get();
							else if(Value==TEXT("style_box"))W=G->StyleBox.Get();
							else if(Value==TEXT("appearance_panel"))W=G->AppearancePanel.Get();
							else if(Value==TEXT("accessory_slot_choice"))W=G->AccessorySlotChoice.Get();
							else if(Value==TEXT("property_panel"))W=G->PropertyPanel.Get();
							else if(Value==TEXT("inspect_col"))W=G->InspectCol.Get();
							else if(Value==TEXT("card_col"))W=G->CardCol.Get();
							else if(Value==TEXT("outfit_row"))W=G->OutfitCombo?G->OutfitCombo->GetParent():nullptr;
							else if(Value==TEXT("outfit_nav"))W=G->OutfitNav.Get();
							else if(Value==TEXT("font_size_row"))W=G->EditorFontInput?G->EditorFontInput->GetParent():nullptr;
							else bKnown=false;
							if(!bKnown){Bad(TEXT("不認得的 widget ")+Value);continue;}
							if(W)Out.Sources.Add(W);
						}
						else if((*Spec)->TryGetStringField(TEXT("named"),Value))
						{
							UWidget* W=Named(*Value);
							if(!W){Bad(TEXT("找不到名為 ")+Value+TEXT(" 的 UMG 控制項"));continue;}
							Out.Sources.Add(W);
						}
						else if((*Spec)->TryGetStringField(TEXT("drawer"),Value))
						{
							UOKDrawerButton* Found=nullptr;
							for(UOKDrawerButton* D:G->MotionDrawers)if(D&&D->Key==Value){Found=D;break;}
							// Drawers come with the controller's mode: a missing one leaves its page out, as the hand-written pages do.
							if(Found){if(Found->Body)Out.Sources.Add(Found->Body.Get());Enter.Add(OpenDrawer(Found));}
						}
						else Bad(FString::Printf(TEXT("%s[%d] 要有 %sshape／rows／widget／named／drawer 其中一個"),ListName,K,bItems?TEXT("key／"):TEXT("")));
					}
					FString Value;
					if(S->TryGetStringField(TEXT("bone_category"),Value))Enter.Add(BoneCategory(Value));
					if(ItemBox)Enter.Add([Box=TWeakObjectPtr<UVerticalBox>(ItemBox)](){OKReaderPageItems::ShowOnly(Box.Get());});
					if(S->TryGetStringField(TEXT("enter"),Value))
					{
						if(Value==TEXT("first_bone_category"))Enter.Add([Weak]()
						{
							if(!Weak.IsValid()||!Weak->BoneCategoryCombo)return;
							if(UOKCharacterController::BoneCategoryIsBones(Weak->SelectedBoneCategory()))return;
							for(int32 I=0;I<Weak->BoneCategoryCombo->GetOptionCount();++I)
								if(UOKCharacterController::BoneCategoryIsBones(Weak->BoneCategoryKeyAt(I))){Weak->BoneCategoryCombo->SetSelectedIndex(I);return;}
						});
						else if(Value==TEXT("accessory_slot_scope"))Enter.Add([this,Weak](){if(!Weak.IsValid())return;WantedTargets=TArray<FString>{Weak->AccessorySlotScope()};ApplyWantedScopes();});
						else if(Value==TEXT("maker_accessory_slot_scope"))Enter.Add([this,Weak]()
						{
							if(!Weak.IsValid())return;
							WantedTargets=TArray<FString>{Weak->AccessorySlotScope()};
							WantedProperties=TArray<FString>{TEXT("accessory"),TEXT("飾品")};
							ApplyWantedScopes();
						});
						else if(Value==TEXT("accessory_transfer_scope"))Enter.Add([this,Weak](){if(!Weak.IsValid())return;WantedTargets=TArray<FString>{Weak->AccessorySlotScope()};WantedProperties=TArray<FString>{TEXT("accessory")};ApplyWantedScopes();});
						else if(Value==TEXT("all_properties"))Enter.Add([this](){WantedProperties=TArray<FString>();ApplyWantedScopes();});
						else if(Value==TEXT("show_inspect_col"))Enter.Add([Weak](){if(Weak.IsValid()&&Weak->InspectCol)Weak->InspectCol->SetVisibility(ESlateVisibility::SelfHitTestInvisible);});
						else Bad(TEXT("不認得的 enter ")+Value);
					}
					if(Enter.Num()==1)Out.OnEnter=Enter[0];
					else if(Enter.Num())Out.OnEnter=[Enter](){for(const TFunction<void()>& E:Enter)E();};
					if(S->TryGetStringField(TEXT("signature"),Value))
					{
						if(Value==TEXT("bone_category"))Out.Signature=BoneSignature;
						else Bad(TEXT("不認得的 signature ")+Value);
					}
					if(S->HasField(TEXT("shown_only"))&&!S->TryGetBoolField(TEXT("shown_only"),Out.bShownOnly))Bad(TEXT("shown_only 要是 true／false"));
					if(S->TryGetStringField(TEXT("builder"),Value))
					{
						if(Value==TEXT("eye_overlays")||Value==TEXT("skin_overlays"))
						{
							Out.Signature=[G](){return FString::Printf(TEXT("%d|%d|%d|%d|%d|%d|%s"),G->bModelLayout?1:0,G->bLoadInFlight?1:0,G->EyeOverlayGeneration,G->bEyeOverlayBusy?1:0,G->bAppearanceBusy?1:0,G->OutfitIndex,*G->EyeOverlayStatus);};
							Out.Build=[this,bSkin=Value==TEXT("skin_overlays")](UDreamWidget* Page){BuildEyeOverlayPage(Page,bSkin);};
						}
						else if(Value==TEXT("game_root"))Out.Build=[this](UDreamWidget* Page){BuildGameRootPage(Page);};
						else if(Value==TEXT("ui_rate"))Out.Build=[this](UDreamWidget* Page){BuildUIRatePage(Page);};
						else if(Value==TEXT("ui_set"))Out.Build=[this](UDreamWidget* Page){BuildUiSetPage(Page);};
						else if(Value==TEXT("okclothes_grid"))Out.Build=[this](UDreamWidget* Page){BuildCardGrid(Page,true);};
						else if(Value==TEXT("breed"))Out.Build=[this](UDreamWidget* Page){BuildBreedPage(Page);};
						else if(Value==TEXT("hairdeck"))Out.Build=[this](UDreamWidget* Page){BuildHairDeckPage(Page);};
						else if(Value==TEXT("accessory_move"))
						{
							// Rebuilt when the slot, the last message or one of the three step sizes changes -- the page
							// shows which step is on, so it has to follow it.
							Out.Signature=[G]()
							{
								int32 Fine=0;
								for(int32 Group=0;Group<2;++Group)for(int32 Kind=0;Kind<2;++Kind)
									if(OKReaderAccessoryOps::FineStepOn(G,Group,Kind))Fine|=1<<(2*Group+Kind);
								return FString::Printf(TEXT("%d|%d|%d|%d|%s|%g|%g|%g|%d|%d"),G->AccessorySlot,G->LoadGeneration,G->PropertyGeneration,
									G->bPropertyBusy,*G->AccessoryOpStatus,OKReaderAccessoryOps::Step(0),OKReaderAccessoryOps::Step(1),OKReaderAccessoryOps::Step(2),
									OKReaderAccessoryOps::HasMakerAdditions(G),Fine);
							};
							Out.Build=[this](UDreamWidget* Page){BuildAccessoryMovePage(Page);};
						}
						else if(Value==TEXT("maker_accessory_colors"))
						{
							Out.Signature=[G](){return FString::Printf(TEXT("%d|%d|%d|%d|%d"),
								G->AccessorySlot,G->PropertyGeneration,G->bPropertyBusy,G->LoadGeneration,G->AppearanceListGeneration);};
							Out.Build=[this](UDreamWidget* Page){BuildMakerAccessoryColors(Page);};
						}
						else if(Value==TEXT("outfit_copy"))
						{
							Out.Signature=[G](){return FString::Printf(TEXT("%d|%d|%s"),G->OutfitIndex,G->Selected.Outfits.Num(),*G->AccessoryOpStatus);};
							Out.Build=[this](UDreamWidget* Page){BuildOutfitCopyPage(Page);};
						}
						else if(Value==TEXT("maker_accessory_copy"))
						{
							Out.Signature=[G](){return FString::Printf(TEXT("%d|%d"),G->SelectedIndex,G->Selected.Outfits.Num());};
							Out.Build=[this](UDreamWidget* Page){BuildMakerAccessoryCopyPage(Page);};
						}
						else if(Value==TEXT("card_face"))
						{
							Out.Signature=[G](){return FString::Printf(TEXT("%d|%s|%d|%d"),G->bCardFaceBusy?1:0,*G->CardFaceStatus,G->Selected.Header.PreviewPng.Num(),G->Selected.Header.FacePng.Num());};
							Out.Build=[this](UDreamWidget* Page){BuildCardFacePage(Page);};
						}
						// 原作編輯器那幾頁自己的按鈕與開關，和手寫那條路用同一份（OKReaderPageBuilders.cpp）。
						else if(Value==TEXT("pupil_copy"))Out.Build=[this](UDreamWidget* Page){BuildPupilCopyButtons(Page);};
						else if(Value==TEXT("maker_eye"))
						{
							Out.Build=[this](UDreamWidget* Page){BuildMakerEyePage(Page);};
							Out.Signature=[this](){return MakerEyeSignature();};
							auto BeforeEyePage=MoveTemp(Out.OnEnter);
							Out.OnEnter=[this,BeforeEyePage](){if(BeforeEyePage)BeforeEyePage();EnterMakerEyePage();};
						}
						else if(Value==TEXT("maker_eyeline")||Value==TEXT("maker_lash_up")||
							Value==TEXT("maker_lash_down")||Value==TEXT("maker_hair_gloss")||
							Value==TEXT("maker_eyebrow")||Value==TEXT("maker_mouth"))
						{
							const bool bEyeLine=Value==TEXT("maker_eyeline");
							const bool bEyebrow=Value==TEXT("maker_eyebrow");
							const bool bMouth=Value==TEXT("maker_mouth");
							TArray<FString> Targets;
							if(bEyeLine||Value==TEXT("maker_lash_up"))Targets.Add(TEXT("eyeline_up"));
							if(bEyeLine||Value==TEXT("maker_lash_down"))Targets.Add(TEXT("eyeline_down"));
							if(Value==TEXT("maker_hair_gloss"))Targets.Add(TEXT("hair_gloss"));
							if(bEyebrow)Targets.Add(TEXT("eyebrow"));
							if(bMouth)Targets.Add(TEXT("lipline"));
							TArray<FString> Properties;
							if(bEyeLine)Properties={TEXT("face.eyelineColor")};
							if(bEyebrow)Properties={TEXT("face.eyebrowColor"),TEXT("face.foregroundEyebrow")};
							if(bMouth)Properties={TEXT("face.lipLineColor"),TEXT("face.lipGlossPower"),TEXT("face.doubleTooth")};
							auto BeforeSelector=MoveTemp(Out.OnEnter);
							Out.OnEnter=[this,BeforeSelector,Targets,Properties]()
							{
								if(BeforeSelector)BeforeSelector();
								WantedTargets=TArray<FString>{TEXT("=")+(MakerFacePicker.IsEmpty()?Targets[0]:MakerFacePicker)};
								if(!Properties.IsEmpty())WantedProperties=Properties;
								ApplyWantedScopes();
							};
							Out.Build=[this,Weak,Targets,bEyeLine,bEyebrow,bMouth](UDreamWidget* Page)
							{
								if(!Weak.IsValid()||!Weak->bModelLayout)return;
								static const TMap<FString,const TCHAR*> Labels={
									{TEXT("eyeline_up"),TEXT("reader.appearance.eyeline_up")},
									{TEXT("eyeline_down"),TEXT("reader.appearance.eyeline_down")},
									{TEXT("hair_gloss"),TEXT("reader.appearance.hair_gloss")},
									{TEXT("eyebrow"),TEXT("reader.appearance.eyebrow")},
									{TEXT("lipline"),TEXT("reader.appearance.lipline")}};
								for(const FString& Target:Targets)
								{
									const FString Caption=KindCaption(OKReaderT(Labels.FindChecked(Target)),Target);
									if(auto* Button=MakeKindRow(Page,Target,OKReaderT(Labels.FindChecked(Target)),[this,Target]()
									{
										MakerFacePicker=MakerFacePicker==Target?FString():Target;
										ShowCategory(Category,Sub);
									}))Button->PathName=TEXT("maker.asset.")+Target;
									if(MakerFacePicker==Target&&Weak->AppearanceTargetKey==Target)Mirror(Weak->AppearancePanel.Get(),KindRowsInto(Page,Caption),false);
								}
								if(bEyeLine)BuildMakerRgb(Page,TEXT("face.eyelineColor"),{},TEXT("reader.prop.eyelineColor"));
								if(bEyebrow)
								{
									BuildMakerRgb(Page,TEXT("face.eyebrowColor"),{},TEXT("reader.prop.eyebrowColor"));
									BuildMakerForeground(Page,TEXT("face.foregroundEyebrow"),TEXT("reader.prop.foregroundEyebrow"),TEXT("maker.eyebrow.foreground"));
								}
								if(bMouth)
								{
									BuildMakerRgb(Page,TEXT("face.lipLineColor"),{},TEXT("reader.prop.lipLineColor"));
									if(MakerEyeColour==TEXT("face.lipLineColor"))
										BuildMakerRate(ColourRowsInto(Page),TEXT("face.lipLineColor.3"),TEXT("reader.sub.maker_mole_alpha"));
									BuildMakerRate(Page,TEXT("face.lipGlossPower"),TEXT("reader.prop.lipGlossPower"));
									BuildMakerDoubleTooth(Page);
								}
							};
							auto BeforeSignature=MoveTemp(Out.Signature);
							Out.Signature=[Weak,BeforeSignature]()
							{
								FString Signature=BeforeSignature?BeforeSignature():FString();
								if(!Weak.IsValid())return Signature;
								Signature+=FString::Printf(TEXT("|%d:%d:%d:%d"),Weak->bAppearanceBusy,Weak->AppearanceListGeneration,Weak->PropertyGeneration,Weak->bPropertyBusy);
								return Signature;	// not which item she has: the row shows that by itself (MakeKindRow)
							};
						}
						else if(Value==TEXT("maker_cheek_rate"))
						{
							const int32 Native=FaceShapes.IsValidIndex(2)?FaceShapes[2].Sources.Num():0;
							Out.Build=[this,Native,Rows=MoveTemp(Out.Sources)](UDreamWidget* Page)
							{
								for(int32 I=0;I<Rows.Num();++I)
								{
									if(I==Native)BuildMakerRate(Page,TEXT("face.cheekGlossPower"),TEXT("reader.prop.cheekGlossPower"));
									if(Rows[I].IsValid()&&IsUmgShown(Rows[I].Get()))Mirror(Rows[I].Get(),Page,false);
								}
								if(Rows.Num()<=Native)BuildMakerRate(Page,TEXT("face.cheekGlossPower"),TEXT("reader.prop.cheekGlossPower"));
							};
							auto EnterBeforeRate=MoveTemp(Out.OnEnter);
							Out.OnEnter=[this,EnterBeforeRate]()
							{
								if(EnterBeforeRate)EnterBeforeRate();
								WantedProperties=TArray<FString>{TEXT("face.cheekGlossPower")};
								ApplyWantedScopes();
							};
						}
						else if(Value==TEXT("maker_nails"))
						{
							Out.Build=[this](UDreamWidget* Page)
							{
								BuildMakerRgb(Page,TEXT("body.nailColor"),{},TEXT("reader.prop.nailColor"));
								BuildMakerRate(Page,TEXT("body.nailGlossPower"),TEXT("reader.prop.nailGlossPower"));
							};
							Out.OnEnter=[this]()
							{
								WantedProperties=TArray<FString>{TEXT("body.nail")};
								ApplyWantedScopes();
							};
						}
						else if(Value==TEXT("maker_body_paint"))
						{
							Out.Build=[this,Weak](UDreamWidget* Page)
							{
								if(!Weak.IsValid()||!Weak->bModelLayout)return;
								for(int32 Layer=0;Layer<2;++Layer)
								{
									const FString Number=FString::FromInt(Layer);
									const auto Picker=[this,Page,Weak,Layer](const FString& Target,const TCHAR* LabelId)
									{
										const FString Caption=KindCaption(OKReaderMsg(LabelId,OKReaderArgs(TEXT("n"),FString::FromInt(Layer+1))),Target);
										if(auto* Button=MakeKindRow(Page,Target,OKReaderMsg(LabelId,OKReaderArgs(TEXT("n"),FString::FromInt(Layer+1))),[this,Target]()
										{
											MakerFacePicker=MakerFacePicker==Target?FString():Target;
											ShowCategory(Category,Sub);
										}))Button->PathName=TEXT("maker.paint.")+Target;
										if(MakerFacePicker==Target&&Weak->AppearanceTargetKey==Target)Mirror(Weak->AppearanceGrid.Get(),Page,false);
									};
									Picker(TEXT("bodypaint")+Number,TEXT("reader.appearance.bodypaint"));
									const FString Colour=TEXT("body.paintColor.")+Number;
									BuildMakerRgb(Page,Colour,{},TEXT("reader.prop.paintColor"));
									BuildMakerRate(Page,Colour+TEXT(".3"),TEXT("reader.sub.maker_mole_alpha"));
									Picker(TEXT("bodypaint_layout") + Number,TEXT("reader.appearance.bodypaint_layout"));
									const TCHAR* Labels[]={TEXT("reader.sub.maker_mole_x"),TEXT("reader.sub.maker_mole_y"),TEXT("reader.prop.rotate"),TEXT("reader.sub.maker_mole_scale")};
									for(int32 Axis=0;Axis<UE_ARRAY_COUNT(Labels);++Axis)
										BuildMakerRate(Page,TEXT("body.paintLayout.")+Number+TEXT(".")+FString::FromInt(Axis),Labels[Axis]);
								}
							};
							Out.OnEnter=[this]()
							{
								WantedTargets=TArray<FString>{TEXT("=")+(MakerFacePicker.StartsWith(TEXT("bodypaint"))?MakerFacePicker:TEXT("bodypaint0"))};
								WantedProperties=TArray<FString>{TEXT("body.paint")};
								ApplyWantedScopes();
							};
							Out.Signature=[Weak]()
							{
								return Weak.IsValid()?FString::Printf(TEXT("%d|%d"),Weak->AppearanceListGeneration,Weak->bAppearanceBusy):FString();
							};
						}
						else if(Value==TEXT("maker_all_face_shapes"))
						{
							Out.Build=[this,Weak](UDreamWidget* Page)
							{
								if(!Weak.IsValid())return;
								BuildMakerAllFaceShapes(Page);
								for(int32 Index=0;Index<52;++Index)
									if(const auto* Match=Weak->ShapeSliders.FindByPredicate([Index](const auto& Slider)
										{return Slider&&!Slider->bBody&&Slider->ModBone.IsEmpty()&&Slider->Index==Index;}))
										if(auto* Row=(*Match)->GetParent())Mirror(Row,Page,false);
							};
						}
						else if(Value==TEXT("maker_makeup"))
						{
							Out.Build=[this](UDreamWidget* Page){BuildMakerMakeup(Page);};
							Out.OnEnter=[this]()
							{
								WantedTargets=TArray<FString>{TEXT("=")+(MakerFacePicker.IsEmpty()?TEXT("eyeshadow"):MakerFacePicker)};
								WantedProperties=TArray<FString>{TEXT("face.baseMakeup")};
								ApplyWantedScopes();
							};
							Out.Signature=[Weak]()
							{
								return Weak.IsValid()?FString::Printf(TEXT("%d|%d|%d|%d"),Weak->AppearanceListGeneration,Weak->PropertyGeneration,Weak->bAppearanceBusy,Weak->bPropertyBusy):FString();
							};
						}
						else if(Value==TEXT("maker_mole"))
						{
							Out.Build=[this,Weak](UDreamWidget* Page)
							{
								if(!Weak.IsValid()||!Weak->bModelLayout)return;
								const auto Picker=[this,Page,Weak](const FString& Target,const FString& LabelId)
								{
									const FString Caption=KindCaption(OKReaderT(LabelId),Target);
									if(auto* Button=MakeKindRow(Page,Target,OKReaderT(LabelId),[this,Target]()
									{
										MakerFacePicker=MakerFacePicker==Target?FString():Target;
										ShowCategory(Category,Sub);
									}))Button->PathName=TEXT("maker.face.")+Target;
									if(MakerFacePicker==Target&&Weak->AppearanceTargetKey==Target)
									{
										if(Target==TEXT("mole_layout"))Mirror(Weak->AppearanceGrid.Get(),KindRowsInto(Page,Caption),false);
										else Mirror(Weak->AppearancePanel.Get(),KindRowsInto(Page,Caption),false);
									}
								};
								Picker(TEXT("mole"),TEXT("reader.appearance.mole"));
								BuildMakerRgb(Page,TEXT("face.moleColor"),{},TEXT("reader.prop.moleColor"));
								if(MakerEyeColour==TEXT("face.moleColor"))BuildMakerRate(ColourRowsInto(Page),TEXT("face.moleColor.3"),TEXT("reader.sub.maker_mole_alpha"));
								BuildMakerRate(Page,TEXT("face.moleLayout.0"),TEXT("reader.sub.maker_mole_x"));
								BuildMakerRate(Page,TEXT("face.moleLayout.1"),TEXT("reader.sub.maker_mole_y"));
								BuildMakerRate(Page,TEXT("face.moleLayout.3"),TEXT("reader.sub.maker_mole_scale"));
								Picker(TEXT("mole_layout"),TEXT("reader.appearance.mole_layout"));
							};
							Out.OnEnter=[this]()
							{
								WantedTargets=TArray<FString>{TEXT("=")+(MakerFacePicker.IsEmpty()?TEXT("mole"):MakerFacePicker)};
								WantedProperties=TArray<FString>{TEXT("face.mole")};
								ApplyWantedScopes();
							};
							Out.Signature=[Weak]()
							{
								if(!Weak.IsValid())return FString();
								return FString::Printf(TEXT("|%d:%d:%d:%d"),Weak->bAppearanceBusy,Weak->AppearanceListGeneration,
									Weak->PropertyGeneration,Weak->bPropertyBusy);
							};
						}
						else if(Value==TEXT("maker_body_all"))
						{
							const int32 Native=BodyShapes.IsValidIndex(0)?BodyShapes[0].Sources.Num():0;
							Out.Build=[this,Weak,Native,Rows=MoveTemp(Out.Sources)](UDreamWidget* Page)
							{
								if(!Weak.IsValid()||!Weak->bModelLayout)return;
								for(int32 I=0;I<FMath::Min(Native,Rows.Num());++I)if(Rows[I].IsValid()&&IsUmgShown(Rows[I].Get()))Mirror(Rows[I].Get(),Page,false);
								const auto* BoneType=Weak->EditorProperties.FindByPredicate([](const auto& Row)
								{return Row->GetStringField(TEXT("key"))==TEXT("body.typeBone");});
								if(BoneType)
								{
									UDreamWidget* Line=MakePanel(Page,true,4.f);
									if(auto* Label=MakeControl(TEXT("Label"),Line))
									{
										Label->FixedText=OKReaderT(TEXT("reader.sub.maker_bone_type"));
										Label->SetText(Label->FixedText);Label->SetWidth(124.f);
									}
									// The row holds the type she has now: it changes without this page being built again.
									const auto Current=[Weak,Held=TWeakPtr<FJsonObject>(*BoneType)]()
									{
										const auto Row=Held.Pin();
										return Row?static_cast<int32>(Row->GetNumberField(TEXT("value"))):INDEX_NONE;
									};
									const TCHAR* Labels[]={TEXT("reader.sub.maker_bone_type1"),TEXT("reader.sub.maker_bone_type2")};
									for(int32 I=0;I<2;++I)if(auto* Radio=MakeControl(TEXT("Radio"),Line);Radio&&Radio->Radio)
									{
										Radio->FixedText=OKReaderT(Labels[I]);Radio->SetText(Radio->FixedText);
										Radio->PathName=FString::Printf(TEXT("body.typeBone.%d"),I);
										Radio->SetWidth(82.f);
										Radio->Radio->SetIsOn(I==Current());
										Radio->Pull=[I,Current](UOKDreamControl& Control)
										{
											if(Control.Radio->GetIsOn()!=(I==Current()))Control.Radio->SetIsOn(I==Current());
										};
										Radio->Push=[Weak,I,Current](const FString&,FString& Error)
										{
											if(!Weak.IsValid())return false;
											if(I==Current()||Weak->TryLiveEdit(TEXT("body.typeBone"),I,true))return true;
											auto Edit=MakeShared<FJsonObject>();
											Edit->SetStringField(TEXT("key"),TEXT("body.typeBone"));
											Edit->SetNumberField(TEXT("value"),I);
											const TArray<TSharedPtr<FJsonValue>> Edits={MakeShared<FJsonValueObject>(Edit)};
											Error=Weak->ApplyCardAction(TEXT("properties_apply"),{},{{TEXT("edits"),MakeShared<FJsonValueArray>(Edits)},
												{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!Weak->bIndependentCards)}});
											return Error.IsEmpty();
										};
									}
								}
								const FString Label=OKReaderT(TEXT("reader.appearance.body_detail")),Caption=KindCaption(Label,TEXT("body_detail"));
								if(auto* Button=MakeOwnButton(Page,Caption,[this]()
								{
									MakerFacePicker=MakerFacePicker==TEXT("body_detail")?FString():TEXT("body_detail");
									ShowCategory(Category,Sub);
								}))
								{
									Button->PathName=TEXT("maker.body.detail_kind");
									// It names the pressed one by itself, as MakeKindRow's do: the page is not built again for it.
									Button->Pull=[this,Weak,Label,Named=MakeShared<FString>(Weak->ShownAppearanceKey(TEXT("body_detail")))](UOKDreamControl& Row)
									{
										if(!Weak.IsValid())return;
										const FString Key=Weak->ShownAppearanceKey(TEXT("body_detail"));
										if(*Named==Key)return;
										*Named=Key;Row.FixedText=KindCaption(Label,TEXT("body_detail"));Row.SetText(Row.FixedText);
									};
								}
								if(MakerFacePicker==TEXT("body_detail"))Mirror(Weak->AppearancePanel.Get(),KindRowsInto(Page,Caption),false);
								BuildMakerRate(Page,TEXT("body.detailPower"),TEXT("reader.prop.detailPower"));
								BuildMakerRgb(Page,TEXT("body.skinMainColor"),{},TEXT("reader.prop.skinMainColor"));
								BuildMakerRgb(Page,TEXT("body.skinSubColor"),{},TEXT("reader.prop.skinSubColor"));
								BuildMakerRate(Page,TEXT("body.skinGlossPower"),TEXT("reader.prop.skinGlossPower"));
								const auto* DrawLine=Weak->EditorProperties.FindByPredicate([](const auto& Row)
								{return Row->GetStringField(TEXT("key"))==TEXT("body.drawAddLine");});
								if(DrawLine)
									if(auto* Button=MakeOwnToggle(Page,OKReaderT(TEXT("reader.prop.drawAddLine")),(*DrawLine)->GetBoolField(TEXT("value")),[Weak](bool bOn)
									{
										if(!Weak.IsValid()||Weak->LiveBodyRow(TEXT("body.drawAddLine"),MakeShared<FJsonValueBoolean>(bOn)))return;
										auto Edit=MakeShared<FJsonObject>();
										Edit->SetStringField(TEXT("key"),TEXT("body.drawAddLine"));Edit->SetBoolField(TEXT("value"),bOn);
										const TArray<TSharedPtr<FJsonValue>> Edits={MakeShared<FJsonValueObject>(Edit)};
										const FString Error=Weak->ApplyCardAction(TEXT("properties_apply"),{},{{TEXT("edits"),MakeShared<FJsonValueArray>(Edits)},
											{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!Weak->bIndependentCards)}});
										if(!Error.IsEmpty())Weak->ScreenNote(72,6.f,FColor::Orange,Error);
									}))Button->PathName=TEXT("body.drawAddLine");
								for(int32 I=Native;I<Rows.Num();++I)if(Rows[I].IsValid()&&IsUmgShown(Rows[I].Get()))Mirror(Rows[I].Get(),Page,false);
							};
							auto BeforeBodyPage=MoveTemp(Out.OnEnter);
							Out.OnEnter=[this,BeforeBodyPage]()
							{
								if(BeforeBodyPage)BeforeBodyPage();
								WantedTargets=TArray<FString>{TEXT("=body_detail")};
								WantedProperties=TArray<FString>{TEXT("body.typeBone"),TEXT("body.detailPower"),TEXT("body.skin"),TEXT("body.drawAddLine")};
								ApplyWantedScopes();
							};
							auto BodyBoneSignature=MoveTemp(Out.Signature);
							Out.Signature=[Weak,BodyBoneSignature]()
							{
								FString Signature=BodyBoneSignature?BodyBoneSignature():FString();
								if(!Weak.IsValid())return Signature;
								return Signature+FString::Printf(TEXT("|%d:%d"),Weak->bAppearanceBusy,Weak->AppearanceListGeneration);
							};
						}
						else if(Value==TEXT("maker_face_all"))
						{
							Out.Build=[this,Weak,Rows=MoveTemp(Out.Sources)](UDreamWidget* Page)
							{
								UOKCharacterController* Owner=Weak.Get();
								if(!Owner)return;
								LoadMakerFaceThumbs({TEXT("head"),TEXT("face_detail")});
								const bool bEditable=Owner->bModelLayout;
								auto Picker=[&](const TCHAR* Key,const TCHAR* LabelId)
								{
									const FString Label=KindCaption(OKReaderT(LabelId),Key);
									if(UOKDreamControl* Button=MakeKindRow(Page,Key,OKReaderT(LabelId),[this,Key]()
									{
										if(!Controller.IsValid()||!Controller->bModelLayout)return;
										MakerFacePicker=MakerFacePicker==Key?FString():FString(Key);
										ShowCategory(Category,Sub);
									}))
									{
										Button->PathName=FString(TEXT("maker.face."))+Key;
										if(Button->Button)Button->Button->SetIsEnabled(bEditable);
									}
									if(MakerFacePicker==Key)Mirror(Owner->AppearancePanel,KindRowsInto(Page,Label),false);
								};
								Picker(TEXT("head"),TEXT("reader.sub.maker_head_kind"));
								if(UOKDreamControl* Reset=MakeOwnButton(Page,OKReaderT(TEXT("reader.sub.maker_face_preset")),
									[Weak](){if(Weak.IsValid()&&Weak->bModelLayout)Weak->ApplyAppearanceItem(TEXT("__reset_face_preset"));}))
								{
									Reset->PathName=TEXT("maker.face.reset_preset");
									if(Reset->Button)Reset->Button->SetIsEnabled(bEditable);
								}
								for(const TWeakObjectPtr<UWidget>& Row:Rows)Mirror(Row.Get(),Page,false);
								Picker(TEXT("face_detail"),TEXT("reader.sub.maker_face_detail_kind"));
								BuildMakerRate(Page,TEXT("face.detailPower"),TEXT("reader.sub.maker_face_detail_power"));
								for(const auto& Scope:{TPair<const TCHAR*,const TCHAR*>{TEXT("body"),TEXT("Material Editor (Body)")},
									{TEXT("face"),TEXT("Material Editor (Face)")},{TEXT("all"),TEXT("Material Editor (All)")}})
								{
									if(UOKDreamControl* Entry=MakeOwnButton(Page,Scope.Value,[this,Filter=FString(Scope.Key)]()
									{
										if(!Controller.IsValid()||!Controller->bModelLayout)return;
										MakerFaceMaterialScope=MakerFaceMaterialScope==Filter?FString():Filter;
										if(!MakerFaceMaterialScope.IsEmpty())TexturesEnter();
										ShowCategory(Category,Sub);
									}))
									{
										Entry->PathName=FString(TEXT("maker.face.material."))+Scope.Key;
										if(Entry->Button)Entry->Button->SetIsEnabled(bEditable);
									}
								}
								if(!MakerFaceMaterialScope.IsEmpty())BuildMakerMaterialPage(Page,MakerFaceMaterialScope);
							};
							Out.OnEnter=[this]()
							{
								if(Controller.IsValid())Controller->SelectBoneCategory(TEXT("game_params"));
								// Fetch the head and detail catalogue for their closed selectors as well.
								WantedTargets=TArray<FString>{MakerFacePicker.IsEmpty()?FString(TEXT("head")):MakerFacePicker};
								WantedProperties=TArray<FString>{TEXT("face.detailPower")};
								ApplyWantedScopes();
							};
							Out.Signature=[this,Weak]()
							{
								const UOKCharacterController* Owner=Weak.Get();
								if(!Owner)return FString();
								FString Signature=Owner->bModelLayout?TEXT("3d"):TEXT("none");
								Signature+=TEXT("|")+(Owner->OpenedGameRoot.IsEmpty()?Owner->AppearanceRoot:Owner->OpenedGameRoot)
									// (Not while a look is only being written: nothing on the page follows it, and a page with a material open takes
									// 0.7 s to build -- it was built three times for every setting, 2026-12-23.)
									+FString::Printf(TEXT("|%d"),(Owner->bAppearanceBusy&&!Owner->bLooksWriting));
								// Not which head or detail she has: their rows show it by themselves (MakeKindRow), and the whole page
								// was built again for a click on one, 230 ms in the frame of the click.
								if(!MakerFaceMaterialScope.IsEmpty())Signature+=TEXT("|")+TexturesSignature()+TEXT("|")+MakerMaterialName+
									FString::Printf(TEXT("|%d|%d|%d|%d"),Owner->LoadGeneration,(Owner->bAppearanceBusy&&!Owner->bLooksWriting),(Owner->bPropertyBusy&&!Owner->bLooksWriting),Owner->bLoadInFlight);
								Signature+=FString::Printf(TEXT("|p%d:%d:%d"),Owner->PropertyGeneration,Owner->EditorProperties.Num(),(Owner->bPropertyBusy&&!Owner->bLooksWriting)?1:0);
								return Signature;
							};
						}
						else if(Value==TEXT("hair_slot_settings"))Out.Build=[this](UDreamWidget* Page){BuildHairSlotSettings(Page);};
						else if(Value==TEXT("maker_files"))
						{
							Out.Signature=[G](){return G->Entries.IsValidIndex(G->SelectedIndex) ? FString::FromInt(G->SelectedIndex) : FString();};
							Out.Build=[this](UDreamWidget* Page){BuildMakerFiles(Page);};
						}
						else if(Value==TEXT("maker_material_hair")||Value==TEXT("maker_material_clothes")||Value==TEXT("maker_material_accessory"))
						{
							const FString Scope=Value.RightChop(15);
							Out.Build=[this,Scope](UDreamWidget* Page){BuildMakerMaterialPage(Page,Scope);};
							Out.Signature=[this,G](){return TexturesSignature()+MakerMaterialName+
								FString::Printf(TEXT("|%d|%d|%d|%d"),G->LoadGeneration,(G->bAppearanceBusy&&!G->bLooksWriting),(G->bPropertyBusy&&!G->bLooksWriting),G->bLoadInFlight);};
						}
						else if(Value==TEXT("textures"))
						{
							Out.OnEnter=[this](){TexturesEnter();};
							Out.Signature=[this](){return TexturesSignature();};
							Out.Build=[this](UDreamWidget* Page){BuildTexturesPage(Page);};
						}
						else Bad(TEXT("不認得的 builder ")+Value);
					}
					const TArray<TSharedPtr<FJsonValue>>* Buttons=nullptr;
					if(S->TryGetArrayField(TEXT("own_buttons"),Buttons))
					{
						TArray<TPair<FString,TFunction<void()>>> Made;
						for(const TSharedPtr<FJsonValue>& B:*Buttons)
						{
							const TSharedPtr<FJsonObject>* BO=nullptr;FString Label,LabelId,Action;
							// `label_id` 與 button 項目一樣是正路（Docs/READER_I18N.md：畫面上的字從文字表來），
							// 只收 `label` 的話新按鈕要嘛寫死一種語言、要嘛整頁不建（2026-12-18 踩到：角色資訊那頁
							// 因為只寫了 `label_id` 而整頁沒建，而畫面只在「頁面定義檔有 1 個問題」裡提了一句）。
							if(!B->TryGetObject(BO)||!(*BO)->TryGetStringField(TEXT("action"),Action)){Bad(TEXT("own_buttons 每項要有 action"));continue;}
							if((*BO)->TryGetStringField(TEXT("label_id"),LabelId)&&!LabelId.IsEmpty())Label=OKReaderT(LabelId);
							else if(!(*BO)->TryGetStringField(TEXT("label"),Label)||Label.IsEmpty()){Bad(TEXT("own_buttons 每項要有 label 或 label_id"));continue;}
							// The reader's action table (OKReaderPageItems::RunAction), the one button items use.
							if(OKReaderPageItems::IsKnownAction(Action))Made.Emplace(Label,[Weak,Action](){FString Error;if(!OKReaderPageItems::RunAction(Weak.Get(),Action,Error))UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen: %s"),*Error);});
							else Bad(TEXT("不認得的 action ")+Action);
						}
						if(Made.Num())
						{
							TFunction<void(UDreamWidget*)> Before=MoveTemp(Out.Build);
							Out.Build=[this,Before,Made](UDreamWidget* Page){if(Before)Before(Page);for(const auto& B:Made)MakeOwnButton(Page,B.Key,B.Value);};
						}
					}
					const TSharedPtr<FJsonObject>* PickerSpec=nullptr;
					if(S->TryGetObjectField(TEXT("pickers"),PickerSpec))
					{
						TArray<FString> Targets,Properties;
						(*PickerSpec)->TryGetStringArrayField(TEXT("targets"),Targets);(*PickerSpec)->TryGetStringArrayField(TEXT("properties"),Properties);
						if(Targets.IsEmpty()&&Properties.IsEmpty())Bad(TEXT("pickers 的 targets 與 properties 都是空的"));
						else Pickers(Out,Targets,Properties);
					}
					FString MaterialScope,MaterialScopeKKS;
					FString RateBuilder;
					if(S->TryGetStringField(TEXT("builder"),RateBuilder)&&
						(RateBuilder==TEXT("maker_cheek_rate")||RateBuilder==TEXT("maker_nails")||
						 RateBuilder==TEXT("maker_body_all")||RateBuilder==TEXT("maker_body_paint")||RateBuilder==TEXT("maker_mole")))
					{
						auto Signature=MoveTemp(Out.Signature);
						Out.Signature=[Weak,Signature]()
						{
							const UOKCharacterController* Owner=Weak.Get();
							return (Signature?Signature():FString())+(Owner?FString::Printf(TEXT("|rate:%d:%d:%d"),
								Owner->LoadGeneration,Owner->PropertyGeneration,Owner->bPropertyBusy?1:0):FString());
						};
					}
					S->TryGetStringField(TEXT("material_scope"),MaterialScope);
					const FString& MakerUi=OKReaderUi::Active().Name;
					if(S->TryGetStringField(TEXT("material_scope_kks"),MaterialScopeKKS)&&MakerUi==TEXT("kks"))MaterialScope=MaterialScopeKKS;
					if(!MaterialScope.IsEmpty())
					{
						TFunction<void(UDreamWidget*)> Build=MoveTemp(Out.Build);
						TFunction<FString()> Signature=MoveTemp(Out.Signature);
						Out.Build=[this,G,Build,MaterialScope](UDreamWidget* Page)
						{
							if(Build)Build(Page);
							if(!G->bModelLayout)return;
							if(UOKDreamControl* Button=MakeOwnButton(Page,TEXT("Material Editor"),[this,MaterialScope]()
							{
								MakerFaceMaterialScope=MakerFaceMaterialScope==MaterialScope?FString():MaterialScope;
								ShowCategory(Category,Sub);
							}))Button->PathName=TEXT("maker.material.open");
							if(MakerFaceMaterialScope!=MaterialScope)return;
							const FString Scope=MaterialScope==TEXT("accessory/selected")
								?FString::Printf(TEXT("accessory/%d"),G->AccessorySlot):MaterialScope;
							BuildMakerMaterialPage(Page,Scope);
						};
						Out.Signature=[this,G,Signature,MaterialScope]()
						{
							FString Base=Signature?Signature():FString();
							if(MakerFaceMaterialScope!=MaterialScope)return Base;
							return Base+TEXT("|")+TexturesSignature()+TEXT("|")+MakerMaterialName+
								FString::Printf(TEXT("|%d|%d|%d|%d|%d"),G->LoadGeneration,(G->bAppearanceBusy&&!G->bLooksWriting),(G->bPropertyBusy&&!G->bLooksWriting),G->bLoadInFlight,G->AccessorySlot);
						};
					}
					bool bSkip=false;
					if(S->TryGetStringField(TEXT("needs"),Value))
					{
						if(Value==TEXT("bones"))bSkip=BoneRows.IsEmpty();
						else Bad(TEXT("不認得的 needs ")+Value);
					}
					if(bBad||bSkip)continue;
					Out.Sources.RemoveAll([](const TWeakObjectPtr<UWidget>& W){return !W.IsValid();});
					// Nothing to mirror and no page of its own (a widget this controller does not have): left out.
					if(Out.Sources.IsEmpty()&&!Out.Build)continue;
					Cat.Groups.Add(MoveTemp(Out));
				}
				Built.Add(MoveTemp(Cat));
			}
			// The registry keys the file names anywhere (items bound to data, from step 2 on): the audit checks them.
			TFunction<void(const TSharedPtr<FJsonValue>&)> Scan=[&](const TSharedPtr<FJsonValue>& V)
			{
				if(!V)return;
				if(V->Type==EJson::Object){for(const auto& F:V->AsObject()->Values){if(FString(F.Key)==TEXT("key")&&F.Value&&F.Value->Type==EJson::String)PageKeys.AddUnique(F.Value->AsString());else Scan(F.Value);}}
				else if(V->Type==EJson::Array)for(const TSharedPtr<FJsonValue>& E:V->AsArray())Scan(E);
			};
			for(const TSharedPtr<FJsonValue>& C:*CategoryList)Scan(C);
			Categories=MoveTemp(Built);
			return;
		}
	}
	FCategory Face;Face.Name=TEXT("臉");Face.Groups=ShapeGroups(false,{TEXT("臉型"),TEXT("下巴"),TEXT("臉頰"),TEXT("眉毛"),TEXT("眼睛"),TEXT("鼻子"),TEXT("嘴巴"),TEXT("耳朵")});
	for(FGroup& Each:Face.Groups)
	{
		Each.OnEnter=BoneCategory(TEXT("game_params"));
		if(Each.Name==TEXT("眉毛"))Pickers(Each,{TEXT("eyebrow")},{TEXT("eyebrow")});
		// `foreground`: 目／眉の描画前面 (face.foregroundEyes／foregroundEyebrow). Without it the rows exist in the
		// property list and show on no page, which is the same as not having them.
		// The original splits the eyes in two pages: 目 (`CvsEye01`: the eye shape sliders, the eyeline and the shadow,
		// and 描画前面) and 瞳 (`CvsEye02`: the pupil, its gradient, the white and the highlights). This group is 目; 瞳
		// is added below, because the two have nothing in common to show on one page but the word "eye".
		else if(Each.Name==TEXT("眼睛"))Pickers(Each,{TEXT("eyeline_"),TEXT("eyeshadow")},{TEXT("eyeline"),TEXT("eyeshadow"),TEXT("foreground")});
		else if(Each.Name==TEXT("臉頰"))Pickers(Each,{TEXT("cheek"),TEXT("mole")},{TEXT("cheek"),TEXT("mole")});
		else if(Each.Name==TEXT("鼻子"))Pickers(Each,{TEXT("nose")},{});
		else if(Each.Name==TEXT("嘴巴"))Pickers(Each,{TEXT("lip")},{TEXT("lip")});
	}
	// The pupil overlay textures (Material Editor overrides on the eye materials): read with eye_overlays when the page
	// opens, a tile per candidate under each slot that is drawn, and 無 to clear; a pick writes a new work card.
	{
		FGroup Overlays;Overlays.Name=TEXT("瞳孔覆蓋貼圖");Overlays.OnEnter=BoneCategory(TEXT("game_params"));
		Overlays.Signature=[G](){return FString::Printf(TEXT("%d|%d|%d|%d|%s"),G->bModelLayout?1:0,G->bLoadInFlight?1:0,G->EyeOverlayGeneration,G->bEyeOverlayBusy?1:0,*G->EyeOverlayStatus);};
		Overlays.Build=[this,G](UDreamWidget* Page){BuildEyeOverlayPage(Page);};
		int32 After=Face.Groups.IndexOfByPredicate([](const FGroup& Each){return Each.Name==TEXT("眼睛");});
		Face.Groups.Insert(MoveTemp(Overlays),After==INDEX_NONE?Face.Groups.Num():After+1);
	}
	// 眼部縮放2: the ABMX eye bones (cf_J_Eye_tz, cf_J_Eye_rz_L/R, cf_J_Eye_tx_L/R …, category FaceEyes2) as the original
	// game's eye page has them: the bone rows of 骨骼調整：眼球 with the X／Y／Z switch, without the category drop-down.
	if(BoneRows.Num())
	{
		FGroup EyeBones;EyeBones.Name=TEXT("眼部縮放2");EyeBones.bShownOnly=true;
		EyeBones.OnEnter=BoneCategory(TEXT("FaceEyes2"));
		EyeBones.Signature=[Weak=TWeakObjectPtr<UOKCharacterController>(G)]()
		{
			if(!Weak.IsValid()||!Weak->BoneCategoryCombo)return FString();
			return Weak->SelectedBoneCategory()+(Weak->BoneAxesCheck&&Weak->BoneAxesCheck->IsChecked()?TEXT("|axes"):TEXT(""));
		};
		if(G->BoneAxesCheck)EyeBones.Sources.Add(G->BoneAxesCheck.Get());
		for(UWidget* W:BoneRows)EyeBones.Sources.Add(W);
		int32 After=Face.Groups.IndexOfByPredicate([](const FGroup& Each){return Each.Name==TEXT("瞳孔覆蓋貼圖");});
		Face.Groups.Insert(MoveTemp(EyeBones),After==INDEX_NONE?Face.Groups.Num():After+1);
	}
	// 瞳 (`CvsEye02`): the pupil, gradient, white and highlights, left and right. The two copy buttons are the
	// original's, and each is ONE write of the seven fields `PupilInfo.Copy` copies -- id, both colours, the gradient
	// mask and its three numbers -- so "copy the left eye" cannot leave the gradient behind (parity doc §7.4).
	{
		FGroup Pupil;Pupil.Name=TEXT("瞳");Pupil.OnEnter=BoneCategory(TEXT("game_params"));
		Pickers(Pupil,{TEXT("pupil"),TEXT("gradation"),TEXT("eye_white"),TEXT("eye_hi_")},{TEXT("pupil"),TEXT("grad"),TEXT("white"),TEXT("hlUp"),TEXT("hlDown")});
		// 兩條建頁的路共用同一份（OKReaderPageBuilders.cpp）：pages.json 那條用 `builder: "pupil_copy"`。
		Pupil.Build=[this](UDreamWidget* Into){BuildPupilCopyButtons(Into);};
		Face.Groups.Add(MoveTemp(Pupil));
	}
	// The face's skin: head shape, skin detail and face paint (not on 臉型, the page a card opens on: entering a picker
	// page reads the card's catalog).
	{
		FGroup Skin;Skin.Name=TEXT("頭型與膚質");Skin.OnEnter=BoneCategory(TEXT("game_params"));
		Pickers(Skin,{TEXT("head"),TEXT("face_detail"),TEXT("facepaint")},{TEXT("detail"),TEXT("paint"),TEXT("skin")});
		Face.Groups.Add(MoveTemp(Skin));
	}
	Categories.Add(MoveTemp(Face));

	// Hair: the original's four pages, one per slot (`ChaFileDefine.HairKind`: back, front, side, option), plus the one
	// setting they share. Each page shows that slot's model picker and only that slot's rows, as the original does --
	// before this, every hair colour of every slot was one flat list, so "which slot am I dyeing" was unanswerable.
	//
	// The buttons are the original's, and each is ONE write: the reset buttons recompute every slot from its own base
	// colour, and the three colour-transfer buttons move a colour between the hair, the eyebrows and the underhair.
	// They go through `ApplyPropertyOps` -> ok-extract `appearance/ops.rs`, so the button, the MCP and the CLI cannot
	// disagree about what the action writes (Docs/CHARACTER_EDITOR_PARITY_HAIR_EYES.md §7).
	{
		FCategory Hair;Hair.Name=TEXT("頭髮");
		const TCHAR* SlotNames[]={TEXT("後髮"),TEXT("前髮"),TEXT("側髮"),TEXT("附加髮")};
		for(int32 Slot=0;Slot<4;++Slot)
		{
			FGroup Page;Page.Name=SlotNames[Slot];
			// `hair.parts.N` as the token: the rows of one slot are `hair.parts.N.baseColor.0` and so on, and the token
			// is matched as a substring, so this is exactly that slot and nothing else.
			Pickers(Page,{FString::Printf(TEXT("hair%d"),Slot)},{FString::Printf(TEXT("hair.parts.%d"),Slot)});
				// 四個開關與五顆按鈕：兩條建頁的路共用同一份（OKReaderPageBuilders.cpp），
				// pages.json 那條用 `builder: "hair_slot_settings"`。
				Page.Build=[this](UDreamWidget* Into){BuildHairSlotSettings(Into);};
			Hair.Groups.Add(MoveTemp(Page));
		}
		// The original's 頭髮共通: the gloss mask kind (`hair.glossId`), which is per character and not per slot.
		FGroup Common;Common.Name=TEXT("頭髮共通");Pickers(Common,{TEXT("hair_gloss")},{TEXT("glossId")});Hair.Groups.Add(MoveTemp(Common));
		{FGroup Deck;Deck.Name=TEXT("HairDeck 生成");Deck.Build=[this](UDreamWidget* Page){BuildHairDeckPage(Page);};Hair.Groups.Add(MoveTemp(Deck));}
		Categories.Add(MoveTemp(Hair));
	}
	// 材質貼圖: the PNGs MaterialEditor assigned to material properties. Not a property page -- a texture is a file,
	// not a number -- so it goes through `textures`/`textures_apply` (Docs/READER_UI_APPEARANCE_API.md §11) and each
	// row carries its own five identity fields; the page never remembers "row N", because the list's order is each
	// card's own fact. The rows arrive asynchronously, so `Signature` carries the read generation and the page is
	// built again by itself once they are in.
	{
		FCategory Tex;Tex.Name=TEXT("材質貼圖");
		FGroup Page;Page.Name=TEXT("材質貼圖");
		// 進頁動作、重建判準與整頁內容：兩條建頁的路共用同一份（OKReaderPageBuilders.cpp），
		// pages.json 那條用 `builder: "textures"`。
		Page.OnEnter=[this](){TexturesEnter();};
		Page.Signature=[this](){return TexturesSignature();};
		Page.Build=[this](UDreamWidget* Into){BuildTexturesPage(Into);};
		Tex.Groups.Add(MoveTemp(Page));
		Categories.Add(MoveTemp(Tex));
	}

	FCategory Body;Body.Name=TEXT("身子");Body.Groups=ShapeGroups(true,{TEXT("全身"),TEXT("胸部"),TEXT("軀幹"),TEXT("腰臀"),TEXT("手臂"),TEXT("腿部")});
	{
		for(FGroup& Each:Body.Groups)
		{
			Each.OnEnter=BoneCategory(TEXT("game_params"));
			if(Each.Name==TEXT("胸部"))for(UWidget* W:BustRows)Each.Sources.Add(W);
		}
		// The bone controls follow the last slider row in the same column: the category drop-down and the X／Y／Z switch
		// first. Only the rows the category shows are mirrored, the page built again when the category or the switch
		// changes: every bone row at once (骨骼調整：全部) held the frame 1.8 s (2026-11-18), so it opens on the first
		// bone category.
		FGroup Bones;Bones.Name=TEXT("骨骼");Bones.bShownOnly=true;
		Bones.Signature=[Weak=TWeakObjectPtr<UOKCharacterController>(G)]()
		{
			if(!Weak.IsValid()||!Weak->BoneCategoryCombo)return FString();
			return Weak->SelectedBoneCategory()+(Weak->BoneAxesCheck&&Weak->BoneAxesCheck->IsChecked()?TEXT("|axes"):TEXT(""));
		};
		if(G->BoneCategoryCombo)Bones.Sources.Add(G->BoneCategoryCombo.Get());
		if(G->BoneAxesCheck)Bones.Sources.Add(G->BoneAxesCheck.Get());
		for(UWidget* W:BoneRows)Bones.Sources.Add(W);
		Bones.OnEnter=[Weak=TWeakObjectPtr<UOKCharacterController>(G)]()
		{
			if(!Weak.IsValid()||!Weak->BoneCategoryCombo)return;
			if(UOKCharacterController::BoneCategoryIsBones(Weak->SelectedBoneCategory()))return;
			for(int32 I=0;I<Weak->BoneCategoryCombo->GetOptionCount();++I)
				if(UOKCharacterController::BoneCategoryIsBones(Weak->BoneCategoryKeyAt(I))){Weak->BoneCategoryCombo->SetSelectedIndex(I);return;}
		};
		if(Bones.Sources.Num())Body.Groups.Add(MoveTemp(Bones));
		if(G->PregnancyBox){Body.Groups.Add(Group(TEXT("懷孕"),{G->PregnancyBox.Get()}));Body.Groups.Last().OnEnter=BoneCategory(TEXT("belly"));}
		// The body's skin: detail, tan lines, nipples, underhair, body paint.
		FGroup Skin;Skin.Name=TEXT("皮膚");
		Pickers(Skin,{TEXT("body_detail"),TEXT("sunburn"),TEXT("nipple"),TEXT("underhair"),TEXT("bodypaint")},{TEXT("body."),TEXT("sunburn"),TEXT("nip"),TEXT("underhair")});
		Body.Groups.Add(MoveTemp(Skin));
	}
	Categories.Add(MoveTemp(Body));

	FCategory Clothes;Clothes.Name=TEXT("衣服");
	for(UOKDrawerButton* D:G->MotionDrawers)if(D&&D->Key==TEXT("Clothes")){Clothes.Groups.Add(Group(TEXT("穿著狀態"),{D->Body.Get()}));Clothes.Groups.Last().OnEnter=OpenDrawer(D);}
	Clothes.Groups.Add(Group(TEXT("服裝"),{G->OutfitCombo?static_cast<UWidget*>(G->OutfitCombo->GetParent()):nullptr,G->OutfitNav.Get()}));
	Clothes.Groups.Add(Group(TEXT("布料物理"),{G->PhysicsCombo?static_cast<UWidget*>(G->PhysicsCombo->GetParent()):nullptr}));
	{FGroup Pick;Pick.Name=TEXT("外觀選擇");Pickers(Pick,{TEXT("clothes"),TEXT("pattern"),TEXT("emblem"),TEXT("sub")},{});Clothes.Groups.Add(MoveTemp(Pick));}
	{FGroup Colours;Colours.Name=TEXT("顏色與設定");Pickers(Colours,{},{TEXT("clothes")});Clothes.Groups.Add(MoveTemp(Colours));}
	for(FGroup& Each:Clothes.Groups)Each.Sources.RemoveAll([](const TWeakObjectPtr<UWidget>& W){return !W.IsValid();});
	Categories.Add(MoveTemp(Clothes));

	// Accessories: the slot first (配件欄 1 … 額外配件欄 N), then that slot's category and model; a new slot; the slots'
	// colours, offsets and bones; and the detailed editor whole (全部屬性).
	FCategory Accessory;Accessory.Name=TEXT("配件");
	{
		FGroup Slots;Slots.Name=TEXT("飾品");
		if(G->AppearancePanel)Slots.Sources.Add(G->AppearancePanel.Get());
		Slots.OnEnter=[this,Weak=TWeakObjectPtr<UOKCharacterController>(G)](){if(!Weak.IsValid())return;WantedTargets=TArray<FString>{Weak->AccessorySlotScope()};ApplyWantedScopes();};
		Slots.Build=[this](UDreamWidget* Page)
		{
			TWeakObjectPtr<UOKCharacterController> Weak(Controller);
			MakeOwnButton(Page,TEXT("新增飾品欄位"),[Weak](){if(Weak.IsValid())Weak->OnAddAccessorySlot();});
		};
		Accessory.Groups.Add(MoveTemp(Slots));
	}
	{FGroup Settings;Settings.Name=TEXT("飾品顏色與位置");Pickers(Settings,{},{TEXT("accessory"),TEXT("飾品")});Accessory.Groups.Add(MoveTemp(Settings));}
	// The property editor reads the card when opened; the empty token list is "all" here, so its scope is cleared by hand.
	{
		FGroup All=Group(TEXT("全部屬性"),{G->PropertyPanel.Get()});
		All.OnEnter=[this](){WantedProperties=TArray<FString>();ApplyWantedScopes();};
		Accessory.Groups.Add(MoveTemp(All));
	}
	Categories.Add(MoveTemp(Accessory));

	FCategory Info;Info.Name=TEXT("角色資訊");
	Info.Groups.Add(Group(TEXT("角色"),{G->InspectCol.Get()}));
	// The card wall's info column, collapsed once a card is open (SetModelLayout); the UMG layer is see-through and never
	// hit-tested, so showing it again only gives this page its mirror.
	Info.Groups.Last().OnEnter=[Weak=TWeakObjectPtr<UOKCharacterController>(G)](){if(Weak.IsValid()&&Weak->InspectCol)Weak->InspectCol->SetVisibility(ESlateVisibility::SelfHitTestInvisible);};
	Categories.Add(MoveTemp(Info));

	FCategory Cards;Cards.Name=TEXT("人物卡總欄");Cards.Tab=1;
	Cards.Groups.Add(Group(TEXT("人物卡"),{G->CardCol.Get()}));
	{FGroup Breed;Breed.Name=TEXT("配種");Breed.Build=[this](UDreamWidget* Page){BuildBreedPage(Page);};Cards.Groups.Add(MoveTemp(Breed));}
	Categories.Add(MoveTemp(Cards));

	FCategory ClothesCards;ClothesCards.Name=TEXT("衣服卡總欄");ClothesCards.Tab=2;
	ClothesCards.Groups.Add(Group(TEXT("服裝卡"),{static_cast<UWidget*>(Named(TEXT("OkClothesRow")))}));
	ClothesCards.Groups.Last().Build=[this](UDreamWidget* Page){BuildCardGrid(Page,true);};
	Categories.Add(MoveTemp(ClothesCards));

	FCategory Settings;Settings.Name=TEXT("設定／介面");Settings.NameId=TEXT("reader.page.settings");Settings.Tab=3;
	// The game folder (where zipmods are looked for) and the local library: a page of the screen's own, first.
	{FGroup Folders;Folders.Name=TEXT("遊戲目錄");Folders.Build=[this](UDreamWidget* Page){BuildGameRootPage(Page);};Settings.Groups.Add(MoveTemp(Folders));}
	{FGroup Rate;Rate.Name=TEXT("介面更新率");Rate.Build=[this](UDreamWidget* Page){BuildUIRatePage(Page);};Settings.Groups.Add(MoveTemp(Rate));}
	{FGroup Style;Style.Name=TEXT("介面風格");Style.Build=[this](UDreamWidget* Page){BuildUiSetPage(Page);};Settings.Groups.Add(MoveTemp(Style));}
	for(UOKDrawerButton* D:G->MotionDrawers)if(D&&D->Key==TEXT("Lighting")){Settings.Groups.Add(Group(TEXT("光影"),{D->Body.Get()}));Settings.Groups.Last().OnEnter=OpenDrawer(D);}
	// The style box shows only under the bone category 角色風格 (OKGalleryBoneControls): this page selects it.
	if(G->StyleBox){Settings.Groups.Add(Group(TEXT("角色風格"),{G->StyleBox.Get()}));Settings.Groups.Last().OnEnter=BoneCategory(TEXT("style"));}
	// The physics controls sit loose in the animation column, each after its caption: those pairs, not the whole column.
	{
		TArray<UWidget*> Physics;
		for(UWidget* W:{static_cast<UWidget*>(G->PhysicsBackendCombo.Get()),static_cast<UWidget*>(G->PhysicsSoftnessSlider.Get()),static_cast<UWidget*>(G->PhysicsWeightSlider.Get()),static_cast<UWidget*>(G->PhysicsTailSlider.Get())})
		{
			if(!W)continue;
			if(UPanelWidget* P=W->GetParent()){const int32 I=P->GetChildIndex(W);if(I>0&&Cast<UTextBlock>(P->GetChildAt(I-1)))Physics.Add(P->GetChildAt(I-1));}
			Physics.Add(W);
		}
		Settings.Groups.Add(Group(TEXT("物理"),Physics));
	}
	// 介面: 顯示字級 (the font size row, caption and number) scales this screen (UiScaleOf). The UMG panel width has the
	// screen's own drag handle instead.
	if(G->EditorFontInput&&G->EditorFontInput->GetParent())Settings.Groups.Add(Group(TEXT("介面"),{static_cast<UWidget*>(G->EditorFontInput->GetParent())}));
	// Each of these pages has the same name id as the page files give it (reader.page.*), so the rail and the
	// titles read out of the text table here too.
	{
		static const TMap<FString,FString> Ids={{TEXT("遊戲目錄"),TEXT("reader.page.game_root")},{TEXT("介面更新率"),TEXT("reader.page.ui_rate")},
			{TEXT("介面風格"),TEXT("reader.page.ui_set")},{TEXT("光影"),TEXT("reader.page.lighting")},{TEXT("角色風格"),TEXT("reader.page.character_style")},
			{TEXT("物理"),TEXT("reader.page.physics")},{TEXT("介面"),TEXT("reader.page.interface")}};
		for(FGroup& Each:Settings.Groups)if(Each.NameId.IsEmpty())if(const FString* Id=Ids.Find(Each.Name))Each.NameId=*Id;
	}
	for(FGroup& Each:Settings.Groups)Each.Sources.RemoveAll([](const TWeakObjectPtr<UWidget>& W){return !W.IsValid();});
	Settings.Groups.RemoveAll([](const FGroup& Each){return Each.Sources.IsEmpty()&&!Each.Build;});
	Categories.Add(MoveTemp(Settings));
}

FString UOKReaderScreen::PagesFile() const
{
	// A UI set may bring its own information architecture (the Swiss set gathers the pages into fewer); the others read
	// the shared file.
	const FString& Own=OKReaderUi::Active().PagesFile;
	// A packaged stage carries only the Config it was staged with: the launcher names the checkout's file.
	FString Named;
	if(FParse::Value(FCommandLine::Get(),TEXT("-ReaderPages="),Named)&&!Named.IsEmpty())
	{
		// What it names is the SHARED file. A set that has pages of its own still wants its own, so look for them
		// beside the file named and fall back to it only when they are not there. Without this every set the
		// launcher starts reads the shared pages -- which is how the Swiss set ran on the shared 41-page layout
		// instead of its own 32-page one from the day it was added until this was measured (2026-11-28, with
		// "ok.ReaderScreen pages": both sets answered `file .../pages.json, 43 pages`).
		if(Own.IsEmpty())return Named;
		const FString Beside=FPaths::GetPath(Named)/FPaths::GetCleanFilename(Own);
		return IFileManager::Get().FileExists(*Beside)?Beside:Named;
	}
	return FPaths::ConvertRelativePathToFull(FPaths::ProjectConfigDir()/(Own.IsEmpty()?TEXT("ReaderEditor/pages.json"):*Own));
}

void UOKReaderScreen::ShowPagesErrors(UDreamWidget* Page)
{
	if(PagesErrors.IsEmpty()||!Page)return;
	UOKDreamControl* L=MakeControl(TEXT("Label"),Page);if(!L)return;
	FString Say=FString::Printf(TEXT("頁面定義檔有 %d 個問題："),PagesErrors.Num());
	for(const FString& E:PagesErrors)Say+=TEXT("\n・")+E;
	L->FixedText=Say;L->SetText(Say);
	if(UDreamText* T=TextOf(L->Label.Get()))T->SetColor(FColor(255,70,70));
	if(UDreamPanelSlot* Slot=L->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);
}

void UOKReaderScreen::ReloadPages(const FString& Mode,FOutputDevice& Out)
{
	if(Mode==TEXT("builtin"))bBuiltinPages=true;
	else if(Mode==TEXT("file"))bBuiltinPages=false;
	else if(!Mode.IsEmpty()){Out.Log(TEXT("pages: builtin | file (empty: report)"));return;}
	if(!Mode.IsEmpty()){BuildCategories();ShowTab(Tab);}
	int32 Pages=0;for(const FCategory& C:Categories)Pages+=FMath::Max(1,C.Groups.Num());
	Out.Logf(TEXT("pages: %s, %d categories, %d pages, %d problems, %d registry keys named"),*PagesSource,Categories.Num(),Pages,PagesErrors.Num(),PageKeys.Num());
	for(const FString& E:PagesErrors)Out.Log(TEXT("  ")+E);
}

void UOKReaderScreen::BuildDrawers()
{
	UOKCharacterController* G=Controller.Get();if(!G||!RightScroll)return;
	if(OutfitBarHost&&G->OutfitCombo)Mirror(G->OutfitCombo.Get(),OutfitBarHost,false);
	if(FileBarHost)
	{
		OwnLabel(TEXT("reader.sub.character_card"), MakeOwnButton(FileBarHost, OKReaderT(TEXT("reader.sub.character_card")),
			[this](){ShowTab(1);}));
		OwnLabel(TEXT("reader.sub.card_face"), MakeOwnButton(FileBarHost, OKReaderT(TEXT("reader.sub.card_face")),
			[this]()
			{
				const int32 System=Categories.IndexOfByPredicate([](const FCategory& C){return C.NameId==TEXT("reader.page.maker_system");});
				if(!Categories.IsValidIndex(System))return;
				const int32 Capture=Categories[System].Groups.IndexOfByPredicate(
					[](const FGroup& Page){return Page.NameId==TEXT("reader.sub.card_face");});
				if(Capture!=INDEX_NONE)ShowCategory(System,Capture);
			}));
		if(UWidget* Save=G->WidgetTree->FindWidget(TEXT("ModelApngSave")))Mirror(Save,FileBarHost,true);
		// A row (the other sets) shares the width; a column (KK / KKS, one button a row) gives each the whole of it.
		const bool bFileRow=Cast<UDreamLayoutContainerHorizontalBox>(FileBarHost->GetLayoutContainer())!=nullptr;
		for(UDreamWidget* Button:FileBarHost->GetChildren())if(Button)
		{
			Button->SetWidth(0);
			if(auto* Slot=Button->GetPanelSlot()){if(bFileRow)Slot->SetSizeRule(EDreamPanelSizeRule::Fill);else Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Fill);}
			// One line each, shrunk to fit: in a 192-wide panel (the KK set) 卡面重拍 wrapped a character a line.
			if(auto* Control=Cast<UOKDreamControl>(Button))if(UDreamText* T=TextOf(Control->Label))
			{
				T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::Ellipsis);
				T->SetBestFit(true);T->SetBestFitMinSize(10.f);
			}
		}
	}
	// The sketch (2026-11-18, again 11-18 noon): the titled drawers on top, folded, then the editor's own button block.
	// A set whose right column is meant to be read as a tool panel rather than a list of titles opens them instead
	// (bDrawersOpen): the titles still fold them, the column just does not start empty.
	const auto& Style=OKReaderUi::Active().Style;
	if(Style.bMakerLayout)
	{
		BuildMakerPreviewPanel();
	}
	else
	{
		for(UOKDrawerButton* D:G->MotionDrawers)
		{
			if(!D||D->Key==TEXT("Clothes")||D->Key==TEXT("Lighting"))continue;
			const bool bOpenDrawers=Style.bDrawersOpen;
			UOKDreamControl* Drawer=MakeControl(TEXT("Drawer"),RightScroll);if(!Drawer)continue;
			Drawer->Body=MakePanel(RightScroll,false,6.f);
			if(D->bOpen!=bOpenDrawers)D->SetOpen(bOpenDrawers,false);
			Drawer->Source=D;Drawer->SetOpen(bOpenDrawers);Drawers.Add(Drawer);
			if(D->Body)Mirror(D->Body,Drawer->Body,false);
			Drawer->Sync();
		}
	}
	// The editor's own buttons, below the drawers (the user: "this belongs here").
	if(UOKDreamControl* Main=MakeControl(TEXT("Drawer"),RightScroll))
	{
		Main->FixedText=OKReaderT(TEXT("reader.page.editor_drawer"));Main->SetText(Main->FixedText);OwnLabel(TEXT("reader.page.editor_drawer"),Main);Main->Body=MakePanel(RightScroll,false,6.f);Main->SetOpen(!Style.bMakerLayout);Drawers.Add(Main);
		UDreamWidget* Grid=MakePanel(Main->Body,false,6.f);
		// Equal columns, one line each: a long label (重設到預設值, 進入1對1互動場景) shrinks to fit instead of wrapping
		// and making its row taller than the others. How many share a row is the set's (FStyle::ActionColumns): three
		// on a 440-wide panel, fewer on a narrower one, where 進入1對1互動場景 cannot shrink to a third of the width and
		// ran over its neighbour -- which is invisible while the buttons are filled and plain once they are not.
		const int32 Columns=FMath::Max(1,OKReaderUi::Active().Style.ActionColumns);
		static const TCHAR* const Actions[]={
			TEXT("ResetAllShapes"),TEXT("ShapeLoad3D"),TEXT("BackGallery"),
			TEXT("EditorInteraction"),TEXT("EditorStudio"),TEXT("EditorStudioTimeline"),
			TEXT("ModelApngSave"),TEXT("EditorSaveKks"),TEXT("EditorHands"),TEXT("EditorOpenSaveFolder")};
		UDreamWidget* R=nullptr;int32 InRow=Columns;
		for(const TCHAR* Name:Actions)
		{
			if(FileBarHost && FCString::Strcmp(Name,TEXT("ModelApngSave"))==0)continue;
			UWidget* W=G->WidgetTree->FindWidget(FName(Name));if(!W)continue;
			if(InRow>=Columns){R=MakePanel(Grid,true,6.f);InRow=0;}
			const int32 Before=R->GetChildren().Num();Mirror(W,R,true);
			if(R->GetChildren().Num()<=Before)continue;
			++InRow;
			UDreamWidget* B=R->GetChildren().Last();B->SetWidth(0);
			if(auto* Slot=B->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
			if(auto* Control=Cast<UOKDreamControl>(B))if(UDreamText* T=TextOf(Control->Label))
			{
				// Ellipsis and not HorizontalOverflow: a label that still does not fit after shrinking to 12 is cut
				// short instead of being painted over the button beside it.
				T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::Ellipsis);
				// Down to 10, the smallest the package allows (design/tokens.json type: 10-12 and nothing else): at
				// 12 the longest label, 進入1對1互動場景, does not fit half of a 279-wide panel and loses its tail.
				T->SetBestFit(true);T->SetBestFitMinSize(10.f);
			}
		}
		if(G->OutfitCombo&&!OutfitBarHost)Mirror(G->OutfitCombo.Get(),Grid,false);
		if(G->PhysicsCombo)Mirror(G->PhysicsCombo.Get(),Grid,false);
	}
}

void UOKReaderScreen::BuildCameraBar()
{
	if(!CameraBarHost)return;
	auto View=[this](float Yaw,float Pitch,float Distance,int32 Focus)
	{
		UOKCharacterController* G=Controller.Get();AKKPreviewActor* A=G?G->PreviewActor.Get():nullptr;if(!A)return;
		A->FrameCurrentPoseRealtime();	// no CPU-skinned readback (a package crashed in CacheVertices)
		const FVector Base=A->OrbitFocus;const float Full=A->OrbitDistance*(Focus==0?OKReaderUi::Active().Style.FrameDistance:1.f);
		// Focus: 0 whole body, 1 upper body, 2 face, 3 legs.
		if(Focus>0&&A->BodySkel)
		{
			const FName Bone=Focus==2?FName(TEXT("cf_j_head")):Focus==1?FName(TEXT("cf_j_spine03")):FName(TEXT("cf_j_leg01_L"));
			const FVector At=A->BodySkel->GetBoneLocation(Bone,EBoneSpaces::WorldSpace);
			if(!At.ContainsNaN()&&!At.IsNearlyZero())A->OrbitFocus=FVector(Base.X,Base.Y,At.Z+(Focus==2?6.f:0.f));
		}
		// OrbitYaw is the camera's bearing around her (0 = in front): set, not added, so 背面 twice stays behind her; NAN
		// (the framing buttons) keeps the side the camera is on.
		if(!FMath::IsNaN(Yaw)){A->OrbitYaw=Yaw;}A->OrbitPitch=Pitch;A->OrbitDistance=Full*Distance;A->ApplyOrbitCamera();
	};
	OwnLabel(TEXT("reader.capture.view_full"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_full")),[View](){View(NAN,0,1,0);}));
	OwnLabel(TEXT("reader.capture.view_half"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_half")),[View](){View(NAN,0,.55f,1);}));
	OwnLabel(TEXT("reader.capture.view_face"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_face")),[View](){View(NAN,0,.22f,2);}));
	OwnLabel(TEXT("reader.capture.view_legs"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_legs")),[View](){View(NAN,0,.6f,3);}));
	OwnLabel(TEXT("reader.capture.view_front"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_front")),[View](){View(0,0,1,0);}));
	OwnLabel(TEXT("reader.capture.view_left"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_left")),[View](){View(-90,0,1,0);}));
	OwnLabel(TEXT("reader.capture.view_right"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_right")),[View](){View(90,0,1,0);}));
	OwnLabel(TEXT("reader.capture.view_back"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_back")),[View](){View(180,0,1,0);}));
	OwnLabel(TEXT("reader.capture.view_top"),MakeOwnButton(CameraBarHost,OKReaderT(TEXT("reader.capture.view_top")),[View](){View(NAN,35,1,0);}));
	// The bar is as wide as the 3D view between the panels: the buttons share what is over their own width, and
	// SetLeftWidth keeps the left panel from squeezing the view below that (they would run under the right panel).
	// Two characters each, on one line: at the narrowest view each keeps 64 design pixels (two 20 px glyphs and the
	// button's 12 px padding each side); the label never wraps (a squeezed one went vertical).
	CameraBarWidth=20.f;
	for(UDreamWidget* B:CameraBarHost->GetChildren())if(B)
	{
		B->SetWidth(40.f);CameraBarWidth+=64.f+6.f;
		if(UDreamPanelSlot* Slot=B->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
		if(auto* Control=Cast<UOKDreamControl>(B))if(UDreamText* T=TextOf(Control->Label)){T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::HorizontalOverflow);}
	}
}

void UOKReaderScreen::BuildPluginTools()
{
	UOKCharacterController* G=Controller.Get();if(!G||!PluginHost)return;
	if(G->FpsText)Mirror(G->FpsText,PluginHost,true);
	if(UWidget* Fps=G->WidgetTree->FindWidget(TEXT("ReaderFps")))if(Fps!=G->FpsText)Mirror(Fps,PluginHost,true);
}

void UOKReaderScreen::ClearCardTiles()
{
	// The card tiles let go of their pictures before the tiles and the textures go: no brush is left pointing at a
	// texture the next collection frees, whenever DreamGUI actually releases the destroyed tiles.
	for(UOKDreamControl* Tile:CardButtons)if(IsValid(Tile)&&Tile->Picture)
		if(auto* Image=Cast<UDreamImage>(Tile->Picture->GetVisual())){FDreamUIImageBrush Brush=Image->GetBrush();Brush.SetResourceObject(nullptr);Image->SetBrush(Brush);}
	CardButtons.Reset();CardTexts.Reset();CardEntries.Reset();ShownCardSelection=INDEX_NONE;
	for(UTexture2D* T:CardThumbs)GiveBackThumb(T);
	CardThumbs.Reset();CardPaths.Reset();CardThumbLoading.Reset();ThumbsInFlight=0;++ThumbGeneration;
	*ThumbCancel=true;ThumbCancel=MakeShared<FThreadSafeBool>(false);
}

void UOKReaderScreen::ClearPage()
{
	ClearCardTiles();
	CardGrid=nullptr;GridCount.Reset();ClothesModeButton.Reset();bClothesGrid=false;BreedLabel.Reset();HairDeckLabel.Reset();
	for(UDreamWidget* W:PageWidgets)if(IsValid(W))W->DestroyWidget();
	PageWidgets.Reset();
	// The colour window belongs to the page that filled it.
	if(ColourHost)for(UDreamWidget* W:TArray<UDreamWidget*>(ColourHost->GetChildren()))if(IsValid(W))W->DestroyWidget();
	if(ColourWindow)ColourWindow->SetShown(false);
	// So does the kind window.
	if(UDreamWidget* Kinds=KindScroll?KindScroll->GetContentNode():nullptr)
		for(UDreamWidget* W:TArray<UDreamWidget*>(Kinds->GetChildren()))if(IsValid(W))W->DestroyWidget();
	if(KindWindow)KindWindow->SetShown(false);
	ShownPageHeight=-1.f;
	for(UOKDreamControl* B:SubButtons)if(IsValid(B))B->DestroyWidget();
	SubButtons.Reset();
	WantedTargets.Reset();WantedProperties.Reset();
	RootInput.Reset();RootStatus.Reset();LibraryInput.Reset();LibraryStatus.Reset();++RootCheckGeneration;
	Controls.RemoveAll([](const TObjectPtr<UOKDreamControl>& C){return !IsValid(C);});
	Panels.RemoveAll([](const FOKDreamMirrorPanel& P){return !P.Target.IsValid()||!IsValid(P.Target.Get());});
}

// The card list marks the card the reader has (the one whose name is at the bottom right): a sign before its name, the
// others dimmed a little.
void UOKReaderScreen::MarkCurrentCard()
{
	UOKCharacterController* G=Controller.Get();if(!G||CardButtons.IsEmpty()||bClothesGrid)return;
	const int32 Current=G->SelectedIndex;const int32 Unopenable=G->UnopenableCards.Num();
	if(Current==ShownCardSelection&&Unopenable==ShownUnopenable)return;
	ShownCardSelection=Current;ShownUnopenable=Unopenable;
	// A card that could not be read or opened stays in the list, marked (pressing it again tries again).
	for(int32 I=0;I<CardButtons.Num();++I)if(UOKDreamControl* B=CardButtons[I];IsValid(B)&&CardTexts.IsValidIndex(I))
	{
		const bool bBad=CardPaths.IsValidIndex(I)&&G->UnopenableCards.Contains(CardPaths[I]);
		// U+00A0 after the mark: the line breaks inside a long name rather than leave the mark alone on its own line.
		const bool bCurrent=CardEntries.IsValidIndex(I)&&CardEntries[I]==Current;
		B->FixedText=(bCurrent?TEXT("▶ "):TEXT(""))+(bBad?OKReaderT(TEXT("reader.cards.unopenable")):FString())+CardTexts[I];B->SetText(B->FixedText);
		B->SetRenderOpacity(bCurrent||bBad?1.f:.72f);
		// The same mark the picture picker's tiles carry: on paper, 72% of one colour thumbnail beside 100% of
		// another is not a mark anyone reads.
		B->ShowChosen(bCurrent);
	}
}

void UOKReaderScreen::ShowNotice(int32 Key,float Seconds,const FColor& Color,const FString& Text)
{
	UE_LOG(LogTemp,Display,TEXT("ok.ReaderScreen notice: %s"),*Text.Replace(TEXT("\n"),TEXT(" | ")));
	if(Text.IsEmpty()){Notes.Remove(Key);return;}
	FNote& N=Notes.FindOrAdd(Key);N.Text=Text.TrimEnd();N.Color=Color;N.Until=FPlatformTime::Seconds()+FMath::Max(Seconds,.5f);N.Order=++NoteOrder;
}

// The progress bar above the notice: whatever action the person started is still running after half a second
// (OKBusyProgress.h), what step it is on and how far along. Work that cannot say how far along it is gets a sweeping
// bar rather than a made-up percentage; the elapsed seconds are always real.
void UOKReaderScreen::TickBusy()
{
	if(!Busy)return;
	OKBusy::FJob Job;
	const bool bShow=OKBusy::Current(Job)&&Job.Elapsed()>=OKBusy::ShowAfterSeconds;
	if(!bShow)
	{
		if(bBusyShown){bBusyShown=false;ShownBusy.Reset();ShownBusyPercent=-1.f;Busy->SetShown(false);if(Notice)Notice->SetVerticalAnchoredPosition(NoticeTop);}
		return;
	}
	// At most ten times a second: the bar is read, not watched frame by frame, and this builds a string each time.
	const double Now=FPlatformTime::Seconds();
	if(bBusyShown&&Now<NextBusyAt)return;
	NextBusyAt=Now+.1;
	FString Text=Job.Label;
	if(!Job.Stage.IsEmpty())Text+=TEXT(" · ")+Job.Stage;
	if(Job.Done>=0.f)Text=FString::Printf(TEXT("%d%%　%s"),FMath::Clamp(FMath::RoundToInt(Job.Done*100.f),0,100),*Text);
	Text+=OKReaderMsg(TEXT("reader.busy.seconds"),OKReaderArgs(TEXT("seconds"),FMath::RoundToInt(Job.Elapsed())));
	if(Text!=ShownBusy)
	{
		ShownBusy=Text;
		if(UDreamText* T=TextOf(BusyText))T->SetText(FText::FromString(Text));
	}
	if(BusyBar)
	{
		const bool bSweep=Job.Done<0.f;
		if(BusyBar->GetIsMarquee()!=bSweep)BusyBar->SetIsMarquee(bSweep);
		const float Percent=bSweep?0.f:FMath::Clamp(Job.Done,0.f,1.f);
		if(!FMath::IsNearlyEqual(ShownBusyPercent,Percent,1e-3f)){ShownBusyPercent=Percent;BusyBar->SetPercent(Percent);}
	}
	if(!bBusyShown)
	{
		bBusyShown=true;Busy->SetShown(true);
		// The notice moves down out of the bar's way; TickNotice sizes it from there.
		if(Notice)Notice->SetVerticalAnchoredPosition(NoticeTop-(Busy->GetHeight()+8.f));
	}
}

// Every action running now, whether or not the bar is up yet: "載入3D 2.4s 0.62 建立顯示 | 配種 11.0s -" ("-" is a
// step the work cannot put a number on). "-" alone when nothing runs. This is what a script checks instead of a
// screenshot; the bar itself only shows the newest, and only after half a second.
FString UOKReaderScreen::BusyState() const
{
	const TArray<OKBusy::FJob> Jobs=OKBusy::Running();
	if(Jobs.IsEmpty())return TEXT("-");
	TArray<FString> Parts;
	for(const OKBusy::FJob& J:Jobs)
	{
		FString Done=J.Done>=0.f?FString::Printf(TEXT("%.2f"),J.Done):FString(TEXT("-"));
		Parts.Add(FString::Printf(TEXT("%s %.1fs %s%s"),*J.Label,J.Elapsed(),*Done,J.Stage.IsEmpty()?TEXT(""):*(TEXT(" ")+J.Stage)));
	}
	return FString::Join(Parts,TEXT(" | "));
}

FString UOKReaderScreen::NoticeState() const
{
	TArray<const FNote*> Due;for(const auto& P:Notes)Due.Add(&P.Value);
	Due.Sort([](const FNote& A,const FNote& B){return A.Order<B.Order;});
	FString Out;for(const FNote* N:Due){if(!Out.IsEmpty())Out+=TEXT("\n");Out+=N->Text;}
	return Out;
}

// The notice under the camera bar: the reports still due, oldest first, coloured after the latest, as tall as its lines.
// A report's colour on a light panel: a warning keeps a red, everything else becomes ink. "Reddish" is red clearly
// ahead of green and blue, which catches FColor::Red and the softer (255,70,70) and leaves orange and yellow -- both
// of which carry a high green -- as ordinary reports, since the controller uses them for progress, not for trouble.
static FColor NoticeOnPaper(const FColor& Wanted)
{
	const bool bWarning=Wanted.R>160&&Wanted.G<110&&Wanted.B<110;
	return bWarning?FColor(218,41,28,255):FColor(0,0,0,255);
}

void UOKReaderScreen::TickNotice()
{
	const double Now=FPlatformTime::Seconds();
	for(auto It=Notes.CreateIterator();It;++It)if(It->Value.Until<=Now)It.RemoveCurrent();
	const FString Text=NoticeState();
	if(!Notice)return;
	if(Text.IsEmpty()){ShownNotice.Reset();if(bNoticeShown){bNoticeShown=false;Notice->SetShown(false);}return;}
	if(Text==ShownNotice&&bNoticeShown)return;
	ShownNotice=Text;bNoticeShown=true;
	const FNote* Latest=nullptr;for(const auto& P:Notes)if(!Latest||P.Value.Order>Latest->Order)Latest=&P.Value;
	if(UDreamText* T=TextOf(NoticeText))
	{
		T->SetText(FText::FromString(Text));
		// The reports come in the colours the controller has always used -- cyan, yellow, orange, green, white -- which
		// were picked to read on the dark interface. On a light one most of them are barely there (2026-11-28: a yellow
		// 正在打開 C003.png on paper), and the reader says everything through this box. A set with a light panel maps
		// them onto its own palette instead: anything reddish stays a warning in its red, everything else is its ink.
		if(Latest)T->SetColor(OKReaderUi::Active().Style.bNoticeOnPaper?NoticeOnPaper(Latest->Color):Latest->Color.WithAlpha(255));
		const float Width=FMath::Max(120.f,Notice->GetWidth()-28.f);
		const float Height=T->GetPreferredSizeWithin(FDreamMeasureSpec::Exactly(Width),FDreamMeasureSpec::Undefined()).Y;
		Notice->SetHeight(FMath::Max(44.f,Height+12.f));
	}
	Notice->SetShown(true);
}

namespace OKReaderThumbs
{
	// The card's own picture: a card file is a PNG (an OK card an APNG) whose default image is the card face. Only the
	// image chunks are read -- an OK card carries its resources in chunks of tens of megabytes after them -- and the
	// picture is scaled to the tile on this worker, so the game thread only makes a small texture.
	struct FThumb {int32 Width=0,Height=0;TArray<uint8> Bgra;};
	// Wrappers is looked up on the game thread before the task starts (module loading is not for workers); Cancelled is
	// the list's own flag, raised when the list is rebuilt, so a stale decode stops before the expensive part.
	FThumb Decode(IImageWrapperModule* Wrappers,const FString& Path,int32 MaxWidth,int32 MaxHeight,const TSharedRef<FThreadSafeBool>& Cancelled)
	{
		FThumb Out;
		if(!Wrappers||*Cancelled)return Out;
		TUniquePtr<IFileHandle> File(FPlatformFileManager::Get().GetPlatformFile().OpenRead(*Path));
		if(!File)return Out;
		static const uint8 Signature[8]={137,80,78,71,13,10,26,10};
		TArray<uint8> Png;Png.Append(Signature,8);
		uint8 Head[8];
		if(!File->Read(Head,8)||FMemory::Memcmp(Head,Signature,8)!=0)return Out;
		bool bSawData=false;
		while(File->Read(Head,8))
		{
			const uint32 Length=(uint32(Head[0])<<24)|(uint32(Head[1])<<16)|(uint32(Head[2])<<8)|uint32(Head[3]);
			const FAnsiString Type=FAnsiString::ConstructFromPtrSize(reinterpret_cast<const ANSICHAR*>(Head+4),4);
			const bool bKeep=Type==ANSITEXTVIEW("IHDR")||Type==ANSITEXTVIEW("PLTE")||Type==ANSITEXTVIEW("tRNS")||Type==ANSITEXTVIEW("IDAT");
			if(Type==ANSITEXTVIEW("IEND")||(bSawData&&Type!=ANSITEXTVIEW("IDAT")))break;	// the default image's data is one run
			if(bKeep)
			{
				if(Length>64u*1024*1024)return Out;
				const int32 At=Png.Num();Png.AddUninitialized(8+Length+4);FMemory::Memcpy(Png.GetData()+At,Head,8);
				if(!File->Read(Png.GetData()+At+8,Length+4))return Out;
				bSawData|=Type==ANSITEXTVIEW("IDAT");
			}
			else if(!File->Seek(File->Tell()+int64(Length)+4))return Out;
		}
		if(!bSawData||*Cancelled)return Out;
		// The size from IHDR (the first chunk kept) before any pixel is decoded: a card face is a few hundred pixels, so a
		// picture larger than 2048x2048 is not a card face and is not decoded at all.
		if(Png.Num()<8+8+13||FMemory::Memcmp(Png.GetData()+12,"IHDR",4)!=0)return Out;
		auto Be32=[&](int32 At){const uint8* P=Png.GetData()+At;return int64((uint32(P[0])<<24)|(uint32(P[1])<<16)|(uint32(P[2])<<8)|uint32(P[3]));};
		const int64 HeadWidth=Be32(16),HeadHeight=Be32(20);
		if(HeadWidth<=0||HeadHeight<=0||HeadWidth>2048||HeadHeight>2048)return Out;
		static const uint8 End[12]={0,0,0,0,'I','E','N','D',0xAE,0x42,0x60,0x82};Png.Append(End,12);
		TSharedPtr<IImageWrapper> Wrapper=Wrappers->CreateImageWrapper(EImageFormat::PNG);
		TArray<uint8> Raw;
		if(!Wrapper||!Wrapper->SetCompressed(Png.GetData(),Png.Num())||!Wrapper->GetRaw(ERGBFormat::BGRA,8,Raw))return Out;
		const int32 W=Wrapper->GetWidth(),H=Wrapper->GetHeight();
		if(W<=0||H<=0||W!=HeadWidth||H!=HeadHeight||Raw.Num()<int64(W)*H*4||*Cancelled)return Out;
		// Always the tile's picture size (the pool's textures are all that size): a card face has the tile's shape, any
		// other picture is stretched to it.
		Out.Width=MaxWidth;Out.Height=MaxHeight;
		Out.Bgra.SetNumUninitialized(Out.Width*Out.Height*4);
		// A box filter over the source pixels each output pixel covers (nearest when the source is smaller).
		for(int32 Y=0;Y<Out.Height;++Y)for(int32 X=0;X<Out.Width;++X)
		{
			const int32 X0=X*W/Out.Width,X1=FMath::Max(X0+1,(X+1)*W/Out.Width),Y0=Y*H/Out.Height,Y1=FMath::Max(Y0+1,(Y+1)*H/Out.Height);
			uint32 Sum[4]={0,0,0,0};
			for(int32 SY=Y0;SY<Y1;++SY)for(int32 SX=X0;SX<X1;++SX){const uint8* P=Raw.GetData()+(SY*W+SX)*4;for(int32 C=0;C<4;++C)Sum[C]+=P[C];}
			const uint32 Count=uint32((X1-X0)*(Y1-Y0));uint8* O=Out.Bgra.GetData()+(Y*Out.Width+X)*4;
			for(int32 C=0;C<4;++C)O[C]=uint8(Sum[C]/Count);
		}
		return Out;
	}
	constexpr int32 TileWidth=288,TileHeight=402;
	// A new pool texture holding Thumb.
	UTexture2D* MakeTexture(const FThumb& Thumb)
	{
		if(Thumb.Width!=TileWidth||Thumb.Height!=TileHeight||Thumb.Bgra.Num()!=Thumb.Width*Thumb.Height*4)return nullptr;
		UTexture2D* Texture=UTexture2D::CreateTransient(Thumb.Width,Thumb.Height,PF_B8G8R8A8);
		if(!Texture)return nullptr;
		Texture->SRGB=true;
		void* Data=Texture->GetPlatformData()->Mips[0].BulkData.Lock(LOCK_READ_WRITE);
		FMemory::Memcpy(Data,Thumb.Bgra.GetData(),Thumb.Bgra.Num());
		Texture->GetPlatformData()->Mips[0].BulkData.Unlock();
		Texture->UpdateResource();
		return Texture;
	}
	// A pool texture given a new picture: the pixels go to the render thread with their own copy.
	bool Refill(UTexture2D* Texture,const FThumb& Thumb)
	{
		if(!IsValid(Texture)||!Texture->GetResource()||Thumb.Width!=Texture->GetSizeX()||Thumb.Height!=Texture->GetSizeY()||Thumb.Bgra.Num()!=Thumb.Width*Thumb.Height*4)return false;
		uint8* Copy=static_cast<uint8*>(FMemory::Malloc(Thumb.Bgra.Num()));FMemory::Memcpy(Copy,Thumb.Bgra.GetData(),Thumb.Bgra.Num());
		FUpdateTextureRegion2D* Region=new FUpdateTextureRegion2D(0,0,0,0,Thumb.Width,Thumb.Height);
		Texture->UpdateTextureRegions(0,1,Region,Thumb.Width*4,4,Copy,[](uint8* Data,const FUpdateTextureRegion2D* Regions){FMemory::Free(Data);delete Regions;});
		return true;
	}
	void Show(UOKDreamControl* Tile,UTexture2D* Texture)
	{
		if(!IsValid(Tile)||!Tile->Picture)return;
		if(!OKReaderPicturesShown())Texture=nullptr;
		if(auto* Image=Cast<UDreamImage>(Tile->Picture->GetVisual())){FDreamUIImageBrush Brush=Image->GetBrush();Brush.SetResourceObject(Texture);Image->SetBrush(Brush);}
		Tile->Picture->SetShown(Texture!=nullptr);
	}
}

// The card list's pictures: decoded on workers for the tiles in or near the scrolled view (a few at a time), dropped
// again for tiles far out of it, so a folder of hundreds of cards never holds all their pictures.
// The pictures live in a pool owned by the screen (ThumbPool, a UPROPERTY) for as long as the screen lives: a tile that
// lets go of its picture gives the texture back to the pool, the next tile gets it refilled. No picture texture is
// ever collected while the reader runs, so no DreamGUI draw data built before a brush change can outlive its texture
// (2026-11-19: switching the card source and scrolling fast ended in a GPU page fault after about a minute).
static TAutoConsoleVariable<int32> CVarReaderThumbs(TEXT("ok.ReaderThumbs"),1,TEXT("Card list pictures in the reader's DreamGUI screen: 1 decode them (default), 0 none (for comparison runs)."));

void UOKReaderScreen::ListResources(FOutputDevice& Out) const
{
	auto MiB=[](int64 Bytes){return double(Bytes)/(1024.0*1024.0);};
	auto Size=[](const UTexture* T)->int64{return T&&T->GetResource()?int64(T->CalcTextureMemorySizeEnum(TMC_ResidentMips)):0;};
	FString Line=FString::Printf(TEXT("screen thumbPool=%d free=%d cardThumbs=%d controls=%d pageWidgets=%d cards=%d"),ThumbPool.Num(),FreeThumbs.Num(),CardThumbs.Num(),Controls.Num(),PageWidgets.Num(),CardButtons.Num());
	if(const UOKCharacterController* G=Controller.Get())
	{
		int64 Bytes=0;for(const auto& Pair:G->AppearanceThumbCache)Bytes+=Size(Pair.Value);
		Line+=FString::Printf(TEXT(" | controller appearanceCache=%d (%.1f MiB) decodes=%d appearanceTextures=%d"),G->AppearanceThumbCache.Num(),MiB(Bytes),G->AppearanceThumbDecodes,G->AppearanceTextures.Num());
	}
	int32 Widgets=0,Mirrors=0;
	for(TObjectIterator<UDreamWidget> It;It;++It)if(IsValid(*It)){++Widgets;if(It->IsA<UOKDreamControl>())++Mirrors;}
	Line+=FString::Printf(TEXT(" | live dreamWidgets=%d mirrorControls=%d"),Widgets,Mirrors);
	// Textures by class, the transient ones (made at run time) apart.
	TMap<FString,TPair<int32,int64>> ByKind;
	for(TObjectIterator<UTexture> It;It;++It)
	{
		const UTexture* T=*It;if(!IsValid(T)||T->HasAnyFlags(RF_ClassDefaultObject))continue;
		const bool bTransient=T->GetOutermost()==GetTransientPackage();
		TPair<int32,int64>& Slot=ByKind.FindOrAdd(T->GetClass()->GetName()+(bTransient?TEXT("(transient)"):TEXT("")));
		++Slot.Key;Slot.Value+=Size(T);
	}
	ByKind.ValueSort([](const TPair<int32,int64>& A,const TPair<int32,int64>& B){return A.Value>B.Value;});
	Line+=TEXT(" | textures");
	for(const auto& Pair:ByKind)Line+=FString::Printf(TEXT(" %s=%d/%.1fMiB"),*Pair.Key,Pair.Value.Key,MiB(Pair.Value.Value));
	FTextureMemoryStats Stats;RHIGetTextureMemoryStats(Stats);
	Line+=FString::Printf(TEXT(" | rhi streaming=%.1fMiB nonStreaming=%.1fMiB dedicated=%.0fMiB"),MiB(Stats.StreamingMemorySize),MiB(Stats.NonStreamingMemorySize),MiB(Stats.DedicatedVideoMemory));
	// The last frame's times (sample several calls for a mean): what a change to the parts' passes costs.
	Line+=FString::Printf(TEXT(" | frame gpu=%.2fms game=%.2fms render=%.2fms"),FPlatformTime::ToMilliseconds(RHIGetGPUFrameCycles()),FPlatformTime::ToMilliseconds(GGameThreadTime),FPlatformTime::ToMilliseconds(GRenderThreadTime));
	Out.Log(Line);
	UE_LOG(LogTemp,Display,TEXT("OK reader resources %s"),*Line);
}

static void OKReaderAllControls(const UOKReaderScreen* S,TArray<UOKDreamControl*>& All,TArray<FString>& Paths,
	const TArray<TObjectPtr<UOKDreamControl>>& Controls,const TArray<TObjectPtr<UOKDreamControl>>& SubButtons,const TArray<TObjectPtr<UOKDreamControl>>& RailButtons,
	const TArray<TObjectPtr<UOKDreamControl>>& Drawers,const TArray<TObjectPtr<UOKDreamControl>>& CardButtons);
// The UMG control that shows a registry parameter (a row of OKCharacterMCPRegistry::Parameters): shape.* its slider,
// bone.* the bone row of that bone and axis, physics.*／pregnancy.*／style.* their sliders, a property the detailed
// editor's panel (its rows are made per card and per page when the panel opens).
static UWidget* OKRegistryControl(UOKCharacterController* G,const TSharedPtr<FJsonObject>& P)
{
	if(!G||!P)return nullptr;
	FString Key,Kind;P->TryGetStringField(TEXT("key"),Key);P->TryGetStringField(TEXT("category"),Kind);
	// First: a property's key can start like a slider's (physics.hair.back, physics.outfit0.accessory3 are properties).
	if(Kind==TEXT("properties"))return G->PropertyPanel.Get();
	if(Key.StartsWith(TEXT("shape.")))
	{
		const bool bBody=Key.StartsWith(TEXT("shape.body."));int32 Dot=INDEX_NONE;Key.FindLastChar(TEXT('.'),Dot);const int32 I=FCString::Atoi(*Key.Mid(Dot+1));
		for(UOKShapeSlider* S:G->ShapeSliders)if(S&&S->bBody==bBody&&S->Index==I)return S;
	}
	else if(Key.StartsWith(TEXT("bone.")))
	{
		FString Bone;P->TryGetStringField(TEXT("bone"),Bone);int32 Axis=-99;P->TryGetNumberField(TEXT("axis"),Axis);
		for(UOKShapeSlider* S:G->BoneSliders)if(S&&S->ModAxis==Axis&&(S->ModBone==Bone||S->ModRight==Bone))return S;
	}
	else if(Key.StartsWith(TEXT("physics."))){for(UOKShapeSlider* S:G->BoneSliders)if(S&&S->BodyParameter==Key.Mid(8))return S;}
	else if(Key.StartsWith(TEXT("pregnancy."))){for(UOKShapeSlider* S:G->BoneSliders)if(S&&S->PregnancyParameter==Key.Mid(10))return S;}
	else if(Key.StartsWith(TEXT("style."))){for(UOKShapeSlider* S:G->StyleSliders)if(S&&S->StyleParameter==Key.Mid(6))return S;}
	return nullptr;
}

bool UOKReaderScreen::SetByKey(const FString& Key,const FString& To,FString* OutNote)
{
	auto Say=[OutNote](const FString& S){if(OutNote)*OutNote=S;return false;};
	UOKCharacterController* G=Controller.Get();if(!G)return Say(TEXT("no controller"));
	TSharedPtr<FJsonObject> Row;
	for(const TSharedPtr<FJsonValue>& V:OKCharacterMCPRegistry::Parameters(G))
		if(const TSharedPtr<FJsonObject> P=V.IsValid()?V->AsObject():nullptr){FString K;if(P->TryGetStringField(TEXT("key"),K)&&K==Key){Row=P;break;}}
	if(!Row)return Say(TEXT("not in the registry: ")+Key);
	FString Kind;Row->TryGetStringField(TEXT("category"),Kind);
	if(Kind==TEXT("properties"))return Say(TEXT("not set: property rows are not bound by key yet (open their page and use the path, or reader_call set) ")+Key);
	UWidget* W=OKRegistryControl(G,Row);
	if(!W)return Say(TEXT("no control shows ")+Key);
	// The page whose sources hold the control (itself or a row it is in): the current page first.
	auto Holds=[W](const FGroup& Group){for(const UWidget* At=W;At;At=At->GetParent())for(const TWeakObjectPtr<UWidget>& S:Group.Sources)if(S.Get()==At)return true;return false;};
	int32 PageCategory=INDEX_NONE,PageSub=INDEX_NONE;
	if(Categories.IsValidIndex(Category)&&Categories[Category].Groups.IsValidIndex(Sub)&&Holds(Categories[Category].Groups[Sub])){PageCategory=Category;PageSub=Sub;}
	for(int32 C=0;C<Categories.Num()&&PageCategory==INDEX_NONE;++C)for(int32 S=0;S<Categories[C].Groups.Num();++S)if(Holds(Categories[C].Groups[S])){PageCategory=C;PageSub=S;break;}
	if(PageCategory==INDEX_NONE)return Say(TEXT("on no page: ")+Key);
	if(PageCategory!=Category||PageSub!=Sub){if(Categories[PageCategory].Tab!=Tab)ShowTab(Categories[PageCategory].Tab);ShowCategory(PageCategory,PageSub);}
	// The mirrored control whose UMG source is that control or inside it (a slider row mirrors its slider and its number).
	UOKDreamControl* Found=nullptr;
	for(UOKDreamControl* C:Controls)if(IsValid(C)&&C->Source.IsValid()&&(C->Slider||C->Toggle||C->Choice||C->Input))
	{
		for(const UWidget* At=C->Source.Get();At;At=At->GetParent())if(At==W){Found=C;break;}
		if(Found)break;
	}
	const FString Where=Categories[PageCategory].Name+TEXT("›")+Categories[PageCategory].Groups[PageSub].Name;
	if(!Found)return Say(FString::Printf(TEXT("not set: %s is on %s but not shown there now (a bone row shows under its bone category)"),*Key,*Where));
	if(!Found->IsOnScreen()||!Found->IsOperable())return Say(FString::Printf(TEXT("not set: %s is %s"),*ControlPath(Found),Found->IsOnScreen()?TEXT("disabled"):TEXT("not shown now")));
	FString Why;
	if(!Found->SetValue(To,&Why))return Say(FString::Printf(TEXT("set %s (%s) = %s failed: %s"),*ControlPath(Found),*Key,*To,*Why));
	if(OutNote)*OutNote=FString::Printf(TEXT("set %s (%s) = %s"),*ControlPath(Found),*Key,*To);
	return true;
}

// Experiment switch for the reader's GPU page fault A/B (e-cardload), not a setting. The default hides the reader's editor
// screen while another mode (the one-on-one, the studio) has the screen: the user's decision of 2026-11-19, and the draws
// in flight when the reader crashed were all DreamGUI's (mask0=fallback, no character texture bound), the crash most often
// on the way back from the one-on-one. 1 keeps the old behaviour (drawn underneath) to compare.
static TAutoConsoleVariable<int32> CVarReaderScreenUnderOtherModes(TEXT("ok.Experiment.ReaderScreenUnderOtherModes"),0,
	TEXT("Experiment (crash A/B only): 1 = keep drawing the reader's DreamGUI screen under the one-on-one and the studio (the old behaviour); 0 (default) = hide it there."));

void UOKReaderScreen::FollowController()
{
	const UOKCharacterController* G=Controller.Get();
	const bool bOtherMode=!G||G->GetVisibility()==ESlateVisibility::Collapsed;
	const bool bShow=!bOtherMode||CVarReaderScreenUnderOtherModes.GetValueOnGameThread()!=0;
	OKReaderVR::Tick(GetOwningPlayer(),bShow);
	OKReaderVR::Beside(Controller.Get(),bShow);
	if(GetShown()==bShow)return;
	SetShown(bShow);
	if(OKReaderUi::Active().Style.bMakerLayout)
	{
		if(bShow)ApplyMakerPreviewDisplay();
		else RestoreMakerPreviewDisplay();
	}
	UE_LOG(LogTemp,Display,TEXT("ok.ReaderScreen %s (%s)"),bShow?TEXT("shown"):TEXT("hidden"),
		bOtherMode?TEXT("another mode has the screen; ok.Experiment.ReaderScreenUnderOtherModes 1 keeps it drawn"):TEXT("back in the reader"));
}

void UOKReaderScreen::AuditControls(FOutputDevice& Out)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!G->WidgetTree){Out.Log(TEXT("audit: no controller"));return;}
	const int32 WasCategory=Category,WasSub=Sub;
	// The UMG controls each page mirrors, and the short names shown twice on it.
	TMap<const UWidget*,FString> Where;
	TArray<FString> Lines,Ambiguous;
	int32 Pages=0;
	auto Note=[&](const FString& Page)
	{
		TArray<UOKDreamControl*> All;TArray<FString> Paths;
		OKReaderAllControls(this,All,Paths,Controls,SubButtons,RailButtons,Drawers,CardButtons);
		TMap<FString,int32> Names;
		for(UOKDreamControl* C:All)
		{
			const FString N=C->GetShownText().TrimStartAndEnd();
			if(!N.IsEmpty()&&!N.IsNumeric())++Names.FindOrAdd(N);
		}
		for(const auto& Pair:Names)if(Pair.Value>1)Ambiguous.AddUnique(FString::Printf(TEXT("%s: \"%s\" x%d"),*Page,*Pair.Key,Pair.Value));
		// Every control the page made, shown or not (a hidden UMG child is mirrored hidden and shows when it does).
		auto Take=[&](const TArray<TObjectPtr<UOKDreamControl>>& List){for(UOKDreamControl* C:List)if(IsValid(C)&&C->Source.IsValid()&&!Where.Contains(C->Source.Get()))Where.Add(C->Source.Get(),Page);};
		Take(Controls);Take(Drawers);
	};
	for(int32 C=0;C<Categories.Num();++C)for(int32 S=0;S<FMath::Max(1,Categories[C].Groups.Num());++S)
	{
		ShowCategory(C,S);++Pages;
		const FString Page=Categories[C].Groups.IsValidIndex(S)?Categories[C].Name+TEXT("›")+Categories[C].Groups[S].Name:Categories[C].Name;
		Note(Page);
		// A page that shows only the rows of the chosen bone category: the rows of the others are reached by choosing them.
		if(Categories[C].Groups.IsValidIndex(S)&&Categories[C].Groups[S].bShownOnly)
			for(const TWeakObjectPtr<UWidget>& Source:Categories[C].Groups[S].Sources)if(Source.IsValid())
			{
				TArray<UWidget*> Stack{Source.Get()};
				while(Stack.Num()){UWidget* W=Stack.Pop();if(!Where.Contains(W))Where.Add(W,Page+TEXT("（切換分類）"));Stack.Append(ChildrenOf(W));}
			}
	}
	ShowCategory(WasCategory,WasSub);
	// The old screen's operable controls.
	auto Operable=[](const UWidget* W){return W->IsA<UButton>()||W->IsA<USlider>()||W->IsA<UCheckBox>()||W->IsA<UComboBoxString>()||W->IsA<UEditableTextBox>()||W->IsA<USpinBox>();};
	int32 Total=0,Covered=0,Replaced=0;
	TArray<FString> Missing,ReplacedBy;
	G->WidgetTree->ForEachWidget([&](UWidget* W)
	{
		if(!W||!Operable(W))return;
		++Total;
		// What the new screen draws itself instead: the drawers' headers, the picker tiles (made per item), the card list.
		if(W->IsA<UOKDrawerButton>()||W->IsA<UOKAppearanceButton>()||W==G->AppearanceCloseButton){++Replaced;return;}
		// Old controls whose job the new screen does another way (its own button, a page that opens the panel when entered,
		// its drag handle): by name or label, with where.
		{
			static const TMap<FString,FString> Instead={
				{TEXT("新增飾品欄位"),TEXT("配件›飾品 的「新增飾品欄位」（畫面自己的按鈕）")},
				{TEXT("圖片式外觀選擇"),TEXT("選圖頁（臉／頭髮／身子›皮膚／衣服›外觀選擇／配件）進入時自動打開")},
				{TEXT("顏色／飾品詳細編輯"),TEXT("顏色與設定、飾品顏色與位置、全部屬性頁進入時自動打開")},
				{TEXT("EditorPanelWidth"),TEXT("左欄右緣的拖曳把手、ok.ReaderScreen width")}};
			const FString* By=Instead.Find(W->GetName());if(!By)By=Instead.Find(TextIn(W).TrimStartAndEnd());
			if(By){++Replaced;ReplacedBy.Add(FString::Printf(TEXT("%s（%s）→ %s"),*W->GetName(),*TextIn(W),**By));return;}
		}
		for(const UWidget* At=W;At;At=At->GetParent())if(Where.Contains(At)){++Covered;return;}
		FString Label=TextIn(W);
		if(Label.IsEmpty())if(UPanelWidget* P=W->GetParent())for(int32 I=0;I<P->GetChildrenCount()&&Label.IsEmpty();++I)if(P->GetChildAt(I)!=W)Label=TextIn(P->GetChildAt(I));
		FString Top;for(const UWidget* At=W->GetParent();At;At=At->GetParent())if(At->GetFName()!=NAME_None&&!At->GetName().StartsWith(TEXT("HorizontalBox"))&&!At->GetName().StartsWith(TEXT("VerticalBox"))&&!At->GetName().StartsWith(TEXT("SizeBox"))&&!At->GetName().StartsWith(TEXT("Border"))){Top=At->GetName();break;}
		Missing.Add(FString::Printf(TEXT("%s\t%s\t%s\t%s\tunder=%s"),*W->GetClass()->GetName(),*W->GetName(),*Label.Replace(TEXT("\n"),TEXT(" ")),IsUmgShown(W)?TEXT("visible"):TEXT("hidden"),*Top));
	});
	// The registry (OKCharacterMCPRegistry::Parameters, what reader_call get／set reach) against the pages: a key whose
	// control is on no page is a gap of the UI; a key the definition file names that the registry lacks, a gap of the data.
	TSet<const UWidget*> GroupSources;
	for(const FCategory& Each:Categories)for(const FGroup& Group:Each.Groups)for(const TWeakObjectPtr<UWidget>& W:Group.Sources)if(W.IsValid())GroupSources.Add(W.Get());
	auto OnPage=[&](const UWidget* W)
	{
		if(!W)return false;
		if(GroupSources.Contains(W))return true;
		for(const UWidget* At=W;At;At=At->GetParent())if(Where.Contains(At))return true;
		return false;
	};
	int32 Keys=0,KeysOnPage=0;TArray<FString> UiGap,DataGap,RangeGap;TSet<FString> RegistryKeys;
	for(const TSharedPtr<FJsonValue>& Row:OKCharacterMCPRegistry::Parameters(G))
	{
		const TSharedPtr<FJsonObject> P=Row.IsValid()?Row->AsObject():nullptr;if(!P)continue;
		FString Key,Label,Kind;P->TryGetStringField(TEXT("key"),Key);P->TryGetStringField(TEXT("label"),Label);P->TryGetStringField(TEXT("category"),Kind);
		if(Key.IsEmpty())continue;
		++Keys;RegistryKeys.Add(Key);
		// A number the registry gives no range yet (f-yvonne's metadata: range_missing is true, never written false).
		bool bRangeMissing=false;
		if(P->TryGetBoolField(TEXT("range_missing"),bRangeMissing)&&bRangeMissing)RangeGap.Add(FString::Printf(TEXT("%s\t%s"),*Key,*Label.Replace(TEXT("\n"),TEXT(" "))));
		const UWidget* W=OKRegistryControl(G,P);
		if(OnPage(W))++KeysOnPage;
		else UiGap.Add(FString::Printf(TEXT("%s\t%s\t%s"),*Key,*Label.Replace(TEXT("\n"),TEXT(" ")),W?TEXT("its control is on no page"):TEXT("no control")));
	}
	// The four columns, as Tools/reader_pages.lua audit_cells writes them (Docs/READER_DATA_DRIVEN_PAGES_DESIGN.md,
	// 稽核四欄). Without a card the card's own properties are not in the registry: a page key only a card has is not
	// judged then, and every column says there is no card, so a run without a card is never read as one with.
	// "A card" is what unknown_plugin_sections_status calls one: its value, never re-derived here (bad2861df).
	const FString KkexStatus=G->UnknownPluginSectionsStatus();
	const bool bCard=KkexStatus!=TEXT("no_card");
	int32 Unjudged=0;
	auto CardOnly=[](const FString& K){for(const TCHAR* Prefix:{TEXT("shape."),TEXT("bone."),TEXT("physics."),TEXT("pregnancy."),TEXT("style.")})if(K.StartsWith(Prefix))return false;return true;};
	for(const FString& K:PageKeys)if(!RegistryKeys.Contains(K)){if(!bCard&&CardOnly(K))++Unjudged;else DataGap.Add(K);}
	FString UiCell=FString::FromInt(UiGap.Num()),DataCell=FString::FromInt(DataGap.Num()),RangeCell=FString::FromInt(RangeGap.Num()),KkexCell;
	if(!bCard)
	{
		UiCell+=TEXT("（沒有卡：卡的屬性鍵未計）");RangeCell+=TEXT("（沒有卡：卡的屬性鍵未計）");
		DataCell+=FString::Printf(TEXT("（沒有卡：只有卡才有的鍵 %d 個未判）"),Unjudged);KkexCell=TEXT("沒有卡");
	}
	// The four values of unknown_plugin_sections_status, the same call reader_call state makes, so the two never
	// disagree; "讀取中" only says what not_read is while the read is running.
	else if(KkexStatus==TEXT("not_read"))KkexCell=G->bPropertyBusy?TEXT("讀取中"):TEXT("未讀（這張卡的屬性還沒讀）");
	else if(KkexStatus==TEXT("unsupported"))KkexCell=TEXT("缺支援（這個 build 的產生端沒有 unknown_plugin_sections）");
	else
	{
		// Left out of PLUGIN_SECTIONS on purpose by the producer, so they come back on every card and are not a gap:
		// ABMX is edited through bone.*, the sideloader resolve list is rewritten whole, the last is our provenance.
		static const TSet<FString> LeftOut={TEXT("kkabmplugin.abmdata"),TEXT("kkabmx.core"),TEXT("com.bepis.sideloader.universalautoresolver"),TEXT("openkoikatsu.appearancesource")};
		TArray<FString> Unknown,KeptOut;
		for(const FString& Section:G->EditorUnknownPluginSections)(LeftOut.Contains(Section.ToLower())?KeptOut:Unknown).Add(Section);
		KkexCell=FString::FromInt(Unknown.Num());
		if(!Unknown.IsEmpty())KkexCell+=TEXT("：")+FString::Join(Unknown,TEXT("、"));
		if(!KeptOut.IsEmpty())KkexCell+=FString::Printf(TEXT("；刻意不收 %d（%s）"),KeptOut.Num(),*FString::Join(KeptOut,TEXT("、")));
	}
	Lines.Add(FString::Printf(TEXT("audit: %d pages; old screen operable controls %d: mirrored %d, drawn by the new screen itself %d, missing %d; short names shown twice on a page: %d"),Pages,Total,Covered,Replaced,Missing.Num(),Ambiguous.Num()));
	Lines.Add(FString::Printf(TEXT("registry: %d keys, on a page %d, on no page (UI 缺) %s; keys the definition names %d, not in the registry (資料端缺) %s; numbers without a range (範圍缺, range_missing) %s; card sections this build does not know (KKEx 不認得) %s; pages: %s, %d problems"),
		Keys,KeysOnPage,*UiCell,PageKeys.Num(),*DataCell,*RangeCell,*KkexCell,*PagesSource,PagesErrors.Num()));
	Lines.Add(TEXT("done another way by the new screen:"));
	for(const FString& R:ReplacedBy)Lines.Add(TEXT("  ")+R);
	Lines.Add(TEXT("missing (class, name, label, visibility, nearest named parent):"));
	for(const FString& M:Missing)Lines.Add(TEXT("  ")+M);
	Lines.Add(TEXT("short names shown twice (press by that name is ambiguous there; use the path):"));
	for(const FString& A:Ambiguous)Lines.Add(TEXT("  ")+A);
	Lines.Add(TEXT("registry keys on no page (UI 缺: key, label, why):"));
	for(const FString& U:UiGap)Lines.Add(TEXT("  ")+U);
	Lines.Add(TEXT("keys the definition file names that the registry lacks (資料端缺):"));
	for(const FString& D:DataGap)Lines.Add(TEXT("  ")+D);
	Lines.Add(TEXT("registry numbers without a range (範圍缺: key, label):"));
	for(const FString& Gap:RangeGap)Lines.Add(TEXT("  ")+Gap);
	Lines.Add(TEXT("problems in the definition file:"));
	for(const FString& E:PagesErrors)Lines.Add(TEXT("  ")+E);
	const FString File=FPaths::ProjectSavedDir()/TEXT("Reports/reader-control-audit.txt");
	FFileHelper::SaveStringToFile(FString::Join(Lines,TEXT("\n")),*File,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
	Out.Log(Lines[0]+TEXT(" -> ")+FPaths::ConvertRelativePathToFull(File));
	Out.Log(Lines[1]);
}

void UOKReaderScreen::GiveBackThumb(UTexture2D* Texture)
{
	if(Texture&&ThumbPool.Contains(Texture)&&!FreeThumbs.Contains(Texture))FreeThumbs.Add(Texture);
}

UTexture2D* UOKReaderScreen::PutThumb(int32 Width,int32 Height,const TArray<uint8>& Bgra)
{
	OKReaderThumbs::FThumb Thumb;Thumb.Width=Width;Thumb.Height=Height;Thumb.Bgra=Bgra;
	while(FreeThumbs.Num())
	{
		UTexture2D* Texture=FreeThumbs.Pop();
		if(OKReaderThumbs::Refill(Texture,Thumb))return Texture;
	}
	UTexture2D* Texture=OKReaderThumbs::MakeTexture(Thumb);
	if(Texture)ThumbPool.Add(Texture);
	return Texture;
}

// A search: words separated by spaces, every one must match. A word with * or ? is a wildcard over the whole name (or
// file name); one without matches anywhere in it. Case is ignored.
static bool OKSearchMatches(const FString& Filter,std::initializer_list<FString> Texts)
{
	TArray<FString> Words;Filter.ParseIntoArrayWS(Words);
	for(const FString& Word:Words)
	{
		const bool bWild=Word.Contains(TEXT("*"))||Word.Contains(TEXT("?"));
		bool bAny=false;
		for(const FString& Text:Texts)if(bWild?Text.MatchesWildcard(Word):Text.Contains(Word)){bAny=true;break;}
		if(!bAny)return false;
	}
	return true;
}

void UOKReaderScreen::BuildCardGrid(UDreamWidget* Page,bool bClothes)
{
	UOKCharacterController* G=Controller.Get();if(!G||!Page)return;
	bClothesGrid=bClothes;
	TWeakObjectPtr<UOKReaderScreen> WeakSelf(this);
	if(!bClothes&&bMakerCharacterLoadWindow&&OKReaderUi::Active().Style.MakerFiles())
	{
		UDreamWidget* Row=MakeWrapPanel(Page,6.f);
		const TCHAR* Labels[]={TEXT("reader.cards.maker_character_face"),TEXT("reader.cards.maker_character_body"),
			TEXT("reader.cards.maker_character_hair"),TEXT("reader.cards.maker_character_parameters"),TEXT("reader.cards.maker_character_outfits"),
			TEXT("reader.cards.maker_character_face_bonemod"),TEXT("reader.cards.maker_character_body_bonemod"),
			TEXT("reader.cards.maker_character_skin_overlays"),TEXT("reader.cards.maker_character_clothes_overlays")};
		const TCHAR* Paths[]={TEXT("face"),TEXT("body"),TEXT("hair"),TEXT("parameters"),TEXT("outfits"),
			TEXT("face_bonemod"),TEXT("body_bonemod"),TEXT("skin_overlays"),TEXT("clothes_overlays")};
		for(int32 Index=0;Index<UE_ARRAY_COUNT(Labels);++Index)
		{
			const uint16 Bit=1u<<Index;
			if(auto* Toggle=OwnLabel(Labels[Index],MakeOwnToggle(Row,OKReaderT(Labels[Index]),(MakerCharacterParts&Bit)!=0,[WeakSelf,Bit](bool bOn)
			{
				if(auto* Self=WeakSelf.Get())
					Self->MakerCharacterParts=bOn?Self->MakerCharacterParts|Bit:Self->MakerCharacterParts&~Bit;
			})))
				Toggle->PathName=FString(TEXT("maker.files.character."))+Paths[Index];
		}
	}
	if(bClothes)
	{
		UDreamWidget* Row=MakeWrapPanel(Page,6.f);
		if(OKReaderUi::Active().Style.MakerFiles())
		{
			auto AddPart=[this,Row,WeakSelf](const TCHAR* Label,const TCHAR* Path,bool UOKReaderScreen::*Selected)
			{
				if(auto* Toggle=OwnLabel(Label,MakeOwnToggle(Row,OKReaderT(Label),this->*Selected,[WeakSelf,Selected](bool bOn)
				{
					if(auto* Self=WeakSelf.Get())Self->*Selected=bOn;
				})))
					Toggle->PathName=Path;
			};
			AddPart(TEXT("reader.cards.maker_coordinate_clothes"),TEXT("maker.files.coordinate.clothes"),&UOKReaderScreen::bMakerLoadCoordinateClothes);
			AddPart(TEXT("reader.cards.maker_coordinate_accessories"),TEXT("maker.files.coordinate.accessories"),&UOKReaderScreen::bMakerLoadCoordinateAccessories);
			AddPart(TEXT("reader.cards.maker_character_clothes_overlays"),TEXT("maker.files.coordinate.clothes_overlays"),&UOKReaderScreen::bMakerLoadCoordinateOverlays);
		}
		else
		{
			auto ModeText=[](bool bOnly){return OKReaderT(bOnly?TEXT("reader.cards.clothes_mode_only"):TEXT("reader.cards.clothes_mode_keep_hair"));};
			ClothesModeButton=MakeOwnButton(Row,ModeText(bWearClothesOnly),[WeakSelf,ModeText]()
			{
				UOKReaderScreen* Self=WeakSelf.Get();if(!Self)return;
				Self->bWearClothesOnly=!Self->bWearClothesOnly;
				if(UOKDreamControl* B=Self->ClothesModeButton.Get()){B->FixedText=ModeText(Self->bWearClothesOnly);B->SetText(B->FixedText);B->SetWidth(FMath::Max(64.f,TextWidth(B->FixedText,20.f)+36.f));}
			});
		}
		// The mode button is wide, so these two go on a row of their own; beside it they fall off the panel's edge.
		UDreamWidget* Row2=MakePanel(Page,true,6.f);
		// Cards dropped into the folder from File Explorer are not announced, so this reads the folders again (the
		// search field only refilters what was read -- ClothesListFor=-1 is what asks for a new read).
		MakeOwnButton(Row2,OKReaderT(TEXT("reader.cards.refresh")),[WeakSelf](){if(UOKReaderScreen* Self=WeakSelf.Get()){Self->ClothesListFor=-1;Self->FillCardGrid();}});
		// The folder the tiles come from, so the player can drop the game's own outfit cards (*.png) straight in.
		TWeakObjectPtr<UOKCharacterController> WeakG(G);
		MakeOwnButton(Row2,OKReaderT(TEXT("reader.cards.open_folder")),[WeakG,WeakSelf]()
		{
			UOKCharacterController* C=WeakG.Get();if(!C)return;
			// A Windows path: ExploreFolder hands it to ILCreateFromPath, which refuses forward slashes. The log line
			// says which folder was asked for -- no automated check here can see a File Explorer window (2026-11-23:
			// not even `explorer.exe <folder>` run by hand opens one that EnumWindows then finds), so that line is
			// the only evidence available without a person looking at the screen.
			FString Folder=C->OkClothesFolderPath();FPaths::MakePlatformFilename(Folder);
			UE_LOG(LogTemp,Display,TEXT("OK clothes folder opened: %s"),*Folder);
			FPlatformProcess::ExploreFolder(*Folder);
			if(UOKReaderScreen* Self=WeakSelf.Get()){Self->ClothesListFor=-1;Self->FillCardGrid();}
		});
	}
	else
	{
		// Where the cards on the wall come from: open that folder, or pick another one. The choice is the user's own
		// setting (UKKCardWorkspace, as 設定 › 遊戲目錄 saves its paths), so the next start lists the same folder.
		TWeakObjectPtr<UOKCharacterController> WeakG(G);
		UDreamWidget* Row=MakeWrapPanel(Page,6.f);
		MakeOwnButton(Row,OKReaderT(TEXT("reader.cards.open_card_folder")),[WeakG]()
		{
			UOKCharacterController* C=WeakG.Get();if(!C)return;
			FString Folder=C->ListedCardFolder();
			if(Folder.IsEmpty()||!FPaths::DirectoryExists(Folder))
			{
				FString Say=OKReaderT(TEXT("reader.cards.no_card_folder"));
				if(!Folder.IsEmpty()){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Folder);Say=OKReaderMsg(TEXT("reader.cards.card_folder_missing"),Args);}
				C->ScreenNote(9,10.f,FColor::Red,Say);
				return;
			}
			// ExploreFolder hands the path to ILCreateFromPath, which refuses forward slashes. The log line is the
			// only evidence available without a person looking at the screen (no check can see an Explorer window).
			FPaths::MakePlatformFilename(Folder);
			UE_LOG(LogTemp,Display,TEXT("OK character card folder opened: %s"),*Folder);
			FPlatformProcess::ExploreFolder(*Folder);
		});
		MakeOwnButton(Row,OKReaderT(TEXT("reader.cards.choose_card_folder")),[WeakG,WeakSelf]()
		{
			UOKCharacterController* C=WeakG.Get();UOKReaderScreen* Self=WeakSelf.Get();if(!C||!Self)return;
			const FString Picked=Self->PickFolder(OKReaderT(TEXT("reader.cards.choose_card_folder")),C->ListedCardFolder());
			if(Picked.IsEmpty())return;	// cancelled
			FString Error;
			if(!C->UseCardDirectory(Picked,Error)){C->ScreenNote(9,10.f,FColor::Red,Error);return;}
			// ScanAndShow rebuilt the list; the wall is only refilled on its own when the count changed.
			Self->FillCardGrid();
			{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),C->CurrentCardDirectory);C->ScreenNote(9,6.f,FColor::Green,OKReaderMsg(TEXT("reader.cards.card_folder_set"),Args));}
		});
	}
	if(UOKDreamControl* Search=MakeControl(TEXT("Input"),Page);Search&&Search->Input)
	{
		Search->Input->SetText(bClothes?ClothesFilter:CardFilter);
		Search->Input->SetPlaceholder(FText::FromString(OKReaderT(bClothes?TEXT("reader.cards.search_clothes"):TEXT("reader.cards.search_cards"))));
		Search->Input->GetOnTextChangedEvent().AddWeakLambda(this,[this,bClothes](const FString& Typed)
		{
			(bClothes?ClothesFilter:CardFilter)=Typed.TrimStartAndEnd();
			if(bClothesGrid==bClothes)FillCardGrid();
		});
	}
	if(UOKDreamControl* Count=MakeControl(TEXT("Label"),Page))
	{
		if(UDreamPanelSlot* Slot=Count->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);
		GridCount=Count;
	}
	// The pictures load as their tiles scroll into view (TickThumbnails); an outfit card's picture is her wearing it.
	CardGrid=UDreamUIBPLibrary::ConstructWidget(this,TEXT("CardGrid"),nullptr);
	if(!CardGrid)return;
	if(auto* Wrap=CardGrid->CreateNewLayoutContainer<UDreamLayoutContainerWrapBox>())Wrap->SetSpacing(FVector2D(8,8));
	CardGrid->SetSizeDelta(FVector2D::ZeroVector);AddToHost(Page,CardGrid,false);
	FillCardGrid();
}

void UOKReaderScreen::BuildBreedPage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();if(!G||!Page)return;
	auto Text=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);if(UDreamPanelSlot* Slot=C->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);}
		return C;
	};
	Text(Page,OKReaderT(TEXT("reader.breed.page_intro")));
	TWeakObjectPtr<UOKCharacterController> Weak(G);
	UDreamWidget* Row=MakePanel(Page,true,6.f);
	MakeOwnButton(Row,OKReaderT(TEXT("reader.breed.as_mother")),[Weak](){if(Weak.IsValid())Weak->SetBreedParent(false);});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.breed.as_father")),[Weak](){if(Weak.IsValid())Weak->SetBreedParent(true);});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.breed.swap")),[Weak](){if(UOKCharacterController* C=Weak.Get())Swap(C->BreedMother,C->BreedFather);});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.breed.breed")),[Weak](){if(Weak.IsValid())Weak->BreedChild(0);});
	UDreamWidget* Row2=MakePanel(Page,true,6.f);
	MakeOwnButton(Row2,OKReaderT(TEXT("reader.breed.export")),[Weak](){if(Weak.IsValid())Weak->ExportBredChild();});
	BreedLabel=Text(Page,FString());
}

void UOKReaderScreen::BuildHairDeckPage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();if(!G||!Page)return;
	auto Text=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);if(UDreamPanelSlot* Slot=C->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);}
		return C;
	};
	Text(Page,OKReaderT(TEXT("reader.hairdeck.about")));
	TWeakObjectPtr<UOKCharacterController> Weak(G);
	// The picture's path: kept on the controller, so rebuilding the page does not clear what was typed or picked.
	UOKDreamControl* Input=MakeControl(TEXT("Input"),Page);
	if(Input&&Input->Input)
	{
		Input->Input->SetText(G->HairDeckImage);
		Input->Input->SetPlaceholder(FText::FromString(OKReaderT(TEXT("reader.hairdeck.image_hint"))));
		Input->Input->GetOnTextChangedEvent().AddWeakLambda(this,[Weak](const FString& Typed){if(Weak.IsValid())Weak->HairDeckImage=Typed.TrimStartAndEnd();});
	}
	TWeakObjectPtr<UOKDreamControl> WeakInput(Input);
	UDreamWidget* Row=MakePanel(Page,true,6.f);
	MakeOwnButton(Row,OKReaderT(TEXT("reader.hairdeck.pick_image")),[Weak,WeakInput]()
	{
		if(!Weak.IsValid())return;
		const FString Chosen=PickFile(OKReaderT(TEXT("reader.hairdeck.pick_image_title")),Weak->HairDeckImage);
		if(Chosen.IsEmpty())return;
		Weak->HairDeckImage=Chosen;if(WeakInput.IsValid()&&WeakInput->Input)WeakInput->Input->SetText(Chosen);
	});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.hairdeck.generate")),[Weak](){if(Weak.IsValid())Weak->GenerateHairDeckHair(Weak->HairDeckImage);});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.hairdeck.apply_file")),[Weak]()
	{
		if(!Weak.IsValid())return;
		const FString Start=FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir()/TEXT("HairDeck"));
		const FString Chosen=PickPath(OKReaderT(TEXT("reader.hairdeck.pick_file_title")),Start,false,TEXT("HairDeck"),TEXT("cards_*.json"));
		if(Chosen.IsEmpty())return;
		FString Report;const bool bOk=Weak->ApplyHairDeckHair(Chosen,FString(),Report);
		Weak->HairDeckStatus=bOk?OKReaderMsg(TEXT("reader.hairdeck.applied"),OKReaderArgs(TEXT("path"),Chosen)):OKReaderMsg(TEXT("reader.hairdeck.apply_failed"),OKReaderArgs(TEXT("why"),Report));
	});
	UDreamWidget* Row2=MakePanel(Page,true,6.f);
	MakeOwnButton(Row2,OKReaderT(TEXT("reader.hairdeck.save")),[Weak]()
	{
		if(!Weak.IsValid())return;
		FString Report;const bool bOk=Weak->SaveHairDeckToCard(FString(),false,Report);
		Weak->HairDeckStatus=bOk?OKReaderMsg(TEXT("reader.hairdeck.saved"),OKReaderArgs(TEXT("path"),Weak->PreviewCardPath)):OKReaderMsg(TEXT("reader.hairdeck.save_failed"),OKReaderArgs(TEXT("why"),Report));
	});
	MakeOwnButton(Row2,OKReaderT(TEXT("reader.hairdeck.remove")),[Weak]()
	{
		if(!Weak.IsValid())return;
		FString Report;const bool bOk=Weak->SaveHairDeckToCard(FString(),true,Report);
		Weak->HairDeckStatus=bOk?OKReaderT(TEXT("reader.hairdeck.removed")):OKReaderMsg(TEXT("reader.hairdeck.remove_failed"),OKReaderArgs(TEXT("why"),Report));
		if(bOk)Weak->StartLoad3D(false);
	});
	HairDeckLabel=Text(Page,FString());
}

// The outfit-card list, read off the game thread: the folders hold the game's own coordinate cards as they come, and
// telling one from a character card means opening it, so a folder of hundreds takes seconds. On the game thread that
// froze the window with nothing on screen; here the progress bar fills with the real fraction (the files are counted
// before they are read) and the tiles appear when it lands. 匯入／轉換服裝卡 raises OkClothesVersion, which asks for a
// new read, so the bar carries on from the conversion into the listing instead of leaving a gap.
void UOKReaderScreen::BeginClothesListScan()
{
	UOKCharacterController* G=Controller.Get();if(!G)return;
	if(bClothesListInFlight){bClothesListStale=true;return;}
	const TArray<FString> Folders=G->OkClothesFolders();	// the save-folder field: the game thread's part
	const int32 Version=G->OkClothesVersion;
	bClothesListInFlight=true;
	TWeakObjectPtr<UOKReaderScreen> WeakSelf(this);
	const auto BusyBarJob=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.okclothes.busy_list")));
	Async(EAsyncExecution::ThreadPool,[WeakSelf,Folders,Version,BusyBarJob]()
	{
		const double Began=FPlatformTime::Seconds();
		TArray<FString> Files=UOKCharacterController::ScanOkClothesFiles(Folders,[BusyBarJob](int32 Read,int32 Total)
		{
			BusyBarJob->Report(Total>0?float(Read)/float(Total):-1.f,OKReaderMsg(TEXT("reader.okclothes.scanning"),OKReaderArgs(TEXT("read"),Read,TEXT("total"),Total)));
		});
		UE_LOG(LogTemp,Display,TEXT("OK clothes list: %d outfit cards in %.2fs"),Files.Num(),FPlatformTime::Seconds()-Began);
		AsyncTask(ENamedThreads::GameThread,[WeakSelf,Files=MoveTemp(Files),Version,BusyBarJob]()
		{
			UOKReaderScreen* Self=WeakSelf.Get();if(!IsValid(Self))return;
			Self->bClothesListInFlight=false;
			Self->ClothesListed=Files;
			// A 重新整理 while this one read: kept as read, but asked for again (FillCardGrid starts the next read).
			Self->ClothesListFor=Self->bClothesListStale?-1:Version;
			Self->bClothesListStale=false;
			if(Self->bClothesGrid&&IsValid(Self->CardGrid))Self->FillCardGrid();
		});
	});
}

void UOKReaderScreen::FillCardGrid()
{
	UOKCharacterController* G=Controller.Get();if(!G||!IsValid(CardGrid))return;
	// The tiles are UMG widgets, so this part stays on the game thread (it cannot draw a moving bar): timed in the log,
	// which is the evidence for whether it ever crosses half a second (Docs/READER_BUSY_PROGRESS.md).
	const double FillBegan=FPlatformTime::Seconds();
	ON_SCOPE_EXIT{UE_LOG(LogTemp,Verbose,TEXT("OK card grid filled (%s): %d tiles in %.2fs"),bClothesGrid?TEXT("outfit cards"):TEXT("characters"),CardButtons.Num(),FPlatformTime::Seconds()-FillBegan);};
	TArray<UOKDreamControl*> Old;for(UOKDreamControl* Tile:CardButtons)Old.Add(Tile);
	ClearCardTiles();
	for(UOKDreamControl* Tile:Old)if(IsValid(Tile))Tile->DestroyWidget();
	const FString& Filter=bClothesGrid?ClothesFilter:CardFilter;
	TArray<FString> Paths,Texts;TArray<int32> Indices;int32 All=0;
	if(bClothesGrid)
	{
		ShownClothesVersion=G->OkClothesVersion;
		// Read on a worker thread; the tiles appear when it lands, and the bar says how far along it is meanwhile.
		if(ClothesListFor!=G->OkClothesVersion)BeginClothesListScan();
		const TArray<FString>& Files=ClothesListed;All=Files.Num();
		for(const FString& File:Files)
		{
			const FString Name=FPaths::GetBaseFilename(File);
			if(OKSearchMatches(Filter,{Name,FPaths::GetCleanFilename(File)})){Paths.Add(File);Texts.Add(Name);Indices.Add(INDEX_NONE);}
		}
	}
	else
	{
		ShownEntries=G->Entries.Num();All=ShownEntries;ShownPicturesVersion=G->CardPicturesVersion;
		for(int32 I=0;I<G->Entries.Num();++I)
		{
			const auto& E=G->Entries[I];
			const FString Name=FString::Printf(TEXT("%s %s"),*E.LastName,*E.FirstName).TrimStartAndEnd();
			const FString Text=Name.IsEmpty()?FPaths::GetBaseFilename(E.FileName):Name;
			if(OKSearchMatches(Filter,{Text,E.FileName,FPaths::GetBaseFilename(E.FileName)})){Paths.Add(E.Path);Texts.Add(Text);Indices.Add(I);}
		}
	}
	constexpr int32 MaxTiles=400;
	TWeakObjectPtr<UOKCharacterController> Weak(G);TWeakObjectPtr<UOKReaderScreen> WeakSelf(this);
	for(int32 K=0;K<Paths.Num()&&K<MaxTiles;++K)
	{
		UOKDreamControl* B=MakeControl(TEXT("CardTile"),CardGrid);
		if(B)
		{
			if(bClothesGrid)
			{
				if(OKReaderUi::Active().Style.MakerFiles())
				{
					B->Pull=[WeakSelf](UOKDreamControl& Control)
					{
						if(auto* Self=WeakSelf.Get();Self&&Control.Button)
							Control.Button->SetIsEnabled(Self->bMakerLoadCoordinateClothes||Self->bMakerLoadCoordinateAccessories);
					};
					B->Pull(*B);
				}
				B->OnPressed=[Weak,WeakSelf,Path=Paths[K]]()
				{
					auto* G=Weak.Get();auto* Self=WeakSelf.Get();
					if(!G||!Self)return;
					TOptional<FOKMakerCoordinateLoad> MakerParts;
					if(OKReaderUi::Active().Style.MakerFiles())
						MakerParts.Emplace(FOKMakerCoordinateLoad{Self->bMakerLoadCoordinateClothes,Self->bMakerLoadCoordinateAccessories,Self->bMakerLoadCoordinateOverlays});
					G->WearOkClothesReported(Path,Self->bWearClothesOnly,MakerParts);
				};
			}
			else if(bMakerCharacterLoadWindow&&OKReaderUi::Active().Style.MakerFiles())
			{
				B->Pull=[WeakSelf,Weak,I=Indices[K]](UOKDreamControl& Control)
				{
					if(auto* Self=WeakSelf.Get();Self&&Control.Button)
						Control.Button->SetIsEnabled(Weak.IsValid()&&I!=Weak->SelectedIndex&&Self->MakerCharacterParts!=0
							&&!Weak->bLoadInFlight&&!Weak->bAppearanceBusy);
				};
				B->Pull(*B);
				B->OnPressed=[WeakSelf,Path=Paths[K]](){if(auto* Self=WeakSelf.Get())Self->LoadMakerCharacterParts(Path);};
			}
			else B->OnPressed=[Weak,I=Indices[K]]()
			{
				if(!Weak.IsValid())return;
				// Which button pressed the tile: a left click only SELECTS the card (its data, its picture and its
				// sliders; the character on screen stays as it is), a right click loads it at once -- the shortcut for
				// "選一張卡並按載入3D" (the user, 2026-11-23). Read before SelectIndex, which can take a moment.
				const bool bRight=FSlateApplication::IsInitialized()
					&&FSlateApplication::Get().GetPressedMouseButtons().Contains(EKeys::RightMouseButton);
				UOKCharacterController* G=Weak.Get();
				G->SelectIndex(I);
				if(bRight&&G->SelectedIndex==I)G->OnLoad3D();
			};
			B->FixedText=Texts[K];B->SetText(Texts[K]);
			if(UDreamPanelSlot* Slot=B->GetPanelSlot()){const FVector2D Tile=OKReaderUi::Active().Style.CardTile;Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Left);Slot->SetMinDesiredSize(Tile);Slot->SetMaxDesiredSize(Tile);}
			if(B->Picture)B->Picture->SetShown(false);
		}
		CardButtons.Add(B);CardTexts.Add(Texts[K]);CardEntries.Add(Indices[K]);CardPaths.Add(Paths[K]);CardThumbs.Add(nullptr);CardThumbLoading.Add(false);
	}
	if(UOKDreamControl* Count=GridCount.Get())
	{
		auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("count"),All);Args->SetNumberField(TEXT("shown"),Paths.Num());
		FString Say;
		if(bClothesGrid&&bClothesListInFlight&&All==0)Say=OKReaderT(TEXT("reader.cards.clothes_scanning"));
		else if(bClothesGrid&&All==0)Say=OKReaderT(TEXT("reader.cards.clothes_none"));
		else if(bClothesGrid)Say=OKReaderMsg(Filter.IsEmpty()?TEXT("reader.cards.clothes_count"):TEXT("reader.cards.clothes_filtered"),Args);
		// The wall is read on a worker thread (UOKCharacterController::ScanAndShow): while it reads, an empty wall says so
		// rather than "人物卡 0 張", which reads as "there are none here". The bar over the view has the share read.
		else if(G&&G->bCardScanInFlight&&All==0)Say=OKReaderT(TEXT("reader.cards.cards_scanning"));
		else Say=OKReaderMsg(Filter.IsEmpty()?TEXT("reader.cards.cards_count"):TEXT("reader.cards.cards_filtered"),Args);
		if(Paths.Num()>MaxTiles){auto More=MakeShared<FJsonObject>();More->SetNumberField(TEXT("count"),MaxTiles);Say+=OKReaderMsg(TEXT("reader.cards.only_first"),More);}
		Count->FixedText=Say;Count->SetText(Say);
	}
	MarkCurrentCard();
}

void UOKReaderScreen::TickThumbnails()
{
	if(CardButtons.IsEmpty()||!LeftScroll)return;
	if(CVarReaderThumbs.GetValueOnGameThread()==0)return;
	const float Scale=FMath::Max(.01f,float(LeftScroll->GetWorldScale().Z>0?LeftScroll->GetWorldScale().Z:LeftScroll->GetWorldScale().Y));
	const FVector Center=LeftScroll->GetWorldLocation();
	const float View=LeftScroll->GetHeight();
	// Distances along the panel, in its units: the box's location is a point of its own rect (its pivot), so "near"
	// reaches a view's height past both edges whichever point that is.
	const float Near=(View*2.f+260.f)*Scale,Far=(View*4.f+260.f)*Scale;
	TArray<int32> Wanted;
	for(int32 I=0;I<CardButtons.Num();++I)
	{
		UOKDreamControl* Tile=CardButtons[I];if(!IsValid(Tile))continue;
		const float Distance=FVector::Dist(Tile->GetWorldLocation(),Center);
		if(Distance>Far&&CardThumbs.IsValidIndex(I)&&CardThumbs[I]){OKReaderThumbs::Show(Tile,nullptr);GiveBackThumb(CardThumbs[I]);CardThumbs[I]=nullptr;}
		else if(Distance<=Near&&CardThumbs.IsValidIndex(I)&&!CardThumbs[I]&&!CardThumbLoading[I])Wanted.Add(I);
	}
	Wanted.Sort([&](int32 A,int32 B){return FVector::DistSquared(CardButtons[A]->GetWorldLocation(),Center)<FVector::DistSquared(CardButtons[B]->GetWorldLocation(),Center);});
	for(int32 I:Wanted)
	{
		if(ThumbsInFlight>=3)break;
		if(!CardPaths.IsValidIndex(I)||!CardThumbLoading.IsValidIndex(I))continue;
		// Everything the worker touches is its own: a copy of the path, the module pointer (modules stay loaded until
		// exit) and a shared cancel flag. The screen is reached only from the game thread, through a weak pointer, and
		// only for the same list (generation) -- a rebuilt list raised the flag and bumped the generation.
		IImageWrapperModule* Wrappers=FModuleManager::LoadModulePtr<IImageWrapperModule>(TEXT("ImageWrapper"));
		if(!Wrappers)return;
		CardThumbLoading[I]=true;++ThumbsInFlight;
		const FString Path=CardPaths[I];const int32 Generation=ThumbGeneration;
		TSharedRef<FThreadSafeBool> Cancelled=ThumbCancel;
		TWeakObjectPtr<UOKReaderScreen> Weak(this);
		UE::Tasks::Launch(TEXT("OKReaderThumb"),[Weak,Wrappers,Path,I,Generation,Cancelled]()
		{
			OKReaderThumbs::FThumb Thumb=OKReaderThumbs::Decode(Wrappers,Path,OKReaderThumbs::TileWidth,OKReaderThumbs::TileHeight,Cancelled);
			if(*Cancelled)return;
			AsyncTask(ENamedThreads::GameThread,[Weak,I,Generation,Cancelled,Thumb=MoveTemp(Thumb)]()
			{
				UOKReaderScreen* Self=Weak.Get();
				if(*Cancelled||!IsValid(Self)||Self->ThumbGeneration!=Generation)return;
				Self->ThumbsInFlight=FMath::Max(0,Self->ThumbsInFlight-1);
				if(!Self->CardThumbs.IsValidIndex(I)||!Self->CardThumbLoading.IsValidIndex(I)||!Self->CardButtons.IsValidIndex(I))return;
				UTexture2D* Texture=Self->PutThumb(Thumb.Width,Thumb.Height,Thumb.Bgra);
				if(!Texture)return;	// unreadable: stays marked loading, so it is not asked for again
				Self->CardThumbLoading[I]=false;
				Self->CardThumbs[I]=Texture;OKReaderThumbs::Show(Self->CardButtons[I],Texture);
			});
		});
	}
}

// A folder through the system's own folder picker (Windows: IFileOpenDialog with FOS_PICKFOLDERS). Empty when cancelled.
FString UOKReaderScreen::PickFolder(const FString& Title,const FString& Start){return PickPath(Title,Start,true);}
// A PNG through the same dialog, for the texture a material property is set to.
FString UOKReaderScreen::PickFile(const FString& Title,const FString& Start){return PickPath(Title,Start,false);}
FString UOKReaderScreen::PickPath(const FString& Title,const FString& Start,bool bFolder,const TCHAR* TypeName,const TCHAR* TypePattern)
{
	FString Result;
#if PLATFORM_WINDOWS
	const HRESULT Init=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE);
	IFileOpenDialog* Dialog=nullptr;
	if(SUCCEEDED(CoCreateInstance(CLSID_FileOpenDialog,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&Dialog))))
	{
		DWORD Options=0;Dialog->GetOptions(&Options);
		Dialog->SetOptions(Options|(bFolder?FOS_PICKFOLDERS:FOS_FILEMUSTEXIST)|FOS_FORCEFILESYSTEM|FOS_PATHMUSTEXIST);
		Dialog->SetTitle(*Title);
		if(!bFolder)
		{
			// PNG only: MaterialEditor 存进卡里的是档案的 bytes 原封不动，游戏那边再交给 Unity 的贴图载入，
			// 所以这里挑的必须是它读得懂的图（原作 SetMaterialTextureFromFile 也只是 File.ReadAllBytes）。
			// (另一种档案：HairDeck 的 cards_seed<s>.json)
			const COMDLG_FILTERSPEC Filter[]={{TypeName,TypePattern}};
			Dialog->SetFileTypes(1,Filter);if(FCString::Strcmp(TypePattern,TEXT("*.png"))==0)Dialog->SetDefaultExtension(L"png");
		}
		// 给档案时 Start 可能是档案本身，开在它所在的资料夹。
		const FString StartFolder=Start.IsEmpty()||FPaths::DirectoryExists(Start)?Start:FPaths::GetPath(Start);
		if(!StartFolder.IsEmpty()&&FPaths::DirectoryExists(StartFolder))
		{
			IShellItem* Folder=nullptr;const FString Native=FPaths::ConvertRelativePathToFull(StartFolder).Replace(TEXT("/"),TEXT("\\"));
			if(SUCCEEDED(SHCreateItemFromParsingName(*Native,nullptr,IID_PPV_ARGS(&Folder)))){Dialog->SetFolder(Folder);Folder->Release();}
		}
		const HWND Owner=GEngine&&GEngine->GameViewport&&GEngine->GameViewport->GetWindow().IsValid()&&GEngine->GameViewport->GetWindow()->GetNativeWindow().IsValid()
			?static_cast<HWND>(GEngine->GameViewport->GetWindow()->GetNativeWindow()->GetOSWindowHandle()):nullptr;
		if(SUCCEEDED(Dialog->Show(Owner)))
		{
			IShellItem* Item=nullptr;
			if(SUCCEEDED(Dialog->GetResult(&Item)))
			{
				PWSTR Chosen=nullptr;
				if(SUCCEEDED(Item->GetDisplayName(SIGDN_FILESYSPATH,&Chosen))){Result=FString(Chosen).Replace(TEXT("\\"),TEXT("/"));CoTaskMemFree(Chosen);}
				Item->Release();
			}
		}
		Dialog->Release();
	}
	if(SUCCEEDED(Init))CoUninitialize();
#endif
	return Result;
}

// 設定 › 遊戲目錄: where the original game is (its mods/ is where zipmods are looked for) and the local library, each a
// field, a folder button and what is found there, said as soon as it is typed. Kept as the user's own setting
// (UKKGameRoot::SetUserRoot: GameUserSettings.ini, writable in a package), read again at each card open.
void UOKReaderScreen::BuildEyeOverlayPage(UDreamWidget* Page,bool bSkin)
{
	UOKCharacterController* G=Controller.Get();if(!G||!Page)return;
	auto Text=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);if(UDreamPanelSlot* Slot=C->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);}
		return C;
	};
	if(!G->bModelLayout){Text(Page,OKReaderT(TEXT("reader.eyeover.need_card")));return;}
	if(G->bLoadInFlight){Text(Page,OKReaderT(TEXT("reader.eyeover.wait_load")));return;}
	const FString Card=G->Entries.IsValidIndex(G->SelectedIndex)?G->Entries[G->SelectedIndex].Path:FString();
	// Read once per card (and again after a pick); a failed read waits for 重新讀取 instead of retrying on every rebuild.
	if(!G->bEyeOverlayBusy&&G->EyeOverlayStatus.IsEmpty()&&(!G->EyeOverlayData.IsValid()||G->EyeOverlayCard!=Card||G->EyeOverlayOutfit!=G->OutfitIndex))
	{
		G->EyeOverlayData.Reset();
		if(!G->bAppearanceBusy&&!G->bLoadInFlight)
			AsyncTask(ENamedThreads::GameThread,[Weak=TWeakObjectPtr<UOKCharacterController>(G)](){if(Weak.IsValid())Weak->RequestEyeOverlays();});
		Text(Page,OKReaderT(TEXT("reader.eyeover.reading")));
		return;
	}
	if(!G->EyeOverlayStatus.IsEmpty())Text(Page,G->EyeOverlayStatus);
	{
		UDreamWidget* Row=MakePanel(Page,true,6.f);
		TWeakObjectPtr<UOKCharacterController> Weak(G);
		MakeOwnButton(Row,OKReaderT(TEXT("reader.eyeover.reread")),[Weak](){if(Weak.IsValid()&&!Weak->bEyeOverlayBusy){Weak->EyeOverlayStatus.Reset();Weak->EyeOverlayData.Reset();Weak->RequestEyeOverlays();}});
	}
	const TSharedPtr<FJsonObject> Data=G->EyeOverlayData;
	if(!Data.IsValid()||G->bEyeOverlayBusy)return;
	if(OKReaderUi::Active().Style.MakerFace())
	{
		const TArray<TSharedPtr<FJsonValue>>* Skin=nullptr;
		Data->TryGetArrayField(TEXT("skin_overlays"),Skin);
		const TWeakObjectPtr<UOKCharacterController> Weak(G);
		if(G->EyeOverlayScopeSelection!=G->SelectedIndex){G->EyeOverlayScopeSelection=G->SelectedIndex;G->EyeOverlayOutfitScope.Reset();}
		bool bStoredScope=false;
		Data->TryGetBoolField(TEXT("skin_per_outfit"),bStoredScope);
		const bool bSeparate=G->EyeOverlayOutfitScope.Get(bStoredScope);
		MakeOwnToggle(Page,OKReaderT(TEXT("reader.eyeover.per_outfit")),bSeparate,[Weak,bStoredScope](bool bOn)
		{
			if(!Weak.IsValid())return;
			Weak->EyeOverlayOutfitScope=bOn;
			if(!bOn&&bStoredScope)Weak->SetEyeOverlay(FString(),FString(),FString(),INDEX_NONE,TOptional<bool>(false));
			else ++Weak->EyeOverlayGeneration;
		});
		MakeOwnToggle(Page,OKReaderT(TEXT("reader.eyeover.watch_file")),G->bWatchEyeOverlayFiles,[Weak](bool bOn)
		{
			if(!Weak.IsValid())return;
			Weak->bWatchEyeOverlayFiles=bOn;
			if(!bOn)Weak->EyeOverlayWatch={};
			++Weak->EyeOverlayGeneration;
		});
		if(!G->EyeOverlayWatch.File.IsEmpty())Text(Page,OKReaderMsg(TEXT("reader.eyeover.watching"),OKReaderArgs(TEXT("file"),FPaths::GetCleanFilename(G->EyeOverlayWatch.File))));
		UDreamWidget* Templates=MakeWrapPanel(Page,4.f);
		MakeOwnButton(Templates,OKReaderT(bSkin?TEXT("reader.eyeover.face_template"):TEXT("reader.eyeover.iris_template")),[Weak,bSkin](){if(Weak.IsValid())Weak->ExportEyeOverlayTemplate(bSkin?TEXT("face"):TEXT("eye"));});
		MakeOwnButton(Templates,OKReaderT(bSkin?TEXT("reader.eyeover.body_template"):TEXT("reader.eyeover.eyeline_template")),[Weak,bSkin](){if(Weak.IsValid())Weak->ExportEyeOverlayTemplate(bSkin?TEXT("body"):TEXT("eyeline"));});
		if(UOKDreamControl* Path=MakeControl(TEXT("Input"),Page);Path&&Path->Input)
		{
			Path->PathName=TEXT("ksox.import_path");Path->Input->SetText(KsoxImportPath);
			Path->Input->SetPlaceholder(FText::FromString(OKReaderT(TEXT("reader.eyeover.png_path"))));
			Path->Input->GetOnTextChangedEvent().AddWeakLambda(this,[this](const FString& Value){KsoxImportPath=Value.TrimStartAndEnd();});
			Path->Push=[this](const FString& Value,FString&){KsoxImportPath=Value.TrimStartAndEnd();return true;};
			Path->Pull=[this](UOKDreamControl& Self){if(Self.Input->GetText()!=KsoxImportPath)Self.Input->SetText(KsoxImportPath);};
		}
		const auto Destinations=MakeShared<TSet<int32>>();
		if(bSeparate&&G->Selected.Outfits.Num()>1)
		{
			Text(Page,OKReaderT(TEXT("reader.eyeover.distribute_targets")));
			UDreamWidget* Outfits=MakeWrapPanel(Page,4.f);
			for(int32 I=0;I<G->Selected.Outfits.Num();++I)
			{
				if(I==G->OutfitIndex)continue;
				const FString OutfitLabel=G->OutfitCombo&&I<G->OutfitCombo->GetOptionCount()?G->OutfitCombo->GetOptionAtIndex(I):OKReaderMsg(TEXT("reader.load.outfit_n"),OKReaderArgs(TEXT("n"),I+1));
				MakeOwnToggle(Outfits,OutfitLabel,false,[Destinations,I](bool bOn){if(bOn)Destinations->Add(I);else Destinations->Remove(I);});
			}
		}
		const TPair<int32,const TCHAR*> EyeLayers[]={
			{6,TEXT("reader.eyeover.iris_over")},{8,TEXT("reader.eyeover.iris_over_left")},{10,TEXT("reader.eyeover.iris_over_right")},
			{5,TEXT("reader.eyeover.iris_under")},{7,TEXT("reader.eyeover.iris_under_left")},{9,TEXT("reader.eyeover.iris_under_right")},
			{30,TEXT("reader.eyeover.eyelash_under")},{20,TEXT("reader.eyeover.eyebrow_under")}
		};
		const TPair<int32,const TCHAR*> SkinLayers[]={
			{2,TEXT("reader.eyeover.face_over")},{1,TEXT("reader.eyeover.body_over")},
			{4,TEXT("reader.eyeover.face_under")},{3,TEXT("reader.eyeover.body_under")}
		};
		for(const auto& Layer:bSkin?MakeArrayView(SkinLayers):MakeArrayView(EyeLayers))
		{
			const int32 Type=Layer.Key;
			const bool bAssigned=Skin&&Skin->ContainsByPredicate([Type](const TSharedPtr<FJsonValue>& Value)
			{
				const TSharedPtr<FJsonObject> Row=Value->AsObject();
				if(!Row)return false;
				const int32 Stored=Row->GetIntegerField(TEXT("type"));
				return Stored==Type||(Type==6&&(Stored==8||Stored==10))||(Type==5&&(Stored==7||Stored==9));
			});
			Text(Page,OKReaderT(Layer.Value));
			UDreamWidget* Row=MakePanel(Page,true,6.f);
			if(UOKDreamControl* Import=MakeOwnButton(Row,OKReaderT(TEXT("reader.eyeover.import_png")),[this,Weak,Type]()
			{
				const FString File=KsoxImportPath.IsEmpty()?PickFile(OKReaderT(TEXT("reader.eyeover.import_png")),FString()):KsoxImportPath;
				if(Weak.IsValid()&&!File.IsEmpty())Weak->SetEyeOverlay(FString(),FString(),File,Type,Weak->EyeOverlayOutfitScope);
			}))
				Import->PathName=FString::Printf(TEXT("ksox.%d.import"),Type);
			if(bAssigned)
			{
				const int32 ExportType=Type==5||Type==6?Type+2:Type;
				if(ExportType==Type||Skin->ContainsByPredicate([ExportType](const auto& V){const auto Item=V->AsObject();return Item&&Item->GetIntegerField(TEXT("type"))==ExportType;}))
					if(UOKDreamControl* Export=MakeOwnButton(Row,OKReaderT(TEXT("reader.eyeover.export_png")),[Weak,Type](){if(Weak.IsValid())Weak->ExportEyeOverlay(Type);}))
						Export->PathName=FString::Printf(TEXT("ksox.%d.export"),Type);
				if(UOKDreamControl* Clear=MakeOwnButton(Row,OKReaderT(TEXT("reader.eyeover.clear_layer")),[Weak,Type]()
				{
					if(Weak.IsValid())Weak->SetEyeOverlay(FString(),FString(),FString(),Type,Weak->EyeOverlayOutfitScope);
				}))
					Clear->PathName=FString::Printf(TEXT("ksox.%d.clear"),Type);
			}
			if(bSeparate&&G->Selected.Outfits.Num()>1)
			{
				if(UOKDreamControl* Copy=MakeOwnButton(Row,OKReaderT(TEXT("reader.eyeover.distribute")),[Weak,Type,Destinations]()
				{
					if(Weak.IsValid()&&!Destinations->IsEmpty())Weak->SetEyeOverlay(FString(),FString(),FString(),Type,{},Destinations->Array());
				}))
				{
					Copy->PathName=FString::Printf(TEXT("ksox.%d.distribute"),Type);
					Copy->Pull=[Destinations](UOKDreamControl& Control){if(Control.Button)Control.Button->SetIsEnabled(!Destinations->IsEmpty());};
					Copy->PullNow();
				}
			}
		}
		if(bSkin)return;
		Text(Page,OKReaderT(TEXT("reader.eyeover.material_overrides")));
	}
	const TArray<TSharedPtr<FJsonValue>>* Slots=nullptr;const TArray<TSharedPtr<FJsonValue>>* Candidates=nullptr;
	Data->TryGetArrayField(TEXT("slots"),Slots);Data->TryGetArrayField(TEXT("candidates"),Candidates);
	if(!Slots||Slots->IsEmpty()){Text(Page,OKReaderT(TEXT("reader.eyeover.no_slots")));return;}
	int32 Unused=0,Other=0;
	if(Candidates)for(const TSharedPtr<FJsonValue>& V:*Candidates){bool bEye=false;if(V->AsObject())V->AsObject()->TryGetBoolField(TEXT("eye"),bEye);if(!bEye)++Other;}
	for(const TSharedPtr<FJsonValue>& SlotValue:*Slots)
	{
		const TSharedPtr<FJsonObject> Slot=SlotValue->AsObject();if(!Slot)continue;
		bool bApplies=true;Slot->TryGetBoolField(TEXT("applies"),bApplies);
		if(!bApplies){++Unused;continue;}
		FString Label,Material,Property,Current;Slot->TryGetStringField(TEXT("label"),Label);Slot->TryGetStringField(TEXT("material"),Material);Slot->TryGetStringField(TEXT("property"),Property);Slot->TryGetStringField(TEXT("candidate"),Current);
		bool bPresent=false;Slot->TryGetBoolField(TEXT("present"),bPresent);
		Text(Page,OKReaderMsg(TEXT("reader.eyeover.slot"),OKReaderArgs(TEXT("label"),Label,TEXT("material"),Material,TEXT("property"),Property)));
		UDreamWidget* Grid=UDreamUIBPLibrary::ConstructWidget(this,TEXT("Grid"),nullptr);
		if(!Grid)continue;
		if(auto* Wrap=Grid->CreateNewLayoutContainer<UDreamLayoutContainerWrapBox>())Wrap->SetSpacing(FVector2D(6,6));
		Grid->SetSizeDelta(FVector2D::ZeroVector);AddToHost(Page,Grid,false);
		if(UOKDreamControl* Anchor=Text(Grid,OKReaderMsg(TEXT("reader.eyeover.slot"),OKReaderArgs(TEXT("label"),Label,TEXT("material"),Material,TEXT("property"),Property))))Anchor->SetShown(false);	// names the row for ControlPath
		TWeakObjectPtr<UOKCharacterController> Weak(G);
		auto Tile=[this,Grid](const FString& Caption,UTexture2D* Picture,TFunction<void()> Press)
		{
			UOKDreamControl* B=MakeControl(TEXT("PickTile"),Grid);if(!B)return;
			B->FixedText=Caption;B->SetText(Caption);B->OnPressed=MoveTemp(Press);
			if(UDreamPanelSlot* S=B->GetPanelSlot()){const FVector2D Tile=OKReaderUi::Active().Style.PickTile;S->SetMinDesiredSize(Tile);S->SetMaxDesiredSize(Tile);}
			OKReaderThumbs::Show(B,Picture);
		};
		Tile(bPresent?OKReaderT(TEXT("reader.eyeover.none")):OKReaderT(TEXT("reader.eyeover.none_current")),nullptr,[Weak,Material,Property](){if(Weak.IsValid())Weak->SetEyeOverlay(Material,Property,FString());});
		if(Candidates)for(const TSharedPtr<FJsonValue>& V:*Candidates)
		{
			const TSharedPtr<FJsonObject> C=V->AsObject();if(!C)continue;
			bool bEye=false;C->TryGetBoolField(TEXT("eye"),bEye);if(!bEye)continue;
			FString Id,Name,Png;C->TryGetStringField(TEXT("id"),Id);C->TryGetStringField(TEXT("name"),Name);C->TryGetStringField(TEXT("png"),Png);
			const FString Caption=(Id==Current&&bPresent?TEXT("▸ "):TEXT(""))+(Name.IsEmpty()?Id:Name);
			Tile(Caption,G->EyeOverlayThumb(Png),[Weak,Material,Property,Id](){if(Weak.IsValid())Weak->SetEyeOverlay(Material,Property,Id);});
		}
	}
	if(Unused)Text(Page,OKReaderMsg(TEXT("reader.eyeover.unused_slots"),OKReaderArgs(TEXT("count"),Unused)));
	if(Other)Text(Page,OKReaderMsg(TEXT("reader.eyeover.other_textures"),OKReaderArgs(TEXT("count"),Other)));
}

void UOKReaderScreen::BuildUIRatePage(UDreamWidget* Page)
{
	if(!Page)return;
	auto Text=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);if(UDreamPanelSlot* Slot=C->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);}
		return C;
	};
	Text(Page,OKReaderT(TEXT("reader.settings.rate_intro")));
	UOKDreamControl* Status=Text(Page,OKReaderUIRate::Describe(OKReaderUIRate::Saved()));
	TWeakObjectPtr<UOKDreamControl> WeakStatus(Status);
	UDreamWidget* Row=MakePanel(Page,true,6.f);
	// The buttons name themselves out of the text table; the value beside each one is what gets saved.
	const TPair<const TCHAR*,float> Choices[]={{TEXT("reader.settings.rate_every_frame"),0.f},{TEXT("reader.settings.rate_60"),60.f},{TEXT("reader.settings.rate_30"),30.f},{TEXT("reader.settings.rate_20"),20.f}};
	for(const TPair<const TCHAR*,float>& Choice:Choices)
	{
		const float Value=Choice.Value;
		MakeOwnButton(Row,OKReaderT(Choice.Key),[WeakStatus,Value]()
		{
			OKReaderUIRate::Save(Value);
			if(UOKDreamControl* C=WeakStatus.Get()){const FString Said=OKReaderUIRate::Describe(Value);C->FixedText=Said;C->SetText(Said);}
		});
	}
	Text(Page,OKReaderT(TEXT("reader.settings.rate_saved")));
}

// A UI set's name and its one-liner out of the text table (reader.settings.uiset_<set>[_about]). Sets() is a static
// list built once, before the language is known, so what it carries itself is the fallback.
static FString SetWord(const FString& Set,const TCHAR* Suffix,const FString& Fallback)
{
	const FString Id=FString::Printf(TEXT("reader.settings.uiset_%s%s"),*Set,Suffix);
	const FString Text=OKReaderT(Id);
	return Text==Id?Fallback:Text;
}

void UOKReaderScreen::BuildUiSetPage(UDreamWidget* Page)
{
	if(!Page)return;
	auto Text=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);if(UDreamPanelSlot* Slot=C->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);}
		return C;
	};
	Text(Page,OKReaderT(TEXT("reader.settings.uiset_intro")));
	auto Now=MakeShared<FJsonObject>();Now->SetStringField(TEXT("name"),SetWord(OKReaderUi::ActiveName(),TEXT(""),OKReaderUi::Active().Label));
	UOKDreamControl* Status=Text(Page,OKReaderMsg(TEXT("reader.settings.uiset_current"),Now));
	TWeakObjectPtr<UOKDreamControl> WeakStatus(Status);
	for(const OKReaderUi::FSet& Each:OKReaderUi::Sets())
	{
		const FString SetName=Each.Name;
		const bool bNow=Each.Name==OKReaderUi::ActiveName();
		UDreamWidget* Row=MakePanel(Page,true,8.f);
		const FString Shown=SetWord(Each.Name,TEXT(""),Each.Label);
		MakeOwnButton(Row,bNow?FString::Printf(TEXT("▸ %s"),*Shown):Shown,[SetName,WeakStatus]()
		{
			// The press destroys the very page this button is on (the whole screen goes), so the switch waits for the
			// next frame, as 前往 設定 › 遊戲目錄 does.
			AsyncTask(ENamedThreads::GameThread,[SetName]()
			{
				FString Note;const bool bDone=UOKReaderScreen::SwitchTo(SetName,Note);
				UE_LOG(LogTemp,Display,TEXT("ok.ReaderUI: %s %s"),bDone?TEXT("ok"):TEXT("failed"),*Note);
				if(UOKReaderScreen* S=GScreen.Get())S->ShowNotice(0x5549,6.f,bDone?FColor::White:FColor(255,70,70),Note);
			});
		});
		Text(Row,SetWord(Each.Name,TEXT("_about"),Each.About));
	}
	Text(Page,OKReaderT(TEXT("reader.settings.uiset_footer")));
}

void UOKReaderScreen::BuildGameRootPage(UDreamWidget* Page)
{
	auto Text=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);if(UDreamPanelSlot* Slot=C->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);}
		return C;
	};
	auto Field=[this,Text](UDreamWidget* Into,const FString& Name,const FString& Caption,const FString& Value,const FString& Hint,
		TFunction<void(const FString&)> Changed,TFunction<void(const FString&)> Save,TFunction<FString()> Pick,TFunction<FString()> Reset)
	{
		Text(Into,Caption);
		// The path on a line of its own (a folder path is long), the buttons under it.
		UOKDreamControl* Input=MakeControl(TEXT("Input"),Into);
		UDreamWidget* Row=MakeWrapPanel(Into,6.f);
		if(Input)
		{
			Input->PathName=Name;	// the game MCP's key, one per field: Dream/設定／介面›遊戲目錄›<Name>
			if(Input->Input)
			{
				Input->Input->SetText(Value);Input->Input->SetPlaceholder(FText::FromString(Hint));
				Input->Input->GetOnTextChangedEvent().AddWeakLambda(this,[Changed](const FString& Typed){Changed(Typed.TrimStartAndEnd());});
				Input->Input->GetOnTextCommittedEvent().AddWeakLambda(this,[Save](const FString& Typed){Save(Typed.TrimStartAndEnd());});
			}
		}
		TWeakObjectPtr<UOKDreamControl> WeakInput(Input);
		MakeOwnButton(Row,OKReaderT(TEXT("reader.settings.pick_folder")),[WeakInput,Pick,Save,Changed]()
		{
			// Logged: the system dialog is out of the game MCP's reach, so its outcome is read here.
			const FString Chosen=Pick();UE_LOG(LogTemp,Display,TEXT("ok.ReaderScreen: folder dialog %s%s"),Chosen.IsEmpty()?TEXT("cancelled"):TEXT("picked "),*Chosen);if(Chosen.IsEmpty())return;
			if(WeakInput.IsValid()&&WeakInput->Input)WeakInput->Input->SetText(Chosen);
			Save(Chosen);Changed(Chosen);
		});
		MakeOwnButton(Row,OKReaderT(TEXT("reader.settings.reset_default")),[WeakInput,Reset,Changed]()
		{
			const FString Default=Reset();
			if(WeakInput.IsValid()&&WeakInput->Input)WeakInput->Input->SetText(Default);
			Changed(Default);
		});
		return Input;
	};
	UKKGameRoot* Game=UKKGameRoot::Get();
	const FString Root=Game?Game->Root:FString();
	// The first argument is the field's key for the game MCP, not a word on the screen: it stays as it is.
	RootInput=Field(Page,TEXT("遊戲目錄"),	// OK_IDENTITY: the field key the game MCP addresses, never a word on the screen
		OKReaderT(TEXT("reader.settings.root_caption")),Root,OKReaderT(TEXT("reader.settings.root_hint")),
		[this](const FString& Typed){CheckGameRoot(Typed);},
		// Saved the same way ok.ReaderScreen's folder command saves it: a new game folder also gets its mods index.
		[this](const FString& Typed){ApplyFolderSetting(false,Typed,Typed.IsEmpty());},
		[this](){return PickFolder(OKReaderT(TEXT("reader.settings.pick_root_title")),UKKGameRoot::Get()->Root);},
		[](){UKKGameRoot::ClearUserRoot();return UKKGameRoot::Get()->Root;});
	RootStatus=Text(Page,FString());
	const FString Library=Game?Game->LocalLibrary:FString();
	LibraryInput=Field(Page,TEXT("本機模型庫"),	// OK_IDENTITY: the field key the game MCP addresses, never a word on the screen
		OKReaderT(TEXT("reader.settings.library_caption")),Library,OKReaderT(TEXT("reader.settings.library_hint")),
		[this](const FString& Typed){CheckLocalLibrary(Typed);},
		[this](const FString& Typed){ApplyFolderSetting(true,Typed,Typed.IsEmpty());},
		[this](){return PickFolder(OKReaderT(TEXT("reader.settings.pick_library_title")),UKKGameRoot::ResolvedLocalLibrary());},
		[](){UKKGameRoot::ClearUserLocalLibrary();return UKKGameRoot::Get()->LocalLibrary;});
	LibraryStatus=Text(Page,FString());
	// 痛点 1: install a mod, press this, open its card -- without restarting. The index is the library's, and only a
	// library build used to write it, so until now a mod installed after that build was invisible to every open.
	// The button refuses while a card is loading and says so (the database cannot be replaced while this process is
	// reading it): the refusal is in the controller, because it is about the state of the reader, not of this page.
	MakeOwnButton(Page,OKReaderT(TEXT("reader.settings.mods_reindex")),[this]()
	{
		const TWeakObjectPtr<UOKReaderScreen> Weak(this);
		if(UOKCharacterController* G=GetController())
			G->ReindexInstalledMods([Weak](const FString& Line)
			{
				// Both lines: what it said, and the "last built" time, which is the thing that just changed.
				if(UOKReaderScreen* S=Weak.Get())S->RefreshModReindexStatus(Line);
			});
	});
	ModReindexStatus=Text(Page,FString());
	ModReindexBuilt=Text(Page,FString());
	RefreshModReindexStatus(FString());
	Text(Page,OKReaderT(TEXT("reader.settings.root_footer")));
	CheckGameRoot(Root);CheckLocalLibrary(Library);
}

// When the library's mods index was last built, beside the button that rebuilds it: the one fact needed to decide
// whether to press it. Read from the database itself (`meta.built_at_unix`), not from the file's timestamp, so it
// says when the walk happened and not when the file was last copied about.
void UOKReaderScreen::RefreshModReindexStatus(const FString& Line)
{
	if(UOKDreamControl* C=ModReindexStatus.Get();C&&!Line.IsEmpty()){C->FixedText=Line;C->SetText(Line);}
	UOKDreamControl* Built=ModReindexBuilt.Get();
	if(!Built)return;
	const UKKGameRoot* Game=UKKGameRoot::Get();
	const int64 At=Game&&!Game->Root.IsEmpty()?FOkSession::InstalledModsBuiltAt(Game->Mods()):-1;
	FString Text;
	if(At<=0)Text=OKReaderT(TEXT("reader.settings.mods_reindex_never"));
	else
	{
		// FromUnixTimestamp is UTC; shown in the person's own time, which is what a date on a screen means to them.
		const FDateTime When=FDateTime::FromUnixTimestamp(At)+(FDateTime::Now()-FDateTime::UtcNow());
		auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("when"),When.ToString(TEXT("%Y-%m-%d %H:%M")));
		Text=OKReaderMsg(TEXT("reader.settings.mods_reindex_at"),Args);
	}
	Built->FixedText=Text;Built->SetText(Text);
}

void UOKReaderScreen::RefreshGameRootPage()
{
	const UKKGameRoot* Game=UKKGameRoot::Get();
	if(!Game)return;
	if(UOKDreamControl* Field=RootInput.Get())if(Field->Input)Field->Input->SetText(Game->Root);
	if(RootStatus.IsValid())CheckGameRoot(Game->Root);
}

// What is in the folder typed so far: counted on a worker (a mods/ folder holds thousands of zipmods), the newest answer
// shown.
void UOKReaderScreen::CheckGameRoot(const FString& Root)
{
	const int32 Generation=++RootCheckGeneration;
	auto Say=[this](const FString& Value){if(UOKDreamControl* C=RootStatus.Get()){C->FixedText=Value;C->SetText(Value);}};
	if(Root.IsEmpty()){Say(OKReaderT(UKKGameRoot::NoGame()?TEXT("reader.settings.root_unset_nogame"):TEXT("reader.settings.root_unset")));return;}
	Say(OKReaderT(TEXT("reader.settings.checking")));
	TWeakObjectPtr<UOKReaderScreen> Weak(this);
	UE::Tasks::Launch(TEXT("OKReaderGameRoot"),[Weak,Root,Generation]()
	{
		// The worker counts; the sentence is put together on the game thread, because the text tables are asked for
		// words there alone (OKReaderText.cpp keeps the missing ids in a set of its own).
		const FString Mods=Root/TEXT("mods");
		const bool bRoot=FPaths::DirectoryExists(Root);
		const bool bMods=bRoot&&FPaths::DirectoryExists(Mods);
		int32 Count=0;
		if(bMods){TArray<FString> Found;IFileManager::Get().FindFilesRecursive(Found,*Mods,TEXT("*.zipmod"),true,false);Count=Found.Num();}
		const bool bData=bMods&&FPaths::DirectoryExists(Root/TEXT("abdata"));
		AsyncTask(ENamedThreads::GameThread,[Weak,Generation,Root,bRoot,bMods,Count,bData]()
		{
			UOKReaderScreen* Self=Weak.Get();if(!Self||Self->RootCheckGeneration!=Generation)return;
			auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Root);Args->SetNumberField(TEXT("count"),Count);
			FString Message;
			if(!bRoot)Message=OKReaderMsg(TEXT("reader.settings.root_missing"),Args);
			else if(!bMods)Message=OKReaderMsg(TEXT("reader.settings.root_no_mods"),Args);
			else{Message=OKReaderMsg(TEXT("reader.settings.root_ok"),Args);if(!bData)Message+=OKReaderT(TEXT("reader.settings.root_no_abdata"));}
			if(UOKDreamControl* C=Self->RootStatus.Get()){C->FixedText=Message;C->SetText(Message);}
		});
	});
}

FString UOKReaderScreen::ThumbState() const
{
	if(CardThumbs.IsEmpty())return TEXT("-");
	int32 Held=0;for(const TObjectPtr<UTexture2D>& T:CardThumbs)if(T)++Held;
	return FString::Printf(TEXT("%d/%d"),Held,CardThumbs.Num());
}

void UOKReaderScreen::ApplyFolderSetting(bool bLibrary,const FString& Folder,bool bForget)
{
	if(bLibrary){if(bForget)UKKGameRoot::ClearUserLocalLibrary();else UKKGameRoot::SetUserLocalLibrary(Folder);}
	else{if(bForget)UKKGameRoot::ClearUserRoot();else UKKGameRoot::SetUserRoot(Folder);}
	UKKGameRoot* Game=UKKGameRoot::Get();
	const FString Now=bLibrary?Game->LocalLibrary:Game->Root;
	if(UOKDreamControl* Field=(bLibrary?LibraryInput:RootInput).Get())if(Field->Input)Field->Input->SetText(Now);
	if(bLibrary){if(LibraryStatus.IsValid())CheckLocalLibrary(Now);}
	else
	{
		// A new game folder means a new catalogue: forget the one read from the old folder, or the picker pages keep
		// answering from it and a root that was just corrected looks as if it changed nothing.
		if(UOKCharacterController* G=GetController())
		{
			G->AppearanceCatalogPath.Reset();
			// A different installation gets its own background index check.
			if(const UKKGameRoot* R=UKKGameRoot::Get();R&&!R->Root.IsEmpty())G->StartInstalledModIndex(R->Mods());
		}
		if(RootStatus.IsValid())CheckGameRoot(Now);
	}
}

void UOKReaderScreen::CheckLocalLibrary(const FString& Library)
{
	FString Message;
	if(Library.IsEmpty())Message=OKReaderT(TEXT("reader.settings.library_unset"));
	else
	{
		const FString Full=FPaths::IsRelative(Library)?FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/Library):Library;
		if(!FPaths::DirectoryExists(Full))Message=OKReaderT(TEXT("reader.settings.library_missing"));
		else{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Full);Message=OKReaderMsg(TEXT("reader.settings.library_ok"),Args);}
	}
	if(UOKDreamControl* C=LibraryStatus.Get()){C->FixedText=Message;C->SetText(Message);}
}

// The current tab takes the .dui's TabOn look (Tab0's), the rest TabOff (Tab1's); before this only Tab0 ever had the
// raised face, so 編輯 looked chosen on every tab. Both looks come from the same .dui for every reader screen: taken
// once, before any tab changed. Also used when a page of another tab is opened directly (前往 設定 › 遊戲目錄).
// The category rail's current entry, and the second-level menu's: drawn as the UI set says.
//
// Dimming the others is the whole mark in the classic set, and it works there because its buttons are filled -- a
// dimmed filled box reads as dimmer. A set whose buttons are see-through has nothing to dim: only the label's ink
// goes from 100% to 70%, which at a glance is no mark at all (the Swiss set, 2026-11-28). Such a set names a wash
// for the current entry (OKReaderUi::FStyle::CurrentMark) and it is painted on instead; a set that leaves the wash
// transparent, as classic does, keeps exactly the behaviour it always had.
//
// Rail buttons outlive a category switch, so the one that was current has to be given its own look back; the
// second-level buttons are built afresh each time and start pristine.
static void PaintEntry(UOKDreamControl* Entry,bool bCurrent,float Dim)
{
	if(!IsValid(Entry))return;
	Entry->SetRenderOpacity(bCurrent?1.f:Dim);
	const FColor Mark=OKReaderUi::Active().Style.CurrentMark;
	if(Mark.A==0)return;
	UDreamButton* B=Entry->Button;if(!B)return;
	if(!GEntryStyle.IsSet())GEntryStyle=B->GetStyle();
	FDreamButtonStyle Style=GEntryStyle.GetValue();
	if(bCurrent){Style.Normal=Mark;Style.Hovered=Mark;Style.Pressed=Mark;Style.Focused=Mark;}
	B->SetStyle(Style);
}

static void PaintTabs(UDreamButton* const (&Tabs)[4],int32 Current)
{
	if(!GTabOnStyle.IsSet()&&Tabs[0]&&Tabs[1]){GTabOnStyle=Tabs[0]->GetStyle();GTabOffStyle=Tabs[1]->GetStyle();}
	for(int32 I=0;I<4;++I)if(Tabs[I])
	{
		if(GTabOnStyle.IsSet())Tabs[I]->SetStyle(I==Current?GTabOnStyle.GetValue():GTabOffStyle.GetValue());
		Tabs[I]->SetRenderOpacity(I==Current?1.f:.62f);
	}
}

void UOKReaderScreen::ShowTab(int32 Index)
{
	Tab=FMath::Clamp(Index,0,3);
	if(Tab!=1)bMakerCharacterLoadWindow=false;
	UDreamButton* Tabs[]={Tab0,Tab1,Tab2,Tab3};
	TOptional<FDreamButtonStyle>& TabOnStyle=GTabOnStyle;TOptional<FDreamButtonStyle>& TabOffStyle=GTabOffStyle;
	if(!TabOnStyle.IsSet()&&Tab0&&Tab1){TabOnStyle=Tab0->GetStyle();TabOffStyle=Tab1->GetStyle();}
	for(int32 I=0;I<4;++I)if(Tabs[I])
	{
		if(TabOnStyle.IsSet())Tabs[I]->SetStyle(I==Tab?TabOnStyle.GetValue():TabOffStyle.GetValue());
		Tabs[I]->SetRenderOpacity(I==Tab?1.f:.62f);
	}
	// The rail lists every category on every tab (the sketch keeps it on the left throughout); 設定 sits alone at its foot.
	for(UOKDreamControl* B:RailButtons)if(IsValid(B))B->DestroyWidget();
	for(UDreamWidget* Gap:RailSpacers)if(IsValid(Gap))Gap->DestroyWidget();
	RailSpacers.Reset();
	RailButtons.Reset();
	int32 First=INDEX_NONE;
	const auto& Style=OKReaderUi::Active().Style;
	static const TMap<FString,FString> MakerCategoryIcons={
		{TEXT("reader.page.face"),TEXT("face")},{TEXT("reader.page.body"),TEXT("body")},
		{TEXT("reader.page.hair"),TEXT("hair")},{TEXT("reader.page.clothes"),TEXT("clothes")},
		{TEXT("reader.page.accessories"),TEXT("accessories")},{TEXT("reader.page.character"),TEXT("character")},
		{TEXT("reader.page.maker_system"),TEXT("system")}};
	if(Style.bMakerLayout&&RailHost)
		if(auto* Wrap=Cast<UDreamLayoutContainerWrapBox>(RailHost->GetLayoutContainer()))Wrap->SetSpacing(FVector2D(Style.MakerRailGap,4));
	MakerRailStack=nullptr;
	for(int32 I=0;I<Categories.Num();++I)
	{
		if(First==INDEX_NONE&&Categories[I].Tab==Tab)First=I;
		if(OKReaderUi::Active().Style.bMakerLayout && (Categories[I].Tab==1||Categories[I].Tab==2))
		{
			RailButtons.Add(nullptr);
			continue;
		}
		// the rail's gap sits before 設定／介面: the page's own Name from pages.json, not the word drawn
		if(!Style.bMakerLayout&&RailHost&&Categories[I].Name==TEXT("設定／介面")/* OK_IDENTITY */)if(UDreamWidget* Gap=MakePanel(RailHost,false,0.f)){RailSpacers.Add(Gap);if(auto* Slot=Gap->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);}
		const FString Label=PageText(Categories[I].Name,Categories[I].NameId);
		const FString* IconName=Style.bMakerLayout?MakerCategoryIcons.Find(Categories[I].NameId):nullptr;
		UOKDreamControl* B=nullptr;
		if(IconName)
		{
			TObjectPtr<UTexture2D>& Icon=MakerIcons.FindOrAdd(*IconName);
			if(!Icon)Icon=FImageUtils::ImportFileAsTexture2D(FPaths::ProjectContentDir()/TEXT("UI/MakerIcons")/(*IconName+TEXT(".png")));
			if(Icon)B=MakeControl(TEXT("Nav"),RailHost);
			if(B)
			{
				B->FixedText=Label;
				B->SetText(Label);
				B->SetToolTipText(FText::FromString(Label));
				B->OnPressed=[this,I](){ShowCategory(I);};
				if(UDreamImage* Picture=B->Picture?Cast<UDreamImage>(B->Picture->GetVisual()):nullptr)
				{
					Picture->SetBrush_Texture(Icon.Get());
					Picture->SetBrushTintColor(Style.bNoticeOnPaper?FColor(21,45,49):FColor::White);
				}
			}
		}
		const bool bIconButton=B!=nullptr;
		// A text entry in a set that keeps the rail one row (the original's BGM slot): stacked in that slot.
		if(!B&&Style.bMakerLayout&&Style.MakerRailTextSlot>0.f&&RailHost)
		{
			if(!MakerRailStack)
			{
				MakerRailStack=MakePanel(RailHost,false,4.f);
				if(MakerRailStack)
				{
					RailSpacers.Add(MakerRailStack);
					MakerRailStack->SetWidth(Style.MakerRailTextSlot);
					if(auto* Slot=MakerRailStack->GetPanelSlot())
						Slot->SetMinDesiredSize(FVector2D(Style.MakerRailTextSlot,Style.MakerRailIcon));
				}
			}
			if(MakerRailStack)
			{
				B=MakeOwnButton(MakerRailStack,Label,[this,I](){ShowCategory(I);});
				if(B)
				{
					const float Height=FMath::FloorToFloat((Style.MakerRailIcon-4.f)*.5f);
					B->SetWidth(Style.MakerRailTextSlot);B->SetSizeDelta(FVector2D(Style.MakerRailTextSlot,Height));
					if(auto* Slot=B->GetPanelSlot())
					{
						Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Fill);
						Slot->SetMinDesiredSize(FVector2D(0,Height));Slot->SetMaxDesiredSize(FVector2D(0,Height));
					}
					if(B->Button){FDreamButtonStyle S=B->Button->GetStyle();S.Height=Height;S.ContentPadding=FMargin(4.f,0.f);B->Button->SetStyle(S);}
					if(UDreamText* T=TextOf(B->Label))
					{
						T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::Ellipsis);
						T->SetBestFit(true);T->SetBestFitMinSize(10.f);
					}
					RailButtons.Add(B);
					continue;
				}
			}
		}
		if(!B)B=MakeOwnButton(RailHost,Label,[this,I](){ShowCategory(I);});
		if(B)
		{
			const float Width=Style.bMakerLayout?(bIconButton?Style.MakerRailIcon:FMath::Max(64.f,TextWidth(Label,20.f)+24.f)):Style.RailButtonWidth;
			B->SetWidth(Width);
			if(auto* Slot=B->GetPanelSlot())
			{
				Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Fill);
				if(Style.bMakerLayout)
				{
					Slot->SetMinDesiredSize(FVector2D(Width,Slot->MinDesiredSize.Y));
					Slot->SetMaxDesiredSize(FVector2D(Width,Slot->MaxDesiredSize.Y));
				}
			}
		}
		RailButtons.Add(B);
	}
	if(First!=INDEX_NONE)ShowCategory(First);
}

void UOKReaderScreen::LanguageChanged()
{
	// The rail is not rebuilt (that would take you back to the first category): its buttons are renamed where they
	// are, and the page you are on is shown again, which redraws the title, the second-level menu and the page.
	for(int32 I=0;I<RailButtons.Num()&&I<Categories.Num();++I)
		if(IsValid(RailButtons[I]))
		{
			UOKDreamControl* Button=RailButtons[I];
			const FString Shown=PageText(Categories[I].Name,Categories[I].NameId);
			Button->FixedText=Shown;Button->SetText(Shown);
			if(!OKReaderUi::Active().Style.bMakerLayout)continue;
			if(Button->GetWidth()==OKReaderUi::Active().Style.MakerRailIcon){Button->SetToolTipText(FText::FromString(Shown));continue;}
			// A text entry stacked in the rail's slot keeps the slot's width.
			if(MakerRailStack&&Button->GetParent()==MakerRailStack)continue;
			const float Width=FMath::Max(64.f,TextWidth(Shown,20.f)+24.f);
			Button->SetWidth(Width);
			if(auto* Slot=Button->GetPanelSlot())
			{
				Slot->SetMinDesiredSize(FVector2D(Width,Slot->MinDesiredSize.Y));
				Slot->SetMaxDesiredSize(FVector2D(Width,Slot->MaxDesiredSize.Y));
			}
		}
	RefreshChromeLabels();
	if(Categories.IsValidIndex(Category))ShowCategory(Category,Sub);
}

void UOKReaderScreen::ShowCategory(int32 Index,int32 SubIndex)
{
	if(!Categories.IsValidIndex(Index))return;
	const bool bRetainPageOffset=LeftScroll&&Index==Category&&SubIndex==Sub&&OKReaderUi::Active().Style.bMakerLayout;
	const float PreviousPageOffset=bRetainPageOffset?LeftScroll->GetScrollOffset():0.f;
	if(Category!=Index||Sub!=SubIndex)
	{
		if(UOKCharacterController* G=Controller.Get())
			FMemory::Memzero(G->bAccessoryFineStep);
		MakerFacePicker.Reset();
		MakerEyePicker.Reset();
		MakerEyeColour.Reset();
		MakerFaceMaterialScope.Reset();
	}
	if(Controller.IsValid())Controller->MakerLinkedEyeAsset.Reset();
	const float MenuOffset=MakerSubMenu&&Category==Index?MakerSubMenu->GetScrollOffset():0.f;
	ClearPage();
	Category=Index;const FCategory& C=Categories[Index];
	if(C.Tab!=Tab){Tab=C.Tab;UDreamButton* Tabs[4]={Tab0,Tab1,Tab2,Tab3};PaintTabs(Tabs,Tab);}
	for(int32 I=0;I<RailButtons.Num();++I)PaintEntry(RailButtons[I],I==Index,.7f);
	if(auto* T=TextOf(CategoryTitle))T->SetText(FText::FromString(PageText(C.Name,C.NameId)));
	// Only the page shown has its own controls up (its enter shows them again).
	OKReaderPageItems::ShowOnly(nullptr);
	if(C.OnEnter)C.OnEnter();
	Sub=FMath::Clamp(SubIndex,0,FMath::Max(0,C.Groups.Num()-1));
	// The second-level menu: one button per group; the page shows the chosen group.
	if(C.Groups.Num()>1)for(int32 I=0;I<C.Groups.Num();++I)
	{
		UDreamWidget* Host=MakerSubMenu?static_cast<UDreamWidget*>(MakerSubMenu.Get()):SubMenuHost.Get();
		UOKDreamControl* B=MakeOwnButton(Host,PageText(C.Groups[I].Name,C.Groups[I].NameId),[this,Index,I](){ShowCategory(Index,I);});
		if(B)
		{
			PaintEntry(B,I==Sub,.65f);
			if(OKReaderUi::Active().Style.bMakerLayout)
			{
				const float Height=OKReaderUi::Active().Style.MakerSubHeight;
				B->SetSizeDelta(FVector2D(112.f,Height));
				if(auto* Slot=B->GetPanelSlot())
				{
					Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Fill);
					Slot->SetMinDesiredSize(FVector2D(0,Height));
					Slot->SetMaxDesiredSize(FVector2D(0,Height));
					Slot->SetPadding(FMargin(0,0,0,OKReaderUi::Active().Style.MakerSubGap));
				}
				if(B->Button)
				{
					FDreamButtonStyle Style=B->Button->GetStyle();
					Style.Height=Height;
					Style.ContentPadding=FMargin(5.f,1.f);
					B->Button->SetStyle(Style);
				}
				if(UDreamText* Label=TextOf(B->Label))
				{
					Label->SetAutoWrapText(false);
					Label->SetOverflowType(EDreamUITextOverflowType::HorizontalOverflow);
					Label->SetBestFit(true);
					Label->SetBestFitMinSize(10.f);
				}
			}
			// The editor shell's left column: one 136 x 32 entry a row, the size of the face page's tabs beside it.
			if(B&&OKReaderUi::Active().Style.bEditorShell)
			{
				constexpr float Height=32.f;
				B->SetSizeDelta(FVector2D(136.f,Height));
				if(auto* Slot=B->GetPanelSlot())
				{
					Slot->SetHorizontalAlignment(EDreamPanelHorizontalAlignment::Fill);
					Slot->SetMinDesiredSize(FVector2D(136.f,Height));
					Slot->SetMaxDesiredSize(FVector2D(0,Height));
				}
				if(UDreamText* Label=TextOf(B->Label))
				{
					Label->SetAutoWrapText(false);
					Label->SetOverflowType(EDreamUITextOverflowType::HorizontalOverflow);
					Label->SetBestFit(true);
					Label->SetBestFitMinSize(10.f);
				}
			}
			SubButtons.Add(B);Controls.Remove(B);
		}
	}
	if(SubMenuHost)SubMenuHost->SetShown(C.Groups.Num()>1);
	// A floating list's window goes with it, or its empty face would hold the page off to the right.
	if(SubMenuWindow)SubMenuWindow->SetShown(C.Groups.Num()>1);
	if(MakerSubMenu)
	{
		MakerSubMenu->RefreshContentExtent();
		MakerSubMenu->SetScrollOffset(MenuOffset);
	}
	if(LeftScroll&&C.Groups.IsValidIndex(Sub))
	{
		if(C.Groups[Sub].OnEnter)C.Groups[Sub].OnEnter();
		UDreamWidget* Page=MakePanel(nullptr,false,OKReaderUi::Active().Style.PageSpacing);
		if(Page){LeftScroll->AddContent(Page);PageWidgets.Add(Page);ShowPagesErrors(Page);}
		for(const TWeakObjectPtr<UWidget>& Source:C.Groups[Sub].Sources)if(Source.IsValid()&&Page&&(!C.Groups[Sub].bShownOnly||IsUmgShown(Source.Get())))Mirror(Source.Get(),Page,false);
		ShownSignature=C.Groups[Sub].Signature?C.Groups[Sub].Signature():FString();
		if(C.Groups[Sub].Build&&Page)C.Groups[Sub].Build(Page);
		// The card list: a search and a grid of the cards' pictures (BuildCardGrid).
		if(Tab==1&&Page&&Controller.IsValid())BuildCardGrid(Page,false);
		if(bRetainPageOffset)
		{
			LeftScroll->RefreshContentExtent();
			LeftScroll->SetScrollOffset(PreviousPageOffset);
		}
		else LeftScroll->ScrollToStart();
		PlayPageIn(Page);
	}
	SyncEditorShell();
}

// Off for a measurement or for someone who would rather have none: ok.ReaderMotion 0. It only stops the page coming
// in; the controls' own hover and press transitions are their style's (DUI/SwissPreset.dui).
static TAutoConsoleVariable<int32> GReaderMotion(TEXT("ok.ReaderMotion"),1,
	TEXT("1: the card reader's page animation where its interface asks for one. 0: pages open at once."),ECVF_Default);

// The page that just opened, coming in (the set's, FStyle::bMotion). Two properties and no others: the page's render
// opacity and its render offset, both of which the renderer applies to what is already laid out -- the package's
// motion spec (UI-RESET/docs/MOTION.md: 167 ms, cubic-out, 24 px, rows 40 ms apart) and its budget (no layout, no
// texture, no allocation per frame) come to the same thing.
//
// Nothing in the reader waits for this. The page is built, filled and hit-testable before the first frame of it is
// drawn; pressing something while it runs acts at once, and opening the next page destroys this one with its tweens.
// A machine that is already struggling gets none of it: three slow frames in a row turn it off until the next page.
void UOKReaderScreen::PlayPageIn(UDreamWidget* Page)
{
	PageInDeadline=-1.f;
	// Re-evaluated here and nowhere else: the frames since the last slow one are what says the machine is keeping up.
	if(bMotionOff&&SlowFrames==0)bMotionOff=false;
	if(!Page||!OKReaderUi::Active().Style.bMotion||bMotionOff||GReaderMotion.GetValueOnGameThread()==0)return;
	constexpr float Duration=.167f,RowStep=.04f,Slide=24.f;
	Page->SetRenderOpacity(0.f);
	Page->SetRenderTranslation(FVector(0,-Slide,0));
	Page->RenderOpacityTo(1.f,Duration,0.f,EDreamTweenEase::OutCubic);
	Page->RenderOffsetTo(FVector2D::ZeroVector,Duration,0.f,EDreamTweenEase::OutCubic);
	// The rows after it, 40 ms apart -- but only the first ten steps and only the first two dozen rows: a page of 60
	// (全部屬性) would otherwise take two and a half seconds to finish arriving, which is the opposite of the point.
	int32 N=0;
	for(UDreamWidget* Row:Page->GetChildren())
	{
		if(!IsValid(Row))continue;
		Row->SetRenderOpacity(0.f);
		Row->RenderOpacityTo(1.f,Duration,FMath::Min(N,9)*RowStep,EDreamTweenEase::OutCubic);
		if(++N>=24)break;
	}
	if(N>0)PageInDeadline=GetWorld()?GetWorld()->GetTimeSeconds()+1.f:-1.f;
}

// Whatever happened to the tweens, nothing stays invisible: a second after the page came in, every row it hid is
// shown. (A tween that is replaced or killed leaves its property where it was, and a row left at zero would be a
// blank page with no way back.)
void UOKReaderScreen::TickPageIn()
{
	if(PageInDeadline<0.f||!GetWorld()||GetWorld()->GetTimeSeconds()<PageInDeadline)return;
	PageInDeadline=-1.f;
	if(UDreamWidget* Page=PageWidgets.Num()?PageWidgets.Last():nullptr;IsValid(Page))
	{
		if(Page->GetRenderOpacity()<1.f)Page->SetRenderOpacity(1.f);
		for(UDreamWidget* Row:Page->GetChildren())if(IsValid(Row)&&Row->GetRenderOpacity()<1.f)Row->SetRenderOpacity(1.f);
	}
}

// The two panels are frosted glass over the 3D view, where the set has the nodes for it (DUI/ReaderSwiss: a
// BackgroundBlur behind each panel's face, the face itself only the frame). "ok.ReaderGlass 0" takes the blur away
// and puts paper at 96% back in the face, which is also what the design package asks for where real-time blur is
// not to be had. A set without those nodes -- classic, legacy -- is not touched at all.
void UOKReaderScreen::ApplyGlass()
{
	const int32 Want=GReaderGlass.GetValueOnGameThread()!=0?1:0;
	if(ShownGlass==Want)return;
	ShownGlass=Want;
	// Paper at 96% when the blur is off; nothing at all when it is on, because the glass behind already carries it.
	const FColor Body=Want?FColor(0,0,0,0):FColor(242,239,232,245);
	UDreamWidget* Glass[2]={LeftGlass,RightGlass};
	UDreamWidget* Faces[2]={LeftFace,RightFace};
	for(int32 I=0;I<2;++I)
	{
		UDreamWidget* G=Glass[I];
		if(!G)continue;
		G->SetShown(Want!=0);
		if(UDreamWidget* F=Faces[I])if(UDreamRectBlock* Rect=Cast<UDreamRectBlock>(F->GetVisual()))Rect->SetBodyColor(Body);
	}
}

// Space (and the pointer resting at either edge) takes the two panels away and brings them back, where the set asks
// for it. They fade and slide 12 px outwards together, 167 ms, the same clock as a page coming in; the model is not
// touched, because the panels are drawn over the view rather than beside it -- hiding them only uncovers what is
// already there. Once the fade is over they are SetShown(false), so an invisible panel cannot swallow a click.
void UOKReaderScreen::ShowPanels(bool bShow)
{
	if(bPanelsShown==bShow)return;
	bPanelsShown=bShow;
	constexpr float Duration=.167f,Slide=12.f;
	UDreamWidget* Both[2]={LeftPanel,RightPanel};
	const float Out[2]={-Slide,Slide};
	for(int32 I=0;I<2;++I)if(UDreamWidget* P=Both[I])
	{
		if(bShow)P->SetShown(true);
		P->RenderOpacityTo(bShow?1.f:0.f,Duration,0.f,EDreamTweenEase::OutCubic);
		P->RenderOffsetTo(FVector2D(bShow?0.f:Out[I],0.f),Duration,0.f,EDreamTweenEase::OutCubic);
	}
	// Taken away, they are hidden for good once the fade is over; brought back, nothing is left to do.
	HidePanelsAt=bShow?-1.f:(GetWorld()?GetWorld()->GetTimeSeconds()+Duration:-1.f);
	if(bShow)ShowNotice(OKReaderPanelsNote,0.f,FColor::White,FString());
	else ShowNotice(OKReaderPanelsNote,3.f,FColor(90,90,90),OKReaderT(TEXT("reader.page.space_shows_panels")));
}

// Space, and the pointer resting at either edge for 400 ms. Not while a field is being typed into: the reader's
// search boxes are DreamGUI's own, so the question goes to its event system rather than to Slate's focus.
void UOKReaderScreen::TickPanels(float DeltaSeconds)
{
	if(HidePanelsAt>0.f&&GetWorld()&&GetWorld()->GetTimeSeconds()>=HidePanelsAt)
	{
		HidePanelsAt=-1.f;
		if(!bPanelsShown){if(LeftPanel)LeftPanel->SetShown(false);if(RightPanel)RightPanel->SetShown(false);}
	}
	if(!OKReaderUi::Active().Style.bSpaceHides){if(!bPanelsShown)ShowPanels(true);return;}
	APlayerController* PC=GetOwningPlayer();
	if(PC&&PC->WasInputKeyJustPressed(EKeys::SpaceBar))
	{
		const UDreamEventSystem* Events=UDreamEventSystem::GetDreamEventSystemInstance(this,0);
		const UDreamWidget* Picked=Events?Events->GetCurrentSelectedComponent(DreamUIPointerIds::Mouse):nullptr;
		const bool bTyping=Picked&&(Picked->IsA<UDreamTextInput>()||Picked->GetTypedOuter<UDreamTextInput>()!=nullptr);
		if(!bTyping){ShowPanels(!bPanelsShown);return;}
	}
	if(bPanelsShown){EdgeHold=0.f;return;}
	// Back when the pointer rests at an edge for 400 ms, so brushing past on the way somewhere does not undo it.
	float X=0.f,Y=0.f;int32 W=0,H=0;
	if(!PC||!PC->GetMousePosition(X,Y)){EdgeHold=0.f;return;}
	PC->GetViewportSize(W,H);
	if(W<=0){EdgeHold=0.f;return;}
	const float Edge=8.f*FMath::Max(1.f,H/1080.f);
	EdgeHold=(X<=Edge||X>=W-Edge)?EdgeHold+DeltaSeconds:0.f;
	if(EdgeHold>=.4f){EdgeHold=0.f;ShowPanels(true);}
}

UOKCharacterController* UOKReaderScreen::GetController() const{return Controller.Get();}

// The page's picker and editor, opened with its scope once the controller can: a page entered while the catalog is read
// (or a card loads) would otherwise stay without them. Asked once it shows (or a request for it is on its way).
void UOKReaderScreen::ApplyWantedScopes()
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!G->bModelLayout||G->bAppearanceBusy||G->bPropertyBusy||G->bLoadInFlight)return;
	auto IsOpen=[](UWidget* W){return W&&W->GetVisibility()!=ESlateVisibility::Collapsed;};
	if(WantedTargets.IsSet())
	{
		G->SetAppearanceScope(WantedTargets.GetValue());
		if(IsOpen(G->AppearancePanel)||G->bAppearanceBusy)WantedTargets.Reset();
	}
	if(WantedProperties.IsSet()&&!G->bAppearanceBusy)
	{
		G->SetPropertyScope(WantedProperties.GetValue());
		if(IsOpen(G->PropertyPanel)||G->bPropertyBusy)WantedProperties.Reset();
	}
}

FString UOKReaderScreen::PageFit() const
{
	// The right column is measured the same way and reported on its own line: it scrolls its blocks the way the left
	// one scrolls a page, and when a set opens the blocks it has to.
	FString Right=TEXT("rightfit: no column");
	if(RightScroll)
	{
		const UDreamWidget* Content=RightScroll->GetContentNode();
		const UDreamLayoutContainer* Layout=Content?Content->GetLayoutContainer():nullptr;
		const float Height=Layout?Layout->GetLayoutPreferredSize().Y:-1.f;
		const float View=RightScroll->GetHeight(),End=RightScroll->GetScrollOffsetOfEnd();
		const float Need=FMath::Max(0.f,Height-View);
		// Both ways round, unlike the page above: a column whose extent is left over from taller content scrolls past
		// its own end into empty paper, which is what a stale extent looks like (measured 2026-11-28: fold a block
		// with no RefreshContentExtent and content falls to 1700 while scroll_end stays at 3052).
		const float Slack=FMath::Max(8.f,Need*.03f);
		const bool bOk=Height>=0&&End+Slack>=Need&&End-Slack<=Need;
		Right=FString::Printf(TEXT("rightfit blocks=%d content=%.0f view=%.0f scroll_end=%.0f need=%.0f view_fraction=%.3f %s"),
			Drawers.Num(),Height,View,End,Need,RightScroll->GetViewFraction(),bOk?TEXT("ok"):TEXT("MISMATCH"));
	}
	if(!LeftScroll||PageWidgets.IsEmpty())return TEXT("pagefit: no page\n")+Right;
	const UDreamWidget* Page=PageWidgets.Last();
	const UDreamLayoutContainer* PageLayout=Page?Page->GetLayoutContainer():nullptr;
	const float Height=PageLayout?PageLayout->GetLayoutPreferredSize().Y:-1.f;
	const float View=LeftScroll->GetHeight(),End=LeftScroll->GetScrollOffsetOfEnd();
	// The page's own height less the view is what scrolling must cover; a little slack for the padding round it.
	const float Need=FMath::Max(0.f,Height-View);
	const bool bOk=Height>=0&&End+FMath::Max(8.f,Need*.03f)>=Need;
	const FString Where=Categories.IsValidIndex(Category)&&Categories[Category].Groups.IsValidIndex(Sub)?Categories[Category].Name+TEXT("›")+Categories[Category].Groups[Sub].Name:CurrentCategory();
	return FString::Printf(TEXT("pagefit %s page=%.0f view=%.0f scroll_end=%.0f need=%.0f view_fraction=%.3f %s\n%s"),*Where,Height,View,End,Need,LeftScroll->GetViewFraction(),bOk?TEXT("ok"):TEXT("MISMATCH"),*Right);
}

void UOKReaderScreen::ScrollLeftPage(float Progress){if(LeftScroll)LeftScroll->SetScrollProgress(FMath::Clamp(Progress,0.f,1.f));}

namespace OKReaderPaths
{
	// A drawer title without the fold arrow it shows.
	static FString Title(const UOKDreamControl* D)
	{
		FString T=D->FixedText.IsEmpty()?D->GetShownText():D->FixedText;
		T.TrimStartAndEndInline();
		while(T.Len()&&FCString::Strchr(TEXT("▸▾►▼▶▲"),T[T.Len()-1]))T.LeftChopInline(1);
		return T.TrimEnd();
	}
	// The kind of control (WBP_OKSlider_C: "Slider").
	static FString Kind(const UOKDreamControl* C)
	{
		FString K=C->GetClass()->GetName();K.RemoveFromStart(TEXT("WBP_OK"));K.RemoveFromEnd(TEXT("_C"));return K;
	}
	// What a control is called: the text it shows, unless that is empty or a value (a number, which changes), then its kind.
	static FString Name(const UOKDreamControl* C)
	{
		if(!C->PathName.IsEmpty())return C->PathName;
		const FString T=C->GetShownText().TrimStartAndEnd();
		if(T.IsEmpty())return Kind(C);
		bool bValue=true;
		for(TCHAR Ch:T)if(!(FChar::IsDigit(Ch)||Ch==TEXT('.')||Ch==TEXT('-')||Ch==TEXT('+')||Ch==TEXT('%')||Ch==TEXT(' ')||Ch==TEXT(','))){bValue=false;break;}
		return bValue?Kind(C):T;
	}
	// The label of the row a control sits in: the first Label among its siblings (not itself), in a horizontal row only
	// (a column's labels title the controls under them, not one row).
	static FString RowLabel(const UOKDreamControl* C)
	{
		const UDreamWidget* P=C->GetParent();if(!P||!(Cast<UDreamLayoutContainerHorizontalBox>(P->GetLayoutContainer())||Cast<UDreamLayoutContainerWrapBox>(P->GetLayoutContainer())))return FString();
		for(const UDreamWidget* W:P->GetChildren())
			if(const UOKDreamControl* L=Cast<UOKDreamControl>(W);L&&L!=C&&Kind(L)==TEXT("Label"))
			{
				const FString N=Name(L);
				if(N!=TEXT("Label"))return N;
			}
		return FString();
	}
}

FString UOKReaderScreen::ControlPath(const UOKDreamControl* C) const
{
	if(!C)return FString();
	const FString Caption=OKReaderPaths::Name(C);
	auto Has=[C](const TArray<TObjectPtr<UOKDreamControl>>& List){for(const UOKDreamControl* X:List)if(X==C)return true;return false;};
	if(Has(CardButtons))return TEXT("卡片›")+Caption;
	if(Has(RailButtons))return TEXT("分類›")+Caption;
	if(Has(SubButtons))return CurrentCategory()+TEXT("›")+Caption;
	if(Has(Drawers))return TEXT("抽屜›")+OKReaderPaths::Title(C);
	FString Leaf=Caption;
	if(OKReaderPaths::Kind(C)!=TEXT("Label")){const FString Row=OKReaderPaths::RowLabel(C);if(!Row.IsEmpty()&&Row!=Caption)Leaf=Row+TEXT("›")+Caption;}
	for(const UDreamWidget* P=C->GetParent();P;P=P->GetParent())
	{
		for(const UOKDreamControl* D:Drawers)if(IsValid(D)&&D->Body==P)return OKReaderPaths::Title(D)+TEXT("›")+Leaf;
		if(P==CameraBarHost)return TEXT("鏡頭›")+Leaf;
		if(P==LeftScroll)
		{
			FString Where=CurrentCategory();
			if(Categories.IsValidIndex(Category)&&Categories[Category].Groups.IsValidIndex(Sub))Where+=TEXT("›")+Categories[Category].Groups[Sub].Name;
			return Where+TEXT("›")+Leaf;
		}
	}
	return Leaf;
}

// Every shown control and its path; a path two controls would share gets " #2", " #3" ... in screen order.
static void OKReaderAllControls(const UOKReaderScreen* S,TArray<UOKDreamControl*>& All,TArray<FString>& Paths,
	const TArray<TObjectPtr<UOKDreamControl>>& Controls,const TArray<TObjectPtr<UOKDreamControl>>& SubButtons,const TArray<TObjectPtr<UOKDreamControl>>& RailButtons,
	const TArray<TObjectPtr<UOKDreamControl>>& Drawers,const TArray<TObjectPtr<UOKDreamControl>>& CardButtons)
{
	for(UOKDreamControl* C:Controls)if(IsValid(C))All.Add(C);
	for(UOKDreamControl* C:SubButtons)if(IsValid(C))All.AddUnique(C);
	for(UOKDreamControl* C:RailButtons)if(IsValid(C))All.AddUnique(C);
	for(UOKDreamControl* C:Drawers)if(IsValid(C))All.AddUnique(C);
	for(UOKDreamControl* C:CardButtons)if(IsValid(C))All.AddUnique(C);	// the card list's tiles (by the name they show)
	All.RemoveAll([](const UOKDreamControl* C){return !C->GetShown();});
	TMap<FString,int32> Seen;
	for(const UOKDreamControl* C:All)
	{
		const FString P=S->ControlPath(C);
		const int32 N=++Seen.FindOrAdd(P);
		Paths.Add(N>1?FString::Printf(TEXT("%s #%d"),*P,N):P);
	}
}

bool UOKReaderScreen::PressControl(const FString& Text,int32 Index,FString* OutNote,const FString* SetTo)
{
	TArray<UOKDreamControl*> All;TArray<FString> Paths;
	OKReaderAllControls(this,All,Paths,Controls,SubButtons,RailButtons,Drawers,CardButtons);
	// A path names one control; a text may name several. Exact first, then containing it.
	const bool bPath=Text.Contains(TEXT("›"))||Paths.Contains(Text);
	TArray<int32> Found;
	for(int32 Pass=0;Pass<2&&Found.IsEmpty();++Pass)
		for(int32 I=0;I<All.Num();++I)
		{
			const FString Name=bPath?Paths[I]:All[I]->GetShownText().TrimStartAndEnd();
			if(Pass==0?Name==Text:Name.Contains(Text))Found.Add(I);
		}
	auto List=[&Paths](const TArray<int32>& Of){FString L;for(int32 I=0;I<Of.Num();++I)L+=FString::Printf(TEXT("\n  #%d %s"),I,*Paths[Of[I]]);return L;};
	if(Found.IsEmpty()){if(OutNote)*OutNote=TEXT("no shown control named ")+Text;return false;}
	int32 Pick=0;
	if(Index>=0)
	{
		if(!Found.IsValidIndex(Index)){if(OutNote)*OutNote=FString::Printf(TEXT("only %d control(s) named %s:"),Found.Num(),*Text)+List(Found);return false;}
		Pick=Index;
	}
	else if(Found.Num()>1){if(OutNote)*OutNote=FString::Printf(TEXT("ambiguous: %d controls named %s; give the path or #N:"),Found.Num(),*Text)+List(Found);return false;}
	// Not shown or disabled: say so instead of "pressed" (Press would do nothing and the caller would take it as done).
	if(!All[Found[Pick]]->IsOnScreen()||!All[Found[Pick]]->IsOperable())
	{
		if(OutNote)*OutNote=FString::Printf(TEXT("not pressed: %s is %s"),*Paths[Found[Pick]],All[Found[Pick]]->IsOnScreen()?TEXT("disabled"):TEXT("not shown now"));
		return false;
	}
	if(OutNote)
	{
		*OutNote=(SetTo?FString::Printf(TEXT("set %s = "),*Paths[Found[Pick]])+*SetTo:TEXT("pressed ")+Paths[Found[Pick]]);
		// A short name matched exactly while other controls contain it: say which, so a caller meaning one of them notices.
		if(!bPath)
		{
			TArray<int32> Also;
			for(int32 I=0;I<All.Num();++I)if(!Found.Contains(I)&&All[I]->GetShownText().Contains(Text))Also.Add(I);
			if(Also.Num())*OutNote+=TEXT("\n(also containing it, by path:")+List(Also)+TEXT(")");
		}
	}
	if(SetTo)
	{
		FString Why;
		if(All[Found[Pick]]->SetValue(*SetTo,&Why))return true;
		if(OutNote)*OutNote+=TEXT(" failed: ")+Why;
		return false;
	}
	return All[Found[Pick]]->Press();
}

void UOKReaderScreen::ListControls(FOutputDevice& Out,const FString& Filter) const
{
	TArray<UOKDreamControl*> All;TArray<FString> Paths;
	OKReaderAllControls(this,All,Paths,Controls,SubButtons,RailButtons,Drawers,CardButtons);
	// Every control the pages made, shown or not: one not on screen now (another tab, a folded drawer) or disabled is
	// marked after two spaces, so a script can tell before pressing it (press/set refuse those).
	for(int32 I=0;I<Paths.Num();++I)if(Filter.IsEmpty()||Paths[I].Contains(Filter))
		Out.Log(Paths[I]+(!All[I]->IsOnScreen()?TEXT("  [not shown]"):!All[I]->IsOperable()?TEXT("  [disabled]"):TEXT("")));
}

void UOKReaderScreen::WhereControls(FOutputDevice& Out,const FString& Filter) const
{
	TArray<UOKDreamControl*> All;TArray<FString> Paths;
	OKReaderAllControls(this,All,Paths,Controls,SubButtons,RailButtons,Drawers,CardButtons);
	for(int32 I=0;I<Paths.Num();++I)
	{
		if((!Filter.IsEmpty()&&!Paths[I].Contains(Filter))||!All[I]->IsOnScreen())continue;
		const UDreamCanvas* Canvas=All[I]->GetRootCanvas();
		if(!Canvas)continue;
		const FVector2D Center=All[I]->GetLocalSpaceCenter();FVector2D At;
		const FIntPoint Size=Canvas->GetViewportSize();
		if(!UDreamCanvas::ProjectWorldToScreenWithViewProjectionMatrix(Canvas->GetViewProjectionMatrix(),FVector2D(Size),All[I]->GetWorldTransform().TransformPosition(FVector(0,Center.X,Center.Y)),At))continue;
		// The control's middle in the window's pixels, as ui_mouse takes them.
		Out.Logf(TEXT("at %.0f %.0f of %dx%d %s"),At.X,Size.Y-At.Y,Size.X,Size.Y,*Paths[I]);
	}
}

void UOKReaderScreen::ListPlaces(FOutputDevice& Out,const FString& Filter) const
{
	UDreamCanvas* Canvas=GetRootCanvas();if(!Canvas)return;
	const FMatrix View=Canvas->GetViewProjectionMatrix();const FVector2D Size(Canvas->GetViewportSize());
	const auto Place=[&](const UDreamWidget* W)
	{
		FBox2D Box(ForceInit);
		for(const FVector2D& P:{W->GetLocalSpaceLeftBottomPoint(),W->GetLocalSpaceRightTopPoint()})
		{FVector2D At;if(UDreamCanvas::ProjectWorldToScreenWithViewProjectionMatrix(View,Size,W->GetWorldTransform().TransformPosition(FVector(0,P.X,P.Y)),At))Box+=FVector2D(At.X,Size.Y-At.Y);}
		return Box;
	};
	TArray<UOKDreamControl*> All;TArray<FString> Paths;
	OKReaderAllControls(this,All,Paths,Controls,SubButtons,RailButtons,Drawers,CardButtons);
	const UDreamWidget* Scroll=LeftScroll;const FBox2D Page=Scroll?Place(Scroll):FBox2D(ForceInit);
	for(int32 I=0;I<Paths.Num();++I)if((Filter.IsEmpty()||Paths[I].Contains(Filter))&&All[I]->IsOnScreen()&&All[I]->IsOperable())
	{
		const FBox2D Box=Place(All[I]);if(!Box.bIsValid)continue;
		// Scrolled out of the page: under its edge the mouse meets something else.
		bool bInPage=false;for(const UDreamWidget* Up=All[I];Up&&!bInPage;Up=Up->GetParent())bInPage=Up==Scroll;
		if(!FBox2D(FVector2D::ZeroVector,Size).IsInside(Box.GetCenter())||(bInPage&&!Page.IsInside(Box.GetCenter())))continue;
		// A slider says where it stands (did the drag move it?), a list what it is on and, open, where its rows are; a box its text.
		const UDreamDropdown* List=All[I]->Choice;
		const FString Value=All[I]->Slider?FString::Printf(TEXT(" =%.5f"),All[I]->Slider->GetValue()):List?FString::Printf(TEXT(" #%d/%d%s"),List->GetSelectedIndex(),List->GetOptionCount(),List->IsOpen()?TEXT(" open"):TEXT("")):All[I]->Input?FString::Printf(TEXT(" \"%s\""),*All[I]->Input->GetText().Left(40)):FString();
		Out.Logf(TEXT("PLACE %.0f %.0f %.0f %.0f%s  %s"),Box.GetCenter().X,Box.GetCenter().Y,Box.GetSize().X,Box.GetSize().Y,*Value,*Paths[I]);
		if(List&&List->IsOpen()){const auto Rows=List->GetItemRows();for(int32 R=0;R<Rows.Num();++R){const FBox2D B=Place(Rows[R]);if(B.bIsValid)Out.Logf(TEXT("ROW %d %.0f %.0f %.0f %.0f"),R,B.GetCenter().X,B.GetCenter().Y,B.GetSize().X,B.GetSize().Y);}}
	}
}

float UOKReaderScreen::UiScaleOf(const UOKCharacterController* G)
{
	// The old screen's 顯示字級 is 8 by default (its UMG drawn at half its 16-point design): 8 draws this screen as
	// designed; 6 is three quarters, 12 and up one and a half (wider would leave no 3D view between the two panels).
	const float Size=G&&FMath::IsFinite(G->EditorFontSize)?G->EditorFontSize:8.f;
	return FMath::Clamp(Size/8.f,.75f,1.5f);
}

void UOKReaderScreen::ReaderRenderSettings()
{
	// The serial render graph (r.RDG.ParallelExecute=0) keeps the reader's GPU page fault away only when it is set before
	// the first frame: the reader's launcher puts it on the command line (run_card_reader_development.lua). Set while
	// running it did not (2026-11-19, e-cardload's four cases: set at runtime crashed on card 7; back from the studio,
	// where it had been given back and taken again, on card 4). So it is never switched here, for the one-on-one and the
	// studio of this process too; a process started without it (a stage exe run directly, -ParallelRDG) is said so.
	if(IConsoleVariable* Parallel=IConsoleManager::Get().FindConsoleVariable(TEXT("r.RDG.ParallelExecute")))
		if(Parallel->GetInt()!=0)
			UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen: r.RDG.ParallelExecute is %d, not 0 from startup: the card reader runs without its GPU page fault mitigation (start it with CardReaderDevelopment.cmd / reader_launch)"),Parallel->GetInt());
	// The texture pool defrag off while the reader screen runs, and after (as since 2026-11-19 morning).
	if(IConsoleVariable* Defrag=IConsoleManager::Get().FindConsoleVariable(TEXT("d3d12.VRAMTexturePoolDefrag")))
		if(Defrag->GetInt()!=0){Defrag->Set(0,ECVF_SetByCode);UE_LOG(LogTemp,Display,TEXT("ok.ReaderScreen: d3d12.VRAMTexturePoolDefrag 0"));}
}

bool UOKReaderScreen::ViewSpan(const FVector2D& ViewportSize,float& OutLeft,float& OutRight,float& OutTop,float* OutBottom) const
{
	if(!bBuilt||ViewportSize.X<=0.f||ViewportSize.Y<=0.f)return false;
	// The screen canvas scales with the viewport height (Open: 1920x1080 reference, matched on height).
	const float Scale=ViewportSize.Y/1080.f*UiScale;
	OutLeft=LeftWidth*Scale;OutRight=ViewportSize.X-RightWidth*Scale;
	// A top camera bar pushes the preview down. Bottom camera controls leave that space free.
	const auto& Style=OKReaderUi::Active().Style;
	OutTop=(20.f+(Style.bMakerLayout?0.f:Style.CameraBarHeight))*Scale;
	if(OutBottom)*OutBottom=ViewportSize.Y-(Style.bMakerLayout?(Style.CameraBarHeight+24.f)*Scale:0.f);
	// And below the notice while it shows (unless it sits in the corner beside the head).
	if(Style.NoticeWidth<=0.f&&Notice&&bNoticeShown&&!ShownNotice.IsEmpty())OutTop+=(Notice->GetHeight()+8.f)*Scale;
	return OutRight>OutLeft;
}

void UOKReaderScreen::SetLeftWidth(float Width)
{
	// No wider than leaves the camera bar its room (the screen is 1080 design pixels high, as wide as its aspect makes it).
	float Max=1000.f;
	if(GEngine&&GEngine->GameViewport&&GEngine->GameViewport->Viewport){const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();if(Size.Y>0)Max=FMath::Min(Max,Size.X*1080.f/Size.Y-RightWidth-32.f-CameraBarWidth);}
	// 540: narrower cuts the slider rows (their label, value and reset button keep their widths).
	const float Min=OKReaderUi::Active().Style.LeftMin;
	LeftWidth=FMath::Clamp(Width,Min,FMath::Max(Min,Max));Layout();
}

void UOKReaderScreen::Layout()
{
	const auto& Style=OKReaderUi::Active().Style;
	if(LeftPanel)LeftPanel->SetWidth(LeftWidth);
	if(RightPanel)
	{
		// Leave room above the tools for the shared Slate interface dropdown (RightTop), and below them what the set's
		// original leaves free (KKS's draw panel stops 30 short of the foot).
		RightPanel->SetSizeDelta(FVector2D(RightWidth, -(Style.RightTop+Style.RightBottom)));
		RightPanel->SetVerticalAnchoredPosition(-(Style.RightTop-Style.RightBottom)*.5f);
	}
	// The camera bar spans the 3D view between the two panels, 16 px clear of each -- or, in a set whose name plate sits
	// at the foot of the view, from the left panel to CameraBarEnd.
	if(CameraBar)
	{
		float RightMargin=RightWidth+16.f;
		if(Style.CameraBarEnd>0.f&&GEngine&&GEngine->GameViewport&&GEngine->GameViewport->Viewport)
		{
			const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();
			if(Size.Y>0)RightMargin=FMath::Max(0.f,Size.X*1080.f/(Size.Y*FMath::Max(.01f,UiScale))-Style.CameraBarEnd);
		}
		CameraBar->SetSizeDelta(FVector2D(-(LeftWidth+16.f+RightMargin),Style.CameraBarHeight));
		CameraBar->SetHorizontalAnchoredPosition((LeftWidth+16.f-RightMargin)*.5f);
	}
	if(NamePlate)NamePlate->SetHorizontalAnchoredPosition(Style.NamePlateX>0.f?Style.NamePlateX:-(RightWidth+16.f));
	if(OutfitBar)OutfitBar->SetHorizontalAnchoredPosition(Style.OutfitX>0.f?Style.OutfitX:LeftWidth+16.f);
	if(Style.NoticeWidth>0.f)
	{
		// A corner set: both hang beside the right panel, the .dui anchoring them to the top-right corner.
		const float X=-(RightWidth+Style.NoticeRightGap);
		if(Notice){Notice->SetSizeDelta(FVector2D(Style.NoticeWidth,Notice->GetSizeDelta().Y));Notice->SetHorizontalAnchoredPosition(X);ShownNotice.Reset();}
		if(Busy){Busy->SetSizeDelta(FVector2D(Style.NoticeWidth,Busy->GetSizeDelta().Y));Busy->SetHorizontalAnchoredPosition(X);ShownBusy.Reset();}
		return;
	}
	// The notice spans the 3D view as the camera bar does; its height follows its lines (TickNotice).
	if(Notice){Notice->SetSizeDelta(FVector2D(-(LeftWidth+RightWidth+32.f),Notice->GetSizeDelta().Y));Notice->SetHorizontalAnchoredPosition((LeftWidth-RightWidth)*.5f);ShownNotice.Reset();}
	// The progress bar spans the 3D view like the notice, and sits where the notice sits when there is no bar.
	if(Busy){Busy->SetSizeDelta(FVector2D(-(LeftWidth+RightWidth+32.f),Busy->GetSizeDelta().Y));Busy->SetHorizontalAnchoredPosition((LeftWidth-RightWidth)*.5f);ShownBusy.Reset();}
}

// A floating left panel (FStyle::bFloatingLeft): the list's and the page's windows are as tall as what they hold, and
// no taller than the room down to the tab row -- past that the page scrolls inside its window. A Top-aligned slot is
// given min(desired, room) by the row, so pinning the slot's desired height to the content's is all it takes.
void UOKReaderScreen::FitFloatingWindows()
{
	if(!OKReaderUi::Active().Style.bFloatingLeft)return;
	auto Fit=[](UDreamWidget* Window,UDreamScrollBox* Scroll,float Around,float& Fitted)
	{
		if(!Window||!Scroll||!Window->GetParent())return;
		const UDreamWidget* Content=Scroll->GetContentNode();
		const UDreamLayoutContainer* Stack=Content?Content->GetLayoutContainer():nullptr;
		if(!Stack)return;
		// Around: the window's own padding round the scroll box (the page's LeftContent: 4 above, 4 below).
		const float Room=Window->GetParent()->GetHeight();
		const float Want=FMath::Min(Stack->GetLayoutPreferredSize().Y+Around,Room);
		if(Room<=0.f||FMath::IsNearlyEqual(Want,Fitted,0.5f))return;
		Fitted=Want;
		if(UDreamPanelSlot* Slot=Window->GetPanelSlot())
		{
			Slot->SetMinDesiredSize(FVector2D(Slot->MinDesiredSize.X,Want));
			Slot->SetMaxDesiredSize(FVector2D(Slot->MaxDesiredSize.X,Want));
		}
		Scroll->RefreshContentExtent();
	};
	Fit(SubMenuWindow,MakerSubMenu,0.f,FittedSubMenuHeight);
	Fit(PageWindow,LeftScroll,8.f,FittedPageHeight);
}

// The left panel's right edge is a handle: press near it and drag.
void UOKReaderScreen::TickResize()
{
	// The mouse as DreamGUI sees it (the same pointer its hit test uses): its Slate input source consumes presses over its
	// widgets (the handle is one), so the player controller's input never sees them.
	if(!GEngine||!GEngine->GameViewport||!GEngine->GameViewport->Viewport)return;
	// The editor shell's page has a fixed width and no handle: a press at x=604 is a press on the page.
	if(OKReaderUi::Active().Style.bEditorShell||!LeftResizeHandle){bResizing=false;return;}
	const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();if(Size.Y<=0)return;
	UDreamEventSystem* Events=UDreamEventSystem::GetDreamEventSystemInstance(this,0);
	const UDreamPointerEventData* Pointer=Events?Events->GetPointerEventData(DreamUIPointerIds::Mouse,false):nullptr;
	if(!Pointer){bResizing=false;bResizeMouseWasDown=false;return;}
	const float X=Pointer->PointerPosition.X;
	const float Scale=Size.Y/1080.f*UiScale;const bool Down=Pointer->bNowIsTriggerPressed;
	const bool bJustPressed=Down&&!bResizeMouseWasDown;bResizeMouseWasDown=Down;
	const float Edge=LeftWidth*Scale;
	if(bJustPressed)UE_LOG(LogTemp,Verbose,TEXT("ok.ReaderScreen: press at x=%.1f, panel edge %.1f"),X,Edge);
	// The handle is 8 design pixels inside the edge; a little either side of it still grabs.
	if(!bResizing&&bJustPressed&&X>=Edge-12.f*Scale&&X<=Edge+6.f*Scale){bResizing=true;ResizeStartX=X;ResizeStartWidth=LeftWidth;}
	if(bResizing){if(!Down)bResizing=false;else SetLeftWidth(ResizeStartWidth+(X-ResizeStartX)/Scale);}
}

void UOKReaderScreen::SyncAll()
{
	const double SyncStart=FPlatformTime::Seconds();double PanelsDone=0,PageDone=0,Slowest=0;FString SlowestName;
	// Panels whose UMG children came or went (a list the controller rebuilt) are mirrored again.
	Panels.RemoveAll([](const FOKDreamMirrorPanel& P){return !P.Source.IsValid()||!P.Target.IsValid()||!IsValid(P.Target.Get());});
	const int32 Count=Panels.Num();	// mirroring again appends the new panels after these
	for(int32 I=0;I<Count;++I)
	{
		UPanelWidget* S=Panels[I].Source.Get();UDreamWidget* T=Panels[I].Target.Get();
		if(!S||!T||!IsValid(T))continue;
		T->SetShown(IsUmgShown(S));
		bool bSame=S->GetChildrenCount()==Panels[I].Children&&Panels[I].Kids.Num()==Panels[I].Children;
		for(int32 K=0;bSame&&K<Panels[I].Kids.Num();++K)bSame=Panels[I].Kids[K].Get()==S->GetChildAt(K);
		if(!bSame)
		{
			// Logged only: a rebuild drops whatever was typed into a field under it (the motion search). Not seen in the
			// 2026-11-18 measurement; this line says when it happens, before anything is built for it.
			UE_LOG(LogTemp,Log,TEXT("ok.ReaderScreen: %s children %d -> %d, mirrored again"),*S->GetName(),Panels[I].Children,S->GetChildrenCount());
			Panels[I].Children=S->GetChildrenCount();Panels[I].Kids.Reset();for(int32 K=0;K<S->GetChildrenCount();++K)Panels[I].Kids.Add(S->GetChildAt(K));const bool bHorizontal=Panels[I].bHorizontal;
			MirrorChildren(S,T,bHorizontal);
		}
	}
	PanelsDone=FPlatformTime::Seconds();
	// A page built from what showed then (the bone rows of one category) is built again when that changes.
	if(Categories.IsValidIndex(Category)&&Categories[Category].Groups.IsValidIndex(Sub))
	{
		const FGroup& Current=Categories[Category].Groups[Sub];
		if(Current.Signature&&Current.Signature()!=ShownSignature)ShowCategory(Category,Sub);
	}
	ApplyWantedScopes();
	Controls.RemoveAll([](const TObjectPtr<UOKDreamControl>& C){return !IsValid(C);});
	PageDone=FPlatformTime::Seconds();
	for(int32 I=0;I<Controls.Num();++I)
	{
		const double Before=FPlatformTime::Seconds();
		Controls[I]->Sync();
		if(const double Took=FPlatformTime::Seconds()-Before;Took>Slowest){Slowest=Took;SlowestName=Controls.IsValidIndex(I)&&Controls[I]?Controls[I]->GetShownText().Left(40)+TEXT("|")+Controls[I]->PathName:FString();}
	}
	// The hitches this screen makes itself: a line when it held a frame for longer than half of one at 60.
	if(const double Took=(FPlatformTime::Seconds()-SyncStart)*1000.;Took>8.)UE_LOG(LogTemp,Verbose,
		TEXT("ok.ReaderScreen: sync %.1f ms (panels %.1f, page %.1f, %d controls %.1f, slowest %.1f %s)"),Took,(PanelsDone-SyncStart)*1000.,
		(PageDone-PanelsDone)*1000.,Controls.Num(),(FPlatformTime::Seconds()-PageDone)*1000.,Slowest*1000.,*SlowestName);
	for(UOKDreamControl* D:Drawers)if(IsValid(D))D->Sync();
	if(UOKCharacterController* G=Controller.Get())
	{
		// The card wall until a card is open, the editor once one is; a new card folder lists again.
		if(OKReaderUi::Active().Style.bMakerLayout&&G->bModelLayout&&MakerCategorySex!=G->Selected.Sex)
		{
			bShownModelLayout=true;
			BuildCategories();
			ShowTab(0);
		}
		if(G->bModelLayout!=bShownModelLayout){bShownModelLayout=G->bModelLayout;ShowTab(bShownModelLayout?0:1);}
		else if(IsValid(CardGrid)&&!bClothesGrid&&G->Entries.Num()!=ShownEntries)FillCardGrid();
		// A new outfit card (exported, converted) shows in the list at once.
		else if(IsValid(CardGrid)&&bClothesGrid&&G->OkClothesVersion!=ShownClothesVersion)FillCardGrid();
		// A child pictured as she looks: the wall shows her picture.
		else if(IsValid(CardGrid)&&!bClothesGrid&&G->CardPicturesVersion!=ShownPicturesVersion)FillCardGrid();
		if(UOKDreamControl* L=BreedLabel.Get())
		{
			auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("mother"),G->BreedParentName(G->BreedMother));
			Args->SetStringField(TEXT("father"),G->BreedParentName(G->BreedFather));Args->SetStringField(TEXT("status"),G->BreedStatus);
			const FString Say=OKReaderMsg(TEXT("reader.breed.parents"),Args);
			if(Say!=L->FixedText){L->FixedText=Say;L->SetText(Say);}
		}
		if(UOKDreamControl* L=HairDeckLabel.Get())
		{
			const FString Say=G->HairDeckStatus;
			if(Say!=L->FixedText){L->FixedText=Say;L->SetText(Say);}
		}
		MarkCurrentCard();
	}
	TickBusy();
	// The rules every word comes from did not open: say so in red for the whole run, rather than let a screen of text
	// ids pass for the interface (OKReaderRulesProblem). Asked each frame until it has an answer; one check after that.
	if(!bRulesProblemSaid){const FString Problem=OKReaderRulesProblem();if(!Problem.IsEmpty()){ShowNotice(7302,1.0e6f,FColor::Red,Problem);bRulesProblemSaid=true;}}
	TickNotice();
	FitFloatingWindows();
	TickColourWindow();
	if(UOKCharacterController* G=Controller.Get())if(auto* T=TextOf(CardName))
	{
		FString Name;
		// The character as it is now (G->Selected), not the wall entry's: a character loaded into this one from another
		// card (系統 › 人物檔案 › 載入人物 with 人物資料) has that card's name, while the entry keeps the file's (2026-12-21).
		if(G->Entries.IsValidIndex(G->SelectedIndex))
		{
			const auto& E=G->Entries[G->SelectedIndex];
			Name=(G->Selected.LastName+TEXT(" ")+G->Selected.FirstName).TrimStartAndEnd();
			if(Name.IsEmpty())Name=(E.LastName+TEXT(" ")+E.FirstName).TrimStartAndEnd();
			if(Name.IsEmpty())Name=E.FileName;
		}
		if(T->GetText().ToString()!=Name)T->SetText(FText::FromString(Name));
		if(NamePlate)NamePlate->SetShown(!Name.IsEmpty());
		if(CameraBar)CameraBar->SetShown(G->bModelLayout);
	}
}

void UOKReaderScreen::Tick(float DeltaSeconds)
{
	if(!bBuilt&&Controller.IsValid())
	{
		bBuilt=true;
		BuildCategories();BuildDrawers();BuildCameraBar();BuildPluginTools();Layout();
		bShownModelLayout=Controller->bModelLayout;ShowTab(bShownModelLayout?0:1);
	}
	if(!bBuilt)return;
	// The camera bar's end is a distance from the canvas's left edge, and the canvas is as wide as the window's aspect
	// makes it: lay out again when the window changes shape.
	if(OKReaderUi::Active().Style.CameraBarEnd>0.f&&GEngine&&GEngine->GameViewport&&GEngine->GameViewport->Viewport)
	{
		const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();
		if(Size!=LaidOutViewport){LaidOutViewport=Size;Layout();}
	}
	TickMakerVoice(OKReaderUi::Active().Style.bMakerLayout&&GetShown());
	if(!OKReaderUi::Active().Style.bMakerLayout&&Controller.IsValid()&&GetShown())
		if(AKKPreviewActor* Actor=Controller->PreviewActor.Get())Actor->SetMakerFaceForeground(true,true);
	if(OKReaderUi::Active().Style.bMakerLayout && Controller.IsValid() && GetShown())
	{
		TickMakerSceneControls();
		MakerPreviewRefreshDelay -= DeltaSeconds;
		if(MakerDisplayActor.Get() != Controller->PreviewActor.Get()
			|| MakerBackdropRoot != UKKGameRoot::Get()->Root
			|| (MakerPreviewRefreshDelay <= 0.f && (!bMakerShowAccessoryMain || !bMakerShowAccessorySub || !bMakerShowBackdrop)))
		{
			ApplyMakerPreviewDisplay();
		}
		// The background picture is placed after the world's tick (NativeOnInitialized), from the camera being drawn.
	}
	// The page animation gives way to the frame rate: three frames over 12 ms in a row and the next pages open at
	// once, until one opens on a machine that is keeping up again (MOTION.md: 掉帧是硬伤).
	SlowFrames=DeltaSeconds>.012f?SlowFrames+1:0;
	if(SlowFrames>=3)bMotionOff=true;
	TickPageIn();
	TickPanels(DeltaSeconds);
	ApplyGlass();
	// Logged only, once per entry: DreamGUI takes keys only while the game viewport has Slate's keyboard focus
	// (FDreamUISlateInputSource::IsKeyForThisWorld), so focus inside the hidden UMG layer would leave its fields deaf.
	// Measured 2026-11-18 with ui_focus (clicks, typing, motions, cards): never happened; nothing is done about it here.
	if(FSlateApplication::IsInitialized())if(UOKCharacterController* G=Controller.Get())
	{
		const bool bUmgFocus=G->HasAnyUserFocus()||G->HasFocusedDescendants();
		if(bUmgFocus&&!bUmgHadFocus)UE_LOG(LogTemp,Log,TEXT("ok.ReaderScreen: keyboard focus is in the hidden UMG layer (DreamGUI fields get no keys until the viewport has it)"));
		bUmgHadFocus=bUmgFocus;
	}
	// 顯示字級 changed (its row on 設定／介面›介面, or the setting saved from the old screen): the canvas follows.
	if(const float Want=UiScaleOf(Controller.Get());!FMath::IsNearlyEqual(Want,UiScale))
	{
		UiScale=Want;
		if(auto* Screens=UDreamScreenUISubsystem::Get(GetWorld()))if(UDreamCanvas* Canvas=Screens->GetScreenCanvas(GetOwningPlayer()))
			Canvas->SetReferenceResolution(FVector2D(1920,1080)/UiScale);
	}
	TickResize();
	OKReaderPageItems::Refresh(Controller.Get(),DeltaSeconds);
	SyncAll();
	TickEditorShell();
	TickThumbnails();
	// The camera watch (ok.ReaderScreen look): a changed orbit is put down to the mouse when the player controller noted
	// a drag or wheel this frame or the last, else to something else; with the mouse buttons Slate holds as pressed then.
	if(UOKCharacterController* G=Controller.Get())if(const AKKPreviewActor* A=G->PreviewActor.Get())
	{
		using namespace OKReaderCameraWatch;
		const bool bMoved=bHave&&(!FMath::IsNearlyEqual(Yaw,A->OrbitYaw,.01f)||!FMath::IsNearlyEqual(Pitch,A->OrbitPitch,.01f)
			||!FMath::IsNearlyEqual(Distance,A->OrbitDistance,.05f)||!Focus.Equals(A->OrbitFocus,.05f));
		if(bMoved)
		{
			LastWho=NotedFrame+1>=GFrameCounter&&!NotedWho.IsEmpty()?NotedWho:TEXT("not the mouse (a view button, the MCP, a load or a pose change)");
			LastAt=FPlatformTime::Seconds();LastButtons=PressedButtons();
		}
		bHave=true;Yaw=A->OrbitYaw;Pitch=A->OrbitPitch;Distance=A->OrbitDistance;Focus=A->OrbitFocus;
	}
	// The left scroll box takes its content's extent only when content is added (UDreamScrollBox::AddContent), and a page
	// is added empty and then filled, rebuilt when a UMG list changes, its rows shown and hidden: measured 2026-11-18, the
	// 屬性 page ran below the panel with no bar and the wheel did nothing. Re-take it whenever the page's height moved.
	if(LeftScroll&&PageWidgets.Num()&&++PageMeasureFrame>=6)
	{
		PageMeasureFrame=0;
		const UDreamWidget* Page=PageWidgets.Last();
		const UDreamLayoutContainer* Layout=Page?Page->GetLayoutContainer():nullptr;
		const float Height=Layout?Layout->GetLayoutPreferredSize().Y:-1.f;
		if(!FMath::IsNearlyEqual(Height,ShownPageHeight,0.5f)){ShownPageHeight=Height;LeftScroll->RefreshContentExtent();}
	}
	// The right column has the same catch, and shows it as soon as its blocks are taller than the panel: the drawers
	// fold and unfold under it, and a set may open them from the start (FStyle::bDrawersOpen), after which nothing
	// below the first screenful could be reached -- the bar was drawn from the extent taken while they were folded
	// and the wheel did nothing (2026-11-28, the Swiss set).
	if(RightScroll&&Drawers.Num()&&++RightMeasureFrame>=6)
	{
		RightMeasureFrame=0;
		const UDreamWidget* Content=RightScroll->GetContentNode();
		const UDreamLayoutContainer* Layout=Content?Content->GetLayoutContainer():nullptr;
		const float Height=Layout?Layout->GetLayoutPreferredSize().Y:-1.f;
		if(!FMath::IsNearlyEqual(Height,ShownRightHeight,0.5f)){ShownRightHeight=Height;RightScroll->RefreshContentExtent();}
	}
}

FString UOKReaderScreen::CurrentTab() const
{
	static const TCHAR* Names[]={TEXT("編輯"),TEXT("人物卡"),TEXT("衣服卡"),TEXT("設定")};return Names[FMath::Clamp(Tab,0,3)];
}
FString UOKReaderScreen::CurrentCategory() const{return Categories.IsValidIndex(Category)?Categories[Category].Name:FString();}
bool UOKReaderScreen::SelectCategory(const FString& Name)
{
	for(int32 I=0;I<Categories.Num();++I)if(Categories[I].Name==Name){if(Categories[I].Tab!=Tab)ShowTab(Categories[I].Tab);ShowCategory(I);return true;}
	return false;
}
bool UOKReaderScreen::SelectSub(const FString& Name)
{
	if(!Categories.IsValidIndex(Category))return false;
	const auto& Groups=Categories[Category].Groups;for(int32 I=0;I<Groups.Num();++I)if(Groups[I].Name==Name){ShowCategory(Category,I);return true;}
	return false;
}

TArray<FString> UOKReaderScreen::SubsOf(const FString& Name) const
{
	TArray<FString> Out;
	for(const auto& C:Categories)if(C.Name==Name)for(const auto& G:C.Groups)Out.Add(G.Name);
	return Out;
}
void UOKReaderScreen::PageControls(TArray<UOKDreamControl*>& Out,TArray<FString>& Paths) const
{
	TArray<UOKDreamControl*> All;TArray<FString> Of;
	OKReaderAllControls(this,All,Of,Controls,SubButtons,RailButtons,Drawers,CardButtons);
	for(int32 I=0;I<All.Num();++I)
	{
		if(SubButtons.Contains(All[I])||RailButtons.Contains(All[I])||CardButtons.Contains(All[I])||!All[I]->IsOnScreen()||!All[I]->IsOperable())continue;
		for(const UDreamWidget* P=All[I]->GetParent();P;P=P->GetParent())
			if(P==LeftScroll||P==PageWindow||P==ColourWindow||P==KindWindow){Out.Add(All[I]);Paths.Add(Of[I]);break;}
	}
}

// For the player controller: whether the pointer is over this screen's panels rather than the 3D view.
bool OKReaderScreenUnderCursor()
{
	UOKReaderScreen* S=GScreen.Get();if(!S||!GEngine||!GEngine->GameViewport||!GEngine->GameViewport->Viewport)return false;
	if(auto* Events=UDreamEventSystem::GetDreamEventSystemInstance(S,0))if(Events->IsPointerOverUIByPointerID(0))return true;
	APlayerController* PC=S->GetOwningPlayer();float X=0,Y=0;if(!PC||!PC->GetMousePosition(X,Y))return false;
	const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();if(Size.Y<=0)return false;
	const float Scale=Size.Y/1080.f*S->GetUiScale();
	const OKReaderUi::FStyle& Style=OKReaderUi::Active().Style;
	const float BarEdge=(Style.CameraBarHeight+24.f)*Scale;
	return X<=(S->GetLeftWidth()+10.f)*Scale||X>=Size.X-Style.RightWidth*Scale
		||(Style.bMakerLayout?Y>=Size.Y-BarEdge:Y<=BarEdge);
}

// For the game MCP (ui_exec) and tests: the screen's own navigation, which has no UMG control to set.
//   ok.ReaderScreen tab <0-3> | category <name> | sub <name> | width <px> | state
// Which interface the reader shows, for the game MCP (ui_exec) and tests. The screen that is up comes down and the
// other set's opens; the choice is saved for the next start (Docs/READER_UI_SETS.md).
//   ok.ReaderUI list | state | use <name>
static FAutoConsoleCommand GReaderUiCommand(TEXT("ok.ReaderUI"),
	TEXT("ok.ReaderUI list | state | use <name>: which interface the card reader shows"),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args,UWorld*,FOutputDevice& Out)
	{
		const FString Verb=Args.Num()>0?Args[0]:TEXT("state");
		if(Verb==TEXT("list"))
		{
			for(const OKReaderUi::FSet& Each:OKReaderUi::Sets())
				Out.Logf(TEXT("%s %s (%s) %s"),Each.Name==OKReaderUi::ActiveName()?TEXT("*"):TEXT("-"),*Each.Name,*Each.Label,*Each.About);
			return;
		}
		if(Verb==TEXT("use"))
		{
			if(Args.Num()<2){Out.Log(TEXT("failed use <name>: ok.ReaderUI list says which"));return;}
			FString Note;const bool bDone=UOKReaderScreen::SwitchTo(Args[1],Note);
			Out.Logf(TEXT("%s %s"),bDone?TEXT("ok"):TEXT("failed"),*Note);
			if(bDone)if(UOKReaderScreen* S=GScreen.Get())S->ShowNotice(0x5549,6.f,FColor::White,Note);
			return;
		}
		if(Verb!=TEXT("state")){Out.Log(TEXT("ok.ReaderUI list | state | use <name>"));return;}
		const OKReaderUi::FSet& Now=OKReaderUi::Active();
		const FString Saved=OKReaderUi::SavedName();
		Out.Logf(TEXT("ok ui=%s label=%s screen=%s saved=%s pages=%s"),*Now.Name,*Now.Label,
			GScreen.IsValid()?TEXT("up"):TEXT("none"),Saved.IsEmpty()?TEXT("-"):*Saved,
			Now.PagesFile.IsEmpty()?TEXT("ReaderEditor/pages.json"):*Now.PagesFile);
	}));

// A package cannot be driven to the language dropdown by name: the buttons on the way there are themselves
// translated. This is the same switch the dropdown makes (Tools/tests/package_reader_smoke.lua uses it).
static FAutoConsoleCommand GReaderLangCommand(TEXT("ok.ReaderLang"),
	TEXT("ok.ReaderLang list | state | use <zh-TW|zh-CN|en> | words <chinese|original>: which language the card reader's words are in; words is the KK / KKS interface's Chinese or original (Japanese) words"),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args,UWorld*,FOutputDevice& Out)
	{
		const FString Verb=Args.Num()>0?Args[0]:TEXT("state");
		// chosen: the language picked; words: the KK / KKS 中文／原文; showing: the table the words come from now ("ja"
		// while a maker set shows 原文).
		const auto State=[&Out]()
		{
			Out.Logf(TEXT("ok lang=%s words=%s showing=%s"),*OKReaderChosenLanguage(),OKReaderOriginalWords()?TEXT("original"):TEXT("chinese"),*OKReaderLanguage());
		};
		if(Verb==TEXT("list"))
		{
			for(const TPair<FString,FString>& Each:OKReaderLanguages())
				Out.Logf(TEXT("%s %s (%s)"),Each.Key==OKReaderChosenLanguage()?TEXT("*"):TEXT("-"),*Each.Key,*Each.Value);
			return;
		}
		if(Verb==TEXT("use")||Verb==TEXT("words"))
		{
			if(Args.Num()<2){Out.Log(TEXT("failed use <lang> | words <chinese|original>: ok.ReaderLang list says which languages"));return;}
			// The DreamGUI screen is only one of the UI sets: -LegacyReader has no screen, and the gallery widget
			// is the controller itself, so look for it before giving up (Docs/READER_UI_SETS.md).
			UOKCharacterController* G=UOKReaderScreen::Shown()?UOKReaderScreen::Shown()->GetController():nullptr;
			if(!G)for(TObjectIterator<UOKCharacterController> It;It&&!G;++It)if(IsValid(*It)&&It->GetWorld())G=*It;
			if(!G){Out.Log(TEXT("failed the reader is not up"));return;}
			if(Verb==TEXT("words"))
			{
				if(Args[1]!=TEXT("chinese")&&Args[1]!=TEXT("original")){Out.Logf(TEXT("failed words is chinese or original, not %s"),*Args[1]);return;}
				OKReaderPageItems::ApplyOriginalWords(G,Args[1]==TEXT("original"));
			}
			else if(!OKReaderPageItems::ApplyLanguage(G,Args[1])){Out.Logf(TEXT("failed no such language %s"),*Args[1]);return;}
			State();
			return;
		}
		if(Verb!=TEXT("state")){Out.Log(TEXT("ok.ReaderLang list | state | use <lang> | words <chinese|original>"));return;}
		State();
	}));

static FAutoConsoleCommand GReaderScreenCommand(TEXT("ok.ReaderScreen"),
	TEXT("ok.ReaderScreen tab <0-3> | category <name> | sub <name> | width <px> | press <path|text> [#N] | set <path|text> [#N] = <value> | controls [filter] | card <N> | scroll <0-1> | look | gameroot [folder|default] | library [folder|default] | cardfolder [folder|default] | state: the card reader's DreamGUI screen"),
	FConsoleCommandWithWorldArgsAndOutputDeviceDelegate::CreateLambda([](const TArray<FString>& Args,UWorld*,FOutputDevice& Out)
	{
		UOKReaderScreen* S=GScreen.Get();
		if(!S){Out.Log(TEXT("no reader screen"));return;}
		const FString Verb=Args.Num()>0?Args[0]:TEXT("state");
		const FString Value=Args.Num()>1?FString::Join(TArrayView<const FString>(Args).RightChop(1),TEXT(" ")):FString();
		bool Done=true;
		if(Verb==TEXT("tab")){Done=Value.IsNumeric();if(Done)S->ShowTabPublic(FCString::Atoi(*Value));}
		else if(Verb==TEXT("category"))Done=S->SelectCategory(Value);
		else if(Verb==TEXT("sub"))Done=S->SelectSub(Value);
		// "press <text> [#N]": the shown control with that text (the N-th of several, from 0) is clicked as the pointer would.
		else if(Verb==TEXT("press"))
		{
			FString Text=Value;int32 Index=-1;int32 Hash=INDEX_NONE;
			if(!Text.Contains(TEXT("›"))&&Text.FindLastChar(TEXT('#'),Hash)&&Text.Mid(Hash+1).IsNumeric()){Index=FCString::Atoi(*Text.Mid(Hash+1));Text=Text.Left(Hash).TrimEnd();}
			FString Note;
			Done=!Text.IsEmpty()&&S->PressControl(Text,Index,&Note);
			if(!Note.IsEmpty())Out.Log(Note);
		}
		// "set <path|text> [#N] = <value>": a slider, toggle, drop-down or input set as a person would (the same matching as press).
		else if(Verb==TEXT("set")&&Value.StartsWith(TEXT("key=")))
		{
			int32 Eq=INDEX_NONE;const FString Rest=Value.Mid(4);
			Done=Rest.FindChar(TEXT('='),Eq);
			FString Note;
			if(Done)Done=S->SetByKey(Rest.Left(Eq).TrimStartAndEnd(),Rest.Mid(Eq+1).TrimStartAndEnd(),&Note);
			if(!Note.IsEmpty())Out.Log(Note);
		}
		else if(Verb==TEXT("set"))
		{
			int32 Eq=INDEX_NONE;
			Done=Value.FindChar(TEXT('='),Eq);
			if(Done)
			{
				FString Text=Value.Left(Eq).TrimStartAndEnd();const FString To=Value.Mid(Eq+1).TrimStartAndEnd();int32 Index=-1;int32 Hash=INDEX_NONE;
				if(!Text.Contains(TEXT("›"))&&Text.FindLastChar(TEXT('#'),Hash)&&Text.Mid(Hash+1).IsNumeric()){Index=FCString::Atoi(*Text.Mid(Hash+1));Text=Text.Left(Hash).TrimEnd();}
				FString Note;
				Done=!Text.IsEmpty()&&S->PressControl(Text,Index,&Note,&To);
				if(!Note.IsEmpty())Out.Log(Note);
			}
		}
		// "controls [filter]": every shown control's path (what press takes), flagging paths two controls share.
		else if(Verb==TEXT("controls"))S->ListControls(Out,Value);
		else if(Verb==TEXT("where"))S->WhereControls(Out,Value);
		else if(Verb==TEXT("places"))S->ListPlaces(Out,Value);
		// "resources": counts and sizes that must not grow without bound over a long session (thumbnail pools and caches,
		// mirrored controls, live textures by kind, the RHI's texture memory).
		else if(Verb==TEXT("resources"))S->ListResources(Out);
		// "audit": which of the old screen's controls the new one shows (and on which page), and the short names a page
		// shows twice (press by short name is ambiguous there; the paths stay unique).
		else if(Verb==TEXT("audit"))S->AuditControls(Out);
		// "pages [builtin|file]": where the pages come from (Config/ReaderEditor/pages.json or the hand-written ones) and what
		// was wrong with the file; with a word, built again from there. "reloadpages": the file read anew.
		else if(Verb==TEXT("pages"))S->ReloadPages(Value,Out);
		else if(Verb==TEXT("reloadpages"))S->ReloadPages(TEXT("file"),Out);
		// "pageitems": the pages' own controls (bool／choice／color／text／button items), their keys and whether shown.
		else if(Verb==TEXT("pageitems"))OKReaderPageItems::List(Out);
		// "card <N>": the card list's N-th tile (from 0) clicked as the pointer would; prints its file.
		else if(Verb==TEXT("card"))
		{
			const int32 I=Value.IsNumeric()?FCString::Atoi(*Value):-1;
			// A tile of the outfit-card list wears it; a card tile under a search opens the card it shows (not the N-th card).
			const int32 Entry=S->CardEntry(I);
			Done=S->PressCard(I);
			if(Done&&Entry==INDEX_NONE)Out.Logf(TEXT("outfit card %d: %s"),I,*S->CardFile(I));
			// The tile's press does nothing while a card loads, and keeps the old selection when the file is not a character
			// card: say so rather than "card=N" (a script then loaded the previous card, 2026-11-19).
			if(Done&&Entry!=INDEX_NONE)if(UOKCharacterController* G=S->GetController();G&&G->SelectedIndex!=Entry)
			{
				const FString* Why=G->UnopenableCards.Find(S->CardFile(I));
				Out.Logf(TEXT("not selected: card %d (%s) did not open, the selection stays on card %d: %s"),I,*S->CardFile(I),G->SelectedIndex,
					Why?**Why:(G->bLoadInFlight||G->bAppearanceBusy?TEXT("busy, a card is loading"):TEXT("unknown")));
				Done=false;
			}
			if(Done)Out.Logf(TEXT("card=%d file=%s"),I,*S->CardFile(I));
		}
		// "scroll <0..1>": the left page to that point of its length (screenshots of a long page).
		// "panels" / "panels 0|1": what Space does to the two panels, for a script that wants the model alone.
		else if(Verb==TEXT("panels"))
		{
			if(!Value.IsEmpty()){Done=Value.IsNumeric();if(Done)S->ShowPanels(FCString::Atoi(*Value)!=0);}
			Out.Logf(TEXT("panels %s space_hides=%d"),S->PanelsShown()?TEXT("shown"):TEXT("hidden"),
				OKReaderUi::Active().Style.bSpaceHides?1:0);
			if(Value.IsEmpty())return;
		}
		else if(Verb==TEXT("pagefit"))Out.Log(S->PageFit());
		// "colourwindow": where the colour window's square and hue bar are, as "places" says of controls; neither is one.
		else if(Verb==TEXT("colourwindow"))S->ListColourWindow(Out);
		else if(Verb==TEXT("pictures"))Out.Log(S->DescribePictures());
		else if(Verb==TEXT("makerpreview"))Out.Log(S->DescribeMakerPreview());
		// "flick <frames> <page every>": frame times with the picker left alone, scrolled up and down as fast as a hand does,
		// and paged as well (the pictures of each page read and shown meanwhile). One line in the log when done.
		else if(Verb==TEXT("flick"))
		{
			TArray<FString> Given;Value.ParseIntoArrayWS(Given);
			struct FFlick{int32 Frames=120,Every=30,At=0;double Last=0;TArray<double> Ms[3];};
			const auto F=MakeShared<FFlick>();
			if(Given.Num()>0)F->Frames=FMath::Clamp(FCString::Atoi(*Given[0]),10,2000);
			if(Given.Num()>1)F->Every=FMath::Max(1,FCString::Atoi(*Given[1]));
			FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([F,Weak=TWeakObjectPtr<UOKReaderScreen>(S)](float)
			{
				UOKReaderScreen* Screen=Weak.Get();UOKCharacterController* G=Screen?Screen->GetController():nullptr;
				if(!G)return false;
				const double Now=FPlatformTime::Seconds();
				const int32 Part=(F->At-1)/F->Frames;
				if(F->Last>0&&F->At>0&&Part<3)F->Ms[Part].Add((Now-F->Last)*1000.);
				F->Last=Now;
				const int32 Do=F->At++/F->Frames;
				if(Do>0&&Do<3)Screen->ScrollLeftPage(.5f+.5f*FMath::Sin(F->At*.35f));
				if(Do==2&&F->At%F->Every==0)G->OnAppearanceNext();
				if(Do<3)return true;
				FString Line=TEXT("OK picker flick:");
				static const TCHAR* Names[]={TEXT("still"),TEXT("scrolling"),TEXT("paging")};
				for(int32 I=0;I<3;++I)
				{
					TArray<double>& V=F->Ms[I];V.Sort();
					const auto P=[&V](double Q){return V.IsEmpty()?0.:V[FMath::Min(V.Num()-1,int32(V.Num()*Q))];};
					int32 Slow=0;for(double Ms:V)Slow+=Ms>33.4;
					Line+=FString::Printf(TEXT(" %s p50=%.1f p95=%.1f max=%.1f over33=%d/%d;"),Names[I],P(.5),P(.95),P(1.),Slow,V.Num());
				}
				UE_LOG(LogTemp,Display,TEXT("%s"),*Line);
				return false;
			}));
		}
		else if(Verb==TEXT("scroll")){Done=Value.IsNumeric();if(Done)S->ScrollLeftPage(FCString::Atof(*Value));}
		else if(Verb==TEXT("width")){Done=Value.IsNumeric();if(Done)S->SetLeftWidth(FCString::Atof(*Value));}
		// 設定 › 遊戲目錄: "gameroot <folder>" / "library <folder>" save as the page does ("default" forgets the user's choice);
		// either with no folder reports what is set and found.
		// "look": what follows the cursor and who moved the camera last, so "the view moves without a button held" is told
		// apart in one line: eyes on the cursor (eye_mode 1), the head following the camera, or the camera itself.
		else if(Verb==TEXT("look"))
		{
			using namespace OKReaderCameraWatch;
			UOKCharacterController* G=S->GetController();const AKKPreviewActor* A=G?G->PreviewActor.Get():nullptr;
			if(!A){Out.Log(TEXT("look: no character"));return;}
			static const TCHAR* EyeModes[]={TEXT("front"),TEXT("cursor"),TEXT("camera")};
			Out.Logf(TEXT("look eye_mode=%d(%s) eye_tracking=%d eye_follows_camera=%d gaze=%.3f,%.3f,%.3f head_follows_camera=%d buttons=%s"),
				G->EyeMode,EyeModes[FMath::Clamp(G->EyeMode,0,2)],A->bEyeLookTracking?1:0,A->bEyeLookFollowCamera?1:0,
				A->EyeGaze[0],A->EyeGaze[1],A->EyeGaze[2],A->bHeadLookFollowCamera?1:0,*PressedButtons());
			Out.Logf(TEXT("camera yaw=%.2f pitch=%.2f distance=%.1f focus=%s last_change=%s %s"),A->OrbitYaw,A->OrbitPitch,A->OrbitDistance,*A->OrbitFocus.ToCompactString(),
				LastWho.IsEmpty()?TEXT("none"):*LastWho,LastWho.IsEmpty()?TEXT(""):*FString::Printf(TEXT("%.1f s ago, buttons then=%s"),FPlatformTime::Seconds()-LastAt,*LastButtons));
			return;
		}
		else if(Verb==TEXT("gameroot")||Verb==TEXT("library"))
		{
			const bool bLibrary=Verb==TEXT("library");
			if(!Value.IsEmpty())S->ApplyFolderSetting(bLibrary,Value==TEXT("default")?FString():Value,Value==TEXT("default"));
			UKKGameRoot* Game=UKKGameRoot::Get();
			Out.Logf(TEXT("%s=%s user=%s"),*Verb,bLibrary?*Game->LocalLibrary:*Game->Root,(bLibrary?UKKGameRoot::HasUserLocalLibrary():UKKGameRoot::HasUserRoot())?TEXT("yes"):TEXT("no"));
			if(!bLibrary){const FString Mods=Game->Root/TEXT("mods");TArray<FString> Found;if(!Game->Root.IsEmpty()&&FPaths::DirectoryExists(Mods))IFileManager::Get().FindFilesRecursive(Found,*Mods,TEXT("*.zipmod"),true,false);Out.Logf(TEXT("mods=%s zipmods=%d"),FPaths::DirectoryExists(Mods)?TEXT("yes"):TEXT("no"),Found.Num());}
		}
		// 人物卡總欄 › 選擇人物卡目錄 without the folder dialog: "cardfolder <folder>" lists that folder's cards from now
		// on and saves the choice ("default" goes back to the game's own card folders); with no folder it reports.
		else if(Verb==TEXT("cardfolder"))
		{
			UOKCharacterController* G=S->GetController();
			if(!G){Out.Log(TEXT("cardfolder: no controller"));return;}
			if(Value==TEXT("default")){G->OnUseGameCards();S->FillCardGrid();}
			else if(!Value.IsEmpty())
			{
				FString Error;
				Done=G->UseCardDirectory(Value,Error);
				if(!Done)Out.Logf(TEXT("cardfolder: %s"),*Error);
				else S->FillCardGrid();
			}
			Out.Logf(TEXT("cardfolder=%s listed=%s cards=%d"),G->CurrentCardDirectory.IsEmpty()?TEXT("(game)"):*G->CurrentCardDirectory,
				*G->ListedCardFolder(),G->Entries.Num());
		}
		else if(Verb==TEXT("under"))
		{
			// What the pointer is on, from the widget up, and where the pointer is taken to be.
			const UDreamEventSystem* Events=UDreamEventSystem::GetDreamEventSystemInstance(S,0);
			const UDreamPointerEventData* P=Events?Events->GetPointerEventData(DreamUIPointerIds::Mouse,false):nullptr;
			if(!P)Out.Log(TEXT("no pointer"));
			else
			{
				Out.Logf(TEXT("pointer %.0f %.0f"),P->PointerPosition.X,P->PointerPosition.Y);
				for(const UDreamWidget* W=P->EnterWidget;W;W=W->GetParent())Out.Logf(TEXT("UNDER %s %s"),*W->GetDisplayName(),*W->GetPathName().Right(90));
			}
		}
		else if(Verb==TEXT("dump"))
		{
			// The DreamGUI tree as laid out: name, class, visual, position, size, shown, layout container.
			TFunction<void(UDreamWidget*,int32)> Walk=[&](UDreamWidget* W,int32 Depth)
			{
				if(!W||Depth>14)return;
				FString Layout;for(UDreamUIBehaviour* C:W->GetAllComponents())if(C&&C->GetClass()->GetName().Contains(TEXT("Layout")))Layout=C->GetClass()->GetName();
				const FVector2D P=W->GetAnchoredPosition(),Z=W->GetSizeDelta();
				Out.Logf(TEXT("%s%s [%s%s%s] pos=(%.0f,%.0f) size=(%.0f,%.0f)%s"),*FString::ChrN(Depth*2,TEXT(' ')),*W->GetDisplayName(),*W->GetClass()->GetName(),W->GetVisual()?TEXT(" "):TEXT(""),W->GetVisual()?*W->GetVisual()->GetClass()->GetName():TEXT(""),P.X,P.Y,Z.X,Z.Y,W->GetShown()?*(Layout.IsEmpty()?FString():TEXT(" ")+Layout):TEXT(" HIDDEN"));
				if(!W->GetShown())return;
				if(auto* U=Cast<UDreamUserWidget>(W))if(U->GetWidgetTree()&&U->GetWidgetTree()->GetRootWidget()&&!U->GetChildren().Contains(U->GetWidgetTree()->GetRootWidget()))Walk(U->GetWidgetTree()->GetRootWidget(),Depth+1);
				for(UDreamWidget* C:W->GetChildren())Walk(C,Depth+1);
			};
			Walk(S,0);
		}
		Out.Logf(TEXT("%s tab=%s category=%s left_width=%.0f thumbs=%s busy=%s looks=%s notice=%s"),Done?TEXT("ok"):TEXT("failed"),*S->CurrentTab(),*S->CurrentCategory(),S->GetLeftWidth(),*S->ThumbState(),*S->BusyState(),S->GetController()?*S->GetController()->LooksState():TEXT("0"),*S->NoticeState().Replace(TEXT("\n"),TEXT(" | ")));
	}));
