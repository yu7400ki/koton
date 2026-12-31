package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsIgnoringVisibility
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.compose.ReaderDefaults
import me.yu7400ki.koton.compose.VisibleText

private val ribbonWidth = 12.dp

/** The ribbon of a bookmark, which hangs from the top of the page into the space above the text. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun BoxScope.PageRibbon() {
    val statusBar = WindowInsets.statusBarsIgnoringVisibility.asPaddingValues().calculateTopPadding()
    val color = MaterialTheme.colorScheme.primary
    Spacer(
        Modifier
            .align(Alignment.TopEnd)
            .windowInsetsPadding(ReaderDefaults.contentInsets.only(WindowInsetsSides.End))
            .padding(end = 22.dp)
            .size(ribbonWidth, statusBar + 10.dp)
            .drawBehind { drawRibbon(Rect(Offset.Zero, size), color) }
    )
}

/** Draws ribbons beside the lines of scrolled text with bookmarks, and [found] places below their characters. */
internal fun DrawScope.drawMarks(text: VisibleText, reading: Reading, color: Color) {
    val found = reading.found
    val first = found.binarySearch { if (it.end <= text.range.start) -1 else 1 }.inv()
    for (index in first..found.lastIndex) {
        if (found[index].start >= text.range.end) break
        for (rect in text.rects(found[index])) drawRect(color.copy(alpha = 0.3f), rect.topLeft, rect.size)
    }
    if (!reading.isScrolled) return
    val origin = reading.state.layoutOrigin ?: return
    val lines = reading.bookmarks.mapNotNull { text.layout.lineOf(it.place.position) }.toSet()
    for (line in lines.filter { it in text.lines }) {
        val rect = text.layout.lines[line].rect
        val size = Size(ribbonWidth.toPx(), minOf(rect.bottom - rect.top, 20.dp.toPx()))
        val left = origin.x - size.width - 2.dp.toPx()
        drawRibbon(Rect(Offset(left, origin.y + rect.top), size), color)
    }
}

/** Draws a ribbon with a notch at its lower end. */
private fun DrawScope.drawRibbon(place: Rect, color: Color) {
    val ribbon =
        Path().apply {
            moveTo(place.left, place.top)
            lineTo(place.right, place.top)
            lineTo(place.right, place.bottom)
            lineTo(place.center.x, place.bottom - place.width / 3)
            lineTo(place.left, place.bottom)
            close()
        }
    drawPath(ribbon, color)
}
