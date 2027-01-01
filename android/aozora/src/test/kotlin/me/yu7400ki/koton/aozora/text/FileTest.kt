package me.yu7400ki.koton.aozora.text

import java.nio.charset.Charset
import me.yu7400ki.koton.Block
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FileTest {
    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }

    private fun read(text: String) = readBook(text.toByteArray(Charset.forName("windows-31j")), characters)

    @Test
    fun takesOneCharacterForTheCodesThatConvertersDifferIn() {
        assertEquals("\u2014", decodeText(bytes(0x81, 0x5C)))
        assertEquals("\u301C", decodeText(bytes(0x81, 0x60)))
        assertEquals("\u2016", decodeText(bytes(0x81, 0x61)))
        assertEquals("\uFF0D", decodeText(bytes(0x81, 0x7C)))
    }

    @Test
    fun leavesOutTheTitleAndTheExplanation() {
        val rule = "-".repeat(55)
        val text = "題\r\n―副題―\r\n作者\r\n\r\n$rule\r\n【記号について】\r\n\r\n《》：ルビ\r\n$rule\r\n\r\n　本文\r\n"
        assertEquals(listOf("　本文"), read(text).document.describe())
    }

    @Test
    fun startsWithTheTitleAsOneBlock() {
        val bytes = "題\r\n作者\r\n\r\n　本文".toByteArray(Charset.forName("windows-31j"))
        val document = readBook(bytes, characters, BookTitle("題", "副題", "作者")).document
        assertEquals(listOf("題\n副題\n作者", "　本文"), document.blocks.map { (it as Block.Paragraph).text })
    }

    @Test
    fun readsAFileWithoutTheExplanation() {
        assertEquals(listOf("　本文", "二行目"), read("題\n作者\n\n　本文\n二行目").document.describe())
    }

    @Test
    fun takesTheLinesAboutTheSourceApart() {
        val colophon = "底本：「本」出版社\r\n入力：※［＃「てへん＋劣」、第3水準1-84-77］田\r\n\r\n青空文庫作成ファイル：\r\n説明\r\n\r\n"
        val book = read("題\r\n作者\r\n\r\n本文\r\n\r\n\r\n$colophon")
        assertEquals(listOf("本文"), book.document.describe())
        assertEquals(listOf("底本：「本」出版社", "入力：挘田", "", "青空文庫作成ファイル：", "説明"), book.colophon)
    }

    @Test
    fun startsTheLinesAboutTheSourceAtTheirFirstLine() {
        val afterMark = read("題\r\n作者\r\n\r\n本文\r\n\r\n［＃本文終わり］\r\nThis is a translation.\r\n青空文庫収録ファイル：\r\n説明")
        assertEquals(listOf("This is a translation.", "青空文庫収録ファイル：", "説明"), afterMark.colophon)
        assertEquals(listOf("青空文庫収録ファイル：", "説明"), read("題\r\n作者\r\n\r\n本文\r\n\r\n青空文庫収録ファイル：\r\n説明").colophon)
    }

    @Test
    fun keepsALineOfTheTextThatLooksLikeTheSource() {
        val book = read("題\r\n作者\r\n\r\n彼は手帳を見た。\r\n底本：見本\r\nと書いてある。")
        assertEquals(3, book.document.blocks.size)
        assertTrue(book.colophon.isEmpty())
    }

    @Test
    fun readsAFileWithNothingAfterTheTitle() {
        assertEquals(emptyList<String>(), read("題\r\n作者\r\n").document.describe())
        assertEquals(emptyList<String>(), read("").document.describe())
    }
}
