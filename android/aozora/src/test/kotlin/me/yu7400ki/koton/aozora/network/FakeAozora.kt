package me.yu7400ki.koton.aozora.network

import android.system.ErrnoException
import android.system.OsConstants
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import org.junit.Assert.fail

/** A request that arrived, with the times of its start and of the end of its response. */
class Arrival(val path: String, val headers: Map<String, List<String>>, val start: Long) {
    @Volatile
    var end = 0L

    fun header(name: String) = headers[name]?.single()
}

/** Stands for the server of Aozora Bunko, which the tests never reach, and for the clock and the network. */
class FakeAozora(directory: File) : AutoCloseable {
    private val executor = Executors.newCachedThreadPool()
    private val http = HttpServer.create(InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0)
    val arrivals = CopyOnWriteArrayList<Arrival>()
    val pauses = CopyOnWriteArrayList<Long>()
    var respond: HttpExchange.(Arrival) -> Unit = { answer(404) }
    var time = 1_800_000_000_000

    @Volatile
    var isOnline = true
    val folder = Folder(File(directory, "server"))

    init {
        http.executor = executor
        http.createContext("/") { exchange ->
            val arrival = Arrival(exchange.requestURI.path, exchange.requestHeaders.toMap(), System.nanoTime())
            arrivals += arrival
            exchange.use { it.respond(arrival) }
            arrival.end = System.nanoTime()
        }
        http.start()
    }

    /** Returns a client whose pauses take no time, but move the clock. */
    fun client(sleep: suspend (Long) -> Unit = ::skip) = Server(
        "1.2",
        folder,
        { isOnline },
        "http://127.0.0.1:${http.address.port}",
        { time },
        sleep
    )

    private suspend fun skip(pause: Long) {
        // The pause of a second between two requests depends on how long the test took.
        if (pause >= 2_000) pauses += pause
        time += pause
    }

    override fun close() {
        http.stop(0)
        executor.shutdownNow()
    }
}

fun HttpExchange.answer(status: Int, body: ByteArray = ByteArray(0), vararg headers: Pair<String, String>) {
    for ((name, value) in headers) responseHeaders.add(name, value)
    sendResponseHeaders(status, if (body.isEmpty()) -1 else body.size.toLong())
    if (body.isNotEmpty()) responseBody.write(body)
}

/** Sends only a half of [body] and closes the connection. */
fun HttpExchange.answerHalf(body: ByteArray) {
    sendResponseHeaders(200, body.size.toLong())
    responseBody.write(body, 0, body.size / 2)
    responseBody.flush()
}

fun zipOf(vararg files: Pair<String, ByteArray>): ByteArray {
    val bytes = ByteArrayOutputStream()
    ZipOutputStream(bytes).use { zip ->
        for ((name, content) in files) {
            zip.putNextEntry(ZipEntry(name))
            zip.write(content)
        }
    }
    return bytes.toByteArray()
}

fun textZip(text: String) = zipOf("text.txt" to text.toByteArray())

fun url(path: String) = ServerUrl.of("https://www.aozora.gr.jp$path")!!

/** Fails to write as Android does when the device has no free space, after a part of the content. */
fun fullDisk(file: File): FileOutputStream = object : FileOutputStream(file) {
    override fun write(bytes: ByteArray) {
        super.write(bytes, 0, bytes.size / 2)
        throw IOException("write failed", ErrnoException("write", OsConstants.ENOSPC))
    }
}

inline fun assertProblem(problem: Problem, block: () -> Unit) {
    try {
        block()
    } catch (e: FetchException) {
        if (e.problem != problem) throw AssertionError("Expected $problem.", e)
        return
    }
    fail("Expected $problem.")
}
