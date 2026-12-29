package me.yu7400ki.koton.pager

import androidx.compose.foundation.focusGroup
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.relocation.BringIntoViewModifierNode
import androidx.compose.ui.relocation.bringIntoView

/**
 * Keeps the keyboard focus from entering a page that [isCurrent] does not name, however deep its parts are, and keeps
 * them from scrolling the pager to it. Only the state of the pager moves the pages. A part that had the focus when its
 * page was left keeps it.
 */
internal fun Modifier.staysApartAsNeighbor(isCurrent: () -> Boolean): Modifier = this then
    CurrentPageOnlyElement(isCurrent) then
    Modifier
        .focusProperties { onEnter = { if (!isCurrent()) cancelFocusChange() } }
        .focusGroup()

private data class CurrentPageOnlyElement(private val isCurrent: () -> Boolean) :
    ModifierNodeElement<CurrentPageOnlyNode>() {
    override fun create() = CurrentPageOnlyNode(isCurrent)

    override fun update(node: CurrentPageOnlyNode) {
        node.isCurrent = isCurrent
    }

    override fun InspectorInfo.inspectableProperties() {
        name = "staysApartAsNeighbor"
    }
}

private class CurrentPageOnlyNode(var isCurrent: () -> Boolean) :
    Modifier.Node(),
    BringIntoViewModifierNode {
    override suspend fun bringIntoView(childCoordinates: LayoutCoordinates, boundsProvider: () -> Rect?) {
        if (!isCurrent()) return
        bringIntoView {
            val page = requireLayoutCoordinates()
            if (!page.isAttached || !childCoordinates.isAttached) return@bringIntoView null
            boundsProvider()?.translate(page.localPositionOf(childCoordinates))
        }
    }
}
