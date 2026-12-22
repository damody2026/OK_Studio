#include "OKReaderScreen.h"
#include "ProceduralMeshComponent.h"

#include "Blueprint/WidgetTree.h"
#include "Camera/CameraActor.h"
#include "Components/CheckBox.h"
#include "Components/AudioComponent.h"
#include "Components/ComboBoxString.h"
#include "Components/HorizontalBox.h"
#include "Components/PanelWidget.h"
#include "Components/SizeBox.h"
#include "Components/Slider.h"
#include "Components/StaticMeshComponent.h"
#include "Controls/DreamDropdown.h"
#include "Controls/DreamScrollBox.h"
#include "Controls/DreamSlider.h"
#include "Controls/DreamTextInput.h"
#include "Core/Components/DreamRectBlock.h"
#include "Core/Components/DreamText.h"
#include "Dom/JsonObject.h"
#include "Dom/JsonValue.h"
#include "Camera/PlayerCameraManager.h"
#include "EngineUtils.h"
#include "GameFramework/PlayerController.h"
#include "HAL/FileManager.h"
#include "KKGameRoot.h"
#include "KKExactSkinning.h"
#include "KKPreviewActor.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "OKCardPreviewCapture.h"
#include "OKCharacterController.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"

namespace
{
constexpr int32 Brow = 0, Eye = 1, Mouth = 2, EyesLook = 3, NeckLook = 4, Pose = 5;
const TCHAR* SceneTables[] = {TEXT("brow"),TEXT("eye"),TEXT("mouth"),TEXT("eyes_look"),TEXT("neck_look"),TEXT("pose")};

UComboBoxString* ExpressionCombo(UOKCharacterController* Gallery, int32 Slot)
{
	if (!Gallery || Slot > Mouth) return nullptr;
	if (Slot == Mouth) return Gallery->MouthPatternCombo.Get();
	const int32 Index = Slot == Brow ? 1 : 0;
	return Gallery->FaceCombos.IsValidIndex(Index) ? Gallery->FaceCombos[Index].Get() : nullptr;
}

}

void UOKReaderScreen::BuildMakerPreviewPanel()
{
	UOKCharacterController* Gallery = Controller.Get();
	if (!Gallery || !Gallery->WidgetTree || !RightScroll) return;

	const bool bCompact = OKReaderUi::Active().Style.RightControlHeight > 0.f;
	auto Section = [this, bCompact](const TCHAR* Label)
	{
		if (UOKDreamControl* Header = OwnLabel(Label, MakeControl(TEXT("Section"), RightScroll)))
		{
			Header->FixedText = OKReaderT(Label);
			Header->SetText(Header->FixedText);
		}
		// The original's draw panel puts its lines against each other (VerticalLayoutGroup spacing 0).
		return MakePanel(RightScroll, false, bCompact ? 0.f : 3.f);
	};
	auto PreviewToggle = [this](UDreamWidget* Panel, const TCHAR* Label, const TCHAR* Path, bool& State)
	{
		if (UOKDreamControl* Toggle = OwnLabel(Label, MakeOwnToggle(Panel, OKReaderT(Label), State,
			[this, &State](bool bEnabled)
			{
				State = bEnabled;
				ApplyMakerPreviewDisplay();
			})))
		{
			Toggle->PathName = Path;
		}
	};
	auto SliderRow = [this](USlider* Slider, UDreamWidget* Panel)
	{
		if (!Slider) return;
		UPanelWidget* Source = Slider->GetParent();
		if (Source && Source->IsA<USizeBox>()) Source = Source->GetParent();
		// The original's draw panel: the slider's name on a line, the slider under it (FStyle::bStackRowCaptions).
		if (OKReaderUi::Active().Style.bStackRowCaptions && Source && Source->IsA<UHorizontalBox>()
			&& Source->GetChildrenCount() >= 2 && IsRowCaption(Source->GetChildAt(0)))
		{
			Mirror(Source->GetChildAt(0), Panel, false);
			UDreamWidget* Row = MakePanel(Panel, true, 3.f);
			for (int32 Index = 1; Row && Index < Source->GetChildrenCount(); ++Index)
				Mirror(Source->GetChildAt(Index), Row, true);
			return;
		}
		Mirror(Slider->GetParent(), Panel, false);
	};

	Mirror(Gallery->WidgetTree->FindWidget(TEXT("ClothesBulk")),
		Section(TEXT("reader.page.maker_preview_clothes")), false);

	UDreamWidget* Accessories = Section(TEXT("reader.page.maker_preview_accessories"));
	PreviewToggle(Accessories, TEXT("ui.editor_clothes.accessory_group_main"),
		TEXT("maker.preview.accessories.main"), bMakerShowAccessoryMain);
	PreviewToggle(Accessories, TEXT("ui.editor_clothes.accessory_group_sub"),
		TEXT("maker.preview.accessories.sub"), bMakerShowAccessorySub);

	UDreamWidget* Expression = Section(TEXT("reader.page.maker_preview_expression"));
	BuildMakerSceneChoice(Expression, Brow, TEXT("reader.page.maker_preview_brow"), TEXT("maker.preview.brow"));
	BuildMakerSceneChoice(Expression, Eye, TEXT("reader.page.maker_preview_eye"), TEXT("maker.preview.eye"));
	if (Gallery->FaceOpenSliders.IsValidIndex(0)) SliderRow(Gallery->FaceOpenSliders[0], Expression);
	Mirror(Gallery->AutomaticBlinkCheck, Expression, false);
	BuildMakerSceneChoice(Expression, Mouth, TEXT("reader.page.maker_preview_mouth"), TEXT("maker.preview.mouth"));
	SliderRow(Gallery->MouthOpenSlider, Expression);
	if (Gallery->FaceOpenSliders.IsValidIndex(1)) SliderRow(Gallery->FaceOpenSliders[1], Expression);

	UDreamWidget* Gaze = Section(TEXT("reader.page.maker_preview_gaze"));
	BuildMakerSceneChoice(Gaze, EyesLook, TEXT("reader.page.maker_preview_eyes_look"), TEXT("maker.preview.eyes_look"));
	BuildMakerLookRate(Gaze, EyesLook, TEXT("maker.preview.eyes_look.rate"));
	BuildMakerSceneChoice(Gaze, NeckLook, TEXT("reader.page.maker_preview_neck_look"), TEXT("maker.preview.neck_look"));
	BuildMakerLookRate(Gaze, NeckLook, TEXT("maker.preview.neck_look.rate"));
	Mirror(Gallery->WidgetTree->FindWidget(TEXT("EyeMode")), Gaze, false);
	for (USlider* Slider : Gallery->GazeSliders) SliderRow(Slider, Gaze);

	UDreamWidget* Poses = Section(TEXT("reader.page.maker_preview_pose"));
	BuildMakerSceneChoice(Poses, Pose, nullptr, TEXT("maker.preview.pose"));
	Mirror(Gallery->WidgetTree->FindWidget(TEXT("PoseNav")), Poses, false);
	Mirror(Gallery->GameClipCombo, Poses, false);

	UDreamWidget* Lighting = Section(TEXT("reader.page.maker_preview_lighting"));
	SliderRow(Gallery->LightingYawSlider, Lighting);
	SliderRow(Gallery->LightingPitchSlider, Lighting);
	if (Gallery->LightingYawSlider && Gallery->LightingPitchSlider)
	{
		const TWeakObjectPtr<UOKCharacterController> WeakGallery(Gallery);
		constexpr const TCHAR* ResetLabel = TEXT("reader.ctl.reset");
		if (UOKDreamControl* Reset = OwnLabel(ResetLabel, MakeOwnButton(Lighting, OKReaderT(ResetLabel), [WeakGallery]()
		{
			if (UOKCharacterController* Active = WeakGallery.Get())
			{
				Active->LightingYawSlider->SetValue(0.f);
				Active->LightingPitchSlider->SetValue(0.f);
				Active->OnLightingSlider(0.f);
			}
		})))
		{
			Reset->PathName = TEXT("maker.preview.lighting.reset");
		}
	}

	UDreamWidget* Background = Section(TEXT("reader.page.maker_preview_background"));
	BuildMakerBackground(Background);
	PreviewToggle(Background, TEXT("reader.page.maker_show_backdrop"), TEXT("maker.preview.background"), bMakerShowBackdrop);
	for (int32 Index = 0; Index < 2; ++Index) BuildMakerFrame(Background, Index);
	if (bCompact) CompactMakerRight(RightScroll->GetContentNode());
}

