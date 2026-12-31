package me.yu7400ki.koton.aozora.network

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import me.yu7400ki.koton.aozora.catalog.Catalog

/**
 * Checks for newer lists. All functions are for the main thread, which is that of [scope].
 *
 * @param onUpdate is called with each new catalog.
 */
class CatalogUpdates(
    private val scope: CoroutineScope,
    private val updater: CatalogUpdater,
    private val onUpdate: (Catalog) -> Unit
) {
    /** Whether an update that the user asked for is running. */
    var isRunning by mutableStateOf(false)
        private set

    /**
     * Why there is no new catalog, or null when nothing went wrong. The user hears of the failure of an update without
     * a request only when the device has too little space, which the next update does not change.
     */
    var problem: Problem? by mutableStateOf(null)
        private set

    fun check(isRequested: Boolean) {
        if (isRequested) {
            isRunning = true
            problem = null
        }
        scope.launch {
            try {
                updater.update(isRequested)?.let {
                    onUpdate(it)
                    problem = null
                }
            } catch (e: FetchException) {
                if (isRequested || e.problem == Problem.OutOfSpace) problem = e.problem
            } finally {
                if (isRequested) isRunning = false
            }
        }
    }
}
