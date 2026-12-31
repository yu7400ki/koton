package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.pager.ReaderPagerLabels
import org.junit.Assert.assertEquals
import org.junit.Test

/** Tests a reader whose app makes the values again in each composition. */
class InlineValuesTest : ReaderTest() {
    private var composition by mutableIntStateOf(0)
    private var composed = -1
    private var blankPage by mutableStateOf("空白")
    private var margin: Dp by mutableStateOf(16.dp)

    @Composable
    override fun Text(state: DocumentReaderState) {
        composed = composition
        DocumentReader(
            document,
            font,
            Modifier.requiredSize(size).testTag("reader"),
            state,
            style = ReaderStyle(style.mode),
            framePolicy = ReaderFramePolicy.withMargins(horizontal = margin, vertical = margin),
            contentInsets = WindowInsets(0),
            labels =
                ReaderLabels(
                    pager = ReaderPagerLabels(),
                    content = ReaderContentLabels(blankPage = blankPage),
                    notes = ReaderNoteLabels(openNote = "%s"),
                    selection = ReaderSelectionLabels(copy = "写す")
                )
        )
    }

    @Test
    fun equalLabelsAreEqual() {
        val make =
            listOf(
                { ReaderLabels() },
                { ReaderLabels(pager = ReaderPagerLabels(nextPage = "次")) },
                { ReaderLabels(content = ReaderContentLabels(image = "絵")) },
                { ReaderLabels(notes = ReaderNoteLabels(openNote = "%s")) },
                { ReaderLabels(selection = ReaderSelectionLabels(copy = "写す")) }
            )
        for ((index, first) in make.withIndex()) {
            for ((other, second) in make.withIndex()) assertEquals(index == other, first() == second())
            assertEquals(first().hashCode(), first().hashCode())
        }
        assertEquals(ReaderLabels.Default, ReaderLabels())
    }

    @Test
    fun equalValuesDoNotLayTheTextOutAgain() {
        val state = show()
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode) }
            val layout = state.layout
            typesetter.requests.clear()
            repeat(3) {
                change { composition += 1 }
                assertEquals(composition, composed)
            }
            assertEquals("$mode", 0, typesetter.requests.size)
            assertEquals("$mode", layout, state.layout)
            change { blankPage += "。" }
            assertEquals("$mode with other labels", 0, typesetter.requests.size)
            change { margin += 40.dp }
            assertEquals("$mode with other margins", 1, typesetter.requests.size)
        }
    }
}
