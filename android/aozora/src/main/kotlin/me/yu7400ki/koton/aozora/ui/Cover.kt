package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentSample
import me.yu7400ki.koton.compose.ReaderColors
import me.yu7400ki.koton.compose.ReaderFramePolicy
import me.yu7400ki.koton.compose.ReaderStyle

/** The height of a cover for a width of 1. */
private const val COVER_HEIGHT = 148f / 105

/**
 * A paperback that opens to the right, with the title and the author in vertical lines. All works of an author have the
 * same color.
 *
 * It shows what fits, and nothing of it to a screen reader. The title has to stand beside it as normal text.
 *
 * @param width the width of the cover, to which the size of its text belongs.
 */
@Composable
fun Cover(work: WorkInfo, font: FontSpec, width: Dp) {
    val title =
        remember(work.title, work.subtitle) {
            buildDocument {
                paragraph(work.title)
                if (work.subtitle.isNotEmpty()) paragraph(work.subtitle, ParagraphFormat(scale = 0.7f))
            }
        }
    val author =
        remember(work.authors) {
            buildDocument { paragraph(work.authors, ParagraphFormat(alignment = TextAlignment.End)) }
        }
    val (paper, ink) = coverColors(MaterialTheme.colorScheme).let { it[work.authors.hashCode().mod(it.size)] }
    val authorSize = (width * 0.095f).coerceAtLeast(10.dp)
    Surface(
        Modifier.size(width, width * COVER_HEIGHT).clearAndSetSemantics {},
        shape = RoundedCornerShape(topStart = 3.dp, topEnd = 6.dp, bottomEnd = 6.dp, bottomStart = 3.dp),
        color = paper
    ) {
        Row {
            CoverText(author, font, authorSize, ink, Modifier.width(authorSize + 16.dp))
            CoverText(title, font, width * 0.17f, ink, Modifier.weight(1f))
            Box(Modifier.width(5.dp).fillMaxHeight().background(ink.copy(alpha = 0.18f)))
        }
    }
}

/** The colors of the paper with those of the text on it. */
internal fun coverColors(scheme: ColorScheme): List<Pair<Color, Color>> = listOf(
    scheme.primaryContainer to scheme.onPrimaryContainer,
    scheme.secondaryContainer to scheme.onSecondaryContainer,
    scheme.tertiaryContainer to scheme.onTertiaryContainer
)

/** The start of [text] in characters of [size], which the font scale of the device does not change. */
@Composable
private fun CoverText(text: Document, font: FontSpec, size: Dp, color: Color, modifier: Modifier) {
    DocumentSample(
        text,
        font,
        modifier.fillMaxHeight(),
        style = ReaderStyle(fontSize = with(LocalDensity.current) { size.toSp() }, lineHeightRatio = 1.4f),
        colors = ReaderColors(text = color, background = Color.Transparent),
        framePolicy = CoverMargins
    )
}

private val CoverMargins = ReaderFramePolicy.withMargins(horizontal = 8.dp, vertical = 10.dp)
