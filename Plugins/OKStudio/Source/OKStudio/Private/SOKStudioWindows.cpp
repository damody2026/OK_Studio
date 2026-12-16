// OK Studio panel: floating windows and their saved places, the dialog, the workspace tree's editing, scene files
// (browser, backups, the open report, the resource check, stories), screenshots, the timeline and its export, settings.
#include "SOKStudioPanel.h"
#include "Misc/ScopeExit.h"
#include "KKCardReader.h"
#include "KKCardWorkspace.h"
#include "KKRustExtract.h"
#include "OKCardAbsentParts.h"
#include "ImageUtils.h"
#include "Misc/Base64.h"
#include "Algo/Find.h"
#include "Async/Async.h"
#include "HAL/FileManager.h"
#include "HAL/PlatformApplicationMisc.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Misc/ConfigCacheIni.h"
#include "Widgets/SToolTip.h"
#include "Widgets/SWindow.h"

using namespace OKStudioStyle;

namespace
{
	FString LayoutFile() { return FOKStudioSettings::Directory() / TEXT("ui_layout.json"); }
	// Windows that show what happened to one scene or one hover (U283): the load report, the resource check and a pinned
	// help text. At the next start that scene and that text are gone, so the window came back empty over the start panel.
	// Like the dialog and the colour window they never reopen by themselves and are saved closed. The tool windows
	// (timeline, MMD, VNGE, cards, pose library...) are the person's workspace and still come back where they were left.
	bool ReopensByItself(const FString& Id)
	{
		static const TSet<FString> Transient = { TEXT("dialog"), TEXT("color"), TEXT("report"), TEXT("resources"), TEXT("help") };
		return !Transient.Contains(Id);
	}

	/** The shaders the Material Editor can switch a material to (Tools/ok-extract okmodel_view::shader_supported). */
	const TCHAR* const GOKSwitchableShaders[] = {
		TEXT("Shader Forge/main_item_studio"), TEXT("Shader Forge/main_item_studio_alpha"), TEXT("Shader Forge/main_item_studio_add"),
		TEXT("Shader Forge/main_item"), TEXT("Shader Forge/main_item_emission"), TEXT("Shader Forge/main_opaque"), TEXT("Shader Forge/main_alpha"),
		TEXT("Shader Forge/main_StandardMDK_studio"), TEXT("Standard"), TEXT("HarvexARC/XRay"), TEXT("Unlit/Glitch3DProjection") };

	/** A list of text rows with a click action (reports, backups, stories). */
	TSharedRef<SWidget> TextList(const TArray<FString>& Lines, TFunction<void(int32)> OnClick, float Height)
	{
		TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
		for (int32 I = 0; I < Lines.Num(); ++I)
			Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
			[
				SNew(SButton).ButtonStyle(&FlatButton()).ContentPadding(FMargin(3.f, 1.f)).OnClicked_Lambda([OnClick, I] { if (OnClick) OnClick(I); return FReply::Handled(); })
				[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).AutoWrapText(true).Text(FText::FromString(Lines[I]))]
			];
		return SNew(SBox).HeightOverride(Height)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(2.f)[SNew(SScrollBox) + SScrollBox::Slot()[Box]]];
	}

	/** The id a report line starts with ("#12 ..."), or -1. */
	int32 LineId(const FString& Line)
	{
		if (!Line.StartsWith(TEXT("#"))) return -1;
		return FCString::Atoi(*Line.Mid(1));
	}
}

// --- Floating windows ---

void SOKStudioPanel::AddFloat(const FString& Id, const FString& Title, const FMargin& Rect, TFunction<TSharedRef<SWidget>()> Build)
{
	FFloat& F = Floats.Add(Id);
	F.Title = Title;
	F.Default = FVector2D(Rect.Left, Rect.Top);
	F.Pos = F.Default;
	F.Size = FVector2D(Rect.Right, Rect.Bottom);
	F.Build = MoveTemp(Build);
	SConstraintCanvas::FSlot* Slot = nullptr;
	const FString SlotTag = Id == TEXT("timeline") ? FString(TEXT("TimelinePanel")) : TEXT("Float_") + Id;
	Canvas->AddSlot().Expose(Slot).Alignment(FVector2D(0.f, 0.f)).Anchors(FAnchors(0.f, 0.f)).ZOrder(TopZ)
		.Offset(TAttribute<FMargin>::CreateLambda([this, Id] { const FFloat* X = Floats.Find(Id); return X ? FMargin(X->Pos.X, X->Pos.Y, X->Size.X, X->Size.Y) : FMargin(); }))
	[
		Tagged(*SlotTag, SNew(SBox).Visibility_Lambda([this, Id] { return IsFloatOpen(Id) ? EVisibility::Visible : EVisibility::Collapsed; })
		[
			SNew(SFrontArea).OnFront([this, Id] { if (FFloat* X = Floats.Find(Id)) BringToFront(X->Slot); OpenOrder.Remove(Id); OpenOrder.Add(Id); })
			[
				Window(TAttribute<FText>::CreateLambda([this, Id] { const FFloat* X = Floats.Find(Id); return FText::FromString(X ? X->Title : FString()); }), SAssignNew(F.Body, SBox), [this, Id] { CloseFloat(Id); }, Panel(),
					[this, Id](const FVector2D& D)
					{
						// Keep the title bar reachable inside the view.
						FFloat* X = Floats.Find(Id);
						if (!X || !Canvas) return;
						const FVector2D Area = Canvas->GetCachedGeometry().GetLocalSize();
						X->Pos = FVector2D(FMath::Clamp(X->Pos.X + D.X, 40.f - X->Size.X, FMath::Max(40.f, float(Area.X) - 40.f)), FMath::Clamp(X->Pos.Y + D.Y, 0.f, FMath::Max(0.f, float(Area.Y) - 23.f)));
						bLayoutDirty = true;
					})
			]
		])
	];
	F.Slot = Slot;
}

void SOKStudioPanel::UpdateClearView()
{
	if (!Game.IsValid() || !View || !Canvas) return;
	const FSlateRect ViewRect = View->GetCachedGeometry().GetLayoutBoundingRect();
	const FVector2D ViewSize = ViewRect.GetSize();
	if (ViewSize.X < 10.f || ViewSize.Y < 10.f) return;
	TArray<FSlateRect> Panels;
	if (!bHideUi)
	{
		FArrangedChildren Parts(EVisibility::Visible);
		Canvas->ArrangeChildren(Canvas->GetCachedGeometry(), Parts);
		for (int32 I = 0; I < Parts.Num(); ++I)
		{
			// The status line is a line of text over the view, not a panel.
			if (Parts[I].Widget == Status) continue;
			const FSlateRect R = Parts[I].Geometry.GetLayoutBoundingRect().IntersectionWith(ViewRect);
			if (R.GetSize().X > 1.f && R.GetSize().Y > 1.f) Panels.Add(R);
		}
	}
	// The best open rectangle: every pair of panel edges across, the tallest gap between the panels in that span.
	TArray<float> Xs = { ViewRect.Left, ViewRect.Right };
	for (const FSlateRect& R : Panels) { Xs.AddUnique(R.Left); Xs.AddUnique(R.Right); }
	Xs.Sort();
	FSlateRect Best(ViewRect);
	double BestArea = Panels.IsEmpty() ? 1e30 : -1.;
	for (int32 A = 0; A < Xs.Num() && !Panels.IsEmpty(); ++A)
		for (int32 B = A + 1; B < Xs.Num(); ++B)
		{
			TArray<FVector2f> Blocked;
			for (const FSlateRect& R : Panels) if (R.Left < Xs[B] - 0.5f && R.Right > Xs[A] + 0.5f) Blocked.Add(FVector2f(R.Top, R.Bottom));
			Blocked.Sort([](const FVector2f& L, const FVector2f& R) { return L.X < R.X; });
			float From = ViewRect.Top;
			auto Try = [&](float To)
			{
				// Scored by the shorter side first: a wide strip under the timeline holds less of a standing figure than a
				// narrower, taller column beside it.
				const double W = Xs[B] - Xs[A], H = To - From, Area = FMath::Min(W, H) * FMath::Sqrt(W * H);
				if (To > From && Area > BestArea) { BestArea = Area; Best = FSlateRect(Xs[A], From, Xs[B], To); }
			};
			for (const FVector2f& Y : Blocked) { Try(Y.X); From = FMath::Max(From, Y.Y); }
			Try(ViewRect.Bottom);
		}
	Game->ClearView = FBox2D(FVector2D((Best.Left - ViewRect.Left) / ViewSize.X, (Best.Top - ViewRect.Top) / ViewSize.Y),
		FVector2D((Best.Right - ViewRect.Left) / ViewSize.X, (Best.Bottom - ViewRect.Top) / ViewSize.Y));
	// The timeline stands over the bottom right: an object chosen in the list, or there when it opened, had its axes behind
	// it (U263). The view moves then, and only then, as far as it takes.
	const FFloat* Timeline = Floats.Find(TEXT("timeline"));
	const int32 Selected = Timeline && Timeline->bOpen ? Game->SelectedId : -1;
	if (Selected != AxesChecked)
	{
		AxesChecked = Selected;
		const FVector2D Area = Canvas->GetCachedGeometry().GetLocalSize();
		if (Selected >= 0 && Game->BusyReason().IsEmpty() && Area.X > 1. && Area.Y > 1.)
			Game->KeepInOpenView(Selected, FBox2D(Timeline->Pos / Area, (Timeline->Pos + Timeline->Size) / Area));
	}
}

void SOKStudioPanel::TickSit()
{
	if (SitId < 0 || FPlatformTime::Seconds() < SitAt) return;
	// One step with the move to the chair: the first Ctrl+Z left her beside it.
	Game->EndHistoryStep();
	bool bBehindDesk = false;
	if (Game->HipsOver(SitId, SitChair, &bBehindDesk)) { Changed(); Game->AmendHistory(); }
	const FOKSceneObject* X = Game->Document->Find(SitId);
	SetStatus((X ? X->Name : FString()) + (bBehindDesk ? TEXT(" 坐在桌緣後方：這張椅子推在桌下，拉不出來") : TEXT(" 坐到椅子上")));
	SitId = -1;
}

void SOKStudioPanel::TickLand()
{
	if (LandId < 0) return;
	const FOKSceneObject* O = Game->Document->Find(LandId);
	if (!O || FPlatformTime::Seconds() > LandUntil || !O->Transform.GetLocation().Equals(LandFrom, 0.01)) { LandId = -1; return; }
	Game->EndHistoryStep();
	bool bMoved = false;
	if (!Game->LandFurniture(LandId, bMoved)) return;
	if (bMoved) { Changed(); Game->AmendHistory(); }
	LandId = -1;
}

void SOKStudioPanel::ReadExportChoices()
{
	// "kind;from;to;fps;width;height;sound;folder" (FOKStudioSettings::ExportChoices).
	TArray<FString> P;
	FOKStudioSettings::Get().ExportChoices.ParseIntoArray(P, TEXT(";"), false);
	if (P.Num() < 8) return;
	ExportKind = FMath::Clamp(FCString::Atoi(*P[0]), 0, 2);
	ExportFpsV = FMath::Clamp(FCString::Atof(*P[3]), 1.f, 120.f);
	ExportW = FMath::Clamp(FCString::Atoi(*P[4]), 16, 8192); ExportH = FMath::Clamp(FCString::Atoi(*P[5]), 16, 8192);
	if (Game.IsValid()) Game->bExportAudio = P[6] != TEXT("0");
	ExportFolderText = P[7];
}

void SOKStudioPanel::WriteExportChoices()
{
	FOKStudioSettings& S = FOKStudioSettings::Get();
	S.ExportChoices = FString::Printf(TEXT("%d;%g;%g;%g;%d;%d;%d;%s"), ExportKind, ExportFromT, ExportToT, ExportFpsV, ExportW, ExportH, Game.IsValid() && !Game->bExportAudio ? 0 : 1, *ExportFolderText.Replace(TEXT(";"), TEXT("")));
	S.Save();
}

void SOKStudioPanel::RegisterFloats()
{
	// Default places: HS2Studio6's (layout spec) where it has the window, else beside the menus.
	// Under the object panel, off the characters at the middle of the view and the pages at the left (U219).
	AddFloat(TEXT("timeline"), TEXT("时间轴"), FMargin(950.f, 455.f, 630.f, 295.f), [this] { return BuildTimeline(); });
	AddFloat(TEXT("timeline_curve"), TEXT("时间轴曲线编辑器"), FMargin(510.f, 320.f, 430.f, 430.f), [this] { return BuildTimelineCurve(); });
	AddFloat(TEXT("vnge_hub"), TEXT("VNGE 工作台"), FMargin(140.f, 47.f, 360.f, 460.f), [this] { return VngeUi->BuildHub(); });
	AddFloat(TEXT("vnge_sss"), TEXT("VNGE 分幕与相机 (SSS)"), FMargin(510.f, 47.f, 450.f, 500.f), [this] { return VngeUi->BuildSss(); });
	AddFloat(TEXT("vnge_poselib"), TEXT("VNGE 姿势表情库"), FMargin(510.f, 47.f, 470.f, 520.f), [this] { return VngeUi->BuildPoseLib(); });
	AddFloat(TEXT("vnge_anime"), TEXT("VNGE 动作剪辑 (VNAnime)"), FMargin(510.f, 47.f, 470.f, 500.f), [this] { return VngeUi->BuildAnime(); });
	AddFloat(TEXT("vnge_text"), TEXT("VNGE 字幕与空间文字"), FMargin(510.f, 47.f, 430.f, 480.f), [this] { return VngeUi->BuildText(); });
	AddFloat(TEXT("vnge_sound"), TEXT("VNGE 音效与口型"), FMargin(510.f, 47.f, 430.f, 460.f), [this] { return VngeUi->BuildSound(); });
	AddFloat(TEXT("vnge_physics"), TEXT("VNGE 物理触发"), FMargin(510.f, 47.f, 440.f, 480.f), [this] { return VngeUi->BuildPhysics(); });
	AddFloat(TEXT("vnge_utils"), TEXT("VNGE 场景工具与状态复制"), FMargin(510.f, 47.f, 440.f, 520.f), [this] { return VngeUi->BuildUtils(); });
	AddFloat(TEXT("vnge_script"), TEXT("VNGE 演出剧本 (VNSS)"), FMargin(510.f, 47.f, 460.f, 520.f), [this] { return VngeUi->BuildScript(); });
	AddFloat(TEXT("mmd"), TEXT("MMD 導演／設定（MMDD / KKVMD）"), FMargin(140.f, 47.f, 430.f, 560.f), [this] { return BuildMmdDirector(); });
	AddFloat(TEXT("cards"), TEXT("角色卡"), FMargin(142.f, 36.f, 620.f, 420.f), [this] { return BuildCardBrowser(); });
	AddFloat(TEXT("scenes"), TEXT("場景檔"), FMargin(142.f, 36.f, 620.f, 420.f), [this] { return BuildSceneBrowser(); });
	AddFloat(TEXT("quick"), TEXT("快搜"), FMargin(140.f, 40.f, 360.f, 590.f), [this] { return BuildQuickSearch(); });
	AddFloat(TEXT("poselib"), TEXT("姿勢庫"), FMargin(590.f, 10.f, 360.f, 368.f), [this] { return BuildPoseLibrary(); });
	AddFloat(TEXT("effects"), TEXT("特效"), FMargin(142.f, 36.f, 280.f, 380.f), [this] { return BuildEffectList(); });
	AddFloat(TEXT("maps"), TEXT("地圖"), FMargin(142.f, 36.f, 320.f, 400.f), [this] { return BuildMapBrowser(); });
	AddFloat(TEXT("color"), TEXT("顏色"), FMargin(470.f, 60.f, 260.f, 330.f), [this] { return BuildColorPicker(); });
	AddFloat(TEXT("settings"), TEXT("設定"), FMargin(260.f, 60.f, 640.f, 460.f), [this] { return BuildSettings(); });
	AddFloat(TEXT("shot"), TEXT("截圖"), FMargin(470.f, 60.f, 300.f, 345.f), [this] { return BuildShot(); });
	// Right of the pages at the left, left of the object panel, above the timeline (U225).
	AddFloat(TEXT("export"), TEXT("輸出動畫"), FMargin(1015.f, 60.f, 340.f, 330.f), [this] { return BuildExport(); });
	AddFloat(TEXT("report"), TEXT("讀取報告"), FMargin(470.f, 60.f, 440.f, 320.f), [this] { return BuildReport(); });
	AddFloat(TEXT("resources"), TEXT("資源檢查"), FMargin(470.f, 60.f, 440.f, 360.f), [this] { return BuildResources(); });
	AddFloat(TEXT("backups"), TEXT("備份恢復"), FMargin(300.f, 60.f, 500.f, 400.f), [this] { return BuildBackups(); });
	AddFloat(TEXT("recent"), TEXT("最近的場景"), FMargin(300.f, 60.f, 520.f, 380.f), [this] { return BuildRecent(); });
	AddFloat(TEXT("stories"), TEXT("播放故事"), FMargin(300.f, 60.f, 420.f, 360.f), [this] { return BuildStories(); });
	AddFloat(TEXT("material"), TEXT("材質編輯器"), FMargin(300.f, 60.f, 640.f, 420.f), [this] { return BuildMaterialEditor(); });
	AddFloat(TEXT("animctl"), TEXT("動畫控制器"), FMargin(470.f, 400.f, 300.f, 170.f), [this] { return BuildAnimController(); });
	AddFloat(TEXT("bgm"), TEXT("背景音樂"), FMargin(142.f, 36.f, 280.f, 420.f), [this] { return BuildBgm(); });
	AddFloat(TEXT("outside"), TEXT("外部音源"), FMargin(142.f, 36.f, 320.f, 360.f), [this] { return BuildOutsideSound(); });
	AddFloat(TEXT("voice"), TEXT("語音"), FMargin(142.f, 36.f, 600.f, 420.f), [this] { return BuildVoice(); });
	AddFloat(TEXT("help"), TEXT("說明"), FMargin(640.f, 120.f, 300.f, 140.f), [this]
	{
		return SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 4.f)[OKStudioStyle::Label(FText::FromString(PinnedHelpTitle), 11.f)]
			+ SVerticalBox::Slot().FillHeight(1.f)[SNew(STextBlock).Text(FText::FromString(PinnedHelp)).Font(OKStudioStyle::Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).AutoWrapText(true)];
	});
	AddFloat(TEXT("dialog"), TEXT("確認"), FMargin(640.f, 380.f, 340.f, 120.f), [this] { return BuildDialog(); });
}

void SOKStudioPanel::BringToFront(SConstraintCanvas::FSlot* Slot)
{
	if (!Slot) return;
	TopZ += 1.f;
	Slot->SetZOrder(TopZ);
}

void SOKStudioPanel::RebuildFloat(const FString& Id)
{
	FFloat* F = Floats.Find(Id);
	if (F && F->Body && F->Build) F->Body->SetContent(F->Build());
}

void SOKStudioPanel::DeferFloat(const FString& Id)
{
	RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this, Id](double, float) { if (IsFloatOpen(Id)) RebuildFloat(Id); return EActiveTimerReturnType::Stop; }));
}

void SOKStudioPanel::OpenFloat(const FString& Id, bool bToggle)
{
	FFloat* F = Floats.Find(Id);
	if (!F) return;
	// A toggle closes the window only when it is in front: one under another window (the 動畫 page over the card list)
	// comes up instead, as clicking its menu button again would mean.
	if (F->bOpen && bToggle && (!F->Slot || F->Slot->GetZOrder() >= TopZ)) { CloseFloat(Id); return; }
	if (Algo::FindByPredicate(AddLists, [&Id](const TCHAR* L) { return Id == L; }))
	{
		CloseAddLists(Id);
		if (Page == EPage::ItemAdd || Page == EPage::LightAdd) SetPage(EPage::None);
	}
	F->bOpen = true;
	// What F framed stays clear of the timeline that just opened over it (U231), once the open area knows of the window.
	if (Id == TEXT("timeline") && Game.IsValid() && Game->ViewStillFramed())
		RegisterActiveTimer(0.1f, FWidgetActiveTimerDelegate::CreateLambda([this](double, float)
		{
			UpdateClearView();
			if (Game.IsValid() && Game->ViewStillFramed()) Game->Reframe();
			return EActiveTimerReturnType::Stop;
		}));
	if (Id == TEXT("cards") && CardFiles.IsEmpty()) ScanCardFolder();
	if (Id == TEXT("scenes")) ScanScenes();
	if (Id == TEXT("quick")) RunQuickSearch();
	if (Id == TEXT("export"))
	{
		// The last choices (U136: every new session opened on PNG 序列 to the end), and beside the timeline rather than
		// on it: the window covered the keys it exports.
		if (!bExportChoicesRead) { bExportChoicesRead = true; ReadExportChoices(); }
		const FFloat* T = Floats.Find(TEXT("timeline"));
		if (T && T->bOpen && Canvas && FBox2D(F->Pos, F->Pos + F->Size).Intersect(FBox2D(T->Pos, T->Pos + T->Size)))
		{
			const FVector2D Area = Canvas->GetCachedGeometry().GetLocalSize();
			if (T->Pos.X + T->Size.X + 4.f + F->Size.X <= Area.X) F->Pos = FVector2D(T->Pos.X + T->Size.X + 4.f, T->Pos.Y);
			else if (T->Pos.Y - F->Size.Y - 4.f >= 40.f) F->Pos = FVector2D(T->Pos.X, T->Pos.Y - F->Size.Y - 4.f);
			else if (T->Pos.X - F->Size.X - 4.f >= 40.f) F->Pos = FVector2D(T->Pos.X - F->Size.X - 4.f, T->Pos.Y);
		}
	}
	if (Id == TEXT("dialog") && Canvas)
	{
		const FVector2D Area = Canvas->GetCachedGeometry().GetLocalSize();
		if (Area.X > 100.f) F->Pos = (Area - F->Size) * 0.5f;
	}
	BringToFront(F->Slot);
	OpenOrder.Remove(Id);
	OpenOrder.Add(Id);
	bLayoutDirty = true;
	DeferFloat(Id);
	DeferSubMenu();
}

void SOKStudioPanel::CloseAddLists(const FString& Keep)
{
	for (const TCHAR* Other : AddLists) if (Keep != Other && IsFloatOpen(Other)) CloseFloat(Other);
}

void SOKStudioPanel::CloseFloat(const FString& InId)
{
	// A copy: Esc passes OpenOrder.Last(), and removing an element of OpenOrder by a reference into it asserts (U86).
	const FString Id = InId;
	FFloat* F = Floats.Find(Id);
	if (!F) return;
	if (Id == TEXT("poselib")) CancelPosePreview();
	F->bOpen = false;
	OpenOrder.Remove(Id);
	if (Id == TEXT("timeline")) TimelineView.Reset();
	if (Id == TEXT("timeline_curve")) CurveView.Reset();
	bLayoutDirty = true;
	// The body goes after this event (a widget cannot be destroyed inside its own callback).
	RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this, Id](double, float) { if (FFloat* X = Floats.Find(Id); X && !X->bOpen && X->Body) X->Body->SetContent(SNullWidget::NullWidget); return EActiveTimerReturnType::Stop; }));
	DeferSubMenu();
}

void SOKStudioPanel::LoadLayout()
{
	FString Text;
	TSharedPtr<FJsonObject> J;
	if (!FFileHelper::LoadFileToString(Text, *LayoutFile()) || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), J) || !J) return;
	J->TryGetBoolField(TEXT("root"), bShowRoot);
	J->TryGetBoolField(TEXT("workspace"), bShowWorkspace);
	J->TryGetBoolField(TEXT("groups"), bShowGroups);
	J->TryGetBoolField(TEXT("transform"), bShowTransform);
	const TSharedPtr<FJsonObject>* Windows = nullptr;
	if (J->TryGetObjectField(TEXT("windows"), Windows))
		for (const auto& P : (*Windows)->Values)
		{
			FFloat* F = Floats.Find(FString(*P.Key));
			const TSharedPtr<FJsonObject> W = P.Value->AsObject();
			if (!F || !W) continue;
			const FVector2D Saved(W->GetNumberField(TEXT("x")), W->GetNumberField(TEXT("y")));
			// A window the person never moved takes today's default (U184). The file says which default it was saved
			// under; older files do not, so a default that moved is listed here.
			double DefaultX = 0.0, DefaultY = 0.0;
			FVector2D SavedDefault = F->Default;
			if (W->TryGetNumberField(TEXT("dx"), DefaultX) && W->TryGetNumberField(TEXT("dy"), DefaultY)) SavedDefault = FVector2D(DefaultX, DefaultY);
			else if (FString(*P.Key) == TEXT("poselib")) SavedDefault = FVector2D(140.f, 40.f);
			// U219: where the timeline and the export window used to stand over the view; nobody chose these.
			const bool bOldSpot = (FString(*P.Key) == TEXT("timeline") && Saved.Equals(FVector2D(460.f, 319.f), 1.0)) || (FString(*P.Key) == TEXT("export") && Saved.Equals(FVector2D(984.f, 319.f), 1.0));
			F->Pos = bOldSpot || Saved.Equals(SavedDefault, 1.0) ? F->Default : Saved;
			bool bOpen = false;
			// The dialog, the colour window and the windows about one scene never reopen by themselves (ReopensByItself).
			if (W->TryGetBoolField(TEXT("open"), bOpen) && bOpen && ReopensByItself(FString(*P.Key))) RegisterActiveTimer(0.f, FWidgetActiveTimerDelegate::CreateLambda([this, Id = FString(*P.Key)](double, float) { OpenFloat(Id); return EActiveTimerReturnType::Stop; }));
		}
	const TSharedPtr<FJsonObject>* Detail = nullptr;
	if (J->TryGetObjectField(TEXT("detail"), Detail))
		for (const auto& P : (*Detail)->Values)
			if (const TSharedPtr<FJsonObject> W = P.Value->AsObject()) DetailOffsets.Add(uint8(FCString::Atoi(*FString(*P.Key))), FVector2D(W->GetNumberField(TEXT("x")), W->GetNumberField(TEXT("y"))));
	bLayoutDirty = false;
}

void SOKStudioPanel::SaveLayout() const
{
	TSharedRef<FJsonObject> J = MakeShared<FJsonObject>();
	J->SetBoolField(TEXT("root"), bShowRoot);
	J->SetBoolField(TEXT("workspace"), bShowWorkspace);
	J->SetBoolField(TEXT("groups"), bShowGroups);
	J->SetBoolField(TEXT("transform"), bShowTransform);
	TSharedRef<FJsonObject> Windows = MakeShared<FJsonObject>();
	for (const TPair<FString, FFloat>& P : Floats)
	{
		TSharedRef<FJsonObject> W = MakeShared<FJsonObject>();
		W->SetNumberField(TEXT("x"), P.Value.Pos.X);
		W->SetNumberField(TEXT("y"), P.Value.Pos.Y);
		W->SetNumberField(TEXT("dx"), P.Value.Default.X);
		W->SetNumberField(TEXT("dy"), P.Value.Default.Y);
		W->SetBoolField(TEXT("open"), P.Value.bOpen && ReopensByItself(P.Key));
		Windows->SetObjectField(P.Key, W);
	}
	J->SetObjectField(TEXT("windows"), Windows);
	TSharedRef<FJsonObject> Detail = MakeShared<FJsonObject>();
	for (const TPair<uint8, FVector2D>& P : DetailOffsets)
	{
		TSharedRef<FJsonObject> W = MakeShared<FJsonObject>();
		W->SetNumberField(TEXT("x"), P.Value.X);
		W->SetNumberField(TEXT("y"), P.Value.Y);
		Detail->SetObjectField(FString::FromInt(P.Key), W);
	}
	J->SetObjectField(TEXT("detail"), Detail);
	FString Out;
	FJsonSerializer::Serialize(J, TJsonWriterFactory<>::Create(&Out));
	FFileHelper::SaveStringToFile(Out, *LayoutFile(), FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
}

void SOKStudioPanel::WatchUnkeyed()
{
	// A change to what keys hold (place, face, hands, clothes, style, FK, a held frame) is undone by the next change of
	// time. It went without a word (U214, U218). The motion too once the track keys motions (U230).
	FOKSceneObject* O = Game->Selection.Num() == 1 ? Obj() : nullptr;
	const FOKSceneTrack* Track = O ? Game->Document->TrackOf(O->Id) : nullptr;
	const bool bTracked = Track && !Track->Keys.IsEmpty();
	if (!bTracked || O->Id != WatchId || Game->TimelineTime != WatchTime)
	{
		if (bUnkeyed && O && O->Id == WatchId) SetStatus(TEXT("剛才的改動沒打 key，已還原。改完先打 key（K）再換時間"));
		bUnkeyed = false;
		WatchId = bTracked ? O->Id : -1;
		WatchTime = Game->TimelineTime;
		if (bTracked) WatchState = UOKSceneDocument::KeyedState(*O, Game->Document->HasMotionKeys(O->Id));
		return;
	}
	const FString State = UOKSceneDocument::KeyedState(*O, Game->Document->HasMotionKeys(O->Id));
	const FOKSceneKey* Key = Game->Document->KeyAt(O->Id, WatchTime);
	if (State == WatchState || (Key && State == UOKSceneDocument::KeyedState(*O, *Key)))
	{
		bUnkeyed = false;
		WatchState = State;
		return;
	}
	if (!bUnkeyed) SetStatus(O->Name + TEXT(" 的改動還沒打 key（K）；換時間或播放會還原"));
	bUnkeyed = true;
}

TSharedRef<SWidget> SOKStudioPanel::BuildStartHint()
{
	auto Start = [this](const TCHAR* Label, const TCHAR* Command) { return Button(FText::FromString(Label), Cmd(Command), 0.f, 26.f, false, 11.f); };
	return SNew(SBorder).BorderImage(Brush(Panel())).Padding(FMargin(12.f, 10.f))
		.Visibility_Lambda([this]
		{
			const bool bEmpty = Game.IsValid() && Game->File.IsEmpty() && Game->Document->Map < 0 && !Game->Document->Objects.ContainsByPredicate([](const FOKSceneObject& O)
				{ return O.Kind == EOKSceneObjectKind::Character || O.Kind == EOKSceneObjectKind::Item; });
			return bEmpty ? EVisibility::Visible : EVisibility::Collapsed;
		})
		[
			SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString(TEXT("從這裡開始")), 13.f)]
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 6.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Start(TEXT("加入角色"), TEXT("page.charloader"))]
				+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Start(TEXT("選地圖"), TEXT("add.map"))]
				+ SHorizontalBox::Slot().FillWidth(1.f)[Start(TEXT("開啟場景"), TEXT("page.files"))]
			]
			+ SVerticalBox::Slot().AutoHeight()[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).AutoWrapText(true)
				.Text(FText::FromString(TEXT("做影片：加角色 → 左上人形圖示的「動畫」選動作 → 右上時間軸打 key → 時間軸的「輸出…」。原作場景在「開啟場景」的 KStudio 分頁。")))]
		];
}

FString SOKStudioPanel::ExportResult() const
{
	if (Game->LastMovieError == TEXT("cancelled")) return TEXT("已取消輸出");
	if (!Game->LastMovieError.IsEmpty()) return TEXT("輸出失敗：") + Game->LastMovieError;
	if (Game->LastMovie.IsEmpty()) return TEXT("輸出完成：") + Game->ExportFolder();
	return (Game->LastMovieNote.IsEmpty() ? FString(TEXT("輸出完成：")) : TEXT("輸出完成（") + Game->LastMovieNote + TEXT("）：")) + Game->LastMovie;
}

void SOKStudioPanel::StartNextVmd()
{
	while (!MmdQueue.IsEmpty())
	{
		const TPair<int32, FString> Next = MmdQueue[0];
		MmdQueue.RemoveAt(0);
		const FOKSceneObject* X = Game->Document->Find(Next.Key);
		if (!X || X->Kind != EOKSceneObjectKind::Character) { ++MmdQueueDone; ++MmdSkipped; continue; }
		AKKPreviewActor* Preview = Game->SceneActor ? Game->SceneActor->PreviewOf(Next.Key) : nullptr;
		const FOkSession* Sess = Preview && Preview->Session.IsOpen() ? &Preview->Session : nullptr;
		const float ObjScaleY = FMath::Max(float(X->Transform.GetScale3D().Z), 0.001f);
		TSharedPtr<FVmdTask> Task = MakeShared<FVmdTask>();
		Task->CharId = Next.Key;
		Task->SceneSerial = Game->SceneSerial;
		Task->Name = X->Name;
		Task->Card = X->Character.Card;
		Task->Path = Next.Value;
		Task->Params = FString::Printf(TEXT("{\"obj_scale_y\":%.6f}"), ObjScaleY);
		Task->bShaped = Sess != nullptr;
		Task->Job = FOkAnimBridge::VmdJobNew(Sess, ObjScaleY);
		VmdTask = Task;
		VmdFuture = AsyncThread([Task]
		{
			if (!FOkAnimBridge::VmdJobRun(Task->Job, Task->Path, Task->Params, Task->Bytes)) Task->Error = FOkAnimBridge::LastError();
			else
			{
				FString Info;
				TSharedPtr<FJsonObject> Fields;
				if (FOkAnimBridge::Info(Task->Bytes, Info) && FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Info), Fields)) Fields->TryGetNumberField(TEXT("duration"), Task->Seconds);
			}
			FOkAnimBridge::VmdJobFree(Task->Job);
			Task->Job = nullptr;
			Task->bDone = true;
		}, 16 * 1024 * 1024, TPri_BelowNormal);
		return;
	}
}

