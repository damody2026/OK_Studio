# AGENTS.md

給在這個專案工作的 AI agent 看的說明。使用者看的簡介在 [README.md](README.md)。

## 工作規則

- **回复语言（最高优先级）**：**必须一律使用简体中文**（严禁使用繁体中文）；代码、标识符、路径、指令保持原文。
- **汇报风格（按工作节点输出一次）**：每到一个关键工作节点输出一次大纲式进展（像 Codex 一样只说大体在干什么以及重要改动，不要每一步琐碎操作都汇报）。
- **启动指令格式（`Win + R`）**：凡涉及打开本工作区程序、编辑器或测试窗口时，一律直接给出可直接复制粘贴进 `Win + R` 运行框的单行完整绝对路径命令（不依赖当前工作目录）。
- **照使用者的決定做**：使用者做出的決定或指出的錯誤，直接照辦，不質疑、不反問、不二度確認；使用者說錯就是錯。
- **版控只放程式碼與自製內容**：
  - **原作資料不進版控**（2026-11-04 起，[Docs/ORIGINAL_DATA_OUT_OF_GIT_PLAN_20261104.md](Docs/ORIGINAL_DATA_OUT_OF_GIT_PLAN_20261104.md)）：基礎庫 `base_v1/`（含共用 mod 轉出的模型）、`RuntimeAnimations/`、`KKPreview/` 等原作／mod 衍生資料一律不提交，清單在 `Tools/original_data_manifest.json`。新 checkout 用 `Tools\lua\lua.exe Tools\original_data.lua restore --game <原作>` 從遊戲轉換，或 `restore --archive <開發資源 zip> [--h-voices <H 語音 zip>]` 還原（[Docs/SHARED_RESOURCES_SETUP.md](Docs/SHARED_RESOURCES_SETUP.md)）。歷史已改寫（2026-11-04），舊 checkout 要 reset 到新的 origin，不能 merge 舊歷史。
  - 角色卡（`Content/CharacterCards/`、`UserData/Studio/scene/*_cards/`、含角色的 Studio 樣本場景）只留本機，不要 `git add -f`。
  - commit 前的 hook 會擋下角色卡、OK 卡與含角色的 Studio 場景（`Tools/check_no_cards.lua`；新 checkout 先執行 `Tools/lua/lua.exe Tools/install_git_hooks.lua`，`--all` 可檢查全部已追蹤檔）。私有卡與測試卡只留本機。
  - 共用 mod 清單 `Tools/base_library_shared_mods.txt`（進版控，只有路徑）決定哪些 mod 轉進基礎庫、轉 OK 卡時不錄進卡內。改了清單或轉換新 mod 後執行 `ok-extract <遊戲> --oklib shared-ignore <base_v1>`（**先 `cargo build --release` 再重建索引，重建後要把 UE 兩個目標也建一次**：索引的 schema 由寫它的那支 ok-extract 決定，UE 裡連結的 Rust 比它舊就會整個忽略索引，開卡每個 GUID 都查不到、部件大量缺失，見 Docs/ERROR_LOG.md 2026-11-27），重新產生基礎庫的非共用模型清單 `base_v1/models/.gitignore`（沿用舊檔名，不進版控）與 `shared_mods.txt`，再用 `original_data.lua manifest-add` 更新 manifest。從清單移除 mod 後，既有 OK 卡可能缺資料開不了卡（mod 覆蓋原版路徑時每張卡都受影響）：用 `Tools/ok_cards.lua verify <卡資料夾>` 檢查，失敗的卡用 `ok-extract X:/NoGame --oklib seal <base_v1> <卡> --out <資料夾>`（或 `ok_cards.lua reseal <卡資料夾>`）把基礎庫的資料補進卡內（`okId` 不變）。**seal 補不了 `okLt` 的缺口**：開卡報 `the OK card has N unanswered question(s) its open needs`（例如 `okLt me-shader …`、`okLt cat 105 343`）是卡內沒錄、基礎庫也答不出的目錄答案，seal 是帶著 `X:/NoGame` 跑、只搬索引與記錄，答案不會多一條。那種要 `Tools/lua/lua.exe Tools/ok_cards.lua remake <卡資料夾> --game <遊戲>`：**拿這張 OK 卡自己的原作資料＋遊戲的 mods 再做一次**，`okId`、語音（`okVo`）、暱稱與捏人參數原樣保留。**不要**講成「用原作卡重轉」——全新轉換的 `okId` 是新卡自身的雜湊，名字、存檔、語音全部對不上（2026-12-01，見 [Docs/ERROR_LOG.md](Docs/ERROR_LOG.md)）。
  - 改動基礎庫或 `gamefs`／`oklib` 後，在乾淨 clone 跑 `kks-verify` 與 `okcard-check ... live`，並和完整本機基礎庫的結果對照。
  - **程式修好了、基礎庫還錄著舊答案**：轉 OK 卡與開 OK 卡都重放基礎庫錄好的查詢（`meshes_for_maindata`、`me-shader` 等），改了這些查詢算出來的東西，舊紀錄不會自己更新，CLI 直接讀 zipmod 對了、OK 卡照樣錯（2026-11 C 組 `me-shader`、2026-12-01 F 組 C034 絲襪）。改到被錄的查詢時：寫一個列出受影響來源的掃描（`oklib_convert.rs` 的 `sources_with_*` 原作測試，輸出一行一個 label），再以 `OKLIB_REFRESH=<查詢> ok-extract <遊戲> --oklib convert <base_v1> 8 @<清單>` 只重錄那些來源，不整庫重建；重錄前備份 `base_v1`（`convert` 也會重寫 `sources.okidx`），前後各跑 `Tools\ok_cards.lua verify <卡資料夾> --sample N` 對照，**重錄後舊卡可能缺新問題的答案而打不開**（範圍交協調者；嚴格卡目前只能從原作卡 remake 再 `set-identity` 寫回 okId，`reseal` 封不了）。先分清哪一類：只有由庫作答的來源（原作、共用 mod）刷新庫才有用，第三方 mod 的答案在各卡 pack；由庫作答的來源要刷，先說出不刷畫面會錯在哪，說不出就不刷（2026-12-01：141 個裡只有 `co_bra_00` 由庫作答，刷了 51 張卡打不開、說不出修好什麼，沒刷）。非共用 mod 錄在每張卡自己的 pack（重轉該卡）；遊戲資料夾的 `.ok_cache.sqlite` 也存著舊 prefab 結果（改 prefab 篩選時在 `entries.rs` 的 sql key 加版本標記，不動 `CACHE_VER`）。基礎庫是每棵樹自己的，別組的樹由協調者安排。細節見 [Docs/OK_BASE_LIBRARY_PLAN.md](Docs/OK_BASE_LIBRARY_PLAN.md)「程式修好了、錄好的答案還是舊的」。
- **StreetSocialCity**：`StreetSocialCity/` 是使用者建模中的另一個 UE 專案，不進版控，也不要去動它。
- **遠端**：`origin` 是 `https://github.com/damody2026/OK_Studio.git`（公開倉庫）；引擎分支 `UE5.8-physX-5.11-ok` 在 `https://github.com/damody2026/UnrealEngineOK.git`（引擎 checkout 的 remote `ok`，推送用 damody2026 帳號）；公開倉庫不能有版權物：原作與 mod 資料、角色卡、商用外掛、從網路下載的參考文件、拍到原作角色的截圖或影片都不提交。單次推送超過 2 GB 會被 GitHub 拒絕。
- **雙線開發**：C（`C:\portable\OpenKoikatsu`，`master`，引擎 `D:\PhysX\UE5.8`）做大世界；E（`E:\OpenKoikatsu`，`duo2`，引擎 `E:\PhysX\UE5.8`）做 1 對 1 互動與 OK Studio。規則見 [Docs/DUAL_LINE_DEVELOPMENT.md](Docs/DUAL_LINE_DEVELOPMENT.md)。
- **腳本與工具**：專案腳本用 Lua（`Tools\lua\lua.exe`），不新增 `.py`／`.ps1`；交付的工具用 Rust。
- **錯誤紀錄**：做錯的事與修正寫進 `Docs/ERROR_LOG.md`（街頭相關寫 `Docs/STREET_ERRORS.md`），兩邊合併時兩邊的列都保留。
- **打完包要走一輪**：打包腳本的自檢只看檔案在不在；套件裡的讀卡器／OK Studio／街區起不起得來、
  開不開得了卡、設定重開還在不在，是另一半，而且**在 checkout 裡永遠是綠的**。打完包跑
  `Tools/tests/package_reader_smoke.lua`、`package_studio_smoke.lua`、`package_street_smoke.lua`
  （套件資料夾當參數），用法見 [Docs/STREET_SOCIAL_GAME_MCP.md](Docs/STREET_SOCIAL_GAME_MCP.md)。
