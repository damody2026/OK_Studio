# 人物編輯器全功能走查（2026-12-18）

目標：12-18 18:00 交一包沒什麼 bug、人物編輯器完整度高的版本（使用者 12-17 晚的目標）。這份是讀卡器編輯頁的走查紀錄：
`Config/ReaderEditor/pages.json` 的每一頁、每個控制項，加右側的動作表情／左右手／動畫／人物編輯按鈕。

## 怎麼走的

- 執行檔：C 樹 stage `Integ1217D5`（`Tools/run_card_reader_development.lua -Stage Integ1217D5`，lane `cwalk`），
  不碰使用者的 `E:\OKPackage\Full-20261217g`。卡片與輸出都在 `Saved/EditorWalk1218/`。
- 卡片（複製到 `Saved/EditorWalk1218/cards/`）：
  - A 原作簡單女角：`D:\KoikatuSunshinezz\UserData\chara\female\KK_007604.png`（KKS，幾乎沒 mod）
  - B mod 很多的女角：`弹丸论破 - 罪木蜜柑2.png`（KKS，約 227 個 mod 引用）
  - C KK1 卡：`F:\Koikatsu\Koikatsu1\Koikatu\UserData\chara\female\ai_内衣.png`
  - M 男卡抽查：`Content\CharacterCards\Demo\Male01.png`
- 遊戲目錄設 `D:/KoikatuSunshinezz`（設定頁，找到 7352 個 zipmod）。
- 每一項四問：①改了畫面有沒有變、變對地方；②重設回不回得去；③存檔後重開還在不在（OK 卡與 KKS 卡）；④換卡／換服裝／連按會不會壞、卡住或當機。
- 滑桿類用讀卡器信箱（`reader_call parameters/set/get`，就是 UI 滑桿呼叫的同一條路）逐項：改到遠端 → 截圖（不含 UI）和基準比 → 寫回原值 → 再截圖比。DreamGUI 的滑桿不在 `ui_widgets` 裡，UI 接線用滑鼠抽查。
- 嚴重度：**A** 當機或存檔會丟資料；**B** 功能沒作用或畫錯；**C** 小毛病。
- 截圖差的雜訊底：同一個畫面不動也有約 3,500 個像素在變（眨眼、頭髮物理），超過約 6,000 才算真的變。

## A／B 清單（邊走邊更新）

| # | 嚴重度 | 頁／控制 | 現象 | 證據 | 狀態 |
|---|---|---|---|---|---|
| B1 | B | 外觀頁（臉、頭髮、衣服、配件的樣式選擇） | 第一次進外觀頁要等外觀目錄建好：冷機 **3 分 11 秒**（12-17 23:51:08 點頁 → 23:54:19 完成，39,158 項，其中 zipmod 37,444、GUID 5,982）；之後**每次啟動讀卡器都重建一次**（作業系統快取暖了約 50 秒，啟動後自動開始，就算沒進外觀頁）；建的期間信箱一律回 busy、頁面下拉是空的。目錄沒有落地快取，log 只有完成那一行，分不出時間花在哪一段（掃 zip、讀 manifest、或建縮圖）——要分段得在 ok-extract 的外觀目錄加計時，那是 E 組在改的檔，先報協調者 | log `Saved/Logs/CardReader/20261217-234815-4cda0f43.log`、`20261218-003456-5e23f14b.log` 的 `appearance catalog root=` | 待協調者決定 |
| B2 | B | 衣服／外觀選擇（點一個款式套用） | 卡 B（mod 多）點一下要等約 **25～28 秒**：17:31:47 點選 → 整張卡重新抽取（ok-extract 從讀卡、mod 解析、身體、材質整輪重做）→ 17:32:12 新角色載入。期間信箱回 busy。原作是即時換。只換一件衣服卻重建整隻 | log `Saved/Logs/CardReader/20261218-012447-6494e0c8.log` 17:31:47～17:32:12 | 待協調者決定（動 ok-extract／預覽路徑） |
| B3 | B | 衣服／外觀選擇格子 | 3,546 個款式的格子名稱幾乎都是「類型 N · 模組」，沒有物品名；套用後狀態列卻寫得出真名（「透過全身タイツ VerA」）。在幾千個 mod 款式裡只能看縮圖猜 | 截圖 `Saved/OKControl/shots/49800-0004.png` | 待查（名稱資料有，格子沒用） |
| B4→C13 | C（02:20 降級） | 配件／飾品（空欄放新配件） | 卡 A 第 11 欄（空）選「カラー帽子」：存進卡的掛點 `accessory.parts.10.parentKey` 是空字串。原作掛上後會把該款預設掛點寫回卡（`kks_decomp/Assembly-CSharp/ChaControl.cs:2407`），但原作載入時遇到空掛點也會自己補成預設（`ChaControl.cs:7027-7031`），所以不影響顯示。**顏色是白色和原作一致**：原作編輯器預設「沿用掛點、沿用顏色」（`CustomBase.cs:31-33`），空欄顏色本來就是白（`ChaFileAccessory.cs:45-48`），只有關掉沿用才上預設色（`CvsAccessory.cs:404-406`）。剩下的差別只有掛點沒寫回、我們的掛點欄看不到 | 截圖 `Saved/OKControl/shots/51356-0007.png`；卡 `Saved/CharacterMCP/cards/A_acc1_B1A4FA2E426D7B343F47EDB8E844E1DA.png` | 已交 e-outfit-progress |
| B5 | B → 已修（Editor1218B） | 角色資訊（Editor1218A） | stage `Editor1218A` 一開讀卡器就有紅字「頁面定義檔有 1 個問題：角色資訊›角色：own_buttons 每項要有 label 與 action，這頁不建」，角色資訊整頁空白，新的「還原到載入時的狀態」按不到。stage 的 `Config/ReaderEditor/pages.json` 那顆寫 `"label_id": "reader.props.revert"`，解析器只認 `label` | 截圖 `Saved/OKControl/shots/71000-0002.png` | **Editor1218B 已修**：角色資訊頁建得出來（`34704-0001.png`）；「還原到載入時的狀態」第一次按只提示「再按一次…尚未存檔的修改會全部丟掉」，再按一次約 15 秒後重讀，身高 1.0 → 回到載入值 0.3548，畫面也回去（`34704-0002.png`、`0003.png`） |
| B6 | B | 配件第 21 欄以後（額外配件欄）的顏色 | 「飾品顏色與位置」頁搜 `21` 列出「額外飾品（36 項）」：位置、旋轉、縮放都有，改縱軸位置 → 套用，蝴蝶結移到頭頂、存檔重開還在；**但沒有任何顏色項**（搜「額外 顏色」「額外飾品 色」都是 0 項），所以第 21 欄以後的配件畫面上改不了顏色。很多卡用超過 20 欄 | 截圖 `Saved/OKControl/shots/5448-0003.png`、`0004.png`、`0007.png`；卡 `Saved/CharacterMCP/cards/A_extra21b_B71D62C6452DE3381181AFAF854E6442.png` | 已交 e-outfit-progress |

