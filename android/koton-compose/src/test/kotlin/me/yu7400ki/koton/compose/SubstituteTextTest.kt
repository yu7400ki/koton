package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.width
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests the plain text that stands in for a layout. */
class SubstituteTextTest : ReaderTest() {
    private var isPreview = false
    private val unexpected = mutableListOf<String>()

    @Composable
    override fun Text(state: DocumentReaderState) {
        CompositionLocalProvider(LocalInspectionMode provides isPreview) {
            DocumentReader(
                document = document,
                font = font,
                modifier = Modifier.requiredSize(size),
                state = state,
                style = style,
                framePolicy = framePolicy,
                image = { BasicText("slot of ${it.key}") },
                drawBehindText = { unexpected += "drawBehindText" },
                loading = { unexpected += "loading" },
                failure = { _, _ -> unexpected += "failure" },
                pageOverlay = { BasicText("overlay $it") },
                end = { BasicText("end") }
            )
        }
    }

    @Test
    fun onlyAPreviewOrATestWithoutTheLibraryUsesPlainText() {
        assertTrue(usesSubstitute(isPreview = true, "Dalvik") { error("A preview looks for the library") })
        assertTrue(usesSubstitute(isPreview = false, "OpenJDK 64-Bit Server VM") { false })
        assertTrue(usesSubstitute(isPreview = false, machine = null) { false })
        assertFalse(usesSubstitute(isPreview = false, "OpenJDK 64-Bit Server VM") { true })
        assertFalse(
            usesSubstitute(isPreview = false, "Dalvik") {
                error("The reader loads the library in the background")
            }
        )
    }

    @Test
    fun aPreviewShowsPlainTextInEveryMode() {
        isPreview = true
        document = buildDocument {
            paragraph {
                text("少年は")
                ruby("灯台", "とうだい")
                text("を見た。\n霧が晴れた。")
                ruby("漁" to "ぎょ", "船" to "せん")
            }
            image("map", 200f, 100f, "島の地図")
            image("sign")
            paragraph("船が来た。")
        }
        val state = show()
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode = mode) }
            assertEquals(ReaderStatus.Substituted, state.status)
            composeRule.onNodeWithText("少年は灯台（とうだい）を見た。\n霧が晴れた。漁（ぎょ）船（せん）").assertIsDisplayed()
            composeRule.onNodeWithText("slot of sign").assertIsDisplayed()
            composeRule.onNodeWithText("overlay 0").assertIsDisplayed()
        }
        change { document = Document.fromPlainText("次の文書") }
        composeRule.onNodeWithText("次の文書").assertIsDisplayed()
        assertEquals(0, typesetter.requests.size)
        assertEquals(emptyList<String>(), unexpected)
        assertEquals(1, state.progress?.stopCount)
    }

    @Test
    fun aPreviewShowsTheCellsOfTables() {
        isPreview = true
        document = buildDocument {
            table(headerColumns = 1) {
                headerRow("月", "朝")
                row("1月", "霧")
            }
            paragraph("船が来た。")
        }
        show()
        fun bounds(text: String) = composeRule.onNodeWithText(text).fetchSemanticsNode().boundsInRoot
        val isHeading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
        for (text in listOf("月", "朝", "1月")) composeRule.onNodeWithText(text).assert(isHeading)
        composeRule.onNodeWithText("霧").assert(!isHeading)
        assertEquals(bounds("月").top, bounds("朝").top)
        assertEquals(bounds("朝").left, bounds("霧").left)
        assertTrue(bounds("霧").left > bounds("1月").left && bounds("霧").top >= bounds("朝").bottom)
        assertTrue(bounds("船が来た。").top >= bounds("霧").bottom)
    }

    @Test
    fun theFirstFrameHasTheText() {
        isPreview = true
        document = Document.fromPlainText("港の朝は早い。")
        composeRule.mainClock.autoAdvance = false
        val state = newState()
        composeRule.setContent { Text(state) }
        composeRule.onNodeWithText("港の朝は早い。").assertExists()
        composeRule.onNodeWithText("overlay 0").assertExists()
        assertEquals(ReaderStatus.Substituted, state.status)
        assertEquals(emptyList<String>(), unexpected)
    }

    @Test
    fun startsWithTheParagraphOfThePosition() {
        isSubstituted = true
        document = Document.fromPlainText(List(500) { "第${it}段落" }.joinToString("\n"))
        val state = show(newState(TextPosition(100, 2)))
        composeRule.onNodeWithText("第100段落").assertIsDisplayed()
        composeRule.onNodeWithText("第99段落").assertDoesNotExist()
        change { state.requestScrollTo(TextPosition(300, 0)) }
        composeRule.onNodeWithText("第300段落").assertIsDisplayed()
        composeRule.onNodeWithText("第499段落").assertDoesNotExist()
        assertStop(TextPosition(300, 0), MoveCause.Jump, isForward = true)
    }

    @Test
    fun theEndFollowsTheOnlyPage() {
        isSubstituted = true
        val state = show()
        composeRule.onNodeWithText("end").assertDoesNotExist()
        change { state.requestScrollToEnd() }
        composeRule.onNodeWithText("end").assertIsDisplayed()
        assertStop(TextPosition.Start, MoveCause.Jump, isForward = true, isAtEnd = true)
        change { state.requestScrollTo(TextPosition.Start) }
        assertFalse(state.isAtEnd)
    }

    @Test
    fun standsWhereThePolicyPlacesTheText() {
        isSubstituted = true
        document = Document.fromPlainText("あ".repeat(100))
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.pageFrame(space: ReaderSpace) = PageFrame(10, 5, left = 90f, top = 150f)
            }
        style = ReaderStyle(mode = ReaderMode.HorizontalPages)
        show()
        val reader = composeRule.onNodeWithText("overlay 0").getBoundsInRoot()
        val text = composeRule.onNodeWithText("あ".repeat(100)).getBoundsInRoot()
        assertEquals(90f, (text.left - reader.left).value, 1f)
        assertEquals(150f, (text.top - reader.top).value, 1f)
        assertTrue("${text.width}", text.width.value <= 10 * 20f + 1)
    }

    @Test
    fun aHeadingIsOneInPlainTextAsWell() {
        isSubstituted = true
        document = buildDocument {
            heading(1, "第一章")
            paragraph("港の朝は早い。")
        }
        show()
        val isHeading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
        composeRule.onNodeWithText("第一章").assert(isHeading)
        composeRule.onNodeWithText("港の朝は早い。").assert(isHeading.not())
    }
}
