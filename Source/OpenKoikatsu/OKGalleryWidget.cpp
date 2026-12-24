#include "OKGalleryWidget.h"
#include "OKHGShading.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/ScopeExit.h"
#include "OKBusyProgress.h"
#include "OKCardSelfCheck.h"
#include "OKReaderMods.h"
#include "OKReaderText.h"
#include "KKTextureLifetimeLog.h"
#include "OKHScene.h"
#include "OKComboBox.h"
#include "HAL/IConsoleManager.h"
#include "OKInteractionScene.h"
#include "OKPaintSprayer.h"
#include "OpenKoikatsuPlayerController.h"
#include "Components/CheckBox.h"
#include "OKCardRowButton.h"
#include "OKCardListView.h"
#include "OKShapeSlider.h"
#include "OKShapeDefaults.h"
#include "OKEditorLabelsZh.h"
#include "OKMotionComboBox.h"
#include "OKVideoMotionPanel.h"
#include "OKMotionLabelZh.h"
#include "Brushes/SlateColorBrush.h"
#include "KKPreviewActor.h"
#include "KKPreviewLiveFace.h"
#include "KKPreviewLiveBody.h"
#include "KKSpeech.h"
#include "KKPairedPlayback.h"
#include "KKRustExtract.h"
#include "KKSkeletalBuilder.h"
#include "KKAnimationCatalog.h"
#include "Async/Async.h"
#include "HAL/RunnableThread.h"
#include "Tasks/Task.h"
#include "Misc/FileHelper.h"
#include "KKShapeRows.h"
#include "OKReaderScreen.h"
#include "OKReaderUi.h"
#include "Kismet/GameplayStatics.h"
#include "KKCardReader.h"
#include "KKCardWriter.h"
#include "KKCardWorkspace.h"
#include "KKAnimatedPng.h"
#include "OKCardPreviewCapture.h"
#include "Components/ScaleBox.h"
#include "Components/ScaleBoxSlot.h"
#include "KKGameRoot.h"
#include "KKModIndex.h"
#include "Components/Button.h"
#include "Components/ButtonSlot.h"
#include "Components/ComboBoxString.h"
#include "Components/Slider.h"
#include "Components/EditableTextBox.h"
#include "Components/HorizontalBox.h"
#include "Components/HorizontalBoxSlot.h"
#include "Components/InvalidationBox.h"
#include "Components/Overlay.h"
#include "Components/OverlaySlot.h"
#include "Components/Image.h"
#include "Components/Border.h"
#include "Components/ScrollBox.h"
#include "Components/SizeBox.h"
#include "Components/SizeBoxSlot.h"
#include "Components/TextBlock.h"
#include "Components/VerticalBox.h"
#include "Components/VerticalBoxSlot.h"
#include "Engine/Texture2D.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "Misc/Paths.h"
#include "ShaderCompiler.h"
#include "HAL/FileManager.h"
#include "GameFramework/HUD.h"
#include "GameFramework/PlayerController.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Framework/Application/SlateApplication.h"
#include "Widgets/SViewport.h"
#include "Engine/World.h"
#include "UObject/UObjectIterator.h"
#include "TimerManager.h"
#include "HighResScreenshot.h"
#include "Components/PoseableMeshComponent.h"
#include "Camera/CameraActor.h"
#include "Engine/Engine.h"
#include "Modules/ModuleManager.h"
#include "Blueprint/WidgetTree.h"
#include "Serialization/JsonSerializer.h"
#include "Misc/Parse.h"
#include "Misc/CommandLine.h"
#include "Containers/Ticker.h"
#include "KKRuntimeMaterial.h"
#include "KKRuntimeSharedMaterial.h"

namespace
{
	TMap<FString,FString> StudioSourceLabels,StudioLabelKeys;
    bool GameSourceMatchesSex(const FString& Source,int32 Sex){
        FString Decoded=Source;for(const FString Prefix:{FString(TEXT("states:studio@")),FString(TEXT("states:controller@"))})if(Source.StartsWith(Prefix)){
            const FString Hex=Source.Mid(Prefix.Len());if(Hex.Len()%2!=0||Hex.Len()>65536)return false;TArray<uint8> Bytes;Bytes.SetNumZeroed(Hex.Len()/2+1);if(HexToBytes(Hex,Bytes.GetData())!=Hex.Len()/2)return false;Decoded=UTF8_TO_TCHAR(reinterpret_cast<const ANSICHAR*>(Bytes.GetData()));break;
        }
        return !Decoded.Contains(Sex==0?TEXT("h/anim/female/"):TEXT("h/anim/male/"));
    }
	FString GameSourceLabel(const FString& Source)
	{
		if(Source.StartsWith(TEXT("states:studio@"))) {
			if(const FString* Existing=StudioSourceLabels.Find(Source)) return *Existing;
			const FString Hex=Source.RightChop(14);TArray<uint8> Bytes;Bytes.SetNum(Hex.Len()/2);
			if(Hex.Len()%2==0&&HexToBytes(Hex,Bytes.GetData())==Bytes.Num()) {
				const FUTF8ToTCHAR Decoded(reinterpret_cast<const ANSICHAR*>(Bytes.GetData()),Bytes.Num());
				TArray<TSharedPtr<FJsonValue>> Values;
				if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(FString(Decoded.Length(),Decoded.Get())),Values)&&Values.Num()==4) {
					const FString Owner=Values[3]->AsString().IsEmpty()?Values[1]->AsString():Values[3]->AsString();
					const FString Base=OKReaderMsg(TEXT("reader.anim.src_studio"),OKReaderArgs(TEXT("owner"),Owner));FString Label=Base;int32 Suffix=2;
					while(StudioLabelKeys.Contains(Label)&&StudioLabelKeys[Label]!=Source) Label=Base+FString::Printf(TEXT(" (%d)"),Suffix++);
					StudioSourceLabels.Add(Source,Label);StudioLabelKeys.Add(Label,Source);return Label;
				}
			}
		}
		const FString Role=Source.Contains(TEXT("h/anim/male/"))?OKReaderT(TEXT("reader.anim.src_male")):(Source.Contains(TEXT("h/anim/female/"))?OKReaderT(TEXT("reader.anim.src_female")):FString());
		const FString Label=Role+(Source.StartsWith(TEXT("states:"))
			? OKReaderT(TEXT("reader.anim.src_controller")) + Source.RightChop(7) : Source);
		// Remembered both ways: GameSourceKey must never read the words back out of the label, or a
		// translated prefix would stop matching (Docs/READER_I18N.md「值不是那個字」).
		StudioLabelKeys.Add(Label,Source);
		return Label;
	}

	FString BaseMotionLabel()
	{
		return OKReaderT(TEXT("reader.anim.src_basic"));
	}

	FString GameSourceKey(const FString& Label)
	{
		if(const FString* Source=StudioLabelKeys.Find(Label)) return *Source;
		return Label;	// a source whose label is the path itself
	}

	// A language change throws the remembered labels away: they are in the old language.
	void ForgetGameSourceLabels()
	{
		StudioSourceLabels.Reset();StudioLabelKeys.Reset();
	}

	// Every row of the source list, written again in the language now chosen. A row is turned back into
	// its source through the map that made its label -- never by reading the words out of it. Row 0 has
	// no source of its own (基本動作), and the video row's source is the bundle prefix.
	void RelabelGameSources(UComboBoxString* Combo,TMap<FString,FString>* InteractionSources)
	{
		if(!Combo||Combo->GetOptionCount()==0)return;
		const int32 Row=FMath::Max(Combo->GetSelectedIndex(),0);
		TArray<FString> Sources;
		for(int32 I=0;I<Combo->GetOptionCount();++I)
		{
			const FString Option=Combo->GetOptionAtIndex(I);
			const FString* Found=StudioLabelKeys.Find(Option);
			Sources.Add(Found?*Found:(InteractionSources?InteractionSources->FindRef(Option):FString()));
		}
		ForgetGameSourceLabels();
		Combo->ClearOptions();
		if(InteractionSources)InteractionSources->Reset();
		for(const FString& Source:Sources)
		{
			const FString Label=Source.IsEmpty()?BaseMotionLabel()
				:(Source==TEXT("video:")?OKReaderT(TEXT("reader.anim.src_video")):GameSourceLabel(Source));
			Combo->AddOption(Label);
			if(InteractionSources&&!Source.IsEmpty())InteractionSources->Add(Label,Source);
		}
		Combo->SetSelectedIndex(FMath::Min(Row,Combo->GetOptionCount()-1));
	}

	UTexture2D* TextureFromPng(const TArray<uint8>& Png)
	{
		const TArray<uint8> Preview = UKKCardWorkspace::PngPreviewBytes(Png);
		if (Png.Num() < 16)
		{
			return nullptr;
		}
		IImageWrapperModule& Module = FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
		TSharedPtr<IImageWrapper> Wrapper = Module.CreateImageWrapper(EImageFormat::PNG);
		if (!Wrapper.IsValid() || !Wrapper->SetCompressed(Preview.GetData(), Preview.Num()))
		{
			return nullptr;
		}
		TArray<uint8> Raw;
		if (!Wrapper->GetRaw(ERGBFormat::BGRA, 8, Raw))
		{
			return nullptr;
		}
		UTexture2D* Tex = UTexture2D::CreateTransient(Wrapper->GetWidth(), Wrapper->GetHeight(), PF_B8G8R8A8);OKLogRuntimeTextureLife(TEXT("created(gallery-png)"),Tex,0);
		if (!Tex)
		{
			return nullptr;
		}
		void* Mip = Tex->GetPlatformData()->Mips[0].BulkData.Lock(LOCK_READ_WRITE);
		FMemory::Memcpy(Mip, Raw.GetData(), Raw.Num());
		Tex->GetPlatformData()->Mips[0].BulkData.Unlock();
		Tex->UpdateResource();
		return Tex;
	}

	FString KindName(EKKCardKind Kind)
	{
		switch (Kind)
		{
		case EKKCardKind::KKS: return TEXT("KKS");
		case EKKCardKind::KK: return TEXT("KK");
		case EKKCardKind::KKSP: return TEXT("KKSP");
		default: return TEXT("?");
		}
	}
}

// Remembers the word's id with the widget that shows it: these are built once here, so a language change
// has nothing to go on unless we keep the id (Docs/READER_I18N.md, the Refresh*Labels() family).
UTextBlock* UOKCharacterController::OKSay(UTextBlock* Which,const TCHAR* Id)
{
	if(!Which)return Which;
	Which->SetText(FText::FromString(OKReaderT(Id)));
	GalleryTexts.Add(TPair<FString,TWeakObjectPtr<UWidget>>(Id,Which));
	return Which;
}

void UOKCharacterController::OKTip(UWidget* Which,const TCHAR* Id)
{
	if(!Which)return;
	Which->SetToolTipText(FText::FromString(OKReaderT(Id)));
	GalleryTips.Add(TPair<FString,TWeakObjectPtr<UWidget>>(Id,Which));
}

void UOKCharacterController::RefreshGalleryLabels()
{
	RefreshReaderSwitch();
	for(const TPair<FString,TWeakObjectPtr<UWidget>>& Each:GalleryTexts)
		if(UTextBlock* Text=Cast<UTextBlock>(Each.Value.Get()))Text->SetText(FText::FromString(OKReaderT(*Each.Key)));
	for(const TPair<FString,TWeakObjectPtr<UWidget>>& Each:GalleryTips)
		if(UWidget* Which=Each.Value.Get())Which->SetToolTipText(FText::FromString(OKReaderT(*Each.Key)));
	for(UOKDrawerButton* Header:MotionDrawers)
		if(IsValid(Header)&&!Header->TitleId.IsEmpty())
		{
			Header->Title=OKReaderT(Header->TitleId);
			if(Header->Label)Header->Label->SetText(FText::FromString(Header->Title));
		}
	RefreshClothesStateLabels();
	// Two drop-downs whose options are words, added once when the panel was built: the whole list is made again
	// and the row that was chosen is chosen again (UComboBoxString cannot rename one option in place).
	auto Relist=[](UComboBoxString* Combo,std::initializer_list<const TCHAR*> Ids)
	{
		if(!Combo||Combo->GetOptionCount()==0)return;
		const int32 Row=FMath::Max(Combo->GetSelectedIndex(),0);
		Combo->ClearOptions();
		for(const TCHAR* Id:Ids)Combo->AddOption(OKReaderT(Id));
		Combo->SetSelectedIndex(FMath::Min(Row,Combo->GetOptionCount()-1));
	};
	Relist(PhysicsCombo,{TEXT("reader.phys.cloth_dynamicbone"),TEXT("reader.phys.cloth_physx"),TEXT("reader.phys.cloth_flex")});
	// A copy: ShowAnimationStatusId clears AnimationStatusId before it writes it, so a pointer into that same
	// string would be read after it was freed.
	// Two lines whose words carry a value or a mode: written again from what they stand for now.
	if(FaceFlattenLabel){IConsoleVariable* Strength=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.FaceFlatten"));OnFaceFlattenLabel(Strength?Strength->GetFloat():0.f);}
	if(EyeModeLabel){const TCHAR* Ids[]={TEXT("reader.face.eyes_forward"),TEXT("reader.face.eyes_mouse"),TEXT("reader.face.eyes_camera")};EyeModeLabel->SetText(FText::FromString(OKReaderT(Ids[FMath::Clamp(EyeMode,0,2)])));}
	if(!AnimationStatusId.IsEmpty()){const FString Keep=AnimationStatusId;ShowAnimationStatusId(*Keep);}
	if(VideoMotionPanel)VideoMotionPanel->RefreshLabels();
	Relist(GameSceneCombo,{TEXT("reader.anim.scene_by_source"),TEXT("reader.anim.scene_maker"),TEXT("reader.anim.scene_game"),TEXT("reader.anim.scene_h"),TEXT("reader.anim.scene_studio")});
	// The pregnancy page: the check box's own word, and a list whose rows are the preset names.
	RefreshPregnancyLabels();
	// The slider rows: the name in front of each and its 重置, in every panel that builds rows once.
	RefreshSliderLabels();
	// The hand combos' first row (跟隨動作) and every 手勢 N under it.
	RefreshHandControls();
	// The property page draws its own rows, its page counter and its status line from what is loaded.
	RefreshPropertyFixedLabels();
	if(PropertyRows)RebuildPropertyControls();
	// Every animation source carries a word in front of its own name, and the labels remembered against
	// their source paths are in the old language: each row is turned back into its source and written again.
	RelabelGameSources(GameSourceCombo,&InteractionMotionSources);
	// The clip list is made of those words too; it rebuilds itself from the open session.
	if(PreviewActor&&GameClipCombo)BuildAnimationLookup();
	// Every mouth pattern carries a word in front of its two morph names.
	RefreshMouthPatterns();
}

TSharedRef<SWidget> UOKGalleryWidget::RebuildWidget()
{
	if (!WidgetTree)
	{
		return Super::RebuildWidget();
	}

	RootBox = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(), TEXT("Root"));
    // The large reader control tree is static between input events. UMG
    // setters invalidate changed text, sliders, visibility and popup layout;
    // cache the remaining prepass/paint instead of traversing it every frame.
    auto* ControlsCache=WidgetTree->ConstructWidget<UInvalidationBox>(UInvalidationBox::StaticClass(),TEXT("ReaderControlsCache"));
    ControlsCache->SetCanCache(true);
    ControlsCache->SetVisibility(ESlateVisibility::SelfHitTestInvisible);
    ControlsCache->SetContent(RootBox);
	// Only the legacy controls collapse under DreamGUI. The switch keeps one viewport anchor in every set.
	auto* Layers = WidgetTree->ConstructWidget<UOverlay>();
	WidgetTree->RootWidget = Layers;
	Layers->SetVisibility(ESlateVisibility::SelfHitTestInvisible);
	auto* ModelSlot = Layers->AddChildToOverlay(ControlsCache);
	ModelSlot->SetHorizontalAlignment(HAlign_Fill);
	ModelSlot->SetVerticalAlignment(VAlign_Fill);
	RootBox->SetVisibility(ESlateVisibility::SelfHitTestInvisible);


	ShapePanel = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass(), TEXT("ShapeSize"));
	USizeBox* ShapeSize = ShapePanel;
	ShapeSize->SetWidthOverride(360.f);
	UBorder* ShapeBorder = WidgetTree->ConstructWidget<UBorder>(UBorder::StaticClass(), TEXT("ShapeBorder"));
	ShapeBorder->SetBrushColor(FLinearColor(0.12f, 0.16f, 0.18f, 0.92f));
	UVerticalBox* ShapeCol = WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(), TEXT("ShapeCol"));
	UTextBlock* ShapeTitle = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("ShapeTitle"));
	static_cast<UOKCharacterController*>(this)->OKSay(ShapeTitle,TEXT("reader.panel.shape_title"));
	// Body/face sliders and animation controls scroll independently on each side.
	MotionPanel = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass(), TEXT("MotionSize"));
	MotionPanel->SetWidthOverride(360.f);
	UBorder* MotionBorder = WidgetTree->ConstructWidget<UBorder>(UBorder::StaticClass(), TEXT("MotionBorder"));
	MotionBorder->SetBrushColor(FLinearColor::FromSRGBColor(FColor(24, 32, 42)));
	MotionBorder->SetPadding(FMargin(8.f));
	ShapeBorder->SetPadding(FMargin(8.f));
	UVerticalBox* MotionFrame = WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(), TEXT("MotionFrame"));
	UTextBlock* MotionTitle = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("MotionTitle"));
	static_cast<UOKCharacterController*>(this)->OKSay(MotionTitle,TEXT("reader.panel.motion_title"));
	MotionFrame->AddChildToVerticalBox(MotionTitle)->SetPadding(FMargin(0.f, 0.f, 0.f, 8.f));
	MotionTitle->SetVisibility(ESlateVisibility::Collapsed);	// the first drawer carries this title
	// Where what the reader has to say goes in the legacy UMG set: its own line at the top of this panel. Before this
	// it went to the engine's on-screen debug messages, painted across the model and the left column
	// (Docs/READER_WALKTHROUGH_FINDINGS_20261128.md UI-3). classic/swiss never came here -- they have the reader
	// screen's notice. The line stays until the next message; it is a status line, not a timed toast.
	LegacyNotice = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("LegacyNotice"));
	LegacyNotice->SetAutoWrapText(true);
	LegacyNotice->SetFont(FCoreStyle::GetDefaultFontStyle("Regular", 18));
	LegacyNotice->SetVisibility(ESlateVisibility::Collapsed);
	MotionFrame->AddChildToVerticalBox(LegacyNotice)->SetPadding(FMargin(0.f, 0.f, 0.f, 6.f));
	UScrollBox* MotionScroll = WidgetTree->ConstructWidget<UScrollBox>(UScrollBox::StaticClass(), TEXT("MotionScroll"));
	HandMotionScroll=MotionScroll;
	MotionScroll->SetAlwaysShowScrollbar(true);
	MotionScroll->SetScrollbarThickness(FVector2D(10.f, 10.f));
	UVerticalBox* MotionCol = WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(), TEXT("MotionCol"));
	MotionScroll->AddChild(MotionCol);
	// KK-style drawers: each category folds away under its title row. Only the most used two start open; the open
	// state is kept in GameUserSettings [OKGalleryDrawers], not in any save.
	MotionDrawers.Reset();
	auto AddDrawer=[&](const TCHAR* Key,const TCHAR* TitleId,bool bDefaultOpen,const TCHAR* TipId)
	{
		UOKDrawerButton* Header=WidgetTree->ConstructWidget<UOKDrawerButton>(UOKDrawerButton::StaticClass(),*FString::Printf(TEXT("Drawer%s"),Key));
		Header->Key=Key;Header->TitleId=TitleId;Header->Title=OKReaderT(TitleId);
		Header->Label=WidgetTree->ConstructWidget<UTextBlock>();
		Header->Label->SetFont(FCoreStyle::GetDefaultFontStyle("Bold",22));	// the column is scaled down (MotionContentScale)
		Header->Label->SetColorAndOpacity(FSlateColor(FLinearColor::White));
		if(UButtonSlot* LabelSlot=Cast<UButtonSlot>(Header->SetContent(Header->Label)))LabelSlot->SetHorizontalAlignment(HAlign_Left);
		FButtonStyle Style=Header->GetStyle();
		Style.Normal=FSlateColorBrush(FLinearColor::FromSRGBColor(FColor(44,58,74)));
		Style.Hovered=FSlateColorBrush(FLinearColor::FromSRGBColor(FColor(60,78,98)));
		Style.Pressed=FSlateColorBrush(FLinearColor::FromSRGBColor(FColor(32,42,54)));
		Header->SetStyle(Style);
		static_cast<UOKCharacterController*>(this)->OKTip(Header,TipId?TipId:TEXT("reader.panel.drawer_toggle"));
		Header->OnClicked.AddDynamic(Header,&UOKDrawerButton::Toggle);
		MotionCol->AddChildToVerticalBox(Header)->SetPadding(FMargin(0.f,4.f,0.f,2.f));
		UVerticalBox* Body=WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(),*FString::Printf(TEXT("Drawer%sBody"),Key));
		MotionCol->AddChildToVerticalBox(Body)->SetPadding(FMargin(4.f,2.f,0.f,6.f));
		Header->Body=Body;
		bool bOpen=bDefaultOpen;
		if(GConfig)GConfig->GetBool(TEXT("OKGalleryDrawers"),Key,bOpen,GGameUserSettingsIni);
		Header->SetOpen(bOpen,false);
		MotionDrawers.Add(Header);
		return Body;
	};
	UVerticalBox* ExpressionCol=AddDrawer(TEXT("Expression"),TEXT("reader.panel.drawer_expression"),true,TEXT("reader.panel.drawer_expression_tip"));
	UVerticalBox* LightingCol=AddDrawer(TEXT("Lighting"),TEXT("reader.panel.drawer_lighting"),false,nullptr);
	UVerticalBox* HandCol=AddDrawer(TEXT("Hands"),TEXT("reader.panel.drawer_hands"),false,nullptr);
	UVerticalBox* ClothesCol=AddDrawer(TEXT("Clothes"),TEXT("reader.panel.drawer_clothes"),false,TEXT("reader.panel.drawer_clothes_tip"));
	UVerticalBox* AnimationCol=AddDrawer(TEXT("Animation"),TEXT("reader.panel.drawer_animation"),true,nullptr);
	BuildLightingControls(LightingCol);
	MotionFrame->AddChildToVerticalBox(MotionScroll)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	MotionBorder->AddChild(MotionFrame);
	MotionContentScale=WidgetTree->ConstructWidget<UScaleBox>(UScaleBox::StaticClass(),TEXT("MotionContentScale"));
	MotionContentScale->SetStretch(EStretch::UserSpecified);
	auto* MotionScaleSlot=CastChecked<UScaleBoxSlot>(MotionContentScale->AddChild(MotionBorder));
	MotionScaleSlot->SetHorizontalAlignment(HAlign_Fill);
	MotionScaleSlot->SetVerticalAlignment(VAlign_Fill);
	MotionPanel->AddChild(MotionContentScale);
	UHorizontalBox* PoseNav = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(), TEXT("PoseNav"));
	auto StylePoseButton = [](UButton* Btn)
	{
		FButtonStyle Style = Btn->GetStyle();
		Style.Normal.TintColor = FSlateColor(FLinearColor(0.16f, 0.38f, 0.48f, 1.f));
		Style.Hovered.TintColor = FSlateColor(FLinearColor(0.24f, 0.52f, 0.62f, 1.f));
		Style.Pressed.TintColor = FSlateColor(FLinearColor(0.10f, 0.28f, 0.36f, 1.f));
		Btn->SetStyle(Style);
	};
	auto StyleMotionButton = [&](UButton* Btn)
	{
		FButtonStyle Style = Btn->GetStyle();
		Style.Normal = FSlateColorBrush(FLinearColor::FromSRGBColor(FColor(24, 82, 132)));
		Style.Hovered = FSlateColorBrush(FLinearColor::FromSRGBColor(FColor(30, 100, 158)));
		Style.Pressed = FSlateColorBrush(FLinearColor::FromSRGBColor(FColor(18, 60, 100)));
		Btn->SetStyle(Style);
		if (UTextBlock* Label = Cast<UTextBlock>(Btn->GetContent()))
		{
			Label->SetColorAndOpacity(FSlateColor(FLinearColor::White));
			FSlateFontInfo Font = Label->GetFont();
			Font.Size = 16;
			Label->SetFont(Font);
		}
	};
	UButton* BtnT = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("PoseT"));
	UButton* BtnW = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("PoseW"));
	UTextBlock* TxtT = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	UTextBlock* TxtW = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	static_cast<UOKCharacterController*>(this)->OKSay(TxtT,TEXT("reader.pose.t_pose"));
	static_cast<UOKCharacterController*>(this)->OKSay(TxtW,TEXT("reader.pose.walk"));
	TxtT->SetColorAndOpacity(FSlateColor(FLinearColor::White));
	TxtW->SetColorAndOpacity(FSlateColor(FLinearColor::White));
	BtnT->AddChild(TxtT);
	BtnW->AddChild(TxtW);
	StyleMotionButton(BtnT);
	StyleMotionButton(BtnW);
	BtnT->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnPoseTpose);
	BtnW->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnPoseWalk);
	UHorizontalBox* LoadNav = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(), TEXT("LoadNav"));
	ShapeLoadButton = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("ShapeLoad3D"));
	Load3DLabel = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("ShapeLoad3DText"));
	static_cast<UOKCharacterController*>(this)->OKSay(Load3DLabel,TEXT("reader.panel.load_3d"));
	Load3DLabel->SetColorAndOpacity(FSlateColor(FLinearColor::White));
	ShapeLoadButton->AddChild(Load3DLabel);
	StylePoseButton(ShapeLoadButton);

	auto* SwitchSize = WidgetTree->ConstructWidget<USizeBox>();
	// 230: at 190 the longest set name (瑞士人物編輯器, 16 pt) lost its last character under the arrow (2026-12-21).
	SwitchSize->SetWidthOverride(230.f);
	SwitchSize->SetHeightOverride(40.f);
	auto* SwitchSlot = Layers->AddChildToOverlay(SwitchSize);
	SwitchSlot->SetHorizontalAlignment(HAlign_Right);
	SwitchSlot->SetVerticalAlignment(VAlign_Top);
	SwitchSlot->SetPadding(FMargin(0,8,12,0));
	ReaderUiChoice = WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass(),TEXT("ReaderUiChoice"));
	SwitchSize->SetContent(ReaderUiChoice);
	ReaderUiChoice->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnReaderUiSelected);
	RefreshReaderSwitch();
	ShapeLoadButton->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnLoad3D);
	UButton* BackBtn = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("BackGallery"));
	UTextBlock* BackText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("BackGalleryText"));
	static_cast<UOKCharacterController*>(this)->OKSay(BackText,TEXT("reader.pose.back"));
	BackText->SetColorAndOpacity(FSlateColor(FLinearColor::White));
	BackBtn->AddChild(BackText);
	StylePoseButton(BackBtn);
	BackBtn->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnBackToGallery);
	USizeBox* BoxLoad = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass());
	USizeBox* BoxBack = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass());
	BoxLoad->SetHeightOverride(36.f);
	BoxBack->SetHeightOverride(36.f);
	BoxLoad->AddChild(ShapeLoadButton);
	BoxBack->AddChild(BackBtn);
	UHorizontalBoxSlot* SlotLoad = LoadNav->AddChildToHorizontalBox(BoxLoad);
	UHorizontalBoxSlot* SlotBack = LoadNav->AddChildToHorizontalBox(BoxBack);
	SlotLoad->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	SlotBack->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	SlotLoad->SetPadding(FMargin(4.f, 4.f));
	SlotBack->SetPadding(FMargin(4.f, 4.f));
	USizeBox* BoxT = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass());
	USizeBox* BoxW = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass());
	BoxT->SetHeightOverride(36.f);
	BoxW->SetHeightOverride(36.f);
	BoxT->AddChild(BtnT);
	BoxW->AddChild(BtnW);
	UHorizontalBoxSlot* SlotT = PoseNav->AddChildToHorizontalBox(BoxT);
	UHorizontalBoxSlot* SlotW = PoseNav->AddChildToHorizontalBox(BoxW);
	SlotT->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	SlotW->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	SlotT->SetPadding(FMargin(4.f, 4.f));
	SlotW->SetPadding(FMargin(4.f, 4.f));
	ShapeScroll = WidgetTree->ConstructWidget<UScrollBox>(UScrollBox::StaticClass(), TEXT("ShapeScroll"));
	ShapeScroll->SetAlwaysShowScrollbar(true);
	ShapeScroll->SetAlwaysShowScrollbarTrack(true);
	ShapeScroll->SetOrientation(EOrientation::Orient_Vertical);
	ShapeScroll->SetScrollbarThickness(FVector2D(10.f, 10.f));
	ShapeBox = WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(), TEXT("ShapeBox"));
	ShapeSliders.Reset();
 ShapeSeparators.Reset();
	const FLinearColor LineCol(0.25f, 0.72f, 0.92f, 0.85f);
	auto AddSep = [&]()
	{
		UBorder* Line = WidgetTree->ConstructWidget<UBorder>(UBorder::StaticClass());
		Line->SetBrushColor(LineCol);
		USizeBox* LineBox = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass());
		LineBox->SetHeightOverride(2.f);
		LineBox->AddChild(Line);
 ShapeSeparators.Add(LineBox);
		UVerticalBoxSlot* LSlot = ShapeBox->AddChildToVerticalBox(LineBox);
		LSlot->SetPadding(FMargin(0.f, 6.f, 0.f, 6.f));
	};
	auto AddSlider = [&](const TCHAR* Label, int32 Index, bool bBody)
	{
		UHorizontalBox* Row = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass());
		USizeBox* LabSize = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass());
		LabSize->SetWidthOverride(128.f);LabSize->SetMinDesiredHeight(36.f);
		UTextBlock* Lab = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
		Lab->SetText(FText::FromString(Label));
 Lab->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",14));Lab->SetAutoWrapText(true);Lab->SetWrapTextAt(128.f);
		Lab->SetColorAndOpacity(FSlateColor(FLinearColor::White));
		LabSize->AddChild(Lab);
		UOKShapeSlider* Slider = WidgetTree->ConstructWidget<UOKShapeSlider>(UOKShapeSlider::StaticClass());
		Slider->SetMinValue(-1.0f);
		Slider->SetMaxValue(2.0f);
		Slider->SetValue(0.5f);
		Slider->SetSliderBarColor(FLinearColor(0.35f, 0.85f, 0.9f));
		Slider->SetSliderHandleColor(FLinearColor(0.45f, 0.92f, 1.f));
		Slider->Index = Index;
		Slider->bBody = bBody;
		Slider->Owner = this;
		Slider->OnValueChanged.AddDynamic(Slider, &UOKShapeSlider::OnSliderMoved);
		USizeBox* ValSize = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass());
		// Wide enough for "-100" / "200" once typing allows the whole -1..2 range.
		ValSize->SetWidthOverride(56.f);
		ValSize->SetHeightOverride(22.f);
		UBorder* ValBorder = WidgetTree->ConstructWidget<UBorder>(UBorder::StaticClass());
		ValBorder->SetBrushColor(FLinearColor(0.08f, 0.22f, 0.38f, 1.f));
		ValBorder->SetPadding(FMargin(0.f));
		UWidget* Val = Slider->MakeValueField(WidgetTree, 14, 56.f);
		Slider->RefreshValueLabel();
		ValBorder->AddChild(Val);
		ValSize->AddChild(ValBorder);
		Row->AddChild(LabSize);
		UHorizontalBoxSlot* SSlot = Row->AddChildToHorizontalBox(Slider);
		SSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
		SSlot->SetVerticalAlignment(VAlign_Center);
		SSlot->SetPadding(FMargin(4.f, 2.f, 6.f, 2.f));
		UHorizontalBoxSlot* VSlot = Row->AddChildToHorizontalBox(ValSize);
		VSlot->SetVerticalAlignment(VAlign_Center);
		VSlot->SetPadding(FMargin(0.f, 2.f, 4.f, 2.f));
		UButton* Reset = WidgetTree->ConstructWidget<UButton>();
		UTextBlock* ResetLabel = WidgetTree->ConstructWidget<UTextBlock>();
		static_cast<UOKCharacterController*>(this)->OKSay(ResetLabel,TEXT("reader.shape.reset_one"));
		ResetLabel->SetFont(FCoreStyle::GetDefaultFontStyle("Regular", 12));
		ResetLabel->SetColorAndOpacity(FSlateColor(FLinearColor::White));
		Reset->SetContent(ResetLabel);
		StylePoseButton(Reset);
		static_cast<UOKCharacterController*>(this)->OKTip(Reset,TEXT("reader.shape.reset_one_tip"));
		Reset->OnClicked.AddDynamic(Slider, &UOKShapeSlider::OnResetClicked);
		UHorizontalBoxSlot* ResetSlot = Row->AddChildToHorizontalBox(Reset);
		ResetSlot->SetVerticalAlignment(VAlign_Center);
		ResetSlot->SetPadding(FMargin(0.f, 2.f, 0.f, 2.f));
		ShapeBox->AddChild(Row);
		ShapeSliders.Add(Slider);
	};
	for (const FKKShapeRow& R : KKShapeRows())
	{
		AddSlider(R.Label, R.Index, R.bBody);
		if (R.bSep)
		{
			AddSep();
		}
	}
	BuildBoneControls();
	ShapeScroll->AddChild(ShapeBox);
	UButton* ResetAll = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("ResetAllShapes"));
	UTextBlock* ResetAllLabel = WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(ResetAllLabel,TEXT("reader.shape.reset_all"));
	ResetAllLabel->SetColorAndOpacity(FSlateColor(FLinearColor::White));
	ResetAll->SetContent(ResetAllLabel);
	StylePoseButton(ResetAll);
	static_cast<UOKCharacterController*>(this)->OKTip(ResetAll,TEXT("reader.shape.reset_all_tip"));
	ResetAll->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnResetAllShapes);
	ShapeCol->AddChildToVerticalBox(ResetAll)->SetPadding(FMargin(0.f, 0.f, 0.f, 4.f));
	ShapeCol->AddChild(LoadNav);
	UButton* InteractionButton=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("EditorInteraction"));
	UTextBlock* InteractionLabel=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(InteractionLabel,TEXT("reader.editor.enter_interaction"));InteractionButton->SetContent(InteractionLabel);StylePoseButton(InteractionButton);
	static_cast<UOKCharacterController*>(this)->OKTip(InteractionButton,TEXT("reader.editor.enter_interaction_tip"));
	InteractionButton->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnEnterInteraction);ShapeCol->AddChild(InteractionButton);
	UButton* StudioButton=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("EditorStudio"));
	UTextBlock* StudioLabel=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(StudioLabel,TEXT("reader.editor.enter_studio"));StudioButton->SetContent(StudioLabel);StylePoseButton(StudioButton);
	static_cast<UOKCharacterController*>(this)->OKTip(StudioButton,TEXT("reader.editor.enter_studio_tip"));
	StudioButton->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnEnterOkStudio);ShapeCol->AddChild(StudioButton);
	UButton* TimelineButton=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("EditorStudioTimeline"));
	UTextBlock* TimelineLabel=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(TimelineLabel,TEXT("reader.editor.timeline"));TimelineButton->SetContent(TimelineLabel);StylePoseButton(TimelineButton);
	static_cast<UOKCharacterController*>(this)->OKTip(TimelineButton,TEXT("reader.editor.timeline_tip"));
	TimelineButton->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnEnterOkStudioTimeline);ShapeCol->AddChild(TimelineButton);
	UButton* ModelApngSave=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("ModelApngSave"));
	UTextBlock* ModelApngLabel=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(ModelApngLabel,TEXT("reader.editor.save_as"));
	ModelApngSave->AddChild(ModelApngLabel);StylePoseButton(ModelApngSave);
	static_cast<UOKCharacterController*>(this)->OKTip(ModelApngSave,TEXT("reader.editor.save_as_tip"));
	ModelApngSave->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnSaveApng);
	ShapeCol->AddChild(ModelApngSave);
	UButton* KksSave=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("EditorSaveKks"));
	UTextBlock* KksSaveLabel=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(KksSaveLabel,TEXT("reader.editor.save_kks"));KksSave->SetContent(KksSaveLabel);StylePoseButton(KksSave);
	static_cast<UOKCharacterController*>(this)->OKTip(KksSave,TEXT("reader.editor.save_kks_tip"));
	KksSave->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnSaveKks);
	ShapeCol->AddChild(KksSave);
	UButton* SaveFolder=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("EditorOpenSaveFolder"));
	UTextBlock* SaveFolderLabel=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(SaveFolderLabel,TEXT("reader.editor.open_save_folder"));SaveFolder->SetContent(SaveFolderLabel);StylePoseButton(SaveFolder);
	SaveFolder->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnOpenCardSaveFolder);
	ShapeCol->AddChild(SaveFolder);
	OutfitCombo = WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass(), TEXT("OutfitCombo"));
	OutfitCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnOutfitSelected);
	USizeBox* OutfitBox = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass(), TEXT("OutfitBox"));
	OutfitBox->SetWidthOverride(180.f);
	OutfitBox->SetHeightOverride(32.f);
	OutfitBox->AddChild(OutfitCombo);
	ShapeCol->AddChild(OutfitBox);
	// Physics of her skirts, sleeves and drapes (ok.ClothPx / ok.ClothSolver).
	PhysicsCombo = WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass(), TEXT("PhysicsCombo"));
	PhysicsCombo->AddOption(OKReaderT(TEXT("reader.phys.cloth_dynamicbone")));
	PhysicsCombo->AddOption(OKReaderT(TEXT("reader.phys.cloth_physx")));
	PhysicsCombo->AddOption(OKReaderT(TEXT("reader.phys.cloth_flex")));
	{
		const IConsoleVariable* Px = IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothPx"));
		const IConsoleVariable* Solver = IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothSolver"));
		const int32 Current = (!Px || Px->GetInt() == 0) ? 0 : (Solver && Solver->GetInt() == 1 ? 2 : 1);
		PhysicsCombo->SetSelectedIndex(Current);
	}
	static_cast<UOKCharacterController*>(this)->OKTip(PhysicsCombo,TEXT("reader.phys.cloth_tip"));
	PhysicsCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnPhysicsSelected);
	USizeBox* PhysicsBox = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass(), TEXT("PhysicsBox"));
	PhysicsBox->SetWidthOverride(180.f);
	PhysicsBox->SetHeightOverride(32.f);
	PhysicsBox->AddChild(PhysicsCombo);
	ShapeCol->AddChild(PhysicsBox);
	auto* HandsButton=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("EditorHands"));auto* HandsLabel=WidgetTree->ConstructWidget<UTextBlock>();static_cast<UOKCharacterController*>(this)->OKSay(HandsLabel,TEXT("reader.editor.hands"));HandsButton->SetContent(HandsLabel);StylePoseButton(HandsButton);HandsButton->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnOpenHandControls);ShapeCol->AddChild(HandsButton);
	HandCombos.Reset();
	HandBlendSliders.Reset();
	for (int32 Side = 0; Side < 2; ++Side)
	{
		UTextBlock* Label = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
		static_cast<UOKCharacterController*>(this)->OKSay(Label,Side == 0 ? TEXT("reader.hand.ab_left") : TEXT("reader.hand.ab_right"));
		HandCol->AddChild(Label);
		UHorizontalBox* Row = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass());
		for (int32 End = 0; End < 2; ++End)
		{
			UComboBoxString* Combo = WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass());
			Row->AddChildToHorizontalBox(Combo)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
			HandCombos.Add(Combo);
		}
		HandCol->AddChild(Row);
		USlider* Blend = WidgetTree->ConstructWidget<USlider>(USlider::StaticClass());
		Blend->SetMinValue(0.f); Blend->SetMaxValue(1.f); Blend->SetValue(SelectedHandBlend[Side]);
		static_cast<UOKCharacterController*>(this)->OKTip(Blend,TEXT("reader.hand.blend_tip"));
		HandCol->AddChild(Blend); HandBlendSliders.Add(Blend);
	}
	HandCombos[0]->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnLeftHandA);
	HandCombos[1]->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnLeftHandB);
	HandCombos[2]->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnRightHandA);
	HandCombos[3]->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnRightHandB);
	HandBlendSliders[0]->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnLeftHandBlend);
	HandBlendSliders[1]->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnRightHandBlend);
	for (int32 Side = 0; Side < 2; ++Side)
	{
		auto* Reset = WidgetTree->ConstructWidget<UButton>();
		auto* Label = WidgetTree->ConstructWidget<UTextBlock>();
		static_cast<UOKCharacterController*>(this)->OKSay(Label,Side == 0 ? TEXT("reader.hand.follow_left") : TEXT("reader.hand.follow_right"));
		Label->SetAutoWrapText(true);
		Reset->SetContent(Label);
		StylePoseButton(Reset);
		HandCol->AddChild(Reset);
		if (Side == 0) Reset->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnResetLeftHand);
		else Reset->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnResetRightHand);
	}
	RefreshHandControls();
	AnimationCol->AddChild(PoseNav);
	{
		UTextBlock* ClothesTitle = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("ClothesStateTitle"));
		static_cast<UOKCharacterController*>(this)->OKSay(ClothesTitle,TEXT("reader.clothes.state_title"));
		ClothesTitle->SetColorAndOpacity(FSlateColor(FLinearColor::White));
		ClothesTitle->SetAutoWrapText(true);
		static_cast<UOKCharacterController*>(this)->OKTip(ClothesTitle,TEXT("reader.panel.drawer_clothes_tip"));
		UHorizontalBox* Bulk = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(), TEXT("ClothesBulk"));
		// The three bulk buttons and the nine slots: ids, resolved when the row is drawn and again on a language change.
		const TCHAR* BulkLabelIds[] = {TEXT("reader.clothes.bulk_on"), TEXT("reader.clothes.bulk_half"), TEXT("reader.clothes.bulk_off")};
		const int32 BulkKinds[] = {100, 101, 102};
		ClothesStateButtons.Reset();
		ClothesStateLabels.Reset();
		for (int32 Index = 0; Index < 3; ++Index)
		{
			UOKClothesStateButton* Button = WidgetTree->ConstructWidget<UOKClothesStateButton>(UOKClothesStateButton::StaticClass());
			Button->Kind = BulkKinds[Index];
			Button->Owner = this;
			Button->OnClicked.AddDynamic(Button, &UOKClothesStateButton::HandleClick);
			UTextBlock* Label = WidgetTree->ConstructWidget<UTextBlock>();
			OKSay(Label,BulkLabelIds[Index]);
			Label->SetColorAndOpacity(FSlateColor(FLinearColor::White));
			Button->AddChild(Label);
			StyleMotionButton(Button);
			Bulk->AddChildToHorizontalBox(Button)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
			ClothesStateButtons.Add(Button);
		}
		ClothesCol->AddChild(Bulk);
		const TCHAR* SlotNameIds[] = {TEXT("reader.clothes.slot_top"), TEXT("reader.clothes.slot_bottom"), TEXT("reader.clothes.slot_bra"), TEXT("reader.clothes.slot_pants"), TEXT("reader.clothes.slot_gloves"), TEXT("reader.clothes.slot_panst"), TEXT("reader.clothes.slot_socks"), TEXT("reader.clothes.slot_inner_shoes"), TEXT("reader.clothes.slot_outer_shoes")};
		for (int32 Kind = 0; Kind < 9; ++Kind)
		{
			UOKClothesStateButton* Button = WidgetTree->ConstructWidget<UOKClothesStateButton>(UOKClothesStateButton::StaticClass(), *FString::Printf(TEXT("ClothesState%d"), Kind));
			Button->Kind = Kind;
			Button->Owner = this;
			Button->OnClicked.AddDynamic(Button, &UOKClothesStateButton::HandleClick);
			Button->SetToolTipText(FText::FromString(OKReaderMsg(TEXT("reader.clothes.state_tip"),OKReaderArgs(TEXT("slot"),OKReaderT(SlotNameIds[Kind])))));
			UTextBlock* Label = WidgetTree->ConstructWidget<UTextBlock>();
			Label->SetColorAndOpacity(FSlateColor(FLinearColor::White));
			Button->AddChild(Label);
			StyleMotionButton(Button);
			ClothesStateLabels.Add(Label);
			ClothesStateButtons.Add(Button);
			ClothesCol->AddChild(Button);
		}
		RefreshClothesStateLabels();
	}
	// Retain source controls only for internal synchronization and diagnostic
	// commands. They are not attached to the editor's visible control tree.
	GameSourceCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("GameSourceCombo"));
	GameSourceCombo->AddOption(OKReaderT(TEXT("reader.anim.basic")));
	GameSourceCombo->SetSelectedIndex(0);
	GameSourceCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnGameSourceSelected);
	GameSourceCombo->SetVisibility(ESlateVisibility::Collapsed);
	GameClipCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("GameClipCombo"));
	GameClipCombo->AddOption(OKReaderT(TEXT("reader.anim.choose_game_motion")));
	GameClipCombo->SetSelectedIndex(0);
	static_cast<UOKCharacterController*>(this)->OKTip(GameClipCombo,TEXT("reader.anim.clip_tip"));
	GameClipCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnGameClipSelected);
	AnimationCol->AddChild(GameClipCombo);
	AnimationStatus=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(),TEXT("AnimationStatus"));
	AnimationStatus->SetAutoWrapText(true);AnimationCol->AddChild(AnimationStatus);
	ShowAnimationStatusId(TEXT("reader.anim.pick_above"));
	// User video motions: own searchable list, import and delete (the built-in list above stays native-only).
	VideoMotionPanel=NewObject<UOKVideoMotionPanel>(this);
	VideoMotionPanel->Build(WidgetTree,AnimationCol,static_cast<UOKCharacterController*>(this));
	StudioCategoryCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("StudioCategoryCombo"));
	StudioCategoryCombo->AddOption(OKReaderT(TEXT("reader.anim.studio_category")));
	StudioCategoryCombo->SetSelectedIndex(0);
	StudioCategoryCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnStudioCategorySelected);
	AnimationCol->AddChild(StudioCategoryCombo);
	StudioMotionCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("StudioMotionCombo"));
	StudioMotionCombo->AddOption(OKReaderT(TEXT("reader.anim.choose_studio_motion")));
	StudioMotionCombo->SetSelectedIndex(0);
	StudioMotionCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnStudioMotionSelected);
	AnimationCol->AddChild(StudioMotionCombo);
	GameSceneCombo = WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(), TEXT("GameSceneCombo"));
	GameSceneCombo->AddOption(OKReaderT(TEXT("reader.anim.scene_by_source")));
	GameSceneCombo->AddOption(OKReaderT(TEXT("reader.anim.scene_maker")));
	GameSceneCombo->AddOption(OKReaderT(TEXT("reader.anim.scene_game")));
	GameSceneCombo->AddOption(OKReaderT(TEXT("reader.anim.scene_h")));
	GameSceneCombo->AddOption(OKReaderT(TEXT("reader.anim.scene_studio")));
	GameSceneCombo->SetSelectedIndex(0);
	GameSceneCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnGameSceneSelected);
	AnimationCol->AddChild(GameSceneCombo);
	GameSourceInput = WidgetTree->ConstructWidget<UEditableTextBox>(UEditableTextBox::StaticClass(), TEXT("GameSourceInput"));
	GameSourceInput->SetHintText(FText::FromString(OKReaderT(TEXT("reader.anim.bundle_hint"))));
	GameSourceInput->SetVisibility(ESlateVisibility::Collapsed);
    auto PlaybackButton=[&](const TCHAR* Name,const TCHAR* LabelId){UButton* B=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),Name);UTextBlock* T=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(T,LabelId);B->AddChild(T);StyleMotionButton(B);AnimationCol->AddChild(B);return B;};
    PlaybackButton(TEXT("PausePlayback"),TEXT("reader.pose.pause"))->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPausePlayback);
    PlaybackButton(TEXT("ReplayPlayback"),TEXT("reader.pose.replay"))->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnReplayPlayback);
    UTextBlock* PartnerMaleText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(PartnerMaleText,TEXT("reader.pair.male_row"));PartnerMaleText->SetColorAndOpacity(FSlateColor(FLinearColor::White));AnimationCol->AddChild(PartnerMaleText);
    PartnerMaleCombo=WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(),TEXT("PartnerMale"));PartnerMaleCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_male")));PartnerMaleCombo->SetSelectedIndex(0);static_cast<UOKCharacterController*>(this)->OKTip(PartnerMaleCombo,TEXT("reader.pair.male_combo_tip2"));PartnerMaleCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPartnerMaleSelected);AnimationCol->AddChild(PartnerMaleCombo);
    PartnerMaleList=WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(),TEXT("PartnerMaleList"));AnimationCol->AddChild(PartnerMaleList);
    PlaybackButton(TEXT("LoadPartner"),TEXT("reader.pair.load_partner"))->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnLoadPartner);
    PairStatus=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(),TEXT("PairStatus"));PairStatus->SetAutoWrapText(true);PairStatus->SetColorAndOpacity(FSlateColor(FLinearColor(1.f,.92f,.45f)));static_cast<UOKCharacterController*>(this)->OKSay(PairStatus,TEXT("reader.pair.pick_male_first"));AnimationCol->AddChild(PairStatus);
    UTextBlock* PairPoseText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(PairPoseText,TEXT("reader.pair.pose_row"));PairPoseText->SetColorAndOpacity(FSlateColor(FLinearColor::White));AnimationCol->AddChild(PairPoseText);
    PairPreparationStatus=WidgetTree->ConstructWidget<UTextBlock>();PairPreparationStatus->SetAutoWrapText(true);AnimationCol->AddChild(PairPreparationStatus);
    PairCategoryCombo=WidgetTree->ConstructWidget<UOKComboBoxString>();PairCategoryCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPairCategorySelected);AnimationCol->AddChild(PairCategoryCombo);
    PairCombo=WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(),TEXT("NativePair"));PairCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_pose")));PairCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPairSelected);AnimationCol->AddChild(PairCombo);
    UHorizontalBox* PairPoseNav=WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(),TEXT("PairPoseNav"));
    UButton* PairPrev=PlaybackButton(TEXT("PairPosePrev"),TEXT("reader.pair.pose_prev"));PairPrev->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPairPosePrev);
    UButton* PairNext=PlaybackButton(TEXT("PairPoseNext"),TEXT("reader.pair.pose_next"));PairNext->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPairPoseNext);
    AnimationCol->RemoveChild(PairPrev);AnimationCol->RemoveChild(PairNext);PairPoseNav->AddChild(PairPrev);PairPoseNav->AddChild(PairNext);AnimationCol->AddChild(PairPoseNav);
    UTextBlock* PairPhaseText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(PairPhaseText,TEXT("reader.pair.phase_row"));AnimationCol->AddChild(PairPhaseText);
    PairStateCombo=WidgetTree->ConstructWidget<UOKMotionComboBox>(UOKMotionComboBox::StaticClass(),TEXT("NativePairState"));PairStateCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_stage")));PairStateCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPairStateSelected);AnimationCol->AddChild(PairStateCombo);
    UTextBlock* PairSpeedText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(PairSpeedText,TEXT("reader.pair.speed_row"));AnimationCol->AddChild(PairSpeedText);
    PairSpeedSlider=WidgetTree->ConstructWidget<USlider>(USlider::StaticClass(),TEXT("PairSpeed"));PairSpeedSlider->SetValue(.25f);PairSpeedSlider->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPairSpeed);AnimationCol->AddChild(PairSpeedSlider);
    {UTextBlock* PhysicsText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(PhysicsText,TEXT("reader.phys.backend_row"));AnimationCol->AddChild(PhysicsText);
     PhysicsBackendCombo=WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass(),TEXT("PhysicsBackend"));ApplyStartupPhysicsBackend();FillPhysicsBackendCombo();PhysicsBackendCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPhysicsBackendSelected);AnimationCol->AddChild(PhysicsBackendCombo);
     UTextBlock* SoftText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(SoftText,TEXT("reader.phys.hardness"));AnimationCol->AddChild(SoftText);
     PhysicsSoftnessSlider=WidgetTree->ConstructWidget<USlider>(USlider::StaticClass(),TEXT("PhysicsSoftness"));if(IConsoleVariable* Soft=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Hardness"))){PhysicsSoftnessSlider->SetMinValue(1.f);PhysicsSoftnessSlider->SetMaxValue(10.f);PhysicsSoftnessSlider->SetStepSize(1.f);PhysicsSoftnessSlider->SetValue(Soft->GetFloat());}PhysicsSoftnessSlider->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPhysicsSoftness);AnimationCol->AddChild(PhysicsSoftnessSlider);
     UTextBlock* WeightText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(WeightText,TEXT("reader.phys.weight"));AnimationCol->AddChild(WeightText);
     PhysicsWeightSlider=WidgetTree->ConstructWidget<USlider>(USlider::StaticClass(),TEXT("PhysicsWeight"));if(IConsoleVariable* W=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.Weight"))){PhysicsWeightSlider->SetMinValue(1.f);PhysicsWeightSlider->SetMaxValue(10.f);PhysicsWeightSlider->SetStepSize(1.f);PhysicsWeightSlider->SetValue(W->GetFloat());}PhysicsWeightSlider->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPhysicsWeight);AnimationCol->AddChild(PhysicsWeightSlider);
     UTextBlock* TailText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());static_cast<UOKCharacterController*>(this)->OKSay(TailText,TEXT("reader.phys.tail"));AnimationCol->AddChild(TailText);
     PhysicsTailSlider=WidgetTree->ConstructWidget<USlider>(USlider::StaticClass(),TEXT("PhysicsTail"));if(IConsoleVariable* Tail=IConsoleManager::Get().FindConsoleVariable(TEXT("OKPhysXSecondary.TailBounce"))){PhysicsTailSlider->SetMinValue(0.f);PhysicsTailSlider->SetMaxValue(2.f);PhysicsTailSlider->SetStepSize(.1f);PhysicsTailSlider->SetValue(Tail->GetFloat());}PhysicsTailSlider->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPhysicsTail);AnimationCol->AddChild(PhysicsTailSlider);}
    PlaybackButton(TEXT("StopPair"),TEXT("reader.pair.stop"))->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnStopPair);
    PenisCheck=WidgetTree->ConstructWidget<UCheckBox>(UCheckBox::StaticClass(),TEXT("PenisVisible"));
    {UTextBlock* PenisLabel=WidgetTree->ConstructWidget<UTextBlock>();static_cast<UOKCharacterController*>(this)->OKSay(PenisLabel,TEXT("reader.pair.penis_visible"));PenisCheck->SetContent(PenisLabel);PenisCheck->SetIsChecked(false);static_cast<UOKCharacterController*>(this)->OKTip(PenisCheck,TEXT("reader.pair.penis_visible_tip"));PenisCheck->OnCheckStateChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnPenisVisible);AnimationCol->AddChild(PenisCheck);}

	GameAnimationParameters=WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(),TEXT("GameAnimationParameters"));
	AnimationCol->AddChild(GameAnimationParameters);
	BuildAppearanceControls(ShapeCol);
	ShapeCol->AddChild(ShapeTitle);
 ShapeCol->AddChild(BoneCategoryCombo);
 ShapeCol->AddChild(BoneAxesCheck);
	UVerticalBoxSlot* ScrollSlot = ShapeCol->AddChildToVerticalBox(ShapeScroll);
	ScrollSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	ShapeBorder->AddChild(ShapeCol);
	UVerticalBox* EditorColumn=WidgetTree->ConstructWidget<UVerticalBox>();
 BuildEditorDisplayControls(EditorColumn);
 EditorContentScale=WidgetTree->ConstructWidget<UScaleBox>(UScaleBox::StaticClass(),TEXT("EditorContentScale"));
 EditorContentScale->SetStretch(EStretch::UserSpecified);
 EditorColumn->AddChildToVerticalBox(ShapeBorder)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
 auto* EditorScaleSlot=CastChecked<UScaleBoxSlot>(EditorContentScale->AddChild(EditorColumn));
 EditorScaleSlot->SetHorizontalAlignment(HAlign_Fill);
 EditorScaleSlot->SetVerticalAlignment(VAlign_Fill);
 ShapeSize->AddChild(EditorContentScale);
 ApplyEditorDisplaySettings();

	CardListView = WidgetTree->ConstructWidget<UOKCardListView>(UOKCardListView::StaticClass(), TEXT("CardListView"));

	CardCol = WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(), TEXT("Left"));
	UVerticalBox* Left = CardCol;
	CardSourceCombo=WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass(),TEXT("CardSource"));
	// Added in ECardSource order; RefreshCardSourceLabels writes them again when the language changes.
	for(const TCHAR* Id:{TEXT("reader.cards.source_apng"),TEXT("reader.cards.source_street"),TEXT("reader.cards.source_game")})CardSourceCombo->AddOption(OKReaderT(Id));
	Left->AddChild(CardSourceCombo);
	CardSourceCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnCardSourceChanged);
	CardDirectoryInput = WidgetTree->ConstructWidget<UEditableTextBox>(UEditableTextBox::StaticClass(), TEXT("CardDirectory"));
	CardDirectoryInput->SetHintText(FText::FromString(OKReaderT(TEXT("reader.cards.apng_folder_hint"))));
	CardDirectoryInput->SetText(FText::FromString(GetDefault<UKKCardWorkspace>()->ApngCardDirectory.IsEmpty()?GetDefault<UKKCardWorkspace>()->CardDirectory:GetDefault<UKKCardWorkspace>()->ApngCardDirectory));
	UButton* OpenCards = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("OpenCardFolder"));
	OpenCardsText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	OpenCardsText->SetText(FText::FromString(OKReaderT(TEXT("reader.cards.load_apng_folder")))); OpenCards->AddChild(OpenCardsText);
	OpenCards->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnOpenCardFolder);
	UButton* GameCards = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("UseGameCards"));
	GameCardsText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	GameCardsText->SetText(FText::FromString(OKReaderT(TEXT("reader.cards.use_game_folder")))); GameCards->AddChild(GameCardsText);
	GameCards->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnUseGameCards);
	Left->AddChild(CardDirectoryInput); Left->AddChild(OpenCards); Left->AddChild(GameCards);
	CardCountLabel = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("CardCount"));
	Left->AddChild(CardCountLabel);
	Left->AddChildToVerticalBox(CardListView)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));

	InspectCol = WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(), TEXT("Right"));
	// Navigation remains outside the inspector's scrolling details.
	UVerticalBox* Right = WidgetTree->ConstructWidget<UVerticalBox>(UVerticalBox::StaticClass(),TEXT("InspectorDetails"));
	PreviewImage = WidgetTree->ConstructWidget<UImage>(UImage::StaticClass(), TEXT("Preview"));
	PreviewImage->SetVisibility(ESlateVisibility::HitTestInvisible);
	InspectorText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("Inspector"));
	InspectorText->SetAutoWrapText(true);
	NicknameBox = WidgetTree->ConstructWidget<UEditableTextBox>(UEditableTextBox::StaticClass(), TEXT("Nick"));
	UButton* Save = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("Save"));
	UTextBlock* SaveText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("SaveText"));
	static_cast<UOKCharacterController*>(this)->OKSay(SaveText,TEXT("reader.editor.save_new_card"));
	Save->AddChild(SaveText);
	Save->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnSave);
	UButton* Load3D = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("Load3D"));
	UTextBlock* Load3DText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("Load3DText"));
	static_cast<UOKCharacterController*>(this)->OKSay(Load3DText,TEXT("reader.editor.load_3d_editor"));
	static_cast<UOKCharacterController*>(this)->OKTip(Load3D,TEXT("reader.editor.load_3d_editor_tip"));
	Load3D->AddChild(Load3DText);
	Load3D->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnLoad3D);
	Load3DButton = Load3D;
	OutfitNav = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(), TEXT("OutfitNav"));
	UButton* OutfitPrev = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("OutfitPrev"));
	UButton* OutfitNext = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("OutfitNext"));
	UTextBlock* OutfitPrevText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("OutfitPrevT"));
	UTextBlock* OutfitNextText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("OutfitNextT"));
	OutfitPrevText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.outfit_prev"))));
	OutfitNextText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.outfit_next"))));
	OutfitPrev->AddChild(OutfitPrevText);
	OutfitNext->AddChild(OutfitNextText);
	OutfitPrevLabel = OutfitPrevText; OutfitNextLabel = OutfitNextText;
	OutfitPrev->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnOutfitPrev);
	OutfitNext->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnOutfitNext);
	OutfitLabel = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(), TEXT("OutfitLabel"));
	OutfitLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.load.outfit_none"))));
	OutfitNav->AddChild(OutfitPrev);
	OutfitNav->AddChild(OutfitLabel);
	OutfitNav->AddChild(OutfitNext);
	USizeBox* PreviewSize = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass(), TEXT("PreviewSize"));
	PreviewSize->SetMaxDesiredHeight(220.f);
	PreviewSize->SetWidthOverride(165.f);
	PreviewSize->SetHeightOverride(220.f);
	UScaleBox* PreviewScale = WidgetTree->ConstructWidget<UScaleBox>();
	PreviewScale->SetStretch(EStretch::ScaleToFit);
	PreviewScale->AddChild(PreviewImage);
	PreviewSize->AddChild(PreviewScale);
	USizeBox* EditorEntry=WidgetTree->ConstructWidget<USizeBox>();EditorEntry->SetHeightOverride(40.f);EditorEntry->AddChild(Load3D);InspectCol->AddChild(EditorEntry);
	UButton* CardInteraction=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("CardInteraction"));auto* CardInteractionText=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(CardInteractionText,TEXT("reader.editor.enter_interaction"));CardInteractionText->SetAutoWrapText(true);CardInteraction->SetContent(CardInteractionText);CardInteraction->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnEnterInteraction);
	static_cast<UOKCharacterController*>(this)->OKTip(CardInteraction,TEXT("reader.editor.enter_interaction_tip2"));
	USizeBox* InteractionEntry=WidgetTree->ConstructWidget<USizeBox>();InteractionEntry->SetHeightOverride(44.f);InteractionEntry->AddChild(CardInteraction);InspectCol->AddChild(InteractionEntry);
	UScrollBox* InspectorScroll=WidgetTree->ConstructWidget<UScrollBox>(UScrollBox::StaticClass(),TEXT("InspectorScroll"));InspectorScroll->SetAlwaysShowScrollbar(true);InspectorScroll->AddChild(Right);
	InspectCol->AddChildToVerticalBox(InspectorScroll)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	Right->AddChild(PreviewSize);
	Right->AddChild(InspectorText);
	Right->AddChild(NicknameBox);
	UButton* EditShapes = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(), TEXT("EditCardShapes"));
	UTextBlock* EditShapesText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	static_cast<UOKCharacterController*>(this)->OKSay(EditShapesText,TEXT("reader.shape.toggle_panel")); EditShapes->AddChild(EditShapesText);
	EditShapes->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnEditShapes); Right->AddChild(EditShapes);
	OutputDirectoryInput = WidgetTree->ConstructWidget<UEditableTextBox>(UEditableTextBox::StaticClass(), TEXT("OutputDirectory"));
	OutputDirectoryInput->SetHintText(FText::FromString(OKReaderT(TEXT("reader.editor.save_folder"))));
	const FString Output = GetDefault<UKKCardWorkspace>()->OutputDirectory;
	OutputDirectoryInput->SetText(FText::FromString(Output.IsEmpty() ? UOKCharacterController::DefaultCardFolder() : Output));
	Right->AddChild(OutputDirectoryInput);
	CopyZipmodsCheck = WidgetTree->ConstructWidget<UCheckBox>(UCheckBox::StaticClass(), TEXT("CopyLocalZipmods"));
	UTextBlock* CopyText = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	static_cast<UOKCharacterController*>(this)->OKSay(CopyText,TEXT("reader.editor.copy_mods")); CopyZipmodsCheck->AddChild(CopyText);
	CopyZipmodsCheck->SetIsChecked(GetDefault<UKKCardWorkspace>()->bCopyLocalZipmods); Right->AddChild(CopyZipmodsCheck);
	Right->AddChild(Save);
	UButton* ApngSave = WidgetTree->ConstructWidget<UButton>();
	UTextBlock* ApngSaveText = WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(ApngSaveText,TEXT("reader.editor.save_as"));
	ApngSave->AddChild(ApngSaveText);
	static_cast<UOKCharacterController*>(this)->OKTip(ApngSave,TEXT("reader.editor.save_as_tip"));
	ApngSave->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnSaveApng);
	Right->AddChild(ApngSave);
	Right->AddChild(OutfitNav);
	// OK clothes (.okclothes): the shown outfit out, one in as the shown outfit (new card), or a game coordinate card in.
	UHorizontalBox* OkClothesRow = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(), TEXT("OkClothesRow"));
	auto OkClothesButton=[this,OkClothesRow](const TCHAR* LabelId,const TCHAR* TipId){
		UButton* Button=WidgetTree->ConstructWidget<UButton>();UTextBlock* Text=WidgetTree->ConstructWidget<UTextBlock>();
		static_cast<UOKCharacterController*>(this)->OKSay(Text,LabelId);Text->SetAutoWrapText(true);Button->AddChild(Text);
		static_cast<UOKCharacterController*>(this)->OKTip(Button,TipId);
		OkClothesRow->AddChildToHorizontalBox(Button)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
		return Button;
	};
	OkClothesButton(TEXT("reader.okclothes.export"),TEXT("reader.okclothes.export_tip"))
		->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnExportOkClothes);
	OkClothesButton(TEXT("reader.okclothes.apply"),TEXT("reader.okclothes.apply_tip"))
		->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnWearOkClothes);
	OkClothesButton(TEXT("reader.okclothes.clothes_only"),TEXT("reader.okclothes.clothes_only_tip"))
		->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnWearOkClothesOnly);
	OkClothesButton(TEXT("reader.okclothes.convert"),TEXT("reader.okclothes.convert_tip"))
		->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnImportClothesCard);
	Right->AddChild(OkClothesRow);
	// Expressions, gaze and hand poses belong with the motion controls.
	UHorizontalBox* MouthRow = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass(), TEXT("MouthRow"));
	UTextBlock* MouthLab = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	static_cast<UOKCharacterController*>(this)->OKSay(MouthLab,TEXT("reader.speech.mouth_open"));
	USlider* MouthSlider = WidgetTree->ConstructWidget<USlider>(USlider::StaticClass(), TEXT("MouthOpen"));
	MouthOpenSlider = MouthSlider;
	MouthSlider->SetMinValue(0.f);
	MouthSlider->SetMaxValue(1.f);
	MouthSlider->SetValue(SelectedMouthOpen);
	MouthSlider->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnMouthChanged);
	MouthRow->AddChild(MouthLab);
	UHorizontalBoxSlot* MouthSlot = MouthRow->AddChildToHorizontalBox(MouthSlider);
	MouthSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	ExpressionCol->AddChild(MouthRow);
	MouthPatternCombo = WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass(), TEXT("MouthPatternCombo"));
	for (int32 Pattern = 0; Pattern < 54; ++Pattern)
	{
		MouthPatternCombo->AddOption(static_cast<UOKCharacterController*>(this)->MouthPatternLabel(Pattern));
	}
	MouthPatternCombo->SetSelectedIndex(SelectedMouthPattern);
	MouthPatternCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnMouthPatternSelected);
	ExpressionCol->AddChild(MouthPatternCombo);
	SpeechRootInput=WidgetTree->ConstructWidget<UEditableTextBox>();
	SpeechRootInput->SetText(FText::FromString(DefaultVoiceRoot()));
	SpeechRootInput->SetHintText(FText::FromString(OKReaderT(TEXT("reader.speech.voice_root"))));
	ExpressionCol->AddChild(SpeechRootInput);
	UTextBlock* VoiceLabel=WidgetTree->ConstructWidget<UTextBlock>();
	static_cast<UOKCharacterController*>(this)->OKSay(VoiceLabel,TEXT("reader.speech.girl_voice"));
	ExpressionCol->AddChild(VoiceLabel);
	SpeechVoiceCombo=WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass(),TEXT("SpeechVoice"));
	FillVoiceCombo(SpeechVoiceCombo,TEXT("reader.speech.card_personality"));
	SpeechVoiceCombo->SetSelectedIndex(SelectedSpeechVoice<0?0:SelectedSpeechVoice+1);
	static_cast<UOKCharacterController*>(this)->OKTip(SpeechVoiceCombo,TEXT("reader.speech.voice_tip"));
	SpeechVoiceCombo->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnSpeechVoiceSelected);
	ExpressionCol->AddChild(SpeechVoiceCombo);
	SpeechCombo=WidgetTree->ConstructWidget<UOKComboBoxString>();ExpressionCol->AddChild(SpeechCombo);
	UHorizontalBox* SpeechButtons=WidgetTree->ConstructWidget<UHorizontalBox>();
	const TCHAR* SpeechLabels[]={TEXT("reader.speech.load_voice"),TEXT("reader.speech.speak"),TEXT("reader.speech.stop_voice")};
	for(int32 I=0;I<3;++I){
		UButton* Button=WidgetTree->ConstructWidget<UButton>();UTextBlock* Label=WidgetTree->ConstructWidget<UTextBlock>();
		static_cast<UOKCharacterController*>(this)->OKSay(Label,SpeechLabels[I]);Button->AddChild(Label);SpeechButtons->AddChild(Button);
		if(I==0)Button->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnLoadSpeech);
		else if(I==1)Button->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnSpeak);
		else Button->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnStopSpeech);
	}
	ExpressionCol->AddChild(SpeechButtons);
	SpeechStatus=WidgetTree->ConstructWidget<UTextBlock>();ExpressionCol->AddChild(SpeechStatus);
	FaceCombos.Reset(); FaceOpenSliders.Reset();
	UHorizontalBox* BlinkRow = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass());
	AutomaticBlinkCheck = WidgetTree->ConstructWidget<UCheckBox>(UCheckBox::StaticClass());
	UTextBlock* BlinkLabel = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	static_cast<UOKCharacterController*>(this)->OKSay(BlinkLabel,TEXT("reader.face.auto_blink"));
	AutomaticBlinkCheck->AddChild(BlinkLabel);
	AutomaticBlinkCheck->OnCheckStateChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnAutomaticBlink);
	BlinkRow->AddChild(AutomaticBlinkCheck);
	UButton* BlinkButton = WidgetTree->ConstructWidget<UButton>(UButton::StaticClass());
	UTextBlock* BlinkButtonLabel = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
	static_cast<UOKCharacterController*>(this)->OKSay(BlinkButtonLabel,TEXT("reader.face.blink_once"));
	BlinkButton->AddChild(BlinkButtonLabel);
	BlinkButton->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnForceBlink);
	BlinkRow->AddChild(BlinkButton);
	ExpressionCol->AddChild(BlinkRow);
	GazeSliders.Reset();
	for(int32 Index=0;Index<3;++Index)
	{
		UHorizontalBox* Row=WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass());
		UTextBlock* Label=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
		const TCHAR* Labels[]={TEXT("reader.face.gaze_left"),TEXT("reader.face.gaze_right"),TEXT("reader.face.gaze_updown")};
		static_cast<UOKCharacterController*>(this)->OKSay(Label,Labels[Index]);Row->AddChild(Label);
		USlider* Slider=WidgetTree->ConstructWidget<USlider>(USlider::StaticClass());
		Slider->SetMinValue(-1.f);Slider->SetMaxValue(1.f);Slider->SetValue(0.f);
		Row->AddChildToHorizontalBox(Slider)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
		ExpressionCol->AddChild(Row);GazeSliders.Add(Slider);
	}
	GazeSliders[0]->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnGazeLeft);
	GazeSliders[1]->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnGazeRight);
	GazeSliders[2]->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnGazeVertical);
	{
		UButton* EyeModeButton=WidgetTree->ConstructWidget<UButton>(UButton::StaticClass(),TEXT("EyeMode"));
		EyeModeLabel=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());EyeModeLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.face.eyes_forward"))));
		EyeModeButton->AddChild(EyeModeLabel);StyleMotionButton(EyeModeButton);ExpressionCol->AddChild(EyeModeButton);
		EyeModeButton->OnClicked.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnEyeModeNext);
	}
	EyeLookCameraCheck=WidgetTree->ConstructWidget<UCheckBox>();
	{
		auto* Label=WidgetTree->ConstructWidget<UTextBlock>();static_cast<UOKCharacterController*>(this)->OKSay(Label,TEXT("reader.face.eyes_follow_camera"));
		EyeLookCameraCheck->SetContent(Label);ExpressionCol->AddChild(EyeLookCameraCheck);
		EyeLookCameraCheck->OnCheckStateChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnEyeLookCamera);
	}
	// The face pressed flat along the view (Wuthering Waves' toon faces): its strength, and the direction held still.
	{
		const IConsoleVariable* Strength=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.FaceFlatten"));
		const IConsoleVariable* Lock=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.FaceFlattenLock"));
		UHorizontalBox* Row=WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass());
		FaceFlattenLabel=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());Row->AddChild(FaceFlattenLabel);
		USlider* Slider=WidgetTree->ConstructWidget<USlider>(USlider::StaticClass());
		Slider->SetMinValue(0.f);Slider->SetMaxValue(.9f);Slider->SetStepSize(.05f);Slider->SetValue(Strength?Strength->GetFloat():0.f);
		Row->AddChildToHorizontalBox(Slider)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));ExpressionCol->AddChild(Row);
		Slider->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnFaceFlatten);
		static_cast<UOKCharacterController*>(this)->OnFaceFlattenLabel(Strength?Strength->GetFloat():0.f);
		UCheckBox* LockCheck=WidgetTree->ConstructWidget<UCheckBox>();
		auto* Label=WidgetTree->ConstructWidget<UTextBlock>();static_cast<UOKCharacterController*>(this)->OKSay(Label,TEXT("reader.face.squash_fixed"));
		LockCheck->SetContent(Label);LockCheck->SetIsChecked(Lock&&Lock->GetInt()!=0);ExpressionCol->AddChild(LockCheck);
		LockCheck->OnCheckStateChanged.AddDynamic(static_cast<UOKCharacterController*>(this),&UOKCharacterController::OnFaceFlattenLock);
	}
	for (int32 Index = 0; Index < 2; ++Index)
	{
		UHorizontalBox* Row = WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass());
		UTextBlock* Label = WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
		static_cast<UOKCharacterController*>(this)->OKSay(Label,Index == 0 ? TEXT("reader.face.eye_open") : TEXT("reader.face.brow_open"));
		Row->AddChild(Label);
		USlider* Slider = WidgetTree->ConstructWidget<USlider>(USlider::StaticClass());
		Slider->SetMinValue(0.f); Slider->SetMaxValue(1.f);
		Row->AddChildToHorizontalBox(Slider)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
		ExpressionCol->AddChild(Row); FaceOpenSliders.Add(Slider);
		UComboBoxString* Combo = WidgetTree->ConstructWidget<UOKComboBoxString>(UOKComboBoxString::StaticClass());
		ExpressionCol->AddChild(Combo); FaceCombos.Add(Combo);
	}
	FaceCombos[0]->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnEyesPattern);
	FaceCombos[1]->OnSelectionChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnBrowPattern);
	FaceOpenSliders[0]->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnEyesOpen);
	FaceOpenSliders[1]->OnValueChanged.AddDynamic(static_cast<UOKCharacterController*>(this), &UOKCharacterController::OnBrowOpen);
	RefreshFaceControls();



	UHorizontalBoxSlot* ShapeSlot = RootBox->AddChildToHorizontalBox(ShapeSize);
	ShapeSlot->SetSize(FSlateChildSize(ESlateSizeRule::Automatic));
 BuildAppearancePanel();
	UHorizontalBoxSlot* LeftSlot = RootBox->AddChildToHorizontalBox(Left);
	LeftSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	UHorizontalBoxSlot* RightSlot = RootBox->AddChildToHorizontalBox(InspectCol);
	RightSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));

	PreviewSpace = WidgetTree->ConstructWidget<USizeBox>(USizeBox::StaticClass(), TEXT("PreviewSpace"));
	PreviewSpace->SetVisibility(ESlateVisibility::HitTestInvisible);
	// The engine's stat fps draws at the window's top right, over the right column's sliders; the reader shows the same
	// numbers at the preview's top right instead (TickFpsText turns the engine overlay off).
	FpsText=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass(),TEXT("ReaderFps"));
	FpsText->SetFont(FCoreStyle::GetDefaultFontStyle("Bold",12));
	FpsText->SetColorAndOpacity(FSlateColor(FLinearColor(.45f,1.f,.45f)));
	FpsText->SetShadowOffset(FVector2D(1.f,1.f));
	FpsText->SetJustification(ETextJustify::Right);
	if(USizeBoxSlot* FpsSlot=Cast<USizeBoxSlot>(PreviewSpace->AddChild(FpsText))){FpsSlot->SetHorizontalAlignment(HAlign_Right);FpsSlot->SetVerticalAlignment(VAlign_Top);FpsSlot->SetPadding(FMargin(0.f,6.f,10.f,0.f));}
	RootBox->AddChildToHorizontalBox(PreviewSpace)->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
	RootBox->AddChildToHorizontalBox(AppearancePanel)->SetSize(FSlateChildSize(ESlateSizeRule::Automatic));
	auto* MotionSlot = RootBox->AddChildToHorizontalBox(MotionPanel);
	MotionSlot->SetSize(FSlateChildSize(ESlateSizeRule::Automatic));
	MotionSlot->SetPadding(FMargin(0, 56, 0, 0));
	SetModelLayout(bModelLayout);
	RefreshPartnerMales();

	return Super::RebuildWidget();
}

void UOKCharacterController::SetLoadBusy(bool bBusy)
{
	// 載入3D is the longest thing the reader does on a press, and every path into it goes through here, so this is
	// where its progress bar begins and ends (OKBusyProgress.h).
	if(bBusy&&!bLoadInFlight){LoadBusyAt=FPlatformTime::Seconds();LoadBusyId=OKBusy::Begin(OKReaderT(TEXT("reader.panel.load_3d")),true);}
	else if(!bBusy&&bLoadInFlight)
	{
		OKBusy::End(LoadBusyId);LoadBusyId=0;
		if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1"))
			UE_LOG(LogTemp,Display,TEXT("OKGUI_LOAD total_ms=%.3f"),(FPlatformTime::Seconds()-LoadBusyAt)*1000.);
	}
	bLoadInFlight = bBusy;
	if(CardSourceCombo)CardSourceCombo->SetIsEnabled(!bBusy);
	if (CardListView) CardListView->SetIsEnabled(!bBusy);
	if (OutfitNav) OutfitNav->SetIsEnabled(!bBusy);
	if (OutfitCombo) OutfitCombo->SetIsEnabled(!bBusy);
	if (Load3DLabel)
	{
		Load3DLabel->SetText(FText::FromString(OKReaderT(bBusy ? TEXT("reader.load.loading") : TEXT("reader.panel.load_3d"))));
	}
	if (Load3DButton)
	{
		Load3DButton->SetIsEnabled(!bBusy);
	}
	if (ShapeLoadButton)
	{
		ShapeLoadButton->SetIsEnabled(!bBusy);
	}
	for (UButton* Button : ClothesStateButtons)
	{
		if (Button) Button->SetIsEnabled(!bBusy);
	}
}

void UOKCharacterController::ApplyClickInputMode()
{
	APlayerController* PC = GetOwningPlayer();
	if (!PC)
	{
		return;
	}
	PC->bShowMouseCursor = true;
	PC->bEnableClickEvents = true;
	PC->bEnableMouseOverEvents = true;
	FInputModeGameAndUI Mode;
	Mode.SetWidgetToFocus(TakeWidget());
	Mode.SetLockMouseToViewportBehavior(EMouseLockMode::DoNotLock);
	Mode.SetHideCursorDuringCapture(false);
	PC->SetInputMode(Mode);
	if (UWorld* World = GetWorld())
	{
		if (UGameViewportClient* VP = World->GetGameViewport())
		{
			VP->SetMouseCaptureMode(EMouseCaptureMode::NoCapture);
			VP->SetHideCursorDuringCapture(false);
		}
	}
}

void UOKCharacterController::SetModelLayout(bool bEnabled)
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryModelLayout);
	bModelLayout = bEnabled;
 if(!bEnabled)OnCloseAppearance();
	if(auto* PC=Cast<AOpenKoikatsuPlayerController>(GetOwningPlayer()))PC->SetPaintPreviewActive(bEnabled&&IsValid(PreviewActor)&&!bLoadInFlight&&!bStudioMode,false);
	const ESlateVisibility Panels = bEnabled ? ESlateVisibility::Visible : ESlateVisibility::Collapsed;
	const ESlateVisibility Gallery = bEnabled ? ESlateVisibility::Collapsed : ESlateVisibility::Visible;
	if (ShapePanel) ShapePanel->SetVisibility(bEnabled || bEditShapes ? ESlateVisibility::Visible : ESlateVisibility::Collapsed);
	if (MotionPanel) MotionPanel->SetVisibility(bEnabled&&AppearancePanel&&AppearancePanel->GetVisibility()==ESlateVisibility::Visible?ESlateVisibility::Collapsed:Panels);
	if (PreviewSpace) PreviewSpace->SetVisibility(bEnabled ? ESlateVisibility::HitTestInvisible : ESlateVisibility::Collapsed);
	if (CardCol) CardCol->SetVisibility(Gallery);
	if (InspectCol) InspectCol->SetVisibility(Gallery);
	// With the DreamGUI screen (OKReaderScreen) on top these UMG controls are only the model: never hit-testable, or
	// they take the clicks meant for the DreamGUI controls drawn over them.
	SetVisibility(ReaderScreen || bEnabled ? ESlateVisibility::SelfHitTestInvisible : ESlateVisibility::Visible);
	// The studio replaces both side panels; reloads (clothes, outfit) must not bring them back.
	if (bStudioMode)
	{
		if (ShapePanel) ShapePanel->SetVisibility(ESlateVisibility::Collapsed);
		if (MotionPanel) MotionPanel->SetVisibility(ESlateVisibility::Collapsed);
	}
}

void UOKCharacterController::OnBackToGallery()
{
 if(bAppearanceBusy)return;
	OnExitInteraction();
	SetModelLayout(false);
	ApplyClickInputMode();
}

void UOKGalleryWidget::NativeConstruct()
{
	Super::NativeConstruct();
 AKKPreviewActor::PreparePreviewMaterialParents();
	ApplyClickInputMode();
	StartCardDrop();
	OKReaderMods::Keys(this);	// mod hotkeys (FOKModKeys)

	ScanAndShow();
	if (const UKKGameRoot* Game=UKKGameRoot::Get();Game&&!Game->Root.IsEmpty())
		StartInstalledModIndex(Game->Mods());
	// Once per process: build the native memos every open shares (lists, mods scans, pair metadata) while the
	// user picks a card, so the first open costs what later ones do.
	{
		// With the OK base library installed, OK cards and original KKS cards alike open from it (originals add only
		// the zipmods they name), so the library is what to warm in either source mode; warming the KKS folder's own
		// tree (~1 min) served no open. Without a library, the KKS folder is the root.
		static bool bPrewarmed=false;
		const bool bLibrary=FPaths::FileExists(FPaths::ProjectContentDir()/TEXT("IndependentResources/base_v1/oklib.json"));
		const UKKGameRoot* PrewarmRoot=UKKGameRoot::Get();
		const FString Root=bLibrary?FString():(PrewarmRoot?PrewarmRoot->Root:FString());
		if(!bPrewarmed&&(bLibrary||!Root.IsEmpty())){
			bPrewarmed=true;
			// Library sessions are portable: their pair menu reads the shared PairedAnimations root.
			Async(EAsyncExecution::Thread,[Root,bLibrary](){FOkSession::Prewarm(Root);if(bLibrary)FOkSession::CommonAnimationPairs();});
		}
		// The cooked shared material parents of the first card, asked for here instead of on its own load: it spent
		// ~164 ms loading them one by one on the game thread (OK_LOAD_PROFILE cooked_role parent_load_ms), later cards
		// ~1 ms. Engine assets, not card data. The root is the one KKPreviewRuntimeMaterials.inl resolves for the
		// reader; a wrong or absent one asks for nothing and the first card loads them itself as before.
		static bool bParentsAsked=false;
		if(!bParentsAsked){
			bParentsAsked=true;
			FString MaterialRoot;
			if(!FParse::Value(FCommandLine::Get(),TEXT("RuntimeMaterialRoot="),MaterialRoot))
				MaterialRoot=TEXT("/Game/IndependentResources/RuntimeMaterials/StreetDisplay27");
			// The library the card's own load opens (KKPreviewRuntimeMaterials.inl; the reader has no manifest).
			FString MaterialLibrary;
			if(!FParse::Value(FCommandLine::Get(),TEXT("RuntimeMaterialLibrary="),MaterialLibrary))MaterialLibrary=TEXT("RuntimeMaterialBake");
			OKPreloadRuntimeSharedMaterialParents(MaterialRoot,MaterialLibrary);
		}
	}
	// A card given on the command line (CardReaderDevelopment.cmd CARD.png sets OK_AUTO_3D / OK_AUTO_CARD) opens in 3D
	// once the wall knows its cards: FinishScan. A folder of OK cards is read on a worker, so right here the wall is still
	// empty and the open used to find nothing and never come back to it (2026-12-16: the reader stayed on the card wall).
	// The KK/KKS sets' physics and render style first, so a card opened right below is built with them.
	ApplyUiSetProfile();
	if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_AUTO_3D")) == TEXT("1"))
	{
		bAutoOpenPending = true;
		if (!bCardScanInFlight) OpenAutoCard();	// the game's own folders are read in place: already known
	}
	// Which interface the reader shows is the UI set's (OKReaderUi.h, Docs/READER_UI_SETS.md): a DreamGUI screen of its
	// own widget tree, or, for the "legacy" set, none at all, which leaves these UMG controls drawn as they always were
	// (what -LegacyReader gives, now one of the sets). The reader opens with the same set from every entry
	// (CardReaderDevelopment.cmd, MCP reader_launch, a stage exe run directly).
	if(!OKReaderUi::Active().IsLegacy())AdoptReaderScreen(UOKReaderScreen::Open(this));
	else RefreshReaderSwitch();
}

void UOKCharacterController::RefreshReaderSwitch()
{
	// Every switch of UI set ends here (UOKReaderScreen::SwitchTo, both for a DreamGUI set and the legacy one).
	ApplyUiSetProfile();
	if (!ReaderUiChoice) return;
	// Where the set wants it (FStyle::UiSwitchRight): re-read on every switch, as the set that comes up may differ.
	if (USizeBox* SwitchSize = Cast<USizeBox>(ReaderUiChoice->GetParent()))
		if (UOverlaySlot* SwitchSlot = Cast<UOverlaySlot>(SwitchSize->Slot))
			SwitchSlot->SetPadding(FMargin(0, 8, OKReaderUi::Active().Style.UiSwitchRight, 0));
	ReaderUiChoice->SetToolTipText(FText::FromString(OKReaderT(TEXT("reader.page.ui_set"))));
	ReaderUiChoice->ClearOptions();
	for (const OKReaderUi::FSet& Set : OKReaderUi::Sets())
	{
		const FString LabelId = FString::Printf(TEXT("reader.settings.uiset_%s"), *Set.Name);
		const FString Label = OKReaderT(LabelId);
		ReaderUiChoice->AddOption(Label == LabelId ? Set.Label : Label);
	}
	ReaderUiChoice->SetSelectedIndex(OKReaderUi::Sets().IndexOfByPredicate(
		[](const OKReaderUi::FSet& Set) { return Set.Name == OKReaderUi::ActiveName(); }));
}

void UOKCharacterController::OnReaderUiSelected(FString Choice, ESelectInfo::Type SelectInfo)
{
	if (SelectInfo == ESelectInfo::Direct || !ReaderUiChoice) return;
	const int32 Index = ReaderUiChoice->FindOptionIndex(Choice);
	if (!OKReaderUi::Sets().IsValidIndex(Index)) return;
	const FString Target = OKReaderUi::Sets()[Index].Name;
	AsyncTask(ENamedThreads::GameThread, [Weak = TWeakObjectPtr<UOKCharacterController>(this), Target]()
	{
		if (!Weak.IsValid()) return;
		FString Note;
		if (!UOKReaderScreen::SwitchTo(Target, Note))
			Weak->ScreenNote(0x5549, 6.f, FColor::Red, Note);
	});
}

void UOKCharacterController::AdoptReaderScreen(UOKReaderScreen* Screen)
{
	ReaderScreen=Screen;
	RefreshReaderSwitch();
	UWidget* Content = RootBox->GetParent();
	if(Screen)
	{
		SetVisibility(ESlateVisibility::SelfHitTestInvisible);
		// Only a model now: its controls' values, lists and handlers are read and driven by the DreamGUI screen, which also
		// reads each control's own visibility flag (IsUmgShown), and none of that needs Slate to lay out or paint them.
		// Left visible at opacity 0 it still cost every frame -- attribute updates and prepass over the whole tree (~2 ms),
		// and a 12-14 ms repaint on every change a click made to it (2026-11-20 trace). Collapsing its content leaves this
		// widget itself visible, so its NativeTick (which ticks the DreamGUI screen) keeps running.
		Content->SetVisibility(ESlateVisibility::Collapsed);
	}
	else
	{
		// No screen over them any more (the legacy set, or a screen that would not open): they are the interface again.
		Content->SetVisibility(ESlateVisibility::SelfHitTestInvisible);
		SetModelLayout(bModelLayout);	// recomputes this widget's own visibility, which keys off ReaderScreen
	}
}

// The street mode's heroine cards (OK library APNG cards), offered as their own source next to the APNG folder.
static FString StreetHeroineCardDirectory(){return FPaths::ConvertRelativePathToFull(FPaths::ProjectContentDir()/TEXT("CharacterCards/StreetHeroines"));}
static bool IsStreetHeroineCardDirectory(const FString& Directory){return !Directory.IsEmpty()&&FPaths::IsSamePath(FPaths::ConvertRelativePathToFull(Directory),StreetHeroineCardDirectory());}

// An original character card (KK / KKS / KKSP): its data follows the PNG's IEND and opens with the product number and
// a "【KoiKatuChara…】" mark. Only the chunk headers and the first bytes after IEND are read, not the whole file.
static bool OKIsOriginalCharacterCard(const FString& Path)
{
	TUniquePtr<FArchive> File(IFileManager::Get().CreateFileReader(*Path));
	if(!File||File->TotalSize()<20)return false;
	uint8 Signature[8];File->Serialize(Signature,8);
	if(FMemory::Memcmp(Signature,"\x89PNG\r\n\x1a\n",8)!=0)return false;
	for(int64 At=8;At<=File->TotalSize()-12;)
	{
		uint8 Header[8];File->Seek(At);File->Serialize(Header,8);
		const int64 Length=(int64(Header[0])<<24)|(int64(Header[1])<<16)|(int64(Header[2])<<8)|int64(Header[3]);
		const int64 Next=At+12+Length;
		if(File->IsError()||Next>File->TotalSize())return false;
		if(FMemory::Memcmp(Header+4,"IEND",4)==0)
		{
			const int64 Count=FMath::Min<int64>(64,File->TotalSize()-Next);
			if(Count<16)return false;
			TArray<uint8> After;After.SetNumUninitialized(Count);File->Seek(Next);File->Serialize(After.GetData(),Count);
			static const char Mark[]="KoiKatuChara";
			for(int64 I=0;I+int64(sizeof(Mark)-1)<=Count;++I)if(FMemory::Memcmp(After.GetData()+I,Mark,sizeof(Mark)-1)==0)return true;
			return false;
		}
		At=Next;
	}
	return false;
}

void UOKCharacterController::ScreenNote(int32 Key, float Seconds, const FColor& Color, const FString& Text)
{
	if(ReaderScreen){ReaderScreen->ShowNotice(Key,Seconds,Color,Text);return;}
	// Legacy UMG: the panel's own notice line (model layout) or the card list's status line, not the engine's
	// on-screen messages over the model and the left column (walkthrough UI-3).
	// Only when that line is actually on screen: in model layout the panel folds away while the appearance picker is
	// open, and a notice written into a hidden widget is a notice nobody reads -- then the screen message is right.
	const bool bPanelShown = MotionPanel && MotionPanel->GetVisibility() == ESlateVisibility::Visible;
	UTextBlock* Line = bModelLayout ? (bPanelShown ? LegacyNotice.Get() : nullptr) : InspectorText.Get();
	if(IsValid(Line))
	{
		Line->SetText(FText::FromString(Text));
		Line->SetColorAndOpacity(FSlateColor(FLinearColor::FromSRGBColor(Color)));
		Line->SetVisibility(ESlateVisibility::HitTestInvisible);
		return;
	}
	if(GEngine)GEngine->AddOnScreenDebugMessage(Key,Seconds,Color,Text);
}

// The chosen card folder, kept the way 設定 › 遊戲目錄 keeps its own (GameUserSettings.ini, written at once and
// writable in a package). An empty value is a choice too -- the game's own card folders -- so "never chosen" is the
// key being absent, which is what lets the launcher's starting folder (OK_CARD_DIRECTORY_DEFAULT) step aside once the
// player has picked one. UKKCardWorkspace::SaveConfig alone did not reach the disk in a -game run.
static const TCHAR* OKCardFolderSection=TEXT("OKGameRoot");
static const TCHAR* OKCardFolderKey=TEXT("CardDirectory");
static bool OKReadUserCardFolder(FString& Out)
{
	return GConfig&&GConfig->GetString(OKCardFolderSection,OKCardFolderKey,Out,GGameUserSettingsIni);
}
static void OKWriteUserCardFolder(const FString* Value)
{
	if(!GConfig)return;
	if(Value)GConfig->SetString(OKCardFolderSection,OKCardFolderKey,**Value,GGameUserSettingsIni);
	else GConfig->RemoveKey(OKCardFolderSection,OKCardFolderKey,GGameUserSettingsIni);
	GConfig->Flush(false,GGameUserSettingsIni);
}

void OKBackgroundWorkerPriority();

// Which GUID is in which package of one mods/ folder: read from the base library's own mods index
// Display the same installation's index the native card loader uses. The background worker checks the
// shared index once for each installation visited in this process.
static FString OKInstalledModsPath(FString Mods)
{
	Mods=FPaths::ConvertRelativePathToFull(Mods);
	FPaths::NormalizeDirectoryName(Mods);
	return Mods;
}
void UOKCharacterController::StartInstalledModIndex(const FString& Mods)
{
	if (Mods.IsEmpty() || !FPaths::DirectoryExists(Mods)) return;
	const FString Dir=OKInstalledModsPath(Mods);
	if (Dir!=ModIndexDir)
	{
		FKKModIndex Index;
		FString Error;
		Index.LoadGuidRows(FOkSession::InstalledModGuids(Dir),Dir,Error);
		ModIndex=MoveTemp(Index);
		ModIndexDir=Dir;
	}
	if (!AttemptedModIndexDirs.Contains(Dir) && !bModReindexInFlight && !bLoadInFlight)
		ReindexInstalledMods({},Dir,false);
}

void UOKCharacterController::ReindexInstalledMods(TFunction<void(const FString&)> OnDone,const FString& ModsOverride,bool bForce)
{
	const auto Say=[&OnDone](const FString& Line){ UE_LOG(LogTemp,Display,TEXT("OK mods reindex: %s"),*Line); if(OnDone)OnDone(Line); };
	if(bModReindexInFlight){Say(OKReaderT(TEXT("reader.settings.mods_reindex_running")));return;}
	if(bLoadInFlight){Say(OKReaderT(TEXT("reader.settings.mods_reindex_busy_card")));return;}
	const UKKGameRoot* Root=UKKGameRoot::Get();
	const FString Chosen=ModsOverride.IsEmpty()&&Root&&!Root->Root.IsEmpty()?Root->Mods():ModsOverride;
	if(Chosen.IsEmpty()||!FPaths::DirectoryExists(Chosen)){Say(OKReaderT(TEXT("reader.settings.mods_reindex_no_game")));return;}
	const FString Mods=OKInstalledModsPath(Chosen);
	bModReindexInFlight=true;
	UpdatingModIndexDir=Mods;
	const TWeakObjectPtr<UOKCharacterController> Weak(this);
	const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.settings.busy_mods_reindex")));
	Async(EAsyncExecution::ThreadPool,[Weak,Mods,bForce,Busy,OnDone](){
		const FString Json=FOkSession::PrepareInstalledMods(Mods,bForce);
		AsyncTask(ENamedThreads::GameThread,[Weak,Mods,Json,Busy,OnDone](){
			UOKCharacterController* G=Weak.Get();
			if(!G){if(OnDone)OnDone(FString());return;}
			G->bModReindexInFlight=false;
			G->UpdatingModIndexDir.Reset();
			G->AttemptedModIndexDirs.Add(Mods);
			TSharedPtr<FJsonObject> Obj;const TSharedRef<TJsonReader<>> Reader=TJsonReaderFactory<>::Create(Json);
			FString Error;int32 Archives=0,Guids=0;
			if(!FJsonSerializer::Deserialize(Reader,Obj)||!Obj.IsValid())Error=Json;
			else if(Obj->TryGetStringField(TEXT("error"),Error)){}
			else{Obj->TryGetNumberField(TEXT("archives"),Archives);Obj->TryGetNumberField(TEXT("guid_rows"),Guids);}
			FString Line;
			if(!Error.IsEmpty())
			{
				auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("reason"),Error);
				Line=OKReaderMsg(TEXT("reader.settings.mods_reindex_failed"),Args);
				if(!OnDone)G->ScreenNote(9,10.f,FColor::Orange,Line);
			}
			else
			{
				// The index is new; the reader is still answering from the table it read before. Forget the folder so
				// the re-read actually happens -- without this the numbers below would be true and the answers stale.
				if(G->ModIndexDir.IsEmpty()||G->ModIndexDir==Mods)
				{
					G->ModIndexDir.Reset();
					G->StartInstalledModIndex(Mods);
				}
				auto Args=MakeShared<FJsonObject>();
				Args->SetNumberField(TEXT("archives"),Archives);Args->SetNumberField(TEXT("guids"),Guids);
				Line=OKReaderMsg(TEXT("reader.settings.mods_reindex_done"),Args);
			}
			UE_LOG(LogTemp,Display,TEXT("OK mods reindex: %s | %s"),*Line,*Json);
			if(OnDone)OnDone(Line);
			if(auto Resume=MoveTemp(G->PendingModIndexOpen))Resume();
			else if(const UKKGameRoot* Current=UKKGameRoot::Get();Current&&!Current->Root.IsEmpty())
				G->StartInstalledModIndex(Current->Mods());
		});
	});
}

void UOKCharacterController::ScanAndShow()
{
	if (bLoadInFlight) return;
	// The card wall's scan: every PNG in the folder is probed (an OK card? an original card?) on the game thread, and
	// it ends by selecting the first card. Timed, because a frozen game thread cannot draw a bar at all.
	const double ScanBegan=FPlatformTime::Seconds();
	ON_SCOPE_EXIT{UE_LOG(LogTemp,Verbose,TEXT("Card wall scan (game thread): %.2fs, %d cards"),FPlatformTime::Seconds()-ScanBegan,Entries.Num());};
	// Which folder the wall lists at the first scan: a folder this launch names (OK_CARD_DIRECTORY: -CardDirectory, a
	// card dropped on the launcher), else the user's own choice (人物卡總欄 › 選擇人物卡目錄), else where the launcher
	// says to start when they have never chosen one (OK_CARD_DIRECTORY_DEFAULT) -- their choice outlives the default.
	if(!bCardDirectoryInitialized)
	{
		const FString EnvFolder=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_CARD_DIRECTORY"));
		FString Chosen;const bool bChosen=OKReadUserCardFolder(Chosen);
		if(!EnvFolder.IsEmpty())CurrentCardDirectory=EnvFolder;
		else if(bChosen)CurrentCardDirectory=Chosen;	// empty too: the game's own card folders, chosen
		else{CurrentCardDirectory=GetDefault<UKKCardWorkspace>()->CardDirectory;if(CurrentCardDirectory.IsEmpty())CurrentCardDirectory=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_CARD_DIRECTORY_DEFAULT"));}
		bCardDirectoryInitialized=true;
		if(!CurrentCardDirectory.IsEmpty()&&CardDirectoryInput)CardDirectoryInput->SetText(FText::FromString(CurrentCardDirectory));
	}
	const FString CardFolderSetting=CurrentCardDirectory;
	bIndependentCards = !CardFolderSetting.IsEmpty();
	if(CardSourceCombo)CardSourceCombo->SetSelectedIndex(int32(CardSourceOf(CardFolderSetting)));
	UKKGameRoot* Root = bIndependentCards ? nullptr : UKKGameRoot::Get();
	const FString Folder = bIndependentCards ? CardFolderSetting : (Root ? Root->Root : FString());
	Entries.Reset();CardSources.Reset();

	Selected = FKKCharacterFile(); SelectedIndex = INDEX_NONE;
	AnimatedPreviewTextures.Reset();AnimatedPreviewDurations.Reset();PendingPreviewFrames.Reset();++AnimatedPreviewGeneration;
	if(PreviewImage)PreviewImage->SetBrush(FSlateBrush());
	// Both sexes and shipped defaults use the same card import path.
	// Preserve each full path: equal filenames can identify different cards.
	// A read still on its way is superseded here: its result is dropped (the generation), and the state it set goes with
	// it, or a folder that needs no read (the game's own) would keep saying it is reading for ever.
	const int32 Generation=++CardScanGeneration;
	bCardScanInFlight=false;
	if (bIndependentCards)
	{
		// Probe PNG chunk headers without decompressing every embedded model.
		// Visible rows fetch metadata asynchronously; the list never parses every model.
		// Each card is opened for that probe, so a folder of OK cards takes seconds (101 APNG cards: 7.6 s here,
		// 2026-11-27): read on a worker thread, with the real fraction on the progress bar, or the window freezes
		// with nothing on it (Docs/READER_BUSY_PROGRESS.md). The wall fills when the read lands.
		bCardScanInFlight=true;
		RefreshCardList();
		TWeakObjectPtr<UOKCharacterController> Weak(this);
		const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.cards.busy_list")));
		Async(EAsyncExecution::ThreadPool,[Weak,Folder,Generation,Busy]()
		{
			const double Began=FPlatformTime::Seconds();
			TArray<FString> Files;IFileManager::Get().FindFilesRecursive(Files,*Folder,TEXT("*.png"),true,false);Files.Sort();
			// OK cards and original ones alike: each opens the way it needs when chosen (SelectIndex).
			TArray<FKKCardListEntry> Found;
			for(int32 I=0;I<Files.Num();++I)
			{
				const FString& Path=Files[I];
				if(!OKIsHiddenCardPath(Path,Folder)&&(!UKKCardWorkspace::PortableSourcePath(Path).IsEmpty()||OKIsOriginalCharacterCard(Path)))
				{FKKCardListEntry Entry;Entry.Path=Path;Entry.FileName=FPaths::GetCleanFilename(Path);Found.Add(MoveTemp(Entry));}
				if(I%4==3||I+1==Files.Num())Busy->Report(float(I+1)/float(FMath::Max(1,Files.Num())),OKReaderMsg(TEXT("reader.cards.scanning"),OKReaderArgs(TEXT("done"),I+1,TEXT("total"),Files.Num())));
			}
			UE_LOG(LogTemp,Display,TEXT("Card wall scan (worker): %d of %d files are cards, %.2fs"),Found.Num(),Files.Num(),FPlatformTime::Seconds()-Began);
			AsyncTask(ENamedThreads::GameThread,[Weak,Found=MoveTemp(Found),Folder,Generation,Busy]()mutable
			{
				UOKCharacterController* Self=Weak.Get();if(!IsValid(Self))return;
				if(Self->CardScanGeneration!=Generation)return;	// another folder was asked for while this one read
				Self->bCardScanInFlight=false;
				Self->Entries=MoveTemp(Found);
				Self->FinishScan(Folder);
			});
		});
		return;
	}
	else if (Root)
	{
		for (const TCHAR* Relative : {TEXT("UserData/chara/female"), TEXT("UserData/chara/male"),
			TEXT("DefaultData/chara/female"), TEXT("DefaultData/chara/male")})
		{
			const FString CardFolder = FPaths::Combine(Folder, Relative);
			TArray<FString> Names;
			IFileManager::Get().FindFiles(Names, *(CardFolder / TEXT("*.png")), true, false);
			Names.Sort();
			for (const FString& Name : Names)
			{
				if (OKIsHiddenCardPath(Name)) continue; // .okremake-*.png and the like are not the user's cards
				FKKCardListEntry Entry;
				Entry.Path = CardFolder / Name;
				Entry.FileName = Name;
				Entries.Add(MoveTemp(Entry));
			}
		}
	}

	FinishScan(Folder);
}

// The wall, once the cards are known: from the scan above, or from the worker that read a folder of OK cards.
// The card the reader was started with (OK_AUTO_CARD, a file name or part of a path), opened once in 3D. A name that is
// not on the wall opens the first card, as before; the log line says which one opened and why.
void UOKCharacterController::OpenAutoCard()
{
	if (!bAutoOpenPending || Entries.Num() == 0) return;
	bAutoOpenPending = false;
	FString Want = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_AUTO_CARD"));
	if (Want.IsEmpty()) Want = TEXT("KK_091207");
	int32 Idx = INDEX_NONE;
	for (int32 i = 0; i < Entries.Num(); ++i)
		if (Entries[i].FileName.Contains(Want) || Entries[i].Path.Contains(Want)) { Idx = i; break; }
	UE_LOG(LogTemp, Display, TEXT("OK auto-open: asked %s, opening %s (wall index %d of %d)%s"), *Want, *Entries[Idx == INDEX_NONE ? 0 : Idx].FileName,
		Idx == INDEX_NONE ? 0 : Idx, Entries.Num(), Idx == INDEX_NONE ? TEXT(", not on the wall: the first card") : TEXT(""));
	SelectIndex(Idx == INDEX_NONE ? 0 : Idx);
	OnLoad3D();
}

void UOKCharacterController::FinishScan(const FString& Folder)
{
	// The installed mods' GUID index is built on a worker: read on the game thread, the manifests of a real mods/
	// folder (7,296 packages here) froze the reader for minutes with nothing on screen (the user, 2026-11-24).
	if (UKKGameRoot* Root = bIndependentCards ? nullptr : UKKGameRoot::Get()) StartInstalledModIndex(Root->Mods());
	RefreshPartnerMales();
	RefreshCardList();
	if (Entries.Num() > 0)
	{
		// Selecting the first card reads it: timed apart from the scan, since it is the game thread's own share.
		const double SelectBegan=FPlatformTime::Seconds();
		SelectIndex(0);
		UE_LOG(LogTemp,Verbose,TEXT("Card wall first card selected (game thread): %.2fs"),FPlatformTime::Seconds()-SelectBegan);
		OpenAutoCard();
	}
	else if (InspectorText)
	{
		InspectorText->SetText(FText::FromString(
			OKReaderMsg(TEXT("reader.cards.none_in_folder"), OKReaderArgs(TEXT("path"), Folder))));
	}
}

void UOKCharacterController::OnOpenCardFolder()
{
	if (bLoadInFlight || !CardDirectoryInput) return;
	FString Error;
	if (!UseCardDirectory(CardDirectoryInput->GetText().ToString(), Error) && InspectorText)
		InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.save.folder_needed"))));
}

// Where the cards on the wall come from, as a folder a person can open: the chosen one, or the game's own female
// card folder (ScanAndShow lists male and DefaultData too, but this is the one to show).
FString UOKCharacterController::ListedCardFolder() const
{
	if(!CurrentCardDirectory.IsEmpty())return CurrentCardDirectory;
	const UKKGameRoot* Root=UKKGameRoot::Get();
	if(!Root||Root->Root.IsEmpty())return FString();
	return FPaths::Combine(Root->Root,TEXT("UserData/chara/female"));
}

// The same save 設定 › 遊戲目錄 does for its own paths: the user's setting in the workspace config (writable in a
// package), then the list is built again from it. No text field needed, so the reader screen can call it too.
bool UOKCharacterController::UseCardDirectory(const FString& Directory,FString& Error)
{
	if(bLoadInFlight){Error=OKReaderT(TEXT("reader.save.card_loading"));return false;}
	FString Folder=Directory.TrimStartAndEnd();
	Folder.RemoveFromStart(TEXT("\""));Folder.RemoveFromEnd(TEXT("\""));
	if(Folder.IsEmpty()){Error=OKReaderT(TEXT("reader.save.no_folder_chosen"));return false;}
	if(!IFileManager::Get().DirectoryExists(*Folder)){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Folder);Error=OKReaderMsg(TEXT("reader.save.folder_missing"),Args);return false;}
	UKKCardWorkspace* Settings=GetMutableDefault<UKKCardWorkspace>();
	Settings->CardDirectory=FPaths::ConvertRelativePathToFull(Folder);
	if(!IsStreetHeroineCardDirectory(Settings->CardDirectory))Settings->ApngCardDirectory=Settings->CardDirectory;
	CurrentCardDirectory=Settings->CardDirectory;bCardDirectoryInitialized=true;
	Settings->SaveConfig();
	OKWriteUserCardFolder(&Settings->CardDirectory);
	if(CardDirectoryInput)CardDirectoryInput->SetText(FText::FromString(Settings->CardDirectory));
	SetModelLayout(false);ScanAndShow();
	return true;
}

void UOKCharacterController::OnUseGameCards()
{
	if (bLoadInFlight) return;
	UKKCardWorkspace* Settings = GetMutableDefault<UKKCardWorkspace>(); if(!CurrentCardDirectory.IsEmpty()&&!IsStreetHeroineCardDirectory(CurrentCardDirectory))Settings->ApngCardDirectory=CurrentCardDirectory; Settings->CardDirectory.Empty(); Settings->SaveConfig();
	// Empty, not absent: the player chose the game's own card folders, so the launcher's starting folder stays out.
	OKWriteUserCardFolder(&Settings->CardDirectory);
	CurrentCardDirectory.Empty();bCardDirectoryInitialized=true;
	if (CardDirectoryInput) CardDirectoryInput->SetText(FText::FromString(Settings->ApngCardDirectory));
	SetModelLayout(false); ScanAndShow();
}

// Which source a listed folder is: no folder at all is the game's own, and the street heroines have a folder of
// their own; anything else is an APNG folder the user picked.
UOKCharacterController::ECardSource UOKCharacterController::CardSourceOf(const FString& Directory) const
{
 if(Directory.IsEmpty())return ECardSource::Game;
 return IsStreetHeroineCardDirectory(Directory)?ECardSource::Street:ECardSource::Apng;
}

void UOKCharacterController::RefreshCardSourceLabels()
{
 if(CardSourceCombo)
 {
  // The rows are rebuilt, so the selection is set again afterwards -- by kind, which no language changes.
  const int32 Chosen=CardSourceCombo->GetSelectedIndex();
  CardSourceCombo->ClearOptions();
  for(const TCHAR* Id:{TEXT("reader.cards.source_apng"),TEXT("reader.cards.source_street"),TEXT("reader.cards.source_game")})CardSourceCombo->AddOption(OKReaderT(Id));
  CardSourceCombo->SetSelectedIndex(FMath::Clamp(Chosen,0,2));
 }
 if(CardDirectoryInput)CardDirectoryInput->SetHintText(FText::FromString(OKReaderT(TEXT("reader.cards.apng_folder_hint"))));
 if(OpenCardsText)OpenCardsText->SetText(FText::FromString(OKReaderT(TEXT("reader.cards.load_apng_folder"))));
 if(GameCardsText)GameCardsText->SetText(FText::FromString(OKReaderT(TEXT("reader.cards.use_game_folder"))));
 RefreshCardList();	// 共 N 張卡片
}

// The combo hands back the word it shows; the row it sits on is what this works from (ECardSource).
void UOKCharacterController::OnCardSourceChanged(FString Item,ESelectInfo::Type)
{
 if(!bCardDirectoryInitialized||bLoadInFlight||!CardSourceCombo)return;
 const int32 Row=CardSourceCombo->GetSelectedIndex();if(Row<0||Row>2)return;
 const ECardSource Chosen=ECardSource(Row);
 if(Chosen==ECardSource::Game){if(!CurrentCardDirectory.IsEmpty())OnUseGameCards();return;}
 const ECardSource Previous=CardSourceOf(CurrentCardDirectory);
 if(Chosen==Previous||!CardDirectoryInput)return;
 if(Chosen==ECardSource::Street)CardDirectoryInput->SetText(FText::FromString(StreetHeroineCardDirectory()));
 else{
  // Back to the remembered APNG folder (the input may still show the street folder).
  const FString Remembered=GetDefault<UKKCardWorkspace>()->ApngCardDirectory;const FString Typed=CardDirectoryInput->GetText().ToString();
  if(!Remembered.IsEmpty()&&!IsStreetHeroineCardDirectory(Remembered))CardDirectoryInput->SetText(FText::FromString(Remembered));
  else if(Typed.IsEmpty()||IsStreetHeroineCardDirectory(Typed))CardDirectoryInput->SetText(FText::FromString(FPaths::ProjectContentDir()/TEXT("CharacterCards/CrowdAPNG")));
 }
 OnOpenCardFolder();
 // The folder did not open: show the source that is still loaded.
 const ECardSource Now=CardSourceOf(CurrentCardDirectory);
 if(Now!=Chosen)CardSourceCombo->SetSelectedIndex(int32(Now));
}

void UOKCharacterController::OnEditShapes()
{
	bEditShapes = !bEditShapes; SetModelLayout(bModelLayout); ApplyClickInputMode();
}

void UOKCharacterController::RefreshCardList()
{
 if(!CardListView)return;
 ++CardListGeneration;CardMetadataAttempts.Reset();
 TArray<UObject*> Items;Items.Reserve(Entries.Num());
 for(int32 I=0;I<Entries.Num();++I){
  auto* Item=NewObject<UOKCardListItem>(this);Item->Owner=this;Item->Index=I;Item->Path=Entries[I].Path;Items.Add(Item);
 }
 CardListView->SetListItems(Items);CardListView->ScrollToTop();
 if(CardCountLabel){auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("count"),Entries.Num());CardCountLabel->SetText(FText::FromString(OKReaderMsg(TEXT("reader.cards.total"),Args)));}
}

void UOKCharacterController::TickCardListMetadata()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryCardList);
 if(bCardMetadataBusy||!CardListView||!CardListView->IsVisible()||bModelLayout)return;
 for(auto* Widget:CardListView->GetDisplayedEntryWidgets()){
  auto* Row=Cast<UOKCardListEntry>(Widget);auto* Item=Row?Row->Item.Get():nullptr;
  if(!Item||!Entries.IsValidIndex(Item->Index))continue;
  const int32 Index=Item->Index;
  if(Entries[Index].Kind!=EKKCardKind::Unknown||CardMetadataAttempts.Contains(Index))continue;
  CardMetadataAttempts.Add(Index);bCardMetadataBusy=true;
  const FString Path=Entries[Index].Path;const int32 Generation=CardListGeneration;
  const TWeakObjectPtr<UOKCharacterController> Weak(this);
  Async(EAsyncExecution::ThreadPool,[Weak,Path,Index,Generation](){
   FKKCharacterFile File;FString Error;const bool Ok=UKKCardReader::LoadFromFile(Path,File,Error);
   FKKCardListEntry Metadata;Metadata.Path=Path;
   if(Ok){Metadata.Kind=File.Header.Kind;Metadata.LastName=File.LastName;Metadata.FirstName=File.FirstName;Metadata.Nickname=File.Nickname;Metadata.Sex=File.Sex;Metadata.Personality=File.Personality;}
   AsyncTask(ENamedThreads::GameThread,[Weak,Metadata=MoveTemp(Metadata),Index,Generation,Ok](){
    if(auto* G=Weak.Get()){
     G->bCardMetadataBusy=false;
     if(!Ok||Generation!=G->CardListGeneration||!G->Entries.IsValidIndex(Index)||G->Entries[Index].Path!=Metadata.Path)return;
     const FString Name=G->Entries[Index].FileName;G->Entries[Index]=Metadata;G->Entries[Index].FileName=Name;
     if(auto* Row=G->CardListView->GetEntryWidgetFromItem<UOKCardListEntry>(G->CardListView->GetItemAt(Index)))Row->RefreshLabel();
    }
   });
  });return; // One large card in flight; no full-directory reads or thread-pool flood.
 }
}

void UOKCharacterController::SetWorkingCardPath(const FString& Path)
{
 if(!Entries.IsValidIndex(SelectedIndex))return;
 if(!CardSources.Contains(SelectedIndex))CardSources.Add(SelectedIndex,TPair<FString,bool>(Entries[SelectedIndex].Path,bIndependentCards));
 OKReaderMods::WorkingCard(Entries[SelectedIndex].Path,Path);	// the same character for the mods
 Entries[SelectedIndex].Path=Path;
}

// The launcher's warm processes (ok-card-warm --priority) build every outfit of the newest requested cards first,
// so opening the card being looked at and switching its outfits come from the open cache.
static void OKRequestCardWarm(const FString& CardPath)
{
	const FString File=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_WARM_PRIORITY"));
	if(File.IsEmpty()||CardPath.IsEmpty())return;
	FFileHelper::SaveStringToFile(FPaths::ConvertRelativePathToFull(CardPath)+TEXT("\n"),*File,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
}

// Background opens and warm-ups yield to the frame: the reader keeps its full frame rate while they run.
void OKBackgroundWorkerPriority(){if(FRunnableThread* Thread=FRunnableThread::GetRunnableThread())Thread->SetThreadPriority(TPri_BelowNormal);}
// Destroying a character at once (its ~150 renderers unregistering, 30-40 ms) was a dropped frame for every evicted or
// replaced preview. A retired actor is hidden at once; its components unregister ~2 ms a frame, then it is destroyed.
namespace { TArray<TWeakObjectPtr<AActor>> GRetiringActors; FTSTicker::FDelegateHandle GRetireTicker; }
static bool OKTickRetiringActors(float){
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_RetireActors);
 const double Deadline=FPlatformTime::Seconds()+0.002;
 while(!GRetiringActors.IsEmpty()){
  AActor* Actor=GRetiringActors[0].Get();
  if(!IsValid(Actor)){GRetiringActors.RemoveAt(0);continue;}
  if(UWorld* World=Actor->GetWorld();World&&!World->bIsTearingDown){
   TInlineComponentArray<UActorComponent*> Components(Actor);
   for(UActorComponent* Component:Components)if(Component&&Component->IsRegistered()){Component->UnregisterComponent();if(FPlatformTime::Seconds()>=Deadline)return true;}
  }
  Actor->Destroy();GRetiringActors.RemoveAt(0);
  if(FPlatformTime::Seconds()>=Deadline)return true;
 }
 GRetireTicker.Reset();return false;
}
void OKRetireActor(AActor* Actor){
 if(!IsValid(Actor))return;
 UWorld* World=Actor->GetWorld();if(!World||World->bIsTearingDown){Actor->Destroy();return;}
 Actor->SetActorTickEnabled(false);Actor->SetActorHiddenInGame(true);Actor->SetActorEnableCollision(false);
 if(auto* Preview=Cast<AKKPreviewActor>(Actor)){Preview->StopSpeech();Preview->SuspendDisplayTicks(true);}
 GRetiringActors.AddUnique(Actor);
 if(!GRetireTicker.IsValid())GRetireTicker=FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateStatic(&OKTickRetiringActors));
}

void UOKCharacterController::SelectIndex(int32 Index)
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GallerySelect);
	if (bLoadInFlight || bAppearanceBusy || !Entries.IsValidIndex(Index))
	{
		return;
	}
	// Live edits of the card being left go to it first; one that cannot be written does not hold the person here.
	if (DeferForLiveEdits([Index](UOKCharacterController* G, const FString& Error) { if (!Error.IsEmpty()) G->DropLiveEdits(); G->SelectIndex(Index); })) return;
	FString Err;
	FKKCharacterFile LoadedCard;
	const auto* Source=CardSources.Find(Index);
 const FString SourcePath=Source?Source->Key:Entries[Index].Path;
 if (!UKKCardReader::LoadFromFile(SourcePath, LoadedCard, Err))
	{
		UnopenableCards.Add(SourcePath,Err);
		ScreenNote(1,8.f,FColor::Red,OKReaderMsg(TEXT("reader.cards.unreadable"),OKReaderArgs(TEXT("file"),FPaths::GetCleanFilename(SourcePath),TEXT("why"),Err)));
		if (InspectorText)
		{
			InspectorText->SetText(FText::FromString(Err));
		}
		return;
	}
	// Publish a selection only after parsing succeeds. A re-selection is a
	// fresh read of saved parameters, even when its geometry can be reused.
	if(Source){Entries[Index].Path=SourcePath;bIndependentCards=Source->Value;CardSources.Remove(Index);}
	// A card folder lists OK cards and original ones together: an OK card opens from its own resources, an original
	// card as the KKS source does (game folder when set, else the shared library alone).
	else if(!CurrentCardDirectory.IsEmpty())bIndependentCards=!UKKCardWorkspace::PortableSourcePath(Entries[Index].Path).IsEmpty();
	EyeOverlayWatch={};
	EyeOverlayOutfitScope.Reset();
	RevertArmedAt=0;
	SelectedIndex = Index;Selected=MoveTemp(LoadedCard);
	// Only when the card being selected is the one already on screen. Selecting ANOTHER card used to mark the mods
	// dirty too, and the next ApplyPendingEditorMods then pushed that card's shape, ABM bones and bust physics onto the
	// character still displayed: breast distorted, physics wrong (the user, 2026-11-23). Loading applies the whole card
	// anyway, so there is nothing to apply on selection.
	bEditorModsDirty = (Index == PreviewIndex);
    OutfitIndex=0;FMemory::Memzero(ClothesStates,sizeof(ClothesStates));
 OKRequestCardWarm(bIndependentCards?UKKCardWorkspace::PortableSourcePath(Entries[Index].Path):Entries[Index].Path);
 AppearanceSelectedKeys.Reset();
	AnimatedPreviewTextures.Reset();AnimatedPreviewDurations.Reset();AnimatedPreviewElapsed=0;AnimatedPreviewFrame=INDEX_NONE;
	if(PreviewImage)PreviewImage->SetBrush(FSlateBrush());

 auto& Entry=Entries[Index];Entry.Kind=Selected.Header.Kind;Entry.LastName=Selected.LastName;Entry.FirstName=Selected.FirstName;Entry.Nickname=Selected.Nickname;Entry.Sex=Selected.Sex;Entry.Personality=Selected.Personality;
 if(CardListView)if(auto* Row=CardListView->GetEntryWidgetFromItem<UOKCardListEntry>(CardListView->GetItemAt(Index)))Row->RefreshLabel();

	if (NicknameBox)
	{
		NicknameBox->SetText(FText::FromString(Selected.Nickname));
	}
	if (OutfitIndex < 0 || (Selected.Outfits.Num() > 0 && OutfitIndex >= Selected.Outfits.Num()))
	{
		OutfitIndex = 0;
	}
	RefreshOutfitList();
	FString Body;
	Body += FString::Printf(TEXT("%s %s (%s)\n"), *Selected.LastName, *Selected.FirstName, *Selected.Nickname);
	// Which kind of card this is, in the two senses the page used to blur into one: an OK card (its resources are inside
	// it) or an original card, and which game it came from. "种类 KKS" alone read as if an OK card were an original one,
	// which is why the list of missing sibling zipmods under it looked like a defect in the card (2026-11-19).
	Body += OKReaderMsg(TEXT("reader.cardinfo.head"), OKReaderArgs(
		TEXT("kind"), OKReaderT(bIndependentCards ? TEXT("reader.cardinfo.kind_ok") : TEXT("reader.cardinfo.kind_native")),
		TEXT("source"), KindName(Selected.Header.Kind), TEXT("sex"), Selected.Sex,
		TEXT("personality"), Selected.Personality)) + TEXT("\n");
	Body += OKReaderMsg(TEXT("reader.cardinfo.head_hair"), OKReaderArgs(
		TEXT("head"), Selected.Face.HeadId, TEXT("front"), Selected.Hair.Front.Id, TEXT("back"), Selected.Hair.Back.Id,
		TEXT("side"), Selected.Hair.Side.Id, TEXT("extra"), Selected.Hair.Extension.Id)) + TEXT("\n");
	Body += OKReaderMsg(TEXT("reader.cardinfo.sliders"), OKReaderArgs(
		TEXT("face"), Selected.Face.ShapeValueFace.Num(), TEXT("body"), Selected.Body.ShapeValueBody.Num(),
		TEXT("clothes"), Selected.Outfits.Num() > 0 ? Selected.Outfits[0].Clothes.Num() : 0)) + TEXT("\n");
	Body += OKReaderMsg(TEXT("reader.cardinfo.uar"), OKReaderArgs(
		TEXT("uar"), Selected.Resolves.Num(), TEXT("outfit"), OutfitIndex)) + TEXT("\n");
	// An OK card is self-contained: it opens from its own okLc/okLt plus the shared resources and never looks for a
	// zipmod again (AGENTS.md「OK 卡自足」). So the sibling-zipmod scan belongs to original cards only — run on an OK
	// card it listed every recorded mod as "缺少同目錄 zipmod", which is not something an OK card can lack. A gap in an
	// OK card's own resources shows up as an error when it is opened, not as a missing-zipmod note on this page.
	if (bIndependentCards)
	{
		Body += OKReaderMsg(TEXT("reader.cardinfo.ok_mods"), OKReaderArgs(TEXT("count"), Selected.Resolves.Num())) + TEXT("\n");
		Body += OKReaderT(TEXT("reader.cardinfo.editable")) + TEXT("\n");
	}
	else
	{
		// Only the zipmods this card names, looked up in the installed index (never a scan of mods/ from here: this
		// runs on the game thread for every selection).
		LocalMods.BuildForCard(Entries[Index].Path, Selected.Resolves, &ModIndex);
		if (!LocalMods.GameRoot.IsEmpty() && !ModIndex.CoversModsDir(LocalMods.GameRoot / TEXT("mods")))
		{
			// A card inside a game installation (dragged in from its UserData/chara/female, say) while the index is
			// about another folder or not built yet: index that game's mods/ now, in the background.
			StartInstalledModIndex(LocalMods.GameRoot / TEXT("mods"));
			Body += TEXT("  ") + OKReaderMsg(TEXT("reader.cardinfo.indexing"), OKReaderArgs(TEXT("root"), LocalMods.GameRoot)) + TEXT("\n");
		}
		for (const FKKLocalModRequirement& Item : LocalMods.Resolve(Selected.Resolves))
		{
			// An FString: the word comes from the text table, whose buffer ends with this statement.
			const FString State = OKReaderT(Item.Status == EKKLocalModStatus::Found ? TEXT("reader.cardinfo.mod_found") :
				(Item.Status == EKKLocalModStatus::Conflict ? TEXT("reader.cardinfo.mod_conflict") : TEXT("reader.cardinfo.mod_missing")));
			Body += FString::Printf(TEXT("  [%s] %s\n"), *State, *Item.Guid);
		}
		for (const FString& Diagnostic : LocalMods.Diagnostics) Body += Diagnostic + TEXT("\n");
		Body += OKReaderT(TEXT("reader.cardinfo.editable")) + TEXT("\n");
	}
	TSet<FString> Seen;
	for (const FKKResolveInfo& Info : Selected.Resolves)
	{
		if (bIndependentCards) break;
		if (Seen.Contains(Info.ModID))
		{
			continue;
		}
		Seen.Add(Info.ModID);
		const bool bHave = ModIndex.Find(Info.ModID) != nullptr;
		Body += FString::Printf(TEXT("  %s %s\n"), *OKReaderT(bHave ? TEXT("reader.cardinfo.have") : TEXT("reader.cardinfo.lack")), *Info.ModID);
	}
	if (InspectorText)
	{
		InspectorText->SetText(FText::FromString(Body));
	}
	if (PreviewImage)
	{
		AnimatedPreviewTextures.Reset(); AnimatedPreviewDurations.Reset(); AnimatedPreviewElapsed=0; AnimatedPreviewFrame=INDEX_NONE;
		TArray<FKKPngFrame> Frames; FString AnimationError;
		const int32 PreviewGeneration=++AnimatedPreviewGeneration;PendingPreviewFrames.Reset();
		if (FKKAnimatedPng::Read(Selected.Header.PreviewPng,Frames,AnimatedPreviewPlays,AnimationError)&&!Frames.IsEmpty())
		{
			// Only the first frame is decoded here (an OK card shows it for 3 s); the others follow from a worker.
			// Until they arrive the preview stays on the first frame.
			if(UTexture2D* First=TextureFromPng(Frames[0].Png))
			{
				AnimatedPreviewTextures.Add(First);
				for(const auto& Frame:Frames)AnimatedPreviewDurations.Add(Frame.Seconds);
				for(int32 I=1;I<Frames.Num();++I)PendingPreviewFrames.Add(MoveTemp(Frames[I].Png));
				if(!PendingPreviewFrames.IsEmpty())
				{
					TWeakObjectPtr<UOKCharacterController> Weak(this);
					Async(EAsyncExecution::ThreadPool,[Weak,PreviewGeneration,Pngs=PendingPreviewFrames]()
					{
						IImageWrapperModule& Module=FModuleManager::GetModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
						TArray<TArray<uint8>> Raw;TArray<FIntPoint> Sizes;
						for(const TArray<uint8>& Png:Pngs)
						{
							TSharedPtr<IImageWrapper> Wrapper=Module.CreateImageWrapper(EImageFormat::PNG);TArray<uint8> Pixels;
							if(!Wrapper.IsValid()||!Wrapper->SetCompressed(Png.GetData(),Png.Num())||!Wrapper->GetRaw(ERGBFormat::BGRA,8,Pixels))break;
							Sizes.Add(FIntPoint(Wrapper->GetWidth(),Wrapper->GetHeight()));Raw.Add(MoveTemp(Pixels));
						}
						AsyncTask(ENamedThreads::GameThread,[Weak,PreviewGeneration,Raw=MoveTemp(Raw),Sizes=MoveTemp(Sizes),Expected=Pngs.Num()]()
						{
							UOKCharacterController* G=Weak.Get();
							if(!G||G->AnimatedPreviewGeneration!=PreviewGeneration||G->PendingPreviewFrames.IsEmpty())return;
							G->PendingPreviewFrames.Reset();
							for(int32 I=0;I<Raw.Num();++I)
							{
								UTexture2D* Tex=UTexture2D::CreateTransient(Sizes[I].X,Sizes[I].Y,PF_B8G8R8A8);if(!Tex)break;OKLogRuntimeTextureLife(TEXT("created(gallery-apng)"),Tex,0);
								FMemory::Memcpy(Tex->GetPlatformData()->Mips[0].BulkData.Lock(LOCK_READ_WRITE),Raw[I].GetData(),Raw[I].Num());
								Tex->GetPlatformData()->Mips[0].BulkData.Unlock();Tex->UpdateResource();G->AnimatedPreviewTextures.Add(Tex);
							}
							// A frame that did not decode ends the animation at the frames that did.
							if(Raw.Num()!=Expected||G->AnimatedPreviewTextures.Num()!=G->AnimatedPreviewDurations.Num())
								G->AnimatedPreviewDurations.SetNum(G->AnimatedPreviewTextures.Num());
						});
					});
				}
			}
		}
		UTexture2D* Tex=AnimatedPreviewTextures.IsEmpty()?TextureFromPng(Selected.Header.PreviewPng):AnimatedPreviewTextures[0].Get();
		if (Tex)
		{
			PreviewImage->SetBrushFromTexture(Tex, true);
		}
		else PreviewImage->SetBrush(FSlateBrush());
	}
	SyncShapeSliders();
}

void UOKCharacterController::SyncShapeSliders()
{
	// Writing values INTO the sliders must not come back out as edits: USlider's setter reaches the row's own change
	// handler, and selecting a card then applied all 96 of its numbers to the character still on screen (measured
	// 2026-11-23). The same flag the bone and physics rows already honour, held for the whole sync.
	TGuardValue<bool> Guard(bSyncingBoneControls,true);
	SyncBoneSliders();
	for (UOKShapeSlider* Slider : ShapeSliders)
	{
		if (!Slider)
		{
			continue;
		}
		const TArray<float>& Src = Slider->bBody ? Selected.Body.ShapeValueBody : Selected.Face.ShapeValueFace;
		const float V = Src.IsValidIndex(Slider->Index) ? Src[Slider->Index] : 0.5f;
		Slider->SetValue(V);
		Slider->RefreshValueLabel();
	}
}

void UOKCharacterController::OnSave()
{
	if(bAppearanceBusy||bPropertyBusy||bLoadInFlight)return;
	if(MaterializeAppearance([](UOKCharacterController* G){G->OnSave();}))return;
	if(bApngCaptureInFlight||bPortableSaveInFlight) return;
	if (Selected.OriginalBytes.Num() == 0 || !Entries.IsValidIndex(SelectedIndex))
	{
		return;
	}
	if (NicknameBox)
	{
		Selected.Nickname = NicknameBox->GetText().ToString();
	}
	const FString Directory = OutputDirectoryInput ? OutputDirectoryInput->GetText().ToString().TrimStartAndEnd() : FString();
	if (Directory.IsEmpty()) { if (InspectorText) InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.save.need_folder_short")))); return; }
	// A card saved as an OK card (no legacy okPv snapshot) is an APNG: the original card image for 3 s, then the
	// T-pose front, side and back views for 1 s each. Captured from the loaded 3D of this card and outfit first;
	// the save continues when the views are in (without a loaded 3D the card keeps its image).
	if(!bOkCardPreviewCaptured&&!OKPngHasChunk(Entries[SelectedIndex].Path,"okPv")&&IsValid(PreviewActor)
		&&PreviewCardPath==Entries[SelectedIndex].Path&&PreviewOutfitIndex==OutfitIndex)
	{
		ApplyPendingEditorMods();
		PreviewActor->ApplyShapes(Selected.Face.ShapeValueFace,Selected.Body.ShapeValueBody);
		bApngCaptureInFlight=true;SetIsEnabled(false);
		if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.capturing_views"))));
		const int32 PoseBefore=PreviewActor->PoseMode;
		TWeakObjectPtr<UOKCharacterController> Weak(this);
		OKCardPreviewCapture::BeginTPoseViews(PreviewActor,[Weak,PoseBefore](TArray<TArray<uint8>> Views,FString Error)
		{
			UOKCharacterController* Widget=Weak.Get();if(!Widget)return;
			Widget->bApngCaptureInFlight=false;Widget->SetIsEnabled(true);Widget->RestoreAnimationAfterCapture(PoseBefore);
			TArray<uint8> Preview;
			if(Error.IsEmpty()&&FKKAnimatedPng::BuildOkCardPreview(Widget->Selected.Header.PreviewPng,Views,Preview,Error))Widget->Selected.Header.PreviewPng=MoveTemp(Preview);
			else UE_LOG(LogTemp,Warning,TEXT("OK card APNG preview not made, keeping the card image: %s"),*Error);
			Widget->bOkCardPreviewCaptured=true;Widget->OnSave();Widget->bOkCardPreviewCaptured=false;
		});
		return;
	}
	// Everything from here to the background tail (轉成 OK 卡 / 保存服裝資源, each on the bar) runs on the game thread:
	// the zipmods copied beside the card, the resource pack, and the card itself written out. Timed so the log says
	// whether it crosses half a second, which is when it would need moving off the thread to be shown at all.
	const double WriteBegan=FPlatformTime::Seconds();
	ON_SCOPE_EXIT{UE_LOG(LogTemp,Verbose,TEXT("OK card save (game thread part): %.2fs"),FPlatformTime::Seconds()-WriteBegan);};
	const FString OutPath = UKKCardWorkspace::NewCardPath(FPaths::ConvertRelativePathToFull(Directory), Entries.IsValidIndex(SelectedIndex) ? Entries[SelectedIndex].Path : TEXT("card.png"));
	IFileManager::Get().MakeDirectory(*FPaths::GetPath(OutPath), true);
	FString Err;
	if (bIndependentCards && CopyZipmodsCheck && CopyZipmodsCheck->IsChecked())
	{
		LocalMods.BuildForCard(Entries[SelectedIndex].Path, Selected.Resolves, &ModIndex);
		if (!LocalMods.CopyFound(Selected.Resolves, FPaths::GetPath(OutPath), Err))
		{ if (InspectorText) InspectorText->SetText(FText::FromString(Err)); return; }
	}
	const FString SourcePack = FPaths::ChangeExtension(Entries[SelectedIndex].Path, TEXT("okpreview"));
    const FString OutputPack = FPaths::ChangeExtension(OutPath, TEXT("okpreview"));
    bool bCopiedPack = false;
    if (bIndependentCards && UKKCardWorkspace::PortableSourcePath(Entries[SelectedIndex].Path) == SourcePack)
    {
        if (IFileManager::Get().Copy(*OutputPack, *SourcePack, false) != COPY_OK)
        { if (InspectorText) InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.save.resources_failed")))); return; }
        bCopiedPack = true;
    }
    const bool bSaved = UKKCardWriter::SaveWithEdits(Selected, OutPath, Err);
    if (!bSaved && bCopiedPack) IFileManager::Get().Delete(*OutputPack);
	if (bSaved)
	{
		UKKCardWorkspace* Settings = GetMutableDefault<UKKCardWorkspace>(); Settings->OutputDirectory = Directory;
		Settings->bCopyLocalZipmods = CopyZipmodsCheck && CopyZipmodsCheck->IsChecked(); Settings->SaveConfig();
	}
 FString SavedMessage;{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),OutPath);SavedMessage=OKReaderMsg(TEXT("reader.save.saved"),Args);}
 // A card without a legacy okPv snapshot (an OK card, or an original KKS card) is saved as an OK card: made again from
 // the OK base library so its models list and pack match the edited card data.
 if(bSaved&&!OKPngHasChunk(OutPath,"okPv"))FinishOkCardSave(OutPath,SavedMessage);
 else if(bSaved)FinishPortableSave(Entries[SelectedIndex].Path,OutPath,SavedMessage,bIndependentCards);
 else if(InspectorText)InspectorText->SetText(FText::FromString(Err));
}

void UOKCharacterController::RestoreAnimationAfterCapture(int32 PoseBefore)
{
 if(!IsValid(PreviewActor))return;
 if(!SelectedStudioRow.IsNone()){FString StudioError;PreviewActor->SetStudioAnimation(AnimationCatalog,SelectedStudioRow,StudioError,SavedStudioOptions.X,SavedStudioOptions.Y,SavedStudioOptions.Z);}
 else if(!SelectedGameClip.IsEmpty())PreviewActor->SetGameAnimation(SelectedGameClip,true,NativeMakerAnimationRoots.FindRef(SelectedGameClip));
 else if(PoseBefore!=0)PreviewActor->SetPoseMode(PoseBefore);
}

void UOKCharacterController::DecodeRemainingPreviewFramesNow()
{
	if(PendingPreviewFrames.IsEmpty())return;
	++AnimatedPreviewGeneration;
	for(const TArray<uint8>& Png:PendingPreviewFrames){UTexture2D* Tex=TextureFromPng(Png);if(!Tex)break;AnimatedPreviewTextures.Add(Tex);}
	PendingPreviewFrames.Reset();
	if(AnimatedPreviewTextures.Num()!=AnimatedPreviewDurations.Num())AnimatedPreviewDurations.SetNum(AnimatedPreviewTextures.Num());
}

bool UOKCharacterController::OKPngHasChunk(const FString& Path,const ANSICHAR* Type)
{
 TArray<uint8> Bytes;if(!FFileHelper::LoadFileToArray(Bytes,*Path)||Bytes.Num()<8)return false;
 for(int64 Pos=8;Pos+12<=Bytes.Num();){
  const uint32 Len=(uint32(Bytes[Pos])<<24)|(uint32(Bytes[Pos+1])<<16)|(uint32(Bytes[Pos+2])<<8)|uint32(Bytes[Pos+3]);
  if(FMemory::Memcmp(&Bytes[Pos+4],Type,4)==0)return true;
  if(FMemory::Memcmp(&Bytes[Pos+4],"IEND",4)==0)return false;
  Pos+=12+int64(Len);
 }
 return false;
}

void UOKCharacterController::FinishOkCardSave(const FString& Output,const FString& Message)
{
 bPortableSaveInFlight=true;
 if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.save.converting_ok"))));
 const TWeakObjectPtr<UOKCharacterController> Weak(this);
 // On the progress bar until the last of these lambdas is destroyed, whichever way it ends (OKBusyProgress.h).
 const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.save.busy_ok_card")));
 Async(EAsyncExecution::ThreadPool,[Weak,Output,Message,Busy](){
  FString Summary;const double Start=FPlatformTime::Seconds();
  const bool Made=FOkSession::MakeOkCard(Output,Output,Summary);
  UE_LOG(LogTemp,Display,TEXT("OK card save made=%d seconds=%.3f output=%s summary=%s"),Made,FPlatformTime::Seconds()-Start,*Output,*Summary);
  // A bred child that depends on her parents stays that way, and the message says so: a save must never quietly turn
  // the small card that needs her parents into the whole one that does not (ffi.rs `depends=parents`, 2026-11-28).
  const bool Depends=Summary.Contains(TEXT("depends=parents"));
  const FString Note=Made?OKReaderT(Depends?TEXT("reader.save.made_ok_card_depends"):TEXT("reader.save.made_ok_card"))
   :OKReaderT(TEXT("reader.save.ok_convert_failed"))+Summary;
  AsyncTask(ENamedThreads::GameThread,[Weak,Output,Message,Note,Made,Depends,Busy](){
   // The mods' card data goes in last: the OK card is made again from the file above (okMx carried over).
   if(auto* Widget=Weak.Get())OKReaderMods::Saved(Widget,Output);
   // Made here is not yet known to open anywhere else: said so, and looked into behind the player (OKCardSelfCheck.h). A
   // child who depends on her parents opens through their cards and is not looked at.
   const bool Check=Made&&!Depends;const FString Shown=Message+Note+(Check?OKReaderT(TEXT("reader.save.checking")):FString());
   if(auto* Widget=Weak.Get()){Widget->bPortableSaveInFlight=false;if(Widget->InspectorText)Widget->InspectorText->SetText(FText::FromString(Shown));}
   if(auto* Widget=Weak.Get())Widget->ScreenNote(1,10.f,Made?FColor::Green:FColor::Yellow,Shown);
   if(auto* Widget=Weak.Get();Widget&&Check)OKCardSelfCheck::Begin(Widget,Output,Message+Note);
  });
 });
}

void UOKCharacterController::FinishPortableSave(const FString& Source,const FString& Output,const FString& Message,bool CopyStates)
{
 if(!CopyStates){OKReaderMods::Saved(this,Output);if(InspectorText)InspectorText->SetText(FText::FromString(Message));return;}
 bPortableSaveInFlight=true;
 if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.save.saving_clothes"))));
 const TWeakObjectPtr<UOKCharacterController> Weak(this);
 const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.save.busy_clothes")));
 Async(EAsyncExecution::ThreadPool,[Weak,Source,Output,Message,Busy](){
  FString Warning;const double Start=FPlatformTime::Seconds();
  const bool Copied=FOkSession::CopyPortableClothingStates(Source,Output,Warning);
  if(!Copied)Warning=OKReaderT(TEXT("reader.save.clothes_failed"))+Warning;
  UE_LOG(LogTemp,Display,TEXT("Portable save resources copied=%d background_seconds=%.3f output=%s warning=%s"),Copied,FPlatformTime::Seconds()-Start,*Output,*Warning);
  // An OK card saved again carries on what it had: whether it opens on its own is looked into too (OKCardSelfCheck.h).
  // The older format (okPv) opens another way and is not.
  const bool Check=!OKPngHasChunk(Output,"okPv");
  AsyncTask(ENamedThreads::GameThread,[Weak,Output,Message,Warning,Copied,Check,Busy](){
   if(auto* Widget=Weak.Get())OKReaderMods::Saved(Widget,Output);
   const FString Shown=Message+Warning+(Check?OKReaderT(TEXT("reader.save.checking")):FString());
   if(auto* Widget=Weak.Get()){Widget->bPortableSaveInFlight=false;if(Widget->InspectorText)Widget->InspectorText->SetText(FText::FromString(Shown));}
   if(auto* Widget=Weak.Get())Widget->ScreenNote(1,10.f,Copied?FColor::Green:FColor::Yellow,Shown);
   if(auto* Widget=Weak.Get();Widget&&Check)OKCardSelfCheck::Begin(Widget,Output,Message+Warning);
  });
 });
}

// OK_AUTO_SEQUENCE="~8,C041,@1,@2,C042,#3,#Demo": after the current load settles, open the named card, switch to outfit N,
// select animation menu option N or the first containing the text (#), or idle N seconds (~N), one step at a time,
// logging the wall time of each (load and animation-switch measurements without UI automation).
void UOKCharacterController::TickAutoSequence()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryAutoSequence);
 if(!bAutoSequenceInit){
  bAutoSequenceInit=true;
  FPlatformMisc::GetEnvironmentVariable(TEXT("OK_AUTO_SEQUENCE")).ParseIntoArray(AutoSequence,TEXT(","));
  AutoSequenceAt=0;
 }
 if(AutoSequence.IsEmpty()||bLoadInFlight||bAppearanceBusy||bPropertyBusy||IsValid(PreparingPreview)||Entries.IsEmpty()||bAnimationPreparing||PendingAnimationKind>=0)return;
 const double Now=FPlatformTime::Seconds();
 if(AutoSequenceAt>0){UE_LOG(LogTemp,Display,TEXT("OKGUI_SEQ done ms=%.3f"),(Now-AutoSequenceAt)*1000.);AutoSequenceAt=-Now;return;}
 // Let the finished character render a moment before the next step.
 if(AutoSequenceAt<0&&Now+AutoSequenceAt<1.5)return;
 const FString Step=AutoSequence[0].TrimStartAndEnd();AutoSequence.RemoveAt(0);
 UE_LOG(LogTemp,Display,TEXT("OKGUI_SEQ step=%s"),*Step);
 // "~N": idle N seconds (a user looking at the card list) before the next step.
 if(Step.StartsWith(TEXT("~"))){AutoSequenceAt=-(Now+FCString::Atod(*Step+1)-1.5);return;}
 // "^B:DX:DY": drag the orbit camera with mouse buttons B (1 rotate, 2 height/distance, 4 pan); "^0:N" wheel N notches.
 if(Step.StartsWith(TEXT("^"))){TArray<FString> V;Step.Mid(1).ParseIntoArray(V,TEXT(":"));
  if(IsValid(PreviewActor)&&V.Num()>=2){const int32 B=FCString::Atoi(*V[0]);if(B==0)PreviewActor->OrbitZoom(FCString::Atof(*V[1]));else if(V.Num()>=3)PreviewActor->OrbitMouse(uint8(B),FCString::Atof(*V[1]),FCString::Atof(*V[2]));}
  AutoSequenceAt=-(Now-1.5);return;}
 // "!CMD": a console command (a cvar, stat, HighResShot, startfpschart) at this point of the sequence.
 if(Step.StartsWith(TEXT("!"))){if(APlayerController* PC=GetOwningPlayer())PC->ConsoleCommand(Step.Mid(1));else if(GEngine)GEngine->Exec(GetWorld(),*Step.Mid(1));AutoSequenceAt=-(Now-1.5);return;}
 AutoSequenceAt=Now;
 if(Step.StartsWith(TEXT("@"))){
  if(!IsValid(PreviewActor)){AutoSequenceAt=0;return;}
  const int32 N=FMath::Max(Selected.Outfits.Num(),1);OutfitIndex=FMath::Clamp(FCString::Atoi(*Step+1),0,N-1);RefreshOutfitList();OnLoad3D();return;
 }
 if(Step.StartsWith(TEXT("#"))){
  if(!IsValid(PreviewActor)||!GameClipCombo||GameClipCombo->GetOptionCount()<2){UE_LOG(LogTemp,Warning,TEXT("OKGUI_SEQ no animation options"));AutoSequenceAt=0;return;}
  const FString Want=Step.Mid(1);FString Option;
  if(Want==TEXT("?")){for(int32 i=1;i<GameClipCombo->GetOptionCount();++i)UE_LOG(LogTemp,Display,TEXT("OKGUI_SEQ option %d=%s"),i,*GameClipCombo->GetOptionAtIndex(i));AutoSequenceAt=0;return;}
  if(Want.IsNumeric())Option=GameClipCombo->GetOptionAtIndex(FMath::Clamp(FCString::Atoi(*Want),1,GameClipCombo->GetOptionCount()-1));
  else for(int32 i=1;i<GameClipCombo->GetOptionCount()&&Option.IsEmpty();++i)if(GameClipCombo->GetOptionAtIndex(i).Contains(Want))Option=GameClipCombo->GetOptionAtIndex(i);
  if(Option.IsEmpty()){UE_LOG(LogTemp,Warning,TEXT("OKGUI_SEQ animation not found: %s (%d options)"),*Want,GameClipCombo->GetOptionCount());AutoSequenceAt=0;return;}
  UE_LOG(LogTemp,Display,TEXT("OKGUI_SEQ animation option=%s"),*Option);
  // The combo's selection handler starts the preparation; an unchanged selection would not fire it.
  if(GameClipCombo->GetSelectedOption()==Option)BeginAnimationPreparation(1,Option,ESelectInfo::Direct);else GameClipCombo->SetSelectedOption(Option);return;
 }
 for(int32 i=0;i<Entries.Num();++i)if(Entries[i].FileName.Contains(Step)||Entries[i].Path.Contains(Step)){SelectIndex(i);OnLoad3D();return;}
 UE_LOG(LogTemp,Warning,TEXT("OKGUI_SEQ card not found: %s"),*Step);AutoSequenceAt=0;
}

static bool OKFrameGraphEnabled()
{
    static int32 Enabled = -1;
    if (Enabled < 0) Enabled = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_FRAME_GRAPH")) == TEXT("1") ? 1 : 0;
    return Enabled == 1;
}

// Wall time is the gap since the previous tick (what stat unitgraph draws as Frame).
// Game/Draw/GPU are the engine's raw unit times for that same gap. Sampling starts
// only after the progressive materials are in place, then again across a product sweep.
static void OKNoteFrameGraph(UOKCharacterController* Self, float DeltaSeconds)
{
    if (!OKFrameGraphEnabled()) return;
    if (!IsValid(Self->PreviewActor) || !Self->PreviewActor->Session.IsOpen() || Self->bLoadInFlight) return;
    if (!Self->PreviewActor->PendingPreviewMaterials.IsEmpty()) return;
    struct FSample { float Wall, Game, Draw, Gpu; };
    static int32 Warm = 0, Phase = 0, Count = 0, Over8 = 0, Over16 = 0, Logged = 0;
    static TArray<FSample> Samples;
    if (Phase >= 3) return;
    if (Phase == 0)
    {
        if (++Warm < 180) return;
        Phase = 1; Count = 0; Over8 = 0; Over16 = 0; Logged = 0; Samples.Reset(); Samples.Reserve(400);
        UE_LOG(LogTemp, Display, TEXT("OK frame graph idle begin frame=%llu"), GFrameCounter);
    }
    FSample S;
    S.Wall = DeltaSeconds * 1000.f; S.Game = -1.f; S.Draw = -1.f; S.Gpu = -1.f;
    if (UWorld* World = Self->GetWorld())
        if (UGameViewportClient* Viewport = World->GetGameViewport())
            if (FStatUnitData* Stat = Viewport->GetStatUnitData())
            {
                S.Game = Stat->RawGameThreadTime; S.Draw = Stat->RawRenderThreadTime; S.Gpu = Stat->RawGPUFrameTime[0];
            }
    if (S.Wall > 8.f) ++Over8;
    if (S.Wall > 16.f) ++Over16;
    if (S.Wall > 12.f && Logged < 12)
    {
        ++Logged;
        UE_LOG(LogTemp, Display, TEXT("OK frame spike phase=%d i=%d wall=%.1f game=%.1f draw=%.1f gpu=%.1f"),
            Phase, Count, S.Wall, S.Game, S.Draw, S.Gpu);
    }
    Samples.Add(S);
    const int32 Need = Phase == 1 ? 400 : 500;
    if (++Count < Need) return;
    TArray<float> Wall, Game, Draw, Gpu;
    Wall.Reserve(Samples.Num()); Game.Reserve(Samples.Num()); Draw.Reserve(Samples.Num()); Gpu.Reserve(Samples.Num());
    for (const FSample& Item : Samples) { Wall.Add(Item.Wall); Game.Add(Item.Game); Draw.Add(Item.Draw); Gpu.Add(Item.Gpu); }
    Wall.Sort(); Game.Sort(); Draw.Sort(); Gpu.Sort();
    const int32 N = Wall.Num();
    const TCHAR* Name = Phase == 1 ? TEXT("idle") : TEXT("sweep");
    UE_LOG(LogTemp, Display, TEXT("OK frame graph %s n=%d wall_p50=%.2f wall_p95=%.2f wall_max=%.2f game_p95=%.2f draw_p95=%.2f gpu_p95=%.2f over8=%d over16=%d"),
        Name, N, Wall[N / 2], Wall[(N * 95) / 100], Wall.Last(), Game[(N * 95) / 100], Draw[(N * 95) / 100], Gpu[(N * 95) / 100], Over8, Over16);
    if (Phase == 1)
    {
        FString Error;
        Self->PreviewActor->SetActorTickEnabled(true);
        const bool Started = Self->PreviewActor->BeginProductCloseup(FString(), nullptr, 3.f, Error);
        UE_LOG(LogTemp, Display, TEXT("OK frame graph sweep begin ok=%d %s"), Started ? 1 : 0, *Error);
        Phase = 2; Count = 0; Over8 = 0; Over16 = 0; Logged = 0; Samples.Reset(); Samples.Reserve(500);
        return;
    }
    Phase = 3;
}

void UOKCharacterController::NativeTick(const FGeometry& Geometry,float DeltaSeconds)
{
	Super::NativeTick(Geometry,DeltaSeconds);
	if((CharacterStyle!=0.f||CharacterFaceStyle!=0.f)&&StyledActor!=PreviewActor)ApplyCharacterStyle();
	ApplyLighting(false);
	TickAppearanceCatalogStatus();
	TickEyeOverlayWatch();
	TickColourPicker();
	TickLiveEdit();
 // The shown character solves its next frame while this one draws; the interaction scene and paired playback pose it themselves.
 if(IsValid(PreviewActor))PreviewActor->bAsyncNativePose=!InteractionWidget&&!InteractionScene&&!PairedPlayback;
    OKNoteFrameGraph(this, DeltaSeconds);
 if(ReaderScreen)ReaderScreen->Tick(DeltaSeconds);
 TickFpsText();
 TickEyeMode();
 TickCharacterMCP();
 TickCardListMetadata();
 // Coalesce input within a frame, never wait for the user to stop dragging.
 if(bEditorModsDirty)ApplyPendingEditorMods();
 TickPreviewPreparation();
 TickAutoSequence();
 // The first load used to pay the animation catalogue asset load (~0.6 s); take it once the reader is idle.
 if(!bAnimationCatalogPrewarmed&&!bLoadInFlight&&!IsValid(PreparingPreview)&&GetWorld()&&GetWorld()->GetTimeSeconds()>1.){
  bAnimationCatalogPrewarmed=true;if(!AnimationCatalog)AnimationCatalog=UKKAnimationCatalog::LoadDefaultCatalog();
 }
 // The progressive-material stand-in parents compile once per process; the first card waited ~0.4 s for them.
 if(!bPreviewParentsPrewarmed&&bAnimationCatalogPrewarmed&&!bLoadInFlight&&!IsValid(PreparingPreview))
  bPreviewParentsPrewarmed=AKKPreviewActor::PrewarmPreviewMaterialParents(GetWorld());
 // An OK card's animation menu lists the imported shared clips; the first listing loads those assets (~0.27 s on
 // the game thread). Load them while idle instead of inside the first card's load.
 if(!bSharedClipsPrewarmed&&bPreviewParentsPrewarmed&&!bLoadInFlight&&!IsValid(PreparingPreview)){
  bSharedClipsPrewarmed=true;FOkSession::ImportedSharedClipNames(FString());
 }
 if(IsValid(PreviewActor)){
  PreviewActor->TickProgressiveMaterials();
  if(PreviewActor->bClothingHidden)for(UMeshComponent* Component:PreviewActor->HiddenClothingComponents)if(IsValid(Component))Component->SetVisibility(false,false);
 }
 TickBusyProgress();
 TickClothingPreviews();
 TickNeighborPreload();
 if(!InteractionWidget&&!InteractionScene&&!PairedPlayback)OKReaderMods::Pointer(this,PreviewActor,DeltaSeconds);
 if(VideoMotionPanel)VideoMotionPanel->Tick();
 // Video pair: the partner owns the clock. A reloaded main character drops its first
 // (hitched) frame, so copy the clock every frame; both then advance by the same delta.
 if(bVideoPairActive&&IsValid(PreviewActor)&&IsValid(PartnerActor)&&PreviewActor->PoseMode==2&&PartnerActor->PoseMode==2&&PreviewActor->IsActorTickEnabled()&&PartnerActor->IsActorTickEnabled())
  PreviewActor->AnimPhase=PartnerActor->AnimPhase;
 if(AnimationStatus&&FPlatformTime::Seconds()>=VideoClipLabelAt){
  VideoClipLabelAt=FPlatformTime::Seconds()+.05;
  const FString Label=VideoClipTimeLabel();if(!Label.IsEmpty())ShowAnimationStatus(Label);
 }
 if(bEditorDisplayDirty&&FPlatformTime::Seconds()-EditorDisplayChangedAt>=.5)SaveEditorDisplaySettings();
    if(!InteractionWidget&&PreviewActor&&PreviewActor->Session.IsPortable())TryStartPreparedPair();
    AKKPreviewActor* SpeechActor=IsValid(PairedPlayback)&&Selected.Sex!=1?PartnerActor.Get():PreviewActor.Get();
    if(bSpeechWasPlaying&&IsValid(SpeechActor)){
        // Paired playback turns actor tick off and advances the female mouth itself.
        if(!IsValid(PairedPlayback)&&!SpeechActor->IsActorTickEnabled()) SpeechActor->AdvanceSpeech();
        if(!SpeechActor->IsSpeaking()){
            bSpeechWasPlaying=false;if(SpeechStatus)SpeechStatus->SetText(FText::FromString(OKReaderT(TEXT("reader.load.speech_done"))));
        }
    }
	if(!PreviewImage||AnimatedPreviewTextures.IsEmpty())return;
	AnimatedPreviewElapsed+=DeltaSeconds;
	const int32 Frame=FKKAnimatedPng::FrameAt(AnimatedPreviewDurations,AnimatedPreviewElapsed,AnimatedPreviewPlays);
	if(Frame!=AnimatedPreviewFrame&&AnimatedPreviewTextures.IsValidIndex(Frame))
	{AnimatedPreviewFrame=Frame;PreviewImage->SetBrushFromTexture(AnimatedPreviewTextures[Frame],true);}
}

void UOKCharacterController::OnSaveApng()
{
	if(bAppearanceBusy||bPropertyBusy||bLoadInFlight)return;
	if(MaterializeAppearance([](UOKCharacterController* G){G->OnSaveApng();}))return;
	auto Report=[this](const FString& Text){if(InspectorText)InspectorText->SetText(FText::FromString(Text));ScreenNote(1,8.f,FColor::Cyan,Text);};
	if(bApngCaptureInFlight||bPortableSaveInFlight)return;
	if(!Entries.IsValidIndex(SelectedIndex)||!IsValid(PreviewActor)||PreviewCardPath!=Entries[SelectedIndex].Path||PreviewOutfitIndex!=OutfitIndex)
	{Report(OKReaderT(TEXT("reader.save.need_3d")));return;}
	// 另存 means save: a card that cannot become an APNG (an original KKS card, or one still using an external
	// okpreview) is saved as the plain KKS card instead, which is what the person pressing 另存新檔 wants. Telling
	// them to press the button next to it was handing them our own internal distinction
	// (Docs/READER_WALKTHROUGH_FINDINGS_20261128.md UI-2).
	if(!PreviewActor->Session.IsPortable())
	{SaveKksCard(OKReaderT(TEXT("reader.save.not_ok_card")));return;}
	if(UKKCardWorkspace::PortableSourcePath(Entries[SelectedIndex].Path)!=Entries[SelectedIndex].Path)
	{SaveKksCard(OKReaderT(TEXT("reader.save.external_preview")));return;}
	const FString Directory=OutputDirectoryInput?OutputDirectoryInput->GetText().ToString().TrimStartAndEnd():FString();
	if(Directory.IsEmpty()){Report(OKReaderT(TEXT("reader.save.need_folder")));return;}
	const FString Output=UKKCardWorkspace::NewCardPath(FPaths::ConvertRelativePathToFull(Directory),Entries[SelectedIndex].Path);
	IFileManager::Get().MakeDirectory(*FPaths::GetPath(Output),true);
	const FString SourceCardPath=Entries[SelectedIndex].Path;
	FKKCharacterFile Card=Selected;
	if(NicknameBox)Card.Nickname=NicknameBox->GetText().ToString();
	ApplyPendingEditorMods();
 PreviewActor->ApplyShapes(Card.Face.ShapeValueFace,Card.Body.ShapeValueBody);
	// Copy the shaped session now; the remesh runs on a worker after the card is saved.
	FString LowPolyError;
	auto LowPoly=FOkLowPoly::Capture(PreviewActor->Session,LowPolyError);
	bApngCaptureInFlight=true;SetIsEnabled(false);Report(OKReaderT(TEXT("reader.load.capturing_views")));
	TWeakObjectPtr<UOKCharacterController> Weak(this);
	const int32 PoseBefore=PreviewActor->PoseMode;
	OKCardPreviewCapture::BeginTPoseViews(PreviewActor,[Weak,PoseBefore,Card=MoveTemp(Card),Output,SourceCardPath,LowPoly,LowPolyError](TArray<TArray<uint8>> Views,FString Error) mutable
	{
		// This callback is on the game thread (it enables the widgets again below). Composing the APNG and writing the
		// card out is tens of megabytes of PNG encode and file IO -- 38.5 MB for a crowd card, 156.6 MB for the
		// biggest -- and it used to run right here: the reader froze for it, and with the capture's own bars already
		// ended and 保存服裝資源's not yet begun, nothing was on the progress bar for that window. Both steps are pure
		// data (KKCard links no Rust session and no thread-local game root; IKKDeferredCardPreview requires writers to
		// work on a save worker), so they go to one and the bar covers them. Docs/READER_BUSY_PROGRESS.md.
		// The widgets stay disabled and bApngCaptureInFlight stays true until the write finishes, as before.
		const auto WriteBusy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.save.busy_apng")));
		Async(EAsyncExecution::ThreadPool,[Weak,PoseBefore,Card=MoveTemp(Card),Views=MoveTemp(Views),Output,SourceCardPath,LowPoly,LowPolyError,Error,WriteBusy]() mutable
		{
		TArray<uint8> Preview;
		bool Saved=false;
		const double WriteBegan=FPlatformTime::Seconds();
		if(Error.IsEmpty()&&FKKAnimatedPng::BuildOkCardPreview(Card.Header.PreviewPng,Views,Preview,Error))
		{Card.Header.PreviewPng=MoveTemp(Preview);Saved=UKKCardWriter::SaveWithEdits(Card,Output,Error);}
		UE_LOG(LogTemp,Display,TEXT("APNG card write (worker): saved=%d seconds=%.3f output=%s"),Saved,FPlatformTime::Seconds()-WriteBegan,*Output);
        FString Message=Error;
        if(Saved){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Output);Message=OKReaderMsg(TEXT("reader.save.apng_saved"),Args);}
        AsyncTask(ENamedThreads::GameThread,[Weak,PoseBefore,Output,SourceCardPath,LowPoly,LowPolyError,Message,Saved,WriteBusy]()
        {
        if(auto* Widget=Weak.Get()){
         Widget->bApngCaptureInFlight=false;Widget->SetIsEnabled(true);Widget->RestoreAnimationAfterCapture(PoseBefore);
         if(Saved)Widget->FinishPortableSave(SourceCardPath,Output,Message,true);
         else if(Widget->InspectorText)Widget->InspectorText->SetText(FText::FromString(Message));
        }
        if(!Saved)return;
        if(!LowPoly){UE_LOG(LogTemp,Warning,TEXT("APNG low-poly skipped: %s"),*LowPolyError);return;}
        const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.load.busy_lowpoly")));
        Async(EAsyncExecution::ThreadPool,[Weak,LowPoly,Output,Busy]()
        {
            FString Summary,Error;
            const bool Good=LowPoly->Export(Output,0,Summary,Error);
            AsyncTask(ENamedThreads::GameThread,[Weak,Good,Summary,Error,Output,Busy]()
            {
                auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),FOkLowPoly::GlbPath(Output));
                Args->SetStringField(TEXT("summary"),Summary);Args->SetStringField(TEXT("why"),Error);
                const FString Line=OKReaderMsg(Good?TEXT("reader.save.lowpoly_done"):TEXT("reader.save.lowpoly_failed"),Args);
                UE_LOG(LogTemp,Display,TEXT("APNG low-poly %s: %s"),Good?TEXT("PASS"):TEXT("FAILED"),*Line);
                if(auto* Noted=Weak.Get())Noted->ScreenNote(2,8.f,Good?FColor::Cyan:FColor::Orange,Line);
                auto* Widget=Weak.Get();
                if(Widget&&Widget->InspectorText)
                    Widget->InspectorText->SetText(FText::FromString(Widget->InspectorText->GetText().ToString()+TEXT("\n")+Line));
            });
        });
        });
		});
	});
}

struct FOkAsyncLoad
{
	FString Mods;FVector2D Physics;
	// The selected card's sliders, applied on the worker so FinishPreparedPreview need not re-shape on the game thread.
	TArray<float> ShapeFace,ShapeBody;
	FString PairJson;
	FOkSession Session;
	bool bOk = false;
	FString Err;
};

FString UOKCharacterController::PortableGallerySignature(const FString& CardPath)
{
 const FString Source=UKKCardWorkspace::LoadableSourcePath(CardPath);if(Source.IsEmpty())return FString();
 const auto Card=IFileManager::Get().GetStatData(*CardPath),Pack=IFileManager::Get().GetStatData(*Source);if(!Card.bIsValid||!Pack.bIsValid)return FString();
 FString Canonical=FPaths::ConvertRelativePathToFull(Source);FPaths::NormalizeFilename(Canonical);
 return FString::Printf(TEXT("%s|%lld|%lld|%lld|%lld"),*Canonical,Card.FileSize,Card.ModificationTime.GetTicks(),Pack.FileSize,Pack.ModificationTime.GetTicks());
}

static TAutoConsoleVariable<int32> CVarOKReaderReleaseSources(TEXT("ok.Reader.ReleaseSources"),-1,
	TEXT("What a card's open left parsed is let go when another card opens. -1: on a low-memory PC (OKRuntimeLowMemory), 0: never, 1: always."));
static bool OKReleaseSourcesOnCardChange(){const int32 V=CVarOKReaderReleaseSources.GetValueOnGameThread();return V<0?OKRuntimeLowMemory():V!=0;}

void UOKCharacterController::OnLoad3D()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryLoad3D);
 StartLoad3D(false);
}

static FString OKCardOfAnotherGame(const FString& Root,const FString& Card);
void UOKCharacterController::StartLoad3D(bool bAppearanceGeometryOnly)
{
	OKKeepLiveFaces(true);	// her makeup sliders draw her face again from what this open composited it from
	OKKeepLiveBodies(true);	// the body page's sliders draw her skin again from what this open composited it from
 if(bAppearanceBusy)return;
 if(MaterializeAppearance([bAppearanceGeometryOnly](UOKCharacterController* G){G->StartLoad3D(bAppearanceGeometryOnly);}))return;
	if (bIndependentCards && (!Entries.IsValidIndex(SelectedIndex) ||
        UKKCardWorkspace::LoadableSourcePath(Entries[SelectedIndex].Path).IsEmpty()))
    {
        if (InspectorText) InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.need_portable_png"))));
        return;
    }
	KeepPartnerForReload();
	ApplyClickInputMode();
	UWorld* World = GetWorld();
	if (!World)
	{
		return;
	}
	if (bLoadInFlight)
	{
		if (GEngine)
		{
			ScreenNote(1, 2.f, FColor::Yellow, OKReaderT(TEXT("reader.load.loading_wait")));
		}
		RestorePairAfterReload();
		return;
	}
	const FString ClothesEnv = FString::Printf(TEXT("%u,%u,%u,%u,%u,%u,%u,%u,%u"),
		ClothesStates[0], ClothesStates[1], ClothesStates[2], ClothesStates[3], ClothesStates[4],
		ClothesStates[5], ClothesStates[6], ClothesStates[7], ClothesStates[8]);
	// Which game this card opens against: its own installation when it sits inside one (that is where its zipmods
	// are), else the folder in the settings. The cached clothing previews are keyed by it, so it is decided here.
	FString EffectiveGameRoot;
	if(!bIndependentCards)
	{
		// KKChooseGameRoot decides it, and KKLocalMods.spec covers it (including the game folder being renamed between
		// two opens). Nothing is remembered from the last card and no path is guessed.
		const UKKGameRoot* Configured=UKKGameRoot::Get();
		const FKKGameRootChoice Choice=KKChooseGameRoot(Configured?Configured->Root:FString(),LocalMods.GameRoot);
		EffectiveGameRoot=Choice.Root;
		if(Choice.bFromCard)
		{
			// A card dragged in from D:/KoikatuSunshine’s own UserData/chara/female while the settings named
			// D:/XKoikatuSunshine (nowhere) found 1 of its 19 zipmods and wore the missing-texture green (2026-11-24).
			UE_LOG(LogTemp,Display,TEXT("OK load3d: the card’s own game %s is used, not the folder in the settings (%s)"),
				*Choice.Root,Configured&&!Configured->Root.IsEmpty()?*Configured->Root:TEXT("<not set>"));
			if(Choice.bConfiguredMissing||!Configured||Configured->Root.IsEmpty())
			{
				// Nothing usable was set, so this is the game folder from now on: the next card, from wherever, finds the
				// same mods/ without the user typing a path. A folder the user chose themselves is never replaced.
				UKKGameRoot::SetUserRoot(Choice.Root);
				if(ReaderScreen)ReaderScreen->RefreshGameRootPage();
			}
		}
		if(Choice.bConfiguredMissing)
		{
			// Set, but not there (renamed, moved, or a setting carried over from another machine): say so. The card
			// still opens -- from the base library and whatever zipmods sit beside it -- so its mod clothes would
			// otherwise come out wrong in silence.
			const FString Gone=Configured?Configured->Root:FString();
			if(Choice.bFromCard)
				{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("set"),Gone);Args->SetStringField(TEXT("used"),Choice.Root); ScreenNote(9,8.f,FColor::Cyan,OKReaderMsg(TEXT("reader.load.game_gone_use_card"),Args));}
			else
				{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Gone); ScreenNote(9,10.f,FColor::Orange,OKReaderMsg(TEXT("reader.load.no_mods_folder"),Args));}
			UE_LOG(LogTemp,Warning,TEXT("OK load3d: the game folder in the settings has no mods/: %s"),*Gone);
		}
		// **Nobody has said where the game is, or what is set is not an installation.** The first is every first open
		// of a fresh package: 拾光 came out with 26 parts and the original's default brown hair while seven mods were
		// called missing -- five of them installed on that very machine. The second is how a wrong answer used to
		// stick: the settings held `E:/OpenKoikatsu`, this checkout, and every card after it looked for its zipmods in
		// a tree that has none (both 2026-12-17). So a folder that is not an installation (`abdata` + `UserData`) is
		// treated as nothing set and searched past -- `ok_discover_installation` decides that, and answers "nothing to
		// find" for a real one. It searches no disk; it asks the card's own folder, then the index's `meta.mods_dir`.
		// Also covers the game being moved, which leaves the old path behind in the settings.
		{
			// `CardPath` is decided further down; in this branch it is the selected entry's own path.
			const FString CardHere=Entries.IsValidIndex(SelectedIndex)?Entries[SelectedIndex].Path:FString();
			const FString Before=EffectiveGameRoot;
			FString Found,How,Why;
			if(FOkSession::DiscoverInstallation(CardHere,EffectiveGameRoot,Found,How,Why))
			{
				EffectiveGameRoot=Found;
				UKKGameRoot::SetUserRoot(Found);
				if(ReaderScreen)ReaderScreen->RefreshGameRootPage();
				UE_LOG(LogTemp,Display,TEXT("OK load3d: the game folder was %s; using %s (%s)"),
					Before.IsEmpty()?TEXT("not set"):*FString::Printf(TEXT("%s, which is not an installation"),*Before),*Found,*How);
				auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("path"),Found);Args->SetStringField(TEXT("how"),How);
				ScreenNote(9,8.f,FColor::Yellow,OKReaderMsg(TEXT("reader.load.game_root_found"),Args));
			}
			// Nothing was found. With a real installation set that is the normal answer ("nothing to find") and must
			// stay silent; it is only worth saying when the reader is left with no game at all.
			else if(EffectiveGameRoot.IsEmpty())
			{
				UE_LOG(LogTemp,Warning,TEXT("OK load3d: no game folder is set and none could be found (%s); the card opens from the base library alone"),*Why);
				ScreenNote(9,10.f,FColor::Orange,OKReaderT(TEXT("reader.load.game_root_unset")));
			}
		}
		// **A card of the other game is no longer stopped here.** It used to be: the open could only read that game's
		// vanilla data out of that game's installation, so a Koikatsu 1 card on a machine with only Sunshine was told
		// 「到 設定 › 遊戲目錄 指到 Koikatsu 1 的安裝」 -- an installation the player does not have, which is a card
		// that never opens (the user, 2026-12-17: 「不需要kk1就要可以讀取才對」). Now the open picks the library of the
		// card's own game (`oklib::library_for_card_game`, base_kk1 beside base_v1), so the id lists it reads are its
		// own and there is nothing left to refuse. The mods it names are still looked for in whatever installation is
		// set, by the index built from that installation. The static-extraction guard further down stays: that one
		// only speaks when the open has *already* failed, and it keeps a failure from coming back as 「已載入3D」.
	}
	if(!EffectiveGameRoot.IsEmpty())
	{
		const FString Mods=OKInstalledModsPath(EffectiveGameRoot/TEXT("mods"));
		if(FPaths::DirectoryExists(Mods)&&(!AttemptedModIndexDirs.Contains(Mods)||UpdatingModIndexDir==Mods))
		{
			StartInstalledModIndex(Mods);
			if(bModReindexInFlight)
			{
				RestorePairAfterReload();
				bLoadInFlight=true;
				PendingModIndexOpen=[this,bAppearanceGeometryOnly](){
					bLoadInFlight=false;
					StartLoad3D(bAppearanceGeometryOnly);
				};
				return;
			}
		}
	}
	PendingPreviewResourceSignature=Entries.IsValidIndex(SelectedIndex)?PortableGallerySignature(Entries[SelectedIndex].Path):FString();
	if(PendingPreviewResourceSignature.IsEmpty()&&Entries.IsValidIndex(SelectedIndex)){
        const FString Path=FPaths::ConvertRelativePathToFull(Entries[SelectedIndex].Path);const auto Stat=IFileManager::Get().GetStatData(*Path);
        if(Stat.bIsValid)PendingPreviewResourceSignature=FString::Printf(TEXT("%s|%lld|%lld"),*Path,Stat.FileSize,Stat.ModificationTime.GetTicks());
    }
    if(!PendingPreviewResourceSignature.IsEmpty()){
        PendingPreviewResourceSignature+=FString::Printf(TEXT("|outfit=%d|mode=%s"),OutfitIndex,bIndependentCards?TEXT("portable"):(EffectiveGameRoot.IsEmpty()?TEXT("native"):*EffectiveGameRoot));
        // The render style picks her cooked parents when her materials are built (ok.RenderStyle): a character or a
        // warmed outfit made under the other style is not this one (2026-11-27: 渲染風格 → HG reused the Koikatsu one).
        PendingPreviewResourceSignature+=OKRenderStyle()==1?TEXT("|style=hg"):TEXT("|style=koikatsu");
        // Host cloth (ok.ClothPx / ok.ClothSolver) is cut to its solver's mesh as she loads: a character built with
        // DynamicBone skirts is not one with FleX cloth (2026-12-21: leaving the KKS set turned FleX back on, the
        // reload reused her and the skirts stayed on DynamicBone; picking FleX in the menu did the same).
        {
            const IConsoleVariable* Px=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothPx"));
            const IConsoleVariable* Solver=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothSolver"));
            PendingPreviewResourceSignature+=FString::Printf(TEXT("|cloth=%d/%d"),Px?Px->GetInt():-1,Solver?Solver->GetInt():-1);
        }
        if(ClothingPreviewContext!=PendingPreviewResourceSignature)ResetClothingPreviews(PendingPreviewResourceSignature);
        PendingPreviewResourceSignature+=TEXT("|clothes=")+ClothesEnv;
    }
    if(TryClothingPreview(PendingPreviewResourceSignature)){
        RestorePairAfterReload();
        const bool Enter=bEnterInteractionAfterLoad;bEnterInteractionAfterLoad=false;if(Enter)OnEnterInteraction();return;
    }
	if(IsValid(PreviewActor)&&PreviewActor->Session.IsOpen()&&PreviewActor->Session.IsPortable()&&!PendingPreviewResourceSignature.IsEmpty()&&PreviewResourceSignature==PendingPreviewResourceSignature&&FPaths::IsSamePath(PreviewCardPath,Entries[SelectedIndex].Path)&&PreviewOutfitIndex==OutfitIndex)
	{
		if(auto* PC=Cast<AOpenKoikatsuPlayerController>(GetOwningPlayer()))PC->SetPaintPreviewActive(false);
		bLastClothingSwitchCached=true;SetModelLayout(true);
        ApplyPendingEditorMods();
        PreviewActor->Session.ApplyBodyPhysics(Selected.Body.BustSoftness,Selected.Body.BustWeight);
        if(PreviewActor->bShapeDirty||PreviewActor->Session.ShapeFace()!=Selected.Face.ShapeValueFace||PreviewActor->Session.ShapeBody()!=Selected.Body.ShapeValueBody)
            PreviewActor->ApplyShapes(Selected.Face.ShapeValueFace,Selected.Body.ShapeValueBody);
        UE_LOG(LogTemp,Display,TEXT("OK gallery reused portable character with selected card parameters: %s"),*PreviewCardPath);
        RestorePairAfterReload();
        const bool Enter=bEnterInteractionAfterLoad;bEnterInteractionAfterLoad=false;if(Enter)OnEnterInteraction();return;
	}
	if(auto* PC=Cast<AOpenKoikatsuPlayerController>(GetOwningPlayer()))PC->SetPaintPreviewActive(false);
	// The card's voice lines are read while it loads (OnLoadSpeech takes them when the load finishes).
	if(!bAppearanceGeometryOnly&&SpeechRootInput&&Selected.Sex==1&&Selected.Personality>=0&&Selected.Personality<=39)
		KKSpeech::PrefetchLines(SpeechRootInput->GetText().ToString(),Selected.Personality);
	if(!bAppearanceGeometryOnly&&TryNeighborPreload())return;
	if (PreviewActor)
	{
		// Keep the current character on screen until the new outfit is ready.
		// Destroying here blanked the view for the whole extract.
		if (StalePreview && StalePreview != PreviewActor)
		{
			OKRetireActor(StalePreview);
		}
		StalePreview = PreviewActor;
		PreviewActor = nullptr;
	}
	UKKGameRoot* Root = bIndependentCards ? nullptr : UKKGameRoot::Get();
	const FString CardPath = Entries.IsValidIndex(SelectedIndex) ?
        (bIndependentCards ? UKKCardWorkspace::LoadableSourcePath(Entries[SelectedIndex].Path) : Entries[SelectedIndex].Path) : FString();
	const FString GameRoot = !bIndependentCards && Root ? EffectiveGameRoot : FString();
	OKRequestCardWarm(CardPath);
	const int32 Outfit = OutfitIndex;
	const int32 Gen = ++LoadGeneration;
	AppearanceGeometryLoadGeneration = bAppearanceGeometryOnly ? Gen : INDEX_NONE;
	SetLoadBusy(true);
	UE_LOG(LogTemp, Display, TEXT("OK load3d card=%s root=%s outfit=%d"), *CardPath, *GameRoot, Outfit);
	if (InspectorText)
	{
		InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.opening"))));
	}
	if (GEngine)
	{
		{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("name"),FPaths::GetCleanFilename(CardPath)); ScreenNote(1, 8.f, FColor::Yellow, OKReaderMsg(TEXT("reader.load.opening_name"),Args));}
	}
	if ((!bIndependentCards && !Root) || CardPath.IsEmpty())
	{
		SetLoadBusy(false);
		if (InspectorText)
		{
			InspectorText->SetText(FText::FromString(Root ? OKReaderT(TEXT("reader.load.no_card_selected")) : OKReaderT(TEXT("reader.load.no_game_folder"))));
		}
		return;
	}
	TWeakObjectPtr<UOKCharacterController> Weak(this);
	TSharedPtr<FOkAsyncLoad, ESPMode::ThreadSafe> Job = MakeShared<FOkAsyncLoad, ESPMode::ThreadSafe>();
	Job->Mods=EditorModsJson();Job->Physics=FVector2D(Selected.Body.BustSoftness,Selected.Body.BustWeight);Job->ShapeFace=Selected.Face.ShapeValueFace;Job->ShapeBody=Selected.Body.ShapeValueBody;
	const FString MenuSource=GameSourceMatchesSex(SelectedGameSource,Selected.Sex)?SelectedGameSource:FString();
	const FString MenuClip=MenuSource==SelectedGameSource?SelectedGameClip:FString();
	// Prefab nodes and the body alpha mask are chosen while the session opens.
	// Pass the requested state explicitly so background preparation cannot
    // change another card's clothing through process-global environment.
    TArray<uint8> RequestedClothes;RequestedClothes.Append(ClothesStates,9);
	FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
	const bool PrepareSkeleton=OKLiveGpuSkinRequested();
	// SetLoadBusy(true) above opened this load's entry on the progress bar; the worker names the step it is on.
	const int64 BusyId=LoadBusyId;
	const FString OpenProgressText=OKReaderT(TEXT("reader.load.busy_open"));
	// Another card: what opening the last one left parsed is let go first, or it piles up from card to card. The same card
	// again (an outfit, an appearance change) still finds its own.
	static FString LastOpenedCard;
	const bool bLetGo=OKReleaseSourcesOnCardChange()&&!LastOpenedCard.IsEmpty()&&LastOpenedCard!=CardPath;
	LastOpenedCard=CardPath;
	Async(EAsyncExecution::Thread, [Weak, Gen, GameRoot, CardPath, Outfit, Job, MenuSource, MenuClip, RequestedClothes, PrepareSkeleton, BusyId, OpenProgressText, bLetGo]()
	{
		OKBackgroundWorkerPriority();
		FOkSession::InitBindings();
		const double WorkerStart=FPlatformTime::Seconds();
		OKBusy::Progress(BusyId,-1.f,OpenProgressText);
		if(bLetGo){
			FOkSession::ReleaseSourceCaches();
			UE_LOG(LogTemp,Display,TEXT("OK load3d: the last card's sources let go in %.0f ms"),(FPlatformTime::Seconds()-WorkerStart)*1000.);
		}
		Job->bOk = Job->Session.Open(GameRoot, CardPath, Outfit, Job->Err,RequestedClothes.GetData());
		const double OpenDone=FPlatformTime::Seconds();
		if(Job->bOk){
			// OK_FIRSTLOAD=B1: the card's textures decode on the task pool while this worker applies physics, mods and
			// shape (those change no texture; the bytes are copied first, so the session may change meanwhile).
			const bool DecodeAlongside=AKKPreviewActor::FirstLoadOption(TEXT("B1"));
			UE::Tasks::FTask TextureDecode;
			if(DecodeAlongside){
				// (the player waits on this load: its materials' textures are prepared in parallel)
				auto Textures=AKKPreviewActor::CollectSessionTextures(Job->Session,false,true);
				TextureDecode=UE::Tasks::Launch(UE_SOURCE_LOCATION,[Textures](){AKKPreviewActor::PrecacheTextureJobs(*Textures);});
			}
			const double T0=FPlatformTime::Seconds();
			Job->Session.ApplyBodyPhysics(Job->Physics.X,Job->Physics.Y);const double T1=FPlatformTime::Seconds();
			// The card's mods and then its sliders (as FinishPreparedPreview applied them on the game thread, ~0.3-0.6 s
			// there), the shape built once: applying the mods alone rebuilt it with the session's values first.
			const bool Merged=!Job->Mods.IsEmpty()&&!Job->ShapeBody.IsEmpty();
			if(Merged)Job->Session.ApplyEditorModsAndShape(Job->Mods,Outfit,Job->ShapeBody,Job->ShapeFace);
			else if(!Job->Mods.IsEmpty())Job->Session.ApplyEditorMods(Job->Mods,Outfit);
			const double T2=FPlatformTime::Seconds();
			const bool ShapeDiffers=!Merged&&!Job->ShapeBody.IsEmpty()&&(Job->ShapeFace!=Job->Session.ShapeFace()||Job->ShapeBody!=Job->Session.ShapeBody());
			FString ShapeDiffText;
			if(ShapeDiffers&&FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1")){
				// Which slider differs, and by how much (the card's values against the opened session's).
				auto Diff=[](const TArray<float>& Card,const TArray<float>& Native){int32 N=0;float Max=0;int32 First=-1;for(int32 I=0;I<FMath::Min(Card.Num(),Native.Num());++I){const float D=FMath::Abs(Card[I]-Native[I]);if(D>0){++N;if(First<0)First=I;}Max=FMath::Max(Max,D);}return FString::Printf(TEXT("n=%d/%d count_diff=%d first=%d max=%.9g"),Card.Num(),Native.Num(),N,First,Max);};
				ShapeDiffText=TEXT("face ")+Diff(Job->ShapeFace,Job->Session.ShapeFace())+TEXT(" body ")+Diff(Job->ShapeBody,Job->Session.ShapeBody());
			}
			if(ShapeDiffers)Job->Session.ApplyShape(Job->ShapeBody,Job->ShapeFace);const double T3=FPlatformTime::Seconds();
			if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1")){
				UE_LOG(LogTemp,Display,TEXT("OKGUI_WORKER physics_ms=%.1f mods_ms=%.1f(%d) shape_ms=%.1f(%d)"),(T1-T0)*1000.,(T2-T1)*1000.,Job->Mods.IsEmpty()?0:1,(T3-T2)*1000.,ShapeDiffers?1:0);
				if(!ShapeDiffText.IsEmpty())UE_LOG(LogTemp,Display,TEXT("OKGUI_WORKER shape_diff %s"),*ShapeDiffText);
			}
			if(DecodeAlongside){
				// The skeleton reference is prepared after the shape, as PrecacheSessionTextures does it.
				if(PrepareSkeleton)Job->Session.SkelBoneCount();
				TextureDecode.Wait();
			}
			else AKKPreviewActor::PrecacheSessionTextures(Job->Session,PrepareSkeleton,true);
		}
		if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1"))UE_LOG(LogTemp,Display,TEXT("OKGUI_WORKER open_ms=%.3f texture_prepare_ms=%.3f"),(OpenDone-WorkerStart)*1000.,(FPlatformTime::Seconds()-OpenDone)*1000.);
		if(Job->bOk&&!Job->Session.IsPortable()){
			// The session still belongs exclusively to this worker. Warm initial
			// menu catalogs before publishing it; FinishLoad3D must not parse them.
			// 这三步在「Rust 开卡完成」之後、交给游戏执行绪之前 —— 使用者已经在等，而画面还没出来。
			// 2026-12-18：sweep 里有一张卡在这一段停了 26.9 秒，同一轮的前一张只花 1.2 秒；
			// 原本整段没有任何计时，log 上看起来就是「什麼都没发生」。要分得出是哪一步，三步各计各的。
			const double ClipStart=FPlatformTime::Seconds();
			Job->Session.ClipSources();Job->Session.ClipNames();
			const double ClipListDone=FPlatformTime::Seconds();
			if(!MenuSource.IsEmpty())Job->Session.ClipNamesForSource(MenuSource);
			const double ClipSourceDone=FPlatformTime::Seconds();
			if(!MenuClip.IsEmpty())FOkSession::PrepareAnimationClip(GameRoot,MenuClip);
			if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1"))
				UE_LOG(LogTemp,Display,TEXT("OKGUI_WORKER clip_list_ms=%.1f clip_source_ms=%.1f(%s) prepare_clip_ms=%.1f(%s)"),
					(ClipListDone-ClipStart)*1000.,(ClipSourceDone-ClipListDone)*1000.,*MenuSource,
					(FPlatformTime::Seconds()-ClipSourceDone)*1000.,*MenuClip);
		}
		// Reading the pair metadata can reopen native bundles. Keep that work on
		// the session's owning worker too; only build combo widgets on the game thread.
		const double CatalogueStart=FPlatformTime::Seconds();
		if(Job->bOk)Job->PairJson=Job->Session.NativeAnimationPairs();
		if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1"))UE_LOG(LogTemp,Display,TEXT("OKGUI_WORKER pair_catalogue_ms=%.3f"),(FPlatformTime::Seconds()-CatalogueStart)*1000.);
		AsyncTask(ENamedThreads::GameThread, [Weak, Gen, Job, GameRoot]()
		{
			if (UOKCharacterController* Widget = Weak.Get())
			{
				// Which installation this open actually read, for the questions asked after it (the absent-mods
				// check). It is not always the folder in the settings: a card inside another game opens from that
				// one, and asking the configured tree instead called 55 of 索尼娅's mods missing while her 58 parts
				// were on screen, out of the 60 zipmods that same open had read (2026-12-17).
				Widget->OpenedGameRoot = GameRoot;
				Widget->FinishLoad3D(Gen, MoveTemp(Job->Session), Job->bOk, Job->Err,Job->Mods,Job->Physics,Job->PairJson);
			}
		});
	});
}

void UOKCharacterController::FinishLoad3D(int32 Generation, FOkSession Session, bool bOk, const FString& Err,const FString& PreparedMods,FVector2D PreparedPhysics,const FString& PreparedPairs)
{
 if(Generation!=LoadGeneration)return;
 // The card is read; what is left is the Unreal side (meshes, textures, materials) on this thread.
 OKBusy::Progress(LoadBusyId,-1.f,OKReaderT(TEXT("reader.load.busy_display")));
 PendingLoadPairJson=PreparedPairs;PendingLoadPairGeneration=bOk?Generation:INDEX_NONE;
 UWorld* World=GetWorld();
 const bool KeepView=AppearanceGeometryLoadGeneration==Generation&&IsValid(StalePreview)&&IsValid(StalePreview->StudioCam);
 AKKPreviewActor* Actor=World?World->SpawnActor<AKKPreviewActor>(KeepView?StalePreview->GetActorLocation():FVector(0,0,100),KeepView?StalePreview->GetActorRotation():FRotator::ZeroRotator):nullptr;
 if(!Actor){SetLoadBusy(false);RestoreStaleAfterFailedLoad(KeepView);if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.preview_failed"))));return;}
 Actor->SetActorHiddenInGame(true);Actor->SetActorTickEnabled(false);
 Actor->Session=MoveTemp(Session);
 Actor->UseGalleryPhysics();
 if(PreparedPhysics!=FVector2D(Selected.Body.BustSoftness,Selected.Body.BustWeight))Actor->Session.ApplyBodyPhysics(Selected.Body.BustSoftness,Selected.Body.BustWeight);
 const FString LoadedMods=EditorModsJson();if(LoadedMods!=PreparedMods)Actor->Session.ApplyEditorMods(LoadedMods,OutfitIndex);
 bEditorModsDirty=false;
 FString Error=Err;
 if(bOk)bOk=Actor->BeginSessionLoad(Error);
 if(!bOk){FinishPreparedPreview(Actor,false,Error);return;}
 PreparingPreview=Actor;PreparingPreviewGeneration=Generation;
}

// A failed load leaves the selection, name plate and sliders on the card that failed. The previous character may come
// back only when it is that same card (an outfit or appearance reload): another card's model driven by this card's
// shape values is the stretched, wrong body users saw. Otherwise it goes, and the error is all that shows.
void UOKCharacterController::RestoreStaleAfterFailedLoad(bool bSameCharacter)
{
 if(!StalePreview)return;
 const FString Selecting=Entries.IsValidIndex(SelectedIndex)?Entries[SelectedIndex].Path:FString();
 const bool Same=bSameCharacter||(!Selecting.IsEmpty()&&FPaths::IsSamePath(PreviewCardPath,Selecting));
 if(Same&&IsValid(StalePreview)){PreviewActor=StalePreview.Get();StalePreview=nullptr;return;}
 if(IsValid(StalePreview)){
  UE_LOG(LogTemp,Display,TEXT("OK load3d failed: previous character %s retired (selection is %s)"),*PreviewCardPath,*Selecting);
  OKRetireActor(StalePreview);
 }
 StalePreview=nullptr;PreviewActor=nullptr;PreviewCardPath.Reset();PreviewResourceSignature.Reset();
}

void UOKCharacterController::TickPreviewPreparation()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryPreparation);
 if(!IsValid(PreparingPreview))return;
 if(PreparingPreviewGeneration!=LoadGeneration){PreparingPreview->Destroy();PreparingPreview=nullptr;return;}
 FString Error;
 // A fixed one-part-per-frame schedule adds idle frames even when parts are
 // cheap or cached. Spend a bounded amount of this frame, then yield to Slate.
 // A single mesh build is indivisible, so this is a soft time budget. 25 ms keeps
 // the UI near 25 fps while a 50-part card no longer pays ~50 frames of overhead.
 // OK_PART_BUDGET_MS / OK_PART_STEPS (defaults 200 ms, 64 parts): a larger budget builds the hidden character in
 // fewer frames, at the cost of a less responsive UI while it loads -- and while it loads there is nothing to be
 // responsive to but the progress bar. Each extra frame costs a whole frame's overhead on top of the part work.
 // Measured in the PACKAGED reader (the editor pays per-part shader compiles and progressive materials that
 // `#if !WITH_EDITOR` removes, so its frame counts mean nothing -- ERROR_LOG 2026-11-25), a 51-part card,
 // three arms interleaved, medians of three rounds: 25/8 14 frames, game thread 878 ms, total 2569 ms;
 // 100/32 3 frames, 674 ms, 2466 ms; 200/64 1 frame, 515 ms, 2268 ms (sign consistent in 3/3 rounds).
 // The 200 ms deadline still caps one frame, so a heavier card splits over frames instead of freezing unbounded.
 // 2026-11-26, section 16 of Docs/CARD_OPEN_PERF_20261117.md.
 auto EnvInt=[](const TCHAR* Name,int32 Default){const int32 V=FCString::Atoi(*FPlatformMisc::GetEnvironmentVariable(Name));return V>0?V:Default;};
 static const int32 BudgetMs=EnvInt(TEXT("OK_PART_BUDGET_MS"),200),Steps=EnvInt(TEXT("OK_PART_STEPS"),64);
 const double Deadline=FPlatformTime::Seconds()+BudgetMs/1000.;
 bool Ok=true;
 for(int32 Step=0;Step<Steps;++Step){
  Ok=PreparingPreview->ContinueSessionLoad(Error);
  if(!Ok||PreparingPreview->IsSessionLoadComplete()||FPlatformTime::Seconds()>=Deadline)break;
 }
 // 「建立顯示」 reports a real fraction, not a marquee: the part count is the session's own, and one part is at most
 // ~16 ms, so the bar moves several times inside the window instead of sweeping. The first batch does the setup
 // stages, the cooked shared materials and UE's FlushAsyncLoading before part 0, so the first step takes ~0.2 s
 // for its first couple of parts and the rest follow quickly. Uneven, but true -- which is the point of a fraction
 // over a marquee. Docs/READER_BUSY_PROGRESS.md.
 if(const int32 Total=PreparingPreview->SessionLoadPartCount())
  OKBusy::Progress(LoadBusyId,float(PreparingPreview->SessionLoadPartsDone())/float(Total),OKReaderT(TEXT("reader.load.busy_display")));
 if(Ok&&PreparingPreview->IsSessionLoadComplete()){
  PreparingPreview->SetActorTickEnabled(false);
  if(!PreparingPreview->BeginProgressiveMaterials())return;
 }
 if(!Ok||PreparingPreview->IsSessionLoadComplete()){
  AKKPreviewActor* Actor=PreparingPreview;PreparingPreview=nullptr;
  FinishPreparedPreview(Actor,Ok,Error);
 }
}

// Which game an installation is, from its exe; empty when that cannot be told (X:/NoGame, a folder that only holds a
// mods/, nothing set). The same rule as Rust's oklib::installation_game, so the two never disagree about a folder.
static FString OKInstallationGame(const FString& Root)
{
	if(Root.IsEmpty())return FString();
	if(FPaths::FileExists(Root/TEXT("KoikatsuSunshine.exe")))return TEXT("Koikatsu Sunshine");
	if(FPaths::FileExists(Root/TEXT("Koikatu.exe")))return TEXT("Koikatsu 1");
	return FString();
}
// Why this character card must not open from Root: it is the other game's card, and the two games' id lists are
// different lists, so a Koikatsu 1 card opened out of a Sunshine installation draws whatever Sunshine items carry the
// same numbers -- and the reader said 「已載入3D」 over it (2026-12-04, B 線: c01／c12 with the user's own
// D:/KoikatuSunshinezz). Empty when it may open, or when either side cannot be told: nothing is claimed then, so a card
// with its zipmods beside it and no game still opens. Rust refuses the same thing (oklib::refuse_card_of_another_game);
// this side holds on its own, because a build whose Rust does not refuse it (or a fallback that goes around it) must
// still not turn that failure into a success.
static FString OKCardOfAnotherGame(const FString& Root,const FString& Card)
{
	const FString Installed=OKInstallationGame(Root);
	if(Installed.IsEmpty()||Card.IsEmpty())return FString();
	FKKCardHeader Header;TArray<FKKBlockInfo> Blocks;FString Error;
	if(!UKKCardReader::LoadHeaderFromFile(Card,Header,Blocks,Error))return FString();
	if(Header.Kind!=EKKCardKind::KK&&Header.Kind!=EKKCardKind::KKS&&Header.Kind!=EKKCardKind::KKSP)return FString();
	const FString CardGame=Header.Kind==EKKCardKind::KK?TEXT("Koikatsu 1"):TEXT("Koikatsu Sunshine");
	if(CardGame==Installed)return FString();
	auto Args=MakeShared<FJsonObject>();
	Args->SetStringField(TEXT("card"),FPaths::GetCleanFilename(Card));Args->SetStringField(TEXT("card_game"),CardGame);
	Args->SetStringField(TEXT("root"),Root);Args->SetStringField(TEXT("game"),Installed);
	return OKReaderMsg(TEXT("reader.load.card_of_another_game"),Args);
}

// The reader's limb corrections are the maker's (forearm 0.92, hand (1,0.9,0.9) for a female card), and they stay so
// when an animation is picked. Without the pin the corrections follow the clip's scene: a Studio or gameplay clip
// makes the same character's forearm 8 % longer (2026-12-04, c01: 20.22 cm with no clip, 21.98 cm with
// f_aruki_00_00_01). A deliberate departure from KK, where picking a Studio animation does change the proportions
// (the flags belong to the screen, CustomScene.cs:66-67): in the reader the user is looking at one character and
// should not see her arm change. Only the limbs are pinned; the ExpressionBone keeps following the clip
// (ok_session_set_limb_scene_mode, E tree aef2ecd17). ok.Reader.PinLimbScene 0 turns the pin off (A/B).
static TAutoConsoleVariable<int32> CVarOKReaderPinLimbScene(TEXT("ok.Reader.PinLimbScene"),1,
	TEXT("1: the card reader pins its characters' limb corrections to the maker's whatever animation is picked; 0: they follow the clip's scene. Read when a character is shown."));

void UOKCharacterController::PinReaderLimbScene(AKKPreviewActor* Actor)
{
	if (!Actor || !Actor->Session.IsOpen()) return;
	const int32 Mode = CVarOKReaderPinLimbScene.GetValueOnGameThread() != 0 ? 1 : 0;
	const bool bOk = Actor->Session.SetLimbSceneMode(Mode);
	UE_LOG(LogTemp, Display, TEXT("OK reader limb scene pin=%d ok=%d actor=%s"), Mode, bOk ? 1 : 0, *Actor->GetName());
}

void UOKCharacterController::FinishPreparedPreview(AKKPreviewActor* Actor,bool bOk,const FString& Err)
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryFinishPreview);
 double ProfileAt=FPlatformTime::Seconds();
 const bool ProfileLoad=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_LOAD_PROFILE"))==TEXT("1");
 auto ProfileStep=[&](const TCHAR* Name){const double Now=FPlatformTime::Seconds();if(ProfileLoad)UE_LOG(LogTemp,Display,TEXT("OKGUI_PROFILE step=%s ms=%.3f"),Name,(Now-ProfileAt)*1000.);ProfileAt=Now;};
 UKKGameRoot* Root=bIndependentCards?nullptr:UKKGameRoot::Get();
 const FString CardPath=Entries.IsValidIndex(SelectedIndex)?Entries[SelectedIndex].Path:FString();
 const FString OutDir=FPaths::ProjectSavedDir()/TEXT("Converted")/FPaths::GetBaseFilename(CardPath);
 FString LocalErr=Err;
 const bool GeometryOnly=AppearanceGeometryLoadGeneration==LoadGeneration&&IsValid(StalePreview)&&IsValid(StalePreview->StudioCam);
 PreviewActor=Actor;

	// The static extraction is the old CLI route and goes around the open's checks: it reads the installation's own
	// vanilla data, so a card of the other game came back from here as 「已載入3D」 with the wrong character
	// (2026-12-04). It is still not run for such a card -- but what the user is told is **the open's own reason**,
	// not this route's. The old text sent them to 設定 › 遊戲目錄 to point at a Koikatsu 1 installation, which since
	// 2026-12-17 is neither needed (the open uses the card's own base library) nor usually possible (they do not have
	// that game). If the open failed, it failed for its own reason, and that reason is what stays on screen.
	const FString OtherGame=!bOk&&Root&&!bIndependentCards?OKCardOfAnotherGame(Root->Root,CardPath):FString();
	if(!OtherGame.IsEmpty())
	{
		UE_LOG(LogTemp,Warning,TEXT("OK load3d: no static fallback for %s (a card of the other game); the open's own reason stands: %s"),*CardPath,*LocalErr);
	}
	else if (!bOk && Root && !bIndependentCards)
	{
		if (InspectorText)
		{
			InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.live_failed_static"))));
		}
		if (OKExtractCard(Root->Root, CardPath, OutDir, LocalErr, OutfitIndex))
		{
			bOk = Actor->LoadDirectory(OutDir, LocalErr);
		}
	}
	if (bOk)
	{
        // A yandere's eyes: pupils 1.1 times as large, no highlight (user 2026-11-04).
        if(Selected.Personality==KKPersonalityYandere)Actor->SetEyeDull(1.1f,true);
        // LoadSession already displays the card's saved shape. Reapplying the
        // identical values rebuilds every GPU follower for no visible change.
        if(Selected.Face.ShapeValueFace!=Actor->Session.ShapeFace() || Selected.Body.ShapeValueBody!=Actor->Session.ShapeBody()){
            if(ProfileLoad){
                const TArray<float> NF=Actor->Session.ShapeFace(),NB=Actor->Session.ShapeBody();
                auto First=[](const TArray<float>& A,const TArray<float>& B){for(int32 I=0;I<FMath::Min(A.Num(),B.Num());++I)if(A[I]!=B[I])return FString::Printf(TEXT("%d:%.9g/%.9g"),I,A[I],B[I]);return FString(TEXT("-"));};
                UE_LOG(LogTemp,Display,TEXT("OKGUI_PROFILE shape differs face=%d/%d %s body=%d/%d %s"),Selected.Face.ShapeValueFace.Num(),NF.Num(),*First(Selected.Face.ShapeValueFace,NF),
                    Selected.Body.ShapeValueBody.Num(),NB.Num(),*First(Selected.Body.ShapeValueBody,NB));
            }
            Actor->ApplyShapes(Selected.Face.ShapeValueFace, Selected.Body.ShapeValueBody);
        }
		ProfileStep(TEXT("actor_shape"));
		ApplyPenisVisible();
		if(!GeometryOnly)RefreshPairs();
		ProfileStep(TEXT("catalog_controls"));
		if(GeometryOnly){Actor->SpeechLines=StalePreview->SpeechLines;Actor->SpeechPitch=StalePreview->SpeechPitch;Actor->bSpeechDrivesMouth=StalePreview->bSpeechDrivesMouth;}
		else {SyncSpeechVoiceToCard();if(!bEnterInteractionAfterLoad)OnLoadSpeech();}
		ProfileStep(TEXT("speech"));
		Actor->BeginFaceDisplayUpdate();
		if (MouthPatternCombo)
		{
			SelectedMouthPattern = FMath::Clamp(SelectedMouthPattern, 0, Actor->GetMouthPatternCount() - 1);
			RefreshMouthPatterns();
		}
		ProfileStep(TEXT("face_mouth_combo"));
		Actor->SetMouthPattern(SelectedMouthPattern, false);
		Actor->SetMouthOpen(SelectedMouthOpen);
		ProfileStep(TEXT("face_mouth"));
		RefreshFaceControls();
		ProfileStep(TEXT("face_controls"));
		Actor->EndFaceDisplayUpdate();
		ProfileStep(TEXT("face_display"));
		RefreshHandControls();
		ProfileStep(TEXT("face_hand"));
		if (!GeometryOnly && GameClipCombo && Actor->Session.IsOpen())
		{
			bSuppressClipCombo = true;
			if (GameSceneCombo)
			{
				GameSceneCombo->SetSelectedIndex(SelectedGameSceneMode);
				PinReaderLimbScene(Actor);
				Actor->SetGameSceneMode(SelectedGameSceneMode);
			}
			if (GameSourceCombo)
			{
				if(!GameSourceMatchesSex(SelectedGameSource,Selected.Sex)) {SelectedGameSource.Empty();SelectedGameClip.Empty();SelectedStudioRow=NAME_None;}
				GameSourceCombo->ClearOptions();
				GameSourceCombo->AddOption(BaseMotionLabel());
				for (const FString& Source : Actor->Session.ClipSources())
				{
					if(GameSourceMatchesSex(Source,Selected.Sex)) GameSourceCombo->AddOption(GameSourceLabel(Source));
				}
				ProfileStep(TEXT("animation_clip_sources"));
				AnimationCatalog = UKKAnimationCatalog::LoadDefaultCatalog();
				if (AnimationCatalog)
				{
					for (const FString& Source : AnimationCatalog->GetAnimationSources())
					{
						if(!GameSourceMatchesSex(Source,Selected.Sex)) continue;
						const FString Label = GameSourceLabel(Source);
						if (GameSourceCombo->FindOptionIndex(Label) < 0) GameSourceCombo->AddOption(Label);
					}
				}
				ProfileStep(TEXT("animation_catalog_sources"));
				RefreshStudioCatalog();
				ProfileStep(TEXT("animation_studio_catalog"));
				const FString SourceLabel = GameSourceLabel(SelectedGameSource);
				if (!SelectedGameSource.IsEmpty() && GameSourceCombo->FindOptionIndex(SourceLabel) <= 0)
				{
					GameSourceCombo->AddOption(SourceLabel);
				}
				GameSourceCombo->SetSelectedIndex(SelectedGameSource.IsEmpty() ? 0
					: GameSourceCombo->FindOptionIndex(SourceLabel));
			}
			ProfileStep(TEXT("animation_source_combo"));
			BuildAnimationLookup();
			ProfileStep(TEXT("animation_lookup"));
			const FString SelectedLabel = AnimationOptionForSelection();
			const int32 SavedClipIndex = GameClipCombo->FindOptionIndex(SelectedLabel);
			GameClipCombo->SetSelectedIndex(SavedClipIndex > 0 ? SavedClipIndex : 0);
			bSuppressClipCombo = false;
			if (SavedClipIndex > 0)
			{
				FString StudioError;
				if(SelectedStudioRow.IsNone()) Actor->SetGameAnimation(SelectedGameClip,true,NativeMakerAnimationRoots.FindRef(SelectedGameClip));
				else Actor->SetStudioAnimation(AnimationCatalog,SelectedStudioRow,StudioError,SavedStudioOptions.X,SavedStudioOptions.Y,SavedStudioOptions.Z);
				RefreshGameAnimationParameters();
			}
		}
	}
 if(bOk&&GeometryOnly){
  PinReaderLimbScene(Actor);
  Actor->SetGameSceneMode(SelectedGameSceneMode);
  if(!SelectedGameClip.IsEmpty()){
   FString AnimationError;
   if(SelectedStudioRow.IsNone())Actor->SetGameAnimation(SelectedGameClip,false,NativeMakerAnimationRoots.FindRef(SelectedGameClip));
   else Actor->SetStudioAnimation(AnimationCatalog,SelectedStudioRow,AnimationError,SavedStudioOptions.X,SavedStudioOptions.Y,SavedStudioOptions.Z);
  }else if(Actor->PoseMode!=StalePreview->PoseMode)Actor->SetPoseMode(StalePreview->PoseMode);
  for(int32 I=0;I<StalePreview->Session.AnimationFloatCount();++I){FString Name;float Value,Min,Max;if(StalePreview->Session.AnimationFloatAt(I,Name,Value,Min,Max))Actor->Session.SetAnimationFloat(Name,Value);}
  RefreshHandControls();
  Actor->AnimationPlaybackSpeed=StalePreview->AnimationPlaybackSpeed;Actor->AnimPhase=StalePreview->AnimPhase;Actor->FaceClock=StalePreview->FaceClock;
  Actor->FollowHeadLookCamera(StalePreview->bHeadLookFollowCamera);
  Actor->ApplyPoseFrame(0.f);Actor->SetActorTickEnabled(StalePreview->IsActorTickEnabled());
 }
	ProfileStep(TEXT("animation_catalog"));
	FString Report;
	if (bOk)
	{
		if (StalePreview && StalePreview != Actor)
		{
   if(GeometryOnly){
    Actor->SetActorTransform(StalePreview->GetActorTransform());
    Actor->StudioCam=StalePreview->StudioCam;StalePreview->StudioCam=nullptr;
    // And the light that follows it: without these the new materials stay lit from their own default (40 degrees above).
    Actor->bCameraKeyLight=StalePreview->bCameraKeyLight;Actor->StudioKeyLight=StalePreview->StudioKeyLight;
    Actor->OrbitFocus=StalePreview->OrbitFocus;Actor->OrbitYaw=StalePreview->OrbitYaw;Actor->OrbitPitch=StalePreview->OrbitPitch;Actor->OrbitDistance=StalePreview->OrbitDistance;
   }
			CacheClothingPreview(StalePreview,PreviewResourceSignature);
		}
		StalePreview = nullptr;
		Report = OKReaderT(TEXT("reader.load.loaded"));
		PreviewCardPath=CardPath;
		PreviewIndex=SelectedIndex;
		PreviewResourceSignature=PendingPreviewResourceSignature;
		FMemory::Memcpy(LoadedClothesStates,ClothesStates,sizeof(ClothesStates));
		FMemory::Memcpy(Actor->DisplayClothesStates,ClothesStates,sizeof(ClothesStates));
		PreviewOutfitIndex=OutfitIndex;
		if (Actor->MissingMods.Num() > 0)
		{
			Report += OKReaderT(TEXT("reader.load.missing_mods_head"));
			for (const FString& M : Actor->MissingMods)
			{
				{auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("mod"),M); Report += OKReaderMsg(TEXT("reader.load.missing_mod_line"),Args);}
			}
		}
		SetModelLayout(true);
	}
	else
	{
		Actor->Destroy();
		RestoreStaleAfterFailedLoad(GeometryOnly);
		Report = LocalErr.IsEmpty() ? OKReaderT(TEXT("reader.load.load_failed")) : LocalErr;
		FMemory::Memcpy(ClothesStates,LoadedClothesStates,sizeof(ClothesStates));
		RefreshClothesStateLabels();
		SetModelLayout(IsValid(PreviewActor));
	}
	UE_LOG(LogTemp, Display, TEXT("OK load3d result ok=%d %s"), bOk ? 1 : 0, *Report);
	if (InspectorText)
	{
		InspectorText->SetText(FText::FromString(Report));
	}
	if(Entries.IsValidIndex(SelectedIndex)){const FString& Opened=Entries[SelectedIndex].Path;if(bOk)UnopenableCards.Remove(Opened);else UnopenableCards.Add(Opened,Report);}
	ScreenNote(1, 8.f, bOk ? FColor::Green : FColor::Red, Report.TrimEnd());
	if(IsValid(PreviewActor)&&(!bOk||!GeometryOnly))
	{
		PreviewActor->SetupStudioView();
		if(const float Back=OKReaderUi::Active().Style.FrameDistance;!FMath::IsNearlyEqual(Back,1.f)){PreviewActor->OrbitDistance*=Back;PreviewActor->ApplyOrbitCamera();}
		ApplyLighting(true);
	}
	if(bOk)Actor->SetActorHiddenInGame(false);
	SetLoadBusy(false);
	// Paint is armed inside SetModelLayout, which the load path calls while
	// bLoadInFlight is still true, so the sprayer stays off and left-drag orbits.
	SetModelLayout(bModelLayout);
	RestorePairAfterReload();
	if(bOk)CheckAbsentMods(CardPath,LoadGeneration,OpenedGameRoot);
    if(bOk)WarmClothingPreviews();
	// The mods hear of the card (character_load, or outfit_change for another outfit of the same card).
	if(bOk)OKReaderMods::Loaded(this,CardPath,OutfitIndex);
	ProfileStep(TEXT("studio"));
	const bool Enter=bEnterInteractionAfterLoad;bEnterInteractionAfterLoad=false;
	if(bOk&&Enter)OnEnterInteraction();
}

// The mods an original card names that its open found in no zipmod (FOkSession::AbsentCardMods, the same answer OK
// Studio's resources window shows): said on screen after the load, not only as OKMODS lines in the log -- the card
// opened and just lacked those parts, and 「已加载3D」 alone said nothing (伊莉雅, 2026-11-24). On a worker: the check
// waits its turn behind other opens of original cards. An OK card carries its own resources and answers nothing here.
static TAutoConsoleVariable<int32> CVarOKReaderMissingModsShown(TEXT("ok.Reader.MissingModsShown"),25,
	TEXT("How many absent mods the on-screen note after a load lists; past that it says how many more are in the log."));

void UOKCharacterController::CheckAbsentMods(const FString& Card,int32 Generation,const FString& Game)
{
	if(Card.IsEmpty())return;
	TWeakObjectPtr<UOKCharacterController> Weak(this);
	const int64 Busy=OKBusy::Begin(OKReaderT(TEXT("reader.load.busy_check_mods")));
	UE::Tasks::Launch(TEXT("OKAbsentMods"),[Weak,Card,Generation,Busy,Game]()
	{
		TArray<FString> Absent;FString Error;
		const bool bRead=FOkSession::AbsentCardModsIn(Game,Card,Absent,Error);
		OKBusy::End(Busy);
		AsyncTask(ENamedThreads::GameThread,[Weak,Card,Generation,bRead,Absent=MoveTemp(Absent),Error]()
		{
			UOKCharacterController* G=Weak.Get();
			// Another card (or a reload of this one) since: its own check answers for it.
			// Said, not dropped silently: a check that never answers looked exactly like "no absent mods" (2026-12-04,
			// four KK cards opened and not one `OK absent mods` line in the log).
			if(!G||G->LoadGeneration!=Generation||G->PreviewCardPath!=Card||!IsValid(G->PreviewActor)){
				UE_LOG(LogTemp,Display,TEXT("OK absent mods: dropped for %s (%s)"),*Card,!G?TEXT("reader gone"):G->LoadGeneration!=Generation?*FString::Printf(TEXT("load generation %d -> %d"),Generation,G->LoadGeneration)
					:G->PreviewCardPath!=Card?*FString::Printf(TEXT("card now %s"),*G->PreviewCardPath):TEXT("no character"));
				return;}
			if(!bRead){UE_LOG(LogTemp,Warning,TEXT("OK absent mods: not checked for %s: %s"),*Card,*Error);return;}
			UE_LOG(LogTemp,Display,TEXT("OK absent mods: %d for %s%s%s"),Absent.Num(),*Card,Absent.IsEmpty()?TEXT(""):TEXT(": "),*FString::Join(Absent,TEXT(", ")));
			G->PreviewActor->MissingMods=Absent;
			if(Absent.IsEmpty())return;
			// The screen note lists at most ok.Reader.MissingModsShown of them and says how many it left out: c12 (50
			// absent) ran past the bottom of a 1000 px window with no word of the last ten, under the name plate too
			// (2026-12-04). The inspector text and the log line above keep the whole list.
			FString Head;{auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("count"),Absent.Num()); Head=OKReaderMsg(TEXT("reader.load.loaded_missing_mods"),Args);}
			const int32 Shown=FMath::Clamp(CVarOKReaderMissingModsShown.GetValueOnGameThread(),1,Absent.Num());
			FString Lines,ShownLines;
			for(int32 I=0;I<Absent.Num();++I){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("mod"),Absent[I]);
				const FString Line=OKReaderMsg(TEXT("reader.load.missing_mod_line"),Args);Lines+=Line;if(I<Shown)ShownLines+=Line;}
			if(Shown<Absent.Num()){auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("shown"),Shown);Args->SetNumberField(TEXT("rest"),Absent.Num()-Shown);
				// Where the rest is: the DreamGUI sets' 設定 › Mods › 這張卡缺的 mod page. The legacy UMG gallery has no such
				// page, and its inspector column (which gets the whole list) is not shown in the edit layout, so there the
				// note says the log: a known gap of that set (2026-12-04, seen on screen).
				ShownLines+=OKReaderMsg(OKReaderUi::Active().IsLegacy()?TEXT("reader.load.missing_mods_more_legacy"):TEXT("reader.load.missing_mods_more"),Args);}
			const FString Install=OKReaderT(TEXT("reader.load.install_mods"));
			UE_LOG(LogTemp,Display,TEXT("OK absent mods: screen lists %d of %d"),Shown,Absent.Num());
			if(G->InspectorText)G->InspectorText->SetText(FText::FromString(Head+Lines+Install));
			G->ScreenNote(1,20.f,FColor::Yellow,Head+ShownLines+Install);
		});
	});
}

// The combos above are built once and then only rebuilt when the card or the catalogue changes, so a
// language change has to write their row 0 again. The rows themselves do not move: only the word on row 0.
static void OKRelabelFirstOption(UComboBoxString* Combo,const FString& Word)
{
	if(!Combo||Combo->GetOptionCount()==0||Combo->GetOptionAtIndex(0)==Word)return;
	TArray<FString> Options;Options.Reserve(Combo->GetOptionCount());
	for(int32 I=0;I<Combo->GetOptionCount();++I)Options.Add(Combo->GetOptionAtIndex(I));
	Options[0]=Word;
	const int32 Selected=FMath::Max(Combo->GetSelectedIndex(),0);
	Combo->ClearOptions();
	for(const FString& Option:Options)Combo->AddOption(Option);
	Combo->SetSelectedIndex(Selected);
}
// The 54 mouth patterns: a word of ours in front of the two morph names the card itself carries. Built in one
// place so a language change (RefreshGalleryLabels) can write them again with the chosen row kept by its number.
FString UOKCharacterController::MouthPatternLabel(int32 Pattern) const
{
	FString From,To;
	if(!OKReaderUi::Active().Style.bMakerLayout&&PreviewActor&&PreviewActor->GetMouthPatternMapping(Pattern,From,To))
		return OKReaderMsg(TEXT("reader.face.mouth_pattern_mapped"),OKReaderArgs(TEXT("n"),Pattern,TEXT("from"),From,TEXT("to"),To));
	return OKReaderMsg(TEXT("reader.face.mouth_pattern"),OKReaderArgs(TEXT("n"),Pattern));
}

void UOKCharacterController::RefreshMouthPatterns()
{
	if(!MouthPatternCombo)return;
	const int32 Count=PreviewActor?PreviewActor->GetMouthPatternCount():MouthPatternCombo->GetOptionCount();
	if(Count<=0)return;
	const int32 Row=FMath::Clamp(MouthPatternCombo->GetSelectedIndex(),0,Count-1);
	MouthPatternCombo->ClearOptions();
	for(int32 Pattern=0;Pattern<Count;++Pattern)MouthPatternCombo->AddOption(MouthPatternLabel(Pattern));
	MouthPatternCombo->SetSelectedIndex(Row);
}

void UOKCharacterController::RefreshAnimationLabels()
{
	TGuardValue<bool> Clip(bSuppressClipCombo,true);
	TGuardValue<bool> Pair(bSuppressPairControls,true);
	TGuardValue<bool> Male(bSuppressPartnerMale,true);
	OKRelabelFirstOption(GameClipCombo,OKReaderT(TEXT("reader.anim.choose_game_motion")));
	OKRelabelFirstOption(StudioCategoryCombo,OKReaderT(TEXT("reader.anim.studio_category")));
	OKRelabelFirstOption(StudioMotionCombo,OKReaderT(TEXT("reader.anim.choose_studio_motion")));
	OKRelabelFirstOption(PartnerMaleCombo,OKReaderT(TEXT("reader.pair.choose_male")));
	OKRelabelFirstOption(PairCombo,OKReaderT(TEXT("reader.pair.choose_pose")));
	OKRelabelFirstOption(PairStateCombo,OKReaderT(TEXT("reader.pair.choose_stage")));
	OKRelabelFirstOption(PairCategoryCombo,OKReaderT(TEXT("reader.pair.all")));
	if(PairCategoryCombo)
	{
		TGuardValue<bool> Quiet(bSuppressPairControls,true);
		for(int32 I=1;I<PairCategoryKeys.Num()&&I<PairCategoryCombo->GetOptionCount();++I)
		{
			const FString Word=PairCategoryLabel(PairCategoryKeys[I]);
			if(PairCategoryCombo->GetOptionAtIndex(I)==Word)continue;
			TArray<FString> Options;for(int32 J=0;J<PairCategoryCombo->GetOptionCount();++J)Options.Add(PairCategoryCombo->GetOptionAtIndex(J));
			Options[I]=Word;const int32 Row=FMath::Max(PairCategoryCombo->GetSelectedIndex(),0);
			PairCategoryCombo->ClearOptions();for(const FString& Option:Options)PairCategoryCombo->AddOption(Option);
			PairCategoryCombo->SetSelectedIndex(Row);
		}
	}
	// The pose list's rows: each one is the mode in front of a reading of the pose's own name, so the whole list
	// is written again from the rows kept in NativePairs. The chosen pose is chosen by its number, not its words.
	if(PairCombo&&!PairVisibleIndices.IsEmpty())
	{
		RebuildPairCatalogueLabels();
		const int32 Row=FMath::Max(PairCombo->GetSelectedIndex(),0);
		PairCombo->ClearOptions();
		// Row 0 while a category is listed is 「選擇動作」, the word OnPairCategorySelected put there.
		PairCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_motion")));
		for(int32 I:PairVisibleIndices)if(PairCatalogueLabels.IsValidIndex(I))PairCombo->AddOption(PairCatalogueLabels[I]);
		PairCombo->SetSelectedIndex(FMath::Min(Row,PairCombo->GetOptionCount()-1));
	}
	if(OutfitPrevLabel)OutfitPrevLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.load.outfit_prev"))));
	if(OutfitNextLabel)OutfitNextLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.load.outfit_next"))));
	RefreshOutfitList();
}
void UOKCharacterController::RefreshOutfitList()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryOutfits);
	if (!OutfitCombo)
	{
		return;
	}
	bSuppressOutfitCombo = true;
	OutfitCombo->ClearOptions();
	const int32 N = FMath::Max(Selected.Outfits.Num(), 1);
	for (int32 i = 0; i < N; ++i)
	{
		// A mod may name the outfit (outfit-names); the number stays, so every option is still unique.
		const FString Name = Entries.IsValidIndex(SelectedIndex) ? OKReaderMods::OutfitName(Entries[SelectedIndex].Path, i) : FString();
		auto Args = MakeShared<FJsonObject>(); Args->SetNumberField(TEXT("n"), i + 1); Args->SetStringField(TEXT("name"), Name);
		OutfitCombo->AddOption(OKReaderMsg(Name.IsEmpty() ? TEXT("reader.load.outfit_n") : TEXT("reader.load.outfit_named"), Args));
	}
	const int32 Index = FMath::Clamp(OutfitIndex, 0, N - 1);
	OutfitIndex = Index;
	OutfitCombo->SetSelectedIndex(Index);
	if (OutfitLabel)
	{
		OutfitLabel->SetText(FText::FromString(OutfitCombo->GetOptionAtIndex(Index)));
	}
	bSuppressOutfitCombo = false;
}

void UOKCharacterController::OnPhysicsSelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	if (SelectionType == ESelectInfo::Direct || !PhysicsCombo) return;
	const int32 Index = PhysicsCombo->FindOptionIndex(SelectedItem);
	IConsoleVariable* Px = IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothPx"));
	IConsoleVariable* Solver = IConsoleManager::Get().FindConsoleVariable(TEXT("ok.ClothSolver"));
	if (Index == INDEX_NONE || !Px || !Solver) return;
	const int32 OldSolver = Solver->GetInt();
	const bool bWasOn = Px->GetInt() != 0;
	Px->Set(Index == 0 ? 0 : 1, ECVF_SetByConsole);
	if (Index > 0) Solver->Set(Index == 2 ? 1 : 0, ECVF_SetByConsole);
	// PhysX and FleX cut the cloth to different sizes as it loads (cloth_refine): her model is loaded again.
	if (Index > 0 && (OldSolver != Solver->GetInt() || !bWasOn) && PreviewActor && !bLoadInFlight)
	{
		FOkSession::SetClothSolver(Solver->GetInt());
		FOkSession::SetClothPx(Px->GetInt());
		OnLoad3D();
	}
}

void UOKCharacterController::OnOutfitSelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	// Our own writes first: RefreshOutfitList's ClearOptions／SetSelectedIndex raise this event too, and answering one
	// of those with another RefreshOutfitList while busy recursed until the stack ran out (switching the language
	// while KKS applied an appearance: OnOutfitSelected → RefreshOutfitList → ClearOptions → OnOutfitSelected …).
	if (bSuppressOutfitCombo || SelectionType == ESelectInfo::Direct || !OutfitCombo)
	{
		return;
	}
	// The user picked one while the reader is busy: put the list back to the outfit she is in.
	if (bLoadInFlight || bAppearanceBusy || bPropertyBusy) { RefreshOutfitList(); return; }
	const int32 Index = OutfitCombo->FindOptionIndex(SelectedItem);
	if (Index == INDEX_NONE || Index == OutfitIndex)
	{
		return;
	}
	OutfitIndex = Index;
	if (OutfitLabel)
	{
		OutfitLabel->SetText(FText::FromString(SelectedItem));
	}
	if (PreviewActor)
	{
		OnLoad3D();
	}
}

void UOKCharacterController::OnOutfitPrev()
{
	if (bLoadInFlight || bAppearanceBusy || bPropertyBusy) return;
	const int32 N = FMath::Max(Selected.Outfits.Num(), 1);
	OutfitIndex = (OutfitIndex + N - 1) % N;
	RefreshOutfitList();
	if (PreviewActor)
	{
		OnLoad3D();
	}
}

void UOKCharacterController::OnOutfitNext()
{
	if (bLoadInFlight || bAppearanceBusy || bPropertyBusy) return;
	const int32 N = FMath::Max(Selected.Outfits.Num(), 1);
	OutfitIndex = (OutfitIndex + 1) % N;
	RefreshOutfitList();
	if (PreviewActor)
	{
		OnLoad3D();
	}
}

void UOKCharacterController::RefreshHandControls()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryHands);
	if (HandCombos.Num() != 4 || HandBlendSliders.Num() != 2) return;
	bSuppressHandControls = true;
	const int32 Count = PreviewActor ? PreviewActor->GetHandShapeCount() : 0;
	for (int32 Side = 0; Side < 2; ++Side)
	{
		UComboBoxString* A = HandCombos[Side * 2];
		UComboBoxString* B = HandCombos[Side * 2 + 1];
		A->ClearOptions(); B->ClearOptions();
		A->AddOption(OKReaderT(TEXT("reader.anim.src_follow")));
		for (int32 Pattern = 0; Pattern < Count; ++Pattern)
		{
			const FString Name = OKReaderMsg(TEXT("reader.hand.gesture"), OKReaderArgs(TEXT("n"), Pattern));
			A->AddOption(Name); B->AddOption(Name);
		}
		SelectedHandA[Side] = FMath::Clamp(SelectedHandA[Side], -1, Count - 1);
		SelectedHandB[Side] = FMath::Clamp(SelectedHandB[Side], 0, FMath::Max(0, Count - 1));
		A->SetSelectedIndex(SelectedHandA[Side] + 1); B->SetSelectedIndex(SelectedHandB[Side]);
		A->SetIsEnabled(Count > 0); B->SetIsEnabled(Count > 0 && SelectedHandA[Side] >= 0);
		HandBlendSliders[Side]->SetIsEnabled(Count > 0 && SelectedHandA[Side] >= 0);
		HandBlendSliders[Side]->SetValue(SelectedHandBlend[Side]);
	}
	bSuppressHandControls = false;
	if (PreviewActor) PreviewActor->BeginHandDisplayUpdate();
	for (int32 Side = 0; Side < 2; ++Side) ApplyHandControl(Side);
	if (PreviewActor) PreviewActor->EndHandDisplayUpdate();
}

void UOKCharacterController::ApplyHandControl(int32 Side)
{
	if (bSuppressHandControls || !PreviewActor || HandCombos.Num() != 4 || Side < 0 || Side > 1) return;
	SelectedHandA[Side] = HandCombos[Side * 2]->GetSelectedIndex() - 1;
	SelectedHandB[Side] = FMath::Max(0, HandCombos[Side * 2 + 1]->GetSelectedIndex());
	HandCombos[Side*2+1]->SetIsEnabled(SelectedHandA[Side]>=0);
	if(HandBlendSliders.IsValidIndex(Side))HandBlendSliders[Side]->SetIsEnabled(SelectedHandA[Side]>=0);
	PreviewActor->SetHandShape(Side, SelectedHandA[Side] >= 0, FMath::Max(0, SelectedHandA[Side]),
		SelectedHandB[Side], SelectedHandBlend[Side]);
}

void UOKCharacterController::OnOpenHandControls(){if(!bModelLayout)return;OnCloseAppearance();UOKDrawerButton* Hands=MotionDrawer(TEXT("Hands"));if(Hands&&!Hands->bOpen)Hands->SetOpen(true,true);if(HandMotionScroll){if(Hands)HandMotionScroll->ScrollWidgetIntoView(Hands,false,EDescendantScrollDestination::TopOrLeft);else HandMotionScroll->ScrollToStart();}}
extern ENGINE_API float GAverageFPS;
extern ENGINE_API float GAverageMS;
void UOKCharacterController::TickFpsText()
{
	if(!FpsText)return;
	// The player controller turns stat fps on at start (other modes keep it); here it would cover the right column.
	if(UWorld* World=GetWorld())if(UGameViewportClient* VP=World->GetGameViewport())if(GEngine&&VP->IsStatEnabled(TEXT("FPS")))GEngine->SetEngineStat(World,VP,TEXT("FPS"),false);
	const double Now=FPlatformTime::Seconds();
	if(Now-FpsShownAt<.5)return;	// a text change re-lays out the cached control tree; twice a second is enough
	FpsShownAt=Now;
	FpsText->SetText(FText::FromString(FString::Printf(TEXT("%.2f FPS\n%.2f ms"),GAverageFPS,GAverageMS)));
}
UOKDrawerButton* UOKCharacterController::MotionDrawer(const FString& Key) const{for(UOKDrawerButton* D:MotionDrawers)if(D&&D->Key==Key)return D;return nullptr;}
void UOKDrawerButton::SetOpen(bool bNewOpen,bool bSave)
{
	bOpen=bNewOpen;
	if(Body)Body->SetVisibility(bOpen?ESlateVisibility::SelfHitTestInvisible:ESlateVisibility::Collapsed);
	if(Label)Label->SetText(FText::FromString(FString::Printf(TEXT("%s  %s"),bOpen?TEXT("－"):TEXT("＋"),*Title)));
	if(bSave&&GConfig){GConfig->SetBool(TEXT("OKGalleryDrawers"),*Key,bOpen,GGameUserSettingsIni);GConfig->Flush(false,GGameUserSettingsIni);}
}
void UOKDrawerButton::Toggle(){SetOpen(!bOpen,true);}
void UOKCharacterController::OnResetLeftHand(){SelectedHandA[0]=-1;SelectedHandB[0]=0;SelectedHandBlend[0]=0;RefreshHandControls();}
void UOKCharacterController::OnResetRightHand(){SelectedHandA[1]=-1;SelectedHandB[1]=0;SelectedHandBlend[1]=0;RefreshHandControls();}

void UOKCharacterController::OnLeftHandA(FString Item, ESelectInfo::Type Type) { ApplyHandControl(0); }
void UOKCharacterController::OnLeftHandB(FString Item, ESelectInfo::Type Type) { ApplyHandControl(0); }
void UOKCharacterController::OnRightHandA(FString Item, ESelectInfo::Type Type) { ApplyHandControl(1); }
void UOKCharacterController::OnRightHandB(FString Item, ESelectInfo::Type Type) { ApplyHandControl(1); }
void UOKCharacterController::OnLeftHandBlend(float Value)
{
	if (bSuppressHandControls) return;
	SelectedHandBlend[0] = Value;
	if (HandBlendSliders.Num() == 2) HandBlendSliders[0]->SetValue(Value);
	ApplyHandControl(0);
}
void UOKCharacterController::OnRightHandBlend(float Value)
{
	if (bSuppressHandControls) return;
	SelectedHandBlend[1] = Value;
	if (HandBlendSliders.Num() == 2) HandBlendSliders[1]->SetValue(Value);
	ApplyHandControl(1);
}

void UOKCharacterController::RefreshFaceControls()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryFace);
    bSuppressFaceControls = true;
    const bool Automatic = PreviewActor && PreviewActor->bAutomaticBlink;
    if (AutomaticBlinkCheck) { AutomaticBlinkCheck->SetIsChecked(Automatic); AutomaticBlinkCheck->SetIsEnabled(PreviewActor != nullptr); }
    for(int32 Index=0;Index<GazeSliders.Num();++Index) {
        GazeSliders[Index]->SetIsEnabled(PreviewActor && PreviewActor->Session.FaceRuntimeSetting(11)!=0.f);
        GazeSliders[Index]->SetValue(PreviewActor?PreviewActor->EyeGaze[Index]:0.f);
    }
    if(EyeLookCameraCheck) {
        EyeLookCameraCheck->SetIsEnabled(PreviewActor && PreviewActor->Session.EyeLookPatternCount()>0);
        EyeLookCameraCheck->SetIsChecked(PreviewActor && PreviewActor->bEyeLookFollowCamera);
    }
    for (int32 Index = 0; Index < 2; ++Index)
    {
        if (!FaceCombos.IsValidIndex(Index) || !FaceOpenSliders.IsValidIndex(Index)) continue;
        const int32 Count = PreviewActor ? PreviewActor->GetFacePatternCount(Index + 1) : 0;
        FaceCombos[Index]->ClearOptions();
        for (int32 Pattern = 0; Pattern < Count; ++Pattern)
            FaceCombos[Index]->AddOption(FString::Printf(TEXT("%s %d"),
                *OKReaderT(Index == 0 ? TEXT("reader.face.eye_shape") : TEXT("reader.face.brow_shape")), Pattern));
        FaceCombos[Index]->SetIsEnabled(Count > 0);
        FaceOpenSliders[Index]->SetIsEnabled(Count > 0);
        SelectedFacePattern[Index] = FMath::Clamp(SelectedFacePattern[Index], 0, FMath::Max(Count - 1, 0));
        FaceCombos[Index]->SetSelectedIndex(SelectedFacePattern[Index]);
        const float Rate = SelectedFaceOpen[Index] >= 0.f ? SelectedFaceOpen[Index]
            : (PreviewActor ? PreviewActor->Session.FaceDefaultRate(Index + 1) : (Index == 0 ? .92f : 1.f));
        FaceOpenSliders[Index]->SetValue(Rate);
        if (PreviewActor && Count > 0)
        {
            if (Automatic) PreviewActor->SetFacePattern(Index + 1, SelectedFacePattern[Index], false);
            else PreviewActor->SetFaceControl(Index + 1, SelectedFacePattern[Index], Rate);
            FaceCombos[Index]->SetToolTipText(FText::FromString(
                PreviewActor->GetFacePatternLabel(Index + 1, SelectedFacePattern[Index])));
        }
    }
    bSuppressFaceControls = false;
}
void UOKCharacterController::UpdateFaceControl(int32 Index, bool bBlend)
{
    if (bSuppressFaceControls || !PreviewActor || !FaceCombos.IsValidIndex(Index)) return;
    SelectedFacePattern[Index] = FaceCombos[Index]->GetSelectedIndex();
    const float Rate = FaceOpenSliders[Index]->GetValue();
    if (PreviewActor->bAutomaticBlink) PreviewActor->SetFacePattern(Index + 1, SelectedFacePattern[Index], bBlend);
    else PreviewActor->SetFaceControl(Index + 1, SelectedFacePattern[Index], Rate, bBlend);
    FaceCombos[Index]->SetToolTipText(FText::FromString(
        PreviewActor->GetFacePatternLabel(Index + 1, SelectedFacePattern[Index])));
}
void UOKCharacterController::OnEyesPattern(FString Item, ESelectInfo::Type Type) { UpdateFaceControl(0, true); }
void UOKCharacterController::OnBrowPattern(FString Item, ESelectInfo::Type Type) { UpdateFaceControl(1, true); }
void UOKCharacterController::OnAutomaticBlink(bool bEnabled)
{
    if (bSuppressFaceControls || !PreviewActor) return;
    PreviewActor->SetAutomaticBlink(bEnabled);
}
void UOKCharacterController::OnFaceFlatten(float Value)
{
    if(IConsoleVariable* V=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.FaceFlatten")))V->Set(Value,ECVF_SetByConsole);
    OnFaceFlattenLabel(Value);
}
void UOKCharacterController::OnFaceFlattenLock(bool Locked)
{
    if(IConsoleVariable* V=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.FaceFlattenLock")))V->Set(Locked?1:0,ECVF_SetByConsole);
}
void UOKCharacterController::OnEyeLookCamera(bool Enabled)
{
    if(bSuppressFaceControls || !PreviewActor) return;
    if(Enabled) {
        if(!PreviewActor->FollowEyeLookCamera(PreviewActor->Session.EyeLookPatternCount()>1?1:0)) {EyeLookCameraCheck->SetIsChecked(false);Enabled=false;}
    } else PreviewActor->StopEyeLookTracking();
    EyeMode=Enabled?2:0;if(EyeModeLabel)EyeModeLabel->SetText(FText::FromString(OKReaderT(Enabled?TEXT("reader.face.eyes_camera"):TEXT("reader.face.eyes_forward"))));
}
void UOKCharacterController::OnEyeModeNext() {SetEyeMode((EyeMode+1)%3);}
void UOKCharacterController::SetEyeMode(int32 Mode)
{
    const TCHAR* Labels[]={TEXT("reader.face.eyes_forward"),TEXT("reader.face.eyes_mouse"),TEXT("reader.face.eyes_camera")};
    EyeMode=Mode;EyeModeActor=PreviewActor;if(EyeModeLabel)EyeModeLabel->SetText(FText::FromString(OKReaderT(Labels[Mode])));
    if(EyeLookCameraCheck)EyeLookCameraCheck->SetIsChecked(Mode==2);
    if(!PreviewActor)return;
    if(Mode==2)PreviewActor->FollowEyeLookCamera(PreviewActor->Session.EyeLookPatternCount()>1?1:0);
    if(Mode==0){
        PreviewActor->StopEyeLookTracking();PreviewActor->SetEyeGaze(0,0,0);
        for(USlider* Slider:GazeSliders)Slider->SetValue(0.f);
    }
}
void UOKCharacterController::TickEyeMode()
{
    if(!IsValid(PreviewActor))return;
    // A new card or outfit is a new actor: the choice goes on with it.
    if(PreviewActor!=EyeModeActor.Get()){if(EyeMode)SetEyeMode(EyeMode);else EyeModeActor=PreviewActor;}
    if(EyeMode!=1)return;
    APlayerController* PC=GetOwningPlayer();UGameViewportClient* Client=GEngine?GEngine->GameViewport:nullptr;if(!PC||!Client)return;
    // The cursor from Slate: over the panels the viewport itself does not hear it move.
    FVector2D Pixel=EyeMousePixel;
    if(Pixel.X<0){const TSharedPtr<SViewport> Widget=Client->GetGameViewportWidget();FVector2D Size;Client->GetViewportSize(Size);if(!Widget||!FSlateApplication::IsInitialized())return;
        const FGeometry& Geo=Widget->GetCachedGeometry();if(Geo.GetLocalSize().X<=0||Geo.GetLocalSize().Y<=0)return;
        Pixel=Geo.AbsoluteToLocal(FSlateApplication::Get().GetCursorPos())*Size/Geo.GetLocalSize();
        // Only while the cursor is on the 3D view itself. The real cursor is read from Slate, so over the panels,
        // off the window or on another monitor her eyes kept turning to a cursor nobody was pointing at her with --
        // which reads as "something on screen follows my mouse" (使用者 2026-11-19). She holds her last look instead;
        // the explicit pixel (MCP, 眼睛審核) still goes through. ViewSpan is the DreamGUI screen's 3D rect; without it
        // (舊版介面, -LegacyReader) the window itself is the bound.
        if(Pixel.X<0.f||Pixel.Y<0.f||Pixel.X>Size.X||Pixel.Y>Size.Y)return;
        float Left=0.f,Right=Size.X,Top=0.f;
        if(ReaderScreen&&ReaderScreen->ViewSpan(Size,Left,Right,Top)&&(Pixel.X<Left||Pixel.X>Right||Pixel.Y<Top))return;}
    FVector Origin,Direction;if(!UGameplayStatics::DeprojectScreenToWorld(PC,Pixel,Origin,Direction))return;
    // Halfway to her along the cursor's ray: on her own plane a cursor over her eyes would sit inside them.
    const float Distance=FVector::Dist(Origin,PreviewActor->OrbitFocus);
    PreviewActor->SetEyeLookTarget(Origin+Direction*Distance*.5f,PreviewActor->Session.EyeLookPatternCount()>1?1:0,true);
}
void UOKCharacterController::UpdateGaze()
{
    if(PreviewActor) PreviewActor->StopEyeLookTracking();
    if(EyeLookCameraCheck) EyeLookCameraCheck->SetIsChecked(false);
    EyeMode=0;if(EyeModeLabel)EyeModeLabel->SetText(FText::FromString(OKReaderT(TEXT("reader.face.eyes_forward"))));
    if(PreviewActor && GazeSliders.Num()==3)
        PreviewActor->SetEyeGaze(GazeSliders[0]->GetValue(),GazeSliders[1]->GetValue(),GazeSliders[2]->GetValue());
}
// RefreshFaceControls fills the sliders from her eyes, which is not the user moving them: unguarded, the first one
// ended the camera look and wrote its passing angle into the gaze, at every language switch (2026-12-22).
void UOKCharacterController::OnGazeLeft(float Value) { if(!bSuppressFaceControls&&GazeSliders.Num()==3) {GazeSliders[0]->SetValue(Value);UpdateGaze();} }
void UOKCharacterController::OnGazeRight(float Value) { if(!bSuppressFaceControls&&GazeSliders.Num()==3) {GazeSliders[1]->SetValue(Value);UpdateGaze();} }
void UOKCharacterController::OnGazeVertical(float Value) { if(!bSuppressFaceControls&&GazeSliders.Num()==3) {GazeSliders[2]->SetValue(Value);UpdateGaze();} }
void UOKCharacterController::OnForceBlink()
{
    if (!PreviewActor) return;
    if (AutomaticBlinkCheck) AutomaticBlinkCheck->SetIsChecked(true);
    PreviewActor->ForceBlink();
}
void UOKCharacterController::OnEyesOpen(float Value)
{
    SetManualFaceOpening(0, Value);
}
void UOKCharacterController::OnBrowOpen(float Value)
{
    SetManualFaceOpening(1, Value);
}
void UOKCharacterController::SetManualFaceOpening(int32 Index, float Value)
{
    if (bSuppressFaceControls || !PreviewActor || !FaceOpenSliders.IsValidIndex(Index)
        || PreviewActor->GetFacePatternCount(Index + 1) <= 0) return;
    if (PreviewActor->bAutomaticBlink)
    {
        if (AutomaticBlinkCheck) AutomaticBlinkCheck->SetIsChecked(false);
        OnAutomaticBlink(false);
    }
    SelectedFaceOpen[Index] = Value;
    if (!FMath::IsNearlyEqual(FaceOpenSliders[Index]->GetValue(), Value)) FaceOpenSliders[Index]->SetValue(Value);
    UpdateFaceControl(Index);
}

void UOKCharacterController::OnMouthChanged(float NewValue)
{
	SelectedMouthOpen = NewValue;
	if (MouthOpenSlider && !FMath::IsNearlyEqual(MouthOpenSlider->GetValue(), NewValue))
	{
		MouthOpenSlider->SetValue(NewValue);
	}
	if (PreviewActor)
	{
		if(InteractionWidget)PreviewActor->SavedMouthOpen=NewValue;
		PreviewActor->SetMouthOpen(NewValue);
	}
}

void UOKCharacterController::OnMouthPatternSelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	if (MouthPatternCombo) MouthPatternCombo->SetToolTipText(FText::FromString(SelectedItem));
	SelectedMouthPattern = MouthPatternCombo ? FMath::Max(0, MouthPatternCombo->FindOptionIndex(SelectedItem)) : 0;
	if (PreviewActor && MouthPatternCombo)
	{
		if(InteractionWidget){PreviewActor->bManualSpeechPattern=true;PreviewActor->SavedMouthPattern=SelectedMouthPattern;}
		PreviewActor->SetMouthPattern(SelectedMouthPattern);
	}
}

void UOKCharacterController::RefreshGameAnimationParameters()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryAnimParams);
    if(!GameAnimationParameters) return;
    GameAnimationParameters->ClearChildren();
    if(!PreviewActor||PreviewActor->PoseMode!=2) return;
    for(int32 Index=0;Index<PreviewActor->Session.AnimationFloatCount();++Index) {
        FString Name;float Value,Min,Max;
        if(!PreviewActor->Session.AnimationFloatAt(Index,Name,Value,Min,Max)) continue;
        UHorizontalBox* Row=WidgetTree->ConstructWidget<UHorizontalBox>(UHorizontalBox::StaticClass());
        UTextBlock* Label=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
        Label->SetText(FText::FromString(OKAnimationParameterLabel(Name,Index)));Row->AddChild(Label);
        UOKShapeSlider* Slider=WidgetTree->ConstructWidget<UOKShapeSlider>(UOKShapeSlider::StaticClass());
        Slider->AnimationParameter=Name;Slider->Owner=this;Slider->SetMinValue(Min);Slider->SetMaxValue(Max);Slider->SetValue(Value);
        UHorizontalBoxSlot* RowSlot=Row->AddChildToHorizontalBox(Slider);RowSlot->SetSize(FSlateChildSize(ESlateSizeRule::Fill));
        Row->AddChild(Slider->MakeValueField(WidgetTree,14,56.f));
        Slider->RefreshValueLabel();Slider->OnValueChanged.AddDynamic(Slider,&UOKShapeSlider::OnSliderMoved);
        GameAnimationParameters->AddChild(Row);
    }
}

void UOKCharacterController::NativeDestruct(){StopCardDrop();CancelCharacterMCP();++LoadGeneration;if(IsValid(PreparingPreview))PreparingPreview->Destroy();PreparingPreview=nullptr;if(bEditorDisplayDirty)SaveEditorDisplaySettings();ResetClothingPreviews();ResetNeighborPreload();CancelPairCatalogue();OnExitInteraction();if(auto* PC=Cast<AOpenKoikatsuPlayerController>(GetOwningPlayer()))PC->SetPaintPreviewActive(false);OnStopPair();Super::NativeDestruct();}
void UOKCharacterController::CancelPairPreparation(){
    PairRequestAt=0.;
    bPairAutoStartPending=false;
    ++AnimationPrepareGeneration;PendingAnimationKind=-1;
    ++PairPrepareGeneration;if(bPairPreparing){bPairPreparing=false;ShowPairStatus(OKReaderT(TEXT("reader.pair.switch_cancelled")),true);}
}
void UOKCharacterController::OnStopPair(){
    bVideoPairActive=false;PairRestoreKind=0;
    if(bStudioMode){
        // The studio keeps both characters; only native pair playback ends.
        CancelPairPreparation();
        if(PairedPlayback){PairedPlayback->Stop();PairedPlayback->Destroy();PairedPlayback=nullptr;}
        if(IsValid(PreviewActor))PreviewActor->SetActorTickEnabled(true);
        return;
    }
    ++PartnerLoadGeneration;bPartnerLoadInFlight=false;PendingPartnerPath.Empty();
    CancelPairPreparation();
    bPairBreathArmed=false;
    if(IsValid(PreviewActor)){PreviewActor->SetSpeechPaused(false);PreviewActor->StopHBreath();}
    if(IsValid(PartnerActor)){PartnerActor->SetSpeechPaused(false);PartnerActor->StopHBreath();}
    PartnerPersonality=-1;
    const bool HadPair=IsValid(PairedPlayback);
    if(PairedPlayback){PairedPlayback->Stop();PairedPlayback->Destroy();PairedPlayback=nullptr;}
    if(PartnerActor){PartnerActor->Destroy();PartnerActor=nullptr;}
    if(HadPair&&IsValid(PreviewActor)){
        PreviewActor->SetActorTickEnabled(true);if(!bAnimationPrepared)PreviewActor->SetPoseMode(0);SelectedGameClip.Empty();SelectedStudioRow=NAME_None;
        if(GameClipCombo){const bool Previous=bSuppressClipCombo;bSuppressClipCombo=true;GameClipCombo->SetSelectedIndex(0);bSuppressClipCombo=Previous;}
        RefreshGameAnimationParameters();
    }
    if(GameAnimationParameters)GameAnimationParameters->SetVisibility(ESlateVisibility::Visible);
    FemalePairStates.Empty();MalePairStates.Empty();
    if(PairStateCombo){bSuppressPairControls=true;PairStateCombo->ClearOptions();PairStateCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_stage")));PairStateCombo->SetSelectedIndex(0);bSuppressPairControls=false;}
}
void UOKCharacterController::OnPairSpeed(float Value){
    if(!PairedPlayback)return;
    if(!PairedPlayback->SetSpeed(Value*4.f))return;
    // Still and moving thrusts use different breath rows. Pause only freezes the current moan.
    if(!bPairBreathArmed||PairedPlayback->IsPaused())return;
    const bool bMoving=Value*4.f>0.01f;
    if(bMoving!=bPairBreathMoving){bPairBreathMoving=bMoving;auto* Female=Selected.Sex==1?PreviewActor.Get():PartnerActor.Get();if(Female)Female->QueueHBreathCues(bMoving?PairMovingBreaths:PairStillBreaths);}
}
void UOKCharacterController::OnPausePlayback(){CancelPairPreparation();if(PairedPlayback){PairedPlayback->SetPaused(!PairedPlayback->IsPaused());const bool bPaused=PairedPlayback->IsPaused();if(PreviewActor)PreviewActor->SetSpeechPaused(bPaused);if(PartnerActor)PartnerActor->SetSpeechPaused(bPaused);}else if(PreviewActor){const bool bRun=!PreviewActor->IsActorTickEnabled();PreviewActor->SetActorTickEnabled(bRun);if(bVideoPairActive&&IsValid(PartnerActor))PartnerActor->SetActorTickEnabled(bRun);}}
void UOKCharacterController::OnReplayPlayback(){
 if(!bAnimationPrepared&&!PairedPlayback&&PreviewActor&&!SelectedGameClip.IsEmpty()){BeginAnimationPreparation(4,SelectedGameClip,ESelectInfo::Direct);return;}
 CancelPairPreparation();FString Error;
 if(PairedPlayback){
  if(!PairedPlayback->Restart(Error)){PairedPlayback->Stop();if(InspectorText)InspectorText->SetText(FText::FromString(Error));ShowAnimationStatus(Error,true);return;}
  StartPairBreath();ShowAnimationStatus(OKReaderT(TEXT("reader.pair.replaying_pair")));
 }else if(PreviewActor&&!SelectedGameClip.IsEmpty()){
  PreviewActor->SetActorTickEnabled(true);
  const bool Ready=SelectedStudioRow.IsNone()?PreviewActor->SetGameAnimation(SelectedGameClip,true,NativeMakerAnimationRoots.FindRef(SelectedGameClip)):PreviewActor->SetStudioAnimation(AnimationCatalog,SelectedStudioRow,Error,SavedStudioOptions.X,SavedStudioOptions.Y,SavedStudioOptions.Z);
  ShowAnimationStatus(Ready?OKReaderT(TEXT("reader.pair.replaying"))+SelectedGameClip:(Error.IsEmpty()?OKReaderT(TEXT("reader.pair.replay_failed")):Error),!Ready);
 }
}
void UOKCharacterController::RefreshPairs(){
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryPairs);
    CancelPairCatalogue();ReadyPairs.Reset();CancelPairPreparation();
    NativePairs.Empty();if(!PairCombo||!PreviewActor)return;bSuppressPairControls=true;PairCombo->ClearOptions();PairCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_pose")));
    TArray<TSharedPtr<FJsonValue>> Rows;
    const bool Prepared=PendingLoadPairGeneration==LoadGeneration;
    const FString Json=Prepared?MoveTemp(PendingLoadPairJson):PreviewActor->Session.NativeAnimationPairs();
    PendingLoadPairGeneration=INDEX_NONE;
    if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Rows)){for(const auto& Row:Rows){auto P=Row->AsObject();double Participants=0;if(!P||!P->TryGetNumberField(TEXT("participants"),Participants)||(Participants!=2&&!(bInteractionOnly&&Participants==3)))continue;NativePairs.Add(P);}}
    // The words of each pose are written by PreparePairCatalogue from the rows themselves, so a language change
    // can write them again (RebuildPairCatalogueLabels).
    if(PreviewActor->Session.IsPortable()){
        PreparePairCatalogue(NativePairs);bSuppressPairControls=false;OnPairCategorySelected(OKReaderT(TEXT("reader.pair.all")),ESelectInfo::Direct);return;
    }
    PreparePairCatalogue(NativePairs);bSuppressPairControls=false;OnPairCategorySelected(OKReaderT(TEXT("reader.pair.all")),ESelectInfo::Direct);
}
void UOKPartnerMaleButton::HandleClick(){if(Owner)Owner->SelectPartnerMale(Index);}
void UOKClothesStateButton::HandleClick(){if(Owner)Owner->OnClothesState(Kind);}
void UOKCharacterController::OnClothesState(int32 Kind)
{
	const double RequestAt=FPlatformTime::Seconds();
    bLastClothingSwitchCached=false;
	// Programmatic callbacks must obey the same busy gate as disabled buttons.
	if (bLoadInFlight||bAppearanceBusy) return;
 if(MaterializeAppearance([Kind](UOKCharacterController* G){G->OnClothesState(Kind);}))return;
    if(bEditorModsDirty)ApplyPendingEditorMods();
 if(!Entries.IsValidIndex(SelectedIndex))return;
 UKKGameRoot* Root=bIndependentCards?nullptr:UKKGameRoot::Get();uint8 Next[9];FString Error;
 // These two native actions are unconditional; rule discovery is unnecessary
 // and can parse the whole mod catalogue on the input callback.
 if(Kind==100||Kind==102)FMemory::Memset(Next,Kind==102?3:0,sizeof(Next));
 else if(!FOkSession::ClothingTransition(Root?Root->Root:FString(),Entries[SelectedIndex].Path,OutfitIndex,ClothesStates,Kind,Next,Error)){
  if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.load.clothes_state_failed"))+Error));return;
 }
 FMemory::Memcpy(ClothesStates,Next,sizeof(ClothesStates));
	RefreshClothesStateLabels();
	OKReaderMods::ClothesState(this,ClothesStates,Kind);
 bool VisibilityOnly=false;
 if(IsValid(PreviewActor)&&Kind==102)VisibilityOnly=PreviewActor->SetClothingHidden(true);
 else if(IsValid(PreviewActor)){
  bool SameBase=true;for(int32 Index=0;Index<9;++Index)SameBase&=Next[Index]==PreviewActor->DisplayClothesStates[Index];
  if(SameBase)VisibilityOnly=PreviewActor->SetClothingHidden(false);
 }
 if(VisibilityOnly){FMemory::Memcpy(LoadedClothesStates,Next,sizeof(Next));bLastClothingSwitchCached=true;}
 else if (IsValid(PreviewActor))OnLoad3D();
    LastClothingSwitchMs=(FPlatformTime::Seconds()-RequestAt)*1000.;
    UE_LOG(LogTemp,Display,TEXT("OK clothing switch cached=%d callback_ms=%.3f"),bLastClothingSwitchCached,LastClothingSwitchMs);
}
void UOKCharacterController::RefreshClothesStateLabels()
{
	const TCHAR* NameIds[] = {TEXT("reader.clothes.slot_top"), TEXT("reader.clothes.slot_bottom"), TEXT("reader.clothes.slot_bra"), TEXT("reader.clothes.slot_pants"), TEXT("reader.clothes.slot_gloves"), TEXT("reader.clothes.slot_panst"), TEXT("reader.clothes.slot_socks"), TEXT("reader.clothes.slot_inner_shoes"), TEXT("reader.clothes.slot_outer_shoes")};
	const TCHAR* StateIds[] = {TEXT("reader.clothes.worn"), TEXT("reader.clothes.half"), TEXT("reader.clothes.half_again"), TEXT("reader.clothes.off")};
	for (int32 Index = 0; Index < ClothesStateLabels.Num() && Index < 9; ++Index)
	{
		if (!ClothesStateLabels[Index]) continue;
		const int32 State = FMath::Clamp<int32>(ClothesStates[Index], 0, 3);
		ClothesStateLabels[Index]->SetText(FText::FromString(OKReaderMsg(TEXT("reader.clothes.slot_state"),OKReaderArgs(TEXT("slot"),OKReaderT(NameIds[Index]),TEXT("state"),OKReaderT(StateIds[State])))));
	}
}
void UOKCharacterController::ShowPairStatus(const FString& Text,bool bOnScreen){
    const FString Shown=OKMotionLabelDisplay(Text);
    UE_LOG(LogTemp,Display,TEXT("OK pair %s"),*Shown);
    if(PairStatus)PairStatus->SetText(FText::FromString(Shown));
    if(InspectorText)InspectorText->SetText(FText::FromString(Shown));
    // The one-on-one scene shows it in its panel already; on screen it was debug text over the scene (with the engine's
    // "DisableAllScreenMessages" hint) in the street's packaged game.
    if(bOnScreen&&!bInteractionOnly)ScreenNote(91,8.f,FColor::Yellow,Shown);
}
void UOKCharacterController::RebuildPartnerMaleButtons(){
    if(!PartnerMaleList)return;PartnerMaleList->ClearChildren();
    for(int32 I=0;I<PartnerMalePaths.Num();++I){
        UOKPartnerMaleButton* Button=WidgetTree->ConstructWidget<UOKPartnerMaleButton>(UOKPartnerMaleButton::StaticClass());
        Button->Index=I;Button->Owner=this;Button->OnClicked.AddDynamic(Button,&UOKPartnerMaleButton::HandleClick);
        FButtonStyle Style=Button->GetStyle();
        const bool bSelected=I==SelectedPartnerMale;
        const FLinearColor Tint=bSelected?FLinearColor(0.35f,0.62f,0.28f,1.f):FLinearColor(0.16f,0.38f,0.48f,1.f);
        Style.Normal.TintColor=FSlateColor(Tint);Style.Hovered.TintColor=FSlateColor(Tint*1.15f);Style.Pressed.TintColor=FSlateColor(Tint*0.8f);Button->SetStyle(Style);
        UTextBlock* Label=WidgetTree->ConstructWidget<UTextBlock>(UTextBlock::StaticClass());
        const FString Who=PartnerMaleLabels.IsValidIndex(I)?PartnerMaleLabels[I]:FPaths::GetBaseFilename(PartnerMalePaths[I]);
        Label->SetText(FText::FromString(bSelected?TEXT("● ")+Who:Who));Label->SetColorAndOpacity(FSlateColor(FLinearColor::White));Button->AddChild(Label);
        PartnerMaleList->AddChild(Button);
    }
}
void UOKCharacterController::SelectPartnerMale(int32 Index){
    if(!PartnerMalePaths.IsValidIndex(Index))return;
    SelectedPartnerMale=Index;
    if(PartnerMaleCombo&&PartnerMaleCombo->GetSelectedIndex()!=Index+1){bSuppressPartnerMale=true;PartnerMaleCombo->SetSelectedIndex(Index+1);bSuppressPartnerMale=false;}
    if(PartnerMaleList){
        for(int32 I=0;I<PartnerMaleList->GetChildrenCount();++I){
            UOKPartnerMaleButton* Button=Cast<UOKPartnerMaleButton>(PartnerMaleList->GetChildAt(I));if(!Button)continue;
            const bool bSelected=Button->Index==SelectedPartnerMale;
            FButtonStyle Style=Button->GetStyle();
            const FLinearColor Tint=bSelected?FLinearColor(0.35f,0.62f,0.28f,1.f):FLinearColor(0.16f,0.38f,0.48f,1.f);
            Style.Normal.TintColor=FSlateColor(Tint);Style.Hovered.TintColor=FSlateColor(Tint*1.15f);Style.Pressed.TintColor=FSlateColor(Tint*0.8f);Button->SetStyle(Style);
            if(UTextBlock* Label=Cast<UTextBlock>(Button->GetContent())){const FString Who=PartnerMaleLabels.IsValidIndex(Button->Index)?PartnerMaleLabels[Button->Index]:FPaths::GetBaseFilename(PartnerMalePaths[Button->Index]);Label->SetText(FText::FromString(bSelected?TEXT("● ")+Who:Who));}
        }
    }
    const FString Who=PartnerMaleLabels.IsValidIndex(Index)?PartnerMaleLabels[Index]:FPaths::GetBaseFilename(PartnerMalePaths[Index]);
    {auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("name"),Who); ShowPairStatus(OKReaderMsg(TEXT("reader.pair.chose_male"),Args),true);}
}
void UOKCharacterController::OnPartnerMaleSelected(FString Item,ESelectInfo::Type Type){
    if(bSuppressPartnerMale||!PartnerMaleCombo)return;
    const int32 Index=PartnerMaleCombo->FindOptionIndex(Item)-1;
    if(!PartnerMalePaths.IsValidIndex(Index)){SelectedPartnerMale=INDEX_NONE;RebuildPartnerMaleButtons();ShowPairStatus(OKReaderT(TEXT("reader.pair.press_a_male")),true);return;}
    if(Index!=SelectedPartnerMale)SelectPartnerMale(Index);
}
void UOKCharacterController::RefreshPartnerMales(){
    if(!PartnerMaleCombo)return;
    FString Keep;if(PartnerMalePaths.IsValidIndex(SelectedPartnerMale))Keep=PartnerMalePaths[SelectedPartnerMale];
    PartnerMalePaths.Reset();PartnerMaleLabels.Reset();
    bSuppressPartnerMale=true;PartnerMaleCombo->ClearOptions();PartnerMaleCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_male")));
    if(!CurrentCardDirectory.IsEmpty()){
        TArray<FString> Files;IFileManager::Get().FindFilesRecursive(Files,*CurrentCardDirectory,TEXT("*.png"),true,false);Files.Sort();
        for(const auto& Path:Files){FKKCharacterFile Card;FString Error;if(OKIsHiddenCardPath(Path,CurrentCardDirectory)||UKKCardWorkspace::PortableSourcePath(Path).IsEmpty()||!UKKCardReader::LoadFromFile(Path,Card,Error)||Card.Sex!=0)continue;
            FString Label=FString::Printf(TEXT("%s %s（%s）"),*Card.LastName,*Card.FirstName,*FPaths::GetBaseFilename(Path));PartnerMalePaths.Add(Path);PartnerMaleLabels.Add(Label);PartnerMaleCombo->AddOption(Label);
        }
    }
    // Game males are also offered with independent cards (LoadPartnerFromPath opens
    // raw game cards through the game root): video pair motions need any male partner.
    // Native pair poses still need both from the same source (reported at pair time).
    UKKGameRoot* Root=UKKGameRoot::Get();
    if(Root&&!Root->Root.IsEmpty()){
        for(const TCHAR* Relative:{TEXT("UserData/chara/male"),TEXT("DefaultData/chara/male")}){
            const FString Folder=FPaths::Combine(Root->Root,Relative);TArray<FString> Names;IFileManager::Get().FindFiles(Names,*(Folder/TEXT("*.png")),true,false);Names.Sort();
            for(const FString& Name:Names){
                if(OKIsHiddenCardPath(Name))continue;
                const FString Path=Folder/Name;FKKCharacterFile Card;FString Error;if(!UKKCardReader::LoadFromFile(Path,Card,Error)||Card.Sex!=0)continue;
                FString Who=FString::Printf(TEXT("%s %s"),*Card.LastName,*Card.FirstName).TrimStartAndEnd();if(Who.IsEmpty())Who=FPaths::GetBaseFilename(Name);else Who+=FString::Printf(TEXT("（%s）"),*FPaths::GetBaseFilename(Name));
                if(!CurrentCardDirectory.IsEmpty())Who+=OKReaderT(TEXT("reader.pair.game_card"));
                PartnerMaleCombo->AddOption(Who);PartnerMalePaths.Add(Path);PartnerMaleLabels.Add(Who);
            }
        }
    }
    SelectedPartnerMale=INDEX_NONE;for(int32 I=0;I<PartnerMalePaths.Num();++I)if(PartnerMalePaths[I]==Keep){SelectedPartnerMale=I;break;}
    PartnerMaleCombo->SetSelectedIndex(SelectedPartnerMale==INDEX_NONE?0:SelectedPartnerMale+1);bSuppressPartnerMale=false;
    RebuildPartnerMaleButtons();
    if(PartnerMalePaths.IsValidIndex(SelectedPartnerMale)){auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("name"),PartnerMaleLabels[SelectedPartnerMale]); ShowPairStatus(OKReaderMsg(TEXT("reader.pair.chose_male"),Args),false);}
    else {auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("count"),PartnerMalePaths.Num()); ShowPairStatus(PartnerMalePaths.Num()?OKReaderMsg(TEXT("reader.pair.male_count"),Args):OKReaderT(TEXT("reader.pair.no_male_cards")),false);}
}
void UOKCharacterController::OnPenisVisible(bool bEnabled){(void)bEnabled;ApplyPenisVisible();}
void UOKCharacterController::ApplyPenisVisible(){
    const bool bShow=PenisCheck && PenisCheck->IsChecked();
    if(PreviewActor)PreviewActor->SetGenitalVisible(bShow);
    if(PartnerActor)PartnerActor->SetGenitalVisible(bShow);
    if(!bShow||!InspectorText)return;
    const int32 Meshes=(PreviewActor?PreviewActor->GenitalPrimitives.Num():0)+(PartnerActor?PartnerActor->GenitalPrimitives.Num():0);
    if(Meshes==0)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.pair.no_separate_parts"))));
}
void UOKCharacterController::OnLoadPartner(){
    UE_LOG(LogTemp,Display,TEXT("OK pair click load selected=%d combo=%d males=%d independent=%d actor=%d busy=%d"),SelectedPartnerMale,PartnerMaleCombo?PartnerMaleCombo->GetSelectedIndex():-2,PartnerMalePaths.Num(),bIndependentCards?1:0,PreviewActor?1:0,bLoadInFlight?1:0);

    if(!PreviewActor){ShowPairStatus(OKReaderT(TEXT("reader.pair.load_3d_first_male")),true);return;}
    if(bLoadInFlight){ShowPairStatus(OKReaderT(TEXT("reader.pair.still_loading")),true);return;}
    int32 Index=SelectedPartnerMale;
    if(PartnerMaleCombo){const int32 ComboIndex=PartnerMaleCombo->GetSelectedIndex()-1;if(PartnerMalePaths.IsValidIndex(ComboIndex))Index=ComboIndex;}
    if(!PartnerMalePaths.IsValidIndex(Index)){ShowPairStatus(PartnerMalePaths.Num()?OKReaderT(TEXT("reader.pair.press_a_male_first")):OKReaderT(TEXT("reader.pair.no_male_here")),true);return;}
    const FString Who=PartnerMaleLabels.IsValidIndex(Index)?PartnerMaleLabels[Index]:FPaths::GetBaseFilename(PartnerMalePaths[Index]);
    {auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("name"),Who); ShowPairStatus(OKReaderMsg(TEXT("reader.pair.loading_name"),Args),true);}
    LoadPartnerFromPath(PartnerMalePaths[Index]);
}
void UOKCharacterController::LoadPartnerFromPath(const FString& Path){
    if(PreviewActor){
        if(bLoadInFlight){ShowPairStatus(OKReaderT(TEXT("reader.pair.female_still_loading")),true);return;}
        const FString PortablePath=UKKCardWorkspace::PortableSourcePath(Path);
        const FString CardPath=PortablePath.IsEmpty()?Path:PortablePath;
        const auto* NativeRoot=PortablePath.IsEmpty()?UKKGameRoot::Get():nullptr;
        const FString GameRoot=NativeRoot?NativeRoot->Root:FString();
        if(PortablePath.IsEmpty()&&GameRoot.IsEmpty()){ShowPairStatus(OKReaderT(TEXT("reader.pair.male_needs_game")),true);return;}
        if(PartnerLoadsPending>0){++PartnerLoadGeneration;PendingPartnerPath=Path;bPartnerLoadInFlight=true;ShowPairStatus(OKReaderT(TEXT("reader.pair.male_choice_updated")),false);return;}
        const FString MetadataPath=Path;
        const uint8 RequiredSex=Selected.Sex==0?1:0;
        const int32 Gen=++PartnerLoadGeneration;bPartnerLoadInFlight=true;++PartnerLoadsPending;
        TWeakObjectPtr<UOKCharacterController> Weak(this);TWeakObjectPtr<AKKPreviewActor> Female=PreviewActor;
        auto Job=MakeShared<FOkAsyncLoad,ESPMode::ThreadSafe>();
        ShowPairStatus(OKReaderT(TEXT("reader.pair.male_in_background")),false);
        const bool PrepareSkeleton=OKLiveGpuSkinRequested();
        const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.pair.busy_load_partner")));
        Async(EAsyncExecution::Thread,[Weak,Female,Gen,CardPath,GameRoot,MetadataPath,RequiredSex,Job,PrepareSkeleton,Busy](){
            FKKCharacterFile Card;
            Job->bOk=UKKCardReader::LoadFromFile(MetadataPath,Card,Job->Err)&&Card.Sex==RequiredSex;
            if(Job->bOk)Job->bOk=Job->Session.Open(GameRoot,CardPath,0,Job->Err);
            if(Job->bOk)AKKPreviewActor::PrecacheSessionTextures(Job->Session,PrepareSkeleton);
            Card.OriginalBytes.Reset();Card.RawBlocks.Empty();
            AsyncTask(ENamedThreads::GameThread,[Weak,Female,Gen,Job,Card,MetadataPath,Busy](){
                auto* G=Weak.Get();if(!G)return;--G->PartnerLoadsPending;
                FString Next=MoveTemp(G->PendingPartnerPath);G->PendingPartnerPath.Empty();
                if(!Next.IsEmpty()){G->bPartnerLoadInFlight=false;G->LoadPartnerFromPath(Next);return;}
                if(Gen!=G->PartnerLoadGeneration||G->PreviewActor!=Female.Get()||!Female.IsValid())return;
                G->bPartnerLoadInFlight=false;
                if(!Job->bOk){G->ShowPairStatus(Job->Err.IsEmpty()?OKReaderT(TEXT("reader.pair.pick_valid_male")):Job->Err,true);return;}
                auto* Partner=G->GetWorld()->SpawnActor<AKKPreviewActor>();if(!Partner){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.male_build_failed")),true);return;}
                Partner->bPreserveSourceWorld=Female->bPreserveSourceWorld;Partner->SetActorTransform(Female->GetActorTransform());Partner->Session=MoveTemp(Job->Session);Partner->UseGalleryPhysics();Partner->bShareIdenticalPose=bool(G->InteractionWidget);Partner->bUsePrivateGpuPlayback=bool(G->InteractionWidget);
                FString Error;if(!Partner->LoadSession(Error)){Partner->Destroy();G->ShowPairStatus(Error,true);return;}
                Partner->PreparePlaybackMaterials(false);
                if(G->bStudioMode&&IsValid(G->PartnerActor))G->PartnerActor->Destroy();  // studio OnStopPair keeps partners
                G->OnStopPair();G->PartnerActor=Partner;G->PartnerCardPath=MetadataPath;G->PartnerPersonality=Card.Personality;G->PartnerVoiceRate=Card.VoiceRate;
                Partner->SetActorTickEnabled(false);G->ApplyPenisVisible();
                if(G->bStudioMode&&G->PendingVideoPair.Num()!=3){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.male_in_studio")),false);return;}
                if(G->PendingVideoPair.Num()==3){
                    // Auto-loaded for a video pair motion: play it instead of a native pair pose.
                    const TArray<FString> Pending=MoveTemp(G->PendingVideoPair);G->PendingVideoPair.Reset();
                    G->ShowPairStatus(G->PlayVideoPair(Pending[0],Pending[1],Pending[2]),false);
                    return;
                }
                if(G->NativePairs.IsEmpty()&&!G->bPairCataloguePreparing)G->RefreshPairs();
                G->bPairAutoStartPending=true;G->bPairPreparing=true;G->TryStartPreparedPair();
                if(!G->PairedPlayback){
                    if(G->PairCombo&&G->PairCombo->GetOptionCount()>1)G->ShowPairStatus(OKReaderT(TEXT("reader.pair.male_materials")),false);
                    else if(G->bPairCataloguePreparing)G->ShowPairStatus(OKReaderT(TEXT("reader.pair.male_poses")),false);
                    else if(G->NativePairs.IsEmpty()){G->bPairAutoStartPending=false;G->bPairPreparing=false;G->ShowPairStatus(OKReaderT(TEXT("reader.pair.male_no_paired_assets")),true);}
                }
                UE_LOG(LogTemp,Display,TEXT("OK interaction portable partner committed actor=%s pairs=%d"),*Partner->GetName(),G->NativePairs.Num());
            });
        });return;
    }

    ShowPairStatus(OKReaderT(TEXT("reader.pair.load_3d_first_partner")),true);
}
void UOKCharacterController::OnPairPosePrev(){StepPairPose(-1);}
void UOKCharacterController::OnPairPoseNext(){StepPairPose(1);}
void UOKCharacterController::TryStartPreparedPair(){
    if(!bPairAutoStartPending||!PreviewActor||!PartnerActor||PairedPlayback||bPartnerLoadInFlight||!PairCombo
        ||PairCombo->GetOptionCount()<2||(PairStateCombo&&PairStateCombo->GetSelectedIndex()>0))return;
    // Advertised ready rows and an automatic first selection use the same
    // boundary as the enabled UI. Do not request a switch during shader work.
    const bool FemaleReady=PreviewActor->PreparePlaybackMaterials(false);
    const bool MaleReady=PartnerActor->PreparePlaybackMaterials(false);
    if(!FemaleReady||!MaleReady)return;
    if(bPairPreparing&&bPairCataloguePreparing)return;
    bPairAutoStartPending=false;
    const int32 Pose=FMath::Max(1,PairCombo->GetSelectedIndex());
    if(PairCombo->GetSelectedIndex()==Pose)OnPairSelected(PairCombo->GetSelectedOption(),ESelectInfo::Direct);
    else PairCombo->SetSelectedIndex(Pose);
}
void UOKCharacterController::StepPairPose(int32 Delta){
    if(!PreviewActor){ShowPairStatus(OKReaderT(TEXT("reader.pair.load_3d_first")),true);return;}
    if(!PartnerActor){ShowPairStatus(OKReaderT(TEXT("reader.pair.press_male_then_load")),true);return;}
    if(PreviewActor->Session.IsPortable()&&(!PreviewActor->PreparePlaybackMaterials(false)||!PartnerActor->PreparePlaybackMaterials(false))){ShowPairStatus(OKReaderT(TEXT("reader.pair.both_materials")),false);return;}
    if(!PairCombo||PairCombo->GetOptionCount()<2){ShowPairStatus(OKReaderT(TEXT("reader.pair.no_poses")),true);return;}
    int32 Index=PairCombo->GetSelectedIndex();
    if(Index<1)Index=Delta<0?PairCombo->GetOptionCount()-1:1;
    else{Index+=Delta;if(Index<1)Index=PairCombo->GetOptionCount()-1;else if(Index>=PairCombo->GetOptionCount())Index=1;}
    PairCombo->SetSelectedIndex(Index);
}
// Registered at load (a variable made inside the function did not exist yet when -Exec set it at launch: 2026-12-15).
static TAutoConsoleVariable<int32> CVarOkHScenePairOpening(TEXT("ok.HScenePairOpening"),1,
    TEXT("1: in the H scene a pose starts on the panel's opening state; 0: on WLoop, then the panel's (the old way, started twice: reverse test)."));
void UOKCharacterController::OnPairSelected(FString Item,ESelectInfo::Type Type){
    if(Type!=ESelectInfo::Direct)NoteAction(TEXT("pair"),Item);
    if(bPairAutoStartPending){bPairAutoStartPending=false;bPairPreparing=false;}
    ++AnimationPrepareGeneration;PendingAnimationKind=-1;
    if(bSuppressPairControls||!PreviewActor||!PairCombo)return;
    const int32 Index=SelectedPairCatalogueIndex();if(!NativePairs.IsValidIndex(Index)){if(PairCombo->GetSelectedIndex()>0)ShowPairStatus(OKReaderT(TEXT("reader.pair.pose_no_data")),true);return;}
    if(!PartnerActor){ShowPairStatus(OKReaderT(TEXT("reader.pair.press_male_to_change_pose")),true);bSuppressPairControls=true;PairCombo->SetSelectedIndex(0);bSuppressPairControls=false;return;}
    CancelPairCatalogue();CancelPairPreparation();
    PairRequestAt=FPlatformTime::Seconds();PairClickAt=PairRequestAt;PairFirstCommitAt=0.;PairCommitsInRequest=0;
    if(ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid()&&ReadyPairs[Index]->Progress&&ReadyPairs[Index]->Progress->bCancelled&&!ReadyPairs[Index]->Progress->bFinished)ReadyPairs[Index].Reset();
    if(PreviewActor->Session.IsPortable()&&!(ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid())){PreparePairSelection(Index);return;}
    if(!bPairCataloguePrepared&&!(ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid())){
        auto* Game=UKKGameRoot::Get();if(!Game){ShowPairStatus(OKReaderT(TEXT("reader.pair.no_game_assets")),true);return;}
        const int32 Gen=++PairPrepareGeneration;const FString Root=PreviewActor->Session.IsPortable()?FOkSession::CommonPairRoot():Game->Root;
        const FString FemaleSource=NativePairs[Index]->GetStringField(TEXT("female_source")),MaleSource=NativePairs[Index]->GetStringField(TEXT("male_source"));
        TWeakObjectPtr<UOKCharacterController> Weak(this);TWeakObjectPtr<AKKPreviewActor> Preview=PreviewActor,Partner=PartnerActor;
        bPairPreparing=true;ShowPairStatus(OKReaderT(TEXT("reader.pair.preparing_animation")),true);
        const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.pair.busy_pair_animation")));
        Async(EAsyncExecution::Thread,[Weak,Preview,Partner,Gen,Index,Item,Type,Root,FemaleSource,MaleSource,Busy](){
            const double Start=FPlatformTime::Seconds();
            const bool Ready=FOkSession::PrepareAnimationSource(Root,FemaleSource)&&FOkSession::PrepareAnimationSource(Root,MaleSource);
            const double Seconds=FPlatformTime::Seconds()-Start;
            AsyncTask(ENamedThreads::GameThread,[Weak,Preview,Partner,Gen,Index,Item,Type,Ready,Seconds,Busy](){
                auto* G=Weak.Get();if(!G||Gen!=G->PairPrepareGeneration)return;G->bPairPreparing=false;
                if(G->PreviewActor!=Preview.Get()||G->PartnerActor!=Partner.Get()||!Preview.IsValid()||!Partner.IsValid()||!G->PairCombo||G->SelectedPairCatalogueIndex()!=Index){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.switch_cancelled")),true);return;}
                UE_LOG(LogTemp,Display,TEXT("OK animation catalogue worker ready=%d seconds=%.6f"),Ready?1:0,Seconds);
                if(!Ready){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.no_controller_state")),true);return;}
                G->bPairCataloguePrepared=true;G->OnPairSelected(Item,Type);G->bPairCataloguePrepared=false;
            });
        });return;
    }
    // Keep the current shared player running while the replacement curves
    // prepare. Start() stops it only when both roles can be committed.
    FemalePairStates.Empty();MalePairStates.Empty();
    auto P=NativePairs[Index];AKKPreviewActor* Female=Selected.Sex==1?PreviewActor.Get():PartnerActor.Get();AKKPreviewActor* Male=Selected.Sex==0?PreviewActor.Get():PartnerActor.Get();
    auto Collect=[](FOkSession& Session,const FString& Source,TMap<FString,FString>& Out){TSet<FString> Duplicates;for(const auto& Label:Session.ClipNamesForSource(Source)){const FString Prefix=TEXT(" / [Controller layer 0] Base Layer.");int32 At=Label.Find(Prefix);if(At==INDEX_NONE)continue;FString State=Label.Mid(At+Prefix.Len());if(State.Contains(TEXT(".")))continue;if(Out.Contains(State))Duplicates.Add(State);else Out.Add(State,Source+TEXT("|")+Label);}for(const auto& State:Duplicates)Out.Remove(State);};
    if((ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid())){FemalePairStates=ReadyPairs[Index]->FemaleStates;MalePairStates=ReadyPairs[Index]->MaleStates;}
    else{Collect(Female->Session,P->GetStringField(TEXT("female_source")),FemalePairStates);Collect(Male->Session,P->GetStringField(TEXT("male_source")),MalePairStates);}
    bSuppressPairControls=true;PairStateCombo->ClearOptions();PairStateCombo->AddOption(OKReaderT(TEXT("reader.pair.choose_stage")));TArray<FString> States;FemalePairStates.GetKeys(States);States.Sort();for(const auto& State:States)if(MalePairStates.Contains(State))PairStateCombo->AddOption(State);PairStateCombo->SetSelectedIndex(0);bSuppressPairControls=false;
    if(PairStateCombo->GetOptionCount()<2){ShowPairStatus(OKReaderT(TEXT("reader.pair.no_shared_stage")),true);return;}
    FString State=PairStateCombo->FindOptionIndex(TEXT("WLoop"))>0?TEXT("WLoop"):PairStateCombo->FindOptionIndex(TEXT("Idle"))>0?TEXT("Idle"):PairStateCombo->GetOptionAtIndex(1);
    // In the H scene the panel asks for its own opening state (Idle) as soon as the pose plays: started on WLoop, the pose was
    // started twice in one frame, the first Start (225 ms on the game thread) thrown away (2026-12-15, conq1215r29d).
    if(bHScene&&IsValid(HPanel)&&CVarOkHScenePairOpening.GetValueOnGameThread()!=0){const FString Opening=HPanel->OpeningStateFor(Index);if(!Opening.IsEmpty())State=Opening;}
    // In the H scene the wanted state is waited for (OnPairStateSelected moves it to the front): started on the first one ready
    // (A_Drop by name) the panel had no way on from it and the pose could not be played.
    if(!bHScene&&ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid()&&ReadyPairs[Index]->Progress&&ReadyPairs[Index]->Progress->StateOf(State)!=1){
        // States are still being prepared: start with one that is ready (the first one always is).
        for(int32 Option=1;Option<PairStateCombo->GetOptionCount();++Option)if(ReadyPairs[Index]->Progress->StateOf(PairStateCombo->GetOptionAtIndex(Option))==1){State=PairStateCombo->GetOptionAtIndex(Option);break;}
    }
    if(PairStateCombo->GetSelectedOption()==State)OnPairStateSelected(State,ESelectInfo::Direct);else PairStateCombo->SetSelectedOption(State);
}
static TAutoConsoleVariable<int32> CVarOkPairFrameAtStart(TEXT("ok.PairFrameAtStart"),0,
    TEXT("1: frame a pair right after its pose starts, before the pose and the Studio style's scale are on them (the old way, for the reverse test)."));
static TAutoConsoleVariable<int32> CVarOkPairFrameWaitHandover(TEXT("ok.PairFrameWaitHandover"),1,
    TEXT("1: in an H scene, frame the pair only once the scene has taken her pose over from the pair's playback (0: on the style alone, the 12-15 way, for the reverse test)."));
static TAutoConsoleVariable<int32> CVarOkPairFrameTrace(TEXT("ok.PairFrameTrace"),0,
    TEXT("1: log her head, root and scale every tick for 3 s after a pair starts (OK pair head trace)."));
namespace
{
    // A pair waiting to be framed. "Still for N checks" is not "settled" (2026-12-15, conq1215r29: the pose's in-between
    // stood still at head 1248 for three checks, was framed, and the style's 1.19 came 0.65 s later with the head at 1350),
    // so the wait is on the event itself: the H panel says the asked style is on both (IsStyleOn), then one more tick for
    // the shapes it marked dirty. Outside an H scene there is no style: the pose's clock having moved is the event.
    struct FOkPairSettle{int32 Ticks=0,OnTicks=0;double Start=FPlatformTime::Seconds();bool bFramed=false;FString Waiting;};
    float OkHeadZ(const AKKPreviewActor* A){
        if(!IsValid(A)||!A->BodySkel||A->BodySkel->GetBoneIndex(TEXT("cf_j_head"))==INDEX_NONE)return NAN;
        return float(A->BodySkel->GetBoneLocation(TEXT("cf_j_head")).Z);}
    // The check, a second reading on its own: 1 s after the framing (or the settle, for the reverse test) her head is read
    // again and compared with the box the camera was framed on. Comparing the box with the head read at the moment of
    // framing could never fail: both came from the same reading (that check passed the 82 cm box that cut her head off).
    void OkPairFrameCheck(TWeakObjectPtr<UOKCharacterController> Weak,int32 Gen,bool bAtStart,float FramedHead){
        UOKCharacterController* C=Weak.Get();if(!C||Gen!=C->PairFrameGeneration)return;
        AKKPreviewActor* Her=C->PreviewActor.Get();if(!IsValid(Her))return;
        const FBox& Box=Her->LastPairFrameBox;const float Head=OkHeadZ(Her);
        // The styles asked for are printed with it: 12-15 passed only at her style -0.4 (an inherited setting) and failed at
        // the default, so a reading says which one it was taken at.
        static IConsoleVariable* const HerStyleVar=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.HScene.HerStyle"));
        static IConsoleVariable* const HisStyleVar=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.HScene.HisStyle"));
        UE_LOG(LogTemp,Display,TEXT("OK pair frame check: framed %s, head z when the style was on %.1f, 1 s later %.1f (scale %.2f, style her %.2f his %.2f), framed box z [%.1f, %.1f] (%.0f cm tall), covers_head=%d"),
            bAtStart?TEXT("at start"):TEXT("once the style was on"),FramedHead,Head,Her->GetActorScale3D().X,HerStyleVar?HerStyleVar->GetFloat():NAN,HisStyleVar?HisStyleVar->GetFloat():NAN,
            Box.Min.Z,Box.Max.Z,Box.Max.Z-Box.Min.Z,Box.IsValid&&!FMath::IsNaN(Head)&&Head>=Box.Min.Z&&Head<=Box.Max.Z?1:0);
    }
    // ok.PairFrameTrace 1: her head, root and scale every tick for 3 s after the pair starts, to see when the pose really
    // stands (2026-12-16: at the default style the style is "on" at once and the head was still rising).
    void OkPairHeadTrace(TWeakObjectPtr<UOKCharacterController> Weak,int32 Gen,double Start,int32 N){
        UOKCharacterController* C=Weak.Get();if(!C||Gen!=C->PairFrameGeneration||!C->GetWorld())return;
        AKKPreviewActor* Her=C->PreviewActor.Get();if(!IsValid(Her))return;
        FString Why;const bool bStyled=C->bHScene&&IsValid(C->HPanel)&&C->HPanel->IsStyleOn(&Why);
        UE_LOG(LogTemp,Display,TEXT("OK pair head trace: %d %.0f ms head %.1f root %.1f scale %.2f playback %s %.3f style %d"),N,(FPlatformTime::Seconds()-Start)*1000.,
            OkHeadZ(Her),Her->GetActorLocation().Z,Her->GetActorScale3D().X,IsValid(C->PairedPlayback)?TEXT("yes"):TEXT("none"),
            IsValid(C->PairedPlayback)?C->PairedPlayback->GetElapsed():-1.f,bStyled?1:0);
        if(FPlatformTime::Seconds()-Start<3.)C->GetWorld()->GetTimerManager().SetTimerForNextTick([Weak,Gen,Start,N](){OkPairHeadTrace(Weak,Gen,Start,N+1);});
    }
    void OkPairSettleStep(TWeakObjectPtr<UOKCharacterController> Weak,int32 Gen,TSharedRef<FOkPairSettle> S){
        UOKCharacterController* C=Weak.Get();if(!C||Gen!=C->PairFrameGeneration||!C->GetWorld())return;
        AKKPreviewActor* const Pair[2]={C->PreviewActor.Get(),C->PartnerActor.Get()};if(!IsValid(Pair[0])||!IsValid(Pair[1]))return;
        const bool bPlayed=IsValid(C->PairedPlayback)&&C->PairedPlayback->GetElapsed()>0.f;
        FString StyleWhy=C->bHScene?TEXT("no H panel"):TEXT("not an H scene");
        const bool bStyled=!C->bHScene||(IsValid(C->HPanel)&&C->HPanel->IsStyleOn(&StyleWhy));
        // What it waits for, each time that changes (a wait that never ends says why).
        const FString Waiting=FString::Printf(TEXT("playback %s, style %s"),!IsValid(C->PairedPlayback)?TEXT("none"):bPlayed?TEXT("running"):TEXT("not started"),*StyleWhy);
        if(Waiting!=S->Waiting){S->Waiting=Waiting;UE_LOG(LogTemp,Display,TEXT("OK pair frame wait: check %d (%.0f ms): %s"),S->Ticks,(FPlatformTime::Seconds()-S->Start)*1000.,*Waiting);}
        // In an H scene the style being on is one event (its styling opens only once the pose has played, TickStyle); the
        // other is the scene taking her pose over: while the pair's playback runs there her bones read one frozen value
        // (head 1266.4 for 370 ms, conq1216r29t, ok.PairFrameTrace), and her real pose arrives the tick the playback is gone
        // (0.47 s in, head 1357.0 and still). At her card's style (scale 1.00) the style is on at 0.32 s, before that, and the
        // box cut her at the waist (86 cm, 2026-12-16); at -0.4 the styling happened to end after it, which is why 12-15
        // passed. So both are waited for.
        const bool bHandedOver=!IsValid(C->PairedPlayback)||CVarOkPairFrameWaitHandover.GetValueOnGameThread()==0;
        const bool bReady=C->bHScene?(bStyled&&bHandedOver):bPlayed;
        S->OnTicks=bReady?S->OnTicks+1:0;++S->Ticks;
        const bool bTimeout=FPlatformTime::Seconds()-S->Start>5.;
        if(S->OnTicks>=2||bTimeout){
            const float Head=OkHeadZ(Pair[0]);
            UE_LOG(LogTemp,Display,TEXT("OK pair frame: style_on=%d after %d checks (%.0f ms; h scene %d) her head %.1f scale %.2f, his head %.1f scale %.2f, pose clock %.3f s"),
                bTimeout?0:1,S->Ticks,(FPlatformTime::Seconds()-S->Start)*1000.,C->bHScene?1:0,Head,Pair[0]->GetActorScale3D().X,OkHeadZ(Pair[1]),Pair[1]->GetActorScale3D().X,
                IsValid(C->PairedPlayback)?C->PairedPlayback->GetElapsed():-1.f);
            const bool bAtStart=S->bFramed;
            if(!S->bFramed)Pair[0]->FramePairedPose(Pair[1]);
            FTimerHandle Later;
            C->GetWorld()->GetTimerManager().SetTimer(Later,FTimerDelegate::CreateLambda([Weak,Gen,bAtStart,Head](){OkPairFrameCheck(Weak,Gen,bAtStart,Head);}),1.f,false);
            return;}
        C->GetWorld()->GetTimerManager().SetTimerForNextTick([Weak,Gen,S](){OkPairSettleStep(Weak,Gen,S);});
    }
}
void UOKCharacterController::FramePairWhenSettled(){
    if(!IsValid(PreviewActor)||!IsValid(PartnerActor)||!GetWorld())return;
    const int32 Gen=++PairFrameGeneration; // a newer pose (or the same one picked twice in a frame) takes over the wait
    TSharedRef<FOkPairSettle> S=MakeShared<FOkPairSettle>();
    // Reverse test: frame at once as before, and still wait for the pose to settle to run the same check on that box.
    if(CVarOkPairFrameAtStart.GetValueOnGameThread()!=0){UE_LOG(LogTemp,Display,TEXT("OK pair frame: at start (ok.PairFrameAtStart 1)"));PreviewActor->FramePairedPose(PartnerActor);S->bFramed=true;}
    if(CVarOkPairFrameTrace.GetValueOnGameThread()!=0)OkPairHeadTrace(TWeakObjectPtr<UOKCharacterController>(this),Gen,S->Start,0);
    OkPairSettleStep(TWeakObjectPtr<UOKCharacterController>(this),Gen,S);
}
void UOKCharacterController::OnPairStateSelected(FString Item,ESelectInfo::Type Type){
    if(Type!=ESelectInfo::Direct)NoteAction(TEXT("state"),Item);
    ++AnimationPrepareGeneration;PendingAnimationKind=-1;
    if(bSuppressPairControls||!PartnerActor||!PreviewActor||!FemalePairStates.Contains(Item)||!MalePairStates.Contains(Item))return;
    const int32 Index=SelectedPairCatalogueIndex();if(!NativePairs.IsValidIndex(Index))return;auto P=NativePairs[Index];
    auto Female=Selected.Sex==1?PreviewActor.Get():PartnerActor.Get();auto Male=Selected.Sex==0?PreviewActor.Get():PartnerActor.Get();
    const FString FemaleKey=(ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid())?ReadyPairs[Index]->FemaleKeys.FindRef(Item):Female->Session.NativePairClip(FemalePairStates[Item],int32(P->GetNumberField(TEXT("female_layer"))));
    const FString MaleKey=(ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid())?ReadyPairs[Index]->MaleKeys.FindRef(Item):Male->Session.NativePairClip(MalePairStates[Item],int32(P->GetNumberField(TEXT("male_layer"))));
    if(FemaleKey.IsEmpty()||MaleKey.IsEmpty()){ShowPairStatus(OKReaderT(TEXT("reader.pair.no_native_layer")),true);return;}
    if(PairRequestAt==0.)PairRequestAt=FPlatformTime::Seconds();
    if(Type!=ESelectInfo::Direct){PairClickAt=FPlatformTime::Seconds();PairFirstCommitAt=0.;PairCommitsInRequest=0;} // a state picked by hand
    if(ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid()&&ReadyPairs[Index]->Progress){
        const TSharedPtr<FOKPairProgress,ESPMode::ThreadSafe> Progress=ReadyPairs[Index]->Progress;
        const int32 StateReady=Progress->StateOf(Item);
        if(StateReady<0){ShowPairStatus(OKReaderT(TEXT("reader.pair.stage_failed")),true);return;}
        if(StateReady==0){
            // Still in the background queue: move it to the front and start it as soon as it is ready.
            Progress->Bump(Item);
            const int32 Gen=PairPrepareGeneration;
            TWeakObjectPtr<UOKCharacterController> Weak(this);
            bPairPreparing=true;ShowPairStatus(OKReaderT(TEXT("reader.pair.preparing_stage"))+Item+OKReaderT(TEXT("reader.pair.keeps_playing")),false);
            FTimerHandle Handle;GetWorld()->GetTimerManager().SetTimer(Handle,[Weak,Gen,Index,Item,Type,Progress](){
                auto* G=Weak.Get();if(!G||Gen!=G->PairPrepareGeneration)return;
                G->bPairPreparing=false;
                if(!G->PairCombo||G->SelectedPairCatalogueIndex()!=Index||!G->PairStateCombo||G->PairStateCombo->GetSelectedOption()!=Item)return;
                if(Progress->bCancelled&&Progress->StateOf(Item)==0){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.switch_cancelled")),true);return;}
                G->OnPairStateSelected(Item,Type);
            },.1f,false);return;
        }
    }
    if(!bPairClipPrepared&&!(ReadyPairs.IsValidIndex(Index)&&ReadyPairs[Index].IsValid())){
        auto* Game=UKKGameRoot::Get();if(!Game){ShowPairStatus(OKReaderT(TEXT("reader.pair.no_game_assets")),true);return;}
        const int32 Gen=++PairPrepareGeneration;const FString Root=PreviewActor->Session.IsPortable()?FOkSession::CommonPairRoot():Game->Root;
        const FString FemaleMotion=P->GetStringField(TEXT("female_motion")),MaleMotion=P->GetStringField(TEXT("male_motion"));
        TWeakObjectPtr<UOKCharacterController> Weak(this);TWeakObjectPtr<AKKPreviewActor> Preview=PreviewActor,Partner=PartnerActor;
        bPairPreparing=true;ShowPairStatus(OKReaderT(TEXT("reader.pair.preparing_clip")),true);
        const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.pair.busy_pair_clip")));
        Async(EAsyncExecution::Thread,[Weak,Preview,Partner,Gen,Index,Item,Type,Root,FemaleKey,MaleKey,FemaleMotion,MaleMotion,Busy](){
            const double Start=FPlatformTime::Seconds();
            const bool Ready=FOkSession::PrepareAnimationClip(Root,FemaleKey)&&FOkSession::PrepareAnimationClip(Root,MaleKey)&&FOkSession::PrepareAnimationPair(Root,Item,FemaleMotion,MaleMotion);
            const double Seconds=FPlatformTime::Seconds()-Start;
            AsyncTask(ENamedThreads::GameThread,[Weak,Preview,Partner,Gen,Index,Item,Type,Ready,Seconds,Busy](){
                auto* G=Weak.Get();if(!G||Gen!=G->PairPrepareGeneration)return;G->bPairPreparing=false;
                if(G->PreviewActor!=Preview.Get()||G->PartnerActor!=Partner.Get()||!Preview.IsValid()||!Partner.IsValid()||!G->PairCombo||G->SelectedPairCatalogueIndex()!=Index||!G->PairStateCombo||G->PairStateCombo->GetSelectedOption()!=Item){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.switch_cancelled")),true);return;}
                UE_LOG(LogTemp,Display,TEXT("OK animation clip worker ready=%d seconds=%.6f"),Ready?1:0,Seconds);
                if(!Ready){G->ShowPairStatus(OKReaderT(TEXT("reader.pair.clip_failed")),true);return;}
                G->bPairClipPrepared=true;G->OnPairStateSelected(Item,Type);G->bPairClipPrepared=false;
            });
        });return;
    }
    // Curve preparation alone does not make a newly loaded role's shaders
    // ready. Poll both roles before Start can reach its synchronous boundary.
    const bool FemaleReady=Female->PreparePlaybackMaterials(false);
    const bool MaleReady=Male->PreparePlaybackMaterials(false);
    if(!FemaleReady||!MaleReady){
        const int32 Gen=PairPrepareGeneration;
        TWeakObjectPtr<UOKCharacterController> Weak(this);TWeakObjectPtr<AKKPreviewActor> Preview=PreviewActor,Partner=PartnerActor;
        bPairPreparing=true;ShowPairStatus(OKReaderT(TEXT("reader.pair.both_materials_playing")),false);
        FTimerHandle Handle;GetWorld()->GetTimerManager().SetTimer(Handle,[Weak,Preview,Partner,Gen,Index,Item,Type](){
            auto* G=Weak.Get();if(!G||Gen!=G->PairPrepareGeneration||G->PreviewActor!=Preview.Get()||G->PartnerActor!=Partner.Get()||!Preview.IsValid()||!Partner.IsValid())return;
            G->bPairPreparing=false;
            if(!G->PairCombo||G->SelectedPairCatalogueIndex()!=Index||!G->PairStateCombo||G->PairStateCombo->GetSelectedOption()!=Item)return;
            G->bPairClipPrepared=true;G->OnPairStateSelected(Item,Type);G->bPairClipPrepared=false;
        },.05f,false);return;
    }
    const double CommitStart=FPlatformTime::Seconds();
    if(!PairedPlayback)PairedPlayback=GetWorld()->SpawnActor<AKKPairedPlayback>();if(!PairedPlayback){ShowPairStatus(OKReaderT(TEXT("reader.pair.pair_start_failed")),true);return;}FString Error;
    // In the room any pose can always start (user 2026-11-07): the two apart for whatever reason, he comes to her.
    if(bHScene&&IsValid(PreviewActor)&&IsValid(PartnerActor)&&!PreviewActor->PairFrame().Equals(PartnerActor->PairFrame(),.01f)){const FTransform Frame=PreviewActor->PairFrame();
        UE_LOG(LogTemp,Warning,TEXT("OK pair: partner brought to %s from %s (origin set %d / %d)"),*Frame.ToString(),*PartnerActor->PairFrame().ToString(),PreviewActor->bPairOriginSet,PartnerActor->bPairOriginSet);
        if(PartnerActor->bPairOriginSet)PartnerActor->PairOrigin=Frame;else PartnerActor->SetActorTransform(Frame);}
    if(!PairedPlayback->Start(Selected.Sex==1?PreviewActor.Get():PartnerActor.Get(),Selected.Sex==0?PreviewActor.Get():PartnerActor.Get(),FemaleKey,MaleKey,Item,P->GetStringField(TEXT("female_motion")),P->GetStringField(TEXT("male_motion")),Error)){ShowPairStatus(Error.IsEmpty()?OKReaderT(TEXT("reader.pair.pose_play_failed")):Error,true);PairedPlayback->Destroy();PairedPlayback=nullptr;if(HPanel)HPanel->PoseFailed(Error);return;}
    const double PlaybackDone=FPlatformTime::Seconds();
    ActiveBodyPairKey=FString::Printf(TEXT("%s:%d"),*P->GetStringField(TEXT("category")),P->GetIntegerField(TEXT("id")));
    OnPairSpeed(PairSpeedSlider?PairSpeedSlider->GetValue():.25f);
    if(GameAnimationParameters)GameAnimationParameters->SetVisibility(ESlateVisibility::Collapsed);
    ShowPairStatus(FString::Printf(TEXT("%s · %s"),*PairCombo->GetSelectedOption(),*Item),true);FramePairWhenSettled();
    const double FramingDone=FPlatformTime::Seconds();
    StartPairBreath();
    UE_LOG(LogTemp,Display,TEXT("OK pair commit playback_ms=%.3f framing_ms=%.3f speech_ms=%.3f"),(PlaybackDone-CommitStart)*1000.,(FramingDone-PlaybackDone)*1000.,(FPlatformTime::Seconds()-FramingDone)*1000.);
    // From the request (his click) to this commit, kept until the next frame: a commit later in the same frame belongs to the
    // same request and is measured from it, not from itself (the old PairRequestAt=0 here made the second one report 58 ms).
    const double CommitNow=FPlatformTime::Seconds();
    // A commit within 1 s of the click's first commit belongs to that click (the H panel's opening state right after it);
    // a later one (the scene's own flow moving on) is a request of its own, measured from its own request.
    if(PairClickAt>0.&&PairFirstCommitAt>0.&&CommitNow-PairFirstCommitAt>1.){PairClickAt=0.;PairFirstCommitAt=0.;PairCommitsInRequest=0;}
    const double From=PairClickAt>0.?PairClickAt:PairRequestAt>0.?PairRequestAt:CommitStart;
    if(++PairCommitsInRequest==1)PairFirstCommitAt=CommitNow;
    LastPairSwitchMs=(CommitNow-From)*1000.;
    UE_LOG(LogTemp,Display,TEXT("OK animation game-thread commit seconds=%.6f click_to_play_ms=%.3f (request -> first commit %.3f ms -> this commit %.3f ms, commit %d of this request)"),
        CommitNow-CommitStart,LastPairSwitchMs,(PairFirstCommitAt-From)*1000.,(CommitNow-PairFirstCommitAt)*1000.,PairCommitsInRequest);
    PairRequestAt=0.;if(PairClickAt<=0.){PairFirstCommitAt=0.;PairCommitsInRequest=0;}
}

void UOKCharacterController::OnGameAnimationParameter(const FString& Name,float Value)
{
    if(!PreviewActor||bSuppressClipCombo||!PreviewActor->SetGameAnimationFloat(Name,Value)) return;
    if(SelectedStudioRow.IsNone()) return;
    TSet<FString> Names;
    for(int32 I=0;I<PreviewActor->Session.AnimationFloatCount();++I) {FString N;float V,Min,Max;if(PreviewActor->Session.AnimationFloatAt(I,N,V,Min,Max)) Names.Add(N);}
    const FString Height=Names.Contains(TEXT("height1"))?TEXT("height1"):TEXT("height");
    const FString Breast=Names.Contains(TEXT("Breast1"))?TEXT("Breast1"):(Names.Contains(TEXT("Breast"))?TEXT("Breast"):TEXT("breast"));
    if(Name==Height) SavedStudioOptions.X=Value;
    if(Name==Breast) SavedStudioOptions.Y=Value;
    if(Name==TEXT("motion")) SavedStudioOptions.Z=Value;
}

// All workers own only immutable strings/arrays; no live session/UObject access.
struct FOKAnimationMenuJob {
 int32 Kind=0,Generation=0,LoadGeneration=0;ESelectInfo::Type Type=ESelectInfo::Direct;
 FString Item,Root,Source,Key,YureSource,YureOwner,Error;FName Row=NAME_None;
 TArray<FString> Names,StateNames;bool Ready=false,StudioH=false;double Start=0.;
 TWeakObjectPtr<AKKPreviewActor> Actor;
};
void UOKCharacterController::BeginAnimationPreparation(int32 Kind,const FString& Item,ESelectInfo::Type Type){
 // A new single selection also supersedes an in-flight paired selection,
 // while the already committed pair continues until this request is ready.
 CancelPairPreparation();
 ++AnimationPrepareGeneration;PendingAnimationKind=Kind;PendingAnimationItem=Item;PendingAnimationType=Type;
 // Preparation owns immutable data; the next selection may supersede it.
 if(GameClipCombo)GameClipCombo->SetIsEnabled(true);
 ShowAnimationStatus((Kind==0||Kind==3)?OKReaderT(TEXT("reader.anim.reading_list")) : OKReaderT(TEXT("reader.anim.preparing"))+Item+OKReaderT(TEXT("reader.anim.can_still_change")));
 if(!bAnimationPreparing)LaunchAnimationPreparation();
}
void UOKCharacterController::LaunchAnimationPreparation(){
 if(PendingAnimationKind<0)return;
 auto* Game=UKKGameRoot::Get();if(!Game||!PreviewActor||!PreviewActor->Session.IsOpen()){PendingAnimationKind=-1;bAnimationPreparing=false;if(GameClipCombo)GameClipCombo->SetIsEnabled(true);ShowAnimationStatus(OKReaderT(TEXT("reader.anim.load_character_first")),true);return;}
 auto Job=MakeShared<FOKAnimationMenuJob>();Job->Kind=PendingAnimationKind;Job->Item=PendingAnimationItem;Job->Type=PendingAnimationType;PendingAnimationKind=-1;
 Job->Generation=AnimationPrepareGeneration;Job->LoadGeneration=LoadGeneration;Job->Root=Game->Root;Job->Actor=PreviewActor;Job->Start=FPlatformTime::Seconds();
 if(Job->Kind==0)Job->Source=Job->Item==BaseMotionLabel()?FString():GameSourceKey(Job->Item);
 else if(Job->Kind==1){if(const FName* Row=GameMotionRows.Find(Job->Item))Job->Row=*Row;else {Job->Key=GameRawClipKeys.FindRef(Job->Item);if(Job->Key.IsEmpty()){ShowAnimationStatus(OKReaderT(TEXT("reader.anim.animation_not_found")),true);if(GameClipCombo)GameClipCombo->SetIsEnabled(true);return;}FString Source,Clip;Job->Source=Job->Key.Split(TEXT("|"),&Source,&Clip)?Source:FString();}}
 else if(Job->Kind==3)Job->Source=GameSourceKey(Job->Item.TrimStartAndEnd());
 else if(Job->Kind==4){Job->Source=SelectedGameSource;Job->Key=SelectedGameClip;Job->Row=SelectedStudioRow;}
 else if(Job->Kind==2){const int32 Index=StudioMotionCombo?StudioMotionCombo->FindOptionIndex(Job->Item)-1:INDEX_NONE;if(!StudioMotionRows.IsValidIndex(Index)){Job->Error=OKReaderT(TEXT("reader.anim.motion_not_found"));FinishAnimationPreparation(Job);return;}Job->Row=StudioMotionRows[Index];}
 if(!Job->Row.IsNone()){
  bool Motion=false;int32 Layer=0;if(!AnimationCatalog||!AnimationCatalog->StudioSettings(Job->Row,Job->StudioH,Layer,Motion)){Job->Error=OKReaderT(TEXT("reader.anim.catalog_invalid"));FinishAnimationPreparation(Job);return;}Job->Source=AnimationCatalog->StudioSource(Job->Row);AnimationCatalog->StudioYureSource(Job->Row,Job->YureSource,Job->YureOwner);
 }
 bAnimationPreparing=true;if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.anim.preparing_motion"))));
 // Portable resources are Unreal assets: enumerate/load on the game thread,
 // without invoking the native source-file preparation worker.
 if(PreviewActor->Session.IsPortable()&&!Job->Key.StartsWith(TEXT("states:"))){
  Job->Names=Job->Source.IsEmpty()?PreviewActor->Session.ClipNames():PreviewActor->Session.ClipNamesForSource(Job->Source);
  if(!Job->Row.IsNone())Job->Error=OKReaderT(TEXT("reader.anim.offline_needs_import"));
  else Job->Ready=(Job->Kind==0||Job->Kind==3)?!Job->Names.IsEmpty():PreviewActor->Session.HasAnimationClip(Job->Key);
  FinishAnimationPreparation(Job);return;
 }
 // Common original controllers are decoded/prepared off the game thread,
 // just like native game animations. Imported Unreal clips use the path above.
 const FString MakerRoot=NativeMakerAnimationRoots.FindRef(Job->Key);
 if(!MakerRoot.IsEmpty())Job->Root=MakerRoot;
 else if(PreviewActor->Session.IsPortable())Job->Root=FOkSession::CommonPairRoot();
 TWeakObjectPtr<UOKCharacterController> Weak(this);
 const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.anim.busy_load_motion")));
 Async(EAsyncExecution::Thread,[Weak,Job,Busy](){
  // Exact catalogue keys already identify their source and state. Prepare in
  // one native scope so source indexing and curve loading reuse the same bytes.
  // Only source browsing / Studio row resolution needs a separate names list.
  if(!Job->Key.IsEmpty()&&Job->Row.IsNone()&&Job->Kind!=0&&Job->Kind!=3){
   Job->Ready=FOkSession::PrepareAnimationClip(Job->Root,Job->Key);
   UE_LOG(LogTemp,Display,TEXT("OK animation menu phase=prepare generation=%d ms=%.3f ready=%d root=%s key=%s"),Job->Generation,(FPlatformTime::Seconds()-Job->Start)*1000.,Job->Ready,*Job->Root,*Job->Key);
   AsyncTask(ENamedThreads::GameThread,[Weak,Job,Busy](){if(auto* G=Weak.Get())G->FinishAnimationPreparation(Job);});return;
  }
  const double LabelsStart=FPlatformTime::Seconds();
  Job->Names=FOkSession::AnimationSourceNames(Job->Root,Job->Source);
  UE_LOG(LogTemp,Display,TEXT("OK animation menu phase=labels generation=%d ms=%.3f names=%d key=%s"),Job->Generation,(FPlatformTime::Seconds()-LabelsStart)*1000.,Job->Names.Num(),*Job->Key);
  if(Job->Kind==3&&!Job->Source.StartsWith(TEXT("states:")))Job->StateNames=FOkSession::AnimationSourceNames(Job->Root,TEXT("states:")+Job->Source);
  AsyncTask(ENamedThreads::GameThread,[Weak,Job,Busy](){
   auto* G=Weak.Get();if(!G)return;
   if(Job->Generation!=G->AnimationPrepareGeneration||Job->Actor.Get()!=G->PreviewActor||Job->LoadGeneration!=G->LoadGeneration){G->FinishAnimationPreparation(Job);return;}
   if(!Job->Row.IsNone()&&(!G->AnimationCatalog||!G->AnimationCatalog->ResolveStudioAnimation(Job->Row,Job->Names,Job->Key,Job->Error))){G->FinishAnimationPreparation(Job);return;}
   if(Job->Kind==0||Job->Kind==3){Job->Ready=!Job->Names.IsEmpty();G->FinishAnimationPreparation(Job);return;}
   G->ShowAnimationStatus(OKReaderT(TEXT("reader.anim.loading_motion"))+Job->Item+OKReaderT(TEXT("reader.anim.can_still_change")));
   Async(EAsyncExecution::Thread,[Weak,Job,Busy](){
    Job->Ready=(Job->Row.IsNone()||!Job->StudioH)?FOkSession::PrepareAnimationClip(Job->Root,Job->Key):FOkSession::PrepareStudioAnimation(Job->Root,Job->Key,Job->YureSource,Job->YureOwner);
    AsyncTask(ENamedThreads::GameThread,[Weak,Job,Busy](){if(auto* G=Weak.Get())G->FinishAnimationPreparation(Job);});
   });
  });
 });
}
void UOKCharacterController::FinishAnimationPreparation(TSharedRef<FOKAnimationMenuJob> Job){
 const bool Current=Job->Generation==AnimationPrepareGeneration&&Job->LoadGeneration==LoadGeneration&&Job->Actor.IsValid()&&Job->Actor.Get()==PreviewActor&&(Job->Kind!=3||(GameSourceInput&&GameSourceKey(GameSourceInput->GetText().ToString().TrimStartAndEnd())==Job->Source));
 if(Current){
  if(Job->Ready){
   PreparedAnimationNames=MoveTemp(Job->Names);PreparedAnimationStateNames=MoveTemp(Job->StateNames);bAnimationPrepared=true;
   const double Commit=FPlatformTime::Seconds();
   switch(Job->Kind){case 0:OnGameSourceSelected(Job->Item,Job->Type);break;case 1:OnGameClipSelected(Job->Item,Job->Type);break;case 2:OnStudioMotionSelected(Job->Item,Job->Type);break;case 3:OnLoadGameSource();break;case 4:OnReplayPlayback();break;}
   LastAnimationCommitMs=(FPlatformTime::Seconds()-Commit)*1000.;
   UE_LOG(LogTemp,Display,TEXT("OK animation menu ready=1 kind=%d worker_total_ms=%.3f commit_ms=%.3f"),Job->Kind,(Commit-Job->Start)*1000.,(FPlatformTime::Seconds()-Commit)*1000.);
   bAnimationPrepared=false;PreparedAnimationNames.Reset();PreparedAnimationStateNames.Reset();
  }else {
   const FString Error=Job->Error.IsEmpty()?((Job->Kind==0||Job->Kind==3)?OKReaderT(TEXT("reader.anim.source_has_no_motion")):OKReaderT(TEXT("reader.anim.prepare_failed_keep"))):Job->Error;
   ShowAnimationStatus(Error,true);if(InspectorText)InspectorText->SetText(FText::FromString(Error));
   // The failed source was never committed: keep its prior list and selector consistent.
   if(Job->Kind==0&&GameSourceCombo){bSuppressClipCombo=true;GameSourceCombo->SetSelectedOption(SelectedGameSource.IsEmpty()?BaseMotionLabel():GameSourceLabel(SelectedGameSource));bSuppressClipCombo=false;}
   // A clip or studio motion that failed: the menu goes back to what still plays, not left on the one that did not load.
   if((Job->Kind==1||Job->Kind==2)&&GameClipCombo){const FString Playing=AnimationOptionForSelection();bSuppressClipCombo=true;if(Playing.IsEmpty())GameClipCombo->ClearSelection();else GameClipCombo->SetSelectedOption(Playing);bSuppressClipCombo=false;}
   UE_LOG(LogTemp,Warning,TEXT("OK animation menu ready=0 kind=%d source=%s error=%s"),Job->Kind,*Job->Source,*Error);
  }
 }else {
  UE_LOG(LogTemp,Display,TEXT("OK animation menu stale=1 kind=%d generation=%d"),Job->Kind,Job->Generation);
  if(PendingAnimationKind<0)ShowAnimationStatus(OKReaderT(TEXT("reader.anim.prepare_cancelled")));
 }
 bAnimationPreparing=false;
 if(PendingAnimationKind>=0)LaunchAnimationPreparation();
 if(GameClipCombo)GameClipCombo->SetIsEnabled(true);
}

FString UOKCharacterController::AnimationOptionForSelection() const
{
 if (!SelectedStudioRow.IsNone())
  for (const FString& Option : GameMotionOptions)
   if (GameMotionRows.FindRef(Option) == SelectedStudioRow) return Option;
 return GameClipLabels.FindRef(SelectedGameClip);
}

void UOKCharacterController::AddAnimationSourceClips(const FString& Source, const TArray<FString>& Clips)
{
 for (const FString& Clip : Clips)
 {
  const FString Key = Source.IsEmpty() ? Clip : Source + TEXT("|") + Clip;
  if (GameClipLabels.Contains(Key)) continue;
  FString Bundle, Name;
  if (!Key.Split(TEXT("|"), &Bundle, &Name)) Name = Clip;
  if (!GameSourceMatchesSex(Bundle, Selected.Sex)) continue;
  // Only the word in front of the clip's own name: the row is looked up by GameRawClipKeys, never
  // by reading this back out of the option.
  const TCHAR* GroupId = TEXT("reader.anim.g_basic");
  if (Bundle == TEXT("video:")) GroupId = TEXT("reader.anim.g_video");
  else if (Bundle.Contains(TEXT("studio"))) GroupId = TEXT("reader.anim.g_studio");
  else if (Bundle.Contains(TEXT("h/anim/"))) GroupId = TEXT("reader.anim.g_h");
  else if (Bundle.Contains(TEXT("esthetic/"))) GroupId = TEXT("reader.anim.g_esthetic");
  else if (Bundle.Contains(TEXT("adv/"))) GroupId = TEXT("reader.anim.g_talk");
  else if (Bundle.Contains(TEXT("action/"))) GroupId = TEXT("reader.anim.g_daily");
  else if (Bundle.Contains(TEXT("custom/"))) GroupId = TEXT("reader.anim.g_editor");
  FString Group = OKReaderT(GroupId);
  if (Bundle.StartsWith(TEXT("states:"))) Group += OKReaderT(TEXT("reader.anim.g_state_suffix"));
  const FString Base = Group + TEXT("：") + Name;
  FString Option = Base;
  int32 Suffix = 1;
  // Duplicate names remain independently selectable; only the lookup stores
  // their source paths. Never resolve playback by a bare display name.
  while (GameRawClipKeys.Contains(Option) || GameMotionRows.Contains(Option))
   Option = Base + FString::Printf(TEXT(" (%d)"), ++Suffix);
  GameRawClipKeys.Add(Option, Key);
  GameClipLabels.Add(Key, Option);
 }
}

void UOKCharacterController::PopulateGameClips(const TArray<FString>& Clips,const FString& Selection)
{
 if (!GameClipCombo) return;
 TGuardValue<bool> Suppress(bSuppressClipCombo, true);
 AddAnimationSourceClips(SelectedGameSource, Clips);
 GameClipCombo->ClearOptions();
 GameClipCombo->AddOption(OKReaderT(TEXT("reader.anim.choose_game_motion")));
 TArray<FString> RawOptions;
 GameRawClipKeys.GetKeys(RawOptions);
 RawOptions.Sort();
 for (const FString& Option : DemoAnimationOptions) GameClipCombo->AddOption(Option);
 for (const FString& Option : RawOptions) if(!DemoAnimationOptions.Contains(Option)) GameClipCombo->AddOption(Option);
 for (const FString& Option : GameMotionOptions) GameClipCombo->AddOption(Option);
 FString Option = Selection.IsEmpty() ? AnimationOptionForSelection() : Selection;
 if (GameClipCombo->FindOptionIndex(Option) < 0)
  Option = GameClipLabels.FindRef(SelectedGameSource.IsEmpty() ? Selection : SelectedGameSource + TEXT("|") + Selection);
 const int32 Index = GameClipCombo->FindOptionIndex(Option);
 GameClipCombo->SetSelectedIndex(Index > 0 ? Index : 0);
}

void UOKCharacterController::AddDemoAnimations()
{
 FString Json;
 TSharedPtr<FJsonObject> Catalog;
 if(!FFileHelper::LoadFileToString(Json,*(FOkSession::CommonPairRoot()/TEXT("editor-demos.json")))||
    !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Catalog)||!Catalog.IsValid())return;
 const TArray<TSharedPtr<FJsonValue>>* Rows=nullptr;
 if(!Catalog->TryGetArrayField(TEXT("demos"),Rows))return;
 for(const auto& Value:*Rows)
 {
  const auto Row=Value->AsObject();if(!Row.IsValid())continue;
  bool Enabled=false;FString Key,Label;double Id=0;
  if(!Row->TryGetBoolField(Selected.Sex==0?TEXT("male"):TEXT("female"),Enabled)||!Enabled||
     !Row->TryGetStringField(TEXT("key"),Key)||!Row->TryGetStringField(TEXT("label"),Label)||
     !Row->TryGetNumberField(TEXT("id"),Id)||!Key.StartsWith(TEXT("states:controller@")))continue;
  FString Option=TEXT("Demo：")+Label;
  if(GameRawClipKeys.Contains(Option)||GameMotionRows.Contains(Option))Option+=FString::Printf(TEXT(" (%d)"),int32(Id));
  GameRawClipKeys.Add(Option,Key);GameClipLabels.Add(Key,Option);DemoAnimationOptions.Add(Option);
 }
}

void UOKCharacterController::BuildAnimationLookup()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryAnimLookup);
 if (!PreviewActor || !PreviewActor->Session.IsOpen()) return;
 const int32 Generation = ++AnimationLookupGeneration;
 const int32 ActorGeneration = LoadGeneration;
 GameRawClipKeys.Reset();
 GameClipLabels.Reset();
 DemoAnimationOptions.Reset();
 AddDemoAnimations();
 // Imported portable clips already carry exact bundle identity. Native basic
 // clips retain the game's built-in aliases, independently of the last source.
 AddAnimationSourceClips(FString(), PreviewActor->Session.ClipNames());
 if (!SelectedGameClip.IsEmpty()) AddAnimationSourceClips(FString(), {SelectedGameClip});
 if (PreviewActor->Session.IsPortable())
 {
  // A portable card can play the imported shared clips without a game install.
  GameMotionRows.Reset(); GameMotionOptions.Reset();
  if (StudioCategoryCombo) StudioCategoryCombo->SetVisibility(ESlateVisibility::Collapsed);
  if (StudioMotionCombo) StudioMotionCombo->SetVisibility(ESlateVisibility::Collapsed);
  bAnimationLookupBuilding = false;
  PopulateGameClips({});
  return;
 }
 if (StudioCategoryCombo) StudioCategoryCombo->SetVisibility(ESlateVisibility::Visible);
 if (StudioMotionCombo) StudioMotionCombo->SetVisibility(ESlateVisibility::Visible);
 PopulateGameClips({});
 // Parsing every animation bundle here saturates disk and the allocator for minutes
 // and shows up as stepped bars on stat unitgraph. A capture does not need the list.
 if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_NO_CLOTHING_WARM")) == TEXT("1"))
 {
  bAnimationLookupBuilding = false;
  UE_LOG(LogTemp, Display, TEXT("OK animation lookup skipped (capture)"));
  return;
 }
 TArray<FString> Sources = PreviewActor->Session.ClipSources();
 Sources.Sort();
 const FString Root = UKKGameRoot::Get()->Root;
 const int32 Sex = Selected.Sex;
 bAnimationLookupBuilding = true;
 ShowAnimationStatus(OKReaderT(TEXT("reader.anim.building_catalog")));
 TWeakObjectPtr<UOKCharacterController> Weak(this);
 const auto Busy=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.anim.busy_catalog")));
 Async(EAsyncExecution::Thread, [Weak, Generation, ActorGeneration, Root, Sex, Busy, Sources = MoveTemp(Sources)]()
 {
  if (FRunnableThread* Thread = FRunnableThread::GetRunnableThread()) Thread->SetThreadPriority(TPri_Lowest);
  FOkSession::SetThreadBackground(true);
  TArray<TPair<FString, TArray<FString>>> Entries;
  for (const FString& Source : Sources)
   if (GameSourceMatchesSex(Source, Sex))
   {
    Entries.Emplace(Source, FOkSession::AnimationSourceNames(Root, Source));
    // One bundle can be hundreds of megabytes. Yield so the view's frame does not step.
    FPlatformProcess::Sleep(0.002f);
   }
  AsyncTask(ENamedThreads::GameThread, [Weak, Generation, ActorGeneration, Entries = MoveTemp(Entries)]()
  {
   auto* G = Weak.Get();
   if (!G || G->AnimationLookupGeneration != Generation || G->LoadGeneration != ActorGeneration) return;
   for (const auto& Entry : Entries) G->AddAnimationSourceClips(Entry.Key, Entry.Value);
   G->bAnimationLookupBuilding = false;
   G->PopulateGameClips({});
   if (!G->bAnimationPreparing && G->SelectedGameClip.IsEmpty())
    G->ShowAnimationStatus(OKReaderT(TEXT("reader.anim.search_and_play")));
   UE_LOG(LogTemp, Display, TEXT("OK animation lookup ready=1 sources=%d raw=%d catalog=%d"), Entries.Num(), G->GameRawClipKeys.Num(), G->GameMotionRows.Num());
  });
 });
}
FString UOKCharacterController::VideoClipTimeLabel() const{
 if(!IsValid(PreviewActor)||PreviewActor->PoseMode!=2||!FOkSession::IsVideoClipKey(SelectedGameClip))return FString();
 const float Duration=FMath::Max(PreviewActor->AnimDuration,1.e-3f);
 const float Time=PreviewActor->bGameAnimLooping?FMath::Fmod(PreviewActor->AnimPhase,Duration):FMath::Min(PreviewActor->AnimPhase,Duration);
 // Video clips are written at 30 fps (Tools/video_motion); the frame matches motion.npz rows.
 auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("name"),SelectedGameClip.Mid(7));Args->SetStringField(TEXT("at"),FString::Printf(TEXT("%.2f"),Time));Args->SetStringField(TEXT("length"),FString::Printf(TEXT("%.2f"),Duration));Args->SetNumberField(TEXT("frame"),FMath::FloorToInt(Time*30.f+1.e-3f));
 return OKReaderMsg(TEXT("reader.anim.video_frame"),Args);
}
bool UOKCharacterController::PlayVideoMotion(const FString& Key,const FString& Label){
 PendingVideoPair.Reset();  // a newer selection replaces a pair waiting for its partner
 if(!PreviewActor||!PreviewActor->Session.IsOpen()){ShowAnimationStatus(OKReaderT(TEXT("reader.anim.load_character_first")),true);return false;}
 OnStopPair();
 PreviewActor->SetActorTickEnabled(true);
 if(!PreviewActor->SetGameAnimation(Key)){ShowAnimationStatus(OKReaderT(TEXT("reader.anim.video_failed"))+Label,true);return false;}
 SelectedStudioRow=NAME_None;SelectedGameClip=Key;SelectedGameSource=TEXT("video:");
 {TGuardValue<bool> Suppress(bSuppressClipCombo,true);if(GameClipCombo)GameClipCombo->SetSelectedIndex(0);}
 RefreshGameAnimationParameters();ShowAnimationStatus(OKReaderT(TEXT("reader.anim.playing_video"))+Label);
 return true;
}
FString UOKCharacterController::PlayVideoPair(const FString& FemaleKey,const FString& MaleKey,const FString& Label){
 if(!PreviewActor||!PreviewActor->Session.IsOpen())return OKReaderT(TEXT("reader.anim.load_character_first"));
 // Keep the loaded partner (OnStopPair would destroy it); only stop native pair playback.
 CancelPairPreparation();
 if(IsValid(PairedPlayback)){PairedPlayback->Stop();PairedPlayback->Destroy();PairedPlayback=nullptr;}
 const bool bMain=Selected.Sex!=0;  // the main character plays the female part unless it is male
 AKKPreviewActor* Female=bMain?PreviewActor.Get():PartnerActor.Get();
 AKKPreviewActor* Male=bMain?PartnerActor.Get():PreviewActor.Get();
 const bool bPartner=IsValid(PartnerActor)&&PartnerActor->Session.IsOpen();
 if(bPartner)PartnerActor->SetActorTransform(PreviewActor->GetActorTransform());
 auto Play=[](AKKPreviewActor* A,const FString& Key){if(!IsValid(A)||!A->Session.IsOpen())return false;A->SetActorTickEnabled(true);return A->SetGameAnimation(Key);};
 const bool F=bMain||bPartner?Play(Female,FemaleKey):false;
 const bool M=!bMain||bPartner?Play(Male,MaleKey):false;
 SelectedStudioRow=NAME_None;SelectedGameClip=bMain?FemaleKey:MaleKey;SelectedGameSource=TEXT("video:");
 {TGuardValue<bool> Suppress(bSuppressClipCombo,true);if(GameClipCombo)GameClipCombo->SetSelectedIndex(0);}
 FString Text;bool bError=false;auto Args=MakeShared<FJsonObject>();Args->SetStringField(TEXT("motion"),Label);
 if(!bPartner&&bMain&&!bPartnerLoadInFlight&&PartnerMalePaths.Num()>0){
  // No partner yet: load the selected (or first) male card and start the pair when it is ready.
  const int32 Index=PartnerMalePaths.IsValidIndex(SelectedPartnerMale)?SelectedPartnerMale:0;
  PendingVideoPair={FemaleKey,MaleKey,Label};
  LoadPartnerFromPath(PartnerMalePaths[Index]);
  Args->SetStringField(TEXT("name"),PartnerMaleLabels[Index]);Text=OKReaderMsg(TEXT("reader.anim.auto_loading_male"),Args);
  bError=!F;
 }
 else if(!bPartner){Args->SetStringField(TEXT("side"),OKReaderT(bMain?TEXT("reader.anim.female"):TEXT("reader.anim.male")));
  Args->SetStringField(TEXT("why"),bMain?OKReaderT(TEXT("reader.anim.no_male_card_found")):OKReaderT(TEXT("reader.anim.main_is_male")));
  Text=OKReaderMsg(TEXT("reader.anim.one_side_only"),Args);bError=!(bMain?F:M);}
 else if(F&&M){Text=OKReaderMsg(TEXT("reader.anim.pair_playing"),Args);bVideoPairActive=true;}
 else {Args->SetStringField(TEXT("female"),OKReaderT(F?TEXT("reader.anim.ok"):TEXT("reader.anim.failed")));Args->SetStringField(TEXT("male"),OKReaderT(M?TEXT("reader.anim.ok"):TEXT("reader.anim.failed")));Text=OKReaderMsg(TEXT("reader.anim.pair_failed"),Args);bError=true;}
 ShowAnimationStatus(Text,bError);
 return Text;
}
void UOKCharacterController::KeepPartnerForReload(){
 // A clothes/outfit change reloads the same card; only a different card ends the pair.
 const bool bSameCard=IsValid(PreviewActor)&&IsValid(PartnerActor)&&Entries.IsValidIndex(SelectedIndex)&&FPaths::IsSamePath(PreviewCardPath,Entries[SelectedIndex].Path);
 if(!bSameCard){OnStopPair();return;}
 PendingVideoPair.Reset();CancelPairPreparation();
 // Native pair playback drives the old preview actor; restart it on the reloaded one.
 if(IsValid(PairedPlayback)){PairedPlayback->Stop();PairedPlayback->Destroy();PairedPlayback=nullptr;PairRestoreKind=2;}
 else PairRestoreKind=bVideoPairActive?1:0;
}
void UOKCharacterController::RestorePairAfterReload(){
 const int32 Kind=PairRestoreKind;PairRestoreKind=0;
 if(!Kind||!IsValid(PreviewActor)||!IsValid(PartnerActor))return;
 PartnerActor->SetActorTransform(PreviewActor->GetActorTransform());
 if(Kind==1){
  // The reloaded character restarts its clip; take the partner's clock so both stay in step.
  if(PreviewActor->PoseMode==2&&PartnerActor->PoseMode==2){PreviewActor->AnimPhase=PartnerActor->AnimPhase;PreviewActor->ApplyPoseFrame(0.f,false);}
  return;
 }
 if(PairStateCombo&&PairStateCombo->GetSelectedIndex()>0)OnPairStateSelected(PairStateCombo->GetSelectedOption(),ESelectInfo::Direct);
}
void UOKCharacterController::OnFaceFlattenLabel(float Value){
	if(FaceFlattenLabel)FaceFlattenLabel->SetText(FText::FromString(OKReaderMsg(TEXT("reader.face.squash"),OKReaderArgs(TEXT("value"),FString::Printf(TEXT("%.2f"),Value)))));
}
void UOKCharacterController::ShowAnimationStatusId(const TCHAR* Id){
	ShowAnimationStatus(OKReaderT(Id));
	AnimationStatusId=Id;
}
void UOKCharacterController::ShowAnimationStatus(const FString& Text,bool bError){
	AnimationStatusId.Reset();
 if(AnimationStatus){AnimationStatus->SetText(FText::FromString(Text));AnimationStatus->SetColorAndOpacity(FSlateColor(bError?FLinearColor(1.f,.35f,.25f):FLinearColor(1.f,.92f,.45f)));}
}

void UOKCharacterController::OnGameClipSelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	if (SelectionType != ESelectInfo::Direct) NoteAction(TEXT("clip"), SelectedItem);
	if (!bSuppressClipCombo && PreviewActor && GameClipCombo && GameClipCombo->FindOptionIndex(SelectedItem) > 0)
	{
		PendingVideoPair.Reset();bVideoPairActive=false;
		if(!bAnimationPrepared){BeginAnimationPreparation(1,SelectedItem,SelectionType);return;}
		if(const FName* Row=GameMotionRows.Find(SelectedItem)){ApplyStudioMotion(*Row,SelectedItem);return;}
		OnStopPair();
		PreviewActor->SetActorTickEnabled(true);
		const FString Key=GameRawClipKeys.FindRef(SelectedItem);
		if(Key.IsEmpty()){ShowAnimationStatus(OKReaderT(TEXT("reader.anim.animation_not_found")),true);return;}
		if(DemoAnimationOptions.Contains(SelectedItem)){
			SelectedGameSceneMode=1;
			TGuardValue<bool> Suppress(bSuppressClipCombo,true);
			if(GameSceneCombo)GameSceneCombo->SetSelectedIndex(1);
			PreviewActor->SetGameSceneMode(1,false);
		}
		if (PreviewActor->SetGameAnimation(Key,true,NativeMakerAnimationRoots.FindRef(Key))) {
            SelectedStudioRow=NAME_None;SelectedGameClip=Key;
            FString Source,Clip;SelectedGameSource=Key.Split(TEXT("|"),&Source,&Clip)?Source:FString();
            const bool Previous=bSuppressClipCombo;bSuppressClipCombo=true;
            const FString Label=SelectedGameSource.IsEmpty()?BaseMotionLabel():GameSourceLabel(SelectedGameSource);
            if(GameSourceCombo->FindOptionIndex(Label)<0)GameSourceCombo->AddOption(Label);
            GameSourceCombo->SetSelectedOption(Label);bSuppressClipCombo=Previous;
            RefreshGameAnimationParameters();ShowAnimationStatus(OKReaderT(TEXT("reader.anim.playing"))+SelectedItem);
        }
		else ShowAnimationStatus(OKReaderT(TEXT("reader.anim.apply_failed")),true);
	}
}

void UOKCharacterController::OnGameSourceSelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	if (bSuppressClipCombo || !PreviewActor || !PreviewActor->Session.IsOpen() || !GameClipCombo)
	{
		return;
	}
	if(!bAnimationPrepared){BeginAnimationPreparation(0,SelectedItem,SelectionType);return;}
	CancelPairPreparation();
	SelectedGameSource = SelectedItem == BaseMotionLabel() ? FString() : GameSourceKey(SelectedItem);
	// Source browsing keeps the current animation until a prepared clip is chosen.
	RefreshGameAnimationParameters();
	bSuppressClipCombo = true;
	const TArray<FString>& Clips = PreparedAnimationNames;
	PopulateGameClips(Clips);
	bSuppressClipCombo = false;
	{auto Args=MakeShared<FJsonObject>();Args->SetNumberField(TEXT("count"),Clips.Num()); ShowAnimationStatus(OKReaderMsg(TEXT("reader.anim.clips_loaded"),Args));}
	if(InspectorText)InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.anim.source_loaded"))));
}
void UOKCharacterController::SyncGameAnimationSelection(const FString& Key)
{
    FString Source,Clip;if(!Key.Split(TEXT("|"),&Source,&Clip)){Source.Reset();Clip=Key;}
    SelectedGameClip=Key;SelectedGameSource=Source;SelectedStudioRow=NAME_None;
    TGuardValue<bool> Suppress(bSuppressClipCombo,true);
    if(GameSourceCombo){const FString Label=Source.IsEmpty()?BaseMotionLabel():GameSourceLabel(Source);if(GameSourceCombo->FindOptionIndex(Label)<0)GameSourceCombo->AddOption(Label);GameSourceCombo->SetSelectedOption(Label);}
    AddAnimationSourceClips(FString(), {Key});
    PopulateGameClips({});
    RefreshGameAnimationParameters();
}

void UOKCharacterController::OnGameSceneSelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	if (SelectionType != ESelectInfo::Direct) NoteAction(TEXT("scene"), SelectedItem);
	if (bSuppressClipCombo || !GameSceneCombo)
	{
		return;
	}
	const int32 Mode = GameSceneCombo->FindOptionIndex(SelectedItem);
	if (Mode < 0 || Mode > 4)
	{
		return;
	}
	OnStopPair();
	SelectedGameSceneMode = Mode;
	if (PreviewActor && PreviewActor->Session.IsOpen())
	{
		PreviewActor->SetGameSceneMode(Mode);
	}
}

void UOKCharacterController::OnLoadGameSource()
{
	if (!PreviewActor || !PreviewActor->Session.IsOpen() || !GameSourceInput || !GameSourceCombo)
	{
		return;
	}
	const FString Source = GameSourceKey(GameSourceInput->GetText().ToString().TrimStartAndEnd());
	if (Source.IsEmpty()) { return; }
	if(!bAnimationPrepared){BeginAnimationPreparation(3,Source,ESelectInfo::Direct);return;}
	CancelPairPreparation();
	const TArray<FString>& Clips = PreparedAnimationNames;
	if (Clips.IsEmpty())
	{
		if (InspectorText) InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.anim.source_no_clips"))));
		return;
	}
	const FString SourceLabel = GameSourceLabel(Source);
	if (GameSourceCombo->FindOptionIndex(SourceLabel) < 0)
	{
		GameSourceCombo->AddOption(SourceLabel);
	}
	if (!Source.StartsWith(TEXT("states:")))
	{
		const FString StateSource = TEXT("states:") + Source;
		if (!PreparedAnimationStateNames.IsEmpty())
		{
			const FString StateLabel = GameSourceLabel(StateSource);
			if (GameSourceCombo->FindOptionIndex(StateLabel) < 0) GameSourceCombo->AddOption(StateLabel);
		}
	}
	// SetSelectedOption emits no event for an unchanged option. Apply the prepared
	// list explicitly so reloading the same source refreshes without a second worker.
	bSuppressClipCombo=true;GameSourceCombo->SetSelectedOption(SourceLabel);bSuppressClipCombo=false;
	OnGameSourceSelected(SourceLabel,ESelectInfo::Direct);
}

void UOKCharacterController::RefreshStudioCatalog()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryStudioCatalog);
	if (!StudioCategoryCombo || !StudioMotionCombo) return;
	StudioCategoryRows.Reset(); StudioMotionRows.Reset();GameMotionRows.Reset();GameMotionOptions.Reset();
	StudioCategoryCombo->ClearOptions(); StudioCategoryCombo->AddOption(OKReaderT(TEXT("reader.anim.studio_category")));
	StudioMotionCombo->ClearOptions(); StudioMotionCombo->AddOption(OKReaderT(TEXT("reader.anim.choose_studio_motion")));
	const FKKExportCatalogTable* Table = AnimationCatalog ? AnimationCatalog->FindTable(TEXT("studio_catalog")) : nullptr;
	if (Table)
	{
		for (FName Row : Table->RowOrder)
		{
			const FString Kind = AnimationCatalog->GetCell(Table->Name, Row, TEXT("kind"));
			if (Kind != TEXT("anime") && Kind != TEXT("hanime")) continue;
			const FString Group = AnimationCatalog->GetCell(Table->Name, Row, TEXT("group_name"));
			const FString Category = AnimationCatalog->GetCell(Table->Name, Row, TEXT("category_name"));
			const FString Label = (Kind == TEXT("hanime") ? OKReaderT(TEXT("reader.anim.intimate_prefix")) : OKReaderT(TEXT("reader.anim.src_studio_prefix")))
				+ Group + TEXT(" / ") + Category;
			StudioCategoryRows.FindOrAdd(Label).Add(Row);
            const FString Base=Label+TEXT(" / ")+AnimationCatalog->GetCell(Table->Name,Row,TEXT("name"));
            FString Option=Base;int32 Suffix=1;
            while(GameMotionRows.Contains(Option))Option=Base+FString::Printf(TEXT(" (%d)"),++Suffix);
            GameMotionRows.Add(Option,Row);GameMotionOptions.Add(Option);
		}
		TArray<FString> Labels; StudioCategoryRows.GetKeys(Labels); Labels.Sort();
		for (const FString& Label : Labels) StudioCategoryCombo->AddOption(Label);
	}
	StudioCategoryCombo->SetSelectedIndex(0); StudioMotionCombo->SetSelectedIndex(0);
}

void UOKCharacterController::OnStudioCategorySelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	if (bSuppressClipCombo || !StudioMotionCombo || !AnimationCatalog) return;
	++AnimationPrepareGeneration;PendingAnimationKind=-1;
	bSuppressClipCombo = true;
	StudioMotionRows.Reset(); StudioMotionCombo->ClearOptions();
	StudioMotionCombo->AddOption(OKReaderT(TEXT("reader.anim.choose_studio_motion")));
	if (const TArray<FName>* Rows = StudioCategoryRows.Find(SelectedItem))
	{
		TSet<FString> Used;Used.Add(StudioMotionCombo->GetOptionAtIndex(0));
		StudioMotionRows = *Rows;
		for (FName Row : *Rows)
		{
			const FString Label = AnimationCatalog->GetCell(TEXT("studio_catalog"), Row, TEXT("name"));
			// Preserve distinct source rows whose translated names collide.
			FString Unique = Label; int32 Suffix = 1;
			while (Used.Contains(Unique)) Unique = FString::Printf(TEXT("%s (%d)"), *Label, ++Suffix);
			Used.Add(Unique);StudioMotionCombo->AddOption(Unique);
		}
	}
	StudioMotionCombo->SetSelectedIndex(0);
	bSuppressClipCombo = false;
}

void UOKCharacterController::OnStudioMotionSelected(FString SelectedItem, ESelectInfo::Type SelectionType)
{
	if (SelectionType != ESelectInfo::Direct) NoteAction(TEXT("motion"), SelectedItem);
	if (bSuppressClipCombo || !AnimationCatalog || !PreviewActor || !PreviewActor->Session.IsOpen()) return;
	const int32 Index = StudioMotionCombo->FindOptionIndex(SelectedItem) - 1;
	if (!StudioMotionRows.IsValidIndex(Index)) return;
	if(!bAnimationPrepared){BeginAnimationPreparation(2,SelectedItem,SelectionType);return;}
    ApplyStudioMotion(StudioMotionRows[Index],SelectedItem);
}
void UOKCharacterController::ApplyStudioMotion(FName Row,const FString& SelectedItem)
{
    OnStopPair();
	const FString Source = AnimationCatalog->StudioSource(Row);
	FString Key, Error;
	if (!AnimationCatalog->ResolveStudioAnimation(Row, PreparedAnimationNames, Key, Error)
		|| !PreviewActor->SetStudioAnimation(AnimationCatalog,Row,Error))
	{
		if (InspectorText) InspectorText->SetText(FText::FromString(OKReaderT(TEXT("reader.anim.studio_load_failed")) + Error));
		ShowAnimationStatus(OKReaderT(TEXT("reader.anim.studio_load_failed"))+Error,true);
		return;
	}
	SelectedGameClip = Key; SelectedGameSource = Source; SelectedGameSceneMode = 4;
	SelectedStudioRow=Row;SavedStudioOptions=FVector::ZeroVector;
	// SetStudioAnimation already sets native scene=4 and publishes frame zero.
	bSuppressClipCombo = true;
	GameSceneCombo->SetSelectedIndex(4);
	const FString Label = GameSourceLabel(Source);
	if (GameSourceCombo->FindOptionIndex(Label) < 0) GameSourceCombo->AddOption(Label);
	GameSourceCombo->SetSelectedOption(Label);
    // Both the global menu and category menu select the same persistent row.
    // Never replace the unified list with clips from the last selected file.
    GameClipCombo->SetSelectedOption(AnimationOptionForSelection());
	bSuppressClipCombo = false;
	RefreshGameAnimationParameters();
	ShowAnimationStatus(OKReaderT(TEXT("reader.anim.playing_studio"))+SelectedItem);
}

void UOKCharacterController::OnPoseTpose()
{
	OnStopPair();
	SelectedStudioRow=NAME_None;
	SelectedGameClip.Empty();
	if (GameClipCombo) { bSuppressClipCombo = true; GameClipCombo->SetSelectedIndex(0); bSuppressClipCombo = false; }
	if (PreviewActor)
	{
		PreviewActor->SetPoseMode(0);
		RefreshGameAnimationParameters();
	}
}

void UOKCharacterController::OnPoseWalk()
{
	OnStopPair();
	SelectedStudioRow=NAME_None;
	SelectedGameClip.Empty();
	if (GameClipCombo) { bSuppressClipCombo = true; GameClipCombo->SetSelectedIndex(0); bSuppressClipCombo = false; }
	if (PreviewActor)
	{
		PreviewActor->SetPoseMode(1);
		RefreshGameAnimationParameters();
		if (PreviewActor->PoseMode == 2)
		{
			SelectedGameClip = TEXT("states:studio/anime/00.unity3d|walk_run / Base Layer.f_aruki_00_00_01");
		}
	}
}

void UOKCharacterController::OnShapeChanged(bool bBody, int32 Index, float Value)
{
	// Interaction owns immutable body/face parameters. Block callbacks too,
	// including stale editor input queued during the scene transition.
	if(InteractionWidget||InteractionScene||bEnterInteractionAfterLoad)return;
	// A slider being SET from code (SyncShapeSliders) is not the user moving it: without this, selecting a card
	// reshaped the character that was still loaded (OKTRACE, 2026-11-23). The bone, physics and pregnancy rows have
	// always checked this flag; the shape rows did not.
	if(bSyncingBoneControls)return;
	ApplyShapeValue(bBody,Index,Value);
}

float UOKCharacterController::ShapeDefault(bool bBody,int32 Index) const
{
	float Default;
	if(ReaderScreen&&ReaderScreen->TryMakerShapeDefault(bBody,Index,Default))return Default;
	return OKShapeDefaults::Value(Selected.Sex,bBody,Index);
}

void UOKCharacterController::ResetShape(bool bBody, int32 Index)
{
	if (InteractionWidget || InteractionScene || bEnterInteractionAfterLoad || Index < 0 || Index >= (bBody ? 44 : 52)) return;
	OnShapeChanged(bBody, Index, ShapeDefault(bBody,Index));
	SyncShapeSliders();
}

void UOKCharacterController::OnResetAllShapes()
{
	if (InteractionWidget || InteractionScene || bEnterInteractionAfterLoad) return;
	TSharedPtr<FJsonObject> Mods;
 if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(EditorModsJson()),Mods)){
  TArray<TSharedPtr<FJsonValue>> Bones;
  const TArray<TSharedPtr<FJsonValue>>* Existing=nullptr;
  if(Mods->TryGetArrayField(TEXT("abm"),Existing))for(const auto& Item:*Existing){
   auto Bone=Item->AsObject();if(!Bone.IsValid())continue;
   if(Bone->GetIntegerField(TEXT("location"))>=10){Bones.Add(Item);continue;}
   // Reset only body/head modifiers; accessory editors keep their own data.
  }
  Mods->SetArrayField(TEXT("abm"),Bones);auto Preg=MakeShared<FJsonObject>();Preg->SetBoolField(TEXT("GameplayEnabled"),true);Mods->SetObjectField(TEXT("pregnancy"),Preg);CommitEditorMods(Mods);
 }
 // Batch updates so the preview rebuilds once with both complete arrays.
	Selected.Body.BustSoftness=.5f;Selected.Body.BustWeight=.5f;
 Selected.Body.ShapeValueBody.SetNum(44);
	Selected.Face.ShapeValueFace.SetNum(52);
	for (int32 Index = 0; Index < 44; ++Index)
		Selected.Body.ShapeValueBody[Index] = ShapeDefault(true,Index);
	for (int32 Index = 0; Index < 52; ++Index)
		Selected.Face.ShapeValueFace[Index] = ShapeDefault(false,Index);
	SyncShapeSliders();
	if (PreviewActor && bModelLayout)
		PreviewActor->MarkShapeDirty(Selected.Face.ShapeValueFace, Selected.Body.ShapeValueBody);
}

void UOKCharacterController::OnInteractionBellyChanged(float Value)
{
	if(!InteractionWidget||!InteractionScene||!IsValid(PreviewActor)||!FMath::IsFinite(Value))return;
	ApplyShapeValue(true,21,FMath::Clamp(Value,-1.f,2.f));
}

void UOKCharacterController::ApplyShapeValue(bool bBody, int32 Index, float Value)
{
	if(Index<0||!FMath::IsFinite(Value))return;
	if (bBody)
	{
		if (!Selected.Body.ShapeValueBody.IsValidIndex(Index))
		{
			const int32 OldCount = Selected.Body.ShapeValueBody.Num();
			Selected.Body.ShapeValueBody.SetNum(Index + 1);
			for (int32 I = OldCount; I <= Index; ++I) Selected.Body.ShapeValueBody[I] = 0.5f;
		}
		Selected.Body.ShapeValueBody[Index] = Value;
	}
	else
	{
		if (!Selected.Face.ShapeValueFace.IsValidIndex(Index))
		{
			const int32 OldCount = Selected.Face.ShapeValueFace.Num();
			Selected.Face.ShapeValueFace.SetNum(Index + 1);
			for (int32 I = OldCount; I <= Index; ++I) Selected.Face.ShapeValueFace[I] = 0.5f;
		}
		Selected.Face.ShapeValueFace[Index] = Value;
	}
	if (CharacterStyle != 0.f || CharacterFaceStyle != 0.f) ApplyCharacterStyle();
	else if (PreviewActor && bModelLayout)
	{
		PreviewActor->MarkShapeDirty(Selected.Face.ShapeValueFace, Selected.Body.ShapeValueBody);
	}
}

static UOKCharacterController* FindGallery()
{
	for (TObjectIterator<UOKCharacterController> It; It; ++It)
	{
		if (IsValid(*It) && It->GetWorld())
		{
			return *It;
		}
	}
	return nullptr;
}

static void ShotGallery(const TCHAR* Name)
{
	const FString Path = FPaths::ProjectSavedDir() / TEXT("Screenshots") / Name;
	FScreenshotRequest::RequestScreenshot(Path, false, false);
	UE_LOG(LogTemp, Display, TEXT("ok.VerifyGallery shot %s"), Name);
}

static void VerifyGalleryNow()
{
	UWorld* World = nullptr;
	if (GEngine)
	{
		for (const FWorldContext& Ctx : GEngine->GetWorldContexts())
		{
			if (Ctx.World() && (Ctx.WorldType == EWorldType::Game || Ctx.WorldType == EWorldType::PIE))
			{
				World = Ctx.World();
				break;
			}
		}
	}
	if (!World)
	{
		UE_LOG(LogTemp, Error, TEXT("ok.VerifyGallery: no world"));
		return;
	}
	TSharedRef<int32> Step = MakeShared<int32>(0);
	TSharedRef<int32> Waits = MakeShared<int32>(0);
	FTimerHandle Handle;
	World->GetTimerManager().SetTimer(Handle, FTimerDelegate::CreateLambda([World, Step, Waits]()
	{
		UOKCharacterController* Gallery = FindGallery();
		AKKPreviewActor* Actor = Gallery ? Gallery->PreviewActor : nullptr;
		if (!Gallery || !Actor || Actor->SkelFollowers.Num() == 0)
		{
			*Waits += 1;
			if (*Waits > 90)
			{
				UE_LOG(LogTemp, Error, TEXT("ok.VerifyGallery: gallery never loaded"));
				FPlatformMisc::RequestExit(false);
			}
			return;
		}
		UPoseableMeshComponent* Comp = Actor->SkelFollowers[0];
		const int32 StepNow = *Step;
		*Step += 1;
		if (StepNow == 0)
		{
			UE_LOG(LogTemp, Display, TEXT("ok.VerifyGallery sliders=%d followers=%d"),
				Gallery->ShapeSliders.Num(), Actor->SkelFollowers.Num());
			Gallery->OnShapeChanged(true, 0, 1.f);
			Actor->ApplyPoseFrame(0.f);
			const FVector Hip = Comp->GetBoneLocation(TEXT("cf_j_hips"), EBoneSpaces::ComponentSpace);
			UE_LOG(LogTemp, Display, TEXT("ok.VerifyGallery height hipZ=%.3f"), Hip.Z);
			ShotGallery(TEXT("gallery_tall.png"));
		}
		else if (StepNow == 1)
		{
			Gallery->OnPoseWalk();
			Actor->AnimPhase = 0.25f;
			Actor->ApplyPoseFrame(0.f);
			const FVector HandL = Comp->GetBoneLocation(TEXT("cf_j_hand_L"), EBoneSpaces::ComponentSpace);
			const FVector HandR = Comp->GetBoneLocation(TEXT("cf_j_hand_R"), EBoneSpaces::ComponentSpace);
			UE_LOG(LogTemp, Display, TEXT("ok.VerifyGallery walk len=%.3f pose=%d L=%s R=%s"),
				Actor->WalkSeq ? Actor->WalkSeq->GetPlayLength() : -1.f,
				Actor->PoseMode,
				*HandL.ToString(),
				*HandR.ToString());
			if (Actor->StudioCam)
			{
				const FVector Look = Actor->GetActorLocation() + FVector(0.f, 0.f, 90.f);
				const FVector Cam = Look + FVector(420.f, 280.f, 40.f);
				Actor->StudioCam->SetActorLocationAndRotation(Cam, (Look - Cam).Rotation());
			}
			ShotGallery(TEXT("gallery_walk.png"));
		}
		else if (StepNow == 2)
		{
			Gallery->OnPoseTpose();
			Actor->ApplyPoseFrame(0.f);
			UE_LOG(LogTemp, Display, TEXT("ok.VerifyGallery tpose pose=%d"), Actor->PoseMode);
			ShotGallery(TEXT("gallery_tpose.png"));
		}
		else
		{
			FPlatformMisc::RequestExit(false);
		}
	}), 1.0f, true);
}

static FAutoConsoleCommand VerifyGalleryCmd(
	TEXT("ok.VerifyGallery"),
	TEXT("Load the gallery card, move the height slider, play the Unreal walk, return to Ｔ字站姿"),
	FConsoleCommandDelegate::CreateStatic(&VerifyGalleryNow));

static TArray<FTransform> SnapshotGalleryAnimator(AKKPreviewActor* Actor)
{
    TArray<FTransform> Pose;
    if(Actor && !Actor->SkelFollowers.IsEmpty() && Actor->SkelFollowers[0]) {
        UPoseableMeshComponent* Comp=Actor->SkelFollowers[0];
        for(int32 Bone=0;Bone<Comp->GetNumBones();++Bone) Pose.Add(Comp->GetBoneTransform(Bone));
    }
    return Pose;
}

static int32 ChangedGalleryAnimatorBones(AKKPreviewActor* Actor,const TArray<FTransform>& Before)
{
    const TArray<FTransform> After=SnapshotGalleryAnimator(Actor);
    if(Before.IsEmpty() || Before.Num()!=After.Num()) return 0;
    int32 Changed=0;
    for(int32 Bone=0;Bone<Before.Num();++Bone) Changed+=!Before[Bone].Equals(After[Bone],1.e-5);
    return Changed;
}

// Exercise the actual Gallery combo events, pause/replay buttons and pair UI.
static void VerifyHPlaybackNow(){
    UWorld* World=nullptr;if(GEngine)for(const FWorldContext& C:GEngine->GetWorldContexts())if(C.World()&&(C.WorldType==EWorldType::Game||C.WorldType==EWorldType::PIE)){World=C.World();break;}
    if(!World){UE_LOG(LogTemp,Error,TEXT("ok.VerifyHPlayback no world"));FPlatformMisc::RequestExitWithStatus(false,1);return;}
    struct FCheck{int32 Step=0,Waits=0;uint64 LastFrame=MAX_uint64;float Held=0;TArray<FTransform> Before,PartnerBefore;};auto Check=MakeShared<FCheck>();
    FTimerHandle Timer;World->GetTimerManager().SetTimer(Timer,FTimerDelegate::CreateLambda([World,Check](){
        UOKCharacterController* G=FindGallery();AKKPreviewActor* A=G?G->PreviewActor.Get():nullptr;
        auto Fail=[](const TCHAR* Why){UE_LOG(LogTemp,Error,TEXT("ok.VerifyHPlayback FAIL %s"),Why);FPlatformMisc::RequestExitWithStatus(false,1);};
        if(!A||!A->Session.IsOpen()||A->SkelFollowers.IsEmpty()){if(++Check->Waits>480)Fail(TEXT("Gallery load timeout"));return;}
        auto SelectSource=[&](const TCHAR* File){FString Source=FString::Printf(TEXT("states:h/anim/%s/%s.unity3d"),G->Selected.Sex==0?TEXT("male"):TEXT("female"),File);FString Label=GameSourceLabel(Source);if(G->GameSourceCombo->FindOptionIndex(Label)<0)return false;G->GameSourceCombo->SetSelectedOption(Label);for(int32 I=1;I<G->GameClipCombo->GetOptionCount();++I){const FString Clip=G->GameClipCombo->GetOptionAtIndex(I);if(Clip.EndsWith(TEXT(" / Base Layer.L_SLoop1"))){G->GameClipCombo->SetSelectedIndex(I);return A->PoseMode==2;}}return false;};
        if(Check->LastFrame==GFrameCounter)return;Check->LastFrame=GFrameCounter;
        const int32 Step=Check->Step++;
        if(Step==0){
            int32 RoleSources=0;for(int32 I=0;I<G->GameSourceCombo->GetOptionCount();++I){const FString Source=GameSourceKey(G->GameSourceCombo->GetOptionAtIndex(I));if(!GameSourceMatchesSex(Source,G->Selected.Sex)){Fail(TEXT("opposite role leaked into combo"));return;}if(Source.Contains(G->Selected.Sex==0?TEXT("h/anim/male/"):TEXT("h/anim/female/")))++RoleSources;}
            if(RoleSources<(G->Selected.Sex==0?8:16)||!SelectSource(TEXT("01_01_00"))){Fail(TEXT("automatic role source/selection"));return;}Check->Before=SnapshotGalleryAnimator(A);UE_LOG(LogTemp,Display,TEXT("ok.VerifyHPlayback role=%d auto_sources=%d selected=%s"),G->Selected.Sex,RoleSources,*G->SelectedGameClip);
        }else if(Step==1){if(A->AnimPhase<=0||ChangedGalleryAnimatorBones(A,Check->Before)==0){Fail(TEXT("single role did not advance"));return;}G->OnPausePlayback();Check->Held=A->AnimPhase;Check->Before=SnapshotGalleryAnimator(A);
        }else if(Step==2){if(A->IsActorTickEnabled()||A->AnimPhase!=Check->Held||ChangedGalleryAnimatorBones(A,Check->Before)!=0){Fail(TEXT("single pause drift"));return;}G->OnReplayPlayback();if(A->AnimPhase!=0||!A->IsActorTickEnabled()){Fail(TEXT("single replay clock"));return;}
        }else if(Step==3){if(!SelectSource(TEXT("02_01_00"))){Fail(TEXT("source switch failed"));return;}Check->Before=SnapshotGalleryAnimator(A);
        }else if(Step==4){if(A->AnimPhase<=0||ChangedGalleryAnimatorBones(A,Check->Before)==0){Fail(TEXT("switched source did not advance"));return;}const FString Partner=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_PAIR_CARD"));if(Partner.IsEmpty()){Fail(TEXT("missing pair test card"));return;}auto SameCard=[](const FString& A,const FString& B){auto Norm=[](FString P){return FPaths::ConvertRelativePathToFull(P).Replace(TEXT("\\"),TEXT("/"));};return Norm(A).Equals(Norm(B),ESearchCase::IgnoreCase);};int32 MaleIndex=INDEX_NONE;for(int32 I=0;I<G->PartnerMalePaths.Num();++I)if(SameCard(G->PartnerMalePaths[I],Partner)){MaleIndex=I;break;}const bool bMaleFile=Partner.Replace(TEXT("\\"),TEXT("/")).Contains(TEXT("/chara/male/"));if(bMaleFile&&MaleIndex==INDEX_NONE){Fail(TEXT("male partner missing from dropdown"));return;}if(MaleIndex!=INDEX_NONE){G->PartnerMaleCombo->SetSelectedIndex(MaleIndex+1);G->OnLoadPartner();}else G->LoadPartnerFromPath(Partner);if(!G->PartnerActor||G->PairCombo->GetOptionCount()<2){Fail(TEXT("native pair catalog/partner"));return;}G->PairCombo->SetSelectedIndex(1);const FString State=G->PairStateCombo->FindOptionIndex(TEXT("Idle"))>0?TEXT("Idle"):G->PairStateCombo->GetOptionAtIndex(1);G->PairStateCombo->SetSelectedOption(State);if(!G->PairedPlayback){Fail(TEXT("native pair start"));return;}Check->Before=SnapshotGalleryAnimator(A);Check->PartnerBefore=SnapshotGalleryAnimator(G->PartnerActor);
        }else if(Step==5){if(!G->PairedPlayback||G->PairedPlayback->GetElapsed()<=0||A->AnimPhase!=G->PartnerActor->AnimPhase||A->IsActorTickEnabled()||G->PartnerActor->IsActorTickEnabled()){Fail(TEXT("shared clock ownership"));return;}G->OnPausePlayback();Check->Held=G->PairedPlayback->GetElapsed();Check->Before=SnapshotGalleryAnimator(A);Check->PartnerBefore=SnapshotGalleryAnimator(G->PartnerActor);
        }else if(Step==6){if(G->PairedPlayback->GetElapsed()!=Check->Held||ChangedGalleryAnimatorBones(A,Check->Before)||ChangedGalleryAnimatorBones(G->PartnerActor,Check->PartnerBefore)){Fail(TEXT("paired pause drift"));return;}G->OnReplayPlayback();if(G->PairedPlayback->GetElapsed()!=0||A->AnimPhase!=0||G->PartnerActor->AnimPhase!=0){Fail(TEXT("paired replay clock"));return;}
        }else if(Step==7){auto P=G->PairedPlayback;P->SetActorTickEnabled(false);FString Error;if(!P->Restart(Error)){Fail(*Error);return;}P->SetActorTickEnabled(false);if(!P->Advance(.61f,Error)||!P->SetSpeed(2.f)||!P->Advance(.1f,Error)||!FMath::IsNearlyEqual(P->GetElapsed(),.81f)){Fail(TEXT("paired deterministic speed"));return;}const float Held=P->GetElapsed();if(P->Advance(-1.f,Error)||P->GetElapsed()!=Held||P->SetSpeed(-1.f)){Fail(TEXT("invalid input changed pair clock"));return;}UE_LOG(LogTemp,Display,TEXT("ok.VerifyHPlayback pair shared=%.6f female=%.6f male=%.6f pause/replay/speed/invalid PASS"),P->GetElapsed(),P->FemaleActor->AnimPhase,P->MaleActor->AnimPhase);A->StudioCam->SetActorRotation(FRotator(0,0,0));A->FramePairedPose(G->PartnerActor);
        }else if(Step==8){FString ShotDir=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_H_VERIFY_SHOT_DIR"));if(ShotDir.IsEmpty())ShotDir=FPaths::ProjectSavedDir()/TEXT("Tests/HPlaybackGallery")/FGuid::NewGuid().ToString(EGuidFormats::Digits);IFileManager::Get().MakeDirectory(*ShotDir,true);const FString Path=ShotDir/(FPaths::GetBaseFilename(G->Entries[G->SelectedIndex].Path)+TEXT("_pair.png"));FScreenshotRequest::RequestScreenshot(Path,false,false);
        }else if(Step==9){G->PairCombo->SetSelectedIndex(2);if(G->PairStateCombo->GetOptionCount()<2){Fail(TEXT("pair switch common states"));return;}G->PairStateCombo->SetSelectedIndex(1);if(!G->PairedPlayback){Fail(TEXT("pair switch failed"));return;}
        }else if(Step==10){if(A->AnimPhase!=G->PartnerActor->AnimPhase){Fail(TEXT("switched pair clock drift"));return;}G->OnStopPair();if(G->PartnerActor||G->PairedPlayback||A->PoseMode!=0||!G->SelectedGameClip.IsEmpty()){Fail(TEXT("pair teardown"));return;}UE_LOG(LogTemp,Display,TEXT("ok.VerifyHPlayback PASS role=%d single/pair selection tick pause replay source-switch speed teardown"),G->Selected.Sex);FPlatformMisc::RequestExitWithStatus(false,0);}
    }),.3f,true);
}
static FAutoConsoleCommand VerifyHPlaybackCmd(TEXT("ok.VerifyHPlayback"),TEXT("Verify role sources and native paired Gallery playback"),FConsoleCommandDelegate::CreateStatic(&VerifyHPlaybackNow));

static void VerifyAnimationCatalogNow()
{
	UWorld* World = nullptr;
	if (GEngine)
	{
		for (const FWorldContext& Context : GEngine->GetWorldContexts())
		{
			if (Context.World() && (Context.WorldType == EWorldType::Game || Context.WorldType == EWorldType::PIE))
			{ World = Context.World(); break; }
		}
	}
	if (!World) { UE_LOG(LogTemp, Error, TEXT("ok.VerifyAnimationCatalog: no world")); return; }
	TSharedRef<int32> Waits = MakeShared<int32>(0);
	TSharedRef<int32> Step = MakeShared<int32>(0);
	FTimerHandle Handle;
	World->GetTimerManager().SetTimer(Handle, FTimerDelegate::CreateLambda([World, Waits, Step]()
	{
		UOKCharacterController* Gallery = FindGallery();
		AKKPreviewActor* Actor = Gallery ? Gallery->PreviewActor : nullptr;
		if (!Gallery || !Actor || Gallery->bLoadInFlight || !Gallery->AnimationCatalog)
		{
			if (++*Waits > 120) { UE_LOG(LogTemp, Error, TEXT("ok.VerifyAnimationCatalog: load timeout")); FPlatformMisc::RequestExitWithStatus(false, 1); }
			return;
		}
		if (*Step == 0)
		{
			const TArray<FName> Rows = Gallery->AnimationCatalog->FindRows(TEXT("studio_catalog"), TEXT("clip"), TEXT("f_aruki_00_00_01"));
			if (Rows.IsEmpty()) { UE_LOG(LogTemp, Error, TEXT("catalog walk row missing")); FPlatformMisc::RequestExitWithStatus(false, 1); return; }
			FString Category;
			for (const auto& Pair : Gallery->StudioCategoryRows) if (Pair.Value.Contains(Rows[0])) { Category = Pair.Key; break; }
			Gallery->StudioCategoryCombo->SetSelectedOption(Category);
			const int32 Motion = Gallery->StudioMotionRows.Find(Rows[0]);
			Gallery->StudioMotionCombo->SetSelectedIndex(Motion + 1);
			if (Motion < 0 || Actor->PoseMode != 2 || !Gallery->SelectedGameClip.Contains(TEXT("walk_run /")))
			{ UE_LOG(LogTemp, Error, TEXT("catalog gallery selection did not play")); FPlatformMisc::RequestExitWithStatus(false, 1); return; }
			Gallery->MouthPatternCombo->SetSelectedIndex(8);
			Gallery->OnMouthChanged(0.8f);
			if (!Gallery->MouthOpenSlider || !FMath::IsNearlyEqual(Gallery->MouthOpenSlider->GetValue(), 0.8f))
			{ UE_LOG(LogTemp, Error, TEXT("catalog mouth slider did not synchronize")); FPlatformMisc::RequestExitWithStatus(false, 1); return; }
			Actor->SetActorTickEnabled(false);
			Actor->AnimPhase = 0.4f;
			Actor->ApplyPoseFrame(1.f / 60.f);
			Actor->AdvanceFaceAnimation(.15f);
            if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_ANIM_BLEND"))==TEXT("1")) {
                Gallery->GameSourceCombo->SetSelectedOption(GameSourceLabel(TEXT("states:action/animator/00.unity3d")));
                Gallery->OnLoadGameSource();
                Gallery->GameClipCombo->SetSelectedOption(TEXT("base / Base Layer.Main.Locomotion_Anger"));
                if(Actor->PoseMode!=2||!Gallery->GameAnimationParameters||Gallery->GameAnimationParameters->GetChildrenCount()!=2) {
                    UE_LOG(LogTemp,Error,TEXT("KK animator gallery parameter row missing"));FPlatformMisc::RequestExitWithStatus(false,1);return;
                }
                Actor->SetActorTickEnabled(false);Actor->AnimPhase=.4f;Actor->ApplyPoseFrame(0.f);
                const float Phase=Actor->AnimPhase/Actor->AnimDuration,FaceTime=Actor->FaceClock;
                UOKShapeSlider* Slider=nullptr;
                UOKShapeSlider* ClockSlider=nullptr;
                for(UWidget* Child:Gallery->GameAnimationParameters->GetAllChildren()) {
                    UHorizontalBox* Row=Cast<UHorizontalBox>(Child);
                    UOKShapeSlider* Candidate=Row?Cast<UOKShapeSlider>(Row->GetChildAt(1)):nullptr;
                    if(Candidate&&Candidate->AnimationParameter==TEXT("Speed")) Slider=Candidate;
                    if(Candidate&&Candidate->AnimationParameter==TEXT("MotionSpeed")) ClockSlider=Candidate;
                }
                if(!Slider||Slider->AnimationParameter!=TEXT("Speed")) {
                    UE_LOG(LogTemp,Error,TEXT("KK animator gallery actual slider missing"));FPlatformMisc::RequestExitWithStatus(false,1);return;
                }
                const TArray<FTransform> Before=SnapshotGalleryAnimator(Actor);
                Slider->SetValue(.37f);Slider->OnValueChanged.Broadcast(.37f);
                const int32 DisplayChanged=ChangedGalleryAnimatorBones(Actor,Before);
                FString Name;float Value,Min,Max;
                bool ValueFound=false;
                for(int32 Index=0;Index<Actor->Session.AnimationFloatCount();++Index)
                    if(Actor->Session.AnimationFloatAt(Index,Name,Value,Min,Max)&&Name==TEXT("Speed")) {ValueFound=true;break;}
                if(!ValueFound||!FMath::IsNearlyEqual(Value,.37f)||
                    !FMath::IsNearlyEqual(Actor->AnimPhase/Actor->AnimDuration,Phase,1.e-6f)||Actor->FaceClock!=FaceTime||DisplayChanged==0) {
                    UE_LOG(LogTemp,Error,TEXT("KK animator gallery callback/phase/face clock failed"));FPlatformMisc::RequestExitWithStatus(false,1);return;
                }
                UE_LOG(LogTemp,Display,TEXT("KK animator gallery verified source_callback=1 state_callback=1 slider_callback=1 value=0.37 phase_preserved=1 face_clock_unchanged=1 display_changed_bones=%d"),DisplayChanged);
                const float ClockPhase=Actor->AnimPhase/Actor->AnimDuration,ClockDuration=Actor->AnimDuration;
                const TArray<FTransform> ClockBefore=SnapshotGalleryAnimator(Actor);
                if(!ClockSlider) {UE_LOG(LogTemp,Error,TEXT("KK animator clock slider missing"));FPlatformMisc::RequestExitWithStatus(false,1);return;}
                ClockSlider->SetValue(1.6f);ClockSlider->OnValueChanged.Broadcast(1.6f);
                if(!FMath::IsNearlyEqual(Actor->AnimDuration,ClockDuration/1.6f,1.e-5f)||
                    !FMath::IsNearlyEqual(Actor->AnimPhase/Actor->AnimDuration,ClockPhase,1.e-6f)||Actor->FaceClock!=FaceTime||
                    ChangedGalleryAnimatorBones(Actor,ClockBefore)!=0) {
                    UE_LOG(LogTemp,Error,TEXT("KK animator clock callback/duration/phase failed"));FPlatformMisc::RequestExitWithStatus(false,1);return;
                }
                Actor->AnimPhase+=.23f;Actor->ApplyPoseFrame(0.f);
                const int32 ClockChanged=ChangedGalleryAnimatorBones(Actor,ClockBefore);
                if(ClockChanged==0) {UE_LOG(LogTemp,Error,TEXT("KK animator clock did not advance displayed bones"));FPlatformMisc::RequestExitWithStatus(false,1);return;}
                UE_LOG(LogTemp,Display,TEXT("KK animator clock gallery verified multiplier=1.6 phase_preserved=1 face_clock_unchanged=1 immediate_pose_unchanged=1 duration_ratio=0.625 advanced_display_bones=%d"),ClockChanged);
            }
            if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_ANIM_CARTESIAN"))==TEXT("1")) {
                Gallery->GameSourceCombo->SetSelectedOption(GameSourceLabel(TEXT("states:studio/anime/00.unity3d")));
                Gallery->OnLoadGameSource();
                Gallery->GameClipCombo->SetSelectedOption(TEXT("khs3_f_base3 / 17:Te_siri_D_momu_L.Te_siri_D_momu_L"));
                if(Actor->PoseMode!=2||!Gallery->GameAnimationParameters||Gallery->GameAnimationParameters->GetChildrenCount()!=3) {
                    UE_LOG(LogTemp,Error,TEXT("KK Cartesian gallery parameter rows missing"));FPlatformMisc::RequestExitWithStatus(false,1);return;
                }
                Actor->SetActorTickEnabled(false);Actor->AnimPhase=.4f;Actor->ApplyPoseFrame(0.f);
                const float Phase=Actor->AnimPhase/Actor->AnimDuration,FaceTime=Actor->FaceClock;
                // Ver02 writes cf_j_siri_L after Animator from its reference
                // chain. Isolate this physics-owned channel while verifying
                // the UI -> evaluated pose -> displayed palette connection.
                // Restore the real physics pose before capturing the Gallery.
                const FString OldPhysics=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_NODB"));
                struct FRestorePhysics {FString Value;~FRestorePhysics(){FPlatformMisc::SetEnvironmentVar(TEXT("OK_NODB"),Value.IsEmpty()?nullptr:*Value);}} RestorePhysics{OldPhysics};
                FPlatformMisc::SetEnvironmentVar(TEXT("OK_NODB"),TEXT("1"));
                Actor->ApplyPoseFrame(0.f);
                int32 Changed=0,DisplayChanges=0;
                for(int32 Index=0;Index<Gallery->GameAnimationParameters->GetChildrenCount();++Index) {
                    UHorizontalBox* Row=Cast<UHorizontalBox>(Gallery->GameAnimationParameters->GetChildAt(Index));
                    UOKShapeSlider* Slider=Row?Cast<UOKShapeSlider>(Row->GetChildAt(1)):nullptr;
                    if(!Slider) {UE_LOG(LogTemp,Error,TEXT("KK Cartesian actual slider missing"));FPlatformMisc::RequestExitWithStatus(false,1);return;}
                    if(Slider->AnimationParameter==TEXT("siriL_X")||Slider->AnimationParameter==TEXT("siriL_Y")) {
                        const float Value=Slider->AnimationParameter==TEXT("siriL_X")?.31f:.79f;
                        const TArray<FTransform> Before=SnapshotGalleryAnimator(Actor);
                        const TArray<FTransform> BeforeLocal=Actor->SkelFollowers.IsEmpty()?TArray<FTransform>():Actor->SkelFollowers[0]->BoneSpaceTransforms;
                        Slider->SetValue(Value);Slider->OnValueChanged.Broadcast(Value);++Changed;
                        const int32 DisplayChanged=ChangedGalleryAnimatorBones(Actor,Before);
                        int32 LocalChanged=0;
                        if(!Actor->SkelFollowers.IsEmpty()) {
                            const auto& Locals=Actor->SkelFollowers[0]->BoneSpaceTransforms;
                            for(int32 Bone=0;Bone<FMath::Min(BeforeLocal.Num(),Locals.Num());++Bone) LocalChanged+=!BeforeLocal[Bone].Equals(Locals[Bone],1.e-5);
                        }
                        UE_LOG(LogTemp,Display,TEXT("KK Cartesian slider response parameter=%s world_changed=%d local_changed=%d external_flag=%s"),*Slider->AnimationParameter,DisplayChanged,LocalChanged,*FPlatformMisc::GetEnvironmentVariable(TEXT("OK_UE_ANIM")));
                        if(DisplayChanged==0) {UE_LOG(LogTemp,Error,TEXT("KK Cartesian slider did not change displayed skeleton: %s"),*Slider->AnimationParameter);FPlatformMisc::RequestExitWithStatus(false,1);return;}
                        DisplayChanges+=DisplayChanged;
                    }
                }
                int32 Verified=0;
                for(int32 Index=0;Index<Actor->Session.AnimationFloatCount();++Index) {
                    FString Name;float Value,Min,Max;
                    if(!Actor->Session.AnimationFloatAt(Index,Name,Value,Min,Max)) continue;
                    if((Name==TEXT("siriL_X")&&FMath::IsNearlyEqual(Value,.31f))||(Name==TEXT("siriL_Y")&&FMath::IsNearlyEqual(Value,.79f))) ++Verified;
                }
                if(Changed!=2||Verified!=2||!FMath::IsNearlyEqual(Actor->AnimPhase/Actor->AnimDuration,Phase,1.e-6f)||Actor->FaceClock!=FaceTime) {
                    UE_LOG(LogTemp,Error,TEXT("KK Cartesian callbacks/phase/clock failed"));FPlatformMisc::RequestExitWithStatus(false,1);return;
                }
                FPlatformMisc::SetEnvironmentVar(TEXT("OK_NODB"),OldPhysics.IsEmpty()?nullptr:*OldPhysics);
                Actor->ApplyPoseFrame(0.f);
                UE_LOG(LogTemp,Display,TEXT("KK Cartesian gallery verified source_callback=1 state_callback=1 slider_callbacks=2 rows=3 phase_preserved=1 face_clock_unchanged=1 display_changed_bones=%d physics_isolated=1 physics_restored=1"),DisplayChanges);
            }
			if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_HAND_SHAPES")) == TEXT("1"))
			{
				const float Time = Actor->AnimPhase;
				if (Gallery->HandCombos.Num() != 4 || Gallery->HandBlendSliders.Num() != 2
					|| Actor->GetHandShapeCount() != 24 || Gallery->HandCombos[0]->GetOptionCount() != 25)
				{ UE_LOG(LogTemp, Error, TEXT("hand gallery controls/count missing")); FPlatformMisc::RequestExitWithStatus(false, 1); return; }
				Gallery->HandCombos[0]->SetSelectedIndex(2); // authored key 1
				Gallery->HandCombos[1]->SetSelectedIndex(23);
				Gallery->OnLeftHandBlend(0.3f);
				Gallery->HandCombos[2]->SetSelectedIndex(24); // authored key 23
				Gallery->HandCombos[3]->SetSelectedIndex(1);
				Gallery->OnRightHandBlend(0.8f);
				if (Actor->AnimPhase != Time || Gallery->SelectedHandA[0] != 1 || Gallery->SelectedHandA[1] != 23
					|| !FMath::IsNearlyEqual(Gallery->HandBlendSliders[0]->GetValue(), 0.3f)
					|| !FMath::IsNearlyEqual(Gallery->HandBlendSliders[1]->GetValue(), 0.8f))
				{ UE_LOG(LogTemp, Error, TEXT("hand gallery selection/blend/clock gate failed")); FPlatformMisc::RequestExitWithStatus(false, 1); return; }
				UE_LOG(LogTemp, Display, TEXT("KK hand gallery verified count=24 left=1->23 t=0.3 right=23->1 t=0.8 clock=%.6f"), Time);
			}
			if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_FACE_CONTROLS")) == TEXT("1"))
			{
				Gallery->AutomaticBlinkCheck->SetIsChecked(true);
				Gallery->OnAutomaticBlink(true);
				const float Time = Actor->AnimPhase;
				if (Gallery->FaceCombos.Num() != 2 || Gallery->FaceOpenSliders.Num() != 2
					|| Gallery->FaceCombos[0]->GetOptionCount() != Actor->GetFacePatternCount(1)
					|| Gallery->FaceCombos[1]->GetOptionCount() != Actor->GetFacePatternCount(2))
				{ UE_LOG(LogTemp, Error, TEXT("face gallery controls/count missing")); FPlatformMisc::RequestExitWithStatus(false, 1); return; }
				Gallery->FaceCombos[0]->SetSelectedIndex(1); Gallery->OnEyesOpen(.61337f);
				Gallery->FaceCombos[1]->SetSelectedIndex(2); Gallery->OnBrowOpen(.8f);
				if (Actor->bAutomaticBlink || Gallery->AutomaticBlinkCheck->IsChecked()
					|| Actor->AnimPhase != Time || Actor->FacePattern[0] != 1 || Actor->FacePattern[1] != 2
					|| !FMath::IsNearlyEqual(Actor->FaceOpen01[0], .61337f) || !FMath::IsNearlyEqual(Actor->FaceOpen01[1], .8f)
					|| !FMath::IsNearlyEqual(Gallery->FaceOpenSliders[0]->GetValue(), .61337f))
				{ UE_LOG(LogTemp, Error, TEXT("face gallery selection/rate/clock gate failed")); FPlatformMisc::RequestExitWithStatus(false, 1); return; }
				UE_LOG(LogTemp, Display, TEXT("KK face gallery verified eyes=%d brow=%d patterns=(1,2) rates=(0.61337,0.8) clock=%.6f"),
					Actor->GetFacePatternCount(1), Actor->GetFacePatternCount(2), Time);
				Actor->AdvanceFaceAnimation(.15f);
			}
			if (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_FACE_TIME")) == TEXT("1"))
			{
				const float Time=Actor->AnimPhase;
				Gallery->AutomaticBlinkCheck->SetIsChecked(true);
				Gallery->OnAutomaticBlink(true);
				Gallery->FaceCombos[0]->SetSelectedIndex(2);
				Actor->AdvanceFaceAnimation(.05f);
				const float Alpha=Actor->FaceTransitions[1].Alpha();
				Gallery->FaceCombos[0]->SetSelectedIndex(0);
				const int32 Back=Actor->FaceTransitions[1].Back;
				Actor->AdvanceFaceAnimation(.15f);
				Gallery->OnForceBlink();
				Actor->AdvanceFaceAnimation(Actor->FaceBlink.CalcSpeed*.5f);
				if (!Actor->bAutomaticBlink || !Gallery->FaceOpenSliders[0]->GetIsEnabled()
					|| Back!=2 || !FMath::IsNearlyEqual(Alpha,1.f/3.f,1e-6f) || Actor->AnimPhase!=Time
					|| !FMath::IsNearlyEqual(Actor->FaceBlink.OpenRate,.5f,1e-5f))
				{ UE_LOG(LogTemp,Error,TEXT("KK face time gallery failed")); FPlatformMisc::RequestExitWithStatus(false,1); return; }
				UE_LOG(LogTemp,Display,TEXT("KK face time gallery verified alpha=%.6f interrupted_back=%d blink=%.6f eyes=%.6f brow=%.6f clock=%.6f"),
					Alpha,Back,Actor->FaceBlink.OpenRate,Actor->EffectiveFaceRate(1),Actor->EffectiveFaceRate(2),Time);
			}
			Actor->FrameCurrentPose();
			if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_EYE_GAZE"))==TEXT("1"))
			{
				const float Time=Actor->AnimPhase;
				Gallery->AutomaticBlinkCheck->SetIsChecked(true);
				Actor->FaceBlink.FixedFlags=1;Actor->BlinkEyeRate=1.f;Actor->BlinkBrowRate=1.f;
				Gallery->OnGazeLeft(.6f);Gallery->OnGazeRight(-.4f);Gallery->OnGazeVertical(-.4f);
				const float Correct=OKEyeCorrectOpenMax(Actor->Session.FaceDefaultRate(1),.6f,-.4f,Actor->Session.FaceRuntimeSetting(8),Actor->Session.FaceRuntimeSetting(9),Actor->Session.FaceRuntimeSetting(10));
				if(Actor->AnimPhase!=Time || !FMath::IsNearlyEqual(Actor->EffectiveFaceRate(1),Correct,1e-6f)
					|| Actor->EyeGaze[0]!=.6f || Actor->EyeGaze[1]!=-.4f || Actor->EyeGaze[2]!=-.4f)
				{UE_LOG(LogTemp,Error,TEXT("KK gaze gallery callback/rate/clock failed"));FPlatformMisc::RequestExitWithStatus(false,1);return;}
				UE_LOG(LogTemp,Display,TEXT("KK gaze gallery verified rates=(0.6,-0.4,-0.4) eyes=%.6f clock_unchanged=1"),Correct);
			}
			UE_LOG(LogTemp, Display, TEXT("KK catalog gallery sources=%d categories=%d clips=%d selected=%s mouth=%s"),
// source eye look camera UI verification runs without advancing the clip clock.
				Gallery->GameSourceCombo->GetOptionCount(), Gallery->StudioCategoryCombo->GetOptionCount(),
				Gallery->GameClipCombo->GetOptionCount(), *Gallery->SelectedGameClip,
				*Gallery->MouthPatternCombo->GetSelectedOption());
			if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_EYE_LOOK"))==TEXT("1"))
			{
				const float Time=Actor->AnimPhase,Clock=Actor->FaceClock;
				Gallery->OnEyeLookCamera(true);
				bool Good=Actor->bEyeLookFollowCamera && Actor->AdvanceEyeLook(.05f);
				Gallery->OnEyeLookCamera(false);Good&=!Actor->bEyeLookTracking;
				Gallery->OnEyeLookCamera(true);Good&=Actor->bEyeLookFollowCamera;
				Good&=Actor->AnimPhase==Time && Actor->FaceClock==Clock;
				if(!Good) {UE_LOG(LogTemp,Error,TEXT("KK eye look gallery callbacks failed"));FPlatformMisc::RequestExitWithStatus(false,1);return;}
				Gallery->EyeLookCameraCheck->SetIsChecked(true);
				UE_LOG(LogTemp,Display,TEXT("KK eye look gallery verified camera_tracking=1 clock_unchanged=1"));
			}
			++*Step;
		}
		else if (*Step == 1)
		{
#if WITH_EDITOR
			if (GShaderCompilingManager && GShaderCompilingManager->IsCompiling())
			{
				if (++*Waits > 120) { UE_LOG(LogTemp, Error, TEXT("catalog gallery shader timeout")); FPlatformMisc::RequestExitWithStatus(false, 1); }
				return;
			}
#endif
			GAreScreenMessagesEnabled = false;
			const bool HandControl = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_HAND_SHAPES")) == TEXT("1");
			const bool FaceControl = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_FACE_CONTROLS")) == TEXT("1");
			const bool FaceTime = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_FACE_TIME")) == TEXT("1");
			const bool EyeGaze=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_EYE_GAZE"))==TEXT("1");
			const bool EyeLook=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_EYE_LOOK"))==TEXT("1");
			const FString Folder = FPaths::ProjectSavedDir() / (EyeLook ? TEXT("DebugShots/EyeLook285UI") : (EyeGaze ? TEXT("DebugShots/EyeGaze284UI") : (FaceTime ? TEXT("DebugShots/FaceTime283UI") : (FaceControl ? TEXT("DebugShots/FaceControls282UI") : (HandControl ? TEXT("DebugShots/HandShapes275UI") : TEXT("DebugShots/AnimationCatalog274UI"))))));
            const FString CustomCaptureFolder=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_ANIM_OUTPUT_DIR"));
            const FString CaptureFolder=!CustomCaptureFolder.IsEmpty()?CustomCaptureFolder:
                FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_ANIM_CARTESIAN"))==TEXT("1")
                ?FPaths::ProjectSavedDir()/TEXT("DebugShots/Animator290UI"):
                (FPlatformMisc::GetEnvironmentVariable(TEXT("OK_VERIFY_ANIM_BLEND"))==TEXT("1")?FPaths::ProjectSavedDir()/TEXT("DebugShots/Animator289UI"):Folder);
			IFileManager::Get().MakeDirectory(*CaptureFolder, true);
			FScreenshotRequest::RequestScreenshot(CaptureFolder / (FaceControl ? TEXT("gallery_face_controls.png") : (HandControl ? TEXT("gallery_hand_shapes.png") : TEXT("gallery_imported_studio.png"))), true, false);
			UE_LOG(LogTemp, Display, TEXT("KK catalog gallery captured after shader completion"));
			++*Step;
		}
		else FPlatformMisc::RequestExit(false);
	}), 1.f, true);
}

static FAutoConsoleCommand VerifyAnimationCatalogCmd(TEXT("ok.VerifyAnimationCatalog"),
	TEXT("Select an imported Studio row through the gallery and capture actual mouth channel labels"),
	FConsoleCommandDelegate::CreateStatic(&VerifyAnimationCatalogNow));

void UOKCharacterController::RefreshInteractionMotionSources(){
    if(!PreviewActor||!GameSourceCombo)return;
    TGuardValue<bool> Suppress(bSuppressClipCombo,true);GameSourceCombo->ClearOptions();InteractionMotionSources.Reset();
    TArray<FString> Sources=PreviewActor->Session.ClipSources();AnimationCatalog=UKKAnimationCatalog::LoadDefaultCatalog();
    if(AnimationCatalog)for(const auto& Source:AnimationCatalog->GetAnimationSources())Sources.AddUnique(Source);
    for(const auto& Source:Sources)if(GameSourceMatchesSex(Source,Selected.Sex)){
        const FString Label=GameSourceLabel(Source);InteractionMotionSources.Add(Label,Source);GameSourceCombo->AddOption(Label);
    }
    if(!FOkSession::VideoClipNames().IsEmpty()){const FString Video=OKReaderT(TEXT("reader.anim.src_video"));InteractionMotionSources.Add(Video,TEXT("video:"));GameSourceCombo->AddOption(Video);}
    const int32 Existing=GameSourceCombo->FindOptionIndex(GameSourceLabel(SelectedGameSource));
    GameSourceCombo->SetSelectedIndex(Existing>=0?Existing:0);
    if(const auto* Source=InteractionMotionSources.Find(GameSourceCombo->GetSelectedOption()))SelectedGameSource=*Source;
}
