#include "OKCardListView.h"
#include "OKReaderText.h"
#include "OKGalleryWidget.h"
#include "OKCardRowButton.h"
#include "Blueprint/WidgetTree.h"
#include "Components/SizeBox.h"
#include "Components/TextBlock.h"
#include "UObject/ConstructorHelpers.h"

UOKCardListView::UOKCardListView(const FObjectInitializer& Initializer):Super(Initializer)
{
 // The row builds its own tree (UOKCardListEntry::RebuildWidget). The editor's list insists on a Blueprint row class
 // (UListViewBase::RebuildWidget, WITH_EDITOR only), so the editor keeps /Game/UI/WBP_CardListEntry; a packaged game
 // does not check and uses the native class, so nothing has to cook that Blueprint. Setting the class only in the
 // editor left packaged games with an empty card wall (2026-11-16, Docs/ERROR_LOG.md).
#if WITH_EDITOR
 static ConstructorHelpers::FClassFinder<UUserWidget> Entry(TEXT("/Game/UI/WBP_CardListEntry"));
 EntryWidgetClass=Entry.Class;
#else
 EntryWidgetClass=UOKCardListEntry::StaticClass();
#endif
 SetSelectionMode(ESelectionMode::None);
 SetScrollbarVisibility(ESlateVisibility::Visible);
}

TSharedRef<SWidget> UOKCardListEntry::RebuildWidget()
{
 if(WidgetTree&&!WidgetTree->RootWidget){
  auto* Size=WidgetTree->ConstructWidget<USizeBox>();Size->SetHeightOverride(32);
  Button=WidgetTree->ConstructWidget<UOKCardRowButton>();
  Label=WidgetTree->ConstructWidget<UTextBlock>();
  Label->SetFont(FCoreStyle::GetDefaultFontStyle("Regular",16));
  Button->SetContent(Label);Size->SetContent(Button);WidgetTree->RootWidget=Size;
  Button->OnClicked.AddDynamic(Button,&UOKCardRowButton::HandleClick);
 }
 RefreshLabel();return Super::RebuildWidget();
}

void UOKCardListEntry::NativeOnListItemObjectSet(UObject* Object)
{
 IUserObjectListEntry::NativeOnListItemObjectSet(Object);
 Item=Cast<UOKCardListItem>(Object);RefreshLabel();
}

void UOKCardListEntry::RefreshLabel()
{
 if(!Button||!Label)return;
 auto* G=Item?Item->Owner.Get():nullptr;
 const bool Valid=G&&G->Entries.IsValidIndex(Item->Index)&&G->CardListView&&G->CardListView->GetItemAt(Item->Index)==Item;
 Button->Owner=Valid?G:nullptr;Button->Index=Valid?Item->Index:INDEX_NONE;
 if(!Valid){Label->SetText(FText::GetEmpty());return;}
 const auto& E=G->Entries[Item->Index];
 // An FString, not a const TCHAR*: the last arm comes from the text table, whose FString ends with
 // this statement (Docs/READER_I18N.md).
 const FString Kind=E.Kind==EKKCardKind::KKS?TEXT("KKS"):E.Kind==EKKCardKind::KK?TEXT("KK"):E.Kind==EKKCardKind::KKSP?FString(TEXT("KKSP")):OKReaderT(TEXT("reader.cards.kind_other"));
 Label->SetText(FText::FromString(FString::Printf(TEXT("%s %s  [%s]  %s"),*E.LastName,*E.FirstName,*Kind,*E.FileName)));
}
