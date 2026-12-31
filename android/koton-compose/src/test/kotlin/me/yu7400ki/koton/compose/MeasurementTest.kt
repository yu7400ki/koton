package me.yu7400ki.koton.compose

import android.content.Context
import android.view.ViewGroup
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Measures its only child with a smaller width first, as the window of a dialog can do. */
private class MeasuringTwice(context: Context) : ViewGroup(context) {
    var measurements = 0
        private set

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        measurements += 1
        val width = MeasureSpec.getSize(widthMeasureSpec)
        for (childWidth in listOf(width - 1, width)) {
            getChildAt(0).measure(MeasureSpec.makeMeasureSpec(childWidth, MeasureSpec.EXACTLY), heightMeasureSpec)
        }
        setMeasuredDimension(width, MeasureSpec.getSize(heightMeasureSpec))
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        getChildAt(0).layout(0, 0, r - l, b - t)
    }
}

/** Tests readers in a window that measures its content with several sizes before it places it. */
class MeasurementTest : ReaderTest() {
    private enum class Part { Reader, Note, Table }

    private var part by mutableStateOf(Part.Reader)
    private lateinit var window: MeasuringTwice

    init {
        document =
            buildDocument {
                val note = note("注の本文。".repeat(40))
                paragraph {
                    text("霧が晴れた。".repeat(40))
                    noteMark("※", note)
                }
                table { repeat(40) { row("左$it", "中".repeat(20), "右") } }
            }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        Box(Modifier.requiredSize(size)) {
            AndroidView({ context ->
                MeasuringTwice(context).also {
                    window = it
                    it.addView(ComposeView(context).apply { setContent { Content(state) } })
                }
            }, Modifier.fillMaxSize())
        }
    }

    @Composable
    private fun Content(state: DocumentReaderState) {
        val modifier = Modifier.testTag("reader")
        when (part) {
            Part.Reader -> DocumentReader(
                document,
                font,
                modifier,
                state,
                style = style,
                contentInsets = WindowInsets(0)
            )

            Part.Note -> DocumentNote(document, note = 0, font, modifier, style = style)

            Part.Table -> DocumentTable(document, TextPosition(1, 0), font, modifier, style = style)
        }
    }

    @Test
    fun theTextIsLaidOutOnceForTheSizeThatIsPlaced() {
        val state = show()
        for (mode in ReaderMode.entries) {
            change {
                style = style.copy(mode = mode)
                typesetter.requests.clear()
            }
            composeRule.mainClock.advanceTimeBy(1_000)
            composeRule.waitForIdle()
            assertTrue("$mode: ${typesetter.requests.size}", typesetter.requests.size <= 1)
            assertEquals("$mode", 400, state.area.width)
            val measurements = window.measurements
            composeRule.mainClock.advanceTimeBy(1_000)
            composeRule.waitForIdle()
            assertEquals("$mode: Nothing asks for a measurement", measurements, window.measurements)
        }
        for (size in listOf(DpSize(700.dp, 300.dp), DpSize(700.dp, 200.dp), DpSize(400.dp, 800.dp))) {
            typesetter.requests.clear()
            change { this.size = size }
            assertEquals("$size", size.width.value.toInt(), state.area.width)
            assertEquals("$size", size.height.value.toInt(), state.area.height)
            assertTrue(
                "$size: ${typesetter.requests.size}",
                typesetter.requests.size <= 1
            )
        }
    }

    @Test
    fun aNoteAndATableAreLaidOutOnce() {
        part = Part.Note
        show()
        for (next in listOf(Part.Table, Part.Note)) {
            assertEquals("$part", 1, typesetter.requests.size)
            val measurements = window.measurements
            composeRule.mainClock.advanceTimeBy(1_000)
            composeRule.waitForIdle()
            assertEquals("$part: Nothing asks for a measurement", measurements, window.measurements)
            typesetter.requests.clear()
            change { part = next }
        }
    }
}
