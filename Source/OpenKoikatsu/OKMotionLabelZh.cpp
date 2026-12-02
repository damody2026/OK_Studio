#include "OKMotionLabelZh.h"
#include "OKMotionCatalogue.h"
#include "OKReaderText.h"
#if WITH_DEV_AUTOMATION_TESTS
#include "Misc/AutomationTest.h"
#endif

namespace
{
	// `Zh` is the Traditional reading, `Cn` the Simplified one. The same word is often written differently
	// (後入／后入) and sometimes IS a different word (桌球／乒乓球, 烏克麗麗／尤克里里), so a Simplified reader
	// must not be shown the Traditional column -- that was the bug this table's third column fixes (2026-12-01).
	struct FPhrase { const TCHAR* Ja; const TCHAR* Zh; const TCHAR* Cn; int32 JaLen; };

	// Longest Japanese phrase first. Display only; combo values stay Japanese.
	const FPhrase GPhrases[] =
	{
		{TEXT("エアーマットで寝ころぶ2 action"), TEXT("躺在氣墊上2 動作"), TEXT("躺在气垫上2 动作"), 19},
		{TEXT("エアーマットで寝ころぶ2 loop"), TEXT("躺在氣墊上2 循環"), TEXT("躺在气垫上2 循环"), 17},
		{TEXT("ビーチチェアで飲み物を飲む待機"), TEXT("在沙灘椅上喝飲料等待"), TEXT("在沙滩椅上喝饮料等待"), 15},
		{TEXT("貝殻の音を聴く 姿勢を変える1"), TEXT("聽貝殼 改變姿勢1"), TEXT("听贝壳 改变姿势1"), 15},
		{TEXT("貝殻の音を聴く 姿勢を変える2"), TEXT("聽貝殼 改變姿勢2"), TEXT("听贝壳 改变姿势2"), 15},
		{TEXT("女 ちんぐり玉舐め＆フェラA"), TEXT("女 抬腿舔睪丸＋口交A"), TEXT("女 抬腿舔睾丸＋口交A"), 14},
		{TEXT("女 ちんぐり玉舐め＆フェラB"), TEXT("女 抬腿舔睪丸＋口交B"), TEXT("女 抬腿舔睾丸＋口交B"), 14},
		{TEXT("ビーチチェアで飲み物を飲む"), TEXT("在沙灘椅上喝飲料"), TEXT("在沙滩椅上喝饮料"), 13},
		{TEXT("男 ちんぐり玉舐め＆フェラ"), TEXT("男 抬腿舔睪丸＋口交"), TEXT("男 抬腿舔睾丸＋口交"), 13},
		{TEXT("腕引っ張り椅子バックアナル"), TEXT("拉手臂椅子後入肛交"), TEXT("拉手臂椅子后入肛交"), 13},
		{TEXT("貝殻の音を聴く 貝殻をみる"), TEXT("聽貝殼 看貝殼"), TEXT("听贝壳 看贝壳"), 13},
		{TEXT("エアーマットで寝ころぶ1"), TEXT("躺在氣墊上1"), TEXT("躺在气垫上1"), 12},
		{TEXT("エアーマットで寝ころぶ2"), TEXT("躺在氣墊上2"), TEXT("躺在气垫上2"), 12},
		{TEXT("テニス ラケット持ち待機"), TEXT("網球 握拍等待"), TEXT("网球 握拍等待"), 12},
		{TEXT("リップクリームを塗る待機"), TEXT("塗唇膏等待"), TEXT("涂唇膏等待"), 12},
		{TEXT("手を触れられ恥ずかしがる"), TEXT("手被摸而害羞"), TEXT("手被摸而害羞"), 12},
		{TEXT("空を見る1 姿勢を変える"), TEXT("看天空1 改變姿勢"), TEXT("看天空1 改变姿势"), 12},
		{TEXT("立ち先キス＋竿キス手コキ"), TEXT("站立親前端＋親柱身手交"), TEXT("站立亲前端＋亲柱身手交"), 12},
		{TEXT("粘土形整えてる loop"), TEXT("整理黏土形狀 循環"), TEXT("整理黏土形状 循环"), 12},
		{TEXT("腕引っ張り机バックアナル"), TEXT("拉手臂桌上後入肛交"), TEXT("拉手臂桌上后入肛交"), 12},
		{TEXT("サーフボードでぷかぷか"), TEXT("趴在衝浪板上漂"), TEXT("趴在冲浪板上漂"), 11},
		{TEXT("バスケ ボール持ち待機"), TEXT("籃球 持球等待"), TEXT("篮球 持球等待"), 11},
		{TEXT("女 背面騎乗位手マンA"), TEXT("女 背面騎乘位手淫A"), TEXT("女 背面骑乘位手淫A"), 11},
		{TEXT("女 背面騎乗位手マンB"), TEXT("女 背面騎乘位手淫B"), TEXT("女 背面骑乘位手淫B"), 11},
		{TEXT("手を触れられ嫌がられる"), TEXT("手被摸而討厭"), TEXT("手被摸而讨厌"), 11},
		{TEXT("片足上げ壁バックアナル"), TEXT("抬單腳靠牆後入肛交"), TEXT("抬单脚靠墙后入肛交"), 11},
		{TEXT("砂いじり action"), TEXT("玩沙 動作"), TEXT("玩沙 动作"), 11},
		{TEXT("粘土形整えてる out"), TEXT("整理黏土形狀 離開"), TEXT("整理黏土形状 离开"), 11},
		{TEXT("胸を見られ恥ずかしがる"), TEXT("胸部被看而害羞"), TEXT("胸部被看而害羞"), 11},
		{TEXT("腕引っ張り後背位アナル"), TEXT("拉手臂後背位肛交"), TEXT("拉手臂后背位肛交"), 11},
		{TEXT("シャチの浮き輪に乗る"), TEXT("坐殺人鯨泳圈"), TEXT("坐杀人鲸泳圈"), 10},
		{TEXT("スイカ割り 探す人1"), TEXT("砸西瓜 找的人1"), TEXT("砸西瓜 找的人1"), 10},
		{TEXT("スイカ割り 探す人2"), TEXT("砸西瓜 找的人2"), TEXT("砸西瓜 找的人2"), 10},
		{TEXT("ビーチチェアで寝る1"), TEXT("在沙灘椅上睡1"), TEXT("在沙滩椅上睡1"), 10},
		{TEXT("ビーチチェアで寝る2"), TEXT("在沙灘椅上睡2"), TEXT("在沙滩椅上睡2"), 10},
		{TEXT("ビーチチェアで寝る3"), TEXT("在沙灘椅上睡3"), TEXT("在沙滩椅上睡3"), 10},
		{TEXT("リップクリームを塗る"), TEXT("塗唇膏"), TEXT("涂唇膏"), 10},
		{TEXT("女 ペンライトを振る"), TEXT("女 揮螢光棒"), TEXT("女 挥荧光棒"), 10},
		{TEXT("女 背面座位クンニA"), TEXT("女 背面坐位舔陰A"), TEXT("女 背面坐位舔阴A"), 10},
		{TEXT("女 背面座位クンニB"), TEXT("女 背面坐位舔陰B"), TEXT("女 背面坐位舔阴B"), 10},
		{TEXT("女 足コキ＆手コキA"), TEXT("女 足交＋手交A"), TEXT("女 足交＋手交A"), 10},
		{TEXT("女 足コキ＆手コキB"), TEXT("女 足交＋手交B"), TEXT("女 足交＋手交B"), 10},
		{TEXT("椅子ノーハンド先舐め"), TEXT("椅子不用手舔前端"), TEXT("椅子不用手舔前端"), 10},
		{TEXT("椅子乳首舐めパイズリ"), TEXT("椅子舔乳頭乳交"), TEXT("椅子舔乳头乳交"), 10},
		{TEXT("椅子腕はさみパイズリ"), TEXT("椅子夾臂乳交"), TEXT("椅子夹臂乳交"), 10},
		{TEXT("男 バック＆フェラA"), TEXT("男 後入＋口交A"), TEXT("男 后入＋口交A"), 10},
		{TEXT("男 バック＆フェラB"), TEXT("男 後入＋口交B"), TEXT("男 后入＋口交B"), 10},
		{TEXT("男 フェラ＆手コキA"), TEXT("男 口交＋手交A"), TEXT("男 口交＋手交A"), 10},
		{TEXT("男 フェラ＆手コキB"), TEXT("男 口交＋手交B"), TEXT("男 口交＋手交B"), 10},
		{TEXT("男 ペンライトを振る"), TEXT("男 揮螢光棒"), TEXT("男 挥荧光棒"), 10},
		{TEXT("男 背面騎乗位手マン"), TEXT("男 背面騎乘位手淫"), TEXT("男 背面骑乘位手淫"), 10},
		{TEXT("男 胸揉まれ手コキA"), TEXT("男 被揉胸手交A"), TEXT("男 被揉胸手交A"), 10},
		{TEXT("男 胸揉まれ手コキB"), TEXT("男 被揉胸手交B"), TEXT("男 被揉胸手交B"), 10},
		{TEXT("空を見る2 loop"), TEXT("看天空2 循環"), TEXT("看天空2 循环"), 10},
		{TEXT("立ちノーハンドフェラ"), TEXT("站立不用手口交"), TEXT("站立不用手口交"), 10},
		{TEXT("立ち乳首いじり手コキ"), TEXT("站立玩弄乳頭手交"), TEXT("站立玩弄乳头手交"), 10},
		{TEXT("立ち腕はさみパイズリ"), TEXT("站立夾臂乳交"), TEXT("站立夹臂乳交"), 10},
		{TEXT("粘土形整えてる in"), TEXT("整理黏土形狀 進入"), TEXT("整理黏土形状 进入"), 10},
		{TEXT("腕引っ張り椅子バック"), TEXT("拉手臂椅子後入"), TEXT("拉手臂椅子后入"), 10},
		{TEXT("頬を触られ嫌がられる"), TEXT("臉頰被摸而討厭"), TEXT("脸颊被摸而讨厌"), 10},
		{TEXT("ちんぐり返しフェラ"), TEXT("抬腿朝天口交"), TEXT("抬腿朝天口交"), 9},
		{TEXT("シャドーボクシング"), TEXT("空擊練習"), TEXT("空击练习"), 9},
		{TEXT("ソファーでまったり"), TEXT("在沙發上放鬆"), TEXT("在沙发上放松"), 9},
		{TEXT("ゾンビ這いつくばり"), TEXT("殭屍爬行"), TEXT("僵尸爬行"), 9},
		{TEXT("バナナボート後背位"), TEXT("香蕉船後背位"), TEXT("香蕉船后背位"), 9},
		{TEXT("バナナボート騎乗位"), TEXT("香蕉船騎乘位"), TEXT("香蕉船骑乘位"), 9},
		{TEXT("フェンス掴まり駅弁"), TEXT("抓柵欄站立抱起"), TEXT("抓栅栏站立抱起"), 9},
		{TEXT("三線の音を合わせる"), TEXT("調三線音"), TEXT("调三线音"), 9},
		{TEXT("壁手つき背面騎乗位"), TEXT("靠牆撐手背面騎乘位"), TEXT("靠墙撑手背面骑乘位"), 9},
		{TEXT("女 バック＆フェラ"), TEXT("女 後入＋口交"), TEXT("女 后入＋口交"), 9},
		{TEXT("女 フェラ＆手コキ"), TEXT("女 口交＋手交"), TEXT("女 口交＋手交"), 9},
		{TEXT("女 座りWフェラA"), TEXT("女 坐姿雙人口交A"), TEXT("女 坐姿双人口交A"), 9},
		{TEXT("女 座りWフェラB"), TEXT("女 坐姿雙人口交B"), TEXT("女 坐姿双人口交B"), 9},
		{TEXT("女 後背位手マンA"), TEXT("女 後背位手淫A"), TEXT("女 后背位手淫A"), 9},
		{TEXT("女 後背位手マンB"), TEXT("女 後背位手淫B"), TEXT("女 后背位手淫B"), 9},
		{TEXT("女 正常位手マンA"), TEXT("女 正常位手淫A"), TEXT("女 正常位手淫A"), 9},
		{TEXT("女 正常位手マンB"), TEXT("女 正常位手淫B"), TEXT("女 正常位手淫B"), 9},
		{TEXT("女 水を掛けられる"), TEXT("女 被潑水"), TEXT("女 被泼水"), 9},
		{TEXT("女 胸揉まれ手コキ"), TEXT("女 被揉胸手交"), TEXT("女 被揉胸手交"), 9},
		{TEXT("女 騎乗位クンニA"), TEXT("女 騎乘位舔陰A"), TEXT("女 骑乘位舔阴A"), 9},
		{TEXT("女 騎乗位クンニB"), TEXT("女 騎乘位舔陰B"), TEXT("女 骑乘位舔阴B"), 9},
		{TEXT("容姿を確認する待機"), TEXT("確認儀容等待"), TEXT("确认仪容等待"), 9},
		{TEXT("床手付き立ちバック"), TEXT("地板撐手站立後入"), TEXT("地板撑手站立后入"), 9},
		{TEXT("椅子またがりフェラ"), TEXT("跨坐椅子口交"), TEXT("跨坐椅子口交"), 9},
		{TEXT("椅子パイズリ+咥え"), TEXT("椅子乳交＋含住"), TEXT("椅子乳交＋含住"), 9},
		{TEXT("椅子パイズリ+舐め"), TEXT("椅子乳交＋舔"), TEXT("椅子乳交＋舔"), 9},
		{TEXT("椅子乳首舐め手コキ"), TEXT("椅子舔乳頭手交"), TEXT("椅子舔乳头手交"), 9},
		{TEXT("椅子先舐め＋竿舐め"), TEXT("椅子舔前端＋舔柱身"), TEXT("椅子舔前端＋舔柱身"), 9},
		{TEXT("男 押さえ正常位A"), TEXT("男 壓制正常位A"), TEXT("男 压制正常位A"), 9},
		{TEXT("男 押さえ正常位B"), TEXT("男 壓制正常位B"), TEXT("男 压制正常位B"), 9},
		{TEXT("男 水を掛けられる"), TEXT("男 被潑水"), TEXT("男 被泼水"), 9},
		{TEXT("男 背面座位クンニ"), TEXT("男 背面坐位舔陰"), TEXT("男 背面坐位舔阴"), 9},
		{TEXT("男 足コキ＆手コキ"), TEXT("男 足交＋手交"), TEXT("男 足交＋手交"), 9},
		{TEXT("砂いじり loop"), TEXT("玩沙 循環"), TEXT("玩沙 循环"), 9},
		{TEXT("空を見る2 out"), TEXT("看天空2 離開"), TEXT("看天空2 离开"), 9},
		{TEXT("立ちパイズリ+咥え"), TEXT("站立乳交＋含住"), TEXT("站立乳交＋含住"), 9},
		{TEXT("立ち乳首舐め手コキ"), TEXT("站立舔乳頭手交"), TEXT("站立舔乳头手交"), 9},
		{TEXT("立ち手コキ玉いじり"), TEXT("站立手交玩弄睪丸"), TEXT("站立手交玩弄睾丸"), 9},
		{TEXT("筆で色乗せる 確認"), TEXT("用筆上色 確認"), TEXT("用笔上色 确认"), 9},
		{TEXT("背面杭打ちピストン"), TEXT("背面打樁抽插"), TEXT("背面打桩抽插"), 9},
		{TEXT("腕引っ張り机バック"), TEXT("拉手臂桌上後入"), TEXT("拉手臂桌上后入"), 9},
		{TEXT("貝殻の音を聴く A"), TEXT("聽貝殼 A"), TEXT("听贝壳 A"), 9},
		{TEXT("貝殻の音を聴く B"), TEXT("聽貝殼 B"), TEXT("听贝壳 B"), 9},
		{TEXT("お茶をたてる待機"), TEXT("泡茶等待"), TEXT("泡茶等待"), 8},
		{TEXT("アフタースクール"), TEXT("放學後"), TEXT("放学后"), 8},
		{TEXT("スイカ割り 誘導"), TEXT("砸西瓜 引導"), TEXT("砸西瓜 引导"), 8},
		{TEXT("チアダンス練習1"), TEXT("啦啦隊舞蹈練習1"), TEXT("啦啦队舞蹈练习1"), 8},
		{TEXT("チアダンス練習2"), TEXT("啦啦隊舞蹈練習2"), TEXT("啦啦队舞蹈练习2"), 8},
		{TEXT("ツーショットキス"), TEXT("雙人合照接吻"), TEXT("双人合照接吻"), 8},
		{TEXT("ハードルオナニー"), TEXT("跨欄自慰"), TEXT("跨栏自慰"), 8},
		{TEXT("バスケ 汗を拭く"), TEXT("籃球 擦汗"), TEXT("篮球 擦汗"), 8},
		{TEXT("串焼きを食べる1"), TEXT("吃烤串1"), TEXT("吃烤串1"), 8},
		{TEXT("串焼きを食べる2"), TEXT("吃烤串2"), TEXT("吃烤串2"), 8},
		{TEXT("同時絶頂弱ループ"), TEXT("同時高潮弱循環"), TEXT("同时高潮弱循环"), 8},
		{TEXT("同時絶頂強ループ"), TEXT("同時高潮強循環"), TEXT("同时高潮强循环"), 8},
		{TEXT("女 押さえ正常位"), TEXT("女 壓制正常位"), TEXT("女 压制正常位"), 8},
		{TEXT("押し付けパイズリ"), TEXT("壓住乳交"), TEXT("压住乳交"), 8},
		{TEXT("椅子バックアナル"), TEXT("椅子後入肛交"), TEXT("椅子后入肛交"), 8},
		{TEXT("片足上げ壁バック"), TEXT("抬單腳靠牆後入"), TEXT("抬单脚靠墙后入"), 8},
		{TEXT("男 イラマチオA"), TEXT("男 深喉A"), TEXT("男 深喉A"), 8},
		{TEXT("男 イラマチオB"), TEXT("男 深喉B"), TEXT("男 深喉B"), 8},
		{TEXT("男 座りWフェラ"), TEXT("男 坐姿雙人口交"), TEXT("男 坐姿双人口交"), 8},
		{TEXT("男 後背位手マン"), TEXT("男 後背位手淫"), TEXT("男 后背位手淫"), 8},
		{TEXT("男 押さえ側位A"), TEXT("男 壓制側位A"), TEXT("男 压制侧位A"), 8},
		{TEXT("男 押さえ側位B"), TEXT("男 壓制側位B"), TEXT("男 压制侧位B"), 8},
		{TEXT("男 正常位手マン"), TEXT("男 正常位手淫"), TEXT("男 正常位手淫"), 8},
		{TEXT("男 騎乗位クンニ"), TEXT("男 騎乘位舔陰"), TEXT("男 骑乘位舔阴"), 8},
		{TEXT("空を見る2 in"), TEXT("看天空2 進入"), TEXT("看天空2 进入"), 8},
		{TEXT("立ちオナホ手コキ"), TEXT("站立自慰套手交"), TEXT("站立自慰套手交"), 8},
		{TEXT("立ち玉舐め手コキ"), TEXT("站立舔睪丸手交"), TEXT("站立舔睾丸手交"), 8},
		{TEXT("箒持ち待機さぼり"), TEXT("持掃把等待摸魚"), TEXT("持扫把等待摸鱼"), 8},
		{TEXT("背面騎乗位手マン"), TEXT("背面騎乘位手淫"), TEXT("背面骑乘位手淫"), 8},
		{TEXT("胸を触られ隠す1"), TEXT("胸部被摸而遮掩1"), TEXT("胸部被摸而遮掩1"), 8},
		{TEXT("胸を触られ隠す2"), TEXT("胸部被摸而遮掩2"), TEXT("胸部被摸而遮掩2"), 8},
		{TEXT("胸を触られ隠す3"), TEXT("胸部被摸而遮掩3"), TEXT("胸部被摸而遮掩3"), 8},
		{TEXT("腕はさみパイズリ"), TEXT("夾臂乳交"), TEXT("夹臂乳交"), 8},
		{TEXT("腕引っ張り後背位"), TEXT("拉手臂後背位"), TEXT("拉手臂后背位"), 8},
		{TEXT("荒ぶる鷹のポーズ"), TEXT("猛鷹姿勢"), TEXT("猛鹰姿势"), 8},
		{TEXT("足を組み換える1"), TEXT("換翹腳1"), TEXT("换翘脚1"), 8},
		{TEXT("足を組み換える2"), TEXT("換翹腳2"), TEXT("换翘脚2"), 8},
		{TEXT("うつぶせで寝る"), TEXT("趴著睡"), TEXT("趴着睡"), 7},
		{TEXT("お茶を飲む待機"), TEXT("喝茶等待"), TEXT("喝茶等待"), 7},
		{TEXT("キス反応ループ"), TEXT("接吻反應循環"), TEXT("接吻反应循环"), 7},
		{TEXT("クロールで泳ぐ"), TEXT("自由式游泳"), TEXT("自由式游泳"), 7},
		{TEXT("シューティング"), TEXT("射擊"), TEXT("射击"), 7},
		{TEXT("スマホを眺める"), TEXT("看手機"), TEXT("看手机"), 7},
		{TEXT("ダンス練習待機"), TEXT("舞蹈練習等待"), TEXT("舞蹈练习等待"), 7},
		{TEXT("チアダンス待機"), TEXT("啦啦隊舞蹈等待"), TEXT("啦啦队舞蹈等待"), 7},
		{TEXT("テニス 素振り"), TEXT("網球 空揮"), TEXT("网球 空挥"), 7},
		{TEXT("ネットオナニー"), TEXT("球網自慰"), TEXT("球网自慰"), 7},
		{TEXT("パイズリ+咥え"), TEXT("乳交＋含住"), TEXT("乳交＋含住"), 7},
		{TEXT("フェンス後背位"), TEXT("柵欄後背位"), TEXT("栅栏后背位"), 7},
		{TEXT("ブリッジ正常位"), TEXT("拱橋正常位"), TEXT("拱桥正常位"), 7},
		{TEXT("プールパイズリ"), TEXT("泳池乳交"), TEXT("泳池乳交"), 7},
		{TEXT("ベンチで寝る1"), TEXT("在長椅上睡1"), TEXT("在长椅上睡1"), 7},
		{TEXT("ベンチで寝る2"), TEXT("在長椅上睡2"), TEXT("在长椅上睡2"), 7},
		{TEXT("ポスターを貼る"), TEXT("貼海報"), TEXT("贴海报"), 7},
		{TEXT("マングリ正常位"), TEXT("抬腿朝天正常位"), TEXT("抬腿朝天正常位"), 7},
		{TEXT("モンキーダンス"), TEXT("猴子舞"), TEXT("猴子舞"), 7},
		{TEXT("乳首舐め手コキ"), TEXT("舔乳頭手交"), TEXT("舔乳头手交"), 7},
		{TEXT("先舐め＋竿舐め"), TEXT("舔前端＋舔柱身"), TEXT("舔前端＋舔柱身"), 7},
		{TEXT("前嫌がりループ"), TEXT("前方抗拒循環"), TEXT("前方抗拒循环"), 7},
		{TEXT("勉強をする待機"), TEXT("讀書等待"), TEXT("读书等待"), 7},
		{TEXT("卓球 素振り1"), TEXT("桌球 空揮1"), TEXT("乒乓球 空挥1"), 7},
		{TEXT("卓球 素振り2"), TEXT("桌球 空揮2"), TEXT("乒乓球 空挥2"), 7},
		{TEXT("同時絶頂ループ"), TEXT("同時高潮循環"), TEXT("同时高潮循环"), 7},
		{TEXT("同時絶頂弱開始"), TEXT("同時高潮弱開始"), TEXT("同时高潮弱开始"), 7},
		{TEXT("同時絶頂強開始"), TEXT("同時高潮強開始"), TEXT("同时高潮强开始"), 7},
		{TEXT("壁バックアナル"), TEXT("靠牆後入肛交"), TEXT("靠墙后入肛交"), 7},
		{TEXT("壁対面片足上げ"), TEXT("靠牆對面抬單腳"), TEXT("靠墙对面抬单脚"), 7},
		{TEXT("大股開き正常位"), TEXT("大張腿正常位"), TEXT("大张腿正常位"), 7},
		{TEXT("女 WフェラA"), TEXT("女 雙人口交A"), TEXT("女 双人口交A"), 7},
		{TEXT("女 WフェラB"), TEXT("女 雙人口交B"), TEXT("女 双人口交B"), 7},
		{TEXT("女 イラマチオ"), TEXT("女 深喉"), TEXT("女 深喉"), 7},
		{TEXT("女 カットイン"), TEXT("女 特寫"), TEXT("女 特写"), 7},
		{TEXT("女 押さえ側位"), TEXT("女 壓制側位"), TEXT("女 压制侧位"), 7},
		{TEXT("女 水を掛ける"), TEXT("女 潑水"), TEXT("女 泼水"), 7},
		{TEXT("女絶頂弱ループ"), TEXT("女高潮弱循環"), TEXT("女高潮弱循环"), 7},
		{TEXT("女絶頂強ループ"), TEXT("女高潮強循環"), TEXT("女高潮强循环"), 7},
		{TEXT("姿勢を変える1"), TEXT("改變姿勢1"), TEXT("改变姿势1"), 7},
		{TEXT("姿勢を変える2"), TEXT("改變姿勢2"), TEXT("改变姿势2"), 7},
		{TEXT("容姿を確認する"), TEXT("確認儀容"), TEXT("确认仪容"), 7},
		{TEXT("引き出しを漁る"), TEXT("翻抽屜"), TEXT("翻抽屉"), 7},
		{TEXT("後嫌がりループ"), TEXT("後方抗拒循環"), TEXT("后方抗拒循环"), 7},
		{TEXT("恥ずかしがる1"), TEXT("害羞1"), TEXT("害羞1"), 7},
		{TEXT("恥ずかしがる2"), TEXT("害羞2"), TEXT("害羞2"), 7},
		{TEXT("恥ずかしがる3"), TEXT("害羞3"), TEXT("害羞3"), 7},
		{TEXT("手つなぎ騎乗位"), TEXT("牽手騎乘位"), TEXT("牵手骑乘位"), 7},
		{TEXT("押し付けバック"), TEXT("壓住後入"), TEXT("压住后入"), 7},
		{TEXT("押し付パイズリ"), TEXT("壓住乳交"), TEXT("压住乳交"), 7},
		{TEXT("本を読む待機1"), TEXT("讀書等待1"), TEXT("读书等待1"), 7},
		{TEXT("本を読む待機2"), TEXT("讀書等待2"), TEXT("读书等待2"), 7},
		{TEXT("机によりかかる"), TEXT("靠在桌上"), TEXT("靠在桌上"), 7},
		{TEXT("机バックアナル"), TEXT("桌上後入肛交"), TEXT("桌上后入肛交"), 7},
		{TEXT("杭打ちピストン"), TEXT("打樁抽插"), TEXT("打桩抽插"), 7},
		{TEXT("椅子両手フェラ"), TEXT("椅子雙手口交"), TEXT("椅子双手口交"), 7},
		{TEXT("椅子亀頭いじり"), TEXT("椅子玩弄龜頭"), TEXT("椅子玩弄龟头"), 7},
		{TEXT("浮き輪で浮かぶ"), TEXT("靠泳圈漂浮"), TEXT("靠泳圈漂浮"), 7},
		{TEXT("温泉につかる1"), TEXT("泡溫泉1"), TEXT("泡温泉1"), 7},
		{TEXT("温泉につかる2"), TEXT("泡溫泉2"), TEXT("泡温泉2"), 7},
		{TEXT("男 カットイン"), TEXT("男 特寫"), TEXT("男 特写"), 7},
		{TEXT("男 水を掛ける"), TEXT("男 潑水"), TEXT("男 泼水"), 7},
		{TEXT("空を見る1 A"), TEXT("看天空1 A"), TEXT("看天空1 A"), 7},
		{TEXT("空を見る1 B"), TEXT("看天空1 B"), TEXT("看天空1 B"), 7},
		{TEXT("立ち両手フェラ"), TEXT("站立雙手口交"), TEXT("站立双手口交"), 7},
		{TEXT("立ち亀頭いじり"), TEXT("站立玩弄龜頭"), TEXT("站立玩弄龟头"), 7},
		{TEXT("立ち片手フェラ"), TEXT("站立單手口交"), TEXT("站立单手口交"), 7},
		{TEXT("背面座位クンニ"), TEXT("背面坐位舔陰"), TEXT("背面坐位舔阴"), 7},
		{TEXT("胸揉まれ手コキ"), TEXT("被揉胸手交"), TEXT("被揉胸手交"), 7},
		{TEXT("膝立て背面座位"), TEXT("豎膝背面坐位"), TEXT("竖膝背面坐位"), 7},
		{TEXT("足を組み待機1"), TEXT("翹腳等待1"), TEXT("翘脚等待1"), 7},
		{TEXT("足を組み待機2"), TEXT("翹腳等待2"), TEXT("翘脚等待2"), 7},
		{TEXT("足掛け対面座位"), TEXT("掛腳對面坐位"), TEXT("挂脚对面坐位"), 7},
		{TEXT("顔を見られ隠す"), TEXT("臉被看而遮掩"), TEXT("脸被看而遮掩"), 7},
		{TEXT("顔遠ざけて悩む"), TEXT("別過臉煩惱"), TEXT("别过脸烦恼"), 7},
		{TEXT("Hダークネス"), TEXT("H黑暗"), TEXT("H黑暗"), 6},
		{TEXT("S・女H奉仕"), TEXT("S・女角H侍奉"), TEXT("S・女角H侍奉"), 6},
		{TEXT("S・女H挿入"), TEXT("S・女角H插入"), TEXT("S・女角H插入"), 6},
		{TEXT("S・男H奉仕"), TEXT("S・男角H侍奉"), TEXT("S・男角H侍奉"), 6},
		{TEXT("S・男H挿入"), TEXT("S・男角H插入"), TEXT("S・男角H插入"), 6},
		{TEXT("お姉さん座り"), TEXT("姐姐坐"), TEXT("姐姐坐"), 6},
		{TEXT("お尻ぺんぺん"), TEXT("打屁股"), TEXT("打屁股"), 6},
		{TEXT("お茶をたてる"), TEXT("泡茶"), TEXT("泡茶"), 6},
		{TEXT("ごめんごめん"), TEXT("對不起對不起"), TEXT("对不起对不起"), 6},
		{TEXT("しゃがみ歩き"), TEXT("蹲著走"), TEXT("蹲着走"), 6},
		{TEXT("ちんぐり返し"), TEXT("抬腿朝天"), TEXT("抬腿朝天"), 6},
		{TEXT("キス反応開始"), TEXT("接吻反應開始"), TEXT("接吻反应开始"), 6},
		{TEXT("ゲームをする"), TEXT("玩遊戲"), TEXT("玩游戏"), 6},
		{TEXT("サンシャイン"), TEXT("陽光"), TEXT("阳光"), 6},
		{TEXT("シャワー覗き"), TEXT("偷看淋浴"), TEXT("偷看淋浴"), 6},
		{TEXT("ソファ騎乗位"), TEXT("沙發騎乘位"), TEXT("沙发骑乘位"), 6},
		{TEXT("チラシを配る"), TEXT("發傳單"), TEXT("发传单"), 6},
		{TEXT("ツーショット"), TEXT("雙人合照"), TEXT("双人合照"), 6},
		{TEXT("ネットフェラ"), TEXT("球網口交"), TEXT("球网口交"), 6},
		{TEXT("ネット後背位"), TEXT("球網後背位"), TEXT("球网后背位"), 6},
		{TEXT("ノートにメモ"), TEXT("在筆記本做筆記"), TEXT("在笔记本做笔记"), 6},
		{TEXT("バナナボート"), TEXT("香蕉船"), TEXT("香蕉船"), 6},
		{TEXT("ビーチボール"), TEXT("沙灘球"), TEXT("沙滩球"), 6},
		{TEXT("ファンタジー"), TEXT("奇幻"), TEXT("奇幻"), 6},
		{TEXT("フリック操作"), TEXT("滑動操作"), TEXT("滑动操作"), 6},
		{TEXT("プールバック"), TEXT("泳池後入"), TEXT("泳池后入"), 6},
		{TEXT("ベンチフェラ"), TEXT("長椅口交"), TEXT("长椅口交"), 6},
		{TEXT("ポールダンス"), TEXT("鋼管舞"), TEXT("钢管舞"), 6},
		{TEXT("リアクション"), TEXT("反應"), TEXT("反应"), 6},
		{TEXT("ループOUT"), TEXT("循環OUT"), TEXT("循环OUT"), 6},
		{TEXT("三線持ち待機"), TEXT("持三線等待"), TEXT("持三线等待"), 6},
		{TEXT("中出しループ"), TEXT("內射循環"), TEXT("内射循环"), 6},
		{TEXT("串焼きを作る"), TEXT("烤串"), TEXT("烤串"), 6},
		{TEXT("卓球 玉突き"), TEXT("桌球 對打"), TEXT("乒乓球 对打"), 6},
		{TEXT("卓球台バック"), TEXT("桌球桌後入"), TEXT("乒乓球台后入"), 6},
		{TEXT("卓球台フェラ"), TEXT("桌球桌口交"), TEXT("乒乓球台口交"), 6},
		{TEXT("卓球台手コキ"), TEXT("桌球桌手交"), TEXT("乒乓球台手交"), 6},
		{TEXT("卓球台正常位"), TEXT("桌球桌正常位"), TEXT("乒乓球台正常位"), 6},
		{TEXT("口内待機IN"), TEXT("口內等待IN"), TEXT("口内等待IN"), 6},
		{TEXT("同時絶頂開始"), TEXT("同時高潮開始"), TEXT("同时高潮开始"), 6},
		{TEXT("外出しループ"), TEXT("外射循環"), TEXT("外射循环"), 6},
		{TEXT("女 準備体操"), TEXT("女 準備體操"), TEXT("女 准备体操"), 6},
		{TEXT("女絶頂ループ"), TEXT("女高潮循環"), TEXT("女高潮循环"), 6},
		{TEXT("女絶頂弱開始"), TEXT("女高潮弱開始"), TEXT("女高潮弱开始"), 6},
		{TEXT("女絶頂強開始"), TEXT("女高潮強開始"), TEXT("女高潮强开始"), 6},
		{TEXT("座り会話 右"), TEXT("坐著對話 右"), TEXT("坐着对话 右"), 6},
		{TEXT("座り会話 左"), TEXT("坐著對話 左"), TEXT("坐着对话 左"), 6},
		{TEXT("後背位アナル"), TEXT("後背位肛交"), TEXT("后背位肛交"), 6},
		{TEXT("後背位手マン"), TEXT("後背位手淫"), TEXT("后背位手淫"), 6},
		{TEXT("悩みつつ休憩"), TEXT("煩惱著休息"), TEXT("烦恼着休息"), 6},
		{TEXT("押さえ正常位"), TEXT("壓制正常位"), TEXT("压制正常位"), 6},
		{TEXT("椅子オナニー"), TEXT("椅子自慰"), TEXT("椅子自慰"), 6},
		{TEXT("椅子クンニA"), TEXT("椅子舔陰A"), TEXT("椅子舔阴A"), 6},
		{TEXT("椅子クンニB"), TEXT("椅子舔陰B"), TEXT("椅子舔阴B"), 6},
		{TEXT("椅子パイズリ"), TEXT("椅子乳交"), TEXT("椅子乳交"), 6},
		{TEXT("椅子片手コキ"), TEXT("椅子單手交"), TEXT("椅子单手交"), 6},
		{TEXT("正常位手マン"), TEXT("正常位手淫"), TEXT("正常位手淫"), 6},
		{TEXT("正座背面座位"), TEXT("正坐背面坐位"), TEXT("正坐背面坐位"), 6},
		{TEXT("決めポーズ右"), TEXT("定格姿勢右"), TEXT("定格姿势右"), 6},
		{TEXT("決めポーズ左"), TEXT("定格姿勢左"), TEXT("定格姿势左"), 6},
		{TEXT("滝を見上げる"), TEXT("仰望瀑布"), TEXT("仰望瀑布"), 6},
		{TEXT("片足上げ抱え"), TEXT("抬單腳抱住"), TEXT("抬单脚抱住"), 6},
		{TEXT("男 Wフェラ"), TEXT("男 雙人口交"), TEXT("男 双人口交"), 6},
		{TEXT("男 準備体操"), TEXT("男 準備體操"), TEXT("男 准备体操"), 6},
		{TEXT("種付けプレス"), TEXT("種付壓制"), TEXT("种付压制"), 6},
		{TEXT("立ちオナニー"), TEXT("站立自慰"), TEXT("站立自慰"), 6},
		{TEXT("立ちパイズリ"), TEXT("站立乳交"), TEXT("站立乳交"), 6},
		{TEXT("立ち片手コキ"), TEXT("站立單手交"), TEXT("站立单手交"), 6},
		{TEXT("筆で色乗せる"), TEXT("用筆上色"), TEXT("用笔上色"), 6},
		{TEXT("絵を描く待機"), TEXT("畫畫等待"), TEXT("画画等待"), 6},
		{TEXT("絶頂前ループ"), TEXT("高潮前循環"), TEXT("高潮前循环"), 6},
		{TEXT("股間反応開始"), TEXT("胯下反應開始"), TEXT("胯下反应开始"), 6},
		{TEXT("股間触り待機"), TEXT("摸胯下等待"), TEXT("摸胯下等待"), 6},
		{TEXT("腰抱え正常位"), TEXT("抱腰正常位"), TEXT("抱腰正常位"), 6},
		{TEXT("膝抱え正常位"), TEXT("抱膝正常位"), TEXT("抱膝正常位"), 6},
		{TEXT("跳び箱バック"), TEXT("跳箱後入"), TEXT("跳箱后入"), 6},
		{TEXT("飲み物を飲む"), TEXT("喝飲料"), TEXT("喝饮料"), 6},
		{TEXT("騎乗位クンニ"), TEXT("騎乘位舔陰"), TEXT("骑乘位舔阴"), 6},
		{TEXT("S・H3P"), TEXT("S・H三人"), TEXT("S・H三人"), 5},
		{TEXT("お茶を飲む"), TEXT("喝茶"), TEXT("喝茶"), 5},
		{TEXT("しんきゃく"), TEXT("伸腳"), TEXT("伸脚"), 5},
		{TEXT("アウトドア"), TEXT("戶外"), TEXT("户外"), 5},
		{TEXT("アクション"), TEXT("動作"), TEXT("动作"), 5},
		{TEXT("イラマチオ"), TEXT("深喉"), TEXT("深喉"), 5},
		{TEXT("カットイン"), TEXT("特寫"), TEXT("特写"), 5},
		{TEXT("カンチョウ"), TEXT("掏肛"), TEXT("掏肛"), 5},
		{TEXT("クリスマス"), TEXT("聖誕節"), TEXT("圣诞节"), 5},
		{TEXT("スクワット"), TEXT("深蹲"), TEXT("深蹲"), 5},
		{TEXT("ストレッチ"), TEXT("伸展"), TEXT("伸展"), 5},
		{TEXT("ゾンビ攻撃"), TEXT("殭屍攻擊"), TEXT("僵尸攻击"), 5},
		{TEXT("ダンス練習"), TEXT("舞蹈練習"), TEXT("舞蹈练习"), 5},
		{TEXT("チッチッチ"), TEXT("嘖嘖"), TEXT("啧啧"), 5},
		{TEXT("トイレ覗き"), TEXT("偷看廁所"), TEXT("偷看厕所"), 5},
		{TEXT("ノーハンド"), TEXT("不用手"), TEXT("不用手"), 5},
		{TEXT("ハロウィン"), TEXT("萬聖節"), TEXT("万圣节"), 5},
		{TEXT("フィーバー"), TEXT("狂熱"), TEXT("狂热"), 5},
		{TEXT("ループIN"), TEXT("循環IN"), TEXT("循环IN"), 5},
		{TEXT("三線を弾く"), TEXT("彈三線"), TEXT("弹三线"), 5},
		{TEXT("両手フェラ"), TEXT("雙手口交"), TEXT("双手口交"), 5},
		{TEXT("中出し事後"), TEXT("內射事後"), TEXT("内射事后"), 5},
		{TEXT("中出し開始"), TEXT("內射開始"), TEXT("内射开始"), 5},
		{TEXT("乳首いじり"), TEXT("玩弄乳頭"), TEXT("玩弄乳头"), 5},
		{TEXT("亀頭いじり"), TEXT("玩弄龜頭"), TEXT("玩弄龟头"), 5},
		{TEXT("互い弄りA"), TEXT("互相玩弄A"), TEXT("互相玩弄A"), 5},
		{TEXT("互い弄りB"), TEXT("互相玩弄B"), TEXT("互相玩弄B"), 5},
		{TEXT("伏せ後背位"), TEXT("伏身後背位"), TEXT("伏身后背位"), 5},
		{TEXT("具合わせA"), TEXT("對磨A"), TEXT("对磨A"), 5},
		{TEXT("具合わせB"), TEXT("對磨B"), TEXT("对磨B"), 5},
		{TEXT("初期ポーズ"), TEXT("初始姿勢"), TEXT("初始姿势"), 5},
		{TEXT("勉強をする"), TEXT("讀書"), TEXT("读书"), 5},
		{TEXT("卓球台立位"), TEXT("桌球桌立位"), TEXT("乒乓球台立位"), 5},
		{TEXT("四つん這い"), TEXT("四肢著地"), TEXT("四肢着地"), 5},
		{TEXT("団扇で涼む"), TEXT("用團扇乘涼"), TEXT("用团扇乘凉"), 5},
		{TEXT("外を眺める"), TEXT("看外面"), TEXT("看外面"), 5},
		{TEXT("外出し事後"), TEXT("外射事後"), TEXT("外射事后"), 5},
		{TEXT("外出し開始"), TEXT("外射開始"), TEXT("外射开始"), 5},
		{TEXT("女 オタ芸"), TEXT("女 宅藝"), TEXT("女 宅艺"), 5},
		{TEXT("女の子座り"), TEXT("女孩坐"), TEXT("女孩坐"), 5},
		{TEXT("女絶頂開始"), TEXT("女高潮開始"), TEXT("女高潮开始"), 5},
		{TEXT("密着手コキ"), TEXT("緊貼手交"), TEXT("紧贴手交"), 5},
		{TEXT("寝返り待機"), TEXT("翻身等待"), TEXT("翻身等待"), 5},
		{TEXT("小太刀二刀"), TEXT("短刀雙持"), TEXT("短刀双持"), 5},
		{TEXT("尻反応開始"), TEXT("臀反應開始"), TEXT("臀反应开始"), 5},
		{TEXT("尻触り待機"), TEXT("摸臀等待"), TEXT("摸臀等待"), 5},
		{TEXT("床オナニー"), TEXT("地板自慰"), TEXT("地板自慰"), 5},
		{TEXT("床対面座位"), TEXT("地板對面坐位"), TEXT("地板对面坐位"), 5},
		{TEXT("床背面座位"), TEXT("地板背面坐位"), TEXT("地板背面坐位"), 5},
		{TEXT("待ち合わせ"), TEXT("等候碰面"), TEXT("等候碰面"), 5},
		{TEXT("押さえ側位"), TEXT("壓制側位"), TEXT("压制侧位"), 5},
		{TEXT("挿入前待機"), TEXT("插入前等待"), TEXT("插入前等待"), 5},
		{TEXT("服を選ぶ1"), TEXT("選衣服1"), TEXT("选衣服1"), 5},
		{TEXT("服を選ぶ2"), TEXT("選衣服2"), TEXT("选衣服2"), 5},
		{TEXT("本を読む1"), TEXT("讀書1"), TEXT("读书1"), 5},
		{TEXT("本を読む2"), TEXT("讀書2"), TEXT("读书2"), 5},
		{TEXT("机しゃがみ"), TEXT("桌邊蹲"), TEXT("桌边蹲"), 5},
		{TEXT("椅子で寝る"), TEXT("在椅子上睡"), TEXT("在椅子上睡"), 5},
		{TEXT("椅子バック"), TEXT("椅子後入"), TEXT("椅子后入"), 5},
		{TEXT("椅子足コキ"), TEXT("椅子足交"), TEXT("椅子足交"), 5},
		{TEXT("歩く・走る"), TEXT("走路・跑步"), TEXT("走路・跑步"), 5},
		{TEXT("滝を見てる"), TEXT("看瀑布"), TEXT("看瀑布"), 5},
		{TEXT("片手フェラ"), TEXT("單手口交"), TEXT("单手口交"), 5},
		{TEXT("男 オタ芸"), TEXT("男 宅藝"), TEXT("男 宅艺"), 5},
		{TEXT("空を見る1"), TEXT("看天空1"), TEXT("看天空1"), 5},
		{TEXT("空を見る2"), TEXT("看天空2"), TEXT("看天空2"), 5},
		{TEXT("立ちバック"), TEXT("站立後入"), TEXT("站立后入"), 5},
		{TEXT("立ちポーズ"), TEXT("站立姿勢"), TEXT("站立姿势"), 5},
		{TEXT("立ち足コキ"), TEXT("站立足交"), TEXT("站立足交"), 5},
		{TEXT("箒持ち待機"), TEXT("持掃把等待"), TEXT("持扫把等待"), 5},
		{TEXT("絶頂ループ"), TEXT("高潮循環"), TEXT("高潮循环"), 5},
		{TEXT("絶頂弱事後"), TEXT("高潮弱事後"), TEXT("高潮弱事后"), 5},
		{TEXT("絶頂強事後"), TEXT("高潮強事後"), TEXT("高潮强事后"), 5},
		{TEXT("背面騎乗位"), TEXT("背面騎乘位"), TEXT("背面骑乘位"), 5},
		{TEXT("胸反応開始"), TEXT("胸反應開始"), TEXT("胸反应开始"), 5},
		{TEXT("胸触り待機"), TEXT("摸胸等待"), TEXT("摸胸等待"), 5},
		{TEXT("腕引っ張り"), TEXT("拉手臂"), TEXT("拉手臂"), 5},
		{TEXT("自撮り待機"), TEXT("自拍等待"), TEXT("自拍等待"), 5},
		{TEXT("角オナニー"), TEXT("角落自慰"), TEXT("角落自慰"), 5},
		{TEXT("開脚正常位"), TEXT("張開腿正常位"), TEXT("张开腿正常位"), 5},
		{TEXT("隠すループ"), TEXT("遮掩循環"), TEXT("遮掩循环"), 5},
		{TEXT("音楽を聴く"), TEXT("聽音樂"), TEXT("听音乐"), 5},
		{TEXT("頭を抱える"), TEXT("抱頭"), TEXT("抱头"), 5},
		{TEXT("鳥の巣観察"), TEXT("觀察鳥巢"), TEXT("观察鸟巢"), 5},
		{TEXT("H女複数"), TEXT("H多名女角"), TEXT("H多名女角"), 4},
		{TEXT("入れ替え"), TEXT("交換"), TEXT("交换"), 4},
		{TEXT("互い弄り"), TEXT("互相玩弄"), TEXT("互相玩弄"), 4},
		{TEXT("具合わせ"), TEXT("對磨"), TEXT("对磨"), 4},
		{TEXT("いたずら"), TEXT("惡作劇"), TEXT("恶作剧"), 4},
		{TEXT("くしゃみ"), TEXT("打噴嚏"), TEXT("打喷嚏"), 4},
		{TEXT("しゃがみ"), TEXT("蹲下"), TEXT("蹲下"), 4},
		{TEXT("ちんぐり"), TEXT("抬腿"), TEXT("抬腿"), 4},
		{TEXT("なるほど"), TEXT("原來如此"), TEXT("原来如此"), 4},
		{TEXT("のむIN"), TEXT("吞入"), TEXT("吞入"), 4},
		{TEXT("のむ事後"), TEXT("吞事後"), TEXT("吞事后"), 4},
		{TEXT("はくIN"), TEXT("吐出"), TEXT("吐出"), 4},
		{TEXT("はく事後"), TEXT("吐事後"), TEXT("吐事后"), 4},
		{TEXT("イエッサ"), TEXT("耶"), TEXT("耶"), 4},
		{TEXT("イタズラ"), TEXT("惡作劇"), TEXT("恶作剧"), 4},
		{TEXT("ウクレレ"), TEXT("烏克麗麗"), TEXT("尤克里里"), 4},
		{TEXT("エッヘン"), TEXT("哼"), TEXT("哼"), 4},
		{TEXT("オナニー"), TEXT("自慰"), TEXT("自慰"), 4},
		{TEXT("グラビア"), TEXT("寫真"), TEXT("写真"), 4},
		{TEXT("シャワー"), TEXT("淋浴"), TEXT("淋浴"), 4},
		{TEXT("ジタバタ"), TEXT("掙扎"), TEXT("挣扎"), 4},
		{TEXT("スイング"), TEXT("揮棒"), TEXT("挥棒"), 4},
		{TEXT("スタジオ"), TEXT("工作室"), TEXT("工作室"), 4},
		{TEXT("パイズリ"), TEXT("乳交"), TEXT("乳交"), 4},
		{TEXT("パタパタ"), TEXT("啪噠啪噠"), TEXT("啪哒啪哒"), 4},
		{TEXT("ピストン"), TEXT("抽插"), TEXT("抽插"), 4},
		{TEXT("フェンス"), TEXT("柵欄"), TEXT("栅栏"), 4},
		{TEXT("ブリッジ"), TEXT("拱橋"), TEXT("拱桥"), 4},
		{TEXT("マングリ"), TEXT("抬腿朝天"), TEXT("抬腿朝天"), 4},
		{TEXT("ライフル"), TEXT("步槍"), TEXT("步枪"), 4},
		{TEXT("両手コキ"), TEXT("雙手交"), TEXT("双手交"), 4},
		{TEXT("中ループ"), TEXT("中循環"), TEXT("中循环"), 4},
		{TEXT("丸太とび"), TEXT("跳圓木"), TEXT("跳圆木"), 4},
		{TEXT("乳首舐め"), TEXT("舔乳頭"), TEXT("舔乳头"), 4},
		{TEXT("二丁拳銃"), TEXT("雙槍"), TEXT("双枪"), 4},
		{TEXT("動き回る"), TEXT("來回移動"), TEXT("来回移动"), 4},
		{TEXT("口内待機"), TEXT("口內等待"), TEXT("口内等待"), 4},
		{TEXT("呼び出し"), TEXT("呼叫"), TEXT("呼叫"), 4},
		{TEXT("壁チラ右"), TEXT("牆後探頭右"), TEXT("墙后探头右"), 4},
		{TEXT("壁チラ左"), TEXT("牆後探頭左"), TEXT("墙后探头左"), 4},
		{TEXT("壁バック"), TEXT("靠牆後入"), TEXT("靠墙后入"), 4},
		{TEXT("大股開き"), TEXT("大張腿"), TEXT("大张腿"), 4},
		{TEXT("女H奉仕"), TEXT("女角H侍奉"), TEXT("女角H侍奉"), 4},
		{TEXT("女H挿入"), TEXT("女角H插入"), TEXT("女角H插入"), 4},
		{TEXT("寝たふり"), TEXT("裝睡"), TEXT("装睡"), 4},
		{TEXT("寝バック"), TEXT("躺姿後入"), TEXT("躺姿后入"), 4},
		{TEXT("床足コキ"), TEXT("地板足交"), TEXT("地板足交"), 4},
		{TEXT("弱ループ"), TEXT("弱循環"), TEXT("弱循环"), 4},
		{TEXT("強ループ"), TEXT("強循環"), TEXT("强循环"), 4},
		{TEXT("手つなぎ"), TEXT("牽手"), TEXT("牵手"), 4},
		{TEXT("手を振る"), TEXT("揮手"), TEXT("挥手"), 4},
		{TEXT("挿入待機"), TEXT("插入等待"), TEXT("插入等待"), 4},
		{TEXT("捕まえる"), TEXT("抓住"), TEXT("抓住"), 4},
		{TEXT("本を探す"), TEXT("找書"), TEXT("找书"), 4},
		{TEXT("本を見る"), TEXT("看書"), TEXT("看书"), 4},
		{TEXT("本を読む"), TEXT("讀書"), TEXT("读书"), 4},
		{TEXT("机で寝る"), TEXT("趴在桌上睡"), TEXT("趴在桌上睡"), 4},
		{TEXT("机に座る"), TEXT("坐到桌上"), TEXT("坐到桌上"), 4},
		{TEXT("机を拭く"), TEXT("擦桌子"), TEXT("擦桌子"), 4},
		{TEXT("机バック"), TEXT("桌上後入"), TEXT("桌上后入"), 4},
		{TEXT("棚を漁る"), TEXT("翻櫃子"), TEXT("翻柜子"), 4},
		{TEXT("椅子・机"), TEXT("椅子・桌子"), TEXT("椅子・桌子"), 4},
		{TEXT("椅子対面"), TEXT("椅子對面"), TEXT("椅子对面"), 4},
		{TEXT("椅子座り"), TEXT("坐在椅子上"), TEXT("坐在椅子上"), 4},
		{TEXT("準備体操"), TEXT("準備體操"), TEXT("准备体操"), 4},
		{TEXT("片手コキ"), TEXT("單手交"), TEXT("单手交"), 4},
		{TEXT("玉いじり"), TEXT("玩弄睪丸"), TEXT("玩弄睾丸"), 4},
		{TEXT("男H奉仕"), TEXT("男角H侍奉"), TEXT("男角H侍奉"), 4},
		{TEXT("男H挿入"), TEXT("男角H插入"), TEXT("男角H插入"), 4},
		{TEXT("窓を拭く"), TEXT("擦窗"), TEXT("擦窗"), 4},
		{TEXT("箱バック"), TEXT("箱子後入"), TEXT("箱子后入"), 4},
		{TEXT("絵を描く"), TEXT("畫畫"), TEXT("画画"), 4},
		{TEXT("絶頂事後"), TEXT("高潮事後"), TEXT("高潮事后"), 4},
		{TEXT("絶頂開始"), TEXT("高潮開始"), TEXT("高潮开始"), 4},
		{TEXT("腕はさみ"), TEXT("夾臂"), TEXT("夹臂"), 4},
		{TEXT("腹減った"), TEXT("肚子餓了"), TEXT("肚子饿了"), 4},
		{TEXT("飲む待機"), TEXT("喝等待"), TEXT("喝等待"), 4},
		{TEXT("駄々っ子"), TEXT("撒嬌鬧"), TEXT("撒娇闹"), 4},
		{TEXT("髪を直す"), TEXT("整理頭髮"), TEXT("整理头发"), 4},
		{TEXT("後背位"), TEXT("後背位"), TEXT("后背位"), 3},
		{TEXT("あくび"), TEXT("打哈欠"), TEXT("打哈欠"), 3},
		{TEXT("いじり"), TEXT("玩弄"), TEXT("玩弄"), 3},
		{TEXT("やすめ"), TEXT("休息"), TEXT("休息"), 3},
		{TEXT("アナル"), TEXT("肛交"), TEXT("肛交"), 3},
		{TEXT("アニメ"), TEXT("動畫"), TEXT("动画"), 3},
		{TEXT("オナホ"), TEXT("自慰套"), TEXT("自慰套"), 3},
		{TEXT("キャラ"), TEXT("角色"), TEXT("角色"), 3},
		{TEXT("クンニ"), TEXT("舔陰"), TEXT("舔阴"), 3},
		{TEXT("サマー"), TEXT("夏日"), TEXT("夏日"), 3},
		{TEXT("シーン"), TEXT("場景"), TEXT("场景"), 3},
		{TEXT("ソファ"), TEXT("沙發"), TEXT("沙发"), 3},
		{TEXT("ゾンビ"), TEXT("殭屍"), TEXT("僵尸"), 3},
		{TEXT("ダイブ"), TEXT("跳水"), TEXT("跳水"), 3},
		{TEXT("ダンス"), TEXT("舞蹈"), TEXT("舞蹈"), 3},
		{TEXT("トイレ"), TEXT("廁所"), TEXT("厕所"), 3},
		{TEXT("ネット"), TEXT("球網"), TEXT("球网"), 3},
		{TEXT("バック"), TEXT("後入"), TEXT("后入"), 3},
		{TEXT("バトル"), TEXT("戰鬥"), TEXT("战斗"), 3},
		{TEXT("フェラ"), TEXT("口交"), TEXT("口交"), 3},
		{TEXT("プレス"), TEXT("壓制"), TEXT("压制"), 3},
		{TEXT("プール"), TEXT("泳池"), TEXT("泳池"), 3},
		{TEXT("ベンチ"), TEXT("長椅"), TEXT("长椅"), 3},
		{TEXT("ポーズ"), TEXT("姿勢"), TEXT("姿势"), 3},
		{TEXT("ライブ"), TEXT("演唱會"), TEXT("演唱会"), 3},
		{TEXT("ループ"), TEXT("循環"), TEXT("循环"), 3},
		{TEXT("両手剣"), TEXT("雙手劍"), TEXT("双手剑"), 3},
		{TEXT("中出し"), TEXT("內射"), TEXT("内射"), 3},
		{TEXT("仰向け"), TEXT("仰躺"), TEXT("仰躺"), 3},
		{TEXT("体洗う"), TEXT("洗身體"), TEXT("洗身体"), 3},
		{TEXT("倒れる"), TEXT("倒下"), TEXT("倒下"), 3},
		{TEXT("先キス"), TEXT("親前端"), TEXT("亲前端"), 3},
		{TEXT("先舐め"), TEXT("舔前端"), TEXT("舔前端"), 3},
		{TEXT("前待機"), TEXT("事前等待"), TEXT("事前等待"), 3},
		{TEXT("卓球台"), TEXT("桌球桌"), TEXT("乒乓球台"), 3},
		{TEXT("壁押し"), TEXT("推牆"), TEXT("推墙"), 3},
		{TEXT("壁立ち"), TEXT("靠牆站"), TEXT("靠墙站"), 3},
		{TEXT("外出し"), TEXT("外射"), TEXT("外射"), 3},
		{TEXT("寝返り"), TEXT("翻身"), TEXT("翻身"), 3},
		{TEXT("小太刀"), TEXT("短刀"), TEXT("短刀"), 3},
		{TEXT("平均台"), TEXT("平衡木"), TEXT("平衡木"), 3},
		{TEXT("手つき"), TEXT("撐手"), TEXT("撑手"), 3},
		{TEXT("手コキ"), TEXT("手交"), TEXT("手交"), 3},
		{TEXT("手マン"), TEXT("手淫"), TEXT("手淫"), 3},
		{TEXT("手付き"), TEXT("撐手"), TEXT("撑手"), 3},
		{TEXT("暑がる"), TEXT("覺得熱"), TEXT("觉得热"), 3},
		{TEXT("机側位"), TEXT("桌上側位"), TEXT("桌上侧位"), 3},
		{TEXT("机寝位"), TEXT("桌上躺位"), TEXT("桌上躺位"), 3},
		{TEXT("机座り"), TEXT("坐在桌上"), TEXT("坐在桌上"), 3},
		{TEXT("杭打ち"), TEXT("打樁"), TEXT("打桩"), 3},
		{TEXT("棒・槍"), TEXT("棒與槍"), TEXT("棒与枪"), 3},
		{TEXT("槌・鎌"), TEXT("槌與鎌"), TEXT("槌与镰"), 3},
		{TEXT("横座り"), TEXT("側坐"), TEXT("侧坐"), 3},
		{TEXT("水やり"), TEXT("澆水"), TEXT("浇水"), 3},
		{TEXT("水切り"), TEXT("打水漂"), TEXT("打水漂"), 3},
		{TEXT("汁垂れ"), TEXT("滴汁"), TEXT("滴汁"), 3},
		{TEXT("添い寝"), TEXT("陪睡"), TEXT("陪睡"), 3},
		{TEXT("片手剣"), TEXT("單手劍"), TEXT("单手剑"), 3},
		{TEXT("玉舐め"), TEXT("舔睪丸"), TEXT("舔睾丸"), 3},
		{TEXT("盾と剣"), TEXT("盾與劍"), TEXT("盾与剑"), 3},
		{TEXT("着替え"), TEXT("換衣服"), TEXT("换衣服"), 3},
		{TEXT("竿キス"), TEXT("親柱身"), TEXT("亲柱身"), 3},
		{TEXT("竿舐め"), TEXT("舔柱身"), TEXT("舔柱身"), 3},
		{TEXT("腰抱え"), TEXT("抱腰"), TEXT("抱腰"), 3},
		{TEXT("腰振り"), TEXT("扭腰"), TEXT("扭腰"), 3},
		{TEXT("腹パン"), TEXT("打腹部"), TEXT("打腹部"), 3},
		{TEXT("膝抱え"), TEXT("抱膝"), TEXT("抱膝"), 3},
		{TEXT("自撮り"), TEXT("自拍"), TEXT("自拍"), 3},
		{TEXT("自販機"), TEXT("自動販賣機"), TEXT("自动售货机"), 3},
		{TEXT("足コキ"), TEXT("足交"), TEXT("足交"), 3},
		{TEXT("頭洗う"), TEXT("洗頭"), TEXT("洗头"), 3},
		{TEXT("食べる"), TEXT("吃東西"), TEXT("吃东西"), 3},
		{TEXT("騎乗位"), TEXT("騎乘位"), TEXT("骑乘位"), 3},
		{TEXT("驚恥他"), TEXT("驚恥其他"), TEXT("惊耻其他"), 3},
		{TEXT("高笑い"), TEXT("高聲笑"), TEXT("高声笑"), 3},
		{TEXT("魔法本"), TEXT("魔法書"), TEXT("魔法书"), 3},
		{TEXT("愛撫"), TEXT("愛撫"), TEXT("爱抚"), 2},
		{TEXT("側位"), TEXT("側位"), TEXT("侧位"), 2},
		{TEXT("事後"), TEXT("事後"), TEXT("事后"), 2},
		{TEXT("投擲"), TEXT("投擲"), TEXT("投掷"), 2},
		{TEXT("のむ"), TEXT("吞"), TEXT("吞"), 2},
		{TEXT("はく"), TEXT("吐"), TEXT("吐"), 2},
		{TEXT("もつ"), TEXT("含著"), TEXT("含着"), 2},
		{TEXT("キス"), TEXT("接吻"), TEXT("接吻"), 2},
		{TEXT("フル"), TEXT("完整"), TEXT("完整"), 2},
		{TEXT("メカ"), TEXT("機甲"), TEXT("机甲"), 2},
		{TEXT("ヨガ"), TEXT("瑜伽"), TEXT("瑜伽"), 2},
		{TEXT("レズ"), TEXT("女女"), TEXT("女女"), 2},
		{TEXT("中腰"), TEXT("半蹲"), TEXT("半蹲"), 2},
		{TEXT("休日"), TEXT("假日"), TEXT("假日"), 2},
		{TEXT("会話"), TEXT("對話"), TEXT("对话"), 2},
		{TEXT("伸び"), TEXT("伸懶腰"), TEXT("伸懒腰"), 2},
		{TEXT("参拝"), TEXT("參拜"), TEXT("参拜"), 2},
		{TEXT("反応"), TEXT("反應"), TEXT("反应"), 2},
		{TEXT("口内"), TEXT("口內"), TEXT("口内"), 2},
		{TEXT("咥え"), TEXT("含住"), TEXT("含住"), 2},
		{TEXT("奉仕"), TEXT("侍奉"), TEXT("侍奉"), 2},
		{TEXT("座り"), TEXT("坐下"), TEXT("坐下"), 2},
		{TEXT("座位"), TEXT("坐位"), TEXT("坐位"), 2},
		{TEXT("弓矢"), TEXT("弓箭"), TEXT("弓箭"), 2},
		{TEXT("待機"), TEXT("等待"), TEXT("等待"), 2},
		{TEXT("応援"), TEXT("加油"), TEXT("加油"), 2},
		{TEXT("感情"), TEXT("情感"), TEXT("情感"), 2},
		{TEXT("抜く"), TEXT("抽出"), TEXT("抽出"), 2},
		{TEXT("拳銃"), TEXT("手槍"), TEXT("手枪"), 2},
		{TEXT("挿入"), TEXT("插入"), TEXT("插入"), 2},
		{TEXT("掃く"), TEXT("掃地"), TEXT("扫地"), 2},
		{TEXT("攻撃"), TEXT("攻擊"), TEXT("攻击"), 2},
		{TEXT("本棚"), TEXT("書櫃"), TEXT("书柜"), 2},
		{TEXT("格闘"), TEXT("格鬥"), TEXT("格斗"), 2},
		{TEXT("正座"), TEXT("正坐"), TEXT("正坐"), 2},
		{TEXT("歩く"), TEXT("走路"), TEXT("走路"), 2},
		{TEXT("気弾"), TEXT("氣彈"), TEXT("气弹"), 2},
		{TEXT("汎用"), TEXT("通用"), TEXT("通用"), 2},
		{TEXT("物色"), TEXT("翻找"), TEXT("翻找"), 2},
		{TEXT("立ち"), TEXT("站立"), TEXT("站立"), 2},
		{TEXT("絶頂"), TEXT("高潮"), TEXT("高潮"), 2},
		{TEXT("舐め"), TEXT("舔"), TEXT("舔"), 2},
		{TEXT("覗き"), TEXT("偷看"), TEXT("偷看"), 2},
		{TEXT("話す"), TEXT("說話"), TEXT("说话"), 2},
		{TEXT("謝罪"), TEXT("道歉"), TEXT("道歉"), 2},
		{TEXT("走り"), TEXT("跑"), TEXT("跑"), 2},
		{TEXT("走る"), TEXT("跑步"), TEXT("跑步"), 2},
		{TEXT("追加"), TEXT("附加"), TEXT("附加"), 2},
		{TEXT("釣り"), TEXT("釣魚"), TEXT("钓鱼"), 2},
		{TEXT("防御"), TEXT("防禦"), TEXT("防御"), 2},
		{TEXT("隠す"), TEXT("遮掩"), TEXT("遮掩"), 2},
		{TEXT("食事"), TEXT("用餐"), TEXT("用餐"), 2},
		{TEXT("飲む"), TEXT("喝"), TEXT("喝"), 2},
		{TEXT("駅弁"), TEXT("站立抱起"), TEXT("站立抱起"), 2},
		{TEXT("和"), TEXT("和風"), TEXT("和风"), 1},
		{TEXT("壁"), TEXT("牆"), TEXT("墙"), 1},
		{TEXT("寝"), TEXT("躺"), TEXT("躺"), 1},
		{TEXT("床"), TEXT("地板"), TEXT("地板"), 1},
		{TEXT("机"), TEXT("桌子"), TEXT("桌子"), 1},
	};

