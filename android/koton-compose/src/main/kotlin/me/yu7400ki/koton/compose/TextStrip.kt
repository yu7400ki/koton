package me.yu7400ki.koton.compose

import kotlin.math.abs
import kotlin.math.ceil
import me.yu7400ki.koton.TextPosition

/** What stays in its place on the screen when scrolled text is laid out again or the size of the screen changes. */
internal sealed interface StripAnchor {
    /** The space above the first line begins at the top of the screen. */
    data object Beginning : StripAnchor

    /**
     * The space above the first line begins below the top of the screen. The first line starts [distance] pixels below a
     * place that is [readingEdge] pixels from the top of the screen.
     */
    data class AboveBeginning(val distance: Double, val readingEdge: Int) : StripAnchor

    /** The line of [position] starts [readingEdge] pixels from the top of the screen. */
    data class LineStart(val position: TextPosition, val readingEdge: Int) : StripAnchor

    /**
     * The line of [position] starts [distance] pixels below a place that is [readingEdge] pixels from the top of the
     * screen, or above it when negative. The place of the line is [height] pixels high.
     */
    data class Line(val position: TextPosition, val distance: Double, val height: Double, val readingEdge: Int) :
        StripAnchor

    /** The text is scrolled up as far as it goes. */
    data object End : StripAnchor

    /** The section after the text starts [distance] pixels below the middle of the screen, or above it when negative. */
    data class Section(val distance: Double) : StripAnchor
}

/**
 * The screen of a [TextStrip] in pixels.
 *
 * [topCover] and [bottomCover] are the heights that hide text at the top and the bottom. The line that is read starts
 * at the end of [topCover], which is called the reading edge. The last line counts as shown when it is [endCover] above
 * the bottom. [beginning] is the space above the first line. The text can be scrolled down until the first line starts
 * below [fullTopCover], which is what hides text at the top while a bar is shown there. Text without a section can be
 * scrolled up until it is [restCover] above the bottom. A section goes up to the end of [sectionCover], or to the top
 * when [endFillsScreen].
 */
internal data class StripView(
    val height: Int,
    val topCover: Int = 0,
    val bottomCover: Int = 0,
    val endCover: Int = 0,
    val beginning: Int = 0,
    val fullTopCover: Int = topCover,
    val restCover: Int = 0,
    val sectionCover: Int = topCover,
    val endFillsScreen: Boolean = false
)

/**
 * The places of lines below each other, as distances in pixels from the top of the first one. Each line starts below the
 * start of the one before.
 *
 * A line has characters from its top to its bottom, and annotations above them from its band on. The place of a line
 * starts where the characters of the line before end or where its own band does, whichever is lower. That of a line with
 * outer annotations, which fill the band, starts with the band.
 *
 * A heading that stands beside several lines is a part of the first one of them, and can end below the last one.
 *
 * @param count the number of lines, which is at least one.
 * @param startOf returns the start of a line. The starts can be in another order than the lines.
 * @param lineOf returns the line that has a position, or the nearest one.
 * @param bottoms where the characters of the lines end, without those of a heading beside them.
 * @param headingBottoms where the heading beside each line ends, or the bottom of the line without one.
 */
internal class StripLines(
    val count: Int,
    val startOf: (line: Int) -> TextPosition,
    val lineOf: (position: TextPosition) -> Int,
    private val bands: DoubleArray,
    private val tops: DoubleArray,
    private val bottoms: DoubleArray,
    headingBottoms: DoubleArray = bottoms,
    hasOuterAnnotations: (line: Int) -> Boolean = { false }
) {
    private val places =
        DoubleArray(count) {
            if (it == 0 || hasOuterAnnotations(it)) bands[it] else maxOf(bands[it], bottoms[it - 1])
        }

    /** Where each line and those before it end, with the headings beside them. */
    private val ends =
        headingBottoms.copyOf().also { for (line in 1 until count) it[line] = maxOf(it[line], it[line - 1]) }

    /** The place at which the last line and all headings end, in whole pixels. */
    val end: Int = ceil(ends[count - 1]).toInt()

    fun bandOf(line: Int): Double = bands[line]

    fun topOf(line: Int): Double = tops[line]

    /** Returns where [line] and all lines before it end, with the headings beside them. */
    fun endOf(line: Int): Double = ends[line]

    fun placeOf(line: Int): Double = places[line]

    /** Returns where the place of [line] ends, which is where that of the next one starts. */
    fun placeEnd(line: Int): Double = if (line + 1 < count) places[line + 1] else ends[line]

    /** Returns the first line for which [matches] holds, as it does for all lines after it, or [count]. */
    inline fun first(matches: (line: Int) -> Boolean): Int {
        var low = 0
        var high = count
        while (low < high) {
            val middle = (low + high) / 2
            if (matches(middle)) high = middle else low = middle + 1
        }
        return low
    }
}

