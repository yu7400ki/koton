package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * An opaque bar of the app that covers the reader from edge to edge. Bars with the same values are equal.
 *
 * @param height the height of the whole bar, which stays the same while the bar moves or is hidden.
 * @param isShown whether the bar is shown when it is at rest. It changes when the bar starts to move. The default is
 * true.
 */
@Immutable
public class EdgeBar(
    /** The height of the whole bar. */
    public val height: Dp,
    /** Whether the bar is shown when it is at rest. */
    public val isShown: Boolean = true
) {
    /** The height that the bar covers when it is at rest. */
    internal val restingHeight: Dp get() = if (isShown) height else 0.dp

    override fun equals(other: Any?): Boolean = other is EdgeBar && height == other.height && isShown == other.isShown

    override fun hashCode(): Int = height.hashCode() * 31 + isShown.hashCode()

    override fun toString(): String = "EdgeBar(height=$height, isShown=$isShown)"

    public companion object {
        /** An edge without a bar. */
        public val None: EdgeBar = EdgeBar(0.dp, isShown = false)
    }
}

/**
 * What the app shows over the edges of the reader. The reader places the text by it, and draws nothing over the text.
 * Edges with the same values are equal.
 *
 * Scrolled text stays where it is when a bar comes or goes. A line that the text was moved to follows the height of the
 * bar at the top until then, or until the user scrolls. A restored line starts at the edge of the first frame that shows
 * it, wherever it was before.
 *
 * @param top the bar above the text. A line that is moved to starts at its lower edge. At the beginning of the text, the
 * user can scroll until the first line is clear of the whole bar, also while the bar is hidden. The default is no bar.
 * @param bottom the bar below the text. The default is no bar.
 * @param foot the height of the space for a line of the app at the foot. The last line has to end above it to count as
 * read. It stays the same when the app hides that line at the end of the text. The default is 0.
 */
@Immutable
public class ObscuredEdges(
    /** The bar above the text. */
    public val top: EdgeBar = EdgeBar.None,
    /** The bar below the text. */
    public val bottom: EdgeBar = EdgeBar.None,
    /** The height of the space for a line of the app at the foot. */
    public val foot: Dp = 0.dp
) {
    override fun equals(other: Any?): Boolean =
        other is ObscuredEdges && top == other.top && bottom == other.bottom && foot == other.foot

    override fun hashCode(): Int = (top.hashCode() * 31 + bottom.hashCode()) * 31 + foot.hashCode()

    override fun toString(): String = "ObscuredEdges(top=$top, bottom=$bottom, foot=$foot)"

    public companion object {
        /** Edges that nothing covers. */
        public val None: ObscuredEdges = ObscuredEdges()
    }
}
