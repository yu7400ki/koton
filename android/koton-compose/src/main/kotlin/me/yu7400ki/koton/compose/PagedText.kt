package me.yu7400ki.koton.compose

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import kotlin.math.abs
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.pager.MoveCause
import me.yu7400ki.koton.pager.PagerStop
import me.yu7400ki.koton.pager.ReaderPagerState

/**
 * The pages of [layout], starting at a place. Without a layout, or without anything to draw, it is one page.
 *
 * A [ReaderPagerState] moves the pages.
 */
internal class PagedText(key: String, private val layout: DocumentLayout?, place: Place, screen: TextScreen) :
    MovableText {
    private val pageCount = if (layout == null || layout.isBlank) 1 else layout.pageCount

    val pager = ReaderPagerState(key, pageOf(place.position), place.isAtEnd) { pageCount }

    private var takenStop: PagerStop? = null

    /** Whether the user causes the next stop with a move that is no turn. */
    private var isNextOfUser = false

    /** The pager on the screen changes it. */
    override var isEndVisible: Boolean by mutableStateOf(false)

    override val isMoving: Boolean get() = pager.isTurning

    override val lastRest: Any? get() = pager.settled

    /** The place of the origin of each page on the reader. */
    var origin: Offset by mutableStateOf(originOn(screen))
        private set

    /** The area of the text of a page on the reader. */
    val bounds: IntRect
        get() = Rect(origin, layout?.run { Size(pageWidth, pageHeight) } ?: Size.Zero).roundToIntRect()

    val isVertical: Boolean get() = layout?.frame?.writingMode == WritingMode.VerticalRl

    override val progress: ReadingProgress by derivedStateOf {
        ReadingProgress.ofPages(pager.currentPage, pageCount, pager.isAtEnd) { startOf(it) ?: TextPosition.Start }
    }

    /** Returns the page that [position] is on. */
    fun pageOf(position: TextPosition): Int = if (pageCount == 1) 0 else layout?.pageOf(position) ?: 0

    override var clearArea: Rect by mutableStateOf(areaOf(screen))
        private set

    override val layoutOrigin: Offset? get() = origin.takeUnless { layout == null || layout.isBlank }

    override fun placeOn(screen: TextScreen) {
        origin = originOn(screen)
        clearArea = areaOf(screen)
    }

    private fun areaOf(screen: TextScreen) = screen.area.run { Rect(0f, 0f, width.toFloat(), height.toFloat()) }

    private fun originOn(screen: TextScreen): Offset {
        // The annotations of the first horizontal line are above the characters, and inside of the page.
        val band = if (isVertical) 0f else layout?.metrics?.annotationBand ?: 0f
        return Offset(screen.left, screen.top - band)
    }

    /** Returns the text on [page], or null when there is nothing to draw. */
    fun textOn(page: Int): VisibleText? =
        layout?.takeUnless { it.isBlank }?.run { VisibleText.of(this, linesOf(page), origin) }

    /** Returns whether there is a page of the text after the one that is shown, or before it when not [forward]. */
    fun hasPage(forward: Boolean): Boolean =
        !pager.isAtEnd && pager.currentPage + (if (forward) 1 else -1) in 0 until pageCount

    /** Returns the start of [page], or null when there is nothing to draw. */
    private fun startOf(page: Int): TextPosition? = layout?.takeUnless { it.isBlank }?.startOf(page)

    /** Returns [position] when it is on [page], and otherwise the start of the page. */
    private fun positionOn(page: Int, position: TextPosition): TextPosition =
        if (page == pageOf(position)) position else startOf(page) ?: position

    override fun placeAfter(place: Place): Place {
        val page = pager.currentPage
        return when {
            place.isAtEnd && pager.isAtEnd -> place
            pager.isAtEnd -> Place(place.position, isAtEnd = true)
            place.isAtEnd -> Place(startOf(page) ?: place.position)
            page == pageOf(place.position) -> place
            else -> Place(startOf(page) ?: place.position)
        }
    }

    override fun takeStop(place: Place, before: ReaderStop?, causeOfShowing: MoveCause): ReaderStop? {
        val stop = pager.settled
        if (stop == null || stop === takenStop) return null
        takenStop = stop
        val cause =
            when {
                isNextOfUser -> MoveCause.User
                stop.cause.isMove -> stop.cause
                else -> causeOfShowing
            }
        isNextOfUser = false
        val position = if (stop.isAtEnd) place.position else positionOn(stop.page, place.position)
        return ReaderStop(
            position = position,
            cause = cause,
            isForward =
                cause.isMove &&
                    before != null &&
                    Place(position, stop.isAtEnd).isAfter(before) { layout?.lineOf(it) },
            percent = percentOfPages(stop.page, pageCount, stop.isAtEnd),
            isTextEndShown = stop.isAtEnd || stop.page == pageCount - 1,
            isAtEnd = stop.isAtEnd
        )
    }

    override fun show(place: Place) {
        if (place.isAtEnd) pager.requestScrollToEnd() else pager.requestScrollToPage(pageOf(place.position))
    }

    override fun placeOfStop(stop: Int, place: Place): Place = Place(positionOn(progress.nearest(stop), place.position))

    override fun showStop(stop: Int, place: Place) = show(place)

    override suspend fun move(forward: Boolean): Boolean = if (forward) pager.turnForward() else pager.turnBackward()

    override suspend fun bringIntoView(line: Int) {
        val page = layout?.lines?.getOrNull(line)?.page ?: return
        val distance = page - pager.currentPage
        when {
            distance == 0 && !pager.isAtEnd -> Unit

            abs(distance) == 1 && !pager.isAtEnd -> move(forward = distance > 0)

            else -> {
                isNextOfUser = true
                pager.requestScrollToPage(page)
            }
        }
    }

    override fun settleNow() {
        pager.settleNow()
    }

    override fun requestFocus() {
        pager.requestFocus()
    }

    override fun visibleText(): VisibleText? = if (pager.isAtEnd) null else textOn(pager.currentPage)
}
