#include "OKReaderScreen.h"

#include "OKCharacterController.h"
#include "OKReaderAccessoryOps.h"
#include "OKReaderMods.h"
#include "OKReaderText.h"
#include "OKReaderUi.h"
#include "KKGameRoot.h"
#include "Components/EditableTextBox.h"
#include "Core/Components/DreamPanelSlot.h"
#include "Controls/DreamButton.h"
#include "Controls/DreamDropdown.h"
#include "Controls/DreamTextInput.h"
#include "Controls/DreamToggle.h"
#include "Dom/JsonValue.h"

void UOKReaderScreen::BuildMakerAccessoryColors(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!G->Entries.IsValidIndex(G->SelectedIndex)||G->bPropertyBusy||
		G->PropertySource!=G->Entries[G->SelectedIndex].Path||G->PropertyOutfit!=G->OutfitIndex)return;

	const int32 Slot=G->AccessorySlot;
	bool bAllDefaults=true;
	bool bHasPalette=false;
	UDreamWidget* Section=nullptr;
	for(int32 Layer=0;Layer<4;++Layer)
	{
		TArray<FString> Fields;
		bool bVisible=false;
		for(int32 Channel=0;Channel<4;++Channel)
		{
			const FString Key=OKReaderAccessoryOps::ColorKey(G,Slot,Layer,Channel);
			const auto* Found=G->EditorProperties.FindByPredicate([&Key](const auto& Row){return Row->GetStringField(TEXT("key"))==Key;});
			if(!Found){bAllDefaults=false;continue;}
			bAllDefaults&=(*Found)->HasTypedField<EJson::Number>(TEXT("maker_default"));
			bool bAvailable=false;
			if(Channel==0)bVisible=(*Found)->TryGetBoolField(TEXT("available"),bAvailable)&&bAvailable;
			Fields.Add(Key);
		}
		if(!bVisible||Fields.Num()!=4)continue;
		if(!Section)
		{
			Section=MakePanel(Page,false,4.f);
			if(!Section)return;
			if(auto* Label=MakeControl(TEXT("Label"),Section))
			{
				Label->FixedText=OKReaderT(TEXT("reader.prop.color"));
				Label->SetText(Label->FixedText);
				Label->PathName=TEXT("maker.accessory.colors");
			}
		}
		bHasPalette=true;
		const FString Alpha=Fields.Pop();
		const FString Path=FString::Printf(TEXT("maker.accessory.slot.%d.color.%d"),Slot+1,Layer+1);
		BuildMakerRgb(Section,Path,{},FString(),Fields,
			OKReaderMsg(TEXT("reader.prop.color_layer_n"),OKReaderArgs(TEXT("n"),FString::FromInt(Layer+1))));
		if(Layer==3)BuildMakerRate(Section,Alpha,TEXT("reader.sub.maker_mole_alpha"));
	}
	if(bAllDefaults&&(bHasPalette||OKReaderUi::Active().Name==TEXT("kk")))
	{
		const TWeakObjectPtr<UOKCharacterController> Weak(G);
		if(auto* Button=MakeOwnButton(Section?Section:Page,OKReaderT(TEXT("reader.acc.color_init")),[Weak,Slot]()
		{
			if(!Weak.IsValid()||Weak->AccessorySlot!=Slot)return;
			FString Error;
			if(!OKReaderAccessoryOps::Run(Weak.Get(),TEXT("acc.color.init"),Error))
				Weak->ScreenNote(72,6.f,FColor::Orange,Error);
		}))Button->PathName=TEXT("maker.accessory.color.reset");
	}
}

