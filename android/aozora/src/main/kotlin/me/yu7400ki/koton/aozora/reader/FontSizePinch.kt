package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import me.yu7400ki.koton.aozora.library.FONT_SIZES
import me.yu7400ki.koton.compose.ReaderSelection

/** The ratio of the distances between two fingers from which they change the size. */
private const val LEAST_RATIO = 1.1f

/** The font size that two fingers choose. */
@Stable
internal class FontSizePinch {
    /** The size that takes the place of the saved one while the fingers change it, or null at other times. */
    var size: Int? by mutableStateOf(null)
        private set

    /** Shows the size [start] changed by [ratio], the change of the distance between the fingers. */
    fun change(start: Int, ratio: Float) {
        if (size != null || ratio !in 1 / LEAST_RATIO..LEAST_RATIO) size = scaled(start, ratio)
    }

    /** Ends the change, and returns the last size, or null when the fingers have changed nothing. */
    fun end(): Int? = size.also { size = null }
}

/** Returns [size] changed by [ratio], of which the first [LEAST_RATIO] changes nothing. */
private fun scaled(size: Int, ratio: Float): Int {
    val change =
        when {
            ratio > LEAST_RATIO -> ratio / LEAST_RATIO
            ratio < 1 / LEAST_RATIO -> ratio * LEAST_RATIO
            else -> 1f
        }
    return (size * change).roundToInt().coerceIn(FONT_SIZES)
}

/**
 * Changes the [saved] size with two fingers while [canStart] returns true. [pinch] has the size that they choose, which
 * [onSelect] gets when one of them is lifted. A gesture that changes the [selection] keeps doing so.
 */
@Composable
internal fun Modifier.pinchesFontSize(
    pinch: FontSizePinch,
    saved: Int,
    selection: ReaderSelection,
    canStart: () -> Boolean,
    onSelect: (Int) -> Unit
): Modifier {
    val currentSaved by rememberUpdatedState(saved)
    val currentCanStart by rememberUpdatedState(canStart)
    val currentOnSelect by rememberUpdatedState(onSelect)
    return pointerInput(pinch, selection) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            val selected = selection.range
            // A handle of the selection takes the touch.
            val isTaken = awaitPointerEvent(PointerEventPass.Final).changes.any { it.isConsumed } && selected != null
            try {
                followFingers(
                    pinch,
                    size = { pinch.size ?: currentSaved },
                    canStart = { !isTaken && selection.range == selected && currentCanStart() },
                    onLift = { pinch.end()?.let { if (it != currentSaved) currentOnSelect(it) } }
                )
            } finally {
                pinch.end()
            }
        }
    }
}

/** Follows the fingers until all are lifted. After the start of a pinch, the text below sees nothing of them. */
private suspend fun AwaitPointerEventScope.followFingers(
    pinch: FontSizePinch,
    size: () -> Int,
    canStart: () -> Boolean,
    onLift: () -> Unit
) {
    var isPinch = false
    var fingers = 1
    var start = size()
    var distance = 0f
    while (fingers > 0) {
        val event = awaitPointerEvent(PointerEventPass.Initial)
        // The system cancels a gesture with changes that are consumed from the start.
        if (event.changes.any { it.isConsumed }) return
        val pressed = event.changes.count { it.pressed }
        if (pressed >= 2 && !isPinch) isPinch = canStart()
        if (isPinch) {
            if (pressed < 2) {
                if (fingers >= 2) onLift()
            } else if (pressed != fingers) {
                start = size()
                distance = event.fingerDistance()
            } else if (distance > 0f) {
                pinch.change(start, event.fingerDistance() / distance)
            }
            event.changes.forEach { it.consume() }
        }
        fingers = pressed
    }
}

/** Returns the mean distance of the fingers on the screen from the middle of them. */
private fun PointerEvent.fingerDistance(): Float {
    val places = changes.filter { it.pressed }.map { it.position }
    val middle = places.fold(Offset.Zero, Offset::plus) / places.size.toFloat()
    return places.map { (it - middle).getDistance() }.average().toFloat()
}

/** The [size] that two fingers choose, in large digits. */
@Composable
internal fun PinchedSize(size: Int, modifier: Modifier = Modifier) {
    Surface(
        modifier,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        shape = MaterialTheme.shapes.extraLarge
    ) {
        Text(
            "$size",
            Modifier.padding(28.dp, 16.dp),
            style = MaterialTheme.typography.displaySmall.copy(fontFeatureSettings = "tnum")
        )
    }
}
