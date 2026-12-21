#include "OKReaderUi.h"
#include "HAL/PlatformProperties.h"
#include "Misc/CommandLine.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"

namespace OKReaderUi
{
	static const TCHAR* Section = TEXT("OK.Reader");
	static const TCHAR* Key = TEXT("UiSet");

	const TArray<FSet>& Sets()
	{
		static const TArray<FSet> All = []()
		{
			TArray<FSet> Out;
			{
				// The interface the reader has shown since 2026-11-18 (Docs/CARD_READER_DREAMGUI.md): the left panel with
				// the tabs, the category rail and the controls, the 3D view in the middle, the drawers on the right.
				FSet& Each = Out.AddDefaulted_GetRef();
				Each.Name = TEXT("classic");
				Each.Label = TEXT("預設介面");
				Each.About = TEXT("左欄分頁與分類、中間 3D 視窗、右欄抽屜（2026-11-18 起的版面）。");
				Each.Content = TEXT("Reader");
				// Its pages are the shared ReaderEditor/pages.json.
				Each.Style = FStyle{ 560.f, 540.f, 440.f, 56.f, -76.f, 104.f };
			}
			{
				// Swiss / International Typographic Style, after the design package of 2026-11-26: a four-region grid
				// (rail / parameters / view / tools), paper and ink with one red, two type sizes, hairlines and no
				// rounding. It carries its own page definitions, which gather the 40 pages into 22.
				FSet& Each = Out.AddDefaulted_GetRef();
				Each.Name = TEXT("swiss");
				Each.Label = TEXT("瑞士風格");
				Each.About = TEXT("四區網格、紙與墨加一點紅、兩級字階、細線無圓角；頁面收斂成 22 頁。");
				Each.Content = TEXT("ReaderSwiss");
				Each.PagesFile = TEXT("ReaderEditor/pages.swiss.json");
				// The grid: rail 127.33 + parameters 430 on the left, tools 278.67 on the right, a 76-high top bar.
				// The left panel is the two left regions, so dragging it in below that would break the grid: its
				// minimum is its designed width and the handle can only widen it.
				// Its buttons are see-through, so dimming the others marks nothing: the entry you are on carries the
				// red wash (design/tokens.json control.tabs activeColor, kept to a wash so the ink label stays readable
				// -- the same reason its TabOn is a wash and not a fill).
				Each.Style = FStyle{ 557.f, 557.f, 279.f, 76.f, -96.f, 127.f, FColor(218, 41, 28, 26), .4f, true, true, 2, FVector2D(84, 112), FVector2D(174, 274), FColor(0, 0, 0, 255), true, true, true };
			}
			{
				FSet& Each = Out.AddDefaulted_GetRef();
				Each.Name = TEXT("industrial");
				Each.Label = TEXT("工業控制台");
				Each.About = TEXT("淺灰面板、亮黃選取標記、深色分隔線與切角按鈕。");
				Each.Content = TEXT("ReaderIndustrial");
				FStyle& Style = Each.Style;
				Style.LeftWidth = 576.f;
				Style.LeftMin = 556.f;
				Style.RightWidth = 328.f;
				Style.CameraBarHeight = 62.f;
				Style.NoticeTop = -82.f;
				Style.RailButtonWidth = 116.f;
				Style.CurrentMark = FColor(255, 250, 0);
				Style.DisabledDim = .45f;
				Style.bNoticeOnPaper = true;
				Style.ActionColumns = 2;
				Style.PickTile = FVector2D(84, 112);
				Style.CardTile = FVector2D(174, 274);
				Style.SelectedFrame = FColor(22, 22, 22);
				Style.bGroupHeadings = true;
				Style.bSpaceHides = true;
			}
			{
				FSet& Each = Out.AddDefaulted_GetRef();
				Each.Name = TEXT("kk");
				Each.Label = TEXT("KK 介面");
				Each.About = TEXT("深紫介面，上方圖示切主分類，左側清單選部位，右側控制預覽。");
				Each.Content = TEXT("ReaderKK");
				Each.PagesFile = TEXT("ReaderEditor/pages.maker.json");
				// Laid where KK's CustomScene lays them (2026-12-21, Docs/READER_MAKER_LAYOUT_20261221.md): icons 64 at
				// (4,4) 72 apart, the second-level list at (4,96) 120 wide, the page at x 148 456 wide, the draw panel 192
				// wide on the right, the outfit selector at x 632, the name at (1108,997).
				Each.Style.LeftWidth = 608.f;
				Each.Style.LeftMin = 548.f;
				Each.Style.RightWidth = 192.f;
				// The original's draw panel starts at y 24 under a 24-high fold button; the interface dropdown, 40 high,
				// does not fit there, so it stands left of the panel, its right edge on the notice's (192 + 12).
				Each.Style.RightTop = 24.f;
				Each.Style.UiSwitchRight = 204.f;
				Each.Style.RailButtonWidth = 112.f;
				Each.Style.CurrentMark = FColor(100, 76, 138);
				Each.Style.DisabledDim = .5f;
				Each.Style.ActionColumns = 1;
				// The notice and progress bar sit in the top-right corner under the interface dropdown, beside the head.
				Each.Style.NoticeTop = -56.f;
				Each.Style.NoticeWidth = 420.f;
				Each.Style.bFloatingLeft = true;
				Each.Style.MakerRailIcon = 64.f;
				Each.Style.MakerRailGap = 8.f;
				Each.Style.MakerRailTextSlot = 96.f;
				Each.Style.MakerSubHeight = 32.f;
				Each.Style.MakerSubGap = 8.f;
				Each.Style.PageSpacing = 0.f;
				Each.Style.CaptionWidth = 160.f;
				// sldTemp: caption 156-316, slider 324-468, value 492-532, reset 542-596 in the 148-604 window.
				Each.Style.RowGap = 8.f;
				Each.Style.RowInset = 8.f;
				Each.Style.RowValueWidth = 40.f;
				Each.Style.RowValueGap = 16.f;
				Each.Style.RowResetWidth = 66.f;	// 「Reset」 (原文) on one line; 54 broke it into Res／et
				Each.Style.RowResetGap = 2.f;
				Each.Style.bStackRowCaptions = true;
				// CvsDraw's lines: a name 20, a drop-down group or slider 24, a check box 20, no spacing.
				Each.Style.RightCaptionHeight = 20.f;
				Each.Style.RightControlHeight = 24.f;
				Each.Style.RightToggleHeight = 20.f;
				Each.Style.OutfitX = 632.f;
				Each.Style.NamePlateX = 1108.f;
				Each.Style.CameraBarEnd = 1100.f;
				Each.Style.bMakerLayout = true;
				Each.Style.PickTile = FVector2D(84, 112);
				Each.Style.CardTile = FVector2D(174, 274);
				Each.Style.SelectedFrame = FColor(202, 173, 255);
			}
			{
				FSet& Each = Out.AddDefaulted_GetRef();
				Each.Name = TEXT("kks");
				Each.Label = TEXT("KKS 介面");
				Each.About = TEXT("淺青介面，上方圖示切主分類，左側清單選部位，右側控制預覽。");
				Each.Content = TEXT("ReaderKKS");
				Each.PagesFile = TEXT("ReaderEditor/pages.maker.json");
				// Laid where KKS's CustomScene lays them (2026-12-21, Docs/READER_MAKER_LAYOUT_20261221.md): icons 72
				// touching at (4,4), the second-level list at (4,96) 124 wide, the page at x 148 456 wide, the draw panel
				// 230 wide from y 48 to 1050, the outfit selector at x 632, the name at (1108,997).
				Each.Style.LeftWidth = 608.f;
				Each.Style.LeftMin = 556.f;
				Each.Style.RightWidth = 230.f;
				Each.Style.RightTop = 48.f;
				Each.Style.RightBottom = 30.f;
				Each.Style.CameraBarHeight = 62.f;
				// The notice and progress bar sit in the top-right corner under the interface dropdown, beside the head.
				Each.Style.NoticeTop = -56.f;
				Each.Style.NoticeWidth = 420.f;
				Each.Style.bFloatingLeft = true;
				Each.Style.RailButtonWidth = 106.f;
				Each.Style.CurrentMark = FColor(121, 216, 202);
				Each.Style.DisabledDim = .5f;
				Each.Style.bNoticeOnPaper = true;
				Each.Style.ActionColumns = 1;
				Each.Style.MakerRailIcon = 72.f;
				Each.Style.MakerRailGap = 0.f;
				// The original's BGM toggle is 104 wide and ends at x 612, past its own page window's 604: here the
				// panel's inside ends at 604, so the slot is 92 or it wraps onto a second row.
				Each.Style.MakerRailTextSlot = 92.f;
				Each.Style.MakerSubHeight = 32.f;
				Each.Style.MakerSubGap = 8.f;
				Each.Style.PageSpacing = 0.f;
				Each.Style.CaptionWidth = 160.f;
				// sldTemp, as KK: caption 156-316, slider 324-468, value 492-532, reset 542-596.
				Each.Style.RowGap = 8.f;
				Each.Style.RowInset = 8.f;
				Each.Style.RowValueWidth = 40.f;
				Each.Style.RowValueGap = 16.f;
				Each.Style.RowResetWidth = 66.f;	// 「Reset」 (原文) on one line; 54 broke it into Res／et
				Each.Style.RowResetGap = 2.f;
				Each.Style.bStackRowCaptions = true;
				// CvsDraw's lines: a name 20, a drop-down group or slider 24, a check box 20, no spacing.
				Each.Style.RightCaptionHeight = 20.f;
				Each.Style.RightControlHeight = 24.f;
				Each.Style.RightToggleHeight = 20.f;
				Each.Style.OutfitX = 632.f;
				Each.Style.NamePlateX = 1108.f;
				Each.Style.CameraBarEnd = 1100.f;
				Each.Style.PickTile = FVector2D(84, 112);
				Each.Style.CardTile = FVector2D(174, 274);
				Each.Style.SelectedFrame = FColor(37, 116, 104);
				Each.Style.bGroupHeadings = true;
				Each.Style.bSpaceHides = true;
				Each.Style.bMakerLayout = true;
			}
			{
				// The character editor shell of the UI handoff of 2026-12-20 (E:/OpenKoikatsu/ref/UI_handoff_20261220.zip,
				// Docs/DEPLOY_REPORT_UI_20261221.md): KK's maker layout -- eight tiles on top, the page on the left, the
				// tools on the right -- in the Swiss paper / ink / red. Its routes are pages.swiss.json's name_ids, and its
				// face is pages.maker.json's 18 pages, one per face tab (pages.swisseditor.json, 2026-12-21). The page
				// region is 604 wide and the right panel 192, both fixed by the shell.
				FSet& Each = Out.AddDefaulted_GetRef();
				Each.Name = TEXT("swisseditor");
				Each.Label = TEXT("瑞士人物編輯器");
				Each.About = TEXT("上方八格主分類、左側子頁與參數、右側確認操作面板；紙與墨加一點紅（2026-12-20 交接包）。");
				Each.Content = TEXT("Custom");
				Each.PagesFile = TEXT("ReaderEditor/pages.swisseditor.json");
				FStyle& Style = Each.Style;
				Style.LeftWidth = 604.f;
				Style.LeftMin = 604.f;
				Style.RightWidth = 192.f;
				Style.CameraBarHeight = 62.f;
				Style.NoticeTop = -84.f;
				Style.RailButtonWidth = 127.f;
				Style.CurrentMark = FColor(218, 41, 28, 26);
				Style.DisabledDim = .4f;
				Style.bNoticeOnPaper = true;
				Style.bDrawersOpen = true;
				// 192 wide: one action a row, or the long labels paint over their neighbour.
				Style.ActionColumns = 1;
				Style.PickTile = FVector2D(84, 112);
				Style.CardTile = FVector2D(174, 274);
				Style.SelectedFrame = FColor(0, 0, 0, 255);
				Style.bGroupHeadings = true;
				Style.bEditorShell = true;
				// The notice under the outfit bar covered her head and the camera bar her feet (2026-12-21): stand back.
				Style.FrameDistance = 1.3f;
				// She stood in the middle of the window, half behind the 604-wide page (2026-12-21): in the middle of the view.
				Style.bCenterInView = true;
				// Its face is the maker's 18 pages, one per face tab (pages.swisseditor.json).
				Style.bMakerFacePages = true;
				// The interface dropdown sat on the right panel's title: left of the panel, in the 3D view's top corner.
				Style.UiSwitchRight = 204.f;
			}
			{
				// No DreamGUI screen at all: the controller's own UMG gallery stays drawn, which is what -LegacyReader
				// has always given. Kept for comparing against the others.
				FSet& Each = Out.AddDefaulted_GetRef();
				Each.Name = TEXT("legacy");
				Each.Label = TEXT("舊版 UMG");
				Each.About = TEXT("最早的 UMG 畫面（UOKGalleryWidget），留著做對照。");
			}
			return Out;
		}();
		return All;
	}

