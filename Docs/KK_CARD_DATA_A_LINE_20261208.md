# A 線（`e-cardload`）的讀數與撤回，2026-12-08

KK 卡相容那條線上**資料正確性**那一半（`Tools/ok-extract`）的讀數落點。
協調者的計畫文檔是 `Docs/KK_CARD_COMPAT_PLAN_20261203.md`（它只由協調者寫）；
`Docs/ERROR_LOG.md` 是全專案的帳本，而今天那個 path 上有別線未提交的改動
⇒ 這幾則先留在這裡，等那個 path 乾淨了再搬過去（協調者 2026-12-08 的裁決）。

## 撤回：`_LineColor` 對 `_linecolor` 那一列（協調者與我各讀了一跳，而兩個答案相反）

`3d31856b8` 的提交訊息寫「`_LineColor` 在場時 UE 拿的就是它 ⇒ 那一列是潛伏、分母 0」。**那是錯的。**
三跳讀完（每一跳帶行號）：

1. **我們送出的順序**：`ok_part_material_metadata`（`ffi.rs` 的 `ok_part_material_metadata`）用 `serde_json`
   序列化 `SessionPart::source_material`，而 `MeshMaterial::colors`／`floats` 都帶
   `#[serde(serialize_with="crate::ordered::map")]`，`ordered.rs:9-11` 收進 `BTreeMap` ⇒ **按位元序**。
   `_LineColor` 的 `L`=0x4C < `_linecolor` 的 `l`=0x6C ⇒ **大寫那一筆先出現，小寫那一筆後出現。**
2. **UE 解析那一跳會摺疊，而且後者贏**：`JsonSerializer.cpp AddValueToObject` → `FJsonObject::SetField`
   → `JsonObject.cpp:68-70`（shared-string 儲存）與 `:159-161`（FString 儲存）**兩支都是
   `Values.Add(key,value)`**，而兩支的 key funcs 都不分大小寫（`SharedString.h:100-107` 的 `UEOpEquals`
   用 `ESearchCase::IgnoreCase`、`:132-135` 的 `GetTypeHash` 照字串內容算；`FString::operator==` 同樣不分）；
   `ContainerAllocationPolicies.h:1912` 的 `UE_USE_COMPACT_SET_AS_DEFAULT 0` ⇒ 走
   `SparseSet.h.inl:496-512` 的 `MoveByRelocate(Elements[ExistingIndex].Value, Element.Value)`
   （注解逐字寫「replace the existing element with the new element」）
   ⇒ **後插入的那一筆連鍵帶值取代整個元素。**
   `UE_JSONOBJECT_LEGACY_STRING_KEYS 0`（`Dom/JsonObject.h:45-47`）只決定走哪一支儲存，**兩支政策相同**。
3. **下游救不回來**：`KKRuntimeSharedMaterial.cpp:319-320` 那個明寫 case-sensitive 的 `Values`，
   是靠 `:323-324` **迭代上游那個已經摺疊過的物件**填的 ⇒ 它只會收到其中一個拼法。

⇒ 範圍不是 597（line colour 那一族值不同的對數），是 **1337 對**（全部只差大小寫而值不同的鍵對，
那支 oracle 的分母）；下游結果分兩類：非 KKUTS／KKUSS 的配方走 `:360` 的 exact-first ⇒ 查不到
⇒ **取 uniform 預設**；KKUTS／KKUSS 走那條 `ToLower()` 回退 ⇒ **取小寫那一筆**。
⇒ 三欄狀態（協調者 2026-12-08 的裁決，不留在「未判」）：
**機制＝已讀出（三跳無缺口）／範圍＝1337 對／畫面影響＝未量。**

**而那個錯誤住在同一筆提交的兩個地方，一個對一個錯**：那條 oracle 的 doc 注解自己寫著
「UE parses it into a case-insensitive `TMap` -- so for every such pair the later key by byte order silently
wins」（對），而提交訊息的結論寫成相反的（錯）。⇒ **一筆提交裡的注解與提交訊息的結論要對一次**；
兩者相反時，讀的人會照訊息走，因為那是摘要。那句不成立的行內注解已就地改掉（`26d0359bd`）。

