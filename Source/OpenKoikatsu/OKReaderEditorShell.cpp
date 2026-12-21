// The character editor shell of the UI handoff of 2026-12-20 hosting the card reader (FStyle::bEditorShell, the
// "swisseditor" UI set, DUI/Custom/ReaderScreen.dui; Docs/DEPLOY_REPORT_UI_20261221.md).
//
// The shell is the handoff's own widgets, unchanged in what they draw: WBP_CustomEditor (eight tiles, the outfit field,
// the back button, the right panel), WBP_CustomFacePage (the face's 18 tabs) and WBP_CustomNewFeatures (13 cards). They
// declare props and events; this file is the host the handoff asks for:
//   - their events are bound by name to the handlers here (the .dui cannot route a component event's argument on to the
//     reader: DUI5011 / DUI6011, measured while deploying);
//   - a route is a name_id of Config/ReaderEditor/pages.swisseditor.json, so a tile opens the category whose NameId it
//     is, a face tab opens its own face sub-page (the maker's 18, one to one);
//   - the shell's props (ActiveCategory, ActiveSub, ActiveFeature, OutfitType) are written back from the reader's own
//     state after every page change, so a page opened another way (MCP, the console) lights the right tile too;
//   - every word on them comes from the text table (Docs/READER_I18N.md); their .dui keeps a readable default only.
#include "OKReaderScreen.h"
#include "OKReaderUi.h"
#include "OKReaderText.h"
#include "OKCharacterController.h"
#include "Components/ComboBoxString.h"
#include "Core/DreamUserWidget.h"
#include "Core/Components/DreamWidget.h"
#include "Core/Components/DreamText.h"
#include "FieldNotificationId.h"
#include "UObject/UnrealType.h"

namespace
{
	// The shell's eight tiles, in the handoff's order of ActiveCategory values (its DEPLOY_MANIFEST.json top_categories),
	// with the text id of each tile's word. new_features has no category of the reader's behind it.
	struct FTile {const TCHAR* Route;int32 Value;const TCHAR* Off;const TCHAR* On;const TCHAR* WordId;};
	const FTile Tiles[]={
		{TEXT("reader.page.face"),0,TEXT("FaceOffLabel"),TEXT("FaceOnLabel"),TEXT("reader.custom.tile_face")},
		{TEXT("reader.page.body"),2,TEXT("BodyOffLabel"),TEXT("BodyOnLabel"),TEXT("reader.custom.tile_body")},
		{TEXT("reader.page.hair"),1,TEXT("HairOffLabel"),TEXT("HairOnLabel"),TEXT("reader.custom.tile_hair")},
		{TEXT("reader.page.clothes"),3,TEXT("ClothesOffLabel"),TEXT("ClothesOnLabel"),TEXT("reader.custom.tile_clothes")},
		{TEXT("reader.page.accessories"),4,TEXT("AccessoryOffLabel"),TEXT("AccessoryOnLabel"),TEXT("reader.custom.tile_accessories")},
		{TEXT("reader.page.character"),5,TEXT("ParameterOffLabel"),TEXT("ParameterOnLabel"),TEXT("reader.custom.tile_character")},
		{TEXT("reader.page.settings"),8,TEXT("SystemOffLabel"),TEXT("SystemOnLabel"),TEXT("reader.custom.tile_system")},
		{TEXT("reader.page.new_features"),9,TEXT("NewFeaturesOffLabel"),TEXT("NewFeaturesOnLabel"),TEXT("reader.custom.tile_new_features")},
	};
	const TCHAR* NewFeaturesRoute=TEXT("reader.page.new_features");
	// No tile lit: the card wall and the clothes-card wall are the reader's, not the editor's (the handoff leaves them
	// out of the shell on purpose).
	constexpr int32 NoTile=-1;