void SOKStudioPanel::FinishVmd(FVmdTask& Task)
{
	// The answer belongs to the scene that asked; the character is looked up again, it may have gone meanwhile.
	if (Task.bCancelled || Task.SceneSerial != Game->SceneSerial) return;
	++MmdQueueDone;
	FOKSceneObject* X = Game->Document->Find(Task.CharId);
	if (!X || X->Kind != EOKSceneObjectKind::Character || X->Character.Card != Task.Card) { ++MmdSkipped; return; }
	FString Stem = FPaths::MakeValidFileName(FPaths::GetBaseFilename(Task.Path));
	if (Stem.IsEmpty()) Stem = TEXT("vmd");
	// Named by what it holds: "#2 動作" of one scene overwrote "#2 動作" of another, which then danced the wrong dance.
	const FString RelPath = FString::Printf(TEXT("UserData/Studio/anim/vmd_%d_%s_%08x.okanim"), Task.CharId, *Stem, FCrc::MemCrc32(Task.Bytes.GetData(), Task.Bytes.Num()));
	const FString AbsOut = FPaths::ProjectDir() / RelPath;
	IFileManager::Get().MakeDirectory(*FPaths::GetPath(AbsOut), true);
	if (Task.Error.IsEmpty() && !FFileHelper::SaveArrayToFile(Task.Bytes, *AbsOut)) Task.Error = TEXT("無法寫入動畫檔：") + AbsOut;
	if (!Task.Error.IsEmpty())
	{
		++MmdFailed;
		MmdFailNote = Task.Error;
		return;
	}
	const bool bWasSameFile = X->Character.AnimFile == RelPath;
	if (Game->SceneActor) Game->SceneActor->SetActiveVmdSource(Task.CharId, Task.Path, RelPath);
	// On the live character: building it again took seconds of a frozen picture, and solved the VMD a second time.
	FString Error;
	if (Game->SceneActor && Game->SceneActor->SetCharacterAnimFile(Task.CharId, RelPath, Error)) { Changed(); DeferRebuild(); }
	else
	{
		PickAnimFile(*X, RelPath);
		if (bWasSameFile && Game->SceneActor) Game->SceneActor->Rebuild(Task.CharId);
	}
	// The timeline as long as the dance (U240: it stayed 10 s under a 3 minute motion, and the rest could not be reached).
	Game->Document->Duration = FMath::Max(Game->Document->Duration, float(Task.Seconds));
	DeferFloat(TEXT("mmd"));
	SetStatus(FString::Printf(TEXT("已載入 VMD（%s骨架）：#%d %s ← %s"),
		Task.bShaped ? TEXT("角色體型") : TEXT("標準"), Task.CharId, *X->Name, *FPaths::GetCleanFilename(Task.Path)));
}

void SOKStudioPanel::CancelVmd()
{
	if (!VmdRunning()) return;
	const int32 Applied = MmdQueueDone - MmdSkipped - MmdFailed;
	MmdQueue.Reset();
	if (VmdTask) VmdTask->bCancelled = true;
	MmdQueueTotal = MmdQueueDone = MmdSkipped = MmdFailed = 0;
	SetStatus(FString::Printf(TEXT("已取消套用 VMD（已完成 %d 個角色）"), Applied));
}

void SOKStudioPanel::TickVmdQueue()
{
	if (!VmdTask && MmdQueue.IsEmpty()) return;
	// The scene was replaced: what waits is dropped, what is on the worker finishes there and is thrown away.
	if (VmdSerial != Game->SceneSerial)
	{
		VmdSerial = Game->SceneSerial;
		MmdQueue.Reset();
		MmdQueueTotal = MmdQueueDone = MmdSkipped = MmdFailed = 0;
		if (StatusText().StartsWith(TEXT("套用 VMD"))) SetStatus(TEXT("場景已更換，未完成的 VMD 已取消"));
	}
	// Not under an export or a drag: the scene holds still for those.
	const FString Busy = Game->BusyReason();
	if (VmdTask && VmdTask->bDone && Busy != TEXT("exporting") && Busy != TEXT("dragging"))
	{
		VmdFuture.Wait();
		VmdFuture = TFuture<void>();
		const TSharedPtr<FVmdTask> Done = MoveTemp(VmdTask);
		VmdTask.Reset();
		FinishVmd(*Done);
		VmdStatusAt = 0.;
	}
	// A character still building has no shaped skeleton to solve on yet.
	if (!VmdTask && !MmdQueue.IsEmpty() && !(Game->SceneActor && Game->SceneActor->HasPendingBuilds())) StartNextVmd();
	if (VmdTask || !MmdQueue.IsEmpty())
	{
		const double Now = FPlatformTime::Seconds();
		if (MmdQueueTotal > 0 && Now - VmdStatusAt > 1.)
		{
			VmdStatusAt = Now;
			SetStatus(FString::Printf(TEXT("套用 VMD %d / %d：%s 轉換中"), FMath::Min(MmdQueueDone + 1, MmdQueueTotal), MmdQueueTotal, VmdTask ? *VmdTask->Name : TEXT("等待")));
		}
		return;
	}
	if (MmdQueueTotal == 0) return;
	// All through: one line for the lot. A single character keeps its own line unless it did not work.
	const int32 Applied = MmdQueueTotal - MmdSkipped - MmdFailed;
	FString Note = MmdQueueTotal > 1 || MmdSkipped + MmdFailed > 0 ? FString::Printf(TEXT("已套用 VMD 到 %d 個角色"), Applied) : FString();
	if (MmdSkipped > 0) Note += FString::Printf(TEXT("，%d 個已不在場景中"), MmdSkipped);
	if (MmdFailed > 0) Note += FString::Printf(TEXT("，%d 個失敗：%s"), MmdFailed, *MmdFailNote);
	if (!Note.IsEmpty()) SetStatus(Note);
}

void SOKStudioPanel::TickUi(float DeltaTime)
{
	if (!Game.IsValid()) return;
	FrameMaxMs = FMath::Max(FrameMaxMs, FApp::GetDeltaTime() * 1000.);
	TickItemPreview();
	// The open report once the scene's objects had their chance to build.
	if (ReportPending > 0 && !(Game->SceneActor && Game->SceneActor->HasPendingBuilds()) && --ReportPending == 0 && !Game->LoadReport().IsEmpty()) ShowLoadReport();
	// U251: a big scene builds a character a frame; how far it is.
	if (const int32 Left = Game->SceneActor ? Game->SceneActor->PendingBuilds() : 0)
	{
		BuildTotal = Game->Document->Objects.Num();
		SetStatus(FString::Printf(TEXT("建置場景物件 %d / %d"), BuildTotal - Left, BuildTotal));
	}
	else if (BuildTotal > 0)
	{
		SetStatus(FString::Printf(TEXT("場景建置完成（%d 個物件）"), BuildTotal));
		BuildTotal = 0;
	}
	// The guide's drag readout on the status line.
	if (!Game->GuideReadout.IsEmpty()) SetStatus(Game->GuideReadout);
	WatchUnkeyed();
	// U200: an export's progress and result here too, for when its window is closed.
	const bool bExporting = Game->IsExporting();
	if (bExporting) SetStatus(FString::Printf(TEXT("輸出中 %d / %d 幀"), Game->ExportFrameIndex(), Game->ExportFrameCount()));
	else if (bWasExporting) SetStatus(ExportResult());
	bWasExporting = bExporting;
	TickVmdQueue();
	TickMapPrepare();
	TickMapThumbs();
	TickSit();
	TickLand();
	if (ExportRangeSerial != Game->SceneSerial) { ExportRangeSerial = Game->SceneSerial; ExportFromT = 0.f; ExportToT = -1.f; }
	// U242: the MMD window lists the cast. Someone added, removed or given a motion while it is open shows up there.
	if (IsFloatOpen(TEXT("mmd")))
	{
		uint32 Cast = 0;
		for (const FOKSceneObject& O : Game->Document->Objects)
			if (O.Kind == EOKSceneObjectKind::Character) Cast = HashCombine(HashCombine(Cast, GetTypeHash(O.Id)), HashCombine(GetTypeHash(O.Name), GetTypeHash(O.Character.AnimFile)));
		if (Cast != MmdCast) { MmdCast = Cast; DeferFloat(TEXT("mmd")); }
	}
	// The colour window is bound to the object it was opened for.
	if (IsFloatOpen(TEXT("color")) && ColorKey.StartsWith(TEXT("obj")) && FCString::Atoi(*ColorKey.Mid(3)) != Game->SelectedId) CloseFloat(TEXT("color"));
	// The material editor follows the selection, and fills in once the item has built (again after a shader edit).
	if (IsFloatOpen(TEXT("material")))
	{
		const AKKPreviewActor* Shown = Game->SceneActor ? Game->SceneActor->PreviewOf(Game->SelectedId) : nullptr;
		const TPair<int32, int32> Now(Game->SelectedId, Shown ? Shown->Session.PartCount() : 0);
		if (Now != MaterialShown || Shown != MaterialShownActor) { if (Now.Key != MaterialShown.Key) MaterialPart = 0; MaterialShown = Now; MaterialShownActor = Shown; DeferFloat(TEXT("material")); }
	}
	// The resource check fills in each original card's missing mods once its background check is done.
	if (bAbsentModsWaiting)
	{
		bool bAll = true;
		for (const auto& C : AbsentModChecks) bAll &= C.Value->bDone.load();
		if (bAll) { bAbsentModsWaiting = false; if (IsFloatOpen(TEXT("resources"))) DeferFloat(TEXT("resources")); }
	}
	// The animation controller lists the Studio controls of the selected character's motion, which change with it.
	if (IsFloatOpen(TEXT("animctl")))
	{
		FString Now = FString::FromInt(Game->SelectedId);
		if (Game->SceneActor) for (const TPair<FString, float>& P : Game->SceneActor->BlendControlsOf(Game->SelectedId)) Now += TEXT("|") + P.Key;
		if (Now != AnimCtlShown) { AnimCtlShown = Now; DeferFloat(TEXT("animctl")); }
	}
	// Orbiting leaves the camera silently (U238): the keys then seem to do nothing, so say what happened.
	if (Game->Document)
	{
		const int32 Active = Game->Document->ActiveCamera;
		const FOKSceneObject* Left = ViewCamera >= 0 && Active < 0 ? Game->Document->Find(ViewCamera) : nullptr;
		if (Left) SetStatus(FString::Printf(TEXT("離開「%s」的視角：自由視角看不到鏡頭 key 的移動，按「用此相機」回去"), *Left->Name));
		ViewCamera = Active;
	}
	// The voice window shows the selected character's list and what it browses.
	if (IsFloatOpen(TEXT("voice")))
	{
		FString Now = FString::Printf(TEXT("%d|%d|%d|%d"), Game->SelectedId, VoiceGroupPick, VoiceCategoryPick, VoiceListPick);
		if (const FOKSceneObject* O = Game->Document->Find(Game->SelectedId); O && O->Kind == EOKSceneObjectKind::Character)
			for (const FOKSceneVoice& V : O->Character.Voices) Now += FString::Printf(TEXT("|%d.%d.%d"), V.Group, V.Category, V.No);
		if (Now != VoiceShown) { VoiceShown = Now; DeferFloat(TEXT("voice")); }
	}
	// The window title: the scene and a star while it has unsaved changes.
	if (GEngine && GEngine->GameViewport)
		if (TSharedPtr<SWindow> Window = GEngine->GameViewport->GetWindow())
		{
			const FString Name = Game->File.IsEmpty() ? FString(TEXT("新場景")) : FPaths::GetBaseFilename(Game->File);
			const FString Title = FString::Printf(TEXT("OK Studio — %s%s"), *Name, Game->bDirty ? TEXT(" *") : TEXT(""));
			if (Window->GetTitle().ToString() != Title) Window->SetTitle(FText::FromString(Title));
		}
	const double Now = FPlatformTime::Seconds();
	if (bLayoutDirty && Now - LayoutSavedAt > 2.) { SaveLayout(); bLayoutDirty = false; LayoutSavedAt = Now; }
	// Export progress in its window.
	static int32 LastFrame = -2;
	if (IsFloatOpen(TEXT("export")) && Game->ExportFrameIndex() != LastFrame) { LastFrame = Game->ExportFrameIndex(); if (LastFrame < 0) DeferFloat(TEXT("export")); }
}

// --- Dialog ---

void SOKStudioPanel::Confirm(const FString& Text, const TArray<TPair<FString, TFunction<void()>>>& Buttons)
{
	DialogText = Text;
	DialogButtons = Buttons;
	OpenFloat(TEXT("dialog"));
}

void SOKStudioPanel::GuardUnsaved(TFunction<void()> Continue)
{
	if (!Game.IsValid() || !Game->bDirty) { if (Continue) Continue(); return; }
	Confirm(TEXT("場景有未儲存的變更。"), {
		{ TEXT("儲存並繼續"), [this, Continue] { if (RunCommand(TEXT("scene.save")) && Continue) Continue(); } },
		{ TEXT("不儲存"), [Continue] { if (Continue) Continue(); } },
		{ TEXT("取消"), nullptr } });
}

TSharedRef<SWidget> SOKStudioPanel::BuildDialog()
{
	TSharedRef<SHorizontalBox> Row = SNew(SHorizontalBox);
	for (const TPair<FString, TFunction<void()>>& B : DialogButtons)
	{
		TFunction<void()> Do = B.Value;
		Row->AddSlot().FillWidth(1.f).Padding(2.f, 0.f)[Button(FText::FromString(B.Key), [this, Do] { CloseFloat(TEXT("dialog")); if (Do) Do(); }, 0.f, 24.f, false, 11.f)];
	}
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().FillHeight(1.f).Padding(6.f).VAlign(VAlign_Center)[SNew(STextBlock).Font(Font(12.f)).ColorAndOpacity(OKStudioStyle::Text()).AutoWrapText(true).Text(FText::FromString(DialogText))]
		+ SVerticalBox::Slot().AutoHeight().Padding(2.f, 0.f, 2.f, 4.f)[Row];
}

// --- Tree editing ---

TSharedPtr<SWidget> SOKStudioPanel::TreeContextMenu()
{
	if (!Game.IsValid() || Game->Selection.IsEmpty()) return nullptr;
	struct FItem { const TCHAR* Label; const TCHAR* Command; };
	const FItem Items[] = {
		{ TEXT("改名"), TEXT("edit.rename") }, { TEXT("拷貝"), TEXT("edit.copy") }, { TEXT("貼上"), TEXT("edit.paste") }, { TEXT("複製物件"), TEXT("edit.duplicate") },
		{ TEXT("全選角色"), TEXT("edit.selectchars") }, { TEXT("刪除"), TEXT("edit.delete") }, { TEXT("隱藏／顯示"), TEXT("edit.hide") }, { TEXT("移到根層"), TEXT("edit.root") }, { TEXT("設為其他選取的父物件"), TEXT("edit.parent") },
		{ TEXT("聚焦"), TEXT("camera.focus") }, { TEXT("選取存成場景"), TEXT("edit.saveas") }, { TEXT("複製變換"), TEXT("transform.copy") }, { TEXT("貼上變換"), TEXT("transform.paste") },
		{ TEXT("複製姿勢"), TEXT("pose.copy") }, { TEXT("貼上姿勢"), TEXT("pose.paste") }, { TEXT("打 key"), TEXT("timeline.key") }, { TEXT("面向對方"), TEXT("transform.face") }, { TEXT("看對方"), TEXT("transform.look") }, { TEXT("放到下方表面"), TEXT("transform.drop") }, { TEXT("坐到椅子上"), TEXT("transform.sit") },
	};
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	for (const FItem& I : Items)
	{
		const FString Command = I.Command;
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
		[
			Button(FText::FromString(Tip(I.Label, Command)), [this, Command] { FSlateApplication::Get().DismissAllMenus(); RunCommand(Command); }, 190.f, 18.f, false, 10.f)
		];
	}
	AddModMenuItems(Box);
	return MenuScaled(SNew(SBorder).BorderImage(Brush(Panel())).Padding(4.f)[Box]);
}

void SOKStudioPanel::BeginRename()
{
	if (!Game.IsValid() || Game->SelectedId < 0) return;
	LocateSelection();
	const int32 Id = Game->SelectedId;
	// The row exists once the list has drawn it.
	RegisterActiveTimer(0.05f, FWidgetActiveTimerDelegate::CreateLambda([this, Id](double, float)
	{
		if (TSharedPtr<SInlineEditableTextBlock> Name = RowNames.FindRef(Id).Pin()) Name->EnterEditingMode();
		return EActiveTimerReturnType::Stop;
	}));
}

bool SOKStudioPanel::CanDropOn(const TArray<int32>& Ids, int32 Target) const
{
	if (!Game.IsValid() || !Game->Document->Find(Target) || Ids.IsEmpty()) return false;
	for (int32 Id : Ids)
	{
		if (Id == Target) return false;
		// Not under itself: the target must not be inside a dragged object.
		for (const FOKSceneObject* P = Game->Document->Find(Target); P; P = Game->Document->Find(P->Parent)) if (P->Id == Id) return false;
	}
	return true;
}

void SOKStudioPanel::DropOn(const TArray<int32>& Ids, int32 Target)
{
	for (int32 Id : Ids) Game->Document->Reparent(Id, Target);
	Collapsed.Remove(Target);
	Game->SelectMany(Ids, Ids.Last());
	SetStatus(FString::Printf(TEXT("%d 個物件移到 %s 底下"), Ids.Num(), *Game->Document->Find(Target)->Name));
}

bool SOKStudioPanel::DropOnPoint(const TArray<int32>& Ids, const FString& Key)
{
	const int32 Character = GroupCharacter();
	if (Character < 0) return false;
	int32 Done = 0;
	for (int32 Id : Ids)
	{
		if (Id == Character || !CanDropOn({ Id }, Character)) continue;
		Game->Document->Reparent(Id, Character);
		if (FOKSceneObject* O = Game->Document->Find(Id)) { O->AttachBone = Key; O->Transform = FTransform::Identity; ++Done; }
	}
	Changed();
	Game->SelectMany(Ids, Ids.Last());
	SetStatus(FString::Printf(TEXT("%d 個物件掛到 %s"), Done, *Key));
	return Done > 0;
}

void SOKStudioPanel::CopySelection()
{
	if (!Game.IsValid() || Game->Selection.IsEmpty()) return;
	Clipboard = Game->Document->ExportFragment(Game->SelectionRoots());
	FPlatformApplicationMisc::ClipboardCopy(*Clipboard);
	SetStatus(FString::Printf(TEXT("已拷貝 %d 個物件"), Game->SelectionRoots().Num()));
}

bool SOKStudioPanel::PasteClipboard()
{
	if (!Game.IsValid()) return false;
	FString Text;
	FPlatformApplicationMisc::ClipboardPaste(Text);
	if (!Text.Contains(TEXT("okscene-fragment"))) Text = Clipboard;
	if (Text.IsEmpty()) return false;
	const FOKSceneObject* Sel = Game->Document->Find(Game->SelectedId);
	const int32 Parent = !Sel ? -1 : (Sel->Kind == EOKSceneObjectKind::Folder ? Sel->Id : Sel->Parent);
	FString Error;
	const TArray<int32> New = Game->Document->PasteFragment(Text, Parent, Error);
	if (New.IsEmpty()) { SetStatus(TEXT("貼上失敗：") + Error); return false; }
	Game->SelectMany(New, New.Last());
	SetStatus(FString::Printf(TEXT("已貼上 %d 個物件"), New.Num()));
	return true;
}

void SOKStudioPanel::DuplicateSelection()
{
	TArray<int32> New;
	for (int32 Id : Game->SelectionRoots()) { const int32 Copy = Game->Document->Duplicate(Id); if (Copy >= 0) New.Add(Copy); }
	if (New.Num()) Game->SelectMany(New, New.Last());
}

void SOKStudioPanel::DuplicateSelectionOffset()
{
	// As 複製物件, the copies moved 20 cm along the view's right so they do not sit inside the originals.
	DuplicateSelection();
	UWorld* World = Game->SceneActor ? Game->SceneActor->GetWorld() : nullptr;
	APlayerController* PC = World ? World->GetFirstPlayerController() : nullptr;
	const FVector Right = PC && PC->PlayerCameraManager ? FRotationMatrix(PC->PlayerCameraManager->GetCameraRotation()).GetUnitAxis(EAxis::Y) : FVector(1.f, 0.f, 0.f);
	for (int32 Id : Game->SelectionRoots())
		if (FOKSceneObject* O = Game->Document->Find(Id))
		{
			// The offset is in the parent's space (the transform is local to it).
			const FTransform ParentWorld = Game->Document->ChildFrame(O->Parent);
			O->Transform.AddToTranslation(ParentWorld.InverseTransformVector(Right * 20.f));
		}
	Changed();
}

void SOKStudioPanel::GroupSelection()
{
	// HS2Studio6-style grouping: a new folder beside the first selected object holds the selection (world placement kept).
	const TArray<int32> Roots = Game->SelectionRoots();
	if (Roots.IsEmpty()) { SetStatus(TEXT("沒有選取")); return; }
	const FOKSceneObject* First = Game->Document->Find(Roots[0]);
	const int32 Folder = Game->Document->AddObject(EOKSceneObjectKind::Folder, TEXT("群組"), First ? First->Parent : -1);
	for (int32 Id : Roots) Game->Document->Reparent(Id, Folder);
	Game->Select(Folder);
	SetStatus(FString::Printf(TEXT("%d 個物件放進新群組"), Roots.Num()));
	Changed();
}

void SOKStudioPanel::UngroupSelection()
{
	// The selected folders' children move up to the folder's parent (world placement kept), then the folders go.
	TArray<int32> Freed, Folders;
	for (int32 Id : Game->Selection)
		if (const FOKSceneObject* F = Game->Document->Find(Id)) if (F->Kind == EOKSceneObjectKind::Folder) Folders.Add(Id);
	for (int32 Folder : Folders)
	{
		const FOKSceneObject* F = Game->Document->Find(Folder);
		if (!F) continue;
		const int32 Up = F->Parent;
		TArray<int32> Children;
		for (const FOKSceneObject& O : Game->Document->Objects) if (O.Parent == Folder) Children.Add(O.Id);
		for (int32 Child : Children) { Game->Document->Reparent(Child, Up); Freed.Add(Child); }
		Game->Document->RemoveObject(Folder);
	}
	if (Folders.IsEmpty()) { SetStatus(TEXT("選取裡沒有資料夾")); return; }
	Game->SelectMany(Freed, Freed.Num() ? Freed.Last() : -1);
	Changed();
}

void SOKStudioPanel::SoloSelection()
{
	// Only the selection (with its parents and children) shows; again: every object's own visibility comes back.
	if (SoloSaved.Num())
	{
		for (const TPair<int32, bool>& P : SoloSaved) if (FOKSceneObject* O = Game->Document->Find(P.Key)) O->bVisible = P.Value;
		SoloSaved.Reset();
		SetStatus(TEXT("全部恢復顯示"));
		Changed();
		return;
	}
	if (Game->Selection.IsEmpty()) { SetStatus(TEXT("沒有選取")); return; }
	TSet<int32> Keep;
	for (int32 Id : Game->Selection)
	{
		for (int32 P = Id; P >= 0; ) { Keep.Add(P); const FOKSceneObject* O = Game->Document->Find(P); P = O ? O->Parent : -1; }
	}
	for (const FOKSceneObject& O : Game->Document->Objects)
		for (int32 P = O.Parent; P >= 0; ) { if (Game->IsSelected(P)) { Keep.Add(O.Id); break; } const FOKSceneObject* Up = Game->Document->Find(P); P = Up ? Up->Parent : -1; }
	for (FOKSceneObject& O : Game->Document->Objects)
	{
		// Lights and the active camera keep lighting and framing the scene.
		if (Keep.Contains(O.Id) || O.Kind == EOKSceneObjectKind::Light || O.Id == Game->Document->ActiveCamera) continue;
		SoloSaved.Add(O.Id, O.bVisible);
		O.bVisible = false;
	}
	SetStatus(TEXT("只顯示所選（再按一次恢復）"));
	Changed();
}

void SOKStudioPanel::LockSelection()
{
	bool bAllLocked = true;
	for (int32 Id : Game->Selection) if (const FOKSceneObject* O = Game->Document->Find(Id)) bAllLocked &= O->bLocked;
	for (int32 Id : Game->Selection) if (FOKSceneObject* O = Game->Document->Find(Id)) O->bLocked = !bAllLocked;
	SetStatus(bAllLocked ? TEXT("解除鎖定") : TEXT("已鎖定：畫面上點不到，樹上仍可選"));
	Changed();
}

void SOKStudioPanel::DeleteSelection()
{
	for (int32 Id : Game->SelectionRoots()) Game->Document->RemoveObject(Id);
	Game->Select(-1);
}

void SOKStudioPanel::HideSelection()
{
	bool bAllShown = true;
	for (int32 Id : Game->Selection) if (const FOKSceneObject* O = Game->Document->Find(Id)) bAllShown &= O->bVisible;
	for (int32 Id : Game->Selection) if (FOKSceneObject* O = Game->Document->Find(Id)) O->bVisible = !bAllShown;
	Changed();
}

void SOKStudioPanel::ParentSelectionToPrimary()
{
	const int32 Primary = Game->SelectedId;
	int32 Moved = 0;
	for (int32 Id : Game->SelectionRoots()) if (Id != Primary && CanDropOn({ Id }, Primary)) { Game->Document->Reparent(Id, Primary); ++Moved; }
	SetStatus(FString::Printf(TEXT("%d 個物件移到主選物件底下"), Moved));
}

FString SOKStudioPanel::SaveSelectionAsScene()
{
	if (!Game.IsValid() || Game->Selection.IsEmpty()) return FString();
	UOKSceneDocument* Temp = NewObject<UOKSceneDocument>();
	FString Error;
	Temp->PasteFragment(Game->Document->ExportFragment(Game->SelectionRoots()), -1, Error);
	const FOKSceneObject* O = Game->Document->Find(Game->SelectedId);
	const FString Path = UOKStudioGame::SceneDirectory() / FPaths::MakeValidFileName((O ? O->Name : FString(TEXT("selection"))) + FDateTime::Now().ToString(TEXT("_%Y%m%d_%H%M%S"))) + TEXT(".okscene");
	return Temp->SaveToFile(Path, Error) ? Path : FString();
}

void SOKStudioPanel::LocateSelection()
{
	if (!Game.IsValid() || Game->SelectedId < 0) return;
	// Open the way to it, then bring its row into view.
	for (const FOKSceneObject* P = Game->Document->Find(Game->Document->Find(Game->SelectedId) ? Game->Document->Find(Game->SelectedId)->Parent : -1); P; P = Game->Document->Find(P->Parent)) Collapsed.Remove(P->Id);
	Search.Reset();
	KindFilter = -1;
	RefreshRows();
	for (const TSharedPtr<FRow>& R : Rows) if (R->Id == Game->SelectedId && List) List->RequestScrollIntoView(R);
}

// --- Scene files ---

FString SOKStudioPanel::KStudioFolder()
{
	FString Root;
	GConfig->GetString(TEXT("/Script/KKSideloader.KKGameRoot"), TEXT("Root"), Root, GGameIni);
	return Root.IsEmpty() ? FString() : FPaths::ConvertRelativePathToFull(Root / TEXT("UserData/Studio/scene"));
}

FString SOKStudioPanel::ScenePicture(const FString& File)
{
	if (File.EndsWith(TEXT(".png"))) return File;
	const FString Own = UOKStudioGame::ScenePictureFile(File);
	if (FPaths::FileExists(Own)) return Own;
	const FString Folder = KStudioFolder();
	if (Folder.IsEmpty()) return FString();
	const FString Name = FPaths::GetBaseFilename(File);
	const FString Card = Folder / Name + TEXT(".png");
	if (FPaths::FileExists(Card)) return Card;
	// A later import of the card is <name>_2 (U220).
	int32 Bar = INDEX_NONE;
	const FString Earlier = Name.FindLastChar(TEXT('_'), Bar) && Name.Mid(Bar + 1).IsNumeric() ? Folder / Name.Left(Bar) + TEXT(".png") : FString();
	return !Earlier.IsEmpty() && FPaths::FileExists(Earlier) ? Earlier : FString();
}

void SOKStudioPanel::ScanScenes()
{
	// Every PNG in the folder is opened to tell a scene card from any other picture (FOKSceneCard::Kind), as the card
	// reader's wall does: how long that takes decides whether it needs to say so on screen.
	const double ScanBegan = FPlatformTime::Seconds();
	ON_SCOPE_EXIT { UE_LOG(LogTemp, Verbose, TEXT("Studio scene list: %d scenes in %.2fs (%s%s)"), SceneList.Num(), FPlatformTime::Seconds() - ScanBegan, *SceneFolder, bSceneRecursive ? TEXT(", recursive") : TEXT("")); };
	if (SceneFolder.IsEmpty()) SceneFolder = UOKStudioGame::SceneDirectory();
	SceneList.Reset();
	if (bSceneRecursive)
	{
		// 包含子資料夾 (HS2Studio6): every scene under the folder, except the cards an import took out of a scene
		// ("<scene>_cards", character PNGs only).
		TArray<FString> Found;
		IFileManager::Get().FindFilesRecursive(Found, *SceneFolder, TEXT("*.png"), true, false);
		TArray<FString> More;
		IFileManager::Get().FindFilesRecursive(More, *SceneFolder, TEXT("*.okscene"), true, false);
		Found.Append(More);
		for (const FString& F : Found)
		{
			if (FPaths::GetPath(F).Contains(TEXT("_cards"))) continue;
			if (F.EndsWith(TEXT(".okscene")) || FOKSceneCard::Kind(F) != FOKSceneCard::EKind::None) SceneList.Add(F);
		}
	}
	else if (SceneFolder == UOKStudioGame::SceneDirectory()) SceneList = UOKStudioGame::SceneFiles();
	else
	{
		TArray<FString> Names;
		IFileManager::Get().FindFiles(Names, *(SceneFolder / TEXT("*.png")), true, false);
		TArray<FString> More;
		IFileManager::Get().FindFiles(More, *(SceneFolder / TEXT("*.okscene")), true, false);
		Names.Append(More);
		for (const FString& N : Names) if (N.EndsWith(TEXT(".okscene")) || FOKSceneCard::Kind(SceneFolder / N) != FOKSceneCard::EKind::None) SceneList.Add(SceneFolder / N);
	}
	if (!SceneSearch.IsEmpty()) SceneList.RemoveAll([this](const FString& F) { return !FPaths::GetBaseFilename(F).Contains(SceneSearch); });
	if (SceneSort == 1) SceneList.Sort([](const FString& A, const FString& B) { return FPaths::GetBaseFilename(A) < FPaths::GetBaseFilename(B); });
	else SceneList.Sort([](const FString& A, const FString& B) { return IFileManager::Get().GetTimeStamp(*A) > IFileManager::Get().GetTimeStamp(*B); });
}

bool SOKStudioPanel::OpenScene(const FString& Path, bool bMerge)
{
	if (!Game.IsValid() || Path.IsEmpty()) return false;
	const bool bKStudio = FOKSceneCard::Kind(Path) == FOKSceneCard::EKind::KStudio;
	if (!bMerge)
	{
		GuardUnsaved([this, Path, bKStudio] { if (bKStudio) ImportKStudio(Path); else LoadFile(Path); CloseFloat(TEXT("scenes")); });
		return true;
	}
	// 疊加: the other scene's objects join this one under new ids; the camera, map and look stay.
	FString Source = Path, Error;
	if (bKStudio)
	{
		FOKStudioImport::FReport Report;
		if (!FOKStudioImport::ImportToFile(Path, Source, Report, Error)) { SetStatus(TEXT("匯入失敗：") + Error); return false; }
	}
	UOKSceneDocument* Other = NewObject<UOKSceneDocument>();
	FString Note;
	if (!FOKSceneCard::Open(Source, Other, Error, &Note)) { SetStatus(TEXT("讀取失敗：") + Error); return false; }
	// Every scene starts with a directional 主光: the other scene's directional lights (without children) stay out when
	// this one already has one, unless the settings keep them.
	int32 Skipped = 0;
	const auto IsDirectional = [](const FOKSceneObject& O) { return O.Kind == EOKSceneObjectKind::Light && O.Light.Type == EOKSceneLightType::Directional; };
	if (!FOKStudioSettings::Get().bMergeKeepDirectional && Game->Document->Objects.ContainsByPredicate(IsDirectional))
	{
		TSet<int32> Out;
		for (const FOKSceneObject& O : Other->Objects) if (IsDirectional(O) && Other->Children(O.Id).IsEmpty()) Out.Add(O.Id);
		Skipped = Other->Objects.RemoveAll([&Out](const FOKSceneObject& O) { return Out.Contains(O.Id); });
	}
	const TArray<int32> New = Game->Document->Merge(Other->ToJson(), Error);
	if (New.IsEmpty() && !Error.IsEmpty()) { SetStatus(TEXT("疊加失敗：") + Error); return false; }
	Game->SelectMany(New, New.Num() ? New.Last() : -1);
	SetStatus(FString::Printf(TEXT("已疊加 %s：%d 個物件"), *FPaths::GetBaseFilename(Path), New.Num()) + (Skipped ? FString::Printf(TEXT("（略過對方 %d 盞方向光，設定可改）"), Skipped) : FString()));
	ReportPending = 90;
	CloseFloat(TEXT("scenes"));
	return true;
}

bool SOKStudioPanel::DeleteScene(const FString& Path)
{
	// Into the trash, not gone.
	const FString Trash = FOKStudioSettings::Directory() / TEXT("Trash") / FDateTime::Now().ToString(TEXT("%Y%m%d_%H%M%S_")) + FPaths::GetCleanFilename(Path);
	IFileManager::Get().MakeDirectory(*FPaths::GetPath(Trash), true);
	const bool bOk = IFileManager::Get().Move(*Trash, *Path, false, true);
	if (bOk && FPaths::FileExists(UOKStudioGame::ScenePictureFile(Path))) IFileManager::Get().Move(*UOKStudioGame::ScenePictureFile(Trash), *UOKStudioGame::ScenePictureFile(Path), false, true);
	// A scene card's "<name>_cards" (the cards opening it took out; made again on the next open) goes along, unless the open
	// scene still uses them. An .okscene's cards are what it refers to and stay.
	const FString CardsDir = FPaths::GetPath(Path) / FPaths::GetBaseFilename(Path) + TEXT("_cards");
	const bool bInUse = Game.IsValid() && Game->Document->Objects.ContainsByPredicate([&CardsDir](const FOKSceneObject& O)
		{ return O.Kind == EOKSceneObjectKind::Character && FPaths::IsUnderDirectory(O.Character.Card, CardsDir); });
	if (bOk && FPaths::GetExtension(Path) == TEXT("png") && IFileManager::Get().DirectoryExists(*CardsDir) && !bInUse)
		IFileManager::Get().Move(*(FPaths::GetPath(Trash) / FPaths::GetBaseFilename(Trash) + TEXT("_cards")), *CardsDir, false, true);
	SetStatus(bOk ? TEXT("已移到 ") + Trash : TEXT("無法刪除 ") + Path);
	if (bOk) { ScenePick.Reset(); ScanScenes(); DeferFloat(TEXT("scenes")); }
	return bOk;
}

