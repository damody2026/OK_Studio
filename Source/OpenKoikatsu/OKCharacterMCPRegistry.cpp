#include "OKCharacterMCPRegistry.h"
#include "OKCharacterController.h"
#include "OKShapeSlider.h"
#include "OKBoneControls.h"
#include "OKPropertyInput.h"
#include "OKReaderMods.h"
#include "OKReaderCharaInfo.h"
#include "OKReaderText.h"
#include "OKReaderAccessoryOps.h"
#include "OKReaderUi.h"
#include "KKPreviewActor.h"
#include "ok_extract.h"
#include "Algo/AnyOf.h"
#include "Blueprint/WidgetTree.h"
#include "Components/CheckBox.h"
#include "Components/ComboBoxString.h"
#include "Components/EditableTextBox.h"
#include "Components/PanelWidget.h"
#include "Components/SizeBox.h"
#include "Components/SpinBox.h"
#include "Components/TextBlock.h"
#include "Serialization/JsonSerializer.h"
#include "UObject/UnrealType.h"

namespace OKCharacterMCPRegistry
{
using FObject=TSharedPtr<FJsonObject>;
static const TCHAR* AxisName(int32 Axis)
{
 static const TCHAR* Names[]={TEXT("scale.x"),TEXT("scale.y"),TEXT("scale.z"),TEXT("length"),TEXT("position.x"),TEXT("position.y"),TEXT("position.z"),TEXT("rotation.x"),TEXT("rotation.y"),TEXT("rotation.z")};
 return Axis<0?TEXT("scale.uniform"):Names[Axis];
}
static FObject Number(const FString& Key,const FString& Label,double Value,double Min,double Max,double Default)
{
 auto P=MakeShared<FJsonObject>();P->SetStringField(TEXT("key"),Key);P->SetStringField(TEXT("label"),Label.IsEmpty()?Key:Label);P->SetStringField(TEXT("kind"),TEXT("number"));
 P->SetNumberField(TEXT("value"),Value);P->SetNumberField(TEXT("min"),Min);P->SetNumberField(TEXT("max"),Max);P->SetNumberField(TEXT("default"),Default);P->SetBoolField(TEXT("supported"),true);P->SetBoolField(TEXT("requires_apply"),false);
 // min／max are the slider's ends. limit_min／limit_max are what Validate refuses outside; these rows (bones, physics,
 // pregnancy, style) keep the hard limit they always had. A row whose data the game does not bound drops them (shape.*).
 P->SetNumberField(TEXT("limit_min"),Min);P->SetNumberField(TEXT("limit_max"),Max);return P;
}
// Controls whose widget carries no text of its own: no checkbox label, no label box beside it, no tooltip. Their
// name in the reader's own words, keyed by the控制項's UPROPERTY name, so `controls` reads as something a person
// (or another agent) understands instead of echoing the key back (walkthrough UI-5,
// Docs/READER_WALKTHROUGH_FINDINGS_20261128.md). AGENTS.md asks that a new control be readable and settable through
// MCP; a key standing in for a label is only half of that. A new control with no on-screen text belongs here.
const TMap<FString,FString>& NamedControls()
{
 static const TMap<FString,FString> Names={
  {TEXT("control.AccessorySlotChoice"),TEXT("飾品欄位")},
  {TEXT("control.AppearanceSearch"),TEXT("外觀搜尋（名稱、編號或模組來源）")},
  {TEXT("control.AppearanceTarget"),TEXT("外觀部位")},
  {TEXT("control.BoneCategoryCombo"),TEXT("骨骼分類")},
  {TEXT("control.CardDirectoryInput"),TEXT("卡片資料夾")},
  {TEXT("control.CardSourceCombo"),TEXT("卡片來源")},
  {TEXT("control.EditorWidthInput"),TEXT("編輯欄寬度")},
  {TEXT("control.FaceOpenSliders.0"),TEXT("眼睛開合")},
  {TEXT("control.FaceOpenSliders.1"),TEXT("眉毛開合")},
  {TEXT("control.GameSceneCombo"),TEXT("遊戲場景")},
  {TEXT("control.GameSourceCombo"),TEXT("遊戲動畫來源")},
  {TEXT("control.GameSourceInput"),TEXT("遊戲動畫來源路徑")},
  {TEXT("control.GazeSliders.0"),TEXT("左眼視線")},
  {TEXT("control.GazeSliders.1"),TEXT("右眼視線")},
  {TEXT("control.GazeSliders.2"),TEXT("視線上下")},
  {TEXT("control.HandCombos.0"),TEXT("左手動作甲")},
  {TEXT("control.HandCombos.1"),TEXT("左手動作乙")},
  {TEXT("control.HandCombos.2"),TEXT("右手動作甲")},
  {TEXT("control.HandCombos.3"),TEXT("右手動作乙")},
  {TEXT("control.MouthOpenSlider"),TEXT("嘴巴開合")},
  {TEXT("control.NicknameBox"),TEXT("暱稱")},
  {TEXT("control.OutfitCombo"),TEXT("服裝")},
  {TEXT("control.OutputDirectoryInput"),TEXT("另存資料夾")},
  {TEXT("control.PairCategoryCombo"),TEXT("配對動作分類")},
  {TEXT("control.PairCombo"),TEXT("配對動作")},
  {TEXT("control.PairSpeedSlider"),TEXT("配對播放速度")},
  {TEXT("control.PairStateCombo"),TEXT("配對狀態")},
  {TEXT("control.PhysicsSoftnessSlider"),TEXT("次要物理：硬度")},
  {TEXT("control.PhysicsTailSlider"),TEXT("次要物理：尾端彈跳")},
  {TEXT("control.PhysicsWeightSlider"),TEXT("次要物理：重量")},
  {TEXT("control.PregnancyPreset"),TEXT("懷孕預設")},
  {TEXT("control.PropertyColorHex"),TEXT("屬性顏色（十六進位）")},
  {TEXT("control.PropertyColorTarget"),TEXT("屬性顏色對象")},
  {TEXT("control.PropertySearch"),TEXT("屬性搜尋")},
  {TEXT("control.SpeechCombo"),TEXT("一般對話台詞")},
  {TEXT("control.SpeechRootInput"),TEXT("語音根目錄")},
  {TEXT("control.StudioCategoryCombo"),TEXT("Studio 動作分類")},
  {TEXT("control.StudioMotionCombo"),TEXT("Studio 動作")},
 };
 return Names;
}
FString Label(UWidget* W)
{
 if(auto* C=Cast<UCheckBox>(W))if(auto* T=Cast<UTextBlock>(C->GetContent()))return T->GetText().ToString();
 if(auto* Parent=W->GetParent())if(Parent->GetChildrenCount()>0)if(auto* Box=Cast<USizeBox>(Parent->GetChildAt(0)))if(auto* T=Cast<UTextBlock>(Box->GetContent()))return T->GetText().ToString();
 return W->GetToolTipText().ToString();
}
static FObject Mods(UOKCharacterController* G)
{
 FObject O;FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(G->EditorModsJson()),O);return O;
}
static FObject BoneData(FObject M,const FString& Name,int32 Outfit)
{
 const FRows* Bones=nullptr;if(!M||!M->TryGetArrayField(TEXT("abm"),Bones))return nullptr;
 for(auto B:*Bones){auto O=B->AsObject();if(O->GetStringField(TEXT("name"))!=Name||O->GetIntegerField(TEXT("location"))>=10)continue;
  const auto& C=O->GetArrayField(TEXT("coord"));const int32 Index=C.Num()==1?0:Outfit;return C.IsValidIndex(Index)?C[Index]->AsObject():nullptr;}
 return nullptr;
}
static double BoneValue(FObject Data,int32 Axis,bool bMaker)
{
 if(!Data)return Axis>=4?0:1;if(Axis==3)return Data->GetNumberField(TEXT("length"));
 const auto& V=Data->GetArrayField(Axis>=7?TEXT("rot"):Axis>=4?TEXT("pos"):TEXT("scale"));
 if(bMaker&&Axis==-1)return (V[0]->AsNumber()+V[1]->AsNumber()+V[2]->AsNumber())/3.;
 return V[Axis<0?0:Axis>=4?(Axis-4)%3:Axis]->AsNumber();
}
FRows Parameters(UOKCharacterController* G,const TSet<FString>* Only)
{
 FRows Rows;auto Add=[&](FObject P){Rows.Add(MakeShared<FJsonValueObject>(P));};
 const auto Asked=[Only](std::initializer_list<const TCHAR*> Groups)
 {
  if(!Only)return true;
  for(const FString& Key:*Only)for(const TCHAR* Group:Groups)if(Key.StartsWith(Group))return true;
  return false;
 };
 const auto Wanted=[Only](const FString& Key)
 {
  int32 Dot=INDEX_NONE;
  return !Only||Only->Contains(Key)||(Key.FindLastChar(TEXT('.'),Dot)&&Only->Contains(Key.Left(Dot)));
 };
 const bool bMakerLayout=OKReaderUi::Active().Style.bMakerLayout;
 if(Asked({TEXT("shape.")}))for(bool Body:{true,false}){const auto& Values=Body?G->Selected.Body.ShapeValueBody:G->Selected.Face.ShapeValueFace;
  for(int32 I=0;I<(Body?44:52);++I){
   FString L;float Min=0.f,Max=1.f;
   for(auto S:G->ShapeSliders)if(S&&S->bBody==Body&&S->Index==I){
    L=Label(S);
    if(bMakerLayout){Min=S->GetMinValue();Max=S->GetMaxValue();}
    break;
   }
   auto P=Number(FString::Printf(TEXT("shape.%s.%d"),Body?TEXT("body"):TEXT("face"),I),L,Values.IsValidIndex(I)?Values[I]:.5,Min,Max,G->ShapeDefault(Body,I));
   // The visible slider has a soft range. Cards and semantic edits may carry any finite value.
   P->SetNumberField(TEXT("step"),0.01);P->SetNumberField(TEXT("decimals"),2);P->SetNumberField(TEXT("display_scale"),100);P->SetStringField(TEXT("unit"),TEXT("%"));
   P->RemoveField(TEXT("limit_min"));P->RemoveField(TEXT("limit_max"));
   P->SetStringField(TEXT("category"),Body?TEXT("body"):TEXT("face"));Add(P);}
 }
 const bool bBones=Asked({TEXT("bone."),TEXT("physics."),TEXT("pregnancy.")});
 const auto M=bBones?Mods(G):FObject();TSet<FString> Available;
 // Diagnostics: pretend these bones are absent from the skeleton, so the "this character has no such bone"
 // branch (supported=false, and `set` refusing that key) can be exercised on a card whose skeleton has them
 // all -- every ABMX bone exists on the stock KKS skeleton, so no test card reaches it.
 static TAutoConsoleVariable<FString> CVarMissingBones(TEXT("ok.PretendBonesMissing"),TEXT(""),
  TEXT("Comma separated bone names to report as absent from the character's skeleton (diagnostics)."));
 TArray<FString> Missing;CVarMissingBones.GetValueOnGameThread().ParseIntoArray(Missing,TEXT(","));
 for(FString& Name:Missing)Name.TrimStartAndEndInline();
 if(bBones&&G->PreviewActor&&G->PreviewActor->Session.IsOpen())for(int32 I=0;I<G->PreviewActor->Session.SkelBoneCount();++I){OkBoneView V{};if(G->PreviewActor->Session.SkelBoneAt(I,V)&&V.name)Available.Add(UTF8_TO_TCHAR(V.name));}
 for(const FString& Name:Missing)if(!Name.IsEmpty())Available.Remove(Name);
 const FString& UiName=OKReaderUi::Active().Name;
 const bool bOriginalMaker=UiName==TEXT("kk")||UiName==TEXT("kks");
 TSet<FString> Seen;
 if(bBones)for(const auto& Def:OKBoneControls)for(const FString Name:{FString(Def.Bone),FString(Def.Right)}){
  if(Name.IsEmpty())continue;const FString Key=TEXT("bone.")+Name+TEXT(".")+AxisName(Def.Axis);if(Seen.Contains(Key))continue;Seen.Add(Key);
  const bool bStandard=&Def < OKBoneControls+OKMakerStandardBoneControlCount||
   (Def.Axis<=3&&FCString::Strcmp(Def.Category,TEXT("BodyHands"))==0);
  const float Max=bOriginalMaker&&G->bMakerBoneRaisedLimits&&bStandard?2.f*Def.Max:Def.Max;
  auto P=Number(Key,Def.Label,BoneValue(BoneData(M,Name,G->OutfitIndex),Def.Axis,bOriginalMaker),Def.Min,Max,Def.Axis>=4?0:1);
  P->SetStringField(TEXT("category"),Def.Category);P->SetStringField(TEXT("bone"),Name);P->SetNumberField(TEXT("axis"),Def.Axis);P->SetBoolField(TEXT("coordinate_specific"),FString(Def.Category)==TEXT("BodySkirtScl"));
  P->SetBoolField(TEXT("supported"),M.IsValid()&&Available.Contains(Name));P->SetStringField(TEXT("unit"),Def.Axis>=7?TEXT("degrees"):Def.Axis>=4?TEXT("source_units"):TEXT("multiplier"));
  if(!Available.Contains(Name))P->SetStringField(TEXT("unsupported_reason"),TEXT("Bone absent from current character skeleton"));Add(P);
 }
 if(bBones)for(auto S:G->BoneSliders)if(S&&(!S->BodyParameter.IsEmpty()||!S->PregnancyParameter.IsEmpty())){
  double V=0;FString Key;
  if(!S->BodyParameter.IsEmpty()){Key=TEXT("physics.")+S->BodyParameter;V=S->BodyParameter==TEXT("bustSoftness")?G->Selected.Body.BustSoftness:G->Selected.Body.BustWeight;}
  else{Key=TEXT("pregnancy.")+S->PregnancyParameter;const FObject* Preg=nullptr;if(M&&M->TryGetObjectField(TEXT("pregnancy"),Preg))(*Preg)->TryGetNumberField(S->PregnancyParameter,V);}
  auto P=Number(Key,Label(S),V,S->GetMinValue(),S->GetMaxValue(),S->BodyParameter.IsEmpty()?0:.5);P->SetBoolField(TEXT("supported"),!S->BodyParameter.IsEmpty()||M.IsValid());Add(P);
 }
 if(Asked({TEXT("style.")}))for(auto S:G->StyleSliders)if(S){auto P=Number(TEXT("style.")+S->StyleParameter,Label(S),S->GetValue(),S->GetMinValue(),S->GetMaxValue(),G->StyleDefault(S->StyleParameter));P->SetStringField(TEXT("category"),TEXT("style"));Add(P);}
 // The reader's own settings and the mods' are none of the card's rows.
 const bool bProperties=!Only||Algo::AnyOf(*Only,[](const FString& Key){return !Key.StartsWith(TEXT("acc_"))&&!Key.StartsWith(TEXT("reader."))&&!Key.StartsWith(TEXT("mod."))&&!Key.StartsWith(TEXT("chara."));});
 if(bProperties)for(auto P:G->EditorProperties){const FString Key=P->GetStringField(TEXT("key"));if(!Wanted(Key))continue;auto Copy=MakeShared<FJsonObject>(*P);
  if(auto* Pending=G->PendingProperties.Find(Key))Copy->SetField(TEXT("value"),*Pending);
  // Range metadata comes with the row (min／max／step／decimals／wrap／default, ok-extract properties.rs). A colour is
  // 0..1. A number without it is marked range_missing and gets no min／max here (Validate then only asks for a finite
  // number); the audit can count which rows have no real range yet.
  const FString Kind=P->GetStringField(TEXT("kind"));
  // A colour component is 0..1 by structure: that is both its slider and its limit.
  if(Kind==TEXT("color")){if(!Copy->HasField(TEXT("min")))Copy->SetNumberField(TEXT("min"),0);if(!Copy->HasField(TEXT("max")))Copy->SetNumberField(TEXT("max"),1);
   if(!Copy->HasField(TEXT("limit_min")))Copy->SetNumberField(TEXT("limit_min"),0);if(!Copy->HasField(TEXT("limit_max")))Copy->SetNumberField(TEXT("limit_max"),1);}
  else if(Kind!=TEXT("bool")&&Kind!=TEXT("parent")&&!(Copy->HasField(TEXT("min"))&&Copy->HasField(TEXT("max"))))Copy->SetBoolField(TEXT("range_missing"),true);
  // A row may arrive already marked unsupported: the card stores that field and we parse it, but nothing applies it,
  // so an edit would change the saved card and nothing else (ok-extract `refuse_unapplied`, e.g. the hair slot
  // transforms). Keep that refusal instead of overwriting it with "supported", so `set` says so rather than
  // performing a silent no-op.
  bool RowSupported=true;P->TryGetBoolField(TEXT("supported"),RowSupported);
  Copy->SetBoolField(TEXT("supported"),RowSupported);Copy->SetBoolField(TEXT("requires_apply"),true);Copy->SetStringField(TEXT("category"),TEXT("properties"));Add(Copy);
 }
 // The mods' reader controls (mod.<id>.<key>) and their apply-on-load switches (reader.mod_apply.<id>).
 for(auto& R:OKReaderMods::Rows(G))Rows.Add(R);
 // The card's own character parameters (chara.*): name, nickname, personality, blood type, birthday, club, voice pitch.
 for(auto& R:OKReaderCharaInfo::Rows(G))Rows.Add(R);
 // The accessory move window's three step sizes (reader.acc_step.*): the reader's own preference, not card data.
 for(auto& R:OKReaderAccessoryOps::Rows(G))Rows.Add(R);
 // A value outside its slider range (an ABMX card, or one set past the slider through the API) is shown as it is and
 // marked, the way the maker shows it with slider unlocker; it is never clamped. Recomputed here because a pending
 // property value replaces the one the row came with.
 for(auto& R:Rows){auto O=R->AsObject();double V,Lo,Hi;bool Wrap=false;O->TryGetBoolField(TEXT("wrap"),Wrap);O->RemoveField(TEXT("out_of_range"));
  if(!Wrap&&O->GetStringField(TEXT("kind"))==TEXT("number")&&O->TryGetNumberField(TEXT("value"),V)&&O->TryGetNumberField(TEXT("min"),Lo)&&O->TryGetNumberField(TEXT("max"),Hi)&&(V<Lo||V>Hi))
   O->SetBoolField(TEXT("out_of_range"),true);}
 return Rows;
}
// A number edit under the row's range metadata: round to `decimals` first, then take a `wrap` value modulo [min,max)
// (359.6 rounds to 360 and wraps to 0). min／max are the slider (a soft range): a value outside is accepted and kept as
// sent, never clamped (the row then says out_of_range); refusing it would make a card's own ABMX value impossible to
// write back. Refused only: a value that is not finite, one outside limit_min／limit_max when the row has them (the
// message names the value sent and, when rounding changed it, the rounded one), and a `choice` value outside its options.
static bool NormalizeNumber(const FObject& P,double N,double& Out,FString& Error)
{
 if(!FMath::IsFinite(N)){Error=TEXT("Value is not a finite number");return false;}
 double V=N;int32 Decimals=-1;if(P->TryGetNumberField(TEXT("decimals"),Decimals)&&Decimals>=0){const double K=FMath::Pow(10.0,(double)FMath::Min(Decimals,9));V=FMath::RoundHalfFromZero(V*K)/K;}
 double Min=0,Max=0;bool Wrap=false;
 if(P->TryGetBoolField(TEXT("wrap"),Wrap)&&Wrap&&P->TryGetNumberField(TEXT("min"),Min)&&P->TryGetNumberField(TEXT("max"),Max)&&Max>Min){V=Min+FMath::Fmod(FMath::Fmod(V-Min,Max-Min)+(Max-Min),Max-Min);}
 double Lo=-TNumericLimits<double>::Max(),Hi=TNumericLimits<double>::Max();P->TryGetNumberField(TEXT("limit_min"),Lo);P->TryGetNumberField(TEXT("limit_max"),Hi);
 if(V<Lo||V>Hi){Error=V==N?FString::Printf(TEXT("Value %g outside allowed range %g..%g"),N,Lo,Hi):FString::Printf(TEXT("Value %g (rounded to %g) outside allowed range %g..%g"),N,V,Lo,Hi);return false;}
 const FRows* Options=nullptr;
 if(P->GetStringField(TEXT("kind"))==TEXT("choice")&&P->TryGetArrayField(TEXT("options"),Options)&&!Options->ContainsByPredicate([&](const TSharedPtr<FJsonValue>& O){double X;return O->AsObject()&&O->AsObject()->TryGetNumberField(TEXT("value"),X)&&X==N;}))
 {Error=FString::Printf(TEXT("Value %g is not one of the options"),N);return false;}
 Out=V;return true;
}
bool Validate(const FObject& P,const TSharedPtr<FJsonValue>& V,FString& Error)
{
 bool Supported=true;P->TryGetBoolField(TEXT("supported"),Supported);if(!Supported){Error=TEXT("Parameter unsupported by current model");return false;}
 auto Base=P->TryGetField(TEXT("value"));if(!V||!Base||V->Type!=Base->Type){Error=TEXT("Wrong value type");return false;}
 if(V->Type==EJson::Number){double Out;if(!NormalizeNumber(P,V->AsNumber(),Out,Error))return false;}
 if(V->Type==EJson::String){if(V->AsString().Len()>4096){Error=TEXT("String too long");return false;}const FRows* Choices=nullptr;if(P->TryGetArrayField(TEXT("choices"),Choices)&&!Choices->ContainsByPredicate([&](auto C){return C->AsString()==V->AsString();})){Error=TEXT("Value absent from choices");return false;}}
 return true;
}
static FObject NewBoneData()
{
 auto O=MakeShared<FJsonObject>();FRows Scale,Zero;for(int32 I=0;I<3;++I){Scale.Add(MakeShared<FJsonValueNumber>(1));Zero.Add(MakeShared<FJsonValueNumber>(0));}
 O->SetArrayField(TEXT("scale"),Scale);O->SetArrayField(TEXT("pos"),Zero);O->SetArrayField(TEXT("rot"),Zero);O->SetNumberField(TEXT("length"),1);return O;
}
bool SetParameters(UOKCharacterController* G,const FRows& Edits,FString& Error)
{
 if(Edits.IsEmpty()||Edits.Num()>256){Error=TEXT("edits must contain 1..256 entries");return false;}
 TMap<FString,FObject> Catalog;for(auto P:Parameters(G))Catalog.Add(P->AsObject()->GetStringField(TEXT("key")),P->AsObject());TSet<FString> Seen;
 for(auto E:Edits){const FObject* O=nullptr;if(!E->TryGetObject(O)||!O||!O->IsValid()){Error=TEXT("Invalid edit object");return false;}FString Key;(*O)->TryGetStringField(TEXT("key"),Key);auto* P=Catalog.Find(Key);
  if(!P||Seen.Contains(Key)){Error=TEXT("Unknown or duplicate key: ")+Key;return false;}Seen.Add(Key);if(!Validate(*P,(*O)->TryGetField(TEXT("value")),Error)){Error+=TEXT(": ")+Key;return false;}
 }
 // The values written are the normalized ones (rounded to decimals, wrapped), not what was sent.
 int32 InterestCount=0;
 for(const int32 Slot:G->Selected.MakerInterests)
 {
  const auto* Row=Catalog.Find(FString::Printf(TEXT("chara.interest.%d"),Slot));
  bool bVisible=true;
  if(Row)(*Row)->TryGetBoolField(TEXT("visible"),bVisible);
  InterestCount+=Row&&bVisible;
 }
 for(const auto& Edit:Edits)
 {
  const auto Row=Edit->AsObject();
  const FString Key=Row->GetStringField(TEXT("key"));
  if(!Key.StartsWith(TEXT("chara.interest.")))continue;
  const bool bBefore=Catalog[Key]->GetBoolField(TEXT("value"));
  const bool bAfter=Row->GetBoolField(TEXT("value"));
  InterestCount+=int32(bAfter)-int32(bBefore);
  if(InterestCount>G->Selected.MakerInterests.Num()){Error=OKReaderT(TEXT("reader.chara.interest_limit"));return false;}
 }
 FRows Normalized;
 for(auto E:Edits){auto O=E->AsObject();const auto V=O->TryGetField(TEXT("value"));double Out;FString Ignored;
  if(V&&V->Type==EJson::Number&&NormalizeNumber(Catalog[O->GetStringField(TEXT("key"))],V->AsNumber(),Out,Ignored)&&Out!=V->AsNumber())
  {auto Copy=MakeShared<FJsonObject>(*O);Copy->SetNumberField(TEXT("value"),Out);Normalized.Add(MakeShared<FJsonValueObject>(Copy));}
  else Normalized.Add(E);
 }
 // Stage all mod changes into a private decoded document. Commit once, before
 // touching body/face or pending property values, so encoding failures are atomic.
 auto M=Mods(G);bool ChangedMods=false;
 for(auto E:Normalized){auto O=E->AsObject();const FString Key=O->GetStringField(TEXT("key"));auto P=Catalog[Key];const auto V=O->TryGetField(TEXT("value"));
  if(Key.StartsWith(TEXT("bone."))){if(!M){Error=TEXT("Cannot decode bone modifiers");return false;}auto Bones=M->GetArrayField(TEXT("abm"));const FString Name=P->GetStringField(TEXT("bone"));const int32 Axis=P->GetIntegerField(TEXT("axis"));FObject Bone;
   for(auto B:Bones)if(B->AsObject()->GetStringField(TEXT("name"))==Name&&B->AsObject()->GetIntegerField(TEXT("location"))<10){Bone=B->AsObject();break;}
   if(!Bone){Bone=MakeShared<FJsonObject>();Bone->SetStringField(TEXT("name"),Name);Bone->SetNumberField(TEXT("location"),1);Bone->SetArrayField(TEXT("coord"),{MakeShared<FJsonValueObject>(NewBoneData())});Bones.Add(MakeShared<FJsonValueObject>(Bone));}
   auto C=Bone->GetArrayField(TEXT("coord"));if(P->GetBoolField(TEXT("coordinate_specific"))&&C.Num()==1){const FString Initial=[](auto Data){FString T;FJsonSerializer::Serialize(Data,TJsonWriterFactory<>::Create(&T));return T;}(C[0]->AsObject().ToSharedRef());while(C.Num()<FMath::Max(7,G->OutfitIndex+1)){FObject Copy;FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Initial),Copy);C.Add(MakeShared<FJsonValueObject>(Copy));}}
   const int32 Index=C.Num()==1?0:G->OutfitIndex;while(C.Num()<=Index)C.Add(MakeShared<FJsonValueObject>(NewBoneData()));auto D=C[Index]->AsObject();
   if(Axis==3)D->SetField(TEXT("length"),V);else{const TCHAR* Field=Axis>=7?TEXT("rot"):Axis>=4?TEXT("pos"):TEXT("scale");auto A=D->GetArrayField(Field);if(Axis<0)for(auto& Item:A)Item=V;else A[Axis>=4?(Axis-4)%3:Axis]=V;D->SetArrayField(Field,A);}
   Bone->SetArrayField(TEXT("coord"),C);M->SetArrayField(TEXT("abm"),Bones);ChangedMods=true;
  }else if(Key.StartsWith(TEXT("pregnancy."))){if(!M){Error=TEXT("Cannot decode pregnancy modifiers");return false;}const FObject* Preg=nullptr;if(!M->TryGetObjectField(TEXT("pregnancy"),Preg)){Error=TEXT("Pregnancy modifier unavailable");return false;}(*Preg)->SetField(Key.Mid(10),V);ChangedMods=true;}
 }
 if(ChangedMods&&!G->CommitEditorMods(M)){Error=TEXT("Modifier encoding failed; batch was not applied");return false;}
 for(auto E:Normalized){auto O=E->AsObject();const FString Key=O->GetStringField(TEXT("key"));const auto V=O->TryGetField(TEXT("value"));
  if(Key.StartsWith(TEXT("shape."))){TArray<FString> Parts;Key.ParseIntoArray(Parts,TEXT("."));G->OnShapeChanged(Parts[1]==TEXT("body"),FCString::Atoi(*Parts[2]),V->AsNumber());}
  // physics.bustSoftness／bustWeight are the body's sliders; the card's own physics rows (physics.hair.back, okPh choices)
  // are properties like the rest and are staged for apply (writing them as body physics dropped them).
  else if(Key.StartsWith(TEXT("physics."))&&Catalog[Key]->GetStringField(TEXT("category"))!=TEXT("properties"))G->OnBodyPhysicsChanged(Key.Mid(8),V->AsNumber());
  else if(Key.StartsWith(TEXT("style."))){for(auto S:G->StyleSliders)if(S&&S->StyleParameter==Key.Mid(6)){S->SetValue(V->AsNumber());S->OnSliderMoved(S->GetValue());}}
  // A mod control goes to its mod; a refusal there is logged (the other edits of the batch already went through).
  else if(OKReaderMods::IsModKey(Key)){FString ModError;if(!OKReaderMods::Set(G,Key,V,ModError))UE_LOG(LogTemp,Warning,TEXT("%s: %s"),*Key,*ModError);}
  else if(OKReaderMods::IsApplyKey(Key))OKReaderMods::SetApplyOnLoad(Key.Mid(17),V->AsBool());
  else if(OKReaderMods::IsAccessorySlotKey(Key))OKReaderMods::SetAccessorySlot(G,int32(V->AsNumber()));
  // chara.*: straight into the card the save writes. A refusal here is reported like a mod control's.
  else if(OKReaderCharaInfo::IsKey(Key)){FString CharaError;if(!OKReaderCharaInfo::Set(G,Key,V,CharaError))UE_LOG(LogTemp,Warning,TEXT("%s: %s"),*Key,*CharaError);}
  else if(OKReaderAccessoryOps::IsStepKey(Key)){FString StepError;if(!OKReaderAccessoryOps::SetStep(G,Key,V,StepError))UE_LOG(LogTemp,Warning,TEXT("%s: %s"),*Key,*StepError);}
  else if(!Key.StartsWith(TEXT("bone."))&&!Key.StartsWith(TEXT("pregnancy.")))G->SetEditorProperty(Key,V);
 }
 for(auto E:Normalized)OKReaderMods::PropertyChanged(G,E->AsObject()->GetStringField(TEXT("key")));	// reader.property_change
 G->ApplyPendingEditorMods();G->SyncShapeSliders();G->RebuildPropertyControls();return true;
}
FRows Controls(UOKCharacterController* G,TMap<FString,UWidget*>* Widgets)
{
 TMap<UWidget*,FString> Names;
 // Controller UPROPERTY names give stable identities independent of widget order.
 for(TFieldIterator<FProperty> It(G->GetClass());It;++It){FProperty* P=*It;
  if(auto* O=CastField<FObjectPropertyBase>(P)){if(auto* W=Cast<UWidget>(O->GetObjectPropertyValue_InContainer(G)))Names.Add(W,TEXT("control.")+P->GetName());}
  else if(auto* A=CastField<FArrayProperty>(P))if(auto* Inner=CastField<FObjectPropertyBase>(A->Inner)){FScriptArrayHelper H(A,A->ContainerPtrToValuePtr<void>(G));for(int32 I=0;I<H.Num();++I)if(auto* W=Cast<UWidget>(Inner->GetObjectPropertyValue(H.GetRawPtr(I))))Names.Add(W,FString::Printf(TEXT("control.%s.%d"),*P->GetName(),I));}
 }
 TArray<UWidget*> All;G->WidgetTree->GetAllWidgets(All);for(auto E:Names)All.AddUnique(E.Key);
 FRows Rows;TSet<FString> Used;
 for(UWidget* W:All){if(!IsValid(W)||W->GetTypedOuter<UOKCharacterController>()!=G)continue;
  // Detailed property rows and bone UI are represented by semantic parameters.
  if(Cast<UOKPropertyInput>(W)||Cast<UOKPropertyParent>(W)||Cast<UOKPropertyToggle>(W)||Cast<UOKPropertyParentChoice>(W))continue;
  if(auto* S=Cast<UOKShapeSlider>(W))if(S->AnimationParameter.IsEmpty())continue;
  if(G->BoneSliders.ContainsByPredicate([W](auto S){return S&&S->ModSide==W;}))continue;
  FString Key=Names.FindRef(W);if(auto* S=Cast<UOKShapeSlider>(W))Key=TEXT("animation.")+S->AnimationParameter;
  bool Stable=!Key.IsEmpty();if(Key.IsEmpty())Key=TEXT("widget.")+W->GetName();
  FObject P;bool Bound=false;
  if(auto* S=Cast<USlider>(W)){P=Number(Key,Label(W),S->GetValue(),S->GetMinValue(),S->GetMaxValue(),S->GetValue());P->RemoveField(TEXT("default"));Bound=S->OnValueChanged.IsBound();}
  else if(auto* C=Cast<UComboBoxString>(W)){P=MakeShared<FJsonObject>();P->SetStringField(TEXT("value"),C->GetSelectedOption());P->SetStringField(TEXT("kind"),TEXT("choice"));FRows Choices;for(int32 I=0;I<C->GetOptionCount();++I)Choices.Add(MakeShared<FJsonValueString>(C->GetOptionAtIndex(I)));P->SetArrayField(TEXT("choices"),Choices);Bound=C->OnSelectionChanged.IsBound();}
  else if(auto* Check=Cast<UCheckBox>(W)){P=MakeShared<FJsonObject>();P->SetBoolField(TEXT("value"),Check->IsChecked());P->SetStringField(TEXT("kind"),TEXT("bool"));Bound=Check->OnCheckStateChanged.IsBound();}
  else if(auto* T=Cast<UEditableTextBox>(W)){P=MakeShared<FJsonObject>();P->SetStringField(TEXT("value"),T->GetText().ToString());P->SetStringField(TEXT("kind"),TEXT("text"));Bound=true;}
  else if(auto* Spin=Cast<USpinBox>(W)){P=Number(Key,Label(W),Spin->GetValue(),Spin->GetMinValue(),Spin->GetMaxValue(),Spin->GetValue());P->RemoveField(TEXT("default"));Bound=Spin->OnValueChanged.IsBound()||Spin->OnValueCommitted.IsBound();}
  if(!P||Used.Contains(Key))continue;Used.Add(Key);P->SetStringField(TEXT("key"),Key);const FString Named=Label(W).IsEmpty()?NamedControls().FindRef(Key):Label(W);P->SetStringField(TEXT("label"),Named.IsEmpty()?Key:Named);P->SetStringField(TEXT("class"),W->GetClass()->GetName());P->SetBoolField(TEXT("stable_key"),Stable);P->SetBoolField(TEXT("supported"),Bound&&W->GetIsEnabled());P->SetBoolField(TEXT("visible"),W->IsVisible());P->SetStringField(TEXT("persistence"),TEXT("editor_callback"));Rows.Add(MakeShared<FJsonValueObject>(P));if(Widgets)Widgets->Add(Key,W);
 }
 Rows.Sort([](auto A,auto B){return A->AsObject()->GetStringField(TEXT("key"))<B->AsObject()->GetStringField(TEXT("key"));});return Rows;
}
bool SetControl(UOKCharacterController* G,const FString& Key,TSharedPtr<FJsonValue> Value,FString& Error)
{
 TMap<FString,UWidget*> Widgets;const auto Rows=Controls(G,&Widgets);FObject P;for(auto R:Rows)if(R->AsObject()->GetStringField(TEXT("key"))==Key){P=R->AsObject();break;}
 if(!P){Error=TEXT("Unknown editor control");return false;}if(!Validate(P,Value,Error))return false;UWidget* W=Widgets[Key];
 if(auto* S=Cast<USlider>(W)){S->SetValue(Value->AsNumber());S->OnValueChanged.Broadcast(Value->AsNumber());}
 else if(auto* C=Cast<UComboBoxString>(W)){auto Changed=C->OnSelectionChanged;C->OnSelectionChanged.Clear();C->SetSelectedOption(Value->AsString());C->OnSelectionChanged=Changed;C->OnSelectionChanged.Broadcast(Value->AsString(),ESelectInfo::OnMouseClick);}
 else if(auto* Check=Cast<UCheckBox>(W)){Check->SetIsChecked(Value->AsBool());Check->OnCheckStateChanged.Broadcast(Value->AsBool());}
 else if(auto* T=Cast<UEditableTextBox>(W)){auto Changed=T->OnTextChanged;T->OnTextChanged.Clear();T->SetText(FText::FromString(Value->AsString()));T->OnTextChanged=Changed;T->OnTextChanged.Broadcast(T->GetText());T->OnTextCommitted.Broadcast(T->GetText(),ETextCommit::OnEnter);}
 else if(auto* Spin=Cast<USpinBox>(W)){Spin->SetValue(Value->AsNumber());Spin->OnValueChanged.Broadcast(Value->AsNumber());Spin->OnValueCommitted.Broadcast(Value->AsNumber(),ETextCommit::OnEnter);}
 G->ApplyPendingEditorMods();return true;
}
}