// The right panel's lines at the original's heights (FStyle::RightCaptionHeight / RightControlHeight / RightToggleHeight):
// each control the panel holds, however deep in its rows, is given the height of its kind -- a name, a check box, or a
// control (drop-down, slider, button, field). The .dui heights (36) with 3 between made every item two loose lines.
void UOKReaderScreen::CompactMakerRight(UDreamWidget* Node)
{
	if (!Node) return;
	const OKReaderUi::FStyle& Style = OKReaderUi::Active().Style;
	if (UOKDreamControl* Control = Cast<UOKDreamControl>(Node))
	{
		float Height = Style.RightControlHeight;
		if (Control->Toggle) Height = Style.RightToggleHeight;
		else if (!Control->Header && !Control->Button && !Control->Slider && !Control->Choice && !Control->Input
			&& !Control->Spin && !Control->Radio && !Control->List)
		{
			Height = Style.RightCaptionHeight;
			// One line, smaller if it must: in KK's 192-wide panel 「主光水平角（0 鏡頭方向、正值往右）」 wrapped to two in this
			// 20-high row and ran over the 「燈光」 heading above it (2026-12-22).
			if (UDreamText* Text = Control->Label ? Cast<UDreamText>(Control->Label->GetVisual()) : nullptr)
			{
				Text->SetAutoWrapText(false);
				Text->SetOverflowType(EDreamUITextOverflowType::Ellipsis);
				Text->SetBestFit(true);
				Text->SetBestFitMinSize(8.f);
				// The text's box is the whole row (its own alignment centres it): centred by the slot, the box was as high as
				// the size last drawn, and a caption once shrunk for a long 中文 stayed small when 原文 was a short one.
				if (UDreamPanelSlot* TextSlot = Control->Label->GetPanelSlot())
					TextSlot->SetVerticalAlignment(EDreamPanelVerticalAlignment::Fill);
			}
		}
		if (Height <= 0.f) return;
		// A field's hint on one line cut with "...": in the 24-high row 「搜尋（名稱或編號，空格隔開多個詞）」 wrapped to
		// two lines over the buttons above it and the drop-down under it.
		if (Control->Input)
			if (UDreamWidget* Hint = Control->Input->FindChildByDisplayName(TEXT("Placeholder"), true))
				if (UDreamText* HintText = Cast<UDreamText>(Hint->GetVisual()))
				{
					HintText->SetAutoWrapText(false);
					HintText->SetOverflowType(EDreamUITextOverflowType::Ellipsis);
				}
		Control->SetSizeDelta(FVector2D(Control->GetSizeDelta().X, Height));
		if (UDreamPanelSlot* Slot = Control->GetPanelSlot())
		{
			Slot->SetMinDesiredSize(FVector2D(0, Height));
			Slot->SetMaxDesiredSize(FVector2D(0, Height));
		}
		return;
	}
	for (UDreamWidget* Child : TArray<UDreamWidget*>(Node->GetChildren())) CompactMakerRight(Child);
}

void UOKReaderScreen::BuildMakerSceneChoice(UDreamWidget* Panel, int32 Slot, const TCHAR* Label, const TCHAR* Key)
{
	// The original maker's draw panel names a control on a line of its own and puts the control under it
	// (FStyle::bStackRowCaptions, KK / KKS): beside a name in KK's 192-wide panel the drop-down wrapped 「眉型 0」.
	const bool bStack = OKReaderUi::Active().Style.bStackRowCaptions;
	UDreamWidget* Row = bStack ? nullptr : MakePanel(Panel, true, 3.f);
	if (Label)
	{
		if (auto* Caption = OwnLabel(Label, MakeControl(TEXT("Label"), bStack ? Panel : Row)))
		{
			Caption->FixedText = OKReaderT(Label);
			Caption->SetText(Caption->FixedText);
		}
	}
	if (bStack) Row = MakePanel(Panel, true, 3.f);
	const FString Path(Key);
	auto Navigate = [this, Row, Slot, Path](int32 Step)
	{
		if (auto* Button = MakeOwnButton(Row, Step < 0 ? TEXT("‹") : TEXT("›"), [this, Slot, Step]()
		{
			const int32 Count = MakerSceneRows[Slot].Num();
			if (Count == 0)
			{
				if (auto* Combo = ExpressionCombo(Controller.Get(), Slot); Combo && Combo->GetOptionCount() > 0)
				{
					const int32 Options = Combo->GetOptionCount();
					Combo->SetSelectedIndex((FMath::Max(0, Combo->GetSelectedIndex()) + Step + Options) % Options);
				}
				return;
			}
			int32 Index = MakerSceneSelection[Slot];
			for (int32 Visited = 0; Visited < Count; ++Visited)
			{
				Index = (Index + Step + Count) % Count;
				if (Slot == Pose && MakerSceneRows[Slot][Index]->AsObject()->GetStringField(TEXT("key")).IsEmpty()) continue;
				MakerSceneSelection[Slot] = Index;
				ApplyMakerSceneChoice(Slot);
				return;
			}
		})) Button->PathName = Path + (Step < 0 ? TEXT(".previous") : TEXT(".next"));
	};
	Navigate(-1);
	if (auto* Control = MakeControl(TEXT("Choice"), Row); Control && Control->Choice)
	{
		Control->PathName = Path;
		Control->SetWidth(0.f);
		if (auto* Layout = Control->GetPanelSlot()) Layout->SetSizeRule(EDreamPanelSizeRule::Fill);
		Control->Pull = [this, Slot, SeenRevision = int32(INDEX_NONE)](UOKDreamControl& Current) mutable
		{
			// The chosen option on one line, cut with "...", as a mirrored drop-down's (UOKDreamControl::Sync): between ‹ and ›
			// in KK's 192-wide panel 「嘴型 0：kuti_face.f00_def_cl → …」 wrapped to four lines over the rows under it.
			if (Current.Choice->CaptionNode)
				if (UDreamText* Caption = Cast<UDreamText>(Current.Choice->CaptionNode->GetVisual()))
				{
					Caption->SetAutoWrapText(false);
					Caption->SetOverflowType(EDreamUITextOverflowType::Ellipsis);Caption->SetBestFit(true);Caption->SetBestFitMinSize(8.f);	// 原文 「デフォルト」 fits KK's ‹ › at 8, was 「デフォ…」
				}
			TArray<FString> Names;
			UComboBoxString* Fallback = MakerSceneRows[Slot].IsEmpty() ? ExpressionCombo(Controller.Get(), Slot) : nullptr;
			if (Fallback)
			{
				for (int32 Index = 0; Index < Fallback->GetOptionCount(); ++Index)
					Names.Add(Fallback->GetOptionAtIndex(Index));
			}
			else if (SeenRevision != MakerSceneRevision)
			{
				for (const auto& Value : MakerSceneRows[Slot])
					Names.Add(Value->AsObject()->GetStringField(TEXT("label")));
			}
			if ((Fallback || SeenRevision != MakerSceneRevision) && Current.BoundOptions != Names)
			{
				Current.BoundOptions = MoveTemp(Names);
				TArray<FText> Options;
				for (const FString& Name : Current.BoundOptions) Options.Add(FText::FromString(Name));
				Current.Choice->SetOptions(Options);
			}
			SeenRevision = MakerSceneRevision;
			Current.Choice->SetIsEnabled(!Current.BoundOptions.IsEmpty());
			const int32 Index = Fallback ? Fallback->GetSelectedIndex() :
				(Current.BoundOptions.IsEmpty() ? INDEX_NONE : MakerSceneSelection[Slot]);
			if (Current.Choice->GetSelectedIndex() != Index) Current.Choice->SetSelectedIndex(Index);
		};
		Control->Push = [this, Slot](const FString& Value, FString& Error)
		{
			const int32 Index = FCString::Atoi(*Value);
			if (MakerSceneRows[Slot].IsEmpty())
			{
				auto* Combo = ExpressionCombo(Controller.Get(), Slot);
				if (!Combo || Index < 0 || Index >= Combo->GetOptionCount()) return false;
				Combo->SetSelectedIndex(Index);
				return true;
			}
			if (!MakerSceneRows[Slot].IsValidIndex(Index)) return false;
			if (Slot == Pose && MakerSceneRows[Slot][Index]->AsObject()->GetStringField(TEXT("key")).IsEmpty())
			{
				Error = OKReaderT(TEXT("reader.anim.offline_needs_import"));
				return false;
			}
			MakerSceneSelection[Slot] = Index;
			ApplyMakerSceneChoice(Slot);
			return true;
		};
	}
	Navigate(1);
}

