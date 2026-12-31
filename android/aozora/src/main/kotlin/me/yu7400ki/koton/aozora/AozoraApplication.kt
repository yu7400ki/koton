package me.yu7400ki.koton.aozora

import android.app.Application
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.io.InputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.aozora.catalog.BUNDLED_CATALOG
import me.yu7400ki.koton.aozora.catalog.CatalogStore
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.LibraryDatabase
import me.yu7400ki.koton.aozora.library.Settings
import me.yu7400ki.koton.aozora.network.CatalogUpdater
import me.yu7400ki.koton.aozora.network.CatalogUpdates
import me.yu7400ki.koton.aozora.network.Connectivity
import me.yu7400ki.koton.aozora.network.Folder
import me.yu7400ki.koton.aozora.network.ORIGIN
import me.yu7400ki.koton.aozora.network.Server
import me.yu7400ki.koton.aozora.network.ShelfDownloads
import me.yu7400ki.koton.aozora.network.TextSource
import me.yu7400ki.koton.aozora.network.TextStore
import me.yu7400ki.koton.aozora.reader.Books
import me.yu7400ki.koton.aozora.text.CharacterTables
import me.yu7400ki.koton.aozora.text.readBook
import me.yu7400ki.koton.aozora.ui.LibraryActions

/** The app with the server of Aozora Bunko. */
class MainApplication : AozoraApplication() {
    override fun server(isOnline: () -> Boolean) =
        Server(packageManager.getPackageInfo(packageName, 0).versionName.orEmpty(), folder("server"), isOnline, ORIGIN)
}

/**
 * Holds what the screens share. It outlives the activity, so a rotation of the device does not read it again. Each
 * subclass says which server it takes the list and the texts from.
 */
abstract class AozoraApplication : Application() {
    private val scope = MainScope()
    private val connectivity by lazy { Connectivity(this) }
    private val server by lazy { server(connectivity::isOnline) }
    private val updater by lazy { CatalogUpdater(server, folder("catalog"), ::openCatalog) }
    val catalogs by lazy { CatalogStore(scope, updater::read) { updateLibrary() } }
    val catalogUpdates by lazy { CatalogUpdates(scope, updater, catalogs::replace) }

    /** What the screens do with the library, or null until it is read. */
    var actions: LibraryActions? by mutableStateOf(null)
        private set

    /** The shelf, the places, and the bookmarks, or null until they are read. */
    val library: Library? get() = actions?.library
    val settings by lazy { Settings(getSharedPreferences("settings", Context.MODE_PRIVATE)) }
    val texts by lazy { TextStore(server, folder("texts")) }
    val books by lazy { Books(this, texts, scope) }

    /** Saves the texts of the works on the shelf. */
    val downloads by lazy {
        ShelfDownloads(scope, texts) {
            library?.shelf.orEmpty().map { it.work }.mapNotNull { TextSource.of(it.id, it.textUpdated, it.textUrl) }
        }
    }

    override fun onCreate() {
        super.onCreate()
        catalogs
        scope.launch {
            val library = readLibrary(texts) { Library.read(LibraryDatabase(this@AozoraApplication), scope) }
            actions = LibraryActions(library, texts, scope, downloads::saveNew)
            updateLibrary()
            downloads.resume()
            connectivity.onAvailable {
                server.onNetworkAvailable()
                downloads.resume()
            }
        }
    }

    /**
     * Gives the works in the library the values that the catalog has now, so that no screen has to look for them there.
     * The library and the catalog are read at the same time, and either can be the first.
     */
    private fun updateLibrary() {
        library?.update(catalogs.catalog ?: return)
        downloads.saveNew()
    }

    /** Fetches what is new, when the user comes to the app. */
    fun refresh() {
        downloads.resume()
        catalogUpdates.check(isRequested = false)
    }

    /** Returns the end of the saved text of a work, which names its sources, or null when there is no saved text. */
    suspend fun colophonOf(workId: String): List<String>? = texts.openSaved(workId)?.let { opened ->
        withContext(Dispatchers.Default) { readBook(opened.files.text, CharacterTables.load(assets)).colophon }
    }

    protected fun folder(name: String) = Folder(File(noBackupFilesDir, name))

    protected open fun openCatalog(): InputStream = assets.open(BUNDLED_CATALOG)

    protected abstract fun server(isOnline: () -> Boolean): Server
}

/**
 * Returns the library that [read] reads, after deleting the saved [texts] of the works that are neither on the shelf
 * nor in the history. When [read] fails, all texts stay.
 */
internal suspend fun readLibrary(texts: TextStore, read: suspend () -> Library): Library {
    val library = read()
    texts.deleteUnused(library)
    return library
}
