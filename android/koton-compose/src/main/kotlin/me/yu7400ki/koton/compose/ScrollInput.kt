package me.yu7400ki.koton.compose

import android.view.ViewConfiguration
import androidx.compose.animation.core.AnimationState
import androidx.compose.animation.core.DecayAnimationSpec
import androidx.compose.animation.core.animateDecay
import androidx.compose.animation.core.calculateTargetValue
import androidx.compose.animation.rememberSplineBasedDecay
import androidx.compose.foundation.gestures.FlingBehavior
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.ScrollScope
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.overscroll
import androidx.compose.foundation.rememberOverscrollEffect
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.sign
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The distance that an arrow key scrolls. */
private val arrowKeyDistance = 120.dp

/** Scrolls [text] with a pointer. A fling slows down to where a line starts at the reading edge. */
@Composable
internal fun Modifier.scrollsText(text: ScrolledText): Modifier {
    val decay = rememberSplineBasedDecay<Float>()
    val context = LocalContext.current
    val density = LocalDensity.current
    val minVelocity = remember(context, density) { ViewConfiguration.get(context).scaledMinimumFlingVelocity.toFloat() }
    val fling = remember(text, decay, minVelocity) { TextFling(text, decay, minVelocity) }
    val overscroll = rememberOverscrollEffect()
    return overscroll(overscroll).scrollable(
        state = text.scrollable,
        orientation = Orientation.Vertical,
        overscrollEffect = overscroll,
        reverseDirection = true,
        flingBehavior = fling
    ).nestedScroll(remember(text) { EndFirst(text) }).pointerInput(text) {
        try {
            awaitPointerEventScope {
                while (true) text.isTouched = awaitPointerEvent(PointerEventPass.Final).changes.any { it.pressed }
            }
        } finally {
            text.isTouched = false
        }
    }
}

/** Brings the content after [text] up before a part of it scrolls. */
private class EndFirst(private val text: ScrolledText) : NestedScrollConnection {
    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset =
        if (available.y < 0) Offset(0f, -text.scrollable.dispatchRawDelta(-available.y)) else Offset.Zero
}

/** A text that is released slower than [minVelocity] stays where it is. */
private class TextFling(
    private val text: ScrolledText,
    private val decay: DecayAnimationSpec<Float>,
    private val minVelocity: Float
) : FlingBehavior {
    override suspend fun ScrollScope.performFling(initialVelocity: Float): Float {
        if (abs(initialVelocity) < minVelocity) return 0f
        return withContext(UnscaledMotion) {
            var run = run(initialVelocity, continues = false)
            while (run.hasOtherStrip) run = run(run.velocity, continues = true)
            run.velocity
        }
    }

    /** Scrolls until the text rests or reaches an end, or the lines or the screen change. */
    private suspend fun ScrollScope.run(velocity: Float, continues: Boolean): FlingRun {
        val strip = text.strip
        val distance = text.flingDistance(decay.calculateTargetValue(0f, velocity), continues)
        var moved = 0f
        var end: FlingRun? = null
        AnimationState(initialValue = 0f, initialVelocity = decay.velocityFor(distance)).animateDecay(decay) {
            val step = value - moved
            val taken = scrollBy(step)
            moved = value
            end =
                when {
                    abs(step - taken) > 0.5f -> FlingRun(this.velocity)
                    text.strip !== strip -> FlingRun(this.velocity, hasOtherStrip = true)
                    else -> null
                }
            if (end != null) cancelAnimation()
        }
        return end ?: FlingRun(0f).also { scrollBy(distance - moved) }
    }
}

/** How a part of a fling ended, with the [velocity] that it still had. */
private class FlingRun(val velocity: Float, val hasOtherStrip: Boolean = false)

/** Returns the velocity at which this animation moves by [distance]. */
private fun DecayAnimationSpec<Float>.velocityFor(distance: Float): Float {
    val goal = abs(distance)
    var low = 0f
    var high = 1_000f
    while (calculateTargetValue(0f, high) < goal) high *= 2
    repeat(VELOCITY_STEPS) {
        val middle = (low + high) / 2
        if (calculateTargetValue(0f, middle) < goal) low = middle else high = middle
    }
    return high * sign(distance)
}

