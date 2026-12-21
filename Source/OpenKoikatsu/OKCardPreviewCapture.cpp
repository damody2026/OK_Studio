#include "OKCardPreviewCapture.h"
#include "OKReaderText.h"
#include "OKBusyProgress.h"
#include "KKPreviewActor.h"
#include "KKAnimatedPng.h"
#include "KKCardReader.h"
#include "KKCardWriter.h"
#include "OKGalleryWidget.h"
#include "Components/Image.h"
#include "Components/EditableTextBox.h"
#include "KKCardWorkspace.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "UObject/UObjectIterator.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Components/StaticMeshComponent.h"
#include "Components/PoseableMeshComponent.h"
#include "Materials/Material.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Engine/StaticMesh.h"
#include "Engine/Texture2D.h"
#include "ImageUtils.h"
#include "Engine/TextureRenderTarget2D.h"
#include "EngineUtils.h"
#include "ProceduralMeshComponent.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "SkeletalRenderPublic.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "Modules/ModuleManager.h"
#include "TimerManager.h"
#include "ShaderCompiler.h"
#include "HAL/IConsoleManager.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Async/Async.h"
#include "Async/ParallelFor.h"

namespace OKCardPreviewCapture
{
UTexture2D* ReadPicture(const FString& Source)
{
    if (Source.IsEmpty()) return nullptr;
    if (!Source.StartsWith(TEXT("color:"))) return FImageUtils::ImportFileAsTexture2D(Source);
    UTexture2D* Texture = UTexture2D::CreateTransient(1, 1, PF_B8G8R8A8);
    if (!Texture) return nullptr;
    FByteBulkData& Data = Texture->GetPlatformData()->Mips[0].BulkData;
    *static_cast<FColor*>(Data.Lock(LOCK_READ_WRITE)) = FColor::FromHex(Source.Mid(6)).WithAlpha(255);
    Data.Unlock();
    Texture->UpdateResource();
    return Texture;
}

UProceduralMeshComponent* MakePicturePlane(AActor* Owner, UTexture2D* Texture, bool bTranslucent)
{
    if (!Texture || !Owner) return nullptr;
    UMaterialInterface* Base = LoadObject<UMaterialInterface>(nullptr, bTranslucent
        ? TEXT("/Engine/EngineMaterials/Widget3DPassThrough_Translucent.Widget3DPassThrough_Translucent")
        : TEXT("/Engine/EngineMaterials/Widget3DPassThrough_Opaque.Widget3DPassThrough_Opaque"));
    if (!Base) return nullptr;
    auto* Plane = NewObject<UProceduralMeshComponent>(Owner);
    Owner->AddInstanceComponent(Plane);
    const double HalfWidth = 0.5 * Texture->GetSizeX() / FMath::Max(1, Texture->GetSizeY());
    Plane->CreateMeshSection(0,
        {{-HalfWidth,-0.5,0},{-HalfWidth,0.5,0},{HalfWidth,0.5,0},{HalfWidth,-0.5,0}},
        {0,1,2,0,2,3}, {{0,0,1},{0,0,1},{0,0,1},{0,0,1}},
        {{0,0},{0,1},{1,1},{1,0}}, {}, {}, false);
    Plane->SetMaterial(0, Base);
    Plane->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    Plane->SetCastShadow(false);
    Plane->bReceivesDecals = false;
    UMaterialInstanceDynamic* Material = Plane->CreateDynamicMaterialInstance(0, Base);
    Material->SetTextureParameterValue(TEXT("SlateUI"), Texture);
    Plane->RegisterComponent();
    return Plane;
}

void PlacePicturePlane(UProceduralMeshComponent& Plane, const FVector& Location, const FRotator& Rotation,
    double Distance, double Width, double Height, bool bFit)
{
    const FVector Forward = Rotation.Vector();
    const FVector Up = Rotation.RotateVector(FVector::UpVector);
    const FVector Right = Rotation.RotateVector(FVector::RightVector);
    Plane.SetWorldLocationAndRotation(Location + Forward * Distance, FRotationMatrix::MakeFromXY(Right, -Up).Rotator());
    const double Aspect = Plane.GetProcMeshSection(0)->SectionLocalBox.GetSize().X;
    const double Scale = bFit ? FMath::Min(Width / Aspect, Height) : FMath::Max(Width / Aspect, Height);
    Plane.SetWorldScale3D(FVector(Scale, Scale, 1));
}

// Face-mesh widths across a HairDeck reference view. 1.5 until 2026-11-26: about 21 cm, which cut her hair off at the
// chin and made HairDeck draw a short cap (the user: "這頭髮也少太多了"). Five face widths takes in her whole upper
// body (the user), so the longest hair is in the picture whatever she wears.
static constexpr double HairRefWidth=5.0;
// How the HairDeck reference picture is framed (Docs/HAIRDECK.md): 0 the old face-centred 1.5 face widths, 1 (the
// default) her face and all of her hair grown 4% -- HairDeck's own framing, 2 that box but at least five face widths,
// hanging below her face -- her whole upper body. Measured on lan x luo_tianyi_2024 seed 7001, same seed throughout:
// 0 gave a short bob (91 strands, the ends 0.18 below the crown), 1 the knee-length braids both parents have (111,
// 0.73), 2 hair that flew off her head and lay on the floor (100, 1.13, reaching 0.79 behind her) -- at five face
// widths her face is an eighth of the picture and the model reads her sleeves and legs as hair.
static TAutoConsoleVariable<int32> CVarHairRefFraming(TEXT("ok.HairRefFraming"),1,
    TEXT("HairDeck reference framing: 0 face x1.5, 1 face+hair box, 2 upper body (five face widths)."));
// Degrees the reference camera goes round her, 0 facing her: 180 is the back of her head, 135 three-quarters behind.
// HairDeck is trained on front views, so this is for trying whether the back of a long hairstyle tells it more.
static TAutoConsoleVariable<float> CVarHairRefYaw(TEXT("ok.HairRefYaw"),0.f,
    TEXT("Degrees round her for the HairDeck reference view (0 front, 180 back)."));
struct FJob : TSharedFromThis<FJob>
{
    TWeakObjectPtr<AKKPreviewActor> Actor;
    TWeakObjectPtr<USceneCaptureComponent2D> Camera;
    TWeakObjectPtr<UProceduralMeshComponent> Pictures[3];
    FComplete Complete;
    TArray<TArray<uint8>> Views;
    // Read-back pixels (linear-target bytes); converted to sRGB and PNG-encoded off the game thread at the end.
    TArray<TArray<FColor>> RawViews;
    FBox Body{ForceInit}, Face{ForceInit};
    bool WasTicking=false, Pending=false, Finished=false;
    TWeakObjectPtr<UWorld> World;
    int32 View=0, Waits=0;
    // Body-only (OK card): views 1..3 are captured and View starts at 1.
    bool BodyOnly=false;
    // HairDeck reference (breeding): view 0 only, her face and all of her hair in the crop, as HairDeck's own
    // preprocessing frames it (SAM 3 over hair + face, grown 8%).
    bool HairRef=false;
    FBox FaceMesh{ForceInit};
    // Her hair, to frame the HairDeck reference by. Until 2026-11-26 the crop was HairRefWidth face widths wide, which
    // is about 21 cm: long hair hung far outside it, HairDeck never saw it, and the hair it drew for a bred child was
    // a short cap ("這頭髮也少太多了", the user). Her hair is the parts a cooked game draws as hair, which is what the
    // non-hair accessories list leaves (`portable::hairdeck::visible_hair_parts` draws the same line).
    FBox Hair{ForceInit};
    uint64 Frame=0, ObservedFrame=MAX_uint64;
    double Started=FPlatformTime::Seconds();
    FTimerHandle Timer;
    // On the progress bar while the views are taken (several frames, and cold materials can make it many more).
    OKBusy::FScope Busy{OKReaderT(TEXT("reader.capture.busy_shoot"))};

