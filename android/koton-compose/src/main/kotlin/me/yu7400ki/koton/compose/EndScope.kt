package me.yu7400ki.koton.compose

import androidx.compose.runtime.Stable
import androidx.compose.ui.unit.Dp
import me.yu7400ki.koton.pager.ReaderPageScope

/** The place of the content after the text. Later versions can give more. */
@Stable
public sealed interface EndScope : ReaderPageScope {
    /** The height of the reader. */
    public val viewportHeight: Dp

    /**
     * The height at the top of the content that the edges cover when the text is scrolled up as far as it goes. The
     * content starts there after pages and when it fills the screen. Below scrolled text, it goes up to the whole bar at
     * the top and no further, so that nothing covers it. When the height of the bar becomes known while the content is
     * shown, the content stays in its place, and this height grows by the part of it that is then covered. A scroll does
     * not change this height, and it is the same however the user came to the content.
     */
    public val coveredTop: Dp

    /** The distance from the top of the reader to the content while it rests, or null while it moves. */
    public val restingTop: Dp?
}
