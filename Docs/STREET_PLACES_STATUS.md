# 街區景點盤點與現狀（2026-11-28）

協調者 2026-11-28 改方向：停下女主互動的試玩與 debug（R17 封存），不用 DeepSeek，把所有景點做到能正確互動。這份是起點：先盤一遍 `city_places.json` 的 113 個地點，再一批一批補。

## 怎麼盤的

- **靜態**：讀 `city_places.json`（地點、樓層、錨點）、`rules/activities.toml`（哪個活動在哪個地點／錨點）、`ok-rules` 的 `shop.rs`／`activities.rs`／`catalog`（菜單、打工）、C++ 各地點的特殊處理，判斷每個地點能做什麼、哪些錨點沒有任何活動在用。
- **實機**（conq1128y，9/6 14:20 起，沒有 AI 模型、沒存檔）：Lua 腳本對每個地點 `game_warp place=<id>`（傳送到門口），記下遊戲判定他在哪個地點（`here`）和畫面上這個地點多出來的按鈕（男主單獨、沒有女主在旁）。腳本在 scratchpad，不進版控。
- 單獨時多數地點沒有按鈕是正常的：大部分活動要和女主一起從「[+] 共同活動／設施」發起。表裡「單獨時可按」只看地點本身加的東西（菜單、打工、讀書、訂位、公司）。

## 結果摘要

| 狀態 | 數量 | 意思 |
|---|---:|---|
| OK | 69 | 主要用途有活動或功能（菜單、打工、櫃台），實機沒看到問題 |
| BUG | 15 | 有東西是錯的：顯示別的地點的菜單，或傳送到門口時判定不在這個地點 |
| PARTIAL | 22 | 主要用途沒做（只有通用的坐著聊天／合照），例如銀行不能辦事、服飾店不能買 |
| PARTIAL＋BUG | 7 | 兩者都有 |

沒有完全空的地點（每個都至少有一個活動），也沒有活動指到不存在的地點。

### 最嚴重的一類：按鈕說謊（顯示別的地方的菜單）

`ShopPlaceHere`（`Source/OpenKoikatsu/OKStreetSocialEconomy.inl:65`）在重疊的地點裡取「第一個有菜單的包含地點」，自己沒有菜單的店就拿到外面那棟的菜單：

- 派出所、美甲店、溜冰場 →「中央公園 看菜單」（賣魚飼料）
- 美術教室、社團教室 →「學生餐廳 看菜單」
- 拉麵店、珠寶店、眼鏡行、手機店、遊戲中心、觀景台 →「大學城百貨 看菜單」：後來確認這些就是百貨該層的櫃位（9F 美食街的豚骨拉麵、7F 的手機、10F 高空咖啡館），菜單內容是對的，只有按鈕標的是百貨的名字。

**第一批已修（2c2457ddb、63f7e0a20）**：菜單只認他所在的最小地點自己的，沒有就不顯示，不往外找。百貨的櫃位改帶自己的品項（拉麵店：豚骨、醬油拉麵、煎餃、烏龍茶；手機行：iPhone 4、HTC；珠寶：項鍊、手錶；展望台：景觀餐廳六項）。眼鏡行、遊戲中心暫時沒有菜單，第 ③ 批補。實機逐點確認過。

**第二批已修（796882dc7、76875f563、e00823c35）**：
- 門口判定：門（抵達點）本來就在房間外 0.2–12 m。`PlaceHere` 改成依「小的地點先」，在房間裡或站在自己門口 2.5 m 內都算；門和別的地點同一點的（三個廁所、舊校舍、滑水道，門就是外面那棟的大門）仍算外面那棟，走進去才算裡面那間。實機 113 個門口：108 個判定為自己、沒有空的，走進公園旁廁所與滑水道判定正確。打烊請離開仍只看房間。
- 打烊提示：離開那個地點就清掉（實機：銀行→公園，訊息變空）。
- 地點名稱：三種語言 113/113，不帶內部代號。

**第三批（5152fe381、27edda192）**：四間服飾店、眼鏡行、超市、婚紗禮服店有自己的菜單與營業時間；遊戲中心不當商店，和她一起玩夾娃娃、賽車／音樂遊戲、拍大頭貼按次收費（¥6／¥6／¥15）。實機確認過：
- 買了扣錢、進背包，同一件再買一次，錢包與背包件數再變一次（太陽眼鏡 2593→2434→2275、背包 1→2）。
- 錢不夠：手機店 ¥4,650 的 iPhone 顯示「錢不夠。」，錢與背包不變。
- 打烊：超市 23:03 被請離開，菜單按鈕消失。

