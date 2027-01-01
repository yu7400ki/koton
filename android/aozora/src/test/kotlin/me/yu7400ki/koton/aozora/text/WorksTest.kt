package me.yu7400ki.koton.aozora.text

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import java.io.File
import java.nio.charset.Charset
import java.text.Normalizer
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSet
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.LoadedFont
import me.yu7400ki.koton.WritingMode
import org.junit.Assert.assertEquals
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * Reads all works in the folder of the Gradle property `aozoraTexts`, and compares their text with what remains of the
 * files without their annotations. Without the property, the test does not run.
 */
@RunWith(RobolectricTestRunner::class)
class WorksTest {
    @Test
    fun keepsTheTextOfAllWorks() {
        val folder = System.getProperty("aozora.texts")
        assumeTrue(folder != null)
        val context = ApplicationProvider.getApplicationContext<Application>()
        val source = FontSource.asset(context, "fonts/NotoSerifJP-Regular.otf")
        val font = LoadedFont.load(FontSet(source, named = mapOf(BOLD_FONT to source)))
        val frame = LayoutFrame.page(WritingMode.VerticalRl, 320f, 560f)
        val problems = mutableListOf<String>()
        val unknown = sortedMapOf<String, Int>()
        val missing = sortedMapOf<Int, Int>()
        var characterCount = 0L
        var rubyCount = 0L
        val files = File(folder!!).listFiles { file -> file.extension == "txt" }!!.sorted()
        for (file in files) {
            val bytes = file.readBytes()
            val book =
                readBook(bytes, characters, imageSize = { ImageSize(100, 100) }) {
                    unknown.merge(it, 1, Int::plus)
                    if (it.matches(groupWithoutEnd)) problems += "${file.name}: $it has no end"
                }
            val original = Original(String(bytes, Charset.forName("windows-31j")))
            original.differenceFrom(book.document)?.let { problems += "${file.name}: $it" }
            characterCount += original.characterCount
            rubyCount += original.rubies.size
            val layout = font.layOut(book.document, LayoutOptions(fontSize = 18f), frame)
            layout.missingCharacters.map { it.codePoint }.distinct().forEach { missing.merge(it, 1, Int::plus) }
        }
        println("${files.size} works, $characterCount characters, $rubyCount rubies")
        println("${unknown.size} annotations that are not known: $unknown")
        println(
            "${missing.size} characters without a glyph: ${missing.map {
                "U+%04X in %d".format(it.key, it.value)
            }}"
        )
        problems.forEach(::println)
        assertEquals(emptyList<String>(), problems)
    }
}

/** What the reader reports when a group of lines has no end. The files have these annotations with an end. */
private val groupWithoutEnd = Regex("ここから(罫囲み|キャプション|(同行|窓)?[大中小]見出し)")

/** What a file has without its annotations, which this finds with other means than the code under test. */
private class Original(file: String) {
    /** The code points that stand in the document. A gaiji is [ANY], and can be up to [MAX_GAIJI_LENGTH] of these. */
    private val expected = mutableListOf<Int>()

    /** The ruby texts, where [GAIJI] stands for a gaiji. */
    val rubies = mutableListOf<String>()
    val characterCount get() = expected.size

    init {
        val lines = file.lines()
        val rulers = lines.indices.filter { lines[it].matches(Regex("-{20,}")) }
        val start = if (rulers.size >= 2 && rulers[0] < 40) rulers[1] + 1 else lines.indexOf("") + 1
        val source = lines.lastIndexOf("［＃本文終わり］")
        val isColophon = { index: Int ->
            val isAfterBlank = lines[index - 1].isBlank()
            (isAfterBlank && lines[index].startsWith("底本：")) || lines[index].startsWith("青空文庫収録ファイル：")
        }
        val end = if (source >= start) source else (start + 1 until lines.size).first(isColophon)
        lines.subList(start, end).forEach(::add)
    }

    private fun add(line: String) {
        val text = StringBuilder()
        var index = 0
        while (index < line.length) {
            val isGaiji = line.startsWith("※［＃", index)
            if (isGaiji || line.startsWith("［＃", index)) {
                val start = index
                var depth = 0
                do {
                    if (line[index] == '［') depth += 1
                    if (line[index] == '］') depth -= 1
                    index += 1
                } while (index < line.length && (depth > 0 || line[index - 1] == '※'))
                // The comparison leaves out the brackets around letters with accents, and this gaiji is one of them.
                val isBracket = "きっこう" in line.substring(start, index)
                if (isGaiji && !isBracket) text.append(GAIJI)
            } else {
                text.append(line[index++])
            }
        }
        val ruby = Regex("《([^》]*)》")
        ruby.findAll(text).filter { it.range.first > 0 }.mapTo(rubies) { normalize(it.groupValues[1]) }
        val plain = text.replace(Regex("｜(?=.*《)"), "").replace(ruby) { if (it.range.first > 0) "" else it.value }
        plain.split(GAIJI).forEachIndexed { part, value ->
            if (part > 0) expected += ANY
            normalize(value).codePoints().forEach { expected += it }
        }
    }