- **每一支 smoke 測都要有反面測試**：把它依賴的某個散檔搬走、確認那一步真的 FAIL，再放回去。
  沒做過反面測試的檢查，不知道它測不測得出來（2026-11-28：少了 `effects.json`，OK Studio 照樣起得來、
  item 目錄照樣是滿的，只有效果清單空了）。
  反面測試不只是確認「測得出來」，還要確認**守門方式本身選對了**：圖守不住的東西要改用計數或別的證據，
  不要因為兩張圖一樣就以為過了（2026-12-01：毒化 shader 名字後畫面仍 pixel-identical，
  因為錯掉的名字問的是鏡頭外的 shader 家族，守門只能靠計數）。判顏色、判細部件在不在，
  一律看原尺寸圖，縮圖只用來挑哪幾張要看原圖（同日：縮圖裡白膝襪和淺色腿分不出來，誤報成缺件）。
  **守門響了要查到底，不要先替它找一個聽得通的理由把它關掉**：那個理由可能剛好也成立，所以更難發現
  （2026-12-01：`SAMEASPREV` 報「讀卡器沒換角色」，被解釋成「這兩張剛好是同一個角色的卡」而關掉，
  實際上畫面真的還停在前一張，因為後一張從來沒載進去）。對照圖也要同狀態（同服裝、同姿勢、同場景、
  同光照）才算對照，不同狀態的參考圖會判出假回歸（2026-12-02：差一點為此回退一刀 12 張變好的改動）。
  **量測在某些輸入上明顯壞掉，就要懷疑它在其他輸入上也壞**：不要只把那幾筆丟掉，要回頭把同一個量法量過的
  全部重量一次（2026-12-02：襪子的亮度門檻在 65°／75° 把緊身衣吃進來，當下只丟掉那兩筆，換成彩度分割重量
  才發現 55° 的結論整個反了——原作只掉 7%，我們掉 41%）。同理，**「資產裡寫著什麼」不等於「執行時用什麼」**，
  **「量不出來」也不等於「排除」**（同日：貼圖的 `m_Aniso` 全是 1 就把各向性過濾排除，但 Unity 的
  `QualitySettings` 設 `ForceEnable` 時會覆寫它）。**讀數裡的名字也是資產**，底層還會再翻譯一次
  （同日：sampler 讀出 `AnisotropicPoint`，看起來 mip 還是 point，但 `D3D12State.cpp:262` 把
  `AnisotropicPoint` 與 `AnisotropicLinear` 放在同一個 case，開了各向性就都是 `FILTER_ANISOTROPIC`，
  那一欄根本不生效——差點為此去改一個沒有作用的設定）。
  **毒化或開關量出「畫面沒變」時，先證明開關真的在被跑的那條路徑上，再把它當成排除的證據**：做一次正控
  （把開關改成必定看得出來的效果，例如整件塗紅或直接不畫），畫面有變才代表開關到得了（2026-12-02：
  開關加在 `KKForgeAlpha.cpp`，但讀卡器的部件走共用執行期材質 `M_ForgeAlphaTranslucent`，開關碰不到，
  `changed_px=0` 被當成「深度與混合順序已排除」，搬到 recipe 選擇處才發現那正是成因）。
  **量測的解析失敗絕對不能產生一個「通過」的值**：讀不到欄位就印出原文並記為失敗，不要 `or 0`／預設零
  ——否則工具壞掉會長得跟「完全相同」一模一樣（2026-12-02：比對腳本的 `io.popen` 引號錯，每次
  `image_diff` 都失敗，解析退回 0，全 101 張印出 `mean 0.000 / worstTile 0.00`，守門自己在說謊）。
  **一個會安靜停止輸出的上限，和一個說謊的守門是同一種東西**：額度用完就不印，看起來和「沒有別的
  要報」一模一樣（2026-12-04：`OKMODS unanswered` 的 20 行上限是行程級的，c01 一張用光，後面每張卡
  一行都不印，據此判「讀卡器只在第一張卡印」，整個結論是假的）。上限要麼按卡／按回合重設，要麼
  在截斷處印一行「只列 N 行、其餘只計數」，並在下一輪印出上一輪漏了幾個。
  同理，**取圖方式要先確認跨輪穩定**：`reader_call screenshot` 會裁到角色外框、那個矩形每輪都不同，
  適合單卡固定機位的局部量測，不適合跨卡／跨輪的整圖比對（同日：裁到共同大小也救不了，錨點不同）。
  **重拍到過守門為止時，留下的那張不是第一張就過的那張**：守門只證明了它不含被守的那一樣，不代表
  它對（2026-12-04：角落守門擋得住介面，擋不住讀卡器還在忙時拍到的中間狀態。那一趟 c02／c04 各拍了
  3 張、前兩張判成有介面丟掉、留下第三張，於是「硬邊斑塊消失」被記成一個開關的功勞，而那個開關
  逐位元沒有改到任何東西）。所以「噪聲底 0.0、逐位元可重現」只對第一張就過的圖成立；一旦發現守門
  漏掉一類東西，要把同一把尺量過的圖按「拍了幾張」分類，列出留下後面那張的、以及它們支撐過哪些結論。
  **一個說法被兩個獨立的錯誤打斷時，修好一個不會把它還回來**：要把它拆成幾條腿、一條一條說現在的狀態
  （2026-12-04：「只有 `OK_NORMAL_RAW=0` 讓硬邊斑塊消失」的腿 A「開關到得了身體」確實被更正回成立，
  腿 B「那張圖顯示斑塊不見了」卻還是忙碌中拍到的中間狀態；差一點整條恢復，又去拿同一張無效的圖下結論）。
  同一天還踩到**儀器只裝了一半，它的沉默被當成「排除」**：那行貼圖 log 只裝在衣服／配件那條路，身體的
  `_NormalMapForMatCap` 走另一層，於是「log 裡沒有它」被讀成「沒有這樣的貼圖」，進而判成開關是 no-op。
  **一個名字的切法本身就是一個未經量測的假設**：切錯了而症狀剛好對得上，是最難發現的一種
  （2026-12-04：卡片的鍵 `is_normalmapformatcap` 被讀成「NormalMap **Format** Cap（matcap 法線的格式）」，
  宣告其實是 `_Is_NormalMapForMatCap`＝「**is** NormalMap **For MatCap**」，而程式裡它是
  `mad(cb0[32].xxx, r7, r3)` 的乘數——一個強度，不是格式選項。誤讀剛好和當時量到的「斑塊跟著 matcap
  法線走」吻合，於是連著兩輪拿它當成因候選，還據此設計了一條分流的臂）。鍵名全小寫時更要先去讀宣告。
  **這個誤讀影響的是解讀，不是搜尋**——同日那次 grep 找不到讀取點，原因是
  **`-Include *.cpp,*.h,*.usf,*.ush` 漏了 `*.inl`**（綁定表住在 `.inl` 裡），而 `Select-String` 本來就
  不分大小寫。所以另記一條：**一個把副檔名列白的 grep，找不到時長得跟「不存在」一模一樣。**
  **而且「範圍」不只是副檔名：一個按名字猜出來的掃描範圍，和一個完整的掃描，在輸出 0 筆的時候
  長得一模一樣**（2026-12-04：找 `toon_eyew_lod0` 的宣告，掃了 `oo_base`／`mm_base`／`mt_eye*`／
  `mt_face*`／`custom`／`list`／`sprite`／`communication` 得到 0 筆，而**眼線材質掛在頭上**、
  `bo_head*` 從來沒進範圍；真正的宣告就在 `bo_head_00`／`bo_head_50` 裡。更糟的是那個「0 筆」
  被拿去支撐「所以只能靠我們自己移植的表」——**把一個範圍漏洞當成了證據層級的理由**）。
  所以 0 筆一律寫成「我掃過的範圍是 X，這個範圍裡 0 筆」，不要寫成「沒有」。
  **一個只抓劇變的計數，拿來說「沒變」的時候，也長得跟真的沒變一模一樣**（2026-12-04：
  `image_diff` 的 `changed_px` 只數亮度差 > 80 的像素（`Tools/ok-game-mcp/src/main.rs:579`），
  而 c03 那塊最差的 24×24 平均差只有 52.5，於是同一筆同時印出 `changed_px 0` 與 `mean_in 20.11` ——
  差點據此判定「這張卡沒受傷」，並把一個只覆蓋一半的機制當成完整的成因）。
  判有沒有變一律看 mean／mean_in／worst，只抓劇變的欄位只能當旁證。
  **每一個「全部」旁邊也要帶分母**（2026-12-04：`allR255=true r255=4194304/4194304` ——
  有分母才排除「全部」是零像素的空洞真理）。這是下一條的另一面。
  **`git checkout <commit> -- <檔>` 取的是那個 commit 當時的整個檔案，不是那個 commit 的改動**
  （2026-12-04：部分 cherry-pick 時這樣取，`card.rs` 變成 +59 而不是 +39，多帶了別人的二十行）。
  要套一筆改動就 `git diff <c>^ <c> -- <檔>` ＋ `git apply --index`，**並把行數和原 commit 對一次**
  —— 成本接近零，卻能分開「套了那一筆」與「套成了那個 commit 當時的整個檔」。
  **「逐位元不變」只能用在工具的輸出 hash 上，不能用在截圖上**（2026-12-04：協調者把 flip 實驗的
  正控判准寫成「c07／c08 必須逐位元不變」，而螢幕截圖經過渲染器，兩次 default 之間本來就不是
  逐位元相同）。截圖的判准是**落在同組態 A-vs-A 的噪聲底內**。登記預測時兩者要分開寫。
  **一個用別的圖做的對照，不能替這張圖背書**（2026-12-04：flip 的 B 臂拍 c06，而 c06 的身體法線是
  492396 bytes、和有斑塊五張那張 `cf_body_00_base_n`（3539051 bytes）**不是同一張圖**
  ⇒ 它只說明「c06 那張圖對翻轉不敏感」）。和「同尺寸的通過例不能替別的尺寸背書」同一條。
  **一對「成對改」其實是三件：存的位元、我們寫的旗標、以及我們不寫時哪個呼叫點的預設適用**
  （2026-12-04：協調者裁「讓 matcap 也變成 raw／**無紀錄**」，而兩個落點經不同呼叫點到 UE ——
  body 在 `KKRuntimeMaterial.cpp:306` 帶 `Linear=true`（缺紀錄 ⇒ 線性，所以 body 無紀錄沒事），
  matcap 走 `:302` 泛用回圈帶 **`Linear=false`**（缺紀錄 ⇒ **sRGB**）⇒ 存 raw 而槽說 sRGB，
  **正是「拿掉 encode 卻留著 srgb=1」那條規矩禁止的組合**）。
  **「無紀錄」不是中性的，它繼承呼叫點的預設，而那個預設在兩個落點上不同** ⇒ 一律**明寫**旗標。
  **而協調者拿一個「範圍」當裁決的理由時，那個範圍必須是量到的，不是讀程式形狀得到的**
  （同日：協調者以「範圍只有 `push.rs:525` 那三個 slot、不碰 `accessories.rs`」當選擇那一刀的理由，
  而 body 部件的 matcap 落點**正是** `accessories.rs:847`（`:829-831` 的條件是「材質是 KKUTS／KKUSS」，
  **不限配件**）⇒ 照那個範圍落刀，五張有斑塊的卡**一行都不會改**，而一個 no-op 在那些卡上
  **長得和「改了但沒用」一模一樣**）。量到的形式是**寫入者標籤**；
  而 `accessories.rs:841-846` 自己的注解早就記著這一層以前在儀器裡看不見 —— **同一個地方咬過兩次人。**
  **一個守門的比較對象可能是一個代理；改動讓代理失效不等於讓主張失效，而兩者長得一樣**
  （2026-12-04：`the_me_override_srgb_arm_reaches_overrides_only` FAILED，它的名義主張是
  「`OK_ME_NORMAL_SRGB` 的臂是關著的」，而比較對象是 `normal_map_stored_png`（**無 slot ⇒ gamma 那條
  表示法**）—— A 線沒有用這個聽得通的理由把它關掉，而是把比較對象換成**同一個 slot、
  `me_override=false`** 的輸出（它名義上那件事本身），再做反面測試證明它還有牙：
  arm OFF → ok、`OK_ME_NORMAL_SRGB=matcap` → FAILED（同一個斷言、同一句訊息））。
  做法：**把斷言改寫成它名義上那件事本身，再反面測試一次證明它還抓得到**，
  並在注解裡寫明「某日起某個跨 slot 比較不再等價」。
  **一行 log 的某個欄位可能是呼叫點傳進去的常數**（2026-12-04：A 線看到兩行 log 的
  `srgb=false`／`srgb=true` 就開始推「兩個落點的 override 狀態不同，所以 flip 也不同」，
  而 body 那一行的 `srgb=false` 是儀器自己寫死的字面（`extract.rs:741` 傳 `false`））。
  **它不是印了舊值，它從來不是資料，而它長得和資料一模一樣** —— 比「印舊值」更難發現，
  因為連「上一筆」都沒有。做法：**儀器印一個欄位之前，先確認那個值是沿著被測路徑流過來的，
  不是呼叫點補的；補的就印 `(const)`。**
  **一個毒化式量測跨相機距離時，mip 串流會把毒化刷掉，而那和「上傳到不了 GPU」長得一樣**
  （2026-12-04：mip 串流按畫面大小決定哪幾層駐留 ⇒ 近景時 mip 1..10 可能根本不駐留，
  切到遠景才從磁碟載入那幾層、**覆蓋掉毒化** ⇒ 「遠景沒變化」是串流的產物）。
  做法：**每一次改 `ortho_width`／focus、拍之前重印那張貼圖的每層 FNV 與 `all_resident`** ——
  逐字相同才算這個取景的讀數有效；有任何一層變回去就在這個取景重新毒化再拍，
  並**把「切相機會刷掉 mip」本身當一筆讀數報出來**（它會改變以後所有毒化式量測的做法）。
  **而一個「正控」的臂若不是被檢查那一格的同一個取景，它就不是對那一格的檢查**（2026-12-04：
  遠景正控原本打算用「正交寬 280」當 torso 近景的替身，而上一格量的是
  `--ref KKShotCoord12 --k 980` ⇒ 若兩者不是同一個取景，它檢查不到上一格；若是同一個，
  就該用原來那組參數讓兩趟能並排）。**而這類實驗要登記第三種結果：兩個取景都發火 ⇒
  和上一格的讀數衝突 ⇒ 不要挑一邊，去查兩趟之間差了什麼，查到底之前寫「衝突，未解」**
  —— 「大概是因為遠一點所以更明顯」聽起來很合理，而它會把一個真的衝突關掉。
  **每一個取景要有自己的噪聲底，不要沿用別的取景的。**
  **一個被自己的預先登記判准否證的預期，比一個被證實的預期值錢**（2026-12-04：B 線登記
  「兩條竖線都不落在 1/16 的帶邊界上、約 u≈0.41／0.48」，拍完是**正好落在相鄰兩個帶邊界上**）——
  它排除了「我們看到的是自己想看到的」。**所以預期要寫得可被否證，而且允許是推的；讀數不行。**
  **而一個靠「數出來」的座標是估計，不是讀數**（同日：帶號 6/7 是從 u≈0.4 的粗估數出來的，
  確定的只有「相鄰兩個帶邊界、間隔正好 1/16」）。**一個估計出來的座標會把下一個人送到錯的位置，
  而「那裡什麼都沒有」會被讀成「那樣的東西不存在」** ⇒ 尺規的每一格要**自帶身分**
  （唯一可辨認的圖樣，加一個不對稱的參考記號防左右讀反），而在它變成讀數之前，
  下一步要**列出全部候選位置的清單**，不要去檢查那兩個估計的位置。
  **而「邊界落在貼圖座標上、而貼圖內容在那裡是平滑的」是一個可以指方向的組合**（同日：
  逐列掃 384、448 與全部 15 個 64 倍數列都沒有台階 ⇒ 不連續**不在圖裡** ⇒ 指向網格／UV 那一層，
  接縫處顶点裂開、兩側切線可以不同，**而圖是平滑的正是預期**）。
  **也要記得把一個詞底下的兩件事分開**（同日：毒化後「線外側的亮帶消失、暗斑形狀不變」
  ⇒ 亮帶／竖線走 `_NormalMap` 這條路徑，暗斑不來自任一張貼圖的內容 ⇒ **兩個現象，不是一個**，
  而在那之前兩件都叫「斑塊」）。
  **一個被修掉的症狀會把一個還活著的資料缺陷藏起來**（2026-12-04：街區 #17/#20「對話背景是廁所」
  改了 `SpotFor` 的座位選法而修掉，守門 0/6660 對舊選法 14/6660；**但餐廳的錨點資料把 5F 卧室的
  家具算給了餐廳**，那一刀沒動 ⇒ 她現在站在卧室書桌旁，而那個資料缺陷會繼續產出別的錯背景，
  **只是不再是馬桶所以沒人會回報**）。清單上那一列變綠之後，那個缺陷就**失去了它在清單上的位置**
  ⇒ **症狀與資料是兩列**，修了症狀要同時把資料那一條立出來，不要折進同一列的「結案」。
  **而一條回報的狀態，憑據是提交與守門，不是協調者記得**（同日：C 組問五條舊的「你那邊有沒有收下
  驗證」，協調者沒有逐條紀錄，於是照實說沒有，**不補一句「我確認過」讓它看起來更穩**）。
  **一條經第三方轉述的判斷，要問它的原始來源是讀數還是推論**（2026-12-04：B 線轉述給 A 線的
  「大片落在正面平坦、近距離的區域，所以 mip 這條在那些位置解釋不了」，而原始來源是協調者，
  協調者在同一輪就說了「那句話是我說的，我沒量過」；A 線據此放棄了一個方向，
  而那個方向後來被量出來才是對的）。**轉述者沒有說謊，它只是沒帶來源，而轉述會把「我推測」
  磨成「我們知道」** ⇒ **收到一條會讓自己放棄一個方向的判斷時，回問一句「這是量到的還是推的」再轉向。**
  撤回時要分層：**當時放棄是錯的（依據是轉述的推論）／現在那個方向成立是對的（依據換成了帶正控的
  讀數）** —— 兩件分開寫，否則以後讀起來像「他猜對了」。
  **而一個「讓兩邊相同」的修法，要說清它關掉的是不對稱還是絕對值**（2026-12-04：(B′) 讓 matcap 槽走
  body 同一個分支，於是「兩邊各自自洽的一對」變成同一對 —— 但對 `source_program || is_glasses`
  為真的部件，兩個落點會**一起**留在 encoded-mip 那條路上 ⇒ 兩邊一起偏離的可能性仍然開著）。
  正確的寫法是：**它結案的是「兩個落點表示法不同」，而「哪一種表示法與原作相同」從兩份變成統一一份，
  所以更好量，不是被解決了。**
  **而守門要斷言的是「在任何規則下都相等」的那個形式，不是「數值上恰好相等」**（同日：斷言同一部件
  兩個落點的 `(stored bytes, srgb, mip_policy)` **三元組相等** ⇒ 在任何降採樣規則下每一層 mip 都相等，
  不必模型化 UE 的 reducer；而只改旗標的那個版本三元組不相等，這個守門根本寫不出來）。
  **一個毒化式的量測，最強的活性證明常常是順手量到的那一筆，要把它升級成正控**（2026-12-04：
  斑塊那塊毒化 `_NormalMapForMatCap` 的 mip ≥1 落在噪聲底內（c01 mean 0.085／底 0.085），
  而同一把尺毒化 c01 的 `_NormalMap` ≥1 層得到 **317 個像素差超過 80，全在輪廓那些掠射角**
  ⇒ **這條量法抓得到 mip>0 的取樣，只要那裡真的在採** ⇒ 那兩張「在底內」不是方法不靈敏，
  是那塊真的只採 mip 0）。**沒有這一筆，「在底內」和「這條量法量不到這種事」分不開。**
  **而一個對照組的失效模式要先問那個資源是不是跨對象共用的**（同日：`ForMatCap` 是跨卡共用物件、
  毒化會殘留到下一張卡 ⇒ 每張卡各開一次，不混在同一趟）。
  **一個提早結束的 run 印出的 0 行，和真的 0 行長得一模一樣**（2026-12-04：A 線第一趟負控 0 行，
  但那趟 `LASTEXITCODE=1`（OK 卡超過體積上限而拒寫）⇒ 那個 0 不是讀數。它作廢重跑，先正控
  （`parts=22 entries=47`，同趟 `MISS` 與有值的紀錄**都出現** ⇒ 兩種渲染彼此可分），
  再負控拿到 `LASTEXITCODE=0` 的 0 行）。**每一個 0 行旁邊要帶那一趟的結束碼**，
  這是「安靜給出通過外觀的通道」的又一個變體。
  **懷疑的理由成立，不等於被懷疑的結論錯**（2026-12-04：A 線發現 `_NormalMapForMatCap` 真的在
  `KKUTS_EXTRA_TEXTURE_SLOTS` 裡（`lib.rs:283`），而 `unity.rs:5694` 對那張清單寫的是原始
  `mip_count` ⇒ 兩個站都**能**寫這個鍵，於是它要撤回「那一位是刻意的字面 1」。
  加了寫入者標籤再量：贏家是 `mark_native_runtime_normal_texture`，而
  `unity:kkuts_extra_slot` 那一趟發火 25 次、一次都不是這個鍵 ⇒ **原說法成立，撤回才是錯的**）。
  **兩個站都能寫同一個鍵時，分辨的成本是一個標籤，不是一次撤回。**
  **而「兩邊一致」什麼時候是忠實性條件，要從來源的機制說出來**（2026-12-04：ME 把**同一個 Texture
  物件**指給兩個 property，而 Unity 的取樣設定長在**貼圖**上、不長在 property 上 ⇒ 原作不可能對
  這兩個槽用不同的 sRGB／mip 色彩空間 ⇒ 「兩個落點相等」在這裡**本身就是一條忠實性條件**，
  不是「讓我們內部一致」）。**沒有這條來源側的論證，同一個修法就只是挑了一側。**
  **「0 個讀取點」要先問這個鍵是給誰讀的**（2026-12-04：`_OKSourceNormalMap` 在 UE 側 0 命中是真的，
  **而且毫無意義** —— 它是 Rust 內部的來源紀錄，本來就不跨 ABI（`head_body.rs:222/246/332`、
  `push.rs:405/526`、`accessories.rs:838` 都在讀它）。協調者不只採信，還順手配了一個機制
  「UE 換版本改了預設會無聲改變而沒有測試會響」）。**一個按設計如此的鍵，它的 0 命中和一個懸空的鍵
  長得一模一樣，而數字本身是對的** —— 所以比「掃描範圍漏掉」更難發現，也更容易被配上一個機制。
  **而一個候選被自己的預先登記判准殺掉之後，要把它曾經解釋的那個觀察還原成「沒有歸因」**
  （2026-12-04：遮罩在那兩條竖線的位置是平的 ⇒ 「1024² 夾值 ⇒ 階梯硬邊」死，
  而那兩條線**回到線索狀態**，不是跟著一起死）。
  **而「相消」只在某些條件下相消：排除一條 gamma 候選時要寫明那個讀數在哪一層成立**
  （2026-12-04：兩個落點的 encode／decode 在 **mip 0** 相消 ≤1.023/255，據此排除了 gamma 往返；
  但 `EncodedMips=true` 正是關掉那個相消的那一位 ⇒ mip N>0 在已編碼位元上取平均、取樣器再 de-gamma 一次，
  decode 是凸的 ⇒ 系統性偏低且隨局部變異數增大。**於是「gamma 往返」與「mip 色彩空間」不是兩條候選，
  是一條**）。排除一條時把成立範圍寫進那句話裡，否則它會在別的範圍上復活而沒人注意。
  **一段文字被引用過，不代表它被讀完過**（2026-12-04：A 線在兩則訊息之前就把
  `SESSION_CACHE_REVISION` 變更清單的第 45、46 條逐字貼出來過 —— 為了確認「改 transform 要把
  revision 升到 52」而讀它，而**同一段文字同時是「de-gamma 那條該不該做」的答案**，
  那條假設 11-29 就被量過並當成 bug 移除了）。所以：**那本變更清單是一本決策帳本**，
  每一條都是「某個輸出改過，而且當時有人判斷過」⇒ **要動一個 transform 之前，先把它從尾巴往前讀一遍**
  （比 `git log -S` 便宜，它是人寫給後人看的摘要），**而讀它的時機是「設計量測之前」，不是「落刀之前」。**
  **量出來的位置要換成被測物的單位，不要留在螢幕像素**（2026-12-04：五張斑塊卡的兩條豎線在像素上
  各卡差到 15 px，看起來像「位置不一致」；換成身體距離後是 −2.35／+2.26、−2.57／+2.52、−3.07／+2.98 cm
  ⇒ **對中線對稱，而且胸最大的那張最寬 ⇒ 跟著身體走，在模型／貼圖空間**）。
  **用錯的單位量，一條真線索會被自己否掉。**
  **「共用 ⇒ 不能解釋症狀的分佈」是錯的推論：共用的是圖樣，不是強度**（2026-12-04：協調者把
  `_Set_MatcapMask`（原作 4096²、我們 1024²）降級，理由是「四張卡共用同一張遮罩 ⇒ 分不出有無斑塊」；
  但遮罩提供**空間圖樣**、weight × `_MatCap` 提供**可見度** ⇒ 圖樣共用、強度不同，
  而沒有斑塊的 c03／c10 正是「圖樣在那裡但顯不出來」）。這是「差在哪 vs 差多少才看得見」的同一條，
  只是套在共用資源上。
  **一個不跟幾何走的邊界，說的是誤差在貼圖空間組織**（2026-12-04：五張斑塊卡都有兩條筆直的豎向
  邊界，胸骨兩側、原圖 x≈740 與 x≈855，從鎖骨貫穿到大腿，橫過乳房與腹部的曲面也不彎，
  五張位置幾乎相同 —— 打光的誤差會跟著曲面彎、幾何的誤差會跟著網格走，而位置相同是因為同一份 UV）。
  **這類觀察要記成「沒有歸因」才還能當線索用** —— 當場替它配一個機制，這條約束就會被那個解釋吃掉。
  **「範圍內 0 筆」是雙向的規矩**（2026-12-04：街區回報「C++ 裡沒有任何地方改寫行程段的地點」——
  那句話在它自己的範圍內是真的，而協調者讀成了「沒有地方改寫」；真正的改寫在 **Rust** 的
  `plan::reachable`）。**報的人要寫明範圍，讀的人不可以把「範圍內 0 筆」讀成「不存在」。**
  **一個在乾淨 checkout 上跑的測試套件，和一個在完整本機樹上跑的，不是同一個量測**（2026-12-04：
  `git worktree add --detach` 開出來的樹沒有不進版控的原作資料（`Content/IndependentResources`、
  `base_v1`），全量 2.12 秒跑完、15 個失敗全是缺資料，主樹是 180 秒）。所以 worktree 式的歸屬測法
  對任何依賴本機資料的測試**無效**；`git stash` 反而可行（它留在原地、那些資料還在），
  但共用工作樹上不能 stash，**只還原自己那幾個檔再跑、跑完還原回來**才是這裡的做法。
  **判歸屬只能用「同一棵完整樹、只差那幾個 hunk」。**
  **一個危險用一個例子命名，就只會被按那個名字去找**（2026-12-04：協調者警告「開卡的
  `.ok_cache.sqlite` 鍵裡沒帶 override 來源會把新行為蓋掉」，形狀對、地點錯 ——
  真正的那個是 `SESSION_CACHE_REVISION`（`oklib.rs:1619`／`:1701`），而它的變更清單第 45／46 條
  正是同兩支法線 transform 之前的改動）。所以這類警告要寫成**「落刀前把這條路徑上的所有快取列出來，
  逐一確認鍵裡有沒有帶這次改的東西」**，不要點名其中一個。
  **而升了快取版本本身也要有反面測試**：同一張卡連開兩次，第一次冷讀（寫快取）、第二次暖讀，
  確認暖讀的輸出也是新的 —— 只驗冷讀等於「bump 有沒有生效」從來沒被量過。
  **名字相鄰、類型不同的欄位是最難自己發現的誤讀**（2026-12-04：`mip_count`（真的層數，可以是 11）
  被塞進 ABI 定義為 0／1 政策的 `mip_policy`，而 A 線先把兩者看成同一件，推出「我們不做 mip」——
  **誤讀之後症狀還對得上**，所以更難發現）。那個政策於是變成「來源剛好只有一層 mip 嗎」，
  和它的定義無關。**同族的修法也不是機械的**：把數量換成 0 或 1，**各自是一個關於那批貼圖是什麼的主張**。
  **一條回報說「查不到／沒有了」，先問它是怎麼知道的，再決定要不要為它派工**（2026-12-04：
  街區回報「那兩輪的 prompt 已被滾掉」，協調者據此派了一整件「不滾動落檔」；
  實際是 `store.rs:11/174` 要超過 50 MB 才輪替，那份 trace 只有 7.4 MB、66 筆就是全部請求 ——
  **一個搜錯了的搜索，和「真的沒有了」長得一模一樣**）。同一天協調者還接受過一個量錯層的否證
  （拿「位元組還不同」去否掉一個關於著色器值的假設）—— **兩次都是把推論當讀數接下來排工作。**
  **「讓我們內部一致」和「和原作一致」是兩個不同的目標，而只有後者是結案條件**（2026-12-04：
  原本定「matcap 落點對齊我們自己的 body 落點」，但若兩個落點都偏離原作，內部一致只會
  **把一個全局的偏離藏起來**，讓它更難被後續量測看見）。
  **一個指令和一條硬安全規矩衝突時，要拒絕、說明為什麼、並給出答同一個問題的另一條路**
  （2026-12-04：協調者要求 `git stash`，而這是共用工作樹、stash 會把別的 session 未提交的 hunk
  一起捲走；A 線改用 `git worktree add --detach` 在同一個基準另開一棵，答的是同一個問題）——
  不是照辦，也不是沉默地跳過。
  **一個開關要有兩側的控制：「不該作用的地方沒作用」和「該作用的地方真的作用了」**
  （2026-12-04：flip 實驗的正控只守住作用過寬，而少了另一側時
  **「畫面幾乎不變」和「開關根本沒套上」長得一模一樣**）。每個臂都要抓到那一行證明它走了哪一支臂，
  **抓不到就不是「幾乎不變」，是「沒量到」。**
  **每一個「沒有」旁邊都要帶一個非零的總數當活性證明**：這是上面「儀器只裝了一半，它的沉默
  被當成排除」那條的做法（2026-12-04：grep ME 的 `_MainTex` 覆寫得到 12 張全 `(none)`，而那行
  log 根本沒裝上——`diagnostics` 要 `OK_DIAG`／`OK_APPEARANCE_PROFILE`；改成每張連
  `ME MainTex role=head` 的**總筆數**一起印之後，「0 筆眼線而總數非 0」才是量到的沒有）。
  沒有活性證明的 0 筆，和儀器沒裝上長得一模一樣。
  **一條 log 的出現與缺席，量到的是「執行到那一行的全部條件」，不是那一行文字講的那件事**
  （2026-12-04：c01 只印 kage 一行、c09 印兩行，被讀成「兩份材質各自判查不查得到」；
  真正的原因是那條 `eprintln` 前面還有一個早退——`head_body.rs:359` ME 給了 `_MainTex`
  就在 `:390` return，**而那正好就是真正的成因**）。所以這一類誤讀是**結論錯、方向對**，
  最容易把錯的機制留下來，也最難發現。
  **排除法只有在名單完整時才會收斂**：一張舉例式的候選名單排到最後，會讓人以為「都排掉了，
  所以成因不在這條鏈上」，而那是假的（2026-12-04：`[cut: mottle]` 連排掉三條候選之後才去問
  名單是穷舉還是舉例）。所以排第二條之前就把名單攤開，說清楚它是從哪幾行程式逐行列出來的，
  並先想好「名單排空了下一個方向是什麼」——不要等排空才想。
  **一張名單要算穷舉，依據必須是「輸入的類型是封閉的」，不是「我想了很多」**（2026-12-04：
  把 `KKUTSProgram.inl:589-604` 逐行攤開，那十六行的輸入只有四類——貼圖取樣、cbuffer uniform、
  頂點插值、字面常數與純算術——每一類都在表上，所以沒有第五類可漏）。
  **而粗分類會掩蓋候選**：同一天把「z 重建」當成一條，實際上它橫跨一段純算術（沒有我們的輸入）
  與切線框架（真正開著的那一條），混成一條正好把後者藏起來了。
  **一張還有「未知」格子的名單也不算穷舉完成**——未知的那一格可能是候選，也可能不是。
  **一個分不出跑在改動之前還是之後的驗證，等於沒驗**（同日：`cargo test` 與加開關的編輯
  落在同一個背景工作期間，分不出先後，所以那一輪作廢重跑）。
  **「起點獨立於症狀」只管動機從哪裡來，不管那個讀數有不有效**（2026-12-04：拿一個
  「原作的 `_MatCap` 是 null」的讀數建了一整套解釋，還說它起點獨立於症狀；而那是對一個
  **float** property 呼叫 `GetTexture` 得到的 null——問錯型別的 null 和真的 null 長得一模一樣，
  API 不報錯，它只是回 null）。所以兩件要分開檢查：這個想法從哪裡來，以及這個數字怎麼讀出來的。
  更尖銳的版本：**一個「同時解釋四件」的解釋，正是最該先驗證其前提的那一種** ——
  解釋力越強，越該檢查它的輸入。
  撤回時要**分層**：前提作廢，不代表那個機制本身錯，也不代表順帶發現的別的缺口錯。
  **兩支不同實作算出來的 hash 根本不可比，低位相同也不是證據**（2026-12-04：原作與我們的
  `_MatCap_Sampler` dump「FNV 低 40 位相同、高位不同」被讀成「強烈指向同一份位元」；
  同一份位元跑同一支 FNV 全部位都該相同，位數對不上就說明兩邊不是同一支 hash 或不是同一個
  輸入範圍，而**那樣算出來的值連低位相同都不算證據**）。檔案長度相同也只說明編碼後大小一樣。
  **能直接逐位元比兩個檔案就不要比 hash**；真要比 hash，先證明兩邊是同一支、同一個輸入範圍。
  **量測工具自己也要正控**：一條 dump／比對路徑若在**任何**兩個輸入上都給出相同輸出，
  那「逐位元相同」什麼都沒量到（同日：兩個 property 的 RT dump 逐位元相同，被當成「原作兩張
  法線內容一樣」的讀數，而那條 dump 路徑從未在兩張已知不同的圖上驗過）。
  做法：拿兩個**已知不同**的輸入走同一條路徑，確認輸出不同，再把「相同」當讀數。
  **一個守門的反面測試，值自帶身分比「改一筆成可辨認值」強**（2026-12-04：街區那兩行 log 改成
  等待行印「line `<id>` readable until N」、放行行加印最後一句的 id，再用新舊兩趟對照 ——
  新程式兩處與同一秒的 `line said` 逐字相同、舊程式兩處都對不上）。
  「改一筆成可辨認值」只證明這一次印對了；**「值自帶身分 ＋ 同一個檢查在舊程式上 FAIL」
  既證明印對了，又證明這個檢查真的抓得到那個錯** —— 後者是永久的守門，前者是一次性的。
  **判一個 AI 判決對不對，要餵臨界輸入，不是跑整趟**：明顯不該觸發的輸入只證明它不亂開火，
  不證明它分得清邊界（2026-12-04：街區 #31 的「她要走了嗎」判斷，實測只餵過「她問他怎麼不說話」
  這種明顯不走的句子，而真正會傷玩家的是**誤判要走** ——「我等等還有事」「今天有點累」
  被判成要走，她就無故走掉）。做法：列一張臨界句表、每句登記預期判決，**直接餵給那個判斷本身**
  （不經過一整場對話），全對才收案，有一句不對就寫成已知邊界，不要改口說「大致可用」。
  **而一個不確定性的守門有它特有的陷阱：不要重跑到全綠為止。** 調真模型的判決同一句不保證每次同判，
  一輪全對不等於穩定（2026-12-04：街區 #31 的 `ok.Street.Test nudgejudge` 七句一輪全對）。
  改了提示、文字表或模型就重跑一輪，**翻掉的那一句原樣記下來、連同它翻的次數，每一輪都留著，
  不要挑一輪全綠的當結果** —— 那是「重拍到過守門為止」用在 AI 判決上。
  **正控必須落在失效模式之內，否則它和沒有正控一樣**（2026-12-04：探針的暫存 RT 用 `GetTemporary`，
  殘留只在**尺寸相同**時才發火；既有的「不同的圖給出不同 PNG」全是不同尺寸，碰不到這個失效模式，
  所以不算那一對 2048² 的正控。反過來，c03 那組同為 4096² 的通過例也**只**證明 4096² 那次畫進去了，
  推不到 2048² 那一對 —— 殘留是「上一張**同尺寸**的暫存 RT」，每個尺寸各自是一條獨立的路徑）。
  **而正控最好讓每一種失效各有一個可辨認的值，不要只做到「不是空的」**（2026-12-04：B 線把
  同尺寸的 `_MainTex` **插在被測的兩者之間** —— `_NormalMap`→`_MainTex`→`_NormalMapForMatCap`，
  三張都 2048² —— 於是殘留會讀出 `_MainTex`、沒畫進去會讀出洋紅、真讀數等於 `_NormalMap`，
  三種狀態彼此可分）。**「不是洋紅」只排除一種失效，「等於一個特定的錯值」同時排除兩種。**
  **兩棵樹對同一張卡選到不同的著色器家族，會讓所有跨樹比對失效**（2026-12-04：同一張 KK 卡，
  F 樹的 body 是 `MID_M_KoikanoSkin`（配方 `Koikano/main_skin`，參數裡完全沒有 matcap），
  E 樹走 KKUTS；而斑塊比對全在 E 樹做的）。`Plugins/`／`Source/` 是三組共用 ⇒ **兩棵樹行為不同
  就表示有一邊沒同步，和「不能讓別組編譯失敗」同一類，最優先查。** 在那之前**不要把兩棵樹的讀數
  並排**，也不要拿其中一棵的讀數去定另一棵的修法範圍。
  **跑別棵樹的程式要先給那棵樹的持有者一行時間窗，只讀也要** —— 鎖住那棵樹的 DLL 會讓它的
  editor 目標 `LNK1104`，**鎖 DLL 和寫檔是兩種不同的干擾**，核過 ini 沒變並不涵蓋前者。
  **一個串了好幾步的包裝指令，它的結束碼是最後一步的，不是最糟那一步的**（2026-12-04：
  `cargo test` FAILED 之後照樣跑完兩個 UE 目標，整個背景工作回報 **exit 0**、通知寫
  「completed (exit code 0)」）。**憑據必須是每一步自己印出來的那一行**（`test result:`、
  `GAME_EXIT=`、`EDITOR_EXIT=`）；包裝指令要在最後把每一步那一行匯總印出來，或遇到非零就停。
  **一個時好時壞的守門不帶資訊，它也會在真的壞掉時放行**（2026-12-04：
  `bundle_path_cache_validates_file_and_parser_lifetime` 的 `Arc::ptr_eq` 全量紅、單獨跑綠）。
  不要讓它以「非決定性」的名義留在驗證行裡 —— 那等於每次提交都帶一個會說謊的守門；另立一筆修掉它。
  **而「非決定性」不證明歸屬**：一個改動可以**引入**一個 flake，而引入的 flake 看起來就是非決定性。
  決定性的那一次是把改動 `git stash` 掉、在**乾淨的 HEAD** 上跑同一個全量；在那之前只能寫
  **「非決定性；歸屬未建立」**，不能寫「不是這一刀造成的」。
  **一個背景工作的 exit 0 配空輸出，和「它根本沒跑」長得一模一樣**（2026-12-04：`cargo test`
  的背景工作先回 exit 0，輸出檔卻是空的 —— 是讀得比它 flush 早）。**憑據是 `test result` 那一行，
  不是結束碼**；抓不到那一行就重跑，不要拿 exit 0 當測試過了。這和「額度用完就不印」同族：
  **一個會安靜給出通過外觀的通道。**
  **一個在來源遊戲裡不存在的閘門，今天「碰巧相符」，不是相符**（2026-12-04：KK 根本沒有
  `Convert Normal Maps` 這個設定（KKS 才有），而我們讀不到那個 key 時 `unwrap_or(true)` ⇒ 算出 true
  ⇒ 目前和 KK 的無條件轉相符；但有人在 KK 的 cfg 寫下一行對 KK 毫無意義的 `= false`，我們就停轉
  而 KK 照轉）。**我們在 KK 上有一個閘門，而 KK 沒有那個閘門** —— 這類潛伏缺陷今天沒有可觀測後果，
  所以也不會混淆同一刀裡別的改動，但要照來源的模型修掉，而**測一個 config 閘門不該以污染來源樹為代價**
  （用 fixture／臨時副本）。
  **同尺寸的 override，在「尺寸」這把尺上和「沒有 override」長得一模一樣**（2026-12-04：k03 有
  三個 bundle 被 override，尺寸只抓到 HD 替換那一個，另兩個是同尺寸的內容修正）。所以要寫
  「只有 1 件的 override **改了尺寸**」，不要寫「只有 1 件受影響」—— **那個『1』會被讀成受影響的件數。**
  同族：**比資產要連 format 一起比**（同日：PNG 側宣告 1024x512 **DXT5**、GPU 側 2048x1024 **BC7**
  ⇒ format 不同就是**兩個不同的資產**，不是同一個被縮小 —— 只比尺寸會往「誰把它縮小了」找一整圈）。
  **比「存下來的位元組」不等於比「著色器看到的值」：編碼和 sRGB 旗標是一對**（2026-12-04：
  matcap 落點的 PNG 多做一次無條件的 `linear_to_srgb_u8`、身體落點沒有，於是兩段位元組不同；
  但我們這側 `_NormalMap` 標成線性、`_NormalMapForMatCap` 標成 sRGB，**存時 encode、取樣時 decode
  可能相消** ⇒ 兩張位元組不同的貼圖可能送給著色器完全一樣的值）。所以要比的是
  `decode(stored, srgb_flag)`。**更要緊的是修法**：把 encode 拿掉卻留著 `srgb=1`，UE 就會對一份
  從來沒被 gamma 編碼的資料做 de-gamma —— **比原來更錯**。這類修法一律**成對改**，
  **守門斷言的也要是「送到著色器的值」，不是 stored bytes**（守後者，成對修法之後會立刻誤報）。
  **每一條讀數的條目都要寫是哪棵樹（E／F／C），以及開卡走的是基礎庫還是 installation**
  （2026-12-04：一條改後讀數沒寫樹名，事後只能按時間與現象推它屬於哪一趟 —— 推得合理，
  但那是推論不是讀數）。成本接近零；舊條目不回頭補，從現在起寫上。
  **儀器裝了、也在跑，但沒印出辨識欄位，那個問題就在那份 log 上根本不可問**（2026-12-04：
  `push.rs:415` 的 log 不印槽名、`push.rs:525` 那個 matcap 落點一行都沒有 ⇒ 身體的兩個落點在 log 裡
  長成同一個標籤，於是「同一份 payload 有沒有被當成兩樣東西處理」讀不出來，**而 log 看起來是滿的**
  —— A 線因此拿頭髮的 payload 當身體的，兩者差 75 倍）。「儀器只裝了一半」的第三個變體。
  **一條分組一致的相關性，要先問反面那幾個樣本有沒有帶別的壓低症狀的因子**（2026-12-04：
  mottle 的 7/7 看似零例外，但兩張無斑塊的卡各自還有一個衰減因子 —— c03 的
  `_Is_NormalMapForMatCap` 只有 1（外插倍率減半）、c10 的 `_MatCap` 只有 0.4 ⇒ 它們與有斑塊的
  五張**同時差三件事**，所以那張表分不開「payload 相同」與「權重夠大」）。名單裡沒有能分離的對照
  （不同 payload ＋ 權重 2 ＋ `_MatCap` 1）時，**7/7 只是分組一致，不是成因被分離**。
  後果要跟著改：**那個缺陷其實也碰到了反面那幾張，只是被壓到看不見** ⇒
  「反面卡修完不變」不可登記，反而「完全不變」才是修法沒生效的警訊。
  **一條完全分組一致的相關性是預測器，不是缺陷**（2026-12-04：斑塊的有無與 body 用哪一張
  `_NormalMap` 七張全對 —— 但用哪一張是**卡片給的輸入**，不是我們做錯的事）。
  它告訴你該測哪幾張卡，**不要讓分類器變成成因**：還是要說出「為什麼這個條件下會壞」。
  **「差在哪」和「差多少才看得見」是兩個問題，不是兩個互斥的答案**（2026-12-04：mottle 的
  H1「兩個落點收到同一份 payload」與 H2「weight ≥ 2 且 `_MatCap` = 1」都完美吻合 7/7，
  而兩張反面卡恰好**各破壞合取式的一個合項**（c03 的 weight 是 1 但 `_MatCap` 滿；
  c10 的 `_MatCap` 是 0.4 但 weight 滿）—— 單因子都死了，合取式卻和 H1 分不開）。
  拼起來才看得出 H2 是**可見度門檻**而不是對手機制：缺陷傷到每一張落點被綁的卡，
  而「payload 相同」只是讓它**變得可讀**，那是發現它的途徑、不是發生的條件。
  **而這一類分辨若對「怎麼修」與「預測什麼」給出同一個答案，就不值得花成本去湊那個缺的格子**
  （「一個兩種結果都不改變決策的量測，不值得花成本」）。
  **由機制導出的劑量預測可以當修法的守門，從數據擬合的不行** —— 同一句話在落刀前是證據、
  落刀後是守門，身分不能混（12-02 那條擬合的劑量關係已撤回，而「變化量隨 weight × `_MatCap` 排序」
  是從機制導出的，只能在落刀之後用來驗）。
  **一條候選要同時講兩件：(a) 我們與原作有分歧、(b) 與症狀相關**；只查一件就會寫出一半的結論
  （2026-12-04：`_Rotate_MatCapUV` 被寫成「解釋不了 c10」，而更強的理由是兩側逐值相同、根本沒有分歧）。
  **拿顯示字串空不空當身分，哪天有人給它加一句文字就自己失效，而且不報錯**（2026-12-04：街區用
  `SilenceNudgeText` 是空的來排除離場提醒那一句）—— 按種類的 enum／kind 判，這是「值（身分）
  永遠不是那個字」的同一條。
  **「事後偵測」不是「事前阻止」**：一個驗過的比對能把風險從「靠記性避開」變成「每次都有讀數」，
  規矩因此可以放寬，但它只能在寫壞之後告訴你（2026-12-04：B 線起 KK 會重寫 A 線要讀的 config，
  跑前備份＋跑後逐字比的反面測試 PASS、上一輪內容 0 差異，於是放行）。放行時要同時說清殘餘風險、
  並把保險放在**事後的補救**：開跑前報一行時間窗與範圍，受影響的一方有權要求重跑。
  **一個印舊值的 log 比印錯值更危險**：它不報錯、不是 0、不是空的，它給你一個**完全合理的數字**
  （2026-12-04：街區為 #23 加的兩行，等待行的 `readable until` 印的是上一句的值、放行行的
  `TableClearedAt` 印的是上一餐的值，兩處都在設新值之前就先印了；那一趟剛好用的是別的欄位
  所以沒出事，但那兩行存在的唯一目的就是讓人判「她說完了沒有、桌子什麼時候清的」）。
  錯值常常看得出來，舊值看不出來，而據此下的結論會長得像是驗過的。印出點一律放在設新值之後，
  並做一次反面測試：把某一筆改成可辨認的值，確認印的是這一筆而不是上一筆。
  **拿一個欄位當線索之前，先確認它數的是什麼**：一個欄位的意義是一個未經量測的假設，而數字本身
  永遠看起來像證據（2026-12-04：眼線那格看到 `ME_total` 是 21 vs 7，沒去查那一欄數的是什麼就
  拿它當線索並配了一個機制「多出來的是顏色覆寫」；它其實數的是「頭部有幾個部件帶 ME `_MainTex`」，
  而全表跑完它根本分不開兩組。真正的判別式在同一份 dump 的 **shader** 欄位）。
  **「不要只過濾某一個 property」是方法，可以成立；「多出來的是某某」是具體猜測，要另外量。**
  **一個雙側對照的實驗，「在哪一側做」和「做什麼」一樣重要**（2026-12-04：要驗「原作在 c07 上
  該畫出一圈實心黑」，卻安排用讀卡器的 `hide_hair` 去拍——藏我們這側的頭髮看不到原作的眼線，
  而且我們照「污損不複製」本來就不畫黑圈，那張圖對預測既不支持也不否定）。
  這是「驗收要走報告裡指名的那條路」的同族，只是換的不是路而是側。
  **還有：一個兩種結果都不改變決策的量測，不值得花成本**——先問「驗出來會改什麼」，再決定要不要驗。
  同族還有：**問錯名字的「缺」和真的缺分不開**（問 `_Rotate_NormalMapForMatCapUV` 得到六張卡全
  `(absent)`，看起來像「卡片的值沒送到」，實際上卡片存的 `rotate_matcapuv` 對應的是**另一個** property
  `_Rotate_MatCapUV`），以及 **綁進 cbuffer 不等於著色器讀它**，和「`active` 不等於畫得出東西」
  「索引裡有不等於執行時用它回答」是同一族。
  **送出的指令要讀回它的輸出**：腳本不准把輸出丟掉，要比對預期的回應（`switched=N`、`preview_ticking:false`
  之類），拍不到圖就輸出 `noshot`，不要產生一個看起來通過的數字。2026-12-02 一天內踩了七次，每次都是
  工具回了「沒事」或什麼都沒回，結論卻建立在上面：MCP 的 `call` 把含空白的指令切開（`HideParts`、
  `ok.ReaderScreen resources`、`ok.ForgeAlphaDepth 1` 都沒送出）、overlay 掛上了但 `FKKStreamSceneProxy`
  不畫、共用 parent 的 Family clip 與固定 alpha 1 把 overlay 剪光、`OK_FORGE_ALPHA_DEPTH` 永久蓋過 cvar
  使開關對照變成開對開（連正面對照都是假的）、`ui_exec pause` 不是指令而腳本丟掉錯誤（整輪 101 張回歸
  從來沒冻结過）、`io.popen` 引號錯使每次 `image_diff` 都失敗而解析退回 0、`slomo` 不是這個建置的指令
  （`Error: not a known command`）而 `Tools/aniso_card_sweep.lua` 照送了兩輪 101 張卡，註解還寫著「不然
  閒置動畫與頭髮在兩輪會停在不同相位」——那一輪可比靠的是量到的 A-vs-A 噪聲底，不是冻结。
  **比的區域裡不能有與被測對象無關的東西**：選區域本身就是守門設計的一部分（2026-12-02：改用整窗截圖後，
  101 張的差異前 9 名全在 y=72 的「已載入3D」提示、其餘 90 張全在右下角的 FPS 讀數，兩輪都不是在量人物；
  改成只比 3D 視窗的 `Tools/image_region_diff.lua` 才救回那一輪）。
  **驗收要走報告裡指名的那條路，不是同一個功能的另一條路**（2026-12-02：街區「他的台詞停留時間」那一刀，
  驗的是話題對白、報告指名的是告白劇本，而告白劇本從頭到尾沒走到那段程式，所以「驗過了」是真的、
  症狀卻原樣存在；同日 F 組以為 OK Studio 已涵蓋深度 pass，實際根目錄缺 parent、整條沒掛上）。
  **噪聲底是「這個矩形＋這個亮度＋這個後處理」的屬性，不是場景的屬性**：換一個矩形就要重量一次同組態
  對照，不能沿用上一處的底（2026-12-02：手垂在身側那塊亮處量到 mean 0.18～0.22，而奉仕·手那個場景有
  每幀重掷的顆粒，畫面完全靜止、動作也冻住，同組態兩張仍是 mean 10～17／worstTile 36～62——同一支工具、
  同一天。那一處就不能用數字下結論，改看原尺寸裁圖）。
  **量時間要跟被量的那一邊用同一個時鐘**：用 MCP 操作時每次呼叫之間遊戲時鐘是暫停的，拿牆鐘去量走
  scene time 的東西，跨過暫停的長句就會多出那段暫停（2026-12-02：街區「沒語音的句子有一半比公式多等
  約 2 秒」整個是這樣來的，公式本身沒有第二條分支；log 改成印 scene 秒才看到真正的缺陷——公式到了就
  換她的句子，他的語音其實還在播）。
  **「改前」的證據要在重建之前取**：街區沙盒啟動時會把 `Tools/ok-rules/target/release/ok_rules.dll` 複製
  進沙盒，用的不是 stage 裡那一份，所以 `cargo build` 之後再拿舊 stage 跑出來的「改前」其實已經是改後
  （2026-12-02：比重早就是 `0,35,65`，那兩次全部作廢，只剩上一輪留下的 log 可用）。另外沙盒名要挑確定
  不存在的：沿用別人用過的名字，自動存檔一分鐘內就會覆寫它的 `Saves/auto` 與 `relationships.json`。
  **正控也要先確認它只拿掉你想拿掉的那一樣東西**：開關作用得太廣，和開關根本沒跑到那條路徑上一樣
  沒用（2026-12-02：`HideParts o_panst_00_a,o_body_a` 之後整隻襪子出現，被寫成「不透明的身體也蓋得過
  襪子」；但 `o_body_a` 一藏，膝蓋與大腿一起不見，而陡俯視時擋住小腿的就是膝蓋——原作放在同一個機位，
  60°／65° 同樣只剩鞋口上方一段白襪。那個正控只能用在「襪子本來就全部可見」的取景）。
  **和原作比畫面時，兩邊改用正交投影**：正交下只有俯角決定誰在前面，不必對位置與鏡頭。透視很難對準，
  讀卡器的 focus 是包圍盒中心、會被往後飄的馬尾帶偏，UE 的 35° 是水平 FOV 而原作的 30° 是垂直 FOV
  （2026-12-02：「我們露出的襪口比原作短一半」對準後大半消失，那是透視沒對準量出來的）。
  **外觀是觀察，部件是結論。**
  **報「原作有 X 我們沒有」之前，先在原作側的資料裡把 X 的 path／mesh 名找出來貼上**：貼不出來就只寫
  「某處對不上」，不要指名是哪個部件、更不要順手給一個機制。從畫面上「看起來像什麼」反推出一個機制、
  再拿那個機制當事實轉述，是這個專案最常犯的錯，而且症狀往往真的對得上所以更難發現
  （2026-12-04 一天內三次：原作 08 號的「深棕皮鞋」其實是調色偏紫棕的深色短襪 `o_socks_ankle`；
  「KK 有內鞋 cat 112、外鞋 cat 113 兩個槽」是反推的，兩個槽都是 cat 112，真正成因是 `shoesType`
  預設值；「07 號臉上的黑框是 4 顆 `O_nosetama`、我們沒畫」——原作那 4 顆掛在
  `a_n_wrist_L/R`、`a_n_knee_L/R`，我們畫了而且同一條骨骼路徑，臉上那塊是別的東西。
  同族的還有「查索引檔的內容」被說成「執行時用它回答了」）。
  推論也一樣：**`active` 不等於畫得出東西**（原作 07／08 號的 `ct_shoes_inner` 是 active 但底下
  一個 renderer 都沒有），**判顏色一律看原尺寸圖，而且要先知道那張圖有沒有過調色**。