bool SOKStudioPanel::RenameScene(const FString& Path, const FString& NewName)
{
	const FString Clean = FPaths::MakeValidFileName(NewName.TrimStartAndEnd());
	if (Clean.IsEmpty()) return false;
	const FString To = FPaths::GetPath(Path) / Clean + TEXT(".") + FPaths::GetExtension(Path);
	if (FPaths::FileExists(To)) { SetStatus(TEXT("已有同名檔案：") + To); return false; }
	const bool bOk = IFileManager::Get().Move(*To, *Path, false, true);
	if (bOk)
	{
		if (Game.IsValid() && Game->File == Path) Game->File = To;
		if (FPaths::FileExists(UOKStudioGame::ScenePictureFile(Path))) IFileManager::Get().Move(*UOKStudioGame::ScenePictureFile(To), *UOKStudioGame::ScenePictureFile(Path), false, true);
		// Its "<name>_cards" follows the new name (else it is left as a folder of its own), and the open scene's characters
		// that use them point there.
		const FString CardsDir = FPaths::GetPath(Path) / FPaths::GetBaseFilename(Path) + TEXT("_cards"), NewCardsDir = FPaths::GetPath(To) / Clean + TEXT("_cards");
		if (FPaths::GetExtension(Path) == TEXT("png") && IFileManager::Get().DirectoryExists(*CardsDir) && !IFileManager::Get().DirectoryExists(*NewCardsDir)
			&& IFileManager::Get().Move(*NewCardsDir, *CardsDir, false, true) && Game.IsValid() && Game->File == To)
		{
			for (FOKSceneObject& O : Game->Document->Objects)
				if (O.Kind == EOKSceneObjectKind::Character && FPaths::IsUnderDirectory(O.Character.Card, CardsDir)) O.Character.Card = NewCardsDir / O.Character.Card.RightChop(CardsDir.Len() + 1);
		}
		ScenePick = To;
		FOKStudioThumbnails::Get().Forget(Path);
		ScanScenes();
		DeferFloat(TEXT("scenes"));
	}
	SetStatus(bOk ? TEXT("已改名為 ") + Clean : TEXT("無法改名"));
	return bOk;
}

TSharedRef<SWidget> SOKStudioPanel::BuildSceneBrowser()
{
	if (SceneFolder.IsEmpty()) SceneFolder = UOKStudioGame::SceneDirectory();
	// Folders: the scene folder, the game's KStudio scenes, the backups; then the folders inside the current one.
	TSharedRef<SVerticalBox> Folders = SNew(SVerticalBox);
	auto FolderButton = [this, &Folders](const FString& Label, const FString& Folder)
	{
		if (Folder.IsEmpty()) return;
		Folders->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
			[Button(FText::FromString(Label), [this, Folder] { SceneFolder = Folder; ScenePick.Reset(); ScenePage = 0; ScanScenes(); DeferFloat(TEXT("scenes")); }, 0.f, 18.f, SceneFolder == Folder, 10.f)];
	};
	FolderButton(TEXT("場景（UserData）"), UOKStudioGame::SceneDirectory());
	FolderButton(TEXT("KStudio 場景"), KStudioFolder());
	FolderButton(TEXT("自動備份"), UOKStudioGame::BackupDirectory());
	// The scene card folders added in the settings (資源目錄), each by its folder name.
	for (const FString& Root : FOKStudioSettings::Get().SceneRoots) FolderButton(TEXT("★ ") + FPaths::GetCleanFilename(FPaths::ConvertRelativePathToFull(Root).TrimChar(TEXT('/'))), FPaths::ConvertRelativePathToFull(Root));
	TArray<FString> Subs;
	IFileManager::Get().FindFiles(Subs, *(SceneFolder / TEXT("*")), false, true);
	// "<scene>_cards" beside its scene holds the cards an import took out of it: no scenes to browse there.
	auto SceneCards = [this](const FString& S)
	{
		const FString Scene = SceneFolder / S.LeftChop(6);
		return S.EndsWith(TEXT("_cards")) && (FPaths::FileExists(Scene + TEXT(".okscene")) || FPaths::FileExists(Scene + TEXT(".png")));
	};
	for (const FString& S : Subs) if (!SceneCards(S)) FolderButton(TEXT("▸ ") + S, SceneFolder / S);
	const bool bRootFolder = FOKStudioSettings::Get().SceneRoots.ContainsByPredicate([this](const FString& R) { return FPaths::ConvertRelativePathToFull(R) == SceneFolder; });
	if (SceneFolder != UOKStudioGame::SceneDirectory() && SceneFolder != KStudioFolder() && SceneFolder != UOKStudioGame::BackupDirectory() && !bRootFolder) FolderButton(TEXT(".. 上一層"), FPaths::GetPath(SceneFolder));
	// 包含子資料夾 and 選擇資料夾 (HS2Studio6 场景卡选择): any folder, typed or pasted, Enter goes there.
	Folders->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 2.f)
		[CheckBox(TEXT("包含子資料夾"), [this] { return bSceneRecursive; }, [this](bool B) { bSceneRecursive = B; ScenePick.Reset(); ScenePage = 0; ScanScenes(); DeferFloat(TEXT("scenes")); })];
	Folders->AddSlot().AutoHeight().Padding(0.f, 2.f)
		[SNew(SBox).HeightOverride(18.f)[SNew(SEditableTextBox).Style(&TextBoxStyle()).HintText(FText::FromString(TEXT("選擇資料夾（貼上路徑按 Enter）")))
			.OnTextCommitted_Lambda([this](const FText& T, ETextCommit::Type C)
			{
				if (C != ETextCommit::OnEnter) return;
				const FString Dir = FPaths::ConvertRelativePathToFull(T.ToString().TrimStartAndEnd().TrimQuotes());
				if (Dir.IsEmpty() || !FPaths::DirectoryExists(Dir)) { SetStatus(TEXT("沒有這個資料夾：") + Dir); return; }
				SceneFolder = Dir;
				ScenePick.Reset();
				ScenePage = 0; ScanScenes();
				DeferFloat(TEXT("scenes"));
			})]];

	// Pictures of the scenes, four across.
	TSharedRef<SWrapBox> Grid = SNew(SWrapBox).UseAllottedSize(true);
	// Pages of 100 (HS2Studio6 第 N / M 页): a whole tree (包含子資料夾) can be thousands of scenes.
	constexpr int32 PerPage = 100;
	const int32 Pages = FMath::Max(1, (SceneList.Num() + PerPage - 1) / PerPage);
	ScenePage = FMath::Clamp(ScenePage, 0, Pages - 1);
	for (int32 Index = ScenePage * PerPage; Index < FMath::Min(SceneList.Num(), (ScenePage + 1) * PerPage); ++Index)
	{
		const FString& F = SceneList[Index];
		const bool bPng = F.EndsWith(TEXT(".png"));
		const FOKSceneCard::EKind K = bPng ? FOKSceneCard::Kind(F) : FOKSceneCard::EKind::Json;
		const FString KindTag = K == FOKSceneCard::EKind::KStudio ? TEXT("[KStudio] ") : (!bPng ? TEXT("[.okscene] ") : TEXT(""));
		const FString Picture = ScenePicture(F);
		Grid->AddSlot().Padding(2.f)
		[
			SNew(SBox).WidthOverride(92.f).HeightOverride(86.f)
			[
				Fill(TAttribute<bool>::CreateLambda([this, F] { return ScenePick == F; }), ListArea(),
					SNew(SButton).ButtonStyle(&FlatButton()).ContentPadding(FMargin(2.f)).ToolTipText(FText::FromString(F))
					.OnClicked_Lambda([this, F] { ScenePick = F; SceneNewName = FPaths::GetBaseFilename(F); DeferFloat(TEXT("scenes")); return FReply::Handled(); })
					[
						// A double click opens the scene (U126), as 覆蓋（開啟） does.
						SNew(SBorder).BorderImage(FStyleDefaults::GetNoBrush()).Padding(0.f)
						.OnMouseDoubleClick_Lambda([this, F](const FGeometry&, const FPointerEvent& E)
						{
							if (E.GetEffectingButton() != EKeys::LeftMouseButton) return FReply::Unhandled();
							ScenePick = F;
							OpenScene(F, false);
							return FReply::Handled();
						})
						[
						SNew(SVerticalBox)
						+ SVerticalBox::Slot().FillHeight(1.f)
						[
							SNew(SOverlay)
							+ SOverlay::Slot()[SNew(SImage).Image_Lambda([Picture] { const FSlateBrush* B = Picture.IsEmpty() ? nullptr : FOKStudioThumbnails::Get().File(Picture, 96); return B ? B : Brush(Input()); })]
							// U190: a scene saved without a picture was a grey square, as if it had not loaded yet.
							+ SOverlay::Slot().HAlign(HAlign_Center).VAlign(VAlign_Center)[!Picture.IsEmpty() ? SNullWidget::NullWidget : StaticCastSharedRef<SWidget>(OKStudioStyle::Label(FText::FromString(TEXT("無縮圖")), 9.f, TextHint()))]
						]
						+ SVerticalBox::Slot().AutoHeight()[SNew(STextBlock).Font(Font(9.f)).ColorAndOpacity(OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis).AddMetaData<FTagMetaData>(TEXT("Ellipsis")).Text(FText::FromString(KindTag + FPaths::GetBaseFilename(F)))]
						]
					])
			]
		];
	}
	// The picked scene: open it over the scene, add it to the scene, rename, delete.
	TSharedRef<SVerticalBox> Pick = SNew(SVerticalBox);
	if (!ScenePick.IsEmpty())
	{
		const FString F = ScenePick;
		Pick->AddSlot().AutoHeight()[SNew(SBox).HeightOverride(96.f)[SNew(SImage).Image_Lambda([Picture = ScenePicture(F)] { const FSlateBrush* B = Picture.IsEmpty() ? nullptr : FOKStudioThumbnails::Get().File(Picture, 256); return B ? B : Brush(Input()); })]];
		Pick->AddSlot().AutoHeight().Padding(0.f, 2.f)[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).AutoWrapText(true).Text(FText::FromString(FPaths::GetCleanFilename(F)))];
		Pick->AddSlot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(TEXT("覆蓋（開啟）")), [this, F] { OpenScene(F, false); }, 0.f, 20.f)];
		Pick->AddSlot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(TEXT("疊加到目前場景")), [this, F] { OpenScene(F, true); }, 0.f, 20.f)];
		Pick->AddSlot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(TEXT("取消")), [this] { ScenePick.Reset(); DeferFloat(TEXT("scenes")); }, 0.f, 20.f)];
		// U195: the game's own scenes are read here, never renamed or deleted (this would move them out of the game folder).
		const FString GameScenes = KStudioFolder();
		if (GameScenes.IsEmpty() || !FPaths::IsUnderDirectory(F, GameScenes))
		{
		Pick->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 2.f)[SNew(SBox).HeightOverride(18.f)[SNew(SEditableTextBox).Style(&TextBoxStyle()).Text(FText::FromString(SceneNewName)).OnTextChanged_Lambda([this](const FText& T) { SceneNewName = T.ToString(); })]];
		Pick->AddSlot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(TEXT("改名")), [this, F] { RenameScene(F, SceneNewName); }, 0.f, 20.f)];
		Pick->AddSlot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(TEXT("刪除（移到 Trash）")), [this, F]
		{
			Confirm(FString::Printf(TEXT("把 %s 移到 Saved/OKStudio/Trash？"), *FPaths::GetCleanFilename(F)), { { TEXT("移到 Trash"), [this, F] { DeleteScene(F); } }, { TEXT("取消"), nullptr } });
		}, 0.f, 20.f)];
		}
	}
	else
	{
		TSharedRef<STextBlock> Hint = OKStudioStyle::Label(FText::FromString(TEXT("點一個場景來預覽，再選覆蓋或疊加。")), 10.f, TextHint());
		Hint->SetAutoWrapText(true);
		Pick->AddSlot().AutoHeight()[Hint];
	}
	if (SaveAsName.IsEmpty()) SaveAsName = Game.IsValid() && !Game->File.IsEmpty() ? FPaths::GetBaseFilename(Game->File) : FDateTime::Now().ToString(TEXT("scene_%Y%m%d_%H%M%S"));
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f)[SNew(SBox).HeightOverride(20.f)[SNew(SEditableTextBox).Style(&TextBoxStyle()).HintText(FText::FromString(TEXT("場景名稱"))).Text_Lambda([this] { return FText::FromString(SaveAsName); })
				.OnTextChanged_Lambda([this](const FText& T) { SaveAsName = T.ToString(); })
				.OnTextCommitted_Lambda([this](const FText& T, ETextCommit::Type C) { SaveAsName = T.ToString(); if (C == ETextCommit::OnEnter) SaveNamed(SaveAsName); })]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f)[Button(FText::FromString(bSceneSaveMode ? TEXT("另存") : TEXT("儲存")), [this]
			{
				// An empty name (a new scene while this window stayed open) is the time now.
				if (SaveAsName.TrimStartAndEnd().IsEmpty()) SaveAsName = FDateTime::Now().ToString(TEXT("scene_%Y%m%d_%H%M%S"));
				const FString Path = UOKStudioGame::SceneDirectory() / FPaths::MakeValidFileName(SaveAsName.TrimStartAndEnd()) + TEXT(".png");
				if (FPaths::FileExists(Path) && (!Game.IsValid() || Game->File != Path))
					Confirm(TEXT("已有同名場景，要覆蓋嗎？"), { { TEXT("覆蓋"), [this] { SaveNamed(SaveAsName); } }, { TEXT("取消"), nullptr } });
				else SaveNamed(SaveAsName);
			}, 60.f, 20.f)]
			+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f, 0.f, 0.f)[SNew(SBox).WidthOverride(130.f).HeightOverride(20.f)[SNew(SEditableTextBox).Style(&TextBoxStyle()).HintText(FText::FromString(TEXT("搜尋"))).Text(FText::FromString(SceneSearch))
				.OnTextCommitted_Lambda([this](const FText& T, ETextCommit::Type) { SceneSearch = T.ToString(); ScenePage = 0; ScanScenes(); DeferFloat(TEXT("scenes")); })]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f, 0.f, 0.f)[Button(FText::FromString(SceneSort == 1 ? TEXT("依名稱") : TEXT("依時間")), [this] { SceneSort = 1 - SceneSort; ScanScenes(); DeferFloat(TEXT("scenes")); }, 56.f, 20.f)]
		]
		+ SVerticalBox::Slot().FillHeight(1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(120.f)[SNew(SScrollBox) + SScrollBox::Slot()[Folders]]]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(4.f, 0.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(2.f)[SNew(SScrollBox) + SScrollBox::Slot()[Grid]]]
			+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(140.f)[SNew(SScrollBox) + SScrollBox::Slot()[Pick]]]
		]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f, 0.f, 0.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("‹")), [this] { if (ScenePage > 0) { --ScenePage; DeferFloat(TEXT("scenes")); } }, 24.f, 18.f, false, 10.f)]
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(4.f, 0.f)[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("%d / %d 頁"), ScenePage + 1, Pages)), 9.f)]
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("›")), [this, Pages] { if (ScenePage + 1 < Pages) { ++ScenePage; DeferFloat(TEXT("scenes")); } }, 24.f, 18.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center).Padding(6.f, 0.f, 0.f, 0.f)[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("%s　%d 個場景"), *SceneFolder, SceneList.Num())), 9.f, TextHint())]
		];
}

TSharedRef<SWidget> SOKStudioPanel::BuildBackups()
{
	const TArray<FString> Files = UOKStudioGame::BackupFiles();
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	for (const FString& F : Files)
	{
		const FString Picture = FPaths::ChangeExtension(F, TEXT("png"));
		const FDateTime When = IFileManager::Get().GetTimeStamp(*F);
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(128.f).HeightOverride(72.f)[SNew(SImage).Image_Lambda([Picture] { const FSlateBrush* B = FOKStudioThumbnails::Get().File(Picture, 128); return B ? B : Brush(Input()); })]]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(6.f, 0.f).VAlign(VAlign_Center)
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString((When + (FDateTime::Now() - FDateTime::UtcNow())).ToString(TEXT("%Y-%m-%d %H:%M:%S"))), 11.f)]
				+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString(FPaths::GetCleanFilename(F)), 9.f, TextHint())]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("恢復這份")), [this, F]
					{
						GuardUnsaved([this, F]
						{
							// A backup opens as an unsaved scene: saving asks for a name, the backup stays as it is.
							if (LoadFile(F) && Game.IsValid()) { Game->File.Reset(); Game->bDirty = true; }
							CloseFloat(TEXT("backups"));
						});
					}, 90.f, 20.f)]
					+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("刪除")), [this, F, Picture]
					{
						Confirm(FString::Printf(TEXT("刪除備份 %s？"), *FPaths::GetCleanFilename(F)), { { TEXT("刪除"), [this, F, Picture]
						{
							IFileManager::Get().Delete(*F);
							if (Picture != F) IFileManager::Get().Delete(*Picture);
							SetStatus(TEXT("已刪除備份 ") + FPaths::GetCleanFilename(F));
							DeferFloat(TEXT("backups"));
						} }, { TEXT("取消"), nullptr } });
					}, 50.f, 20.f)]
				]
			]
		];
	}
	if (Files.IsEmpty()) Box->AddSlot().AutoHeight()[OKStudioStyle::Label(FText::FromString(TEXT("還沒有備份。")), 10.f, TextHint())];
	const FOKStudioSettings& S = FOKStudioSettings::Get();
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("每 %d 分鐘自動備份，保留 %d 份（設定可改）"), S.BackupMinutes, S.BackupKeep)), 10.f, TextHint())]
		]
		+ SVerticalBox::Slot().FillHeight(1.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(3.f)[SNew(SScrollBox) + SScrollBox::Slot()[Box]]]
		// HS2Studio6 场景备份与恢复: 立即备份, 刷新列表, 备份设置 (the settings' 備份 page).
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("立即備份")), [this] { RunCommand(TEXT("scene.backup")); DeferFloat(TEXT("backups")); }, 0.f, 20.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("刷新列表")), [this] { DeferFloat(TEXT("backups")); }, 0.f, 20.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("備份設定")), [this]
			{
				SettingsTab = 2;
				if (IsFloatOpen(TEXT("settings"))) DeferFloat(TEXT("settings")); else OpenFloat(TEXT("settings"));
			}, 0.f, 20.f)]
		];
}

TSharedRef<SWidget> SOKStudioPanel::BuildRecent()
{
	// HS2Studio6's scene info: how many objects of each kind, then the scenes opened or saved lately.
	int32 Counts[6] = {};
	for (const FOKSceneObject& O : Game.IsValid() ? Game->Document->Objects : TArray<FOKSceneObject>()) ++Counts[FMath::Clamp(int32(O.Kind), 0, 5)];
	int32 Keys = 0;
	if (Game.IsValid()) for (const FOKSceneTrack& T : Game->Document->Tracks) Keys += T.Keys.Num();
	const FString Stats = FString::Printf(TEXT("物件 %d：角色 %d、道具 %d、燈光 %d、相機 %d、特效 %d、資料夾 %d；時間軸 key %d"),
		Game.IsValid() ? Game->Document->Objects.Num() : 0, Counts[int32(EOKSceneObjectKind::Character)], Counts[int32(EOKSceneObjectKind::Item)], Counts[int32(EOKSceneObjectKind::Light)],
		Counts[int32(EOKSceneObjectKind::Camera)], Counts[int32(EOKSceneObjectKind::Effect)], Counts[int32(EOKSceneObjectKind::Folder)], Keys);
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	for (const FString& F : FOKStudioSettings::Get().RecentScenes)
	{
		const bool bThere = FPaths::FileExists(F);
		const FString Picture = FPaths::GetExtension(F).Equals(TEXT("png"), ESearchCase::IgnoreCase) ? F : FString();
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(64.f).HeightOverride(36.f)[SNew(SImage).Image_Lambda([Picture] { const FSlateBrush* B = Picture.IsEmpty() ? nullptr : FOKStudioThumbnails::Get().File(Picture, 64); return B ? B : Brush(Input()); })]]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(6.f, 0.f).VAlign(VAlign_Center)
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString(FPaths::GetBaseFilename(F) + (bThere ? TEXT("") : TEXT("（檔案不在了）"))), 11.f)]
				+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString(FPaths::GetPath(F)), 9.f, TextHint())]
			]
			// A scene whose file is gone comes off the list (U112: it stayed there for good).
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[bThere
				? Button(FText::FromString(TEXT("開啟")), [this, F] { if (OpenScene(F, false)) CloseFloat(TEXT("recent")); }, 50.f, 20.f, false, 10.f)
				: Button(FText::FromString(TEXT("移除")), [this, F] { FOKStudioSettings::Get().RecentScenes.Remove(F); FOKStudioSettings::Get().SaveFavorites(); DeferFloat(TEXT("recent")); }, 50.f, 20.f, false, 10.f)]
		];
	}
	if (FOKStudioSettings::Get().RecentScenes.IsEmpty()) Box->AddSlot().AutoHeight()[OKStudioStyle::Label(FText::FromString(TEXT("還沒有開啟或儲存過場景。")), 10.f, TextHint())];
	const int32 Gone = FOKStudioSettings::Get().RecentScenes.FilterByPredicate([](const FString& F) { return !FPaths::FileExists(F); }).Num();
	TSharedRef<SVerticalBox> Out = SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 4.f)[OKStudioStyle::Label(FText::FromString(Stats), 10.f)]
		+ SVerticalBox::Slot().FillHeight(1.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(3.f)[SNew(SScrollBox) + SScrollBox::Slot()[Box]]];
	if (Gone > 0)
		Out->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 0.f)[Button(FText::FromString(FString::Printf(TEXT("清除不存在的場景（%d）"), Gone)), [this]
		{
			FOKStudioSettings::Get().RecentScenes.RemoveAll([](const FString& F) { return !FPaths::FileExists(F); });
			FOKStudioSettings::Get().SaveFavorites();
			DeferFloat(TEXT("recent"));
		}, 0.f, 20.f)];
	return Out;
}

TSharedRef<SWidget> SOKStudioPanel::BuildBgm()
{
	// Studio's BGM window: pick a piece of the BGM list (the base library's converted clips), then play / stop; it
	// plays apart from the timeline and is saved with the scene (FOKSceneSound).
	using namespace OKStudioStyle;
	const FOKStudioCatalog& C = FOKStudioCatalog::Get();
	auto Sound = [this]() -> FOKSceneSound* { return Game.IsValid() && Game->Document ? &Game->Document->Sound : nullptr; };
	TSharedRef<SVerticalBox> SoundRows = SNew(SVerticalBox);
	int32 Missing = 0;
	for (const FOKStudioBgm& B : C.Bgm)
	{
		const int32 No = B.No;
		const bool bThere = !C.BgmSound(No).IsEmpty();
		Missing += bThere ? 0 : 1;
		SoundRows->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
			// A double click plays the piece (U126); a click only picks it.
			[RowButton(FText::FromString(FString::Printf(TEXT("%02d %s"), No, *B.Name)), [this, Sound, No] { if (FOKSceneSound* S = Sound()) { S->Bgm = No; Changed(); } },
				[this, Sound, No] { if (FOKSceneSound* S = Sound()) { S->Bgm = No; S->bBgmPlay = true; Changed(); } }, 18.f,
				TAttribute<bool>::CreateLambda([Sound, No] { const FOKSceneSound* S = Sound(); return S && S->Bgm == No; }), 10.f, ButtonFill(), bThere)];
	}
	const FString Note = C.Bgm.IsEmpty() ? TEXT("基礎庫沒有 BGM 清單：執行 ok-extract <遊戲> --oklib studio-sounds <基礎庫>。")
		: Missing ? FString::Printf(TEXT("%d 首尚未轉換（灰色）。"), Missing) : FString();
	TSharedRef<STextBlock> State = OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this, Sound]
	{
		const FOKSceneSound* S = Sound();
		if (!S || !Game.IsValid()) return FText();
		const FOKStudioBgm* B = FOKStudioCatalog::Get().FindBgm(S->Bgm);
		const FString Name = B ? FString::Printf(TEXT("%02d %s"), B->No, *B->Name) : FString::Printf(TEXT("%d（不在清單）"), S->Bgm);
		return FText::FromString(Name + (Game->IsBgmPlaying() ? TEXT("：播放中") : S->bBgmPlay ? TEXT("：準備中／已播完") : TEXT("：停止")));
	}), 10.f);
	State->SetAutoWrapText(true);
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[State]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("播放")), [this, Sound] { if (FOKSceneSound* S = Sound()) { S->bBgmPlay = true; Changed(); } }, 0.f, 20.f,
				TAttribute<bool>::CreateLambda([Sound] { const FOKSceneSound* S = Sound(); return S && S->bBgmPlay; }), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("停止")), [this, Sound] { if (FOKSceneSound* S = Sound()) { S->bBgmPlay = false; Changed(); } }, 0.f, 20.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[CheckBox(TEXT("循環"), [Sound] { const FOKSceneSound* S = Sound(); return S && S->bBgmRepeat; }, [this, Sound](bool B) { if (FOKSceneSound* S = Sound()) { S->bBgmRepeat = B; Changed(); } })]
		];
	if (!Note.IsEmpty())
	{
		TSharedRef<STextBlock> Hint = OKStudioStyle::Label(FText::FromString(Note), 9.f, TextHint());
		Hint->SetAutoWrapText(true);
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[Hint];
	}
	Box->AddSlot().FillHeight(1.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(3.f)[SNew(SScrollBox) + SScrollBox::Slot()[SoundRows]]];
	return Box;
}

TSharedRef<SWidget> SOKStudioPanel::BuildOutsideSound()
{
	// Studio's outside sound: an Ogg Vorbis or WAV file of UserData/audio (or beside the scene), play / stop, repeat.
	using namespace OKStudioStyle;
	auto Sound = [this]() -> FOKSceneSound* { return Game.IsValid() && Game->Document ? &Game->Document->Sound : nullptr; };
	const FString Folder = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("UserData/audio"));
	TArray<FString> Files;
	TArray<FString> Folders = { Folder };
	for (const FString& R : FOKStudioSettings::Get().AudioRoots) Folders.AddUnique(R);
	for (const FString& Dir : Folders)
		for (const TCHAR* Ext : { TEXT("*.ogg"), TEXT("*.wav") })
		{
			TArray<FString> Found;
			IFileManager::Get().FindFiles(Found, *(Dir / Ext), true, false);
			for (const FString& F : Found) Files.AddUnique(Dir / F);
		}
	// A scene's own file (an imported scene's copy beside its cards) is listed too.
	if (const FOKSceneSound* S = Sound(); S && !S->Outside.IsEmpty() && Game.IsValid() && !Game->OutsideSoundFile().IsEmpty()) Files.AddUnique(Game->OutsideSoundFile());
	Files.Sort();
	TSharedRef<SVerticalBox> SoundRows = SNew(SVerticalBox);
	for (const FString& F : Files)
		SoundRows->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
			[Button(FText::FromString(FPaths::GetCleanFilename(F)), [this, Sound, F] { if (FOKSceneSound* S = Sound()) { S->Outside = F; Changed(); } }, 0.f, 18.f,
				TAttribute<bool>::CreateLambda([this, F] { return Game.IsValid() && Game->OutsideSoundFile() == F; }), 10.f)];
	if (Files.IsEmpty())
	{
		TSharedRef<STextBlock> Hint = OKStudioStyle::Label(FText::FromString(TEXT("把 .ogg 或 .wav 放進 ") + Folder + TEXT("（或設定的資源目錄），再按「重新掃描」。")), 10.f, TextHint());
		Hint->SetAutoWrapText(true);
		SoundRows->AddSlot().AutoHeight()[Hint];
	}
	TSharedRef<STextBlock> State = OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this, Sound]
	{
		const FOKSceneSound* S = Sound();
		if (!S || !Game.IsValid()) return FText();
		const FString Name = S->Outside.IsEmpty() ? FString(TEXT("（未選檔）")) : FPaths::GetCleanFilename(S->Outside) + (Game->OutsideSoundFile().IsEmpty() ? TEXT("（找不到檔案）") : TEXT(""));
		const FString Music = Game->Document->SoundFile.IsEmpty() ? FString() : TEXT("\n時間軸音樂：") + FPaths::GetCleanFilename(Game->Document->SoundFile);
		return FText::FromString(Name + (Game->IsOutsideSoundPlaying() ? TEXT("：播放中") : S->bOutsidePlay ? TEXT("：準備中／已播完") : TEXT("：停止")) + Music);
	}), 10.f);
	State->SetAutoWrapText(true);
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[State]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("播放")), [this, Sound] { if (FOKSceneSound* S = Sound()) { S->bOutsidePlay = true; Changed(); } }, 0.f, 20.f,
				TAttribute<bool>::CreateLambda([Sound] { const FOKSceneSound* S = Sound(); return S && S->bOutsidePlay; }), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("停止")), [this, Sound] { if (FOKSceneSound* S = Sound()) { S->bOutsidePlay = false; Changed(); } }, 0.f, 20.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[CheckBox(TEXT("循環"), [Sound] { const FOKSceneSound* S = Sound(); return S && S->bOutsideRepeat; }, [this, Sound](bool B) { if (FOKSceneSound* S = Sound()) { S->bOutsideRepeat = B; Changed(); } })]
			// HS2Studio6 重新扫描: list the folders again without closing the window.
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("重新掃描")), [this] { DeferFloat(TEXT("outside")); }, 0.f, 20.f, false, 10.f)]
		]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("開啟資料夾")), [Folder] { IFileManager::Get().MakeDirectory(*Folder, true); FPlatformProcess::ExploreFolder(*Folder); }, 0.f, 20.f, false, 10.f)]
			// Played here it runs by itself; on the timeline it starts and stops with the playhead (U262).
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("配到時間軸")), [this, Sound]
			{
				FOKSceneSound* S = Sound();
				if (!S || Game->OutsideSoundFile().IsEmpty()) { SetStatus(TEXT("先在下面點一個音檔")); return; }
				S->bOutsidePlay = false;
				SetSceneMusic(Game->OutsideSoundFile(), false);
			}, 0.f, 20.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("移除配樂")), [this] { SetSceneMusic(FString(), false); }, 0.f, 20.f, false, 10.f)]
		]
		+ SVerticalBox::Slot().FillHeight(1.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(3.f)[SNew(SScrollBox) + SScrollBox::Slot()[SoundRows]]];
}