	const FSet* Find(const FString& Name)
	{
		if (Name.IsEmpty()) return nullptr;
		for (const FSet& Each : Sets()) if (Each.Name.Equals(Name, ESearchCase::IgnoreCase)) return &Each;
		return nullptr;
	}

	// The choice lives in a file of the reader's own, NOT in GameUserSettings.ini. Measured in the package on
	// 2026-11-28: the choice was written there, the file on disk did carry it after the game closed, and the next
	// launch came up on the default with the section gone -- a probe section planted beside it disappeared too,
	// while the two sections the running gallery rewrites every frame survived and hid the wipe. The cause is in
	// the engine: UGameUserSettings::ValidateSettings() calls `GConfig->FindBranch(FName("GameUserSettings"),
	// ...)->Delete()` when the version does not validate, which empties the whole file, every section in it, not
	// just its own. In the editor it validates, which is why saving had always looked like it worked.
	// GConfig cannot own this file either: a file it picks up through Find() is marked NoSave, so it would read
	// and never write. Hence FFileHelper, one line, read and written here.
	const FString& StorePath()
	{
		static const FString Path = FPaths::Combine(FPaths::GeneratedConfigDir(),
			ANSI_TO_TCHAR(FPlatformProperties::PlatformName()), TEXT("OKReaderUi.ini"));
		return Path;
	}

