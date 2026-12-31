package me.yu7400ki.koton.pager

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.unit.Constraints
import kotlin.math.roundToInt

/**
 * The zones for screen readers, clear of [insets]. Pointers pass through them to the page, and screen readers read them
 * after it.
 */
@Composable
internal fun ZoneButtons(
    state: ReaderPagerState,
    direction: PageDirection,
    zones: TapZones,
    insets: WindowInsets,
    labels: ReaderPagerLabels,
    onCenterTap: (() -> Unit)?,
    modifier: Modifier = Modifier
) {
    val buttons =
        zones.spans(1f).filter {
            it.end > it.start && if (it.zone == Zone.Center) onCenterTap != null else zones.turns(it.zone)
        }
    Layout(
        content = {
            for (span in buttons) {
                val forward = zones.turnsForward(span.zone, direction)
                if (forward != null) {
                    ZoneButton(
                        label =
                            if (forward) {
                                labels.nextPage ?: stringResource(R.string.koton_pager_next_page)
                            } else {
                                labels.previousPage ?: stringResource(R.string.koton_pager_previous_page)
                            },
                        enabled = state.canTurn(forward),
                        onPress = { state.turn(forward) }
                    )
                } else {
                    ZoneButton(
                        label = labels.center ?: stringResource(R.string.koton_pager_center),
                        enabled = true,
                        onPress = { onCenterTap?.invoke() }
                    )
                }
            }
        },
        modifier =
            modifier.semantics {
                isTraversalGroup = true
                traversalIndex = 1f
            }
    ) { measurables, constraints ->
        val left = insets.getLeft(this, layoutDirection)
        val top = insets.getTop(this)
        val width = (constraints.maxWidth - left - insets.getRight(this, layoutDirection)).coerceAtLeast(0)
        val height = (constraints.maxHeight - top - insets.getBottom(this)).coerceAtLeast(0)
        val spans = zones.spans(width.toFloat()).associateBy { it.zone }
        val placed =
            measurables.mapIndexed { index, measurable ->
                val span = spans.getValue(buttons[index].zone)
                val start = span.start.roundToInt()
                start to measurable.measure(Constraints.fixed(span.end.roundToInt() - start, height))
            }
        layout(constraints.maxWidth, constraints.maxHeight) {
            // The zones are sides of the screen, which the direction of the user interface does not swap.
            for ((start, button) in placed) button.place(left + start, top)
        }
    }
}

internal fun TapZones.turns(zone: Zone): Boolean = turnsForward(zone, PageDirection.RightToLeft) != null

@Composable
private fun ZoneButton(label: String, enabled: Boolean, onPress: () -> Unit) {
    Box(
        modifier =
            Modifier.semantics {
                role = Role.Button
                contentDescription = label
                if (enabled) {
                    onClick {
                        onPress()
                        true
                    }
                } else {
                    disabled()
                }
            }
    )
}
