package me.yu7400ki.koton.aozora.network

import java.util.concurrent.CountDownLatch
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class ServerTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val aozora by lazy { FakeAozora(directory.root) }

    @After
    fun close() = aozora.close()

    @Test
    fun takesOnlyAddressesOfAozoraBunko() {
        assertEquals("/cards/1/files/1.zip", ServerUrl.of("https://www.aozora.gr.jp/cards/1/files/1.zip")?.path)
        for (other in listOf(
            "http://www.aozora.gr.jp/1.zip",
            "https://aozora.gr.jp/1.zip",
            "https://www.aozora.gr.jp.example.com/1.zip",
            "https://user@www.aozora.gr.jp/1.zip",
            "https://www.aozora.gr.jp:8443/1.zip",
            "https://www.aozora.gr.jp@example.com/1.zip",
            "https://example.com/https://www.aozora.gr.jp/1.zip",
            "https://www.aozora.gr.jp",
            "not an address"
        )) {
            assertNull(other, ServerUrl.of(other))
        }
    }

    @Test
    fun tellsTheServerOnlyTheVersionOfTheApp() = runBlocking {
        aozora.respond = { answer(200, byteArrayOf(1, 2), "ETag" to "\"a\"", "Last-Modified" to "yesterday") }
        val response = aozora.client().get(url("/1.zip"), isUrgent = true)!!
        assertArrayEquals(byteArrayOf(1, 2), response.bytes)
        assertEquals("\"a\"" to "yesterday", response.etag to response.lastModified)
        val arrival = aozora.arrivals.single()
        assertEquals("aozora-by-koton/1.2", arrival.header("User-agent"))
        // `HttpURLConnection` adds the other ones.
        assertEquals(setOf("User-agent", "Accept-encoding", "Accept", "Host", "Connection"), arrival.headers.keys)
    }

    @Test
    fun doesNotFollowRedirects() = runBlocking {
        aozora.respond = { answer(302, headers = arrayOf("Location" to "/other")) }
        assertProblem(Problem.Unusable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        assertEquals(listOf("/1.zip"), aozora.arrivals.map { it.path })
    }

    @Test
    fun triesAgainAfterFailures() = runBlocking {
        aozora.respond = {
            when (aozora.arrivals.size) {
                1 -> answer(500)
                2 -> answerHalf(ByteArray(1000))
                else -> answer(200, byteArrayOf(1))
            }
        }
        assertEquals(1, aozora.client().get(url("/1.zip"), isUrgent = true)!!.bytes.size)
        assertEquals(listOf(2_000L, 8_000L), aozora.pauses)
    }

    @Test
    fun givesUpAfterThreeRequests() = runBlocking {
        aozora.respond = { answerHalf(ByteArray(1000)) }
        assertProblem(Problem.Unreachable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        assertEquals(3, aozora.arrivals.size)
    }

    @Test
    fun doesNotTryAgainWhatTheServerLacks() = runBlocking {
        assertProblem(Problem.Unusable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        assertEquals(1, aozora.arrivals.size)
    }

    @Test
    fun waitsAsLongAsTheServerAsks() = runBlocking {
        aozora.respond = {
            if (aozora.arrivals.size ==
                1
            ) {
                answer(503, headers = arrayOf("Retry-After" to "5"))
            } else {
                answer(200, byteArrayOf(1))
            }
        }
        aozora.client().get(url("/1.zip"), isUrgent = true)
        assertEquals(listOf(5_000L), aozora.pauses)
    }

    @Test
    fun sendsNothingBeforeTheTimeOfTheServer() = runBlocking {
        aozora.respond = { answer(429, headers = arrayOf("Retry-After" to "3600")) }
        assertProblem(Problem.Unreachable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        aozora.respond = { answer(200, byteArrayOf(1)) }
        aozora.time += 3_599_000
        // Another client stands for the next start of the app.
        val next = aozora.client(sleep = { throw AssertionError("The user waits for $it ms.") })
        aozora.time -= 60_000
        assertProblem(Problem.Unreachable) { next.get(url("/1.zip"), isUrgent = true) }
        assertEquals(1, aozora.arrivals.size)
        aozora.time += 61_000
        next.get(url("/1.zip"), isUrgent = true)
        assertEquals(2, aozora.arrivals.size)
    }

    @Test
    fun forgetsATimeOfAWrongClock() = runBlocking {
        aozora.respond = { answer(429, headers = arrayOf("Retry-After" to "3600")) }
        assertProblem(Problem.Unreachable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        aozora.time -= 365L * 24 * 60 * 60 * 1000
        aozora.respond = { answer(200, byteArrayOf(1)) }
        aozora.client().get(url("/1.zip"), isUrgent = true)
        assertEquals(2, aozora.arrivals.size)
    }

    @Test
    fun sendsNothingWithoutANetwork() = runBlocking {
        aozora.isOnline = false
        assertProblem(Problem.Offline) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        assertEquals(0, aozora.arrivals.size)
        assertEquals(emptyList<Long>(), aozora.pauses)
    }

    @Test
    fun refusesFilesThatAreTooLarge() = runBlocking {
        aozora.respond = { answer(200, ByteArray(MAX_RESPONSE + 1)) }
        assertProblem(Problem.Unusable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
    }

    @Test
    fun sendsOneRequestAtATimeWithASecondBetween() = runBlocking {
        aozora.respond = {
            Thread.sleep(100)
            it.end = System.nanoTime()
            answer(200, byteArrayOf(1))
        }
        val server = aozora.client(sleep = ::delay)
        (1..4).map { async(Dispatchers.Default) { server.get(url("/$it.zip"), isUrgent = false) } }.awaitAll()
        val gaps = aozora.arrivals.zipWithNext { a, b -> (b.start - a.end) / 1_000_000 }
        assertEquals(3, gaps.size)
        assertTrue("$gaps", gaps.all { it >= 1_000 })
    }

    @Test
    fun urgentRequestsComeFirstAndWithoutAPause() = runBlocking {
        val isStarted = CountDownLatch(1)
        val canEnd = CountDownLatch(1)
        aozora.respond = {
            isStarted.countDown()
            canEnd.await()
            it.end = System.nanoTime()
            answer(200, byteArrayOf(1))
        }
        val server = aozora.client(sleep = ::delay)
        launch(Dispatchers.Default) { server.get(url("/first.zip"), isUrgent = false) }
        isStarted.await()
        launch(Dispatchers.Default) { server.get(url("/shelf.zip"), isUrgent = false) }
        delay(100)
        launch(Dispatchers.Default) { server.get(url("/opened.zip"), isUrgent = true) }
        delay(100)
        assertEquals(1, aozora.arrivals.size)
        canEnd.countDown()
        coroutineContext.job.children.forEach { it.join() }
        assertEquals(listOf("/first.zip", "/opened.zip", "/shelf.zip"), aozora.arrivals.map { it.path })
        val (first, opened) = aozora.arrivals
        assertTrue((opened.start - first.end) / 1_000_000 < 900)
    }

    @Test
    fun otherRequestsWaitWhileAnUrgentOneIsTriedAgain() = runBlocking {
        aozora.respond = { arrival ->
            if (aozora.arrivals.size < 3) answer(500) else answer(200, arrival.path.toByteArray())
        }
        lateinit var server: Server
        server =
            aozora.client(
                sleep = { pause ->
                    if (pause == 2_000L) {
                        launch(Dispatchers.Default) { server.get(url("/shelf.zip"), isUrgent = false) }
                        delay(200)
                    }
                }
            )
        server.get(url("/opened.zip"), isUrgent = true)
        coroutineContext.job.children.forEach { it.join() }
        assertEquals(List(3) { "/opened.zip" } + "/shelf.zip", aozora.arrivals.map { it.path })
    }
}
