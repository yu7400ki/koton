package me.yu7400ki.koton.sample

import android.content.Context
import androidx.annotation.WorkerThread
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument

class NovelChapter(val title: String, private val file: String) {
    /** What tells this chapter from the others. */
    val id: String get() = file

    @WorkerThread
    fun load(context: Context): Document =
        parse(title, context.assets.open("chapters/$file").bufferedReader().use { it.readText() })
}

val chapters =
    listOf(
        NovelChapter("灯台の明かり", "dialogue.txt"),
        NovelChapter("硝子工房", "ruby.txt"),
        NovelChapter("新型の探査機", "numbers.txt"),
        NovelChapter("はじめての家庭菜園", "practical.txt"),
        NovelChapter("データの保存と復元", "technical.txt"),
        NovelChapter("港町の歴史", "harbor.txt")
    )

/**
 * Characters with a ruby, or with emphasis marks when the ruby is `・`: `｜base《ruby》`. A note in two small lines:
 * `（（text））`. A note with a mark: `［text］`.
 */
private val annotation = Regex("｜([^《]+)《([^》]+)》|（（(.+?)））|［([^］]+)］")

/**
 * Returns a heading with [title], and a paragraph for each line of [text]. A line that starts with `■` is a heading at
 * the start of the lines after it.
 */
private fun parse(title: String, text: String): Document = buildDocument {
    heading(1, title, ParagraphFormat(scale = 1.4f, linesAfter = 1))
    var notes = 0
    for (line in text.trimEnd().lines()) {
        if (line.startsWith("■")) {
            heading(2, line.drop(1), ParagraphFormat(isCutIn = true))
            continue
        }
        val marks =
            annotation.findAll(line).mapNotNull { it.groups[4] }.associate {
                notes += 1
                it.range.first to ("注$notes" to note("注$notes　${it.value}"))
            }
        paragraph {
            var start = 0
            for (match in annotation.findAll(line)) {
                text(line.substring(start, match.range.first))
                val (base, ruby, warichu) = match.destructured
                val mark = match.groups[4]?.let { marks.getValue(it.range.first) }
                when {
                    mark != null -> noteMark(mark.first, mark.second)
                    warichu.isNotEmpty() -> warichu("（$warichu）")
                    ruby == "・" -> emphasis(base)
                    else -> ruby(base, ruby)
                }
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
