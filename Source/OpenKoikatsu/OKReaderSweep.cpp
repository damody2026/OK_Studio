// ok.ReaderSweep <category> [png]: every control of a category's pages operated as a person would, one after another, and
// for each whether the character was opened again (Tools/tests/reader_body_sweep.lua makes the table of it).
//   OK sweep: ui=kk sub=皮膚 kind=slider result=live|reload|refused|skipped busy_ms=0 ms=130 control=...
// `reload`: LoadGeneration moved or a load ran before the next control was touched. `busy_ms`: how long the page was held.
// Of a picker's tiles the first few are pressed, the rest counted (`tiles=`): they are one control with another item.
// png: the picture the overlay page imports; without it its import buttons are skipped (they open a file dialog).
#include "OKReaderScreen.h"
#include "OKReaderUi.h"
#include "OKReaderText.h"
#include "OKCharacterController.h"
#include "OKAppearanceButton.h"
#include "KKPreviewActor.h"
#include "Controls/DreamSlider.h"
#include "Controls/DreamSpinBox.h"
#include "Controls/DreamDropdown.h"
#include "Controls/DreamListView.h"
#include "Controls/DreamTextInput.h"
#include "Controls/DreamToggle.h"
#include "Controls/DreamRadioButton.h"
#include "Controls/DreamButton.h"
#include "Core/Components/DreamWidget.h"
#include "Containers/Ticker.h"
#include "HAL/IConsoleManager.h"

