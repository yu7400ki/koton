package me.yu7400ki.koton.compose

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.collectLatest

/**
 * The heights that are covered at the edges of the reader. Edges with the same values are equal.
 *
 * @param top the height that is covered at the top. The default is 0.
 * @param bottom the height that is covered at the bottom. The default is 0.
 * @param foot the height of the space for a line of the app at the foot, above which the text ends while it goes on.
 * The default is 0.
 * @param isSettled whether the heights are at rest. The default is true.
 */
@Immutable
public class ObscuredEdges(
    /** The height that is covered at the top. */
    public val top: Dp = 0.dp,
    /** The height that is covered at the bottom. */
    public val bottom: Dp = 0.dp,
    /** The height of the space for a line of the app at the foot. */
    public val foot: Dp = 0.dp,
    /** Whether the heights are at rest. */
    public val isSettled: Boolean = true
) {
    override fun equals(other: Any?): Boolean = other is ObscuredEdges &&
        top == other.top &&
        bottom == other.bottom &&
        foot == other.foot &&
        isSettled == other.isSettled

    override fun hashCode(): Int =
        ((top.hashCode() * 31 + bottom.hashCode()) * 31 + foot.hashCode()) * 31 + isSettled.hashCode()

    override fun toString(): String = "ObscuredEdges(top=$top, bottom=$bottom, foot=$foot, isSettled=$isSettled)"

    public companion object {
        /** Edges that nothing covers. */
        public val None: ObscuredEdges = ObscuredEdges()
    }
}

/** The duration in milliseconds in which the text at an edge takes its form after the edge came to rest. */
private const val SETTLE_MILLIS = 120

/**
 * Returns how far the text at an edge has the form that it takes while [isSettled] returns true, from 0 to 1. It is 0
 * as soon as [isSettled] returns false.
 */
@Composable
internal fun rememberSettling(isSettled: () -> Boolean): State<Float> {
    val currentIsSettled by rememberUpdatedState(isSettled)
    val settled = remember { derivedStateOf { currentIsSettled() } }
    val progress = remember { Animatable(if (Snapshot.withoutReadObservation { settled.value }) 1f else 0f) }
    LaunchedEffect(Unit) {
        snapshotFlow { settled.value }.collectLatest {
            if (it) progress.animateTo(1f, tween(SETTLE_MILLIS)) else progress.snapTo(0f)
        }
    }
    return remember { derivedStateOf { if (settled.value) progress.value else 0f } }
}
