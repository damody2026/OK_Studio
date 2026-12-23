// 原作編輯器那幾頁自己的按鈕與開關，從 OKReaderScreen.cpp 的手寫 BuildCategories 搬出來，兩條建頁的路共用。
//
// 為什麼要搬：讀卡器有兩條建頁的路 —— `Config/ReaderEditor/pages.json`（**預設**）與手寫的
// `BuildCategories`（讀不到檔才用的備援）。2026-11-19 `a1377c52b` 把原作的那幾頁（目／瞳、頭髮四槽＋共通、
// 材質貼圖）與它們的按鈕加在**手寫那一條**，提交訊息自己寫著「整合后手写这段变备援，pages.json 要同样切」，
// 而那一步沒有人做 ⇒ 實際跑的畫面上，左右眼複製、四個髮色開關、五顆髮色按鈕、材質貼圖整頁，**一個都沒有**
// （2026-12-18 查出來）。現在兩條路都呼叫這裡的同一份，就不會再有一條路上有、另一條沒有。
// 守門：`Tools/tests/test_reader_builtin_pages_described.lua`（手寫那條有的頁，兩份頁面檔要描述得出來）。
#include "OKReaderScreen.h"
#include "Core/Components/DreamCanvas.h"
#include "OKReaderText.h"
#include "Dom/JsonObject.h"
#include "OKCharacterController.h"
#include "OKReaderUi.h"
#include "KKPreviewActor.h"
#include "KKPreviewActor.h"
#include "Core/Components/DreamWidget.h"
#include "Core/Components/DreamPanelSlot.h"
#include "Core/Components/DreamRectBlock.h"
#include "Core/Components/DreamText.h"
#include "Core/Text/DreamTextPaint.h"
#include "Event/DreamEventSystem.h"
#include "Event/DreamPointerEventData.h"
#include "Event/DreamUIInputTypes.h"
#include "Controls/DreamTextInput.h"
#include "Controls/DreamButton.h"
#include "Controls/DreamDropdown.h"
#include "Controls/DreamSlider.h"
#include "Controls/DreamScrollBox.h"
#include "Controls/DreamRadioButton.h"
#include "Core/Components/DreamImage.h"
#include "Components/TextBlock.h"
#include "Components/SizeBox.h"
#include "Components/VerticalBox.h"
#include "Components/WrapBox.h"
#include "Components/VerticalBox.h"
#include "Components/WrapBox.h"

// 瞳（`CvsEye02`）：兩顆複製按鈕是原作的，每顆是 `PupilInfo.Copy` 複製的那七個欄位**一次寫完**
// （id、兩個顏色、漸層遮罩與它的三個數字），所以「把左眼複製過去」不會把漸層留在原地。
void UOKReaderScreen::BuildPupilCopyButtons(UDreamWidget* Page)
{
	TWeakObjectPtr<UOKCharacterController> Weak(Controller);
	auto Copy=[this,Weak](UDreamWidget* Into,const FString& Text,int32 From)
	{
		MakeOwnButton(Into,Text,[Weak,From]()
		{
			if(!Weak.IsValid())return;
			auto Entry=MakeShared<FJsonObject>();Entry->SetStringField(TEXT("op"),TEXT("eye_copy"));Entry->SetNumberField(TEXT("from"),From);
			const TArray<TSharedPtr<FJsonValue>> Ops={MakeShared<FJsonValueObject>(Entry)};
			const FString Refused=OKReaderUi::Active().Style.MakerFace()
				?Weak->ApplyCardAction(TEXT("properties_apply"),Ops,{{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!Weak->bIndependentCards)}})
				:Weak->ApplyPropertyOps(Ops);
			if(!Refused.IsEmpty())Weak->ScreenNote(71,6.f,FColor::Orange,Refused);
		});
	};
	Copy(Page,OKReaderT(TEXT("reader.pupil.copy_left_to_right")),0);
	Copy(Page,OKReaderT(TEXT("reader.pupil.copy_right_to_left")),1);
}

static FString MakerEyeTarget(const FString& Picker,int32 Side)
{
	if(Picker==TEXT("pupil")||Picker==TEXT("gradation"))
		return Picker+(Side==2?TEXT("1"):TEXT("0"));
	return Picker;
}

void UOKReaderScreen::EnterMakerEyePage()
{
	UOKCharacterController* Owner=Controller.Get();
	if(!Owner)return;
	const FString Target=MakerEyeTarget(MakerEyePicker,MakerEyeSide);
	Owner->MakerLinkedEyeAsset=MakerEyeSide==0&&(Target==TEXT("pupil0")||Target==TEXT("gradation0"))?Target:FString();
	WantedTargets=TArray<FString>{TEXT("=")+(Target.IsEmpty()?TEXT("eye_white"):Target)};
	WantedProperties=TArray<FString>{TEXT("face.pupil."),TEXT("face.white"),TEXT("face.hl"),TEXT("face.foregroundEyes")};
	ApplyWantedScopes();
}

FString UOKReaderScreen::MakerEyeSignature() const
{
	const UOKCharacterController* Owner=Controller.Get();
	if(!Owner)return FString();
	FString Signature=FString::Printf(TEXT("eye:%d:%d:%d:%d:%d:%d|"),Owner->LoadGeneration,Owner->PropertyGeneration,
		Owner->bPropertyBusy,Owner->bAppearanceBusy,Owner->AppearanceListGeneration,MakerEyeSide)+MakerEyePicker;
	Signature+=TEXT("|")+(Owner->OpenedGameRoot.IsEmpty()?Owner->AppearanceRoot:Owner->OpenedGameRoot);
	for(const TCHAR* Key:{TEXT("eye_white"),TEXT("eye_hi_up"),TEXT("eye_hi_down"),TEXT("pupil0"),TEXT("pupil1"),TEXT("gradation0"),TEXT("gradation1")})
		if(const auto Item=Owner->AppearanceCurrent.FindRef(Key))
		{
			FString Id;
			Item->TryGetStringField(TEXT("item"),Id);
			Signature+=TEXT("|")+Id;
		}
	return Signature;
}

