package me.yu7400ki.koton.compose

import android.graphics.fonts.Font
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSet
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.LineAdjustment
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests how the status and the layout of a reader follow the conditions. */
class DocumentReaderStateTest : ReaderTest() {
    private val middle = TextPosition(12, 50)
    private val failure = KotonException(KotonException.Reason.FontNotFound)
    private val blank = buildDocument { pageBreak() }

    private fun images(width: Float?): Document = buildDocument {
        repeat(30) { paragraph("あ".repeat(100)) }
        image("map", width, width)
    }

    private fun assertPlace(state: DocumentReaderState, position: TextPosition, isAtEnd: Boolean = false) {
        assertEquals(position, state.position)
        assertEquals(isAtEnd, state.isAtEnd)
    }

    private fun assertPageOfPositionIsShown(state: DocumentReaderState) {
        composeRule.onNodeWithTag("page ${state.pageOfPosition()}").assertIsDisplayed()
    }

    @Test
    fun aReaderLoadsAtItsInitialPlaceAndIsThenReady() {
        typesetter.waits = true
        val state = show(newState(middle))
        assertEquals(ReaderStatus.Loading, state.status)
        assertNull(state.layout)
        assertNull(state.progress)
        assertNull(state.settled)
        assertPlace(state, middle)

        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        assertPlace(state, middle)
        assertTrue(state.pageOfPosition() > 0)
        assertPageOfPositionIsShown(state)
    }

    @Test
    fun waitsForTheScreenBeforeTheFirstLayout() {
        size = DpSize(0.dp, 0.dp)
        val state = show()
        assertEquals(0, typesetter.requests.size)
        assertEquals(ReaderStatus.Loading, state.status)

        change { size = DpSize(400.dp, 800.dp) }
        assertEquals(1, typesetter.requests.size)
        assertEquals(ReaderStatus.Ready, state.status)
    }

    @Test
    fun aDocumentWithNothingToDrawIsBlank() {
        document = blank
        val state = show()
        assertEquals(ReaderStatus.Blank, state.status)
        assertPlace(state, TextPosition.Start)
        assertEquals(1, state.progress?.stopCount)

        change { state.requestScrollToEnd() }
        assertPlace(state, TextPosition.Start, isAtEnd = true)
        composeRule.onNodeWithTag("end").assertIsDisplayed()
    }

    @Test
    fun aDocumentWithoutBlocksIsBlank() {
        document = Document.fromPlainText("")
        val state = show()
        assertEquals(ReaderStatus.Blank, state.status)
        assertPlace(state, TextPosition.Start)
    }

    @Test
    fun aLayoutThatFailsIsReportedInEveryStatus() {
        typesetter.waits = true
        val state = show(newState(middle))
        typesetter.finish(failure)
        assertEquals(ReaderStatus.Failed, state.status)
        assertSame(failure, state.failure)
        assertNull(state.layout)
        assertPlace(state, middle)

        change { state.retry() }
        assertEquals(ReaderStatus.Loading, state.status)
        assertNull(state.failure)
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)

        change { style = style.copy(fontSize = 24.sp) }
        typesetter.finish(failure)
        assertEquals(ReaderStatus.Failed, state.status)
        assertNull(state.layout)
        assertPlace(state, middle)

