package me.yu7400ki.koton.compose

import kotlin.math.abs
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val EXACT = 1e-6

class TextStripTest {
    private val view =
        StripView(height = 600, topCover = 40, bottomCover = 60, endCover = 60, beginning = 100)

    /**
     * [count] lines of [characters] each in paragraphs of 100 characters. A line starts [pitch] times the [size] of the
     * characters below the one before, and has a band of [size] above it. The lines in [annotated] have outer
     * annotations. Those of [heights] are as high as given there and have no band.
     */
    private fun lines(
        count: Int,
        size: Double = 20.0,
        characters: Int = 10,
        pitch: Double = 1.7,
        annotated: Set<Int> = emptySet(),
        heights: Map<Int, Double> = emptyMap()
    ): StripLines {
        val tops = DoubleArray(count)
        for (line in 1 until count) tops[line] = tops[line - 1] + (heights[line - 1] ?: size) + (pitch - 1) * size
        val starts = List(count) { TextPosition(it * characters / 100, it * characters % 100) }
        return StripLines(
            count = count,
            startOf = starts::get,
            lineOf = { position -> starts.indexOfLast { it <= position }.coerceAtLeast(0) },
            bands = DoubleArray(count) { if (it in heights) tops[it] else tops[it] - size },
            tops = tops,
            bottoms = DoubleArray(count) { tops[it] + (heights[it] ?: size) },
            hasOuterAnnotations = { it in annotated }
        )
    }

    private fun strip(count: Int = 100, end: Int? = 600, view: StripView = this.view) =
        TextStrip(lines(count), end, view)

    private fun TextStrip.topOfLine(line: Int) =
        topOf(StripAnchor.LineStart(TextPosition(line / 10, line % 10 * 10), 40))

    private fun TextStrip.pageAfter(top: Double) = top + pageDistance(top, forward = true)

    private fun TextStrip.pageBefore(top: Double) = top + pageDistance(top, forward = false)

    @Test
    fun aLineIsOpenedBelowTheReadingEdgeWithoutTheLineBefore() {
        val strip = strip()
        val top = strip.topOf(StripAnchor.LineStart(TextPosition(2, 5), 40))

        // The characters of line 19 end at 19 * 34 + 20.
        assertEquals(19 * 34.0 + 20, top + 40, EXACT)
        assertEquals(TextPosition(2, 0), strip.positionAt(top))
        assertEquals(20, strip.readableLines(top).first)
    }

    @Test
    fun aFlingEndsWhereALineStarts() {
        val strip = strip()
        val line = { index: Int -> strip.topOfLine(index) }

        assertEquals(line(30), strip.flingEnd(line(20) + 5, line(30) + 10), EXACT)
        assertEquals(line(31), strip.flingEnd(line(20) + 5, line(30) + 20), EXACT)
        assertEquals(line(21), strip.flingEnd(line(20), line(20) + 3), EXACT)
        assertEquals(line(19), strip.flingEnd(line(20), line(20) - 3), EXACT)
        assertEquals(line(20), strip.flingEnd(line(20), line(20) + 3, continues = true), EXACT)
        assertEquals(line(20), strip.flingEnd(line(20) + 5, line(20) + 2), EXACT)
    }

    @Test
    fun aFlingGoesOnAtTheBeginningAndInTheSection() {
        val strip = strip()
        val end = strip.sectionStart - 600 + 60.0

        assertEquals(-300.0, strip.flingEnd(200.0, -300.0), EXACT)
        assertEquals(-100.0, strip.flingEnd(-20.0, -95.0), EXACT)
        assertEquals(end + 7, strip.flingEnd(end - 300, end + 7), EXACT)
        assertEquals(end + 5000, strip.flingEnd(end, end + 5000), EXACT)
    }

    @Test
    fun aLineIsOpenedWithItsOuterAnnotations() {
        val strip = TextStrip(lines(100, annotated = setOf(20)), 600, view)
        val outer = strip.topOfLine(20)

        assertEquals(20 * 34.0 - 20 - 40, outer, EXACT)
        assertEquals(TextPosition(2, 0), strip.positionAt(outer))
        assertEquals(TextPosition(1, 90), strip.positionAt(outer - 1))
        assertEquals(24 * 34.0 + 20 - 40, strip.topOfLine(25), EXACT)
    }

