package me.yu7400ki.koton.compose

import android.graphics.RectF
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition

/**
 * What screen readers read at once: the characters on the lines from [firstLine] on within [bounds], or a name for the
 * lack of them when it [isName]. The text of a paragraph that starts with a heading [followsHeading], which can be on
 * the same line.
 */
internal class SpokenPart(
    val text: String,
    val bounds: IntRect,
    val firstLine: Int,
    val isName: Boolean = false,
    val isHeading: Boolean = false,
    val followsHeading: Boolean = false
) {
    /** What tells this part from the others of a page or a screen. */
    val key: Any get() = firstLine to followsHeading

    /** The place among the parts that start on the same line, from 0 to less than 1. */
    val orderOnLine: Float get() = if (followsHeading) 0.5f else 0f
}

/** What screen readers read of a page or a screen: [parts], and the images under their names. */
internal class Reading(val parts: List<SpokenPart>, private val defaultImageName: String? = null) {
    fun nameOf(image: Block.Image): String? = image.description ?: defaultImageName
}

/**
 * Returns what screen readers read of the paragraphs [spoken] and of [images].
 *
 * A screen reader scrolls only from a part of the text. When there is no part to read, the images get a name, or [blank]
 * does, which starts at [firstLine].
 */
internal fun readingOf(
    spoken: List<SpokenPart>,
    images: List<ImagePlace>,
    look: TextLook,
    blank: IntRect?,
    firstLine: Int
): Reading {
    val names = look.names
    val images = images.filter { !it.isInText }
    val canBeRead =
        spoken.isNotEmpty() || images.any { it.image.description != null || look.imageHasControls(it.image) }
    return when {
        canBeRead || names == null -> Reading(spoken)
        images.isNotEmpty() -> Reading(spoken, names.image)
        blank == null -> Reading(spoken)
        else -> Reading(listOf(SpokenPart(names.blankPage, blank, firstLine, isName = true)))
    }
}

/**
 * Returns what screen readers read of the characters of this text: a part for each paragraph with a visible character,
 * and one more for the heading that the paragraph starts with. The largest part is the first one: of parts that lie
 * over each other, a touch finds the last one, and one that is wholly covered is never read.
 */
internal fun VisibleText.spokenParts(): List<SpokenPart> = lines.groupBy {
    layout.lines[it].run { note to block }
}.flatMap {
    val (note, block) = it.key
    val range = PositionRange(layout.lines[it.value.first()].range.start, layout.lines[it.value.last()].range.end)
    val paragraph = layout.document.blockAt(range.start) as? Block.Paragraph ?: return@flatMap emptyList()
    val headingEnd = TextPosition(block, paragraph.heading?.end ?: 0, note)
    val hasText = headingEnd < range.end && headingEnd.offset < paragraph.text.length
    val isHeading = headingEnd > range.start
    if (isHeading && hasText) {
        val heading = PositionRange(range.start, headingEnd)
        val text = PositionRange(headingEnd, range.end)
        listOfNotNull(
            partOf(heading, layout.rects(heading).map { part -> part.rect }, isHeading = true),
            partOf(text, layout.rects(text).map { part -> part.rect }, followsHeading = true)
        )
    } else {
        listOfNotNull(partOf(range, it.value.map { line -> layout.lines[line].rect }, isHeading))
    }
}.sortedByDescending { it.bounds.width.toLong() * it.bounds.height }

private fun VisibleText.partOf(
    range: PositionRange,
    rects: List<RectF>,
    isHeading: Boolean = false,
    followsHeading: Boolean = false
): SpokenPart? {
    // The last line of a paragraph ends where the next paragraph starts.
    val text = layout.document.text(range).removeSuffix("\n")
    if (text.isBlank() || rects.isEmpty()) return null
    val bounds =
        Rect(rects.minOf { it.left }, rects.minOf { it.top }, rects.maxOf { it.right }, rects.maxOf { it.bottom })
    return SpokenPart(
        text = text,
        bounds = bounds.translate(origin).roundToIntRect(),
        firstLine = layout.lineOf(range.start) ?: 0,
        isHeading = isHeading,
        followsHeading = followsHeading
    )
}
