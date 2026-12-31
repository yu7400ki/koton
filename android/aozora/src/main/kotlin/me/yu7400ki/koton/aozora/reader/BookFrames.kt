package me.yu7400ki.koton.aozora.reader

import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.floor
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.aozora.library.Spacing
import me.yu7400ki.koton.compose.PageFrame
import me.yu7400ki.koton.compose.ReaderFramePolicy
import me.yu7400ki.koton.compose.ReaderSpace
import me.yu7400ki.koton.compose.ScrollFrame

/** The longest line, after which the eyes still find the start of the next one. */
private const val MAX_CHARACTERS = 45

/** The space between two columns in characters. */
private const val COLUMN_GAP = 2

/** The shorter side of a tablet, at least. */
private val tabletSize = 600.dp

/** The height below which a window has less space above and below the text. */
private val lowHeight = 480.dp

/** The greatest part of the height without characters that is above those of a tablet. */
private val maxTabletTop = 96.dp

/** The distances around the text. The second ones of two are those in a low window. */
private class Margins(
    val side: Dp,
    /** The longest horizontal line. */
    val lineLength: Dp,
    /** The width of the vertical lines of a tablet in relation to their length. */
    val tabletWidth: Float,
    val pageTop: Pair<Dp, Dp>,
    val pageBottom: Pair<Dp, Dp>,
    val scrollTop: Pair<Dp, Dp>
)

private val Spacing.margins
    get() = when (this) {
        Spacing.Narrow -> narrow
        Spacing.Standard -> standard
        Spacing.Wide -> wide
    }

private val narrow = Margins(16.dp, 680.dp, 1.2f, 20.dp to 12.dp, 20.dp to 20.dp, 20.dp to 12.dp)
private val standard = Margins(28.dp, 600.dp, 1.1f, 32.dp to 16.dp, 28.dp to 24.dp, 32.dp to 20.dp)
private val wide = Margins(44.dp, 520.dp, 1f, 52.dp to 24.dp, 48.dp to 32.dp, 52.dp to 28.dp)

/** Returns the distance between two lines in relation to the font size. */
internal fun Spacing.lineHeightRatio(isVertical: Boolean): Float = when (this) {
    Spacing.Narrow -> 1.6f
    Spacing.Standard -> if (isVertical) 1.7f else 1.8f
    Spacing.Wide -> 2f
}

/**
 * Pages of whole lines in the middle between the left and the right side. A line that would be longer than 45
 * characters is divided into two columns.
 *
 * @param footHeight the height of the line at the foot of the reader, which is above the bar of the system.
 */
internal data class BookFramePolicy(private val spacing: Spacing, private val footHeight: Dp) : ReaderFramePolicy {
    override fun Density.pageFrame(space: ReaderSpace): PageFrame =
        if (space.writingMode == WritingMode.VerticalRl) verticalPage(space) else horizontalPage(space)

    override fun Density.scrollFrame(space: ReaderSpace): ScrollFrame {
        val top = pick(spacing.margins.scrollTop, space) + space.fontSize / 2
        return ScrollFrame(countOf { charactersOf(space, it) }, space.insetTop + top)
    }

    private fun Density.verticalPage(space: ReaderSpace): PageFrame {
        val lines = countOf { floor((spaceOf(space, it).width - space.fontSize) / space.lineHeight).toInt() + 1 }
        val area = spaceOf(space, spacing.margins)
        val width = space.fontSize + (lines - 1) * space.lineHeight
        return PageFrame(
            area.characters,
            lines,
            left = (space.width - width) / 2,
            top = area.top,
            columns = area.columns,
            columnGap = COLUMN_GAP.toFloat()
        )
    }

    private class VerticalSpace(val top: Float, val width: Float, val columns: Int, val characters: Int)