TSharedRef<SWidget> SOKStudioPanel::BuildVoice()
{
	// Studio's voice window: personality → category → voice (a click adds it to the selected character's list), and
	// the list with play / stop, repeat, remove, move up / down and clear. The character says it with its mouth moving.
	using namespace OKStudioStyle;
	const FOKStudioCatalog& C = FOKStudioCatalog::Get();
	const int32 Id = Game.IsValid() ? Game->SelectedId : -1;
	auto Char = [this, Id]() -> FOKSceneCharacter*
	{
		FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
		return O && O->Kind == EOKSceneObjectKind::Character ? &O->Character : nullptr;
	};
	const FOKSceneObject* Selected = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
	if (!Char())
		return OKStudioStyle::Label(FText::FromString(TEXT("先選擇一個角色。")), 10.f, TextHint());
	if (C.Voices.IsEmpty())
	{
		TSharedRef<STextBlock> Hint = OKStudioStyle::Label(FText::FromString(TEXT("基礎庫沒有語音清單：執行 ok-extract <遊戲> --oklib studio-voices <基礎庫>。")), 10.f, TextHint());
		Hint->SetAutoWrapText(true);
		return Hint;
	}
	auto Column = [](const TSharedRef<SVerticalBox>& Rows) -> TSharedRef<SWidget> { return SNew(SBorder).BorderImage(Brush(ListArea())).Padding(3.f)[SNew(SScrollBox) + SScrollBox::Slot()[Rows]]; };
	// Long lines (voice texts) end in an ellipsis, the whole line in the tooltip.
	auto Row = [](TAttribute<FText> Text, TFunction<void()> Click, TAttribute<bool> bOn, bool bEnabled = true) -> TSharedRef<SWidget>
	{
		return SNew(SBox).HeightOverride(18.f).ToolTipText(Text)
		[
			Fill(bOn, ButtonFill(),
				SNew(SButton).ButtonStyle(&FlatButton()).IsEnabled(bEnabled).HAlign(HAlign_Left).VAlign(VAlign_Center).ContentPadding(FMargin(3.f, 0.f))
				.OnClicked_Lambda([Click] { if (Click) Click(); return FReply::Handled(); })
				[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis).AddMetaData<FTagMetaData>(TEXT("Ellipsis")).Text(Text)])
		];
	};
	TSharedRef<SVerticalBox> GroupRows = SNew(SVerticalBox), CategoryRows = SNew(SVerticalBox), VoiceRows = SNew(SVerticalBox), ListRows = SNew(SVerticalBox);
	for (const FOKStudioCatalogGroup& G : C.VoiceGroups)
	{
		const int32 No = G.Id;
		GroupRows->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Row(FText::FromString(G.Name), [this, No] { VoiceGroupPick = No; VoiceCategoryPick = 0; }, VoiceGroupPick == No)];
	}
	for (const FOKStudioCatalogGroup& G : C.VoiceCategories)
	{
		if (G.Group != VoiceGroupPick) continue;
		const int32 No = G.Id;
		CategoryRows->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Row(FText::FromString(G.Name), [this, No] { VoiceCategoryPick = No; }, VoiceCategoryPick == No)];
	}
	int32 Missing = 0;
	for (const FOKStudioVoice& V : C.Voices)
	{
		if (V.Group != VoiceGroupPick || V.Category != VoiceCategoryPick) continue;
		const bool bThere = !C.VoiceSound(V.Group, V.Category, V.No).IsEmpty();
		Missing += bThere ? 0 : 1;
		const FOKSceneVoice Entry{ V.Group, V.Category, V.No };
		VoiceRows->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
			[Row(FText::FromString(FString::Printf(TEXT("%d %s"), V.No, *V.Name)), [this, Char, Entry] { if (FOKSceneCharacter* Ch = Char()) { Ch->Voices.Add(Entry); VoiceListPick = Ch->Voices.Num() - 1; Changed(); } }, false, bThere)];
	}
	const TArray<FOKSceneVoice>& VoiceList = Char()->Voices;
	for (int32 I = 0; I < VoiceList.Num(); ++I)
	{
		const FOKStudioVoice* V = C.FindVoice(VoiceList[I].Group, VoiceList[I].Category, VoiceList[I].No);
		const FString Name = V ? V->Name : FString::Printf(TEXT("（不在清單 %d/%d/%d）"), VoiceList[I].Group, VoiceList[I].Category, VoiceList[I].No);
		ListRows->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
			[Row(TAttribute<FText>::CreateLambda([this, Id, I, Name] { return FText::FromString(FString::Printf(TEXT("%s%d. %s"), Game.IsValid() && Game->VoicePlayingIndex(Id) == I ? TEXT("▶ ") : TEXT(""), I + 1, *Name)); }),
				[this, I] { VoiceListPick = I; }, VoiceListPick == I, V && !C.VoiceSound(V->Group, V->Category, V->No).IsEmpty())];
	}
	if (VoiceList.IsEmpty())
	{
		TSharedRef<STextBlock> Hint = OKStudioStyle::Label(FText::FromString(TEXT("點左邊的語音加入清單。")), 10.f, TextHint());
		Hint->SetAutoWrapText(true);
		ListRows->AddSlot().AutoHeight()[Hint];
	}
	// The list's edits keep the picked entry on the same voice.
	auto Edit = [this, Char](TFunction<void(TArray<FOKSceneVoice>&, int32&)> Do) { if (FOKSceneCharacter* Ch = Char()) { Do(Ch->Voices, VoiceListPick); Ch->VoiceStart = FMath::Clamp(Ch->VoiceStart, 0, FMath::Max(Ch->Voices.Num() - 1, 0)); Changed(); } };
	static const TCHAR* RepeatNames[] = { TEXT("播完停止"), TEXT("全部循環"), TEXT("單句循環") };
	TSharedRef<STextBlock> State = OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this, Id, Char]
	{
		const FOKSceneCharacter* Ch = Char();
		if (!Ch || !Game.IsValid()) return FText();
		const int32 Now = Game->VoicePlayingIndex(Id);
		return FText::FromString(FString::Printf(TEXT("%d 句：%s"), Ch->Voices.Num(), Now >= 0 ? *FString::Printf(TEXT("說第 %d 句"), Now + 1) : Ch->bVoicePlay ? TEXT("準備中／已播完") : TEXT("停止")));
	}), 10.f);
	State->SetAutoWrapText(true);
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[OKStudioStyle::Label(FText::FromString(TEXT("目前角色：") + (Selected ? Selected->Name : FString())), 10.f)]
		+ SVerticalBox::Slot().FillHeight(1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.8f).Padding(0.f, 0.f, 2.f, 0.f)[Column(GroupRows)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Column(CategoryRows)]
			+ SHorizontalBox::Slot().FillWidth(1.4f).Padding(0.f, 0.f, 4.f, 0.f)[Column(VoiceRows)]
			+ SHorizontalBox::Slot().FillWidth(1.4f)
			[
				SNew(SVerticalBox)
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)[State]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
				[
					SNew(SHorizontalBox)
					// 播放 starts from the picked entry (or the first).
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("播放")), [this, Char] { if (FOKSceneCharacter* Ch = Char(); Ch && Ch->Voices.Num()) { Ch->VoiceStart = Ch->Voices.IsValidIndex(VoiceListPick) ? VoiceListPick : 0; Ch->bVoicePlay = true; Changed(); } }, 0.f, 20.f,
						TAttribute<bool>::CreateLambda([Char] { const FOKSceneCharacter* Ch = Char(); return Ch && Ch->bVoicePlay; }), 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("停止")), [this, Char] { if (FOKSceneCharacter* Ch = Char()) { Ch->bVoicePlay = false; Changed(); } }, 0.f, 20.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.2f)[Button(TAttribute<FText>::CreateLambda([Char] { const FOKSceneCharacter* Ch = Char(); return FText::FromString(RepeatNames[Ch ? FMath::Clamp(Ch->VoiceRepeat, 0, 2) : 1]); }),
						[this, Char] { if (FOKSceneCharacter* Ch = Char()) { Ch->VoiceRepeat = (FMath::Clamp(Ch->VoiceRepeat, 0, 2) + 1) % 3; Changed(); } }, 0.f, 20.f, false, 10.f)]
				]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("移除")), [Edit] { Edit([](TArray<FOKSceneVoice>& L, int32& P) { if (L.IsValidIndex(P)) { L.RemoveAt(P); P = FMath::Min(P, L.Num() - 1); } }); }, 0.f, 20.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("上移")), [Edit] { Edit([](TArray<FOKSceneVoice>& L, int32& P) { if (P > 0 && L.IsValidIndex(P)) { L.Swap(P, P - 1); --P; } }); }, 0.f, 20.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("下移")), [Edit] { Edit([](TArray<FOKSceneVoice>& L, int32& P) { if (P >= 0 && P + 1 < L.Num()) { L.Swap(P, P + 1); ++P; } }); }, 0.f, 20.f, false, 10.f)]
					+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("清空")), [Edit] { Edit([](TArray<FOKSceneVoice>& L, int32& P) { L.Reset(); P = -1; }); }, 0.f, 20.f, false, 10.f)]
				]
				+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
				[Button(FText::FromString(TEXT("放上時間軸（播放頭）")), [this] { RunCommand(TEXT("voice.clip.add")); }, 0.f, 20.f, false, 10.f)]
				+ SVerticalBox::Slot().FillHeight(1.f)[Column(ListRows)]
			]
		];
	if (Missing)
	{
		TSharedRef<STextBlock> Hint = OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("這個分類有 %d 句尚未轉換（灰色）。"), Missing)), 9.f, TextHint());
		Hint->SetAutoWrapText(true);
		Box->AddSlot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)[Hint];
	}
	return Box;
}

TSharedRef<SWidget> SOKStudioPanel::BuildMaterialEditor()
{
	// HS2Studio6's Material Editor: the selected item's renderers, the material of the one picked, and that material's
	// shader properties (filtered by name). A change is a material edit of the item, saved with the scene; 預設 drops it.
	// U277: characters too (their edits apply in place: colours, numbers, texture scale / offset, showing a renderer; not
	// textures or shaders, which only an item's rebuild takes), and outside models with their own page.
	FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Game->SelectedId) : nullptr;
	MaterialPropertiesShown = 0;
	MaterialNameShown.Reset();
	if (O && O->Kind == EOKSceneObjectKind::Model) return BuildModelMaterialEditor(O->Id);
	const bool bLive = O && O->Kind == EOKSceneObjectKind::Character;
	AKKPreviewActor* Shown = O && (O->Kind == EOKSceneObjectKind::Item || bLive) && Game->SceneActor ? Game->SceneActor->PreviewOf(O->Id) : nullptr;
	const int32 Parts = Shown ? Shown->Session.PartCount() : 0;
	if (Parts <= 0) return OKStudioStyle::Label(FText::FromString(TEXT("選取一個已載入的道具、角色或外部模型，這裡會列出它的模型、材質與屬性。")), 10.f, TextHint());
	MaterialPart = FMath::Clamp(MaterialPart, 0, Parts - 1);
	const int32 ItemId = O->Id;
	auto Column = [this](const FString& Title, const TSharedRef<SWidget>& Body)
	{
		return SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)[OKStudioStyle::Label(FText::FromString(Title), 10.f, TextHint())]
			+ SVerticalBox::Slot().FillHeight(1.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(2.f)[SNew(SScrollBox) + SScrollBox::Slot()[Body]]];
	};
	TSharedRef<SVerticalBox> Models = SNew(SVerticalBox);
	for (int32 I = 0; I < Parts; ++I)
	{
		OkMeshView Mesh{};
		const FString Name = Shown->Session.PartAt(I, Mesh) && Mesh.name && *Mesh.name ? FString(UTF8_TO_TCHAR(Mesh.name)) : FString::Printf(TEXT("部件 %d"), I);
		Models->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Button(FText::FromString(Name), [this, I] { MaterialPart = I; RebuildFloat(TEXT("material")); }, 0.f, 18.f, MaterialPart == I, 10.f)];
	}
	// The picked renderer's source material (name, shader, values), as the card's bundle has it.
	FString Material, Shader;
	TArray<TPair<FString, FLinearColor>> Colors;
	TArray<TPair<FString, float>> Numbers, Hidden;
	TArray<TPair<FString, FString>> Textures;
	TSharedPtr<FJsonObject> Root;
	const TSharedPtr<FJsonObject>* M = nullptr;
	if (FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Shown->Session.MaterialMetadataJson(MaterialPart)), Root) && Root && Root->TryGetObjectField(TEXT("material"), M) && M && *M)
	{
		(*M)->TryGetStringField(TEXT("name"), Material);
		(*M)->TryGetStringField(TEXT("shader"), Shader);
		const TSharedPtr<FJsonObject>* Map = nullptr;
		if ((*M)->TryGetObjectField(TEXT("colors"), Map) && Map && *Map)
			for (const auto& P : (*Map)->Values)
			{
				const TArray<TSharedPtr<FJsonValue>>* A = nullptr;
				if (P.Value->TryGetArray(A) && A->Num() >= 4) Colors.Add({ FString(*P.Key), FLinearColor((*A)[0]->AsNumber(), (*A)[1]->AsNumber(), (*A)[2]->AsNumber(), (*A)[3]->AsNumber()) });
			}
		if ((*M)->TryGetObjectField(TEXT("floats"), Map) && Map && *Map)
			for (const auto& P : (*Map)->Values) (FString(*P.Key).StartsWith(TEXT("_OK")) ? Hidden : Numbers).Add({ FString(*P.Key), float(P.Value->AsNumber()) });
		const TArray<TSharedPtr<FJsonValue>>* Slots = nullptr;
		if ((*M)->TryGetArrayField(TEXT("tex_slots"), Slots))
			for (const TSharedPtr<FJsonValue>& S : *Slots)
			{
				const TArray<TSharedPtr<FJsonValue>>* Pair = nullptr;
				if (S->TryGetArray(Pair) && Pair->Num() >= 2) Textures.Add({ (*Pair)[0]->AsString(), (*Pair)[1]->AsString() });
			}
	}
	MaterialNameShown = Material;
	MaterialPropertiesShown = Colors.Num() + Numbers.Num() + Textures.Num();
	Colors.Sort([](const auto& A, const auto& B) { return A.Key < B.Key; });
	Numbers.Sort([](const auto& A, const auto& B) { return A.Key < B.Key; });
	Hidden.Sort([](const auto& A, const auto& B) { return A.Key < B.Key; });
	TSharedRef<SVerticalBox> Materials = SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight()[Button(FText::FromString(Material.IsEmpty() ? TEXT("（無名材質）") : Material), [] {}, 0.f, 18.f, true, 10.f)]
		+ SVerticalBox::Slot().AutoHeight().Padding(2.f)[SNew(STextBlock).Font(Font(9.f)).ColorAndOpacity(TextHint()).AutoWrapText(true).Text(FText::FromString(Shader))];
	// One edit of the item (kind, material or renderer, property), or null; Put adds it when missing.
	auto FindEdit = [this, ItemId](EOKSceneMaterialEditKind Kind, const FString& Target, const FString& Property) -> FOKSceneMaterialEdit*
	{
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
		if (!X) return nullptr;
		return MaterialEditsOf(*X).FindByPredicate([&](const FOKSceneMaterialEdit& E) { return E.Kind == Kind && E.Material == Target && (Property.IsEmpty() || E.Property == Property || TEXT("_") + E.Property == Property); });
	};
	auto Put = [this, ItemId, FindEdit](EOKSceneMaterialEditKind Kind, const FString& Target, const FString& Property) -> FOKSceneMaterialEdit*
	{
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
		if (!X) return nullptr;
		FOKSceneMaterialEdit* E = FindEdit(Kind, Target, Property);
		if (!E) { E = &MaterialEditsOf(*X).AddDefaulted_GetRef(); E->Kind = Kind; E->Material = Target; E->Property = Property; }
		return E;
	};
	auto Drop = [this, ItemId](EOKSceneMaterialEditKind Kind, const FString& Target, const FString& Property)
	{
		if (FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr)
			MaterialEditsOf(*X).RemoveAll([&](const FOKSceneMaterialEdit& E) { return E.Kind == Kind && E.Material == Target && (E.Property == Property || TEXT("_") + E.Property == Property); });
	};
	// The picked renderer (HS2Studio6 Renderer 頁): shown or not, and how it casts shadows (Unity ShadowCastingMode).
	OkMeshView PickedMesh{};
	const FString Renderer = Shown->Session.PartAt(MaterialPart, PickedMesh) && PickedMesh.name ? FString(UTF8_TO_TCHAR(PickedMesh.name)) : FString();
	if (!Renderer.IsEmpty())
	{
		static const TCHAR* ShadowNames[] = { TEXT("不投影"), TEXT("投影"), TEXT("雙面投影"), TEXT("只有影子") };
		auto RendererValue = [FindEdit, Renderer](const TCHAR* Property, float Default) { const FOKSceneMaterialEdit* E = FindEdit(EOKSceneMaterialEditKind::Renderer, Renderer, Property); return E ? E->Value.R : Default; };
		auto SetRenderer = [this, Put, Drop, Renderer](const TCHAR* Property, float Value, float Default)
		{
			if (FMath::IsNearlyEqual(Value, Default)) Drop(EOKSceneMaterialEditKind::Renderer, Renderer, Property);
			else if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Renderer, Renderer, Property)) E->Value = FLinearColor(Value, 0.f, 0.f, 0.f);
			Changed();
		};
		Materials->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("Renderer")), 10.f, TextHint())];
		Materials->AddSlot().AutoHeight()[CheckBox(TEXT("顯示"), [RendererValue] { return RendererValue(TEXT("Enabled"), 1.f) > 0.5f; }, [SetRenderer](bool B) { SetRenderer(TEXT("Enabled"), B ? 1.f : 0.f, 1.f); })];
		if (!bLive) Materials->AddSlot().AutoHeight().Padding(0.f, 1.f)[Button(TAttribute<FText>::CreateLambda([RendererValue] { return FText::FromString(FString(TEXT("陰影：")) + ShadowNames[FMath::Clamp(FMath::RoundToInt(RendererValue(TEXT("ShadowCastingMode"), 1.f)), 0, 3)]); }),
			[RendererValue, SetRenderer] { SetRenderer(TEXT("ShadowCastingMode"), float((FMath::Clamp(FMath::RoundToInt(RendererValue(TEXT("ShadowCastingMode"), 1.f)), 0, 3) + 1) % 4), 1.f); }, 0.f, 18.f, false, 10.f)];
		if (!bLive) Materials->AddSlot().AutoHeight()[CheckBox(TEXT("接收陰影"), [RendererValue] { return RendererValue(TEXT("ReceiveShadows"), 1.f) > 0.5f; }, [SetRenderer](bool B) { SetRenderer(TEXT("ReceiveShadows"), B ? 1.f : 0.f, 1.f); })];
	}
	// The material's shader and render queue (Material Editor 换 shader): the item is built again with them.
	if (!bLive)
	{
		auto ShaderEdit = [FindEdit, Material] { return FindEdit(EOKSceneMaterialEditKind::Shader, Material, FString()); };
		Materials->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("Shader（Enter 套用）")), 10.f, TextHint())];
		auto SetShader = [this, Put, Drop, Material, Shader, ShaderEdit](const FString& V)
		{
			const FString Name = V.TrimStartAndEnd();
			const FOKSceneMaterialEdit* Old = ShaderEdit();
			const float Queue = Old ? Old->Value.R : -1.f;
			if (Name.IsEmpty() || (Name == Shader && Queue < 0.f)) Drop(EOKSceneMaterialEditKind::Shader, Material, FString());
			else if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Shader, Material, FString())) { E->Text = Name; E->Value = FLinearColor(Queue, 0.f, 0.f, 0.f); }
			Changed();
		};
		Materials->AddSlot().AutoHeight()[SNew(SBox).HeightOverride(18.f)[TextBox([ShaderEdit, Shader] { const FOKSceneMaterialEdit* E = ShaderEdit(); return E ? E->Text : Shader; }, SetShader, Shader)]];
		// The shaders a material can switch to (okmodel_view::shader_supported), picked instead of typed; 原本 drops the edit.
		ShaderOptions.Reset();
		for (int32 I = 0; I <= UE_ARRAY_COUNT(GOKSwitchableShaders); ++I) ShaderOptions.Add(MakeShared<int32>(I));
		Materials->AddSlot().AutoHeight().Padding(0.f, 1.f, 0.f, 0.f)[SNew(SBox).HeightOverride(18.f)[Combo(&ShaderOptions,
			// Shown without the "Shader Forge/" folder, so the open list stays inside the window.
			[](int32 I) { return I == 0 ? FString(TEXT("（原本的 shader）")) : I > 0 && I <= UE_ARRAY_COUNT(GOKSwitchableShaders) ? FString(GOKSwitchableShaders[I - 1]).Replace(TEXT("Shader Forge/"), TEXT("")) : FString(TEXT("（上面輸入的 shader）")); },
			[ShaderEdit] { const FOKSceneMaterialEdit* E = ShaderEdit(); if (!E || E->Text.IsEmpty()) return 0; for (int32 I = 0; I < UE_ARRAY_COUNT(GOKSwitchableShaders); ++I) if (E->Text.Equals(GOKSwitchableShaders[I], ESearchCase::IgnoreCase)) return I + 1; return -1; },
			[SetShader](int32 I) { SetShader(I == 0 ? FString() : FString(GOKSwitchableShaders[I - 1])); })]];
		Materials->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.5f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("Render Queue")), 9.f)]
			+ SHorizontalBox::Slot().FillWidth(0.5f)[SNew(SBox).HeightOverride(18.f)[Spin([ShaderEdit] { const FOKSceneMaterialEdit* E = ShaderEdit(); return E ? E->Value.R : -1.f; },
				[this, Put, Material, Shader, ShaderEdit](float V)
				{
					// -1 keeps the material's own queue; a queue alone keeps the shader.
					const FOKSceneMaterialEdit* Old = ShaderEdit();
					const FString Name = Old && !Old->Text.IsEmpty() ? Old->Text : Shader;
					if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Shader, Material, FString())) { E->Text = Name; E->Value = FLinearColor(FMath::RoundToFloat(FMath::Clamp(V, -1.f, 5000.f)), 0.f, 0.f, 0.f); }
					Changed();
				}, -1.f, 5000.f, 1.f)]]
		];
	}
	// Copy / paste a material's edits (onto the material picked then, of this or another item) and the item's reset.
	Materials->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("複製改動")), [this, ItemId, Material]
		{
			FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
			if (!X) return;
			MaterialClipboard = MaterialEditsOf(*X).FilterByPredicate([&](const FOKSceneMaterialEdit& E) { return E.Material == Material && E.Kind != EOKSceneMaterialEditKind::Renderer; });
			SetStatus(FString::Printf(TEXT("複製了 %d 筆材質改動"), MaterialClipboard.Num()));
		}, 0.f, 18.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("貼上改動")), [this, ItemId, Material]
		{
			FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
			if (!X || MaterialClipboard.IsEmpty()) return;
			MaterialEditsOf(*X).RemoveAll([&](const FOKSceneMaterialEdit& E) { return E.Material == Material && E.Kind != EOKSceneMaterialEditKind::Renderer; });
			for (FOKSceneMaterialEdit E : MaterialClipboard) { E.Material = Material; MaterialEditsOf(*X).Add(E); }
			Changed();
			RebuildFloat(TEXT("material"));
			SetStatus(FString::Printf(TEXT("貼上 %d 筆材質改動"), MaterialClipboard.Num()));
		}, 0.f, 18.f, false, 10.f)]
	];
	Materials->AddSlot().AutoHeight().Padding(0.f, 1.f)[Button(FText::FromString(bLive ? TEXT("全部重置") : TEXT("道具全部重置")), [this, ItemId]
	{
		if (FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr) { MaterialEditsOf(*X).Reset(); Changed(); RebuildFloat(TEXT("material")); }
	}, 0.f, 18.f, false, 10.f)];
	// Exports (HS2Studio6 导出): the picked renderer's UV layout, the item as OBJ, every texture it shows.
	if (!bLive) Materials->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("匯出（位置在視窗下方）")), 9.f, TextHint())];
	if (!bLive) Materials->AddSlot().AutoHeight()
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("UV")), Cmd(TEXT("material.export"), TEXT("uv")), 0.f, 18.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("OBJ")), Cmd(TEXT("material.export"), TEXT("obj")), 0.f, 18.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("貼圖")), Cmd(TEXT("material.export"), TEXT("textures")), 0.f, 18.f, false, 10.f)]
	];
	// The item's edit of this material's property (empty material: every material), or null.
	auto EditOf = [this, ItemId, Material](const FString& Property) -> FOKSceneMaterialEdit*
	{
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
		if (!X) return nullptr;
		for (FOKSceneMaterialEdit& E : MaterialEditsOf(*X))
			if ((E.Kind == EOKSceneMaterialEditKind::Float || E.Kind == EOKSceneMaterialEditKind::Color) && E.Material == Material
				&& (E.Property == Property || TEXT("_") + E.Property == Property)) return &E;
		return nullptr;
	};
	auto Write = [this, ItemId, Material, EditOf](const FString& Property, EOKSceneMaterialEditKind Kind, const FLinearColor& Value)
	{
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
		if (!X) return;
		FOKSceneMaterialEdit* E = EditOf(Property);
		if (!E) { E = &MaterialEditsOf(*X).AddDefaulted_GetRef(); E->Material = Material; E->Property = Property; }
		E->Kind = Kind;
		E->Value = Value;
		Changed();
	};
	auto Reset = [this, ItemId, Material](const FString& Property)
	{
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
		if (!X) return;
		MaterialEditsOf(*X).RemoveAll([&](const FOKSceneMaterialEdit& E) { return E.Material == Material && (Property.IsEmpty() || E.Property == Property || TEXT("_") + E.Property == Property); });
		Changed();
		RebuildFloat(TEXT("material"));
	};
	auto Shows = [this](const FString& Property) { return MaterialFilter.IsEmpty() || Property.Contains(MaterialFilter); };
	TSharedRef<SVerticalBox> Properties = SNew(SVerticalBox);
	auto Line = [&Properties, this, EditOf, Reset](const FString& Property, const TSharedRef<SWidget>& Value)
	{
		Properties->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.42f).VAlign(VAlign_Center)
				// A long name (_ShadowExtendAnother) ends in an ellipsis; the whole name is its tooltip.
				[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis).AddMetaData<FTagMetaData>(TEXT("Ellipsis")).ToolTipText(FText::FromString(Property))
					.Text_Lambda([EditOf, Property] { return FText::FromString((EditOf(Property) ? TEXT("● ") : TEXT("")) + Property); })]
			+ SHorizontalBox::Slot().FillWidth(0.58f)[SNew(SBox).HeightOverride(18.f)[Value]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("預設")), [Reset, Property] { Reset(Property); }, 34.f, 18.f, false, 9.f)]
		];
	};
	for (const TPair<FString, FLinearColor>& C : Colors)
	{
		if (!Shows(C.Key)) continue;
		const FString Property = C.Key;
		const FLinearColor Source = C.Value;
		Line(Property, Swatch(FString::Printf(TEXT("mat%d:%s:%s"), ItemId, *Material, *Property), Property,
			[EditOf, Property, Source] { const FOKSceneMaterialEdit* E = EditOf(Property); return E ? E->Value : Source; },
			[Write, Property](const FLinearColor& V) { Write(Property, EOKSceneMaterialEditKind::Color, V.A < 0.f ? FLinearColor(V.R, V.G, V.B, 1.f) : V); }));
	}
	for (const TPair<FString, float>& N : Numbers)
	{
		if (!Shows(N.Key)) continue;
		const FString Property = N.Key;
		const float Source = N.Value;
		Line(Property, Spin([EditOf, Property, Source] { const FOKSceneMaterialEdit* E = EditOf(Property); return E ? E->Value.R : Source; },
			[Write, Property](float V) { Write(Property, EOKSceneMaterialEditKind::Float, FLinearColor(V, 0.f, 0.f, 0.f)); }, -100.f, 100.f, 0.01f));
	}
	// 隐藏属性: the values the importer adds for itself (renderer settings, lightmaps, map sun), shown as they are.
	if (bMaterialShowHidden && !Hidden.IsEmpty())
	{
		Properties->AddSlot().AutoHeight().Padding(0.f, 3.f, 0.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("隱藏屬性（程式內部用，唯讀）")), 9.f, TextHint())];
		for (const TPair<FString, float>& N : Hidden)
			if (Shows(N.Key))
				Properties->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().FillWidth(0.42f)[OKStudioStyle::Label(FText::FromString(N.Key), 10.f, TextHint())]
					+ SHorizontalBox::Slot().FillWidth(0.58f)[OKStudioStyle::Label(FText::FromString(FString::SanitizeFloat(N.Value)), 10.f, TextHint())]
				];
	}
	// Texture slots (HS2Studio6 纹理): load a PNG (a path, or a name under UserData/Studio/texture), clear it, back to the
	// source, export what it shows; scale and offset (_ST).
	if (!Textures.IsEmpty() && !bLive)
		Properties->AddSlot().AutoHeight().Padding(0.f, 2.f)[SNew(SBox).HeightOverride(18.f)[TextBox([this] { return MaterialTexturePath; }, [this](const FString& V) { MaterialTexturePath = V.TrimStartAndEnd().TrimQuotes(); }, TEXT("載入用的 PNG 路徑（或 UserData/Studio/texture 下的檔名）"))]];
	for (const TPair<FString, FString>& T : Textures)
	{
		if (!Shows(T.Key)) continue;
		const FString Property = T.Key;
		const FString SourceName = T.Value;
		auto TextureEdit = [FindEdit, Material, Property] { return FindEdit(EOKSceneMaterialEditKind::Texture, Material, Property); };
		Properties->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.42f)[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([TextureEdit, Property] { return FText::FromString((TextureEdit() ? TEXT("● ") : TEXT("")) + Property); }), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(0.58f)[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([TextureEdit, SourceName]
				{
					const FOKSceneMaterialEdit* E = TextureEdit();
					return FText::FromString(E ? (E->Value.A < 0.f ? TEXT("（已清空）") : TEXT("（載入的圖）")) : SourceName.IsEmpty() ? TEXT("（無貼圖）") : SourceName);
				}), 9.f, TextHint())]
		];
		auto Load = [this, Put, Material, Property]
		{
			FString Path = MaterialTexturePath;
			if (!Path.IsEmpty() && FPaths::IsRelative(Path))
			{
				const FString Under = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("UserData/Studio/texture") / Path);
				Path = FPaths::FileExists(Under) ? Under : FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / Path);
			}
			TArray<uint8> Png;
			static const uint8 Signature[8] = { 0x89, 'P', 'N', 'G', 0x0D, 0x0A, 0x1A, 0x0A };
			if (Path.IsEmpty() || !FFileHelper::LoadFileToArray(Png, *Path) || Png.Num() < 8 || FMemory::Memcmp(Png.GetData(), Signature, 8)) { SetStatus(TEXT("載入貼圖：讀不到 PNG ") + Path); return; }
			if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Texture, Material, Property)) { E->Text = FBase64::Encode(Png); E->Value = FLinearColor::White; }
			Changed();
			SetStatus(FString::Printf(TEXT("%s 換成 %s"), *Property, *FPaths::GetCleanFilename(Path)));
		};
		auto Clear = [this, Put, Material, Property]
		{
			// A 1x1 white texture stands for "none" (what Unity binds for an empty white-default slot); alpha -1 marks it.
			TArray64<uint8> Png;
			FImageUtils::PNGCompressImageArray(1, 1, TArray<FColor>{ FColor::White }, Png);
			if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Texture, Material, Property)) { E->Text = FBase64::Encode(Png.GetData(), uint32(Png.Num())); E->Value = FLinearColor(1.f, 1.f, 1.f, -1.f); }
			Changed();
		};
		auto Back = [this, Drop, Material, Property] { Drop(EOKSceneMaterialEditKind::Texture, Material, Property); Drop(EOKSceneMaterialEditKind::TextureST, Material, Property); Changed(); };
		auto Export = [this, Material, Property, TextureEdit, SourceName, ItemId]
		{
			TArray<uint8> Png;
			if (const FOKSceneMaterialEdit* E = TextureEdit()) FBase64::Decode(E->Text, Png);
			else if (const FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr)
			{
				FString Model, Prefab, Error;
				if (!SourceName.IsEmpty() && AOKSceneActor::ItemModel(X->Item, Model, Prefab, Error)) FOkModel::TexturePng(UKKCardWorkspace::LibraryRoot(), Model, SourceName, Png);
			}
			const FString Out = MaterialExportDir(ItemId) / FPaths::MakeValidFileName(Material + TEXT("_") + Property) + TEXT(".png");
			if (Png.IsEmpty() || !FFileHelper::SaveArrayToFile(Png, *Out)) { SetStatus(TEXT("匯出貼圖失敗：") + Property); return; }
			SetStatus(TEXT("匯出 ") + Out);
		};
		if (!bLive) Properties->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("載入")), Load, 0.f, 16.f, false, 9.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("清空")), Clear, 0.f, 16.f, false, 9.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("預設")), Back, 0.f, 16.f, false, 9.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("匯出")), Export, 0.f, 16.f, false, 9.f)]
		];
		// Scale X / Y and offset X / Y, from the material's own _ST when it has one.
		FLinearColor SourceST(1.f, 1.f, 0.f, 0.f);
		for (const TPair<FString, FLinearColor>& C : Colors) if (C.Key == Property + TEXT("_ST")) SourceST = C.Value;
		TSharedRef<SHorizontalBox> ST = SNew(SHorizontalBox);
		static const TCHAR* STNames[] = { TEXT("縮X"), TEXT("縮Y"), TEXT("移X"), TEXT("移Y") };
		for (int32 C = 0; C < 4; ++C)
			ST->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 2.f, 0.f)[OKStudioStyle::Label(FText::FromString(STNames[C]), 9.f, TextHint())]
				+ SHorizontalBox::Slot().FillWidth(1.f)[SNew(SBox).HeightOverride(16.f)[Spin([FindEdit, Material, Property, SourceST, C] { const FOKSceneMaterialEdit* E = FindEdit(EOKSceneMaterialEditKind::TextureST, Material, Property); return (E ? E->Value : SourceST).Component(C); },
					[this, Put, FindEdit, Material, Property, SourceST, C](float V)
					{
						const FOKSceneMaterialEdit* Old = FindEdit(EOKSceneMaterialEditKind::TextureST, Material, Property);
						FLinearColor Now = Old ? Old->Value : SourceST;
						Now.Component(C) = V;
						if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::TextureST, Material, Property)) E->Value = Now;
						Changed();
					}, -100.f, 100.f, 0.01f)]]
			];
		Properties->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[ST];
	}
	const TSharedRef<SVerticalBox> Right = SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
			[
				SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(1.f)[TextBox([this] { return MaterialFilter; }, [this](const FString& V) { MaterialFilter = V.TrimStartAndEnd(); RebuildFloat(TEXT("material")); }, TEXT("篩選屬性"))]
				+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 0.f, 0.f)[CheckBox(TEXT("隱藏屬性"), [this] { return bMaterialShowHidden; }, [this](bool B) { bMaterialShowHidden = B; RebuildFloat(TEXT("material")); })]
			]
		+ SVerticalBox::Slot().FillHeight(1.f)[Column(FString::Printf(TEXT("屬性（%d 色、%d 數值、%d 貼圖%s）"), Colors.Num(), Numbers.Num(), Textures.Num(), Hidden.IsEmpty() ? TEXT("") : *FString::Printf(TEXT("、%d 隱藏"), Hidden.Num())), Properties)];
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().FillHeight(1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.28f).Padding(0.f, 0.f, 3.f, 0.f)[Column(FString::Printf(TEXT("模型（%d）"), Parts), Models)]
			+ SHorizontalBox::Slot().FillWidth(0.22f).Padding(0.f, 0.f, 3.f, 0.f)[Column(TEXT("材質"), Materials)]
			+ SHorizontalBox::Slot().FillWidth(0.5f)[Right]
		]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("● 是改過的屬性；改動隨場景儲存。")), 9.f, TextHint())]
			+ SHorizontalBox::Slot().AutoWidth().Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("此材質全部預設")), [Reset] { Reset(FString()); }, 0.f, 20.f, false, 10.f)]
			// HS2Studio6 材质编辑器 刷新: read the item's renderers and materials again.
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("刷新")), [this] { RebuildFloat(TEXT("material")); }, 44.f, 20.f, false, 10.f)]
		]
		// HS2Studio6 导出位置: the folder UV / OBJ / texture exports go under (each item in its own folder there).
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 4.f, 0.f)[OKStudioStyle::Label(FText::FromString(TEXT("匯出位置")), 10.f, TextHint())]
			+ SHorizontalBox::Slot().FillWidth(1.f)[SNew(SBox).HeightOverride(20.f)[TextBox([] { const FString& R = FOKStudioSettings::Get().MaterialExportRoot; return R.IsEmpty() ? FPaths::ConvertRelativePathToFull(FPaths::ProjectSavedDir() / TEXT("OKStudio/MaterialExport")) : R; },
				[this](const FString& V) { RunCommand(TEXT("material.exportroot"), V); }, TEXT("匯出資料夾（Enter 套用）"))]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("預設")), Cmd(TEXT("material.exportroot"), FString()), 44.f, 20.f, false, 10.f)]
		];
}

