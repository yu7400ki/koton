package me.yu7400ki.koton.compose

import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.TextUnit
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.WritingMode

/** What a layout depends on. Equal conditions have the same layout. */
internal data class Conditions(
    val document: Document,
    val font: FontSource,
    val mode: ReaderMode,
    val options: LayoutOptions,
    val frame: LayoutFrame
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
    private val font: FontSource,
    private val style: ReaderStyle,
    private val policy: ReaderFramePolicy,
    val area: ReaderArea,
    private val density: Density,
    /** Whether the text is shown without a layout. */
    val isSubstituted: Boolean = false
) {
    val request: LayoutRequest = requestWith(style.fontSize)

    /** Returns the request for the same input with another font size. */
    fun requestWith(fontSize: TextUnit): LayoutRequest {
        val size = with(density) { fontSize.toPx() }
        val options =
            LayoutOptions(
                fontSize = size,
                lineHeight = size * style.lineHeightRatio,
                alignment = style.alignment,
                lineAdjustment = style.lineAdjustment,
                hangingPunctuation = style.hangingPunctuation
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

        fun request(frame: LayoutFrame, left: Float, top: Float) =
            LayoutRequest(Conditions(document, font, style.mode, options, frame), fontSize, left, top)

        return with(policy) {
            if (style.mode == ReaderMode.HorizontalScroll) {
                val frame = density.scrollFrame(space)
                val lineLength = frame.characters * options.fontSize
                request(LayoutFrame.continuous(lineLength), left = (space.width - lineLength) / 2, top = frame.top)
            } else {
                val frame = density.pageFrame(space)
                val grid = LayoutFrame.grid(style.mode.writingMode, frame.characters, frame.lines)
                request(grid, frame.left, frame.top)
            }
        }
    }
}

/**
 * The conditions of a layout, and where the layout stands on the reader.
 *
 * [left] and [top] are the distances from the reader to the characters of the leftmost and the uppermost place.
 */
internal class LayoutRequest(val conditions: Conditions, val fontSize: TextUnit, val left: Float, val top: Float)

private val ReaderMode.writingMode: WritingMode
    get() = if (this == ReaderMode.VerticalPages) WritingMode.VerticalRl else WritingMode.HorizontalTb

/** Lays documents out. */
internal fun interface Typesetter {
    /** Returns the layout for [conditions], or throws a [me.yu7400ki.koton.KotonException]. */
    suspend fun layOut(conditions: Conditions): DocumentLayout
}
