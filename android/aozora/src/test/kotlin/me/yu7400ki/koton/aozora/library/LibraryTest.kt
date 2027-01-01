package me.yu7400ki.koton.aozora.library

import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.catalog.ListRow
import me.yu7400ki.koton.aozora.catalog.RYUNOSUKE
import me.yu7400ki.koton.aozora.catalog.SOSEKI
import me.yu7400ki.koton.aozora.catalog.catalogOf
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

private val KOKORO = WorkInfo("1", "こころ", "", "夏目漱石", "https://card", "https://text", "2020-01-01")
private val BOTCHAN = WorkInfo("2", "坊っちゃん", "", "夏目漱石", "https://card", null, "")
private val FIRST = TextVersion("2020-01-01", 1)
private val SECOND = TextVersion("2021-01-01", 1)

@RunWith(RobolectricTestRunner::class)
class LibraryTest {
    private val context: Context = RuntimeEnvironment.getApplication()
    private val scope = CoroutineScope(Job())
    private val databases = ArrayList<LibraryDatabase>()
    private var time = 0L

    @After
    fun close() = databases.forEach { it.close() }

    /** Reads the library as the next start of the app does. */
    private fun library() = runBlocking {
        val database = LibraryDatabase(context).also(databases::add)
        Library.read(database, scope, Dispatchers.Unconfined, now = { ++time })
    }

    private fun place(offset: Int, version: TextVersion = FIRST, quote: String = "先生") =
        Place(TextPosition(3, offset), version, quote, 0.25)

    private fun Library.excerpts(work: WorkInfo) = bookmarksOf(work.id).map { it.excerpt }

    @Test
    fun keepsEverythingForTheNextStart() {
        val library = library()
        library.open(KOKORO)
        library.addToShelf(KOKORO)
        library.finish(KOKORO.id)
        library.saveProgress(KOKORO.id, place(7, quote = "𠮟る"), length = 100)
        library.addToShelf(BOTCHAN)
        val bookmark = library.addBookmark(KOKORO.id, place(8), "先生と")

        val next = library()
        val expected =
            Record(KOKORO, 2, 1, isInHistory = true, place(7, quote = "𠮟る"), length = 100, finishedAt = 3)
        assertEquals(mapOf("1" to expected, "2" to Record(BOTCHAN, shelvedAt = 4)), next.records)
        assertEquals(listOf(bookmark), next.bookmarksOf(KOKORO.id))
        assertEquals(6, next.addBookmark(KOKORO.id, place(9), "").createdAt)
        assertEquals(2, library().bookmarksOf(KOKORO.id).size)
    }

    @Test
    fun followsTheCatalogAndKeepsTheWorksThatLeftIt() {
        val library = library()
        library.open(KOKORO)
        library.saveProgress(KOKORO.id, place(7), length = 100)
        library.open(BOTCHAN)
        val catalog = catalogOf(ListRow(KOKORO.id, "心", "こころ", SOSEKI))
        library.update(catalog)

        val work = WorkInfo(catalog.work(KOKORO.id)!!, catalog)
        assertEquals("心", work.title)
        val expected =
            mapOf(
                KOKORO.id to Record(work, null, 1, isInHistory = true, place(7), length = 100),
                BOTCHAN.id to Record(BOTCHAN, null, 2, isInHistory = true)
            )
        assertEquals(expected, library.records)
        assertEquals(expected, library().records)
    }

    @Test
    fun ordersTheShelfAndTheHistoryByTheLatest() {
        val library = library()
        for (work in listOf(KOKORO, BOTCHAN)) {
            library.open(work)
            library.addToShelf(work)
        }
        library.open(KOKORO)
        assertEquals(listOf(BOTCHAN, KOKORO), library.shelf.map { it.work })
        assertEquals(listOf(KOKORO, BOTCHAN), library.history.map { it.work })
    }

    @Test
    fun removalsKeepThePlaceAndTheBookmarksAndCanBeUndone() {
        val library = library()
        library.open(KOKORO)
        library.addToShelf(KOKORO)
        library.saveProgress(KOKORO.id, place(7), length = 100)
        library.addBookmark(KOKORO.id, place(8), "先生と")
        val before = library.records
        val undoShelf = library.removeFromShelf(KOKORO.id)
        val undoHistory = library.removeFromHistory(setOf(KOKORO.id, "unknown"))
        for (shown in listOf(library, library())) {
            assertEquals(emptyList<Record>(), shown.shelf + shown.history)
            assertEquals(place(7), shown.records.getValue(KOKORO.id).place)
            assertEquals(listOf("先生と"), shown.excerpts(KOKORO))
        }
        undoShelf()
        undoHistory()
        assertEquals(before, library.records)
        assertEquals(before, library().records)
    }

    @Test
    fun undoesOnlyTheRemoval() {
        val library = library()
        library.addToShelf(KOKORO)
        val undo = library.removeFromShelf(KOKORO.id)
        library.saveProgress(KOKORO.id, place(7), length = 100)
        undo()
        assertEquals(place(7), library.shelf.single().place)
    }