void UOKReaderScreen::BuildMakerLookRate(UDreamWidget* Panel, int32 Slot, const TCHAR* Key)
{
	constexpr const TCHAR* Caption = TEXT("reader.page.maker_preview_look_rate");
	UDreamWidget* Row = MakePanel(Panel, true, 3.f);
	Row->SetShown(false);
	if (auto* Label = OwnLabel(Caption, MakeControl(TEXT("Label"), Row)))
	{
		Label->FixedText = OKReaderT(Caption);
		Label->SetText(Label->FixedText);
	}
	if (auto* Control = MakeControl(TEXT("Slider"), Row); Control && Control->Slider)
	{
		Control->PathName = Key;
		Control->Slider->SetMinValue(0.f);
		Control->Slider->SetMaxValue(100.f);
		Control->Pull = [this, Slot, Row](UOKDreamControl& Current)
		{
			const int32 Index = MakerSceneSelection[Slot];
			const bool bShow = MakerSceneRows[Slot].IsValidIndex(Index) &&
				MakerSceneRows[Slot][Index]->AsObject()->GetBoolField(TEXT("rate"));
			if (Row->GetShown() != bShow)
			{
				Row->SetShown(bShow);
				RightScroll->RefreshContentExtent();
			}
			const float Value = MakerLookRate[Slot - EyesLook] * 100.f;
			if (!FMath::IsNearlyEqual(Current.Slider->GetValue(), Value)) Current.Slider->SetValue(Value);
		};
		Control->Push = [this, Slot](const FString& Value, FString&)
		{
			MakerLookRate[Slot - EyesLook] = FMath::Clamp(FCString::Atof(*Value) / 100.f, 0.f, 1.f);
			ApplyMakerLook(Slot);
			return true;
		};
	}
}

static FString MakerCatalogIdentity(const FString& Root,const FString& Variant,int32 Sex)
{
	return FString::Printf(TEXT("%s|%s|%d"),*Root,*Variant,Sex);
}

bool UOKReaderScreen::TryMakerShapeDefault(bool bBody,int32 Index,float& Out) const
{
	const UOKCharacterController* Gallery=Controller.Get();
	if(!Gallery||!OKReaderUi::Active().Style.bMakerLayout)return false;
	const TArray<float>& Defaults=bBody?MakerBodyDefaults:MakerFaceDefaults;
	if(!Defaults.IsValidIndex(Index))return false;
	const FString& Root=Gallery->OpenedGameRoot.IsEmpty()?UKKGameRoot::Get()->Root:Gallery->OpenedGameRoot;
	if(MakerSceneCatalogKey!=MakerCatalogIdentity(Root,OKReaderUi::Active().Name,Gallery->Selected.Sex))return false;
	Out=Defaults[Index];
	return true;
}

bool UOKReaderScreen::PlayMakerVoiceSample(FString& Error)
{
	auto* Gallery=Controller.Get();
	auto* Actor=Gallery?Gallery->PreviewActor.Get():nullptr;
	if(!IsValid(Actor)||Gallery->bLoadInFlight||Gallery->Selected.Sex!=1||bMakerVoiceLoading)
	{
		Error=TEXT("Maker voice sample is unavailable while loading");
		return false;
	}
	if(MakerVoiceWave.IsValid()&&MakerVoiceActor.Get()==Actor&&Actor->IsSpeaking())return true;
	const FString Root=Gallery->OpenedGameRoot.IsEmpty()?UKKGameRoot::Get()->Root:Gallery->OpenedGameRoot;
	if(MakerVoiceSamples.IsEmpty())MakerVoiceSamples={0,1,2};
	const int32 Choice=FMath::RandRange(0,MakerVoiceSamples.Num()-1);
	const int32 Sample=MakerVoiceSamples[Choice];
	MakerVoiceSamples.RemoveAtSwap(Choice);
	const FString Output=FPaths::ProjectSavedDir()/TEXT("AppearanceEditor")/(FGuid::NewGuid().ToString()+TEXT(".ogg"));
	auto Request=MakeShared<FJsonObject>();
	Request->SetStringField(TEXT("action"),TEXT("maker_voice_sample"));
	Request->SetStringField(TEXT("preview_game_root"),Root);
	Request->SetStringField(TEXT("project_root"),FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()));
	Request->SetStringField(TEXT("audio_output"),Output);
	Request->SetNumberField(TEXT("personality"),Gallery->Selected.Personality);
	Request->SetNumberField(TEXT("sample"),Sample);
	bMakerVoiceLoading=true;
	Gallery->RunAppearanceRequest(Request,[Weak=TWeakObjectPtr<UOKReaderScreen>(this),
		Captured=TWeakObjectPtr<AKKPreviewActor>(Actor),Output,Sample,Personality=Gallery->Selected.Personality,
		Generation=Gallery->LoadGeneration]
		(UOKCharacterController* Owner,TSharedPtr<FJsonObject> Result,const FString& Failure)
	{
		UOKReaderScreen* Screen=Weak.Get();
		if(Screen)Screen->bMakerVoiceLoading=false;
		auto* Current=Captured.Get();
		if(!Screen||!Current||Owner->PreviewActor!=Current||Owner->Selected.Personality!=Personality||
			Owner->LoadGeneration!=Generation||Owner->bLoadInFlight||!OKReaderUi::Active().Style.bMakerLayout)
		{
			IFileManager::Get().Delete(*Output);
			return;
		}
		TSharedPtr<const FKKSpeechPcm,ESPMode::ThreadSafe> Pcm;
		FString Why=Failure;
		const bool bDecoded=Result&&KKSpeech::DecodeOggUncached(Output,Pcm,Why);
		IFileManager::Get().Delete(*Output);
		const float Pitch=FMath::Lerp(.94f,1.06f,Owner->Selected.VoiceRate);
		const float PriorSpeechPitch=Current->SpeechPitch;
		if(!bDecoded||!Current->PlaySpeechPcm(Pcm,Pitch,Why))
		{
			Owner->ScreenNote(73,5.f,FColor::Orange,Why);
			return;
		}
		if(Screen->MakerVoiceActor.Get()!=Current||!Screen->RestoreMakerVoiceFace)
		{
			const int32 MouthPattern=Current->MouthPattern;
			const float MouthOpen=Current->MouthOpen01;
			const int32 EyePattern=Current->FacePattern[0],BrowPattern=Current->FacePattern[1];
			const float EyeOpen=Current->FaceOpen01[0],BrowOpen=Current->FaceOpen01[1];
			const bool bBlink=Current->bAutomaticBlink,bHighlightHidden=Current->bEyeHighlightHidden;
			const bool bManualEyes=Current->bManualFaceControl[0],bManualBrows=Current->bManualFaceControl[1];
			const bool bManualMouth=Current->bManualSpeechPattern,bManualBlink=Current->bManualBlinkSetting;
			Screen->RestoreMakerVoiceFace=[=](AKKPreviewActor& Target)
			{
				Target.SetFaceControl(1,EyePattern,EyeOpen);
				Target.SetFaceControl(2,BrowPattern,BrowOpen);
				Target.bManualFaceControl[0]=bManualEyes;
				Target.bManualFaceControl[1]=bManualBrows;
				Target.SetAutomaticBlink(bBlink);
				Target.bManualBlinkSetting=bManualBlink;
				Target.SetEyeDull(Target.EyePupilScale,bHighlightHidden);
				Target.SetMouthPattern(MouthPattern);
				Target.SetMouthOpen(MouthOpen);
				Target.bManualSpeechPattern=bManualMouth;
				Target.SpeechPitch=PriorSpeechPitch;
			};
		}
		Screen->MakerVoiceActor=Current;
		Screen->MakerVoiceWave=Current->SpeechWave.Get();
		Current->SetFaceControl(1,Result->GetIntegerField(TEXT("eye")),1.f);
		Current->SetFacePattern(2,Result->GetIntegerField(TEXT("eyebrow")));
		Current->SetAutomaticBlink(false);
		Current->SetEyeDull(Current->EyePupilScale,Result->GetBoolField(TEXT("hide_highlight")));
		Current->SetMouthPattern(Result->GetIntegerField(TEXT("mouth")));
		Current->SetMouthOpen(1.f);
		Current->bManualSpeechPattern=true;
		UE_LOG(LogTemp,Display,TEXT("Maker voice sample %d personality %d started at pitch %.3f"),Sample,Personality,Pitch);
	});
	return true;
}

