package me.yu7400ki.koton.compose

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.pager.PagerStop
import me.yu7400ki.koton.pager.ReaderPagerState

/** A place in a text. */
internal data class Place(
    val position: TextPosition,
    /** Whether the content after the text is shown instead. The position is then the one to go back to. */
    val isAtEnd: Boolean = false,
    /** Whether the content after the text covers the whole viewport. */
    val endFillsScreen: Boolean = false
) {
    fun isAfter(position: TextPosition, isAtEnd: Boolean): Boolean =
        if (this.isAtEnd || isAtEnd) !isAtEnd else this.position > position
}

/**
 * The pages of [layout], starting at a place. Without a layout, or without anything to draw, it is one page.
 *
 * A [ReaderPagerState] moves the pages, which the user can do at any time. [placeAfter] tells where they are.
 */
internal class PagedText(key: String, private val layout: DocumentLayout?, place: Place) {
    private val pageCount = if (layout == null || layout.isBlank) 1 else layout.pageCount

    val pager = ReaderPagerState(key, pageOf(place.position), place.isAtEnd) { pageCount }

    /** The last stop of [pager] that the state of the reader has taken over. */
    var lastStop: PagerStop? = null

    /** Whether a part of the content after the text is on the screen, which the pager on the screen tells. */
    var isEndVisible: Boolean by mutableStateOf(false)

    val isVertical: Boolean get() = layout?.frame?.writingMode == WritingMode.VerticalRl

    val progress: ReadingProgress by derivedStateOf {
        ReadingProgress.ofPages(pager.currentPage, pageCount, pager.isAtEnd) { startOf(it) ?: TextPosition.Start }
    }

    /** Returns the page that [position] is on. */
    fun pageOf(position: TextPosition): Int = if (pageCount == 1) 0 else layout?.pageOf(position) ?: 0

    /** Returns the text on [page] with the origin of the page at [origin], or null when there is nothing to draw. */
    fun textOn(page: Int, origin: Offset): VisibleText? =
        layout?.takeUnless { it.isBlank }?.run { VisibleText.of(this, linesOf(page), origin) }

    /** Returns the start of [page], or null when the page stands for the whole text. */
    private fun startOf(page: Int): TextPosition? =
        if (pageCount == 1) null else layout?.run { rangeOf(linesOf(page))?.start }

    /** Returns [position] when it is on [page], and otherwise the start of the page. */
    fun positionOn(page: Int, position: TextPosition): TextPosition =
        if (page == pageOf(position)) position else startOf(page) ?: position

    /** Returns the place after the turns that the user made since [place]. */
    fun placeAfter(place: Place): Place {
        val page = pager.currentPage
        return when {
            place.isAtEnd && pager.isAtEnd -> place
            pager.isAtEnd -> Place(place.position, isAtEnd = true)
            place.isAtEnd -> Place(startOf(page) ?: place.position)
            page == pageOf(place.position) -> place
            else -> Place(startOf(page) ?: place.position)
        }
    }

    fun show(place: Place) {
        if (place.isAtEnd) pager.requestScrollToEnd() else pager.requestScrollToPage(pageOf(place.position))
    }

    fun percentAt(stop: PagerStop): Int = percentOfPages(stop.page, pageCount, stop.isAtEnd)

    fun isTextEndShownAt(stop: PagerStop): Boolean = stop.isAtEnd || stop.page == pageCount - 1
}
