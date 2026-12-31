package me.yu7400ki.koton.aozora.catalog

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Holds the catalog for all screens, and reads it with [read] in the background. */
class CatalogStore(scope: CoroutineScope, read: () -> Catalog) {
    /** The catalog, or null while it is read. */
    var catalog by mutableStateOf<Catalog?>(null)
        private set

    init {
        scope.launch { catalog = withContext(Dispatchers.IO) { read() } }
    }
}
