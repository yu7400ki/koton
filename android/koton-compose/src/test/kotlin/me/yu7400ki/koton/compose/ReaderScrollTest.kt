package me.yu7400ki.koton.compose

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.TouchInjectionScope
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.requestFocus
import androidx.compose.ui.test.swipe
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.ceil
import kotlinx.coroutines.launch
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.TextHit
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.Underline
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** Tests how a reader of scrolled text moves. */
@OptIn(ExperimentalTestApi::class)
class ReaderScrollTest : ReaderTest() {
    private var edges by mutableStateOf(ObscuredEdges.None)
    private var endContent: @Composable EndScope.() -> Unit by mutableStateOf({ Box(Modifier.testTag("end")) })
    private val longPresses = mutableListOf<TextHit>()
    private var centerTaps = 0
    private val frames = mutableListOf<ScrollFrame>()

    @Composable
    override fun Text(state: DocumentReaderState) {
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size).testTag("reader"),
            state = state,
            style = style,
            framePolicy = framePolicy,
            contentInsets = contentInsets,
            obscuredEdges = { edges },
            onCenterTap = { centerTaps += 1 },
            onTextLongPress = { longPresses += it },
            end = if (hasEnd) endContent else null
        )
    }

    @Before
    fun scrolls() {
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        document = lines(200)
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.scrollFrame(space: ReaderSpace) =
                    with(ReaderFramePolicy.Default) { scrollFrame(space) }.also { frames += it }
            }
    }

    /** Paragraphs of one line each. */
    private fun lines(count: Int) = Document.fromPlainText(List(count) { "あいう" }.joinToString("\n"))

    private fun line(index: Int) = TextPosition(index, 0)

    /** Returns the distance from the top of the reader to the place of the line of paragraph [index]. */
    private fun DocumentReaderState.placeOf(index: Int): Float {
        val layout = checkNotNull(layout)
        val line = checkNotNull(layout.lineOf(line(index)))
        val before = if (line == 0) Float.NEGATIVE_INFINITY else layout.lines[line - 1].rect.bottom
        val rect = layout.lines[line].rect
        return origin.y +
            maxOf(before, rect.top - rect.height() * layout.metrics.run { annotationBand / characterBand })
    }

    private fun DocumentReaderState.assertRead(index: Int, edge: Float = 0f) {
        assertEquals(line(index), checkNotNull(layout).run { lines[lineOf(position)!!].range.start })
        assertEquals(edge, placeOf(index), 1f)
    }

    private fun touch(block: TouchInjectionScope.() -> Unit) {
        reader.performTouchInput(block)
        composeRule.waitForIdle()
    }

    private fun TouchInjectionScope.dragBy(distance: Float) {
        val slop = viewConfiguration.touchSlop
        down(center)
        moveBy(Offset(0f, if (distance > 0) -slop else slop))
        repeat(4) { moveBy(Offset(0f, -distance / 4)) }
    }

    /** Moves the text up by [distance] pixels, or down when it is negative, and lets it rest. */
    private fun drag(distance: Float) = touch {
        dragBy(distance)
        advanceEventTime(1_000)
        moveBy(Offset.Zero)
        up()
    }

    /** Moves the text like [drag], and releases it while it moves. */
    private fun fling(distance: Float) = touch { swipe(center, center - Offset(0f, distance), durationMillis = 80) }

    private fun press(key: Key) {
        composeRule.onRoot().performKeyInput { pressKey(key) }
        composeRule.waitForIdle()
    }

    private val DocumentReaderState.endTop: Float
        get() = composeRule.onNodeWithTag("end", useUnmergedTree = true).fetchSemanticsNode().run {
            positionInRoot.y - reader.fetchSemanticsNode().positionInRoot.y
        }

    @Test
    fun theFirstLineStandsWhereThePolicyPlacesIt() {
        contentInsets = WindowInsets(top = 30)
        val state = show()
        assertEquals(frames.last().top, state.rects(checkNotNull(state.layout?.rangeOf(0..0))).single().top, 0.5f)
        assertEquals(0, state.progress?.percent)
        assertStop(TextPosition.Start, MoveCause.Restore)
        drag(500f)
        drag(-900f)
        assertEquals(frames.last().top, state.rects(checkNotNull(state.layout?.rangeOf(0..0))).single().top, 0.5f)
        assertStop(TextPosition.Start, MoveCause.User)
    }

    @Test
    fun aJumpPutsItsLineBelowWhatCoversTheTop() {
        edges = ObscuredEdges(top = EdgeBar(0.dp))
        val state = showReady(newState(line(20)))
        state.assertRead(20)
        change { state.requestScrollTo(TextPosition(40, 1)) }
        assertStop(TextPosition(40, 1), MoveCause.Jump, isForward = true)
        state.assertRead(40)
        change { edges = ObscuredEdges(top = EdgeBar(90.dp)) }
        state.assertRead(40, 90f)
        change { contentInsets = WindowInsets(top = 100) }
        state.assertRead(40, 100f)
        assertEquals(1, stops.size)
        change { state.requestScrollTo(line(30)) }
        assertStop(line(30), MoveCause.Jump)
        state.assertRead(30, 100f)
    }

    @Test
    fun theTextStaysWhenTheEdgesChangeAfterAScroll() {
        val state = showReady(newState(line(40)))
        drag(10f)
        val before = state.placeOf(45)
        val position = state.position
        for (covered in listOf(
            ObscuredEdges(EdgeBar(90.dp), EdgeBar(150.dp)),
            ObscuredEdges.None,
            ObscuredEdges(foot = 40.dp)
        )) {
            change { edges = covered }
            assertEquals(before, state.placeOf(45), 0f)
            assertEquals(position, state.position)
        }
        assertEquals(1, stops.size)
        change { contentInsets = WindowInsets(top = 50) }
        assertEquals(before, state.placeOf(45), 0f)
    }

    @Test
    fun aScrollIsReportedOnceWhereItRests() {
        val state = showReady(newState(line(20)))
        drag(500f)
        val stop = stops.single()
        assertStop(state.position, MoveCause.User, isForward = true)
        assertEquals(state.progress?.percent, stop.percent)
        assertTrue(state.position > line(30))
        assertTrue(state.placeOf(state.position.block) <= 1 && state.placeOf(state.position.block + 1) > 0)
        drag(-100f)
        assertEquals(2, stops.size)
        assertStop(state.position, MoveCause.User)
    }

    @Test
    fun thePositionFollowsTheFingerBeforeItIsReported() {
        val state = showReady(newState(line(20)))
        touch { dragBy(400f) }
        assertTrue(state.position > line(25))
        assertTrue(state.isMoving)
        assertEquals(0, stops.size)
        touch {
            advanceEventTime(1_000)
            moveBy(Offset.Zero)
            up()
        }
        assertFalse(state.isMoving)
        assertStop(state.position, MoveCause.User, isForward = true)
        assertEquals(1, stops.size)
    }

    @Test
    fun aFlingRestsWithALineAtTheReadingEdgeAndIsReportedOnce() {
        document = lines(3_000)
        val state = showReady(newState(line(1_000)))
        for (distance in listOf(150f, 211f, 400f, -170f, -333f)) {
            val before = state.position.block
            stops.clear()
            fling(distance)
            val moved = (state.position.block - before) * if (distance > 0) 1 else -1
            assertTrue("$distance: $moved", moved * 34 > abs(distance))
            state.assertRead(state.position.block)
            assertStop(state.position, MoveCause.User, isForward = distance > 0)
            assertEquals(1, stops.size)
        }
    }

    @Test
    fun aFlingMovesWithoutTheAnimationsOfTheDevice() {
        // The test clock has no scale of the durations. The animation of a fling has one of its own.
        document = lines(3_000)
        val state = showReady()
        withPausedClock {
            reader.performTouchInput { swipe(center, center - Offset(0f, 300f), durationMillis = 80) }
            composeRule.mainClock.advanceTimeBy(48)
            val early = state.position
            composeRule.mainClock.advanceTimeBy(300)
            assertTrue(state.isMoving)
            assertTrue(state.position > early)
        }
        assertFalse(state.isMoving)
    }

    @Test
    fun aReleaseWithoutSpeedLeavesTheTextWhereItIs() {
        val state = showReady(newState(line(40)))
        val before = state.placeOf(45)
        drag(15f)
        assertEquals(before - 15, state.placeOf(45), 1f)
        assertEquals(1, stops.size)
    }

    @Test
    fun aTapAnywhereCallsBackAndALongPressSelects() {
        val state = showReady()
        for (x in listOf(5f, 200f, 395f)) touch { click(Offset(x, 700f)) }
        assertEquals(3, centerTaps)
        val pressed = state.rects(checkNotNull(state.layout?.rangeOf(3..3))).single()
        touch { longClick(pressed.centerLeft + Offset(3f, 0f)) }
        assertEquals(line(3), longPresses.single().position)
        assertEquals(3, centerTaps)
        assertEquals(0, stops.size)
    }

    @Test
    fun aTapDuringAFlingOnlyStopsIt() {
        document = lines(3_000)
        val state = showReady()
        withPausedClock {
            reader.performTouchInput { swipe(center, center - Offset(0f, 400f), durationMillis = 60) }
            composeRule.mainClock.advanceTimeBy(100)
            reader.performTouchInput { down(center) }
            composeRule.mainClock.advanceTimeBy(100)
            val stopped = state.origin
            reader.performTouchInput { up() }
            composeRule.mainClock.advanceTimeBy(2_000)
            assertEquals(stopped, state.origin)
        }
        assertEquals(0, centerTaps)
        assertTrue(state.position > line(10))
        assertStop(state.position, MoveCause.User, isForward = true)
        touch { click(center) }
        assertEquals(1, centerTaps)
    }

    @Test
    fun thePercentageIsWholeWhereTheEndOfTheTextIsShown() {
        val state = showReady(newState(line(160)))
        edges = ObscuredEdges(foot = 40.dp)
        composeRule.waitForIdle()
        val last = checkNotNull(state.layout).lines.lastIndex
        var shown = 0
        repeat(60) {
            drag(17f)
            val bottom = state.origin.y + checkNotNull(state.layout).lines[last].rect.bottom
            assertEquals("$bottom", bottom <= 760f + 1, state.progress?.percent == 100)
            assertEquals(state.progress?.percent == 100, stops.last().isTextEndShown)
            assertEquals(state.progress?.percent, stops.last().percent)
            if (stops.last().isTextEndShown) shown += 1
        }
        assertTrue(shown in 1..59)
    }

    @Test
    fun theStopsOfTheSliderAreTheLinesThatCanBeReached() {
        val state = showReady()
        val progress = checkNotNull(state.progress)
        assertTrue(progress.stopCount in 100..199)
        for (stop in listOf(1, 57, progress.stopCount - 1)) {
            change { state.requestScrollToStop(stop) }
            assertStop(progress.positionAt(stop), MoveCause.Jump, isForward = true)
            assertEquals(stop, state.progress?.stop)
            assertEquals(progress.percentAt(stop), state.progress?.percent)
        }
        assertEquals(100, state.progress?.percent)
        change { state.requestScrollTo(TextPosition(57, 2)) }
        change { state.requestScrollToStop(57) }
        assertStop(TextPosition(57, 2), MoveCause.Jump)
    }

    @Test
    fun aTextThatFitsTheReaderIsReadAtOnce() {
        document = lines(3)
        val state = show()
        assertStop(TextPosition.Start, MoveCause.Restore)
        assertTrue(stops.single().isTextEndShown)
        assertEquals(1, state.progress?.stopCount)
        assertEquals(100, state.progress?.percent)
        assertTrue(state.isEndVisible)
        endContent = { Box(Modifier.fillMaxWidth().height(800.dp)) }
        composeRule.waitForIdle()
        assertFalse(state.isAtEnd)
        fling(300f)
        assertTrue(state.isAtEnd)
        hasEnd = false
        composeRule.waitForIdle()
        assertFalse(state.isAtEnd)
        drag(300f)
        assertEquals(frames.last().top, state.rects(checkNotNull(state.layout?.rangeOf(0..0))).single().top, 0.5f)
    }

    @Test
    fun aTextWithNothingToMoveToHasNoStopOfTheUser() {
        document = lines(3)
        val state = show()
        fling(300f)
        drag(-300f)
        assertEquals(MoveCause.Restore, stops.single().cause)
        assertTrue(stops.single().isTextEndShown)
        assertTrue(state.isEndVisible)
        assertFalse(state.isAtEnd)
    }

    @Test
    fun aLowEndBelowAShortTextIsVisibleButNotEnteredByAScroll() {
        document = lines(3)
        endContent = { Box(Modifier.fillMaxWidth().height(790.dp)) }
        val state = show()
        repeat(3) { drag(300f) }
        assertEquals(MoveCause.User, stops.last().cause)
        assertTrue(state.isEndVisible)
        assertFalse(state.isAtEnd)
        change { state.requestScrollToEnd() }
        assertTrue(state.isAtEnd)
    }

    @Test
    fun movesByScreensOfWholeLinesInBothDirections() {
        edges = ObscuredEdges(EdgeBar(50.dp), EdgeBar(90.dp))
        val state = showReady()
        val read = mutableListOf(state.position.block)
        var last = 0
        repeat(3) {
            val before = checkNotNull(state.layout).lines.indexOfLast { it.rect.bottom + state.origin.y <= 710.5f }
            change { scope.launch { state.moveForward() } }
            last = state.position.block
            assertEquals(before + 1, last)
            state.assertRead(last, 50f)
            assertStop(line(last), MoveCause.User, isForward = true)
            read += last
        }
        assertEquals(3, stops.size)
        for (before in read.dropLast(1).reversed()) {
            change { scope.launch { state.moveBackward() } }
            assertTrue(abs(before - state.position.block) <= 1)
            assertStop(state.position, MoveCause.User)
        }
        val results = mutableListOf<Boolean>()
        change { state.requestScrollTo(TextPosition.Start) }
        change { scope.launch { results += state.moveBackward() } }
        change { state.requestScrollToEnd() }
        repeat(3) { change { scope.launch { results += state.moveForward() } } }
        assertFalse(results.first())
        assertFalse(results.last())
    }

    @Test
    fun aMotionEndsAtItsTargetWhenItIsSettled() {
        val state = showReady()
        change { scope.launch { state.moveForward() } }
        val target = state.origin
        change { state.requestScrollTo(TextPosition.Start) }
        stops.clear()
        withPausedClock {
            composeRule.runOnUiThread { scope.launch { state.moveForward() } }
            composeRule.mainClock.advanceTimeBy(64)
            assertTrue(state.isMoving)
            assertTrue(state.origin != target)
            composeRule.runOnUiThread { state.settleNow() }
            assertEquals(target, state.origin)
            composeRule.mainClock.advanceTimeByFrame()
            assertEquals(MoveCause.User, state.settled?.cause)
        }
        assertEquals(target, state.origin)
        assertEquals(1, stops.size)
    }

    @Test
    fun theKeysScroll() {
        val state = showReady()
        press(Key.PageDown)
        val page = state.position.block
        assertTrue(page > 10)
        state.assertRead(page)
        press(Key.Spacebar)
        assertTrue(state.position.block > page + 10)
        composeRule.onRoot().performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(Key.Spacebar) } }
        composeRule.waitForIdle()
        assertTrue(abs(state.position.block - page) <= 1)
        press(Key.PageUp)
        assertEquals(TextPosition.Start, state.position)

        val start = state.origin.y
        press(Key.DirectionDown)
        assertEquals(start - 120, state.origin.y, 1f)
        composeRule.onRoot().performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(Key.DirectionDown) } }
        composeRule.waitForIdle()
        assertEquals(start - 120, state.origin.y, 1f)
        press(Key.DirectionUp)
        assertEquals(start, state.origin.y, 1f)
        press(Key.Enter)
        assertEquals(1, centerTaps)
    }

    @Test
    fun keysInARowSkipNoLine() {
        val state = showReady()
        repeat(3) { press(Key.PageDown) }
        val target = state.position
        change { state.requestScrollTo(TextPosition.Start) }
        withPausedClock {
            repeat(3) {
                composeRule.onRoot().performKeyInput { pressKey(Key.PageDown) }
                composeRule.mainClock.advanceTimeBy(48)
            }
        }
        assertEquals(target, state.position)
        state.assertRead(target.block)
    }

    @Test
    fun keysOfAPartInTheEndBelongToThatPart() {
        endContent = { Box(Modifier.size(50.dp).testTag("button").focusable()) }
        val state = showReady()
        change { state.requestScrollToEnd() }
        composeRule.onNodeWithTag("button").requestFocus()
        val before = state.origin
        for (key in listOf(Key.Spacebar, Key.DirectionUp, Key.Enter)) press(key)
        assertEquals(before, state.origin)
        assertEquals(0, centerTaps)
        press(Key.PageUp)
        assertTrue(before != state.origin)
    }

    @Test
    fun anotherLayoutKeepsTheReadLineAndItsHiddenPart() {
        val state = showReady(newState(line(40)))
        drag(34f * 2 + 10)
        val position = state.position
        val hidden = -state.placeOf(position.block)
        assertTrue("$hidden", hidden in 5f..30f)
        stops.clear()
        change { style = style.copy(fontSize = 40.sp) }
        assertEquals(position, state.position)
        assertStop(position, MoveCause.Relayout)
        assertTrue(-state.placeOf(position.block) > hidden * 1.3f)
        change { style = style.copy(fontSize = ReaderStyle.Default.fontSize) }
        assertEquals(hidden, -state.placeOf(position.block), 1f)
        assertEquals(position, state.position)
    }

    @Test
    fun aSizeThatOnlyDiffersInTheHeightKeepsTheLayoutAndTheReadLine() {
        val state = showReady(newState(line(40)))
        drag(100f)
        val before = state.placeOf(45)
        for (height in listOf(500, 900, 800)) {
            change { size = DpSize(400.dp, height.dp) }
            assertEquals(before, state.placeOf(45), 1f)
        }
        assertEquals(0, typesetter.requests.size)
    }

    @Test
    fun scrollsAfterTheSizeOrTheLayoutChangedDuringADrag() {
        val state = showReady(newState(line(100)))
        for (change in listOf({ size = DpSize(400.dp, 600.dp) }, { size = DpSize(300.dp, 800.dp) })) {
            reader.performTouchInput { dragBy(100f) }
            change(change)
            touch { up() }
            assertFalse(state.isMoving)
            // The part of the drag before the change is reported.
            assertStop(state.position, MoveCause.User, isForward = true)
            val before = state.position
            drag(200f)
            assertTrue(state.position > before)
            assertStop(state.position, MoveCause.User, isForward = true)
            touch { click(center) }
        }
        assertEquals(2, centerTaps)
    }

    @Test
    fun aFlingGoesOnInAnotherLayoutAndEndsWithAWholeLine() {
        document = lines(3_000)
        val state = showReady(newState(line(1_000)))
        withPausedClock {
            reader.performTouchInput { swipe(center, center - Offset(0f, 300f), durationMillis = 80) }
            composeRule.mainClock.advanceTimeBy(100)
            val before = state.position
            composeRule.runOnUiThread { style = style.copy(fontSize = 30.sp) }
            composeRule.mainClock.advanceTimeBy(100)
            assertTrue(state.isMoving)
            composeRule.mainClock.advanceTimeBy(3_000)
            assertTrue(state.position > before)
        }
        state.assertRead(state.position.block)
        assertEquals(listOf(MoveCause.Relayout, MoveCause.User), stops.map { it.cause })
    }

    @Test
    fun theModesKeepThePositionTheEndAndTheFocus() {
        val state = showReady(newState(TextPosition(100, 1)))
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalScroll, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            assertEquals(TextPosition(100, 1), state.position)
            assertStop(TextPosition(100, 1), MoveCause.Relayout)
        }
        change { style = style.copy(mode = ReaderMode.HorizontalScroll) }
        press(Key.PageDown)
        assertTrue(state.position > TextPosition(105, 0))
        val position = state.position
        change { state.requestScrollToEnd() }
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalScroll)) {
            change { style = style.copy(mode = mode) }
            assertStop(position, MoveCause.Relayout, isAtEnd = true)
        }
        assertTrue(state.isEndVisible)
    }

    @Test
    fun aModeThatIsChosenDuringAScrollShowsThePlaceOfTheScroll() {
        val state = showReady()
        reader.performTouchInput { dragBy(380f) }
        composeRule.waitForIdle()
        val position = state.position
        assertTrue(position > line(3))
        change { style = style.copy(mode = ReaderMode.VerticalPages) }
        assertEquals(position, state.position)
        reader.performTouchInput { up() }
        composeRule.waitForIdle()
        assertEquals(position, state.position)
    }

    @Test
    fun anEmptyTextIsFollowedByItsEndAndHasNoPlace() {
        document = Document.fromPlainText("")
        endContent = { Box(Modifier.fillMaxWidth().height(800.dp)) }
        val state = show()
        assertEquals(ReaderStatus.Blank, state.status)
        assertNull(state.hitTest(Offset(200f, 100f)))
        assertTrue(state.isEndVisible)
        drag(700f)
        assertTrue(state.isEndVisible)
        assertEquals(TextPosition.Start, state.position)
        assertFalse(state.isAtEnd)
        assertNull(state.settled)
        change { document = Document(emptyList()) }
        assertEquals(ReaderStatus.Blank, state.status)
        change { document = lines(100) }
        assertEquals(ReaderStatus.Ready, state.status)
        assertEquals(TextPosition.Start, state.position)
        assertFalse(state.isAtEnd)
    }

    @Test
    fun theEndFollowsTheLastLine() {
        endContent = { Box(Modifier.fillMaxWidth().height(780.dp).testTag("end")) }
        val state = showReady(newState(line(176)))
        repeat(20) {
            drag(37f)
            if (state.isEndVisible) {
                val bottom = checkNotNull(state.layout).lines.last().rect.bottom + state.origin.y
                assertEquals(bottom, state.endTop, 1f)
            }
        }
        assertTrue(state.isEndVisible)
    }

    @Test
    fun theUserIsAtTheEndWhereItIsInTheMiddle() {
        val state = showReady(newState(line(170)))
        var hasEntered = false
        repeat(70) {
            drag(25f)
            val isAtEnd = state.isEndVisible && state.endTop <= 400f
            assertEquals(isAtEnd, state.isAtEnd)
            assertEquals(isAtEnd, stops.last().isAtEnd)
            hasEntered = hasEntered || isAtEnd
        }
        assertTrue(hasEntered)
        val before = state.position
        change { state.requestScrollTo(line(20)) }
        assertStop(line(20), MoveCause.Jump)
        assertTrue(before > line(100))
    }

    @Test
    fun theEndIsHigherThanHalfOfTheReaderAndOpensBelowTheEdges() {
        endContent = { Box(Modifier.fillMaxWidth().height(10.dp).testTag("end")) }
        val state = showReady()
        change { state.requestScrollToEnd() }
        assertStop(TextPosition.Start, MoveCause.Jump, isForward = true, isAtEnd = true)
        assertTrue(state.isAtEnd)
        assertEquals(399f, state.endTop, 1f)

        endContent = { Box(Modifier.fillMaxWidth().height(780.dp).testTag("end")) }
        composeRule.waitForIdle()
        change { state.requestScrollToEnd() }
        assertEquals(20f, state.endTop, 1f)
        change {
            edges = ObscuredEdges(top = EdgeBar(60.dp))
            state.requestScrollToEnd()
        }
        assertEquals(60f, state.endTop, 1f)
        change { state.requestScrollToEnd(fillsScreen = true) }
        assertEquals(0f, state.endTop, 1f)
    }

    @Test
    fun anEndThatFillsTheScreenStaysUntilTheUserLeavesIt() {
        val seen = mutableListOf<Triple<Float, Float, Float?>>()
        endContent = {
            seen += Triple(viewportHeight.value, coveredTop.value, restingTop?.value)
            Box(Modifier.fillMaxWidth().height(10.dp).testTag("end"))
        }
        edges = ObscuredEdges(top = EdgeBar(60.dp))
        val state = showReady()
        change { state.requestScrollToEnd(fillsScreen = true) }
        assertEquals(Triple(800f, 60f, 0f), seen.last())
        for (change in listOf({ size = DpSize(800.dp, 400.dp) }, { style = style.copy(fontSize = 30.sp) })) {
            change(change)
            assertEquals(0f, state.endTop, 0f)
            assertTrue(state.isAtEnd)
        }
        reader.performTouchInput { dragBy(-100f) }
        composeRule.waitForIdle()
        assertNull(seen.last().third)
        touch { up() }
        drag(-900f)
        assertFalse(state.isEndVisible)
        drag(3_000f)
        assertEquals(199f, state.endTop, 1f)
    }

    @Test
    fun anEndThatIsOpenedFirstOrRestoredIsShownWithoutTheText() {
        val tester = StateRestorationTester(composeRule)
        lateinit var state: DocumentReaderState
        tester.setContent {
            state = rememberDocumentReaderState("text", initialPosition = line(50), isInitiallyAtEnd = true)
            Reader(state)
        }
        composeRule.waitForIdle()
        assertStop(line(50), MoveCause.Restore, isAtEnd = true)
        assertTrue(state.isAtEnd)
        change { state.requestScrollToEnd(fillsScreen = true) }
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertStop(line(50), MoveCause.Restore, isAtEnd = true)
        assertEquals(0f, state.endTop, 0f)
        change { state.requestScrollTo(state.position) }
        state.assertRead(50)
    }

    @Test
    fun anEndThatScrollsByItselfHasALimitedHeight() {
        endContent = {
            Column(Modifier.testTag("end").verticalScroll(rememberScrollState())) {
                repeat(30) { Box(Modifier.size(100.dp).background(Color.Red)) }
            }
        }
        val state = showReady()
        change { state.requestScrollToEnd() }
        assertEquals(800, composeRule.onNodeWithTag("end").fetchSemanticsNode().size.height)
        assertEquals(0f, state.endTop, 1f)
        assertNotNull(composeRule.onNodeWithTag("end").fetchSemanticsNode().config[SemanticsActions.ScrollBy])
    }

    @Test
    fun aTextWithoutAnEndScrollsToItsLastLine() {
        hasEnd = false
        val state = showReady()
        change { state.requestScrollToEnd() }
        assertFalse(state.isAtEnd)
        assertEquals(state.progress?.run { positionAt(stopCount - 1) }, state.position)
        assertTrue(stops.last().isTextEndShown)
        drag(3_000f)
        val bottom = state.origin.y + checkNotNull(state.layout).lines.last().rect.bottom
        assertEquals(800f - 32f, bottom, 1f)
    }

    @Test
    fun aContentThatGoesAwayLeavesTheLastLines() {
        val state = showReady()
        change { state.requestScrollToEnd() }
        change { hasEnd = false }
        assertFalse(state.isAtEnd)
        assertEquals(100, state.progress?.percent)
        assertTrue(state.position > line(100))
    }

    @Test
    fun aFirstImageThatIsHigherThanTheReaderIsReadByScreens() {
        size = DpSize(800.dp, 360.dp)
        document = buildDocument {
            image("map", 1_000f, 3_000f)
            repeat(30) { paragraph("あいう") }
        }
        val state = showReady()
        for (move in listOf<() -> Unit>({ press(Key.PageDown) }, { press(Key.Spacebar) }, {
            scope.launch { state.moveForward() }
            composeRule.waitForIdle()
        })) {
            val before = state.origin.y
            move()
            assertTrue(state.origin.y in before - 360f..before - 200f)
        }
        var origin = 0f
        while (state.position == TextPosition.Start) {
            origin = state.origin.y
            press(Key.PageDown)
        }
        // The lines before the new screen were below the end of the image.
        val lines = checkNotNull(state.layout).lines
        assertTrue(origin + lines[state.position.block - 1].rect.bottom <= 360f)
    }

    @Test
    fun theEndComesUpBeforeItsContentScrolls() {
        val content = ScrollState(0)
        endContent = {
            Column(Modifier.fillMaxWidth().testTag("end").verticalScroll(content)) {
                repeat(30) { Box(Modifier.size(100.dp).background(Color.Red)) }
            }
        }
        val state = showReady()
        change { state.requestScrollToEnd() }
        drag(-300f)
        assertEquals(300f, state.endTop, 1f)
        stops.clear()

        touch {
            down(Offset(centerX, 700f))
            moveBy(Offset(0f, -viewConfiguration.touchSlop))
            repeat(10) { moveBy(Offset(0f, -20f)) }
        }
        assertEquals(100f, state.endTop, 1f)
        assertEquals(0, content.value)
        assertTrue(state.isMoving)
        assertEquals(0, stops.size)
        touch { repeat(10) { moveBy(Offset(0f, -20f)) } }
        assertEquals(0f, state.endTop, 0f)
        assertEquals(100f, content.value.toFloat(), 1f)
        touch {
            advanceEventTime(1_000)
            moveBy(Offset.Zero)
            up()
        }
        assertFalse(state.isMoving)
        assertStop(state.position, MoveCause.User, isForward = true, isAtEnd = true)
        assertEquals(1, stops.size)

        // Back, the content scrolls to its start before the text comes down.
        drag(-60f)
        assertEquals(0f, state.endTop, 0f)
        drag(-140f)
        assertEquals(100f, state.endTop, 1f)
        assertEquals(0, content.value)
        assertEquals(2, stops.size)

        fling(400f)
        assertEquals(0f, state.endTop, 0f)
        assertTrue(content.value > 100)
        assertEquals(3, stops.size)
    }

    @Test
    fun aLineWithLargerCharactersIsReadFromItsOwnBandOn() {
        document = buildDocument {
            repeat(60) {
                if (it == 20) heading(1, "あい", ParagraphFormat(scale = 2f, linesBefore = 3)) else paragraph("あいう")
            }
        }
        val state = showReady(newState(line(20)))
        val rect = checkNotNull(state.layout).lines[20].rect
        assertEquals(40f, rect.height(), 0.01f)
        state.assertRead(20)
        assertTrue(rect.top + state.origin.y > 15)
    }

    /** The top bar as an app that hides it has it. */
    private fun bar(isShown: Boolean, height: Int = 90) = ObscuredEdges(EdgeBar(height.dp, isShown))

    @Test
    fun theTextStaysWhenABarComesOrGoesAfterAJump() {
        edges = bar(isShown = false)
        val state = showReady(newState(line(40)))
        for (isShown in listOf(false, true)) {
            if (isShown) {
                change {
                    edges = bar(isShown = true)
                    contentInsets = WindowInsets(top = 0)
                    state.requestScrollTo(line(40))
                }
            }
            state.assertRead(40, if (isShown) 90f else 0f)
            val before = state.origin
            for (next in listOf(!isShown, isShown, !isShown)) {
                change { edges = bar(next) }
                assertEquals(before, state.origin)
                change { contentInsets = WindowInsets(top = if (next) 40 else 0) }
                assertEquals(before, state.origin)
                change { edges = bar(next, height = 120) }
                assertEquals(before, state.origin)
            }
        }
    }

    @Test
    fun aJumpFollowsTheHeightOfItsBarUntilAScroll() {
        // The app knows the height of its bar only after the first frame.
        edges = bar(isShown = true, height = 0)
        val state = showReady(newState(line(40)))
        state.assertRead(40)
        for (height in listOf(90, 130, 70)) {
            change { edges = bar(isShown = true, height = height) }
            state.assertRead(40, height.toFloat())
        }
        change { contentInsets = WindowInsets(top = 100) }
        state.assertRead(40, 100f)
        drag(10f)
        val before = state.origin
        change { edges = bar(isShown = true, height = 150) }
        change { contentInsets = WindowInsets(top = 0) }
        assertEquals(before, state.origin)
    }

    @Test
    fun aJumpAndItsBarCanChangeInAnyOrder() {
        val state = showReady(newState(line(20)))
        for (isShown in listOf(true, false)) {
            val origins = listOf(true, false).map { jumpsFirst ->
                change {
                    edges = bar(!isShown)
                    state.requestScrollTo(line(20))
                }
                change {
                    if (jumpsFirst) state.requestScrollTo(line(40))
                    edges = bar(isShown)
                    if (!jumpsFirst) state.requestScrollTo(line(40))
                }
                state.assertRead(40, if (isShown) 90f else 0f)
                state.origin
            }
            assertEquals(origins[0], origins[1])
        }
    }

    @Test
    fun theLineBelowABarStaysThereOnAnotherScreen() {
        edges = bar(isShown = true)
        val state = showReady(newState(line(40)))
        change { edges = bar(isShown = false) }
        change { size = DpSize(400.dp, 600.dp) }
        state.assertRead(40, 90f)
        change { style = style.copy(fontSize = 30.sp) }
        state.assertRead(40, 90f)
    }

    @Test
    fun theEndIsOpenedBelowABarThatIsHidden() {
        endContent = { Box(Modifier.fillMaxWidth().height(780.dp).testTag("end")) }
        edges = bar(isShown = false)
        val state = showReady()
        change { state.requestScrollToEnd() }
        assertEquals(90f, state.endTop, 1f)
        for (isShown in listOf(true, false)) {
            change { edges = bar(isShown) }
            assertEquals(90f, state.endTop, 1f)
        }
    }

    @Test
    fun edgesWithTheSameValuesAreEqual() {
        assertEquals(bar(isShown = true), bar(isShown = true))
        assertEquals(bar(isShown = true).hashCode(), bar(isShown = true).hashCode())
        assertTrue(bar(isShown = true) != bar(isShown = false))
        assertTrue(bar(isShown = true) != bar(isShown = true, height = 91))
        assertTrue(ObscuredEdges(foot = 1.dp) != ObscuredEdges.None)
    }

    @Test
    fun aFlingAndAScreenFollowTheBarsAtRest() {
        document = lines(3_000)
        val state = showReady(newState(line(1_000)))
        for (isShown in listOf(true, false)) {
            change { edges = ObscuredEdges(EdgeBar(90.dp, isShown), EdgeBar(120.dp, isShown), foot = 40.dp) }
            val top = if (isShown) 90f else 0f
            val bottom = if (isShown) 680f else 760f
            for (distance in listOf(211f, -170f)) {
                fling(distance)
                state.assertRead(state.position.block, top)
            }
            val lines = checkNotNull(state.layout).lines
            val last = lines.indexOfLast { it.rect.bottom + state.origin.y <= bottom + 0.5f }
            change { scope.launch { state.moveForward() } }
            state.assertRead(last + 1, top)
        }
    }

    private fun DocumentReaderState.firstLine() = rects(checkNotNull(layout).run { rangeOf(0..0)!! }).single().top

    @Test
    fun theBeginningIsOpenedBelowABarThatIsShown() {
        edges = bar(isShown = true, height = 0)
        val state = showReady()
        assertEquals(frames.last().top, state.firstLine(), 0.5f)
        // The app knows the height of its bar only after the first frame. The place of the policy is below a low bar.
        change { edges = bar(isShown = true, height = 20) }
        assertEquals(frames.last().top, state.firstLine(), 0.5f)
        change { edges = bar(isShown = true) }
        state.assertRead(0, 90f)
        assertEquals(0, state.progress?.percent)
        assertEquals(0, state.progress?.stop)
        change { edges = bar(isShown = false) }
        state.assertRead(0, 90f)
        change { state.requestScrollTo(line(40)) }
        change { state.requestScrollTo(TextPosition.Start) }
        assertEquals(frames.last().top, state.firstLine(), 0.5f)
        change { state.requestScrollTo(line(40)) }
        change {
            edges = bar(isShown = true)
            state.requestScrollTo(TextPosition.Start)
        }
        state.assertRead(0, 90f)
        assertTrue(stops.all { it.cause != MoveCause.User })
    }

    @Test
    fun aRestoredBeginningIsBelowABarThatIsShown() {
        val tester = StateRestorationTester(composeRule)
        lateinit var state: DocumentReaderState
        edges = bar(isShown = false)
        tester.setContent {
            state = rememberDocumentReaderState("text")
            Reader(state)
        }
        composeRule.waitForIdle()
        assertEquals(frames.last().top, state.firstLine(), 0.5f)
        edges = bar(isShown = true)
        composeRule.waitForIdle()
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        state.assertRead(0, 90f)
    }

    @Test
    fun aPolicyCanPutTheFirstLineBehindTheInsetsWithoutABar() {
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.scrollFrame(space: ReaderSpace) = ScrollFrame(10, top = 10f)
            }
        contentInsets = WindowInsets(top = 40)
        val state = showReady()
        assertEquals(10f, state.firstLine(), 0.5f)
        drag(-100f)
        state.assertRead(0, 40f)
        change { state.requestScrollTo(TextPosition.Start) }
        assertEquals(10f, state.firstLine(), 0.5f)
        change { edges = bar(isShown = true, height = 60) }
        change { state.requestScrollTo(TextPosition.Start) }
        state.assertRead(0, 60f)
    }

    @Test
    fun theUserScrollsTheFirstLineBelowABarInAnyState() {
        edges = bar(isShown = false)
        val state = showReady()
        val beginning = state.origin
        for (isShown in listOf(true, false)) {
            change { edges = bar(isShown) }
            assertEquals(beginning, state.origin)
            drag(-500f)
            state.assertRead(0, 90f)
            assertStop(TextPosition.Start, MoveCause.User)
            assertEquals(0, state.progress?.percent)
            assertEquals(0, state.progress?.stop)
            assertFalse(state.isAtEnd)
            val below = state.origin
            change { edges = bar(!isShown) }
            assertEquals(below, state.origin)
            change { style = style.copy(fontSize = 30.sp) }
            state.assertRead(0, 90f)
            change { style = style.copy(fontSize = 20.sp) }
            assertEquals(below, state.origin)
            change { state.requestScrollTo(line(40)) }
            change {
                edges = bar(isShown = false)
                state.requestScrollTo(TextPosition.Start)
            }
            assertEquals(beginning, state.origin)
        }
        // No bar leaves nothing to scroll to.
        change { edges = ObscuredEdges.None }
        stops.clear()
        drag(-500f)
        assertEquals(beginning, state.origin)
        assertEquals(0, stops.size)
    }

    @Test
    fun keysReachTheFirstLineBelowABar() {
        edges = bar(isShown = false)
        val state = showReady()
        val beginning = state.origin
        press(Key.PageUp)
        assertEquals(beginning, state.origin)
        change { edges = bar(isShown = true) }
        press(Key.PageUp)
        state.assertRead(0, 90f)
    }

    @Test
    fun aShortTextBelowABarIsRead() {
        document = lines(3)
        hasEnd = false
        edges = bar(isShown = true)
        val state = showReady()
        state.assertRead(0, 90f)
        assertEquals(100, state.progress?.percent)
        assertEquals(1, state.progress?.stopCount)
        assertTrue(checkNotNull(state.settled).isTextEndShown)
        drag(300f)
        assertEquals(frames.last().top, state.firstLine(), 0.5f)
        drag(-300f)
        state.assertRead(0, 90f)
        assertEquals(100, state.progress?.percent)
        assertFalse(state.isAtEnd)
    }

    @Test
    fun aJumpOnAnotherScreenIsBelowItsInsets() {
        edges = bar(isShown = false)
        contentInsets = WindowInsets(top = 20)
        val state = showReady(newState(line(40)))
        change { edges = bar(isShown = true) }
        state.assertRead(40, 20f)
        change {
            size = DpSize(400.dp, 600.dp)
            contentInsets = WindowInsets(top = 50)
        }
        state.assertRead(40, 50f)
    }

    @Test
    fun theEndStaysWhenItGrowsWithTheRoomForABar() {
        val seen = mutableListOf<Float>()
        var height by mutableStateOf(780.dp)
        endContent = {
            seen += coveredTop.value
            Box(Modifier.fillMaxWidth().height(height + coveredTop).testTag("end"))
        }
        val state = showReady()
        for ((content, place) in listOf(780 to 20f, 100 to 399f, 900 to 0f)) {
            height = content.dp
            change {
                edges = bar(isShown = false, height = 0)
                state.requestScrollToEnd()
            }
            assertEquals(place, state.endTop, 1f)
            change { edges = bar(isShown = true, height = 0) }
            change { edges = bar(isShown = true) }
            assertEquals(place, state.endTop, 1f)
            assertEquals(maxOf(90 - place, 0f), seen.last(), 1f)
            change { style = style.copy(fontSize = 30.sp) }
            assertEquals(place, state.endTop, 1f)
            change { style = style.copy(fontSize = 20.sp) }
            for (height in listOf(600, 1_000, 800)) {
                change { size = DpSize(400.dp, height.dp) }
                assertTrue("$content $height", state.endTop + seen.last() >= 89)
                if (content < 900) assertEquals(maxOf(90 - state.endTop, 0f), seen.last(), 1f)
            }
        }
    }

    @Test
    fun theEndGetsRoomForABarWhoseHeightIsKnownLater() {
        val seen = mutableListOf<Float>()
        endContent = {
            seen += coveredTop.value
            Box(Modifier.fillMaxWidth().height(780.dp).testTag("end"))
        }
        edges = bar(isShown = false, height = 0)
        val state = showReady()
        change { state.requestScrollToEnd() }
        assertEquals(20f, state.endTop, 1f)
        change { edges = bar(isShown = true, height = 0) }
        change { edges = bar(isShown = true) }
        assertEquals(20f, state.endTop, 1f)
        assertEquals(70f, seen.last(), 1f)
        seen.clear()
        drag(-100f)
        assertEquals(120f, state.endTop, 1f)
        drag(60f)
        assertEquals(emptyList<Float>(), seen.filter { abs(it - 70f) > 1f })
        change { edges = bar(isShown = false) }
        assertEquals(0f, seen.last(), 0f)
        change { edges = bar(isShown = true) }
        assertEquals(70f, seen.last(), 1f)
        // Once the end was away, a scroll brings it, or a jump opens it below the bar.
        drag(-900f)
        assertFalse(state.isEndVisible)
        drag(700f)
        assertEquals(0f, seen.last(), 0f)
        change { state.requestScrollToEnd() }
        assertEquals(90f, state.endTop, 1f)
        assertEquals(0f, seen.last(), 0f)
    }

    /** Turns the reader, and shows [text] with [edges]. */
    private fun showTurned(isWide: Boolean, text: Document, edges: ObscuredEdges) = change {
        size = if (isWide) DpSize(800.dp, 400.dp) else DpSize(400.dp, 800.dp)
        document = text
        this.edges = edges
    }

    /** What a scroll moves back or forward: a finger, a key, and a screen reader. */
    private fun moves(forward: Boolean): Map<String, () -> Unit> {
        val sign = if (forward) 1 else -1
        return mapOf(
            "drag" to { drag(sign * 60f) },
            "fling" to { fling(sign * 200f) },
            "page" to { press(if (forward) Key.PageDown else Key.PageUp) },
            "arrow" to { press(if (forward) Key.DirectionDown else Key.DirectionUp) },
            "function" to { change { scope.launch { if (forward) state.moveForward() else state.moveBackward() } } },
            "screen reader" to { scrollByScreenReader(sign * size.height.value) },
            "step of a screen reader" to { scrollByScreenReader(sign * 20f) }
        )
    }

    private lateinit var state: DocumentReaderState

    private val scrolledPart
        get() = composeRule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange))
            .fetchSemanticsNode().config

    private fun scrollByScreenReader(distance: Float): Boolean {
        val scroll = checkNotNull(scrolledPart[SemanticsActions.ScrollBy].action)
        return composeRule.runOnIdle { scroll(0f, distance) }.also { composeRule.waitForIdle() }
    }

    @Test
    fun emptyLinesAtTheEndAreNoPartOfTheText() {
        state = showReady()
        val text = List(60) { "あいう" }.joinToString("\n")
        for (isWide in listOf(false, true)) {
            for (hasEnd in listOf(true, false)) {
                for (edges in listOf(ObscuredEdges.None, bar(isShown = true), bar(isShown = false))) {
                    val seen = listOf("", "\n\n　\n \u200B\n").map { empty ->
                        this.hasEnd = hasEnd
                        showTurned(isWide, Document.fromPlainText(text + empty), edges)
                        // The last line feed starts no paragraph.
                        val lines = 60 + if (empty.isEmpty()) 0 else 3
                        assertEquals(lines, checkNotNull(state.layout).lines.size)
                        change { state.requestScrollTo(document.end) }
                        val jump = Triple(state.origin, state.progress?.percent, stops.last().isTextEndShown)
                        assertEquals(100, state.progress?.percent)
                        change { state.requestScrollTo(TextPosition.Start) }
                        while (state.progress?.percent != 100) drag(100f)
                        val drag = Triple(state.origin, stops.last().isTextEndShown, state.progress?.stopCount)
                        val bottom = checkNotNull(state.layout).lines[59].rect.bottom + state.origin.y
                        assertTrue("$bottom", bottom in size.height.value - 100..size.height.value)
                        drag(3_000f)
                        change { state.requestScrollToEnd() }
                        listOf(jump, drag, state.origin, if (hasEnd) state.endTop else 0f)
                    }
                    assertEquals("$isWide $hasEnd $edges", seen[0], seen[1])
                }
            }
        }
    }

    @Test
    fun whatIsVisibleInTheLastLineIsAPartOfTheText() {
        state = showReady()
        val texts =
            mapOf(
                "underline" to buildDocument {
                    paragraph("あ")
                    paragraph { decorated(underline = Underline.Solid) { text("　　") } }
                },
                "ruby" to buildDocument {
                    paragraph("あ")
                    paragraph { ruby("　　", "るび") }
                },
                "mark" to buildDocument {
                    val note = note("")
                    paragraph("あ")
                    paragraph { noteMark("※", note) }
                },
                "image" to buildDocument {
                    paragraph("あ")
                    image("map", 100f, 100f)
                },
                "nothing" to Document.fromPlainText("　\n　")
            )
        for ((name, text) in texts) {
            showTurned(isWide = false, text, ObscuredEdges.None)
            change { state.requestScrollTo(TextPosition.Start) }
            val lines = checkNotNull(state.layout).lines.filter { it.note == null }
            assertEquals(name, 2, lines.size)
            assertEquals(name, ceil(lines.last().rect.bottom + state.origin.y), state.endTop, 1f)
        }
    }

    @Test
    fun theUserGoesBackFromTheEndOfATextThatFitsTheScreen() {
        endContent = { Box(Modifier.fillMaxWidth().height(100.dp).testTag("end")) }
        state = showReady()
        for (isWide in listOf(false, true)) {
            for (edges in listOf(ObscuredEdges.None, bar(isShown = true), bar(isShown = false))) {
                for ((name, back) in moves(forward = false)) {
                    val label = "$isWide $edges $name"
                    showTurned(isWide, lines(2), edges)
                    change { state.requestScrollTo(TextPosition.Start) }
                    change { state.requestScrollToEnd() }
                    assertTrue(state.isAtEnd)
                    val length = scrolledPart[SemanticsProperties.VerticalScrollAxisRange]
                    assertTrue(label, length.value() > 0 && length.value() <= length.maxValue())
                    stops.clear()
                    back()
                    assertFalse(label, state.isAtEnd)
                    assertStop(TextPosition.Start, MoveCause.User)
                    assertEquals(1, stops.size)
                    assertTrue(state.isTextEndShownAtRest())
                    val place = state.origin
                    if (name != "screen reader" && name != "step of a screen reader") continue
                    while (scrollByScreenReader(-size.height.value)) assertTrue(state.origin.y >= place.y)
                    assertEquals(0f, scrolledPart[SemanticsProperties.VerticalScrollAxisRange].value(), 0f)
                }
            }
        }
    }

    private fun DocumentReaderState.isTextEndShownAtRest() = checkNotNull(settled).isTextEndShown

    @Test
    fun theContentAfterTheTextIsNeverHiddenByABar() {
        var height by mutableStateOf(0.dp)
        var hasRoom by mutableStateOf(false)
        var covered = 0f
        val seen = mutableListOf<Float>()
        endContent = {
            seen += coveredTop.value
            covered = coveredTop.value
            Box(Modifier.fillMaxWidth().height(if (hasRoom) height + coveredTop else height).testTag("end"))
        }
        state = showReady()
        val arrivals =
            mapOf("jump" to { change { state.requestScrollToEnd() } }) +
                (moves(forward = true) - listOf("drag", "arrow", "step of a screen reader"))
        val hidden = bar(isShown = false)
        val bars =
            listOf(
                listOf(ObscuredEdges.None),
                listOf(bar(isShown = true)),
                listOf(hidden),
                listOf(hidden, bar(isShown = true)),
                listOf(bar(isShown = true, height = 0), bar(isShown = true)),
                listOf(bar(isShown = false, height = 0), bar(isShown = true))
            )
        for (count in listOf(2, 100)) {
            for (content in listOf(100, 730, 800)) {
                for (states in bars) {
                    for (room in listOf(false, true)) {
                        val places = arrivals.mapNotNull { (name, arrive) ->
                            change {
                                hasRoom = room
                                height = content.dp
                                document = lines(count)
                                edges = states.first()
                                state.requestScrollTo(TextPosition.Start)
                            }
                            val start = state.layoutOrigin
                            do {
                                val before = state.layoutOrigin
                                arrive()
                            } while (state.layoutOrigin != before)
                            // A text that fits the screen has only the end of a jump.
                            if (name != "jump" && state.layoutOrigin == start) return@mapNotNull null
                            val place = state.endTop
                            seen.clear()
                            for (next in states.drop(1)) change { edges = next }
                            val label = "$name $count $content $states $room"
                            assertEquals(label, place, state.endTop, 0f)
                            assertTrue("$label $seen", seen.distinct().size <= 2)
                            val barHeight = states.last().top.restingHeight.value
                            assertTrue("$label $place $covered", place + covered >= barHeight)
                            // No room is left where nothing is hidden.
                            assertTrue("$label $place $covered", covered == 0f || place + covered <= barHeight)
                            val result = place to covered
                            change { edges = ObscuredEdges.None }
                            assertEquals("$label without a bar", place, state.endTop, 0f)
                            result
                        }
                        assertEquals("$count $content $states $room", 1, places.distinct().size)
                    }
                }
            }
        }
    }
}