void UOKReaderScreen::BuildMakerAccessoryCopyPage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!Page)return;
	const int32 Count=G->Selected.Outfits.Num();
	if(Count==0)return;
	struct FSelection
	{
		int32 Source=0;
		int32 Target=0;
		int32 Page=0;
		TBitArray<> Slots{false,20};
		FString Error;
		FString NamesCard;
		int32 NamesGeneration=INDEX_NONE;
		bool bNamesFailed=false;
		TArray<TArray<FString>> PartNames;
		TArray<int32> PartCounts;

		int32 SlotCount(int32 Outfit)const
		{
			return PartCounts.IsValidIndex(Outfit)?FMath::Max(20,PartCounts[Outfit]):20;
		}
		int32 CommonSlots()const{return FMath::Min(SlotCount(Source),SlotCount(Target));}
		int32 VisibleSlots()const{return FMath::Max(SlotCount(Source),SlotCount(Target));}
		int32 PageCount()const{return FMath::DivideAndRoundUp(VisibleSlots(),20);}
		void UpdateSlots()
		{
			Page=FMath::Clamp(Page,0,PageCount()-1);
			Slots.SetNum(CommonSlots(),false);
		}
	};
	const auto Selection=MakeShared<FSelection>();
	Selection->Target=FMath::Clamp(G->OutfitIndex,0,Count-1);
	const TWeakObjectPtr<UOKCharacterController> Weak(G);
	TArray<FString> Names;
	TArray<FText> Options;
	for(int32 I=0;I<Count;++I)
	{
		const FString Name=G->Entries.IsValidIndex(G->SelectedIndex)?OKReaderMods::OutfitName(G->Entries[G->SelectedIndex].Path,I):FString();
		auto Args=OKReaderArgs(TEXT("n"),I+1);
		Args->SetStringField(TEXT("name"),Name);
		Names.Add(OKReaderMsg(Name.IsEmpty()?TEXT("reader.load.outfit_n"):TEXT("reader.load.outfit_named"),Args));
		Options.Add(FText::FromString(Names.Last()));
	}
	auto AddOutfit=[&](const TCHAR* Id,int32 FSelection::*Member)
	{
		const FString Label=OKReaderT(Id);
		if(UOKDreamControl* Caption=MakeControl(TEXT("Label"),Page)){Caption->FixedText=Label;Caption->SetText(Label);}
		UOKDreamControl* Control=MakeControl(TEXT("Choice"),Page);
		if(!Control||!Control->Choice)return;
		Control->PathName=Label;
		Control->BoundOptions=Names;
		Control->Choice->SetOptions(Options);
		Control->Pull=[Selection,Member](UOKDreamControl& Self)
		{
			const int32 Index=(*Selection).*Member;
			if(Self.Choice->GetSelectedIndex()!=Index)Self.Choice->SetSelectedIndex(Index);
		};
		Control->Push=[Selection,Member,Count](const FString& Value,FString& Error)
		{
			const int32 Index=FCString::Atoi(*Value);
			if(Index<0||Index>=Count){Error=TEXT("Invalid outfit");return false;}
			(*Selection).*Member=Index;
			Selection->Error.Reset();
			Selection->UpdateSlots();
			return true;
		};
		Control->PullNow();
	};
	AddOutfit(TEXT("reader.acc.target_outfit"),&FSelection::Target);
	AddOutfit(TEXT("reader.acc.source_outfit"),&FSelection::Source);

	UDreamWidget* Buttons=MakeWrapPanel(Page,4.f);
	MakeOwnButton(Buttons,OKReaderT(TEXT("reader.acc.all_slots")),[Selection](){Selection->Slots.Init(true,Selection->CommonSlots());});
	MakeOwnButton(Buttons,OKReaderT(TEXT("reader.acc.no_slots")),[Selection](){Selection->Slots.Init(false,Selection->CommonSlots());});
	if(UOKDreamControl* Copy=MakeOwnButton(Buttons,OKReaderT(TEXT("reader.acc.copy_selected_slots")),[Weak,Selection]()
	{
		UOKCharacterController* Owner=Weak.Get();
		if(!Owner||Selection->Source==Selection->Target)return;
		TArray<TSharedPtr<FJsonValue>> Slots;
		for(TConstSetBitIterator<> It(Selection->Slots);It;++It)Slots.Add(MakeShared<FJsonValueNumber>(It.GetIndex()));
		if(Slots.IsEmpty())return;
		auto Op=MakeShared<FJsonObject>();
		Op->SetStringField(TEXT("op"),TEXT("accessory_copy"));
		Op->SetNumberField(TEXT("from_outfit"),Selection->Source);
		Op->SetNumberField(TEXT("to_outfit"),Selection->Target);
		Op->SetArrayField(TEXT("slots"),Slots);
		Selection->Error=Owner->ApplyCardAction(TEXT("properties_apply"),{MakeShared<FJsonValueObject>(Op)},
			{{TEXT("raw_card"),MakeShared<FJsonValueBoolean>(!Owner->bIndependentCards)}});
	}))
	{
		Copy->Pull=[Weak,Selection](UOKDreamControl& Self)
		{
			const UOKCharacterController* Owner=Weak.Get();
			if(Self.Button)Self.Button->SetIsEnabled(Owner&&Owner->bModelLayout&&!Owner->bPropertyBusy&&!Owner->bAppearanceBusy&&!Owner->bLoadInFlight
				&&Selection->Source!=Selection->Target&&Selection->Slots.Contains(true));
		};
		Copy->PullNow();
	}
	if(UOKDreamControl* Retry=MakeOwnButton(Buttons,OKReaderT(TEXT("reader.acc.retry_names")),[Selection]()
	{
		Selection->NamesGeneration=INDEX_NONE;
		Selection->bNamesFailed=false;
	}))
	{
		Retry->Pull=[Selection](UOKDreamControl& Self){if(Self.GetShown()!=Selection->bNamesFailed)Self.SetShown(Selection->bNamesFailed);};
		Retry->PullNow();
	}
	if(UOKDreamControl* Status=MakeControl(TEXT("Label"),Page))
	{
		Status->Pull=[Selection,Weak](UOKDreamControl& Self)
		{
			UOKCharacterController* Owner=Weak.Get();
			if(Owner&&Owner->Entries.IsValidIndex(Owner->SelectedIndex)&&!Owner->bLoadInFlight&&!Owner->bAppearanceBusy)
			{
				const FString Path=Owner->Entries[Owner->SelectedIndex].Path;
				const int32 Generation=Owner->LoadGeneration;
				if(Selection->NamesCard!=Path||Selection->NamesGeneration!=Generation)
				{
					Selection->NamesCard=Path;
					Selection->NamesGeneration=Generation;
					Selection->bNamesFailed=false;
					Selection->PartNames.Reset();
					auto Request=MakeShared<FJsonObject>();
					Request->SetStringField(TEXT("action"),TEXT("accessory_outfit_names"));
					Request->SetStringField(TEXT("card"),Path);
					Owner->AppearanceRoot=Owner->OpenedGameRoot.IsEmpty()?UKKGameRoot::UserOrDefaultRoot():Owner->OpenedGameRoot;
					Owner->RunAppearanceRequest(Request,[Selection,Path,Generation](UOKCharacterController* Target,TSharedPtr<FJsonObject> Data,const FString&)
					{
						if(Selection->NamesCard!=Path||Selection->NamesGeneration!=Generation||Target->LoadGeneration!=Generation
							||!Target->Entries.IsValidIndex(Target->SelectedIndex)||Target->Entries[Target->SelectedIndex].Path!=Path)return;
						const TArray<TSharedPtr<FJsonValue>>* Outfits=nullptr;
						if(!Data||!Data->TryGetArrayField(TEXT("outfits"),Outfits)){Selection->bNamesFailed=true;return;}
						Selection->PartCounts.Reset();
						for(const auto& Outfit:*Outfits)
						{
							auto& Parts=Selection->PartNames.AddDefaulted_GetRef();
							for(const auto& Part:Outfit->AsArray())Parts.Add(Part->IsNull()?FString():Part->AsString());
							Selection->PartCounts.Add(Parts.Num());
						}
						Selection->UpdateSlots();
					});
				}
			}
			const FString Text=Selection->Error.IsEmpty()&&Selection->Source==Selection->Target?OKReaderT(TEXT("reader.acc.same_outfit")):Selection->Error;
			if(Self.FixedText!=Text){Self.FixedText=Text;Self.SetText(Text);}
		};
		Status->PullNow();
	}
	auto Size=[](UOKDreamControl& Control,float Width)
	{
		Control.SetWidth(Width);
		if(UDreamPanelSlot* PanelSlot=Control.GetPanelSlot())
		{
			PanelSlot->SetSizeRule(Width>0.f?EDreamPanelSizeRule::Auto:EDreamPanelSizeRule::Fill);
			PanelSlot->SetFillWeight(1.f);
			PanelSlot->SetMinDesiredSize(FVector2D(Width,Control.GetSizeDelta().Y));
			PanelSlot->SetMaxDesiredSize(FVector2D(Width,Control.GetSizeDelta().Y));
		}
	};
	UDreamWidget* Pages=MakeWrapPanel(Page,4.f);
	if(auto* Back=MakeOwnButton(Pages,OKReaderT(TEXT("reader.appearance.prev_page")),[Selection](){Selection->Page=FMath::Max(0,Selection->Page-1);}))
	{
		Back->PathName=TEXT("maker.accessory.copy.previous");
		Back->Pull=[Selection](UOKDreamControl& Self){Self.Button->SetIsEnabled(Selection->Page>0);};
	}
	if(auto* Info=MakeControl(TEXT("Label"),Pages))
	{
		Info->Pull=[Selection](UOKDreamControl& Self)
		{
			const FString Text=FString::Printf(TEXT("%d / %d"),Selection->Page+1,Selection->PageCount());
			if(Self.FixedText!=Text){Self.FixedText=Text;Self.SetText(Text);}
		};
	}
	if(auto* Next=MakeOwnButton(Pages,OKReaderT(TEXT("reader.appearance.next_page")),[Selection](){Selection->Page=FMath::Min(Selection->Page+1,Selection->PageCount()-1);}))
	{
		Next->PathName=TEXT("maker.accessory.copy.next");
		Next->Pull=[Selection](UOKDreamControl& Self){Self.Button->SetIsEnabled(Selection->Page+1<Selection->PageCount());};
	}
	auto Column=[this,Size](UDreamWidget* Row,const FString& Text,float Width)
	{
		UOKDreamControl* Control=MakeControl(TEXT("Label"),Row);
		if(!Control)return Control;
		Control->FixedText=Text;Control->SetText(Text);Size(*Control,Width);
		return Control;
	};
	auto TableRow=[this,Page]()
	{
		UDreamWidget* Row=MakePanel(Page,true,4.f);
		if(Row)if(UDreamPanelSlot* Slot=Row->GetPanelSlot())Slot->SetPadding(FMargin(14.f,0.f,0.f,0.f));
		return Row;
	};
	UDreamWidget* Header=TableRow();
	Column(Header,FString(),102.f);
	Column(Header,OKReaderT(TEXT("reader.acc.target_outfit")),0.f);
	Column(Header,OKReaderT(TEXT("reader.acc.source_outfit")),0.f);
	for(int32 I=0;I<20;++I)
	{
		UDreamWidget* SlotPanel=TableRow();
		UOKDreamControl* Slot=MakeOwnToggle(SlotPanel,FString(),false,[Selection,I](bool bOn)
		{
			const int32 Index=Selection->Page*20+I;
			if(Index<Selection->Slots.Num())Selection->Slots[Index]=bOn;
		});
		if(!Slot)continue;
		Size(*Slot,102.f);
		Slot->Pull=[Selection,I,SlotPanel](UOKDreamControl& Self)
		{
			const int32 Index=Selection->Page*20+I;
			const bool bCanCopy=Index<Selection->Slots.Num();
			const FString Label=OKReaderMsg(TEXT("reader.acc.slot_n"),OKReaderArgs(TEXT("n"),Index+1));
			Self.PathName=FString::Printf(TEXT("maker.accessory.copy.slot.%d"),Index+1);
			if(Self.FixedText!=Label){Self.FixedText=Label;Self.SetText(Label);}
			SlotPanel->SetVisibility(Index<Selection->VisibleSlots()?EDreamWidgetVisibility::Visible:EDreamWidgetVisibility::Collapsed);
			Self.Toggle->SetIsEnabled(bCanCopy);
			const bool bOn=bCanCopy&&Selection->Slots[Index];
			if(Self.Toggle->GetIsOn()!=bOn)Self.Toggle->SetIsOn(bOn);
		};
		Slot->PullNow();
		for(int32 FSelection::*Member:{&FSelection::Target,&FSelection::Source})
		{
			if(UOKDreamControl* Name=Column(SlotPanel,FString(),0.f))
			{
				Name->Pull=[Selection,Weak,I,Member](UOKDreamControl& Self)
				{
					const UOKCharacterController* Owner=Weak.Get();
					const int32 Outfit=(*Selection).*Member;
					const int32 Index=Selection->Page*20+I;
					if(!Owner||!Owner->Selected.Outfits.IsValidIndex(Outfit))return;
					const auto* Values=Selection->PartNames.IsValidIndex(Outfit)?&Selection->PartNames[Outfit]:nullptr;
					FString Text;
					if(Values&&Values->IsValidIndex(Index))Text=(*Values)[Index].IsEmpty()?OKReaderT(TEXT("reader.acc.empty_slot")):(*Values)[Index];
					else if(Values)Text=TEXT("—");
					else
					{
						const auto& Parts=Owner->Selected.Outfits[Outfit].Accessories;
						Text=Parts.IsValidIndex(Index)&&Parts[Index].Type>=121&&Parts[Index].Type<=130?FString::Printf(TEXT("#%d"),Parts[Index].Id):TEXT("…");
					}
					if(Self.FixedText!=Text){Self.FixedText=Text;Self.SetText(Text);}
				};
				Name->PullNow();
			}
		}
	}
}