	// Keep the authored longest-first ordering, but only examine phrases that
	// can match this initial character. Paths and ASCII labels avoid full scans.
	const TMap<TCHAR, TArray<const FPhrase*>>& PhraseIndex()
	{
		static const auto Index = []()
		{
			TMap<TCHAR, TArray<const FPhrase*>> Result;
			for (const FPhrase& Phrase : GPhrases) Result.FindOrAdd(Phrase.Ja[0]).Add(&Phrase);
			return Result;
		}();
		return Index;
	}
}

FString OKMotionLabelDisplay(const FString& Source)
{
	// A motion's name is the source data's, not the reader's: this table is a Chinese reading of it, so it only
	// applies while the reader is in Chinese. In English the original name stands (Docs/READER_I18N.md).
	if (!OKReaderLanguage().StartsWith(TEXT("zh")))
	{
		return Source;
	}
	return OKMotionLabelDisplayIn(Source, OKReaderLanguage() == TEXT("zh-CN"));
}

FString OKMotionLabelDisplayIn(const FString& Source, bool bSimplified)
{
	if (const FString* Catalogued = FOKMotionCatalogue::LabelIn(Source, bSimplified))
	{
		return *Catalogued;
	}
	return OKMotionLabelFromPhrases(Source, bSimplified);
}

