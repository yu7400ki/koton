package me.yu7400ki.koton.pager

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.gestures.ScrollScope
import androidx.compose.foundation.pager.PagerState
import androidx.compose.ui.focus.FocusRequester
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private val turnSpec: AnimationSpec<Float> =
    spring(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = 700f, visibilityThreshold = 1f)

/** Moves the pages of one [ReaderPager] on the screen. The motions run in [scope]. */
internal class PageMotion(
    private val pagerState: PagerState,
    private val scope: CoroutineScope,
    /** The horizontal speed, in pixels per second, from which a drag turns the page whatever its distance is. */
    val flingVelocity: Float,
    private val focusRequester: FocusRequester
) {
    private var stopping: Job? = null

    /** The index of the shown page and the part of the page by which the pages are away from it. */
    val position: Float
        get() = pagerState.currentPage + pagerState.currentPageOffsetFraction

    fun requestFocus() {
        focusRequester.requestFocus()
    }

    /** Shows the page at [index] at once, and ends a motion or a drag. */
    fun show(index: Int) {
        if (position == index.toFloat() && !pagerState.isScrollInProgress) return
        pagerState.requestScrollToPage(index)
        stopping?.cancel()
        // The request leaves a drag going, which only a scroll of the same priority ends.
        stopping =
            scope.launch {
                pagerState.scroll(MutatePriority.UserInput) {
                    if (position != index.toFloat()) with(pagerState) { updateCurrentPage(index) }
                }
            }
    }

    /**
     * Moves to the page at [index] from at most one page away, starting at [velocity] in pixels per second toward
     * later pages. [onEnd] is called when the motion arrives and also when something else takes its place.
     */
    fun move(index: Int, velocity: Float, onEnd: () -> Unit) {
        stopping?.cancel()
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            try {
                pagerState.scroll(MutatePriority.UserInput) { moveTo(index, velocity) }
            } finally {
                onEnd()
            }
        }
    }

    private suspend fun ScrollScope.moveTo(index: Int, velocity: Float) {
        with(pagerState) { updateTargetPage(index) }
        val start = pageTurnStart(position, index)
        if (start != position) {
            with(pagerState) { updateCurrentPage(start.roundToInt(), start - start.roundToInt()) }
        }
        val pageDistance = pagerState.layoutInfo.run { pageSize + pageSpacing }
        var moved = 0f
        animate(
            initialValue = 0f,
            targetValue = (index - start) * pageDistance,
            initialVelocity = velocity,
            animationSpec = turnSpec
        ) { value, _ -> moved += scrollBy(value - moved) }
        with(pagerState) { updateCurrentPage(index) }
    }
}
