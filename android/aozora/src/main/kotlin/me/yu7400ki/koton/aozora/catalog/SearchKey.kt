package me.yu7400ki.koton.aozora.catalog

import java.text.Normalizer
import java.util.Locale

/**
 * Returns the form of [text] in which the catalog and the search terms are compared.
 *
 * It has hiragana in place of katakana, large kana in place of small ones, the characters of today in place of the old
 * ones, and only letters and digits.
 */
fun searchKey(text: String): String {
    val normalized = Normalizer.normalize(text, Normalizer.Form.NFKC).lowercase(Locale.ROOT)
    val key = StringBuilder(normalized.length)
    var index = 0
    while (index < normalized.length) {
        val character = normalized.codePointAt(index)
        index += Character.charCount(character)
        if (character in ITERATION_MARKS) {
            if (key.isNotEmpty()) key.appendCodePoint(key.codePointBefore(key.length))
        } else if (Character.isLetterOrDigit(character)) {
            val hiragana = if (character in KATAKANA) character - KATAKANA_TO_HIRAGANA else character
            key.appendCodePoint(REPLACEMENTS[hiragana] ?: hiragana)
        }
    }
    return key.toString()
}

/** Returns the form of [reading] in the order of the lists, which is that of a [searchKey] without voicing marks. */
fun sortKey(reading: String): String =
    searchKey(Normalizer.normalize(reading, Normalizer.Form.NFD).filterNot { it == '\u3099' || it == '\u309A' })

/** Returns [key] without the characters that are often left out or added by mistake, as in 坊ちゃん for 坊っちゃん. */
fun looseKey(key: String): String = key.filterNot { it == 'つ' || it == 'ー' }

private val ITERATION_MARKS = "ゝゞヽヾ々".map { it.code }
private val KATAKANA = 'ァ'.code..'ヶ'.code
private const val KATAKANA_TO_HIRAGANA = 'ァ'.code - 'ぁ'.code

private const val KANA = "ぁあ ぃい ぅう ぇえ ぉお ゕか ゖけ っつ ゃや ゅゆ ょよ ゎわ ゐい ゑえ"

/** The old forms in the table of the kanji for common use, each before the form of today. */
private const val OLD_FORMS =
    "亞亜 惡悪 壓圧 圍囲 醫医 爲為 壹壱 隱隠 榮栄 營営 衞衛 驛駅 圓円 鹽塩 緣縁 艷艶 應応 歐欧 毆殴 櫻桜 奧奥 橫横 " +
        "溫温 穩穏 假仮 價価 畫画 會会 繪絵 壞壊 懷懐 擴拡 殼殻 覺覚 學学 嶽岳 樂楽 罐缶 卷巻 陷陥 勸勧 寬寛 關関 歡歓 " +
        "觀観 氣気 歸帰 僞偽 戲戯 犧犠 舊旧 據拠 擧挙 虛虚 峽峡 挾挟 敎教 强強 鄕郷 曉暁 區区 驅駆 勳勲 薰薫 徑径 莖茎 " +
        "惠恵 揭掲 溪渓 經経 螢蛍 輕軽 繼継 鷄鶏 藝芸 擊撃 缺欠 硏研 縣県 儉倹 劍剣 險険 圈圏 檢検 獻献 權権 顯顕 驗験 " +
        "嚴厳 戶戸 吳呉 娛娯 廣広 效効 恆恒 黃黄 鑛鉱 號号 國国 黑黒 碎砕 濟済 齋斎 劑剤 雜雑 參参 棧桟 蠶蚕 慘惨 贊賛 " +
        "殘残 絲糸 齒歯 兒児 辭辞 濕湿 實実 寫写 釋釈 壽寿 收収 從従 澁渋 獸獣 縱縦 肅粛 處処 敍叙 尙尚 將将 稱称 涉渉 " +
        "燒焼 證証 奬奨 條条 狀状 乘乗 淨浄 剩剰 疊畳 繩縄 壤壌 孃嬢 讓譲 釀醸 觸触 囑嘱 眞真 寢寝 愼慎 盡尽 圖図 粹粋 " +
        "醉酔 穗穂 隨随 髓髄 樞枢 數数 瀨瀬 聲声 齊斉 淸清 靜静 稅税 竊窃 攝摂 說説 絕絶 專専 淺浅 戰戦 踐践 錢銭 潛潜 " +
        "纖繊 禪禅 雙双 壯壮 爭争 莊荘 搜捜 插挿 巢巣 曾曽 瘦痩 裝装 總総 騷騒 藏蔵 臟臓 卽即 屬属 續続 墮堕 對対 體体 " +
        "帶帯 滯滞 臺台 瀧滝 擇択 澤沢 脫脱 擔担 單単 膽胆 團団 斷断 彈弾 遲遅 癡痴 蟲虫 晝昼 鑄鋳 廳庁 徵徴 聽聴 敕勅 " +
        "鎭鎮 遞逓 鐵鉄 點点 轉転 傳伝 燈灯 當当 黨党 盜盗 稻稲 鬭闘 德徳 獨独 讀読 屆届 貳弐 惱悩 腦脳 霸覇 拜拝 廢廃 " +
        "賣売 麥麦 發発 髮髪 拔抜 蠻蛮 祕秘 濱浜 甁瓶 拂払 佛仏 倂併 竝並 邊辺 變変 辨弁 瓣弁 辯弁 步歩 寶宝 豐豊 襃褒 " +
        "飜翻 每毎 萬万 滿満 默黙 彌弥 譯訳 藥薬 與与 豫予 餘余 譽誉 搖揺 樣様 謠謡 來来 賴頼 亂乱 覽覧 龍竜 兩両 獵猟 " +
        "綠緑 淚涙 壘塁 禮礼 勵励 靈霊 齡齢 曆暦 歷歴 戀恋 爐炉 勞労 樓楼 錄録 灣湾"

/** Other forms of the same characters, each before the more common one. */
private const val VARIANTS =
    "鷗鴎 冨富 濹墨 嶋島 嶌島 邉辺 髙高 﨑崎 嵜崎 峯峰 槇槙 遙遥 瑤瑶 檜桧 萠萌 凜凛 淵渕 廐厩 壷壺 蠟蝋 頰頬 摑掴 嚙噛 " +
        "瀆涜 囊嚢 繫繋 禱祷 醬醤 蟬蝉 屛屏 噓嘘 蔣蒋 簞箪 塡填 剝剥 俠侠 鹼鹸 顚顛 軀躯 啞唖 靱靭 麴麹 潑溌 醱醗"

private val REPLACEMENTS: Map<Int, Int> =
    listOf(KANA, OLD_FORMS, VARIANTS).flatMap { it.split(' ') }.associate { pair ->
        pair.codePointAt(0) to pair.codePointBefore(pair.length)
    }