void UOKReaderScreen::BuildMakerRgb(UDreamWidget* Page,const FString& Key,const FString& OtherKey,const FString& LabelId,
	const TArray<FString>& FieldKeys,const FString& Caption)
{
	UOKCharacterController* Owner=Controller.Get();
	if(!Owner)return;
	TArray<FString> Primary=FieldKeys;
	if(Primary.IsEmpty())for(int32 I=0;I<3;++I)Primary.Add(Key+TEXT(".")+FString::FromInt(I));
	if(Primary.Num()!=3)return;
	FLinearColor Colour=FLinearColor::White;
	const float White=1.f;
	float* Channels[]={&Colour.R,&Colour.G,&Colour.B};
	for(int32 I=0;I<3;++I)
	{
		const FString& Field=Primary[I];
		const auto* Property=Owner->EditorProperties.FindByPredicate([&](const auto& Row){return Row->GetStringField(TEXT("key"))==Field;});
		if(!Property)return;
		double Value=White;
		if(!(*Property)->TryGetNumberField(TEXT("value"),Value))return;
		*Channels[I]=Value;
	}
	const TWeakObjectPtr<UOKCharacterController> Weak(Owner);
	const int32 Selection=Owner->SelectedIndex;	// not the path: a live edit's save gives the same card a new one
	const TSharedRef<TWeakObjectPtr<UDreamRectBlock>> Swatch=MakeShared<TWeakObjectPtr<UDreamRectBlock>>();
	Owner->PrepareLiveEdit(Primary[0]);
	// bFinal false: the colour while it is being dragged, shown live when it can be and otherwise left for the release.
	const auto Submit=[Weak,Selection,Primary,OtherKey,Swatch](const FLinearColor& New,FString& Error,bool bFinal)
	{
		UOKCharacterController* G=Weak.Get();
		if(!G||!G->Entries.IsValidIndex(G->SelectedIndex)||G->SelectedIndex!=Selection)return false;
		TArray<TPair<FString,double>> Live;
		const float Channel[]={New.R,New.G,New.B};
		for(int32 I=0;I<3;++I)
		{
			Live.Emplace(Primary[I],Channel[I]);
			if(!OtherKey.IsEmpty())Live.Emplace(OtherKey+TEXT(".")+FString::FromInt(I),Channel[I]);
		}
		if(G->TryLiveEdits(Live,bFinal))
		{
			if(UDreamRectBlock* Rect=Swatch->Get())Rect->SetBodyColor(New.ToFColor(false));
			return true;
		}
		if(!bFinal)return true;
		TArray<TSharedPtr<FJsonValue>> Edits;
		const float Values[]={New.R,New.G,New.B};
		for(int32 I=0;I<3;++I)
		{
			auto Add=[&](const FString& Field)
			{
				auto Edit=MakeShared<FJsonObject>();
				Edit->SetStringField(TEXT("key"),Field);
				Edit->SetNumberField(TEXT("value"),Values[I]);
				Edits.Add(MakeShared<FJsonValueObject>(Edit));
			};
			Add(Primary[I]);
			if(!OtherKey.IsEmpty())Add(OtherKey+TEXT(".")+FString::FromInt(I));
		}
		Error=G->ApplyCardAction(TEXT("properties_apply"),{},{{TEXT("edits"),MakeShared<FJsonValueArray>(Edits)},
			{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!G->bIndependentCards)}});
		if(!Error.IsEmpty())G->ScreenNote(72,6.f,FColor::Orange,Error);
		return Error.IsEmpty();
	};
	UDreamWidget* Row=MakePanel(Page,true,4.f);
	if(auto* Button=MakeOwnButton(Row,Caption.IsEmpty()?OKReaderT(LabelId):Caption,[this,Key]()
	{
		MakerEyeColour=MakerEyeColour==Key?FString():Key;
		ShowCategory(Category,Sub);
	}))
	{
		Button->PathName=Key+TEXT(".palette");
		if(auto* Slot=Button->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
	}
	if(auto* Input=MakeControl(TEXT("Color"),Row);Input&&Input->Input)
	{
		Input->PathName=Key+TEXT(".hex");
		const auto Draft=MakeShared<FString>(TEXT("#")+Colour.ToFColor(false).ToHex().Left(6));
		Input->Input->SetText(*Draft);
		Input->Push=[Submit,Draft](const FString& Text,FString& Error)
		{
			const FString Hex=Text.StartsWith(TEXT("#"))?Text.RightChop(1):Text;
			if(Hex.Len()!=6){Error=OKReaderT(TEXT("reader.props.hex_len"));return false;}
			for(TCHAR Ch:Hex)if(!FChar::IsHexDigit(Ch)){Error=OKReaderT(TEXT("reader.props.hex_chars"));return false;}
			const FColor Value=FColor::FromHex(Hex);
			if(!Submit(FLinearColor(Value.R/255.f,Value.G/255.f,Value.B/255.f),Error,true))return false;
			*Draft=TEXT("#")+Hex;
			return true;
		};
		if(auto* Rect=Input->Swatch?Cast<UDreamRectBlock>(Input->Swatch->GetVisual()):nullptr)
		{Rect->SetEnableBodyGradient(false);Rect->SetBodyColor(Colour.ToFColor(false));*Swatch=Rect;}
		// The sets with a colour window keep the hex code in the window, as the original does: the row shows the swatch.
		if(ColourWindow&&ColourSquare)
		{
			Input->Input->SetShown(false);
			Input->SetWidth(42.f);
			if(auto* Slot=Input->GetPanelSlot()){Slot->SetMinDesiredSize(FVector2D(42.f,Slot->MinDesiredSize.Y));Slot->SetMaxDesiredSize(FVector2D(42.f,Slot->MaxDesiredSize.Y));}
		}
	}
	if(MakerEyeColour!=Key)return;
	// A set with a colour window (KK / KKS, the original's CvsColor) opens the sliders there, under the colour's name;
	// the others open them under the row.
	const auto Draft=MakeShared<FLinearColor>(Colour.LinearRGBToHSV());
	// A set with a colour window (KK / KKS, the original's CvsColor) opens the colour there: its name, the square and the
	// hue bar (TickColourWindow), the colour now and its hex code. The others open three sliders under the row.
	if(ColourHost&&ColourWindow&&ColourSquare&&ColourHue)
	{
		for(UDreamWidget* Host:{ColourHost.Get(),ColourHexHost.Get()})
			if(Host)for(UDreamWidget* W:TArray<UDreamWidget*>(Host->GetChildren()))if(IsValid(W))W->DestroyWidget();
		ColourWindow->SetShown(true);
		if(UDreamText* Title=ColourTitle?Cast<UDreamText>(ColourTitle->GetVisual()):nullptr)Title->SetText(FText::FromString(Caption.IsEmpty()?OKReaderT(LabelId):Caption));
		ColourHsv=Draft;
		ColourSubmit=[Submit](const FLinearColor& Hsv,FString& Error,bool bFinal){return Submit(Hsv.HSVToLinearRGB(),Error,bFinal);};
		ColourDrag=0;
		ColourHexInput.Reset();
		if(UOKDreamControl* Hex=MakeControl(TEXT("Input"),ColourHexHost?ColourHexHost.Get():ColourHost.Get());Hex&&Hex->Input)
		{
			Hex->PathName=Key+TEXT(".window_hex");
			Hex->Input->SetSelectAllWhenActivateInput(true);
			Hex->Push=[this,Draft](const FString& Text,FString& Error)
			{
				const FString Hex=Text.StartsWith(TEXT("#"))?Text.RightChop(1):Text;
				if(Hex.Len()!=6){Error=OKReaderT(TEXT("reader.props.hex_len"));return false;}
				for(TCHAR Ch:Hex)if(!FChar::IsHexDigit(Ch)){Error=OKReaderT(TEXT("reader.props.hex_chars"));return false;}
				const FColor Value=FColor::FromHex(Hex);
				*Draft=FLinearColor(Value.R/255.f,Value.G/255.f,Value.B/255.f).LinearRGBToHSV();
				if(!ColourSubmit||!ColourSubmit(*Draft,Error,true))return false;
				RefreshColourWindow();
				return true;
			};
			ColourHexInput=Hex;
		}
		RefreshColourWindow();
		return;
	}
	UDreamWidget* Into=Page;
	const TCHAR* Labels[]={TEXT("reader.props.hue"),TEXT("reader.props.saturation"),TEXT("reader.props.value")};
	for(int32 I=0;I<3;++I)
	{
		UDreamWidget* Line=MakePanel(Into,true,4.f);
		if(auto* Label=MakeControl(TEXT("Label"),Line)){Label->FixedText=OKReaderT(Labels[I]);Label->SetText(Label->FixedText);Label->SetWidth(90.f);}
		UOKDreamControl* Slider=MakeControl(TEXT("Slider"),Line);
		if(!Slider||!Slider->Slider)continue;
		Slider->PathName=Key+FString::Printf(TEXT(".hsv.%d"),I);
		if(auto* Slot=Slider->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
		Slider->Slider->SetMinValue(0.f);Slider->Slider->SetMaxValue(1.f);
		const auto Dragging=MakeShared<bool>(false);
		Slider->Pull=[Draft,I](UOKDreamControl& Self)
		{
			const float Value=I==0?Draft->R/360.f:I==1?Draft->G:Draft->B;
			if(!FMath::IsNearlyEqual(Self.Slider->GetValue(),Value))Self.Slider->SetValue(Value);
		};
		Slider->Push=[Draft,Dragging,Submit,I](const FString& Text,FString& Error)
		{
			float Value;
			if(!LexTryParseString(Value,*Text)||!FMath::IsFinite(Value)||Value<0.f||Value>1.f)return false;
			if(I==0)Draft->R=Value*360.f;
			else if(I==1)Draft->G=Value;
			else Draft->B=Value;
			return Submit(Draft->HSVToLinearRGB(),Error,!*Dragging);
		};
		Slider->Slider->GetOnMouseCaptureBeginEvent().AddWeakLambda(this,[Dragging](){*Dragging=true;});
		Slider->Slider->GetOnMouseCaptureEndEvent().AddWeakLambda(this,[Dragging,Draft,Submit]()
		{
			*Dragging=false;
			FString Error;Submit(Draft->HSVToLinearRGB(),Error,true);
		});
		Slider->PullNow();
	}
}

// The colour window shows ColourHsv: the square in the hue it has (white, the hue, black, black at its corners: value
// times a mix of white and the hue), the marks where the colour is, the colour itself and its hex code.
UDreamWidget* UOKReaderScreen::KindRowsInto(UDreamWidget* Page,const FString& Title)
{
	UDreamWidget* Host=KindWindow&&KindScroll?KindScroll->GetContentNode():nullptr;
	if(!Host)return Page;
	// One picker at a time (each row toggles MakerFacePicker / MakerEyePicker): what an earlier row put there goes.
	for(UDreamWidget* W:TArray<UDreamWidget*>(Host->GetChildren()))if(IsValid(W))W->DestroyWidget();
	if(KindTitle)if(UDreamText* Text=Cast<UDreamText>(KindTitle->GetVisual()))Text->SetText(FText::FromString(Title));
	KindWindow->SetShown(true);
	return Host;
}

void UOKReaderScreen::RefreshColourWindow()
{
	if(!ColourHsv||!ColourWindow||!ColourWindow->GetShown())return;
	const FLinearColor Hsv=*ColourHsv;
	const FColor Now=FLinearColor(Hsv).HSVToLinearRGB().ToFColor(false);
	const FColor Pure=FLinearColor(Hsv.R,1.f,1.f).HSVToLinearRGB().ToFColor(false);
	auto Paint=[](UDreamWidget* W,const FString& Css)
	{
		UDreamRectBlock* Rect=W?Cast<UDreamRectBlock>(W->GetVisual()):nullptr;
		FDreamGradient Gradient;
		if(!Rect||!FDreamGradient::ParseCss(Css,Gradient))return;
		Rect->SetBodyColor(FColor::White);
		Rect->SetBodyGradient(Gradient);
		Rect->SetEnableBodyGradient(true);
	};
	Paint(ColourSquare,FString::Printf(TEXT("corners-gradient(#FFFFFF, #%s, #000000, #000000)"),*Pure.ToHex().Left(6)));
	static const FString HueCss=TEXT("linear-gradient(180deg, #FF0000, #FFFF00, #00FF00, #00FFFF, #0000FF, #FF00FF, #FF0000)");
	Paint(ColourHue,HueCss);
	if(UDreamRectBlock* Preview=ColourPreview?Cast<UDreamRectBlock>(ColourPreview->GetVisual()):nullptr)
	{Preview->SetEnableBodyGradient(false);Preview->SetBodyColor(Now);}
	// Marks: from the window's top left (the .dui lays the square at (12, 36) 200 square, the bar at (222, 36) 20 x 200).
	if(ColourSquare&&ColourSquareMark)
	{
		const FVector2D At=ColourSquare->GetAnchoredPosition(),Size(ColourSquare->GetWidth(),ColourSquare->GetHeight());
		ColourSquareMark->SetAnchoredPosition(FVector2D(At.X+Hsv.G*Size.X,At.Y-(1.f-Hsv.B)*Size.Y));
		// A dark colour under it: the ring turns white, a light one black.
		if(UDreamRectBlock* Ring=Cast<UDreamRectBlock>(ColourSquareMark->GetVisual()))
			Ring->SetBorderColor(Hsv.B<.6f||Hsv.G>.5f?FColor::White:FColor::Black);
	}
	if(ColourHue&&ColourHueMark)
	{
		const FVector2D At=ColourHue->GetAnchoredPosition();
		ColourHueMark->SetAnchoredPosition(FVector2D(At.X+ColourHue->GetWidth()*.5f,At.Y-Hsv.R/360.f*ColourHue->GetHeight()));
	}
	if(UOKDreamControl* Hex=ColourHexInput.Get();Hex&&Hex->Input)Hex->Input->SetText(TEXT("#")+Now.ToHex().Left(6));
}

void UOKReaderScreen::ListColourWindow(FOutputDevice& Out) const
{
	UDreamCanvas* Canvas=GetRootCanvas();
	if(!Canvas||!ColourWindow||!ColourWindow->GetShown()||!ColourSquare||!ColourHue)return;
	const FMatrix View=Canvas->GetViewProjectionMatrix();const FVector2D Size(Canvas->GetViewportSize());
	for(const UDreamWidget* W:{ColourSquare.Get(),ColourHue.Get()})
	{
		FBox2D Box(ForceInit);
		for(const FVector2D& P:{W->GetLocalSpaceLeftBottomPoint(),W->GetLocalSpaceRightTopPoint()})
		{FVector2D At;if(UDreamCanvas::ProjectWorldToScreenWithViewProjectionMatrix(View,Size,W->GetWorldTransform().TransformPosition(FVector(0,P.X,P.Y)),At))Box+=FVector2D(At.X,Size.Y-At.Y);}
		if(Box.bIsValid)Out.Logf(TEXT("%s %.0f %.0f %.0f %.0f"),W==ColourSquare?TEXT("SQUARE"):TEXT("HUE"),Box.GetCenter().X,Box.GetCenter().Y,Box.GetSize().X,Box.GetSize().Y);
	}
}

// Pressing the square or the hue bar and dragging picks the colour, as the original's do: the marks follow the pointer, and
// the character wears it as they go, and it is written when the button comes up. Read off DreamGUI's own pointer, as the panel's resize handle is.
void UOKReaderScreen::TickColourWindow()
{
	if(!ColourWindow||!ColourWindow->GetShown()||!ColourHsv||!ColourSquare||!ColourHue){ColourDrag=0;return;}
	UDreamEventSystem* Events=UDreamEventSystem::GetDreamEventSystemInstance(this,0);
	const UDreamPointerEventData* Pointer=Events?Events->GetPointerEventData(DreamUIPointerIds::Mouse,false):nullptr;
	if(!Pointer){ColourDrag=0;bColourMouseWasDown=false;return;}
	const bool Down=Pointer->bNowIsTriggerPressed;
	const bool bJustPressed=Down&&!bColourMouseWasDown;
	bColourMouseWasDown=Down;
	if(bJustPressed)ColourDrag=Pointer->PressWidget==ColourSquare?1:Pointer->PressWidget==ColourHue?2:0;
	if(ColourDrag==0)return;
	UDreamWidget* Target=ColourDrag==1?ColourSquare.Get():ColourHue.Get();
	// Into the pressed widget's own space: Y right, Z up.
	const FVector Local=Target->GetWorldTransform().InverseTransformPosition(Pointer->GetWorldPointInPlane());
	const float Left=Target->GetLocalSpaceLeft(),Right=Target->GetLocalSpaceRight();
	const float Bottom=Target->GetLocalSpaceBottom(),Top=Target->GetLocalSpaceTop();
	const float U=Right>Left?FMath::Clamp((Local.Y-Left)/(Right-Left),0.f,1.f):0.f;
	const float V=Top>Bottom?FMath::Clamp((Local.Z-Bottom)/(Top-Bottom),0.f,1.f):0.f;
	const FLinearColor Before=*ColourHsv;
	if(ColourDrag==1){ColourHsv->G=U;ColourHsv->B=V;}
	else ColourHsv->R=FMath::Clamp((1.f-V)*360.f,0.f,359.9f);
	RefreshColourWindow();
	FString Error;
	if(!Down)
	{
		ColourDrag=0;
		if(ColourSubmit)ColourSubmit(*ColourHsv,Error,true);
	}
	else if(ColourSubmit&&*ColourHsv!=Before)ColourSubmit(*ColourHsv,Error,false);
}

void UOKReaderScreen::BuildMakerForeground(UDreamWidget* Page,const FString& Key,const FString& LabelId,const FString& Path)
{
	UOKCharacterController* G=Controller.Get();
	if(!G)return;
	const TWeakObjectPtr<UOKCharacterController> Weak(G);
	const auto* Foreground=G->EditorProperties.FindByPredicate([&](const auto& Row){return Row->GetStringField(TEXT("key"))==Key;});
	if(Foreground)
	{
		UDreamWidget* Line=MakePanel(Page,true,4.f);
		if(auto* Caption=MakeControl(TEXT("Label"),Line))
		{Caption->FixedText=OKReaderT(LabelId);Caption->SetText(Caption->FixedText);Caption->SetWidth(124.f);}
		const int32 Current=(*Foreground)->GetIntegerField(TEXT("value"));
		const TCHAR* Labels[]={TEXT("ui.editor_eyes.foreground_config"),TEXT("ui.editor_eyes.foreground_off"),TEXT("ui.editor_eyes.foreground_on")};
		for(int32 I=0;I<3;++I)if(auto* Radio=MakeControl(TEXT("Radio"),Line);Radio&&Radio->Radio)
		{
			Radio->PathName=Path+FString::Printf(TEXT(".%d"),I);
			Radio->FixedText=OKReaderT(Labels[I]);
			Radio->SetText(Radio->FixedText);
			Radio->Radio->SetIsOn(I==Current);
			if(auto* Slot=Radio->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
			Radio->Pull=[I,Current](UOKDreamControl& Control)
			{
				if(Control.Radio->GetIsOn()!=(I==Current))Control.Radio->SetIsOn(I==Current);
			};
			Radio->Push=[Weak,I,Current,Key](const FString&,FString& Error)
			{
				if(!Weak.IsValid())return false;
				if(I==Current)return true;
				auto Edit=MakeShared<FJsonObject>();
				Edit->SetStringField(TEXT("key"),Key);Edit->SetNumberField(TEXT("value"),I);
				Error=Weak->ApplyCardAction(TEXT("properties_apply"),{},{{TEXT("edits"),MakeShared<FJsonValueArray>(TArray<TSharedPtr<FJsonValue>>{MakeShared<FJsonValueObject>(Edit)})},
					{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!Weak->bIndependentCards)}});
				return Error.IsEmpty();
			};
		}
	}
}

void UOKReaderScreen::BuildMakerDoubleTooth(UDreamWidget* Page)
{
	UOKCharacterController* Owner=Controller.Get();
	if(!Owner)return;
	const FString Key=TEXT("face.doubleTooth");
	const auto* Property=Owner->EditorProperties.FindByPredicate([&](const auto& Row){return Row->GetStringField(TEXT("key"))==Key;});
	if(!Property)return;
	bool bValue=false;
	if(!(*Property)->TryGetBoolField(TEXT("value"),bValue))return;
	const TWeakObjectPtr<UOKCharacterController> Weak(Owner);
	if(auto* Toggle=MakeOwnToggle(Page,OKReaderT(TEXT("reader.prop.doubleTooth")),bValue,[Weak,Key](bool bOn)
	{
		if(!Weak.IsValid())return;
		auto Edit=MakeShared<FJsonObject>();
		Edit->SetStringField(TEXT("key"),Key);
		Edit->SetBoolField(TEXT("value"),bOn);
		const FString Error=Weak->ApplyCardAction(TEXT("properties_apply"),{},{
			{TEXT("edits"),MakeShared<FJsonValueArray>(TArray<TSharedPtr<FJsonValue>>{MakeShared<FJsonValueObject>(Edit)})},
			{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!Weak->bIndependentCards)}});
		if(!Error.IsEmpty())Weak->ScreenNote(72,6.f,FColor::Orange,Error);
	}))
		Toggle->PathName=Key;
}