        change { document = blank }
        typesetter.finish()
        assertEquals(ReaderStatus.Blank, state.status)
        change { style = style.copy(fontSize = 20.sp) }
        typesetter.finish(failure)
        assertEquals(ReaderStatus.Failed, state.status)
    }

    @Test
    fun aRequestBeforeTheTextIsReadyWaitsForTheLayout() {
        typesetter.waits = true
        val state = show()
        change { state.requestScrollTo(middle) }
        assertEquals(ReaderStatus.Loading, state.status)
        assertPlace(state, middle)
        change { state.requestScrollToStop(1) }
        assertPlace(state, middle)

        typesetter.finish()
        assertPlace(state, middle)
        assertPageOfPositionIsShown(state)
        assertEquals(1, stops.size)
        assertStop(middle, MoveCause.Jump)
    }

    @Test
    fun aRequestAfterAFailureWaitsForTheLayout() {
        typesetter.waits = true
        val state = show(newState(middle))
        typesetter.finish(failure)
        change { state.requestScrollToEnd() }
        assertEquals(ReaderStatus.Failed, state.status)
        assertPlace(state, middle, isAtEnd = true)

        change { state.retry() }
        typesetter.finish()
        assertPlace(state, middle, isAtEnd = true)
        composeRule.onNodeWithTag("end").assertIsDisplayed()
    }

    @Test
    fun aRequestIsShownAtOnceWhenTheTextIsReady() {
        val state = showReady()
        change { state.requestScrollTo(middle) }
        assertPlace(state, middle)
        assertPageOfPositionIsShown(state)
        assertEquals(ReaderStatus.Ready, state.status)

        change { state.requestScrollToEnd() }
        assertPlace(state, middle, isAtEnd = true)
        composeRule.onNodeWithTag("end").assertIsDisplayed()
        assertEquals(0, typesetter.requests.size)
    }

    @Test
    fun keepsTheTextAndThePositionWhileItIsLaidOutAgain() {
        val changes =
            listOf(
                { font = TestFont("no-vertical-forms.ttf") },
                { style = style.copy(fontSize = 14.sp) },
                { size = DpSize(300.dp, 800.dp) },
                { density = Density(1f, fontScale = 1.3f) }
            )
        val state = showReady(newState(middle))
        typesetter.waits = true
        for (change in changes) {
            val before = state.layout
            change(change)
            assertSame(before, state.layout)
            assertEquals(ReaderStatus.Ready, state.status)
            assertPlace(state, middle)

            typesetter.finish()
            assertNotSame(before, state.layout)
            assertEquals(ReaderStatus.Ready, state.status)
            assertPlace(state, middle)
            assertPageOfPositionIsShown(state)
        }
        assertEquals(changes.size, typesetter.requests.size)
    }

    @Test
    fun aBlankTextBecomesReadyWhenAnotherLayoutHasSomethingToDraw() {
        // Only the other font has a glyph for the tab.
        document = Document.fromPlainText("\t")
        val state = show()
        assertEquals(ReaderStatus.Blank, state.status)
        val before = state.layout

        typesetter.waits = true
        change { font = TestFont("visible-controls.ttf") }
        assertSame(before, state.layout)
        assertEquals(ReaderStatus.Blank, state.status)
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        assertPlace(state, TextPosition.Start)
        assertPageOfPositionIsShown(state)

        change { font = TestFont() }
        assertEquals(ReaderStatus.Ready, state.status)
        typesetter.finish()
        assertEquals(ReaderStatus.Blank, state.status)
    }

    @Test
    fun anotherDocumentTakesThePlaceOfABlankOne() {
        document = blank
        val state = show()
        typesetter.waits = true
        change { document = document() }
        assertEquals(ReaderStatus.Loading, state.status)
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        assertPageOfPositionIsShown(state)
    }

    @Test
    fun returnsToThePageAfterTheWritingDirectionChangedTwice() {
        val state = showReady()
        change { state.requestScrollToStop(3) }
        val position = state.position
        val pageCount = state.layout?.pageCount
        for (mode in listOf(ReaderMode.HorizontalPages, ReaderMode.VerticalPages)) {
            change { style = style.copy(mode = mode) }
            assertPlace(state, position)
            assertPageOfPositionIsShown(state)
        }
        assertEquals(pageCount, state.layout?.pageCount)
        assertEquals(3, state.progress?.stop)
    }

    @Test
    fun keepsTheEndPageWhenTheWritingDirectionChanges() {
        val state = showReady(newState(middle))
        change { state.requestScrollToEnd() }
        for (mode in listOf(ReaderMode.HorizontalPages, ReaderMode.VerticalPages)) {
            change { style = style.copy(mode = mode) }
            assertPlace(state, middle, isAtEnd = true)
            composeRule.onNodeWithTag("end").assertIsDisplayed()
        }
    }

    @Test
    fun keepsTheCharacterWhenHorizontalTextFitsTheScreen() {
        val state = showReady()
        change { state.requestScrollToStop(3) }
        val position = state.position
        change { style = style.copy(mode = ReaderMode.HorizontalScroll) }
        assertPlace(state, position)
        assertEquals(ReaderStatus.Ready, state.status)
        change { style = style.copy(mode = ReaderMode.VerticalPages) }
        assertPlace(state, position)
        assertEquals(3, state.progress?.stop)
    }

    @Test
    fun keepsTheTextWhenOnlyTheSizeOfAnImageIsAnotherOne() {
        document = images(null)
        val state = showReady(newState(middle))
        typesetter.waits = true
        val before = state.layout
        change { document = images(300f) }
        assertSame(before, state.layout)
        assertEquals(ReaderStatus.Ready, state.status)
        assertPageOfPositionIsShown(state)

        typesetter.finish()
        assertSame(document, state.layout?.document)
        assertPlace(state, middle)
        assertStop(middle, MoveCause.Relayout)
    }

    @Test
    fun anotherDocumentStartsOverAtTheNearestPlaceOfIt() {
        val state = showReady(newState(middle))
        typesetter.waits = true
        change { document = document("い", paragraphs = 5) }
        assertEquals(ReaderStatus.Loading, state.status)
        assertNull(state.layout)
        assertPlace(state, document.end)

        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        assertPlace(state, document.end)
        assertPageOfPositionIsShown(state)
    }

    @Test
    fun aTurnEndsBeforeAnotherDocumentTakesThePlace() {
        val state = showReady()
        val target = state.startOf(1)
        withPausedClock {
            composeRule.runOnUiThread { scope.launch { state.moveForward() } }
            composeRule.mainClock.advanceTimeByFrame()
            composeRule.runOnUiThread { document = document("い") }
        }
        assertEquals(listOf(MoveCause.User, MoveCause.Relayout), stops.map { it.cause })
        assertEquals(target, stops.first().position)
        assertPlace(state, target)
        assertPageOfPositionIsShown(state)
    }

    @Test
    fun anotherDocumentEndsAFailure() {
        typesetter.failure = failure
        val state = show(newState(middle))
        assertEquals(ReaderStatus.Failed, state.status)
        typesetter.failure = null
        typesetter.waits = true
        change { document = document("い") }
        assertEquals(ReaderStatus.Loading, state.status)
        assertPlace(state, middle)
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
    }

    @Test
    fun anotherDocumentIsNeverShownWithThePagesOfTheOneBefore() {
        val state = showReady(newState(middle))
        val first = document
        val second = document("い", paragraphs = 40)
        change { state.requestScrollTo(TextPosition(29, 0)) }
        drawn.clear()
        change {
            document = second
            state.requestScrollTo(TextPosition(3, 0))
        }

        // The state took the request over for the first document, which then left the screen.
        assertTrue(drawn.none { (document, _) -> document === first })
        assertTrue(drawn.isNotEmpty())
        assertPlace(state, TextPosition(3, 0))
        assertPageOfPositionIsShown(state)
    }

    @Test
    fun anyChangeOfTheSettingsLaysAFailedTextOutAgain() {
        typesetter.failure = failure
        val state = show(newState(middle))
        assertEquals(ReaderStatus.Failed, state.status)
        assertEquals(1, typesetter.requests.size)

        typesetter.failure = null
        typesetter.waits = true
        change { style = style.copy(fontSize = 14.sp) }
        assertEquals(ReaderStatus.Loading, state.status)
        assertNull(state.failure)
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        assertPlace(state, middle)
    }

    @Test
    fun aRetryLoadsTheFontAgain() {
        val font = TestFont("absent.ttf")
        this.font = font
        val state = show()
        assertEquals(ReaderStatus.Failed, state.status)
        assertEquals(KotonException.Reason.FontNotFound, state.failure?.reason)
        assertEquals(1, font.openCount)

        change { state.retry() }
        assertEquals(ReaderStatus.Failed, state.status)
        assertEquals(2, font.openCount)
    }

    @Test
    fun aPlaceThatTheDocumentLacksBecomesTheNearestOneOnceTheTextIsShown() {
        document = buildDocument {
            paragraph("ab")
            paragraph("a\uD842\uDFB7b")
            image("map", 10f, 10f)
        }
        val places =
            listOf(
                TextPosition(0, 9) to TextPosition(0, 2),
                TextPosition(0, -1) to TextPosition(0, 0),
                TextPosition(1, 2) to TextPosition(1, 1),
                TextPosition(2, 5) to TextPosition(2, 0),
                TextPosition(9, 0) to document.end,
                TextPosition(-1, 0) to document.end
            )
        typesetter.waits = true
        var state by mutableStateOf(newState(places.first().first))
        composeRule.setContent { key(state) { Reader(state) } }
        for ((asked, nearest) in places) {
            // A state that is restored has the place that was saved, which can be of a longer document.
            change { state = newState(asked) }
            assertPlace(state, asked)
            typesetter.finish()
            assertPlace(state, nearest)
            assertStop(nearest, MoveCause.Restore)

            change { state.requestScrollTo(TextPosition.Start) }
            change { state.requestScrollTo(asked) }
            assertPlace(state, nearest)
            assertEquals(nearest, state.settled?.position)
        }

        typesetter.waits = false
        change {
            document = Document.fromPlainText("")
            state = newState(middle)
        }
        assertEquals(ReaderStatus.Blank, state.status)
        assertPlace(state, middle)

        isSubstituted = true
        change { state = newState(middle) }
        assertEquals(ReaderStatus.Substituted, state.status)
        assertPlace(state, middle)
    }

    @Test
    fun aRestoredStateKeepsItsPlaceAndAnotherKeyStartsOver() {
        val tester = StateRestorationTester(composeRule)
        var key by mutableStateOf("first")
        lateinit var state: DocumentReaderState
        tester.setContent {
            state = rememberDocumentReaderState(key, initialPosition = TextPosition(1, 0))
            key(state) { Reader(state) }
        }
        change { state.requestScrollTo(middle) }
        change { state.requestScrollToEnd() }
        val saved = state
        stops.clear()
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertNotSame(saved, state)
        assertPlace(state, middle, isAtEnd = true)
        assertStop(middle, MoveCause.Restore, isAtEnd = true)

        typesetter.waits = true
        change { key = "second" }
        assertEquals("second", state.key)
        assertEquals(ReaderStatus.Loading, state.status)
        assertPlace(state, TextPosition(1, 0))
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        assertStop(TextPosition(1, 0), MoveCause.Restore)
    }

    @Test
    fun aSubstitutedTextFollowsItsDocumentAndNeedsNoLayout() {
        isSubstituted = true
        var key by mutableStateOf("first")
        lateinit var state: DocumentReaderState
        composeRule.setContent {
            state = rememberDocumentReaderState(key, initialPosition = middle)
            key(state) { Reader(state) }
        }
        composeRule.waitForIdle()
        assertEquals(ReaderStatus.Substituted, state.status)
        assertNull(state.layout)
        assertPlace(state, middle)

        change { state.requestScrollTo(TextPosition(20, 0)) }
        assertPlace(state, TextPosition(20, 0))
        assertEquals(ReaderStatus.Substituted, state.status)

        change { style = style.copy(fontSize = 30.sp) }
        assertPlace(state, TextPosition(20, 0))
        change { document = document("い", paragraphs = 5) }
        assertEquals(ReaderStatus.Substituted, state.status)
        assertPlace(state, document.end)
        assertNotNull(state.textOf(document))

        change { key = "second" }
        assertEquals(ReaderStatus.Substituted, state.status)
        assertPlace(state, document.end)
        assertEquals(0, typesetter.requests.size)
    }

    @Test
    fun eachValueOfTheStyleLaysTheTextOutOnceAndKeepsThePosition() {
        val changes =
            listOf<(ReaderStyle) -> ReaderStyle>(
                { it.copy(mode = ReaderMode.HorizontalPages) },
                { it.copy(fontSize = 24.sp) },
                { it.copy(lineHeightRatio = 2f) },
                { it.copy(hangingPunctuation = false) },
                { it.copy(lineAdjustment = LineAdjustment.ShrinkFirst) },
                { it.copy(alignment = TextAlignment.Start) }
            )
        val state = showReady(newState(middle))
        for (change in changes) {
            typesetter.requests.clear()
            stops.clear()
            change { style = change(style) }
            assertEquals(1, typesetter.requests.size)
            val options = typesetter.requests.single().options
            assertEquals(style.alignment, options.alignment)
            assertEquals(style.lineAdjustment, options.lineAdjustment)
            assertEquals(style.hangingPunctuation, options.hangingPunctuation)
            assertPlace(state, middle)
            assertPageOfPositionIsShown(state)
            assertEquals(1, stops.size)
            assertStop(middle, MoveCause.Relayout)
        }
    }

    @Test
    fun aLayoutWithAnotherChoiceForTheEndsOfTheLinesIsNotShown() {
        val changes =
            listOf<(ReaderStyle) -> ReaderStyle>(
                { it.copy(hangingPunctuation = false) },
                { it.copy(lineAdjustment = LineAdjustment.ShrinkFirst) },
                { it.copy(alignment = TextAlignment.Start) }
            )
        val state = showReady(newState(middle))
        typesetter.waits = true
        for (change in changes) {
            val before = state.layout
            change { style = style.copy(fontSize = 24.sp) }
            change { style = change(style) }
            typesetter.finish()
            assertSame(before, state.layout)
            typesetter.finish()
            assertNotSame(before, state.layout)
            assertFalse(typesetter.isRunning)
            assertPlace(state, middle)

            change { style = style.copy(fontSize = 20.sp) }
            typesetter.finish()
        }
    }

    @Test
    fun aPolicyThatIsMadeAtEveryCallDoesNotLayTheTextOutAgain() {
        class Policy(val offset: Float = 0f) : ReaderFramePolicy by ReaderFramePolicy.Default {
            override fun Density.pageFrame(space: ReaderSpace): PageFrame {
                val frame = with(ReaderFramePolicy.Default) { pageFrame(space) }
                return PageFrame(frame.characters, frame.lines, frame.left + offset, frame.top + offset)
            }
        }
        val state = showReady(newState(middle))
        val layout = state.layout
        val hit = state.startRect()
        repeat(3) { change { framePolicy = Policy() } }
        assertEquals(hit, state.startRect())

        change { framePolicy = Policy(offset = 5f) }
        assertSame(layout, state.layout)
        assertEquals(hit.translate(5f, 5f), state.startRect())
        assertEquals(0, typesetter.requests.size)
        assertEquals(0, stops.size)
    }

    private fun DocumentReaderState.startRect() =
        rects(PositionRange(position, TextPosition(position.block, position.offset + 1))).single()

    @Test
    fun insetsThatLeaveTheNumberOfLinesDoNotLayTheTextOutAgain() {
        val state = showReady(newState(middle))
        val rect = state.startRect()
        change { contentInsets = WindowInsets(0, 3, 0, 0) }
        assertEquals(0, typesetter.requests.size)
        assertEquals(rect.translate(0f, 3f), state.startRect())

        change { contentInsets = WindowInsets(0, 60, 0, 0) }
        assertEquals(1, typesetter.requests.size)
        assertPlace(state, middle)
    }

    @Test
    fun horizontalTextIsLaidOutAgainOnlyForAnotherWidth() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        showReady()
        change { size = DpSize(400.dp, 600.dp) }
        assertEquals(0, typesetter.requests.size)
        change { size = DpSize(300.dp, 600.dp) }
        assertEquals(1, typesetter.requests.size)
    }

    @Test
    fun verticalTextIsLaidOutForTheHeightThatChangedWhileItWasHorizontal() {
        val state = showReady()
        val before = checkNotNull(state.layout).frame
        change { style = style.copy(mode = ReaderMode.HorizontalScroll) }
        change { size = DpSize(400.dp, 600.dp) }
        change { style = style.copy(mode = ReaderMode.VerticalPages) }
        assertTrue(checkNotNull(state.layout).frame != before)
        assertEquals(2, typesetter.requests.size)
    }

    @Test
    fun pagesTurnAfterTheSizeChangedDuringASwipe() {
        val state = showReady(newState(middle))
        for (after in listOf(DpSize(800.dp, 400.dp), DpSize(300.dp, 800.dp))) {
            composeRule.onRoot().performTouchInput {
                down(Offset(100f, 200f))
                repeat(5) { moveBy(Offset(20f, 0f)) }
            }
            change { size = after }
            composeRule.onRoot().performTouchInput { up() }
            composeRule.waitForIdle()

            val page = state.pageOfPosition()
            swipeForward()
            assertEquals(page + 1, state.pageOfPosition())
            composeRule.onRoot().performTouchInput { click(Offset(10f, 200f)) }
            composeRule.waitForIdle()
            assertEquals(page + 2, state.pageOfPosition())
            assertPageOfPositionIsShown(state)
        }
    }

    @Test
    fun showsTheFinishedSizeWhileTheLastOneIsLaidOut() {
        val state = showReady(newState(middle))
        typesetter.waits = true
        change { style = style.copy(fontSize = 14.sp) }
        change { style = style.copy(fontSize = 24.sp) }
        change { style = style.copy(fontSize = 28.sp) }
        typesetter.finish()
        assertEquals(14f, state.layout?.options?.fontSize)
        assertPlace(state, middle)
        assertPageOfPositionIsShown(state)

        typesetter.finish()
        assertEquals(28f, state.layout?.options?.fontSize)
        assertPlace(state, middle)
        assertEquals(listOf(14f, 28f), typesetter.requests.map { it.options.fontSize })
        assertFalse(typesetter.isRunning)
        assertEquals(listOf(MoveCause.Relayout, MoveCause.Relayout), stops.map { it.cause })
    }

    @Test
    fun aFinishedLayoutThatDiffersInMoreThanTheSizeIsNotShown() {
        val state = showReady()
        val shown = state.layout
        typesetter.waits = true
        change { style = ReaderStyle(ReaderMode.HorizontalPages) }
        change { style = ReaderStyle(fontSize = 14.sp) }
        typesetter.finish()
        assertSame(shown, state.layout)
        typesetter.finish()
        assertEquals(14f, state.layout?.options?.fontSize)
    }

    @Test
    fun aFinishedLayoutWithAnotherSpaceIsNotShown() {
        val state = showReady()
        val shown = state.layout
        typesetter.waits = true
        change { style = style.copy(fontSize = 14.sp) }
        change {
            style = style.copy(fontSize = 16.sp)
            size = DpSize(200.dp, 800.dp)
        }
        typesetter.finish()
        assertSame(shown, state.layout)
        typesetter.finish()
        assertEquals(16f, state.layout?.options?.fontSize)
        assertEquals(2, typesetter.requests.size)
    }

    @Test
    fun aFailureOfASizeThatIsNoLongerChosenIsNotShown() {
        val state = showReady()
        val shown = state.layout
        typesetter.waits = true
        change { style = style.copy(fontSize = 14.sp) }
        change { style = style.copy(fontSize = 24.sp) }
        typesetter.finish(failure)
        assertEquals(ReaderStatus.Ready, state.status)
        assertNull(state.failure)
        assertSame(shown, state.layout)
        typesetter.finish()
        assertEquals(24f, state.layout?.options?.fontSize)
    }

    @Test
    fun aFinishedLayoutForAnotherDensityIsNotShown() {
        val state = showReady()
        val shown = state.layout
        typesetter.waits = true
        change { style = style.copy(fontSize = 14.sp) }
        change { density = Density(2f) }
        typesetter.finish()
        assertSame(shown, state.layout)
        typesetter.finish()
        assertEquals(28f, state.layout?.options?.fontSize)
    }

    @Test
    fun keepsTheShownLayoutWhenItsSettingsComeBackBeforeAnotherLayoutEnds() {
        val state = showReady()
        val shown = state.layout
        val default = style
        typesetter.waits = true
        change { style = style.copy(fontSize = 14.sp) }
        change { style = default }
        typesetter.finish()
        assertSame(shown, state.layout)
        assertFalse(typesetter.isRunning)
        assertEquals(1, typesetter.requests.size)
        assertEquals(0, stops.size)
    }

    @Test
    fun aLayoutOfAnotherDocumentIsNotShown() {
        typesetter.waits = true
        val state = show()
        change { document = document("い") }
        typesetter.finish()
        assertEquals(ReaderStatus.Loading, state.status)
        assertNull(state.layout)
        typesetter.finish()
        assertSame(document, state.layout?.document)
    }

    @Test
    fun aTurnThatRunsWhenANewLayoutArrivesReachesItsPage() {
        val state = showReady()
        typesetter.waits = true
        change { style = style.copy(fontSize = 14.sp) }
        val target = state.startOf(1)
        withPausedClock {
            composeRule.runOnUiThread { scope.launch { state.moveForward() } }
            composeRule.mainClock.advanceTimeByFrame()
            assertTrue(state.isMoving)
            assertPlace(state, target)
            typesetter.finish()
        }
        assertPlace(state, target)
        assertEquals(listOf(MoveCause.User, MoveCause.Relayout), stops.map { it.cause })
        assertStop(target, MoveCause.Relayout)
        assertPageOfPositionIsShown(state)
    }

    @Test
    fun aReaderBesideItsStateComesToRestWithANewPolicyAtEveryCall() {
        for (substituted in listOf(false, true)) {
            for (mode in ReaderMode.entries) {
                assertComesToRest(mode, typesetter.takeUnless { substituted })
            }
        }
    }

    private var shownMode by mutableStateOf<Pair<ReaderMode, Typesetter?>?>(null)
    private var calls = 0

    private fun assertComesToRest(mode: ReaderMode, typesetter: Typesetter?) {
        val isFirst = shownMode == null
        shownMode = mode to typesetter
        if (isFirst) {
            composeRule.mainClock.autoAdvance = false
            composeRule.setContent {
                val (shown, with) = checkNotNull(shownMode)
                key(shown, with) {
                    val state = rememberDocumentReaderState("text")
                    CompositionLocalProvider(LocalTypesetter provides with) {
                        calls += 1
                        state.run { listOf(progress, position, status, layout) }
                        DocumentReader(
                            document,
                            font,
                            Modifier.requiredSize(size),
                            state,
                            style = ReaderStyle(mode = shown),
                            framePolicy = object : ReaderFramePolicy by ReaderFramePolicy.Default {}
                        )
                    }
                }
            }
        }
        composeRule.mainClock.advanceTimeBy(2_000)
        val before = calls
        assertTrue(before > 0)
        composeRule.mainClock.advanceTimeBy(1_000)
        assertEquals("$mode", before, calls)
    }

    @Test
    fun aRequestTogetherWithAnotherDocumentIsOneForThatDocument() {
        val place = TextPosition(50, 3)
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            document = document()
            val state = if (mode == ReaderMode.entries.first()) showReady() else shownState
            shownState = state

            fun assertStopsAt(position: TextPosition, cause: MoveCause) {
                assertEquals("$mode", position to cause, state.settled?.run { this.position to this.cause })
            }
            composeRule.waitForIdle()
            change {
                val end = document.end
                document = document("い", paragraphs = 80)
                state.requestScrollTo(place)
                assertStopsAt(end, MoveCause.Jump)
            }
            assertPlace(state, place)
            assertStopsAt(place, MoveCause.Jump)
            change {
                state.requestScrollTo(TextPosition(70, 1))
                document = document("う", paragraphs = 90)
                assertStopsAt(TextPosition(70, 1), MoveCause.Jump)
            }
            assertPlace(state, TextPosition(70, 1))
            assertStopsAt(TextPosition(70, 1), MoveCause.Jump)
        }
    }

    private lateinit var shownState: DocumentReaderState

    @Test
    fun aRequestForTheEndTogetherWithAnotherDocumentIsAJumpThere() {
        val state = showReady()
        change {
            state.requestScrollToEnd()
            document = document("い", paragraphs = 80)
        }
        assertPlace(state, TextPosition.Start, isAtEnd = true)
        assertStop(TextPosition.Start, MoveCause.Jump, isAtEnd = true)

        // A document that comes later without a request is no jump.
        composeRule.mainClock.advanceTimeBy(100)
        change { document = document("う", paragraphs = 80) }
        assertStop(TextPosition.Start, MoveCause.Relayout, isAtEnd = true)
    }

    @Test
    fun theRequestOfACallerThatTheRequestBeforeLetGoOnWins() {
        val place = TextPosition(50, 3)
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            style = ReaderStyle(mode = mode)
            document = document()
            val state = if (mode == ReaderMode.VerticalPages) showReady() else shownState
            shownState = state
            composeRule.waitForIdle()
            change { state.requestScrollTo(TextPosition.Start) }
            withPausedClock {
                composeRule.runOnUiThread {
                    scope.launch(Dispatchers.Main.immediate) {
                        state.moveForward()
                        state.requestScrollTo(place)
                        document = document("い", paragraphs = 80)
                    }
                }
                composeRule.mainClock.advanceTimeBy(100)
                assertTrue("$mode", state.isMoving)
                composeRule.runOnUiThread { state.requestScrollTo(middle) }
            }
            assertPlace(state, place)
        }
    }

    @Test
    fun aRequestForTheShownDocumentStaysThereInTheNextOne() {
        val state = showReady()
        change { state.requestScrollTo(TextPosition(50, 3)) }
        assertPlace(state, document.end)
        val end = document.end
        change { document = document("い", paragraphs = 80) }
        assertPlace(state, end)
    }

    @Test
    fun insetsThatAParentHasConsumedAreNoneOfTheReader() {
        contentInsets = WindowInsets(0, 60, 0, 0)
        var consumed by mutableStateOf(WindowInsets(0, 60, 0, 0))
        val state = newState(middle)
        composeRule.setContent { Box(Modifier.consumeWindowInsets(consumed)) { Reader(state) } }
        composeRule.waitForIdle()
        assertEquals(1, typesetter.requests.size)
        val top = state.origin.y
        change { consumed = WindowInsets(0, 40, 0, 0) }
        assertEquals(top + 20, state.origin.y, 0f)
    }

    @Test
    fun theEndOfOnePageWithoutAContentIsItsStart() {
        document = document(paragraphs = 1)
        hasEnd = false
        val state = showReady(newState(TextPosition(0, 50)))
        assertPlace(state, TextPosition(0, 50))
        change { state.requestScrollToEnd() }
        assertPlace(state, TextPosition.Start)
        assertStop(TextPosition.Start, MoveCause.Jump)
    }

    @Test
    fun aContentThatGoesAwayIsReportedAsAStop() {
        val state = showReady()
        for (mode in ReaderMode.entries) {
            change {
                style = ReaderStyle(mode = mode)
                hasEnd = true
            }
            change { state.requestScrollToEnd() }
            assertTrue(checkNotNull(state.settled).isAtEnd)
            stops.clear()
            change { hasEnd = false }
            assertPlace(state, state.position)
            assertStop(state.position, MoveCause.Relayout)
            assertEquals("$mode", 1, stops.size)
        }
    }

    @Test
    fun theStopOfThePositionKeepsItFromTheEnd() {
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)) {
            style = ReaderStyle(mode = mode)
            val state = if (mode == ReaderMode.VerticalPages) showReady().also { shownState = it } else shownState
            composeRule.waitForIdle()
            val place = TextPosition(29, 90)
            change { state.requestScrollTo(place) }
            change { state.requestScrollToEnd() }
            assertPlace(state, place, isAtEnd = true)
            change { state.requestScrollToStop(checkNotNull(state.progress).stop) }
            assertEquals("$mode", state.position, state.settled?.position)
            if (mode != ReaderMode.HorizontalScroll) assertPlace(state, place)
        }
    }

    @Test
    fun linesThatAreLowerThanTheirCharactersFail() {
        val state = showReady()
        for (mode in ReaderMode.entries) {
            for (ratio in listOf(0.99f, 0f, -1f, Float.NaN, Float.POSITIVE_INFINITY)) {
                change { style = ReaderStyle(mode = mode, lineHeightRatio = ratio) }
                assertEquals("$mode $ratio", ReaderStatus.Failed, state.status)
                assertEquals(KotonException.Reason.InvalidOption, state.failure?.reason)
                val message = state.failure?.message.orEmpty()
                assertTrue("$mode $message", message.startsWith("lineHeightRatio is $ratio."))
            }
            change { style = ReaderStyle(mode = mode, lineHeightRatio = 1f) }
            assertEquals("$mode", ReaderStatus.Ready, state.status)
        }
    }

    @Test
    fun aFontSizeInAnotherUnitFailsAsOneOfZero() {
        val state = showReady()
        for (size in listOf(0.sp, 1.em, TextUnit.Unspecified)) {
            change { style = ReaderStyle(fontSize = size) }
            assertEquals("$size", ReaderStatus.Failed, state.status)
            assertEquals(KotonException.Reason.InvalidOption, state.failure?.reason)
            change { style = ReaderStyle() }
            assertEquals(ReaderStatus.Ready, state.status)
        }
        isSubstituted = true
        for (size in listOf(0.sp, 1.em, TextUnit.Unspecified)) {
            change { style = ReaderStyle(fontSize = size) }
            assertEquals("$size", ReaderStatus.Substituted, state.status)
        }
    }

    @Test
    fun aStateOfAnotherKeyIsNotRestored() {
        val tester = StateRestorationTester(composeRule)
        var key = "first"
        lateinit var state: DocumentReaderState
        tester.setContent {
            state = rememberDocumentReaderState(key, initialPosition = TextPosition(1, 0))
            Reader(state)
        }
        change { state.requestScrollTo(middle) }
        key = "second"
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertEquals("second", state.key)
        assertPlace(state, TextPosition(1, 0))
    }

    @Test
    fun aFontOfASetThatMayNotBeReadIsAFailureUntilItMay() {
        var refusal: SecurityException? = SecurityException("no permission")
        val source =
            object : FontSource() {
                override fun open(): Font = refusal?.let { throw it } ?: TestFont().open()

                override fun equals(other: Any?) = other === this

                override fun hashCode() = 0
            }
        font = FontSet(TestFont(), fallbacks = listOf(source))
        val state = show()
        assertEquals(ReaderStatus.Failed, state.status)
        assertEquals(KotonException.Reason.FontNotFound, state.failure?.reason)
        assertSame(refusal, state.failure?.cause)
        refusal = null
        change { state.retry() }
        assertEquals(ReaderStatus.Ready, state.status)
        assertEquals(2, state.layout?.font?.faces?.size)
    }
}
