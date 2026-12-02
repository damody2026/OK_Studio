// Unity's draw order for her blended parts. Unity draws the transparent queues in order, and a translucent shader with
// ZWrite On writes depth, so what lies behind such a part is hidden from every part drawn after it: C087's qipao, given
// Shader Forge/main_item_studio_alpha (queue 3000) by Material Editor, writes depth, and her garter stockings (queue
// 3060) belong behind it. UE translucency writes no depth, so without this her stockings are drawn over the dress and
// look like white lace on it. The card reader (AKKPreviewActor::RankOwnBlendedParts) and OK Studio
// (AOKSceneActor::RankBlendedParts) rank their blended parts one by one; here every part of one heroine is drawn by one
// merged component, which carries one draw rank and one custom depth setting for all of its sections, so instead:
//   - her depth-writing sections are drawn once more into custom depth / stencil only (stencil
//     OKCrowdUnityDepthStencil = 1), like her front hair copy (AttachFrontHair);
//   - her drawn copy carries rank OKCrowdUnityDepthRank = 2, so her translucent materials drop the pixels where such a
//     part is nearer (OKAddUnityTranslucentDepthTest: stencil below the rank, custom depth nearer).
// What this cannot express: a blended section that is BEHIND a writer and that Unity draws BEFORE it (a lower queue, or
// the same queue farther off) is dropped here, where Unity would blend it under the writer. The difference shows only
// through a writer's own transparency, and only on heroines who have a writer at all; everyone else keeps rank 0, which
// tests nothing. A per-section rank would need her sections split across components, which would also reorder her
// translucent parts against other heroines' — measured as the worse trade (Docs/CROWD_UNITY_DRAW_ORDER.md).
// Her foreground stencil starts at 2 so her front hair copy, which writes custom depth too, is never taken for a
// writer. Where both write the same pixel the nearer wins, as Unity's one depth buffer does; a front hair copy that
// wins there leaves a stencil the test ignores, so it drops nothing rather than dropping the wrong thing.
// OK_UNITY_DEPTH_TEST=0 (the diagnostic the card reader and OK Studio use): no copy and no rank, so nothing is tested.
void AttachDepthOrder(FEntry& E, const FGuid& ProviderId)
{
 if(auto* Old=E.DepthOrderGpu.Get())Old->DestroyComponent();
 E.DepthOrderGpu.Reset();E.DepthOrderEye=FVector(TNumericLimits<double>::Max());E.DepthOrderNear=false;
 static const bool Off=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_UNITY_DEPTH_TEST"))==TEXT("0");
 if(auto* Main=E.Gpu.Get())Main->SetCustomPrimitiveDataFloat(OKUnityDrawRankIndex,Off||E.DepthOrderSlots.IsEmpty()?0.f:OKCrowdUnityDepthRank);
 if(Off||E.DepthOrderSlots.IsEmpty())return;
 if(!TearParent.IsValid()||!E.Mesh.IsValid()){UE_LOG(LogTemp,Warning,TEXT("Runtime draw order %s: no copy for %d depth-writing slots"),*E.Id,E.DepthOrderSlots.Num());return;}
 auto* O=Owner.Get();auto* G=NewObject<UInstancedSkinnedMeshComponent>(O);O->AddInstanceComponent(G);G->SetSkinnedAssetAndUpdate(E.Mesh.Get());
 auto* Provider=NewObject<UOKIndependentTransformProvider>(G);Provider->SetRuntimeProviderId(ProviderId);Provider->SetDiagnosticBounds(E.AnimationBounds);G->SetTransformProvider(Provider);
 G->SetAnimationMinScreenSize(-1);G->SetCollisionEnabled(ECollisionEnabled::NoCollision);G->SetCastShadow(false);
 G->SetRenderInMainPass(false);G->SetRenderInDepthPass(false);G->SetRenderCustomDepth(true);G->SetCustomDepthStencilValue(OKCrowdUnityDepthStencil);
 // Every other slot is hidden, and takes a translucent material the custom depth pass skips as well (her front hair
 // copy does the latter): hiding it is what keeps the copy cheap, the material is what makes a missed hide harmless.
 for(int32 S=0;S<E.Mesh->GetMaterials().Num();++S)if(!E.DepthOrderSlots.Contains(S))G->SetMaterial(S,TearParent.Get());
 G->SetVisibility(false);G->AddInstance(FTransform::Identity,0);G->RegisterComponent();G->SetComponentTickEnabled(false);E.DepthOrderGpu=G;
 for(int32 S=0;S<E.Mesh->GetMaterials().Num();++S)if(!E.DepthOrderSlots.Contains(S))G->ShowMaterialSection(S,0,false,0);
 // The stencil half of custom depth (r.CustomDepth 3) is off by default; OKStartCrowdRuntimeScene sets it already.
 if(auto* V=IConsoleManager::Get().FindConsoleVariable(TEXT("r.CustomDepth")))if(V->GetInt()!=3)V->Set(3,ECVF_SetByCode);
 FString Queues;for(const int32 Q:E.DepthOrderQueues)Queues+=FString::Printf(TEXT(" %d"),Q);
 UE_LOG(LogTemp,Display,TEXT("Runtime draw order %s: depth-writing blended slots=%d queues:%s stencil=%d rank=%.0f"),
  *E.Id,E.DepthOrderSlots.Num(),*Queues,OKCrowdUnityDepthStencil,OKCrowdUnityDepthRank);
}
