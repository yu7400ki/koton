package me.yu7400ki.koton.aozora.ui

import androidx.compose.runtime.saveable.SaverScope
import org.junit.Assert.assertEquals
import org.junit.Test

class NavigatorTest {
    private val person = Screen(ScreenKind.Person, "000148")
    private val work = Screen(ScreenKind.Work, "000773")
    private val navigator = Navigator(Tab.Discover)

    @Test
    fun restoresTheScreensOfAllTabs() {
        val series = Screen(ScreenKind.Series, "A/B")
        navigator.open(person)
        navigator.open(series)
        navigator.select(Tab.History)
        navigator.open(work)
        val saved = with(Navigator.Saver) { SaverScope { true }.save(navigator) }!!
        val restored = Navigator.Saver.restore(saved)!!
        assertEquals(Tab.History, restored.tab)
        assertEquals(work, restored.screen)
        assertEquals(listOf(Tab.Discover.root, person, series), restored.stack(Tab.Discover))
    }

    @Test
    fun keepsTheScreensOfATabUntilItIsSelectedAgain() {
        navigator.open(person)
        navigator.select(Tab.Shelf)
        navigator.select(Tab.Discover)
        assertEquals(person, navigator.screen)
        navigator.select(Tab.Discover)
        assertEquals(Tab.Discover.root, navigator.screen)
    }

    @Test
    fun goesBackToTheShelfAfterTheLastScreen() {
        navigator.open(person)
        navigator.back()
        assertEquals(Tab.Discover.root, navigator.screen)
        navigator.back()
        assertEquals(Tab.Shelf.root, navigator.screen)
    }

    @Test
    fun opensAScreenOnceForTwoTaps() {
        navigator.open(person)
        navigator.open(person)
        navigator.back()
        assertEquals(Tab.Discover.root, navigator.screen)
    }
}
