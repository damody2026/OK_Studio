# 進場後角色未全部裝好前就能交談（A 案）計畫（2026-12-02，未開工）

協調者決定：做 C（被拒時說原因、載入數字會動）。B（總 bank 每幀上傳量 cvar `ok.Crowd.BankUploadMB`，量測後預設 16 MB，上傳約 3 秒 → 0.75 秒，上傳期間沒有卡頓）也做了。`Install()` 本身另有 100–125 ms 的卡頓，與上傳無關。A 案只寫計畫，等真的需要「進場立刻能互動」再排。量測數字在 Docs/STREET_ERRORS.md 2026-12-02 第 17 條。

## 現況（量測，攻略清單第 17 條）

- 街區每個女角先用自己的 private GPU bank 漸進載入、畫出來（`LoadingRender`、`E.LoadingGpuInstalled`，`Status.Visible` 成立）。
- 全部 11 人載完（或失敗）後才合成總 bank（`Composition`，約 746 MB，合成 0.4–0.7 秒），`MakeRoomForAggregate()` 交還 private bank，再分塊上傳，傳完 `Install()` 設 `BankActor` 與 `Installed=true`。
- 所有動作 API（播放 clip、說話、表情、眨眼、接觸、視線；`OKCrowdRuntimeScene.cpp` 約 1480–1580 行那一串）都要求 `State->Installed && BankActor!=INDEX_NONE`，否則回「Runtime character not ready」。
- `OKGetCrowdRuntimeCharacterStatus` 的 `ActionsReady = State->Installed && Visible`，街區交談資格（`OKStreetTalkCandidateEligible`）要它。
- 結果：開場到全部裝好前（冷啟約 20–35 秒，暖快取約 10 秒，加上傳）誰都不能交談。C 案之後畫面會說原因。

## A 案要做的事

1. **每個角色自己的「動作就緒」**：`ActionsReady` 改成每個 entry 自己的狀態——進總 bank 前看 private bank 是否已上 GPU 並可播放（`LoadingGpuInstalled`），進總 bank 後看 `BankActor`。
2. **動作 API 走兩條路**：上列 API 在 `!Installed` 時改寫到該角色的 `LoadingRender`（private bank 的 clip 表、語音嘴型、表情 morph、眨眼、視線）。要確認 private bank 有交談用的 clip（目前漸進載入只保證待機 clip，見 `ClipSources[2]`）；沒有就要在 private bank 先裝交談用的那幾個。
3. **交接點（最關鍵）**：`Install()` 時正在交談的角色，要把 private 那邊的播放狀態（目前 clip、clip 時鐘與過渡、語音播放位置與嘴型、表情權重、眨眼、視線目標、接觸配方）原樣搬到總 bank，不能讓她在交談中跳回待機或嘴巴停住。`MakeRoomForAggregate()` 目前會在上傳前交還 private bank，交談中的角色要延後交還（GPU 記憶體會同時多佔她那一份）。
4. **街區這邊**：`OKStreetTalkCandidateEligible` 不改條件，只是 `ActionsReady` 意義變成「她自己」；`BeginTalk` 的 `action_prep_wait` 分支與 C 案的 `talk_waits_on_actions` 只剩極短的空窗會出現。
5. **測試**：反面測要證明「載入 n/11 時第一次按 E 就開」；交接測在交談中觸發 `Install()`（可用 `ok.Crowd.BankUploadMB 1` 拉長上傳），比對交接前後 clip／語音／表情不中斷。

## 風險

- `OKCrowdRuntimeScene` 是 C／E／F 三組共用（百人房間、街區、1 對 1、OK Studio 都用），任何一組連結或行為壞掉都是重大 bug；改動要三組的目標都建過並實跑。
- render thread 與 game thread 兩份播放狀態並存，交接時序錯就是閃爍、T-pose 或當機。
- 交談中延後交還 private bank，記憶體峰值上升；低記憶體模式（`OKRuntimeLowMemory`）要另外確認。
- 工作量估計：大（渲染層兩條動作路徑＋交接）。C＋B 之後剩下的是「要等一下，而且畫面說了要等」，不是「壞了」，所以暫不排。
