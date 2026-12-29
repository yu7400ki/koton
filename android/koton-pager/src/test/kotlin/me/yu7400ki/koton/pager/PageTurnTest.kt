package me.yu7400ki.koton.pager

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class PageTurnTest {
    private fun page(index: Int) = Place(index, isAtEnd = false)

    @Test
    fun placesTheChapterEndPageAfterTheLastPage() {
        assertEquals(page(0), placeAt(0, 3))
        assertEquals(page(2), placeAt(2, 3))
        assertEquals(Place(2, isAtEnd = true), placeAt(3, 3))
        assertEquals(2, page(2).indexIn(3))
        assertEquals(3, Place(2, isAtEnd = true).indexIn(3))
        assertEquals(2, page(9).within(3, hasEnd = true).indexIn(3))
    }

    @Test
    fun aPlaceWaitsForPagesAndIsTheNearestOneAmongThem() {
        assertEquals(page(5), page(5).within(0, hasEnd = true))
        assertEquals(page(5), page(5).within(0, hasEnd = false))
        assertEquals(page(5), page(5).within(6, hasEnd = false))
        assertEquals(page(2), Place(2, isAtEnd = true).within(3, hasEnd = false))
        assertEquals(Place(4, isAtEnd = true), Place(2, isAtEnd = true).within(5, hasEnd = null))
    }

    @Test
    fun theEndIsAfterEveryPage() {
        val end = Place(4, isAtEnd = true)
        assertTrue(end.isAfter(page(4)))
        assertFalse(page(9).isAfter(end))
        assertFalse(end.isAfter(end))
        assertTrue(page(3).isAfter(page(2)))
        assertFalse(page(2).isAfter(page(2)))
    }

    @Test
    fun turnsToTheNearestPageAfterASlowDrag() {
        assertEquals(3, pageAfterDrag(from = 3, start = 3f, position = 3.4f, velocity = 0f, flingVelocity = 400f))
        assertEquals(4, pageAfterDrag(from = 3, start = 3f, position = 3.6f, velocity = 0f, flingVelocity = 400f))
        assertEquals(2, pageAfterDrag(from = 3, start = 3f, position = 2.4f, velocity = 0f, flingVelocity = 400f))
    }

    @Test
    fun turnsOnePageAfterAFastDragInItsDirection() {
        assertEquals(4, pageAfterDrag(from = 3, start = 3f, position = 3.1f, velocity = 900f, flingVelocity = 400f))
        assertEquals(2, pageAfterDrag(from = 3, start = 3f, position = 2.9f, velocity = -900f, flingVelocity = 400f))
        assertEquals(4, pageAfterDrag(from = 3, start = 3f, position = 3.99f, velocity = 90_000f, flingVelocity = 400f))
        assertEquals(4, pageAfterDrag(from = 3, start = 3f, position = 3.1f, velocity = 400f, flingVelocity = 400f))
        assertEquals(3, pageAfterDrag(from = 3, start = 3f, position = 3.1f, velocity = 399f, flingVelocity = 400f))
    }

    @Test
    fun staysOnThePageWhenAFastDragTurnsBack() {
        assertEquals(3, pageAfterDrag(from = 3, start = 3f, position = 3.7f, velocity = -900f, flingVelocity = 400f))
        assertEquals(3, pageAfterDrag(from = 3, start = 3f, position = 2.3f, velocity = 900f, flingVelocity = 400f))
    }

    @Test
    fun turnsFromThePageThatAnUnfinishedTurnMovesTo() {
        assertEquals(5, pageAfterDrag(from = 4, start = 3.5f, position = 3.8f, velocity = 900f, flingVelocity = 400f))
        assertEquals(3, pageAfterDrag(from = 4, start = 3.8f, position = 3.5f, velocity = -900f, flingVelocity = 400f))
        assertEquals(3, pageAfterDrag(from = 4, start = 3.8f, position = 2.1f, velocity = 0f, flingVelocity = 400f))
    }

    @Test
    fun startsATurnAtMostOnePageBeforeItsTarget() {
        assertEquals(3f, pageTurnStart(position = 3f, target = 4))
        assertEquals(3.4f, pageTurnStart(position = 3.4f, target = 4))
        assertEquals(4f, pageTurnStart(position = 3.4f, target = 5))
        assertEquals(3.4f, pageTurnStart(position = 3.4f, target = 3))
        assertEquals(3f, pageTurnStart(position = 4.4f, target = 2))
    }

    @Test
    fun theModuleNeedsNoNativeLibrary() {
        for (name in listOf("com.sun.jna.Native", "me.yu7400ki.koton.Document")) {
            assertThrows(ClassNotFoundException::class.java) { Class.forName(name) }
        }
    }
}