	// The face page's 18 tabs (WBP_CustomFacePage, top to bottom): the node, its word, and its sub-page. The set's pages
	// (pages.swisseditor.json) carry pages.maker.json's 18 face pages, in the same order as the original maker's and these
	// tabs, so each tab opens its own page (2026-12-21; before, 18 tabs shared pages.swiss.json's seven).
	struct FFaceTab {const TCHAR* Node;const TCHAR* WordId;const TCHAR* Sub;};
	const FFaceTab FaceTabs[]={
		{TEXT("All"),TEXT("reader.custom.face_all"),TEXT("reader.sub.maker_face_all")},
		{TEXT("Head"),TEXT("reader.custom.face_head"),TEXT("reader.sub.maker_head")},
		{TEXT("Ear"),TEXT("reader.custom.face_ear"),TEXT("reader.sub.ears")},
		{TEXT("Chin"),TEXT("reader.custom.face_chin"),TEXT("reader.sub.maker_jaw")},
		{TEXT("Cheek"),TEXT("reader.custom.face_cheek"),TEXT("reader.sub.maker_cheeks")},
		{TEXT("Eyebrow"),TEXT("reader.custom.face_eyebrow"),TEXT("reader.sub.eyebrows")},
		{TEXT("EyelashUp"),TEXT("reader.custom.face_eyelash_up"),TEXT("reader.sub.maker_upper_eyelashes")},
		{TEXT("EyelashDown"),TEXT("reader.custom.face_eyelash_down"),TEXT("reader.sub.maker_lower_eyelashes")},
		{TEXT("Eye01"),TEXT("reader.custom.face_eye_shape"),TEXT("reader.sub.maker_eye_shape")},
		{TEXT("EyeScale2"),TEXT("reader.custom.face_eye_scale2"),TEXT("reader.sub.maker_eyes2")},
		{TEXT("Eye02"),TEXT("reader.custom.face_eyes"),TEXT("reader.sub.maker_eyes")},
		{TEXT("EyeOverlay"),TEXT("reader.custom.face_eye_overlay"),TEXT("reader.sub.maker_eye_overlays")},
		{TEXT("Nose"),TEXT("reader.custom.face_nose"),TEXT("reader.sub.nose")},
		{TEXT("Mouth"),TEXT("reader.custom.face_mouth"),TEXT("reader.sub.mouth")},
		{TEXT("Mouth2"),TEXT("reader.custom.face_mouth2"),TEXT("reader.sub.maker_mouth2")},
		{TEXT("Mole"),TEXT("reader.custom.face_mole"),TEXT("reader.sub.maker_mole")},
		{TEXT("Makeup"),TEXT("reader.custom.face_makeup"),TEXT("reader.sub.maker_makeup")},
		{TEXT("Shape"),TEXT("reader.custom.face_shape_all"),TEXT("reader.sub.maker_all_deformation")},
	};

	// The new-features cards (WBP_CustomNewFeatures, ActiveFeature 0-12): the node and its plugin group, whose
	// reader.plugin_group.<key> is both the card's route and its word (the same heading the 屬性 pages draw).
	struct FFeature {const TCHAR* Node;const TCHAR* Key;};
	const FFeature Features[]={
		{TEXT("MaterialEditor"),TEXT("material_editor")},{TEXT("HairAccessory"),TEXT("hair_accessory")},
		{TEXT("HairShadowColor"),TEXT("hair_shadow_color")},{TEXT("Pushup"),TEXT("pushup")},
		{TEXT("DynamicBoneEditor"),TEXT("dynamic_bone_editor")},{TEXT("MoreAccessories"),TEXT("more_accessories")},
		{TEXT("AccessoryStates"),TEXT("accessory_states")},{TEXT("AccessoryStateSync"),TEXT("accessory_state_sync")},
		{TEXT("SkinOverlay"),TEXT("skin_overlay")},{TEXT("ClothesOverlay"),TEXT("clothes_overlay")},
		{TEXT("EyeControl"),TEXT("eye_control")},{TEXT("EyeShaking"),TEXT("eye_shaking")},
		{TEXT("UncensorSelector"),TEXT("uncensor_selector")},
	};
	const FString PluginGroupPrefix=TEXT("reader.plugin_group.");

	UDreamUserWidget* AsComponent(UDreamWidget* W){return Cast<UDreamUserWidget>(W);}