void UOKReaderScreen::BuildMakerEyePage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!G->bModelLayout)return;
	LoadMakerFaceThumbs({TEXT("eye_white"),TEXT("eye_hi_up"),TEXT("eye_hi_down"),
		TEXT("pupil0"),TEXT("pupil1"),TEXT("gradation0"),TEXT("gradation1")});
	const TWeakObjectPtr<UOKCharacterController> Weak(G);
	const bool bKks=OKReaderUi::Active().Name==TEXT("kks");
	const bool bEditable=!G->bAppearanceBusy&&!G->bPropertyBusy&&!G->bLoadInFlight;
	const auto Picker=[this,Page,G,bEditable](const FString& Kind,const FString& LabelId)
	{
		const FString Target=MakerEyeTarget(Kind,MakerEyeSide);
		const FString Caption=KindCaption(OKReaderT(LabelId),Target);
		if(auto* Button=MakeKindRow(Page,Target,OKReaderT(LabelId),[this,Kind]()
		{
			MakerEyePicker=MakerEyePicker==Kind?FString():Kind;
			ShowCategory(Category,Sub);
		}))
		{
			Button->PathName=TEXT("maker.eye.")+Kind;
			if(Button->Button)Button->Button->SetIsEnabled(bEditable);
		}
		if(MakerEyePicker==Kind&&G->AppearanceTargetKey==Target)Mirror(G->AppearancePanel,KindRowsInto(Page,Caption),false);
	};
	Picker(TEXT("eye_white"),TEXT("reader.appearance.eye_white"));
	BuildMakerRgb(Page,TEXT("face.whiteBaseColor"),{},TEXT("reader.pupil.white_main"));
	BuildMakerRgb(Page,TEXT("face.whiteSubColor"),{},TEXT("reader.pupil.white_secondary"));
	Picker(TEXT("eye_hi_up"),TEXT("reader.appearance.eye_hi_up"));
	BuildMakerRate(Page,TEXT("face.hlUpY"),TEXT("reader.prop.hlUpY"));
	if(bKks)BuildMakerRate(Page,TEXT("face.hlUpX"),TEXT("reader.prop.hlUpX"));
	BuildMakerRgb(Page,TEXT("face.hlUpColor"),{},TEXT("reader.prop.hlUpColor"));
	Picker(TEXT("eye_hi_down"),TEXT("reader.appearance.eye_hi_down"));
	BuildMakerRate(Page,TEXT("face.hlDownY"),TEXT("reader.prop.hlDownY"));
	if(bKks)BuildMakerRate(Page,TEXT("face.hlDownX"),TEXT("reader.prop.hlDownX"));
	BuildMakerRgb(Page,TEXT("face.hlDownColor"),{},TEXT("reader.prop.hlDownColor"));
	for(const TCHAR* Key:{TEXT("pupilX"),TEXT("pupilY"),TEXT("pupilWidth"),TEXT("pupilHeight")})
		BuildMakerRate(Page,FString(TEXT("face."))+Key,FString(TEXT("reader.prop."))+Key);
	BuildMakerForeground(Page,TEXT("face.foregroundEyes"),TEXT("reader.prop.foregroundEyes"),TEXT("maker.eye.foreground"));
	UDreamWidget* SideRow=MakePanel(Page,true,4.f);
	if(auto* Caption=MakeControl(TEXT("Label"),SideRow))
	{Caption->FixedText=OKReaderT(TEXT("reader.pupil.side"));Caption->SetText(Caption->FixedText);Caption->SetWidth(100.f);}
	const TCHAR* Sides[]={TEXT("both"),TEXT("left"),TEXT("right")};
	const TCHAR* SideLabels[]={TEXT("reader.pupil.both"),TEXT("reader.pupil.left"),TEXT("reader.pupil.right")};
	for(int32 I=0;I<3;++I)
		if(auto* Radio=MakeControl(TEXT("Radio"),SideRow);Radio&&Radio->Radio)
		{
			Radio->FixedText=OKReaderT(SideLabels[I]);Radio->SetText(Radio->FixedText);
			Radio->PathName=FString(TEXT("maker.eye.side."))+Sides[I];
			Radio->SetWidth(65.f);
			Radio->Radio->SetIsOn(MakerEyeSide==I);
			Radio->Pull=[this,I](UOKDreamControl& Control){if(Control.Radio->GetIsOn()!=(MakerEyeSide==I))Control.Radio->SetIsOn(MakerEyeSide==I);};
			Radio->Push=[this,Weak,I](const FString&,FString& Error)
			{
				if(!Weak.IsValid()||Weak->bAppearanceBusy||Weak->bPropertyBusy||Weak->bLoadInFlight)return false;
				if(MakerEyeSide==I)return true;
				if(I==0)
				{
					if(Weak->EditorProperties.IsEmpty()||!Weak->AppearanceCurrent.Contains(TEXT("pupil0"))||!Weak->AppearanceCurrent.Contains(TEXT("pupil1")))return false;
					bool bDifferent=false;
					for(const auto& Item:Weak->EditorProperties)
					{
						const FString Key=Item->GetStringField(TEXT("key"));
						if(!Key.StartsWith(TEXT("face.pupil.0.")))continue;
						const FString Other=TEXT("face.pupil.1.")+Key.RightChop(13);
						const auto* Peer=Weak->EditorProperties.FindByPredicate([&](const auto& Row){return Row->GetStringField(TEXT("key"))==Other;});
						if(Peer&&!FMath::IsNearlyEqual(Item->GetNumberField(TEXT("value")),(*Peer)->GetNumberField(TEXT("value")),1.e-7))
						{bDifferent=true;break;}
					}
					for(const TCHAR* Prefix:{TEXT("pupil"),TEXT("gradation")})
					{
						const auto L=Weak->AppearanceCurrent.FindRef(FString(Prefix)+TEXT("0"));
						const auto R=Weak->AppearanceCurrent.FindRef(FString(Prefix)+TEXT("1"));
						if(L&&R&&(L->GetStringField(TEXT("guid"))!=R->GetStringField(TEXT("guid"))||
							L->GetIntegerField(TEXT("stored_id"))!=R->GetIntegerField(TEXT("stored_id"))))bDifferent=true;
					}
					if(bDifferent)
					{
						auto Op=MakeShared<FJsonObject>();Op->SetStringField(TEXT("op"),TEXT("eye_copy"));Op->SetNumberField(TEXT("from"),0);
						Error=Weak->ApplyCardAction(TEXT("properties_apply"),{MakeShared<FJsonValueObject>(Op)},
							{{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!Weak->bIndependentCards)}});
						if(!Error.IsEmpty())return false;
					}
				}
				MakerEyeSide=I;
				return true;
			};
		}
	const FString Pupil=MakerEyeSide==2?TEXT("face.pupil.1."):TEXT("face.pupil.0.");
	const FString Linked=MakerEyeSide==0?TEXT("face.pupil.1."):FString();
	const auto Other=[Linked](const TCHAR* Key){return Linked.IsEmpty()?FString():Linked+Key;};
	Picker(TEXT("pupil"),TEXT("reader.pupil.kind"));
	BuildMakerRgb(Page,Pupil+TEXT("baseColor"),Other(TEXT("baseColor")),TEXT("reader.pupil.iris_main"));
	BuildMakerRgb(Page,Pupil+TEXT("subColor"),Other(TEXT("subColor")),TEXT("reader.pupil.iris_secondary"));
	Picker(TEXT("gradation"),TEXT("reader.pupil.gradient"));
	for(const TCHAR* Key:{TEXT("gradBlend"),TEXT("gradOffsetY"),TEXT("gradScale")})
		BuildMakerRate(Page,Pupil+Key,FString(TEXT("reader.prop."))+Key,Other(Key));
	BuildPupilCopyButtons(Page);
}

