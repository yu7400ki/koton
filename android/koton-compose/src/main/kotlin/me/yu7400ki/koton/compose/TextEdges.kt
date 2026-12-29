package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.unit.dp

/** The height over which text fades into the page at an edge that cuts it. */
private val edgeFadeHeight = 8.dp

/** The part of a pixel that placing the lines on whole pixels can move them. */
private const val PIXEL_ROUNDING = 0.5f

/**
 * The page behind the part that covers the top of the screen, down to the line that is read.
 *
 * [text] that rests with a whole line there starts with it, and other text fades in. The change between the two after
 * the edges came to rest is gradual. Without a cover, the text reaches the top of the screen.
 */
@Composable
internal fun TopEdge(text: ScrolledText, look: TextLook) {
    val settled by rememberSettling { look.obscuredEdges().isSettled }
    Spacer(
        Modifier.drawBehind {
            val cover = look.obscuredEdges().top.toPx()
            if (cover <= 0f) return@drawBehind
            drawPage(0f, cover, look.colors.background)
            val gap = readingGap.toPx()
            val edge = cover + gap
            val color = look.colors.background.let { it.copy(alpha = it.alpha * minOf(cover / gap, 1f)) }
            val line = text.restingLineStart(cover..edge + edgeFadeHeight.toPx())
            drawEdge(cover, line, settled, color) { page ->
                drawPage(cover, edge, page)
                fadePage(edge, edge + edgeFadeHeight.toPx(), page, page.copy(alpha = 0f))
            }
        }
    )
}

/**
 * The page behind the parts that cover the bottom of the screen. [text] that rests with the end of a line right above
 * them ends with it, and other text fades out.
 */
@Composable
internal fun BottomEdge(text: ScrolledText, look: TextLook) {
    val settled by rememberSettling { look.obscuredEdges().isSettled }
    Spacer(
        Modifier.drawBehind {
            val edge = bottomEdgeOf(text, look.obscuredEdges()) ?: return@drawBehind
            val line = text.restingLineEnd(edge.top - edge.fadeHeight..edge.top)
            drawEdge(size.height, line, settled, look.colors.background) { page ->
                drawPage(edge.top, size.height, page)
                fadePage(edge.top - edge.fadeHeight, edge.top, page.copy(alpha = 0f), page)
            }
        }
    )
}

/** The edge at [top] pixels from the top of the screen, above which text fades out over [fadeHeight]. */
internal class TextEdge(val top: Float, val fadeHeight: Float) {
    /**
     * Returns the opacity of the annotations of a line with characters from [lineTop] to [lineBottom]. Those of a whole
     * line above the edge are opaque.
     */
    fun annotationAlpha(lineTop: Float, lineBottom: Float): Float =
        if (lineBottom <= top + PIXEL_ROUNDING) 1f else ((top - lineTop) / fadeHeight).coerceIn(0f, 1f)
}

/**
 * Returns the edge where [text] ends above what covers the bottom of the screen, or null when nothing does. The space
 * at the foot ends the text only while that goes on.
 *
 * The fade above controls is lower than the one above the foot, whose upper end stays while they cover it.
 */
internal fun DrawScope.bottomEdgeOf(text: ScrolledText, edges: ObscuredEdges): TextEdge? {
    val foot = if (text.isTextEndShown) 0f else edges.foot.toPx()
    val cover = maxOf(foot, edges.bottom.toPx())
    if (cover <= 0f) return null
    val footFade = if (foot > 0f) foot + footFadeHeight.toPx() - cover else 0f
    return TextEdge(size.height - cover, maxOf(edgeFadeHeight.toPx(), footFade))
}

/**
 * Draws the page in [color] over the part of a text that is beyond its edge.
 *
 * [fade] draws an edge that cuts lines. With [settled] rising to 1, that edge becomes the one at [line], where a line
 * starts or ends, with the page from there to [outer].
 */
private fun DrawScope.drawEdge(
    outer: Float,
    line: Float?,
    settled: Float,
    color: Color,
    fade: DrawScope.(Color) -> Unit
) {
    if (line == null || settled == 0f) {
        fade(color)
        return
    }
    val start = minOf(outer, line)
    val end = maxOf(outer, line)
    if (settled < 1f) {
        clipRect(top = start, bottom = end) { fade(color) }
        val beyond = color.copy(alpha = color.alpha * (1 - settled))
        if (outer < line) clipRect(top = line) { fade(beyond) } else clipRect(bottom = line) { fade(beyond) }
    }
    drawPage(start, end, color.copy(alpha = color.alpha * settled))
}

/** Draws the page in [color] from [start] down to [end]. */
private fun DrawScope.drawPage(start: Float, end: Float, color: Color) {
    if (end > start) drawRect(color, topLeft = Offset(0f, start), size = Size(size.width, end - start))
}

/** Draws the page from [start] down to [end], from the color [first] to [last]. */
private fun DrawScope.fadePage(start: Float, end: Float, first: Color, last: Color) {
    val brush = Brush.verticalGradient(listOf(first, last), startY = start, endY = end)
    drawRect(brush, topLeft = Offset(0f, start), size = Size(size.width, end - start))
}