	FString SavedName()
	{
		FString Text;
		if (FFileHelper::LoadFileToString(Text, *StorePath()))
		{
			FString Name;
			if (FParse::Value(*Text, TEXT("UiSet="), Name) && !Name.IsEmpty()) return Name;
		}
		// Up to 2026-11-28 the choice was kept in GameUserSettings.ini: honour what is still there (the editor
		// keeps its copy), so a machine that had chosen a set does not silently fall back to the default.
		FString Legacy;
		if (GConfig) GConfig->GetString(Section, Key, Legacy, GGameUserSettingsIni);
		return Legacy;
	}

	void Save(const FString& Name)
	{
		const FString Text = FString::Printf(TEXT("[%s]") LINE_TERMINATOR TEXT("%s=%s") LINE_TERMINATOR, Section, Key, *Name);
		FFileHelper::SaveStringToFile(Text, *StorePath());
	}

	// Null until the first Active(); then the set in use, which only Use() moves.
	static const FSet* GActive = nullptr;

	const FSet& Active()
	{
		if (GActive) return *GActive;
		const FSet& Chosen = []() -> const FSet&
		{
			const TArray<FSet>& All = Sets();
			FString Wanted;
			const TCHAR* Where = TEXT("");
			if (FParse::Value(FCommandLine::Get(), TEXT("-ReaderUI="), Wanted) && !Wanted.IsEmpty())
			{
				Where = TEXT("-ReaderUI=");
			}
			else if (FParse::Param(FCommandLine::Get(), TEXT("LegacyReader")))
			{
				// The flag that predates the sets, and what the launcher still passes.
				Wanted = TEXT("legacy");
				Where = TEXT("-LegacyReader");
			}
			else if (!(Wanted = SavedName()).IsEmpty())
			{
				Where = TEXT("the saved choice");
			}
			if (Wanted.IsEmpty()) return All[0];
			if (const FSet* Found = Find(Wanted))
			{
				UE_LOG(LogTemp, Log, TEXT("ok.ReaderUI: %s (%s)"), *Found->Name, Where);
				return *Found;
			}
			// A name no set has: say so and open the default, rather than leave the reader with nothing drawn.
			FString Names;
			for (const FSet& Each : All) Names += (Names.IsEmpty() ? TEXT("") : TEXT(", ")) + Each.Name;
			UE_LOG(LogTemp, Warning, TEXT("ok.ReaderUI: no UI set named \"%s\" (%s); opening %s. There are: %s"),
				*Wanted, Where, *All[0].Name, *Names);
			return All[0];
		}();
		GActive = &Chosen;
		return Chosen;
	}

	bool Use(const FString& Name)
	{
		const FSet* Found = Find(Name);
		if (!Found) return false;
		Active();	// resolve the startup choice first, so GActive is never set before it was read
		GActive = Found;
		return true;
	}

	FString ActiveName() { return Active().Name; }
}
