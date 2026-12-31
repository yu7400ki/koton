package samples

import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.input.pointer.pointerInput
import me.yu7400ki.koton.pager.ReaderPager
import me.yu7400ki.koton.pager.rememberReaderPagerState

@Composable
fun ZoomScreen(episodeId: String, pages: List<Painter>) {
    val state = rememberReaderPagerState(key = episodeId) { pages.size }
    var zoom by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    LaunchedEffect(state.settled) {
        zoom = 1f
        offset = Offset.Zero
    }
    val zooms =
        Modifier.pointerInput(Unit) {
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false)
                do {
                    val event = awaitPointerEvent()
                    // One finger on a page of its own size is for the pager.
                    if (zoom > 1f || event.changes.count { it.pressed } > 1) {
                        zoom = (zoom * event.calculateZoom()).coerceIn(1f, 4f)
                        val end = Offset(size.width.toFloat(), size.height.toFloat()) * ((zoom - 1) / 2)
                        val moved = offset + event.calculatePan()
                        offset = Offset(moved.x.coerceIn(-end.x, end.x), moved.y.coerceIn(-end.y, end.y))
                        event.changes.forEach { it.consume() }
                    }
                } while (event.changes.any { it.pressed })
            }
        }
    ReaderPager(state, Modifier.clipToBounds(), userTurnsEnabled = zoom == 1f) { page ->
        Image(
            painter = pages[page],
            contentDescription = "${page + 1} ページ",
            modifier =
                zooms.fillMaxSize().graphicsLayer {
                    scaleX = zoom
                    scaleY = zoom
                    translationX = offset.x
                    translationY = offset.y
                },
        )
    }
}