    /** Returns where [document] has other characters than the file, or null. */
    fun differenceFrom(document: Document): String? {
        val actual = mutableListOf<Pair<Int, Boolean>>()
        val actualRubies = mutableListOf<String>()
        for (block in document.blocks) {
            val paragraph = block as? Block.Paragraph ?: (block as? Block.Table)?.cell(0, 0)?.paragraph ?: continue
            for (run in paragraph.runs) {
                val isInserted = run.scriptPosition != null || run.images.isNotEmpty()
                val text = normalize(paragraph.text.substring(run.start, run.end))
                text.codePoints().forEach { actual += it to isInserted }
                run.ruby?.let { actualRubies += normalize(it.text) }
            }
        }
        return differenceOfText(actual) ?: differenceOfRubies(actualRubies)
    }

    /** Follows all ways to read the characters of the document as those of the file. */
    private fun differenceOfText(actual: List<Pair<Int, Boolean>>): String? {
        // The places in the file, with the number of characters that the gaiji before has already.
        var places = setOf(0 to 0)
        for ((index, character) in actual.withIndex()) {
            val (code, isInserted) = character
            val next = mutableSetOf<Pair<Int, Int>>()
            for ((place, gaijiLength) in places) {
                if (isInserted) next += place to gaijiLength
                if (gaijiLength in 1 until MAX_GAIJI_LENGTH) next += place to gaijiLength + 1
                val wanted = expected.getOrNull(place)
                if (wanted == ANY) next += place + 1 to 1
                if (wanted == code) next += place + 1 to 0
            }
            if (next.isEmpty()) {
                return "${actual.map { it.first }.around(index)} and not ${expected.around(places.maxOf { it.first })}"
            }
            places = next
        }
        val end = places.maxOf { it.first }
        return if (end == expected.size) null else "the text is missing from ${expected.around(end)}"
    }

    /** The document can have some more rubies between those of the file, which are from annotations. */
    private fun differenceOfRubies(actual: List<String>): String? {
        var next = 0
        for ((index, ruby) in rubies.withIndex()) {
            val pattern = Regex(ruby.split(GAIJI).joinToString(".{1,$MAX_GAIJI_LENGTH}") { Regex.escape(it) })
            val candidates = actual.subList(next, minOf(next + MAX_ADDED_RUBIES + 1, actual.size))
            val found = candidates.indexOfFirst { pattern.matches(it) }
            if (found < 0) return "a ruby is missing at the end of ${rubies.subList(maxOf(index - 5, 0), index + 1)}"
            next += found + 1
        }
        return null
    }

    private fun List<Int>.around(index: Int): String = subList(maxOf(index - 10, 0), minOf(index + 10, size))
        .joinToString("", "\"", "\"") { if (it == ANY) "?" else String(Character.toChars(it)) }

    private companion object {
        const val ANY = -1
        const val GAIJI = '\uE000'
        const val MAX_GAIJI_LENGTH = 3
        const val MAX_ADDED_RUBIES = 10
        val ignored = Regex("[\\s　'`^~:&,_/@〔〕]|(?<=[a-z])\\p{Mn}")
        val ligatures = mapOf("æ" to "ae", "œ" to "oe", "ß" to "s", "ø" to "o", "ł" to "l", "đ" to "d", "ı" to "i")

        /** Leaves out what differs between a letter with an accent and its form in the files, and all spaces. */
        fun normalize(text: String): String {
            val unified =
                text.replace('\u2015', '\u2014').replace('\u2225', '\u2016').replace('\uFF5E', '\u301C')
                    .replace("／＼", "〳〵").replace("／″＼", "〴〵")
            val decomposed = Normalizer.normalize(unified, Normalizer.Form.NFKD).lowercase()
            return ligatures.entries
                .fold(decomposed) { result, (ligature, letters) -> result.replace(ligature, letters) }
                .replace(ignored, "")
        }
    }
}