## 走查表

| 頁 | 控制 | ①改了會變 | ②重設 | ③存檔重開 | ④換卡／連按 | 證據 | 嚴重度 |
|---|---|---|---|---|---|---|---|
| 存檔重開（卡 A，沒改就存） | 全部 3,758 個參數 | — | — | 另存 OK 卡重開：**0 項不同**；外掛區段字串 153／153 一個不少 | — | `Saved/EditorWalk1218/A_orig.json`↔`A_untouched.json` | 無 |
| 存檔重開（卡 A，改一輪） | 臉型 `shape.face.0`→1、身形 `shape.body.0`→0.9、骨骼 `bone.cf_J_FaceBase.scale.uniform`→1.1、髮色、上衣顏色、配件顏色、配件位置 | 髮色變藍、上衣變青（截圖 `Saved/OKControl/shots/54140-0001.png`） | — | OK 卡重開 **0 項不同**；KKS 卡（「存成 KKS 卡」）重開 **0 項不同** | — | `A_edit_live.json`↔`A_edit1_reopen.json`／`A_edit1_kks_reopen.json` | 無 |
| 存檔重開（卡 A，換到服裝 2 再改） | `clothes.parts.0.colorInfo.0.baseColor.1`（服裝 2） | — | — | 重開後切回服裝 2 **0 項不同** | 服裝下拉連換 10 次（不等載入）：沒當、沒卡住，停在最後一次 | `A_o2_live.json`↔`A_o2_reopen.json` | 無 |
| 存檔重開（卡 B，mod 多，沒改就存） | 全部 11,270 個參數 | — | — | OK 卡重開 **0 項不同**；外掛區段字串 729／729 一個不少 | 開卡 10 秒 | `B_orig.json`↔`B_untouched.json` | 無 |
| 存檔重開（卡 B，改一輪） | 臉型（原值為負 -0.29）、身形、髮色、上衣花紋色與花紋縮放、配件顏色／位置／不搖動 | 改髮色一個通道，四個髮槽與起點／終點／光澤／外框色一起連動（原作同步預設，59 項值改變） | — | OK 卡重開 **0 項不同**；KKS 卡重開 **0 項不同** | — | `B_edit_live.json`↔`B_edit1_reopen.json`／`B_edit1_kks_reopen.json` | 無 |
| 存檔重開（卡 C，KK1，沒改就存＋改一輪） | 全部 4,108 個參數；改臉型、身形、髮色、上衣顏色 | KK1 卡用 KKS 遊戲目錄也能開（25 秒） | — | 沒改就存 **0 項不同**；改後 OK 卡 **0 項不同**、KKS 卡 **0 項不同** | — | `C_orig.json`↔`C_untouched.json`；`C_edit_live.json`↔`C_edit1_reopen.json`／`C_edit1_kks_reopen.json` | 無 |
| 載入中亂點（卡 C → 卡 B） | 開卡沒等完就連按 頭髮／衣服／配件／臉／載入3D／身子／全身／載入3D，再連換 3 套服裝 | 停在卡 B、服裝 1、畫面正常 | — | — | 沒當、沒卡住 | 截圖 `Saved/OKControl/shots/56160-0002.png` | 無 |
| 進入工作室／回來（卡 B） | 「進入工作室」→ 工作室 → 系統選單「返回標題」 | 角色帶進工作室（10 組、54 部位） | — | — | 回到讀卡器同一張卡、同一頁，正常 | `56160-0003.png`、`56160-0007.png` | C7 |
| 衣服／穿著狀態（卡 B） | 穿上／半脫／全脫、各件狀態 | 半脫：上衣、胸罩、下裝、內褲換成半脫模型，其餘仍穿著；穿上回原樣 | 穿上即回原 | — | — | `49800-0003.png` | 無 |
| 衣服／外觀選擇（卡 B） | 上衣換成「透過全身タイツ VerA」 | 換上了 | — | OK 卡重開後畫面仍是新上衣（款式不在參數表，參數比對 0 項不同） | 點一下等 25～28 秒 | `49800-0005.png`、`49800-0006.png` | B2、B3 |
| D5 stage 沒有的頁 | 瞳、頭髮四槽與頭髮共通、指甲、身體彩繪、材質貼圖、角色 | 工作樹 `pages.json` 新加的頁，D5 stage 還是舊版，按鈕不存在 | — | — | — | — | 10:30 合併版再走 |
| 配件／飾品（卡 A） | 空欄放新配件、「重置類型」刪掉、存檔重開 | 加得上（24 秒）、刪得掉（10 秒） | — | 加的重開還在、刪的重開不回來 | — | `51356-0006.png`～`0011.png` | B4、C9 |
| 配件／飾品顏色與位置（卡 A） | 飾品 1 顏色改 `#00FF00FF` →「套用並更新角色」 | 狐狸耳朵變綠 | — | — | 打錯格式（`##00FF00FF`）有清楚提示「色碼請輸入六位 RGB 或八位 RGBA」 | `51356-0014.png`、`0015.png` | C10 |
| 頭髮／髮型 | 進頁 | 7 秒後列出 306 個後髮 | — | — | — | `51356-0017.png` | C11 |
| 頭髮／HairDeck 生成 | 沒選圖就生成；選一張全身截圖生成 | 沒選圖：提示「找不到參考圖：<執行檔資料夾>」；有圖：本機約 2.5 分鐘生成並換上（全身參考圖連狐尾都當頭髮生成，是參考圖的問題） | — | 未存進卡片 | — | `51356-0019.png`、`0022.png` | C12 |
| 換款式時顏色（配件、衣服、頭髮） | 對照原作規則 | 原作編輯器裡 `loadWithDefaultColorAndPtn=false`（只有拍縮圖時是 true，`CreateThumbnail.cs:63`）：換衣服（`CvsClothes.cs:1251`）、換頭髮（`CvsHair.cs:375`）都**沿用原本顏色**，要預設色得按「初期設定」（`CvsClothes.cs:3595`）；配件預設沿用掛點與顏色。我們卡 B 換上衣時也沿用了原本的粉紅（`49800-0005.png`），一致 | — | — | — | 反編譯 | 無 |
| Editor1218A／瞳（卡 A） | 左瞳改藍 →「左眼複製到右眼」 | 兩眼都藍；`face.pupil.1.*` 跟著變 | — | 存檔重開仍是兩眼藍 | — | `71000-0005.png` | 無 |
| Editor1218A／後髮 | 四槽同步、自動漸層、連帶外框色、連帶光澤色四個開關；重設外框色、重設光澤色、髮色反映到眉／陰毛、取眉色當髮色、取陰毛色當髮色五顆鈕 | 全部在；按「取眉色當髮色」後四個髮槽的主色等於眉色（0.815） | — | — | 載入那幾秒左欄還留著瞳孔縮圖（C11） | `71000-0007.png` | C11 |
| Editor1218A／材質貼圖、指甲、身體彩繪 | 進頁 | 都建得出來；身體彩繪 873 項可選 | — | — | — | `71000-0009.png`、`0011.png` | 無 |
| Editor1218A／配件「新增飾品欄位」 | 加第 21 欄、放「大きなリボン」 | 出現「額外配件欄 21」，戴上了（白色，同 C13） | — | 存檔重開還在 | 第 21 欄以後不在參數表裡（查 `accessory.parts.20` 為 0 項），MCP 讀不到 | `71000-0012.png`、`0013.png` | C15 |
| Editor1218A／角色資訊 | 進頁 | **整頁空白** | — | — | — | `71000-0002.png` | B5 |
| 設定／遊戲目錄 | 重開後 | 上次設的目錄還在（顯示成全小寫 `d:/koikatusunshinezz`），找到 7352 個 zipmod | — | 留得住 | — | `71000-0015.png` | 無 |
| 設定／光影 | 主光水平角拖到 180° | 光轉到背後、角色變暗，光影預設自動變「自訂」 | — | — | — | `71000-0017.png` | C14 |
| 男卡（`M_male01.png`） | 開卡 23 秒；改身形、臉寬存 OK 卡重開 | 改得動 | — | 3,740 個參數 **0 項不同** | — | `M_edit_live.json`↔`M_edit_reopen.json` | 無 |
| 衣服／顏色與設定（卡 B，Editor1218A） | 上衣主色 `#F9AAC2FF` → `#2040FFFF` →「套用並更新角色」 | 上衣變藍；套用要 **33 秒**（整隻重建，和 B2 同源） | — | — | — | `72936-0002.png` | B2 |
| 進入 1 對 1／離開（卡 B，Editor1218A） | 「進入1對1互動場景」→「離開（回到讀卡）」 | 帶進剛改的藍上衣；回來同一隻、修改都在 | — | — | 沒當；H 場景內不操作 | `72936-0003.png`、`0004.png` | C17 |
| 臉／臉型～眉毛（卡 A） | `shape.face.0`～`19` 共 20 項 | 會變（除了正面看不出的前後向：`face.1` 3,211 px ≈ 雜訊） | 寫回原值後回到雜訊底（約 3,500 px） | 待測 | 待測 | `Saved/EditorWalk1218/A_shape_face.jsonl` | 寫回時數值量化到 0.01（0.0748→0.07），見 C 清單 |