- **共用工作樹**：其他 session 可能同時改同一批檔案，只提交自己的 hunk。
- **不能讓別組編譯失敗**：C／E／F 三組共用 `Tools/ok-extract`、`Tools/ok-rules`、`Plugins/`、`Source/`，任何一組的改動讓另一組編譯或連結失敗都是重大 bug，最優先修。改到這些共用程式碼（含 `Cargo.toml`／`Cargo.lock`、`.Build.cs`）的提交，提交前除了 `cargo check`（Rust 另跑 `--no-default-features`，那是 `build-release.cmd` 給 Unreal 的版本），還要實際建置會連結它的 Unreal 目標（遊戲 `OpenKoikatsu` Development 與編輯器）並確認連結成功。
- **開卡不做每張卡的快取、不讀整棵 mods 樹**（使用者的硬規定，[Docs/CARD_OPEN_PERF_20261117.md](Docs/CARD_OPEN_PERF_20261117.md) 第十節）：開卡永遠是冷讀取，效能要從冷讀取本身省；卡片沒錄到的 mod 答案走基礎庫的 `mods_index.db` 點查詢，不去掃全部 zipmod。共用資源的快取可以，不行的是針對每張卡的快取。
- **只停自己啟動的程式**：記下自己啟動時的 PID，或比對命令列裡自己的 port 再停；不要照 exe 名字、路徑或啟動時間停（同一個 exe 常同時被好幾個遊戲用，2026-10-25 這樣停掉了 C 遊戲的 ok-tts，見 Docs/ERROR_LOG.md）。
- **Unreal 名額**：整機最多兩個 slot 持有者的 Unreal，加上使用者自己開的一個；一次握 slot 最多 20 分鐘，有人排隊就讓（`Tools/unreal_slot.lua` 的 `MAX_UNREAL`、`MAX_HOLD_MIN`，使用者的規定）。用完立刻關掉 Unreal 並 release：閒著的編輯器會鎖住這棵樹的 DLL，別人的 editor 目標連結不了。
- **用本 checkout 的 `Tools\lua\lua.exe`**：`ok.root` 由載入的那份 `Tools/lua/ok/init.lua` 決定，拿別棵樹的 `lua.exe` 跑，腳本讀寫的就是那棵樹（在 C 的工作資料夾用 E 的 `lua.exe`，`ok.root` 是 `E:/OpenKoikatsu`）。
- **發布包不帶 `.pdb`**（使用者 2026-11-23）：`Tools/package_studio_release.lua` 打包時排除並自檢，發現 `.pdb` 就失敗。
- **所有建置與 ok-* 工具最多 8 條執行緒**：一台機器上常同時跑好幾個 session，不設上限機器會卡死。`cargo` 一律帶 `-j 8`；`Build.bat`／UBT 與打包、cook 用的 UAT（BuildCookRun）都帶 `-MaxParallelActions=8`；ok-extract、ok-rules、ok-game-mcp 等 ok-* 程式以 `RAYON_NUM_THREADS=8` 執行。
- **建置前問 `may-build`、slot 領了就用**（整機只跑 `C:\portable\OpenKoikatsu\Tools\unreal_slot.lua`，E／F 的副本只轉發）：建置或 cook 前問一次 `Tools\lua\lua.exe Tools\unreal_slot.lua may-build`，回 `wait` 就先不建。除了獨占量測，同一棵樹有 Unreal 編輯器開著時它也回 `wait`（編輯器鎖著這棵樹的 DLL，editor 目標會 `LNK1104`），這時可以用 `may-build --game-only` 先建 game 目標。它每次都掃一次整機程式，**等待中不要拿它輪詢**，要等 slot 就用 `claim --wait`。`claim` 領到 slot 後要馬上把 Unreal 開起來：有人排隊時，領了 5 分鐘、又連續 5 分鐘沒有自己的 Unreal 的 claim 會被自動收回（只收 claim，不停程式）。`may-build` 與 `claim` 都用結束碼表達結果（0 放行／領到，2 排隊中，3 等待），**不要接進管線或 `&&` 鏈**：bash 的 `may-build | tail && 建置` 拿到的是 `tail` 的 0，建置照跑（2026-11-28 F 組，工具已回 `wait` 並點名持有者，建置還是開了）；PowerShell 接 `| Select-Object -First N` 會提早停掉它，`$LASTEXITCODE` 變成 -1。先單獨執行，讀它的結束碼與那行訊息，再決定建不建。

