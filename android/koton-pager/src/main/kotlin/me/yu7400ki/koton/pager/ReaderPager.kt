package me.yu7400ki.koton.pager

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusTarget
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect

/** The horizontal speed, per second, from which a drag turns the page whatever its distance is. */
private val flingVelocity = 400.dp

/**
 * Shows the pages of [state] one at a time, which taps, swipes, keys, and screen readers turn.
 *
 * It fills the space that it is given. A page turns by one for each tap, swipe, or key, and the next one can follow
 * before the motion ends. The pages take the keyboard focus when they appear and when they are tapped. When the screen
 * pauses during a turn, the turn ends at its target.
 *
 * A tap that lasts as long as a long press belongs to a part around the pager that takes taps or long presses, such as
 * one with `clickable`, and then turns no page. Without such a part, it is a tap like any other.
 *
 * A drag that a part of [page] consumes turns no page. A page that a pinch enlarges has to consume the changes only while
 * two fingers are down or while it is enlarged. `detectTransformGestures` consumes the drags of one finger as well, and
 * then no swipe turns the page. With a [userTurnsEnabled] of false while the page is enlarged, taps turn no page either.
 *
 * Left and right are those of the screen: [direction] and [tapZones] mean the same in every language of the user
 * interface.
 *
 * @param state the place in the pages. Another state starts at its own place.
 * @param modifier applied to the area of the pages, including the [overlay].
 * @param direction the side on which the next page lies. The default is [PageDirection.RightToLeft].
 * @param userTurnsEnabled whether the user can turn pages. While it is false, [page] receives every gesture and key,
 * [onCenterTap] is not called, and only the functions of [state] turn pages. The default is true.
 * @param tapZones the parts of the width that take taps. By default, each side takes 5/16 of the width and turns to
 * the page that lies on it.
 * @param tapInsets the edges that belong to the zone next to them instead of adding to its width. The buttons for
 * screen readers stay clear of them. The default is [ReaderPagerDefaults.tapInsets].
 * @param labels what screen readers call the zones. The default is Japanese or English.
 * @param onCenterTap called for the middle zone, and when Enter or the center of a directional pad is released. Null,
 * the default, leaves the middle to [page].
 * @param beyondViewportPageCount how many pages before and after the shown one are composed. The default of 0 composes
 * a neighbor only while it is visible.
 * @param overlay drawn over the page of the given index, and hidden while [end] is shown. It does not move with the
 * page. The default is empty.
 * @param end the content after the last page, which is not shown while there are no pages. The buttons for screen
 * readers lie below its parts. When it scrolls, use `verticalScroll` and call [ReaderPageScope.ScreenReaderButtons]
 * in the part that scrolls. Null, the default, ends the pager at the last page.
 * @param page the page of the given index, in an area as large as the pager. The buttons for screen readers lie over
 * it. When it has parts that take taps, or a description to read, call [ReaderPageScope.ScreenReaderButtons] in it.
 * @throws IllegalStateException when another [ReaderPager] uses [state] at the same time.
 */
@OptIn(InternalPagerApi::class)
@Composable
public fun ReaderPager(
    state: ReaderPagerState,
    modifier: Modifier = Modifier,
    direction: PageDirection = PageDirection.RightToLeft,
    userTurnsEnabled: Boolean = true,
    tapZones: TapZones = TapZones.Default,
    tapInsets: WindowInsets = ReaderPagerDefaults.tapInsets,
    labels: ReaderPagerLabels = ReaderPagerLabels.Default,
    onCenterTap: (() -> Unit)? = null,
    beyondViewportPageCount: Int = 0,
    overlay: @Composable BoxScope.(page: Int) -> Unit = {},
    end: (@Composable ReaderPageScope.() -> Unit)? = null,
    page: @Composable ReaderPageScope.(page: Int) -> Unit
) {
    PagerWithLayer(
        state,
        modifier,
        direction,
        userTurnsEnabled,
        tapZones,
        tapInsets,
        labels,
        onCenterTap,
        takesTap = null,
        beyondViewportPageCount,
        layer = {},
        overlay,
        end,
        page
    )
}