TSharedRef<SWidget> SOKStudioPanel::BuildModelMaterialEditor(int32 Id)
{
	// U277: an outside model's materials. Each change is a live material edit of the object (material name, property),
	// saved with the scene; 預設 drops it and the file's value comes back.
	const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
	FString Error;
	const TSharedPtr<const FOKFbxModel> Model = O ? OKStudioFbx::Load(O->Model.File, Error) : nullptr;
	if (!Model) return OKStudioStyle::Label(FText::FromString(TEXT("讀不到模型檔：") + Error), 10.f, TextHint());
	const int32 Count = Model->Sections.Num();
	MaterialPart = FMath::Clamp(MaterialPart, 0, Count - 1);
	const FOKFbxSection& Section = Model->Sections[MaterialPart];
	const FString Material = Section.Material;
	MaterialNameShown = Material;
	auto Column = [this](const FString& Title, const TSharedRef<SWidget>& Body)
	{
		return SNew(SVerticalBox)
			+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)[OKStudioStyle::Label(FText::FromString(Title), 10.f, TextHint())]
			+ SVerticalBox::Slot().FillHeight(1.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(2.f)[SNew(SScrollBox) + SScrollBox::Slot()[Body]]];
	};
	TSharedRef<SVerticalBox> Materials = SNew(SVerticalBox);
	for (int32 I = 0; I < Count; ++I)
		Materials->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Button(FText::FromString(Model->Sections[I].Material), [this, I] { MaterialPart = I; RebuildFloat(TEXT("material")); }, 0.f, 18.f, MaterialPart == I, 10.f)];
	// This material's own edit; Find also shows an edit for every material (empty name, from a script or the timeline)
	// when it has none, Put always writes this material's own.
	auto FindOwn = [this, Id, Material](EOKSceneMaterialEditKind Kind, const FString& Property) -> FOKSceneMaterialEdit*
	{
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
		return X ? X->LiveMaterialEdits.FindByPredicate([&](const FOKSceneMaterialEdit& E) { return E.Kind == Kind && E.Material == Material && E.Property == Property; }) : nullptr;
	};
	auto Find = [this, Id, FindOwn](EOKSceneMaterialEditKind Kind, const FString& Property) -> FOKSceneMaterialEdit*
	{
		if (FOKSceneMaterialEdit* Own = FindOwn(Kind, Property)) return Own;
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
		return X ? X->LiveMaterialEdits.FindByPredicate([&](const FOKSceneMaterialEdit& E) { return E.Kind == Kind && E.Material.IsEmpty() && E.Property == Property; }) : nullptr;
	};
	auto Put = [this, Id, Material, FindOwn](EOKSceneMaterialEditKind Kind, const FString& Property) -> FOKSceneMaterialEdit*
	{
		FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
		if (!X) return nullptr;
		FOKSceneMaterialEdit* E = FindOwn(Kind, Property);
		if (!E) { E = &X->LiveMaterialEdits.AddDefaulted_GetRef(); E->Kind = Kind; E->Material = Material; E->Property = Property; }
		return E;
	};
	auto Drop = [this, Id, Material](const FString& Property)
	{
		if (FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr)
			X->LiveMaterialEdits.RemoveAll([&](const FOKSceneMaterialEdit& E) { return E.Material == Material && (Property.IsEmpty() || E.Property == Property); });
		Changed();
	};
	auto Source = [&Section](const FString& Property) { FLinearColor V; OKStudioFbx::SourceValue(Section, Property, V); return V; };
	TSharedRef<SVerticalBox> Properties = SNew(SVerticalBox);
	auto Line = [&Properties, Find, Drop, this](const FString& Name, const FString& Property, EOKSceneMaterialEditKind Kind, const TSharedRef<SWidget>& Value)
	{
		Properties->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.36f).VAlign(VAlign_Center)
				[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([Find, Name, Property, Kind] { return FText::FromString((Find(Kind, Property) ? TEXT("● ") : TEXT("")) + Name); }), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(0.64f)[SNew(SBox).HeightOverride(18.f)[Value]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("預設")), [Drop, Property] { Drop(Property); }, 34.f, 18.f, false, 9.f)]
		];
	};
	auto ColorLine = [&, this](const FString& Name, const FString& Property)
	{
		const FLinearColor From = Source(Property);
		Line(Name, Property, EOKSceneMaterialEditKind::Color, Swatch(FString::Printf(TEXT("model%d:%s:%s"), Id, *Material, *Property), Name,
			[Find, Property, From] { const FOKSceneMaterialEdit* E = Find(EOKSceneMaterialEditKind::Color, Property); return E ? E->Value : From; },
			[this, Put, Property](const FLinearColor& V) { if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Color, Property)) E->Value = V.A < 0.f ? FLinearColor(V.R, V.G, V.B, 1.f) : V; Changed(); }));
	};
	auto NumberLine = [&, this](const FString& Name, const FString& Property, float Min, float Max)
	{
		const float From = Source(Property).R;
		Line(Name, Property, EOKSceneMaterialEditKind::Float, Spin([Find, Property, From] { const FOKSceneMaterialEdit* E = Find(EOKSceneMaterialEditKind::Float, Property); return E ? E->Value.R : From; },
			[this, Put, Property, Min, Max](float V) { if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Float, Property)) E->Value = FLinearColor(FMath::Clamp(V, Min, Max), 0.f, 0.f, 0.f); Changed(); }, Min, Max, 0.01f));
	};
	Properties->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f)[CheckBox(TEXT("顯示"), [Find] { const FOKSceneMaterialEdit* E = Find(EOKSceneMaterialEditKind::Renderer, TEXT("Enabled")); return !E || E->Value.R > 0.5f; },
			[this, Put, Drop](bool B) { if (B) { Drop(TEXT("Enabled")); return; } if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Renderer, TEXT("Enabled"))) E->Value = FLinearColor(0.f, 0.f, 0.f, 0.f); Changed(); })]
		+ SHorizontalBox::Slot().FillWidth(1.f)[CheckBox(TEXT("雙面"), [Find] { const FOKSceneMaterialEdit* E = Find(EOKSceneMaterialEditKind::Float, TEXT("_TwoSided")); return E && E->Value.R > 0.5f; },
			[this, Put, Drop](bool B) { if (!B) { Drop(TEXT("_TwoSided")); return; } if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Float, TEXT("_TwoSided"))) E->Value = FLinearColor(1.f, 0.f, 0.f, 0.f); Changed(); })]
	];
	ColorLine(TEXT("顏色"), TEXT("_Color"));
	NumberLine(TEXT("金屬"), TEXT("_Metallic"), 0.f, 1.f);
	NumberLine(TEXT("光滑"), TEXT("_Glossiness"), 0.f, 1.f);
	ColorLine(TEXT("自發光"), TEXT("_EmissionColor"));
	// The base colour texture: a picture file (PNG / JPG / TGA / BMP; a path, or a name under UserData/Studio/texture).
	Properties->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([Find, TextureName = Section.BaseTextureName]
	{
		const FOKSceneMaterialEdit* E = Find(EOKSceneMaterialEditKind::Texture, TEXT("_MainTex"));
		return FText::FromString(FString(TEXT("貼圖：")) + (E ? (E->Value.A < 0.f ? TEXT("（已清空）") : TEXT("（載入的圖）")) : TextureName.IsEmpty() ? TEXT("（無）") : *TextureName));
	}), 10.f)];
	Properties->AddSlot().AutoHeight().Padding(0.f, 1.f)[SNew(SBox).HeightOverride(18.f)[TextBox([this] { return MaterialTexturePath; }, [this](const FString& V) { MaterialTexturePath = V.TrimStartAndEnd().TrimQuotes(); }, TEXT("貼圖檔路徑（或 UserData/Studio/texture 下的檔名）"))]];
	auto Load = [this, Put]
	{
		FString Path = MaterialTexturePath;
		if (!Path.IsEmpty() && FPaths::IsRelative(Path))
		{
			const FString Under = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("UserData/Studio/texture") / Path);
			Path = FPaths::FileExists(Under) ? Under : FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / Path);
		}
		TArray<uint8> Bytes;
		if (Path.IsEmpty() || !FFileHelper::LoadFileToArray(Bytes, *Path) || !FImageUtils::ImportBufferAsTexture2D(Bytes)) { SetStatus(TEXT("載入貼圖：讀不到圖檔 ") + Path); return; }
		if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Texture, TEXT("_MainTex"))) { E->Text = FBase64::Encode(Bytes); E->Value = FLinearColor::White; }
		Changed();
		SetStatus(TEXT("貼圖換成 ") + FPaths::GetCleanFilename(Path));
	};
	auto Clear = [this, Put] { if (FOKSceneMaterialEdit* E = Put(EOKSceneMaterialEditKind::Texture, TEXT("_MainTex"))) { E->Text.Reset(); E->Value = FLinearColor(1.f, 1.f, 1.f, -1.f); } Changed(); };
	Properties->AddSlot().AutoHeight()
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("載入")), Load, 0.f, 18.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("清空")), Clear, 0.f, 18.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("預設")), [Drop] { Drop(TEXT("_MainTex")); }, 0.f, 18.f, false, 10.f)]
	];
	MaterialPropertiesShown = 5;
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().FillHeight(1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.35f).Padding(0.f, 0.f, 3.f, 0.f)[Column(FString::Printf(TEXT("材質（%d）"), Count), Materials)]
			+ SHorizontalBox::Slot().FillWidth(0.65f)[Column(Material, Properties)]
		]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(FPaths::GetCleanFilename(O->Model.File) + TEXT("　● 是改過的屬性；改動隨場景儲存。")), 9.f, TextHint())]
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("此材質全部預設")), [Drop] { Drop(FString()); }, 0.f, 20.f, false, 10.f)]
		];
}

FString SOKStudioPanel::MaterialExportDir(int32 ItemId) const
{
	const FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(ItemId) : nullptr;
	const FString& Root = FOKStudioSettings::Get().MaterialExportRoot;
	const FString Dir = FPaths::ConvertRelativePathToFull((Root.IsEmpty() ? FPaths::ProjectSavedDir() / TEXT("OKStudio/MaterialExport") : Root)
		/ FPaths::MakeValidFileName(FString::Printf(TEXT("%d_%s"), ItemId, X ? *X->Name : TEXT(""))));
	IFileManager::Get().MakeDirectory(*Dir, true);
	return Dir;
}

bool SOKStudioPanel::ExportMaterial(const FString& What)
{
	FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Game->SelectedId) : nullptr;
	AKKPreviewActor* Shown = O && O->Kind == EOKSceneObjectKind::Item && Game->SceneActor ? Game->SceneActor->PreviewOf(O->Id) : nullptr;
	const int32 Parts = Shown ? Shown->Session.PartCount() : 0;
	if (Parts <= 0) { SetStatus(TEXT("匯出：先選取一個已載入的道具")); return false; }
	const FString Dir = MaterialExportDir(O->Id);
	auto PartName = [](const OkMeshView& M, int32 I) { return M.name && *M.name ? FPaths::MakeValidFileName(UTF8_TO_TCHAR(M.name)) : FString::Printf(TEXT("part%d"), I); };
	int32 Files = 0;
	if (What == TEXT("uv"))
	{
		// The picked renderer's triangles in UV space, black lines on white (1024 square, v up).
		OkMeshView M{};
		const int32 I = FMath::Clamp(MaterialPart, 0, Parts - 1);
		if (!Shown->Session.PartAt(I, M) || !M.uvs || !M.indices) { SetStatus(TEXT("匯出 UV：這個 renderer 沒有 UV")); return false; }
		const int32 Size = 1024;
		TArray<FColor> Pixels;
		Pixels.Init(FColor::White, Size * Size);
		auto At = [&](uint32 V) { return FIntPoint(FMath::Clamp(int32(M.uvs[V * 2] * Size), 0, Size - 1), FMath::Clamp(int32((1.f - M.uvs[V * 2 + 1]) * Size), 0, Size - 1)); };
		auto Line = [&](FIntPoint A, const FIntPoint B)
		{
			const int32 DX = FMath::Abs(B.X - A.X), DY = -FMath::Abs(B.Y - A.Y), SX = A.X < B.X ? 1 : -1, SY = A.Y < B.Y ? 1 : -1;
			for (int32 Err = DX + DY;;)
			{
				Pixels[A.Y * Size + A.X] = FColor::Black;
				if (A == B) break;
				const int32 E2 = 2 * Err;
				if (E2 >= DY) { Err += DY; A.X += SX; }
				if (E2 <= DX) { Err += DX; A.Y += SY; }
			}
		};
		for (int32 T = 0; T + 2 < M.n_idx; T += 3)
		{
			const uint32 A = M.indices[T], B = M.indices[T + 1], C = M.indices[T + 2];
			if (int32(FMath::Max3(A, B, C)) >= M.n_verts) continue;
			Line(At(A), At(B)); Line(At(B), At(C)); Line(At(C), At(A));
		}
		TArray64<uint8> Png;
		FImageUtils::PNGCompressImageArray(Size, Size, Pixels, Png);
		const FString Out = Dir / PartName(M, I) + TEXT("_uv.png");
		if (FFileHelper::SaveArrayToFile(Png, *Out)) ++Files;
	}
	else if (What == TEXT("obj"))
	{
		// Every renderer as one object (Unity's left-handed space mirrored on X, so the faces turn back).
		FString Obj = FString::Printf(TEXT("# OK Studio item %d %s\n"), O->Id, *O->Name);
		int32 Base = 1;
		for (int32 I = 0; I < Parts; ++I)
		{
			OkMeshView M{};
			if (!Shown->Session.PartAt(I, M) || !M.positions || !M.indices || M.n_verts <= 0) continue;
			Obj += FString::Printf(TEXT("o %s\n"), *PartName(M, I));
			for (int32 V = 0; V < M.n_verts; ++V) Obj += FString::Printf(TEXT("v %.6f %.6f %.6f\n"), -M.positions[V * 3], M.positions[V * 3 + 1], M.positions[V * 3 + 2]);
			if (M.uvs) for (int32 V = 0; V < M.n_verts; ++V) Obj += FString::Printf(TEXT("vt %.6f %.6f\n"), M.uvs[V * 2], M.uvs[V * 2 + 1]);
			for (int32 T = 0; T + 2 < M.n_idx; T += 3)
			{
				const int32 A = int32(M.indices[T]) + Base, B = int32(M.indices[T + 2]) + Base, C = int32(M.indices[T + 1]) + Base;
				Obj += M.uvs ? FString::Printf(TEXT("f %d/%d %d/%d %d/%d\n"), A, A, B, B, C, C) : FString::Printf(TEXT("f %d %d %d\n"), A, B, C);
			}
			Base += M.n_verts;
		}
		const FString Out = Dir / FPaths::MakeValidFileName(O->Name.IsEmpty() ? TEXT("item") : O->Name) + TEXT(".obj");
		if (FFileHelper::SaveStringToFile(Obj, *Out, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM)) ++Files;
	}
	else if (What == TEXT("textures"))
	{
		// What each renderer shows (its main texture as built) and the material's named textures from the library.
		FString Model, Prefab, Error;
		const bool bModel = AOKSceneActor::ItemModel(O->Item, Model, Prefab, Error);
		TSet<FString> Named;
		for (int32 I = 0; I < Parts; ++I)
		{
			OkMeshView M{};
			if (!Shown->Session.PartAt(I, M)) continue;
			if (M.png && M.png_len > 0 && FFileHelper::SaveArrayToFile(TArrayView<const uint8>(M.png, M.png_len), *(Dir / PartName(M, I) + TEXT("_main.png")))) ++Files;
			TSharedPtr<FJsonObject> Root;
			const TSharedPtr<FJsonObject>* Mat = nullptr;
			const TArray<TSharedPtr<FJsonValue>>* Slots = nullptr;
			if (!bModel || !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Shown->Session.MaterialMetadataJson(I)), Root) || !Root || !Root->TryGetObjectField(TEXT("material"), Mat) || !Mat || !(*Mat)->TryGetArrayField(TEXT("tex_slots"), Slots)) continue;
			for (const TSharedPtr<FJsonValue>& S : *Slots)
			{
				const TArray<TSharedPtr<FJsonValue>>* Pair = nullptr;
				if (!S->TryGetArray(Pair) || Pair->Num() < 2) continue;
				const FString Texture = (*Pair)[1]->AsString();
				TArray<uint8> Png;
				if (Texture.IsEmpty() || Named.Contains(Texture) || !FOkModel::TexturePng(UKKCardWorkspace::LibraryRoot(), Model, Texture, Png)) continue;
				Named.Add(Texture);
				if (FFileHelper::SaveArrayToFile(Png, *(Dir / FPaths::MakeValidFileName(Texture) + TEXT(".png")))) ++Files;
			}
		}
	}
	else { SetStatus(TEXT("匯出：參數是 uv、obj 或 textures")); return false; }
	SetStatus(FString::Printf(TEXT("匯出 %d 個檔案到 %s"), Files, *Dir));
	return Files > 0;
}

TSharedRef<SWidget> SOKStudioPanel::BuildAnimController()
{
	// HS2Studio6's animation controller: a window of its own for the selected character's motion, kept open when the
	// motion list closes. Everything reads the selection live, so it follows whichever character is picked.
	auto Character = [this]() -> FOKSceneObject* { FOKSceneObject* X = Obj(); return X && X->Kind == EOKSceneObjectKind::Character ? X : nullptr; };
	auto Playing = [Character]() -> const FOKStudioAnim*
	{
		const FOKSceneObject* X = Character();
		return X && X->Character.StudioAnimeNo >= 0 ? FOKStudioCatalog::Get().FindAnim(X->Character.StudioAnimeKind, X->Character.StudioAnimeGroup, X->Character.StudioAnimeCategory, X->Character.StudioAnimeNo) : nullptr;
	};
	// The next or previous converted motion of the same category (Studio's 動作變化).
	auto Step = [this, Playing](int32 Dir)
	{
		const FOKStudioCatalog& C = FOKStudioCatalog::Get();
		const FOKStudioAnim* Now = Playing();
		if (!Now) return;
		TArray<int32> Same;
		for (int32 I = 0; I < C.Anims.Num(); ++I)
			if (C.Anims[I].Kind == Now->Kind && C.Anims[I].Group == Now->Group && C.Anims[I].Category == Now->Category && !C.Anims[I].File.IsEmpty()) Same.Add(I);
		const int32 At = Same.IndexOfByPredicate([&C, Now](int32 I) { return &C.Anims[I] == Now; });
		if (At != INDEX_NONE && Same.Num() > 1) PickAnim(Same[(At + Dir + Same.Num()) % Same.Num()]);
	};
	auto Do = [this, Character](TFunction<void(FOKSceneCharacter&)> F) { if (FOKSceneObject* X = Character()) { F(X->Character); Changed(); } };
	auto Line = [](const FString& Name, const TSharedRef<SWidget>& W)
	{
		return SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.3f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(Name), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(0.7f)[SNew(SBox).HeightOverride(18.f)[W]];
	};
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 4.f)
			[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([Character, Playing]
			{
				const FOKSceneObject* X = Character();
				const FOKStudioAnim* A = Playing();
				return FText::FromString(!X ? FString(TEXT("請選取一個角色")) : FString::Printf(TEXT("%s：%s"), *X->Name, A ? *A->Name : TEXT("（沒有動作）")));
			}), 11.f)]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)
			[Line(TEXT("速度"), Spin([Character] { const FOKSceneObject* X = Character(); return X ? X->Character.Speed : 0.f; }, [Do](float V) { Do([V](FOKSceneCharacter& C) { C.Speed = FMath::Max(V, 0.f); }); }, 0.f, 4.f, 0.05f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)
			[Line(TEXT("時間 秒"), Spin([Character] { const FOKSceneObject* X = Character(); return X ? X->Character.Time : 0.f; }, [Do](float V) { Do([V](FOKSceneCharacter& C) { C.Time = FMath::Max(V, 0.f); C.Speed = 0.f; }); }, 0.f, 600.f, 0.01f))]
		// Where the motion is now (HS2Studio6 shows the playing time beside the controls); 時間 above is where it starts.
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)
			[Line(TEXT("目前"), OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this, Character]
			{
				const FOKSceneObject* X = Character();
				float Seconds = 0.f, Length = 0.f;
				if (!X || !Game.IsValid() || !Game->SceneActor || !Game->SceneActor->PlayTimeOf(X->Id, Seconds, Length)) return FText::FromString(TEXT("—"));
				return FText::FromString(Length > 0.f ? FString::Printf(TEXT("%.2f / %.2f 秒"), Seconds, Length) : FString::Printf(TEXT("%.2f 秒"), Seconds));
			}), 10.f, TextSoft()))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("◀ 變化")), [Step] { Step(-1); }, 0.f, 20.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("變化 ▶")), [Step] { Step(1); }, 0.f, 20.f, false, 10.f)]
			// Studio's 強制ループ: a motion that ends starts over.
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("強制循環")), [Do] { Do([](FOKSceneCharacter& C) { C.bForceLoop = !C.bForceLoop; }); },
				0.f, 20.f, TAttribute<bool>::CreateLambda([Character] { const FOKSceneObject* X = Character(); return X && X->Character.bForceLoop; }), 10.f)]
		]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("播放")), [this, Do]
				{ Do([this](FOKSceneCharacter& C) { if (C.Speed <= 0.f) C.Speed = AnimPausedSpeed > 0.f ? AnimPausedSpeed : 1.f; }); },
				0.f, 20.f, TAttribute<bool>::CreateLambda([Character] { const FOKSceneObject* X = Character(); return X && X->Character.Speed > 0.f; }), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("暫停")), [this, Do]
				{ Do([this](FOKSceneCharacter& C) { if (C.Speed > 0.f) { AnimPausedSpeed = C.Speed; C.Speed = 0.f; } }); }, 0.f, 20.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(TEXT("從頭")), [Do] { Do([](FOKSceneCharacter& C) { C.Time = 0.f; }); }, 0.f, 20.f, false, 10.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("停止")), [this, Do] { Do([](FOKSceneCharacter& C) { C.StudioAnimeNo = -1; }); DeferRebuild(); }, 0.f, 20.f, false, 10.f)]
		];
	// Studio's 輔助 1／2 and 動作模式 sliders: the controls the selected character's H motion blends along.
	const FOKSceneObject* Selected = Character();
	const TArray<TPair<FString, float>> Controls = Selected && Game.IsValid() && Game->SceneActor ? Game->SceneActor->BlendControlsOf(Selected->Id) : TArray<TPair<FString, float>>();
	if (!Controls.IsEmpty())
	{
		Box->AddSlot().AutoHeight().Padding(0.f, 5.f, 0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("動作參數")), 10.f, TextSoft())]
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("預設")), [Do] { Do([](FOKSceneCharacter& C) { C.AnimFloats.Reset(); }); }, 44.f, 18.f, false, 10.f)]
		];
	}
	for (const TPair<FString, float>& Control : Controls)
	{
		const FString Name = Control.Key;
		const TCHAR* Label = Name == TEXT("option1") ? TEXT("輔助 1（身長）") : Name == TEXT("option2") ? TEXT("輔助 2（胸）") : Name == TEXT("pattern") ? TEXT("動作模式") : *Name;
		Box->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			Line(Label, Spin([this, Character, Name]
				{
					const FOKSceneObject* X = Character();
					const FOKSceneAnimFloat* F = X ? X->Character.AnimFloats.FindByPredicate([&Name](const FOKSceneAnimFloat& A) { return A.Name == Name; }) : nullptr;
					if (F) return F->Value;
					// Not set by the scene: what the player has (the controller's own value).
					for (const TPair<FString, float>& P : X && Game.IsValid() && Game->SceneActor ? Game->SceneActor->BlendControlsOf(X->Id) : TArray<TPair<FString, float>>())
						if (P.Key == Name) return P.Value;
					return 0.f;
				},
				[Do, Name](float V)
				{
					Do([&Name, V](FOKSceneCharacter& C)
					{
						FOKSceneAnimFloat* F = C.AnimFloats.FindByPredicate([&Name](const FOKSceneAnimFloat& A) { return A.Name == Name; });
						if (!F) { F = &C.AnimFloats.AddDefaulted_GetRef(); F->Name = Name; }
						F->Value = FMath::Clamp(V, 0.f, 1.f);
					});
				}, 0.f, 1.f, 0.01f))
		];
	}
	return Box;
}

void SOKStudioPanel::ShowLoadReport()
{
	ReportLines = Game.IsValid() ? Game->LoadReport() : TArray<FString>();
	OpenFloat(TEXT("report"));
}

TSharedRef<SWidget> SOKStudioPanel::BuildReport()
{
	if (ReportLines.IsEmpty() && Game.IsValid()) ReportLines = Game->LoadReport();
	const TArray<FString> Lines = ReportLines;
	// Two kinds of line (U281): an object that did not build, and a character that shows without the parts its OK card
	// was converted without (LoadReport's "轉卡時缺 zipmod" lines).
	const int32 Unconverted = Lines.FilterByPredicate([](const FString& L) { return L.Contains(TEXT("轉卡時缺 zipmod")); }).Num();
	const int32 Hidden = Lines.Num() - Unconverted;
	TArray<FString> Says;
	if (Hidden > 0) Says.Add(FString::Printf(TEXT("%d 個物件沒有顯示；它們仍在場景裡（工作區名稱後標「（未顯示）」），補齊資源後重新開啟就會出現。"), Hidden));
	if (Unconverted > 0) Says.Add(FString::Printf(TEXT("%d 個角色的 OK 卡轉卡時缺 zipmod，那些部件（常是頭髮、衣服）不會顯示；先全盤找那些 zipmod，找到後重新轉卡。"), Unconverted));
	Says.Add(TEXT("點一行選取該物件。"));
	TSharedRef<STextBlock> Note = OKStudioStyle::Label(FText::FromString(FString::Join(Says, TEXT(""))), 10.f, TextSoft());
	Note->SetAutoWrapText(true);
	// U282: the zipmods to search the disk for, each once and one a line (the report lines repeat a zipmod per character
	// and carry names and counts, which a file search cannot take as is).
	TArray<FString> Zipmods;
	if (Unconverted > 0 && Game.IsValid())
	{
		const FString Project = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir());
		for (const FOKSceneObject& O : Game->Document->Objects)
		{
			if (O.Kind != EOKSceneObjectKind::Character || O.Character.Card.IsEmpty()) continue;
			const FString Card = FPaths::IsRelative(O.Character.Card) ? Project / O.Character.Card : O.Character.Card;
			int32 Other = 0;
			for (const TPair<FString, int32>& Z : OKCardAbsent::Parts(Card, Other)) Zipmods.AddUnique(Z.Key);
		}
		Zipmods.Sort();
	}
	TSharedRef<SHorizontalBox> Buttons = SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("複製問題清單")), [Lines] { FPlatformApplicationMisc::ClipboardCopy(*FString::Join(Lines, TEXT("\n"))); }, 0.f, 20.f)];
	if (!Zipmods.IsEmpty())
		Buttons->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(FString::Printf(TEXT("複製缺的 zipmod（%d）"), Zipmods.Num())), [this, Zipmods]
		{
			FPlatformApplicationMisc::ClipboardCopy(*FString::Join(Zipmods, TEXT("\n")));
			SetStatus(FString::Printf(TEXT("複製了 %d 個缺的 zipmod 檔名，一行一個"), Zipmods.Num()));
		}, 0.f, 20.f)];
	Buttons->AddSlot().FillWidth(1.f)[Button(FText::FromString(TEXT("重新整理")), [this] { ReportLines.Reset(); DeferFloat(TEXT("report")); }, 0.f, 20.f)];
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight()[Note]
		+ SVerticalBox::Slot().FillHeight(1.f).Padding(0.f, 3.f)[TextList(Lines, [this, Lines](int32 I) { const int32 Id = LineId(Lines[I]); if (Id > 0 && Game.IsValid()) Game->Select(Id); }, 220.f)]
		+ SVerticalBox::Slot().AutoHeight()[Buttons];
}

TSharedRef<SWidget> SOKStudioPanel::BuildResources()
{
	// Every character card and item model the scene needs, and what is missing (from the shown scene and the files).
	TArray<FString> Lines;
	// 只看所選 (HS2Studio6 所选角色资源检查): the selected objects only, and no map line.
	const bool bSelectedOnly = bResourcesSelectedOnly && Game.IsValid();
	auto Listed = [this, bSelectedOnly](const FOKSceneObject& O) { return !bSelectedOnly || Game->Selection.Contains(O.Id) || Game->SelectedId == O.Id; };
	if (Game.IsValid())
	{
		const FString Project = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir());
		for (const FOKSceneObject& O : Game->Document->Objects)
		{
			if (!Listed(O)) continue;
			FString Missing;
			if (O.Kind == EOKSceneObjectKind::Character)
			{
				const FString Card = FPaths::IsRelative(O.Character.Card) ? Project / O.Character.Card : O.Character.Card;
				if (O.Character.Card.IsEmpty()) Missing = TEXT("沒有指定卡片");
				else if (!FPaths::FileExists(Card)) Missing = TEXT("缺卡片 ") + O.Character.Card;
			}
			else if (O.Kind == EOKSceneObjectKind::Item)
			{
				FString Model, Prefab, Error;
				if (!AOKSceneActor::ItemModel(O.Item, Model, Prefab, Error)) Missing = FString::Printf(TEXT("缺少道具 [%d/%d/%d] %s"), O.Item.Group, O.Item.Category, O.Item.No, *Error);
			}
			else if (O.Kind == EOKSceneObjectKind::Effect && !FOKStudioCatalog::Get().FindEffect(O.Effect.Effect)) Missing = TEXT("缺特效 ") + O.Effect.Effect;
			if (const FString* E = Game->SceneActor ? Game->SceneActor->Errors.Find(O.Id) : nullptr) Missing += (Missing.IsEmpty() ? TEXT("") : TEXT("；")) + *E;
			if (!Missing.IsEmpty()) Lines.Add(FString::Printf(TEXT("#%d %s：%s"), O.Id, *O.Name, *Missing));
		}
		if (!bSelectedOnly && Game->SceneActor && !Game->SceneActor->MapError.IsEmpty()) Lines.Add(TEXT("地圖：") + Game->SceneActor->MapError);
	}
	// Each character (HS2Studio6 资源检查): its card's kind, whether it shows, and the mods an original card names (what
	// to install before 重新讀取角色). An OK card carries its own parts.
	// Its missing zipmods also count as missing resources (the list above).
	TArray<FString> Chars;
	if (Game.IsValid())
	{
		const FString Project = FPaths::ConvertRelativePathToFull(FPaths::ProjectDir());
		bool bHeading = false;
		for (const FOKSceneObject& O : Game->Document->Objects)
		{
			if (O.Kind != EOKSceneObjectKind::Character || !Listed(O)) continue;
			if (!bHeading) { Chars.Add(TEXT("── 角色 ──")); bHeading = true; }
			const FString Card = FPaths::IsRelative(O.Character.Card) ? Project / O.Character.Card : O.Character.Card;
			const bool bShown = Game->SceneActor && Game->SceneActor->PreviewOf(O.Id);
			FString Kind;
			TArray<FString> Mods;
			if (!FPaths::FileExists(Card)) Kind = TEXT("缺卡片");
			else if (!UKKCardWorkspace::PortableSourcePath(Card).IsEmpty()) Kind = TEXT("OK 卡（自帶資源）");
			else
			{
				Kind = TEXT("原作卡");
				FKKCharacterFile File;
				FString Error;
				if (UKKCardReader::LoadFromFile(Card, File, Error)) { for (const FKKResolveInfo& R : File.Resolves) if (!R.ModID.IsEmpty()) Mods.AddUnique(R.ModID); }
				else Kind += TEXT("，讀不出：") + Error;
			}
			// Which of them the open finds in no zipmod (base library, beside the card, the KKS installation): asked once per
			// card in the background, the window rebuilt when the answer is in (HS2Studio6 资源检查 lists the missing ones).
			const FOKAbsentModsCheck* Check = nullptr;
			if (!Mods.IsEmpty())
			{
				TSharedPtr<FOKAbsentModsCheck, ESPMode::ThreadSafe>& Slot = AbsentModChecks.FindOrAdd(Card);
				if (!Slot.IsValid())
				{
					Slot = MakeShared<FOKAbsentModsCheck, ESPMode::ThreadSafe>();
					Async(EAsyncExecution::ThreadPool, [Load = Slot, Card] { Load->bOk = FOkSession::AbsentCardMods(Card, Load->Absent, Load->Error); Load->bDone = true; });
					bAbsentModsWaiting = true;
				}
				if (Slot->bDone.load()) Check = Slot.Get();
			}
			FString ModsNote;
			if (!Mods.IsEmpty())
			{
				ModsNote = FString::Printf(TEXT("，卡片指名 %d 個 mod"), Mods.Num());
				if (!Check) ModsNote += TEXT("（檢查中…）");
				else if (!Check->bOk) ModsNote += TEXT("（檢查失敗：") + Check->Error + TEXT("）");
				else ModsNote += Check->Absent.IsEmpty() ? FString(TEXT("，都找得到")) : FString::Printf(TEXT("，缺 %d 個"), Check->Absent.Num());
			}
			// An OK card made on a machine without some of its zipmods: those parts were never in the card.
			int32 OtherGaps = 0;
			const TMap<FString, int32> Unconverted = Kind.StartsWith(TEXT("OK 卡")) ? OKCardAbsent::Parts(Card, OtherGaps) : TMap<FString, int32>();
			int32 UnconvertedParts = OtherGaps;
			for (const TPair<FString, int32>& Z : Unconverted) UnconvertedParts += Z.Value;
			if (UnconvertedParts > 0)
			{
				ModsNote += FString::Printf(TEXT("，轉卡時缺 %d 個 zipmod、%d 個部件不顯示"), Unconverted.Num(), UnconvertedParts);
				TArray<FString> Names;
				Unconverted.GetKeys(Names);
				Names.Sort();
				Lines.Add(FString::Printf(TEXT("#%d %s：轉卡時缺 zipmod %s（要拿到後重新轉卡）"), O.Id, *O.Name, *FString::Join(Names, TEXT("、"))));
				Chars.Add(FString::Printf(TEXT("#%d %s：%s，%s%s"), O.Id, *O.Name, *Kind, bShown ? TEXT("已顯示") : TEXT("未顯示"), *ModsNote));
				for (const FString& N : Names) Chars.Add(FString::Printf(TEXT("#%d 　　轉卡時缺少　%s（%d 個部件）"), O.Id, *N, Unconverted[N]));
				if (OtherGaps > 0) Chars.Add(FString::Printf(TEXT("#%d 　　其他缺口 %d 個"), O.Id, OtherGaps));
				continue;
			}
			Chars.Add(FString::Printf(TEXT("#%d %s：%s，%s%s"), O.Id, *O.Name, *Kind, bShown ? TEXT("已顯示") : TEXT("未顯示"), *ModsNote));
			if (Check && Check->bOk && !Check->Absent.IsEmpty()) Lines.Add(FString::Printf(TEXT("#%d %s：缺 zipmod %s"), O.Id, *O.Name, *FString::Join(Check->Absent, TEXT("、"))));
			// Missing ones first, marked; then the ones found.
			const auto Missing = [Check](const FString& M) { return Check && Check->bOk && Check->Absent.ContainsByPredicate([&M](const FString& A) { return A.Equals(M, ESearchCase::IgnoreCase); }); };
			Mods.Sort([&Missing](const FString& A, const FString& B) { const bool MA = Missing(A), MB = Missing(B); return MA != MB ? MA : A < B; });
			for (const FString& M : Mods) Chars.Add(FString::Printf(TEXT("#%d 　　%s%s"), O.Id, Missing(M) ? TEXT("缺少　") : TEXT(""), *M));
		}
	}
	const int32 Count = Lines.Num();
	if (bSelectedOnly && !Game->Document->Objects.ContainsByPredicate(Listed)) Lines.Add(TEXT("請先選取物件。"));
	else if (Lines.IsEmpty()) Lines.Add(TEXT("沒有缺少的資源。"));
	Lines.Append(Chars);
	ResourcesShown = Lines;
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight()
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("%d 項缺件（點一行選取物件）"), Count)), 10.f, TextSoft())]
			+ SHorizontalBox::Slot().AutoWidth()[CheckBox(TEXT("只看所選"), [this] { return bResourcesSelectedOnly; }, [this](bool B) { RunCommand(TEXT("resources.selected"), B ? TEXT("1") : TEXT("0")); })]
		]
		+ SVerticalBox::Slot().FillHeight(1.f).Padding(0.f, 3.f)[TextList(Lines, [this, Lines](int32 I) { const int32 Id = LineId(Lines[I]); if (Id > 0 && Game.IsValid()) { Game->Select(Id); LocateSelection(); } }, 260.f)]
		+ SVerticalBox::Slot().AutoHeight()
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("複製清單")), [Lines] { FPlatformApplicationMisc::ClipboardCopy(*FString::Join(Lines, TEXT("\n"))); }, 0.f, 20.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("重新檢查")), [this] { AbsentModChecks.Reset(); DeferFloat(TEXT("resources")); }, 0.f, 20.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("重新讀取角色")), Cmd(TEXT("scene.reloadcharacters")), 0.f, 20.f)]
			// HS2Studio6 资源检查's 资源目录: the settings page where card, sound, pose and picture folders are added.
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("資源目錄")), [this]
			{
				SettingsTab = 3;
				if (IsFloatOpen(TEXT("settings"))) DeferFloat(TEXT("settings")); else OpenFloat(TEXT("settings"));
			}, 0.f, 20.f)]
		];
}