namespace
{
constexpr int32 TilesPressed=3;
constexpr double SweepSettle=.15,SweepLate=1.5,SweepLongest=90.,SweepReady=8.;

struct FSweep
{
	FString Category,Picture,Sub,Control,Kind,Group;
	TArray<FString> Subs;int32 At=-1;
	TSet<FString> Done;TMap<FString,int32> Tiles;
	int32 Generation=0,Live=0,Reloads=0,Refused=0,Skipped=0;
	double Began=0,BusySince=0,Busy=0,NotReadySince=0;bool bWaiting=false,bLoaded=false,bLate=false;
	FString Notice;
};

FString KindOf(const UOKDreamControl& C)
{
	if(Cast<UOKAppearanceButton>(C.Source.Get()))return TEXT("tile");
	return C.Header?TEXT("drawer"):C.Slider?TEXT("slider"):C.Spin?TEXT("number"):C.Radio?TEXT("radio"):C.Toggle?TEXT("switch"):C.Choice||C.List?TEXT("choice"):
		C.Input?TEXT("input"):C.Button?C.Picture&&C.Picture->GetShown()?TEXT("tile"):TEXT("button"):FString();
}
void Say(const FSweep& S,const TCHAR* Result,double Ms,const FString& Note=FString())
{
	UE_LOG(LogTemp,Display,TEXT("OK sweep: ui=%s sub=%s kind=%s result=%s busy_ms=%.0f ms=%.0f control=%s%s"),*OKReaderUi::Active().Name,*S.Sub,*S.Kind,Result,S.Busy*1000.,Ms,*S.Control.Replace(TEXT("\n"),TEXT(" ")),*Note);
}
// Another value than the one it has. False: not a value control, or nothing to try.
bool Another(const UOKDreamControl& C,const FString& Picture,FString& Out)
{
	const auto Moved=[](float V,float Lo,float Hi){const float By=(Hi-Lo)*.2f;return FString::SanitizeFloat(V+By<=Hi?V+By:FMath::Max(Lo,V-By));};
	if(C.Slider){Out=Moved(C.Slider->GetValue(),C.Slider->GetMinValue(),C.Slider->GetMaxValue());return true;}
	if(C.Spin){Out=Moved(C.Spin->GetValue(),C.Spin->GetMinValue(),C.Spin->GetMaxValue());return true;}
	if(C.List){Out=FString::FromInt(C.List->GetSelectedIndex()==0?1:0);return true;}
	if(!C.Input)return false;
	const FString Now=C.Input->GetText();
	if(C.PathName==TEXT("ksox.import_path")){Out=Picture;return !Picture.IsEmpty();}
	if(Now.IsNumeric()){const double V=FCString::Atod(*Now);Out=FString::SanitizeFloat(V>.5?V-.1:V+.1);return true;}
	if(Now.StartsWith(TEXT("#"))){Out=TEXT("#8A9AA6");return true;}
	return false;	// a search field: it filters the page, no value of hers
}

bool Step(FSweep& S)
{
	UOKReaderScreen* Screen=UOKReaderScreen::Shown();UOKCharacterController* G=Screen?Screen->GetController():nullptr;
	if(!G){UE_LOG(LogTemp,Display,TEXT("OK sweep: stopped, no reader screen"));return false;}
	const double Now=FPlatformTime::Seconds();
	const bool bHeld=G->bLoadInFlight||G->bAppearanceBusy||G->bEyeOverlayBusy||!IsValid(G->PreviewActor);
	const bool bReading=!bHeld&&G->PreviewActor->LiveBodyKindsReading();
	if(bHeld&&S.BusySince==0)S.BusySince=Now;
	if(!bHeld&&S.BusySince>0){S.Busy+=Now-S.BusySince;S.BusySince=0;}
	S.bLoaded|=G->bLoadInFlight||G->LoadGeneration!=S.Generation;
	if((bHeld||bReading)&&Now-S.Began<SweepLongest)return true;
	if(Now-S.Began<(S.bLate?SweepLate:SweepSettle))return true;
	if(S.bWaiting)
	{
		// What the reader said to it: a click it turned away changes nothing, and that is no live edit.
		const bool bReload=S.bLoaded;const FString Said=Screen->NoticeState();
		const bool bTold=!bReload&&!Said.IsEmpty()&&Said!=S.Notice;
		// Put aside until 套用: she does not show it, and applying it opens her again.
		const bool bStaged=!bReload&&!G->PendingProperties.IsEmpty();
		if(bStaged)G->OnResetProperties();
		S.bWaiting=false;++(bReload||bStaged?S.Reloads:bTold?S.Refused:S.Live);
		Say(S,bReload?TEXT("reload"):bStaged?TEXT("staged"):bTold?TEXT("told"):TEXT("live"),(Now-S.Began)*1000.,bTold?TEXT(" (")+Said.Replace(TEXT("\n"),TEXT(" "))+TEXT(")"):FString());
	}
	else if(S.bLate&&S.bLoaded){S.Control=TEXT("(after the page's last control)");S.Kind=TEXT("late");++S.Reloads;Say(S,TEXT("reload"),(Now-S.Began)*1000.);}
	// After an open the page's rows are read again: until then nothing can be edited, whatever is pressed.
	if(!G->CanLiveEdit()||(G->EditorProperties.IsEmpty()&&!G->PropertySource.IsEmpty())){if(S.NotReadySince==0)S.NotReadySince=Now;if(Now-S.NotReadySince<SweepReady)return true;UE_LOG(LogTemp,Display,TEXT("OK sweep waited: nothing of her can be edited live on this page now"));}
	S.NotReadySince=0;S.Notice=Screen->NoticeState();
	S.Generation=G->LoadGeneration;S.bLoaded=false;S.Busy=0;S.Began=Now;
	if(S.At>=0)	// after the last control once more: a page that reads her again brings new ones
	{
		TArray<UOKDreamControl*> All;TArray<FString> Paths;Screen->PageControls(All,Paths);
		// What a drop-down shows (a picker's kinds) is gone through before its next option is chosen.
		for(const bool bChoices:{false,true})for(int32 I=0;I<All.Num();++I)
		{
			UOKDreamControl& C=*All[I];
			if(bool(C.Choice)!=bChoices)continue;
			FString Name=Paths[I]+(C.PathName.IsEmpty()?FString():TEXT(" [")+C.PathName+TEXT("]"));
			Name.ReplaceInline(TEXT("▶ "),TEXT(""));	// the tile chosen now
			const FString Kind=KindOf(C),Target=G->AppearanceTargetKey;
			if(Kind.IsEmpty())continue;
			const bool bOfPicker=Kind==TEXT("tile")||Kind==TEXT("button");
			int32 Option=0;
			if(C.Choice)while(Option<C.Choice->GetOptionCount()&&S.Done.Contains(Kind+Name+FString::FromInt(Option)))++Option;
			const FString Key=Kind+Name+(C.Choice?FString::FromInt(Option):bOfPicker?Target:FString());
			if(S.Done.Contains(Key)||(C.Choice&&Option>=FMath::Min(8,C.Choice->GetOptionCount())))continue;
			S.Done.Add(Key);S.Kind=Kind;S.Control=Name+(C.Choice?FString::Printf(TEXT(" (option %d)"),Option):bOfPicker&&!Target.IsEmpty()?TEXT(" {")+Target+TEXT("}"):FString());
			if(Kind==TEXT("tile")&&++S.Tiles.FindOrAdd(S.Group+Target)>TilesPressed)continue;
			if(Kind==TEXT("drawer")){if(!C.IsOpen())C.Press();return true;}
			// Files: an export writes one, and an import without a path asks for one in a dialog.
			if(C.PathName.EndsWith(TEXT(".export"))||C.GetShownText()==OKReaderT(TEXT("reader.eyeover.body_template"))||C.GetShownText()==OKReaderT(TEXT("reader.eyeover.face_template"))
				||(C.PathName.EndsWith(TEXT(".import"))&&S.Picture.IsEmpty())){++S.Skipped;Say(S,TEXT("skipped"),0,TEXT(" (a file)"));continue;}
			// Material Editor's own window: every material of hers by shader, with file dialogs of its own; not the page's settings.
			if(C.PathName==TEXT("maker.material.open")){++S.Skipped;Say(S,TEXT("skipped"),0,TEXT(" (Material Editor)"));continue;}
			FString To,Why;bool bDid=false;
			if(C.Slider||C.Spin||C.Choice||C.List||C.Input){if(C.Choice)To=FString::FromInt(Option);else if(!Another(C,S.Picture,To)){++S.Skipped;Say(S,TEXT("skipped"),0,TEXT(" (a search field)"));continue;}bDid=C.SetValue(To,&Why);}
			else{if(C.PathName.StartsWith(TEXT("maker.")))S.Group=S.Sub+Name;bDid=C.Toggle&&C.OnToggled?C.SetValue(C.Toggle->GetIsOn()?TEXT("0"):TEXT("1"),&Why):C.Press();}	// a page row that opens another picker
			if(!bDid){++S.Refused;Say(S,TEXT("refused"),0,TEXT(" (")+Why+TEXT(")"));continue;}
			S.bWaiting=true;S.bLate=false;return true;	// the page may be another now
		}
		if(!S.bLate){S.bLate=true;return true;}
	}
	S.bLate=false;
	if(++S.At>=S.Subs.Num())
	{
		int32 Rest=0;for(const auto& T:S.Tiles)Rest+=FMath::Max(0,T.Value-TilesPressed);
		UE_LOG(LogTemp,Display,TEXT("OK sweep: done ui=%s pages=%d live=%d reload=%d refused=%d skipped=%d tiles_not_pressed=%d"),*OKReaderUi::Active().Name,S.Subs.Num(),S.Live,S.Reloads,S.Refused,S.Skipped,Rest);
		return false;
	}
	S.Sub=S.Subs[S.At];S.Group=S.Sub;
	if(Screen->CurrentCategory()!=S.Category)Screen->SelectCategory(S.Category);
	Screen->SelectSub(S.Sub);
	return true;
}
}

static FAutoConsoleCommand ReaderSweepCmd(TEXT("ok.ReaderSweep"),TEXT("ok.ReaderSweep <category> [png] [only this sub]: operate every control of the category's pages; which of them open the character again"),
	FConsoleCommandWithArgsDelegate::CreateLambda([](const TArray<FString>& Args)
	{
		UOKReaderScreen* Screen=UOKReaderScreen::Shown();
		if(!Screen||Args.IsEmpty()){UE_LOG(LogTemp,Display,TEXT("OK sweep: stopped, no reader screen or no category"));return;}
		const auto S=MakeShared<FSweep>();
		S->Category=Args[0];S->Subs=Screen->SubsOf(Args[0]);if(Args.Num()>1&&Args[1]!=TEXT("-"))S->Picture=Args[1];
		if(Args.Num()>2)
		{
			const FString Only=FString::Join(TArrayView<const FString>(Args).RightChop(2),TEXT(" "));	// a page's name has spaces
			S->Subs=S->Subs.FilterByPredicate([&](const FString& Of){return Of==Only;});
		}
		if(auto* G=Screen->GetController())S->Generation=G->LoadGeneration;
		S->Began=FPlatformTime::Seconds();
		FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([S](float){return Step(*S);}));
	}));