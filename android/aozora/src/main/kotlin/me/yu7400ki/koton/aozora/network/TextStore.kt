package me.yu7400ki.koton.aozora.network

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.Record

/**
 * Where the text of a work comes from.
 *
 * @property updated the day of the last change to the text, such as `2020-04-03`.
 */
class TextSource private constructor(val workId: String, val updated: String, val url: ServerUrl) {
    internal val fileName = "$workId-$updated.zip"

    companion object {
        /** Returns the source, or null when the text is not on the server of Aozora Bunko. */
        fun of(workId: String, updated: String, url: String?): TextSource? =
            url?.let(ServerUrl::of)?.let { TextSource(workId, updated, it) }?.takeIf { FILE_NAME.matches(it.fileName) }
    }
}

/** The names of the saved archives. The parts come from the list, so nothing else may get into a path. */
private val FILE_NAME = Regex("""([0-9]+)-([0-9]{4}-[0-9]{2}-[0-9]{2})\.zip""")

/**
 * The text of a work that was opened.
 *
 * @property problem why the text is not saved, or null when it is.
 */
class OpenedText(val files: WorkFiles, val updated: String, val problem: Problem?)

/** Fetches the texts of the works, and keeps them in [folder]. */
class TextStore(private val server: Server, private val folder: Folder) {
    /** The locks of the works, each of which one caller has from its request until the text is saved. */
    private val fetching = ConcurrentHashMap<String, Mutex>()

    /** The day of the last change to each saved text, by the ID of the work. */
    var saved: Map<String, String> by mutableStateOf(savedTexts())
        private set

    /** The number of bytes that the saved texts take. */
    var savedSize: Long by mutableStateOf(sizeOfTexts())
        private set

    /**
     * Returns the saved text of a work, even when [source] is newer, or fetches the text and saves it.
     *
     * @throws FetchException if there is no saved text and it cannot be fetched.
     */
    suspend fun open(source: TextSource): OpenedText = withContext(Dispatchers.IO) {
        read(source.workId)
            ?: fetch(source, isUrgent = true) { archive ->
                val files = readable { WorkFiles.read(archive.inputStream()) }
                OpenedText(files, source.updated, problem = write(source, archive))
            }
            ?: read(source.workId)
            ?: throw FetchException(Problem.NotSaved, "The saved text cannot be read.")
    }

    /** Returns the saved text of a work, or null when there is none. */
    suspend fun openSaved(workId: String): OpenedText? = withContext(Dispatchers.IO) { read(workId) }

    /**
     * Fetches the text and saves it, unless the saved one is as new. It takes the place of an older one.
     *
     * @throws FetchException if the text cannot be fetched or saved.
     */
    suspend fun save(source: TextSource) {
        withContext(Dispatchers.IO) {
            fetch<Unit>(source, isUrgent = false) { archive ->
                readable { WorkFiles.check(archive.inputStream()) }
                write(source, archive)?.let { throw FetchException(it, "The text was not saved.") }
            }
        }
    }

    /** Deletes the texts of the works that are neither on the shelf nor in the history. */
    suspend fun deleteUnused(library: Library) = deleteExcept(library.shelf + library.history)

    /** Deletes the texts of the works that are not on the shelf. */
    suspend fun deleteUnshelved(library: Library) = deleteExcept(library.shelf)

    private suspend fun deleteExcept(kept: List<Record>) = withContext(Dispatchers.IO) {
        val workIds = kept.map { it.work.id }.toSet()
        synchronized(folder) {
            folder.names.filter { workOf(it) !in workIds }.forEach(folder::delete)
            updateSaved()
        }
    }

    private fun read(workId: String): OpenedText? {
        val updated = savedTexts()[workId] ?: return null
        val name = "$workId-$updated.zip"
        return try {
            OpenedText(folder.file(name).inputStream().use(WorkFiles::read), updated, problem = null)
        } catch (_: IOException) {
            synchronized(folder) {
                folder.delete(name)
                updateSaved()
            }
            null
        }
    }

    /**
     * Returns what [save] makes of the archive, or null when the text was saved before the request had its turn. When
     * another caller fetches the same work, this one waits, and sends its own request only if the text was not saved.
     */
    private suspend fun <T : Any> fetch(source: TextSource, isUrgent: Boolean, save: (ByteArray) -> T?): T? {
        val lock = fetching.getOrPut(source.workId, ::Mutex)
        val isNeeded = { savedTexts()[source.workId].orEmpty() < source.updated }
        while (true) {
            lock.withLock {}
            if (!isNeeded()) return null
            var isLocked = false
            try {
                val response =
                    server.get(source.url, isUrgent, isNeeded = {
                        isNeeded() && lock.tryLock().also { isLocked = it }
                    })
                if (isLocked) return response?.let { save(it.bytes) }
            } finally {
                if (isLocked) lock.unlock()
            }
        }
    }

    private inline fun <T> readable(read: () -> T): T = try {
        read()
    } catch (e: IOException) {
        throw FetchException(Problem.Unusable, "The archive cannot be read.", e)
    }

    /** Saves the archive in the place of older ones. Returns why this failed, or null when it did not. */
    private fun write(source: TextSource, archive: ByteArray): Problem? = try {
        synchronized(folder) {
            folder.write(source.fileName, archive)
            folder.names
                .filter { workOf(it) == source.workId && it != source.fileName }
                .forEach(folder::delete)
            updateSaved()
        }
        null
    } catch (e: FetchException) {
        server.stopOthers(e.problem)
        e.problem
    }

    private fun updateSaved() {
        saved = savedTexts()
        savedSize = sizeOfTexts()
    }

    private fun sizeOfTexts() = folder.names.filter(FILE_NAME::matches).sumOf { folder.file(it).length() }

    private fun workOf(name: String) = FILE_NAME.matchEntire(name)?.groupValues?.get(1)

    private fun savedTexts(): Map<String, String> = folder.names
        .mapNotNull { FILE_NAME.matchEntire(it)?.destructured }
        .sortedBy { (_, updated) -> updated }
        .associate { (workId, updated) -> workId to updated }
}
