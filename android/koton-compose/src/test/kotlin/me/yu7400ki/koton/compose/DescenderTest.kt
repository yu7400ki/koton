package me.yu7400ki.koton.compose

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.ceil
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.TableRules
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private val ink = Color.Black
private val paper = Color.White

private const val SIZE = 50f

/** Three lines of seven characters, with a margin of 25 pixels at the left and 50 pixels at the top. */
private object ThreeLines : ReaderFramePolicy {
    override fun Density.pageFrame(space: ReaderSpace) = PageFrame(characters = 7, lines = 3, left = 25f, top = 50f)

    override fun Density.scrollFrame(space: ReaderSpace) = ScrollFrame(characters = 7, top = 50f)
}

/** Tests that the parts of letters below the last line are shown, which are outside of the area of the text. */
class DescenderTest : ReaderTest() {
    private enum class Part { Reader, Note, Table, Sample }

    private var part by mutableStateOf(Part.Reader)
    private var sampleHeight by mutableStateOf(400)

    init {
        hasEnd = false
        style = ReaderStyle(mode = ReaderMode.HorizontalPages, fontSize = SIZE.sp)
        document = withLastLine(LETTERS)
    }

    /** Two lines without letters and [last] in what [part] shows. */
    private fun withLastLine(last: String): Document = buildDocument {
        val text = "一\n一\n$last"
        when (part) {
            Part.Reader, Part.Sample -> paragraph(text)
            Part.Note -> note(text)
            Part.Table -> table(scale = 1f, rules = TableRules.None) { row(text) }
        }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        val serif = TestFont("KotonTestSerif-Regular.otf")
        val colors = ReaderColors(text = ink, background = paper)
        Box(Modifier.requiredSize(size).background(paper).testTag("reader")) {
            when (part) {
                Part.Reader ->
                    DocumentReader(
                        document = document,
                        font = serif,
                        modifier = Modifier.fillMaxSize(),
                        state = state,
                        style = style,
                        colors = colors,
                        framePolicy = ThreeLines,
                        contentInsets = WindowInsets(0)
                    )

                Part.Note -> DocumentNote(document, note = 0, serif, style = style, colors = colors)

                Part.Table -> DocumentTable(document, TextPosition.Start, serif, style = style, colors = colors)

                Part.Sample ->
                    Box(Modifier.padding(bottom = (800 - sampleHeight).dp)) {
                        DocumentSample(document, serif, style = style, colors = colors, framePolicy = ThreeLines)
                    }
            }
        }
    }

    private fun inkBounds(): Rect = checkNotNull(pixels().boundsOf { it != paper })

    /** Returns how much further down the ink goes with letters that go below their line than with one that does not. */
    private fun depth(bounds: () -> Rect = ::inkBounds): Float {
        change { document = withLastLine(LETTERS) }
        val deep = bounds()
        change { document = withLastLine("HHHHH") }
        return deep.bottom - bounds().bottom
    }

    @Test
    fun theLastLineIsWholeOnAPage() {
        val state = showReady()
        val area = state.origin.y + checkNotNull(state.layout).lines[2].rect.bottom
        assertTrue("${inkBounds()} is not below $area", inkBounds().bottom > area + SIZE / 10)
        change { style = style.copy(mode = ReaderMode.VerticalPages) }
        val left = state.origin.x + checkNotNull(state.layout).lines[2].rect.left
        assertTrue("${inkBounds()} is not at the left of $left", inkBounds().left < left - SIZE / 10)
    }

    @Test
    fun theLastLineIsWholeWhileAPageTurns() {
        showReady()
        val depth = depth()
        assertTrue("$depth", depth > SIZE / 10)
        val moving =
            depth {
                reader.performTouchInput {
                    down(center)
                    moveBy(Offset(-60f, 0f))
                }
                composeRule.waitForIdle()
                inkBounds().also {
                    reader.performTouchInput { cancel() }
                    composeRule.waitForIdle()
                }
            }
        assertEquals(depth, moving, 1f)
    }

    @Test
    fun theLastLineIsWholeInOtherParts() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        showReady()
        val depth = depth()
        assertTrue("$depth", depth > SIZE / 10)
        for (other in listOf(Part.Note, Part.Table)) {
            change { part = other }
            assertEquals("$other", depth, depth(), 1f)
        }
    }

    @Test
    fun theLastLineIsWholeAtTheEdgeOfASample() {
        val state = showReady()
        val depth = depth()
        sampleHeight = ceil(state.origin.y + checkNotNull(state.layout).lines[2].rect.bottom).toInt()
        change { part = Part.Sample }
        assertEquals(depth, depth(), 1f)
        // The size cuts lines that do not fit.
        change { sampleHeight = 70 }
        assertTrue("${inkBounds()}", inkBounds().bottom <= 70f)
    }

    private companion object {
        const val LETTERS = "gjpqy"
    }
}
