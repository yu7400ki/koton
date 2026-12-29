package me.yu7400ki.koton.pager

import android.view.ViewConfiguration
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.KeyInjectionScope
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.requestFocus
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests the taps, swipes, and keys of a [ReaderPager]. */
@OptIn(ExperimentalTestApi::class)
class ReaderPagerInputTest : ReaderPagerTest() {
    @Test
    fun tappingTheZonesTurnsPagesInRightToLeftOrder() {
        show()
        tapLeft()
        composeRule.waitForIdle()
        assertShown("page 1")

        tapAt(0.5f)
        composeRule.waitForIdle()
        assertShown("page 1")
        assertEquals(1, centerTaps)

        tapRight()
        composeRule.waitForIdle()
        assertShown("page 0")
        assertEquals(1, centerTaps)
    }

    @Test
    fun tappingTheZonesTurnsPagesInLeftToRightOrder() {
        direction = PageDirection.LeftToRight
        show()
        tapRight()
        composeRule.waitForIdle()
        assertShown("page 1")
        tapLeft()
        composeRule.waitForIdle()
        assertShown("page 0")
    }

    @Test
    fun theZonesMeetAtFiveSixteenthsOfTheWidth() {
        show(newState(initialPage = 4))
        tapAt(0.32f)
        tapAt(0.68f)
        composeRule.waitForIdle()
        assertEquals(2, centerTaps)
        assertTrue(stops.isEmpty())

        tapAt(0.30f)
        composeRule.waitForIdle()
        tapAt(0.70f)
        composeRule.waitForIdle()
        assertEquals(listOf("5", "4"), places())
    }

    @Test
    fun bothSidesCanTurnForward() {
        val zones = TapZones(left = SideTap.Forward, right = SideTap.Forward)
        composeRule.setContent { Pager(newStateOnce, tapZones = zones) }
        composeRule.waitForIdle()
        tapLeft()
        composeRule.waitForIdle()
        tapRight()
        composeRule.waitForIdle()
        assertShown("page 2")
    }

    private val newStateOnce by lazy { newState() }

