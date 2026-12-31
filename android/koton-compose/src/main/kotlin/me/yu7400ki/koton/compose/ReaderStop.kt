package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.MoveCause

/**
 * A place where the text of a [DocumentReaderState] came to rest.
 *
 * Every stop is a value of its own: a stop at the same place as the one before it is not equal to it.
 */
@Immutable
public class ReaderStop internal constructor(
    /** The place that is read, as [DocumentReaderState.position] was at the stop. */
    public val position: TextPosition,
    /** What moved the text to the stop. */
    public val cause: MoveCause,
    /**
     * Whether the stop is after the one before it. The content after the text is after every position. It is false for
     * [MoveCause.Restore] and [MoveCause.Relayout], for a stop at the same place, and for the first stop in a document.
     */
    public val isForward: Boolean,
    /** How much of the text is read at the stop, from 0 to 100. */
    public val percent: Int,
    /** Whether the end of the text is shown or passed, which is when [percent] is 100. */
    public val isTextEndShown: Boolean,
    /** Whether the stop is at the content after the text. */
    public val isAtEnd: Boolean
) {
    override fun toString(): String =
        "ReaderStop(position=$position, cause=$cause, isForward=$isForward, percent=$percent, isAtEnd=$isAtEnd)"
}
