package me.yu7400ki.koton.aozora.reader

import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.aozora.library.FONT_SIZES
import me.yu7400ki.koton.aozora.library.Spacing
import me.yu7400ki.koton.compose.PageFrame
import me.yu7400ki.koton.compose.ReaderSpace
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private val FOOT = 16.dp

class BookFramesTest {
    private val density = Density(2f)
    private val phone = 412 to 892
    private val landscape = 892 to 412
    private val tablet = 1280 to 800
    private val windows = listOf(phone, landscape, 320 to 480, 800 to 1280, tablet)

    private fun space(window: Pair<Int, Int>, mode: WritingMode, spacing: Spacing, size: Int) = ReaderSpace(
        mode,
        window.first * 2f,
        window.second * 2f,
        insetLeft = 0f,
        insetTop = 48f,
        insetRight = 0f,
        insetBottom = 48f,
        fontSize = size * 2f,
        lineHeight = size * 2f * spacing.lineHeightRatio(mode == WritingMode.VerticalRl)
    )

    private fun page(window: Pair<Int, Int>, mode: WritingMode, spacing: Spacing, size: Int = 20): PageFrame =
        with(BookFramePolicy(spacing, FOOT)) { density.pageFrame(space(window, mode, spacing, size)) }

    private fun PageFrame.lineLength(size: Int) = (characters * columns + columnGap * (columns - 1)) * size * 2f

    @Test
    fun keepsThePageBetweenTheEdges() {
        for (window in windows) {
            for (mode in WritingMode.entries) {
                for (spacing in Spacing.entries) {
                    for (size in FONT_SIZES) {
                        val space = space(window, mode, spacing, size)
                        val frame = page(window, mode, spacing, size)
                        val block = (frame.lines - 1) * space.lineHeight + space.fontSize
                        val isVertical = mode == WritingMode.VerticalRl
                        val width = if (isVertical) block else frame.lineLength(size)
                        val height = if (isVertical) frame.lineLength(size) else block
                        val name = "$window $mode $spacing $size: ${frame.characters}x${frame.lines}x${frame.columns}"
                        assertTrue(name, frame.characters >= 1 && frame.lines >= 1)
                        assertEquals(name, space.width, frame.left * 2 + width, 0.1f)
                        // The bookmark hangs 10 dp below the edge at the top.
                        assertTrue(name, frame.top >= 48 + 10 * 2)
                        assertTrue(name, frame.top + height <= space.height - 48 - FOOT.value * 2)
                        assertTrue(name, frame.characters <= 45)
                    }
                }
            }
        }
    }

    @Test
    fun changesThePageWithEachMargin() {
        for (window in windows) {
            for (mode in WritingMode.entries) {
                for (size in listOf(14, 20, 26)) {
                    val (narrow, standard, wide) =
                        Spacing.entries.map { spacing ->
                            // The choice of the margins does not change the distance between the lines.
                            val space = space(window, mode, Spacing.Standard, size)
                            val frame = with(BookFramePolicy(spacing, FOOT)) { density.pageFrame(space) }
                            if (mode == WritingMode.VerticalRl) frame.lines else frame.characters * frame.columns
                        }
                    assertTrue("$window $mode $size: $narrow, $standard, $wide", narrow >= standard && standard > wide)
                }
            }
        }
    }

    @Test
    fun dividesLongLines() {
        assertEquals(1, page(phone, WritingMode.VerticalRl, Spacing.Standard).columns)
        assertEquals(1, page(phone, WritingMode.HorizontalTb, Spacing.Standard).columns)
        assertEquals(2, page(800 to 1280, WritingMode.VerticalRl, Spacing.Standard).columns)
        assertEquals(2, page(tablet, WritingMode.HorizontalTb, Spacing.Standard).columns)
    }

    @Test
    fun leavesRoomForABookmarkBesideScrolledText() {
        for (window in windows) {
            for (size in FONT_SIZES) {
                val space = space(window, WritingMode.HorizontalTb, Spacing.Narrow, size)
                val frame = with(BookFramePolicy(Spacing.Narrow, FOOT)) { density.scrollFrame(space) }
                val left = (space.width - frame.characters * space.fontSize) / 2
                assertTrue("$window $size: $left", left >= 14 * 2)
            }
        }
    }
}