void UOKReaderScreen::TickMakerVoice(bool bMaker)
{
	if(!RestoreMakerVoiceFace)return;
	auto* Gallery=Controller.Get();
	auto* Actor=Gallery?Gallery->PreviewActor.Get():nullptr;
	auto* VoiceActor=MakerVoiceActor.Get();
	const bool bPlaying=VoiceActor&&VoiceActor->IsSpeaking()&&MakerVoiceWave.IsValid()&&VoiceActor->SpeechWave==MakerVoiceWave.Get();
	if(!bMaker||VoiceActor!=Actor||!bPlaying)
	{
		if(VoiceActor)
		{
			if(bPlaying)VoiceActor->StopSpeech();
			RestoreMakerVoiceFace(*VoiceActor);
			UE_LOG(LogTemp,Display,TEXT("Maker voice sample restored preview face"));
		}
		RestoreMakerVoiceFace.Reset();
		MakerVoiceActor.Reset();
		MakerVoiceWave.Reset();
	}
	else if(VoiceActor->SpeechAudio)
	{
		const float Pitch=FMath::Lerp(.94f,1.06f,Gallery->Selected.VoiceRate);
		if(VoiceActor->SpeechPitch!=Pitch)
		{
			VoiceActor->SpeechPitch=Pitch;
			VoiceActor->SpeechAudio->SetPitchMultiplier(Pitch);
		}
	}
}

void UOKReaderScreen::TickMakerSceneControls()
{
	auto* Gallery = Controller.Get();
	auto* Actor = Gallery->PreviewActor.Get();
	if (!IsValid(Actor) || Gallery->bLoadInFlight || !Gallery->Entries.IsValidIndex(Gallery->PreviewIndex)) return;
	const auto* Original = Gallery->CardSources.Find(Gallery->PreviewIndex);
	const FString Card = Original ? Original->Key : Gallery->Entries[Gallery->PreviewIndex].Path;
	const FString Root = Gallery->OpenedGameRoot.IsEmpty() ? UKKGameRoot::Get()->Root : Gallery->OpenedGameRoot;
	const FString Variant = OKReaderUi::Active().Name;
	const int32 Sex = Gallery->Selected.Sex;
	const FString CatalogKey = MakerCatalogIdentity(Root, Variant, Sex);
	if(MakerForegroundConfigRoot!=Root)
	{
		MakerForegroundConfigRoot=Root;
		FString Config;
		if(!Root.IsEmpty())FFileHelper::LoadFileToString(Config,*(Root/TEXT("UserData/config/system.xml")));
		bMakerConfigForegroundEyes=Config.Contains(TEXT("<ForegroundEyes>True</ForegroundEyes>"),ESearchCase::IgnoreCase);
		bMakerConfigForegroundBrows=Config.Contains(TEXT("<ForegroundEyebrow>True</ForegroundEyebrow>"),ESearchCase::IgnoreCase);
	}
	const auto Foreground=[](int32 Mode,bool bGameSetting){return Mode==2||(Mode==0&&bGameSetting);};
	Actor->SetMakerFaceForeground(Foreground(Gallery->Selected.Face.ForegroundEyes,bMakerConfigForegroundEyes),
		Foreground(Gallery->Selected.Face.ForegroundEyebrow,bMakerConfigForegroundBrows));
	if (MakerSceneCard != Card)
	{
		bMakerResetPoseOnCard = !MakerSceneCard.IsEmpty() && MakerSceneSelection[Pose] != 0;
		bMakerResetExpressionOnCard = !MakerSceneCard.IsEmpty();
		MakerSceneCard = Card;
		for (int32& Index : MakerSceneSelection) Index = 0;
		for (float& Rate : MakerLookRate) Rate = 0.5f;
		MakerSceneActor.Reset();
	}
	if (CatalogKey != MakerSceneCatalogKey && !bMakerSceneCatalogBusy)
	{
		MakerSceneCatalogKey = CatalogKey;
		MakerBodyDefaults.Reset();
		MakerFaceDefaults.Reset();
		Gallery->MakerClubOptions.Reset();
		Gallery->MakerPersonalityOptions.Reset();
		++MakerSceneRevision;
		for (auto& Rows : MakerSceneRows) Rows.Reset();
		for (int32& Index : MakerSceneSelection) Index = 0;
		if (Root.IsEmpty()) return;
		bMakerSceneCatalogBusy = true;
		auto Request = MakeShared<FJsonObject>();
		Request->SetStringField(TEXT("action"), TEXT("maker_preview_catalog"));
		Request->SetStringField(TEXT("preview_game_root"), Root);
		Request->SetStringField(TEXT("variant"), Variant);
		Request->SetNumberField(TEXT("sex"), Sex);
		Gallery->RunAppearanceRequest(Request, [Weak = TWeakObjectPtr<UOKReaderScreen>(this)](
			UOKCharacterController* Owner, TSharedPtr<FJsonObject> Result, const FString& Error)
		{
			if (!Weak.IsValid()) return;
			Weak->bMakerSceneCatalogBusy = false;
			if (!Result)
			{
				Owner->ScreenNote(73, 5.f, FColor::Orange, Error);
				return;
			}
			const auto ReadOptions=[&Result](const TCHAR* Key,TArray<TPair<int32,FString>>& Out)
			{
				const TArray<TSharedPtr<FJsonValue>>* Rows=nullptr;
				if(!Result->TryGetArrayField(Key,Rows))return;
				for(const auto& Value:*Rows)
				{
					const auto Item=Value->AsObject();
					if(!Item)continue;
					const int32 Id=Item->GetIntegerField(TEXT("id"));
					FString Label=Item->GetStringField(TEXT("label"));
					if(Out.ContainsByPredicate([&Label](const auto& Entry){return Entry.Value==Label;}))
						Label+=FString::Printf(TEXT(" (%d)"),Id);
					Out.Emplace(Id,Label);
				}
			};
			ReadOptions(TEXT("clubs"),Owner->MakerClubOptions);
			ReadOptions(TEXT("personalities"),Owner->MakerPersonalityOptions);
			for (int32 Slot = 0; Slot < UE_ARRAY_COUNT(SceneTables); ++Slot)
			{
				const TArray<TSharedPtr<FJsonValue>>* Values = nullptr;
				if (Result->TryGetArrayField(SceneTables[Slot], Values)) Weak->MakerSceneRows[Slot] = *Values;
			}
			const TSharedPtr<FJsonObject>* Preset=nullptr;
			if(Result->TryGetObjectField(TEXT("shape_defaults"),Preset))
			{
				const auto ReadDefault=[Preset](const TCHAR* Key,int32 Count,TArray<float>& Out)
				{
					const TArray<TSharedPtr<FJsonValue>>* Values=nullptr;
					if(!(*Preset)->TryGetArrayField(Key,Values)||Values->Num()!=Count)return;
					TArray<float> Parsed;
					Parsed.Reserve(Count);
					for(const auto& Entry:*Values)
					{
						double Value;
						if(!Entry->TryGetNumber(Value)||!FMath::IsFinite(static_cast<float>(Value)))return;
						Parsed.Add(static_cast<float>(Value));
					}
					Out=MoveTemp(Parsed);
				};
				ReadDefault(TEXT("body"),44,Weak->MakerBodyDefaults);
				ReadDefault(TEXT("face"),52,Weak->MakerFaceDefaults);
			}
			++Weak->MakerSceneRevision;
			Weak->MakerSceneActor.Reset();
		});
	}
	if (MakerSceneActor.Get() != Actor && !bMakerSceneCatalogBusy)
	{
		MakerSceneActor = Actor;
		ApplyMakerLook(EyesLook);
		ApplyMakerLook(NeckLook);
		if (bMakerResetExpressionOnCard)
		{
			bMakerResetExpressionOnCard = false;
			for (const int32 Slot : {Brow, Eye, Mouth}) ApplyMakerSceneChoice(Slot);
		}
	}
	const int32 NeckIndex=MakerSceneSelection[NeckLook];
	if(Actor->StudioCam&&MakerSceneRows[NeckLook].IsValidIndex(NeckIndex))
	{
		const auto& Neck=MakerSceneRows[NeckLook][NeckIndex]->AsObject();
		if(Neck->GetIntegerField(TEXT("pattern"))==2&&Neck->GetIntegerField(TEXT("target"))==0)
		{
			const FVector Local=Actor->GetActorTransform().InverseTransformPosition(Actor->StudioCam->GetActorLocation());
			if(Actor->Session.SetHeadLook(FVector(-Local.X/100.f,Local.Z/100.f,Local.Y/100.f),2))Actor->bHeadLookPoseDirty=true;
		}
	}
	if (bMakerResetPoseOnCard && !bMakerSceneCatalogBusy && !Gallery->bAnimationPreparing && !MakerSceneRows[Pose].IsEmpty())
	{
		bMakerResetPoseOnCard = false;
		ApplyMakerSceneChoice(Pose);
	}
}

