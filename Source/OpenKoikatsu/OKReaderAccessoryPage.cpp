#include "OKReaderScreen.h"

#include "OKCharacterController.h"
#include "OKReaderAccessoryOps.h"
#include "OKReaderText.h"
#include "Components/EditableTextBox.h"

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

	Label(Page,OKReaderT(TEXT("reader.acc.move_about")));
	if(!G->AccessoryOpStatus.IsEmpty())Label(Page,G->AccessoryOpStatus);
	for(int32 Group=0;Group<2;++Group)
	{
		Label(Page,Group==0?OKReaderT(TEXT("reader.acc.group_1")):OKReaderT(TEXT("reader.acc.group_2")));
		for(int32 Kind=0;Kind<3;++Kind)
		{
			const TCHAR* KindId=Kind==0?TEXT("pos"):Kind==1?TEXT("rot"):TEXT("scl");
			UDreamWidget* Row=MakeWrapPanel(Page,4.f);
			Label(Row,OKReaderT(Kind==0?TEXT("reader.acc.kind_pos"):Kind==1?TEXT("reader.acc.kind_rot"):TEXT("reader.acc.kind_scl")));
			for(const TCHAR* Axis:{TEXT("x"),TEXT("y"),TEXT("z")})
			{
				const FString Base=FString::Printf(TEXT("acc.move.%d.%s.%s"),Group,KindId,Axis);
				MakeOwnButton(Row,FString::Printf(TEXT("%s -"),Axis),[Do,Base](){Do(Base+TEXT(".minus"));});
				MakeOwnButton(Row,FString::Printf(TEXT("%s +"),Axis),[Do,Base](){Do(Base+TEXT(".plus"));});
			}
			const FString Reset=FString::Printf(TEXT("acc.move.%d.%s.reset"),Group,KindId);
			MakeOwnButton(Row,OKReaderT(TEXT("reader.acc.reset")),[Do,Reset](){Do(Reset);});
			// The three step sizes of this kind, as the maker has them: one of them is on, picking it turns the others
			// off. They are the reader's own preference, not card data, so switching slots keeps them.
			UDreamWidget* Steps=MakeWrapPanel(Page,4.f);
			Label(Steps,OKReaderT(Kind==0?TEXT("reader.acc.step_pos"):Kind==1?TEXT("reader.acc.step_rot"):TEXT("reader.acc.step_scl")));
			const double Now=OKReaderAccessoryOps::Step(Kind);
			const double Sizes[3][3]={{0.1,1.,10.},{1.,5.,10.},{0.01,0.1,1.}};
			for(int32 I=0;I<3;++I)
			{
				const double Size=Sizes[Kind][I];
				const FString Text=FString::SanitizeFloat(Size);
				MakeOwnToggle(Steps,Text,FMath::IsNearlyEqual(Now,Size,1e-9),[this,Kind,Text](bool bOn)
				{
					if(!bOn)return;
					FString Error;
					// The page's signature carries the three steps, so the rebuild that shows which one is on happens
					// on the next sync; nothing here has to ask for it.
					OKReaderAccessoryOps::SetStep(FString(TEXT("acc_step."))+(Kind==0?TEXT("pos"):Kind==1?TEXT("rot"):TEXT("scl")),MakeShared<FJsonValueString>(Text),Error);
				});
			}
		}
		UDreamWidget* Whole=MakeWrapPanel(Page,4.f);
		const FString G0=FString::Printf(TEXT("acc.move.%d"),Group);
		MakeOwnButton(Whole,OKReaderT(TEXT("reader.acc.reset_all")),[Do,G0](){Do(G0+TEXT(".reset"));});
		MakeOwnButton(Whole,OKReaderT(TEXT("reader.acc.copy")),[Do,G0](){Do(G0+TEXT(".copy"));});
		MakeOwnButton(Whole,OKReaderT(TEXT("reader.acc.paste")),[Do,G0](){Do(G0+TEXT(".paste"));});
	}
	Label(Page,OKReaderT(TEXT("reader.acc.parent")));
	UDreamWidget* ParentRow=MakeWrapPanel(Page,4.f);
	MakeOwnButton(ParentRow,OKReaderT(TEXT("reader.acc.parent_init")),[Do](){Do(TEXT("acc.parent.init"));});
	MakeOwnButton(ParentRow,OKReaderT(TEXT("reader.acc.parent_reverse")),[Do](){Do(TEXT("acc.parent.reverse"));});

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
