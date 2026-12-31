package me.yu7400ki.koton.compose

import android.content.Context
import android.graphics.Rect as AndroidRect
import android.view.View
import android.view.ViewTreeObserver
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.IntOffset
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition

/**
 * The columns of a table that [scroll] moves, for screen readers.
 *
 * A screen reader finds only what is on the screen, and would go from the last cell there to the next row. So a cell
 * beyond a side keeps one pixel at that side, and the table scrolls to a cell when the screen reader goes there. Only the
 * row that it reads and those beside it have such cells, because it takes long to look through all of them.
 */
internal class SpokenColumns(private val scroll: ScrollState) {
    /** The row that is read, or the first one before that. */
    var row: Int by mutableIntStateOf(0)

    /** Gives [cell] of [table], an area that starts at [origin], its place, or one pixel of the nearer side. */
    @Composable
    fun placeOf(cell: SpokenPart, table: Block.Table, origin: IntOffset): Modifier {
        val (row, column) = checkNotNull(cell.cell).run { row to column }
        val bounds = cell.bounds
        val left by remember(this, bounds, column, table) {
            derivedStateOf {
                val start = scroll.value
                val end = start + scroll.viewportSize
                when {
                    abs(row - this@SpokenColumns.row) > 1 -> bounds.left
                    bounds.right <= start + column -> start + column + 1 - bounds.width
                    bounds.left > end - (table.columnCount - column) -> end - (table.columnCount - column)
                    else -> bounds.left
                }
            }
        }
        return Modifier.layout { measurable, constraints ->
            val placeable = measurable.measure(bounds.toConstraints())
            layout(constraints.maxWidth, constraints.maxHeight) {
                // At the left side, the cells of the first columns lie over the next ones, which leaves a pixel of each.
                val order = if (left > bounds.left) (table.columnCount - column).toFloat() else 0f
                placeable.place(IntOffset(left, bounds.top) - origin, order)
            }
        }
    }
}

/** Scrolls the table of [state] with [scroll] to each cell of [columns] that a screen reader goes to. */
@Composable
internal fun Modifier.scrollsToSpokenCells(
    state: DocumentReaderState,
    scroll: ScrollState,
    columns: SpokenColumns
): Modifier {
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    val follower = remember(view, state, columns, scope) { SpokenCellFollower(view, state, scroll, columns, scope) }
    DisposableEffect(follower) {
        val observer = view.viewTreeObserver
        observer.addOnDrawListener(follower)
        onDispose { (if (observer.isAlive) observer else view.viewTreeObserver).removeOnDrawListener(follower) }
    }
    return onPlaced { follower.coordinates = it }
}

/**
 * Looks for the cell on which the focus of a screen reader is whenever the window draws, which it does for each move of
 * that focus. Compose tells nothing else of the move.
 */
private class SpokenCellFollower(
    private val view: View,
    private val state: DocumentReaderState,
    private val scroll: ScrollState,
    private val columns: SpokenColumns,
    private val scope: CoroutineScope
) : ViewTreeObserver.OnDrawListener {
    private val manager = view.context.getSystemService(Context.ACCESSIBILITY_SERVICE) as? AccessibilityManager
    private var focused: Pair<Int, Int>? = null
    var coordinates: LayoutCoordinates? = null

    override fun onDraw() {
        if (manager?.isTouchExplorationEnabled != true || scroll.maxValue == 0) return
        // The search takes long while the cells move, and the focus stays on its cell then.
        if (scroll.isScrollInProgress || state.isMoving) return
        val cell = focusedCell()
        if (cell == focused) return
        focused = cell
        if (cell == null) return
        scope.launch {
            columns.row = cell.first
            show(cell.first, cell.second)
        }
    }

    /** Returns the row and the column of the cell with the focus, or null when it is elsewhere. */
    private fun focusedCell(): Pair<Int, Int>? {
        val info = view.accessibilityNodeProvider?.findFocus(AccessibilityNodeInfo.FOCUS_ACCESSIBILITY)
        val item = info?.collectionItemInfo ?: return null
        val area = coordinates?.takeIf { it.isAttached }?.boundsInRoot() ?: return null
        val bounds = AndroidRect().also(info::getBoundsInScreen)
        val origin = IntArray(2).also(view::getLocationOnScreen)
        val middle = Offset(bounds.exactCenterX() - origin[0], bounds.exactCenterY() - origin[1])
        return if (middle in area) item.rowIndex to item.columnIndex else null
    }

    private suspend fun show(row: Int, column: Int) {
        val layout = state.layout ?: return
        val origin = state.layoutOrigin ?: return
        val start = layout.lines.firstOrNull()?.range?.start ?: return
        val cell = (layout.document.blockAt(start) as? Block.Table)?.cell(row, column) ?: return
        val range =
            PositionRange(
                TextPosition(start.block, cell.start, start.note),
                TextPosition(start.block, cell.end, start.note)
            )
        val rects = layout.rects(range).map { it.rect }.ifEmpty { return }
        val space = layout.metrics.fontSize
        val before = rects.minOf { it.left } + origin.x - space - scroll.value
        val after = rects.maxOf { it.right } + origin.x + space - scroll.value - scroll.viewportSize
        // A cell that is wider than the screen shows its start.
        val distance = if (before < 0) before else minOf(before, after).coerceAtLeast(0f)
        if (distance != 0f) scroll.scrollBy(distance)
    }
}