void UOKReaderScreen::ApplyMakerSceneChoice(int32 Slot)
{
	auto* Gallery = Controller.Get();
	if (!Gallery || !Gallery->PreviewActor || Gallery->bLoadInFlight) return;
	if (Slot == EyesLook || Slot == NeckLook)
	{
		ApplyMakerLook(Slot);
		return;
	}
	const int32 Index = MakerSceneSelection[Slot];
	if (!MakerSceneRows[Slot].IsValidIndex(Index))
	{
		if (auto* Combo = ExpressionCombo(Gallery, Slot)) Combo->SetSelectedIndex(0);
		return;
	}
	const auto& Row = MakerSceneRows[Slot][Index]->AsObject();
	if (Slot == Pose)
	{
		const FString Key = Row->GetStringField(TEXT("key"));
		if (Key.IsEmpty())
		{
			Gallery->ScreenNote(73, 5.f, FColor::Orange, OKReaderT(TEXT("reader.anim.offline_needs_import")));
			return;
		}
		const FString Option = FString::Printf(TEXT("%s · %s (%d)"), *OKReaderT(TEXT("reader.page.maker_preview_pose")),
			*Row->GetStringField(TEXT("label")), Row->GetIntegerField(TEXT("id")));
		if (Gallery->GameClipCombo && Gallery->GameClipCombo->FindOptionIndex(Option) == INDEX_NONE)
			Gallery->GameClipCombo->AddOption(Option);
		Gallery->GameRawClipKeys.Add(Option, Key);
		Gallery->GameClipLabels.Add(Key, Option);
		Gallery->DemoAnimationOptions.AddUnique(Option);
		const FString Root = Gallery->OpenedGameRoot.IsEmpty() ? UKKGameRoot::Get()->Root : Gallery->OpenedGameRoot;
		if (!Root.IsEmpty()) Gallery->NativeMakerAnimationRoots.Add(Key, Root);
		Gallery->BeginAnimationPreparation(1, Option, ESelectInfo::Direct);
		return;
	}
	const int32 Pattern = Row->GetIntegerField(TEXT("id"));
	UComboBoxString* Combo = ExpressionCombo(Gallery, Slot);
	if (Combo && Pattern >= 0 && Pattern < Combo->GetOptionCount()) Combo->SetSelectedIndex(Pattern);
}

void UOKReaderScreen::ApplyMakerLook(int32 Slot)
{
	const int32 Index = MakerSceneSelection[Slot];
	auto* Gallery = Controller.Get();
	auto* Actor = Gallery ? Gallery->PreviewActor.Get() : nullptr;
	if (!IsValid(Actor) || !MakerSceneRows[Slot].IsValidIndex(Index)) return;
	const auto& Mode = MakerSceneRows[Slot][Index]->AsObject();
	const int32 Pattern = Mode->GetIntegerField(TEXT("pattern"));
	const int32 Target = Mode->GetIntegerField(TEXT("target"));
	const float Rate = MakerLookRate[Slot - EyesLook];
	if (Slot == EyesLook) Gallery->SetEyeMode(0);
	else Actor->FollowHeadLookCamera(false);
	// Neck pattern 3 leaves the neck to the current animation.
	if (Pattern == 0 || (Slot == NeckLook && Pattern == 3)) return;
	if (Target == 0)
	{
		if (Slot == EyesLook) Actor->FollowEyeLookCamera(Pattern);
		else if (Pattern == 1) Actor->FollowHeadLookCamera(true);
		return;
	}
	const float Angle = FMath::DegreesToRadians((Target - 1) * 45.f);
	const float Distance = Slot == EyesLook ? 200.f : 80.f;
	const float Height = Slot == EyesLook ? 7.f : 27.f;
	const FVector Offset(-FMath::Sin(Angle) * Rate * 100.f, Distance, Height + FMath::Cos(Angle) * Rate * 100.f);
	const TCHAR* Anchor = Slot == EyesLook ? TEXT("cf_s_head") : TEXT("cf_s_spine03");
	float Matrix[16];
	const FVector Point = Actor->Session.BoneWorldMatrix(Anchor, Matrix)
		? Actor->SkeletonWorldTransform().TransformPosition(FVector(OKSkinPaletteToUnreal(Matrix).TransformPosition(Offset)))
		: Actor->OrbitFocus + Actor->GetTransform().TransformVectorNoScale(Offset);
	if (Slot == EyesLook) Actor->SetEyeLookTarget(Point, Pattern);
	else Actor->SetHeadLookTarget(Point, true);
}

void UOKReaderScreen::BuildMakerFrame(UDreamWidget* Panel, int32 Index)
{
	FMakerFrame& Frame = MakerFrames[Index];
	const TCHAR* Label = Index == 0 ? TEXT("reader.page.maker_back_frame") : TEXT("reader.page.maker_front_frame");
	const FString Key = Index == 0 ? TEXT("maker.preview.frame.back") : TEXT("maker.preview.frame.front");
	if (auto* Toggle = OwnLabel(Label, MakeOwnToggle(Panel, OKReaderT(Label), Frame.bShow, [this, Index](bool bShow)
	{
		MakerFrames[Index].bShow = bShow;
		ApplyMakerPreviewDisplay();
	}))) Toggle->PathName = Key + TEXT(".show");
	UDreamWidget* Row = MakePanel(Panel, true, 3.f);
	auto Navigate = [this, Row, Index, Key](int32 Step)
	{
		if (auto* Button = MakeOwnButton(Row, Step < 0 ? TEXT("‹") : TEXT("›"), [this, Index, Step]()
		{
			FMakerFrame& Selected = MakerFrames[Index];
			const int32 Count = Selected.Files.Num();
			if (Count == 0) return;
			Selected.Index = (Selected.Index + Step + Count) % Count;
			if (UOKDreamControl* Position = Selected.Position.Get()) Position->PullNow();
			ApplyMakerPreviewDisplay();
		})) Button->PathName = Key + (Step < 0 ? TEXT(".previous") : TEXT(".next"));
	};
	Navigate(-1);
	if (auto* Position = MakeControl(TEXT("Label"), Row))
	{
		Position->PathName = Key + TEXT(".position");
		Position->Pull = [this, Index](UOKDreamControl& Control)
		{
			const FMakerFrame& Selected = MakerFrames[Index];
			// One line inside ‹ ›, smaller if it must: 原文's 「フレーム画像がありません」 ran past the panel's edge (2026-12-21).
			if (UDreamText* Text = Control.Label ? Cast<UDreamText>(Control.Label->GetVisual()) : nullptr)
			{
				Text->SetAutoWrapText(false);
				Text->SetOverflowType(EDreamUITextOverflowType::Ellipsis);
				Text->SetBestFit(true);Text->SetBestFitMinSize(8.f);
			}
			Control.SetText(Selected.Files.IsEmpty() ? OKReaderT(TEXT("reader.page.maker_frame_empty")) :
				FString::Printf(TEXT("%03d / %03d"), Selected.Index + 1, Selected.Files.Num()));
		};
		Frame.Position = Position;
		Position->PullNow();
	}
	Navigate(1);
}