/**
 * [lines] followed by a section, seen through [view]. The section is [endHeight] pixels high within [sectionHeights].
 * With null, nothing follows the lines.
 *
 * A scroll position is the distance from the top of the first line to the top of the screen, called the top.
 */
internal class TextStrip(private val lines: StripLines, private val endHeight: Int?, private val view: StripView) {
    /** The place of the section, which follows the last line. */
    val sectionStart: Int = lines.end

    /** The top at the beginning of the text. The user can scroll to tops before it, at which nothing more is read. */
    private val beginningTop = -view.beginning.toDouble()

    /** The top at which the first line starts at the reading edge, or that at the beginning when it is below the edge. */
    val firstLineTop: Double get() = topOfLine(0)

    /** The top from which the last line is shown whole. */
    private val endTop = (sectionStart - view.height + view.endCover).toDouble()

    /** Whether the section is in the middle of the screen, or above it, at the beginning of the text. */
    private val hasEarlySection = sectionStart <= beginningTop + view.height / 2.0

    /** The height of a section that is low, with which it reaches the middle of the screen. */
    private val lowSection = minOf(view.height / 2 + 1, view.height)

    /** The least distance from the top of the screen to a section that is as high as it can be. */
    private val highestSectionTop: Int =
        if (view.endFillsScreen) 0 else minOf(view.sectionCover, view.height - lowSection)

    /** The heights that the section can have. */
    val sectionHeights: IntRange =
        (if (view.endFillsScreen) view.height else lowSection)..view.height - highestSectionTop

    /** The least distance from the top of the screen to the section at any top. It does not depend on its height. */
    val leastSectionTop: Int get() = minOf(highestSectionTop, sectionStart + view.beginning)

    /** The tops that the user can scroll to. */
    val tops: ClosedFloatingPointRange<Double> = run {
        val below = endHeight?.coerceIn(sectionHeights) ?: view.restCover
        topOfLine(0, view.fullTopCover)..maxOf(beginningTop, (sectionStart + below - view.height).toDouble())
    }

    /** Whether the text fits the screen as a whole. */
    private val fitsScreen: Boolean get() = endTop <= beginningTop

    /** The number of places that a slider can move to. */
    val stopCount: Int by lazy(LazyThreadSafetyMode.NONE) {
        if (fitsScreen) 1 else minOf(maxOf(lines.first { topOfLine(it) >= endTop }, 1) + 1, lines.count)
    }

    /** Returns the top at which [line] is at [readingEdge]. */
    private fun topOfLine(line: Int, readingEdge: Int = view.topCover): Double {
        val top = lines.placeOf(line) - readingEdge
        return if (line == 0) minOf(top, beginningTop) else top
    }

