#include "OKCharacterController.h"
#include "OKReaderMods.h"
#include "OKReaderText.h"
#include "ProfilingDebugging/CpuProfilerTrace.h"
#include "OKHGShading.h"
#include "OKCharacterMCPRegistry.h"
#include "OKBoneControls.h"
#include "OKCharacterMCPGeometry.h"
#include "OKReaderScreen.h"
#include "OKReaderUi.h"
#include "OKVideoMotionPanel.h"
#include "OKControl.h"
#include "OKStudioGame.h"
#include "KKPreviewActor.h"
#include "OKReaderViewLens.h"
#include "ok_extract.h"
#include "KKCardWorkspace.h"
#include "Blueprint/SlateBlueprintLibrary.h"
#include "Containers/Queue.h"
#include "Containers/Ticker.h"
#include "Camera/CameraComponent.h"
#include "Components/PoseableMeshComponent.h"
#include "Components/EditableTextBox.h"
#include "Components/SizeBox.h"
#include "Components/TextBlock.h"
#include "Components/VerticalBox.h"
#include "Engine/GameViewportClient.h"
#include "Engine/DirectionalLight.h"
#include "HAL/FileManager.h"
#include "ImageUtils.h"
#include "Misc/CommandLine.h"
#include "Misc/CoreDelegates.h"
#include "Misc/Crc.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/JsonSerializer.h"
#include "ShaderCompiler.h"
#include "UnrealClient.h"

