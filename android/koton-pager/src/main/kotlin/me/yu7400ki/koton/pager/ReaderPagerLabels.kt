package me.yu7400ki.koton.pager

import androidx.compose.runtime.Immutable

/**
 * What screen readers call the zones. A null label is that of koton in the language of the device, which is
 * Japanese or English. Devices in other languages use the English one.
 *
 * ```
 * ReaderPagerLabels(center = stringResource(R.string.toggle_menu))
 * ```
 *
 * Labels with the same values are equal.
 *
 * @param nextPage the name of the button that turns to the next page. The default of null is "Next page".
 * @param previousPage the name of the button that turns to the page before. The default of null is "Previous page".
 * @param center the name of the button that does the same as a tap in the middle. The default of null is
 * "Show or hide the controls".
 */
@Immutable
public class ReaderPagerLabels(
    /** The name of the button that turns to the next page. */
    public val nextPage: String? = null,
    /** The name of the button that turns to the page before. */
    public val previousPage: String? = null,
    /** The name of the button that does the same as a tap in the middle. */
    public val center: String? = null
) {
    override fun equals(other: Any?): Boolean = other is ReaderPagerLabels &&
        nextPage == other.nextPage &&
        previousPage == other.previousPage &&
        center == other.center

    override fun hashCode(): Int = (nextPage.hashCode() * 31 + previousPage.hashCode()) * 31 + center.hashCode()

    override fun toString(): String =
        "ReaderPagerLabels(nextPage=$nextPage, previousPage=$previousPage, center=$center)"

    public companion object {
        /** The labels of koton in the language of the device. */
        public val Default: ReaderPagerLabels = ReaderPagerLabels()
    }
}
