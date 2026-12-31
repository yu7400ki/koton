package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.Block
import org.junit.Assert.assertEquals
import org.junit.Test

class BlocksTest {
    @Test
    fun startsAParagraphWithEachLine() {
        assertEquals(
            listOf("　甲", "[after 1] 　乙", "[after 5] 丙"),
            describe("　甲", "", "　乙", "", "", "", "", "", "", "", "丙")
        )
    }

    @Test
    fun putsLinesInFromTheStart() {
        assertEquals(listOf("[indent 3.0] 甲", "乙"), describe("［＃３字下げ］甲", "乙"))
        assertEquals(
            listOf("[indent 2.0] 甲", "[indent 4.0] 乙", "[indent 2.0] 丙", "丁"),
            describe("［＃ここから２字下げ］", "甲", "［＃４字下げ］乙", "丙", "［＃ここで字下げ終わり］", "丁")
        )
        assertEquals(listOf("[indent 8.0] 甲"), describe("［＃２０字下げ］甲"))
        assertEquals(listOf("[indent 1.0, rest 2.0] 甲"), describe("［＃ここから１字下げ、折り返して３字下げ］", "甲"))
        assertEquals(listOf("[indent 1.0, first 2.0] 甲"), describe("［＃ここから３字下げ、折り返して１字下げ］", "甲"))
        assertEquals(listOf("[rest 1.0] 甲"), describe("［＃ここから改行天付き、折り返して１字下げ］", "甲"))
        assertEquals(listOf("[indent 4.0, end 2.0] 甲", "乙"), describe("［＃ここから４字下げ、地から２字上げ］", "甲", "［＃ここで字下げ終わり］", "乙"))
    }

    @Test
    fun putsLinesAtTheEnd() {
        assertEquals(listOf("<end 0.0>甲"), describe("［＃地付き］甲"))
        assertEquals(listOf("<end 3.0>甲"), describe("［＃地から３字上げ］甲"))
        assertEquals(listOf("[to End] 甲", "[to End] 乙", "丙"), describe("［＃ここから地付き］", "甲", "乙", "［＃ここで地付き終わり］", "丙"))
        assertEquals(listOf("[end 2.0, to End] 甲", "丙"), describe("［＃ここから地から２字上げ］", "甲", "［＃ここで字上げ終わり］", "丙"))
    }

    @Test
    fun putsTheEndOfALineAtTheEnd() {
        assertEquals(
            listOf("[indent 2.0] 本文《ほんぶん》<end 1.0>署名《しょめい》", "次"),
            describe("［＃２字下げ］本文《ほんぶん》［＃地から１字上げ］署名《しょめい》", "次")
        )
        assertEquals(listOf("甲<end 5.0>乙<end 0.0>丙"), describe("甲［＃地から５字上げ］乙［＃地付き］丙"))
        assertEquals(listOf("甲<end 8.0>乙"), describe("甲［＃地から２０字上げ］乙"))
        assertEquals(listOf("甲乙"), describe("甲乙［＃地付き］"))
    }

    @Test
    fun putsATextAfterAHeadingAtTheEnd() {
        val expected = "[heading 2 to 1, 3 lines, indent 2.0] {bold, scale 1.25:序}<end 3.0>著者《ちょしゃ》"
        assertEquals(listOf(expected), describe("［＃２字下げ］序［＃「序」は中見出し］［＃地から３字上げ］著者《ちょしゃ》"))
        assertEquals(
            listOf("[heading 2, bold, scale 1.25, 3 lines] <end 0.0>序"),
            describe("［＃地付き］序［＃「序」は中見出し］")
        )
        assertEquals(
            listOf("[heading 2, bold, scale 1.25, 3 lines] 序|<end 1.0>著者"),
            describe("［＃ここから中見出し］", "序", "［＃地から１字上げ］著者", "［＃ここで中見出し終わり］")
        )
        assertEquals(
            listOf("[heading 3, bold, cut in] 序", "本文<end 1.0>著者"),
            describe("序［＃「序」は窓小見出し］　本文［＃地から１字上げ］著者")
        )
    }

    @Test
    fun startsAWordAtTheEndOfTheLine() {
        assertEquals(listOf("七日<end 0.0>例文《れいぶん》"), describe("七日［＃地付き］例文《れいぶん》"))
    }

    @Test
    fun readsHeadings() {
        val expected =
            listOf(
                "[heading 1, bold, scale 1.5, 4 lines] 甲",
                "[heading 2, bold, scale 1.25, 3 lines] 乙",
                "[heading 3, bold, 2 lines] 丙"
            )
        assertEquals(expected, describe("甲［＃「甲」は大見出し］", "乙［＃「乙」は中見出し］", "丙［＃「丙」は小見出し］"))
        assertEquals(expected, describe("［＃大見出し］甲［＃大見出し終わり］", "［＃中見出し］乙［＃中見出し終わり］", "［＃小見出し］丙［＃小見出し終わり］"))
        assertEquals(
            listOf("[heading 1, bold, scale 1.5, 4 lines, indent 2.0] 一章　春"),
            describe("［＃２字下げ］一章　春［＃「一章　春」は大見出し］")
        )
        assertEquals(
            listOf("[heading 2, bold, scale 1.25, 3 lines, after 1] 甲《こう》|乙《おつ》", "丙"),
            describe("序", "", "［＃ここから中見出し］", "甲《こう》", "乙《おつ》", "［＃ここで中見出し終わり］", "丙").drop(1)
        )
    }