## 複驗狀態（12-18 04:05，以 `Editor1218B` 為準；10:30 整合後的 stage 再全部走一次）

| # | 說已修／已改的 | 複驗 | 結果 |
|---|---|---|---|
| B1 外觀目錄每次重建 | F 組增量快取（`catalog_cache.rs`），已併進 Editor1218B | **未複驗** | 這輪沒進外觀頁、沒量啟動後目錄耗時 |
| B2 換款式整張重開 | ui-dreamui-ui：換款式不再重開七次（日誌量到卡 A 0.8～2.0 秒、卡 B 約 6 秒） | **未複驗（換款式）** | 換款式我沒重量 |
| B2 改顏色（33 秒那條，併入 B2） | 未說已修 | **已實測（Editor1218B）** | 卡 A：髮色／上衣色／配件色各一次，套用到回來 3.0 秒，log load3d→result 1.3 秒；卡 B：4.5／5.0／6.6 秒，load3d→result 2.5／2.9／4.5 秒；從畫面改色碼按「套用並更新角色」：load3d→result 3.6 秒（總時間 10.2 秒含工具輪詢開銷）。髮色、上衣色畫面上確實變了（`38488-0001.png`、`0003.png`）；配件第 0 欄改紅看不出是哪件，未確認。仍是整張重開，只是快了。昨天的 33 秒是 Editor1218A、卡 B |
| B5 角色資訊頁空白 | ui-dreamui-ui：`own_buttons` 收 `label_id` | **已複驗** | 頁面建得出來；整張還原兩段式、15 秒重讀成功（`34704-0001～0003.png`） |
| C6 log | 協調者說已修 | **未複驗** | |
| B3、B6、C13（原 B4）、C9、C16 | 已派，未說修好 | — | 等修好的 tag |

