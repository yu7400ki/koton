package me.yu7400ki.koton.compose

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.pointerInput
import me.yu7400ki.koton.TextHit

/**
 * Calls [onLongPress] with the character of [state] that one finger holds. The rest of that gesture turns no page.
 * With null, it takes no gesture.
 */
@Composable
internal fun Modifier.detectsLongPresses(state: DocumentReaderState, onLongPress: ((TextHit) -> Unit)?): Modifier {
    val currentOnLongPress by rememberUpdatedState(onLongPress)
    if (onLongPress == null) return this
    return pointerInput(state) {
        awaitEachGesture {
            val down = awaitFirstDown()
            if (!isHeld(down) || state.isMoving) return@awaitEachGesture
            val hit = state.hitTest(down.position)?.takeIf { it.isInside && !it.character.isEmpty }
            if (hit == null) return@awaitEachGesture
            currentOnLongPress?.invoke(hit)
            do {
                val changes = awaitPointerEvent(PointerEventPass.Initial).changes
                changes.forEach { it.consume() }
            } while (changes.any { it.pressed })
        }
    }
}

/** Waits for as long as a long press takes, and returns whether [down] stayed in its place as the only finger. */
internal suspend fun AwaitPointerEventScope.isHeld(down: PointerInputChange): Boolean =
    withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
        while (true) {
            val change = awaitPointerEvent().changes.singleOrNull() ?: break
            val distance = (change.position - down.position).getDistance()
            if (change.isConsumed || !change.pressed || distance > viewConfiguration.touchSlop) break
        }
    } == null
