package me.yu7400ki.koton.aozora.network

import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URI
import java.net.URISyntaxException
import java.net.URL
import java.time.DateTimeException
import java.time.Instant
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** The server of Aozora Bunko. */
internal const val ORIGIN = "https://www.aozora.gr.jp"

/** An address on the server of Aozora Bunko. */
@JvmInline
value class ServerUrl private constructor(val path: String) {
    companion object {
        /** Returns the address, or null when [text] is on another server or is not an address. */
        fun of(text: String): ServerUrl? = try {
            URI(text).rawPath?.takeIf { it.startsWith('/') && text == ORIGIN + it }?.let(::ServerUrl)
        } catch (_: URISyntaxException) {
            null
        }
    }
}

/** Why a text or the list could not be fetched or saved. */
enum class Problem {
    /** The device has no network. */
    Offline,

    /** The server cannot be reached, fails, refuses the request, or asks to wait. */
    Unreachable,

    /** The server has no such file, or the file is damaged or too large. */
    Unusable,

    /** The device has too little free space to save the file. */
    OutOfSpace,

    /** The file cannot be saved for another reason. */
    NotSaved
}

class FetchException(val problem: Problem, message: String, cause: Throwable? = null) : Exception(message, cause)

class Response(val bytes: ByteArray, val etag: String, val lastModified: String)

/**
 * Sends the requests to Aozora Bunko, one at a time. It sends each only once. A cancelled one ends at once.
 *
 * @param version the version of the app, which is all that the server learns about the app and the device.
 * @param folder keeps the times until which no requests are sent.
 * @param origin the start of the addresses of the server, such as [ORIGIN].
 */
class Server(
    private val version: String,
    private val folder: Folder,
    private val isOnline: () -> Boolean,
    private val origin: String,
    private val now: () -> Long = System::currentTimeMillis,
    private val sleep: suspend (Long) -> Unit = ::delay
) {
    private val slot = Mutex()
    private val urgentRequests = MutableStateFlow(0)

    @Volatile
    private var lastEnd: Long? = null

    /** The server asked for no request before this time. */
    private val closed = Pause(folder, "closed-until", MAX_WAIT, now)

    /** Only the requests that the user waits for are sent before this time. */
    private val stopped = Pause(folder, "stopped-until", STOP, now)

    @Volatile
    private var stopReason = Problem.Unreachable

    /**
     * Returns the file at [url], or null when it is still the one with [etag] and [lastModified], or is not needed.
     *
     * @param isUrgent whether the user waits for the file. The other requests come after all urgent ones, at least a
     * second after the end of the last request, and not while they are stopped.
     * @param isNeeded is called right before a request is sent.
     * @throws FetchException if the file cannot be fetched.
     */
    suspend fun get(
        url: ServerUrl,
        isUrgent: Boolean,
        etag: String = "",
        lastModified: String = "",
        isNeeded: () -> Boolean = { true }
    ): Response? {
        if (isUrgent) urgentRequests.update { it + 1 }
        try {
            return inTurn(isUrgent) { if (isNeeded()) send(url, isUrgent, etag, lastModified) else null }
        } finally {
            if (isUrgent) urgentRequests.update { it - 1 }
        }
    }

    /**
     * Stops the requests that are not urgent for 10 minutes, during which they fail with [reason]. An app that comes to
     * the front again and again would otherwise send as many requests.
     */
    internal fun stopOthers(reason: Problem) {
        stopReason = reason
        stopped.start()
    }

    private suspend fun <T> inTurn(isUrgent: Boolean, request: suspend () -> T): T {
        if (isUrgent) return slot.withLock { request() }
        while (true) {
            urgentRequests.first { it == 0 }
            val end = lastEnd
            if (end != null) sleep((GAP - (System.nanoTime() - end) / 1_000_000).coerceAtLeast(0))
            slot.withLock {
                // Another request can have come first during the pause.
                if (urgentRequests.value == 0 && lastEnd == end) return request()
            }
        }
    }

    private suspend fun send(url: ServerUrl, isUrgent: Boolean, etag: String, lastModified: String): Response? =
        withContext(Dispatchers.IO) {
            if (closed.isOn()) throw FetchException(Problem.Unreachable, "The server asked to wait.")
            if (!isUrgent && stopped.isOn()) throw FetchException(stopReason, "A request failed a short time ago.")
            if (!isOnline()) throw FetchException(Problem.Offline, "The device has no network.")
            val connection = URL(origin + url.path).openConnection() as HttpURLConnection
            // The calls of the connection block, and end only when it is closed.
            val closer =
                launch(start = CoroutineStart.UNDISPATCHED) {
                    try {
                        awaitCancellation()
                    } finally {
                        connection.disconnect()
                    }
                }
            try {
                connection.instanceFollowRedirects = false
                connection.connectTimeout = TIMEOUT
                connection.readTimeout = TIMEOUT
                connection.setRequestProperty("User-Agent", "aozora-by-koton/$version")
                // With the default, which is gzip, Android hides the length of the response.
                connection.setRequestProperty("Accept-Encoding", "identity")
                if (etag.isNotEmpty()) connection.setRequestProperty("If-None-Match", etag)
                if (lastModified.isNotEmpty()) connection.setRequestProperty("If-Modified-Since", lastModified)
                when (val status = connection.responseCode) {
                    HttpURLConnection.HTTP_OK -> Response(
                        connection.readBody(),
                        connection.getHeaderField("ETag").orEmpty(),
                        connection.getHeaderField("Last-Modified").orEmpty()
                    )

                    HttpURLConnection.HTTP_NOT_MODIFIED -> null

                    HttpURLConnection.HTTP_NOT_FOUND, HttpURLConnection.HTTP_GONE ->
                        throw FetchException(Problem.Unusable, "The server has no such file.")

                    else -> {
                        connection.getHeaderField("Retry-After")?.let(::waitTime)?.let(closed::start)
                        stopOthers(Problem.Unreachable)
                        throw FetchException(Problem.Unreachable, "The server answered $status.")
                    }
                }
            } catch (e: IOException) {
                ensureActive()
                val problem = if (isOnline()) Problem.Unreachable else Problem.Offline
                if (problem == Problem.Unreachable) stopOthers(problem)
                throw FetchException(problem, "The connection failed.", e)
            } finally {
                closer.cancel()
                lastEnd = System.nanoTime()
            }
        }

    private fun HttpURLConnection.readBody(): ByteArray {
        val length = contentLengthLong
        if (length < 0) return inputStream.use { it.readAtMost(MAX_RESPONSE) } ?: throw tooLarge()
        if (length > MAX_RESPONSE) throw tooLarge()
        // An array of the right size takes a half of the memory of one that grows.
        val bytes = ByteArray(length.toInt())
        DataInputStream(inputStream).use { it.readFully(bytes) }
        return bytes
    }

    private fun tooLarge() = FetchException(Problem.Unusable, "The file is larger than $MAX_RESPONSE bytes.")

    /** Reads the seconds or the date of a `Retry-After` header as milliseconds from now. */
    private fun waitTime(retryAfter: String): Long? =
        retryAfter.trim().toLongOrNull()?.let { it.coerceIn(0, MAX_WAIT / 1000) * 1000 }
            ?: httpDate(retryAfter)?.let { (it.toEpochMilli() - now()).coerceIn(0, MAX_WAIT) }

    private companion object {
        const val GAP = 1_000L
        const val TIMEOUT = 15_000
        const val STOP = 10 * 60 * 1000L
    }
}