    @Test
    fun theAnnotationsOfALineFarFromTheOneBeforeAreBelowTheReadingEdge() {
        val strip = TextStrip(lines(100, pitch = 2.5), 600, view)

        assertEquals(20 * 50.0 - 20 - 40, strip.topOfLine(20), EXACT)
    }

    @Test
    fun aShortTextIsAtItsEndOnlyWhenItIsScrolledAway() {
        val short = strip(count = 3)
        assertFalse(short.isAtEnd(short.tops.start))
        assertFalse(short.isAtEnd(short.sectionStart - 41.0))
        assertTrue(short.isAtEnd(short.sectionStart - 40.0))
        // Nothing is left to scroll away when the section is already at the cover.
        val covered = strip(count = 1, view = view.copy(sectionCover = 200))
        assertEquals(covered.tops.start, covered.tops.endInclusive, EXACT)
        assertFalse(covered.isAtEnd(covered.tops.endInclusive))

        val long = strip()
        assertTrue(long.isAtEnd(long.sectionStart - 300.0))
        assertFalse(long.isAtEnd(long.sectionStart - 301.0))
    }

    @Test
    fun theFirstLineIsOpenedWithTheSpaceAboveIt() {
        val strip = strip()

        assertEquals(-100.0, strip.topOf(StripAnchor.LineStart(TextPosition(0, 3), 40)), EXACT)
        assertEquals(-100.0, strip.topOf(StripAnchor.Beginning), EXACT)
        assertEquals(StripAnchor.Beginning, strip.anchorAt(-100.0))
        assertEquals(TextPosition(0, 0), strip.positionAt(-100.0))
    }

    @Test
    fun aLineIsReadUntilItsCharactersAreAboveTheReadingEdge() {
        val strip = strip()
        val start = strip.topOfLine(10)

        assertEquals(TextPosition(1, 0), strip.positionAt(start + 33))
        assertEquals(TextPosition(1, 10), strip.positionAt(start + 34))
        assertEquals(TextPosition(0, 90), strip.positionAt(start - 1))
    }

    @Test
    fun theLineAtTheReadingEdgeStaysThereInAnotherLayout() {
        val anchor = strip().anchorAt(1000.0)
        val larger = TextStrip(lines(count = 200, size = 40.0, characters = 5), 600, view)

        assertEquals(strip().positionAt(1000.0), larger.positionAt(larger.topOf(anchor)))
        assertEquals(1000.0, strip().topOf(anchor), EXACT)
    }

    @Test
    fun theHiddenPartOfALineKeepsItsRatio() {
        val before = strip()
        val after = TextStrip(lines(count = 100, size = 40.0), 600, view)

        val hidden = before.anchorAt(before.topOfLine(20) + 17)
        assertEquals(after.topOfLine(20) + 34, after.topOf(hidden), EXACT)
    }

    @Test
    fun aLineStaysInItsPlaceWhenTheReadingEdgeMoves() {
        val anchor = strip().anchorAt(1000.0)

        assertEquals(1000.0, strip(view = view.copy(topCover = 108)).topOf(anchor), EXACT)
        val opened = strip(view = view.copy(topCover = 108)).topOf(StripAnchor.LineStart(TextPosition(2, 0), 108))
        assertEquals(strip().topOfLine(20) - 68, opened, EXACT)
    }

    @Test
    fun theSectionStaysWhenItIsInTheMiddle() {
        val strip = strip()
        val top = strip.sectionStart - 200.0
        assertTrue(strip.isAtEnd(top))

        val anchor = strip.anchorAt(top)
        assertEquals(top, strip.topOf(anchor), EXACT)
        val longer = strip(300)
        assertEquals(longer.sectionStart - 200.0, longer.topOf(anchor), EXACT)
        val higher = strip(view = view.copy(height = 1000))
        assertTrue(higher.isAtEnd(higher.topOf(anchor)))
    }

    @Test
    fun theSectionGoesUpToTheCover() {
        for ((cover, top) in listOf(0 to 0.0, 32 to 32.0, 500 to 299.0)) {
            for (count in listOf(5, 100)) {
                // The section after 5 lines is 256 pixels below the top at the beginning.
                if (count == 5 && cover == 500) continue
                val strip = strip(count, view = view.copy(sectionCover = cover))
                assertEquals(strip.sectionStart - top, strip.tops.endInclusive, EXACT)
                assertEquals(strip.tops.endInclusive, strip.topOf(StripAnchor.End), EXACT)
                assertEquals(top.toInt(), strip.leastSectionTop)
                assertEquals(301..600 - top.toInt(), strip.sectionHeights)
                assertTrue(strip.isAtEnd(strip.tops.endInclusive))
            }
        }
        // The section after a line is higher up at the beginning.
        assertEquals(120, strip(count = 1, view = view.copy(sectionCover = 150)).leastSectionTop)
    }

