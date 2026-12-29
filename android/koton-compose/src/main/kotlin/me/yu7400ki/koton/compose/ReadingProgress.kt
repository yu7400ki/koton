package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import me.yu7400ki.koton.TextPosition

/**
 * The stops of a slider through the text. A stop is a page, or a line of scrolled text. A number outside the stops
 * stands for the nearest one.
 */
@Immutable
public class ReadingProgress private constructor(
    /** The stop that is shown, from 0 to [stopCount] - 1. It is the last one at the content after the text. */
    public val stop: Int,
    /** The number of stops, which is at least 1. */
    public val stopCount: Int,
    /** How much of the text is read at the place that is shown, from 0 to 100. */
    public val percent: Int,
    private val percents: (Int) -> Int,
    private val positions: (Int) -> TextPosition
) {
    /** Returns [percent] as it is after a move to [stop]. */
    public fun percentAt(stop: Int): Int = percents(nearest(stop))

    /** Returns the start of [stop]. */
    public fun positionAt(stop: Int): TextPosition = positions(nearest(stop))

    internal fun nearest(stop: Int): Int = stop.coerceIn(0, stopCount - 1)

    override fun toString(): String = "ReadingProgress(stop=$stop, stopCount=$stopCount, percent=$percent)"

    /** Functions that make a [ReadingProgress]. */
    public companion object {
        /**
         * Makes evenly spaced stops for a preview of a slider. [stop] becomes the nearest one of the [stopCount]
         * stops, of which there is at least one. The start of each stop is the start of the text.
         */
        public fun preview(stop: Int, stopCount: Int): ReadingProgress {
            val count = stopCount.coerceAtLeast(1)
            return ofPages(stop.coerceIn(0, count - 1), count, isAtEnd = false) { TextPosition.Start }
        }

        internal fun ofPages(
            page: Int,
            pageCount: Int,
            isAtEnd: Boolean,
            startOf: (Int) -> TextPosition
        ): ReadingProgress = ReadingProgress(
            stop = page,
            stopCount = pageCount,
            percent = percentOfPages(page, pageCount, isAtEnd),
            percents = { percentOfPages(it, pageCount, isAtEnd = false) },
            positions = startOf
        )

        internal fun ofLines(stop: Int, percent: Int, strip: TextStrip): ReadingProgress = ReadingProgress(
            stop = stop,
            stopCount = strip.stopCount,
            percent = percent,
            percents = strip::percentOfStop,
            positions = strip::positionOfStop
        )
    }
}

/** Returns how much of a text on [pageCount] pages is read at [page], from 0 to 100. */
internal fun percentOfPages(page: Int, pageCount: Int, isAtEnd: Boolean): Int =
    if (isAtEnd) 100 else ((page + 1) * 100L / pageCount).toInt()