// 四個髮槽頁共通的那一組：原作的四個顏色設定（全新安裝時四個都開）決定「拉一下主色寫多少東西」，
// 它們是玩家的設定不是卡片的，所以存在讀卡器自己的設定裡；五顆按鈕各是一次寫入，走
// `ApplyPropertyOps` → ok-extract `appearance/ops.rs`，所以按鈕、MCP 與 CLI 不會對「這個動作寫什麼」有不同說法。
// 被拒時（忙碌、沒角色、有未套用的暫存編輯）把原因說出來：按鈕靜靜地什麼都不做會被讀成模型壞了。
void UOKReaderScreen::BuildHairSlotSettings(UDreamWidget* Page)
{
	TWeakObjectPtr<UOKCharacterController> Weak(Controller);
	if(Weak.IsValid())Weak->LoadHairColourSettings();
	for(const TPair<const TCHAR*,const TCHAR*> Setting:{TPair<const TCHAR*,const TCHAR*>(TEXT("reader.hair.sync_slots"),TEXT("same")),
		{TEXT("reader.hair.auto_gradient"),TEXT("auto")},{TEXT("reader.hair.follow_outline"),TEXT("outline")},{TEXT("reader.hair.follow_gloss"),TEXT("gloss")}})
	{
		const FString Name=Setting.Value;
		if(Name==TEXT("gloss")&&OKReaderUi::Active().Name==TEXT("kk"))continue;
		const bool bOn=!Weak.IsValid()||(Name==TEXT("same")?Weak->bHairSameSetting:Name==TEXT("auto")?Weak->bHairAutoSetting
			:Name==TEXT("outline")?Weak->bHairOutlineSetting:Weak->bHairGlossSetting);
		MakeOwnToggle(Page,OKReaderT(Setting.Key),bOn,[Weak,Name](bool bNow){if(Weak.IsValid())Weak->SetHairColourSetting(Name,bNow);});
	}
	auto OpButton=[this,Weak](UDreamWidget* Into,const FString& Text,const FString& Op)
	{
		MakeOwnButton(Into,Text,[Weak,Op]()
		{
			if(!Weak.IsValid())return;
			auto Entry=MakeShared<FJsonObject>();Entry->SetStringField(TEXT("op"),Op);
			const FString Refused=Weak->ApplyPropertyOps({MakeShared<FJsonValueObject>(Entry)});
			if(!Refused.IsEmpty())Weak->ScreenNote(71,6.f,FColor::Orange,Refused);
		});
	};
	OpButton(Page,OKReaderT(TEXT("reader.hair.reset_outline")),TEXT("hair_reset_outline"));
	if(OKReaderUi::Active().Name!=TEXT("kk"))
		OpButton(Page,OKReaderT(TEXT("reader.hair.reset_gloss")),TEXT("hair_reset_gloss"));
	OpButton(Page,OKReaderT(TEXT("reader.hair.to_eyebrow_underhair")),TEXT("hair_color_to_eyebrow_and_underhair"));
	OpButton(Page,OKReaderT(TEXT("reader.hair.from_eyebrow")),TEXT("hair_from_eyebrow"));
	OpButton(Page,OKReaderT(TEXT("reader.hair.from_underhair")),TEXT("hair_from_underhair"));
}

void UOKReaderScreen::TexturesEnter()
{
	if(UOKCharacterController* C=Controller.Get())C->LoadTextureRows();
}

void UOKReaderScreen::BuildMakerFaceAsset(UDreamWidget* Page,const FString& Target,const FString& Label)
{
	const auto* G=Controller.Get();
	if(!G||!G->bModelLayout)return;
	const FString Caption=KindCaption(Label,Target);
	if(auto* Button=MakeKindRow(Page,Target,Label,[this,Target]()
	{
		MakerFacePicker=MakerFacePicker==Target?FString():Target;
		ShowCategory(Category,Sub);
	}))Button->PathName=TEXT("maker.face.")+Target;
	if(MakerFacePicker==Target&&G->AppearanceTargetKey==Target)
	{
		if(Target.Contains(TEXT("_layout")))Mirror(G->AppearanceGrid.Get(),KindRowsInto(Page,Caption),false);
		else Mirror(G->AppearancePanel.Get(),KindRowsInto(Page,Caption),false);
	}
}

void UOKReaderScreen::BuildMakerMakeup(UDreamWidget* Page)
{
	const TCHAR* Targets[]={TEXT("eyeshadow"),TEXT("cheek"),TEXT("lip")};
	const TCHAR* Labels[]={TEXT("reader.appearance.eyeshadow"),TEXT("reader.appearance.cheek"),TEXT("reader.appearance.lip")};
	LoadMakerFaceThumbs({TEXT("eyeshadow"),TEXT("cheek"),TEXT("lip"),TEXT("facepaint0"),TEXT("facepaint1"),TEXT("facepaint_layout0"),TEXT("facepaint_layout1")});
	const TCHAR* ColorLabels[]={TEXT("reader.prop.eyeshadowColor"),TEXT("reader.prop.cheekColor"),TEXT("reader.prop.lipColor")};
	for(int32 Index=0;Index<UE_ARRAY_COUNT(Targets);++Index)
	{
		BuildMakerFaceAsset(Page,Targets[Index],OKReaderT(Labels[Index]));
		const FString Color=FString(TEXT("face.baseMakeup."))+Targets[Index]+TEXT("Color");
		BuildMakerRgb(Page,Color,{},ColorLabels[Index]);
		if(MakerEyeColour==Color)BuildMakerRate(ColourRowsInto(Page),Color+TEXT(".3"),TEXT("reader.sub.maker_mole_alpha"));
	}
	for(int32 Layer=0;Layer<2;++Layer)
	{
		const FString Index=FString::FromInt(Layer);
		const auto Args=OKReaderArgs(TEXT("n"),Layer+1);
		BuildMakerFaceAsset(Page,TEXT("facepaint")+Index,OKReaderMsg(TEXT("reader.appearance.facepaint"),Args));
		const FString Color=TEXT("face.baseMakeup.paintColor.")+Index;
		BuildMakerRgb(Page,Color,{},TEXT("reader.prop.paintColor"));
		if(MakerEyeColour==Color)BuildMakerRate(ColourRowsInto(Page),Color+TEXT(".3"),TEXT("reader.sub.maker_mole_alpha"));
		const TCHAR* Axes[]={TEXT("reader.sub.maker_mole_x"),TEXT("reader.sub.maker_mole_y"),TEXT("reader.prop.rotate"),TEXT("reader.sub.maker_mole_scale")};
		for(int32 Axis=0;Axis<UE_ARRAY_COUNT(Axes);++Axis)
			BuildMakerRate(Page,TEXT("face.baseMakeup.paintLayout.")+Index+TEXT(".")+FString::FromInt(Axis),Axes[Axis]);
		BuildMakerFaceAsset(Page,TEXT("facepaint_layout")+Index,OKReaderMsg(TEXT("reader.appearance.facepaint_layout"),Args));
	}
}

void UOKReaderScreen::BuildMakerAllFaceShapes(UDreamWidget* Page)
{
	UDreamWidget* BatchButtons=MakeWrapPanel(Page,4.f);
	const TCHAR* Labels[]={TEXT("reader.sub.face_shape_min"),TEXT("reader.sub.face_shape_default"),TEXT("reader.sub.face_shape_max")};
	const TCHAR* Keys[]={TEXT("shape.face.all.min"),TEXT("shape.face.all.default"),TEXT("shape.face.all.max")};
	for(int32 Batch=0;Batch<UE_ARRAY_COUNT(Labels);++Batch)
	{
		if(auto* Button=MakeOwnButton(BatchButtons,OKReaderT(Labels[Batch]),[Weak=Controller,Batch]()
		{
			auto* G=Weak.Get();
			if(!G||!G->bModelLayout||G->bLoadInFlight||G->Selected.Face.ShapeValueFace.Num()!=52)return;
			auto& Values=G->Selected.Face.ShapeValueFace;
			for(int32 Index=0;Index<Values.Num();++Index)
				Values[Index]=Batch==1?G->ShapeDefault(false,Index):Batch==0?0.f:1.f;
			G->SyncShapeSliders();
			if(G->PreviewActor)G->PreviewActor->MarkShapeDirty(Values,G->Selected.Body.ShapeValueBody);
		}))Button->PathName=Keys[Batch];
	}
}