using FMCPObject=TSharedPtr<FJsonObject>;
using FMCPRows=TArray<TSharedPtr<FJsonValue>>;
static int32 MCPAppearanceCategory(const FMCPObject& Item)
{
 double Category=0;if(Item->TryGetNumberField(TEXT("category"),Category))return int32(Category);
 const TSharedPtr<FJsonObject>* Entry=nullptr;
 return Item->TryGetObjectField(TEXT("entry"),Entry)?(*Entry)->GetIntegerField(TEXT("category_no")):-1;
}
// The mailbox's file work, on the control thread (OKControl::Every): the game thread only takes a request that came and
// hands over what it has built. One per process, shared by the reader's controller and the 1-on-1 scene's.
struct FOKCharacterMCPBox
{
 FString Root;
 TQueue<TPair<FString,FString>,EQueueMode::Mpsc> Incoming; // id, text (empty: not a valid request)
 TQueue<TPair<FString,FString>,EQueueMode::Mpsc> Outgoing; // file, text
 FCriticalSection Guard;
 FMCPObject Status;
 static void Write(const FString& Path,const FString& Text){if(FFileHelper::SaveStringToFile(Text,*(Path+TEXT(".tmp")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))IFileManager::Get().Move(*Path,*(Path+TEXT(".tmp")),true);}
 void Work()
 {
  for(TPair<FString,FString> Out;Outgoing.Dequeue(Out);)Write(Out.Key,Out.Value);
  FMCPObject Now;{FScopeLock Lock(&Guard);Now=MoveTemp(Status);Status.Reset();}
  if(Now){FString Text;FJsonSerializer::Serialize(Now.ToSharedRef(),TJsonWriterFactory<>::Create(&Text));Write(Root/TEXT("status.json"),Text);}
  TArray<FString> Files;IFileManager::Get().FindFiles(Files,*(Root/TEXT("requests")/TEXT("*.json")),true,false);Files.Sort();
  for(const FString& File:Files){const FString Id=FPaths::GetBaseFilename(File);FGuid Guid;if(Id.Len()!=32||!FGuid::ParseExact(Id,EGuidFormats::Digits,Guid))continue;const FString Path=Root/TEXT("requests")/File,Claim=Path+TEXT(".claimed");if(!IFileManager::Get().Move(*Claim,*Path,false))continue;FString Text;
   // A file just written can be renamed and still not be read for a moment (a virus scanner has it open): read as empty it
   // was answered "Invalid request JSON" (2026-12-23). A second of tries, then it is what it says.
   if(IFileManager::Get().FileSize(*Claim)<=1048576){int32 Tries=0;while(!FFileHelper::LoadFileToString(Text,*Claim,FFileHelper::EHashOptions::None,FILEREAD_Silent)&&++Tries<50){Text.Empty();FPlatformProcess::Sleep(.02f);}
    if(Tries)UE_LOG(LogTemp,Display,TEXT("Character MCP request %s %s after %d tries"),*Id,Tries<50?TEXT("read"):TEXT("not read"),Tries);}
   IFileManager::Get().Delete(*Claim);Incoming.Enqueue({Id,Text});}
 }
};
// The checkout's mailbox (Saved/CharacterMCP) goes to one game at a time: the first takes it with owner.lock, made by
// renaming a file of its own onto that name (a rename onto an existing name fails, so two games cannot both win); every
// other game gets Saved/CharacterMCP/instances/<pid>. Each publishes its folder as "mailbox" (Saved/OKControl). Checking
// the other games' published folders instead raced: two card readers that started together (both held up by a build)
// each saw no one there and both took the shared folder, so a request for one was done by whichever read it first
// (2026-11-16: a load meant for another card reader opened C001 in f-yvonne's). A lock of a game that is gone is taken
// over; the owner removes it when it quits.
static bool OKClaimSharedMailbox(const FString& Shared)
{
 IFileManager& Files=IFileManager::Get();Files.MakeDirectory(*Shared,true);
 const uint32 Self=FPlatformProcess::GetCurrentProcessId();
 const FString Lock=Shared/TEXT("owner.lock"),Mine=Shared/FString::Printf(TEXT("owner.%u.tmp"),Self);
 for(int32 Try=0;Try<2;++Try)
 {
  if(!FFileHelper::SaveStringToFile(FString::FromInt(Self),*Mine))return false;
  if(Files.Move(*Lock,*Mine,false,false,false,true))
  {
   FCoreDelegates::OnEnginePreExit.AddLambda([Lock,Self]{FString Owner;if(FFileHelper::LoadFileToString(Owner,*Lock)&&uint32(FCString::Atoi64(*Owner))==Self)IFileManager::Get().Delete(*Lock,false,true,true);});
   return true;
  }
  Files.Delete(*Mine,false,true,true);
  // Taken: by a running game, or left behind by one that crashed (its pid may now belong to another program).
  FString Owner;FFileHelper::LoadFileToString(Owner,*Lock);
  const uint32 Pid=uint32(FCString::Atoi64(*Owner));
  // GetApplicationName is the full path of the program on Windows.
  const FString Name=Pid?FPaths::GetCleanFilename(FPlatformProcess::GetApplicationName(Pid)):FString();
  const bool bGame=Pid&&FPlatformProcess::IsApplicationRunning(Pid)&&(Name.StartsWith(TEXT("UnrealEditor"))||Name.StartsWith(TEXT("OpenKoikatsu"))||Name.StartsWith(TEXT("StreetSocialCity")));
  if(bGame)return false;
  Files.Delete(*Lock,false,true,true);
 }
 return false;
}
static TSharedRef<FOKCharacterMCPBox> OKCharacterMCPBox()
{
 static TSharedPtr<FOKCharacterMCPBox> Box;
 if(!Box){Box=MakeShared<FOKCharacterMCPBox>();FString Root;
  if(!FParse::Value(FCommandLine::Get(),TEXT("CharacterMCPDir="),Root)){Root=OKControl::Checkout()/TEXT("Saved/CharacterMCP");if(!OKClaimSharedMailbox(Root))Root/=FString::Printf(TEXT("instances/%u"),FPlatformProcess::GetCurrentProcessId());}
  Box->Root=FPaths::ConvertRelativePathToFull(Root);for(const TCHAR* D:{TEXT("requests"),TEXT("responses"),TEXT("images"),TEXT("cards")})IFileManager::Get().MakeDirectory(*(Box->Root/D),true);
  OKControl::Publish(TEXT("mailbox"),Box->Root);OKControl::Every(.02,[Worker=Box]{Worker->Work();});UE_LOG(LogTemp,Display,TEXT("Character MCP mailbox: %s"),*Box->Root);}
 return Box.ToSharedRef();
}
struct FOKCharacterMCPSnapshot { FKKCharacterFile Card; FString Path,Source,Properties,Pending;int32 Outfit=0;bool Independent=false; };
struct FOKCharacterMCPState
{
 FString Root,Session,Identity,RequestId,Action,Source,BeforePath;
 FMCPObject Request;
 double Deadline=0,ReadyAt=0,HeartbeatAt=0,LastRequestAt=-1000;
 // The first frame an open's character was whole on screen (drawn_ms), apart from the reader's other work: see the tick.
 double DrawnAt=0;
 TSharedPtr<FOKCharacterMCPBox> Box;
 FTSTicker::FDelegateHandle StudioTicker;
 FString LoggedOperation;
 uint64 ReadyFrame=0;
 uint32 Fingerprint=0;
 int32 Revision=0,Phase=0,Selection=INDEX_NONE,Outfit=0,View=0,CaptureRevision=0;
 FMCPRows Images;
 FDelegateHandle ShotHandle;
 FIntPoint ShotSize=FIntPoint::ZeroValue;
 FIntRect Crop;
 TArray<FColor> ShotPixels;
 TMap<FString,FOKCharacterMCPSnapshot> Snapshots;
 TMap<TWeakObjectPtr<USceneComponent>,bool> HiddenVisibility;
 TWeakObjectPtr<AKKPreviewActor> CaptureActor;
 bool WasTicking=false,AutoLoadAttempted=false;
 float SavedYaw=0,SavedPitch=0;
 // An answer the appearance server sends back on a later tick (`thumbnails`): the callback cannot Finish the
 // request itself, so it fills this and the next tick answers with it.
 struct FAsyncAnswer { bool Done=false; FMCPObject Result; FString Error; };
 TSharedPtr<FAsyncAnswer,ESPMode::ThreadSafe> Async;
 struct FShapeRamp { int32 Index=INDEX_NONE; float From=0, To=0, Restore=0, Seconds=0; };
 TArray<FShapeRamp> ShapeRamps;
 double ShapeRampOrigin=0;
 int32 ShapeRampIndex=-1, ShapeRampHoldIndex=-1;
 float ShapeRampHoldValue=0;
 // squeeze_set / squeeze_stats: the character's UpdateSqueeze count the answer waits past, and where each region was
 // when a plate was first placed on it (kept, or the plate would follow the flesh it presses).
 struct FSqueezePlace { FVector Apex=FVector::ZeroVector,Axis=FVector::ZeroVector;float Radius=0,Depth=0; };
 TWeakObjectPtr<AKKPreviewActor> SqueezeActor;
 TMap<int32,FSqueezePlace> SqueezePlaces;
 int32 SqueezeRegion=INDEX_NONE;
 float SqueezeSoftness=-1;
 uint64 SqueezeAfter=0;
};
namespace OKCharacterMCP
{
static FString Encode(const FMCPObject& O){FString T;if(O)FJsonSerializer::Serialize(O.ToSharedRef(),TJsonWriterFactory<>::Create(&T));return T;}
// `bCardScanInFlight` 要算在内：扫描中 `Entries` 还是空的，而 `cards_total` 就是 `Entries.Num()`
// ⇒ 不算的话，扫描中的 state 回的是 `cards_total: 0, busy: false`，与「这个资料夹真的没有卡」
// **一模一样**，外部 AI 分不出「还没数完」与「数完是 0」。画面那一侧分得出
// （`OKReaderScreen.cpp` 的 `reader.cards.cards_scanning`），这里补上同一个条件（2026-12-15）。
static bool Busy(UOKCharacterController* G){return G->bCardScanInFlight||G->bLoadInFlight||G->PreparingPreview||G->bPropertyBusy||G->bAppearanceBusy||G->bAnimationPreparing||G->bPortableSaveInFlight||G->bApngCaptureInFlight;}
static FString Source(UOKCharacterController* G){if(auto* C=G->CardSources.Find(G->SelectedIndex))return C->Key;return G->Entries.IsValidIndex(G->SelectedIndex)?G->Entries[G->SelectedIndex].Path:FString();}
static void Refresh(UOKCharacterController* G,FOKCharacterMCPState& S)
{
 if(!IsValid(G->PreviewActor)){if(S.Session.IsEmpty())S.Session=FGuid::NewGuid().ToString(EGuidFormats::Digits);return;}
 const FString I=FString::Printf(TEXT("%d|%d|%d|%s"),G->SelectedIndex,G->OutfitIndex,G->LoadGeneration,G->Entries.IsValidIndex(G->SelectedIndex)?*G->Entries[G->SelectedIndex].Path:TEXT(""));
 if(I!=S.Identity){S.Identity=I;S.Session=FGuid::NewGuid().ToString(EGuidFormats::Digits);++S.Revision;}
 auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("mods"),G->EditorModsJson());O->SetStringField(TEXT("nickname"),G->Selected.Nickname);O->SetArrayField(TEXT("controls"),OKCharacterMCPRegistry::Controls(G));for(auto E:G->PendingProperties)O->SetField(E.Key,E.Value);
 uint32 H=FCrc::StrCrc32(*Encode(O));const auto& B=G->Selected.Body.ShapeValueBody;const auto& F=G->Selected.Face.ShapeValueFace;
 H=HashCombine(H,FCrc::MemCrc32(B.GetData(),B.Num()*sizeof(float)));H=HashCombine(H,FCrc::MemCrc32(F.GetData(),F.Num()*sizeof(float)));H=HashCombine(H,FCrc::MemCrc32(G->ClothesStates,sizeof(G->ClothesStates)));
 if(H!=S.Fingerprint){S.Fingerprint=H;++S.Revision;}
}
static void RestoreCamera(FOKCharacterMCPState& S){if(auto* A=S.CaptureActor.Get()){A->OrbitYaw=S.SavedYaw;A->OrbitPitch=S.SavedPitch;A->ApplyOrbitCamera();A->SetActorTickEnabled(S.WasTicking);}S.CaptureActor.Reset();}
// A refusal also carries `code`, for callers that decide what to do next: "busy" (loading, preparing or saving: retry
// once state shows busy=false; the request itself was fine), "bad_request" (fix the request), "stale" (re-query state),
// "expired", "wrong_screen". A busy reader used to answer a load with "Provide an existing absolute PNG card path",
// which read as a missing card (C025 2026-11-16).
static void Finish(FOKCharacterMCPState& S,FMCPObject Result,const FString& Error=FString(),const TCHAR* Code=nullptr)
{
 if(S.ShotHandle.IsValid()){UGameViewportClient::OnScreenshotCaptured().Remove(S.ShotHandle);S.ShotHandle.Reset();}S.ShotPixels.Reset();
 RestoreCamera(S);auto R=MakeShared<FJsonObject>();R->SetBoolField(TEXT("ok"),Error.IsEmpty());R->SetStringField(TEXT("session"),S.Session);R->SetNumberField(TEXT("revision"),S.Revision);if(Result)R->SetObjectField(TEXT("result"),Result.ToSharedRef());if(!Error.IsEmpty())R->SetStringField(TEXT("error"),Error);if(!Error.IsEmpty()&&Code)R->SetStringField(TEXT("code"),Code);
 S.Box->Outgoing.Enqueue({S.Root/TEXT("responses")/(S.RequestId+TEXT(".json")),Encode(R)});
 S.Request.Reset();S.Phase=0;S.RequestId.Empty();S.Images.Reset();
}
// bFingerprint is for a claimed request. The 0.5 s heartbeat must not take it:
// Refresh decodes the whole KKEx blob and serializes every control, including
// combo option lists, which stalls the game thread and steps stat unitgraph.
static const TCHAR* SqueezeRegions[]={TEXT("bust_L"),TEXT("bust_R"),TEXT("hip_L"),TEXT("hip_R"),TEXT("belly"),TEXT("thigh_L"),TEXT("thigh_R")};
static bool SqueezeNumbers(const FMCPObject& From,const TCHAR* Field,float* Out,int32 Num,bool bNeeded,FString& Error)
{
 const FMCPRows* Row=nullptr;if(!From->HasField(Field)){if(bNeeded)Error=FString::Printf(TEXT("%s is required"),Field);return !bNeeded;}
 bool Good=From->TryGetArrayField(Field,Row)&&Row->Num()==Num;double V=0;
 for(int32 I=0;Good&&I<Num;++I){Good=(*Row)[I]->TryGetNumber(V)&&FMath::IsFinite(V)&&FMath::Abs(V)<1000;if(Good)Out[I]=float(V);}
 if(!Good)Error=FString::Printf(TEXT("%s requires %d numbers"),Field,Num);return Good;
}
static bool SqueezeNumber(const FMCPObject& From,const TCHAR* Field,float& Out,FString& Error)
{
 double V=0;if(!From->HasField(Field))return true;
 if(!From->TryGetNumberField(Field,V)||!FMath::IsFinite(V)||FMath::Abs(V)>=1000){Error=FString::Printf(TEXT("%s must be a number"),Field);return false;}Out=float(V);return true;
}
// Docs/SOFT_BODY_SQUEEZE_PLAN.md 11.3: the colliders themselves, or a plate placed on a region of her body.
static bool SqueezeSet(FOKCharacterMCPState& S,AKKPreviewActor* A,FString& Error)
{
 if(S.SqueezeActor.Get()!=A){S.SqueezeActor=A;S.SqueezePlaces.Reset();S.SqueezeRegion=INDEX_NONE;}
 TArray<FOkSqueezeCollider> List;FOkSqueezeParams Params;int32 Region=INDEX_NONE;
 const FMCPObject* P=nullptr;const FMCPRows* Rows=nullptr;bool Clear=false;S.Request->TryGetBoolField(TEXT("clear"),Clear);
 if(S.Request->TryGetObjectField(TEXT("params"),P)&&!(SqueezeNumber(*P,TEXT("volume_keep"),Params.VolumeKeep,Error)&&SqueezeNumber(*P,TEXT("softness"),Params.Softness,Error)&&SqueezeNumber(*P,TEXT("friction"),Params.Friction,Error)&&SqueezeNumber(*P,TEXT("softness_scale"),Params.SoftnessScale,Error)&&SqueezeNumber(*P,TEXT("press_tau_s"),Params.PressTau,Error)&&SqueezeNumber(*P,TEXT("release_tau_s"),Params.ReleaseTau,Error)&&SqueezeNumber(*P,TEXT("creep"),Params.Creep,Error)&&SqueezeNumber(*P,TEXT("cloth"),Params.Cloth,Error)))return false;
 if(Clear){}
 else if(S.Request->TryGetObjectField(TEXT("place"),P))
 {
  FString Name;(*P)->TryGetStringField(TEXT("region"),Name);
  for(int32 I=0;I<UE_ARRAY_COUNT(SqueezeRegions);++I)if(Name==SqueezeRegions[I])Region=I;
  if(Region==INDEX_NONE){Error=TEXT("region must be bust_L or bust_R");return false;}if(Region>1){Error=TEXT("region not built");return false;}
  float Depth=0,Tilt[2]={},Slide[2]={};FOkSqueezeCollider C;C.Kind=1;C.Id=1;C.Half=FVector3f(.06f,.06f,.005f);C.Radius=.003f;bool Again=false;(*P)->TryGetBoolField(TEXT("reprobe"),Again);
  if(!SqueezeNumber(*P,TEXT("depth_m"),Depth,Error)||!SqueezeNumber(*P,TEXT("radius"),C.Radius,Error)||!SqueezeNumbers(*P,TEXT("tilt_deg"),Tilt,2,false,Error)||!SqueezeNumbers(*P,TEXT("slide_m"),Slide,2,false,Error)||!SqueezeNumbers(*P,TEXT("half"),&C.Half.X,3,false,Error))return false;
  if(Again||!S.SqueezePlaces.Contains(Region)){FOKCharacterMCPState::FSqueezePlace At;
   if(!A->Session.SqueezeProbe(Region,At.Apex,At.Axis,At.Radius,At.Depth)||!At.Axis.Normalize()){Error=TEXT("region not found on her body");return false;}S.SqueezePlaces.Add(Region,At);}
  const auto& At=S.SqueezePlaces[Region];
  // Its face looks along the axis, its own x level, its own y up; tilted about the middle of the face, then slid along itself.
  const FVector X=(FVector(0,1,0)^At.Axis).GetSafeNormal(UE_SMALL_NUMBER,FVector(1,0,0)),Y=At.Axis^X;
  const FQuat Turn=FQuat(FMatrix(X,Y,At.Axis,FVector::ZeroVector))*FQuat(FVector(1,0,0),FMath::DegreesToRadians(Tilt[0]))*FQuat(FVector(0,1,0),FMath::DegreesToRadians(Tilt[1]));
  C.Rotation=FQuat4f(Turn.GetNormalized());C.Center=FVector3f(At.Apex-At.Axis*Depth+Turn.RotateVector(FVector(Slide[0],Slide[1],C.Half.Z)));List.Add(C);
 }
 else if(S.Request->TryGetArrayField(TEXT("colliders"),Rows))
 {
  if(Rows->Num()>64){Error=TEXT("At most 64 colliders");return false;}
  for(const auto& V:*Rows)
  {
   const FMCPObject* O=nullptr;FString Kind;double Id=0;float Rot[4]={0,0,0,1};FOkSqueezeCollider C;
   if(!V->TryGetObject(O)||!(*O)->TryGetStringField(TEXT("kind"),Kind)||(Kind!=TEXT("box")&&Kind!=TEXT("capsule"))){Error=TEXT("A collider's kind must be box or capsule");return false;}
   (*O)->TryGetNumberField(TEXT("id"),Id);C.Id=int32(FMath::Clamp(Id,-1e9,1e9));C.Kind=Kind==TEXT("box")?1:2;
   if(!SqueezeNumbers(*O,TEXT("center"),&C.Center.X,3,true,Error)||!SqueezeNumbers(*O,TEXT("rot"),Rot,4,false,Error)||!SqueezeNumber(*O,TEXT("radius"),C.Radius,Error))return false;
   if(C.Kind==1?!SqueezeNumbers(*O,TEXT("half"),&C.Half.X,3,true,Error):!SqueezeNumber(*O,TEXT("half_length"),C.Half.Y,Error))return false;
   C.Rotation=FQuat4f(Rot[0],Rot[1],Rot[2],Rot[3]);if(C.Rotation.SizeSquared()<1e-6f){Error=TEXT("rot is not a rotation");return false;}C.Rotation.Normalize();List.Add(C);
  }
 }
 else{Error=TEXT("squeeze_set requires colliders, place or clear");return false;}
 for(const FOkSqueezeCollider& C:List)if(C.Radius<0||C.Half.GetMin()<0||(C.Kind==1&&C.Half.GetMin()<=0)||(C.Kind==2&&C.Radius<=0)){Error=TEXT("A collider's sizes must be above 0");return false;}
 S.SqueezeRegion=Region;S.SqueezeSoftness=Params.Softness;A->SetSqueezeColliders(List,Params);return true;
}
static FMCPObject SqueezeStats(FOKCharacterMCPState& S,AKKPreviewActor* A,float CardSoftness)
{
 FOkSqueezeStats T;const bool Read=A->GetSqueezeStats(T);if(!Read||T.bNoBody)return nullptr;
 static IConsoleVariable* On=IConsoleManager::Get().FindConsoleVariable(TEXT("ok.Squeeze"));
 auto R=MakeShared<FJsonObject>();R->SetBoolField(TEXT("enabled"),On&&On->GetInt()!=0);
 const auto N=[&](const TCHAR* Field,double V){R->SetNumberField(Field,V);};
 const auto By=[&](const TCHAR* Field,auto&& Of){auto O=MakeShared<FJsonObject>();for(int32 I=0;I<2;++I)O->SetNumberField(SqueezeRegions[I],double(Of[I]));R->SetObjectField(Field,O);};
 N(TEXT("colliders"),T.Colliders);N(TEXT("body_part"),T.BodyPart);N(TEXT("body_verts"),T.BodyVerts);N(TEXT("solves"),T.Solves);N(TEXT("revision"),T.Revision);
 N(TEXT("contact_verts"),T.ContactVerts);N(TEXT("moved_verts"),T.MovedVerts);By(TEXT("region_verts"),T.RegionVerts);By(TEXT("region_moved"),T.RegionMoved);
 N(TEXT("max_depth_m"),T.MaxDepth);N(TEXT("max_move_m"),T.MaxMove);N(TEXT("residual_depth_m"),T.ResidualDepth);N(TEXT("cap_m"),T.Cap);
 N(TEXT("dent_volume_m3"),T.DentVolume);N(TEXT("bulge_volume_m3"),T.BulgeVolume);By(TEXT("region_volume_m3"),T.RegionVolume);By(TEXT("region_rest_m3"),T.RegionRest);
 N(TEXT("prepare_ms"),T.PrepareMs);N(TEXT("solve_ms"),T.SolveMs);R->SetBoolField(TEXT("set_shown"),T.bSetShown);N(TEXT("uploads"),T.Uploads);N(TEXT("upload_ms"),T.UploadMs);
 N(TEXT("softness"),S.SqueezeActor.Get()==A&&S.SqueezeSoftness>=0?S.SqueezeSoftness:CardSoftness);
 // What the last solve used: the one above times params.softness_scale, held to 0..1.5 (0 while nothing was solved).
 N(TEXT("softness_used"),T.Softness);
 // What is drawn, behind max_move_m by the lag of her skin, and how much of a long press has built up (0..1).
 N(TEXT("filtered_move_m"),T.FilteredMove);N(TEXT("creep_charge"),T.CreepCharge);
 // Friction (params.friction): how far the held skin goes along with a sliding collider, and how much of it slides off.
 N(TEXT("tangent_mean_m"),T.TangentMean);N(TEXT("tangent_max_m"),T.TangentMax);N(TEXT("slipping_verts"),T.SlippingVerts);
 // Her clothes over her pressed skin (params.cloth below 0: left where they are): the garments that lie on it and those that
 // cannot follow, their vertices moved now, the garments whose moves are drawn, and her skin standing out past its cloth.
 N(TEXT("cloth_parts"),T.ClothParts);N(TEXT("cloth_moved_verts"),T.ClothMovedVerts);N(TEXT("cloth_unfollowed_parts"),T.ClothUnfollowed);N(TEXT("cloth_shown"),T.ClothShown);
 N(TEXT("cloth_poke_verts"),T.ClothPoke);N(TEXT("cloth_poke_rest"),T.ClothPokeRest);N(TEXT("cloth_ms"),T.ClothMs);
 if(const auto* At=S.SqueezeActor.Get()==A?S.SqueezePlaces.Find(S.SqueezeRegion):nullptr)
 {
  auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("region"),SqueezeRegions[S.SqueezeRegion]);
  const auto Three=[](const FVector& V){return FMCPRows{MakeShared<FJsonValueNumber>(V.X),MakeShared<FJsonValueNumber>(V.Y),MakeShared<FJsonValueNumber>(V.Z)};};
  O->SetArrayField(TEXT("apex"),Three(At->Apex));O->SetArrayField(TEXT("axis"),Three(At->Axis));O->SetNumberField(TEXT("radius_m"),At->Radius);O->SetNumberField(TEXT("depth_extent_m"),At->Depth);R->SetObjectField(TEXT("place"),O);
 }
 return R;
}
static FMCPObject State(UOKCharacterController* G,FOKCharacterMCPState& S,bool bFingerprint=true)
{
 if(bFingerprint)Refresh(G,S);auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("session"),S.Session);R->SetNumberField(TEXT("revision"),S.Revision);R->SetStringField(TEXT("screen"),G->bOkStudioOpen?TEXT("studio"):G->InteractionWidget||G->bInteractionOnly||G->GetVisibility()==ESlateVisibility::Collapsed?TEXT("interaction"):G->bModelLayout?TEXT("edit"):TEXT("cards"));R->SetNumberField(TEXT("cards_total"),G->Entries.Num());R->SetNumberField(TEXT("selected_index"),G->SelectedIndex);R->SetStringField(TEXT("card"),G->Entries.IsValidIndex(G->SelectedIndex)?G->Entries[G->SelectedIndex].Path:FString());R->SetNumberField(TEXT("outfit"),G->OutfitIndex);R->SetBoolField(TEXT("busy"),Busy(G));R->SetNumberField(TEXT("pending_properties"),G->PendingProperties.Num());R->SetStringField(TEXT("status"),Busy(G)?TEXT("busy"):G->PendingProperties.IsEmpty()?TEXT("applied"):TEXT("staged"));
 if(G->AnimationStatus)R->SetStringField(TEXT("animation_status"),G->AnimationStatus->GetText().ToString());if(G->PairStatus)R->SetStringField(TEXT("pair_status"),G->PairStatus->GetText().ToString());
 if(UOKStudioGame* Studio=G->bOkStudioOpen&&(bFingerprint||FPlatformTime::Seconds()-S.LastRequestAt<60)?UOKStudioGame::Get():nullptr){TSharedPtr<FJsonObject> Ui;if(FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Studio->UiStateJson()),Ui)&&Ui)R->SetObjectField(TEXT("studio"),Ui);}
 if(G->VideoMotionPanel){R->SetStringField(TEXT("video_status"),G->VideoMotionPanel->StatusText());R->SetBoolField(TEXT("video_importing"),G->VideoMotionPanel->IsImporting());}R->SetStringField(TEXT("selected_clip"),G->SelectedGameClip);
 R->SetBoolField(TEXT("partner_loaded"),IsValid(G->PartnerActor)&&G->PartnerActor->Session.IsOpen());R->SetBoolField(TEXT("partner_loading"),G->bPartnerLoadInFlight);
 if(IsValid(G->PartnerActor)){R->SetNumberField(TEXT("partner_pose_mode"),G->PartnerActor->PoseMode);R->SetBoolField(TEXT("partner_ticking"),G->PartnerActor->IsActorTickEnabled());R->SetNumberField(TEXT("partner_anim_phase"),G->PartnerActor->AnimPhase);}
 if(IsValid(G->PreviewActor))R->SetNumberField(TEXT("anim_phase"),G->PreviewActor->AnimPhase);
 // 挂到别的饰品那一格（okAp）：**与画面独立的那个读数**。
 // 「画面上看得到」若是唯一证据，那一格就只有一个证据 —— 画面可以因为任何别的原因看起来对。
 // `rows` ＝ 这一套收进来的条目数；`solved` ＝ 其中真的拿到父饰品解算後挂点的那几个。
 if(IsValid(G->PreviewActor)&&G->PreviewActor->Session.IsOpen()){
  const FString AccParents=G->PreviewActor->Session.AccessoryParentsJson();
  if(!AccParents.IsEmpty()){TSharedPtr<FJsonObject> Parsed;
   const TSharedRef<TJsonReader<>> Reader=TJsonReaderFactory<>::Create(AccParents);
   if(FJsonSerializer::Deserialize(Reader,Parsed)&&Parsed.IsValid()){
    // **那个部件最後落在哪，要由画它的那一侧说。**
    // Rust 的 `attach_xyz` 说的是「挂点算出来是多少」，而 `solved:1` 说的是「交接发生了」——
    // **两者都不是「被画出来的那个东西在那里」**（2026-12-11 栽过两次：`rows:1 solved:0`
    // 「读到了没挂上」，以及截图看不出差别那次）。这里报 component 自己的世界位置。
    // `drawn_role` 是那个索引对不对的 sanity check（对上了就该是 accessory 那一类）。
    // UE 侧的 part 数：与 Rust 的 `parts_len` 对不上，这两个索引就不是同一个空间。
    Parsed->SetNumberField(TEXT("drawn_parts_num"),G->PreviewActor->Parts.Num());
    {TArray<TSharedPtr<FJsonValue>> Roles;
     for(const FKKLoadedPart& P:G->PreviewActor->Parts)Roles.Add(MakeShared<FJsonValueString>(P.Role));
     Parsed->SetArrayField(TEXT("drawn_roles"),Roles);}
    const TArray<TSharedPtr<FJsonValue>>* Entries=nullptr;
    if(Parsed->TryGetArrayField(TEXT("entries"),Entries)&&Entries)
     for(const TSharedPtr<FJsonValue>& V:*Entries){
      const TSharedPtr<FJsonObject>* E=nullptr; if(!V.IsValid()||!V->TryGetObject(E)||!E) continue;
      // **按 role ＋ 第几个找，不要用序号**：两边的 part 序列不是同一个空间
      // （2026-12-11 实机：Rust 54 个、UE 53 个，UE 少一个 head ⇒ 从那之後整段差 1
      // ⇒ 我用序号读到的一直是隔壁那个部件）。
      auto FindByRoleNth=[&](const FString& Role,int32 Nth)->int32{
       int32 Seen=0;
       for(int32 i=0;i<G->PreviewActor->Parts.Num();++i){
        if(G->PreviewActor->Parts[i].Role!=Role) continue;
        if(Seen==Nth) return i;
        ++Seen;}
       return INDEX_NONE;};
      // **刚性子饰品没有 `part_role`／`part_nth`**（Rust 的 `parts_of_accessory_slot`
      // 只收 runtime 的）⇒ 用序号与 role 都找不到它。**而骨名是分得开的那个键**：
      // (i) 那一半把刚性子的 `rigid_follow_bone` 改成了那根饰品骨 ⇒ 按它找。
      // 刚性饰品的位置**就是 component 的 transform**（不是顶点）⇒ 这里的尺是 component 位置。
      {
       FString OkApBone;
       if((*E)->TryGetStringField(TEXT("bone"),OkApBone) && !OkApBone.IsEmpty())
       {
        TArray<TSharedPtr<FJsonValue>> Rigids;
        for(const FKKLoadedPart& Rig:G->PreviewActor->Parts)
        {
         if(Rig.RigidFollowBone.IsNone()||Rig.RigidFollowBone.ToString()!=OkApBone) continue;
         if(!IsValid(Rig.Comp)) continue;
         const FVector RLoc=Rig.Comp->GetComponentLocation();
         const FVector RBounds=Rig.Comp->Bounds.Origin;
         TSharedPtr<FJsonObject> O=MakeShared<FJsonObject>();
         O->SetStringField(TEXT("comp"),Rig.Comp->GetName());
         O->SetStringField(TEXT("role"),Rig.Role);
         O->SetNumberField(TEXT("loc_z"),RLoc.Z);
         O->SetNumberField(TEXT("bounds_z"),RBounds.Z);
         // **这才是验跟随的那把尺**（2026-12-11）：component 原点（材料点）在
         // **跟随骨的局部座标系**里的位置。`bounds_z` 是 AABB 的中心，
         // **它会随姿势变形 ⇒ 它对骨的距离不是不变量**（那个「1 mm」是两帧姿势接近）。
         FVector LocalCm;
         if(G->PreviewActor->RigidFollowLocalOffset(Rig,LocalCm)){
          TArray<TSharedPtr<FJsonValue>> L;
          for(double Lv:{LocalCm.X,LocalCm.Y,LocalCm.Z}) L.Add(MakeShared<FJsonValueNumber>(Lv));
          O->SetArrayField(TEXT("bone_local_cm"),L);}
         // **同一根骨、两个取样时刻**：这一笔用 apply 当时存下的那一份骨矩阵。
         // 两笔若差 3-4 mm，那个「漂」是取样时刻的差，不是跟随的误差。
         FVector StoredCm;
         if(G->PreviewActor->RigidFollowLocalOffsetStored(Rig,StoredCm)){
          TArray<TSharedPtr<FJsonValue>> Ls;
          for(double Sv:{StoredCm.X,StoredCm.Y,StoredCm.Z}) Ls.Add(MakeShared<FJsonValueNumber>(Sv));
          O->SetArrayField(TEXT("bone_local_at_apply_cm"),Ls);}
         // **第三把尺**：同一个点、同一份骨矩阵，而参考系不经过 `FTransform`
         // ⇒ 与上面那一笔相比，就分得开「摆放错了」与「尺的参考系丢了 shear」。
         FVector ExactCm;
         if(G->PreviewActor->RigidFollowLocalOffsetStoredExact(Rig,ExactCm)){
          TArray<TSharedPtr<FJsonValue>> Le;
          for(double Ev:{ExactCm.X,ExactCm.Y,ExactCm.Z}) Le.Add(MakeShared<FJsonValueNumber>(Ev));
          O->SetArrayField(TEXT("bone_local_at_apply_exact_cm"),Le);}
         Rigids.Add(MakeShared<FJsonValueObject>(O));
        }
        (*E)->SetArrayField(TEXT("rigid_on_bone"),Rigids);
       }
      }
      FString PartRole; int32 Nth=-1;
      if(!(*E)->TryGetStringField(TEXT("part_role"),PartRole)||!(*E)->TryGetNumberField(TEXT("part_nth"),Nth)) continue;
      const int32 Index=FindByRoleNth(PartRole,Nth);
      if(!G->PreviewActor->Parts.IsValidIndex(Index)) continue;
      (*E)->SetNumberField(TEXT("drawn_index"),Index);
      const FKKLoadedPart& Part=G->PreviewActor->Parts[Index];
      (*E)->SetStringField(TEXT("drawn_role"),Part.Role);
      // **第三个索引空间的验钞机**：UE 的 `Parts` 与 Rust 的 `parts` 对不对齐，
      // 在这之前没人验过。名字对得上才算这个索引是同一个东西。
      if(IsValid(Part.Comp))(*E)->SetStringField(TEXT("drawn_comp"),Part.Comp->GetName());
      if(!IsValid(Part.Comp)) continue;
      // **component 的变换说不了话**：runtime 饰品的位置**在顶点里**
      // （UE 侧那段注解讲死了：「Runtime accessories already contain the animated socket
      // transform in their vertices」）⇒ 它的 component location 几乎永远是原点
      // （2026-12-11 实测 `[0, 0, -1.24]`）。**画出来那团在哪，要问包围盒。**
      const FVector Loc=Part.Comp->Bounds.Origin;
      TArray<TSharedPtr<FJsonValue>> Xyz;
      Xyz.Add(MakeShared<FJsonValueNumber>(Loc.X));
      Xyz.Add(MakeShared<FJsonValueNumber>(Loc.Y));
      Xyz.Add(MakeShared<FJsonValueNumber>(Loc.Z));
      (*E)->SetArrayField(TEXT("drawn_xyz"),Xyz);
      (*E)->SetStringField(TEXT("drawn_follow_bone"),Part.RigidFollowBone.IsNone()?TEXT(""):Part.RigidFollowBone.ToString());
      // 父饰品自己画在哪：若父的 drawn 在头附近而挂点远高於它，错的是**挂点的空间**。
      FString TRole; int32 TNth=-1;
      if((*E)->TryGetStringField(TEXT("target_role"),TRole)&&(*E)->TryGetNumberField(TEXT("target_part_nth"),TNth)){
       const int32 TIndex=FindByRoleNth(TRole,TNth);
       (*E)->SetNumberField(TEXT("target_drawn_index"),TIndex);
       if(G->PreviewActor->Parts.IsValidIndex(TIndex)){
       const FKKLoadedPart& TPart=G->PreviewActor->Parts[TIndex];
       if(IsValid(TPart.Comp)){const FVector TLoc=TPart.Comp->Bounds.Origin;
        TArray<TSharedPtr<FJsonValue>> TXyz;
        TXyz.Add(MakeShared<FJsonValueNumber>(TLoc.X));
        TXyz.Add(MakeShared<FJsonValueNumber>(TLoc.Y));
        TXyz.Add(MakeShared<FJsonValueNumber>(TLoc.Z));
        (*E)->SetArrayField(TEXT("target_drawn_xyz"),TXyz);}}}
     }
    R->SetObjectField(TEXT("accessory_parents"),Parsed);}}}
 if(G->PropertyStatus)R->SetStringField(TEXT("property_status"),G->PropertyStatus->GetText().ToString());if(G->AppearanceStatus)R->SetStringField(TEXT("appearance_status"),G->AppearanceStatus->GetText().ToString());if(G->LightingFilterStatus)R->SetStringField(TEXT("filter_status"),G->LightingFilterStatus->GetText().ToString());
 // What this card carries that the property editor cannot reach yet: KKEx sections ok-extract does not know. An
 // audit reads this instead of having to diff the card by hand, and a new one shows up on the first card that has it.
 // `unknown_plugin_sections_status`: no_card (nothing selected), not_read (this card／outfit's properties were not read
 // yet; a list from the previous card is not shown), unsupported (ok-extract's reply had no such field: this build lacks
 // the producer), read. Only "read" carries the list, and there an empty list is a real 0.
 {const FString Status=G->UnknownPluginSectionsStatus();	// the reader audit shows the same value (OKReaderScreen audit)
  R->SetStringField(TEXT("unknown_plugin_sections_status"),Status);
  if(Status==TEXT("read")){FMCPRows Unknown;for(const FString& S2:G->EditorUnknownPluginSections)Unknown.Add(MakeShared<FJsonValueString>(S2));R->SetArrayField(TEXT("unknown_plugin_sections"),Unknown);}}
 FMCPRows States;for(int32 I=0;I<9;++I)States.Add(MakeShared<FJsonValueNumber>(G->ClothesStates[I]));R->SetArrayField(TEXT("clothing_states"),States);
 if(auto* V=G->GetWorld()->GetGameViewport())if(V->Viewport){auto Size=V->Viewport->GetSizeXY();R->SetNumberField(TEXT("viewport_width"),Size.X);R->SetNumberField(TEXT("viewport_height"),Size.Y);}
 if(UOKReaderScreen* Screen=G->ReaderScreen){auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("tab"),Screen->CurrentTab());O->SetStringField(TEXT("category"),Screen->CurrentCategory());O->SetNumberField(TEXT("left_width"),Screen->GetLeftWidth());O->SetStringField(TEXT("ui"),OKReaderUi::ActiveName());R->SetObjectField(TEXT("screen"),O);}
 // Which interface is up even when it is the legacy UMG one, which has no screen object to report (OKReaderUi.h).
 else R->SetStringField(TEXT("reader_ui"),OKReaderUi::ActiveName());
 auto* A=G->PreviewActor.Get();if(!A)return R;R->SetNumberField(TEXT("pose_mode"),A->PoseMode);R->SetBoolField(TEXT("preview_ticking"),A->IsActorTickEnabled());auto Waiting=MakeShared<FJsonObject>();Waiting->SetBoolField(TEXT("mods_dirty"),G->bEditorModsDirty);Waiting->SetBoolField(TEXT("shape_dirty"),A->bShapeDirty);Waiting->SetBoolField(TEXT("materials_ready"),A->bPlaybackMaterialsReady);Waiting->SetBoolField(TEXT("shaders_compiling"),GShaderCompilingManager&&GShaderCompilingManager->IsCompiling());R->SetObjectField(TEXT("settling"),Waiting);auto C=MakeShared<FJsonObject>();C->SetNumberField(TEXT("yaw"),A->OrbitYaw);C->SetNumberField(TEXT("pitch"),A->OrbitPitch);C->SetNumberField(TEXT("distance"),A->OrbitDistance);C->SetArrayField(TEXT("focus"),{MakeShared<FJsonValueNumber>(A->OrbitFocus.X),MakeShared<FJsonValueNumber>(A->OrbitFocus.Y),MakeShared<FJsonValueNumber>(A->OrbitFocus.Z)});if(const UCameraComponent* Lens=OKReaderViewLens(A)){C->SetStringField(TEXT("projection"),Lens->ProjectionMode==ECameraProjectionMode::Orthographic?TEXT("orthographic"):TEXT("perspective"));C->SetNumberField(TEXT("ortho_width"),Lens->OrthoWidth);}if (const ADirectionalLight* Key = A->StudioKeyLight.Get())
 {
  if (const UCameraComponent* Lens = OKReaderViewLens(A))
   C->SetNumberField(TEXT("key_light_alignment"), FVector::DotProduct(Key->GetActorForwardVector(), Lens->GetForwardVector()));
 }
 R->SetObjectField(TEXT("camera"),C);R->SetBoolField(TEXT("sweep_active"),A->bProductSweep);R->SetBoolField(TEXT("sweep_latched"),A->bProductLightLatched);R->SetStringField(TEXT("sweep_ramp"),A->ProductRampLabel);R->SetNumberField(TEXT("sweep_slots"),A->ProductRampSlots);return R;
}
static void Page(UOKCharacterController* G,FOKCharacterMCPState& S,const FMCPRows& All,const TCHAR* Field=TEXT("parameters"))
{
 FString Query;S.Request->TryGetStringField(TEXT("query"),Query);double Offset=0,Limit=100;S.Request->TryGetNumberField(TEXT("offset"),Offset);S.Request->TryGetNumberField(TEXT("limit"),Limit);
 if(!FMath::IsFinite(Offset)||!FMath::IsFinite(Limit)||Offset<0||Offset>1000000||Limit<1||Limit>500||Offset!=FMath::FloorToDouble(Offset)||Limit!=FMath::FloorToDouble(Limit)){Finish(S,nullptr,TEXT("Invalid pagination"));return;}
 FMCPRows Rows;int32 Count=0;
 for(auto P:All){
  auto O=P->AsObject();FString Key,L;O->TryGetStringField(TEXT("key"),Key);O->TryGetStringField(TEXT("label"),L);
  // The name in the reader's language -- the same words the screen draws. ok-extract sends `label_id` (素材格) or
  // `label_ids` (詳細屬性, one id per path segment) and keeps `label` as the fallback, so without this the caller
  // would read Traditional Chinese while the screen says something else, and `query` would match the wrong one.
  const bool bFromTable=O->HasField(TEXT("label_id"))||O->HasField(TEXT("label_ids"));
  if(bFromTable)L=OKReaderLabelOf(O);
  if(!Query.IsEmpty()&&!Key.Contains(Query)&&!L.Contains(Query))continue;
  if(Count>=int32(Offset)&&Rows.Num()<int32(Limit)){
   if(!bFromTable)Rows.Add(P);
   else{
    auto Said=MakeShared<FJsonObject>(*O);Said->SetStringField(TEXT("label"),L);
    // A choice row's options have their own ids (the physics solvers, the sleeve kinds): the screen says them
    // in the reader's language, so the answer must too -- a caller picking by `label` would otherwise be
    // reading one language while the screen shows another.
    const TArray<TSharedPtr<FJsonValue>>* Options=nullptr;
    if(Said->TryGetArrayField(TEXT("options"),Options)&&Options){
     FMCPRows Spoken;
     for(const auto& Option:*Options){const auto Ob=Option->AsObject();if(!Ob.IsValid()){Spoken.Add(Option);continue;}
      auto Copy=MakeShared<FJsonObject>(*Ob);Copy->SetStringField(TEXT("label"),OKReaderLabelOf(Ob));Spoken.Add(MakeShared<FJsonValueObject>(Copy));}
     Said->SetArrayField(TEXT("options"),Spoken);
    }
    Rows.Add(MakeShared<FJsonValueObject>(Said));}
  }
  ++Count;
 }
 auto R=State(G,S);R->SetArrayField(Field,Rows);R->SetNumberField(TEXT("total"),Count);R->SetNumberField(TEXT("next_offset"),int32(Offset)+Rows.Num());
 if(S.Action==TEXT("catalog")){FMCPRows Targets;for(auto T:G->AppearanceTargets){auto Said=MakeShared<FJsonObject>(*T);Said->SetStringField(TEXT("label"),OKReaderLabelOf(T));Targets.Add(MakeShared<FJsonValueObject>(Said));}R->SetArrayField(TEXT("targets"),Targets);}Finish(S,R);
}
// The eye detail pages (眼部縮放2 / 眼睛) read as one page each: the UI draws a page from a single answer
// instead of asking per row. Every row is the semantic parameter of the same name, so what is read here and
// what `set` writes are the same thing (same key, same range, same validation); nothing is duplicated.
static const TCHAR* OKEyeShapeLabel(int32 Index)
{
 static const TCHAR* Labels[]={TEXT("上眼瞼形狀 1"),TEXT("上眼瞼形狀 2"),TEXT("上眼瞼形狀 3"),
  TEXT("下眼瞼形狀 1"),TEXT("下眼瞼形狀 2"),TEXT("下眼瞼形狀 3"),TEXT("眼睛上下"),TEXT("眼睛水平位置"),
  TEXT("眼睛前後"),TEXT("眼睛角度"),TEXT("眼睛寬度"),TEXT("眼睛長度"),TEXT("眼頭左右位置"),TEXT("眼尾上下位置")};
 return Index>=24&&Index<=37?Labels[Index-24]:TEXT("");
}
static const TCHAR* OKEyeBoneGroupLabel(const FString& Bone)
{
 if(Bone==TEXT("cf_J_Eye_tz"))return TEXT("雙眼球");
 if(Bone==TEXT("cf_J_Eye_rz_L"))return TEXT("眼球 縮放 1");
 if(Bone==TEXT("cf_J_Eye_tx_L"))return TEXT("眼球 縮放 2");
 return TEXT("");
}
static FMCPObject OKEyePage(UOKCharacterController* G,const FString& Page,const FMCPRows& All)
{
 TMap<FString,FMCPObject> ByKey;
 for(auto P:All)ByKey.Add(P->AsObject()->GetStringField(TEXT("key")),P->AsObject());
 auto Row=[&ByKey](const FString& Key)->FMCPObject{if(auto* Found=ByKey.Find(Key))return MakeShared<FJsonObject>(**Found);return nullptr;};
 auto Out=MakeShared<FJsonObject>();Out->SetStringField(TEXT("page"),Page);
 if(Page==TEXT("eye_scale2"))
 {
  // One group per bone pair, rows in the ABMX order (uniform scale, scale X/Y/Z, position X/Y/Z, rotation X/Y/Z).
  TArray<FString> Order;TMap<FString,FMCPRows> Rows;TMap<FString,FString> Right;
  for(const auto& Def:OKBoneControls)
  {
   if(FString(Def.Category)!=TEXT("FaceEyes2"))continue;
   const FString Bone(Def.Bone),Pair(Def.Right);
   if(!Order.Contains(Bone)){Order.Add(Bone);Rows.Add(Bone,FMCPRows());Right.Add(Bone,Pair);}
   const TCHAR* Axis=Def.Axis<0?TEXT("scale.uniform"):Def.Axis==3?TEXT("length"):nullptr;
   static const TCHAR* Names[]={TEXT("scale.x"),TEXT("scale.y"),TEXT("scale.z"),TEXT("length"),
    TEXT("position.x"),TEXT("position.y"),TEXT("position.z"),TEXT("rotation.x"),TEXT("rotation.y"),TEXT("rotation.z")};
   const FString AxisName=Axis?FString(Axis):FString(Names[Def.Axis]);
   for(int32 Side=0;Side<2;++Side)
   {
    const FString Name=Side==0?Bone:Pair;if(Name.IsEmpty())continue;
    auto R=Row(TEXT("bone.")+Name+TEXT(".")+AxisName);if(!R)continue;
    R->SetStringField(TEXT("axis_name"),AxisName);
    R->SetStringField(TEXT("side"),Pair.IsEmpty()?TEXT("both"):Side==0?TEXT("left"):TEXT("right"));
    R->SetStringField(TEXT("group"),Bone);
    Rows[Bone].Add(MakeShared<FJsonValueObject>(R));
   }
  }
  FMCPRows Groups;
  for(const FString& Bone:Order)
  {
   auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("key"),Bone);
   const FString Label=OKEyeBoneGroupLabel(Bone);O->SetStringField(TEXT("label"),Label.IsEmpty()?Bone:Label);
   O->SetStringField(TEXT("bone_left"),Bone);O->SetStringField(TEXT("bone_right"),Right[Bone]);
   O->SetBoolField(TEXT("paired"),!Right[Bone].IsEmpty());O->SetArrayField(TEXT("rows"),Rows[Bone]);
   Groups.Add(MakeShared<FJsonValueObject>(O));
  }
  Out->SetArrayField(TEXT("groups"),Groups);
  return Out;
 }
 // The eyes page: the fourteen face shape sliders, then the kind pickers, then the colour/pupil properties.
 FMCPRows Shapes;
 for(int32 I=24;I<=37;++I)
 {
  auto R=Row(FString::Printf(TEXT("shape.face.%d"),I));if(!R)continue;
  FString Label;R->TryGetStringField(TEXT("label"),Label);
  if(Label.IsEmpty()||Label==R->GetStringField(TEXT("key")))R->SetStringField(TEXT("label"),OKEyeShapeLabel(I));
  R->SetNumberField(TEXT("index"),I);Shapes.Add(MakeShared<FJsonValueObject>(R));
 }
 Out->SetArrayField(TEXT("shapes"),Shapes);
 static const int32 Categories[]={408,409,407,410,411,412,413,401};
 FMCPRows Targets;
 for(auto T:G->AppearanceTargets)
 {
  double Category=-1;T->TryGetNumberField(TEXT("category"),Category);
  bool Wanted=false;for(int32 C:Categories)if(int32(Category)==C)Wanted=true;
  if(!Wanted)continue;
  auto O=MakeShared<FJsonObject>(*T);const FString Key=T->GetStringField(TEXT("key"));
  if(const FString* Selected=G->AppearanceSelectedKeys.Find(Key))O->SetStringField(TEXT("current"),*Selected);
  // Without a source game the catalogue is empty, so the kind grids have nothing to draw: say so instead of
  // showing empty grids (the shared base library is not a catalogue, see READER_UI_APPEARANCE_API.md section 0).
  int32 Count=0;for(auto Item:G->AppearanceItems)if(MCPAppearanceCategory(Item)==int32(Category))++Count;
  O->SetNumberField(TEXT("items"),Count);O->SetBoolField(TEXT("applies"),Count>0);
  // What the screen says, in the reader's language: `label_id` (and `label_args`) come straight from
  // ok-extract and stay in the row, so a caller can resolve the name itself; `key` is the identity either way.
  O->SetStringField(TEXT("label"),OKReaderLabelOf(T));
  if(Count==0)
 {
  const FString Problem=G->GameRootProblem();
  O->SetStringField(TEXT("unsupported_reason"),Problem.IsEmpty()
   ?TEXT("No candidates of this kind in the source game catalogue")
   :FString::Printf(TEXT("No source game catalogue: %s"),*Problem));
 }
  Targets.Add(MakeShared<FJsonValueObject>(O));
 }
 Out->SetArrayField(TEXT("targets"),Targets);
 // The catalogue is read when the appearance page is first entered; until then there is nothing to draw,
 // and an empty list would read as "no kinds". The UI reads catalog (or enters that page) once, then asks again.
 Out->SetBoolField(TEXT("targets_available"),!G->AppearanceTargets.IsEmpty());
 if(G->AppearanceTargets.IsEmpty())
 {
  const FString EyeProblem=G->GameRootProblem();
  Out->SetStringField(TEXT("targets_reason"),EyeProblem.IsEmpty()
   ?TEXT("Appearance catalogue not read yet; call catalog first")
   :FString::Printf(TEXT("No source game catalogue: %s"),*EyeProblem));
 }
 FMCPRows Properties;
 for(auto P:All)
 {
  auto O=P->AsObject();const FString Key=O->GetStringField(TEXT("key"));
  if(!Key.StartsWith(TEXT("face.")))continue;
  if(!Key.Contains(TEXT("pupil"))&&!Key.Contains(TEXT("hl"))&&!Key.Contains(TEXT("white")))continue;
  Properties.Add(MakeShared<FJsonValueObject>(MakeShared<FJsonObject>(*O)));
 }
 Out->SetArrayField(TEXT("properties"),Properties);
 return Out;
}
// The other picker pages (眉毛／髮型／飾品) read as one page each, the same shape as eye_page: this says which
// kinds a page has, what the card has in each of them now, and how many cells the grid will hold. The cells
// themselves stay on the paged `catalog` (target + offset/limit) and their pictures on `thumbnails` (<=48 per
// call), because one page can hold thousands of candidates and sending them all would be a megabyte of JSON
// the UI cannot draw at once anyway.
static FMCPObject OKAppearanceTargetRow(UOKCharacterController* G,const FMCPObject& T)
{
 auto O=MakeShared<FJsonObject>(*T);
 const FString Key=T->GetStringField(TEXT("key"));const int32 Category=T->GetIntegerField(TEXT("category"));
 int32 Count=0;for(auto Item:G->AppearanceItems)if(MCPAppearanceCategory(Item)==Category)++Count;
 O->SetNumberField(TEXT("items"),Count);O->SetBoolField(TEXT("applies"),Count>0);
 // What the screen says, in the reader's language: `label_id` (and `label_args`) come straight from
 // ok-extract and stay in the row, so a caller can resolve the name itself; `key` is the identity either way.
 O->SetStringField(TEXT("label"),OKReaderLabelOf(T));
 // No source game means no catalogue for this kind: say so rather than showing an empty grid (the shared
 // base library is not a catalogue, see READER_UI_APPEARANCE_API.md section 0).
 if(Count==0)O->SetStringField(TEXT("unsupported_reason"),TEXT("No source game catalogue for this kind"));
 if(const FString* Selected=G->AppearanceSelectedKeys.Find(Key))O->SetStringField(TEXT("current"),*Selected);
 if(const TSharedPtr<FJsonObject>* Card=G->AppearanceCurrent.Find(Key))if(Card->IsValid())O->SetObjectField(TEXT("current_card"),*Card);
 return O;
}
static FMCPObject OKAppearancePage(UOKCharacterController* G,const FString& Page)
{
 auto Out=MakeShared<FJsonObject>();Out->SetStringField(TEXT("page"),Page);
 Out->SetBoolField(TEXT("targets_available"),!G->AppearanceTargets.IsEmpty());
 if(G->AppearanceTargets.IsEmpty())
 {
  const FString Problem=G->GameRootProblem();
  Out->SetStringField(TEXT("targets_reason"),Problem.IsEmpty()
   ?TEXT("Appearance catalogue not read yet; call catalog first")
   :FString::Printf(TEXT("No source game catalogue: %s"),*Problem));
 }
 // `current_card` (what the card file holds) comes from the catalogue read, and applying an item makes a new
 // working card without re-reading it. Say when it is older than the card now open instead of handing the UI
 // the previous card's value as if it were current; `current` (what was applied) is always up to date.
 const FString Open=G->Entries.IsValidIndex(G->SelectedIndex)?G->Entries[G->SelectedIndex].Path:FString();
 const bool Stale=G->AppearanceCatalogPath!=Open||G->AppearanceCatalogOutfit!=G->OutfitIndex;
 Out->SetBoolField(TEXT("current_card_stale"),Stale);
 if(Stale)Out->SetStringField(TEXT("current_card_reason"),TEXT("Catalogue was read for another card or outfit; call catalog to refresh what the card holds"));
 if(Page==TEXT("accessory"))
 {
  // The slots this card really has: the catalogue's accessory targets (the original twenty plus whatever
  // extra slots the card's KKEx block holds), not a fixed list.
  TArray<int32> Slots;TMap<int32,FString> Labels;TMap<int32,FMCPRows> Kinds;TMap<int32,FString> Holding;
  for(auto T:G->AppearanceTargets)
  {
   const FString Key=T->GetStringField(TEXT("key"));if(!Key.StartsWith(TEXT("accessory")))continue;
   int32 Under=INDEX_NONE;if(!Key.FindChar(TEXT('_'),Under))continue;
   const FString Number=Key.Mid(9,Under-9);if(!Number.IsNumeric())continue;
   const int32 Slot=FCString::Atoi(*Number);
   if(!Slots.Contains(Slot))
   {
    Slots.Add(Slot);Kinds.Add(Slot,FMCPRows());
    // The slot's own name, built from its number: cutting the label at 「：」 only worked while every reader read
    // Traditional Chinese (2026-11-30, the appearance labels moved into the text tables).
    Labels.Add(Slot,OKReaderMsg(Slot<20?TEXT("reader.appearance.accessory_slot"):TEXT("reader.appearance.accessory_slot_extra"),
     OKReaderArgs(TEXT("n"),Slot+1)));
   }
   Kinds[Slot].Add(MakeShared<FJsonValueObject>(OKAppearanceTargetRow(G,T)));
   if(const TSharedPtr<FJsonObject>* Card=G->AppearanceCurrent.Find(Key))if(Card->IsValid())
   {
    FString Name;if((*Card)->TryGetStringField(TEXT("name"),Name)&&!Name.IsEmpty())Holding.Add(Slot,Name);
   }
  }
  Slots.Sort();
  FMCPRows Rows;
  for(int32 Slot:Slots)
  {
   auto O=MakeShared<FJsonObject>();O->SetNumberField(TEXT("slot"),Slot);
   O->SetStringField(TEXT("label"),Labels[Slot]);O->SetStringField(TEXT("scope"),FString::Printf(TEXT("accessory%d_"),Slot));
   const FString* Worn=Holding.Find(Slot);
   O->SetBoolField(TEXT("used"),Worn!=nullptr);if(Worn)O->SetStringField(TEXT("holding"),*Worn);
   O->SetArrayField(TEXT("kinds"),Kinds[Slot]);
   Rows.Add(MakeShared<FJsonValueObject>(O));
  }
  Out->SetArrayField(TEXT("slots"),Rows);
  return Out;
 }
 static const TCHAR* Eyebrow[]={TEXT("eyebrow")};
 static const TCHAR* Hair[]={TEXT("hair0"),TEXT("hair1"),TEXT("hair2"),TEXT("hair3"),TEXT("hair_gloss")};
 FMCPRows Targets;
 for(auto T:G->AppearanceTargets)
 {
  const FString Key=T->GetStringField(TEXT("key"));bool Wanted=false;
  if(Page==TEXT("eyebrow"))for(const TCHAR* K:Eyebrow)if(Key==K)Wanted=true;
  if(Page==TEXT("hair"))for(const TCHAR* K:Hair)if(Key==K)Wanted=true;
  if(Wanted)Targets.Add(MakeShared<FJsonValueObject>(OKAppearanceTargetRow(G,T)));
 }
 Out->SetArrayField(TEXT("targets"),Targets);
 return Out;
}
static bool Settled(UOKCharacterController* G,FOKCharacterMCPState& S)
{
 // Progressive material replacement invalidates the readiness flag. Drive its
 // nonblocking preparation/fence path so a settled editor can become ready.
 if(Busy(G)||G->bEditorModsDirty||G->PreviewActor->bShapeDirty||!G->PreviewActor->PreparePlaybackMaterials(false)||(GShaderCompilingManager&&GShaderCompilingManager->IsCompiling())){S.ReadyAt=0;return false;}if(!S.ReadyAt){S.ReadyAt=FPlatformTime::Seconds();S.ReadyFrame=GFrameCounter;return false;}return GFrameCounter>=S.ReadyFrame+4&&FPlatformTime::Seconds()-S.ReadyAt>=.3;
}
static void Capture(UOKCharacterController* G,FOKCharacterMCPState& S)
{
 Refresh(G,S);if(S.Action==TEXT("views")&&S.CaptureRevision!=S.Revision){Finish(S,nullptr,TEXT("Character edited during three-view capture; retry"));return;}
 auto* Client=G->GetWorld()->GetGameViewport();auto* V=Client?Client->Viewport:nullptr;if(!V){Finish(S,nullptr,TEXT("Rendered viewport unavailable"));return;}const FIntPoint Size=V->GetSizeXY();FIntRect Rect(0,0,Size.X,Size.Y);FString Target=TEXT("preview");S.Request->TryGetStringField(TEXT("target"),Target);
 // The DreamGUI reader screen draws the 3D view between its panels; the UMG preview area under it is collapsed then.
 float ViewLeft=0.f,ViewRight=0.f,ViewTop=0.f;
 if(Target==TEXT("preview")&&G->ReaderScreen&&G->ReaderScreen->ViewSpan(FVector2D(Size),ViewLeft,ViewRight,ViewTop))Rect=FIntRect(FMath::CeilToInt(ViewLeft),FMath::CeilToInt(ViewTop),FMath::FloorToInt(ViewRight),Size.Y);
 else if(Target==TEXT("preview")){if(!G->PreviewSpace){Finish(S,nullptr,TEXT("Preview area unavailable"));return;}const auto Geo=G->PreviewSpace->GetCachedGeometry();FVector2D A,B,Unused;USlateBlueprintLibrary::AbsoluteToViewport(G,Geo.LocalToAbsolute(FVector2D::ZeroVector),A,Unused);USlateBlueprintLibrary::AbsoluteToViewport(G,Geo.LocalToAbsolute(Geo.GetLocalSize()),B,Unused);Rect=FIntRect(FMath::CeilToInt(A.X),FMath::CeilToInt(A.Y),FMath::FloorToInt(B.X),FMath::FloorToInt(B.Y));}
 else if(Target==TEXT("rect")){const FMCPObject* R=nullptr;if(!S.Request->TryGetObjectField(TEXT("rect"),R)){Finish(S,nullptr,TEXT("rect is required"));return;}double X,Y,W,H;if(!(*R)->TryGetNumberField(TEXT("x"),X)||!(*R)->TryGetNumberField(TEXT("y"),Y)||!(*R)->TryGetNumberField(TEXT("width"),W)||!(*R)->TryGetNumberField(TEXT("height"),H)||!FMath::IsFinite(X)||!FMath::IsFinite(Y)||!FMath::IsFinite(W)||!FMath::IsFinite(H)||X<0||Y<0||W<1||H<1||X+W>Size.X||Y+H>Size.Y){Finish(S,nullptr,TEXT("rect must be within viewport pixels"));return;}Rect=FIntRect(int32(X),int32(Y),int32(X+W),int32(Y+H));}
 else if(Target!=TEXT("viewport")){Finish(S,nullptr,TEXT("Unknown screenshot target"));return;}
 Rect.Clip(FIntRect(0,0,Size.X,Size.Y));if(Rect.Width()<1||Rect.Height()<1||int64(Rect.Width())*Rect.Height()>16777216){Finish(S,nullptr,TEXT("Invalid or oversized capture area"));return;}
 if(S.Phase!=5){
  if(FScreenshotRequest::IsScreenshotRequested()||UGameViewportClient::OnScreenshotCaptured().IsBound()){Finish(S,nullptr,TEXT("Another screenshot consumer is active; retry"));return;}
  S.Crop=Rect;S.ShotPixels.Reset();const FString Id=S.RequestId;
  S.ShotHandle=UGameViewportClient::OnScreenshotCaptured().AddWeakLambda(G,[G,Id](int32 W,int32 H,const TArray<FColor>& Data){if(G->CharacterMCP&&G->CharacterMCP->RequestId==Id){auto& Pending=*G->CharacterMCP;Pending.ShotSize=FIntPoint(W,H);Pending.ShotPixels=Data;}});
  bool ShowUI=false;S.Request->TryGetBoolField(TEXT("ui"),ShowUI);FScreenshotRequest::RequestScreenshot(S.Root/TEXT("images")/(S.RequestId+TEXT(".capture.png")),ShowUI,false,false);S.Phase=5;return;
 }
 if(S.ShotPixels.IsEmpty())return;
 UGameViewportClient::OnScreenshotCaptured().Remove(S.ShotHandle);S.ShotHandle.Reset();Rect=S.Crop;
 if(S.ShotSize.X<Rect.Max.X||S.ShotSize.Y<Rect.Max.Y||S.ShotPixels.Num()!=S.ShotSize.X*S.ShotSize.Y){Finish(S,nullptr,TEXT("Viewport resized during capture"));return;}
 if(!S.ShotPixels.ContainsByPredicate([First=S.ShotPixels[0]](FColor P){return P!=First;})){Finish(S,nullptr,TEXT("Empty render capture; viewport not ready"));return;}
 TArray<FColor> Pixels;Pixels.Reserve(Rect.Width()*Rect.Height());for(int32 Y=Rect.Min.Y;Y<Rect.Max.Y;++Y)Pixels.Append(S.ShotPixels.GetData()+Y*S.ShotSize.X+Rect.Min.X,Rect.Width());S.ShotPixels.Reset();
 TArray64<uint8> PNG;FImageUtils::PNGCompressImageArray(Rect.Width(),Rect.Height(),Pixels,PNG);const FString File=S.RequestId+FString::Printf(TEXT("_%d.png"),S.View),Path=S.Root/TEXT("images")/File;if(!FFileHelper::SaveArrayToFile(PNG,*(Path+TEXT(".tmp")))||!IFileManager::Get().Move(*Path,*(Path+TEXT(".tmp")),true)){Finish(S,nullptr,TEXT("Cannot save screenshot"));return;}
 auto R=State(G,S);R->SetStringField(TEXT("image"),File);R->SetNumberField(TEXT("width"),Rect.Width());R->SetNumberField(TEXT("height"),Rect.Height());R->SetNumberField(TEXT("x"),Rect.Min.X);R->SetNumberField(TEXT("y"),Rect.Min.Y);
 if(S.Action!=TEXT("views")){Finish(S,R);return;}R->SetStringField(TEXT("view"),S.View==0?TEXT("front"):S.View==1?TEXT("side"):TEXT("back"));S.Images.Add(MakeShared<FJsonValueObject>(R));++S.View;if(S.View==3){auto Result=State(G,S);Result->SetArrayField(TEXT("images"),S.Images);Finish(S,Result);return;}FString Side;S.Request->TryGetStringField(TEXT("side"),Side);G->PreviewActor->OrbitYaw=S.View==1?(Side==TEXT("left")?90:-90):180;G->PreviewActor->ApplyOrbitCamera();S.Phase=2;S.ReadyAt=0;
}
static void Camera(UOKCharacterController* G,FOKCharacterMCPState& S)
{
 auto* A=G->PreviewActor.Get();
 // Every field this action reads, plus the mailbox envelope: a field it does not read is an error, not silently
 // ignored (projection/ortho_width once went to a lens nothing rendered through, 2026-12-02).
 static const TSet<FString> Known={TEXT("action"),TEXT("session"),TEXT("revision"),TEXT("timeout_s"),TEXT("deadline"),TEXT("from"),
  TEXT("yaw"),TEXT("pitch"),TEXT("distance"),TEXT("focus"),TEXT("projection"),TEXT("ortho_width"),TEXT("tpose"),TEXT("hide_hair"),TEXT("hide_clothes"),TEXT("hide_accessories")};
 for(const auto& Field:S.Request->Values){const FString Key(*Field.Key);if(!Known.Contains(Key)){Finish(S,nullptr,FString::Printf(TEXT("Unknown camera field: %s"),*Key));return;}}
 const UCameraComponent* ViewLens=OKReaderViewLens(A);
 if(!ViewLens&&(S.Request->HasField(TEXT("projection"))||S.Request->HasField(TEXT("ortho_width")))){Finish(S,nullptr,TEXT("No view camera to set projection/ortho_width on"));return;}
 double Y=A->OrbitYaw,P=A->OrbitPitch,D=A->OrbitDistance,W=ViewLens?ViewLens->OrthoWidth:200;FVector Focus=A->OrbitFocus;S.Request->TryGetNumberField(TEXT("yaw"),Y);S.Request->TryGetNumberField(TEXT("pitch"),P);S.Request->TryGetNumberField(TEXT("distance"),D);S.Request->TryGetNumberField(TEXT("ortho_width"),W);
 const FMCPRows* F=nullptr;if(S.Request->TryGetArrayField(TEXT("focus"),F)){if(F->Num()!=3){Finish(S,nullptr,TEXT("focus requires three numbers"));return;}for(int32 I=0;I<3;++I){double N;if(!(*F)[I]->TryGetNumber(N)||!FMath::IsFinite(N)||FMath::Abs(N)>100000){Finish(S,nullptr,TEXT("Invalid focus"));return;}Focus[I]=N;}}
 FString Projection;S.Request->TryGetStringField(TEXT("projection"),Projection);if(!FMath::IsFinite(Y)||!FMath::IsFinite(P)||!FMath::IsFinite(D)||!FMath::IsFinite(W)||Y< -360||Y>360||P< -80||P>80||D<10||D>5000||W<1||W>10000||(!Projection.IsEmpty()&&Projection!=TEXT("orthographic")&&Projection!=TEXT("perspective"))){Finish(S,nullptr,TEXT("Camera values outside range"));return;}
 bool T=false;S.Request->TryGetBoolField(TEXT("tpose"),T);if(T)G->OnPoseTpose();A->OrbitYaw=Y;A->OrbitPitch=P;A->OrbitDistance=D;A->OrbitFocus=Focus;if(ViewLens){const FString LensError=OKApplyReaderLens(A,Projection,W);if(!LensError.IsEmpty()){Finish(S,nullptr,LensError);return;}}
 // A part is drawn by its own component, its skeletal follower (KKSessionPart_N) or, when it has one, a morph
 // component (KKMorphPart_N, the follower under it stays hidden): ApplyTears' lookup. Followers alone missed parts
 // drawn by the morph component (hide_hair hid nothing, 2026-12-02).
 for(const auto Pair:{TPair<const TCHAR*,const TCHAR*>(TEXT("hide_hair"),TEXT("hair")),{TEXT("hide_clothes"),TEXT("clothes")},{TEXT("hide_accessories"),TEXT("acc")}}){bool Hide;if(!S.Request->TryGetBoolField(Pair.Key,Hide))continue;
  TSet<int32> Indices;TArray<USceneComponent*> Components;
  // Hair is also an accessory worn as the hairstyle (role "accessory", the game's hair shader or a hair/_kami mesh):
  // portable_hair.rs native_hair. Matching roles that start with "hair" alone found no part on C063/C064/C002/C010,
  // whose hair is all accessories (2026-12-04); hide_accessories keeps hiding every accessory, hair ones included.
  auto IsHair=[A](const FKKLoadedPart& Part){if(Part.Role.StartsWith(TEXT("hair")))return true;if(!Part.Role.StartsWith(TEXT("acc")))return false;
   if(Part.ShaderKind==1||Part.ShaderKind==10)return true;OkMeshView View{};if(!A->Session.PartAt(Part.SessionIndex,View)||!View.name)return false;
   const FString Name=FString(UTF8_TO_TCHAR(View.name)).ToLower();return Name.Contains(TEXT("hair"))||Name.Contains(TEXT("_kami"));};
  for(auto& Part:A->Parts)if(FCString::Strcmp(Pair.Value,TEXT("hair"))==0?IsHair(Part):Part.Role.StartsWith(Pair.Value)){Indices.Add(Part.SessionIndex);if(Part.Comp)Components.AddUnique(Part.Comp);}
  TInlineComponentArray<UPrimitiveComponent*> Drawn(A);
  for(UPrimitiveComponent* C:Drawn)for(const FName& Tag:C->ComponentTags){const FString Text=Tag.ToString();int32 Index=-1;
   if(Text.StartsWith(TEXT("KKSessionPart_")))Index=FCString::Atoi(*Text.Mid(14));else if(Text.StartsWith(TEXT("KKMorphPart_")))Index=FCString::Atoi(*Text.Mid(12));
   if(Index>=0&&Indices.Contains(Index)){Components.AddUnique(C);break;}}
  for(auto Follow:A->SkelFollowers)if(Follow)for(int32 Index:Indices)if(Follow->ComponentHasTag(*FString::Printf(TEXT("KKSessionPart_%d"),Index))){Components.AddUnique(Follow);break;}
  UE_LOG(LogTemp,Display,TEXT("OKCharacterMCP camera %s=%d parts=%d components=%d"),Pair.Key,Hide?1:0,Indices.Num(),Components.Num());
  if(Indices.Num()>0&&Components.Num()==0){Finish(S,nullptr,FString::Printf(TEXT("%s: %d parts but no component draws them"),Pair.Key,Indices.Num()));return;}
  for(auto* C:Components){if(Hide){if(!S.HiddenVisibility.Contains(C))S.HiddenVisibility.Add(C,C->IsVisible());C->SetVisibility(false,true);}else if(auto* Original=S.HiddenVisibility.Find(C)){C->SetVisibility(*Original,true);S.HiddenVisibility.Remove(C);}}
 }
 A->ApplyOrbitCamera();++S.Revision;S.Phase=4;S.ReadyAt=0;
}
}

