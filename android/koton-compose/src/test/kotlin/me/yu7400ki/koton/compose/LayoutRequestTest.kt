package me.yu7400ki.koton.compose

import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.TextPosition
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Tests the lines that a reader gets in the width of its frame. */
@RunWith(RobolectricTestRunner::class)
class LayoutRequestTest {
    private val layouts = Layouts(Dispatchers.Unconfined)

    /** The numbers of characters of the lines, their left end, and the right end with what hangs from them. */
    private data class Lines(val characters: List<Int>, val left: Float, val right: Float)

    /** Returns the lines of text without punctuation but a full stop after [characters] characters. */
    private fun lines(
        mode: ReaderMode,
        characters: Int,
        width: Int,
        style: ReaderStyle = ReaderStyle(),
        stopAfter: Int = characters
    ): Lines {
        val document = Document.fromPlainText("あ".repeat(stopAfter) + "。" + "あ".repeat(3 * characters))
        val policy =
            object : ReaderFramePolicy {
                override fun Density.pageFrame(space: ReaderSpace) =
                    PageFrame(characters, 20, (space.width - characters * space.fontSize) / 2, 0f)

                override fun Density.scrollFrame(space: ReaderSpace) = ScrollFrame(characters, 0f)
            }
        val request =
            ReaderInput(
                document,
                TestFont(),
                style.copy(mode = mode, fontSize = 20.sp),
                policy,
                ReaderArea(width, 800),
                Density(1f)
            ).request
        val layout = runBlocking { layouts.layOut(request.conditions) }
        val rects = layout.rects(PositionRange(TextPosition.Start, document.end))
        return Lines(
            characters = layout.lines.map { it.range.end.offset - it.range.start.offset },
            left = request.left + rects.minOf { it.rect.left },
            right = request.left + rects.maxOf { it.rect.right }
        )
    }

    private val horizontalModes = listOf(ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)

    @Test
    fun aMarginOfHalfOfAnEmKeepsTheLinesAndTheirPlace() {
        for (mode in horizontalModes) {
            for (margin in listOf(10, 11, 40)) {
                val lines = lines(mode, characters = 10, width = 200 + 2 * margin)
                assertEquals("$mode", listOf(11, 10, 10, 10), lines.characters)
                assertEquals("$mode", margin.toFloat(), lines.left, 0.01f)
                assertEquals("$mode", margin + 210f, lines.right, 0.01f)
            }
        }
    }

    @Test
    fun linesWithoutHangingPunctuationHaveTheSameNumberOfCharactersInAnyMargin() {
        val styles = listOf(ReaderStyle(hangingPunctuation = false), ReaderStyle(alignment = TextAlignment.Start))
        for (mode in horizontalModes) {
            for (style in styles) {
                for (margin in listOf(0, 9, 10, 40)) {
                    // The character before the full stop goes to the next line with it.
                    val lines = lines(mode, characters = 10, width = 200 + 2 * margin, style)
                    assertEquals("$mode $style", listOf(9, 10, 10, 10), lines.characters.take(4))
                    assertEquals("$mode $style", margin.toFloat(), lines.left, 0.01f)
                    assertEquals("$mode $style", margin + 200f, lines.right, 0.01f)
                }
            }
        }
    }

    @Test
    fun scrolledLinesInANarrowerMarginAreOneCharacterShorter() {
        for (margin in listOf(0, 5, 9)) {
            val lines = lines(ReaderMode.HorizontalScroll, characters = 10, width = 200 + 2 * margin, stopAfter = 9)
            assertEquals(listOf(10, 9, 9, 9, 3), lines.characters)
            assertEquals(margin + 10f, lines.left, 0.01f)
            assertEquals(margin + 200f, lines.right, 0.01f)
        }
    }

    @Test
    fun aLineOfOneCharacterStaysInAnyMargin() {
        for (margin in listOf(0, 5, 10)) {
            val lines = lines(ReaderMode.HorizontalScroll, characters = 1, width = 20 + 2 * margin, stopAfter = 4)
            assertEquals(margin.toFloat(), lines.left, 0.01f)
            assertEquals(margin + if (margin < 10) 20f else 30f, lines.right, 0.01f)
        }
    }

    @Test
    fun notesHaveTheIndentOfTheirPlacementOrOfTheStyle() {
        fun indentOf(style: ReaderStyle) = ReaderInput(
            Document.fromPlainText("あ"),
            TestFont(),
            style,
            ReaderFramePolicy.Default,
            ReaderArea(400, 800),
            Density(1f)
        ).request.conditions.options.noteIndent
        for (placement in NotePlacement.entries) {
            val style = ReaderStyle(notePlacement = placement)
            assertEquals("$placement", if (placement == NotePlacement.PageEnd) 0f else 2f, indentOf(style), 0f)
            assertEquals("$placement", 1f, indentOf(style.copy(noteIndent = 1f)), 0f)
        }
    }
}
