package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.Block
import org.junit.Assert.assertEquals
import org.junit.Test

class LineTest {
    private fun textOf(line: String) = describe(line).single()

    private fun rubyBasesOf(line: String): List<String> {
        val paragraph = read(line).document.blocks.single() as Block.Paragraph
        return paragraph.runs.filter { it.ruby != null }.map { paragraph.text.substring(it.start, it.end) }
    }

    @Test
    fun givesARubyToTheCharactersOfOneKindBeforeIt() {
        assertEquals("朝の校正室《こうせいしつ》", textOf("朝の校正室《こうせいしつ》"))
        assertEquals("青いノート《のおと》", textOf("青い｜ノート《のおと》"))
        assertEquals("青いノート《のおと》", textOf("青いノート《のおと》"))
        assertEquals("見る人々《ひとびと》", textOf("見る人々《ひとびと》"))
        assertEquals("第Ａ１《エーいち》", textOf("第Ａ１《エーいち》"))
        assertEquals("甲《こう》乙《おつ》", textOf("甲《こう》乙《おつ》"))
        assertEquals("挘《ろ》", textOf("※［＃「てへん＋劣」、第3水準1-84-77］《ろ》"))
    }

    @Test
    fun startsARubyWhereItIsMarked() {
        assertEquals(listOf("赤い鉛筆"), rubyBasesOf("｜赤い鉛筆《えんぴつ》"))
        assertEquals(listOf("鉛筆"), rubyBasesOf("赤い鉛筆《えんぴつ》"))
    }

    @Test
    fun putsMarksBesideCharacters() {
        val marks =
            mapOf(
                "傍点" to "Sesame", "白ゴマ傍点" to "WhiteSesame", "丸傍点" to "BlackCircle", "白丸傍点" to "WhiteCircle",
                "黒三角傍点" to "BlackTriangle", "白三角傍点" to "WhiteTriangle", "二重丸傍点" to "Bullseye",
                "蛇の目傍点" to "Fisheye", "ばつ傍点" to "Sesame", "傍線" to "Solid", "二重傍線" to "Solid", "鎖線" to "Solid",
                "破線" to "Solid", "波線" to "Solid"
            )
        for ((name, mark) in marks) {
            assertEquals("甲{$mark:乙丙}丁", textOf("甲乙丙［＃「乙丙」に$name］丁"))
            assertEquals("甲{$mark:乙丙}丁", textOf("甲乙丙［＃「乙丙」の左に$name］丁"))
            assertEquals("甲{$mark:乙丙}丁", textOf("甲［＃$name］乙丙［＃${name}終わり］丁"))
            assertEquals("甲{$mark:乙丙}丁", textOf("甲［＃左に$name］乙丙［＃左に${name}終わり］丁"))
        }
    }

    @Test
    fun changesTheLastPlaceOfTheRepeatedText() {
        assertEquals("山と{Sesame:山}と川", textOf("山と山［＃「山」に傍点］と川"))
    }

    @Test
    fun findsTheRepeatedTextUnderOtherAnnotations() {
        assertEquals("{Sesame:校了《こうりょう》}", textOf("校了《こうりょう》［＃「校了」に傍点］"))
        assertEquals(
            "{Solid:浦島}{Superscript:ノ}{Solid:子}",
            textOf("浦島［＃（ノ）］子［＃「浦島［＃（ノ）］子」に傍線］").replace("{Solid, Superscript:ノ}", "{Superscript:ノ}")
        )
        assertEquals("{Sesame:挘}", textOf("※［＃「てへん＋劣」、第3水準1-84-77］［＃「※［＃「てへん＋劣」、第3水準1-84-77］」に傍点］"))
        assertEquals("{Sesame:「甲」}", textOf("「甲」［＃「「甲」」に傍点］"))
        assertEquals("{Sesame:甲」}", textOf("甲」［＃「甲」」に傍点］"))
    }

    @Test
    fun changesTheLookOfCharacters() {
        assertEquals("{bold:甲}乙", textOf("甲［＃「甲」は太字］乙"))
        assertEquals("甲乙", textOf("甲［＃「甲」は斜体］［＃斜体］乙［＃斜体終わり］"))
        assertEquals("甲ＡＢ乙", textOf("甲ＡＢ［＃「ＡＢ」は横組み］［＃罫囲み］乙［＃罫囲み終わり］"))
        assertEquals("{scale 1.4:甲}{scale 0.88:乙}丙", textOf("甲［＃「甲」は２段階大きな文字］［＃１段階小さな文字］乙［＃小さな文字終わり］丙"))
        assertEquals("[scale 1.4] 甲", textOf("甲［＃「甲」は２段階大きな文字］"))
        assertEquals("{scale 2.0:甲}{scale 0.6:乙}丙", textOf("甲［＃「甲」は９段階大きな文字］乙［＃「乙」は９段階小さな文字］丙"))
        assertEquals("本文{Superscript:（５）}{Subscript:（６）}", textOf("本文（５）［＃「（５）」は行右小書き］（６）［＃「（６）」は行左小書き］"))
        assertEquals("m{Superscript:2}H{Subscript:2}O", textOf("m2［＃「2」は上付き小文字］H［＃下付き小文字］2［＃下付き小文字終わり］O"))
    }

    @Test
    fun appliesSeveralAnnotationsInOne() {
        assertEquals("{Superscript:甲}{Sesame:乙}", textOf("甲乙［＃「甲」は行右小書き、「乙」に傍点］"))
    }

    @Test
    fun keepsAnOpenLookAcrossLines() {
        assertEquals(listOf("甲{Sesame:乙}", "{Sesame:丙}丁"), describe("甲［＃傍点］乙", "丙［＃傍点終わり］丁"))
    }

