package me.yu7400ki.koton.aozora.text

import java.nio.charset.Charset

/**
 * Returns the text of a file, which is in Shift_JIS.
 *
 * The charset with all characters of the files takes the dash, the wave dash, and the double line for other signs that
 * look like them. The result has those that Japanese texts have.
 */
fun decodeText(bytes: ByteArray): String = String(bytes, Charset.forName("windows-31j"))
    .replace('\u2015', '\u2014')
    .replace('\uFF5E', '\u301C')
    .replace('\u2225', '\u2016')

/** The lines of a file without the title and the explanation of the notations, which stand before the text. */
internal class FileParts(val body: List<String>, val colophon: List<String>) {
    companion object {
        private const val END_OF_TEXT = "［＃本文終わり］"
        private val startOfColophon = Regex("^(底本|定本|底本の親本|青空文庫(収録|作成)ファイル)[：:]")

        fun of(text: String): FileParts {
            val lines = text.split("\r\n", "\n", "\r")
            val start = startOfBody(lines)
            val end = (start until lines.size).firstOrNull { isEndOfBody(lines, it) } ?: lines.size
            return FileParts(
                body = lines.subList(start, end).dropLastWhile { it.isBlank() },
                colophon =
                    lines
                        .drop(end)
                        .filter { it != END_OF_TEXT }
                        .dropWhile { it.isBlank() }
                        .dropLastWhile { it.isBlank() }
            )
        }

        /** The title and the names end at the first blank line. The explanation stands between two lines of `-`. */
        private fun startOfBody(lines: List<String>): Int {
            val rest = lines.withIndex().dropWhile { it.value.isNotBlank() }.dropWhile { it.value.isBlank() }
            val first = rest.firstOrNull() ?: return lines.size
            if (!first.value.startsWith("-----")) return first.index
            val rule = rest.drop(1).firstOrNull { it.value.startsWith("-----") } ?: return first.index
            val next = rule.index + 1
            return if (lines.getOrNull(next)?.isBlank() == true) next + 1 else next
        }

        private fun isEndOfBody(lines: List<String>, index: Int): Boolean = lines[index] == END_OF_TEXT ||
            (startOfColophon.containsMatchIn(lines[index]) && lines.getOrNull(index - 1).isNullOrBlank())
    }
}