static void DriveShapeRamp(UOKCharacterController* G,FOKCharacterMCPState& S)
{
 const double Elapsed=FPlatformTime::Seconds()-S.ShapeRampOrigin;
 auto Apply=[&](int32 Index,float Value){
  if(S.ShapeRampHoldIndex==Index&&FMath::IsNearlyEqual(S.ShapeRampHoldValue,Value,0.00005f))return;
  G->OnShapeChanged(true,Index,Value);S.ShapeRampHoldIndex=Index;S.ShapeRampHoldValue=Value;};
 if(S.ShapeRamps.Num()==0){S.Phase=4;S.ReadyAt=0;return;}
 if(Elapsed<0){Apply(S.ShapeRamps[0].Index,S.ShapeRamps[0].From);return;}
 double Cursor=0;
 for(int32 I=0;I<S.ShapeRamps.Num();++I){
  const auto& R=S.ShapeRamps[I];
  if(Elapsed<Cursor+R.Seconds){
   if(S.ShapeRampIndex!=I){if(S.ShapeRampIndex>=0)Apply(S.ShapeRamps[S.ShapeRampIndex].Index,S.ShapeRamps[S.ShapeRampIndex].Restore);S.ShapeRampIndex=I;G->SyncShapeSliders();}
   Apply(R.Index,FMath::Lerp(R.From,R.To,FMath::Clamp(float((Elapsed-Cursor)/R.Seconds),0.f,1.f)));return;}
  Cursor+=R.Seconds;}
 if(S.ShapeRampIndex>=0)Apply(S.ShapeRamps.Last().Index,S.ShapeRamps.Last().Restore);
 G->SyncShapeSliders();S.ShapeRamps.Reset();S.ShapeRampIndex=-1;S.Phase=4;S.ReadyAt=0;
}