## 複驗（12-21，stage `StudioFull-20261218-eb4887ce` 與 HEAD 編輯器 `-game`）

| # | 結果 |
|---|---|
| B6 額外配件欄顏色 | **撤銷，我的錯**：顏色列在，叫「飾品欄 21／顏色層 1／紅」，標題的「額外飾品」不在列名裡，當時搜「額外 顏色」才是 0 項。改第 21 欄顏色層 1 的綠、藍為 0.1 → 套用，蝴蝶結變紅（`78600-0004.png`、`0005.png`）。參數表裡也有（`plugins.MoreAccessories.a1.@additionalAccessories.xml.20.color0r` 等），C15 的「讀不到」一併撤銷。**但簡體／英文畫面確實有 bug**（F 組 12-21）：「饰品颜色与位置」頁靠標籤裡的繁體「飾品」篩選，簡體寫「饰品」，只存在 MoreAccessories XML 的額外欄整批被篩掉；F 樹 `4c3cdcda2` 已修（簡體也列出、「部位」多「额外配件栏 N」、四個顏色層合成顏色行），C9 欄名同一提交 |
| B3 格子名稱 | **已複驗**：格子顯示真名（「セーラータイプ · 原始遊戲」）。新 C18：名字長的換三行，壓到下一列縮圖上 |
| C16 遊戲目錄 | **已複驗**：第二次開 stage 的 `OKGameRoot.ini` 仍是 `D:/KoikatuSunshinezz` |
| 094 服裝下拉 | **不是 bug，我的錯**：094 只有 4 套，腳本送「服裝 7」被拒，沒讀回應就當成鎖住。重開三次各等 15 秒：busy=false、下拉可用，切第 4 套 7.4 秒。順手修：送不存在的選項時拒絕訊息列出可選值（`16814a0bf`，測試 `Tools/tests/test_ui_set_choice_refusal.lua`） |
| 031／092 臉偏黃、鼻影 | 不是 MaterialEditor：兩張卡的臉部 ME 18 條完全一樣（41 條差的都在頭髮、衣服、配件）。原因是 **KK1 卡（099、097）的臉走了 legacy 近似**：base_kk1 的 `cf_m_face_create` 是 KK 的 `Shader Forge/create_head`，舊程式只認 KKS 的 `Koikano/create_skinface`（日誌 `FACECREATE-REJECT`），legacy 不畫腮紅、唇線、彩繪、痣 ⇒ 099／097 臉偏白、嘴鼻淡；KKS 存的 031／092 是對的那一邊。`525bc2e1a` 已改 `face_create_source.rs`，HEAD 編輯器四張都走 `create_skinface`，031≈099、092≈097（`Saved/EditorWalk1218/repro/shots/faces_head.png`）。17:42 用 HEAD 編輯器帶 `-GameRoot=D:/KoikatuSunshinezz`（`1329c4d79`，不改共用設定）再拍一次，四張都走 `create_skinface`，兩對一致（`Saved/EditorWalk1218/repro/shots/faces_d.png`）。**結案**：12-18 stage 的舊程式讓 KK1 卡臉走 legacy，`525bc2e1a` 已修 |
| C18 格子標題 | **已修**（`8b7101f5d`）：一行加省略號，不再壓到下一列 |
| C2 自己的外掛區段被列成未知 | **已複驗**：卡 A 開卡沒有「尚未支援的外掛區段」提示（`plugins.rs` `NOT_A_GAP`） |
| C10 色碼框 | **已複驗**（衣服›顏色與設定的 `#E6E6E6FF`）：單擊點進去就全選，打 `#00FF00FF` 直接取代。雙擊仍是「選取點到的那個字」（`#` 不算字，結果 `##00FF00FF`）——那是 Slate／UMG 文字框的標準手勢（DreamGUI `UITextInput::OnPointerDoubleClick`），不改 |
| B2 換款式耗時（12-21 量） | 031 原作卡換上衣三次：點下到 `OK load3d result` 10.0／6.0 秒，第三次相近。編輯卡片本身 0.1 秒（`OK appearance apply timings` native=81～166 ms），**其餘全是整張重開**：`extract_session` 7.9／4.7 秒、texture_prepare 0.5 秒、遊戲執行緒約 1 秒。重開裡最大的一段是 `base: head textures` 2.2 秒（換的是上衣，頭部照樣重讀：`meshes_for_maindata` 2.3 秒 ×7、`zipmod_one_unity3d_uncached` 0.86 秒 ×15），其次 prefetch 0.73 秒。原作卡沒有可攜快照，所以走不了增量更新（log：`live appearance requires a portable snapshot`）。量測時另有一個 Unreal（e-cardload）在跑，數字受干擾。要再快得動 ok-extract（只重抽換掉的那件），協調者 12-21 決定不做增量換件（見下一列） |
| B2 結論（12-21 協調者定案） | **換款式＝整張重開，6～10 秒**，這是現況，不另做增量。它的速度靠冷開路徑優化，由 e-cardload 負責（重開裡最大的 `base: head textures` 2.2 秒已轉給它）。**給之後想做增量換件的人**：①現有增量機制（`appearance/live_head.rs` 的 `Context`／`prepare`／`prepare_geometry`，C++ `ApplyPreparedAppearance`／`ApplyPreparedGeometry`，`AKKPreviewActor::ApplyHeadTextureCandidate`／`ApplyAccessoryGeometryCandidate`）只認舊格式可攜快照卡（APNG 帶 `okPv`）；現在的 OK 卡（`okLc`）與原作卡都沒有，`Context::new` 回 `live appearance requires a portable snapshot`，實測 OK 卡 `CrowdAPNG/C001` 換配件仍整張重開 13.8 秒。②配件幾何那條還有開關 `OK_APPEARANCE_GEOMETRY=1`（註解「實畫面驗收後才啟用」），**從未驗收**。③衣服沒有任何增量路徑；上衣與內搭提供身體 `_AlphaMask`（`clothes_texture.rs` `body_mask_for_alpha_state`），換它們本來就動到身體 |
| B1 外觀目錄每次重建 | **已複驗**：同一個遊戲目錄第一次建索引 `archives read=7352`、`active=1593ms`；之後每次啟動 `read=0 reused=7352`、`active=1201～1450ms`，不再整個重讀。另有背景 `strip_all_migrations` 1.7～2.2 秒（不擋畫面） || C11 頭髮頁殘留 | **已複驗**（從臉頁切過去）：沒有殘留、沒有「正在建立外觀目錄」 |
| C12 HairDeck 沒選參考圖 | 12-18 的修正沒生效（按鈕傳的是早已轉成資料夾路徑的 `HairDeckImage`），**已修**（`131944283`）：「請先選一張參考圖」 |
| C14 光影頁搜尋框 | **已複驗**：它是陰影風格下拉的篩選，提示改成通用的「搜尋（名稱或編號…）」，不是錯放 |
| C19（新）下拉篩選到 0 項時顯示空白 | **已修**（`46192e8e4`）：目前選的那項一律留在清單最前 |## 隨機開卡 100 張（12-18 02:34～04:00，stage `StudioFull-20261218r`）
| C3 臉部鏡頭疊身高尺 | **已複驗**：臉部鏡頭不再畫身高尺（`86452-0005.png`） |
| C6 log 洗版 | **已複驗**：12-21 一段 9136 行的 log 裡「OK display filter set lut」只有 1 行 |
| C8 空檔名警告 | 12-21 仍在（每次建款式格子 11 行，對應沒有縮圖的格子），**已修**：`CachedThumb` 擋掉空路徑，複驗 0 行 |
| C7 工作室「返回標題」 | 未改：在 OK Studio（`SOKStudioPanel.h`），交給 F 組 |
| C17 1 對 1 進場台詞 | 未複驗（對話內容由 AI 產生） |
- 卡：`D:\KoikatuSunshinezz\UserData\chara\female` 依檔名排序後用 `System.Random(20261218)` 洗牌取前 92 張，加上 `E:\OpenKoikatsu\ref\png` 全部 8 張（不足 20 張）；複製成 `E:\OpenKoikatsu\Saved\Integration-20261217\sweep100\cards\001.png`～`100.png`，清單 `list.json`。
- 同一個讀卡器連續開、不重啟（每 slot 一個讀卡器，共四趟）。`OK_LOAD_PROFILE=1`；每張記 `open_ms`／`texture_prepare_ms`／`pair_catalogue_ms`、load3d→result、前一張是誰（`rows2.jsonl`；1～26 第一輪沒有 profile，在 `rows.jsonl`）。
- 結果：**100 張沒有當機、都出角色、`OUR BUG` 0 行**。load3d→result 比 `open_ms` 多 5 秒以上的 0 張（最多 3.3 秒）；開卡最慢 095 19.6 秒、091 15.4 秒、078 15.0 秒，都是 Rust 開卡本身。第一輪 015 的 29.7 秒之後沒重現（4.3 秒）。
- 照片：每張拍 o0、o6，`coordinateType` 不是 0／6 的加拍那套；對照表 `sweep100\sheets\outfits_*.png`（左卡面）。`coordinateType` 認不出卡面那套（001 是 0，卡面卻是 o6），多數卡的卡面在 o0／o6 以外，待協調者點名補拍。
- 094（缺 3 個 mod）：開完後服裝下拉停用 90 秒以上（兩次 `clothing warm begin` 之後沒結束），這段時間換不了服裝；log `E:\OpenKoikatsu\Saved\Logs\CardReader\20261218-034104-3c2af0fa.log`。已報協調者。
- 量測方法的教訓：最早切一套服裝量到 22～60 秒，全是腳本（每次呼叫另起程序、又拉整份 widget 清單）；讀卡器自己 1.1～11.7 秒。改成常駐腳本直接讀寫信箱、等 log 的 `OK load3d result` 之後才準。
## C 清單（小毛病）