FString UOKReaderScreen::MakerFrameFile(int32 Index) const
{
	const FMakerFrame& Frame = MakerFrames[Index];
	return Frame.Files.IsValidIndex(Frame.Index) ? Frame.Files[Frame.Index] : FString();
}

void UOKReaderScreen::BuildMakerBackground(UDreamWidget* Panel)
{
	if (!bMakerBackdropReady)
	{
		bMakerBackdropReady = true;
		FString Saved;
		if (GConfig->GetString(TEXT("OKMakerPreview"), TEXT("BackdropColor"), Saved, GGameUserSettingsIni))
			MakerBackdropColor = FColor::FromHex(Saved);
	}
	// The mode control is placed first, followed by the controls for the active type.
	UOKDreamControl* Mode = MakeControl(TEXT("Choice"), Panel);
	UDreamWidget* Images = MakePanel(Panel, false, 3.f);
	UDreamWidget* Colours = MakePanel(Panel, false, 3.f);
	UDreamWidget* ColourRow = MakePanel(Colours, true, 3.f);
	UDreamWidget* Palette = MakePanel(Colours, false, 3.f);
	Palette->SetShown(false);
	const TCHAR* PaletteLabel = TEXT("reader.page.maker_backdrop_color");
	if (auto* Button = OwnLabel(PaletteLabel, MakeOwnButton(ColourRow, OKReaderT(PaletteLabel), [this, Palette]()
	{
		Palette->SetShown(!Palette->GetShown());
		RightScroll->RefreshContentExtent();
	}))) Button->PathName = TEXT("maker.preview.background.palette");
	if (Mode && Mode->Choice)
	{
		Mode->PathName = TEXT("maker.preview.background.mode");
		MakerBackdropMode = Mode;
		RefreshMakerBackgroundLabels();
		Mode->Pull = [this](UOKDreamControl& Control)
		{
			const int32 Index = bMakerImageBackdrop ? 0 : 1;
			if (Control.Choice->GetSelectedIndex() != Index) Control.Choice->SetSelectedIndex(Index);
		};
		Mode->Push = [this, Images, Colours, Palette](const FString& Value, FString&)
		{
			bMakerImageBackdrop = Value == TEXT("0");
			Images->SetShown(bMakerImageBackdrop);
			Colours->SetShown(!bMakerImageBackdrop);
			if (bMakerImageBackdrop) Palette->SetShown(false);
			ApplyMakerPreviewDisplay();
			RightScroll->RefreshContentExtent();
			return true;
		};
	}
	Images->SetShown(bMakerImageBackdrop);
	Colours->SetShown(!bMakerImageBackdrop);
	MakerBackdropPicker = MakeControl(TEXT("Choice"), Images);
	if (UOKDreamControl* Picker = MakerBackdropPicker.Get(); Picker && Picker->Choice)
	{
		Picker->PathName = TEXT("maker.preview.background.image");
		Picker->Pull = [this](UOKDreamControl& Control)
		{
			// One line, smaller if it must: 「001 / 025 · bg_01.png」 wrapped to two in KK's 192-wide panel (2026-12-21).
			if (Control.Choice->CaptionNode)
				if (UDreamText* Caption = Cast<UDreamText>(Control.Choice->CaptionNode->GetVisual()))
				{
					Caption->SetAutoWrapText(false);
					Caption->SetOverflowType(EDreamUITextOverflowType::Ellipsis);
					Caption->SetBestFit(true);Caption->SetBestFitMinSize(8.f);
				}
			if (Control.Choice->GetSelectedIndex() != MakerBackgroundIndex)
				Control.Choice->SetSelectedIndex(MakerBackgroundIndex);
		};
		Picker->Push = [this](const FString& Value, FString& Error)
		{
			const int32 Index = FCString::Atoi(*Value);
			if (!MakerBackgroundFiles.IsValidIndex(Index))
			{
				Error = OKReaderT(TEXT("reader.page.maker_backdrop_empty"));
				return false;
			}
			MakerBackgroundIndex = Index;
			ApplyMakerPreviewDisplay();
			if (!bMakerShowBackdrop || (MakerBackdropPlane.IsValid() && MakerBackdropPlane->IsVisible())) return true;
			Error = OKReaderT(TEXT("reader.page.maker_backdrop_unreadable"));
			return false;
		};
	}
	UDreamWidget* Navigation = MakePanel(Images, true, 3.f);
	for (const int32 Step : {-1, 1})
	{
		if (UOKDreamControl* Button = MakeOwnButton(Navigation, Step < 0 ? TEXT("‹") : TEXT("›"), [this, Step]()
		{
			if (MakerBackgroundFiles.IsEmpty()) return;
			const int32 Count = MakerBackgroundFiles.Num();
			MakerBackgroundIndex = (MakerBackgroundIndex + Step + Count) % Count;
			if (UOKDreamControl* Picker = MakerBackdropPicker.Get(); Picker && Picker->Choice)
				Picker->Choice->SetSelectedIndex(MakerBackgroundIndex);
			ApplyMakerPreviewDisplay();
		}))
			Button->PathName = Step < 0 ? TEXT("maker.preview.background.previous") : TEXT("maker.preview.background.next");
	}
	if (UOKDreamControl* Colour = MakeControl(TEXT("Color"), ColourRow); Colour && Colour->Input)
	{
		Colour->PathName = TEXT("maker.preview.background.color");
		const auto Hsv = MakeShared<FLinearColor>(MakerBackdropColor.ReinterpretAsLinear().LinearRGBToHSV());
		auto UpdateColour = [this](UOKDreamControl& Control)
		{
			const FString Hex = TEXT("#") + MakerBackdropColor.ToHex().Left(6);
			Control.Input->SetText(Hex);
			if (auto* Swatch = Control.Swatch ? Cast<UDreamRectBlock>(Control.Swatch->GetVisual()) : nullptr)
			{
				Swatch->SetEnableBodyGradient(false);
				Swatch->SetBodyColor(MakerBackdropColor);
			}
		};
		auto Commit = [this, UpdateColour, Weak = TWeakObjectPtr<UOKDreamControl>(Colour)](FColor Value)
		{
			MakerBackdropColor = Value;
			GConfig->SetString(TEXT("OKMakerPreview"), TEXT("BackdropColor"), *MakerBackdropColor.ToHex(), GGameUserSettingsIni);
			ApplyMakerPreviewDisplay();
			if (UOKDreamControl* Control = Weak.Get()) UpdateColour(*Control);
		};
		Colour->Push = [Commit, Hsv](const FString& Value, FString& Error)
		{
			const FString Hex = Value.StartsWith(TEXT("#")) ? Value.RightChop(1) : Value;
			if (Hex.Len() != 6) { Error = OKReaderT(TEXT("reader.props.hex_len")); return false; }
			for (const TCHAR Ch : Hex)
				if (!FChar::IsHexDigit(Ch)) { Error = OKReaderT(TEXT("reader.props.hex_chars")); return false; }
			const FColor Color = FColor::FromHex(Hex);
			*Hsv = Color.ReinterpretAsLinear().LinearRGBToHSV();
			Commit(Color);
			return true;
		};
		UpdateColour(*Colour);
		const TCHAR* Axes[] = {TEXT("reader.props.hue"), TEXT("reader.props.saturation"), TEXT("reader.props.value")};
		for (int32 Index = 0; Index < 3; ++Index)
		{
			UDreamWidget* Row = MakePanel(Palette, true, 3.f);
			if (auto* Label = OwnLabel(Axes[Index], MakeControl(TEXT("Label"), Row)))
			{
				Label->FixedText = OKReaderT(Axes[Index]);
				Label->SetText(Label->FixedText);
			}
			if (auto* Slider = MakeControl(TEXT("Slider"), Row); Slider && Slider->Slider)
			{
				Slider->PathName = FString::Printf(TEXT("maker.preview.background.hsv.%d"), Index);
				Slider->Slider->SetMinValue(0.f);
				Slider->Slider->SetMaxValue(1.f);
				Slider->Pull = [Hsv, Index](UOKDreamControl& Control)
				{
					const float Value = Index == 0 ? Hsv->R / 360.f : (*Hsv).Component(Index);
					if (!FMath::IsNearlyEqual(Control.Slider->GetValue(), Value)) Control.Slider->SetValue(Value);
				};
				Slider->Push = [Hsv, Index, Commit](const FString& Text, FString&)
				{
					(*Hsv).Component(Index) = FMath::Clamp(FCString::Atof(*Text), 0.f, 1.f) * (Index == 0 ? 360.f : 1.f);
					Commit(Hsv->HSVToLinearRGB().ToFColor(false));
					return true;
				};
			}
		}
	}
	RefreshMakerBackgroundFiles();
}