FString OKMotionLabelFromPhrases(const FString& Source, bool bSimplified)
{
	if (Source.IsEmpty())
	{
		return Source;
	}
	FString Out;
	Out.Reserve(Source.Len() + 8);
	for (int32 At = 0; At < Source.Len();)
	{
		const FPhrase* Hit = nullptr;
		if (const auto* Candidates = PhraseIndex().Find(Source[At]))
		for (const FPhrase* Phrase : *Candidates)
		{
			if (At + Phrase->JaLen <= Source.Len()
				&& FCString::Strncmp(&Source[At], Phrase->Ja, Phrase->JaLen) == 0)
			{
				Hit = Phrase;
				break;
			}
		}
		if (Hit)
		{
			Out += bSimplified ? Hit->Cn : Hit->Zh;
			At += Hit->JaLen;
		}
		else
		{
			Out.AppendChar(Source[At]);
			++At;
		}
	}
	return Out;
}

#if WITH_DEV_AUTOMATION_TESTS
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKMotionTranslationIndexTest, "OpenKoikatsu.Motion.TranslationIndex", EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKMotionTranslationIndexTest::RunTest(const FString&)
{
	// Independent pre-index algorithm is the behavioral oracle. Exercise every
	// authored phrase, suffix/prefix boundaries and overlapping concatenations.
	// Asks for a reading by name rather than through OKReaderLanguage(): what this test checks is that the index
	// applies the table the same way the plain scan does, and that must not depend on the language last chosen in
	// the reader (it did, and the test failed in English for that reason alone -- 2026-12-01).
	const auto Reference = [](const FString& Source, bool bSimplified)
	{
		FString Out;
		for (int32 At=0; At<Source.Len();)
		{
			const FPhrase* Hit = nullptr;
			for (const FPhrase& Phrase : GPhrases)
				if (At+Phrase.JaLen<=Source.Len() && FCString::Strncmp(&Source[At], Phrase.Ja, Phrase.JaLen)==0) { Hit=&Phrase; break; }
			if (Hit) { Out+=bSimplified?Hit->Cn:Hit->Zh; At+=Hit->JaLen; }
			else { Out.AppendChar(Source[At]); ++At; }
		}
		return Out;
	};
	int32 Count=0;
	for (const FPhrase& Phrase : GPhrases)
	{
		for (const FString& Source : {FString(Phrase.Ja), FString(TEXT("studio/00.unity3d / "))+Phrase.Ja+TEXT(" 😃 ?"), FString(Phrase.Ja)+GPhrases[0].Ja})
		{
			for (const bool bSimplified : {false, true})
			{
				TestEqual(TEXT("Indexed translation matches authored longest-first oracle"),
					OKMotionLabelDisplayIn(Source, bSimplified), Reference(Source, bSimplified));
				++Count;
			}
		}
	}
	TestEqual(TEXT("Empty label unchanged"), OKMotionLabelDisplayIn(TEXT(""), false), FString());
	TestEqual(TEXT("ASCII source identity unchanged"), OKMotionLabelDisplayIn(TEXT("studio/anime/00.unity3d"), false), FString(TEXT("studio/anime/00.unity3d")));
	AddInfo(FString::Printf(TEXT("Motion translation index oracle cases=%d"), Count));
	return true;
}