	// A component's event (a Blueprint event dispatcher of its generated class) to a UFUNCTION of the screen.
	bool BindEvent(UDreamWidget* Component,const TCHAR* Event,UObject* Listener,const TCHAR* Function)
	{
		UDreamUserWidget* C=AsComponent(Component);
		const FMulticastDelegateProperty* P=C?CastField<FMulticastDelegateProperty>(C->GetClass()->FindPropertyByName(Event)):nullptr;
		if(!P){UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen editor shell: %s has no event %s"),Component?*Component->GetName():TEXT("(none)"),Event);return false;}
		FScriptDelegate D;D.BindUFunction(Listener,Function);
		P->AddDelegate(MoveTemp(D),C);
		return true;
	}

	// A prop is a Blueprint variable with no setter and FieldNotify: written straight in, then announced, so the
	// component's own bindings on it (Shown <- ActiveCategory == 0, Selected <- ActiveSub == 3) see it.
	void SetInt(UDreamWidget* Component,const TCHAR* Name,int32 Value)
	{
		UDreamUserWidget* C=AsComponent(Component);
		FIntProperty* P=C?CastField<FIntProperty>(C->GetClass()->FindPropertyByName(Name)):nullptr;
		if(!P||P->GetPropertyValue_InContainer(C)==Value)return;
		P->SetPropertyValue_InContainer(C,Value);
		C->K2_BroadcastFieldValueChanged(FFieldNotificationId(FName(Name)));
	}
	void SetText(UDreamWidget* Component,const TCHAR* Name,const FString& Value)
	{
		UDreamUserWidget* C=AsComponent(Component);
		FTextProperty* P=C?CastField<FTextProperty>(C->GetClass()->FindPropertyByName(Name)):nullptr;
		if(!P||P->GetPropertyValue_InContainer(C).ToString()==Value)return;
		P->SetPropertyValue_InContainer(C,FText::FromString(Value));
		C->K2_BroadcastFieldValueChanged(FFieldNotificationId(FName(Name)));
	}
	// A Text node inside a component (its own tree, not the screen's).
	void SayIn(UDreamWidget* Component,const TCHAR* Node,const FString& Word)
	{
		UDreamUserWidget* C=AsComponent(Component);
		UDreamWidget* W=C?C->GetWidgetFromName(FName(Node)):nullptr;
		if(UDreamText* T=W?Cast<UDreamText>(W->GetVisual()):nullptr)T->SetText(FText::FromString(Word));
	}
}

void UOKReaderScreen::SetupEditorShell()
{
	if(!OKReaderUi::Active().Style.bEditorShell)return;
	if(!Editor||!AsComponent(Editor))
	{
		UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen editor shell: no Editor node (is /Game/UI/Custom/WBP_ReaderScreen compiled?)"));
		return;
	}
	BindEvent(Editor,TEXT("OnNavigateRoute"),this,TEXT("HandleShellRoute"));
	BindEvent(Editor,TEXT("OnBack"),this,TEXT("HandleShellBack"));
	BindEvent(Editor,TEXT("OnOutfitType"),this,TEXT("HandleShellOutfit"));
	BindEvent(FacePage,TEXT("OnFaceTab"),this,TEXT("HandleShellFaceTab"));
	BindEvent(NewFeatures,TEXT("OnNavigateRoute"),this,TEXT("HandleShellRoute"));
	// The reader's controls are the face page's content: its seven built-in rows would show head 0's defaults.
	if(UDreamUserWidget* F=AsComponent(FacePage))
		if(FBoolProperty* P=CastField<FBoolProperty>(F->GetClass()->FindPropertyByName(TEXT("ShowBuiltIn"))))
		{P->SetPropertyValue_InContainer(F,false);F->K2_BroadcastFieldValueChanged(FFieldNotificationId(FName(TEXT("ShowBuiltIn"))));}
	UE_LOG(LogTemp,Display,TEXT("ok.ReaderScreen editor shell: bound (Editor %s, FacePage %s, NewFeatures %s)"),
		*Editor->GetClass()->GetName(),FacePage?*FacePage->GetClass()->GetName():TEXT("-"),NewFeatures?*NewFeatures->GetClass()->GetName():TEXT("-"));
}

void UOKReaderScreen::RefreshEditorShellLabels()
{
	if(!Editor)return;
	for(const FTile& T:Tiles){const FString Word=OKReaderT(T.WordId);SayIn(Editor,T.Off,Word);SayIn(Editor,T.On,Word);}
	SayIn(Editor,TEXT("OutfitTitleText"),OKReaderT(TEXT("reader.custom.outfit_title")));
	SayIn(Editor,TEXT("BackLabel"),OKReaderT(TEXT("reader.custom.back")));
	SayIn(Editor,TEXT("HeaderText"),OKReaderT(TEXT("reader.custom.panel_title")));
	if(UDreamUserWidget* F=AsComponent(FacePage))
		for(const FFaceTab& T:FaceTabs)SetText(F->GetWidgetFromName(FName(T.Node)),TEXT("Label"),OKReaderT(T.WordId));
	if(UDreamUserWidget* N=AsComponent(NewFeatures))
	{
		// The handoff puts the route id on each card's second line (a developer's placeholder); a person reads the table's
		// line on what the entry is instead (Docs/READER_I18N.md: what is on screen comes from the text table).
		const FString Detail=OKReaderT(TEXT("reader.custom.new_feature_detail"));
		for(const FFeature& Each:Features)
		{
			UDreamWidget* Card=N->GetWidgetFromName(FName(Each.Node));
			SetText(Card,TEXT("Label"),OKReaderT(*(PluginGroupPrefix+Each.Key)));
			SetText(Card,TEXT("Detail"),Detail);
		}
		SayIn(NewFeatures,TEXT("Note"),OKReaderT(TEXT("reader.custom.new_features_note")));
	}
	ShellOutfitShown.Reset();	// the outfit word follows the language too
}

void UOKReaderScreen::SyncEditorShell()
{
	if(!Editor)return;
	const FString NameId=Categories.IsValidIndex(Category)?Categories[Category].NameId:FString();
	int32 Lit=NoTile;
	for(const FTile& T:Tiles)if(NameId==T.Route){Lit=T.Value;break;}
	// The card wall is on another tab: the new-features bucket is left there.
	if(Tab!=0)bShellNewFeatures=false;
	if(bShellNewFeatures)Lit=9;
	SetInt(Editor,TEXT("ActiveCategory"),Lit);
	// A plugin's page up: its card is the one marked, however the page was opened (a card, the sub-page list, MCP).
	if(NameId==NewFeaturesRoute&&Categories[Category].Groups.IsValidIndex(Sub))
	{
		const FString Key=Categories[Category].Groups[Sub].NameId.RightChop(PluginGroupPrefix.Len());
		for(int32 I=0;I<UE_ARRAY_COUNT(Features);++I)if(Key==Features[I].Key)SetInt(NewFeatures,TEXT("ActiveFeature"),I);
	}
	const bool bFace=!bShellNewFeatures&&NameId==TEXT("reader.page.face");
	if(FacePage)FacePage->SetShown(bFace);
	if(NewFeatures)
	{
		const bool bWasShown=NewFeatures->GetShown();
		NewFeatures->SetShown(bShellNewFeatures);
		// The card names are written at start-up while the bucket is hidden, and a text written then keeps the width of
		// its .dui default: the first look showed 「色覆蓋貼圖」 for 「膚色覆蓋貼圖」 (DEPLOY_REPORT_UI_20261221 run_13). Written
		// again, through an empty one, now that it is shown, each name is measured as it is.
		if(bShellNewFeatures&&!bWasShown)
			if(UDreamUserWidget* N=AsComponent(NewFeatures))
				for(const FFeature& Each:Features)
				{
					UDreamWidget* Card=N->GetWidgetFromName(FName(Each.Node));
					SetText(Card,TEXT("Label"),FString());
					SetText(Card,TEXT("Label"),OKReaderT(*(PluginGroupPrefix+Each.Key)));
				}
	}
	if(ReaderColumn)ReaderColumn->SetShown(!bShellNewFeatures);
	// The face page's tabs stand for the face's own second-level menu.
	if(SubMenuHost&&(bFace||bShellNewFeatures))SubMenuHost->SetShown(false);
	if(bFace&&Categories[Category].Groups.IsValidIndex(Sub))
	{
		// The tab last chosen, while it still maps to the page up; else the first tab that does.
		const FString& SubId=Categories[Category].Groups[Sub].NameId;
		int32 FaceTab=ShellFaceTab;
		if(!(FaceTabs[FaceTab].Sub&&SubId==FaceTabs[FaceTab].Sub))
			for(int32 I=0;I<UE_ARRAY_COUNT(FaceTabs);++I)if(FaceTabs[I].Sub&&SubId==FaceTabs[I].Sub){FaceTab=I;break;}
		ShellFaceTab=FaceTab;
		SetInt(FacePage,TEXT("ActiveSub"),FaceTab);
	}
}

void UOKReaderScreen::TickEditorShell()
{
	if(!Editor)return;
	// The outfit field shows the outfit on now, however it was changed (this field, the camera bar, MCP).
	if(UOKCharacterController* G=Controller.Get())if(G->OutfitCombo)
	{
		const FString Now=G->OutfitCombo->GetSelectedOption();
		if(Now!=ShellOutfitShown){ShellOutfitShown=Now;SetText(Editor,TEXT("OutfitType"),Now);}
	}
}

void UOKReaderScreen::HandleShellRoute(const FString& Route)
{
	if(Route==NewFeaturesRoute)
	{
		if(Tab!=0)ShowTab(0);
		bShellNewFeatures=true;
		SyncEditorShell();
		return;
	}
	if(Route.StartsWith(PluginGroupPrefix))
	{
		// A card of the new-features bucket opens its page: the set's new-features category (pages.swisseditor.json,
		// name_id reader.page.new_features) has one sub-page per plugin whose name_id is the card's route. Without that
		// page (another page file) the card is marked and the person is told where the plugin's fields are.
		const FString Key=Route.RightChop(PluginGroupPrefix.Len());
		for(int32 I=0;I<UE_ARRAY_COUNT(Features);++I)if(Key==Features[I].Key)SetInt(NewFeatures,TEXT("ActiveFeature"),I);
		for(int32 I=0;I<Categories.Num();++I)if(Categories[I].NameId==NewFeaturesRoute)
		{
			const int32 Group=Categories[I].Groups.IndexOfByPredicate([&Route](const FGroup& Each){return Each.NameId==Route;});
			if(Group==INDEX_NONE)break;
			bShellNewFeatures=false;
			if(Categories[I].Tab!=Tab)ShowTab(Categories[I].Tab);
			ShowCategory(I,Group);
			return;
		}
		if(UOKCharacterController* G=Controller.Get())
			G->ScreenNote(41,8.f,FColor::White,OKReaderMsg(TEXT("reader.custom.new_feature_where"),OKReaderArgs(TEXT("name"),OKReaderT(*Route))));
		return;
	}
	for(int32 I=0;I<Categories.Num();++I)if(Categories[I].NameId==Route)
	{
		bShellNewFeatures=false;
		// A tile opens the category at its first page, so the face page's tab starts over too (a 化妝 left lit from
		// before would sit over the face-shape page; measured 2026-12-21).
		ShellFaceTab=0;
		if(Categories[I].Tab!=Tab)ShowTab(Categories[I].Tab);
		ShowCategory(I);
		return;
	}
	UE_LOG(LogTemp,Warning,TEXT("ok.ReaderScreen editor shell: no page has the route %s"),*Route);
}

void UOKReaderScreen::HandleShellFaceTab(int32 FaceTab)
{
	if(FaceTab<0||FaceTab>=UE_ARRAY_COUNT(FaceTabs))return;
	ShellFaceTab=FaceTab;
	const TCHAR* SubId=FaceTabs[FaceTab].Sub;
	if(!SubId)
	{
		// A tab with no page (none since the maker's 18 pages came in; kept for a page file that lacks one): the tab is
		// lit and the page up stays, and the person is told.
		SetInt(FacePage,TEXT("ActiveSub"),FaceTab);
		if(UOKCharacterController* G=Controller.Get())
			G->ScreenNote(41,8.f,FColor::White,OKReaderMsg(TEXT("reader.custom.face_tab_no_page"),OKReaderArgs(TEXT("name"),OKReaderT(FaceTabs[FaceTab].WordId))));
		return;
	}
	for(int32 I=0;I<Categories.Num();++I)if(Categories[I].NameId==TEXT("reader.page.face"))
	{
		const int32 Group=Categories[I].Groups.IndexOfByPredicate([SubId](const FGroup& Each){return Each.NameId==SubId;});
		bShellNewFeatures=false;
		if(Categories[I].Tab!=Tab)ShowTab(Categories[I].Tab);
		ShowCategory(I,FMath::Max(0,Group));
		return;
	}
}

void UOKReaderScreen::HandleShellBack(){HandleBackToLauncher();}

void UOKReaderScreen::HandleShellOutfit()
{
	// The handoff's outfit field is a button (its dropdown is the host's to give): it steps to the next outfit, the
	// way the reader's own outfit list would, and the field shows the new name (TickEditorShell).
	UOKCharacterController* G=Controller.Get();
	UComboBoxString* Combo=G?G->OutfitCombo.Get():nullptr;
	if(!Combo||Combo->GetOptionCount()<2)return;
	const int32 Next=(Combo->GetSelectedIndex()+1)%Combo->GetOptionCount();
	const FString Option=Combo->GetOptionAtIndex(Next);
	// The controller ignores a Direct selection (that is how it sets the list itself without reloading), so the switch
	// is asked of it as the person's own pick.
	Combo->SetSelectedIndex(Next);
	G->OnOutfitSelected(Option,ESelectInfo::OnMouseClick);
}
