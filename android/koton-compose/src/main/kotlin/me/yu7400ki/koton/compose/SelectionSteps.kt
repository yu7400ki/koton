package me.yu7400ki.koton.compose

import kotlin.math.abs
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TableCell
import me.yu7400ki.koton.TextPosition

/** How far a key moves an end of a selection. */
internal enum class SelectionStep { NextCharacter, PreviousCharacter, NextLine, PreviousLine, LineStart, LineEnd }

/** The place of an end of a selection: on [line], and [along] it in the layout. */
internal data class LineSpot(val line: Int, val along: Float)

/** The [position] that a step leads to, and the [spot] of it when the position alone does not tell on which line it is. */
internal data class SteppedEnd(val position: TextPosition, val spot: LineSpot? = null)

/** Returns the end of a selection on [line] at the side of its start or of its end. */
internal fun DocumentLayout.spotOf(ends: SelectionEnds, isStart: Boolean): LineSpot {
    val end = if (isStart) ends.first else ends.last
    val along =
        when {
            isVertical -> if (isStart) end.rect.top else end.rect.bottom
            else -> if (isStart) end.rect.left else end.rect.right
        }
    return LineSpot(end.line, along)
}

/**
 * Returns where [step] leads from [position], which is at [spot]. The other end of the selection is at [kept], which a
 * step by one character passes. [columnDistance] is that from the start of a column of the page to the start of the next
 * one, or 0 without columns. It is null when there is no text in that direction.
 */
internal fun DocumentLayout.step(
    step: SelectionStep,
    position: TextPosition,
    spot: LineSpot,
    kept: TextPosition,
    columnDistance: Float = 0f
): SteppedEnd? = when (step) {
    SelectionStep.NextCharacter -> {
        val next = characterAfter(position)?.end
        (if (next == kept) characterAfter(kept)?.end else next)?.let { SteppedEnd(it) }
    }

    SelectionStep.PreviousCharacter -> {
        val next = characterBefore(position)?.start
        (if (next == kept) characterBefore(kept)?.start else next)?.let { SteppedEnd(it) }
    }

    SelectionStep.NextLine -> stepToLine(spot, position.note, columnDistance, direction = 1)

    SelectionStep.PreviousLine -> stepToLine(spot, position.note, columnDistance, direction = -1)

    SelectionStep.LineStart -> stepOnLine(spot.line, isStart = true)

    SelectionStep.LineEnd -> stepOnLine(spot.line, isStart = false)
}

/** Returns the start of the first character on [line], or the end of the last one. */
private fun DocumentLayout.stepOnLine(line: Int, isStart: Boolean): SteppedEnd? {
    val range = lines[line].range
    val position = if (isStart) characterAfter(range.start)?.start else characterBefore(range.end)?.end
    val ends = endsOf(range)
    return if (position == null || ends == null) null else SteppedEnd(position, spotOf(ends, isStart))
}

/** Returns the start of the first character after [position]. */
internal fun DocumentLayout.spotAfter(position: TextPosition): LineSpot? =
    characterAfter(position)?.let(::endsOf)?.let { spotOf(it, isStart = true) }

/**
 * Returns the place nearest to [spot] on the next line with characters of the body or of [note]. In another column, it is
 * as far from the start of the column. After the last line, it is the end of the text, and before the first one its
 * start.
 */
private fun DocumentLayout.stepToLine(spot: LineSpot, note: Int?, columnDistance: Float, direction: Int): SteppedEnd? {
    fun alongOn(line: Int) =
        spot.along + (columnOf(line, columnDistance) - columnOf(spot.line, columnDistance)) * columnDistance
    var beside = linesBeside(spot.line, direction)
    while (beside.isNotEmpty()) {
        val line = beside.filter { endsOf(lines[it].range) != null }.minByOrNull { distanceTo(it, alongOn(it)) }
        val place = line?.let { placeOn(it, alongOn(it)) }
        if (place != null) return SteppedEnd(place, LineSpot(line, alongOn(line)))
        beside = linesBeside(beside.first(), direction)
    }
    val text = wholeOf(note)
    val end = if (direction > 0) characterBefore(text.end)?.end else characterAfter(text.start)?.start
    return end?.let { SteppedEnd(it) }
}

/**
 * Returns the lines that a step from [line] can lead to. In a table, that is the line of the next row in the same column,
 * and from outside of a table, those of all cells in the row that comes first.
 */
private fun DocumentLayout.linesBeside(line: Int, direction: Int): List<Int> {
    val start = lines[line].range.start
    val next = nextLine(line, direction)
    val table = document.blockAt(start) as? Block.Table ?: return next?.let { rowOf(it, direction) }.orEmpty()
    val cell = checkNotNull(table.cellAt(start.offset))
    if (next != null && lines[next].block == start.block && partOf(next)?.cell?.start == cell.start) return listOf(next)
    table.cell(cell.row + direction, cell.column)?.let { return listOfNotNull(edgeOf(it, start, direction)) }
    val end = TextPosition(start.block, if (direction > 0) table.text.length else 0, start.note)
    return lineOf(end)?.let { nextLine(it, direction) }?.let { rowOf(it, direction) }.orEmpty()
}

/** Returns the line of the same text after [line], or before it when [direction] is negative. */
private fun DocumentLayout.nextLine(line: Int, direction: Int): Int? {
    val start = lines[line].range.start
    return (if (direction > 0) linesFrom(start) else linesBefore(start)).firstOrNull { it != line }
}

/** Returns [line], or one line of each cell in its row of a table. */
private fun DocumentLayout.rowOf(line: Int, direction: Int): List<Int> {
    val start = lines[line].range.start
    val table = document.blockAt(start) as? Block.Table ?: return listOf(line)
    val row = checkNotNull(table.cellAt(start.offset)).row
    return (0 until table.columnCount).mapNotNull { column ->
        table.cell(row, column)?.let { edgeOf(it, start, direction) }
    }
}

/** Returns the first line of [cell] in the table at [place], or the last one when [direction] is negative. */
private fun DocumentLayout.edgeOf(cell: TableCell, place: TextPosition, direction: Int): Int? =
    lineOf(TextPosition(place.block, if (direction > 0) cell.start else cell.end, place.note))

/** Returns the number of the column of the page in which [line] starts. */
private fun DocumentLayout.columnOf(line: Int, columnDistance: Float): Int {
    val start = lines[line].rect.run { if (isVertical) top else left }
    // The start of a line can differ from that of its column by a rounding error.
    return if (columnDistance > 0) ((start + metrics.fontSize / 4) / columnDistance).toInt().coerceAtLeast(0) else 0
}

/** Returns how far [along] is from [line] in its direction. */
private fun DocumentLayout.distanceTo(line: Int, along: Float): Float {
    val rect = lines[line].rect
    val (start, end) = if (isVertical) rect.top to rect.bottom else rect.left to rect.right
    return abs(along - along.coerceIn(start, end))
}

/** Returns the place on [line] that is nearest to [along]. */
private fun DocumentLayout.placeOn(line: Int, along: Float): TextPosition? {
    val rect = lines[line].rect
    val hit =
        if (isVertical) {
            hitTest(lines[line].page, rect.centerX(), along.coerceIn(rect.top, rect.bottom))
        } else {
            hitTest(lines[line].page, along.coerceIn(rect.left, rect.right), rect.centerY())
        }
    return hit?.position
}

/** Returns the smallest range that has this one and [other]. */
internal fun PositionRange.expandedTo(other: PositionRange) =
    PositionRange(minOf(start, other.start), maxOf(end, other.end))