    @Test
    fun setsCharactersAcrossTheLine() {
        assertEquals("平成{Combined:29}年{Combined:１２}月", textOf("平成29［＃「29」は縦中横］年１２［＃「１２」は縦中横］月"))
        assertEquals("何{Combined:！？}", textOf("何［＃縦中横］！？［＃縦中横終わり］"))
        assertEquals("{Combined:甲}{Combined:乙}", textOf("甲［＃「甲」は縦中横］乙［＃「乙」は縦中横］"))
        assertEquals("{Sesame, Combined:（29）}", textOf("（29）［＃「（29）」は縦中横］［＃「（29）」に傍点］"))
        assertEquals("{Combined:X}{Superscript, Combined:12}", textOf("X12［＃「12」は上付き小文字］［＃「X12」は縦中横］"))
    }

    @Test
    fun setsACharacterWithARubyAcrossTheLineOnlyAsAWhole() {
        assertEquals("{Combined:4B《しびー》}の", textOf("4B《しびー》［＃「4B」は縦中横］の"))
        assertEquals("29日《にち》", textOf("｜29日《にち》［＃「29」は縦中横］"))
    }

    @Test
    fun putsNotesInTwoSmallLines() {
        assertEquals("被官{Warichu:（家来の人）}と", textOf("被官（［＃割り注］家来の人［＃割り注終わり］）と"))
        assertEquals("（{Warichu:甲　乙}と）", textOf("（［＃割り注］甲［＃改行］乙［＃割り注終わり］と）"))
        assertEquals("{Warichu:甲}乙{Warichu:〔丙〕}", textOf("［＃割り注］甲［＃割り注終わり］乙〔［＃割り注］丙［＃割り注終わり］〕"))
    }

    @Test
    fun putsALongTextInANote() {
        val long = "〔${"い".repeat(15)}〕"
        val short = "い".repeat(16)
        for ((line, place) in listOf(
            "甲乙丙［＃「甲乙」に「$long」の注記］丁" to 2,
            "甲［＃注記付き］乙［＃「$long」の注記付き終わり］丙" to 2,
            "甲乙｜丙《へい》［＃「甲」に「$long」の注記］" to 1,
            "甲乙《おつ》丙［＃「甲乙」に「$long」の注記］" to 2
        )) {
            val document = read(line).document
            val paragraph = document.blocks.single() as Block.Paragraph
            assertEquals(line, listOf(place to "＊"), paragraph.noteMarks.map { it.offset to it.text })
            assertEquals(long, (document.notes.single().blocks.single() as Block.Paragraph).text)
        }
        assertEquals("甲乙《$short》丙", textOf("甲乙［＃「甲乙」に「$short」の注記］丙"))
        assertEquals("甲乙《$long》丙", textOf("甲乙［＃「甲乙」に「$long」のルビ］丙"))
        assertEquals("甲乙《$long》丙", textOf("甲乙《$long》丙"))
    }

    @Test
    fun putsATextBesideCharacters() {
        assertEquals("未定《みてい》", textOf("未定［＃「未定」に「みてい」のルビ］"))
        assertEquals("奥附《ママ》", textOf("奥附［＃「奥附」に「ママ」の注記］"))
        assertEquals("奥附《ママ》", textOf("奥附［＃「奥附」にママの注記］"))
        assertEquals("目次《もくじ》", textOf("目次［＃「目次」の左に「もくじ」のルビ］"))
        assertEquals("表題《ひょうだい》{Subscript:タイトル}は", textOf("表題《ひょうだい》［＃「表題」の左に「タイトル」のルビ］は"))
        assertEquals("表題《ひょうだい》{Superscript:ママ}は", textOf("表題《ひょうだい》［＃「表題」に「ママ」の注記］は"))
        assertEquals("銘々《めいめい》版面《はんづら》", textOf("［＃注記付き］銘々［＃「めいめい」の注記付き終わり］［＃左にルビ付き］版面［＃左に「はんづら」のルビ付き終わり］"))
    }

    @Test
    fun putsTheMarksOfChineseTextsAtTheSides() {
        assertEquals(
            "読{Superscript:ムコト}{Subscript:レ}書{Superscript:ヲ}見{Subscript:二}古人《こじん》書{Subscript:一}所{Subscript:一レ}求",
            textOf("読［＃（ムコト）］［＃レ］書［＃（ヲ）］見［＃二］古人《こじん》書［＃一］所［＃一レ］求")
        )
    }

    @Test
    fun putsTheMarksWithinTheCharactersOfARubyAfterThem() {
        assertEquals("可然《しかるべき》{Subscript:レ}人", textOf("｜可［＃レ］然《しかるべき》人"))
    }

    @Test
    fun leavesOutWhatTheBookHas() {
        for (annotation in listOf(
            "「甲」は底本では「申」",
            "「甲」はママ",
            "ルビの「こう」は底本では「おつ」",
            "ルビの「こう」はママ",
            "「甲」は初出では「申」",
            "５行アキは底本では４行アキ",
            "「甲」の「こう」は底本では「おつ」"
        )) {
            assertEquals("甲", textOf("甲［＃$annotation］"))
        }
    }

    @Test
    fun leavesOutAnnotationsThatAreNotKnown() {
        val unknown = mutableListOf<String>()
        val document = read("甲［＃「甲」は崩し字］乙［＃謎の注記］丙［＃「丁」に傍点］", onUnknownAnnotation = unknown::add).document
        assertEquals(listOf("甲乙丙"), document.describe())
        assertEquals(listOf("「甲」は崩し字", "「丁」に傍点", "謎の注記"), unknown)
    }
}