    @Test
    fun aLowSectionIsReachedByTheMiddleOfTheScreen() {
        val strip = strip(end = 10)

        assertEquals(strip.sectionStart - 299.0, strip.tops.endInclusive, EXACT)
        assertTrue(strip.isAtEnd(strip.tops.endInclusive))
    }

    @Test
    fun aSectionThatFillsTheScreenHidesTheText() {
        for (count in listOf(3, 100)) {
            val strip = strip(count, end = 10, view = view.copy(endFillsScreen = true))
            val top = strip.topOf(StripAnchor.End)
            assertEquals(strip.sectionStart.toDouble(), top, EXACT)
            assertTrue(strip.isAtEnd(top))
        }
    }

    @Test
    fun aTextWithoutASectionEndsAboveTheRestCover() {
        val strip = strip(end = null, view = view.copy(restCover = 80))

        assertEquals(strip.sectionStart - 520.0, strip.tops.endInclusive, EXACT)
        assertFalse(strip.isAtEnd(strip.tops.endInclusive))
        assertTrue(strip.showsTextEnd(strip.tops.endInclusive))
    }

    @Test
    fun theTextEndsWhenTheLastLineIsAboveTheCover() {
        val strip = strip()
        val end = strip.sectionStart - 540.0

        assertTrue(strip.showsTextEnd(end))
        assertFalse(strip.showsTextEnd(end - 1))
        assertEquals(100, strip.percentAt(end))
        assertEquals(99, strip.percentAt(end - 1))
        assertEquals(0, strip.percentAt(-100.0))
        assertEquals(50, strip.percentAt((end - 100) / 2))
    }

    @Test
    fun thePositionInTheSectionIsAPlaceBeforeIt() {
        val strip = strip()

        assertEquals(strip.positionAt(strip.sectionStart - 540.0), strip.positionAt(strip.tops.endInclusive))
    }

    @Test
    fun aTextThatFitsTheScreenIsReadAtOnce() {
        val strip = strip(count = 5)

        assertEquals(1, strip.stopCount)
        assertEquals(100, strip.percentAt(-100.0))
        assertEquals(-100.0, strip.tops.start, EXACT)
    }

    @Test
    fun aJumpToAStopShowsItsPercentage() {
        for (count in listOf(20, 37, 100, 1000)) {
            val strip = strip(count)
            for (stop in 0 until strip.stopCount) {
                val top = strip.topOf(StripAnchor.LineStart(strip.positionOfStop(stop), 40))
                assertEquals(stop, strip.stopAt(top))
                assertEquals(strip.percentOfStop(stop), strip.percentAt(top))
                assertEquals(stop, strip.stopAt(Math.round(top).toDouble()))
            }
            assertEquals(0, strip.percentOfStop(0))
            assertEquals(100, strip.percentOfStop(strip.stopCount - 1))
            assertTrue(strip.percentOfStop(strip.stopCount - 2) < 100)
        }
    }

    @Test
    fun aPlaceBetweenStopsBelongsToTheNearestOne() {
        val strip = strip()
        val top = strip.topOf(StripAnchor.LineStart(strip.positionOfStop(20), 40))

        assertEquals(20, strip.stopAt(top + 16))
        assertEquals(21, strip.stopAt(top + 18))
        assertEquals(strip.stopCount - 1, strip.stopAt(strip.tops.endInclusive))
    }

    @Test
    fun pagesFollowEachOtherWithoutMissingALine() {
        val strip = strip()
        var top = -100.0
        var next = 0
        while (!strip.showsTextEnd(top)) {
            val shown = strip.readableLines(top)
            assertEquals(next, shown.first)
            next = shown.last + 1
            top = strip.pageAfter(top)
        }
        assertEquals(next, strip.readableLines(top).first)
        while (top > -100.0) {
            val first = strip.readableLines(top).first
            top = strip.pageBefore(top)
            assertTrue(strip.readableLines(top).last >= first - 1)
        }
        assertEquals(0.0, strip.pageDistance(-100.0, forward = false), EXACT)
    }

