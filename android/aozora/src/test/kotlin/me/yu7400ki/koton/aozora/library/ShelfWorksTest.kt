package me.yu7400ki.koton.aozora.library

import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.TextPosition
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class ShelfWorksTest {
    private val context: Context = RuntimeEnvironment.getApplication()
    private val database = LibraryDatabase(context)
    private var time = 0L
    private val library =
        runBlocking { Library.read(database, CoroutineScope(Job()), Dispatchers.Unconfined, now = { ++time }) }

    @After
    fun close() = database.close()

    private fun work(id: String) = WorkInfo(id, "作品$id", "", "作者", "https://card", null, "")

    private fun read(id: String) {
        library.open(work(id))
        library.saveProgress(id, Place(TextPosition(1, 0), TextVersion("", 1), "", 0.5), length = 100)
    }

    /** Returns the IDs of the works in each part, where each work has the next one of its number. */
    private fun shown(hasNext: Boolean = true): List<List<String>> {
        val works = library.shelfWorks { id -> work("${id.toInt() + 1}").takeIf { hasNext } }
        return listOf(listOfNotNull(works.current), works.started, works.unread, works.finished).map { part ->
            part.map { it.work.id }
        }
    }

    @Test
    fun putsEachWorkOnTheShelfInOnePart() {
        for (id in 1..7) library.addToShelf(work("$id"))
        library.open(work("1"))
        library.finish("1")
        library.open(work("2"))
        library.finish("2")
        // It was closed before its first page was turned.
        library.open(work("3"))
        read("4")
        read("5")
        assertEquals(listOf(listOf("5"), listOf("4", "3"), listOf("7", "6"), listOf("2", "1")), shown())
    }

    @Test
    fun goesOnWithTheNextWorkAfterTheEndOfOne() {
        read("1")
        assertEquals("1", shown()[0].single())
        library.finish("1")
        assertEquals("2", shown()[0].single())
        read("2")
        library.finish("2")
        assertEquals("3", shown()[0].single())
    }

    @Test
    fun goesOnWhereTheNextWorkWasLeft() {
        read("2")
        read("1")
        library.finish("1")
        assertEquals(library.records["2"], library.shelfWorks { work("2") }.current)
    }

    @Test
    fun goesOnWithTheLastUnfinishedWorkWithoutANextOne() {
        read("1")
        read("2")
        read("3")
        library.finish("3")
        assertEquals("2", shown(hasNext = false)[0].single())
        library.finish("2")
        library.finish("1")
        assertNull(library.shelfWorks { null }.current)
    }

    @Test
    fun forgetsTheWorkThatLeftTheHistoryUnlessItIsOnTheShelf() {
        read("1")
        val undo = library.removeFromHistory(setOf("1"))
        assertEquals(emptyList<String>(), shown()[0])
        library.addToShelf(work("1"))
        assertEquals("1", shown()[0].single())
        library.removeFromShelf("1")
        undo()
        assertEquals("1", shown()[0].single())
    }
}