TSharedRef<SWidget> SOKStudioPanel::BuildStories()
{
	// Galgame stories (Docs/GALGAME_DIALOGUE_PLAN.md) under UserData and Content.
	TArray<FString> Stories;
	for (const FString& Root : { FPaths::ProjectDir() / TEXT("UserData"), FPaths::ProjectContentDir() })
	{
		TArray<FString> Found;
		IFileManager::Get().FindFilesRecursive(Found, *FPaths::ConvertRelativePathToFull(Root), TEXT("*.okstory.json"), true, false);
		Stories.Append(Found);
	}
	Stories.Sort();
	TArray<FString> Names;
	for (const FString& S : Stories) Names.Add(FPaths::GetCleanFilename(S).LeftChop(13) + TEXT("　") + FPaths::GetPath(S));
	if (Stories.IsEmpty()) Names.Add(TEXT("找不到 *.okstory.json（UserData 與 Content 底下）"));
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight()[OKStudioStyle::Label(FText::FromString(TEXT("點一個故事播放（目前場景會換成故事的場景）")), 10.f, TextSoft())]
		+ SVerticalBox::Slot().FillHeight(1.f).Padding(0.f, 3.f)[TextList(Names, [this, Stories](int32 I)
		{
			if (!Stories.IsValidIndex(I) || !GEngine || !Game.IsValid()) return;
			const FString Story = Stories[I];
			GuardUnsaved([this, Story]
			{
				CloseFloat(TEXT("stories"));
				GEngine->Exec(Game->SceneActor ? Game->SceneActor->GetWorld() : nullptr, *FString::Printf(TEXT("OKStory.Play \"%s\""), *Story));
			});
		}, 300.f)];
}

// --- Screenshot ---

FString SOKStudioPanel::TakeShot()
{
	const double ShotBegan = FPlatformTime::Seconds();
	ON_SCOPE_EXIT { UE_LOG(LogTemp, Verbose, TEXT("Studio screenshot: %dx%d in %.2fs"), ShotW, ShotH, FPlatformTime::Seconds() - ShotBegan); };
	if (!Game.IsValid()) return FString();
	const FString Folder = ShotDirectory();
	IFileManager::Get().MakeDirectory(*Folder, true);
	FString ShotBase = FDateTime::Now().ToString(*ShotPattern);
	if (bShotAlpha) ShotBase += TEXT("_alpha");
	FString Path = Folder / FPaths::MakeValidFileName(ShotBase) + TEXT(".png");
	// Never over an existing picture unless asked.
	for (int32 N = 1; bShotNoOverwrite && FPaths::FileExists(Path); ++N) Path = Folder / FPaths::MakeValidFileName(ShotBase) + FString::Printf(TEXT("_%d.png"), N);
	FString Error;
	if (!bShotFrame && Game->SceneActor) Game->SceneActor->SetFrameShown(false);
	const bool bCaptured = Game->CaptureToPng(Path, ShotW, ShotH, Error, bShotAlpha);
	if (!bShotFrame && Game->SceneActor) Game->SceneActor->SetFrameShown(true);
	if (!bCaptured) { SetStatus(TEXT("截圖失敗：") + Error); return FString(); }
	SetStatus(TEXT("截圖：") + Path);
	return Path;
}

TSharedRef<SWidget> SOKStudioPanel::BuildShot()
{
	TSharedRef<SWrapBox> Presets = SNew(SWrapBox).UseAllottedSize(true);
	const FIntPoint Sizes[] = { { 1280, 720 }, { 1920, 1080 }, { 2560, 1440 }, { 3840, 2160 }, { 1080, 1920 }, { 2048, 2048 } };
	for (const FIntPoint& S : Sizes)
		Presets->AddSlot().Padding(1.f)[Button(FText::FromString(FString::Printf(TEXT("%d×%d"), S.X, S.Y)), [this, S] { ShotW = S.X; ShotH = S.Y; DeferFloat(TEXT("shot")); }, 92.f, 18.f, ShotW == S.X && ShotH == S.Y, 10.f)];
	auto Line = [](const FString& Name, const TSharedRef<SWidget>& W) { return SNew(SHorizontalBox) + SHorizontalBox::Slot().FillWidth(0.35f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(Name), 10.f)] + SHorizontalBox::Slot().FillWidth(0.65f)[SNew(SBox).HeightOverride(18.f)[W]]; };
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight()[Presets]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f)[Line(TEXT("寬"), Spin([this] { return float(ShotW); }, [this](float V) { ShotW = FMath::Clamp(FMath::RoundToInt(V), 16, 8192); }, 16.f, 8192.f, 1.f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("高"), Spin([this] { return float(ShotH); }, [this](float V) { ShotH = FMath::Clamp(FMath::RoundToInt(V), 16, 8192); }, 16.f, 8192.f, 1.f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f)[CheckBox(TEXT("透明背景（只有角色與道具）"), [this] { return bShotAlpha; }, [this](bool B) { bShotAlpha = B; })]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f)[CheckBox(TEXT("不覆蓋既有檔案"), [this] { return bShotNoOverwrite; }, [this](bool B) { bShotNoOverwrite = B; })]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f)[SNew(SHorizontalBox) + SHorizontalBox::Slot().FillWidth(1.f)[CheckBox(TEXT("含前景框"), [this] { return bShotFrame; }, [this](bool B) { bShotFrame = B; })]
			+ SHorizontalBox::Slot().AutoWidth()[HelpIcon(TEXT("含前景框"), TEXT("關掉時，拍攝的那一刻把前景框藏起來，截圖只有場景；畫面上的前景框不受影響。"))]]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f)[CheckBox(TEXT("本次目錄（這次啟動的截圖放進同一個子資料夾）"), [this] { return bShotSessionFolder; }, [this](bool B) { bShotSessionFolder = B; })]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("資料夾"), TextBox([this] { return ShotFolder; }, [this](const FString& V) { ShotFolder = V.TrimStartAndEnd().TrimQuotes(); }, TEXT("UserData/Studio/screenshot")))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("檔名樣式"), TextBox([this] { return ShotPattern; }, [this](const FString& V) { if (!V.TrimStartAndEnd().IsEmpty()) ShotPattern = V.TrimStartAndEnd(); }))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 6.f, 0.f, 2.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 3.f, 0.f)[Button(FText::FromString(TEXT("拍攝")), [this] { TakeShot(); }, 0.f, 24.f, false, 12.f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("開資料夾")), [this]
			{
				const FString Folder = ShotDirectory();
				IFileManager::Get().MakeDirectory(*Folder, true);
				FPlatformProcess::ExploreFolder(*Folder);
			}, 0.f, 24.f)]
		];
}

// --- Timeline window and export ---

TSharedRef<SWidget> SOKStudioPanel::BuildTimelineCurve()
{
	return SAssignNew(CurveView, SOKStudioTimelineCurve)
		.Game(Game)
		.GetActiveKey([this](int32& OutTrack, float& OutTime)
		{
			if (!Game.IsValid() || !Game->Document || Game->Document->TimelineTracks.IsEmpty()) return false;
			OutTrack = FMath::Clamp(ActiveInterpTrack, 0, Game->Document->TimelineTracks.Num() - 1);
			OutTime = ActiveInterpKeyTime;
			return true;
		})
		.SetActiveKey([this](int32 InTrack, float InTime)
		{
			ActiveInterpTrack = InTrack;
			ActiveInterpKeyTime = InTime;
			if (TimelineView) TimelineView->FocusedInterpTrack = InTrack;
			Changed();
		})
		.OnStatus([this](const FString& S) { SetStatus(S); });
}

void SOKStudioPanel::ShowInterpTrackMenu(int32 TrackIdx, float KeyTime, const FVector2D& At)
{
	if (!Game.IsValid() || !Game->Document || !Game->Document->TimelineTracks.IsValidIndex(TrackIdx)) return;
	ActiveInterpTrack = TrackIdx;
	if (KeyTime >= 0.f) ActiveInterpKeyTime = KeyTime;
	if (TimelineView) TimelineView->FocusedInterpTrack = TrackIdx;

	const FOKSceneTimelineTrack& Tr = Game->Document->TimelineTracks[TrackIdx];
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	Box->AddSlot().AutoHeight().Padding(2.f, 0.f, 2.f, 3.f)
		[OKStudioStyle::Label(FText::FromString(Game->Document->DescribeTimelineTrack(Tr)), 10.f, TextHint())];

	Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
		[Button(FText::FromString(TEXT("打开三次 Hermite 曲线与数值编辑器…")), [this, TrackIdx, KeyTime]
		{
			FSlateApplication::Get().DismissAllMenus();
			ActiveInterpTrack = TrackIdx;
			if (KeyTime >= 0.f) ActiveInterpKeyTime = KeyTime;
			OpenFloat(TEXT("timeline_curve"), false);
			if (CurveView) CurveView->RefreshContent();
		}, 210.f, 19.f, false, 10.f, On())];

	Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
		[Button(FText::FromString(TEXT("◆ 在当前播放头采样打帧")), [this, TrackIdx]
		{
			FSlateApplication::Get().DismissAllMenus();
			if (!Game.IsValid() || !Game->Document || !Game->Document->TimelineTracks.IsValidIndex(TrackIdx)) return;
			const float T = TimelineView ? TimelineView->Snap(Game->TimelineTime) : Game->TimelineTime;
			Game->Document->SetTimelineTrackKey(TrackIdx, T);
			ActiveInterpKeyTime = T;
			Changed();
			if (CurveView) CurveView->RefreshContent();
			SetStatus(FString::Printf(TEXT("已在 %.2f 秒为「%s」打上插值关键帧"), T, *Game->Document->DescribeTimelineTrack(Game->Document->TimelineTracks[TrackIdx])));
		}, 210.f, 18.f, false, 10.f)];

	Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
		[Button(FText::FromString(Tr.bEnabled ? TEXT("禁用此插值轨（暂停求值）") : TEXT("启用此插值轨")), [this, TrackIdx]
		{
			FSlateApplication::Get().DismissAllMenus();
			if (!Game.IsValid() || !Game->Document || !Game->Document->TimelineTracks.IsValidIndex(TrackIdx)) return;
			bool& bEn = Game->Document->TimelineTracks[TrackIdx].bEnabled;
			bEn = !bEn;
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
			SetStatus(bEn ? TEXT("已启用插值轨") : TEXT("已禁用插值轨"));
		}, 210.f, 18.f, false, 10.f)];

	Box->AddSlot().AutoHeight().Padding(2.f, 3.f, 2.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("轨道颜色标记")), 9.5f, TextHint())];
	{
		struct FColPreset { const TCHAR* Name; FLinearColor Col; };
		static const FColPreset Cols[] = {
			{ TEXT("白"), FLinearColor(0.92f, 0.94f, 0.98f, 1.f) },
			{ TEXT("青"), FLinearColor(0.28f, 0.80f, 0.95f, 1.f) },
			{ TEXT("绿"), FLinearColor(0.32f, 0.86f, 0.48f, 1.f) },
			{ TEXT("黄"), FLinearColor(0.95f, 0.82f, 0.25f, 1.f) },
			{ TEXT("橙"), FLinearColor(0.96f, 0.54f, 0.22f, 1.f) },
			{ TEXT("粉"), FLinearColor(0.95f, 0.42f, 0.68f, 1.f) },
			{ TEXT("紫"), FLinearColor(0.68f, 0.46f, 0.96f, 1.f) },
		};
		TSharedRef<SHorizontalBox> ColRow = SNew(SHorizontalBox);
		for (const FColPreset& C : Cols)
		{
			ColRow->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)
				[Button(FText::FromString(C.Name), [this, TrackIdx, Col = C.Col]
				{
					FSlateApplication::Get().DismissAllMenus();
					if (Game.IsValid() && Game->Document && Game->Document->TimelineTracks.IsValidIndex(TrackIdx))
					{
						Game->Document->TimelineTracks[TrackIdx].Color = Col;
						Changed();
					}
				}, 0.f, 17.f, false, 9.f, C.Col * 0.65f)];
		}
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)[ColRow];
	}

	Box->AddSlot().AutoHeight().Padding(2.f, 3.f, 2.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("关键帧曲线预设")), 9.5f, TextHint())];
	static const TCHAR* PresetNames[] = { TEXT("线性"), TEXT("缓入缓出"), TEXT("缓入"), TEXT("缓出"), TEXT("阶跃常值"), TEXT("过冲回弹") };
	for (int32 P = 0; P < 6; ++P)
	{
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
			[Button(FText::FromString(PresetNames[P]), [this, TrackIdx, KeyTime, P]
			{
				FSlateApplication::Get().DismissAllMenus();
				if (!Game.IsValid() || !Game->Document) return;
				if (TimelineView && TimelineView->Selected.ContainsByPredicate([](const SOKStudioTimeline::FKeyRef& R) { return R.IsInterp(); }))
				{
					TimelineView->SetCurvePresetOnSelected(P);
				}
				else if (Game->Document->TimelineTracks.IsValidIndex(TrackIdx))
				{
					FOKSceneTimelineTrack& T = Game->Document->TimelineTracks[TrackIdx];
					const float TargetT = KeyTime >= 0.f ? KeyTime : Game->TimelineTime;
					int32 Best = INDEX_NONE;
					float BestDist = 1e9f;
					for (int32 K = 0; K < T.Keyframes.Num(); ++K)
					{
						const float D = FMath::Abs(T.Keyframes[K].Time - TargetT);
						if (D < BestDist) { BestDist = D; Best = K; }
					}
					if (T.Keyframes.IsValidIndex(Best))
					{
						SOKStudioTimelineCurve::ApplyPresetToCurve(T.Keyframes[Best].Curve, P);
						Changed();
						Game->SetTimelineTime(Game->TimelineTime);
					}
				}
				if (CurveView) CurveView->RefreshContent();
			}, 210.f, 17.f, false, 9.5f)];
	}

	if (KeyTime >= 0.f)
	{
		Box->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)
			[Button(FText::FromString(TEXT("删除此插值关键帧")), [this, TrackIdx, KeyTime]
			{
				FSlateApplication::Get().DismissAllMenus();
				if (!Game.IsValid() || !Game->Document || !Game->Document->TimelineTracks.IsValidIndex(TrackIdx)) return;
				TArray<FOKSceneTimelineKeyframe>& Kfs = Game->Document->TimelineTracks[TrackIdx].Keyframes;
				Kfs.RemoveAll([KeyTime](const FOKSceneTimelineKeyframe& K) { return FMath::Abs(K.Time - KeyTime) < 1e-3f; });
				Changed();
				Game->SetTimelineTime(Game->TimelineTime);
				if (CurveView) CurveView->RefreshContent();
				SetStatus(TEXT("已删除插值关键帧"));
			}, 210.f, 18.f, false, 9.5f)];
	}

	Box->AddSlot().AutoHeight().Padding(0.f, 2.f, 0.f, 0.f)
		[Button(FText::FromString(TEXT("删除整条插值轨")), [this, TrackIdx]
		{
			FSlateApplication::Get().DismissAllMenus();
			if (!Game.IsValid() || !Game->Document || !Game->Document->TimelineTracks.IsValidIndex(TrackIdx)) return;
			const FString Desc = Game->Document->DescribeTimelineTrack(Game->Document->TimelineTracks[TrackIdx]);
			Game->Document->TimelineTracks.RemoveAt(TrackIdx);
			ActiveInterpTrack = FMath::Clamp(ActiveInterpTrack, 0, FMath::Max(0, Game->Document->TimelineTracks.Num() - 1));
			if (TimelineView) TimelineView->FocusedInterpTrack = Game->Document->TimelineTracks.IsValidIndex(ActiveInterpTrack) ? ActiveInterpTrack : -1;
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
			if (CurveView) CurveView->RefreshContent();
			SetStatus(TEXT("已删除插值轨：") + Desc);
		}, 210.f, 18.f, false, 9.5f)];

	FSlateApplication::Get().PushMenu(AsShared(), FWidgetPath(), MenuScaled(SNew(SBorder).BorderImage(Brush(Panel())).Padding(5.f)[Box]), At, FPopupTransitionEffect(FPopupTransitionEffect::ContextMenu));
}

void SOKStudioPanel::ShowAddInterpolableMenu(const FVector2D& At)
{
	if (!Game.IsValid() || !Game->Document) return;
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	auto Header = [&Box](const FString& Title)
	{
		Box->AddSlot().AutoHeight().Padding(2.f, 4.f, 2.f, 1.f)
			[OKStudioStyle::Label(FText::FromString(Title), 9.5f, TextHint())];
	};
	auto AddItem = [this, &Box](const FString& Title, const FString& Owner, const FString& InterpId, int32 ObjId,
		const FString& TargetPath = FString(), const FString& TargetBone = FString(), int32 IkEff = -1, int32 ParamI = -1)
	{
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
			[Button(FText::FromString(Title), [this, Owner, InterpId, ObjId, TargetPath, TargetBone, IkEff, ParamI]
			{
				FSlateApplication::Get().DismissAllMenus();
				if (!Game.IsValid() || !Game->Document) return;
				const int32 Idx = Game->Document->AddTimelineInterpolableTrack(Owner, InterpId, ObjId, TargetPath, TargetBone, IkEff, ParamI);
				if (Idx >= 0)
				{
					ActiveInterpTrack = Idx;
					ActiveInterpKeyTime = Game->TimelineTime;
					if (TimelineView) TimelineView->FocusedInterpTrack = Idx;
					Changed();
					if (CurveView) CurveView->RefreshContent();
					SetStatus(FString::Printf(TEXT("已添加插值轨并采样打帧：%s"), *Game->Document->DescribeTimelineTrack(Game->Document->TimelineTracks[Idx])));
				}
			}, 235.f, 18.f, false, 9.5f)];
	};

	Header(TEXT("全局与镜头插值轨 (Timeline)"));
	AddItem(TEXT("全局时间流速 (timeScale)"), TEXT("Timeline"), TEXT("timeScale"), -1);
	AddItem(TEXT("镜头环绕焦点 (cameraOPos)"), TEXT("Timeline"), TEXT("cameraOPos"), -1);
	AddItem(TEXT("镜头环绕旋转 (cameraORot)"), TEXT("Timeline"), TEXT("cameraORot"), -1);
	AddItem(TEXT("镜头环绕推拉 (cameraOZoom)"), TEXT("Timeline"), TEXT("cameraOZoom"), -1);
	AddItem(TEXT("镜头坐标 (cameraPos)"), TEXT("Timeline"), TEXT("cameraPos"), -1);
	AddItem(TEXT("镜头旋转 (cameraRot)"), TEXT("Timeline"), TEXT("cameraRot"), -1);
	AddItem(TEXT("镜头视场角 FOV (cameraFOV)"), TEXT("Timeline"), TEXT("cameraFOV"), -1);
	AddItem(TEXT("镜头全参数包 (cameraData)"), TEXT("Timeline"), TEXT("cameraData"), -1);

	if (const FOKSceneObject* O = Game->Document->Find(Game->SelectedId))
	{
		Header(FString::Printf(TEXT("所选对象通用变换与显隐（#%d %s）"), O->Id, *O->Name));
		AddItem(TEXT("对象位置 (guideObjectPos)"), TEXT("Timeline"), TEXT("guideObjectPos"), O->Id);
		AddItem(TEXT("对象旋转 (guideObjectRot)"), TEXT("Timeline"), TEXT("guideObjectRot"), O->Id);
		AddItem(TEXT("对象缩放 (guideObjectScale)"), TEXT("Timeline"), TEXT("guideObjectScale"), O->Id);
		AddItem(TEXT("显隐开关 (objectEnabled)"), TEXT("Timeline"), TEXT("objectEnabled"), O->Id);

		if (O->Kind == EOKSceneObjectKind::Character)
		{
			Header(TEXT("角色动作、表情与状态"));
			AddItem(TEXT("动作播放速度 (objectAnimationSpeed)"), TEXT("Timeline"), TEXT("objectAnimationSpeed"), O->Id);
			AddItem(TEXT("角色动作切换 (charAnimation)"), TEXT("Timeline"), TEXT("charAnimation"), O->Id);
			AddItem(TEXT("角色动作时间 (charAnimationTime)"), TEXT("Timeline"), TEXT("charAnimationTime"), O->Id);
			AddItem(TEXT("眨眼开合度 (characterEyesOpen)"), TEXT("Timeline"), TEXT("characterEyesOpen"), O->Id);
			AddItem(TEXT("眼型切换 (characterEyes)"), TEXT("Timeline"), TEXT("characterEyes"), O->Id);
			AddItem(TEXT("眉毛高度 (characterEyebrowsOpen)"), TEXT("Timeline"), TEXT("characterEyebrowsOpen"), O->Id);
			AddItem(TEXT("眉型切换 (characterEyebrows)"), TEXT("Timeline"), TEXT("characterEyebrows"), O->Id);
			AddItem(TEXT("嘴巴开合度 (characterMouthOpen)"), TEXT("Timeline"), TEXT("characterMouthOpen"), O->Id);
			AddItem(TEXT("嘴型切换 (characterMouth)"), TEXT("Timeline"), TEXT("characterMouth"), O->Id);
			AddItem(TEXT("颈部朝向模式 (characterNeck)"), TEXT("Timeline"), TEXT("characterNeck"), O->Id);
			AddItem(TEXT("左手手势 (characterLeftHand)"), TEXT("Timeline"), TEXT("characterLeftHand"), O->Id);
			AddItem(TEXT("右手手势 (characterRightHand)"), TEXT("Timeline"), TEXT("characterRightHand"), O->Id);
			AddItem(TEXT("脸红程度 (blush)"), TEXT("Timeline"), TEXT("blush"), O->Id);
			AddItem(TEXT("眼泪等级 (tears)"), TEXT("Timeline"), TEXT("tears"), O->Id);
			AddItem(TEXT("胸部激凸 (femaleNipples)"), TEXT("Timeline"), TEXT("femaleNipples"), O->Id);
			for (int32 Slot = 0; Slot < 4; ++Slot)
				AddItem(FString::Printf(TEXT("服装状态 #%d (charClothes)"), Slot + 1), TEXT("Timeline"), TEXT("charClothes"), O->Id, FString(), FString(), -1, Slot);

			Header(TEXT("角色骨骼与 IK 插值轨 (Timeline / KKPE)"));
			if (!FkBone.IsEmpty())
			{
				AddItem(FString::Printf(TEXT("FK 骨骼旋转 (%s)"), *FkBone), TEXT("Timeline"), TEXT("guideObjectRot"), O->Id, FkBone, FkBone);
				AddItem(FString::Printf(TEXT("KKPE 骨骼位移 (%s)"), *FkBone), TEXT("KKPE"), TEXT("bonePos"), O->Id, FkBone, FkBone);
				AddItem(FString::Printf(TEXT("KKPE 骨骼旋转 (%s)"), *FkBone), TEXT("KKPE"), TEXT("boneRot"), O->Id, FkBone, FkBone);
				AddItem(FString::Printf(TEXT("KKPE 骨骼缩放 (%s)"), *FkBone), TEXT("KKPE"), TEXT("boneScale"), O->Id, FkBone, FkBone);
			}
			else
			{
				Box->AddSlot().AutoHeight().Padding(2.f, 1.f)
					[OKStudioStyle::Label(FText::FromString(TEXT("（在骨骼栏选定骨骼后可添加单骨 FK / KKPE 轨）")), 9.f, TextSoft())];
			}
			struct FIkEntry { const TCHAR* Name; int32 Eff; bool bRot; };
			static const FIkEntry IkEntries[] = {
				{ TEXT("腰臀 IK 位置"), 0, false },
				{ TEXT("左手 IK 位置"), 5, false }, { TEXT("左手 IK 旋转"), 5, true },
				{ TEXT("右手 IK 位置"), 6, false }, { TEXT("右手 IK 旋转"), 6, true },
				{ TEXT("左脚 IK 位置"), 7, false }, { TEXT("左脚 IK 旋转"), 7, true },
				{ TEXT("右脚 IK 位置"), 8, false }, { TEXT("右脚 IK 旋转"), 8, true },
			};
			for (const FIkEntry& Ik : IkEntries)
			{
				const FString IkTag = FString::Printf(TEXT("ik_%d"), Ik.Eff);
				AddItem(Ik.Name, TEXT("Timeline"), Ik.bRot ? TEXT("guideObjectRot") : TEXT("guideObjectPos"), O->Id, IkTag, FString(), Ik.Eff);
			}
		}
		else if (O->Kind == EOKSceneObjectKind::Item)
		{
			Header(TEXT("道具材质与动画插值轨"));
			AddItem(TEXT("道具动作速度 (objectAnimationSpeed)"), TEXT("Timeline"), TEXT("objectAnimationSpeed"), O->Id);
			AddItem(TEXT("道具透明度 (itemAlpha)"), TEXT("Timeline"), TEXT("itemAlpha"), O->Id);
			AddItem(TEXT("自发光强度 (itemEmissionPower)"), TEXT("Timeline"), TEXT("itemEmissionPower"), O->Id);
			AddItem(TEXT("自发光颜色 (itemEmissionColor)"), TEXT("Timeline"), TEXT("itemEmissionColor"), O->Id);
			AddItem(TEXT("阴影颜色 (itemShadowColor)"), TEXT("Timeline"), TEXT("itemShadowColor"), O->Id);
			AddItem(TEXT("受光抵消 (itemLightCancel)"), TEXT("Timeline"), TEXT("itemLightCancel"), O->Id);
			AddItem(TEXT("描边粗细 (itemLineWidth)"), TEXT("Timeline"), TEXT("itemLineWidth"), O->Id);
			AddItem(TEXT("道具颜色槽 1 (itemColor1)"), TEXT("Timeline"), TEXT("itemColor1"), O->Id);
		}
		else if (O->Kind == EOKSceneObjectKind::Light)
		{
			Header(TEXT("灯光插值轨"));
			AddItem(TEXT("灯光开关 (lightOnOff)"), TEXT("Timeline"), TEXT("lightOnOff"), O->Id);
			AddItem(TEXT("灯光颜色 (lightColor)"), TEXT("Timeline"), TEXT("lightColor"), O->Id);
			AddItem(TEXT("灯光强度 (lightStrength)"), TEXT("Timeline"), TEXT("lightStrength"), O->Id);
			AddItem(TEXT("灯光范围 (lightRange)"), TEXT("Timeline"), TEXT("lightRange"), O->Id);
			AddItem(TEXT("聚光角度 (lightSpotAngle)"), TEXT("Timeline"), TEXT("lightSpotAngle"), O->Id);
			AddItem(TEXT("灯光阴影 (lightShadows)"), TEXT("Timeline"), TEXT("lightShadows"), O->Id);
		}
	}
	else
	{
		Box->AddSlot().AutoHeight().Padding(2.f, 4.f)
			[OKStudioStyle::Label(FText::FromString(TEXT("提示：先在场景选中角色/道具/灯光，即可添加该对象的专属插值轨")), 9.f, TextSoft())];
	}

	if (!Game->Document->Constraints.IsEmpty())
	{
		Header(TEXT("节点约束权重轨 (NodesConstraints)"));
		for (const FOKSceneConstraint& Con : Game->Document->Constraints)
		{
			AddItem(FString::Printf(TEXT("约束 #%d 启用开关"), Con.LoadId), TEXT("NodesConstraints"), TEXT("constraintEnabled"), -1, FString(), FString(), -1, Con.LoadId);
			AddItem(FString::Printf(TEXT("约束 #%d 位移权重"), Con.LoadId), TEXT("NodesConstraints"), TEXT("constraintPos"), -1, FString(), FString(), -1, Con.LoadId);
			AddItem(FString::Printf(TEXT("约束 #%d 旋转权重"), Con.LoadId), TEXT("NodesConstraints"), TEXT("constraintRot"), -1, FString(), FString(), -1, Con.LoadId);
		}
	}
	for (const FOKStudioModRegistry::FMenuInterpolable& M : FOKStudioModRegistry::Get().InterpolableMenu(*Game->Document, Game->SelectedId)) AddItem(M.Title, M.Owner, M.Id, M.ObjectId);

	TSharedRef<SWidget> MenuBody = SNew(SBorder).BorderImage(Brush(Panel())).Padding(5.f)
		[SNew(SBox).WidthOverride(252.f).MaxDesiredHeight(420.f)[SNew(SScrollBox).ScrollBarThickness(FVector2D(4.f, 4.f)) + SScrollBox::Slot()[Box]]];
	FSlateApplication::Get().PushMenu(AsShared(), FWidgetPath(), MenuScaled(MenuBody), At, FPopupTransitionEffect(FPopupTransitionEffect::ContextMenu));
}

void SOKStudioPanel::ShowTimelineXmlMenu(const FVector2D& At)
{
	if (!Game.IsValid() || !Game->Document) return;
	if (TimelineXmlPath.IsEmpty())
	{
		const FString ExportDir = FPaths::ProjectDir() / TEXT("UserData/Studio/timeline");
		IFileManager::Get().MakeDirectory(*ExportDir, true);
		TimelineXmlPath = ExportDir / TEXT("timeline_export.xml");
	}

	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	Box->AddSlot().AutoHeight().Padding(2.f, 0.f, 2.f, 3.f)
		[OKStudioStyle::Label(FText::FromString(TEXT("Timeline.dll XML 读写（兼容全场景 XML 与 Single Files 单对象轨）")), 9.5f, TextHint())];

	Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)
		[SNew(SBox).WidthOverride(330.f).HeightOverride(20.f)
			[TextBox([this] { return TimelineXmlPath; }, [this](const FString& V) { TimelineXmlPath = V.TrimStartAndEnd().TrimQuotes(); }, TEXT("输入 .xml 路径"))]];

	auto DoXmlOp = [this](bool bImport, bool bSingle)
	{
		FSlateApplication::Get().DismissAllMenus();
		if (!Game.IsValid() || !Game->Document) return;
		const FString File = TimelineXmlPath.TrimStartAndEnd().TrimQuotes();
		if (File.IsEmpty()) { SetStatus(TEXT("请先指定 XML 文件路径")); return; }
		const int32 TargetId = bSingle ? Game->SelectedId : -1;
		if (bSingle && TargetId < 0) { SetStatus(TEXT("单对象 Single File 模式需先选中目标角色或道具")); return; }
		FString Err;
		const bool bOk = bImport
			? Game->Document->ImportTimelineXmlFile(File, TargetId, bSingle, Err)
			: Game->Document->ExportTimelineXmlFile(File, TargetId, bSingle, Err);
		if (bOk && bImport)
		{
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
			if (CurveView) CurveView->RefreshContent();
		}
		SetStatus(bOk
			? FString::Printf(TEXT("%s成功：%s（当前共 %d 条插值轨）"), bImport ? TEXT("导入 Timeline XML ") : TEXT("导出 Timeline XML "), *FPaths::GetCleanFilename(File), Game->Document->TimelineTracks.Num())
			: FString::Printf(TEXT("%s失败：%s"), bImport ? TEXT("导入 ") : TEXT("导出 "), *Err));
	};

	Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)
		[SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("导入 Single File (绑定所选)")), [DoXmlOp] { DoXmlOp(true, true); }, 0.f, 20.f, false, 9.5f, On())]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("导入全场景 XML")), [DoXmlOp] { DoXmlOp(true, false); }, 0.f, 20.f, false, 9.5f)]];
	Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 4.f)
		[SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("导出所选为 Single File")), [DoXmlOp] { DoXmlOp(false, true); }, 0.f, 20.f, false, 9.5f)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("导出全场景 XML")), [DoXmlOp] { DoXmlOp(false, false); }, 0.f, 20.f, false, 9.5f)]];

	TArray<TPair<FString, bool>> FoundXmls;
	auto ScanDir = [&FoundXmls](const FString& Dir, bool bSingleDefault)
	{
		if (!FPaths::DirectoryExists(Dir)) return;
		TArray<FString> Files;
		IFileManager::Get().FindFilesRecursive(Files, *Dir, TEXT("*.xml"), true, false);
		Files.Sort();
		for (const FString& F : Files) FoundXmls.Add({ F, bSingleDefault });
	};
	// The game folder the user named; a drive letter written here is one machine’s (the user, 2026-11-24).
	{
		FString ConfiguredRoot;
		if (GConfig)
		{
			GConfig->GetString(TEXT("OKGameRoot"), TEXT("Root"), ConfiguredRoot, GGameUserSettingsIni);
			if (ConfiguredRoot.IsEmpty()) GConfig->GetString(TEXT("/Script/KKSideloader.KKGameRoot"), TEXT("Root"), ConfiguredRoot, GGameIni);
		}
		if (!ConfiguredRoot.IsEmpty()) ScanDir(ConfiguredRoot / TEXT("BepInEx/plugins/Timeline/Single Files"), true);
	}
	ScanDir(FPaths::ProjectDir() / TEXT("UserData/Studio/timeline"), false);

	if (!FoundXmls.IsEmpty())
	{
		Box->AddSlot().AutoHeight().Padding(2.f, 2.f, 2.f, 2.f)
			[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("本机预设库快速导入（共 %d 个 XML，点击直接套用）"), FoundXmls.Num())), 9.5f, TextHint())];
		TSharedRef<SVerticalBox> ListBox = SNew(SVerticalBox);
		for (const TPair<FString, bool>& Item : FoundXmls)
		{
			const FString Full = Item.Key;
			const bool bSingle = Item.Value;
			const FString Label = FString::Printf(TEXT("%s  %s"), bSingle ? TEXT("[单对象]") : TEXT("[场景/预设]"), *FPaths::GetBaseFilename(Full));
			ListBox->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)
				[Button(FText::FromString(Label), [this, Full, bSingle]
				{
					TimelineXmlPath = Full;
					FSlateApplication::Get().DismissAllMenus();
					if (!Game.IsValid() || !Game->Document) return;
					int32 TargetId = Game->SelectedId;
					if (bSingle && TargetId < 0)
					{
						for (const FOKSceneObject& Obj : Game->Document->Objects)
							if (Obj.Kind == EOKSceneObjectKind::Character) { TargetId = Obj.Id; break; }
					}
					if (bSingle && TargetId < 0) { SetStatus(TEXT("请先在场景中添加或选中一个目标对象再导入 Single File XML")); return; }
					FString Err;
					const bool bOk = Game->Document->ImportTimelineXmlFile(Full, bSingle ? TargetId : -1, bSingle, Err);
					if (bOk)
					{
						Changed();
						Game->SetTimelineTime(Game->TimelineTime);
						if (CurveView) CurveView->RefreshContent();
					}
					SetStatus(bOk
						? FString::Printf(TEXT("已导入预设 %s（共 %d 条插值轨）"), *FPaths::GetCleanFilename(Full), Game->Document->TimelineTracks.Num())
						: (TEXT("导入失败：") + Err));
				}, 320.f, 18.f, false, 9.f)];
		}
		Box->AddSlot().AutoHeight()
			[SNew(SBox).WidthOverride(330.f).MaxDesiredHeight(210.f)
				[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(2.f)
					[SNew(SScrollBox).ScrollBarThickness(FVector2D(4.f, 4.f)) + SScrollBox::Slot()[ListBox]]]];
	}

	FSlateApplication::Get().PushMenu(AsShared(), FWidgetPath(), MenuScaled(SNew(SBorder).BorderImage(Brush(Panel())).Padding(5.f)[Box]), At, FPopupTransitionEffect(FPopupTransitionEffect::ContextMenu));
}

