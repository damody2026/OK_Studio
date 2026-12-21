#pragma once
#include "CoreMinimal.h"

// Which interface the card reader shows: one of several UI sets, picked at startup and switchable while it runs.
//
// A set is a whole widget tree of its own, not a skin applied to one tree: it names the DreamGUI screen asset and the
// control assets that screen builds its rows from (/Game/UI/<Content>/...), the few layout numbers the C++ keeps
// outside the .dui, and, when it wants its own information architecture, its own page definition file. Everything else
// -- the mirroring of the controller's UMG controls, the pages, the progress bar, the game MCP -- is shared, so a set
// costs a .dui tree and an entry in Sets(), not a copy of UOKReaderScreen.
//
// "legacy" is the one set with no DreamGUI screen: it leaves the controller's own UMG gallery (UOKGalleryWidget) drawn,
// which is what -LegacyReader has always done.
//
// Docs/READER_UI_SETS.md says how the switch works and how to add a set.
namespace OKReaderUi
{
	// The numbers the screen's C++ needs and the .dui cannot give it (it lays the panels out against the viewport).
	// Design pixels on a 1080-high screen, as everywhere in the reader's interface.
	struct FStyle
	{
		// The left panel's width when the screen opens, and how far in it can be dragged.
		float LeftWidth = 560.f;
		float LeftMin = 540.f;
		// The right panel, which is not resizable.
		float RightWidth = 440.f;
		// The bar over the 3D view, and where the notice hangs under it with no progress bar up.
		float CameraBarHeight = 56.f;
		float NoticeTop = -76.f;
		// The category rail's buttons (the .dui gives the rail host its own width; the buttons fill it).
		float RailButtonWidth = 104.f;
		// The wash painted on the rail entry and the second-level entry you are on. Transparent (the default) means
		// the set marks the current entry by dimming the others alone, which is enough where the buttons are filled
		// and nothing at all where they are see-through: see PaintEntry in OKReaderScreen.cpp.
		FColor CurrentMark = FColor(0, 0, 0, 0);
		// How far a control is dimmed while it takes no input. 1 (the default) leaves it to the control's own
		// disabled colours, which is what the filled sets want; a set whose controls are see-through has no such
		// colour to show -- its label keeps its ink and a dead control looks live -- so it dims the whole control.
		// UOKDreamControl::Sync.
		float DisabledDim = 1.f;
		// The panels are light, so the reports under the camera bar are drawn in this set's own ink and red instead
		// of the controller's cyan / yellow / orange / green, which were chosen to read on a dark interface.
		bool bNoticeOnPaper = false;
		// The right panel's drawers when the screen opens. Folded (the default) shows their titles alone, which is
		// how the reader has always drawn them; open shows the tools themselves, the way KK1's right column does
		// (Saved/Incoming/okstudio-ui-swiss/UI-RESET/docs/KK-TOOLPANEL.md). Either way the titles still fold them.
		bool bDrawersOpen = false;
		// How many of the editor's own actions (載入3D, 另存新檔, ...) share a row at the bottom of the right panel.
		// Three fits a 440-wide panel; a narrower one needs fewer, or the long labels overrun their third and paint
		// over the neighbour -- which only shows where the buttons are see-through (2026-11-28, the Swiss set).
		int32 ActionColumns = 3;
		// One tile of a picture picker (髮型, 配件欄 N, 眼睛貼圖...), with its caption under its thumbnail. The set's
		// .dui tile (Controls/PickTile.dui) must be drawn to the same size -- the picture inside it does not shrink
		// with the slot. The package asks for 54 and no caption at all (design/tokens.json control.grid); the reader
		// keeps the caption, because two mod thumbnails of the same hairstyle are told apart by their names.
		FVector2D PickTile = FVector2D(112, 150);
		// One card of the card wall (人物卡總欄), picture over name. Same contract as PickTile: the set's
		// Controls/CardTile.dui has to be drawn to this size. The package's wall is six across a whole screen
		// (design/tokens.json control.card); this one lives in the left panel, so a set picks what fills its column.
		FVector2D CardTile = FVector2D(156, 252);
		// The frame round the tile the card has on. Transparent (the default) leaves the mark to the ▶ in front of the
		// caption, which is what the dark set has always shown; a set that would rather point at the tile itself puts
		// this 2px frame round it (design/tokens.json control.grid.selectedBorder) and keeps the ▶ as well.
		FColor SelectedFrame = FColor(0, 0, 0, 0);
		// Headings down a long mirrored list: where several rows in a row share the name before their caption's first
		// ／ (物理／頭髮（後髮）, 物理／飾品 1, ... then 臉部／肌肋強度), the set with this on draws that name once, on a
		// hairline, before the run. The page definitions cannot say it -- items take no section field, measured in the
		// package's docs/PAGES-VALIDATION.md -- so it is read off the captions. Needs Controls/Section.dui in the set.
		bool bGroupHeadings = false;
		// The page that opens slides 24 design pixels in from the left and fades up, and its first rows fade in one
		// after another (UOKReaderScreen::PlayPageIn). Only opacity and the render offset move -- never a size, an
		// anchor or a text -- so nothing is laid out again and nothing waits for the animation: the next thing you
		// press lands on the frame you press it, and a page that opens while the frames are slow opens at once.
		bool bMotion = false;
		// Space takes the two panels away so the whole window is the model, and brings them back; so does the pointer
		// resting at either edge of the screen. The model is not moved or reframed -- the panels are drawn over the
		// view, so hiding them only uncovers it (UOKReaderScreen::ShowPanels).
		bool bSpaceHides = false;
		// Keep file commands by the tools and move camera controls to the foot of the preview.
		bool bMakerLayout = false;
		// The face pages are the original maker's 18 (pages.maker.json) without the rest of its layout: what those pages
		// show only for the maker sets -- its face-shape names and bone labels, the eye copy written to the card, the
		// pupil overlay's per-outfit toggle, a dedicated picker's search cleared -- shows here too. The swisseditor set.
		bool bMakerFacePages = false;
		bool MakerFace() const { return bMakerLayout || bMakerFacePages; }
		// The original maker's file pages (系統 › 人物檔案): loading a character picks which parts to take (face, body,
		// hair, parameters, outfits, the mods' data) and loading an outfit which of clothes / accessories / overlays.
		// The maker sets and the editor shell; the other sets load the whole card or outfit.
		bool MakerFiles() const { return bMakerLayout || bEditorShell; }
		// The screen is the character editor shell of the UI handoff of 2026-12-20 (DUI/Custom): its eight top tiles
		// stand for the category rail, its face page's 18 tabs for the face's second-level menu, and its page and right
		// panel have fixed widths, so there is no resize handle (OKReaderEditorShell.cpp).
		bool bEditorShell = false;
		// How much farther the camera stands than the whole-window fit when a card opens and on 全身: a set whose panels
		// cover the top and foot of the view (the editor shell's notice and camera bar) pulls back so she fits between them.
		float FrameDistance = 1.f;
		// Where the original maker's pieces sit, for the KK and KKS sets (their CustomScene, measured on its 1920x1080
		// canvas: Docs/READER_MAKER_LAYOUT_20261221.md). Every default leaves the layout as it was.
		// The right panel's top and bottom edges (the interface dropdown sits above it).
		float RightTop = 64.f;
		float RightBottom = 0.f;
		// The rail's category icons (CvsMainMenu tglFace...: 64 apart 72 in KK, 72 touching in KKS) and the gap between them.
		float MakerRailIcon = 42.f;
		float MakerRailGap = 5.f;
		// The slot after the icons (KK's BGM toggle: 96 x 64, KKS 104 x 64). Above 0, the rail's text entries (材質貼圖,
		// Mods -- the original has none) stack in it one above the other, so the rail stays one row.
		float MakerRailTextSlot = 0.f;
		// One second-level entry (CvsMenuTree tglAll: 32 high, 8 apart) and the gap under it.
		float MakerSubHeight = 28.f;
		float MakerSubGap = 2.f;
		// The gap between a page's rows (the original's windows stack 36-high rows with none).
		float PageSpacing = 8.f;
		// A slider row's caption (the original's textShape: 160). 0 follows the panel's width.
		float CaptionWidth = 0.f;
		// The outfit selector's left edge (coordinateType: 632). 0 puts it 16 clear of the left panel.
		float OutfitX = 0.f;
		// The card name's left edge (charaname: 1108, 512 x 64). 0 keeps it 16 clear of the right panel.
		float NamePlateX = 0.f;
		// The camera bar's right edge. 0 runs it to 16 clear of the right panel; a set whose name plate sits at the foot
		// of the view (the original's) stops it short of the plate.
		float CameraBarEnd = 0.f;
		// The notice and progress bar's width. 0 spans them across the 3D view under the outfit selector (and pushes the
		// framing down while the notice shows); above 0 they sit this wide in the top-right corner, NoticeRightGap clear
		// of the right panel, beside the head instead of over the face (KK / KKS, 2026-12-21). Their top is still
		// NoticeTop, and the .dui anchors them to the top-right corner.
		float NoticeWidth = 0.f;
		float NoticeRightGap = 12.f;
		// How far the shared interface dropdown (OKGalleryWidget's ReaderUiChoice, 190 x 40 at y 8) stands from the
		// window's right edge. 12 keeps it over the right panel, which is why RightTop leaves 48 above that panel. KK's
		// original fold button above its draw panel is only 24 high and the panel starts at y 24, so the kk set moves
		// the dropdown left of the panel (beside the notice) and the panel goes back to the original's y.
		float UiSwitchRight = 12.f;
		// A page's slider row (caption, slider, value, reset): the gap between cells, the space before the caption and
		// after the reset, the value's and reset's widths and the extra space before each. The slider fills what is left.
		// KK / KKS lay the original's sldTemp: caption x+8 160 wide, slider to x+320, value 40 after 24, reset 54 after 10.
		float RowGap = 6.f;
		float RowInset = 0.f;
		float RowValueWidth = 56.f;
		float RowValueGap = 0.f;
		float RowResetWidth = 68.f;
		float RowResetGap = 0.f;
		// Off the page (the right panel), a row of a name and its control lays the name on a line of its own and the
		// control under it, as the original maker's draw panel does (KK / KKS; UOKReaderScreen::Mirror).
		bool bStackRowCaptions = false;
		// The right panel's line heights where they are the original's (CvsDraw's LayoutElements: a name 20, a drop-down
		// group or slider 24, a check box 20, no spacing -- KK / KKS, user 2026-12-21 「右邊的選單要像KKS那樣緊密」).
		// 0 leaves every control at its .dui height and the panels at 3 apart (UOKReaderScreen::CompactMakerRight).
		float RightCaptionHeight = 0.f;
		float RightControlHeight = 0.f;
		float RightToggleHeight = 0.f;
		// Draw the 3D view centred in the part of the window the panels leave open, not in the window (an off-centre
		// projection, UOKViewCenterModifier). The editor shell, whose left page is 604 wide and right panel 192.
		bool bCenterInView = false;
		// The left panel is no solid sheet: its .dui floats the second-level list (SubMenuWindow) and the page
		// (PageWindow) over the 3D view, and the screen keeps each window as tall as what it holds, at most the room it
		// has (UOKReaderScreen::FitFloatingWindows). KK / KKS, as the original's (2026-12-21).
		bool bFloatingLeft = false;
	};

