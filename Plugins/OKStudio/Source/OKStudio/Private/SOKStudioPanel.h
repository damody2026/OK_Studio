#pragma once

// OK Studio in-game Slate UI: the scene view and the studio panel. Shared by OKStudioGame.cpp and its self tests.
#include "OKStudioGame.h"
#include "OKVRPanel.h"
#include "OKStudioMod.h"
#include "OKStudioStyle.h"
#include "OKStudioSettings.h"
#include "OKStudioThumbnails.h"
#include "SOKStudioTimeline.h"
#include "SOKStudioTimelineCurve.h"
#include "SOKStudioVngePanels.h"
#include "Async/Async.h"
#include <atomic>
#include "Framework/Application/IInputProcessor.h"
#include "Framework/Application/MenuStack.h"
#include "Input/DragAndDrop.h"
#include "HAL/PlatformApplicationMisc.h"
#include "Widgets/Images/SImage.h"
#include "Widgets/Layout/SGridPanel.h"
#include "Widgets/Layout/SUniformGridPanel.h"
#include "Widgets/Notifications/SProgressBar.h"
#include "Widgets/Text/SInlineEditableTextBlock.h"
#include "Widgets/Views/STileView.h"
#include "Types/ISlateMetaData.h"
#include "Widgets/Layout/SConstraintCanvas.h"
#include "Widgets/Layout/SDPIScaler.h"
#include "Widgets/Layout/SSpacer.h"
#include "Blueprint/WidgetLayoutLibrary.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Engine/TextureCube.h"
#include "ImageUtils.h"
#include "TextureResource.h"
#include "UnrealClient.h"
#include "Widgets/Input/SSlider.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Containers/Ticker.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/World.h"
#include "Framework/Application/SlateApplication.h"
#include "GameFramework/PlayerController.h"
#include "HAL/FileManager.h"
#include "HAL/IConsoleManager.h"
#include "KKPreviewActor.h"
#include "KKPng.h"
#include "OKStudioFbx.h"
#include "KKExactSkinning.h"
#include "ShaderCompiler.h"
#include "KKRustExtract.h"
#include "Misc/FileHelper.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Misc/ScopeExit.h"
#include "Styling/StyleDefaults.h"
#include "OKSceneActor.h"
#include "OKStudioCatalog.h"
#include "OKStudioSky.h"
#include "OKStudioPost.h"
#include "OKStudioBloom.h"
#include "OKStudioPose.h"
#include "OKStudioImport.h"
#include "OKStudioImportSettings.h"
#include "OKSceneCard.h"
#include "KKAnimatedPng.h"
#include "NiagaraComponent.h"
#include "NiagaraSystem.h"
#include "Components/PoseableMeshComponent.h"
#include "Components/MeshComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Materials/MaterialInterface.h"
#include "ok_extract.h"
#include "KKOkAnimation.h"
#include "OKAnimationAssets.h"
#include "OKAnimationLibrary.h"
#include "Widgets/Input/SButton.h"
#include "Widgets/Input/SCheckBox.h"
#include "Widgets/Input/SComboBox.h"
#include "Widgets/Input/SEditableTextBox.h"
#include "Widgets/Input/SSpinBox.h"
#include "Widgets/Layout/SBorder.h"
#include "Widgets/Layout/SBox.h"
#include "Widgets/Layout/SScrollBox.h"
#include "Widgets/Layout/SWrapBox.h"
#include "Widgets/SBoxPanel.h"
#include "Widgets/SOverlay.h"
#include "Widgets/Text/STextBlock.h"
#include "Widgets/Views/SListView.h"
#include "UObject/GarbageCollection.h"
#include "RenderingThread.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"
#include "JsonObjectConverter.h"
#include "EngineUtils.h"
#include "Engine/PostProcessVolume.h"
#include "GameFramework/HUD.h"
#include "GameFramework/WorldSettings.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "Rendering/SkeletalMeshLODRenderData.h"
#include "Engine/SkinnedAsset.h"
#include "Components/SkeletalMeshComponent.h"

/**
 * Number box whose drag suits the field (HS2Studio6's sliders and number fields). SSpinBox spreads a bounded range over
 * the box's width, at a tenth of that for ranges up to 10: dragging the full width moved a 0~1 weight by a tenth. Here
 * such a range spans the width (drag to where you want it), after the drag threshold so a click still enters the number.
 * A range much wider than its step is left unbounded and linear instead (SOKStudioPanel::Spin): one step a pixel.
 */
class SOKSpinBox : public SSpinBox<float>
{
public:
	virtual FReply OnMouseButtonDown(const FGeometry& MyGeometry, const FPointerEvent& MouseEvent) override
	{
		Travelled = 0.f;
		// SSpinBox drops the first commit of a drag when the value differs from the one it last saw (it takes that for an
		// outside change), and it only looks again when it commits: after the selection, an undo or the gizmo changed the
		// value, the first frame of a drag was lost (and the whole drag when it all comes in one frame, as the control
		// channel's does). Look at the value now.
		ResetCachedValueString();
		return SSpinBox<float>::OnMouseButtonDown(MyGeometry, MouseEvent);
	}
	virtual FReply OnMouseMove(const FGeometry& MyGeometry, const FPointerEvent& MouseEvent) override
	{
		// SSpinBox's step for ranges up to 10.
		constexpr float SmallStep = 0.1f;
		const float Range = GetMaxValue() - GetMinValue();
		const FVector2f Moved = MouseEvent.GetCursorDelta();
		// The move that crosses the threshold goes through as it is, so SSpinBox's own threshold (the same distance) starts its drag.
		const bool bBefore = Travelled <= FSlateApplication::Get().GetDragTriggerDistance();
		Travelled += FMath::Abs(Moved.X);
		if (!HasMouseCapture() || Range <= 0.f || Range > 10.f || bBefore)
		{
			return SSpinBox<float>::OnMouseMove(MyGeometry, MouseEvent);
		}
		const FVector2f At = MouseEvent.GetScreenSpacePosition();
		const FPointerEvent Scaled(MouseEvent.GetUserIndex(), MouseEvent.GetPointerIndex(), At, At - Moved / SmallStep,
			MouseEvent.GetPressedButtons(), MouseEvent.GetEffectingButton(), 0.f, MouseEvent.GetModifierKeys());
		return SSpinBox<float>::OnMouseMove(MyGeometry, Scaled);
	}

private:
	float Travelled = 0.f;
};

namespace OKStudioPanelText
{
	inline const TCHAR* KindTag(EOKSceneObjectKind Kind)
	{
		switch (Kind)
		{
		case EOKSceneObjectKind::Character: return TEXT("角色");
		case EOKSceneObjectKind::Item: return TEXT("道具");
		case EOKSceneObjectKind::Light: return TEXT("燈光");
		case EOKSceneObjectKind::Camera: return TEXT("相機");
		case EOKSceneObjectKind::Effect: return TEXT("特效");
		case EOKSceneObjectKind::Model: return TEXT("模型");
		default: return TEXT("資料夾");
		}
	}

	inline const TCHAR* ClothesPart(int32 I)
	{
		static const TCHAR* Names[] = { TEXT("上衣"), TEXT("下著"), TEXT("胸罩"), TEXT("內褲"), TEXT("手套"), TEXT("褲襪"), TEXT("襪子"), TEXT("室內鞋"), TEXT("室外鞋") };
		return Names[FMath::Clamp(I, 0, 8)];
	}

	inline const TCHAR* ClothesStateName(uint8 S) { return S == 0 ? TEXT("穿") : (S == 1 ? TEXT("半脫") : TEXT("脫")); }
}

/** One original card's mods that its open would not find (U102), read off the game thread. */
struct FOKAbsentModsCheck
{
	std::atomic<bool> bDone{false};
	bool bOk = false;
	TArray<FString> Absent;
	FString Error;
};

class SOKStudioPanel;

/** The scene area: left click picks (Ctrl / Shift add), left drag orbits (right drag too; in fly mode it turns the camera
 *  and W A S D Q E move it), middle drag pans, wheel zooms; the guide, pose points, the look point and the selected
 *  light's reach are drawn over it. */
class SOKStudioView : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SOKStudioView) {}
		SLATE_ARGUMENT(TWeakObjectPtr<UOKStudioGame>, Game)
		SLATE_ARGUMENT(SOKStudioPanel*, Owner)
	SLATE_END_ARGS()

	void Construct(const FArguments& Args)
	{
		Game = Args._Game;
		Owner = Args._Owner;
		ChildSlot[SNew(SBorder).BorderImage(FCoreStyle::Get().GetBrush("NoBorder"))];
	}

	virtual bool SupportsKeyboardFocus() const override { return true; }
	virtual FReply OnMouseButtonDown(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual FReply OnMouseButtonUp(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual FReply OnMouseMove(const FGeometry& Geometry, const FPointerEvent& Event) override;
	virtual int32 OnPaint(const FPaintArgs& Args, const FGeometry& Geometry, const FSlateRect& Culling, FSlateWindowElementList& Out, int32 Layer, const FWidgetStyle& Style, bool bParentEnabled) const override;
	virtual FReply OnMouseWheel(const FGeometry&, const FPointerEvent& Event) override
	{
		if (Game.IsValid()) Game->Zoom(Event.GetWheelDelta());
		return FReply::Handled();
	}
	virtual void OnMouseCaptureLost(const FCaptureLostEvent&) override
	{
		if (Game.IsValid()) { if (DragAxis >= 0) Game->EndGuideDrag(); Game->bFlying = false; Game->FlyKeys.Reset(); Game->bUserDragging = false; }
		DragAxis = -1; bLookDrag = false; Button = FKey(); Nav = ENav::None;
	}

	/** What a mouse drag does to the view (U276): the view scheme maps buttons and modifiers to it. StudioLeft is Studio's
	 *  left drag, which orbits once it moves and picks when it does not. */
	enum class ENav : uint8 { None, Orbit, Pan, Dolly, StudioLeft };
	static ENav NavFor(int32 Scheme, const FKey& Pressed, const FPointerEvent& Event);

private:
	TWeakObjectPtr<UOKStudioGame> Game;
	SOKStudioPanel* Owner = nullptr;
	FKey Button;
	ENav Nav = ENav::None;
	int32 DragAxis = -1;
	bool bLookDrag = false;
	FVector2D PressAt = FVector2D::ZeroVector;
	double Moved = 0.;
};

/** Studio shortcuts before Slate routes the key (they work whatever widget has focus; text fields are skipped). */
class FOKStudioKeyProcessor : public IInputProcessor
{
public:
	TFunction<bool(const FKeyEvent&)> OnKey;
	TFunction<bool(const FKeyEvent&)> OnKeyUp;
	virtual void Tick(const float, FSlateApplication&, TSharedRef<ICursor>) override {}
	virtual bool HandleKeyDownEvent(FSlateApplication&, const FKeyEvent& Event) override { return OnKey && OnKey(Event); }
	virtual bool HandleKeyUpEvent(FSlateApplication&, const FKeyEvent& Event) override { return OnKeyUp && OnKeyUp(Event); }
	/** The mouse anywhere in the window, first (Blender's modal G / R / S follows it and takes its clicks, U279). */
	TFunction<bool(const FPointerEvent&)> OnMouseMove;
	TFunction<bool(const FPointerEvent&)> OnMouseDown;
	TFunction<bool(const FPointerEvent&)> OnMouseUp;
	virtual bool HandleMouseMoveEvent(FSlateApplication&, const FPointerEvent& Event) override { return OnMouseMove && OnMouseMove(Event); }
	virtual bool HandleMouseButtonDownEvent(FSlateApplication&, const FPointerEvent& Event) override { return OnMouseDown && OnMouseDown(Event); }
	virtual bool HandleMouseButtonUpEvent(FSlateApplication&, const FPointerEvent& Event) override { return OnMouseUp && OnMouseUp(Event); }
	virtual const TCHAR* GetDebugName() const override { return TEXT("OKStudioKeys"); }
};

/** Objects dragged from the workspace tree (onto another object: it becomes their parent; onto a body part: they hang on it). */
class FOKStudioRowDrag : public FDragDropOperation
{
public:
	DRAG_DROP_OPERATOR_TYPE(FOKStudioRowDrag, FDragDropOperation)
	TArray<int32> Ids;
	FString Label;
	/** Whether the place under the mouse takes them (the decorator turns green or red). */
	bool bCanDrop = false;
	bool bOverTarget = false;
	static TSharedRef<FOKStudioRowDrag> New(const TArray<int32>& Ids, const FString& Label)
	{
		TSharedRef<FOKStudioRowDrag> Op = MakeShared<FOKStudioRowDrag>();
		Op->Ids = Ids;
		Op->Label = Label;
		Op->Construct();
		return Op;
	}
	virtual TSharedPtr<SWidget> GetDefaultDecorator() const override
	{
		return SNew(SBorder).Padding(FMargin(6.f, 2.f))
			.BorderImage_Lambda([this] { return OKStudioStyle::Brush(!bOverTarget ? OKStudioStyle::Panel() : bCanDrop ? FLinearColor(0.1f, 0.55f, 0.15f, 0.95f) : FLinearColor(0.6f, 0.1f, 0.1f, 0.95f)); })
			[OKStudioStyle::Label(FText::FromString(Label), 11.f)];
	}
};

/** A drop place outside the tree (a body part of the group panel). */
class SOKStudioDropArea : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SOKStudioDropArea) {}
		SLATE_DEFAULT_SLOT(FArguments, Content)
		SLATE_ARGUMENT(TFunction<bool(const TArray<int32>&)>, CanDrop)
		SLATE_ARGUMENT(TFunction<void(const TArray<int32>&)>, OnDrop)
	SLATE_END_ARGS()
	void Construct(const FArguments& Args) { CanDropFn = Args._CanDrop; OnDropFn = Args._OnDrop; ChildSlot[Args._Content.Widget]; }
	virtual void OnDragEnter(const FGeometry&, const FDragDropEvent& E) override { if (TSharedPtr<FOKStudioRowDrag> Op = E.GetOperationAs<FOKStudioRowDrag>()) { Op->bOverTarget = true; Op->bCanDrop = CanDropFn && CanDropFn(Op->Ids); } }
	virtual void OnDragLeave(const FDragDropEvent& E) override { if (TSharedPtr<FOKStudioRowDrag> Op = E.GetOperationAs<FOKStudioRowDrag>()) Op->bOverTarget = false; }
	virtual FReply OnDrop(const FGeometry&, const FDragDropEvent& E) override
	{
		TSharedPtr<FOKStudioRowDrag> Op = E.GetOperationAs<FOKStudioRowDrag>();
		if (!Op || !CanDropFn || !CanDropFn(Op->Ids)) return FReply::Unhandled();
		if (OnDropFn) OnDropFn(Op->Ids);
		return FReply::Handled();
	}
private:
	TFunction<bool(const TArray<int32>&)> CanDropFn;
	TFunction<void(const TArray<int32>&)> OnDropFn;
};

/** Outliner, object properties and scene buttons. */
class SOKStudioPanel : public SCompoundWidget
{
public:
	SLATE_BEGIN_ARGS(SOKStudioPanel) {}
		SLATE_ARGUMENT(TWeakObjectPtr<UOKStudioGame>, Game)
	SLATE_END_ARGS()

	struct FRow { int32 Id = -1; int32 Depth = 0; };

	/** Detail windows (one at a time, HS2Studio6's menu windows) and their spec rects (canvas units, top-left anchored). */
	enum class EPage : uint8 { None, Object, State, Bones, Anim, Scene, Files, CharLoader, ItemAdd, LightAdd, Camera, Mods };

	struct FMenuEntry { FString Label; FString Command; TFunction<bool()> On; bool bEnabled = true; };

	virtual ~SOKStudioPanel() override
	{
		if (KeyProcessor && FSlateApplication::IsInitialized()) FSlateApplication::Get().UnregisterInputPreProcessor(KeyProcessor);
		SaveLayout();
		// The worker must not outlive the module its code is in.
		if (VmdFuture.IsValid()) VmdFuture.Wait();
		if (PreviewActor.IsValid()) PreviewActor->Destroy();
	}

	// Files dragged in from outside (Explorer) anywhere on the studio window: a scene file (.okscene, OK scene card, KStudio
	// scene PNG) opens wherever it is, a folder opens in the scene browser. No need to copy it into UserData/Studio/scene.
	virtual FReply OnDragOver(const FGeometry&, const FDragDropEvent& E) override
	{
		const TSharedPtr<FExternalDragOperation> Op = E.GetOperationAs<FExternalDragOperation>();
		return Op && Op->HasFiles() ? FReply::Handled() : FReply::Unhandled();
	}
	virtual FReply OnDrop(const FGeometry&, const FDragDropEvent& E) override
	{
		const TSharedPtr<FExternalDragOperation> Op = E.GetOperationAs<FExternalDragOperation>();
		if (!Op || !Op->HasFiles()) return FReply::Unhandled();
		// Opened on the next frame, out of the system's drop call (a scene takes seconds to open).
		const TArray<FString> Files = Op->GetFiles();
		TWeakPtr<SOKStudioPanel> Weak = StaticCastSharedRef<SOKStudioPanel>(AsShared());
		AsyncTask(ENamedThreads::GameThread, [Weak, Files]() { if (const TSharedPtr<SOKStudioPanel> Panel = Weak.Pin()) Panel->OpenDropped(Files); });
		return FReply::Handled();
	}
	/** A character card the studio adds: an original KK / KKS / KKSP card or an OK card (its okPv chunk). */
	static bool IsCharacterCardFile(const FString& Path)
	{
		if (FPaths::GetExtension(Path).ToLower() != TEXT("png")) return false;
		TArray<uint8> Bytes;
		if (!FFileHelper::LoadFileToArray(Bytes, *Path)) return false;
		const EKKCardKind Kind = ClassifyCard(Bytes);
		if (Kind == EKKCardKind::KK || Kind == EKKCardKind::KKS || Kind == EKKCardKind::KKSP) return true;
		static const uint8 OkPv[4] = { 'o', 'k', 'P', 'v' };
		for (int32 I = 8; I + 4 <= Bytes.Num(); ++I) if (FMemory::Memcmp(Bytes.GetData() + I, OkPv, 4) == 0) return true;
		return false;
	}

	/** What a drop does: the first scene file opens (or the first folder in the scene browser); otherwise every
	 *  character card (original or OK card) is added as a character and every model file (FBX, OBJ) as a model (U277). */
	bool OpenDropped(const TArray<FString>& Files)
	{
		TArray<FString> DropCards, Models;
		for (const FString& Raw : Files)
		{
			const FString Path = FPaths::ConvertRelativePathToFull(Raw);
			if (FPaths::DirectoryExists(Path))
			{
				bSceneSaveMode = false; SceneFolder = Path; ScenePick.Reset(); ScanScenes(); OpenFloat(TEXT("scenes"));
				SetStatus(TEXT("場景資料夾 ") + Path);
				return true;
			}
			if (!FPaths::FileExists(Path)) continue;
			const FString Ext = FPaths::GetExtension(Path).ToLower();
			// As the scene browser opens it: an original KKS/KK KStudio scene is imported (an OK scene beside it, its
			// characters as cards), and unsaved changes are asked about first.
			if (Ext == TEXT("okscene") || FOKSceneCard::Kind(Path) != FOKSceneCard::EKind::None) return OpenScene(Path, false);
			if (OKStudioFbx::IsModelFile(Path)) Models.Add(Path);
			else if (IsCharacterCardFile(Path)) DropCards.Add(Path);
		}
		if (DropCards.IsEmpty() && Models.IsEmpty())
		{
			SetStatus(TEXT("拖進來的不是場景檔、角色卡、模型（FBX／OBJ）或資料夾"));
			return false;
		}
		for (const FString& Card : DropCards) AddOrReplaceCard(Card, false);
		int32 ModelsAdded = 0;
		TArray<FString> Failed;
		for (const FString& File : Models) { FString Why; if (AddModel(File, Why)) ++ModelsAdded; else Failed.Add(FPaths::GetCleanFilename(File) + TEXT("：") + Why); }
		FString Said = FString::Printf(TEXT("拖入：%d 個角色、%d 個模型"), DropCards.Num(), ModelsAdded);
		if (!Failed.IsEmpty()) Said += TEXT("；讀不到 ") + FString::Join(Failed, TEXT("、"));
		SetStatus(Said);
		return ModelsAdded > 0 || !DropCards.IsEmpty();
	}

	/** Adds an outside model (FBX / OBJ) where the view looks, sitting on the floor there; false with the reason when the
	 *  file cannot be read (nothing is added then). */
	bool AddModel(const FString& File, FString& OutWhy)
	{
		if (!Game.IsValid()) return false;
		const TSharedPtr<const FOKFbxModel> Model = OKStudioFbx::Load(File, OutWhy);
		if (!Model) return false;
		const int32 Id = Game->Add(EOKSceneObjectKind::Model);
		FOKSceneObject* O = Game->Document->Find(Id);
		if (!O) return false;
		O->Model.File = FPaths::ConvertRelativePathToFull(File);
		O->Name = FPaths::GetBaseFilename(File);
		// Its middle over the spot Add picked and its lowest point on the floor (the model's own origin is often far from
		// its mesh); under a folder the spot stays as Add put it.
		FVector At = O->Transform.GetLocation();
		At.X -= Model->Bounds.GetCenter().X;
		At.Y -= Model->Bounds.GetCenter().Y;
		if (O->Parent < 0) At.Z = -Model->Bounds.Min.Z;
		O->Transform.SetLocation(At);
		Changed();
		return true;
	}

	void Construct(const FArguments& Args)
	{
		Game = Args._Game;
		for (const FString& Card : UOKStudioGame::AvailableCards()) Cards.Add(MakeShared<FString>(Card));
		RegisterCommands();
		VngeUi = MakeShared<FOKStudioVngeUi>();
		VngeUi->Game = Game;
		VngeUi->OnStatus = [this](const FString& S) { SetStatus(S); };
		VngeUi->OnOpenWindow = [this](const FString& Id) { OpenFloat(Id, false); };
		VngeUi->OnRefreshWindow = [this](const FString& Id) { DeferFloat(Id); };
		VngeUi->OnSceneChanged = [this] { Changed(); };
		VngeUi->GetCardBrowserPreview = [this] { return CardPreview; };
		using namespace OKStudioStyle;
		// Canvas anchoring of the spec: left groups from the top-left, right groups from the top-right (the spec's right
		// edge is 1768.9 units at its 2194x1010 capture), the transform bar from the bottom-left.
		constexpr float SpecRight = 1768.9f;
		auto Right = [](float X) { return X - SpecRight; };
		ChildSlot
		[
			SNew(SOverlay)
			+ SOverlay::Slot()[SAssignNew(View, SOKStudioView).Game(Game).Owner(this)]
			+ SOverlay::Slot()[SAssignNew(VngeOverlay, SOKStudioVngeOverlay).Game(Game).IsUiHidden([this] { return false; }).OnScriptUpdated([this] { DeferFloat(TEXT("vnge_script")); })]
			+ SOverlay::Slot()
			[
				SNew(SDPIScaler).Visibility_Lambda([this] { return bHideUi ? EVisibility::Collapsed : EVisibility::SelfHitTestInvisible; })
				.DPIScale_Lambda([this] { return UiDpiScale(); })
				[
					SAssignNew(Canvas, SConstraintCanvas).Visibility(EVisibility::SelfHitTestInvisible)
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.5f, 0.5f)).Anchors(FAnchors(0.5f, 0.5f)).Offset(FMargin(0.f, -60.f, 460.f, 106.f))[Tagged(TEXT("StartHint"), BuildStartHint())]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 0.f)).Offset(FMargin(7.f, 7.f, 35.f, 177.f))[Tagged(TEXT("RootToolbar"), MakeRootToolbar())]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 0.f)).Offset(TAttribute<FMargin>::CreateLambda([this] { return FMargin(47.f, 7.f, 80.f, SubMenuHeight()); }))
						[Tagged(TEXT("SubMenu"), SNew(SBox).Visibility_Lambda([this] { return RootMenu >= 0 && bShowRoot ? EVisibility::Visible : EVisibility::Collapsed; })[SAssignNew(SubMenuBody, SBox)])]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 0.f)).Offset(FMargin(4.f, 420.f, 33.f, 33.f))
						[Tagged(TEXT("PoseLibraryButton"), IconButton(TEXT("pose"), Tip(TEXT("姿勢庫"), TEXT("app.poselibrary")), Cmd(TEXT("app.poselibrary")), 33.f, 33.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("poselib")); })))]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 0.f)).Offset(FMargin(4.f, 458.f, 33.f, 33.f))
						[Tagged(TEXT("QuickSearchButton"), IconButton(TEXT("search"), Tip(TEXT("快搜"), TEXT("app.quicksearch")), Cmd(TEXT("app.quicksearch")), 33.f, 33.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("quick")); })))]
					// One tool wider than HS2Studio6's row: the timeline toggle beside MMD 導演 (U111).
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(1.f, 0.f)).Offset(FMargin(Right(1363.9f), 7.f, 398.f, 33.f))[Tagged(TEXT("TopTools"), MakeTopTools())]
					// Mods' tool buttons (OKStudioMod.h): their own row left of the top tools, growing to the left as mods add more.
					+ SConstraintCanvas::Slot().Alignment(FVector2D(1.f, 0.f)).Anchors(FAnchors(1.f, 0.f)).AutoSize(true).Offset(FMargin(Right(1363.9f) - 7.f, 7.f, 0.f, 33.f))[Tagged(TEXT("ModTools"), MakeModTools())]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(1.f, 0.f)).Offset(FMargin(Right(1284.9f), 47.f, 240.f, 429.f))
						[Tagged(TEXT("CharacterGroupPanel"), SNew(SBox).Visibility_Lambda([this] { return bShowGroups ? EVisibility::Visible : EVisibility::Collapsed; })[MakeGroupPanel()])]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(1.f, 0.f)).Offset(FMargin(Right(1528.9f), 47.f, 240.f, 429.f))
						[Tagged(TEXT("TreePanel"), SNew(SBox).Visibility_Lambda([this] { return bShowWorkspace ? EVisibility::Visible : EVisibility::Collapsed; })[MakeTreePanel()])]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 1.f)).Offset(FMargin(0.f, -60.f, 506.f, 60.f))
						[Tagged(TEXT("TransformBar"), SNew(SBox).Visibility_Lambda([this] { return bShowTransform ? EVisibility::Visible : EVisibility::Collapsed; })[MakeTransformBar()])]
					+ SConstraintCanvas::Slot().Expose(DetailSlot).Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 0.f)).Offset(TAttribute<FMargin>::CreateLambda([this] { return PageRect(); }))
						[Tagged(TEXT("DetailWindow"), SNew(SBox).Visibility_Lambda([this] { return Page == EPage::None || !PageFitsSelection() ? EVisibility::Collapsed : EVisibility::Visible; })
							[SNew(SFrontArea).OnFront([this] { BringToFront(DetailSlot); })
								[Window(TAttribute<FText>::CreateLambda([this] { return FText::FromString(PageTitle()); }), SAssignNew(DetailBody, SBox), [this] { SetPage(EPage::None); }, Panel(),
									[this](const FVector2D& D) { DetailOffsets.FindOrAdd(uint8(Page)) += D; bLayoutDirty = true; })]])]
					+ SConstraintCanvas::Slot().Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 1.f)).Offset(FMargin(515.f, -20.f, 900.f, 18.f)).ZOrder(1000.f)
						// U187: on its own backing, or a bright map's floor swallows it.
						[
							SNew(SHorizontalBox)
							+ SHorizontalBox::Slot().AutoWidth()
							[
								SNew(SBorder).BorderImage(Brush(Panel())).Padding(FMargin(6.f, 1.f))
								.Visibility_Lambda([this] { return Status.IsValid() && !Status->GetText().IsEmpty() ? EVisibility::SelfHitTestInvisible : EVisibility::Collapsed; })
								[
									SNew(SBox).MinDesiredWidth_Lambda([this] { return FOptionalSize(StatusMinWidth); })
									[SAssignNew(Status, STextBlock).Font(Font(10.f)).ColorAndOpacity(OKStudioStyle::Text())]
								]
							]
						]
				]
			]
		];
		RegisterFloats();
		RegisterActiveTimer(0.25f, FWidgetActiveTimerDelegate::CreateLambda([this](double, float) { UpdateClearView(); return EActiveTimerReturnType::Continue; }));
		LoadLayout();
		RebuildSubMenu();
		RebuildDetailBody();
		RefreshRows();
		if (Game.IsValid() && Game->FindMmdCameraId(true) >= 0) OpenFloat(TEXT("mmd"), false);
		KeyProcessor = MakeShared<FOKStudioKeyProcessor>();
		KeyProcessor->OnKey = [this](const FKeyEvent& E) { return HandleKey(E); };
		KeyProcessor->OnKeyUp = [this](const FKeyEvent& E) { return HandleKeyUp(E); };
		KeyProcessor->OnMouseMove = [this](const FPointerEvent& E)
		{
			// Where the mouse last was (only real moves reach here, not the moves Slate synthesizes): G / R / S start only
			// over the view (U279). A widget's hover is not used: Slate re-hovers from the OS cursor every few frames.
			LastMouseScreen = E.GetScreenSpacePosition();
			if (!Game.IsValid() || !Game->IsModal()) return false;
			Game->ModalDrag(E.GetCursorDelta());
			return true;
		};
		// A click while G / R / S runs ends it (left keeps, right puts back) and goes nowhere else, its release neither.
		KeyProcessor->OnMouseDown = [this](const FPointerEvent& E)
		{
			if (!Game.IsValid() || !Game->IsModal()) return false;
			const bool bKeep = E.GetEffectingButton() != EKeys::RightMouseButton;
			Game->EndModal(bKeep);
			SetStatus(bKeep ? TEXT("已套用") : TEXT("已取消，回到原位"));
			bModalSwallowUp = true;
			return true;
		};
		KeyProcessor->OnMouseUp = [this](const FPointerEvent&)
		{
			const bool bSwallow = bModalSwallowUp;
			bModalSwallowUp = false;
			return bSwallow;
		};
		FSlateApplication::Get().RegisterInputPreProcessor(KeyProcessor);
	}

	/** Names a shell part for OKStudio.UiLayout (the spec's object names). */
	static TSharedRef<SWidget> Tagged(const TCHAR* Name, const TSharedRef<SWidget>& Widget)
	{
		Widget->AddMetadata<FTagMetaData>(MakeShared<FTagMetaData>(FName(Name)));
		return Widget;
	}

	// --- Commands: every button, shortcut, OKStudio.Cmd and (later) the control channel run the same table. ---

	struct FCommand { FString Label; TFunction<bool(const FString&)> Run; };
	TMap<FString, FCommand> Commands;
	TArray<FString> CommandOrder;

	void AddCommand(const FString& Id, const FString& Label, TFunction<bool(const FString&)> Run) { Commands.Add(Id, { Label, MoveTemp(Run) }); CommandOrder.Add(Id); }

	// Mods (OKStudioMod.h): their commands join this table, buttons the top tools, entries the tree menu, rows the 狀態
	// and 畫面設定 pages, values the timeline. Defined in SOKStudioMod.cpp; each place here only calls in.
	int32 ModCommandGeneration = -1;
	TArray<FString> ModCommandIds;
	void SyncModCommands();
	void AddModTools(const TSharedRef<SHorizontalBox>& Box);
	void AddModMenuItems(const TSharedRef<SVerticalBox>& Box);
	void ModRows(EOKStudioModPanel Where, int32 ObjectId);
	/** The Mod page: rows mods put on their own page (EOKStudioModPanel::Mods). */
	void ModsPage();
	/** Settings › Mod 熱鍵: each mod hotkey with its key, rebind / clear / default (SOKStudioMod.cpp). */
	void ModHotkeySettings(const TSharedRef<SVerticalBox>& Body, const FString& Find);
	/** "<mod>.<name>" waiting for its new chord. */
	FString CapturingHotkey;
	int32 ModRowsShown = 0;
	TFunction<void()> Cmd(const FString& Id, const FString& Arg = FString()) { return [this, Id, Arg] { RunCommand(Id, Arg); }; }

	bool RunCommand(const FString& Id, const FString& Arg = FString())
	{
		SyncModCommands();
		FCommand* C = Commands.Find(Id);
		if (!C || !Game.IsValid()) return false;
		// A command is one undo step: not joined to the edit just before it, nor to the next one.
		Game->BeginStep();
		const bool bOk = C->Run(Arg);
		if (Game.IsValid()) Game->EndStep();
		return bOk;
	}

	void RegisterCommands()
	{
		auto Simple = [this](const FString& Id, const FString& Label, TFunction<void()> Do) { AddCommand(Id, Label, [Do](const FString&) { Do(); return true; }); };
		// As a window toggle: a page under another window comes up instead of closing.
		auto Page_ = [this](const FString& Id, const FString& Label, EPage P) { AddCommand(Id, Label, [this, P](const FString&)
		{
			if (Page == P && DetailSlot && DetailSlot->GetZOrder() < TopZ) BringToFront(DetailSlot); else SetPage(Page == P ? EPage::None : P);
			return true;
		}); };
		auto Float_ = [this](const FString& Id, const FString& Label, const FString& Window) { AddCommand(Id, Label, [this, Window](const FString&) { OpenFloat(Window, true); return true; }); };
		// Scene files.
		Simple(TEXT("scene.new"), TEXT("新場景"), [this]
		{
			GuardUnsaved([this]
			{
				Game->ReleaseSceneResources();
				Game->Document->Objects.Reset(); Game->Document->Tracks.Reset(); Game->Document->TimelineTracks.Reset(); Game->Document->Constraints.Reset(); Game->Document->bLoopTimeline = false; Game->Document->Bookmarks.Reset(); Game->Document->NextId = 1; Game->Document->ActiveCamera = -1; Game->Document->StudioCameraId = -1; Game->Document->CharaLightId = -1; Game->Document->bLinkCharaLightToCamera = false;
				Game->Document->Map = -1; Game->Document->Post = FOKScenePost(); Game->Document->Sound = FOKSceneSound(); Game->Document->FreeView = FOKSceneCamera(); Game->File.Reset();
				// The timeline starts over too (the playhead stayed where the last scene was paused).
				Game->Document->Duration = 10.f; Game->bTimelinePlaying = false; Game->TimelineTime = Game->Document->Playhead = 0.f; Game->LoopStart = Game->LoopEnd = 0.f;
				Game->Document->TimelineSpeed = 1.f; Game->Document->TimelineDivisions = 10; Game->Document->Vnge = FOKSceneVngeData();
				Game->Document->Mods.Reset();
				FOKStudioModRegistry::Get().NotifySceneLoad(TEXT("clear"));
				Game->Vnge().OnSceneOpened();
				if (VngeUi) { VngeUi->ResetTransientCaches(); VngeUi->RefreshAllOpenVngeWindows(); }
				if (CurveView) CurveView->RefreshContent();
				// Not the last scene's name to overwrite; the save window names it by the time it opens (U165: a scene
				// saved minutes later was named by the time it was made).
				SaveAsName.Reset();
				ForgetExport();
				// The part picked on the last scene's character is not picked on this one (U270: clicking the same part
				// again then unpicked it and 掛到所選部位 stayed grey).
				GroupPoint.Reset();
				Game->AddMainLight(); Game->Document->NotifyChanged();
				// The view starts over too (U147: it stayed on the last map's far view, a new character a speck in it).
				Game->ViewPreset(5);
				Game->ResetHistory(); Game->bDirty = false;
			});
		});
		AddCommand(TEXT("scene.save"), TEXT("儲存"), [this](const FString& Arg)
		{
			if (Arg.IsEmpty() && !Game->File.IsEmpty() && FOKSceneCard::Kind(Game->File) != FOKSceneCard::EKind::KStudio) { FString E; PaintStatus(TEXT("儲存中…")); const bool bOk = Game->Save(Game->File, E); FOKStudioThumbnails::Get().Forget(ScenePicture(Game->File)); SetStatus(bOk ? TEXT("已存 ") + Game->File : E); return bOk; }
			return SaveNamed(Arg.IsEmpty() ? FDateTime::Now().ToString(TEXT("scene_%Y%m%d_%H%M%S")) : Arg);
		});
		// Save as starts from a new name, so saving twice keeps both (U165), and shows the folder it saves to (U221).
		Simple(TEXT("scene.saveas"), TEXT("另存新檔"), [this]
		{
			bSceneSaveMode = true; SaveAsName = NextSceneName();
			SceneFolder = UOKStudioGame::SceneDirectory(); ScenePick.Reset(); ScenePage = 0; ScanScenes();
			OpenFloat(TEXT("scenes"));
		});
		Simple(TEXT("scene.browser"), TEXT("開啟場景"), [this] { bSceneSaveMode = false; OpenFloat(TEXT("scenes"), true); });
		AddCommand(TEXT("scene.load"), TEXT("讀取"), [this](const FString& Arg) { return !Arg.IsEmpty() && LoadFile(Arg); });
		// The card reader's pause, the same meaning: every character stands still (pose, physics, blink and look), so two
		// shots of one setting match pixel for pixel (before/after comparisons). Argument: 1/true freezes, 0/false resumes,
		// empty toggles. studio_state's preview_ticking says which (false while frozen), as the reader's does.
		AddCommand(TEXT("chara.pause"), TEXT("凍結角色（動作、物理、表情）"), [this](const FString& Arg)
		{
			if (!Game->SceneActor) return false;
			const FString A = Arg.TrimStartAndEnd().TrimQuotes().ToLower();
			Game->SceneActor->SetFrozen(A.IsEmpty() ? !Game->SceneActor->bFrozen : (A == TEXT("1") || A == TEXT("true")));
			SetStatus(Game->SceneActor->bFrozen ? TEXT("角色已凍結") : TEXT("角色恢復"));
			return true;
		});
		// What dropping that file or folder on the window does (the drag itself comes from the system).
		AddCommand(TEXT("scene.drop"), TEXT("拖入"), [this](const FString& Arg) { return !Arg.IsEmpty() && OpenDropped({ Arg }); });
		// HairDeck hair on the selected character: generate from a reference picture (argument: its path; empty: the
		// one set on her), or put on an existing cards_seed<s>.json (empty: back to the card's hair).
		AddCommand(TEXT("chara.hairdeck"), TEXT("用參考圖生成頭髮"), [this](const FString& Arg) { return StartHairDeck(Game->SelectedId, Arg.TrimStartAndEnd().TrimQuotes()); });
		AddCommand(TEXT("chara.hairdeck.apply"), TEXT("換上 HairDeck 頭髮檔"), [this](const FString& Arg)
		{
			FOKSceneObject* O = Obj();
			if (!O || O->Kind != EOKSceneObjectKind::Character) return false;
			O->Character.HairDeck = Arg.TrimStartAndEnd().TrimQuotes();
			Changed(); DeferRebuild();
			return true;
		});
		AddCommand(TEXT("scene.merge"), TEXT("疊加"), [this](const FString& Arg) { return !Arg.IsEmpty() && OpenScene(Arg, true); });
		AddCommand(TEXT("scene.import"), TEXT("匯入 KStudio"), [this](const FString& Arg) { if (Arg.IsEmpty()) { bSceneSaveMode = false; SceneFolder = KStudioFolder(); OpenFloat(TEXT("scenes")); return true; } return ImportKStudio(Arg); });
		AddCommand(TEXT("scene.backup"), TEXT("立即備份"), [this](const FString&) { const FString F = Game->BackupNow(true); SetStatus(F.IsEmpty() ? FString(TEXT("備份失敗")) : TEXT("已備份 ") + F); return !F.IsEmpty(); });
		Float_(TEXT("scene.backups"), TEXT("備份恢復"), TEXT("backups"));
		Float_(TEXT("scene.recent"), TEXT("最近的場景"), TEXT("recent"));
		Float_(TEXT("app.material"), TEXT("材質編輯器"), TEXT("material"));
		AddCommand(TEXT("material.export"), TEXT("匯出道具的 UV／OBJ／貼圖（參數 uv、obj、textures）"), [this](const FString& Arg) { return ExportMaterial(Arg); });
		// HS2Studio6 导出位置: the folder the exports go under (empty or the default folder: the default).
		AddCommand(TEXT("material.exportroot"), TEXT("材質匯出位置（參數資料夾；空白回預設）"), [this](const FString& Arg)
		{
			const FString Typed = Arg.TrimStartAndEnd().TrimQuotes();
			const FString Default = FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("OKStudio/MaterialExport"));
			const FString Dir = Typed.IsEmpty() ? Default : FPaths::ConvertRelativePathToFull(Typed);
			bool bOk = true;
			if (Dir != Default && !IFileManager::Get().MakeDirectory(*Dir, true)) { SetStatus(TEXT("無法建立資料夾：") + Dir); bOk = false; }
			else
			{
				FOKStudioSettings::Get().MaterialExportRoot = Dir == Default ? FString() : Dir;
				FOKStudioSettings::Get().Save();
				SetStatus(TEXT("材質匯出位置：") + Dir);
			}
			RebuildFloat(TEXT("material"));
			return bOk;
		});
		// 只看所選 of the resource check (1 on, 0 off, empty toggles).
		AddCommand(TEXT("resources.selected"), TEXT("資源檢查只看所選"), [this](const FString& Arg)
		{
			bResourcesSelectedOnly = Arg.IsEmpty() ? !bResourcesSelectedOnly : Arg.TrimStartAndEnd() != TEXT("0");
			if (IsFloatOpen(TEXT("resources"))) DeferFloat(TEXT("resources")); else OpenFloat(TEXT("resources"));
			return true;
		});
		// HS2Studio6 旧版姿势库 刷新 and 上一页／下一页 (U58): the files and pictures read again; prev, next or a page number (1..).
		AddCommand(TEXT("poselib.refresh"), TEXT("姿勢庫刷新"), [this](const FString&)
		{
			for (const FString& F : FOKStudioPose::Files()) FOKStudioThumbnails::Get().Forget(FPaths::ChangeExtension(F, TEXT("png")));
			if (IsFloatOpen(TEXT("poselib"))) DeferFloat(TEXT("poselib")); else OpenFloat(TEXT("poselib"));
			return true;
		});
		AddCommand(TEXT("poselib.page"), TEXT("姿勢庫換頁（prev、next 或頁碼）"), [this](const FString& Arg)
		{
			const FString A = Arg.TrimStartAndEnd();
			const int32 Want = A == TEXT("prev") ? PosePage - 1 : A == TEXT("next") ? PosePage + 1 : FCString::Atoi(*A) - 1;
			if (Want < 0 || Want >= PosePagesShown) return false;
			PosePage = Want;
			DeferFloat(TEXT("poselib"));
			return true;
		});
		// HS2Studio6 KK角色加载器 刷新 and 目录 (U59): the folder and its card pictures read again; the folder in Explorer.
		AddCommand(TEXT("cards.refresh"), TEXT("角色卡窗刷新"), [this](const FString&)
		{
			for (const FString& F : CardFiles) FOKStudioThumbnails::Get().Forget(F);
			if (IsFloatOpen(TEXT("cards"))) DeferFloat(TEXT("cards")); else OpenFloat(TEXT("cards"));
			return true;
		});
		AddCommand(TEXT("cards.explore"), TEXT("角色卡窗開資料夾"), [this](const FString&)
		{
			if (CardFolder.IsEmpty() || !FPaths::DirectoryExists(CardFolder)) return false;
			FPlatformProcess::ExploreFolder(*CardFolder);
			return true;
		});
		// The card browser's path row (U50): go to a folder, back, forward, the root of the current folder.
		AddCommand(TEXT("cards.folder"), TEXT("角色卡窗前往資料夾"), [this](const FString& Arg)
		{
			const FString Dir = FPaths::ConvertRelativePathToFull(Arg.TrimStartAndEnd().TrimQuotes());
			if (Arg.TrimStartAndEnd().IsEmpty() || !FPaths::DirectoryExists(Dir)) { SetStatus(TEXT("沒有這個資料夾：") + Dir); return false; }
			GoCardFolder(Dir);
			DeferFloat(TEXT("cards"));
			return true;
		});
		AddCommand(TEXT("cards.back"), TEXT("角色卡窗上一步"), [this](const FString&)
		{
			if (CardBack.IsEmpty()) return false;
			CardForward.Add(CardFolder); CardFolder = CardBack.Pop(); CardPage = 0;
			DeferFloat(TEXT("cards"));
			return true;
		});
		AddCommand(TEXT("cards.forward"), TEXT("角色卡窗下一步"), [this](const FString&)
		{
			if (CardForward.IsEmpty()) return false;
			CardBack.Add(CardFolder); CardFolder = CardForward.Pop(); CardPage = 0;
			DeferFloat(TEXT("cards"));
			return true;
		});
		AddCommand(TEXT("cards.root"), TEXT("角色卡窗回根目錄"), [this](const FString&)
		{
			const TArray<FString> Roots = CardRoots();
			if (Roots.IsEmpty()) return false;
			FString Root = Roots[0];
			for (const FString& R : Roots) if (FPaths::IsUnderDirectory(CardFolder, R)) { Root = R; break; }
			GoCardFolder(Root);
			DeferFloat(TEXT("cards"));
			return true;
		});
		Float_(TEXT("app.animcontrol"), TEXT("動畫控制器"), TEXT("animctl"));
		Float_(TEXT("app.bgm"), TEXT("背景音樂"), TEXT("bgm"));
		Float_(TEXT("app.voice"), TEXT("語音"), TEXT("voice"));
		Float_(TEXT("app.outsidesound"), TEXT("外部音源"), TEXT("outside"));
		AddCommand(TEXT("anim.partner"), TEXT("配給對方"), [this](const FString&) { return PairAnim(); });
		Simple(TEXT("anim.locate"), TEXT("動作定位當前"), [this] { LocateAnim(); });
		Simple(TEXT("view.grid"), TEXT("視窗格線"), [this] { Game->bShowGrid = !Game->bShowGrid; });
		Simple(TEXT("view.helpers"), TEXT("隱藏全部輔助"), [this] { Game->bHideHelpers = !Game->bHideHelpers; SetStatus(Game->bHideHelpers ? TEXT("輔助全部隱藏（再按一次顯示）") : TEXT("輔助顯示")); });
		Float_(TEXT("scene.report"), TEXT("讀取報告"), TEXT("report"));
		Float_(TEXT("scene.resources"), TEXT("資源檢查"), TEXT("resources"));
		// 補齊後重試 (HS2Studio6 资源检查): the characters that did not show (or every one, when all did) are read again, so
		// zipmods installed meanwhile are found.
		Simple(TEXT("scene.reloadcharacters"), TEXT("重新讀取角色"), [this]
		{
			if (!Game.IsValid() || !Game->SceneActor) return;
			TArray<int32> Failed, All;
			for (const FOKSceneObject& O : Game->Document->Objects)
				if (O.Kind == EOKSceneObjectKind::Character)
				{
					All.Add(O.Id);
					if (!Game->SceneActor->PreviewOf(O.Id) || Game->SceneActor->Errors.Contains(O.Id)) Failed.Add(O.Id);
				}
			const TArray<int32>& Again = Failed.IsEmpty() ? All : Failed;
			for (int32 Id : Again) { Game->SceneActor->Errors.Remove(Id); Game->SceneActor->Rebuild(Id); }
			Game->SyncDocumentNow();
			DeferFloat(TEXT("resources"));
			SetStatus(FString::Printf(TEXT("重新讀取 %d 個角色"), Again.Num()));
		});
		// Adding objects.
		Simple(TEXT("add.folder"), TEXT("資料夾"), [this] { Game->Add(EOKSceneObjectKind::Folder); AddedStatus(); });
		AddCommand(TEXT("add.character"), TEXT("角色"), [this](const FString& Arg)
		{
			if (Arg.IsEmpty()) { OpenFloat(TEXT("cards")); return true; }
			return AddOrReplaceCard(Arg, false);
		});
		AddCommand(TEXT("add.item"), TEXT("道具"), [this](const FString& Arg)
		{
			TArray<FString> P; Arg.Replace(TEXT("/"), TEXT(" ")).ParseIntoArray(P, TEXT(" "));
			if (P.Num() < 3) { SetPage(EPage::ItemAdd); return true; }
			return AddItemTo(FCString::Atoi(*P[0]), FCString::Atoi(*P[1]), FCString::Atoi(*P[2]), P.Num() > 3 && P[3] == TEXT("child"));
		});
		AddCommand(TEXT("add.defaultcharacter"), TEXT("加入預設角色（參數 female／male）"), [this](const FString& Arg)
		{
			const FString Card = DefaultCard(Arg == TEXT("male") ? 0 : 1);
			if (Card.IsEmpty()) { SetStatus(TEXT("沒有預設角色卡：在角色卡窗選一張卡按「設為預設角色」")); return false; }
			return AddOrReplaceCard(Card, false);
		});
		AddCommand(TEXT("add.light"), TEXT("燈光"), [this](const FString& Arg)
		{
			const int32 Id = Game->Add(EOKSceneObjectKind::Light);
			if (FOKSceneObject* O = Game->Document->Find(Id))
			{
				O->Light.Type = Arg == TEXT("spot") ? EOKSceneLightType::Spot : Arg == TEXT("point") ? EOKSceneLightType::Point : Arg == TEXT("area") ? EOKSceneLightType::Area : EOKSceneLightType::Directional;
				O->Name = Arg == TEXT("spot") ? TEXT("聚光") : Arg == TEXT("point") ? TEXT("點光") : Arg == TEXT("area") ? TEXT("面光") : TEXT("方向光");
				// A light with a place comes in front of the view, a little above what it looks at and aimed at it (U109: it
				// stood at (0, 0, 300), out of sight and away from the character). A directional light keeps its sun angle.
				if (O->Light.Type != EOKSceneLightType::Directional)
				{
					const FVector Dir = FRotator(Game->Pitch, Game->Yaw, 0.f).Vector();
					const FVector At = Game->Focus - Dir * FMath::Min(Game->Distance * 0.5f, 150.f) + FVector(0.f, 0.f, 60.f);
					const FTransform Parent = O->Parent >= 0 ? Game->Document->WorldTransform(O->Parent) : FTransform::Identity;
					O->Transform = FTransform(Parent.InverseTransformRotation((Game->Focus - At).Rotation().Quaternion()), Parent.InverseTransformPosition(At));
				}
				// A point or spot light as Studio adds one (intensity 1, which an imported scene's lights become as 800): the
				// directional light's 4 (UOKStudioGame::Add) left it too weak to light a map at all (U115).
				if (O->Light.Type == EOKSceneLightType::Point || O->Light.Type == EOKSceneLightType::Spot) O->Light.Intensity = 800.f;
				Game->Document->NotifyChanged();
			}
			AddedStatus();
			// Toon characters take one directional light only (KKS's character shaders have no ForwardAdd pass): say so,
			// since nothing on the character changes when one of these is added (U115).
			if (const FOKSceneObject* O = Obj(); O && O->Light.Type != EOKSceneLightType::Directional)
				SetStatus(FString::Printf(TEXT("加入燈光 %s（照地圖；角色與卡通道具和原作一樣只受方向光影響）"), *O->Name));
			return true;
		});
		Simple(TEXT("add.camera"), TEXT("相機"), [this] { Game->CameraFromView(); AddedStatus(); });
		AddCommand(TEXT("add.effect"), TEXT("特效"), [this](const FString& Arg)
		{
			if (Arg.IsEmpty()) { OpenFloat(TEXT("effects")); return true; }
			const FOKStudioEffect* E = FOKStudioCatalog::Get().FindEffect(Arg);
			if (!E) return false;
			const int32 Id = Game->Add(EOKSceneObjectKind::Effect);
			if (FOKSceneObject* O = Game->Document->Find(Id)) { O->Effect.Effect = E->Id; O->Name = E->Name; Game->Document->NotifyChanged(); }
			FOKStudioSettings::Get().UseRecent(TEXT("effect:") + E->Id);
			AddedStatus();
			return true;
		});
		Float_(TEXT("add.map"), TEXT("地圖"), TEXT("maps"));
		// HS2Studio6 地图窗 定位当前: the scene's map picked in the map window and scrolled to (the search cleared).
		Simple(TEXT("map.thumbs"), TEXT("製作地圖縮圖"), [this] { ToggleMapThumbs(); });
		AddCommand(TEXT("map.locate"), TEXT("地圖定位當前"), [this](const FString&)
		{
			if (!Game.IsValid()) return false;
			MapPick = Game->Document->Map < 0 ? -2 : Game->Document->Map;
			MapSearch.Reset();
			bMapLocate = true;
			if (IsFloatOpen(TEXT("maps"))) DeferFloat(TEXT("maps")); else OpenFloat(TEXT("maps"));
			return true;
		});
		// Editing the selection.
		Simple(TEXT("edit.duplicate"), TEXT("複製物件"), [this] { DuplicateSelection(); });
		Simple(TEXT("edit.duplicateoffset"), TEXT("複製並錯開"), [this] { DuplicateSelectionOffset(); });
		Simple(TEXT("edit.group"), TEXT("群組"), [this] { GroupSelection(); });
		Simple(TEXT("edit.ungroup"), TEXT("解散群組"), [this] { UngroupSelection(); });
		Simple(TEXT("edit.solo"), TEXT("只顯示所選"), [this] { SoloSelection(); });
		Simple(TEXT("edit.lock"), TEXT("鎖定／解鎖"), [this] { LockSelection(); });
		Simple(TEXT("edit.copy"), TEXT("拷貝"), [this] { CopySelection(); });
		AddCommand(TEXT("edit.paste"), TEXT("貼上"), [this](const FString&) { return PasteClipboard(); });
		Simple(TEXT("edit.root"), TEXT("移到根層"), [this] { for (int32 Id : Game->SelectionRoots()) { if (FOKSceneObject* O = Game->Document->Find(Id)) O->AttachBone.Reset(); Game->Document->Reparent(Id, -1); } });
		Simple(TEXT("edit.parent"), TEXT("設為父物件"), [this] { ParentSelectionToPrimary(); });
		Simple(TEXT("edit.delete"), TEXT("刪除"), [this] { DeleteSelection(); });
		Simple(TEXT("edit.hide"), TEXT("隱藏／顯示"), [this] { HideSelection(); });
		Simple(TEXT("edit.rename"), TEXT("改名"), [this] { BeginRename(); });
		// U207: the rows that go to every selected character want these more often than everything in the scene.
		Simple(TEXT("edit.selectchars"), TEXT("全選角色"), [this] { TArray<int32> All; for (const FOKSceneObject& O : Game->Document->Objects) if (O.Kind == EOKSceneObjectKind::Character) All.Add(O.Id); if (!All.IsEmpty()) Game->SelectMany(All, All.Contains(Game->SelectedId) ? Game->SelectedId : All[0]); SetStatus(FString::Printf(TEXT("選取 %d 個角色"), All.Num())); });
		Simple(TEXT("edit.selectall"), TEXT("全選"), [this] { TArray<int32> All; for (const FOKSceneObject& O : Game->Document->Objects) All.Add(O.Id); Game->SelectMany(All, Game->SelectedId); });
		Simple(TEXT("edit.saveas"), TEXT("選取存成場景"), [this] { const FString F = SaveSelectionAsScene(); SetStatus(F.IsEmpty() ? FString(TEXT("沒有選取")) : TEXT("已存 ") + F); });
		// U199: the status line answers; a step that changed something off screen looked like a key that did nothing.
		Simple(TEXT("edit.undo"), TEXT("復原"), [this] { const bool bCan = Game->CanUndo(); Game->Undo(); SetStatus(bCan ? TEXT("已復原") : TEXT("沒有可復原的操作")); });
		Simple(TEXT("edit.redo"), TEXT("重做"), [this] { const bool bCan = Game->CanRedo(); Game->Redo(); SetStatus(bCan ? TEXT("已重做") : TEXT("沒有可重做的操作")); });
		AddCommand(TEXT("select"), TEXT("選取"), [this](const FString& Arg)
		{
			TArray<FString> P; Arg.ParseIntoArray(P, TEXT(" "));
			TArray<int32> Ids; for (const FString& S : P) Ids.Add(FCString::Atoi(*S));
			Game->SelectMany(Ids, Ids.Num() ? Ids.Last() : -1);
			return true;
		});
		// Guide.
		Simple(TEXT("gizmo.move"), TEXT("移動"), [this] { Game->GuideMode = 0; });
		Simple(TEXT("gizmo.rotate"), TEXT("旋轉"), [this] { Game->GuideMode = 1; });
		Simple(TEXT("gizmo.scale"), TEXT("縮放"), [this] { Game->GuideMode = 2; });
		Simple(TEXT("gizmo.axis"), TEXT("主軸"), [this] { Game->bShowGuide = !Game->bShowGuide; });
		Simple(TEXT("gizmo.local"), TEXT("局部座標"), [this] { Game->bLocalAxes = !Game->bLocalAxes; SetStatus(Game->bLocalAxes ? TEXT("軸：局部") : TEXT("軸：世界")); });
		Simple(TEXT("gizmo.snap"), TEXT("吸附"), [this] { Game->bSnap = !Game->bSnap; SetStatus(Game->bSnap ? TEXT("吸附：開") : TEXT("吸附：關（按住 Ctrl 也會吸附）")); });
		// View and cameras.
		Simple(TEXT("camera.use"), TEXT("用此相機"), [this] { const FOKSceneObject* O = Obj(); Game->Document->ActiveCamera = O && O->Kind == EOKSceneObjectKind::Camera ? O->Id : -1; });
		Simple(TEXT("camera.free"), TEXT("自由視角"), [this] { Game->bLockActiveCamera = false; Game->Document->ActiveCamera = -1; ViewCamera = -1; SetStatus(TEXT("視角：自由視角（已解除鏡頭鎖定）")); });
		Simple(TEXT("camera.mmd"), TEXT("MMD 系統鏡頭"), [this]
		{
			const int32 CamId = Game->FindMmdCameraId(false);
			if (CamId >= 0)
			{
				Game->Document->ActiveCamera = CamId;
				Game->bLockActiveCamera = true;
				const FOKSceneObject* C = Game->Document->Find(CamId);
				SetStatus(FString::Printf(TEXT("已啟用並鎖定 MMD 系統鏡頭：%s (#%d)"), C ? *C->Name : TEXT("Camera"), CamId));
			}
			else SetStatus(TEXT("場景中沒有相機物件"));
		});
		Simple(TEXT("camera.lock"), TEXT("鎖定系統鏡頭"), [this]
		{
			Game->bLockActiveCamera = !Game->bLockActiveCamera;
			SetStatus(Game->bLockActiveCamera ? TEXT("鏡頭鎖定：開（滑鼠拖曳不脫離系統鏡頭）") : TEXT("鏡頭鎖定：關"));
		});
		Simple(TEXT("camera.focus"), TEXT("聚焦所選"), [this] { Game->FocusSelection(Page == EPage::Bones && BonePage >= 2 && BonePage <= 4); });
		Simple(TEXT("camera.reset"), TEXT("初始視角"), [this] { Game->ViewPreset(5); });
		Simple(TEXT("camera.front"), TEXT("前視"), [this] { Game->ViewPreset(0); });
		Simple(TEXT("camera.side"), TEXT("側視"), [this] { Game->ViewPreset(1); });
		Simple(TEXT("camera.top"), TEXT("俯視"), [this] { Game->ViewPreset(2); });
		Simple(TEXT("camera.back"), TEXT("後視"), [this] { Game->ViewPreset(3); });
		Simple(TEXT("camera.left"), TEXT("左視"), [this] { Game->ViewPreset(4); });
		Simple(TEXT("camera.fromview"), TEXT("從視角建相機"), [this] { Game->CameraFromView(); });
		Simple(TEXT("camera.store"), TEXT("視角存到所選相機"), [this] { if (!Game->StoreViewInCamera(Game->SelectedId)) SetStatus(TEXT("先選一個相機")); });
		Simple(TEXT("camera.next"), TEXT("下一相機"), [this] { Game->NextCamera(); });
		Simple(TEXT("camera.fly"), TEXT("自由飛行"), [this] { FOKStudioSettings& S = FOKStudioSettings::Get(); S.bFlyMode = !S.bFlyMode; S.Save(); SetStatus(S.bFlyMode ? TEXT("自由飛行：按住右鍵用 W A S D Q E") : TEXT("自由飛行：關")); });
		// U276 操作模式: Studio / Blender / 3ds Max / Maya (argument: 0..3 or the name; none: the next one).
		AddCommand(TEXT("view.scheme"), TEXT("操作模式（Studio／Blender／3ds Max／Maya）"), [this](const FString& Arg)
		{
			FOKStudioSettings& S = FOKStudioSettings::Get();
			int32 Want = (S.ViewScheme + 1) % FOKStudioSettings::ViewSchemeCount;
			const FString A = Arg.TrimStartAndEnd();
			if (!A.IsEmpty())
			{
				Want = -1;
				if (A.IsNumeric()) Want = FCString::Atoi(*A);
				for (int32 I = 0; I < FOKStudioSettings::ViewSchemeCount; ++I)
					if (A.Equals(FOKStudioSettings::ViewSchemeName(I), ESearchCase::IgnoreCase) || (I == 2 && A.Equals(TEXT("max"), ESearchCase::IgnoreCase))) Want = I;
				if (Want < 0 || Want >= FOKStudioSettings::ViewSchemeCount) { SetStatus(TEXT("操作模式只有 Studio、Blender、3ds Max、Maya")); return false; }
			}
			S.ViewScheme = Want;
			S.Save();
			static const TCHAR* Hints[] = {
				TEXT("左鍵拖曳繞行、中鍵平移、滾輪縮放；W E R 移動旋轉縮放"),
				TEXT("中鍵繞行、Shift+中鍵平移、Ctrl+中鍵縮放；G R S 移動旋轉縮放，數字鍵 . 聚焦"),
				TEXT("中鍵平移、Alt+中鍵繞行、Ctrl+Alt+中鍵縮放；W E R 移動旋轉縮放，Z 聚焦"),
				TEXT("Alt+左鍵繞行、Alt+中鍵平移、Alt+右鍵縮放；W E R 移動旋轉縮放，F 聚焦"),
			};
			SetStatus(FString(TEXT("操作模式：")) + FOKStudioSettings::ViewSchemeName(Want) + TEXT("（") + Hints[Want] + TEXT("）"));
			return true;
		});
		for (int32 N = 0; N < 10; ++N)
		{
			Simple(FString::Printf(TEXT("view.save.%d"), N), FString::Printf(TEXT("存視角 %d"), N), [this, N] { Game->SaveBookmark(N); SetStatus(FString::Printf(TEXT("視角 %d 已存"), N)); });
			Simple(FString::Printf(TEXT("view.load.%d"), N), FString::Printf(TEXT("讀視角 %d"), N), [this, N] { if (!Game->LoadBookmark(N)) SetStatus(FString::Printf(TEXT("視角 %d 還沒存"), N)); });
		}
		// Application.
		Simple(TEXT("app.quit"), TEXT("離開工作室"), [this] { GuardUnsaved([this] { Game->RequestStop(); }); });
		Float_(TEXT("app.settings"), TEXT("設定"), TEXT("settings"));
		Float_(TEXT("app.screenshot"), TEXT("截圖"), TEXT("shot"));
		Float_(TEXT("app.quicksearch"), TEXT("快搜"), TEXT("quick"));
		Simple(TEXT("catalog.reload"), TEXT("刷新目錄"), [this] { ReloadCatalog(); });
		Float_(TEXT("app.poselibrary"), TEXT("姿勢庫"), TEXT("poselib"));
		Float_(TEXT("app.story"), TEXT("播放故事"), TEXT("stories"));
		AddCommand(TEXT("window.open"), TEXT("開視窗"), [this](const FString& Arg) { if (!Floats.Contains(Arg)) return false; OpenFloat(Arg); return true; });
		AddCommand(TEXT("window.close"), TEXT("關視窗"), [this](const FString& Arg) { if (!Floats.Contains(Arg)) return false; CloseFloat(Arg); return true; });
		for (int32 M = 0; M < 4; ++M)
		{
			static const TCHAR* Ids[] = { TEXT("menu.add"), TEXT("menu.character"), TEXT("menu.sound"), TEXT("menu.system") };
			static const TCHAR* Labels[] = { TEXT("加入"), TEXT("角色"), TEXT("音效"), TEXT("系統") };
			Simple(Ids[M], Labels[M], [this, M] { if (RootMenu == 0 && M != 0) LeaveAddMenu(); RootMenu = RootMenu == M ? -1 : M; DeferSubMenu(); });
		}
		Page_(TEXT("page.object"), TEXT("屬性"), EPage::Object);
		Page_(TEXT("page.state"), TEXT("狀態"), EPage::State);
		Page_(TEXT("page.bones"), TEXT("骨骼"), EPage::Bones);
		Page_(TEXT("page.anim"), TEXT("動畫"), EPage::Anim);
		Page_(TEXT("page.scene"), TEXT("畫面設定"), EPage::Scene);
		Page_(TEXT("page.mods"), TEXT("Mod"), EPage::Mods);
		Simple(TEXT("page.files"), TEXT("讀取／儲存"), [this] { bSceneSaveMode = false; OpenFloat(TEXT("scenes"), true); });
		Simple(TEXT("page.charloader"), TEXT("角色載入"), [this] { OpenFloat(TEXT("cards"), true); });
		Page_(TEXT("page.items"), TEXT("道具目錄"), EPage::ItemAdd);
		Page_(TEXT("page.lights"), TEXT("添加光源"), EPage::LightAdd);
		Page_(TEXT("page.camera"), TEXT("相機"), EPage::Camera);
		Simple(TEXT("page.close"), TEXT("關閉視窗"), [this] { SetPage(EPage::None); });
		Simple(TEXT("page.pose"), TEXT("姿勢檔"), [this] { BonePage = 6; SetPage(EPage::Bones); });
		AddCommand(TEXT("bones.page"), TEXT("骨骼分頁"), [this](const FString& Arg) { BonePage = FMath::Clamp(FCString::Atoi(*Arg), 0, 6); if (Page != EPage::Bones) SetPage(EPage::Bones); else DeferRebuild(); return true; });
		AddCommand(TEXT("scene.tab"), TEXT("畫面設定分頁"), [this](const FString& Arg) { SceneTab = FMath::Clamp(FCString::Atoi(*Arg), 0, 7); if (Page != EPage::Scene) SetPage(EPage::Scene); else DeferRebuild(); return true; });
		Simple(TEXT("toggle.root"), TEXT("選單"), [this] { bShowRoot = !bShowRoot; bLayoutDirty = true; });
		Simple(TEXT("toggle.workspace"), TEXT("工作區"), [this] { bShowWorkspace = !bShowWorkspace; bLayoutDirty = true; });
		Simple(TEXT("toggle.groups"), TEXT("分組"), [this] { bShowGroups = !bShowGroups; bLayoutDirty = true; });
		Simple(TEXT("toggle.transform"), TEXT("變換列"), [this] { bShowTransform = !bShowTransform; bLayoutDirty = true; });
		Simple(TEXT("toggle.timeline"), TEXT("時間軸"), [this] { OpenFloat(TEXT("timeline"), true); });
		Simple(TEXT("toggle.mmd"), TEXT("MMD 導演"), [this] { OpenFloat(TEXT("mmd"), true); });
		Simple(TEXT("toggle.ui"), TEXT("隱藏介面"), [this] { bHideUi = !bHideUi; });
		Simple(TEXT("tree.expand"), TEXT("展開全部"), [this] { Collapsed.Reset(); RefreshRows(); });
		Simple(TEXT("tree.collapse"), TEXT("收起全部"), [this] { for (const FOKSceneObject& O : Game->Document->Objects) if (Game->Document->Children(O.Id).Num()) Collapsed.Add(O.Id); RefreshRows(); });
		Simple(TEXT("tree.locate"), TEXT("定位當前"), [this] { LocateSelection(); });
		AddCommand(TEXT("tree.filter"), TEXT("依種類篩選"), [this](const FString& Arg) { KindFilter = Arg.IsEmpty() ? (KindFilter >= 5 ? -1 : KindFilter + 1) : FCString::Atoi(*Arg); RefreshRows(); return true; });
		AddCommand(TEXT("group.attach"), TEXT("掛到所選部位"), [this](const FString& Arg) { return AttachToPoint(Arg.IsEmpty() ? GroupPoint : Arg); });
		Simple(TEXT("transform.copy"), TEXT("複製變換"), [this] { if (const FOKSceneObject* O = Obj()) { CopiedTransform = Game->Document->WorldTransform(O->Id); bHasCopiedTransform = true; } });
		Simple(TEXT("transform.paste"), TEXT("貼上變換"), [this] { if (!bHasCopiedTransform) return; for (int32 Id : Game->Selection) if (FOKSceneObject* O = Game->Document->Find(Id)) O->Transform = O->Parent >= 0 ? CopiedTransform.GetRelativeTransform(Game->Document->WorldTransform(O->Parent)) : CopiedTransform; Changed(); });
		AddCommand(TEXT("transform.move"), TEXT("移動（x y z cm）"), [this](const FString& Arg)
		{
			TArray<FString> P; Arg.ParseIntoArrayWS(P);
			if (P.Num() != 3 || Game->Selection.IsEmpty()) return false;
			const FVector D(FCString::Atof(*P[0]), FCString::Atof(*P[1]), FCString::Atof(*P[2]));
			for (int32 Id : Game->SelectionRoots()) if (FOKSceneObject* O = Game->Document->Find(Id)) O->Transform.AddToTranslation(D);
			Changed();
			return true;
		});
		Simple(TEXT("transform.reset"), TEXT("重設變換"), [this] { for (int32 Id : Game->Selection) if (FOKSceneObject* O = Game->Document->Find(Id)) O->Transform = FTransform::Identity; Changed(); });
		Simple(TEXT("transform.face"), TEXT("面向對方"), [this] { FaceEachOther(); });
		Simple(TEXT("transform.look"), TEXT("看對方"), [this] { LookEachOther(); });
		Simple(TEXT("transform.sit"), TEXT("坐到椅子上"), [this]
		{
			const FOKSceneObject* X = Obj();
			if (bChairPick) { bChairPick = false; SetStatus(TEXT("已取消坐下")); return; }
			if (!X || X->Kind != EOKSceneObjectKind::Character) { SetStatus(TEXT("先選一個角色")); return; }
			bChairPick = true;
			SetStatus(TEXT("點畫面上的椅子（再按一次「坐下」取消）"));
		});
		Simple(TEXT("transform.drop"), TEXT("放到下方表面"), [this]
		{
			const int32 Moved = Game->DropOnSurface();
			if (Moved) Changed();
			SetStatus(Moved ? FString::Printf(TEXT("%d 個物件放到下方表面"), Moved) : FString(TEXT("沒有移動：要選道具或角色，正下方要有桌面或地面")));
		});
		// Timeline.
		// A camera key from the view (U238): the two steps were easy to halve, and 打 key alone keeps the camera where it was.
		Simple(TEXT("timeline.viewkey"), TEXT("視角打 key"), [this]
		{
			if (!Game->StoreViewInCamera(Game->SelectedId)) { SetStatus(TEXT("先選一個相機")); return; }
			const float Time = TimelineView ? TimelineView->Snap(Game->TimelineTime) : Game->TimelineTime;
			Game->Document->SetKey(Game->SelectedId, Time);
			SetStatus(FString::Printf(TEXT("%.2f 秒用目前視角打 key"), Time));
		});
		Simple(TEXT("timeline.key"), TEXT("打 key"), [this] { if (TimelineView) TimelineView->KeySelection(); else for (int32 Id : Game->Selection) Game->Document->SetKey(Id, Game->TimelineTime); });
		Simple(TEXT("timeline.scenekey"), TEXT("場景 key"), [this]
		{
			Game->Document->SetKey(UOKSceneDocument::SceneTrackId, Game->TimelineTime);
			const FOKSceneObject* Cam = Game->Document->Find(Game->Document->ActiveCamera);
			SetStatus(FString::Printf(TEXT("場景 key %.2f 秒：曝光、對焦距離、鏡頭（%s）"), Game->TimelineTime, Cam ? *Cam->Name : TEXT("自由視角")));
		});
		// A cut in one step (U120): a scene key at the play head that cuts to this view (-1 free view, a camera id), and the
		// view goes there. It took 選相機、用此相機、場景 key for each cut.
		// A voice onto the timeline at the play head (U233): the voice window's picked entry, "group/category/no", or a file.
		AddCommand(TEXT("voice.clip.add"), TEXT("語音放上時間軸"), [this](const FString& Arg)
		{
			const FOKSceneObject* O = Game->Document->Find(Game->SelectedId);
			if (!O || O->Kind != EOKSceneObjectKind::Character) { SetStatus(TEXT("先選角色")); return false; }
			FOKSceneVoiceClip Clip;
			Clip.Start = TimelineView ? TimelineView->Snap(Game->TimelineTime) : Game->TimelineTime;
			TArray<FString> Parts;
			if (Arg.IsEmpty())
			{
				if (!O->Character.Voices.IsValidIndex(VoiceListPick)) { SetStatus(TEXT("先在右邊清單選一句")); return false; }
				const FOKSceneVoice& V = O->Character.Voices[VoiceListPick];
				Clip.Group = V.Group; Clip.Category = V.Category; Clip.No = V.No;
			}
			else if (Arg.ParseIntoArray(Parts, TEXT("/")) == 3 && Parts[0].IsNumeric() && Parts[1].IsNumeric() && Parts[2].IsNumeric())
			{
				Clip.Group = FCString::Atoi(*Parts[0]); Clip.Category = FCString::Atoi(*Parts[1]); Clip.No = FCString::Atoi(*Parts[2]);
			}
			else Clip.File = Arg;
			if (Game->VoiceClipFile(Clip).IsEmpty()) { SetStatus(TEXT("找不到這句語音的檔案")); return false; }
			Game->AddVoiceClip(O->Id, Clip);
			if (TimelineView) TimelineView->Open.Add(O->Id);
			SetStatus(FString::Printf(TEXT("%.2f 秒放上「%s」（%.1f 秒）"), Clip.Start, *Game->VoiceClipName(Clip), Game->VoiceClipSeconds(Clip)));
			return true;
		});
		// "<index> <seconds>" of the selected character's clips.
		AddCommand(TEXT("voice.clip.move"), TEXT("移動語音片段"), [this](const FString& Arg)
		{
			FOKSceneObject* O = Game->Document->Find(Game->SelectedId);
			TArray<FString> Parts;
			if (!O || Arg.ParseIntoArray(Parts, TEXT(" ")) != 2 || !O->Character.VoiceClips.IsValidIndex(FCString::Atoi(*Parts[0]))) return false;
			FOKSceneVoiceClip& Clip = O->Character.VoiceClips[FCString::Atoi(*Parts[0])];
			Clip.Start = FMath::Max(0.f, FCString::Atof(*Parts[1]));
			Game->Document->Duration = FMath::Max(Game->Document->Duration, Clip.Start + Game->VoiceClipSeconds(Clip));
			Changed();
			return true;
		});
		AddCommand(TEXT("voice.clip.remove"), TEXT("刪除語音片段"), [this](const FString& Arg)
		{
			FOKSceneObject* O = Game->Document->Find(Game->SelectedId);
			if (!O || !O->Character.VoiceClips.IsValidIndex(FCString::Atoi(*Arg))) return false;
			O->Character.VoiceClips.RemoveAt(FCString::Atoi(*Arg));
			Changed();
			return true;
		});
		// Seconds the keyed motion fades in over (U236): the selected keys, else the selected objects' keys at the play head.
		AddCommand(TEXT("key.motion_blend"), TEXT("動作過渡"), [this](const FString& Arg)
		{
			const float Seconds = FMath::Max(0.f, FCString::Atof(*Arg));
			TArray<SOKStudioTimeline::FKeyRef> Keys;
			if (TimelineView) Keys = TimelineView->Selected;
			if (Keys.IsEmpty()) for (int32 Id : Game->Selection) Keys.Add({ Id, Game->TimelineTime });
			int32 Set = 0;
			for (const SOKStudioTimeline::FKeyRef& R : Keys)
				if (FOKSceneKey* K = Game->Document->KeyAt(R.Track, R.Time); K && K->AnimNo >= 0) { K->AnimBlend = Seconds; ++Set; }
			if (!Set) { SetStatus(TEXT("沒有帶動作的 key")); return false; }
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
			SetStatus(Seconds > 0.f ? FString::Printf(TEXT("%d 個 key 的動作過渡 %.1f 秒"), Set, Seconds) : FString::Printf(TEXT("%d 個 key 的動作改回直接切換"), Set));
			return true;
		});
		AddCommand(TEXT("timeline.cutkey"), TEXT("在播放頭切鏡頭"), [this](const FString& Arg)
		{
			const int32 Camera = FCString::Atoi(*Arg);
			const FOKSceneObject* Cam = Game->Document->Find(Camera);
			if (Camera < -1 || (Camera >= 0 && (!Cam || Cam->Kind != EOKSceneObjectKind::Camera))) return false;
			Game->Document->ActiveCamera = Camera;
			Game->Document->SetKey(UOKSceneDocument::SceneTrackId, Game->TimelineTime);
			if (FOKSceneKey* K = Game->Document->KeyAt(UOKSceneDocument::SceneTrackId, Game->TimelineTime)) K->Camera = Camera;
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
			SetStatus(FString::Printf(TEXT("%.2f 秒切到 %s"), Game->TimelineTime, Cam ? *Cam->Name : TEXT("自由視角")));
			return true;
		});
		// The view the selected scene keys cut to (else the scene key at the play head): -2 none, -1 free view, a camera id.
		AddCommand(TEXT("timeline.cut"), TEXT("鏡頭 key"), [this](const FString& Arg)
		{
			const int32 Camera = FCString::Atoi(*Arg);
			const FOKSceneObject* Cam = Game->Document->Find(Camera);
			if (Camera < -2 || (Camera >= 0 && (!Cam || Cam->Kind != EOKSceneObjectKind::Camera))) return false;
			TArray<float> Times;
			if (TimelineView)
				for (const SOKStudioTimeline::FKeyRef& R : TimelineView->Selected)
					if (R.Track == UOKSceneDocument::SceneTrackId && Game->Document->KeyAt(R.Track, R.Time)) Times.Add(R.Time);
			if (Times.IsEmpty()) Times.Add(Game->TimelineTime);
			int32 Set = 0;
			for (float T : Times) if (FOKSceneKey* K = Game->Document->KeyAt(UOKSceneDocument::SceneTrackId, T)) { K->Camera = Camera; ++Set; }
			if (!Set) { SetStatus(TEXT("沒有場景 key：先按「場景 key」")); return false; }
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
			SetStatus(FString::Printf(TEXT("%d 個場景 key 的鏡頭：%s"), Set, Camera == -2 ? TEXT("不切換") : Camera == -1 ? TEXT("自由視角") : *Cam->Name));
			return true;
		});
		// Picks the FK bone for bone keys: an exact bone name, else the first whose name or bone contains the text.
		AddCommand(TEXT("pose.bone"), TEXT("選骨骼"), [this](const FString& Arg)
		{
			const FOKStudioCatalog& C = FOKStudioCatalog::Get();
			const FString Text = Arg.TrimStartAndEnd();
			const FOKStudioFkBone* B = C.FkBones.FindByPredicate([&](const FOKStudioFkBone& X) { return X.Bone == Text; });
			if (!B && !Text.IsEmpty()) B = C.FkBones.FindByPredicate([&](const FOKStudioFkBone& X) { return X.Name.Contains(Text) || X.Bone.Contains(Text); });
			if (!B) { SetStatus(TEXT("找不到骨骼：") + Text); return false; }
			FkBone = B->Bone;
			SetStatus(FString::Printf(TEXT("骨骼：%s %s"), *B->Name, *B->Bone));
			DeferRebuild();
			return true;
		});
		AddCommand(TEXT("timeline.bonekey"), TEXT("骨骼打 key"), [this](const FString&)
		{
			if (FkBone.IsEmpty()) { SetStatus(TEXT("先選一根骨骼（FK 頁或時間軸的骨骼搜尋）")); return false; }
			int32 Keyed = 0;
			for (int32 Id : Game->Selection) Keyed += Game->Document->SetBoneKey(Id, Game->TimelineTime, FkBone) ? 1 : 0;
			// Only a bone with an FK value has something to key (the animation's pose is not a value of its own).
			SetStatus(Keyed ? TEXT("骨骼 key：") + FkBone : TEXT("沒有打上：所選角色的 ") + FkBone + TEXT(" 沒有 FK 值（在 FK 頁調整它或按「取目前姿勢」）"));
			return Keyed > 0;
		});
		Simple(TEXT("timeline.boneunkey"), TEXT("骨骼刪 key"), [this] { for (int32 Id : Game->Selection) Game->Document->RemoveBoneKey(Id, Game->TimelineTime, FkBone); });
		Simple(TEXT("timeline.clear"), TEXT("清空軌道"), [this] { for (int32 Id : Game->Selection) Game->Document->ClearTrack(Id); SetStatus(TEXT("已清空所選物件的軌道")); });
		Simple(TEXT("timeline.delete"), TEXT("刪 key"), [this] { if (TimelineView && TimelineView->Selected.Num()) TimelineView->DeleteSelected(); else for (int32 Id : Game->Selection) Game->Document->RemoveKey(Id, Game->TimelineTime); });
		Simple(TEXT("timeline.copy"), TEXT("複製 key"), [this] { if (TimelineView) TimelineView->CopySelected(); });
		Simple(TEXT("timeline.paste"), TEXT("貼上 key"), [this] { if (TimelineView) TimelineView->PasteAtPlayhead(); });
		Simple(TEXT("timeline.play"), TEXT("播放／停止"), [this] { Game->bTimelinePlaying = !Game->bTimelinePlaying; });
		Simple(TEXT("timeline.prev"), TEXT("上一幀"), [this] { ScrubTo(Game->TimelineTime - 1.f / 30.f); });
		Simple(TEXT("timeline.next"), TEXT("下一幀"), [this] { ScrubTo(Game->TimelineTime + 1.f / 30.f); });
		Simple(TEXT("timeline.first"), TEXT("開頭"), [this] { ScrubTo(0.f); });
		Simple(TEXT("timeline.last"), TEXT("結尾"), [this] { ScrubTo(Game->Document->Duration); });
		AddCommand(TEXT("timeline.time"), TEXT("播放頭"), [this](const FString& Arg) { ScrubTo(FCString::Atof(*Arg)); return true; });
		AddCommand(TEXT("timeline.duration"), TEXT("時長"), [this](const FString& Arg) { const float D = FCString::Atof(*Arg); if (D <= 0.f) return false; Game->Document->Duration = D; Changed(); return true; });
		AddCommand(TEXT("timeline.ease"), TEXT("曲線"), [this](const FString& Arg) { if (!TimelineView) return false; TimelineView->SetEase(EOKSceneEase(FMath::Clamp(FCString::Atoi(*Arg), 0, 4))); return true; });
		Float_(TEXT("timeline.export"), TEXT("输出动画"), TEXT("export"));
		Float_(TEXT("toggle.timeline_curve"), TEXT("时间轴曲线编辑器"), TEXT("timeline_curve"));
		Simple(TEXT("timeline.interp.key"), TEXT("插值轨打帧"), [this]
		{
			if (TimelineView) TimelineView->KeyInterpolable();
			else if (Game.IsValid() && Game->Document && Game->Document->TimelineTracks.IsValidIndex(ActiveInterpTrack))
			{
				Game->Document->SetTimelineTrackKey(ActiveInterpTrack, Game->TimelineTime);
				Changed();
				SetStatus(FString::Printf(TEXT("已在 %.2f 秒为插值轨 #%d 打上关键帧"), Game->TimelineTime, ActiveInterpTrack));
			}
			else SetStatus(TEXT("当前尚未选中插值轨，请先点击「+ 添加插值轨」"));
			if (CurveView) CurveView->RefreshContent();
		});
		AddCommand(TEXT("timeline.curve_preset"), TEXT("插值曲线预设"), [this](const FString& Arg)
		{
			const int32 Preset = FMath::Clamp(FCString::Atoi(*Arg), 0, 5);
			if (TimelineView) TimelineView->SetCurvePresetOnSelected(Preset);
			if (CurveView) CurveView->RefreshContent();
			return true;
		});
		Float_(TEXT("toggle.vnge"), TEXT("VNGE 工作台"), TEXT("vnge_hub"));
		Float_(TEXT("vnge.sss"), TEXT("VNGE 分幕与相机 (SSS)"), TEXT("vnge_sss"));
		Float_(TEXT("vnge.poselib"), TEXT("VNGE 姿势表情库"), TEXT("vnge_poselib"));
		Float_(TEXT("vnge.anime"), TEXT("VNGE 动作剪辑 (VNAnime)"), TEXT("vnge_anime"));
		Float_(TEXT("vnge.text"), TEXT("VNGE 字幕与空间文字"), TEXT("vnge_text"));
		Float_(TEXT("vnge.sound"), TEXT("VNGE 音效与口型"), TEXT("vnge_sound"));
		Float_(TEXT("vnge.physics"), TEXT("VNGE 物理触发"), TEXT("vnge_physics"));
		Float_(TEXT("vnge.utils"), TEXT("VNGE 场景工具与状态复制"), TEXT("vnge_utils"));
		Float_(TEXT("vnge.script"), TEXT("VNGE 演出剧本 (VNSS)"), TEXT("vnge_script"));
		Simple(TEXT("vnge.step"), TEXT("VNGE 推进下一句剧本"), [this]
		{
			if (Game.IsValid())
			{
				const bool bMoved = Game->Vnge().StepScriptNext();
				SetStatus(bMoved ? TEXT("已推进 VNGE 剧本下一行") : TEXT("VNGE 剧本已到达末尾或正在等待分支选项"));
				DeferFloat(TEXT("vnge_script"));
			}
		});
		// Animation files and video motion pairs.
		AddCommand(TEXT("anim.file"), TEXT("播放 OK 動畫檔"), [this](const FString& Arg) { FOKSceneObject* X = Obj(); return X && !Arg.IsEmpty() && PickAnimFile(*X, Arg); });
		AddCommand(TEXT("anim.pair"), TEXT("雙人影片動作"), [this](const FString& Arg) { return PickVideoPair(Arg); });
		// A dance from nothing (U240): the camera VMD and the music had no way in but a scene that names them.
		AddCommand(TEXT("mmd.camera"), TEXT("載入鏡頭 VMD"), [this](const FString& Arg)
		{
			FString Json;
			const FString File = (Arg.IsEmpty() ? MmdVmdPath : Arg).TrimStartAndEnd().TrimQuotes();
			if (!FPaths::FileExists(File)) { SetStatus(TEXT("找不到鏡頭 VMD：") + File); return false; }
			if (!FOkAnimBridge::CameraFromVmd(File, Json)) { SetStatus(TEXT("鏡頭 VMD 讀不了：") + FOkAnimBridge::LastError()); return false; }
			const int32 Id = FOKStudioImport::AddVmdCamera(Game->Document, Json, TEXT("MMDD camera"));
			if (Id < 0) { SetStatus(TEXT("這個 VMD 沒有鏡頭 key")); return false; }
			Game->bLockActiveCamera = true;
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
			DeferFloat(TEXT("mmd"));
			const FOKSceneTrack* T = Game->Document->TrackOf(Id);
			SetStatus(FString::Printf(TEXT("已載入鏡頭：%s（%d 個 key，時長 %.1f 秒）"), *FPaths::GetCleanFilename(File), T ? T->Keys.Num() : 0, Game->Document->Duration));
			return true;
		});
		AddCommand(TEXT("mmd.sound"), TEXT("載入音樂"), [this](const FString& Arg)
		{
			if (!SetSceneMusic(Arg.TrimStartAndEnd().TrimQuotes(), true)) return false;
			DeferFloat(TEXT("mmd"));
			return true;
		});
		AddCommand(TEXT("mmd.vmd"), TEXT("載入 VMD 動作"), [this](const FString& Arg)
		{
			int32 TargetId = Game.IsValid() ? Game->SelectedId : -1;
			FString Path = Arg.IsEmpty() ? MmdVmdPath : Arg;
			int32 Sep = INDEX_NONE;
			if (Path.FindChar(TEXT('|'), Sep) && Sep > 0)
			{
				TargetId = FCString::Atoi(*Path.Left(Sep));
				Path = Path.Mid(Sep + 1);
			}
			if (TargetId < 0 && Game.IsValid() && Game->Document)
				for (const FOKSceneObject& O : Game->Document->Objects)
					if (O.Kind == EOKSceneObjectKind::Character) { TargetId = O.Id; break; }
			// Several selected: all of them, in turn on the worker thread (U249, U251).
			TArray<int32> Cast;
			if (Sep == INDEX_NONE && Game.IsValid())
				for (int32 Id : Game->Selection) if (const FOKSceneObject* O = Game->Document->Find(Id); O && O->Kind == EOKSceneObjectKind::Character) Cast.Add(Id);
			if (Cast.Num() > 1) return QueueVmd(Cast, Path);
			return LoadVmdForCharacter(TargetId, Path);
		});
		Simple(TEXT("mmd.vmd.cancel"), TEXT("取消套用 VMD"), [this] { CancelVmd(); });
		// Pose.
		AddCommand(TEXT("pose.mirror"), TEXT("鏡像姿勢"), [this](const FString& Arg) { FOKSceneObject* X = Obj(); return X && MirrorPose(*X, Arg == TEXT("l2r") ? 1 : Arg == TEXT("r2l") ? 2 : 0); });
		Simple(TEXT("pose.ikfromfk"), TEXT("IK←FK"), [this] { if (FOKSceneObject* X = Obj()) IkFromFk(*X); });
		Simple(TEXT("pose.ikfromanim"), TEXT("IK←動作"), [this] { if (FOKSceneObject* X = Obj()) IkFromAnimation(*X); });
		AddCommand(TEXT("pose.fkinit"), TEXT("FK 部位初始化（參數：部位 0..6）"), [this](const FString& Arg) { FOKSceneObject* X = Obj(); if (!X || X->Kind != EOKSceneObjectKind::Character) return false; FkFromPose(*X, FMath::Clamp(FCString::Atoi(*Arg), 0, 6)); return true; });
		AddCommand(TEXT("pose.ikreset"), TEXT("IK 部位復位（參數：部位 0..4）"), [this](const FString& Arg) { FOKSceneObject* X = Obj(); if (!X || X->Kind != EOKSceneObjectKind::Character) return false; IkFromFk(*X, FMath::Clamp(FCString::Atoi(*Arg), 0, 4)); return true; });
		Simple(TEXT("pose.fkfrompose"), TEXT("FK←目前姿勢"), [this] { if (FOKSceneObject* X = Obj()) FkFromPose(*X); });
		Simple(TEXT("pose.fkfromik"), TEXT("FK←IK"), [this] { if (FOKSceneObject* X = Obj()) FkFromIk(*X); });
		Simple(TEXT("pose.copy"), TEXT("複製姿勢"), [this] { if (const FOKSceneObject* X = Obj(); X && X->Kind == EOKSceneObjectKind::Character) { PoseClipFk = X->Character.Fk; PoseClipIk = X->Character.Ik; bHasPoseClip = true; SetStatus(TEXT("已複製姿勢")); } });
		Simple(TEXT("pose.paste"), TEXT("貼上姿勢"), [this] { if (!bHasPoseClip) return; for (int32 Id : Game->Selection) if (FOKSceneObject* X = Game->Document->Find(Id); X && X->Kind == EOKSceneObjectKind::Character) { X->Character.Fk = PoseClipFk; X->Character.Ik = PoseClipIk; } Changed(); DeferRebuild(); });
	}

	/** Studio shortcuts, whatever has focus (except text fields and while a story plays); the settings' bindings. */
	bool HandleKey(const FKeyEvent& E)
	{
		if (!Game.IsValid() || Game->IsStoryMode() || !FSlateApplication::IsInitialized()) return false;
		const FKey K = E.GetKey();
		// A shortcut being rebound in the settings window takes this key (modifiers alone wait for the key).
		if (!RebindingId.IsEmpty())
		{
			if (K == EKeys::LeftControl || K == EKeys::RightControl || K == EKeys::LeftShift || K == EKeys::RightShift || K == EKeys::LeftAlt || K == EKeys::RightAlt) return true;
			if (K != EKeys::Escape)
			{
				FOKStudioSettings& S = FOKStudioSettings::Get();
				const FString Chord = FOKStudioSettings::ChordText(E);
				S.Bindings.Add(RebindingId, Chord);
				S.Save();
				// Say at once when the key is another command's too (the list's 衝突 line says it as well).
				const FString Prefix = Chord.ToLower() + TEXT(": ");
				const TArray<FString> All = S.Conflicts();
				const FString* Clash = All.FindByPredicate([&Prefix](const FString& C) { return C.StartsWith(Prefix); });
				SetStatus(Clash ? TEXT("快捷鍵衝突：") + *Clash : FString::Printf(TEXT("%s 綁定 %s"), *RebindingId, *Chord));
			}
			RebindingId.Reset();
			DeferFloat(TEXT("settings"));
			return true;
		}
		const TSharedPtr<SWidget> Focus = FSlateApplication::Get().GetKeyboardFocusedWidget();
		if (Focus && (Focus->GetType() == TEXT("SEditableText") || Focus->GetType() == TEXT("SMultiLineEditableText"))) return false;
		// Blender's modal G / R / S (U279) takes the keys while it runs: X / Y / Z lock an axis, G / R / S switch to another,
		// Enter / Space keep, Esc puts back; the rest do nothing until it ends (a Delete or a view key would act mid-move).
		if (Game->IsModal())
		{
			if (K == EKeys::LeftControl || K == EKeys::RightControl || K == EKeys::LeftShift || K == EKeys::RightShift || K == EKeys::LeftAlt || K == EKeys::RightAlt) return false;
			if (K == EKeys::Escape || K == EKeys::Enter || K == EKeys::SpaceBar)
			{
				const bool bKeep = K != EKeys::Escape;
				Game->EndModal(bKeep);
				SetStatus(bKeep ? TEXT("已套用") : TEXT("已取消，回到原位"));
			}
			else if (K == EKeys::X || K == EKeys::Y || K == EKeys::Z) { Game->SetModalAxis(K == EKeys::X ? 0 : K == EKeys::Y ? 1 : 2); ModalStatus(); }
			else if (K == EKeys::G || K == EKeys::R || K == EKeys::S)
			{
				const int32 Kind = K == EKeys::G ? 0 : K == EKeys::R ? 1 : 2;
				if (Kind != Game->ModalKind) { Game->EndModal(false); Game->BeginModal(Kind); ModalStatus(); }
			}
			return true;
		}
		// Flying: the movement keys are held, not commands.
		if (Game->bFlying &&(K == EKeys::W || K == EKeys::A || K == EKeys::S || K == EKeys::D || K == EKeys::Q || K == EKeys::E)) { Game->FlyKeys.Add(K); return true; }
		// The timeline's own Delete / copy / paste while it has focus.
		if (Focus && TimelineView && Focus == TimelineView && (K == EKeys::Delete || (E.IsControlDown() && (K == EKeys::C || K == EKeys::V)))) return false;
		if (K == EKeys::Escape)
		{
			// An open right-click menu goes first (U245: Esc closed the page behind it and left the menu up).
			if (FSlateApplication::Get().AnyMenusVisible()) FSlateApplication::Get().DismissAllMenus();
			else if (IsFloatOpen(TEXT("dialog"))) CloseFloat(TEXT("dialog"));
			else if (Page != EPage::None) SetPage(EPage::None);
			else if (RootMenu >= 0) { RootMenu = -1; DeferSubMenu(); }
			else if (!OpenOrder.IsEmpty()) CloseFloat(OpenOrder.Last());
			else return false;
			return true;
		}
		const FString Id = FOKStudioSettings::Get().CommandFor(E);
		if (Id.IsEmpty() || !Commands.Contains(Id)) return false;
		// Blender view scheme: G / R / S over the view move, turn or scale the selection with the mouse at once (U279);
		// elsewhere, or with nothing that can follow (no selection, a bone or IK guide), they only switch the handles.
		if (FOKStudioSettings::Get().ViewScheme == 1 && !E.IsRepeat() && IsOverView() && (Id == TEXT("gizmo.move") || Id == TEXT("gizmo.rotate") || Id == TEXT("gizmo.scale"))
			&& Game->BeginModal(Id == TEXT("gizmo.move") ? 0 : Id == TEXT("gizmo.rotate") ? 1 : 2))
		{
			ModalStatus();
			return true;
		}
		// Held keys repeat only for stepping through frames.
		if (E.IsRepeat() && Id != TEXT("timeline.prev") && Id != TEXT("timeline.next")) return true;
		RunCommand(Id);
		return true;
	}
	/** The last real mouse position, and whether the view (not a panel over it) is what lies there. */
	FVector2D LastMouseScreen = FVector2D(-1.e6, -1.e6);
	bool IsOverView() const
	{
		if (!View.IsValid() || !FSlateApplication::IsInitialized()) return false;
		FSlateApplication& App = FSlateApplication::Get();
		const FWidgetPath Under = App.LocateWindowUnderMouse(LastMouseScreen, App.GetInteractiveTopLevelWindows(), false, App.GetUserIndexForMouse());
		const bool bOver = Under.IsValid() && Under.ContainsWidget(View.Get());
		UE_LOG(LogTemp, Display, TEXT("OK studio: G / R / S over the view=%d at %.0f,%.0f (under %s)"), bOver ? 1 : 0, LastMouseScreen.X, LastMouseScreen.Y, Under.IsValid() ? *Under.GetLastWidget()->GetTypeAsString() : TEXT("none"));
		return bOver;
	}
	/** The click that ended a modal G / R / S: its release is taken too. */
	bool bModalSwallowUp = false;
	void ModalStatus()
	{
		if (!Game.IsValid() || !Game->IsModal()) return;
		static const TCHAR* Kinds[] = { TEXT("移動"), TEXT("旋轉"), TEXT("縮放") };
		static const TCHAR* Axes[] = { TEXT("X"), TEXT("Y"), TEXT("Z") };
		const FString Lock = Game->ModalAxis >= 0 ? FString::Printf(TEXT("（鎖 %s 軸）"), Axes[Game->ModalAxis]) : FString();
		SetStatus(FString::Printf(TEXT("%s%s：移動滑鼠；X／Y／Z 鎖軸，左鍵或 Enter 確定，右鍵或 Esc 取消"), Kinds[FMath::Clamp(Game->ModalKind, 0, 2)], *Lock));
	}
	bool HandleKeyUp(const FKeyEvent& E)
	{
		return Game.IsValid() && Game->FlyKeys.Remove(E.GetKey()) > 0;
	}

	/** Button tooltip: the label and its shortcut. */
	FString Tip(const FString& Label, const FString& Command) const
	{
		const FString Keys = FOKStudioSettings::Get().BindingOf(Command);
		return Keys.IsEmpty() ? Label : FString::Printf(TEXT("%s（%s）"), *Label, *Keys);
	}

	/** Moves the play head and samples the scene there. */
	bool bMmdScrubWasPlaying = false;
	void ScrubTo(float Time)
	{
		Game->bTimelinePlaying = false;
		Game->StopSceneAudio();
		const float T = FMath::Clamp(FMath::RoundToFloat(Time * 30.f) / 30.f, 0.f, Game->Document->Duration);
		if (TimelineView) TimelineView->Scrub(T);
		else Game->SetTimelineTime(T);
	}

	/** UI state for OKStudio.UiState (JSON). */
	FString StateJson() const
	{
		static const TCHAR* PageNames[] = { TEXT("none"), TEXT("object"), TEXT("state"), TEXT("bones"), TEXT("anim"), TEXT("scene"), TEXT("files"), TEXT("charloader"), TEXT("items"), TEXT("lights"), TEXT("camera") };
		TSharedRef<FJsonObject> J = MakeShared<FJsonObject>();
		J->SetStringField(TEXT("page"), PageNames[uint8(Page)]);
		J->SetNumberField(TEXT("bone_page"), BonePage);
		J->SetNumberField(TEXT("root_menu"), RootMenu);
		J->SetNumberField(TEXT("selected"), Game.IsValid() ? Game->SelectedId : -1);
		J->SetBoolField(TEXT("timeline"), IsFloatOpen(TEXT("timeline")));
		J->SetBoolField(TEXT("mmd"), IsFloatOpen(TEXT("mmd")));
		J->SetBoolField(TEXT("timeline_curve"), IsFloatOpen(TEXT("timeline_curve")));
		J->SetBoolField(TEXT("vnge_hub"), IsFloatOpen(TEXT("vnge_hub")));
		J->SetNumberField(TEXT("interp_tracks"), Game.IsValid() && Game->Document ? Game->Document->TimelineTracks.Num() : 0);
		J->SetBoolField(TEXT("vnge_has_data"), Game.IsValid() && Game->Document && !Game->Document->Vnge.IsEmpty());
		J->SetNumberField(TEXT("active_camera"), Game.IsValid() && Game->Document ? Game->Document->ActiveCamera : -1);
		J->SetBoolField(TEXT("lock_camera"), Game.IsValid() && Game->bLockActiveCamera);
		J->SetNumberField(TEXT("timeline_time"), Game.IsValid() ? Game->TimelineTime : 0.f);
		J->SetNumberField(TEXT("frame_ms"), FApp::GetDeltaTime() * 1000.);
		// The longest frame since the last time this was read, and the status line.
		J->SetNumberField(TEXT("frame_max_ms"), FrameMaxMs);
		FrameMaxMs = 0.;
		J->SetStringField(TEXT("status"), StatusText());
		J->SetBoolField(TEXT("timeline_playing"), Game.IsValid() && Game->bTimelinePlaying);
		J->SetBoolField(TEXT("workspace"), bShowWorkspace);
		J->SetBoolField(TEXT("groups"), bShowGroups);
		J->SetBoolField(TEXT("transform"), bShowTransform);
		J->SetBoolField(TEXT("ui_hidden"), bHideUi);
		J->SetBoolField(TEXT("shot_frame"), bShotFrame);
		J->SetStringField(TEXT("shot_directory"), ShotDirectory());
		J->SetNumberField(TEXT("material_part"), MaterialPart);
		J->SetNumberField(TEXT("material_properties"), MaterialPropertiesShown);
		J->SetStringField(TEXT("material_name"), MaterialNameShown);
		J->SetStringField(TEXT("material_export_root"), FOKStudioSettings::Get().MaterialExportRoot);
		J->SetStringField(TEXT("fk_bone"), FkBone);
		static const TCHAR* GizmoModes[] = { TEXT("move"), TEXT("rotate"), TEXT("scale") };
		J->SetStringField(TEXT("gizmo_mode"), Game.IsValid() ? GizmoModes[FMath::Clamp(int32(Game->GuideMode), 0, 2)] : TEXT(""));
		J->SetStringField(TEXT("view_scheme"), FOKStudioSettings::ViewSchemeName(FOKStudioSettings::Get().ViewScheme));
		// Blender's modal G / R / S while it runs (U279): "move" / "rotate" / "scale", and the locked axis (-1: free).
		J->SetStringField(TEXT("modal"), Game.IsValid() && Game->IsModal() ? GizmoModes[FMath::Clamp(Game->ModalKind, 0, 2)] : TEXT(""));
		J->SetNumberField(TEXT("modal_axis"), Game.IsValid() ? Game->ModalAxis : -1);
		J->SetStringField(TEXT("card_folder"), CardFolder);
		J->SetNumberField(TEXT("card_back"), CardBack.Num());
		J->SetNumberField(TEXT("card_forward"), CardForward.Num());
		J->SetBoolField(TEXT("resources_selected_only"), bResourcesSelectedOnly);
		J->SetNumberField(TEXT("card_count"), CardFiles.Num());
		J->SetNumberField(TEXT("pose_page"), PosePage + 1);
		J->SetNumberField(TEXT("pose_pages"), PosePagesShown);
		J->SetNumberField(TEXT("pose_count"), PosesShown);
		{
			TArray<TSharedPtr<FJsonValue>> Res;
			if (IsFloatOpen(TEXT("resources"))) for (const FString& L : ResourcesShown) Res.Add(MakeShared<FJsonValueString>(L));
			J->SetArrayField(TEXT("resources"), Res);
		}
		J->SetStringField(TEXT("help"), IsFloatOpen(TEXT("help")) ? PinnedHelpTitle : FString());
		// The motion and item catalogues' place (定位當前 reads back here): kind/group/category, and what the list picked.
		J->SetStringField(TEXT("anim_browse"), FString::Printf(TEXT("%d/%d/%d"), AnimKind, AnimGroup, AnimCategory));
		{
			const TArray<TSharedPtr<int32>> Picked = AnimList ? AnimList->GetSelectedItems() : TArray<TSharedPtr<int32>>();
			const FOKStudioCatalog& Cat = FOKStudioCatalog::Get();
			J->SetStringField(TEXT("anim_selected"), Picked.Num() && Cat.Anims.IsValidIndex(*Picked[0]) ? Cat.Anims[*Picked[0]].Name : FString());
		}
		J->SetStringField(TEXT("item_browse"), FString::Printf(TEXT("%d/%d"), BrowseGroup, BrowseCategory));
		J->SetStringField(TEXT("item_located"), ItemLocated);
		J->SetNumberField(TEXT("rows"), Rows.Num());
		TArray<TSharedPtr<FJsonValue>> Sel, Open;
		if (Game.IsValid()) for (int32 Id : Game->Selection) Sel.Add(MakeShared<FJsonValueNumber>(Id));
		J->SetArrayField(TEXT("selection"), Sel);
		for (const FString& Id : OpenOrder) Open.Add(MakeShared<FJsonValueString>(Id));
		J->SetArrayField(TEXT("windows"), Open);
		J->SetBoolField(TEXT("dirty"), Game.IsValid() && Game->bDirty);
		J->SetStringField(TEXT("busy"), Game.IsValid() ? Game->BusyReason() : FString());
		// Work going on behind the picture: the VMD queue and the objects still to build.
		J->SetNumberField(TEXT("vmd_pending"), MmdQueue.Num() + (VmdTask ? 1 : 0));
		J->SetNumberField(TEXT("vmd_done"), MmdQueueDone);
		J->SetNumberField(TEXT("vmd_total"), MmdQueueTotal);
		J->SetNumberField(TEXT("build_left"), Game.IsValid() && Game->SceneActor ? Game->SceneActor->PendingBuilds() : 0);
		J->SetStringField(TEXT("dialog"), IsFloatOpen(TEXT("dialog")) ? DialogText : FString());
		J->SetNumberField(TEXT("kind_filter"), KindFilter);
		J->SetBoolField(TEXT("local_axes"), Game.IsValid() && Game->bLocalAxes);
		J->SetBoolField(TEXT("snap"), Game.IsValid() && Game->bSnap);
		TArray<TSharedPtr<FJsonValue>> Ids;
		for (const FString& Id : CommandOrder) Ids.Add(MakeShared<FJsonValueString>(Id));
		J->SetArrayField(TEXT("commands"), Ids);
		FString Out;
		FJsonSerializer::Serialize(J, TJsonWriterFactory<>::Create(&Out));
		return Out;
	}

	/** The shell's widget tree in canvas units (same fields as the HS2Studio6 dumps; Tools/studio_layout_spec.lua compares them). */
	FString LayoutJson() const
	{
		if (!Canvas) return FString();
		const FGeometry& Root = Canvas->GetPaintSpaceGeometry();
		const FVector2D Origin = Root.GetAbsolutePosition();
		const double K = Root.GetLocalSize().X > 0. ? Root.GetAbsoluteSize().X / Root.GetLocalSize().X : 1.;
		TArray<TSharedPtr<FJsonValue>> Nodes;
		TFunction<void(const TSharedRef<SWidget>&, const FString&, int32)> Walk = [&](const TSharedRef<SWidget>& W, const FString& Path, int32 Depth)
		{
			if (!W->GetVisibility().IsVisible()) return;
			const TSharedPtr<FTagMetaData> Tag = W->GetMetaData<FTagMetaData>();
			const FName Type = W->GetType();
			const bool bLeaf = Type == TEXT("SButton") || Type == TEXT("STextBlock") || Type == TEXT("SSpinBox<float>") || Type == TEXT("SOKSpinBox") || Type == TEXT("SEditableTextBox") || Type == TEXT("SCheckBox") || Type.ToString().StartsWith(TEXT("SListView"));
			FString Here = Path;
			if (Tag) Here = Path.IsEmpty() ? Tag->Tag.ToString() : Path + TEXT("/") + Tag->Tag.ToString();
			if (Tag || bLeaf)
			{
				const FGeometry& G = W->GetPaintSpaceGeometry();
				const FVector2D P = (G.GetAbsolutePosition() - Origin) / K, S = G.GetAbsoluteSize() / K;
				if (S.X >= 0.5 && S.Y >= 0.5)
				{
					TSharedRef<FJsonObject> N = MakeShared<FJsonObject>();
					N->SetStringField(TEXT("path"), Tag ? Here : Here + TEXT("/") + Type.ToString());
					N->SetNumberField(TEXT("d"), Depth);
					const FString Kind = Type == TEXT("SButton") ? TEXT("Button") : Type == TEXT("STextBlock") ? TEXT("Text") : Type == TEXT("SCheckBox") ? TEXT("Toggle")
						: Type == TEXT("SEditableTextBox") || Type == TEXT("SSpinBox<float>") || Type == TEXT("SOKSpinBox") ? TEXT("InputField") : Type.ToString().StartsWith(TEXT("SListView")) ? TEXT("ScrollRect") : TEXT("Rect");
					N->SetStringField(TEXT("kind"), Kind);
					TArray<TSharedPtr<FJsonValue>> R;
					for (double V : { P.X, P.Y, S.X, S.Y }) R.Add(MakeShared<FJsonValueNumber>(FMath::RoundToDouble(V * 10.) / 10.));
					N->SetArrayField(TEXT("rect"), R);
					if (Type == TEXT("STextBlock")) N->SetStringField(TEXT("text"), StaticCastSharedRef<STextBlock>(W)->GetText().ToString());
					Nodes.Add(MakeShared<FJsonValueObject>(N));
				}
			}
			FChildren* Children = W->GetChildren();
			for (int32 I = 0; Children && I < Children->Num(); ++I) Walk(Children->GetChildAt(I), Here, Depth + 1);
		};
		Walk(Canvas.ToSharedRef(), FString(), 0);
		TSharedRef<FJsonObject> C = MakeShared<FJsonObject>();
		C->SetStringField(TEXT("name"), TEXT("OKStudio"));
		C->SetNumberField(TEXT("order"), 0);
		C->SetNumberField(TEXT("scale"), K);
		C->SetArrayField(TEXT("reference"), { MakeShared<FJsonValueNumber>(1600), MakeShared<FJsonValueNumber>(900) });
		C->SetArrayField(TEXT("nodes"), Nodes);
		TSharedRef<FJsonObject> J = MakeShared<FJsonObject>();
		const FVector2D Screen = Root.GetAbsoluteSize();
		J->SetArrayField(TEXT("screen"), { MakeShared<FJsonValueNumber>(FMath::RoundToInt(Screen.X)), MakeShared<FJsonValueNumber>(FMath::RoundToInt(Screen.Y)) });
		J->SetArrayField(TEXT("canvases"), { MakeShared<FJsonValueObject>(C) });
		FString Out;
		FJsonSerializer::Serialize(J, TJsonWriterFactory<>::Create(&Out));
		return Out;
	}

	// --- Shell parts (HS2Studio6 layout spec, "shell"). ---

	TSharedRef<SWidget> MakeRootToolbar()
	{
		using namespace OKStudioStyle;
		static const TCHAR* Labels[] = { TEXT("加入"), TEXT("角色"), TEXT("音效"), TEXT("系統") };
		static const TCHAR* Ids[] = { TEXT("menu.add"), TEXT("menu.character"), TEXT("menu.sound"), TEXT("menu.system") };
		static const TCHAR* Icons[] = { TEXT("add"), TEXT("chara"), TEXT("sound"), TEXT("system") };
		TSharedRef<SVerticalBox> Box = SNew(SVerticalBox).Visibility_Lambda([this] { return bShowRoot ? EVisibility::Visible : EVisibility::Collapsed; });
		for (int32 M = 0; M < 4; ++M)
			Box->AddSlot().AutoHeight().Padding(0.f, M ? 4.f : 0.f, 0.f, 0.f)
				[Tagged(*FString::Printf(TEXT("Root_%s"), Ids[M] + 5), IconButton(Icons[M], Labels[M], Cmd(Ids[M]), 35.f, 41.f, TAttribute<bool>::CreateLambda([this, M] { return RootMenu == M; }), RootIcon()))];
		return Box;
	}

	TArray<FMenuEntry> SubMenuEntries() const
	{
		const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Game->SelectedId) : nullptr;
		const bool bChar = O && O->Kind == EOKSceneObjectKind::Character;
		auto On = [this](EPage P) { return [this, P] { return Page == P; }; };
		auto Win = [this](const TCHAR* Id) { const FString W = Id; return [this, W] { return IsFloatOpen(W); }; };
		switch (RootMenu)
		{
		case 0: return { { TEXT("角色"), TEXT("page.charloader"), Win(TEXT("cards")) }, { TEXT("道具"), TEXT("page.items"), On(EPage::ItemAdd) }, { TEXT("燈光"), TEXT("page.lights"), On(EPage::LightAdd) },
			{ TEXT("相機"), TEXT("add.camera"), nullptr }, { TEXT("特效"), TEXT("add.effect"), Win(TEXT("effects")) }, { TEXT("資料夾"), TEXT("add.folder"), nullptr }, { TEXT("地圖"), TEXT("add.map"), Win(TEXT("maps")) },
			{ TEXT("快搜"), TEXT("app.quicksearch"), Win(TEXT("quick")) } };
		case 1: return { { TEXT("狀態"), TEXT("page.state"), On(EPage::State), bChar }, { TEXT("骨骼"), TEXT("page.bones"), On(EPage::Bones), bChar }, { TEXT("動畫"), TEXT("page.anim"), On(EPage::Anim), bChar },
			{ TEXT("屬性"), TEXT("page.object"), On(EPage::Object), O != nullptr }, { TEXT("姿勢庫"), TEXT("app.poselibrary"), Win(TEXT("poselib")), bChar }, { TEXT("語音"), TEXT("app.voice"), Win(TEXT("voice")), bChar }, { TEXT("MMD 導演"), TEXT("toggle.mmd"), Win(TEXT("mmd")) } };
		case 2: return { { TEXT("背景音樂"), TEXT("app.bgm"), Win(TEXT("bgm")) }, { TEXT("外部音源"), TEXT("app.outsidesound"), Win(TEXT("outside")) } };
		case 3: return { { TEXT("新場景"), TEXT("scene.new"), nullptr }, { TEXT("開啟／儲存"), TEXT("scene.browser"), Win(TEXT("scenes")) }, { TEXT("另存新檔"), TEXT("scene.saveas"), nullptr },
			{ TEXT("畫面設定"), TEXT("page.scene"), On(EPage::Scene) }, { TEXT("Mod"), TEXT("page.mods"), On(EPage::Mods) }, { TEXT("時間軸"), TEXT("toggle.timeline"), Win(TEXT("timeline")) }, { TEXT("VNGE 工作台"), TEXT("toggle.vnge"), Win(TEXT("vnge_hub")) }, { TEXT("MMD 導演"), TEXT("toggle.mmd"), Win(TEXT("mmd")) },
			{ TEXT("截圖"), TEXT("app.screenshot"), Win(TEXT("shot")) },
			{ TEXT("備份恢復"), TEXT("scene.backups"), Win(TEXT("backups")) }, { TEXT("資源檢查"), TEXT("scene.resources"), Win(TEXT("resources")) }, { TEXT("匯入原作"), TEXT("scene.import"), nullptr },
			{ TEXT("播放故事"), TEXT("app.story"), Win(TEXT("stories")) }, { TEXT("設定"), TEXT("app.settings"), Win(TEXT("settings")) }, { TEXT("最近場景"), TEXT("scene.recent"), Win(TEXT("recent")) }, { Game.IsValid() && !Game->QuitLabel.IsEmpty() ? Game->QuitLabel : FString(TEXT("離開工作室")), TEXT("app.quit"), nullptr } };
		default: return {};
		}
	}
	/** HS2Studio6 sub menus are 187 high (add, character, sound), the system menu 140; taller when a menu has more entries
	 *  than that holds (18 per row): a 3 px scroll bar hid half of the system menu. */
	float SubMenuHeight() const { return FMath::Max(RootMenu == 3 ? 140.f : 187.f, SubMenuRows * 18.f + 9.f); }
	int32 SubMenuRows = 0;

	void DeferSubMenu() { RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this](double, float) { RebuildSubMenu(); return EActiveTimerReturnType::Stop; })); }
	void RebuildSubMenu()
	{
		using namespace OKStudioStyle;
		if (!SubMenuBody) return;
		TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
		SubMenuRows = SubMenuEntries().Num();
		for (const FMenuEntry& E : SubMenuEntries())
		{
			TFunction<bool()> On = E.On;
			const FString Id = E.Command;
			const bool bEnabled = E.bEnabled;
			Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
				[SNew(SBox).ToolTipText(FText::FromString(Tip(E.Label, Id)))[Button(FText::FromString(E.Label), [this, Id] { if (!Id.IsEmpty()) RunCommand(Id); DeferSubMenu(); }, 70.f, 17.f, TAttribute<bool>::CreateLambda([On] { return On && On(); }), 11.f, ButtonFill(),
					TAttribute<bool>::CreateLambda([this, bEnabled, Id] { return bEnabled && !Id.IsEmpty(); }))]];
		}
		// SubMenuHeight fits the entries; the scroll box only matters on a very short window.
		SubMenuBody->SetContent(SNew(SBorder).BorderImage(Brush(Panel())).Padding(FMargin(5.f, 5.f, 5.f, 4.f))[SNew(SScrollBox).ScrollBarThickness(FVector2D(3.f, 3.f)) + SScrollBox::Slot()[Box]]);
	}

	TSharedRef<SWidget> MakeTopTools()
	{
		using namespace OKStudioStyle;
		struct FTool { const TCHAR* Label; const TCHAR* Command; TFunction<bool()> On; const TCHAR* Icon; };
		const FTool Tools[] = {
			{ TEXT("角色分組"), TEXT("toggle.groups"), [this] { return bShowGroups; }, TEXT("groups") },
			{ TEXT("MMD 導演／設定"), TEXT("toggle.mmd"), [this] { return IsFloatOpen(TEXT("mmd")); }, TEXT("mmd") },
			{ TEXT("VNGE 工作台"), TEXT("toggle.vnge"), [this] { return IsFloatOpen(TEXT("vnge_hub")); }, TEXT("vnge") },
			{ TEXT("時間軸"), TEXT("toggle.timeline"), [this] { return IsFloatOpen(TEXT("timeline")); }, TEXT("timeline") },
			{ TEXT("主選單"), TEXT("toggle.root"), [this] { return bShowRoot; }, TEXT("menu") },
			{ TEXT("工作區"), TEXT("toggle.workspace"), [this] { return bShowWorkspace; }, TEXT("tree") },
			{ TEXT("變換列"), TEXT("toggle.transform"), [this] { return bShowTransform; }, TEXT("move") },
			{ TEXT("畫面設定"), TEXT("page.scene"), [this] { return Page == EPage::Scene; }, TEXT("color") },
			{ TEXT("屬性"), TEXT("page.object"), [this] { return Page == EPage::Object; }, TEXT("options") },
			{ TEXT("相機設定"), TEXT("page.camera"), [this] { return Page == EPage::Camera; }, TEXT("camera") },
		};
		TSharedRef<SHorizontalBox> Box = SNew(SHorizontalBox);
		for (int32 I = 0; I < UE_ARRAY_COUNT(Tools); ++I)
		{
			const FTool& T = Tools[I];
			TFunction<bool()> On = T.On;
			if (!T.Command) { Box->AddSlot().AutoWidth().Padding(0.f, 0.f, 7.f, 0.f)[SNew(SBox).WidthOverride(33.f)]; continue; }
			// U213: a film slate reads as the timeline; the first thing tried for one opened this window.
			if (FCString::Strcmp(T.Command, TEXT("toggle.vnge")) == 0)
			{
				Box->AddSlot().AutoWidth().Padding(0.f, 0.f, 7.f, 0.f)
					[Tagged(*FString::Printf(TEXT("TopTool_%d"), I), SNew(SBox).WidthOverride(38.f).HeightOverride(33.f).ToolTipText(FText::FromString(Tip(T.Label, T.Command)))
						[SNew(SBorder).Padding(0.f).BorderImage_Lambda([this, On]
						{
							if (On()) return Brush(OKStudioStyle::On());
							const bool bHasVnge = Game.IsValid() && Game->Document && !Game->Document->Vnge.IsEmpty();
							return Brush(bHasVnge ? FLinearColor(0.14f, 0.36f, 0.50f, 0.96f) : ButtonFill());
						})
						[SNew(SButton).ButtonStyle(&FlatButton()).HAlign(HAlign_Center).VAlign(VAlign_Center).ContentPadding(FMargin(1.f, 0.f))
							.OnClicked_Lambda([this, Command = FString(T.Command)] { RunCommand(Command); return FReply::Handled(); })
							[OKStudioStyle::Label(FText::FromString(TEXT("VNGE")), 9.5f)]]])];
				continue;
			}
			if (FCString::Strcmp(T.Command, TEXT("toggle.mmd")) == 0)
			{
				Box->AddSlot().AutoWidth().Padding(0.f, 0.f, 7.f, 0.f)
					[Tagged(*FString::Printf(TEXT("TopTool_%d"), I), SNew(SBox).ToolTipText(FText::FromString(Tip(T.Label, T.Command)))
						[OKStudioStyle::Button(FText::FromString(TEXT("MMD")), Cmd(T.Command), 33.f, 33.f, TAttribute<bool>::CreateLambda([On] { return On(); }), 10.f)])];
				continue;
			}
			Box->AddSlot().AutoWidth().Padding(0.f, 0.f, 7.f, 0.f)
				[Tagged(*FString::Printf(TEXT("TopTool_%d"), I), IconButton(T.Icon, Tip(T.Label, T.Command), Cmd(T.Command), 33.f, 33.f, TAttribute<bool>::CreateLambda([On] { return On(); }), ButtonFill(), ToolOn()))];
		}
		return Box;
	}

	TSharedRef<SWidget> MakeModTools()
	{
		TSharedRef<SHorizontalBox> Box = SNew(SHorizontalBox);
		AddModTools(Box);
		return Box;
	}

	/** Workspace: title, expand / collapse all, the object tree, timeline button, kind filter, locate and search, tool buttons. */
	TSharedRef<SWidget> MakeTreePanel()
	{
		using namespace OKStudioStyle;
		struct FTool { const TCHAR* Icon; const TCHAR* Label; const TCHAR* Command; };
		const FTool Row1[] = { { TEXT("root"), TEXT("移到根層"), TEXT("edit.root") }, { TEXT("copy"), TEXT("複製物件"), TEXT("edit.duplicate") }, { TEXT("delete"), TEXT("刪除"), TEXT("edit.delete") },
			{ TEXT("folder_add"), TEXT("加資料夾物件（把物件分組；開場景檔是旁邊的「開啟場景」）"), TEXT("add.folder") }, { TEXT("open"), TEXT("開啟場景"), TEXT("scene.browser") }, { TEXT("camera_add"), TEXT("加入相機（從目前視角）"), TEXT("camera.fromview") }, { TEXT("frame"), TEXT("用此相機"), TEXT("camera.use") }, { TEXT("options"), TEXT("屬性"), TEXT("page.object") } };
		TSharedRef<SHorizontalBox> Tools = SNew(SHorizontalBox);
		// Eight tools in the 240 wide panel (U130 added 開啟場景): 26 + 3 each.
		for (const FTool& T : Row1) Tools->AddSlot().AutoWidth().Padding(0.f, 0.f, 3.f, 0.f)[IconButton(T.Icon, Tip(T.Label, T.Command), Cmd(T.Command), 26.f, 26.f)];
		static const TCHAR* FilterIcons[] = { TEXT("tree"), TEXT("folder"), TEXT("chara"), TEXT("frame"), TEXT("light"), TEXT("camera"), TEXT("effect") };
		return SNew(SBorder).BorderImage(Brush(Panel())).Padding(0.f)
		[
			SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[SNew(SBox).HeightOverride(23.f).Padding(FMargin(7.f, 2.f, 0.f, 0.f))[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this]
				{
					// The scene's name, starred while it has unsaved changes.
					const FString Name = Game.IsValid() && !Game->File.IsEmpty() ? FPaths::GetBaseFilename(Game->File) : FString(TEXT("新場景"));
					return FText::FromString(FString::Printf(TEXT("工作區　%s%s"), *Name, Game.IsValid() && Game->bDirty ? TEXT(" *") : TEXT("")));
				}), 12.f)]]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("展開全部")), Cmd(TEXT("tree.expand")), 117.f, 18.f, false, 10.f)]
				+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("收起全部")), Cmd(TEXT("tree.collapse")), 117.f, 18.f, false, 10.f)]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 2.f, 3.f, 0.f)[TreeTools()]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 3.f, 3.f, 0.f)
			[
				SNew(SBox).HeightOverride(285.f)
				[
					SNew(SBorder).BorderImage(Brush(ListArea())).Padding(0.f)
					[
						SAssignNew(List, SListView<TSharedPtr<FRow>>)
						.ListItemsSource(&Rows)
						.SelectionMode(ESelectionMode::Multi)
						.OnGenerateRow(this, &SOKStudioPanel::MakeRow)
						.OnSelectionChanged_Lambda([this](TSharedPtr<FRow> Row, ESelectInfo::Type Info)
						{
							if (Info == ESelectInfo::Direct || !Game.IsValid() || bSyncingList) return;
							TArray<int32> Ids;
							for (const TSharedPtr<FRow>& R : List->GetSelectedItems()) Ids.Add(R->Id);
							Game->SelectMany(Ids, Row ? Row->Id : -1);
						})
						.OnMouseButtonDoubleClick_Lambda([this](TSharedPtr<FRow> Row) { if (Row && Game.IsValid()) { Game->Select(Row->Id); BeginRename(); } })
						.OnContextMenuOpening_Lambda([this] { return TreeContextMenu(); })
					]
				]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(2.f, 8.f, 3.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth()[IconButton(TEXT("timeline"), Tip(TEXT("时间轴"), TEXT("toggle.timeline")), Cmd(TEXT("toggle.timeline")), 38.f, 22.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("timeline")); }))]
				+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("MMD")), Cmd(TEXT("toggle.mmd")), 32.f, 22.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("mmd")); }), 9.5f)]
				+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("VNGE")), Cmd(TEXT("toggle.vnge")), 36.f, 22.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("vnge_hub")); }), 9.f)]
				+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f, 0.f, 0.f)
				[
					SNew(SBox).WidthOverride(22.f).HeightOverride(22.f).ToolTipText_Lambda([this]
					{
						static const TCHAR* Names[] = { TEXT("全部"), TEXT("資料夾"), TEXT("角色"), TEXT("道具"), TEXT("燈光"), TEXT("相機"), TEXT("特效") };
						return FText::FromString(FString(TEXT("依種類篩選：")) + Names[FMath::Clamp(KindFilter + 1, 0, 6)]);
					})
					[
						Fill(TAttribute<bool>::CreateLambda([this] { return KindFilter >= 0; }), ButtonFill(),
							SNew(SButton).ButtonStyle(&FlatButton()).ContentPadding(0.f).HAlign(HAlign_Center).VAlign(VAlign_Center)
							.OnClicked_Lambda([this] { RunCommand(TEXT("tree.filter")); DeferTreeTools(); return FReply::Handled(); })
							[SAssignNew(FilterIcon, SBox)[SNew(SIcon).Icon(FilterIcons[0]).Size(14.f)]])
					]
				]
				+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[IconButton(TEXT("eye"), TEXT("定位當前"), Cmd(TEXT("tree.locate")), 22.f, 22.f)]
				+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)
				[
					SNew(SBox).WidthOverride(72.f).HeightOverride(22.f)
					[
						SNew(SEditableTextBox).Style(&TextBoxStyle()).HintText(FText::FromString(TEXT("搜尋")))
						.OnTextChanged_Lambda([this](const FText& T) { Search = T.ToString(); RefreshRows(); })
					]
				]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(5.f, 6.f, 0.f, 0.f)[Tools]
		];
	}
	void DeferTreeTools()
	{
		static const TCHAR* FilterIcons[] = { TEXT("tree"), TEXT("folder"), TEXT("chara"), TEXT("frame"), TEXT("light"), TEXT("camera"), TEXT("effect") };
		if (FilterIcon) FilterIcon->SetContent(SNew(OKStudioStyle::SIcon).Icon(FilterIcons[FMath::Clamp(KindFilter + 1, 0, 6)]).Size(14.f));
	}
	TSharedPtr<SBox> FilterIcon;
	bool bSyncingList = false;

	/** Character groups (HS2Studio6 角色分組): the selected character's accessory points by group; attach the selected item. */
	TSharedRef<SWidget> MakeGroupPanel()
	{
		using namespace OKStudioStyle;
		return SNew(SBorder).BorderImage(Brush(Panel())).Padding(0.f)
		[
			SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[SNew(SBox).HeightOverride(23.f).Padding(FMargin(7.f, 2.f, 0.f, 0.f))[OKStudioStyle::Label(FText::FromString(TEXT("角色分組")), 12.f)]]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 0.f)
			[
				SNew(SBox).HeightOverride(20.f).Padding(FMargin(4.f, 2.f, 0.f, 0.f))
				[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this] { const FOKSceneObject* C = Game.IsValid() ? Game->Document->Find(GroupCharacter()) : nullptr; return FText::FromString(C ? C->Name : FString(TEXT("先選擇一個角色"))); }), 11.f, TextSoft())]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 2.f, 3.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("展開全部")), [this] { OpenGroups.Reset(); for (int32 G = 0; G < 10; ++G) OpenGroups.Add(G); DeferGroups(); }, 117.f, 18.f, false, 10.f)]
				+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("收起全部")), [this] { OpenGroups.Reset(); DeferGroups(); }, 117.f, 18.f, false, 10.f)]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 3.f, 3.f, 0.f)
			[
				SNew(SBox).HeightOverride(286.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(2.f)[SNew(SScrollBox) + SScrollBox::Slot()[SAssignNew(GroupList, SVerticalBox)]]]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 4.f, 3.f, 0.f)
			[Button(FText::FromString(TEXT("掛到所選部位")), Cmd(TEXT("group.attach")), 234.f, 22.f, false, 11.f, ButtonFill(),
				TAttribute<bool>::CreateLambda([this] { const FOKSceneObject* O = Obj(); return !GroupPoint.IsEmpty() && GroupCharacter() >= 0 && O && O->Kind != EOKSceneObjectKind::Character; }))]
			+ SVerticalBox::Slot().AutoHeight().Padding(3.f, 3.f, 3.f, 0.f)
			[
				SNew(SBox).WidthOverride(234.f).HeightOverride(22.f)
				[SNew(SEditableTextBox).Font(Font(10.f)).HintText(FText::FromString(TEXT("搜尋分組／部位"))).OnTextChanged_Lambda([this](const FText& T) { GroupSearch = T.ToString(); DeferGroups(); })]
			]
			+ SVerticalBox::Slot().AutoHeight().Padding(7.f, 3.f, 0.f, 0.f)
			[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("10 個分組 · %d 個部位；選道具後雙擊部位掛上"), FOKStudioCatalog::Get().AccessoryPoints.Num())), 10.f, TextHint())]
		];
	}

	static const TCHAR* GroupName(int32 G)
	{
		static const TCHAR* Names[] = { TEXT("頭髮"), TEXT("頭"), TEXT("臉"), TEXT("頸"), TEXT("胸背"), TEXT("腰"), TEXT("腿"), TEXT("臂"), TEXT("手"), TEXT("下腹") };
		return G >= 0 && G < 10 ? Names[G] : TEXT("其他");
	}

	/** The character the group panel shows: the selected character, or the character the selection hangs under. */
	int32 GroupCharacter() const
	{
		if (!Game.IsValid()) return -1;
		for (const FOKSceneObject* O = Game->Document->Find(Game->SelectedId); O; O = Game->Document->Find(O->Parent))
			if (O->Kind == EOKSceneObjectKind::Character) return O->Id;
		return LastCharacter >= 0 && Game->Document->Find(LastCharacter) ? LastCharacter : -1;
	}

	void DeferGroups() { RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this](double, float) { RebuildGroups(); return EActiveTimerReturnType::Stop; })); }
	void RebuildGroups()
	{
		using namespace OKStudioStyle;
		if (!GroupList) return;
		GroupList->ClearChildren();
		if (GroupCharacter() < 0) return;
		const TArray<FOKStudioAccessoryPoint>& Points = FOKStudioCatalog::Get().AccessoryPoints;
		for (int32 G = 0; G < 10; ++G)
		{
			TArray<const FOKStudioAccessoryPoint*> In;
			for (const FOKStudioAccessoryPoint& P : Points)
				if (P.Group == G && (GroupSearch.IsEmpty() || P.Name.Contains(GroupSearch) || P.Key.Contains(GroupSearch) || FString(GroupName(G)).Contains(GroupSearch))) In.Add(&P);
			if (In.IsEmpty()) continue;
			const bool bOpen = OpenGroups.Contains(G) || !GroupSearch.IsEmpty();
			GroupList->AddSlot().AutoHeight()
			[
				SNew(SButton).ButtonStyle(&OKStudioStyle::FlatButton()).ContentPadding(FMargin(4.f, 1.f))
				.OnClicked_Lambda([this, G] { if (OpenGroups.Contains(G)) OpenGroups.Remove(G); else OpenGroups.Add(G); DeferGroups(); return FReply::Handled(); })
				[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("%s 分組：%s"), bOpen ? TEXT("▼") : TEXT("▶"), GroupName(G))), 11.f)]
			];
			if (!bOpen) continue;
			for (const FOKStudioAccessoryPoint* P : In)
			{
				const FString Key = P->Key;
				// A part takes objects dropped from the tree (they hang on it).
				GroupList->AddSlot().AutoHeight().Padding(16.f, 0.f, 0.f, 0.f)
				[
					SNew(SOKStudioDropArea)
					.CanDrop([this](const TArray<int32>& Ids) { const int32 C = GroupCharacter(); return C >= 0 && !Ids.Contains(C) && Ids.Num() > 0; })
					.OnDrop([this, Key](const TArray<int32>& Ids) { DropOnPoint(Ids, Key); })
					[
						OKStudioStyle::Fill(TAttribute<bool>::CreateLambda([this, Key] { return GroupPoint == Key; }), FLinearColor::Transparent, SNew(SButton).ButtonStyle(&OKStudioStyle::FlatButton()).ContentPadding(FMargin(4.f, 0.f))
						.OnClicked_Lambda([this, Key] { GroupPoint = GroupPoint == Key ? FString() : Key; return FReply::Handled(); })
						[
							// A double click hangs the selected object there at once (U114: pick the part, then 掛到所選部位).
							SNew(SBorder).BorderImage(FStyleDefaults::GetNoBrush()).Padding(0.f)
							.OnMouseDoubleClick_Lambda([this, Key](const FGeometry&, const FPointerEvent& E)
							{
								if (E.GetEffectingButton() != EKeys::LeftMouseButton) return FReply::Unhandled();
								GroupPoint = Key;
								if (!AttachToPoint(Key)) SetStatus(TEXT("先選要掛的道具（或燈光、相機），再雙擊部位"));
								return FReply::Handled();
							})
							[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("%s（%s）"), *P->Name, *P->Key)), 10.f, TextSoft())]
						])
					]
				];
			}
		}
	}

	/** Hangs the selected object on an accessory point of the group panel's character (it sits at the point). */
	bool AttachToPoint(const FString& Key)
	{
		FOKSceneObject* O = Obj();
		const int32 Character = GroupCharacter();
		if (!O || Key.IsEmpty() || Character < 0 || O->Kind == EOKSceneObjectKind::Character || O->Id == Character) return false;
		Game->Document->Reparent(O->Id, Character);
		if (FOKSceneObject* X = Obj()) { X->AttachBone = Key; X->Transform = FTransform::Identity; Changed(); }
		SetStatus(FString::Printf(TEXT("已掛到 %s"), *Key));
		return true;
	}

	/** Transform bar (bottom left): position, rotation, scale of the selection, copy / paste / reset, gizmo modes. */
	TSharedRef<SWidget> MakeTransformBar()
	{
		using namespace OKStudioStyle;
		TSharedRef<SVerticalBox> Rows3 = SNew(SVerticalBox);
		static const TCHAR* TransformRows[] = { TEXT("位置"), TEXT("旋轉"), TEXT("縮放") };
		for (int32 Row = 0; Row < 3; ++Row)
		{
			TSharedRef<SHorizontalBox> Line = SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[SNew(SBox).WidthOverride(29.f)[OKStudioStyle::Label(FText::FromString(TransformRows[Row]), 12.f)]];
			static const TCHAR* Axes[] = { TEXT("X"), TEXT("Y"), TEXT("Z") };
			static const FLinearColor AxisColors[] = { FLinearColor(1.f, .25f, .25f), FLinearColor(.35f, 1.f, .35f), FLinearColor(.4f, .6f, 1.f) };
			for (int32 Axis = 0; Axis < 3; ++Axis)
			{
				Line->AddSlot().AutoWidth().VAlign(VAlign_Center)[SNew(SBox).WidthOverride(16.f).HAlign(HAlign_Center)[OKStudioStyle::Label(FText::FromString(Axes[Axis]), 12.f, AxisColors[Axis])]];
				Line->AddSlot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 6.f, 0.f)
				[
					SNew(SBox).WidthOverride(51.f).HeightOverride(15.f)
					[
						// Unbounded and linear: 1 cm, 1 degree, 0.01 a pixel (SetTransformValue keeps the scale above 0).
						SNew(SOKSpinBox).Style(&SpinStyle()).Font(Font(11.f)).ClearKeyboardFocusOnCommit(true).LinearDeltaSensitivity(1).Delta(Row == 1 ? 1.f : (Row == 2 ? 0.01f : 1.f))
						// Nothing selected: the identity (scale 1, as HS2Studio6 shows), not editable.
						// U196: what rounds to zero is shown as 0.0, it read "-0.0".
						.Value_Lambda([this, Row, Axis] { const FOKSceneObject* O = Obj(); const float V = O ? TransformValue(O->Transform, Row, Axis) : (Row == 2 ? 1.f : 0.f); return FMath::Abs(V) < (Row == 2 ? 0.005f : 0.05f) ? 0.f : V; })
						.IsEnabled_Lambda([this] { return Obj() != nullptr; })
						// The field holds about seven characters (-2412.5): 1 mm and 0.1 degree, scale to 0.01.
						.MaxFractionalDigits(Row == 2 ? 2 : 1)
						// U205: the rest of a selection moves by the same amount.
						.OnValueChanged_Lambda([this, Row, Axis](float V)
						{
							FOKSceneObject* O = Obj();
							if (!O) return;
							const float By = V - TransformValue(O->Transform, Row, Axis);
							for (int32 Id : Game->SelectionRoots()) if (FOKSceneObject* X = Game->Document->Find(Id)) if (X != O) SetTransformValue(X->Transform, Row, Axis, TransformValue(X->Transform, Row, Axis) + By);
							SetTransformValue(O->Transform, Row, Axis, V);
							Changed();
						})
						.OnBeginSliderMovement_Lambda([this] { if (Game.IsValid()) Game->bUserDragging = true; })
						.OnEndSliderMovement_Lambda([this](float) { if (Game.IsValid()) Game->bUserDragging = false; })
					]
				];
			}
			Line->AddSlot().AutoWidth().VAlign(VAlign_Center)[Button(FText::FromString(TEXT("重設")), [this, Row] { for (int32 Id : Game->Selection) if (FOKSceneObject* O = Game->Document->Find(Id)) ResetTransformRow(O->Transform, Row); Changed(); }, 30.f, 15.f, false, 10.f)];
			Rows3->AddSlot().AutoHeight().Padding(0.f, Row ? 3.f : 0.f, 0.f, 0.f)[Line];
		}
		return SNew(SBorder).BorderImage(Brush(Panel())).Padding(FMargin(5.f, 4.f, 4.f, 4.f))
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[Rows3]
			+ SHorizontalBox::Slot().AutoWidth().Padding(6.f, 0.f, 0.f, 0.f)
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight()[Button(FText::FromString(TEXT("複製變換")), Cmd(TEXT("transform.copy")), 70.f, 16.f, false, 10.f)]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(TEXT("貼上變換")), Cmd(TEXT("transform.paste")), 70.f, 16.f, false, 10.f)]
				+ SVerticalBox::Slot().AutoHeight()[Button(FText::FromString(TEXT("重設變換")), Cmd(TEXT("transform.reset")), 70.f, 16.f, false, 10.f)]
			]
			+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 0.f, 0.f)
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight()
				[
					SNew(SBox).ToolTipText(FText::FromString(TEXT("所選角色轉向最近的另一個角色；選兩個角色時兩人面對面")))
					[Button(FText::FromString(TEXT("面向")), Cmd(TEXT("transform.face")), 34.f, 16.f, false, 10.f)]
				]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f)
				[
					SNew(SBox).ToolTipText(FText::FromString(TEXT("所選道具或角色落到畫面上看到的桌面或地面：沿視線往下找")))
					[Button(FText::FromString(TEXT("放下")), Cmd(TEXT("transform.drop")), 34.f, 16.f, false, 10.f)]
				]
				+ SVerticalBox::Slot().AutoHeight()
				[
					SNew(SBox).ToolTipText(FText::FromString(TEXT("按一下再點畫面上的椅子：所選角色坐上去，還沒有坐姿就換一個")))
					[Button(FText::FromString(TEXT("坐下")), Cmd(TEXT("transform.sit")), 34.f, 16.f, TAttribute<bool>::CreateLambda([this] { return bChairPick; }), 10.f)]
				]
			]
			+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 0.f, 0.f)
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight()
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).ToolTipText(FText::FromString(Tip(TEXT("主軸"), TEXT("gizmo.axis"))))[Button(FText::FromString(TEXT("主軸")), Cmd(TEXT("gizmo.axis")), 50.f, 17.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->bShowGuide; }), 10.f)]]
					+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[SNew(SBox).ToolTipText(FText::FromString(Tip(TEXT("局部座標"), TEXT("gizmo.local"))))[Button(FText::FromString(TEXT("局部")), Cmd(TEXT("gizmo.local")), 25.f, 17.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->bLocalAxes; }), 9.f)]]
					+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).ToolTipText(FText::FromString(Tip(TEXT("吸附（按住 Ctrl 也會）"), TEXT("gizmo.snap"))))[Button(FText::FromString(TEXT("吸附")), Cmd(TEXT("gizmo.snap")), 25.f, 17.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->bSnap; }), 9.f)]]
				]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().AutoWidth()[IconButton(TEXT("move"), Tip(TEXT("移動"), TEXT("gizmo.move")), Cmd(TEXT("gizmo.move")), 32.f, 30.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->GuideMode == 0; }))]
					+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f)[IconButton(TEXT("rotate"), Tip(TEXT("旋轉"), TEXT("gizmo.rotate")), Cmd(TEXT("gizmo.rotate")), 32.f, 30.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->GuideMode == 1; }))]
					+ SHorizontalBox::Slot().AutoWidth()[IconButton(TEXT("scale"), Tip(TEXT("縮放"), TEXT("gizmo.scale")), Cmd(TEXT("gizmo.scale")), 32.f, 30.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->GuideMode == 2; }))]
				]
			]
		];
	}

	static float TransformValue(const FTransform& T, int32 Row, int32 Axis)
	{
		if (Row == 0) return float(T.GetLocation()[Axis]);
		if (Row == 2) return float(T.GetScale3D()[Axis]);
		const FRotator R = T.Rotator();
		return float(Axis == 0 ? R.Pitch : (Axis == 1 ? R.Yaw : R.Roll));
	}
	static void SetTransformValue(FTransform& T, int32 Row, int32 Axis, float V)
	{
		if (Row == 0) { FVector L = T.GetLocation(); L[Axis] = V; T.SetLocation(L); return; }
		if (Row == 2) { FVector S = T.GetScale3D(); S[Axis] = FMath::Max(V, 0.01f); T.SetScale3D(S); return; }
		FRotator R = T.Rotator();
		(Axis == 0 ? R.Pitch : (Axis == 1 ? R.Yaw : R.Roll)) = V;
		T.SetRotation(R.Quaternion());
	}
	static void ResetTransformRow(FTransform& T, int32 Row)
	{
		if (Row == 0) T.SetLocation(FVector::ZeroVector);
		else if (Row == 1) T.SetRotation(FQuat::Identity);
		else T.SetScale3D(FVector::OneVector);
	}

	/** Detail window rect per page: the spec's place, moved where the user dragged it. */
	FMargin PageRect() const
	{
		FMargin R = BasePageRect();
		if (const FVector2D* D = DetailOffsets.Find(uint8(Page))) { R.Left += D->X; R.Top += D->Y; }
		return R;
	}
	/** Detail window rect per page (spec windows, canvas units). */
	FMargin BasePageRect() const
	{
		switch (Page)
		{
		case EPage::State: return FMargin(134.f, 7.f, 252.f, 326.f);
		case EPage::Bones: return FMargin(134.f, 7.f, 320.f, 390.f);
		case EPage::Anim: return FMargin(135.f, 10.f, 446.f, 560.f);
		// Larger than HS2Studio6's 274 x 234 (U137: the third column cut every item name).
		case EPage::ItemAdd: return FMargin(134.f, 7.f, 440.f, 560.f);
		case EPage::LightAdd: return FMargin(142.f, 36.f, 210.f, 192.f);
		case EPage::CharLoader: case EPage::Files: return FMargin(142.f, 36.f, 620.f, 420.f);
		case EPage::Scene: return FMargin(142.f, 36.f, 480.f, 326.f);
		default: return FMargin(135.f, 47.f, 300.f, 429.f);
		}
	}
	FString PageTitle() const
	{
		const FOKSceneObject* O = Obj();
		const int32 Characters = SelectedCharacters();
		const FString Who = O ? O->Name : FString();
		switch (Page)
		{
		case EPage::Object: return O ? FString::Printf(TEXT("%s #%d"), OKStudioPanelText::KindTag(O->Kind), O->Id) : TEXT("屬性");
		case EPage::State: return TEXT("狀態　") + (Characters > 1 ? FString::Printf(TEXT("%d 個角色"), Characters) : Who);
		case EPage::Bones: return TEXT("骨骼　") + Who;
		case EPage::Anim: return TEXT("動畫　") + (Characters > 1 ? FString::Printf(TEXT("%d 個角色"), Characters) : Who);
		case EPage::Scene: return TEXT("畫面設定");
		case EPage::Mods: return TEXT("Mod　") + Who;
		case EPage::Files: return TEXT("場景檔");
		case EPage::CharLoader: return TEXT("角色載入器");
		case EPage::ItemAdd: return TEXT("道具目錄");
		case EPage::LightAdd: return TEXT("添加光源");
		case EPage::Camera: return TEXT("相機");
		default: return FString();
		}
	}

	/** Whether the page has something to show for the selection: a character page waits (hidden, not closed) while no
	 *  character is selected, as HS2Studio6's character menus do, instead of standing as an empty panel. */
	bool PageFitsSelection() const
	{
		if (Page != EPage::State && Page != EPage::Bones && Page != EPage::Anim && Page != EPage::Object) return true;
		const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Game->SelectedId) : nullptr;
		return O && (Page == EPage::Object || O->Kind == EOKSceneObjectKind::Character);
	}

	void SetPage(EPage P)
	{
		// The scene files and the character loader are their own windows now.
		if (P == EPage::Files) { OpenFloat(TEXT("scenes")); return; }
		if (P == EPage::CharLoader) { OpenFloat(TEXT("cards")); return; }
		Page = P;
		// The item and light lists open where the add lists do (beside the menus): one add list at a time.
		if (P == EPage::ItemAdd || P == EPage::LightAdd) CloseAddLists(FString());
		if (P != EPage::None && DetailSlot) BringToFront(DetailSlot);
		RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this](double, float) { RebuildDetailBody(); RefreshRows(); RebuildSubMenu(); return EActiveTimerReturnType::Stop; }));
	}

	/** The detail window's body for the page: the property rows (and the bones sub menu), or the scene file box. */
	void RebuildDetailBody()
	{
		using namespace OKStudioStyle;
		if (!DetailBody) return;
		TSharedRef<SWidget> Area = SAssignNew(PropsScroll, SScrollBox).ScrollBarThickness(FVector2D(4.f, 4.f)) + SScrollBox::Slot().Padding(3.f, 0.f)[SAssignNew(Props, SVerticalBox)];
		if (Page == EPage::Scene)
		{
			// 畫面設定: tabs down the left (camera, environment / sky, fog, bloom, depth of field, tone / LUT, vignette, background / frame).
			static const TCHAR* Tabs[] = { TEXT("相機"), TEXT("環境／天空"), TEXT("霧"), TEXT("泛光"), TEXT("景深"), TEXT("色調／LUT"), TEXT("暗角"), TEXT("背景／前景"), TEXT("預設") };
			TSharedRef<SVerticalBox> Menu = SNew(SVerticalBox);
			for (int32 I = 0; I < UE_ARRAY_COUNT(Tabs); ++I)
				Menu->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[Button(FText::FromString(Tabs[I]), Cmd(TEXT("scene.tab"), FString::FromInt(I)), 86.f, 17.f, TAttribute<bool>::CreateLambda([this, I] { return SceneTab == I; }), 10.f)];
			DetailBody->SetContent(SNew(SHorizontalBox) + SHorizontalBox::Slot().AutoWidth().Padding(2.f, 2.f, 6.f, 0.f)[Menu] + SHorizontalBox::Slot().FillWidth(1.f)[Area]);
			return;
		}
		if (Page != EPage::Bones) { DetailBody->SetContent(Area); return; }
		static const TCHAR* Names[] = { TEXT("FK"), TEXT("IK"), TEXT("視線"), TEXT("頸部"), TEXT("表情"), TEXT("手勢"), TEXT("姿勢檔") };
		TSharedRef<SVerticalBox> Menu = SNew(SVerticalBox);
		for (int32 I = 0; I < 7; ++I)
			Menu->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[Button(FText::FromString(Names[I]), Cmd(TEXT("bones.page"), FString::FromInt(I)), 110.f, 17.f, TAttribute<bool>::CreateLambda([this, I] { return BonePage == I; }))];
		DetailBody->SetContent(SNew(SHorizontalBox) + SHorizontalBox::Slot().AutoWidth().Padding(2.f, 2.f, 6.f, 0.f)[Menu] + SHorizontalBox::Slot().FillWidth(1.f)[Area]);
	}

public:
	// --- Floating windows (U1-3): dragged by the title, brought to the front by a click; places kept in ui_layout.json. ---
	struct FFloat
	{
		FString Title;
		FVector2D Pos = FVector2D::ZeroVector, Size = FVector2D(300.f, 300.f), Default = FVector2D::ZeroVector;
		bool bOpen = false;
		TSharedPtr<SBox> Body;
		TFunction<TSharedRef<SWidget>()> Build;
		SConstraintCanvas::FSlot* Slot = nullptr;
	};
	TMap<FString, FFloat> Floats;
	/** Open windows, the frontmost last. */
	TArray<FString> OpenOrder;
	SConstraintCanvas::FSlot* DetailSlot = nullptr;
	float TopZ = 10.f;
	TMap<uint8, FVector2D> DetailOffsets;
	bool bLayoutDirty = false;
	double LayoutSavedAt = 0.;
	void AddFloat(const FString& Id, const FString& Title, const FMargin& Rect, TFunction<TSharedRef<SWidget>()> Build);
	void RegisterFloats();
	/** The scene's time of day: the scene's own sky (the 0..3 time skies) follows it, and the status line says what it
	 *  does on the map (U128). */
	void SetSunType(int32 Time)
	{
		if (!Game.IsValid()) return;
		FOKScenePost& P = Game->Document->Post;
		P.SunType = Time;
		if (P.bSky && P.SkyPattern >= 0 && P.SkyPattern <= 3) P.SkyPattern = FMath::Clamp(Time, 0, 3);
		Changed();
		Game->SyncDocumentNow();
		static const TCHAR* Names[] = { TEXT("朝"), TEXT("昼"), TEXT("夕"), TEXT("夜") };
		const FString Note = Game->SceneActor ? Game->SceneActor->MapTimeNote() : FString();
		SetStatus(FString::Printf(TEXT("時段：%s"), Names[FMath::Clamp(Time, 0, 3)]) + (Note.IsEmpty() ? FString() : TEXT("（") + Note + TEXT("）")));
	}
	/** Tells the game the largest part of the view no panel covers (framing centres there, U123). */
	void UpdateClearView();
	void OpenFloat(const FString& Id, bool bToggle = false);
	void CloseFloat(const FString& Id);
	/** The add lists open in one place beside the menus (HS2Studio6 shows one at a time): a new one replaces the others. */
	static constexpr const TCHAR* AddLists[] = { TEXT("cards"), TEXT("scenes"), TEXT("maps"), TEXT("effects") };
	void CloseAddLists(const FString& Keep);
	/** Another root menu taken after 加入: its lists close (they stand where the character pages open, as in HS2Studio6). */
	void LeaveAddMenu()
	{
		for (const TCHAR* L : { TEXT("cards"), TEXT("maps"), TEXT("effects") }) if (IsFloatOpen(L)) CloseFloat(L);
		if (Page == EPage::ItemAdd || Page == EPage::LightAdd) SetPage(EPage::None);
	}
	bool IsFloatOpen(const FString& Id) const { const FFloat* F = Floats.Find(Id); return F && F->bOpen; }
	void RebuildFloat(const FString& Id);
	void DeferFloat(const FString& Id);
	void BringToFront(SConstraintCanvas::FSlot* Slot);
	void LoadLayout();
	void SaveLayout() const;
	/** Per frame: thumbnails, the item preview, the status line, the window title, saving the layout now and then. */
	void TickUi(float DeltaTime);
	/** What the last export came to, for the export window and the status line. */
	FString ExportResult() const;
	bool bWasExporting = false;
	uint32 MmdCast = 0;
	/** U251: a character's VMD on its way through the worker thread. It holds a copy of the rig, never the session. */
	struct FVmdTask
	{
		int32 CharId = -1;
		int32 SceneSerial = 0;
		FString Name, Card, Path, Params;
		bool bShaped = false;
		OkVmdJob* Job = nullptr;
		TArray<uint8> Bytes;
		FString Error;
		double Seconds = 0.;
		bool bCancelled = false;
		std::atomic<bool> bDone{ false };
	};
	/** Characters waiting for the worker, with their file. */
	TArray<TPair<int32, FString>> MmdQueue;
	TSharedPtr<FVmdTask> VmdTask;
	TFuture<void> VmdFuture;
	int32 MmdQueueTotal = 0, MmdQueueDone = 0, MmdSkipped = 0, MmdFailed = 0;
	FString MmdFailNote;
	int32 VmdSerial = 0;
	double VmdStatusAt = 0.;
	void TickVmdQueue();
	void StartNextVmd();
	void FinishVmd(FVmdTask& Task);
	/** Stops the queue: what waits is dropped, what is on the worker finishes there and is thrown away. */
	void CancelVmd();
	bool VmdRunning() const { return !MmdQueue.IsEmpty() || (VmdTask && !VmdTask->bCancelled); }
	mutable double FrameMaxMs = 0.;
	/** What the status line counts to while a big scene builds (0: not building). */
	int32 BuildTotal = 0;
	/** U214, U218: what the selected object's keys hold when the playhead came to WatchTime, to notice a change without a key. */
	int32 WatchId = -1;
	float WatchTime = -1.f;
	FString WatchState;
	bool bUnkeyed = false;
	void WatchUnkeyed();
	/** U211: what an empty scene shows, where to start. */
	TSharedRef<SWidget> BuildStartHint();

	// --- Dialog and the unsaved-changes guard (U7-4). ---
	FString DialogText;
	TArray<TPair<FString, TFunction<void()>>> DialogButtons;
	void Confirm(const FString& Text, const TArray<TPair<FString, TFunction<void()>>>& Buttons);
	void GuardUnsaved(TFunction<void()> Continue);
	TSharedRef<SWidget> BuildDialog();

	// --- Tree (U2). ---
	/** Kind filter of the tree (-1: all; else an EOKSceneObjectKind). */
	int32 KindFilter = -1;
	TMap<int32, TWeakPtr<SInlineEditableTextBlock>> RowNames;
	int32 DragHoverId = -1;
	double DragHoverStart = 0.;
	TSharedPtr<SWidget> TreeContextMenu();
	/** The studio UI's scale: Unity CanvasScaler (match 0.5) on the window's pixels, divided by the scale Slate already
	 *  applies, times the UI scale setting. */
	float UiDpiScale() const
	{
		const FGeometry& G = GetTickSpaceGeometry();
		const float Pixel = G.Scale > 0.f ? G.Scale : 1.f;
		return OKStudioStyle::CanvasScale(FVector2D(G.GetLocalSize()) * Pixel) / Pixel * FMath::Clamp(FOKStudioSettings::Get().UiScale, 0.5f, 2.f) * (OKVR::Active() ? 1.35f : 1.f);	// a headset shows fewer pixels to a degree
	}
	/** A context menu's content at the size the panel's widgets have on screen. Menus open in their own window, whose
	 *  scale differs from the panel's, so the scaler divides by the scale it finds itself under. */
	TSharedRef<SWidget> MenuScaled(const TSharedRef<SWidget>& Content) const
	{
		TSharedRef<TWeakPtr<SWidget>> Self = MakeShared<TWeakPtr<SWidget>>();
		TSharedRef<SDPIScaler> Scaler = SNew(SDPIScaler).DPIScale_Lambda([this, Self]
		{
			const float Panel = GetTickSpaceGeometry().Scale > 0.f ? GetTickSpaceGeometry().Scale : 1.f;
			const TSharedPtr<SWidget> W = Self->Pin();
			const float Under = W && W->GetTickSpaceGeometry().Scale > 0.f ? W->GetTickSpaceGeometry().Scale : Panel;
			return Panel * UiDpiScale() / Under;
		})[Content];
		*Self = Scaler;
		return Scaler;
	}
	void BeginRename();
	bool CanDropOn(const TArray<int32>& Ids, int32 Target) const;
	void DropOn(const TArray<int32>& Ids, int32 Target);
	bool DropOnPoint(const TArray<int32>& Ids, const FString& Key);
	void CopySelection();
	bool PasteClipboard();
	void DuplicateSelection();
	// The tree's text tools under 展開／收起 (HS2Studio6's workspace row): grouping, offset copy, solo, lock, parent.
	TSharedRef<SWidget> TreeTools()
	{
		struct FTool { const TCHAR* Label; const TCHAR* Command; };
		static const FTool Items[] = { { TEXT("群組"), TEXT("edit.group") }, { TEXT("解散"), TEXT("edit.ungroup") }, { TEXT("錯開複製"), TEXT("edit.duplicateoffset") },
			{ TEXT("獨顯"), TEXT("edit.solo") }, { TEXT("鎖定"), TEXT("edit.lock") }, { TEXT("設父"), TEXT("edit.parent") }, { TEXT("拷變換"), TEXT("transform.copy") }, { TEXT("貼變換"), TEXT("transform.paste") }, { TEXT("材質"), TEXT("app.material") } };
		TSharedRef<SWrapBox> Box = SNew(SWrapBox).PreferredSize(234.f).InnerSlotPadding(FVector2D(1.f, 1.f));
		for (const FTool& T : Items)
		{
			const FString Command = T.Command;
			TAttribute<bool> On = false;
			if (Command == TEXT("edit.solo")) On = TAttribute<bool>::CreateLambda([this] { return SoloSaved.Num() > 0; });
			if (Command == TEXT("edit.lock")) On = TAttribute<bool>::CreateLambda([this]
			{
				const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Game->SelectedId) : nullptr;
				return O && O->bLocked;
			});
			Box->AddSlot()[SNew(SBox).ToolTipText(FText::FromString(Tip(T.Label, T.Command)))
				[OKStudioStyle::Button(FText::FromString(T.Label), Cmd(T.Command), Command == TEXT("edit.duplicateoffset") ? 56.f : Command.StartsWith(TEXT("transform.")) ? 58.f : 37.f, 17.f, On, 9.f)]];
		}
		return Box;
	}
	void DuplicateSelectionOffset();
	void GroupSelection();
	void UngroupSelection();
	void SoloSelection();
	void LockSelection();
	// 只顯示所選 keeps every hidden object's own visibility to give back.
	TMap<int32, bool> SoloSaved;
	void DeleteSelection();
	void HideSelection();
	void ParentSelectionToPrimary();
	FString SaveSelectionAsScene();
	void LocateSelection();
	FString Clipboard;

	// --- Card browser (U3-1). ---
	FString CardFolder, CardSearch, CardPreview;
	int32 CardPage = 0;
	TArray<FString> CardFiles;
	/** The card browser's path row (U50): folders visited before and after the current one. */
	TArray<FString> CardBack, CardForward;
	void GoCardFolder(const FString& Folder);
	TArray<FString> RecentCardFolders() const;
	TArray<FString> CardRoots() const;
	void ScanCardFolder();
	TSharedRef<SWidget> BuildCardBrowser();
	/** The card browser's 女／男 filter (KK sex: 1 female, 0 male; -1 all). */
	int32 CardSexFilter = -1;
	/** A card's sex (cached per file version; -1 unreadable) and the default card of a sex (settings, else Demo). */
	static int32 CardSex(const FString& Card);
	static FString DefaultCard(int32 Sex);
	bool AddOrReplaceCard(const FString& Card, bool bReplace);

	// --- Items: search, hover preview, middle click adds as a child (U3-2). ---
	FString ItemSearch;
	FIntVector HoverItem = FIntVector(-1);
	double HoverSince = 0.;
	TStrongObjectPtr<UOKSceneDocument> PreviewDoc;
	TWeakObjectPtr<AOKSceneActor> PreviewActor;
	FIntVector PreviewBuilding = FIntVector(-1);
	int32 PreviewWait = 0;
	TArray<FString> PreviewCache;
	void TickItemPreview();
	bool AddItemTo(int32 Group, int32 Category, int32 No, bool bAsChild);
	static FString ItemKey(int32 Group, int32 Category, int32 No) { return FString::Printf(TEXT("item:%d/%d/%d"), Group, Category, No); }

	// --- Quick search (U3-3), the effect list and the map browser (U3-4). ---
	struct FHit { FString Kind, Key, Name, Path; };
	TArray<FHit> SearchCatalog(const FString& Query, const TArray<FString>& Kinds, int32 Limit, bool bHidden = false) const;
	FString QuickQuery;
	int32 QuickMode = 0;
	/** The quick search's kind filter (item, effect, map, anim, pose, card; empty: all). */
	FString QuickKind;
	/** 刷新目录: reread the Studio catalogue files and rebuild what lists them. */
	void ReloadCatalog();
	TArray<TSharedPtr<FHit>> QuickHits;
	TSharedPtr<SListView<TSharedPtr<FHit>>> QuickList;
	void RunQuickSearch();
	bool UseHit(const FHit& Hit);
	TSharedRef<SWidget> BuildQuickSearch();
	TSharedRef<SWidget> BuildEffectList();
	TSharedRef<SWidget> BuildMapBrowser();
	void LoadPickedMap();
	void ShowPickedMap(int32 Map);
	void TickMapPrepare();
	int32 MapPrepareSerial = 0;
	/** The last selection looked at for the timeline hiding its axes (-1: none, or the timeline closed). */
	int32 AxesChecked = -1;
	bool bChairPick = false;
	int32 SitId = -1;
	FOKChair SitChair;
	double SitAt = 0.;
	void TickSit();
	/** The item just added, until it is built and on the floor; someone moving it first has the last word. */
	int32 LandId = -1;
	double LandUntil = 0.;
	FVector LandFrom = FVector::ZeroVector;
	void TickLand();
	/** From and to belong to a scene: a remembered 4 s cut a 30 s work (U262). */
	int32 ExportRangeSerial = 0;
	/** The map being prepared is the one picked in the map window, not the opening scene's. */
	bool bMapPrepareByPick = false;
	/** The picture a map left when it was shown (none of the sources has one). */
	static FString MapThumbFile(int32 No);
	int32 MissingMapThumbs(TArray<int32>* Out = nullptr) const;
	void ToggleMapThumbs();
	void StopMapThumbs(const FString& Note);
	void TickMapThumbs();
	int32 MapPick = -1;
	/** 定位當前 (HS2Studio6 地图窗 定位当前): the next build scrolls the list to the picked map. */
	bool bMapLocate = false;
	int32 MapThumbMap = -1; // waiting for its picture
	double MapThumbAt = 0.;
	bool bMapThumbRun = false;
	TArray<int32> MapThumbQueue;
	int32 MapThumbTotal = 0;
	int32 MapThumbSerial = 0;
	int32 MapThumbBackMap = -1;
	FOKScenePost MapThumbBackPost;
	bool bMapThumbBackDirty = false;
	FString EffectSearch, MapSearch;

	// --- Pose (U5). ---
	// FK / IK parts are switched per character (FOKSceneCharacter::FkPartsOff / IkPartsOff); the lists show the parts that are on.
	bool bShowFkPoints = true, bShowIkPoints = true;
	static int32 FkPartOf(const FString& Bone) { return FOKSceneCharacter::FkPartOf(Bone); }
	static int32 IkPartOf(int32 Effector) { return FOKSceneCharacter::IkPartOf(Effector); }
	bool FkPartOn(int32 Part) const { const FOKSceneObject* O = Obj(); return !O || O->Character.FkPartOn(Part); }
	bool IkPartOn(int32 Part) const { const FOKSceneObject* O = Obj(); return !O || O->Character.IkPartOn(Part); }
	FString BoneSearch;
	TSet<FString> OpenBones;
	/** Rank: an FK point's weight (FkPointRank): 2 a limb, 1 the trunk, neck or head, 0 the rest (fingers, hair, skirt...). */
	struct FPosePoint { FVector2D At = FVector2D::ZeroVector; int32 Ik = -1; FString Bone; bool bParent = false; FVector2D Parent = FVector2D::ZeroVector; bool bOn = false; int32 Rank = 2; };
	static int32 FkPointRank(const FString& Bone);
	bool IsPoseMode() const;
	bool PosePoints(TArray<FPosePoint>& Out) const;
	/** Picks the pose point under At (within Within pixels; below 0: the point size). */
	bool PickPosePoint(const FVector2D& At, double Within = -1.);
	bool LookPointScreen(FVector2D& Out) const;
	void DragLookPoint(const FVector2D& Delta);
	bool MirrorPose(FOKSceneObject& X, int32 Mode);
	/** The FK / IK pages' handle and point size sliders (HS2Studio6 操作轴／控制点; the settings' values). */
	void HandleSizes();
	/** IK targets onto where the limbs are under FK; Part >= 0: only that IK part's targets (HS2Studio6 IK 复位). */
	void IkFromFk(FOKSceneObject& X, int32 Part = -1);
	/** IK targets onto where the animation alone (no FK, no IK) puts the limbs (HS2Studio6 动画位置姿态). */
	void IkFromAnimation(FOKSceneObject& X);
	/** FK values from the current pose; Part >= 0: only that FK part (HS2Studio6 FK 初始化). */
	void FkFromPose(FOKSceneObject& X, int32 Part = -1);
	void FkFromIk(FOKSceneObject& X);
	TArray<FOKSceneFkBone> PoseClipFk;
	TArray<FOKSceneIkTarget> PoseClipIk;
	bool bHasPoseClip = false;
	FString PoseSearch, PoseName, PosePreviewFile;
	/** The pose library's page (U58, PosesPerPage a page) and its pages and poses as last built. */
	static constexpr int32 PosesPerPage = 24;
	int32 PosePage = 0, PosePagesShown = 1, PosesShown = 0;
	TArray<FOKSceneFkBone> PoseBeforeFk;
	TArray<FOKSceneIkTarget> PoseBeforeIk;
	int32 PosePreviewId = -1;
	TSharedRef<SWidget> BuildPoseLibrary();
	void PreviewPose(const FString& File);
	void CommitPosePreview();
	void CancelPosePreview();
	bool SavePoseWithPicture(const FString& Name);
	/** A searchable bone list: each bone opens into its X Y Z. */
	void BoneTree(const TArray<FString>& Bones, TFunction<FString(const FString&)> Show, TFunction<FVector(FOKSceneObject&, const FString&)> Get,
		TFunction<void(FOKSceneObject&, const FString&, const FVector&)> Set, TFunction<void(const FString&)> OnPick, TFunction<bool(const FString&)> IsSet);
	void ExpressionPage(FOKSceneObject& O);
	void HandPage(FOKSceneObject& O);
	void LookPage(FOKSceneObject& O, bool bNeck);
	void FkPage(FOKSceneObject& O);
	void IkPage(FOKSceneObject& O);
	void PoseFilesPage();

	// --- Timeline and the export window (U6). ---
	TSharedPtr<SOKStudioTimeline> TimelineView;
	TSharedRef<SWidget> BuildTimeline();
	void ShowEaseMenu(const FVector2D& At);
	/** The views a cut at the play head can go to (timeline.cutkey). */
	void ShowCutMenu(const FVector2D& At);
	float ExportFromT = 0.f, ExportToT = -1.f, ExportFpsV = 30.f;
	int32 ExportW = 1920, ExportH = 1080, ExportKind = 0;
	/** The export window's choices kept in the settings (U136). */
	bool bExportChoicesRead = false;
	void ReadExportChoices();
	void WriteExportChoices();
	FString ExportFolderText;
	FString MmdVmdPath;
	TSharedRef<SWidget> BuildExport();
	TSharedRef<SWidget> BuildMmdDirector();
	TSharedPtr<SOKStudioTimelineCurve> CurveView;
	int32 ActiveInterpTrack = 0;
	float ActiveInterpKeyTime = 0.f;
	FString TimelineXmlPath;
	TSharedRef<SWidget> BuildTimelineCurve();
	void ShowInterpTrackMenu(int32 TrackIdx, float KeyTime, const FVector2D& At);
	void ShowAddInterpolableMenu(const FVector2D& At);
	void ShowTimelineXmlMenu(const FVector2D& At);
	TSharedPtr<FOKStudioVngeUi> VngeUi;
	TSharedPtr<SOKStudioVngeOverlay> VngeOverlay;

	// --- Scene files (U7). ---
	FString SceneFolder, SceneSearch, ScenePick, SceneNewName, SaveAsName;
	/** The scene browser lists the folders inside the current one too (包含子資料夾). */
	bool bSceneRecursive = false;
	/** The resource check lists only the selected objects (HS2Studio6 所选角色资源检查). */
	bool bResourcesSelectedOnly = false;
	/** The resource check's lines as last built (the control channel's ui.resources). */
	TArray<FString> ResourcesShown;
	/** The resource check's per-card answer of which named mods are missing (FOkSession::AbsentCardMods), by card path;
	 *  dropped by 重新檢查. Waiting: some check is still running and the window is rebuilt when it finishes. */
	TMap<FString, TSharedPtr<FOKAbsentModsCheck, ESPMode::ThreadSafe>> AbsentModChecks;
	bool bAbsentModsWaiting = false;
	/** The scene browser's page (100 scenes a page). */
	int32 ScenePage = 0;
	int32 SceneSort = 0;
	bool bSceneSaveMode = false;
	TArray<FString> SceneList;
	static FString KStudioFolder();
	/** The PNG to show for a scene file: its own, or for an imported .okscene the card it came from (U223). Empty: none. */
	static FString ScenePicture(const FString& File);
	void ScanScenes();
	TSharedRef<SWidget> BuildSceneBrowser();
	bool OpenScene(const FString& Path, bool bMerge);
	bool DeleteScene(const FString& Path);
	bool RenameScene(const FString& Path, const FString& NewName);
	TSharedRef<SWidget> BuildBackups();
	TSharedRef<SWidget> BuildRecent();
	/** The sound menu (U29): the Studio BGM list and an outside sound file, each with play / stop and repeat. */
	TSharedRef<SWidget> BuildBgm();
	TSharedRef<SWidget> BuildVoice();
	TSharedRef<SWidget> BuildOutsideSound();
	TSharedRef<SWidget> BuildReport();
	TSharedRef<SWidget> BuildResources();
	TSharedRef<SWidget> BuildStories();
	void ShowLoadReport();
	/** The open report once the scene opened at start (-OKScene=, before this panel existed) has built, as LoadFile does. */
	void ReportAfterLoad() { ReportPending = 90; }
	TArray<FString> ReportLines;

	// --- Look (U8). ---
	TFunction<void(const FLinearColor&)> ColorTarget;
	FLinearColor ColorValue = FLinearColor::White;
	FString ColorTitle, ColorKey;
	void PickColor(const FString& Key, const FString& Title, const FLinearColor& Start, TFunction<void(const FLinearColor&)> Set);
	TSharedRef<SWidget> BuildColorPicker();
	/** A colour field: a swatch that opens the colour window (again: closes it). */
	TSharedRef<SWidget> Swatch(const FString& Key, const FString& Title, TFunction<FLinearColor()> Get, TFunction<void(const FLinearColor&)> Set);
	void ColorRow(const FString& Name, TFunction<FLinearColor(FOKSceneObject&)> Get, TFunction<void(FOKSceneObject&, const FLinearColor&)> Set);
	int32 SceneTab = 0;
	void SceneSettingsPage();
	int32 ShotW = 1920, ShotH = 1080;
	bool bShotAlpha = false, bShotNoOverwrite = true;
	/** HS2Studio6's screenshot options: the frame picture in the shot, and a folder of its own for this run (本次目錄). */
	bool bShotFrame = true, bShotSessionFolder = false;
	FString ShotSessionName = FDateTime::Now().ToString(TEXT("session_%Y%m%d_%H%M%S"));
	FString ShotDirectory() const
	{
		const FString Base = ShotFolder.IsEmpty() ? FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("UserData/Studio/screenshot")) : ShotFolder;
		return bShotSessionFolder ? Base / ShotSessionName : Base;
	}
	FString ShotFolder, ShotPattern = TEXT("okstudio_%Y%m%d_%H%M%S");
	FString TakeShot();
	TSharedRef<SWidget> BuildShot();
	/** Shader properties an item's materials have (for the material edit drop-down). */
	TArray<FString> MaterialProperties(int32 Id) const;
	TMap<int32, TSharedRef<TArray<TSharedPtr<FString>>>> MaterialPropertyOptions;
	/** HS2Studio6's Material Editor window: renderer, material, filterable properties of the selected item. */
	TSharedRef<SWidget> BuildMaterialEditor();
	/** U277: the material editor of an outside model (its materials' colour, metal, gloss, emission, texture, sides). */
	TSharedRef<SWidget> BuildModelMaterialEditor(int32 Id);
	/** Where the material editor keeps an object's edits: an item's MaterialEdits (built in), anything else's
	 *  LiveMaterialEdits (applied in place: characters, outside models). */
	static TArray<FOKSceneMaterialEdit>& MaterialEditsOf(FOKSceneObject& X) { return X.Kind == EOKSceneObjectKind::Item ? X.Item.MaterialEdits : X.LiveMaterialEdits; }
	int32 MaterialPart = 0;
	FString MaterialFilter;
	/** HS2Studio6 隐藏属性: also list the material's internal `_OK*` values (read only). */
	bool bMaterialShowHidden = false;
	/** A material's edits copied for 貼上改動, and the PNG path the texture slots' 載入 reads. */
	TArray<FOKSceneMaterialEdit> MaterialClipboard;
	FString MaterialTexturePath;
	/** Saved/OKStudio/MaterialExport/<item id>_<name>/ (made when missing). */
	FString MaterialExportDir(int32 ItemId) const;
	/** The selected item's exports: "uv" (the picked renderer's UV layout PNG), "obj" (every renderer), "textures". */
	bool ExportMaterial(const FString& What);
	TPair<int32, int32> MaterialShown = { -2, 0 }; // selection and its part count the window shows
	const AKKPreviewActor* MaterialShownActor = nullptr; // the item build it shows (a shader edit or reset builds a new one)
	FString AnimCtlShown; // selection and animation parameters the animation controller shows
	int32 ViewCamera = -1; // the camera the view looked through last frame
	int32 VoiceGroupPick = 0, VoiceCategoryPick = 0, VoiceListPick = -1; // the voice window's browsed personality / category and picked list entry
	FString VoiceShown; // what the voice window shows (selection, browsing, the list)
	/** HS2Studio6's animation controller window (speed, time, motion variation, play/pause/stop). */
	TSharedRef<SWidget> BuildAnimController();
	float AnimPausedSpeed = 1.f;
	int32 MaterialPropertiesShown = 0;
	FString MaterialNameShown;

	// --- Settings (U9). ---
	int32 SettingsTab = 0;
	FString SettingsSearch, RebindingId;
	TSharedRef<SWidget> BuildSettings();

	TSharedPtr<SOKStudioView> View;
	TSharedPtr<FOKStudioKeyProcessor> KeyProcessor;
	TSharedPtr<SConstraintCanvas> Canvas;
	TSharedPtr<SBox> SubMenuBody, DetailBody;
	TSharedPtr<SVerticalBox> GroupList;
	EPage Page = EPage::None;
	int32 BonePage = 0;
	/** The detail window's scroll box, and what it showed when last rebuilt (RebuildProperties keeps its offset). */
	TSharedPtr<SScrollBox> PropsScroll;
	FString PropsScrollKey;
	/** A clicked list row kept in place across the rebuild it causes: its key, its top in the scroll box before, and the
	 *  row built again for that key. Rows above it can change height (U113), so the offset alone did not keep it. */
	FString PlacedRowKey;
	float PlacedRowTop = -1.f;
	TWeakPtr<SWidget> PlacedRow;
	void RememberRowPlace(const TSharedPtr<SWidget>& Row, const FString& Key)
	{
		if (!Row || !PropsScroll) return;
		PlacedRowKey = Key;
		PlacedRowTop = PropsScroll->GetCachedGeometry().AbsoluteToLocal(Row->GetCachedGeometry().GetAbsolutePosition()).Y;
		// Two frames on, the new row has been laid out: scroll by how far it moved.
		TSharedRef<int32> Frames = MakeShared<int32>(0);
		RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this, Frames](double, float)
		{
			if (++*Frames < 3) return EActiveTimerReturnType::Continue;
			const TSharedPtr<SWidget> Now = PlacedRow.Pin();
			if (Now && PropsScroll && PlacedRowTop >= 0.f)
			{
				const float Top = PropsScroll->GetCachedGeometry().AbsoluteToLocal(Now->GetCachedGeometry().GetAbsolutePosition()).Y;
				PropsScroll->SetScrollOffset(PropsScroll->GetScrollOffset() + Top - PlacedRowTop);
			}
			PlacedRowKey.Reset();
			PlacedRowTop = -1.f;
			PlacedRow.Reset();
			return EActiveTimerReturnType::Stop;
		}));
	}
	int32 RootMenu = -1;
	int32 LoaderCard = 0;
	int32 LastCharacter = -1;
	bool bShowRoot = true, bShowWorkspace = true, bShowGroups = true, bShowTransform = true, bHideUi = false;
	TSet<int32> Collapsed, OpenGroups;
	FString Search, GroupSearch, GroupPoint;
	FTransform CopiedTransform;
	bool bHasCopiedTransform = false;

public:

	/** The music of the timeline (it follows the playhead and goes into the mp4). bLengthen: the scene grows to hold all of it. */
	bool SetSceneMusic(const FString& File, bool bLengthen)
	{
		if (!File.IsEmpty() && !FPaths::FileExists(File)) { SetStatus(TEXT("找不到音樂檔：") + File); return false; }
		Game->Document->SoundFile = File;
		const float Seconds = File.IsEmpty() ? 0.f : Game->SceneSoundSeconds();
		if (!File.IsEmpty() && Seconds <= 0.f) { Game->Document->SoundFile.Reset(); SetStatus(TEXT("音樂讀不了，只接受 WAV 與 Ogg：") + File); return false; }
		if (bLengthen) Game->Document->Duration = FMath::Max(Game->Document->Duration, Game->Document->SoundDelay + Seconds);
		Changed();
		SetStatus(File.IsEmpty() ? FString(TEXT("已移除音樂")) : FString::Printf(TEXT("已載入音樂：%s（%.1f 秒）"), *FPaths::GetCleanFilename(File), Seconds));
		return true;
	}
	void SetStatus(const FString& Text) { StatusMinWidth = 0.f; if (Status) Status->SetText(FText::FromString(Text)); }
	// ---------------------------------------------------------------- HairDeck hair
	bool bHairDeckBusy = false;
	static FString HairDeckExe()
	{
		// The project directory, then up from the game executable (a package's Tools/ sits above its stage).
		TArray<FString> Roots = { FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()) };
		FString Walk = FPaths::ConvertRelativePathToFull(FPlatformProcess::BaseDir());
		for (int32 Up = 0; Up < 9 && !Walk.IsEmpty(); ++Up)
		{
			FPaths::NormalizeDirectoryName(Walk);
			Roots.AddUnique(Walk);
			FString Parent = FPaths::GetPath(Walk);
			if (Parent == Walk) break;
			Walk = MoveTemp(Parent);
		}
		Roots.AddUnique(FPaths::ConvertRelativePathToFull(FPaths::LaunchDir()));
		for (const FString& Root : Roots)
			for (const TCHAR* Rel : { TEXT("Tools/ok-hairdeck/target/release/ok-hairdeck.exe"), TEXT("Tools/ok-hairdeck/ok-hairdeck.exe"), TEXT("ok-hairdeck/ok-hairdeck.exe") })
				if (FPaths::FileExists(Root / Rel)) return FPaths::ConvertRelativePathToFull(Root / Rel);
		return FString();
	}
	/** Generates hair from the character's reference picture with ok-hairdeck (a worker thread), then puts it on her. */
	bool StartHairDeck(int32 Id, const FString& Picture = FString())
	{
		FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
		if (!O || O->Kind != EOKSceneObjectKind::Character || bHairDeckBusy) return false;
		if (!Picture.IsEmpty()) O->Character.HairDeckImage = Picture;
		const FString Image = FPaths::IsRelative(O->Character.HairDeckImage) ? FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / O->Character.HairDeckImage) : O->Character.HairDeckImage;
		if (O->Character.HairDeckImage.IsEmpty() || !FPaths::FileExists(Image)) { SetStatus(TEXT("找不到參考圖：") + Image); return false; }
		const FString Exe = HairDeckExe();
		if (Exe.IsEmpty()) { SetStatus(TEXT("找不到 ok-hairdeck.exe，請先建置 Tools/ok-hairdeck（cargo-cuda.cmd build --release）")); return false; }
		const FString Out = FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("OKStudio/HairDeck") / FDateTime::Now().ToString(TEXT("%Y%m%d_%H%M%S")));
		FString Args = FString::Printf(TEXT("generate --image \"%s\" --out \"%s\""), *Image, *Out);
		if (!O->Character.HairDeckBox.IsEmpty()) Args += FString::Printf(TEXT(" --box %s"), *O->Character.HairDeckBox.Replace(TEXT(" "), TEXT("")));
		bHairDeckBusy = true;
		SetStatus(TEXT("生成頭髮中…（載入模型約半分鐘）"));
		TWeakPtr<SOKStudioPanel> Weak = StaticCastSharedRef<SOKStudioPanel>(AsShared());
		Async(EAsyncExecution::Thread, [Weak, Id, Exe, Args, Out]
		{
			int32 Code = -1; FString StdOut, StdErr;
			FPlatformProcess::ExecProcess(*Exe, *Args, &Code, &StdOut, &StdErr);
			AsyncTask(ENamedThreads::GameThread, [Weak, Id, Out, Code, StdErr]
			{
				TSharedPtr<SOKStudioPanel> Self = Weak.Pin();
				if (!Self) return;
				Self->bHairDeckBusy = false;
				const FString Cards = Out / TEXT("cards_seed0.json");
				FOKSceneObject* X = Self->Game.IsValid() ? Self->Game->Document->Find(Id) : nullptr;
				if (Code != 0 || !FPaths::FileExists(Cards)) { Self->SetStatus(TEXT("頭髮生成失敗：") + StdErr.TrimStartAndEnd().Right(300)); return; }
				if (!X) { Self->SetStatus(TEXT("頭髮已生成，但角色已不在場景：") + Cards); return; }
				Self->Game->BeginStep();
				X->Character.HairDeck = Cards;
				Self->Game->EndStep();
				Self->Changed();
				Self->DeferRebuild();
				Self->SetStatus(TEXT("已換上生成的頭髮：") + Cards);
			});
		});
		return true;
	}

	/** The status line before something that holds the frame: painted now, or nobody sees it until it is over (U256). */
	void PaintStatus(const FString& Text)
	{
		const TSharedPtr<SWindow> Window = FSlateApplication::IsInitialized() ? FSlateApplication::Get().FindWidgetWindow(AsShared()) : nullptr;
		// The frame is painted over what is on the window, with no new 3D view under it: only as wide a box covers the old text.
		const float OldWidth = Status ? Status->GetDesiredSize().X : 0.f;
		SetStatus(Text);
		StatusMinWidth = OldWidth;
		// Twice: the window has two buffers, and either may be the one shown while the frame is held.
		if (Window) { FSlateApplication::Get().ForceRedrawWindow(Window.ToSharedRef()); FSlateApplication::Get().ForceRedrawWindow(Window.ToSharedRef()); }
	}
	/** What the status line says now (the reason a save or load failed). */
	FString StatusText() const { return Status ? Status->GetText().ToString() : FString(); }
	/** The status after adding an object: what came in (the selection), not the last character's line. */
	void AddedStatus() { if (const FOKSceneObject* O = Obj()) SetStatus(FString::Printf(TEXT("加入%s %s"), OKStudioPanelText::KindTag(O->Kind), *O->Name)); }

	bool SaveNamed(const FString& Name)
	{
		if (!Game.IsValid()) return false;
		const FString Clean = FPaths::MakeValidFileName(Name.TrimStartAndEnd());
		if (Clean.IsEmpty()) { SetStatus(TEXT("請輸入場景名稱")); return false; }
		const FString Path = UOKStudioGame::SceneDirectory() / Clean + TEXT(".png");
		FString E;
		PaintStatus(TEXT("儲存中…"));
		const bool bOk = Game->Save(Path, E);
		SetStatus(bOk ? TEXT("已存 ") + Clean : E);
		if (bOk)
		{
			// It went to this folder whichever one the window showed (U221); 另存 has done its work.
			FOKStudioThumbnails::Get().Forget(Path);
			SceneFolder = UOKStudioGame::SceneDirectory(); ScenePick.Reset(); ScanScenes();
			if (bSceneSaveMode) { bSceneSaveMode = false; CloseFloat(TEXT("scenes")); }
			else DeferFloat(TEXT("scenes"));
		}
		return bOk;
	}
	/** The open scene's name with the next free number (the time now for a scene without a file). */
	FString NextSceneName() const
	{
		const FString Now = FDateTime::Now().ToString(TEXT("scene_%Y%m%d_%H%M%S"));
		if (!Game.IsValid() || Game->File.IsEmpty()) return Now;
		FString Base = FPaths::GetBaseFilename(Game->File);
		const FString Dir = UOKStudioGame::SceneDirectory();
		// a_2 goes on as a_3; the 04 of sample_04 is part of the name, there is no scene called sample.
		int32 Bar = INDEX_NONE;
		if (Base.FindLastChar(TEXT('_'), Bar) && Base.Mid(Bar + 1).IsNumeric()
			&& (FPaths::FileExists(Dir / Base.Left(Bar) + TEXT(".png")) || FPaths::FileExists(Dir / Base.Left(Bar) + TEXT(".okscene")))) Base.LeftInline(Bar);
		for (int32 N = 2; N < 1000; ++N)
		{
			const FString Name = FString::Printf(TEXT("%s_%d"), *Base, N);
			if (!FPaths::FileExists(Dir / Name + TEXT(".png")) && !FPaths::FileExists(Dir / Name + TEXT(".okscene"))) return Name;
		}
		return Now;
	}
	/** The result line belongs to the scene it was made from: the next scene's export window showed 已取消輸出 (U222). */
	void ForgetExport() { Game->LastMovie.Reset(); Game->LastMovieError.Reset(); Game->LastMovieNote.Reset(); }
	bool LoadFile(const FString& Path)
	{
		if (!Game.IsValid()) return false;
		FString E;
		PaintStatus(TEXT("開啟中…") + FPaths::GetBaseFilename(Path));
		const bool bOk = Game->Load(Path, E);
		SetStatus(bOk ? TEXT("已讀取 ") + FPaths::GetBaseFilename(Path) : E);
		if (bOk)
		{
			ReportPending = 90; SaveAsName = FPaths::GetBaseFilename(Path); ForgetExport(); GroupPoint.Reset();
			ActiveInterpTrack = 0; ActiveInterpKeyTime = 0.f;
			if (VngeUi) { VngeUi->ResetTransientCaches(); VngeUi->RefreshAllOpenVngeWindows(); }
			if (CurveView) CurveView->RefreshContent();
			if (Game->Document && !Game->Document->Vnge.IsEmpty())
				SetStatus(FString::Printf(TEXT("已读取 %s（含 VNGE 数据：分幕 %d、剪辑 %d、剧本块 %d；点击顶栏 VNGE 打开工作台）"),
					*FPaths::GetBaseFilename(Path), Game->Document->Vnge.Sss.States.Num(), Game->Document->Vnge.Clips.Num(), Game->Document->Vnge.Script.Blocks.Num()));
		}
		// A backup opens as an unsaved scene however it is opened (備份窗, scene browser, scene.load): saving asks for a
		// name and the backup stays as it is.
		if (bOk && FPaths::IsUnderDirectory(FPaths::ConvertRelativePathToFull(Path), FPaths::ConvertRelativePathToFull(UOKStudioGame::BackupDirectory())))
		{
			Game->File.Reset();
			Game->bDirty = true;
			SaveAsName.Reset();
			SetStatus(TEXT("已從備份恢復 ") + FPaths::GetBaseFilename(Path) + TEXT("（儲存時要另取名稱）"));
		}
		return bOk;
	}
	/** Scene files the browser lists now (UserData/Studio/scene when it was never opened). */
	int32 ListedFiles() { if (SceneList.IsEmpty()) ScanScenes(); return SceneList.Num(); }
	/** Imports a KStudio scene PNG as a new OK scene file and opens it. */
	bool ImportKStudio(const FString& Png)
	{
		if (!Game.IsValid() || Png.IsEmpty()) return false;
		FString Scene, E;
		FOKStudioImport::FReport Report;
		SetStatus(TEXT("匯入中…"));
		if (!FOKStudioImport::ImportToFile(Png, Scene, Report, E)) { SetStatus(TEXT("匯入失敗：") + E); return false; }
		const bool bOk = LoadFile(Scene);
		const FString Name = FPaths::GetBaseFilename(Png), Saved = FPaths::GetBaseFilename(Scene);
		const FString Kept = Name == Saved ? FString() : FString::Printf(TEXT("；改過的 %s 留著，這次存成 %s"), *Name, *Saved);
		SetStatus(FString::Printf(TEXT("已匯入 %s：角色 %d（OK 卡 %d）、道具 %d（基礎庫 %d）、燈光 %d、相機 %d；%d 項說明見 .import.json%s"),
			*Name, Report.Characters, Report.CharacterCards, Report.Items, Report.CatalogItems, Report.Lights, Report.Cameras, Report.Notes.Num(), *Kept));
		ScanScenes();
		return bOk;
	}
	/** Frames left before the open report shows (objects build over a few frames after an open). */
	int32 ReportPending = 0;

	void RefreshRows()
	{
		Rows.Reset();
		if (!Game.IsValid()) return;
		if (const FOKSceneObject* S = Game->Document->Find(Game->SelectedId); S && S->Kind == EOKSceneObjectKind::Character) LastCharacter = S->Id;
		auto Passes = [this](const FOKSceneObject& O) { return KindFilter < 0 || int32(O.Kind) == KindFilter; };
		if (!Search.IsEmpty() || KindFilter >= 0)
		{
			// Searching or filtering lists every match flat.
			for (const FOKSceneObject& O : Game->Document->Objects)
				if ((Search.IsEmpty() || O.Name.Contains(Search)) && Passes(O)) { TSharedPtr<FRow> R = MakeShared<FRow>(); R->Id = O.Id; R->Depth = 0; Rows.Add(R); }
		}
		else
		{
			TFunction<void(int32, int32)> Walk = [&](int32 Parent, int32 Depth)
			{
				for (int32 Id : Game->Document->Children(Parent))
				{
					TSharedPtr<FRow> R = MakeShared<FRow>(); R->Id = Id; R->Depth = Depth; Rows.Add(R);
					if (!Collapsed.Contains(Id)) Walk(Id, Depth + 1);
				}
			};
			Walk(-1, 0);
		}
		if (List)
		{
			List->RequestListRefresh();
			TGuardValue<bool> Syncing(bSyncingList, true);
			List->ClearSelection();
			for (const TSharedPtr<FRow>& R : Rows) if (Game->IsSelected(R->Id)) List->SetItemSelection(R, true, ESelectInfo::Direct);
		}
		RebuildProperties();
		RebuildGroups();
	}

	/** Tree row (18 high, 12 per level): expander, visibility, kind, the name (double click or F2 renames); dragged onto
	 *  another object it moves under it. */
	TSharedRef<ITableRow> MakeRow(TSharedPtr<FRow> Row, const TSharedRef<STableViewBase>& Owner)
	{
		using namespace OKStudioStyle;
		const int32 Id = Row->Id;
		const bool bParent = Game.IsValid() && Game->Document->Children(Id).Num() > 0;
		const FOKSceneObject* Shown = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
		static const TCHAR* KindIcons[] = { TEXT("folder"), TEXT("chara"), TEXT("frame"), TEXT("light"), TEXT("camera"), TEXT("effect") };
		const FName Icon = KindIcons[Shown ? FMath::Clamp(int32(Shown->Kind), 0, 5) : 0];
		static FInlineEditableTextBlockStyle NameStyle = []
		{
			FInlineEditableTextBlockStyle S = FCoreStyle::Get().GetWidgetStyle<FInlineEditableTextBlockStyle>("InlineEditableTextBlockStyle");
			S.SetEditableTextBoxStyle(TextBoxStyle());
			S.SetTextStyle(FTextBlockStyle(S.TextStyle).SetFont(Font(11.f)).SetColorAndOpacity(FSlateColor(OKStudioStyle::Text())));
			return S;
		}();
		TSharedPtr<SInlineEditableTextBlock> Name;
		TSharedRef<STableRow<TSharedPtr<FRow>>> Out = SNew(STableRow<TSharedPtr<FRow>>, Owner).Style(&RowStyle()).Padding(FMargin(2.f + 12.f * Row->Depth, 0.f, 2.f, 0.f))
			.OnDragDetected_Lambda([this, Id](const FGeometry&, const FPointerEvent&)
			{
				// Drag the selection (or just this row when it is not selected).
				TArray<int32> Ids = Game.IsValid() && Game->IsSelected(Id) ? Game->SelectionRoots() : TArray<int32>{ Id };
				const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
				return FReply::Handled().BeginDragDrop(FOKStudioRowDrag::New(Ids, Ids.Num() > 1 ? FString::Printf(TEXT("%d 個物件"), Ids.Num()) : (O ? O->Name : FString())));
			})
			.OnCanAcceptDrop_Lambda([this, Id](const FDragDropEvent& E, EItemDropZone Zone, TSharedPtr<FRow>) -> TOptional<EItemDropZone>
			{
				TSharedPtr<FOKStudioRowDrag> Op = E.GetOperationAs<FOKStudioRowDrag>();
				if (!Op) return TOptional<EItemDropZone>();
				Op->bOverTarget = true;
				Op->bCanDrop = CanDropOn(Op->Ids, Id);
				// Resting on a closed object for a moment opens it.
				const double Now = FPlatformTime::Seconds();
				if (DragHoverId != Id) { DragHoverId = Id; DragHoverStart = Now; }
				else if (Now - DragHoverStart > 0.45 && Collapsed.Contains(Id)) { Collapsed.Remove(Id); DeferRebuild(); }
				// Near the list's top or bottom edge the list scrolls, so a long tree can be crossed in one drag.
				if (List.IsValid())
				{
					const FGeometry& G = List->GetCachedGeometry();
					const float Y = G.AbsoluteToLocal(E.GetScreenSpacePosition()).Y, H = G.GetLocalSize().Y;
					if (Y < 20.f) List->AddScrollOffset(-0.25f);
					else if (Y > H - 20.f) List->AddScrollOffset(0.25f);
				}
				return Op->bCanDrop ? TOptional<EItemDropZone>(EItemDropZone::OntoItem) : TOptional<EItemDropZone>();
			})
			.OnAcceptDrop_Lambda([this, Id](const FDragDropEvent& E, EItemDropZone, TSharedPtr<FRow>)
			{
				TSharedPtr<FOKStudioRowDrag> Op = E.GetOperationAs<FOKStudioRowDrag>();
				if (!Op || !CanDropOn(Op->Ids, Id)) return FReply::Unhandled();
				DropOn(Op->Ids, Id);
				return FReply::Handled();
			})
			[
				SNew(SBox).HeightOverride(18.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)
					[
						SNew(SBox).WidthOverride(13.f).HeightOverride(13.f)
						[
							bParent
							? StaticCastSharedRef<SWidget>(SNew(SButton).ButtonStyle(&OKStudioStyle::FlatButton()).ContentPadding(0.f).HAlign(HAlign_Center).VAlign(VAlign_Center)
								.OnClicked_Lambda([this, Id] { if (Collapsed.Contains(Id)) Collapsed.Remove(Id); else Collapsed.Add(Id); DeferRebuild(); return FReply::Handled(); })
								[OKStudioStyle::Label(FText::FromString(Collapsed.Contains(Id) ? TEXT("▶") : TEXT("▼")), 9.f, TextSoft())])
							: StaticCastSharedRef<SWidget>(SNew(SSpacer))
						]
					]
					+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(1.f, 0.f, 2.f, 0.f)
					[
						SNew(SCheckBox).Style(&CheckStyle()).ToolTipText(FText::FromString(TEXT("顯示")))
						.IsChecked_Lambda([this, Id] { const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr; return O && O->bVisible ? ECheckBoxState::Checked : ECheckBoxState::Unchecked; })
						.OnCheckStateChanged_Lambda([this, Id](ECheckBoxState S) { if (FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr) { O->bVisible = S == ECheckBoxState::Checked; Changed(); } })
					]
					+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 3.f, 0.f)[SNew(SIcon).Icon(Icon).Size(12.f).Color(TextSoft())]
					+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
					[
						SAssignNew(Name, SInlineEditableTextBlock).Style(&NameStyle)
						.Text_Lambda([this, Id]
						{
							const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
							if (!O) return FText::GetEmpty();
							const bool bError = Game->SceneActor && Game->SceneActor->Errors.Contains(Id);
							return FText::FromString(FString::Printf(TEXT("%s%s%s"), *O->Name, O->AttachBone.IsEmpty() ? TEXT("") : *(TEXT("　@") + O->AttachBone), bError ? TEXT("（未顯示）") : TEXT("")));
						})
						.ToolTipText_Lambda([this, Id] { const FString* E = Game.IsValid() && Game->SceneActor ? Game->SceneActor->Errors.Find(Id) : nullptr; return FText::FromString(E ? *E : FString()); })
						.OnBeginTextEdit_Lambda([this, Id](const FText&) { if (const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr) if (TSharedPtr<SInlineEditableTextBlock> N = RowNames.FindRef(Id).Pin()) N->SetText(FText::FromString(O->Name)); })
						.OnTextCommitted_Lambda([this, Id](const FText& T, ETextCommit::Type Commit)
						{
							// Enter or leaving the field renames; Esc, an empty or unchanged name do not (and add no history step).
							FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
							const FString New = T.ToString().TrimStartAndEnd();
							if (O && Commit != ETextCommit::OnCleared && !New.IsEmpty() && New != O->Name) { O->Name = New; Changed(); }
							DeferRebuild();
						})
					]
					// A locked object cannot be picked in the view; the row says so.
					+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(3.f, 0.f, 2.f, 0.f)
					[
						SNew(SBox).ToolTipText(FText::FromString(TEXT("已鎖定：畫面上點不到")))
						.Visibility_Lambda([this, Id] { const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr; return O && O->bLocked ? EVisibility::Visible : EVisibility::Collapsed; })
						[OKStudioStyle::Label(FText::FromString(TEXT("鎖")), 9.f, TextSoft())]
					]
				]
			];
		RowNames.Add(Id, Name);
		return Out;
	}

	FOKSceneObject* Obj() const { return Game.IsValid() ? Game->Document->Find(Game->SelectedId) : nullptr; }
	void Changed() { if (Game.IsValid()) Game->Document->NotifyChanged(); }

	/** A section heading of the detail window. */
	void Label(const FString& Text)
	{
		TSharedRef<STextBlock> Heading = OKStudioStyle::Label(FText::FromString(Text), 11.f, OKStudioStyle::TextSoft());
		Heading->SetAutoWrapText(true);
		Props->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 1.f)[Heading];
	}
	/** A row: name on the left (40 %), the control on the right. */
	void Row(const FString& Name, const TSharedRef<SWidget>& Control, float NameShare = 0.4f)
	{
		const FString* Help = RowHelp().Find(Name);
		// A long name wraps (the row grows) rather than running under the control.
		TSharedRef<STextBlock> NameText = OKStudioStyle::Label(FText::FromString(Name), 10.f);
		NameText->SetAutoWrapText(true);
		TSharedRef<SHorizontalBox> Line = SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(NameShare).VAlign(VAlign_Center)[NameText]
			+ SHorizontalBox::Slot().FillWidth(1.f - NameShare)[SNew(SBox).HeightOverride(18.f)[Control]];
		if (Help) Line->AddSlot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[HelpIcon(Name, *Help)];
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[Line];
	}
	/** HS2Studio6's "?": the help shows while hovered, a click pins it in the 說明 window (another click unpins). */
	TSharedRef<SWidget> HelpIcon(const FString& Title, const FString& Help)
	{
		return SNew(SBox).ToolTipText(FText::FromString(Help))
			[OKStudioStyle::Button(FText::FromString(TEXT("?")), [this, Title, Help]
			{
				if (IsFloatOpen(TEXT("help")) && PinnedHelp == Help) { CloseFloat(TEXT("help")); return; }
				PinnedHelpTitle = Title; PinnedHelp = Help;
				if (IsFloatOpen(TEXT("help"))) DeferFloat(TEXT("help")); else OpenFloat(TEXT("help"));
			}, 18.f, 18.f, TAttribute<bool>::CreateLambda([this, Help] { return IsFloatOpen(TEXT("help")) && PinnedHelp == Help; }), 10.f, OKStudioStyle::Input())];
	}
	FString PinnedHelpTitle, PinnedHelp;
	/** What the less obvious property rows do (Row adds a "?" for these names). */
	static const TMap<FString, FString>& RowHelp()
	{
		static const TMap<FString, FString> Help = {
			{ TEXT("種類"), TEXT("方向光從一個方向照整個場景；點光從一點照向四周；聚光是錐形；面光是一塊發光的矩形，光線較柔和。") },
			{ TEXT("寬 cm"), TEXT("面光發光矩形的寬度（公分）。") },
			{ TEXT("高 cm"), TEXT("面光發光矩形的高度（公分）。") },
			{ TEXT("範圍 cm"), TEXT("點光、聚光、面光照得到的距離；視窗裡的線框就是這個範圍。") },
			{ TEXT("聚光角"), TEXT("聚光燈錐形的張角（度）。") },
			{ TEXT("作用對象"), TEXT("「角色道具」只照角色與道具，地圖不受這盞燈影響；「地圖」只照地圖，道具不受影響，角色也不拿它當卡通光。") },
			{ TEXT("內錐角"), TEXT("聚光燈中心全亮的角度（度），從這裡到聚光角之間漸暗；預設是聚光角的八成。") },
			{ TEXT("陰影軟硬"), TEXT("0 是銳利的硬陰影，越大陰影邊緣越模糊（點光、聚光放大光源半徑，方向光放大太陽角度）。") },
			{ TEXT("正交寬度 cm"), TEXT("正交相機看得到的橫向寬度（公分），等於正交時的縮放。") },
			{ TEXT("透明度"), TEXT("整個道具的透明度；只有原作可透明的道具有這項。") },
			{ TEXT("描邊寬度"), TEXT("卡通描邊的粗細倍率，0 是不描邊。") },
			{ TEXT("背景圖"), TEXT("填滿畫面放在場景後面的 PNG；可填基礎庫相對路徑（studio/bg/...）或檔案路徑。下方縮圖點一下即套用。") },
			{ TEXT("前景框"), TEXT("蓋在整個畫面上的含透明 PNG；截圖窗的「含前景框」決定截圖要不要拍進去。") },
			{ TEXT("背景色"), TEXT("沒有背景圖時場景後面的純色；預設照原作清成黑色。") },
		};
		return Help;
	}
	/** Number box in the theme: drag to change, click to type. Dragging counts as one undo step. */
	/** Many more steps than the box has pixels (positions, distances): SSpinBox spreads a bounded range over the width, so
	 *  such a field jumps hundreds a pixel. Unbounded with a linear sensitivity it moves one step a pixel; the setter clamps. */
	static bool WideRange(float Min, float Max, float Delta) { return Delta > 0.f && Max - Min > 400.f * Delta; }
	TSharedRef<SWidget> Spin(TFunction<float()> Get, TFunction<void(float)> Set, float Min, float Max, float Delta)
	{
		const bool bWide = WideRange(Min, Max, Delta);
		// U208: Enter leaves the field, or Ctrl+Z went to its text and the scene kept the value.
		return SNew(SOKSpinBox).Style(&OKStudioStyle::SpinStyle()).Font(OKStudioStyle::Font(10.f)).ClearKeyboardFocusOnCommit(true).Delta(Delta).MaxFractionalDigits(3)
			.MinValue(bWide ? TOptional<float>() : TOptional<float>(Min)).MaxValue(bWide ? TOptional<float>() : TOptional<float>(Max)).LinearDeltaSensitivity(bWide ? 1 : 0)
			.Value_Lambda([Get] { return Get(); })
			.OnValueChanged_Lambda([Set, Min, Max](float V) { Set(FMath::Clamp(V, Min, Max)); })
			.OnBeginSliderMovement_Lambda([this] { if (Game.IsValid()) Game->bUserDragging = true; })
			.OnEndSliderMovement_Lambda([this](float) { if (Game.IsValid()) Game->bUserDragging = false; });
	}
	void Float(const FString& Name, TFunction<float(FOKSceneObject&)> Get, TFunction<void(FOKSceneObject&, float)> Set, float Min, float Max, float Delta)
	{
		Row(Name, Spin([this, Get] { FOKSceneObject* O = Obj(); return O ? Get(*O) : 0.f; }, [this, Set, bAll = bRowsToAll](float V) { WriteRow(bAll, [&Set, V](FOKSceneObject& X) { Set(X, V); }); }, Min, Max, Delta));
	}
	TSharedRef<SWidget> CheckBox(const FString& Name, TFunction<bool()> Get, TFunction<void(bool)> Set)
	{
		// The label sits beside the box (inside SCheckBox it keeps its whole width and runs out of narrow windows) and
		// wraps; clicking it toggles as well.
		return SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Top)
			[
				SNew(SCheckBox).Style(&OKStudioStyle::CheckStyle())
				.IsChecked_Lambda([Get] { return Get() ? ECheckBoxState::Checked : ECheckBoxState::Unchecked; })
				.OnCheckStateChanged_Lambda([Set](ECheckBoxState S) { Set(S == ECheckBoxState::Checked); })
			]
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center).Padding(4.f, 0.f, 0.f, 0.f)
			[
				SNew(SButton).ButtonStyle(&OKStudioStyle::FlatButton()).ContentPadding(FMargin(0.f))
				.OnClicked_Lambda([Get, Set] { Set(!Get()); return FReply::Handled(); })
				[SNew(STextBlock).Text(FText::FromString(Name)).Font(OKStudioStyle::Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).AutoWrapText(true)]
			];
	}
	void Check(const FString& Name, TFunction<bool(FOKSceneObject&)> Get, TFunction<void(FOKSceneObject&, bool)> Set)
	{
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
			[CheckBox(Name, [this, Get] { FOKSceneObject* O = Obj(); return O && Get(*O); }, [this, Set](bool B) { if (FOKSceneObject* O = Obj()) { Set(*O, B); Changed(); } })];
	}
	TSharedRef<SWidget> TextBox(TFunction<FString()> Get, TFunction<void(const FString&)> Set, const FString& Hint = FString())
	{
		return SNew(SEditableTextBox).Style(&OKStudioStyle::TextBoxStyle()).HintText(FText::FromString(Hint))
			.Text_Lambda([Get] { return FText::FromString(Get()); })
			.OnTextCommitted_Lambda([Set](const FText& T, ETextCommit::Type) { Set(T.ToString()); });
	}
	void Text(const FString& Name, TFunction<FString(FOKSceneObject&)> Get, TFunction<void(FOKSceneObject&, const FString&)> Set)
	{
		Row(Name, TextBox([this, Get] { FOKSceneObject* O = Obj(); return O ? Get(*O) : FString(); }, [this, Set](const FString& V) { if (FOKSceneObject* O = Obj()) { Set(*O, V); Changed(); RefreshRows(); } }), 0.3f);
	}
	void Cycle(const FString& Name, TFunction<FString(FOKSceneObject&)> Show, TFunction<void(FOKSceneObject&)> Next)
	{
		Row(Name, OKStudioStyle::Button(TAttribute<FText>::CreateLambda([this, Show] { FOKSceneObject* O = Obj(); return FText::FromString(O ? Show(*O) : FString()); }),
			[this, Show, Next, bAll = bRowsToAll]
			{
				FOKSceneObject* O = Obj();
				if (!O) return;
				Next(*O);
				// The others step until they show what this one shows: each stepping on its own would keep them apart.
				if (bAll) EachSelectedCharacter([O, &Show, &Next](FOKSceneObject& X) { for (int32 Step = 0; &X != O && Step < 8 && Show(X) != Show(*O); ++Step) Next(X); });
				Changed();
			}, 0.f, 18.f, false, 10.f, OKStudioStyle::Input()));
	}
	/** A button that changes how many rows the object shows (adds or removes entries): the panel rebuilds after it. */
	void Action(const FString& Name, TFunction<FString(FOKSceneObject&)> Show, TFunction<void(FOKSceneObject&)> Do)
	{
		Row(Name, OKStudioStyle::Button(TAttribute<FText>::CreateLambda([this, Show] { FOKSceneObject* O = Obj(); return FText::FromString(O ? Show(*O) : FString()); }),
			[this, Do] { if (FOKSceneObject* O = Obj()) { Do(*O); Changed(); DeferRebuild(); } }, 0.f, 18.f, false, 10.f));
	}
	/** One choice of several as a row of buttons (the chosen one green). */
	void Choice(const FString& Name, const TArray<FString>& Options, TFunction<int32(FOKSceneObject&)> Get, TFunction<void(FOKSceneObject&, int32)> Set)
	{
		TSharedRef<SHorizontalBox> Box = SNew(SHorizontalBox);
		for (int32 I = 0; I < Options.Num(); ++I)
			Box->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
			[
				OKStudioStyle::Button(FText::FromString(Options[I]), [this, Set, I, bAll = bRowsToAll] { WriteRow(bAll, [&Set, I](FOKSceneObject& X) { Set(X, I); }); }, 0.f, 18.f,
					TAttribute<bool>::CreateLambda([this, Get, I] { FOKSceneObject* O = Obj(); return O && Get(*O) == I; }), 10.f)
			];
		Row(Name, Box, Options.Num() > 3 ? 0.25f : 0.4f);
	}
	/** Choice buttons of a value that is not on the selected object (the scene's). */
	void ChoiceF(const FString& Name, const TArray<FString>& Options, TFunction<int32()> Get, TFunction<void(int32)> Set)
	{
		TSharedRef<SHorizontalBox> Box = SNew(SHorizontalBox);
		for (int32 I = 0; I < Options.Num(); ++I)
			Box->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
				[OKStudioStyle::Button(FText::FromString(Options[I]), [Set, I] { Set(I); }, 0.f, 18.f, TAttribute<bool>::CreateLambda([Get, I] { return Get() == I; }), 10.f)];
		Row(Name, Box, Options.Num() > 3 ? 0.25f : 0.4f);
	}
	TArray<TSharedPtr<int32>> FilterOptions;
	FString PresetName;
	/** A drop-down of named values. */
	TSharedRef<SWidget> Combo(TArray<TSharedPtr<int32>>* Options, TFunction<FString(int32)> Show, TFunction<int32()> Current, TFunction<void(int32)> Pick)
	{
		TSharedRef<SWidget> W = SNew(SComboBox<TSharedPtr<int32>>).ComboBoxStyle(&OKStudioStyle::ComboStyle()).ItemStyle(&OKStudioStyle::RowStyle()).OptionsSource(Options)
			.OnGenerateWidget_Lambda([Show](TSharedPtr<int32> V) { return OKStudioStyle::Label(FText::FromString(Show(*V)), 10.f); })
			.OnSelectionChanged_Lambda([Pick](TSharedPtr<int32> V, ESelectInfo::Type Info) { if (V && Info != ESelectInfo::Direct) Pick(*V); })
			[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([Show, Current] { return FText::FromString(Show(Current())); }), 10.f)];
		ComboHandles.RemoveAll([](const FComboHandle& H) { return !H.Widget.IsValid(); });
		ComboHandles.Add({ W, Options, Show, Current, Pick });
		return W;
	}
	/** Every drop-down built, so the control channel can read and pick it as a click on its list would (the list is a
	 *  popup menu the click walk does not reach). */
	struct FComboHandle
	{
		TWeakPtr<SWidget> Widget;
		TArray<TSharedPtr<int32>>* Options = nullptr;
		TFunction<FString(int32)> Show;
		TFunction<int32()> Current;
		TFunction<void(int32)> Pick;
	};
	TArray<FComboHandle> ComboHandles;
	const FComboHandle* ComboOf(const SWidget* W) const { return ComboHandles.FindByPredicate([W](const FComboHandle& H) { return H.Widget.Pin().Get() == W; }); }
	/** Named pattern lists (TArray of options kept per list; -1 first: "the card's / the animation's"). */
	TMap<FString, TSharedRef<TArray<TSharedPtr<int32>>>> NamedOptions;
	/** The eye / neck look modes offered (HS2Studio6's order); Fixed only when the character carries the saved locals. */
	static TArray<EOKSceneLook> LookModes(bool bFixed)
	{
		TArray<EOKSceneLook> Modes = { EOKSceneLook::Animation, EOKSceneLook::Camera, EOKSceneLook::Front, EOKSceneLook::Away, EOKSceneLook::Point };
		if (bFixed) Modes.Add(EOKSceneLook::Fixed);
		return Modes;
	}
	static FString LookModeName(EOKSceneLook L)
	{
		switch (L)
		{
		case EOKSceneLook::Camera: return TEXT("鏡頭");
		case EOKSceneLook::Front: return TEXT("正面");
		case EOKSceneLook::Away: return TEXT("背離");
		case EOKSceneLook::Point: return TEXT("注視");
		case EOKSceneLook::Fixed: return TEXT("固定");
		default: return TEXT("動畫");
		}
	}
	void Named(const FString& Name, const FString& ListName, int32 Count, TFunction<FString(int32)> Show, TFunction<int32(FOKSceneObject&)> Get, TFunction<void(FOKSceneObject&, int32)> Set)
	{
		if (!NamedOptions.Contains(ListName)) NamedOptions.Add(ListName, MakeShared<TArray<TSharedPtr<int32>>>());
		TArray<TSharedPtr<int32>>& Options = NamedOptions[ListName].Get();
		if (Options.Num() != Count + 1) { Options.Reset(); for (int32 I = -1; I < Count; ++I) Options.Add(MakeShared<int32>(I)); }
		// The status line says what was set (U119: the face is often out of sight).
		const bool bAll = bRowsToAll;
		auto Report = [this, Name, Show, bAll](const FOKSceneObject& O, int32 V) { const int32 N = bAll ? SelectedCharacters() : 1; SetStatus(FString::Printf(TEXT("%s %s：%s"), N > 1 ? *FString::Printf(TEXT("%d 個角色"), N) : *O.Name, *Name, *Show(V))); };
		Row(Name, Combo(&Options, Show, [this, Get] { FOKSceneObject* O = Obj(); return O ? Get(*O) : -1; }, [this, Set, Report, bAll](int32 V) { if (FOKSceneObject* O = Obj()) { Report(*O, V); WriteRow(bAll, [&Set, V](FOKSceneObject& X) { Set(X, V); }); } }));
		// HS2Studio6's pattern pages: previous / next (wrapping, -1 is the card's or animation's own) and "current / total".
		auto Step = [this, Get, Set, Count, Report, bAll](int32 By) { if (FOKSceneObject* O = Obj()) { const int32 V = (Get(*O) + 1 + By + Count + 1) % (Count + 1) - 1; Report(*O, V); WriteRow(bAll, [&Set, V](FOKSceneObject& X) { Set(X, V); }); } };
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.4f)
			+ SHorizontalBox::Slot().FillWidth(0.2f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("◀")), [Step] { Step(-1); }, 0.f, 18.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(0.2f).HAlign(HAlign_Center).VAlign(VAlign_Center)
				[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this, Get, Count] { FOKSceneObject* O = Obj(); const int32 V = O ? Get(*O) : -1;
					return FText::FromString(V < 0 ? FString::Printf(TEXT("— / %d"), Count) : FString::Printf(TEXT("%d / %d"), V + 1, Count)); }), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(0.2f)[OKStudioStyle::Button(FText::FromString(TEXT("▶")), [Step] { Step(1); }, 0.f, 18.f, false, 10.f)]
		];
	}
	/** The detail window's rows for the current page (HS2Studio6: one window per menu entry). */
	void RebuildProperties()
	{
		if (!Props) return;
		// The rows stay where they were scrolled while the page and the selection are the same (U108: picking a bone far
		// down the list rebuilt the rows and showed the top again); another page or object starts at the top.
		const FString ScrollKey = FString::Printf(TEXT("%d|%d|%d|%d"), int32(Page), BonePage, SceneTab, Game.IsValid() ? Game->SelectedId : -1);
		const float KeepScroll = PropsScroll && ScrollKey == PropsScrollKey ? PropsScroll->GetScrollOffset() : 0.f;
		PropsScrollKey = ScrollKey;
		// Set again a frame later: the scroll box clamps the offset to the rows it measured last, fewer while rebuilding.
		ON_SCOPE_EXIT
		{
			if (!PropsScroll) return;
			PropsScroll->SetScrollOffset(KeepScroll);
			if (KeepScroll <= 0.f) return;
			RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([Weak = TWeakPtr<SScrollBox>(PropsScroll), KeepScroll](double, float)
			{
				if (const TSharedPtr<SScrollBox> Box = Weak.Pin()) Box->SetScrollOffset(KeepScroll);
				return EActiveTimerReturnType::Stop;
			}));
		};
		Props->ClearChildren();
		switch (Page)
		{
		case EPage::None: case EPage::Files: case EPage::CharLoader: return;
		case EPage::Scene: SceneSettingsPage(); return;
		case EPage::Mods: ModsPage(); return;
		case EPage::ItemAdd: ItemCatalog(); return;
		case EPage::LightAdd: LightCatalog(); return;
		case EPage::Camera: CameraPage(); return;
		default: break;
		}
		FOKSceneObject* O = Obj();
		if (!O) { Label(TEXT("先選擇一個物件")); return; }
		const bool bCharacter = O->Kind == EOKSceneObjectKind::Character;
		if (Page == EPage::State || Page == EPage::Bones || Page == EPage::Anim)
		{
			if (!bCharacter) { Label(TEXT("先選擇一個角色")); return; }
			if (Page == EPage::State) CharacterState(O);
			else if (Page == EPage::Anim) CharacterAnim(O);
			else CharacterBones(O);
			return;
		}
		Text(TEXT("名稱"), [](FOKSceneObject& X) { return X.Name; }, [](FOKSceneObject& X, const FString& V) { X.Name = V; });
		Check(TEXT("顯示"), [](FOKSceneObject& X) { return X.bVisible; }, [](FOKSceneObject& X, bool V) { X.bVisible = V; });
		if (!O->AttachBone.IsEmpty())
			Action(TEXT("掛點"), [](FOKSceneObject& X) { return X.AttachBone + TEXT("（點一下取消）"); }, [](FOKSceneObject& X) { X.AttachBone.Reset(); });
		switch (O->Kind)
		{
		case EOKSceneObjectKind::Character:
		{
			Label(TEXT("角色"));
			Row(TEXT("卡片"), OKStudioStyle::Button(TAttribute<FText>::CreateLambda([this] { FOKSceneObject* X = Obj(); return FText::FromString(X ? FPaths::GetCleanFilename(X->Character.Card) : FString()); }),
				[this] { OpenFloat(TEXT("cards")); }, 0.f, 18.f, false, 10.f, OKStudioStyle::Input()), 0.3f);
			Choice(TEXT("服裝組"), { TEXT("1"), TEXT("2"), TEXT("3"), TEXT("4"), TEXT("5"), TEXT("6"), TEXT("7") }, [](FOKSceneObject& X) { return X.Character.Outfit; }, [](FOKSceneObject& X, int32 V) { X.Character.Outfit = V; });
			// HairDeck: hair generated from a reference picture (ok-hairdeck) in place of the card's.
			Label(TEXT("髮型生成（HairDeck）"));
			Text(TEXT("參考圖"), [](FOKSceneObject& X) { return X.Character.HairDeckImage; }, [](FOKSceneObject& X, const FString& V) { X.Character.HairDeckImage = V.TrimStartAndEnd().TrimQuotes(); });
			Text(TEXT("頭部框"), [](FOKSceneObject& X) { return X.Character.HairDeckBox; }, [](FOKSceneObject& X, const FString& V) { X.Character.HairDeckBox = V.TrimStartAndEnd(); });
			Action(TEXT("生成"), [this](FOKSceneObject&) { return bHairDeckBusy ? FString(TEXT("生成中…")) : FString(TEXT("用參考圖生成並換上")); }, [this](FOKSceneObject& X) { StartHairDeck(X.Id); });
			Text(TEXT("頭髮檔"), [](FOKSceneObject& X) { return X.Character.HairDeck; }, [](FOKSceneObject& X, const FString& V) { X.Character.HairDeck = V.TrimStartAndEnd().TrimQuotes(); });
			if (!O->Character.HairDeck.IsEmpty())
				Action(TEXT("原本頭髮"), [](FOKSceneObject&) { return FString(TEXT("換回角色卡的頭髮")); }, [](FOKSceneObject& X) { X.Character.HairDeck.Reset(); });
			// U179: this line was only text, and finding the 角色 menu took five clicks.
			{
				TSharedRef<SHorizontalBox> Pages = SNew(SHorizontalBox);
				const TPair<const TCHAR*, const TCHAR*> Links[] = { { TEXT("狀態"), TEXT("page.state") }, { TEXT("骨骼"), TEXT("page.bones") }, { TEXT("動畫"), TEXT("page.anim") },
					{ TEXT("姿勢庫"), TEXT("app.poselibrary") }, { TEXT("語音"), TEXT("app.voice") } };
				for (const TPair<const TCHAR*, const TCHAR*>& Link : Links)
					Pages->AddSlot().FillWidth(1.f).Padding(1.f, 0.f)[OKStudioStyle::Button(FText::FromString(Link.Key), Cmd(Link.Value), 0.f, 20.f, false, 10.f)];
				Row(TEXT("編輯"), Pages, 0.3f);
			}
			break;
		}
		case EOKSceneObjectKind::Item:
			ItemBrowser(*O);
			{
				const FOKStudioCatalogItem* Entry = O->Item.No >= 0 ? FOKStudioCatalog::Get().FindItem(O->Item.Group, O->Item.Category, O->Item.No) : nullptr;
				for (int32 Index = 0; Index < 3; ++Index)
				{
					if (Entry && !Entry->Colors[Index]) continue;
					// Colours are kept as sRGB values (0..1) in the scene; alpha < 0: the model's own colour.
					ColorRow(FString::Printf(TEXT("顏色%d"), Index + 1),
						[Index](FOKSceneObject& X) { return X.Item.Colors.IsValidIndex(Index) ? X.Item.Colors[Index] : FLinearColor(1.f, 1.f, 1.f, -1.f); },
						[Index](FOKSceneObject& X, const FLinearColor& C) { while (X.Item.Colors.Num() <= Index) X.Item.Colors.Add(FLinearColor(1.f, 1.f, 1.f, -1.f)); X.Item.Colors[Index] = C; });
				}
				// Pattern slots the item offers (ItemList 柄): pattern (character list mt_pattern id, 0 none), colour, scale.
				auto Slot = [](FOKSceneObject& X, int32 Index) -> FOKSceneItemPattern& { while (X.Item.Patterns.Num() <= Index) X.Item.Patterns.AddDefaulted(); return X.Item.Patterns[Index]; };
				for (int32 Index = 0; Index < 3; ++Index)
				{
					if (!Entry || !Entry->Patterns[Index]) continue;
					Float(FString::Printf(TEXT("花紋%d（0 無）"), Index + 1), [Index](FOKSceneObject& X) { return X.Item.Patterns.IsValidIndex(Index) ? float(X.Item.Patterns[Index].Pattern) : 0.f; },
						[Index, Slot](FOKSceneObject& X, float V) { Slot(X, Index).Pattern = FMath::Clamp(FMath::RoundToInt(V), 0, 9999); }, 0.f, 400.f, 1.f);
					ColorRow(FString::Printf(TEXT("花紋%d 顏色"), Index + 1),
						[Index](FOKSceneObject& X) { return X.Item.Patterns.IsValidIndex(Index) ? X.Item.Patterns[Index].Color : FLinearColor(100.f / 255.f, 100.f / 255.f, 100.f / 255.f, 1.f); },
						[Index, Slot](FOKSceneObject& X, const FLinearColor& C) { Slot(X, Index).Color = FLinearColor(C.R, C.G, C.B, C.A < 0.f ? 1.f : C.A); });
					Float(FString::Printf(TEXT("花紋%d 縮放"), Index + 1), [Index](FOKSceneObject& X) { return X.Item.Patterns.IsValidIndex(Index) ? float(X.Item.Patterns[Index].Uv.Z) : 1.f; },
						[Index, Slot](FOKSceneObject& X, float V) { FOKSceneItemPattern& P = Slot(X, Index); P.Uv.Z = P.Uv.W = FMath::Max(V, 0.01f); }, 0.01f, 20.f, 0.05f);
				}
				// Studio's item shadow colour, fading (items that offer it) and outline width.
				ColorRow(TEXT("影色"), [](FOKSceneObject& X) { return X.Item.ShadowColor; }, [](FOKSceneObject& X, const FLinearColor& C) { X.Item.ShadowColor = C; });
				if (!Entry || Entry->bAlpha)
					Float(TEXT("透明度"), [](FOKSceneObject& X) { return X.Item.Alpha; }, [](FOKSceneObject& X, float V) { X.Item.Alpha = FMath::Clamp(V, 0.f, 1.f); }, 0.f, 1.f, 0.05f);
				Float(TEXT("描邊寬度"), [](FOKSceneObject& X) { return X.Item.LineWidth; }, [](FOKSceneObject& X, float V) { X.Item.LineWidth = FMath::Max(V, 0.f); }, 0.f, 2.f, 0.05f);
				// Studio's item light cancel, emission and outline colour (-1 / alpha < 0: the model's) and its animation
				// (pattern, start time 0..1, speed) — the clock children hung on its animated points follow.
				ColorRow(TEXT("描邊顏色"), [](FOKSceneObject& X) { return X.Item.LineColor; }, [](FOKSceneObject& X, const FLinearColor& C) { X.Item.LineColor = C; });
				ColorRow(TEXT("發光顏色"), [](FOKSceneObject& X) { return X.Item.EmissionColor; }, [](FOKSceneObject& X, const FLinearColor& C) { X.Item.EmissionColor = C; });
				Float(TEXT("發光強度（-1 原本）"), [](FOKSceneObject& X) { return X.Item.EmissionPower; }, [](FOKSceneObject& X, float V) { X.Item.EmissionPower = V < 0.f ? -1.f : V; }, -1.f, 10.f, 0.05f);
				Float(TEXT("光源取消（-1 原本）"), [](FOKSceneObject& X) { return X.Item.LightCancel; }, [](FOKSceneObject& X, float V) { X.Item.LightCancel = V < 0.f ? -1.f : FMath::Min(V, 1.f); }, -1.f, 1.f, 0.05f);
				Float(TEXT("動作模式"), [](FOKSceneObject& X) { return float(X.Item.AnimePattern); }, [](FOKSceneObject& X, float V) { X.Item.AnimePattern = FMath::Clamp(FMath::RoundToInt(V), 0, 99); }, 0.f, 99.f, 1.f);
				Float(TEXT("動畫起點 0～1"), [](FOKSceneObject& X) { return X.Item.AnimeTime; }, [](FOKSceneObject& X, float V) { X.Item.AnimeTime = FMath::Clamp(V, 0.f, 1.f); }, 0.f, 1.f, 0.01f);
				Float(TEXT("動畫速度"), [](FOKSceneObject& X) { return X.Item.AnimeSpeed; }, [](FOKSceneObject& X, float V) { X.Item.AnimeSpeed = FMath::Max(V, 0.f); }, 0.f, 10.f, 0.05f);
				// Material Editor style edits: material (empty: every material), shader property, and a colour (#RRGGBB or
				// #RRGGBBAA, sRGB) or a number; imported textures, texture scale/offset, shaders and renderer switches are
				// shown and can be deleted. Changing them rebuilds the item.
				Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[OKStudioStyle::Button(FText::FromString(Tip(TEXT("材質編輯器…"), TEXT("app.material"))), Cmd(TEXT("app.material")), 0.f, 20.f)];
				Label(TEXT("材質編輯（材質名空白＝全部；值 #RRGGBB 是顏色，數字是數值）"));
				for (int32 Index = 0; Index < O->Item.MaterialEdits.Num(); ++Index)
				{
					auto Edit = [Index](FOKSceneObject& X) -> FOKSceneMaterialEdit* { return X.Item.MaterialEdits.IsValidIndex(Index) ? &X.Item.MaterialEdits[Index] : nullptr; };
					const FOKSceneMaterialEdit& Shown = O->Item.MaterialEdits[Index];
					if (Shown.Kind != EOKSceneMaterialEditKind::Float && Shown.Kind != EOKSceneMaterialEditKind::Color)
					{
						const FString What = Shown.Kind == EOKSceneMaterialEditKind::Texture ? FString::Printf(TEXT("貼圖 %s（%d 字元）"), *Shown.Property, Shown.Text.Len())
							: Shown.Kind == EOKSceneMaterialEditKind::TextureST ? FString::Printf(TEXT("%s 縮放 %g,%g 位移 %g,%g"), *Shown.Property, Shown.Value.R, Shown.Value.G, Shown.Value.B, Shown.Value.A)
							: Shown.Kind == EOKSceneMaterialEditKind::Shader ? TEXT("shader ") + Shown.Text
							: FString::Printf(TEXT("renderer %s = %g"), *Shown.Property, Shown.Value.R);
						Label(FString::Printf(TEXT("%d %s：%s"), Index + 1, *Shown.Material, *What));
						Action(FString::Printf(TEXT("%d 刪除"), Index + 1), [](FOKSceneObject&) { return FString(TEXT("刪除這筆")); },
							[Index](FOKSceneObject& X) { if (X.Item.MaterialEdits.IsValidIndex(Index)) X.Item.MaterialEdits.RemoveAt(Index); });
						continue;
					}
					Text(FString::Printf(TEXT("%d 材質"), Index + 1), [Edit](FOKSceneObject& X) { const FOKSceneMaterialEdit* E = Edit(X); return E ? E->Material : FString(); },
						[Edit](FOKSceneObject& X, const FString& V) { if (FOKSceneMaterialEdit* E = Edit(X)) E->Material = V.TrimStartAndEnd(); });
					{
						// The property: picked from the item's materials, or typed (advanced).
						if (!MaterialPropertyOptions.Contains(O->Id)) MaterialPropertyOptions.Add(O->Id, MakeShared<TArray<TSharedPtr<FString>>>());
						TArray<TSharedPtr<FString>>& Options = MaterialPropertyOptions[O->Id].Get();
						if (Options.IsEmpty()) for (const FString& P : MaterialProperties(O->Id)) Options.Add(MakeShared<FString>(P));
						Row(FString::Printf(TEXT("%d 屬性"), Index + 1), SNew(SHorizontalBox)
							+ SHorizontalBox::Slot().FillWidth(0.55f)
							[
								SNew(SComboBox<TSharedPtr<FString>>).ComboBoxStyle(&OKStudioStyle::ComboStyle()).ItemStyle(&OKStudioStyle::RowStyle()).OptionsSource(&Options)
								.OnGenerateWidget_Lambda([](TSharedPtr<FString> P) { return OKStudioStyle::Label(FText::FromString(*P), 10.f); })
								.OnSelectionChanged_Lambda([this, Edit](TSharedPtr<FString> P, ESelectInfo::Type Info)
								{
									if (!P || Info == ESelectInfo::Direct) return;
									FOKSceneObject* X = Obj();
									FOKSceneMaterialEdit* E = X ? Edit(*X) : nullptr;
									if (!E) return;
									// "_Color (color)" -> the property and the value type.
									FString Name = *P, Kind;
									P->Split(TEXT(" "), &Name, &Kind);
									E->Property = Name;
									if (Kind.Contains(TEXT("color"))) E->Kind = EOKSceneMaterialEditKind::Color; else if (Kind.Contains(TEXT("float"))) E->Kind = EOKSceneMaterialEditKind::Float;
									Changed(); DeferRebuild();
								})
								[OKStudioStyle::Label(FText::FromString(TEXT("選擇…")), 10.f)]
							]
							+ SHorizontalBox::Slot().FillWidth(0.45f).Padding(2.f, 0.f, 0.f, 0.f)
							[TextBox([this, Edit] { FOKSceneObject* X = Obj(); const FOKSceneMaterialEdit* E = X ? Edit(*X) : nullptr; return E ? E->Property : FString(); },
								[this, Edit](const FString& V) { if (FOKSceneObject* X = Obj()) if (FOKSceneMaterialEdit* E = Edit(*X)) { E->Property = V.TrimStartAndEnd(); Changed(); } })], 0.3f);
					}
					if (Shown.Kind == EOKSceneMaterialEditKind::Color)
						ColorRow(FString::Printf(TEXT("%d 顏色"), Index + 1), [Edit](FOKSceneObject& X) { const FOKSceneMaterialEdit* E = Edit(X); return E ? E->Value : FLinearColor::White; },
							[Edit](FOKSceneObject& X, const FLinearColor& C) { if (FOKSceneMaterialEdit* E = Edit(X)) E->Value = C.A < 0.f ? FLinearColor(C.R, C.G, C.B, 1.f) : C; });
					else
						Float(FString::Printf(TEXT("%d 數值"), Index + 1), [Edit](FOKSceneObject& X) { const FOKSceneMaterialEdit* E = Edit(X); return E ? E->Value.R : 0.f; },
							[Edit](FOKSceneObject& X, float V) { if (FOKSceneMaterialEdit* E = Edit(X)) E->Value.R = V; }, -100.f, 100.f, 0.01f);
					Text(FString::Printf(TEXT("%d 值"), Index + 1),
						[Edit](FOKSceneObject& X)
						{
							const FOKSceneMaterialEdit* E = Edit(X);
							if (!E) return FString();
							return E->Kind == EOKSceneMaterialEditKind::Color ? TEXT("#") + E->Value.ToFColor(false).ToHex() : FString::SanitizeFloat(E->Value.R);
						},
						[Edit](FOKSceneObject& X, const FString& V)
						{
							FOKSceneMaterialEdit* E = Edit(X);
							if (!E) return;
							FString S = V.TrimStartAndEnd();
							if (S.RemoveFromStart(TEXT("#")) && (S.Len() == 6 || S.Len() == 8))
							{
								const FColor C = FColor::FromHex(S.Len() == 6 ? S + TEXT("FF") : S);
								E->Kind = EOKSceneMaterialEditKind::Color;
								E->Value = FLinearColor(C.R / 255.f, C.G / 255.f, C.B / 255.f, C.A / 255.f);
							}
							else if (S.IsNumeric()) { E->Kind = EOKSceneMaterialEditKind::Float; E->Value = FLinearColor(FCString::Atof(*S), 0.f, 0.f, 0.f); }
						});
					Action(FString::Printf(TEXT("%d 刪除"), Index + 1), [](FOKSceneObject&) { return FString(TEXT("刪除這筆")); },
						[Index](FOKSceneObject& X) { if (X.Item.MaterialEdits.IsValidIndex(Index)) X.Item.MaterialEdits.RemoveAt(Index); });
				}
				Action(TEXT("材質編輯"), [](FOKSceneObject& X) { return FString::Printf(TEXT("新增（目前 %d 筆）"), X.Item.MaterialEdits.Num()); },
					[](FOKSceneObject& X) { FOKSceneMaterialEdit E; E.Property = TEXT("_Color"); E.Kind = EOKSceneMaterialEditKind::Color; X.Item.MaterialEdits.Add(E); });
			}
			ItemFkProperties(*O);
			Label(TEXT("或直接指定基礎庫模型"));
			Text(TEXT("模型 id"), [](FOKSceneObject& X) { return X.Item.Model; }, [](FOKSceneObject& X, const FString& V) { X.Item.Model = V.TrimStartAndEnd(); X.Item.No = -1; });
			Text(TEXT("prefab"), [](FOKSceneObject& X) { return X.Item.Prefab; }, [](FOKSceneObject& X, const FString& V) { X.Item.Prefab = V.TrimStartAndEnd(); X.Item.No = -1; });
			break;
		case EOKSceneObjectKind::Model:
			// U277: an outside FBX; another file rebuilds it, its materials are edited in the material editor.
			Label(TEXT("外部模型（FBX）"));
			Text(TEXT("檔案"), [](FOKSceneObject& X) { return X.Model.File; }, [](FOKSceneObject& X, const FString& V) { X.Model.File = FPaths::ConvertRelativePathToFull(V.TrimStartAndEnd().TrimQuotes()); });
			Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[OKStudioStyle::Button(FText::FromString(Tip(TEXT("材質編輯器…"), TEXT("app.material"))), Cmd(TEXT("app.material")), 0.f, 20.f)];
			break;
		case EOKSceneObjectKind::Effect:
		{
			Label(TEXT("特效（Niagara）"));
			auto EffectName = [](const FString& Id) { const FOKStudioEffect* E = FOKStudioCatalog::Get().FindEffect(Id); return E ? E->Category + TEXT("／") + E->Name : Id; };
			Row(TEXT("特效"), OKStudioStyle::Button(TAttribute<FText>::CreateLambda([this, EffectName] { FOKSceneObject* X = Obj(); return FText::FromString(X ? EffectName(X->Effect.Effect) : FString()); }),
				[this] { OpenFloat(TEXT("effects")); }, 0.f, 18.f, false, 10.f, OKStudioStyle::Input()), 0.3f);
			Float(TEXT("速度"), [](FOKSceneObject& X) { return X.Effect.Speed; }, [](FOKSceneObject& X, float V) { X.Effect.Speed = V; }, 0.f, 10.f, 0.05f);
			Float(TEXT("強度"), [](FOKSceneObject& X) { return X.Effect.Intensity; }, [](FOKSceneObject& X, float V) { X.Effect.Intensity = V; }, 0.f, 20.f, 0.05f);
			ColorRow(TEXT("顏色"), [](FOKSceneObject& X) { return X.Effect.Color; }, [](FOKSceneObject& X, const FLinearColor& C) { X.Effect.Color = C; });
			break;
		}
		case EOKSceneObjectKind::Light:
			Label(TEXT("燈光"));
			// On/off is the object's visibility (the tree's eye): a switched-off light lights nothing, characters included.
			Check(TEXT("開啟"), [](FOKSceneObject& X) { return X.bVisible; }, [](FOKSceneObject& X, bool V) { X.bVisible = V; });
			Choice(TEXT("種類"), { TEXT("方向光"), TEXT("點光"), TEXT("聚光"), TEXT("面光") }, [](FOKSceneObject& X) { return int32(X.Light.Type); }, [](FOKSceneObject& X, int32 V) { X.Light.Type = EOKSceneLightType(V); });
			Float(TEXT("強度"), [](FOKSceneObject& X) { return X.Light.Intensity; }, [](FOKSceneObject& X, float V) { X.Light.Intensity = V; }, 0.f, 200.f, 0.5f);
			if (O->Light.Type != EOKSceneLightType::Directional)
				Float(TEXT("範圍 cm"), [](FOKSceneObject& X) { return X.Light.Range; }, [](FOKSceneObject& X, float V) { X.Light.Range = V; }, 1.f, 10000.f, 10.f);
			if (O->Light.Type == EOKSceneLightType::Spot)
			{
				Float(TEXT("聚光角"), [](FOKSceneObject& X) { return X.Light.SpotAngle; }, [](FOKSceneObject& X, float V) { X.Light.SpotAngle = V; }, 1.f, 80.f, 1.f);
				Float(TEXT("內錐角"), [](FOKSceneObject& X) { return X.Light.InnerConeAngle(); }, [](FOKSceneObject& X, float V) { X.Light.SpotInnerAngle = FMath::Clamp(V, 0.f, X.Light.SpotAngle); }, 0.f, 80.f, 1.f);
			}
			if (O->Light.Type == EOKSceneLightType::Area)
			{
				Float(TEXT("寬 cm"), [](FOKSceneObject& X) { return X.Light.AreaWidth; }, [](FOKSceneObject& X, float V) { X.Light.AreaWidth = FMath::Max(V, 1.f); }, 1.f, 2000.f, 1.f);
				Float(TEXT("高 cm"), [](FOKSceneObject& X) { return X.Light.AreaHeight; }, [](FOKSceneObject& X, float V) { X.Light.AreaHeight = FMath::Max(V, 1.f); }, 1.f, 2000.f, 1.f);
			}
			ColorRow(TEXT("顏色"), [](FOKSceneObject& X) { return X.Light.Color; }, [](FOKSceneObject& X, const FLinearColor& C) { X.Light.Color = FLinearColor(C.R, C.G, C.B, 1.f); });
			Check(TEXT("陰影"), [](FOKSceneObject& X) { return X.Light.bShadows; }, [](FOKSceneObject& X, bool V) { X.Light.bShadows = V; });
			if (O->Light.bShadows && O->Light.Type != EOKSceneLightType::Area)
				Float(TEXT("陰影軟硬"), [](FOKSceneObject& X) { return X.Light.ShadowSoftness; }, [](FOKSceneObject& X, float V) { X.Light.ShadowSoftness = FMath::Clamp(V, 0.f, 1.f); }, 0.f, 1.f, 0.05f);
			Choice(TEXT("作用對象"), { TEXT("全部"), TEXT("角色道具"), TEXT("地圖") }, [](FOKSceneObject& X) { return X.Light.bMapOnly ? 2 : X.Light.bCharactersOnly ? 1 : 0; },
				[](FOKSceneObject& X, int32 V) { X.Light.bCharactersOnly = V == 1; X.Light.bMapOnly = V == 2; });
			break;
		case EOKSceneObjectKind::Camera:
			Label(TEXT("相機"));
			Float(TEXT("視角"), [](FOKSceneObject& X) { return X.Camera.Fov; }, [](FOKSceneObject& X, float V) { X.Camera.Fov = V; }, 5.f, 170.f, 1.f);
			Float(TEXT("近面 cm（0 預設）"), [](FOKSceneObject& X) { return X.Camera.Near; }, [](FOKSceneObject& X, float V) { X.Camera.Near = FMath::Max(V, 0.f); }, 0.f, 500.f, 0.5f);
			Float(TEXT("遠面 cm（0 無）"), [](FOKSceneObject& X) { return X.Camera.Far; }, [](FOKSceneObject& X, float V) { X.Camera.Far = FMath::Max(V, 0.f); }, 0.f, 1000000.f, 100.f);
			Check(TEXT("正交"), [](FOKSceneObject& X) { return X.Camera.bOrtho; }, [](FOKSceneObject& X, bool V) { X.Camera.bOrtho = V; });
			Float(TEXT("正交寬度 cm"), [](FOKSceneObject& X) { return X.Camera.OrthoWidth; }, [](FOKSceneObject& X, float V) { X.Camera.OrthoWidth = FMath::Max(V, 1.f); }, 1.f, 100000.f, 5.f);
			Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("用此相機")), Cmd(TEXT("camera.use")), 0.f, 20.f, false, 10.f)]
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("目前視角存入")), Cmd(TEXT("camera.store")), 0.f, 20.f, false, 10.f)]
			];
			break;
		default:
			break;
		}
	}

	/** 狀態: card, outfit, clothes, fluids, accessories. */
	void CharacterState(FOKSceneObject* O)
	{
			MultiNote(TEXT("同時改 {n} 個角色：服裝、風格、狀態。卡片與飾品每張卡不同，只改 {who}。"));
			bRowsToAll = true; // the card row below is a button of its own
			Label(TEXT("角色"));
			Row(TEXT("卡片"), OKStudioStyle::Button(TAttribute<FText>::CreateLambda([this] { FOKSceneObject* X = Obj(); return FText::FromString(X ? FPaths::GetCleanFilename(X->Character.Card) : FString()); }),
				[this] { OpenFloat(TEXT("cards")); }, 0.f, 18.f, false, 10.f, OKStudioStyle::Input()), 0.3f);
			Choice(TEXT("服裝組"), { TEXT("1"), TEXT("2"), TEXT("3"), TEXT("4"), TEXT("5"), TEXT("6"), TEXT("7") }, [](FOKSceneObject& X) { return X.Character.Outfit; }, [](FOKSceneObject& X, int32 V) { X.Character.Outfit = V; });
			Label(TEXT("風格（-1 寫實、1 Q 版）"));
			// Moving one leaves the other where it shows: a face still following the body stops following it here.
			Float(TEXT("身體"), [](FOKSceneObject& X) { return X.Character.Style; }, [](FOKSceneObject& X, float V) { X.Character.FaceStyle = X.Character.ShownFaceStyle(); X.Character.Style = FMath::Clamp(V, -1.f, 1.f); }, -1.f, 1.f, 0.05f);
			Float(TEXT("臉"), [](FOKSceneObject& X) { return X.Character.ShownFaceStyle(); }, [](FOKSceneObject& X, float V) { X.Character.FaceStyle = FMath::Clamp(V, -1.f, 1.f); }, -1.f, 1.f, 0.05f);
			{
				auto Style = [this](float V) { return [this, V] { WriteRow(true, [V](FOKSceneObject& X) { X.Character.Style = V; X.Character.FaceStyle = V; }); }; };
				Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("寫實")), Style(-1.f), 0.f, 18.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("照卡片")), Style(0.f), 0.f, 18.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f)[OKStudioStyle::Button(FText::FromString(TEXT("Q 版")), Style(1.f), 0.f, 18.f, false, 10.f)]
				];
			}
		Label(TEXT("服裝狀態"));
			{
				// HS2Studio6's one-click 全穿 / 半脫 / 全裸: every part to the game's state 0, 1 or 3.
				auto All = [this](uint8 State) { return [this, State] { WriteRow(true, [State](FOKSceneObject& X) { X.Character.ClothesStates.Init(State, 9); }); DeferRebuild(); }; };
				Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("全穿")), All(0), 0.f, 18.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("半脫")), All(1), 0.f, 18.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f)[OKStudioStyle::Button(FText::FromString(TEXT("全裸")), All(3), 0.f, 18.f, false, 10.f)]
				];
			}
			for (int32 Part = 0; Part < 9; ++Part)
			{
				// 穿 / 半脫 / 脫 are the game's states 0, 1, 3.
				Choice(OKStudioPanelText::ClothesPart(Part), { TEXT("穿"), TEXT("半脫"), TEXT("脫") },
					[Part](FOKSceneObject& X) { const uint8 S = X.Character.ClothesStates.IsValidIndex(Part) ? X.Character.ClothesStates[Part] : 0; return S == 0 ? 0 : (S == 1 ? 1 : 2); },
					[Part](FOKSceneObject& X, int32 V) { X.Character.ClothesStates.SetNumZeroed(9); X.Character.ClothesStates[Part] = V == 0 ? 0 : (V == 1 ? 1 : 3); });
			}
			Label(TEXT("狀態（-1 照卡片；改了會重建角色）"));
			Float(TEXT("淚"), [](FOKSceneObject& X) { return float(X.Character.TearsLevel); }, [](FOKSceneObject& X, float V) { X.Character.TearsLevel = FMath::Clamp(FMath::RoundToInt(V), -1, 3); }, -1.f, 3.f, 1.f);
			Float(TEXT("臉紅"), [](FOKSceneObject& X) { return X.Character.Blush; }, [](FOKSceneObject& X, float V) { X.Character.Blush = V < 0.f ? -1.f : FMath::Min(V, 1.f); }, -1.f, 1.f, 0.05f);
			Float(TEXT("肌膚光澤"), [](FOKSceneObject& X) { return X.Character.SkinGloss; }, [](FOKSceneObject& X, float V) { X.Character.SkinGloss = V < 0.f ? -1.f : FMath::Min(V, 1.f); }, -1.f, 1.f, 0.05f);
			Float(TEXT("乳首"), [](FOKSceneObject& X) { return X.Character.NipStand; }, [](FOKSceneObject& X, float V) { X.Character.NipStand = V < 0.f ? -1.f : FMath::Min(V, 1.f); }, -1.f, 1.f, 0.05f);
			{
				static const TCHAR* FluidParts[5] = { TEXT("汁：臉"), TEXT("汁：胸前"), TEXT("汁：胸後"), TEXT("汁：下身前"), TEXT("汁：下身後") };
				for (int32 Part = 0; Part < 5; ++Part)
					Cycle(FluidParts[Part], [Part](FOKSceneObject& X) { return X.Character.Fluids.IsValidIndex(Part) ? FString::FromInt(X.Character.Fluids[Part]) : FString(TEXT("照卡片")); },
						[Part](FOKSceneObject& X) { if (X.Character.Fluids.Num() != 5) { X.Character.Fluids.Init(0, 5); return; } X.Character.Fluids[Part] = (X.Character.Fluids[Part] + 1) % 3; });
			}
			bRowsToAll = false;
			Cycle(TEXT("飾品"), [](FOKSceneObject& X)
				{
					if (X.Character.AccessoriesShown.Num() != 21) return FString(TEXT("照卡片"));
					int32 Shown = 0; for (int32 I = 0; I < 20; ++I) Shown += X.Character.AccessoriesShown[I] ? 1 : 0;
					return FString::Printf(TEXT("顯示 %d／20"), Shown);
				},
				[](FOKSceneObject& X) { if (X.Character.AccessoriesShown.Num() != 21) X.Character.AccessoriesShown.Init(0, 21); else X.Character.AccessoriesShown.Reset(); });
			bRowsToAll = true;
			Cycle(TEXT("隱形身體"), [](FOKSceneObject& X) { return FString(X.Character.InvisibleBody < 0 ? TEXT("照卡片") : X.Character.InvisibleBody ? TEXT("只顯示衣服與飾品") : TEXT("顯示")); },
				[](FOKSceneObject& X) { X.Character.InvisibleBody = X.Character.InvisibleBody < 0 ? 1 : X.Character.InvisibleBody == 1 ? 0 : -1; });
			bRowsToAll = false;
			if (O->Character.AccessoriesShown.Num() == 21)
				for (int32 Slot = 0; Slot < 21; ++Slot)
					Check(Slot < 20 ? FString::Printf(TEXT("飾品 %d"), Slot + 1) : FString(TEXT("擴充飾品（MoreAccessories）")), [Slot](FOKSceneObject& X) { return X.Character.AccessoriesShown.IsValidIndex(Slot) && X.Character.AccessoriesShown[Slot] != 0; },
						[Slot](FOKSceneObject& X, bool bOn) { if (X.Character.AccessoriesShown.IsValidIndex(Slot)) X.Character.AccessoriesShown[Slot] = bOn ? 1 : 0; });
			CharacterAccessoryEdits(O);
		ModRows(EOKStudioModPanel::CurrentState, O->Id);
	}

	/** The selected characters: what the 動畫 page does goes to all of them (U192). */
	int32 SelectedCharacters() const
	{
		int32 N = 0;
		if (Game.IsValid()) for (int32 Id : Game->Selection) { const FOKSceneObject* O = Game->Document->Find(Id); N += O && O->Kind == EOKSceneObjectKind::Character; }
		return N;
	}
	void EachSelectedCharacter(TFunctionRef<void(FOKSceneObject&)> Do)
	{
		for (int32 Id : Game->Selection) if (FOKSceneObject* O = Game->Document->Find(Id)) if (O->Kind == EOKSceneObjectKind::Character) Do(*O);
	}
	/** While on, the rows being built write to every selected character (U203), not only the primary one. */
	bool bRowsToAll = false;
	void WriteRow(bool bAll, TFunctionRef<void(FOKSceneObject&)> Do)
	{
		FOKSceneObject* O = Obj();
		if (!O) return;
		if (bAll) EachSelectedCharacter(Do); else Do(*O);
		Changed();
	}
	/** What a page does with several characters selected, shown only then ({n} their number, {who} the primary one). */
	void MultiNote(const FString& Format, bool bKeepPlace = false)
	{
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f, 0.f, 3.f)
		[
			SNew(STextBlock).Font(OKStudioStyle::Font(10.f)).ColorAndOpacity(FLinearColor::Yellow).AutoWrapText(true)
			.Text_Lambda([this, Format] { const FOKSceneObject* O = Obj(); return FText::FromString(Format.Replace(TEXT("{n}"), *FString::FromInt(SelectedCharacters())).Replace(TEXT("{who}"), O ? *O->Name : TEXT(""))); })
			.Visibility_Lambda([this, bKeepPlace] { return SelectedCharacters() > 1 ? EVisibility::Visible : bKeepPlace ? EVisibility::Hidden : EVisibility::Collapsed; })
		];
	}
	// ---------------------------------------------------------------- 飾品的外觀編輯（E2a）
	/** 這個專案讀遊戲安裝的規矩：`OK_GAME_ROOT`，否則 ini 的 `KKGameRoot`，而且那底下真的要有 `mods`。
	 *
	 *  同一條規矩在 OKStudio 裡已經有兩份，**而兩份已經不一樣**：`OKStudioImport.cpp:284-289`（環境變數
	 *  ＋ ini ＋ `mods` 檢查）與 `OKSceneActor.cpp:3785-3787`（只讀 ini、不檢查 `mods`、不看環境變數）
	 *  ⇒ 把它們併成一支會改到 shader states 那條路的行為（多一個 `mods` 條件），那是自己一刀。
	 *  這裡只把新的那個讀接上，不動那兩處；而這一支照的是前者（較嚴的那一份）。 */
	static FString AppearanceGameRoot()
	{
		FString Root = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_GAME_ROOT"));
		if (Root.IsEmpty() && GConfig)
		{
			FString Configured;
			if (GConfig->GetString(TEXT("/Script/KKSideloader.KKGameRoot"), TEXT("Root"), Configured, GGameIni)
				&& !Configured.IsEmpty() && FPaths::DirectoryExists(Configured / TEXT("mods"))) Root = Configured;
		}
		return Root;
	}
	/** 場景存的卡片路徑可以是相對專案的，而每一個消費者都自己解析它（`OKSceneActor.cpp:240` 的
	 *  `CardPath`，那是檔案內的靜態、這裡拿不到；面板自己也已經這樣寫過兩次，:2578 與 :3817）。
	 *
	 *  2026-12-08：這一頁第一次按下去就失敗，訊息是「系統找不到指定的路徑。(os error 3)」—— 兩道守門
	 *  （純函數 ＋ 源碼掃描）全綠，而它們按構造都碰不到輸入的那一跳。 */
	static FString AppearanceCardPath(const FString& Card)
	{
		return FPaths::IsRelative(Card) ? FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / Card) : Card;
	}
	TMap<FString, TSharedPtr<FJsonObject>> AccRows;   // 可編輯欄位：key → 那一列（kind／min／max／decimals／value）
	TArray<TSharedPtr<FJsonObject>> AccParents;       // 掛點清單（ok-extract 的 data/editor_accessory_parents.json）
	FString AccRowsFor;                               // 這一份是誰的：`<卡>|<服裝>`（身分是卡＋服裝，不是物件指標）
	FString AccReadNote;                              // 那一趟自己報的列數與秒數，印在頁面上
	bool bAccBusy = false;
	TMap<FString, TSharedPtr<FJsonValue>> AccStaged;  // 暫存的 edits：key → value
	int32 AccSlot = 0;
	TArray<TSharedPtr<int32>> AccSlotOptions, AccParentOptions;
	// 換件（E2c-b）：分類與這一頁的素材都來自 `accessory_items`，所以這裡**不留第二份清單**
	TArray<TSharedPtr<FJsonObject>> AccCategories;    // 那十個分類：id／label_id／label（ok-extract 的那一份）
	TArray<TSharedPtr<FJsonObject>> AccPickItems;     // 這一頁的素材（key／id／name／guid／parent／hide_hair）
	TArray<TSharedPtr<int32>> AccCategoryOptions, AccPickOptions;
	TMap<int32, TSharedPtr<FJsonObject>> AccChangeStaged; // 暫存的換件：槽 → 那一筆 `accessory_change`
	// 複製／轉移（§Q）：目的槽 → 那一筆 `accessory_transfer`／`accessory_copy`。槽的清單和上面的「槽」同一份
	// （卡片報回來幾個就是幾個，額外飾品槽本來就在裡面），套數來自 `properties` 報告的 `outfits`。
	TMap<int32, TSharedPtr<FJsonObject>> AccMoveStaged;
	TArray<TSharedPtr<int32>> AccMoveFromOptions, AccMoveOutfitOptions;
	int32 AccMoveFrom = 0, AccMoveOutfit = 0, AccOutfits = 1;
	int32 AccPickCategory = 121, AccPickPage = 0, AccPickTotal = 0, AccPickAt = 0;
	FString AccPickNote;                              // 那一趟自己報的件數、頁與秒數
	bool bAccPickBusy = false;
	static FString AccKey(int32 Slot, const FString& Tail) { return FString::Printf(TEXT("accessory.parts.%d.%s"), Slot, *Tail); }
	/** 這一列現在的值：暫存的優先，否則卡片讀回來的那一個（和 `appearance.rs` 的「staged row wins」同一條）。 */
	TSharedPtr<FJsonValue> AccValue(const FString& Key) const
	{
		if (const TSharedPtr<FJsonValue>* Staged = AccStaged.Find(Key)) return *Staged;
		if (const TSharedPtr<FJsonObject>* Row = AccRows.Find(Key)) return (*Row)->Values.FindRef(TEXT("value"));
		return nullptr;
	}
	double AccNumber(const FString& Key, double Fallback = 0.0) const
	{
		const TSharedPtr<FJsonValue> V = AccValue(Key);
		double Out = Fallback;
		return V.IsValid() && V->TryGetNumber(Out) ? Out : Fallback;
	}
	/** 讀這個角色飾品的可編輯欄位。
	 *
	 *  **用 `properties`，而且件（type／id）不在裡面**：那是外觀挑選器，送進 `edits` 會被逐字拒絕
	 *  （`找不到可編輯欄位`；2026-12-08 兩臂量過：`accessory.parts.3.type` EXIT=1、無產出檔／正控
	 *  `accessory.parts.3.parentKey` EXIT=0、78,637,007 bytes）⇒ 換件是 E2b，而它缺的不是遊戲目錄，
	 *  是一個 op（計畫 §E.2a）。
	 *
	 *  **沒有遊戲目錄也讀得到**：同一個請求配 `X:/NoGameHere` 的列數與真 root 逐字相同
	 *  （6134 列／accessory 1887 ＝ parentKey 51 ＋ hideCategory 51 ＋ noShake 51 ＋ addMove 918 ＋ color 816）。
	 *  少的只有 `model.accessories.<槽>`（`parent_editable`／`use_color`／`available`）⇒ 那時這一頁說不出
	 *  哪幾個槽有東西，也會給出一個原作鉤住的掛點與一個那個模型不用的第 4 個顏色 —— 寫在頁面上的限制。
	 *  成本（CLI，每趟一個新行程）：真 root 冷 18.956 秒／暖 7.295、6.977 秒，空 root 0.400 秒
	 *  ⇒ 多的那 ~6.6 秒是 `model_flags::annotate`；**行程內它是不是只付一次沒有人量過**，所以把這一趟
	 *  真的花了多久印出來，不要用估的。
	 *
	 *  **那個秒數要自己量，不可以讀報告的 `elapsed_seconds`**：那個欄位是 CLI 的 `main` 加上去的
	 *  （`bin/ok-appearance.rs:28-29`），`appearance::request` 自己不寫 ⇒ 走 FFI 這條路它**根本不存在**
	 *  ⇒ `TryGetNumberField` 留下 0，而頁面會印出一個看起來是讀數的「0.0 秒」（2026-12-08 量到）。 */
	void ReadAccessoryRows(int32 Id, const FString& Card, int32 Outfit)
	{
		if (bAccBusy || Card.IsEmpty()) return;
		const FString Dir = FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("OKStudio/AppearanceWork"));
		IFileManager::Get().MakeDirectory(*Dir, true);
		const FString Stem = Dir / FString::Printf(TEXT("props-%d"), Id);
		const TSharedRef<FJsonObject> R = MakeShared<FJsonObject>();
		R->SetStringField(TEXT("action"), TEXT("properties"));
		R->SetStringField(TEXT("card"), AppearanceCardPath(Card));
		R->SetNumberField(TEXT("outfit"), Outfit);
		R->SetBoolField(TEXT("raw_card"), true);
		R->SetStringField(TEXT("cache"), Dir / TEXT("cache"));
		FString Json;
		FJsonSerializer::Serialize(R, TJsonWriterFactory<>::Create(&Json));
		// ForceUTF8WithoutBOM: ok-extract reads this with serde_json, and SaveStringToFile would otherwise pick
		// UTF-16 for any request carrying a non-ASCII name (see OKSceneActor.cpp and ERROR_LOG 2026-12-11).
		if (!FFileHelper::SaveStringToFile(Json, *(Stem + TEXT(".json")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)) { SetStatus(TEXT("外觀請求寫不出來：") + Stem); return; }
		bAccBusy = true;
		AccReadNote.Reset();
		SetStatus(TEXT("讀飾品的可編輯欄位中…"));
		const FString Who = Card + TEXT("|") + FString::FromInt(Outfit);
		const FString Root = AppearanceGameRoot();
		TWeakPtr<SOKStudioPanel> Weak = StaticCastSharedRef<SOKStudioPanel>(AsShared());
		Async(EAsyncExecution::Thread, [Weak, Stem, Who, Root]
		{
			FString Error, Report;
			const double Began = FPlatformTime::Seconds();
			const bool bOk = FOkSession::AppearanceRequest(Root, Stem + TEXT(".json"), Stem + TEXT(".report.json"), Error);
			const double Took = FPlatformTime::Seconds() - Began;
			FFileHelper::LoadFileToString(Report, *(Stem + TEXT(".report.json")));
			AsyncTask(ENamedThreads::GameThread, [Weak, Who, Root, bOk, Error, Report, Took]
			{
				const TSharedPtr<SOKStudioPanel> Self = Weak.Pin();
				if (!Self) return;
				Self->bAccBusy = false;
				TSharedPtr<FJsonObject> Data;
				if (!bOk || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Report), Data) || !Data)
				{ Self->SetStatus(TEXT("讀飾品欄位失敗：") + Error + TEXT(" ") + Report.Left(300)); return; }
				Self->AccRows.Reset();
				Self->AccParents.Reset();
				Self->AccStaged.Reset();
				const TArray<TSharedPtr<FJsonValue>>* Rows = nullptr;
				if (Data->TryGetArrayField(TEXT("properties"), Rows) && Rows)
					for (const TSharedPtr<FJsonValue>& V : *Rows)
					{
						const TSharedPtr<FJsonObject>* Row = nullptr;
						FString Key;
						if (V.IsValid() && V->TryGetObject(Row) && Row && (*Row)->TryGetStringField(TEXT("key"), Key)
							&& Key.StartsWith(TEXT("accessory.parts."))) Self->AccRows.Add(Key, *Row);
					}
				const TArray<TSharedPtr<FJsonValue>>* Parents = nullptr;
				if (Data->TryGetArrayField(TEXT("parents"), Parents) && Parents)
					for (const TSharedPtr<FJsonValue>& V : *Parents)
					{ const TSharedPtr<FJsonObject>* P = nullptr; if (V.IsValid() && V->TryGetObject(P) && P) Self->AccParents.Add(*P); }
				Self->AccRowsFor = Self->AccRows.IsEmpty() ? FString() : Who;
				// 套數是卡片自己的（`appearance.rs` 的 `properties` 報告帶 `outfits`，`coordinate_ops::count`）：
				// 複製那一列要用它列「從第幾套」。報告沒有這個欄位（舊的 ok-extract）就當一套，那一列自己不出現。
				double Outfits = 1;
				Self->AccOutfits = Data->TryGetNumberField(TEXT("outfits"), Outfits) && Outfits >= 1 && Outfits <= 4096
					? int32(Outfits) : 1;
				Self->AccReadNote = FString::Printf(TEXT("%d 列／%d 套／%.2f 秒／%s"), Self->AccRows.Num(), Self->AccOutfits, Took,
					Root.IsEmpty() ? TEXT("沒有遊戲目錄：說不出哪些槽有東西") : TEXT("有遊戲目錄"));
				Self->SetStatus(Self->AccRows.IsEmpty() ? FString(TEXT("這張卡沒有飾品的可編輯欄位")) : TEXT("飾品欄位：") + Self->AccReadNote);
				Self->RebuildProperties();
			});
		});
	}
	/** 讀一個飾品分類的一頁素材（`accessory_items`，計畫 §L.1）。
	 *
	 *  **不是 `catalog`**：那個 action 一次回整個目錄、**45,564,490 bytes（43.5 MiB）**，而面板一頁只看 48 件
	 *  ⇒ 這一趟回的是「一個分類 ＋ 一頁 ＋ 六個精簡欄位」，量到的最差一頁 10,452 bytes（§L.1；那六個欄位
	 *  正好是 `accessory_ops::changes` 會從一個 op 讀出來的那幾個）。
	 *
	 *  **要遊戲目錄**：目錄（`catalog()`）是共用資源那一層的快取（鍵是正規化後的遊戲根 ＋ 一個檔案 watch），
	 *  一個行程付一次（量到冷 7.44 秒／暖磁碟 1.94 秒）⇒ 第一次按下去會等，所以把真的花了多久印在頁面上，
	 *  不要用估的（`elapsed_seconds` 走 FFI 這條路根本不存在，見 ReadAccessoryRows 的注解）。 */
	void ReadAccessoryItems(int32 InCategory, int32 InPage)
	{
		// 參數不叫 Category／Page：那是這個類別的成員名字，而 UE 把 C4458（宣告隱藏類別成員）當錯誤。
		if (bAccPickBusy) return;
		const FString Root = AppearanceGameRoot();
		if (Root.IsEmpty()) { SetStatus(TEXT("沒有遊戲目錄，列不出素材：OK_GAME_ROOT 或 ini 的 KKGameRoot（底下要有 mods）")); return; }
		const FString Dir = FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("OKStudio/AppearanceWork"));
		IFileManager::Get().MakeDirectory(*Dir, true);
		const FString Stem = Dir / TEXT("items");
		const TSharedRef<FJsonObject> R = MakeShared<FJsonObject>();
		R->SetStringField(TEXT("action"), TEXT("accessory_items"));
		R->SetNumberField(TEXT("category"), InCategory);
		R->SetNumberField(TEXT("page"), InPage);
		R->SetStringField(TEXT("cache"), Dir / TEXT("cache"));
		FString Json;
		FJsonSerializer::Serialize(R, TJsonWriterFactory<>::Create(&Json));
		if (!FFileHelper::SaveStringToFile(Json, *(Stem + TEXT(".json")), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)) { SetStatus(TEXT("素材請求寫不出來：") + Stem); return; }
		bAccPickBusy = true;
		SetStatus(TEXT("讀素材清單中…"));
		TWeakPtr<SOKStudioPanel> Weak = StaticCastSharedRef<SOKStudioPanel>(AsShared());
		Async(EAsyncExecution::Thread, [Weak, Stem, Root, InCategory, InPage]
		{
			FString Error, Report;
			const double Began = FPlatformTime::Seconds();
			const bool bOk = FOkSession::AppearanceRequest(Root, Stem + TEXT(".json"), Stem + TEXT(".report.json"), Error);
			const double Took = FPlatformTime::Seconds() - Began;
			FFileHelper::LoadFileToString(Report, *(Stem + TEXT(".report.json")));
			AsyncTask(ENamedThreads::GameThread, [Weak, bOk, Error, Report, Took, InCategory, InPage]
			{
				const TSharedPtr<SOKStudioPanel> Self = Weak.Pin();
				if (!Self) return;
				Self->bAccPickBusy = false;
				TSharedPtr<FJsonObject> Data;
				if (!bOk || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Report), Data) || !Data)
				{ Self->SetStatus(TEXT("讀素材清單失敗：") + Error + TEXT(" ") + Report.Left(300)); return; }
				Self->AccPickItems.Reset();
				Self->AccCategories.Reset();
				const TArray<TSharedPtr<FJsonValue>>* Items = nullptr;
				if (Data->TryGetArrayField(TEXT("items"), Items) && Items)
					for (const TSharedPtr<FJsonValue>& V : *Items)
					{ const TSharedPtr<FJsonObject>* O = nullptr; if (V.IsValid() && V->TryGetObject(O) && O) Self->AccPickItems.Add(*O); }
				const TArray<TSharedPtr<FJsonValue>>* Cats = nullptr;
				if (Data->TryGetArrayField(TEXT("categories"), Cats) && Cats)
					for (const TSharedPtr<FJsonValue>& V : *Cats)
					{ const TSharedPtr<FJsonObject>* O = nullptr; if (V.IsValid() && V->TryGetObject(O) && O) Self->AccCategories.Add(*O); }
				double Total = 0;
				Data->TryGetNumberField(TEXT("total"), Total);
				Self->AccPickTotal = int32(Total);
				Self->AccPickCategory = InCategory;
				Self->AccPickPage = InPage;
				Self->AccPickAt = 0;
				Self->AccPickNote = FString::Printf(TEXT("%d 件／第 %d 頁／%.2f 秒"), Self->AccPickTotal, InPage + 1, Took);
				Self->SetStatus(Self->AccPickItems.IsEmpty() ? FString(TEXT("這個分類這一頁沒有素材")) : TEXT("素材：") + Self->AccPickNote);
				Self->RebuildProperties();
			});
		});
	}
	/** 把暫存的換件併進既有的 `AppearanceOps`：同一槽的舊 `accessory_change` 取代掉，別的列（含逐欄 edits
	 *  與別的 op）原樣留著 ⇒ 挑了件、再調位移，兩種都在，而消費者（`AOKSceneActor::AppearanceOpGroups`）
	 *  把它們切成 ok-extract 收得下的幾趟。
	 *
	 *  **這一支是純函數**，守門是 OKStudioAppearanceOpsTest.cpp 的 AppearanceChangesMerge。空的暫存集回
	 *  false（那會寫出 `[]`，而消費者正是拒絕它的）；既有的文字不是 JSON 陣列時回 false，一個字都不動它。 */
	static bool MergeAccessoryChanges(const FString& Existing, const TMap<int32, TSharedPtr<FJsonObject>>& Staged, FString& Out)
	{
		if (Staged.IsEmpty()) return false;
		TArray<TSharedPtr<FJsonValue>> Merged;
		if (!Existing.IsEmpty() && !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Existing), Merged)) return false;
		Merged.RemoveAll([&Staged](const TSharedPtr<FJsonValue>& V)
		{
			const TSharedPtr<FJsonObject>* O = nullptr;
			FString Name;
			double Slot = 0;
			return V.IsValid() && V->TryGetObject(O) && O && (*O)->TryGetStringField(TEXT("op"), Name)
				&& Name == TEXT("accessory_change") && (*O)->TryGetNumberField(TEXT("slot"), Slot) && Staged.Contains(int32(Slot));
		});
		for (const TPair<int32, TSharedPtr<FJsonObject>>& Pair : Staged)
			if (Pair.Value.IsValid()) Merged.Add(MakeShared<FJsonValueObject>(Pair.Value));
		Out.Reset();
		FJsonSerializer::Serialize(Merged, TJsonWriterFactory<>::Create(&Out));
		return true;
	}
	/** 把暫存的複製／轉移併進既有的 `AppearanceOps`：**寫到同一個目的槽**的舊那一筆取代掉，別的原樣留著。
	 *
	 *  目的槽怎麼認：`accessory_transfer` 看 `to`，`accessory_copy` 看 `slots` 的第一個（面板一次只排一槽）。
	 *  兩種 op 都進同一個暫存集，因為它們寫的是同一個東西 —— 這一槽 —— 只是來源不同。
	 *
	 *  **這一支是純函數**，守門是 OKStudioAppearanceOpsTest.cpp 的 AppearanceMovesMerge。空的暫存集回 false。 */
	static bool MergeAccessoryMoves(const FString& Existing, const TMap<int32, TSharedPtr<FJsonObject>>& Staged, FString& Out)
	{
		if (Staged.IsEmpty()) return false;
		TArray<TSharedPtr<FJsonValue>> Merged;
		if (!Existing.IsEmpty() && !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Existing), Merged)) return false;
		Merged.RemoveAll([&Staged](const TSharedPtr<FJsonValue>& V)
		{
			const TSharedPtr<FJsonObject>* O = nullptr;
			FString Name;
			if (!(V.IsValid() && V->TryGetObject(O) && O && (*O)->TryGetStringField(TEXT("op"), Name))) return false;
			double To = 0;
			if (Name == TEXT("accessory_transfer")) return (*O)->TryGetNumberField(TEXT("to"), To) && Staged.Contains(int32(To));
			if (Name != TEXT("accessory_copy")) return false;
			const TArray<TSharedPtr<FJsonValue>>* Slots = nullptr;
			return (*O)->TryGetArrayField(TEXT("slots"), Slots) && Slots && Slots->Num() > 0
				&& Staged.Contains(int32((*Slots)[0]->AsNumber()));
		});
		for (const TPair<int32, TSharedPtr<FJsonObject>>& Pair : Staged)
			if (Pair.Value.IsValid()) Merged.Add(MakeShared<FJsonValueObject>(Pair.Value));
		Out.Reset();
		FJsonSerializer::Serialize(Merged, TJsonWriterFactory<>::Create(&Out));
		return true;
	}
	/** 這兩個來源下拉的值：`0..Count-1` 裡**跳過 `Excluded`**（目的本身不在清單裡）。
	 *
	 *  **這是實機那一趟抓到的**（§Q.2 ③）：原本只 `Clamp`，於是預設值 0 落在被排除掉的那一項上 ——
	 *  下拉顯示「槽 0」而清單從「槽 1」開始，第一次按「排進來」一定無效（會被擋下並報
	 *  「來源和目的是同一個槽」）。不會寫錯東西，但那一下使用者按了等於沒按。
	 *
	 *  沒有別的可挑時（`Count<=1`，或只有被排除的那一個）回 `Excluded`：那時清單是空的，
	 *  那兩列本來就不畫。 */
	static int32 PickableOther(int32 Current, int32 Count, int32 Excluded)
	{
		if (Count <= 1) return Excluded;
		Current = FMath::Clamp(Current, 0, Count - 1);
		if (Current != Excluded) return Current;
		return Excluded == 0 ? 1 : 0;
	}
	/** 同一套裡把另一個槽複製到這一槽（原作的「轉移」窗，來源那一槽**留著**）。 */
	static TSharedPtr<FJsonObject> AccessoryTransferOp(int32 From, int32 To)
	{
		const TSharedRef<FJsonObject> Op = MakeShared<FJsonObject>();
		Op->SetStringField(TEXT("op"), TEXT("accessory_transfer"));
		Op->SetNumberField(TEXT("from"), From);
		Op->SetNumberField(TEXT("to"), To);
		return Op;
	}
	/** 從別的一套服裝把**同一個槽號**複製過來（原作的「複製」窗；`accessory_copy` 的語意就是同槽對同槽）。 */
	static TSharedPtr<FJsonObject> AccessoryCopyOp(int32 FromOutfit, int32 Slot)
	{
		const TSharedRef<FJsonObject> Op = MakeShared<FJsonObject>();
		Op->SetStringField(TEXT("op"), TEXT("accessory_copy"));
		Op->SetNumberField(TEXT("from_outfit"), FromOutfit);
		TArray<TSharedPtr<FJsonValue>> Slots;
		Slots.Add(MakeShared<FJsonValueNumber>(Slot));
		Op->SetArrayField(TEXT("slots"), Slots);
		return Op;
	}
	/** 這一槽要換上哪一件：`accessory_change` 一筆（`id` 為 null ＝ 脫下，而分類照樣要帶，因為 target key
	 *  是 `accessory<槽>_<分類>`）。欄位一個不多一個不少，就是 `accessory_ops::changes` 讀的那幾個。 */
	static TSharedPtr<FJsonObject> AccessoryChangeOp(int32 Slot, int32 Category, const TSharedPtr<FJsonObject>& Item)
	{
		const TSharedRef<FJsonObject> Op = MakeShared<FJsonObject>();
		Op->SetStringField(TEXT("op"), TEXT("accessory_change"));
		Op->SetNumberField(TEXT("slot"), Slot);
		Op->SetNumberField(TEXT("category"), Category);
		if (!Item.IsValid()) { Op->SetField(TEXT("id"), MakeShared<FJsonValueNull>()); return Op; }
		double Id = 0;
		Item->TryGetNumberField(TEXT("id"), Id);
		FString Name, Guid, Parent;
		bool bHideHair = false;
		Item->TryGetStringField(TEXT("name"), Name);
		Item->TryGetStringField(TEXT("guid"), Guid);
		Item->TryGetStringField(TEXT("parent"), Parent);
		Item->TryGetBoolField(TEXT("hide_hair"), bHideHair);
		Op->SetNumberField(TEXT("id"), Id);
		Op->SetStringField(TEXT("name"), Name);
		Op->SetStringField(TEXT("guid"), Guid);
		Op->SetStringField(TEXT("parent"), Parent);
		Op->SetBoolField(TEXT("hide_hair"), bHideHair);
		return Op;
	}
	/** 把一批暫存的 edits 併進既有的 `AppearanceOps`：同 key 取代，別的（含 `op`）原樣留著
	 *  ⇒ 套用兩次是累積，不是覆蓋。既有的文字不是 JSON 陣列時回 false，而且一個字都不動它。
	 *
	 *  **這一支是純函數**（不碰面板狀態、不要卡片、不要場景）⇒ 守門測得到它，而那正是這一段裡
	 *  唯一會安靜弄壞別人資料的地方（OKStudioAppearanceOpsTest.cpp 的 AppearanceEditsMerge）。 */
	static bool MergeAppearanceEdits(const FString& Existing, const TMap<FString, TSharedPtr<FJsonValue>>& Staged, FString& Out)
	{
		// 空的暫存集回 false：那會寫出 `[]`，而消費者正是拒絕它的（`OKSceneActor.cpp:284`
		// 「empty array; leave the field empty」）⇒ 不要讓這一支做得出那個值。
		if (Staged.IsEmpty()) return false;
		TArray<TSharedPtr<FJsonValue>> Merged;
		if (!Existing.IsEmpty() && !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Existing), Merged)) return false;
		Merged.RemoveAll([&Staged](const TSharedPtr<FJsonValue>& V)
		{
			const TSharedPtr<FJsonObject>* O = nullptr;
			FString Key;
			return V.IsValid() && V->TryGetObject(O) && O && !(*O)->HasField(TEXT("op"))
				&& (*O)->TryGetStringField(TEXT("key"), Key) && Staged.Contains(Key);
		});
		for (const TPair<FString, TSharedPtr<FJsonValue>>& Pair : Staged)
		{
			const TSharedRef<FJsonObject> Row = MakeShared<FJsonObject>();
			Row->SetStringField(TEXT("key"), Pair.Key);
			Row->SetField(TEXT("value"), Pair.Value);
			Merged.Add(MakeShared<FJsonValueObject>(Row));
		}
		Out.Reset();
		FJsonSerializer::Serialize(Merged, TJsonWriterFactory<>::Create(&Out));
		return true;
	}
	/** 套用暫存的那幾列與那幾筆換件：一次寫進 `AppearanceOps`、一次 `Changed()`、一次重建。 */
	void ApplyStagedAccessoryEdits(FOKSceneObject& X)
	{
		if (AccStaged.IsEmpty() && AccChangeStaged.IsEmpty() && AccMoveStaged.IsEmpty()) return;
		FString Json = X.Character.AppearanceOps;
		if (!AccChangeStaged.IsEmpty())
		{
			FString WithChanges;
			if (!MergeAccessoryChanges(Json, AccChangeStaged, WithChanges))
			{ SetStatus(TEXT("這個角色既有的外觀編輯不是 JSON 陣列，沒有動它：") + X.Character.AppearanceOps.Left(120)); return; }
			Json = WithChanges;
		}
		if (!AccStaged.IsEmpty())
		{
			FString WithEdits;
			if (!MergeAppearanceEdits(Json, AccStaged, WithEdits))
			{ SetStatus(TEXT("這個角色既有的外觀編輯不是 JSON 陣列，沒有動它：") + X.Character.AppearanceOps.Left(120)); return; }
			Json = WithEdits;
		}
		if (!AccMoveStaged.IsEmpty())
		{
			FString WithMoves;
			if (!MergeAccessoryMoves(Json, AccMoveStaged, WithMoves))
			{ SetStatus(TEXT("這個角色既有的外觀編輯不是 JSON 陣列，沒有動它：") + X.Character.AppearanceOps.Left(120)); return; }
			Json = WithMoves;
		}
		X.Character.AppearanceOps = Json;
		AccStaged.Reset();
		AccChangeStaged.Reset();
		AccMoveStaged.Reset();
		Changed();
	}
	/** 飾品的外觀編輯（E2a，計畫 §E.2a）：掛點／位移／顏色／停止擺動 四列，一次看一個槽。
	 *
	 *  **暫存，不是直寫**：`AppearanceOps` 在 `SameState()` 裡 ⇒ 每改一筆就重建一次角色（套用 0.3 秒
	 *  ＋ 一次完整開卡，78 MB 的工作卡約 8 秒）⇒ 行寫進 `AccStaged`，按「套用」才一次寫進
	 *  `AppearanceOps`（一次 `Changed()`、一次重建）。 */
	void CharacterAccessoryEdits(FOKSceneObject* O)
	{
		if (!O) return;
		const int32 Id = O->Id, Outfit = O->Character.Outfit;
		const FString Card = O->Character.Card, Who = Card + TEXT("|") + FString::FromInt(Outfit);
		Label(TEXT("飾品的外觀編輯（掛點／位移／顏色）"));
		Row(bAccBusy ? TEXT("讀取中") : AccRowsFor == Who ? TEXT("可編輯欄位") : TEXT("可編輯欄位（未讀）"),
			OKStudioStyle::Button(TAttribute<FText>::CreateLambda([this, Who]
				{ return FText::FromString(bAccBusy ? TEXT("讀取中…") : AccRowsFor == Who ? AccReadNote : FString(TEXT("按一下讀取"))); }),
				[this, Id, Card] { FOKSceneObject* X = Obj(); if (X && X->Id == Id) ReadAccessoryRows(Id, Card, X->Character.Outfit); }, 0.f, 18.f, false, 10.f, OKStudioStyle::Input()), 0.3f);
		if (AccRowsFor != Who) return;
		// 槽：報告對 51 個槽每一個都給一列，不管它有沒有東西（`available` 要遊戲目錄才有，見 ReadAccessoryRows）
		// ⇒ 這個下拉列的是「可編輯的槽」，不是「有飾品的槽」。帶 ＊ 的是這一輪暫存改過的。
		int32 Slots = 0;
		for (; AccRows.Contains(AccKey(Slots, TEXT("parentKey"))); ++Slots) {}
		if (Slots <= 0) return;
		AccSlot = FMath::Clamp(AccSlot, 0, Slots - 1);
		AccSlotOptions.Reset();
		for (int32 I = 0; I < Slots; ++I) AccSlotOptions.Add(MakeShared<int32>(I));
		Row(TEXT("槽"), Combo(&AccSlotOptions, [this](int32 I)
			{
				const FString Prefix = FString::Printf(TEXT("accessory.parts.%d."), I);
				bool bStaged = false;
				for (const TPair<FString, TSharedPtr<FJsonValue>>& Pair : AccStaged) if (Pair.Key.StartsWith(Prefix)) { bStaged = true; break; }
				return FString::Printf(TEXT("%s%d"), bStaged ? TEXT("＊飾品 ") : TEXT("飾品 "), I + 1);
			}, [this] { return AccSlot; }, [this](int32 I) { AccSlot = I; RebuildProperties(); }), 0.3f);
		const int32 Slot = AccSlot;
		// 換件（E2c-b，計畫 §L.1）：分類與素材都來自 `accessory_items`（一個分類 ＋ 一頁 48 件 ＋ 六個精簡
		// 欄位），不是 `catalog` 的 43.5 MiB，也不是這裡寫第二份分類清單。按下去才讀：第一次要建目錄（量到
		// 冷 7.44 秒／暖磁碟 1.94 秒），而那一趟真的花了多久印在「素材」那一列上。
		Row(bAccPickBusy ? TEXT("換件（讀取中）") : TEXT("換件"),
			OKStudioStyle::Button(TAttribute<FText>::CreateLambda([this]
				{ return FText::FromString(bAccPickBusy ? TEXT("讀取中…") : AccPickNote.IsEmpty() ? FString(TEXT("按一下讀素材")) : AccPickNote); }),
				[this] { ReadAccessoryItems(AccPickCategory, AccPickPage); }, 0.f, 18.f, false, 10.f, OKStudioStyle::Input()), 0.3f);
		if (!AccCategories.IsEmpty())
		{
			AccCategoryOptions.Reset();
			for (int32 I = 0; I < AccCategories.Num(); ++I) AccCategoryOptions.Add(MakeShared<int32>(I));
			auto Name = [this](int32 I)
			{
				FString Out;
				if (AccCategories.IsValidIndex(I)) AccCategories[I]->TryGetStringField(TEXT("label"), Out);
				return Out;
			};
			Row(TEXT("分類"), Combo(&AccCategoryOptions, Name, [this]
				{
					for (int32 I = 0; I < AccCategories.Num(); ++I)
					{ double Id = 0; if (AccCategories[I]->TryGetNumberField(TEXT("id"), Id) && int32(Id) == AccPickCategory) return I; }
					return 0;
				}, [this](int32 I)
				{
					double Id = 0;
					if (AccCategories.IsValidIndex(I) && AccCategories[I]->TryGetNumberField(TEXT("id"), Id)) ReadAccessoryItems(int32(Id), 0);
				}), 0.3f);
		}
		if (!AccPickItems.IsEmpty())
		{
			AccPickOptions.Reset();
			for (int32 I = 0; I < AccPickItems.Num(); ++I) AccPickOptions.Add(MakeShared<int32>(I));
			auto ItemName = [this](int32 I)
			{
				if (!AccPickItems.IsValidIndex(I)) return FString();
				FString Out, Guid;
				double Id = 0;
				AccPickItems[I]->TryGetStringField(TEXT("name"), Out);
				AccPickItems[I]->TryGetNumberField(TEXT("id"), Id);
				AccPickItems[I]->TryGetStringField(TEXT("guid"), Guid);
				// 名字可以重複（兩個 mod 各一件同名），所以編號與 mod 一起寫上：身分是 id ＋ guid，不是名字。
				const FString Mod = Guid.IsEmpty() ? FString() : FString(TEXT("／")) + Guid;
				return FString::Printf(TEXT("%s（%d%s）"), Out.IsEmpty() ? TEXT("（無名）") : *Out, int32(Id), *Mod);
			};
			Row(TEXT("素材"), Combo(&AccPickOptions, ItemName, [this] { return AccPickAt; },
				[this](int32 I) { AccPickAt = I; RebuildProperties(); }), 0.45f);
			const int32 Pages = AccPickTotal <= 0 ? 1 : (AccPickTotal + 47) / 48;
			Row(FString::Printf(TEXT("第 %d／%d 頁"), AccPickPage + 1, Pages), SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
				[
					OKStudioStyle::Button(FText::FromString(TEXT("上一頁")), [this]
						{ if (AccPickPage > 0) ReadAccessoryItems(AccPickCategory, AccPickPage - 1); }, 0.f, 18.f, false, 10.f)
				]
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
				[
					OKStudioStyle::Button(FText::FromString(TEXT("下一頁")), [this, Pages]
						{ if (AccPickPage + 1 < Pages) ReadAccessoryItems(AccPickCategory, AccPickPage + 1); }, 0.f, 18.f, false, 10.f)
				]
				+ SHorizontalBox::Slot().FillWidth(1.f)
				[
					OKStudioStyle::Button(FText::FromString(TEXT("換上這一件")), [this, Slot]
						{
							if (!AccPickItems.IsValidIndex(AccPickAt)) return;
							AccChangeStaged.Add(Slot, AccessoryChangeOp(Slot, AccPickCategory, AccPickItems[AccPickAt]));
							RebuildProperties();
						}, 0.f, 18.f, false, 10.f, OKStudioStyle::Input())
				], 0.3f);
		}
		// 脫下：`id` 為 null ＋ 一個飾品分類（120 是「這一槽是空的」，不是一個選得到的分類，所以空不能當分類送）。
		// 送的是上面正在瀏覽的那個分類：十個分類的 target 寫的都是同一條 `parts.<槽>.id`，而 `id` 為 null 時
		// `coordinate()` 寫的是 `type = 120` ⇒ 清空這一槽，和挑哪一個分類無關（`appearance.rs:267-281`）。
		{
			const TSharedPtr<FJsonObject>* Change = AccChangeStaged.Find(Slot);
			FString Staged;
			if (Change && Change->IsValid())
			{
				FString Name;
				(*Change)->TryGetStringField(TEXT("name"), Name);
				Staged = (*Change)->Values.Contains(TEXT("name")) ? TEXT("＊換上 ") + Name : FString(TEXT("＊脫下"));
			}
			Row(Staged.IsEmpty() ? TEXT("這一槽暫存") : Staged, SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
				[
					OKStudioStyle::Button(FText::FromString(TEXT("脫下這一槽")), [this, Slot]
						{ AccChangeStaged.Add(Slot, AccessoryChangeOp(Slot, AccPickCategory, nullptr)); RebuildProperties(); }, 0.f, 18.f, false, 10.f)
				]
				+ SHorizontalBox::Slot().FillWidth(1.f)
				[
					OKStudioStyle::Button(FText::FromString(TEXT("取消這一槽的換件")), [this, Slot]
						{ AccChangeStaged.Remove(Slot); RebuildProperties(); }, 0.f, 18.f, false, 10.f)
				], 0.3f);
		}
		// 掛點：清單是 ok-extract 那一份（`parents`），不是這裡寫第二份。
		if (!AccParents.IsEmpty())
		{
			AccParentOptions.Reset();
			for (int32 I = 0; I < AccParents.Num(); ++I) AccParentOptions.Add(MakeShared<int32>(I));
			const FString Key = AccKey(Slot, TEXT("parentKey"));
			auto ParentLabel = [this](int32 I)
			{
				FString Out;
				if (AccParents.IsValidIndex(I)) AccParents[I]->TryGetStringField(TEXT("label"), Out);
				return Out.IsEmpty() ? FString(TEXT("（素材預設）")) : Out;
			};
			Row(TEXT("掛點"), Combo(&AccParentOptions, ParentLabel, [this, Key]
				{
					const TSharedPtr<FJsonValue> V = AccValue(Key);
					FString Now;
					if (V.IsValid()) V->TryGetString(Now);
					for (int32 I = 0; I < AccParents.Num(); ++I) { FString K; if (AccParents[I]->TryGetStringField(TEXT("key"), K) && K == Now) return I; }
					return 0;
				}, [this, Key](int32 I)
				{
					FString K;
					if (AccParents.IsValidIndex(I) && AccParents[I]->TryGetStringField(TEXT("key"), K)) AccStaged.Add(Key, MakeShared<FJsonValueString>(K));
					RebuildProperties();
				}), 0.3f);
		}
		// 位移：`addMove.2.<組×3＋種類>.<軸>`，而範圍、小數位與標籤都來自那一份報告 —— 不要在這裡寫第二份。
		for (int32 Set = 0; Set < 6; ++Set)
			for (int32 Axis = 0; Axis < 3; ++Axis)
			{
				const FString Key = AccKey(Slot, FString::Printf(TEXT("addMove.2.%d.%d"), Set, Axis));
				const TSharedPtr<FJsonObject>* Row_ = AccRows.Find(Key);
				if (!Row_) continue;
				FString Name;
				(*Row_)->TryGetStringField(TEXT("label"), Name);
				const int32 Cut = Name.Find(TEXT("變形組／"));
				if (Cut >= 0) Name = Name.RightChop(Cut + 4);
				double Min = 0.0, Max = 0.0;
				double Decimals = 2.0;
				(*Row_)->TryGetNumberField(TEXT("min"), Min);
				(*Row_)->TryGetNumberField(TEXT("max"), Max);
				(*Row_)->TryGetNumberField(TEXT("decimals"), Decimals);
				const float Delta = FMath::Pow(10.f, -float(Decimals));
				Row(Name, Spin([this, Key] { return float(AccNumber(Key)); },
					[this, Key](float V) { AccStaged.Add(Key, MakeShared<FJsonValueNumber>(V)); },
					float(Min), float(Max), Delta), 0.45f);
			}
		// 顏色：四層，每層 rgba 四個欄位 —— 一個色盤寫四筆。
		for (int32 Color = 0; Color < 4; ++Color)
		{
			const FString First = AccKey(Slot, FString::Printf(TEXT("color.%d.0"), Color));
			if (!AccRows.Contains(First)) continue;
			const FString Name = FString::Printf(TEXT("顏色 %d"), Color + 1);
			Row(Name, Swatch(FString::Printf(TEXT("acc%d:%d"), Slot, Color), Name, [this, Slot, Color]
				{
					return FLinearColor(float(AccNumber(AccKey(Slot, FString::Printf(TEXT("color.%d.0"), Color)), 1.0)),
						float(AccNumber(AccKey(Slot, FString::Printf(TEXT("color.%d.1"), Color)), 1.0)),
						float(AccNumber(AccKey(Slot, FString::Printf(TEXT("color.%d.2"), Color)), 1.0)),
						float(AccNumber(AccKey(Slot, FString::Printf(TEXT("color.%d.3"), Color)), 1.0)));
				}, [this, Slot, Color](const FLinearColor& C)
				{
					const float Rgba[4] = { C.R, C.G, C.B, C.A };
					for (int32 N = 0; N < 4; ++N)
					{
						const FString Key = AccKey(Slot, FString::Printf(TEXT("color.%d.%d"), Color, N));
						if (AccRows.Contains(Key)) AccStaged.Add(Key, MakeShared<FJsonValueNumber>(FMath::Clamp(Rgba[N], 0.f, 1.f)));
					}
					RebuildProperties();
				}), 0.3f);
		}
		if (const TSharedPtr<FJsonObject>* Shake = AccRows.Find(AccKey(Slot, TEXT("noShake"))))
		{
			const FString Key = AccKey(Slot, TEXT("noShake"));
			(void)Shake;
			Row(TEXT("停止擺動"), CheckBox(TEXT(""), [this, Key]
				{ const TSharedPtr<FJsonValue> V = AccValue(Key); bool bOn = false; return V.IsValid() && V->TryGetBool(bOn) && bOn; },
				[this, Key](bool bOn) { AccStaged.Add(Key, MakeShared<FJsonValueBoolean>(bOn)); }), 0.3f);
		}
		// 複製／轉移（§Q）：同一套裡從別的槽搬過來，或從別的一套把**同一個槽號**搬過來。槽的清單就是上面那一份
		// （卡片報回來幾個就是幾個 ⇒ MoreAccessories 的額外槽本來就在裡面，不必再開一條路），
		// 套數是 `properties` 報告的 `outfits`（卡片自己的數，不是常數）。
		// 一槽只排一件事：這一槽已經暫存了換件就不給排複製 —— 兩筆寫同一個槽，誰先誰後決定結果，
		// 而那個順序今天沒有定義，所以寧可不給排。
		{
			const bool bChangeHere = AccChangeStaged.Contains(Slot);
			const TSharedPtr<FJsonObject>* Staged = AccMoveStaged.Find(Slot);
			AccMoveFrom = PickableOther(AccMoveFrom, Slots, Slot);
			AccMoveFromOptions.Reset();
			for (int32 I = 0; I < Slots; ++I) if (I != Slot) AccMoveFromOptions.Add(MakeShared<int32>(I));
			AccMoveOutfit = PickableOther(AccMoveOutfit, AccOutfits, Outfit);
			AccMoveOutfitOptions.Reset();
			for (int32 I = 0; I < AccOutfits; ++I) if (I != Outfit) AccMoveOutfitOptions.Add(MakeShared<int32>(I));
			FString Note = TEXT("沒有排");
			if (Staged && Staged->IsValid())
			{
				FString Name;
				double From = 0, FromOutfit = 0;
				(*Staged)->TryGetStringField(TEXT("op"), Name);
				if (Name == TEXT("accessory_transfer") && (*Staged)->TryGetNumberField(TEXT("from"), From))
					Note = FString::Printf(TEXT("＊從槽 %d 複製過來"), int32(From));
				else if ((*Staged)->TryGetNumberField(TEXT("from_outfit"), FromOutfit))
					Note = FString::Printf(TEXT("＊從第 %d 套複製過來"), int32(FromOutfit) + 1);
			}
			else if (bChangeHere) Note = TEXT("這一槽已經排了換件");
			Row(TEXT("複製到這一槽"), OKStudioStyle::Label(FText::FromString(Note), 10.f), 0.3f);
			if (!bChangeHere && !AccMoveFromOptions.IsEmpty())
				Row(TEXT("從同一套的哪一槽"), SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
					[
						Combo(&AccMoveFromOptions, [](int32 I) { return FString::Printf(TEXT("槽 %d"), I); },
							[this] { return AccMoveFrom; }, [this](int32 I) { AccMoveFrom = I; RebuildProperties(); })
					]
					+ SHorizontalBox::Slot().FillWidth(1.f)
					[
						OKStudioStyle::Button(FText::FromString(TEXT("排進來")), [this, Slot]
							{
								if (AccMoveFrom == Slot) { SetStatus(TEXT("來源和目的是同一個槽")); return; }
								AccMoveStaged.Add(Slot, AccessoryTransferOp(AccMoveFrom, Slot));
								RebuildProperties();
							}, 0.f, 18.f, false, 10.f, OKStudioStyle::Input())
					], 0.3f);
			if (!bChangeHere && !AccMoveOutfitOptions.IsEmpty())
				Row(TEXT("從哪一套服裝"), SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
					[
						Combo(&AccMoveOutfitOptions, [](int32 I) { return FString::Printf(TEXT("第 %d 套"), I + 1); },
							[this] { return AccMoveOutfit; }, [this](int32 I) { AccMoveOutfit = I; RebuildProperties(); })
					]
					+ SHorizontalBox::Slot().FillWidth(1.f)
					[
						OKStudioStyle::Button(FText::FromString(TEXT("排進來（同槽號）")), [this, Slot, Outfit]
							{
								if (AccMoveOutfit == Outfit) { SetStatus(TEXT("來源和目的是同一套服裝")); return; }
								AccMoveStaged.Add(Slot, AccessoryCopyOp(AccMoveOutfit, Slot));
								RebuildProperties();
							}, 0.f, 18.f, false, 10.f, OKStudioStyle::Input())
					], 0.3f);
			if (Staged)
				Row(TEXT(""), OKStudioStyle::Button(FText::FromString(TEXT("取消這一槽的複製")),
					[this, Slot] { AccMoveStaged.Remove(Slot); RebuildProperties(); }, 0.f, 18.f, false, 10.f), 0.3f);
		}
		Row(FString::Printf(TEXT("暫存 %d 筆／換件 %d／複製 %d"), AccStaged.Num(), AccChangeStaged.Num(), AccMoveStaged.Num()), SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
			[
				OKStudioStyle::Button(FText::FromString(TEXT("套用（重建角色）")), [this, Id]
					{ FOKSceneObject* X = Obj(); if (X && X->Id == Id) ApplyStagedAccessoryEdits(*X); RebuildProperties(); }, 0.f, 18.f,
					false, 10.f, OKStudioStyle::Input())
			]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
			[
				OKStudioStyle::Button(FText::FromString(TEXT("放棄暫存")), [this] { AccStaged.Reset(); AccChangeStaged.Reset(); AccMoveStaged.Reset(); RebuildProperties(); }, 0.f, 18.f, false, 10.f)
			]
			+ SHorizontalBox::Slot().FillWidth(1.f)
			[
				OKStudioStyle::Button(FText::FromString(TEXT("清掉全部外觀編輯")), [this, Id]
					{
						FOKSceneObject* X = Obj();
						if (!X || X->Id != Id || X->Character.AppearanceOps.IsEmpty()) return;
						X->Character.AppearanceOps.Reset();
						AccStaged.Reset();
						AccChangeStaged.Reset();
						AccMoveStaged.Reset();
						Changed();
						RebuildProperties();
					}, 0.f, 18.f, false, 10.f)
			], 0.3f);
	}
	/** 動畫: speed and the Studio animation browser. */
	void CharacterAnim(FOKSceneObject* O)
	{
			// Its line stays: the list moved up under the pointer going from two selected to one, and the click took the
			// next motion (U229).
			MultiNote(TEXT("動作、速度、時間同時改 {n} 個角色。"), true);
			bRowsToAll = true;
			Float(TEXT("動畫速度（0 定格）"), [](FOKSceneObject& X) { return X.Character.Speed; }, [](FOKSceneObject& X, float V) { X.Character.Speed = FMath::Max(V, 0.f); }, 0.f, 4.f, 0.05f);
			// The animation's time: with speed 0 the character holds this frame (the timeline keys it as 動畫時間).
			const FOKStudioAnim* Playing = O->Character.StudioAnimeNo >= 0 ? FOKStudioCatalog::Get().FindAnim(O->Character.StudioAnimeKind, O->Character.StudioAnimeGroup, O->Character.StudioAnimeCategory, O->Character.StudioAnimeNo) : nullptr;
			Float(TEXT("動畫時間 秒"), [](FOKSceneObject& X) { return X.Character.Time; }, [](FOKSceneObject& X, float V) { X.Character.Time = FMath::Max(V, 0.f); X.Character.Speed = 0.f; },
				0.f, Playing && Playing->Duration > 0.f ? Playing->Duration : 60.f, 0.01f);
			bRowsToAll = false;
			AnimBrowser(*O);
			VideoMotionList(*O);
	}

public:
	/** A video motion pair (Saved/VideoMotions/*.pair.json, written by the gallery's video import): its two .okanim files. */
	struct FVideoPair { FString Name, Female, Male; };
	static TArray<FVideoPair> VideoPairs()
	{
		TArray<FVideoPair> Out;
		const FString Dir = FPaths::ProjectSavedDir() / TEXT("VideoMotions");
		TArray<FString> Files;
		IFileManager::Get().FindFiles(Files, *(Dir / TEXT("*.pair.json")), true, false);
		Files.Sort();
		auto FileOf = [](const FString& Key) { FString Name = Key; Name.RemoveFromStart(TEXT("video:|")); return FString(TEXT("Saved/VideoMotions/")) + Name + TEXT(".okanim"); };
		for (const FString& F : Files)
		{
			FString Text;
			TSharedPtr<FJsonObject> J;
			if (!FFileHelper::LoadFileToString(Text, *(Dir / F)) || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), J) || !J) continue;
			FVideoPair P;
			J->TryGetStringField(TEXT("name"), P.Name);
			FString Female, Male;
			J->TryGetStringField(TEXT("female"), Female);
			J->TryGetStringField(TEXT("male"), Male);
			if (P.Name.IsEmpty() || Female.IsEmpty() || Male.IsEmpty()) continue;
			P.Female = FileOf(Female); P.Male = FileOf(Male);
			Out.Add(P);
		}
		return Out;
	}
	/** .okanim files a character can play: the video motions and the studio's exported timelines. */
	static TArray<FString> AnimFiles()
	{
		TArray<FString> Out;
		for (const FString& Folder : { FString(TEXT("Saved/VideoMotions")), FString(TEXT("UserData/Studio/anim")) })
		{
			TArray<FString> Names;
			IFileManager::Get().FindFiles(Names, *(FPaths::ProjectDir() / Folder / TEXT("*.okanim")), true, false);
			Names.Sort();
			for (const FString& N : Names) Out.Add(Folder / N);
		}
		TArray<FString> SceneAnims;
		IFileManager::Get().FindFilesRecursive(SceneAnims, *(FPaths::ProjectDir() / TEXT("UserData/Studio/scene")), TEXT("*.okanim"), true, false);
		SceneAnims.Sort();
		const FString Proj = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir());
		for (FString Path : SceneAnims)
		{
			FPaths::MakePathRelativeTo(Path, *(Proj + TEXT("/")));
			Out.Add(Path);
		}
		return Out;
	}
	/** Plays an .okanim file on a character (the Studio animation stops). */
	bool PickAnimFile(FOKSceneObject& X, const FString& File)
	{
		if (X.Kind != EOKSceneObjectKind::Character) return false;
		X.Character.StudioAnimeNo = -1;
		X.Character.Animation.Reset();
		X.Character.AnimFile = File;
		X.Character.Time = 0.f;
		Changed();
		DeferRebuild();
		return true;
	}
	/** Solves a .vmd file on the character's live shaped skeleton and plays it (on the worker thread, see QueueVmd). */
	bool LoadVmdForCharacter(int32 CharId, const FString& VmdFile) { return QueueVmd({ CharId }, VmdFile); }
	/** Queues a .vmd for characters; TickVmdQueue takes them in turn. A character asked for again takes the newer file. */
	bool QueueVmd(const TArray<int32>& Ids, const FString& VmdFile)
	{
		if (!Game.IsValid() || !Game->Document) return false;
		FString FullPath = VmdFile.TrimStartAndEnd().TrimQuotes();
		if (FullPath.IsEmpty()) { SetStatus(TEXT("請輸入 .vmd 檔案路徑")); return false; }
		if (FPaths::IsRelative(FullPath)) FullPath = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / FullPath);
		if (!FPaths::FileExists(FullPath)) { SetStatus(TEXT("找不到 VMD 檔：") + FullPath); return false; }
		if (!VmdRunning()) { MmdQueueDone = MmdSkipped = MmdFailed = 0; MmdFailNote.Reset(); }
		int32 Added = 0;
		for (int32 Id : Ids)
		{
			const FOKSceneObject* X = Game->Document->Find(Id);
			if (!X || X->Kind != EOKSceneObjectKind::Character) continue;
			MmdQueue.RemoveAll([Id](const TPair<int32, FString>& Entry) { return Entry.Key == Id; });
			MmdQueue.Emplace(Id, FullPath);
			++Added;
		}
		if (Added == 0) { SetStatus(TEXT("請先選取一個角色")); return false; }
		MmdQueueTotal = MmdQueueDone + MmdQueue.Num() + (VmdTask && !VmdTask->bCancelled ? 1 : 0);
		VmdSerial = Game->SceneSerial;
		VmdStatusAt = 0.;
		return true;
	}
	/** A video motion pair: the woman's motion on the primary character, the man's on the other selected character (or
	 *  the next character of the scene); both start together. */
	bool PickVideoPair(const FString& Name)
	{
		const TArray<FVideoPair> Pairs = VideoPairs();
		const FVideoPair* P = Pairs.FindByPredicate([&Name](const FVideoPair& V) { return V.Name == Name; });
		FOKSceneObject* First = Obj();
		if (!P || !First || First->Kind != EOKSceneObjectKind::Character) { SetStatus(TEXT("先選一個角色（雙人動作再加選第二個角色）")); return false; }
		int32 Other = -1;
		for (int32 Id : Game->Selection) if (Id != First->Id && Game->Document->Find(Id) && Game->Document->Find(Id)->Kind == EOKSceneObjectKind::Character) { Other = Id; break; }
		if (Other < 0) for (const FOKSceneObject& O : Game->Document->Objects) if (O.Id != First->Id && O.Kind == EOKSceneObjectKind::Character) { Other = O.Id; break; }
		const int32 FirstId = First->Id;
		PickAnimFile(*First, P->Female);
		if (FOKSceneObject* Partner = Game->Document->Find(Other)) PickAnimFile(*Partner, P->Male);
		if (FOKSceneObject* Again = Game->Document->Find(FirstId)) Again->Character.Time = 0.f;
		SetStatus(Other >= 0 ? FString::Printf(TEXT("雙人動作 %s：#%d 女、#%d 男"), *Name, FirstId, Other) : FString::Printf(TEXT("雙人動作 %s：只有一個角色，只套了女方"), *Name));
		return true;
	}
	void VideoMotionList(const FOKSceneObject& O)
	{
		using namespace OKStudioStyle;
		const TArray<FVideoPair> Pairs = VideoPairs();
		const TArray<FString> Files = AnimFiles();
		Label(TEXT("影片動作與 OK 動畫檔") + (O.Character.AnimFile.IsEmpty() ? FString() : TEXT("（播放中：") + FPaths::GetBaseFilename(O.Character.AnimFile) + TEXT("）")));
		if (Pairs.IsEmpty() && Files.IsEmpty()) { Label(TEXT("沒有影片動作（讀卡畫面的「影片動作」匯入後會出現在這裡）")); return; }
		for (const FVideoPair& P : Pairs)
		{
			const FString Name = P.Name;
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[Button(FText::FromString(TEXT("雙人：") + Name), [this, Name] { PickVideoPair(Name); }, 0.f, 18.f, false, 10.f, RowFill())];
		}
		for (const FString& F : Files)
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
				[Button(FText::FromString(FPaths::GetBaseFilename(F)), [this, F] { if (FOKSceneObject* X = Obj()) PickAnimFile(*X, F); }, 0.f, 18.f,
					TAttribute<bool>::CreateLambda([this, F] { const FOKSceneObject* X = Obj(); return X && X->Character.AnimFile == F; }), 10.f, RowFill())];
	}

	/** 骨骼 pages: FK, IK, eyes, neck, expression, hands, pose files. */
	void CharacterBones(FOKSceneObject* O)
	{
			auto LookName = [](EOKSceneLook L) { return LookModeName(L); };
			auto NextLook = [](EOKSceneLook L, bool bFixed) { const TArray<EOKSceneLook> M = LookModes(bFixed); return M[(M.IndexOfByKey(L) + 1) % M.Num()]; };
		switch (BonePage)
		{
		case 0: FkPage(*O); return;
		case 1: IkPage(*O); return;
		case 2: LookPage(*O, false); return;
		case 3: LookPage(*O, true); return;
		case 4: ExpressionPage(*O); return;
		case 5: HandPage(*O); return;
		case 6: PoseFilesPage(); return;
		default: break;
		}
		switch (BonePage)
		{
		case 2:
			Label(TEXT("視線"));
			Cycle(TEXT("眼睛"), [LookName](FOKSceneObject& X) { return LookName(X.Character.EyesLook); }, [NextLook](FOKSceneObject& X) { X.Character.EyesLook = NextLook(X.Character.EyesLook, X.Character.FixedEyes.Num() == 12); });
			Label(TEXT("注視點（cm，角色空間）"));
			for (int32 Axis = 0; Axis < 3; ++Axis)
				Float(FString(TEXT("XYZ")).Mid(Axis, 1), [Axis](FOKSceneObject& X) { return float(X.Character.LookPoint[Axis]); }, [Axis](FOKSceneObject& X, float V) { X.Character.LookPoint[Axis] = V; }, -1000.f, 1000.f, 1.f);
			break;
		case 3:
			Label(TEXT("頸部"));
			Cycle(TEXT("脖子"), [LookName](FOKSceneObject& X) { return LookName(X.Character.NeckLook); }, [NextLook](FOKSceneObject& X) { X.Character.NeckLook = NextLook(X.Character.NeckLook, X.Character.FixedNeck.Num() == 2); });
			break;
		case 4:
			Label(TEXT("表情（-1 照卡片）"));
			Float(TEXT("眉"), [](FOKSceneObject& X) { return float(X.Character.EyebrowPattern); }, [](FOKSceneObject& X, float V) { X.Character.EyebrowPattern = FMath::RoundToInt(V); }, -1.f, 40.f, 1.f);
			Float(TEXT("眼"), [](FOKSceneObject& X) { return float(X.Character.EyesPattern); }, [](FOKSceneObject& X, float V) { X.Character.EyesPattern = FMath::RoundToInt(V); }, -1.f, 40.f, 1.f);
			Float(TEXT("嘴"), [](FOKSceneObject& X) { return float(X.Character.MouthPattern); }, [](FOKSceneObject& X, float V) { X.Character.MouthPattern = FMath::RoundToInt(V); }, -1.f, 40.f, 1.f);
			Float(TEXT("張嘴"), [](FOKSceneObject& X) { return X.Character.MouthOpen; }, [](FOKSceneObject& X, float V) { X.Character.MouthOpen = V; }, -1.f, 1.f, 0.05f);
			break;
		case 5:
			Label(TEXT("手型（-1 照動畫）"));
			Float(TEXT("左手"), [](FOKSceneObject& X) { return float(X.Character.HandLeft); }, [](FOKSceneObject& X, float V) { X.Character.HandLeft = FMath::RoundToInt(V); }, -1.f, 40.f, 1.f);
			Float(TEXT("右手"), [](FOKSceneObject& X) { return float(X.Character.HandRight); }, [](FOKSceneObject& X, float V) { X.Character.HandRight = FMath::RoundToInt(V); }, -1.f, 40.f, 1.f);
			break;
		default: PoseFiles(); break;
		}
	}

	/** Character loader: the cards of Content/CharacterCards; add one or replace the selected character's card. */
	void CharacterLoader()
	{
		using namespace OKStudioStyle;
		Label(FString::Printf(TEXT("角色卡（%d 張）"), Cards.Num()));
		Props->AddSlot().AutoHeight().MaxHeight(300.f)
		[
			SNew(SListView<TSharedPtr<FString>>).ListItemsSource(&Cards).SelectionMode(ESelectionMode::Single)
			.OnGenerateRow_Lambda([this](TSharedPtr<FString> C, const TSharedRef<STableViewBase>& Owner)
			{
				const int32 Index = Cards.IndexOfByKey(C);
				return SNew(STableRow<TSharedPtr<FString>>, Owner)[SNew(STextBlock).Font(Font(11.f)).ColorAndOpacity(Index == LoaderCard ? OKStudioStyle::On() : OKStudioStyle::Text()).Text(FText::FromString(FPaths::GetBaseFilename(*C)))];
			})
			.OnMouseButtonClick_Lambda([this](TSharedPtr<FString> C) { LoaderCard = Cards.IndexOfByKey(C); DeferRebuild(); })
		];
		Props->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 0.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("讀取")), Cmd(TEXT("add.character")), 160.f, 22.f)]
			+ SHorizontalBox::Slot().AutoWidth().Padding(6.f, 0.f)[Button(FText::FromString(TEXT("替換選中角色")), [this]
			{
				FOKSceneObject* X = Obj();
				if (!X || X->Kind != EOKSceneObjectKind::Character || !Cards.IsValidIndex(LoaderCard)) return;
				X->Character.Card = *Cards[LoaderCard]; X->Name = FPaths::GetBaseFilename(X->Character.Card); Changed(); DeferRebuild();
			}, 160.f, 22.f)]
		];
	}

	/** Item catalogue: a search box, then group, category and item columns (or the matches of the search). Left click adds
	 *  the item (or changes the selected item), middle click adds it under the selection; resting on an item shows its
	 *  full name and a picture of it. */
	void ItemCatalog()
	{
		using namespace OKStudioStyle;
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		if (!C.bLoaded) { Label(C.Error); return; }
		// 定位當前: the selected item's group and category, its row scrolled into view.
		Props->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
		[OKStudioStyle::Button(FText::FromString(TEXT("定位當前道具")), [this]
		{
			const FOKSceneObject* X = Obj();
			if (!X || X->Kind != EOKSceneObjectKind::Item || X->Item.No < 0) { SetStatus(TEXT("請先選取一個目錄道具")); return; }
			BrowseGroup = X->Item.Group; BrowseCategory = X->Item.Category; ItemSearch.Reset(); bItemLocate = true; DeferRebuild();
		}, 0.f, 18.f, false, 10.f)];
		Props->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
		[
			SNew(SBox).HeightOverride(18.f)
			[
				SNew(SEditableTextBox).Style(&TextBoxStyle()).HintText(FText::FromString(TEXT("搜尋道具（Enter；空格＝且，-詞＝排除）"))).Text(FText::FromString(ItemSearch))
				.OnTextCommitted_Lambda([this](const FText& T, ETextCommit::Type) { ItemSearch = T.ToString(); DeferRebuild(); })
			]
		];
		if (BrowseGroup < 0 && C.Groups.Num()) BrowseGroup = C.Groups[0].Id;
		const TArray<const FOKStudioCatalogGroup*> Cats = C.CategoriesOf(BrowseGroup);
		if (!Cats.ContainsByPredicate([this](const FOKStudioCatalogGroup* G) { return G->Id == BrowseCategory; })) BrowseCategory = Cats.Num() ? Cats[0]->Id : -1;
		GroupOptions.Reset(); for (const FOKStudioCatalogGroup& G : C.Groups) GroupOptions.Add(MakeShared<int32>(G.Id));
		CategoryOptions.Reset(); for (const FOKStudioCatalogGroup* G : Cats) CategoryOptions.Add(MakeShared<int32>(G->Id));
		// Items: of the category, or every match of the search (as indices into the catalogue).
		ItemOptions.Reset();
		if (!ItemSearch.IsEmpty())
		{
			for (const FHit& H : SearchCatalog(ItemSearch, { TEXT("item") }, 400))
			{
				TArray<FString> P; H.Key.Mid(5).ParseIntoArray(P, TEXT("/"));
				if (P.Num() != 3) continue;
				const FOKStudioCatalogItem* I = C.FindItem(FCString::Atoi(*P[0]), FCString::Atoi(*P[1]), FCString::Atoi(*P[2]));
				if (I) ItemOptions.Add(MakeShared<int32>(int32(I - C.Items.GetData())));
			}
		}
		else for (const FOKStudioCatalogItem* I : C.ItemsIn(BrowseGroup, BrowseCategory)) ItemOptions.Add(MakeShared<int32>(int32(I - C.Items.GetData())));
		auto Column = [this](float Width, TArray<TSharedPtr<int32>>* Options, TFunction<FString(int32)> Name, TFunction<bool(int32)> IsOn, TFunction<void(int32)> Pick)
		{
			return SNew(SBox).WidthOverride(Width).HeightOverride(470.f)
			[
				SNew(SBorder).BorderImage(Brush(ListArea())).Padding(1.f)
				[
					SNew(SListView<TSharedPtr<int32>>).ListItemsSource(Options).SelectionMode(ESelectionMode::None)
					.OnGenerateRow_Lambda([Name, IsOn, Pick](TSharedPtr<int32> V, const TSharedRef<STableViewBase>& Owner)
					{
						const int32 Value = *V;
						return SNew(STableRow<TSharedPtr<int32>>, Owner).Style(&RowStyle()).Padding(FMargin(0.f, 0.f, 0.f, 1.f))
						[
							Fill(IsOn(Value), RowFill(), SNew(SButton).ButtonStyle(&FlatButton()).ContentPadding(FMargin(2.f, 0.f))
							.OnClicked_Lambda([Pick, Value] { Pick(Value); return FReply::Handled(); }).ToolTipText(FText::FromString(Name(Value)))
							[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis).AddMetaData<FTagMetaData>(TEXT("Ellipsis")).Text(FText::FromString(Name(Value)))])
						];
					})
				]
			];
		};
		auto GroupName = [](int32 Id) { const FOKStudioCatalogGroup* G = FOKStudioCatalog::Get().Groups.FindByPredicate([Id](const FOKStudioCatalogGroup& X) { return X.Id == Id; }); return G ? G->Name : FString(); };
		auto CategoryName = [this](int32 Id) { const int32 Group = BrowseGroup; const FOKStudioCatalogGroup* G = FOKStudioCatalog::Get().Categories.FindByPredicate([Id, Group](const FOKStudioCatalogGroup& X) { return X.Id == Id && X.Group == Group; }); return G ? G->Name : FString(); };
		// The item column: hover for the name and a picture, left click adds, middle click adds under the selection.
		TSharedRef<SWidget> Items = SNew(SBox).WidthOverride(ItemSearch.IsEmpty() ? 226.f : 420.f).HeightOverride(470.f)
		[
			SNew(SBorder).BorderImage(Brush(ListArea())).Padding(1.f)
			[
				SAssignNew(ItemCatalogList, SListView<TSharedPtr<int32>>).ListItemsSource(&ItemOptions).SelectionMode(ESelectionMode::None)
				.OnGenerateRow_Lambda([this](TSharedPtr<int32> V, const TSharedRef<STableViewBase>& Owner)
				{
					const FOKStudioCatalogItem& I = FOKStudioCatalog::Get().Items[*V];
					const int32 G = I.Group, Ca = I.Category, N = I.No;
					const FString Key = ItemKey(G, Ca, N);
					const bool bFavorite = FOKStudioSettings::Get().Favorites.Contains(Key);
					return SNew(STableRow<TSharedPtr<int32>>, Owner).Style(&RowStyle()).Padding(FMargin(0.f, 0.f, 0.f, 1.f))
					[
						SNew(SBorder).BorderImage(Brush(RowFill())).Padding(0.f)
						.OnMouseButtonDown_Lambda([this, G, Ca, N](const FGeometry&, const FPointerEvent& E)
						{
							if (E.GetEffectingButton() != EKeys::MiddleMouseButton) return FReply::Unhandled();
							AddItemTo(G, Ca, N, true);
							return FReply::Handled();
						})
						.ToolTip(SNew(SToolTip)
						[
							SNew(SVerticalBox)
							+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("%s　[%d/%d/%d]"), *I.Name, G, Ca, N)), 11.f)]
							+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString(TEXT("左鍵加入；Shift＋左鍵替換所選道具；中鍵加到所選物件底下")), 9.f, TextHint())]
							+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f)
							[
								SNew(SBox).WidthOverride(256.f).HeightOverride(144.f)
								[
									SNew(SOverlay)
									+ SOverlay::Slot()[SNew(SImage).Image_Lambda([Key] { const FSlateBrush* B = FOKStudioThumbnails::Get().Find(Key); return B ? B : Brush(ListArea()); })]
									+ SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Center)[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([Key] { return FText::FromString(FOKStudioThumbnails::Get().Find(Key) ? FString() : FString(TEXT("預覽產生中…"))); }), 10.f, TextHint())]
								]
							]
						])
						[
							SNew(SButton).ButtonStyle(&FlatButton()).ContentPadding(FMargin(2.f, 0.f))
							.OnHovered_Lambda([this, G, Ca, N] { HoverItem = FIntVector(G, Ca, N); HoverSince = FPlatformTime::Seconds(); })
							.OnUnhovered_Lambda([this] { HoverItem = FIntVector(-1); })
							.OnClicked_Lambda([this, G, Ca, N]
							{
								// A click adds, as in HS2Studio6 (adding selects the new item, so replacing on a plain click
								// turned a second click into a swap, U97); Shift+click puts it in place of the selected item.
								const FOKSceneObject* X = Obj();
								const bool bReplace = FSlateApplication::Get().GetModifierKeys().IsShiftDown();
								if (!bReplace || !X || X->Kind != EOKSceneObjectKind::Item) AddItemTo(G, Ca, N, false);
								else { PickItem(G, Ca, N); FOKStudioSettings::Get().UseRecent(ItemKey(G, Ca, N)); }
								return FReply::Handled();
							})
							[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(bFavorite ? FLinearColor(1.f, 0.85f, 0.3f) : OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis).AddMetaData<FTagMetaData>(TEXT("Ellipsis")).Text(FText::FromString(I.Name))]
						]
					];
				})
			]
		];
		if (ItemSearch.IsEmpty())
			Props->AddSlot().AutoHeight()
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth()[Column(90.f, &GroupOptions, GroupName, [this](int32 V) { return V == BrowseGroup; }, [this](int32 V) { BrowseGroup = V; BrowseCategory = -1; DeferRebuild(); })]
				+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Column(100.f, &CategoryOptions, CategoryName, [this](int32 V) { return V == BrowseCategory; }, [this](int32 V) { BrowseCategory = V; DeferRebuild(); })]
				+ SHorizontalBox::Slot().AutoWidth()[Items]
			];
		else Props->AddSlot().AutoHeight()[Items];
		Label(FString::Printf(TEXT("%d 個道具；左鍵加入、中鍵加為子物件"), ItemOptions.Num()));
		if (bItemLocate && ItemCatalogList)
		{
			bItemLocate = false;
			ItemLocated.Reset();
			if (const FOKSceneObject* X = Obj())
				for (const TSharedPtr<int32>& V : ItemOptions)
				{
					const FOKStudioCatalogItem& I = C.Items[*V];
					if (I.Group == X->Item.Group && I.Category == X->Item.Category && I.No == X->Item.No) { ItemCatalogList->RequestScrollIntoView(V); ItemLocated = FString::Printf(TEXT("%d/%d/%d"), I.Group, I.Category, I.No); break; }
				}
		}
	}

	/** Light catalogue: add a directional, point, spot or area light. */
	void LightCatalog()
	{
		using namespace OKStudioStyle;
		static const TCHAR* Names[] = { TEXT("方向光"), TEXT("點光源"), TEXT("聚光燈"), TEXT("面光源") };
		static const TCHAR* Args[] = { TEXT("directional"), TEXT("point"), TEXT("spot"), TEXT("area") };
		for (int32 I = 0; I < 4; ++I)
			Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(Names[I]), Cmd(TEXT("add.light"), Args[I]), 196.f, 22.f)];
		int32 Lights = 0;
		if (Game.IsValid()) for (const FOKSceneObject& O : Game->Document->Objects) Lights += O.Kind == EOKSceneObjectKind::Light ? 1 : 0;
		Label(FString::Printf(TEXT("目前燈光：%d"), Lights));
	}

	/** Camera: the view in use, scene cameras, view presets, the ten bookmarks, screenshots. */
	void CameraPage()
	{
		using namespace OKStudioStyle;
		const FOKSceneObject* Active = Game.IsValid() ? Game->Document->Find(Game->Document->ActiveCamera) : nullptr;
		Label(TEXT("目前視角：") + (Active ? Active->Name : FString(TEXT("自由視角"))));
		auto Buttons = [this](std::initializer_list<TPair<const TCHAR*, const TCHAR*>> List, float Height = 20.f)
		{
			TSharedRef<SHorizontalBox> Box = SNew(SHorizontalBox);
			for (const TPair<const TCHAR*, const TCHAR*>& B : List)
				Box->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[SNew(SBox).ToolTipText(FText::FromString(Tip(B.Key, B.Value)))[Button(FText::FromString(B.Key), Cmd(B.Value), 0.f, Height, false, 10.f)]];
			Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[Box];
		};
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("啟用 MMD 系統鏡頭")), Cmd(TEXT("camera.mmd")), 0.f, 20.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->Document->ActiveCamera >= 0 && Game->Document->ActiveCamera == Game->FindMmdCameraId(false); }))]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("MMD 導演／設定")), Cmd(TEXT("toggle.mmd")), 0.f, 20.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("mmd")); }))]
		];
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("使用選中相機")), Cmd(TEXT("camera.use")), 0.f, 20.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("自由視角")), Cmd(TEXT("camera.free")), 0.f, 20.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->Document->ActiveCamera < 0; }))]
		];
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
			[CheckBox(TEXT("鎖定目前相機（防止滑鼠拖曳視角時脫離）"), [this] { return Game.IsValid() && Game->bLockActiveCamera; }, [this](bool B) { if (Game.IsValid()) Game->bLockActiveCamera = B; })];
		Buttons({ { TEXT("從視角建相機"), TEXT("camera.fromview") }, { TEXT("視角存入所選"), TEXT("camera.store") }, { TEXT("下一相機"), TEXT("camera.next") } });
		if (const FOKSceneObject* O = Obj(); O && O->Kind == EOKSceneObjectKind::Camera)
		{
			Float(TEXT("視野角度"), [](FOKSceneObject& X) { return X.Camera.Fov; }, [](FOKSceneObject& X, float V) { X.Camera.Fov = V; }, 5.f, 170.f, 1.f);
			Float(TEXT("近面 cm"), [](FOKSceneObject& X) { return X.Camera.Near; }, [](FOKSceneObject& X, float V) { X.Camera.Near = FMath::Max(V, 0.f); }, 0.f, 500.f, 0.5f);
			Float(TEXT("遠面 cm（0 無）"), [](FOKSceneObject& X) { return X.Camera.Far; }, [](FOKSceneObject& X, float V) { X.Camera.Far = FMath::Max(V, 0.f); }, 0.f, 1000000.f, 100.f);
			Check(TEXT("正交"), [](FOKSceneObject& X) { return X.Camera.bOrtho; }, [](FOKSceneObject& X, bool V) { X.Camera.bOrtho = V; });
			Float(TEXT("正交寬度 cm"), [](FOKSceneObject& X) { return X.Camera.OrthoWidth; }, [](FOKSceneObject& X, float V) { X.Camera.OrthoWidth = FMath::Max(V, 1.f); }, 1.f, 100000.f, 5.f);
		}
		// The free view's own lens (HS2Studio6 当前视口镜头), saved with the scene.
		if (!Active && Game.IsValid())
		{
			Label(TEXT("自由視角鏡頭"));
			auto Lens = [this]() -> FOKSceneCamera& { return Game->Document->FreeView; };
			auto Number = [this, Lens](const TCHAR* Name, float FOKSceneCamera::*Field, float Min, float Max, float Delta)
			{
				Row(Name, Spin([Lens, Field] { return Lens().*Field; }, [this, Lens, Field, Min, Max](float V) { Lens().*Field = FMath::Clamp(V, Min, Max); Changed(); }, Min, Max, Delta));
			};
			Number(TEXT("視野角度"), &FOKSceneCamera::Fov, 5.f, 170.f, 1.f);
			Number(TEXT("近面 cm"), &FOKSceneCamera::Near, 0.f, 500.f, 0.5f);
			Number(TEXT("遠面 cm（0 無）"), &FOKSceneCamera::Far, 0.f, 1000000.f, 100.f);
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[CheckBox(TEXT("正交"), [Lens] { return Lens().bOrtho; }, [this, Lens](bool B) { Lens().bOrtho = B; Changed(); })];
			Number(TEXT("正交寬度 cm"), &FOKSceneCamera::OrthoWidth, 1.f, 100000.f, 5.f);
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[Button(FText::FromString(TEXT("鏡頭重設")), [this, Lens] { Lens() = FOKSceneCamera(); Changed(); }, 0.f, 18.f, false, 10.f)];
		}
		Label(TEXT("視角"));
		Buttons({ { TEXT("聚焦所選"), TEXT("camera.focus") }, { TEXT("初始"), TEXT("camera.reset") }, { TEXT("前"), TEXT("camera.front") }, { TEXT("側"), TEXT("camera.side") }, { TEXT("上"), TEXT("camera.top") } });
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[CheckBox(TEXT("視窗格線（地面 10 m）"), [this] { return Game.IsValid() && Game->bShowGrid; }, [this](bool) { RunCommand(TEXT("view.grid")); })];
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[CheckBox(TEXT("隱藏全部輔助（把手、骨點、光源範圍）"), [this] { return Game.IsValid() && Game->bHideHelpers; }, [this](bool) { RunCommand(TEXT("view.helpers")); })];
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
			[CheckBox(TEXT("自由飛行（按住右鍵，W A S D Q E 移動）"), [] { return FOKStudioSettings::Get().bFlyMode; }, [this](bool) { RunCommand(TEXT("camera.fly")); })];
		// U276: which program's mouse and keys the view follows.
		Label(TEXT("操作模式（滑鼠視角與物件快捷鍵）"));
		{
			TSharedRef<SHorizontalBox> Schemes = SNew(SHorizontalBox);
			for (int32 I = 0; I < FOKStudioSettings::ViewSchemeCount; ++I)
				Schemes->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(FOKStudioSettings::ViewSchemeName(I)), [this, I] { RunCommand(TEXT("view.scheme"), FString::FromInt(I)); }, 0.f, 18.f,
					TAttribute<bool>::CreateLambda([I] { return FOKStudioSettings::Get().ViewScheme == I; }), 10.f)];
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[Schemes];
		}
		Label(TEXT("視角書籤（Ctrl+數字存、數字讀；存在場景裡）"));
		TSharedRef<SHorizontalBox> Marks = SNew(SHorizontalBox);
		for (int32 N = 0; N < 10; ++N)
			Marks->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
			[
				SNew(SBox).ToolTipText(FText::FromString(FString::Printf(TEXT("點：讀視角 %d；右鍵：存目前視角"), N)))
				[
					SNew(SBorder).BorderImage(Brush(FLinearColor::Transparent)).Padding(0.f)
					.OnMouseButtonDown_Lambda([this, N](const FGeometry&, const FPointerEvent& E)
					{
						if (E.GetEffectingButton() != EKeys::RightMouseButton) return FReply::Unhandled();
						RunCommand(FString::Printf(TEXT("view.save.%d"), N));
						return FReply::Handled();
					})
					[Button(FText::FromString(FString::FromInt(N)), Cmd(FString::Printf(TEXT("view.load.%d"), N)), 0.f, 20.f,
						TAttribute<bool>::CreateLambda([this, N] { return Game.IsValid() && Game->Document->Bookmarks.IsValidIndex(N) && Game->Document->Bookmarks[N].bSet; }), 10.f)]
				]
			];
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[Marks];
		Label(TEXT("截圖"));
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)[OKStudioStyle::Button(FText::FromString(Tip(TEXT("截圖…"), TEXT("app.screenshot"))), Cmd(TEXT("app.screenshot")), 0.f, 22.f)];
	}

	/** KK Studio pose files (UserData/Studio/pose): load one, or save the selected character's FK. */
	void PoseFiles()
	{
		// KK Studio pose files (UserData/Studio/pose).
		PoseOptions.Reset();
		for (const FString& F : FOKStudioPose::Files()) PoseOptions.Add(MakeShared<FString>(F));
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f)
			[
				SNew(SComboBox<TSharedPtr<FString>>).OptionsSource(&PoseOptions)
				.OnGenerateWidget_Lambda([](TSharedPtr<FString> F) { return SNew(STextBlock).Text(FText::FromString(FPaths::GetBaseFilename(*F))); })
				.OnSelectionChanged_Lambda([this](TSharedPtr<FString> F, ESelectInfo::Type Info) { if (F && Info != ESelectInfo::Direct) LoadPose(*F); })
				[SNew(STextBlock).OverflowPolicy(ETextOverflowPolicy::Ellipsis).AddMetaData<FTagMetaData>(TEXT("Ellipsis")).Text(FText::FromString(FString::Printf(TEXT("讀 KK 姿勢（%d）"), PoseOptions.Num())))]
			]
			+ SHorizontalBox::Slot().AutoWidth().Padding(1.f)[SNew(SButton).Text(FText::FromString(TEXT("存成 KK 姿勢"))).OnClicked_Lambda([this]
			{
				if (FOKSceneObject* X = Obj())
				{
					const FString Name = FDateTime::Now().ToString(TEXT("%Y_%m%d_%H%M_%S"));
					SavePose(FOKStudioPose::Directory() / Name + TEXT(".dat"), Name);
				}
				return FReply::Handled();
			})]
		];
	}

	/** Studio FK of a character: pick a bone (the Studio FK list), then its local rotation (Unity Euler degrees). */
	void FkProperties(const FOKSceneObject& O)
	{
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		Label(FString::Printf(TEXT("FK（%d 根骨骼有設定）"), O.Character.Fk.Num()));
		if (C.FkBones.IsEmpty()) { Label(TEXT("基礎庫沒有 FK 骨骼清單")); return; }
		if (!C.FindFkBone(FkBone)) FkBone = C.FkBones[0].Bone;
		FkOptions.Reset();
		// Main skeleton first, then the optional parts.
		for (int32 Op = 0; Op < 2; ++Op) for (int32 I = 0; I < C.FkBones.Num(); ++I) if ((C.FkBones[I].Op == 0) == (Op == 0)) FkOptions.Add(MakeShared<int32>(I));
		auto BoneLabel = [](int32 I)
		{
			const FOKStudioCatalog& Cat = FOKStudioCatalog::Get();
			return Cat.FkBones.IsValidIndex(I) ? FString::Printf(TEXT("%s %s"), *Cat.FkBones[I].Name, *Cat.FkBones[I].Bone) : FString();
		};
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SComboBox<TSharedPtr<int32>>).OptionsSource(&FkOptions)
			.OnGenerateWidget_Lambda([BoneLabel](TSharedPtr<int32> I) { return SNew(STextBlock).Text(FText::FromString(BoneLabel(*I))); })
			.OnSelectionChanged_Lambda([this](TSharedPtr<int32> I, ESelectInfo::Type Info) { if (I && Info != ESelectInfo::Direct) { FkBone = FOKStudioCatalog::Get().FkBones[*I].Bone; DeferRebuild(); } })
			[SNew(STextBlock).Text_Lambda([this, BoneLabel] { const FOKStudioCatalog& Cat = FOKStudioCatalog::Get(); return FText::FromString(BoneLabel(Cat.FkBones.IndexOfByPredicate([this](const FOKStudioFkBone& B) { return B.Bone == FkBone; }))); })]
		];
		if (Game.IsValid() && !Game->GuideBone.IsEmpty()) Game->GuideBone = FkBone;
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SCheckBox)
			.IsChecked_Lambda([this] { return Game.IsValid() && !Game->GuideBone.IsEmpty() ? ECheckBoxState::Checked : ECheckBoxState::Unchecked; })
			.OnCheckStateChanged_Lambda([this](ECheckBoxState S) { if (Game.IsValid()) Game->GuideBone = S == ECheckBoxState::Checked ? FkBone : FString(); })
			[SNew(STextBlock).Text(FText::FromString(TEXT("用 3D 把手轉這根骨骼"))).ColorAndOpacity(FLinearColor::White)]
		];
		for (int32 Axis = 0; Axis < 3; ++Axis)
		{
			Float(FString(TEXT("XYZ")).Mid(Axis, 1),
				[this, Axis](FOKSceneObject& X) { return float(CurrentFk(X)[Axis]); },
				[this, Axis](FOKSceneObject& X, float V) { FVector E = CurrentFk(X); E[Axis] = V; SetFk(X, FkBone, E); }, -180.f, 180.f, 0.5f);
		}
		Props->AddSlot().AutoHeight().Padding(0.f, 2.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth().Padding(1.f)[SNew(SButton).Text(FText::FromString(TEXT("取目前姿勢"))).OnClicked_Lambda([this] { if (FOKSceneObject* X = Obj()) { SetFk(*X, FkBone, PosedEuler(*X, FkBone)); Changed(); } return FReply::Handled(); })]
			+ SHorizontalBox::Slot().AutoWidth().Padding(1.f)[SNew(SButton).Text(FText::FromString(TEXT("移除此骨"))).OnClicked_Lambda([this] { if (FOKSceneObject* X = Obj()) { X->Character.Fk.RemoveAll([this](const FOKSceneFkBone& B) { return B.Bone == FkBone; }); Changed(); DeferRebuild(); } return FReply::Handled(); })]
			+ SHorizontalBox::Slot().AutoWidth().Padding(1.f)[SNew(SButton).Text(FText::FromString(TEXT("清除 FK"))).OnClicked_Lambda([this] { if (FOKSceneObject* X = Obj()) { X->Character.Fk.Reset(); Changed(); DeferRebuild(); } return FReply::Handled(); })]
		];
	}

public:
	/** Saves the selected character's FK as a KK Studio pose file. */
	bool SavePose(const FString& Path, const FString& Name)
	{
		FOKSceneObject* X = Obj();
		FString E;
		const bool bOk = X && X->Kind == EOKSceneObjectKind::Character && FOKStudioPose::Save(Path, X->Character, Name, E);
		SetStatus(bOk ? TEXT("已存姿勢 ") + Name : (E.IsEmpty() ? FString(TEXT("請選一個角色")) : E));
		if (bOk) DeferRebuild();
		return bOk;
	}
	/** Applies a KK Studio pose file to the selected characters (U206). */
	bool LoadPose(const FString& Path)
	{
		FOKSceneObject* X = Obj();
		FString E, Name;
		const bool bOk = X && X->Kind == EOKSceneObjectKind::Character && FOKStudioPose::Load(Path, X->Character, E, &Name);
		int32 Others = 0;
		if (bOk) EachSelectedCharacter([X, &Path, &Others](FOKSceneObject& Y) { FString Error; Others += &Y != X && FOKStudioPose::Load(Path, Y.Character, Error, nullptr); });
		SetStatus(bOk ? (Others ? FString::Printf(TEXT("%d 個角色套用姿勢 %s"), Others + 1, *Name) : FString::Printf(TEXT("已套用姿勢 %s（%d 根 FK 骨骼）"), *Name, X->Character.Fk.Num())) : (E.IsEmpty() ? FString(TEXT("請選一個角色")) : E));
		if (bOk) { Changed(); DeferRebuild(); }
		return bOk;
	}

private:
	TArray<TSharedPtr<FString>> PoseOptions;

	/** Studio animations of the OK animation library: Studio or H motion, group, category, then the motion. */
	void AnimBrowser(const FOKSceneObject& O)
	{
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		const FOKStudioAnim* Current = O.Character.StudioAnimeNo >= 0 ? C.FindAnim(O.Character.StudioAnimeKind, O.Character.StudioAnimeGroup, O.Character.StudioAnimeCategory, O.Character.StudioAnimeNo) : nullptr;
		Label(TEXT("Studio 動畫：") + (Current ? FOKStudioCatalog::ZhName(Current->Name) : FString(TEXT("（無）"))));
		if (C.Anims.IsEmpty()) { Label(TEXT("基礎庫沒有 Studio 動畫（studio_anims.json）")); return; }
		// Show the playing motion's group when it changes (not on every rebuild: a kind or group picked by hand stays).
		if (Current && AnimSyncedTo != Current) { AnimKind = Current->Kind; AnimGroup = Current->Group; AnimCategory = Current->Category; }
		AnimSyncedTo = Current;
		// Groups and categories that have converted motions of this kind (and of the picked sex: either-sex motions show in every tab but 共用 shows only them).
		auto Shown = [this](const FOKStudioAnim& A) { return A.Kind == AnimKind && !A.File.IsEmpty() && (AnimSex < 0 || A.Sex == AnimSex || (AnimSex > 0 && A.Sex == 0)) && (!bAnimPairsOnly || HasPartner(A)); };
		TSet<int32> Groups;
		for (const FOKStudioAnim& A : C.Anims) if (Shown(A)) Groups.Add(A.Group);
		if (!Groups.Contains(AnimGroup) && Groups.Num()) AnimGroup = *Groups.CreateConstIterator();
		TSet<int32> Cats;
		for (const FOKStudioAnim& A : C.Anims) if (Shown(A) && A.Group == AnimGroup) Cats.Add(A.Category);
		if (!Cats.Contains(AnimCategory) && Cats.Num()) AnimCategory = *Cats.CreateConstIterator();
		AnimGroupOptions.Reset(); for (int32 G : Groups) AnimGroupOptions.Add(MakeShared<int32>(G));
		AnimGroupOptions.Sort([](const TSharedPtr<int32>& A, const TSharedPtr<int32>& B) { return *A < *B; });
		AnimCategoryOptions.Reset(); for (int32 K : Cats) AnimCategoryOptions.Add(MakeShared<int32>(K));
		AnimCategoryOptions.Sort([](const TSharedPtr<int32>& A, const TSharedPtr<int32>& B) { return *A < *B; });
		auto GroupLabel = [](int32 G) { const FOKStudioCatalogGroup* X = FOKStudioCatalog::Get().AnimGroups.FindByPredicate([G](const FOKStudioCatalogGroup& Y) { return Y.Id == G; }); return X ? FOKStudioCatalog::ZhName(X->Name) : FString(); };
		auto CategoryLabel = [](int32 G, int32 K) { const FOKStudioCatalogGroup* X = FOKStudioCatalog::Get().AnimCategories.FindByPredicate([G, K](const FOKStudioCatalogGroup& Y) { return Y.Group == G && Y.Id == K; }); return X ? FOKStudioCatalog::ZhName(X->Name) : FString(); };
		auto GroupName = [GroupLabel](int32 G) { const FString N = GroupLabel(G); return N.IsEmpty() ? FString::FromInt(G) : FString::Printf(TEXT("%d %s"), G, *N); };
		auto CategoryName = [this, CategoryLabel](int32 K) { const FString N = CategoryLabel(AnimGroup, K); return N.IsEmpty() ? FString::FromInt(K) : FString::Printf(TEXT("%d %s"), K, *N); };
		// A search (spaces: and; -word: exclude) runs over every motion of the kind, by its name and its group and category names.
		TArray<FString> Include, Exclude;
		{ TArray<FString> Words; AnimSearch.ParseIntoArrayWS(Words); for (const FString& W : Words) (W.StartsWith(TEXT("-")) && W.Len() > 1 ? Exclude : Include).Add(W.StartsWith(TEXT("-")) && W.Len() > 1 ? W.Mid(1) : W); }
		AnimOptions.Reset();
		for (int32 I = 0; I < C.Anims.Num(); ++I)
		{
			const FOKStudioAnim& A = C.Anims[I];
			if (!Shown(A)) continue;
			if (AnimSearch.IsEmpty()) { if (A.Group == AnimGroup && A.Category == AnimCategory) AnimOptions.Add(MakeShared<int32>(I)); continue; }
			// Both the name shown and the catalogue's (U217).
			const FOKStudioCatalogGroup* RawGroup = C.AnimGroups.FindByPredicate([&A](const FOKStudioCatalogGroup& Y) { return Y.Id == A.Group; });
			const FOKStudioCatalogGroup* RawCategory = C.AnimCategories.FindByPredicate([&A](const FOKStudioCatalogGroup& Y) { return Y.Group == A.Group && Y.Id == A.Category; });
			const FString Text = A.Name + TEXT(" ") + FOKStudioCatalog::ZhName(A.Name) + TEXT(" ") + GroupLabel(A.Group) + TEXT(" ") + CategoryLabel(A.Group, A.Category)
				+ TEXT(" ") + (RawGroup ? RawGroup->Name : FString()) + TEXT(" ") + (RawCategory ? RawCategory->Name : FString());
			if (Include.ContainsByPredicate([&Text](const FString& W) { return !Text.Contains(W); }) || Exclude.ContainsByPredicate([&Text](const FString& W) { return Text.Contains(W); })) continue;
			AnimOptions.Add(MakeShared<int32>(I));
		}
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("Studio 動作")), [this] { AnimKind = 0; DeferRebuild(); }, 0.f, 18.f, AnimKind == 0, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("H 動作")), [this] { AnimKind = 1; DeferRebuild(); }, 0.f, 18.f, AnimKind == 1, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[OKStudioStyle::Button(FText::FromString(TEXT("停止動畫")), [this] { if (Obj()) { EachSelectedCharacter([](FOKSceneObject& X) { X.Character.StudioAnimeNo = -1; }); Changed(); DeferRebuild(); } }, 0.f, 18.f, false, 10.f)]
		];
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("定位當前")), [this] { LocateAnim(); }, 0.f, 18.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[OKStudioStyle::Button(FText::FromString(TEXT("動畫控制器")), [this] { RunCommand(TEXT("app.animcontrol")); }, 0.f, 18.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("animctl")); }), 10.f)]
			// The H partner in one click: the other sex's motion on the other character, at this one's place.
			// Pressable whenever a character is selected (U117): when it cannot pair, the status line says why (it was grey without a word).
			+ SHorizontalBox::Slot().FillWidth(1.f)[OKStudioStyle::Button(FText::FromString(TEXT("配給對方")), [this] { RunCommand(TEXT("anim.partner")); }, 0.f, 18.f, false, 10.f, OKStudioStyle::ButtonFill(),
				TAttribute<bool>::CreateLambda([this] { const FOKSceneObject* X = Obj(); return X && X->Kind == EOKSceneObjectKind::Character; }))]
		];
		{
			TSharedRef<SHorizontalBox> Tabs = SNew(SHorizontalBox);
			const TCHAR* SexNames[4] = { TEXT("全部"), TEXT("女"), TEXT("男"), TEXT("共用") };
			for (int32 S = -1; S < 3; ++S)
				Tabs->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, S < 2 ? 1.f : 0.f, 0.f)[OKStudioStyle::Button(FText::FromString(SexNames[S + 1]), [this, S] { AnimSex = S; DeferRebuild(); }, 0.f, 18.f, AnimSex == S, 10.f)];
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[Tabs];
		}
		if (AnimKind == 1) Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[CheckBox(TEXT("只看雙人（有對方動作，清單標「（雙人）」）"), [this] { return bAnimPairsOnly; }, [this](bool B) { bAnimPairsOnly = B; DeferRebuild(); })];
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SEditableTextBox).Style(&OKStudioStyle::TextBoxStyle()).HintText(FText::FromString(TEXT("搜尋動作（Enter；空格＝且，-詞＝排除）"))).Text(FText::FromString(AnimSearch))
			.OnTextCommitted_Lambda([this](const FText& T, ETextCommit::Type) { AnimSearch = T.ToString(); DeferRebuild(); })
		];
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("%d 個動作%s"), AnimOptions.Num(), AnimSearch.IsEmpty() ? TEXT("") : TEXT("（搜尋結果，跨分組）"))), 10.f, OKStudioStyle::TextHint())];
		auto Combo = [this](TArray<TSharedPtr<int32>>* Options, TFunction<FString(int32)> Show, TFunction<int32()> Current, TFunction<void(int32)> Pick)
		{
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
			[
				SNew(SComboBox<TSharedPtr<int32>>).OptionsSource(Options)
				.OnGenerateWidget_Lambda([Show](TSharedPtr<int32> V) { return SNew(STextBlock).Text(FText::FromString(Show(*V))); })
				.OnSelectionChanged_Lambda([Pick](TSharedPtr<int32> V, ESelectInfo::Type Info) { if (V && Info != ESelectInfo::Direct) Pick(*V); })
				[SNew(STextBlock).Text_Lambda([Show, Current] { return FText::FromString(Show(Current())); })]
			];
		};
		if (AnimSearch.IsEmpty())
		{
			Combo(&AnimGroupOptions, GroupName, [this] { return AnimGroup; }, [this](int32 V) { AnimGroup = V; AnimCategory = -1; DeferRebuild(); });
			Combo(&AnimCategoryOptions, CategoryName, [this] { return AnimCategory; }, [this](int32 V) { AnimCategory = V; DeferRebuild(); });
		}
		// U182: eleven rows of 12 px in a window with the whole height free.
		Props->AddSlot().AutoHeight().MaxHeight(325.f).Padding(0.f, 2.f)
		[
			SAssignNew(AnimList, SListView<TSharedPtr<int32>>).ListItemsSource(&AnimOptions).SelectionMode(ESelectionMode::Single)
			.OnGenerateRow_Lambda([this, GroupLabel, CategoryLabel](TSharedPtr<int32> I, const TSharedRef<STableViewBase>& Owner)
			{
				const FOKStudioAnim& A = FOKStudioCatalog::Get().Anims[*I];
				const FOKSceneObject* X = Obj();
				const bool bCurrent = X && X->Character.StudioAnimeNo == A.No && X->Character.StudioAnimeKind == A.Kind && X->Character.StudioAnimeGroup == A.Group && X->Character.StudioAnimeCategory == A.Category;
				// Search hits come from every group: each says where it is.
				const FString Where = AnimSearch.IsEmpty() ? FString() : FString::Printf(TEXT("　· %s／%s"), *GroupLabel(A.Group), *CategoryLabel(A.Group, A.Category));
				// A motion that has the other sex's side is marked (U117): 配給對方 works from it.
				const TCHAR* Pair = A.Kind == 1 && HasPartner(A) ? TEXT("（雙人）") : TEXT("");
				// The same 10 pt as the other lists (U124: it took the default, a size larger).
				return SNew(STableRow<TSharedPtr<int32>>, Owner).Padding(FMargin(2.f, 3.f))[SNew(STextBlock).Font(OKStudioStyle::Font(10.f)).ColorAndOpacity(bCurrent ? FLinearColor::Yellow : FLinearColor::White).Text(FText::FromString(FOKStudioCatalog::ZhName(A.Name) + Pair + Where))];
			})
			.OnMouseButtonClick_Lambda([this](TSharedPtr<int32> I) { if (I) PickAnim(*I); })
		];
		// 定位當前: the playing motion scrolled into view, picked in the list.
		if (bAnimLocate && AnimList && Current)
		{
			bAnimLocate = false;
			for (const TSharedPtr<int32>& I : AnimOptions)
				if (&C.Anims[*I] == Current) { AnimList->RequestScrollIntoView(I); AnimList->SetSelection(I, ESelectInfo::Direct); break; }
		}
	}

public:
	bool ChairPicking() const { return bChairPick; }
	/** The click after 坐下: the selected character onto the chair there. */
	void PickChairAt(const FVector2D& Position)
	{
		bChairPick = false;
		const FOKSceneObject* X = Obj();
		FOKChair Chair;
		if (!X || X->Kind != EOKSceneObjectKind::Character) { SetStatus(TEXT("先選一個角色")); return; }
		if (!Game->ChairAt(Position, Chair)) { SetStatus(TEXT("這裡沒有認得的座位：地圖的椅子要是獨立的部件，也可以加椅子、沙發道具")); return; }
		if (!Game->SeatAt(X->Id, Chair)) { SetStatus(TEXT("這個角色動不了（鎖定中？）")); return; }
		// A motion of the chair category stays; anything else takes the first sitting motion there.
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		const auto InChair = [&C](const FOKStudioAnim& A)
		{
			const FOKStudioCatalogGroup* K = C.AnimCategories.FindByPredicate([&A](const FOKStudioCatalogGroup& Y) { return Y.Group == A.Group && Y.Id == A.Category; });
			return K && K->Name.Contains(TEXT("椅子"));
		};
		const FOKStudioAnim* Playing = X->Character.StudioAnimeNo >= 0 ? C.FindAnim(X->Character.StudioAnimeKind, X->Character.StudioAnimeGroup, X->Character.StudioAnimeCategory, X->Character.StudioAnimeNo) : nullptr;
		int32 Sitting = INDEX_NONE;
		if (!Playing || !InChair(*Playing))
			for (int32 I = 0; I < C.Anims.Num() && Sitting == INDEX_NONE; ++I)
				if (C.Anims[I].Kind == 0 && C.Anims[I].Sex == 0 && !C.Anims[I].File.IsEmpty() && InChair(C.Anims[I])) Sitting = I;
		if (Sitting != INDEX_NONE) PickAnim(Sitting);
		else Changed();
		SitId = X->Id;
		SitChair = Chair;
		SitAt = FPlatformTime::Seconds() + 0.5; // the motion is on by then
	}
	/** Plays catalogue animation `Index` on the selected character. */
	bool PickAnim(int32 Index)
	{
		FOKSceneObject* X = Obj();
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		if (!X || X->Kind != EOKSceneObjectKind::Character || !C.Anims.IsValidIndex(Index) || C.Anims[Index].File.IsEmpty()) return false;
		const FOKStudioAnim& A = C.Anims[Index];
		int32 Applied = 0;
		bool bHeld = false;
		EachSelectedCharacter([&A, &Applied, &bHeld](FOKSceneObject& Y)
		{
			Y.Character.StudioAnimeKind = A.Kind; Y.Character.StudioAnimeGroup = A.Group; Y.Character.StudioAnimeCategory = A.Category; Y.Character.StudioAnimeNo = A.No; Y.Character.AnimFile.Reset();
			Y.Character.Time = 0.f;
			bHeld |= Y.Character.Speed <= 0.f;
			++Applied;
		});
		Changed();
		DeferRebuild();
		// The status line says what was applied (U106): it kept 「加入角色 …」 from before. U193: an imported scene's
		// characters are often at speed 0, and the new motion then looked as if it had not taken.
		const FString Who = Applied > 1 ? FString::Printf(TEXT("%d 個角色"), Applied) : X->Name;
		SetStatus(FString::Printf(TEXT("%s 套用動作 %s%s"), *Who, *FOKStudioCatalog::ZhName(A.Name), bHeld ? TEXT("（動畫速度 0，定格在第一幀）") : TEXT("")));
		return true;
	}
	/** The other side of the selected character's H motion (女H挿入／騎乗位／弱ループ → 男H挿入／騎乗位／弱ループ): the
	 *  catalogue motion of the same category, number and name for the other sex. */
	/** Whether a motion has the other sex's side (PartnerAnim's rule), from an index of the catalogue built once. */
	static bool HasPartner(const FOKStudioAnim& A)
	{
		if (A.Sex == 0) return false;
		static TMap<FString, int32> Sexes;
		static int32 Built = -1;
		const TArray<FOKStudioAnim>& All = FOKStudioCatalog::Get().Anims;
		auto Key = [](const FOKStudioAnim& X) { return FString::Printf(TEXT("%d|%d|%d|%s"), X.Kind, X.Category, X.No, *X.Name); };
		if (Built != All.Num())
		{
			Sexes.Reset();
			for (const FOKStudioAnim& X : All) if (X.Sex != 0 && !X.File.IsEmpty()) Sexes.FindOrAdd(Key(X)) |= 1 << FMath::Clamp(X.Sex, 0, 7);
			Built = All.Num();
		}
		const int32* Mask = Sexes.Find(Key(A));
		return Mask && (*Mask & ~(1 << FMath::Clamp(A.Sex, 0, 7))) != 0;
	}
	static const FOKStudioAnim* PartnerAnim(const FOKSceneCharacter& C)
	{
		const FOKStudioAnim* A = C.StudioAnimeNo >= 0 ? FOKStudioCatalog::Get().FindAnim(C.StudioAnimeKind, C.StudioAnimeGroup, C.StudioAnimeCategory, C.StudioAnimeNo) : nullptr;
		if (!A || A->Sex == 0) return nullptr;
		return FOKStudioCatalog::Get().Anims.FindByPredicate([A](const FOKStudioAnim& B)
		{
			return B.Kind == A->Kind && B.Category == A->Category && B.No == A->No && B.Name == A->Name && B.Sex != 0 && B.Sex != A->Sex && !B.File.IsEmpty();
		});
	}
	/** Turns the selected characters to face each other (two selected), or the selected one to the nearest other
	 *  character (U145: facing two people meant working out yaw angles by hand). A character looks along +Y at yaw 0. */
	/** Eyes and neck on the other one's head, from where they are: the point stays when the other moves. */
	void LookEachOther()
	{
		if (!Game.IsValid() || !Game->SceneActor) return;
		UOKSceneDocument* Doc = Game->Document;
		TArray<int32> Chars;
		for (const int32 Id : Game->Selection)
			if (const FOKSceneObject* S = Doc->Find(Id); S && S->Kind == EOKSceneObjectKind::Character) Chars.Add(Id);
		if (Chars.IsEmpty()) { SetStatus(TEXT("先選一個角色")); return; }
		const int32 Turning = FMath::Min(Chars.Num(), 2);
		if (Chars.Num() == 1)
		{
			const FVector At = Doc->WorldTransform(Chars[0]).GetLocation();
			int32 Near = -1;
			double Best = TNumericLimits<double>::Max();
			for (const FOKSceneObject& S : Doc->Objects)
			{
				if (S.Id == Chars[0] || S.Kind != EOKSceneObjectKind::Character) continue;
				const double D = FVector::DistSquared2D(Doc->WorldTransform(S.Id).GetLocation(), At);
				if (D < Best) { Best = D; Near = S.Id; }
			}
			if (Near < 0) { SetStatus(TEXT("場景裡沒有另一個角色")); return; }
			Chars.Add(Near);
		}
		for (int32 K = 0; K < Turning; ++K)
		{
			FOKSceneObject* X = Doc->Find(Chars[K]);
			const AKKPreviewActor* Preview = Game->SceneActor->PreviewOf(Chars[K]);
			FVector Head;
			if (!X || !Preview || !Game->BoneAt(Chars[1 - K], TEXT("cf_j_head"), Head)) { SetStatus(TEXT("角色還沒建好")); return; }
			X->Character.LookPoint = Preview->GetActorTransform().InverseTransformPosition(Head);
			X->Character.EyesLook = X->Character.NeckLook = EOKSceneLook::Point;
		}
		Changed();
		DeferRebuild();
		SetStatus(Doc->Find(Chars[0])->Name + TEXT(" 看向 ") + Doc->Find(Chars[1])->Name + TEXT("；對方移動後要再按一次"));
	}

	void FaceEachOther()
	{
		if (!Game.IsValid()) return;
		UOKSceneDocument* Doc = Game->Document;
		TArray<int32> Chars;
		for (const int32 Id : Game->Selection)
			if (const FOKSceneObject* S = Doc->Find(Id); S && S->Kind == EOKSceneObjectKind::Character) Chars.Add(Id);
		if (Chars.IsEmpty()) { SetStatus(TEXT("先選一個角色")); return; }
		if (Chars.Num() == 1)
		{
			const FVector At = Doc->WorldTransform(Chars[0]).GetLocation();
			int32 Near = -1;
			double Best = TNumericLimits<double>::Max();
			for (const FOKSceneObject& S : Doc->Objects)
			{
				if (S.Id == Chars[0] || S.Kind != EOKSceneObjectKind::Character) continue;
				const double D = FVector::DistSquared2D(Doc->WorldTransform(S.Id).GetLocation(), At);
				if (D < Best) { Best = D; Near = S.Id; }
			}
			if (Near < 0) { SetStatus(TEXT("場景裡沒有另一個角色")); return; }
			Chars.Add(Near);
		}
		// Each of the first two looks at the other (only the selected one turns when one was selected).
		const int32 Turning = Game->Selection.Contains(Chars[1]) ? 2 : 1;
		for (int32 K = 0; K < Turning; ++K)
		{
			FOKSceneObject* O = Doc->Find(Chars[K]);
			const FTransform World = Doc->WorldTransform(Chars[K]);
			const FVector To = Doc->WorldTransform(Chars[1 - K]).GetLocation() - World.GetLocation();
			if (!O || To.SizeSquared2D() < 1.) continue;
			const FRotator Turned(0.f, float(FMath::RadiansToDegrees(FMath::Atan2(To.Y, To.X))) - 90.f, 0.f);
			const FQuat Local = O->Parent >= 0 ? Doc->WorldTransform(O->Parent).GetRotation().Inverse() * Turned.Quaternion() : Turned.Quaternion();
			O->Transform.SetRotation(Local);
		}
		const FOKSceneObject* A = Doc->Find(Chars[0]);
		const FOKSceneObject* B = Doc->Find(Chars[1]);
		SetStatus(Turning == 2 ? FString::Printf(TEXT("%s 與 %s 面對面"), A ? *A->Name : TEXT(""), B ? *B->Name : TEXT(""))
			: FString::Printf(TEXT("%s 轉向 %s"), A ? *A->Name : TEXT(""), B ? *B->Name : TEXT("")));
		Changed();
		// Both in view: the view stayed on the last one added, the other under the page at the left (U228).
		if (Turning == 2 && Doc->ActiveCamera < 0) { Game->SyncDocumentNow(); Game->FocusSelection(); }
	}

	/** Puts the partner motion on the other character (another selected one, else the nearest), at the selected
	 *  character's place (a pair is authored on one origin), with the same controls; both start together. */
	bool PairAnim()
	{
		FOKSceneObject* X = Obj();
		const FOKStudioAnim* B = X && X->Kind == EOKSceneObjectKind::Character ? PartnerAnim(X->Character) : nullptr;
		if (!Game.IsValid() || !X || X->Kind != EOKSceneObjectKind::Character) return false;
		if (!B)
		{
			const FOKStudioAnim* A = X->Character.StudioAnimeNo >= 0 ? FOKStudioCatalog::Get().FindAnim(X->Character.StudioAnimeKind, X->Character.StudioAnimeGroup, X->Character.StudioAnimeCategory, X->Character.StudioAnimeNo) : nullptr;
			SetStatus(!A ? FString(TEXT("先在 H 動作選一個標「（雙人）」的動作，再配給對方"))
				: FString::Printf(TEXT("「%s」沒有對方的動作：請選標「（雙人）」的動作（可勾「只看雙人」）"), *A->Name));
			return false;
		}
		FOKSceneObject* Y = nullptr;
		for (const int32 Id : Game->Selection)
			if (FOKSceneObject* S = Game->Document->Find(Id); S && S != X && S->Kind == EOKSceneObjectKind::Character) { Y = S; break; }
		if (!Y)
		{
			double Best = TNumericLimits<double>::Max();
			for (FOKSceneObject& S : Game->Document->Objects)
			{
				if (&S == X || S.Kind != EOKSceneObjectKind::Character) continue;
				const double D = FVector::DistSquared(Game->Document->WorldTransform(S.Id).GetLocation(), Game->Document->WorldTransform(X->Id).GetLocation());
				if (D < Best) { Best = D; Y = &S; }
			}
		}
		if (!Y) { SetStatus(TEXT("場景裡沒有另一個角色可以配對")); return false; }
		Y->Character.StudioAnimeKind = B->Kind; Y->Character.StudioAnimeGroup = B->Group; Y->Character.StudioAnimeCategory = B->Category; Y->Character.StudioAnimeNo = B->No;
		Y->Character.AnimFile.Reset();
		Y->Character.AnimFloats = X->Character.AnimFloats;
		Y->Character.Speed = X->Character.Speed;
		Y->Character.Time = X->Character.Time = 0.f;
		// Reparenting may move the objects: X's place is read first.
		const int32 YId = Y->Id, Parent = X->Parent;
		const FString Bone = X->AttachBone, Name = X->Name;
		const FTransform Place = X->Transform;
		Game->Document->Reparent(YId, Parent);
		if (FOKSceneObject* Z = Game->Document->Find(YId)) { Z->AttachBone = Bone; Z->Transform = Place; SetStatus(FString::Printf(TEXT("%s 配上 %s：%s"), *Z->Name, *Name, *B->Name)); }
		Changed();
		// Both in view, from their side turned a little to the selected one's front (U118: the view stayed behind the
		// partner; from the front the partner hid her). The partner has just moved: the scene is built first, so the bounds
		// are where the two are now.
		const int32 XId = Game->SelectedId;
		Game->Yaw = float(Game->Document->WorldTransform(XId).Rotator().Yaw) - 90.f + 100.f;
		Game->Pitch = -10.f;
		Game->SelectMany({ XId, YId }, XId);
		Game->SyncDocumentNow();
		Game->FocusSelection();
		DeferRebuild();
		return true;
	}

private:
	int32 AnimKind = 0, AnimGroup = -1, AnimCategory = -1;
	FString AnimSearch;
	int32 AnimSex = -1;
	bool bAnimPairsOnly = false;
	/** The pose page's place in the Studio pose files (-1: none loaded by stepping). */
	int32 PoseStep = -1;
	const FOKStudioAnim* AnimSyncedTo = nullptr;
	TSharedPtr<SListView<TSharedPtr<int32>>> AnimList;
	bool bAnimLocate = false;
	/** 定位當前: the motion list shows the selected character's playing motion (its kind, group and category, no search). */
	void LocateAnim()
	{
		const FOKSceneObject* X = Obj();
		const FOKStudioAnim* A = X && X->Kind == EOKSceneObjectKind::Character && X->Character.StudioAnimeNo >= 0
			? FOKStudioCatalog::Get().FindAnim(X->Character.StudioAnimeKind, X->Character.StudioAnimeGroup, X->Character.StudioAnimeCategory, X->Character.StudioAnimeNo) : nullptr;
		if (!A) { SetStatus(TEXT("所選角色沒有播放動作")); return; }
		AnimKind = A->Kind; AnimGroup = A->Group; AnimCategory = A->Category; AnimSearch.Reset(); AnimSex = -1;
		bAnimLocate = true;
		if (Page != EPage::Anim) SetPage(EPage::Anim); else DeferRebuild();
	}
	TArray<TSharedPtr<int32>> AnimGroupOptions, AnimCategoryOptions, AnimOptions;

	/** Studio IK of a character: pick an effector, enable its target (it starts where the limb is), move it. */
	void IkProperties(const FOKSceneObject& O)
	{
		static const TCHAR* Names[13] = { TEXT("身體"), TEXT("左肩"), TEXT("右肩"), TEXT("左大腿"), TEXT("右大腿"), TEXT("左手"), TEXT("右手"), TEXT("左腳"), TEXT("右腳"),
			TEXT("左手肘（彎曲方向）"), TEXT("右手肘（彎曲方向）"), TEXT("左膝（彎曲方向）"), TEXT("右膝（彎曲方向）") };
		Label(FString::Printf(TEXT("IK（%d 個目標）"), O.Character.Ik.Num()));
		IkOptions.Reset();
		for (int32 I = 0; I < 13; ++I) IkOptions.Add(MakeShared<int32>(I));
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SComboBox<TSharedPtr<int32>>).OptionsSource(&IkOptions)
			.OnGenerateWidget_Lambda([](TSharedPtr<int32> I) { return SNew(STextBlock).Text(FText::FromString(Names[*I])); })
			.OnSelectionChanged_Lambda([this](TSharedPtr<int32> I, ESelectInfo::Type Info) { if (I && Info != ESelectInfo::Direct) { IkEffector = *I; if (Game.IsValid() && Game->GuideIk >= 0) Game->GuideIk = IkEffector; DeferRebuild(); } })
			[SNew(STextBlock).Text_Lambda([this] { return FText::FromString(Names[FMath::Clamp(IkEffector, 0, 12)]); })]
		];
		Check(TEXT("啟用這個 IK 目標"), [this](FOKSceneObject& X) { return X.Character.Ik.ContainsByPredicate([this](const FOKSceneIkTarget& T) { return T.Effector == IkEffector; }); },
			[this](FOKSceneObject& X, bool bOn) { SetIkEnabled(X, IkEffector, bOn); DeferRebuild(); });
		if (!O.Character.Ik.ContainsByPredicate([this](const FOKSceneIkTarget& T) { return T.Effector == IkEffector; })) return;
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SCheckBox)
			.IsChecked_Lambda([this] { return Game.IsValid() && Game->GuideIk == IkEffector ? ECheckBoxState::Checked : ECheckBoxState::Unchecked; })
			.OnCheckStateChanged_Lambda([this](ECheckBoxState S) { if (Game.IsValid()) { Game->GuideIk = S == ECheckBoxState::Checked ? IkEffector : -1; if (Game->GuideIk >= 0) Game->GuideBone.Reset(); } })
			[SNew(STextBlock).Text(FText::FromString(TEXT("用 3D 把手移動 IK 目標"))).ColorAndOpacity(FLinearColor::White)]
		];
		for (int32 Axis = 0; Axis < 3; ++Axis)
		{
			Float(FString(TEXT("XYZ")).Mid(Axis, 1),
				[this, Axis](FOKSceneObject& X) { const FOKSceneIkTarget* T = X.Character.Ik.FindByPredicate([this](const FOKSceneIkTarget& Y) { return Y.Effector == IkEffector; }); return T ? float(T->Position[Axis]) : 0.f; },
				[this, Axis](FOKSceneObject& X, float V) { if (FOKSceneIkTarget* T = X.Character.Ik.FindByPredicate([this](const FOKSceneIkTarget& Y) { return Y.Effector == IkEffector; })) T->Position[Axis] = V; }, -300.f, 300.f, 0.5f);
		}
	}

public:
	/** Turns a character's IK target on (where the limb is now) or off. */
	bool SetIkEnabled(FOKSceneObject& X, int32 Effector, bool bOn)
	{
		X.Character.Ik.RemoveAll([Effector](const FOKSceneIkTarget& T) { return T.Effector == Effector; });
		if (bOn)
		{
			// A new target starts where the limb is now (the solver knows its effector bones once prepared).
			AKKPreviewActor* P = Game.IsValid() && Game->SceneActor ? Game->SceneActor->PreviewOf(X.Id) : nullptr;
			FVector Unity;
			FString Error;
			if (!P || !P->Session.PrepareStudioIk(Error) || !P->Session.IkEffectorPosition(Effector, Unity)) { SetStatus(TEXT("IK 無法啟用：") + Error); return false; }
			P->bStudioIkReady = true;
			X.Character.Ik.Add({ Effector, AKKPreviewActor::UnityToActorLocal(Unity) });
			X.Character.IkPartsOff &= ~(1 << FOKSceneCharacter::IkPartOf(Effector));
		}
		if (Game.IsValid() && !bOn && Game->GuideIk == Effector) Game->GuideIk = -1;
		Changed();
		return true;
	}

private:
	int32 IkEffector = 5;
	TArray<TSharedPtr<int32>> IkOptions;

	/** The bone's FK rotation, or its posed rotation when it has none yet. */
	FVector CurrentFk(const FOKSceneObject& X) const
	{
		const FOKSceneFkBone* B = X.Character.Fk.FindByPredicate([this](const FOKSceneFkBone& F) { return F.Bone == FkBone; });
		return B ? B->Euler : PosedEuler(X, FkBone);
	}
	FVector PosedEuler(const FOKSceneObject& X, const FString& Bone) const
	{
		FVector E = FVector::ZeroVector;
		if (Game.IsValid() && Game->SceneActor) if (const AKKPreviewActor* P = Game->SceneActor->PreviewOf(X.Id)) P->Session.BoneEuler(Bone, E);
		return E;
	}

public:
	/** Sets one FK bone of a character object. */
	static void SetFk(FOKSceneObject& X, const FString& Bone, const FVector& Euler)
	{
		if (FOKSceneFkBone* B = X.Character.Fk.FindByPredicate([&](const FOKSceneFkBone& F) { return F.Bone == Bone; })) B->Euler = Euler;
		else X.Character.Fk.Add({ Bone, Euler });
		// Posing a bone of a switched-off part switches the part on (otherwise the edit would not show).
		X.Character.FkPartsOff &= ~(1 << FOKSceneCharacter::FkPartOf(Bone));
	}

private:
	FString FkBone;
	TArray<TSharedPtr<int32>> FkOptions;

	/** Scene settings (nothing selected): the studio map. */
	void SceneProperties()
	{
		Label(TEXT("場景（選一個物件來編輯它）"));
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		MapOptions.Reset();
		MapOptions.Add(MakeShared<int32>(-1));
		for (const FOKStudioCatalogMap& M : C.Maps) MapOptions.Add(MakeShared<int32>(M.No));
		auto MapName = [](int32 No) { const FOKStudioCatalogMap* M = FOKStudioCatalog::Get().FindMap(No); return M ? FString::Printf(TEXT("%d %s"), No, *M->Name) : FString(TEXT("（無地圖）")); };
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.3f).VAlign(VAlign_Center)[SNew(STextBlock).Text(FText::FromString(TEXT("地圖"))).ColorAndOpacity(FLinearColor::White)]
			+ SHorizontalBox::Slot().FillWidth(0.7f)
			[
				SNew(SComboBox<TSharedPtr<int32>>).OptionsSource(&MapOptions)
				.OnGenerateWidget_Lambda([MapName](TSharedPtr<int32> No) { return SNew(STextBlock).Text(FText::FromString(MapName(*No))); })
				.OnSelectionChanged_Lambda([this](TSharedPtr<int32> No, ESelectInfo::Type) { if (No && Game.IsValid()) { Game->Document->Map = *No; Changed(); } })
				[SNew(STextBlock).Text_Lambda([this, MapName] { return FText::FromString(Game.IsValid() ? MapName(Game->Document->Map) : FString()); })]
			]
		];
		if (!C.bLoaded) Label(C.Error);
		else if (Game.IsValid() && Game->SceneActor && !Game->SceneActor->MapError.IsEmpty()) Label(Game->SceneActor->MapError);
		Label(TEXT("畫面後製"));
		auto Doc = [this]() -> FOKScenePost* { return Game.IsValid() ? &Game->Document->Post : nullptr; };
		auto PostCheck = [this, Doc](const FString& Name, bool FOKScenePost::* Field)
		{
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
			[
				SNew(SCheckBox)
				.IsChecked_Lambda([Doc, Field] { FOKScenePost* P = Doc(); return P && P->*Field ? ECheckBoxState::Checked : ECheckBoxState::Unchecked; })
				.OnCheckStateChanged_Lambda([this, Doc, Field](ECheckBoxState S) { if (FOKScenePost* P = Doc()) { P->*Field = S == ECheckBoxState::Checked; Changed(); } })
				[SNew(STextBlock).Text(FText::FromString(Name)).ColorAndOpacity(FLinearColor::White)]
			];
		};
		auto PostFloat = [this, Doc](const FString& Name, float FOKScenePost::* Field, float Min, float Max, float Delta)
		{
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(0.4f).VAlign(VAlign_Center)[SNew(STextBlock).Text(FText::FromString(Name)).ColorAndOpacity(FLinearColor::White)]
				+ SHorizontalBox::Slot().FillWidth(0.6f)
				[
					SNew(SOKSpinBox).ClearKeyboardFocusOnCommit(true).Delta(Delta).MinValue(WideRange(Min, Max, Delta) ? TOptional<float>() : TOptional<float>(Min)).MaxValue(WideRange(Min, Max, Delta) ? TOptional<float>() : TOptional<float>(Max)).LinearDeltaSensitivity(WideRange(Min, Max, Delta) ? 1 : 0)
					.Value_Lambda([Doc, Field] { FOKScenePost* P = Doc(); return P ? P->*Field : 0.f; })
					.OnValueChanged_Lambda([this, Doc, Field, Min, Max](float V) { if (FOKScenePost* P = Doc()) { P->*Field = FMath::Clamp(V, Min, Max); Changed(); } })
				]
			];
		};
		PostCheck(TEXT("泛光"), &FOKScenePost::bBloom);
		PostFloat(TEXT("泛光強度"), &FOKScenePost::BloomIntensity, 0.f, 8.f, 0.05f);
		PostFloat(TEXT("泛光門檻（-1 全部）"), &FOKScenePost::BloomThreshold, -1.f, 1.f, 0.02f);
		PostFloat(TEXT("泛光大小"), &FOKScenePost::BloomSize, 0.1f, 8.f, 0.05f);
		PostCheck(TEXT("景深"), &FOKScenePost::bDepthOfField);
		PostFloat(TEXT("對焦距離 cm"), &FOKScenePost::FocalDistance, 10.f, 5000.f, 5.f);
		PostFloat(TEXT("光圈 f"), &FOKScenePost::Aperture, 0.3f, 32.f, 0.1f);
		PostCheck(TEXT("暗角"), &FOKScenePost::bVignette);
		PostFloat(TEXT("暗角強度"), &FOKScenePost::SourceVignetteIntensity, 0.f, 0.9f, 0.01f);
		PostFloat(TEXT("曝光補償 EV"), &FOKScenePost::Exposure, -5.f, 5.f, 0.1f);
		// Studio's fog, ambient occlusion and sun shafts (OKStudioPost).
		PostCheck(TEXT("霧"), &FOKScenePost::bFog);
		PostCheck(TEXT("環境遮蔽"), &FOKScenePost::bAmbientOcclusion);
		PostFloat(TEXT("環境遮蔽半徑 m"), &FOKScenePost::AmbientOcclusionRadius, 0.01f, 2.f, 0.01f);
		PostCheck(TEXT("太陽光束"), &FOKScenePost::bSunShafts);
		// Studio's sky (SceneInfo.skyInfo): on/off and the StudioSky pattern.
		PostCheck(TEXT("天空"), &FOKScenePost::bSky);
		SkyOptions.Reset();
		for (const FOKStudioSkyPattern& P : OKStudioSkyPatterns()) SkyOptions.Add(MakeShared<int32>(P.No));
		auto SkyName = [](int32 No) { for (const FOKStudioSkyPattern& P : OKStudioSkyPatterns()) if (P.No == No) return FString::Printf(TEXT("%d %s"), No, *P.Name); return FString::Printf(TEXT("%d"), No); };
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.4f).VAlign(VAlign_Center)[SNew(STextBlock).Text(FText::FromString(TEXT("天空樣式"))).ColorAndOpacity(FLinearColor::White)]
			+ SHorizontalBox::Slot().FillWidth(0.6f)
			[
				SNew(SComboBox<TSharedPtr<int32>>).OptionsSource(&SkyOptions)
				.OnGenerateWidget_Lambda([SkyName](TSharedPtr<int32> No) { return SNew(STextBlock).Text(FText::FromString(SkyName(*No))); })
				.OnSelectionChanged_Lambda([this, Doc](TSharedPtr<int32> No, ESelectInfo::Type) { if (FOKScenePost* P = Doc(); P && No) { P->SkyPattern = *No; Changed(); } })
				[SNew(STextBlock).Text_Lambda([Doc, SkyName] { FOKScenePost* P = Doc(); return FText::FromString(P ? SkyName(P->SkyPattern) : FString()); })]
			]
		];
		// The map's time of day (SceneInfo.sunLightType): a map with its own sky shows that time's sky.
		SunOptions.Reset();
		for (int32 T = 0; T < 4; ++T) SunOptions.Add(MakeShared<int32>(T));
		auto SunName = [](int32 T) { static const TCHAR* Names[] = { TEXT("朝"), TEXT("昼"), TEXT("夕"), TEXT("夜") }; return FString(T >= 0 && T < 4 ? Names[T] : TEXT("?")); };
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.4f).VAlign(VAlign_Center)[SNew(STextBlock).Text(FText::FromString(TEXT("時段"))).ColorAndOpacity(FLinearColor::White)]
			+ SHorizontalBox::Slot().FillWidth(0.6f)
			[
				SNew(SComboBox<TSharedPtr<int32>>).OptionsSource(&SunOptions)
				.OnGenerateWidget_Lambda([SunName](TSharedPtr<int32> T) { return SNew(STextBlock).Text(FText::FromString(SunName(*T))); })
				.OnSelectionChanged_Lambda([this, Doc](TSharedPtr<int32> T, ESelectInfo::Type) { if (Doc() && T) SetSunType(*T); })
				[SNew(STextBlock).Text_Lambda([Doc, SunName] { FOKScenePost* P = Doc(); return FText::FromString(P ? SunName(P->SunType) : FString()); })]
			]
		];
	}

	/** Studio catalogue browser: group, category, then the items of that category. */
	void ItemBrowser(const FOKSceneObject& O)
	{
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		Label(TEXT("Studio 道具"));
		if (!C.bLoaded) { Label(C.Error); return; }
		if (O.Item.No >= 0) { BrowseGroup = O.Item.Group; BrowseCategory = O.Item.Category; }
		if (BrowseGroup < 0 && C.Groups.Num()) BrowseGroup = C.Groups[0].Id;
		const TArray<const FOKStudioCatalogGroup*> Cats = C.CategoriesOf(BrowseGroup);
		if (!Cats.ContainsByPredicate([this](const FOKStudioCatalogGroup* G) { return G->Id == BrowseCategory; })) BrowseCategory = Cats.Num() ? Cats[0]->Id : -1;
		GroupOptions.Reset();
		for (const FOKStudioCatalogGroup& G : C.Groups) GroupOptions.Add(MakeShared<int32>(G.Id));
		CategoryOptions.Reset();
		for (const FOKStudioCatalogGroup* G : Cats) CategoryOptions.Add(MakeShared<int32>(G->Id));
		ItemOptions.Reset();
		for (const FOKStudioCatalogItem* I : C.ItemsIn(BrowseGroup, BrowseCategory)) ItemOptions.Add(MakeShared<int32>(I->No));
		auto GroupName = [](int32 Id) { const FOKStudioCatalogGroup* G = FOKStudioCatalog::Get().Groups.FindByPredicate([Id](const FOKStudioCatalogGroup& X) { return X.Id == Id; }); return G ? G->Name : FString(); };
		auto CategoryName = [this](int32 Id) { const int32 Group = BrowseGroup; const FOKStudioCatalogGroup* G = FOKStudioCatalog::Get().Categories.FindByPredicate([Id, Group](const FOKStudioCatalogGroup& X) { return X.Id == Id && X.Group == Group; }); return G ? G->Name : FString(); };
		auto Combo = [this](const FString& Name, TArray<TSharedPtr<int32>>* Options, TFunction<FString(int32)> Show, TFunction<int32()> Current, TFunction<void(int32)> Pick)
		{
			Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(0.3f).VAlign(VAlign_Center)[SNew(STextBlock).Text(FText::FromString(Name)).ColorAndOpacity(FLinearColor::White)]
				+ SHorizontalBox::Slot().FillWidth(0.7f)
				[
					SNew(SComboBox<TSharedPtr<int32>>).OptionsSource(Options)
					.OnGenerateWidget_Lambda([Show](TSharedPtr<int32> V) { return SNew(STextBlock).Text(FText::FromString(Show(*V))); })
					.OnSelectionChanged_Lambda([Pick](TSharedPtr<int32> V, ESelectInfo::Type Info) { if (V && Info != ESelectInfo::Direct) Pick(*V); })
					[SNew(STextBlock).Text_Lambda([Show, Current] { return FText::FromString(Show(Current())); })]
				]
			];
		};
		Combo(TEXT("大分類"), &GroupOptions, GroupName, [this] { return BrowseGroup; }, [this](int32 V) { BrowseGroup = V; BrowseCategory = -1; DeferRebuild(); });
		Combo(TEXT("中分類"), &CategoryOptions, CategoryName, [this] { return BrowseCategory; }, [this](int32 V) { BrowseCategory = V; DeferRebuild(); });
		Props->AddSlot().AutoHeight().MaxHeight(260.f).Padding(0.f, 2.f)
		[
			SNew(SListView<TSharedPtr<int32>>).ListItemsSource(&ItemOptions).SelectionMode(ESelectionMode::Single)
			.OnGenerateRow_Lambda([this](TSharedPtr<int32> No, const TSharedRef<STableViewBase>& Owner)
			{
				const FOKStudioCatalogItem* I = FOKStudioCatalog::Get().FindItem(BrowseGroup, BrowseCategory, *No);
				const FOKSceneObject* X = Obj();
				const bool bCurrent = X && I && X->Item.No == I->No && X->Item.Group == I->Group && X->Item.Category == I->Category;
				return SNew(STableRow<TSharedPtr<int32>>, Owner)[SNew(STextBlock).ColorAndOpacity(bCurrent ? FLinearColor::Yellow : FLinearColor::White).Text(FText::FromString(I ? I->Name : FString()))];
			})
			.OnMouseButtonClick_Lambda([this](TSharedPtr<int32> No) { if (No) PickItem(BrowseGroup, BrowseCategory, *No); })
		];
	}

public:
	/** Makes the selected item object show a catalogue item. */
	bool PickItem(int32 Group, int32 Category, int32 No)
	{
		FOKSceneObject* X = Obj();
		const FOKStudioCatalogItem* I = FOKStudioCatalog::Get().FindItem(Group, Category, No);
		if (!X || X->Kind != EOKSceneObjectKind::Item || !I) return false;
		X->Item.Group = Group; X->Item.Category = Category; X->Item.No = No;
		X->Item.Model.Reset(); X->Item.Prefab.Reset();
		X->Name = I->Name;
		Changed();
		DeferRebuild();
		return true;
	}

private:
	/** Rebuilds the rows and properties after the current Slate event (a widget cannot be destroyed inside its own callback). */
	void DeferRebuild()
	{
		RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this](double, float) { RefreshRows(); return EActiveTimerReturnType::Stop; }));
	}

	int32 BrowseGroup = -1;
	TSharedPtr<SListView<TSharedPtr<int32>>> ItemCatalogList;
	bool bItemLocate = false;
	FString ItemLocated; // the item 定位當前 scrolled to, "group/category/no"
	int32 BrowseCategory = -1;
	TArray<TSharedPtr<int32>> GroupOptions, CategoryOptions, ItemOptions, MapOptions, SkyOptions, SunOptions, ShaderOptions;

	TWeakObjectPtr<UOKStudioGame> Game;
	TArray<TSharedPtr<FRow>> Rows;
	TArray<TSharedPtr<FString>> Cards;
	/** Scene list: the tag of each file's kind (KStudio, old .okscene). */
	TMap<FString, FString> FileKinds;
	/** Item FK bones per "model|prefab" (asked of the library once). */
	TMap<FString, TArray<FString>> ItemFkBones;

	/** Studio item FK: each bone the item's skinned meshes follow, its local rotation (unset bones keep the model's). */
	void ItemFkProperties(FOKSceneObject& O)
	{
		FString Model, Prefab, Error;
		if (!AOKSceneActor::ItemModel(O.Item, Model, Prefab, Error)) return;
		const FString Key = Model + TEXT("|") + Prefab;
		if (!ItemFkBones.Contains(Key)) ItemFkBones.Add(Key, FOkSession::OkModelFkBones(AOKSceneActor::LibraryDirectory(), Model, Prefab));
		const TArray<FString> Bones = ItemFkBones[Key];
		if (Bones.IsEmpty()) return;
		Label(FString::Printf(TEXT("道具 FK（%d 根骨頭，度；設了才會轉）"), Bones.Num()));
		Props->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SButton).Text(FText::FromString(TEXT("清除道具 FK")))
			.OnClicked_Lambda([this] { if (FOKSceneObject* X = Obj()) { X->Item.Fk.Reset(); Changed(); RebuildProperties(); } return FReply::Handled(); })
		];
		for (const FString& Bone : Bones)
			for (int32 Axis = 0; Axis < 3; ++Axis)
				Float(Bone + TEXT(" ") + FString(TEXT("XYZ")).Mid(Axis, 1),
					[Bone, Axis](FOKSceneObject& X) { const FOKSceneFkBone* B = X.Item.Fk.FindByPredicate([&](const FOKSceneFkBone& F) { return F.Bone == Bone; }); return B ? float(B->Euler[Axis]) : 0.f; },
					[Bone, Axis](FOKSceneObject& X, float V)
					{
						FOKSceneFkBone* B = X.Item.Fk.FindByPredicate([&](const FOKSceneFkBone& F) { return F.Bone == Bone; });
						if (!B) B = &X.Item.Fk.Add_GetRef({ Bone, FVector::ZeroVector });
						B->Euler[Axis] = V;
					}, -360.f, 360.f, 1.f);
	}
	TSharedPtr<SListView<TSharedPtr<FRow>>> List;
	TSharedPtr<SVerticalBox> Props;
	TSharedPtr<STextBlock> Status;
	float StatusMinWidth = 0.f;
};
