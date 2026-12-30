package me.yu7400ki.koton.compose

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.magnifier
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerId
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.round

/**
 * Lets a finger select text through [control] with a long press and with the handles, which a mouse drags as well. The
 * rest of such a gesture turns no page and scrolls nothing.
 */
@Composable
internal fun Modifier.selectsText(control: SelectionControl): Modifier = magnifies(control).pointerInput(control) {
    awaitEachGesture {
        try {
            // The handles are in front of everything on the reader.
            val first = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            val handle = control.handleAt(first.position, isExact = first.type == PointerType.Mouse)
            if (handle != null) {
                first.consume()
                control.dragHandle(handle, first.position)
            } else {
                val down = awaitPointerEvent().changes.singleOrNull()
                val isFinger = down != null && !down.isConsumed && down.type != PointerType.Mouse
                val isPress = isFinger && isHeld(down) && control.pressText(down.position)
                if (!isPress) return@awaitEachGesture
            }
            followFinger(first.id, control)
        } finally {
            control.endDrag()
        }
    }
}

/** Lets the finger of [id] move the end of the selection, and takes the whole gesture. */
private suspend fun AwaitPointerEventScope.followFinger(id: PointerId, control: SelectionControl) {
    do {
        val changes = awaitPointerEvent(PointerEventPass.Initial).changes
        val finger = changes.firstOrNull { it.id == id }
        if (finger?.pressed == true) control.dragTo(finger.position) else control.endDrag()
        changes.forEach { it.consume() }
    } while (changes.any { it.pressed })
}

/** Shows the handles of [control] on [page] of the layout. */
@Composable
internal fun SelectionHandles(control: SelectionControl, page: Int) {
    val color = LocalTextSelectionColors.current.handleColor
    for (handle in control.handles) {
        if (handle.page != page) continue
        key(handle.isStart) {
            Spacer(
                Modifier
                    .offset {
                        val half = handleTouchSize.toPx() / 2
                        (control.centerOf(handle) - Offset(half, half)).round()
                    }.size(handleTouchSize)
                    // The drag of a handle at the side of the screen is no gesture of the system.
                    .systemGestureExclusion()
                    .drawWithCache {
                        val path = handlePath(handle.across, handleDiameter.toPx())
                        path.translate(Offset(size.width / 2, size.height / 2))
                        onDrawBehind { drawPath(path, color) }
                    }
            )
        }
    }
}

/** Returns a circle around the origin with the corner that is opposite to [across]. */
private fun handlePath(across: Offset, diameter: Float): Path {
    val radius = CornerRadius(diameter / 2)
    val cornerAt = { x: Float, y: Float -> if (across.x == -x && across.y == -y) CornerRadius.Zero else radius }
    val square = Rect(Offset.Zero, diameter / 2)
    return Path().apply {
        addRoundRect(
            RoundRect(
                square,
                topLeft = cornerAt(-1f, -1f),
                topRight = cornerAt(1f, -1f),
                bottomRight = cornerAt(1f, 1f),
                bottomLeft = cornerAt(-1f, 1f)
            )
        )
    }
}

/** The size of a magnifier along a line and across it. */
private val magnifierLength = 100.dp
private val magnifierWidth = 48.dp

/** The space between a magnifier and the finger or the line. */
private val magnifierGap = 16.dp

/** Magnifies the line in which a drag of [control] selects. */
@Composable
private fun Modifier.magnifies(control: SelectionControl): Modifier {
    // The magnifier follows the states that it has read, and does not read again when it receives other functions.
    val current by rememberUpdatedState(control)
    return magnifier(
        sourceCenter = { current.magnified?.source ?: Offset.Unspecified },
        magnifierCenter = {
            current.run { magnified?.let { magnifierCenterFor(it, readerWidth) } } ?: Offset.Unspecified
        },
        zoom = 1.25f,
        size = magnifierSize(control.isVertical),
        cornerRadius = magnifierWidth / 2,
        elevation = 4.dp
    ).drawBehind {
        // The magnifier copies the screen again only when this node is drawn.
        current.selection.range
    }
}

private fun magnifierSize(isVertical: Boolean) =
    if (isVertical) DpSize(magnifierWidth, magnifierLength) else DpSize(magnifierLength, magnifierWidth)

/** The place in the middle of the line that is magnified. It goes along the line with the finger. */
internal val Magnified.source: Offset
    get() =
        if (isVertical) {
            Offset(line.center.x, target.y.coerceIn(line.top, line.bottom))
        } else {
            Offset(target.x.coerceIn(line.left, line.right), line.center.y)
        }

/**
 * Returns the middle of the magnifier of [magnified] on a reader of [width]. It is above the finger and a horizontal
 * line, and at the right of the finger and a vertical line, or at the left of them without room at the right.
 */
internal fun Density.magnifierCenterFor(magnified: Magnified, width: Float): Offset = with(magnified) {
    val distance = (magnifierGap + magnifierWidth / 2).toPx()
    if (!isVertical) return Offset(source.x, minOf(line.top, finger.y) - distance)
    val right = maxOf(line.right, finger.x) + distance
    val hasRoom = right + magnifierWidth.toPx() / 2 <= width
    Offset(if (hasRoom) right else minOf(line.left, finger.x) - distance, source.y)
}
