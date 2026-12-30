package me.yu7400ki.koton.compose

import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.PositionRange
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
 * step by one character passes. It is null when there is no text in that direction.
 */
internal fun DocumentLayout.step(
    step: SelectionStep,
    position: TextPosition,
    spot: LineSpot,
    kept: TextPosition
): SteppedEnd? = when (step) {
    SelectionStep.NextCharacter -> {
        val next = characterAfter(position)?.end
        (if (next == kept) characterAfter(kept)?.end else next)?.let { SteppedEnd(it) }
    }

    SelectionStep.PreviousCharacter -> {
        val next = characterBefore(position)?.start
        (if (next == kept) characterBefore(kept)?.start else next)?.let { SteppedEnd(it) }
    }

    SelectionStep.NextLine -> stepToLine(spot, position.note, direction = 1)

    SelectionStep.PreviousLine -> stepToLine(spot, position.note, direction = -1)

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
 * Returns the place nearest to [spot] on the next line with characters of the body or of [note]. After the last line,
 * it is the end of the text, and before the first one its start.
 */
private fun DocumentLayout.stepToLine(spot: LineSpot, note: Int?, direction: Int): SteppedEnd? {
    var line = spot.line + direction
    while (line in lines.indices) {
        val range = lines[line].range
        if (range.start.note == note && endsOf(range) != null) {
            placeOn(line, spot.along)?.let { return SteppedEnd(it, LineSpot(line, spot.along)) }
        }
        line += direction
    }
    return if (direction > 0) {
        characterBefore(TextPosition(Int.MAX_VALUE, 0, note))?.end?.let { SteppedEnd(it) }
    } else {
        characterAfter(TextPosition(0, 0, note))?.start?.let { SteppedEnd(it) }
    }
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