## 打包街區交流 demo（StreetSocial.cmd 執行的版本）

`StreetSocial.cmd` 執行 `Saved/StreetSocial/Build/` 裡最新的 `*.stage`。「最新」看的是各 stage 的 `stage.json` 中的 `staged_at`，不是目錄或 exe 的 mtime（`Tools/street_stage.lua` `newest`）。臨時打的測試 stage 不想讓別人開街區時拿到，就把它自己的 `staged_at` 改得比原本最新的那個早；不要碰別人的 stage。從 Content 與 Source 重新打包：

```powershell
.\Tools\lua\lua.exe Tools\rebuild_street_social_runtime.lua --tag <名稱> [--engine <UE5.8>] [--base-dir Saved/StreetSocial/Base]
```

流程：建 Interaction host（`Saved/Interaction/FreeTalk01Host`，`Tools/prepare_interaction_runtime_host.lua`）與 Development 遊戲執行檔 → cook StreetSocial 地圖 → UAT 以 `-pak` staging 到 `--base-dir` → `Tools/stage_interaction_runtime.lua` 產生 `Saved/StreetSocial/Build/<名稱>.stage`。換了引擎建置要用新的 `--base-dir`（舊 stage 仍連到舊 base）。`.stage` 目錄裡有 junction，不要遞迴刪除；要換版本就用新的 tag。日誌在 `Saved/StreetSocial/Rebuild-<名稱>/`。

**完整流程只在整合時跑**：平常開發可以沿用既有的 base、只重編執行檔與 stage（`--skip-cook`／`--skip-base`）。整合 C／E 時一律跑完整流程（重新 cook 與 base，新 tag），兩邊的 `CardReaderDevelopment.cmd`、`StreetSocial.cmd` 都要編過並實際啟動確認，再刪掉舊的 stage、base 與 host。 整合順序：先提交全部已完成的工作（未驗證也算，只有寫到一半的不算），全部合併後才編譯，混合編譯即可，編譯過就整合，測試修正留到整合之後。

**遊戲 MCP**：所有模式啟動就開著控制通道，不需要參數，也沒有關閉開關；socket 與信箱在獨立執行緒（`OKControl`），只收本機程式的請求，見 [Docs/GAME_CONTROL_CHANNELS.md](Docs/GAME_CONTROL_CHANNELS.md)。AI 操作遊戲一律用 `Tools/ok-game-mcp`（`.mcp.json` 的 `ok-game`）：`game_instances` 列出執行中的遊戲，`ui_*` 操作任何模式畫面上的控制，`reader_call` 操作讀卡，`pair_call` 操作 1 對 1，`studio_*` 操作 OK Studio。新增的控制要讓 MCP 讀得到也改得到。

**街區**（說明見 [Docs/STREET_SOCIAL_GAME_MCP.md](Docs/STREET_SOCIAL_GAME_MCP.md)）：`game_launch` 以 `-Control` 啟動遊戲（多了滑鼠不鎖、跳過開始選單），透過本機控制通道（`OKStreetSocialControl.inl`）走路、按鍵、按按鈕、對話、等時間、截圖、存讀檔，並能下主控台指令與錄 Unreal Insights trace（`game_exec`、`game_trace_start/stop`）；MCP 沒載入的 session 用 `Tools/ok-game-mcp/target/release/ok-game-mcp.exe call <工具> '<JSON>'`。以前的 `Tools/street_play.lua` 已移除。效能分析：啟動器 `-Trace <頻道>` 錄 `trace.utrace`，`-Exec "t.HitchFrameTimeThreshold 60,stat dumphitches"` 把每個卡頓幀的耗時寫進 game.log。

女角清單用 `-SelectionFile <json>`（`{"cards": [OK 卡路徑...]}`）。同一個 checkout 已有遊戲在跑（例如別的 session）時，加 `-Sandbox <名稱> [-PortBase N]` 另開一個：自己的連接埠（預設 48060 起，控制埠 N+10，ok-game-mcp 用 `OK_CONTROL_PORT` 指定）、存檔在 `Saved/StreetSocial/Sandbox/<名稱>/`，不停掉別人的語音伺服器。

## 倉庫內容與匯入角色

倉庫：`https://github.com/damody2026/OK_Studio`（`master`）。倉庫只有程式碼與自製內容，原作與 mod 衍生的資料都不在倉庫內，由 `Tools/original_data.lua restore` 在本機產生（見上方「原作資料不進版控」）：

| 內容 | 在哪裡 | 說明 |
|---|---|---|
| 原作轉出的 OK 模型、paired 動作、Studio 動畫與道具清單 | 本機 `Content/IndependentResources/base_v1/`（共用資源） | `restore --game` 從遊戲轉換 |
| UncensorSelector 身體、全域 mod | 本機 `base_v1/`（共用資源） | `KKS_UncensorSelector`、`KK_UncensorSelector`、`BetterPenetration`、`KKS_Fixes`、陰影 ramp、Material Editor 的 shader 包；清單在 [`Tools/base_library_shared_mods.txt`](Tools/base_library_shared_mods.txt) |
| 角色卡（原作卡、OK 卡、Studio 場景拆出的角色） | 只在本機 | 例如 `Content/CharacterCards/`、`UserData/Studio/scene/*_cards/` |
| 其他第三方 mod（Sideloader Modpack、卡片包附帶的 mod）轉出的模型 | 不算共用資源 | 本機基礎庫若有，`models/.gitignore` 列為非共用；`sources.okidx` 仍記著它們，開卡時改讀真正的 zipmod |

需要角色時，用自己的原作卡＋zipmod 匯入：

| 情境 | 讀到的資源 | 結果 |
|---|---|---|
| 指定遊戲路徑（`Config/DefaultGame.ini` 的 `Root`，或 CLI 的遊戲目錄參數） | 基礎庫＋遊戲 `mods/` 的實體 zipmod；遊戲的 `UserData/config/system.xml` 與 UncensorSelector 設定 | 與遊戲模式一致 |
| 只有卡片＋zipmod（zipmod 放在卡片旁邊） | 基礎庫＋卡片資料夾的 zipmod；UncensorSelector 設定依序找卡片旁的 `UncensorSelector.cfg`、專案 [`Config/UncensorSelector.cfg`](Config/UncensorSelector.cfg) | 能開；缺的 zipmod 會列出（轉 OK 卡時印在 `absent=`） |
| 只有原作卡（沒有 zipmod、沒有遊戲） | 只有基礎庫 | 卡片只用原作與共用資源時可完整還原；用到其他 mod 的部件會缺，並列出缺哪些 zipmod |
| OK 卡（`--oklib card`／`cards` 轉出的 APNG） | 基礎庫＋卡內資源包 `okLc` | 不需要遊戲與 zipmod；轉卡時用到的遊戲設定也錄在卡內 |

轉成 OK 卡：

```powershell
# 只有 zipmod 資料夾（名稱為 mods）：不讀遊戲任何東西，陰影 ramp、UncensorSelector 設定用共用資源（基礎庫、專案 Config/）
.\Tools\ok-extract\target\release\ok-extract.exe D:/KoikatuSunshine/mods --oklib card .\Content\IndependentResources\base_v1 <原作卡.png> <輸出.png>
# 有遊戲：卡片指名的 zipmod 由遊戲 mods/ 提供，設定用遊戲的
.\Tools\ok-extract\target\release\ok-extract.exe D:/KoikatuSunshine --oklib card .\Content\IndependentResources\base_v1 <原作卡.png> <輸出.png>
# 沒有遊戲：zipmod 放在卡片旁邊，遊戲目錄給一個不存在的路徑
.\Tools\ok-extract\target\release\ok-extract.exe X:/NoGame --oklib card .\Content\IndependentResources\base_v1 <卡片資料夾\原作卡.png> <輸出.png>
```

新增或轉換 mod 後，以 `ok-extract <遊戲> --oklib shared-ignore <基礎庫>` 重新產生非共用模型清單 `base_v1/models/.gitignore`（不進版控）。**重建索引前先 `cargo build --release --manifest-path Tools/ok-extract/Cargo.toml`，重建後再建 UE 的 `OpenKoikatsuEditor` 與 `OpenKoikatsu` 兩個目標**：`mods_index.db` 的 schema 由寫它的那支 ok-extract 決定，UE 連結的 Rust 比它舊就會整個拒絕索引，開卡每個 GUID 都查不到（2026-11-27，見 [Docs/ERROR_LOG.md](Docs/ERROR_LOG.md)）。共用與非共用的劃分見 [基礎庫共用資源計畫](Docs/BASE_LIBRARY_SHARED_RESOURCES_PLAN.md)（2026-10-20 的版控規劃，基礎庫後來整個移出版控）；基礎庫格式見 [OK 基礎模型庫](Docs/OK_BASE_LIBRARY_PLAN.md)。下方「共用資源、快取與打包」一節的 `v1`／`native_v1` 盤點是 2026-10-11 的歷史紀錄。

## 目前可用的功能

已轉換的獨立 PNG／APNG 可使用程式共用資源包預覽或匯入為 Unreal 資產；Editor 的原始 KKS 卡匯入另外使用 `native_v1` 基礎資源包與 zipmod 解析，不要求 KKS 遊戲本體。這兩種資源包用途不同，也不能視為涵蓋所有卡片。九套服裝的早期資產及 Cook 驗證見 [獨立卡匯入](Docs/INDEPENDENT_ASSET_IMPORT358.md)、[來源 mip 保存](Docs/INDEPENDENT_ASSET_MIPS359.md)、[骨架資源](Docs/INDEPENDENT_ASSET_SKIN360.md)、[morph 保存](Docs/INDEPENDENT_ASSET_MORPH361.md)；後續原始卡匯入及完整部件動畫見 [匯入介面](Docs/CARD_IMPORTER_NATIVE365.md)、[原生資源包](Docs/NATIVE_RESOURCE_COPY368.md)、[完整部件動畫](Docs/COMPLETE_CHARACTER_ANIMATION372.md)。