// The accessory move window, the one the maker opens from 位移１／２: for each correction group, a row of plus and
// minus buttons per axis, the three step sizes, reset one kind or the whole group, copy and paste; and under them the
// parent bone's 初期化 and 左右反転. The values and the operations are OKReaderAccessoryOps' -- this file only puts
// buttons on the page, so the same operations are reachable from a mod's page and from `reader_call action` without
// going through any of this.
//
// It lives in its own file because OKReaderScreen.cpp is edited from more than one tree at a time (AGENTS.md); the main
// file carries one dispatch line and the header one declaration.
void UOKReaderScreen::BuildAccessoryMovePage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!Page)return;
	TWeakObjectPtr<UOKCharacterController> Weak(G);
	auto Label=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);}
		return C;
	};
	auto Do=[this,Weak](const FString& Action)
	{
		if(!Weak.IsValid())return;
		FString Error;
		// Why a button did nothing goes on the page itself (the status line below), not only into the log: a parent
		// bone with no left/right partner is an answer, not a failure to hide.
		Weak->AccessoryOpStatus=OKReaderAccessoryOps::Run(Weak.Get(),Action,Error)?FString():Error;
	};

	if(!G->AccessoryOpStatus.IsEmpty())Label(Page,G->AccessoryOpStatus);
	const int32 Slot=G->AccessorySlot;
	auto ActionButton=[this,Do](UDreamWidget* Into,const FString& Caption,const FString& Action)
	{
		if(auto* Button=MakeOwnButton(Into,Caption,[Do,Action](){Do(Action);}))Button->PathName=Action;
	};
	for(int32 Group=0;Group<2;++Group)
	{
		if(!OKReaderAccessoryOps::MoveValue(G,Slot,Group,0,0).IsSet())continue;
		Label(Page,Group==0?OKReaderT(TEXT("reader.acc.group_1")):OKReaderT(TEXT("reader.acc.group_2")));
		for(int32 Kind=0;Kind<3;++Kind)
		{
			const TCHAR* KindId=Kind==0?TEXT("pos"):Kind==1?TEXT("rot"):TEXT("scl");
			const FString KindPath=FString::Printf(TEXT("acc.move.%d.%s"),Group,KindId);
			const int32 Decimals=Kind==2||OKReaderAccessoryOps::HasMakerAdditions(G)?2:Kind==0?1:0;
			const auto Format=[Decimals](double Number){return FString::Printf(TEXT("%.*f"),Decimals,Number);};
			Label(Page,OKReaderT(Kind==0?TEXT("reader.acc.kind_pos"):Kind==1?TEXT("reader.acc.kind_rot"):TEXT("reader.acc.kind_scl")));
			for(int32 Axis=0;Axis<3;++Axis)
			{
				FString PropertyKey;
				double SavedValue;
				const TOptional<double> Value=OKReaderAccessoryOps::MoveValue(G,Slot,Group,Kind,Axis,&PropertyKey,&SavedValue);
				if(!Value.IsSet())continue;
				UDreamWidget* Row=MakePanel(Page,true,4.f);
				const FString Base=KindPath+FString::Printf(TEXT(".%c"),TEXT("xyz")[Axis]);
				if(auto* Caption=Label(Row,FString::Chr(TEXT("XYZ")[Axis])))Caption->SetWidth(24.f);
				ActionButton(Row,TEXT("−"),Base+TEXT(".minus"));
				if(auto* Input=MakeControl(TEXT("Input"),Row);Input&&Input->Input)
				{
					Input->PathName=Base+TEXT(".value");
					Input->SetWidth(80.f);
					Input->Input->SetText(Format(Value.GetValue()));
					Input->Pull=[Weak,Slot,PropertyKey=MoveTemp(PropertyKey),SavedValue,Shown=Value.GetValue(),Format](UOKDreamControl& Control) mutable
					{
						const UOKCharacterController* Current=Weak.Get();
						if(!Current||Current->AccessorySlot!=Slot)return;
						const auto* Pending=Current->PendingProperties.Find(PropertyKey);
						const double Edited=Pending?(*Pending)->AsNumber():SavedValue;
						if(Shown!=Edited)
						{
							Shown=Edited;
							Control.Input->SetText(Format(Shown));
						}
					};
					const TWeakObjectPtr<UOKDreamControl> Control=Input;
					Input->Push=[Weak,Control,Slot,Group,Kind,Axis,Format](const FString& Text,FString& Error)
					{
						if(!Weak.IsValid()||Weak->AccessorySlot!=Slot)return false;
						if(!OKReaderAccessoryOps::SetMoveValue(Weak.Get(),Group,Kind,Axis,Text,Error))return false;
						if(Control.IsValid())
							Control->Input->SetText(Format(OKReaderAccessoryOps::MoveValue(Weak.Get(),Slot,Group,Kind,Axis).Get(0.)));
						return true;
					};
				}
				ActionButton(Row,TEXT("+"),Base+TEXT(".plus"));
				ActionButton(Row,OKReaderT(TEXT("reader.acc.reset")),Base+TEXT(".reset"));
			}
			// The three step sizes of this kind, as the maker has them: one of them is on, picking it turns the others
			// off. They are the reader's own preference, not card data, so switching slots keeps them.
			UDreamWidget* Steps=MakeWrapPanel(Page,4.f);
			Label(Steps,OKReaderT(Kind==0?TEXT("reader.acc.step_pos"):Kind==1?TEXT("reader.acc.step_rot"):TEXT("reader.acc.step_scl")));
			const bool bFine=OKReaderAccessoryOps::FineStepOn(G,Group,Kind);
			if(Kind<2&&OKReaderAccessoryOps::HasMakerAdditions(G))
			{
				const FString FineKey=OKReaderAccessoryOps::FineStepKey(Group,Kind);
				if(auto* Toggle=MakeOwnToggle(Steps,Kind==0?TEXT("0.01"):TEXT("0.1"),bFine,[Weak,FineKey](bool bOn)
				{
					FString Error;
					OKReaderAccessoryOps::SetStep(Weak.Get(),FineKey,MakeShared<FJsonValueBoolean>(bOn),Error);
				}))Toggle->PathName=KindPath+TEXT(".step.fine");
			}
			const double Now=OKReaderAccessoryOps::Step(Kind);
			const double Sizes[3][3]={{0.1,1.,10.},{1.,5.,10.},{0.01,0.1,1.}};
			for(int32 I=0;I<3;++I)
			{
				const double Size=Sizes[Kind][I];
				const FString Text=FString::SanitizeFloat(Size);
				if(auto* Toggle=MakeOwnToggle(Steps,Text,!bFine&&FMath::IsNearlyEqual(Now,Size,1e-9),[Weak,Group,Kind,Text](bool bOn)
				{
					if(!bOn)return;
					FString Error;
					// The page's signature carries the three steps, so the rebuild that shows which one is on happens
					// on the next sync; nothing here has to ask for it.
					if(OKReaderAccessoryOps::FineStepOn(Weak.Get(),Group,Kind))
						OKReaderAccessoryOps::SetStep(Weak.Get(),OKReaderAccessoryOps::FineStepKey(Group,Kind),MakeShared<FJsonValueBoolean>(false),Error);
					OKReaderAccessoryOps::SetStep(Weak.Get(),FString(TEXT("acc_step."))+(Kind==0?TEXT("pos"):Kind==1?TEXT("rot"):TEXT("scl")),MakeShared<FJsonValueString>(Text),Error);
				}))Toggle->PathName=KindPath+FString::Printf(TEXT(".step.%d"),I);
			}
		}
		UDreamWidget* Whole=MakeWrapPanel(Page,4.f);
		const FString G0=FString::Printf(TEXT("acc.move.%d"),Group);
		ActionButton(Whole,OKReaderT(TEXT("reader.acc.reset_all")),G0+TEXT(".reset"));
		ActionButton(Whole,OKReaderT(TEXT("reader.acc.copy")),G0+TEXT(".copy"));
		ActionButton(Whole,OKReaderT(TEXT("reader.acc.paste")),G0+TEXT(".paste"));
	}
	if(OKReaderAccessoryOps::MoveValue(G,G->AccessorySlot,0,0,0).IsSet())
	{
		Label(Page,OKReaderT(TEXT("reader.acc.parent")));
		UDreamWidget* ParentRow=MakeWrapPanel(Page,4.f);
		MakeOwnButton(ParentRow,OKReaderT(TEXT("reader.acc.parent_init")),[Do](){Do(TEXT("acc.parent.init"));});
		MakeOwnButton(ParentRow,OKReaderT(TEXT("reader.acc.parent_reverse")),[Do](){Do(TEXT("acc.parent.reverse"));});
	}

	// The slot operations (the original's 互換／複製 windows). The source slot and source outfit are rows on this page
	// (`acc_source.*`), so they are set the same way from the UI and from the MCP. "鏡像" is 複製 followed by
	// 左右反轉 above -- the same two steps the original's reverse tick does in one, and both are here.
	Label(Page,OKReaderT(TEXT("reader.acc.slot_ops")));
	UDreamWidget* SlotRow=MakeWrapPanel(Page,4.f);
	MakeOwnButton(SlotRow,OKReaderT(TEXT("reader.acc.slot_copy")),[Do](){Do(TEXT("acc.slot.copy"));});
	MakeOwnButton(SlotRow,OKReaderT(TEXT("reader.acc.slot_swap")),[Do](){Do(TEXT("acc.slot.swap"));});
	MakeOwnButton(SlotRow,OKReaderT(TEXT("reader.acc.slot_clear")),[Do](){Do(TEXT("acc.slot.clear"));});
	MakeOwnButton(SlotRow,OKReaderT(TEXT("reader.acc.outfit_copy")),[Do](){Do(TEXT("acc.outfit.copy"));});
}