@OptIn(InternalPagerApi::class)
@Composable
internal fun PagerWithLayer(
    state: ReaderPagerState,
    modifier: Modifier,
    direction: PageDirection,
    userTurnsEnabled: Boolean,
    tapZones: TapZones,
    tapInsets: WindowInsets,
    labels: ReaderPagerLabels,
    onCenterTap: (() -> Unit)?,
    takesTap: ((Offset) -> Boolean)?,
    beyondViewportPageCount: Int,
    layer: @Composable PagerLayerScope.() -> Unit,
    overlay: @Composable BoxScope.(page: Int) -> Unit,
    end: (@Composable ReaderPageScope.() -> Unit)?,
    page: @Composable ReaderPageScope.(page: Int) -> Unit
) {
    // Nothing of the pages of one state is reused for another one.
    key(state) {
        val pageCount = state.pageCount
        val focusRequester = remember { FocusRequester() }
        val pagerState = rememberAttachedPagerState(state, hasEnd = end != null, focusRequester)
        LifecycleResumeEffect(state) {
            onPauseOrDispose { state.settleNow() }
        }
        LaunchedEffect(Unit) { focusRequester.requestFocus() }

        val zoneButtons: @Composable () -> Unit = {
            if (userTurnsEnabled) {
                ZoneButtons(
                    state = state,
                    direction = direction,
                    zones = tapZones,
                    insets = tapInsets,
                    labels = labels,
                    onCenterTap = onCenterTap,
                    modifier = Modifier.fillMaxSize()
                )
            }
        }
        val visibleIndex = pagerState.currentPage
        val currentZoneButtons = rememberUpdatedState(zoneButtons)
        val placed = remember { mutableStateListOf<PageScope>() }
        val pagePlacesButtons = placed.any { it.isCurrent() }
        // A screen reader selects the topmost part under a finger, so the zones are below the controls of the end.
        val showsEnd = pageCount in 1..visibleIndex
        Box(
            modifier =
                modifier
                    .fillMaxSize()
                    .turnsPagesByKeys(state, direction, enabled = userTurnsEnabled, onPress = onCenterTap)
                    .focusRequester(focusRequester)
                    .focusTarget()
                    .turnsPagesBySwipes(state, pagerState, direction, enabled = userTurnsEnabled)
                    .then(
                        if (userTurnsEnabled) {
                            Modifier.tapsZones(tapZones, tapInsets) { point, zone ->
                                val isTaken = takesTap?.invoke(point) == true
                                if (isTaken || zone != null) focusRequester.requestFocus()
                                if (isTaken || zone == null) return@tapsZones isTaken
                                val forward = tapZones.turnsForward(zone, direction)
                                val centerTap = onCenterTap.takeIf { zone == Zone.Center }
                                if (forward != null) state.turn(forward) else centerTap?.invoke()
                                forward != null || centerTap != null
                            }
                        } else {
                            Modifier
                        }
                    ).semantics { isTraversalGroup = true }
        ) {
            HorizontalPager(
                state = pagerState,
                userScrollEnabled = false,
                beyondViewportPageCount = beyondViewportPageCount,
                reverseLayout =
                    (direction == PageDirection.RightToLeft) != (LocalLayoutDirection.current == LayoutDirection.Rtl),
                key = { index -> if (index < state.pageCount) index else END_KEY },
                modifier = Modifier.fillMaxSize()
            ) { index ->
                val isCurrent = remember(index) { { index == pagerState.currentPage } }
                val scope = remember(isCurrent) { PageScope(isCurrent, currentZoneButtons, placed) }
                Box(modifier = Modifier.fillMaxSize().then(scope.area).staysApartAsNeighbor(isCurrent)) {
                    if (showsEnd && !pagePlacesButtons && isCurrent()) zoneButtons()
                    if (index < pageCount) scope.page(index) else end?.invoke(scope)
                }
            }
            if (!showsEnd && !pagePlacesButtons) zoneButtons()
            remember(pagerState, direction) {
                PagerLayerScope(state, pagerState, goesLeft = direction == PageDirection.RightToLeft, this)
            }.layer()
            if (visibleIndex < pageCount) overlay(visibleIndex)
        }
    }
}

private const val END_KEY = "end"

/** Returns the pager that shows [state] while it is in the composition. */
@Composable
private fun rememberAttachedPagerState(
    state: ReaderPagerState,
    hasEnd: Boolean,
    focusRequester: FocusRequester
): PagerState {
    val pagerState = remember { PagerState(currentPage = state.firstIndex(hasEnd)) { state.indexCount } }
    val scope = rememberCoroutineScope()
    val flingVelocityPx = with(LocalDensity.current) { flingVelocity.toPx() }
    DisposableEffect(flingVelocityPx) {
        state.attach(PageMotion(pagerState, scope, flingVelocityPx, focusRequester), hasEnd)
        onDispose { state.detach() }
    }
    SideEffect { state.update(hasEnd) }
    return pagerState
}

/** The default values of [ReaderPager]. */
public object ReaderPagerDefaults {
    /** The system bars and the display cutout. */
    public val tapInsets: WindowInsets
        @Composable get() = WindowInsets.systemBars.union(WindowInsets.displayCutout)
}
