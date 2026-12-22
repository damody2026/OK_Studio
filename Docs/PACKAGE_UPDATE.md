# 完整包與更新包（2026-12-18 起每版兩包）

使用者的要求：「之後更新版本時分 2 個版本，一包針對跟上次 diff 不同的部份發包，不用完整下載，另一包是完整發佈」。

- **完整包** `Full-<tag>.zip`：照舊用 `Tools/package_studio_release.lua --zip` 打。包裡多一個 `MANIFEST.json`（每個檔的路徑、大小、SHA-256），本機另留一份在 `Saved/StudioRelease/manifests/<tag>.json`。
- **更新包** `Update-<舊 tag>-to-<新 tag>.zip`：`Tools/package_update.lua` 拿舊包清單與新包資料夾比出來。

## 打包端

```powershell
# 舊包的清單：從舊包的 zip 解壓出來的資料夾做（使用者正在用的那份資料夾會變，不能拿來比）
.\Tools\ok-update\target\release\ok-update.exe manifest <解壓出來的舊包> --list all --package Full-20261217g --out Saved\StudioRelease\manifests\Full-20261217g.json
# 新包的清單、MANIFEST.json 放進新包與它的 zip、更新包與它的 zip
.\Tools\lua\lua.exe Tools\package_update.lua --new <新完整包資料夾> --tag Full-<新 tag> --old Saved\StudioRelease\manifests\Full-20261217g.json --zip
```

- 比的是清單，不是資料夾：內容一樣、只是換了路徑的檔（例如改了名字的 stage）在使用者那邊就地複製，不放進更新包。
- stage 在包裡固定叫 `Studio.stage`（`package_studio_release.lua` 傳 `--stage-as Studio.stage`），每版同一個路徑，更新只換變了的檔。從 g 包（`StudioFull20261217g.stage`）升上來時：清單裡、內容沒變的舊檔先刪掉，**舊 stage 裡剩下的每一個檔都是使用者的**（設定與遊戲目錄、「存成 KKS 卡」寫的 `Saved/EditedCards`、存檔、截圖、OK Studio 場景、改過的檔），逐檔搬到新 stage 的同一個位置：先複製、核對 SHA、再刪原檔，中斷時兩份都在、不會兩份都沒有。新 stage 同一個位置已有不同內容時：在 stage 的 `Saved/` 底下**以使用者的為準**（搬過去生效，出廠那份改名為旁邊的 `<名>.new`，和「使用者改過的設定」同一條規則）；其他位置的不搬，舊資料夾就留著並列出來。正式包本來就不帶 stage 的 `Saved/`（`package_street_social.lua` 列檔時排除，出廠狀態；g 包清單裡 0 個），所以這種衝突正常不會發生；全部搬完才拆舊資料夾，裡面的三個 junction 只拆連結、不進去刪。
- 執行時才產生的快取（`base_*/work/index-cache/*.raw`，gamefs.rs `mapped_index`，來源時間一變就重建，解壓一定會變）不進清單：不送也不刪。

## 使用者端

更新包 zip 裡只有 `_update/`（要換的檔、兩份清單、`UPDATE.json`、`ok-update.exe`）、`UPDATE.cmd` 與 `README-UPDATE.txt`。解壓到 OK Studio 資料夾不會直接蓋掉任何檔；雙擊 `UPDATE.cmd`：

1. 先看版本：`PACKAGE.json` 的內容必須是舊版的（或已經是新版＝之前跑到一半／跑完了）；不是就說明要下載完整包，**什麼都不改**。
2. 讀卡器、OK Studio 或其工具開著（要換的 exe／dll 打不開來寫）就請使用者先關，什麼都不改。
3. 要從舊安裝就地複製的來源，先全部核對 SHA；少了或改過就說明要下載完整包，什麼都不改。
4. 寫入：先寫暫存檔、核對 SHA、再換上。只換「舊清單有、內容還是舊版」或原本沒有的路徑；使用者改過的檔留著，新版內容寫在旁邊的 `<名>.new`。`PACKAGE.json` 最後寫，所以跑到一半的安裝仍讀作舊版，再跑一次會接著做完。
5. 刪除：只刪「舊清單有、新清單沒有、內容仍等於舊版」的檔；路徑上任何一層是 junction 就不刪。
6. 存的人物卡搬到 `MyCards`（2026-12-21 起）：MyCards 之前的讀卡器把「存成 KKS 卡」「另存新檔」寫進 stage 的 `Windows/OpenKoikatsu/Saved/EditedCards`。新版清單裡有 `MyCards/README.txt`（打包的 `--studio` 會放，表示這一版的讀卡器讀 `<根>/MyCards`，F `0ab7b889f`）時，才把新舊 stage 的 `EditedCards/*.png` 搬進 `<根>/MyCards/`；沒有這份標記就不搬，免得升到舊版時卡被藏起來。不覆蓋：同名同內容只刪舊的，同名不同內容改名為 `<名> (2).png`、`(3)`…；先複製、核對 SHA、再刪原檔，每次套用都會跑，所以中斷後重跑會接著搬。測試：`Tools/tests/test_ok_update_mycards.lua`（含沒有標記時不搬；拿掉搬卡那一步時 5 項變紅）。
7. 逐檔核對新版清單的每個檔，印結果；寫一份 `MANIFEST.json`。對不上的檔分兩種：兩版內容相同、這次更新根本沒寫過、而且還讀得成它該有的樣子（文字設定、JSON、PNG）的，是使用者自己改的，列在「保留了你改過的檔」，結束碼 0；不見了、程式檔（exe／dll／pak…）內容不同、空檔、開不成 JSON 或殘缺 PNG 的，列為不見了或損壞，結束碼 1、請他下載完整包。測試：`Tools/tests/test_ok_update_kept.lua`（2026-12-22）。

使用者的收藏、版面、設定、人物卡、存檔、自己放進去的檔都不在清單裡，更新不會碰它們。

## 測試（每次正式發佈前）

g.zip 解壓到測試資料夾 → 放幾樣使用者資料（收藏、改過的設定、自己的卡、stage 的 `Saved`）→ 套更新包 → 和新完整包逐檔 SHA 一致（使用者資料除外）→ 開卡 smoke。反面：版本不符要拒絕且不改任何檔；套到一半中斷後重跑要能完成。工具本身的小型測試（改過的檔、junction、搬 stage、版本不符、中斷重跑、exe 使用中）2026-12-18 在假資料夾全部通過。