// The outfit windows: copying one outfit's clothes onto another (`CvsClothesCopy`, with the accessories tick) and
// adding a new outfit at the end (MoreOutfits). The source outfit is the same row the slot operations use, so one
// number serves both pages and the MCP sets it the same way.
void UOKReaderScreen::BuildOutfitCopyPage(UDreamWidget* Page)
{
	UOKCharacterController* G=Controller.Get();
	if(!G||!Page)return;
	TWeakObjectPtr<UOKCharacterController> Weak(G);
	auto Label=[this](UDreamWidget* Into,const FString& Value)
	{
		UOKDreamControl* C=MakeControl(TEXT("Label"),Into);
		if(C){C->FixedText=Value;C->SetText(Value);}
		return C;
	};
	auto Do=[this,Weak](const FString& Action)
	{
		if(!Weak.IsValid())return;
		FString Error;
		Weak->AccessoryOpStatus=OKReaderAccessoryOps::Run(Weak.Get(),Action,Error)?FString():Error;
	};
	Label(Page,OKReaderMsg(TEXT("reader.acc.outfit_about"),OKReaderArgs(TEXT("n"),G->Selected.Outfits.Num())));
	if(!G->AccessoryOpStatus.IsEmpty())Label(Page,G->AccessoryOpStatus);
	UDreamWidget* Row=MakeWrapPanel(Page,4.f);
	MakeOwnButton(Row,OKReaderT(TEXT("reader.acc.clothes_copy")),[Do](){Do(TEXT("outfit.clothes.copy"));});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.acc.clothes_copy_with_acc")),[Do](){Do(TEXT("outfit.clothes.copy_with_accessories"));});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.acc.outfit_add")),[Do](){Do(TEXT("outfit.add"));});
	MakeOwnButton(Row,OKReaderT(TEXT("reader.acc.coordinate_card")),[Do](){Do(TEXT("outfit.write_coordinate_card"));});
}
