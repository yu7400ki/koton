package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DocumentSampleTest : ReaderTest() {
    private val colors = ReaderColors(text = Color.Black, background = Color.Yellow)
    private var retry: () -> Unit = {}
    private var hasOwnPolicy = true

    @Composable
    override fun Text(state: DocumentReaderState) {
        if (!hasOwnPolicy) {
            DocumentSample(document, font, Modifier.requiredSize(size).testTag("reader"), style, colors)
            return
        }
        DocumentSample(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size).testTag("reader"),
            style = style,
            colors = colors,
            framePolicy = framePolicy,
            failure = {
                this@DocumentSampleTest.retry = ::retry
                BasicText("failed: ${error.reason}")
            }
        )
    }

    private val modes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)

    private fun PixelMap.ink() = boundsOf { it != colors.background }

    @Test
    fun theTextStandsWhereThePolicyPlacesIt() {
        val spaces = mutableListOf<ReaderSpace>()
        framePolicy =
            object : ReaderFramePolicy {
                override fun Density.pageFrame(space: ReaderSpace): PageFrame {
                    spaces += space
                    return PageFrame(5, 2, left = 90f, top = 50f)
                }

                override fun Density.scrollFrame(space: ReaderSpace): ScrollFrame {
                    spaces += space
                    return ScrollFrame(5, top = 60f)
                }
            }
        size = DpSize(300.dp, 200.dp)
        show()
        for (mode in modes) {
            change { style = ReaderStyle(mode = mode) }
            val ink = checkNotNull(pixels().ink())
            val (left, top) = if (mode == ReaderMode.HorizontalScroll) 100f to 60f else 90f to 50f
            // A character does not fill its square.
            assertTrue("$mode $ink", ink.left in left..left + 5 && ink.top in top..top + 5)
        }
        assertTrue(spaces.all { it.insetLeft + it.insetTop + it.insetRight + it.insetBottom == 0f })
        assertTrue(spaces.all { it.width == 300f && it.height == 200f })
    }

    @Test
    fun theDefaultShowsALineInALowRow() {
        document = document("字")
        hasOwnPolicy = false
        for (mode in modes) {
            for (height in listOf(24, 36, 48, 64)) {
                style = ReaderStyle(mode = mode)
                size = DpSize(300.dp, height.dp)
                if (mode == modes.first() && height == 24) show() else composeRule.waitForIdle()
                val ink = checkNotNull(pixels().ink()) { "$mode $height" }
                assertTrue("$mode $height $ink", ink.height > 14 && ink.top >= 0 && ink.bottom <= height)
                assertTrue("$mode $height $ink", ink.width > 200)
            }
        }
    }

    @Test
    fun scrolledTextHasOnlyWholeLines() {
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.scrollFrame(space: ReaderSpace) = ScrollFrame(10, top = 10f)
            }
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        val lineHeight = 20 * style.lineHeightRatio
        size = DpSize(300.dp, (10 + 20 + lineHeight).dp)
        show()
        val two = checkNotNull(pixels().ink())
        assertTrue("$two", two.bottom > 10 + lineHeight)
        change { size = DpSize(300.dp, (10 + 18 + lineHeight).dp) }
        val one = checkNotNull(pixels().ink())
        assertTrue("$one", one.bottom <= 10 + 20)
        change { size = DpSize(300.dp, 20.dp) }
        assertTrue(pixels().ink() != null)
    }

    @Test
    fun aHeadingThatDoesNotFitIsLeftOutWithTheLinesBesideIt() {
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.scrollFrame(space: ReaderSpace) = ScrollFrame(15, top = 10f)
            }
        style = ReaderStyle(mode = ReaderMode.HorizontalScroll)
        document =
            buildDocument {
                paragraph("霧が晴れた。")
                heading(1, "第一章の長い見出し", ParagraphFormat(isCutIn = true))
                paragraph("港の朝は早い。".repeat(10))
            }
        val lineHeight = 20 * style.lineHeightRatio
        // The first line beside the heading fits, but the heading stands in the middle of two.
        size = DpSize(320.dp, (10 + 20 + lineHeight).dp)
        show()
        val first = checkNotNull(pixels().ink())
        assertTrue("$first", first.bottom <= 10 + 20)
        change { size = DpSize(320.dp, (10 + 20 + 2 * lineHeight).dp) }
        val all = checkNotNull(pixels().ink())
        assertTrue("$all", all.bottom > 10 + 2 * lineHeight)
    }

    @Test
    fun aFailureIsShownInItsSlotAndCanBeTriedAgain() {
        typesetter.failure = KotonException(KotonException.Reason.FontUnreadable)
        show()
        composeRule.onNodeWithText("failed: FontUnreadable").assertIsDisplayed()
        typesetter.failure = null
        change { retry() }
        composeRule.onNodeWithText("failed: FontUnreadable").assertDoesNotExist()
        assertTrue(pixels().ink() != null)
    }

    @Test
    fun theTextStaysUntilTheNextOneIsReady() {
        typesetter.waits = true
        show()
        assertNull(pixels().ink())
        typesetter.finish()
        val before = checkNotNull(pixels().ink())
        change { style = ReaderStyle(mode = ReaderMode.HorizontalPages) }
        assertEquals(before, pixels().ink())
        typesetter.finish()
        assertTrue(before != pixels().ink())
    }

    @Test
    fun screenReadersReadTheLinesThatAreShown() {
        document = Document.fromPlainText(List(100) { "第${it}段落" }.joinToString("\n"))
        val screenReader = ScreenReader(composeRule).apply { turnOn() }
        show()
        for (mode in modes) {
            change { style = ReaderStyle(mode = mode) }
            val read = screenReader.read().order
            assertTrue("$read", read.size in 2..99)
            assertEquals(List(read.size) { "第${it}段落" }, read)
        }
        composeRule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.ScrollBy)).assertCountEquals(0)
        change { document = Document.fromPlainText("\n") }
        assertEquals(emptyList<String>(), screenReader.read().order)
    }

    @Test
    fun anImageIsAFrameWithItsDescription() {
        document = buildDocument { image("map", 100f, 100f, "島の地図") }
        show()
        composeRule.onNodeWithContentDescription("島の地図").assertIsDisplayed()
        assertTrue(pixels().ink() != null)
    }
}
