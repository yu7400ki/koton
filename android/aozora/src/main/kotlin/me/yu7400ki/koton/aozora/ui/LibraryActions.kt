package me.yu7400ki.koton.aozora.ui

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.Record
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.TextStore

/**
 * What the user can do with the works on more than one screen. A removal happens at once, and a message offers to undo
 * it.
 *
 * @param scope runs the messages. It must outlive the activity, because the offers end with it.
 * @param onShelve is called after a work came to the shelf.
 */
class LibraryActions(
    val library: Library,
    private val texts: TextStore,
    private val scope: CoroutineScope,
    private val onShelve: () -> Unit
) {
    /** The messages to show. */
    val messages = SnackbarHostState()

    /** The IDs of the works whose texts are on the device. */
    val saved: Set<String> get() = texts.saved.keys

    fun recordOf(workId: String): Record? = library.records[workId]

    fun isOnShelf(workId: String): Boolean = recordOf(workId)?.shelvedAt != null

    fun toggleShelf(work: WorkInfo) {
        if (isOnShelf(work.id)) {
            offerUndo("本棚から削除しました", library.removeFromShelf(work.id))
        } else {
            library.addToShelf(work)
            onShelve()
        }
    }

    fun removeFromHistory(workId: String) = offerUndo("履歴から削除しました", library.removeFromHistory(setOf(workId)))

    fun clearHistory() =
        offerUndo("履歴をすべて削除しました", library.removeFromHistory(library.history.map { it.work.id }.toSet()))

    private fun offerUndo(message: String, undo: () -> Unit) {
        messages.currentSnackbarData?.dismiss()
        scope.launch {
            val result = messages.showSnackbar(message, "元に戻す", duration = SnackbarDuration.Long)
            if (result == SnackbarResult.ActionPerformed) undo()
        }
    }
}
