package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.ui.unit.Dp

/** The place of the content after the text. Later versions can give more. */
@Stable
public sealed interface EndScope {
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

    /**
     * Places the buttons that screen readers offer in the place of taps on the reader: those of the tap zones after pages,
     * and that of the middle below scrolled text. They take no space, and let pointers through.
     *
     * Call it once in content that scrolls by itself, inside of the part that scrolls and before the parts that take taps.
     * Leave space beside these parts in every zone, because parts that cover a zone hide its button from screen readers. A
     * part around the call has no description of its own, which screen readers would skip.
     *
     * The part that scrolls is one that keeps all of its content composed, like `verticalScroll`.
     */
    @Composable
    public fun ScreenReaderButtons()
}
