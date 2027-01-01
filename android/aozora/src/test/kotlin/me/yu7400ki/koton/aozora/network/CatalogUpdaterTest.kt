package me.yu7400ki.koton.aozora.network

import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.ListRow
import me.yu7400ki.koton.aozora.catalog.SOSEKI
import me.yu7400ki.koton.aozora.catalog.convertedList
import me.yu7400ki.koton.aozora.catalog.listZip
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val JANUARY = "Thu, 01 Jan 2026 00:00:00 GMT"
private const val FEBRUARY = "Sun, 01 Feb 2026 00:00:00 GMT"
private const val MARCH = "Sun, 01 Mar 2026 00:00:00 GMT"
private const val HOUR = 60 * 60 * 1000L

@RunWith(RobolectricTestRunner::class)
class CatalogUpdaterTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val aozora by lazy { FakeAozora(directory.root) }
    private val files by lazy { File(directory.root, "catalog") }

    @After
    fun close() = aozora.close()

    private fun list(works: Int, missing: String? = null) =
        listZip((1..works).map { ListRow("$it", "題$it", "だい", SOSEKI) }, missing)

    private fun updater(
        bundled: ByteArray = convertedList(list(10), "\"january\"", JANUARY),
        folder: Folder = Folder(files)
    ) = CatalogUpdater(aozora.client(), folder, { bundled.inputStream() }, { aozora.time })

    private fun answerList(zip: ByteArray, lastModified: String = FEBRUARY) {
        aozora.respond = { answer(200, zip, "ETag" to "\"new\"", "Last-Modified" to lastModified) }
    }

    private val Catalog.size get() = works.size

    @Test
    fun replacesTheCatalogAndKeepsItForTheNextStart() = runBlocking {
        answerList(list(11))
        val updater = updater()
        assertEquals(10, updater.read().size)
        val new = updater.update(isRequested = false)!!
        assertEquals(11, new.size)
        assertSame(new, updater.read())
        assertEquals("\"january\"", aozora.arrivals.single().header("If-none-match"))
        assertEquals(JANUARY, aozora.arrivals.single().header("If-modified-since"))
        assertEquals("/index_pages/list_person_all_extended_utf8.zip", aozora.arrivals.single().path)

        aozora.respond = { answer(304) }
        val next = updater()
        assertEquals(11, next.read().size)
        assertNull(next.update(isRequested = true))
        assertEquals("\"new\"", aozora.arrivals.last().header("If-none-match"))
        assertEquals(FEBRUARY, aozora.arrivals.last().header("If-modified-since"))
    }

    @Test
    fun checksOnceADay() = runBlocking {
        aozora.respond = { answer(304) }
        updater().update(isRequested = false)
        aozora.time += 24 * HOUR - 1
        updater().update(isRequested = false)
        assertEquals(1, aozora.arrivals.size)
        updater().update(isRequested = true)
        assertEquals(2, aozora.arrivals.size)
        aozora.time += 24 * HOUR
        updater().update(isRequested = false)
        assertEquals(3, aozora.arrivals.size)
    }

    @Test
    fun checksAgainWhenTheLastCheckIsInTheFuture() = runBlocking {
        aozora.respond = { answer(304) }
        updater().update(isRequested = false)
        aozora.time -= HOUR
        updater().update(isRequested = false)
        assertEquals(2, aozora.arrivals.size)
    }

    @Test
    fun checksAgainAfterTheServerWasNotReached() = runBlocking {
        aozora.respond = { answer(500) }
        assertProblem(Problem.Unreachable) { updater().update(isRequested = false) }
        answerList(list(10))
        aozora.time += HOUR
        assertEquals(10, updater().update(isRequested = false)!!.size)
    }

    @Test
    fun checksOnceADayAlsoWhenTheServerLacksTheList() = runBlocking {
        val updater = updater()
        assertProblem(Problem.Unusable) { updater.update(isRequested = false) }
        assertNull(updater.update(isRequested = false))
        assertProblem(Problem.Unusable) { updater.update(isRequested = true) }
        assertEquals(2, aozora.arrivals.size)
    }

    @Test
    fun sendsOneRequestForChecksAtTheSameTime() = runBlocking {
        for (status in listOf(304, 404, 500)) {
            aozora.arrivals.clear()
            aozora.time += 48 * HOUR
            aozora.respond = {
                Thread.sleep(100)
                answer(status)
            }
            val updater = updater()
            (1..5).map { async(Dispatchers.Default) { runCatching { updater.update(isRequested = false) } } }.awaitAll()
            assertEquals("$status", 1, aozora.arrivals.size)
        }
    }

    @Test
    fun keepsTheCatalogWhenAnUpdateFails() = runBlocking {
        answerList(list(11))
        updater().update(isRequested = true)
        val whole = list(12)
        for (zip in listOf(whole.copyOf(whole.size / 2), "<html>".toByteArray(), list(12, "作品名"), list(9))) {
            answerList(zip, MARCH)
            assertProblem(Problem.Unusable) { updater().update(isRequested = true) }
            assertEquals(11, updater().read().size)
        }
        answerList(whole, MARCH)
        assertProblem(Problem.OutOfSpace) {
            updater(folder = Folder(files, ::fullDisk)).update(isRequested = true)
        }
        assertEquals(11, updater().read().size)
        // The app ended while it wrote the file.
        File(files, "catalog.tsv.gzip.part").writeText("unfinished")
        assertEquals(11, updater().read().size)
        assertEquals(12, updater().update(isRequested = true)!!.size)
    }

    @Test
    fun takesAListWithNineTenthsOfTheWorks() = runBlocking {
        answerList(list(9))
        assertEquals(9, updater().update(isRequested = true)!!.size)
    }

    @Test
    fun aNewerCatalogOfTheAppReplacesTheUpdatedOne() = runBlocking {
        answerList(list(11))
        updater().update(isRequested = true)
        assertEquals(11, updater(convertedList(list(10), lastModified = FEBRUARY)).read().size)
        assertEquals(10, updater(convertedList(list(10), lastModified = MARCH)).read().size)
    }

    @Test
    fun aCatalogThatCannotBeReadIsReplacedSoon() = runBlocking {
        answerList(list(11))
        updater().update(isRequested = true)
        File(files, "catalog.tsv.gzip").writeText("damaged")
        val updater = updater()
        assertEquals(10, updater.read().size)
        assertEquals(11, updater.update(isRequested = false)!!.size)
        assertEquals("\"january\"", aozora.arrivals.last().header("If-none-match"))
    }
}