| 項目 | 當前狀態 |
|---|---|
| PNG 人物卡 | 讀取資料、PNG／APNG 預覽；Gallery 可另存暱稱與已支援身形數值，輸出目錄由使用者指定，獨立卡可另存四視圖 APNG。 |
| 卡片牆 | 支援遊戲人物卡目錄及獨立卡資料夾，選卡、背景載入 3D、切換服裝及動畫。 |
| 角色組裝 | 依卡片載入身體、頭部、頭髮、衣服與飾品；解析 zipmod GUID、資源覆寫、UncensorSelector、ABM／ABMX 等已接入的來源資料。頭髮可選 PBR 或原作髮材質，另有 Tripo 頭髮接入流程（見 [Tripo 頭髮 APNG](Docs/TRIPO_HAIR_APNG.md)）。 |
| 身形調整 | Gallery 提供身體 44 項、臉部 52 項，共 96 個即時滑桿；尚不代表所有編輯結果已能完整寫回人物卡。 |
| 3D 顯示 | Rust Session 經 C ABI 傳入 UE；具備 SkeletalMesh／GPU 蒙皮、共用骨架、私有附件骨架、材質、外框及 OBJ 備援載入。 |
| 表情與視線 | 嘴型及開合、眉眼 BlendShape、眨眼與表情時鐘、手型、眼睛視線與來源 EyeLook 已有專項比對。 |
| 動態骨骼 | 已接入身體 DynamicBone_Ver02、普通髮／衣物動態及部分來源碰撞政策；遊戲動畫與外部 UE 動畫共用後處理。 |
| 動畫目錄 | UE 內已有總覽 DataAsset 及八張 DataTable，保存來源識別、原始欄位與雜湊；包含 29,956 列動畫 metadata，並非同數量的烘焙 UAnimSequence。 |
| Animator 取樣 | 明確選取 state、1D／巢狀 1D、Cartesian 2D、來源速度與 motion 時間倍率、遮罩、Additive、多個選定層及各層獨立時鐘。 |
| Studio 初始化 | LoadAnime、來源 override 身分、部分同步 motion set、Yure enable／形狀政策及 PV 手腳複製與 FK 開關語義。 |
| 動畫過渡 | 有 trigger self re-entry、base／layer CrossFade 與多層過渡實作及測試；完整支援邊界需按來源 controller 與專項驗證確認。 |
| Unreal 資產播放 | 保存角色、完整 renderer 的 skeletal 資產、烘焙動畫及共用原作曲線；角色與動畫可在沒有原遊戲安裝的環境播放。 |
| 配對與語音 | 雙角色共用時鐘／接觸求解、一般語音與配對呼吸、PCM 音量嘴型。 |
| 百人房間 | `/Game/Scenes/CrowdRoom/CrowdRoom`：前 100 張女角依固定順序匯入、每張第 0 套服裝，以 60 Hz 烘焙行走片段與 GPU 群組動畫顯示；完整服裝 APNG 位於 `Content/CharacterCards/CrowdAPNG/`（目錄內 101 個 PNG）。見 [百人房間](Docs/CROWD_ROOM.md)、[完整服裝 APNG](Docs/CROWD_APNG.md)。 |
| 街區交流 demo | `/Game/Scenes/StreetSocial/StreetSocial`：獨立製作的一男五女街區，含對話、語音、邀約、電話、觸碰與數個互動動作。以 `StreetSocial.cmd` 啟動，操作見 [街區交流操作](Docs/STREET_SOCIAL_PLAY_GUIDE.md)。這是 demo，不是完整遊戲。 |
| 人物編輯 MCP | 信箱常開，外部 AI 可透過 Rust stdio server（31 個工具）或 `reader_call` 查詢與調整參數，並拍攝正／側／背三視圖。見 [使用說明](Docs/CHARACTER_EDITOR_MCP_USAGE.md)。 |
| 油漆水槍示範 | `/Game/PaintDemo/PaintDemo`：以 1024×1024 雙 Render Target 遮罩將白色油漆噴在示範人物上，見 [Stage396](Docs/PAINT_SPRAY396.md)。 |

以上支援限於已實作並驗證的來源路徑，不表示所有卡片、mod、controller 或 Studio 動作均可播放。

## 詳細程式架構

### 整體分層與兩條資料流程

主線採 **Unreal C++ 顯示／操作 + Rust 來源資料與求解**。C++ 管理 UObject、UMG、Actor、渲染及音訊；Rust 處理人物卡、Unity 資源、骨架／身形、來源動畫及動態骨。兩者以靜態連結的 C ABI 溝通，正常 Gallery 載入不會啟動外部 Rust CLI 程序。

**內建共用資源是獨立的一層**，安裝於 `Content/IndependentResources/`，由多張卡片及匯入工作共用。它包含原始基礎 bundle 庫 `native_v1`、獨立卡拆分資源 `v1`、身體替換來源 `uncensor_v1`；卡片保存參數／引用，載入器再將所需共用內容組裝成 Session 或 Unreal 資產。圖中容量是目前本機檔案長度，細分內容見「大量共用資源的內容與檔案大小」。

```mermaid
flowchart TD
    subgraph Builtin[內建共用資源層：Content/IndependentResources]
        Native["native_v1：原始基礎 bundles（地圖已移除）<br/>21.204 GiB"]
        Shared["v1：模型 / 骨架 / 材質 / 貼圖資料塊<br/>4.814 GiB"]
        Uncensor["uncensor_v1：身體替換 zipmods / config<br/>174.384 MiB"]
    end
    Game[遊戲 PNG + abdata + mods] --> Session[Rust Session]
    Portable[獨立 PNG / APNG：參數 + 資源引用 + 獨有資料] --> Session
    Shared -->|依資源 ID 載入| Session
    Uncensor -->|身體選擇補充來源| Session
    Session <-->|C ABI / FOkSession| Bridge[KKUnityBundle]
    Bridge --> Preview[AKKPreviewActor / Unreal 渲染]
    UI[OpenKoikatsu / UMG Gallery] --> Bridge
    UI --> Card[KKCard / 卡片讀寫]
    UI --> Mods[KKSideloader / 目錄與 mod 索引]
    Raw[原始 KKS 卡 + 必要 zipmods] --> Prepare[OKResolveCardSource / 私有來源準備]
    Native -->|catalog / SHA 驗證| Prepare
    Uncensor -->|加入 config / zipmods| Prepare
    Prepare --> View[Saved/NativeImportSources：hard link 或副本]
    View --> Import[Editor 匯入工具 / Rust 求解]
    Portable --> Import
    Shared -->|獨立卡共用引用| Import
    Import --> Assets[Unreal 角色 / 模型 / 材質 / 動畫資產]
    Assets --> Imported[KKImportedAssets / 場景 Actor]
    Bridge -.共用曲線求解 driver.-> Imported
```

兩條流程分別是：**即時預覽**將來源卡或獨立卡與所需共用資源載入 Session，再交給 PreviewActor 顯示；**Unreal 資產匯入**將原始卡與 `native_v1`／補充 mod 建成私有來源，或從獨立卡與 `v1` 重建，最後保存可播放的 `.uasset`。已保存的 Unreal 資產不必在播放時重新讀取整個 `native_v1`。

| 使用方式 | 輸入及依賴 | 執行時負責的模組 |
|---|---|---|
| 遊戲目錄即時預覽 | 原始卡、GameRoot 下的 `abdata`／`mods`；已安裝的 `uncensor_v1` 提供身體替換補充來源 | Gallery → `FOkSession` → Rust → `AKKPreviewActor` |
| 獨立卡即時預覽 | 含 `okPv` 的 PNG／APNG，或舊 `.okpreview`；共用引用卡另需 `IndependentResources/v1` | 相同預覽架構，使用 portable 載入分支 |
| Editor 匯入原始卡 | 原始 KKS PNG、`native_v1` 基礎包、已安裝的 `uncensor_v1` 與必要 zipmod | `KKCardImporterEditor` → 私有來源準備 → `KKUnityBundle` 匯入器 |
| 保存資產後播放 | 已匯入角色與動畫 `.uasset` | `KKImportedAssets`；共用原作曲線求解另外需要 `KKUnityBundle` driver |

### Unreal 模組與依賴邊界

專案入口在 `OpenKoikatsu.uproject`。`KKUnityBundle.uplugin` 同時宣告 Runtime 模組 `KKUnityBundle`、Editor 模組 `KKCardImporterEditor`，並啟用 `KKImportedAssets`。Editor 工具不編入一般 Runtime 模組的 UI 啟動流程。

| 模組 | 核心職責與主要程式 | 專案內主要依賴 |
|---|---|---|
| `OpenKoikatsu` | `OpenKoikatsuGameMode`、`OKHUD`、`OKGalleryWidget`、PlayerController；串接卡片、預覽、相機及操作 | `KKCard`、`KKSideloader`、`KKUnityBundle`，以及 UMG／Slate |
| `KKCard` | `KKCardReader`、`KKCardWriter`、`KKPng`、`KKMsgpack`、`KKAnimatedPng`、`KKCardWorkspace`；卡片結構、讀寫、預覽與工作目錄 | UE Core／CoreUObject／Engine；不依賴 Rust 求解器 |
| `KKSideloader` | `KKGameRoot`、`KKModIndex`、`KKLocalMods`；遊戲目錄、manifest／GUID 索引、缺失與衝突診斷 | `KKCard`、JSON／XML／zlib |
| `KKUnityBundle` | `KKRustExtract`、`KKPreviewActor`、`KKSkeletalBuilder`、材質／貼圖、語音、配對播放及匯入器 | `KKImportedAssets`、Rust 靜態庫、渲染／音訊模組；Editor 建置另依賴卡片、sideloader 與資產建置模組 |
| `KKCardImporterEditor` | Editor 的 Tools／Content Browser 選單、輸入驗證與匯入服務 | `KKUnityBundle`、`KKImportedAssets`、UnrealEd／ToolMenus／ContentBrowser |
| `KKImportedAssets` | `UKKImportedCharacter`、動畫資產、`AKKImportedCharacterActor`、`UKKImportedPoseComponent`；保存資產的組裝及播放 | Core／CoreUObject／Engine；Editor 額外動態載入 AnimationDataController |
| `KKRuntimePose` | 即時 Runtime 姿態：`KKRuntimePoseBank`、姿態快取與排程、render mesh／rig、shadow 提交、語音及 GPU 磁碟快取；內含共用 shader（`SharedShaders/`） | `KKUnityBundle`／渲染模組；於 `OpenKoikatsu.uproject` 啟用 |
| `KKCrowdGpuPacking` | 人群房間的 GPU 動畫打包：動畫 bundle／manifest、clip 視窗、常駐形變、skin palette、材質與 coating 的 GPU 播放；內含 `.spec.cpp` 測試 | 由 `OpenKoikatsu.Build.cs` 引入；於 `.uproject` 啟用 |

應用層的人群與街區程式位於 `Source/OpenKoikatsu/`：`OKCrowd*`（百人房間、GPU 姿態、LOD、房間環境）、`OKStreetSocial*`（街區場景、對話、邀約、電話、觸碰與互動）、`OKPaint*`（油漆水槍）、`OKCharacterMCP*`（人物編輯 MCP 登錄與幾何）、`OKInteraction*`（雙人互動）。百人房間由 `AOKCrowdGameMode`（`OKCrowdScene.h`）指定，油漆示範為 `AOKPaintDemoGameMode`；街區場景以 `OKStreetSocialScene` 組成。專案預設 GameMode 仍是 `AOpenKoikatsuGameMode`。

依賴方向的重點是：`KKImportedAssets` 不反向依賴人物卡 parser 或 Rust。它以 `IKKSharedAnimationDriver` 介面取得可選求解能力；`KKUnityBundle::StartupModule` 註冊原生 driver，Shutdown 時清除 factory。已烘焙的 `UAnimSequence` 播放可只使用 `KKImportedAssets`，共用曲線播放則透過註冊 driver 建立每個角色自己的 Session。

### 啟動、UI 與相機

`Config/DefaultEngine.ini` 指定預設 GameMode 為 `AOpenKoikatsuGameMode`，預設地圖是引擎 Template_Default。GameMode 設定 `AOKHUD`、`AOpenKoikatsuPlayerController` 與 SpectatorPawn；HUD 在 `BeginPlay` 建立 `UOKGalleryWidget` 並加入 viewport。

`UOKGalleryWidget::RebuildWidget` 以 C++ 的 `WidgetTree` 建立 UMG。主要區域是卡片列表／資料檢視、身體與臉部參數、3D 預覽空間、動作與表情；`SetModelLayout` 切換列表及模型操作版面。UI 事件呼叫 Actor／Session API，沒有另一套獨立的前端服務或網路後端。

| 程式 | 用途 |
|---|---|
| `OKGalleryWidget.cpp/.h` | 掃描、分頁、選卡、服裝、非同步載入、動畫目錄與控制項、配對角色、另存 |
| `OKShapeSlider` | 身體／臉部及來源動畫參數的滑桿回呼與數值標籤 |
| `OKCardRowButton` | 卡片列的選取事件 |
| `OKMotionComboBox` | 動作區選單共用樣式；深色背景、明確白字、hover／selected 狀態與字級 |
| `OKGallerySpeech.cpp` | Gallery 語音資料載入、聲線與播放 UI |
| `OKCardPreviewCapture.cpp` | 獨立卡四視圖擷取，供 APNG 預覽保存 |
| `OpenKoikatsuPlayerController.cpp`、`OKCameraDrag.h` | 滑鼠 gesture、UI 命中／focus、相機 owner 與拖曳狀態 |

3D 相機與構圖由 `AKKPreviewActor` 的 StudioCam／orbit API 管理。Controller 將輸入送給目前相機 owner：左鍵旋轉、中鍵平移、右鍵升降／拉近拉遠、左右同按平移、滾輪縮放。UI 使用 NoCapture 保留按鈕／滑桿點擊；滑鼠按鍵在 Slate 可用時從 `FSlateApplication` 讀取，避免只查 PlayerInput 而漏掉 viewport 未捕捉的按鍵。gesture 從 UI 開始或失焦時不接管相機，詳見 [相機輸入](Docs/CAMERA_INPUT390.md)。

### 卡片格式、來源解析與保存

Unreal 的 `FKKCharacterFile` 保存卡片中繼資料、身形／臉部、Coordinate、mod resolve 資訊及原始 bytes。`KKCardReader` 處理 PNG 後的來源卡資料與 MessagePack；Rust 的 `card.rs` 則提供提取／求解流程所需的解析。兩者服務不同邊界，修改格式時需同時確認顯示、轉換與保存契約。

`KKCardWorkspace` 管理獨立卡及輸出目錄，並判斷可攜資源來源；`FKKAnimatedPng` 解析／建立 APNG，Gallery `NativeTick` 按各 frame duration 更新 2D 預覽。APNG 的預覽影格與 3D 模型動畫是不同資料，不能將 APNG 播放視為來源骨骼動畫。

原始卡 Editor 匯入使用 `OKResolveCardSource`：驗證 PNG chunk、辨識 `okPv`，對原始卡讀取 `native_v1/catalog.json`，排除 `abdata/map/` 與 `abdata/studio/map/` 場景來源後，核對保留 bundle 的大小與 SHA-256，在 `Saved/NativeImportSources/<GUID>/` 建立私有 `abdata`／`mods` 視圖。被排除的場景 payload 不必安裝，索引中繼資料仍會驗證；其他類別尚未依單一卡片裁剪。Windows 優先使用 hard link，跨磁碟時使用複製；資源索引及 zipmod 衝突失敗會回報錯誤。`KKLocalMods` 處理匯入用 zipmod 發現與 GUID；找到 manifest 不代表該 mod 的全部 3D 功能已支援。

Gallery 的 `OnSave` 使用 `KKCardWriter::SaveWithEdits` 另存，保留原預覽並寫入已支援的編輯；必要時複製舊 sidecar 或已找到的 zipmod。`OnSaveApng` 要求目前載入的是同卡、同服裝的 portable Session，以更新後模型擷取四視圖，再組成 APNG 保存。這些 API 不代表完整捏人、所有 KKEx／MaterialEditor 設定都能來回還原。

### 即時載入、非同步工作與生命週期

```text
SelectIndex / Outfit 選擇
  → OnLoad3D：擷取 CardPath、GameRoot、Outfit、LoadGeneration
  → worker thread：FOkSession::Open → Rust 解碼／組裝
  → game thread：FinishLoad3D → Spawn AKKPreviewActor
  → 移交 Session → LoadSession 建立 Unreal 顯示資源
  → 同步身形、表情／手型、動畫目錄、語音及相機
  → 切換模型版面，後續由 Actor Tick 更新
```

背景工作以 weak widget reference 與 generation 防止舊結果寫回新狀態；載入中的選取／服裝操作受 busy 狀態保護。換角色時先保留 `StalePreview`，待新 Actor 準備好才替換，失敗時可恢復既有顯示。普通遊戲來源在 Session／顯示載入失敗時仍有 `OKExtractCard` → OBJ 目錄載入備援；獨立卡不回退讀遊戲資料。

來源動畫切換另有 `AnimationPrepareGeneration`、pending job、Actor identity 與 `LoadGeneration` 檢查；配對動作有自己的 `PairPrepareGeneration`。來源／clip 預備在 worker 執行，返回 game thread 後才提交現用 Actor；取消或舊結果不應覆蓋最新選擇。這不是所有 UObject 工作都搬到背景：Actor、UMG 與 Unreal 渲染資源建立仍由 game thread 完成。

`FOkSession` 是可移動、不可複製的 C++ RAII handle；析構時 Close，移交給 Actor 後由該 Actor 的 Session 管理 Rust 狀態。不可把相同可變 Session 當成多角色共用求解器；共用資源與每角色可變狀態分開保存。

### Rust 核心與 C ABI

`Tools/ok-extract/Cargo.toml` 產生 `ok_extract` 的 `staticlib`／`rlib` 與 `ok-extract` CLI。`include/ok_extract.h` 定義 C 結構及呼叫契約，`ffi.rs`／`lib.rs` 提供匯出入口；Unreal 的 `KKRustExtract.cpp` 透過 `ok_register_bindings` 註冊 log callback 及取得函式表，再封裝為 `FOkSession`。

| Rust 程式／群組 | 主要責任 |
|---|---|
| `card.rs`、`list.rs`、`mods.rs` | 人物／服裝資料、ChaList、GUID 與 bundle override 解析 |
| `unity.rs`、`unity/references.rs` | Unity bundle 與 `ParsedBundle`（記錄查詢）、物件參照 |
| `unity/mesh_channels.rs`、`unity/mesh_decode.rs`、`unity/textures.rs`、`unity/tints.rs`、`unity/prefabs.rs`、`unity/clothes_states.rs` | 頂點欄位；UV／顏色／權重／索引／skin／blend shape；Texture2D 轉 PNG 與貼圖查找；頭髮與身體配色、overtex；基礎 bundle、prefab 圖與 maindata 網格查詢；穿著狀態 scope |
| `session.rs` | 部件與角色狀態、身形初始化、動畫幀、骨架／palette、物理及輸出協調 |
| `extract.rs` | 開卡主流程 `extract_session_from_info`（依 OK_PROFILE 的階段逐步拆成函式，例如 `lists_stage`；見 [重構計畫](Docs/OK_EXTRACT_REFACTOR_PLAN.md)） |
| `entries.rs`、`push.rs` | 清單項目轉網格（entry 記憶、穿著狀態規則、預取）；部件推送進 session（`PushCtx`／`PushBatch`、`push_meshes`） |
| `texture_bake.rs`、`catalog_textures.rs`、`clothes_texture.rs`、`face_texture.rs` | 貼圖：PNG 與 sRGB 工具、眼白／虹膜烘焙；目錄貼圖與衣服 create 槽；衣服圖樣、GPU／CPU 顏色遮罩、over mask；臉部貼圖與合成 |
| `head_body.rs`、`face_shapes.rs`、`accessories.rs`、`material_editor.rs` | 頭部與身體部件、uncensor；嘴型與 FBS 權重；頭髮與配件上色、選取穿著的衣服；Material Editor 與渲染設定 |
| `placement.rs`、`rig.rs` | 部件寫出、蒙皮、掛點鏈與配件擺放；`rig_mesh`、`remap_part_to_body` |
| `pose.rs`、`shape.rs`、`shape/hand.rs`、`abmx.rs` | 骨架階層／矩陣、身體與臉部 shape keys、手型、ABM／ABMX |
| `anim.rs`、`anim/controller.rs`、`anim/crossfade.rs` | clip／state 取樣、blend tree、layers／mask／Additive、過渡與時鐘 |
| `anim/yure.rs`、`pv.rs` | Studio Yure 與 PV／FK 對應語義 |
| `h_playback.rs`、`finalik.rs` | 配對 frame、MotionIK／FinalIK 相關求解 |
| `dbone.rs`、`dbone/` | 身體 Ver02、普通髮／衣物、配件、碰撞與植入 rig 動態 |
| `eye_look.rs`、`eye_gaze.rs` | 來源眼睛追視與材質視線控制 |
| `face_create*.rs`、`clothes_gpu.rs/.cpp`、`skin_source.rs` | 臉／衣服合成、來源 skin 與 GPU 輔助處理 |
| `skel_export.rs` | 供 Unreal 使用的骨架／morph／skin 資料輸出 |
| `portable.rs`、`portable_resources.rs`、`portable_outfits.rs` | 獨立封包、共用資源 ID、全服裝資料及重建 |
| `sqlcache.rs` | SQLite 持久快取與 mod inventory／解析資源快取 |
| `main.rs`、`bin/ok-preview-pack.rs` | 離線抽取、診斷及獨立卡建包命令 |
| `bin/ok-appearance`、`ok-crowd-pack`、`ok-hair-pack`、`ok-normalize-pack`、`ok-vertex-color-card`、`ok-load-benchmark` | 外觀請求重現、人群包與頭髮包建置、網格正規化、頂點色卡及載入基準 |
| `appearance.rs`、`appearance/` | 外觀候選、即時服裝可見度、屬性與 live head 更新 |
| `Tools/character_mcp/`（獨立 Rust 執行檔） | 人物編輯 MCP：`rmcp` stdio server，31 個工具，影像、遮罩、截面量測與搜尋皆在同一執行檔處理 |
| `Tools/vendor/instant-meshes/` | Instant Meshes 的 Rust 移植，已收入專案但尚未接進提取程式 |