    private fun Density.spaceOf(space: ReaderSpace, margins: Margins): VerticalSpace {
        val isTablet = minOf(space.width, space.height) >= tabletSize.toPx()
        val top = space.insetTop + pick(margins.pageTop, space)
        val height = space.height - top - pick(margins.pageBottom, space) - footOf(space)
        val all = floor(height / space.fontSize).toInt().coerceAtLeast(1)
        val columns = if (all > MAX_CHARACTERS) 2 else 1
        val characters = if (columns == 2) (all - COLUMN_GAP) / 2 else all
        val length = (characters * columns + COLUMN_GAP * (columns - 1)) * space.fontSize
        // The ruby of the first line stands in the margin.
        val margin = maxOf(margins.side.toPx(), space.fontSize / 2 + 4.dp.toPx())
        val side = maxOf(margin, maxOf(space.insetLeft, space.insetRight) + 12.dp.toPx())
        val width = space.width - 2 * side
        return if (isTablet) {
            val extra = ((height - length) / 3).coerceIn(0f, maxTabletTop.toPx())
            VerticalSpace(top + extra, minOf(width, length * margins.tabletWidth), columns, characters)
        } else {
            VerticalSpace(top, width, columns, characters)
        }
    }

    private fun Density.horizontalPage(space: ReaderSpace): PageFrame {
        val isDivided = charactersIn(space, spacing.margins) > MAX_CHARACTERS
        val columns = if (isDivided) 2 else 1
        val characters =
            countOf {
                val inColumn = (charactersIn(space, it) - COLUMN_GAP) / 2
                if (isDivided) minOf(inColumn, longestLine(space, it)) else charactersOf(space, it)
            }
        val width = (characters * columns + COLUMN_GAP * (columns - 1)) * space.fontSize
        // The ruby of the first line is above it.
        val top = space.insetTop + pick(spacing.margins.scrollTop, space) + space.fontSize / 2
        val height = space.height - top - pick(spacing.margins.pageBottom, space) - footOf(space)
        val lines = floor((height - space.fontSize) / space.lineHeight).toInt() + 1
        return PageFrame(
            characters,
            lines.coerceAtLeast(1),
            left = (space.width - width) / 2,
            top = top,
            columns = columns,
            columnGap = COLUMN_GAP.toFloat()
        )
    }

    /** Returns the number of characters in a horizontal line without columns. */
    private fun Density.charactersOf(space: ReaderSpace, margins: Margins) =
        minOf(charactersIn(space, margins), longestLine(space, margins))

    private fun Density.longestLine(space: ReaderSpace, margins: Margins) =
        minOf(floor(margins.lineLength.toPx() / space.fontSize).toInt(), MAX_CHARACTERS)

    /** Returns the number of characters between the margins, which have room for a full stop beyond the line. */
    private fun Density.charactersIn(space: ReaderSpace, margins: Margins): Int {
        val inset = maxOf(space.insetLeft, space.insetRight)
        val gap = if (margins === narrow) margins.side.toPx() else maxOf(20.dp.toPx(), space.fontSize)
        val side = maxOf(margins.side.toPx(), inset + gap)
        return floor((space.width - 2 * side) / space.fontSize).toInt()
    }

    /**
     * Returns the number of lines or characters that [fitting] has between the margins, at least one. The wide margins
     * leave fewer than the standard ones, so that the choice always changes the page.
     */
    private fun countOf(fitting: (Margins) -> Int): Int {
        val count = fitting(spacing.margins)
        return (if (spacing == Spacing.Wide) minOf(count, fitting(standard) - 1) else count).coerceAtLeast(1)
    }

    private fun Density.footOf(space: ReaderSpace) = maxOf(space.insetBottom, minFootMargin.toPx()) + footHeight.toPx()

    private fun Density.pick(distances: Pair<Dp, Dp>, space: ReaderSpace): Float =
        (if (space.height < lowHeight.toPx()) distances.second else distances.first).toPx()
}

/** The distance between the line at the foot and the lower edge of the window, at least. */
internal val minFootMargin = 8.dp
