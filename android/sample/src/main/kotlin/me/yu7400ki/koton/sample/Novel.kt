package me.yu7400ki.koton.sample

import android.content.Context
import android.graphics.fonts.Font
import android.graphics.fonts.FontStyle
import android.graphics.fonts.SystemFonts
import androidx.annotation.WorkerThread
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument

class NovelChapter(val title: String, private val file: String) {
    /** What tells this chapter from the others. */
    val id: String get() = file

    @WorkerThread
    fun load(context: Context): Document =
        parse(context.assets.open("chapters/$file").bufferedReader().use { it.readText() })
}

val chapters =
    listOf(
        NovelChapter("灯台の明かり", "dialogue.txt"),
        NovelChapter("硝子工房", "ruby.txt"),
        NovelChapter("新型の探査機", "numbers.txt"),
        NovelChapter("はじめての家庭菜園", "practical.txt"),
        NovelChapter("データの保存と復元", "technical.txt")
    )

/** Characters with a ruby, or with emphasis marks when the ruby is `・`. */
private val annotation = Regex("｜([^《]+)《([^》]+)》")

/** Returns a paragraph for each line of [text]. */
private fun parse(text: String): Document = buildDocument {
    for (line in text.trimEnd().lines()) {
        paragraph {
            var start = 0
            for (match in annotation.findAll(line)) {
                text(line.substring(start, match.range.first))
                val (base, ruby) = match.destructured
                if (ruby == "・") emphasis(base) else ruby(base, ruby)
                start = match.range.last + 1
            }
            text(line.substring(start))
        }
    }
}

/** Returns the places of [query] in the paragraphs, in the order of the text. */
fun Document.search(query: String): List<PositionRange> {
    if (query.isBlank()) return emptyList()
    return blocks.flatMapIndexed { index, block ->
        val text = (block as? Block.Paragraph)?.text.orEmpty()
        Regex.fromLiteral(query)
            .findAll(text)
            .map { PositionRange(TextPosition(index, it.range.first), TextPosition(index, it.range.last + 1)) }
            .toList()
    }
}

/** Returns the Japanese font of the device, with serifs when it has one, or the font of the examples. */
@WorkerThread
fun loadDeviceFont(context: Context): FontSource {
    val fonts = SystemFonts.getAvailableFonts().filter {
        // Another font for Japanese has only historical kana.
        it.supportsJapanese && "CJK" in it.file?.name.orEmpty() &&
            it.style == FontStyle(FontStyle.FONT_WEIGHT_NORMAL, FontStyle.FONT_SLANT_UPRIGHT)
    }
    val font = fonts.firstOrNull { "Serif" in it.file?.name.orEmpty() } ?: fonts.firstOrNull()
    return font?.let(FontSource::of) ?: FontSource.asset(context, "NotoSerifJP-Regular.otf")
}

private val Font.supportsJapanese: Boolean
    get() = (0 until localeList.size()).any { localeList[it].language == "ja" }
