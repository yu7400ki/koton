package me.yu7400ki.koton.aozora

import android.app.Application
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import me.yu7400ki.koton.aozora.catalog.BUNDLED_CATALOG
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.CatalogStore
import me.yu7400ki.koton.aozora.catalog.readCatalog
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.LibraryDatabase
import me.yu7400ki.koton.aozora.library.Settings
import me.yu7400ki.koton.aozora.network.Connectivity
import me.yu7400ki.koton.aozora.network.Folder
import me.yu7400ki.koton.aozora.network.Server
import me.yu7400ki.koton.aozora.network.TextStore
import me.yu7400ki.koton.aozora.reader.Books

/** Holds what the screens share. It outlives the activity, so a rotation of the device does not read it again. */
open class AozoraApplication : Application() {
    private val scope = MainScope()
    lateinit var catalogs: CatalogStore
        private set

    /** The records and the bookmarks, or null until they are read. */
    var library: Library? by mutableStateOf(null)
        private set
    val settings by lazy { Settings(getSharedPreferences("settings", Context.MODE_PRIVATE)) }
    val texts by lazy { TextStore(server(), Folder(File(noBackupFilesDir, "texts"))) }
    val books by lazy { Books(this, texts, scope) }

    override fun onCreate() {
        super.onCreate()
        catalogs = CatalogStore(scope, ::readCatalog)
        scope.launch { library = Library.read(LibraryDatabase(this@AozoraApplication), scope) }
    }

    protected open fun readCatalog(): Catalog = assets.open(BUNDLED_CATALOG).use(::readCatalog)

    protected open fun server(): Server = Server(
        packageManager.getPackageInfo(packageName, 0).versionName.orEmpty(),
        Folder(File(noBackupFilesDir, "server")),
        Connectivity(this)::isOnline
    )
}
