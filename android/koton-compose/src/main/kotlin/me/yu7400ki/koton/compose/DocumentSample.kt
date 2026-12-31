package me.yu7400ki.koton.compose

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException

/**
 * Shows the first lines of [document] that fit. It takes no input.
 *
 * It fills the space that it is given, with the first page of the pages of [style] or the first whole lines of its
 * scrolled text. The lines stay until those for other arguments are ready.
 *
 * When these lines fit in the space, the parts of Latin letters below a line, as in "g", can stand out of it. Lines that
 * are longer or higher than the space are cut at its edges.
 *
 * @param document the text and its images, each of which is a frame with the description.
 * @param font the font of all characters.
 * @param modifier applied to the whole sample.
 * @param style the direction, the size, and the distances of the text. The default is [ReaderStyle.Default].
 * @param colors the colors of the text and the page. The default is [ReaderDefaults.colors].
 * @param framePolicy decides the place of the text in the sample, which has no insets. The default has margins of 8 dp,
 * and is one of [ReaderFramePolicy.withMargins].
 * @param failure shown when the font or the layout failed. The second argument tries again. The default is
 * [ReaderDefaults.Failure].
 */
@Composable
public fun DocumentSample(
    document: Document,
    font: FontSpec,
    modifier: Modifier = Modifier,
    style: ReaderStyle = ReaderStyle.Default,
    colors: ReaderColors = ReaderDefaults.colors(),
    framePolicy: ReaderFramePolicy = ReaderFramePolicy.withMargins(horizontal = 8.dp, vertical = 8.dp),
    failure: @Composable (KotonException, retry: () -> Unit) -> Unit = { error, retry ->
        ReaderDefaults.Failure(error, retry, colors)
    }
) {
    val state = remember { DocumentReaderState("sample") }
    LaidOutText(
        document = document,
        font = font,
        state = state,
        style = style,
        framePolicy = framePolicy,
        contentInsets = WindowInsets(0),
        modifier = modifier
    ) {
        val text = state.textOf(document)
        val lines = text?.visibleText()?.wholeLinesWithin(state.area.height)
        // Parts of characters can stand out of their lines, which is no reason to cut them.
        val clip = if (lines == null || lines.isWithin(state.area)) Modifier else Modifier.clipToBounds()
        Box(Modifier.fillMaxSize().then(clip).background(colors.background)) {
            val substituted = state.substituted
            val error = state.failure
            val look = TextLook(colors, image = { ReaderDefaults.Image(it, colors) })
            when {
                error != null -> failure(error, state::retry)
                substituted != null -> SubstituteText(substituted, firstBlock = 0, look)
                lines != null -> LaidOutPage(lines, look)
            }
        }
    }
}

/**
 * Returns this text up to the last line that ends within [height], but at least with the first line. In horizontal text,
 * a heading that ends below it is left out with the lines beside it.
 */
private fun VisibleText.wholeLinesWithin(height: Int): VisibleText {
    val fits = { line: Int -> layout.lines[line].rect.bottom + origin.y <= height + INEXACT }
    val last = (if (layout.isVertical) lines.lastOrNull(fits) else lines.takeWhile(fits).lastOrNull()) ?: lines.first
    return if (last == lines.last) this else checkNotNull(VisibleText.of(layout, lines.first..last, origin))
}

/** Returns whether all lines are inside of [area]. */
private fun VisibleText.isWithin(area: ReaderArea): Boolean = lines.all { line ->
    val rect = layout.lines[line].rect.toRect().translate(origin)
    val isInWidth = rect.left >= -INEXACT && rect.right <= area.width + INEXACT
    isInWidth && rect.top >= -INEXACT && rect.bottom <= area.height + INEXACT
}

/** The error of calculated places in pixels. */
private const val INEXACT = 0.01f
