package me.yu7400ki.koton.compose

import android.graphics.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Recomposer
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentPainter
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.Underline
import me.yu7400ki.koton.buildDocument
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private val ink = Color.Black
private val paper = Color.White
private val mark = Color.Yellow

/** Tests what a reader of scrolled text draws. */
class ScrolledDrawingTest : ReaderTest() {
    private var edges by mutableStateOf(ObscuredEdges.None)
    private var marks by mutableStateOf(false)
    private var compositions = 0
    private var characters = 0

    @Composable
    override fun Text(state: DocumentReaderState) {
        compositions += 1
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size).testTag("reader"),
            state = state,
            style = style,
            colors = ReaderColors(ink, paper),
            framePolicy = framePolicy,
            contentInsets = contentInsets,
            obscuredEdges = { edges },
            drawBehindText = { text ->
                if (marks) text.rects(text.range).forEach { drawRect(mark, it.topLeft, it.size) }
            },
            image = { Box(Modifier.fillMaxSize().background(Color.Red).testTag(image.key)) },
            end = if (hasEnd) {
                (
                    {
                        Box(Modifier.fillMaxWidth().height(700.dp).background(Color.Red).testTag("end"))
                    }
                    )
            } else {
                null
            }
        )
    }

    @Before
    fun scrolls() {
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        document = lines(200)
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.scrollFrame(space: ReaderSpace) =
                    with(ReaderFramePolicy.Default) { scrollFrame(space) }.also { characters = it.characters }
            }
    }

    private fun lines(count: Int) = Document.fromPlainText(List(count) { "あいう" }.joinToString("\n"))

    /** Moves the text up by [distance] pixels, or down when it is negative, and lets it rest. */
    private fun drag(distance: Float) {
        reader.performTouchInput {
            val slop = viewConfiguration.touchSlop
            down(center)
            moveBy(Offset(0f, if (distance > 0) -slop else slop))
            moveBy(Offset(0f, -distance))
            advanceEventTime(1_000)
            moveBy(Offset.Zero)
            up()
        }
        composeRule.waitForIdle()
    }

    /** Returns the rows that have something else than the page. */
    private fun PixelMap.inkedRows(): List<Int> = (0 until height).filter { y ->
        (0 until width).any {
            this[it, y] !=
                paper
        }
    }

    private fun DocumentReaderState.rectOf(block: Int, offset: Int = 0): Rect = rects(character(block, offset)).single()

    /** Draws the layout at its place on the reader without anything that covers it. */
    private fun DocumentReaderState.uncovered(): PixelMap {
        val image = ImageBitmap(size.width.value.toInt(), size.height.value.toInt())
        val canvas = Canvas(image.asAndroidBitmap())
        canvas.drawColor(paper.toArgb())
        canvas.translate(origin.x, origin.y)
        val layout = checkNotNull(layout)
        DocumentPainter(ink.toArgb()).draw(canvas, layout, layout.lines.indices)
        return image.toPixelMap()
    }

    private fun PixelMap.assertRows(expected: PixelMap, rows: IntRange) {
        for (y in rows) for (x in 0 until width) assertEquals("$x, $y", expected[x, y], this[x, y])
    }

    @Test
    fun theLinesOnTheWholeReaderAreDrawnWithoutEdges() {
        contentInsets = WindowInsets(top = 40, bottom = 40)
        document = buildDocument {
            repeat(100) {
                paragraph {
                    ruby("漢字", "かんじ")
                    text("あいう")
                }
            }
        }
        val state = showReady(newState(TextPosition(40, 0)))
        for (distance in listOf(0f, 7f, 11f, 5f, 400f)) {
            if (distance > 0) drag(distance)
            pixels().assertRows(state.uncovered(), 0..799)
        }
        val rows = pixels().inkedRows()
        assertTrue("$rows", rows.first() < 34 && rows.last() > 800 - 34)
    }

    @Test
    fun punctuationBeyondTheEndOfALineIsDrawnWhole() {
        hasEnd = false
        contentInsets = WindowInsets(left = 10, top = 40, right = 10, bottom = 30)
        val state = show()
        for (fontSize in listOf(14, 20, 32)) {
            change { style = style.copy(fontSize = fontSize.sp) }
            change { document = Document.fromPlainText("あ".repeat(characters) + "。" + "あ".repeat(characters)) }
            val hung = state.rectOf(0, characters)
            assertEquals("$fontSize", state.rectOf(0, characters - 1).right, hung.left, 0.01f)
            assertTrue("$fontSize", hung.right <= 390f)
            val image = pixels()
            image.assertRows(state.uncovered(), 0..799)
            val area = (hung.left.toInt() until hung.right.toInt()).flatMap { x ->
                (hung.top.toInt() until hung.bottom.toInt()).map { Offset(x.toFloat(), it.toFloat()) }
            }
            assertTrue("$fontSize", area.any { image[it] != paper })
        }
    }

    @Test
    fun nothingIsDrawnOverTheText() {
        document = buildDocument { repeat(100) { paragraph { ruby("漢字", "かんじ") } } }
        val state = showReady(newState(TextPosition(40, 0)))
        drag(10f)
        for (isShown in listOf(true, false)) {
            change { edges = ObscuredEdges(EdgeBar(90.dp, isShown), EdgeBar(150.dp, isShown), foot = 60.dp) }
            for (distance in listOf(0f, 7f, 11f)) {
                if (distance > 0) drag(distance)
                pixels().assertRows(state.uncovered(), 0..799)
            }
        }
    }

    @Test
    fun theFootIsClearOfTheLastLineOfTheText() {
        hasEnd = false
        edges = ObscuredEdges(foot = 60.dp)
        val state = showReady()
        change { state.requestScrollToEnd() }
        drag(1_000f)
        assertEquals(740f, state.rectOf(199).bottom, 1f)
        assertTrue(state.settled?.isTextEndShown == true)
        drag(-5f)
        assertTrue(state.settled?.isTextEndShown == false)
        assertTrue(checkNotNull(state.progress).percent < 100)
    }

    @Test
    fun aDrawingThatReadsTheOriginFollowsAScroll() {
        val origins = mutableListOf<Offset?>()
        val state = newState(TextPosition(40, 0))
        composeRule.setContent { Box(Modifier.drawBehind { origins += state.layoutOrigin }) { Reader(state) } }
        composeRule.waitForIdle()
        val before = compositions
        for (distance in listOf(20f, 35f)) {
            drag(distance)
            pixels()
            assertEquals(state.origin, origins.last())
            assertEquals(state.origin, state.layoutOrigin)
        }
        assertEquals(2, origins.takeLastWhile { it != null }.distinct().size)
        assertEquals(before, compositions)
    }

    @Test
    fun anImageMovesWithItsLineAndIsClippedToTheReader() {
        document = buildDocument {
            repeat(40) { paragraph("あ") }
            image("map", 200f, 100f)
            repeat(40) { paragraph("あ") }
        }
        val state = showReady(newState(TextPosition(35, 0)))
        fun bounds() = composeRule.onNodeWithTag("map", useUnmergedTree = true).getUnclippedBoundsInRoot()
        val origin = reader.getUnclippedBoundsInRoot()
        repeat(3) {
            val placed = checkNotNull(state.layout).images.single().rect
            assertEquals(placed.top + state.origin.y, (bounds().top - origin.top).value, 1f)
            assertEquals(placed.left + state.origin.x, (bounds().left - origin.left).value, 1f)
            assertEquals(placed.height(), (bounds().bottom - bounds().top).value, 1f)
            val center = Offset(placed.centerX(), placed.centerY()) + state.origin
            assertEquals(Color.Red, pixels()[center])
            drag(70f)
        }
        change { state.requestScrollTo(TextPosition.Start) }
        composeRule.onNodeWithTag("map", useUnmergedTree = true).assertDoesNotExist()
    }

    @Test
    fun whatIsBehindTheTextFollowsIt() {
        marks = true
        document = Document.fromPlainText(List(100) { "\u3000あ" }.joinToString("\n"))
        val state = showReady(newState(TextPosition(40, 0)))
        drag(13f)
        val rect = state.rectOf(45)
        val image = pixels()
        assertEquals(mark, image[rect.center])
        assertEquals(paper, image[Offset(rect.left - 5, rect.center.y)])
    }

    @Test
    fun aScrollComposesNothingAgain() {
        showReady(newState(TextPosition(40, 0)))
        reader.performTouchInput {
            down(center)
            moveBy(Offset(0f, -viewConfiguration.touchSlop - 5))
        }
        composeRule.waitForIdle()
        val recomposer = Recomposer.runningRecomposers.value.single()
        val before = recomposer.changeCount
        val rows = pixels().inkedRows()
        repeat(20) {
            reader.performTouchInput { moveBy(Offset(0f, -1f)) }
            composeRule.waitForIdle()
        }
        assertEquals(before, recomposer.changeCount)
        val moved = pixels().inkedRows()
        assertEquals(rows.filter { it in 100..700 }.map { it - 20 }, moved.filter { it in 80..680 })
        reader.performTouchInput { up() }
    }

    @Test
    fun theEndThatFillsTheScreenLeavesNoText() {
        val state = showReady(newState(TextPosition(40, 0)))
        change { state.requestScrollToEnd(fillsScreen = true) }
        assertNull(pixels().boundsOf { it != paper && it != Color.Red })
        change { state.requestScrollTo(TextPosition(40, 0)) }
        composeRule.onNodeWithTag("end").assertDoesNotExist()
    }

    @Test
    fun theUnderlineOfTheLastWholeLineIsNotCovered() {
        style = style.copy(fontSize = 40.sp)
        document = buildDocument { repeat(100) { paragraph { decorated(underline = Underline.Solid) { text("あ") } } } }
        edges = ObscuredEdges(bottom = EdgeBar(80.dp))
        val state = showReady(newState(TextPosition(40, 0)))
        val end = { line: Int -> state.rectOf(line).bottom + 4 }
        val line = (40 until 100).first { end(it) > 725 }
        drag(end(line) - 719)
        assertEquals(719f, end(line), 1f)
        val rows = (end(line) - 10).toInt()..(end(line) - 1).toInt()
        val image = pixels()
        assertTrue(rows.any { it > end(line) - 4 && image[state.rectOf(line).center.x.toInt(), it] != paper })
        image.assertRows(state.uncovered(), rows)
    }

    @Test
    fun anUnderlineIsInTheMiddleOfTheSpaceThatTheReaderKeepsForIt() {
        style = style.copy(fontSize = 300.sp)
        // The last underline of a text is higher when its line ends the layout.
        document = buildDocument {
            paragraph { decorated(underline = Underline.Solid) { text("\u3000") } }
            paragraph("\u3000")
        }
        val line = showReady().rectOf(0)
        val stroke = checkNotNull(pixels().boundsOf { it == ink })
        val above = stroke.top - line.bottom
        val below = line.bottom + line.height * UNDERLINE_SPACE - stroke.bottom
        assertEquals(above.toDouble(), below, 2.0)
    }

    @Test
    fun theRubyOfALargeFirstLineOfAPageIsDrawnWhole() {
        hasEnd = false
        document = buildDocument {
            paragraph(ParagraphFormat(scale = 3f)) { ruby("漢字", "かんじ") }
            repeat(5) { paragraph("あいう") }
        }
        val state = showReady()
        for (mode in listOf(ReaderMode.HorizontalPages, ReaderMode.VerticalPages)) {
            change { style = ReaderStyle(mode = mode) }
            val image = pixels()
            image.assertRows(state.uncovered(), 0..799)
            if (mode == ReaderMode.HorizontalPages) {
                val rect = state.rectOf(0)
                val rows = image.inkedRows()
                // The annotations are above the characters, and inside of the page.
                assertTrue("$rows $rect ${state.origin}", rows.first() < rect.top && rows.first() >= state.origin.y)
            }
        }
    }
}
