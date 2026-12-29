package me.yu7400ki.koton.pager

import androidx.compose.runtime.Immutable

/**
 * A place where the pages of a [ReaderPagerState] came to rest.
 *
 * Every stop is a value of its own: a stop at the same place as the one before it is not equal to it.
 */
@Immutable
public class PagerStop internal constructor(
    /** The page of the stop. It is the last page when [isAtEnd], and 0 without pages. */
    public val page: Int,
    /** Whether the stop is at the content after the last page. */
    public val isAtEnd: Boolean,
    /** What moved the pages to the stop. */
    public val cause: MoveCause,
    /**
     * Whether the stop is after the one before it. The content after the last page is after every page. It is
     * false for [MoveCause.Restore] and for a stop at the same place.
     */
    public val isForward: Boolean
) {
    override fun toString(): String = "PagerStop(page=$page, isAtEnd=$isAtEnd, cause=$cause, isForward=$isForward)"
}

/** What moved the reader to a place. */
public enum class MoveCause {
    /** The user turned a page or scrolled. */
    User,

    /** The app requested the place. */
    Jump,

    /** The size, the settings, or the number of pages changed. */
    Relayout,

    /** The first place, or the one restored with the state. */
    Restore
}
