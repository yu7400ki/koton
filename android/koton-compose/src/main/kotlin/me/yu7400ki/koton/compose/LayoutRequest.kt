package me.yu7400ki.koton.compose

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.TextUnit
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.WritingMode

/** What a layout depends on. Equal conditions have the same layout. */
internal data class Conditions(
    val document: Document,
    val font: FontSpec,
    val mode: ReaderMode,
    val options: LayoutOptions,
    val frame: LayoutFrame,
    /** The note that is laid out alone, or null for the whole document. */
    val note: Int? = null
)

/** The size of a reader and its content insets in pixels. */
internal data class ReaderArea(
    val width: Int,
    val height: Int,
    val insetLeft: Int = 0,
    val insetTop: Int = 0,
    val insetRight: Int = 0,
    val insetBottom: Int = 0
)

/** What the app and the screen ask a reader to show. */
internal class ReaderInput(
    val document: Document,
    private val font: FontSpec,
    private val style: ReaderStyle,
    private val policy: ReaderFramePolicy,
    val area: ReaderArea,
    val density: Density,
    /** Whether the text is shown without a layout. */
    val isSubstituted: Boolean = false,
    private val note: Int? = null
) {
    val request: LayoutRequest = requestWith(style.fontSize)

    /** Returns whether [other] shows the same text in the same places as this one, whatever its policy is. */
    fun showsTheSameAs(other: ReaderInput): Boolean = request == other.request &&
        area == other.area &&
        density == other.density &&
        isSubstituted == other.isSubstituted

    /** Returns the request for the same input with another font size. */
    fun requestWith(fontSize: TextUnit): LayoutRequest {
        // The layout fails for a size in another unit as for one of 0.
        val size = if (fontSize.isSp) with(density) { fontSize.toPx() } else 0f
        val options =
            LayoutOptions(
                fontSize = size,
                lineHeight = size * style.lineHeightRatio,
                alignment = style.alignment,
                lineAdjustment = style.lineAdjustment,
                hangingPunctuation = style.hangingPunctuation,
                notePlacement = style.notePlacement,
                noteScale = style.noteScale,
                noteIndent = style.noteIndent ?: LayoutOptions(size, notePlacement = style.notePlacement).noteIndent
            )
        val space =
            ReaderSpace(
                writingMode = style.mode.writingMode,
                width = area.width.toFloat(),
                height = area.height.toFloat(),
                insetLeft = area.insetLeft.toFloat(),
                insetTop = area.insetTop.toFloat(),
                insetRight = area.insetRight.toFloat(),
                insetBottom = area.insetBottom.toFloat(),
                fontSize = options.fontSize,
                lineHeight = options.lineHeight
            )

        fun request(frame: LayoutFrame, left: Float, top: Float, size: Size) =
            LayoutRequest(Conditions(document, font, style.mode, options, frame, note), fontSize, left, top, size)

        return with(policy) {
            if (style.mode == ReaderMode.HorizontalScroll) {
                val frame = density.scrollFrame(space)
                val line = scrolledLine(frame.characters, options, space.width)
                val textSize = Size(line.length, (space.height - frame.top).coerceAtLeast(0f))
                request(LayoutFrame.continuous(line.length), line.left, frame.top, textSize)
            } else {
                val frame = density.pageFrame(space)
                val grid = LayoutFrame.grid(style.mode.writingMode, frame.characters, frame.lines)
                val along = frame.characters * options.fontSize
                val across = (frame.lines - 1) * options.lineHeight + options.fontSize
                val textSize = if (style.mode == ReaderMode.VerticalPages) Size(across, along) else Size(along, across)
                request(grid, frame.left, frame.top, textSize)
            }
        }
    }
}

/** The place of the lines of scrolled text. [length] includes the room for punctuation beyond the end of a line. */
internal data class ScrolledLine(val left: Float, val length: Float)

/**
 * Places lines of [characters] full-width characters in the middle of [width]. When the margin has no room for the
 * punctuation beyond the end of a line, the lines are one character shorter. A line of one character stays, and nothing
 * hangs from it.
 */
internal fun scrolledLine(characters: Int, options: LayoutOptions, width: Float): ScrolledLine {
    val hangs = options.alignment == TextAlignment.Justify && options.hangingPunctuation
    val room = if (hangs) options.fontSize / 2 else 0f

    fun marginOf(count: Int) = (width - count * options.fontSize) / 2
    val lacksRoom = marginOf(characters) < room - ROUNDING * options.fontSize
    val count = if (lacksRoom && characters > 1) characters - 1 else characters
    val left = marginOf(count)
    return ScrolledLine(left, length = count * options.fontSize + if (count > 1) room else left.coerceIn(0f, room))
}

/** The error of a calculated length in relation to the font size. */
private const val ROUNDING = 0.01f

/**
 * The conditions of a layout, and where the layout stands on the reader.
 *
 * [left] and [top] are the distances from the reader to the characters of the leftmost and the uppermost place, and
 * [size] is that of a page, or of the space that scrolled text has at its beginning.
 */
internal data class LayoutRequest(
    val conditions: Conditions,
    val fontSize: TextUnit,
    val left: Float,
    val top: Float,
    val size: Size
)

private val ReaderMode.writingMode: WritingMode
    get() = if (this == ReaderMode.VerticalPages) WritingMode.VerticalRl else WritingMode.HorizontalTb

/** Lays documents out. */
internal fun interface Typesetter {
    /** Returns the layout for [conditions], or throws a [me.yu7400ki.koton.KotonException]. */
    suspend fun layOut(conditions: Conditions): DocumentLayout
}
