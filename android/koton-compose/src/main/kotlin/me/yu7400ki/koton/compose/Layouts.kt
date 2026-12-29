package me.yu7400ki.koton.compose

import java.lang.ref.WeakReference
import java.util.concurrent.Executors
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.LoadedFont

/**
 * Lays documents out one at a time on [dispatcher], which runs one thread.
 *
 * It loads each font once for as long as a layout uses it.
 */
internal class Layouts(
    private val dispatcher: CoroutineDispatcher,
    private val load: (FontSource) -> LoadedFont = LoadedFont::load
) : Typesetter {
    /** The fonts that are in use. Only the thread of [dispatcher] reads and changes them. */
    private val fonts = mutableMapOf<FontSource, WeakReference<LoadedFont>>()

    override suspend fun layOut(conditions: Conditions): DocumentLayout = withContext(dispatcher) {
        fontOf(conditions.font).layOut(conditions.document, conditions.options, conditions.frame)
    }

    private fun fontOf(source: FontSource): LoadedFont {
        fonts.values.removeAll { it.get() == null }
        return fonts[source]?.get() ?: load(source).also { fonts[source] = WeakReference(it) }
    }

    companion object {
        /** The layouts of all readers in the process. */
        val Shared: Typesetter by lazy {
            val executor = Executors.newSingleThreadExecutor { Thread(it, "koton-layout").apply { isDaemon = true } }
            Layouts(executor.asCoroutineDispatcher())
        }
    }
}
