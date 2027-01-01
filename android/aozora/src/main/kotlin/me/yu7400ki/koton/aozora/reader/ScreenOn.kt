package me.yu7400ki.koton.aozora.reader

import android.view.Window
import android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import java.util.WeakHashMap
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.flow.receiveAsFlow

/** How long the screen stays on after the last use of the reader. */
internal val SCREEN_ON_TIME = 10.minutes

/**
 * Keeps the screen on while [isReading], until [SCREEN_ON_TIME] after the last use. A touch, a key, and a change of what
 * [place] returns are uses.
 */
@Composable
internal fun Modifier.keepsScreenOn(isReading: Boolean, place: () -> Any?): Modifier {
    if (!isReading) return this
    val touches = remember { Channel<Unit>(Channel.CONFLATED) }
    val currentPlace by rememberUpdatedState(place)
    var isUsed by remember { mutableStateOf(true) }
    LaunchedEffect(touches) {
        merge(touches.receiveAsFlow(), snapshotFlow { currentPlace() }).collectLatest {
            isUsed = true
            delay(SCREEN_ON_TIME)
            isUsed = false
        }
    }
    if (isUsed) KeepWindowOn()
    return onPreviewKeyEvent {
        touches.trySend(Unit)
        false
    }.pointerInput(touches) {
        awaitPointerEventScope {
            while (true) {
                val type = awaitPointerEvent(PointerEventPass.Initial).type
                if (type == PointerEventType.Press || type == PointerEventType.Release) touches.trySend(Unit)
            }
        }
    }
}

/** How many readers keep each window on. Two of them are in the window while the next work takes the place of another. */
private val readers = WeakHashMap<Window, Int>()

/** Keeps the screen on while this is in the composition. */
@Composable
private fun KeepWindowOn() {
    val window = LocalActivity.current?.window ?: return
    // `Modifier.keepScreenOn` can leave its flag in the window after the user has left the app and come back.
    DisposableEffect(window) {
        readers.merge(window, 1, Int::plus)
        window.addFlags(FLAG_KEEP_SCREEN_ON)
        onDispose {
            val left = readers.getValue(window) - 1
            if (left > 0) {
                readers[window] = left
            } else {
                readers.remove(window)
                window.clearFlags(FLAG_KEEP_SCREEN_ON)
            }
        }
    }
}
