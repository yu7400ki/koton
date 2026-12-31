package me.yu7400ki.koton.aozora.network

import java.io.ByteArrayOutputStream
import java.io.EOFException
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
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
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

    /** The server cannot be reached, fails, or asks to wait. */
    Unreachable,

    /** The server has no such file, or the file is damaged or too large. */
    Unusable,

    /** The device has too little free space to save the file. */
    OutOfSpace,

    /** The file cannot be saved for another reason. */
    NotSaved
}

class FetchException(val problem: Problem, message: String, cause: Throwable? = null, val canRetry: Boolean = false) :
    Exception(message, cause)

class Response(val bytes: ByteArray, val etag: String, val lastModified: String)

/**
 * Sends the requests to Aozora Bunko, one at a time.
 *
 * @param version the version of the app, which is all that the server learns about the app and the device.
 * @param folder keeps the time until which the server asked to wait.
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

    /** The time before which no request is sent, or null until the file with it is read. */
    @Volatile
    private var closedUntil: Long? = null

    /**
     * Returns the file at [url], or null when it is still the one with [etag] and [lastModified], or is not needed.
     *
     * Failures of the connection and of the server are tried again after 2 and 8 seconds.
     *
     * @param isUrgent whether the user waits for the file. The other requests come after all urgent ones, and at least
     * a second after the end of the last request.
     * @param isNeeded is called right before a request is sent.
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
            val pauses = PAUSES.iterator()
            while (true) {
                try {
                    return inTurn(isUrgent) {
                        if (isNeeded()) send(url, isUrgent, etag, lastModified) else null
                    }
                } catch (failure: FetchException) {
                    if (!failure.canRetry || !pauses.hasNext()) throw failure
                    val pause = maxOf(pauses.next(), closedUntil!! - now())
                    if (pause > PAUSES.last()) throw failure
                    sleep(pause)
                }
            }
        } finally {
            if (isUrgent) urgentRequests.update { it - 1 }
        }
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
            val closed = closedUntil ?: savedClosedUntil().also { closedUntil = it }
            if (now() < closed) throw FetchException(Problem.Unreachable, "The server asked to wait.", canRetry = true)
            if (!isOnline()) throw FetchException(Problem.Offline, "The device has no network.")
            val connection = URL(origin + url.path).openConnection() as HttpURLConnection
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

                    else -> throw refusal(status, connection.getHeaderField("Retry-After"), isUrgent)
                }
            } catch (e: IOException) {
                val problem = if (isOnline()) Problem.Unreachable else Problem.Offline
                throw FetchException(problem, "The connection failed.", e, canRetry = problem == Problem.Unreachable)
            } finally {
                connection.disconnect()
                lastEnd = System.nanoTime()
            }
        }

    private fun HttpURLConnection.readBody(): ByteArray {
        val length = contentLengthLong
        val bytes =
            inputStream.use { it.readAtMost(MAX_RESPONSE) }
                ?: throw FetchException(Problem.Unusable, "The file is larger than $MAX_RESPONSE bytes.")
        if (length >= 0 && bytes.size.toLong() != length) throw EOFException("The response ended early.")
        return bytes
    }

    private fun refusal(status: Int, retryAfter: String?, isUrgent: Boolean): FetchException {
        val isBusy = status == TOO_MANY_REQUESTS || status == HttpURLConnection.HTTP_UNAVAILABLE
        if (isBusy || status >= 500) retryAfter?.let(::waitTime)?.let(::close)
        return FetchException(
            if (isBusy || status >= 500) Problem.Unreachable else Problem.Unusable,
            "The server answered $status.",
            canRetry = status >= 500 && (isUrgent || !isBusy)
        )
    }

    /** Reads the seconds or the date of a `Retry-After` header as milliseconds from now. */
    private fun waitTime(retryAfter: String): Long? =
        retryAfter.trim().toLongOrNull()?.let { it.coerceIn(0, MAX_WAIT / 1000) * 1000 }
            ?: httpDate(retryAfter)?.let { (it.toEpochMilli() - now()).coerceIn(0, MAX_WAIT) }

    private fun close(time: Long) {
        val until = now() + time
        closedUntil = until
        try {
            folder.writeNumber(CLOSED_UNTIL, until)
        } catch (_: FetchException) {
            // The time still holds until the app ends.
        }
    }

    /** A time too far ahead was written while the clock of the device was wrong. */
    private fun savedClosedUntil() = folder.readNumber(CLOSED_UNTIL)?.takeIf { it <= now() + MAX_WAIT } ?: 0

    private companion object {
        val PAUSES = listOf(2_000L, 8_000L)
        const val GAP = 1_000L
        const val TIMEOUT = 15_000
        const val MAX_WAIT = 24 * 60 * 60 * 1000L
        const val TOO_MANY_REQUESTS = 429
        const val CLOSED_UNTIL = "closed-until"
    }
}

/**
 * The largest file that is read from the server. The list has 2 MB, and the largest known archive of a text, which has
 * 44 images, has 4.7 MB.
 */
internal const val MAX_RESPONSE = 16 * 1024 * 1024

/**
 * The largest content of an archive. That of the list has 17 MB, and that of the largest known text with its images
 * 4.8 MB. The content of a text is in memory as a whole, and some devices give an app only 192 MB.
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