void SOKStudioPanel::ShowEaseMenu(const FVector2D& At)
{
	static const TCHAR* Names[] = { TEXT("线性"), TEXT("缓入缓出"), TEXT("缓入"), TEXT("缓出"), TEXT("跳格") };
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	for (int32 I = 0; I < 5; ++I)
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Button(FText::FromString(Names[I]), [this, I] { FSlateApplication::Get().DismissAllMenus(); if (TimelineView) TimelineView->SetEase(EOKSceneEase(I)); }, 100.f, 18.f, false, 10.f)];
	// Keys that hold a motion: how it comes in (U236).
	if (TimelineView && Game.IsValid() && TimelineView->Selected.ContainsByPredicate([this](const SOKStudioTimeline::FKeyRef& R) { const FOKSceneKey* K = Game->Document->KeyAt(R.Track, R.Time); return K && K->AnimNo >= 0; }))
	{
		Box->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("動作過渡")), 10.f, TextHint())];
		for (const TPair<const TCHAR*, const TCHAR*>& B : TArray<TPair<const TCHAR*, const TCHAR*>>{ { TEXT("直接切換"), TEXT("0") }, { TEXT("0.2 秒"), TEXT("0.2") }, { TEXT("0.5 秒"), TEXT("0.5") }, { TEXT("1 秒"), TEXT("1") } })
			Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Button(FText::FromString(B.Key), [this, Seconds = FString(B.Value)]
			{
				FSlateApplication::Get().DismissAllMenus();
				RunCommand(TEXT("key.motion_blend"), Seconds);
			}, 100.f, 18.f, false, 10.f)];
	}
	// Selected scene keys: the view they cut to (U64), changed here without going back to that view first.
	if (TimelineView && Game.IsValid() && TimelineView->Selected.ContainsByPredicate([](const SOKStudioTimeline::FKeyRef& R) { return R.Track == UOKSceneDocument::SceneTrackId; }))
	{
		Box->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("鏡頭")), 10.f, TextHint())];
		TArray<TPair<int32, FString>> Views = { { -2, TEXT("不切換") }, { -1, TEXT("自由視角") } };
		for (const FOKSceneObject& O : Game->Document->Objects) if (O.Kind == EOKSceneObjectKind::Camera) Views.Add({ O.Id, O.Name });
		for (const TPair<int32, FString>& V : Views)
			Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Button(FText::FromString(V.Value), [this, Camera = V.Key]
			{
				FSlateApplication::Get().DismissAllMenus();
				RunCommand(TEXT("timeline.cut"), FString::FromInt(Camera));
			}, 100.f, 18.f, false, 10.f)];
	}
	FSlateApplication::Get().PushMenu(AsShared(), FWidgetPath(), MenuScaled(SNew(SBorder).BorderImage(Brush(Panel())).Padding(4.f)[Box]), At, FPopupTransitionEffect(FPopupTransitionEffect::ContextMenu));
}

void SOKStudioPanel::ShowCutMenu(const FVector2D& At)
{
	if (!Game.IsValid()) return;
	TSharedRef<SVerticalBox> Box = SNew(SVerticalBox);
	TArray<TPair<int32, FString>> Views = { { -1, TEXT("自由視角") } };
	for (const FOKSceneObject& O : Game->Document->Objects) if (O.Kind == EOKSceneObjectKind::Camera) Views.Add({ O.Id, O.Name });
	if (Views.Num() == 1) Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)[OKStudioStyle::Label(FText::FromString(TEXT("場景裡沒有相機（工作區下方的相機鈕可從目前視角加入）")), 10.f, TextHint())];
	for (const TPair<int32, FString>& V : Views)
		Box->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 1.f)[Button(FText::FromString(V.Value), [this, Camera = V.Key]
		{
			FSlateApplication::Get().DismissAllMenus();
			RunCommand(TEXT("timeline.cutkey"), FString::FromInt(Camera));
		}, 120.f, 18.f, false, 10.f)];
	FSlateApplication::Get().PushMenu(AsShared(), FWidgetPath(), MenuScaled(SNew(SBorder).BorderImage(Brush(Panel())).Padding(4.f)[Box]), At, FPopupTransitionEffect(FPopupTransitionEffect::ContextMenu));
}

TSharedRef<SWidget> SOKStudioPanel::BuildTimeline()
{
	auto Icon = [this](FName I, const FString& Label, const FString& Command) { return IconButton(I, Tip(Label, Command), Cmd(Command), 22.f, 20.f); };
	TSharedRef<SWidget> Row1 = SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().AutoWidth()[Icon(TEXT("first"), TEXT("開頭"), TEXT("timeline.first"))]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[Icon(TEXT("prev"), TEXT("上一幀"), TEXT("timeline.prev"))]
		+ SHorizontalBox::Slot().AutoWidth()[IconButton(TEXT("play"), Tip(TEXT("播放／停止"), TEXT("timeline.play")), Cmd(TEXT("timeline.play")), 26.f, 20.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->bTimelinePlaying; }))]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[Icon(TEXT("next"), TEXT("下一幀"), TEXT("timeline.next"))]
		+ SHorizontalBox::Slot().AutoWidth()[Icon(TEXT("last"), TEXT("結尾"), TEXT("timeline.last"))]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f).VAlign(VAlign_Center)
		[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this] { return FText::FromString(Game.IsValid() ? FString::Printf(TEXT("%.2f 秒 / 帧 %d"), Game->TimelineTime, FMath::RoundToInt(Game->TimelineTime * 30.f)) : FString()); }), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(6.f, 0.f, 2.f, 0.f).VAlign(VAlign_Center)
		[SNew(SBox).ToolTipText(FText::FromString(TEXT("Timeline.dll 全程循环 (isLooping)：关闭时播放到末尾自动停止")))
			[CheckBox(TEXT("全程循环"), [this] { return Game.IsValid() && Game->Document && Game->Document->bLoopTimeline; },
				[this](bool B) { if (Game.IsValid() && Game->Document) { Game->Document->bLoopTimeline = B; Changed(); } })]]
		+ SHorizontalBox::Slot().FillWidth(1.f)
		+ SHorizontalBox::Slot().AutoWidth().Padding(0.f, 0.f, 6.f, 0.f)[Button(FText::FromString(TEXT("輸出…")), Cmd(TEXT("timeline.export")), 50.f, 20.f, false, 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("時長")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[SNew(SBox).WidthOverride(48.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? Game->Document->Duration : 10.f; }, [this](float V) { if (Game.IsValid()) { Game->Document->Duration = FMath::Max(V, 0.1f); Changed(); } }, 0.1f, 3600.f, 0.1f)]]
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("速度")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[SNew(SBox).WidthOverride(42.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() && Game->Document ? Game->Document->TimelineSpeed : 1.f; }, [this](float V) { if (Game.IsValid()) { const float S = FMath::Clamp(V, 0.05f, 8.f); Game->TimelineSpeed = S; if (Game->Document) { Game->Document->TimelineSpeed = S; Changed(); } } }, 0.05f, 8.f, 0.05f)]]
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(3.f, 0.f, 0.f, 0.f)[OKStudioStyle::Label(FText::FromString(TEXT("细分")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[SNew(SBox).WidthOverride(34.f).HeightOverride(18.f)[Spin([this] { return float(Game.IsValid() && Game->Document ? Game->Document->TimelineDivisions : 10); }, [this](float V) { if (Game.IsValid() && Game->Document) { Game->Document->TimelineDivisions = FMath::Clamp(FMath::RoundToInt(V), 1, 120); Changed(); } }, 1.f, 120.f, 1.f)]];
	// The cut menu opens under its button (U122: at the system cursor it opened elsewhere for keyboard and simulated clicks).
	TSharedRef<TWeakPtr<SWidget>> CutSelf = MakeShared<TWeakPtr<SWidget>>();
	TSharedRef<SWidget> CutButton = Button(FText::FromString(TEXT("切鏡頭 ▼")), [this, CutSelf]
	{
		const TSharedPtr<SWidget> W = CutSelf->Pin();
		const FGeometry& G = W ? W->GetCachedGeometry() : FGeometry();
		ShowCutMenu(W ? FVector2D(G.LocalToAbsolute(FVector2f(0.f, G.GetLocalSize().Y))) : FSlateApplication::Get().GetCursorPos());
	}, 56.f, 20.f, false, 10.f);
	*CutSelf = CutButton;
	auto CameraOnly = [this](bool bCamera)
	{
		return [this, bCamera]
		{
			const FOKSceneObject* O = Game.IsValid() ? Game->Document->Find(Game->SelectedId) : nullptr;
			return (O && O->Kind == EOKSceneObjectKind::Camera) == bCamera ? EVisibility::Visible : EVisibility::Collapsed;
		};
	};
	TSharedRef<SWidget> Row2 = SNew(SHorizontalBox)
		// 打 key first, with its name and the "on" colour; 刪 key small and grey beside it (U135: the bare ◇ was taken for
		// something else and 刪 key, the one with a name, was clicked instead).
		+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).ToolTipText(FText::FromString(Tip(TEXT("為選取物件打 key"), TEXT("timeline.key"))))[Button(FText::FromString(TEXT("◆ 打 key")), Cmd(TEXT("timeline.key")), 50.f, 20.f, false, 10.f, On())]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).ToolTipText(FText::FromString(Tip(TEXT("刪除播放頭上的 key"), TEXT("timeline.delete"))))[Button(FText::FromString(TEXT("刪 key")), Cmd(TEXT("timeline.delete")), 36.f, 20.f, false, 9.f, Input())]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[Button(FText::FromString(TEXT("場景 key")), Cmd(TEXT("timeline.scenekey")), 52.f, 20.f, false, 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[CutButton]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).ToolTipText(FText::FromString(TEXT("清空所選物件的軌道")))[Button(FText::FromString(TEXT("清空")), Cmd(TEXT("timeline.clear")), 32.f, 20.f, false, 10.f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[Button(TAttribute<FText>::CreateLambda([this]
		{
			const FOKSceneTrack* T = Game.IsValid() ? Game->Document->TrackOf(Game->SelectedId) : nullptr;
			return FText::FromString(T && T->bOrbitPath ? TEXT("繞焦點") : T && T->bSmoothPath ? TEXT("平滑路徑") : TEXT("直線路徑"));
		}), [this]
		{
			FOKSceneTrack* T = Game.IsValid() ? Game->Document->TrackOf(Game->SelectedId) : nullptr;
			if (!T) return;
			// A camera has a third way (U241): straight, smooth, round what it looks at.
			const FOKSceneObject* O = Game->Document->Find(Game->SelectedId);
			const bool bCamera = O && O->Kind == EOKSceneObjectKind::Camera;
			if (T->bOrbitPath) { T->bOrbitPath = false; T->bSmoothPath = false; }
			else if (T->bSmoothPath) { T->bSmoothPath = false; T->bOrbitPath = bCamera; }
			else T->bSmoothPath = true;
			Changed();
			Game->SetTimelineTime(Game->TimelineTime);
		}, 56.f, 20.f, false, 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 1.f, 0.f).VAlign(VAlign_Center)[CheckBox(TEXT("循環"), [this] { return Game.IsValid() && Game->LoopEnd > Game->LoopStart; },
			[this](bool B) { if (!Game.IsValid()) return; if (B) { Game->LoopStart = 0.f; Game->LoopEnd = Game->Document->Duration; } else Game->LoopEnd = Game->LoopStart = 0.f; })]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).WidthOverride(40.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? Game->LoopStart : 0.f; }, [this](float V) { if (Game.IsValid()) Game->LoopStart = FMath::Max(V, 0.f); }, 0.f, 3600.f, 0.1f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).WidthOverride(40.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? Game->LoopEnd : 0.f; }, [this](float V) { if (Game.IsValid()) Game->LoopEnd = FMath::Max(V, 0.f); }, 0.f, 3600.f, 0.1f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 1.f, 0.f).VAlign(VAlign_Center)[SNew(SBox).WidthOverride(84.f)[CheckBox(TEXT("30fps 吸附"), [this] { return !TimelineView || TimelineView->SnapFps > 0.f; }, [this](bool B) { if (TimelineView) TimelineView->SnapFps = B ? 30.f : 0.f; })]]
		+ SHorizontalBox::Slot().FillWidth(1.f);
	// Bone keys without the FK page (HS2Studio6's bone search, 打骨骼帧 / 删骨骼帧).
	TSharedRef<TWeakPtr<SWidget>> AddInterpSelf = MakeShared<TWeakPtr<SWidget>>();
	TSharedRef<SWidget> AddInterpBtn = Button(FText::FromString(TEXT("+ 添加插值轨 ▼")), [this, AddInterpSelf]
	{
		const TSharedPtr<SWidget> W = AddInterpSelf->Pin();
		const FGeometry& G = W ? W->GetCachedGeometry() : FGeometry();
		ShowAddInterpolableMenu(W ? FVector2D(G.LocalToAbsolute(FVector2f(0.f, G.GetLocalSize().Y))) : FSlateApplication::Get().GetCursorPos());
	}, 88.f, 20.f, false, 9.5f, On());
	*AddInterpSelf = AddInterpBtn;

	TSharedRef<TWeakPtr<SWidget>> XmlSelf = MakeShared<TWeakPtr<SWidget>>();
	TSharedRef<SWidget> XmlBtn = Button(FText::FromString(TEXT("XML 读写 ▼")), [this, XmlSelf]
	{
		const TSharedPtr<SWidget> W = XmlSelf->Pin();
		const FGeometry& G = W ? W->GetCachedGeometry() : FGeometry();
		ShowTimelineXmlMenu(W ? FVector2D(G.LocalToAbsolute(FVector2f(0.f, G.GetLocalSize().Y))) : FSlateApplication::Get().GetCursorPos());
	}, 72.f, 20.f, false, 9.5f);
	*XmlSelf = XmlBtn;

	TSharedRef<SWidget> RowInterp = SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().AutoWidth()[AddInterpBtn]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[SNew(SBox).ToolTipText(FText::FromString(TEXT("对当前聚焦的 Timeline 插值轨在播放头采样打关键帧")))[Button(FText::FromString(TEXT("◆ 插值打帧")), Cmd(TEXT("timeline.interp.key")), 68.f, 20.f, false, 9.5f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).ToolTipText(FText::FromString(TEXT("打开三次 Hermite 曲线与分量编辑器（双击插值关键帧也可打开）")))[Button(FText::FromString(TEXT("曲线窗口")), Cmd(TEXT("toggle.timeline_curve")), 58.f, 20.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("timeline_curve")); }), 9.5f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[XmlBtn]
		+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center).Padding(6.f, 0.f)
		[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this]
		{
			const int32 N = Game.IsValid() && Game->Document ? Game->Document->TimelineTracks.Num() : 0;
			if (N == 0) return FText::FromString(TEXT("插值轨：0 条（可添加属性轨或导入 XML）"));
			const int32 FocusIdx = FMath::Clamp(ActiveInterpTrack, 0, N - 1);
			return FText::FromString(FString::Printf(TEXT("插值轨 %d 条 · 当前：%s"), N, *Game->Document->DescribeTimelineTrack(Game->Document->TimelineTracks[FocusIdx])));
		}), 9.5f, TextSoft())];

	TSharedRef<SWidget> Row3 = SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center).Padding(0.f, 0.f, 3.f, 0.f)[OKStudioStyle::Label(FText::FromString(TEXT("骨骼")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(90.f).HeightOverride(18.f)[TextBox([] { return FString(); }, [this](const FString& V) { if (!V.TrimStartAndEnd().IsEmpty()) RunCommand(TEXT("pose.bone"), V); }, TEXT("搜尋，Enter 選")) ]]
		+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center).Padding(4.f, 0.f)
		[SNew(STextBlock).Font(OKStudioStyle::Font(10.f)).ColorAndOpacity(OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis)
			.Text_Lambda([this]
			{
				const FOKStudioFkBone* B = FOKStudioCatalog::Get().FindFkBone(FkBone);
				return FText::FromString(B ? FString::Printf(TEXT("%s %s"), *B->Name, *B->Bone) : FString(TEXT("未選骨骼（搜尋或在 FK 頁點選）")));
			})]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).Visibility_Lambda(CameraOnly(false))[Button(FText::FromString(TEXT("打骨骼 key")), Cmd(TEXT("timeline.bonekey")), 64.f, 20.f, false, 10.f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).Visibility_Lambda(CameraOnly(false))[Button(FText::FromString(TEXT("刪骨骼 key")), Cmd(TEXT("timeline.boneunkey")), 64.f, 20.f, false, 10.f)]]
		// A camera has no bones: its row holds the key from the view (U238).
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[SNew(SBox).Visibility_Lambda(CameraOnly(true)).ToolTipText(FText::FromString(TEXT("把目前視角存進所選相機，並在播放頭打 key")))[Button(FText::FromString(TEXT("視角打 key")), Cmd(TEXT("timeline.viewkey")), 80.f, 20.f, false, 10.f)]];
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight()[Row1]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f)[Row2]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)[RowInterp]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 2.f)[Row3]
		+ SVerticalBox::Slot().FillHeight(1.f)[SAssignNew(TimelineView, SOKStudioTimeline).Game(Game)
			.OnEaseMenu([this](const FVector2D& At) { ShowEaseMenu(At); })
			.OnInterpMenu([this](int32 TrIdx, float KeyT, const FVector2D& At) { ShowInterpTrackMenu(TrIdx, KeyT, At); })
			.OnOpenCurve([this](int32 TrIdx, float KeyT)
			{
				ActiveInterpTrack = TrIdx;
				if (KeyT >= 0.f) ActiveInterpKeyTime = KeyT;
				OpenFloat(TEXT("timeline_curve"), false);
				if (CurveView) CurveView->RefreshContent();
			})
			.OnSelectInterpKey([this](int32 TrIdx, float KeyT)
			{
				ActiveInterpTrack = TrIdx;
				if (KeyT >= 0.f) ActiveInterpKeyTime = KeyT;
				if (CurveView) CurveView->RefreshContent();
			})
			.OnStatus([this](const FString& S) { SetStatus(S); })];
}

TSharedRef<SWidget> SOKStudioPanel::BuildExport()
{
	const bool bRunning = Game.IsValid() && Game->IsExporting();
	auto Line = [](const FString& Name, const TSharedRef<SWidget>& W) { return SNew(SHorizontalBox) + SHorizontalBox::Slot().FillWidth(0.35f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(Name), 10.f)] + SHorizontalBox::Slot().FillWidth(0.65f)[SNew(SBox).HeightOverride(18.f)[W]]; };
	static const TCHAR* Kinds[] = { TEXT("PNG 序列"), TEXT("mp4"), TEXT(".okanim（所選角色）") };
	TSharedRef<SHorizontalBox> KindRow = SNew(SHorizontalBox);
	for (int32 K = 0; K < 3; ++K) KindRow->AddSlot().FillWidth(1.f).Padding(0.f, 0.f, 1.f, 0.f)[Button(FText::FromString(Kinds[K]), [this, K] { ExportKind = K; DeferFloat(TEXT("export")); }, 0.f, 18.f, ExportKind == K, 10.f)];
	const float Duration = Game.IsValid() ? Game->Document->Duration : 10.f;
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight()[KindRow]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f)[Line(TEXT("從（秒）"), Spin([this] { return ExportFromT; }, [this](float V) { ExportFromT = FMath::Max(V, 0.f); }, 0.f, Duration, 0.1f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("到（秒，-1 結尾）"), Spin([this] { return ExportToT; }, [this](float V) { ExportToT = V; }, -1.f, Duration, 0.1f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("fps"), Spin([this] { return ExportFpsV; }, [this](float V) { ExportFpsV = FMath::Clamp(V, 1.f, 120.f); }, 1.f, 120.f, 1.f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("寬"), Spin([this] { return float(ExportW); }, [this](float V) { ExportW = FMath::Clamp(FMath::RoundToInt(V), 16, 8192); }, 16.f, 8192.f, 1.f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("高"), Spin([this] { return float(ExportH); }, [this](float V) { ExportH = FMath::Clamp(FMath::RoundToInt(V), 16, 8192); }, 16.f, 8192.f, 1.f))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[Line(TEXT("輸出資料夾"), TextBox([this] { return ExportFolderText; }, [this](const FString& V) { ExportFolderText = V.TrimStartAndEnd().TrimQuotes(); }, TEXT("UserData/Studio/movie")))]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[CheckBox(TEXT("mp4 含音樂（時間軸音樂、播放中的 BGM 與外部音源）"), [this] { return Game.IsValid() && Game->bExportAudio; }, [this](bool B) { if (Game.IsValid()) Game->bExportAudio = B; })]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SBox).Visibility_Lambda([this] { return ExportKind == 0 ? EVisibility::Visible : EVisibility::Collapsed; })
			[CheckBox(TEXT("透明背景（只有角色與道具）"), [this] { return Game.IsValid() && Game->bExportTransparent; }, [this](bool B) { if (Game.IsValid()) Game->bExportTransparent = B; })]
		]
		// U232: a scene with voice lists came out silent and with a still mouth, and nothing said so.
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 1.f)[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(FLinearColor::Yellow).AutoWrapText(true)
			.Text(FText::FromString(TEXT("語音清單不會進影片。要進影片，在語音窗按「放上時間軸」，聲音和嘴型就會跟著輸出。")))
			.Visibility_Lambda([this] { return Game.IsValid() && Game->Document->Objects.ContainsByPredicate([](const FOKSceneObject& O) { return O.Kind == EOKSceneObjectKind::Character && !O.Character.Voices.IsEmpty(); }) ? EVisibility::Visible : EVisibility::Collapsed; })]
		// U215: the range is remembered from the last time, and a short one looked like a broken export.
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 3.f, 0.f, 0.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this]
			{
				if (!Game.IsValid()) return FText::GetEmpty();
				const float End = Game->Document->Duration, From = FMath::Clamp(ExportFromT, 0.f, End), Until = ExportToT > From ? FMath::Min(ExportToT, End) : End;
				return FText::FromString(FString::Printf(TEXT("將輸出 %.1f～%.1f 秒，共 %d 幀"), From, Until, FMath::Max(1, FMath::CeilToInt((Until - From) * ExportFpsV))));
			}), 10.f)]
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("全長")), [this] { ExportFromT = 0.f; ExportToT = -1.f; }, 50.f, 18.f, false, 10.f)]
		]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f)
		[
			SNew(SBox).HeightOverride(14.f)
			[SNew(SProgressBar).Percent_Lambda([this] { return Game.IsValid() && Game->IsExporting() ? TOptional<float>(float(Game->ExportFrameIndex()) / FMath::Max(1, Game->ExportFrameCount())) : TOptional<float>(0.f); })]
		]
		+ SVerticalBox::Slot().AutoHeight()[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(TextSoft()).AutoWrapText(true).Text_Lambda([this]
		{
			if (!Game.IsValid()) return FText::GetEmpty();
			if (Game->IsExporting()) return FText::FromString(FString::Printf(TEXT("輸出中 %d / %d 幀"), Game->ExportFrameIndex(), Game->ExportFrameCount()));
			// U197: the file's name, wrapped (開資料夾 is next to it); the full path ran off the window.
			const FString Movie = FPaths::GetCleanFilename(Game->LastMovie);
			if (!Game->LastMovie.IsEmpty()) return FText::FromString(Game->LastMovieNote.IsEmpty() ? TEXT("完成：") + Movie : TEXT("完成（") + Game->LastMovieNote + TEXT("）：") + Movie);
			if (!Game->LastMovieError.IsEmpty()) return FText::FromString(ExportResult());
			return FText::FromString(Game->ExportFolder().IsEmpty() ? FString() : TEXT("上次輸出：") + Game->ExportFolder());
		})]
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 4.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("開始")), [this]
			{
				if (!Game.IsValid() || Game->IsExporting()) return;
				WriteExportChoices();
				if (ExportKind == 2)
				{
					FString Error;
					const FString File = Game->ExportOkAnim(Game->SelectedId, ExportFpsV, Error);
					SetStatus(File.IsEmpty() ? TEXT("轉出失敗（先選一個角色）：") + Error : TEXT("OK 動畫：") + File);
					return;
				}
				if (ExportKind == 1 && !FPaths::FileExists(UOKStudioGame::FfmpegPath())) { SetStatus(TEXT("找不到 Tools/ffmpeg/ffmpeg.exe（第三方工具不進版控）")); return; }
				Game->ExportFrames(ExportFpsV, ExportW, ExportH, ExportKind == 1, ExportFromT, ExportToT, ExportFolderText);
				DeferFloat(TEXT("export"));
			}, 0.f, 22.f, false, 11.f, ButtonFill(), !bRunning)]
			+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("取消")), [this] { if (Game.IsValid()) Game->CancelExport(); DeferFloat(TEXT("export")); }, 0.f, 22.f, false, 11.f, ButtonFill(), bRunning)]
			+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("開資料夾")), [this]
			{
				if (!Game.IsValid()) return;
				const FString Folder = Game->ExportFolder().IsEmpty() ? FPaths::ConvertRelativePathToFull(FPaths::ProjectDir() / TEXT("UserData/Studio/movie")) : FPaths::GetPath(Game->ExportFolder());
				IFileManager::Get().MakeDirectory(*Folder, true);
				FPlatformProcess::ExploreFolder(*Folder);
			}, 0.f, 22.f)]
		];
}

// --- Settings ---

