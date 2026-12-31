package me.yu7400ki.koton.aozora

import android.app.Application
import android.content.Context
import kotlinx.coroutines.MainScope
import me.yu7400ki.koton.aozora.catalog.BUNDLED_CATALOG
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.CatalogStore
import me.yu7400ki.koton.aozora.catalog.readCatalog
import me.yu7400ki.koton.aozora.library.Settings

/** Holds what the screens share. It outlives the activity, so a rotation of the device does not read it again. */
open class AozoraApplication : Application() {
    lateinit var catalogs: CatalogStore
        private set
    val settings by lazy { Settings(getSharedPreferences("settings", Context.MODE_PRIVATE)) }

    override fun onCreate() {
        super.onCreate()
        catalogs = CatalogStore(MainScope(), ::readCatalog)
    }

    protected open fun readCatalog(): Catalog = assets.open(BUNDLED_CATALOG).use(::readCatalog)
}