**第三批還缺的（只做到「買得到、扣錢、進清單」）**：
- 服飾店的衣服照百貨規則，要帶她來、和她說話時幫她挑；這要對話（用到 AI），這輪沒實測。他自己一個人買不了衣服。
- 眼鏡行的眼鏡、隱形眼鏡、清潔組，超市的洗衣液、衛生紙：只進他的背包，沒有用途（不能戴，也沒有洗衣、補貨之類的機制）。
- 婚紗禮服店的頭紗、捧花、手套是禮品，能送人（走既有送禮流程），不能穿戴。
- 遊戲中心按次收費要和她一起玩才會觸發；發起活動要對話，這輪只有單元測試。一個人去遊戲中心沒有可玩的。

**營業時間（8767f8240）**：銀行、郵局、區公所、診所、牙醫、電影院、KTV、貓咪咖啡、保齡球補上營業時間與公休日；實機在銀行 16:39 被請離開。

### 其他實機看到的

- 傳送到門口時判定不在地點內（`here` 空）：遊樂園、禮堂、教堂、花田、民宿、北邊廁所、車站。要確認走進去後會不會判定到（門的位置可能在範圍外一點）。
- 傳送後落在別的地點：post→civic、school→campus_t1、waterpark→beach、三個廁所→所在的建築。前兩個可能是本來就在同一棟裡（郵局在市民中心、舊校舍併入教學樓），要確認。
- 打烊時的提示「現在沒有營業，店員請你離開」會留在畫面上，換地點後還在（早餐店那句一路帶到別處）。

### 靜態看到的（還沒實機）

- `places.toml` 沒有 `civic` 的規範（室內五層、有管理員，卻按街上處理）；四個廁所按「公共、可以吃東西」處理。
- 會館／民宿房間可能拿到飯店的菜單：`OKStreetFacilityActivity` 依設施編號只取第一個活動（`OKStreetSocialPlaces.h:297-300`），要進去看一次。
- 不在 catalog 的地點永遠營業：電影院、KTV、銀行、郵局、診所、貓咪咖啡、保齡球半夜也開。
- 簡體介面有 69 個地點名稱沒有簡體翻譯，會顯示繁體加內部代號（例如「銀行（CV-0202）」「拉麵店（M1-0901）」）。

## 修的順序（每批幾個，改完實機進去按一次）

1. **說謊的菜單**：`ShopPlaceHere` 以他真正所在、最小的那個地點為準；那裡沒有菜單就不顯示「看菜單」，不拿外面那棟的。拉麵店另外補自己的菜單（拉麵、煎餃等），讓「一起吃拉麵」不再免費。
2. **判定與名稱**：門口判定不到的七個地點、傳送落在別處的幾個（確認是設計或修）；打烊提示換地點後清掉；簡體地點名。
3. **服飾店四間、婚紗、珠寶、眼鏡、手機店、超市**：補菜單與營業時間（買得到東西）。
4. **公共服務**：銀行櫃台／ATM、郵局、區公所、派出所、診所、牙醫、車站，至少有一件能辦的事，並補營業時間。
5. **娛樂設施**：保齡球、打擊場、溜冰、滑水道、水上摩托、腳踏車行、採果，讓主要設施真的能玩（收費、時間、結束時的提示）。
6. **規範**：`civic` 與廁所的 `places.toml` 規範。

## 全部地點

