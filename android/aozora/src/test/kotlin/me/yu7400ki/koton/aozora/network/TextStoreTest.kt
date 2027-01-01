package me.yu7400ki.koton.aozora.network

import com.sun.net.httpserver.HttpExchange
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.LibraryDatabase
import me.yu7400ki.koton.aozora.library.WorkInfo
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

private const val TEN_MINUTES = 10 * 60 * 1000L

@RunWith(RobolectricTestRunner::class)
class TextStoreTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val aozora by lazy { FakeAozora(directory.root) }
    private val texts by lazy { File(directory.root, "texts") }

    @After
    fun close() = aozora.close()

    private fun store(folder: Folder = Folder(texts)) = TextStore(aozora.client(), folder)

    private fun source(workId: String, updated: String = "2020-01-01") =
        TextSource.of(workId, updated, "https://www.aozora.gr.jp/$workId.zip")!!

    private suspend fun library(shelf: List<String>, history: List<String>): Library {
        val context = RuntimeEnvironment.getApplication()
        context.deleteDatabase("library.db")
        val work = { id: String -> WorkInfo(id, "題", "", "作家", "https://card", null, "") }
        return LibraryDatabase(context).use { database ->
            Library.read(database, CoroutineScope(Job()), Dispatchers.Unconfined).apply {
                shelf.forEach { addToShelf(work(it)) }
                history.forEach { open(work(it)) }
            }
        }
    }

    private fun OpenedText.text() = String(files.text)

    @Test
    fun readsASavedTextWithoutANetwork() = runBlocking {
        aozora.respond = { answer(200, textZip("本文")) }
        assertNull(store().open(source("1")).problem)
        assertEquals(listOf("1-2020-01-01.zip"), texts.list()!!.toList())
        aozora.isOnline = false
        assertEquals("本文", store().open(source("1")).text())
        assertEquals(1, aozora.arrivals.size)
    }

    @Test
    fun readsASavedTextWithoutARequest() = runBlocking {
        val store = store()
        assertNull(store.openSaved("1"))
        aozora.respond = { answer(200, textZip("本文")) }
        store.save(source("1"))
        store.save(source("2"))
        assertEquals("本文", store.openSaved("1")!!.text())
        assertEquals(2L * textZip("本文").size, store.savedSize)
        File(texts, "1-2020-01-01.zip").writeText("damaged")
        assertNull(store.openSaved("1"))
        assertEquals(setOf("2"), store.saved.keys)
        assertEquals(textZip("本文").size.toLong(), store.savedSize)
        assertEquals(store.savedSize, store().savedSize)
        assertEquals(2, aozora.arrivals.size)
    }

    @Test
    fun readsTheLargestTextAndTheImages() = runBlocking {
        val image = byteArrayOf(1, 2, 3)
        aozora.respond = {
            answer(
                200,
                zipOf("a.txt" to "短い".toByteArray(), "b/c.TXT" to "長い本文".toByteArray(), "b/fig1.png" to image)
            )
        }
        val opened = store().open(source("1"))
        assertEquals("長い本文", opened.text())
        assertArrayEquals(image, opened.files.image("fig1.png"))
        assertNull(opened.files.image("fig2.png"))
    }

    @Test
    fun namesOfAnArchiveDoNotLeaveTheFolder() = runBlocking {
        aozora.respond = { answer(200, zipOf("../../out.txt" to byteArrayOf(1), "../fig.png" to byteArrayOf(2))) }
        store().open(source("1"))
        assertEquals(
            listOf("1-2020-01-01.zip"),
            directory.root.walk().filter { it.isFile }.map { it.name }.toList()
        )
    }

    @Test
    fun takesOnlySourcesWhoseNamesAreSafe() {
        val url = "https://www.aozora.gr.jp/1.zip"
        assertNull(TextSource.of("../1", "2020-01-01", url))
        assertNull(TextSource.of("1", "2020-01-01/..", url))
        assertNull(TextSource.of("1", "2020-01-01", "https://example.com/1.zip"))
        assertNull(TextSource.of("1", "", null))
    }

    @Test
    fun keepsTheSavedTextWhenANewerOneFails() = runBlocking {
        aozora.respond = { answer(200, textZip("前の本文")) }
        store().save(source("1"))
        val newer = source("1", "2021-01-01")
        val whole = textZip("新しい本文".repeat(100))
        // A byte in the middle of the compressed content differs.
        val damaged = whole.copyOf().also { it[60] = (it[60] + 1).toByte() }
        for (respond in listOf<HttpExchange.() -> Unit>(
            { answerHalf(whole) },
            { answer(200, whole.copyOf(whole.size / 2)) },
            { answer(200, damaged) },
            { answer(200, "<html>".toByteArray()) },
            { answer(200, zipOf("fig.png" to byteArrayOf(1))) },
            { answer(404) }
        )) {
            aozora.time += TEN_MINUTES
            aozora.respond = { respond() }
            assertFails { store().save(newer) }
            assertEquals("前の本文", store().open(newer).text())
        }
        aozora.respond = { answer(200, whole) }
        aozora.time += TEN_MINUTES
        assertProblem(Problem.OutOfSpace) { store(Folder(texts, ::fullDisk)).save(newer) }
        assertEquals("前の本文", store().open(newer).text())
        assertEquals(listOf("1-2020-01-01.zip"), texts.list()!!.toList())
    }

    @Test
    fun aNewerTextTakesThePlaceOfTheOlderOne() = runBlocking {
        aozora.respond = { answer(200, textZip("${aozora.arrivals.size}")) }
        val store = store()
        store.save(source("1"))
        store.save(source("11"))
        val newer = source("1", "2021-01-01")
        assertEquals("1", store.open(newer).text())
        store.save(newer)
        assertEquals("3", store.open(newer).text())
        store.save(source("1"))
        assertEquals(3, aozora.arrivals.size)
        assertEquals(mapOf("1" to "2021-01-01", "11" to "2020-01-01"), store.saved)
        assertEquals(setOf("1-2021-01-01.zip", "11-2020-01-01.zip"), texts.list()!!.toSet())
    }

    @Test
    fun showsAnOpenedTextThatCannotBeSaved() = runBlocking {
        aozora.respond = { answer(200, textZip("本文")) }
        val store = store(Folder(texts, ::fullDisk))
        val opened = store.open(source("1"))
        assertEquals("本文", opened.text())
        assertEquals(Problem.OutOfSpace, opened.problem)
        assertEquals(emptyMap<String, String>(), store.saved)
    }

    @Test
    fun sendsOneRequestForATextThatTheServerDoesNotSend() = runBlocking {
        aozora.respond = { answer(304) }
        withTimeout(10_000) {
            assertProblem(Problem.NotSaved) { store().open(source("1")) }
        }
        assertEquals(1, aozora.arrivals.size)
    }

    @Test
    fun fetchesADamagedFileAgain() = runBlocking {
        texts.mkdirs()
        File(texts, "1-2020-01-01.zip").writeText("damaged")
        aozora.respond = { answer(200, textZip("本文")) }
        assertEquals("本文", store().open(source("1")).text())
        assertEquals(mapOf("1" to "2020-01-01"), store().saved)
    }

    @Test
    fun deletesTheTextsOfOtherWorksAndUnfinishedFiles() = runBlocking {
        aozora.respond = { answer(200, textZip("本文")) }
        val store = store()
        for (id in listOf("1", "2", "12")) store.save(source(id))
        File(texts, "1-2020-01-01.zip.part").writeText("unfinished")
        store.deleteUnused(library(shelf = listOf("1"), history = listOf("12")))
        assertEquals(setOf("1-2020-01-01.zip", "12-2020-01-01.zip"), texts.list()!!.toSet())
        store.deleteUnshelved(library(shelf = listOf("1"), history = listOf("12")))
        assertEquals(listOf("1-2020-01-01.zip"), texts.list()!!.toList())
        assertEquals(setOf("1"), store.saved.keys)
    }

    @Test
    fun refusesAnArchiveWithTooMuchContent() = runBlocking {
        aozora.respond = {
            answer(200, zipOf("a.txt" to ByteArray(MAX_CONTENT / 2), "b.txt" to ByteArray(MAX_CONTENT / 2 + 1)))
        }
        assertProblem(Problem.Unusable) { store().open(source("1")) }
        assertProblem(Problem.Unusable) { store().save(source("1")) }
    }

    /** Runs the downloads of the shelf with the works that [ids] returns. */
    private suspend fun withShelf(store: TextStore, ids: () -> List<String>, block: suspend (ShelfDownloads) -> Unit) {
        val job = Job()
        try {
            withTimeout(20_000) {
                block(ShelfDownloads(CoroutineScope(job + Dispatchers.Unconfined), store) { ids().map(::source) })
            }
        } finally {
            job.cancel()
        }
    }

    private suspend fun waitUntil(condition: () -> Boolean) {
        while (!condition()) delay(10)
    }

    @Test
    fun savesTheShelfAndTriesWhatIsDamagedOnlyOnce() = runBlocking {
        aozora.respond = { if (it.path == "/2.zip") answer(404) else answer(200, textZip("本文")) }
        val store = store()
        store.save(source("1"))
        withShelf(store, { listOf("1", "2", "3") }) { downloads ->
            downloads.resume()
            waitUntil { store.saved.size == 2 }
            delay(100)
            assertNull(downloads.problem)
            downloads.resume()
            delay(100)
        }
        assertEquals(listOf("/1.zip", "/2.zip", "/3.zip"), aozora.arrivals.map { it.path })
    }

    @Test
    fun stopsAfterAFailureAndGoesOnTenMinutesLater() = runBlocking {
        for (status in listOf(302, 403, 429, 503)) {
            aozora.arrivals.clear()
            aozora.respond = { answer(status) }
            val store = store()
            val ids = mutableListOf("$status", "${status}1")
            withShelf(store, { ids }) { downloads ->
                downloads.resume()
                waitUntil { downloads.problem == Problem.Unreachable }
                ids += "${status}2"
                downloads.saveNew()
                downloads.resume()
                waitUntil { downloads.problem == Problem.Unreachable }
                assertEquals(1, aozora.arrivals.size)
                aozora.respond = { answer(200, textZip("本文")) }
                aozora.time += TEN_MINUTES
                downloads.resume()
                waitUntil { store.saved.keys.containsAll(ids) }
            }
        }
    }

    @Test
    fun stopsForTenMinutesWhenTheDeviceIsFull() = runBlocking {
        aozora.respond = { answer(200, textZip("本文")) }
        withShelf(store(Folder(texts, ::fullDisk)), { listOf("1", "2") }) { downloads ->
            repeat(2) {
                downloads.resume()
                waitUntil { downloads.problem == Problem.OutOfSpace }
            }
        }
        // Another store stands for the next start of the app.
        val server = aozora.client()
        server.onNetworkAvailable()
        val next = TextStore(server, Folder(texts))
        withShelf(next, { listOf("1", "2") }) { downloads ->
            downloads.resume()
            waitUntil { downloads.problem != null }
            assertEquals(Problem.OutOfSpace, downloads.problem)
        }
        assertEquals(1, aozora.arrivals.size)
    }

    @Test
    fun goesOnWithAnotherNetwork() = runBlocking {
        for (isDuringRequest in listOf(true, false)) {
            aozora.time += TEN_MINUTES
            aozora.arrivals.clear()
            texts.deleteRecursively()
            val canFail = CountDownLatch(1)
            aozora.respond = {
                if (aozora.arrivals.size == 1) {
                    canFail.await(20, TimeUnit.SECONDS)
                    answerHalf(ByteArray(1000))
                } else {
                    answer(200, textZip("本文"))
                }
            }
            val server = aozora.client()
            val store = TextStore(server, Folder(texts))
            withShelf(store, { listOf("1", "2") }) { downloads ->
                val switch = {
                    server.onNetworkAvailable()
                    downloads.resume()
                }
                downloads.resume()
                waitUntil { aozora.arrivals.size == 1 }
                if (isDuringRequest) switch()
                canFail.countDown()
                if (!isDuringRequest) {
                    waitUntil { downloads.problem == Problem.Unreachable }
                    switch()
                }
                waitUntil { store.saved.size == 2 }
                assertNull(downloads.problem)
            }
            assertEquals(listOf("/1.zip", "/1.zip", "/2.zip"), aozora.arrivals.map { it.path })
        }
    }

    @Test
    fun savesWorksThatAreAddedDuringADownload() = runBlocking {
        val store = store()
        val ids = java.util.concurrent.CopyOnWriteArrayList(listOf("1"))
        aozora.respond = {
            Thread.sleep(200)
            answer(200, textZip("本文"))
        }
        withShelf(store, { ids }) { downloads ->
            downloads.saveNew()
            waitUntil { aozora.arrivals.size == 1 }
            ids += "2"
            downloads.saveNew()
            waitUntil { store.saved.size == 2 }
        }
        assertEquals(2, aozora.arrivals.size)
    }

    @Test
    fun savesTheShelfAfterACancelledOpening() = runBlocking {
        val isAnswered = CountDownLatch(1)
        aozora.respond = {
            if (aozora.arrivals.size == 1) isAnswered.await()
            answer(200, textZip("本文"))
        }
        val store = store()
        withShelf(store, { listOf("1", "2") }) { downloads ->
            val opening = launch(Dispatchers.Default) { store.open(source("1")) }
            waitUntil { aozora.arrivals.size == 1 }
            downloads.resume()
            opening.cancel()
            waitUntil { store.saved.size == 2 }
            assertNull(downloads.problem)
        }
        isAnswered.countDown()
    }

    @Test
    fun doesNotFetchATextThatWasOpenedInTheMeantime() = runBlocking {
        aozora.respond = { answer(200, textZip("本文")) }
        lateinit var store: TextStore
        store =
            TextStore(
                aozora.client(sleep = { store.open(source("1")) }),
                Folder(texts)
            )
        store.save(source("2"))
        store.save(source("1"))
        assertEquals(listOf("/2.zip", "/1.zip"), aozora.arrivals.map { it.path })
    }

    /** Opens the work `1` while its download for the shelf waits for the server, and [end]s this download. */
    private suspend fun CoroutineScope.openDuringADownload(
        store: TextStore,
        download: HttpExchange.() -> Unit,
        end: suspend (Job) -> Unit = {}
    ): OpenedText {
        val canAnswer = CountDownLatch(1)
        aozora.respond = {
            if (aozora.arrivals.size == 1) {
                canAnswer.await(20, TimeUnit.SECONDS)
                download()
            } else {
                answer(200, textZip("開いた本文"))
            }
        }
        val saving =
            launch {
                try {
                    store.save(source("1"))
                } catch (_: FetchException) {
                    // The opening fetches the text.
                }
            }
        waitUntil { aozora.arrivals.size == 1 }
        val opening = async { store.open(source("1")) }
        delay(100)
        end(saving)
        canAnswer.countDown()
        return withTimeout(10_000) { opening.await() }
    }

    @Test
    fun usesTheTextOfADownloadThatHasNotEnded() = runBlocking {
        // The check of the large file takes some time between the answer and the saved text.
        val archive = zipOf("a.txt" to "保存した本文".toByteArray(), "b.png" to ByteArray(MAX_CONTENT - 100))
        val opened = openDuringADownload(store(), { answer(200, archive) })
        assertEquals("保存した本文", opened.text())
        assertEquals(1, aozora.arrivals.size)
    }

    @Test
    fun fetchesATextWhoseDownloadFails() = runBlocking {
        val isFull = AtomicBoolean(true)
        val folder = Folder(texts) { if (isFull.getAndSet(false)) fullDisk(it) else FileOutputStream(it) }
        val text = textZip("保存した本文")
        for ((store, download) in listOf<Pair<TextStore, HttpExchange.() -> Unit>>(
            store() to { answer(404) },
            store() to { answer(200, "<html>".toByteArray()) },
            store(folder) to { answer(200, text) }
        )) {
            val opened = openDuringADownload(store, download)
            assertEquals("開いた本文", opened.text())
            assertNull(opened.problem)
            assertEquals(2, aozora.arrivals.size)
            aozora.arrivals.clear()
            texts.deleteRecursively()
        }
    }

    @Test
    fun fetchesATextWhoseDownloadIsCancelled() = runBlocking {
        val opened = openDuringADownload(store(), { answer(404) }, end = { it.cancelAndJoin() })
        assertEquals("開いた本文", opened.text())
        assertEquals(2, aozora.arrivals.size)
    }

    @Test
    fun fetchesATextThatARequestBeforeInTheQueueDidNotSave() = runBlocking {
        val canAnswer = CountDownLatch(1)
        val archive = zipOf("a.txt" to "本文".toByteArray(), "b.png" to ByteArray(MAX_CONTENT - 100))
        aozora.respond = {
            if (it.path == "/2.zip") canAnswer.await(20, TimeUnit.SECONDS)
            answer(200, archive)
        }
        val isFull = AtomicBoolean(true)
        val store = store(
            Folder(texts) {
                if (it.name.startsWith("1-") && isFull.getAndSet(false)) fullDisk(it) else FileOutputStream(it)
            }
        )
        val other = async { store.open(source("2")) }
        waitUntil { aozora.arrivals.size == 1 }
        val openings = List(2) { async { store.open(source("1")) } }
        delay(100)
        canAnswer.countDown()
        other.await()
        assertEquals(setOf(Problem.OutOfSpace, null), openings.awaitAll().map { it.problem }.toSet())
        assertEquals(listOf("/2.zip", "/1.zip", "/1.zip"), aozora.arrivals.map { it.path })
    }

    @Test
    fun opensAnotherWorkWhileOneIsFetched() = runBlocking {
        val store = store()
        aozora.respond = { answer(200, textZip("別の本文")) }
        store.save(source("2"))
        aozora.arrivals.clear()
        openDuringADownload(store, { answer(200, textZip("保存した本文")) }, end = {
            assertEquals("別の本文", withTimeout(5_000) { store.open(source("2")) }.text())
        })
        assertEquals(1, aozora.arrivals.size)
    }

    private inline fun assertFails(block: () -> Unit) {
        try {
            block()
        } catch (_: FetchException) {
            return
        }
        throw AssertionError("Expected a failure.")
    }
}