void UOKReaderScreen::BuildMakerRate(UDreamWidget* Page,const FString& Key,const FString& LabelId,const FString& OtherKey)
{
	UOKCharacterController* Owner=Controller.Get();
	if(!Owner||!Owner->bModelLayout)return;
	bool bHasRate=false;
	bool bHasDefault=false;
	double Rate=0.0;
	double Default=0.0;
	for(const TSharedPtr<FJsonObject>& Property:Owner->EditorProperties)
		if(Property->GetStringField(TEXT("key"))==Key&&Property->TryGetNumberField(TEXT("value"),Rate))
		{
			bHasRate=true;
			bHasDefault=Property->TryGetNumberField(TEXT("maker_default"),Default);
			break;
		}
	if(!bHasRate&&!Owner->bPropertyBusy&&!Owner->EditorProperties.IsEmpty())return;
	// A set that lays its slider rows as the original's sldTemp (FStyle::RowInset > 0, KK / KKS) lays this one the same:
	// the caption, value and reset at the shape rows' widths and gaps.
	const auto& RowStyle=OKReaderUi::Active().Style;
	const bool bSldTemp=RowStyle.RowInset>0.f;
	// In the colour window (the transparency under the square, 376 wide) the name is narrower and nothing is inset.
	const bool bInWindow=ColourHost&&Page==ColourHost;
	const float RateCaption=bInWindow?96.f:CaptionWidth();
	const float RateInset=bInWindow?0.f:RowStyle.RowInset;
	const auto FixCell=[](UOKDreamControl* Cell,float Width,const FMargin& Pad)
	{
		if(!Cell)return;
		Cell->SetWidth(Width);
		if(auto* Slot=Cell->GetPanelSlot())
		{
			Slot->SetMinDesiredSize(FVector2D(Width,Slot->MinDesiredSize.Y));
			Slot->SetMaxDesiredSize(FVector2D(Width,Slot->MaxDesiredSize.Y));
			if(Pad.Left>0.f||Pad.Right>0.f)Slot->SetPadding(Pad);
		}
	};
	UDreamWidget* Row=MakePanel(Page,true,bSldTemp?RowStyle.RowGap:6.f);
	const FString Label=OKReaderT(LabelId);
	if(UOKDreamControl* Caption=MakeControl(TEXT("Label"),Row))
	{
		Caption->FixedText=Label;
		Caption->SetText(Label);
		if(bSldTemp)FixCell(Caption,RateCaption,FMargin(RateInset,0,0,0));
		else Caption->SetWidth(124.f);
	}
	if(!bHasRate)
	{
		// The rate comes with the property rows, which are still being read: say so here, in one short line. This used
		// to mirror the property page's own status line, which turns into that page's help sentence 「符合 0／0 項；顏色
		// 可輸入色碼或調整 0–1 色彩通道。飾品變形組…」 and ran across the row past the panel's edge.
		if(UOKDreamControl* Waiting=MakeControl(TEXT("Label"),Row))
		{
			Waiting->FixedText=OKReaderT(TEXT("reader.props.reading"));
			Waiting->SetText(Waiting->FixedText);
			if(UDreamText* T=Waiting->Label?Cast<UDreamText>(Waiting->Label->GetVisual()):nullptr){T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::Ellipsis);}
		}
		return;
	}
	UOKDreamControl* Slider=MakeControl(TEXT("Slider"),Row);
	UOKDreamControl* Number=MakeControl(TEXT("Input"),Row);
	if(!Slider||!Slider->Slider||!Number||!Number->Input)return;
	const auto Draft=MakeShared<int32>(FMath::RoundToInt32(Rate*100.0));
	Owner->PrepareLiveEdit(Key);
	const auto Dragging=MakeShared<bool>(false);
	const TWeakObjectPtr<UOKCharacterController> Weak(Owner);
	const int32 Selection=Owner->SelectedIndex;	// not the path: a live edit's save gives the same card a new one
	const auto Held=MakeShared<double>(Rate);	// what the card holds, live edits included
	auto Write=[Weak,Key,OtherKey,Selection,Held](double Value,FString& Error,bool bFinal=true)
	{
		UOKCharacterController* G=Weak.Get();
		if(!G||!G->Entries.IsValidIndex(G->SelectedIndex)||G->SelectedIndex!=Selection)
		{
			Error=OKReaderT(TEXT("reader.page.need_card_for_edit"));
			return false;
		}
		const bool bMolePosition=Key.StartsWith(TEXT("face.moleLayout."));
		TArray<TPair<FString,double>> Live;
		for(const FString& Field:{Key,OtherKey})if(!Field.IsEmpty())Live.Emplace(Field,Value);
		if(bMolePosition)Live.Emplace(TEXT("face.moleLayout.2"),0.);
		if(G->TryLiveEdits(Live,bFinal)){if(bFinal)*Held=Value;return true;}
		if(!bFinal)return true;	// not one that can be shown live: written at the release, as before
		if(!bMolePosition&&OtherKey.IsEmpty()&&FMath::IsNearlyEqual(Value,*Held,1.e-6))return true;
		TArray<TSharedPtr<FJsonValue>> Edits;
		for(const FString& Field:{Key,OtherKey})
		{
			if(Field.IsEmpty())continue;
			auto Edit=MakeShared<FJsonObject>();
			Edit->SetStringField(TEXT("key"),Field);
			Edit->SetNumberField(TEXT("value"),Value);
			Edits.Add(MakeShared<FJsonValueObject>(Edit));
		}
		if(bMolePosition)
		{
			auto Rotation=MakeShared<FJsonObject>();
			Rotation->SetStringField(TEXT("key"),TEXT("face.moleLayout.2"));
			Rotation->SetNumberField(TEXT("value"),0.);
			Edits.Add(MakeShared<FJsonValueObject>(Rotation));
		}
		Error=G->ApplyCardAction(TEXT("properties_apply"),{},
			{{TEXT("edits"),MakeShared<FJsonValueArray>(Edits)},
			 {TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!G->bIndependentCards)}});
		if(!Error.IsEmpty())G->ScreenNote(72,6.f,FColor::Orange,Error);
		return Error.IsEmpty();
	};
	auto Commit=[Write](const FString& Text,FString& Error,bool bFinal=true)
	{
		double NumberValue=0.0;
		if(!LexTryParseString(NumberValue,*Text)||!FMath::IsFinite(NumberValue)||NumberValue<0.0||NumberValue>100.0)
		{
			Error=TEXT("Expected 0–100");
			return false;
		}
		return Write(FMath::RoundToInt(NumberValue)/100.0,Error,bFinal);
	};
	Slider->PathName=Key;
	Slider->Slider->SetMinValue(0);
	Slider->Slider->SetMaxValue(100);
	Slider->Slider->SetStepSize(1);
	Slider->Slider->SetMouseUsesStep(true);
	if(auto* Slot=Slider->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
	Slider->Pull=[Draft,Held,Weak,Key,Seen=MakeShared<int32>(Owner->LivePlacedSerial)](UOKDreamControl& C)
	{
		// A position preset moved this number under the slider.
		if(const UOKCharacterController* G=Weak.Get();G&&G->LivePlacedSerial!=*Seen)
		{
			*Seen=G->LivePlacedSerial;
			if(const double* Placed=G->LivePlaced.Find(Key)){*Held=*Placed;*Draft=FMath::RoundToInt32(*Placed*100.0);}
		}
		const int32 Value=FMath::Clamp(*Draft,0,100);
		if(C.Slider->GetValue()!=Value)C.Slider->SetValue(Value);
	};
	Slider->Push=[Draft,Dragging,Commit](const FString& Value,FString& Error)
	{
		if(!Commit(Value,Error,!*Dragging))return false;
		*Draft=FMath::RoundToInt(FCString::Atof(*Value));
		return true;
	};
	Slider->Slider->GetOnMouseCaptureBeginEvent().AddWeakLambda(this,[Dragging](){*Dragging=true;});
	Slider->Slider->GetOnMouseCaptureEndEvent().AddWeakLambda(this,[Draft,Dragging,Commit,Held]()
	{
		*Dragging=false;
		FString Error;
		if(!Commit(FString::FromInt(*Draft),Error))*Draft=FMath::RoundToInt(*Held*100.0);
	});
	if(bSldTemp)FixCell(Number,RowStyle.RowValueWidth,FMargin(RowStyle.RowValueGap,0,0,0));
	else Number->SetWidth(48.f);
	Number->PathName=Key+TEXT(".value");
	Number->Input->SetText(FString::FromInt(*Draft));
	Number->Pull=[Draft,Shown=*Draft](UOKDreamControl& C) mutable
	{
		if(Shown!=*Draft){Shown=*Draft;C.Input->SetText(FString::FromInt(Shown));}
	};
	Number->Push=[Draft,Commit](const FString& Value,FString& Error)
	{
		if(!Commit(Value,Error))return false;
		*Draft=FMath::RoundToInt(FCString::Atof(*Value));
		return true;
	};
	Slider->PullNow();
	if(UOKDreamControl* Reset=MakeOwnButton(Row,OKReaderT(TEXT("reader.ctl.reset")),[Draft,Write,Default,bHasDefault]()
	{
		FString Error;
		if(bHasDefault&&Write(Default,Error))*Draft=FMath::Clamp(FMath::RoundToInt(Default*100.0),0,100);
	}))
	{
		Reset->PathName=Key+TEXT(".reset");
		if(Reset->Button)Reset->Button->SetIsEnabled(bHasDefault);
		if(bSldTemp){FixCell(Reset,RowStyle.RowResetWidth,FMargin(RowStyle.RowResetGap,0,RateInset,0));if(UDreamText* T=Reset->Label?Cast<UDreamText>(Reset->Label->GetVisual()):nullptr){T->SetAutoWrapText(false);T->SetOverflowType(EDreamUITextOverflowType::Ellipsis);T->SetBestFit(true);T->SetBestFitMinSize(8.f);}}
	}
}

FString UOKReaderScreen::TexturesSignature() const
{
	const UOKCharacterController* C=Controller.Get();
	return C?FString::Printf(TEXT("tex:%d:%d"),C->TextureGeneration,C->EditorTextures.Num()):FString();
}

