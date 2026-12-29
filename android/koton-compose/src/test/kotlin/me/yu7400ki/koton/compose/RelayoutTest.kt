package me.yu7400ki.koton.compose

import org.junit.Assert.assertEquals
import org.junit.Test

/** Tests the decisions about layouts with conditions of a font size, a line height ratio, and a number of characters. */
class RelayoutTest {
    private data class Style(val size: Int, val ratio: Int = 17, val width: Int = 400) {
        val characters: Int = width / size
    }

    /** The conditions do not have the width of the screen, like those of a reader. */
    private data class Conditions(val size: Int, val ratio: Int, val characters: Int)

    private val Style.conditions get() = Conditions(size, ratio, characters)

    private fun outcome(shown: Style?, finished: Style, latest: Style, succeeded: Boolean = true): Outcome = outcomeOf(
        shown = shown?.conditions,
        finished = finished.conditions,
        latest = latest.conditions,
        latestInFinishedSize = latest.copy(size = finished.size).conditions,
        succeeded = succeeded
    )

    @Test
    fun aLayoutForTheLatestConditionsIsShown() {
        assertEquals(Outcome.Show, outcome(shown = null, finished = Style(20), latest = Style(20)))
        assertEquals(Outcome.Show, outcome(shown = Style(18), finished = Style(20), latest = Style(20)))
    }

    @Test
    fun aLayoutIsDiscardedWhenTheShownConditionsCameBack() {
        assertEquals(Outcome.Discard, outcome(shown = Style(18), finished = Style(20), latest = Style(18)))
        assertEquals(Outcome.Discard, outcome(shown = Style(18), finished = Style(18, 20), latest = Style(18)))
    }

    @Test
    fun aLayoutThatDiffersOnlyInTheFontSizeIsShown() {
        assertEquals(Outcome.Show, outcome(shown = Style(18), finished = Style(20), latest = Style(40)))
        assertEquals(Outcome.Show, outcome(shown = null, finished = Style(20), latest = Style(40)))
    }

    @Test
    fun aLayoutThatDiffersInMoreThanTheFontSizeIsDiscarded() {
        assertEquals(Outcome.Discard, outcome(shown = Style(18), finished = Style(20), latest = Style(20, 20)))
        assertEquals(Outcome.Discard, outcome(shown = null, finished = Style(20), latest = Style(40, 20)))
    }

    @Test
    fun aLayoutForAnotherWidthIsDiscardedAlsoWhenTheFontSizeDiffers() {
        assertEquals(Outcome.Discard, outcome(shown = Style(18), finished = Style(20), latest = Style(20, width = 800)))
        assertEquals(Outcome.Discard, outcome(shown = Style(18), finished = Style(20), latest = Style(40, width = 800)))
        // The numbers of characters are equal, but not in the same font size.
        assertEquals(Outcome.Discard, outcome(shown = Style(18), finished = Style(20), latest = Style(40, width = 819)))
    }

    @Test
    fun onlyAFailureForTheLatestConditionsIsShown() {
        fun failure(shown: Style?, finished: Style, latest: Style) = outcome(shown, finished, latest, succeeded = false)

        assertEquals(Outcome.Fail, failure(shown = null, finished = Style(20), latest = Style(20)))
        assertEquals(Outcome.Fail, failure(shown = Style(18), finished = Style(20), latest = Style(20)))
        assertEquals(Outcome.Discard, failure(shown = Style(18), finished = Style(20), latest = Style(40)))
        assertEquals(Outcome.Discard, failure(shown = Style(18), finished = Style(20), latest = Style(18)))
        assertEquals(Outcome.Discard, failure(shown = Style(18), finished = Style(20), latest = Style(20, 20)))
    }

    @Test
    fun theTextStaysUntilOtherConditionsOfTheSameContentAreReady() {
        assertEquals(Change.KeepText, changeOf(Style(20), Style(21), hasSameContent = true, hasFailed = false))
        assertEquals(Change.None, changeOf(Style(20), Style(20), hasSameContent = true, hasFailed = false))
    }

    @Test
    fun aReaderStartsOverForItsFirstConditionsAndForAnotherContent() {
        assertEquals(Change.StartOver, changeOf(null, Style(20), hasSameContent = true, hasFailed = false))
        assertEquals(Change.StartOver, changeOf(Style(20), Style(21), hasSameContent = false, hasFailed = false))
    }

    @Test
    fun onlyOtherConditionsEndAFailure() {
        assertEquals(Change.StartOver, changeOf(Style(20), Style(21), hasSameContent = true, hasFailed = true))
        assertEquals(Change.None, changeOf(Style(20), Style(20), hasSameContent = true, hasFailed = true))
    }
}
