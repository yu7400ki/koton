package me.yu7400ki.koton.aozora.reader

import java.io.File
import java.util.concurrent.CountDownLatch
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.FakeAozora
import me.yu7400ki.koton.aozora.network.Folder
import me.yu7400ki.koton.aozora.network.TextStore
import me.yu7400ki.koton.aozora.network.answer
import me.yu7400ki.koton.aozora.network.textZip
import me.yu7400ki.koton.compose.ReaderMode
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

private const val UPDATED = "2020-01-01"

/** The server answers the requests for the work [STALLED] only after [BooksTest.isAnswered]. */
private const val STALLED = "1"

@RunWith(RobolectricTestRunner::class)
class BooksTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val isAnswered = CountDownLatch(1)
    private val hasArrived = CompletableDeferred<Unit>()
    private val aozora by lazy { FakeAozora(directory.root) }
    private val folder by lazy { Folder(File(directory.root, "texts")) }
    private val books by lazy { Books(RuntimeEnvironment.getApplication(), TextStore(aozora.client(), folder), scope) }

    @Before
    fun startServer() {
        aozora.respond = { arrival ->
            if (arrival.path == "/$STALLED.zip") {
                hasArrived.complete(Unit)
                isAnswered.await()
            }
            answer(200, textZip("題\r\n作者\r\n\r\n本文${arrival.path}"))
        }
    }

    @After
    fun close() {
        isAnswered.countDown()
        scope.cancel()
        aozora.close()
    }

    /** Waits for less time than a request takes to fail without an answer. */
    private fun test(block: suspend CoroutineScope.() -> Unit) = runBlocking { withTimeout(10_000, block) }

    private suspend fun open(id: String, mode: ReaderMode = ReaderMode.VerticalPages) = books.open(
        WorkInfo(id, "題", "", "作者", "https://card", "https://www.aozora.gr.jp/$id.zip", UPDATED),
        mode,
        1f
    )

    private val paths get() = aozora.arrivals.map { it.path }

    @Test
    fun opensASavedWorkWhileAnotherOneIsFetched() = test {
        folder.write("2-$UPDATED.zip", textZip("題\r\n作者\r\n\r\n保存した本文"))
        val stalled = async { open(STALLED) }
        hasArrived.await()
        stalled.cancelAndJoin()
        val pages = open("2")
        assertEquals(ReaderMode.HorizontalScroll, open("2", ReaderMode.HorizontalScroll).mode)
        assertEquals("2", pages.work.id)
        assertEquals(listOf("/$STALLED.zip"), paths)
    }

    @Test
    fun fetchesTheNextWorkInPlaceOfOneThatNobodyWaitsFor() = test {
        val stalled = async { open(STALLED) }
        hasArrived.await()
        stalled.cancelAndJoin()
        assertEquals("2", open("2").work.id)
        assertEquals(listOf("/$STALLED.zip", "/2.zip"), paths)
    }

    @Test
    fun fetchesAWorkOnceThatIsOpenedAgain() = test {
        val first = async { open(STALLED) }
        hasArrived.await()
        first.cancelAndJoin()
        val second = async { open(STALLED) }
        val third = async { open(STALLED, ReaderMode.HorizontalScroll) }
        isAnswered.countDown()
        assertEquals(second.await().text.length, third.await().text.length)
        assertEquals(listOf("/$STALLED.zip"), paths)
    }
}
