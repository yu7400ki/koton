package me.yu7400ki.koton.compose

import androidx.compose.runtime.Stable
import androidx.compose.ui.unit.Dp
import me.yu7400ki.koton.pager.ReaderPageScope

/** The place of the content after the text. */
@Stable
public interface EndScope : ReaderPageScope {
    /** The height of the reader. */
    public val viewportHeight: Dp

    /**
     * The space at the top of the content that the edges cover while the content rests. It grows without a motion of the
     * content when the height of a bar becomes known later.
     */
    public val coveredTop: Dp

    /** The distance from the top of the reader to the content while it rests, or null while it moves. */
    public val restingTop: Dp?
}
