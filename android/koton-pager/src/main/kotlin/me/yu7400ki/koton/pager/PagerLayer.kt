package me.yu7400ki.koton.pager

import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.pager.PagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer

/** Marks what the other libraries of koton use of this one. It is no part of the public API, and changes at any time. */
@RequiresOptIn(message = "This belongs to the implementation of koton.", level = RequiresOptIn.Level.ERROR)
@Retention(AnnotationRetention.BINARY)
@Target(AnnotationTarget.CLASS, AnnotationTarget.FUNCTION)
public annotation class InternalPagerApi

/** The scope of the content over all pages of a [LayeredReaderPager], which stays when a page turns. */
@InternalPagerApi
@Stable
public class PagerLayerScope internal constructor(
    private val state: ReaderPagerState,
    private val pagerState: PagerState,
    private val goesLeft: Boolean,
    box: BoxScope
) : BoxScope by box {
    /**
     * The pages on the screen from the first to the last, and the one that a decided turn moves to. The content after
     * the last page is none.
     */
    public val visiblePages: List<Int> by derivedStateOf {
        val current = if (state.isAtEnd) state.pageCount else state.currentPage
        val pages = pagerState.layoutInfo.visiblePagesInfo.map { it.index } + current
        pages.filter { it < state.pageCount }.distinct().sorted()
    }

    /**
     * Draws a part where [page] is, and nowhere while the page is not on the screen. As in a page, the keyboard focus
     * enters it only while the page is the current one.
     */
    public fun Modifier.movesWithPage(page: Int): Modifier =
        staysApartAsNeighbor { page == pagerState.currentPage }.graphicsLayer {
            val offset = pagerState.layoutInfo.visiblePagesInfo.firstOrNull { it.index == page }?.offset
            translationX = (offset ?: 0).toFloat().let { if (goesLeft) -it else it }
            alpha = if (offset == null) 0f else 1f
        }
}

/**
 * Does what a tap at [x] of a [ReaderPager] does, for one that the pager did not receive. Its [zones] divide [width].
 */
@InternalPagerApi
public fun ReaderPagerState.tap(
    x: Float,
    width: ClosedFloatingPointRange<Float>,
    zones: TapZones,
    direction: PageDirection,
    onCenterTap: (() -> Unit)?
) {
    val zone = zones.zoneAt(x - width.start, width.endInclusive - width.start)
    val forward = zones.turnsForward(zone, direction)
    if (forward != null) {
        turn(forward)
    } else if (zone == Zone.Center) {
        onCenterTap?.invoke()
    }
}

/** Returns whether a tap at [x] of a [ReaderPager] is in the middle zone when these zones divide [width]. */
@InternalPagerApi
public fun TapZones.isCenter(x: Float, width: ClosedFloatingPointRange<Float>): Boolean =
    zoneAt(x - width.start, width.endInclusive - width.start) == Zone.Center

/**
 * A [ReaderPager] with a [layer] over the pages and below the overlay, which takes no part in the turns.
 *
 * [takesTap] receives the place of each tap before the zones, and returns whether it handled the tap.
 *
 * The parts of a page that are in the layer instead keep their place in the composition when another page takes the
 * place of theirs.
 */
@InternalPagerApi
@Composable
public fun LayeredReaderPager(
    state: ReaderPagerState,
    modifier: Modifier,
    direction: PageDirection,
    tapZones: TapZones,
    tapInsets: WindowInsets,
    labels: ReaderPagerLabels,
    onCenterTap: (() -> Unit)?,
    takesTap: ((Offset) -> Boolean)?,
    layer: @Composable PagerLayerScope.() -> Unit,
    end: (@Composable ReaderPageScope.() -> Unit)?,
    page: @Composable ReaderPageScope.(page: Int) -> Unit
) {
    PagerWithLayer(
        state = state,
        modifier = modifier,
        direction = direction,
        userTurnsEnabled = true,
        tapZones = tapZones,
        tapInsets = tapInsets,
        labels = labels,
        onCenterTap = onCenterTap,
        takesTap = takesTap,
        beyondViewportPageCount = 0,
        layer = layer,
        overlay = {},
        end = end,
        page = page
    )
}