    void Finish(FString Error)
    {
        // ClearTimer releases the delegate's last reference to this job.
        const auto KeepAlive=AsShared();
        if(Finished)return;Finished=true;
        if(auto* W=World.Get())W->GetTimerManager().ClearTimer(Timer);
        if(AKKPreviewActor* A=Actor.Get()) {A->GetWorldTimerManager().ClearTimer(Timer);A->SetActorTickEnabled(WasTicking);}
        if(auto* C=Camera.Get()) C->DestroyComponent();
        for (const auto& Picture : Pictures)
            if (auto* Plane = Picture.Get()) Plane->DestroyComponent();
        if(!Error.IsEmpty()||RawViews.IsEmpty()){Complete(MoveTemp(Views),MoveTemp(Error));return;}
        // zlib level 9 (~20% smaller frames than the encoder's default 3) costs ~0.7 s per view: the views are
        // encoded in parallel on workers, and the caller continues on the game thread.
        const auto Encoding=MakeShared<OKBusy::FScope,ESPMode::ThreadSafe>(OKReaderT(TEXT("reader.capture.busy_encode")));
        Async(EAsyncExecution::ThreadPool,[Raw=MoveTemp(RawViews),Done=MoveTemp(Complete),Encoding]() mutable
        {
            TArray<TArray<uint8>> Encoded;Encoded.SetNum(Raw.Num());TArray<bool> Ok;Ok.Init(false,Raw.Num());
            ParallelFor(Raw.Num(),[&](int32 I)
            {
                // The linear target avoids renderer gamma being applied twice. PNG
                // BGRA bytes must then be encoded to sRGB once, including dark colors.
                for(FColor& P:Raw[I]) P=FLinearColor(P.R/255.f,P.G/255.f,P.B/255.f,1.f).ToFColorSRGB();
                auto Wrapper=FModuleManager::GetModuleChecked<IImageWrapperModule>("ImageWrapper").CreateImageWrapper(EImageFormat::PNG);
                if(!Wrapper.IsValid()||!Wrapper->SetRaw(Raw[I].GetData(),Raw[I].Num()*sizeof(FColor),768,1024,ERGBFormat::BGRA,8))return;
                const TArray64<uint8>& Png=Wrapper->GetCompressed(-9);
                Encoded[I].Append(Png.GetData(),int32(Png.Num()));Ok[I]=!Encoded[I].IsEmpty();
            });
            FString EncodeError=Ok.Contains(false)?OKReaderT(TEXT("reader.capture.encode_failed")):FString();
            AsyncTask(ENamedThreads::GameThread,[Encoded=MoveTemp(Encoded),EncodeError,Done=MoveTemp(Done),Encoding]() mutable{Done(MoveTemp(Encoded),EncodeError);});
        });
    }
    void Step()
    {
        auto* A=Actor.Get();auto* C=Camera.Get();
        if(!A||!C){Finish(OKReaderT(TEXT("reader.capture.gone")));return;}
        // Timers may run multiple times during a slow frame; require rendered frames.
        if(GFrameCounter==ObservedFrame) return;
        ObservedFrame=GFrameCounter;
        // Shader compilation and slow frames can invoke a timer many times.
        // Count actual frames and allow cold material preparation a bounded 5m.
        if(FPlatformTime::Seconds()-Started>300){Finish(OKReaderT(TEXT("reader.capture.timeout")));return;}
        ++Waits;
        if(GShaderCompilingManager&&GShaderCompilingManager->IsCompiling())return;
        if(Pending)
        {
            if(GFrameCounter<Frame+4) return;
            TArray<FColor> Pixels;FReadSurfaceDataFlags Flags(RCM_UNorm);Flags.SetLinearToGamma(false);
            if(!C->TextureTarget->GameThread_GetRenderTargetResource()->ReadPixels(Pixels,Flags)||Pixels.Num()!=768*1024)
            {Finish(OKReaderT(TEXT("reader.capture.no_target")));return;}
            RawViews.Add(MoveTemp(Pixels));
            Pending=false;++View;
            if(View==(HairRef?1:4)){Finish(FString());return;}
        }
        // Allow initial texture/shader streaming, the studio scene (and a T-pose switch) to settle.
        if(RawViews.IsEmpty() && Waits<90) return;
        if(HairRef)
        {
            // Her face and all of her hair, grown 8% -- HairDeck's own framing. A square: both the reference and a
            // mixed second image have to be head-centred squares for the same DINOv3 token to land on the same part
            // of the head. Her hair reaching her waist makes a tall crop; the face stays in the middle of it, so the
            // model sees the whole hairstyle instead of a crop that cut it off at the chin.
            // The target is 768 x 1024 and the crop box breeding passes (0,143,768,911) is its middle square, so the
            // square the model sees is OrthoWidth across and OrthoWidth tall: both sides of the crop fit in it.
            const int32 Mode=CVarHairRefFraming.GetValueOnGameThread();
            FBox Crop=FaceMesh;if(Mode>0&&Hair.IsValid)Crop+=Hair;
            if(Mode>0)Crop=Crop.ExpandBy(Crop.GetSize().GetMax()*.04);
            const FVector Size=Crop.GetSize();
            const double Faces=FMath::Max(FaceMesh.GetSize().X,FaceMesh.GetSize().Z);
            const double Side=Mode==0?FaceMesh.GetSize().X*1.5
                : Mode==1?FMath::Max(Size.X,Size.Z)
                : FMath::Max3(Size.X,Size.Z,Faces*HairRefWidth);
            // Mode 2: her face sits in the upper part of the square, as it does in a character picture -- the square
            // hangs below her face unless her hair already pulls the crop lower.
            FVector Look=Mode==0?FaceMesh.GetCenter():Crop.GetCenter();
            if(Mode==2){Look.X=FaceMesh.GetCenter().X;Look.Z=FMath::Min(FaceMesh.GetCenter().Z-Side*.3,Crop.GetCenter().Z);}
            const FVector Axis=FVector(0,1,0).RotateAngleAxis(CVarHairRefYaw.GetValueOnGameThread(),FVector(0,0,1));
            C->SetWorldLocationAndRotation(Look+Axis*500,(-Axis).Rotation());
            C->OrthoWidth=Side;
            UE_LOG(LogTemp,Display,TEXT("OK HairDeck reference: mode %d yaw %.0f, face+hair %.1f x %.1f cm (face %.1f, hair %s), square %.1f cm at z %.1f"),
                Mode,CVarHairRefYaw.GetValueOnGameThread(),Size.X,Size.Z,FaceMesh.GetSize().X,Hair.IsValid?TEXT("yes"):TEXT("none"),Side,Look.Z);
            C->CaptureScene();Frame=GFrameCounter;Pending=true;
            return;
        }
        const FBox& Bounds=View==0?Face:Body;
        const FVector Look=Bounds.GetCenter();
        const FVector Axis=View==2?FVector(-1,0,0):View==3?FVector(0,-1,0):FVector(0,1,0);
        C->SetWorldLocationAndRotation(Look+Axis*500,(Look-(Look+Axis*500)).Rotation());
        const FVector Size=Bounds.GetSize();
        C->OrthoWidth=View==0?FMath::Max(Size.X,Size.Z*.75)*1.25:FMath::Max3(Size.X,Size.Y,Size.Z*.75)*1.10;
        const double Distances[] = {750.0, 15.0, 900.0};
        for (int32 Index = 0; Index < 3; ++Index)
            if (auto* Plane = Pictures[Index].Get()) PlacePicturePlane(*Plane, C->GetComponentLocation(),
                C->GetComponentRotation(), Distances[Index], C->OrthoWidth, C->OrthoWidth * 1024.0 / 768.0, Index < 2);
        C->CaptureScene();Frame=GFrameCounter;Pending=true;
    }
};

static void Start(AKKPreviewActor* Actor,FComplete Complete,bool bBodyOnly,bool bHairRef=false,
    const FString& Back=FString(),const FString& Front=FString(),const FString& Background=FString());

void Begin(AKKPreviewActor* Actor,FComplete Complete){Start(Actor,MoveTemp(Complete),false);}
void BeginFramed(AKKPreviewActor* Actor,FComplete Complete,const FString& Back,const FString& Front,const FString& Background)
{
    Start(Actor,MoveTemp(Complete),false,false,Back,Front,Background);
}

void BeginHairReference(AKKPreviewActor* Actor,FComplete Complete){Start(Actor,MoveTemp(Complete),false,true);}

void BeginTPoseViews(AKKPreviewActor* Actor,FComplete Complete)
{
    if(!IsValid(Actor)||!Actor->GetWorld()){Complete({},OKReaderT(TEXT("reader.capture.load_3d_first")));return;}
    // T-pose first; the bounds are read a few frames later so the views frame the posed (wider) character.
    Actor->SetPoseMode(0);
    TWeakObjectPtr<AKKPreviewActor> Weak(Actor);
    FTimerHandle Delay;
    Actor->GetWorldTimerManager().SetTimer(Delay,FTimerDelegate::CreateLambda([Weak,Complete=MoveTemp(Complete)]() mutable
    {
        if(AKKPreviewActor* A=Weak.Get())Start(A,MoveTemp(Complete),true);else Complete({},OKReaderT(TEXT("reader.capture.gone")));
    }),.3f,false);
}

static void Start(AKKPreviewActor* Actor,FComplete Complete,bool bBodyOnly,bool bHairRef,
    const FString& Back,const FString& Front,const FString& Background)
{
    if(!IsValid(Actor)||!Actor->GetWorld()){Complete({},OKReaderT(TEXT("reader.capture.load_3d_first")));return;}
    auto Job=MakeShared<FJob>();Job->Actor=Actor;Job->World=Actor->GetWorld();Job->Complete=MoveTemp(Complete);
    Job->BodyOnly=bBodyOnly;Job->HairRef=bHairRef;Job->View=bBodyOnly?1:0;
    // The views are encoded on workers; the module is loaded here, on the game thread.
    FModuleManager::LoadModuleChecked<IImageWrapperModule>("ImageWrapper");
    Job->WasTicking=Actor->IsActorTickEnabled();Actor->SetActorTickEnabled(false);
    Actor->EnsurePrivateGpuQueryGeometry();
    TSet<FName> FaceMeshes;
    for(const auto& P:Actor->Parts) if(P.bFaceSphereNormals) FaceMeshes.Add(*FString::Printf(TEXT("Skel_%d"),P.SessionIndex));
    // Her hair: hair parts, and accessories that are not among the accessories that are not hair.
    TSet<FName> HairMeshes;TSet<int32> HairParts;
    if(bHairRef)
    {
        const TSet<int32> NotHair(Actor->Session.NonHairAccessories());
        for(const auto& P:Actor->Parts)
            if(P.Role.StartsWith(TEXT("hair"))||(P.Role==TEXT("accessory")&&!NotHair.Contains(P.SessionIndex)))
            {HairParts.Add(P.SessionIndex);HairMeshes.Add(*FString::Printf(TEXT("Skel_%d"),P.SessionIndex));}
    }
    TArray<FVector> Points;
    for(UPoseableMeshComponent* Mesh:Actor->SkelFollowers) if(IsValid(Mesh)&&Mesh->IsVisible()&&Mesh->GetMeshObject())
    {
        TArray<FFinalSkinVertex> Vertices;Mesh->GetCPUSkinnedVertices(Vertices,0);
        const bool bHair=HairMeshes.Contains(Mesh->GetFName());
        for(const auto& V:Vertices)
        {
            const FVector P=Mesh->GetComponentTransform().TransformPosition(FVector(V.Position));
            Points.Add(P);Job->Body+=P;if(FaceMeshes.Contains(Mesh->GetFName()))Job->Face+=P;if(bHair)Job->Hair+=P;
        }
    }
    for(const auto& Part:Actor->Parts) if(IsValid(Part.Comp)&&Part.Comp->IsVisible())
        for(int32 S=0;S<Part.Comp->GetNumSections();++S) if(auto* Section=Part.Comp->GetProcMeshSection(S);Section&&Section->bSectionVisible)
            for(const auto& V:Section->ProcVertexBuffer)
            {const FVector P=Part.Comp->GetRenderMatrix().TransformPosition(V.Position);Points.Add(P);Job->Body+=P;if(Part.bFaceSphereNormals)Job->Face+=P;if(HairParts.Contains(Part.SessionIndex))Job->Hair+=P;}
    if(!Job->Body.IsValid){Job->Finish(OKReaderT(TEXT("reader.capture.no_mesh")));return;}
    if(!Job->Face.IsValid)
    {
        const FVector Center=Job->Body.GetCenter();const double Top=Job->Body.Max.Z;
        Job->Face=FBox(FVector(Center.X-12,Center.Y-12,Top-32),FVector(Center.X+12,Center.Y+12,Top));
    }
    Job->FaceMesh=Job->Face;
    // Include nearby hair above the face, without pulling T-pose hands into the crop.
    const FBox Face=Job->Face;const FVector Center=Face.GetCenter();
    for(const auto& P:Points) if(P.Z>=Face.Min.Z-2&&P.Z<=Face.Max.Z+18&&FMath::Abs(P.X-Center.X)<Face.GetSize().X*.85&&FMath::Abs(P.Y-Center.Y)<30)Job->Face+=P;
    auto* Capture=NewObject<USceneCaptureComponent2D>(Actor);
    Actor->AddInstanceComponent(Capture);Capture->RegisterComponent();Job->Camera=Capture;
    Capture->bCaptureEveryFrame=false;Capture->bCaptureOnMovement=false;Capture->ProjectionType=ECameraProjectionMode::Orthographic;
    Capture->CaptureSource=ESceneCaptureSource::SCS_FinalColorLDR;Capture->PrimitiveRenderMode=ESceneCapturePrimitiveRenderMode::PRM_UseShowOnlyList;
    Capture->ShowOnlyActorComponents(Actor);
    if (Back.IsEmpty() && Background.IsEmpty())
        for(TActorIterator<AActor> It(Actor->GetWorld());It;++It)
            if(It->ActorHasTag(TEXT("OKStudioBackdrop")))Capture->ShowOnlyActorComponents(*It);
    const FString* Sources[] = {&Back, &Front, &Background};
    for (int32 Index = 0; Index < 3; ++Index)
    {
        if (Sources[Index]->IsEmpty()) continue;
        auto* Plane = MakePicturePlane(Actor, ReadPicture(*Sources[Index]), Index < 2);
        if (!Plane) { Job->Finish(OKReaderT(TEXT("reader.page.maker_backdrop_unreadable"))); return; }
        Plane->SetVisibleInSceneCaptureOnly(true);
        Plane->SetTranslucentSortPriority(Index == 0 ? -1000 : 1000);
        Job->Pictures[Index] = Plane;
        Capture->ShowOnlyComponent(Plane);
    }
    if(bHairRef)
    {
        // Her accessories that are not her hair (bunny ears, hats, pins) are left out: HairDeck draws whatever sits on
        // her head as hair (the user, 2026-11-22). Hair made of accessories stays.
        const TSet<int32> Hide(Actor->Session.NonHairAccessories());
        TSet<FName> Tags;for(int32 I:Hide)Tags.Add(*FString::Printf(TEXT("KKSessionPart_%d"),I));
        TArray<UPrimitiveComponent*> Prims;Actor->GetComponents(Prims);
        for(UPrimitiveComponent* P:Prims) for(const FName& T:P->ComponentTags) if(Tags.Contains(T)){Capture->HideComponent(P);break;}
        for(const auto& Part:Actor->Parts) if(Hide.Contains(Part.SessionIndex)&&IsValid(Part.Comp))Capture->HideComponent(Part.Comp);
        UE_LOG(LogTemp,Display,TEXT("OK HairDeck reference: %d accessory parts left out"),Hide.Num());
    }
    Capture->ShowFlags.SetTemporalAA(false);Capture->ShowFlags.SetMotionBlur(false);
    if(Actor->StudioCam)Capture->PostProcessSettings=Actor->StudioCam->GetCameraComponent()->PostProcessSettings;
    Capture->PostProcessBlendWeight=1;
    auto* Target=NewObject<UTextureRenderTarget2D>(Capture);Target->ClearColor=FLinearColor(.18f,.18f,.18f,1.f);
    // Read tonemapped color in a linear target and explicitly encode PNG sRGB.
    Target->InitCustomFormat(768,1024,PF_B8G8R8A8,true);Target->UpdateResourceImmediate(true);Capture->TextureTarget=Target;
    Actor->GetWorldTimerManager().SetTimer(Job->Timer,FTimerDelegate::CreateLambda([Job](){Job->Step();}),.04f,true);
}
}

