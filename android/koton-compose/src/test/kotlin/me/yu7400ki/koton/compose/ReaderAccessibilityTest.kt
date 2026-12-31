package me.yu7400ki.koton.compose

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasNoClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** Tests what a reader offers to screen readers. */
class ReaderAccessibilityTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private val buttons = listOf("Next page", "Show or hide the controls", "Previous page")
    private var edges by mutableStateOf(ObscuredEdges.None)
    private var hasControls by mutableStateOf(false)
    private var labels by mutableStateOf(ReaderLabels.Default)
    private var imageClicks = 0
    private var centerTaps = 0
    private var end: @Composable EndScope.() -> Unit by mutableStateOf({ BasicText("end") })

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
            labels = labels,
            onCenterTap = { centerTaps += 1 },
            image = {
                Box(Modifier.fillMaxSize()) {
                    SideEffect { shownImages += image.key }
                    var isPressed by rememberSaveable { mutableStateOf(false) }
                    val press = {
                        imageClicks += 1
                        isPressed = true
                    }
                    Box(Modifier.align(Alignment.Center).size(20.dp).clickable(onClick = press)) {
                        BasicText("button of ${image.key}" + if (isPressed) ", pressed" else "")
                    }
                }
            },
            imageHasControls = { hasControls },
            end = if (hasEnd) end else null
        )
    }

    @Before
    fun turnOnTheScreenReader() = screenReader.turnOn()

    /** The keys of the images that were composed. */
    private val shownImages = mutableSetOf<String>()

    private val illustrated = buildDocument {
        paragraph {
            text("少年は")
            ruby("灯台", "とうだい")
            text("を見た。")
        }
        paragraph("")
        paragraph("霧が晴れた。")
        image("map", 100f, 100f, "島の地図")
        paragraph("船が来た。")
        image("sign", 40f, 40f)
    }

    @Test
    fun readsTheParagraphsWithoutRubyThenTheButtons() {
        document = illustrated
        show()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = ReaderStyle(mode = mode) }
            val text = listOf("少年は灯台を見た。", "霧が晴れた。", "島の地図", "船が来た。", "button of sign")
            val order = if (mode == ReaderMode.VerticalPages) buttons else buttons.reversed()
            assertEquals(text + order, screenReader.read().order)
        }
    }

    @Test
    fun aParagraphOnTwoPagesIsReadWhereItsPartsAre() {
        document = Document.fromPlainText("あいうえお".repeat(200))
        val state = show()
        val read = mutableListOf<String>()
        for (page in 0..state.lastPage) {
            change { state.requestScrollTo(state.startOf(page)) }
            read += screenReader.read().order.first()
        }
        assertTrue(read.size > 1)
        assertEquals(document.text(PositionRange(state.startOf(0), document.end)), read.joinToString(""))
    }

    @Test
    fun aTouchFindsTheParagraphOrTheButtonBesideIt() {
        document = illustrated
        val state = show()
        val first = state.rects(checkNotNull(state.layout?.rangeOf(0..0))).first()
        val left = checkNotNull(composeRule.onNodeWithContentDescription("Next page").fetchSemanticsNode()).boundsInRoot
        val origin = left.topLeft
        assertEquals("少年は灯台を見た。", screenReader.touchExplored(first.center + origin))
        assertEquals("Previous page", screenReader.touchExplored(Offset(first.center.x, 700f) + origin))
        assertEquals("Next page", screenReader.touchExplored(Offset(10f, 700f) + origin))
    }

    @Test
    fun theControlsOfAnImageAndTheButtonsOfThePagesAreBothFound() {
        hasControls = true
        // An image as large as the page.
        document = buildDocument {
            image("map", 2_000f, 4_000f, "島の地図")
            paragraph("船が来た。")
        }
        val state = show()
        for (mode in listOf(ReaderMode.HorizontalPages, ReaderMode.VerticalPages)) {
            change { style = ReaderStyle(mode = mode) }
            val parts = screenReader.read().parts
            assertTrue("$mode: $parts", parts.containsAll(buttons + "島の地図" + "button of map"))
        }
        composeRule.onNodeWithContentDescription("Next page").performSemanticsAction(SemanticsActions.OnClick)
        composeRule.waitForIdle()
        assertEquals(state.startOf(1), state.position)
        assertEquals("船が来た。", screenReader.read().order.first())
    }

    @Test
    fun aDescriptionStandsForAnImageWithoutControls() {
        document = illustrated
        show()
        val parts = screenReader.read().parts
        assertTrue("$parts", "button of map" !in parts && "島の地図" in parts)
        change { hasControls = true }
        val order = screenReader.read().order
        assertEquals(listOf("霧が晴れた。", "島の地図", "button of map", "船が来た。"), order.drop(1).take(4))
    }

    private val scrolled = SemanticsMatcher.keyIsDefined(SemanticsProperties.HorizontalScrollAxisRange) and
        SemanticsMatcher.keyIsDefined(SemanticsActions.ScrollBy)

    private fun startScroll(distance: Float): Boolean {
        val action = composeRule.onNode(scrolled).fetchSemanticsNode().config[SemanticsActions.ScrollBy].action
        return composeRule.runOnUiThread { checkNotNull(action)(distance, 0f) }
    }

    /** Scrolls the text as a screen reader does, and returns whether that is possible. */
    private fun scroll(distance: Float): Boolean {
        val scrolls = startScroll(distance)
        composeRule.waitForIdle()
        return scrolls
    }

    private fun assertRange(value: Float, last: Float) {
        val range = composeRule.onNode(
            scrolled
        ).fetchSemanticsNode().config[SemanticsProperties.HorizontalScrollAxisRange]
        assertEquals(value, range.value(), 0f)
        assertEquals(last, range.maxValue(), 0f)
        assertFalse(range.reverseScrolling)
    }

    @Test
    fun theTextScrollsByPagesToItsEnds() {
        document = document(paragraphs = 6)
        val state = showReady()
        val last = state.lastPage
        assertRange(0f, last + 1f)
        assertFalse(scroll(-100f))
        assertFalse(scroll(0f))
        for (page in 1..last) {
            assertTrue(scroll(1f))
            assertRange(page.toFloat(), last + 1f)
            assertStop(state.startOf(page), MoveCause.User, isForward = true)
        }
        assertTrue(scroll(-1f))
        assertEquals(state.startOf(last - 1), state.position)
        assertTrue(scroll(1f))
        assertTrue(scroll(1f))
        assertTrue(state.isAtEnd)

        hasEnd = false
        change { state.requestScrollTo(state.startOf(last)) }
        assertRange(last.toFloat(), last.toFloat())
        assertFalse(scroll(1f))
    }

    /** Enough empty lines between two paragraphs to fill several pages. */
    private val sparse = Document.fromPlainText("前" + "\n".repeat(150) + "後")

    @Test
    fun theTextScrollsOverBlankPagesToItsEnd() {
        document = sparse
        val state = show()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change {
                style = ReaderStyle(mode = mode)
                state.requestScrollTo(TextPosition.Start)
            }
            val blank = List(state.lastPage - 1) { "Blank page" }
            assertTrue(blank.size > 1)
            val read = buildList {
                while (!state.isAtEnd) {
                    add(screenReader.read().order.first())
                    assertTrue(scroll(1f))
                }
            }
            assertEquals(listOf("前") + blank + "後", read)
        }
    }

    @Test
    fun aBlankPageLeavesItsMarginsToTheButtons() {
        document = sparse
        val state = showReady()
        change { state.requestScrollTo(state.startOf(1)) }
        val direction = if (style.mode == ReaderMode.VerticalPages) buttons else buttons.reversed()
        assertEquals(listOf("Blank page") + direction, screenReader.read().order)
        val origin = composeRule.onNodeWithContentDescription("Next page").fetchSemanticsNode().boundsInRoot.topLeft
        assertEquals("Blank page", screenReader.touchExplored(Offset(200f, 300f) + origin))
        assertEquals("Next page", screenReader.touchExplored(Offset(3f, 300f) + origin))
        assertEquals("Previous page", screenReader.touchExplored(Offset(397f, 300f) + origin))
    }

    @Test
    fun aDocumentWithNothingToDrawScrollsToItsEnd() {
        document = Document.fromPlainText("\n\n")
        val state = show()
        assertEquals("Blank page", screenReader.read().order.first())
        assertTrue(scroll(1f))
        assertTrue(state.isAtEnd)
    }

    @Test
    fun anImageWithoutADescriptionHasANameWhereNothingElseIsRead() {
        document = buildDocument {
            image("sign", 4_000f, 8_000f)
            paragraph("船が来た。")
        }
        labels = ReaderLabels(content = ReaderContentLabels(image = "挿絵"))
        val state = show()
        assertEquals(listOf("挿絵", "button of sign") + buttons, screenReader.read().order)
        change { hasControls = true }
        assertEquals(listOf("button of sign") + buttons, screenReader.read().order)
        assertTrue(scroll(1f))
        assertEquals("船が来た。", screenReader.read().order.first())

        change {
            hasControls = false
            size = DpSize(400.dp, 250.dp)
            style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
            state.requestScrollTo(TextPosition.Start)
        }
        // The button is below the screen.
        assertEquals(listOf("挿絵", center), screenReader.read().order)
    }

    private val scrolledDown = SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange) and
        SemanticsMatcher.keyIsDefined(SemanticsActions.GetScrollViewportLength)

    /** Scrolls down as a screen reader does, which moves by the length that the text tells. */
    private fun scrollDown(forward: Boolean = true): Boolean {
        val config = composeRule.onNode(scrolledDown).fetchSemanticsNode().config
        val moves = composeRule.runOnIdle {
            val length = mutableListOf<Float>()
            config[SemanticsActions.GetScrollViewportLength].action!!(length)
            config[SemanticsActions.ScrollBy].action!!(0f, if (forward) length.single() else -length.single())
        }
        composeRule.waitForIdle()
        return moves
    }

    private val center = "Show or hide the controls"

    @Test
    fun scrolledTextIsReadWithoutRubyThenTheButton() {
        document = illustrated
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        hasEnd = false
        show()
        val text = listOf("少年は灯台を見た。", "霧が晴れた。", "島の地図", "船が来た。", "button of sign")
        assertEquals(text + center, screenReader.read().order)
        composeRule.onNodeWithContentDescription(center).performSemanticsAction(SemanticsActions.OnClick)
        assertEquals(1, centerTaps)
    }

    @Test
    fun aScrollByScreensReadsEachLineOnceInOrder() {
        document = Document.fromPlainText(List(120) { "第${it}段落" }.joinToString("\n"))
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val read = mutableListOf<String>()
        do {
            val order = screenReader.read().order
            if (!state.isAtEnd) assertEquals(center, order.last())
            read += order.filter { it.startsWith("第") }
        } while (!state.isAtEnd && scrollDown())
        assertTrue(state.isAtEnd)
        assertEquals(List(120) { "第${it}段落" }, read.distinct())
        assertTrue("${read.size}", read.size < 160)
        assertTrue(stops.all { it.cause == MoveCause.User && it.isForward })
        assertTrue(scrollDown(forward = false))
        assertFalse(stops.last().isForward)
    }

    @Test
    fun aScreenOfBlankLinesIsReadAndScrolls() {
        document = sparse
        labels = ReaderLabels(content = ReaderContentLabels(blankPage = "空白"))
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val read = mutableListOf<String>()
        do read += screenReader.read().order.filter { it != center } while (!state.isAtEnd && scrollDown())
        assertTrue(state.isAtEnd)
        val blank = read.count { it == "空白" }
        assertTrue("$read", blank > 1)
        assertEquals(listOf("前") + List(blank) { "空白" } + "後", read.filter { it != "end" }.dropRepeatsOf("後"))
    }

    @Test
    fun blankLinesAboveTheEndAreNotReadAtTheEnd() {
        document = Document.fromPlainText("前" + "\n".repeat(150))
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        change { state.requestScrollToEnd() }
        assertTrue(state.isAtEnd)
        val order = screenReader.read().order
        assertTrue("$order", "end" in order && "Blank page" !in order)
    }

    private fun List<String>.dropRepeatsOf(last: String) = filterIndexed { i, part ->
        part != last || i == indexOf(last)
    }

    @Test
    fun aDragOverBlankLinesKeepsWhatIsReadUntilItRests() {
        document = sparse
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        showReady()
        val before = screenReader.read().order
        composeRule.onRoot().performTouchInput {
            down(center)
            repeat(10) { moveBy(Offset(0f, -30f)) }
        }
        composeRule.waitForIdle()
        assertTrue("Blank page" !in screenReader.read().order)
        composeRule.onRoot().performTouchInput { repeat(5) { moveBy(Offset(0f, 60f)) } }
        assertEquals(before, screenReader.read().order)
        composeRule.onRoot().performTouchInput {
            repeat(5) { moveBy(Offset(0f, -60f)) }
            advanceEventTime(500)
            up()
        }
        composeRule.waitForIdle()
        assertEquals(listOf("Blank page", center), screenReader.read().order)
    }

    @Test
    fun aPartOfAParagraphIsReadOnTheScreenThatHasIt() {
        document = Document.fromPlainText("あいうえお".repeat(400))
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val first = screenReader.read().order.first()
        assertTrue(first.length in 100..1_500)
        assertTrue(document.text(PositionRange(TextPosition.Start, document.end)).startsWith(first))
        scrollDown()
        val second = screenReader.read().order.first()
        assertEquals(first.length, state.position.offset)
        assertTrue(document.text(PositionRange(state.position, document.end)).startsWith(second))
    }

    @Test
    fun aTouchOnScrolledTextFindsTheParagraphOrTheButton() {
        document = illustrated
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        hasEnd = false
        val state = show()
        val first = state.rects(checkNotNull(state.layout?.rangeOf(0..0))).first()
        val origin = composeRule.onNodeWithContentDescription(center).fetchSemanticsNode().boundsInRoot.topLeft
        assertEquals("少年は灯台を見た。", screenReader.touchExplored(first.center + origin))
        assertEquals(center, screenReader.touchExplored(Offset(3f, 700f) + origin))
    }

    @Test
    fun scrolledTextTellsItsPlaceAndItsEnds() {
        document = document(paragraphs = 10)
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val node = composeRule.onNode(scrolledDown)
        val config = node.fetchSemanticsNode().config
        val range = config[SemanticsProperties.VerticalScrollAxisRange]
        assertEquals(0f, range.value(), 0f)
        assertTrue(range.maxValue() > 100f)
        assertFalse(scrollDown(forward = false))
        val by = { distance: Float ->
            composeRule.runOnIdle { config[SemanticsActions.ScrollBy].action!!(0f, distance) }.also {
                composeRule.waitForIdle()
            }
        }
        assertFalse(by(0f))
        assertTrue(by(50f))
        assertEquals(50f, range.value(), 1f)
        assertEquals(1, stops.size)
        while (scrollDown()) Unit
        assertEquals(range.maxValue(), range.value(), 0.5f)
        assertTrue(state.isAtEnd)
    }

    @Test
    fun theEndOfScrolledTextHasTheButtonWhereItAsksForIt() {
        end = {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
                ScreenReaderButtons()
                BasicText("end")
                Spacer(Modifier.size(3_000.dp))
            }
        }
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        assertEquals(1, screenReader.read().parts.count { it == center })
        change { state.requestScrollToEnd(fillsScreen = true) }
        val reading = screenReader.read()
        assertEquals("${reading.parts}", 1, reading.parts.count { it == center })
        assertTrue("end" in reading.parts)
        composeRule.onNodeWithContentDescription(center).performSemanticsAction(SemanticsActions.OnClick)
        assertEquals(1, centerTaps)
        change { state.requestScrollTo(TextPosition.Start) }
        assertEquals(1, screenReader.read().parts.count { it == center })
    }

    @Test
    fun aHighImageIsReadWhileItCoversTheScreen() {
        document = buildDocument {
            paragraph("前")
            image("map", 100f, 3_000f, "島の地図")
            paragraph("後")
        }
        framePolicy = ReaderFramePolicy.Default
        size = DpSize(400.dp, 250.dp)
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val read = mutableListOf<String>()
        do read += screenReader.read().order.filter { it != center } while (!state.isAtEnd && scrollDown())
        assertEquals(listOf("前", "島の地図", "後", "end"), read.distinct())
    }

    private fun SemanticsNode.withParts(): List<SemanticsNode> = listOf(this) + children.flatMap { it.withParts() }

    @Test
    fun whatAScreenReaderScrollsStaysWhileItsPartsAreOthersOnEveryPage() {
        val state = showReady()
        val ids = mutableListOf<List<Int>>()
        while (!state.isAtEnd) {
            ids += composeRule.onNode(scrolled).fetchSemanticsNode().withParts().map { it.id }
            assertTrue(scroll(1f))
        }
        assertTrue(ids.size > 2)
        assertEquals(1, ids.map { it.first() }.distinct().size)
        val parts = ids.flatMap { it.drop(1) }
        assertEquals(parts.size, parts.distinct().size)
    }

    @Test
    fun theTextOfThePageToWhichATurnMovesIsReadAtOnce() {
        document = document(paragraphs = 6)
        val state = showReady()
        val before = screenReader.read().order.first()
        composeRule.mainClock.autoAdvance = false
        startScroll(1f)
        composeRule.mainClock.advanceTimeByFrame()
        composeRule.mainClock.advanceTimeByFrame()
        assertTrue(state.isMoving)
        val during = screenReader.read().order.first()
        composeRule.mainClock.autoAdvance = true
        composeRule.waitForIdle()
        assertEquals(screenReader.read().order.first(), during)
        assertTrue(before != during)
    }

    /** A screen reader sends the tap to the middle of a part that has no action for it. */
    @Test
    fun aTapOnAParagraphIsOneOfTheMiddleInEveryMode() {
        document = illustrated
        val state = show()
        var expected = 0
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode = mode) }
            for (part in listOf("少年は灯台を見た。", "船が来た。")) {
                val node = composeRule.onNodeWithText(part)
                node.assertHasNoClickAction()
                val center = node.fetchSemanticsNode().boundsInRoot.center
                composeRule.onRoot().performTouchInput { click(center) }
                composeRule.waitForIdle()
                assertEquals("$mode $part", ++expected, centerTaps)
                assertEquals(TextPosition.Start, state.position)
            }
        }
    }

    private val album = buildDocument { repeat(3) { image("map$it", 2_000f, 4_000f, "地図$it") } }

    @Test
    fun onlyTheImagesOfThePageToWhichATurnMovesAreFound() {
        hasControls = true
        document = album
        val state = showReady()
        composeRule.mainClock.autoAdvance = false
        startScroll(1f)
        repeat(4) { composeRule.mainClock.advanceTimeByFrame() }
        assertTrue(state.isMoving)
        val parts = screenReader.read().parts
        composeRule.onAllNodesWithText("button of map0").assertCountEquals(0)
        // The button of the other image is not on the screen yet.
        assertEquals("$parts", listOf("地図1"), parts.filter { "地図" in it || "map" in it })
        composeRule.mainClock.autoAdvance = true
        composeRule.waitForIdle()
        assertTrue("button of map1" in screenReader.read().parts)
    }

    @Test
    fun anImageHasTheStateThatItHadWhenItsPageComesBack() {
        hasControls = true
        document = album
        showReady()
        composeRule.onNodeWithText("button of map0").performSemanticsAction(SemanticsActions.OnClick)
        composeRule.waitForIdle()
        for (distance in listOf(1f, 1f, -1f, -1f)) assertTrue(scroll(distance))
        composeRule.onNodeWithText("button of map0, pressed").assertIsDisplayed()
    }

    @Test
    fun aHeadingIsAPartOfItsOwn() {
        document = buildDocument {
            heading(1, "第一章")
            paragraph("港の朝は早い。")
            paragraph {
                text("一　船")
                runInHeading(2)
                text("霧が晴れた。".repeat(20))
            }
            heading(3, "")
        }
        val state = show()
        val body = "霧が晴れた。".repeat(20)
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode = mode) }
            assertEquals(listOf("第一章", "港の朝は早い。", "一　船", body), screenReader.read().order.take(4))
            val isHeading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
            composeRule.onAllNodes(isHeading).assertCountEquals(2)
            for (heading in listOf("第一章", "一　船")) composeRule.onNodeWithText(heading).assert(isHeading)

            val origin = composeRule.onNodeWithTag("reader").fetchSemanticsNode().boundsInRoot.topLeft
            // A part is only selected again after another one.
            for ((offset, text) in listOf(0 to "一　船", 3 to body, 2 to "一　船", 60 to body)) {
                val character = PositionRange(TextPosition(2, offset), TextPosition(2, offset + 1))
                assertEquals(
                    "$mode $offset",
                    text,
                    screenReader.touchExplored(state.rects(character).single().center + origin)
                )
            }
        }
    }

    @Test
    fun aHeadingOnTwoPagesIsAHeadingOnBoth() {
        document = buildDocument {
            paragraph {
                text("あいうえお".repeat(90))
                runInHeading(1)
                text("霧が晴れた。")
            }
        }
        val state = show()
        assertEquals(1, state.lastPage)
        val headings = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
        val text = document.text(PositionRange(TextPosition.Start, document.end))
        val end = state.startOf(1).offset
        assertEquals(text.substring(0, end), screenReader.read().order.first())
        composeRule.onAllNodes(headings).assertCountEquals(1)
        change { state.requestScrollTo(state.startOf(1)) }
        assertEquals(listOf(text.substring(end, 450), "霧が晴れた。"), screenReader.read().order.take(2))
        composeRule.onAllNodes(headings).assertCountEquals(1)
    }

    @Test
    fun linesThatABarCoversAtRestAreNotRead() {
        document = Document.fromPlainText(List(120) { "第${it}段落" }.joinToString("\n"))
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val state = showReady(newState(TextPosition(40, 0)))
        for (isShown in listOf(true, false)) {
            change { edges = ObscuredEdges(EdgeBar(90.dp, isShown), EdgeBar(120.dp, isShown), foot = 40.dp) }
            val area = if (isShown) 90f..680f else 0f..760f
            val origin = checkNotNull(state.layoutOrigin).y
            val clear = checkNotNull(state.layout).lines.filter {
                it.rect.top + origin >= area.start && it.rect.bottom + origin <= area.endInclusive
            }
            assertEquals(clear.map { "第${it.block}段落" }, screenReader.read().order.filter { it.startsWith("第") })
        }
    }

    @Test
    fun aScreenReaderScrollsBackToTheFirstLineBelowABar() {
        document = Document.fromPlainText(List(120) { "第${it}段落" }.joinToString("\n"))
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        edges = ObscuredEdges(EdgeBar(90.dp, isShown = false))
        val state = showReady()
        val range = {
            composeRule.onNode(scrolledDown).fetchSemanticsNode().config[SemanticsProperties.VerticalScrollAxisRange]
        }
        val first = { screenReader.read().order.first { it.startsWith("第") } }
        assertEquals("第0段落", first())
        assertEquals(0f, range().value(), 0f)
        assertFalse(scrollDown(forward = false))
        val length = range().maxValue()

        change { edges = ObscuredEdges(EdgeBar(90.dp)) }
        val lines = checkNotNull(state.layout).lines
        val origin = checkNotNull(state.layoutOrigin).y
        assertEquals("第${lines.first { it.rect.top + origin >= 90 }.block}段落", first())
        val hidden = range().value()
        assertTrue(hidden > 0)
        assertEquals(length + hidden, range().maxValue(), 0.5f)
        assertTrue(scrollDown(forward = false))
        assertEquals("第0段落", first())
        assertEquals(0f, range().value(), 0f)
        assertFalse(scrollDown(forward = false))
        assertEquals(TextPosition.Start, state.position)
    }

    @Test
    fun theParagraphsOfNotesAreReadAfterTheBody() {
        document = buildDocument {
            val first = note("初めの注。")
            val second = note {
                paragraph("次の注。")
                heading(2, "注の見出し")
            }
            paragraph {
                text("少年は灯台")
                noteMark("一", first)
                text("を見た。")
            }
            paragraph {
                text("霧が晴れた。")
                noteMark("二", second)
            }
        }
        show()
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode = mode) }
            val text = listOf("少年は灯台(note 一)を見た。", "霧が晴れた。(note 二)", "初めの注。", "次の注。", "注の見出し")
            assertEquals("$mode", text, screenReader.read().order.take(text.size))
            composeRule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)).assertCountEquals(1)
        }
    }

    @Test
    fun imagesInTheTextAreReadByTheirDescriptionsOrCharacters() {
        hasControls = true
        document = buildDocument {
            paragraph {
                text("船が")
                image("舩", Block.Image("old", 10f, 10f, "異体字"))
                text("と")
                image("鴎", Block.Image("gull", 10f, 10f))
                text("を見た。")
            }
        }
        show()
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode = mode) }
            val order = screenReader.read().order
            assertEquals("$mode", "船が異体字と鴎を見た。", order.first())
            assertTrue("$mode $order", order.none { "button of" in it || it == "異体字" })
            assertEquals(setOf("old", "gull"), shownImages)
            shownImages.clear()
        }
    }
}