// The third column must be a Simplified reading, not a copy of the Traditional one. The characters it checks are
// derived from this table, not written by hand: a character that appears in some Zh and in no Cn at all is one this
// table itself says is Traditional-only, so finding it inside a Cn means that row was copied over. Negative test
// (2026-12-01): copying 後入 into one Cn makes this fail and names the row.
IMPLEMENT_SIMPLE_AUTOMATION_TEST(FOKMotionSimplifiedColumnTest, "OpenKoikatsu.Motion.SimplifiedColumn", EAutomationTestFlags::EditorContext | EAutomationTestFlags::EngineFilter)
bool FOKMotionSimplifiedColumnTest::RunTest(const FString&)
{
	// Derived once from this table (the characters some Zh uses and no Cn does) and then written down, NOT
	// recomputed here: computing it from the table would make a copied row remove its own characters from the set
	// and the check would pass on exactly the mistake it looks for (tried, 2026-12-01). Regenerate when the table
	// grows a word whose Traditional form is not here yet.
	static const TCHAR* TraditionalOnlyChars = TEXT("來側備傳儀內別劇劍動勢厭參單嘖噠噴圓團報場塗墊壓夾嬌學寫對導屍屜廁張強彈後恥惡惱愛應懶戰戲戶掃掙掛換揮撐撫擊擲時書會東柵槍樁樂橋機櫃欄殭殺殼氣涼準溫潑澆灘烏煩熱牆牽狀環畫發睪確禦種筆節籃網緊線練習翹聖聲聽腳臉與萬著藝螢衝裝親覺觀討記話認誕說調讀變豎貝販貼賣進遊過選邊釣鋼鎌長開陰陽隊雙離頭頰風飲餓騎驚體髮鬆鬥鬧魚鯨鳥鷹麗龜");
	TSet<TCHAR> TraditionalOnly;
	for (const TCHAR* C = TraditionalOnlyChars; *C; ++C) TraditionalOnly.Add(*C);
	TestTrue(TEXT("The table has Traditional-only characters to check against"), TraditionalOnly.Num() > 100);
	for (const FPhrase& Phrase : GPhrases)
	{
		for (const TCHAR* C = Phrase.Cn; *C; ++C)
			if (TraditionalOnly.Contains(*C))
			{
				AddError(FString::Printf(TEXT("Simplified reading of \"%s\" keeps the Traditional %c: %s"),
					Phrase.Ja, *C, Phrase.Cn));
				break;
			}
	}
	AddInfo(FString::Printf(TEXT("Traditional-only characters: %d"), TraditionalOnly.Num()));
	return true;
}
#endif