// The words of the background rows that are written once when they are built: again on a language or 中文／原文 change
// (RefreshChromeLabels). The image / colour list kept 「画像」 after 原文 was switched back to 中文 (2026-12-22).
void UOKReaderScreen::RefreshMakerBackgroundLabels()
{
	if (UOKDreamControl* Mode = MakerBackdropMode.Get(); Mode && Mode->Choice)
	{
		// Naming the rows again is not a choice.
		TFunction<bool(const FString&, FString&)> Push = MoveTemp(Mode->Push);
		Mode->Push = nullptr;
		Mode->BoundOptions = {OKReaderT(TEXT("reader.page.maker_backdrop_image")),
			OKReaderT(TEXT("reader.page.maker_backdrop_color"))};
		Mode->Choice->SetOptions({FText::FromString(Mode->BoundOptions[0]), FText::FromString(Mode->BoundOptions[1])});
		Mode->Choice->SetSelectedIndex(bMakerImageBackdrop ? 0 : 1);
		Mode->Push = MoveTemp(Push);
	}
	for (FMakerFrame& Frame : MakerFrames)
		if (UOKDreamControl* Position = Frame.Position.Get()) Position->PullNow();
	if (MakerBackgroundFiles.IsEmpty() && MakerBackdropPicker.IsValid()) RefreshMakerBackgroundFiles();
}

void UOKReaderScreen::RefreshMakerBackgroundFiles()
{
	const FString Root = UKKGameRoot::Get()->Root;
	const FString Previous = MakerBackgroundFiles.IsValidIndex(MakerBackgroundIndex) ?
		MakerBackgroundFiles[MakerBackgroundIndex] : FString();
	MakerBackdropRoot = Root;
	MakerBackgroundFiles.Reset();
	auto Append = [](TArray<FString>& Files, const FString& Directory)
	{
		TArray<FString> Names;
		IFileManager::Get().FindFiles(Names, *(Directory / TEXT("*.png")), true, false);
		Names.Sort();
		for (const FString& Name : Names) Files.Add(Directory / Name);
	};
	auto Read = [&](TArray<FString>& Files, const TCHAR* Relative)
	{
		if (Root.IsEmpty()) Append(Files, FPaths::ProjectDir() / TEXT("UserData") / Relative);
		else
		{
			if (OKReaderUi::Active().Name == TEXT("kks")) Append(Files, Root / TEXT("DefaultData") / Relative);
			Append(Files, Root / TEXT("UserData") / Relative);
		}
	};
	Read(MakerBackgroundFiles, TEXT("bg"));
	for (int32 Index = 0; Index < 2; ++Index)
	{
		const FString PreviousFrame = MakerFrameFile(Index);
		FMakerFrame& Frame = MakerFrames[Index];
		Frame.Files.Reset();
		Read(Frame.Files, Index == 0 ? TEXT("cardframe/Back") : TEXT("cardframe/Front"));
		Frame.Index = FMath::Max(0, Frame.Files.IndexOfByKey(PreviousFrame));
		if (UOKDreamControl* Position = Frame.Position.Get()) Position->PullNow();
	}
	MakerBackgroundIndex = FMath::Max(0, MakerBackgroundFiles.IndexOfByKey(Previous));
	if (UOKDreamControl* Picker = MakerBackdropPicker.Get(); Picker && Picker->Choice)
	{
		TArray<FText> Choices;
		Picker->BoundOptions.Reset();
		for (int32 Index = 0; Index < MakerBackgroundFiles.Num(); ++Index)
		{
			const FString Name = FString::Printf(TEXT("%03d / %03d · %s"), Index + 1, MakerBackgroundFiles.Num(),
				*FPaths::GetCleanFilename(MakerBackgroundFiles[Index]));
			Picker->BoundOptions.Add(Name);
			Choices.Add(FText::FromString(Name));
		}
		if (Choices.IsEmpty()) Choices.Add(FText::FromString(OKReaderT(TEXT("reader.page.maker_backdrop_empty"))));
		Picker->Choice->SetOptions(Choices);
		Picker->Choice->SetSelectedIndex(MakerBackgroundIndex);
		Picker->Choice->SetInteractable(MakerBackgroundFiles.IsEmpty() ?
			EDreamWidgetInteractableType::Disabled : EDreamWidgetInteractableType::Enabled);
	}
}

void UOKReaderScreen::ApplyMakerBackground()
{
	if (MakerBackdropRoot != UKKGameRoot::Get()->Root) RefreshMakerBackgroundFiles();
	for (int32 Index = 0; Index < 2; ++Index)
	{
		FMakerFrame& Frame = MakerFrames[Index];
		const FString File = Frame.bShow ? MakerFrameFile(Index) : FString();
		if (File == Frame.ShownFile) continue;
		if (auto* Plane = Frame.Plane.Get()) Plane->DestroyComponent();
		Frame.Plane.Reset();
		Frame.ShownFile = File;
		if (File.IsEmpty()) continue;
		auto* Plane = OKCardPreviewCapture::MakePicturePlane(MakerDisplayActor.Get(), OKCardPreviewCapture::ReadPicture(File), true);
		if (!Plane) continue;
		Plane->SetHiddenInSceneCapture(true);
		Plane->SetTranslucentSortPriority(Index == 0 ? -1000 : 1000);
		Frame.Plane = Plane;
	}
	const bool bUseImages = bMakerImageBackdrop && MakerBackgroundFiles.IsValidIndex(MakerBackgroundIndex);
	const bool bNeedsFill = MakerFrames[0].Plane.IsValid();
	FString Source;
	if (bMakerShowBackdrop)
	{
		if (bUseImages) Source = MakerBackgroundFiles[MakerBackgroundIndex];
		else if (!bMakerImageBackdrop || bNeedsFill) Source = TEXT("color:") + MakerBackdropColor.ToHex();
	}
	if (MakerBackdropSource == Source) return;
	MakerBackdropSource = Source;
	if (auto* Previous = MakerBackdropPlane.Get()) Previous->DestroyComponent();
	MakerBackdropPlane.Reset();
	if (Source.IsEmpty()) return;
	auto* Plane = OKCardPreviewCapture::MakePicturePlane(MakerDisplayActor.Get(), OKCardPreviewCapture::ReadPicture(Source), false);
	if (!Plane) return;
	Plane->SetHiddenInSceneCapture(true);
	MakerBackdropPlane = Plane;
	PlaceMakerBackground();
}