	struct FSet
	{
		// What it is called on the command line, in the console command and in the saved setting.
		FString Name;
		// What the person reads in 設定／介面 › 介面風格.
		FString Label;
		// One line on what it looks like, shown under the choice and by `ok.ReaderUI list`.
		FString About;
		// The folder its widget Blueprints were compiled into: /Game/UI/<Content>/WBP_ReaderScreen and
		// /Game/UI/<Content>/Controls/WBP_OK*. Empty for "legacy", which has no DreamGUI screen.
		FString Content;
		// Its own page definitions, relative to the project's Config (empty: the shared ReaderEditor/pages.json).
		// -ReaderPages= on the command line still wins over this, as it always did.
		FString PagesFile;
		FStyle Style;
		bool IsLegacy() const { return Content.IsEmpty(); }
	};

	// Every set, in the order they are offered.
	const TArray<FSet>& Sets();
	// By name, case-insensitively; null for a name no set has.
	const FSet* Find(const FString& Name);
	// The set the reader is showing. Resolved on the first call -- -ReaderUI=<name> first, then -LegacyReader (the old
	// flag, kept working), then the saved choice, then the first set -- and after that only changed by Use(). A name
	// nothing matches is logged and the default used, so a typo cannot leave the reader with no interface at all.
	const FSet& Active();
	// Make this the active set, for a switch while the reader runs: the next screen that opens is this one's.
	// False for a name no set has. UOKReaderScreen::SwitchTo is what callers want -- it takes the screen that is up
	// down and opens the other one; this only moves the pointer.
	bool Use(const FString& Name);
	// The set to show after a restart, as saved (empty when nothing was ever chosen).
	FString SavedName();
	// Remember this set as the one to open with. It does not change the screen that is up: UOKReaderScreen::UseSet
	// does that, and calls this.
	void Save(const FString& Name);
	// The active set's name, for the game MCP and the logs.
	FString ActiveName();
}
