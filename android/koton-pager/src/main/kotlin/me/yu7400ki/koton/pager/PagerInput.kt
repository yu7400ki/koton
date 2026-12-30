package me.yu7400ki.koton.pager

import android.content.Context
import android.view.accessibility.AccessibilityManager
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.gestures.DragScope
import androidx.compose.foundation.gestures.DraggableState
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.pager.PagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection

/**
 * Reports the place of each tap of one finger that no part inside handled, and its zone, which is null when no zone
 * takes it. [onTap] returns whether it handled the tap.
 * The zones divide the width between [insets], and a tap in an inset belongs to the zone beside it. While the user
 * explores the screen by touch, every tap belongs to the middle.
 */
@Composable
internal fun Modifier.tapsZones(zones: TapZones, insets: WindowInsets, onTap: (Offset, Zone?) -> Boolean): Modifier {
    val currentOnTap by rememberUpdatedState(onTap)
    val direction = LocalLayoutDirection.current
    val context = LocalContext.current
    return pointerInput(zones, insets, direction) {
        awaitEachGesture {
            val down = awaitFirstDown()
            val up = awaitTapEnd(down) ?: return@awaitEachGesture
            // The parts around the pager see an event after it. One that has shown a long press takes the release.
            val isLong = up.uptimeMillis - down.uptimeMillis >= viewConfiguration.longPressTimeoutMillis
            if (isLong) {
                awaitPointerEvent(PointerEventPass.Final)
                if (up.isConsumed) return@awaitEachGesture
            }
            val left = insets.getLeft(this, direction)
            val width = size.width - left - insets.getRight(this, direction)
            val zone =
                if (up.type != PointerType.Mouse && context.isExploredByTouch) {
                    Zone.Center.takeIf { zones.sideFraction < 0.5f }
                } else {
                    zones.zoneAt(up.position.x - left, width.toFloat())
                }
            if (currentOnTap(up.position, zone)) up.consume()
        }
    }
}

/**
 * Whether a screen reader takes the touches. When the user presses the part that it reads, and that part cannot be
 * pressed, it sends a tap to the middle of the part, which says nothing about a side of the screen.
 */
private val Context.isExploredByTouch: Boolean
    get() = (getSystemService(Context.ACCESSIBILITY_SERVICE) as? AccessibilityManager)?.isTouchExplorationEnabled ==
        true

/** Returns the release of [down], or null when it moves, another finger joins it, or another part takes it. */
private suspend fun AwaitPointerEventScope.awaitTapEnd(down: PointerInputChange): PointerInputChange? {
    while (true) {
        val change = awaitPointerEvent().changes.singleOrNull()
        if (change == null || change.isConsumed) {
            return null
        }
        if ((change.position - down.position).getDistance() > viewConfiguration.touchSlop) {
            return null
        }
        if (change.changedToUp()) {
            return change
        }
    }
}

/** Turns the pages of [state] by horizontal swipes. */
@Composable
internal fun Modifier.turnsPagesBySwipes(
    state: ReaderPagerState,
    pagerState: PagerState,
    direction: PageDirection,
    enabled: Boolean
): Modifier {
    val sign = if (direction == PageDirection.RightToLeft) 1f else -1f
    val release = remember { Release() }
    return pointerInput(release) {
        awaitPointerEventScope {
            while (true) {
                val changes = awaitPointerEvent(PointerEventPass.Initial).changes
                // The system cancels a gesture with changes that are consumed from the start.
                release.isByFinger = changes.none { it.pressed || it.isConsumed }
            }
        }
    }.draggable(
        state = remember(pagerState, sign) { PagerDraggableState(pagerState, sign) },
        orientation = Orientation.Horizontal,
        enabled = enabled,
        onDragStarted = { state.onDragStarted() },
        onDragStopped = { velocity -> state.onDragStopped(velocity * sign, released = release.isByFinger) }
    )
}

/** Whether the last gesture ended because the last finger was lifted. */
private class Release {
    var isByFinger = false
}

/** Moves [pagerState] with a pointer, toward later pages when the pointer moves in the direction of [sign]. */
private class PagerDraggableState(private val pagerState: PagerState, private val sign: Float) : DraggableState {
    override suspend fun drag(dragPriority: MutatePriority, block: suspend DragScope.() -> Unit) =
        pagerState.scroll(dragPriority) {
            val pages = this
            block(
                object : DragScope {
                    override fun dragBy(pixels: Float) {
                        pages.scrollBy(pixels * sign)
                    }
                }
            )
        }

    override fun dispatchRawDelta(delta: Float) {
        pagerState.dispatchRawDelta(delta * sign)
    }
}

/**
 * Turns the pages of [state] with the keys that move between pages, and calls [onPress] for the keys that press a
 * button. While the focus is on a part inside, only the page keys turn pages, and the other keys belong to that part.
 * The arrows with a Shift key, which extend a selection, belong to the parts around the pages.
 */
@Composable
internal fun Modifier.turnsPagesByKeys(
    state: ReaderPagerState,
    direction: PageDirection,
    enabled: Boolean,
    onPress: (() -> Unit)?
): Modifier {
    var focused by remember { mutableStateOf(false) }
    return onFocusChanged { focused = it.isFocused }.onKeyEvent { event ->
        if (!enabled) return@onKeyEvent false
        val arrowsTurn = focused && !event.isShiftPressed
        val forward =
            when (event.key) {
                Key.DirectionLeft -> (direction == PageDirection.RightToLeft).takeIf { arrowsTurn }
                Key.DirectionRight -> (direction == PageDirection.LeftToRight).takeIf { arrowsTurn }
                Key.DirectionDown -> true.takeIf { arrowsTurn }
                Key.DirectionUp -> false.takeIf { arrowsTurn }
                Key.Spacebar -> (!event.isShiftPressed).takeIf { focused }
                Key.PageDown -> true
                Key.PageUp -> false
                else -> null
            }
        when {
            forward != null && state.canTurn(forward) -> {
                if (event.type == KeyEventType.KeyDown) state.turn(forward)
                true
            }

            onPress != null && focused && event.key in pressKeys -> {
                if (event.type == KeyEventType.KeyUp) onPress()
                true
            }

            else -> {
                false
            }
        }
    }
}

private val pressKeys = setOf(Key.Enter, Key.NumPadEnter, Key.DirectionCenter)