| # | 頁／控制 | 現象 | 證據 |
|---|---|---|---|
| C1 | 所有數值滑桿 | 經信箱 `set` 寫回卡片原值時被量化到步進 0.01（卡 A `shape.face.0` 0.07477→0.07、`face.3` 0.8468→0.85）：只有碰過的那一條會變。**沒碰的滑桿存檔不會被四捨五入**（沒改就存，3,758 個參數 0 項不同），所以不是 A 級 | `A_shape_face.jsonl` |
| C2 | 載卡 | 卡 A 讀出「這張卡有 1 個尚未支援的外掛區段：OpenKoikatsu.AppearanceSource」——是我們自己寫進卡的區段，卻被列成未知；存過一次後連 `com.bepis.sideloader.universalautoresolver` 也列進去（`51356-0013.png`） | 開卡後 `property_status` |
| C3 | 臉部視角 | 按「臉部」鏡頭時，左側 150 cm 身高尺疊在臉上 | 截圖 `Saved/OKControl/shots/68712-0012.png` |
| C7 | 工作室系統選單 | 從讀卡器進的工作室，回去的按鈕叫「返回標題」，實際回到讀卡器；Esc 沒作用。名字讓人以為會回到標題畫面 | `Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h:1542` |
| C8 | log | 每次換款式寫 72 行「LogStreaming: Warning: Failed to read file '' error.」（空檔名） | `20261218-012447-6494e0c8.log` |
| C9 | 配件欄下拉 | 新加配件存檔重開後，第 11 欄明明戴著帽子，下拉仍顯示沒名字的「配件欄 11」 | `51356-0009.png` |
| C10 | 色碼輸入框 | 雙擊不會全選，打字接在原字後面（變成 `##00FF00FF`）；要先刪光才打得進去 | `51356-0014.png` |
| C11 | 頭髮頁 | 從配件頁切到頭髮頁，載入那幾秒左邊還留著「配件欄 11／頭飾」和配件縮圖，提示又說「正在建立外觀目錄…第一次約需數分鐘」（目錄早就建好，7 秒就好） | `51356-0016.png` |
| C12 | HairDeck | 沒選參考圖就按生成，訊息是「找不到參考圖：C:/…/Binaries/Win64/」，應該說「請先選參考圖」 | `51356-0019.png` |
| C14 | 設定／光影 | 「陰影風格」上方多一個搜尋框，提示文字是「搜尋動作（名稱或編號，空格隔開多個詞）」，跟這頁無關 | `71000-0016.png` |
| C15 | 配件 21 欄以後 | 新增的額外配件欄不在參數表（`reader_call parameters`），MCP／外部 AI 讀不到也改不到；畫面上位置改得到、顏色改不到（顏色升 B6） | — |
| C16 | 設定／遊戲目錄 | 遊戲目錄存在每個 stage 自己的 `Saved/Config/Windows/GameUserSettings.ini`（`[OKGameRoot]`）。`Editor1218A` 第一次開時頁面顯示全小寫 `d:/koikatusunshinezz`（像是自動偵測），但沒寫進設定檔；下一次開就變「未設定」、開卡紅字「沒有設定遊戲資料夾」。手動打一次按 Enter 才存下來。換新版（新 stage）也會丟掉這項設定 | `5448-0001.png`、`5448-0002.png` |
| C18 | 衣服／外觀選擇格子（classic UI） | 名字長的格子標題換三行，壓到下一列的縮圖上；其他四套 UI 的格子早就有兩行上限加省略號，classic 沒有。已補 DUI/Reader/Controls/PickTile.dui（12-21） | 78600-0006.png |
| C17 | 1 對 1 進場台詞 | 進場她說「怎麼突然換上制服？」，身上是她自己的衣服（藍上衣、短裙），不是制服 | `72936-0003.png` |
| C6 | log | 讀卡器每秒寫 4 行「OK display filter set lut=…」，3 小時的 log 4 MB 大半是它，蓋住別的訊息 | 同上 log |
| C5 | 存成 KKS 卡 | 檔案寫在 stage 自己的 `Windows/OpenKoikatsu/Saved/EditedCards/`（打包版裡就是套件資料夾深處），檔名是雜湊；訊息只說「身材、臉部與骨骼調整已寫入」，實際顏色與配件也有寫（重開 0 項不同），訊息少講 | 截圖 `54140-0002.png` |