C ABI 傳遞的是明確的 mesh／bone／morph／texture／palette view，並以 UTF-8 傳遞字串與錯誤。部分 view pointer 借用 Rust Session 記憶體，僅在相應契約允許的期間有效；Session mutation／Close 後不能保留使用。Unreal 需要保存或建立資源時應複製資料，而非持有跨更新的來源指標。Rust 解碼快取與 Session 也不是 UObject，不能交給 Unreal GC 管理。

### 骨架、蒙皮、材質與每幀更新

`AKKPreviewActor::LoadSession` 將 Session 部件轉成 Unreal mesh、貼圖與材質，建立骨架 follower、私有 rig 或 rigid 附件所需顯示元件。`KKSkeletalBuilder` 負責骨架 mesh 建置；`KKTextureRuntime` 處理來源貼圖與 mip；`KKForgeOpaque`／`KKForgeAlpha`／`KKForgeItem`／`KKMainItemPlus` 封裝部分來源 shader 家族。`KKObjLoader` 保留離線 OBJ 備援。

Unity 與 Unreal 的單位、座標及 skin 矩陣轉換由對應橋接／建置程式集中處理。即時 GPU follower 路徑更新骨架／palette，身形滑桿在有 follower 時不走全身 CPU `Skin()` 重寫頂點；程序 mesh 備援仍可使用 CPU skin。

保存完整動畫資產還需處理私有 renderer 的原始 `world * bind` affine palette。`KKExactSkinning` 使用每 slot 三個 rank-one TRS palette alias bones 表示 shear／reflection 等矩陣，避免用單一 TRS 造成失真；匯入器保存原骨名／父子關係、權重、區段、UV、頂點色與 morph。來源 skin hash 用來核對模型與動畫 snapshot 是否相容。詳見 [完整部件動畫](Docs/COMPLETE_CHARACTER_ANIMATION372.md)。

單角色的 `AKKPreviewActor::Tick` 主要順序是：

1. 推進語音並維持目前 StudioCam 的 view target。
2. 有 shape dirty 或正在播放時執行 `ApplyPoseFrame`；來源動畫送 `ApplyAnimFrame`，Unreal 動畫則經外部 body frame 路徑進入 Rust 後處理。
3. Session 取樣姿態、手型及已接入的 PV／IK／動態骨邏輯，更新顯示所需骨架／palette。
4. 推進 EyeLook 與獨立 face clock／眨眼／表情過渡，必要時套用 morph／可見性。
5. 如有 toon shadow capture，更新雙 render target 與材質讀取目標。

動畫 clip phase 與實際 `DeltaSeconds` 分開傳入：循環／seek 的 sample time 不能取代物理經過時間。表情、語音與 APNG 又各有自己的更新狀態。臉部／手部控制提供 batch update，保留 native setter 的先後順序，但合併最終顯示刷新，避免載入時重複重建全身。

### 動畫目錄、配對播放與語音

`UKKAnimationCatalog` 是 metadata DataAsset，搭配 DataTable 保存欄位、原始 row order、來源及雜湊。Gallery 依 category／source／state identity 建立選單；同名 clip 必須由來源區分，不能只用名稱猜測。目錄列數、共享曲線數及烘焙 `UAnimSequence` 數是不同概念。

`AKKPairedPlayback` 持有男女 Actor reference、共用 elapsed／speed／pause 狀態；播放期間接管兩個 Actor 的獨立 Tick，以 `FOkSession::ApplyPairedFrame` 協調雙角色姿態／接觸求解，再刷新顯示。Stop／EndPlay 釋放接管。雙人同步依賴共用 frame 與每角色 Session，而非各自播放相同秒數就假設接觸正確。

`KKSpeech`／`KKHvoice` 讀取語音資料，解碼 Ogg 為 PCM，透過 `UKKSpeechWave`／sound generator 播放；音訊 meter 以 RMS 配合平滑產生嘴巴開合，`KKPreviewSpeech` 套用到角色。這是音量驅動嘴型，不是音素辨識。一般語音、配對呼吸及嘴型／表情仍由各自 API 協調，UI 切換不能任意清除另一條播放時鐘。詳見 [一般語音](Docs/GENERAL_SPEECH356.md)、[語音顯示](Docs/SPEECH_DISPLAY357.md)。

### Editor 匯入與保存後的角色播放

Editor UI 與命令列共用匯入能力：`KKCardImporterService` 管理驗證／目的地；`KKImportIndependentCardCommandlet` 建立角色資產；`KKImportSkeletalAnimationsCommandlet` 與 `KKAnimationImporter` 建立動畫；`KKImportAnimationCatalogCommandlet` 建立目錄。資產建立／儲存依賴 Editor APIs，與已保存資產的 Runtime 播放分開。

角色匯入入口為 **Tools → Import KKS / Independent Character Card...**，也可從 Content Browser Add 選單開啟；原始骨骼動畫入口為 **Tools → Import Original KKS Skeletal Animations...**。目的地使用新的 `/Game/...` 資產資料夾；原始卡可由專案基礎包準備來源，也保留明確指定資源目錄的 API。獨立卡走其 portable 資源分支。

| 資產／類別 | 保存內容與用途 |
|---|---|
| `UKKImportedCharacter` | source hash、各 outfit、Skeleton、部件／材質引用、skin 契約及可選 animation snapshot |
| `FKKImportedPart` | Static／Skeletal mesh、transform、來源 renderer／part、palette slots、rigid follow、嘴型映射與基準 |
| `UKKImportedAnimationLibrary` | 對應角色及各來源／clip／outfit／duration／loop 的 `UAnimSequence` |
| `UKKImportedAnimSequence` | 專案的匯入動畫類別，保存原作骨骼軌道及壓縮播放資料 |
| `UKKSharedAnimation` | 一份與角色無引用關係的原作曲線 bytes、source／clip／duration／loop |
| `AKKImportedCharacterActor` | 從 manifest 組裝元件、切 outfit、播放烘焙或共用動畫、獨立嘴型控制 |
| `UKKImportedPoseComponent` | 接受精確 component-space pose，同時保留 SkeletalMeshComponent 的 morph 顯示 |

烘焙動畫使用 Unreal 保存的骨骼軌道；共用動畫使用 outfit snapshot + authored curves 建立每角色 driver。後者在循環 phase 之外保留 elapsed 求解時間，反向 seek 重建動態歷史，逐步求解 palette，再送到 imported pose 元件。共享的是不可變曲線，物理／pose 狀態不共用。

`PlaySharedAnimation` 以候選 driver／元件先完成零秒姿態，成功才提交；失敗保留舊 renderer、driver、時鐘與嘴型。直接修改 Character／Outfit 再要求 `RebuildCharacter` 是另一條重建流程，不具有相同切動畫 rollback 保證。詳見 [共用動畫切換](Docs/SHARED_ANIMATION_SWITCH378.md)。

### 共用資源、快取與打包

| 資料 | 位置／策略 | 邊界 |
|---|---|---|
| Portable 共用資源 | `Content/IndependentResources/v1/`，catalog + 內容 ID `.okasset`，LZ4／SHA-256 | 獨立卡引用的模型／材質／貼圖等；可由 `OK_BUILTIN_RESOURCES` 指定路徑 |
| 原始卡匯入基礎包 | `Content/IndependentResources/native_v1/`，catalog + 原始路徑以 `@` 分隔命名的 bundles；SHA-256 另存於 catalog | 建立 Editor 私有來源視圖，不等同 portable `.okasset` 格式 |
| 身體替換共用包 | `Content/IndependentResources/uncensor_v1/`，zipmods + selector config + catalog | 原始卡身體／部件選擇的補充來源，可由 `OK_UNCENSOR_RESOURCES` 指定 |
| mod／資源快取 | 來源根目錄 `.ok_cache.sqlite`，另保留歷史 TSV 相容流程 | 依 inventory、檔案時間／大小與相關 hash／版本失效；`OK_NOCACHE` 可用於診斷 |
| 程序內快取 | 解析資料及 immutable `Arc` snapshot 等 | 加速來源查找；每角色動態歷史仍需獨立初始化 |
| Unreal 顯示資源 | 即時 transient mesh／texture／material，或預先匯入 `.uasset` | Session 暖載入不表示 mesh／shader／渲染初始化零成本 |
| 診斷與輸出 | `Saved/Converted`、`IndependentCards`、`NativeImportSources`、`Tests`、`Logs` 等 | 本機產物；另存卡的實際輸出目錄可由使用者指定 |

`KKUnityBundle.Build.cs` 將 `v1` catalog／`.okasset` 宣告為 NonUFS runtime dependencies，因 Rust 用普通檔案 IO 讀取，不能只放在不可直接讀取的 pak。已匯入的 Unreal 模型／動畫資產則走 UE cook。`native_v1` 是 Editor 來源準備流程使用的另一種包，不能因 `v1` staging 已設定就推論它的全部發佈需求也已完成。

Windows build 會呼叫 `build-release.cmd`，靜態連結 `ok_extract.lib`，並追蹤 Rust 原始碼／library／build stamp 以使 UBT 重新連結。GPU 合成輔助另連結 D3D11／DXGI／D3DCompiler；Unreal renderer 本機預設則是 DX12。修改 Rust 只跑 Cargo 不會替換目前已載入的 UE module。

### 大量共用資源的內容與檔案大小

以下是 **2026-10-11 本機工作區的實際盤點**，以各檔案的 `stat().st_size` 相加，包含 catalog；**MiB = 1,048,576 bytes，GiB = 1,073,741,824 bytes**。`uncensor_v1` 與 `IndependentImports` 的數字與 10-03 相同；`v1` 因角色卡資料擴大、`CharacterCards` 因新增卡片而重新盤點；`native_v1` 則因 10-11 移除 175 個地圖 bundle 而縮小（見下方說明）。這是檔案內容長度，並非 NTFS「占用空間」、壓縮安裝包大小、VRAM 或載入後 RAM。含 hard link 的不同路徑可能共用同一份磁碟資料，因此不同目錄的容量不能直接相加當成實際新增磁碟占用。數字也會隨本機新增資源或測試產物變動。

| 目錄 | 實際檔案數 | 檔案長度合計 bytes | 容量 | 在架構中的角色 |
|---|---:|---:|---:|---|
| `Content/IndependentResources/native_v1/` | 972 | 22,768,092,780 | 21.204 GiB | 原始 Unity 基礎資源庫（971 個 bundle 加 catalog；地圖 bundle 已移除），供原始卡／動畫匯入解析 |
| `Content/IndependentResources/v1/` | 68,437 | 5,168,502,389 | 4.814 GiB | 獨立卡的去重、壓縮、已拆解共用資源（68,434 個 `.okasset`，另有 catalog 17.3 MiB、catalog 舊版備份與 `renderer_defaults.json`） |
| `Content/IndependentResources/uncensor_v1/` | 27 | 182,855,044 | 174.384 MiB | UncensorSelector 身體／部件 zipmod 與預設設定 |
| **三個共用包合計** | **69,436** | **28,119,450,213** | **26.188 GiB** | 約 28.119 GB 十進位檔案長度 |
| `Content/CharacterCards/` | 3,115 | 15,435,308,991 | 14.375 GiB | 角色卡 PNG／APNG（含 `CrowdAPNG/`）與 `.okstates` 等，不屬於共用包 |
| `Content/IndependentImports/` | 24,593 | 4,831,498,406 | 4.500 GiB | 多輪保存的 Unreal 角色／動畫產物，另外計算 |
| `Content/Koikatsu/` | 9 | 19,163,725 | 18.276 MiB | 目前此目錄內的動畫等 metadata 資產 |

#### `native_v1`：整批原始資源的可讀檔名副本

目前容量仍以這個包為主，約占三個共用包總長度的 **81.0%**。**2026-10-11 已從磁碟移除 175 個地圖 bundle**（`abdata/map/` 100 檔與 `abdata/studio/map/` 75 檔，共 7,262,186,411 bytes），移除前已備份到 `C:\portable\OpenKoikatsu-Content-backup-20261011-171807` 並逐檔核對 SHA-256；catalog 檔本身（SHA-256 不變）仍列出 1,146 項，所以 catalog 項目數多於磁碟上的 971 個 bundle，對地圖項目不能再要求檔案存在。細節見 `Saved/Reports/resource-audit-2026-10-11/`。`Tools/build_native_resources365.lua` 遍歷來源 **整個 `abdata` 目錄**，不是只抽出某張人物卡用到的 mesh／貼圖。它保留原始檔案 bytes（包括 Unity bundle 自己的壓縮），以原始 logical 路徑將 `/` 換成 `@` 命名，保留原始副檔名，沒有再轉成 `.okasset` 或先烘焙成 Unreal mesh。

```text
Content/IndependentResources/native_v1/
  catalog.json               # logical 路徑 → file 檔名、SHA-256、bytes
  bundles/abdata@chara@co_top_00.unity3d
  bundles/abdata@studio@sound@bgm@bgm_27.unity3d
```

catalog 是 schema 1、kind `native-base-bundles`，目前有 **1,146 個 logical entries、1,146 個來源檔案，且 SHA-256 都不同**。payload 合計 **30,030,018,520 bytes**，catalog **260,671 bytes**。每項 `path` 保留原始路徑，`file` 指向可讀檔名，`sha256` 與 `bytes` 用於完整性驗證。可讀命名本身不提供去重或額外壓縮；同內容的不同來源路徑在新建包時仍保存各自檔名。

例如 `abdata/studio/sound/bgm/bgm_27.unity3d` 對應 `bundles/abdata@studio@sound@bgm@bgm_27.unity3d`。載入器先讀取 `file`，再核對長度與完整 SHA-256，最後還原成私有來源視圖的原始資料夾結構。沒有 `file` 的舊 catalog 仍以 SHA-256 檔名載入，因此舊包也可使用。為避免 `/` 與原始 `@` 名稱混淆、Windows 檔名衝突或長度超限，建包工具會在寫入前拒絕不適用的來源路徑。

既有包可使用 `Tools/lua/lua.exe Tools/rename_native_resources.lua --pack Content/IndependentResources/native_v1 --backup Saved/Reports/native-resource-names-before.json` 遷移。工具先驗證全部來源 SHA-256，保存舊 catalog，在包內建立指向同份資料的可讀檔名，再原子更新 catalog，最後移除舊雜湊名稱，不重新複製 28 GiB；發布 catalog 前失敗會撤回新名稱。本機 2026-10-03 已完成全部 1,146 檔遷移，原 payload bytes 不變；舊 catalog 備份在 `Saved/Reports/native-resource-names-before-2026-10-03.json`。

按 catalog 的 `abdata` 第一層路徑分類，以下容量不含 catalog：

| 來源群組 | logical 檔案數 | bytes | 容量 | 內容／用途 |
|---|---:|---:|---:|---|
| `sound` | 238 | 9,474,225,942 | 8.824 GiB | 音訊來源資源 |
| `studio` | 148 | 8,095,109,842 | 7.539 GiB | Studio 動畫、地圖、材質與貼圖等 |
| `chara` | 335 | 6,300,999,494 | 5.868 GiB | 人物、頭髮、服裝與相關來源資源 |
| `h` | 22 | 2,500,027,766 | 2.328 GiB | 配對動畫及相關來源資料 |
| `map` | 100 | 2,403,726,225 | 2.239 GiB | 地圖與材質來源 |
| `action` | 42 | 458,564,773 | 437.321 MiB | 行動系統來源資料 |
| `tutorial` | 4 | 236,513,934 | 225.557 MiB | 教學來源資料 |
| `adv` | 148 | 185,791,488 | 177.185 MiB | ADV 來源資料 |
| `studio_k` | 5 | 175,080,732 | 166.970 MiB | 另一組 Studio 來源資料 |
| 其他與根目錄 | 104 | 199,978,324 | 190.714 MiB | `vr`、`ui`、`custom`、`list`、`camera` 等 |
| **catalog 記錄合計（10-03 盤點）** | **1,146** | **30,030,018,520** | **27.968 GiB** | catalog 另計；磁碟上已移除 map 100 檔與 studio/map 75 檔（7,262,186,411 bytes），現存 971 檔／22,767,832,109 bytes |

以上是資源存在的盤點，**不表示程式已實作地圖、ADV、教學或完整遊戲玩法**。單一角色載入也不等於整個基礎庫都會駐留 RAM。2026-10-11 起，`OKResolveCardSource` 建立原始卡來源時排除 `abdata/map/` 與 `abdata/studio/map/`，不讀取、驗證或掛載這兩類場景 payload；其他 catalog 項目仍逐項驗證大小及 SHA，來源準備成本尚未縮至單一卡片的實際依賴。

##### 磁碟上的共用包實際保存什麼

約 **26.19 GiB = 原始基礎資源 21.204 GiB + 獨立卡共用資料 4.814 GiB + 身體替換來源 174.384 MiB**（地圖移除前為 27.968 GiB 的原始基礎資源）。以下 catalog 分類表是 10-03 的完整盤點，其中 `map` 與 `studio/map` 兩組已不在磁碟上。它不只是人物模型包：最大的 sound 群組主要是角色語音，其次是 Studio 場景／材質，再來才是人物服裝與外觀資源。以下依目前 catalog 的 logical 路徑／檔名細分；容量是整個來源 bundle 的大小，沒有把 bundle 內的模型、貼圖或音訊逐項解包重算。內容說明依來源命名與載入用途整理，不代表每個 bundle 的全部內部物件都已盤點。

**音訊 sound：238 檔，8.824 GiB。** pcm 是來源資源分類名稱，不表示這些來源全都是未壓縮 PCM；bundle 內音訊可能仍使用自己的編碼。角色語音路徑包含人物編號及 adv 等子分類。

| catalog 路徑／檔名群組 | 檔案數 | bytes | MiB | 內容 |
|---|---:|---:|---:|---|
| `sound/data/pcm` | 207 | 9,343,612,420 | 8910.763 | 角色語音／對話來源，包含各人物的 ADV 等語音子目錄 |
| `sound/data/bgm` | 21 | 106,447,859 | 101.517 | 背景音樂，包含 kks_bgm 系列 |
| `sound/data/se` | 5 | 20,313,821 | 19.373 | 一般音效 |
| `sound/data/systemse` | 3 | 3,841,538 | 3.664 | 系統／操作音效 |
| `sound/setting` | 2 | 10,304 | 0.010 | 一般及 3D 音訊設定 |

**人物 `chara`：335 檔，5.868 GiB。** 不同版本／追加編號的來源包分別保存；以下將相同部位合併統計。`mt_*` 是外觀材質／貼圖相關來源，`co_*` 是服裝部位，`ao_*` 是配件部位。

| catalog 路徑／檔名群組 | 檔案數 | bytes | MiB | 內容 |
|---|---:|---:|---:|---|
| `chara/co_top_*` | 12 | 1,688,374,821 | 1610.160 | 上衣來源 |
| `chara/bo_*` | 10 | 840,023,454 | 801.109 | 頭部及前髮／後髮／側髮等來源 |
| `chara/mt_*` | 54 | 756,744,827 | 721.688 | 身體／臉部細節、眼睛、妝容、圖案、遮罩、ramp 等外觀來源 |
| `chara/ao_*` | 65 | 693,261,826 | 661.146 | 手臂、頭部等配件來源 |
| `chara/co_bot_*` | 9 | 690,780,230 | 658.779 | 下裝來源 |
| `chara/co_shoes_*` | 5 | 408,248,640 | 389.336 | 鞋子來源 |
| `chara/co_bra_*` | 4 | 310,531,907 | 296.146 | 胸罩來源 |
| `chara/cpo_*` | 6 | 270,740,119 | 258.198 | jacket／sailor 等服裝子部件來源 |
| `chara/co_socks_*` | 2 | 165,138,527 | 157.488 | 襪子來源 |
| `chara/co_shorts_*` | 2 | 154,944,321 | 147.766 | 內褲來源 |
| `chara/co_gloves_*` | 3 | 144,834,322 | 138.125 | 手套來源 |
| `chara/co_panst_*` | 3 | 88,319,208 | 84.228 | 褲襪來源 |
| `chara/oo_base.unity3d` | 1 | 41,568,676 | 39.643 | 角色基礎部件來源 |
| `chara/thumb` | 152 | 31,512,664 | 30.053 | 人物／服裝／配件的選擇縮圖 |
| `chara/mm_base.unity3d` | 1 | 7,562,922 | 7.213 | 依來源路徑分類；未在此表逐物件解包 |
| `chara/mishiki_suit.unity3d` | 1 | 4,806,019 | 4.583 | 指定服裝來源包 |
| `chara/sunshine` | 2 | 3,149,594 | 3.004 | Sunshine 子目錄中的追加服裝及縮圖 |
| `chara/etc.unity3d` | 1 | 413,093 | 0.394 | 其他人物來源 |
| `chara/oo_hand.unity3d` | 1 | 35,020 | 0.033 | 手部來源 |
| `chara/face_preset_00.unity3d` | 1 | 9,304 | 0.009 | 臉型預設來源 |

