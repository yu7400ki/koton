package me.yu7400ki.koton.compose

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.ui.input.pointer.isShiftPressed
import androidx.compose.ui.input.pointer.pointerInput

/**
 * Lets a mouse select text through [control], and takes its gestures from the text. [onClick] receives the place of a
 * click that selects nothing. On a character, that is after the time in which it could become a double click.
 */
@Composable
internal fun Modifier.selectsTextByMouse(control: SelectionControl, onClick: (Offset) -> Unit): Modifier {
    val currentOnClick by rememberUpdatedState(onClick)
    return pointerInput(control) {
        awaitEachGesture {
            try {
                var press: PointerInputChange? = awaitMousePress()
                while (press != null) press = followClicks(press, control) { currentOnClick(it) }
            } finally {
                control.endDrag()
            }
        }
    }
}

/** Waits until a button of a mouse goes down on the text and not on a part in it. */
private suspend fun AwaitPointerEventScope.awaitMousePress(): PointerInputChange {
    while (true) {
        val event = awaitPointerEvent()
        val change = event.changes.singleOrNull() ?: continue
        if (event.type == PointerEventType.Press && change.type == PointerType.Mouse &&
            !change.isConsumed
        ) {
            return change
        }
    }
}

/** Follows a mouse from [press] until its clicks end. Returns the press of a click elsewhere that ended them. */
private suspend fun AwaitPointerEventScope.followClicks(
    press: PointerInputChange,
    control: SelectionControl,
    onClick: (Offset) -> Unit
): PointerInputChange? {
    val point = press.position
    if (!control.isText(point)) return null
    val buttons = currentEvent.buttons
    if (buttons.isSecondaryPressed) {
        if (control.openMenuAt(point)) followMouse(point, control, drags = false)
        return null
    }
    if (!buttons.isPrimaryPressed) return null
    control.requestFocus()
    if (currentEvent.keyboardModifiers.isShiftPressed && control.dragEndTo(point)) {
        followMouse(point, control, drags = true)
        return null
    }
    if (followMouse(point, control, drags = true) { control.dragFrom(point) }) return null
    // The end of a selection does not wait, because it moves nothing.
    val waits = control.isCharacter(point) && !control.isTextSelected
    if (!waits) onClick(point)
    if (!control.isCharacter(point)) return null
    var clicks = 1
    while (true) {
        val next = withTimeoutOrNull(viewConfiguration.doubleTapTimeoutMillis) { awaitMousePress() }
        val isNear = next != null && (next.position - point).getDistance() <= viewConfiguration.touchSlop
        val isAgain = isNear && currentEvent.buttons.isPrimaryPressed
        if (!isAgain) {
            if (clicks == 1 && waits) onClick(point)
            return next
        }
        clicks += 1
        if (!control.selectByClicks(point, clicks)) return null
        if (followMouse(point, control, drags = true)) return null
    }
}

/**
 * Takes the gesture of the mouse that is down until it is up. When it [drags] and leaves [start], it calls [onLeave] and
 * moves the end of the selection. Returns false for a click.
 */
private suspend fun AwaitPointerEventScope.followMouse(
    start: Offset,
    control: SelectionControl,
    drags: Boolean,
    onLeave: () -> Unit = {}
): Boolean {
    var hasLeft = false
    var isReleased = false
    do {
        val changes = awaitPointerEvent(PointerEventPass.Initial).changes
        // A gesture that the system or a part around the reader takes can end without a release.
        isReleased = currentEvent.type == PointerEventType.Release && changes.none { it.isConsumed }
        val mouse = changes.first()
        if (drags && mouse.pressed) {
            if (!hasLeft && (mouse.position - start).getDistance() > viewConfiguration.touchSlop) {
                hasLeft = true
                onLeave()
            }
            if (hasLeft) control.dragTo(mouse.position)
        }
        changes.forEach { it.consume() }
    } while (changes.any { it.pressed })
    control.endDrag()
    return hasLeft || !isReleased
}
