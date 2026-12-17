// 原作編輯器那幾頁自己的按鈕與開關，從 OKReaderScreen.cpp 的手寫 BuildCategories 搬出來，兩條建頁的路共用。
//
// 為什麼要搬：讀卡器有兩條建頁的路 —— `Config/ReaderEditor/pages.json`（**預設**）與手寫的
// `BuildCategories`（讀不到檔才用的備援）。2026-11-19 `a1377c52b` 把原作的那幾頁（目／瞳、頭髮四槽＋共通、
// 材質貼圖）與它們的按鈕加在**手寫那一條**，提交訊息自己寫著「整合后手写这段变备援，pages.json 要同样切」，
// 而那一步沒有人做 ⇒ 實際跑的畫面上，左右眼複製、四個髮色開關、五顆髮色按鈕、材質貼圖整頁，**一個都沒有**
// （2026-12-18 查出來）。現在兩條路都呼叫這裡的同一份，就不會再有一條路上有、另一條沒有。
// 守門：`Tools/tests/test_reader_builtin_pages_described.lua`（手寫那條有的頁，兩份頁面檔要描述得出來）。
#include "OKReaderScreen.h"
#include "OKReaderText.h"
#include "Dom/JsonObject.h"
#include "OKCharacterController.h"
#include "Core/Components/DreamWidget.h"
#include "Core/Components/DreamPanelSlot.h"
#include "Controls/DreamTextInput.h"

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
			const FString Refused=Weak->ApplyPropertyOps({MakeShared<FJsonValueObject>(Entry)});
			if(!Refused.IsEmpty())Weak->ScreenNote(71,6.f,FColor::Orange,Refused);
		});
	};
	Copy(Page,OKReaderT(TEXT("reader.pupil.copy_left_to_right")),0);
	Copy(Page,OKReaderT(TEXT("reader.pupil.copy_right_to_left")),1);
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
	OpButton(Page,OKReaderT(TEXT("reader.hair.reset_gloss")),TEXT("hair_reset_gloss"));
	OpButton(Page,OKReaderT(TEXT("reader.hair.to_eyebrow_underhair")),TEXT("hair_color_to_eyebrow_and_underhair"));
	OpButton(Page,OKReaderT(TEXT("reader.hair.from_eyebrow")),TEXT("hair_from_eyebrow"));
	OpButton(Page,OKReaderT(TEXT("reader.hair.from_underhair")),TEXT("hair_from_underhair"));
}

void UOKReaderScreen::TexturesEnter()
{
	if(UOKCharacterController* C=Controller.Get())C->LoadTextureRows();
}

FString UOKReaderScreen::TexturesSignature() const
{
	const UOKCharacterController* C=Controller.Get();
	return C?FString::Printf(TEXT("tex:%d:%d"),C->TextureGeneration,C->EditorTextures.Num()):FString();
}

// 材質貼圖：MaterialEditor 指派給材質屬性的 PNG。不是屬性頁 —— 一張貼圖是檔案不是數字 —— 所以走
// `textures`／`textures_apply`（Docs/READER_UI_APPEARANCE_API.md §11），每一列自己帶五個身分欄位；
// 這一頁永遠不記「第 N 列」，因為清單的順序是每張卡自己的事。列是非同步讀回來的，所以重建判準帶讀取世代。
void UOKReaderScreen::BuildTexturesPage(UDreamWidget* Into)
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
	for(const TSharedPtr<FJsonObject>& Row:Weak->EditorTextures)
	{
		const FString Kind=Row->GetStringField(TEXT("kind")),Material=Row->GetStringField(TEXT("material")),Property=Row->GetStringField(TEXT("property"));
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
}
