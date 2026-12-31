package me.yu7400ki.koton.aozora.network

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.time.Instant
import java.util.zip.GZIPInputStream
import java.util.zip.ZipInputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.convertCatalog
import me.yu7400ki.koton.aozora.catalog.readCatalog

/**
 * Reads the catalog, and replaces it with the newer lists of Aozora Bunko.
 *
 * @param folder keeps the newer catalog and the time of the last check.
 * @param bundled opens the catalog that comes with the app.
 */
class CatalogUpdater(
    private val server: Server,
    private val folder: Folder,
    private val bundled: () -> InputStream,
    private val now: () -> Long = System::currentTimeMillis
) {
    private val updates = Mutex()
    private var catalog: Catalog? = null
    private var lastCheck: Long? = null

    /** Returns the newer one of the catalog that comes with the app and the one of the last update. */
    @Synchronized
    fun read(): Catalog = catalog ?: (readUpdated() ?: bundled().use(::readCatalog)).also { catalog = it }

    /**
     * Returns the new catalog, or null when there is none.
     *
     * @param isRequested whether the user asked for the update. The other updates do nothing for a day after an answer of
     * the server.
     * @throws FetchException if the list cannot be fetched, used, or saved. The catalog stays as it is.
     */
    suspend fun update(isRequested: Boolean): Catalog? = updates.withLock {
        withContext(Dispatchers.IO) {
            val old = read()
            if (!isRequested && isChecked()) return@withContext null
            val response =
                try {
                    server.get(LIST, isUrgent = isRequested, old.etag, old.lastModified)
                } catch (e: FetchException) {
                    if (e.problem == Problem.Unusable) saveCheck()
                    throw e
                }
            saveCheck()
            response?.let { replace(old, it) }
        }
    }

    private fun readUpdated(): Catalog? {
        if (CATALOG !in folder.names) return null
        try {
            val updated = folder.file(CATALOG).inputStream().use(::readCatalog)
            if (dateOf(updated.lastModified) >= dateOf(bundledLastModified())) return updated
        } catch (_: IOException) {
            // The file is damaged or has the form of another version of the app.
        }
        folder.delete(CATALOG)
        folder.delete(LAST_CHECK)
        return null
    }

    /** The first line of the catalog has it, so this reads no more. */
    private fun bundledLastModified(): String = GZIPInputStream(bundled()).bufferedReader().use { reader ->
        reader.readLine().split('\t')[2]
    }

    private fun dateOf(lastModified: String) = httpDate(lastModified) ?: Instant.MIN

    /** A check in the future was made while the clock of the device was wrong. */
    private fun isChecked(): Boolean {
        val time = lastCheck ?: folder.readNumber(LAST_CHECK) ?: return false
        return now() - time in 0 until CHECK_INTERVAL
    }

    private fun saveCheck() {
        lastCheck = now()
        try {
            folder.writeNumber(LAST_CHECK, now())
        } catch (_: FetchException) {
            // The time still holds until the app ends.
        }
    }

    private fun replace(old: Catalog, response: Response): Catalog {
        val bytes = ByteArrayOutputStream()
        val new =
            try {
                checkContentSize(response.bytes)
                convertCatalog(response.bytes.inputStream(), response.etag, response.lastModified, bytes)
                readCatalog(bytes.toByteArray().inputStream())
            } catch (e: IOException) {
                throw FetchException(Problem.Unusable, "The list cannot be read.", e)
            }
        if (new.works.size < old.works.size * 0.9) {
            throw FetchException(Problem.Unusable, "The list has only ${new.works.size} works.")
        }
        folder.write(CATALOG, bytes.toByteArray())
        synchronized(this) { catalog = new }
        return new
    }

    private fun checkContentSize(archive: ByteArray) {
        ZipInputStream(archive.inputStream()).use { zip ->
            zip.nextEntry
            if (zip.skip(MAX_CONTENT + 1L) > MAX_CONTENT) throw IOException("The list is too large.")
        }
    }

    private companion object {
        val LIST = ServerUrl.of("https://www.aozora.gr.jp/index_pages/list_person_all_extended_utf8.zip")!!
        const val CATALOG = "catalog.tsv.gzip"
        const val LAST_CHECK = "last-check"
        const val CHECK_INTERVAL = 24 * 60 * 60 * 1000L
    }
}
