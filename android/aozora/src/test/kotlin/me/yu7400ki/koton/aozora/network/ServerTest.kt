package me.yu7400ki.koton.aozora.network

import com.sun.net.httpserver.HttpExchange
import java.io.IOException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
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

private const val MINUTE = 60 * 1000L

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
        assertProblem(Problem.Unreachable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        assertEquals(listOf("/1.zip"), aozora.arrivals.map { it.path })
    }

    @Test
    fun sendsOnlyWhatTheUserWaitsForInTheTenMinutesAfterAFailure() = runBlocking {
        val failures =
            listOf<HttpExchange.() -> Unit>(
                { answer(500) },
                { answer(429) },
                { answer(403) },
                { answer(302, headers = arrayOf("Location" to "/other")) },
                { answerHalf(ByteArray(1000)) }
            )
        for (isUrgent in listOf(true, false)) {
            for (respond in failures) {
                aozora.arrivals.clear()
                aozora.respond = { respond() }
                assertProblem(Problem.Unreachable) { aozora.client().get(url("/1.zip"), isUrgent) }
                aozora.respond = { answer(200, byteArrayOf(1)) }
                // Another client stands for the next start of the app.
                val next = aozora.client()
                aozora.time += 10 * MINUTE - 1
                assertProblem(Problem.Unreachable) { next.get(url("/2.zip"), isUrgent = false) }
                next.get(url("/3.zip"), isUrgent = true)
                aozora.time += 1
                next.get(url("/4.zip"), isUrgent = false)
                assertEquals(listOf("/1.zip", "/3.zip", "/4.zip"), aozora.arrivals.map { it.path })
            }
        }
    }

    @Test
    fun anotherNetworkEndsOnlyTheStopAfterAFailedConnection() = runBlocking {
        val refused: HttpExchange.() -> Unit = { answer(403) }
        val failed: HttpExchange.() -> Unit = { answerHalf(ByteArray(1000)) }
        for ((failures, isOver) in listOf(
            listOf(failed) to true,
            listOf(refused) to false,
            listOf(refused, failed) to false,
            listOf(failed, refused) to false
        )) {
            for (isNextStart in listOf(false, true)) {
                aozora.time += 10 * MINUTE
                var server = aozora.client()
                for (respond in failures) {
                    aozora.respond = { respond() }
                    assertProblem(Problem.Unreachable) { server.get(url("/1.zip"), isUrgent = true) }
                }
                if (isNextStart) server = aozora.client()
                aozora.arrivals.clear()
                aozora.respond = { answer(200, byteArrayOf(1)) }
                assertProblem(Problem.Unreachable) { server.get(url("/2.zip"), isUrgent = false) }
                server.onNetworkAvailable()
                if (isOver) {
                    server.get(url("/3.zip"), isUrgent = false)
                } else {
                    assertProblem(Problem.Unreachable) { server.get(url("/3.zip"), isUrgent = false) }
                }
                assertEquals(if (isOver) listOf("/3.zip") else emptyList(), aozora.arrivals.map { it.path })
            }
        }
    }

    @Test
    fun stopsAgainWhenTheConnectionAlsoFailsInAnotherNetwork() = runBlocking {
        aozora.respond = { answerHalf(ByteArray(1000)) }
        val server = aozora.client()
        repeat(3) {
            repeat(3) { assertProblem(Problem.Unreachable) { server.get(url("/1.zip"), isUrgent = false) } }
            server.onNetworkAvailable()
        }
        assertEquals(3, aozora.arrivals.size)
    }

    @Test
    fun goesOnAfterAFileThatTheServerLacksAndWithoutANetwork() = runBlocking {
        val server = aozora.client()
        assertProblem(Problem.Unusable) { server.get(url("/1.zip"), isUrgent = false) }
        aozora.isOnline = false
        assertProblem(Problem.Offline) { server.get(url("/2.zip"), isUrgent = false) }
        aozora.isOnline = true
        aozora.respond = { answer(200, byteArrayOf(1)) }
        server.get(url("/3.zip"), isUrgent = false)
        assertEquals(listOf("/1.zip", "/3.zip"), aozora.arrivals.map { it.path })
    }

    @Test
    fun endsACancelledRequestAtOnce() = runBlocking {
        val isAnswered = CountDownLatch(1)
        aozora.respond = { arrival ->
            if (arrival.path == "/1.zip") isAnswered.await()
            answer(200)
        }
        val client = aozora.client()
        val cancelled = launch(Dispatchers.Default) { client.get(url("/1.zip"), isUrgent = true) }
        while (aozora.arrivals.isEmpty()) delay(10)
        cancelled.cancel()
        // The time is shorter than that until the first request fails without an answer. The end is no failure either.
        withTimeout(10_000) { client.get(url("/2.zip"), isUrgent = false) }
        assertEquals(listOf("/1.zip", "/2.zip"), aozora.arrivals.map { it.path })
        isAnswered.countDown()
    }

    @Test
    fun refusesALargeFileBeforeItIsSent() = runBlocking {
        val sent = AtomicInteger()
        aozora.respond = {
            sendResponseHeaders(200, MAX_RESPONSE + 1L)
            try {
                repeat(MAX_RESPONSE / 1024) {
                    responseBody.write(ByteArray(1024))
                    sent.incrementAndGet()
                }
            } catch (_: IOException) {
                // The client closed the connection.
            }
        }
        assertProblem(Problem.Unusable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        assertTrue("$sent KB", sent.get() < MAX_RESPONSE / 1024 / 2)
    }

    @Test
    fun readsFilesOfAnyLengthUpToTheLargest() = runBlocking {
        // The length 0 stands for an unknown one.
        for ((length, size) in listOf(0L to 1000, 0L to MAX_RESPONSE, MAX_RESPONSE.toLong() to MAX_RESPONSE)) {
            aozora.respond = {
                sendResponseHeaders(200, length)
                responseBody.write(ByteArray(size))
            }
            assertEquals(size, aozora.client().get(url("/1.zip"), isUrgent = true)!!.bytes.size)
        }
        aozora.respond = {
            sendResponseHeaders(200, 0)
            responseBody.write(ByteArray(MAX_RESPONSE + 1))
        }
        assertProblem(Problem.Unusable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
    }

    @Test
    fun sendsNothingBeforeTheTimeOfTheServer() = runBlocking {
        aozora.respond = { answer(429, headers = arrayOf("Retry-After" to "3600")) }
        assertProblem(Problem.Unreachable) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        aozora.respond = { answer(200, byteArrayOf(1)) }
        aozora.time += 3_599_000
        // Another client stands for the next start of the app.
        val next = aozora.client()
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
        // Even a time less than a day ahead is wrong when the server asked for an hour.
        aozora.time -= 2 * 60 * MINUTE
        aozora.respond = { answer(200, byteArrayOf(1)) }
        aozora.client().get(url("/1.zip"), isUrgent = true)
        aozora.client().get(url("/1.zip"), isUrgent = false)
        assertEquals(3, aozora.arrivals.size)
    }

    @Test
    fun sendsNothingWithoutANetwork() = runBlocking {
        aozora.isOnline = false
        assertProblem(Problem.Offline) { aozora.client().get(url("/1.zip"), isUrgent = true) }
        assertEquals(0, aozora.arrivals.size)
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
}