## 原作 maker 有、我們沒有

（對照 `CHARACTER_EDITOR_PARITY_*.md`、`CHARACTER_EDITOR_FEATURE_INVENTORY.md`、`pages.json` 與反編譯的 `D:\KoikatuSunshinezz\kks_decomp` ChaCustom；「已知」是 parity 文件已記錄，「新發現」是這次對反編譯才找到。「部分」多數是讀程式與文件的判斷，表情、燈光、視線三列待實機點一次確認。）

| 原作 maker 功能 | 我們的狀態 | 依據 |
|---|---|---|
| **臉** | | |
| 細節強度、臉頰／嘴唇光澤、虎牙、痣位置與大小、化妝各層位置與大小 | 部分：資料端有，UI 只在通用屬性清單（已知） | BODY_FACE §三、§六 |
| 目／瞳兩頁、左右眼切換、左→右／右→左複製 | 部分：`pages.json` 仍是一頁「眼睛」，沒有複製按鈕（已知） | `pages.json:14-16`；HAIR_EYES §7.4、§8.1 |
| 眼睛／眉毛畫在最前 | 部分：資料端已做，效果未實拍（已知） | HAIR_EYES §5 |
| 痣、臉部彩繪的位置預設集 | 沒有（新發現） | `CustomMoleLayoutPreset.cs`、`CustomFacePaintLayoutPreset.cs` |
| KSOX 皮膚／妝容／眼睛疊圖 | 部分：資料端有，沒有 UI、沒實卡驗證（已知） | CLOTHES §10.5；HAIR_EYES §12.4 |
| **頭髮** | | |
| 後／前／側／附加四頁加共通頁（反映、重設外框色、重設光澤色、取眉色／陰毛色） | 部分：`pages.json` 只有「髮型／髮色與設定／HairDeck」（已知） | `pages.json:30-36`；HAIR_EYES §8 |
| 四槽同步、自動漸層、連動外框色、連動光澤色開關 | 沒有畫面開關（已知） | HAIR_EYES §9.4 |
| **身子** | | |
| 胸部柔軟度／重量、乳暈大小、乳頭光澤、指甲光澤與顏色、肌膚主次色、附加線條、身體彩繪兩層位置大小 | 部分：只在通用清單（已知） | BODY_FACE §三、§五 |
| 骨骼類型 `body.typeBone` | 沒有（已知） | BODY_FACE §三 |
| **衣服** | | |
| 取色器視窗 | 部分：RGBA 四個數字框（已知） | CLOTHES §4 |
| 袖型三選一、選項開關、徽章／子部件依模型顯示、花紋設定區只在有花紋時出現 | 部分：資料端有旗標，UI 沒接（已知） | CLOTHES §10.2 |
| 每條滑桿的重設、「初期設定」 | 沒有（已知） | CLOTHES §2.1、§10.2 |
| 衣裝複製（套與套之間） | 沒有（已知） | CLOTHES §10.2 `CvsClothesCopy` |
| 穿著狀態的「自動」、下裝／胸罩／內褲頁變灰 | 沒有（已知） | CLOTHES §2.2 |
| **配件** | | |
| 位移視窗：加減鈕、三檔步長、單軸／全部重設、複製／貼上 | 沒有，只有數字框（已知） | CLOTHES §3.1、§10.3 |
| 父骨初始化、左右反轉、顏色初始化 | 沒有按鈕（資料端有）（已知） | CLOTHES §10.3、§10.6 |
| 槽位交換／複製（含反轉）、套間配件複製 | 沒有（已知） | CLOTHES §10.3 |
| 換款時保留父骨／顏色、3D 拖曳控制器 | 沒有（已知，刻意不做） | CLOTHES §10.4 |
| 配件主／副顯示切換 | 沒有（已知） | CLOTHES §2.2 |
| MoreAccessories 刪除／複製／鏡像槽位 | 沒有（已知） | INVENTORY:1342 |
| **角色參數** | | |
| 姓名、暱稱（含隨機）、性格、血型、生日、社團、聲音音高 | 沒有：「角色資訊」是唯讀資訊（已知） | `pages.json:73-77`；`CvsChara.cs:20-74`；PLAN §6 |
| H 設定（5 組） | 沒有（新發現） | `CvsH.cs:12-27` |
| 問答 9 題、興趣、屬性、積極／勤勉／溫柔 | 沒有（新發現） | `CvsQA.cs`、`CvsInterest.cs`、`CvsAttribute.cs`、`CvsADK.cs` |
| **卡片與服裝存讀** | | |
| 寫出原作服裝卡（存、覆蓋、刪除、命名） | 部分：只讀原作服裝卡、寫 `.okclothes`（已知） | CLOTHES §1、§5 |
| 存卡時拍卡面（含只拍臉） | 沒有（新發現） | `CustomChangeSystemMenu.cs:30`、`CustomCapture.cs` |
| 還原到讀入時狀態 | 沒有（已知） | `CustomChangeSystemMenu.cs:33`；PLAN §7 |
| 新增／刪除／複製套裝（MoreOutfits） | 部分：只能切換（已知） | INVENTORY:1352 |
| 全域復原／重做、完整色盤 | 沒有（已知） | INVENTORY:1353 |
| **預覽與其他** | | |
| 表情：眉、眼、嘴樣式，睜眼與張嘴程度，眨眼 | 部分：右側有動作表情，未逐項對（新發現，待實機） | `CvsDrawCtrl.cs:40-61` |
| 眼睛與脖子的視線方向與跟隨 | 部分：只有 MCP，`pages.json` 沒頁（新發現，待實機） | `CvsDrawCtrl.cs:67-85` |
| 背景類型、背景圖、背景色、前後相框 | 沒有（新發現） | `CvsDrawCtrl.cs:108-149` |
| 燈光方向與重設 | 部分：設定頁「光影」待核對（新發現，待實機） | `CvsDrawCtrl.cs:99-105` |
| 著色器種類、陰影與外框濃度、外框粗細 | 沒有（新發現） | `CustomConfig.cs:21-48` |