package me.yu7400ki.koton.aozora.catalog

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Holds the catalog for all screens, and reads it with [read] in the background.
 *
 * @param onChange is called with the catalog that was read and with each newer one.
 */
class CatalogStore(scope: CoroutineScope, read: () -> Catalog, private val onChange: (Catalog) -> Unit) {
    /** The catalog, or null while it is read. */
    var catalog by mutableStateOf<Catalog?>(null)
        private set

    /** Shows a newer catalog on all screens. */
    fun replace(new: Catalog) {
        catalog = new
        onChange(new)
    }

    init {
        scope.launch {
            val saved = withContext(Dispatchers.IO) { read() }
            // An update can be faster.
            if (catalog == null) replace(saved)
        }
    }
}