void UOKReaderScreen::PlaceMakerBackground()
{
	UProceduralMeshComponent* Plane = MakerBackdropPlane.Get();
	AKKPreviewActor* Preview = MakerDisplayActor.Get();
	if (!Preview || ((!Plane || !Plane->IsVisible()) && !MakerFrames[0].Plane.IsValid() && !MakerFrames[1].Plane.IsValid())) return;
	const APlayerController* Player = Preview->GetWorld()->GetFirstPlayerController();
	if (!Player || !Player->PlayerCameraManager) return;
	const FMinimalViewInfo& View = Player->PlayerCameraManager->GetCameraCacheView();
	int32 W = 0, H = 0;
	Player->GetViewportSize(W, H);
	if (W <= 0 || H <= 0) return;
	auto Place = [&](UProceduralMeshComponent* Picture, double Distance, bool bFrame)
	{
		if (!Picture || !Picture->IsVisible()) return;
		const double Width = View.ProjectionMode == ECameraProjectionMode::Orthographic ? View.OrthoWidth :
			2.0 * Distance * FMath::Tan(FMath::DegreesToRadians(View.FOV * .5));
		const double Height = Width * H / W;
		OKCardPreviewCapture::PlacePicturePlane(*Picture, View.Location, View.Rotation, Distance, Width, Height, bFrame);
	};
	Place(Plane, 10000.0, false);
	Place(MakerFrames[0].Plane.Get(), 5000.0, true);
	Place(MakerFrames[1].Plane.Get(), 15.0, true);
}

FString UOKReaderScreen::DescribeMakerPreview() const
{
	int32 Total[2] = {};
	int32 Visible[2] = {};
	if (const AKKPreviewActor* Preview = MakerDisplayActor.Get())
	{
		for (const FKKLoadedPart& Part : Preview->Parts)
		{
			if (Part.Role != TEXT("accessory") || !MakerAccessoryCategories.IsValidIndex(Part.SessionIndex)) continue;
			const int32 Group = MakerAccessoryCategories[Part.SessionIndex];
			if (Group < 0 || Group > 1 || !Part.Comp) continue;
			++Total[Group];
			if (Part.Comp->IsVisible()) ++Visible[Group];
		}
	}
	return FString::Printf(TEXT("accessories=%d/%d,%d/%d backdrop=%s visible=%d images=%d index=%d back_frame=%d:%d/%d front_frame=%d:%d/%d source=%s"),
		Visible[0], Total[0], Visible[1], Total[1], bMakerImageBackdrop ? TEXT("image") : TEXT("color"),
		MakerBackdropPlane.IsValid() && MakerBackdropPlane->IsVisible(), MakerBackgroundFiles.Num(),
		MakerBackgroundFiles.IsValidIndex(MakerBackgroundIndex) ? MakerBackgroundIndex : INDEX_NONE,
		MakerFrames[0].Plane.IsValid(), MakerFrames[0].Index + 1, MakerFrames[0].Files.Num(),
		MakerFrames[1].Plane.IsValid(), MakerFrames[1].Index + 1, MakerFrames[1].Files.Num(), *MakerBackdropSource);
}

namespace
{
	template<typename T, typename Restore>
	void RestoreHidden(TSet<TWeakObjectPtr<T>>& Hidden, Restore Show)
	{
		for (const TWeakObjectPtr<T>& Entry : Hidden)
		{
			if (T* Item = Entry.Get()) Show(Item);
		}
		Hidden.Reset();
	}

	void ShowAccessory(USceneComponent* Component) { Component->SetVisibility(true); }
	void ShowBackdrop(AActor* Backdrop) { Backdrop->SetActorHiddenInGame(false); }
}

void UOKReaderScreen::RestoreMakerPreviewDisplay()
{
	RestoreHidden(MakerHiddenAccessories, ShowAccessory);
	MakerAccessoryCategories.Reset();
	MakerAccessoryCard.Reset();
	MakerAccessoryOutfit = INDEX_NONE;
	MakerAccessoryLoad = INDEX_NONE;
	RestoreHidden(MakerHiddenBackdrops, ShowBackdrop);
	if (auto* Plane = MakerBackdropPlane.Get()) Plane->DestroyComponent();
	MakerBackdropPlane.Reset();
	MakerBackdropSource.Reset();
	for (FMakerFrame& Frame : MakerFrames)
	{
		if (auto* Plane = Frame.Plane.Get()) Plane->DestroyComponent();
		Frame.Plane.Reset();
		Frame.ShownFile.Reset();
	}
	MakerDisplayActor.Reset();
}

void UOKReaderScreen::ApplyMakerPreviewDisplay()
{
	MakerPreviewRefreshDelay = .25f;
	UOKCharacterController* Gallery = Controller.Get();
	AKKPreviewActor* Preview = Gallery ? Gallery->PreviewActor.Get() : nullptr;
	if (Preview != MakerDisplayActor.Get())
	{
		RestoreMakerPreviewDisplay();
		MakerDisplayActor = Preview;
	}
	if (!Preview) return;

	if (bMakerShowAccessoryMain && bMakerShowAccessorySub) RestoreHidden(MakerHiddenAccessories, ShowAccessory);
	else
	{
		if (Preview->Session.IsOpen() && !Gallery->bLoadInFlight && !Gallery->PreviewCardPath.IsEmpty() &&
			(MakerAccessoryCard != Gallery->PreviewCardPath || MakerAccessoryOutfit != Gallery->PreviewOutfitIndex ||
			 MakerAccessoryLoad != Gallery->LoadGeneration))
		{
			MakerAccessoryCard = Gallery->PreviewCardPath;
			MakerAccessoryOutfit = Gallery->PreviewOutfitIndex;
			MakerAccessoryLoad = Gallery->LoadGeneration;
			Preview->Session.PartAccessoryCategories(MakerAccessoryCard, MakerAccessoryOutfit, MakerAccessoryCategories);
		}
		TSet<FName> AccessoryTags;
		TSet<TWeakObjectPtr<USceneComponent>> Affected;
		auto Hide = [this, &Affected](USceneComponent* Component)
		{
			if (!Component) return;
			Affected.Add(Component);
			if (!Component->IsVisible()) return;
			MakerHiddenAccessories.Add(Component);
			Component->SetVisibility(false);
		};
		for (const FKKLoadedPart& Part : Preview->Parts)
		{
			if (Part.Role != TEXT("accessory") || !MakerAccessoryCategories.IsValidIndex(Part.SessionIndex)) continue;
			const int32 Group = MakerAccessoryCategories[Part.SessionIndex];
			if (!((Group == 0 && !bMakerShowAccessoryMain) || (Group == 1 && !bMakerShowAccessorySub))) continue;
			Hide(Part.Comp);
			AccessoryTags.Add(FName(*FString::Printf(TEXT("KKSessionPart_%d"), Part.SessionIndex)));
			AccessoryTags.Add(FName(*FString::Printf(TEXT("KKMorphPart_%d"), Part.SessionIndex)));
		}
		const TInlineComponentArray<UPrimitiveComponent*> PreviewComponents(Preview);
		for (UPrimitiveComponent* Component : PreviewComponents)
		{
			if (Component->ComponentTags.ContainsByPredicate([&](FName Tag) { return AccessoryTags.Contains(Tag); }))
				Hide(Component);
		}
		for (auto It = MakerHiddenAccessories.CreateIterator(); It; ++It)
		{
			if (Affected.Contains(*It)) continue;
			if (USceneComponent* Component = It->Get()) ShowAccessory(Component);
			It.RemoveCurrent();
		}
	}

	ApplyMakerBackground();
	const bool bHasPlane = MakerBackdropPlane.IsValid() && MakerBackdropPlane->IsVisible();
	if (bMakerShowBackdrop && !bHasPlane) RestoreHidden(MakerHiddenBackdrops, ShowBackdrop);
	else
	{
		for (TActorIterator<AActor> It(Preview->GetWorld()); It; ++It)
		{
			if (!It->ActorHasTag(TEXT("OKStudioBackdrop")) || It->IsHidden()) continue;
			MakerHiddenBackdrops.Add(*It);
			It->SetActorHiddenInGame(true);
		}
		for (auto It = MakerHiddenBackdrops.CreateIterator(); It; ++It)
		{
			if (!It->IsValid()) It.RemoveCurrent();
		}
	}
}
