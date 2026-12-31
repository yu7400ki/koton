package me.yu7400ki.koton.aozora.network

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch

/**
 * Saves the texts of the works on the shelf one after another. All functions are for the main thread, which is that of
 * [scope].
 *
 * @param shelf returns the works on the shelf, with the first one to save first.
 */
class ShelfDownloads(scope: CoroutineScope, private val texts: TextStore, private val shelf: () -> List<TextSource>) {
    private val requests = Channel<Unit>(Channel.CONFLATED)

    /**
     * The texts that the server lacks, or that cannot be read. They are not tried again until the app ends, unless the
     * list says that they were changed or moved.
     */
    private val unusable = HashSet<Pair<String, ServerUrl>>()

    /** The number of calls of [resume]. */
    private var resumes = 0

    /** Why the downloads have stopped, or null when they have not. */
    var problem: Problem? by mutableStateOf(null)
        private set

    init {
        scope.launch { for (request in requests) saveMissing() }
    }

    /** Saves the works that are new on the shelf or in the list, unless the downloads have stopped. */
    fun saveNew() {
        requests.trySend(Unit)
    }

    /**
     * Saves the works that are not saved, also after a stop. The [Server] can still refuse to send the requests for some
     * minutes after a failure.
     */
    fun resume() {
        resumes++
        problem = null
        requests.trySend(Unit)
    }

    private suspend fun saveMissing() {
        val tried = HashSet(unusable)
        while (problem == null) {
            val source = shelf().firstOrNull { it.workId !in texts.saved && tried.add(it.version) } ?: return
            val lastResume = resumes
            try {
                texts.save(source)
            } catch (e: FetchException) {
                when {
                    e.problem == Problem.Unusable -> unusable += source.version

                    // The failure can be that of the network before, and the call has requested the next run.
                    resumes != lastResume -> return

                    else -> problem = e.problem
                }
            }
        }
    }
}

private val TextSource.version get() = fileName to url
