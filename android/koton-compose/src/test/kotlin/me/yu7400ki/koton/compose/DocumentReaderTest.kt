package me.yu7400ki.koton.compose

import android.graphics.Canvas
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.click
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.requestFocus
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.roundToIntRect
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.DocumentPainter
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextHit
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private val ink = Color.Black
private val paper = Color.White
private val mark = Color.Yellow

/** The empty space around a drawing that nothing cuts. */
private const val MARGIN = 100

/** Tests what a reader of pages draws and which gestures it takes. */
class DocumentReaderTest : ReaderTest() {
    private var colors by mutableStateOf(ReaderColors(ink, paper))
    private var edges by mutableStateOf(ObscuredEdges.None)
    private var marked: PositionRange? by mutableStateOf(null)
    private var takesLongPresses by mutableStateOf(true)
    private val longPresses = mutableListOf<TextHit>()
    private val drawings = mutableListOf<VisibleText>()
    private var centerTaps = 0
    private var image: @Composable (Block.Image) -> Unit by mutableStateOf({ })
    private var end: (@Composable EndScope.() -> Unit)? by mutableStateOf(null)
    private var overlay: @Composable BoxScope.(Int) -> Unit by mutableStateOf({ })
    private var compositions = 0

    private val drawMark: DrawScope.(VisibleText) -> Unit = { text ->
        drawings += text
        marked?.let(text::rects)?.forEach { drawRect(mark, it.topLeft, it.size) }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        compositions += 1
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size).testTag("reader"),
            state = state,
            style = style,
            colors = colors,
            framePolicy = framePolicy,
            contentInsets = contentInsets,
            obscuredEdges = { edges },
            onCenterTap = { centerTaps += 1 },
            onTextLongPress = if (takesLongPresses) ({ hit -> longPresses += hit }) else null,
            drawBehindText = drawMark,
            image = image,
            pageOverlay = overlay,
            end = end
        )
    }

    private val reader get() = composeRule.onNodeWithTag("reader")

    /** Draws the reader as it is now. */
    private fun pixels(): PixelMap {
        val node = reader.fetchSemanticsNode()
        val image = ImageBitmap(node.size.width, node.size.height)
        composeRule.runOnUiThread {
            val canvas = Canvas(image.asAndroidBitmap())
            canvas.translate(-node.positionInRoot.x, -node.positionInRoot.y)
            (node.root as ViewRootForTest).view.draw(canvas)
        }
        return image.toPixelMap()
    }

    /** Returns the smallest area that has every pixel of [matches], or null without one. */
    private fun PixelMap.boundsOf(matches: (Color) -> Boolean): Rect? {
        val points = (0 until height).flatMap { y -> (0 until width).filter { matches(this[it, y]) }.map { it to y } }
        if (points.isEmpty()) return null
        return Rect(
            points.minOf { it.first }.toFloat(),
            points.minOf { it.second }.toFloat(),
            points.maxOf { it.first } + 1f,
            points.maxOf { it.second } + 1f
        )
    }

    private operator fun PixelMap.get(point: Offset) = this[point.x.toInt(), point.y.toInt()]

    private fun character(block: Int, offset: Int) =
        PositionRange(TextPosition(block, offset), TextPosition(block, offset + 1))

    private val pageModes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)

    @Test
    fun theDrawnCharactersAreWhereTheStateFindsThem() {
        document = Document.fromPlainText("\u3000\u3000\u3000あ")
        contentInsets = WindowInsets(left = 40, top = 70, right = 10, bottom = 20)
        val state = show()
        for (mode in pageModes) {
            change { style = ReaderStyle(mode = mode) }
            val inked = checkNotNull(pixels().boundsOf { it != paper })
            val found = state.rects(character(0, 3)).single()
            assertTrue(
                "$mode: $inked is not in $found",
                found.inflate(1f).run {
                    contains(inked.topLeft) &&
                        contains(inked.bottomRight)
                }
            )
            assertTrue(
                "$mode: $inked is small in $found",
                inked.width > found.width / 2 && inked.height > found.height / 2
            )

            val hit = checkNotNull(state.hitTest(inked.center))
            assertTrue(hit.isInside)
            assertEquals(character(0, 3), hit.character)
            assertEquals(found, state.rects(hit.character).single())
        }
    }

    @Test
    fun theCharactersStandWhereThePolicyPlacesThem() {
        document = Document.fromPlainText("あ")
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.pageFrame(space: ReaderSpace) = PageFrame(10, 1, left = 90f, top = 150f)
            }
        val state = show()
        for (mode in pageModes) {
            change { style = ReaderStyle(mode = mode) }
            val first = state.rects(character(0, 0)).single()
            assertEquals("$mode", 90f, first.left, 0.01f)
            assertEquals("$mode", 150f, first.top, 0.01f)
        }
    }

    @Test
    fun punctuationBeyondTheEndOfALineIsDrawnWhole() {
        contentInsets = WindowInsets(left = 10, top = 40, right = 10, bottom = 30)
        var characters = 0
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.pageFrame(space: ReaderSpace) =
                    with(ReaderFramePolicy.Default) { pageFrame(space) }.also { characters = it.characters }
            }
        val state = show()
        for (mode in pageModes) {
            for (fontSize in listOf(14, 20, 32)) {
                val name = "$mode in $fontSize"
                change { style = ReaderStyle(mode, fontSize.sp) }
                val length = characters * fontSize
                change { document = Document.fromPlainText("あ".repeat(characters) + "。" + "あ".repeat(characters)) }

                val layout = checkNotNull(state.layout)
                val hung = state.rects(character(0, characters)).single()
                val last = state.rects(character(0, characters - 1)).single()
                if (mode == pageModes[0]) {
                    assertEquals(name, state.origin.y + length, last.bottom, 0.01f)
                    assertEquals(name, last.bottom, hung.top, 0.01f)
                    assertTrue(name, hung.bottom <= size.height.value - 30f)
                } else {
                    assertEquals(name, state.origin.x + length, last.right, 0.01f)
                    assertEquals(name, last.right, hung.left, 0.01f)
                    assertTrue(name, hung.right <= size.width.value - 10f)
                }
                assertEquals(name, inkBeyond(layout, state.origin, hung), pixels().inkIn(hung))
            }
        }
    }

    /** Returns the ink around [area] that [layout] has with its page at [origin] and nothing that cuts it. */
    private fun inkBeyond(layout: DocumentLayout, origin: Offset, area: Rect): Set<Offset> {
        val image = ImageBitmap(size.width.value.toInt() + 2 * MARGIN, size.height.value.toInt() + 2 * MARGIN)
        val canvas = Canvas(image.asAndroidBitmap())
        canvas.drawColor(paper.toArgb())
        canvas.translate(origin.x + MARGIN, origin.y + MARGIN)
        DocumentPainter(ink.toArgb()).draw(canvas, layout, layout.linesOf(0))
        val margin = Offset(MARGIN.toFloat(), MARGIN.toFloat())
        return image.toPixelMap().inkIn(area.translate(margin)).mapTo(mutableSetOf()) { it - margin }
    }

    /** Returns the places in [area] and right beside it that are not empty. */
    private fun PixelMap.inkIn(area: Rect): Set<Offset> {
        val around = area.inflate(8f).roundToIntRect()
        val places =
            (around.top until around.bottom).flatMap { y ->
                (around.left until around.right).filter {
                    this[it, y] != paper
                }.map { Offset(it.toFloat(), y.toFloat()) }
            }
        assertTrue(places.any { it in area })
        return places.toSet()
    }

    @Test
    fun whatIsDrawnBehindTheTextIsBetweenThePageAndTheCharacters() {
        document = Document.fromPlainText("\u3000あ")
        marked = PositionRange(TextPosition.Start, document.end)
        val state = show()
        val image = pixels()
        assertEquals(mark, image[state.rects(character(0, 0)).single().center])
        assertEquals(ink, image[state.rects(character(0, 1)).single().center])
        assertEquals(paper, image[Offset(2f, 2f)])
    }

    @Test
    fun aChangeOfWhatIsDrawnBehindTheTextOnlyDrawsAgain() {
        document = Document.fromPlainText("\u3000あ")
        val state = showReady()
        val before = compositions
        change { marked = character(0, 0) }
        assertEquals(mark, pixels()[state.rects(character(0, 0)).single().center])
        assertEquals(before, compositions)
        assertEquals(0, typesetter.requests.size)
    }

    @Test
    fun theColorsChangeWithoutAnotherLayout() {
        val state = showReady()
        change { colors = ReaderColors(text = Color.Red, background = Color.Blue) }
        val place = state.rects(character(0, 0)).single()
        val image = pixels()
        assertEquals(Color.Red, image[place.center])
        assertEquals(Color.Blue, image[Offset(2f, 2f)])
        assertEquals(0, typesetter.requests.size)
        assertEquals(0, stops.size)
    }

    @Test
    fun whatIsBehindTheTextAndTheOverlayMoveWithThePageThatTurns() {
        overlay = { Box(Modifier.align(Alignment.TopStart).size(4.dp).testTag("overlay $it")) }
        document = Document.fromPlainText("\n\n\n\u3000あ")
        marked = character(3, 0)
        end = {}
        val state = showReady()
        val place = state.rects(character(3, 0)).single()
        fun left() = composeRule.onNodeWithTag("overlay 0").getUnclippedBoundsInRoot().left.value
        val overlayAtRest = left()
        withPausedClock {
            reader.performTouchInput {
                down(center)
                repeat(6) { moveBy(Offset(10f, 0f)) }
            }
            composeRule.mainClock.advanceTimeByFrame()
            val shift = left() - overlayAtRest
            assertTrue("$shift", shift in 20f..60f)
            val image = pixels()
            assertEquals(place.translate(shift, 0f), image.boundsOf { it == mark })
            assertEquals(ink, image[state.rects(character(3, 1)).single().center + Offset(shift, 0f)])
            reader.performTouchInput { up() }
        }
    }

    @Test
    fun aLongPressReportsTheCharacterUnderTheFinger() {
        val state = showReady()
        for (mode in pageModes) {
            change { style = ReaderStyle(mode = mode) }
            stops.clear()
            longPresses.clear()
            val pressed = state.rects(character(0, 7)).single()
            reader.performTouchInput { longClick(pressed.center) }
            composeRule.waitForIdle()
            assertEquals(character(0, 7), longPresses.single().character)
            assertEquals(pressed, state.rects(longPresses.single().character).single())
        }
        assertEquals(0, centerTaps)
        assertEquals(0, stops.size)
    }

    @Test
    fun aLongPressOutsideOfTheCharactersOrWithMovementReportsNothing() {
        val state = showReady()
        val first = state.rects(character(0, 0)).single()
        reader.performTouchInput { longClick(Offset(width - 2f, 2f)) }
        reader.performTouchInput {
            down(first.center)
            moveBy(Offset(0f, 60f))
            advanceEventTime(1_000)
            up()
        }
        composeRule.waitForIdle()
        assertEquals(0, longPresses.size)
    }

    @Test
    fun aDragAfterALongPressTurnsNoPage() {
        val state = showReady()
        val first = state.rects(character(0, 0)).single()
        reader.performTouchInput {
            down(first.center)
            advanceEventTime(1_000)
            repeat(10) { moveBy(Offset(-20f, 0f)) }
            up()
        }
        composeRule.waitForIdle()
        assertEquals(1, longPresses.size)
        assertEquals(TextPosition.Start, state.position)
        assertEquals(0, stops.size)
    }

    @Test
    fun aLongPressIsATapWithoutARecipient() {
        takesLongPresses = false
        showReady()
        reader.performTouchInput { longClick(Offset(10f, 400f)) }
        composeRule.waitForIdle()
        assertStop(stops.single().position, MoveCause.User, isForward = true)
    }

    @Test
    fun tapsAndSwipesFollowTheDirectionOfTheText() {
        val state = showReady()
        reader.performTouchInput { click(Offset(10f, 400f)) }
        composeRule.waitForIdle()
        assertEquals(state.startOf(1), state.position)
        change { style = ReaderStyle(mode = ReaderMode.HorizontalPages) }
        change { state.requestScrollTo(TextPosition.Start) }
        reader.performTouchInput { click(Offset(390f, 400f)) }
        composeRule.waitForIdle()
        assertEquals(state.startOf(1), state.position)
        reader.performClick()
        composeRule.waitForIdle()
        assertEquals(1, centerTaps)
    }

    @Test
    fun charactersThatACoveredTopCutsVanishWhenTheEdgeIsAtRest() {
        val state = show()
        val places = List(3) { state.rects(character(0, it)).single() }
        fun inkedAt(index: Int) = pixels()[places[index].center] != paper
        val top = places[1].center.y
        change { edges = ObscuredEdges(top = top.dp, isSettled = false) }
        assertEquals(listOf(true, true, true), List(3, ::inkedAt))
        change { edges = ObscuredEdges(top = top.dp) }
        assertEquals(listOf(false, false, true), List(3, ::inkedAt))
        change { edges = ObscuredEdges(top = top.dp, isSettled = false) }
        assertEquals(listOf(true, true, true), List(3, ::inkedAt))

        change {
            edges = ObscuredEdges(top = 300.dp)
            style = ReaderStyle(mode = ReaderMode.HorizontalPages)
        }
        assertNotNull(pixels().boundsOf { it != paper }?.takeIf { it.top < 200f })
    }

    @Test
    fun aCoveredTopThatEndsAboveTheTextHidesNoCharacter() {
        document = Document.fromPlainText("「あ")
        val state = show()
        val first = state.rects(character(0, 0)).single()
        val before = pixels().boundsOf { it != paper }
        change { edges = ObscuredEdges(top = first.top.dp) }
        assertEquals(before, pixels().boundsOf { it != paper })
    }

    @Test
    fun aBlankTextIsAnEmptyPage() {
        document = Document.fromPlainText("")
        marked = character(0, 0)
        end = { BasicText("end") }
        val state = show()
        assertEquals(ReaderStatus.Blank, state.status)
        assertNull(pixels().boundsOf { it != paper })
        swipeForward()
        composeRule.onNodeWithText("end").assertIsDisplayed()
    }

    @Test
    fun imagesAreInTheirAreasOnThePageThatHasThem() {
        document = buildDocument {
            paragraph("あ")
            image("map", 200f, 100f, "地図")
        }
        image = { Box(Modifier.fillMaxSize().testTag(it.key)) }
        contentInsets = WindowInsets(left = 40, top = 70, right = 10, bottom = 20)
        val state = show()
        for (mode in pageModes) {
            change { style = ReaderStyle(mode = mode) }
            val placed = checkNotNull(state.layout).images.single().rect
            val bounds = composeRule.onNodeWithTag("map", useUnmergedTree = true).getUnclippedBoundsInRoot()
            val origin = reader.getUnclippedBoundsInRoot()
            assertEquals(placed.width(), (bounds.right - bounds.left).value, 1f)
            assertEquals(placed.height(), (bounds.bottom - bounds.top).value, 1f)
            val hit = checkNotNull(
                state.hitTest(
                    Offset(
                        (bounds.left - origin.left).value + 1,
                        (bounds.top - origin.top).value + 1
                    )
                )
            )
            assertTrue(hit.isInside)
            assertEquals(TextPosition(1, 0), hit.position)
        }
    }

    @Test
    fun theLoadingAndTheFailureAreShownWithTheirButton() {
        typesetter.waits = true
        val state = show()
        composeRule.onNodeWithText("Try again").assertDoesNotExist()
        typesetter.finish(KotonException(KotonException.Reason.FontNotFound))
        composeRule.onNodeWithText("The font was not found.").assertIsDisplayed()
        composeRule.onNodeWithText("Try again").performClick()
        composeRule.waitForIdle()
        assertEquals(ReaderStatus.Loading, state.status)
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        assertNotNull(pixels().boundsOf { it != paper })
    }

    @Test
    fun theEndKnowsItsPlace() {
        val seen = mutableListOf<Triple<Float, Float, Float?>>()
        end = { seen += Triple(viewportHeight.value, coveredTop.value, restingTop?.value) }
        contentInsets = WindowInsets(top = 30)
        edges = ObscuredEdges(top = 50.dp)
        val state = showReady()
        assertFalse(state.isEndVisible)
        change { state.requestScrollToEnd() }
        assertEquals(Triple(800f, 50f, 0f), seen.last())
        assertTrue(state.isEndVisible)

        change { edges = ObscuredEdges(top = 10.dp, isSettled = false) }
        assertEquals(50f, seen.last().second)
        change { edges = ObscuredEdges.None }
        assertEquals(30f, seen.last().second)

        withPausedClock {
            reader.performTouchInput {
                down(center)
                repeat(6) { moveBy(Offset(-10f, 0f)) }
            }
            composeRule.mainClock.advanceTimeByFrame()
            assertTrue(state.isEndVisible)
            reader.performTouchInput {
                repeat(10) { moveBy(Offset(-20f, 0f)) }
                up()
            }
            repeat(3) { composeRule.mainClock.advanceTimeByFrame() }
            assertNull(seen.last().third)
        }
        assertFalse(state.isEndVisible)
        assertFalse(state.isAtEnd)
    }

    @OptIn(ExperimentalTestApi::class)
    @Test
    fun anotherLayoutLeavesTheFocusWhereItIs() {
        val state = newState()
        composeRule.setContent {
            Column {
                Box(Modifier.size(10.dp).testTag("field").focusable())
                Reader(state)
            }
        }
        composeRule.waitForIdle()
        composeRule.onNodeWithTag("field").requestFocus()
        composeRule.onNodeWithTag("field").assertIsFocused()
        change { style = ReaderStyle(fontSize = 24.sp) }
        composeRule.onNodeWithTag("field").assertIsFocused()
        change { style = ReaderStyle(mode = ReaderMode.HorizontalPages) }
        composeRule.onNodeWithTag("field").assertIsFocused()

        // The reader keeps the focus that it has.
        change { state.requestFocus() }
        composeRule.onNodeWithTag("field").assertIsNotFocused()
        change { style = ReaderStyle() }
        composeRule.onRoot().performKeyInput { pressKey(Key.DirectionLeft) }
        composeRule.waitForIdle()
        assertEquals(state.startOf(1), state.position)
    }
}