TSharedRef<SWidget> SOKStudioPanel::BuildSettings()
{
	FOKStudioSettings& S = FOKStudioSettings::Get();
	static const TCHAR* Tabs[] = { TEXT("一般"), TEXT("相機與 Gizmo"), TEXT("備份"), TEXT("資源目錄"), TEXT("快捷鍵"), TEXT("快捷鍵一覽"), TEXT("Mod 熱鍵") };
	TSharedRef<SVerticalBox> Menu = SNew(SVerticalBox);
	for (int32 I = 0; I < UE_ARRAY_COUNT(Tabs); ++I)
		Menu->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[Button(FText::FromString(Tabs[I]), [this, I] { SettingsTab = I; DeferFloat(TEXT("settings")); }, 110.f, 20.f, SettingsTab == I, 10.f)];
	TSharedRef<SVerticalBox> Body = SNew(SVerticalBox);
	const FString Find = SettingsSearch;
	auto Show = [&Find](const FString& Name) { return Find.IsEmpty() || Name.Contains(Find); };
	// One setting: name, its control, a "?" with what it does, and back to the default.
	auto Setting = [this, &Body, &Show](const FString& Name, const FString& Help, const TSharedRef<SWidget>& Control, TFunction<void()> Default)
	{
		if (!Show(Name) && !Show(Help)) return;
		Body->AddSlot().AutoHeight().Padding(0.f, 1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().FillWidth(0.38f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(Name), 10.f)]
			+ SHorizontalBox::Slot().FillWidth(0.45f)[SNew(SBox).HeightOverride(18.f)[Control]]
			+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f)[HelpIcon(Name, Help)]
			+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("預設")), [Default] { if (Default) Default(); FOKStudioSettings::Get().Save(); }, 36.f, 18.f, false, 9.f)]
		];
	};
	auto Number = [this](float* Value, float Min, float Max, float Delta) { return Spin([Value] { return *Value; }, [Value](float V) { *Value = V; FOKStudioSettings::Get().Save(); }, Min, Max, Delta); };
	switch (SettingsTab)
	{
	case 0:
		Setting(TEXT("介面縮放"), TEXT("整個工作室介面的大小（乘在 HS2Studio6 的縮放上）；立即生效"), Number(&S.UiScale, 0.5f, 2.f, 0.05f), [] { FOKStudioSettings::Get().UiScale = 1.f; });
		// HS2Studio6 游戏设置: put on the engine at once and whenever the studio starts.
		{
			auto Apply = [] { FOKStudioSettings::Get().Save(); FOKStudioSettings::Get().ApplyGame(false); };
			static const TCHAR* VSyncNames[] = { TEXT("照引擎"), TEXT("關"), TEXT("開") };
			Setting(TEXT("主音量"), TEXT("所有聲音（BGM、語音、音效）的音量 0～1"), Spin([] { return FOKStudioSettings::Get().MasterVolume; }, [Apply](float V) { FOKStudioSettings::Get().MasterVolume = FMath::Clamp(V, 0.f, 1.f); Apply(); }, 0.f, 1.f, 0.01f),
				[Apply] { FOKStudioSettings::Get().MasterVolume = 1.f; Apply(); });
			Setting(TEXT("背景時繼續執行"), TEXT("視窗不在前景時照常更新畫面與聲音（關掉就閒置省資源）"), CheckBox(TEXT("開"), [] { return FOKStudioSettings::Get().bRunInBackground; }, [Apply](bool B) { FOKStudioSettings::Get().bRunInBackground = B; Apply(); }),
				[Apply] { FOKStudioSettings::Get().bRunInBackground = true; Apply(); });
			Setting(TEXT("垂直同步"), TEXT("照引擎＝不改；開＝跟著螢幕更新率"), Button(TAttribute<FText>::CreateLambda([] { return FText::FromString(VSyncNames[FMath::Clamp(FOKStudioSettings::Get().VSync + 1, 0, 2)]); }),
				[Apply] { FOKStudioSettings::Get().VSync = (FMath::Clamp(FOKStudioSettings::Get().VSync + 1, 0, 2) + 1) % 3 - 1; Apply(); }, 0.f, 18.f, false, 10.f), [Apply] { FOKStudioSettings::Get().VSync = -1; Apply(); });
			Setting(TEXT("幀率上限"), TEXT("-1 不改（引擎或啟動器的設定），0 不限制，其他是每秒最多幾幀"), Spin([] { return float(FOKStudioSettings::Get().MaxFps); }, [Apply](float V) { FOKStudioSettings::Get().MaxFps = FMath::Clamp(FMath::RoundToInt(V), -1, 1000); Apply(); }, -1.f, 1000.f, 1.f),
				[Apply] { FOKStudioSettings::Get().MaxFps = -1; Apply(); });
		}
		Setting(TEXT("疊加保留對方方向光"), TEXT("關閉時，這個場景已有方向光就不加入對方的方向光（角色只吃一盞，多的只會讓地圖變亮）"),
			CheckBox(TEXT("開"), [] { return FOKStudioSettings::Get().bMergeKeepDirectional; }, [](bool B) { FOKStudioSettings::Get().bMergeKeepDirectional = B; FOKStudioSettings::Get().Save(); }),
			[] { FOKStudioSettings::Get().bMergeKeepDirectional = false; FOKStudioSettings::Get().Save(); });
		Setting(TEXT("場景檔資料夾"), TEXT("場景瀏覽器的預設資料夾（唯讀）"), OKStudioStyle::Label(FText::FromString(UOKStudioGame::SceneDirectory()), 9.f, TextHint()), nullptr);
		Setting(TEXT("全部恢復預設"), TEXT("所有設定與快捷鍵回到預設（收藏與最近使用保留）"), Button(FText::FromString(TEXT("恢復預設")), [this] { FOKStudioSettings::Get().Reset(); DeferFloat(TEXT("settings")); }, 0.f, 18.f), nullptr);
		break;
	case 1:
		Setting(TEXT("操作模式"), TEXT("照哪個軟體的滑鼠轉視角、平移、縮放，以及移動／旋轉／縮放物件的快捷鍵（Studio、Blender、3ds Max、Maya）"),
			Button(TAttribute<FText>::CreateLambda([] { return FText::FromString(FOKStudioSettings::ViewSchemeName(FOKStudioSettings::Get().ViewScheme)); }),
				[this] { RunCommand(TEXT("view.scheme")); }, 0.f, 18.f, false, 10.f),
			[] { FOKStudioSettings::Get().ViewScheme = 0; FOKStudioSettings::Get().Save(); });
		Setting(TEXT("繞行速度"), TEXT("拖動視窗時每像素轉幾度"), Number(&S.OrbitSpeed, 0.05f, 2.f, 0.01f), [] { FOKStudioSettings::Get().OrbitSpeed = 0.3f; });
		Setting(TEXT("平移速度"), TEXT("中鍵平移的倍率"), Number(&S.PanSpeed, 0.1f, 5.f, 0.05f), [] { FOKStudioSettings::Get().PanSpeed = 1.f; });
		Setting(TEXT("縮放速度"), TEXT("滾輪縮放的倍率"), Number(&S.ZoomSpeed, 0.1f, 5.f, 0.05f), [] { FOKStudioSettings::Get().ZoomSpeed = 1.f; });
		Setting(TEXT("飛行速度 cm/秒"), TEXT("自由飛行時 W A S D Q E 的速度"), Number(&S.FlySpeed, 10.f, 3000.f, 10.f), [] { FOKStudioSettings::Get().FlySpeed = 300.f; });
		Setting(TEXT("自由飛行"), TEXT("開啟後按住右鍵是轉鏡頭，W A S D Q E 移動"), CheckBox(TEXT("開"), [] { return FOKStudioSettings::Get().bFlyMode; }, [](bool B) { FOKStudioSettings::Get().bFlyMode = B; FOKStudioSettings::Get().Save(); }), [] { FOKStudioSettings::Get().bFlyMode = false; });
		Setting(TEXT("Gizmo 大小"), TEXT("移動、旋轉、縮放把手的螢幕大小倍率"), Number(&S.GizmoScale, 0.3f, 4.f, 0.05f), [] { FOKStudioSettings::Get().GizmoScale = 1.f; });
		Setting(TEXT("控制點大小"), TEXT("畫面上 FK 骨點、IK 點的大小倍率（也是點選範圍）"), Number(&S.PointScale, 0.3f, 4.f, 0.05f), [] { FOKStudioSettings::Get().PointScale = 1.f; });
		Setting(TEXT("吸附：移動 cm"), TEXT("吸附開啟或按住 Ctrl 時，移動的步進"), Number(&S.SnapMove, 0.1f, 1000.f, 0.5f), [] { FOKStudioSettings::Get().SnapMove = 10.f; });
		Setting(TEXT("吸附：旋轉 度"), TEXT("吸附時旋轉的步進"), Number(&S.SnapRotate, 0.5f, 90.f, 0.5f), [] { FOKStudioSettings::Get().SnapRotate = 15.f; });
		Setting(TEXT("吸附：縮放"), TEXT("吸附時縮放的步進"), Number(&S.SnapScale, 0.01f, 1.f, 0.01f), [] { FOKStudioSettings::Get().SnapScale = 0.1f; });
		break;
	case 2:
		Setting(TEXT("自動備份間隔（分）"), TEXT("0 關閉；拖動、載入、播放、輸出中會延後"), Spin([] { return float(FOKStudioSettings::Get().BackupMinutes); }, [](float V) { FOKStudioSettings::Get().BackupMinutes = FMath::Max(0, FMath::RoundToInt(V)); FOKStudioSettings::Get().Save(); }, 0.f, 120.f, 1.f), [] { FOKStudioSettings::Get().BackupMinutes = 5; });
		Setting(TEXT("保留份數"), TEXT("超過的舊備份會刪掉"), Spin([] { return float(FOKStudioSettings::Get().BackupKeep); }, [](float V) { FOKStudioSettings::Get().BackupKeep = FMath::Max(1, FMath::RoundToInt(V)); FOKStudioSettings::Get().Save(); }, 1.f, 100.f, 1.f), [] { FOKStudioSettings::Get().BackupKeep = 10; });
		Setting(TEXT("備份資料夾"), TEXT("Saved/OKStudio/Backup"), Button(FText::FromString(TEXT("開資料夾")), [] { IFileManager::Get().MakeDirectory(*UOKStudioGame::BackupDirectory(), true); FPlatformProcess::ExploreFolder(*UOKStudioGame::BackupDirectory()); }, 0.f, 18.f), nullptr);
		break;
	case 3:
	{
		// One list per kind of resource (HS2Studio6 资源目录): the folders the browser lists besides its fixed ones.
		auto Roots = [this, &Body, &S](const TCHAR* Title, TArray<FString> FOKStudioSettings::* List)
		{
			Body->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 0.f)[OKStudioStyle::Label(FText::FromString(Title), 10.f, TextSoft())];
			for (int32 I = 0; I < (S.*List).Num(); ++I)
				Body->AddSlot().AutoHeight().Padding(0.f, 1.f)
				[
					SNew(SHorizontalBox)
					+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString((S.*List)[I]), 10.f)]
					+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("移除")), [this, I, List] { FOKStudioSettings& X = FOKStudioSettings::Get(); if ((X.*List).IsValidIndex(I)) (X.*List).RemoveAt(I); X.Save(); DeferFloat(TEXT("settings")); }, 40.f, 18.f)]
				];
			Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
				[SNew(SBox).HeightOverride(18.f)[SNew(SEditableTextBox).Style(&TextBoxStyle()).HintText(FText::FromString(TEXT("輸入資料夾路徑後按 Enter 加入")))
					.OnTextCommitted_Lambda([this, List](const FText& T, ETextCommit::Type C)
					{
						const FString Dir = T.ToString().TrimStartAndEnd().TrimQuotes();
						if (C != ETextCommit::OnEnter || Dir.IsEmpty()) return;
						if (!FPaths::DirectoryExists(Dir)) { SetStatus(TEXT("沒有這個資料夾：") + Dir); return; }
						(FOKStudioSettings::Get().*List).AddUnique(Dir);
						FOKStudioSettings::Get().Save();
						DeferFloat(TEXT("settings"));
					})]];
		};
		Roots(TEXT("角色卡瀏覽器（Content/CharacterCards 與遊戲的 UserData/chara 一定會列）"), &FOKStudioSettings::CardRoots);
		Roots(TEXT("場景卡 .okscene／場景卡 PNG（UserData/Studio/scene 與遊戲的 KStudio 場景一定會列；場景瀏覽器左邊 ★ 開啟）"), &FOKStudioSettings::SceneRoots);
		Roots(TEXT("外部音源 .ogg／.wav（UserData/audio 一定會列）"), &FOKStudioSettings::AudioRoots);
		Roots(TEXT("姿勢庫 .dat（UserData/Studio/pose 一定會列；存姿勢仍存到那裡）"), &FOKStudioSettings::PoseRoots);
		Roots(TEXT("背景圖 .png（基礎庫與 UserData/Studio/bg 一定會列）"), &FOKStudioSettings::BgRoots);
		Roots(TEXT("前景框 .png（基礎庫與 UserData/Studio/frame 一定會列）"), &FOKStudioSettings::FrameRoots);
		break;
	}
	case 4:
	case 5:
	{
		const bool bEdit = SettingsTab == 4;
		const TArray<FString> Conflicts = S.Conflicts();
		if (bEdit && Conflicts.Num())
			Body->AddSlot().AutoHeight()[SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(FLinearColor(1.f, .5f, .4f)).AutoWrapText(true).Text(FText::FromString(TEXT("衝突：") + FString::Join(Conflicts, TEXT("；"))))];
		if (bEdit)
			Body->AddSlot().AutoHeight().Padding(0.f, 2.f)[Button(FText::FromString(TEXT("全部快捷鍵恢復預設")), [this] { FOKStudioSettings::Get().Bindings.Reset(); FOKStudioSettings::Get().Save(); DeferFloat(TEXT("settings")); }, 0.f, 18.f)];
		for (const FString& Id : CommandOrder)
		{
			const FCommand* C = Commands.Find(Id);
			const FString Keys = S.BindingOf(Id);
			if (!C || (!bEdit && Keys.IsEmpty()) || (!Show(C->Label) && !Show(Id) && !Show(Keys))) continue;
			TSharedRef<SHorizontalBox> Line = SNew(SHorizontalBox)
				+ SHorizontalBox::Slot().FillWidth(0.4f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(C->Label), 10.f)]
				+ SHorizontalBox::Slot().FillWidth(0.3f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(Id), 9.f, TextHint())];
			if (bEdit)
			{
				Line->AddSlot().FillWidth(0.3f)[Button(FText::FromString(RebindingId == Id ? FString(TEXT("按新按鍵…（Esc 取消）")) : (Keys.IsEmpty() ? FString(TEXT("（未綁定）")) : Keys)),
					[this, Id] { RebindingId = Id; DeferFloat(TEXT("settings")); }, 0.f, 18.f, RebindingId == Id, 10.f, Input())];
				Line->AddSlot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("清除")), [this, Id] { FOKStudioSettings::Get().Bindings.Add(Id, FString()); FOKStudioSettings::Get().Save(); DeferFloat(TEXT("settings")); }, 34.f, 18.f, false, 9.f)];
				Line->AddSlot().AutoWidth().Padding(2.f, 0.f, 0.f, 0.f)[Button(FText::FromString(TEXT("預設")), [this, Id] { FOKStudioSettings::Get().Bindings.Remove(Id); FOKStudioSettings::Get().Save(); DeferFloat(TEXT("settings")); }, 34.f, 18.f, false, 9.f)];
			}
			else Line->AddSlot().FillWidth(0.3f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(Keys), 10.f, TextSoft())];
			Body->AddSlot().AutoHeight().Padding(0.f, 1.f)[Line];
		}
		break;
	}
	case 6: ModHotkeySettings(Body, Find); break;
	default: break;
	}
	return SNew(SVerticalBox)
		+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 0.f, 0.f, 4.f)
		[
			SNew(SBox).HeightOverride(20.f)
			[SNew(SEditableTextBox).Style(&TextBoxStyle()).HintText(FText::FromString(TEXT("搜尋設定或快捷鍵"))).Text(FText::FromString(SettingsSearch))
				.OnTextCommitted_Lambda([this](const FText& T, ETextCommit::Type) { SettingsSearch = T.ToString(); DeferFloat(TEXT("settings")); })]
		]
		+ SVerticalBox::Slot().FillHeight(1.f)
		[
			SNew(SHorizontalBox)
			+ SHorizontalBox::Slot().AutoWidth().Padding(0.f, 0.f, 6.f, 0.f)[Menu]
			+ SHorizontalBox::Slot().FillWidth(1.f)[SNew(SBorder).BorderImage(Brush(ListArea())).Padding(4.f)[SNew(SScrollBox) + SScrollBox::Slot()[Body]]]
		];
}

// --- MMD Director & Settings (MMDD / KKVMDPlay / VNGE) ---

TSharedRef<SWidget> SOKStudioPanel::BuildMmdDirector()
{
	TSharedRef<SVerticalBox> Body = SNew(SVerticalBox);
	auto SectionHeader = [](const FString& Title)
	{
		return SNew(SBorder).BorderImage(Brush(FLinearColor(0.12f, 0.22f, 0.38f, 0.95f))).Padding(FMargin(6.f, 3.f))
			[OKStudioStyle::Label(FText::FromString(Title), 11.f, FLinearColor(0.95f, 0.98f, 1.f))];
	};

	// 1. MMD Transport & Timeline Sync
	Body->AddSlot().AutoHeight().Padding(0.f, 0.f, 0.f, 3.f)[SectionHeader(TEXT("一、MMD 播放與時間軸總控（動作＋鏡頭同步）"))];
	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.4f).Padding(0.f, 0.f, 2.f, 0.f)
		[
			Button(TAttribute<FText>::CreateLambda([this]
			{
				return FText::FromString(Game.IsValid() && Game->bTimelinePlaying ? TEXT("■ 暫停 MMD") : TEXT("▶ 播放 MMD"));
			}), Cmd(TEXT("timeline.play")), 0.f, 24.f, TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->bTimelinePlaying; }), 11.f)
		]
		+ SHorizontalBox::Slot().FillWidth(0.8f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("|< 開頭")), Cmd(TEXT("timeline.first")), 0.f, 24.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(0.7f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("-1 幀")), Cmd(TEXT("timeline.prev")), 0.f, 24.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(0.7f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("+1 幀")), Cmd(TEXT("timeline.next")), 0.f, 24.f, false, 10.f)]
		+ SHorizontalBox::Slot().FillWidth(0.8f)[Button(FText::FromString(TEXT("結尾 >|")), Cmd(TEXT("timeline.last")), 0.f, 24.f, false, 10.f)]
	];

	Body->AddSlot().AutoHeight().Padding(2.f, 2.f)
	[
		OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this]
		{
			if (!Game.IsValid() || !Game->Document) return FText::GetEmpty();
			const float T = Game->TimelineTime, D = FMath::Max(Game->Document->Duration, 0.01f);
			return FText::FromString(FString::Printf(TEXT("進度：%.2f / %.2f 秒　｜　幀：%d / %d (30 fps)"),
				T, D, FMath::RoundToInt(T * 30.f), FMath::RoundToInt(D * 30.f)));
		}), 10.f, FLinearColor(0.85f, 0.95f, 1.f))
	];

	Body->AddSlot().AutoHeight().Padding(2.f, 2.f)
	[
		SNew(SBox).HeightOverride(20.f)
		[
			SNew(SSlider)
			.Value_Lambda([this]
			{
				if (!Game.IsValid() || !Game->Document) return 0.f;
				return FMath::Clamp(Game->TimelineTime / FMath::Max(Game->Document->Duration, 0.01f), 0.f, 1.f);
			})
			.OnMouseCaptureBegin_Lambda([this]
			{
				if (!Game.IsValid()) return;
				bMmdScrubWasPlaying = Game->bTimelinePlaying;
				Game->bUserDragging = true;
				Game->bTimelinePlaying = false;
				Game->StopSceneAudio();
			})
			.OnMouseCaptureEnd_Lambda([this]
			{
				if (!Game.IsValid()) { bMmdScrubWasPlaying = false; return; }
				Game->bUserDragging = false;
				if (bMmdScrubWasPlaying)
				{
					bMmdScrubWasPlaying = false;
					Game->bTimelinePlaying = true;
					Game->UpdateSceneAudio();
				}
			})
			.OnValueChanged_Lambda([this](float V)
			{
				if (!Game.IsValid() || !Game->Document) return;
				ScrubTo(V * FMath::Max(Game->Document->Duration, 0.01f));
			})
		]
	];

	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("倍速")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f)[SNew(SBox).WidthOverride(52.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? Game->TimelineSpeed : 1.f; }, [this](float V) { if (Game.IsValid()) Game->TimelineSpeed = FMath::Clamp(V, 0.05f, 4.f); }, 0.05f, 4.f, 0.05f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("0.5x")), [this] { if (Game.IsValid()) Game->TimelineSpeed = 0.5f; }, 34.f, 18.f, false, 9.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("1.0x")), [this] { if (Game.IsValid()) Game->TimelineSpeed = 1.0f; }, 34.f, 18.f, false, 9.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("2.0x")), [this] { if (Game.IsValid()) Game->TimelineSpeed = 2.0f; }, 34.f, 18.f, false, 9.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f)
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("總長(秒)")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 0.f, 0.f)[SNew(SBox).WidthOverride(56.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() && Game->Document ? Game->Document->Duration : 10.f; }, [this](float V) { if (Game.IsValid() && Game->Document) { Game->Document->Duration = FMath::Max(V, 0.1f); Changed(); } }, 0.1f, 3600.f, 0.5f)]]
	];

	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
		[
			OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this]
			{
				if (!Game.IsValid() || !Game->Document || Game->Document->SoundFile.IsEmpty()) return FText::FromString(TEXT("音樂：（無音軌）"));
				return FText::FromString(FString::Printf(TEXT("音樂：%s"), *FPaths::GetCleanFilename(Game->Document->SoundFile)));
			}), 9.5f, FLinearColor(0.65f, 0.95f, 0.75f))
		]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f).VAlign(VAlign_Center)[CheckBox(TEXT("靜音"), [this] { return Game.IsValid() && Game->bMuteSound; }, [this](bool B) { if (Game.IsValid()) { Game->bMuteSound = B; Game->UpdateSceneAudio(); } })]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 2.f, 0.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("音量")), 9.5f)]
		+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(44.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? Game->SoundVolume : 1.f; }, [this](float V) { if (Game.IsValid()) { Game->SoundVolume = FMath::Clamp(V, 0.f, 2.f); Game->UpdateSceneAudio(); } }, 0.f, 2.f, 0.05f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 2.f, 0.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("延遲(s)")), 9.5f)]
		+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(48.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() && Game->Document ? Game->Document->SoundDelay : 0.f; }, [this](float V) { if (Game.IsValid() && Game->Document) { Game->Document->SoundDelay = V; Game->StopSceneAudio(); Game->UpdateSceneAudio(); Changed(); } }, -60.f, 60.f, 0.05f)]]
	];

	// 2. MMD System Camera
	Body->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 3.f)[SectionHeader(TEXT("二、MMD 系統鏡頭控制與補償（MMDD Camera）"))];
	Body->AddSlot().AutoHeight().Padding(2.f, 1.f)
	[
		OKStudioStyle::Label(TAttribute<FText>::CreateLambda([this]
		{
			if (!Game.IsValid() || !Game->Document) return FText::GetEmpty();
			const int32 ActiveId = Game->Document->ActiveCamera;
			const FOKSceneObject* ActiveCam = Game->Document->Find(ActiveId);
			const int32 MmdId = Game->FindMmdCameraId(false);
			const FOKSceneObject* MmdCam = Game->Document->Find(MmdId);
			const FOKSceneTrack* Track = MmdCam ? Game->Document->TrackOf(MmdId) : nullptr;
			const int32 Keys = Track ? Track->Keys.Num() : 0;
			if (ActiveCam && ActiveCam->Kind == EOKSceneObjectKind::Camera)
			{
				const FVector Pos = ActiveCam->Transform.GetLocation() + Game->MmdCameraOffset;
				const float Fov = FMath::Clamp(ActiveCam->Camera.Fov + Game->MmdCameraFovOffset, 5.f, 170.f);
				return FText::FromString(FString::Printf(TEXT("目前鏡頭：%s (#%d)%s｜關鍵幀：%d｜FOV：%.1f°｜XYZ：(%.0f, %.0f, %.0f)"),
					*ActiveCam->Name, ActiveCam->Id, Game->bLockActiveCamera ? TEXT(" [已鎖定]") : TEXT(""),
					Keys, Fov, Pos.X, Pos.Y, Pos.Z));
			}
			return FText::FromString(FString::Printf(TEXT("目前鏡頭：自由視角（場景鏡頭：%s，共 %d 個關鍵幀）"),
				MmdCam ? *MmdCam->Name : TEXT("無"), Keys));
		}), 10.f, FLinearColor(0.95f, 0.9f, 0.65f))
	];

	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.2f).Padding(0.f, 0.f, 2.f, 0.f)
		[
			Button(FText::FromString(TEXT("啟用 MMD 系統鏡頭")), Cmd(TEXT("camera.mmd")), 0.f, 22.f,
				TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->Document && Game->Document->ActiveCamera >= 0 && Game->Document->ActiveCamera == Game->FindMmdCameraId(false); }), 10.f)
		]
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)
		[
			Button(FText::FromString(TEXT("切換自由視角")), Cmd(TEXT("camera.free")), 0.f, 22.f,
				TAttribute<bool>::CreateLambda([this] { return Game.IsValid() && Game->Document && Game->Document->ActiveCamera < 0; }), 10.f)
		]
		+ SHorizontalBox::Slot().FillWidth(0.9f)
		[
			Button(FText::FromString(TEXT("選取鏡頭物件")), [this]
			{
				if (!Game.IsValid()) return;
				const int32 CamId = Game->FindMmdCameraId(false);
				if (CamId >= 0) { Game->Select(CamId); LocateSelection(); }
			}, 0.f, 22.f, false, 10.f)
		]
	];

	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		CheckBox(TEXT("鎖定 MMD 系統鏡頭（防止滑鼠拖曳／滾輪誤觸脫離鏡頭）"),
			[this] { return Game.IsValid() && Game->bLockActiveCamera; },
			[this](bool B) { if (Game.IsValid()) Game->bLockActiveCamera = B; })
	];

	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("鏡頭位移 cm")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 1.f, 0.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("X")), 10.f, FLinearColor(1.f, .4f, .4f))]
		+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(52.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? float(Game->MmdCameraOffset.X) : 0.f; }, [this](float V) { if (Game.IsValid()) Game->MmdCameraOffset.X = V; }, -2000.f, 2000.f, 1.f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 1.f, 0.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("Y")), 10.f, FLinearColor(.4f, 1.f, .4f))]
		+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(52.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? float(Game->MmdCameraOffset.Y) : 0.f; }, [this](float V) { if (Game.IsValid()) Game->MmdCameraOffset.Y = V; }, -2000.f, 2000.f, 1.f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 1.f, 0.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("Z(高)")), 10.f, FLinearColor(.5f, .7f, 1.f))]
		+ SHorizontalBox::Slot().AutoWidth()[SNew(SBox).WidthOverride(52.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? float(Game->MmdCameraOffset.Z) : 0.f; }, [this](float V) { if (Game.IsValid()) Game->MmdCameraOffset.Z = V; }, -2000.f, 2000.f, 1.f)]]
		+ SHorizontalBox::Slot().FillWidth(1.f)
		+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("重設補償")), [this] { if (Game.IsValid()) { Game->MmdCameraOffset = FVector::ZeroVector; Game->MmdCameraYawOffset = 0.f; Game->MmdCameraFovOffset = 0.f; } }, 56.f, 18.f, false, 9.f)]
	];

	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("水平旋轉 °")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f)[SNew(SBox).WidthOverride(52.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? Game->MmdCameraYawOffset : 0.f; }, [this](float V) { if (Game.IsValid()) Game->MmdCameraYawOffset = V; }, -180.f, 180.f, 1.f)]]
		+ SHorizontalBox::Slot().AutoWidth().Padding(6.f, 0.f, 0.f, 0.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("FOV 補償 °")), 10.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f)[SNew(SBox).WidthOverride(52.f).HeightOverride(18.f)[Spin([this] { return Game.IsValid() ? Game->MmdCameraFovOffset : 0.f; }, [this](float V) { if (Game.IsValid()) Game->MmdCameraFovOffset = V; }, -60.f, 60.f, 0.5f)]]
		+ SHorizontalBox::Slot().FillWidth(1.f)
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[Button(FText::FromString(TEXT("高-5")), [this] { if (Game.IsValid()) Game->MmdCameraOffset.Z -= 5.f; }, 34.f, 18.f, false, 9.f)]
		+ SHorizontalBox::Slot().AutoWidth().Padding(1.f, 0.f)[Button(FText::FromString(TEXT("高+5")), [this] { if (Game.IsValid()) Game->MmdCameraOffset.Z += 5.f; }, 34.f, 18.f, false, 9.f)]
	];

	// 3. Characters & VMD Motions
	Body->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 3.f)[SectionHeader(TEXT("三、角色 VMD 動作、視線與表情設定"))];
	Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("VMD 檔")), 9.5f, TextSoft())]
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(4.f, 0.f)
		[
			SNew(SBox).HeightOverride(20.f)
			[
				SNew(SEditableTextBox)
				.Font(Font(9.5f))
				.HintText(FText::FromString(TEXT("輸入 .vmd 檔案，或放動作、鏡頭、音樂的資料夾")))
				.Text_Lambda([this] { return FText::FromString(MmdVmdPath); })
				.OnTextChanged_Lambda([this](const FText& T) { MmdVmdPath = T.ToString(); })
				.OnTextCommitted_Lambda([this](const FText& T, ETextCommit::Type Commit)
				{
					MmdVmdPath = T.ToString();
					// A folder lists what is in it below.
					if (FPaths::DirectoryExists(MmdVmdPath.TrimStartAndEnd().TrimQuotes())) DeferFloat(TEXT("mmd"));
					else if (Commit == ETextCommit::OnEnter) RunCommand(TEXT("mmd.vmd"));
				})
			]
		]
		+ SHorizontalBox::Slot().AutoWidth()
		[
			Button(FText::FromString(TEXT("套用至選取")), Cmd(TEXT("mmd.vmd")), 80.f, 20.f, false, 9.5f)
		]
		+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 0.f, 0.f)
		[
			SNew(SBox).Visibility_Lambda([this] { return VmdRunning() ? EVisibility::Visible : EVisibility::Collapsed; })
			[
				Button(FText::FromString(TEXT("取消")), Cmd(TEXT("mmd.vmd.cancel")), 44.f, 20.f, false, 9.5f)
			]
		]
	];
	// What a dance's folder holds, each file with what it can be (U240).
	if (const FString Folder = MmdVmdPath.TrimStartAndEnd().TrimQuotes(); !Folder.IsEmpty() && FPaths::DirectoryExists(Folder))
	{
		TArray<FString> Files;
		for (const TCHAR* Ext : { TEXT("*.vmd"), TEXT("*.wav"), TEXT("*.ogg") })
		{
			TArray<FString> Found;
			IFileManager::Get().FindFiles(Found, *(Folder / Ext), true, false);
			Files.Append(Found);
		}
		if (Files.IsEmpty()) Body->AddSlot().AutoHeight().Padding(2.f, 1.f)[OKStudioStyle::Label(FText::FromString(TEXT("這個資料夾沒有 .vmd、.wav、.ogg")), 9.5f, TextHint())];
		// Three rows and a bit: a full folder scrolls by itself and leaves the cast below in sight (U243).
		TSharedRef<SScrollBox> FileList = SNew(SScrollBox);
		for (const FString& Name : Files)
		{
			const FString Path = Folder / Name;
			const bool bVmd = Name.EndsWith(TEXT(".vmd"), ESearchCase::IgnoreCase);
			TSharedRef<SHorizontalBox> Row = SNew(SHorizontalBox);
			Row->AddSlot().FillWidth(1.f).VAlign(VAlign_Center)[SNew(STextBlock).Font(Font(9.5f)).ColorAndOpacity(OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis).Text(FText::FromString(Name))];
			if (bVmd)
			{
				Row->AddSlot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("當動作")), [this, Path] { RunCommand(TEXT("mmd.vmd"), Path); }, 52.f, 18.f, false, 9.f)];
				Row->AddSlot().AutoWidth()[Button(FText::FromString(TEXT("當鏡頭")), [this, Path] { RunCommand(TEXT("mmd.camera"), Path); }, 52.f, 18.f, false, 9.f)];
			}
			else Row->AddSlot().AutoWidth()[Button(FText::FromString(TEXT("當音樂")), [this, Path] { RunCommand(TEXT("mmd.sound"), Path); }, 52.f, 18.f, false, 9.f)];
			FileList->AddSlot().Padding(2.f, 1.f)[Row];
		}
		if (!Files.IsEmpty()) Body->AddSlot().AutoHeight()[SNew(SBox).MaxDesiredHeight(70.f)[FileList]];
	}
	if (Game.IsValid() && Game->Document)
	{
		int32 CharCount = 0;
		auto LookText = [](EOKSceneLook L) { return L == EOKSceneLook::Fixed ? TEXT("固定") : L == EOKSceneLook::Camera ? TEXT("看鏡頭") : L == EOKSceneLook::Point ? TEXT("注視點") : TEXT("照動畫"); };
		for (const FOKSceneObject& O : Game->Document->Objects)
		{
			if (O.Kind != EOKSceneObjectKind::Character) continue;
			++CharCount;
			const int32 Id = O.Id;
			const FString AnimName = !O.Character.AnimFile.IsEmpty() ? FPaths::GetCleanFilename(O.Character.AnimFile)
				: (O.Character.StudioAnimeNo >= 0 ? FString::Printf(TEXT("Studio %d/%d/%d"), O.Character.StudioAnimeGroup, O.Character.StudioAnimeCategory, O.Character.StudioAnimeNo) : FString(TEXT("（無動作）")));
			Body->AddSlot().AutoHeight().Padding(0.f, 2.f)
			[
				SNew(SBorder).BorderImage(Brush(FLinearColor(0.08f, 0.09f, 0.12f, 0.9f))).Padding(4.f)
				[
					SNew(SVerticalBox)
					+ SVerticalBox::Slot().AutoHeight()
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().FillWidth(1.f).VAlign(VAlign_Center)
						[
							SNew(STextBlock).Font(Font(10.f)).ColorAndOpacity(Game->SelectedId == Id ? FLinearColor(1.f, 0.9f, 0.35f) : OKStudioStyle::Text()).OverflowPolicy(ETextOverflowPolicy::Ellipsis).AddMetaData<FTagMetaData>(TEXT("Ellipsis")).Text(FText::FromString(FString::Printf(TEXT("#%d %s　[%s]"), Id, *O.Name, *AnimName)))
						]
						+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("選取")), [this, Id] { if (Game.IsValid()) { Game->Select(Id); DeferFloat(TEXT("mmd")); } }, 36.f, 18.f, Game->SelectedId == Id, 9.f)]
						+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("套用VMD")), [this, Id] { LoadVmdForCharacter(Id, MmdVmdPath); }, 58.f, 18.f, false, 9.f)]
						+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("換動作")), [this, Id] { if (Game.IsValid()) { Game->Select(Id); SetPage(EPage::Anim); DeferFloat(TEXT("mmd")); } }, 44.f, 18.f, false, 9.f)]
						+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)[Button(FText::FromString(TEXT("骨骼/表情")), [this, Id] { if (Game.IsValid()) { Game->Select(Id); SetPage(EPage::Bones); DeferFloat(TEXT("mmd")); } }, 54.f, 18.f, false, 9.f)]
						+ SHorizontalBox::Slot().AutoWidth()[Button(FText::FromString(TEXT("服裝")), [this, Id] { if (Game.IsValid()) { Game->Select(Id); SetPage(EPage::State); DeferFloat(TEXT("mmd")); } }, 36.f, 18.f, false, 9.f)]
					]
					+ SVerticalBox::Slot().AutoHeight().Padding(0.f, 2.f, 0.f, 0.f)
					[
						SNew(SHorizontalBox)
						+ SHorizontalBox::Slot().AutoWidth().VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("速度")), 9.f, TextSoft())]
						+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f)[SNew(SBox).WidthOverride(44.f).HeightOverride(16.f)[Spin([this, Id] { const FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr; return X ? X->Character.Speed : 1.f; }, [this, Id](float V) { if (FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr) { X->Character.Speed = FMath::Clamp(V, 0.f, 4.f); Changed(); } }, 0.f, 4.f, 0.05f)]]
						+ SHorizontalBox::Slot().AutoWidth().Padding(4.f, 0.f, 0.f, 0.f).VAlign(VAlign_Center)[OKStudioStyle::Label(FText::FromString(TEXT("偏移(s)")), 9.f, TextSoft())]
						+ SHorizontalBox::Slot().AutoWidth().Padding(3.f, 0.f)[SNew(SBox).WidthOverride(62.f).HeightOverride(16.f)[Spin([this, Id] { const FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr; return X ? X->Character.Time : 0.f; }, [this, Id](float V) { if (FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr) { X->Character.Time = V; Changed(); } }, -120.f, 120.f, 0.05f)]]
						+ SHorizontalBox::Slot().FillWidth(1.f)
						+ SHorizontalBox::Slot().AutoWidth().Padding(2.f, 0.f)
						[
							Button(TAttribute<FText>::CreateLambda([this, Id, LookText]
							{
								const FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
								return FText::FromString(FString(TEXT("眼：")) + (X ? LookText(X->Character.EyesLook) : TEXT("")));
							}), [this, Id]
							{
								if (FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr)
								{
									X->Character.EyesLook = EOKSceneLook((uint8(X->Character.EyesLook) + 1) % 3);
									Changed();
								}
							}, 72.f, 16.f, false, 9.f)
						]
						+ SHorizontalBox::Slot().AutoWidth()
						[
							Button(TAttribute<FText>::CreateLambda([this, Id, LookText]
							{
								const FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr;
								return FText::FromString(FString(TEXT("頸：")) + (X ? LookText(X->Character.NeckLook) : TEXT("")));
							}), [this, Id]
							{
								if (FOKSceneObject* X = Game.IsValid() ? Game->Document->Find(Id) : nullptr)
								{
									X->Character.NeckLook = EOKSceneLook((uint8(X->Character.NeckLook) + 1) % 3);
									Changed();
								}
							}, 72.f, 16.f, false, 9.f)
						]
					]
				]
			];
		}
		if (CharCount == 0)
			Body->AddSlot().AutoHeight()[OKStudioStyle::Label(FText::FromString(TEXT("場景中尚無角色")), 10.f, TextSoft())];
	}

	// 4. Keyframe Tracks & Quick Tools
	Body->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 3.f)[SectionHeader(TEXT("四、場景關鍵幀軌道與工具"))];
	if (Game.IsValid() && Game->Document)
	{
		for (const FOKSceneTrack& T : Game->Document->Tracks)
		{
			const FOKSceneObject* ObjPtr = Game->Document->Find(T.ObjectId);
			const FString ObjName = T.ObjectId == UOKSceneDocument::SceneTrackId ? FString(TEXT("場景後製軌道")) : (ObjPtr ? ObjPtr->Name : FString::Printf(TEXT("物件 #%d"), T.ObjectId));
			const float LastTime = T.Keys.Num() ? T.Keys.Last().Time : 0.f;
			Body->AddSlot().AutoHeight().Padding(2.f, 1.f)
			[
				OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("• %s (#%d)：%d 個關鍵幀（0.0s ~ %.2fs）"), *ObjName, T.ObjectId, T.Keys.Num(), LastTime)), 9.5f, TextSoft())
			];
		}
	}
	Body->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("開啟完整時間軸視窗")), Cmd(TEXT("toggle.timeline")), 0.f, 22.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("timeline")); }), 10.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("輸出影片 / MP4…")), Cmd(TEXT("timeline.export")), 0.f, 22.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("export")); }), 10.f)]
		+ SHorizontalBox::Slot().FillWidth(0.8f)[Button(FText::FromString(TEXT("儲存場景")), Cmd(TEXT("scene.save")), 0.f, 22.f, false, 10.f)]
	];

	Body->AddSlot().AutoHeight().Padding(0.f, 6.f, 0.f, 3.f)[SectionHeader(TEXT("五、Timeline 插值轨与 VNGE 联动"))];
	if (Game.IsValid() && Game->Document)
	{
		const FOKSceneVngeData& V = Game->Document->Vnge;
		Body->AddSlot().AutoHeight().Padding(2.f, 1.f)
			[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("• Timeline.dll 连续插值轨：%d 条（全程循环：%s，全局倍速：%.2fx）"),
				Game->Document->TimelineTracks.Num(), Game->Document->bLoopTimeline ? TEXT("开") : TEXT("关"), Game->Document->TimelineSpeed)), 9.5f, TextSoft())];
		Body->AddSlot().AutoHeight().Padding(2.f, 1.f)
			[OKStudioStyle::Label(FText::FromString(FString::Printf(TEXT("• VNGE 演出数据：分幕 %d · 机位 %d · KFA 剪辑 %d · 字幕 %d · 音源 %d · 剧本块 %d"),
				V.Sss.States.Num(), V.Sss.Cameras.Num(), V.Clips.Num(), V.Texts.Num(), V.Sounds.Num(), V.Script.Blocks.Num())), 9.5f, TextSoft())];
	}
	Body->AddSlot().AutoHeight().Padding(0.f, 4.f, 0.f, 2.f)
	[
		SNew(SHorizontalBox)
		+ SHorizontalBox::Slot().FillWidth(1.f).Padding(0.f, 0.f, 2.f, 0.f)[Button(FText::FromString(TEXT("打开曲线编辑器")), Cmd(TEXT("toggle.timeline_curve")), 0.f, 22.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("timeline_curve")); }), 10.f)]
		+ SHorizontalBox::Slot().FillWidth(1.f)[Button(FText::FromString(TEXT("打开 VNGE 工作台")), Cmd(TEXT("toggle.vnge")), 0.f, 22.f, TAttribute<bool>::CreateLambda([this] { return IsFloatOpen(TEXT("vnge_hub")); }), 10.f, On())]
	];

	return SNew(SScrollBox).ScrollBarThickness(FVector2D(4.f, 4.f))
		+ SScrollBox::Slot().Padding(4.f)[Body];
}