private const val MAX_WAIT = 24 * 60 * 60 * 1000L

/** A time without requests of at most [longest] ms, which the file [name] keeps for the next start of the app. */
private class Pause(
    private val folder: Folder,
    private val name: String,
    private val longest: Long,
    private val now: () -> Long
) {
    /** The end of the pause, or null until the file with it is read. */
    @Volatile
    private var end: Long? = null

    fun isOn(): Boolean {
        val end = end ?: (folder.readNumber(name) ?: 0).also { end = it }
        // A time further ahead was set while the clock of the device was wrong.
        return end - now() in 1..longest
    }

    fun start(duration: Long = longest) {
        val end = now() + duration
        this.end = end
        try {
            folder.writeNumber(name, end)
        } catch (_: FetchException) {
            // The time still holds until the app ends.
        }
    }
}

/**
 * The largest file that is read from the server. The list has 2 MB, and the largest archive of a text, which has many
 * images, 27 MB.
 */
internal const val MAX_RESPONSE = 32 * 1024 * 1024

/**
 * The largest content of an archive. That of the list has 17 MB. The content of an opened text is in memory as a whole,
 * and some devices give an app only 192 MB.
 */
internal const val MAX_CONTENT = 32 * 1024 * 1024

/** Returns the rest of the stream, or null when it has more than [limit] bytes. */
internal fun InputStream.readAtMost(limit: Int): ByteArray? {
    val bytes = ByteArrayOutputStream()
    val buffer = ByteArray(16 * 1024)
    while (true) {
        val count = read(buffer)
        if (count < 0) return bytes.toByteArray()
        if (count > limit - bytes.size()) return null
        bytes.write(buffer, 0, count)
    }
}

/** Reads a date of an HTTP header, or returns null when it is not one. */
internal fun httpDate(text: String): Instant? = try {
    ZonedDateTime.parse(text, DateTimeFormatter.RFC_1123_DATE_TIME).toInstant()
} catch (_: DateTimeException) {
    null
}
