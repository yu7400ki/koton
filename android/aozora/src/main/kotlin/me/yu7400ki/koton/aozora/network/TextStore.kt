package me.yu7400ki.koton.aozora.network

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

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
    /** The day of the last change to each saved text, by the ID of the work. */
    var saved: Map<String, String> by mutableStateOf(savedTexts())
        private set

    /**
     * Returns the saved text of a work, even when [source] is newer, or fetches the text and saves it.
     *
     * @throws FetchException if there is no saved text and it cannot be fetched.
     */
    suspend fun open(source: TextSource): OpenedText = withContext(Dispatchers.IO) {
        read(source.workId)
            ?: fetch(source, isUrgent = true)
            ?: read(source.workId)
            ?: throw FetchException(Problem.NotSaved, "The saved text cannot be read.")
    }

    /**
     * Fetches the text and saves it, unless the saved one is as new. It takes the place of an older one.
     *
     * @throws FetchException if the text cannot be fetched or saved.
     */
    suspend fun save(source: TextSource) = withContext(Dispatchers.IO) {
        fetch(source, isUrgent = false)?.problem?.let { throw FetchException(it, "The text was not saved.") }
    }

    /** Deletes the texts of all works except those with [workIds]. */
    suspend fun deleteExcept(workIds: Set<String>) = withContext(Dispatchers.IO) {
        synchronized(folder) {
            folder.names.filter { workOf(it) !in workIds }.forEach(folder::delete)
            saved = savedTexts()
        }
    }

    private fun read(workId: String): OpenedText? {
        val updated = savedTexts()[workId] ?: return null
        val name = "$workId-$updated.zip"
        return try {
            OpenedText(folder.file(name).inputStream().use(WorkFiles::read), updated, problem = null)
        } catch (_: IOException) {
            folder.delete(name)
            null
        }
    }

    /** Returns null when the text was saved before the request had its turn. */
    private suspend fun fetch(source: TextSource, isUrgent: Boolean): OpenedText? {
        val response =
            server.get(source.url, isUrgent, isNeeded = { savedTexts()[source.workId].orEmpty() < source.updated })
                ?: return null
        val files =
            try {
                WorkFiles.read(response.bytes.inputStream())
            } catch (e: IOException) {
                throw FetchException(Problem.Unusable, "The archive cannot be read.", e)
            }
        val problem =
            try {
                synchronized(folder) {
                    folder.write(source.fileName, response.bytes)
                    folder.names
                        .filter { workOf(it) == source.workId && it != source.fileName }
                        .forEach(folder::delete)
                    saved = savedTexts()
                }
                null
            } catch (e: FetchException) {
                e.problem
            }
        return OpenedText(files, source.updated, problem)
    }

    private fun workOf(name: String) = FILE_NAME.matchEntire(name)?.groupValues?.get(1)

    private fun savedTexts(): Map<String, String> = folder.names
        .mapNotNull { FILE_NAME.matchEntire(it)?.destructured }
        .sortedBy { (_, updated) -> updated }
        .associate { (workId, updated) -> workId to updated }
}
