package me.yu7400ki.koton.compose

import androidx.compose.ui.geometry.Offset
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.LineRect
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode

/** The rectangles of the characters of a range on its [first] and its [last] line with characters. */
internal class SelectionEnds(val first: LineRect, val last: LineRect)

internal val DocumentLayout.isVertical: Boolean get() = frame.writingMode == WritingMode.VerticalRl

/** Returns the ends of [range], or null when no character of it has a rectangle. */
internal fun DocumentLayout.endsOf(range: PositionRange): SelectionEnds? {
    val first =
        linesFrom(range.start)
            .takeWhile { lines[it].range.start < range.end }
            .firstNotNullOfOrNull { rectsOn(it, range).firstOrNull() }
    val last =
        linesBefore(range.end)
            .takeWhile { lines[it].range.end > range.start }
            .firstNotNullOfOrNull { rectsOn(it, range).lastOrNull() }
    return if (first == null || last == null) null else SelectionEnds(first, last)
}

/**
 * Returns the lines of the body or the note of [position] in the order of the text, from the one with [position] on.
 * The cells of a table can be on the lines in another order, and a line that is repeated is none of them.
 */
internal fun DocumentLayout.linesFrom(position: TextPosition): Sequence<Int> =
    generateSequence(lineOf(position)) { line ->
        val range = lines[line].range
        lineOf(range.end)?.takeIf { lines[it].range.start > range.start }
    }.takeWhile { lines[it].note == position.note }

/** Returns the lines of [linesFrom] in the opposite order, from the one with [position] on. */
internal fun DocumentLayout.linesBefore(position: TextPosition): Sequence<Int> =
    generateSequence(lineOf(position)) { line ->
        val start = lines[line].range.start
        val end = start.run { if (offset > 0) TextPosition(block, offset - 1, note) else endOfBlockBefore(this) }
        end?.let(::lineOf)?.takeIf { lines[it].range.start < start }
    }.takeWhile { lines[it].note == position.note }

private fun endOfBlockBefore(position: TextPosition): TextPosition? =
    position.run { if (block > 0) TextPosition(block - 1, Int.MAX_VALUE, note) else null }

/**
 * Returns the characters from [kept] to [position]. Without a visible character between them, it is the next one after
 * [kept], or before it when [isBefore]. It is null when there is none, and when only one of the two is in the body or
 * they are in two notes.
 */
internal fun DocumentLayout.extend(kept: PositionRange, position: TextPosition, isBefore: Boolean): PositionRange? {
    if (position.note != kept.start.note) return null
    val range = PositionRange(minOf(kept.start, position), maxOf(kept.end, position))
    if (endsOf(range) != null) return range
    return if (isBefore) characterBefore(kept.start) else characterAfter(kept.end)
}

/** Returns the first visible character after [position], or null without one. */
internal fun DocumentLayout.characterAfter(position: TextPosition): PositionRange? {
    val rest = PositionRange(position, TextPosition(Int.MAX_VALUE, 0, position.note))
    val found = linesFrom(position).firstNotNullOfOrNull { rectsOn(it, rest).firstOrNull() } ?: return null
    return characterAt(found) { start, _ -> start }
}

/** Returns the last visible character before [position], or null without one. */
internal fun DocumentLayout.characterBefore(position: TextPosition): PositionRange? {
    val rest = PositionRange(TextPosition(0, 0, position.note), position)
    val found = linesBefore(position).firstNotNullOfOrNull { rectsOn(it, rest).lastOrNull() } ?: return null
    // The place between two characters belongs to the one after it.
    return characterAt(found) { start, end -> maxOf(end - INSIDE, (start + end) / 2) }
}

/**
 * Returns the place behind the first visible character on [page] in the body or in [note], or before the last one when
 * the page is not reached [forward]. It is null on a page without a line of them that is not repeated.
 */
internal fun DocumentLayout.firstPlaceOn(page: Int, forward: Boolean, note: Int?): TextPosition? {
    val own = linesOf(page).map { lines[it] }.filter { it.note == note && !it.isRepeated }.map { it.range }
    val start = own.minOfOrNull { it.start } ?: return null
    val end = own.maxOf { it.end }
    return if (forward) {
        characterAfter(start)?.end?.takeIf { it <= end } ?: start
    } else {
        characterBefore(end)?.start?.takeIf { it >= start } ?: end
    }
}

/** The distance in pixels from the end of a character to a place inside of it. */
private const val INSIDE = 0.25f

/** Returns the character of [found] at the place along the line that [along] makes of its two ends. */
private inline fun DocumentLayout.characterAt(found: LineRect, along: (Float, Float) -> Float): PositionRange? {
    val rect = found.rect
    val hit =
        if (isVertical) {
            hitTest(found.page, rect.centerX(), along(rect.top, rect.bottom))
        } else {
            hitTest(found.page, along(rect.left, rect.right), rect.centerY())
        }
    return hit?.character?.takeUnless { it.isEmpty }
}

private fun DocumentLayout.rectsOn(line: Int, range: PositionRange): List<LineRect> {
    val text = lines[line].range
    val start = maxOf(range.start, text.start)
    val end = minOf(range.end, text.end)
    return if (start < end) rects(PositionRange(start, end)) else emptyList()
}

/**
 * The handle at an end of a selection: a circle with one corner, which touches the text. All places are those of the
 * layout.
 *
 * @param corner the place of the corner.
 * @param point the place at the end of the text in the middle of the line, which stands for the end.
 * @param across the direction from the corner to the middle of the circle, with 1 or -1 for each axis.
 */
internal data class SelectionHandle(
    val isStart: Boolean,
    val page: Int,
    val corner: Offset,
    val point: Offset,
    val across: Offset
) {
    /** The middle of the circle with [radius]. */
    fun center(radius: Float): Offset = corner + across * radius

    companion object {
        /**
         * Returns the handles of [ends]. That at the start of a vertical text is above the character, unless its corner
         * would be less than [roomAbove] below the top of the layout.
         */
        fun of(ends: SelectionEnds, isVertical: Boolean, roomAbove: () -> Float): List<SelectionHandle> {
            val first = ends.first.rect
            val last = ends.last.rect
            return if (isVertical) {
                val isAbove = first.top >= roomAbove()
                listOf(
                    SelectionHandle(
                        isStart = true,
                        page = ends.first.page,
                        corner = Offset(first.right, first.top),
                        point = Offset(first.centerX(), first.top),
                        across = Offset(1f, if (isAbove) -1f else 1f)
                    ),
                    SelectionHandle(
                        isStart = false,
                        page = ends.last.page,
                        corner = Offset(last.left, last.bottom),
                        point = Offset(last.centerX(), last.bottom),
                        across = Offset(-1f, 1f)
                    )
                )
            } else {
                listOf(
                    SelectionHandle(
                        isStart = true,
                        page = ends.first.page,
                        corner = Offset(first.left, first.bottom),
                        point = Offset(first.left, first.centerY()),
                        across = Offset(-1f, 1f)
                    ),
                    SelectionHandle(
                        isStart = false,
                        page = ends.last.page,
                        corner = Offset(last.right, last.bottom),
                        point = Offset(last.right, last.centerY()),
                        across = Offset(1f, 1f)
                    )
                )
            }
        }
    }
}