    /** Returns the top at which [anchor] holds, or the nearest one that the user can scroll to. */
    fun topOf(anchor: StripAnchor): Double = when (anchor) {
        StripAnchor.Beginning -> beginningTop

        is StripAnchor.AboveBeginning ->
            minOf(lines.placeOf(0) - anchor.readingEdge - anchor.distance, beginningTop)

        is StripAnchor.LineStart -> topOfLine(lines.lineOf(anchor.position), anchor.readingEdge)

        is StripAnchor.Line -> {
            val line = lines.lineOf(anchor.position)
            val place = lines.placeOf(line)
            val height = lines.placeEnd(line) - place
            // The hidden part of the line keeps its ratio, and a part of the line stays below the reading edge.
            val below =
                if (anchor.distance < 0) {
                    maxOf(anchor.distance * height / anchor.height, ROUNDING + INEXACT - height)
                } else {
                    anchor.distance
                }
            place - anchor.readingEdge - below
        }

        StripAnchor.End -> tops.endInclusive

        is StripAnchor.Section -> sectionStart - view.height / 2.0 - anchor.distance
    }.coerceIn(tops)

    /** Returns the anchor that keeps what is on the screen at [top]. */
    fun anchorAt(top: Double): StripAnchor {
        val line = readingLineAt(top)
        return when {
            top == beginningTop -> StripAnchor.Beginning

            top < beginningTop -> StripAnchor.AboveBeginning(lines.placeOf(0) - top - view.topCover, view.topCover)

            isAtEnd(top) || line == null -> StripAnchor.Section(sectionStart - top - view.height / 2.0)

            else -> {
                val place = lines.placeOf(line)
                val height = lines.placeEnd(line) - place
                StripAnchor.Line(lines.startOf(line), place - top - view.topCover, height, view.topCover)
            }
        }
    }

    /** Returns the line whose place is at the reading edge, or null when the text is above it. */
    private fun readingLineAt(top: Double): Int? {
        // The first lines can be above the reading edge at the beginning.
        if (top <= beginningTop) return 0
        val edge = top + view.topCover + ROUNDING
        return lines.first { lines.placeEnd(it) > edge }.takeIf { it < lines.count }
    }

    /**
     * Returns whether the user is in the section at [top]. The section is in the middle of the screen then, or as high up
     * as it goes when it is already in the middle at the beginning of the text.
     */
    fun isAtEnd(top: Double): Boolean {
        if (endHeight == null) return false
        if (!hasEarlySection) return sectionStart <= top + view.height / 2.0
        return top > beginningTop && sectionStart <= top + highestSectionTop
    }

    /** Returns whether the last line is shown whole or is above the screen. */
    fun showsTextEnd(top: Double): Boolean = maxOf(top, beginningTop) >= endTop - INEXACT

    /**
     * Returns the start of the line at the reading edge. In the section, it is that of the place where the last line is
     * at the bottom of the screen.
     */
    fun positionAt(top: Double): TextPosition {
        val read = if (isAtEnd(top)) endTop.coerceIn(tops) else top
        return lines.startOf(readingLineAt(read) ?: (lines.count - 1))
    }

    /** Returns how much of the text is read, from 0 to 100, which it is when the last line is shown. */
    fun percentAt(top: Double): Int = if (showsTextEnd(top)) {
        100
    } else {
        (100 * (top - beginningTop) / (endTop - beginningTop)).toInt().coerceIn(0, 99)
    }

    /** Returns the stop of a slider nearest to [top]. */
    fun stopAt(top: Double): Int {
        if (showsTextEnd(top)) return stopCount - 1
        if (top <= beginningTop) return 0
        val line = minOf(readingLineAt(top) ?: 0, stopCount - 1)
        val next = minOf(line + 1, stopCount - 1)
        return if (abs(topOfLine(next) - top) < abs(topOfLine(line) - top)) next else line
    }

    /** Returns the position to jump to for [stop]. */
    fun positionOfStop(stop: Int): TextPosition = lines.startOf(stop.coerceIn(0, stopCount - 1))

    /** Returns [percentAt] after a jump to [stop]. */
    fun percentOfStop(stop: Int): Int = percentAt(topOfLine(stop.coerceIn(0, stopCount - 1)).coerceIn(tops))

    /** Returns the lines whose characters are not covered at [top]. The range is empty in the section. */
    fun readableLines(top: Double): IntRange {
        val start = top + view.topCover - ROUNDING
        return lines.first { lines.topOf(it) >= start } until lineEndingBelow(top + clearBottom + ROUNDING)
    }