    @Test
    fun readsHeadingsBesideTheText() {
        assertEquals(listOf("[heading 2 to 1] {bold:甲}　本文《ほんぶん》"), describe("甲［＃「甲」は同行中見出し］　本文《ほんぶん》"))
        assertEquals(listOf("[heading 3, bold, cut in] 甲", "本文《ほんぶん》"), describe("［＃窓小見出し］甲［＃窓小見出し終わり］　本文《ほんぶん》"))
        assertEquals(listOf("[heading 2, bold, cut in] 一　甲", "本文"), describe("一　甲［＃「甲」は窓中見出し］　本文"))
        assertEquals(listOf("[heading 2, bold, cut in] 甲", "本文"), describe("甲［＃「甲」は窓中見出し］　本文"))
    }

    @Test
    fun changesTheLookOfLines() {
        assertEquals(listOf("[bold] 甲", "乙"), describe("［＃ここから太字］", "甲", "［＃ここで太字終わり］", "乙"))
        assertEquals(listOf("[scale 1.4] 甲", "乙"), describe("［＃ここから２段階大きな文字］", "甲", "［＃ここで大きな文字終わり］", "乙"))
        assertEquals(listOf("{Sesame:甲}", "乙"), describe("［＃ここから傍点］", "甲", "［＃ここで傍点終わり］", "乙"))
        for (name in listOf("横組み", "横書き", "斜体", "２０字詰め", "２段組み")) {
            assertEquals(listOf("甲", "乙"), describe("［＃ここから$name］", "甲", "［＃ここで${name.trimStart('２', '０')}終わり］", "乙"))
        }
    }

    @Test
    fun startsPages() {
        for (name in listOf("改ページ", "改丁", "改見開き", "改段")) {
            assertEquals(listOf("甲", "page break", "乙"), describe("甲", "", "［＃$name］", "乙"))
        }
    }

    @Test
    fun framesLines() {
        assertEquals(
            listOf("frame 甲《こう》|{Sesame:乙}", "丙"),
            describe("［＃ここから罫囲み］", "甲《こう》", "乙［＃「乙」に傍点］", "［＃ここで罫囲み終わり］", "丙")
        )
        assertEquals(
            listOf("frame 甲<end 0.0>乙|<end 3.0>丙"),
            describe("［＃ここから罫囲み］", "甲［＃地付き］乙", "［＃地から３字上げ］丙", "［＃ここで罫囲み終わり］")
        )
    }

    @Test
    fun endsAFrameWithTheAnnotationThatOpenedIt() {
        val expected = listOf("前", "frame RESTAURANT|西洋料理店", "後", "[indent 2.0] 次")
        for (end in listOf("字下げ", "罫囲み", "字下げ、横書き、罫囲み", "罫囲み、字下げ")) {
            assertEquals(
                end,
                if ("字下げ" in end) expected else expected.map { it.replace("後", "[indent 4.0] 後") },
                describe(
                    "前",
                    "［＃ここから４字下げ、横書き、罫囲み］",
                    "RESTAURANT",
                    "西洋料理店",
                    "［＃ここで${end}終わり］",
                    "後",
                    "［＃２字下げ］次"
                )
            )
        }
    }

    @Test
    fun keepsAFrameAroundLinesThatAreSetIn() {
        assertEquals(
            listOf("frame 甲|乙|丙"),
            describe("［＃ここから罫囲み］", "甲", "［＃ここから２字下げ］", "乙", "［＃ここで字下げ終わり］", "丙", "［＃ここで罫囲み終わり］")
        )
    }

    @Test
    fun putsHeadingsWithinAFrame() {
        val lines = arrayOf("［＃ここから罫囲み］", "甲", "［＃ここから小見出し］", "乙", "［＃ここで小見出し終わり］", "丙", "［＃ここで罫囲み終わり］")
        assertEquals(listOf("frame 甲|乙|丙"), describe(*lines))
    }

    @Test
    fun dividesAFrameWhereAnImageStands() {
        val lines = arrayOf("［＃ここから罫囲み］", "甲", "［＃花の図（a.png）入る］", "乙", "［＃ここで罫囲み終わり］")
        val document = read(*lines, imageSize = { ImageSize(100, 100) }).document
        assertEquals(listOf("frame 甲", "image a.png 100.0x100.0 花の図", "frame 乙"), document.describe())
    }

