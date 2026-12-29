package me.yu7400ki.koton.pager

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.TouchInjectionScope
import androidx.compose.ui.test.click
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Shows a pager and records where its pages rest. */
@RunWith(RobolectricTestRunner::class)
abstract class ReaderPagerTest {
    @get:Rule
    val composeRule: ComposeContentTestRule = createRule()

    protected open fun createRule(): ComposeContentTestRule = createComposeRule()

    protected var pageCount by mutableIntStateOf(9)
    protected var hasEnd by mutableStateOf(true)
    protected var direction by mutableStateOf(PageDirection.RightToLeft)
    protected var userTurnsEnabled by mutableStateOf(true)
    protected var centerTaps = 0

    /** Every stop of the shown state. */
    protected val stops = mutableListOf<PagerStop>()

    protected fun newState(initialPage: Int = 0, isInitiallyAtEnd: Boolean = false) =
        ReaderPagerState("pages", initialPage, isInitiallyAtEnd) { pageCount }

    @Composable
    protected fun Pager(
        state: ReaderPagerState,
        modifier: Modifier = Modifier,
        tapZones: TapZones = TapZones.Default,
        onCenterTap: (() -> Unit)? = { centerTaps += 1 },
        overlay: @Composable BoxScope.(Int) -> Unit = {},
        page: @Composable ReaderPageScope.(Int) -> Unit = { TestPage("page $it") }
    ) {
        LaunchedEffect(state) { snapshotFlow { state.settled }.collect { stop -> stop?.let { stops += it } } }
        ReaderPager(
            state = state,
            modifier = modifier,
            direction = direction,
            userTurnsEnabled = userTurnsEnabled,
            tapZones = tapZones,
            onCenterTap = onCenterTap,
            overlay = overlay,
            end = if (hasEnd) ({ TestPage("end") }) else null,
            page = page
        )
    }

    @Composable
    protected fun TestPage(name: String) {
        Box(Modifier.fillMaxSize().testTag(name)) { BasicText(name) }
    }

    /** Shows [state] and forgets its first stop. */
    protected fun show(state: ReaderPagerState = newState()): ReaderPagerState {
        composeRule.setContent { Pager(state) }
        composeRule.waitForIdle()
        stops.clear()
        return state
    }

    protected fun assertShown(name: String) {
        assertEquals(0f, leftOf(name), 0.5f)
    }

    protected fun assertNotShown(name: String) {
        composeRule.onNodeWithText(name).assertDoesNotExist()
    }

    protected fun leftOf(name: String): Float = composeRule
        .onNodeWithTag(name)
        .getUnclippedBoundsInRoot()
        .left.value

    protected fun tapAt(fraction: Float) =
        composeRule.onRoot().performTouchInput { click(Offset(width * fraction, height * 0.5f)) }

    protected fun tapLeft() = tapAt(0.1f)

    protected fun tapRight() = tapAt(0.9f)

    protected fun drag(from: Float, to: Float, millis: Long = 200, end: TouchInjectionScope.() -> Unit = { up() }) =
        composeRule.onRoot().performTouchInput {
            down(Offset(width * from, height * 0.5f))
            val steps = (millis / 16).toInt().coerceAtLeast(1)
            repeat(steps) { moveBy(Offset(width * (to - from) / steps, 0f), delayMillis = 16) }
            end()
        }

    /** Runs [block] while the test moves the clock, and then lets every motion end. */
    protected fun withPausedClock(block: () -> Unit) {
        composeRule.mainClock.autoAdvance = false
        block()
        composeRule.mainClock.advanceTimeBy(3_000)
        composeRule.mainClock.autoAdvance = true
        composeRule.waitForIdle()
    }

    protected fun places(): List<String> = stops.map { if (it.isAtEnd) "end" else "${it.page}" }
}
