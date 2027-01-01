package me.yu7400ki.koton.aozora.reader

import android.content.Context
import android.text.format.DateFormat
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import kotlin.math.abs
import kotlinx.coroutines.delay
import me.yu7400ki.koton.compose.DocumentReaderState
import me.yu7400ki.koton.compose.ReaderColors
import me.yu7400ki.koton.compose.ReaderDefaults

/** The greatest height of the page that fades in above the line at the foot. */
private val fadeHeight = 16.dp

/** The height of the characters at the foot, which grow less with the font scale than the other text. */
@Composable
internal fun footTextHeight(): Dp = 16.dp * LocalDensity.current.fontScale.coerceAtMost(1.3f)

/** The height of the reader that the line at the foot takes from scrolled text. */
@Composable
internal fun footLineHeight(): Dp {
    val inset = ReaderDefaults.contentInsets.asPaddingValues().calculateBottomPadding()
    return maxOf(inset, minFootMargin) + footTextHeight() + 4.dp
}

/** The time and the number of the page at the foot of the screen, where they stay while the pages turn. */
@Composable
internal fun BoxScope.PageFoot(reading: Reading, colors: ReaderColors) {
    val state = reading.state
    val progress = state.progress ?: return
    if (reading.isScrolled || state.isAtEnd) return
    FootLine("${progress.stop + 1} / ${progress.stopCount}", colors, Modifier.align(Alignment.BottomCenter))
}

/** The time and the read part in the last [height] of the reader. The text goes behind them until its end is shown. */
@Composable
internal fun BoxScope.ScrollFoot(reading: Reading, height: Dp, colors: ReaderColors) {
    val state = reading.state
    // A scroll changes the progress with each line, and this less often.
    val isShown by remember(reading) {
        derivedStateOf {
            reading.isScrolled &&
                state.progress.let { it != null && it.percent < 100 }
        }
    }
    if (!isShown) return
    // The origin of the layout changes in every frame of a scroll, so that only the drawing reads it.
    Box(Modifier.fillMaxSize().drawBehind { drawFootEdge(state, height, colors.background) })
    FootLine(reading.readPart, colors, Modifier.align(Alignment.BottomCenter))
}

@Composable
internal fun FootLine(place: String, colors: ReaderColors, modifier: Modifier) {
    val context = LocalContext.current
    val time by produceState(context.formatted(LocalTime.now())) {
        while (true) {
            delay(60_000L - System.currentTimeMillis() % 60_000)
            value = context.formatted(LocalTime.now())
        }
    }
    val height = footTextHeight()
    val density = LocalDensity.current
    val style =
        MaterialTheme.typography.bodySmall.copy(
            color = colors.text.copy(alpha = 0.7f),
            fontSize = with(density) { (height * 0.75f).toSp() },
            lineHeight = with(density) { height.toSp() }
        )
    val insets = ReaderDefaults.contentInsets
    val bottom = maxOf(insets.asPaddingValues().calculateBottomPadding(), minFootMargin)
    Row(
        modifier
            .fillMaxWidth()
            .windowInsetsPadding(insets.only(WindowInsetsSides.Horizontal))
            .padding(start = 28.dp, end = 28.dp, bottom = bottom)
            .height(height)
            .clearAndSetSemantics {},
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        for (text in listOf(time, place)) {
            Text(text, maxLines = 1, style = style)
        }
    }
}

/** Returns [time] in the format of the status bar. */
internal fun Context.formatted(time: LocalTime): String {
    // The activity is always in Japanese, and the format can depend on the language of the device.
    val is24Hour = DateFormat.is24HourFormat(applicationContext)
    return time.format(DateTimeFormatter.ofPattern(if (is24Hour) "H:mm" else "h:mm"))
}

/** Draws the page behind the line at the foot. It fades over a line of the text that it cuts, and never over a whole one. */
private fun DrawScope.drawFootEdge(state: DocumentReaderState, foot: Dp, color: Color) {
    val edge = size.height - foot.toPx()
    drawRect(color, Offset(0f, edge), Size(size.width, foot.toPx()))
    val layout = state.layout ?: return
    val y = edge - (state.layoutOrigin ?: return).y
    val limit = fadeHeight.toPx()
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
