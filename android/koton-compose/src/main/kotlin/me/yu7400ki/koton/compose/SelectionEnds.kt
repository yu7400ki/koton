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
    val firstLine = lineOf(range.start) ?: return null
    val lastLine = lineOf(range.end) ?: return null
    val first = (firstLine..lastLine).firstNotNullOfOrNull { rectsOn(it, range).firstOrNull() } ?: return null
    val last = (lastLine downTo firstLine).firstNotNullOf { rectsOn(it, range).lastOrNull() }
    return SelectionEnds(first, last)
}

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
    val line = lineOf(position) ?: return null
    val found = (line..lines.lastIndex).firstNotNullOfOrNull { rectsOn(it, rest).firstOrNull() } ?: return null
    return characterAt(found) { start, _ -> start }
}

/** Returns the last visible character before [position], or null without one. */
internal fun DocumentLayout.characterBefore(position: TextPosition): PositionRange? {
    val rest = PositionRange(TextPosition(0, 0, position.note), position)
    val line = lineOf(position) ?: return null
    val found = (line downTo 0).firstNotNullOfOrNull { rectsOn(it, rest).lastOrNull() } ?: return null
    // The place between two characters belongs to the one after it.
    return characterAt(found) { start, end -> maxOf(end - INSIDE, (start + end) / 2) }
}

/**
 * Returns the place behind the first visible character on [page] in the body or in [note], or before the last one when
 * the page is not reached [forward].
 */
internal fun DocumentLayout.firstPlaceOn(page: Int, forward: Boolean, note: Int?): TextPosition {
    val onPage = linesOf(page)
    val own = onPage.filter { lines[it].note == note }
    if (own.isEmpty()) return lines[onPage.first].range.start
    val start = lines[own.first()].range.start
    val end = lines[own.last()].range.end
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
