package me.yu7400ki.koton.compose

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.Density
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.MoveCause

/** A place in a text. */
internal data class Place(
    val position: TextPosition,
    /** Whether the content after the text is shown instead. The position is then the one to go back to. */
    val isAtEnd: Boolean = false,
    /** Whether the content after the text covers the whole viewport. */
    val endFillsScreen: Boolean = false
) {
    /** Returns whether this place is after that of [stop] in the order of the lines, of which [lineOf] finds one. */
    fun isAfter(stop: ReaderStop, lineOf: (TextPosition) -> Int?): Boolean {
        if (isAtEnd || stop.isAtEnd) return !stop.isAtEnd
        val line = lineOf(position)
        val lineOfStop = lineOf(stop.position)
        val isOnSameLine = line == null || lineOfStop == null || line == lineOfStop
        return if (isOnSameLine) position > stop.position else line!! > lineOfStop!!
    }
}

/**
 * The reader that shows a layout. [left] and [top] are the distances in pixels from the reader to the characters of the
 * leftmost and the uppermost place.
 */
internal data class TextScreen(val left: Float, val top: Float, val area: ReaderArea, val density: Density)

/** The text on the reader, which starts at a place. The user can move it at any time. */
internal sealed interface MovableText {
    /** The stops of a slider at the place that is shown. */
    val progress: ReadingProgress

    /** Whether a decided turn or a scroll is moving. */
    val isMoving: Boolean

    /** Whether a part of the content after the text is on the screen. */
    val isEndVisible: Boolean

    /** The last rest of the text, which is another object after each move. It is null before the first one. */
    val lastRest: Any?

    /** The place of the origin of the layout on the reader, or null when there is nothing to draw. */
    val layoutOrigin: Offset?

    /** The part of the reader that nothing covers at rest. */
    val clearArea: Rect

    /** Shows the text on [screen]. */
    fun placeOn(screen: TextScreen)

    /** Returns the place after the moves that the user made since [place]. */
    fun placeAfter(place: Place): Place

    /**
     * Returns the stop for [lastRest] at [place], or null when the last call already did. [before] is the stop before
     * it, also when that was of another text.
     */
    fun takeStop(place: Place, before: ReaderStop?): ReaderStop?

    /** Shows [place] without a motion. */
    fun show(place: Place)

    /** Returns the place of [stop] of [progress] when [place] is shown. The stop that is shown keeps the position. */
    fun placeOfStop(stop: Int, place: Place): Place

    /** Shows [stop], which has the place [place], without a motion. The stop that is shown stays as it is. */
    fun showStop(stop: Int, place: Place)

    /** Moves by a page or a screen, and waits for the end of the motion. Returns false when there is none. */
    suspend fun move(forward: Boolean): Boolean

    /** Moves as far as [line] needs to be on the screen, as the user does. */
    suspend fun bringIntoView(line: Int)

    /** Ends a motion with a decided target at that target. */
    fun settleNow()

    fun requestFocus()

    /** Returns the lines on the screen, or those that a decided turn moves to. It is null without a line. */
    fun visibleText(): VisibleText?
}

/** Returns what to report for [cause] of a text when [before] was the last stop. */
internal fun reportedCause(cause: MoveCause, before: ReaderStop?): MoveCause = when (cause) {
    MoveCause.User, MoveCause.Jump -> cause
    MoveCause.Relayout, MoveCause.Restore -> if (before == null) MoveCause.Restore else MoveCause.Relayout
}

/** Whether something moved the text to another place, rather than showing the same place in another way. */
internal val MoveCause.isMove: Boolean get() = this == MoveCause.User || this == MoveCause.Jump