| id | 名稱 | 傳送後所在 | 單獨時可按（地點加的） | 狀態 | 缺什麼／問題 |
|---|---|---|---|---|---|
| amusement | 遊樂園 | （空） | — | BUG | 傳送到門口時不在地點內（here 空） |
| aquarium | 海洋水族館（CV 3F 大水槽展廳、水母展廳） | aquarium | 海洋水族馆 看菜单／应征售票、导览（时薪 ¥21） | OK |  |
| arcade | 遊戲中心（M1-0806、M1-0807） | arcade | 大学城百货 看菜单 | BUG | 顯示「大學城百貨 看菜單」（不是這裡的） |
| art_room | 美術教室（SC-0401 美術社畫室） | art_room | 学生餐厅 看菜单 | BUG | 顯示「學生餐廳 看菜單」（不是這裡的） |
| auditorium | 大學禮堂 | （空） | — | BUG | 傳送到門口時不在地點內 |
| bank | 銀行（CV-0202） | bank | — | PARTIAL | 櫃台、ATM 錨點沒用到（銀行操作在手機 app） |
| batting | 打擊練習場 | batting | — | PARTIAL | 打擊籠只當合照錨點 |
| bbq | 烤肉露營區 | bbq | 烤肉露營區 看菜单 | OK |  |
| beach | 海水浴場 | beach | — | OK |  |
| beach_house | 海之家 | beach_house | 海之家 看菜单 | OK |  |
| bike_shop | 單車行（S35 城市單車） | bike_shop | — | PARTIAL | 不能租協力車 |
| boat | 天鵝船碼頭（公園湖） | boat | — | OK |  |
| bookstore | 街角書局 | bookstore | 书局 看菜单／应征店员（时薪 ¥20） | OK（試玩驗過） |  |
| bowling | 保齡球與撞球（S79 改建） | bowling | — | PARTIAL | 球道只當合照錨點 |
| boys_dorm | 男生宿舍B | boys_dorm | 校外男生宿舍 看菜单／读书 | OK |  |
| breakfast | 早餐店（S87 改建） | breakfast | 在这里订位（两小时后） | OK |  |
| bridal | 婚紗禮服店（S75 改建） | bridal | — | PARTIAL | 無菜單，試衣間錨點沒用到 |
| cafe | 咖啡書屋 | cafe | 咖啡厅 看菜单／应征咖啡师（时薪 ¥21）／应征外场（时薪 ¥21）／读书／在这里订位（两小时后） | OK（試玩驗過） |  |
| cafeteria | 學生餐廳 | cafeteria | 学生餐厅 看菜单／应征学餐工读（时薪 ¥20）／在这里订位（两小时后） | OK（試玩驗過） |  |
| campus_ad | 學校行政中心 | campus_ad | 读书 | OK |  |
| campus_e1 | 工程一館 | campus_e1 | 读书 | OK |  |
| campus_ee | 電資館 | campus_ee | 读书 | OK |  |
| campus_gate | 校門 | campus_gate | 读书 | OK |  |
| campus_ib | 國際大樓 | campus_ib | 读书 | OK |  |
| campus_ma | 管理大樓 | campus_ma | 读书 | OK |  |
| campus_rb | 綜合研究大樓 | campus_rb | 读书 | OK |  |
| campus_sports | 運動健康館 | campus_sports | 读书 | OK（試玩驗過） |  |
| campus_t1 | 第一教學大樓 | campus_t1 | 读书 | OK |  |
| campus_t2 | 第二教學大樓 | campus_t2 | 读书 | OK |  |
| campus_t4 | 第四教學大樓 | campus_t4 | 读书 | OK |  |
| cat_cafe | 貓咪咖啡（S67 改建） | cat_cafe | — | PARTIAL | 無菜單、無營業時間，cats 錨點沒用到 |
| church | 教堂 | （空） | — | BUG | 傳送到門口時不在地點內 |
| cinema | 電影院（CV-0402 電影放映室） | cinema | — | OK |  |
| civic | 市民文化與生活中心 | civic | — | PARTIAL | 只有候位；places.toml 沒有規範（按街上處理） |
| clinic_beauty | 醫美診所（S82 改建） | clinic_beauty | 医美诊所 看菜单 | OK |  |
| clinic_general | 家醫科診所與藥局（CV-0103、CV-0105） | clinic_general | — | PARTIAL | 只能陪她候診 |
| clinic_gyn | 婦科小診所（CV 1F 社區診所） | clinic_gyn | 妇科诊所 看菜单 | OK |  |
| clothing | 服飾店（M1 2F 女裝、3F 男裝） | clothing | 服飾店（M1 2F 女裝、3F 男裝） 看菜单 | OK |  |
| clothing_s10 | S10 服飾店 | clothing_s10 | — | PARTIAL | 無菜單、無營業時間，只能對鏡合照 |
| clothing_s30 | S30 服飾店 | clothing_s30 | — | PARTIAL | 無菜單、無營業時間，只能對鏡合照 |
| clothing_s46 | S46 服飾店 | clothing_s46 | — | PARTIAL | 無菜單、無營業時間，只能對鏡合照 |
| clothing_s94 | S94 服飾店 | clothing_s94 | — | PARTIAL | 無菜單、無營業時間，只能對鏡合照 |
| club_room | 社團教室（SC 2–3F） | club_room | 学生餐厅 看菜单 | BUG | 顯示「學生餐廳 看菜單」（不是這裡的） |
| conveni | 便利商店 | conveni | 便利店 看菜单／应征店员（时薪 ¥20） | OK |  |
| craft | 手作教室（S55 改建） | craft | — | OK |  |
| crepe | 可麗餅店（S69 改建） | crepe | 可麗餅店（S69 改建） 看菜单 | OK |  |
| dentist | 牙醫診所（CV-0102） | dentist | — | PARTIAL | 只能陪她候診 |
| department | 大學城百貨 | department | 大学城百货 看菜单／应征化妆品专柜（时薪 ¥22）／应征女装店员（时薪 ¥21）／应征男装店员（时薪 ¥21）／应征鞋包店员（时薪 ¥21）／应征家居店员（时薪 ¥20）／应征书店店员（时薪 ¥20）／应征电器店员（时薪 ¥22）／应征玩具店员（时薪 ¥20）／应征美食街店员（时薪 ¥20）／应征景观餐厅服务生（时薪 ¥23）／公司 | OK（試玩驗過） |  |
| district_office | 區公所（S13 改建） | district_office | — | PARTIAL | 只有候位，沒有可辦的事（結婚登記等） |
| drinkshop | 手搖飲店 | drinkshop | 饮料店 看菜单／应征店员（时薪 ¥20） | OK（試玩驗過） |  |
| fastfood | 速食店（S41 改建） | fastfood | 速食店（S41 改建） 看菜单 | OK |  |
| festival | 夏日祭典（公園廣場） | festival | 夏日祭典（公園廣場） 看菜单 | OK |  |
| fishing | 釣魚台（湖上平台） | fishing | — | OK |  |
| flower_field | 花海（西側草坪） | （空） | — | BUG | 傳送到門口時不在地點內 |
| fortune | 占卜屋（S50 改建） | fortune | — | OK |  |
| fruitshop | 水果店 | fruitshop | 水果店 看菜单／应征店员（时薪 ¥20） | OK |  |
| girls_dorm | 女生宿舍A | girls_dorm | 校外女生宿舍 看菜单／读书 | OK（試玩驗過） |  |
| gym | 健身房（SP 重量訓練、有氧、瑜伽、飛輪） | gym | — | PARTIAL | 器材錨點沒用到 |
| gym_hall | 體育館（SP 籃球、排球、桌球館） | gym_hall | — | PARTIAL | 球場錨點只給 H 用 |
| gym_storage | 體育倉庫 | gym_storage | — | OK |  |
| hill | 小山觀景點 | hill | — | OK |  |
| hotel | 星澄豪華溫泉飯店 | hotel | 温泉SPA酒店 看菜单／应征前台（时薪 ¥23）／应征酒吧服务生（时薪 ¥26）／应征SPA 助理（时薪 ¥26）／在这里订位（两小时后）／公司 | OK |  |
| infirmary | 保健室（T1-0105 改） | infirmary | — | OK |  |
| izakaya | 居酒屋（S52 改建） | izakaya | — | OK |  |
| jetski | 水上摩托車出租 | jetski | — | PARTIAL | 只能合照 |
| jewelry | 珠寶飾品（M1-0105、M1-0408） | jewelry | 大学城百货 看菜单 | PARTIAL＋BUG | 無自己的菜單，顯示百貨的菜單 |
| karaoke | KTV（S48 唱片小室） | karaoke | — | OK |  |
| lecture | 第二教學大樓 英文寫作教室 | lecture | 读书 | OK |  |
| library | 借還書服務大廳 | library | 应征图书馆工读（时薪 ¥20）／读书 | OK（試玩驗過） |  |
| lingerie | 內衣店（M1-0206） | lingerie | 內衣店（M1-0206） 看菜单 | OK |  |
| livehouse | Live House（S96 回聲音樂店） | livehouse | — | OK |  |
| lodge | 泳池套房（星澄汽車旅館 203 Swimming Pool Suite1） | lodge | 会馆 看菜单／应征会馆前台（时薪 ¥21）／公司 | OK（試玩驗過） |  |
| lottery | 星運彩券行 | lottery | 应征彩券行店员（时薪 ¥20） | OK |  |
| manga_cafe | 漫畫網咖（S73 改建） | manga_cafe | — | OK |  |
| minshuku | 日式民宿 | （空） | — | BUG | 傳送到門口時不在地點內 |
| museum | 美術館與城市歷史館（CV-0403、CV-0404） | museum | — | OK |  |
| nail | 美甲店（S59 改建） | nail | 中央公园 看菜单 | BUG | 顯示「中央公園 看菜單」（不是這裡的） |
| nursery | 親子館（S91 改建） | nursery | — | OK |  |
| observation | 展望台（M1-1006 高空咖啡館） | observation | 大学城百货 看菜单 | BUG | 顯示「大學城百貨 看菜單」（不是這裡的） |
| onsen | 溫泉會館 | onsen | 露天温泉 看菜单／应征温泉前台（时薪 ¥20） | OK |  |
| optician | 眼鏡行（M1-0407） | optician | 大学城百货 看菜单 | PARTIAL＋BUG | 無自己的菜單，顯示百貨的菜單 |
| orchard | 採果農園 | orchard | — | PARTIAL | 不能採果，吃東西免費 |
| park | 中央公園 | park | 中央公园 看菜单 | OK（試玩驗過） |  |
| petshop | 寵物用品店 | petshop | 宠物店 看菜单／应征店员（时薪 ¥20） | OK |  |
| phone_shop | 手機行（M1-0701） | phone_shop | 大学城百货 看菜单 | PARTIAL＋BUG | 不能買手機／辦門號，顯示百貨的菜單 |
| photo_studio | 寫真館（S34 底片相館） | photo_studio | 楼梯：下楼到 0F | OK |  |
| planetarium | 天文館（CV-0401 小劇場改） | planetarium | — | OK |  |
| playground | 遊樂場 | playground | — | OK |  |
| police | 派出所（S66 改建） | police | 中央公园 看菜单 | PARTIAL＋BUG | 只有候位，顯示中央公園的菜單 |
| pool | 室內游泳池（SP 50 公尺泳池館） | pool | — | OK |  |
| post | 郵局（CV-0201） | civic | — | PARTIAL | 只有候位；傳送落在 civic |
| ramen | 拉麵店（M1-0901） | ramen | 大学城百货 看菜单 | PARTIAL＋BUG（試玩驗過） | 無自己的菜單（catalog 沒有拉麵品項），進店顯示百貨的菜單 |
| realty | 租屋仲介（S22 改建） | realty | — | PARTIAL | 只有等候座位，沒有可辦的事 |
| restaurant | 家庭餐館 | restaurant | 餐厅 看菜单／应征外场（时薪 ¥21）／应征内场助手（时薪 ¥21）／在这里订位（两小时后） | OK（試玩驗過） |  |
| restroom_campus | 學生中心 1F 廁所 | cafeteria | 学生餐厅 看菜单／应征学餐工读（时薪 ¥20）／在这里订位（两小时后） | BUG | 落在 cafeteria |
| restroom_north | 研究生宿舍C 1F 廁所 | （空） | — | BUG | 傳送到門口時不在地點內 |
| restroom_park | 市民文化與生活中心 1F 廁所 | civic | — | BUG | 落在 civic |
| restroom_resort | 星澄豪華溫泉飯店 1F 廁所 | hotel | 温泉SPA酒店 看菜单／应征前台（时薪 ¥23）／应征酒吧服务生（时薪 ¥26）／应征SPA 助理（时薪 ¥26）／在这里订位（两小时后）／公司 | BUG | 落在 hotel |
| rooftop | 屋頂 | rooftop | — | OK |  |
| salon | S31 造型髮廊 | salon | 美发店 看菜单 | OK |  |
| school | 第一教學大樓 國文教室 | campus_t1 | 读书 | BUG | 傳送落在 campus_t1 |
| shrine | 小神社 | shrine | 神社 看菜单 | OK |  |
| skating | 溜冰場（公園廣場） | skating | 中央公园 看菜单 | PARTIAL＋BUG | 不能溜冰／租鞋，顯示中央公園的菜單 |
| snack | 烘焙甜點店 | snack | 点心店 看菜单／应征店员（时薪 ¥20）／在这里订位（两小时后） | OK（試玩驗過） |  |
| station | 交通站 | （空） | — | PARTIAL＋BUG | 只有候車，售票錨點沒用到；傳送到門口時不在地點內 |
| supermarket | 超市（S72 改建） | supermarket | — | PARTIAL | 無菜單（cart、checkout 沒用到），宿舍也不能做飯 |
| sushi | 迴轉壽司（S70 改建） | sushi | 迴轉壽司（S70 改建） 看菜单 | OK |  |
| swimwear | 泳裝店（S58 改建） | swimwear | 泳裝店（S58 改建） 看菜单 | OK |  |
| waterpark | 滑水道 | beach | — | PARTIAL | 滑水道只能合照；傳送落在 beach |
| xmas_tree | 聖誕樹廣場（校門） | xmas_tree | — | OK |  |
| yakiniku | 燒肉店（S88 改建） | yakiniku | 燒肉店（S88 改建） 看菜单 | OK |  |
| yukata | 浴衣租借（S76 改建） | yukata | 浴衣租借（S76 改建） 看菜单 | OK |  |
| zoo | 小型動物園 | zoo | — | OK |  |
