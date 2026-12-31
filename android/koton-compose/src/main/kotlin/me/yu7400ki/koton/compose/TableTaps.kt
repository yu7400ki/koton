package me.yu7400ki.koton.compose

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.TextPosition

/** Calls [onTap] for taps on the tables of the reader of [state]. */
internal class TableTaps(private val state: DocumentReaderState, val onTap: (TextPosition) -> Unit) {
    /** Takes a tap at [point] on a table. Returns false away from the tables. */
    fun takesTap(point: Offset): Boolean {
        if (state.isMoving) return false
        val hit = state.hitTest(point) ?: return false
        val text = state.shownText?.visibleText() ?: return false
        val table = text.layout.document.blockAt(hit.position) as? Block.Table ?: return false
        if (point !in text.areaOf(table, hit.position)) return false
        onTap(hit.position)
        return true
    }

    /** Returns the area of the lines of [table] at [position] with the spaces around its cells. */
    private fun VisibleText.areaOf(table: Block.Table, position: TextPosition): Rect {
        val space = layout.metrics.fontSize * table.scale / 2
        return lines.map { layout.lines[it] }
            .filter { it.block == position.block && it.note == position.note }
            .map { it.rect.toRect() }
            .reduce(Rect::expandedTo)
            .inflate(space)
            .translate(origin)
    }
}
