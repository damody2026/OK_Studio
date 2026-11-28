# OK Studio

歡迎加入 QQ 群 **1127259437** 討論。

原始碼：<https://github.com/damody2026/OK_Studio>。

> **本倉庫不含任何原作資源。** clone 下來只有程式碼與專案自製的內容。執行前請先依下方「[取得共用資源](#取得共用資源必做)」從你自己的遊戲轉換。

用 **Unreal Engine 5.8、C++ 與 Rust** 做的非官方 Koikatsu Sunshine 人物卡 3D 工具：讀取 KKS 人物卡，依卡片組出 3D 角色，還原身形、服裝、材質、表情、動畫與動態骨骼。

## 能做到的事

- **讀卡並顯示 3D 角色**：身體、頭部、頭髮、衣服、飾品、ABMX、UncensorSelector、Material Editor 等卡片資料。
- **OK 卡**：把原作卡轉成自帶資源的 APNG 卡，之後不需要遊戲與 zipmod 也能還原人物。
- **卡片牆與人物預覽**：選卡、換服裝、播動畫，96 個身形／臉部滑桿，眨眼、視線、嘴型。
- **讀卡器有三套介面**：`classic`（預設）、`swiss`（瑞士風格）、`legacy`（最早的 UMG 畫面），在「設定 › 介面風格」按一下就換，下次開還是它。
- **動畫**：遊戲動畫目錄、Animator 取樣、多層動畫與 CrossFade。
- **影片動作（動補）**：把真人影片轉成角色動作。
- **OK Studio**：匯入 Studio 場景卡，含道具、地圖、天空與燈光。
- **示範場景**：街區交流 demo（`StreetSocial.cmd`）、百人房間（`CrowdRoom100.cmd`）、白色油漆水槍。
- **人物編輯 MCP**：讓外部 AI 查詢與調整角色參數並拍三視圖。

尚未完成：完整捏人存檔、完整 Studio 場景編輯、所有卡片與 mod 的完整相容。

## 倉庫裡有什麼

倉庫只有**程式碼與專案自己做的內容**，不含任何版權物：

| 有 | 沒有 |
|---|---|
| C++／Rust／Lua 原始碼、Unreal 專案設定與自製地圖、材質、UI | 原作的模型、動畫、語音、貼圖、台詞、Studio 道具與地圖 |
| 轉換腳本與清單（`Tools/original_data.lua`、`Tools/original_data_manifest.json`：只記路徑、大小與 sha256，不含資料本身） | 第三方 mod 轉出的資料、商用外掛 |
| 專案自製的示範內容 | 角色卡（原作卡、OK 卡）、拍到原作角色的截圖或影片 |

原作資料由使用者在自己的電腦上產生（見下一節），不會再提交進倉庫；`.gitignore` 與 commit 前的 hook（`Tools/check_no_cards.lua`）會擋下這些檔案。要顯示角色，請用你自己的卡片。

## 取得共用資源（必做）

程式需要的原作資料（基礎模型庫 `base_v1`、Studio 目錄與動畫、配對動作、H 語音、街區動作片段、陰影 ramp 等）叫做「共用資源」，不在倉庫內。用自己的 Koikatsu Sunshine，指定遊戲安裝位置，由腳本轉換產生：

```powershell
.\Tools\lua\lua.exe Tools\original_data.lua restore --game D:/KoikatuSunshine
```

遊戲 `mods/` 裡有 [`Tools/base_library_shared_mods.txt`](Tools/base_library_shared_mods.txt) 列的共用 mod 時一併轉換。H 語音（約 13 GB）是選用的，加 `--skip h-voices` 就不轉，H 場景只是沒有聲音。

步驟、需要的工具、會產生哪些檔案與疑難排解見 [取得共用資源](Docs/SHARED_RESOURCES_SETUP.md)；這份說明寫成可以直接交給 AI 照著執行。街區 demo 的台詞與語音由 AI 對話與 TTS 產生，不需要原作台詞與語音。

## 怎麼讀角色卡

![讀卡流程](Docs/images/card-reading-flow.svg)

1. 讀取人物卡（原作 PNG 或 OK 卡 APNG）裡的身形、服裝、飾品、Material Editor 等資料，以及卡片指名的 mod GUID。
2. 每個部件依序找資源：本機共用資源裡的基礎庫（`base_v1`，由上一節產生）有就直接用；沒有就讀卡片旁的 zipmod 或遊戲 `mods/` 裡的實體檔；都找不到就列出缺少哪些 zipmod。
3. Rust（`Tools/ok-extract`）組出網格、骨架、材質、貼圖、表情與動態骨骼，經 C ABI 交給 Unreal 顯示。
4. 原作卡可以轉成 OK 卡：卡片用到的 mod 資料錄進卡內，之後只要基礎庫就能還原。

## CardReaderDevelopment.cmd：讀卡器

在 Unreal 裡開啟讀卡器（`UnrealEditor -game`）。左側是卡片清單，選卡後顯示卡片資料；按「載入 3D（人物編輯器）」組出 3D 角色，可調身體與臉部滑桿、換服裝與穿脫、播放遊戲動作、另存新卡或 APNG 卡。


```powershell
.\CardReaderDevelopment.cmd -CardDirectory <OK 卡資料夾>
```

`-CardDirectory ""` 改用 `Config/DefaultGame.ini` 設定的遊戲卡片目錄。第一次啟動若引擎與專案建置不符，會先重新建置 `OpenKoikatsuEditor`。

介面有三套，共用同一份人物資料：`classic`（預設）、`swiss`、`legacy`。在「設定 › 介面風格」按一下就換，
選的那套會存下來，下次開還是它；也可以啟動時指定 `-ReaderUI=swiss`。做法與加第四套的步驟見
[讀卡器的多套 UI](Docs/READER_UI_SETS.md)。

## StreetSocial.cmd：街區交流 demo

獨立製作的一男五女街區：在街上走動、靠近女角按 E 用文字或語音自由對話（AI 依角色性格回應，TTS 配音），還有好感度、約定、手機、一起吃飯購物、觸碰互動與一對一場景。


```powershell
.\StreetSocial.cmd -SelectionFile <女角清單.json>
```

`<女角清單.json>` 列出五張 OK 卡：`{"cards": ["D:/cards/a.png", "D:/cards/b.png", ...]}`；`-MaleCard <png>` 指定男主角。啟動的是 `Saved/StreetSocial/Build/` 裡最新打包的版本，打包方式見 [AGENTS.md](AGENTS.md)。

## 打包之後怎麼驗

打包腳本的自檢只看檔案在不在。「這個套件的讀卡器起不起得來、開不開得了卡、介面選擇重開還在不在」
是另一半，而且正是**在 checkout 裡永遠正常、只有打包版才壞**的那一半，所以另外有三支走一輪的測試。
套件資料夾是參數，任何套件都能跑；每一步印 `ok`／`FAIL`，失敗那一步連重跑它的命令一起印：

```powershell
.\Tools\lua\lua.exe .\Tools\tests\package_reader_smoke.lua <套件資料夾>
.\Tools\lua\lua.exe .\Tools\tests\package_studio_smoke.lua <套件資料夾>
.\Tools\lua\lua.exe .\Tools\tests\package_street_smoke.lua <套件資料夾>
```

| 這一支 | 走的一輪 | 驗到哪裡（2026-11-28） |
|---|---|---|
| 讀卡器 | 起來 → 讀到的是頁面定義還是內建版型 → 開一張 OK 卡 → 換一件衣服 → 三套介面各切一次、每切一次重開確認存得住 → 截圖 → 停 | 整輪都在兩個實際套件上跑過 |
| OK Studio | 散檔在不在 → 起來 → 目錄有東西 → 加一個物件 → 存一次 → 讀回來 → 截圖 → 停 | 整輪在實際出貨的套件上跑過 |
| 街區 | 散檔在不在 → 起來 → 走到女角旁 → 交談一次 → 存讀自己的存檔格 → 截圖 → 停 | **只驗到前半**：散檔檢查，以及「這個套件沒有街區」會講明白。起來之後那幾步沒驗過（這台機器上沒有街區套件可跑） |

「這個套件沒有這個能力」和「這個套件壞了」是分開的：program-only 套件沒有資源所以開不了卡、
Studio 套件沒有街區——這些會說是略過，不算失敗。細節見
[街區遊戲 MCP](Docs/STREET_SOCIAL_GAME_MCP.md)。

## 影片動作（動補）

把一段真人影片轉成角色動作（`.okanim`），在讀卡器的「影片動作（自行匯入）」選單播放。轉換由 `Tools/ok-video`（Rust、CUDA）完成，會自動修復並逐幀驗證，詳見 [影片動作](Docs/VIDEO_MOTION.md)。


倉庫只附一個示範動作「網球示範」（`Content/IndependentResources/VideoMotionDemos/`，讀卡器啟動時自動複製到 `Saved/VideoMotions/`）；原始影片與其他自行轉出的動作（含雙人影片的動作）不在倉庫內。

```powershell
.\Tools\ok-video\target\release\ok-video.exe import <影片.mp4> --name <動作名稱> -s
```


## 匯入角色

| 你有的東西 | 怎麼用 |
|---|---|
| 遊戲安裝 | 在 `Config/DefaultGame.ini` 的 `[/Script/KKSideloader.KKGameRoot]` 設 `Root=<遊戲目錄>`，卡片需要的 mod 從遊戲 `mods/` 讀 |
| 原作卡＋zipmod | 把卡片需要的 zipmod 放在卡片旁邊；缺的 zipmod 會列出來 |
| 只有原作卡 | 卡片只用原作與共用資源時可完整還原 |
| OK 卡 | 直接開，不需要遊戲與 zipmod |

轉成 OK 卡：`Tools\ok-extract\target\release\ok-extract.exe <遊戲目錄> --oklib card Content\IndependentResources\base_v1 <原作卡.png> <輸出.png>`（沒有遊戲時，遊戲目錄給一個不存在的路徑，zipmod 放在卡片旁邊）。

## 建置

### 需求

| 項目 | 說明 |
|---|---|
| 作業系統 | Windows x64 |
| Unreal Engine | 5.8.4 原始碼版，[`UE5.8-physX-5.11-ok`](https://github.com/damody2026/UnrealEngineOK/tree/UE5.8-physX-5.11-ok) 分支（GameWorks Flex／PhysX 5.11），並套用 [`Tools/EnginePatches/README.md`](Tools/EnginePatches/README.md) 列出的補丁；`OpenKoikatsu.Build.cs` 會檢查補丁是否存在 |
| Visual Studio 2022 | 「使用 C++ 的遊戲開發」與 Windows SDK |
| Rust | stable，MSVC 工具鏈（`cargo` 在 PATH 或 `%USERPROFILE%\.cargo\bin`） |
| CUDA 12.8 以上（選用） | 影片動作轉換（`Tools/ok-video`）與語音（`Tools/ok-tts`、`Tools/ok-asr`）需要 |

### 步驟

1. 取得專案：

   ```powershell
   git clone https://github.com/damody2026/OK_Studio.git
   cd OK_Studio
   ```

   再照上面的「取得共用資源」產生 `Content/IndependentResources/base_v1/` 等共用資源。

2. 取得並建置引擎 [damody2026/UnrealEngineOK](https://github.com/damody2026/UnrealEngineOK/tree/UE5.8-physX-5.11-ok) 的 `UE5.8-physX-5.11-ok` 分支：

   ```powershell
   git clone -b UE5.8-physX-5.11-ok --single-branch https://github.com/damody2026/UnrealEngineOK.git D:\PhysX\UE5.8
   ```

   > **看不到這個網址（顯示 404）？** Unreal Engine 原始碼只開放給已綁定 Epic Games 帳號的 GitHub 使用者。請先到 [Epic Games 帳號的「應用程式與帳號」](https://www.epicgames.com/account/connections) 連結你的 GitHub 帳號，再到 GitHub 接受 [EpicGames](https://github.com/EpicGames) 組織的邀請，之後就能看到。詳見 [Unreal Engine on GitHub](https://www.unrealengine.com/ue-on-github)。

   之後照 UE 的說明執行 `Setup.bat`、`GenerateProjectFiles.bat` 並建置 `UnrealEditor`。

3. 指定引擎位置：建立 `Tools\engine.local.json`（不進版控），或設環境變數 `OK_ENGINE_ROOT`。

   ```json
   {"engine": "D:/PhysX/UE5.8"}
   ```

4. `OpenKoikatsu.uproject` 把商用 Editor 外掛 `BpGeneratorUltimate` 列為選用（`"Optional": true`，不在倉庫內）；沒有這個外掛也能建置。

5. 建置 Editor（Rust 函式庫 `Tools/ok-extract` 會由建置前步驟自動編譯）：

   ```powershell
   & '<UE5.8>\Engine\Build\BatchFiles\Build.bat' OpenKoikatsuEditor Win64 Development "-project=$PWD\OpenKoikatsu.uproject" -waitmutex
   ```

6. 執行讀卡器：`.\CardReaderDevelopment.cmd -CardDirectory <OK 卡資料夾>`。要讀原作卡時，在 `Config/DefaultGame.ini` 設定遊戲目錄：

   ```ini
   [/Script/KKSideloader.KKGameRoot]
   Root=D:/KoikatuSunshine
   ```

   這一行是**範例，不保證在你這台機器上存在**（每台機器的原作資料夾不一樣，也可能被改過名或換了磁碟）。真正會用的是讀卡器「設定 › 遊戲目錄」存下來的本機值，它覆寫這行；版控這行不要為了自己的機器去改。指到不存在的資料夾時，讀卡器會在畫面上講「設定的遊戲資料夾不存在：<路徑>」並在 log 寫一行，選圖頁不會再靜靜地空著。

7. 街區交流 demo（選用）：
   - 遊戲規則 `Tools/ok-rules` 由 `StreetSocial.cmd` 啟動時自動 `cargo build --release`；女角的 AI 對話邏輯另外編譯：`cargo build --release --manifest-path .\Tools\ok-mind\Cargo.toml`。
   - 打包成可執行的版本：`.\Tools\lua\lua.exe Tools\rebuild_street_social_runtime.lua --tag <名稱>`（流程見 [AGENTS.md](AGENTS.md)）。
   - 設定 DeepSeek API key（見下一節）。
   - 語音（選用）：`Tools/ok-tts`（Qwen3-TTS，模型路徑 `OK_TTS_MODEL`）與 `Tools/ok-asr`（Qwen3-ASR，模型路徑 `OK_ASR_MODEL`）各自 `cargo build --release`，放到 `Build/ok-tts/`、`Build/ok-asr/`，見 [語音](Docs/STREET_SOCIAL_TTS_VOICE.md)。沒有語音伺服器時改用內建語音、沒有語音輸入。

8. 影片動作轉換（選用）：`.\Tools\ok-video\cargo-cuda.cmd build --release`。需要 GVHMR 的模型檔（只能非商業使用，不隨專案散布），放置位置見 [影片動作](Docs/VIDEO_MOTION.md)。

## DeepSeek API key（街區 demo 的 AI 對話）

街區 demo 的女角用 DeepSeek 產生對話，需要你自己的 API key（在 [DeepSeek 開放平台](https://platform.deepseek.com/) 申請）。沒有 key 時，遊戲會在對話時提示「尚未設定 DeepSeek 金鑰」。

設定方式擇一：

- **環境變數**（優先）：

  ```powershell
  setx DEEPSEEK_API_KEY "<你的 key>"
  ```

- **設定檔** `Saved/StreetSocial/deepseek.json`：

  ```json
  {
    "api_key": "<你的 key>",
    "endpoint": "https://api.deepseek.com/chat/completions",
    "model": "deepseek-v4-flash"
  }
  ```

  `endpoint`、`model` 可省略，預設就是上面的值。遊戲會把這份設定備份到 `%LOCALAPPDATA%\OpenKoikatsu\deepseek.json`，清空 `Saved/` 後也能沿用；要用別的位置時設環境變數 `OK_FREE_TALK_SETTINGS=<檔案路徑>`。

讀取順序：環境變數 `DEEPSEEK_API_KEY` → `OK_FREE_TALK_SETTINGS` 指定的檔案 → `Saved/StreetSocial/deepseek.json` → `%LOCALAPPDATA%\OpenKoikatsu\deepseek.json`。`deepseek.json` 已列入 `.gitignore`，**不要把 key 提交到倉庫**。

## 授權

程式碼採 [MIT License](LICENSE)。原作與第三方 mod 的資源不在授權範圍內，請只使用自己合法取得的遊戲與 mod。

開發與架構說明（給開發者與 AI agent）：[AGENTS.md](AGENTS.md)；各項專題文件在 `Docs/`。