private const val VELOCITY_STEPS = 24

/** Lets a fling move when the animations of the device are turned off. */
private object UnscaledMotion : MotionDurationScale {
    override val scaleFactor: Float = 1f
}

/**
 * Scrolls [text] with the keys that move through a page, and calls [onPress] for the keys that press a button. While
 * the focus is on a part inside, only the page keys scroll, and the other keys belong to that part. The arrows with a
 * Shift key, which extend a selection, belong to the parts around the text.
 */
@Composable
internal fun Modifier.scrollsTextByKeys(text: ScrolledText, onPress: (() -> Unit)?): Modifier {
    val scope = rememberCoroutineScope()
    val arrowDistance = with(LocalDensity.current) { arrowKeyDistance.toPx().toDouble() }
    var isFocused by remember { mutableStateOf(false) }
    return onFocusChanged { isFocused = it.isFocused }.onKeyEvent { event ->
        val move = moveOf(event, text, arrowDistance, isFocused)
        when {
            move != null && text.canMoveBy(move.forward, move.distance) -> {
                if (event.type == KeyEventType.KeyDown) scope.launch { text.moveBy(move.forward, move.distance) }
                true
            }

            onPress != null && isFocused && event.key in pressKeys -> {
                if (event.type == KeyEventType.KeyUp) onPress()
                true
            }

            else -> false
        }
    }
}

private val pressKeys = setOf(Key.Enter, Key.NumPadEnter, Key.DirectionCenter)

/** A scroll by a key, with its [distance] from a place. */
private class KeyMove(val forward: Boolean, val distance: (top: Double) -> Double)

/** Returns how the key of [event] scrolls [text], or null when it does not. */
private fun moveOf(event: KeyEvent, text: ScrolledText, arrowDistance: Double, isFocused: Boolean): KeyMove? {
    val arrowsScroll = isFocused && !event.isShiftPressed

    fun line(forward: Boolean) = KeyMove(forward) { if (forward) arrowDistance else -arrowDistance }

    fun page(forward: Boolean) = KeyMove(forward) { top -> text.strip.pageDistance(top, forward) }
    return when (event.key) {
        Key.DirectionDown -> line(forward = true).takeIf { arrowsScroll }
        Key.DirectionUp -> line(forward = false).takeIf { arrowsScroll }
        Key.Spacebar -> page(forward = !event.isShiftPressed).takeIf { isFocused }
        Key.PageDown -> page(forward = true)
        Key.PageUp -> page(forward = false)
        else -> null
    }
}

/**
 * Calls [onTap] with the place of each tap of one finger that no part inside handled. A tap that ends a scroll is none.
 */
@Composable
internal fun Modifier.tapsText(onTap: (Offset) -> Boolean): Modifier {
    val currentOnTap by rememberUpdatedState(onTap)
    return pointerInput(Unit) {
        awaitEachGesture {
            // The scroll takes the touch that ends a motion.
            val down = awaitFirstDown()
            val up = awaitTapEnd(down) ?: return@awaitEachGesture
            // The parts around the reader see an event after it. One that has shown a long press takes the release.
            if (up.uptimeMillis - down.uptimeMillis >= viewConfiguration.longPressTimeoutMillis) {
                awaitPointerEvent(PointerEventPass.Final)
                if (up.isConsumed) return@awaitEachGesture
            }
            if (currentOnTap(up.position)) up.consume()
        }
    }
}

/** Returns the release of [down], or null when it moves, another finger joins it, or another part takes it. */
private suspend fun AwaitPointerEventScope.awaitTapEnd(down: PointerInputChange): PointerInputChange? {
    while (true) {
        val change = awaitPointerEvent().changes.singleOrNull()
        if (change == null || change.isConsumed) return null
        if ((change.position - down.position).getDistance() > viewConfiguration.touchSlop) return null
        if (change.changedToUp()) return change
    }
}