    /**
     * Returns the lines that can be read at [top], which are the [readableLines]. A line that is higher than the space
     * between the covers can be read when a part of it fills that space.
     */
    fun spokenLines(top: Double): IntRange {
        val lines = readableLines(top)
        val line = readingLineAt(top)
        val isCut = lines.isEmpty() && line != null && this.lines.endOf(line) > top + clearBottom
        return if (isCut) line!!..line else lines
    }

    /** The distance from the top of the screen to the lowest place at which text is not covered. */
    private val clearBottom = maxOf(view.height - view.bottomCover, view.topCover + 1)

    /** The part of the screen in which nothing covers the text. */
    val clearLines: ClosedFloatingPointRange<Float> = view.topCover.toFloat()..clearBottom.toFloat()

    /** The top with which the last line ends above what covers the bottom of the screen. */
    val lastLineTop: Double = (lines.endOf(lines.count - 1) - clearBottom).coerceIn(tops)

    /** Returns the first line whose characters end below [place], or the number of lines. */
    private fun lineEndingBelow(place: Double): Int = lines.first { lines.endOf(it) > place }

    /**
     * Returns the distance from [top] to the next screen of whole lines, or to the one before when not [forward], as a
     * negative number. A line that is higher than the screen takes several screens.
     */
    fun pageDistance(top: Double, forward: Boolean): Double =
        if (forward) distanceToNextPage(top) else -distanceToPageBefore(top)

    private fun distanceToNextPage(top: Double): Double {
        val clear = clearBottom - view.topCover.toDouble()
        val shown = readableLines(top)
        val next =
            if (shown.isEmpty()) {
                // Only a part of a high line is shown. The first line that starts after it can be cut at the bottom.
                val edge = top + view.topCover + ROUNDING
                lines.first { lines.placeOf(it) > edge && topOfLine(it) > top }
            } else {
                shown.last + 1
            }
        val distance = if (next < lines.count) topOfLine(next) - top else clear
        return if (shown.isEmpty()) minOf(distance, clear) else distance
    }

    private fun distanceToPageBefore(top: Double): Double {
        val clear = clearBottom - view.topCover.toDouble()
        val shown = readableLines(top)
        // The last line that starts above the reading edge, of which a part is hidden there.
        val hidden = lines.first { lines.topOf(it) >= top + view.topCover - ROUNDING } - 1
        val last = maxOf(hidden, 0)
        val isHigh = lines.endOf(last) - lines.placeOf(last) > clear
        if (isHigh || (shown.isEmpty() && hidden >= lines.count - 1)) {
            val start = if (isHigh) maxOf(top - topOfLine(last), 0.0) else clear
            return minOf(start, clear)
        }
        val first = lines.first { lines.bandOf(it) > lines.endOf(last) - clear - INEXACT }
        return maxOf(top - topOfLine(minOf(first, last)), 0.0)
    }

    /**
     * Returns the top at which a fling from [top] ends that would end at [target].
     *
     * A line starts at the reading edge there, unless the fling reaches the end of the text or the section after it, or
     * ends inside of a line that is higher than the screen. A target outside of [tops] is returned as it is. A fling
     * goes on to another line than the one that starts at [top], unless it [continues] one that already did.
     */
    fun flingEnd(top: Double, target: Double, continues: Boolean = false): Double {
        if (target >= endTop || target <= firstLineTop) return target
        val next = lines.first { topOfLine(it) > target }
        val before = maxOf(next - 1, 0)
        val after = minOf(next, lines.count - 1)
        if (lines.placeEnd(before) - lines.placeOf(before) > clearBottom - view.topCover) return target
        val nearest = if (topOfLine(after) - target < target - topOfLine(before)) after else before
        val line =
            when {
                continues -> nearest
                target > top && topOfLine(nearest) < top + 1 -> after
                target < top && topOfLine(nearest) > top - 1 -> before
                else -> nearest
            }
        return topOfLine(line).coerceIn(tops)
    }
}

/** The part of a pixel that placing the lines on whole pixels can move them. */
private const val ROUNDING = 0.5

/** The error of calculated places. */
private const val INEXACT = 1e-3