    @Test
    fun bringsBookmarksBackAsTheyWere() {
        val library = library()
        val late = library.addBookmark(KOKORO.id, place(9), "後")
        val early = library.addBookmark(KOKORO.id, place(2), "前")
        library.addBookmark(BOTCHAN.id, place(1), "別の作品")
        assertEquals(listOf(early, late), library.bookmarksOf(KOKORO.id))
        val undo = library.removeBookmarks(listOf(early, late))
        assertEquals(emptyList<Bookmark>(), library().bookmarksOf(KOKORO.id))
        library.addBookmark(KOKORO.id, place(5), "新しい")
        undo()
        assertEquals(listOf("前", "新しい", "後"), library().excerpts(KOKORO))
        assertEquals(early, library().bookmarksOf(KOKORO.id).first())
        assertEquals(listOf("別の作品"), library().excerpts(BOTCHAN))
    }

    @Test
    fun knowsTheRemovedBookmarksUntilTheAppEnds() {
        val library = library()
        val bookmark = library.addBookmark(KOKORO.id, place(9), "後")
        library.removeBookmarks(listOf(bookmark))
        assertEquals(bookmark, library.bookmark(bookmark.id))
        assertFalse(library.hasBookmark(bookmark.id))
        assertNull(library().bookmark(bookmark.id))
        library.restoreBookmark(bookmark.id)
        library.restoreBookmark(bookmark.id)
        assertTrue(library.hasBookmark(bookmark.id))
        assertEquals(listOf(bookmark), library().bookmarksOf(KOKORO.id))
    }

    @Test
    fun readingAgainTakesTheNewValuesOfTheCatalogAndKeepsTheRest() {
        val library = library()
        library.addToShelf(KOKORO)
        library.saveProgress(KOKORO.id, place(7), length = 100)
        val changed = KOKORO.copy(title = "心", textUpdated = "2021-01-01")
        library.open(changed)
        assertEquals(Record(changed, 1, 2, true, place(7), 100), library().records.values.single())
    }

    @Test
    fun keepsWhatTheCatalogSaysOfAWork() {
        val catalog =
            catalogOf(
                ListRow("1", "こころ", "こころ", SOSEKI, subtitle = "上"),
                ListRow("1", "こころ", "こころ", RYUNOSUKE, "校訂者", subtitle = "上")
            )
        val work = catalog.work("1")!!
        val info = WorkInfo(work, catalog)
        assertEquals(WorkInfo("1", "こころ", "上", "夏目漱石", work.cardUrl, work.textUrl, work.textUpdated), info)
    }

    @Test
    fun writesLaterWhatCannotBeWritten() {
        val library = library()
        val database = databases.single().writableDatabase
        database.execSQL("CREATE TRIGGER full BEFORE INSERT ON records BEGIN SELECT RAISE(ABORT, 'full'); END")
        library.open(KOKORO)
        library.addToShelf(KOKORO)
        assertEquals(listOf(KOKORO), library.shelf.map { it.work })
        assertEquals(emptyMap<String, Record>(), library().records)
        library.writeAgain()
        assertTrue(library.hasUnwrittenChanges)
        database.execSQL("DROP TRIGGER full")
        library.writeAgain()
        assertFalse(library.hasUnwrittenChanges)
        assertEquals(library.records, library().records)
    }

    @Test
    fun findsThePlacesInAnotherVersion() = runBlocking {
        val library = library()
        val sentences = List(100) { "第${it}の文です。" }
        val first = BookText(FIRST, sentences)
        library.open(KOKORO)
        library.saveProgress(KOKORO.id, first.placeAt(TextPosition(50, 0)), first.length)
        library.addBookmark(KOKORO.id, first.placeAt(TextPosition(10, 1)), "十")
        library.addBookmark(KOKORO.id, first.placeAt(TextPosition(98, 0)), "九十八")

        // The end is lost, and comes back in the third version.
        library.moveTo(KOKORO.id, BookText(SECOND, listOf("序。", "") + sentences.take(80)))
        val record = library().records.getValue(KOKORO.id)
        assertEquals(TextPosition(52, 0) to SECOND, record.place!!.position to record.place.version)
        val moved = library().bookmarksOf(KOKORO.id).map { it.place }
        assertEquals(TextPosition(12, 1), moved[0].position)
        assertEquals(listOf(SECOND, SECOND), moved.map { it.version })
        assertEquals(first.placeAt(TextPosition(98, 0)).quote, moved[1].quote)

        val third = TextVersion("2021-01-01", 2)
        library.moveTo(KOKORO.id, BookText(third, listOf("序。") + sentences))
        val positions = library().bookmarksOf(KOKORO.id).map { it.place.position }
        assertEquals(listOf(TextPosition(11, 1), TextPosition(99, 0)), positions)
        assertNull(library().records.getValue(KOKORO.id).finishedAt)
    }
}
