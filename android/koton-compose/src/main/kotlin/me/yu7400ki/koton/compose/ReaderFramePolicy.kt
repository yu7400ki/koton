package me.yu7400ki.koton.compose

import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.floor
import me.yu7400ki.koton.WritingMode

/**
 * Decides how many characters and lines the screen holds, and where they stand. The text is laid out again only
 * when the numbers of characters and lines change.
 *
 * A reader calls it again for each new policy, so a policy can be made at every call of the reader. Its results depend
 * only on the arguments.
 */
public interface ReaderFramePolicy {
    /** Returns the page of [ReaderMode.VerticalPages] or [ReaderMode.HorizontalPages] in [space]. */
    public fun Density.pageFrame(space: ReaderSpace): PageFrame

    /** Returns the place of the lines of [ReaderMode.HorizontalScroll] in [space]. */
    public fun Density.scrollFrame(space: ReaderSpace): ScrollFrame

    /** Policies to start from. */
    public companion object {
        /**
         * Fills the space inside of the insets and margins, with lines of at most 45 characters in vertical text and
         * 40 in horizontal text. The text stands in the middle between the left and the right side. It is
         * [withMargins] with the default of each value.
         */
        public val Default: ReaderFramePolicy = withMargins()

        /**
         * Fills the space inside of the insets and margins, with the text in the middle between the left and the right
         * side. Two policies with equal values are equal.
         *
         * ```
         * DocumentReader(document, font, framePolicy = ReaderFramePolicy.withMargins(horizontal = 16.dp))
         * ```
         *
         * Horizontal lines have a further space of the font size above the first one, for its annotations. In a space
         * that is too low for a line with the margins, the line stands in the middle.
         *
         * @param horizontal the least margin at the left and the right. An inset is a part of it, except for a distance
         * of up to 12 dp from the text. The default is 24 dp.
         * @param vertical the margin between the text and the insets at the top and the bottom. The default is 32 dp.
         * @param maxVerticalCharacters the greatest number of characters in a vertical line. The default is 45.
         * @param maxHorizontalCharacters the greatest number of characters in a horizontal line. The default is 40.
         * @param maxScrollWidth the greatest width of scrolled text. The default is 600 dp.
         */
        public fun withMargins(
            horizontal: Dp = 24.dp,
            vertical: Dp = 32.dp,
            maxVerticalCharacters: Int = 45,
            maxHorizontalCharacters: Int = 40,
            maxScrollWidth: Dp = 600.dp
        ): ReaderFramePolicy = MarginFramePolicy(
            horizontal,
            vertical,
            maxVerticalCharacters,
            maxHorizontalCharacters,
            maxScrollWidth
        )
    }
}

/** The size of the reader and its content insets, and the measures of the text, in pixels. */
public class ReaderSpace(
    public val writingMode: WritingMode,
    public val width: Float,
    public val height: Float,
    public val insetLeft: Float,
    public val insetTop: Float,
    public val insetRight: Float,
    public val insetBottom: Float,
    public val fontSize: Float,
    /** The distance between the starts of two lines. */
    public val lineHeight: Float
)

/**
 * A page of [lines] lines of [characters] full-width characters. [left] and [top] are the distances in pixels
 * from the reader to the characters of the leftmost and the uppermost place, without annotations. A comma or a full
 * stop can stand beyond the end of a line, by at most half of an em.
 *
 * @param columns the number of columns that [characters] and [lines] are repeated in. The default is 1.
 * @param columnGap the space between two columns as a multiple of the font size. The default is 2.
 */
public class PageFrame(
    public val characters: Int,
    public val lines: Int,
    public val left: Float,
    public val top: Float,
    /** The number of columns that [characters] and [lines] are repeated in. */
    public val columns: Int = 1,
    /** The space between two columns as a multiple of the font size. */
    public val columnGap: Float = 2f
)

