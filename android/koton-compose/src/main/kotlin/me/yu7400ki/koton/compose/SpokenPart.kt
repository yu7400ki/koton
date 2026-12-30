package me.yu7400ki.koton.compose

import android.graphics.RectF
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.NoteMark
import me.yu7400ki.koton.PlacedNoteMark
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition

/**
 * What screen readers read at once: the characters on the lines from [firstLine] on within [bounds], or a name for the
 * lack of them when it [isName]. The text of a paragraph that starts with a heading [followsHeading], which can be on
 * the same line.
 *
 * The characters are of [block] in the body or in [note]. [marks] are the marks of notes among them, and [markOfNote]
 * is the first mark of the note that they are in.
 */
internal class SpokenPart(
    val text: String,
    val bounds: IntRect,
    val firstLine: Int,
    val isName: Boolean = false,
    val isHeading: Boolean = false,
    val followsHeading: Boolean = false,
    val note: Int? = null,
    val block: Int = 0,
    val marks: List<NoteMark> = emptyList(),
    val markOfNote: PlacedNoteMark? = null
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
 * Returns what screen readers read of the characters of this text: a part for each paragraph with a character to read,
 * and one more for the heading that the paragraph starts with. The largest part is the first one: of parts that lie
 * over each other, a touch finds the last one, and one that is wholly covered is never read.
 *
 * The label of [names] stands for each mark of a note. With null, the marks are not read.
 */
internal fun VisibleText.spokenParts(names: NoteNames?): List<SpokenPart> {
    val placedMarks = if (names == null) emptyList() else layout.noteMarks.filter { it.line in lines }
    return lines.groupBy { layout.lines[it].run { note to block } }.flatMap { (place, lines) ->
        val (note, block) = place
        val range = PositionRange(layout.lines[lines.first()].range.start, layout.lines[lines.last()].range.end)
        val paragraph = layout.document.blockAt(range.start) as? Block.Paragraph ?: return@flatMap emptyList()
        val marks = placedMarks.filter { it.position.note == note && it.position.block == block }.map { it.mark }
        val headingEnd = TextPosition(block, paragraph.heading?.end ?: 0, note)
        val hasText = headingEnd < range.end && headingEnd.offset < paragraph.text.length
        val isHeading = headingEnd > range.start
        if (isHeading && hasText) {
            val heading = PositionRange(range.start, headingEnd)
            val text = PositionRange(headingEnd, range.end)
            val (inHeading, inText) = marks.distinct().partition { it.offset <= headingEnd.offset }
            listOfNotNull(
                partOf(heading, layout.rects(heading).map { it.rect }, inHeading, names, isHeading = true),
                partOf(text, layout.rects(text).map { it.rect }, inText, names, followsHeading = true)
            )
        } else {
            listOfNotNull(partOf(range, lines.map { layout.lines[it].rect }, marks.distinct(), names, isHeading))
        }
    }.sortedByDescending { it.bounds.width.toLong() * it.bounds.height }
}

private fun VisibleText.partOf(
    range: PositionRange,
    rects: List<RectF>,
    marks: List<NoteMark>,
    names: NoteNames?,
    isHeading: Boolean = false,
    followsHeading: Boolean = false
): SpokenPart? {
    val text = textOf(range, marks, names)
    if (text.isBlank() || rects.isEmpty()) return null
    val bounds =
        Rect(rects.minOf { it.left }, rects.minOf { it.top }, rects.maxOf { it.right }, rects.maxOf { it.bottom })
    val note = range.start.note
    return SpokenPart(
        text = text,
        bounds = bounds.translate(origin).roundToIntRect(),
        firstLine = layout.lineOf(range.start) ?: 0,
        isHeading = isHeading,
        followsHeading = followsHeading,
        note = note,
        block = range.start.block,
        marks = marks,
        markOfNote = note?.let { layout.noteMarks.firstOrNull { placed -> placed.mark.note == it } }
    )
}

/**
 * Returns the characters of [range] of one paragraph, with the labels of [marks] in their places and the descriptions
 * of images in the place of the characters that these stand for.
 */
private fun VisibleText.textOf(range: PositionRange, marks: List<NoteMark>, names: NoteNames?): String {
    // The last line of a paragraph ends where the next paragraph starts.
    val text = layout.document.text(range).removeSuffix("\n")
    val start = range.start.offset
    val paragraph = layout.document.blockAt(range.start) as Block.Paragraph
    val descriptions =
        layout.images.filter { it.line in lines && it.position >= range.start && it.position < range.end }.mapNotNull {
            val offset = it.position.offset
            it.image.description?.let { name -> offset..offset + paragraph.lengthOf(it.image, offset) to name }
        }
    val labels = marks.map { it.offset..it.offset to names?.noteMark?.withMark(it.text).orEmpty() }
    val replaced = StringBuilder(text)
    // Each change moves only what is after it. An image at the place of a mark follows it.
    for ((place, name) in (labels + descriptions).sortedBy { it.first.first }.asReversed()) {
        replaced.replace(place.first - start, minOf(place.last - start, replaced.length), name)
    }
    return replaced.toString()
}

/** Returns the number of characters at [offset] that [image] stands for. */
private fun Block.Paragraph.lengthOf(image: Block.Image, offset: Int): Int {
    val images = runs.firstOrNull { offset in it.start until it.end }?.images.orEmpty()
    return images.filter { it.value == image && text.startsWith(it.key, offset) }.keys.maxOfOrNull { it.length } ?: 0
}
