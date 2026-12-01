#include "OKCharacterMCPGeometry.h"
#include "OKPaintSkinning.h"
#include "KKPreviewActor.h"
#include "Components/PoseableMeshComponent.h"
#include "ProceduralMeshComponent.h"
#include "GameFramework/PlayerController.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/World.h"
#include "UnrealClient.h"

namespace {
using FRows=TArray<TSharedPtr<FJsonValue>>;
FRows Vector(const FVector& V){return {MakeShared<FJsonValueNumber>(V.X),MakeShared<FJsonValueNumber>(V.Y),MakeShared<FJsonValueNumber>(V.Z)};}
}
TSharedPtr<FJsonObject> OKCharacterMCPGeometry(AKKPreviewActor* Actor,FString& Error)
{
 if(!Actor){Error=TEXT("Character unavailable");return nullptr;}
 Actor->EnsurePrivateGpuQueryGeometry();
 FRows Meshes,Landmarks;FBox Bounds(ForceInit);int32 Count=0,Triangles=0;
 for(const auto& Part:Actor->Parts){
  if(Part.Role!=TEXT("body")&&Part.Role!=TEXT("head"))continue;
  auto Add=[&](const TArray<FVector>& Vertices,const TArray<uint32>& Indices){
   if(Vertices.IsEmpty()||Indices.IsEmpty())return;
   auto Mesh=MakeShared<FJsonObject>();FRows Positions,Faces;
   for(const auto& V:Vertices){if(V.ContainsNaN()){Error=TEXT("Nonfinite posed geometry");return;}Positions.Add(MakeShared<FJsonValueArray>(Vector(V)));Bounds+=V;}
   for(int32 I=0;I+2<Indices.Num();I+=3){if(Indices[I]>=uint32(Vertices.Num())||Indices[I+1]>=uint32(Vertices.Num())||Indices[I+2]>=uint32(Vertices.Num())){Error=TEXT("Invalid mesh triangle index");return;}Faces.Add(MakeShared<FJsonValueArray>(FRows{MakeShared<FJsonValueNumber>(Indices[I]),MakeShared<FJsonValueNumber>(Indices[I+1]),MakeShared<FJsonValueNumber>(Indices[I+2])}));}
   Mesh->SetStringField(TEXT("role"),Part.Role);Mesh->SetNumberField(TEXT("part"),Part.SessionIndex);Mesh->SetArrayField(TEXT("vertices"),Positions);Mesh->SetArrayField(TEXT("triangles"),Faces);Meshes.Add(MakeShared<FJsonValueObject>(Mesh));Count+=Vertices.Num();Triangles+=Indices.Num()/3;
  };
  bool Skinned=false;const FName Tag=*FString::Printf(TEXT("KKSessionPart_%d"),Part.SessionIndex);
  if(!Part.PrivateGpuDisplay)for(auto Skin:Actor->SkelFollowers)if(Skin&&Skin->GetName()==FString::Printf(TEXT("Skel_%d"),Part.SessionIndex)&&Skin->ComponentTags.Contains(Tag)){
   FOKPaintPose Pose;if(!Pose.Prepare(Skin)){
    // Which of FOKPaintPose::Prepare's requirements is missing (a packaged game differs from the editor here).
    const auto* Mesh=Cast<USkeletalMesh>(Skin->GetSkinnedAsset());const auto* Render=Mesh?Mesh->GetResourceForRendering():nullptr;
    const auto* Lod=Render&&!Render->LODRenderData.IsEmpty()?&Render->LODRenderData[0]:nullptr;const auto* W=Skin->GetSkinWeightBuffer(0);
    Error=FString::Printf(TEXT("Current skin geometry has no readable CPU data (part %d: registered=%d meshobject=%d render=%d weights=%d weightdata=%d verts=%d/%d positions=%d)"),
     Part.SessionIndex,int32(Skin->IsRegistered()),int32(Skin->GetMeshObject()!=nullptr),int32(Lod!=nullptr),int32(W!=nullptr),int32(W&&W->GetDataVertexBuffer()->GetWeightData()!=nullptr),
     W?int32(W->GetNumVertices()):-1,Lod?int32(Lod->GetNumVertices()):-1,int32(Lod&&Lod->StaticVertexBuffers.PositionVertexBuffer.GetVertexData()!=nullptr));
    return nullptr;}TArray<FVector> Vertices;for(uint32 I=0;I<Pose.LOD->GetNumVertices();++I)Vertices.Add(Pose.Position(I));
   TArray<uint32> Indices;const auto* Buffer=Pose.LOD->MultiSizeIndexContainer.GetIndexBuffer();for(const auto& Section:Pose.LOD->RenderSections)if(!Section.bDisabled)for(uint32 I=0;I<Section.NumTriangles*3;++I)Indices.Add(Buffer->Get(Section.BaseIndex+I));Add(Vertices,Indices);Skinned=true;
  }
  // Section zero is the physical surface. Additional procedural sections are
  // extruded outline/overlay passes, not additional anatomical geometry.
  // Native GPU display can hide its CPU observer component. Garment visibility
  // can also mask skin. Neither changes the underlying anatomical surface.
  if(!Skinned&&Part.Comp)if(const auto* Section=Part.Comp->GetProcMeshSection(0)){TArray<FVector> Vertices;for(const auto& V:Section->ProcVertexBuffer)Vertices.Add(Part.Comp->GetRenderMatrix().TransformPosition(V.Position));Add(Vertices,Section->ProcIndexBuffer);}
  if(!Error.IsEmpty())return nullptr;
 }
 if(!Bounds.IsValid||Meshes.IsEmpty()){Error=TEXT("No body/head anatomical geometry available");return nullptr;}
 // Each landmark also as viewport pixels under the camera as it stands right now ("screen"), so a caller measuring
 // pixels can say where on the picture a bone is (the foreground eye sweep needs the eye / eyebrow region to tell
 // the feature painting on her eyes from the same feature painting on her nose; 2026-12-01). Off-screen or behind the
 // camera leaves "screen" out, it never guesses. "viewport" is that picture's size, so a screenshot of another size
 // can be scaled.
 TSharedPtr<FJsonObject> FaceOut;
 APlayerController* PC=Actor->GetWorld()?Actor->GetWorld()->GetFirstPlayerController():nullptr;
 if(Actor->BodySkel){auto* Skeleton=Actor->BodySkel.Get();for(int32 I=0;I<Skeleton->GetNumBones();++I){const auto Name=Skeleton->GetBoneName(I);const FVector Position=Skeleton->GetBoneLocation(Name,EBoneSpaces::WorldSpace);if(Position.ContainsNaN())continue;auto Item=MakeShared<FJsonObject>();Item->SetStringField(TEXT("bone"),Name.ToString());Item->SetArrayField(TEXT("position"),Vector(Position));
  FVector2D Screen;if(PC&&PC->ProjectWorldLocationToScreen(Position,Screen,false)&&FMath::IsFinite(Screen.X)&&FMath::IsFinite(Screen.Y))Item->SetArrayField(TEXT("screen"),FRows{MakeShared<FJsonValueNumber>(Screen.X),MakeShared<FJsonValueNumber>(Screen.Y)});
  Landmarks.Add(MakeShared<FJsonValueObject>(Item));}}
 // "face": where her eyes and eyebrows are and which way she looks, so a caller does not have to guess any of it
 // from bone names. Most cards' body skeleton has NO eye bones (the eye camera audit carries the same fallback), and
 // her facing cannot be read off bone positions at all -- the ok.ForegroundNear sweep spent a round photographing the
 // back of her head because it used an absolute camera angle (2026-12-01). Positions in cm, plus "screen" in viewport
 // pixels under the camera as it stands; "eyes_from" says whether the eye bones were there or the head bone stood in.
 if(Actor->BodySkel){
  auto* Skel=Actor->BodySkel.Get();
  const FTransform Actors=Actor->GetActorTransform();
  const FVector Fwd=Actors.TransformVectorNoScale(FVector(0,1,0)),Side=Actors.TransformVectorNoScale(FVector(1,0,0)),Up=Actors.TransformVectorNoScale(FVector(0,0,1));
  auto Bone=[&](const TCHAR* Name,FVector& Out){const FName N(Name);if(Skel->GetBoneIndex(N)==INDEX_NONE)return false;Out=Skel->GetSocketLocation(N);return !Out.ContainsNaN();};
  FVector EyeL,EyeR;FString From=TEXT("bones");
  // cf_J_Eye_t_L is what the eye camera audit looks for, and most cards do not have it; they do have the pupil bone
  // cf_J_hitomi_tx_L and the eyelid ring cf_J_Eye01_s_L (2026-12-01, C010). Falling straight through to "somewhere
  // above the head bone" put the eye circles of the foreground sweep about 2 cm too high, on her eyebrows.
  auto Eye=[&](const TCHAR* A,const TCHAR* B,const TCHAR* C,FVector& Out){return Bone(A,Out)||Bone(B,Out)||Bone(C,Out);};
  if(!(Eye(TEXT("cf_J_Eye_t_L"),TEXT("cf_J_hitomi_tx_L"),TEXT("cf_J_Eye_tx_L"),EyeL)
     &&Eye(TEXT("cf_J_Eye_t_R"),TEXT("cf_J_hitomi_tx_R"),TEXT("cf_J_Eye_tx_R"),EyeR))){
   FVector Head;
   if(Bone(TEXT("cf_j_head"),Head)||Bone(TEXT("cf_s_head"),Head)){
    const FVector Centre=Head+FVector(0,0,8)+Fwd*7;EyeL=Centre+Side*3.2;EyeR=Centre-Side*3.2;From=TEXT("head");
   } else From.Empty();
  }
  if(!From.IsEmpty()){
   FVector BrowL,BrowR;
   if(!(Bone(TEXT("cf_J_Mayu_L"),BrowL)&&Bone(TEXT("cf_J_Mayu_R"),BrowR))){BrowL=EyeL+Up*2.2+Fwd*0.3;BrowR=EyeR+Up*2.2+Fwd*0.3;}
   auto Face=MakeShared<FJsonObject>();
   Face->SetStringField(TEXT("eyes_from"),From);
   Face->SetArrayField(TEXT("forward"),Vector(Fwd));
   auto Put=[&](const TCHAR* Key,const FVector& P){
    auto Item=MakeShared<FJsonObject>();Item->SetArrayField(TEXT("position"),Vector(P));
    FVector2D Screen;if(PC&&PC->ProjectWorldLocationToScreen(P,Screen,false)&&FMath::IsFinite(Screen.X)&&FMath::IsFinite(Screen.Y))Item->SetArrayField(TEXT("screen"),FRows{MakeShared<FJsonValueNumber>(Screen.X),MakeShared<FJsonValueNumber>(Screen.Y)});
    Face->SetObjectField(Key,Item);};
   Put(TEXT("eye_left"),EyeL);Put(TEXT("eye_right"),EyeR);Put(TEXT("brow_left"),BrowL);Put(TEXT("brow_right"),BrowR);
   FaceOut=Face;
  }
 }
 auto R=MakeShared<FJsonObject>();R->SetStringField(TEXT("unit"),TEXT("centimeters"));R->SetStringField(TEXT("bounds_method"),TEXT("current_posed_triangle_vertices"));R->SetStringField(TEXT("coordinate_system"),TEXT("Unreal world XYZ, Z up; front looks along -Y, side along +X"));R->SetArrayField(TEXT("min"),Vector(Bounds.Min));R->SetArrayField(TEXT("max"),Vector(Bounds.Max));R->SetArrayField(TEXT("extent"),Vector(Bounds.GetSize()));R->SetNumberField(TEXT("vertex_count"),Count);R->SetNumberField(TEXT("triangle_count"),Triangles);R->SetArrayField(TEXT("meshes"),Meshes);R->SetArrayField(TEXT("landmarks"),Landmarks);
 if(FaceOut.IsValid())R->SetObjectField(TEXT("face"),FaceOut);
 if(GEngine&&GEngine->GameViewport&&GEngine->GameViewport->Viewport){const FIntPoint Size=GEngine->GameViewport->Viewport->GetSizeXY();R->SetArrayField(TEXT("viewport"),FRows{MakeShared<FJsonValueNumber>(Size.X),MakeShared<FJsonValueNumber>(Size.Y)});}
 return R;
}