// 材質貼圖：MaterialEditor 指派給材質屬性的 PNG。不是屬性頁 —— 一張貼圖是檔案不是數字 —— 所以走
// `textures`／`textures_apply`（Docs/READER_UI_APPEARANCE_API.md §11），每一列自己帶五個身分欄位；
// 這一頁永遠不記「第 N 列」，因為清單的順序是每張卡自己的事。列是非同步讀回來的，所以重建判準帶讀取世代。
void UOKReaderScreen::BuildMakerMaterialPage(UDreamWidget* Page,const FString& Scope)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!G->Entries.IsValidIndex(G->SelectedIndex))return;
	const TWeakObjectPtr<UOKCharacterController> Weak(G);
	auto Label=[this](UDreamWidget* Host,const FString& Text)
	{
		if(UOKDreamControl* C=MakeControl(TEXT("Label"),Host)){C->FixedText=Text;C->SetText(Text);}
	};
	const bool bCurrent=G->MaterialCatalogCard==G->Entries[G->SelectedIndex].Path&&G->MaterialCatalogOutfit==G->OutfitIndex;
	if(!bCurrent||G->bMaterialCatalogBusy)
	{
		Label(Page,OKReaderT(TEXT("reader.material.loading")));
		if(!G->bMaterialCatalogBusy)G->LoadMaterialCatalog();
		return;
	}
	const TArray<TSharedPtr<FJsonValue>>* Materials=nullptr;
	if(!G->EditorMaterialCatalog||!G->EditorMaterialCatalog->TryGetArrayField(TEXT("materials"),Materials))
	{
		MakeOwnButton(Page,OKReaderT(TEXT("reader.eyeover.reread")),[Weak](){if(Weak.IsValid()){Weak->MaterialCatalogCard.Reset();Weak->LoadMaterialCatalog();}});
		return;
	}
	TArray<TSharedPtr<FJsonObject>> Rows;
	TArray<FString> Names;
	TArray<FString> Keys;
	TArray<FText> Options;
	FString AreaFilter=Scope,Detail;
	Scope.Split(TEXT("/"),&AreaFilter,&Detail);
	TArray<FString> RendererFilters;
	if(AreaFilter==TEXT("face"))Detail.ParseIntoArray(RendererFilters,TEXT(","),true);
	const int32 Selection=G->SelectedIndex;	// not the path: an edit shown in place gives the same card a new one
	const int32 Outfit=G->OutfitIndex;
	auto Submit=[Weak,Selection,Outfit](TSharedPtr<FJsonObject> Edit)
	{
		if(!Weak.IsValid()||Weak->OutfitIndex!=Outfit||!Weak->Entries.IsValidIndex(Weak->SelectedIndex)||Weak->SelectedIndex!=Selection)return;
		const FString Error=Weak->ApplyMaterialEdit(Edit);
		if(!Error.IsEmpty())Weak->ScreenNote(72,6.f,FColor::Orange,Error);
	};
	if(const TArray<TSharedPtr<FJsonValue>>* Disabled=nullptr;G->EditorMaterialCatalog->TryGetArrayField(TEXT("hidden_renderers"),Disabled))
	{
		for(const auto& Value:*Disabled)
		{
			const auto Edit=Value->AsObject();
			if(!Edit)continue;
			const int32 Object=Edit->GetIntegerField(TEXT("object"));
			const int32 Slot=Edit->GetIntegerField(TEXT("slot"));
			const FString Renderer=Edit->GetStringField(TEXT("property"));
			const bool bVisible=(Object==4&&(AreaFilter==TEXT("all")||
				RendererFilters.ContainsByPredicate([&](const FString& Token){return Renderer.Contains(Token);})))||
				(Object==1&&AreaFilter==TEXT("clothes"))||(Object==2&&AreaFilter==TEXT("accessory"))||
				(Object==3&&AreaFilter==TEXT("hair"));
			if(!bVisible||(Object!=4&&!Detail.IsEmpty()&&Slot!=FCString::Atoi(*Detail)))continue;
			UDreamWidget* Row=MakeWrapPanel(Page,4.f);
			Label(Row,Object==4?Renderer:FString::Printf(TEXT("%d · %s"),Slot+1,*Renderer));
			if(UOKDreamControl* Reset=MakeOwnButton(Row,OKReaderT(TEXT("reader.ctl.reset")),[Submit,Edit](){Submit(Edit);}))
				Reset->PathName=TEXT("material.renderer.reset.")+Renderer;
		}
	}
	for(const auto& Value:*Materials)
	{
		const auto Row=Value->AsObject();
		if(!Row)continue;
		const FString Area=Row->GetStringField(TEXT("scope"));
		if(AreaFilter==TEXT("all")?Area!=TEXT("body")&&Area!=TEXT("face"):Area!=AreaFilter)continue;
		const FString Name=Row->GetStringField(TEXT("name"));
		const int32 Slot=Row->GetIntegerField(TEXT("slot"));
		const int32 Object=Row->GetIntegerField(TEXT("object"));
		if(!RendererFilters.IsEmpty())
		{
			TArray<FString> Renderers;
			Row->TryGetStringArrayField(TEXT("renderers"),Renderers);
			if(!RendererFilters.ContainsByPredicate([&](const FString& Token)
			{
				return Name.Contains(Token)||Renderers.ContainsByPredicate([&](const FString& Renderer){return Renderer.Contains(Token);});
			}))continue;
		}
		else if(!Detail.IsEmpty()&&Slot!=FCString::Atoi(*Detail))continue;
		const FString Shown=Object==4?Name:FString::Printf(TEXT("%d · %s"),Slot+1,*Name);
		Keys.Add(FString::Printf(TEXT("%s/%d/%d/%s"),*Area,Object,Slot,*Name));
		Rows.Add(Row);Names.Add(Shown);Options.Add(FText::FromString(Shown));
	}
	if(Rows.IsEmpty()){Label(Page,OKReaderT(TEXT("reader.material.empty")));return;}
	int32 Index=Keys.IndexOfByKey(MakerMaterialName);
	if(Index==INDEX_NONE){Index=0;MakerMaterialName=Keys[0];}
	if(UOKDreamControl* Choice=MakeControl(TEXT("Choice"),Page);Choice&&Choice->Choice)
	{
		Choice->PathName=TEXT("material.active");Choice->BoundOptions=Names;Choice->Choice->SetOptions(Options);
		Choice->Choice->SetSelectedIndex(Index);
		Choice->Push=[this,Keys](const FString& Value,FString& Error)
		{
			const int32 New=FCString::Atoi(*Value);
			if(!Keys.IsValidIndex(New)){Error=TEXT("Unknown material");return false;}
			MakerMaterialName=Keys[New];return true;
		};
	}
	const auto Material=Rows[Index];
	if(Material->GetBoolField(TEXT("shared"))){Label(Page,OKReaderT(TEXT("reader.material.shared")));return;}
	auto Identity=MakeShared<FJsonObject>();
	Identity->SetStringField(TEXT("material"),Material->GetStringField(TEXT("name")));
	for(const TCHAR* Key:{TEXT("object"),TEXT("coordinate"),TEXT("slot")})Identity->SetNumberField(Key,Material->GetNumberField(Key));
	UDreamWidget* ClipboardRow=MakeWrapPanel(Page,4.f);
	if(auto* Copy=MakeOwnButton(ClipboardRow,OKReaderT(TEXT("reader.material.copy_edits")),[this,Weak,Selection,Outfit,Identity]()
	{
		if(bMakerMaterialClipboardBusy||!Weak.IsValid()||Weak->OutfitIndex!=Outfit||!Weak->Entries.IsValidIndex(Weak->SelectedIndex)||Weak->SelectedIndex!=Selection)return;
		const FString Card=Weak->Entries[Weak->SelectedIndex].Path;
		bMakerMaterialClipboardBusy=true;
		auto Request=MakeShared<FJsonObject>();
		Request->SetStringField(TEXT("action"),TEXT("material_ui_copy"));
		Request->SetStringField(TEXT("card"),Card);
		Request->SetNumberField(TEXT("outfit"),Outfit);
		Request->SetObjectField(TEXT("material"),Identity);
		const TWeakObjectPtr<UOKReaderScreen> Screen(this);
		Weak->RunAppearanceRequest(Request,[Screen](UOKCharacterController* Owner,TSharedPtr<FJsonObject> Result,const FString& Error)
		{
			if(!Screen.IsValid())return;
			Screen->bMakerMaterialClipboardBusy=false;
			++Owner->TextureGeneration;
			if(!Result){Owner->ScreenNote(72,6.f,FColor::Orange,Error);return;}
			Screen->MakerMaterialClipboard=Result->GetStringField(TEXT("clipboard"));
			const FString Message=OKReaderT(Screen->MakerMaterialClipboard.IsEmpty()?
				TEXT("reader.material.no_edits"):TEXT("reader.material.edits_copied"));
			Owner->ScreenNote(72,4.f,FColor::White,Message);
		});
	}))Copy->PathName=TEXT("material.edits.copy");
	if(auto* Paste=MakeOwnButton(ClipboardRow,OKReaderT(TEXT("reader.material.paste_edits")),[this,Identity,Submit,Material]()
	{
		if(MakerMaterialClipboard.IsEmpty()||bMakerMaterialClipboardBusy)return;
		auto Edit=MakeShared<FJsonObject>(*Identity);
		Edit->SetStringField(TEXT("kind"),TEXT("paste_edits"));
		Edit->SetStringField(TEXT("property"),TEXT("paste_edits"));
		Edit->SetStringField(TEXT("clipboard"),MakerMaterialClipboard);
		Edit->SetArrayField(TEXT("target_fields"),Material->GetArrayField(TEXT("fields")));
		Submit(Edit);
	}))
	{
		Paste->PathName=TEXT("material.edits.paste");
		if(Paste->Button)Paste->Button->SetIsEnabled(!MakerMaterialClipboard.IsEmpty()&&!bMakerMaterialClipboardBusy);
	}
	for(const auto& Value:Material->GetArrayField(TEXT("fields")))
	{
		const auto Field=Value->AsObject();
		const FString Kind=Field->GetStringField(TEXT("kind")),Property=Field->GetStringField(TEXT("property"));
		if(Kind==TEXT("category")){Label(Page,Property);continue;}
		const int32 RendererMode=Kind==TEXT("renderer_state")?Field->GetIntegerField(TEXT("renderer_property")):0;
		if(RendererMode==4&&OKReaderUi::Active().Name!=TEXT("kks"))continue;
		const auto Current=Field->TryGetField(TEXT("value"));
		if(Kind==TEXT("float")||Kind==TEXT("color"))G->NoteMaterialBase(Material->GetStringField(TEXT("name")),Field);
		auto Drag=[Field,Material,Weak](const TSharedPtr<FJsonValue>& New)
		{
			if(!Weak.IsValid())return;
			auto Edit=MakeShared<FJsonObject>(*Field);Edit->SetStringField(TEXT("material"),Material->GetStringField(TEXT("name")));
			for(const TCHAR* Key:{TEXT("object"),TEXT("coordinate"),TEXT("slot")})Edit->SetNumberField(Key,Material->GetNumberField(Key));
			Edit->SetField(TEXT("value"),New);Weak->DragMaterialEdit(Edit);
		};
		auto Send=[Submit,Field,Material,Weak](const TSharedPtr<FJsonValue>& New,bool bReset)
		{
			auto Edit=MakeShared<FJsonObject>(*Field);Edit->SetStringField(TEXT("material"),Material->GetStringField(TEXT("name")));
			for(const TCHAR* Key:{TEXT("object"),TEXT("coordinate"),TEXT("slot")})Edit->SetNumberField(Key,Material->GetNumberField(Key));
			if(!bReset&&Field->GetStringField(TEXT("kind"))==TEXT("rename")&&Weak.IsValid()&&Weak->EditorMaterialCatalog)
			{
				const FString Name=New->AsString();
				const auto& All=Weak->EditorMaterialCatalog->GetArrayField(TEXT("materials"));
				if(All.ContainsByPredicate([&](const TSharedPtr<FJsonValue>& Row)
				{
					const auto Other=Row->AsObject();
					return Other&&Other!=Material
						&&Other->GetIntegerField(TEXT("object"))==Edit->GetIntegerField(TEXT("object"))
						&&Other->GetIntegerField(TEXT("coordinate"))==Edit->GetIntegerField(TEXT("coordinate"))
						&&Other->GetIntegerField(TEXT("slot"))==Edit->GetIntegerField(TEXT("slot"))
						&&Other->GetStringField(TEXT("name")).Equals(Name,ESearchCase::IgnoreCase);
				}))
				{
					Weak->ScreenNote(72,6.f,FColor::Orange,OKReaderT(TEXT("reader.material.name_exists")));
					return;
				}
			}
			if(bReset){Edit->SetBoolField(TEXT("reset"),true);if(Field->GetStringField(TEXT("kind"))==TEXT("texture"))Edit->SetBoolField(TEXT("clear"),true);}
			else if(Field->GetStringField(TEXT("kind"))==TEXT("texture"))Edit->SetStringField(TEXT("png"),New->AsString());
			else Edit->SetField(TEXT("value"),New);
			Submit(Edit);
		};
		UDreamWidget* Row=MakeWrapPanel(Page,4.f);
		if(Kind==TEXT("copy"))
		{
			const bool bRemove=Current->AsBool();
			const FString Caption=OKReaderT(bRemove?TEXT("reader.material.copy_remove"):TEXT("reader.material.copy_add"));
			if(auto* Button=MakeOwnButton(Row,Caption,[Send,bRemove](){Send(MakeShared<FJsonValueBoolean>(true),bRemove);}))
				Button->PathName=bRemove?TEXT("material.copy.remove"):TEXT("material.copy.add");
		}
		else if(Kind==TEXT("keyword"))
		{
			const FString Path=TEXT("material.keyword.")+Property;
			if(auto* Toggle=MakeOwnToggle(Row,TEXT("_")+Property,Current->AsBool(),[Send](bool bOn){Send(MakeShared<FJsonValueBoolean>(bOn),false);}))
				Toggle->PathName=Path;
			if(auto* Reset=MakeOwnButton(Row,OKReaderT(TEXT("reader.ctl.reset")),[Send](){Send(nullptr,true);}))
				Reset->PathName=Path+TEXT(".reset");
		}
		else if(Kind==TEXT("renderer"))
		{
			MakeOwnToggle(Row,Property,Current->AsBool(),[Send](bool bOn){Send(MakeShared<FJsonValueBoolean>(bOn),false);});
			MakeOwnButton(Row,OKReaderT(TEXT("reader.ctl.reset")),[Send](){Send(nullptr,true);});
		}
		else if(RendererMode!=0)
		{
			const FString Caption=Property+TEXT(" · ")+OKReaderT(FString::Printf(TEXT("reader.material.renderer_%d"),RendererMode));
			const FString Path=FString::Printf(TEXT("material.renderer_state.%s.%d"),*Property,RendererMode);
			if(RendererMode==1)
			{
				Label(Row,Caption);
				if(UOKDreamControl* Choice=MakeControl(TEXT("Choice"),Row);Choice&&Choice->Choice)
				{
					TArray<FText> ShadowOptions;
					for(const TCHAR* Id:{TEXT("reader.material.shadow_off"),TEXT("reader.material.shadow_on"),
						TEXT("reader.material.shadow_two_sided"),TEXT("reader.material.shadow_only")})
					{
						const FString Text=OKReaderT(Id);
						Choice->BoundOptions.Add(Text);
						ShadowOptions.Add(FText::FromString(Text));
					}
					Choice->PathName=Path;
					Choice->Choice->SetOptions(ShadowOptions);
					Choice->Choice->SetSelectedIndex(FMath::Clamp(FMath::RoundToInt(Current->AsNumber()),0,3));
					Choice->Push=[Send](const FString& Text,FString& Error)
					{
						int32 Index;
						if(!LexTryParseString(Index,*Text)||Index<0||Index>3){Error=TEXT("Unknown shadow mode");return false;}
						Send(MakeShared<FJsonValueNumber>(Index),false);
						return true;
					};
				}
			}
			else if(UOKDreamControl* Toggle=MakeOwnToggle(Row,Caption,Current->AsNumber()!=0,[Send](bool bOn)
			{
				Send(MakeShared<FJsonValueNumber>(bOn?1:0),false);
			}))Toggle->PathName=Path;
			if(UOKDreamControl* Reset=MakeOwnButton(Row,OKReaderT(TEXT("reader.ctl.reset")),[Send](){Send(nullptr,true);}))
				Reset->PathName=Path+TEXT(".reset");
		}
		else
		{
			FString Caption=Kind==TEXT("shader")?OKReaderT(TEXT("reader.material.shader")):Kind==TEXT("queue")?OKReaderT(TEXT("reader.material.queue")):Property;
			if(Kind==TEXT("rename"))Caption=OKReaderT(TEXT("reader.material.rename"))+TEXT(" · ")+Property;
			Label(Row,Caption);
			if(Kind==TEXT("texture"))
			{
				MakeOwnButton(Row,OKReaderT(TEXT("reader.textures.assign")),[this,Send]()
				{
					const FString Path=PickFile(OKReaderT(TEXT("reader.textures.pick_title")),TexturePath);
					if(!Path.IsEmpty())Send(MakeShared<FJsonValueString>(Path),false);
				});
			}
			else
			{
				const auto Held=MakeShared<FString>();
				if(Kind==TEXT("shader")||Kind==TEXT("rename"))*Held=Current->AsString();
				else if(Kind==TEXT("color"))
				{
					TArray<FString> Channels;for(const auto& Item:Current->AsArray())Channels.Add(FString::SanitizeFloat(Item->AsNumber()));
					*Held=FString::Join(Channels,TEXT(","));
				}
				else *Held=FString::SanitizeFloat(Current->AsNumber());
				const TArray<TSharedPtr<FJsonValue>>* Range=nullptr;
				if(Kind==TEXT("float")&&Field->TryGetArrayField(TEXT("range"),Range)&&Range->Num()==2)
				{
					const double Min=(*Range)[0]->AsNumber(),Max=(*Range)[1]->AsNumber();
					if(auto* Slider=MakeControl(TEXT("Slider"),Row);Slider&&Slider->Slider)
					{
						Slider->PathName=TEXT("material.float.")+Property+TEXT(".slider");
						Slider->Slider->SetMinValue(Min);Slider->Slider->SetMaxValue(Max);
						if(auto* Slot=Slider->GetPanelSlot())Slot->SetMinDesiredSize(FVector2D(108.f,0.f));
						const auto Dragging=MakeShared<bool>(false);
						Slider->Slider->GetOnMouseCaptureBeginEvent().AddWeakLambda(this,[Dragging](){*Dragging=true;});
						Slider->Slider->GetOnMouseCaptureEndEvent().AddWeakLambda(this,[Dragging,Held,Send]()
						{
							*Dragging=false;Send(MakeShared<FJsonValueNumber>(FCString::Atod(**Held)),false);
						});
						Slider->Pull=[Held,Min,Max](UOKDreamControl& Self)
						{
							const double Value=FMath::Clamp(FCString::Atod(**Held),Min,Max);
							if(!FMath::IsNearlyEqual(Self.Slider->GetValue(),Value,1.e-5))Self.Slider->SetValue(Value);
						};
						Slider->Push=[Held,Dragging,Send,Drag,Min,Max](const FString& Text,FString& Error)
						{
							double Value;
							if(!LexTryParseString(Value,*Text)||!FMath::IsFinite(Value)||Value<Min||Value>Max)
							{Error=OKReaderT(TEXT("reader.material.invalid_value"));return false;}
							*Held=FString::SanitizeFloat(Value);
							if(*Dragging)Drag(MakeShared<FJsonValueNumber>(Value));else Send(MakeShared<FJsonValueNumber>(Value),false);
							return true;
						};
					}
				}
				const auto ReadColor=[Held]()->TOptional<FLinearColor>
				{
					TArray<FString> Channels;Held->ParseIntoArray(Channels,TEXT(","),false);
					if(Channels.Num()!=4)return {};
					for(FString& Text:Channels){Text.TrimStartAndEndInline();if(!Text.IsNumeric())return {};}
					return FLinearColor(FCString::Atof(*Channels[0]),FCString::Atof(*Channels[1]),FCString::Atof(*Channels[2]),FCString::Atof(*Channels[3]));
				};
				if(UOKDreamControl* Input=MakeControl(Kind==TEXT("color")?TEXT("Color"):TEXT("Input"),Row);Input&&Input->Input)
				{
					Input->PathName=TEXT("material.")+Kind+TEXT(".")+Property;
					Input->Input->SetText(*Held);
					Input->Input->GetOnTextChangedEvent().AddWeakLambda(this,[Held](const FString& Text){*Held=Text.TrimStartAndEnd();});
					Input->Push=[Held](const FString& Text,FString&){*Held=Text.TrimStartAndEnd();return true;};
					Input->Pull=[Held,ReadColor](UOKDreamControl& Self)
					{
						if(Self.Input->GetText()!=*Held)Self.Input->SetText(*Held);
						if(auto* Rect=Self.Swatch?Cast<UDreamRectBlock>(Self.Swatch->GetVisual()):nullptr)
						{
							Rect->SetEnableBodyGradient(false);
							Rect->SetBodyColor(ReadColor().Get(FLinearColor::Transparent).ToFColor(true));
						}
					};
				}
				if(auto* Apply=MakeOwnButton(Row,OKReaderT(TEXT("reader.material.apply")),[Kind,Held,Send,Weak]()
				{
					if(Kind==TEXT("shader")||Kind==TEXT("rename")){Send(MakeShared<FJsonValueString>(*Held),false);return;}
					if(Kind==TEXT("color"))
					{
						TArray<FString> Channels;Held->ParseIntoArray(Channels,TEXT(","),false);
						TArray<TSharedPtr<FJsonValue>> Values;
						for(const FString& Part:Channels)if(Part.TrimStartAndEnd().IsNumeric())Values.Add(MakeShared<FJsonValueNumber>(FCString::Atod(*Part)));
						if(Channels.Num()==4&&Values.Num()==4){Send(MakeShared<FJsonValueArray>(Values),false);return;}
					}
					else if(Held->IsNumeric()){Send(MakeShared<FJsonValueNumber>(FCString::Atod(**Held)),false);return;}
					if(Weak.IsValid())Weak->ScreenNote(72,6.f,FColor::Orange,OKReaderT(TEXT("reader.material.invalid_value")));
				});Apply&&Kind==TEXT("rename"))Apply->PathName=TEXT("material.rename.")+Property+TEXT(".apply");
				if(Kind==TEXT("color"))
				{
					UDreamWidget* Palette=MakePanel(Page,false,3.f);
					if(Palette)
					{
						Palette->SetShown(false);
						const TWeakObjectPtr<UDreamWidget> WeakPalette(Palette);
						MakeOwnButton(Row,OKReaderT(TEXT("reader.material.palette")),[WeakPalette]()
						{
							if(WeakPalette.IsValid())WeakPalette->SetShown(!WeakPalette->GetShown());
						});
						const TCHAR* Ids[]={TEXT("reader.props.hue"),TEXT("reader.props.saturation"),TEXT("reader.props.value")};
						for(int32 Channel=0;Channel<3;++Channel)
						{
							UDreamWidget* Line=MakePanel(Palette,true,4.f);Label(Line,OKReaderT(Ids[Channel]));
							UOKDreamControl* Slider=MakeControl(TEXT("Slider"),Line);
							if(!Slider||!Slider->Slider)continue;
							Slider->PathName=Property+TEXT(".")+Ids[Channel];
							Slider->Slider->SetMinValue(0.f);Slider->Slider->SetMaxValue(1.f);
							if(auto* Slot=Slider->GetPanelSlot())Slot->SetSizeRule(EDreamPanelSizeRule::Fill);
							Slider->Pull=[ReadColor,Channel](UOKDreamControl& Self)
							{
								const auto Hsv=ReadColor().Get(FLinearColor::Black).LinearRGBToHSV();
								const float Value=FMath::Clamp(Channel==0?Hsv.R/360.f:Channel==1?Hsv.G:Hsv.B,0.f,1.f);
								if(!FMath::IsNearlyEqual(Self.Slider->GetValue(),Value,1.e-5f))Self.Slider->SetValue(Value);
							};
							// Let go, the colour is applied, as every other slider's value is.
							const auto Dragging=MakeShared<bool>(false);const auto Before=MakeShared<FString>();
							const auto Values=[Held]()
							{
								TArray<FString> Channels;Held->ParseIntoArray(Channels,TEXT(","),false);
								TArray<TSharedPtr<FJsonValue>> All;for(const FString& One:Channels)All.Add(MakeShared<FJsonValueNumber>(FCString::Atod(*One)));
								return MakeShared<FJsonValueArray>(All);
							};
							Slider->Slider->GetOnMouseCaptureBeginEvent().AddWeakLambda(this,[Dragging,Before,Held](){*Dragging=true;*Before=*Held;});
							Slider->Slider->GetOnMouseCaptureEndEvent().AddWeakLambda(this,[Dragging,Before,Held,Values,Send,Weak](){*Dragging=false;if(*Held!=*Before)Send(Values(),false);else if(Weak.IsValid())Weak->MaterialDragging.Reset();});
							Slider->Push=[ReadColor,Held,Channel,Dragging,Values,Drag](const FString& Text,FString& Error)
							{
								const auto Color=ReadColor();if(!Color.IsSet()){Error=TEXT("Invalid colour");return false;}
								auto Hsv=Color->LinearRGBToHSV();const float V=FCString::Atof(*Text);
								if(Channel==0)Hsv.R=V*360.f;else if(Channel==1)Hsv.G=V;else Hsv.B=V;
								const auto Rgb=Hsv.HSVToLinearRGB();
								*Held=FString::Printf(TEXT("%.9g,%.9g,%.9g,%.9g"),Rgb.R,Rgb.G,Rgb.B,Color->A);
								if(*Dragging)Drag(Values());
								return true;
							};
							Slider->PullNow();
						}
					}
				}
			}
		}
		if(Kind!=TEXT("copy")&&Kind!=TEXT("keyword")&&Kind!=TEXT("renderer")&&RendererMode==0
			&&(Kind!=TEXT("rename")||Field->GetBoolField(TEXT("renamed"))))
			if(auto* Reset=MakeOwnButton(Row,OKReaderT(TEXT("reader.acc.reset")),[Send](){Send(nullptr,true);});Reset&&Kind==TEXT("rename"))
				Reset->PathName=TEXT("material.rename.")+Property+TEXT(".reset");
	}
}

