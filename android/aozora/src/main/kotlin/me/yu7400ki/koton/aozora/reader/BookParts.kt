package me.yu7400ki.koton.aozora.reader

import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition

/** A heading of the text. [level] is 1 for the highest one. */
internal class Headline(val text: String, val level: Int, val position: TextPosition)

/** Returns the headings with a text, in the order of the text. */
internal fun Document.headlines(): List<Headline> = blocks.mapIndexedNotNull { index, block ->
    val paragraph = block as? Block.Paragraph
    val heading = paragraph?.heading ?: return@mapIndexedNotNull null
    val text = paragraph.text.substring(heading.start, heading.end).trim()
    if (text.isEmpty()) null else Headline(text, heading.level, TextPosition(index, heading.start))
}

/**
 * Returns the places of [query] in the paragraphs, in the order of the text. Latin letters and digits of all widths and
 * cases are the same.
 */
internal fun Document.search(query: String): List<PositionRange> {
    if (query.isBlank()) return emptyList()
    val words = query.toHalfWidth()
    return blocks.flatMapIndexed { index, block ->
        val text = (block as? Block.Paragraph)?.text.orEmpty().toHalfWidth()
        generateSequence(text.indexOf(words, ignoreCase = true)) {
            text.indexOf(words, it + words.length, ignoreCase = true)
        }
            .takeWhile { it >= 0 }
            .map { PositionRange(TextPosition(index, it), TextPosition(index, it + query.length)) }
            .toList()
    }
}

/** Replaces the letters, digits, and signs that have the width of kanji. Each character keeps its place. */
private fun String.toHalfWidth(): String = if (none { it in '\uFF01'..'\uFF5E' }) {
    this
} else {
    String(CharArray(length) { if (this[it] in '\uFF01'..'\uFF5E') this[it] - 0xFEE0 else this[it] })
}

/** The text around [match], which is a range of it. */
internal class Context(val text: String, val match: IntRange)

/** Returns the text around a place that [search] found. */
internal fun Document.contextOf(place: PositionRange): Context {
    val text = (blocks[place.start.block] as Block.Paragraph).text
    val start = nearestSentence(text, place.start.offset)
    val match = place.start.offset - start..<place.end.offset - start
    return Context(text.cut(start, place.end.offset + CONTEXT_LENGTH), match)
}

/**
 * Returns the text that a list shows for a bookmark at [position]: the rest of the paragraph from the start of the
 * sentence, or the description of an image. An empty paragraph has that of the next block with one.
 */
internal fun Document.excerptAt(position: TextPosition): String {
    for (index in position.block..blocks.lastIndex) {
        when (val block = blocks[index]) {
            is Block.Image -> return block.description ?: "挿絵"

            is Block.Paragraph -> {
                val start = if (index == position.block) nearestSentence(block.text, position.offset) else 0
                val text = block.text.cut(start, start + CONTEXT_LENGTH).trim()
                if (text.isNotEmpty()) return text
            }

            else -> Unit
        }
    }
    return ""
}

/** Returns the start of the sentence with [offset], or [offset] itself when the start is more than 20 characters before. */
private fun nearestSentence(text: String, offset: Int): Int {
    val before = text.take(offset)
    val end = before.indexOfLast { it in "。！？" } + 1
    val start = (end..<offset).firstOrNull { text[it] !in "」』）" } ?: offset
    return if (offset - start > MAX_DISTANCE) offset else start
}

/** Returns the text between two offsets, neither of which divides a character. */
private fun String.cut(start: Int, end: Int): String {
    val last = end.coerceAtMost(length)
    return substring(start, if (last < length && this[last].isLowSurrogate()) last - 1 else last)
}

private const val MAX_DISTANCE = 20

/** The number of characters that fill the two lines of a row on any device. */
private const val CONTEXT_LENGTH = 100
