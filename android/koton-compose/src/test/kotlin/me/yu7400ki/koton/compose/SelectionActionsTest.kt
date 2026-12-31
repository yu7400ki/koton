package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

/** Tests what screen readers do with a selection. */
@Config(qualifiers = "ja")
class SelectionActionsTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private var selection by mutableStateOf<ReaderSelection?>(ReaderSelection())
    private var labels by mutableStateOf(ReaderSelectionLabels.Default)

    init {
        hasEnd = false
        document = buildDocument {
            val note = note("注の本文。")
            paragraph {
                text("最初の段落")
                noteMark("※", note)
            }
            for (index in 1..20) paragraph("段落$index。" + (1..50).joinToString("") { "霧${index}の$it、" })
        }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size).testTag("reader"),
            state = state,
            selection = selection,
            style = style,
            labels = ReaderLabels(selection = labels),
            selectionMenu = {}
        )
    }

    private fun partWith(text: String): SemanticsNode = composeRule.onAllNodes(
        SemanticsMatcher("has $text") { node ->
            node.config.getOrNull(SemanticsProperties.Text)?.joinToString("")?.contains(text) == true
        },
        useUnmergedTree = true
    ).fetchSemanticsNodes().single()

    private val SemanticsNode.actions get() = config.getOrNull(SemanticsActions.CustomActions).orEmpty()

    private fun labelsOf(text: String) = partWith(text).actions.map { it.label }

    private fun act(text: String, label: String) {
        val action = partWith(text).actions.single { it.label == label }
        change { assertTrue(action.action()) }
    }

    private fun paragraph(block: Int, end: Int = 0, note: Int? = null) =
        PositionRange(TextPosition(block, 0, note), TextPosition(block, end, note))

    private val DocumentReaderState.whole get() = { block: Int -> paragraph(block, lengthOf(block)) }

    private fun lengthOf(block: Int) = document.text(paragraph(block, Int.MAX_VALUE)).length

    @Test
    fun paragraphsAreSelectedExtendedAndCopied() {
        screenReader.turnOn()
        val state = showReady()
        for (mode in ReaderMode.entries) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition.Start) }
            assertEquals(listOf("この段落を選択"), labelsOf("段落1。"))
            assertEquals(listOf("注※を開く", "この段落を選択"), labelsOf("最初の段落"))
            act("段落1。", "この段落を選択")
            assertEquals("$mode", state.whole(1), selection?.range)
            val offered = listOf("この段落まで選択", "選択した文字列をコピー", "選択を解除")
            assertEquals(offered, labelsOf("段落1。"))
            assertEquals(true, partWith("段落1。").config.getOrNull(SemanticsProperties.Selected))
            assertNull(partWith("最初の段落").config.getOrNull(SemanticsProperties.Selected))
            act("最初の段落", "この段落まで選択")
            assertEquals("$mode", PositionRange(TextPosition.Start, state.whole(1).end), selection?.range)
            act("最初の段落", "選択を解除")
            assertNull(selection?.range)
            act("最初の段落", "この段落を選択")
            act("段落1。", "選択した文字列をコピー")
            assertNull("The copy ends the selection", selection?.range)
        }
    }

    @Test
    fun aParagraphOnTwoPagesIsSelectedWhole() {
        screenReader.turnOn()
        val state = showReady()
        val layout = checkNotNull(state.layout)
        val first = checkNotNull(layout.startOf(1))
        assertTrue("$first", first.offset > 0)
        change { state.requestScrollTo(first) }
        val rest = document.text(PositionRange(first, state.whole(first.block).end)).take(20)
        act(rest, "この段落を選択")
        assertEquals(state.whole(first.block), selection?.range)
    }

    @Test
    fun aNoteIsSelectedApartFromTheBody() {
        screenReader.turnOn()
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        change { selection?.select(state.whole(20)) }
        change { state.requestScrollTo(TextPosition(0, 0, 0)) }
        val offered = listOf("注※の本文に戻る", "この段落を選択", "選択した文字列をコピー", "選択を解除")
        assertEquals(offered, labelsOf("注の本文。"))
        act("注の本文。", "この段落を選択")
        assertEquals(paragraph(0, 5, note = 0), selection?.range)
    }

    @Test
    fun theAppNamesTheActions() {
        screenReader.turnOn()
        showReady()
        change { labels = ReaderSelectionLabels(select = "段落の選択") }
        assertEquals(listOf("段落の選択"), labelsOf("段落1。"))
        change { selection = null }
        assertEquals(emptyList<String>(), labelsOf("段落1。"))
    }
}