**Studio、配對與地圖：** Studio 共 148 檔／7.539 GiB，h 共 22 檔／2.328 GiB，map 共 100 檔／2.239 GiB。這些不只是角色動畫，也保存場景、材質庫、天空、地圖互動點與介面來源；普通地圖與 Studio 地圖是 catalog 中兩組不同來源。

| catalog 路徑／檔名群組 | 檔案數 | bytes | MiB | 內容 |
|---|---:|---:|---:|---|
| `studio/map` | 75 | 4,858,460,186 | 4633.389 | Studio 地圖、地圖貼圖及材質 |
| `h/anim` | 13 | 2,351,206,525 | 2242.285 | 女性、男性及 parts 配對動畫來源 |
| `map/materials` | 1 | 1,824,001,341 | 1739.503 | 普通地圖共用材質庫 |
| `studio/mat` | 2 | 1,109,156,594 | 1057.774 | Studio 共用材質來源庫 |
| `studio/*.unity3d` | 18 | 989,736,768 | 943.887 | Studio 根目錄的物件來源包 |
| `studio/anime` | 2 | 897,428,176 | 855.854 | Studio 動畫來源 |
| `map/scene` | 30 | 504,446,967 | 481.078 | 水族館等普通地圖場景 |
| `studio/sound` | 30 | 160,934,447 | 153.479 | Studio 音樂／音效來源 |
| `h/list` | 6 | 81,551,986 | 77.774 | 配對動畫／模式清單來源 |
| `h/common` | 1 | 66,403,772 | 63.328 | 配對共用來源 |
| `studio/base` | 1 | 51,855,920 | 49.454 | Studio 基礎來源 |
| `map/actionpoint` | 18 | 35,554,649 | 33.908 | 地圖行動互動點 |
| `studio/sky` | 1 | 21,700,364 | 20.695 | 天空來源 |
| `map/common` | 1 | 16,777,740 | 16.000 | 地圖共用來源 |
| `map/thumbnail` | 1 | 10,204,721 | 9.732 | 地圖選擇縮圖 |
| `map/areastatepoint` | 2 | 4,642,775 | 4.428 | 區域狀態點 |
| `studio/info` | 18 | 4,156,858 | 3.964 | Studio 資源資訊／清單 |
| `map/datepoint` | 9 | 3,595,001 | 3.428 | 約會互動點 |
| `map/playeractionpoint` | 1 | 3,229,297 | 3.080 | 玩家行動點 |
| `studio/filter` | 1 | 1,680,529 | 1.603 | 畫面濾鏡來源 |
| `map/waitpoint` | 22 | 647,439 | 0.617 | 等待點 |
| `h/sprite` | 1 | 433,189 | 0.413 | 配對介面圖像來源 |
| `h/scene` | 1 | 432,294 | 0.412 | 配對角色選擇場景來源 |
| `map/object` | 1 | 243,544 | 0.232 | 地圖物件來源 |
| `map/advpos` | 8 | 180,286 | 0.172 | ADV 場景位置 |
| `map/list` | 4 | 170,025 | 0.162 | 地圖及出入口等清單 |
| `map/sound` | 1 | 24,712 | 0.024 | 地圖音訊相關來源 |
| `map/placearea` | 1 | 7,728 | 0.007 | 地點區域來源 |

**其餘來源：** action 包含 animator、地圖物件、選單、行動控制與清單；adv 包含劇本、背景、motion／controller、淡入淡出及事件圖像；tutorial 保存教學資源；studio_k 保存另一組動畫、材質與物件包。上方合併的「其他與根目錄」另包含以下來源，避免將這 190.714 MiB 誤認為全都是索引：

| catalog 路徑／檔名群組 | 檔案數 | bytes | MiB | 內容 |
|---|---:|---:|---:|---|
| `vr` | 3 | 62,800,499 | 59.891 | VR 角色選擇與配對來源 |
| `ui` | 1 | 61,304,547 | 58.465 | 一般介面來源 |
| `shortcut` | 1 | 31,150,250 | 29.707 | 快捷操作來源 |
| `custom` | 14 | 17,387,093 | 16.582 | 角色編輯預設、色樣、場景與 BGM 清單 |
| `communication` | 6 | 8,847,169 | 8.437 | 交流／對話資訊來源 |
| `camera` | 2 | 7,466,206 | 7.120 | 行動與雙人拍照鏡頭來源 |
| `twoshot` | 2 | 4,612,688 | 4.399 | 雙人拍照 prefab／清單 |
| `network` | 3 | 2,488,201 | 2.373 | 網路介面／檢查來源 |
| `esthetic` | 12 | 2,209,983 | 2.108 | esthetic 的 animator、prefab 及清單來源 |
| `etcetra` | 3 | 999,422 | 0.953 | config／exp 等設定清單 |
| `list` | 21 | 501,634 | 0.478 | 角色編輯清單、shape 修正、隨機名字等 |
| `根目錄 manifest／索引` | 36 | 210,632 | 0.201 | abdata、add*、studio* 根目錄來源索引 |

容量最大的六個 logical 檔案如下；磁碟上實際名稱是將下列路徑的 `/` 換成 `@`：

| logical 檔案 | bytes | 容量 |
|---|---:|---:|
| `abdata/studio/map/materials/00.unity3d` | 1,824,001,573 | 1.699 GiB |
| `abdata/map/materials/00.unity3d` | 1,824,001,341 | 1.699 GiB |
| `abdata/chara/co_top_00.unity3d` | 1,203,917,264 | 1.121 GiB |
| `abdata/studio/map/00/tex.unity3d` | 1,139,881,160 | 1.062 GiB |
| `abdata/studio/mat/00.unity3d` | 848,930,520 | 809.603 MiB |
| `abdata/studio/anime/00.unity3d` | 810,218,774 | 772.685 MiB |

建包時一次串流完成副本寫入、SHA 與 byte count，核對來源 ID／長度／mtime；完成後在包內原子發布 blob，再發布 catalog。**建包產生的是獨立來源副本**，不依賴原遊戲檔案持續存在。後續匯入在 `Saved/NativeImportSources/<GUID>/abdata/...` 使用 hard link 指向這份包，同磁碟不重新複製約 21 GiB，跨磁碟才複製；不同來源視圖的檔案長度仍會各自被一般目錄加總計入。快取或來源視圖不是第二套獨立基礎庫。詳見 [來源複製一致性](Docs/NATIVE_RESOURCE_COPY368.md)。

#### `v1`：獨立人物卡的拆分與共用

這個包保存 **已解碼、可共用的資料塊**，與上面的原始 bundle 庫不同。`portable_resources.rs` 把來源 Session 拆成「共用資料」、「卡片獨有資料」與「角色參數／狀態」；同種內容依資源 ID 存一份，同一資源的多個使用名稱記在 catalog labels。`.okasset` 使用 `OKAS0001` header、原始長度與 LZ4 payload，載入時驗證內容 ID。

```text
Content/IndependentResources/v1/
  catalog.json
  assets/<內容 ID>.okasset
獨立 PNG / APNG 的 okPv：
  角色參數 + outfit 索引 + 共用 ID 引用 + 角色獨有資料
```

目前 **68,434 個 `.okasset`**，未壓縮資料合計 **8,008,062,785 bytes（7.458 GiB）**，保存檔合計 **5,143,598,372 bytes（4.790 GiB）**，相較原始資料長度減少約 **35.8%**；再加 catalog **18,125,953 bytes**（另有 `imports` 索引 1,074 項），目錄合計 **4.807 GiB**。這是資料塊壓縮比例，尚未計入多卡共用相同 ID 避免重複嵌入的額外效益。

以下按 catalog 的 `kind` 分組（2026-10-11 重新加總，與 10-10 相同）；「項目」是資料塊數，不是完整模型數：

| 分組 | 項目數 | 保存 bytes | 保存容量 |
|---|---:|---:|---:|
| 配件來源模型 `accessory_model`、`accessory_context` | 17,951 | 3,247,111,674 | 3,096.670 MiB |
| 貼圖／ramp `texture`、`ramp_png` | 3,749 | 1,223,700,782 | 1,167.012 MiB |
| 網格、UV、權重、bind pose、morph、頂點色 | 33,963 | 531,347,704 | 506.730 MiB |
| 骨架、身體／頭部 rest、shape keys、手型、物理／PV／視線設定 | 6,017 | 139,637,626 | 133.172 MiB |
| 材質定義 `material` | 6,754 | 1,800,586 | 1.717 MiB |
| **合計** | **68,434** | **5,143,598,372** | **4,905.1 MiB（4.790 GiB）** |

幾何分組包含 `indices`、`rest_positions/normals/tangents`、`bone_idx`、`weights`、`bind_poses`、`uvs/uv2/uv3/uv4`、`vertex_colors` 與 morph／blend 資料；設定分組包含 body／head rest、shape keys、hand shapes、dynamics／colliders、EyeLook、PV 等。角色合成貼圖、覆寫數值與不能共用的幾何狀態留在卡內，不能把共用包容量當成單張卡完整容量。

目前 catalog 已擴充；[早期內建資源文件](Docs/BUILTIN_RESOURCES.md) 的 579 項／約 20 MB 是當時特定卡與服裝的歷史快照，並非現在目錄大小。增添卡片可能產生新資料塊，但相同 ID 不重存；此包仍不是全部遊戲／所有 mod 的全集。

#### `uncensor_v1`：共用身體替換來源

此包目前是 **25 個 `.zipmod`（182,843,245 bytes）**、一份 selector config（**4,960 bytes**）與 catalog（**6,839 bytes**），合計 **27 檔／174.384 MiB**。catalog 記錄 package、部件 GUID 與 bytes；它不是 `native_v1` 的 SHA bundle 索引，也不是 portable `.okasset` 索引。

目前 25 個 zipmod 的明細如下；package 是 catalog 中的套件 ID，檔案大小包含 zipmod 內全部內容。它們涵蓋身體、肌肉／截肢體型、乳頭及生殖部件替換；套件 ID 不等同每個可選部件 GUID，單包可以含多個部件。

| package ID | zipmod 檔名 | bytes | MiB |
|---|---|---:|---:|
| `SAC.ucspack` | `Sideloader Modpack - KKS_UncensorSelector_[SAC] Uncensor Selector Pack v0.9.2.zipmod` | 65,940,378 | 62.886 |
| `ucs.evaan_musclebody` | `Sideloader Modpack - KKS_UncensorSelector_[KKS][Female]EV_MuscleBody.zipmod` | 25,505,631 | 24.324 |
| `com.nammiyoo.outlined_pussy_pack` | `Sideloader Modpack - KK_UncensorSelector_[Nam Miyoo] Nam Outlined Pussy Pack v0.2.3.zipmod` | 14,516,372 | 13.844 |
| `Hansh.Horse` | `Sideloader Modpack - KK_UncensorSelector_[Hansh] HanshHorseSchlong v0.1.1.zipmod` | 10,714,170 | 10.218 |
| `uncensor.malepuffynipples` | `Sideloader Modpack - KK_UncensorSelector_origami frog_[origami frog] Male Puffy Nipples v1.0.zipmod` | 9,161,274 | 8.737 |
| `Lizard.Dong` | `Sideloader Modpack - KK_UncensorSelector_[anon_n64] Lizard Dong v0.1.1.zipmod` | 7,336,590 | 6.997 |
| `BP.profundis` | `BetterPenetration_[KKS][Body][BP] Profundis.zipmod` | 7,039,062 | 6.713 |
| `BP.innie` | `BetterPenetration_[KKS][Body][BP] SAC Innie.zipmod` | 6,952,299 | 6.630 |
| `Onisaki_kiara_body_123_123` | `KKSImportedMods_作者系列含mod2_NewBie_mod_Kirara_body.zipmod` | 6,046,258 | 5.766 |
| `uncensor.moderchan` | `Sideloader Modpack - KK_UncensorSelector_[moderchan] Moderchan Uncensor.zipmod` | 5,437,528 | 5.186 |
| `bodymod.amputee` | `Sideloader Modpack - KK_UncensorSelector_[DeathWeasel] Amputee Body Mod v1.0.3.zipmod` | 5,235,025 | 4.993 |
| `uncensor.KK_LO` | `Sideloader Modpack - KK_UncensorSelector_[Unknown] KK_LO_pussy v0.5.4.zipmod` | 4,996,099 | 4.765 |
| `anon.uncensorselector.profundis` | `Sideloader Modpack - KK_UncensorSelector_[anon] Anon Profundis v0.5.2.zipmod` | 4,756,456 | 4.536 |
| `SAC.Dong` | `Sideloader Modpack - KK_UncensorSelector_[SAC] Dong v0.1.zipmod` | 1,776,557 | 1.694 |
| `BP.SAC_Dong` | `BetterPenetration_[KKS][Penis]{BP} SAC Dong.zipmod` | 1,338,231 | 1.276 |
| `uncensor.BP_SoS` | `BetterPenetration_[KKS][Penis][BP] SoS.zipmod` | 1,001,149 | 0.955 |
| `uncensor.SoS` | `Sideloader Modpack - KKS_UncensorSelector_[DeathWeasel] SoS Uncensor v1.3.zipmod` | 976,993 | 0.932 |
| `uncensor.BP_Bubblegum` | `BetterPenetration_[KKS][Penis][BP] Bubblegum.zipmod` | 753,551 | 0.719 |
| `uncensor.BP_Cartoon` | `BetterPenetration_[KKS][Penis][BP] Cartoon.zipmod` | 625,907 | 0.597 |
| `uncensor.CartoonUncensor` | `Sideloader Modpack - KK_UncensorSelector_[lordmogsama] Cartoon Uncensor v1.1.zipmod` | 575,813 | 0.549 |
| `bp.balls.color_match_big` | `BetterPenetration_[KKS][Balls][BP] DA Color Match.zipmod` | 566,336 | 0.540 |
| `bp.balls.color_match` | `BetterPenetration_[KKS][Balls][BP] Color Match.zipmod` | 541,888 | 0.517 |
| `balls.color_match` | `Sideloader Modpack - KKS_UncensorSelector_[DeathWeasel] Color matching balls v1.0.zipmod` | 539,849 | 0.515 |
| `Alexae.BubblegumUncensor` | `Sideloader Modpack - KK_UncensorSelector_[Alexae] Bubblegum Uncensor v1.0.zipmod` | 267,851 | 0.255 |
| `balls.color_match_big` | `Sideloader Modpack - KK_UncensorSelector_[DAnon] Big Color Matching Balls v1.0.zipmod` | 241,978 | 0.231 |

`Tools/lua/lua.exe Tools/import_uncensor_resources.lua` 從已安裝 mod 的 manifest 收集支援的身體／部件替換來源，略過 mosaic 預設項目；相同部件 GUID 的 Sunshine 資源優先於舊版來源。工具對 zipmod **優先使用 hard link**；目前跨磁碟錯誤（Windows error 17）直接拒絕，其他 link 錯誤才嘗試複製，config 另行複製，所以它與 `native_v1` 建包的獨立副本語義不同：刪除原 zipmod 路徑不會使仍有連結的包檔消失，但直接覆寫同一個已連結檔案的 bytes 可能影響所有連結；不能將 hard link 當成隔離備份。

目前橋接設定共用包路徑，Rust 優先使用明確的 `OK_UNCENSOR_RESOURCES`／工作範圍 override，否則尋找 portable 共用包旁的 `uncensor_v1`；來源 config 解析另有遊戲目錄 fallback。原始卡匯入也將此包的 config／zipmod 加入私有來源視圖。一般卡片額外需要的頭髮、衣服等 mod 仍由相鄰 zipmod 或識別到的遊戲 mods 補充，不能把這 25 包視為所有 mod。

#### `IndependentImports`：已轉成 Unreal 的產物

這個目錄是另一層：Static／Skeletal mesh、Skeleton、材質、貼圖、角色 manifest、烘焙動畫與共享曲線等 `.uasset`，不是 Rust 來源共用包。現有 **24,593 檔／4.500 GiB** 包含 64 個 Stage 目錄，多次試驗、舊版本及驗收資產都在內；**不是每次執行或交付都必須攜帶的單一資源集**。

部分代表目錄的實際長度如下，這些是整個資料夾容量，不是單一 `.uasset` 大小：

| 目錄 | 檔案數 | bytes | 容量 |
|---|---:|---:|---:|
| `Stage361AllR1` | 1,667 | 196,524,507 | 187.420 MiB |
| `Stage372FemaleCardR3` | 359 | 75,084,182 | 71.606 MiB |
| `Stage372MaleCardR5` | 108 | 28,841,029 | 27.505 MiB |
| `Stage372FemaleFloatR2` | 5 | 121,280,976 | 115.663 MiB |
| `Stage372MaleFloatR2` | 5 | 29,173,631 | 27.822 MiB |
| `Stage376FemaleR3` | 372 | 128,582,713 | 122.626 MiB |
| `Stage376MaleR1` | 141 | 56,533,439 | 53.914 MiB |
| `Stage376SharedR3` | 2 | 514,026 | 0.490 MiB |
| `Stage377SharedStandR1` | 2 | 1,336,110 | 1.274 MiB |

共用原作曲線保存一次，由各角色 snapshot／driver 求解；烘焙動畫則保存角色骨架上的軌道，因此大小及用途不同。上表的共用曲線與烘焙資料夾不具有完全相同內容，不能直接拿比例當成全面壓縮率。Unreal 匯入的不同 Stage 也未保證跨目錄材質／貼圖已全域去重。

#### 分發、容量估算與盤點邊界

- **即時原始卡匯入環境：** 需要 `native_v1` 的保留資源，以及對應 selector／mod 來源。`abdata/map/` 與 `abdata/studio/map/` 已由人物卡來源準備排除，可保留索引並移除這兩類場景 payload。若要繼續裁剪其他 bundle，仍需建立實際依賴閉包並驗證；不能由這兩類排除規則推論音訊或其他 Studio 資源也可刪。
- **獨立卡預覽：** 需要卡片引用的 `v1` 共用內容及卡內獨有資料；目前 Build.cs 自動 staging 的來源包清單是 `v1` catalog／`.okasset`。`native_v1` 與 `uncensor_v1` 不能因存在於 Content 就假設會被相同規則打包。
- **已匯入資產播放：** 依使用的角色、模型、材質、貼圖與動畫參照 cook；烘焙播放不要求原卡或來源共用包。共用曲線播放需 driver／角色 snapshot，仍不代表要整個原始 bundle 庫。

本次核對 `native_v1`／`v1` 每個 catalog 項目的檔案存在性及長度，均吻合；後續可讀檔名遷移另完成 `native_v1` 全部約 30 GB 的 SHA-256 驗證，內容不變。未重新 cook 或測量整個安裝包。完整本機統計保存於 `Saved/Reports/README-resource-inventory-2026-10-03.json`；此報告包含各 Stage 目錄及細分 `kind`，屬本機生成資料，不納入 README 的通用依賴。

可在專案根目錄重新取得目錄的邏輯檔案長度（仍不等於 hard link 去重後的磁碟占用）：

