package me.yu7400ki.koton.compose

import android.graphics.RectF
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.PlacedNoteMark
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TableCell
import me.yu7400ki.koton.TextPosition

/**
 * What screen readers read at once: the characters on the lines from [firstLine] on within [bounds], or a name for the
 * lack of them when it [isName]. The text of a paragraph that starts with a heading [followsHeading], which can be on
 * the same line.
 *
 * The characters are those of [range], which is in one paragraph of the body or of a note, or in one [cell] of a table.
 * [marks] are the marks of notes among them, and [markOfNote] is the first mark of the note that they are in.
 *
 * A [table], which starts at [tableStart], has no characters of its own, but [cells].
 */
internal class SpokenPart(
    val text: String,
    val bounds: IntRect,
    val firstLine: Int,
    val isName: Boolean = false,
    val isHeading: Boolean = false,
    val followsHeading: Boolean = false,
    val range: PositionRange? = null,
    val marks: List<PlacedNoteMark> = emptyList(),
    val markOfNote: PlacedNoteMark? = null,
    val cell: TableCell? = null,
    val table: Block.Table? = null,
    val tableStart: TextPosition? = null,
    val cells: List<SpokenPart> = emptyList()
) {
    /** What tells this part from the others of a page or a screen. */
    val key: Any get() = firstLine to followsHeading

    /**
     * What tells this part from the others of scrolled text. It stays the same for a table of which other rows come on the
     * screen, so that a screen reader goes on after the cell that it has read.
     */
    val scrolledKey: Any get() = tableStart ?: key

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
 * and one more for the heading that the paragraph starts with. A table is one part with those of its cells, of which the
 * repeated ones are not read again. The largest part is the first one: of parts that lie
 * over each other, a touch finds the last one, and one that is wholly covered is never read.
 *
 * The label of [names] stands for each mark of a note. With null, the marks are not read.
 */
internal fun VisibleText.spokenParts(names: NoteNames?): List<SpokenPart> {
    // A mark on several lines has a part on each of them.
    val placedMarks =
        if (names == null) {
            emptyList()
        } else {
            layout.noteMarks.filter { it.line in lines }.distinctBy { it.position to it.mark }
        }
    return lines.filterNot { layout.lines[it].isRepeated }.groupBy { layout.lines[it].run { note to block } }
        .flatMap { (place, lines) ->
            val (note, block) = place
            val marks = placedMarks.filter { it.position.note == note && it.position.block == block }
            when (val content = layout.document.blockAt(layout.lines[lines.first()].range.start)) {
                is Block.Paragraph -> partsOfParagraph(content, lines, marks, names)
                is Block.Table -> listOfNotNull(partOfTable(content, lines, marks, names))
                else -> emptyList()
            }
        }.sortedByDescending { it.bounds.width.toLong() * it.bounds.height }
}

/** Returns the parts of [paragraph] on [lines], which are two when it starts with a heading. */
private fun VisibleText.partsOfParagraph(
    paragraph: Block.Paragraph,
    lines: List<Int>,
    marks: List<PlacedNoteMark>,
    names: NoteNames?
): List<SpokenPart> {
    val range = PositionRange(layout.lines[lines.first()].range.start, layout.lines[lines.last()].range.end)
    val headingEnd = range.start.run { TextPosition(block, paragraph.heading?.end ?: 0, note) }
    val hasText = headingEnd < range.end && headingEnd.offset < paragraph.text.length
    val isHeading = headingEnd > range.start
    if (!isHeading || !hasText) {
        return listOfNotNull(partOf(range, lines.map { layout.lines[it].rect }, marks, names, isHeading))
    }
    val heading = PositionRange(range.start, headingEnd)
    val text = PositionRange(headingEnd, range.end)
    val (inHeading, inText) = marks.partition { it.position <= headingEnd }
    return listOfNotNull(
        partOf(heading, layout.rects(heading).map { it.rect }, inHeading, names, isHeading = true),
        partOf(text, layout.rects(text).map { it.rect }, inText, names, followsHeading = true)
    )
}

/** Returns [table] with its cells on [lines], or null when none of them has a character to read. */
private fun VisibleText.partOfTable(
    table: Block.Table,
    lines: List<Int>,
    marks: List<PlacedNoteMark>,
    names: NoteNames?
): SpokenPart? {
    val cells =
        lines.groupBy { checkNotNull(table.cellAt(layout.lines[it].range.start.offset)).start }
            .mapNotNull { (start, lines) ->
                val cell = checkNotNull(table.cellAt(start))
                val whole = checkNotNull(layout.partOf(lines.first())).range
                val end = minOf(layout.lines[lines.last()].range.end, whole.end)
                partOf(
                    PositionRange(layout.lines[lines.first()].range.start, end),
                    lines.map { layout.lines[it].rect },
                    marks.filter { it.position in whole.start..whole.end },
                    names,
                    isHeading = cell.row < table.headerRows || cell.column < table.headerColumns,
                    cell = cell
                )
            }
    if (cells.isEmpty()) return null
    return SpokenPart(
        text = "",
        bounds = cells.map { it.bounds }.reduce(IntRect::union),
        firstLine = cells.minOf { it.firstLine },
        table = table,
        tableStart = layout.lines[lines.first()].range.start.run { TextPosition(block, 0, note) },
        cells = cells
    )
}

private fun VisibleText.partOf(
    range: PositionRange,
    rects: List<RectF>,
    marks: List<PlacedNoteMark>,
    names: NoteNames?,
    isHeading: Boolean = false,
    followsHeading: Boolean = false,
    cell: TableCell? = null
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
        range = range,
        marks = marks,
        markOfNote = note?.let { layout.noteMarks.firstOrNull { placed -> placed.mark.note == it } },
        cell = cell
    )
}

/**
 * Returns the characters of [range] of one paragraph or cell, with the labels of [marks] in their places and the
 * descriptions of images in the place of the characters that these stand for.
 */
private fun VisibleText.textOf(range: PositionRange, marks: List<PlacedNoteMark>, names: NoteNames?): String {
    // The last line of a paragraph ends where the next paragraph starts.
    val text = layout.document.text(range).removeSuffix("\n")
    val start = range.start.offset
    val part = checkNotNull(layout.document.partAt(range.start))
    val partStart = part.range.start.offset
    val descriptions =
        layout.images.filter { it.line in lines && it.position >= range.start && it.position < range.end }.mapNotNull {
            val offset = it.position.offset
            val length = part.paragraph.lengthOf(it.image, offset - partStart)
            it.image.description?.let { name -> offset..offset + length to name }
        }
    val labels =
        marks.map { it.position.offset..it.position.offset to names?.noteMark?.withMark(it.mark.text).orEmpty() }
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
