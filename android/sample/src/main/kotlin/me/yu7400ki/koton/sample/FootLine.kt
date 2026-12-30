package me.yu7400ki.koton.sample

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import kotlin.math.abs
import kotlinx.coroutines.delay
import me.yu7400ki.koton.compose.DocumentReaderState
import me.yu7400ki.koton.compose.ReaderColors

/** The largest height of the fade above the line at the foot. */
private val footFadeHeight = 16.dp

private val timeFormat = DateTimeFormatter.ofPattern("H:mm")

/** Shows the time in the last [height] of the reader. Text that [scrolls] passes behind it until its end is shown. */
@Composable
fun BoxScope.FootLine(state: DocumentReaderState, height: Dp, scrolls: Boolean, colors: ReaderColors) {
    val isTextEndShown by remember(state) { derivedStateOf { state.progress?.percent == 100 } }
    if (scrolls && isTextEndShown) return
    val time by produceState(LocalTime.now()) {
        while (true) {
            delay(60_000L - System.currentTimeMillis() % 60_000)
            value = LocalTime.now()
        }
    }
    // The origin of the layout changes in every frame of a scroll, so that only the drawing reads it.
    if (scrolls) Box(Modifier.fillMaxSize().drawBehind { drawFootEdge(state, height, colors.background) })
    Box(Modifier.align(Alignment.BottomCenter).height(height), contentAlignment = Alignment.TopCenter) {
        BasicText(time.format(timeFormat), style = labelStyle(colors.text).copy(fontSize = 12.sp))
    }
}

/** Draws the page behind the line at the foot. It fades over a line of the text that it cuts, and never over a whole one. */
private fun DrawScope.drawFootEdge(state: DocumentReaderState, foot: Dp, color: Color) {
    val edge = size.height - foot.toPx()
    drawRect(color, Offset(0f, edge), Size(size.width, foot.toPx()))
    val layout = state.layout ?: return
    val y = edge - (state.layoutOrigin ?: return).y
    val limit = footFadeHeight.toPx()
    val lines = layout.linesBetween(y - limit, y).map { layout.lines[it].rect }
    val height = minOf(lines.minOfOrNull { abs(it.bottom - y) } ?: limit, limit)
    if (height == 0f) return
    // The annotations of a line that is below the edge are hidden.
    val isCut = lines.any { it.top < y - 0.5f && it.bottom > y + 0.5f }
    drawRect(
        Brush.verticalGradient(listOf(if (isCut) color.copy(alpha = 0f) else color, color), edge - height, edge),
        Offset(0f, edge - height),
        Size(size.width, height)
    )
}