## 那個「免費且決定性」的量測不可做（兩個結構性的理由，各自讀到／量到）

- `OK_MATERIAL_BINDING_AUDIT`（`KKRuntimeSharedMaterial.cpp:395-400`）印的是 `B.Vectors` 裡的鍵
  ⇒ **只印那個配方的 layout 宣告過的**，而且條件帶 `!Outline` ⇒ **描邊那一趟永遠不印**；
  `_LineColor` 真的綁進 cb 的只有描邊程式與 ForgeEmission／ForgeStudio
  ⇒ 對讀卡器的人物卡，那一行**多半根本不出現**，而那是「儀器不在那條路上」的 0。
- 被審計的名字裡，`_ambientshadowG`（`:374`）、`_LightColor0`（`:367`）、`_ShadowColor`（`:377`）
  **在查找之後被覆寫** ⇒ 對這一問是瞎的；剩下由查找決定的只有 `_Color`、`_GlossColor`、`_Color2`、
  `_Color3`，而 oracle `which_audited_colour_key_carries_a_readable_case_only_pair` 在 101 張卡／
  **4064 個材質**上量到這四個的只差大小寫配對**各自是 0**
  （活性：同一支走訪、同一份 map，姊妹 oracle 數到 1928 對）
  ⇒ **挑不出一個「審計看得見而且讀得出差別」的輸入。**

⇒ 教訓（協調者升級的規矩）：指名欄位還不夠，要問那一欄**列舉的是宣告還是查找結果／哪幾個在它之後
被覆寫／這個族群裡有沒有一個它看得見又讀得出差別的輸入**。

## 摺疊本身量到了（`OK_MATERIAL_KEY_FOLD`，對的那一跳）

儀器：`ffi.rs` 多送 `colors_n`／`floats_n`（我們送出的鍵數），
`KKRuntimeSharedMaterial.cpp`（`:324` 之後）在 `OK_MATERIAL_KEY_FOLD` 非空時印
`sent` / `folded` / `lost`。**不依賴任何 layout 宣告那個鍵，也不依賴描邊與否**；
缺了那個欄位印 `?` 而不是 0（一個解析失敗不可以讀成「什麼都沒摺疊」）。

一張卡（`CrowdAPNG/C000.png`，讀卡器 editor `-game`，2026-12-08）：

```
rows=149  unparsed=0        （regex 覆蓋每一行：那個 0 是免費的檢查）
outline0=101 outline1=48    （描邊那一趟也印 ⇒ 審計看不到的那一半這裡看得到）
colors '?'=0 floats '?'=0   （兩個欄位都到了，沒有解析失敗）
colors: lost>0 的綁定 30 個、摺疊掉 42 個鍵
floats: lost>0 的綁定  9 個、摺疊掉  9 個鍵
兩邊都 0 的綁定 110 個      （負面臂：沒有配對的材質讀出 0）
```

逐部件（前幾個）：`o_body_a` colors 16→15、`cf_O_face` 13→12，
而 `cf_O_noseline`／`cf_O_mayuge`／`cf_O_eyeline_kage`／`cf_O_eyeline` 是 0。
**而 floats 那一邊也在摺疊**：`cf_O_namida_S`／`_M`／`_L` 各 39→38
（協調者要求順手印 floats，第一趟就命中）—— **那三筆摺掉的是哪一個 float 鍵還沒讀**
（姊妹 oracle 現在只數 `colors`，要擴到 `floats`）。

⇒ 所以「摺疊」從讀出來的機制升級成**量到的**；還沒量的只有畫面影響。
守門要跨兩跳（兩個拼法都到得了 ＋ 消費者取到對的那一個），等畫面那一半之後設計。
