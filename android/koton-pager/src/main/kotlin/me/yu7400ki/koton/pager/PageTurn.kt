package me.yu7400ki.koton.pager

import kotlin.math.abs
import kotlin.math.roundToInt

/** A page, or the content after the last page when [isAtEnd]. In that case [page] is the last page. */
internal data class Place(val page: Int, val isAtEnd: Boolean) {
    fun isAfter(other: Place): Boolean = if (isAtEnd || other.isAtEnd) !other.isAtEnd else page > other.page

    /** Whether both show the same content. The number of the last page does not count at the end. */
    fun showsSameAs(other: Place): Boolean = isAtEnd == other.isAtEnd && (isAtEnd || page == other.page)
}

/**
 * Returns the place that is shown for this one among [pageCount] pages. Without pages, it is this place, which waits
 * for them. [hasEnd] tells whether there is content after the pages, and is null while that is not known.
 */
internal fun Place.within(pageCount: Int, hasEnd: Boolean?): Place = when {
    pageCount == 0 -> this
    isAtEnd -> Place(pageCount - 1, isAtEnd = hasEnd != false)
    else -> Place(page.coerceAtMost(pageCount - 1), isAtEnd = false)
}

/** Returns the index of this place in a pager in which the content after the last page is a page of its own. */
internal fun Place.indexIn(pageCount: Int): Int = if (isAtEnd) pageCount else page

/** Returns the place at [index] in a pager in which the content after the last page is a page of its own. */
internal fun placeAt(index: Int, pageCount: Int): Place =
    if (index >= pageCount) Place((pageCount - 1).coerceAtLeast(0), isAtEnd = true) else Place(index, false)

/**
 * Returns the page to turn to when a drag ends at [position], at most one page away from the page [from].
 *
 * [start] is the position where the drag began, and [velocity] is positive toward later pages. A drag at
 * [flingVelocity] or faster turns a page in its direction, or stays on [from] when it goes back toward it. A
 * slower drag turns to the nearest page.
 */
internal fun pageAfterDrag(from: Int, start: Float, position: Float, velocity: Float, flingVelocity: Float): Int =
    when {
        abs(velocity) < flingVelocity -> position.roundToInt().coerceIn(from - 1, from + 1)
        velocity > 0 -> if (position >= start) from + 1 else from
        else -> if (position <= start) from - 1 else from
    }

/** Returns the position from which a turn to [target] moves, at most one page away from it. */
internal fun pageTurnStart(position: Float, target: Int): Float = position.coerceIn(target - 1f, target + 1f)
