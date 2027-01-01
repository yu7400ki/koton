package me.yu7400ki.koton.aozora.text

import kotlin.random.Random
import me.yu7400ki.koton.Block
import org.junit.Assert.assertEquals
import org.junit.Test

class BrokenFilesTest {
    @Test
    fun keepsTheTextAroundNotationsInAnyOrder() = readRandomFiles(notations, isTextKept = true)

    @Test
    fun readsBracketsWithoutAPair() = readRandomFiles(notations + List(20) { halves }.flatten(), isTextKept = false)

    /** Reads files with [notations] in any order. The numbers between them must stay when [isTextKept]. */
    private fun readRandomFiles(notations: List<String>, isTextKept: Boolean) {
        val random = Random(1)
        repeat(20_000) { number ->
            var count = 100
            val text = StringBuilder()
            repeat(random.nextInt(1, 14)) {
                text.append(notations[random.nextInt(notations.size)])
                if (random.nextBoolean()) text.append("甲").append(count++).append("乙")
                if (random.nextInt(4) == 0) text.append("\r\n")
            }
            val document =
                try {
                    val imageSize = { _: String -> if (number % 2 == 0) ImageSize(30, 90) else null }
                    read(text.toString(), imageSize = imageSize, onUnknownAnnotation = {}).document
                } catch (error: Exception) {
                    throw AssertionError("The file cannot be read: $text", error)
                }
            val shown =
                document.blocks.joinToString("") {
                    ((it as? Block.Paragraph) ?: (it as? Block.Table)?.cell(0, 0)?.paragraph)?.text.orEmpty()
                }
            val numbers = Regex("甲(\\d{3})乙").findAll(shown).map { it.groupValues[1].toInt() }.toList()
            if (isTextKept) assertEquals("$text\n$shown", (100 until count).toList(), numbers)
        }
    }

    private companion object {
        val halves = listOf("《", "》", "［＃", "［＃「", "］")
        val names =
            listOf(
                "傍点", "左に傍線", "太字", "割り注", "縦中横", "横一列", "大見出し", "同行中見出し", "窓小見出し",
                "キャプション", "注記付き", "２段階大きな文字", "行右小書き"
            )
        val blocks =
            listOf("３字下げ", "３字下げ、折り返して５字下げ", "地付き", "地から２字上げ", "罫囲み", "中見出し", "キャプション", "１段階小さな文字", "太字", "傍点")
        val notations =
            names.flatMap { listOf("［＃$it］", "［＃${it}終わり］", "山［＃「山」に$it］", "山［＃「山」は$it］") } +
                blocks.flatMap { listOf("［＃ここから$it］", "［＃ここで${it}終わり］") } +
                listOf(
                    "｜", "《》", "《るび》", "｜山《やま》", "※", "］", "［＃］", "〔", "〕", "〔e'〕", "／＼", "／", "\r\n",
                    "［＃「山」に「やま」のルビ］", "［＃「山」に「」の注記］", "［＃「やま」の注記付き終わり］",
                    "［＃「山」に「やまのようにながいながいながい注記」の注記］", "［＃「」に傍点］", "［＃（）］", "［＃（ニ）］",
                    "［＃レ］", "［＃改行］", "［＃改ページ］", "［＃ページの左右中央］", "［＃０字下げ］", "［＃地付き］", "［＃地から０字上げ］", "［＃本文終わり］終",
                    "［＃図（a.png、横0×縦0）入る］", "［＃図（a.png、横300×縦200）入る］", "※［＃丸（b.png）］",
                    "※［＃「口＋世」、1-99-99］", "※［＃「口＋世」、U+FFFFFF］",
                    "※［＃「口＋世」、U+D800］", "※［＃］", "※［＃「口＋世」、1-15-9］"
                )
    }
}
