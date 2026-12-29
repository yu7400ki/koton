package me.yu7400ki.koton.compose

import androidx.compose.ui.unit.Density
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
         * 40 in horizontal text. The text stands in the middle between the left and the right side.
         */
        public val Default: ReaderFramePolicy = DefaultFramePolicy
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
 * from the reader to the characters of the leftmost and the uppermost place, without annotations.
 */
public class PageFrame(public val characters: Int, public val lines: Int, public val left: Float, public val top: Float)

/**
 * Scrolled text with lines of [characters] full-width characters, which stand in the middle. [top] is the distance
 * in pixels from the reader to the characters of the first line at the beginning of the text.
 */
public class ScrollFrame(public val characters: Int, public val top: Float)

private object DefaultFramePolicy : ReaderFramePolicy {
    private val minSide = 24.dp
    private val sideOfInset = 12.dp
    private val margin = 32.dp
    private val maxScrollWidth = 600.dp
    private const val MAX_VERTICAL_CHARACTERS = 45
    private const val MAX_HORIZONTAL_CHARACTERS = 40

    override fun Density.pageFrame(space: ReaderSpace): PageFrame = with(space) {
        val clearWidth = width - 2 * sideOf(space)
        val clearHeight = height - insetTop - insetBottom - 2 * margin.toPx()
        if (writingMode == WritingMode.VerticalRl) {
            val lines = countOf((clearWidth - fontSize) / lineHeight + 1)
            PageFrame(
                characters = countOf(clearHeight / fontSize, MAX_VERTICAL_CHARACTERS),
                lines = lines,
                left = (width - fontSize - (lines - 1) * lineHeight) / 2,
                top = insetTop + margin.toPx()
            )
        } else {
            val characters = countOf(clearWidth / fontSize, MAX_HORIZONTAL_CHARACTERS)
            PageFrame(
                characters = characters,
                lines = countOf((clearHeight - 2 * fontSize) / lineHeight + 1),
                left = (width - characters * fontSize) / 2,
                top = insetTop + margin.toPx() + fontSize
            )
        }
    }

    override fun Density.scrollFrame(space: ReaderSpace): ScrollFrame = with(space) {
        val clearWidth = minOf(width - 2 * sideOf(space), maxScrollWidth.toPx())
        ScrollFrame(
            characters = countOf(clearWidth / fontSize, MAX_HORIZONTAL_CHARACTERS),
            top = insetTop + margin.toPx() + fontSize
        )
    }

    /** Returns the margin at the left and the right, which are equal so that the text is in the middle. */
    private fun Density.sideOf(space: ReaderSpace): Float =
        maxOf(minSide.toPx(), maxOf(space.insetLeft, space.insetRight) + sideOfInset.toPx())

    private fun countOf(value: Float, max: Int = Int.MAX_VALUE): Int = floor(value).toInt().coerceIn(1, max)
}