static FAutoConsoleCommandWithWorld ExportApngCard(
    TEXT("ok.ExportApngCard"),TEXT("Export portable card from OK_APNG_SOURCE_CARD to OK_APNG_OUTPUT as an OK card APNG (card image 3 s, T-pose front/side/back 1 s each)"),
    FConsoleCommandWithWorldDelegate::CreateLambda([](UWorld* World)
    {
        FString Source=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_SOURCE_CARD"));
        FString Output=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_OUTPUT"));
        const FString OutfitSetting=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_OUTFIT"));
        const int32 Outfit=OutfitSetting.IsEmpty()?0:FCString::Atoi(*OutfitSetting);
        FString ViewDirectory=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_VIEW_DIRECTORY"));
        if(ViewDirectory.IsEmpty())ViewDirectory=FPaths::ProjectSavedDir()/TEXT("APNGCards");
        auto Fail=[](const FString& Error){UE_LOG(LogTemp,Error,TEXT("APNG export: %s"),*Error);FPlatformMisc::RequestExitWithStatus(false,1);};
        if(!World||Source.IsEmpty()||Output.IsEmpty()){Fail(TEXT("Missing world/source/output"));return;}
        IFileManager::Get().MakeDirectory(*(FPaths::ProjectSavedDir()/TEXT("APNGCards")),true);
        IFileManager::Get().MakeDirectory(*FPaths::GetPath(Output),true);
        FKKCharacterFile Card;FString Error;
        if(!UKKCardReader::LoadFromFile(Source,Card,Error)){Fail(Error);return;}
        const FString Height=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_BODY_HEIGHT"));
        const FString Bust=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_BODY_BUST"));
        if(!Height.IsEmpty()&&Card.Body.ShapeValueBody.IsValidIndex(0))Card.Body.ShapeValueBody[0]=FCString::Atof(*Height);
        if(!Bust.IsEmpty()&&Card.Body.ShapeValueBody.IsValidIndex(4))Card.Body.ShapeValueBody[4]=FCString::Atof(*Bust);
        auto* Actor=World->SpawnActor<AKKPreviewActor>();
        if(!Actor||!Actor->Session.Open(FString(),Source,Outfit,Error)||!Actor->LoadSession(Error)){Fail(Error);return;}
        Actor->ApplyShapes(Card.Face.ShapeValueFace,Card.Body.ShapeValueBody);Actor->SetupStudioView();
        // Diagnostic capture: distinguish missing neck geometry from an alpha mask.
        if(FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_SOLID_BODY"))==TEXT("1"))
        {
            auto* Material=UMaterial::GetDefaultMaterial(MD_Surface);
            for(const auto& Part:Actor->Parts)if(Part.Role==TEXT("body"))
            {
                const FName Name(*FString::Printf(TEXT("Skel_%d"),Part.SessionIndex));
                for(UPoseableMeshComponent* Mesh:Actor->SkelFollowers)if(IsValid(Mesh)&&Mesh->GetFName()==Name)
                    for(int32 Slot=0;Slot<Mesh->GetNumMaterials();++Slot)Mesh->SetMaterial(Slot,Material);
                if(IsValid(Part.Comp))for(int32 Slot=0;Slot<Part.Comp->GetNumMaterials();++Slot)Part.Comp->SetMaterial(Slot,Material);
            }
        }
        // Low-poly companion follows the same shaped session the views show.
        FString LowPolyError;
        auto LowPoly=FOkLowPoly::Capture(Actor->Session,LowPolyError);
        OKCardPreviewCapture::BeginTPoseViews(Actor,[Card=MoveTemp(Card),Output,ViewDirectory,Fail,LowPoly,LowPolyError](TArray<TArray<uint8>> Views,FString Error) mutable
        {
            if(!Error.IsEmpty()){Fail(Error);return;}
            IFileManager::Get().MakeDirectory(*ViewDirectory,true);
            for(int32 I=0;I<Views.Num();++I)FFileHelper::SaveArrayToFile(Views[I],*(ViewDirectory/FString::Printf(TEXT("view%d.png"),I)));
            TArray<uint8> Preview;
            if(!FKKAnimatedPng::BuildOkCardPreview(Card.Header.PreviewPng,Views,Preview,Error)){Fail(Error);return;}
            Card.Header.PreviewPng=MoveTemp(Preview);
            if(!UKKCardWriter::SaveWithEdits(Card,Output,Error)){Fail(Error);return;}
            UE_LOG(LogTemp,Display,TEXT("APNG export PASS: %s; 768x1024, 4 frames (card image 3 s, T-pose front/side/back 1 s), infinite loop"),*Output);
            // The card is already saved; a missing companion is reported, not fatal.
            FString Summary;
            if(LowPoly&&LowPoly->Export(Output,0,Summary,LowPolyError))
            {UE_LOG(LogTemp,Display,TEXT("APNG low-poly PASS: %s; %s"),*FOkLowPoly::GlbPath(Output),*Summary);}
            else {UE_LOG(LogTemp,Error,TEXT("APNG low-poly FAILED: %s"),*LowPolyError);}
            FPlatformMisc::RequestExitWithStatus(false,0);
        });
    }));

static FAutoConsoleCommandWithWorld VerifyApngGallery(
    TEXT("ok.VerifyApngGallery"),TEXT("Check real gallery APNG playback from OK_APNG_OUTPUT"),
    FConsoleCommandWithWorldDelegate::CreateLambda([](UWorld* World)
    {
        const FString Path=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_OUTPUT"));
        UOKCharacterController* Gallery=nullptr;
        for(TObjectIterator<UOKCharacterController> It;It;++It)if(It->GetWorld()==World&&It->PreviewImage){Gallery=*It;break;}
        auto Fail=[](const TCHAR* Error){UE_LOG(LogTemp,Error,TEXT("APNG gallery: %s"),Error);FPlatformMisc::RequestExitWithStatus(false,1);};
        if(!Gallery){Fail(TEXT("Gallery widget not found"));return;}
        Gallery->Entries.Reset();FKKCardListEntry Entry;Entry.Path=Path;Entry.FileName=FPaths::GetCleanFilename(Path);Gallery->Entries.Add(Entry);
        Gallery->SelectIndex(0);Gallery->DecodeRemainingPreviewFramesNow();
        if(Gallery->AnimatedPreviewTextures.Num()!=4){Fail(TEXT("Four preview textures missing"));return;}
        const double Times[]={0,1.99,2,3,4,5,7};const int32 Frames[]={0,0,1,2,3,0,1};
        for(int32 I=0;I<UE_ARRAY_COUNT(Times);++I)
        {
            Gallery->AnimatedPreviewElapsed=Times[I];Gallery->NativeTick(FGeometry(),0);
            if(Gallery->AnimatedPreviewFrame!=Frames[I]||Gallery->PreviewImage->GetBrush().GetResourceObject()!=Gallery->AnimatedPreviewTextures[Frames[I]].Get())
            {Fail(TEXT("Displayed texture does not match APNG time"));return;}
        }
        Gallery->AnimatedPreviewElapsed=0;Gallery->NativeTick(FGeometry(),0);
        struct FPlaybackCheck {FTimerHandle Timer;double Start=FPlatformTime::Seconds();int32 Seen=0;bool Screenshot=false;};
        auto Check=MakeShared<FPlaybackCheck>();TWeakObjectPtr<UOKCharacterController> Weak(Gallery);
        World->GetTimerManager().SetTimer(Check->Timer,FTimerDelegate::CreateLambda([World,Check,Weak,Fail]()
        {
            const auto KeepAlive=Check;
            const auto LocalFail=Fail;
            auto* G=Weak.Get();
            if(!G||FPlatformTime::Seconds()-Check->Start>20){World->GetTimerManager().ClearTimer(Check->Timer);LocalFail(TEXT("Live widget playback timeout"));return;}
            if(G->AnimatedPreviewFrame>=0)Check->Seen|=1<<G->AnimatedPreviewFrame;
            if(!Check->Screenshot&&G->AnimatedPreviewElapsed>.25)
            {FScreenshotRequest::RequestScreenshot(FPaths::ProjectSavedDir()/TEXT("APNGCards/gallery.png"),true,false);Check->Screenshot=true;}
            if(G->AnimatedPreviewElapsed<5.2)return;
            World->GetTimerManager().ClearTimer(Check->Timer);
            if(Check->Seen!=15||G->AnimatedPreviewFrame!=0){LocalFail(TEXT("Engine tick did not play all four frames and loop"));return;}
            UE_LOG(LogTemp,Display,TEXT("APNG gallery PASS: engine tick observed all 4 UImage textures and 5s loop; deterministic boundaries 2/1/1/1 seconds"));
            FPlatformMisc::RequestExitWithStatus(false,0);
        }),.1f,true);
    }));

static FAutoConsoleCommandWithWorld VerifyApngExportUI(
    TEXT("ok.VerifyApngExportUI"),TEXT("Load portable APNG, edit body and exercise gallery export button"),
    FConsoleCommandWithWorldDelegate::CreateLambda([](UWorld* World)
    {
        const FString Source=FPlatformMisc::GetEnvironmentVariable(TEXT("OK_APNG_OUTPUT"));
        UOKCharacterController* Gallery=nullptr;
        for(TObjectIterator<UOKCharacterController> It;It;++It)if(It->GetWorld()==World&&It->PreviewImage){Gallery=*It;break;}
        auto Fail=[](const FString& Error){UE_LOG(LogTemp,Error,TEXT("APNG export UI: %s"),*Error);FPlatformMisc::RequestExitWithStatus(false,1);};
        if(!Gallery){Fail(TEXT("No gallery"));return;}
        Gallery->Entries.Reset();FKKCardListEntry Entry;Entry.Path=Source;Entry.FileName=FPaths::GetCleanFilename(Source);Gallery->Entries.Add(Entry);Gallery->SelectIndex(0);
        if(Gallery->Selected.Body.ShapeValueBody.Num()!=44){Fail(TEXT("Card body missing"));return;}
        Gallery->Selected.Body.ShapeValueBody[0]=.222f;Gallery->Selected.Body.ShapeValueBody[4]=.444f;
        Gallery->NicknameBox->SetText(FText::FromString(TEXT("APNG UI export")));
        const FString Folder=FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir()/TEXT("APNGCards/UiExport")/FGuid::NewGuid().ToString());
        Gallery->OutputDirectoryInput->SetText(FText::FromString(Folder));
        const FString Output=UKKCardWorkspace::NewCardPath(Folder,Source);
        Gallery->OnLoad3D();
        struct FExportCheck {FTimerHandle Timer;double Start=FPlatformTime::Seconds();bool Capturing=false;bool OutfitCapture=false;int32 Captured=-1;FString CaptureError;};
        auto Check=MakeShared<FExportCheck>();TWeakObjectPtr<UOKCharacterController> Weak(Gallery);
        World->GetTimerManager().SetTimer(Check->Timer,FTimerDelegate::CreateLambda([World,Check,Weak,Output,Fail]()
        {
            const auto KeepAlive=Check;auto* G=Weak.Get();
            const auto LocalFail=Fail;const FString SavedOutput=Output;
            auto Stop=[&](const FString& Error){World->GetTimerManager().ClearTimer(Check->Timer);LocalFail(Error);};
            if(!G||FPlatformTime::Seconds()-Check->Start>600){Stop(TEXT("Export UI timeout"));return;}
            if(!Check->Capturing)
            {
                if(G->bLoadInFlight)return;
                if(!G->PreviewActor||G->PreviewCardPath!=G->Entries[0].Path||G->PreviewOutfitIndex!=G->OutfitIndex){Stop(TEXT("3D load failed"));return;}
                if(!Check->CaptureError.IsEmpty()){Stop(Check->CaptureError);return;}
                if(Check->OutfitCapture)return;
                if(Check->Captured<G->OutfitIndex)
                {
                    Check->OutfitCapture=true;const int32 Outfit=G->OutfitIndex;
                    OKCardPreviewCapture::Begin(G->PreviewActor,[Check,Outfit](TArray<TArray<uint8>> Views,FString Error)
                    {
                        const FString Folder=FPaths::ProjectSavedDir()/TEXT("APNGCards/AllOutfitViews");
                        IFileManager::Get().MakeDirectory(*Folder,true);
                        for(int32 I=0;I<Views.Num();++I)if(!FFileHelper::SaveArrayToFile(Views[I],*(Folder/FString::Printf(TEXT("outfit%d_view%d.png"),Outfit,I))))Error=TEXT("Cannot save outfit views");
                        Check->Captured=Outfit;Check->CaptureError=Error;Check->OutfitCapture=false;
                        UE_LOG(LogTemp,Display,TEXT("APNG outfit render: %d, %d views, %s"),Outfit,Views.Num(),*Error);
                    });return;
                }
                if(G->OutfitIndex+1<G->Selected.Outfits.Num())
                {G->OnOutfitNext();return;}
                G->OnSaveApng();Check->Capturing=true;
                if(!G->bApngCaptureInFlight||G->GetIsEnabled()){Stop(TEXT("Export button did not start capture"));return;}
                return;
            }
            if(G->bApngCaptureInFlight)return;
            FKKCharacterFile Card;FString Error;TArray<FKKPngFrame> Frames;uint32 Plays;
            if(!G->GetIsEnabled()||!UKKCardReader::LoadFromFile(Output,Card,Error)||!FKKAnimatedPng::Read(Card.Header.PreviewPng,Frames,Plays,Error))
            {Stop(Error.IsEmpty()?TEXT("Export button failed"):Error);return;}
            FOkSession Session;
            if(Frames.Num()!=4||Plays!=0||Card.Nickname!=TEXT("APNG UI export")||!Session.Open(FString(),Output,0,Error)||
                !FMath::IsNearlyEqual(Session.ShapeBody()[0],.222f)||!FMath::IsNearlyEqual(Session.ShapeBody()[4],.444f))
            {Stop(Error.IsEmpty()?TEXT("Exported APNG lost body/nickname/animation"):Error);return;}
            if(Card.Outfits.Num()!=G->Selected.Outfits.Num()||Session.CoordinateCount()!=Card.Outfits.Num())
            {Stop(TEXT("Exported APNG lost outfit count"));return;}
            for(int32 I=1;I<Card.Outfits.Num();++I)
            {
                FOkSession Outfit;
                if(!Outfit.Open(FString(),Output,I,Error)||!FMath::IsNearlyEqual(Outfit.ShapeBody()[0],.222f)||!FMath::IsNearlyEqual(Outfit.ShapeBody()[4],.444f))
                {Stop(Error.IsEmpty()?TEXT("Exported outfit lost saved shapes"):Error);return;}
            }
            World->GetTimerManager().ClearTimer(Check->Timer);
            UE_LOG(LogTemp,Display,TEXT("APNG export UI PASS: %s; loaded/edited/captured/reopened without game root"),*SavedOutput);
            FPlatformMisc::RequestExitWithStatus(false,0);
        }),.2f,true);
    }));
