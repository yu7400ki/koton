package me.yu7400ki.koton.aozora.text

import java.io.File
import java.nio.charset.Charset
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.TextRun

internal val characters: CharacterTables by lazy {
    val folder = File("src/main/assets/characters")
    CharacterTables(folder.resolve("jisx0213.tsv").reader(), folder.resolve("accents.tsv").reader())
}

/** Reads a file with [lines] after its title. An annotation that is not known fails the test. */
internal fun read(
    vararg lines: String,
    density: Float = 1f,
    isContinuous: Boolean = false,
    imageSize: (String) -> ImageSize? = { null },
    onUnknownAnnotation: (String) -> Unit = { throw AssertionError("The annotation $it is not known.") }
): Book {
    val text = (listOf("見本の題", "見本太郎", "") + lines).joinToString("\r\n")
    val bytes = text.toByteArray(Charset.forName("windows-31j"))
    return readBook(
        bytes,
        characters,
        density = density,
        isContinuous = isContinuous,
        imageSize = imageSize,
        onUnknownAnnotation = onUnknownAnnotation
    )
}

/** Returns a line for each block of the document of a file with [lines]. */
internal fun describe(vararg lines: String): List<String> = read(*lines).document.describe()

/**
 * Returns a line for each block. A paragraph has the parts of its format that are not the default in `[]` before its
 * text. In the text, `base《ruby》` is a ruby, and `{look:text}` are characters with another look. After `<end 1.0>`, the
 * text stands at the end of the line.
 */
internal fun Document.describe(): List<String> = blocks.map { block ->
    when (block) {
        is Block.Paragraph -> block.describe()
        is Block.Image -> "image ${block.key} ${block.width}x${block.height} ${block.description}"
        is Block.Table -> "frame " + block.cell(0, 0)!!.paragraph.describe()
        is Block.PageBreak -> "page break"
        else -> error("no description of $block")
    }
}

private fun Block.Paragraph.describe(): String {
    val heading = heading?.let { "heading ${it.level}" + if (it.end < text.length) " to ${it.end}" else "" }
    val format = listOfNotNull(heading, caption?.toString()) + format.describe()
    val marks = noteMarks.associate { it.offset to "(${it.text}${it.note})" }
    val ends = endAlignments.associate { it.offset to "<end ${it.indent}>" }
    val content =
        runs.joinToString("") { run ->
            val base = (run.start until run.end).joinToString("") { ends[it].orEmpty() + text[it] }
            run.describe(base) + marks[run.end].orEmpty()
        }
    return (if (format.isEmpty()) "" else "[${format.joinToString()}] ") + content.replace("\n", "|")
}

private fun ParagraphFormat.describe(): List<String> = listOfNotNull(
    font,
    "scale $scale".takeIf { scale != 1f },
    lineSpan?.let { "$it lines" },
    "indent $indent".takeIf { indent != 0f },
    "end $endIndent".takeIf { endIndent != 0f },
    "first $firstIndent".takeIf { firstIndent != 0f },
    "rest $restIndent".takeIf { restIndent != 0f },
    alignment?.let { "to $it" },
    "cut in".takeIf { isCutIn },
    "after $linesBefore".takeIf { linesBefore != 0 }
)

private fun TextRun.describe(text: String): String {
    val look =
        listOfNotNull(
            font,
            "scale $scale".takeIf { scale != 1f },
            emphasis,
            underline,
            scriptPosition,
            orientation,
            "Warichu".takeIf { isWarichu },
            images.values.singleOrNull()?.let { "image ${it.key}" }
        )
    val base = text + ruby?.let { "《${it.text}》" }.orEmpty()
    return if (look.isEmpty()) base else "{${look.joinToString()}:$base}"
}