void UOKReaderScreen::BuildTexturesPage(UDreamWidget* Into,const FString& CharacterScope)
{
	TWeakObjectPtr<UOKCharacterController> Weak(Controller);
	auto Label=[this](UDreamWidget* Host,const FString& Text)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Host);
		if(C){C->FixedText=Text;C->SetText(Text);if(UDreamPanelSlot* Slot=C->GetPanelSlot())Slot->SetMaxDesiredSize(FVector2D::ZeroVector);}
	};
	if(!Weak.IsValid())return;
	Label(Into,Weak->TextureNote.IsEmpty()?OKReaderT(TEXT("reader.textures.hint")):Weak->TextureNote);
	// One path field for the whole page: 指派 sends it with the row's identity. Kept on the screen, so the
	// rebuild that follows a read does not clear what was typed.
	UOKDreamControl* Input=MakeControl(TEXT("Input"),Into);
	if(Input&&Input->Input)
	{
		Input->Input->SetText(TexturePath);
		Input->Input->SetPlaceholder(FText::FromString(OKReaderT(TEXT("reader.textures.path_placeholder"))));
		Input->Input->GetOnTextChangedEvent().AddWeakLambda(this,[this](const FString& Typed){TexturePath=Typed.TrimStartAndEnd();});
		Input->Input->GetOnTextCommittedEvent().AddWeakLambda(this,[this](const FString& Typed){TexturePath=Typed.TrimStartAndEnd();});
	}
	TWeakObjectPtr<UOKDreamControl> WeakInput(Input);
	MakeOwnButton(Into,OKReaderT(TEXT("reader.textures.pick")),[this,WeakInput]()
	{
		const FString Chosen=PickFile(OKReaderT(TEXT("reader.textures.pick_title")),TexturePath);
		UE_LOG(LogTemp,Display,TEXT("ok.ReaderScreen: texture dialog %s%s"),Chosen.IsEmpty()?TEXT("cancelled"):TEXT("picked "),*Chosen);
		if(Chosen.IsEmpty())return;
		TexturePath=Chosen;if(WeakInput.IsValid()&&WeakInput->Input)WeakInput->Input->SetText(Chosen);
	});
	// A row's identity: the five fields, sent back exactly as they were read. The page never remembers
	// "row N" -- the list's order is each card's own fact.
	auto Ident=[](const TSharedPtr<FJsonObject>& Row)
	{
		auto C=MakeShared<FJsonObject>();
		for(const TCHAR* Field:{TEXT("object"),TEXT("coordinate"),TEXT("slot")})C->SetNumberField(Field,Row->GetNumberField(Field));
		for(const TCHAR* Field:{TEXT("material"),TEXT("property")})C->SetStringField(Field,Row->GetStringField(Field));
		return C;
	};
	// Every button here goes through the same write as the CLI and the MCP
	// (UOKCharacterController::ApplyTextureChanges -> ok-extract `textures_apply`). A second write path
	// for the UI would drift from it, and the drift would show up as "the button does something else".
	auto Send=[Weak](TSharedRef<FJsonObject> Change)
	{
		if(!Weak.IsValid())return;
		const FString Refused=Weak->ApplyTextureChanges({MakeShared<FJsonValueObject>(Change)});
		if(!Refused.IsEmpty())Weak->ScreenNote(72,6.f,FColor::Orange,Refused);
	};
	// One number field. The typed text lives in a shared string, so the four of a row can be read together
	// when the button is pressed.
	auto Number=[this](UDreamWidget* Host,const FString& Hint,TSharedRef<FString> Held)
	{
		UOKDreamControl* C=MakeControl(TEXT("Input"),Host);
		if(C&&C->Input)
		{
			C->Input->SetText(*Held);C->Input->SetPlaceholder(FText::FromString(Hint));
			C->Input->GetOnTextChangedEvent().AddWeakLambda(this,[Held](const FString& T){*Held=T.TrimStartAndEnd();});
			C->Input->GetOnTextCommittedEvent().AddWeakLambda(this,[Held](const FString& T){*Held=T.TrimStartAndEnd();});
		}
		if(C)C->SetWidth(72);
		return C;
	};
	int32 Shown=0;
	if(!CharacterScope.IsEmpty())Weak->bPlainWanted=true;
	for(const TSharedPtr<FJsonObject>& Row:Weak->EditorTextures)
	{
		const FString Kind=Row->GetStringField(TEXT("kind")),Material=Row->GetStringField(TEXT("material")),Property=Row->GetStringField(TEXT("property"));
		if(!CharacterScope.IsEmpty()&&(Row->GetIntegerField(TEXT("object"))!=4||
			(CharacterScope!=TEXT("all")&&!Material.Contains(CharacterScope,ESearchCase::IgnoreCase))))continue;
		++Shown;
		FString Size;const TArray<TSharedPtr<FJsonValue>>* Wh=nullptr;
		if(Row->TryGetArrayField(TEXT("size"),Wh)&&Wh->Num()==2)
			Size=FString::Printf(TEXT("%d×%d, %.0f KB"),int32((*Wh)[0]->AsNumber()),int32((*Wh)[1]->AsNumber()),Row->GetNumberField(TEXT("bytes"))/1024.);
		else Size=OKReaderT(TEXT("reader.textures.none"));
		Label(Into,OKReaderMsg(TEXT("reader.textures.row"),OKReaderArgs(TEXT("kind"),Kind,TEXT("slot"),FString::FromInt(int32(Row->GetNumberField(TEXT("slot")))),TEXT("material"),Material,TEXT("property"),Property,TEXT("size"),Size)));
		UDreamWidget* Buttons=MakePanel(Into,true,6.f);
		MakeOwnButton(Buttons,OKReaderT(TEXT("reader.textures.assign")),[this,Send,Ident,Row]()
		{
			if(TexturePath.IsEmpty()){if(UOKCharacterController* C=Controller.Get())C->ScreenNote(72,6.f,FColor::Orange,OKReaderT(TEXT("reader.textures.pick_first")));return;}
			auto Change=Ident(Row);Change->SetStringField(TEXT("png"),TexturePath);Send(Change);
		});
		// 清除 is the original's RemoveMaterialTexture: the row keeps its offset and scale if it has any,
		// and the card's texture dictionary drops whatever nothing points at any more.
		MakeOwnButton(Buttons,OKReaderT(TEXT("reader.textures.clear")),[Send,Ident,Row](){auto C=Ident(Row);C->SetBoolField(TEXT("clear"),true);Send(C);});
		// 偏移與縮放（原作的 SetMaterialTextureOffset／Scale 與它們的 Remove）。四個欄位先填這一列現在的值；
		// 兩個都清空＝移除那一筆，這就是原作「還原」那一步。卡上整張都沒有過偏移／縮放也寫得進去：
		// 形狀的權威是原作的 `Vector2Formatter`（兩個 float32 的定長陣列），不是這張卡有沒有樣本。
		UDreamWidget* Vectors=MakePanel(Into,true,6.f);
		TArray<TSharedRef<FString>> Held;for(int32 I=0;I<4;++I)Held.Add(MakeShared<FString>());
		for(int32 Pair=0;Pair<2;++Pair)
		{
			const TArray<TSharedPtr<FJsonValue>>* Cur=nullptr;
			if(Row->TryGetArrayField(Pair==0?TEXT("offset"):TEXT("scale"),Cur)&&Cur->Num()==2)
				for(int32 I=0;I<2;++I)*Held[Pair*2+I]=FString::SanitizeFloat((*Cur)[I]->AsNumber());
			Label(Vectors,OKReaderT(Pair==0?TEXT("reader.textures.offset"):TEXT("reader.textures.scale")));
			Number(Vectors,TEXT("x"),Held[Pair*2]);Number(Vectors,TEXT("y"),Held[Pair*2+1]);
		}
		MakeOwnButton(Vectors,OKReaderT(TEXT("reader.textures.apply_offset_scale")),[Weak,Send,Ident,Row,Held]()
		{
			auto C=Ident(Row);
			for(int32 Pair=0;Pair<2;++Pair)
			{
				const FString& X=*Held[Pair*2];const FString& Y=*Held[Pair*2+1];
				const TCHAR* Name=Pair==0?TEXT("offset"):TEXT("scale");
				if(X.IsEmpty()&&Y.IsEmpty()){C->SetField(Name,MakeShared<FJsonValueNull>());continue;}
				// 一格填了一格沒填，或填了不是數字：寧可整批不送，也不要默默當成 0 寫進卡裡
				// （默默當成 0 正是「介面照常回應，所以沒人去查」那一族）。
				if(!X.IsNumeric()||!Y.IsNumeric())
				{
					if(Weak.IsValid())Weak->ScreenNote(72,6.f,FColor::Orange,
						OKReaderMsg(TEXT("reader.textures.needs_two_numbers"),OKReaderArgs(TEXT("field"),OKReaderT(Pair==0?TEXT("reader.textures.offset"):TEXT("reader.textures.scale")))));
					return;
				}
				C->SetArrayField(Name,{MakeShared<FJsonValueNumber>(FCString::Atod(*X)),MakeShared<FJsonValueNumber>(FCString::Atod(*Y))});
			}
			Send(C);
		});
	}
	if(!CharacterScope.IsEmpty()&&Shown==0&&!Weak->bTextureBusy)Label(Into,OKReaderT(TEXT("reader.textures.no_saved_scope")));
}