    @Test
    fun pagesShowEveryPartOfALineThatIsHigherThanTheScreen() {
        val strip = TextStrip(lines(100, heights = mapOf(20 to 1300.0, 21 to 480.0)), 600, view)
        val clear = 600.0 - 60 - 40

        for (forward in listOf(true, false)) {
            var top = if (forward) -100.0 else strip.sectionStart - 540.0
            val shown = mutableListOf(top)
            while (if (forward) !strip.showsTextEnd(top) else top > -100.0) {
                val distance = strip.pageDistance(top, forward)
                assertTrue("$distance at $top", if (forward) distance > 0 else distance < 0)
                // Nothing is between the two screens.
                if (top > -100.0) assertTrue("$distance at $top", abs(distance) <= clear + EXACT)
                top += distance
                shown += top
            }
            assertTrue(shown.any { strip.positionAt(it) == TextPosition(2, 0) })
            assertTrue(shown.any { 21 in strip.readableLines(it) })
        }
    }

    @Test
    fun aFlingEndsInsideOfALineThatIsHigherThanTheScreen() {
        val strip = TextStrip(lines(100, heights = mapOf(20 to 1300.0)), 600, view)
        val start = strip.topOfLine(20)

        assertEquals(start + 400, strip.flingEnd(start, start + 400), EXACT)
        assertEquals(strip.topOfLine(22), strip.flingEnd(start, strip.topOfLine(22) + 3), EXACT)
    }

    @Test
    fun noLineIsReadableInTheSection() {
        val strip = strip()
        val start = strip.sectionStart.toDouble()

        assertTrue(strip.readableLines(start).isEmpty())
        assertEquals(500.0, strip.pageDistance(start, forward = true), EXACT)
        assertTrue(strip.pageDistance(start, forward = false) < 0)
    }

    @Test
    fun everyLineIsOpenedWithAnySpaceBetweenTheLines() {
        for (pitch in listOf(1.0, 1.6, 1.8, 2.0, 2.1)) {
            val strip = TextStrip(lines(100, pitch = pitch), 600, view)
            for (stop in 1 until strip.stopCount - 1) {
                val position = strip.positionOfStop(stop)
                val top = strip.topOf(StripAnchor.LineStart(position, 40))
                assertEquals("$pitch", position, strip.positionAt(top))
                assertEquals("$pitch", stop, strip.stopAt(top))
                val next = strip.pageAfter(top)
                assertEquals("$pitch", strip.readableLines(top).last + 1, strip.readableLines(next).first)
            }
        }
    }

    @Test
    fun aLineStaysAtTheReadingEdgeWhenTheSpaceBetweenTheLinesChanges() {
        val pitches = listOf(1.6, 1.8, 2.0, 2.1)
        val position = TextPosition(4, 0)
        for (annotated in listOf(emptySet(), setOf(40), setOf(41), setOf(40, 41))) {
            val strips = pitches.map { TextStrip(lines(100, pitch = it, annotated = annotated), 600, view) }
            for ((from, before) in strips.withIndex()) {
                val start = before.topOf(StripAnchor.LineStart(position, 40))
                val end = before.topOf(StripAnchor.LineStart(TextPosition(4, 10), 40))
                for (part in listOf(0.0, 0.25, 0.5, 0.75, 0.8, 0.85, 0.9, 0.95, 0.97)) {
                    val top = start + (end - start) * part
                    assertEquals(position, before.positionAt(top))
                    for ((to, after) in strips.withIndex()) {
                        val name = "$annotated, ${pitches[from]} to ${pitches[to]}, $part"
                        val moved = after.topOf(before.anchorAt(top))
                        assertEquals(name, position, after.positionAt(moved))
                        assertEquals(name, position, before.positionAt(before.topOf(after.anchorAt(moved))))
                    }
                }
            }
        }
    }

    @Test
    fun theLinesNeedNotBeInTheOrderOfTheirPositions() {
        // The lines of paragraph 50 are between those of the others.
        val starts = List(100) { if (it in 40..49) TextPosition(50, it - 40) else TextPosition(it / 10, it % 10) }
        val tops = DoubleArray(100) { it * 34.0 }
        val lines =
            StripLines(
                count = 100,
                startOf = starts::get,
                lineOf = starts::indexOf,
                bands = DoubleArray(100) { tops[it] - 20 },
                tops = tops,
                bottoms = DoubleArray(100) { tops[it] + 20 }
            )
        val strip = TextStrip(lines, 600, view)
        for (line in listOf(38, 39, 40, 45, 49, 50, 70)) {
            val top = strip.topOf(StripAnchor.LineStart(starts[line], 40))
            assertEquals(starts[line], strip.positionAt(top))
            assertEquals(line, strip.readableLines(top).first)
            assertEquals(line, strip.stopAt(top))
            assertEquals(top + 5, strip.topOf(strip.anchorAt(top + 5)), EXACT)
        }
    }