/**
 * Scrolled text with lines of [characters] full-width characters, which stand in the middle. A comma or a full stop
 * can stand beyond the end of a line, by at most half of an em. [top] is the distance in pixels from the reader to the
 * characters of the first line at the beginning of the text. The first line stands lower when a bar that is shown covers
 * this place.
 */
public class ScrollFrame(public val characters: Int, public val top: Float)

private data class MarginFramePolicy(
    val horizontal: Dp,
    val vertical: Dp,
    val maxVerticalCharacters: Int,
    val maxHorizontalCharacters: Int,
    val maxScrollWidth: Dp
) : ReaderFramePolicy {
    init {
        require(horizontal.value >= 0 && vertical.value >= 0) { "The margins are $horizontal and $vertical" }
        require(maxVerticalCharacters >= 1 && maxHorizontalCharacters >= 1) {
            "A line has at most $maxVerticalCharacters or $maxHorizontalCharacters characters"
        }
        require(maxScrollWidth.value >= 0) { "The scrolled text is at most $maxScrollWidth wide" }
    }

    override fun Density.pageFrame(space: ReaderSpace): PageFrame = with(space) {
        val clearWidth = width - 2 * sideOf(space)
        val margin = vertical.toPx()
        val clearHeight = height - insetTop - insetBottom
        if (writingMode == WritingMode.VerticalRl) {
            val length = clearHeight - margin - maxOf(margin, fontSize / 2)
            val lines = countOf((clearWidth - fontSize) / lineHeight + 1)
            PageFrame(
                characters = countOf(length / fontSize, maxVerticalCharacters),
                lines = lines,
                left = (width - fontSize - (lines - 1) * lineHeight) / 2,
                top = insetTop + if (length < fontSize) minOf(margin, middleOf(space)) else margin
            )
        } else {
            val characters = countOf(clearWidth / fontSize, maxHorizontalCharacters)
            PageFrame(
                characters = characters,
                lines = countOf((clearHeight - 2 * margin - 2 * fontSize) / lineHeight + 1),
                left = (width - characters * fontSize) / 2,
                top = insetTop + topOfHorizontalLines(space)
            )
        }
    }

    override fun Density.scrollFrame(space: ReaderSpace): ScrollFrame = with(space) {
        val clearWidth = minOf(width - 2 * sideOf(space), maxScrollWidth.toPx())
        ScrollFrame(
            characters = countOf(clearWidth / fontSize, maxHorizontalCharacters),
            top = insetTop + topOfHorizontalLines(space)
        )
    }

    /**
     * Returns the margin at the left and the right, which are equal so that the text is in the middle. It has room for
     * the punctuation beyond the ends of horizontal lines.
     */
    private fun Density.sideOf(space: ReaderSpace): Float = with(space) {
        val sideOfInset = minOf(horizontal, sideOfInset)
        val side = maxOf(horizontal.toPx(), maxOf(insetLeft, insetRight) + sideOfInset.toPx())
        if (writingMode == WritingMode.VerticalRl) side else maxOf(side, insetRight + fontSize / 2)
    }

    /** Returns the distance from the inset to the first horizontal line, which has room for its annotations. */
    private fun Density.topOfHorizontalLines(space: ReaderSpace): Float = with(space) {
        val margin = vertical.toPx()
        val top = margin + fontSize
        val isTooHigh = top + fontSize + margin > height - insetTop - insetBottom
        if (isTooHigh) minOf(top, middleOf(space)) else top
    }

    /** Returns the distance from the inset to a line in the middle between the insets. */
    private fun middleOf(space: ReaderSpace): Float = with(space) {
        ((height - insetTop - insetBottom - fontSize) / 2).coerceAtLeast(0f)
    }

    private fun countOf(value: Float, max: Int = Int.MAX_VALUE): Int = floor(value).toInt().coerceIn(1, max)

    private companion object {
        /** The greatest distance from the text to an inset at its side that is wider than the margin. */
        val sideOfInset = 12.dp
    }
}