    @Test
    fun theDirectionOfTheUserInterfaceSwapsNothing() {
        composeRule.setContent {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) { Pager(newStateOnce) }
        }
        composeRule.waitForIdle()
        drag(from = 0.3f, to = 0.6f, end = {})
        composeRule.waitForIdle()
        assertTrue(composeRule.onNodeWithTag("page 0").fetchSemanticsNode().positionInRoot.x > 0f)
        composeRule.onRoot().performTouchInput { up() }
        composeRule.waitForIdle()
        assertShown("page 1")
        tapLeft()
        composeRule.waitForIdle()
        assertShown("page 2")
    }

    @Test
    fun aTapInAnInsetBelongsToTheZoneBesideIt() {
        composeRule.setContent {
            ReaderPager(
                state = newStateOnce,
                tapInsets = WindowInsets(left = 100.dp),
                onCenterTap = { centerTaps += 1 }
            ) { TestPage("page $it") }
        }
        composeRule.waitForIdle()
        composeRule.onRoot().performTouchInput { click(Offset(10f, 400f)) }
        composeRule.waitForIdle()
        assertShown("page 1")
        // The zones divide the 312 dp beside the inset.
        composeRule.onRoot().performTouchInput { click(Offset(190f, 400f)) }
        composeRule.waitForIdle()
        assertShown("page 2")
        composeRule.onRoot().performTouchInput { click(Offset(205f, 400f)) }
        composeRule.waitForIdle()
        assertEquals(1, centerTaps)
    }

    @Test
    fun aVerticalMoveAndATapOfTwoFingersTurnNoPage() {
        show()
        composeRule.onRoot().performTouchInput {
            down(Offset(width * 0.1f, height * 0.3f))
            repeat(5) { moveBy(Offset(0f, height * 0.08f), delayMillis = 20) }
            up()
        }
        composeRule.onRoot().performTouchInput {
            down(0, Offset(width * 0.1f, height * 0.4f))
            down(1, Offset(width * 0.15f, height * 0.6f))
            up(1)
            up(0)
        }
        composeRule.onRoot().performTouchInput {
            down(Offset(width * 0.1f, height * 0.4f))
            cancel()
        }
        composeRule.waitForIdle()
        assertTrue(stops.isEmpty())
    }

    @Test
    fun aSlowTapTurnsAPage() {
        show()
        composeRule.onRoot().performTouchInput { longClick(Offset(width * 0.1f, centerY), durationMillis = 1_500) }
        composeRule.waitForIdle()
        assertEquals(listOf("1"), places())
    }

    @Test
    fun aParentCanTakeLongPressesWhileTheZonesTakeTaps() {
        var longPresses = 0
        composeRule.setContent {
            Pager(
                newStateOnce,
                Modifier.pointerInput(Unit) { detectTapGestures(onLongPress = { longPresses += 1 }) }
            )
        }
        composeRule.waitForIdle()
        stops.clear()

        for (x in listOf(0.1f, 0.5f)) {
            composeRule.onRoot().performTouchInput { longClick(Offset(width * x, centerY)) }
            composeRule.waitForIdle()
        }
        assertEquals(2, longPresses)
        assertTrue(stops.isEmpty())
        assertEquals(0, centerTaps)

        tapLeft()
        tapAt(0.5f)
        composeRule.waitForIdle()
        assertEquals(2, longPresses)
        assertEquals(listOf("1"), places())
        assertEquals(1, centerTaps)
    }

    @Test
    fun aSlowTapBelongsToAClickableParent() {
        var clicks = 0
        composeRule.setContent { Pager(newStateOnce, Modifier.clickable { clicks += 1 }) }
        composeRule.waitForIdle()
        stops.clear()
        composeRule.onRoot().performTouchInput { longClick(Offset(width * 0.1f, centerY)) }
        composeRule.waitForIdle()
        assertEquals(1, clicks)
        assertTrue(stops.isEmpty())

        tapLeft()
        composeRule.waitForIdle()
        assertEquals(1, clicks)
        assertEquals(listOf("1"), places())
    }

    @Test
    fun aPageCanTakeLongPressesWhileTheZonesTakeTaps() {
        var longPresses = 0
        composeRule.setContent {
            Pager(newStateOnce) {
                Box(
                    Modifier.testTag("page $it").fillMaxSize().pointerInput(Unit) {
                        awaitPointerEventScope {
                            while (true) {
                                val changes = awaitPointerEvent().changes
                                val pressed = changes.first()
                                val held = pressed.uptimeMillis - downTime(pressed.pressed, pressed.uptimeMillis)
                                if (held >= ViewConfiguration.getLongPressTimeout()) {
                                    pressed.consume()
                                    if (!pressed.pressed) longPresses += 1
                                }
                            }
                        }
                    }
                )
            }
        }
        composeRule.waitForIdle()
        stops.clear()
        composeRule.onRoot().performTouchInput { longClick(Offset(width * 0.1f, centerY)) }
        composeRule.waitForIdle()
        assertEquals(1, longPresses)
        assertTrue(stops.isEmpty())
        tapLeft()
        composeRule.waitForIdle()
        assertEquals(listOf("1"), places())
    }

    private var downAt: Long? = null

    private fun downTime(isPressed: Boolean, now: Long): Long =
        (downAt ?: now).also { downAt = if (isPressed) it else null }

    @Test
    fun fastTapsTurnOnePageEach() {
        pageCount = 20
        val state = show()
        withPausedClock {
            repeat(7) {
                tapLeft()
                composeRule.mainClock.advanceTimeBy(48)
            }
            tapRight()
        }
        assertShown("page 6")
        assertEquals(6, state.settledPage)
        assertEquals(listOf("1", "2", "3", "4", "5", "6", "7", "6"), places())
    }

    @Test
    fun fastTapsStopAtTheEndPage() {
        pageCount = 3
        show()
        withPausedClock {
            repeat(6) {
                tapLeft()
                composeRule.mainClock.advanceTimeBy(32)
            }
        }
        assertShown("end")
        assertEquals(listOf("1", "2", "end"), places())
    }

    @Test
    fun aTurnStartsAtMostOnePageAwayFromItsPage() {
        val state = show()
        withPausedClock {
            composeRule.runOnUiThread { repeat(3) { state.turn(forward = true) } }
            composeRule.mainClock.advanceTimeByFrame()
            // The pages before the one before the target are never shown.
            assertNotShown("page 0")
            assertNotShown("page 1")
            assertTrue(leftOf("page 2") >= 0f)
        }
        assertShown("page 3")
    }

    @Test
    fun aTapDuringTheMotionOfASwipeAndASwipeDuringTheMotionOfATapEachTurnAPage() {
        show()
        withPausedClock {
            drag(from = 0.3f, to = 0.6f, millis = 100)
            composeRule.mainClock.advanceTimeBy(64)
            tapLeft()
            composeRule.mainClock.advanceTimeBy(64)
            drag(from = 0.3f, to = 0.6f, millis = 100)
        }
        assertShown("page 3")
        assertEquals(listOf("1", "2", "3"), places())
    }

    @Test
    fun aSwipeDuringATurnGoesOnFromThePageOfTheTurn() {
        val state = show()
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(32)
            drag(from = 0.3f, to = 0.45f, millis = 64, end = {})
            assertEquals(1, state.settledPage)
            assertEquals(1, state.currentPage)
            composeRule.onRoot().performTouchInput { up() }
        }
        assertShown("page 2")
        assertEquals(listOf("1", "2"), places())
    }

    @Test
    fun aDragShowsTheNeighborPage() {
        show(newState(initialPage = 1))
        // The previous page comes from the right.
        drag(from = 0.9f, to = 0.3f, end = {})
        composeRule.waitForIdle()
        assertTrue("${leftOf("page 1")}", leftOf("page 1") in -300f..-100f)
        assertEquals(412f, leftOf("page 0") - leftOf("page 1"), 1f)

        composeRule.onRoot().performTouchInput {
            moveTo(Offset(width * 0.8f, height * 0.5f), delayMillis = 200)
            advanceEventTime(500)
            up()
        }
        composeRule.waitForIdle()
        assertShown("page 1")
        assertTrue(stops.isEmpty())
    }

    @Test
    fun swipesTurnPagesInTheReadingDirectionAndReportEachPageOnce() {
        show()
        drag(from = 0.3f, to = 0.6f)
        composeRule.waitForIdle()
        assertShown("page 1")
        drag(from = 0.6f, to = 0.3f)
        composeRule.waitForIdle()
        assertShown("page 0")
        assertEquals(listOf("1", "0"), places())
    }

    @Test
    fun swipesTurnPagesInLeftToRightOrder() {
        direction = PageDirection.LeftToRight
        show()
        drag(from = 0.6f, to = 0.3f)
        composeRule.waitForIdle()
        assertShown("page 1")
    }

    @Test
    fun aSlowDragTurnsToTheNearestPage() {
        show()
        for ((to, expected) in listOf(0.55f to "page 0", 0.85f to "page 1")) {
            drag(from = 0.2f, to = to) {
                advanceEventTime(500)
                up()
            }
            composeRule.waitForIdle()
            assertShown(expected)
        }
    }

    @Test
    fun aLongFastSwipeTurnsOnePage() {
        show()
        drag(from = 0.02f, to = 0.98f, millis = 48)
        composeRule.waitForIdle()
        assertShown("page 1")
    }

    @Test
    fun aSwipeThatTheSystemTakesOverTurnsNoPage() {
        show()
        for (to in listOf(0.2f, 0.9f)) {
            drag(from = 0.01f, to = to, end = { cancel() })
            composeRule.waitForIdle()
            assertShown("page 0")
        }
        assertTrue(stops.isEmpty())
        tapLeft()
        composeRule.waitForIdle()
        assertShown("page 1")
    }

    private fun placesAfterKeys(press: KeyInjectionScope.() -> Unit): List<String> {
        show()
        composeRule.onRoot().performKeyInput(press)
        composeRule.waitForIdle()
        return places()
    }

    @Test
    fun keysTurnThePagesInTheDirectionOfTheirArrows() {
        show()
        val presses =
            listOf<KeyInjectionScope.() -> Unit>(
                { pressKey(Key.DirectionLeft) },
                { pressKey(Key.DirectionRight) },
                { pressKey(Key.DirectionDown) },
                { pressKey(Key.DirectionUp) },
                { pressKey(Key.PageDown) },
                { pressKey(Key.PageUp) },
                { pressKey(Key.Spacebar) },
                { withKeyDown(Key.ShiftLeft) { pressKey(Key.Spacebar) } }
            )
        for (press in presses) {
            composeRule.onRoot().performKeyInput(press)
            composeRule.waitForIdle()
        }
        assertEquals(List(8) { if (it % 2 == 0) "1" else "0" }, places())
    }

    @Test
    fun theArrowsWithShiftReachThePartsAroundThePagesAndTurnNothing() {
        val received = mutableListOf<Key>()
        val state = newState(initialPage = 4)
        composeRule.setContent {
            Pager(
                state,
                Modifier.onKeyEvent { event ->
                    if (event.type == KeyEventType.KeyDown) received += event.key
                    false
                }
            )
        }
        composeRule.waitForIdle()
        stops.clear()
        val arrows = listOf(Key.DirectionLeft, Key.DirectionRight, Key.DirectionDown, Key.DirectionUp)
        composeRule.onRoot().performKeyInput {
            withKeyDown(Key.ShiftLeft) { for (arrow in arrows) pressKey(arrow) }
        }
        composeRule.waitForIdle()
        assertEquals(arrows, received - Key.ShiftLeft)
        assertEquals(emptyList<String>(), places())

        composeRule.onRoot().performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(Key.Spacebar) } }
        composeRule.waitForIdle()
        assertEquals(listOf("3"), places())
        assertFalse(Key.Spacebar in received)
    }

    @Test
    fun theRightArrowTurnsForwardWhenPagesGoFromLeftToRight() {
        direction = PageDirection.LeftToRight
        assertEquals(listOf("1"), placesAfterKeys { pressKey(Key.DirectionRight) })
    }

    @Test
    fun theEnterKeysTapTheMiddleWhenTheyAreReleased() {
        show()
        for ((index, key) in listOf(Key.Enter, Key.NumPadEnter, Key.DirectionCenter).withIndex()) {
            composeRule.onRoot().performKeyInput { keyDown(key) }
            composeRule.waitForIdle()
            assertEquals(index, centerTaps)
            composeRule.onRoot().performKeyInput { keyUp(key) }
            composeRule.waitForIdle()
            assertEquals(index + 1, centerTaps)
        }
    }

    @Test
    fun theKeysOfAFocusedControlAreNotTakenByThePagesExceptThePageKeys() {
        var clicks = 0
        lateinit var inputModes: InputModeManager
        composeRule.setContent {
            inputModes = LocalInputModeManager.current
            Pager(newStateOnce, overlay = { Control("control", Modifier.align(Alignment.Center)) { clicks += 1 } })
        }
        composeRule.runOnIdle { inputModes.requestInputMode(InputMode.Keyboard) }
        stops.clear()
        val control = composeRule.onNodeWithText("control")
        control.requestFocus()
        control.performKeyInput {
            pressKey(Key.DirectionLeft)
            pressKey(Key.DirectionDown)
            pressKey(Key.Spacebar)
        }
        composeRule.waitForIdle()
        assertTrue(stops.isEmpty())
        assertEquals(1, clicks)
        assertEquals(0, centerTaps)

        control.requestFocus()
        control.performKeyInput { pressKey(Key.PageDown) }
        composeRule.waitForIdle()
        assertEquals(listOf("1"), places())

        composeRule.runOnIdle { newStateOnce.requestFocus() }
        composeRule.onRoot().performKeyInput { pressKey(Key.DirectionLeft) }
        composeRule.waitForIdle()
        assertEquals(listOf("1", "2"), places())
    }

    @Test
    fun aTapOnThePageTakesTheFocus() {
        lateinit var inputModes: InputModeManager
        composeRule.setContent {
            inputModes = LocalInputModeManager.current
            Pager(newStateOnce, overlay = { Control("control", Modifier.align(Alignment.TopCenter)) {} })
        }
        composeRule.runOnIdle { inputModes.requestInputMode(InputMode.Keyboard) }
        composeRule.onNodeWithText("control").requestFocus()
        composeRule.onNodeWithText("control").assertIsFocused()
        tapAt(0.5f)
        composeRule.waitForIdle()
        composeRule.onNodeWithText("control").assertIsNotFocused()
        stops.clear()
        composeRule.onRoot().performKeyInput { pressKey(Key.Spacebar) }
        composeRule.waitForIdle()
        assertEquals(listOf("1"), places())
    }

    /** Moves the focus by keys from each side of page 3, whose controls are inside of [container]. */
    private fun assertKeysKeepTheFocusInThePage(beyondViewportPageCount: Int, container: @Composable () -> Modifier) {
        lateinit var inputModes: InputModeManager
        val state = newState(initialPage = 3)
        var pagerHasFocus = false
        composeRule.setContent {
            inputModes = LocalInputModeManager.current
            ReaderPager(
                state = state,
                modifier = Modifier.onFocusChanged { pagerHasFocus = it.hasFocus },
                direction = direction,
                beyondViewportPageCount = beyondViewportPageCount
            ) { page ->
                Box(Modifier.fillMaxSize().testTag("page $page").then(container())) {
                    Box(Modifier.fillMaxSize()) {
                        Control("left of $page", Modifier.align(Alignment.CenterStart)) {}
                        Control("right of $page", Modifier.align(Alignment.CenterEnd)) {}
                    }
                }
            }
        }
        composeRule.runOnIdle { inputModes.requestInputMode(InputMode.Keyboard) }

        fun press(side: String, press: KeyInjectionScope.() -> Unit) {
            composeRule.onNodeWithText("$side of 3").requestFocus()
            composeRule.onNodeWithText("$side of 3").performKeyInput(press)
            composeRule.waitForIdle()
        }

        for (order in PageDirection.entries) {
            direction = order
            composeRule.waitForIdle()
            press("right") { pressKey(Key.DirectionLeft) }
            composeRule.onNodeWithText("left of 3").assertIsFocused()

            val keys =
                listOf<Triple<String, String, KeyInjectionScope.() -> Unit>>(
                    Triple("left", "left", { pressKey(Key.DirectionLeft) }),
                    Triple("right", "right", { pressKey(Key.DirectionRight) }),
                    Triple("right", "tab", { pressKey(Key.Tab) }),
                    Triple("left", "shift + tab", { withKeyDown(Key.ShiftLeft) { pressKey(Key.Tab) } })
                )
            for ((side, key, press) in keys) {
                press(side, press)
                for (page in listOf(2, 4)) {
                    for (control in listOf("left of $page", "right of $page")) {
                        val focused = composeRule.onAllNodes(hasText(control) and isFocused()).fetchSemanticsNodes()
                        assertTrue("$order, $key: $control has the focus", focused.isEmpty())
                    }
                }
                assertTrue("$order, $key: nothing has the focus", pagerHasFocus)
                assertEquals(3, state.currentPage)
                assertShown("page 3")
            }
        }
    }

    @Test
    fun keysDoNotMoveTheFocusToTheControlsOfAnotherPage() = assertKeysKeepTheFocusInThePage(0) { Modifier }

    @Test
    fun keysDoNotMoveTheFocusToTheControlsOfAComposedNeighbor() = assertKeysKeepTheFocusInThePage(1) { Modifier }

    @Test
    fun keysDoNotMoveTheFocusToTheGroupOfAComposedNeighbor() =
        assertKeysKeepTheFocusInThePage(1) { Modifier.focusGroup() }

    @Test
    fun keysDoNotMoveTheFocusToTheScrollingPartOfAComposedNeighbor() =
        assertKeysKeepTheFocusInThePage(1) { Modifier.verticalScroll(rememberScrollState()) }

    @Test
    fun pagesReceiveEveryGestureAndKeyWhileTheUserCannotTurnThem() {
        var dragged = 0f
        var taps = 0
        val state = newState()
        composeRule.setContent {
            Pager(state) {
                Box(
                    Modifier
                        .testTag("page $it")
                        .fillMaxSize()
                        .pointerInput(Unit) { detectTapGestures { taps += 1 } }
                        .pointerInput(Unit) {
                            awaitPointerEventScope {
                                while (true) {
                                    for (change in awaitPointerEvent().changes) {
                                        dragged += change.position.x - change.previousPosition.x
                                    }
                                }
                            }
                        }
                )
            }
        }
        composeRule.waitForIdle()
        stops.clear()
        userTurnsEnabled = false
        composeRule.waitForIdle()

        tapLeft()
        tapAt(0.5f)
        composeRule.waitForIdle()
        assertEquals(2, taps)
        dragged = 0f
        drag(from = 0.2f, to = 0.9f)
        composeRule.onRoot().performKeyInput {
            pressKey(Key.PageDown)
            pressKey(Key.Spacebar)
            pressKey(Key.Enter)
        }
        composeRule.waitForIdle()
        assertTrue(stops.isEmpty())
        assertEquals(0, centerTaps)
        assertEquals(412f * 0.7f, dragged, 1f)

        composeRule.runOnUiThread { state.turn(forward = true) }
        composeRule.waitForIdle()
        assertShown("page 1")
    }

    @Test
    fun disablingTurnsDuringADragGoesBackToThePage() {
        show()
        drag(from = 0.1f, to = 0.9f, end = {})
        composeRule.runOnIdle { userTurnsEnabled = false }
        composeRule.waitForIdle()
        composeRule.onRoot().performTouchInput { up() }
        composeRule.waitForIdle()
        assertShown("page 0")
        assertTrue(stops.isEmpty())
    }

    @Test
    fun noZonesLeaveEveryTapToTheOthersAndKeepSwipesAndKeys() {
        var taps = 0
        composeRule.setContent {
            Pager(newStateOnce, Modifier.clickable { taps += 1 }, tapZones = TapZones.None)
        }
        composeRule.waitForIdle()
        stops.clear()
        tapLeft()
        tapAt(0.5f)
        tapRight()
        composeRule.waitForIdle()
        assertEquals(3, taps)
        assertEquals(0, centerTaps)
        assertTrue(stops.isEmpty())

        drag(from = 0.3f, to = 0.6f)
        composeRule.waitForIdle()
        composeRule.onRoot().performKeyInput { pressKey(Key.PageDown) }
        composeRule.waitForIdle()
        assertEquals(listOf("1", "2"), places())
    }

    @Test
    fun withoutACenterTapTheMiddleIsLeftToTheOthers() {
        var taps = 0
        composeRule.setContent { Pager(newStateOnce, Modifier.clickable { taps += 1 }, onCenterTap = null) }
        composeRule.waitForIdle()
        stops.clear()
        tapAt(0.5f)
        composeRule.waitForIdle()
        assertEquals(1, taps)
        tapLeft()
        composeRule.waitForIdle()
        assertEquals(1, taps)
        assertEquals(listOf("1"), places())
    }

    @Test
    fun aControlInAPageTakesItsTap() {
        var clicks = 0
        composeRule.setContent {
            Pager(newStateOnce) { page ->
                Row(Modifier.fillMaxSize().testTag("page $page")) { Control("control $page") { clicks += 1 } }
            }
        }
        composeRule.waitForIdle()
        stops.clear()
        composeRule.onNodeWithText("control 0").performClick()
        composeRule.waitForIdle()
        assertEquals(1, clicks)
        assertTrue(stops.isEmpty())
    }

    @Test
    fun theOverlayStandsOverThePageAndIsHiddenAtTheEnd() {
        pageCount = 2
        composeRule.setContent {
            Pager(newStateOnce, overlay = { BasicText("${it + 1} / 2", Modifier.align(Alignment.BottomCenter)) })
        }
        composeRule.waitForIdle()
        composeRule.onNodeWithText("1 / 2").assertExists()
        tapLeft()
        composeRule.waitForIdle()
        composeRule.onNodeWithText("2 / 2").assertExists()
        tapLeft()
        composeRule.waitForIdle()
        assertShown("end")
        assertNotShown("2 / 2")
    }

    @Composable
    private fun Control(name: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
        Box(modifier.size(80.dp).clickable(onClick = onClick)) { BasicText(name) }
    }
}

/** Tests page turns while the animations of the device are off. */
class ReaderPagerReducedMotionTest : ReaderPagerTest() {
    @OptIn(ExperimentalTestApi::class)
    override fun createRule(): ComposeContentTestRule = createComposeRule(
        effectContext =
            object : MotionDurationScale {
                override val scaleFactor = 0f
            }
    )

    @Test
    fun aTapShowsTheNextPageWithoutMotion() {
        val state = show()
        assertNull(stops.lastOrNull())
        withPausedClock {
            tapLeft()
            repeat(3) { composeRule.mainClock.advanceTimeByFrame() }
            assertEquals(1, state.settledPage)
            assertShown("page 1")
        }
    }
}