    @Test
    fun aPlaceIsAfterAStopInTheOrderOfTheLines() {
        fun stopAt(position: TextPosition, isAtEnd: Boolean = false) =
            ReaderStop(position, MoveCause.User, isForward = false, percent = 0, isTextEndShown = false, isAtEnd)
        val note = TextPosition(9, 0)
        val lines = mapOf(TextPosition(1, 0) to 0, TextPosition(1, 2) to 0, note to 1, TextPosition(2, 0) to 2)
        assertTrue(Place(TextPosition(2, 0)).isAfter(stopAt(note), lines::get))
        assertFalse(Place(note).isAfter(stopAt(TextPosition(2, 0)), lines::get))
        assertTrue(Place(TextPosition(1, 2)).isAfter(stopAt(TextPosition(1, 0)), lines::get))
        assertFalse(Place(note).isAfter(stopAt(note), lines::get))
        assertTrue(Place(note, isAtEnd = true).isAfter(stopAt(TextPosition(2, 0)), lines::get))
        assertFalse(Place(TextPosition(2, 0)).isAfter(stopAt(note, isAtEnd = true), lines::get))
        assertTrue(Place(TextPosition(2, 0)).isAfter(stopAt(note)) { null }.not())
    }

    @Test
    fun aFirstLineThatIsHigherThanTheScreenIsReadByScreens() {
        for (view in listOf(view, view.copy(beginning = 0), view.copy(beginning = view.topCover))) {
            val strip = TextStrip(lines(100, heights = mapOf(0 to 1300.0)), 600, view)
            val beginning = -view.beginning.toDouble()
            val clear = 600.0 - 60 - 40
            var top = beginning
            var screens = 0
            while (strip.positionAt(top) == TextPosition.Start) {
                val next = strip.pageAfter(top)
                assertTrue("$next after $top", next > top && next <= top + clear + EXACT)
                top = next
                screens += 1
            }
            assertTrue("$screens", screens in 3..4)
            while (top > beginning) {
                val next = strip.pageBefore(top)
                assertTrue("$next before $top", next < top && next >= top - clear - EXACT)
                top = next
            }
        }
    }

    @Test
    fun theFirstLineCanStartBelowTheWholeCover() {
        val hidden = view.copy(topCover = 0, fullTopCover = 150)
        val strip = strip(view = hidden)
        // The band of the first line is 20 pixels high.
        assertEquals(-170.0, strip.tops.start, EXACT)
        assertEquals(-100.0, strip.firstLineTop, EXACT)
        assertEquals(-170.0, strip(view = hidden.copy(topCover = 150)).firstLineTop, EXACT)
        assertEquals(strip(view = view).tops.endInclusive, strip.tops.endInclusive, EXACT)
        assertEquals(-100.0, strip(view = view.copy(fullTopCover = 80)).tops.start, EXACT)
        for (top in listOf(-170.0, -130.0, -100.0)) {
            assertEquals(TextPosition.Start, strip.positionAt(top))
            assertEquals(0, strip.percentAt(top))
            assertEquals(0, strip.stopAt(top))
            assertEquals(top, strip.topOf(strip.anchorAt(top)), EXACT)
            assertEquals(0.0, strip.pageDistance(top, forward = false), EXACT)
            assertEquals(-140.0, strip.flingEnd(top, -140.0), EXACT)
        }
        val shown = strip(view = view.copy(topCover = 150, fullTopCover = 150))
        assertEquals(-170.0, shown.flingEnd(0.0, -165.0), EXACT)
        assertEquals(-70.0, shown.pageDistance(-100.0, forward = false), EXACT)
        assertEquals(0, shown.stopAt(-100.0))
        // A larger place at the beginning takes the text with it.
        val taller = TextStrip(lines(100), 600, hidden.copy(beginning = 200))
        assertEquals(-200.0, taller.topOf(strip.anchorAt(-130.0)), EXACT)
    }
}