void UOKCharacterController::TickCharacterMCP()
{
 TRACE_CPUPROFILER_EVENT_SCOPE(KK_GalleryMCP);
 using namespace OKCharacterMCP;
 if(!IsInViewport())return;
 if(!CharacterMCP){CharacterMCP=MakeShared<FOKCharacterMCPState>();CharacterMCP->Box=OKCharacterMCPBox();CharacterMCP->Root=CharacterMCP->Box->Root;
  // OK Studio and the 1-on-1 scene hide this widget, which stops its NativeTick; the mailbox keeps answering.
  CharacterMCP->StudioTicker=FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateWeakLambda(this,[this](float){if(bOkStudioOpen||GetVisibility()==ESlateVisibility::Collapsed)TickCharacterMCP();return true;}));}
 auto& S=*CharacterMCP;
 if(FPlatformTime::Seconds()-S.HeartbeatAt>.5){const double HeartbeatBegan=FPlatformTime::Seconds();S.HeartbeatAt=HeartbeatBegan;auto Status=State(this,S,false);if(!IsValid(PreviewActor))Status->SetBoolField(TEXT("busy"),true);Status->SetNumberField(TEXT("heartbeat"),double(FDateTime::UtcNow().ToUnixTimestamp()));Status->SetStringField(TEXT("operation"),S.Request?S.Action:FString());Status->SetNumberField(TEXT("phase"),S.Phase);{FScopeLock Lock(&S.Box->Guard);S.Box->Status=Status;}const double HeartbeatMs=(FPlatformTime::Seconds()-HeartbeatBegan)*1000.;if(HeartbeatMs>8.)UE_LOG(LogTemp,Display,TEXT("OK mcp heartbeat %.1f ms"),HeartbeatMs);}
 // `from` is who sent it (ok-game-mcp: pid and lane). Several sessions drive readers on one machine and a tool that
 // forgets OK_GAME_PID lands on someone else's: the log has to say whose command this was (2026-11-19).
 if(S.Request){const FString Operation=S.RequestId+FString::FromInt(S.Phase);if(Operation!=S.LoggedOperation){S.LoggedOperation=Operation;FString From;if(S.Request)S.Request->TryGetStringField(TEXT("from"),From);UE_LOG(LogTemp,Display,TEXT("Character MCP operation=%s phase=%d busy=%d actor=%d from=%s"),*S.Action,S.Phase,Busy(this),IsValid(PreviewActor),From.IsEmpty()?TEXT("unknown"):*From);}}
 if(!S.AutoLoadAttempted){S.AutoLoadAttempted=true;FString Card;if(FParse::Value(FCommandLine::Get(),TEXT("CharacterMCPCard="),Card)&&IFileManager::Get().FileExists(*Card)){
  bIndependentCards=!UKKCardWorkspace::PortableSourcePath(Card).IsEmpty();int32 Index=Entries.IndexOfByPredicate([&](const auto& E){return E.Path==Card;});if(Index==INDEX_NONE){FKKCardListEntry E;E.Path=Card;E.FileName=FPaths::GetCleanFilename(Card);Index=Entries.Add(E);}SelectIndex(Index);OnLoad3D();return;
 }}
 if(!S.Request){TPair<FString,FString> In;if(S.Box->Incoming.Dequeue(In)){FMCPObject R;S.RequestId=In.Key;S.LastRequestAt=FPlatformTime::Seconds();if(In.Value.IsEmpty()||!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(In.Value),R)||!R){Finish(S,nullptr,TEXT("Invalid request JSON"));return;}
  S.Request=R;S.DrawnAt=0;if(!R->TryGetStringField(TEXT("action"),S.Action))S.Action.Empty();if(!R->TryGetNumberField(TEXT("deadline"),S.Deadline))S.Deadline=0;S.Selection=SelectedIndex;S.Outfit=OutfitIndex;S.Source=Source(this);S.BeforePath=Entries.IsValidIndex(SelectedIndex)?Entries[SelectedIndex].Path:FString();Refresh(this,S);}}
 if(!S.Request)return;if(!FMath::IsFinite(S.Deadline)||FDateTime::UtcNow().ToUnixTimestamp()>S.Deadline){Finish(S,nullptr,TEXT("Request expired; re-query state before retrying"),TEXT("expired"));return;}
 if(S.Phase==6){DriveShapeRamp(this,S);return;}
 // drawn_ms: the open's own character is on screen and whole -- this card's actor, its load finished, its materials
 // prepared, no shader compiling. Unlike ready_ms it does not wait for the reader's other work (the appearance
 // catalogue built on the first card after launch, the property panel, animation preparation), which `Busy` folds in
 // and which the player does not see as "the character is not drawn yet" (2026-12-22: the first card after launch
 // read 7.5 s ready with the character whole at about 4 s).
 if(S.Phase==4&&!S.DrawnAt&&(S.Action==TEXT("open")||S.Action==TEXT("load"))&&IsValid(PreviewActor)&&!bLoadInFlight&&!PreparingPreview
  &&Entries.IsValidIndex(SelectedIndex)&&FPaths::IsSamePath(PreviewCardPath,Entries[SelectedIndex].Path)&&!PreviewActor->bShapeDirty
  &&PreviewActor->PreparePlaybackMaterials(false)&&!(GShaderCompilingManager&&GShaderCompilingManager->IsCompiling()))S.DrawnAt=FPlatformTime::Seconds();
 if(S.Phase>0&&Busy(this)){S.ReadyAt=0;return;}
 auto LoadCard=[&](const FString& Path){bIndependentCards=!UKKCardWorkspace::PortableSourcePath(Path).IsEmpty();int32 Index=Entries.IndexOfByPredicate([&](const auto& E){return FPaths::IsSamePath(E.Path,Path);});if(Index==INDEX_NONE){FKKCardListEntry E;E.Path=Path;E.FileName=FPaths::GetCleanFilename(Path);Index=Entries.Add(E);}SelectIndex(Index);if(SelectedIndex!=Index){Finish(S,nullptr,TEXT("Card could not be read"),TEXT("load_failed"));return;}OnLoad3D();S.Selection=SelectedIndex;S.Outfit=OutfitIndex;S.Source=Source(this);S.Phase=4;S.ReadyAt=0;};
 const bool Interaction=bInteractionOnly||InteractionWidget||InteractionScene||bEnterInteractionAfterLoad;
 // The card wall and the state need no character.
 if(S.Phase==0&&S.Action==TEXT("state")){Finish(S,State(this,S));return;}
 if(S.Phase==0&&S.Action==TEXT("cards")){FMCPRows Rows;for(int32 I=0;I<Entries.Num();++I){auto O=MakeShared<FJsonObject>();O->SetStringField(TEXT("key"),Entries[I].Path);O->SetStringField(TEXT("label"),Entries[I].FileName);O->SetNumberField(TEXT("index"),I);Rows.Add(MakeShared<FJsonValueObject>(O));}Page(this,S,Rows,TEXT("cards"));return;}
 auto FinishBusy=[&](){Finish(S,nullptr,TEXT("Busy: the card reader is loading, preparing or saving; retry when state shows busy=false"),TEXT("busy"));};
 if(S.Phase==0&&S.Action==TEXT("select")){double Index=-1;if(Busy(this)){FinishBusy();return;}if(Interaction){Finish(S,nullptr,TEXT("In the 1-on-1 scene: leave it before selecting a card"),TEXT("wrong_screen"));return;}if(!S.Request->TryGetNumberField(TEXT("index"),Index)||!Entries.IsValidIndex(int32(Index))){Finish(S,nullptr,TEXT("No such card index"),TEXT("bad_request"));return;}const int32 Was=SelectedIndex;const FString Wanted=CardSources.Contains(int32(Index))?CardSources[int32(Index)].Key:Entries[int32(Index)].Path;SelectIndex(int32(Index));
  // SelectIndex leaves the selection where it was when the file does not read as a character card (a scene PNG in the
  // folder): answering ok then made the next 載入3D open the old card (2026-11-19, f-sceneload: always card 0).
  if(SelectedIndex!=int32(Index)){const FString* Why=UnopenableCards.Find(Wanted);Finish(S,nullptr,FString::Printf(TEXT("Card %d (%s) did not open, the selection stays on card %d: %s"),int32(Index),*FPaths::GetCleanFilename(Wanted),Was,Why?**Why:TEXT("not selected")),TEXT("load_failed"));return;}
  Finish(S,State(this,S));return;}
 // The one way from the card wall INTO character edit mode. Everything else that touches a card already requires
 // being there, so none of them can be what gets you there, and `load` only works while no preview actor exists at
 // all -- which left pressing the 載入3D button by its (translated) caption as the only way for a tool
 // (2026-11-29, driving a package's reader). path or index opens that card; neither opens the selected one.
 if(S.Phase==0&&S.Action==TEXT("open"))
 {
  if(Busy(this)){FinishBusy();return;}
  if(Interaction){Finish(S,nullptr,TEXT("In the 1-on-1 scene: leave it before opening a card"),TEXT("wrong_screen"));return;}
  FString Path;double Index=-1;
  if(S.Request->TryGetStringField(TEXT("path"),Path)&&!Path.IsEmpty())
  {
   if(FPaths::IsRelative(Path)||!FPaths::GetExtension(Path).Equals(TEXT("png"),ESearchCase::IgnoreCase)||!IFileManager::Get().FileExists(*Path))
   {Finish(S,nullptr,TEXT("Provide an existing absolute PNG card path"),TEXT("bad_request"));return;}
   LoadCard(Path);return;
  }
  if(S.Request->TryGetNumberField(TEXT("index"),Index))
  {
   if(!Entries.IsValidIndex(int32(Index))){Finish(S,nullptr,TEXT("No such card index"),TEXT("bad_request"));return;}
   const FString Wanted=CardSources.Contains(int32(Index))?CardSources[int32(Index)].Key:Entries[int32(Index)].Path;
   const int32 Was=SelectedIndex;SelectIndex(int32(Index));
   if(SelectedIndex!=int32(Index))
   {const FString* Why=UnopenableCards.Find(Wanted);
    Finish(S,nullptr,FString::Printf(TEXT("Card %d (%s) did not open, the selection stays on card %d: %s"),int32(Index),*FPaths::GetCleanFilename(Wanted),Was,Why?**Why:TEXT("not selected")),TEXT("load_failed"));return;}
  }
  if(!Entries.IsValidIndex(SelectedIndex)){Finish(S,nullptr,TEXT("No card is selected: give path or index, or select one first"),TEXT("bad_request"));return;}
  // A card that failed before is opened again, the way pressing it again in the list does: the reason can have
  // changed (the game folder was set, a zipmod was installed), and answering from the remembered reason would hand
  // back a stale message -- which is exactly what it did while I was checking the language of that message
  // (2026-11-30: three languages in a row showed the first one's text, because no open ever ran).
  OnLoad3D();S.Selection=SelectedIndex;S.Outfit=OutfitIndex;S.Source=Source(this);S.Phase=4;S.ReadyAt=0;return;
 }
 if(S.Phase==0&&S.Action==TEXT("load")&&!Interaction&&!IsValid(PreviewActor)){FString Path;if(Busy(this)){FinishBusy();return;}if(!S.Request->TryGetStringField(TEXT("path"),Path)||FPaths::IsRelative(Path)||!FPaths::GetExtension(Path).Equals(TEXT("png"),ESearchCase::IgnoreCase)||!IFileManager::Get().FileExists(*Path)){Finish(S,nullptr,TEXT("Provide an existing absolute PNG card path"),TEXT("bad_request"));return;}LoadCard(Path);return;}
 if(!bOkStudioOpen&&GetVisibility()==ESlateVisibility::Collapsed){Finish(S,nullptr,TEXT("In the 1-on-1 scene: use ui_widgets, ui_press, ui_set"),TEXT("wrong_screen"));return;}
 static const TSet<FString> InInteraction={TEXT("controls"),TEXT("control_set"),TEXT("action"),TEXT("screenshot")};
 if(Interaction&&!InInteraction.Contains(S.Action)){Finish(S,nullptr,TEXT("Not in the 1-on-1 scene: use controls, control_set, action, screenshot here, and ui_widgets for its panel"),TEXT("wrong_screen"));return;}
 // (busy first: while an outfit or card loads the preview actor is being replaced, which read as "not in edit mode")
 if(S.Phase==0&&Busy(this)){FinishBusy();return;}
 // An open that ended in a failure says so, with the reason the screen shows: it answered "Open character edit mode"
 // with no character, or the previous character's state as if this card had opened (2026-12-04, a card of the other
 // game). A success takes the card out of UnopenableCards, so an entry here is this open's own answer.
 if(S.Phase==4&&!Busy(this)&&Entries.IsValidIndex(SelectedIndex))
  if(const FString* Why=UnopenableCards.Find(Entries[SelectedIndex].Path)){Finish(S,nullptr,FString::Printf(TEXT("Card %s did not open: %s"),*FPaths::GetCleanFilename(Entries[SelectedIndex].Path),**Why),TEXT("load_failed"));return;}
 if(!IsValid(PreviewActor)||(!Interaction&&(!Entries.IsValidIndex(SelectedIndex)||!bModelLayout))){Finish(S,nullptr,TEXT("Open character edit mode and load a 3D character first"),TEXT("wrong_screen"));return;}
 if(S.Phase==0){FString Expected;S.Request->TryGetStringField(TEXT("session"),Expected);if(S.Action!=TEXT("state")&&Expected!=S.Session){Finish(S,nullptr,TEXT("Character changed; obtain a new session"),TEXT("stale"));return;}static const TSet<FString> Mutations={TEXT("set"),TEXT("reset"),TEXT("control_set"),TEXT("apply"),TEXT("appearance"),TEXT("add_accessory"),TEXT("restore"),TEXT("camera"),TEXT("save"),TEXT("action"),TEXT("load"),TEXT("product_sweep"),TEXT("ops"),TEXT("textures_apply")};if(Mutations.Contains(S.Action)){double Revision;if(!S.Request->TryGetNumberField(TEXT("revision"),Revision)||Revision!=S.Revision){Finish(S,nullptr,TEXT("Stale revision; re-query state"),TEXT("stale"));return;}}}
 else if(SelectedIndex!=S.Selection||OutfitIndex!=S.Outfit||Source(this)!=S.Source){Finish(S,nullptr,TEXT("Character changed during operation"),TEXT("stale"));return;}
 if(S.Phase==0&&Busy(this)){FinishBusy();return;}if(S.Phase>0&&Busy(this)){S.ReadyAt=0;return;}
 // ready_ms: from taking the request to the first frame the character was whole (nothing loading, its materials
 // prepared, no shader compiling -- the point Settled starts its short wait from). What "click to character drawn"
 // means for an open (2026-12-22, every card of a folder under 5 s); the answer itself comes ~0.3 s later.
 if(S.Phase==4){if(!Settled(this,S))return;auto R=State(this,S);if(S.Action==TEXT("open")||S.Action==TEXT("load")){R->SetNumberField(TEXT("ready_ms"),FMath::RoundToDouble((S.ReadyAt-S.LastRequestAt)*1000.));
  R->SetNumberField(TEXT("drawn_ms"),FMath::RoundToDouble(((S.DrawnAt>0?S.DrawnAt:S.ReadyAt)-S.LastRequestAt)*1000.));}Finish(S,R);return;}
 if(S.Phase==5){Capture(this,S);return;}
 // The numbers of her next UpdateSqueeze: what was just set is in them.
 if(S.Phase==7){if(PreviewActor->SqueezeTicks<=S.SqueezeAfter)return;auto R=SqueezeStats(S,PreviewActor,Selected.Body.BustSoftness);Finish(S,R,R?FString():FString(TEXT("no female body")));return;}
 if(S.Phase==3){if(!Settled(this,S))return;FString Target,Item;S.Request->TryGetStringField(TEXT("target"),Target);S.Request->TryGetStringField(TEXT("item"),Item);if((S.Action==TEXT("apply")&&!PendingProperties.IsEmpty())||(S.Action==TEXT("appearance")&&AppearanceSelectedKeys.FindRef(Target)!=Item)||(S.Action==TEXT("add_accessory")&&Entries[SelectedIndex].Path==S.BeforePath)||(S.Action==TEXT("ops")&&Entries[SelectedIndex].Path==S.BeforePath)||(S.Action==TEXT("textures_apply")&&Entries[SelectedIndex].Path==S.BeforePath)){Finish(S,nullptr,TEXT("Operation failed; inspect editor status"));return;}Finish(S,State(this,S));return;}
 if(S.Phase==2){if(!Settled(this,S))return;if(S.Action==TEXT("views")&&!S.CaptureActor.IsValid()){Refresh(this,S);S.CaptureRevision=S.Revision;S.CaptureActor=PreviewActor;S.WasTicking=PreviewActor->IsActorTickEnabled();S.SavedYaw=PreviewActor->OrbitYaw;S.SavedPitch=PreviewActor->OrbitPitch;PreviewActor->SetActorTickEnabled(false);PreviewActor->OrbitYaw=0;PreviewActor->OrbitPitch=0;PreviewActor->ApplyOrbitCamera();S.View=0;S.ReadyAt=0;return;}Capture(this,S);return;}
 // Video motion panel / partner (Docs/VIDEO_MOTION.md): the same paths as clicks.
 if(S.Action==TEXT("studio")){FString Op;S.Request->TryGetStringField(TEXT("op"),Op);
  // OK Studio (the old UMG studio is gone): enter opens it with this character, cmd runs its command table (id, arg),
  // exit closes it; scene editing goes through ok-game-mcp's studio_* tools (Docs/OK_STUDIO_MCP.md).
  if(Op==TEXT("enter")){OnEnterOkStudio();if(!bOkStudioOpen){Finish(S,nullptr,TEXT("Cannot open studio"));return;}Finish(S,State(this,S));return;}
  UOKStudioGame* Studio=bOkStudioOpen?UOKStudioGame::Get():nullptr;
  if(!Studio){Finish(S,nullptr,TEXT("Studio is not open"));return;}
  if(Op==TEXT("exit")){Studio->RequestStop();Finish(S,State(this,S));return;}
  if(Op==TEXT("cmd")){FString Id,Arg;S.Request->TryGetStringField(TEXT("id"),Id);S.Request->TryGetStringField(TEXT("arg"),Arg);if(!Studio->RunUiCommand(Id,Arg)){Finish(S,nullptr,TEXT("Studio command failed: ")+Id);return;}Finish(S,State(this,S));return;}
  Finish(S,nullptr,TEXT("Studio op ")+Op+TEXT(": use enter, cmd or exit here; scene editing is ok-game-mcp's studio_* tools"));return;}
 if(S.Action==TEXT("video_import")){FString Path,Name;bool Static=false,Pair=false,MaleLeft=true;S.Request->TryGetStringField(TEXT("path"),Path);S.Request->TryGetStringField(TEXT("name"),Name);S.Request->TryGetBoolField(TEXT("static"),Static);S.Request->TryGetBoolField(TEXT("pair"),Pair);S.Request->TryGetBoolField(TEXT("male_left"),MaleLeft);FString Method;S.Request->TryGetStringField(TEXT("method"),Method);
  if(!VideoMotionPanel||!VideoMotionPanel->StartImport(Path,Name,Static,Pair,MaleLeft,Method)){Finish(S,nullptr,VideoMotionPanel?VideoMotionPanel->StatusText():TEXT("No video motion panel"));return;}Finish(S,State(this,S));return;}
 if(S.Action==TEXT("video_motion")){FString Item;S.Request->TryGetStringField(TEXT("item"),Item);if(!VideoMotionPanel||!VideoMotionPanel->SelectItem(Item)){Finish(S,nullptr,TEXT("Unknown video motion item"));return;}Finish(S,State(this,S));return;}
 if(S.Action==TEXT("partner")){FString Path;if(!S.Request->TryGetStringField(TEXT("path"),Path)||!IFileManager::Get().FileExists(*Path)){Finish(S,nullptr,TEXT("Provide an existing partner card path"));return;}LoadPartnerFromPath(Path);Finish(S,State(this,S));return;}
 if(S.Action==TEXT("controls")){Page(this,S,OKCharacterMCPRegistry::Controls(this),TEXT("controls"));return;}
 if(S.Action==TEXT("load")){
  FString Path;if(!PendingProperties.IsEmpty()||!S.Request->TryGetStringField(TEXT("path"),Path)||FPaths::IsRelative(Path)||!FPaths::GetExtension(Path).Equals(TEXT("png"),ESearchCase::IgnoreCase)||!IFileManager::Get().FileExists(*Path)){Finish(S,nullptr,TEXT("Apply/reset pending edits and provide an existing absolute PNG card path"));return;}
  LoadCard(Path);return;
 }
 if(S.Action==TEXT("control_set")){FString Key,Error;if(!S.Request->TryGetStringField(TEXT("key"),Key)||!OKCharacterMCPRegistry::SetControl(this,Key,S.Request->TryGetField(TEXT("value")),Error)){Finish(S,nullptr,Error.IsEmpty()?TEXT("Missing control key"):Error);return;}S.Selection=SelectedIndex;S.Outfit=OutfitIndex;S.Source=Source(this);S.Phase=4;S.ReadyAt=0;return;}
 if(S.Action==TEXT("action")){FString Command;S.Request->TryGetStringField(TEXT("command"),Command);
  if(Command==TEXT("tpose"))OnPoseTpose();else if(Command==TEXT("walk"))OnPoseWalk();else if(Command==TEXT("pause"))OnPausePlayback();else if(Command==TEXT("replay"))OnReplayPlayback();else if(Command==TEXT("blink"))OnForceBlink();else if(Command==TEXT("reset_left_hand"))OnResetLeftHand();else if(Command==TEXT("reset_right_hand"))OnResetRightHand();else if(Command==TEXT("speak"))OnSpeak();else if(Command==TEXT("stop_speech"))OnStopSpeech();else if(Command==TEXT("load_speech"))OnLoadSpeech();else if(Command==TEXT("breed_parent")){FString Role,Path;S.Request->TryGetStringField(TEXT("role"),Role);S.Request->TryGetStringField(TEXT("path"),Path);
   if(Role!=TEXT("mother")&&Role!=TEXT("father")){Finish(S,nullptr,TEXT("role must be mother or father"));return;}
   const bool bSet=SetBreedParent(Role==TEXT("father"),Path);UE_LOG(LogTemp,Display,TEXT("MCP breed_parent %s %s: %s"),*Role,bSet?TEXT("ok"):TEXT("failed"),*BreedStatus);}
  else if(Command==TEXT("breed")){double Seed=0;S.Request->TryGetNumberField(TEXT("seed"),Seed);
   BreedChild(uint64(FMath::Max(0.0,Seed)),[](bool bOk,const FString& What){UE_LOG(LogTemp,Display,TEXT("MCP breed %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*What);});}
  else if(Command==TEXT("breed_export")){FString Path;S.Request->TryGetStringField(TEXT("path"),Path);
   ExportBredChild(Path,[](bool bOk,const FString& What){UE_LOG(LogTemp,Display,TEXT("MCP breed_export %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*What);});}
  // HairDeck hair: "hairdeck" puts a cards_seed<s>.json on her ("cards", "opts" JSON text); "hairdeck_save" keeps what
  // she wears in her card ("out": another file; "remove": the card's own hair back).
  // The open card's picture replaced by a photo of her as she shows now (as a bred child is pictured).
  else if(Command==TEXT("breed_picture")){if(!PreviewActor||PreviewCardPath.IsEmpty()||bBreeding){Finish(S,nullptr,TEXT("No open card, or a breeding is running"));return;}
   bBreeding=true;PictureBredChild(PreviewCardPath,[](bool bOk,const FString& What){UE_LOG(LogTemp,Display,TEXT("MCP breed_picture %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*What);});}
  else if(Command==TEXT("hairdeck")&&S.Request->HasField(TEXT("image"))){FString Image;S.Request->TryGetStringField(TEXT("image"),Image);GenerateHairDeckHair(Image);
   UE_LOG(LogTemp,Display,TEXT("MCP hairdeck generate: %s"),*HairDeckStatus);if(!bHairDeckBusy){Finish(S,nullptr,HairDeckStatus);return;}}
  else if(Command==TEXT("hairdeck")){FString Cards,Opts;if(!S.Request->TryGetStringField(TEXT("cards"),Cards)||!IFileManager::Get().FileExists(*Cards)){Finish(S,nullptr,TEXT("Provide an existing cards_seed<s>.json, or an image to generate from"));return;}
   S.Request->TryGetStringField(TEXT("opts"),Opts);FString Report;const bool bOk=ApplyHairDeckHair(Cards,Opts,Report);
   UE_LOG(LogTemp,Display,TEXT("MCP hairdeck %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*Report);if(!bOk){Finish(S,nullptr,Report);return;}}
  else if(Command==TEXT("hairdeck_save")){FString Out;bool bRemove=false;S.Request->TryGetStringField(TEXT("out"),Out);S.Request->TryGetBoolField(TEXT("remove"),bRemove);
   FString Report;const bool bOk=SaveHairDeckToCard(Out,bRemove,Report);
   UE_LOG(LogTemp,Display,TEXT("MCP hairdeck_save %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*Report);if(!bOk){Finish(S,nullptr,Report);return;}}
  else if(Command==TEXT("clothes_export")){FString Out;S.Request->TryGetStringField(TEXT("out"),Out);ExportOkClothesTo(Out,[](bool bOk,const FString& What){UE_LOG(LogTemp,Display,TEXT("MCP clothes_export %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*What);});}
  else if(Command==TEXT("clothes_wear")){FString Path;bool bOnly=false;S.Request->TryGetBoolField(TEXT("clothes_only"),bOnly);if(!S.Request->TryGetStringField(TEXT("path"),Path)||!IFileManager::Get().FileExists(*Path)){Finish(S,nullptr,TEXT("Provide an existing .okclothes path"));return;}
   WearOkClothesFrom(Path,bOnly,[](bool bOk,const FString& What){UE_LOG(LogTemp,Display,TEXT("MCP clothes_wear %s: %s"),bOk?TEXT("ok"):TEXT("failed"),*What);});}
  else if(Command==TEXT("clothing")){double Kind;if(!S.Request->TryGetNumberField(TEXT("clothing_kind"),Kind)||Kind!=FMath::FloorToDouble(Kind)||!((Kind>=0&&Kind<=8)||(Kind>=100&&Kind<=102))){Finish(S,nullptr,TEXT("Invalid clothing_kind"));return;}OnClothesState(int32(Kind));}else{Finish(S,nullptr,TEXT("Unknown editor command"));return;}S.Phase=4;S.ReadyAt=0;return;
 }
 if(S.Action==TEXT("parameters")||S.Action==TEXT("get")||S.Action==TEXT("set")||S.Action==TEXT("reset")||S.Action==TEXT("eye_page")){
  if(!PropertyPanel){Finish(S,nullptr,TEXT("Property editor unavailable"));return;}if(EditorProperties.IsEmpty()||PropertySource!=Entries[SelectedIndex].Path||PropertyOutfit!=OutfitIndex){if(S.Phase==1){Finish(S,nullptr,TEXT("Could not read character properties"));return;}PropertyPanel->SetVisibility(ESlateVisibility::Collapsed);OnOpenProperties();S.Phase=1;return;}
  const auto All=OKCharacterMCPRegistry::Parameters(this);if(S.Action==TEXT("parameters")){Page(this,S,All);return;}
  if(S.Action==TEXT("eye_page")){
   FString Which;S.Request->TryGetStringField(TEXT("page"),Which);
   if(Which!=TEXT("eye_scale2")&&Which!=TEXT("eyes")){Finish(S,nullptr,TEXT("page must be eye_scale2 or eyes"),TEXT("bad_request"));return;}
   auto R=State(this,S);auto P=OKEyePage(this,Which,All);for(auto Field:P->Values)R->SetField(Field.Key,Field.Value);Finish(S,R);return;
  }const FMCPRows* Values=nullptr;FMCPRows Edits;
  if(S.Action==TEXT("get")||S.Action==TEXT("reset")){if(!S.Request->TryGetArrayField(TEXT("keys"),Values)||Values->IsEmpty()||Values->Num()>256){Finish(S,nullptr,TEXT("keys requires 1..256 entries"));return;}FMCPRows Found;for(auto K:*Values){if(K->Type!=EJson::String){Finish(S,nullptr,TEXT("Invalid key type"));return;}FMCPObject P;for(auto V:All)if(V->AsObject()->GetStringField(TEXT("key"))==K->AsString()){P=V->AsObject();break;}if(!P){Finish(S,nullptr,TEXT("Unknown parameter: ")+K->AsString());return;}Found.Add(MakeShared<FJsonValueObject>(P));if(S.Action==TEXT("reset")){auto E=MakeShared<FJsonObject>();E->SetStringField(TEXT("key"),K->AsString());auto D=P->TryGetField(TEXT("default"));if(!D){bool Apply=false;P->TryGetBoolField(TEXT("requires_apply"),Apply);if(Apply){for(auto Original:EditorProperties)if(Original->GetStringField(TEXT("key"))==K->AsString())D=Original->TryGetField(TEXT("value"));}if(!D){Finish(S,nullptr,TEXT("No reliable default: ")+K->AsString());return;}}E->SetField(TEXT("value"),D);Edits.Add(MakeShared<FJsonValueObject>(E));}}
   if(S.Action==TEXT("get")){auto R=State(this,S);R->SetArrayField(TEXT("parameters"),Found);Finish(S,R);return;}}
  else if(S.Request->TryGetArrayField(TEXT("edits"),Values))Edits=*Values;
  FString Error;if(!OKCharacterMCPRegistry::SetParameters(this,Edits,Error)){Finish(S,nullptr,Error);return;}S.Phase=4;S.ReadyAt=0;return;
 }
 if(S.Action==TEXT("apply")){if(PendingProperties.IsEmpty()){Finish(S,State(this,S));return;}OnApplyProperties();if(!bPropertyBusy){Finish(S,nullptr,TEXT("Cannot start apply"));return;}S.Phase=3;S.ReadyAt=0;return;}
 // `thumbnails`: the picture for each of the keys a page of `catalog` gave, as a local PNG path the UI can read
 // (the same request the picker's own grid makes). At most 48 per call, because each one is decoded out of the
 // source game's thumbnail bundles.
 if(S.Action==TEXT("thumbnails")){
  if(S.Async&&S.Async->Done){if(!S.Async->Result){const FString Error=S.Async->Error;S.Async.Reset();Finish(S,nullptr,Error.IsEmpty()?TEXT("Thumbnail request failed"):Error);return;}
   auto Answer=S.Async->Result;S.Async.Reset();auto Out=State(this,S);
   // The server answers with a project-relative path; the UI and anything outside the game want the full one.
   FMCPRows Rows;for(auto V:Answer->GetArrayField(TEXT("thumbnails"))){auto Row=MakeShared<FJsonObject>(*V->AsObject());FString Png;
    if(Row->TryGetStringField(TEXT("path"),Png)&&!Png.IsEmpty())Row->SetStringField(TEXT("path"),FPaths::ConvertRelativePathToFull(Png).Replace(TEXT("\\"),TEXT("/")));
    Rows.Add(MakeShared<FJsonValueObject>(Row));}
   Out->SetArrayField(TEXT("thumbnails"),Rows);Finish(S,Out);return;}
  if(S.Async)return;
  if(Busy(this)||bAppearanceBusy){FinishBusy();return;}
  const TArray<TSharedPtr<FJsonValue>>* Keys=nullptr;
  if(!S.Request->TryGetArrayField(TEXT("keys"),Keys)||Keys->IsEmpty()||Keys->Num()>48){Finish(S,nullptr,TEXT("Provide 1-48 item keys from catalog"),TEXT("bad_request"));return;}
  auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("action"),TEXT("thumbnails"));R->SetArrayField(TEXT("keys"),*Keys);
  auto Answer=MakeShared<FOKCharacterMCPState::FAsyncAnswer,ESPMode::ThreadSafe>();S.Async=Answer;
  RunAppearanceRequest(R,[Answer](UOKCharacterController*,TSharedPtr<FJsonObject> Data,const FString& Error){Answer->Result=Data;Answer->Error=Error;Answer->Done=true;});
  return;
 }
 if(S.Action==TEXT("catalog")||S.Action==TEXT("appearance")||S.Action==TEXT("add_accessory")||S.Action==TEXT("appearance_page")){
  if(AppearanceTargets.IsEmpty()){if(S.Phase==1){
    // A page read answers even with no catalogue: `targets_available=false` plus which of the four game-folder cases
    // it is, so the UI can say why the grid is empty instead of showing nothing (2026-11-19).
    FString Which;S.Request->TryGetStringField(TEXT("page"),Which);
    if(S.Action==TEXT("appearance_page")&&(Which==TEXT("eyebrow")||Which==TEXT("hair")||Which==TEXT("accessory"))){auto Out=State(this,S);
     // The page object has to be held in a named value: iterating a temporary's Values leaves the loop reading freed memory.
     const FMCPObject Page=OKAppearancePage(this,Which);for(const auto& P:Page->Values)Out->SetField(P.Key,P.Value);Finish(S,Out);return;}
    Finish(S,nullptr,TEXT("Appearance catalog unavailable; configure source game"));return;}OnOpenAppearance();S.Phase=1;return;}FString Target;S.Request->TryGetStringField(TEXT("target"),Target);FMCPObject T;for(auto V:AppearanceTargets)if(V->GetStringField(TEXT("key"))==Target){T=V;break;}
  if(S.Action==TEXT("appearance_page")){
   FString Which;S.Request->TryGetStringField(TEXT("page"),Which);
   if(Which!=TEXT("eyebrow")&&Which!=TEXT("hair")&&Which!=TEXT("accessory")){Finish(S,nullptr,TEXT("page must be eyebrow, hair or accessory"),TEXT("bad_request"));return;}
   // What the card holds is only read with the catalogue, and applying an item makes a new working card. Read it
   // again here (OnOpenAppearance re-reads when the path or outfit differs) rather than answering with the
   // previous card's values; if that cannot happen the answer says so with current_card_stale.
   const FString Open=Entries.IsValidIndex(SelectedIndex)?Entries[SelectedIndex].Path:FString();
   if(S.Phase==0&&(AppearanceCatalogPath!=Open||AppearanceCatalogOutfit!=OutfitIndex)){OnOpenAppearance();S.Phase=1;S.ReadyAt=0;return;}
   auto R=State(this,S);auto P=OKAppearancePage(this,Which);for(auto Field:P->Values)R->SetField(Field.Key,Field.Value);Finish(S,R);return;
  }
  if(S.Action==TEXT("catalog")){FMCPRows Items;for(auto V:AppearanceItems)if(!T||MCPAppearanceCategory(V)==T->GetIntegerField(TEXT("category")))Items.Add(MakeShared<FJsonValueObject>(V));Page(this,S,Items,TEXT("items"));return;}
  if(!PendingProperties.IsEmpty()){Finish(S,nullptr,TEXT("Apply or reset pending properties before selecting materials"));return;}if(S.Action==TEXT("appearance")){FString Item;if(!T||!S.Request->TryGetStringField(TEXT("item"),Item)){Finish(S,nullptr,TEXT("Unknown target or missing item"));return;}if(!Item.IsEmpty()&&!AppearanceItems.ContainsByPredicate([&](auto V){return V->GetStringField(TEXT("key"))==Item&&MCPAppearanceCategory(V)==T->GetIntegerField(TEXT("category"));})){Finish(S,nullptr,TEXT("Item does not belong to target category"));return;}AppearanceTargetKey=Target;ApplyAppearanceItem(Item);}else OnAddAccessorySlot();if(!bAppearanceBusy){Finish(S,nullptr,TEXT("Appearance operation did not start"));return;}S.Phase=3;S.ReadyAt=0;return;
 }
 // `ops`: the original editor's composite actions, each applied as ONE write (hair colour with its four settings,
 // reflect to eyebrow/underhair, the reset buttons, copying one eye to the other). The list is passed through to
 // ok-extract's `appearance/ops.rs`, which decides what each one writes, so a button in the reader, a call here and
 // the CLI cannot disagree. Docs/READER_UI_APPEARANCE_API.md §10 lists the operations and their fields.
 if(S.Action==TEXT("ops")){const FMCPRows* List=nullptr;if(!S.Request->TryGetArrayField(TEXT("ops"),List)||List->IsEmpty()){Finish(S,nullptr,TEXT("ops requires a non-empty list"));return;}
  const FString Refused=ApplyPropertyOps(*List);if(!Refused.IsEmpty()){Finish(S,nullptr,Refused);return;}
  if(!bPropertyBusy){Finish(S,nullptr,TEXT("Cannot start ops"));return;}S.Phase=3;S.ReadyAt=0;return;}
 // 材質貼圖：`textures` 只读（每一列带自己的 5 个身分栏位），`textures_apply` 一批写回。
 // 和界面同一条路（UOKCharacterController::ApplyTextureChanges → ok-extract 的 textures_apply），
 // 所以按钮、MCP 与 CLI 不可能对「指派／清除做了什么」有不同看法。
 if(S.Action==TEXT("textures")){
  if(EditorTextures.IsEmpty()&&!bTextureBusy&&(TextureSource.IsEmpty()||TextureOutfit!=OutfitIndex)){
   if(S.Phase==1){Finish(S,nullptr,TextureNote.IsEmpty()?TEXT("No material textures on this card"):TextureNote);return;}
   LoadTextureRows();S.Phase=1;return;}
  if(bTextureBusy){S.Phase=1;return;}
  FMCPRows Rows;for(const FMCPObject& Row:EditorTextures)Rows.Add(MakeShared<FJsonValueObject>(Row));
  Page(this,S,Rows,TEXT("textures"));return;}
 if(S.Action==TEXT("textures_apply")){const FMCPRows* List=nullptr;
  if(!S.Request->TryGetArrayField(TEXT("changes"),List)||List->IsEmpty()){Finish(S,nullptr,TEXT("textures_apply requires a non-empty changes list"));return;}
  const FString Refused=ApplyTextureChanges(*List);if(!Refused.IsEmpty()){Finish(S,nullptr,Refused);return;}
  if(!bTextureBusy){Finish(S,nullptr,TEXT("Cannot start textures_apply"));return;}S.Phase=3;S.ReadyAt=0;return;}
 if(S.Action==TEXT("snapshot")){if(S.Snapshots.Num()>=32){Finish(S,nullptr,TEXT("Snapshot limit reached (32)"));return;}FOKCharacterMCPSnapshot Snap;Snap.Card=Selected;Snap.Path=Entries[SelectedIndex].Path;Snap.Source=Source(this);Snap.Outfit=OutfitIndex;Snap.Independent=bIndependentCards;auto O=MakeShared<FJsonObject>();FMCPRows P;for(auto V:EditorProperties)P.Add(MakeShared<FJsonValueObject>(V));O->SetArrayField(TEXT("properties"),P);Snap.Properties=Encode(O);O=MakeShared<FJsonObject>();for(auto E:PendingProperties)O->SetField(E.Key,E.Value);Snap.Pending=Encode(O);const FString Id=FGuid::NewGuid().ToString(EGuidFormats::Digits);S.Snapshots.Add(Id,MoveTemp(Snap));auto R=State(this,S);R->SetStringField(TEXT("snapshot"),Id);Finish(S,R);return;}
 if(S.Action==TEXT("restore")){FString Id;S.Request->TryGetStringField(TEXT("snapshot"),Id);auto* Snap=S.Snapshots.Find(Id);if(!Snap||Snap->Source!=Source(this)||Snap->Outfit!=OutfitIndex){Finish(S,nullptr,TEXT("Snapshot belongs to another source character or outfit"));return;}Selected=Snap->Card;bIndependentCards=Snap->Independent;SetWorkingCardPath(Snap->Path);EditorProperties.Reset();FMCPObject O;FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Snap->Properties),O);if(O)for(auto P:O->GetArrayField(TEXT("properties")))EditorProperties.Add(P->AsObject());O.Reset();FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Snap->Pending),O);PendingProperties.Reset();if(O)for(auto E:O->Values)PendingProperties.Add(FString(*E.Key),E.Value);PropertySource=Snap->Path;PropertyOutfit=OutfitIndex;PreviewResourceSignature.Empty();OnLoad3D();S.Phase=3;S.ReadyAt=0;return;}
 if(S.Action==TEXT("camera")){Camera(this,S);return;}
 if(S.Action==TEXT("product_sweep")){FString Key;S.Request->TryGetStringField(TEXT("ramp"),Key);double Seconds=5;S.Request->TryGetNumberField(TEXT("seconds"),Seconds);if(!FMath::IsFinite(Seconds)||Seconds<1||Seconds>20){Finish(S,nullptr,TEXT("seconds must be 1..20"));return;}UTexture2D* Ramp=nullptr;if(!Key.IsEmpty()){FString RampError;Ramp=OKLoadRenderRamp(Key,RampError);if(!Ramp){Finish(S,nullptr,RampError);return;}}SuspendClothingWarmForCapture();FString Error;if(!PreviewActor->BeginProductCloseup(Key,Ramp,float(Seconds),Error)){Finish(S,nullptr,Error);return;}++S.Revision;Finish(S,State(this,S));return;}
 if(S.Action==TEXT("shape_ramp")){
  const FMCPRows* Rows=nullptr;double Lead=0.35;S.Request->TryGetNumberField(TEXT("lead"),Lead);
  if(!S.Request->TryGetArrayField(TEXT("ramps"),Rows)||!Rows||Rows->IsEmpty()||Rows->Num()>16||!FMath::IsFinite(Lead)||Lead<0||Lead>2){Finish(S,nullptr,TEXT("ramps requires 1..16 entries"));return;}
  S.ShapeRamps.Reset();double Total=0;
  for(auto V:*Rows){const FMCPObject* O=nullptr;if(!V->TryGetObject(O)||!O||!O->IsValid()){Finish(S,nullptr,TEXT("Invalid ramp"));return;}double Index,From,To,Seconds,Restore;if(!(*O)->TryGetNumberField(TEXT("index"),Index)||!(*O)->TryGetNumberField(TEXT("from"),From)||!(*O)->TryGetNumberField(TEXT("to"),To)||!(*O)->TryGetNumberField(TEXT("seconds"),Seconds)||Index!=FMath::FloorToDouble(Index)||Index<0||Index>43||!FMath::IsFinite(From)||!FMath::IsFinite(To)||From<-1||From>2||To<-1||To>2||!FMath::IsFinite(Seconds)||Seconds<0.05||Seconds>20){Finish(S,nullptr,TEXT("Ramp index, from, to or seconds is outside the body slider"));return;}if(!(*O)->TryGetNumberField(TEXT("restore"),Restore)||!FMath::IsFinite(Restore)||Restore<-1||Restore>2)Restore=From;FOKCharacterMCPState::FShapeRamp R;R.Index=int32(Index);R.From=float(From);R.To=float(To);R.Restore=float(Restore);R.Seconds=float(Seconds);Total+=Seconds;S.ShapeRamps.Add(R);}
  if(Total>60){S.ShapeRamps.Reset();Finish(S,nullptr,TEXT("Ramp longer than 60s"));return;}
  S.ShapeRampIndex=-1;S.ShapeRampHoldIndex=-1;S.ShapeRampOrigin=FPlatformTime::Seconds()+Lead;S.Phase=6;S.ReadyAt=0;
  auto Mark=MakeShared<FJsonObject>();Mark->SetNumberField(TEXT("lead"),Lead);Mark->SetNumberField(TEXT("seconds"),Total);Mark->SetNumberField(TEXT("unix_ms"),double(FDateTime::UtcNow().ToUnixTimestamp())*1000.+FDateTime::UtcNow().GetMillisecond());
  const FString MarkPath=S.Root/TEXT("ramp.json");if(FFileHelper::SaveStringToFile(Encode(Mark),*(MarkPath+TEXT(".tmp")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM))IFileManager::Get().Move(*MarkPath,*(MarkPath+TEXT(".tmp")),true);
  UE_LOG(LogTemp,Display,TEXT("Character MCP shape ramp count=%d seconds=%.2f lead=%.2f"),S.ShapeRamps.Num(),Total,Lead);
  DriveShapeRamp(this,S);return;}
 if(S.Action==TEXT("screenshot")||S.Action==TEXT("views")){S.Phase=2;S.ReadyAt=0;S.View=0;return;}
 if(S.Action==TEXT("measure")||S.Action==TEXT("geometry")){if(!Settled(this,S))return;FString Error;auto Geometry=OKCharacterMCPGeometry(PreviewActor,Error);if(!Geometry){Finish(S,nullptr,Error);return;}auto R=State(this,S);Geometry->SetStringField(TEXT("session"),S.Session);Geometry->SetNumberField(TEXT("revision"),S.Revision);for(auto E:Geometry->Values)if(E.Key!=TEXT("meshes"))R->SetField(FString(*E.Key),E.Value);if(S.Action==TEXT("geometry")){const FString Directory=S.Root/TEXT("geometry");IFileManager::Get().MakeDirectory(*Directory,true);const FString Path=Directory/(S.RequestId+TEXT(".json"));if(!FFileHelper::SaveStringToFile(Encode(Geometry.ToSharedRef()),*(Path+TEXT(".tmp")),FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)||!IFileManager::Get().Move(*Path,*(Path+TEXT(".tmp")),true)){Finish(S,nullptr,TEXT("Cannot save geometry"));return;}R->SetStringField(TEXT("geometry"),Path);}Finish(S,R);return;}
 if(S.Action==TEXT("save")){if(!PendingProperties.IsEmpty()){Finish(S,nullptr,TEXT("Apply staged properties before saving"));return;}FString Name;S.Request->TryGetStringField(TEXT("name"),Name);if(Name.IsEmpty()||Name.Len()>80){Finish(S,nullptr,TEXT("Invalid card name"));return;}for(TCHAR C:Name)if(!FChar::IsAlnum(C)&&C!=TEXT('_')&&C!=TEXT('-')&&C!=TEXT(' ')){Finish(S,nullptr,TEXT("Use letters, numbers, spaces, dash or underscore for card name"));return;}
  const FString Path=S.Root/TEXT("cards")/(Name+TEXT("_")+FGuid::NewGuid().ToString(EGuidFormats::Digits)+TEXT(".png"));FString Error;const FString Pack=UKKCardWorkspace::PortableSourcePath(Entries[SelectedIndex].Path);if(Pack.EndsWith(TEXT(".okpreview"))&&IFileManager::Get().Copy(*FPaths::ChangeExtension(Path,TEXT("okpreview")),*Pack,false)!=COPY_OK){Finish(S,nullptr,TEXT("Failed copying portable resources"));return;}if(NicknameBox)Selected.Nickname=NicknameBox->GetText().ToString();if(!UKKCardWriter::SaveWithEdits(Selected,Path,Error)){Finish(S,nullptr,Error);return;}OKReaderMods::Saved(this,Path);auto R=State(this,S);R->SetStringField(TEXT("saved_card"),Path);Finish(S,R);return;}
 // squeeze_step: her skin's lag on by a clock of the caller's own, `steps` solves of `dt_s` each (ok.Squeeze.Manual 1, or the
 // tick's solves run between them). Answers as squeeze_stats.
 if(S.Action==TEXT("squeeze_step")){double Dt=0,Steps=1;
  if(!S.Request->TryGetNumberField(TEXT("dt_s"),Dt)||!FMath::IsFinite(Dt)||Dt<0||Dt>0.1){Finish(S,nullptr,TEXT("dt_s must be 0 to 0.1"),TEXT("bad_request"));return;}
  S.Request->TryGetNumberField(TEXT("steps"),Steps);if(!FMath::IsFinite(Steps)||Steps<1||Steps>6000){Finish(S,nullptr,TEXT("steps must be 1 to 6000"),TEXT("bad_request"));return;}
  if(!PreviewActor->StepSqueeze(float(Dt),int32(Steps))){Finish(S,nullptr,TEXT("ok.Squeeze is 0"),TEXT("bad_request"));return;}
  S.SqueezeAfter=PreviewActor->SqueezeTicks;S.Phase=7;return;}
 if(S.Action==TEXT("squeeze_set")||S.Action==TEXT("squeeze_stats")){FString Error;
  if(S.Action==TEXT("squeeze_set")&&!SqueezeSet(S,PreviewActor,Error)){Finish(S,nullptr,Error,TEXT("bad_request"));return;}
  S.SqueezeAfter=PreviewActor->SqueezeTicks;S.Phase=7;return;}
 Finish(S,nullptr,TEXT("Unknown action"));
}

void UOKCharacterController::CancelCharacterMCP()
{
 if(!CharacterMCP)return;auto& S=*CharacterMCP;FTSTicker::RemoveTicker(S.StudioTicker);if(S.Request)OKCharacterMCP::Finish(S,nullptr,TEXT("Character editor closed"));else OKCharacterMCP::RestoreCamera(S);CharacterMCP.Reset();
}