    @Test
    fun putsLinesInTheMiddleOfAPage() {
        val lines = arrayOf("［＃ページの左右中央］", "［＃３字下げ］甲", "", "［＃５字下げ］乙", "［＃改丁］", "丙")
        assertEquals(listOf("[999 lines, indent 3.0] 甲||乙", "page break", "丙"), describe(*lines))
        val continuous = read(*lines, isContinuous = true).document
        assertEquals(listOf("[indent 3.0] 甲||乙", "page break", "丙"), continuous.describe())
        assertEquals(
            listOf("[heading 1, bold, scale 1.5, 4 lines] 甲", "乙"),
            describe("［＃ページの左右中央］", "甲［＃「甲」は大見出し］", "乙")
        )
    }

    @Test
    fun putsAHeadingInTheMiddleOfAPage() {
        assertEquals(
            listOf("[heading 1, bold, scale 1.5, 999 lines, indent 3.0] 甲", "page break", "乙"),
            describe("［＃ページの左右中央］", "", "［＃３字下げ］甲［＃「甲」は大見出し］", "［＃改丁］", "乙")
        )
        val lines =
            arrayOf("［＃ここからページの左右中央］", "［＃ここから大見出し］", "甲", "　　（乙）", "［＃ここで大見出し終わり］", "［＃改丁］")
        assertEquals(listOf("[heading 1, bold, scale 1.5, 999 lines] 甲|　　（乙）", "page break"), describe(*lines))
        assertEquals(
            listOf("[heading 1, bold, scale 1.5, 4 lines] 甲|　　（乙）", "page break"),
            read(*lines, isContinuous = true).document.describe()
        )
        assertEquals(
            listOf("[999 lines] <end 0.0>甲", "page break"),
            describe("［＃ページの左右中央］", "［＃地付き］甲", "［＃改丁］")
        )
        assertEquals(
            listOf("[999 lines] 甲<end 0.0>乙|<end 0.0>丙", "page break"),
            describe("［＃ページの左右中央］", "甲［＃地付き］乙", "［＃地付き］丙", "［＃改丁］")
        )
    }

    @Test
    fun putsImagesBetweenParagraphs() {
        val sizes =
            mapOf(
                "fig1.png" to ImageSize(640, 320),
                "fig2.png" to ImageSize(100, 100),
                "fig3.png" to ImageSize(80, 60)
            )
        val document =
            read(
                "［＃机の上の図（fig1.png、横320×縦240）入る］",
                "机《つくえ》の上［＃「机の上」はキャプション］",
                "［＃「鉛筆」のキャプション付きの図（fig2.png、横100×縦100）入る］",
                "［＃ここからキャプション］",
                "鉛筆",
                "十七センチ",
                "［＃ここでキャプション終わり］",
                "前［＃花の図（fig3.png）入る］後",
                density = 2f,
                imageSize = sizes::get
            ).document
        assertEquals(
            listOf(
                "image fig1.png 640.0x320.0 机の上の図",
                "[OfPrevious, scale 0.8] 机《つくえ》の上",
                "image fig2.png 200.0x200.0 「鉛筆」のキャプション付きの図",
                "[OfPrevious, scale 0.8] 鉛筆|十七センチ",
                "image fig3.png 160.0x120.0 花の図",
                "前後"
            ),
            document.describe()
        )
    }

    @Test
    fun putsSmallImagesInTheLine() {
        val line = "甲［＃矢印の図（a.png、横24×縦24）入る］乙※［＃丸に見（b.png、横200×縦200）］丙"
        val document = read(line, imageSize = { ImageSize(24, 24) }).document
        assertEquals(listOf("甲{image a.png:〓}乙{image b.png:〓}丙"), document.describe())
    }

    @Test
    fun describesImagesThatTheWorkComesWithout() {
        val document = read("［＃机の図（fig1.png、横320×縦240）入る］", "甲※［＃丸に見（b.png、横20×縦20）］").document
        assertEquals(listOf("[scale 0.8] 机の図", "甲〓(＊0)"), document.describe())
        assertEquals("〓　丸に見", (document.notes.single().blocks.single() as Block.Paragraph).text)
    }

    @Test
    fun closesWhatTheFileLeavesOpen() {
        val lines = arrayOf("［＃ここから中見出し］", "甲", "［＃ここから中見出し］", "乙", "［＃ここで中見出し終わり］")
        val heading = "[heading 2, bold, scale 1.25, 3 lines]"
        val open = mutableListOf<String>()
        val blocksOf = { file: Array<String> -> read(*file, onUnknownAnnotation = open::add).document.describe() }
        assertEquals(listOf("$heading 甲", "$heading 乙"), blocksOf(lines))
        assertEquals(listOf("$heading 甲"), blocksOf(arrayOf("［＃ここから中見出し］", "甲")))
        assertEquals(listOf("frame 甲"), blocksOf(arrayOf("［＃ここから罫囲み］", "甲", "［＃改ページ］")).take(1))
        assertEquals(listOf("frame 甲"), blocksOf(arrayOf("［＃ここから罫囲み］", "［＃ここからキャプション］", "甲", "［＃ここで罫囲み終わり］")))
        assertEquals(listOf("甲"), blocksOf(arrayOf("［＃ページの左右中央］", "［＃改ページ］", "甲")).takeLast(1))
        assertEquals(listOf("ここから中見出し", "ここから中見出し", "ここから罫囲み", "ここからキャプション"), open)
    }
}