```powershell
Get-ChildItem 'Content/IndependentResources' -Directory | ForEach-Object {
    $resourceStats = Get-ChildItem -LiteralPath $_.FullName -File -Recurse |
        Measure-Object -Property Length -Sum
    [pscustomobject]@{
        Resource = $_.Name
        Files = $resourceStats.Count
        Bytes = [long]$resourceStats.Sum
        GiB = [math]::Round($resourceStats.Sum / 1GB, 3)
    }
}
```

### 目錄導航與修改入口

| 路徑 | 用途／常見修改位置 |
|---|---|
| `Source/OpenKoikatsu/` | Gallery、相機、控制項、HUD、預覽擷取及應用層測試 |
| `Plugins/KKCard/` | 卡片格式、PNG／APNG、MessagePack、讀寫／保存 |
| `Plugins/KKSideloader/` | 來源目錄與 zipmod manifest／GUID／衝突 |
| `Plugins/KKUnityBundle/Source/KKUnityBundle/` | Rust 橋接、即時 Actor、蒙皮／材質／語音、配對、Editor 匯入 API |
| `Plugins/KKUnityBundle/Source/KKCardImporterEditor/` | Unreal Editor 匯入選單及 UI service |
| `Plugins/KKImportedAssets/` | 保存資產格式、角色組裝、動畫與嘴型 Runtime |
| `Plugins/KKRuntimePose/`、`Plugins/KKCrowdGpuPacking/` | 即時姿態與人群 GPU 動畫的 Runtime 模組 |
| `Source/OpenKoikatsu/OKCrowd*`、`OKStreetSocial*`、`OKPaint*`、`OKCharacterMCP*` | 百人房間、街區、油漆與人物編輯 MCP 的應用層程式 |
| `Content/Scenes/CrowdRoom/`、`Content/Scenes/StreetSocial/`、`Content/PaintDemo/` | 百人房間、街區與油漆示範的地圖與資產 |
| `Tools/ok-extract/`、`Tools/vendor/` | Rust 核心與本機修補的 Unity 解析依賴 |
| `Tools/character_mcp/` | 人物編輯 MCP 的 Rust server、建置腳本與設定範例 |
| `Tools/GamePoseProbe/`、`Tools/RuntimeLightProbe/` | C# 遊戲原生量測，不是一般主程式的執行依賴 |
| `Tools/run_*.ps1`、`seal_*.py`、`anim_export/`、`lua/` | 自有驗證程序、證據封存與來源資料工具 |
| `Content/Koikatsu/` | Unreal 材質／模型及動畫目錄等內容 |
| `Content/IndependentImports/` | 各輪已匯入角色／動畫資產；具體測試輸出見專項文件 |
| `Content/IndependentResources/` | 本機安裝的來源／portable 共用資源，不是程式碼授權資產 |
| `Docs/`（含 `Docs/ERROR_LOG.md`） | 設計、專項驗證、歷史決策與失敗紀錄 |
| `Saved/` | 本機生成內容、logs、fixtures、截圖、封存與輸出 |
| `ref/` | 設計參考與後續玩法規劃 |

修改 UI 從 Gallery／controller 開始；修改來源動畫／物理從 Rust Session 與對應求解模組開始；修改原生材質顯示從 PreviewActor／材質家族及 texture runtime 開始；修改保存角色的播放從 `KKImportedAssets` 與 shared driver 開始。跨 FFI 或 skin 契約的變動需要同步檢查 Rust、C header、C++ 橋接、匯入與重開流程。

## 開發環境

- Windows x64；目前建置與驗收主要在 Windows 上進行。
- Unreal Engine **5.8.4**（PhysX 5.11 分支），本機路徑預設 `E:\PhysX\UE5.8`；腳本一律透過 `Tools\ok_engine.lua` 取得，可用環境變數 `OK_ENGINE_ROOT` 或 `Tools\engine.local.json` 覆寫。引擎需帶的補丁見 `Tools\EnginePatches\README.md`。
- Visual Studio 的 C++ 遊戲開發工具及 Windows SDK，版本須符合 UE 5.8 工具鏈要求。
- Rust／Cargo，使用 Windows MSVC 工具鏈；`cargo` 須在 PATH，或位於 `%USERPROFILE%\.cargo\bin\cargo.exe`。
- 使用者自己的 Koikatsu Sunshine 安裝及卡片需要的 mods。**遊戲根目錄是本機設定，這份文件與 `Config/DefaultGame.ini` 裡的路徑都只是範例，不保證在你這台機器上存在**（E 這台 2026-11-19 當時是 `D:\XKoikatuSunshine`，版控的 ini 還寫著已經不存在的 `D:/KoikatuSunshine`）。實際路徑用讀卡器「設定 › 遊戲目錄」設，它覆寫 ini；不要為了自己的機器去改版控那行。指到不存在的資料夾時讀卡器會在畫面與 log 講明，見 [Docs/ERROR_LOG.md](Docs/ERROR_LOG.md) 2026-11-19 那條。注意資料夾拼字。

以下命令以本機路徑為例，請依安裝位置調整。`.uproject` 的 `EngineAssociation` 目前留空，可直接指定 UE 5.8 Editor 開啟。

`OpenKoikatsu.uproject` 另啟用了本機商用 Editor 外掛 `BpGeneratorUltimate`，其內容未納入 Git。新環境若沒有此外掛，須在 `.uproject` 停用該項或自行提供；目前還有這項本機設定依賴。

## 建置與啟動

在專案根目錄的 PowerShell 執行：

```powershell
# 建置 Rust 靜態函式庫
cargo build --release --lib --manifest-path .\Tools\ok-extract\Cargo.toml

# 建置 Unreal Editor 專案
& 'E:\PhysX\UE5.8\Engine\Build\BatchFiles\Build.bat' OpenKoikatsuEditor Win64 Development '-project=C:\portable\OpenKoikatsu\OpenKoikatsu.uproject' -waitmutex

# 開啟 Editor
& 'E:\PhysX\UE5.8\Engine\Binaries\Win64\UnrealEditor.exe' 'C:\portable\OpenKoikatsu\OpenKoikatsu.uproject'
```

Editor Target 的 PreBuildSteps 與 `KKUnityBundle.Build.cs` 會呼叫 `Tools/ok-extract/build-release.cmd` 建置 Rust release library。腳本會更新 `OKExtractBuildStamp.h`，Build.cs 也列出 Rust 外部依賴，讓 UE 重新連結新函式庫。修改 Rust 後應完成整個 UE build 再驗證；僅執行 Cargo 不會更新已載入的 UE DLL。舊交接文件中的手動 touch 做法是較早期流程。

示範入口：

- `StreetSocial.cmd`：街區交流 demo。
- `CrowdRoom100.cmd`：百人房間（GPU 開發路徑），使用每張卡的 Instant Meshes 低模，見 [APNG 低模伴隨檔](Docs/APNG_LOWPOLY.md)。
- `SceneEditor.cmd [場景檔]`：OK Studio 場景編輯器（只有 Studio 的 UI，不含讀卡畫面）；可開 .okscene、OK 場景卡或原作 KStudio 場景 PNG，見 [OK Studio 計畫](Docs/OK_STUDIO_PLAN.md) S2。
- 人物編輯 MCP：`Tools/lua/lua.exe Tools/character_mcp/build.lua --test`，產物 `Tools/character_mcp/bin/ok-character-mcp.exe`。

若需要 Visual Studio 專案檔：

```powershell
& 'E:\PhysX\UE5.8\Engine\Build\BatchFiles\GenerateProjectFiles.bat' 'C:\portable\OpenKoikatsu\OpenKoikatsu.uproject' -game
```

## 使用卡片牆

1. 在 `Config/DefaultGame.ini` 設定自己的遊戲根目錄：

   ```ini
   [/Script/KKSideloader.KKGameRoot]
   Root=C:/portable/KoikatuSunshine
   ```

2. 確認人物 PNG 位於該安裝的 `UserData/chara/female/`，需要的 zipmod 位於 `mods/`。
3. 開啟專案並按 Play，選擇卡片後按「載入 3D」。首次載入需解析資源與建立快取。
4. 使用身形、表情、服裝及動畫控制；遊戲動畫參數滑桿依選取來源產生。
5. 填寫另存資料夾後，以「另存」保存暱稱與已支援身形數值；一般保存保留原預覽，符合條件的獨立卡可另外匯出四視圖 APNG。此功能仍不代表完整捏人設定都能保存。

Gallery 使用設定的 GameRoot；部分診斷命令與 probe runner 仍寫死本機遊戲／測試卡路徑。例如 `ok.ShotPreview` 使用 `C:/portable/KoikatuSunshine`，換環境須先檢查對應來源與 runner。

## 離線抽取與診斷

CLI 可依人物卡輸出 OBJ、貼圖與 `manifest.json`，也可列出動畫名稱：

```powershell
cargo run --release --manifest-path .\Tools\ok-extract\Cargo.toml -- 'C:/portable/KoikatuSunshine' 'Saved/Converted/manual' 'C:/portable/KoikatuSunshine/UserData/chara/female/card.png'

cargo run --release --manifest-path .\Tools\ok-extract\Cargo.toml -- 'C:/portable/KoikatuSunshine' --list-clips
```

一般 Gallery 載入直接透過 C ABI 開啟 Rust Session，不需要先手動跑 CLI。OBJ 路徑仍保留作離線輸出與備援。

`ok.ShotPreview` 可批次拍全身、正臉與側臉；詳細參數與測試卡依各專項 runner 設定。結果通常位於 `Saved/Screenshots/` 或 `Saved/DebugShots/`。`Saved/Tests/` 保存原生 fixture 與比對資料，`Saved/Logs/` 保存建置、驗證及 audit 紀錄。

## 驗證狀態

目前採用遊戲原生 probe、Rust 數值比對、UE Automation、真實 RHI 截圖及目視檢查共同驗證。原生取樣器比對與共用 Session 整合測試分別保存，避免把同一路徑的自我比對當成原生一致性證據。

- **動畫來源語義：** base／layer／parallel CrossFade、圖層時鐘與 trigger 的歷史證據分散在各 Animator 文件（各輪交接紀錄 `HANDOFF*.md` 只留在本機，不進版控）。程式碼內有相應 Rust／UE 測試；某個 API 或測試存在，不表示完整 Unity 狀態機全部支援。
- **保存資產與獨立播放：** 完整部件原作動畫的男女卡、指定 walk／stand、RHI 及 detached 專案驗證見 [Stage372](Docs/COMPLETE_CHARACTER_ANIMATION372.md)；共用曲線切換失敗復原見 [Stage378](Docs/SHARED_ANIMATION_SWITCH378.md)。
- **載入、動畫準備與相機：** 實際 Gallery 背景重開見 [Stage381](Docs/GALLERY_ASYNC_RELOAD381.md)，來源快取／配對效能邊界見 [Stage389](Docs/ANIMATION_PERFORMANCE389.md)，NoCapture 下的 Slate 輸入事件驗證見 [Stage390](Docs/CAMERA_INPUT390.md)。這些專項結果不合併成全卡／全場景效能保證。
- 數值與顯示傳遞通過不表示所有 shader 已與遊戲逐像素相等；五卡及指定動作的覆蓋也不表示全 mods 通過。
- 已知 log 仍有 CommonUI routing error、Gallery C4701 警告及 cleanup hitch 等紀錄，不能概括成所有 log 無錯誤。

基本測試入口：

```powershell
cargo test --release --manifest-path .\Tools\ok-extract\Cargo.toml --lib

& 'E:\PhysX\UE5.8\Engine\Binaries\Win64\UnrealEditor-Cmd.exe' 'C:\portable\OpenKoikatsu\OpenKoikatsu.uproject' -unattended -NullRHI -nosound '-ExecCmds=Automation RunTests OpenKoikatsu' '-TestExit=Automation Test Queue Empty'
```

部分 Rust 測試標為 ignored，需外部遊戲、特定人物卡及原生 fixture，必須按專項文件另跑；一般測試命令不包含全部原生驗收。UE 測試也有本機資源依賴。不要同時執行會重新連結相同 Rust test executable 的流程，Windows 可能鎖住執行中的檔案。

2026-10-11 的 README 更新核對目前程式碼、`.uproject` 與 `DefaultEngine.ini`、模組與 Rust 目錄，並檢查文件連結；`v1` 與 `CharacterCards` 容量為本次重新盤點。未為這次文件編輯重新執行全套 build、遊戲探針或畫面驗收。

## 已知限制與後續工作

- 完整 Animator 自動狀態機、pending trigger、跨 state 的一般 transition 規則與 HandCtrl／item scheduler 尚未完成。
- CrossFade 已有 base、layer 與 parallel 實作／測試，仍不能推論任意 controller、active interruption、同步層或所有 transition 組合都已完整支援；歷史各輪缺口須連同後續專項紀錄閱讀。
- Directional 2D、mirror、foot IK、同步層 `affectsTiming=true`、零速／負速播放及完整 FK／IK 操作尚未完成。
- Studio 的完整場景存取、物件／道具排程、多角色互動及任意第三方物理覆寫仍未完整接入。
- 完整材質／shader 像素一致性與全卡片／全 mods 相容性尚未驗收；下巴輪廓問題依既有安排延期。
- 完整捏人保存、overlay／MaterialEditor 的全面相容、可自由再散布的原創開源角色資產，以及學園／ADV／RPG 等完整玩法仍屬後續工作。街區交流 demo 只是單一場景的示範，不代表這些玩法已完成。現有獨立載入技術不改變來源素材授權。
- 人物編輯 MCP 的工具覆蓋與未完成項見 [覆蓋表](Docs/CHARACTER_EDITOR_MCP_COVERAGE.md)；Instant Meshes 移植尚未接入提取程式。

## 文件導航

- 各輪交接紀錄 `HANDOFF*.md`、`NEXT_ROUND.md`、`FINALIK_PORT.md` 只留在本機，不進版控；[Docs/ERROR_LOG.md](Docs/ERROR_LOG.md)：失敗、修正與驗證邊界。
- [人物卡格式](Docs/CARD_FORMAT.md)、[資源流程](Docs/ASSET_PIPELINE.md)、[貢獻指南](Docs/CONTRIBUTING.md)。
- [動畫目錄](Docs/UNREAL_ANIMATION_CATALOG.md)、[表情與眨眼](Docs/UNREAL_FACE_BLENDSHAPES.md)、[手型](Docs/UNREAL_HAND_SHAPES.md)、[身體動態](Docs/UNREAL_BODY_DYNAMICS.md)。
- [Studio 初始化](Docs/UNREAL_STUDIO_INITIALIZATION.md)、[Yure](Docs/UNREAL_STUDIO_YURE.md)、[PV](Docs/UNREAL_STUDIO_PV.md)。
- [多層動畫](Docs/UNREAL_ANIMATOR_MULTILAYER.md)、[圖層時鐘](Docs/UNREAL_ANIMATOR_LAYER_CLOCK.md)、[Trigger re-entry](Docs/UNREAL_ANIMATOR_TRIGGER_REENTRY.md)、[基底 CrossFade](Docs/UNREAL_ANIMATOR_CROSSFADE.md)、[圖層 CrossFade](Docs/UNREAL_ANIMATOR_LAYER_CROSSFADE.md)。
- [原始卡匯入](Docs/CARD_IMPORTER_NATIVE365.md)、[原生基礎資源](Docs/NATIVE_RESOURCE_COPY368.md)、[完整部件動畫](Docs/COMPLETE_CHARACTER_ANIMATION372.md)、[共用動畫切換](Docs/SHARED_ANIMATION_SWITCH378.md)。
- [全服裝 APNG](Docs/APNG_ALL_OUTFITS.md)、[卡片載入 identity](Docs/CARD_LOAD_SELECTION380.md)、[Gallery 背景重開](Docs/GALLERY_ASYNC_RELOAD381.md)、[效能與快取](Docs/ANIMATION_PERFORMANCE389.md)、[相機輸入](Docs/CAMERA_INPUT390.md)。
- [讀卡器的多套 UI](Docs/READER_UI_SETS.md)：讀卡器的介面是**可以有好幾套的**（UI set，每一套自己一棵 `.dui` widget 樹，共用同一份人物資料與頁面機制）。預設 `classic`、瑞士風格 `swiss`、舊 UMG `legacy`；`-ReaderUI=<名稱>`、`設定 › 介面風格`、`ok.ReaderUI use <名稱>` 都能換，換了立刻生效並存下來。**動到讀卡器版面時要想一下這件事會不會只對其中一套成立**；加第三套的步驟寫在文件裡。
- [讀卡器的多語言](Docs/READER_I18N.md)：**畫面上的字一律從文字表來，程式裡只留 id；值（身分）永遠不是那個字**。id 怎麼命名、什麼算身分不入表（頁面的 `Name`、clip／state／來源名、行號與 key、MCP 的名稱）、英文數量句要用 ICU `plural`、`Tools\tests\test_reader_text.lua` 跟 `Tools\list_reader_screen_text.lua` 怎麼跑、換語言時要重寫哪些開機只建一次的 UMG（`Refresh*Labels()` 那一族）。**讀卡器加新字串前先看這份。**
- [讀卡器的進度條](Docs/READER_BUSY_PROGRESS.md)：**讀卡器裡任何超過 0.5 秒的 UI 動作都要上進度條**。新的長動作一律用 `OKBusy::Begin`／`FScope`（[`Source/OpenKoikatsu/OKBusyProgress.h`](Source/OpenKoikatsu/OKBusyProgress.h)）掛上去，不要另外做一套文字提示；報不出比例就讓它走 marquee，不要編百分比。
- [開卡效能優化（2026-11-17）](Docs/CARD_OPEN_PERF_20261117.md)：冷開的量測方法、做了什麼各省多少、**量過之後回退或放棄的與原因**（別重走一遍）。**改到開卡路徑（`Tools/ok-extract` 的 `extract`／`entries`／`push`／貼圖合成／`oklib`，或讀卡器的載入流程）之後，跑一次標準冷開基準並和上次比**：`.\Tools\lua\lua.exe Tools\card_open_baseline.lua -Compare latest`（固定六張代表卡、丟一輪暖機、總計超過約 3% 才算真的變化，`work from scratch` 是和機器忙不忙無關的那個數；跑之前確認機器上只有一個 Unreal）。
- [百人房間](Docs/CROWD_ROOM.md)、[百人房間環境](Docs/CROWD_ROOM_ENVIRONMENT.md)、[完整服裝 APNG（百人）](Docs/CROWD_APNG.md)、[人群 GPU 動畫](Docs/CROWD_GPU_ANIMATION_SCENE_CONTROL.md)、[人群品質 120 FPS](Docs/CROWD_QUALITY_120FPS.md)。
- [街區交流操作](Docs/STREET_SOCIAL_PLAY_GUIDE.md)、[街區交流完成狀態](Docs/STREET_SOCIAL_COMPLETION_PLAN.md)、[街區功能清單](Docs/STREET_SOCIAL_FUNCTIONAL_CHECKLIST.md)、[街區語音對話](Docs/STREET_SOCIAL_VOICED_CONVERSATION.md)。
- [人物編輯 MCP 使用說明](Docs/CHARACTER_EDITOR_MCP_USAGE.md)、[人物編輯 MCP 計畫](Docs/CHARACTER_EDITOR_MCP_PLAN.md)、[白色油漆水槍](Docs/PAINT_SPRAY396.md)、[Tripo 頭髮 APNG](Docs/TRIPO_HAIR_APNG.md)、[Minimalist 無陰影角色](Docs/CHARACTER_MINIMALIST_NO_SHADOW.md)。
- `Docs/` 目前有 300 多份專項文件（含 `STREET_SOCIAL_*`、`CROWD_*`、`INTERACTION_*`、`PAINT_*` 系列）；多數是單一 Stage 的計畫或驗收紀錄，閱讀前請先看檔案中的日期與驗收範圍。

`Docs/ROADMAP.md`、`Docs/PHASE1_PLAN.md` 與 `GPUSkin.md` 含早期計畫及歷史狀態，例如「尚未依卡片組全身」或「滑桿未做」已落後於目前實作。專項文件的缺口列表也可能描述當輪狀態，閱讀時請參照後續章節與最新驗收紀錄。

